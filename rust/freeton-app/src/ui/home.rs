use std::time::{SystemTime, UNIX_EPOCH};

use egui::{
    Align, Color32, CornerRadius, CursorIcon, Layout, Margin, Pos2, Rect, Response, Sense, Ui,
    Vec2,
};
use freeton_core::ping::get_country_display;
use freeton_core::storage::CredentialStore;

use crate::state::{AppState, ServiceHealthStatus};
use crate::ui::globe::{render_globe_widget, GlobeAction, GlobeRenderInputs};
use crate::ui::m3::{
    m3_emphasized_ease, m3_surface_card, m3_switch, m3_tonal_button, paint_m3_icon,
    paint_m3_ripple, M3Icon,
};
use crate::ui::theme::{palette, state_layer};
use crate::ui::{lerp_color, load_status_color, ping_status_color};

#[derive(Clone)]
struct StatusCardAnim {
    start_h: f32,
    current_h: f32,
    target_h: f32,
    height_start_time: f64,
    from_card_fill: Color32,
    cur_card_fill: Color32,
    to_card_fill: Color32,
    from_title_col: Color32,
    cur_title_col: Color32,
    to_title_col: Color32,
    from_sub_col: Color32,
    cur_sub_col: Color32,
    to_sub_col: Color32,
    from_badge_bg: Color32,
    cur_badge_bg: Color32,
    to_badge_bg: Color32,
    from_badge_fg: Color32,
    cur_badge_fg: Color32,
    to_badge_fg: Color32,
    color_start_time: f64,
    last_title: String,
    last_sub: String,
    prev_sub: Option<String>,
    text_start_time: f64,
}

fn color_with_opacity(color: Color32, opacity: f32) -> Color32 {
    let [r, g, b, a] = color.to_srgba_unmultiplied();
    let scaled_a = (f32::from(a) * opacity.clamp(0.0, 1.0))
        .round()
        .clamp(0.0, 255.0) as u8;
    Color32::from_rgba_unmultiplied(r, g, b, scaled_a)
}

pub(crate) fn handle_globe_action(state: &mut AppState, action: GlobeAction) {
    if let GlobeAction::ConnectCountry(server) = action {
        if !state.is_logged_in {
            state.show_login_view();
        } else if !state.is_connecting_vpn && !state.closing {
            state.select_and_connect_server(server);
        }
    }
}

pub fn render_home_view(ui: &mut Ui, state: &mut AppState, store: &dyn CredentialStore) {
    ui.add_space(4.0);

    let pal = palette(ui.ctx());
    let anim_on = state.client_config.animations_enabled;
    let initial_avail_h = ui.available_height().max(0.0);
    let compact = initial_avail_h < 460.0
        || matches!(state.service_health, ServiceHealthStatus::Unavailable(_));

    // 1. Merged Top Protection Status + Toggle Card (M3 tonal container, borderless)
    let (card_fill, status_title, status_title_color, status_sub, status_sub_color, badge_bg, badge_fg) =
        if state.closing {
            (
                pal.warning_container,
                "ĐANG THOÁT...",
                pal.on_warning_container,
                "Đang ngắt WireGuard Tunnel và dọn dẹp kết nối...".to_owned(),
                pal.on_warning_container,
                state_layer(pal.warning_container, pal.surface, 0.25),
                pal.warning,
            )
        } else if state.is_connecting_vpn && !state.is_disconnecting_vpn {
            let (country, entry_ip, addr, port) = if let Some(srv) = &state.selected_server {
                (
                    srv.country.clone(),
                    if !srv.entry_ip.is_empty() {
                        srv.entry_ip.clone()
                    } else if !srv.ping_target.is_empty() {
                        srv.ping_target.clone()
                    } else {
                        srv.domain.clone()
                    },
                    state.client_config.address.clone(),
                    state
                        .client_config
                        .port
                        .trim()
                        .parse::<u16>()
                        .unwrap_or(51820),
                )
            } else {
                state.effective_endpoint_and_interface()
            };
            let _ = country;
            let srv_name = state
                .selected_server
                .as_ref()
                .map(|s| s.name.as_str())
                .unwrap_or("Proton Server");
            (
                pal.warning_container,
                "ĐANG KẾT NỐI...",
                pal.on_warning_container,
                format!("{srv_name} • {entry_ip}:{port} • {addr}"),
                pal.on_warning_container,
                state_layer(pal.warning_container, pal.surface, 0.25),
                pal.warning,
            )
        } else if state.is_disconnecting_vpn {
            (
                pal.warning_container,
                "ĐANG NGẮT KẾT NỐI...",
                pal.on_warning_container,
                "Đang ngắt WireGuard Tunnel & hoàn trả mạng...".to_owned(),
                pal.on_warning_container,
                state_layer(pal.warning_container, pal.surface, 0.25),
                pal.warning,
            )
        } else if state.tunnel_running && state.tunnel_verified {
            let (country_code, entry_ip, addr, port) = state.effective_endpoint_and_interface();
            let country_disp = get_country_display(&country_code);
            let sub = if let Some(pub_ip) = &state.live_public_ip {
                format!("Exit IP: {pub_ip} ({country_disp})\n{entry_ip}:{port} • {addr}")
            } else {
                format!("Mã hóa qua {country_disp} • {entry_ip}:{port}\nIP Nội bộ: {addr}")
            };
            (
                pal.primary_container,
                "ĐÃ KẾT NỐI",
                pal.on_primary_container,
                sub,
                pal.on_primary_container,
                state_layer(pal.primary_container, pal.surface, 0.25),
                pal.on_primary_container,
            )
        } else if state.tunnel_running {
            let reason = state
                .tunnel_unverified_reason
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or("Tunnel đang bật nhưng chưa xác minh handshake/DNS.");
            (
                pal.warning_container,
                "VPN CHƯA XÁC MINH",
                pal.on_warning_container,
                format!("{reason}\nBấm công tắc để ngắt hoặc chọn nước khác."),
                pal.on_warning_container,
                state_layer(pal.warning_container, pal.surface, 0.25),
                pal.warning,
            )
        } else {
            (
                pal.surface_container,
                "CHƯA BẬT VPN",
                pal.on_surface,
                "Gạt công tắc hoặc chạm quốc gia trên địa cầu".to_owned(),
                pal.on_surface_variant,
                pal.surface_container_high,
                pal.on_surface_variant,
            )
        };

    let now_unix = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| i64::try_from(d.as_secs()).unwrap_or(0))
        .unwrap_or(0);
    let (_tone, timer_full_text) = state.formatted_session_timer(now_unix);
    if state.tunnel_verified && state.window_visible {
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_secs(1));
    }
    let badge_text = if state.tunnel_verified {
        let hhmmss = timer_full_text
            .split_whitespace()
            .last()
            .unwrap_or("00:00:00");
        format!("● {hhmmss}")
    } else if state.is_connecting_vpn && !state.is_disconnecting_vpn {
        "● Đang kết nối".to_owned()
    } else if state.is_disconnecting_vpn {
        "● Đang ngắt".to_owned()
    } else if state.tunnel_running {
        "● Chưa xác minh".to_owned()
    } else {
        "● Sẵn sàng".to_owned()
    };

    let top_toggle_w = 60.0;
    let top_toggle_h = 34.0;
    let top_pad_y = if compact { 10 } else { 12 };
    let mut toggle_clicked = false;
    let toggle_on =
        (state.tunnel_running || state.is_connecting_vpn) && !state.is_disconnecting_vpn;

    let card_w = ui.available_width().max(180.0);
    let pad_x = 14.0_f32;
    let pad_y = top_pad_y as f32;
    let gap_x = 10.0_f32;
    let left_w = (card_w - pad_x * 2.0 - top_toggle_w - gap_x).max(140.0);

    let title_font = crate::ui::semibold_font(ui.ctx(), if compact { 15.5 } else { 17.0 });
    let badge_font = crate::ui::semibold_font(ui.ctx(), 10.2);
    let sub_font = egui::FontId::proportional(10.8);

    let title_measure = ui
        .painter()
        .layout_no_wrap(status_title.to_owned(), title_font.clone(), status_title_color);
    let badge_measure = ui
        .painter()
        .layout_no_wrap(badge_text.clone(), badge_font.clone(), badge_fg);
    let badge_size = Vec2::new(badge_measure.size().x + 12.0, 19.0);
    let badge_wraps = title_measure.size().x + 7.0 + badge_size.x > left_w + 0.5;
    let header_h = if badge_wraps {
        title_measure.size().y + 3.0 + badge_size.y
    } else {
        title_measure.size().y.max(badge_size.y)
    };
    let sub_measure = ui
        .painter()
        .layout(status_sub.clone(), sub_font.clone(), status_sub_color, left_w);
    let target_left_h = header_h + 4.0 + sub_measure.size().y;
    let target_card_h = target_left_h.max(top_toggle_h) + pad_y * 2.0;

    let status_anim_id = egui::Id::unique("freeton_status_card_anim");
    let now_time = ui.ctx().input(|i| i.time);
    let prev_anim = ui.ctx().data(|d| d.get_temp::<StatusCardAnim>(status_anim_id));

    let (anim, text_t) = match prev_anim {
        Some(mut a) if anim_on => {
            if (target_card_h - a.target_h).abs() > 0.5 {
                a.start_h = a.current_h;
                a.target_h = target_card_h;
                a.height_start_time = now_time;
            }
            let ht = ((now_time - a.height_start_time).max(0.0) / 0.28).clamp(0.0, 1.0) as f32;
            a.current_h = a.start_h + (a.target_h - a.start_h) * m3_emphasized_ease(ht);

            if a.to_card_fill != card_fill
                || a.to_title_col != status_title_color
                || a.to_sub_col != status_sub_color
                || a.to_badge_bg != badge_bg
                || a.to_badge_fg != badge_fg
            {
                a.from_card_fill = a.cur_card_fill;
                a.from_title_col = a.cur_title_col;
                a.from_sub_col = a.cur_sub_col;
                a.from_badge_bg = a.cur_badge_bg;
                a.from_badge_fg = a.cur_badge_fg;
                a.to_card_fill = card_fill;
                a.to_title_col = status_title_color;
                a.to_sub_col = status_sub_color;
                a.to_badge_bg = badge_bg;
                a.to_badge_fg = badge_fg;
                a.color_start_time = now_time;
            }
            let ct = ((now_time - a.color_start_time).max(0.0) / 0.24).clamp(0.0, 1.0) as f32;
            let ce = 1.0 - (1.0 - ct).powi(3);
            a.cur_card_fill = lerp_color(a.from_card_fill, a.to_card_fill, ce);
            a.cur_title_col = lerp_color(a.from_title_col, a.to_title_col, ce);
            a.cur_sub_col = lerp_color(a.from_sub_col, a.to_sub_col, ce);
            a.cur_badge_bg = lerp_color(a.from_badge_bg, a.to_badge_bg, ce);
            a.cur_badge_fg = lerp_color(a.from_badge_fg, a.to_badge_fg, ce);

            if a.last_title != status_title || a.last_sub != status_sub {
                a.prev_sub = Some(std::mem::replace(&mut a.last_sub, status_sub.clone()));
                a.last_title = status_title.to_owned();
                a.text_start_time = now_time;
            }
            let tt = ((now_time - a.text_start_time).max(0.0) / 0.22).clamp(0.0, 1.0) as f32;
            if tt >= 1.0 {
                a.prev_sub = None;
            }
            if (ht < 1.0 || ct < 1.0 || tt < 1.0) && state.window_visible {
                ui.ctx().request_repaint();
            }
            (a, tt)
        }
        _ => (
            StatusCardAnim {
                start_h: target_card_h,
                current_h: target_card_h,
                target_h: target_card_h,
                height_start_time: now_time - 1.0,
                from_card_fill: card_fill,
                cur_card_fill: card_fill,
                to_card_fill: card_fill,
                from_title_col: status_title_color,
                cur_title_col: status_title_color,
                to_title_col: status_title_color,
                from_sub_col: status_sub_color,
                cur_sub_col: status_sub_color,
                to_sub_col: status_sub_color,
                from_badge_bg: badge_bg,
                cur_badge_bg: badge_bg,
                to_badge_bg: badge_bg,
                from_badge_fg: badge_fg,
                cur_badge_fg: badge_fg,
                to_badge_fg: badge_fg,
                color_start_time: now_time - 1.0,
                last_title: status_title.to_owned(),
                last_sub: status_sub.clone(),
                prev_sub: None,
                text_start_time: now_time - 1.0,
            },
            1.0,
        ),
    };
    ui.ctx()
        .data_mut(|d| d.insert_temp(status_anim_id, anim.clone()));

    let (card_rect, _) = ui.allocate_exact_size(Vec2::new(card_w, anim.current_h), Sense::hover());
    if ui.is_rect_visible(card_rect) {
        ui.painter()
            .rect_filled(card_rect, CornerRadius::same(24), anim.cur_card_fill);
        let inner_clip = ui
            .painter()
            .with_clip_rect(card_rect.shrink2(Vec2::new(0.0, 2.0)));

        let inner_h = (card_rect.height() - pad_y * 2.0).max(1.0);
        let text_x = card_rect.left() + pad_x;
        let text_top = card_rect.top() + pad_y + ((inner_h - target_left_h) * 0.5).max(0.0);

        let title_galley = inner_clip.layout_no_wrap(
            status_title.to_owned(),
            title_font,
            anim.cur_title_col,
        );
        let title_w = title_galley.size().x;
        let title_h = title_galley.size().y;
        let title_y = if badge_wraps {
            text_top
        } else {
            text_top + (header_h - title_h) * 0.5
        };
        inner_clip.galley(Pos2::new(text_x, title_y), title_galley, anim.cur_title_col);

        let badge_pos = if badge_wraps {
            Pos2::new(text_x, text_top + title_h + 3.0)
        } else {
            Pos2::new(text_x + title_w + 7.0, text_top + (header_h - badge_size.y) * 0.5)
        };
        let badge_rect = Rect::from_min_size(badge_pos, badge_size);
        let badge_galley = inner_clip.layout_no_wrap(badge_text, badge_font, anim.cur_badge_fg);
        inner_clip.rect_filled(badge_rect, CornerRadius::same(10), anim.cur_badge_bg);
        inner_clip.galley(
            Pos2::new(
                badge_rect.center().x - badge_galley.size().x * 0.5,
                badge_rect.center().y - badge_galley.size().y * 0.5,
            ),
            badge_galley,
            anim.cur_badge_fg,
        );

        let sub_base_y = text_top + header_h + 4.0;
        if let Some(old_sub) = &anim.prev_sub {
            if text_t < 0.65 {
                let fade_p = (text_t / 0.65).clamp(0.0, 1.0);
                let out_col = color_with_opacity(anim.cur_sub_col, 1.0 - fade_p);
                let old_galley =
                    inner_clip.layout(old_sub.clone(), sub_font.clone(), out_col, left_w);
                inner_clip.galley(
                    Pos2::new(text_x, sub_base_y - 4.0 * fade_p),
                    old_galley,
                    out_col,
                );
            }
        }
        let in_a = if anim.prev_sub.is_some() {
            m3_emphasized_ease(text_t)
        } else {
            1.0
        };
        let in_col = color_with_opacity(anim.cur_sub_col, in_a);
        let new_galley = inner_clip.layout(status_sub, sub_font, in_col, left_w);
        inner_clip.galley(
            Pos2::new(text_x, sub_base_y + 5.0 * (1.0 - in_a)),
            new_galley,
            in_col,
        );
    }

    let switch_rect = Rect::from_min_size(
        Pos2::new(
            card_rect.right() - pad_x - top_toggle_w,
            card_rect.center().y - top_toggle_h * 0.5,
        ),
        Vec2::new(top_toggle_w, top_toggle_h),
    );
    ui.scope_builder(
        egui::UiBuilder::new()
            .id_salt("home_status_toggle_slot")
            .max_rect(switch_rect),
        |ui| {
            if m3_switch(
                ui,
                "home_vpn_toggle",
                toggle_on,
                state.is_connecting_vpn,
                anim_on,
                Vec2::new(top_toggle_w, top_toggle_h),
            )
            .clicked()
            {
                toggle_clicked = true;
            }
        },
    );
    if toggle_clicked {
        state.toggle_vpn();
    }

    if matches!(state.service_health, ServiceHealthStatus::Unavailable(_)) && !state.closing {
        ui.add_space(5.0);
        if m3_tonal_button(
            ui,
            Some(M3Icon::Warning),
            "Dịch vụ VPN chưa sẵn sàng • Bấm để sửa (UAC)",
            Some(ui.available_width()),
            28.0,
            pal.warning_container,
            pal.on_warning_container,
            pal.on_warning_container,
            anim_on,
        )
        .clicked()
        {
            state.open_service_repair_dialog();
        }
    }

    // 2. Central Interactive 3D Globe Area + 3. Location Card + 4. Bottom Action Chips
    let available_after_status = ui.available_height().max(0.0);
    let spacing_y = ui.spacing().item_spacing.y;
    let footer_chips_h = 36.0;
    let footer_bottom_pad = 2.0;
    let server_card_est_h = if compact { 76.0 } else { 82.0 };
    let between_card_and_chips = if compact { 6.0 } else { 8.0 };
    let reserved_bottom =
        server_card_est_h + between_card_and_chips + footer_chips_h + footer_bottom_pad;
    let globe_h = (available_after_status - reserved_bottom - spacing_y * 2.0).max(96.0);

    let globe_action = {
        let inputs = GlobeRenderInputs {
            servers: &state.all_free_servers,
            selected_server: state.selected_server.as_ref(),
            connected_server: state.connected_server.as_ref(),
            user_origin: (state.user_location.lat, state.user_location.lon),
            user_country: state.user_location.country.as_deref(),
            is_connecting: state.is_connecting_vpn,
            is_disconnecting: state.is_disconnecting_vpn,
            tunnel_running: state.tunnel_running,
            tunnel_verified: state.tunnel_verified,
            animations_enabled: state.client_config.animations_enabled,
            window_visible: state.window_visible,
        };
        render_globe_widget(
            ui,
            &inputs,
            &mut state.globe,
            Vec2::new(ui.available_width(), globe_h),
        )
    };
    handle_globe_action(state, globe_action);

    // 3. Selected Server / Location Card (borderless M3 tonal card + ripple)
    let anim_dur = if anim_on { 0.14 } else { 0.0 };
    let card_hover_id = ui.scope_id().with("home_server_card_hover");
    let prev_hovered = ui
        .ctx()
        .data(|d| d.get_temp::<bool>(card_hover_id).unwrap_or(false));
    let card_hover_t = ui
        .ctx()
        .animate_bool_with_time(card_hover_id, prev_hovered, anim_dur);
    let loc_fill = lerp_color(pal.surface_container, pal.surface_container_high, card_hover_t);
    let card_pad_y = if compact { 9 } else { 11 };
    let mut chip_clicked = false;

    let server_card_inner = m3_surface_card(
        ui,
        loc_fill,
        22,
        Margin::symmetric(14, card_pad_y),
        |ui| {
            let card_inner_w = ui.available_width();
            ui.set_width(card_inner_w);
            ui.spacing_mut().item_spacing.y = 6.0;

            let (title, ping_text, ping_color, load_text, load_color) =
                if let Some(srv) = &state.selected_server {
                    let is_warp = freeton_core::warp::is_warp_server(srv);
                    let c_disp = get_country_display(&srv.country);
                    let title = if is_warp {
                        srv.name.clone()
                    } else {
                        format!("{c_disp} ({})", srv.name)
                    };
                    let pt = match srv.ping_ms {
                        Some(ms) => format!("{ms:.0} ms"),
                        None => "-- ms".to_owned(),
                    };
                    let pc = ping_status_color(srv.ping_ms);
                    let (lt, lc) = if is_warp {
                        let sub = if freeton_core::warp::is_warp_plus_server(srv) {
                            "WARP+ Anycast"
                        } else {
                            "Cloudflare Anycast"
                        };
                        (sub.to_owned(), crate::ui::globe::C_WARP_ORANGE)
                    } else {
                        let txt = match srv.load {
                            Some(pct) => format!("Tải {pct:.0}%"),
                            None => "Tải --%".to_owned(),
                        };
                        (txt, load_status_color(srv.load))
                    };
                    (title, pt, pc, lt, lc)
                } else {
                    (
                        "Đang tìm node tốt nhất...".to_owned(),
                        "-- ms".to_owned(),
                        pal.on_surface_variant,
                        "Tải --%".to_owned(),
                        pal.on_surface_variant,
                    )
                };

            ui.horizontal(|ui| {
                let change_w = 78.0;
                let title_w = (card_inner_w - change_w - 6.0).max(100.0);
                ui.allocate_ui_with_layout(
                    Vec2::new(title_w, 20.0),
                    Layout::left_to_right(Align::Center),
                    |ui| {
                        ui.add(
                            egui::Label::new(crate::ui::semibold_text(
                                ui.ctx(),
                                title,
                                14.0,
                                pal.on_surface,
                            ))
                            .truncate(),
                        );
                    },
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 3.0;
                    let (chev_rect, _) = ui.allocate_exact_size(Vec2::splat(12.0), Sense::hover());
                    paint_m3_icon(
                        ui.painter(),
                        chev_rect.center(),
                        11.0,
                        M3Icon::ChevronRight,
                        pal.primary,
                        0.0,
                    );
                    ui.add(
                        egui::Label::new(crate::ui::semibold_text(
                            ui.ctx(),
                            "Đổi vị trí",
                            11.5,
                            pal.primary,
                        ))
                        .selectable(false),
                    );
                });
            });

            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                if render_metric_chip(
                    ui,
                    &ping_text,
                    ping_color,
                    pal.surface_container_high,
                    pal.on_surface,
                )
                .clicked()
                {
                    chip_clicked = true;
                }
                if render_metric_chip(
                    ui,
                    &load_text,
                    load_color,
                    pal.surface_container_high,
                    pal.on_surface,
                )
                .clicked()
                {
                    chip_clicked = true;
                }
            });
        },
    );
    let server_card_rect = server_card_inner.response.rect;
    let server_card_resp = server_card_inner
        .response
        .interact(Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    paint_m3_ripple(
        ui,
        server_card_rect,
        CornerRadius::same(22),
        &server_card_resp,
        pal.primary,
        anim_on,
    );

    let card_hovered = server_card_resp.hovered();
    ui.ctx()
        .data_mut(|d| d.insert_temp(card_hover_id, card_hovered));
    if server_card_resp.clicked() || chip_clicked {
        state.show_drawer_view();
    }

    // 4. Bottom Action Chips — M3 full-pill tonal buttons
    ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
        let row_w = ui.available_width();
        ui.allocate_ui_with_layout(
            Vec2::new(row_w, footer_chips_h),
            Layout::left_to_right(Align::Center),
            |ui| {
                let show_export = state.client_config.debug_mode;
                let count = if show_export { 4 } else { 3 };
                let gap = 6.0;
                ui.spacing_mut().item_spacing.x = gap;
                let total_w = ui.available_width();
                let btn_w = ((total_w - gap * (count - 1) as f32) / count as f32).max(58.0);

                if show_export
                    && m3_tonal_button(
                        ui,
                        Some(M3Icon::Export),
                        "Xuất",
                        Some(btn_w),
                        footer_chips_h,
                        pal.surface_container_high,
                        pal.on_surface,
                        pal.primary,
                        anim_on,
                    )
                    .on_hover_text("Xuất tệp WireGuard .conf")
                    .clicked()
                {
                    state.export_selected_conf();
                }

                if m3_tonal_button(
                    ui,
                    Some(M3Icon::Settings),
                    "Cài đặt",
                    Some(btn_w),
                    footer_chips_h,
                    pal.surface_container_high,
                    pal.on_surface,
                    pal.primary,
                    anim_on,
                )
                .clicked()
                {
                    state.open_settings_dialog();
                }

                if m3_tonal_button(
                    ui,
                    Some(M3Icon::Info),
                    "Giới thiệu",
                    Some(btn_w),
                    footer_chips_h,
                    pal.surface_container_high,
                    pal.on_surface,
                    pal.primary,
                    anim_on,
                )
                .clicked()
                {
                    state.open_about_dialog();
                }

                let (auth_icon, auth_lbl, auth_fg, auth_overlay) = if state.is_logged_in {
                    (
                        M3Icon::Logout,
                        "Đăng xuất",
                        pal.on_surface_variant,
                        pal.error,
                    )
                } else {
                    (M3Icon::Login, "Đăng nhập", pal.primary, pal.primary)
                };
                if m3_tonal_button(
                    ui,
                    Some(auth_icon),
                    auth_lbl,
                    Some(btn_w),
                    footer_chips_h,
                    pal.surface_container_high,
                    auth_fg,
                    auth_overlay,
                    anim_on,
                )
                .clicked()
                {
                    if state.is_logged_in {
                        state.request_logout(store);
                    } else {
                        state.show_login_view();
                    }
                }
            },
        );
    });
}

fn render_metric_chip(
    ui: &mut Ui,
    text: &str,
    dot_color: Color32,
    bg: Color32,
    fg: Color32,
) -> Response {
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_owned(), crate::ui::semibold_font(ui.ctx(), 11.0), fg);
    let w = galley.size().x + 26.0;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 24.0), Sense::hover());
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        p.rect_filled(rect, CornerRadius::same(10), bg);
        p.circle_filled(Pos2::new(rect.left() + 10.0, rect.center().y), 3.2, dot_color);
        p.galley(
            Pos2::new(rect.left() + 18.0, rect.center().y - galley.size().y * 0.5),
            galley,
            fg,
        );
    }
    resp
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::Rect;
    use freeton_core::storage::{ClientConfig, StorageError};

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

    fn collect_text(shapes: &[egui::epaint::ClippedShape]) -> String {
        let mut out = String::new();
        fn visit(shape: &egui::epaint::Shape, out: &mut String) {
            match shape {
                egui::epaint::Shape::Text(t) => {
                    out.push_str(t.galley.text());
                    out.push('\n');
                }
                egui::epaint::Shape::Vec(items) => {
                    for s in items {
                        visit(s, out);
                    }
                }
                _ => {}
            }
        }
        for clipped in shapes {
            visit(&clipped.shape, &mut out);
        }
        out
    }

    #[test]
    fn test_home_renders_tunnel_unverified_reason() {
        let ctx = egui::Context::default();
        let store = NoopStore;
        let mut state = AppState::new(
            true,
            Some("user@proton.me".to_owned()),
            ClientConfig::default(),
            None,
            Vec::new(),
        );
        state.tunnel_running = true;
        state.tunnel_verified = false;
        state.tunnel_unverified_reason = Some("DNS qua VPN chưa phản hồi.".to_owned());

        let raw_input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(
                Pos2::ZERO,
                Vec2::new(crate::ui::WINDOW_WIDTH, crate::ui::WINDOW_HEIGHT),
            )),
            ..Default::default()
        };
        let mut out = ctx.run_ui(raw_input, |ui| {
            render_home_view(ui, &mut state, &store);
        });
        out.textures_delta.clear();
        let rendered = collect_text(&out.shapes);
        assert!(
            rendered.contains("VPN CHƯA XÁC MINH"),
            "expected unverified heading in rendered home text: {rendered}"
        );
        assert!(
            rendered.contains("DNS qua VPN chưa phản hồi."),
            "expected tunnel_unverified_reason in rendered home text: {rendered}"
        );
    }

    #[test]
    fn test_home_layout_fits_cleanly_inside_390x610_across_banner_states() {
        use crate::state::{LoadingState, NoticeLevel, StatusNotice};
        use freeton_core::api::ServerNode;

        fn assert_fits_without_clipping(mut state: AppState, label: &str) {
            let ctx = egui::Context::default();
            let store = NoopStore;
            let raw_input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(
                    Pos2::ZERO,
                    Vec2::new(crate::ui::WINDOW_WIDTH, crate::ui::WINDOW_HEIGHT),
                )),
                ..Default::default()
            };
            let mut out = ctx.run_ui(raw_input, |ui| {
                crate::ui::render_root(ui, &mut state, &store);
            });
            out.textures_delta.clear();

            let mut max_widget_bottom = 0.0f32;
            let mut max_text_bottom = 0.0f32;
            let mut max_right = 0.0f32;
            let mut offenders = Vec::new();
            let panel_inner_bottom = crate::ui::WINDOW_HEIGHT - 12.0;
            let panel_inner_right = crate::ui::WINDOW_WIDTH - 14.0;
            fn visit_bounds(
                shape: &egui::epaint::Shape,
                max_widget_bottom: &mut f32,
                max_text_bottom: &mut f32,
                max_right: &mut f32,
                offenders: &mut Vec<String>,
                panel_inner_right: f32,
                panel_inner_bottom: f32,
            ) {
                match shape {
                    egui::epaint::Shape::Text(t) => {
                        let rect = t.galley.rect.translate(t.pos.to_vec2());
                        let bottom = rect.max.y;
                        let right = rect.max.x;
                        *max_text_bottom = max_text_bottom.max(bottom);
                        *max_widget_bottom = max_widget_bottom.max(bottom);
                        *max_right = max_right.max(right);
                        if right > panel_inner_right + 0.5 || bottom > panel_inner_bottom + 0.5 {
                            offenders.push(format!(
                                "Text({:?}, x={:.1}..{:.1}, y={:.1}..{:.1})",
                                t.galley.text(),
                                rect.min.x,
                                right,
                                rect.min.y,
                                bottom
                            ));
                        }
                    }
                    egui::epaint::Shape::Rect(r) => {
                        if r.rect.width() < crate::ui::WINDOW_WIDTH - 2.0 {
                            *max_right = max_right.max(r.rect.max.x);
                            if r.rect.max.x > panel_inner_right + 0.5 {
                                offenders.push(format!("RectX({:?})", r.rect));
                            }
                        }
                        // Exclude the full-window CentralPanel background/border rect itself (height == 610).
                        if r.rect.height() < crate::ui::WINDOW_HEIGHT - 2.0 {
                            *max_widget_bottom = max_widget_bottom.max(r.rect.max.y);
                            if r.rect.max.y > panel_inner_bottom + 0.5 {
                                offenders.push(format!("RectY({:?})", r.rect));
                            }
                        }
                    }
                    egui::epaint::Shape::Circle(c) => {
                        *max_widget_bottom = max_widget_bottom.max(c.center.y + c.radius);
                        *max_right = max_right.max(c.center.x + c.radius);
                        if c.center.x + c.radius > panel_inner_right + 0.5
                            || c.center.y + c.radius > panel_inner_bottom + 0.5
                        {
                            offenders.push(format!("Circle({:?}, r={:.1})", c.center, c.radius));
                        }
                    }
                    egui::epaint::Shape::Vec(items) => {
                        for item in items {
                            visit_bounds(
                                item,
                                max_widget_bottom,
                                max_text_bottom,
                                max_right,
                                offenders,
                                panel_inner_right,
                                panel_inner_bottom,
                            );
                        }
                    }
                    _ => {}
                }
            }
            for clipped in &out.shapes {
                visit_bounds(
                    &clipped.shape,
                    &mut max_widget_bottom,
                    &mut max_text_bottom,
                    &mut max_right,
                    &mut offenders,
                    panel_inner_right,
                    panel_inner_bottom,
                );
            }

            assert!(
                max_right <= panel_inner_right + 0.5,
                "{label}: right widget edge {max_right:.1} exceeds panel right {panel_inner_right:.1}; offenders={offenders:?}"
            );
            assert!(
                max_widget_bottom <= panel_inner_bottom + 0.5,
                "{label}: bottom widget edge {max_widget_bottom:.1} exceeds panel bottom {panel_inner_bottom:.1}; offenders={offenders:?}"
            );
            assert!(
                max_text_bottom <= panel_inner_bottom,
                "{label}: bottom text edge {max_text_bottom:.1} exceeds panel bottom {panel_inner_bottom:.1}; offenders={offenders:?}"
            );
        }

        let sample_server = ServerNode {
            name: "SG-FREE#17".to_owned(),
            country: "SG".to_owned(),
            city: "Singapore".to_owned(),
            domain: "node-sg-17.protonvpn.net".to_owned(),
            entry_ip: "149.40.50.10".to_owned(),
            ping_target: "149.40.50.10".to_owned(),
            x25519_public_key: "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=".to_owned(),
            load: Some(77.0),
            ping_ms: Some(57.0),
            ..ServerNode::default()
        };

        let clean_cfg = ClientConfig {
            debug_mode: true,
            ..Default::default()
        };
        let mut clean_state = AppState::new(
            true,
            Some("pishun@duck.com".to_owned()),
            clean_cfg.clone(),
            None,
            vec![sample_server.clone()],
        );
        clean_state.selected_server = Some(sample_server.clone());
        clean_state.window_visible = true;
        assert_fits_without_clipping(clean_state, "clean home");

        let mut connected_state = AppState::new(
            true,
            Some("pishun@duck.com".to_owned()),
            clean_cfg.clone(),
            None,
            vec![sample_server.clone()],
        );
        connected_state.selected_server = Some(sample_server.clone());
        connected_state.connected_server = Some(sample_server.clone());
        connected_state.tunnel_running = true;
        connected_state.tunnel_verified = true;
        connected_state.live_public_ip = Some("149.40.50.10".to_owned());
        connected_state.vpn_connect_time_unix = Some(1_700_000_000);
        connected_state.window_visible = true;
        assert_fits_without_clipping(connected_state, "connected home");

        let mut busy_state = AppState::new(
            true,
            Some("pishun@duck.com".to_owned()),
            clean_cfg,
            None,
            vec![sample_server.clone()],
        );
        busy_state.selected_server = Some(sample_server);
        busy_state.window_visible = true;
        busy_state.tunnel_running = true;
        busy_state.tunnel_verified = false;
        busy_state.tunnel_unverified_reason =
            Some("Chưa có handshake WireGuard hợp lệ (hết hạn hoặc chưa bắt tay).".to_owned());
        busy_state.service_health = ServiceHealthStatus::Unavailable("Pipe unavailable".to_owned());
        busy_state.loading = LoadingState {
            visible: true,
            text: "Đang thiết lập WireGuard tunnel...".to_owned(),
            progress: 0.6,
            hide_at: None,
        };
        busy_state.info_toast = Some(StatusNotice {
            text: "🛠 ĐÃ KÍCH HOẠT CHẾ ĐỘ DEBUG! Mở khóa Xuất .conf và chi tiết lỗi.".to_owned(),
            level: NoticeLevel::Warning,
        });
        assert_fits_without_clipping(busy_state, "busy stacked-banner home");
    }

    #[test]
    fn test_home_globe_click_respects_auth_and_connecting_guards() {
        use crate::state::AppView;
        use crate::ui::globe::GlobeAction;
        use freeton_core::api::ServerNode;

        let srv_jp = ServerNode {
            name: "JP-FREE#1".to_owned(),
            country: "JP".to_owned(),
            ..ServerNode::default()
        };
        let srv_sg = ServerNode {
            name: "SG-FREE#1".to_owned(),
            country: "SG".to_owned(),
            ..ServerNode::default()
        };

        let mut logged_out = AppState::new(
            false,
            None,
            ClientConfig::default(),
            None,
            vec![srv_jp.clone()],
        );
        logged_out.current_view = AppView::Home;
        handle_globe_action(&mut logged_out, GlobeAction::ConnectCountry(srv_sg.clone()));
        assert_eq!(logged_out.current_view, AppView::Login);
        assert!(!logged_out.is_connecting_vpn);

        let mut connecting = AppState::new(
            true,
            Some("u@proton.me".to_owned()),
            ClientConfig::default(),
            None,
            vec![srv_jp.clone()],
        );
        let _ = connecting.drain_commands();
        connecting.is_connecting_vpn = true;
        handle_globe_action(&mut connecting, GlobeAction::ConnectCountry(srv_sg.clone()));
        assert_eq!(
            connecting.selected_server.as_ref().map(|s| s.name.as_str()),
            Some("JP-FREE#1")
        );
        assert!(connecting.drain_commands().is_empty());

        let mut closing = AppState::new(
            true,
            Some("u@proton.me".to_owned()),
            ClientConfig::default(),
            None,
            vec![srv_jp.clone()],
        );
        let _ = closing.drain_commands();
        closing.closing = true;
        handle_globe_action(&mut closing, GlobeAction::ConnectCountry(srv_sg.clone()));
        assert_eq!(
            closing.selected_server.as_ref().map(|s| s.name.as_str()),
            Some("JP-FREE#1")
        );
        assert!(closing.drain_commands().is_empty());

        let mut ready = AppState::new(
            true,
            Some("u@proton.me".to_owned()),
            ClientConfig::default(),
            None,
            vec![srv_jp.clone()],
        );
        let _ = ready.drain_commands();
        handle_globe_action(&mut ready, GlobeAction::ConnectCountry(srv_sg));
        assert_eq!(
            ready.selected_server.as_ref().map(|s| s.name.as_str()),
            Some("SG-FREE#1")
        );
        assert!(ready.is_connecting_vpn);
    }

    #[test]
    fn test_home_globe_requests_no_short_repaint_when_hidden_or_animations_disabled() {
        use std::sync::{Arc, Mutex};
        use std::time::Duration;

        let store = NoopStore;
        let raw_input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(
                Pos2::ZERO,
                Vec2::new(crate::ui::WINDOW_WIDTH, crate::ui::WINDOW_HEIGHT),
            )),
            ..Default::default()
        };

        // Case 1: Hidden window (loading bar hidden so we isolate Home/Globe repaint policy)
        let ctx_hidden = egui::Context::default();
        let mut hidden_state = AppState::new(
            true,
            Some("u@proton.me".to_owned()),
            ClientConfig {
                animations_enabled: true,
                ..Default::default()
            },
            None,
            Vec::new(),
        );
        hidden_state.loading.visible = false;
        hidden_state.window_visible = false;
        let mut warm = ctx_hidden.run_ui(
            egui::RawInput {
                time: Some(0.0),
                ..raw_input.clone()
            },
            |ui| {
                crate::ui::render_root(ui, &mut hidden_state, &store);
            },
        );
        warm.textures_delta.clear();

        let hidden_delays = Arc::new(Mutex::new(Vec::new()));
        ctx_hidden.set_repaint_observer({
            let hidden_delays = Arc::clone(&hidden_delays);
            move |info| hidden_delays.lock().unwrap().push(info.delay)
        });

        let mut out_hidden = ctx_hidden.run_ui(
            egui::RawInput {
                time: Some(0.25),
                ..raw_input.clone()
            },
            |ui| {
                hidden_delays.lock().unwrap().clear();
                crate::ui::render_root(ui, &mut hidden_state, &store);
            },
        );
        out_hidden.textures_delta.clear();
        for delay in hidden_delays.lock().unwrap().iter() {
            assert!(
                *delay >= Duration::from_millis(100),
                "hidden window must not request short animation repaint, got {delay:?}"
            );
        }

        // Case 2: Animations disabled
        let ctx_static = egui::Context::default();
        let mut static_state = AppState::new(
            true,
            Some("u@proton.me".to_owned()),
            ClientConfig {
                animations_enabled: false,
                ..Default::default()
            },
            None,
            Vec::new(),
        );
        static_state.loading.visible = false;
        static_state.window_visible = true;
        let mut warm2 = ctx_static.run_ui(
            egui::RawInput {
                time: Some(0.0),
                ..raw_input.clone()
            },
            |ui| {
                crate::ui::render_root(ui, &mut static_state, &store);
            },
        );
        warm2.textures_delta.clear();

        let static_delays = Arc::new(Mutex::new(Vec::new()));
        ctx_static.set_repaint_observer({
            let static_delays = Arc::clone(&static_delays);
            move |info| static_delays.lock().unwrap().push(info.delay)
        });

        let mut out_static = ctx_static.run_ui(
            egui::RawInput {
                time: Some(0.25),
                ..raw_input.clone()
            },
            |ui| {
                static_delays.lock().unwrap().clear();
                crate::ui::render_root(ui, &mut static_state, &store);
            },
        );
        out_static.textures_delta.clear();
        for delay in static_delays.lock().unwrap().iter() {
            assert!(
                *delay >= Duration::from_millis(100),
                "disabled animations must not request short animation repaint, got {delay:?}"
            );
        }

        // Case 3 (positive control): visible + animations enabled DOES schedule globe repaint
        let ctx_live = egui::Context::default();
        let mut live_state = AppState::new(
            true,
            Some("u@proton.me".to_owned()),
            ClientConfig {
                animations_enabled: true,
                ..Default::default()
            },
            None,
            Vec::new(),
        );
        live_state.loading.visible = false;
        live_state.window_visible = true;
        let live_delays = Arc::new(Mutex::new(Vec::new()));
        ctx_live.set_repaint_observer({
            let live_delays = Arc::clone(&live_delays);
            move |info| live_delays.lock().unwrap().push(info.delay)
        });
        let mut out_live = ctx_live.run_ui(
            egui::RawInput {
                time: Some(0.25),
                ..raw_input
            },
            |ui| {
                live_delays.lock().unwrap().clear();
                crate::ui::render_root(ui, &mut live_state, &store);
            },
        );
        out_live.textures_delta.clear();
        assert!(
            live_delays
                .lock()
                .unwrap()
                .iter()
                .any(|d| *d == Duration::from_millis(16)),
            "visible animated globe should schedule a 16ms smooth repaint, got {:?}",
            *live_delays.lock().unwrap()
        );
    }

    #[test]
    fn test_top_status_card_has_symmetric_vertical_padding_and_centered_toggle() {
        let store = NoopStore;
        let ctx = egui::Context::default();
        let mut state = AppState::new(
            true,
            Some("pishun@duck.com".to_owned()),
            ClientConfig::default(),
            None,
            Vec::new(),
        );
        state.loading.visible = false;
        state.window_visible = true;

        let raw_input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(
                Pos2::ZERO,
                Vec2::new(crate::ui::WINDOW_WIDTH, crate::ui::WINDOW_HEIGHT),
            )),
            ..Default::default()
        };
        let mut out = ctx.run_ui(raw_input, |ui| {
            crate::ui::render_root(ui, &mut state, &store);
        });
        out.textures_delta.clear();

        let mut status_card_rect: Option<Rect> = None;
        let mut heading_rect: Option<Rect> = None;
        let mut sub_rect: Option<Rect> = None;
        let mut toggle_knob_center_y: Option<f32> = None;

        fn scan(
            s: &egui::epaint::Shape,
            status_card_rect: &mut Option<Rect>,
            heading_rect: &mut Option<Rect>,
            sub_rect: &mut Option<Rect>,
            toggle_knob_center_y: &mut Option<f32>,
        ) {
            let pal = crate::ui::theme::M3Palette::teal();
            match s {
                egui::epaint::Shape::Rect(r) => {
                    if r.fill == pal.surface_container
                        && r.rect.width() > 330.0
                        && r.rect.min.y > 40.0
                        && r.rect.min.y < 120.0
                    {
                        *status_card_rect = Some(r.rect);
                    }
                }
                egui::epaint::Shape::Text(t) => {
                    let tr = t.galley.rect.translate(t.pos.to_vec2());
                    if t.galley.text() == "CHƯA BẬT VPN" {
                        *heading_rect = Some(tr);
                    } else if t.galley.text().contains("Gạt công tắc") {
                        *sub_rect = Some(tr);
                    }
                }
                egui::epaint::Shape::Circle(c) => {
                    if (c.fill == pal.outline || c.fill == pal.on_primary)
                        && c.radius >= 6.0
                        && c.center.y < 170.0
                    {
                        *toggle_knob_center_y = Some(c.center.y);
                    }
                }
                egui::epaint::Shape::Vec(v) => {
                    for item in v {
                        scan(
                            item,
                            status_card_rect,
                            heading_rect,
                            sub_rect,
                            toggle_knob_center_y,
                        );
                    }
                }
                _ => {}
            }
        }
        for c in &out.shapes {
            scan(
                &c.shape,
                &mut status_card_rect,
                &mut heading_rect,
                &mut sub_rect,
                &mut toggle_knob_center_y,
            );
        }

        let card = status_card_rect.expect("status card rect");
        let top_lbl = heading_rect.expect("heading rect");
        let sub_lbl = sub_rect.expect("sub rect");
        let knob_y = toggle_knob_center_y.expect("toggle knob circle");

        let top_pad = top_lbl.min.y - card.min.y;
        let bottom_pad = card.max.y - sub_lbl.max.y;
        assert!(
            (top_pad - bottom_pad).abs() <= 4.0,
            "top status card vertical padding should be balanced (top={top_pad:.1}, bottom={bottom_pad:.1})"
        );
        assert!(
            (knob_y - card.center().y).abs() <= 3.0,
            "toggle switch should be vertically centered inside status card (knob_y={knob_y:.1}, card_cy={:.1})",
            card.center().y
        );
    }

    #[test]
    fn test_vpn_toggle_keeps_off_state_when_toast_and_loading_collapse() {
        use crate::state::{NoticeLevel, StatusNotice};

        fn find_toggle_knob_x(shapes: &[egui::epaint::ClippedShape]) -> f32 {
            fn collect(shape: &egui::epaint::Shape, out: &mut Vec<f32>) {
                let pal = crate::ui::theme::M3Palette::teal();
                match shape {
                    egui::epaint::Shape::Circle(c) => {
                        let is_thumb_fill = c.fill == pal.outline
                            || c.fill == pal.on_primary
                            || c.fill == pal.warning_container;
                        if is_thumb_fill && c.radius >= 6.0 && c.center.y < 220.0 {
                            out.push(c.center.x);
                        }
                    }
                    egui::epaint::Shape::Vec(items) => {
                        for item in items {
                            collect(item, out);
                        }
                    }
                    _ => {}
                }
            }
            let mut xs = Vec::new();
            for clipped in shapes {
                collect(&clipped.shape, &mut xs);
            }
            assert_eq!(
                xs.len(),
                1,
                "expected exactly 1 VPN toggle knob circle, found {}",
                xs.len()
            );
            xs[0]
        }

        let ctx = egui::Context::default();
        let store = NoopStore;
        let mut config = ClientConfig::default();
        config.animations_enabled = true;
        let mut state = AppState::new(
            true,
            Some("pishun@duck.com".to_owned()),
            config,
            None,
            Vec::new(),
        );
        state.window_visible = true;
        state.loading.visible = false;
        state.tunnel_running = true;

        let make_input = |time: f64| egui::RawInput {
            screen_rect: Some(Rect::from_min_size(
                Pos2::ZERO,
                Vec2::new(crate::ui::WINDOW_WIDTH, crate::ui::WINDOW_HEIGHT),
            )),
            time: Some(time),
            ..Default::default()
        };

        // 1. Connected & idle -> settle at ON position.
        let mut out = ctx.run_ui(make_input(0.0), |ui| {
            crate::ui::render_root(ui, &mut state, &store);
        });
        out.textures_delta.clear();
        let mut out = ctx.run_ui(make_input(0.40), |ui| {
            crate::ui::render_root(ui, &mut state, &store);
        });
        out.textures_delta.clear();
        let x_on = find_toggle_knob_x(&out.shapes);

        // 2. While disconnecting (both connecting & disconnecting flags set), knob must slide
        // left toward OFF immediately rather than staying pinned ON.
        state.is_connecting_vpn = true;
        state.is_disconnecting_vpn = true;
        state.loading.visible = true;
        state.loading.text = "Đang ngắt kết nối...".to_owned();
        let mut disc_start = ctx.run_ui(make_input(0.41), |ui| {
            crate::ui::render_root(ui, &mut state, &store);
        });
        disc_start.textures_delta.clear();
        let mut disc_mid = ctx.run_ui(make_input(0.48), |ui| {
            crate::ui::render_root(ui, &mut state, &store);
        });
        disc_mid.textures_delta.clear();
        let x_disconnecting = find_toggle_knob_x(&disc_mid.shapes);
        assert!(
            x_disconnecting < x_on - 2.0,
            "toggle knob must slide toward OFF while disconnecting (x_on={x_on:.1}, x_disconnecting={x_disconnecting:.1})"
        );

        // 3. Disconnected with toast + loading banner visible -> settle at OFF position.
        state.tunnel_running = false;
        state.is_connecting_vpn = false;
        state.is_disconnecting_vpn = false;
        state.info_toast = Some(StatusNotice {
            text: "Đã ngắt kết nối VPN".to_owned(),
            level: NoticeLevel::Info,
        });
        let mut off_start = ctx.run_ui(make_input(0.60), |ui| {
            crate::ui::render_root(ui, &mut state, &store);
        });
        off_start.textures_delta.clear();
        let mut off_settled = ctx.run_ui(make_input(1.10), |ui| {
            crate::ui::render_root(ui, &mut state, &store);
        });
        off_settled.textures_delta.clear();
        let x_off = find_toggle_knob_x(&off_settled.shapes);
        assert!(
            x_off < x_on - 15.0,
            "OFF knob position must be clearly left of ON position (x_off={x_off:.1}, x_on={x_on:.1})"
        );

        // 4. Dismiss both banners -> across every collapse and post-unmount frame, the knob
        // must stay pinned at x_off and NEVER snap back toward x_on.
        state.info_toast = None;
        state.loading.visible = false;
        for t in [1.15_f64, 1.22, 1.30, 1.45, 1.80] {
            let mut frame = ctx.run_ui(make_input(t), |ui| {
                crate::ui::render_root(ui, &mut state, &store);
            });
            frame.textures_delta.clear();
            let knob_x = find_toggle_knob_x(&frame.shapes);
            assert!(
                (knob_x - x_off).abs() < 1.0,
                "toggle knob bounced during banner collapse at t={t:.2}: knob_x={knob_x:.2}, expected x_off={x_off:.2} (x_on={x_on:.2})"
            );
        }
    }

    #[test]
    fn test_top_status_card_animates_height_and_color_smoothly_on_connect() {
        use std::sync::{Arc, Mutex};
        use std::time::Duration;

        fn find_status_card(shapes: &[egui::epaint::ClippedShape]) -> (Rect, Color32) {
            fn visit(s: &egui::epaint::Shape) -> Option<(Rect, Color32)> {
                match s {
                    egui::epaint::Shape::Rect(r)
                        if r.rect.width() > 330.0 && r.rect.min.y > 40.0 && r.rect.min.y < 120.0 =>
                    {
                        Some((r.rect, r.fill))
                    }
                    egui::epaint::Shape::Vec(v) => v.iter().find_map(visit),
                    _ => None,
                }
            }
            shapes
                .iter()
                .find_map(|c| visit(&c.shape))
                .expect("top status card rect")
        }

        let store = NoopStore;
        let ctx = egui::Context::default();
        let delays = Arc::new(Mutex::new(Vec::new()));
        ctx.set_repaint_observer({
            let delays = Arc::clone(&delays);
            move |info| delays.lock().unwrap().push(info.delay)
        });

        let mut config = ClientConfig::default();
        config.animations_enabled = true;
        let mut state = AppState::new(
            true,
            Some("pishun@duck.com".to_owned()),
            config,
            None,
            Vec::new(),
        );
        state.window_visible = true;
        state.loading.visible = false;

        let make_input = |time: f64| egui::RawInput {
            screen_rect: Some(Rect::from_min_size(
                Pos2::ZERO,
                Vec2::new(crate::ui::WINDOW_WIDTH, crate::ui::WINDOW_HEIGHT),
            )),
            time: Some(time),
            ..Default::default()
        };

        // 1. Disconnected baseline
        let mut out_off = ctx.run_ui(make_input(0.0), |ui| {
            crate::ui::render_root(ui, &mut state, &store);
        });
        out_off.textures_delta.clear();
        let (rect_off, fill_off) = find_status_card(&out_off.shapes);
        let h_off = rect_off.height();

        // 2. Connect with multi-line IP info -> starts expanding at t = 0.05
        state.tunnel_running = true;
        state.tunnel_verified = true;
        state.live_public_ip = Some("198.51.100.42".to_owned());
        delays.lock().unwrap().clear();
        let mut out_start = ctx.run_ui(make_input(0.05), |ui| {
            crate::ui::render_root(ui, &mut state, &store);
        });
        out_start.textures_delta.clear();
        assert!(
            delays.lock().unwrap().contains(&Duration::ZERO),
            "starting status card expand must request immediate repaint"
        );

        // 3. Mid-expand at t = 0.14 -> strictly intermediate height and blended color
        let mut out_mid = ctx.run_ui(make_input(0.14), |ui| {
            crate::ui::render_root(ui, &mut state, &store);
        });
        out_mid.textures_delta.clear();
        let (rect_mid, fill_mid) = find_status_card(&out_mid.shapes);
        let h_mid = rect_mid.height();

        // 4. Settled connected state at t = 0.50 -> reaches full height and primary_container
        let mut out_on = ctx.run_ui(make_input(0.50), |ui| {
            crate::ui::render_root(ui, &mut state, &store);
        });
        out_on.textures_delta.clear();
        let (rect_on, fill_on) = find_status_card(&out_on.shapes);
        let h_on = rect_on.height();
        let pal = crate::ui::theme::M3Palette::teal();

        assert!(
            h_on > h_off + 8.0,
            "connected 2-line card should be taller than disconnected 1-line card (h_off={h_off:.1}, h_on={h_on:.1})"
        );
        assert!(
            h_mid > h_off + 1.0 && h_mid < h_on - 0.5,
            "mid-expand height must interpolate smoothly without snapping (h_off={h_off:.1}, h_mid={h_mid:.1}, h_on={h_on:.1})"
        );
        assert_eq!(fill_on, pal.primary_container);
        assert_ne!(fill_mid, fill_off);
        assert_ne!(fill_mid, fill_on);

        // 5. Disconnect at t = 0.60 -> mid-collapse at t = 0.70 must shrink smoothly
        state.tunnel_running = false;
        state.tunnel_verified = false;
        state.live_public_ip = None;
        let mut _out_disc = ctx.run_ui(make_input(0.60), |ui| {
            crate::ui::render_root(ui, &mut state, &store);
        });
        _out_disc.textures_delta.clear();
        let mut out_collapse = ctx.run_ui(make_input(0.70), |ui| {
            crate::ui::render_root(ui, &mut state, &store);
        });
        out_collapse.textures_delta.clear();
        let (rect_collapse, _) = find_status_card(&out_collapse.shapes);
        let h_collapsing = rect_collapse.height();
        assert!(
            h_collapsing > h_off + 0.5 && h_collapsing < h_on - 1.0,
            "mid-collapse height must shrink smoothly (h_off={h_off:.1}, h_collapsing={h_collapsing:.1}, h_on={h_on:.1})"
        );
    }
}
