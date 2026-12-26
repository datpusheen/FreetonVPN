use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;

use freeton_core::api::HumanVerificationChallenge;
use freeton_core::game_catalog::GamePlatformTag;
use freeton_core::updater::{DEFAULT_ANDROID_VERSION_JSON_URL, DEFAULT_RUST_VERSION_JSON_URL};
use freeton_core::wg::{ServiceRequest, ServiceResponse, TunnelHealthState};
use serde::{Deserialize, Serialize};

pub const PIPE_STATUS_TIMEOUT: Duration = Duration::from_secs(5);
pub const PIPE_CONTROL_TIMEOUT: Duration = Duration::from_secs(20);
pub const PIPE_CONNECT_TIMEOUT: Duration = Duration::from_secs(45);

pub type PipeFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PipeError {
    Unavailable(String),
    Io(String),
    Protocol(String),
}

impl std::fmt::Display for PipeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unavailable(msg) | Self::Io(msg) | Self::Protocol(msg) => f.write_str(msg),
        }
    }
}

/// Platform-neutral tunnel IPC/control driver (Windows Named Pipe or Android VpnService via JNI).
pub trait PipeTransport: Send + Sync {
    fn send_request<'a>(
        &'a self,
        req: &'a ServiceRequest,
        timeout: Duration,
    ) -> PipeFuture<'a, Result<ServiceResponse, PipeError>>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum TrayVisualState {
    Idle = 0,
    Connecting = 1,
    Connected = 2,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TrayActionKind {
    OpenWindow,
    ToggleVpn,
    OpenSettings,
    OpenAbout,
    Exit,
}

/// Feature capability flags declared by the host platform to drive clean cross-platform UI.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlatformCapabilities {
    pub tray: bool,
    pub window_controls: bool,
    pub windows_startup: bool,
    pub service_repair: bool,
    pub auto_install_update: bool,
    pub dynamic_system_accent: bool,
}

impl Default for PlatformCapabilities {
    fn default() -> Self {
        Self::windows()
    }
}

impl PlatformCapabilities {
    pub const fn windows() -> Self {
        Self {
            tray: true,
            window_controls: true,
            windows_startup: true,
            service_repair: true,
            auto_install_update: true,
            dynamic_system_accent: true,
        }
    }

    pub const fn android() -> Self {
        Self {
            tray: false,
            window_controls: false,
            windows_startup: false,
            service_repair: false,
            auto_install_update: true,
            dynamic_system_accent: true,
        }
    }
}

/// Abstraction over OS-specific integrations used by `freeton-engine`.
pub trait PlatformHost: Send + Sync {
    fn platform_id(&self) -> &'static str;
    fn game_platform_tag(&self) -> GamePlatformTag;
    fn capabilities(&self) -> PlatformCapabilities;

    /// Returns `true` when the engine must execute `dns_responds_through_tunnel` after the
    /// platform tunnel reports `Verifying` (handshake OK) before promoting to `Connected`.
    fn needs_engine_dns_verification(&self) -> bool {
        false
    }

    /// Synchronizes the engine-verified tunnel health state (`Connected`/`Unverified`/`Disconnected`)
    /// back to the platform host (e.g. Android foreground notification and cached service state).
    fn sync_verified_tunnel_state(&self, _state: &TunnelHealthState) {}

    fn update_manifest_url(&self) -> &'static str {
        match self.game_platform_tag() {
            GamePlatformTag::Pc => DEFAULT_RUST_VERSION_JSON_URL,
            GamePlatformTag::Mobile => DEFAULT_ANDROID_VERSION_JSON_URL,
        }
    }

    fn accent_color(&self) -> Option<[u8; 3]> {
        None
    }

    fn geo_country_code(&self) -> Option<String> {
        None
    }

    fn startup_enabled(&self) -> bool {
        false
    }

    fn set_startup_enabled(&self, _enable: bool, _start_minimized: bool) -> Result<(), String> {
        Err("Nền tảng này không hỗ trợ tự khởi động cùng hệ thống.".to_owned())
    }

    fn solve_captcha(
        &self,
        _challenge: HumanVerificationChallenge,
        _timeout: Duration,
    ) -> Result<String, String> {
        Err("Xác minh CAPTCHA chưa được hỗ trợ trên nền tảng này.".to_owned())
    }

    fn open_https_url(&self, _url: &str) -> Result<(), String> {
        Err("Không thể mở liên kết trình duyệt trên nền tảng này.".to_owned())
    }

    /// Reads the contents and display filename of a user-selected `.conf` file.
    /// Returns `Ok(None)` when the user cancels the picker or when handled asynchronously via SAF.
    fn pick_conf_content(&self, _title: &str, _kind: &str) -> Result<Option<(String, String)>, String> {
        Ok(None)
    }

    /// Saves/shares a generated `.conf` file. Returns `Ok(Some(location))` on success, `Ok(None)` if cancelled.
    fn save_conf_content(&self, _default_filename: &str, _content: &str) -> Result<Option<String>, String> {
        Ok(None)
    }

    fn open_log_folder(&self) -> Result<(), String> {
        Err("Nền tảng này không hỗ trợ mở thư mục log trực tiếp.".to_owned())
    }

    fn open_realtime_log_cli(&self) -> Result<(), String> {
        Err("Nền tảng này không hỗ trợ cửa sổ log thời gian thực.".to_owned())
    }

    fn repair_service(&self) -> Result<(), String> {
        Err("Nền tảng này không dùng dịch vụ nền Windows.".to_owned())
    }

    fn update_download_dir(&self) -> PathBuf {
        std::env::temp_dir().join("FreetonVPN-Updates")
    }

    fn launch_verified_installer(&self, _installer_path: &Path, _args: &str) -> Result<(), String> {
        Err("Tự động chạy bộ cài không khả dụng trên nền tảng này.".to_owned())
    }

    fn start_tray(
        &self,
        _initial: TrayVisualState,
        _on_action: Arc<dyn Fn(TrayActionKind) + Send + Sync>,
    ) -> Result<(), String> {
        Ok(())
    }

    fn update_tray_state(&self, _state: TrayVisualState) {}

    fn shutdown_tray(&self) {}
}

/// Default no-op host used by unit tests.
#[derive(Debug, Default)]
pub struct NoopPlatformHost;

impl PlatformHost for NoopPlatformHost {
    fn platform_id(&self) -> &'static str {
        "windows"
    }

    fn game_platform_tag(&self) -> GamePlatformTag {
        GamePlatformTag::Pc
    }

    fn capabilities(&self) -> PlatformCapabilities {
        PlatformCapabilities::windows()
    }
}
