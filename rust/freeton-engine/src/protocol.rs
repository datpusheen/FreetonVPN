use freeton_core::api::{ServerNode, UserLocation};
use freeton_core::game_catalog::{GameCatalogMeta, GameProfileEntry};
use freeton_core::game_mode::{
    DirectProbeResult, GameProbeProtocol, GameRecommendation, GameRegionGroup, GAME_CATALOG,
};
use freeton_core::storage::{ClientConfig, UiThemeMode};
use freeton_core::updater::UpdateInfo;
use freeton_core::warp::WarpProfile;
use freeton_core::wg::{ActiveTunnelInfo, TunnelHealthState};
use serde::{Deserialize, Serialize};

use crate::host::{PlatformCapabilities, TrayActionKind};

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum BridgeCommand {
    Init,
    SrpLogin {
        username: String,
        password: String,
        #[serde(default)]
        two_factor: String,
        #[serde(default)]
        pending_session_id: Option<String>,
    },
    Logout,
    ScanServers {
        #[serde(default = "default_true")]
        fetch_location: bool,
    },
    Connect {
        server: ServerNode,
    },
    Disconnect,
    RefreshStatus,
    UpdateUiPrefs {
        #[serde(default)]
        ui_theme: Option<UiThemeMode>,
        #[serde(default)]
        animations_enabled: Option<bool>,
    },
    WarpRegister,
    WarpDelete,
    ImportWarpConf,
    ImportConfContent {
        kind: String,
        content: String,
    },
    RefreshGameCatalog {
        #[serde(default)]
        force: bool,
    },
    SaveSettings {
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
        ui_theme: UiThemeMode,
        #[serde(default)]
        startup_enabled: Option<bool>,
    },
    FetchWgKey,
    ImportWgConf,
    ExportWgConf {
        server: ServerNode,
    },
    RepairService,
    CheckUpdate {
        #[serde(default)]
        manual: bool,
        #[serde(default)]
        custom_url: Option<String>,
    },
    DownloadUpdate {
        info: UpdateInfo,
    },
    CancelUpdateDownload,
    StartGameBenchmark {
        generation: u64,
        game_id: String,
        server_id: String,
        candidates: Vec<ServerNode>,
        #[serde(default)]
        user_location: Option<[f64; 2]>,
    },
    CancelGameBenchmark {
        generation: u64,
    },
    OpenUrl {
        url: String,
    },
    OpenLogFolder,
    OpenRealtimeLogCli,
    StartTray,
    ShutdownOnExit,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NoticeLevelPayload {
    Info,
    Warning,
    Success,
    Error,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UserLocationPayload {
    pub country: Option<String>,
    pub lat: f32,
    pub lon: f32,
}

impl From<&UserLocation> for UserLocationPayload {
    fn from(loc: &UserLocation) -> Self {
        Self {
            country: loc.country.clone(),
            lat: loc.lat,
            lon: loc.lon,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WarpSummary {
    pub display_brand: String,
    pub is_warp_plus: bool,
    pub account_id: String,
    pub colo: Option<String>,
    pub country: Option<String>,
    pub city: Option<String>,
    pub ping_ms: Option<f64>,
}

impl From<&WarpProfile> for WarpSummary {
    fn from(profile: &WarpProfile) -> Self {
        Self {
            display_brand: profile.display_brand().to_owned(),
            is_warp_plus: profile.is_warp_plus(),
            account_id: profile.account_id.clone(),
            colo: profile.colo.clone(),
            country: profile.country.clone(),
            city: profile.city.clone(),
            ping_ms: profile.ping_ms,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ServiceHealthPayload {
    pub healthy: bool,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TunnelStatusKind {
    Disconnected,
    Connecting,
    Verifying,
    Connected,
    Unverified,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TunnelStatePayload {
    pub status: TunnelStatusKind,
    pub active_tunnel: Option<ActiveTunnelInfo>,
    pub reason: Option<String>,
    pub live_public_ip: Option<String>,
}

impl TunnelStatePayload {
    pub fn from_health_state(state: &TunnelHealthState, live_public_ip: Option<String>) -> Self {
        match state {
            TunnelHealthState::Disconnected => Self {
                status: TunnelStatusKind::Disconnected,
                active_tunnel: None,
                reason: None,
                live_public_ip: None,
            },
            TunnelHealthState::Connecting => Self {
                status: TunnelStatusKind::Connecting,
                active_tunnel: None,
                reason: None,
                live_public_ip: None,
            },
            TunnelHealthState::Verifying(info) => Self {
                status: TunnelStatusKind::Verifying,
                active_tunnel: Some(info.clone()),
                reason: None,
                live_public_ip: None,
            },
            TunnelHealthState::Connected(info) => Self {
                status: TunnelStatusKind::Connected,
                active_tunnel: Some(info.clone()),
                reason: None,
                live_public_ip,
            },
            TunnelHealthState::Unverified { info, reason } => Self {
                status: TunnelStatusKind::Unverified,
                active_tunnel: Some(info.clone()),
                reason: Some(reason.clone()),
                live_public_ip: None,
            },
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClientConfigPayload {
    pub private_key: String,
    pub public_key: String,
    pub expiration: i64,
    pub address: String,
    pub dns: String,
    pub port: String,
    pub animations_enabled: bool,
    pub auto_check_update: bool,
    pub debug_mode: bool,
    pub custom_update_url: String,
    pub allow_lan_access: bool,
    pub excluded_ips: String,
    pub ui_theme: UiThemeMode,
}

impl From<&ClientConfig> for ClientConfigPayload {
    fn from(cfg: &ClientConfig) -> Self {
        Self {
            private_key: cfg.private_key.clone(),
            public_key: cfg.public_key.clone(),
            expiration: cfg.expiration,
            address: cfg.address.clone(),
            dns: cfg.dns.clone(),
            port: cfg.port.clone(),
            animations_enabled: cfg.animations_enabled,
            auto_check_update: cfg.auto_check_update,
            debug_mode: cfg.debug_mode,
            custom_update_url: cfg.custom_update_url.clone(),
            allow_lan_access: cfg.allow_lan_access,
            excluded_ips: cfg.excluded_ips.clone(),
            ui_theme: cfg.ui_theme,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GameCatalogMetaPayload {
    pub source: String,
    pub revision: u64,
    pub updated_at: String,
}

impl From<&GameCatalogMeta> for GameCatalogMetaPayload {
    fn from(meta: &GameCatalogMeta) -> Self {
        Self {
            source: meta.source.as_str().to_owned(),
            revision: meta.revision,
            updated_at: meta.updated_at.clone(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GameServerTargetPayload {
    pub id: String,
    pub display_name: String,
    pub region: String,
    pub probe_host: String,
    pub probe_port: u16,
    pub protocol: String,
    pub latitude: f64,
    pub longitude: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GameProfilePayload {
    pub id: String,
    pub display_name: String,
    #[serde(default)]
    pub platforms: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon_url: Option<String>,
    pub servers: Vec<GameServerTargetPayload>,
}

pub fn game_catalog_entries_payload(entries: &[GameProfileEntry]) -> Vec<GameProfilePayload> {
    entries
        .iter()
        .map(|g| GameProfilePayload {
            id: g.id.clone(),
            display_name: g.display_name.clone(),
            platforms: g.platforms.iter().map(|p| p.as_str().to_owned()).collect(),
            icon_url: g.icon_url.clone(),
            servers: g
                .servers
                .iter()
                .map(|s| GameServerTargetPayload {
                    id: s.id.clone(),
                    display_name: s.display_name.clone(),
                    region: s.region_str().to_owned(),
                    probe_host: s.probe_host.clone(),
                    probe_port: s.probe_port,
                    protocol: s.protocol_str().to_owned(),
                    latitude: s.latitude,
                    longitude: s.longitude,
                })
                .collect(),
        })
        .collect()
}

pub fn game_catalog_payload() -> Vec<GameProfilePayload> {
    GAME_CATALOG
        .iter()
        .map(|g| GameProfilePayload {
            id: g.id.to_owned(),
            display_name: g.display_name.to_owned(),
            platforms: vec!["pc".to_owned()],
            icon_url: None,
            servers: g
                .servers
                .iter()
                .map(|s| GameServerTargetPayload {
                    id: s.id.to_owned(),
                    display_name: s.display_name.to_owned(),
                    region: match s.region {
                        GameRegionGroup::Asia => "asia".to_owned(),
                        GameRegionGroup::Europe => "europe".to_owned(),
                        GameRegionGroup::Americas => "americas".to_owned(),
                    },
                    probe_host: s.probe_host.to_owned(),
                    probe_port: s.probe_port,
                    protocol: match s.protocol {
                        GameProbeProtocol::HttpKeepAlive => "http_keep_alive".to_owned(),
                        GameProbeProtocol::MinecraftSlp => "minecraft_slp".to_owned(),
                    },
                    latitude: s.latitude,
                    longitude: s.longitude,
                })
                .collect(),
        })
        .collect()
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DirectProbePayload {
    pub samples_ms: Vec<f64>,
    pub median_ms: Option<f64>,
    pub jitter_ms: Option<f64>,
    pub error: Option<String>,
}

impl From<&DirectProbeResult> for DirectProbePayload {
    fn from(res: &DirectProbeResult) -> Self {
        Self {
            samples_ms: res.samples_ms.clone(),
            median_ms: res.median_ms,
            jitter_ms: res.jitter_ms,
            error: res.error.clone(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NodeGameProbePayload {
    pub server: ServerNode,
    pub handshake_ms: Option<f64>,
    pub samples_ms: Vec<f64>,
    pub median_ms: Option<f64>,
    pub jitter_ms: Option<f64>,
    pub error: Option<String>,
    pub attempts: u8,
}

impl From<&freeton_core::game_mode::NodeGameProbeResult> for NodeGameProbePayload {
    fn from(res: &freeton_core::game_mode::NodeGameProbeResult) -> Self {
        Self {
            server: res.server.clone(),
            handshake_ms: res.handshake_ms,
            samples_ms: res.samples_ms.clone(),
            median_ms: res.median_ms,
            jitter_ms: res.jitter_ms,
            error: res.error.clone(),
            attempts: res.attempts,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum GameRecommendationPayload {
    UseVpn {
        node_index: usize,
        ping_ms: f64,
        delta_ms: f64,
    },
    KeepDirect {
        direct_ms: f64,
        best_vpn_ms: Option<f64>,
        delta_ms: Option<f64>,
    },
    NoReachablePath,
}

impl From<&GameRecommendation> for GameRecommendationPayload {
    fn from(rec: &GameRecommendation) -> Self {
        match *rec {
            GameRecommendation::UseVpn {
                node_index,
                ping_ms,
                delta_ms,
            } => Self::UseVpn {
                node_index,
                ping_ms,
                delta_ms,
            },
            GameRecommendation::KeepDirect {
                direct_ms,
                best_vpn_ms,
                delta_ms,
            } => Self::KeepDirect {
                direct_ms,
                best_vpn_ms,
                delta_ms,
            },
            GameRecommendation::NoReachablePath => Self::NoReachablePath,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum BridgeEvent {
    InitState {
        platform: String,
        capabilities: PlatformCapabilities,
        game_catalog_meta: GameCatalogMetaPayload,
        is_logged_in: bool,
        account: Option<String>,
        app_version: String,
        ui_theme: UiThemeMode,
        animations_enabled: bool,
        windows_accent_rgb: Option<[u8; 3]>,
        user_location: UserLocationPayload,
        servers: Vec<ServerNode>,
        warp: Option<WarpSummary>,
        service_health: ServiceHealthPayload,
        tunnel_state: TunnelStatePayload,
        client_config: ClientConfigPayload,
        startup_enabled: bool,
        game_catalog: Vec<GameProfilePayload>,
    },
    GameCatalogUpdated {
        game_catalog: Vec<GameProfilePayload>,
        meta: GameCatalogMetaPayload,
        #[serde(skip_serializing_if = "Option::is_none")]
        notice: Option<String>,
    },
    ServiceHealth {
        healthy: bool,
        error: Option<String>,
    },
    TunnelState(TunnelStatePayload),
    LoginStatus {
        text: String,
        level: NoticeLevelPayload,
    },
    LoginNeedsTwoFactor {
        account: String,
        pending_session_id: String,
    },
    LoginSuccess {
        account: String,
    },
    LoginCaptchaRequired {
        message: String,
    },
    LoginError {
        title: String,
        message: String,
        detail: String,
    },
    LoggedOut {
        servers: Vec<ServerNode>,
    },
    ScanProgress {
        text: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        progress: Option<f32>,
    },
    ScanComplete {
        servers: Vec<ServerNode>,
        user_location: Option<UserLocationPayload>,
        from_cache: bool,
        warning: Option<String>,
    },
    ScanNeedsLogin {
        message: String,
    },
    ScanError {
        message: String,
        detail: String,
    },
    PrefsUpdated {
        ui_theme: UiThemeMode,
        animations_enabled: bool,
    },
    WarpUpdated {
        warp: Option<WarpSummary>,
        server_node: Option<ServerNode>,
        error: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        notice: Option<String>,
    },
    SettingsSaved {
        client_config: ClientConfigPayload,
        startup_enabled: bool,
        warning: Option<String>,
    },
    WgKeyFetched {
        private_key: String,
        public_key: String,
        expiration: i64,
        address: String,
        error: Option<String>,
    },
    WgConfImported {
        private_key: String,
        address: Option<String>,
        dns: Option<String>,
        cancelled: bool,
        error: Option<String>,
    },
    ConfExported {
        path: Option<String>,
        cancelled: bool,
        error: Option<String>,
    },
    ServiceRepairStatus {
        phase: String,
        error: Option<String>,
        detail: Option<String>,
    },
    UpdateCheckResult {
        manual: bool,
        available: bool,
        info: Option<UpdateInfo>,
        message: String,
        error: Option<String>,
    },
    UpdateDownloadProgress {
        downloaded_bytes: u64,
        total_bytes: u64,
        progress: f32,
    },
    UpdateDownloadFinished {
        launched_installer: bool,
        opened_browser_url: Option<String>,
        cancelled: bool,
        error: Option<String>,
    },
    GameBenchmarkUpdate {
        generation: u64,
        stage: String,
        status_text: Option<String>,
        index: Option<usize>,
        total: Option<usize>,
        direct: Option<DirectProbePayload>,
        node_result: Option<NodeGameProbePayload>,
        recommendation: Option<GameRecommendationPayload>,
        error: Option<String>,
    },
    TrayAction {
        action: TrayActionKind,
    },
    ExitReady {
        error: Option<String>,
    },
    Error {
        command: Option<String>,
        message: String,
    },
}

#[cfg(test)]
mod tests {
    use super::*;
    use freeton_core::storage::UiThemeMode;
    use freeton_core::warp::WarpProfile;

    #[test]
    fn bridge_command_and_event_serde_roundtrip() {
        let cmd: BridgeCommand = serde_json::from_str(
            r#"{"type":"update_ui_prefs","ui_theme":"oled","animations_enabled":false}"#,
        )
        .unwrap();
        assert!(matches!(
            cmd,
            BridgeCommand::UpdateUiPrefs {
                ui_theme: Some(UiThemeMode::Oled),
                animations_enabled: Some(false),
            }
        ));

        let refresh_cmd: BridgeCommand =
            serde_json::from_str(r#"{"type":"refresh_game_catalog","force":true}"#).unwrap();
        assert!(matches!(
            refresh_cmd,
            BridgeCommand::RefreshGameCatalog { force: true }
        ));

        let import_cmd: BridgeCommand = serde_json::from_str(
            r#"{"type":"import_conf_content","kind":"warp","content":"[Interface]\nPrivateKey=x"}"#,
        )
        .unwrap();
        assert!(matches!(import_cmd, BridgeCommand::ImportConfContent { .. }));

        let ev = BridgeEvent::ServiceHealth {
            healthy: false,
            error: Some("stopped".into()),
        };
        let json = serde_json::to_string(&ev).unwrap();
        assert!(json.contains(r#""type":"service_health""#) && json.contains(r#""healthy":false"#));

        let tunnel = BridgeEvent::TunnelState(TunnelStatePayload::from_health_state(
            &TunnelHealthState::Disconnected,
            None,
        ));
        let tunnel_json = serde_json::to_string(&tunnel).unwrap();
        assert!(
            tunnel_json.contains(r#""type":"tunnel_state""#)
                && tunnel_json.contains(r#""status":"disconnected""#)
        );
    }

    #[test]
    fn warp_summary_never_serializes_private_key() {
        let profile = WarpProfile {
            private_key: "SECRET_WARP_PRIVKEY".into(),
            peer_public_key: "pub".into(),
            address: "172.16.0.2/32".into(),
            dns: "1.1.1.1".into(),
            endpoint_ip: "162.159.192.1".into(),
            endpoint_port: 2408,
            mtu: 1280,
            account_id: "acc-1".into(),
            account_type: "free".into(),
            colo: Some("SIN".into()),
            country: Some("SG".into()),
            city: Some("Singapore".into()),
            latitude: Some(1.35),
            longitude: Some(103.82),
            ping_ms: Some(12.5),
        };
        let summary = WarpSummary::from(&profile);
        let json = serde_json::to_string(&summary).unwrap();
        assert!(!json.contains("SECRET_WARP_PRIVKEY"));
        assert_eq!(summary.display_brand, "Cloudflare WARP");
        assert!(!summary.is_warp_plus);
    }
}
