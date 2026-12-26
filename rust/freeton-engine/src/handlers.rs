use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex as StdMutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use freeton_core::api::{
    ApiError, HumanVerificationChallenge, HumanVerificationToken, LoginOutcome, ProtonClient,
    ServerNode, WG_KEY_REFRESH_WINDOW_SECS,
};
use freeton_core::game_catalog::{
    cache_path_beside, fetch_and_cache_remote_catalog, is_catalog_stale, load_initial_catalog,
    GamePlatformTag, GameServerTargetEntry, LoadedGameCatalog, RemoteCatalogOutcome,
};
use freeton_core::game_mode::{
    compute_recommendation, run_game_benchmark_entry, sort_node_results, DirectProbeResult,
    GameBenchmarkProgress, NodeGameProbeResult, GAME_MAX_CANDIDATES,
};
use freeton_core::ping::{ping_servers, DEFAULT_PING_TIMEOUT_MS, DEFAULT_PING_WORKERS};
use freeton_core::storage::{
    session_username_key, CredentialStore, ServerCacheManager, StoredAuthSession,
    KEYRING_ACCOUNT_SRP, KEYRING_SERVICE_SRP,
};
use freeton_core::updater::{
    download_and_verify_update, fetch_custom_update_info, fetch_update_info, is_newer_version,
    parse_android_manifest, validate_manifest_url, UpdateAction, UpdateInfo,
};
use freeton_core::warp::{
    delete_warp_profile, is_warp_server, load_warp_profile, parse_warp_conf,
    probe_warp_pop_and_ping, register_warp_profile, resolve_warp_endpoint, save_warp_profile,
    WarpProfile,
};
use freeton_core::wg::{
    dns_responds_through_tunnel, validate_address_list, validate_and_build_conf,
    validate_and_build_warp_conf, validate_dns_list, validate_excluded_ips_list, validate_port_str,
    validate_wg_key, ActiveTunnelInfo, ServiceRequest, ServiceResponse, TunnelHealthState,
    ValidatedTunnelSpec,
};
use freeton_core::APP_VERSION;
use tokio::sync::{mpsc, watch, Mutex as AsyncMutex};
use tracing::{debug, warn};

use crate::conf::parse_wireguard_conf;
use crate::host::{
    PipeError, PipeTransport, PlatformHost, TrayVisualState, PIPE_CONNECT_TIMEOUT,
    PIPE_CONTROL_TIMEOUT, PIPE_STATUS_TIMEOUT,
};
use crate::protocol::{
    game_catalog_entries_payload, BridgeCommand, BridgeEvent, ClientConfigPayload,
    DirectProbePayload, GameCatalogMetaPayload, GameRecommendationPayload, NodeGameProbePayload,
    NoticeLevelPayload, ServiceHealthPayload, TunnelStatePayload, TunnelStatusKind,
    UserLocationPayload, WarpSummary,
};

const CAPTCHA_TIMEOUT: Duration = Duration::from_secs(300);
const WARP_CONNECT_ATTEMPT_TIMEOUT: Duration = Duration::from_secs(6);
const WARP_CONNECT_RETRY_DELAY: Duration = Duration::from_millis(300);

pub type WarpProbeFn = Arc<dyn Fn(&mut WarpProfile) + Send + Sync>;
pub type CaptchaSolverFn =
    Arc<dyn Fn(HumanVerificationChallenge) -> Result<String, String> + Send + Sync>;
pub type DnsVerifyFn = Arc<dyn Fn(&str, &str, Duration) -> bool + Send + Sync>;

pub type BridgeState = EngineState;

pub struct EngineState {
    pub store: Arc<dyn CredentialStore>,
    pub pipe: Arc<dyn PipeTransport>,
    pub host: Arc<dyn PlatformHost>,
    pub cache_path: PathBuf,
    pub game_catalog_cache_path: PathBuf,
    pub proton: ProtonClient,
    game_catalog_url_override: Option<String>,
    active_game_catalog: StdMutex<LoadedGameCatalog>,
    pending_2fa: StdMutex<HashMap<String, (String, StoredAuthSession)>>,
    next_pending_id: AtomicU64,
    warp_probe_override: Option<WarpProbeFn>,
    captcha_solver_override: Option<CaptchaSolverFn>,
    dns_verify_override: Option<DnsVerifyFn>,
    cached_public_ip: StdMutex<Option<(i64, String)>>,
    game_cancel: StdMutex<Option<(u64, watch::Sender<bool>)>>,
    update_cancel: StdMutex<Option<watch::Sender<bool>>>,
    event_tx: StdMutex<Option<mpsc::UnboundedSender<BridgeEvent>>>,
    connect_generation: AtomicU64,
    connect_cancel: StdMutex<Option<(u64, watch::Sender<bool>)>>,
    tunnel_op_lock: AsyncMutex<()>,
    warp_attempt_timeout: Duration,
    warp_retry_delay: Duration,
}

pub struct ConnectTicket {
    gen_id: u64,
    cancel_rx: watch::Receiver<bool>,
    superseded: bool,
}

impl EngineState {
    pub fn new(
        store: Arc<dyn CredentialStore>,
        pipe: Arc<dyn PipeTransport>,
        host: Arc<dyn PlatformHost>,
        cache_path: PathBuf,
    ) -> Self {
        let game_catalog_cache_path = cache_path_beside(&cache_path);
        let initial_catalog = load_initial_catalog(&game_catalog_cache_path, host.game_platform_tag());
        let proton = ProtonClient::new(Arc::clone(&store));
        Self {
            store,
            pipe,
            host,
            cache_path,
            game_catalog_cache_path,
            proton,
            game_catalog_url_override: None,
            active_game_catalog: StdMutex::new(initial_catalog),
            pending_2fa: StdMutex::new(HashMap::new()),
            next_pending_id: AtomicU64::new(1),
            warp_probe_override: None,
            captcha_solver_override: None,
            dns_verify_override: None,
            cached_public_ip: StdMutex::new(None),
            game_cancel: StdMutex::new(None),
            update_cancel: StdMutex::new(None),
            event_tx: StdMutex::new(None),
            connect_generation: AtomicU64::new(1),
            connect_cancel: StdMutex::new(None),
            tunnel_op_lock: AsyncMutex::new(()),
            warp_attempt_timeout: WARP_CONNECT_ATTEMPT_TIMEOUT,
            warp_retry_delay: WARP_CONNECT_RETRY_DELAY,
        }
    }

    #[cfg(test)]
    pub fn for_test(
        store: Arc<dyn CredentialStore>,
        pipe: Arc<dyn PipeTransport>,
        cache_path: PathBuf,
        proton_override: Option<ProtonClient>,
        warp_probe_override: Option<WarpProbeFn>,
    ) -> Self {
        Self::for_test_with_host(
            store,
            pipe,
            Arc::new(crate::host::NoopPlatformHost),
            cache_path,
            proton_override,
            warp_probe_override,
        )
    }

    #[cfg(test)]
    pub fn for_test_with_host(
        store: Arc<dyn CredentialStore>,
        pipe: Arc<dyn PipeTransport>,
        host: Arc<dyn PlatformHost>,
        cache_path: PathBuf,
        proton_override: Option<ProtonClient>,
        warp_probe_override: Option<WarpProbeFn>,
    ) -> Self {
        let game_catalog_cache_path = cache_path_beside(&cache_path);
        let initial_catalog = load_initial_catalog(&game_catalog_cache_path, host.game_platform_tag());
        let proton = proton_override.unwrap_or_else(|| ProtonClient::new(Arc::clone(&store)));
        Self {
            store,
            pipe,
            host,
            cache_path,
            game_catalog_cache_path,
            proton,
            game_catalog_url_override: None,
            active_game_catalog: StdMutex::new(initial_catalog),
            pending_2fa: StdMutex::new(HashMap::new()),
            next_pending_id: AtomicU64::new(1),
            warp_probe_override,
            captcha_solver_override: Some(Arc::new(|_| {
                Err("Người dùng đã đóng cửa sổ xác minh CAPTCHA.".to_owned())
            })),
            dns_verify_override: None,
            cached_public_ip: StdMutex::new(None),
            game_cancel: StdMutex::new(None),
            update_cancel: StdMutex::new(None),
            event_tx: StdMutex::new(None),
            connect_generation: AtomicU64::new(1),
            connect_cancel: StdMutex::new(None),
            tunnel_op_lock: AsyncMutex::new(()),
            warp_attempt_timeout: WARP_CONNECT_ATTEMPT_TIMEOUT,
            warp_retry_delay: WARP_CONNECT_RETRY_DELAY,
        }
    }

    pub fn with_game_catalog_url(mut self, url: Option<String>) -> Self {
        self.game_catalog_url_override = url;
        self
    }

    #[cfg(test)]
    pub fn with_dns_verify_override(mut self, probe: DnsVerifyFn) -> Self {
        self.dns_verify_override = Some(probe);
        self
    }

    pub fn active_game_catalog_snapshot(&self) -> LoadedGameCatalog {
        self.active_game_catalog
            .lock()
            .expect("active_game_catalog mutex")
            .clone()
    }

    pub fn find_dynamic_game_server(
        &self,
        game_id: &str,
        server_id: &str,
    ) -> Option<GameServerTargetEntry> {
        let guard = self
            .active_game_catalog
            .lock()
            .expect("active_game_catalog mutex");
        guard
            .games
            .iter()
            .find(|g| g.id == game_id)
            .and_then(|g| g.servers.iter().find(|s| s.id == server_id))
            .cloned()
    }

    fn verify_dns_through_tunnel(&self, address: &str, dns: &str, timeout: Duration) -> bool {
        if let Some(ref stub) = self.dns_verify_override {
            stub(address, dns, timeout)
        } else {
            dns_responds_through_tunnel(address, dns, timeout)
        }
    }

    #[cfg(test)]
    pub fn with_warp_retry_timings(
        mut self,
        attempt_timeout: Duration,
        retry_delay: Duration,
    ) -> Self {
        self.warp_attempt_timeout = attempt_timeout;
        self.warp_retry_delay = retry_delay;
        self
    }

    fn begin_connect_cancel(&self) -> ConnectTicket {
        let gen_id = self.connect_generation.fetch_add(1, Ordering::Relaxed);
        let (tx, cancel_rx) = watch::channel(false);
        let prev = {
            let mut slot = self.connect_cancel.lock().expect("connect_cancel mutex");
            slot.replace((gen_id, tx))
        };
        let superseded = prev.is_some();
        if let Some((_, old_tx)) = prev {
            let _ = old_tx.send(true);
        }
        ConnectTicket {
            gen_id,
            cancel_rx,
            superseded,
        }
    }

    pub fn prepare_command(&self, cmd: &BridgeCommand) -> Option<ConnectTicket> {
        match cmd {
            BridgeCommand::Connect { .. } => Some(self.begin_connect_cancel()),
            BridgeCommand::Disconnect | BridgeCommand::ShutdownOnExit => {
                self.cancel_in_flight_connect();
                None
            }
            _ => None,
        }
    }

    fn clear_connect_cancel(&self, gen_id: u64) {
        let mut slot = self.connect_cancel.lock().expect("connect_cancel mutex");
        if slot.as_ref().is_some_and(|(id, _)| *id == gen_id) {
            *slot = None;
        }
    }

    fn cancel_in_flight_connect(&self) {
        let prev = self
            .connect_cancel
            .lock()
            .expect("connect_cancel mutex")
            .take();
        if let Some((_, tx)) = prev {
            let _ = tx.send(true);
        }
    }

    pub fn set_event_tx(&self, tx: mpsc::UnboundedSender<BridgeEvent>) {
        *self.event_tx.lock().expect("event_tx mutex") = Some(tx);
    }

    pub fn clear_event_tx(&self) {
        *self.event_tx.lock().expect("event_tx mutex") = None;
    }

    pub fn shutdown_tray(&self) {
        self.host.shutdown_tray();
    }

    pub fn sync_tray_for_tunnel(&self, status: TunnelStatusKind) {
        let visual = match status {
            TunnelStatusKind::Disconnected => TrayVisualState::Idle,
            TunnelStatusKind::Connecting | TunnelStatusKind::Verifying => {
                TrayVisualState::Connecting
            }
            TunnelStatusKind::Connected | TunnelStatusKind::Unverified => {
                TrayVisualState::Connected
            }
        };
        self.host.update_tray_state(visual);
    }

    async fn probe_warp(&self, profile: &mut WarpProfile) {
        if let Some(stub) = &self.warp_probe_override {
            stub(profile);
        } else {
            resolve_warp_endpoint(profile).await;
            let _ = probe_warp_pop_and_ping(profile).await;
        }
    }
}

fn offline_location(geo_country: Option<String>) -> UserLocationPayload {
    let code = geo_country
        .map(|s| s.trim().to_ascii_uppercase())
        .filter(|s| !s.is_empty());
    let (lat, lon) = match code.as_deref() {
        Some("VN") | None => (21.0278, 105.8342),
        Some("SG") => (1.3521, 103.8198),
        Some("JP") => (35.6762, 139.6503),
        Some("US") => (39.8283, -98.5795),
        _ => (14.0583, 108.2772),
    };
    UserLocationPayload {
        country: code.or_else(|| Some("VN".to_owned())),
        lat,
        lon,
    }
}

fn append_warp_node_if_missing(servers: &mut Vec<ServerNode>, warp: Option<&WarpProfile>) {
    let Some(wp) = warp else {
        return;
    };
    servers.retain(|s| !is_warp_server(s));
    servers.push(wp.to_server_node());
}

async fn query_service_status(
    pipe: &dyn PipeTransport,
) -> (ServiceHealthPayload, TunnelStatePayload, Option<TunnelHealthState>) {
    match pipe
        .send_request(&ServiceRequest::Status, PIPE_STATUS_TIMEOUT)
        .await
    {
        Ok(ServiceResponse::Status(health_state)) => {
            let payload = TunnelStatePayload::from_health_state(&health_state, None);
            (
                ServiceHealthPayload {
                    healthy: true,
                    error: None,
                },
                payload,
                Some(health_state),
            )
        }
        Ok(ServiceResponse::Ok) => (
            ServiceHealthPayload {
                healthy: true,
                error: None,
            },
            TunnelStatePayload::from_health_state(&TunnelHealthState::Disconnected, None),
            Some(TunnelHealthState::Disconnected),
        ),
        Ok(ServiceResponse::Error { message, .. }) => (
            ServiceHealthPayload {
                healthy: true,
                error: Some(message),
            },
            TunnelStatePayload::from_health_state(&TunnelHealthState::Disconnected, None),
            None,
        ),
        Err(PipeError::Unavailable(err)) => (
            ServiceHealthPayload {
                healthy: false,
                error: Some(err),
            },
            TunnelStatePayload::from_health_state(&TunnelHealthState::Disconnected, None),
            None,
        ),
        Err(err) => (
            ServiceHealthPayload {
                healthy: false,
                error: Some(err.to_string()),
            },
            TunnelStatePayload::from_health_state(&TunnelHealthState::Disconnected, None),
            None,
        ),
    }
}

fn is_active_warp_tunnel(info: &ActiveTunnelInfo, warp: Option<&WarpProfile>) -> bool {
    if info.server_name.contains("WARP") {
        return true;
    }
    if let Some(wp) = warp {
        return info.entry_ip == wp.endpoint_ip && info.x25519_pubkey == wp.peer_public_key;
    }
    false
}

pub async fn handle_command(
    state: &BridgeState,
    cmd: BridgeCommand,
    emit: &mut (dyn FnMut(BridgeEvent) + Send),
) {
    handle_command_with_ticket(state, cmd, None, emit).await;
}

pub async fn handle_command_with_ticket(
    state: &BridgeState,
    cmd: BridgeCommand,
    ticket: Option<ConnectTicket>,
    emit: &mut (dyn FnMut(BridgeEvent) + Send),
) {
    match cmd {
        BridgeCommand::Init => handle_init(state, emit).await,
        BridgeCommand::SrpLogin {
            username,
            password,
            two_factor,
            pending_session_id,
        } => handle_srp_login(state, username, password, two_factor, pending_session_id, emit).await,
        BridgeCommand::Logout => handle_logout(state, emit).await,
        BridgeCommand::ScanServers { fetch_location } => {
            handle_scan_servers(state, fetch_location, emit).await
        }
        BridgeCommand::Connect { server } => handle_connect(state, server, ticket, emit).await,
        BridgeCommand::Disconnect => handle_disconnect(state, emit).await,
        BridgeCommand::RefreshStatus => {
            let (health, mut tunnel, _) = query_service_status(state.pipe.as_ref()).await;
            resolve_cached_public_ip(state, &mut tunnel).await;
            emit(BridgeEvent::ServiceHealth {
                healthy: health.healthy,
                error: health.error,
            });
            state.sync_tray_for_tunnel(tunnel.status);
            emit(BridgeEvent::TunnelState(tunnel));
        }
        BridgeCommand::UpdateUiPrefs {
            ui_theme,
            animations_enabled,
        } => {
            let mut cfg = match state.store.load_client_config() {
                Ok(c) => c,
                Err(err) => {
                    emit(BridgeEvent::Error {
                        command: Some("update_ui_prefs".to_owned()),
                        message: format!("Không thể đọc cấu hình hiện tại: {err}"),
                    });
                    return;
                }
            };
            if let Some(theme) = ui_theme {
                cfg.ui_theme = theme;
            }
            if let Some(anim) = animations_enabled {
                cfg.animations_enabled = anim;
            }
            if let Err(err) = state.store.save_client_config(&cfg) {
                emit(BridgeEvent::Error {
                    command: Some("update_ui_prefs".to_owned()),
                    message: format!("Không thể lưu cấu hình giao diện: {err}"),
                });
                return;
            }
            emit(BridgeEvent::PrefsUpdated {
                ui_theme: cfg.ui_theme,
                animations_enabled: cfg.animations_enabled,
            });
        }
        BridgeCommand::WarpRegister => handle_warp_register(state, emit).await,
        BridgeCommand::WarpDelete => handle_warp_delete(state, emit).await,
        BridgeCommand::ImportWarpConf => handle_import_warp_conf(state, emit).await,
        BridgeCommand::ImportConfContent { kind, content } => {
            handle_import_conf_content(state, &kind, &content, emit).await
        }
        BridgeCommand::RefreshGameCatalog { force } => {
            handle_refresh_game_catalog(state, force, emit).await
        }
        BridgeCommand::SaveSettings {
            private_key,
            address,
            dns,
            port,
            animations_enabled,
            auto_check_update,
            debug_mode,
            custom_update_url,
            allow_lan_access,
            excluded_ips,
            ui_theme,
            startup_enabled,
            start_minimized,
        } => {
            handle_save_settings(
                state,
                SaveSettingsParams {
                    private_key,
                    address,
                    dns,
                    port,
                    animations_enabled,
                    auto_check_update,
                    debug_mode,
                    custom_update_url,
                    allow_lan_access,
                    excluded_ips,
                    ui_theme,
                    startup_enabled,
                    start_minimized,
                },
                emit,
            )
            .await
        }
        BridgeCommand::FetchWgKey => handle_fetch_wg_key(state, emit).await,
        BridgeCommand::ImportWgConf => handle_import_wg_conf(state, emit).await,
        BridgeCommand::ExportWgConf { server } => handle_export_wg_conf(state, server, emit).await,
        BridgeCommand::RepairService => handle_repair_service(state, emit).await,
        BridgeCommand::CheckUpdate { manual, custom_url } => {
            handle_check_update(state, manual, custom_url, emit).await
        }
        BridgeCommand::DownloadUpdate { info } => handle_download_update(state, info, emit).await,
        BridgeCommand::CancelUpdateDownload => {
            if let Some(tx) = state.update_cancel.lock().expect("update_cancel mutex").take() {
                let _ = tx.send(true);
            }
        }
        BridgeCommand::StartGameBenchmark {
            generation,
            game_id,
            server_id,
            candidates,
            user_location,
        } => {
            handle_start_game_benchmark(
                state,
                generation,
                &game_id,
                &server_id,
                candidates,
                user_location,
                emit,
            )
            .await
        }
        BridgeCommand::CancelGameBenchmark { generation } => {
            let mut guard = state.game_cancel.lock().expect("game_cancel mutex");
            if let Some((cur_gen, ref tx)) = *guard {
                if cur_gen == generation {
                    let _ = tx.send(true);
                    *guard = None;
                }
            }
        }
        BridgeCommand::OpenUrl { url } => {
            let host = Arc::clone(&state.host);
            if let Err(err) = tokio::task::spawn_blocking(move || host.open_https_url(&url))
                .await
                .unwrap_or_else(|e| Err(e.to_string()))
            {
                emit(BridgeEvent::Error {
                    command: Some("open_url".to_owned()),
                    message: err,
                });
            }
        }
        BridgeCommand::OpenLogFolder => {
            let host = Arc::clone(&state.host);
            if let Err(err) = tokio::task::spawn_blocking(move || host.open_log_folder())
                .await
                .unwrap_or_else(|e| Err(e.to_string()))
            {
                emit(BridgeEvent::Error {
                    command: Some("open_log_folder".to_owned()),
                    message: err,
                });
            }
        }
        BridgeCommand::OpenRealtimeLogCli => {
            let host = Arc::clone(&state.host);
            if let Err(err) = tokio::task::spawn_blocking(move || host.open_realtime_log_cli())
                .await
                .unwrap_or_else(|e| Err(e.to_string()))
            {
                emit(BridgeEvent::Error {
                    command: Some("open_realtime_log_cli".to_owned()),
                    message: err,
                });
            }
        }
        BridgeCommand::StartTray => handle_start_tray(state, emit).await,
        BridgeCommand::ShutdownOnExit => handle_shutdown_on_exit(state, emit).await,
    }
}

async fn resolve_cached_public_ip(state: &BridgeState, tunnel: &mut TunnelStatePayload) {
    if tunnel.status != TunnelStatusKind::Connected {
        *state.cached_public_ip.lock().expect("cached_public_ip mutex") = None;
        return;
    }
    let session_ts = tunnel
        .active_tunnel
        .as_ref()
        .map(|a| a.connected_at_unix)
        .unwrap_or(0);
    if let Some((cached_ts, ref ip)) = *state.cached_public_ip.lock().expect("cached_public_ip mutex") {
        if cached_ts == session_ts {
            tunnel.live_public_ip = Some(ip.clone());
            return;
        }
    }
    if let Ok(ip) = state.proton.fetch_public_ip().await {
        *state.cached_public_ip.lock().expect("cached_public_ip mutex") = Some((session_ts, ip.clone()));
        tunnel.live_public_ip = Some(ip);
    }
}

async fn handle_init(state: &BridgeState, emit: &mut (dyn FnMut(BridgeEvent) + Send)) {
    let cfg = state.store.load_client_config().unwrap_or_default();
    let accent = state.host.accent_color();
    let user_location = offline_location(state.host.geo_country_code());
    let account = state
        .store
        .load_auth_session()
        .ok()
        .flatten()
        .map(|(acc, _)| acc);
    let is_logged_in = account.is_some();
    let (_, mut servers) = ServerCacheManager::load(&state.cache_path);
    let warp = load_warp_profile(state.store.as_ref()).ok().flatten();
    append_warp_node_if_missing(&mut servers, warp.as_ref());

    let (service_health, mut tunnel_state, _) = query_service_status(state.pipe.as_ref()).await;
    let needs_ip_lookup = tunnel_state.status == TunnelStatusKind::Connected;
    if needs_ip_lookup {
        let session_ts = tunnel_state
            .active_tunnel
            .as_ref()
            .map(|a| a.connected_at_unix)
            .unwrap_or(0);
        if let Some((ts, ref ip)) = *state.cached_public_ip.lock().expect("cached_public_ip mutex") {
            if ts == session_ts {
                tunnel_state.live_public_ip = Some(ip.clone());
            }
        }
    }

    let startup_enabled = state.host.startup_enabled();
    let catalog = state.active_game_catalog_snapshot();
    emit(BridgeEvent::InitState {
        platform: state.host.platform_id().to_owned(),
        capabilities: state.host.capabilities(),
        game_catalog_meta: GameCatalogMetaPayload::from(&catalog.meta),
        is_logged_in,
        account,
        app_version: APP_VERSION.to_owned(),
        ui_theme: cfg.ui_theme,
        animations_enabled: cfg.animations_enabled,
        windows_accent_rgb: accent,
        user_location,
        servers,
        warp: warp.as_ref().map(WarpSummary::from),
        service_health,
        tunnel_state: tunnel_state.clone(),
        client_config: ClientConfigPayload::from(&cfg),
        startup_enabled,
        game_catalog: game_catalog_entries_payload(&catalog.games),
    });
    state.sync_tray_for_tunnel(tunnel_state.status);

    if needs_ip_lookup && tunnel_state.live_public_ip.is_none() {
        resolve_cached_public_ip(state, &mut tunnel_state).await;
        if tunnel_state.live_public_ip.is_some() {
            state.sync_tray_for_tunnel(tunnel_state.status);
            emit(BridgeEvent::TunnelState(tunnel_state));
        }
    }
}

fn format_login_error_message(err: &ApiError, is_two_factor: bool) -> String {
    let api_code = err.api_code();
    let http_status = err.http_status();
    let raw = err.to_string();
    let lower = raw.to_ascii_lowercase();

    if is_two_factor {
        if api_code == Some(8002) || lower.contains("invalid 2fa") || lower.contains("2fa") {
            return "Mã 2FA không hợp lệ, vui lòng thử lại.".to_owned();
        }
        return raw;
    }

    if api_code == Some(8002)
        || lower.contains("incorrect login credentials")
        || lower.contains("wrong password")
    {
        return "Sai mật khẩu, vui lòng thử lại.".to_owned();
    }

    if http_status == Some(429) || api_code == Some(2028) || lower.contains("too many requests") {
        return "Quá nhiều lần thử đăng nhập (429). Vui lòng đổi mạng hoặc đợi vài phút rồi thử lại.".to_owned();
    }

    raw
}

async fn handle_srp_login(
    state: &BridgeState,
    username: String,
    password: String,
    two_factor: String,
    pending_session_id: Option<String>,
    emit: &mut (dyn FnMut(BridgeEvent) + Send),
) {
    if let Some(pending_id) = pending_session_id {
        let pending = state
            .pending_2fa
            .lock()
            .expect("pending_2fa mutex")
            .get(&pending_id)
            .cloned();
        let Some((account, pending_session)) = pending else {
            emit(BridgeEvent::LoginError {
                title: "Phiên 2FA đã hết hạn".to_owned(),
                message: "Vui lòng nhập lại email và mật khẩu Proton để đăng nhập.".to_owned(),
                detail: "pending_session_id not found".to_owned(),
            });
            return;
        };
        emit(BridgeEvent::LoginStatus {
            text: "Đang xác minh mã 2FA...".to_owned(),
            level: NoticeLevelPayload::Info,
        });
        match state.proton.submit_2fa(&pending_session, &two_factor).await {
            Ok(completed) => {
                state
                    .pending_2fa
                    .lock()
                    .expect("pending_2fa mutex")
                    .remove(&pending_id);
                if let Err(err) = state.store.save_auth_session(&account, &completed) {
                    emit(BridgeEvent::LoginError {
                        title: "Lỗi lưu phiên".to_owned(),
                        message: "Không thể lưu phiên vào Windows Credential Manager.".to_owned(),
                        detail: err.to_string(),
                    });
                    return;
                }
                emit(BridgeEvent::LoginSuccess { account });
            }
            Err(err) => {
                if err.is_session_expired() {
                    state
                        .pending_2fa
                        .lock()
                        .expect("pending_2fa mutex")
                        .remove(&pending_id);
                }
                emit(BridgeEvent::LoginError {
                    title: "Xác thực 2FA thất bại".to_owned(),
                    message: format_login_error_message(&err, true),
                    detail: format!("{err:?}"),
                });
            }
        }
        return;
    }

    let trimmed_user = username.trim().to_owned();
    emit(BridgeEvent::LoginStatus {
        text: "Đang xác thực SRP với Proton...".to_owned(),
        level: NoticeLevelPayload::Info,
    });
    let first_outcome = match state.proton.login_srp(&trimmed_user, &password, None).await {
        Ok(outcome) => outcome,
        Err(err) => {
            emit(BridgeEvent::LoginError {
                title: "Đăng nhập thất bại".to_owned(),
                message: format_login_error_message(&err, false),
                detail: format!("{err:?}"),
            });
            return;
        }
    };

    let outcome = match first_outcome {
        LoginOutcome::NeedsHumanVerification { url, methods } => {
            emit(BridgeEvent::LoginStatus {
                text: "● Đang mở cửa sổ xác minh bảo mật (CAPTCHA)...".to_owned(),
                level: NoticeLevelPayload::Warning,
            });
            let challenge = HumanVerificationChallenge {
                url,
                methods: methods.clone(),
            };
            let solver = state.captcha_solver_override.clone();
            let token_res = if let Some(stub) = solver {
                stub(challenge)
            } else {
                let host = Arc::clone(&state.host);
                tokio::task::spawn_blocking(move || host.solve_captcha(challenge, CAPTCHA_TIMEOUT))
                    .await
                    .map_err(|e| format!("CAPTCHA task panicked: {e}"))
                    .and_then(|r| r)
            };

            let token = match token_res {
                Ok(tok) => tok,
                Err(msg) => {
                    emit(BridgeEvent::LoginCaptchaRequired { message: msg });
                    return;
                }
            };

            emit(BridgeEvent::LoginStatus {
                text: "● Đang hoàn tất đăng nhập sau xác minh CAPTCHA...".to_owned(),
                level: NoticeLevelPayload::Info,
            });
            let hv_token = HumanVerificationToken::new(token, &methods);
            match state
                .proton
                .login_srp(&trimmed_user, &password, Some(hv_token))
                .await
            {
                Ok(retried) => retried,
                Err(err) => {
                    emit(BridgeEvent::LoginError {
                        title: "Đăng nhập thất bại".to_owned(),
                        message: format_login_error_message(&err, false),
                        detail: format!("{err:?}"),
                    });
                    return;
                }
            }
        }
        other => other,
    };

    match outcome {
        LoginOutcome::Authenticated(_) => {
            emit(BridgeEvent::LoginSuccess {
                account: trimmed_user,
            });
        }
        LoginOutcome::NeedsTwoFactor(pending_session) => {
            if !two_factor.trim().is_empty() {
                match state.proton.submit_2fa(&pending_session, &two_factor).await {
                    Ok(completed) => {
                        if let Err(err) = state.store.save_auth_session(&trimmed_user, &completed) {
                            emit(BridgeEvent::LoginError {
                                title: "Lỗi lưu phiên".to_owned(),
                                message: "Không thể lưu phiên vào Windows Credential Manager."
                                    .to_owned(),
                                detail: err.to_string(),
                            });
                            return;
                        }
                        emit(BridgeEvent::LoginSuccess {
                            account: trimmed_user,
                        });
                        return;
                    }
                    Err(err) => {
                        emit(BridgeEvent::LoginError {
                            title: "Xác thực 2FA thất bại".to_owned(),
                            message: format_login_error_message(&err, true),
                            detail: format!("{err:?}"),
                        });
                        return;
                    }
                }
            }
            let id = format!(
                "2fa-{}",
                state.next_pending_id.fetch_add(1, Ordering::Relaxed)
            );
            state
                .pending_2fa
                .lock()
                .expect("pending_2fa mutex")
                .insert(id.clone(), (trimmed_user.clone(), pending_session));
            emit(BridgeEvent::LoginNeedsTwoFactor {
                account: trimmed_user,
                pending_session_id: id,
            });
        }
        LoginOutcome::NeedsHumanVerification { .. } => {
            emit(BridgeEvent::LoginCaptchaRequired {
                message: "Xác minh CAPTCHA không thành công hoặc Proton yêu cầu thử lại.".to_owned(),
            });
        }
    }
}

fn clear_proton_session_and_cache(state: &BridgeState) {
    if let Ok(Some(account)) = state.store.load_active_account() {
        let _ = state
            .store
            .delete_password(KEYRING_SERVICE_SRP, &session_username_key(&account));
    }
    let _ = state
        .store
        .delete_password(KEYRING_SERVICE_SRP, KEYRING_ACCOUNT_SRP);
    let _ = ServerCacheManager::clear(&state.cache_path);

    if let Ok(mut cfg) = state.store.load_client_config() {
        if cfg.expiration > 0 {
            cfg.private_key.clear();
            cfg.public_key.clear();
            cfg.expiration = 0;
            let _ = state.store.save_client_config(&cfg);
        }
    }
}

async fn handle_logout(state: &BridgeState, emit: &mut (dyn FnMut(BridgeEvent) + Send)) {
    let warp = load_warp_profile(state.store.as_ref()).ok().flatten();
    let (_, _, raw_health) = query_service_status(state.pipe.as_ref()).await;
    if let Some(health) = raw_health {
        match health {
            TunnelHealthState::Connecting => {
                emit(BridgeEvent::Error {
                    command: Some("logout".to_owned()),
                    message: "Đang thiết lập kết nối VPN, vui lòng chờ hoàn tất rồi thử đăng xuất lại."
                        .to_owned(),
                });
                return;
            }
            TunnelHealthState::Verifying(info)
            | TunnelHealthState::Connected(info)
            | TunnelHealthState::Unverified { info, .. } => {
                if !is_active_warp_tunnel(&info, warp.as_ref()) {
                    if let Err(err) = state
                        .pipe
                        .send_request(&ServiceRequest::Disconnect, PIPE_CONTROL_TIMEOUT)
                        .await
                    {
                        emit(BridgeEvent::Error {
                            command: Some("logout".to_owned()),
                            message: format!("Không thể ngắt kết nối Proton VPN trước khi đăng xuất: {err}"),
                        });
                        return;
                    }
                    *state.cached_public_ip.lock().expect("cached_public_ip mutex") = None;
                    state.sync_tray_for_tunnel(TunnelStatusKind::Disconnected);
                    emit(BridgeEvent::TunnelState(
                        TunnelStatePayload::from_health_state(&TunnelHealthState::Disconnected, None),
                    ));
                }
            }
            TunnelHealthState::Disconnected => {}
        }
    }

    clear_proton_session_and_cache(state);

    let mut servers = Vec::new();
    append_warp_node_if_missing(&mut servers, warp.as_ref());
    emit(BridgeEvent::LoggedOut { servers });
}

async fn handle_scan_servers(
    state: &BridgeState,
    fetch_location: bool,
    emit: &mut (dyn FnMut(BridgeEvent) + Send),
) {
    let mut warp = load_warp_profile(state.store.as_ref()).ok().flatten();
    let has_session = state.store.load_auth_session().ok().flatten().is_some();

    if !has_session {
        if let Some(ref mut wp) = warp {
            emit(BridgeEvent::ScanProgress {
                text: "● Đang kiểm tra PoP & ping Cloudflare WARP...".to_owned(),
                progress: None,
            });
            state.probe_warp(wp).await;
            let _ = save_warp_profile(state.store.as_ref(), wp);
            emit(BridgeEvent::ScanComplete {
                servers: vec![wp.to_server_node()],
                user_location: None,
                from_cache: false,
                warning: None,
            });
            return;
        }
        emit(BridgeEvent::ScanNeedsLogin {
            message: "Vui lòng đăng nhập Proton VPN hoặc kích hoạt Cloudflare WARP.".to_owned(),
        });
        return;
    }

    emit(BridgeEvent::ScanProgress {
        text: "● Đang lấy danh sách máy chủ Proton VPN...".to_owned(),
        progress: None,
    });
    match state.proton.fetch_logicals_raw().await {
        Ok((raw_payload, mut servers)) => {
            let detected_location = if fetch_location {
                state
                    .proton
                    .fetch_user_location()
                    .await
                    .ok()
                    .map(|loc| UserLocationPayload::from(&loc))
            } else {
                None
            };

            let mut last_emit = Instant::now() - Duration::from_secs(1);
            ping_servers(
                &mut servers,
                DEFAULT_PING_TIMEOUT_MS,
                DEFAULT_PING_WORKERS,
                |cur, total| {
                    if cur == 0 || cur == total || last_emit.elapsed() >= Duration::from_millis(100)
                    {
                        last_emit = Instant::now();
                        let pct = if total > 0 {
                            cur as f32 / total as f32
                        } else {
                            1.0
                        };
                        let pct_int = (pct * 100.0).round() as usize;
                        emit(BridgeEvent::ScanProgress {
                            text: format!("● Đang đo ping: {cur}/{total} máy chủ ({pct_int}%)..."),
                            progress: Some(pct),
                        });
                    }
                },
            )
            .await;

            if let Err(err) =
                ServerCacheManager::save(&state.cache_path, Some(&raw_payload), &servers)
            {
                debug!(error = %err, "failed saving servers cache");
            }
            if let Some(ref mut wp) = warp {
                emit(BridgeEvent::ScanProgress {
                    text: "● Đang đo ping Cloudflare WARP...".to_owned(),
                    progress: Some(0.98),
                });
                state.probe_warp(wp).await;
                let _ = save_warp_profile(state.store.as_ref(), wp);
                append_warp_node_if_missing(&mut servers, Some(wp));
            }
            emit(BridgeEvent::ScanComplete {
                servers,
                user_location: detected_location,
                from_cache: false,
                warning: None,
            });
        }
        Err(ApiError::NotAuthenticated) => {
            clear_proton_session_and_cache(state);
            if let Some(ref mut wp) = warp {
                state.probe_warp(wp).await;
                let _ = save_warp_profile(state.store.as_ref(), wp);
                let node = wp.to_server_node();
                emit(BridgeEvent::LoggedOut {
                    servers: vec![node.clone()],
                });
                emit(BridgeEvent::ScanComplete {
                    servers: vec![node],
                    user_location: None,
                    from_cache: false,
                    warning: Some("Chưa có phiên đăng nhập Proton; chỉ hiển thị Cloudflare WARP.".to_owned()),
                });
            } else {
                emit(BridgeEvent::ScanNeedsLogin {
                    message: "Chưa có phiên đăng nhập Proton.".to_owned(),
                });
            }
        }
        Err(err) if err.is_session_expired() => {
            clear_proton_session_and_cache(state);
            if let Some(ref mut wp) = warp {
                state.probe_warp(wp).await;
                let _ = save_warp_profile(state.store.as_ref(), wp);
                let node = wp.to_server_node();
                emit(BridgeEvent::LoggedOut {
                    servers: vec![node.clone()],
                });
                emit(BridgeEvent::ScanComplete {
                    servers: vec![node],
                    user_location: None,
                    from_cache: false,
                    warning: Some(format!("Phiên Proton đã hết hạn ({err}); đang giữ Cloudflare WARP.")),
                });
            } else {
                emit(BridgeEvent::ScanNeedsLogin {
                    message: format!("Phiên đăng nhập Proton đã hết hạn: {err}"),
                });
            }
        }
        Err(err) => {
            warn!(error = %err, "fetch_logicals_raw failed");
            let (_, mut cached) = ServerCacheManager::load(&state.cache_path);
            if !cached.is_empty() {
                append_warp_node_if_missing(&mut cached, warp.as_ref());
                emit(BridgeEvent::ScanComplete {
                    servers: cached,
                    user_location: None,
                    from_cache: true,
                    warning: Some(format!("Dùng cache cục bộ do lỗi mạng: {err}")),
                });
            } else {
                emit(BridgeEvent::ScanError {
                    message: "Không thể lấy danh sách máy chủ Proton VPN.".to_owned(),
                    detail: err.to_string(),
                });
            }
        }
    }
}

struct ConnectCancelGuard<'a> {
    state: &'a BridgeState,
    gen_id: u64,
}

impl Drop for ConnectCancelGuard<'_> {
    fn drop(&mut self) {
        self.state.clear_connect_cancel(self.gen_id);
    }
}

fn warp_retry_ports(base_port: u16) -> [u16; 4] {
    let primary = if base_port == 0 {
        freeton_core::warp::WARP_DEFAULT_PORT
    } else {
        base_port
    };
    match primary {
        2408 => [2408, 2408, 500, 4500],
        500 => [500, 500, 2408, 4500],
        4500 => [4500, 4500, 2408, 500],
        other => [other, other, 2408, 4500],
    }
}

fn emit_connect_failure(
    state: &BridgeState,
    message: String,
    emit: &mut (dyn FnMut(BridgeEvent) + Send),
) {
    emit(BridgeEvent::Error {
        command: Some("connect".to_owned()),
        message,
    });
    state.sync_tray_for_tunnel(TunnelStatusKind::Disconnected);
    emit(BridgeEvent::TunnelState(
        TunnelStatePayload::from_health_state(&TunnelHealthState::Disconnected, None),
    ));
}

async fn finish_connect_ok(
    state: &BridgeState,
    spec: ValidatedTunnelSpec,
    cancel_rx: &watch::Receiver<bool>,
    emit: &mut (dyn FnMut(BridgeEvent) + Send),
) {
    let (health, mut tunnel, raw_health) = query_service_status(state.pipe.as_ref()).await;
    if *cancel_rx.borrow() {
        return;
    }
    if state.host.needs_engine_dns_verification() {
        match raw_health {
            Some(TunnelHealthState::Verifying(info)) => {
                finish_connect_status(state, TunnelHealthState::Verifying(info), cancel_rx, emit)
                    .await;
                return;
            }
            Some(TunnelHealthState::Connected(info)) => {
                // Re-verify DNS on Android before trusting Connected status.
                finish_connect_status(state, TunnelHealthState::Verifying(info), cancel_rx, emit)
                    .await;
                return;
            }
            Some(other @ TunnelHealthState::Unverified { .. }) => {
                finish_connect_status(state, other, cancel_rx, emit).await;
                return;
            }
            _ => {
                emit(BridgeEvent::ServiceHealth {
                    healthy: health.healthy,
                    error: health.error,
                });
                emit_connect_failure(
                    state,
                    "Đường hầm VPN chưa xác nhận bắt tay hợp lệ. Vui lòng thử lại hoặc đổi máy chủ."
                        .to_owned(),
                    emit,
                );
                return;
            }
        }
    }
    if tunnel.status == TunnelStatusKind::Disconnected {
        let fallback = ActiveTunnelInfo {
            server_name: spec.server_name,
            country: spec.country,
            entry_ip: spec.entry_ip,
            x25519_pubkey: spec.server_pubkey,
            address: spec.address,
            dns: spec.dns,
            port: spec.port,
            connected_at_unix: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_secs() as i64)
                .unwrap_or(0),
        };
        tunnel = TunnelStatePayload::from_health_state(
            &TunnelHealthState::Connected(fallback),
            None,
        );
    }
    emit(BridgeEvent::ServiceHealth {
        healthy: health.healthy,
        error: health.error,
    });
    state.sync_tray_for_tunnel(tunnel.status);
    emit(BridgeEvent::TunnelState(tunnel.clone()));
    if tunnel.status == TunnelStatusKind::Connected {
        resolve_cached_public_ip(state, &mut tunnel).await;
        if !*cancel_rx.borrow() && tunnel.live_public_ip.is_some() {
            emit(BridgeEvent::TunnelState(tunnel));
        }
    }
}

async fn finish_connect_status(
    state: &BridgeState,
    health_state: TunnelHealthState,
    cancel_rx: &watch::Receiver<bool>,
    emit: &mut (dyn FnMut(BridgeEvent) + Send),
) {
    if *cancel_rx.borrow() {
        return;
    }
    let effective_state = match health_state {
        TunnelHealthState::Verifying(ref info) if state.host.needs_engine_dns_verification() => {
            // Emit Verifying immediately so the user sees honest progress before DNS verification.
            let verifying_payload = TunnelStatePayload::from_health_state(&health_state, None);
            state.sync_tray_for_tunnel(verifying_payload.status);
            emit(BridgeEvent::TunnelState(verifying_payload));

            let addr = info.address.clone();
            let dns = info.dns.clone();
            let ok = state.verify_dns_through_tunnel(&addr, &dns, Duration::from_secs(4));
            if *cancel_rx.borrow() {
                return;
            }
            let next_state = if ok {
                TunnelHealthState::Connected(info.clone())
            } else {
                TunnelHealthState::Unverified {
                    info: info.clone(),
                    reason: "Đã bắt tay WireGuard nhưng không nhận được phản hồi DNS qua đường hầm. Hãy thử lại hoặc đổi máy chủ.".to_owned(),
                }
            };
            state.host.sync_verified_tunnel_state(&next_state);
            next_state
        }
        other => other,
    };

    let mut tunnel = TunnelStatePayload::from_health_state(&effective_state, None);
    state.sync_tray_for_tunnel(tunnel.status);
    emit(BridgeEvent::TunnelState(tunnel.clone()));
    if tunnel.status == TunnelStatusKind::Connected {
        resolve_cached_public_ip(state, &mut tunnel).await;
        if !*cancel_rx.borrow() && tunnel.live_public_ip.is_some() {
            emit(BridgeEvent::TunnelState(tunnel));
        }
    }
}

async fn sleep_cancelable(dur: Duration, cancel_rx: &mut watch::Receiver<bool>) -> bool {
    if *cancel_rx.borrow() {
        return false;
    }
    if dur.is_zero() {
        return true;
    }
    tokio::select! {
        biased;
        _ = cancel_rx.changed() => false,
        _ = tokio::time::sleep(dur) => !*cancel_rx.borrow(),
    }
}

async fn handle_warp_connect(
    state: &BridgeState,
    server: ServerNode,
    cancel_rx: &mut watch::Receiver<bool>,
    emit: &mut (dyn FnMut(BridgeEvent) + Send),
) {
    let Ok(Some(base_wp)) = load_warp_profile(state.store.as_ref()) else {
        emit_connect_failure(state, "Chưa có hồ sơ Cloudflare WARP.".to_owned(), emit);
        return;
    };
    let cfg = state.store.load_client_config().unwrap_or_default();
    let ports = warp_retry_ports(base_wp.endpoint_port);
    let total = ports.len();

    for (idx, port) in ports.into_iter().enumerate() {
        if *cancel_rx.borrow() {
            return;
        }
        if idx > 0 {
            emit(BridgeEvent::TunnelState(TunnelStatePayload {
                status: TunnelStatusKind::Connecting,
                active_tunnel: None,
                reason: Some(format!(
                    "Đang thử lại WARP (lần {}/{total} • cổng {port})...",
                    idx + 1
                )),
                live_public_ip: None,
            }));
        }

        let mut wp = base_wp.clone();
        wp.endpoint_port = port;
        let spec = match validate_and_build_warp_conf(&server, &wp, &cfg) {
            Ok((spec, _)) => spec,
            Err(err) => {
                emit_connect_failure(state, err.to_string(), emit);
                return;
            }
        };

        let req = ServiceRequest::Connect(spec.clone());
        let attempt_res = tokio::select! {
            biased;
            _ = cancel_rx.changed() => return,
            res = state.pipe.send_request(&req, PIPE_CONNECT_TIMEOUT) => Some(res),
            _ = tokio::time::sleep(state.warp_attempt_timeout) => None,
        };

        match attempt_res {
            Some(Ok(ServiceResponse::Ok)) => {
                finish_connect_ok(state, spec, cancel_rx, emit).await;
                return;
            }
            Some(Ok(ServiceResponse::Status(health_state))) => {
                finish_connect_status(state, health_state, cancel_rx, emit).await;
                return;
            }
            Some(Ok(ServiceResponse::Error { code, message })) => {
                if *cancel_rx.borrow() {
                    return;
                }
                let retryable = matches!(code.as_str(), "HANDSHAKE_TIMEOUT" | "DNS_FAILED");
                if retryable && idx + 1 < total {
                    if !sleep_cancelable(state.warp_retry_delay, cancel_rx).await {
                        return;
                    }
                    continue;
                }
                emit_connect_failure(state, message, emit);
                return;
            }
            Some(Err(PipeError::Unavailable(err))) => {
                if *cancel_rx.borrow() {
                    return;
                }
                emit(BridgeEvent::ServiceHealth {
                    healthy: false,
                    error: Some(err.clone()),
                });
                emit_connect_failure(
                    state,
                    format!("Dịch vụ FreetonVPNService chưa sẵn sàng: {err}"),
                    emit,
                );
                return;
            }
            Some(Err(err)) => {
                if *cancel_rx.borrow() {
                    return;
                }
                if idx + 1 < total {
                    let _ = tokio::select! {
                        biased;
                        _ = cancel_rx.changed() => return,
                        _ = state.pipe.send_request(&ServiceRequest::Disconnect, PIPE_CONTROL_TIMEOUT) => {},
                    };
                    if !sleep_cancelable(state.warp_retry_delay, cancel_rx).await {
                        return;
                    }
                    continue;
                }
                emit_connect_failure(state, err.to_string(), emit);
                return;
            }
            None => {
                // Early timeout on stuck WARP handshake -> cancel in-flight service attempt cleanly.
                let _ = tokio::select! {
                    biased;
                    _ = cancel_rx.changed() => return,
                    _ = state.pipe.send_request(&ServiceRequest::Disconnect, PIPE_CONTROL_TIMEOUT) => {},
                };
                if *cancel_rx.borrow() {
                    return;
                }
                if idx + 1 < total {
                    if !sleep_cancelable(state.warp_retry_delay, cancel_rx).await {
                        return;
                    }
                    continue;
                }
                emit_connect_failure(
                    state,
                    format!(
                        "Cloudflare WARP không phản hồi handshake sau {total} lần thử. Vui lòng thử lại hoặc chọn máy chủ khác."
                    ),
                    emit,
                );
                return;
            }
        }
    }
}

async fn handle_connect(
    state: &BridgeState,
    server: ServerNode,
    ticket: Option<ConnectTicket>,
    emit: &mut (dyn FnMut(BridgeEvent) + Send),
) {
    let ConnectTicket {
        gen_id,
        mut cancel_rx,
        superseded,
    } = ticket.unwrap_or_else(|| state.begin_connect_cancel());
    let _guard = ConnectCancelGuard { state, gen_id };

    if *cancel_rx.borrow() {
        return;
    }

    state.sync_tray_for_tunnel(TunnelStatusKind::Connecting);
    emit(BridgeEvent::TunnelState(
        TunnelStatePayload::from_health_state(&TunnelHealthState::Connecting, None),
    ));

    let _op_guard = tokio::select! {
        biased;
        _ = cancel_rx.changed() => return,
        guard = state.tunnel_op_lock.lock() => guard,
    };
    if *cancel_rx.borrow() {
        return;
    }
    if superseded {
        // Pre-cancel any in-flight attempt inside FreetonVPNService so it doesn't stall 20s on mutation_lock.
        let _ = tokio::select! {
            biased;
            _ = cancel_rx.changed() => return,
            _ = state.pipe.send_request(&ServiceRequest::Disconnect, PIPE_CONTROL_TIMEOUT) => {},
        };
        if *cancel_rx.borrow() {
            return;
        }
    }

    if is_warp_server(&server) {
        handle_warp_connect(state, server, &mut cancel_rx, emit).await;
        return;
    }

    let config = match state.proton.ensure_wg_key(false).await {
        Ok(cfg) => cfg,
        Err(err) => {
            if !*cancel_rx.borrow() {
                emit_connect_failure(
                    state,
                    format!("Không thể cấp khóa WireGuard: {err}"),
                    emit,
                );
            }
            return;
        }
    };
    let spec = match validate_and_build_conf(&server, &config) {
        Ok((spec, _)) => spec,
        Err(err) => {
            if !*cancel_rx.borrow() {
                emit_connect_failure(state, err.to_string(), emit);
            }
            return;
        }
    };

    let req = ServiceRequest::Connect(spec.clone());
    let pipe_res = tokio::select! {
        biased;
        _ = cancel_rx.changed() => return,
        res = state.pipe.send_request(&req, PIPE_CONNECT_TIMEOUT) => res,
    };
    match pipe_res {
        Ok(ServiceResponse::Ok) => {
            finish_connect_ok(state, spec, &cancel_rx, emit).await;
        }
        Ok(ServiceResponse::Status(health_state)) => {
            finish_connect_status(state, health_state, &cancel_rx, emit).await;
        }
        Ok(ServiceResponse::Error { message, .. }) => {
            if !*cancel_rx.borrow() {
                emit_connect_failure(state, message, emit);
            }
        }
        Err(PipeError::Unavailable(err)) => {
            if !*cancel_rx.borrow() {
                emit(BridgeEvent::ServiceHealth {
                    healthy: false,
                    error: Some(err.clone()),
                });
                emit_connect_failure(
                    state,
                    format!("Dịch vụ FreetonVPNService chưa sẵn sàng: {err}"),
                    emit,
                );
            }
        }
        Err(err) => {
            if !*cancel_rx.borrow() {
                emit_connect_failure(state, err.to_string(), emit);
            }
        }
    }
}

async fn handle_disconnect(state: &BridgeState, emit: &mut (dyn FnMut(BridgeEvent) + Send)) {
    state.cancel_in_flight_connect();
    let _op_guard = state.tunnel_op_lock.lock().await;
    match state
        .pipe
        .send_request(&ServiceRequest::Disconnect, PIPE_CONTROL_TIMEOUT)
        .await
    {
        Ok(_) => {
            let (health, tunnel, _) = query_service_status(state.pipe.as_ref()).await;
            emit(BridgeEvent::ServiceHealth {
                healthy: health.healthy,
                error: health.error,
            });
            state.sync_tray_for_tunnel(tunnel.status);
            emit(BridgeEvent::TunnelState(tunnel));
        }
        Err(PipeError::Unavailable(err)) => {
            emit(BridgeEvent::ServiceHealth {
                healthy: false,
                error: Some(err.clone()),
            });
            state.sync_tray_for_tunnel(TunnelStatusKind::Disconnected);
            emit(BridgeEvent::TunnelState(
                TunnelStatePayload::from_health_state(&TunnelHealthState::Disconnected, None),
            ));
        }
        Err(err) => {
            emit(BridgeEvent::Error {
                command: Some("disconnect".to_owned()),
                message: err.to_string(),
            });
        }
    }
}

async fn handle_warp_register(state: &BridgeState, emit: &mut (dyn FnMut(BridgeEvent) + Send)) {
    let existing = load_warp_profile(state.store.as_ref()).ok().flatten();
    match register_warp_profile().await {
        Ok(mut profile) => {
            state.probe_warp(&mut profile).await;
            if let Err(err) = save_warp_profile(state.store.as_ref(), &profile) {
                emit(BridgeEvent::WarpUpdated {
                    warp: existing.as_ref().map(WarpSummary::from),
                    server_node: existing.as_ref().map(WarpProfile::to_server_node),
                    error: Some(format!("Không thể lưu WARP: {err}")),
                    notice: None,
                });
                return;
            }
            let node = profile.to_server_node();
            let brand = profile.display_brand().to_owned();
            emit(BridgeEvent::WarpUpdated {
                warp: Some(WarpSummary::from(&profile)),
                server_node: Some(node),
                error: None,
                notice: Some(format!("Đã kích hoạt {brand} thành công!")),
            });
        }
        Err(err) => {
            emit(BridgeEvent::WarpUpdated {
                warp: existing.as_ref().map(WarpSummary::from),
                server_node: existing.as_ref().map(WarpProfile::to_server_node),
                error: Some(err),
                notice: None,
            });
        }
    }
}

async fn handle_warp_delete(state: &BridgeState, emit: &mut (dyn FnMut(BridgeEvent) + Send)) {
    let warp = load_warp_profile(state.store.as_ref()).ok().flatten();
    let (_, _, raw_health) = query_service_status(state.pipe.as_ref()).await;
    if let Some(health) = raw_health {
        let active_warp = match health {
            TunnelHealthState::Connecting => true,
            TunnelHealthState::Verifying(info)
            | TunnelHealthState::Connected(info)
            | TunnelHealthState::Unverified { info, .. } => is_active_warp_tunnel(&info, warp.as_ref()),
            TunnelHealthState::Disconnected => false,
        };
        if active_warp {
            emit(BridgeEvent::WarpUpdated {
                warp: warp.as_ref().map(WarpSummary::from),
                server_node: warp.as_ref().map(WarpProfile::to_server_node),
                error: Some("Vui lòng ngắt kết nối Cloudflare WARP trước khi xóa hồ sơ.".to_owned()),
                notice: None,
            });
            return;
        }
    }

    if let Err(err) = delete_warp_profile(state.store.as_ref()) {
        emit(BridgeEvent::WarpUpdated {
            warp: warp.as_ref().map(WarpSummary::from),
            server_node: warp.as_ref().map(WarpProfile::to_server_node),
            error: Some(format!("Không thể xóa WARP: {err}")),
            notice: None,
        });
        return;
    }
    emit(BridgeEvent::WarpUpdated {
        warp: None,
        server_node: None,
        error: None,
        notice: Some("Đã xóa hồ sơ Cloudflare WARP.".to_owned()),
    });
}

async fn handle_refresh_game_catalog(
    state: &BridgeState,
    force: bool,
    emit: &mut (dyn FnMut(BridgeEvent) + Send),
) {
    let now_unix = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let current = state.active_game_catalog_snapshot();
    if !force && !is_catalog_stale(&current.meta, now_unix) {
        return;
    }
    let platform = state.host.game_platform_tag();
    let res = fetch_and_cache_remote_catalog(
        state.game_catalog_url_override.as_deref(),
        &state.game_catalog_cache_path,
        platform,
        current.meta.etag.as_deref(),
    )
    .await;

    match res {
        Ok(RemoteCatalogOutcome::Updated(loaded)) => {
            let rev = loaded.meta.revision;
            let meta = GameCatalogMetaPayload::from(&loaded.meta);
            let games = game_catalog_entries_payload(&loaded.games);
            *state
                .active_game_catalog
                .lock()
                .expect("active_game_catalog mutex") = loaded;
            emit(BridgeEvent::GameCatalogUpdated {
                game_catalog: games,
                meta,
                notice: if force {
                    Some(format!("Đã cập nhật danh mục game (rev {rev})."))
                } else {
                    None
                },
            });
        }
        Ok(RemoteCatalogOutcome::NotModified { checked_unix }) => {
            let mut guard = state
                .active_game_catalog
                .lock()
                .expect("active_game_catalog mutex");
            guard.meta.last_checked_unix = checked_unix;
            let meta = GameCatalogMetaPayload::from(&guard.meta);
            let games = game_catalog_entries_payload(&guard.games);
            drop(guard);
            if force {
                emit(BridgeEvent::GameCatalogUpdated {
                    game_catalog: games,
                    meta,
                    notice: Some("Danh mục game đã là bản mới nhất.".to_owned()),
                });
            }
        }
        Err(err) => {
            if force {
                let meta = GameCatalogMetaPayload::from(&current.meta);
                let games = game_catalog_entries_payload(&current.games);
                emit(BridgeEvent::GameCatalogUpdated {
                    game_catalog: games,
                    meta,
                    notice: Some(format!(
                        "Không thể tải danh mục mới — đang giữ bản lưu gần nhất ({err})"
                    )),
                });
            }
        }
    }
}

async fn apply_warp_conf_content(
    state: &BridgeState,
    filename: &str,
    content: &str,
    existing: Option<&WarpProfile>,
    emit: &mut (dyn FnMut(BridgeEvent) + Send),
) {
    match parse_warp_conf(content) {
        Ok(mut profile) => {
            state.probe_warp(&mut profile).await;
            if let Err(err) = save_warp_profile(state.store.as_ref(), &profile) {
                emit(BridgeEvent::WarpUpdated {
                    warp: existing.map(WarpSummary::from),
                    server_node: existing.map(WarpProfile::to_server_node),
                    error: Some(format!("Không lưu được cấu hình WARP: {err}")),
                    notice: None,
                });
                return;
            }
            let brand = profile.display_brand().to_owned();
            let colo_desc = profile
                .colo
                .as_deref()
                .map(|c| format!(" • PoP {c}"))
                .unwrap_or_default();
            let node = profile.to_server_node();
            emit(BridgeEvent::WarpUpdated {
                warp: Some(WarpSummary::from(&profile)),
                server_node: Some(node),
                error: None,
                notice: Some(format!("Đã nạp {brand} từ {filename}{colo_desc}!")),
            });
        }
        Err(err) => {
            emit(BridgeEvent::WarpUpdated {
                warp: existing.map(WarpSummary::from),
                server_node: existing.map(WarpProfile::to_server_node),
                error: Some(err),
                notice: None,
            });
        }
    }
}

async fn handle_import_conf_content(
    state: &BridgeState,
    kind: &str,
    content: &str,
    emit: &mut (dyn FnMut(BridgeEvent) + Send),
) {
    match kind.trim().to_ascii_lowercase().as_str() {
        "warp" => {
            let existing = load_warp_profile(state.store.as_ref()).ok().flatten();
            apply_warp_conf_content(state, "tệp .conf", content, existing.as_ref(), emit).await;
        }
        "wg" => match parse_wireguard_conf(content) {
            Ok(parsed) => {
                emit(BridgeEvent::WgConfImported {
                    private_key: parsed.private_key,
                    address: parsed.address,
                    dns: parsed.dns,
                    cancelled: false,
                    error: None,
                });
            }
            Err(err) => {
                emit(BridgeEvent::WgConfImported {
                    private_key: String::new(),
                    address: None,
                    dns: None,
                    cancelled: false,
                    error: Some(err),
                });
            }
        },
        other => {
            emit(BridgeEvent::Error {
                command: Some("import_conf_content".to_owned()),
                message: format!("Loại cấu hình .conf không hợp lệ: {other}"),
            });
        }
    }
}

async fn handle_import_warp_conf(state: &BridgeState, emit: &mut (dyn FnMut(BridgeEvent) + Send)) {
    let existing = load_warp_profile(state.store.as_ref()).ok().flatten();
    let host = Arc::clone(&state.host);
    let picked = tokio::task::spawn_blocking(move || {
        host.pick_conf_content("Chọn file Cloudflare WARP / wgcf (.conf)", "warp")
    })
    .await;

    match picked {
        Ok(Ok(Some((filename, content)))) => {
            apply_warp_conf_content(state, &filename, &content, existing.as_ref(), emit).await;
        }
        Ok(Ok(None)) => {
            emit(BridgeEvent::WarpUpdated {
                warp: existing.as_ref().map(WarpSummary::from),
                server_node: existing.as_ref().map(WarpProfile::to_server_node),
                error: None,
                notice: None,
            });
        }
        Ok(Err(err)) => {
            emit(BridgeEvent::WarpUpdated {
                warp: existing.as_ref().map(WarpSummary::from),
                server_node: existing.as_ref().map(WarpProfile::to_server_node),
                error: Some(err),
                notice: None,
            });
        }
        Err(err) => {
            emit(BridgeEvent::WarpUpdated {
                warp: existing.as_ref().map(WarpSummary::from),
                server_node: existing.as_ref().map(WarpProfile::to_server_node),
                error: Some(err.to_string()),
                notice: None,
            });
        }
    }
}

struct SaveSettingsParams {
    private_key: String,
    address: String,
    dns: String,
    port: String,
    animations_enabled: bool,
    auto_check_update: bool,
    debug_mode: bool,
    custom_update_url: String,
    allow_lan_access: bool,
    excluded_ips: String,
    ui_theme: freeton_core::storage::UiThemeMode,
    startup_enabled: Option<bool>,
    start_minimized: bool,
}

async fn handle_save_settings(
    state: &BridgeState,
    params: SaveSettingsParams,
    emit: &mut (dyn FnMut(BridgeEvent) + Send),
) {
    let mut cfg = match state.store.load_client_config() {
        Ok(c) => c,
        Err(err) => {
            emit(BridgeEvent::Error {
                command: Some("save_settings".to_owned()),
                message: format!("Không thể đọc cấu hình hiện tại: {err}"),
            });
            return;
        }
    };

    let priv_trimmed = params.private_key.trim();
    if !priv_trimmed.is_empty() {
        if let Err(err) = validate_wg_key("PrivateKey", priv_trimmed) {
            emit(BridgeEvent::Error {
                command: Some("save_settings".to_owned()),
                message: err.to_string(),
            });
            return;
        }
    }

    let addr = match validate_address_list(&params.address) {
        Ok(v) => v,
        Err(err) => {
            emit(BridgeEvent::Error {
                command: Some("save_settings".to_owned()),
                message: err.to_string(),
            });
            return;
        }
    };
    let dns = match validate_dns_list(&params.dns) {
        Ok(v) => v,
        Err(err) => {
            emit(BridgeEvent::Error {
                command: Some("save_settings".to_owned()),
                message: err.to_string(),
            });
            return;
        }
    };
    let port = match validate_port_str(&params.port) {
        Ok(p) => p.to_string(),
        Err(err) => {
            emit(BridgeEvent::Error {
                command: Some("save_settings".to_owned()),
                message: err.to_string(),
            });
            return;
        }
    };
    let excluded = match validate_excluded_ips_list(&params.excluded_ips) {
        Ok(v) => v,
        Err(err) => {
            emit(BridgeEvent::Error {
                command: Some("save_settings".to_owned()),
                message: err.to_string(),
            });
            return;
        }
    };
    let custom_url_trimmed = params.custom_update_url.trim();
    let custom_update_url = if custom_url_trimmed.is_empty() {
        String::new()
    } else {
        match validate_manifest_url(custom_url_trimmed) {
            Ok(v) => v,
            Err(err) => {
                emit(BridgeEvent::Error {
                    command: Some("save_settings".to_owned()),
                    message: err.to_string(),
                });
                return;
            }
        }
    };

    if priv_trimmed != cfg.private_key.trim() {
        cfg.private_key = priv_trimmed.to_owned();
        cfg.public_key.clear();
        cfg.expiration = 0;
    }
    cfg.address = addr;
    cfg.dns = dns;
    cfg.port = port;
    cfg.animations_enabled = params.animations_enabled;
    cfg.auto_check_update = params.auto_check_update;
    cfg.debug_mode = params.debug_mode;
    cfg.custom_update_url = custom_update_url;
    cfg.allow_lan_access = params.allow_lan_access;
    cfg.excluded_ips = excluded;
    let prev_start_minimized = cfg.start_minimized;
    cfg.ui_theme = params.ui_theme;
    cfg.start_minimized = params.start_minimized;

    if let Err(err) = state.store.save_client_config(&cfg) {
        emit(BridgeEvent::Error {
            command: Some("save_settings".to_owned()),
            message: format!("Không thể lưu cấu hình: {err}"),
        });
        return;
    }

    let mut warning = None;
    let mut final_startup = state.host.startup_enabled();
    let start_minimized_changed = prev_start_minimized != cfg.start_minimized;
    if state.host.capabilities().windows_startup {
        if let Some(want_startup) = params.startup_enabled {
            if let Err(err) = state.host.set_startup_enabled(want_startup, cfg.start_minimized) {
                warning = Some(format!("Đã lưu cấu hình, nhưng không chỉnh được Startup: {err}"));
            } else {
                final_startup = want_startup;
            }
        } else if start_minimized_changed && final_startup {
            if let Err(err) = state.host.set_startup_enabled(true, cfg.start_minimized) {
                warning = Some(format!(
                    "Đã lưu cấu hình, nhưng không cập nhật được cờ --minimized cho Startup: {err}"
                ));
            }
        }
    }

    emit(BridgeEvent::SettingsSaved {
        client_config: ClientConfigPayload::from(&cfg),
        startup_enabled: final_startup,
        warning,
    });
}

async fn handle_fetch_wg_key(state: &BridgeState, emit: &mut (dyn FnMut(BridgeEvent) + Send)) {
    match state.proton.ensure_wg_key(true).await {
        Ok(cfg) => {
            emit(BridgeEvent::WgKeyFetched {
                private_key: cfg.private_key,
                public_key: cfg.public_key,
                expiration: cfg.expiration,
                address: cfg.address,
                error: None,
            });
        }
        Err(err) => {
            emit(BridgeEvent::WgKeyFetched {
                private_key: String::new(),
                public_key: String::new(),
                expiration: 0,
                address: String::new(),
                error: Some(err.to_string()),
            });
        }
    }
}

async fn handle_import_wg_conf(state: &BridgeState, emit: &mut (dyn FnMut(BridgeEvent) + Send)) {
    let host = Arc::clone(&state.host);
    let picked = tokio::task::spawn_blocking(move || {
        host.pick_conf_content("Chọn file cấu hình WireGuard (.conf)", "wg")
    })
    .await;

    let content = match picked {
        Ok(Ok(Some((_filename, c)))) => c,
        Ok(Ok(None)) => {
            emit(BridgeEvent::WgConfImported {
                private_key: String::new(),
                address: None,
                dns: None,
                cancelled: true,
                error: None,
            });
            return;
        }
        Ok(Err(err)) => {
            emit(BridgeEvent::WgConfImported {
                private_key: String::new(),
                address: None,
                dns: None,
                cancelled: false,
                error: Some(err),
            });
            return;
        }
        Err(err) => {
            emit(BridgeEvent::WgConfImported {
                private_key: String::new(),
                address: None,
                dns: None,
                cancelled: false,
                error: Some(err.to_string()),
            });
            return;
        }
    };

    match parse_wireguard_conf(&content) {
        Ok(parsed) => {
            emit(BridgeEvent::WgConfImported {
                private_key: parsed.private_key,
                address: parsed.address,
                dns: parsed.dns,
                cancelled: false,
                error: None,
            });
        }
        Err(err) => {
            emit(BridgeEvent::WgConfImported {
                private_key: String::new(),
                address: None,
                dns: None,
                cancelled: false,
                error: Some(err),
            });
        }
    }
}

async fn handle_export_wg_conf(
    state: &BridgeState,
    server: ServerNode,
    emit: &mut (dyn FnMut(BridgeEvent) + Send),
) {
    let conf_content = if is_warp_server(&server) {
        let Ok(Some(wp)) = load_warp_profile(state.store.as_ref()) else {
            emit(BridgeEvent::ConfExported {
                path: None,
                cancelled: false,
                error: Some("Chưa có hồ sơ Cloudflare WARP.".to_owned()),
            });
            return;
        };
        let cfg = state.store.load_client_config().unwrap_or_default();
        match validate_and_build_warp_conf(&server, &wp, &cfg) {
            Ok((_, text)) => text,
            Err(err) => {
                emit(BridgeEvent::ConfExported {
                    path: None,
                    cancelled: false,
                    error: Some(err.to_string()),
                });
                return;
            }
        }
    } else {
        let cfg = match state.proton.ensure_wg_key(false).await {
            Ok(c) => c,
            Err(err) => {
                emit(BridgeEvent::ConfExported {
                    path: None,
                    cancelled: false,
                    error: Some(format!("Không thể lấy khóa WireGuard: {err}")),
                });
                return;
            }
        };
        match validate_and_build_conf(&server, &cfg) {
            Ok((_, text)) => text,
            Err(err) => {
                emit(BridgeEvent::ConfExported {
                    path: None,
                    cancelled: false,
                    error: Some(err.to_string()),
                });
                return;
            }
        }
    };

    let safe_name = if server.name.trim().is_empty() {
        "FreetonVPN".to_owned()
    } else {
        server
            .name
            .chars()
            .map(|c| {
                if matches!(c, '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|') {
                    '_'
                } else {
                    c
                }
            })
            .collect()
    };
    let default_filename = format!("{safe_name}.conf");
    let host = Arc::clone(&state.host);
    let save_res = tokio::task::spawn_blocking(move || {
        host.save_conf_content(&default_filename, &conf_content)
    })
    .await;

    match save_res {
        Ok(Ok(Some(path_str))) => {
            emit(BridgeEvent::ConfExported {
                path: Some(path_str),
                cancelled: false,
                error: None,
            });
        }
        Ok(Ok(None)) => {
            emit(BridgeEvent::ConfExported {
                path: None,
                cancelled: true,
                error: None,
            });
        }
        Ok(Err(err)) => {
            emit(BridgeEvent::ConfExported {
                path: None,
                cancelled: false,
                error: Some(err),
            });
        }
        Err(err) => {
            emit(BridgeEvent::ConfExported {
                path: None,
                cancelled: false,
                error: Some(err.to_string()),
            });
        }
    }
}

async fn handle_repair_service(state: &BridgeState, emit: &mut (dyn FnMut(BridgeEvent) + Send)) {
    emit(BridgeEvent::ServiceRepairStatus {
        phase: "launching".to_owned(),
        error: None,
        detail: None,
    });

    let host = Arc::clone(&state.host);
    let launch_res = tokio::task::spawn_blocking(move || host.repair_service())
        .await
        .map_err(|e| e.to_string())
        .and_then(|r| r);

    if let Err(err) = launch_res {
        emit(BridgeEvent::ServiceRepairStatus {
            phase: "failed".to_owned(),
            error: Some(err.clone()),
            detail: Some(err),
        });
        return;
    }

    let mut last_err = "FreetonVPNService chưa phản hồi".to_owned();
    for attempt in 0..30 {
        let (health, tunnel, _) = query_service_status(state.pipe.as_ref()).await;
        if health.healthy {
            emit(BridgeEvent::ServiceHealth {
                healthy: true,
                error: None,
            });
            state.sync_tray_for_tunnel(tunnel.status);
            emit(BridgeEvent::TunnelState(tunnel));
            emit(BridgeEvent::ServiceRepairStatus {
                phase: "succeeded".to_owned(),
                error: None,
                detail: None,
            });
            return;
        }
        if let Some(err) = health.error {
            last_err = err;
        }
        if attempt + 1 < 30 {
            tokio::time::sleep(Duration::from_millis(500)).await;
        }
    }

    emit(BridgeEvent::ServiceRepairStatus {
        phase: "failed".to_owned(),
        error: Some(
            "Đã chạy cài đặt nhưng FreetonVPNService chưa phản hồi. Hãy bấm 'Kiểm tra' sau vài giây."
                .to_owned(),
        ),
        detail: Some(last_err),
    });
}

async fn handle_check_update(
    state: &BridgeState,
    manual: bool,
    custom_url: Option<String>,
    emit: &mut (dyn FnMut(BridgeEvent) + Send),
) {
    let cfg = state.store.load_client_config().unwrap_or_default();
    let effective_url = custom_url
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
        .or_else(|| {
            if cfg.debug_mode && !cfg.custom_update_url.trim().is_empty() {
                Some(cfg.custom_update_url.trim().to_owned())
            } else {
                None
            }
        });

    let fetch_res = match effective_url {
        Some(url) => fetch_custom_update_info(&url).await,
        None if state.host.game_platform_tag() == GamePlatformTag::Mobile => {
            let manifest_url = state.host.update_manifest_url();
            match reqwest::Client::builder()
                .timeout(Duration::from_secs(6))
                .build()
            {
                Ok(client) => match client.get(manifest_url).send().await {
                    Ok(resp) if resp.status().is_success() => match resp.text().await {
                        Ok(body) => parse_android_manifest(&body).map(Some),
                        Err(err) => Err(freeton_core::updater::UpdateError::Network(err)),
                    },
                    Ok(resp) => Err(freeton_core::updater::UpdateError::InvalidManifest(format!(
                        "Android manifest returned HTTP {}",
                        resp.status().as_u16()
                    ))),
                    Err(err) => Err(freeton_core::updater::UpdateError::Network(err)),
                },
                Err(err) => Err(freeton_core::updater::UpdateError::Network(err)),
            }
        }
        None => fetch_update_info(Some(state.host.update_manifest_url()), None).await,
    };

    match fetch_res {
        Ok(Some(info)) => {
            let available = is_newer_version(APP_VERSION, &info.version);
            let message = if available {
                format!("Có bản mới: v{} (hiện tại v{APP_VERSION})", info.version)
            } else {
                format!("Bạn đang dùng phiên bản mới nhất (v{APP_VERSION}).")
            };
            emit(BridgeEvent::UpdateCheckResult {
                manual,
                available,
                info: if available { Some(info) } else { None },
                message,
                error: None,
            });
        }
        Ok(None) => {
            emit(BridgeEvent::UpdateCheckResult {
                manual,
                available: false,
                info: None,
                message: format!("Bạn đang dùng phiên bản mới nhất (v{APP_VERSION})."),
                error: None,
            });
        }
        Err(err) => {
            emit(BridgeEvent::UpdateCheckResult {
                manual,
                available: false,
                info: None,
                message: format!("Không thể kiểm tra cập nhật: {err}"),
                error: Some(err.to_string()),
            });
        }
    }
}

async fn handle_download_update(
    state: &BridgeState,
    info: UpdateInfo,
    emit: &mut (dyn FnMut(BridgeEvent) + Send),
) {
    let (cancel_tx, mut cancel_rx) = watch::channel(false);
    if let Some(prev) = state
        .update_cancel
        .lock()
        .expect("update_cancel mutex")
        .replace(cancel_tx)
    {
        let _ = prev.send(true);
    }

    let (prog_tx, mut prog_rx) = mpsc::unbounded_channel::<(u64, u64, f32)>();
    let dest_dir = state.host.update_download_dir();
    let info_clone = info.clone();
    let dl_fut = async move {
        download_and_verify_update(&info_clone, &dest_dir, move |dl, tot, frac| {
            let _ = prog_tx.send((dl, tot, frac));
        })
        .await
    };
    tokio::pin!(dl_fut);

    let mut last_progress_emit: Option<Instant> = None;
    let outcome = loop {
        tokio::select! {
            biased;
            _ = cancel_rx.wait_for(|&c| c) => {
                *state.update_cancel.lock().expect("update_cancel mutex") = None;
                emit(BridgeEvent::UpdateDownloadFinished {
                    launched_installer: false,
                    opened_browser_url: None,
                    cancelled: true,
                    error: None,
                });
                return;
            }
            Some((dl, tot, frac)) = prog_rx.recv() => {
                let now = Instant::now();
                let is_done = tot > 0 && dl >= tot;
                let should_emit = is_done
                    || last_progress_emit
                        .is_none_or(|prev| now.duration_since(prev) >= Duration::from_millis(80));
                if should_emit {
                    last_progress_emit = Some(now);
                    emit(BridgeEvent::UpdateDownloadProgress {
                        downloaded_bytes: dl,
                        total_bytes: tot,
                        progress: frac,
                    });
                }
            }
            res = &mut dl_fut => {
                let mut last_prog = None;
                while let Ok(p) = prog_rx.try_recv() {
                    last_prog = Some(p);
                }
                if let Some((dl, tot, frac)) = last_prog {
                    emit(BridgeEvent::UpdateDownloadProgress {
                        downloaded_bytes: dl,
                        total_bytes: tot,
                        progress: frac,
                    });
                }
                break res;
            }
        }
    };

    *state.update_cancel.lock().expect("update_cancel mutex") = None;

    match outcome {
        Ok(UpdateAction::LaunchVerifiedInstaller(path)) => {
            let host = Arc::clone(&state.host);
            let launch_res = tokio::task::spawn_blocking(move || host.launch_verified_installer(&path, "/S"))
                .await
                .map_err(|e| e.to_string())
                .and_then(|r| r);
            match launch_res {
                Ok(()) => {
                    emit(BridgeEvent::UpdateDownloadFinished {
                        launched_installer: true,
                        opened_browser_url: None,
                        cancelled: false,
                        error: None,
                    });
                }
                Err(err) => {
                    emit(BridgeEvent::UpdateDownloadFinished {
                        launched_installer: false,
                        opened_browser_url: None,
                        cancelled: false,
                        error: Some(err),
                    });
                }
            }
        }
        Ok(UpdateAction::OpenReleasePageInBrowser(url)) => {
            let url_clone = url.clone();
            let host = Arc::clone(&state.host);
            let open_res = tokio::task::spawn_blocking(move || host.open_https_url(&url_clone))
                .await
                .map_err(|e| e.to_string())
                .and_then(|r| r);
            emit(BridgeEvent::UpdateDownloadFinished {
                launched_installer: false,
                opened_browser_url: Some(url),
                cancelled: false,
                error: open_res.err(),
            });
        }
        Err(err) => {
            emit(BridgeEvent::UpdateDownloadFinished {
                launched_installer: false,
                opened_browser_url: None,
                cancelled: false,
                error: Some(err.to_string()),
            });
        }
    }
}

async fn handle_start_game_benchmark(
    state: &BridgeState,
    generation: u64,
    game_id: &str,
    server_id: &str,
    candidates: Vec<ServerNode>,
    user_location: Option<[f64; 2]>,
    emit: &mut (dyn FnMut(BridgeEvent) + Send),
) {
    let Some(dynamic_target) = state.find_dynamic_game_server(game_id, server_id) else {
        emit(BridgeEvent::GameBenchmarkUpdate {
            generation,
            stage: "error".to_owned(),
            status_text: None,
            index: None,
            total: None,
            direct: None,
            node_result: None,
            recommendation: None,
            error: Some("Không tìm thấy máy chủ game đã chọn trong danh mục hiện tại.".to_owned()),
        });
        return;
    };
    if candidates.is_empty() {
        emit(BridgeEvent::GameBenchmarkUpdate {
            generation,
            stage: "error".to_owned(),
            status_text: None,
            index: None,
            total: None,
            direct: None,
            node_result: None,
            recommendation: None,
            error: Some("Chưa có máy chủ VPN khả dụng. Hãy bấm Quét máy chủ trước khi đo Game Mode.".to_owned()),
        });
        return;
    }

    let (cancel_tx, mut cancel_rx) = watch::channel(false);
    if let Some((prev_gen, prev_tx)) = state
        .game_cancel
        .lock()
        .expect("game_cancel mutex")
        .replace((generation, cancel_tx))
    {
        if prev_gen != generation {
            let _ = prev_tx.send(true);
        }
    }

    let total = candidates.len().min(GAME_MAX_CANDIDATES);
    let warp_profile = load_warp_profile(state.store.as_ref()).ok().flatten();
    let needs_proton_key = candidates.iter().any(|s| !is_warp_server(s));
    let mut cfg = state.store.load_client_config().unwrap_or_default();

    if needs_proton_key && !cfg.has_usable_key(WG_KEY_REFRESH_WINDOW_SECS) {
        emit(BridgeEvent::GameBenchmarkUpdate {
            generation,
            stage: "resolving_dns".to_owned(),
            status_text: Some("Đang kiểm tra & cấp phát khóa WireGuard...".to_owned()),
            index: Some(0),
            total: Some(total),
            direct: None,
            node_result: None,
            recommendation: None,
            error: None,
        });

        let key_res = tokio::select! {
            biased;
            _ = cancel_rx.wait_for(|&c| c) => return,
            r = state.proton.ensure_wg_key(false) => r,
        };
        if *cancel_rx.borrow() {
            return;
        }
        match key_res {
            Ok(updated) => cfg = updated,
            Err(err) => {
                emit(BridgeEvent::GameBenchmarkUpdate {
                    generation,
                    stage: "error".to_owned(),
                    status_text: None,
                    index: None,
                    total: None,
                    direct: None,
                    node_result: None,
                    recommendation: None,
                    error: Some(format!("Chưa có khóa WireGuard hợp lệ: {err}")),
                });
                return;
            }
        }
    }

    let loc = user_location.map(|[lat, lon]| (lat, lon));
    let mut direct_res: Option<DirectProbeResult> = None;
    let mut node_results: Vec<NodeGameProbeResult> = Vec::new();
    let cancel_for_bench = cancel_rx.clone();

    let target_display_name = dynamic_target.display_name.clone();

    let mut on_prog = |prog| {
        if *cancel_rx.borrow() {
            return;
        }
        match prog {
            GameBenchmarkProgress::ResolvingDns => emit(BridgeEvent::GameBenchmarkUpdate {
                generation,
                stage: "resolving_dns".to_owned(),
                status_text: Some(format!("Đang phân giải địa chỉ {target_display_name}...")),
                index: Some(0),
                total: Some(total),
                direct: None,
                node_result: None,
                recommendation: None,
                error: None,
            }),
            GameBenchmarkProgress::MeasuringDirect => emit(BridgeEvent::GameBenchmarkUpdate {
                generation,
                stage: "measuring_direct".to_owned(),
                status_text: Some("Đang đo ping trực tiếp (không bật VPN)...".to_owned()),
                index: Some(0),
                total: Some(total),
                direct: None,
                node_result: None,
                recommendation: None,
                error: None,
            }),
            GameBenchmarkProgress::DirectComplete(d) => {
                direct_res = Some(d.clone());
                emit(BridgeEvent::GameBenchmarkUpdate {
                    generation,
                    stage: "direct_complete".to_owned(),
                    status_text: Some("Đã xong baseline trực tiếp".to_owned()),
                    index: Some(0),
                    total: Some(total),
                    direct: Some(DirectProbePayload::from(&d)),
                    node_result: None,
                    recommendation: None,
                    error: None,
                });
            }
            GameBenchmarkProgress::ProbingNode {
                index,
                total: t,
                server_name,
            } => emit(BridgeEvent::GameBenchmarkUpdate {
                generation,
                stage: "probing_node".to_owned(),
                status_text: Some(format!("Đang đo qua {server_name} ({}/{t})...", index + 1)),
                index: Some(index),
                total: Some(t),
                direct: None,
                node_result: None,
                recommendation: None,
                error: None,
            }),
            GameBenchmarkProgress::NodeComplete {
                index,
                total: t,
                result,
            } => {
                node_results.push(result.clone());
                emit(BridgeEvent::GameBenchmarkUpdate {
                    generation,
                    stage: "node_complete".to_owned(),
                    status_text: Some(format!("Đã đo xong {} ({}/{t})", result.server.name, index + 1)),
                    index: Some(index + 1),
                    total: Some(t),
                    direct: None,
                    node_result: Some(NodeGameProbePayload::from(&result)),
                    recommendation: None,
                    error: None,
                });
            }
        }
    };

    let bench_res = run_game_benchmark_entry(
        &dynamic_target,
        &candidates,
        loc,
        &cfg,
        warp_profile.as_ref(),
        cancel_for_bench,
        &mut on_prog,
    )
    .await;

    {
        let mut guard = state.game_cancel.lock().expect("game_cancel mutex");
        if guard.as_ref().is_some_and(|(g, _)| *g == generation) {
            *guard = None;
        }
    }

    if *cancel_rx.borrow() {
        return;
    }

    match bench_res {
        Ok(()) => {
            sort_node_results(&mut node_results);
            let rec = direct_res
                .as_ref()
                .map(|d| compute_recommendation(d, &node_results))
                .map(|r| GameRecommendationPayload::from(&r));
            emit(BridgeEvent::GameBenchmarkUpdate {
                generation,
                stage: "finished".to_owned(),
                status_text: Some("Hoàn tất đo ping!".to_owned()),
                index: Some(total),
                total: Some(total),
                direct: direct_res.as_ref().map(DirectProbePayload::from),
                node_result: None,
                recommendation: rec,
                error: None,
            });
        }
        Err(err) => {
            emit(BridgeEvent::GameBenchmarkUpdate {
                generation,
                stage: "error".to_owned(),
                status_text: None,
                index: None,
                total: None,
                direct: None,
                node_result: None,
                recommendation: None,
                error: Some(err),
            });
        }
    }
}

async fn handle_start_tray(state: &BridgeState, emit: &mut (dyn FnMut(BridgeEvent) + Send)) {
    if !state.host.capabilities().tray {
        return;
    }
    let Some(tx) = state.event_tx.lock().expect("event_tx mutex").clone() else {
        return;
    };
    let (_, tunnel, _) = query_service_status(state.pipe.as_ref()).await;
    let initial = match tunnel.status {
        TunnelStatusKind::Disconnected => TrayVisualState::Idle,
        TunnelStatusKind::Connecting | TunnelStatusKind::Verifying => TrayVisualState::Connecting,
        TunnelStatusKind::Connected | TunnelStatusKind::Unverified => TrayVisualState::Connected,
    };
    if let Err(err) = state.host.start_tray(
        initial,
        Arc::new(move |action| {
            let _ = tx.send(BridgeEvent::TrayAction { action });
        }),
    ) {
        emit(BridgeEvent::Error {
            command: Some("start_tray".to_owned()),
            message: err,
        });
    }
}

async fn handle_shutdown_on_exit(state: &BridgeState, emit: &mut (dyn FnMut(BridgeEvent) + Send)) {
    state.cancel_in_flight_connect();
    let _op_guard = state.tunnel_op_lock.lock().await;
    state.shutdown_tray();
    let res = state
        .pipe
        .send_request(&ServiceRequest::ShutdownTunnelOnExit, PIPE_CONTROL_TIMEOUT)
        .await;
    let error = match res {
        Ok(ServiceResponse::Ok) | Ok(ServiceResponse::Status(_)) => None,
        Ok(ServiceResponse::Error { message, .. }) => Some(message),
        Err(PipeError::Unavailable(_)) => None,
        Err(err) => Some(err.to_string()),
    };
    emit(BridgeEvent::ExitReady { error });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::host::PipeFuture;
    use std::collections::HashMap;
    use std::sync::Mutex as StdMutex;
    use freeton_core::storage::{
        session_username_key, ClientConfig, CredentialStore, ServerCacheManager, StorageError,
        StoredAuthSession, UiThemeMode, KEYRING_ACCOUNT_SRP, KEYRING_SERVICE_SRP,
    };
    use freeton_core::warp::{save_warp_profile, WarpProfile, WARP_SERVER_DOMAIN};
    use freeton_core::wg::{ActiveTunnelInfo, ServiceRequest, ServiceResponse, TunnelHealthState};
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    #[derive(Default)]
    struct MemoryStore {
        entries: StdMutex<HashMap<(String, String), String>>,
    }

    impl CredentialStore for MemoryStore {
        fn get_password(&self, service: &str, username: &str) -> Result<Option<String>, StorageError> {
            Ok(self
                .entries
                .lock()
                .unwrap()
                .get(&(service.to_owned(), username.to_owned()))
                .cloned())
        }

        fn set_password(
            &self,
            service: &str,
            username: &str,
            password: &str,
        ) -> Result<(), StorageError> {
            self.entries
                .lock()
                .unwrap()
                .insert((service.to_owned(), username.to_owned()), password.to_owned());
            Ok(())
        }

        fn delete_password(&self, service: &str, username: &str) -> Result<(), StorageError> {
            self.entries
                .lock()
                .unwrap()
                .remove(&(service.to_owned(), username.to_owned()));
            Ok(())
        }
    }

    struct MockPipe {
        responses: StdMutex<Vec<Result<ServiceResponse, PipeError>>>,
        sent: StdMutex<Vec<ServiceRequest>>,
    }

    impl MockPipe {
        fn with_responses(responses: Vec<Result<ServiceResponse, PipeError>>) -> Self {
            Self {
                responses: StdMutex::new(responses),
                sent: StdMutex::new(Vec::new()),
            }
        }
    }

    impl PipeTransport for MockPipe {
        fn send_request<'a>(
            &'a self,
            req: &'a ServiceRequest,
            _timeout: std::time::Duration,
        ) -> PipeFuture<'a, Result<ServiceResponse, PipeError>> {
            self.sent.lock().unwrap().push(req.clone());
            let resp = self.responses.lock().unwrap().remove(0);
            Box::pin(async move { resp })
        }
    }

    fn sample_warp() -> WarpProfile {
        WarpProfile {
            private_key: "WARP_PRIV".into(),
            peer_public_key: "WARP_PUB".into(),
            address: "172.16.0.2/32".into(),
            dns: "1.1.1.1".into(),
            endpoint_ip: "162.159.192.1".into(),
            endpoint_port: 2408,
            mtu: 1280,
            account_id: "warp-1".into(),
            account_type: "free".into(),
            colo: Some("SIN".into()),
            country: Some("SG".into()),
            city: Some("Singapore".into()),
            latitude: Some(1.35),
            longitude: Some(103.82),
            ping_ms: Some(15.0),
        }
    }

    fn sample_tunnel(name: &str, entry_ip: &str) -> ActiveTunnelInfo {
        ActiveTunnelInfo {
            server_name: name.into(),
            country: "SG".into(),
            entry_ip: entry_ip.into(),
            x25519_pubkey: "pub".into(),
            address: "10.2.0.2/32".into(),
            dns: "10.2.0.1".into(),
            port: 51820,
            connected_at_unix: 1_700_000_000,
        }
    }

    #[tokio::test]
    async fn logout_preserves_prefs_static_key_and_warp_while_disconnecting_proton_tunnel() {
        let store = Arc::new(MemoryStore::default());
        let sess = StoredAuthSession {
            uid: "u1".into(),
            access_token: "at".into(),
            refresh_token: "rt".into(),
            scopes: vec!["full".into()],
        };
        store.save_auth_session("user@proton.me", &sess).unwrap();
        let cfg = ClientConfig {
            private_key: "dyn_priv".into(),
            public_key: "dyn_pub".into(),
            expiration: 1_999_999_999,
            dns: "9.9.9.9".into(),
            ui_theme: UiThemeMode::Purple,
            ..ClientConfig::default()
        };
        store.save_client_config(&cfg).unwrap();
        save_warp_profile(store.as_ref(), &sample_warp()).unwrap();

        let temp_dir = std::env::temp_dir().join(format!("ft_logout_test_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&temp_dir);
        let cache_path = temp_dir.join("servers_cache.json");
        ServerCacheManager::save(&cache_path, None, &[]).unwrap();

        let pipe = Arc::new(MockPipe::with_responses(vec![
            Ok(ServiceResponse::Status(TunnelHealthState::Connected(
                sample_tunnel("SG-FREE#1", "1.2.3.4"),
            ))),
            Ok(ServiceResponse::Ok),
        ]));
        let state = BridgeState::for_test(store.clone(), pipe.clone(), cache_path.clone(), None, None);
        let mut events = Vec::new();
        handle_command(&state, BridgeCommand::Logout, &mut |ev| events.push(ev)).await;

        assert!(pipe
            .sent
            .lock()
            .unwrap()
            .iter()
            .any(|r| matches!(r, ServiceRequest::Disconnect)));
        assert!(store.load_auth_session().unwrap().is_none());
        assert!(!cache_path.exists());
        let after = store.load_client_config().unwrap();
        assert_eq!(after.ui_theme, UiThemeMode::Purple);
        assert_eq!(after.dns, "9.9.9.9");
        assert_eq!(after.private_key, "");
        assert_eq!(after.expiration, 0);
        assert!(load_warp_profile(store.as_ref()).unwrap().is_some());
        assert!(events.iter().any(|e| matches!(
            e,
            BridgeEvent::LoggedOut { servers } if servers.iter().any(|s| s.domain == WARP_SERVER_DOMAIN)
        )));

        store.save_auth_session("user2@proton.me", &sess).unwrap();
        let static_cfg = ClientConfig {
            private_key: "static_priv".into(),
            public_key: "static_pub".into(),
            expiration: 0,
            ..ClientConfig::default()
        };
        store.save_client_config(&static_cfg).unwrap();
        let warp_pipe = Arc::new(MockPipe::with_responses(vec![Ok(ServiceResponse::Status(
            TunnelHealthState::Connected(sample_tunnel("Cloudflare WARP (SIN)", "162.159.192.1")),
        ))]));
        let state2 = BridgeState::for_test(store.clone(), warp_pipe.clone(), cache_path, None, None);
        let mut events2 = Vec::new();
        handle_command(&state2, BridgeCommand::Logout, &mut |ev| events2.push(ev)).await;

        assert!(!warp_pipe
            .sent
            .lock()
            .unwrap()
            .iter()
            .any(|r| matches!(r, ServiceRequest::Disconnect)));
        assert_eq!(store.load_client_config().unwrap().private_key, "static_priv");
        assert!(store
            .get_password(KEYRING_SERVICE_SRP, &session_username_key("user2@proton.me"))
            .unwrap()
            .is_none());
        assert!(store
            .get_password(KEYRING_SERVICE_SRP, KEYRING_ACCOUNT_SRP)
            .unwrap()
            .is_none());
        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[tokio::test]
    async fn scan_servers_runs_warp_only_when_logged_out_with_warp_profile() {
        let store = Arc::new(MemoryStore::default());
        save_warp_profile(store.as_ref(), &sample_warp()).unwrap();
        let pipe = Arc::new(MockPipe::with_responses(vec![]));
        let cache_path = std::env::temp_dir().join("ft_scan_warp_only.json");
        let probe_stub: WarpProbeFn = Arc::new(|wp| {
            wp.ping_ms = Some(19.0);
        });
        let state = BridgeState::for_test(store, pipe, cache_path, None, Some(probe_stub));

        let mut events = Vec::new();
        handle_command(
            &state,
            BridgeCommand::ScanServers {
                fetch_location: false,
            },
            &mut |ev| events.push(ev),
        )
        .await;

        assert!(!events
            .iter()
            .any(|e| matches!(e, BridgeEvent::ScanNeedsLogin { .. })));
        assert!(events.iter().any(|e| matches!(
            e,
            BridgeEvent::ScanComplete { servers, .. }
                if servers.len() == 1
                    && servers[0].domain == WARP_SERVER_DOMAIN
                    && servers[0].ping_ms == Some(19.0)
        )));
    }

    #[tokio::test]
    async fn update_ui_prefs_preserves_wireguard_and_network_fields() {
        let store = Arc::new(MemoryStore::default());
        let orig = ClientConfig {
            private_key: "keep_priv".into(),
            public_key: "keep_pub".into(),
            expiration: 12345,
            dns: "1.1.1.1".into(),
            port: "51821".into(),
            allow_lan_access: true,
            excluded_ips: "100.64.0.0/10".into(),
            ui_theme: UiThemeMode::Teal,
            animations_enabled: true,
            ..ClientConfig::default()
        };
        store.save_client_config(&orig).unwrap();
        let pipe = Arc::new(MockPipe::with_responses(vec![]));
        let state = BridgeState::for_test(
            store.clone(),
            pipe,
            std::env::temp_dir().join("ft_prefs.json"),
            None,
            None,
        );

        let mut events = Vec::new();
        handle_command(
            &state,
            BridgeCommand::UpdateUiPrefs {
                ui_theme: Some(UiThemeMode::Oled),
                animations_enabled: None,
            },
            &mut |ev| events.push(ev),
        )
        .await;

        let saved = store.load_client_config().unwrap();
        assert_eq!(saved.ui_theme, UiThemeMode::Oled);
        assert!(saved.animations_enabled);
        assert_eq!(saved.private_key, "keep_priv");
        assert_eq!(saved.dns, "1.1.1.1");
        assert_eq!(saved.port, "51821");
        assert!(saved.allow_lan_access);
        assert_eq!(saved.excluded_ips, "100.64.0.0/10");
        assert!(events.iter().any(|e| matches!(
            e,
            BridgeEvent::PrefsUpdated {
                ui_theme: UiThemeMode::Oled,
                animations_enabled: true,
            }
        )));
    }

    #[tokio::test]
    async fn refresh_status_unreachable_pipe_emits_unhealthy_service_without_error() {
        let store = Arc::new(MemoryStore::default());
        let pipe = Arc::new(MockPipe::with_responses(vec![Err(
            PipeError::Unavailable("service stopped".into()),
        )]));
        let state = BridgeState::for_test(
            store,
            pipe,
            std::env::temp_dir().join("ft_pipe_down.json"),
            None,
            None,
        );
        let mut events = Vec::new();
        handle_command(&state, BridgeCommand::RefreshStatus, &mut |ev| events.push(ev)).await;

        assert!(events.iter().any(|e| matches!(
            e,
            BridgeEvent::ServiceHealth {
                healthy: false,
                error: Some(_)
            }
        )));
        assert!(events.iter().any(|e| matches!(
            e,
            BridgeEvent::TunnelState(t) if t.status == TunnelStatusKind::Disconnected
        )));
    }

    #[tokio::test]
    async fn srp_login_human_verification_emits_login_captcha_required() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            if let Ok((mut sock, _)) = listener.accept().await {
                let mut buf = [0u8; 1024];
                let _ = sock.read(&mut buf).await;
                let body = r#"{"Code":9001,"Error":"Human verification required","Details":{"HumanVerificationToken":"hvtok","HumanVerificationMethods":["captcha"]}}"#;
                let resp = format!(
                    "HTTP/1.1 422 Unprocessable Entity\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    body.len(),
                    body
                );
                let _ = sock.write_all(resp.as_bytes()).await;
            }
        });

        let store = Arc::new(MemoryStore::default());
        let pipe = Arc::new(MockPipe::with_responses(vec![]));
        let base = format!("http://{addr}");
        let client = ProtonClient::with_endpoints(
            store.clone(),
            base.clone(),
            vec![base.clone()],
            format!("{base}/ip"),
        );
        let state = BridgeState::for_test(
            store,
            pipe,
            std::env::temp_dir().join("ft_captcha.json"),
            Some(client),
            None,
        );

        let mut events = Vec::new();
        handle_command(
            &state,
            BridgeCommand::SrpLogin {
                username: "test@proton.me".into(),
                password: "secret".into(),
                two_factor: String::new(),
                pending_session_id: None,
            },
            &mut |ev| events.push(ev),
        )
        .await;

        assert!(events
            .iter()
            .any(|e| matches!(e, BridgeEvent::LoginCaptchaRequired { .. })));
    }

    #[tokio::test]
    async fn wrong_2fa_code_keeps_pending_session_for_retry() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            if let Ok((mut sock, _)) = listener.accept().await {
                let mut buf = [0u8; 1024];
                let _ = sock.read(&mut buf).await;
                let body = r#"{"Code":8002,"Error":"Invalid 2FA code"}"#;
                let resp = format!(
                    "HTTP/1.1 422 Unprocessable Entity\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    body.len(),
                    body
                );
                let _ = sock.write_all(resp.as_bytes()).await;
            }
        });

        let store = Arc::new(MemoryStore::default());
        let pipe = Arc::new(MockPipe::with_responses(vec![]));
        let base = format!("http://{addr}");
        let client = ProtonClient::with_endpoints(
            store.clone(),
            base.clone(),
            vec![base.clone()],
            format!("{base}/ip"),
        );
        let state = BridgeState::for_test(
            store,
            pipe,
            std::env::temp_dir().join("ft_2fa_retry.json"),
            Some(client),
            None,
        );
        state.pending_2fa.lock().unwrap().insert(
            "2fa-1".into(),
            (
                "user@proton.me".into(),
                StoredAuthSession {
                    uid: "u1".into(),
                    access_token: "at".into(),
                    refresh_token: "rt".into(),
                    scopes: vec!["twofactor".into()],
                },
            ),
        );

        let mut events = Vec::new();
        handle_command(
            &state,
            BridgeCommand::SrpLogin {
                username: "user@proton.me".into(),
                password: String::new(),
                two_factor: "000000".into(),
                pending_session_id: Some("2fa-1".into()),
            },
            &mut |ev| events.push(ev),
        )
        .await;

        assert!(events.iter().any(|e| matches!(
            e,
            BridgeEvent::LoginError { message, .. }
                if message == "Mã 2FA không hợp lệ, vui lòng thử lại."
        )));
        assert!(state.pending_2fa.lock().unwrap().contains_key("2fa-1"));
    }

    #[test]
    fn format_login_error_message_maps_8002_credentials_and_preserves_other_errors() {
        let wrong_pw = ApiError::Proton {
            http_status: 422,
            api_code: 8002,
            message: "Incorrect login credentials. Please try again.".into(),
        };
        assert_eq!(
            format_login_error_message(&wrong_pw, false),
            "Sai mật khẩu, vui lòng thử lại."
        );

        let wrong_2fa = ApiError::Proton {
            http_status: 422,
            api_code: 8002,
            message: "Invalid 2FA code".into(),
        };
        assert_eq!(
            format_login_error_message(&wrong_2fa, true),
            "Mã 2FA không hợp lệ, vui lòng thử lại."
        );

        let other = ApiError::Proton {
            http_status: 500,
            api_code: 5000,
            message: "Server error".into(),
        };
        assert!(format_login_error_message(&other, false).contains("Server error"));
    }

    #[tokio::test]
    async fn warp_delete_refused_while_warp_tunnel_active() {
        let store = Arc::new(MemoryStore::default());
        save_warp_profile(store.as_ref(), &sample_warp()).unwrap();
        let pipe = Arc::new(MockPipe::with_responses(vec![Ok(ServiceResponse::Status(
            TunnelHealthState::Connected(sample_tunnel("Cloudflare WARP (SIN)", "162.159.192.1")),
        ))]));
        let state = BridgeState::for_test(
            store.clone(),
            pipe,
            std::env::temp_dir().join("ft_warp_del_busy.json"),
            None,
            None,
        );

        let mut events = Vec::new();
        handle_command(&state, BridgeCommand::WarpDelete, &mut |ev| events.push(ev)).await;

        assert!(load_warp_profile(store.as_ref()).unwrap().is_some());
        assert!(events.iter().any(|e| matches!(
            e,
            BridgeEvent::WarpUpdated { error: Some(_), .. }
        )));
    }

    #[tokio::test]
    async fn logout_aborts_when_proton_disconnect_fails() {
        let store = Arc::new(MemoryStore::default());
        let sess = StoredAuthSession {
            uid: "u1".into(),
            access_token: "at".into(),
            refresh_token: "rt".into(),
            scopes: vec!["full".into()],
        };
        store.save_auth_session("user@proton.me", &sess).unwrap();
        let pipe = Arc::new(MockPipe::with_responses(vec![
            Ok(ServiceResponse::Status(TunnelHealthState::Connected(
                sample_tunnel("SG-FREE#1", "1.2.3.4"),
            ))),
            Err(PipeError::Io("disconnect failed".into())),
        ]));
        let state = BridgeState::for_test(
            store.clone(),
            pipe,
            std::env::temp_dir().join("ft_logout_fail.json"),
            None,
            None,
        );

        let mut events = Vec::new();
        handle_command(&state, BridgeCommand::Logout, &mut |ev| events.push(ev)).await;

        assert!(store.load_auth_session().unwrap().is_some());
        assert!(events.iter().any(|e| matches!(e, BridgeEvent::Error { .. })));
        assert!(!events.iter().any(|e| matches!(e, BridgeEvent::LoggedOut { .. })));
    }

    struct FailingConfigStore;
    impl CredentialStore for FailingConfigStore {
        fn get_password(&self, _: &str, _: &str) -> Result<Option<String>, StorageError> {
            Err(StorageError::Credential("transient read failure".into()))
        }
        fn set_password(&self, _: &str, _: &str, _: &str) -> Result<(), StorageError> {
            panic!("must not overwrite ClientConfig on read error");
        }
        fn delete_password(&self, _: &str, _: &str) -> Result<(), StorageError> {
            Ok(())
        }
    }

    #[tokio::test]
    async fn update_ui_prefs_aborts_on_credential_read_error_without_clobbering() {
        let store = Arc::new(FailingConfigStore);
        let pipe = Arc::new(MockPipe::with_responses(vec![]));
        let state = BridgeState::for_test(
            store,
            pipe,
            std::env::temp_dir().join("ft_prefs_err.json"),
            None,
            None,
        );
        let mut events = Vec::new();
        handle_command(
            &state,
            BridgeCommand::UpdateUiPrefs {
                ui_theme: Some(UiThemeMode::Oled),
                animations_enabled: None,
            },
            &mut |ev| events.push(ev),
        )
        .await;
        assert!(events.iter().any(|e| matches!(e, BridgeEvent::Error { .. })));
    }

    #[tokio::test]
    async fn refresh_status_uses_cached_public_ip_for_same_session() {
        use std::sync::atomic::{AtomicUsize, Ordering as AtomicOrd};

        let hits = Arc::new(AtomicUsize::new(0));
        let hits_srv = Arc::clone(&hits);
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            while let Ok((mut sock, _)) = listener.accept().await {
                hits_srv.fetch_add(1, AtomicOrd::SeqCst);
                let mut buf = [0u8; 1024];
                let _ = sock.read(&mut buf).await;
                let body = r#"{"ip":"198.51.100.42"}"#;
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    body.len(),
                    body
                );
                let _ = sock.write_all(resp.as_bytes()).await;
            }
        });

        let store = Arc::new(MemoryStore::default());
        let info = sample_tunnel("SG-FREE#1", "1.2.3.4");
        let pipe = Arc::new(MockPipe::with_responses(vec![
            Ok(ServiceResponse::Status(TunnelHealthState::Connected(info.clone()))),
            Ok(ServiceResponse::Status(TunnelHealthState::Connected(info))),
        ]));
        let base = format!("http://{addr}");
        let client = ProtonClient::with_endpoints(
            store.clone(),
            base.clone(),
            vec![base.clone()],
            format!("{base}/ip"),
        );
        let state = BridgeState::for_test(
            store,
            pipe,
            std::env::temp_dir().join("ft_ip_cache.json"),
            Some(client),
            None,
        );

        let mut ev1 = Vec::new();
        handle_command(&state, BridgeCommand::RefreshStatus, &mut |e| ev1.push(e)).await;
        let mut ev2 = Vec::new();
        handle_command(&state, BridgeCommand::RefreshStatus, &mut |e| ev2.push(e)).await;

        assert_eq!(hits.load(AtomicOrd::SeqCst), 1);
        assert!(ev2.iter().any(|e| matches!(
            e,
            BridgeEvent::TunnelState(t) if t.live_public_ip.as_deref() == Some("198.51.100.42")
        )));
    }

    #[tokio::test]
    async fn init_emits_game_catalog_and_save_settings_persists_all_fields() {
        let store = Arc::new(MemoryStore::default());
        let pipe = Arc::new(MockPipe::with_responses(vec![Ok(ServiceResponse::Status(
            TunnelHealthState::Disconnected,
        ))]));
        let state = BridgeState::for_test(
            store.clone(),
            pipe,
            std::env::temp_dir().join("ft_save_settings.json"),
            None,
            None,
        );

        let mut init_events = Vec::new();
        handle_command(&state, BridgeCommand::Init, &mut |e| init_events.push(e)).await;
        assert!(init_events.iter().any(|e| matches!(
            e,
            BridgeEvent::InitState { game_catalog, .. } if game_catalog.len() >= 3
        )));

        let mut save_events = Vec::new();
        handle_command(
            &state,
            BridgeCommand::SaveSettings {
                private_key: String::new(),
                address: "10.2.0.2/32".to_owned(),
                dns: "1.1.1.1".to_owned(),
                port: "51820".to_owned(),
                animations_enabled: true,
                auto_check_update: false,
                debug_mode: true,
                custom_update_url: "https://example.com/version.json".to_owned(),
                allow_lan_access: true,
                excluded_ips: "100.64.0.0/10".to_owned(),
                ui_theme: freeton_core::storage::UiThemeMode::Oled,
                startup_enabled: None,
                start_minimized: false,
            },
            &mut |e| save_events.push(e),
        )
        .await;
        assert!(save_events.iter().any(|e| matches!(
            e,
            BridgeEvent::SettingsSaved { client_config, .. }
                if client_config.allow_lan_access
                    && client_config.debug_mode
                    && client_config.excluded_ips == "100.64.0.0/10"
        )));
        let loaded = store.load_client_config().unwrap();
        assert!(loaded.allow_lan_access);
        assert!(loaded.debug_mode);
        assert_eq!(loaded.dns, "1.1.1.1");
    }

    #[tokio::test]
    async fn shutdown_on_exit_emits_exit_ready() {
        let store = Arc::new(MemoryStore::default());
        let pipe = Arc::new(MockPipe::with_responses(vec![Ok(ServiceResponse::Ok)]));
        let state = BridgeState::for_test(
            store,
            pipe,
            std::env::temp_dir().join("ft_exit_ready.json"),
            None,
            None,
        );
        let mut events = Vec::new();
        handle_command(&state, BridgeCommand::ShutdownOnExit, &mut |e| events.push(e)).await;
        assert!(events.iter().any(|e| matches!(e, BridgeEvent::ExitReady { error: None })));
    }

    struct TimedMockPipe {
        responses: StdMutex<Vec<(Duration, Result<ServiceResponse, PipeError>)>>,
        sent: StdMutex<Vec<ServiceRequest>>,
    }

    impl TimedMockPipe {
        fn with_timed_responses(
            responses: Vec<(Duration, Result<ServiceResponse, PipeError>)>,
        ) -> Self {
            Self {
                responses: StdMutex::new(responses),
                sent: StdMutex::new(Vec::new()),
            }
        }
    }

    impl PipeTransport for TimedMockPipe {
        fn send_request<'a>(
            &'a self,
            req: &'a ServiceRequest,
            _timeout: std::time::Duration,
        ) -> PipeFuture<'a, Result<ServiceResponse, PipeError>> {
            self.sent.lock().unwrap().push(req.clone());
            let (delay, resp) = self.responses.lock().unwrap().remove(0);
            Box::pin(async move {
                if !delay.is_zero() {
                    tokio::time::sleep(delay).await;
                }
                resp
            })
        }
    }

    fn valid_warp_profile(port: u16) -> WarpProfile {
        WarpProfile {
            private_key: "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=".into(),
            peer_public_key: "bmXOC+F1FxEMF9dyiK2H5/1SUtzH0JuVo51h2wPfgyo=".into(),
            address: "172.16.0.2/32".into(),
            dns: "1.1.1.1, 1.0.0.1".into(),
            endpoint_ip: "162.159.192.1".into(),
            endpoint_port: port,
            mtu: 1280,
            account_id: "warp-1".into(),
            account_type: "free".into(),
            colo: Some("SIN".into()),
            country: Some("SG".into()),
            city: Some("Singapore".into()),
            latitude: Some(1.35),
            longitude: Some(103.82),
            ping_ms: Some(15.0),
        }
    }

    #[test]
    fn warp_retry_ports_rotates_around_base_port() {
        assert_eq!(warp_retry_ports(2408), [2408, 2408, 500, 4500]);
        assert_eq!(warp_retry_ports(0), [2408, 2408, 500, 4500]);
        assert_eq!(warp_retry_ports(500), [500, 500, 2408, 4500]);
        assert_eq!(warp_retry_ports(4500), [4500, 4500, 2408, 500]);
        assert_eq!(warp_retry_ports(1701), [1701, 1701, 2408, 4500]);
    }

    #[tokio::test]
    async fn warp_connect_retries_on_early_timeout_and_succeeds() {
        let wp = valid_warp_profile(2408);
        let store = Arc::new(MemoryStore::default());
        save_warp_profile(store.as_ref(), &wp).unwrap();
        let node = wp.to_server_node();
        let pipe = Arc::new(TimedMockPipe::with_timed_responses(vec![
            // Attempt 1 hangs beyond attempt timeout -> triggers Disconnect
            (Duration::from_millis(500), Ok(ServiceResponse::Ok)),
            (Duration::ZERO, Ok(ServiceResponse::Ok)),
            // Attempt 2 succeeds + query_service_status
            (Duration::ZERO, Ok(ServiceResponse::Ok)),
            (
                Duration::ZERO,
                Ok(ServiceResponse::Status(TunnelHealthState::Connected(
                    sample_tunnel(&node.name, "162.159.192.1"),
                ))),
            ),
        ]));
        let state = BridgeState::for_test(
            store,
            pipe.clone(),
            std::env::temp_dir().join("ft_warp_retry_ok.json"),
            None,
            None,
        )
        .with_warp_retry_timings(Duration::from_millis(40), Duration::from_millis(10));

        let mut events = Vec::new();
        handle_command(&state, BridgeCommand::Connect { server: node }, &mut |e| {
            events.push(e)
        })
        .await;

        let sent = pipe.sent.lock().unwrap();
        let connect_ports: Vec<u16> = sent
            .iter()
            .filter_map(|r| match r {
                ServiceRequest::Connect(s) => Some(s.port),
                _ => None,
            })
            .collect();
        assert_eq!(connect_ports, vec![2408, 2408]);
        assert!(sent
            .iter()
            .any(|r| matches!(r, ServiceRequest::Disconnect)));
        assert!(events.iter().any(|e| matches!(
            e,
            BridgeEvent::TunnelState(t)
                if t.status == TunnelStatusKind::Connecting
                    && t.reason
                        .as_deref()
                        .is_some_and(|r| r.contains("lần 2/4") && r.contains("2408"))
        )));
        assert!(events.iter().any(|e| matches!(
            e,
            BridgeEvent::TunnelState(t) if t.status == TunnelStatusKind::Connected
        )));
        assert!(!events
            .iter()
            .any(|e| matches!(e, BridgeEvent::Error { .. })));
    }

    #[tokio::test]
    async fn warp_connect_exhausts_four_attempts_and_rotates_ports() {
        let wp = valid_warp_profile(2408);
        let store = Arc::new(MemoryStore::default());
        save_warp_profile(store.as_ref(), &wp).unwrap();
        let node = wp.to_server_node();
        let pipe = Arc::new(TimedMockPipe::with_timed_responses(vec![
            (Duration::from_millis(500), Ok(ServiceResponse::Ok)),
            (Duration::ZERO, Ok(ServiceResponse::Ok)),
            (Duration::from_millis(500), Ok(ServiceResponse::Ok)),
            (Duration::ZERO, Ok(ServiceResponse::Ok)),
            (Duration::from_millis(500), Ok(ServiceResponse::Ok)),
            (Duration::ZERO, Ok(ServiceResponse::Ok)),
            (Duration::from_millis(500), Ok(ServiceResponse::Ok)),
            (Duration::ZERO, Ok(ServiceResponse::Ok)),
        ]));
        let state = BridgeState::for_test(
            store,
            pipe.clone(),
            std::env::temp_dir().join("ft_warp_retry_exhaust.json"),
            None,
            None,
        )
        .with_warp_retry_timings(Duration::from_millis(30), Duration::from_millis(10));

        let mut events = Vec::new();
        handle_command(&state, BridgeCommand::Connect { server: node }, &mut |e| {
            events.push(e)
        })
        .await;

        let connect_ports: Vec<u16> = pipe
            .sent
            .lock()
            .unwrap()
            .iter()
            .filter_map(|r| match r {
                ServiceRequest::Connect(s) => Some(s.port),
                _ => None,
            })
            .collect();
        assert_eq!(connect_ports, vec![2408, 2408, 500, 4500]);
        assert!(events.iter().any(|e| matches!(
            e,
            BridgeEvent::Error {
                command: Some(cmd),
                ..
            } if cmd == "connect"
        )));
        assert!(matches!(
            events.last(),
            Some(BridgeEvent::TunnelState(t)) if t.status == TunnelStatusKind::Disconnected
        ));
    }

    #[tokio::test]
    async fn warp_connect_cancelled_by_disconnect_stops_retry_cleanly() {
        let wp = valid_warp_profile(2408);
        let store = Arc::new(MemoryStore::default());
        save_warp_profile(store.as_ref(), &wp).unwrap();
        let node = wp.to_server_node();
        let pipe = Arc::new(TimedMockPipe::with_timed_responses(vec![
            (Duration::from_millis(500), Ok(ServiceResponse::Ok)),
            // Disconnect response
            (Duration::ZERO, Ok(ServiceResponse::Ok)),
            // Status query inside handle_disconnect
            (Duration::ZERO, Ok(ServiceResponse::Status(TunnelHealthState::Disconnected))),
        ]));
        let state = Arc::new(
            BridgeState::for_test(
                store,
                pipe.clone(),
                std::env::temp_dir().join("ft_warp_retry_cancel.json"),
                None,
                None,
            )
            .with_warp_retry_timings(Duration::from_millis(80), Duration::from_millis(10)),
        );

        let (tx, mut rx) = mpsc::unbounded_channel();
        let st_bg = Arc::clone(&state);
        let connect_task = tokio::spawn(async move {
            handle_command(&st_bg, BridgeCommand::Connect { server: node }, &mut |e| {
                let _ = tx.send(e);
            })
            .await;
        });

        tokio::time::sleep(Duration::from_millis(15)).await;
        let mut disc_events = Vec::new();
        handle_command(&state, BridgeCommand::Disconnect, &mut |e| {
            disc_events.push(e)
        })
        .await;
        connect_task.await.unwrap();

        let mut connect_events = Vec::new();
        while let Ok(ev) = rx.try_recv() {
            connect_events.push(ev);
        }

        let connect_count = pipe
            .sent
            .lock()
            .unwrap()
            .iter()
            .filter(|r| matches!(r, ServiceRequest::Connect(_)))
            .count();
        assert_eq!(connect_count, 1);
        assert!(!connect_events
            .iter()
            .any(|e| matches!(e, BridgeEvent::Error { .. })));
        assert!(disc_events.iter().any(|e| matches!(
            e,
            BridgeEvent::TunnelState(t) if t.status == TunnelStatusKind::Disconnected
        )));
    }

    #[tokio::test]
    async fn warp_connect_fails_fast_when_service_unavailable() {
        let wp = valid_warp_profile(2408);
        let store = Arc::new(MemoryStore::default());
        save_warp_profile(store.as_ref(), &wp).unwrap();
        let node = wp.to_server_node();
        let pipe = Arc::new(TimedMockPipe::with_timed_responses(vec![(
            Duration::ZERO,
            Err(PipeError::Unavailable("service down".into())),
        )]));
        let state = BridgeState::for_test(
            store,
            pipe.clone(),
            std::env::temp_dir().join("ft_warp_retry_unavail.json"),
            None,
            None,
        )
        .with_warp_retry_timings(Duration::from_millis(40), Duration::from_millis(10));

        let mut events = Vec::new();
        handle_command(&state, BridgeCommand::Connect { server: node }, &mut |e| {
            events.push(e)
        })
        .await;

        let connect_count = pipe
            .sent
            .lock()
            .unwrap()
            .iter()
            .filter(|r| matches!(r, ServiceRequest::Connect(_)))
            .count();
        assert_eq!(connect_count, 1);
        assert!(events
            .iter()
            .any(|e| matches!(e, BridgeEvent::ServiceHealth { healthy: false, .. })));
        assert!(events
            .iter()
            .any(|e| matches!(e, BridgeEvent::Error { .. })));
    }

    #[tokio::test]
    async fn warp_connect_superseded_by_new_connect_disconnects_service_first() {
        let wp = valid_warp_profile(2408);
        let store = Arc::new(MemoryStore::default());
        save_warp_profile(store.as_ref(), &wp).unwrap();
        let node_a = wp.to_server_node();
        let node_b = ServerNode {
            name: "SG-FREE#99".into(),
            country: "SG".into(),
            domain: "sg-99.protonvpn.net".into(),
            entry_ip: "10.9.9.9".into(),
            x25519_public_key: "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=".into(),
            ..ServerNode::default()
        };
        let pipe = Arc::new(TimedMockPipe::with_timed_responses(vec![
            // Attempt 1 (WARP) stalls
            (Duration::from_millis(200), Ok(ServiceResponse::Ok)),
            // Superseding Connect(B) first sends Disconnect to cancel A in service
            (Duration::ZERO, Ok(ServiceResponse::Ok)),
            // Then Connect(B)
            (Duration::ZERO, Ok(ServiceResponse::Ok)),
            (
                Duration::ZERO,
                Ok(ServiceResponse::Status(TunnelHealthState::Connected(
                    sample_tunnel(&node_b.name, "10.9.9.9"),
                ))),
            ),
        ]));
        let state = Arc::new(
            BridgeState::for_test(
                store,
                pipe.clone(),
                std::env::temp_dir().join("ft_warp_supersede.json"),
                None,
                None,
            )
            .with_warp_retry_timings(Duration::from_millis(80), Duration::from_millis(10)),
        );
        // Seed Proton client config so validate_and_build_conf for node_b succeeds without network.
        state
            .store
            .save_client_config(&ClientConfig {
                private_key: "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=".into(),
                ..ClientConfig::default()
            })
            .unwrap();

        let cmd_a = BridgeCommand::Connect { server: node_a };
        let ticket_a = state.prepare_command(&cmd_a);
        let st_a = Arc::clone(&state);
        let (tx_a, mut rx_a) = mpsc::unbounded_channel();
        let task_a = tokio::spawn(async move {
            handle_command_with_ticket(&st_a, cmd_a, ticket_a, &mut |e| {
                let _ = tx_a.send(e);
            })
            .await;
        });
        tokio::time::sleep(Duration::from_millis(15)).await;

        let cmd_b = BridgeCommand::Connect { server: node_b };
        let ticket_b = state.prepare_command(&cmd_b);
        let mut events_b = Vec::new();
        handle_command_with_ticket(&state, cmd_b, ticket_b, &mut |e| events_b.push(e)).await;
        task_a.await.unwrap();

        let mut events_a = Vec::new();
        while let Ok(ev) = rx_a.try_recv() {
            events_a.push(ev);
        }
        assert!(!events_a
            .iter()
            .any(|e| matches!(e, BridgeEvent::Error { .. })));

        let sent = pipe.sent.lock().unwrap();
        let disc_idx = sent
            .iter()
            .position(|r| matches!(r, ServiceRequest::Disconnect))
            .expect("Disconnect should be sent before superseding Connect");
        let b_idx = sent
            .iter()
            .position(|r| matches!(r, ServiceRequest::Connect(s) if s.server_name == "SG-FREE#99"))
            .expect("Connect(B) should be sent");
        assert!(disc_idx < b_idx);
        assert!(events_b.iter().any(|e| matches!(
            e,
            BridgeEvent::TunnelState(t) if t.status == TunnelStatusKind::Connected
        )));
    }

    #[tokio::test]
    async fn warp_connect_cancelled_while_cleaning_pipe_error_exits_cleanly() {
        let wp = valid_warp_profile(2408);
        let store = Arc::new(MemoryStore::default());
        save_warp_profile(store.as_ref(), &wp).unwrap();
        let node = wp.to_server_node();
        let pipe = Arc::new(TimedMockPipe::with_timed_responses(vec![
            (Duration::ZERO, Err(PipeError::Io("broken pipe".into()))),
            // Cleanup Disconnect hangs
            (Duration::from_millis(400), Ok(ServiceResponse::Ok)),
            // User Disconnect + status
            (Duration::ZERO, Ok(ServiceResponse::Ok)),
            (
                Duration::ZERO,
                Ok(ServiceResponse::Status(TunnelHealthState::Disconnected)),
            ),
        ]));
        let state = Arc::new(
            BridgeState::for_test(
                store,
                pipe.clone(),
                std::env::temp_dir().join("ft_warp_pipe_err_cancel.json"),
                None,
                None,
            )
            .with_warp_retry_timings(Duration::from_millis(80), Duration::from_millis(10)),
        );

        let cmd = BridgeCommand::Connect { server: node };
        let ticket = state.prepare_command(&cmd);
        let st_bg = Arc::clone(&state);
        let (tx, mut rx) = mpsc::unbounded_channel();
        let start = Instant::now();
        let connect_task = tokio::spawn(async move {
            handle_command_with_ticket(&st_bg, cmd, ticket, &mut |e| {
                let _ = tx.send(e);
            })
            .await;
        });

        tokio::time::sleep(Duration::from_millis(20)).await;
        let disc_cmd = BridgeCommand::Disconnect;
        let _ = state.prepare_command(&disc_cmd);
        let mut disc_events = Vec::new();
        handle_command_with_ticket(&state, disc_cmd, None, &mut |e| disc_events.push(e)).await;
        connect_task.await.unwrap();
        assert!(start.elapsed() < Duration::from_millis(250));

        let mut connect_events = Vec::new();
        while let Ok(ev) = rx.try_recv() {
            connect_events.push(ev);
        }
        assert!(!connect_events
            .iter()
            .any(|e| matches!(e, BridgeEvent::Error { .. })));
    }

    #[tokio::test]
    async fn warp_connect_service_cancel_without_bridge_cancel_emits_disconnected() {
        let wp = valid_warp_profile(2408);
        let store = Arc::new(MemoryStore::default());
        save_warp_profile(store.as_ref(), &wp).unwrap();
        let node = wp.to_server_node();
        let pipe = Arc::new(TimedMockPipe::with_timed_responses(vec![(
            Duration::ZERO,
            Ok(ServiceResponse::Error {
                code: "CONNECT_CANCELLED".into(),
                message: "Service đã hủy kết nối.".into(),
            }),
        )]));
        let state = BridgeState::for_test(
            store,
            pipe,
            std::env::temp_dir().join("ft_warp_svc_cancel.json"),
            None,
            None,
        )
        .with_warp_retry_timings(Duration::from_millis(40), Duration::from_millis(10));

        let mut events = Vec::new();
        handle_command(&state, BridgeCommand::Connect { server: node }, &mut |e| {
            events.push(e)
        })
        .await;

        assert!(events.iter().any(|e| matches!(
            e,
            BridgeEvent::Error { command: Some(c), .. } if c == "connect"
        )));
        assert!(matches!(
            events.last(),
            Some(BridgeEvent::TunnelState(t)) if t.status == TunnelStatusKind::Disconnected
        ));
    }

    struct AndroidMockHost;

    impl PlatformHost for AndroidMockHost {
        fn platform_id(&self) -> &'static str {
            "android"
        }

        fn game_platform_tag(&self) -> freeton_core::game_catalog::GamePlatformTag {
            freeton_core::game_catalog::GamePlatformTag::Mobile
        }

        fn capabilities(&self) -> crate::host::PlatformCapabilities {
            crate::host::PlatformCapabilities::android()
        }

        fn needs_engine_dns_verification(&self) -> bool {
            true
        }
    }

    fn sample_tunnel_info() -> ActiveTunnelInfo {
        ActiveTunnelInfo {
            server_name: "SG-FREE#1".to_owned(),
            country: "SG".to_owned(),
            entry_ip: "198.51.100.20".to_owned(),
            x25519_pubkey: base64::Engine::encode(
                &base64::engine::general_purpose::STANDARD,
                [7u8; 32],
            ),
            address: "10.2.0.2/32".to_owned(),
            dns: "10.2.0.1".to_owned(),
            port: 51820,
            connected_at_unix: 1_700_000_000,
        }
    }

    #[tokio::test]
    async fn android_connect_verifies_dns_before_reporting_connected() {
        let store = Arc::new(MemoryStore::default());
        let mut cfg = ClientConfig::default();
        cfg.private_key = base64::Engine::encode(
            &base64::engine::general_purpose::STANDARD,
            [3u8; 32],
        );
        cfg.expiration = 0;
        store.save_client_config(&cfg).unwrap();

        let node = ServerNode {
            name: "SG-FREE#1".into(),
            country: "SG".into(),
            entry_country: "SG".into(),
            city: "Singapore".into(),
            load: Some(20.0),
            status: 1,
            domain: "sg-01.protonvpn.net".into(),
            entry_ip: "198.51.100.20".into(),
            exit_ip: "198.51.100.20".into(),
            x25519_public_key: sample_tunnel_info().x25519_pubkey,
            active_physical_servers: 1,
            ping_target: "198.51.100.20".into(),
            ping_ms: Some(30.0),
            latitude: None,
            longitude: None,
        };

        // Case 1: Handshake OK (Verifying) + DNS OK -> Connected
        let pipe_ok = Arc::new(MockPipe::with_responses(vec![Ok(ServiceResponse::Status(
            TunnelHealthState::Verifying(sample_tunnel_info()),
        ))]));
        let state_ok = BridgeState::for_test_with_host(
            store.clone(),
            pipe_ok,
            Arc::new(AndroidMockHost),
            std::env::temp_dir().join("ft_android_dns_ok.json"),
            None,
            None,
        )
        .with_dns_verify_override(Arc::new(|_, _, _| true));

        let mut events_ok = Vec::new();
        handle_command(&state_ok, BridgeCommand::Connect { server: node.clone() }, &mut |e| {
            events_ok.push(e)
        })
        .await;
        assert!(events_ok.iter().any(|e| matches!(
            e,
            BridgeEvent::TunnelState(t) if t.status == TunnelStatusKind::Verifying
        )));
        assert!(events_ok.iter().any(|e| matches!(
            e,
            BridgeEvent::TunnelState(t) if t.status == TunnelStatusKind::Connected
        )));

        // Case 2: Handshake OK (Verifying) + DNS FAIL -> Unverified (never Connected!)
        let pipe_fail = Arc::new(MockPipe::with_responses(vec![Ok(ServiceResponse::Status(
            TunnelHealthState::Verifying(sample_tunnel_info()),
        ))]));
        let state_fail = BridgeState::for_test_with_host(
            store,
            pipe_fail,
            Arc::new(AndroidMockHost),
            std::env::temp_dir().join("ft_android_dns_fail.json"),
            None,
            None,
        )
        .with_dns_verify_override(Arc::new(|_, _, _| false));

        let mut events_fail = Vec::new();
        handle_command(&state_fail, BridgeCommand::Connect { server: node.clone() }, &mut |e| {
            events_fail.push(e)
        })
        .await;
        assert!(!events_fail.iter().any(|e| matches!(
            e,
            BridgeEvent::TunnelState(t) if t.status == TunnelStatusKind::Connected
        )));
        assert!(events_fail.iter().any(|e| matches!(
            e,
            BridgeEvent::TunnelState(t) if t.status == TunnelStatusKind::Unverified
        )));

        // Case 3: ServiceResponse::Ok while status is Disconnected MUST NOT fabricate Connected on Android.
        let pipe_unverified_ok = Arc::new(MockPipe::with_responses(vec![
            Ok(ServiceResponse::Ok),
            Ok(ServiceResponse::Status(TunnelHealthState::Disconnected)),
        ]));
        let state_no_fake = BridgeState::for_test_with_host(
            Arc::new(MemoryStore::default()),
            pipe_unverified_ok,
            Arc::new(AndroidMockHost),
            std::env::temp_dir().join("ft_android_no_fake.json"),
            None,
            None,
        );
        let mut fake_cfg = ClientConfig::default();
        fake_cfg.private_key = base64::Engine::encode(
            &base64::engine::general_purpose::STANDARD,
            [3u8; 32],
        );
        state_no_fake.store.save_client_config(&fake_cfg).unwrap();
        let mut events_no_fake = Vec::new();
        handle_command(&state_no_fake, BridgeCommand::Connect { server: node }, &mut |e| {
            events_no_fake.push(e)
        })
        .await;
        assert!(!events_no_fake.iter().any(|e| matches!(
            e,
            BridgeEvent::TunnelState(t) if t.status == TunnelStatusKind::Connected
        )));
        assert!(events_no_fake.iter().any(|e| matches!(e, BridgeEvent::Error { .. })));
    }

    #[tokio::test]
    async fn refresh_game_catalog_updates_from_local_server_and_keeps_cache_on_error() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let body = r#"{
          "schema_version": 1,
          "revision": 9,
          "updated_at": "2026-12-26",
          "games": [
            {
              "id": "pc-only-test",
              "display_name": "PC Only",
              "platforms": ["pc"],
              "servers": [{"id":"p1","display_name":"SG","region":"asia","probe_host":"dynamodb.ap-southeast-1.amazonaws.com","probe_port":80,"protocol":"http_keep_alive","latitude":1.35,"longitude":103.82}]
            },
            {
              "id": "mobile-new-test",
              "display_name": "Mobile New",
              "platforms": ["mobile"],
              "servers": [{"id":"m1","display_name":"SG","region":"asia","probe_host":"dynamodb.ap-southeast-1.amazonaws.com","probe_port":80,"protocol":"http_keep_alive","latitude":1.35,"longitude":103.82}]
            }
          ]
        }"#;
        let server_task = tokio::spawn(async move {
            // Serve 1 valid response and 1 malformed response
            for payload in [body, "{malformed-json"] {
                let (mut sock, _) = listener.accept().await.unwrap();
                let mut req_buf = [0u8; 1024];
                let _ = sock.read(&mut req_buf).await;
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nETag: \"rev9\"\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    payload.len(),
                    payload
                );
                let _ = sock.write_all(resp.as_bytes()).await;
            }
        });

        let dir = std::env::temp_dir().join(format!("ft_engine_cat_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let cache_path = dir.join("servers_cache.json");
        let store = Arc::new(MemoryStore::default());
        let pipe = Arc::new(MockPipe::with_responses(vec![]));
        let state = BridgeState::for_test_with_host(
            store,
            pipe,
            Arc::new(AndroidMockHost),
            cache_path,
            None,
            None,
        )
        .with_game_catalog_url(Some(format!("http://{addr}/games-catalog.json")));

        let mut evs = Vec::new();
        handle_command(&state, BridgeCommand::RefreshGameCatalog { force: true }, &mut |e| {
            evs.push(e)
        })
        .await;
        let updated = evs.iter().find_map(|e| match e {
            BridgeEvent::GameCatalogUpdated { game_catalog, meta, .. } => Some((game_catalog, meta)),
            _ => None,
        });
        let (games, meta) = updated.expect("should emit GameCatalogUpdated");
        assert_eq!(meta.source, "remote");
        assert_eq!(meta.revision, 9);
        assert_eq!(games.len(), 2);
        assert!(games.iter().any(|g| g.id == "mobile-new-test"));
        assert!(games.iter().any(|g| g.id == "pc-only-test"));

        // Second refresh receives malformed JSON -> retains rev 9 catalog cleanly!
        let mut evs2 = Vec::new();
        handle_command(&state, BridgeCommand::RefreshGameCatalog { force: true }, &mut |e| {
            evs2.push(e)
        })
        .await;
        let retained = evs2.iter().find_map(|e| match e {
            BridgeEvent::GameCatalogUpdated { game_catalog, meta, notice } => Some((game_catalog, meta, notice)),
            _ => None,
        });
        let (games2, meta2, notice2) = retained.expect("should emit retained catalog notice");
        assert_eq!(meta2.revision, 9);
        assert_eq!(games2.len(), 2);
        assert!(games2.iter().any(|g| g.id == "mobile-new-test"));
        assert!(notice2.is_some());

        server_task.await.unwrap();
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn import_conf_content_validates_fail_closed_and_game_benchmark_guides_empty_servers() {
        let store = Arc::new(MemoryStore::default());
        let pipe = Arc::new(MockPipe::with_responses(vec![]));
        let state = BridgeState::for_test_with_host(
            store,
            pipe,
            Arc::new(AndroidMockHost),
            std::env::temp_dir().join("ft_import_conf_test.json"),
            None,
            None,
        );

        let mut bad_evs = Vec::new();
        handle_command(
            &state,
            BridgeCommand::ImportConfContent {
                kind: "wg".to_owned(),
                content: "[Interface]\nPrivateKey = not-a-key\n".to_owned(),
            },
            &mut |e| bad_evs.push(e),
        )
        .await;
        assert!(bad_evs.iter().any(|e| matches!(
            e,
            BridgeEvent::WgConfImported { error: Some(_), .. }
        )));

        let valid_key = base64::Engine::encode(
            &base64::engine::general_purpose::STANDARD,
            [9u8; 32],
        );
        let mut ok_evs = Vec::new();
        handle_command(
            &state,
            BridgeCommand::ImportConfContent {
                kind: "wg".to_owned(),
                content: format!("[Interface]\nPrivateKey = {valid_key}\nDNS = 1.1.1.1\n"),
            },
            &mut |e| ok_evs.push(e),
        )
        .await;
        assert!(ok_evs.iter().any(|e| matches!(
            e,
            BridgeEvent::WgConfImported { error: None, private_key, .. } if private_key == &valid_key
        )));

        // Empty candidate VPN pool returns friendly Vietnamese guidance instead of empty run.
        let mut bench_evs = Vec::new();
        handle_command(
            &state,
            BridgeCommand::StartGameBenchmark {
                generation: 42,
                game_id: "roblox".to_owned(),
                server_id: "rb-singapore".to_owned(),
                candidates: vec![],
                user_location: None,
            },
            &mut |e| bench_evs.push(e),
        )
        .await;
        assert!(bench_evs.iter().any(|e| matches!(
            e,
            BridgeEvent::GameBenchmarkUpdate { generation: 42, stage, error: Some(msg), .. }
                if stage == "error" && msg.contains("Quét máy chủ")
        )));
    }

    struct SpyWindowsHost {
        startup: StdMutex<bool>,
        calls: StdMutex<Vec<(bool, bool)>>,
    }

    impl SpyWindowsHost {
        fn new(initial_startup: bool) -> Self {
            Self {
                startup: StdMutex::new(initial_startup),
                calls: StdMutex::new(Vec::new()),
            }
        }
    }

    impl PlatformHost for SpyWindowsHost {
        fn platform_id(&self) -> &'static str {
            "windows"
        }
        fn game_platform_tag(&self) -> GamePlatformTag {
            GamePlatformTag::Pc
        }
        fn capabilities(&self) -> crate::host::PlatformCapabilities {
            crate::host::PlatformCapabilities::windows()
        }
        fn startup_enabled(&self) -> bool {
            *self.startup.lock().unwrap()
        }
        fn set_startup_enabled(&self, enable: bool, start_minimized: bool) -> Result<(), String> {
            self.calls.lock().unwrap().push((enable, start_minimized));
            *self.startup.lock().unwrap() = enable;
            Ok(())
        }
    }

    #[tokio::test]
    async fn windows_game_catalog_parity_fail_closed_and_no_static_fallback() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let valid_pc_body = r#"{
          "schema_version": 1,
          "revision": 12,
          "updated_at": "2026-12-25",
          "games": [
            {
              "id": "win-new-pc",
              "display_name": "Windows New PC",
              "platforms": ["pc"],
              "servers": [{"id":"w-sg","display_name":"Singapore","region":"asia","probe_host":"dynamodb.ap-southeast-1.amazonaws.com","probe_port":80,"protocol":"http_keep_alive","latitude":1.35,"longitude":103.82}]
            },
            {
              "id": "win-cross",
              "display_name": "Cross Game",
              "platforms": ["pc", "mobile"],
              "servers": [{"id":"c-sg","display_name":"Singapore","region":"asia","probe_host":"dynamodb.ap-southeast-1.amazonaws.com","probe_port":80,"protocol":"http_keep_alive","latitude":1.35,"longitude":103.82}]
            }
          ]
        }"#;
        let zero_pc_body = r#"{
          "schema_version": 1,
          "revision": 13,
          "updated_at": "2026-12-25",
          "games": [
            {
              "id": "mobile-only",
              "display_name": "Mobile Only",
              "platforms": ["mobile"],
              "servers": [{"id":"m-sg","display_name":"Singapore","region":"asia","probe_host":"dynamodb.ap-southeast-1.amazonaws.com","probe_port":80,"protocol":"http_keep_alive","latitude":1.35,"longitude":103.82}]
            }
          ]
        }"#;
        let server_task = tokio::spawn(async move {
            for payload in [valid_pc_body, zero_pc_body, "{broken-json"] {
                let (mut sock, _) = listener.accept().await.unwrap();
                let mut req_buf = [0u8; 1024];
                let _ = sock.read(&mut req_buf).await;
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nETag: \"rev\"\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    payload.len(),
                    payload
                );
                let _ = sock.write_all(resp.as_bytes()).await;
            }
        });

        let dir = std::env::temp_dir().join(format!("ft_win_cat_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let cache_path = dir.join("servers_cache.json");
        let store = Arc::new(MemoryStore::default());
        let pipe = Arc::new(MockPipe::with_responses(vec![Ok(ServiceResponse::Status(
            TunnelHealthState::Disconnected,
        ))]));
        let state = BridgeState::for_test_with_host(
            store,
            pipe,
            Arc::new(SpyWindowsHost::new(false)),
            cache_path,
            None,
            None,
        )
        .with_game_catalog_url(Some(format!("http://{addr}/games-catalog.json")));

        let mut init_evs = Vec::new();
        handle_command(&state, BridgeCommand::Init, &mut |e| init_evs.push(e)).await;
        assert!(init_evs.iter().any(|e| matches!(
            e,
            BridgeEvent::InitState { platform, game_catalog, .. }
                if platform == "windows" && game_catalog.iter().any(|g| g.id == "valorant")
        )));

        // Refresh loads rev 12 with new pc + cross-platform games.
        let mut ref1 = Vec::new();
        handle_command(&state, BridgeCommand::RefreshGameCatalog { force: true }, &mut |e| {
            ref1.push(e)
        })
        .await;
        assert!(ref1.iter().any(|e| matches!(
            e,
            BridgeEvent::GameCatalogUpdated { game_catalog, meta, .. }
                if meta.source == "remote"
                    && meta.revision == 12
                    && game_catalog.iter().any(|g| g.id == "win-new-pc")
                    && game_catalog.iter().any(|g| g.id == "win-cross")
        )));

        // Static legacy game removed from active JSON catalog MUST fail benchmark (no static fallback).
        let mut removed_bench = Vec::new();
        handle_command(
            &state,
            BridgeCommand::StartGameBenchmark {
                generation: 99,
                game_id: "valorant".to_owned(),
                server_id: "ap-singapore".to_owned(),
                candidates: vec![],
                user_location: None,
            },
            &mut |e| removed_bench.push(e),
        )
        .await;
        assert!(removed_bench.iter().any(|e| matches!(
            e,
            BridgeEvent::GameBenchmarkUpdate { generation: 99, stage, error: Some(msg), .. }
                if stage == "error" && msg.contains("danh mục hiện tại")
        )));

        // Zero-PC JSON and malformed JSON both retain rev 12 fail-closed.
        for _ in 0..2 {
            let mut evs = Vec::new();
            handle_command(&state, BridgeCommand::RefreshGameCatalog { force: true }, &mut |e| {
                evs.push(e)
            })
            .await;
            assert!(evs.iter().any(|e| matches!(
                e,
                BridgeEvent::GameCatalogUpdated { game_catalog, meta, notice: Some(_) }
                    if meta.revision == 12 && game_catalog.iter().any(|g| g.id == "win-new-pc")
            )));
        }

        server_task.await.unwrap();
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn save_settings_syncs_start_minimized_registry_matrix_and_skips_on_android() {
        fn make_cmd(startup_enabled: Option<bool>, start_minimized: bool) -> BridgeCommand {
            BridgeCommand::SaveSettings {
                private_key: String::new(),
                address: "10.2.0.2/32".to_owned(),
                dns: "1.1.1.1".to_owned(),
                port: "51820".to_owned(),
                animations_enabled: true,
                auto_check_update: true,
                debug_mode: false,
                custom_update_url: String::new(),
                allow_lan_access: false,
                excluded_ips: String::new(),
                ui_theme: freeton_core::storage::UiThemeMode::Teal,
                startup_enabled,
                start_minimized,
            }
        }

        let store = Arc::new(MemoryStore::default());
        let spy = Arc::new(SpyWindowsHost::new(false));
        let state = BridgeState::for_test_with_host(
            store.clone(),
            Arc::new(MockPipe::with_responses(vec![])),
            spy.clone(),
            std::env::temp_dir().join("ft_startup_matrix.json"),
            None,
            None,
        );

        // (false, false)
        handle_command(&state, make_cmd(Some(false), false), &mut |_| {}).await;
        // (false, true) -> persisted independently, startup stays disabled
        handle_command(&state, make_cmd(Some(false), true), &mut |_| {}).await;
        assert!(store.load_client_config().unwrap().start_minimized);
        // (true, false)
        handle_command(&state, make_cmd(Some(true), false), &mut |_| {}).await;
        // (true, true)
        handle_command(&state, make_cmd(Some(true), true), &mut |_| {}).await;
        // Only toggling start_minimized while startup_enabled == true (startup_enabled: None) rewrites Run key
        handle_command(&state, make_cmd(None, false), &mut |_| {}).await;

        assert_eq!(
            *spy.calls.lock().unwrap(),
            vec![
                (false, false),
                (false, true),
                (true, false),
                (true, true),
                (true, false),
            ]
        );

        // Android host persists client_config without ever invoking OS startup APIs.
        let android_store = Arc::new(MemoryStore::default());
        let android_state = BridgeState::for_test_with_host(
            android_store.clone(),
            Arc::new(MockPipe::with_responses(vec![])),
            Arc::new(AndroidMockHost),
            std::env::temp_dir().join("ft_startup_android.json"),
            None,
            None,
        );
        let mut evs = Vec::new();
        handle_command(&android_state, make_cmd(Some(true), true), &mut |e| evs.push(e)).await;
        assert!(evs.iter().any(|e| matches!(
            e,
            BridgeEvent::SettingsSaved { warning: None, startup_enabled: false, .. }
        )));
    }
}
