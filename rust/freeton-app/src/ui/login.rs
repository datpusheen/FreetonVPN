use egui::{Align, CursorIcon, Key, Layout, Margin, RichText, Sense, TextEdit, Ui, Vec2};
use freeton_core::APP_NAME;

use crate::state::{AppState, NoticeLevel};
use crate::ui::m3::{
    m3_disabled_button, m3_filled_input, m3_icon_button, m3_surface_card, m3_tonal_button,
    paint_m3_icon, M3Icon,
};
use crate::ui::open_external_url;
use crate::ui::theme::palette;

const SIGNUP_URL: &str = "https://account.protonvpn.com/signup";

pub fn render_login_view(ui: &mut Ui, state: &mut AppState) {
    ui.add_space(4.0);
    let pal = palette(ui.ctx());
    let anim_on = state.client_config.animations_enabled;

    // 1. Hero Brand Card
    m3_surface_card(ui, pal.surface_container, 24, Margin::same(16), |ui| {
        ui.set_width(ui.available_width());
        ui.vertical_centered(|ui| {
            crate::ui::render_brand_logo(ui, 44.0);
            ui.add_space(6.0);
            ui.label(crate::ui::semibold_text(
                ui.ctx(),
                APP_NAME,
                20.0,
                pal.on_surface,
            ));
            ui.label(
                RichText::new("by pishun • WireGuard Client")
                    .size(11.0)
                    .color(pal.primary),
            );
            ui.add_space(6.0);
            ui.label(
                RichText::new("Kết nối mạng riêng ảo Proton VPN tốc độ cao, không giới hạn dung lượng với công nghệ WireGuard hiện đại.")
                    .size(11.5)
                    .color(pal.on_surface_variant),
            );
        });
    });

    ui.add_space(10.0);

    // 2. Login Prompt Card
    m3_surface_card(ui, pal.surface_container_high, 20, Margin::same(14), |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            let (ic_rect, _) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
            paint_m3_icon(
                ui.painter(),
                ic_rect.center(),
                14.0,
                M3Icon::Shield,
                pal.primary,
                0.0,
            );
            ui.label(crate::ui::semibold_text(
                ui.ctx(),
                "Yêu cầu đăng nhập",
                12.5,
                pal.on_surface,
            ));
        });
        ui.add_space(4.0);
        ui.label(
            RichText::new("Để tải danh sách máy chủ Free độc quyền và tự động cấp chứng chỉ WireGuard bảo mật từ Proton API, vui lòng đăng nhập tài khoản Proton của bạn.")
                .size(11.5)
                .color(pal.on_surface_variant),
        );
        ui.add_space(8.0);
        m3_surface_card(
            ui,
            pal.primary_container,
            12,
            Margin::symmetric(10, 6),
            |ui| {
                ui.set_width(ui.available_width());
                ui.label(
                    RichText::new("Phiên đăng nhập được mã hóa & lưu trong Windows Credential Manager.")
                        .size(10.5)
                        .color(pal.on_primary_container),
                );
            },
        );
    });

    ui.add_space(12.0);

    // 3. Primary SRP Login CTA (M3 Filled Pill Button)
    let w = ui.available_width();
    if m3_tonal_button(
        ui,
        Some(M3Icon::Login),
        "Đăng nhập Proton VPN (Email/Mật khẩu)",
        Some(w),
        42.0,
        pal.primary,
        pal.on_primary,
        pal.on_primary,
        anim_on,
    )
    .clicked()
    {
        state.show_srp_view();
    }

    // 4. Bottom Links
    ui.with_layout(Layout::bottom_up(Align::Center), |ui| {
        ui.add_space(4.0);
        let about_resp = ui
            .label(
                RichText::new("Giới thiệu Freeton VPN")
                    .size(11.0)
                    .color(pal.on_surface_variant),
            )
            .interact(Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand);
        if about_resp.clicked() {
            state.open_about_dialog();
        }

        ui.add_space(4.0);

        let signup_resp = ui
            .label(
                RichText::new("Chưa có tài khoản? Đăng ký Proton miễn phí ↗")
                    .size(11.5)
                    .underline()
                    .color(pal.primary),
            )
            .interact(Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand);
        if signup_resp.clicked() {
            open_external_url(SIGNUP_URL);
        }
    });
}

pub fn render_srp_view(ui: &mut Ui, state: &mut AppState) {
    let pal = palette(ui.ctx());
    let anim_on = state.client_config.animations_enabled;

    // Header with M3 circular Back button & Title
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        if m3_icon_button(
            ui,
            "srp_back",
            M3Icon::ArrowBack,
            32.0,
            pal.on_surface_variant,
            pal.on_surface,
            pal.on_surface,
            0.0,
            anim_on,
        )
        .on_hover_text("Quay lại")
        .clicked()
        {
            state.show_login_view();
        }
        ui.add(
            egui::Label::new(crate::ui::semibold_text(
                ui.ctx(),
                "Đăng nhập Proton SRP",
                15.5,
                pal.on_surface,
            ))
            .selectable(false),
        );
    });

    ui.add_space(8.0);

    // Hero SRP Info Banner
    m3_surface_card(
        ui,
        pal.primary_container,
        18,
        Margin::symmetric(14, 10),
        |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                let (ic_rect, _) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::hover());
                paint_m3_icon(
                    ui.painter(),
                    ic_rect.center(),
                    16.0,
                    M3Icon::Shield,
                    pal.on_primary_container,
                    0.0,
                );
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    ui.label(crate::ui::semibold_text(
                        ui.ctx(),
                        "Mật mã Client-Side SRP",
                        12.5,
                        pal.on_primary_container,
                    ));
                    ui.label(
                        RichText::new("Đăng nhập trực tiếp qua Proton API • Không lưu mật khẩu")
                            .size(10.5)
                            .color(pal.on_primary_container),
                    );
                });
            });
        },
    );

    ui.add_space(10.0);

    let mut enter_pressed = false;
    let user_focus_id = ui.make_persistent_id("srp_user_focus");
    let pass_focus_id = ui.make_persistent_id("srp_pass_focus");
    let twofa_focus_id = ui.make_persistent_id("srp_2fa_focus");
    let user_focused = ui
        .ctx()
        .data(|d| d.get_temp::<bool>(user_focus_id).unwrap_or(false));
    let pass_focused = ui
        .ctx()
        .data(|d| d.get_temp::<bool>(pass_focus_id).unwrap_or(false));
    let twofa_focused = ui
        .ctx()
        .data(|d| d.get_temp::<bool>(twofa_focus_id).unwrap_or(false));

    // Email / Username
    ui.label(
        RichText::new("EMAIL HOẶC USERNAME PROTON")
            .size(10.5)
            .strong()
            .color(pal.on_surface_variant),
    );
    ui.add_space(3.0);
    m3_filled_input(
        ui,
        pal.surface_container_high,
        user_focused,
        14,
        Margin::symmetric(12, 8),
        |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                let (ic_rect, _) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
                paint_m3_icon(
                    ui.painter(),
                    ic_rect.center(),
                    14.0,
                    M3Icon::Mail,
                    if user_focused {
                        pal.primary
                    } else {
                        pal.on_surface_variant
                    },
                    0.0,
                );
                let resp = ui.add_sized(
                    Vec2::new(ui.available_width(), 20.0),
                    TextEdit::singleline(&mut state.srp_username)
                        .frame(egui::Frame::NONE)
                        .hint_text("name@proton.me")
                        .text_color(pal.on_surface),
                );
                let user_has_focus = resp.has_focus();
                ui.ctx()
                    .data_mut(|d| d.insert_temp(user_focus_id, user_has_focus));
                if resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                    enter_pressed = true;
                }
            });
        },
    );

    ui.add_space(8.0);

    // Password with M3 eye icon button
    ui.label(
        RichText::new("MẬT KHẨU PROTON")
            .size(10.5)
            .strong()
            .color(pal.on_surface_variant),
    );
    ui.add_space(3.0);
    m3_filled_input(
        ui,
        pal.surface_container_high,
        pass_focused,
        14,
        Margin::symmetric(12, 8),
        |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                let (ic_rect, _) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
                paint_m3_icon(
                    ui.painter(),
                    ic_rect.center(),
                    14.0,
                    M3Icon::Lock,
                    if pass_focused {
                        pal.primary
                    } else {
                        pal.on_surface_variant
                    },
                    0.0,
                );
                let eye_w = 22.0;
                let input_w = (ui.available_width() - eye_w - 8.0).max(80.0);
                let resp = ui.add_sized(
                    Vec2::new(input_w, 20.0),
                    TextEdit::singleline(&mut state.srp_password)
                        .frame(egui::Frame::NONE)
                        .password(!state.srp_show_password)
                        .hint_text("••••••••")
                        .text_color(pal.on_surface),
                );
                let pass_has_focus = resp.has_focus();
                ui.ctx()
                    .data_mut(|d| d.insert_temp(pass_focus_id, pass_has_focus));
                if resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                    enter_pressed = true;
                }

                let eye_icon = if state.srp_show_password {
                    M3Icon::EyeOff
                } else {
                    M3Icon::Eye
                };
                if m3_icon_button(
                    ui,
                    "srp_toggle_password",
                    eye_icon,
                    eye_w,
                    if state.srp_show_password {
                        pal.primary
                    } else {
                        pal.on_surface_variant
                    },
                    pal.on_surface,
                    pal.primary,
                    0.0,
                    anim_on,
                )
                .clicked()
                {
                    state.srp_show_password = !state.srp_show_password;
                }
            });
        },
    );

    ui.add_space(8.0);

    // 2FA / Recovery Code
    ui.label(
        RichText::new("MÃ 2FA / RECOVERY CODE (NẾU CÓ)")
            .size(10.5)
            .strong()
            .color(pal.on_surface_variant),
    );
    ui.add_space(3.0);
    m3_filled_input(
        ui,
        pal.surface_container_high,
        twofa_focused,
        14,
        Margin::symmetric(12, 8),
        |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                let (ic_rect, _) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
                paint_m3_icon(
                    ui.painter(),
                    ic_rect.center(),
                    14.0,
                    M3Icon::Shield,
                    if twofa_focused {
                        pal.primary
                    } else {
                        pal.on_surface_variant
                    },
                    0.0,
                );
                let resp = ui.add_sized(
                    Vec2::new(ui.available_width(), 20.0),
                    TextEdit::singleline(&mut state.srp_2fa)
                        .frame(egui::Frame::NONE)
                        .hint_text("6 chữ số hoặc recovery code")
                        .text_color(pal.on_surface),
                );
                let twofa_has_focus = resp.has_focus();
                ui.ctx()
                    .data_mut(|d| d.insert_temp(twofa_focus_id, twofa_has_focus));
                if resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                    enter_pressed = true;
                }
            });
        },
    );

    ui.add_space(8.0);

    // Status banner
    if let Some(status) = &state.srp_status {
        let (bg, fg) = match status.level {
            NoticeLevel::Warning => (pal.warning_container, pal.on_warning_container),
            NoticeLevel::Error => (pal.error_container, pal.on_error_container),
            NoticeLevel::Success => (pal.success_container, pal.on_success_container),
            NoticeLevel::Info => (pal.surface_container_high, pal.on_surface),
        };
        m3_surface_card(ui, bg, 14, Margin::symmetric(12, 8), |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(&status.text).size(11.0).color(fg));
        });
        ui.add_space(8.0);
    } else {
        ui.add_space(10.0);
    }

    // Submit Button
    let w = ui.available_width();
    if state.is_srp_logging_in {
        let _ = m3_disabled_button(ui, "Đang xử lý...", Some(w), 40.0);
    } else if m3_tonal_button(
        ui,
        Some(M3Icon::ArrowForward),
        "Đăng nhập ngay",
        Some(w),
        40.0,
        pal.primary,
        pal.on_primary,
        pal.on_primary,
        anim_on,
    )
    .clicked()
        || enter_pressed
    {
        state.submit_srp_login();
    }

    // Footer Link
    ui.with_layout(Layout::bottom_up(Align::Center), |ui| {
        ui.add_space(4.0);
        let foot = ui
            .label(
                RichText::new("Trở về trang đăng nhập")
                    .size(11.5)
                    .color(pal.on_surface_variant),
            )
            .interact(Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand);
        if foot.clicked() {
            state.show_login_view();
        }
    });
}
