use std::collections::HashMap;
use std::f32::consts::PI;

use egui::{
    Align2, Color32, CornerRadius, CursorIcon, FontId, Pos2, Rect, Sense, Shape, Stroke, Ui, Vec2,
};
use freeton_core::api::ServerNode;
use freeton_core::ping::{get_country_display, sort_and_filter_servers, SortMode};

use crate::ui::globe_data::fallback_country_coords;
use crate::ui::globe_data::land_dots;
use crate::ui::theme::palette;
use crate::ui::{lerp_color, ping_status_color};

const MAX_PITCH_RAD: f32 = 1.134_464; // 65 degrees
const TARGET_ZOOM_ACTIVE: f32 = 1.16;
const FLIGHT_DURATION_SECS: f32 = 0.95;
const ARC_FADE_OUT_SECS: f32 = 0.30;
const LANDING_PULSE_SECS: f32 = 0.80;
const DRAG_CLICK_THRESHOLD_PX: f32 = 5.0;
const MARKER_HIT_RADIUS_PX: f32 = 14.0;
const USER_ORIGIN_HIT_RADIUS_PX: f32 = 12.0;
const IDLE_SPIN_RAD_PER_SEC: f32 = 0.104_72; // ~6 deg/sec
const AUTO_RECENTER_DELAY_SECS: f32 = 2.6;
const RECENTER_RATE_PER_SEC: f32 = 3.2;
const DEFAULT_REST_LAT_DEG: f32 = 16.0;
const DEFAULT_REST_LON_DEG: f32 = 102.0;

pub const C_USER_ORIGIN_BLUE: Color32 = Color32::from_rgb(0x38, 0xbd, 0xf8);
pub const C_NODE_GREYED: Color32 = Color32::from_rgb(0x64, 0x74, 0x8b);
pub const C_WARP_ORANGE: Color32 = Color32::from_rgb(0xF6, 0x82, 0x1F);

pub fn format_server_count_label(count: usize) -> String {
    if count == 1 {
        "1 server".to_owned()
    } else {
        format!("{count} servers")
    }
}

#[derive(Debug, Clone)]
pub struct GlobeCountryMarker {
    pub country_code: String,
    pub display_name: String,
    pub lat: f32,
    pub lon: f32,
    pub server_count: usize,
    pub best_server: ServerNode,
    pub best_ping_ms: Option<f64>,
    pub is_warp: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct ProjectedMarker {
    pub idx: usize,
    pub pos: Pos2,
    pub z: f32,
}

#[derive(Debug, Clone)]
pub enum GlobeAction {
    None,
    ConnectCountry(ServerNode),
}

pub struct GlobeRenderInputs<'a> {
    pub servers: &'a [ServerNode],
    pub selected_server: Option<&'a ServerNode>,
    pub connected_server: Option<&'a ServerNode>,
    pub user_origin: (f32, f32),
    pub user_country: Option<&'a str>,
    pub is_connecting: bool,
    pub is_disconnecting: bool,
    pub tunnel_running: bool,
    pub tunnel_verified: bool,
    pub animations_enabled: bool,
    pub window_visible: bool,
}

#[derive(Debug, Clone)]
pub struct GlobeFlight {
    pub origin: (f32, f32),
    pub target: (f32, f32),
    pub target_country: String,
    pub progress: f32,
    pub landing_pulse: f32,
    pub start_yaw: f32,
    pub start_pitch: f32,
    pub start_zoom: f32,
    pub camera_locked: bool,
}

#[derive(Debug, Clone)]
pub struct GlobeState {
    pub yaw: f32,
    pub pitch: f32,
    pub zoom: f32,
    pub vel_yaw: f32,
    pub vel_pitch: f32,
    pub flight: Option<GlobeFlight>,
    pub arc_alpha: f32,
    pub last_synced_target: Option<String>,
    pub was_active_tunnel: bool,
    pub drag_distance: f32,
    pub is_dragging: bool,
    pub was_pointer_down: bool,
    pub user_interacted: bool,
    pub idle_since_interaction: f32,
    pub last_frame_time: Option<f64>,
}

impl Default for GlobeState {
    fn default() -> Self {
        let (yaw, pitch) = camera_angles_for_lat_lon(DEFAULT_REST_LAT_DEG, DEFAULT_REST_LON_DEG);
        Self {
            yaw,
            pitch,
            zoom: 1.0,
            vel_yaw: 0.0,
            vel_pitch: 0.0,
            flight: None,
            arc_alpha: 0.0,
            last_synced_target: None,
            was_active_tunnel: false,
            drag_distance: 0.0,
            is_dragging: false,
            was_pointer_down: false,
            user_interacted: false,
            idle_since_interaction: 0.0,
            last_frame_time: None,
        }
    }
}

pub fn lat_lon_to_unit(lat_deg: f32, lon_deg: f32) -> [f32; 3] {
    let lat = lat_deg.to_radians();
    let lon = lon_deg.to_radians();
    let cos_lat = lat.cos();
    [cos_lat * lon.sin(), lat.sin(), cos_lat * lon.cos()]
}

pub fn rotate_point(p: [f32; 3], yaw: f32, pitch: f32) -> [f32; 3] {
    let (sy, cy) = yaw.sin_cos();
    let (sp, cp) = pitch.sin_cos();

    let x1 = p[0] * cy + p[2] * sy;
    let z1 = -p[0] * sy + p[2] * cy;

    let y2 = p[1] * cp - z1 * sp;
    let z2 = p[1] * sp + z1 * cp;

    [x1, y2, z2]
}

fn normalize_angle(mut angle: f32) -> f32 {
    while angle > PI {
        angle -= 2.0 * PI;
    }
    while angle < -PI {
        angle += 2.0 * PI;
    }
    angle
}

pub fn shortest_angle_delta(from: f32, to: f32) -> f32 {
    normalize_angle(to - from)
}

pub fn camera_angles_for_lat_lon(lat_deg: f32, lon_deg: f32) -> (f32, f32) {
    let yaw = normalize_angle(-lon_deg.to_radians());
    let pitch = lat_deg.to_radians().clamp(-MAX_PITCH_RAD, MAX_PITCH_RAD);
    (yaw, pitch)
}

fn normalize_vec3(v: [f32; 3]) -> [f32; 3] {
    let len_sq = v[0] * v[0] + v[1] * v[1] + v[2] * v[2];
    if !len_sq.is_finite() || len_sq <= 1e-12 {
        return [0.0, 0.0, 1.0];
    }
    let inv = len_sq.sqrt().recip();
    [v[0] * inv, v[1] * inv, v[2] * inv]
}

pub fn slerp_arc_points(
    origin: (f32, f32),
    target: (f32, f32),
    segments: usize,
    max_lift: f32,
) -> Vec<[f32; 3]> {
    let steps = segments.max(1);
    let a = normalize_vec3(lat_lon_to_unit(origin.0, origin.1));
    let b = normalize_vec3(lat_lon_to_unit(target.0, target.1));
    let dot = (a[0] * b[0] + a[1] * b[1] + a[2] * b[2]).clamp(-1.0, 1.0);
    let omega = dot.acos();
    let lift = if omega < 1e-4 {
        0.0
    } else {
        max_lift.max(0.0) * (omega / PI).clamp(0.22, 1.0)
    };

    let ortho = if dot < -0.9995 {
        let up = if a[1].abs() > 0.9 {
            [1.0_f32, 0.0, 0.0]
        } else {
            [0.0_f32, 1.0, 0.0]
        };
        normalize_vec3([
            a[1] * up[2] - a[2] * up[1],
            a[2] * up[0] - a[0] * up[2],
            a[0] * up[1] - a[1] * up[0],
        ])
    } else {
        [0.0, 1.0, 0.0]
    };

    let mut out = Vec::with_capacity(steps + 1);
    for i in 0..=steps {
        let u = i as f32 / steps as f32;
        let base = if dot > 0.9995 {
            normalize_vec3([
                a[0] + (b[0] - a[0]) * u,
                a[1] + (b[1] - a[1]) * u,
                a[2] + (b[2] - a[2]) * u,
            ])
        } else if dot < -0.9995 {
            let ang = PI * u;
            let (s, c) = ang.sin_cos();
            normalize_vec3([
                a[0] * c + ortho[0] * s,
                a[1] * c + ortho[1] * s,
                a[2] * c + ortho[2] * s,
            ])
        } else {
            let sin_omega = omega.sin().max(1e-6);
            let wa = ((1.0 - u) * omega).sin() / sin_omega;
            let wb = (u * omega).sin() / sin_omega;
            normalize_vec3([
                a[0] * wa + b[0] * wb,
                a[1] * wa + b[1] * wb,
                a[2] * wa + b[2] * wb,
            ])
        };

        let radial = 1.0 + (PI * u).sin() * lift;
        out.push([base[0] * radial, base[1] * radial, base[2] * radial]);
    }
    out
}

fn valid_server_coords(srv: &ServerNode) -> Option<(f32, f32)> {
    let lat = srv.latitude?;
    let lon = srv.longitude?;
    if lat.is_finite()
        && lon.is_finite()
        && (-90.0..=90.0).contains(&lat)
        && (-180.0..=180.0).contains(&lon)
    {
        Some((lat as f32, lon as f32))
    } else {
        None
    }
}

pub fn build_country_markers(servers: &[ServerNode]) -> Vec<GlobeCountryMarker> {
    let mut grouped: HashMap<String, Vec<&ServerNode>> = HashMap::new();
    let mut warp_nodes: Vec<&ServerNode> = Vec::new();
    for srv in servers {
        if freeton_core::warp::is_warp_server(srv) {
            warp_nodes.push(srv);
            continue;
        }
        let code = srv.country.trim().to_ascii_uppercase();
        if !code.is_empty() {
            grouped.entry(code).or_default().push(srv);
        }
    }

    let mut markers = Vec::with_capacity(grouped.len() + warp_nodes.len());
    for (code, list) in grouped {
        let mut lat_sum = 0.0_f64;
        let mut lon_sum = 0.0_f64;
        let mut coord_count = 0usize;
        for srv in &list {
            if let Some((lat, lon)) = valid_server_coords(srv) {
                lat_sum += f64::from(lat);
                lon_sum += f64::from(lon);
                coord_count += 1;
            }
        }
        let coords = if coord_count > 0 {
            Some((
                (lat_sum / coord_count as f64) as f32,
                (lon_sum / coord_count as f64) as f32,
            ))
        } else {
            fallback_country_coords(&code)
        };
        let Some((lat, lon)) = coords else {
            continue;
        };

        let owned_list: Vec<ServerNode> = list.iter().map(|s| (*s).clone()).collect();
        let (best_opt, sorted) = sort_and_filter_servers(&owned_list, Some(&code), "", SortMode::Best);
        let Some(best_server) = best_opt.or_else(|| sorted.into_iter().next()) else {
            continue;
        };
        let best_ping_ms = list
            .iter()
            .filter_map(|s| s.ping_ms.filter(|v| v.is_finite() && *v >= 0.0))
            .min_by(f64::total_cmp)
            .or(best_server.ping_ms);

        markers.push(GlobeCountryMarker {
            display_name: get_country_display(&code).into_owned(),
            country_code: code,
            lat,
            lon,
            server_count: list.len(),
            best_server,
            best_ping_ms,
            is_warp: false,
        });
    }

    for srv in warp_nodes {
        let code = srv.country.trim().to_ascii_uppercase();
        let (lat, mut lon) = valid_server_coords(srv)
            .or_else(|| fallback_country_coords(&code))
            .unwrap_or((37.77, -122.41));
        if markers
            .iter()
            .any(|m| (m.lat - lat).abs() < 2.2 && (m.lon - lon).abs() < 2.2)
        {
            lon = if lon + 2.5 <= 180.0 {
                lon + 2.5
            } else {
                lon - 2.5
            };
        }
        markers.push(GlobeCountryMarker {
            country_code: "WARP".to_owned(),
            display_name: srv.name.clone(),
            lat,
            lon,
            server_count: 1,
            best_server: srv.clone(),
            best_ping_ms: srv.ping_ms,
            is_warp: true,
        });
    }

    markers.sort_by(|a, b| a.country_code.cmp(&b.country_code));
    markers
}

pub fn hit_test_marker(
    markers: &[ProjectedMarker],
    pointer: Pos2,
    hit_radius: f32,
) -> Option<usize> {
    let mut best: Option<(usize, f32, f32)> = None;
    for m in markers {
        if m.z <= 0.08 {
            continue;
        }
        let dist = (m.pos - pointer).length();
        if dist > hit_radius {
            continue;
        }
        let replace = match best {
            None => true,
            Some((_, best_dist, best_z)) => {
                dist < best_dist - 0.5 || ((dist - best_dist).abs() <= 0.5 && m.z > best_z)
            }
        };
        if replace {
            best = Some((m.idx, dist, m.z));
        }
    }
    best.map(|(idx, _, _)| idx)
}

pub fn sync_and_advance_globe(
    globe: &mut GlobeState,
    target_country: Option<(&str, (f32, f32))>,
    user_origin: (f32, f32),
    is_active_or_connecting: bool,
    animations_enabled: bool,
    hovering_marker: bool,
    dt: f32,
) {
    let dt = dt.max(0.0);

    if is_active_or_connecting {
        if let Some((cc, target_coords)) = target_country {
            let target_changed = globe.last_synced_target.as_deref() != Some(cc);
            if !globe.was_active_tunnel || target_changed {
                globe.flight = Some(GlobeFlight {
                    origin: user_origin,
                    target: target_coords,
                    target_country: cc.to_owned(),
                    progress: if animations_enabled { 0.0 } else { 1.0 },
                    landing_pulse: 0.0,
                    start_yaw: globe.yaw,
                    start_pitch: globe.pitch,
                    start_zoom: globe.zoom,
                    camera_locked: true,
                });
                globe.last_synced_target = Some(cc.to_owned());
                globe.vel_yaw = 0.0;
                globe.vel_pitch = 0.0;
                globe.user_interacted = false;
                globe.idle_since_interaction = 0.0;
            } else if let Some(flight) = &mut globe.flight {
                flight.origin = user_origin;
                flight.target = target_coords;
            }
        }
        globe.was_active_tunnel = true;

        if !animations_enabled {
            globe.arc_alpha = 1.0;
            globe.zoom = TARGET_ZOOM_ACTIVE;
            globe.vel_yaw = 0.0;
            globe.vel_pitch = 0.0;
            if let Some(flight) = &mut globe.flight {
                flight.progress = 1.0;
                flight.landing_pulse = 0.0;
                if flight.camera_locked && !globe.is_dragging {
                    let (ty, tp) = camera_angles_for_lat_lon(flight.target.0, flight.target.1);
                    globe.yaw = ty;
                    globe.pitch = tp;
                    flight.camera_locked = false;
                }
            }
        } else {
            globe.arc_alpha = (globe.arc_alpha + dt / 0.22).min(1.0);
            if let Some(flight) = &mut globe.flight {
                let prev_progress = flight.progress;
                if flight.progress < 1.0 {
                    flight.progress = (flight.progress + dt / FLIGHT_DURATION_SECS).min(1.0);
                    let e = 1.0 - (1.0 - flight.progress).powi(3);
                    if flight.camera_locked && !globe.is_dragging {
                        let (ty, tp) = camera_angles_for_lat_lon(flight.target.0, flight.target.1);
                        let dy = shortest_angle_delta(flight.start_yaw, ty);
                        globe.yaw = normalize_angle(flight.start_yaw + dy * e);
                        globe.pitch = (flight.start_pitch + (tp - flight.start_pitch) * e)
                            .clamp(-MAX_PITCH_RAD, MAX_PITCH_RAD);
                        globe.zoom = flight.start_zoom + (TARGET_ZOOM_ACTIVE - flight.start_zoom) * e;
                    }
                    if prev_progress < 1.0 && flight.progress >= 1.0 {
                        flight.landing_pulse = 1.0;
                    }
                } else if flight.landing_pulse > 0.0 {
                    flight.landing_pulse = (flight.landing_pulse - dt / LANDING_PULSE_SECS).max(0.0);
                }
            }
        }
    } else {
        globe.was_active_tunnel = false;
        globe.last_synced_target = None;

        if !animations_enabled {
            globe.arc_alpha = 0.0;
            globe.zoom = 1.0;
            globe.vel_yaw = 0.0;
            globe.vel_pitch = 0.0;
            globe.flight = None;
        } else {
            globe.arc_alpha = (globe.arc_alpha - dt / ARC_FADE_OUT_SECS).max(0.0);
            if globe.arc_alpha <= 0.0 {
                globe.flight = None;
            }
            let zoom_t = (dt * 6.0).min(1.0);
            globe.zoom += (1.0 - globe.zoom) * zoom_t;
        }
    }

    if globe.is_dragging || hovering_marker {
        globe.idle_since_interaction = 0.0;
    }

    if !globe.is_dragging && animations_enabled {
        if globe.vel_yaw.abs() > 0.002 || globe.vel_pitch.abs() > 0.002 {
            globe.yaw = normalize_angle(globe.yaw + globe.vel_yaw * dt);
            globe.pitch = (globe.pitch + globe.vel_pitch * dt).clamp(-MAX_PITCH_RAD, MAX_PITCH_RAD);
            let damp = (-dt * 5.0).exp();
            globe.vel_yaw *= damp;
            globe.vel_pitch *= damp;
            globe.idle_since_interaction = 0.0;
        } else {
            globe.vel_yaw = 0.0;
            globe.vel_pitch = 0.0;
            if globe.user_interacted {
                if !hovering_marker {
                    globe.idle_since_interaction += dt;
                    if globe.idle_since_interaction >= AUTO_RECENTER_DELAY_SECS {
                        let (rest_lat, rest_lon) = if is_active_or_connecting {
                            globe
                                .flight
                                .as_ref()
                                .map(|f| f.target)
                                .or_else(|| target_country.map(|(_, coords)| coords))
                                .unwrap_or((DEFAULT_REST_LAT_DEG, DEFAULT_REST_LON_DEG))
                        } else {
                            target_country
                                .map(|(_, coords)| coords)
                                .unwrap_or(user_origin)
                        };
                        let (ty, tp) = camera_angles_for_lat_lon(rest_lat, rest_lon);
                        let alpha = 1.0 - (-RECENTER_RATE_PER_SEC * dt).exp();
                        let dy = shortest_angle_delta(globe.yaw, ty);
                        let dp = tp - globe.pitch;

                        globe.yaw = normalize_angle(globe.yaw + dy * alpha);
                        globe.pitch =
                            (globe.pitch + dp * alpha).clamp(-MAX_PITCH_RAD, MAX_PITCH_RAD);
                        if is_active_or_connecting {
                            globe.zoom += (TARGET_ZOOM_ACTIVE - globe.zoom) * alpha;
                        }

                        if dy.abs() < 0.006 && dp.abs() < 0.006 {
                            globe.yaw = ty;
                            globe.pitch = tp;
                            globe.user_interacted = false;
                            globe.idle_since_interaction = 0.0;
                            if is_active_or_connecting {
                                if let Some(flight) = &mut globe.flight {
                                    flight.camera_locked = true;
                                }
                            }
                        }
                    }
                }
            } else if !is_active_or_connecting && !hovering_marker {
                globe.yaw = normalize_angle(globe.yaw + IDLE_SPIN_RAD_PER_SEC * dt);
            }
        }
    }
}

fn project_unit(p: [f32; 3], center: Pos2, scale: f32) -> (Pos2, f32) {
    (
        Pos2::new(center.x + p[0] * scale, center.y - p[1] * scale),
        p[2],
    )
}

fn target_coords_for_inputs(
    inputs: &GlobeRenderInputs<'_>,
    markers: &[GlobeCountryMarker],
) -> Option<(String, (f32, f32))> {
    let srv = if inputs.is_connecting && !inputs.is_disconnecting {
        inputs.selected_server.or(inputs.connected_server)
    } else {
        inputs.connected_server.or(inputs.selected_server)
    }?;
    if freeton_core::warp::is_warp_server(srv) {
        if let Some(m) = markers.iter().find(|m| m.is_warp) {
            return Some((m.country_code.clone(), (m.lat, m.lon)));
        }
        if let Some(coords) = valid_server_coords(srv) {
            return Some(("WARP".to_owned(), coords));
        }
    }
    let cc = srv.country.trim().to_ascii_uppercase();
    if cc.is_empty() {
        return None;
    }
    if let Some(m) = markers.iter().find(|m| m.country_code == cc) {
        return Some((cc, (m.lat, m.lon)));
    }
    if let Some(coords) = valid_server_coords(srv) {
        return Some((cc, coords));
    }
    fallback_country_coords(&cc).map(|coords| (cc, coords))
}

pub fn render_globe_widget(
    ui: &mut Ui,
    inputs: &GlobeRenderInputs<'_>,
    globe: &mut GlobeState,
    area_size: Vec2,
) -> GlobeAction {
    let alloc_w = area_size.x.max(120.0);
    let alloc_h = area_size.y.max(96.0);
    let (rect, response) = ui.allocate_exact_size(Vec2::new(alloc_w, alloc_h), Sense::click_and_drag());

    let caption_h = 18.0;
    let globe_h = (rect.height() - caption_h).max(76.0);
    let max_fit_radius = ((rect.width().min(globe_h) * 0.5 - 7.0) / TARGET_ZOOM_ACTIVE).max(32.0);
    let base_radius = max_fit_radius.min(104.0);
    let center = Pos2::new(rect.center().x, rect.top() + globe_h * 0.5);

    let now_time = ui.ctx().input(|i| i.time);
    let dt = match globe.last_frame_time {
        Some(prev) if now_time >= prev => ((now_time - prev) as f32).clamp(0.0, 0.1),
        _ => 0.016,
    };
    globe.last_frame_time = Some(now_time);

    let markers = build_country_markers(inputs.servers);
    let is_active_or_connecting =
        (inputs.tunnel_running || inputs.is_connecting) && !inputs.is_disconnecting;

    // Handle pointer drag & per-press travel first so user drag overrides flight camera lock
    // and <6px micro-drags are cleanly tracked and reset between interactions.
    let hover_pos = response.hover_pos().filter(|pos| {
        ui.ctx()
            .layer_id_at(*pos)
            .is_none_or(|top| top == response.layer_id)
    });
    let is_down = response.is_pointer_button_down_on();
    if is_down && !globe.was_pointer_down {
        globe.drag_distance = 0.0;
        if let (Some(origin), Some(cur)) = (
            ui.ctx().input(|i| i.pointer.press_origin()),
            hover_pos.or_else(|| response.interact_pointer_pos()),
        ) {
            globe.drag_distance = origin.distance(cur);
        }
    } else if globe.was_pointer_down && (is_down || response.dragged() || response.clicked()) {
        let step_dist = ui.ctx().input(|i| i.pointer.delta().length());
        globe.drag_distance += step_dist;
        if let (Some(origin), Some(cur)) = (
            ui.ctx().input(|i| i.pointer.press_origin()),
            hover_pos.or_else(|| response.interact_pointer_pos()),
        ) {
            globe.drag_distance = globe.drag_distance.max(origin.distance(cur));
        }
    }

    if response.drag_started() {
        globe.is_dragging = true;
        globe.user_interacted = true;
        globe.idle_since_interaction = 0.0;
        globe.vel_yaw = 0.0;
        globe.vel_pitch = 0.0;
        if let Some(flight) = &mut globe.flight {
            flight.camera_locked = false;
        }
    }
    if response.dragged() {
        globe.user_interacted = true;
        globe.idle_since_interaction = 0.0;
        let delta = response.drag_delta();
        let sens = (1.6 / base_radius.max(32.0)).clamp(0.008, 0.032);
        let dyaw = delta.x * sens;
        let dpitch = delta.y * sens;
        globe.yaw = normalize_angle(globe.yaw + dyaw);
        globe.pitch = (globe.pitch + dpitch).clamp(-MAX_PITCH_RAD, MAX_PITCH_RAD);
        if dt > 0.001 && inputs.animations_enabled {
            globe.vel_yaw = (dyaw / dt).clamp(-3.5, 3.5);
            globe.vel_pitch = (dpitch / dt).clamp(-2.5, 2.5);
        }
    }
    if response.drag_stopped() {
        globe.is_dragging = false;
    }

    let scale_pre = base_radius * globe.zoom;
    let projected_pre: Vec<ProjectedMarker> = markers
        .iter()
        .enumerate()
        .map(|(idx, m)| {
            let rot = rotate_point(lat_lon_to_unit(m.lat, m.lon), globe.yaw, globe.pitch);
            let (pos, z) = project_unit(rot, center, scale_pre);
            ProjectedMarker { idx, pos, z }
        })
        .collect();

    let hovered_pre = hover_pos
        .filter(|pos| rect.contains(*pos))
        .and_then(|pos| hit_test_marker(&projected_pre, pos, MARKER_HIT_RADIUS_PX));
    let user_rot_pre = rotate_point(
        lat_lon_to_unit(inputs.user_origin.0, inputs.user_origin.1),
        globe.yaw,
        globe.pitch,
    );
    let (user_pos_pre, user_z_pre) = project_unit(user_rot_pre, center, scale_pre);
    let hovered_user_pre = hovered_pre.is_none()
        && user_z_pre > 0.08
        && hover_pos.is_some_and(|pos| {
            rect.contains(pos) && (user_pos_pre - pos).length() <= USER_ORIGIN_HIT_RADIUS_PX
        });

    let target_info = target_coords_for_inputs(inputs, &markers);
    let target_ref = target_info
        .as_ref()
        .map(|(cc, coords)| (cc.as_str(), *coords));

    sync_and_advance_globe(
        globe,
        target_ref,
        inputs.user_origin,
        is_active_or_connecting,
        inputs.animations_enabled,
        hovered_pre.is_some() || hovered_user_pre,
        dt,
    );

    let scale = base_radius * globe.zoom;
    let projected: Vec<ProjectedMarker> = markers
        .iter()
        .enumerate()
        .map(|(idx, m)| {
            let rot = rotate_point(lat_lon_to_unit(m.lat, m.lon), globe.yaw, globe.pitch);
            let (pos, z) = project_unit(rot, center, scale);
            ProjectedMarker { idx, pos, z }
        })
        .collect();

    let user_rot = rotate_point(
        lat_lon_to_unit(inputs.user_origin.0, inputs.user_origin.1),
        globe.yaw,
        globe.pitch,
    );
    let (user_pos, user_z) = project_unit(user_rot, center, scale);

    let hovered_idx = if globe.is_dragging {
        None
    } else {
        hover_pos
            .filter(|pos| rect.contains(*pos))
            .and_then(|pos| hit_test_marker(&projected, pos, MARKER_HIT_RADIUS_PX))
    };
    let hovered_user = if globe.is_dragging || hovered_idx.is_some() || user_z <= 0.08 {
        false
    } else {
        hover_pos.is_some_and(|pos| {
            rect.contains(pos) && (user_pos - pos).length() <= USER_ORIGIN_HIT_RADIUS_PX
        })
    };

    if hovered_idx.is_some() {
        let _ = response.clone().on_hover_cursor(CursorIcon::PointingHand);
    } else if globe.is_dragging {
        let _ = response.clone().on_hover_cursor(CursorIcon::Grabbing);
    } else if response.hovered() {
        let _ = response.clone().on_hover_cursor(CursorIcon::Grab);
    }

    let mut action = GlobeAction::None;
    let is_clean_click = response.clicked() && globe.drag_distance < DRAG_CLICK_THRESHOLD_PX;
    if is_clean_click {
        let click_idx = hovered_idx.or_else(|| {
            response
                .interact_pointer_pos()
                .filter(|pos| rect.contains(*pos))
                .and_then(|pos| hit_test_marker(&projected, pos, MARKER_HIT_RADIUS_PX))
        });
        if let Some(idx) = click_idx {
            action = GlobeAction::ConnectCountry(markers[idx].best_server.clone());
        }
    }

    globe.was_pointer_down = is_down;
    if !is_down && !response.dragged() {
        globe.drag_distance = 0.0;
        globe.is_dragging = false;
    }

    if ui.is_rect_visible(rect) {
        let pal = palette(ui.ctx());
        let p = ui.painter().with_clip_rect(rect);
        let accent_tone = if inputs.is_connecting
            || inputs.is_disconnecting
            || (inputs.tunnel_running && !inputs.tunnel_verified)
        {
            pal.warning
        } else if inputs.tunnel_verified {
            pal.success
        } else {
            pal.primary
        };

        // 1. Atmospheric outer halo + M3 tonal sphere disk
        p.circle_stroke(
            center,
            scale + 5.0,
            Stroke::new(
                4.0,
                Color32::from_rgba_unmultiplied(
                    accent_tone.r(),
                    accent_tone.g(),
                    accent_tone.b(),
                    16,
                ),
            ),
        );
        p.circle_stroke(
            center,
            scale + 1.5,
            Stroke::new(
                1.5,
                Color32::from_rgba_unmultiplied(
                    accent_tone.r(),
                    accent_tone.g(),
                    accent_tone.b(),
                    38,
                ),
            ),
        );
        p.circle_filled(center, scale, pal.globe_ocean);
        // Subtle off-center ambient spherical shading
        p.circle_filled(
            Pos2::new(center.x - scale * 0.22, center.y - scale * 0.22),
            scale * 0.62,
            Color32::from_rgba_unmultiplied(
                pal.globe_rim.r(),
                pal.globe_rim.g(),
                pal.globe_rim.b(),
                24,
            ),
        );
        p.circle_stroke(
            center,
            scale,
            Stroke::new(
                1.1,
                lerp_color(
                    pal.outline_variant,
                    accent_tone,
                    if inputs.tunnel_verified { 0.55 } else { 0.25 },
                ),
            ),
        );

        // 2. Faint spherical latitude/longitude graticule (front hemisphere only)
        let grat_stroke = Stroke::new(
            0.7,
            Color32::from_rgba_unmultiplied(
                pal.globe_rim.r(),
                pal.globe_rim.g(),
                pal.globe_rim.b(),
                24,
            ),
        );
        for lat_deg in [-30.0_f32, 0.0, 30.0] {
            let mut seg = Vec::new();
            for step in 0..=48 {
                let lon_deg = -180.0 + (step as f32 / 48.0) * 360.0;
                let rot = rotate_point(lat_lon_to_unit(lat_deg, lon_deg), globe.yaw, globe.pitch);
                if rot[2] > 0.0 {
                    seg.push(project_unit(rot, center, scale).0);
                } else if seg.len() >= 2 {
                    p.add(Shape::line(std::mem::take(&mut seg), grat_stroke));
                } else {
                    seg.clear();
                }
            }
            if seg.len() >= 2 {
                p.add(Shape::line(seg, grat_stroke));
            }
        }
        for lon_deg in [0.0_f32, 45.0, 90.0, 135.0] {
            let mut seg = Vec::new();
            for step in 0..=48 {
                let ang = (step as f32 / 48.0) * 2.0 * PI;
                let u = [
                    ang.cos() * lon_deg.to_radians().sin(),
                    ang.sin(),
                    ang.cos() * lon_deg.to_radians().cos(),
                ];
                let rot = rotate_point(u, globe.yaw, globe.pitch);
                if rot[2] > 0.0 {
                    seg.push(project_unit(rot, center, scale).0);
                } else if seg.len() >= 2 {
                    p.add(Shape::line(std::mem::take(&mut seg), grat_stroke));
                } else {
                    seg.clear();
                }
            }
            if seg.len() >= 2 {
                p.add(Shape::line(seg, grat_stroke));
            }
        }

        // 3. Dot-Matrix Continents (back-limb translucent + front depth-shaded)
        let horizon_col = pal.globe_horizon;
        let front_col = if inputs.tunnel_verified {
            pal.globe_land_connected
        } else {
            pal.globe_land_idle
        };
        let back_col = Color32::from_rgba_unmultiplied(
            pal.globe_rim.r(),
            pal.globe_rim.g(),
            pal.globe_rim.b(),
            18,
        );

        for &dot in land_dots() {
            let rot = rotate_point(dot, globe.yaw, globe.pitch);
            if rot[2] > 0.0 {
                let (pos, z) = project_unit(rot, center, scale);
                let dot_r = 0.9 + z * 0.72;
                let col = lerp_color(horizon_col, front_col, z.powf(0.75));
                p.circle_filled(pos, dot_r, col);
            } else if rot[2] > -0.26 {
                let (pos, _) = project_unit(rot, center, scale);
                p.circle_filled(pos, 0.85, back_col);
            }
        }

        // 4. Elevated 3D Great-Circle Flight Arc & Origin Anchor
        if let Some(flight) = &globe.flight {
            if globe.arc_alpha > 0.01 {
                let arc_3d = slerp_arc_points(flight.origin, flight.target, 36, 0.28);
                let visible_count = ((flight.progress * (arc_3d.len() - 1) as f32).ceil() as usize + 1)
                    .min(arc_3d.len());
                let mut arc_screen: Vec<Pos2> = Vec::with_capacity(visible_count);
                for &pt in &arc_3d[..visible_count] {
                    let rot = rotate_point(pt, globe.yaw, globe.pitch);
                    if rot[2] > -0.14 {
                        arc_screen.push(project_unit(rot, center, scale).0);
                    } else if arc_screen.len() >= 2 {
                        let a_u8 = (globe.arc_alpha * 72.0).round() as u8;
                        let core_u8 = (globe.arc_alpha * 235.0).round() as u8;
                        p.add(Shape::line(
                            arc_screen.clone(),
                            Stroke::new(
                                4.5,
                                Color32::from_rgba_unmultiplied(
                                    accent_tone.r(),
                                    accent_tone.g(),
                                    accent_tone.b(),
                                    a_u8,
                                ),
                            ),
                        ));
                        p.add(Shape::line(
                            std::mem::take(&mut arc_screen),
                            Stroke::new(
                                1.8,
                                Color32::from_rgba_unmultiplied(
                                    accent_tone.r(),
                                    accent_tone.g(),
                                    accent_tone.b(),
                                    core_u8,
                                ),
                            ),
                        ));
                    } else {
                        arc_screen.clear();
                    }
                }
                if arc_screen.len() >= 2 {
                    let a_u8 = (globe.arc_alpha * 72.0).round() as u8;
                    let core_u8 = (globe.arc_alpha * 235.0).round() as u8;
                    p.add(Shape::line(
                        arc_screen.clone(),
                        Stroke::new(
                            4.5,
                            Color32::from_rgba_unmultiplied(
                                accent_tone.r(),
                                accent_tone.g(),
                                accent_tone.b(),
                                a_u8,
                            ),
                        ),
                    ));
                    p.add(Shape::line(
                        arc_screen,
                        Stroke::new(
                            1.8,
                            Color32::from_rgba_unmultiplied(
                                accent_tone.r(),
                                accent_tone.g(),
                                accent_tone.b(),
                                core_u8,
                            ),
                        ),
                    ));
                }

                // Comet tip during flight OR traveling packet pulse after landing
                let tip_idx = if flight.progress < 1.0 {
                    (flight.progress * (arc_3d.len() - 1) as f32)
                        .round()
                        .clamp(0.0, (arc_3d.len() - 1) as f32) as usize
                } else if inputs.animations_enabled {
                    let phase = (now_time as f32 * 0.65).fract();
                    (phase * (arc_3d.len() - 1) as f32)
                        .round()
                        .clamp(0.0, (arc_3d.len() - 1) as f32) as usize
                } else {
                    arc_3d.len() - 1
                };
                let tip_rot = rotate_point(arc_3d[tip_idx], globe.yaw, globe.pitch);
                if tip_rot[2] > -0.10 {
                    let (tip_pos, _) = project_unit(tip_rot, center, scale);
                    p.circle_filled(
                        tip_pos,
                        6.5,
                        Color32::from_rgba_unmultiplied(
                            accent_tone.r(),
                            accent_tone.g(),
                            accent_tone.b(),
                            (globe.arc_alpha * 90.0).round() as u8,
                        ),
                    );
                    p.circle_filled(
                        tip_pos,
                        2.8,
                        Color32::from_rgba_unmultiplied(
                            255,
                            255,
                            255,
                            (globe.arc_alpha * 240.0).round() as u8,
                        ),
                    );
                }
            }
        }

        // 5. Persistent Blue User-Location Dot
        if user_z > -0.06 {
            let depth_fade: f32 = if user_z > 0.08 { 1.0 } else { 0.5 };
            let glow_r = if hovered_user { 9.5 } else { 8.0 };
            let core_r = if hovered_user { 4.2 } else { 3.5 };
            p.circle_filled(
                user_pos,
                glow_r,
                Color32::from_rgba_unmultiplied(
                    C_USER_ORIGIN_BLUE.r(),
                    C_USER_ORIGIN_BLUE.g(),
                    C_USER_ORIGIN_BLUE.b(),
                    ((if hovered_user { 80.0 } else { 52.0 }) * depth_fade).round() as u8,
                ),
            );
            p.circle_filled(
                user_pos,
                core_r,
                Color32::from_rgba_unmultiplied(
                    C_USER_ORIGIN_BLUE.r(),
                    C_USER_ORIGIN_BLUE.g(),
                    C_USER_ORIGIN_BLUE.b(),
                    (245.0 * depth_fade).round() as u8,
                ),
            );
            p.circle_filled(
                user_pos,
                1.5,
                Color32::from_rgba_unmultiplied(
                    255,
                    255,
                    255,
                    (235.0 * depth_fade).round() as u8,
                ),
            );
            p.circle_stroke(
                user_pos,
                if hovered_user { 7.5 } else { 5.8 },
                Stroke::new(
                    1.2,
                    Color32::from_rgba_unmultiplied(
                        if hovered_user { 248 } else { C_USER_ORIGIN_BLUE.r() },
                        if hovered_user { 250 } else { C_USER_ORIGIN_BLUE.g() },
                        if hovered_user { 252 } else { C_USER_ORIGIN_BLUE.b() },
                        (210.0 * depth_fade).round() as u8,
                    ),
                ),
            );
        }

        // 6. Country Markers (sorted back-to-front by depth z)
        let mut draw_order: Vec<ProjectedMarker> =
            projected.iter().copied().filter(|m| m.z > -0.06).collect();
        draw_order.sort_by(|a, b| a.z.total_cmp(&b.z));

        let active_country_code = target_info.as_ref().map(|(cc, _)| cc.as_str());
        for pm in draw_order {
            let marker = &markers[pm.idx];
            let is_hovered = hovered_idx == Some(pm.idx);
            let is_target = active_country_code == Some(marker.country_code.as_str());
            let is_greyed_inactive = is_active_or_connecting && !is_target;
            let depth_fade: f32 = if pm.z > 0.08 { 1.0 } else { 0.45 };

            let base_col = if marker.is_warp {
                if is_greyed_inactive {
                    if is_hovered {
                        lerp_color(C_NODE_GREYED, C_WARP_ORANGE, 0.55)
                    } else {
                        C_NODE_GREYED
                    }
                } else {
                    C_WARP_ORANGE
                }
            } else if is_target && is_active_or_connecting {
                accent_tone
            } else if is_greyed_inactive {
                if is_hovered {
                    lerp_color(C_NODE_GREYED, pal.on_surface, 0.55)
                } else {
                    C_NODE_GREYED
                }
            } else {
                marker
                    .best_ping_ms
                    .map(|ms| ping_status_color(Some(ms)))
                    .unwrap_or(pal.primary)
            };

            let (halo_r, core_r, halo_base_a, core_base_a) = if is_greyed_inactive && !is_hovered {
                (4.6, 2.4, 22.0, 145.0)
            } else if is_hovered {
                (9.5, 4.4, 72.0, 245.0)
            } else if is_target {
                (8.0, 3.8, 72.0, 245.0)
            } else {
                (6.0, 2.8, 42.0, 245.0)
            };
            let halo_alpha = (halo_base_a * depth_fade).round() as u8;
            let core_alpha = (core_base_a * depth_fade).round() as u8;

            p.circle_filled(
                pm.pos,
                halo_r,
                Color32::from_rgba_unmultiplied(
                    base_col.r(),
                    base_col.g(),
                    base_col.b(),
                    halo_alpha,
                ),
            );
            p.circle_filled(
                pm.pos,
                core_r,
                Color32::from_rgba_unmultiplied(
                    base_col.r(),
                    base_col.g(),
                    base_col.b(),
                    core_alpha,
                ),
            );

            if is_hovered {
                p.circle_stroke(pm.pos, 7.5, Stroke::new(1.3, pal.on_surface));
            } else if is_target {
                p.circle_stroke(pm.pos, 6.4, Stroke::new(1.2, accent_tone));
            }

            // Radar shockwave / steady pulse on active target
            if is_target && is_active_or_connecting && inputs.animations_enabled {
                let landing = globe
                    .flight
                    .as_ref()
                    .map(|f| f.landing_pulse)
                    .unwrap_or(0.0);
                if landing > 0.0 {
                    let expand = 1.0 - landing;
                    let r = 6.0 + expand * 18.0;
                    let a = (landing * 190.0).round() as u8;
                    p.circle_stroke(
                        pm.pos,
                        r,
                        Stroke::new(
                            1.8,
                            Color32::from_rgba_unmultiplied(
                                accent_tone.r(),
                                accent_tone.g(),
                                accent_tone.b(),
                                a,
                            ),
                        ),
                    );
                } else {
                    let phase = (now_time as f32 * 1.35).fract();
                    let r = 6.0 + phase * 11.0;
                    let a = ((1.0 - phase) * 125.0).round() as u8;
                    p.circle_stroke(
                        pm.pos,
                        r,
                        Stroke::new(
                            1.4,
                            Color32::from_rgba_unmultiplied(
                                accent_tone.r(),
                                accent_tone.g(),
                                accent_tone.b(),
                                a,
                            ),
                        ),
                    );
                }
            }
        }

        // 7. Clamped Floating Hover Tooltip
        if let Some(idx) = hovered_idx {
            let marker = &markers[idx];
            let pm = projected[idx];
            let ping_txt = match marker.best_ping_ms {
                Some(ms) => format!("{ms:.0} ms"),
                None => "-- ms".to_owned(),
            };
            let tip_text = format!(
                "{} • {} • {}",
                marker.display_name,
                ping_txt,
                format_server_count_label(marker.server_count)
            );
            paint_clamped_tooltip(
                &p,
                rect,
                caption_h,
                pm.pos,
                tip_text,
                pal.surface_container_high,
                pal.on_surface,
            );
        } else if hovered_user {
            let tip_text = match inputs
                .user_country
                .map(str::trim)
                .filter(|c| !c.is_empty())
            {
                Some(cc) => format!("Vị trí của bạn • {}", get_country_display(cc)),
                None => "Vị trí hiện tại của bạn".to_owned(),
            };
            paint_clamped_tooltip(
                &p,
                rect,
                caption_h,
                user_pos,
                tip_text,
                pal.surface_container_high,
                pal.on_surface,
            );
        }

        // 8. Bottom 1-line instruction / status caption inside arena
        let (caption, caption_color) = if let Some(idx) = hovered_idx {
            (
                format!(
                    "Bấm để kết nối tới {} ({})",
                    markers[idx].display_name, markers[idx].best_server.name
                ),
                pal.primary,
            )
        } else if hovered_user {
            (
                "VỊ TRÍ CỦA BẠN  •  Điểm xuất phát đường hầm".to_owned(),
                C_USER_ORIGIN_BLUE,
            )
        } else if inputs.tunnel_verified {
            if let Some(srv) = inputs.connected_server {
                (
                    format!("WIREGUARD  •  Đang mã hóa qua {}", get_country_display(&srv.country)),
                    pal.on_surface_variant,
                )
            } else {
                ("WIREGUARD  •  KẾT NỐI MÃ HÓA".to_owned(), pal.on_surface_variant)
            }
        } else if inputs.is_connecting {
            (
                "WIREGUARD  •  Đang thiết lập đường hầm 3D...".to_owned(),
                pal.on_surface_variant,
            )
        } else {
            (
                "WIREGUARD  •  Kéo để xoay, bấm nước để kết nối".to_owned(),
                pal.on_surface_variant,
            )
        };
        p.text(
            Pos2::new(rect.center().x, rect.bottom() - 3.0),
            Align2::CENTER_BOTTOM,
            caption,
            FontId::proportional(10.0),
            caption_color,
        );
    }

    // 8. Battery & tray-friendly repaint policy
    if inputs.window_visible && inputs.animations_enabled {
        let fast_anim = globe.is_dragging
            || globe.vel_yaw.abs() > 0.002
            || globe.vel_pitch.abs() > 0.002
            || inputs.is_connecting
            || inputs.is_disconnecting
            || globe
                .flight
                .as_ref()
                .is_some_and(|f| f.progress < 1.0 || f.landing_pulse > 0.0)
            || (!is_active_or_connecting && globe.arc_alpha > 0.01)
            || (globe.zoom - 1.0).abs() > 0.005 && !is_active_or_connecting
            || (globe.user_interacted && globe.idle_since_interaction >= AUTO_RECENTER_DELAY_SECS);

        if fast_anim {
            ui.ctx().request_repaint();
        } else {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(16));
        }
    }

    action
}

fn paint_clamped_tooltip(
    p: &egui::Painter,
    rect: Rect,
    caption_h: f32,
    anchor: Pos2,
    tip_text: String,
    bg: Color32,
    fg: Color32,
) {
    let font = FontId::proportional(11.0);
    let galley = p.layout_no_wrap(tip_text, font, fg);
    let pad = Vec2::new(10.0, 6.0);
    let tip_size = galley.size() + pad * 2.0;

    let raw_x = anchor.x - tip_size.x * 0.5;
    let raw_y = if anchor.y - tip_size.y - 12.0 >= rect.top() + 2.0 {
        anchor.y - tip_size.y - 12.0
    } else {
        anchor.y + 12.0
    };
    let max_x = (rect.right() - tip_size.x - 2.0).max(rect.left() + 2.0);
    let max_y = (rect.bottom() - caption_h - tip_size.y - 2.0).max(rect.top() + 2.0);
    let tip_pos = Pos2::new(
        raw_x.clamp(rect.left() + 2.0, max_x),
        raw_y.clamp(rect.top() + 2.0, max_y),
    );
    let tip_rect = Rect::from_min_size(tip_pos, tip_size);
    p.rect_filled(tip_rect, CornerRadius::same(10), bg);
    p.galley(tip_pos + pad, galley, fg);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::globe_data::{fallback_country_coords, DEFAULT_ORIGIN_COORDS};
    use freeton_core::api::ServerNode;

    fn mk_srv(
        name: &str,
        cc: &str,
        ping: Option<f64>,
        load: Option<f64>,
        lat: Option<f64>,
        lon: Option<f64>,
    ) -> ServerNode {
        ServerNode {
            name: name.to_owned(),
            country: cc.to_owned(),
            ping_ms: ping,
            load,
            latitude: lat,
            longitude: lon,
            ..ServerNode::default()
        }
    }

    #[test]
    fn test_build_country_markers_groups_averages_coords_and_picks_best() {
        let servers = vec![
            mk_srv("JP-FREE#2", "jp", Some(120.0), Some(80.0), Some(34.0), Some(135.0)),
            mk_srv("JP-FREE#1", "JP", Some(45.0), Some(20.0), Some(36.0), Some(139.0)),
            mk_srv("SG-FREE#1", "SG", Some(35.0), Some(40.0), None, None),
            mk_srv("NL-BAD", "NL", Some(90.0), Some(10.0), Some(f64::NAN), Some(400.0)),
            mk_srv("ZZ-UNK", "ZZ", Some(50.0), Some(10.0), None, None),
        ];
        let markers = build_country_markers(&servers);
        assert_eq!(markers.len(), 3, "ZZ without coords must be skipped");

        let jp = markers.iter().find(|m| m.country_code == "JP").unwrap();
        assert_eq!(jp.server_count, 2);
        assert_eq!(jp.best_server.name, "JP-FREE#1");
        assert!((jp.lat - 35.0).abs() < 1e-3);
        assert!((jp.lon - 137.0).abs() < 1e-3);

        let sg = markers.iter().find(|m| m.country_code == "SG").unwrap();
        let sg_fb = fallback_country_coords("SG").unwrap();
        assert!((sg.lat - sg_fb.0).abs() < 1e-3);

        let nl = markers.iter().find(|m| m.country_code == "NL").unwrap();
        let nl_fb = fallback_country_coords("NL").unwrap();
        assert!(nl.lat.is_finite() && (nl.lat - nl_fb.0).abs() < 1e-3);

        // WARP server emits a dedicated orange-marker entry and nudges coords away from overlapping Proton SG.
        let mut with_warp = servers.clone();
        let mut warp = mk_srv("Cloudflare WARP (SIN)", "SG", Some(30.0), None, Some(1.35), Some(103.82));
        warp.domain = freeton_core::warp::WARP_SERVER_DOMAIN.to_owned();
        with_warp.push(warp);
        let markers_warp = build_country_markers(&with_warp);
        let wm = markers_warp
            .iter()
            .find(|m| m.is_warp)
            .expect("dedicated WARP marker");
        assert_eq!(wm.country_code, "WARP");
        assert!((wm.lon - sg_fb.1).abs() >= 2.0, "WARP marker must offset from overlapping SG dot");
    }

    #[test]
    fn test_slerp_arc_and_shortest_angle_handle_antimeridian_antipodal_and_identical() {
        let delta = shortest_angle_delta(3.0, -3.0);
        assert!(delta.abs() < 0.35, "expected short wrap across PI, got {delta}");

        for (o, t) in [
            ((35.67, 139.65), (37.77, -122.41)),
            ((0.0, 0.0), (0.0, 180.0)),
            ((14.0583, 108.2772), (14.0583, 108.2772)),
        ] {
            let pts = slerp_arc_points(o, t, 32, 0.25);
            assert_eq!(pts.len(), 33);
            assert!(pts.iter().all(|p| p.iter().all(|v| v.is_finite())));
        }
    }

    #[test]
    fn test_camera_angles_center_target_on_front_hemisphere() {
        for (lat, lon) in [
            (1.35, 103.82),
            (35.68, 139.65),
            (39.83, -98.58),
            (52.37, 4.90),
            (-33.87, 151.21),
        ] {
            let (yaw, pitch) = camera_angles_for_lat_lon(lat, lon);
            let rotated = rotate_point(lat_lon_to_unit(lat, lon), yaw, pitch);
            assert!(
                rotated[2] > 0.9,
                "expected ({lat}, {lon}) to face front (+Z), got {:?}",
                rotated
            );
        }
    }

    #[test]
    fn test_hit_test_ignores_back_hemisphere_and_prefers_closest_front_marker() {
        let markers = vec![
            ProjectedMarker {
                idx: 0,
                pos: Pos2::new(100.0, 100.0),
                z: 0.05,
            },
            ProjectedMarker {
                idx: 1,
                pos: Pos2::new(103.0, 100.0),
                z: 0.70,
            },
            ProjectedMarker {
                idx: 2,
                pos: Pos2::new(108.0, 100.0),
                z: 0.90,
            },
            ProjectedMarker {
                idx: 3,
                pos: Pos2::new(125.0, 100.0),
                z: 0.99,
            },
        ];
        assert_eq!(hit_test_marker(&markers, Pos2::new(100.0, 100.0), 14.0), Some(1));
        assert_eq!(hit_test_marker(&markers, Pos2::new(150.0, 150.0), 14.0), None);
    }

    #[test]
    fn test_flight_origin_transitions_and_disabled_animations() {
        let mut globe = GlobeState::default();
        let sg = fallback_country_coords("SG").unwrap();
        let jp = fallback_country_coords("JP").unwrap();
        let origin = (21.0278, 105.8342);

        sync_and_advance_globe(
            &mut globe,
            Some(("SG", sg)),
            origin,
            true,
            true,
            false,
            0.016,
        );
        let flight = globe.flight.as_ref().expect("flight started");
        assert_eq!(flight.origin, origin);
        assert_eq!(flight.target_country, "SG");
        assert!(flight.progress < 1.0);

        sync_and_advance_globe(
            &mut globe,
            Some(("JP", jp)),
            origin,
            true,
            true,
            false,
            0.016,
        );
        let flight2 = globe.flight.as_ref().expect("switch flight started");
        assert_eq!(flight2.origin, origin);
        assert_eq!(flight2.target_country, "JP");

        let mut instant = GlobeState::default();
        sync_and_advance_globe(
            &mut instant,
            Some(("SG", sg)),
            origin,
            true,
            false,
            false,
            0.016,
        );
        assert_eq!(instant.flight.as_ref().unwrap().progress, 1.0);
        assert!((instant.zoom - 1.16).abs() < 1e-4);

        sync_and_advance_globe(
            &mut instant,
            Some(("SG", sg)),
            origin,
            false,
            true,
            false,
            0.40,
        );
        assert!(instant.arc_alpha < 0.05);
        assert!(instant.zoom < 1.10);
    }

    fn run_globe_frame(
        ctx: &egui::Context,
        time: f64,
        events: Vec<egui::Event>,
        inputs: &GlobeRenderInputs<'_>,
        globe: &mut GlobeState,
    ) -> (GlobeAction, egui::FullOutput) {
        let mut action = GlobeAction::None;
        let raw_input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(360.0, 260.0))),
            time: Some(time),
            events,
            ..Default::default()
        };
        let mut out = ctx.run_ui(raw_input, |ui| {
            action = render_globe_widget(ui, inputs, globe, Vec2::new(360.0, 260.0));
        });
        out.textures_delta.clear();
        (action, out)
    }

    #[test]
    fn test_drag_distance_resets_and_distinguishes_drag_from_click() {
        let sg_srv = mk_srv("SG-FREE#1", "SG", Some(30.0), Some(20.0), None, None);
        let servers = vec![sg_srv];
        let inputs = GlobeRenderInputs {
            servers: &servers,
            selected_server: None,
            connected_server: None,
            user_origin: DEFAULT_ORIGIN_COORDS,
            user_country: Some("VN"),
            is_connecting: false,
            is_disconnecting: false,
            tunnel_running: false,
            tunnel_verified: false,
            animations_enabled: false,
            window_visible: true,
        };

        let ctx = egui::Context::default();
        let sg = fallback_country_coords("SG").unwrap();
        let (yaw, pitch) = camera_angles_for_lat_lon(sg.0, sg.1);
        let mut globe = GlobeState {
            yaw,
            pitch,
            ..Default::default()
        };
        // Warm up frame
        let _ = run_globe_frame(&ctx, 0.0, vec![], &inputs, &mut globe);

        // 1. Drag 40px and release -> GlobeAction::None
        let start = Pos2::new(180.0, 120.0);
        let end = Pos2::new(220.0, 120.0);
        let (a1, _) = run_globe_frame(
            &ctx,
            0.05,
            vec![
                egui::Event::PointerMoved(start),
                egui::Event::PointerButton {
                    pos: start,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
            &inputs,
            &mut globe,
        );
        assert!(matches!(a1, GlobeAction::None));
        let (a2, _) = run_globe_frame(
            &ctx,
            0.10,
            vec![egui::Event::PointerMoved(end)],
            &inputs,
            &mut globe,
        );
        assert!(matches!(a2, GlobeAction::None));
        let (a3, _) = run_globe_frame(
            &ctx,
            0.15,
            vec![egui::Event::PointerButton {
                pos: end,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            }],
            &inputs,
            &mut globe,
        );
        assert!(matches!(a3, GlobeAction::None));

        // 2. Re-center on SG and perform a clean click (0px drag) -> MUST emit ConnectCountry
        let (cy, cp) = camera_angles_for_lat_lon(sg.0, sg.1);
        globe.yaw = cy;
        globe.pitch = cp;
        let center = Pos2::new(180.0, 121.0);
        let _ = run_globe_frame(
            &ctx,
            0.20,
            vec![
                egui::Event::PointerMoved(center),
                egui::Event::PointerButton {
                    pos: center,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
            &inputs,
            &mut globe,
        );
        let (click_action, _) = run_globe_frame(
            &ctx,
            0.25,
            vec![egui::Event::PointerButton {
                pos: center,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            }],
            &inputs,
            &mut globe,
        );
        assert!(
            matches!(click_action, GlobeAction::ConnectCountry(ref s) if s.name == "SG-FREE#1"),
            "clean click after prior drag must still connect, got {click_action:?}"
        );

        // 3. Micro-drag of 5.5px (>= 5.0px threshold, < egui 6px click threshold) -> MUST NOT connect
        let micro_end = Pos2::new(center.x + 5.5, center.y);
        let _ = run_globe_frame(
            &ctx,
            0.30,
            vec![
                egui::Event::PointerMoved(center),
                egui::Event::PointerButton {
                    pos: center,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
            &inputs,
            &mut globe,
        );
        let _ = run_globe_frame(
            &ctx,
            0.35,
            vec![egui::Event::PointerMoved(micro_end)],
            &inputs,
            &mut globe,
        );
        let (micro_action, _) = run_globe_frame(
            &ctx,
            0.40,
            vec![egui::Event::PointerButton {
                pos: micro_end,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            }],
            &inputs,
            &mut globe,
        );
        assert!(
            matches!(micro_action, GlobeAction::None),
            "5.5px micro-drag must not fire ConnectCountry, got {micro_action:?}"
        );
    }

    #[test]
    fn test_server_switch_while_connected_launches_flight_immediately() {
        let sg_srv = mk_srv("SG-FREE#1", "SG", Some(30.0), Some(20.0), None, None);
        let jp_srv = mk_srv("JP-FREE#1", "JP", Some(45.0), Some(30.0), None, None);
        let origin = DEFAULT_ORIGIN_COORDS;
        let servers = vec![sg_srv.clone(), jp_srv.clone()];

        let ctx = egui::Context::default();
        let mut globe = GlobeState::default();
        let connected_sg = GlobeRenderInputs {
            servers: &servers,
            selected_server: Some(&sg_srv),
            connected_server: Some(&sg_srv),
            user_origin: origin,
            user_country: Some("VN"),
            is_connecting: false,
            is_disconnecting: false,
            tunnel_running: true,
            tunnel_verified: true,
            animations_enabled: true,
            window_visible: true,
        };
        let _ = run_globe_frame(&ctx, 0.0, vec![], &connected_sg, &mut globe);

        // User initiates switch to JP while connected_server is still SG
        let switching_to_jp = GlobeRenderInputs {
            servers: &servers,
            selected_server: Some(&jp_srv),
            connected_server: Some(&sg_srv),
            user_origin: origin,
            user_country: Some("VN"),
            is_connecting: true,
            is_disconnecting: false,
            tunnel_running: true,
            tunnel_verified: false,
            animations_enabled: true,
            window_visible: true,
        };
        let _ = run_globe_frame(&ctx, 0.05, vec![], &switching_to_jp, &mut globe);

        let flight = globe.flight.as_ref().expect("switch flight must start");
        assert_eq!(flight.origin, origin);
        assert_eq!(flight.target_country, "JP");
    }

    #[test]
    fn test_modal_overlay_blocks_globe_hover_and_tooltip() {
        let sg_srv = mk_srv("SG-FREE#1", "SG", Some(30.0), Some(20.0), None, None);
        let servers = vec![sg_srv];
        let inputs = GlobeRenderInputs {
            servers: &servers,
            selected_server: None,
            connected_server: None,
            user_origin: DEFAULT_ORIGIN_COORDS,
            user_country: Some("VN"),
            is_connecting: false,
            is_disconnecting: false,
            tunnel_running: false,
            tunnel_verified: false,
            animations_enabled: true,
            window_visible: true,
        };

        let ctx = egui::Context::default();
        let sg = fallback_country_coords("SG").unwrap();
        let (yaw, pitch) = camera_angles_for_lat_lon(sg.0, sg.1);
        let mut globe = GlobeState {
            yaw,
            pitch,
            ..Default::default()
        };

        let globe_origin = Pos2::new(14.0, 150.0);
        let globe_size = Vec2::new(362.0, 240.0);
        let marker_pos = Pos2::new(globe_origin.x + 181.0, globe_origin.y + 111.0);
        let raw_input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(390.0, 610.0))),
            time: Some(0.1),
            events: vec![egui::Event::PointerMoved(marker_pos)],
            ..Default::default()
        };

        // Run frames so Area settles its layer rect, then verify modal Area blocks hover/tooltip
        for t in [0.0_f64, 0.2_f64, 0.4_f64] {
            let mut input = raw_input.clone();
            input.time = Some(t);
            let mut out = ctx.run_ui(input, |ui| {
                ui.scope_builder(
                    egui::UiBuilder::new()
                        .max_rect(Rect::from_min_size(globe_origin, globe_size)),
                    |ui| {
                        let _ = render_globe_widget(ui, &inputs, &mut globe, globe_size);
                    },
                );
                egui::Area::new(egui::Id::unique("modal_blocker"))
                    .order(egui::Order::Middle)
                    .fixed_pos(Pos2::ZERO)
                    .show(ui.ctx(), |ui| {
                        let _ = ui.allocate_response(Vec2::new(390.0, 610.0), egui::Sense::click());
                    });
            });
            out.textures_delta.clear();

            if t >= 0.4 {
                let mut texts = String::new();
                fn collect(s: &egui::epaint::Shape, out: &mut String) {
                    match s {
                        egui::epaint::Shape::Text(txt) => {
                            out.push_str(txt.galley.text());
                            out.push('\n');
                        }
                        egui::epaint::Shape::Vec(v) => {
                            for item in v {
                                collect(item, out);
                            }
                        }
                        _ => {}
                    }
                }
                for c in &out.shapes {
                    collect(&c.shape, &mut texts);
                }
                assert!(
                    !texts.contains("Singapore"),
                    "modal overlay must block globe hover tooltip, got: {texts}"
                );
            }
        }
    }

    #[test]
    fn test_connected_static_globe_allows_user_drag_without_snapping_back() {
        let mut globe = GlobeState::default();
        let sg = fallback_country_coords("SG").unwrap();
        let origin = DEFAULT_ORIGIN_COORDS;
        let (target_yaw, _) = camera_angles_for_lat_lon(sg.0, sg.1);

        sync_and_advance_globe(&mut globe, Some(("SG", sg)), origin, true, false, false, 0.016);
        assert!((globe.yaw - target_yaw).abs() < 1e-4);

        // User rotates globe while connected with animations disabled
        globe.yaw = normalize_angle(target_yaw + 0.55);
        sync_and_advance_globe(&mut globe, Some(("SG", sg)), origin, true, false, false, 0.016);
        assert!(
            (shortest_angle_delta(target_yaw, globe.yaw) - 0.55).abs() < 1e-3,
            "connected static globe must not snap camera back after user rotation"
        );
    }

    #[test]
    fn test_globe_auto_recenters_after_user_inactivity_for_connected_and_idle() {
        let sg = fallback_country_coords("SG").unwrap();
        let origin = DEFAULT_ORIGIN_COORDS;
        let (sg_yaw, sg_pitch) = camera_angles_for_lat_lon(sg.0, sg.1);

        // 1. Connected state: user drags away, stays untouched briefly (no immediate snap),
        //    then after inactivity delay smoothly returns to target country angle.
        let mut connected = GlobeState::default();
        sync_and_advance_globe(&mut connected, Some(("SG", sg)), origin, true, true, false, 1.2);
        connected.user_interacted = true;
        connected.idle_since_interaction = 0.0;
        connected.yaw = normalize_angle(sg_yaw + 1.1);
        connected.pitch = -0.65;
        if let Some(f) = &mut connected.flight {
            f.camera_locked = false;
        }

        // Before delay (0.5s): should NOT recenter yet
        for _ in 0..5 {
            sync_and_advance_globe(
                &mut connected,
                Some(("SG", sg)),
                origin,
                true,
                true,
                false,
                0.1,
            );
        }
        assert!(
            shortest_angle_delta(connected.yaw, sg_yaw).abs() > 0.9,
            "globe must wait before recentering"
        );

        // Hovering a marker resets inactivity timer and holds angle
        sync_and_advance_globe(
            &mut connected,
            Some(("SG", sg)),
            origin,
            true,
            true,
            true,
            5.0,
        );
        assert!(
            shortest_angle_delta(connected.yaw, sg_yaw).abs() > 0.9,
            "hovering a marker must pause auto-recenter"
        );

        // After delay (~4.5s total untouched): smoothly returns to SG angle
        for _ in 0..45 {
            sync_and_advance_globe(
                &mut connected,
                Some(("SG", sg)),
                origin,
                true,
                true,
                false,
                0.1,
            );
        }
        assert!(
            shortest_angle_delta(connected.yaw, sg_yaw).abs() < 0.05
                && (connected.pitch - sg_pitch).abs() < 0.05,
            "connected globe should recenter to target after inactivity: yaw_err={}, pitch_err={}",
            shortest_angle_delta(connected.yaw, sg_yaw),
            connected.pitch - sg_pitch
        );

        // 2. Idle state: user tilts globe to extreme pitch and far yaw, waits, then recenter restores angle
        let mut idle = GlobeState {
            yaw: normalize_angle(sg_yaw - 1.4),
            pitch: -0.9,
            user_interacted: true,
            ..Default::default()
        };
        for _ in 0..45 {
            sync_and_advance_globe(&mut idle, Some(("SG", sg)), origin, false, true, false, 0.1);
        }
        assert!(
            (idle.pitch - sg_pitch).abs() < 0.08,
            "idle globe pitch should recenter toward resting angle, got {} vs {}",
            idle.pitch,
            sg_pitch
        );
        assert!(
            !idle.user_interacted,
            "user_interacted flag should clear once recenter completes"
        );
    }

    fn collect_shapes_text(shapes: &[egui::epaint::ClippedShape]) -> String {
        let mut out = String::new();
        fn visit(s: &egui::epaint::Shape, out: &mut String) {
            match s {
                egui::epaint::Shape::Text(t) => {
                    out.push_str(t.galley.text());
                    out.push('\n');
                }
                egui::epaint::Shape::Vec(v) => {
                    for item in v {
                        visit(item, out);
                    }
                }
                _ => {}
            }
        }
        for c in shapes {
            visit(&c.shape, &mut out);
        }
        out
    }

    fn has_circle_matching_rgb(shapes: &[egui::epaint::ClippedShape], target: Color32) -> bool {
        fn unpremul(chan: u8, alpha: u8) -> i16 {
            ((f32::from(chan) * 255.0) / f32::from(alpha)).round() as i16
        }
        fn matches(fill: Color32, target: Color32) -> bool {
            let a = fill.a();
            if a == 0 {
                return false;
            }
            (unpremul(fill.r(), a) - i16::from(target.r())).abs() <= 4
                && (unpremul(fill.g(), a) - i16::from(target.g())).abs() <= 4
                && (unpremul(fill.b(), a) - i16::from(target.b())).abs() <= 4
        }
        fn visit(s: &egui::epaint::Shape, target: Color32) -> bool {
            match s {
                egui::epaint::Shape::Circle(c) => matches(c.fill, target),
                egui::epaint::Shape::Vec(v) => v.iter().any(|item| visit(item, target)),
                _ => false,
            }
        }
        shapes.iter().any(|c| visit(&c.shape, target))
    }

    #[test]
    fn test_format_server_count_label_singular_and_plural() {
        assert_eq!(format_server_count_label(1), "1 server");
        assert_eq!(format_server_count_label(4), "4 servers");
        assert_eq!(format_server_count_label(0), "0 servers");
    }

    #[test]
    fn test_blue_user_origin_dot_always_renders_and_hover_does_not_connect() {
        let sg_srv = mk_srv("SG-FREE#1", "SG", Some(35.0), Some(20.0), None, None);
        let servers = vec![sg_srv.clone()];
        let vn_origin = (14.0583, 108.2772);
        let (yaw, pitch) = camera_angles_for_lat_lon(vn_origin.0, vn_origin.1);
        let mut globe = GlobeState {
            yaw,
            pitch,
            ..Default::default()
        };
        let inputs = GlobeRenderInputs {
            servers: &servers,
            selected_server: None,
            connected_server: None,
            user_origin: vn_origin,
            user_country: Some("VN"),
            is_connecting: false,
            is_disconnecting: false,
            tunnel_running: false,
            tunnel_verified: false,
            animations_enabled: false,
            window_visible: true,
        };

        let ctx = egui::Context::default();
        // Warm up widget rect so egui registers hover hit-testing, then hover center
        let _ = run_globe_frame(&ctx, 0.0, vec![], &inputs, &mut globe);
        let center = Pos2::new(180.0, 121.0);
        let (_, idle_out) = run_globe_frame(
            &ctx,
            0.1,
            vec![egui::Event::PointerMoved(center)],
            &inputs,
            &mut globe,
        );
        assert!(
            has_circle_matching_rgb(&idle_out.shapes, C_USER_ORIGIN_BLUE),
            "blue user origin dot must render on front hemisphere in idle mode"
        );
        let tip_text = collect_shapes_text(&idle_out.shapes);
        assert!(
            tip_text.contains("Vị trí của bạn"),
            "hovering blue dot should show user location tooltip, got: {tip_text}"
        );

        let _ = run_globe_frame(
            &ctx,
            0.15,
            vec![egui::Event::PointerButton {
                pos: center,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            }],
            &inputs,
            &mut globe,
        );
        let (click_action, _) = run_globe_frame(
            &ctx,
            0.20,
            vec![egui::Event::PointerButton {
                pos: center,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            }],
            &inputs,
            &mut globe,
        );
        assert!(
            matches!(click_action, GlobeAction::None),
            "clicking blue user dot must not emit ConnectCountry"
        );
    }

    #[test]
    fn test_connected_globe_greys_out_unconnected_nodes_and_keeps_blue_to_target_arc() {
        let sg_srv = mk_srv("SG-FREE#1", "SG", Some(40.0), Some(20.0), None, None);
        let jp_srv = mk_srv("JP-FREE#1", "JP", Some(65.0), Some(30.0), None, None);
        let servers = vec![sg_srv.clone(), jp_srv.clone()];
        let origin = (14.0583, 108.2772);
        let jp = fallback_country_coords("JP").unwrap();

        let (yaw, pitch) = camera_angles_for_lat_lon(origin.0, origin.1);
        let mut globe = GlobeState {
            yaw,
            pitch,
            ..Default::default()
        };
        let connected = GlobeRenderInputs {
            servers: &servers,
            selected_server: Some(&sg_srv),
            connected_server: Some(&sg_srv),
            user_origin: origin,
            user_country: Some("VN"),
            is_connecting: false,
            is_disconnecting: false,
            tunnel_running: true,
            tunnel_verified: true,
            animations_enabled: false,
            window_visible: true,
        };

        let ctx = egui::Context::default();
        let (_, out) = run_globe_frame(&ctx, 0.0, vec![], &connected, &mut globe);
        assert!(
            has_circle_matching_rgb(&out.shapes, C_USER_ORIGIN_BLUE),
            "blue user origin dot must still render while connected"
        );
        assert!(
            has_circle_matching_rgb(&out.shapes, C_NODE_GREYED),
            "unconnected country node (JP) must render greyed out while connected to SG"
        );
        assert_eq!(globe.flight.as_ref().unwrap().origin, origin);

        // Clicking a greyed-out marker (JP) still triggers a country switch
        let (jp_yaw, jp_pitch) = camera_angles_for_lat_lon(jp.0, jp.1);
        globe.yaw = jp_yaw;
        globe.pitch = jp_pitch;
        let center = Pos2::new(180.0, 121.0);
        let _ = run_globe_frame(
            &ctx,
            0.1,
            vec![
                egui::Event::PointerMoved(center),
                egui::Event::PointerButton {
                    pos: center,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
            &connected,
            &mut globe,
        );
        let (switch_action, _) = run_globe_frame(
            &ctx,
            0.15,
            vec![egui::Event::PointerButton {
                pos: center,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            }],
            &connected,
            &mut globe,
        );
        assert!(
            matches!(switch_action, GlobeAction::ConnectCountry(ref s) if s.name == "JP-FREE#1"),
            "clicking greyed marker must still switch server: got {switch_action:?}"
        );
    }

    #[test]
    fn test_marker_hover_tooltip_uses_servers_wording() {
        let mut servers = Vec::new();
        for i in 1..=4 {
            servers.push(mk_srv(
                &format!("JP-FREE#{i}"),
                "JP",
                Some(50.0 + i as f64),
                Some(20.0),
                None,
                None,
            ));
        }
        servers.push(mk_srv("SG-FREE#1", "SG", Some(35.0), Some(20.0), None, None));

        let ctx = egui::Context::default();
        let center = Pos2::new(180.0, 121.0);

        let jp = fallback_country_coords("JP").unwrap();
        let (jy, jp_pitch) = camera_angles_for_lat_lon(jp.0, jp.1);
        let mut globe_jp = GlobeState {
            yaw: jy,
            pitch: jp_pitch,
            ..Default::default()
        };
        let inputs = GlobeRenderInputs {
            servers: &servers,
            selected_server: None,
            connected_server: None,
            user_origin: DEFAULT_ORIGIN_COORDS,
            user_country: Some("VN"),
            is_connecting: false,
            is_disconnecting: false,
            tunnel_running: false,
            tunnel_verified: false,
            animations_enabled: false,
            window_visible: true,
        };
        let _ = run_globe_frame(&ctx, 0.0, vec![], &inputs, &mut globe_jp);
        let (_, jp_out) = run_globe_frame(
            &ctx,
            0.1,
            vec![egui::Event::PointerMoved(center)],
            &inputs,
            &mut globe_jp,
        );
        let jp_text = collect_shapes_text(&jp_out.shapes);
        assert!(
            jp_text.contains("4 servers") && !jp_text.contains("4 sv"),
            "tooltip must display '4 servers', got: {jp_text}"
        );

        let sg = fallback_country_coords("SG").unwrap();
        let (sy, sp) = camera_angles_for_lat_lon(sg.0, sg.1);
        let mut globe_sg = GlobeState {
            yaw: sy,
            pitch: sp,
            ..Default::default()
        };
        let _ = run_globe_frame(&ctx, 0.15, vec![], &inputs, &mut globe_sg);
        let (_, sg_out) = run_globe_frame(
            &ctx,
            0.2,
            vec![egui::Event::PointerMoved(center)],
            &inputs,
            &mut globe_sg,
        );
        let sg_text = collect_shapes_text(&sg_out.shapes);
        assert!(
            sg_text.contains("1 server") && !sg_text.contains("1 servers"),
            "singular tooltip must display '1 server', got: {sg_text}"
        );
    }

    #[test]
    fn test_connected_arc_lands_on_rendered_country_marker_not_divergent_city_coords() {
        let us_west = mk_srv(
            "US-FREE#22",
            "US",
            Some(188.0),
            Some(47.0),
            Some(37.3),
            Some(-121.9),
        );
        let us_east = mk_srv(
            "US-FREE#10",
            "US",
            Some(195.0),
            Some(30.0),
            Some(40.7),
            Some(-74.0),
        );
        let servers = vec![us_west.clone(), us_east];
        let expected_marker = build_country_markers(&servers)
            .into_iter()
            .find(|m| m.country_code == "US")
            .expect("US country marker");
        assert!(
            (expected_marker.lat - 39.0).abs() < 1e-2
                && (expected_marker.lon - (-97.95)).abs() < 1e-2
        );

        let ctx = egui::Context::default();
        let mut globe = GlobeState::default();

        // 1. Frame rendered before `servers` populates starts on `us_west` city coords.
        let empty_inputs = GlobeRenderInputs {
            servers: &[],
            selected_server: Some(&us_west),
            connected_server: Some(&us_west),
            user_origin: DEFAULT_ORIGIN_COORDS,
            user_country: Some("VN"),
            is_connecting: false,
            is_disconnecting: false,
            tunnel_running: true,
            tunnel_verified: true,
            animations_enabled: false,
            window_visible: true,
        };
        let _ = run_globe_frame(&ctx, 0.0, vec![], &empty_inputs, &mut globe);
        let pre_flight = globe.flight.as_ref().expect("pre-flight created");
        assert!((pre_flight.target.0 - 37.3).abs() < 1e-4);
        assert!((pre_flight.target.1 - (-121.9)).abs() < 1e-4);

        // 2. Once `servers` is populated, `flight.target` converges onto the rendered US marker.
        let loaded_inputs = GlobeRenderInputs {
            servers: &servers,
            ..empty_inputs
        };
        let _ = run_globe_frame(&ctx, 0.05, vec![], &loaded_inputs, &mut globe);
        let synced_flight = globe.flight.as_ref().expect("synced flight");
        assert!(
            (synced_flight.target.0 - expected_marker.lat).abs() < 1e-4
                && (synced_flight.target.1 - expected_marker.lon).abs() < 1e-4,
            "arc target {:?} must match rendered US marker ({}, {})",
            synced_flight.target,
            expected_marker.lat,
            expected_marker.lon
        );

        // 3. Fresh connection with `servers` already populated lands directly on the US marker.
        let mut fresh_globe = GlobeState::default();
        let _ = run_globe_frame(&ctx, 0.1, vec![], &loaded_inputs, &mut fresh_globe);
        let fresh_flight = fresh_globe.flight.as_ref().expect("fresh flight");
        assert!(
            (fresh_flight.target.0 - expected_marker.lat).abs() < 1e-4
                && (fresh_flight.target.1 - expected_marker.lon).abs() < 1e-4,
            "fresh arc target {:?} must match rendered US marker ({}, {})",
            fresh_flight.target,
            expected_marker.lat,
            expected_marker.lon
        );
    }
}
