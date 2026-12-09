use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex as StdMutex};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use freeton_core::api::{ApiError, LoginOutcome, ProtonClient, ServerNode};
use freeton_core::ping::{ping_servers, DEFAULT_PING_TIMEOUT_MS, DEFAULT_PING_WORKERS};
use freeton_core::storage::{
    read_windows_accent_color, read_windows_geo_country_code, session_username_key,
    CredentialStore, ServerCacheManager, StoredAuthSession, WindowsCredentialStore,
    KEYRING_ACCOUNT_SRP, KEYRING_SERVICE_SRP,
};
use freeton_core::warp::{
    delete_warp_profile, is_warp_server, load_warp_profile, probe_warp_pop_and_ping,
    register_warp_profile, resolve_warp_endpoint, save_warp_profile, WarpProfile,
};
use freeton_core::wg::{
    validate_and_build_conf, validate_and_build_warp_conf, ActiveTunnelInfo, ServiceRequest,
    ServiceResponse, TunnelHealthState,
};
use tracing::{debug, warn};

use crate::pipe::{
    NamedPipeTransport, PipeError, PipeTransport, PIPE_CONNECT_TIMEOUT, PIPE_CONTROL_TIMEOUT,
    PIPE_STATUS_TIMEOUT,
};
use crate::protocol::{
    BridgeCommand, BridgeEvent, NoticeLevelPayload, ServiceHealthPayload, TunnelStatePayload,
    TunnelStatusKind, UserLocationPayload, WarpSummary,
};

pub type WarpProbeFn = Arc<dyn Fn(&mut WarpProfile) + Send + Sync>;

pub struct BridgeState {
    pub store: Arc<dyn CredentialStore>,
    pub pipe: Arc<dyn PipeTransport>,
    pub cache_path: PathBuf,
    pub proton: ProtonClient,
    pending_2fa: StdMutex<HashMap<String, (String, StoredAuthSession)>>,
    next_pending_id: AtomicU64,
    warp_probe_override: Option<WarpProbeFn>,
    cached_public_ip: StdMutex<Option<(i64, String)>>,
}

impl BridgeState {
    pub fn new_production() -> Self {
        let store: Arc<dyn CredentialStore> = Arc::new(WindowsCredentialStore::new());
        let pipe: Arc<dyn PipeTransport> = Arc::new(NamedPipeTransport::default());
        let cache_path = ServerCacheManager::default_cache_path();
        let proton = ProtonClient::new(Arc::clone(&store));
        Self {
            store,
            pipe,
            cache_path,
            proton,
            pending_2fa: StdMutex::new(HashMap::new()),
            next_pending_id: AtomicU64::new(1),
            warp_probe_override: None,
            cached_public_ip: StdMutex::new(None),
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
        let proton = proton_override.unwrap_or_else(|| ProtonClient::new(Arc::clone(&store)));
        Self {
            store,
            pipe,
            cache_path,
            proton,
            pending_2fa: StdMutex::new(HashMap::new()),
            next_pending_id: AtomicU64::new(1),
            warp_probe_override,
            cached_public_ip: StdMutex::new(None),
        }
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
        BridgeCommand::Connect { server } => handle_connect(state, server, emit).await,
        BridgeCommand::Disconnect => handle_disconnect(state, emit).await,
        BridgeCommand::RefreshStatus => {
            let (health, mut tunnel, _) = query_service_status(state.pipe.as_ref()).await;
            resolve_cached_public_ip(state, &mut tunnel).await;
            emit(BridgeEvent::ServiceHealth {
                healthy: health.healthy,
                error: health.error,
            });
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
    let accent = read_windows_accent_color().map(|(r, g, b)| [r, g, b]);
    let user_location = offline_location(read_windows_geo_country_code());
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

    emit(BridgeEvent::InitState {
        is_logged_in,
        account,
        ui_theme: cfg.ui_theme,
        animations_enabled: cfg.animations_enabled,
        windows_accent_rgb: accent,
        user_location,
        servers,
        warp: warp.as_ref().map(WarpSummary::from),
        service_health,
        tunnel_state: tunnel_state.clone(),
    });

    if needs_ip_lookup && tunnel_state.live_public_ip.is_none() {
        resolve_cached_public_ip(state, &mut tunnel_state).await;
        if tunnel_state.live_public_ip.is_some() {
            emit(BridgeEvent::TunnelState(tunnel_state));
        }
    }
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
                    message: err.to_string(),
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
    match state.proton.login_srp(&trimmed_user, &password, None).await {
        Ok(LoginOutcome::Authenticated(_)) => {
            emit(BridgeEvent::LoginSuccess {
                account: trimmed_user,
            });
        }
        Ok(LoginOutcome::NeedsTwoFactor(pending_session)) => {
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
                            message: err.to_string(),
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
        Ok(LoginOutcome::NeedsHumanVerification { .. }) => {
            emit(BridgeEvent::LoginCaptchaRequired {
                message: "Proton yêu cầu xác minh CAPTCHA. Bản thử nghiệm Flutter chưa tích hợp WebView2 CAPTCHA — bạn hãy mở bản Freeton VPN cũ (egui) đăng nhập 1 lần, bản Flutter sẽ tự dùng chung phiên đã lưu.".to_owned(),
            });
        }
        Err(err) => {
            emit(BridgeEvent::LoginError {
                title: "Đăng nhập thất bại".to_owned(),
                message: err.to_string(),
                detail: format!("{err:?}"),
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
                text: "Đang kiểm tra PoP & ping Cloudflare WARP...".to_owned(),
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
        text: "Đang lấy danh sách máy chủ Proton VPN...".to_owned(),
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

            emit(BridgeEvent::ScanProgress {
                text: format!("Đang đo ping {} máy chủ...", servers.len()),
            });
            ping_servers(
                &mut servers,
                DEFAULT_PING_TIMEOUT_MS,
                DEFAULT_PING_WORKERS,
                |_, _| {},
            )
            .await;

            if let Err(err) =
                ServerCacheManager::save(&state.cache_path, Some(&raw_payload), &servers)
            {
                debug!(error = %err, "failed saving servers cache");
            }
            if let Some(ref mut wp) = warp {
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

async fn handle_connect(
    state: &BridgeState,
    server: ServerNode,
    emit: &mut (dyn FnMut(BridgeEvent) + Send),
) {
    emit(BridgeEvent::TunnelState(
        TunnelStatePayload::from_health_state(&TunnelHealthState::Connecting, None),
    ));

    let spec = if is_warp_server(&server) {
        let Ok(Some(wp)) = load_warp_profile(state.store.as_ref()) else {
            emit(BridgeEvent::Error {
                command: Some("connect".to_owned()),
                message: "Chưa có hồ sơ Cloudflare WARP.".to_owned(),
            });
            emit(BridgeEvent::TunnelState(
                TunnelStatePayload::from_health_state(&TunnelHealthState::Disconnected, None),
            ));
            return;
        };
        let cfg = state.store.load_client_config().unwrap_or_default();
        match validate_and_build_warp_conf(&server, &wp, &cfg) {
            Ok((spec, _)) => spec,
            Err(err) => {
                emit(BridgeEvent::Error {
                    command: Some("connect".to_owned()),
                    message: err.to_string(),
                });
                emit(BridgeEvent::TunnelState(
                    TunnelStatePayload::from_health_state(&TunnelHealthState::Disconnected, None),
                ));
                return;
            }
        }
    } else {
        let config = match state.proton.ensure_wg_key(false).await {
            Ok(cfg) => cfg,
            Err(err) => {
                emit(BridgeEvent::Error {
                    command: Some("connect".to_owned()),
                    message: format!("Không thể cấp khóa WireGuard: {err}"),
                });
                emit(BridgeEvent::TunnelState(
                    TunnelStatePayload::from_health_state(&TunnelHealthState::Disconnected, None),
                ));
                return;
            }
        };
        match validate_and_build_conf(&server, &config) {
            Ok((spec, _)) => spec,
            Err(err) => {
                emit(BridgeEvent::Error {
                    command: Some("connect".to_owned()),
                    message: err.to_string(),
                });
                emit(BridgeEvent::TunnelState(
                    TunnelStatePayload::from_health_state(&TunnelHealthState::Disconnected, None),
                ));
                return;
            }
        }
    };

    let req = ServiceRequest::Connect(spec.clone());
    match state.pipe.send_request(&req, PIPE_CONNECT_TIMEOUT).await {
        Ok(ServiceResponse::Ok) => {
            let (health, mut tunnel, _) = query_service_status(state.pipe.as_ref()).await;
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
            emit(BridgeEvent::TunnelState(tunnel.clone()));
            if tunnel.status == TunnelStatusKind::Connected {
                resolve_cached_public_ip(state, &mut tunnel).await;
                if tunnel.live_public_ip.is_some() {
                    emit(BridgeEvent::TunnelState(tunnel));
                }
            }
        }
        Ok(ServiceResponse::Status(health_state)) => {
            let mut tunnel = TunnelStatePayload::from_health_state(&health_state, None);
            emit(BridgeEvent::TunnelState(tunnel.clone()));
            if tunnel.status == TunnelStatusKind::Connected {
                resolve_cached_public_ip(state, &mut tunnel).await;
                if tunnel.live_public_ip.is_some() {
                    emit(BridgeEvent::TunnelState(tunnel));
                }
            }
        }
        Ok(ServiceResponse::Error { message, .. }) => {
            emit(BridgeEvent::Error {
                command: Some("connect".to_owned()),
                message,
            });
            emit(BridgeEvent::TunnelState(
                TunnelStatePayload::from_health_state(&TunnelHealthState::Disconnected, None),
            ));
        }
        Err(PipeError::Unavailable(err)) => {
            emit(BridgeEvent::ServiceHealth {
                healthy: false,
                error: Some(err.clone()),
            });
            emit(BridgeEvent::Error {
                command: Some("connect".to_owned()),
                message: format!("Dịch vụ FreetonVPNService chưa sẵn sàng: {err}"),
            });
            emit(BridgeEvent::TunnelState(
                TunnelStatePayload::from_health_state(&TunnelHealthState::Disconnected, None),
            ));
        }
        Err(err) => {
            emit(BridgeEvent::Error {
                command: Some("connect".to_owned()),
                message: err.to_string(),
            });
            let _ = Instant::now();
            emit(BridgeEvent::TunnelState(
                TunnelStatePayload::from_health_state(&TunnelHealthState::Disconnected, None),
            ));
        }
    }
}

async fn handle_disconnect(state: &BridgeState, emit: &mut (dyn FnMut(BridgeEvent) + Send)) {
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
            emit(BridgeEvent::TunnelState(tunnel));
        }
        Err(PipeError::Unavailable(err)) => {
            emit(BridgeEvent::ServiceHealth {
                healthy: false,
                error: Some(err.clone()),
            });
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
                });
                return;
            }
            let node = profile.to_server_node();
            emit(BridgeEvent::WarpUpdated {
                warp: Some(WarpSummary::from(&profile)),
                server_node: Some(node),
                error: None,
            });
        }
        Err(err) => {
            emit(BridgeEvent::WarpUpdated {
                warp: existing.as_ref().map(WarpSummary::from),
                server_node: existing.as_ref().map(WarpProfile::to_server_node),
                error: Some(err),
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
            });
            return;
        }
    }

    if let Err(err) = delete_warp_profile(state.store.as_ref()) {
        emit(BridgeEvent::WarpUpdated {
            warp: warp.as_ref().map(WarpSummary::from),
            server_node: warp.as_ref().map(WarpProfile::to_server_node),
            error: Some(format!("Không thể xóa WARP: {err}")),
        });
        return;
    }
    emit(BridgeEvent::WarpUpdated {
        warp: None,
        server_node: None,
        error: None,
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pipe::PipeFuture;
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

        assert!(events.iter().any(|e| matches!(e, BridgeEvent::LoginError { .. })));
        assert!(state.pending_2fa.lock().unwrap().contains_key("2fa-1"));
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
}
