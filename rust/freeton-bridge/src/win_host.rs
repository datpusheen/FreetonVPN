use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use freeton_core::api::HumanVerificationChallenge;
use freeton_core::game_catalog::GamePlatformTag;
use freeton_core::storage::{read_windows_accent_color, read_windows_geo_country_code, StartupManager};
use freeton_engine::host::{
    PlatformCapabilities, PlatformHost, TrayActionKind as EngineTrayActionKind,
    TrayVisualState as EngineTrayVisualState,
};

use crate::captcha::solve_challenge_blocking;
use crate::shell::{
    launch_elevated, open_https_url, open_log_folder, open_realtime_log_cli,
    pick_open_conf_file, pick_save_conf_file, resolve_flutter_exe_path, resolve_service_exe_path,
};
use crate::tray::{TrayActionKind as WinTrayActionKind, TrayRuntime, TrayVisualState as WinTrayVisualState};

fn map_tray_state(state: EngineTrayVisualState) -> WinTrayVisualState {
    match state {
        EngineTrayVisualState::Idle => WinTrayVisualState::Idle,
        EngineTrayVisualState::Connecting => WinTrayVisualState::Connecting,
        EngineTrayVisualState::Connected => WinTrayVisualState::Connected,
    }
}

fn map_tray_action(action: WinTrayActionKind) -> EngineTrayActionKind {
    match action {
        WinTrayActionKind::OpenWindow => EngineTrayActionKind::OpenWindow,
        WinTrayActionKind::ToggleVpn => EngineTrayActionKind::ToggleVpn,
        WinTrayActionKind::OpenSettings => EngineTrayActionKind::OpenSettings,
        WinTrayActionKind::OpenAbout => EngineTrayActionKind::OpenAbout,
        WinTrayActionKind::Exit => EngineTrayActionKind::Exit,
    }
}

#[derive(Default)]
pub struct WinPlatformHost {
    tray: Mutex<Option<TrayRuntime>>,
}

impl PlatformHost for WinPlatformHost {
    fn platform_id(&self) -> &'static str {
        "windows"
    }

    fn game_platform_tag(&self) -> GamePlatformTag {
        GamePlatformTag::Pc
    }

    fn capabilities(&self) -> PlatformCapabilities {
        PlatformCapabilities::windows()
    }

    fn accent_color(&self) -> Option<[u8; 3]> {
        read_windows_accent_color().map(|(r, g, b)| [r, g, b])
    }

    fn geo_country_code(&self) -> Option<String> {
        read_windows_geo_country_code()
    }

    fn startup_enabled(&self) -> bool {
        StartupManager::is_enabled()
    }

    fn set_startup_enabled(&self, enable: bool, start_minimized: bool) -> Result<(), String> {
        let exe_path = resolve_flutter_exe_path();
        StartupManager::set_enabled_with_options(&exe_path, enable, start_minimized)
            .map_err(|e| e.to_string())
    }

    fn solve_captcha(
        &self,
        challenge: HumanVerificationChallenge,
        timeout: Duration,
    ) -> Result<String, String> {
        solve_challenge_blocking(&challenge, timeout).map_err(|e| e.to_string())
    }

    fn open_https_url(&self, url: &str) -> Result<(), String> {
        open_https_url(url)
    }

    fn pick_conf_content(&self, title: &str, _kind: &str) -> Result<Option<(String, String)>, String> {
        let Some(path) = pick_open_conf_file(title) else {
            return Ok(None);
        };
        let filename = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("profile.conf")
            .to_owned();
        let content = std::fs::read_to_string(&path)
            .map_err(|err| format!("Không đọc được file {filename}: {err}"))?;
        Ok(Some((filename, content)))
    }

    fn save_conf_content(&self, default_filename: &str, content: &str) -> Result<Option<String>, String> {
        let Some(path) = pick_save_conf_file(default_filename) else {
            return Ok(None);
        };
        std::fs::write(&path, content).map_err(|err| format!("Không thể ghi file .conf: {err}"))?;
        Ok(Some(path.to_string_lossy().into_owned()))
    }

    fn open_log_folder(&self) -> Result<(), String> {
        open_log_folder()
    }

    fn open_realtime_log_cli(&self) -> Result<(), String> {
        open_realtime_log_cli()
    }

    fn repair_service(&self) -> Result<(), String> {
        let Some(service_exe) = resolve_service_exe_path() else {
            return Err("Không tìm thấy FreetonVPNService.exe cạnh ứng dụng.".to_owned());
        };
        launch_elevated(&service_exe, "--install")
    }

    fn launch_verified_installer(&self, installer_path: &Path, args: &str) -> Result<(), String> {
        launch_elevated(installer_path, args)
    }

    fn start_tray(
        &self,
        initial: EngineTrayVisualState,
        on_action: Arc<dyn Fn(EngineTrayActionKind) + Send + Sync>,
    ) -> Result<(), String> {
        let mut slot = self.tray.lock().expect("tray mutex");
        if slot.is_some() {
            return Ok(());
        }
        let runtime = TrayRuntime::start(
            map_tray_state(initial),
            Arc::new(move |action| on_action(map_tray_action(action))),
        )?;
        *slot = Some(runtime);
        Ok(())
    }

    fn update_tray_state(&self, state: EngineTrayVisualState) {
        if let Some(ref runtime) = *self.tray.lock().expect("tray mutex") {
            runtime.set_status(map_tray_state(state));
        }
    }

    fn shutdown_tray(&self) {
        if let Some(mut runtime) = self.tray.lock().expect("tray mutex").take() {
            runtime.shutdown();
        }
    }
}
