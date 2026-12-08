use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use egui::{
    Align, Color32, CornerRadius, CursorIcon, Key, Layout, Margin, Pos2, Rect, RichText,
    ScrollArea, Sense, Stroke, StrokeKind, TextEdit, TextStyle, Ui, Vec2,
};
use freeton_core::storage::{ClientConfig, CredentialStore, UiThemeMode, DEFAULT_WG_ADDRESS};
use freeton_core::wg::{validate_address_list, validate_dns_list, validate_wg_key};
use freeton_core::{APP_NAME, APP_VERSION};
use windows::Win32::Foundation::{FILETIME, SYSTEMTIME};
use windows::Win32::System::Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTime};

use crate::state::{
    ActiveDialog, AppState, NoticeLevel, ServiceHealthStatus, ServiceRepairPhase, SettingsDraft,
    StatusNotice, UpdateDialogPhase,
};
use crate::ui::m3::{
    m3_disabled_button, m3_surface_card, m3_toggle_list_row, m3_tonal_button, paint_m3_icon,
    paint_m3_ripple, M3Icon,
};
use crate::ui::theme::{palette, state_layer, M3Palette};

pub const DEV_MODE_TAP_COUNT: u8 = 10;
pub const DEV_MODE_TAP_WINDOW: Duration = Duration::from_secs(3);

const UNIX_EPOCH_IN_WINDOWS_TICKS: u64 = 116_444_736_000_000_000;
const WINDOWS_TICKS_PER_SECOND: u64 = 10_000_000;

#[derive(Debug, Clone, Default)]
pub struct DevModeTapTracker {
    count: u8,
    last_tap_at: Option<Instant>,
}

impl DevModeTapTracker {
    pub fn reset(&mut self) {
        self.count = 0;
        self.last_tap_at = None;
    }

    pub fn register_tap(&mut self, now: Instant) -> bool {
        let within_window = self
            .last_tap_at
            .is_some_and(|prev| now.saturating_duration_since(prev) <= DEV_MODE_TAP_WINDOW);
        if within_window {
            self.count = self.count.saturating_add(1);
        } else {
            self.count = 1;
        }
        self.last_tap_at = Some(now);
        if self.count >= DEV_MODE_TAP_COUNT {
            self.reset();
            return true;
        }
        false
    }

    pub fn tap_count(&self) -> u8 {
        self.count
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedWireGuardConf {
    pub private_key: String,
    pub address: Option<String>,
    pub dns: Option<String>,
}

/// Parses `[Interface]` `PrivateKey`, `Address`, and `DNS` fields from a WireGuard `.conf` file.
pub fn parse_wireguard_conf(content: &str) -> Result<ParsedWireGuardConf, String> {
    if content.contains('\0') {
        return Err("File cấu hình chứa ký tự null không hợp lệ.".to_owned());
    }

    let stripped = content.strip_prefix('\u{FEFF}').unwrap_or(content);
    let mut seen_interface = false;
    let mut in_interface = false;
    let mut private_key: Option<String> = None;
    let mut address: Option<String> = None;
    let mut dns: Option<String> = None;

    for raw_line in stripped.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            let section = line[1..line.len() - 1].trim();
            in_interface = section.eq_ignore_ascii_case("Interface");
            if in_interface {
                seen_interface = true;
            }
            continue;
        }
        if !in_interface {
            continue;
        }
        let Some((key_raw, val_raw)) = line.split_once('=') else {
            continue;
        };
        let key = key_raw.trim();
        let val = val_raw.trim();
        if val.chars().any(char::is_control) {
            return Err(format!(
                "Trường '{key}' trong file .conf chứa ký tự điều khiển không hợp lệ."
            ));
        }

        if key.eq_ignore_ascii_case("PrivateKey") {
            let validated = validate_wg_key("PrivateKey", val).map_err(|e| e.to_string())?;
            private_key = Some(validated);
        } else if key.eq_ignore_ascii_case("Address") {
            let validated = validate_address_list(val).map_err(|e| e.to_string())?;
            address = Some(validated);
        } else if key.eq_ignore_ascii_case("DNS") {
            let validated = validate_dns_list(val).map_err(|e| e.to_string())?;
            dns = Some(validated);
        }
    }

    if !seen_interface {
        return Err("File .conf thiếu mục [Interface] hợp lệ.".to_owned());
    }

    let Some(private_key) = private_key else {
        return Err("Không tìm thấy trường PrivateKey hợp lệ trong mục [Interface].".to_owned());
    };

    Ok(ParsedWireGuardConf {
        private_key,
        address,
        dns,
    })
}

/// Applies imported `.conf` parameters onto `ClientConfig` and marks the key as static (`expiration = 0`).
pub fn apply_imported_conf(config: &mut ClientConfig, parsed: &ParsedWireGuardConf) {
    config.private_key = parsed.private_key.clone();
    config.public_key.clear();
    if let Some(addr) = &parsed.address {
        config.address = addr.clone();
    }
    if let Some(dns) = &parsed.dns {
        config.dns = dns.clone();
    }
    config.expiration = 0;
}

/// Validates that an external browser URL uses strict `https://` with a non-empty host.
pub fn validate_https_browser_url(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.chars().any(char::is_control) {
        return Err("URL trình duyệt không hợp lệ.".to_owned());
    }
    let parsed = url::Url::parse(trimmed).map_err(|err| format!("URL không hợp lệ: {err}"))?;
    if !parsed.scheme().eq_ignore_ascii_case("https") {
        return Err(format!(
            "Chỉ cho phép mở URL HTTPS an toàn trong trình duyệt (từ chối giao thức '{}').",
            parsed.scheme()
        ));
    }
    if parsed.host_str().is_none_or(|h| h.trim().is_empty()) {
        return Err("URL HTTPS thiếu tên miền hợp lệ.".to_owned());
    }
    Ok(parsed.to_string())
}

/// Resolves `FreetonVPNService.exe` in the same directory as `FreetonVPN.exe`.
pub fn sibling_service_exe_path(app_exe: &Path) -> Option<PathBuf> {
    let parent = app_exe.parent()?;
    if parent.as_os_str().is_empty() {
        return None;
    }
    Some(parent.join("FreetonVPNService.exe"))
}

pub fn format_unix_timestamp_local(unix_secs: i64) -> String {
    if unix_secs <= 0 {
        return "Vĩnh viễn / Tĩnh".to_owned();
    }
    let Some(ticks) = u64::try_from(unix_secs)
        .ok()
        .and_then(|s| s.checked_mul(WINDOWS_TICKS_PER_SECOND))
        .and_then(|t| t.checked_add(UNIX_EPOCH_IN_WINDOWS_TICKS))
    else {
        return "Không xác định".to_owned();
    };
    let ft = FILETIME {
        dwLowDateTime: (ticks & 0xFFFF_FFFF) as u32,
        dwHighDateTime: (ticks >> 32) as u32,
    };
    let mut utc_st = SYSTEMTIME::default();
    let mut local_st = SYSTEMTIME::default();
    unsafe {
        if FileTimeToSystemTime(&ft, &mut utc_st).is_err() {
            return format!("{unix_secs}");
        }
        if SystemTimeToTzSpecificLocalTime(None, &utc_st, &mut local_st).is_err() {
            local_st = utc_st;
        }
    }
    format!(
        "{:02}/{:02}/{:04} {:02}:{:02}",
        local_st.wDay, local_st.wMonth, local_st.wYear, local_st.wHour, local_st.wMinute
    )
}

pub fn format_byte_size(bytes: u64) -> String {
    if bytes == 0 {
        return String::new();
    }
    if bytes >= 1024 * 1024 {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    } else {
        format!("{:.0} KB", (bytes as f64 / 1024.0).max(1.0))
    }
}

fn format_key_status_line(draft: &SettingsDraft, pal: &M3Palette) -> (String, Color32) {
    if draft.expiration > 0 {
        let formatted = format_unix_timestamp_local(draft.expiration);
        (
            format!("● Trạng thái Key: {formatted} (Tự làm mới)"),
            pal.success,
        )
    } else if draft.imported_from_conf {
        (
            "● Trạng thái Key: Đã nạp từ .conf (Key tĩnh)".to_owned(),
            pal.success,
        )
    } else if !draft.private_key.trim().is_empty() {
        (
            "● Trạng thái Key: Vĩnh viễn / Tĩnh (Key tĩnh)".to_owned(),
            pal.success,
        )
    } else {
        (
            "● Trạng thái Key: Chưa có Key (tự cấp khi kết nối)".to_owned(),
            pal.warning,
        )
    }
}

pub fn render_dialog_overlay(
    ctx: &egui::Context,
    state: &mut AppState,
    store: &dyn CredentialStore,
) {
    if state.active_dialog != ActiveDialog::None && ctx.input(|i| i.key_pressed(Key::Escape)) {
        state.close_dialog();
    }

    let anim_on = state.client_config.animations_enabled;
    let anim_dur = if anim_on { 0.17 } else { 0.0 };
    let is_open = state.active_dialog != ActiveDialog::None;
    let open_t =
        ctx.animate_bool_with_time(egui::Id::unique("freeton_dialog_open_t"), is_open, anim_dur);

    let cache_id = egui::Id::unique("freeton_dialog_cached_kind");
    if is_open {
        ctx.data_mut(|d| d.insert_temp(cache_id, state.active_dialog));
    }

    let shown_dialog = if is_open {
        Some(state.active_dialog)
    } else if open_t > 0.0 {
        ctx.data(|d| d.get_temp::<ActiveDialog>(cache_id))
            .filter(|d| *d != ActiveDialog::None)
    } else {
        ctx.data_mut(|d| d.remove::<ActiveDialog>(cache_id));
        None
    };

    let Some(dialog) = shown_dialog else {
        return;
    };

    if anim_on && state.window_visible && ((is_open && open_t < 1.0) || (!is_open && open_t > 0.0)) {
        ctx.request_repaint();
    }
    let eased = crate::ui::modal_ease(open_t, is_open);
    let backdrop_alpha = (140.0 * eased).round().clamp(0.0, 255.0) as u8;
    let slide_y = 12.0 * (1.0 - eased);
    let pal = palette(ctx);

    let screen_rect = ctx.content_rect();
    egui::Area::new(egui::Id::unique("dialog_backdrop"))
        .order(egui::Order::Middle)
        .interactable(is_open)
        .fixed_pos(screen_rect.min)
        .show(ctx, |ui| {
            let sense = if is_open {
                Sense::click()
            } else {
                Sense::hover()
            };
            let _ = ui.allocate_response(screen_rect.size(), sense);
            ui.painter()
                .rect_filled(screen_rect, 0.0, Color32::from_black_alpha(backdrop_alpha));
        });

    egui::Area::new(egui::Id::unique("dialog_card"))
        .order(egui::Order::Foreground)
        .interactable(is_open)
        .anchor(egui::Align2::CENTER_CENTER, Vec2::new(0.0, slide_y))
        .show(ctx, |ui| {
            ui.set_max_width(356.0);
            ui.set_max_height(574.0);
            ui.set_opacity(eased);
            let shadow_alpha = (95.0 * eased).round().clamp(0.0, 255.0) as u8;
            egui::Frame::NONE
                .fill(pal.surface_container_high)
                .stroke(egui::Stroke::NONE)
                .corner_radius(egui::CornerRadius::same(28))
                .inner_margin(Margin::same(16))
                .shadow(egui::Shadow {
                    offset: [0, 6],
                    blur: 22,
                    spread: 0,
                    color: Color32::from_black_alpha(shadow_alpha),
                })
                .show(ui, |ui| {
                    ui.set_width(324.0);
                match dialog {
                    ActiveDialog::None => {}
                    ActiveDialog::Accounts => render_accounts_dialog(ui, state, &pal, anim_on),
                    ActiveDialog::LogoutConfirm => {
                        render_logout_confirm_dialog(ui, state, store, &pal, anim_on)
                    }
                    ActiveDialog::About => render_about_dialog(ui, state, &pal, anim_on),
                    ActiveDialog::Settings => render_settings_dialog(ctx, ui, state, &pal),
                    ActiveDialog::Update => render_update_dialog(ctx, ui, state, &pal),
                    ActiveDialog::ServiceRepair => {
                        render_service_repair_dialog(ctx, ui, state, &pal)
                    }
                    ActiveDialog::ErrorDetail => render_error_detail_dialog(ui, state, &pal),
                }
            })
        });

    let still_open = state.active_dialog != ActiveDialog::None;
    if is_open != still_open && state.window_visible && state.client_config.animations_enabled {
        ctx.request_repaint();
    }
}

fn render_section_header(ui: &mut Ui, icon: M3Icon, title: &str, color: Color32) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        let (ic_rect, _) = ui.allocate_exact_size(Vec2::splat(14.0), Sense::hover());
        paint_m3_icon(ui.painter(), ic_rect.center(), 12.5, icon, color, 0.0);
        ui.label(crate::ui::semibold_text(ui.ctx(), title, 10.8, color));
    });
}

fn render_accounts_dialog(
    ui: &mut Ui,
    state: &mut AppState,
    pal: &M3Palette,
    anim_on: bool,
) {
    ui.label(crate::ui::semibold_text(
        ui.ctx(),
        "Tài khoản & Nguồn VPN",
        16.0,
        pal.on_surface,
    ));
    ui.add_space(4.0);
    ui.label(
        RichText::new("Quản lý đăng nhập Proton VPN và cấu hình Cloudflare WARP (WireGuard).")
            .size(11.0)
            .color(pal.on_surface_variant),
    );
    ui.add_space(10.0);

    // 1. Proton VPN Card
    m3_surface_card(
        ui,
        pal.surface_container,
        16,
        Margin::symmetric(12, 10),
        |ui| {
            let inner_w = ui.available_width();
            ui.set_width(inner_w);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let (dot_r, _) = ui.allocate_exact_size(Vec2::splat(10.0), Sense::hover());
                let dot_c = if state.is_logged_in {
                    pal.primary
                } else {
                    pal.outline
                };
                ui.painter().circle_filled(dot_r.center(), 4.0, dot_c);
                ui.label(crate::ui::semibold_text(
                    ui.ctx(),
                    "Proton VPN",
                    13.0,
                    pal.on_surface,
                ));
            });
            ui.add_space(3.0);
            if state.is_logged_in {
                let email = state
                    .active_account
                    .as_deref()
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or("Đã đăng nhập");
                ui.add(
                    egui::Label::new(
                        RichText::new(email)
                            .size(11.4)
                            .color(pal.on_surface_variant),
                    )
                    .truncate(),
                );
                ui.add_space(8.0);
                if m3_tonal_button(
                    ui,
                    Some(M3Icon::Logout),
                    "Đăng xuất / Đổi tài khoản Proton",
                    Some(inner_w),
                    32.0,
                    pal.surface_container_highest,
                    pal.on_surface,
                    pal.on_surface,
                    anim_on,
                )
                .clicked()
                {
                    state.active_dialog = ActiveDialog::LogoutConfirm;
                }
            } else {
                ui.label(
                    RichText::new("Chưa đăng nhập tài khoản Proton Free")
                        .size(11.2)
                        .color(pal.on_surface_variant),
                );
                ui.add_space(8.0);
                if m3_tonal_button(
                    ui,
                    Some(M3Icon::Login),
                    "Đăng nhập Proton VPN",
                    Some(inner_w),
                    32.0,
                    pal.primary_container,
                    pal.on_primary_container,
                    pal.on_primary_container,
                    anim_on,
                )
                .clicked()
                {
                    state.close_dialog();
                    state.show_login_view();
                }
            }
        },
    );

    ui.add_space(8.0);

    // 2. Cloudflare WARP Card
    let warp_orange = Color32::from_rgb(0xF6, 0x82, 0x1F);
    m3_surface_card(
        ui,
        pal.surface_container,
        16,
        Margin::symmetric(12, 10),
        |ui| {
            let inner_w = ui.available_width();
            ui.set_width(inner_w);
            let is_plus = state
                .warp_profile
                .as_ref()
                .is_some_and(freeton_core::warp::WarpProfile::is_warp_plus);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let (dot_r, _) = ui.allocate_exact_size(Vec2::splat(10.0), Sense::hover());
                let dot_c = if state.warp_profile.is_some() {
                    warp_orange
                } else {
                    pal.outline
                };
                ui.painter().circle_filled(dot_r.center(), 4.0, dot_c);
                let card_title = if is_plus {
                    "Cloudflare WARP+"
                } else {
                    "Cloudflare WARP (WireGuard)"
                };
                ui.label(crate::ui::semibold_text(
                    ui.ctx(),
                    card_title,
                    13.0,
                    pal.on_surface,
                ));
                if is_plus {
                    egui::Frame::NONE
                        .fill(Color32::from_rgba_unmultiplied(0xF6, 0x82, 0x1F, 36))
                        .corner_radius(CornerRadius::same(6))
                        .inner_margin(Margin::symmetric(6, 1))
                        .show(ui, |ui| {
                            ui.label(
                                RichText::new("PLUS")
                                    .size(10.0)
                                    .strong()
                                    .color(warp_orange),
                            );
                        });
                }
            });
            ui.add_space(3.0);

            if let Some(wp) = &state.warp_profile {
                let pop_txt = match (wp.colo.as_deref(), wp.city.as_deref()) {
                    (Some(c), Some(city)) => format!("PoP: {c} ({city})"),
                    (Some(c), None) => format!("PoP: {c}"),
                    _ => "Anycast (chưa đo PoP)".to_owned(),
                };
                let ping_txt = wp
                    .ping_ms
                    .map(|ms| format!(" • {ms:.0} ms"))
                    .unwrap_or_default();
                let addr_ip = wp.address.split('/').next().unwrap_or(&wp.address);
                ui.add(
                    egui::Label::new(
                        RichText::new(format!("{pop_txt}{ping_txt} • {addr_ip}"))
                            .size(11.0)
                            .color(pal.on_surface_variant),
                    )
                    .truncate(),
                );
                ui.add_space(8.0);
                if state.warp_busy {
                    m3_disabled_button(ui, "Đang xử lý Cloudflare WARP...", Some(inner_w), 32.0);
                } else {
                    ui.horizontal(|ui| {
                        let gap = 6.0;
                        ui.spacing_mut().item_spacing.x = gap;
                        let regen_w = ((inner_w - gap * 2.0) * 0.40).max(80.0);
                        let import_w = ((inner_w - gap * 2.0) * 0.36).max(74.0);
                        let del_w = (inner_w - gap * 2.0 - regen_w - import_w).max(52.0);
                        if m3_tonal_button(
                            ui,
                            None,
                            "Tạo mới",
                            Some(regen_w),
                            32.0,
                            pal.secondary_container,
                            pal.on_secondary_container,
                            pal.on_secondary_container,
                            anim_on,
                        )
                        .clicked()
                        {
                            state.activate_warp_auto();
                        }
                        if m3_tonal_button(
                            ui,
                            None,
                            "Nhập .conf",
                            Some(import_w),
                            32.0,
                            pal.surface_container_highest,
                            pal.on_surface,
                            pal.on_surface,
                            anim_on,
                        )
                        .clicked()
                        {
                            state.pick_and_import_warp_conf();
                        }
                        if m3_tonal_button(
                            ui,
                            None,
                            "Xóa",
                            Some(del_w),
                            32.0,
                            pal.error_container,
                            pal.on_error_container,
                            pal.on_error_container,
                            anim_on,
                        )
                        .clicked()
                        {
                            state.delete_warp_profile();
                        }
                    });
                }
            } else {
                ui.label(
                    RichText::new("Chưa kích hoạt — tạo nhanh khóa WARP hoặc nạp file wgcf .conf.")
                        .size(11.0)
                        .color(pal.on_surface_variant),
                );
                ui.add_space(8.0);
                if state.warp_busy {
                    m3_disabled_button(ui, "Đang kích hoạt Cloudflare WARP...", Some(inner_w), 32.0);
                } else {
                    ui.horizontal(|ui| {
                        let gap = 6.0;
                        ui.spacing_mut().item_spacing.x = gap;
                        let auto_w = ((inner_w - gap) * 0.56).max(110.0);
                        let import_w = (inner_w - gap - auto_w).max(80.0);
                        if m3_tonal_button(
                            ui,
                            None,
                            "Kích hoạt tự động",
                            Some(auto_w),
                            32.0,
                            pal.primary_container,
                            pal.on_primary_container,
                            pal.on_primary_container,
                            anim_on,
                        )
                        .clicked()
                        {
                            state.activate_warp_auto();
                        }
                        if m3_tonal_button(
                            ui,
                            None,
                            "Nhập .conf",
                            Some(import_w),
                            32.0,
                            pal.surface_container_highest,
                            pal.on_surface,
                            pal.on_surface,
                            anim_on,
                        )
                        .clicked()
                        {
                            state.pick_and_import_warp_conf();
                        }
                    });
                }
            }

            if let Some(notice) = &state.warp_status_msg {
                ui.add_space(6.0);
                let col = match notice.level {
                    crate::state::NoticeLevel::Success => crate::ui::C_METRIC_GREEN,
                    crate::state::NoticeLevel::Warning => pal.warning,
                    crate::state::NoticeLevel::Error => pal.error,
                    crate::state::NoticeLevel::Info => pal.primary,
                };
                ui.label(RichText::new(&notice.text).size(10.6).color(col));
            }
        },
    );

    ui.add_space(12.0);
    let close_w = ui.available_width();
    if m3_tonal_button(
        ui,
        None,
        "Đóng",
        Some(close_w),
        34.0,
        pal.surface_container_highest,
        pal.on_surface,
        pal.on_surface,
        anim_on,
    )
    .clicked()
    {
        state.close_dialog();
    }
}

fn render_logout_confirm_dialog(
    ui: &mut Ui,
    state: &mut AppState,
    store: &dyn CredentialStore,
    pal: &M3Palette,
    anim_on: bool,
) {
    ui.label(crate::ui::semibold_text(
        ui.ctx(),
        "Tài khoản",
        16.0,
        pal.on_surface,
    ));
    ui.add_space(8.0);
    ui.label(
        RichText::new("Đang lưu phiên đăng nhập.\n\nBạn có muốn đăng xuất để đổi tài khoản không?")
            .size(12.0)
            .color(pal.on_surface_variant),
    );
    ui.add_space(16.0);
    ui.horizontal(|ui| {
        let gap = 8.0;
        ui.spacing_mut().item_spacing.x = gap;
        let half_w = ((ui.available_width() - gap) * 0.5).max(100.0);
        if m3_tonal_button(
            ui,
            None,
            "Hủy",
            Some(half_w),
            36.0,
            pal.surface_container_highest,
            pal.on_surface,
            pal.on_surface,
            anim_on,
        )
        .clicked()
        {
            state.close_dialog();
        }
        if m3_tonal_button(
            ui,
            Some(M3Icon::Logout),
            "Đăng xuất",
            Some(half_w),
            36.0,
            pal.error_container,
            pal.on_error_container,
            pal.error,
            anim_on,
        )
        .clicked()
        {
            state.request_logout(store);
        }
    });
}

fn render_about_dialog(ui: &mut Ui, state: &mut AppState, pal: &M3Palette, anim_on: bool) {
    ui.vertical_centered(|ui| {
        crate::ui::render_brand_logo(ui, 44.0);
        ui.add_space(6.0);
        ui.label(crate::ui::semibold_text(
            ui.ctx(),
            APP_NAME,
            17.5,
            pal.on_surface,
        ));
        let ver_resp = ui
            .label(
                RichText::new(format!("by pishun • v{APP_VERSION}"))
                    .size(11.5)
                    .color(pal.primary),
            )
            .interact(Sense::click());
        if ver_resp.clicked() && state.settings_dev_taps.register_tap(Instant::now()) {
            state.toggle_dev_mode();
        }
    });
    ui.add_space(8.0);
    ui.label(
        RichText::new(
            "Phần mềm kết nối WireGuard tốc độ cao, siêu nhẹ cho các cụm máy chủ Proton VPN Free với thuật toán tự động chọn node tối ưu.",
        )
        .size(11.5)
        .color(pal.on_surface_variant),
    );
    ui.add_space(10.0);
    m3_surface_card(ui, pal.surface_container, 18, Margin::same(12), |ui| {
        ui.set_width(ui.available_width());
        ui.label(
            RichText::new("TUYÊN BỐ PHÁP LÝ (LEGAL DISCLAIMER)")
                .size(10.0)
                .strong()
                .color(pal.on_surface_variant),
        );
        ui.add_space(4.0);
        ui.label(
            RichText::new(
                "Freeton VPN là một dự án mã nguồn mở độc lập và KHÔNG thuộc sở hữu, KHÔNG liên kết, cũng như KHÔNG được ủy quyền hay tài trợ bởi Proton AG hoặc Proton VPN. Tất cả tên nhãn hiệu, logo và thương hiệu đều thuộc bản quyền của chủ sở hữu tương ứng.",
            )
            .size(10.5)
            .color(pal.on_surface_variant),
        );
    });

    if state.update_check_pending {
        ui.add_space(8.0);
        ui.label(
            RichText::new("● Đang kiểm tra phiên bản mới...")
                .size(11.0)
                .color(pal.primary),
        );
    } else if let Some(msg) = &state.update_check_message {
        ui.add_space(8.0);
        m3_surface_card(ui, pal.surface_container, 14, Margin::same(10), |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(msg).size(11.0).color(pal.on_surface_variant));
        });
    }

    ui.add_space(14.0);
    ui.horizontal(|ui| {
        let gap = 8.0;
        ui.spacing_mut().item_spacing.x = gap;
        let total_w = ui.available_width();
        let left_w = ((total_w - gap) * 0.58).round().max(152.0);
        let right_w = (total_w - gap - left_w).max(96.0);
        let chk_label = if state.update_check_pending {
            "Đang kiểm tra..."
        } else {
            "Kiểm tra bản mới"
        };
        if m3_tonal_button(
            ui,
            Some(M3Icon::Refresh),
            chk_label,
            Some(left_w),
            36.0,
            pal.secondary_container,
            pal.on_secondary_container,
            pal.primary,
            anim_on,
        )
        .clicked()
            && !state.update_check_pending
        {
            state.check_for_updates(true);
        }
        if m3_tonal_button(
            ui,
            None,
            "Đóng",
            Some(right_w),
            36.0,
            pal.primary,
            pal.on_primary,
            pal.on_primary,
            anim_on,
        )
        .clicked()
        {
            state.close_dialog();
        }
    });
}

fn render_settings_dialog(
    ctx: &egui::Context,
    ui: &mut Ui,
    state: &mut AppState,
    pal: &M3Palette,
) {
    let anim = state.client_config.animations_enabled;

    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        let (ic_rect, _) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::hover());
        paint_m3_icon(
            ui.painter(),
            ic_rect.center(),
            16.0,
            M3Icon::Settings,
            pal.primary,
            0.0,
        );
        let title_resp = ui
            .label(crate::ui::semibold_text(
                ui.ctx(),
                "Cài Đặt Hệ Thống",
                15.5,
                pal.on_surface,
            ))
            .interact(Sense::click());
        if title_resp.clicked() && state.settings_dev_taps.register_tap(Instant::now()) {
            state.toggle_dev_mode();
        }
        if state.client_config.debug_mode {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if m3_tonal_button(
                    ui,
                    None,
                    "DEV MODE",
                    Some(82.0),
                    24.0,
                    pal.primary_container,
                    pal.on_primary_container,
                    pal.primary,
                    anim,
                )
                .on_hover_text("Nhấn để tắt Dev Mode (hoặc bấm 10 lần vào tiêu đề để bật/tắt)")
                .clicked()
                {
                    state.toggle_dev_mode();
                }
            });
        }
    });

    if let Some(notice) = state.settings_status_msg.clone() {
        ui.add_space(6.0);
        let (bg, fg) = match notice.level {
            NoticeLevel::Success => (pal.success_container, pal.on_success_container),
            NoticeLevel::Warning => (pal.warning_container, pal.on_warning_container),
            NoticeLevel::Error => (pal.error_container, pal.on_error_container),
            NoticeLevel::Info => (pal.surface_container, pal.on_surface),
        };
        m3_surface_card(ui, bg, 14, Margin::symmetric(10, 8), |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(&notice.text).size(10.5).color(fg));
        });
    }

    ui.add_space(8.0);

    ScrollArea::vertical()
        .id_salt("settings_dialog_scroll")
        .max_height(386.0)
        .auto_shrink([false, true])
        .show(ui, |ui| {
            // Each section card adds Margin::same(12) (24px horizontal) around its content.
            let section_w = (ui.available_width() - 6.0 - 24.0).max(120.0);
            if state.client_config.debug_mode {
                m3_surface_card(ui, pal.surface_container, 18, Margin::same(12), |ui| {
                    ui.set_width(section_w);
                    render_section_header(
                        ui,
                        M3Icon::Terminal,
                        "CÀI ĐẶT DEV (DEV MODE)",
                        pal.primary,
                    );
                    ui.add_space(6.0);
                    ui.label(crate::ui::semibold_text(
                        ui.ctx(),
                        "UPDATE MANIFEST URL (ĐỂ TRỐNG = PRODUCTION)",
                        10.2,
                        pal.on_surface_variant,
                    ));
                    ui.add_space(3.0);
                    m3_surface_card(
                        ui,
                        pal.surface_container_low,
                        12,
                        Margin::symmetric(10, 6),
                        |ui| {
                            let url_w = ui.available_width().max(80.0);
                            ui.add_sized(
                                Vec2::new(url_w, 20.0),
                                TextEdit::singleline(&mut state.settings_draft.custom_update_url)
                                    .frame(egui::Frame::NONE)
                                    .font(TextStyle::Monospace)
                                    .desired_width(url_w)
                                    .hint_text(
                                        "https://... hoặc http://127.0.0.1:8000/version-rust.json",
                                    )
                                    .text_color(pal.on_surface),
                            );
                        },
                    );
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        let half_w = ((ui.available_width() - 6.0) * 0.5).max(100.0);
                        if m3_tonal_button(
                            ui,
                            None,
                            "Mặc định",
                            Some(half_w),
                            30.0,
                            pal.surface_container_highest,
                            pal.on_surface,
                            pal.on_surface,
                            anim,
                        )
                        .clicked()
                        {
                            state.settings_draft.custom_update_url.clear();
                        }
                        let test_lbl = if state.update_check_pending {
                            "Đang kiểm tra..."
                        } else {
                            "Kiểm tra URL"
                        };
                        if m3_tonal_button(
                            ui,
                            Some(M3Icon::Refresh),
                            test_lbl,
                            Some(half_w),
                            30.0,
                            pal.secondary_container,
                            pal.on_secondary_container,
                            pal.primary,
                            anim,
                        )
                        .clicked()
                            && !state.update_check_pending
                        {
                            let draft_url = state.settings_draft.custom_update_url.clone();
                            state.check_for_updates_with_override(true, &draft_url);
                        }
                    });
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        let half_w = ((ui.available_width() - 6.0) * 0.5).max(100.0);
                        if m3_tonal_button(
                            ui,
                            Some(M3Icon::Terminal),
                            "Log Realtime (CLI)",
                            Some(half_w),
                            30.0,
                            pal.secondary_container,
                            pal.on_secondary_container,
                            pal.primary,
                            anim,
                        )
                        .on_hover_text(
                            "Mở cửa sổ PowerShell CLI theo dõi log app và service theo thời gian thực",
                        )
                        .clicked()
                        {
                            state.open_realtime_log_cli();
                        }
                        if m3_tonal_button(
                            ui,
                            Some(M3Icon::Folder),
                            "Mở thư mục Log",
                            Some(half_w),
                            30.0,
                            pal.surface_container_highest,
                            pal.on_surface,
                            pal.on_surface,
                            anim,
                        )
                        .on_hover_text("Mở thư mục chứa file log trong File Explorer")
                        .clicked()
                        {
                            state.open_log_folder();
                        }
                    });
                });
                ui.add_space(8.0);
            }

            // Section 1: App Settings
            m3_surface_card(ui, pal.surface_container, 18, Margin::same(12), |ui| {
                ui.set_width(section_w);
                render_section_header(ui, M3Icon::Settings, "CÀI ĐẶT ỨNG DỤNG", pal.primary);
                ui.add_space(6.0);

                if m3_toggle_list_row(
                    ui,
                    "settings_startup_toggle",
                    "Khởi động cùng Windows (Startup)",
                    state.settings_draft.startup_enabled,
                    anim,
                ) {
                    state.settings_draft.startup_enabled =
                        !state.settings_draft.startup_enabled;
                    state.settings_draft.startup_dirty = true;
                }
                ui.add_space(4.0);

                if m3_toggle_list_row(
                    ui,
                    "settings_animations_toggle",
                    "Hiệu ứng chuyển động (Animations)",
                    state.settings_draft.animations_enabled,
                    anim,
                ) {
                    state.settings_draft.animations_enabled =
                        !state.settings_draft.animations_enabled;
                }
                ui.add_space(6.0);

                // Material 3 Color Palette Picker (live preview)
                ui.label(
                    RichText::new("Bảng màu (Material 3)")
                        .size(11.0)
                        .color(pal.on_surface_variant),
                );
                ui.add_space(4.0);
                let sys_dot = state
                    .cached_windows_accent
                    .map(|(r, g, b)| Color32::from_rgb(r, g, b))
                    .unwrap_or(Color32::from_rgb(0x60, 0xA5, 0xFA));
                let theme_choices: [(&str, UiThemeMode, Color32, bool); 4] = [
                    ("Teal", UiThemeMode::Teal, Color32::from_rgb(0x80, 0xD5, 0xC6), false),
                    ("Tím", UiThemeMode::Purple, Color32::from_rgb(0xCF, 0xBC, 0xFF), false),
                    ("OLED", UiThemeMode::Oled, Color32::BLACK, true),
                    ("Windows", UiThemeMode::System, sys_dot, false),
                ];
                ui.horizontal(|ui| {
                    let gap = 5.0;
                    ui.spacing_mut().item_spacing.x = gap;
                    let total_w = ui.available_width();
                    let chip_w = ((total_w - gap * 3.0) / 4.0).max(52.0);
                    for (label, mode, dot_col, oled_ring) in theme_choices {
                        let selected = state.settings_draft.ui_theme == mode;
                        let (chip_rect, chip_resp) =
                            ui.allocate_exact_size(Vec2::new(chip_w, 26.0), Sense::click());
                        let chip_resp = chip_resp.on_hover_cursor(CursorIcon::PointingHand);
                        let hover_t = ui.ctx().animate_bool_with_time(
                            chip_resp.id.with("theme_hover"),
                            chip_resp.hovered(),
                            if anim { 0.12 } else { 0.0 },
                        );
                        if ui.is_rect_visible(chip_rect) {
                            let p = ui.painter();
                            let cr = CornerRadius::same(13);
                            let base_bg = if selected {
                                pal.secondary_container
                            } else {
                                pal.surface_container_highest
                            };
                            let bg = state_layer(base_bg, pal.on_surface, 0.08 * hover_t);
                            p.rect_filled(chip_rect, cr, bg);
                            if selected {
                                p.rect_stroke(
                                    chip_rect,
                                    cr,
                                    Stroke::new(1.2, pal.primary),
                                    StrokeKind::Inside,
                                );
                            }
                            paint_m3_ripple(ui, chip_rect, cr, &chip_resp, pal.primary, anim);

                            let fg = if selected {
                                pal.on_secondary_container
                            } else {
                                pal.on_surface_variant
                            };
                            let galley = p.layout_no_wrap(
                                label.to_owned(),
                                crate::ui::semibold_font(ui.ctx(), 10.5),
                                fg,
                            );
                            let dot_d = 8.0;
                            let content_w = dot_d + 5.0 + galley.size().x;
                            let start_x = chip_rect.center().x - content_w * 0.5;
                            let dot_c = Pos2::new(start_x + dot_d * 0.5, chip_rect.center().y);
                            p.circle_filled(dot_c, dot_d * 0.5, dot_col);
                            if oled_ring {
                                p.circle_stroke(
                                    dot_c,
                                    dot_d * 0.5,
                                    Stroke::new(1.1, Color32::from_rgb(0x80, 0xD5, 0xC6)),
                                );
                            }
                            p.galley(
                                Pos2::new(
                                    start_x + dot_d + 5.0,
                                    chip_rect.center().y - galley.size().y * 0.5,
                                ),
                                galley,
                                fg,
                            );
                        }
                        if chip_resp.clicked() {
                            state.settings_draft.ui_theme = mode;
                        }
                    }
                });
                ui.add_space(6.0);

                if m3_toggle_list_row(
                    ui,
                    "settings_auto_update_toggle",
                    "Tự động kiểm tra bản cập nhật",
                    state.settings_draft.auto_check_update,
                    anim,
                ) {
                    state.settings_draft.auto_check_update =
                        !state.settings_draft.auto_check_update;
                }
                ui.add_space(8.0);

                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    let half_w = ((ui.available_width() - 6.0) * 0.5).max(100.0);
                    let upd_lbl = if state.update_check_pending {
                        "Đang kiểm tra..."
                    } else {
                        "Kiểm tra bản mới"
                    };
                    if m3_tonal_button(
                        ui,
                        Some(M3Icon::Refresh),
                        upd_lbl,
                        Some(half_w),
                        30.0,
                        pal.surface_container_highest,
                        pal.on_surface,
                        pal.primary,
                        anim,
                    )
                    .clicked()
                        && !state.update_check_pending
                    {
                        state.check_for_updates(true);
                    }
                    if m3_tonal_button(
                        ui,
                        Some(M3Icon::Wrench),
                        "Sửa dịch vụ VPN",
                        Some(half_w),
                        30.0,
                        pal.secondary_container,
                        pal.on_secondary_container,
                        pal.primary,
                        anim,
                    )
                    .clicked()
                    {
                        state.open_service_repair_dialog();
                    }
                });

                if let Some(msg) = &state.update_check_message {
                    ui.add_space(6.0);
                    ui.label(RichText::new(msg).size(10.5).color(pal.on_surface_variant));
                }
            });

            ui.add_space(8.0);

            // Section 2: Service Health & Repair
            m3_surface_card(ui, pal.surface_container, 18, Margin::same(12), |ui| {
                ui.set_width(section_w);
                render_section_header(
                    ui,
                    M3Icon::Wrench,
                    "DỊCH VỤ NỀN WIREGUARD",
                    pal.primary,
                );
                ui.add_space(4.0);

                let (svc_label, svc_color) = match &state.service_health {
                    ServiceHealthStatus::Healthy => {
                        ("● FreetonVPNService: Đang hoạt động", pal.success)
                    }
                    ServiceHealthStatus::Unavailable(_) => {
                        ("⚠ FreetonVPNService: Chưa sẵn sàng", pal.warning)
                    }
                    ServiceHealthStatus::Unknown => {
                        ("○ FreetonVPNService: Đang kiểm tra...", pal.on_surface_variant)
                    }
                };
                ui.label(
                    RichText::new(svc_label)
                        .size(11.5)
                        .strong()
                        .color(svc_color),
                );

                if state.service_repair_phase == ServiceRepairPhase::LaunchingAndWaiting {
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new("Đang chạy FreetonVPNService.exe --install (UAC)...")
                            .size(10.5)
                            .color(pal.primary),
                    );
                    ctx.request_repaint_after(Duration::from_millis(200));
                } else if let ServiceRepairPhase::Failed(err) = &state.service_repair_phase {
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(format!("Lỗi: {err}"))
                            .size(10.5)
                            .color(pal.error),
                    );
                }

                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    let is_unavailable =
                        matches!(state.service_health, ServiceHealthStatus::Unavailable(_));
                    let repairing =
                        state.service_repair_phase == ServiceRepairPhase::LaunchingAndWaiting;
                    let repair_w = if is_unavailable { 168.0 } else { 148.0 };
                    let repair_lbl = if repairing {
                        "Đang cài đặt..."
                    } else {
                        "Sửa dịch vụ (UAC)"
                    };
                    let (r_bg, r_fg, r_ov) = if is_unavailable {
                        (pal.primary, pal.on_primary, pal.on_primary)
                    } else {
                        (
                            pal.surface_container_highest,
                            pal.on_surface,
                            pal.primary,
                        )
                    };
                    if m3_tonal_button(
                        ui,
                        Some(M3Icon::Wrench),
                        repair_lbl,
                        Some(repair_w),
                        30.0,
                        r_bg,
                        r_fg,
                        r_ov,
                        anim,
                    )
                    .clicked()
                        && !repairing
                    {
                        state.start_service_repair();
                    }

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if m3_tonal_button(
                            ui,
                            Some(M3Icon::Refresh),
                            "Kiểm tra",
                            Some(96.0),
                            30.0,
                            pal.surface_container_highest,
                            pal.on_surface,
                            pal.primary,
                            anim,
                        )
                        .clicked()
                        {
                            state.request_status_refresh();
                        }
                    });
                });
            });

            ui.add_space(8.0);

            // Section 3: WireGuard & Network
            m3_surface_card(ui, pal.surface_container, 18, Margin::same(12), |ui| {
                ui.set_width(section_w);
                render_section_header(
                    ui,
                    M3Icon::Shield,
                    "CÀI ĐẶT WIREGUARD & MẠNG",
                    pal.primary,
                );
                ui.add_space(4.0);

                let (exp_text, exp_color) = format_key_status_line(&state.settings_draft, pal);
                ui.label(RichText::new(exp_text).size(11.0).strong().color(exp_color));

                if state.settings_draft.address.trim() != DEFAULT_WG_ADDRESS
                    && !state.settings_draft.address.trim().is_empty()
                {
                    ui.label(
                        RichText::new(format!("Interface IP: {}", state.settings_draft.address))
                            .size(10.0)
                            .color(pal.on_surface_variant),
                    );
                }

                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    let half_w = ((ui.available_width() - 6.0) * 0.5).max(100.0);
                    let key_lbl = if state.settings_key_fetching {
                        "Đang cấp Key..."
                    } else {
                        "Cấp Key mới (API)"
                    };
                    if m3_tonal_button(
                        ui,
                        Some(M3Icon::Key),
                        key_lbl,
                        Some(half_w),
                        30.0,
                        pal.secondary_container,
                        pal.on_secondary_container,
                        pal.primary,
                        anim,
                    )
                    .clicked()
                    {
                        state.fetch_wg_key_from_settings();
                    }

                    let import_lbl = if state.settings_conf_importing {
                        "Đang mở file..."
                    } else {
                        "Nhập file .conf"
                    };
                    if m3_tonal_button(
                        ui,
                        Some(M3Icon::Folder),
                        import_lbl,
                        Some(half_w),
                        30.0,
                        pal.surface_container_highest,
                        pal.on_surface,
                        pal.on_surface,
                        anim,
                    )
                    .clicked()
                    {
                        state.pick_and_import_conf();
                    }
                });

                ui.add_space(8.0);
                ui.label(crate::ui::semibold_text(
                    ui.ctx(),
                    "WIREGUARD PRIVATE KEY",
                    10.2,
                    pal.on_surface_variant,
                ));
                ui.add_space(3.0);
                m3_surface_card(
                    ui,
                    pal.surface_container_low,
                    12,
                    Margin::symmetric(10, 6),
                    |ui| {
                        let priv_w = ui.available_width().max(80.0);
                        ui.add_sized(
                            Vec2::new(priv_w, 20.0),
                            TextEdit::singleline(&mut state.settings_draft.private_key)
                                .frame(egui::Frame::NONE)
                                .font(TextStyle::Monospace)
                                .desired_width(priv_w)
                                .hint_text("Base64 PrivateKey")
                                .text_color(pal.on_surface),
                        );
                    },
                );

                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    let col_w = ((ui.available_width() - 8.0) * 0.5).max(100.0);
                    ui.vertical(|ui| {
                        ui.set_width(col_w);
                        ui.label(crate::ui::semibold_text(
                            ui.ctx(),
                            "DNS SERVER",
                            10.2,
                            pal.on_surface_variant,
                        ));
                        ui.add_space(3.0);
                        m3_surface_card(
                            ui,
                            pal.surface_container_low,
                            12,
                            Margin::symmetric(10, 6),
                            |ui| {
                                let dns_w = (col_w - 20.0).max(60.0);
                                ui.add_sized(
                                    Vec2::new(dns_w, 20.0),
                                    TextEdit::singleline(&mut state.settings_draft.dns)
                                        .frame(egui::Frame::NONE)
                                        .desired_width(dns_w)
                                        .text_color(pal.on_surface),
                                );
                            },
                        );
                    });
                    ui.vertical(|ui| {
                        ui.set_width(col_w);
                        ui.label(crate::ui::semibold_text(
                            ui.ctx(),
                            "PORT WIREGUARD",
                            10.2,
                            pal.on_surface_variant,
                        ));
                        ui.add_space(3.0);
                        m3_surface_card(
                            ui,
                            pal.surface_container_low,
                            12,
                            Margin::symmetric(10, 6),
                            |ui| {
                                let port_w = (col_w - 20.0).max(60.0);
                                ui.add_sized(
                                    Vec2::new(port_w, 20.0),
                                    TextEdit::singleline(&mut state.settings_draft.port)
                                        .frame(egui::Frame::NONE)
                                        .desired_width(port_w)
                                        .text_color(pal.on_surface),
                                );
                            },
                        );
                    });
                });

                ui.add_space(8.0);
                if m3_toggle_list_row(
                    ui,
                    "settings_allow_lan_toggle",
                    "Cho phép truy cập mạng LAN nội bộ",
                    state.settings_draft.allow_lan_access,
                    anim,
                ) {
                    state.settings_draft.allow_lan_access =
                        !state.settings_draft.allow_lan_access;
                }
                ui.label(
                    RichText::new(
                        "Bỏ qua VPN cho 192.168.0.0/16, 172.16.0.0/12, 10.0.0.0/8, 169.254.0.0/16 (giữ DNS VPN).",
                    )
                    .size(10.2)
                    .color(pal.on_surface_variant),
                );

                ui.add_space(6.0);
                ui.label(crate::ui::semibold_text(
                    ui.ctx(),
                    "IP / CIDR KHÔNG QUA VPN (BỔ SUNG)",
                    10.2,
                    pal.on_surface_variant,
                ));
                ui.add_space(3.0);
                m3_surface_card(
                    ui,
                    pal.surface_container_low,
                    12,
                    Margin::symmetric(10, 6),
                    |ui| {
                        let excl_w = ui.available_width().max(80.0);
                        ui.add_sized(
                            Vec2::new(excl_w, 20.0),
                            TextEdit::singleline(&mut state.settings_draft.excluded_ips)
                                .frame(egui::Frame::NONE)
                                .font(TextStyle::Monospace)
                                .desired_width(excl_w)
                                .hint_text("Vd: 192.168.1.0/24, 100.64.0.0/10")
                                .text_color(pal.on_surface),
                        );
                    },
                );
            });
        });

    ui.add_space(10.0);
    ui.horizontal(|ui| {
        let gap = 8.0;
        ui.spacing_mut().item_spacing.x = gap;
        let total_w = ui.available_width();
        let left_w = ((total_w - gap) * 0.36).round().max(100.0);
        let right_w = (total_w - gap - left_w).max(140.0);
        if m3_tonal_button(
            ui,
            None,
            "Đóng",
            Some(left_w),
            36.0,
            pal.surface_container_highest,
            pal.on_surface,
            pal.on_surface,
            anim,
        )
        .clicked()
        {
            state.close_dialog();
        }
        if m3_tonal_button(
            ui,
            Some(M3Icon::Save),
            "Lưu & Áp dụng",
            Some(right_w),
            36.0,
            pal.primary,
            pal.on_primary,
            pal.on_primary,
            anim,
        )
        .clicked()
        {
            state.save_settings_dialog();
        }
    });
}

fn append_wrapped_label(ui: &mut Ui, job: egui::text::LayoutJob, max_w: f32) {
    ui.vertical(|ui| {
        ui.set_width(max_w);
        ui.set_max_width(max_w);
        ui.add(egui::Label::new(job).wrap());
    });
}

fn render_changelog_items(
    ui: &mut Ui,
    entries: &[String],
    content_w: f32,
    pal: &M3Palette,
) {
    let max_w = content_w.clamp(120.0, 304.0);
    ui.set_max_width(max_w);

    if entries.is_empty() {
        ui.label(
            RichText::new("Không có thông tin thay đổi.")
                .size(11.0)
                .color(pal.on_surface_variant),
        );
        return;
    }

    let mut rendered_any = false;
    for raw in entries {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            continue;
        }

        if trimmed.starts_with('▸') {
            if rendered_any {
                ui.add_space(4.0);
            }
            let mut hdr_job = egui::text::LayoutJob::default();
            hdr_job.append(
                trimmed,
                0.0,
                egui::TextFormat::simple(egui::FontId::proportional(11.0), pal.primary),
            );
            hdr_job.wrap.max_width = max_w;
            append_wrapped_label(ui, hdr_job, max_w);
            ui.add_space(2.0);
            rendered_any = true;
            continue;
        }

        let bullet_text = trimmed
            .strip_prefix("• ")
            .or_else(|| trimmed.strip_prefix("- "))
            .or_else(|| trimmed.strip_prefix("* "))
            .unwrap_or(trimmed)
            .trim();
        if bullet_text.is_empty() {
            continue;
        }

        ui.horizontal_top(|ui| {
            ui.set_max_width(max_w);
            ui.add_space(2.0);
            ui.label(RichText::new("•").size(11.0).strong().color(pal.primary));
            ui.add_space(4.0);

            let text_w = (max_w - 22.0).max(80.0);
            let mut job = egui::text::LayoutJob::default();
            if let Some((prefix, desc)) = bullet_text.split_once(": ") {
                if !prefix.is_empty() && prefix.chars().count() <= 36 && !prefix.contains("://") {
                    job.append(
                        &format!("{prefix}:"),
                        0.0,
                        egui::TextFormat::simple(egui::FontId::proportional(11.0), pal.on_surface),
                    );
                    job.append(
                        &format!(" {desc}"),
                        0.0,
                        egui::TextFormat::simple(
                            egui::FontId::proportional(11.0),
                            pal.on_surface_variant,
                        ),
                    );
                } else {
                    job.append(
                        bullet_text,
                        0.0,
                        egui::TextFormat::simple(egui::FontId::proportional(11.0), pal.on_surface),
                    );
                }
            } else {
                job.append(
                    bullet_text,
                    0.0,
                    egui::TextFormat::simple(egui::FontId::proportional(11.0), pal.on_surface),
                );
            }
            job.wrap.max_width = text_w;
            append_wrapped_label(ui, job, text_w);
        });
        ui.add_space(2.5);
        rendered_any = true;
    }

    if !rendered_any {
        ui.label(
            RichText::new("Không có thông tin thay đổi.")
                .size(11.0)
                .color(pal.on_surface_variant),
        );
    }
}

fn render_update_dialog(
    ctx: &egui::Context,
    ui: &mut Ui,
    state: &mut AppState,
    pal: &M3Palette,
) {
    let anim_on = state.client_config.animations_enabled;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        let (ic_rect, _) = ui.allocate_exact_size(Vec2::splat(20.0), Sense::hover());
        paint_m3_icon(
            ui.painter(),
            ic_rect.center(),
            17.0,
            M3Icon::Download,
            pal.primary,
            0.0,
        );
        ui.label(crate::ui::semibold_text(
            ui.ctx(),
            "Có bản cập nhật mới",
            15.5,
            pal.on_surface,
        ));
    });
    ui.add_space(6.0);

    let Some(info) = state.available_update.clone() else {
        ui.label(
            RichText::new("Không có thông tin bản cập nhật.")
                .size(12.0)
                .color(pal.on_surface_variant),
        );
        ui.add_space(12.0);
        if m3_tonal_button(
            ui,
            None,
            "Đóng",
            Some(100.0),
            36.0,
            pal.surface_container_highest,
            pal.on_surface,
            pal.on_surface,
            anim_on,
        )
        .clicked()
        {
            state.close_dialog();
        }
        return;
    };

    m3_surface_card(
        ui,
        pal.primary_container,
        10,
        Margin::symmetric(10, 5),
        |ui| {
            ui.label(
                RichText::new(format!("v{APP_VERSION}  ->  v{}", info.version))
                    .size(11.5)
                    .strong()
                    .color(pal.on_primary_container),
            );
        },
    );
    ui.add_space(4.0);
    if !info.title.trim().is_empty() {
        ui.label(
            RichText::new(&info.title)
                .size(12.0)
                .strong()
                .color(pal.on_surface),
        );
    }
    if !info.release_date.trim().is_empty() {
        ui.label(
            RichText::new(format!("Ngày phát hành: {}", info.release_date))
                .size(10.5)
                .color(pal.on_surface_variant),
        );
    }
    if info.mandatory {
        ui.add_space(6.0);
        m3_surface_card(
            ui,
            pal.warning_container,
            12,
            Margin::symmetric(10, 6),
            |ui| {
                ui.set_width(ui.available_width());
                ui.label(
                    RichText::new("Bản cập nhật bắt buộc — Vui lòng cập nhật để tiếp tục sử dụng.")
                        .size(10.5)
                        .strong()
                        .color(pal.on_warning_container),
                );
            },
        );
    }

    ui.add_space(8.0);
    ui.label(
        RichText::new("NHỮNG ĐIỂM MỚI (CHANGELOG)")
            .size(10.0)
            .strong()
            .color(pal.on_surface_variant),
    );
    ui.add_space(4.0);
    m3_surface_card(ui, pal.surface_container, 16, Margin::same(10), |ui| {
        let card_inner_w = ui.available_width().min(304.0);
        ui.set_width(card_inner_w);
        ScrollArea::vertical()
            .id_salt("update_changelog_scroll")
            .max_height(150.0)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                render_changelog_items(ui, &info.changelog, card_inner_w - 8.0, pal);
            });
    });

    ui.add_space(10.0);

    let (status_text, status_color, progress_frac) = match &state.update_phase {
        UpdateDialogPhase::Idle => {
            let size_txt = format_byte_size(info.file_size_bytes);
            let txt = if size_txt.is_empty() {
                "Sẵn sàng tải về".to_owned()
            } else {
                format!("Sẵn sàng tải về ({size_txt})")
            };
            (txt, pal.on_surface_variant, 0.0_f32)
        }
        UpdateDialogPhase::Downloading {
            downloaded_bytes,
            total_bytes,
            percent,
            ..
        } => {
            ctx.request_repaint_after(Duration::from_millis(80));
            let d_mb = *downloaded_bytes as f64 / (1024.0 * 1024.0);
            let txt = if *total_bytes > 0 {
                let t_mb = *total_bytes as f64 / (1024.0 * 1024.0);
                format!("Đang tải: {d_mb:.1} MB / {t_mb:.1} MB ({percent:.0}%)")
            } else {
                format!("Đang tải: {d_mb:.1} MB")
            };
            (txt, pal.primary, (*percent / 100.0).clamp(0.0, 1.0))
        }
        UpdateDialogPhase::Verifying => {
            ctx.request_repaint_after(Duration::from_millis(80));
            (
                "Đang xác thực tính toàn vẹn (SHA-256)...".to_owned(),
                pal.primary,
                1.0,
            )
        }
        UpdateDialogPhase::LaunchingInstaller => {
            ctx.request_repaint_after(Duration::from_millis(80));
            (
                "Tải & xác thực hoàn tất! Đang khởi chạy trình cài đặt...".to_owned(),
                pal.success,
                1.0,
            )
        }
        UpdateDialogPhase::BrowserOpened(url) => (
            format!("Đã mở trang phát hành trên trình duyệt (chưa có SHA-256):\n{url}"),
            pal.primary,
            0.0,
        ),
        UpdateDialogPhase::Cancelled => ("Đã hủy quá trình tải.".to_owned(), pal.warning, 0.0),
        UpdateDialogPhase::Failed(err) => (format!("Lỗi: {err}"), pal.error, 0.0),
    };

    ui.label(RichText::new(status_text).size(11.0).color(status_color));
    ui.add_space(4.0);
    render_progress_bar(ui, progress_frac, pal);
    ui.add_space(10.0);

    match state.update_phase.clone() {
        UpdateDialogPhase::Downloading {
            confirm_cancel: true,
            ..
        } => {
            m3_surface_card(ui, pal.warning_container, 16, Margin::same(10), |ui| {
                ui.set_width(ui.available_width());
                ui.label(
                    RichText::new("Bạn có chắc muốn hủy quá trình tải bản cập nhật?")
                        .size(11.0)
                        .color(pal.on_warning_container),
                );
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    let gap = 6.0;
                    ui.spacing_mut().item_spacing.x = gap;
                    let half_w = ((ui.available_width() - gap) * 0.5).max(100.0);
                    if m3_tonal_button(
                        ui,
                        None,
                        "Tiếp tục tải",
                        Some(half_w),
                        30.0,
                        pal.surface_container_highest,
                        pal.on_surface,
                        pal.on_surface,
                        anim_on,
                    )
                    .clicked()
                    {
                        if let UpdateDialogPhase::Downloading { confirm_cancel, .. } =
                            &mut state.update_phase
                        {
                            *confirm_cancel = false;
                        }
                    }
                    if m3_tonal_button(
                        ui,
                        None,
                        "Xác nhận hủy",
                        Some(half_w),
                        30.0,
                        pal.error_container,
                        pal.on_error_container,
                        pal.error,
                        anim_on,
                    )
                    .clicked()
                    {
                        state.cancel_update_download();
                    }
                });
            });
        }
        UpdateDialogPhase::Downloading {
            confirm_cancel: false,
            ..
        } => {
            ui.horizontal(|ui| {
                let gap = 8.0;
                ui.spacing_mut().item_spacing.x = gap;
                let total_w = ui.available_width();
                let left_w = ((total_w - gap) * 0.34).round().max(96.0);
                let right_w = (total_w - gap - left_w).max(160.0);
                if m3_tonal_button(
                    ui,
                    None,
                    "Hủy tải",
                    Some(left_w),
                    36.0,
                    pal.surface_container_highest,
                    pal.on_surface,
                    pal.on_surface,
                    anim_on,
                )
                .clicked()
                {
                    if let UpdateDialogPhase::Downloading { confirm_cancel, .. } =
                        &mut state.update_phase
                    {
                        *confirm_cancel = true;
                    }
                }
                let _ = m3_disabled_button(ui, "Đang tải...", Some(right_w), 36.0);
            });
        }
        UpdateDialogPhase::Verifying | UpdateDialogPhase::LaunchingInstaller => {
            let _ = m3_disabled_button(ui, "Đang xử lý...", Some(ui.available_width()), 36.0);
        }
        UpdateDialogPhase::Idle
        | UpdateDialogPhase::BrowserOpened(_)
        | UpdateDialogPhase::Cancelled
        | UpdateDialogPhase::Failed(_) => {
            ui.horizontal(|ui| {
                let gap = 8.0;
                ui.spacing_mut().item_spacing.x = gap;
                let total_w = ui.available_width();
                let left_w = ((total_w - gap) * 0.32).round().max(92.0);
                let action_w = if info.mandatory {
                    total_w
                } else {
                    (total_w - gap - left_w).max(180.0)
                };
                if !info.mandatory
                    && m3_tonal_button(
                        ui,
                        None,
                        "Để sau",
                        Some(left_w),
                        36.0,
                        pal.surface_container_highest,
                        pal.on_surface,
                        pal.on_surface,
                        anim_on,
                    )
                    .clicked()
                {
                    state.close_dialog();
                }
                if m3_tonal_button(
                    ui,
                    Some(M3Icon::Download),
                    "Cập nhật & Khởi động lại",
                    Some(action_w),
                    36.0,
                    pal.primary,
                    pal.on_primary,
                    pal.on_primary,
                    anim_on,
                )
                .clicked()
                {
                    state.start_update_download();
                }
            });
        }
    }
}

fn render_service_repair_dialog(
    ctx: &egui::Context,
    ui: &mut Ui,
    state: &mut AppState,
    pal: &M3Palette,
) {
    let anim_on = state.client_config.animations_enabled;
    let is_healthy = state.service_health == ServiceHealthStatus::Healthy
        || state.service_repair_phase == ServiceRepairPhase::Succeeded;
    let (hdr_icon, title_color) = if is_healthy {
        (M3Icon::Check, pal.success)
    } else {
        (M3Icon::Wrench, pal.warning)
    };

    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        let (ic_rect, _) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::hover());
        paint_m3_icon(ui.painter(), ic_rect.center(), 16.0, hdr_icon, title_color, 0.0);
        ui.label(crate::ui::semibold_text(
            ui.ctx(),
            "Sửa dịch vụ FreetonVPNService",
            15.0,
            title_color,
        ));
    });
    ui.add_space(8.0);

    if is_healthy {
        m3_surface_card(
            ui,
            pal.primary_container,
            16,
            Margin::same(12),
            |ui| {
                ui.set_width(ui.available_width());
                ui.label(
                    RichText::new(
                        "Dịch vụ nền FreetonVPNService đã sẵn sàng hoạt động.\n\nBạn có thể bật/tắt kết nối WireGuard mà không cần hộp thoại UAC.",
                    )
                    .size(11.5)
                    .color(pal.on_primary_container),
                );
            },
        );
    } else {
        ui.label(
            RichText::new(
                "Freeton VPN sử dụng dịch vụ hệ thống FreetonVPNService để quản lý WireGuard an toàn mà không hỏi quyền quản trị mỗi lần kết nối.\n\nDịch vụ hiện chưa chạy hoặc chưa được cài đặt. Bấm nút bên dưới để cấp quyền UAC một lần và tự động cài đặt/khởi động lại dịch vụ.",
            )
            .size(11.5)
            .color(pal.on_surface_variant),
        );
    }

    match &state.service_repair_phase {
        ServiceRepairPhase::Idle => {}
        ServiceRepairPhase::LaunchingAndWaiting => {
            ctx.request_repaint_after(Duration::from_millis(200));
            ui.add_space(8.0);
            m3_surface_card(
                ui,
                pal.primary_container,
                14,
                Margin::same(10),
                |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(
                        RichText::new(
                            "Đang khởi chạy FreetonVPNService.exe --install và chờ dịch vụ phản hồi...",
                        )
                        .size(11.0)
                        .color(pal.on_primary_container),
                    );
                },
            );
        }
        ServiceRepairPhase::Succeeded => {}
        ServiceRepairPhase::Failed(err) => {
            ui.add_space(8.0);
            m3_surface_card(ui, pal.error_container, 14, Margin::same(10), |ui| {
                ui.set_width(ui.available_width());
                ui.label(
                    RichText::new(format!("Lỗi: {err}"))
                        .size(11.0)
                        .color(pal.on_error_container),
                );
            });
        }
    }

    if state.client_config.debug_mode {
        let diag = state
            .service_repair_detail
            .as_deref()
            .or(match &state.service_health {
                ServiceHealthStatus::Unavailable(detail) => Some(detail.as_str()),
                _ => None,
            })
            .or_else(|| state.error_modal.as_ref().map(|e| e.detail.as_str()))
            .unwrap_or("");
        if !diag.is_empty() {
            ui.add_space(8.0);
            m3_surface_card(ui, pal.surface_container, 14, Margin::same(10), |ui| {
                ui.set_width(ui.available_width());
                ui.label(
                    RichText::new(format!("[DEBUG]\n{diag}"))
                        .size(10.0)
                        .monospace()
                        .color(pal.on_surface_variant),
                );
            });
        }
    }

    ui.add_space(14.0);
    let busy = state.service_repair_phase == ServiceRepairPhase::LaunchingAndWaiting;
    ui.horizontal(|ui| {
        let total_w = ui.available_width();
        if busy {
            let _ = m3_disabled_button(ui, "Đang sửa dịch vụ...", Some(total_w), 36.0);
        } else if is_healthy {
            let gap = 8.0;
            ui.spacing_mut().item_spacing.x = gap;
            let half_w = ((total_w - gap) * 0.5).max(100.0);
            if m3_tonal_button(
                ui,
                None,
                "Đóng",
                Some(half_w),
                36.0,
                pal.surface_container_highest,
                pal.on_surface,
                pal.on_surface,
                anim_on,
            )
            .clicked()
            {
                state.close_dialog();
            }
            if m3_tonal_button(
                ui,
                Some(M3Icon::Check),
                "Xong",
                Some(half_w),
                36.0,
                pal.primary,
                pal.on_primary,
                pal.on_primary,
                anim_on,
            )
            .clicked()
            {
                state.close_dialog();
            }
        } else {
            let gap = 6.0;
            ui.spacing_mut().item_spacing.x = gap;
            let close_w = 70.0;
            let recheck_w = ((total_w - close_w - gap * 2.0) * 0.375).round().max(84.0);
            let repair_w = (total_w - close_w - recheck_w - gap * 2.0).max(136.0);
            if m3_tonal_button(
                ui,
                None,
                "Đóng",
                Some(close_w),
                36.0,
                pal.surface_container_highest,
                pal.on_surface,
                pal.on_surface,
                anim_on,
            )
            .clicked()
            {
                state.close_dialog();
            }
            if m3_tonal_button(
                ui,
                Some(M3Icon::Refresh),
                "Kiểm tra",
                Some(recheck_w),
                36.0,
                pal.secondary_container,
                pal.on_secondary_container,
                pal.primary,
                anim_on,
            )
            .clicked()
            {
                state.request_status_refresh();
            }
            if m3_tonal_button(
                ui,
                Some(M3Icon::Wrench),
                "Sửa dịch vụ (UAC)",
                Some(repair_w),
                36.0,
                pal.primary,
                pal.on_primary,
                pal.on_primary,
                anim_on,
            )
            .clicked()
            {
                state.start_service_repair();
            }
        }
    });
}

fn render_error_detail_dialog(ui: &mut Ui, state: &mut AppState, pal: &M3Palette) {
    let anim_on = state.client_config.animations_enabled;
    let (title, friendly, detail) = if let Some(err) = &state.error_modal {
        (
            err.title.clone(),
            err.friendly_msg.clone(),
            err.detail.clone(),
        )
    } else {
        (
            "Thông báo".to_owned(),
            "Đã xảy ra sự cố.".to_owned(),
            String::new(),
        )
    };

    let display_title = if state.client_config.debug_mode {
        format!("{title} [Debug Mode]")
    } else {
        title
    };

    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        let (ic_rect, _) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::hover());
        paint_m3_icon(
            ui.painter(),
            ic_rect.center(),
            16.0,
            M3Icon::Warning,
            pal.error,
            0.0,
        );
        ui.label(crate::ui::semibold_text(
            ui.ctx(),
            display_title,
            15.0,
            pal.error,
        ));
    });
    ui.add_space(8.0);
    ui.label(RichText::new(&friendly).size(12.0).color(pal.on_surface));

    if state.client_config.debug_mode && !detail.is_empty() && detail != friendly {
        ui.add_space(10.0);
        ui.label(
            RichText::new("CHI TIẾT KỸ THUẬT (DEBUG)")
                .size(10.0)
                .strong()
                .color(pal.warning),
        );
        ui.add_space(4.0);
        m3_surface_card(ui, pal.surface_container, 14, Margin::same(10), |ui| {
            ui.set_width(ui.available_width());
            ScrollArea::vertical()
                .id_salt("error_detail_scroll")
                .max_height(150.0)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    ui.label(
                        RichText::new(&detail)
                            .size(10.5)
                            .monospace()
                            .color(pal.on_surface_variant),
                    );
                });
        });
    }

    ui.add_space(14.0);
    ui.horizontal(|ui| {
        let gap = 8.0;
        ui.spacing_mut().item_spacing.x = gap;
        let total_w = ui.available_width();
        let show_copy = state.client_config.debug_mode && !detail.is_empty();
        if show_copy {
            let copy_w = ((total_w - gap) * 0.44).round().max(118.0);
            let close_w = (total_w - gap - copy_w).max(100.0);
            if m3_tonal_button(
                ui,
                Some(M3Icon::Copy),
                "Sao chép lỗi",
                Some(copy_w),
                36.0,
                pal.secondary_container,
                pal.on_secondary_container,
                pal.primary,
                anim_on,
            )
            .clicked()
            {
                ui.ctx().copy_text(detail.clone());
                state.info_toast = Some(StatusNotice {
                    text: "Đã sao chép chi tiết lỗi.".to_owned(),
                    level: NoticeLevel::Info,
                });
            }
            if m3_tonal_button(
                ui,
                None,
                "Đóng",
                Some(close_w),
                36.0,
                pal.primary,
                pal.on_primary,
                pal.on_primary,
                anim_on,
            )
            .clicked()
            {
                state.close_dialog();
            }
        } else if m3_tonal_button(
            ui,
            None,
            "Đóng",
            Some(total_w),
            36.0,
            pal.primary,
            pal.on_primary,
            pal.on_primary,
            anim_on,
        )
        .clicked()
        {
            state.close_dialog();
        }
    });
}

fn render_progress_bar(ui: &mut Ui, frac: f32, pal: &M3Palette) {
    let width = ui.available_width().max(40.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 6.0), Sense::hover());
    let p = ui.painter();
    let cr = CornerRadius::same(3);
    p.rect_filled(rect, cr, pal.surface_container_highest);
    let clamped = frac.clamp(0.0, 1.0);
    if clamped > 0.0 {
        let fill_w = (rect.width() * clamped).max(6.0);
        let fill_rect = Rect::from_min_size(rect.min, Vec2::new(fill_w, rect.height()));
        p.rect_filled(fill_rect, cr, pal.primary);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::{
        ActiveDialog, AppState, ServiceHealthStatus, ServiceRepairPhase, UiCommand,
        UpdateDialogPhase, WorkerEvent,
    };
    use freeton_core::storage::ClientConfig;
    use freeton_core::updater::{UpdateAction, UpdateInfo};

    #[test]
    fn test_ten_consecutive_taps_toggle_dev_mode_and_persists() {
        let mut tracker = DevModeTapTracker::default();
        let t0 = Instant::now();

        for i in 0..9 {
            assert!(
                !tracker.register_tap(t0 + Duration::from_millis(i * 150)),
                "must not trigger before 10th tap (tap {})",
                i + 1
            );
        }
        assert!(
            tracker.register_tap(t0 + Duration::from_millis(9 * 150)),
            "10th consecutive tap within window must trigger"
        );
        assert_eq!(tracker.tap_count(), 0);

        // Stale gap resets counter so 9 + delayed 1 does not trigger, then 9 more do.
        for i in 0..9 {
            assert!(!tracker.register_tap(t0 + Duration::from_secs(10) + Duration::from_millis(i * 100)));
        }
        let after_gap = t0 + Duration::from_secs(20);
        assert!(!tracker.register_tap(after_gap));
        assert_eq!(tracker.tap_count(), 1);
        for i in 1..9 {
            assert!(!tracker.register_tap(after_gap + Duration::from_millis(i * 100)));
        }
        assert!(tracker.register_tap(after_gap + Duration::from_millis(9 * 100)));

        // Verify clicking Settings header 10 times in egui UI toggles Dev Mode & persists.
        struct NoopStore;
        impl freeton_core::storage::CredentialStore for NoopStore {
            fn get_password(
                &self,
                _: &str,
                _: &str,
            ) -> Result<Option<String>, freeton_core::storage::StorageError> {
                Ok(None)
            }
            fn set_password(
                &self,
                _: &str,
                _: &str,
                _: &str,
            ) -> Result<(), freeton_core::storage::StorageError> {
                Ok(())
            }
            fn delete_password(
                &self,
                _: &str,
                _: &str,
            ) -> Result<(), freeton_core::storage::StorageError> {
                Ok(())
            }
        }

        let ctx = egui::Context::default();
        let store = NoopStore;
        let mut state = AppState::new(
            true,
            Some("user@proton.me".to_owned()),
            ClientConfig::default(),
            None,
            Vec::new(),
        );
        let _ = state.drain_commands();
        state.open_settings_dialog();

        let mut title_pos = None;
        for _ in 0..2 {
            let raw_input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(
                    egui::Pos2::ZERO,
                    Vec2::new(crate::ui::WINDOW_WIDTH, crate::ui::WINDOW_HEIGHT),
                )),
                ..Default::default()
            };
            let mut out = ctx.run_ui(raw_input, |ui| {
                crate::ui::render_root(ui, &mut state, &store);
            });
            out.textures_delta.clear();
            for clipped in &out.shapes {
                if let egui::epaint::Shape::Text(t) = &clipped.shape {
                    if t.galley.text().contains("Cài Đặt Hệ Thống") {
                        title_pos = Some(t.pos + t.galley.size() * 0.5);
                    }
                }
            }
        }
        let click_pos = title_pos.expect("Settings title position");
        assert!(!state.client_config.debug_mode);

        for tap in 0..10 {
            for pressed in [true, false] {
                let raw_input = egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(
                        egui::Pos2::ZERO,
                        Vec2::new(crate::ui::WINDOW_WIDTH, crate::ui::WINDOW_HEIGHT),
                    )),
                    events: vec![
                        egui::Event::PointerMoved(click_pos),
                        egui::Event::PointerButton {
                            pos: click_pos,
                            button: egui::PointerButton::Primary,
                            pressed,
                            modifiers: egui::Modifiers::NONE,
                        },
                    ],
                    ..Default::default()
                };
                let mut out = ctx.run_ui(raw_input, |ui| {
                    crate::ui::render_root(ui, &mut state, &store);
                });
                out.textures_delta.clear();
            }
            if tap < 9 {
                assert!(
                    !state.client_config.debug_mode,
                    "Dev Mode toggled early at tap {}",
                    tap + 1
                );
            }
        }

        assert!(state.client_config.debug_mode);
        let cmds = state.drain_commands();
        assert!(cmds.iter().any(|c| matches!(
            c,
            UiCommand::SaveClientConfig { config } if config.debug_mode
        )));
    }

    #[test]
    fn test_import_conf_parses_private_key_address_dns_and_sets_static_expiration() {
        let sample_conf = "\u{FEFF}# Proton WireGuard config\r\n\
            [Interface]\r\n\
            PrivateKey = c2FtcGxlLXByaXZhdGUta2V5LTAxMjM0NTY3ODkwMTI=\r\n\
            Address = 10.2.0.9/32\r\n\
            DNS = 10.2.0.1, 9.9.9.9\r\n\
            MTU = 1380\r\n\
            \r\n\
            [Peer]\r\n\
            PublicKey = c2FtcGxlLXB1YmxpYy1rZXktMDEyMzQ1Njc4OTAxMjM=\r\n\
            AllowedIPs = 0.0.0.0/0\r\n\
            Endpoint = 198.51.100.10:51820\r\n";

        let parsed = parse_wireguard_conf(sample_conf).expect("valid wireguard conf");
        assert_eq!(
            parsed.private_key,
            "c2FtcGxlLXByaXZhdGUta2V5LTAxMjM0NTY3ODkwMTI="
        );
        assert_eq!(parsed.address.as_deref(), Some("10.2.0.9/32"));
        assert_eq!(parsed.dns.as_deref(), Some("10.2.0.1, 9.9.9.9"));

        let mut cfg = ClientConfig {
            private_key: "old-key".to_owned(),
            public_key: "old-api-cert-pub".to_owned(),
            expiration: 1_900_000_000,
            ..ClientConfig::default()
        };
        apply_imported_conf(&mut cfg, &parsed);
        assert_eq!(
            cfg.private_key,
            "c2FtcGxlLXByaXZhdGUta2V5LTAxMjM0NTY3ODkwMTI="
        );
        assert!(cfg.public_key.is_empty());
        assert_eq!(cfg.address, "10.2.0.9/32");
        assert_eq!(cfg.dns, "10.2.0.1, 9.9.9.9");
        assert_eq!(cfg.expiration, 0);

        // Missing [Interface], missing PrivateKey, invalid key/CIDR/DNS, or control characters are rejected.
        assert!(parse_wireguard_conf(
            "PrivateKey = c2FtcGxlLXByaXZhdGUta2V5LTAxMjM0NTY3ODkwMTI=\n"
        )
        .is_err());
        assert!(parse_wireguard_conf("[Interface]\nAddress = 10.2.0.2/32\n").is_err());
        assert!(parse_wireguard_conf("[Interface]\nPrivateKey = not-base64-32-bytes\n").is_err());
        assert!(parse_wireguard_conf(
            "[Interface]\nPrivateKey = c2FtcGxlLXByaXZhdGUta2V5LTAxMjM0NTY3ODkwMTI=\nAddress = 10.2.0.2/99\n"
        )
        .is_err());
        assert!(parse_wireguard_conf(
            "[Interface]\nPrivateKey = c2FtcGxlLXByaXZhdGUta2V5LTAxMjM0NTY3ODkwMTI=\nDNS = bad-dns\n"
        )
        .is_err());
        assert!(parse_wireguard_conf("[Interface]\nPrivateKey = abc\nDNS = 1.1.1.1\n\0").is_err());
    }

    #[test]
    fn test_validate_https_browser_url_rejects_non_https_schemes() {
        assert!(
            validate_https_browser_url("https://github.com/datpusheen/FreetonVPN/releases").is_ok()
        );
        assert!(validate_https_browser_url("HTTPS://account.protonvpn.com/signup").is_ok());
        assert!(validate_https_browser_url("http://github.com/datpusheen/FreetonVPN").is_err());
        assert!(validate_https_browser_url("file:///C:/Windows/System32/calc.exe").is_err());
        assert!(validate_https_browser_url("javascript:alert(1)").is_err());
        assert!(validate_https_browser_url("").is_err());
        assert!(validate_https_browser_url("https://github.com/\nfoo").is_err());
    }

    #[test]
    fn test_settings_save_persists_config_and_startup_and_cancel_discards_draft() {
        let valid_priv = "c2FtcGxlLXByaXZhdGUta2V5LTAxMjM0NTY3ODkwMTI=".to_owned();
        let initial = ClientConfig {
            private_key: valid_priv.clone(),
            public_key: "initial-pub".to_owned(),
            expiration: 1_900_000_000,
            ..ClientConfig::default()
        };
        let mut state = AppState::new(
            true,
            Some("u@proton.me".to_owned()),
            initial,
            None,
            Vec::new(),
        );
        let _ = state.drain_commands();

        state.open_settings_dialog();
        assert_eq!(state.active_dialog, ActiveDialog::Settings);
        state.settings_draft.animations_enabled = false;
        state.settings_draft.auto_check_update = false;
        state.settings_draft.startup_enabled = true;
        state.settings_draft.dns = "1.1.1.1".to_owned();
        state.settings_draft.port = "51821".to_owned();

        // Closing discards draft without emitting SaveClientConfig.
        state.close_dialog();
        assert_eq!(state.active_dialog, ActiveDialog::None);
        assert!(state.client_config.animations_enabled);
        assert!(!state
            .drain_commands()
            .iter()
            .any(|c| matches!(c, UiCommand::SaveClientConfig { .. })));

        // Re-open, edit, and save -> persists and closes.
        state.open_settings_dialog();
        state.settings_draft.animations_enabled = false;
        state.settings_draft.auto_check_update = false;
        state.settings_draft.startup_enabled = true;
        state.settings_draft.dns = "9.9.9.9".to_owned();
        state.settings_draft.port = "443".to_owned();
        state.save_settings_dialog();

        assert_eq!(state.active_dialog, ActiveDialog::None);
        assert!(!state.client_config.animations_enabled);
        assert!(!state.client_config.auto_check_update);
        assert!(state.startup_enabled);
        assert_eq!(state.client_config.private_key, valid_priv);
        assert_eq!(state.client_config.dns, "9.9.9.9");
        assert_eq!(state.client_config.port, "443");
        assert_eq!(state.client_config.expiration, 1_900_000_000);

        let cmds = state.drain_commands();
        assert!(cmds.iter().any(
            |c| matches!(c, UiCommand::SaveClientConfig { config } if config.dns == "9.9.9.9")
        ));
        assert!(cmds
            .iter()
            .any(|c| matches!(c, UiCommand::SetStartupEnabled { enabled: true })));
    }

    #[test]
    fn test_settings_save_validates_inputs_and_clears_empty_private_key() {
        let valid_priv = "c2FtcGxlLXByaXZhdGUta2V5LTAxMjM0NTY3ODkwMTI=".to_owned();
        let initial = ClientConfig {
            private_key: valid_priv.clone(),
            public_key: "existing-pub".to_owned(),
            expiration: 1_900_000_000,
            ..ClientConfig::default()
        };
        let mut state = AppState::new(
            true,
            Some("u@proton.me".to_owned()),
            initial,
            None,
            Vec::new(),
        );
        let _ = state.drain_commands();

        // 1. Invalid Private Key keeps Settings open without persisting.
        state.open_settings_dialog();
        let _ = state.drain_commands();
        state.settings_draft.private_key = "not-a-32-byte-wireguard-key".to_owned();
        state.save_settings_dialog();
        assert_eq!(state.active_dialog, ActiveDialog::Settings);
        assert_eq!(state.client_config.private_key, valid_priv);
        assert!(state.settings_status_msg.is_some());
        assert!(state.drain_commands().is_empty());

        // 2. Invalid DNS keeps Settings open without persisting.
        state.settings_draft.private_key = valid_priv.clone();
        state.settings_draft.dns = "bad-dns-host".to_owned();
        state.save_settings_dialog();
        assert_eq!(state.active_dialog, ActiveDialog::Settings);
        assert_eq!(state.client_config.dns, "10.2.0.1, 1.1.1.1");
        assert!(state.drain_commands().is_empty());

        // 3. Invalid Port (0 or > 65535 or non-numeric) keeps Settings open without persisting.
        for bad_port in ["0", "65536", "abc", ""] {
            state.settings_draft.dns = "1.1.1.1".to_owned();
            state.settings_draft.port = bad_port.to_owned();
            state.save_settings_dialog();
            assert_eq!(
                state.active_dialog,
                ActiveDialog::Settings,
                "port {bad_port:?} must be rejected"
            );
            assert_eq!(state.client_config.port, "51820");
            assert!(state.drain_commands().is_empty());
        }

        // 4. Clearing private_key (empty) clears private_key, public_key, and sets expiration = 0.
        state.settings_draft.private_key = "   ".to_owned();
        state.settings_draft.dns = "1.1.1.1, 9.9.9.9".to_owned();
        state.settings_draft.port = "51820".to_owned();
        state.save_settings_dialog();
        assert_eq!(state.active_dialog, ActiveDialog::None);
        assert!(state.client_config.private_key.is_empty());
        assert!(state.client_config.public_key.is_empty());
        assert_eq!(state.client_config.expiration, 0);
        assert_eq!(state.client_config.dns, "1.1.1.1, 9.9.9.9");
        assert!(state.drain_commands().iter().any(
            |c| matches!(c, UiCommand::SaveClientConfig { config } if config.private_key.is_empty() && config.expiration == 0)
        ));
    }

    #[test]
    fn test_settings_save_validates_and_persists_lan_bypass_and_excluded_ips() {
        let mut state = AppState::new(
            true,
            Some("u@proton.me".to_owned()),
            ClientConfig::default(),
            None,
            Vec::new(),
        );
        state.open_settings_dialog();
        let _ = state.drain_commands();

        for bad_excl in ["0.0.0.0/0", "not-an-ip", "2001:db8::/32"] {
            state.settings_draft.excluded_ips = bad_excl.to_owned();
            state.save_settings_dialog();
            assert_eq!(
                state.active_dialog,
                ActiveDialog::Settings,
                "invalid excluded IP {bad_excl:?} must keep Settings open"
            );
            assert!(state.client_config.excluded_ips.is_empty());
            assert!(state.settings_status_msg.is_some());
            assert!(state.drain_commands().is_empty());
        }

        state.tunnel_running = true;
        state.settings_draft.allow_lan_access = true;
        state.settings_draft.excluded_ips = "192.168.1.50, 100.64.0.0/10".to_owned();
        state.save_settings_dialog();

        assert_eq!(state.active_dialog, ActiveDialog::None);
        assert!(state.client_config.allow_lan_access);
        assert_eq!(
            state.client_config.excluded_ips,
            "192.168.1.50/32, 100.64.0.0/10"
        );
        let toast_text = state
            .info_toast
            .as_ref()
            .map(|t| t.text.as_str())
            .unwrap_or("");
        assert!(
            toast_text.contains("kết nối lại"),
            "active tunnel save should prompt user to reconnect: {toast_text}"
        );
        assert!(state.drain_commands().iter().any(|c| matches!(
            c,
            UiCommand::SaveClientConfig { config }
                if config.allow_lan_access && config.excluded_ips == "192.168.1.50/32, 100.64.0.0/10"
        )));
    }

    #[test]
    fn test_update_download_launch_vs_browser_fallback_and_mandatory_guards() {
        let mut info = UpdateInfo {
            version: "3.1.0".to_owned(),
            release_date: "2026-12-01".to_owned(),
            title: "Freeton VPN v3.1.0".to_owned(),
            changelog: vec!["Fix bug".to_owned()],
            download_url: "https://github.com/datpusheen/FreetonVPN/releases/download/v3.1.0/FreetonVPN-Setup-x64.exe".to_owned(),
            file_size_bytes: 12_345_678,
            sha256: "a".repeat(64),
            mandatory: true,
            min_supported_version: "3.0.0".to_owned(),
        };

        let mut state = AppState::new(false, None, ClientConfig::default(), None, Vec::new());
        let _ = state.drain_commands();

        state.apply_event(WorkerEvent::UpdateAvailable { info: info.clone() });
        assert_eq!(state.active_dialog, ActiveDialog::Update);

        // Mandatory update cannot be dismissed directly.
        state.close_dialog();
        assert_eq!(state.active_dialog, ActiveDialog::Update);

        // Start download -> LaunchingVerifiedInstaller launches elevated, exits ONLY on Ok(()).
        state.start_update_download();
        let gen = state.update_generation;
        assert!(matches!(
            state.update_phase,
            UpdateDialogPhase::Downloading { .. }
        ));
        assert!(state.drain_commands().iter().any(
            |c| matches!(c, UiCommand::StartUpdateDownload { generation, .. } if *generation == gen)
        ));

        // Mid-download close is blocked even if non-mandatory; explicit cancel must be used.
        state.available_update.as_mut().unwrap().mandatory = false;
        state.close_dialog();
        assert_eq!(state.active_dialog, ActiveDialog::Update);

        let installer_path = PathBuf::from(r"C:\Temp\FreetonVPN-Setup-x64.exe");
        state.apply_event(WorkerEvent::UpdateDownloadFinished {
            generation: gen,
            action: Ok(UpdateAction::LaunchVerifiedInstaller(
                installer_path.clone(),
            )),
        });
        assert_eq!(state.update_phase, UpdateDialogPhase::LaunchingInstaller);
        assert!(!state.closing);
        assert!(state.drain_commands().iter().any(
            |c| matches!(c, UiCommand::LaunchUpdateInstaller { path } if path == &installer_path)
        ));

        // Failed / UAC-cancelled launch must NOT shut down tunnel or exit app.
        state.apply_event(WorkerEvent::UpdateInstallerLaunched {
            result: Err("UAC cancelled".to_owned()),
        });
        assert!(!state.closing);
        assert!(matches!(state.update_phase, UpdateDialogPhase::Failed(_)));
        assert!(state.drain_commands().is_empty());

        // Successful launch triggers clean tunnel shutdown & exit.
        state.apply_event(WorkerEvent::UpdateInstallerLaunched { result: Ok(()) });
        assert!(state.closing);
        assert!(state
            .drain_commands()
            .iter()
            .any(|c| matches!(c, UiCommand::ShutdownOnExit)));

        // Browser fallback: valid HTTPS opens; non-HTTPS rejected.
        info.mandatory = false;
        info.sha256.clear();
        let mut state2 = AppState::new(false, None, ClientConfig::default(), None, Vec::new());
        let _ = state2.drain_commands();
        state2.apply_event(WorkerEvent::UpdateAvailable { info });
        state2.start_update_download();
        let gen2 = state2.update_generation;
        let _ = state2.drain_commands();

        state2.apply_event(WorkerEvent::UpdateDownloadFinished {
            generation: gen2,
            action: Ok(UpdateAction::OpenReleasePageInBrowser(
                "http://insecure.example.com/release".to_owned(),
            )),
        });
        assert!(matches!(state2.update_phase, UpdateDialogPhase::Failed(_)));
        assert!(state2.drain_commands().is_empty());

        state2.start_update_download();
        let gen3 = state2.update_generation;
        let _ = state2.drain_commands();
        state2.apply_event(WorkerEvent::UpdateDownloadFinished {
            generation: gen3,
            action: Ok(UpdateAction::OpenReleasePageInBrowser(
                "https://github.com/datpusheen/FreetonVPN/releases/tag/v3.1.0".to_owned(),
            )),
        });
        assert!(matches!(
            state2.update_phase,
            UpdateDialogPhase::BrowserOpened(_)
        ));
        assert!(state2.drain_commands().iter().any(
            |c| matches!(c, UiCommand::OpenExternalUrl { url } if url.starts_with("https://"))
        ));

        // Explicit cancel mid-download sends CancelUpdateDownload and bumps generation.
        state2.start_update_download();
        let gen4 = state2.update_generation;
        let _ = state2.drain_commands();
        state2.cancel_update_download();
        assert_ne!(state2.update_generation, gen4);
        assert_eq!(state2.active_dialog, ActiveDialog::None);
        assert!(state2.drain_commands().iter().any(
            |c| matches!(c, UiCommand::CancelUpdateDownload { generation } if *generation == gen4)
        ));
    }

    #[test]
    fn test_service_repair_state_transitions_and_sibling_path() {
        let exe =
            sibling_service_exe_path(Path::new(r"C:\Program Files\FreetonVPN\FreetonVPN.exe"))
                .expect("sibling exe path");
        assert_eq!(
            exe,
            PathBuf::from(r"C:\Program Files\FreetonVPN\FreetonVPNService.exe")
        );
        assert!(sibling_service_exe_path(Path::new("FreetonVPN.exe")).is_none());

        let mut state = AppState::new(
            true,
            Some("u@proton.me".to_owned()),
            ClientConfig::default(),
            None,
            Vec::new(),
        );
        let _ = state.drain_commands();

        state.connection_generation = 1;
        state.apply_event(WorkerEvent::ConnectFailed {
            generation: 1,
            message: "Service unavailable".to_owned(),
            detail: "ERROR_FILE_NOT_FOUND".to_owned(),
            service_unavailable: true,
        });
        assert_eq!(state.active_dialog, ActiveDialog::ServiceRepair);
        assert!(matches!(
            state.service_health,
            ServiceHealthStatus::Unavailable(_)
        ));
        assert_eq!(state.service_repair_phase, ServiceRepairPhase::Idle);
        let _ = state.drain_commands();

        state.start_service_repair();
        assert_eq!(
            state.service_repair_phase,
            ServiceRepairPhase::LaunchingAndWaiting
        );
        assert!(state
            .drain_commands()
            .iter()
            .any(|c| matches!(c, UiCommand::RepairService)));

        // Duplicate clicks while repair is running are ignored.
        state.start_service_repair();
        assert!(state.drain_commands().is_empty());

        // Closing via Escape/close_dialog or reopening while LaunchingAndWaiting cannot cancel/reset state.
        state.close_dialog();
        assert_eq!(state.active_dialog, ActiveDialog::ServiceRepair);
        assert_eq!(
            state.service_repair_phase,
            ServiceRepairPhase::LaunchingAndWaiting
        );
        state.open_service_repair_dialog();
        assert_eq!(state.active_dialog, ActiveDialog::ServiceRepair);
        assert_eq!(
            state.service_repair_phase,
            ServiceRepairPhase::LaunchingAndWaiting
        );

        let escape_ctx = egui::Context::default();
        let escape_input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(
                egui::Pos2::ZERO,
                Vec2::new(crate::ui::WINDOW_WIDTH, crate::ui::WINDOW_HEIGHT),
            )),
            events: vec![egui::Event::Key {
                key: Key::Escape,
                physical_key: Some(Key::Escape),
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }],
            ..Default::default()
        };
        struct DummyStore;
        impl CredentialStore for DummyStore {
            fn get_password(
                &self,
                _: &str,
                _: &str,
            ) -> Result<Option<String>, freeton_core::storage::StorageError> {
                Ok(None)
            }
            fn set_password(
                &self,
                _: &str,
                _: &str,
                _: &str,
            ) -> Result<(), freeton_core::storage::StorageError> {
                Ok(())
            }
            fn delete_password(
                &self,
                _: &str,
                _: &str,
            ) -> Result<(), freeton_core::storage::StorageError> {
                Ok(())
            }
        }
        let mut out = escape_ctx.run_ui(escape_input, |ui| {
            crate::ui::render_root(ui, &mut state, &DummyStore);
        });
        out.textures_delta.clear();
        assert_eq!(state.active_dialog, ActiveDialog::ServiceRepair);
        assert_eq!(
            state.service_repair_phase,
            ServiceRepairPhase::LaunchingAndWaiting
        );

        state.apply_event(WorkerEvent::ServiceRepairFailed {
            message: "UAC denied".to_owned(),
            detail: "code 5".to_owned(),
        });
        assert!(matches!(
            state.service_repair_phase,
            ServiceRepairPhase::Failed(_)
        ));

        state.start_service_repair();
        let _ = state.drain_commands();
        state.apply_event(WorkerEvent::ServiceRepairSucceeded);
        assert_eq!(state.service_repair_phase, ServiceRepairPhase::Succeeded);
        assert_eq!(state.service_health, ServiceHealthStatus::Healthy);
    }

    #[test]
    fn test_formatting_helpers_and_error_detail_returns_to_settings() {
        assert_eq!(format_byte_size(0), "");
        assert_eq!(format_byte_size(512), "1 KB");
        assert_eq!(format_byte_size(2 * 1024 * 1024), "2.0 MB");

        assert_eq!(format_unix_timestamp_local(0), "Vĩnh viễn / Tĩnh");
        let ts = format_unix_timestamp_local(1_700_000_000);
        assert_eq!(ts.len(), 16);
        assert!(ts.contains('/'));
        assert!(ts.contains(':'));

        let mut state = AppState::new(
            true,
            Some("u@proton.me".to_owned()),
            ClientConfig::default(),
            None,
            Vec::new(),
        );
        state.open_settings_dialog();
        state.apply_event(WorkerEvent::ConfImportError {
            title: "Lỗi Nạp File .conf".to_owned(),
            friendly_msg: "File không hợp lệ".to_owned(),
            detail: "Missing PrivateKey".to_owned(),
        });
        assert_eq!(state.active_dialog, ActiveDialog::ErrorDetail);
        state.close_dialog();
        assert_eq!(state.active_dialog, ActiveDialog::Settings);
    }

    #[test]
    fn test_all_dialogs_render_cleanly_inside_flyout_bounds() {
        use freeton_core::storage::StorageError;

        struct NoopStore;
        impl CredentialStore for NoopStore {
            fn get_password(&self, _: &str, _: &str) -> Result<Option<String>, StorageError> {
                Ok(None)
            }
            fn set_password(&self, _: &str, _: &str, _: &str) -> Result<(), StorageError> {
                Ok(())
            }
            fn delete_password(&self, _: &str, _: &str) -> Result<(), StorageError> {
                Ok(())
            }
        }

        let ctx = egui::Context::default();
        let store = NoopStore;
        let mut state = AppState::new(
            true,
            Some("user@proton.me".to_owned()),
            ClientConfig {
                debug_mode: true,
                ..ClientConfig::default()
            },
            None,
            Vec::new(),
        );
        state.available_update = Some(UpdateInfo {
            version: "3.1.0".to_owned(),
            release_date: "2026-12-01".to_owned(),
            title: "Freeton VPN v3.1.0".to_owned(),
            changelog: vec!["Tối ưu hiệu năng".to_owned(), "Sửa lỗi".to_owned()],
            download_url: "https://github.com/datpusheen/FreetonVPN/releases/download/v3.1.0/FreetonVPN-Setup-x64.exe".to_owned(),
            file_size_bytes: 10_485_760,
            sha256: "a".repeat(64),
            mandatory: false,
            min_supported_version: "3.0.0".to_owned(),
        });
        state.error_modal = Some(crate::state::AppErrorInfo {
            title: "Lỗi thử nghiệm".to_owned(),
            friendly_msg: "Thông báo thân thiện".to_owned(),
            detail: "Stack trace detail line".to_owned(),
        });

        for dialog in [
            ActiveDialog::Accounts,
            ActiveDialog::Settings,
            ActiveDialog::About,
            ActiveDialog::Update,
            ActiveDialog::ServiceRepair,
            ActiveDialog::ErrorDetail,
            ActiveDialog::LogoutConfirm,
        ] {
            if dialog == ActiveDialog::Settings {
                state.open_settings_dialog();
            } else {
                state.active_dialog = dialog;
            }
            for _ in 0..2 {
                let raw_input = egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(
                        egui::Pos2::ZERO,
                        Vec2::new(crate::ui::WINDOW_WIDTH, crate::ui::WINDOW_HEIGHT),
                    )),
                    ..Default::default()
                };
                let mut out = ctx.run_ui(raw_input, |ui| {
                    crate::ui::render_root(ui, &mut state, &store);
                });
                out.textures_delta.clear();
            }
            let card_rect = ctx
                .memory(|m| m.area_rect(egui::Id::unique("dialog_card")))
                .expect("dialog_card rect");
            assert!(
                card_rect.min.x >= 0.0
                    && card_rect.min.y >= 0.0
                    && card_rect.max.x <= crate::ui::WINDOW_WIDTH
                    && card_rect.max.y <= crate::ui::WINDOW_HEIGHT,
                "dialog {dialog:?} overflowed flyout bounds: {card_rect:?}"
            );
        }

        // Also cover non-healthy ServiceRepair 3-button bottom row inside a fresh context.
        state.service_health = ServiceHealthStatus::Unavailable("pipe missing".to_owned());
        state.service_repair_phase = ServiceRepairPhase::Idle;
        state.active_dialog = ActiveDialog::ServiceRepair;
        for _ in 0..2 {
            let raw_input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(
                    egui::Pos2::ZERO,
                    Vec2::new(crate::ui::WINDOW_WIDTH, crate::ui::WINDOW_HEIGHT),
                )),
                ..Default::default()
            };
            let mut out = ctx.run_ui(raw_input, |ui| {
                crate::ui::render_root(ui, &mut state, &store);
            });
            out.textures_delta.clear();
        }
        let repair_rect = ctx
            .memory(|m| m.area_rect(egui::Id::unique("dialog_card")))
            .expect("non-healthy ServiceRepair card rect");
        assert!(
            repair_rect.min.x >= 0.0
                && repair_rect.min.y >= 0.0
                && repair_rect.max.x <= crate::ui::WINDOW_WIDTH
                && repair_rect.max.y <= crate::ui::WINDOW_HEIGHT
                && repair_rect.width() <= 356.0,
            "non-healthy ServiceRepair overflowed card bounds: {repair_rect:?}"
        );

        // Verify all 4 Material 3 theme presets render every dialog cleanly inside 390x610.
        for mode in [
            UiThemeMode::Teal,
            UiThemeMode::Purple,
            UiThemeMode::Oled,
            UiThemeMode::System,
        ] {
            state.client_config.ui_theme = mode;
            state.settings_draft.ui_theme = mode;
            for dialog in [
                ActiveDialog::Settings,
                ActiveDialog::About,
                ActiveDialog::Update,
                ActiveDialog::ServiceRepair,
                ActiveDialog::ErrorDetail,
                ActiveDialog::LogoutConfirm,
            ] {
                state.active_dialog = dialog;
                for _ in 0..2 {
                    let mut out = ctx.run_ui(
                        egui::RawInput {
                            screen_rect: Some(Rect::from_min_size(
                                egui::Pos2::ZERO,
                                Vec2::new(crate::ui::WINDOW_WIDTH, crate::ui::WINDOW_HEIGHT),
                            )),
                            ..Default::default()
                        },
                        |ui| {
                            crate::ui::render_root(ui, &mut state, &store);
                        },
                    );
                    out.textures_delta.clear();
                }
                let r = ctx
                    .memory(|m| m.area_rect(egui::Id::unique("dialog_card")))
                    .expect("themed dialog_card rect");
                assert!(
                    r.max.x <= crate::ui::WINDOW_WIDTH && r.max.y <= crate::ui::WINDOW_HEIGHT,
                    "dialog {dialog:?} in theme {mode:?} overflowed bounds: {r:?}"
                );
            }
        }
    }

    #[test]
    fn test_settings_shows_update_manifest_url_only_in_dev_mode() {
        use freeton_core::storage::{CredentialStore, StorageError};

        struct NoopStore;
        impl CredentialStore for NoopStore {
            fn get_password(&self, _: &str, _: &str) -> Result<Option<String>, StorageError> {
                Ok(None)
            }
            fn set_password(&self, _: &str, _: &str, _: &str) -> Result<(), StorageError> {
                Ok(())
            }
            fn delete_password(&self, _: &str, _: &str) -> Result<(), StorageError> {
                Ok(())
            }
        }

        fn collect_dialog_text(debug_mode: bool) -> String {
            let ctx = egui::Context::default();
            let store = NoopStore;
            let mut state = AppState::new(
                true,
                Some("user@proton.me".to_owned()),
                ClientConfig {
                    debug_mode,
                    ..ClientConfig::default()
                },
                None,
                Vec::new(),
            );
            state.open_settings_dialog();
            let mut last_out = None;
            for _ in 0..2 {
                let raw_input = egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(
                        egui::Pos2::ZERO,
                        Vec2::new(crate::ui::WINDOW_WIDTH, crate::ui::WINDOW_HEIGHT),
                    )),
                    ..Default::default()
                };
                let mut out = ctx.run_ui(raw_input, |ui| {
                    crate::ui::render_root(ui, &mut state, &store);
                });
                out.textures_delta.clear();
                last_out = Some(out);
            }
            let out = last_out.expect("frame output");
            let mut text = String::new();
            for clipped in &out.shapes {
                if let egui::epaint::Shape::Text(t) = &clipped.shape {
                    text.push_str(t.galley.text());
                    text.push('\n');
                }
            }
            text
        }

        let normal_text = collect_dialog_text(false);
        assert!(
            !normal_text.contains("UPDATE MANIFEST URL"),
            "Standard Settings must hide Update Manifest URL: {normal_text}"
        );
        assert!(
            !normal_text.contains("Log Realtime (CLI)"),
            "Standard Settings must hide Realtime CLI log button: {normal_text}"
        );
        let dev_text = collect_dialog_text(true);
        assert!(
            dev_text.contains("UPDATE MANIFEST URL"),
            "Dev Mode Settings must show Update Manifest URL: {dev_text}"
        );
        assert!(
            dev_text.contains("Log Realtime (CLI)"),
            "Dev Mode Settings must show Realtime CLI log button: {dev_text}"
        );
        assert!(
            dev_text.contains("Mở thư mục Log"),
            "Dev Mode Settings must show Open Log Folder button: {dev_text}"
        );
    }

    #[test]
    fn test_update_dialog_renders_structured_changelog_without_markdown_noise() {
        use freeton_core::storage::{CredentialStore, StorageError};

        struct NoopStore;
        impl CredentialStore for NoopStore {
            fn get_password(&self, _: &str, _: &str) -> Result<Option<String>, StorageError> {
                Ok(None)
            }
            fn set_password(&self, _: &str, _: &str, _: &str) -> Result<(), StorageError> {
                Ok(())
            }
            fn delete_password(&self, _: &str, _: &str) -> Result<(), StorageError> {
                Ok(())
            }
        }

        let ctx = egui::Context::default();
        let store = NoopStore;
        let mut state = AppState::new(true, Some("user@proton.me".to_owned()), ClientConfig::default(), None, Vec::new());
        state.available_update = Some(UpdateInfo {
            version: "3.0.1".to_owned(),
            release_date: "2026-11-26".to_owned(),
            title: "FreetonVPN v3.0.1".to_owned(),
            changelog: vec![
                "▸ Kéo thả cửa sổ mượt mà hơn".to_owned(),
                "Chuyển cơ chế kéo sang Win32 trực tiếp (GetCursorPos + SetCapture).".to_owned(),
                "Đồng bộ UI: Căn giữa các biểu tượng.".to_owned(),
            ],
            download_url: "https://github.com/datpusheen/FreetonVPN/releases/download/v3.0.1/FreetonVPN-Setup-x64.exe".to_owned(),
            file_size_bytes: 8_445_772,
            sha256: "a".repeat(64),
            mandatory: false,
            min_supported_version: "3.0.0".to_owned(),
        });
        state.active_dialog = ActiveDialog::Update;

        let mut last_out = None;
        for _ in 0..2 {
            let raw_input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(
                    egui::Pos2::ZERO,
                    Vec2::new(crate::ui::WINDOW_WIDTH, crate::ui::WINDOW_HEIGHT),
                )),
                ..Default::default()
            };
            let mut out = ctx.run_ui(raw_input, |ui| {
                crate::ui::render_root(ui, &mut state, &store);
            });
            out.textures_delta.clear();
            last_out = Some(out);
        }

        let card_rect = ctx
            .memory(|m| m.area_rect(egui::Id::unique("dialog_card")))
            .expect("Update dialog_card rect");
        assert!(
            card_rect.min.x >= 0.0
                && card_rect.min.y >= 0.0
                && card_rect.max.x <= crate::ui::WINDOW_WIDTH
                && card_rect.max.y <= crate::ui::WINDOW_HEIGHT
                && card_rect.width() <= 356.0,
            "Update dialog overflowed flyout bounds: {card_rect:?}"
        );

        let out = last_out.expect("frame output");
        let mut rendered = String::new();
        for clipped in &out.shapes {
            if let egui::epaint::Shape::Text(t) = &clipped.shape {
                rendered.push_str(t.galley.text());
                rendered.push('\n');
            }
        }
        assert!(
            rendered.contains("Kéo thả cửa sổ mượt mà hơn"),
            "missing structured header in rendered UpdateDialog:\n{rendered}"
        );
        assert!(
            rendered.contains("Đồng bộ UI: Căn giữa các biểu tượng."),
            "missing bullet text in rendered UpdateDialog:\n{rendered}"
        );
        assert!(
            !rendered.contains("• #") && !rendered.contains("• ▸"),
            "rendered UpdateDialog must not show raw `• #` or `• ▸` prefixes:\n{rendered}"
        );
    }

    #[test]
    fn test_settings_theme_picker_live_preview_cancel_revert_and_save_persist() {
        use freeton_core::storage::{CredentialStore, StorageError};
        use std::sync::Mutex;

        struct MemStore {
            saved_json: Mutex<Option<String>>,
        }
        impl CredentialStore for MemStore {
            fn get_password(&self, _: &str, account: &str) -> Result<Option<String>, StorageError> {
                if account == freeton_core::storage::KEYRING_ACCOUNT_WG_CONFIG {
                    Ok(self.saved_json.lock().unwrap().clone())
                } else {
                    Ok(None)
                }
            }
            fn set_password(&self, _: &str, account: &str, value: &str) -> Result<(), StorageError> {
                if account == freeton_core::storage::KEYRING_ACCOUNT_WG_CONFIG {
                    *self.saved_json.lock().unwrap() = Some(value.to_owned());
                }
                Ok(())
            }
            fn delete_password(&self, _: &str, _: &str) -> Result<(), StorageError> {
                Ok(())
            }
        }

        let store = MemStore {
            saved_json: Mutex::new(None),
        };
        let ctx = egui::Context::default();
        let mut state = AppState::new(
            true,
            Some("user@proton.me".to_owned()),
            ClientConfig::default(),
            None,
            Vec::new(),
        );
        state.window_visible = true;
        assert_eq!(state.effective_ui_theme(), UiThemeMode::Teal);

        state.open_settings_dialog();
        state.settings_draft.ui_theme = UiThemeMode::Purple;
        assert_eq!(state.effective_ui_theme(), UiThemeMode::Purple);

        // Cancel reverts live preview to persisted Teal
        state.close_dialog();
        assert_eq!(state.effective_ui_theme(), UiThemeMode::Teal);

        // Render Settings (advance time so dialog enter animation opens), click "OLED" chip, then Save
        state.open_settings_dialog();
        let make_input = |time: f64, events: Vec<egui::Event>| egui::RawInput {
            screen_rect: Some(Rect::from_min_size(
                Pos2::ZERO,
                Vec2::new(crate::ui::WINDOW_WIDTH, crate::ui::WINDOW_HEIGHT),
            )),
            time: Some(time),
            events,
            ..Default::default()
        };
        let mut settled = None;
        for t in [0.0_f64, 0.3_f64] {
            let mut o = ctx.run_ui(make_input(t, vec![]), |ui| {
                crate::ui::render_root(ui, &mut state, &store);
            });
            o.textures_delta.clear();
            settled = Some(o);
        }
        let out = settled.expect("settled settings frame");
        let mut oled_pos = None;
        for clipped in &out.shapes {
            if let egui::epaint::Shape::Text(t) = &clipped.shape {
                if t.galley.text() == "OLED" {
                    oled_pos = Some(t.galley.rect.translate(t.pos.to_vec2()).center());
                }
            }
        }
        let pos = oled_pos.expect("OLED chip in Settings");
        let _ = ctx.run_ui(
            make_input(
                0.35,
                vec![
                    egui::Event::PointerMoved(pos),
                    egui::Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed: true,
                        modifiers: egui::Modifiers::NONE,
                    },
                ],
            ),
            |ui| {
                crate::ui::render_root(ui, &mut state, &store);
            },
        );
        let _ = ctx.run_ui(
            make_input(
                0.37,
                vec![egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                }],
            ),
            |ui| {
                crate::ui::render_root(ui, &mut state, &store);
            },
        );
        assert_eq!(state.settings_draft.ui_theme, UiThemeMode::Oled);
        assert_eq!(state.effective_ui_theme(), UiThemeMode::Oled);

        state.save_settings_dialog();
        assert_eq!(state.client_config.ui_theme, UiThemeMode::Oled);
        assert_eq!(state.effective_ui_theme(), UiThemeMode::Oled);
        let cmds = state.drain_commands();
        assert!(
            cmds.iter().any(|c| matches!(
                c,
                UiCommand::SaveClientConfig { config } if config.ui_theme == UiThemeMode::Oled
            )),
            "saving settings must emit SaveClientConfig with ui_theme=Oled"
        );
        store
            .save_client_config(&state.client_config)
            .expect("persist config");
        let reloaded = store.load_client_config().expect("reload config");
        assert_eq!(reloaded.ui_theme, UiThemeMode::Oled);
    }
}
