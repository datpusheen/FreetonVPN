use std::time::Instant;

use egui::{
    self, Color32, CornerRadius, CursorIcon, Margin, Pos2, Rect, RichText, ScrollArea, Sense,
    Stroke, StrokeKind, TextEdit, Ui, Vec2,
};
use freeton_core::game_mode::{
    compute_recommendation, find_game_profile, find_game_server, sort_node_results, GameProfile,
    GameRecommendation, GameRegionGroup, GameServerTarget, NodeGameProbeResult, GAME_CATALOG,
};

use crate::state::{AppState, GameModeStep, ViewDirection};
use crate::ui::m3::{self, M3Icon};
use crate::ui::theme;
use crate::ui::{
    load_status_color, ping_status_color, semibold_font, semibold_text, C_METRIC_GREEN,
    C_METRIC_RED,
};

const VALORANT_LOGO_PNG: &[u8] = include_bytes!("../../assets/games/valorant.png");
const MINECRAFT_LOGO_PNG: &[u8] = include_bytes!("../../assets/games/minecraft.png");
const ROBLOX_LOGO_PNG: &[u8] = include_bytes!("../../assets/games/roblox.png");

pub const GAME_REQUEST_ISSUE_URL: &str =
    "https://github.com/datpusheen/FreetonVPN/issues/new?template=game-request.yml";

fn filtered_sorted_games(query: &str) -> Vec<&'static GameProfile> {
    let needle = query.trim().to_ascii_lowercase();
    let mut games: Vec<&'static GameProfile> = GAME_CATALOG
        .iter()
        .filter(|game| {
            needle.is_empty()
                || game.display_name.to_ascii_lowercase().contains(&needle)
                || game.id.to_ascii_lowercase().contains(&needle)
        })
        .collect();
    games.sort_by(|a, b| {
        a.display_name
            .to_ascii_lowercase()
            .cmp(&b.display_name.to_ascii_lowercase())
            .then_with(|| a.id.cmp(b.id))
    });
    games
}

/// Loads and caches an embedded game logo PNG texture on `ctx`, returning `None` for unknown games.
pub fn game_logo_texture(ctx: &egui::Context, game_id: &str) -> Option<egui::TextureHandle> {
    let (tex_name, png_bytes) = match game_id {
        "valorant" => ("freeton_game_logo_valorant", VALORANT_LOGO_PNG),
        "minecraft" => ("freeton_game_logo_minecraft", MINECRAFT_LOGO_PNG),
        "roblox" => ("freeton_game_logo_roblox", ROBLOX_LOGO_PNG),
        _ => return None,
    };

    let cache_id = egui::Id::unique(tex_name);
    if let Some(handle) = ctx.data(|d| d.get_temp::<egui::TextureHandle>(cache_id)) {
        return Some(handle);
    }

    let color_image = match image::load_from_memory_with_format(png_bytes, image::ImageFormat::Png) {
        Ok(img) => {
            let rgba = img.to_rgba8();
            let (w, h) = rgba.dimensions();
            egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], rgba.as_raw())
        }
        Err(err) => {
            tracing::warn!(game_id, error = %err, "failed to decode embedded game logo PNG");
            return None;
        }
    };

    let handle = ctx.load_texture(tex_name, color_image, egui::TextureOptions::LINEAR);
    ctx.data_mut(|d| d.insert_temp(cache_id, handle.clone()));
    Some(handle)
}

/// Paints a game logo from its embedded PNG asset, falling back to a controller badge for unknown games.
pub fn paint_game_logo(ctx: &egui::Context, p: &egui::Painter, rect: Rect, game_id: &str) {
    if let Some(tex) = game_logo_texture(ctx, game_id) {
        let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
        p.image(tex.id(), rect, uv, Color32::WHITE);
        return;
    }
    let cr = CornerRadius::same((rect.width().min(rect.height()) * 0.24).round().clamp(4.0, 12.0) as u8);
    p.rect_filled(rect, cr, Color32::from_rgb(0x2D, 0x37, 0x48));
    m3::paint_m3_icon(
        p,
        rect.center(),
        rect.width().min(rect.height()) * 0.56,
        M3Icon::Gamepad,
        Color32::WHITE,
        0.0,
    );
}

pub fn render_game_mode_view(ui: &mut Ui, state: &mut AppState) {
    let avail = ui.available_rect_before_wrap();
    let (slide_x, fade_alpha) =
        match state.game_mode_step_transition_progress(Instant::now()) {
            Some(raw_t) => {
                ui.ctx().request_repaint();
                let eased = m3::m3_emphasized_ease(raw_t);
                let dir_sign = match state.game_mode_step_dir {
                    ViewDirection::Forward => 1.0,
                    ViewDirection::Backward => -1.0,
                };
                ((1.0 - eased) * 28.0 * dir_sign, (raw_t / 0.7).clamp(0.0, 1.0))
            }
            None => (0.0, 1.0),
        };

    let step_rect = avail.translate(Vec2::new(slide_x, 0.0));
    let mut step_ui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(step_rect)
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    step_ui.set_clip_rect(avail);
    step_ui.multiply_opacity(fade_alpha);

    match state.game_mode_step {
        GameModeStep::SelectGame => render_select_game_step(&mut step_ui, state),
        GameModeStep::SelectServer => render_select_server_step(&mut step_ui, state),
        GameModeStep::Benchmark => render_benchmark_step(&mut step_ui, state),
    }

    // Reserve the space in the parent UI layout so CentralPanel remains grounded.
    ui.allocate_space(Vec2::new(avail.width(), avail.height()));
}

fn render_wizard_header(
    ui: &mut Ui,
    id_salt: &str,
    game_logo_id: Option<&str>,
    title: &str,
    subtitle: &str,
    step_badge: &str,
    animations_enabled: bool,
) -> bool {
    let pal = theme::palette(ui.ctx());
    let mut go_back = false;

    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        let back_resp = m3::m3_icon_button(
            ui,
            id_salt,
            M3Icon::ArrowBack,
            30.0,
            pal.on_surface_variant,
            pal.on_surface,
            pal.on_surface,
            0.0,
            animations_enabled,
        );
        if back_resp.clicked() {
            go_back = true;
        }

        if let Some(gid) = game_logo_id {
            let (logo_rect, _) = ui.allocate_exact_size(Vec2::splat(24.0), Sense::hover());
            paint_game_logo(ui.ctx(), ui.painter(), logo_rect, gid);
        }

        let badge_galley = ui.painter().layout_no_wrap(
            step_badge.to_owned(),
            semibold_font(ui.ctx(), 10.2),
            pal.on_secondary_container,
        );
        let badge_w = badge_galley.size().x + 16.0;
        let text_max_w = (ui.available_width() - badge_w - 8.0).max(80.0);

        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 1.0;
            ui.set_max_width(text_max_w);
            ui.add(
                egui::Label::new(semibold_text(ui.ctx(), title, 14.2, pal.on_surface)).truncate(),
            );
            ui.add(
                egui::Label::new(
                    RichText::new(subtitle)
                        .size(10.5)
                        .color(pal.on_surface_variant),
                )
                .truncate(),
            );
        });

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let (badge_rect, _) =
                ui.allocate_exact_size(Vec2::new(badge_w, 22.0), Sense::hover());
            let p = ui.painter();
            p.rect_filled(badge_rect, CornerRadius::same(11), pal.secondary_container);
            p.galley(
                Pos2::new(
                    badge_rect.center().x - badge_galley.size().x * 0.5,
                    badge_rect.center().y - badge_galley.size().y * 0.5,
                ),
                badge_galley,
                pal.on_secondary_container,
            );
        });
    });

    go_back
}

fn render_select_game_step(ui: &mut Ui, state: &mut AppState) {
    let pal = theme::palette(ui.ctx());
    let anim = state.client_config.animations_enabled;

    if render_wizard_header(
        ui,
        "gm_back_step1",
        None,
        "Chế độ Game",
        "Chọn game để tìm node ping thấp nhất",
        "Bước 1/3",
        anim,
    ) {
        state.game_mode_go_back();
        return;
    }

    ui.add_space(8.0);

    m3::m3_surface_card(
        ui,
        pal.surface_container_high,
        18,
        Margin::symmetric(12, 7),
        |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                let (search_icon_rect, _) =
                    ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
                m3::paint_m3_icon(
                    ui.painter(),
                    search_icon_rect.center(),
                    14.0,
                    M3Icon::Search,
                    pal.on_surface_variant,
                    0.0,
                );
                let clear_w = if state.game_mode_search_query.is_empty() {
                    0.0
                } else {
                    20.0
                };
                let input_w = (ui.available_width() - clear_w - 8.0).max(80.0);
                ui.add_sized(
                    Vec2::new(input_w, 22.0),
                    TextEdit::singleline(&mut state.game_mode_search_query)
                        .frame(egui::Frame::NONE)
                        .hint_text("Tìm game...")
                        .text_color(pal.on_surface),
                );
                if !state.game_mode_search_query.is_empty()
                    && m3::m3_icon_button(
                        ui,
                        "gm_game_search_clear",
                        M3Icon::Close,
                        20.0,
                        pal.on_surface_variant,
                        pal.on_surface,
                        pal.on_surface,
                        0.0,
                        anim,
                    )
                    .clicked()
                {
                    state.game_mode_search_query.clear();
                }
            });
        },
    );

    ui.add_space(8.0);

    let mut chosen_game: Option<&'static str> = None;
    let mut open_issue = false;
    let games = filtered_sorted_games(&state.game_mode_search_query);

    ScrollArea::vertical()
        .id_salt("gm_game_list_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 8.0;
            if games.is_empty() {
                m3::m3_surface_card(
                    ui,
                    pal.surface_container,
                    14,
                    Margin::symmetric(14, 16),
                    |ui| {
                        ui.set_width(ui.available_width());
                        ui.vertical_centered(|ui| {
                            ui.label(
                                RichText::new("Không tìm thấy game phù hợp")
                                    .size(11.2)
                                    .color(pal.on_surface_variant),
                            );
                        });
                    },
                );
            } else {
                for game in &games {
                    if render_game_card_button(ui, game, state.game_mode_game_id == game.id, anim) {
                        chosen_game = Some(game.id);
                    }
                }
            }

            ui.add_space(2.0);
            if render_request_game_button(ui, anim) {
                open_issue = true;
            }
        });

    if let Some(game_id) = chosen_game {
        state.select_game_mode_game(game_id);
    } else if open_issue {
        crate::ui::open_external_url(GAME_REQUEST_ISSUE_URL);
    }
}

fn render_request_game_button(ui: &mut Ui, animations_enabled: bool) -> bool {
    let pal = theme::palette(ui.ctx());
    let w = ui.available_width().max(180.0);
    let h = 44.0;
    let (rect, response) = ui.allocate_exact_size(Vec2::new(w, h), Sense::click());
    let response = response.on_hover_cursor(CursorIcon::PointingHand);

    let dur = if animations_enabled { 0.14 } else { 0.0 };
    let hover_t = ui
        .ctx()
        .animate_bool_with_time(response.id.with("hover"), response.hovered(), dur);
    let fill = theme::state_layer(pal.surface_container_low, pal.primary, 0.08 * hover_t);
    let border = crate::ui::lerp_color(pal.outline_variant, pal.primary, hover_t);

    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        let cr = CornerRadius::same(14);
        p.rect_filled(rect, cr, fill);
        p.rect_stroke(rect, cr, Stroke::new(1.0, border), StrokeKind::Inside);
        m3::paint_m3_ripple(ui, rect, cr, &response, pal.primary, animations_enabled);

        let chevron_center = Pos2::new(rect.right() - 16.0, rect.center().y);
        m3::paint_m3_icon(
            p,
            chevron_center,
            13.0,
            M3Icon::ChevronRight,
            pal.primary,
            0.0,
        );

        let cta_galley = p.layout_no_wrap(
            "Yêu cầu thêm game".to_owned(),
            semibold_font(ui.ctx(), 11.2),
            pal.primary,
        );
        let cta_x = chevron_center.x - 10.0 - cta_galley.size().x;
        let cta_y = rect.center().y - cta_galley.size().y * 0.5;

        let left_x = rect.left() + 14.0;
        let max_left_w = (cta_x - 8.0 - left_x).max(40.0);
        let prompt_galley = p.layout(
            "Không thấy game bạn cần?".to_owned(),
            egui::FontId::proportional(11.0),
            pal.on_surface_variant,
            max_left_w,
        );
        let prompt_y = rect.center().y - prompt_galley.size().y * 0.5;

        p.galley(Pos2::new(left_x, prompt_y), prompt_galley, pal.on_surface_variant);
        p.galley(Pos2::new(cta_x, cta_y), cta_galley, pal.primary);
    }

    response.clicked()
}

fn render_game_card_button(
    ui: &mut Ui,
    game: &GameProfile,
    selected: bool,
    animations_enabled: bool,
) -> bool {
    let pal = theme::palette(ui.ctx());
    let w = ui.available_width().max(180.0);
    let h = 68.0;
    let (rect, response) = ui.allocate_exact_size(Vec2::new(w, h), Sense::click());
    let response = response.on_hover_cursor(CursorIcon::PointingHand);

    let dur = if animations_enabled { 0.14 } else { 0.0 };
    let hover_t = ui
        .ctx()
        .animate_bool_with_time(response.id.with("hover"), response.hovered(), dur);
    let base_bg = if selected {
        pal.surface_container_high
    } else {
        pal.surface_container
    };
    let fill = theme::state_layer(base_bg, pal.on_surface, 0.08 * hover_t);
    let border = if selected {
        pal.primary
    } else {
        crate::ui::lerp_color(pal.outline_variant, pal.outline, hover_t)
    };

    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        let cr = CornerRadius::same(16);
        p.rect_filled(rect, cr, fill);
        p.rect_stroke(
            rect,
            cr,
            Stroke::new(if selected { 1.4 } else { 1.0 }, border),
            StrokeKind::Inside,
        );
        m3::paint_m3_ripple(ui, rect, cr, &response, pal.primary, animations_enabled);

        let logo_rect = Rect::from_center_size(
            Pos2::new(rect.left() + 33.0, rect.center().y),
            Vec2::splat(42.0),
        );
        paint_game_logo(ui.ctx(), p, logo_rect, game.id);

        let chevron_center = Pos2::new(rect.right() - 20.0, rect.center().y);
        m3::paint_m3_icon(
            p,
            chevron_center,
            15.0,
            M3Icon::ChevronRight,
            pal.on_surface_variant,
            0.0,
        );

        let title_x = logo_rect.right() + 12.0;
        let max_text_w = (chevron_center.x - 14.0 - title_x).max(60.0);
        let title_galley = p.layout(
            game.display_name.to_owned(),
            semibold_font(ui.ctx(), 14.0),
            pal.on_surface,
            max_text_w,
        );
        let sub_galley = p.layout(
            format!("{} cụm server", game.servers.len()),
            egui::FontId::proportional(10.8),
            pal.on_surface_variant,
            max_text_w,
        );
        let total_h = title_galley.size().y + 3.0 + sub_galley.size().y;
        let top_y = rect.center().y - total_h * 0.5;
        p.galley(Pos2::new(title_x, top_y), title_galley, pal.on_surface);
        p.galley(
            Pos2::new(title_x, top_y + 18.0),
            sub_galley,
            pal.on_surface_variant,
        );
    }

    response.clicked()
}

fn render_select_server_step(ui: &mut Ui, state: &mut AppState) {
    let pal = theme::palette(ui.ctx());
    let anim = state.client_config.animations_enabled;
    let game = find_game_profile(&state.game_mode_game_id).unwrap_or(&GAME_CATALOG[0]);

    if render_wizard_header(
        ui,
        "gm_back_step2",
        Some(game.id),
        &format!("{} • Chọn Server", game.display_name),
        "Chọn cụm máy chủ muốn đo ping",
        "Bước 2/3",
        anim,
    ) {
        state.game_mode_go_back();
        return;
    }

    let first_region = game.servers.first().map(|s| s.region);
    let has_multiple_regions = game.servers.iter().any(|s| Some(s.region) != first_region);

    if has_multiple_regions {
        ui.add_space(8.0);

        // Region filter chips
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 5.0;
            let filters: [(Option<GameRegionGroup>, &str); 4] = [
                (Some(GameRegionGroup::Asia), "Châu Á"),
                (Some(GameRegionGroup::Europe), "Châu Âu"),
                (Some(GameRegionGroup::Americas), "Châu Mỹ"),
                (None, "Tất cả"),
            ];
            for (region_opt, label) in filters {
                let selected = state.game_mode_region_filter == region_opt;
                if m3::m3_filter_chip(ui, label, selected, None, 26.0, anim).clicked() {
                    state.game_mode_region_filter = region_opt;
                }
            }
        });
    }

    ui.add_space(8.0);

    let mut chosen_server: Option<&'static str> = None;
    ScrollArea::vertical()
        .id_salt("gm_server_list_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            for server in game.servers {
                if let Some(region) = state.game_mode_region_filter {
                    if server.region != region {
                        continue;
                    }
                }
                let selected = state.game_mode_server_id == server.id;
                if render_server_card_button(ui, server, selected, anim) {
                    chosen_server = Some(server.id);
                }
            }

            if ui.available_height() > 24.0 {
                ui.add_space(4.0);
                ui.label(
                    RichText::new("Mẹo: bấm trực tiếp vào cụm server để tự động bắt đầu đo.")
                        .size(10.2)
                        .color(pal.on_surface_variant),
                );
            }
        });

    if let Some(server_id) = chosen_server {
        state.select_game_mode_server_and_start(server_id);
    }
}

fn render_server_card_button(
    ui: &mut Ui,
    server: &GameServerTarget,
    selected: bool,
    animations_enabled: bool,
) -> bool {
    let pal = theme::palette(ui.ctx());
    let w = ui.available_width().max(180.0);
    let h = 50.0;
    let (rect, response) = ui.allocate_exact_size(Vec2::new(w, h), Sense::click());
    let response = response.on_hover_cursor(CursorIcon::PointingHand);

    let dur = if animations_enabled { 0.14 } else { 0.0 };
    let hover_t = ui
        .ctx()
        .animate_bool_with_time(response.id.with("hover"), response.hovered(), dur);
    let base_bg = if selected {
        pal.surface_container_high
    } else {
        pal.surface_container
    };
    let fill = theme::state_layer(base_bg, pal.on_surface, 0.08 * hover_t);
    let border = if selected {
        pal.primary
    } else {
        crate::ui::lerp_color(pal.outline_variant, pal.outline, hover_t)
    };

    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        let cr = CornerRadius::same(13);
        p.rect_filled(rect, cr, fill);
        p.rect_stroke(
            rect,
            cr,
            Stroke::new(if selected { 1.3 } else { 1.0 }, border),
            StrokeKind::Inside,
        );
        m3::paint_m3_ripple(ui, rect, cr, &response, pal.primary, animations_enabled);

        let chevron_center = Pos2::new(rect.right() - 18.0, rect.center().y);
        m3::paint_m3_icon(
            p,
            chevron_center,
            14.0,
            M3Icon::ChevronRight,
            pal.on_surface_variant,
            0.0,
        );

        let hint_galley = p.layout_no_wrap(
            "Đo ngay".to_owned(),
            semibold_font(ui.ctx(), 10.2),
            if selected {
                pal.primary
            } else {
                pal.on_surface_variant
            },
        );
        let hint_x = chevron_center.x - 12.0 - hint_galley.size().x;
        p.galley(
            Pos2::new(hint_x, rect.center().y - hint_galley.size().y * 0.5),
            hint_galley,
            pal.on_surface_variant,
        );

        let left_x = rect.left() + 12.0;
        let max_text_w = (hint_x - 10.0 - left_x).max(60.0);

        let name_galley = p.layout(
            server.display_name.to_owned(),
            semibold_font(ui.ctx(), 12.8),
            pal.on_surface,
            max_text_w,
        );
        let mut sub_job = egui::text::LayoutJob::simple_singleline(
            format!("{} • {}", server.region.display_label(), server.probe_host),
            egui::FontId::proportional(10.0),
            pal.on_surface_variant,
        );
        sub_job.wrap.max_width = max_text_w;
        sub_job.wrap.max_rows = 1;
        sub_job.wrap.break_anywhere = true;
        let sub_galley = p.layout_job(sub_job);

        let top_y = rect.center().y - 16.0;
        p.galley(Pos2::new(left_x, top_y), name_galley, pal.on_surface);
        p.galley(
            Pos2::new(left_x, top_y + 17.0),
            sub_galley,
            pal.on_surface_variant,
        );
    }

    response.clicked()
}

fn render_benchmark_step(ui: &mut Ui, state: &mut AppState) {
    let pal = theme::palette(ui.ctx());
    let anim = state.client_config.animations_enabled;
    let game = find_game_profile(&state.game_mode_game_id).unwrap_or(&GAME_CATALOG[0]);
    let server = find_game_server(game.id, &state.game_mode_server_id).unwrap_or(&game.servers[0]);

    if render_wizard_header(
        ui,
        "gm_back_step3",
        Some(game.id),
        &format!("{} • {}", game.display_name, server.display_name),
        &format!("{} ({})", server.region.display_label(), server.probe_host),
        "Bước 3/3",
        anim,
    ) {
        state.game_mode_go_back();
        return;
    }

    ui.add_space(8.0);

    let mut action_connect: Option<freeton_core::api::ServerNode> = None;
    let mut action_start_scan = false;
    let mut action_cancel_scan = false;
    let mut action_disconnect_and_scan = false;

    ScrollArea::vertical()
        .id_salt("gm_benchmark_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 8.0;

            if state.game_mode_pending_scan_after_disconnect {
                m3::m3_surface_card(
                    ui,
                    pal.surface_container,
                    14,
                    Margin::symmetric(12, 10),
                    |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(semibold_text(
                            ui.ctx(),
                            "Đang ngắt VPN để chuẩn bị đo...",
                            12.0,
                            pal.primary,
                        ));
                    },
                );
            } else if state.tunnel_running && !state.game_mode_scanning {
                m3::m3_surface_card(
                    ui,
                    pal.surface_container_high,
                    14,
                    Margin::symmetric(12, 10),
                    |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(semibold_text(
                            ui.ctx(),
                            "VPN đang bật",
                            12.4,
                            crate::ui::C_METRIC_YELLOW,
                        ));
                        ui.add_space(2.0);
                        ui.label(
                            RichText::new(
                                "Cần ngắt VPN trước để đo chính xác đường truyền trực tiếp và từng node.",
                            )
                            .size(10.6)
                            .color(pal.on_surface_variant),
                        );
                        ui.add_space(8.0);
                        if m3::m3_tonal_button(
                            ui,
                            Some(M3Icon::Refresh),
                            "Ngắt VPN & đo ngay",
                            Some(ui.available_width()),
                            32.0,
                            pal.primary_container,
                            pal.on_primary_container,
                            pal.on_primary_container,
                            anim,
                        )
                        .clicked()
                        {
                            action_disconnect_and_scan = true;
                        }
                    },
                );
            }

            if let Some(err) = state.game_mode_error.as_deref() {
                m3::m3_surface_card(
                    ui,
                    pal.error_container,
                    14,
                    Margin::symmetric(12, 10),
                    |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(semibold_text(ui.ctx(), err, 11.2, pal.on_error_container));
                        if !state.game_mode_scanning && !state.tunnel_running {
                            ui.add_space(6.0);
                            if m3::m3_tonal_button(
                                ui,
                                Some(M3Icon::Refresh),
                                "Thử đo lại",
                                Some(ui.available_width()),
                                30.0,
                                pal.surface_container,
                                pal.on_surface,
                                pal.on_surface,
                                anim,
                            )
                            .clicked()
                            {
                                action_start_scan = true;
                            }
                        }
                    },
                );
            }

            if state.game_mode_scanning {
                m3::m3_surface_card(
                    ui,
                    pal.surface_container,
                    14,
                    Margin::symmetric(12, 10),
                    |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            let text_w = (ui.available_width() - 84.0).max(100.0);
                            ui.vertical(|ui| {
                                ui.set_max_width(text_w);
                                ui.add(
                                    egui::Label::new(semibold_text(
                                        ui.ctx(),
                                        if state.game_mode_status_text.is_empty() {
                                            "Đang khởi tạo bài đo..."
                                        } else {
                                            &state.game_mode_status_text
                                        },
                                        11.6,
                                        pal.on_surface,
                                    ))
                                    .truncate(),
                                );
                                if state.game_mode_progress_total > 0 {
                                    ui.label(
                                        RichText::new(format!(
                                            "Tiến độ: {}/{} bước",
                                            state.game_mode_progress_done,
                                            state.game_mode_progress_total
                                        ))
                                        .size(10.2)
                                        .color(pal.on_surface_variant),
                                    );
                                }
                            });
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if m3::m3_tonal_button(
                                        ui,
                                        Some(M3Icon::Close),
                                        "Dừng đo",
                                        Some(78.0),
                                        28.0,
                                        pal.surface_container_highest,
                                        pal.on_surface,
                                        pal.on_surface,
                                        anim,
                                    )
                                    .clicked()
                                    {
                                        action_cancel_scan = true;
                                    }
                                },
                            );
                        });

                        let frac = if state.game_mode_progress_total > 0 {
                            (state.game_mode_progress_done as f32
                                / state.game_mode_progress_total as f32)
                                .clamp(0.08, 1.0)
                        } else {
                            0.12
                        };
                        ui.add_space(6.0);
                        m3::m3_progress_bar(
                            ui,
                            egui::Id::unique("freeton_game_mode_progress_frac")
                                .with(state.game_mode_generation),
                            frac,
                            5.0,
                            pal.surface_container_highest,
                            pal.primary,
                            state.game_mode_scanning,
                            anim,
                            state.window_visible,
                        );
                    },
                );
            } else if state.game_mode_direct.is_none()
                && state.game_mode_results.is_empty()
                && !state.tunnel_running
                && !state.game_mode_pending_scan_after_disconnect
                && state.game_mode_error.is_none()
            {
                m3::m3_surface_card(
                    ui,
                    pal.surface_container,
                    14,
                    Margin::symmetric(12, 12),
                    |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(semibold_text(
                            ui.ctx(),
                            &format!("Sẵn sàng đo tới {}", server.display_name),
                            12.4,
                            pal.on_surface,
                        ));
                        ui.add_space(3.0);
                        ui.label(
                            RichText::new(
                                "App sẽ đo ping khi tắt VPN rồi đo lần lượt qua các node WireGuard tốt nhất.",
                            )
                            .size(10.6)
                            .color(pal.on_surface_variant),
                        );
                        ui.add_space(8.0);
                        if m3::m3_tonal_button(
                            ui,
                            Some(M3Icon::Refresh),
                            "Bắt đầu đo",
                            Some(ui.available_width()),
                            32.0,
                            pal.primary_container,
                            pal.on_primary_container,
                            pal.on_primary_container,
                            anim,
                        )
                        .clicked()
                        {
                            action_start_scan = true;
                        }
                    },
                );
            }

            let mut sorted = state.game_mode_results.clone();
            sort_node_results(&mut sorted);

            if let Some(direct) = state.game_mode_direct.as_ref() {
                let rec = compute_recommendation(direct, &sorted);
                match rec {
                    GameRecommendation::UseVpn {
                        node_index,
                        ping_ms,
                        delta_ms,
                    } => {
                        if let Some(best) = sorted.get(node_index) {
                            m3::m3_surface_card(
                                ui,
                                pal.surface_container_high,
                                16,
                                Margin::symmetric(12, 11),
                                |ui| {
                                    ui.set_width(ui.available_width());
                                    ui.label(semibold_text(
                                        ui.ctx(),
                                        &format!("Nên bật VPN • {}", best.server.name),
                                        13.2,
                                        C_METRIC_GREEN,
                                    ));
                                    ui.add_space(2.0);
                                    let direct_str = direct
                                        .median_ms
                                        .map(|ms| format!("{ms:.0} ms"))
                                        .unwrap_or_else(|| "lỗi".to_owned());
                                    ui.label(
                                        RichText::new(format!(
                                            "Qua node: {ping_ms:.0} ms  •  Không VPN: {direct_str}  (giảm {delta_ms:.0} ms)"
                                        ))
                                        .size(11.0)
                                        .color(pal.on_surface_variant),
                                    );
                                    if !state.game_mode_scanning {
                                        ui.add_space(8.0);
                                        if state.is_connecting_vpn {
                                            m3::m3_disabled_button(
                                                ui,
                                                "Đang kết nối VPN...",
                                                Some(ui.available_width()),
                                                32.0,
                                            );
                                        } else if m3::m3_tonal_button(
                                            ui,
                                            Some(M3Icon::Check),
                                            &format!("Kết nối {}", best.server.name),
                                            Some(ui.available_width()),
                                            32.0,
                                            pal.primary_container,
                                            pal.on_primary_container,
                                            pal.on_primary_container,
                                            anim,
                                        )
                                        .clicked()
                                        {
                                            action_connect = Some(best.server.clone());
                                        }
                                    }
                                },
                            );
                        }
                    }
                    GameRecommendation::KeepDirect {
                        direct_ms,
                        best_vpn_ms,
                        delta_ms,
                    } => {
                        m3::m3_surface_card(
                            ui,
                            pal.surface_container_high,
                            16,
                            Margin::symmetric(12, 11),
                            |ui| {
                                ui.set_width(ui.available_width());
                                ui.label(semibold_text(
                                    ui.ctx(),
                                    &format!("Không cần bật VPN ({direct_ms:.0} ms)"),
                                    13.0,
                                    C_METRIC_GREEN,
                                ));
                                ui.add_space(2.0);
                                let detail = match (best_vpn_ms, delta_ms) {
                                    (Some(vpn_ms), Some(d)) => format!(
                                        "Kết nối trực tiếp nhanh hơn node tốt nhất ({vpn_ms:.0} ms, +{:.0} ms)",
                                        d.abs()
                                    ),
                                    _ => "Chưa có node VPN nào nhanh hơn kết nối trực tiếp.".to_owned(),
                                };
                                ui.label(
                                    RichText::new(detail).size(10.8).color(pal.on_surface_variant),
                                );
                            },
                        );
                    }
                    GameRecommendation::NoReachablePath => {
                        m3::m3_surface_card(
                            ui,
                            pal.surface_container,
                            14,
                            Margin::symmetric(12, 10),
                            |ui| {
                                ui.set_width(ui.available_width());
                                ui.label(semibold_text(
                                    ui.ctx(),
                                    "Chưa đo được đường truyền tới server game",
                                    12.0,
                                    C_METRIC_RED,
                                ));
                            },
                        );
                    }
                }

                // Direct baseline comparison card
                m3::m3_surface_card(
                    ui,
                    pal.surface_container_low,
                    12,
                    Margin::symmetric(12, 8),
                    |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            ui.label(semibold_text(
                                ui.ctx(),
                                "Không bật VPN (Direct)",
                                11.4,
                                pal.on_surface,
                            ));
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if let Some(ms) = direct.median_ms {
                                        let jitter = direct
                                            .jitter_ms
                                            .map(|j| format!(" (±{j:.0})"))
                                            .unwrap_or_default();
                                        ui.label(semibold_text(
                                            ui.ctx(),
                                            &format!("{ms:.0} ms{jitter}"),
                                            11.4,
                                            ping_status_color(Some(ms)),
                                        ));
                                    } else {
                                        ui.label(semibold_text(
                                            ui.ctx(),
                                            direct.error.as_deref().unwrap_or("Không phản hồi"),
                                            11.0,
                                            C_METRIC_RED,
                                        ));
                                    }
                                },
                            );
                        });
                    },
                );
            }

            if !state.game_mode_scanning
                && !state.tunnel_running
                && (state.game_mode_direct.is_some() || !sorted.is_empty())
            {
                ui.horizontal(|ui| {
                    ui.label(semibold_text(
                        ui.ctx(),
                        &format!("Kết quả từng node ({})", sorted.len()),
                        11.6,
                        pal.on_surface_variant,
                    ));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if m3::m3_tonal_button(
                            ui,
                            Some(M3Icon::Refresh),
                            "Đo lại",
                            Some(86.0),
                            26.0,
                            pal.surface_container_high,
                            pal.on_surface,
                            pal.on_surface,
                            anim,
                        )
                        .clicked()
                        {
                            action_start_scan = true;
                        }
                    });
                });
            }

            let direct_ms = state.game_mode_direct.as_ref().and_then(|d| d.median_ms);
            for (idx, item) in sorted.iter().enumerate() {
                if render_node_result_row(
                    ui,
                    idx + 1,
                    item,
                    direct_ms,
                    !state.game_mode_scanning && !state.is_connecting_vpn,
                    anim,
                ) {
                    action_connect = Some(item.server.clone());
                }
            }
        });

    if action_cancel_scan {
        state.cancel_game_benchmark();
    } else if action_disconnect_and_scan {
        state.disconnect_and_start_game_benchmark();
    } else if action_start_scan {
        state.start_game_benchmark();
    } else if let Some(node) = action_connect {
        state.select_and_connect_server(node);
    }
}

fn render_node_result_row(
    ui: &mut Ui,
    rank: usize,
    item: &NodeGameProbeResult,
    direct_ms: Option<f64>,
    can_connect: bool,
    animations_enabled: bool,
) -> bool {
    let pal = theme::palette(ui.ctx());
    let mut clicked_connect = false;

    m3::m3_surface_card(
        ui,
        pal.surface_container,
        12,
        Margin::symmetric(10, 8),
        |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                let right_reserve = if item.median_ms.is_some() && can_connect {
                    138.0
                } else {
                    82.0
                };
                let left_w = (ui.available_width() - right_reserve).max(90.0);

                ui.vertical(|ui| {
                    ui.set_max_width(left_w);
                    ui.spacing_mut().item_spacing.y = 1.0;
                    ui.add(
                        egui::Label::new(semibold_text(
                            ui.ctx(),
                            &format!("#{rank} {}", item.server.name),
                            11.6,
                            pal.on_surface,
                        ))
                        .truncate(),
                    );
                    let load_str = item
                        .server
                        .load
                        .map(|l| format!("Tải {l:.0}%"))
                        .unwrap_or_else(|| "Tải --".to_owned());
                    ui.label(
                        RichText::new(format!("{} • {load_str}", item.server.entry_country))
                            .size(10.0)
                            .color(load_status_color(item.server.load)),
                    );
                });

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    if let Some(ms) = item.median_ms {
                        if can_connect
                            && m3::m3_tonal_button(
                                ui,
                                None,
                                "Kết nối",
                                Some(62.0),
                                26.0,
                                pal.secondary_container,
                                pal.on_secondary_container,
                                pal.on_secondary_container,
                                animations_enabled,
                            )
                            .clicked()
                        {
                            clicked_connect = true;
                        }
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 0.0;
                            ui.label(semibold_text(
                                ui.ctx(),
                                &format!("{ms:.0} ms"),
                                11.6,
                                ping_status_color(Some(ms)),
                            ));
                            if let Some(d_ms) = direct_ms {
                                let diff = ms - d_ms;
                                let (txt, col) = if diff < 0.0 {
                                    (format!("{diff:.0} ms"), C_METRIC_GREEN)
                                } else {
                                    (format!("+{diff:.0} ms"), C_METRIC_RED)
                                };
                                ui.label(RichText::new(txt).size(9.8).color(col));
                            }
                        });
                    } else {
                        ui.label(semibold_text(
                            ui.ctx(),
                            item.error.as_deref().unwrap_or("Thất bại"),
                            10.2,
                            C_METRIC_RED,
                        ));
                    }
                });
            });
        },
    );

    clicked_connect
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::AppView;
    use freeton_core::api::ServerNode;
    use freeton_core::game_mode::{DirectProbeResult, NodeGameProbeResult};
    use freeton_core::storage::{ClientConfig, CredentialStore, StorageError};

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

    fn make_node(name: &str, country: &str, load: Option<f64>) -> ServerNode {
        ServerNode {
            name: name.to_owned(),
            country: country.to_owned(),
            entry_country: country.to_owned(),
            load,
            ..ServerNode::default()
        }
    }

    fn assert_game_mode_fits(mut state: AppState, label: &str) {
        state.current_view = AppView::GameMode;
        state.view_transition_started = None;
        state.game_mode_step_transition_started = None;

        let ctx = egui::Context::default();
        let store = NoopStore;
        let raw_input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(
                Pos2::ZERO,
                Vec2::new(crate::ui::WINDOW_WIDTH, crate::ui::WINDOW_HEIGHT),
            )),
            ..Default::default()
        };

        let mut out = ctx.run_ui(raw_input.clone(), |ui| {
            crate::ui::render_root(ui, &mut state, &store);
        });
        out.textures_delta.clear();
        let mut out = ctx.run_ui(raw_input, |ui| {
            crate::ui::render_root(ui, &mut state, &store);
        });
        out.textures_delta.clear();

        let panel_inner_right = crate::ui::WINDOW_WIDTH - 14.0;
        let panel_inner_bottom = crate::ui::WINDOW_HEIGHT - 12.0;
        let mut offenders = Vec::new();

        fn visit(
            shape: &egui::epaint::Shape,
            offenders: &mut Vec<String>,
            max_r: f32,
            max_b: f32,
        ) {
            match shape {
                egui::epaint::Shape::Text(t) => {
                    let rect = t.galley.rect.translate(t.pos.to_vec2());
                    if rect.max.x > max_r + 0.5 || rect.max.y > max_b + 0.5 {
                        offenders.push(format!(
                            "Text({:?}, x={:.1}..{:.1}, y={:.1}..{:.1})",
                            t.galley.text(),
                            rect.min.x,
                            rect.max.x,
                            rect.min.y,
                            rect.max.y
                        ));
                    }
                }
                egui::epaint::Shape::Rect(r) => {
                    if r.rect.width() < crate::ui::WINDOW_WIDTH - 2.0
                        && r.rect.max.x > max_r + 0.5
                    {
                        offenders.push(format!("RectX({:?})", r.rect));
                    }
                    if r.rect.height() < crate::ui::WINDOW_HEIGHT - 2.0
                        && r.rect.max.y > max_b + 0.5
                    {
                        offenders.push(format!("RectY({:?})", r.rect));
                    }
                }
                egui::epaint::Shape::Vec(items) => {
                    for item in items {
                        visit(item, offenders, max_r, max_b);
                    }
                }
                _ => {}
            }
        }

        for clipped in &out.shapes {
            let is_scroll_item = clipped.clip_rect.min.y > 100.0
                && clipped.clip_rect.max.y <= panel_inner_bottom + 1.0
                && matches!(
                    &clipped.shape,
                    egui::epaint::Shape::Rect(_)
                        | egui::epaint::Shape::Text(_)
                        | egui::epaint::Shape::Vec(_)
                );
            if is_scroll_item {
                visit(&clipped.shape, &mut offenders, panel_inner_right, f32::INFINITY);
            } else {
                visit(&clipped.shape, &mut offenders, panel_inner_right, panel_inner_bottom);
            }
        }

        assert!(
            offenders.is_empty(),
            "[{label}] Game Mode UI overflowed 390x610 bounds: {offenders:?}"
        );
    }

    #[test]
    fn test_game_mode_layout_fits_390x610_across_all_states() {
        let base_state = || {
            let mut s = AppState::new(
                true,
                Some("gamer@proton.me".to_owned()),
                ClientConfig::default(),
                None,
                vec![make_node("SG-FREE#1", "SG", Some(24.0))],
            );
            let _ = s.drain_commands();
            s.is_scanning = false;
            s
        };

        // Step 1: SelectGame (unfiltered, filtered, and empty search)
        let mut s1 = base_state();
        s1.game_mode_step = GameModeStep::SelectGame;
        assert_game_mode_fits(s1, "step1_select_game");

        let mut s1_filtered = base_state();
        s1_filtered.game_mode_step = GameModeStep::SelectGame;
        s1_filtered.game_mode_search_query = "rob".to_owned();
        assert_game_mode_fits(s1_filtered, "step1_select_game_filtered");

        let mut s1_empty = base_state();
        s1_empty.game_mode_step = GameModeStep::SelectGame;
        s1_empty.game_mode_search_query = "cs2".to_owned();
        assert_game_mode_fits(s1_empty, "step1_select_game_empty");

        // Step 2: SelectServer (VALORANT)
        let mut s2 = base_state();
        s2.game_mode_step = GameModeStep::SelectServer;
        assert_game_mode_fits(s2, "step2_select_server_valorant");

        // Step 2 & 3: Minecraft (Hypixel)
        let mut s2_mc = base_state();
        s2_mc.game_mode_game_id = "minecraft".to_owned();
        s2_mc.game_mode_server_id = "mc-hypixel".to_owned();
        s2_mc.game_mode_region_filter = None;
        s2_mc.game_mode_step = GameModeStep::SelectServer;
        assert_game_mode_fits(s2_mc, "step2_select_server_minecraft");

        let mut s3_mc = base_state();
        s3_mc.game_mode_game_id = "minecraft".to_owned();
        s3_mc.game_mode_server_id = "mc-hypixel".to_owned();
        s3_mc.game_mode_step = GameModeStep::Benchmark;
        assert_game_mode_fits(s3_mc, "step3_idle_minecraft");

        // Step 2 & 3: Roblox (Singapore)
        let mut s2_rb = base_state();
        s2_rb.game_mode_game_id = "roblox".to_owned();
        s2_rb.game_mode_server_id = "rb-singapore".to_owned();
        s2_rb.game_mode_region_filter = None;
        s2_rb.game_mode_step = GameModeStep::SelectServer;
        assert_game_mode_fits(s2_rb, "step2_select_server_roblox");

        let mut s3_rb = base_state();
        s3_rb.game_mode_game_id = "roblox".to_owned();
        s3_rb.game_mode_server_id = "rb-singapore".to_owned();
        s3_rb.game_mode_step = GameModeStep::Benchmark;
        assert_game_mode_fits(s3_rb, "step3_idle_roblox");

        // Step 3: Benchmark idle
        let mut s3_idle = base_state();
        s3_idle.game_mode_step = GameModeStep::Benchmark;
        assert_game_mode_fits(s3_idle, "step3_idle");

        // Step 3: VPN ON warning guard
        let mut s3_vpn = base_state();
        s3_vpn.game_mode_step = GameModeStep::Benchmark;
        s3_vpn.tunnel_running = true;
        assert_game_mode_fits(s3_vpn, "step3_vpn_on");

        // Step 3: Scanning
        let mut s3_scan = base_state();
        s3_scan.game_mode_step = GameModeStep::Benchmark;
        s3_scan.game_mode_scanning = true;
        s3_scan.game_mode_status_text = "Đang đo qua node SG-FREE#1...".to_owned();
        s3_scan.game_mode_progress_done = 2;
        s3_scan.game_mode_progress_total = 6;
        assert_game_mode_fits(s3_scan, "step3_scanning");

        // Step 3: Recommendation UseVpn
        let mut s3_use = base_state();
        s3_use.game_mode_step = GameModeStep::Benchmark;
        s3_use.game_mode_direct = Some(DirectProbeResult {
            samples_ms: vec![72.0, 74.0, 73.0],
            median_ms: Some(73.0),
            jitter_ms: Some(1.0),
            error: None,
        });
        s3_use.game_mode_results = vec![
            NodeGameProbeResult {
                server: make_node("SG-FREE#1", "SG", Some(24.0)),
                handshake_ms: Some(18.0),
                samples_ms: vec![41.0, 42.0, 40.0],
                median_ms: Some(41.0),
                jitter_ms: Some(1.0),
                error: None,
                attempts: 1,
            },
            NodeGameProbeResult {
                server: make_node("JP-FREE#2", "JP", Some(58.0)),
                handshake_ms: Some(32.0),
                samples_ms: vec![84.0, 86.0, 85.0],
                median_ms: Some(85.0),
                jitter_ms: Some(1.0),
                error: None,
                attempts: 1,
            },
        ];
        assert_game_mode_fits(s3_use, "step3_use_vpn");

        // Step 3: Recommendation KeepDirect
        let mut s3_direct = base_state();
        s3_direct.game_mode_step = GameModeStep::Benchmark;
        s3_direct.game_mode_direct = Some(DirectProbeResult {
            samples_ms: vec![28.0, 29.0, 27.0],
            median_ms: Some(28.0),
            jitter_ms: Some(1.0),
            error: None,
        });
        s3_direct.game_mode_results = vec![NodeGameProbeResult {
            server: make_node("SG-FREE#1", "SG", Some(24.0)),
            handshake_ms: Some(22.0),
            samples_ms: vec![46.0, 47.0, 48.0],
            median_ms: Some(47.0),
            jitter_ms: Some(1.0),
            error: None,
            attempts: 1,
        }];
        assert_game_mode_fits(s3_direct, "step3_keep_direct");
    }

    #[test]
    fn test_embedded_game_logo_pngs_decode_to_square_textures() {
        let ctx = egui::Context::default();
        for game_id in ["valorant", "minecraft", "roblox"] {
            let tex = game_logo_texture(&ctx, game_id)
                .unwrap_or_else(|| panic!("expected embedded PNG texture for '{game_id}'"));
            assert_eq!(tex.size(), [128, 128]);
        }
        assert!(game_logo_texture(&ctx, "unknown-game").is_none());
    }

    #[test]
    fn test_filtered_sorted_games_orders_alphabetically_and_filters() {
        let all_ids: Vec<&str> = filtered_sorted_games("").into_iter().map(|g| g.id).collect();
        assert_eq!(all_ids, vec!["minecraft", "roblox", "valorant"]);

        let val_ids: Vec<&str> = filtered_sorted_games("  VAL ")
            .into_iter()
            .map(|g| g.id)
            .collect();
        assert_eq!(val_ids, vec!["valorant"]);

        let rob_ids: Vec<&str> = filtered_sorted_games("rob").into_iter().map(|g| g.id).collect();
        assert_eq!(rob_ids, vec!["roblox"]);

        assert!(filtered_sorted_games("cs2").is_empty());
    }

    #[test]
    fn test_game_request_issue_url_is_valid_https() {
        let validated = crate::ui::dialogs::validate_https_browser_url(GAME_REQUEST_ISSUE_URL)
            .expect("GAME_REQUEST_ISSUE_URL should pass HTTPS validation");
        assert!(validated.contains("datpusheen/FreetonVPN/issues/new?template=game-request.yml"));
    }
}
