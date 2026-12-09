use freeton_core::api::{ServerNode, UserLocation};
use freeton_core::storage::UiThemeMode;
use freeton_core::warp::WarpProfile;
use freeton_core::wg::{ActiveTunnelInfo, TunnelHealthState};
use serde::{Deserialize, Serialize};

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

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum BridgeEvent {
    InitState {
        is_logged_in: bool,
        account: Option<String>,
        ui_theme: UiThemeMode,
        animations_enabled: bool,
        windows_accent_rgb: Option<[u8; 3]>,
        user_location: UserLocationPayload,
        servers: Vec<ServerNode>,
        warp: Option<WarpSummary>,
        service_health: ServiceHealthPayload,
        tunnel_state: TunnelStatePayload,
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
