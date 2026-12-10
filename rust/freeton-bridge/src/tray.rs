use std::path::Path;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{mpsc as std_mpsc, Arc};
use std::thread::JoinHandle;

use serde::{Deserialize, Serialize};
use tray_icon::menu::{Menu, MenuEvent, MenuId, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, GetMessageW, PeekMessageW, PostThreadMessageW, TranslateMessage, MSG,
    PM_NOREMOVE, WM_APP, WM_QUIT,
};

const WM_APP_TRAY_STATUS: u32 = WM_APP + 77;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum TrayVisualState {
    Idle = 0,
    Connecting = 1,
    Connected = 2,
}

impl TrayVisualState {
    fn from_u8(v: u8) -> Self {
        match v {
            1 => Self::Connecting,
            2 => Self::Connected,
            _ => Self::Idle,
        }
    }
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

const MENU_ID_OPEN: &str = "open";
const MENU_ID_TOGGLE: &str = "toggle";
const MENU_ID_SETTINGS: &str = "settings";
const MENU_ID_ABOUT: &str = "about";
const MENU_ID_EXIT: &str = "exit";

pub fn tray_guid_for_exe_path(path: &Path) -> u128 {
    const FNV_OFFSET_BASIS_128: u128 = 0x6c62_272e_07bb_0142_62b8_2175_6295_c58d;
    const FNV_PRIME_128: u128 = 0x0000_0000_0100_0000_0000_0000_0000_013b;

    let raw = path.to_string_lossy();
    let stripped = raw.strip_prefix(r"\\?\").unwrap_or(&raw);
    let normalized = stripped.replace('/', "\\").to_ascii_lowercase();

    let mut hash = FNV_OFFSET_BASIS_128;
    for &b in b"FreetonVPN-Flutter-Tray:"
        .iter()
        .chain(normalized.as_bytes().iter())
    {
        hash ^= u128::from(b);
        hash = hash.wrapping_mul(FNV_PRIME_128);
    }
    (hash & 0xffff_ffff_ffff_0fff_3fff_ffff_ffff_ffff) | 0x0000_0000_0000_4000_8000_0000_0000_0000
}

pub fn build_tray_icon(state: TrayVisualState) -> Result<Icon, String> {
    let rgba = render_tray_rgba(state);
    Icon::from_rgba(rgba, 64, 64).map_err(|e| format!("Icon::from_rgba failed: {e}"))
}

pub fn render_tray_rgba(state: TrayVisualState) -> Vec<u8> {
    const SIZE: usize = 64;
    let (fill, inner) = match state {
        TrayVisualState::Connected => ([74u8, 222, 128, 255], [20u8, 60, 35, 255]),
        TrayVisualState::Connecting => ([251u8, 191, 36, 255], [70u8, 50, 15, 255]),
        TrayVisualState::Idle => ([192u8, 132, 252, 255], [48u8, 24, 78, 255]),
    };

    let mut rgba = vec![0u8; SIZE * SIZE * 4];
    let center = 32.0_f32;
    let half_outer = 28.0_f32;
    let corner_r = 18.0_f32;
    let border_w = 4.0_f32;
    let inner_dot_r = 10.0_f32;

    for y in 0..SIZE {
        for x in 0..SIZE {
            let px = x as f32 + 0.5;
            let py = y as f32 + 0.5;

            let dx = (px - center).abs() - (half_outer - corner_r);
            let dy = (py - center).abs() - (half_outer - corner_r);
            let sd_outer = (dx.max(0.0).hypot(dy.max(0.0))) + dx.max(dy).min(0.0) - corner_r;

            let outer_cov = (0.5 - sd_outer).clamp(0.0, 1.0);
            if outer_cov <= 0.0 {
                continue;
            }

            let sd_inner = sd_outer + border_w;
            let inner_cov = (0.5 - sd_inner).clamp(0.0, 1.0);

            let dist_dot = (px - center).hypot(py - center);
            let dot_cov = (inner_dot_r + 0.5 - dist_dot).clamp(0.0, 1.0);

            let mut r = fill[0] as f32 * (1.0 - inner_cov) + inner[0] as f32 * inner_cov;
            let mut g = fill[1] as f32 * (1.0 - inner_cov) + inner[1] as f32 * inner_cov;
            let mut b = fill[2] as f32 * (1.0 - inner_cov) + inner[2] as f32 * inner_cov;

            r = r * (1.0 - dot_cov) + fill[0] as f32 * dot_cov;
            g = g * (1.0 - dot_cov) + fill[1] as f32 * dot_cov;
            b = b * (1.0 - dot_cov) + fill[2] as f32 * dot_cov;

            let idx = (y * SIZE + x) * 4;
            rgba[idx] = r.round() as u8;
            rgba[idx + 1] = g.round() as u8;
            rgba[idx + 2] = b.round() as u8;
            rgba[idx + 3] = (outer_cov * 255.0).round() as u8;
        }
    }

    rgba
}

pub struct TrayRuntime {
    thread_id: u32,
    desired_state: Arc<AtomicU8>,
    join_handle: Option<JoinHandle<()>>,
}

impl TrayRuntime {
    pub fn start(
        initial_state: TrayVisualState,
        on_action: Arc<dyn Fn(TrayActionKind) + Send + Sync>,
    ) -> Result<Self, String> {
        let desired_state = Arc::new(AtomicU8::new(initial_state as u8));
        let desired_clone = Arc::clone(&desired_state);
        let (ready_tx, ready_rx) = std_mpsc::sync_channel::<Result<u32, String>>(1);

        let join_handle = std::thread::Builder::new()
            .name("freeton-bridge-tray".to_owned())
            .spawn(move || {
                // Ensure the thread message queue exists before posting thread messages.
                let mut msg = MSG::default();
                unsafe {
                    let _ = PeekMessageW(&mut msg, None, 0, 0, PM_NOREMOVE);
                }

                let open_item =
                    MenuItem::with_id(MenuId::new(MENU_ID_OPEN), "Mở Freeton VPN", true, None);
                let toggle_item = MenuItem::with_id(
                    MenuId::new(MENU_ID_TOGGLE),
                    "⚡ Bật/Tắt VPN",
                    true,
                    None,
                );
                let settings_item = MenuItem::with_id(
                    MenuId::new(MENU_ID_SETTINGS),
                    "⚙️ Cài đặt",
                    true,
                    None,
                );
                let about_item =
                    MenuItem::with_id(MenuId::new(MENU_ID_ABOUT), "ℹ️ Giới thiệu", true, None);
                let separator = PredefinedMenuItem::separator();
                let exit_item =
                    MenuItem::with_id(MenuId::new(MENU_ID_EXIT), "❌ Thoát", true, None);

                let menu = match Menu::with_items(&[
                    &open_item,
                    &toggle_item,
                    &settings_item,
                    &about_item,
                    &separator,
                    &exit_item,
                ]) {
                    Ok(m) => m,
                    Err(e) => {
                        let _ = ready_tx.send(Err(format!("Menu build failed: {e}")));
                        return;
                    }
                };

                let cb_menu = Arc::clone(&on_action);
                MenuEvent::set_event_handler(Some(Arc::new(move |event: MenuEvent| {
                    let action = match event.id().as_ref() {
                        MENU_ID_OPEN => Some(TrayActionKind::OpenWindow),
                        MENU_ID_TOGGLE => Some(TrayActionKind::ToggleVpn),
                        MENU_ID_SETTINGS => Some(TrayActionKind::OpenSettings),
                        MENU_ID_ABOUT => Some(TrayActionKind::OpenAbout),
                        MENU_ID_EXIT => Some(TrayActionKind::Exit),
                        _ => None,
                    };
                    if let Some(act) = action {
                        cb_menu(act);
                    }
                })));

                let cb_tray = Arc::clone(&on_action);
                TrayIconEvent::set_event_handler(Some(move |event: TrayIconEvent| {
                    let should_open = matches!(
                        event,
                        TrayIconEvent::Click {
                            button: MouseButton::Left,
                            button_state: MouseButtonState::Up,
                            ..
                        } | TrayIconEvent::DoubleClick {
                            button: MouseButton::Left,
                            ..
                        }
                    );
                    if should_open {
                        cb_tray(TrayActionKind::OpenWindow);
                    }
                }));

                let tray_guid = std::env::current_exe()
                    .map(|p| tray_guid_for_exe_path(&p))
                    .unwrap_or_else(|_| tray_guid_for_exe_path(Path::new("freeton_flutter.exe")));
                let icon = match build_tray_icon(TrayVisualState::from_u8(
                    desired_clone.load(Ordering::Acquire),
                )) {
                    Ok(ic) => ic,
                    Err(e) => {
                        let _ = ready_tx.send(Err(e));
                        return;
                    }
                };

                let tray_icon = match TrayIconBuilder::new()
                    .with_id("FreetonVPN-Flutter")
                    .with_guid(tray_guid)
                    .with_menu(Box::new(menu))
                    .with_menu_on_left_click(false)
                    .with_tooltip("Freeton VPN - by pishun")
                    .with_icon(icon)
                    .build()
                {
                    Ok(t) => t,
                    Err(e) => {
                        let _ = ready_tx.send(Err(format!("TrayIcon build failed: {e}")));
                        return;
                    }
                };

                let tid = unsafe { GetCurrentThreadId() };
                let _ = ready_tx.send(Ok(tid));

                let mut current_visual =
                    TrayVisualState::from_u8(desired_clone.load(Ordering::Acquire));

                loop {
                    let ret = unsafe { GetMessageW(&mut msg, None, 0, 0) };
                    if ret.0 <= 0 {
                        break;
                    }
                    if msg.message == WM_APP_TRAY_STATUS {
                        let next_visual =
                            TrayVisualState::from_u8(desired_clone.load(Ordering::Acquire));
                        if next_visual != current_visual {
                            if let Ok(next_icon) = build_tray_icon(next_visual) {
                                if tray_icon.set_icon(Some(next_icon)).is_ok() {
                                    current_visual = next_visual;
                                }
                            }
                        }
                        continue;
                    }
                    unsafe {
                        let _ = TranslateMessage(&msg);
                        DispatchMessageW(&msg);
                    }
                }

                MenuEvent::set_event_handler(None);
                TrayIconEvent::set_event_handler::<fn(TrayIconEvent)>(None);
                drop(tray_icon);
            })
            .map_err(|e| format!("Không thể khởi tạo luồng khay hệ thống: {e}"))?;

        let thread_id = ready_rx
            .recv()
            .map_err(|_| "Luồng khay hệ thống kết thúc trước khi sẵn sàng.".to_owned())??;

        Ok(Self {
            thread_id,
            desired_state,
            join_handle: Some(join_handle),
        })
    }

    pub fn set_status(&self, state: TrayVisualState) {
        let prev = self.desired_state.swap(state as u8, Ordering::AcqRel);
        if prev != state as u8 {
            unsafe {
                let _ = PostThreadMessageW(
                    self.thread_id,
                    WM_APP_TRAY_STATUS,
                    WPARAM(0),
                    LPARAM(0),
                );
            }
        }
    }

    pub fn shutdown(&mut self) {
        if self.thread_id != 0 {
            unsafe {
                let _ = PostThreadMessageW(self.thread_id, WM_QUIT, WPARAM(0), LPARAM(0));
            }
        }
        if let Some(handle) = self.join_handle.take() {
            let _ = handle.join();
        }
    }
}

impl Drop for TrayRuntime {
    fn drop(&mut self) {
        self.shutdown();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tray_rgba_matches_expected_palette() {
        let idle = render_tray_rgba(TrayVisualState::Idle);
        let conn = render_tray_rgba(TrayVisualState::Connected);
        assert_eq!(idle.len(), 64 * 64 * 4);
        let center_idx = (32 * 64 + 32) * 4;
        assert_eq!(&idle[center_idx..center_idx + 4], &[192, 132, 252, 255]);
        assert_eq!(&conn[center_idx..center_idx + 4], &[74, 222, 128, 255]);
    }
}
