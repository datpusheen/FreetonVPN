use std::f32::consts::PI;
use std::fmt::Debug;
use std::hash::Hash;

use egui::epaint::Shape;
use egui::{
    Color32, CornerRadius, CursorIcon, Frame, Margin, Pos2, Rect, Response, Sense, Stroke,
    StrokeKind, Ui, Vec2,
};

use crate::ui::lerp_color;
use crate::ui::theme::{palette, state_layer};

/// Procedural vector icon glyphs matching Material Symbols Rounded geometry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum M3Icon {
    Refresh,
    Close,
    ArrowBack,
    ArrowForward,
    Search,
    ChevronRight,
    Settings,
    Info,
    Logout,
    Login,
    Check,
    Export,
    Warning,
    Mail,
    Lock,
    Shield,
    Eye,
    EyeOff,
    Key,
    Folder,
    Terminal,
    Wrench,
    Download,
    Copy,
    Save,
    Gamepad,
    User,
}

fn rotate_offset(dx: f32, dy: f32, angle_rad: f32) -> Vec2 {
    if angle_rad.abs() < 1e-4 {
        return Vec2::new(dx, dy);
    }
    let (s, c) = angle_rad.sin_cos();
    Vec2::new(dx * c - dy * s, dx * s + dy * c)
}

/// Paints a procedural vector icon centered at `center` with logical square `size`.
pub fn paint_m3_icon(
    p: &egui::Painter,
    center: Pos2,
    size: f32,
    icon: M3Icon,
    color: Color32,
    angle_rad: f32,
) {
    let r = size * 0.5;
    let sw = (size * 0.115).clamp(1.3, 2.1);
    let stroke = Stroke::new(sw, color);
    let pt = |nx: f32, ny: f32| -> Pos2 { center + rotate_offset(nx * r, ny * r, angle_rad) };

    match icon {
        M3Icon::Close => {
            p.line_segment([pt(-0.52, -0.52), pt(0.52, 0.52)], stroke);
            p.line_segment([pt(0.52, -0.52), pt(-0.52, 0.52)], stroke);
        }
        M3Icon::ArrowBack => {
            p.line_segment([pt(0.56, 0.0), pt(-0.52, 0.0)], stroke);
            p.line_segment([pt(-0.08, -0.46), pt(-0.54, 0.0)], stroke);
            p.line_segment([pt(-0.08, 0.46), pt(-0.54, 0.0)], stroke);
        }
        M3Icon::ChevronRight => {
            p.line_segment([pt(-0.26, -0.46), pt(0.28, 0.0)], stroke);
            p.line_segment([pt(-0.26, 0.46), pt(0.28, 0.0)], stroke);
        }
        M3Icon::Check => {
            p.add(Shape::line(
                vec![pt(-0.52, 0.04), pt(-0.14, 0.42), pt(0.54, -0.36)],
                stroke,
            ));
        }
        M3Icon::Search => {
            let lens_c = pt(-0.12, -0.12);
            p.circle_stroke(lens_c, r * 0.44, stroke);
            p.line_segment([pt(0.20, 0.20), pt(0.60, 0.60)], stroke);
        }
        M3Icon::Refresh => {
            let steps = 18;
            let start = -PI * 0.35 + angle_rad;
            let sweep = PI * 1.48;
            let arc_r = r * 0.62;
            let mut pts = Vec::with_capacity(steps + 1);
            for i in 0..=steps {
                let a = start + sweep * (i as f32 / steps as f32);
                pts.push(center + Vec2::new(a.cos() * arc_r, a.sin() * arc_r));
            }
            p.add(Shape::line(pts, stroke));

            // Arrowhead at end of arc
            let end_a = start + sweep;
            let tip = center + Vec2::new(end_a.cos() * arc_r, end_a.sin() * arc_r);
            let tan = Vec2::new(-end_a.sin(), end_a.cos());
            let rad = Vec2::new(end_a.cos(), end_a.sin());
            let head_len = r * 0.34;
            p.line_segment(
                [tip, tip - tan * head_len + rad * (head_len * 0.72)],
                stroke,
            );
            p.line_segment(
                [tip, tip - tan * head_len - rad * (head_len * 0.72)],
                stroke,
            );
        }
        M3Icon::Settings => {
            // Classic Discord-style cog: solid annular body ring with crisp round center hole
            // and 8 short flat-topped rectangular teeth at 0°, 45°, 90°, ...
            let r_hole = r * 0.33;
            let r_body = r * 0.63;
            let r_mid = (r_hole + r_body) * 0.5;
            let ring_w = (r_body - r_hole).max(1.8);
            p.circle_stroke(center, r_mid, Stroke::new(ring_w, color));

            let r_in = r * 0.55;
            let r_out = r * 0.86;
            let half_w = (r * 0.135).max(0.95);
            for i in 0..8 {
                let a = angle_rad + (i as f32) * (PI / 4.0);
                let dir = Vec2::new(a.cos(), a.sin());
                let perp = Vec2::new(-a.sin(), a.cos());
                p.add(Shape::convex_polygon(
                    vec![
                        center + dir * r_in - perp * half_w,
                        center + dir * r_out - perp * half_w,
                        center + dir * r_out + perp * half_w,
                        center + dir * r_in + perp * half_w,
                    ],
                    color,
                    Stroke::NONE,
                ));
            }
        }
        M3Icon::Info => {
            p.circle_stroke(center, r * 0.82, stroke);
            p.circle_filled(pt(0.0, -0.36), (sw * 0.65).max(1.15), color);
            p.line_segment([pt(0.0, -0.04), pt(0.0, 0.44)], stroke);
        }
        M3Icon::Logout => {
            p.add(Shape::line(
                vec![
                    pt(0.06, -0.72),
                    pt(-0.74, -0.72),
                    pt(-0.74, 0.72),
                    pt(0.06, 0.72),
                ],
                stroke,
            ));
            p.line_segment([pt(-0.22, 0.0), pt(0.76, 0.0)], stroke);
            p.line_segment([pt(0.36, -0.38), pt(0.78, 0.0)], stroke);
            p.line_segment([pt(0.36, 0.38), pt(0.78, 0.0)], stroke);
        }
        M3Icon::Login => {
            p.add(Shape::line(
                vec![
                    pt(-0.06, -0.72),
                    pt(0.74, -0.72),
                    pt(0.74, 0.72),
                    pt(-0.06, 0.72),
                ],
                stroke,
            ));
            p.line_segment([pt(-0.76, 0.0), pt(0.28, 0.0)], stroke);
            p.line_segment([pt(-0.12, -0.38), pt(0.30, 0.0)], stroke);
            p.line_segment([pt(-0.12, 0.38), pt(0.30, 0.0)], stroke);
        }
        M3Icon::Export => {
            p.add(Shape::line(
                vec![
                    pt(-0.74, 0.16),
                    pt(-0.74, 0.72),
                    pt(0.74, 0.72),
                    pt(0.74, 0.16),
                ],
                stroke,
            ));
            p.line_segment([pt(0.0, -0.72), pt(0.0, 0.28)], stroke);
            p.line_segment([pt(-0.38, -0.32), pt(0.0, -0.74)], stroke);
            p.line_segment([pt(0.38, -0.32), pt(0.0, -0.74)], stroke);
        }
        M3Icon::Warning => {
            p.add(Shape::closed_line(
                vec![pt(0.0, -0.66), pt(0.68, 0.54), pt(-0.68, 0.54)],
                stroke,
            ));
            p.line_segment([pt(0.0, -0.24), pt(0.0, 0.14)], stroke);
            p.circle_filled(pt(0.0, 0.34), (sw * 0.55).max(1.0), color);
        }
        M3Icon::ArrowForward => {
            p.line_segment([pt(-0.56, 0.0), pt(0.52, 0.0)], stroke);
            p.line_segment([pt(0.08, -0.46), pt(0.54, 0.0)], stroke);
            p.line_segment([pt(0.08, 0.46), pt(0.54, 0.0)], stroke);
        }
        M3Icon::Mail => {
            let box_rect = Rect::from_min_max(pt(-0.68, -0.46), pt(0.68, 0.46));
            p.rect_stroke(box_rect, CornerRadius::same(2), stroke, StrokeKind::Inside);
            p.add(Shape::line(
                vec![pt(-0.64, -0.40), pt(0.0, 0.08), pt(0.64, -0.40)],
                stroke,
            ));
        }
        M3Icon::Lock => {
            let body = Rect::from_min_max(pt(-0.54, -0.10), pt(0.54, 0.64));
            p.rect_stroke(body, CornerRadius::same(2), stroke, StrokeKind::Inside);
            let steps = 10;
            let mut shackle = Vec::with_capacity(steps + 1);
            for i in 0..=steps {
                let a = PI + PI * (i as f32 / steps as f32);
                shackle.push(pt(0.32 * a.cos(), -0.10 + 0.46 * a.sin()));
            }
            p.add(Shape::line(shackle, stroke));
            p.circle_filled(pt(0.0, 0.28), (sw * 0.6).max(1.1), color);
        }
        M3Icon::Shield => {
            p.add(Shape::closed_line(
                vec![
                    pt(0.0, -0.68),
                    pt(0.58, -0.42),
                    pt(0.52, 0.14),
                    pt(0.0, 0.68),
                    pt(-0.52, 0.14),
                    pt(-0.58, -0.42),
                ],
                stroke,
            ));
        }
        M3Icon::Eye | M3Icon::EyeOff => {
            let steps = 12;
            let mut top = Vec::with_capacity(steps + 1);
            let mut bot = Vec::with_capacity(steps + 1);
            for i in 0..=steps {
                let t = -1.0 + 2.0 * (i as f32 / steps as f32);
                let y = 0.42 * (1.0 - t * t);
                top.push(pt(t * 0.72, -y));
                bot.push(pt(t * 0.72, y));
            }
            p.add(Shape::line(top, stroke));
            p.add(Shape::line(bot, stroke));
            p.circle_stroke(center, r * 0.24, stroke);
            if matches!(icon, M3Icon::EyeOff) {
                p.line_segment([pt(-0.58, 0.52), pt(0.58, -0.52)], stroke);
            }
        }
        M3Icon::Key => {
            let head = pt(-0.32, 0.0);
            p.circle_stroke(head, r * 0.28, stroke);
            p.line_segment([pt(-0.04, 0.0), pt(0.68, 0.0)], stroke);
            p.line_segment([pt(0.42, 0.0), pt(0.42, 0.28)], stroke);
            p.line_segment([pt(0.66, 0.0), pt(0.66, 0.24)], stroke);
        }
        M3Icon::Folder => {
            p.add(Shape::closed_line(
                vec![
                    pt(-0.68, -0.46),
                    pt(-0.14, -0.46),
                    pt(0.02, -0.26),
                    pt(0.68, -0.26),
                    pt(0.68, 0.50),
                    pt(-0.68, 0.50),
                ],
                stroke,
            ));
        }
        M3Icon::Terminal => {
            let box_rect = Rect::from_min_max(pt(-0.68, -0.52), pt(0.68, 0.52));
            p.rect_stroke(box_rect, CornerRadius::same(2), stroke, StrokeKind::Inside);
            p.add(Shape::line(
                vec![pt(-0.40, -0.22), pt(-0.14, 0.0), pt(-0.40, 0.22)],
                stroke,
            ));
            p.line_segment([pt(0.02, 0.22), pt(0.42, 0.22)], stroke);
        }
        M3Icon::Wrench => {
            p.line_segment([pt(-0.48, 0.48), pt(0.24, -0.24)], stroke);
            p.add(Shape::line(
                vec![
                    pt(0.14, -0.58),
                    pt(0.44, -0.58),
                    pt(0.26, -0.34),
                    pt(0.44, -0.16),
                    pt(0.64, -0.34),
                    pt(0.64, -0.04),
                    pt(0.24, -0.24),
                ],
                stroke,
            ));
        }
        M3Icon::Download => {
            p.line_segment([pt(0.0, -0.60), pt(0.0, 0.22)], stroke);
            p.line_segment([pt(-0.32, -0.10), pt(0.0, 0.24)], stroke);
            p.line_segment([pt(0.32, -0.10), pt(0.0, 0.24)], stroke);
            p.add(Shape::line(
                vec![
                    pt(-0.58, 0.22),
                    pt(-0.58, 0.58),
                    pt(0.58, 0.58),
                    pt(0.58, 0.22),
                ],
                stroke,
            ));
        }
        M3Icon::Copy => {
            let back = Rect::from_min_max(pt(-0.54, -0.58), pt(0.22, 0.28));
            let front = Rect::from_min_max(pt(-0.18, -0.22), pt(0.58, 0.62));
            p.rect_stroke(back, CornerRadius::same(2), stroke, StrokeKind::Inside);
            p.rect_stroke(front, CornerRadius::same(2), stroke, StrokeKind::Inside);
        }
        M3Icon::Save => {
            p.add(Shape::closed_line(
                vec![
                    pt(-0.58, -0.58),
                    pt(0.34, -0.58),
                    pt(0.58, -0.34),
                    pt(0.58, 0.58),
                    pt(-0.58, 0.58),
                ],
                stroke,
            ));
            let inner = Rect::from_min_max(pt(-0.34, 0.08), pt(0.34, 0.56));
            p.rect_stroke(inner, CornerRadius::same(1), stroke, StrokeKind::Inside);
        }
        M3Icon::Gamepad => {
            // Smooth 20-vertex ergonomic game controller silhouette spanning [-0.95..0.95] x [-0.52..0.60]
            let g_sw = (size * 0.082).clamp(1.35, 1.85);
            let g_stroke = Stroke::new(g_sw, color);
            p.add(Shape::closed_line(
                vec![
                    pt(-0.46, -0.52),
                    pt(0.46, -0.52),
                    pt(0.66, -0.50),
                    pt(0.80, -0.34),
                    pt(0.90, -0.06),
                    pt(0.95, 0.28),
                    pt(0.90, 0.50),
                    pt(0.74, 0.60),
                    pt(0.56, 0.52),
                    pt(0.38, 0.28),
                    pt(0.26, 0.22),
                    pt(-0.26, 0.22),
                    pt(-0.38, 0.28),
                    pt(-0.56, 0.52),
                    pt(-0.74, 0.60),
                    pt(-0.90, 0.50),
                    pt(-0.95, 0.28),
                    pt(-0.90, -0.06),
                    pt(-0.80, -0.34),
                    pt(-0.66, -0.50),
                ],
                g_stroke,
            ));
            // Left D-pad cross
            let dpad_stroke = Stroke::new((g_sw * 0.92).max(1.25), color);
            p.line_segment([pt(-0.60, -0.15), pt(-0.24, -0.15)], dpad_stroke);
            p.line_segment([pt(-0.42, -0.33), pt(-0.42, 0.03)], dpad_stroke);
            // Right staggered action dots
            let btn_r = (g_sw * 0.72).clamp(1.05, 1.45);
            p.circle_filled(pt(0.30, -0.24), btn_r, color);
            p.circle_filled(pt(0.52, -0.04), btn_r, color);
        }
        M3Icon::User => {
            // Crisp user silhouette: head circle + curved shoulders
            let u_sw = (size * 0.095).clamp(1.35, 1.9);
            let u_stroke = Stroke::new(u_sw, color);
            p.circle_stroke(pt(0.0, -0.34), r * 0.32, u_stroke);
            p.add(Shape::line(
                vec![
                    pt(-0.62, 0.58),
                    pt(-0.56, 0.34),
                    pt(-0.34, 0.18),
                    pt(0.0, 0.13),
                    pt(0.34, 0.18),
                    pt(0.56, 0.34),
                    pt(0.62, 0.58),
                ],
                u_stroke,
            ));
        }
    }
}

/// Paints a Material 3 clipped ripple wave from the last pointer click on `response`.
/// Emphasized Material 3 easing curve (fast launch, smooth deceleration).
pub fn m3_emphasized_ease(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    if t < 0.35 {
        let u = t / 0.35;
        0.65 * (1.0 - (1.0 - u).powi(3))
    } else {
        let u = (t - 0.35) / 0.65;
        0.65 + 0.35 * (1.0 - (1.0 - u).powi(3))
    }
}

#[derive(Clone, Copy)]
struct M3RippleState {
    origin: Pos2,
    press_start: f64,
    release_time: Option<f64>,
    was_down: bool,
}

fn push_unique_vertex(pts: &mut Vec<Pos2>, pt: Pos2) {
    if pts.last().is_none_or(|prev| prev.distance_sq(pt) > 1e-6) {
        pts.push(pt);
    }
}

fn finish_closed_polygon(pts: &mut Vec<Pos2>) {
    while pts.len() > 1 && pts[0].distance_sq(*pts.last().unwrap()) <= 1e-6 {
        pts.pop();
    }
}

fn append_corner_arc(pts: &mut Vec<Pos2>, center: Pos2, radius: f32, start_ang: f32, end_ang: f32) {
    const SEGMENTS: usize = 8;
    for i in 0..=SEGMENTS {
        let t = i as f32 / SEGMENTS as f32;
        let ang = start_ang + (end_ang - start_ang) * t;
        push_unique_vertex(
            pts,
            Pos2::new(center.x + radius * ang.cos(), center.y + radius * ang.sin()),
        );
    }
}

fn clamped_corner_radii(rect: Rect, corner_radius: CornerRadius) -> [f32; 4] {
    let max_r = (rect.width().min(rect.height()) * 0.5).max(0.0);
    [
        f32::from(corner_radius.nw).min(max_r),
        f32::from(corner_radius.ne).min(max_r),
        f32::from(corner_radius.se).min(max_r),
        f32::from(corner_radius.sw).min(max_r),
    ]
}

fn rounded_rect_polygon(rect: Rect, corner_radius: CornerRadius) -> Vec<Pos2> {
    let [nw, ne, se, sw] = clamped_corner_radii(rect, corner_radius);
    let mut pts = Vec::with_capacity(36);

    if nw > 0.5 {
        append_corner_arc(&mut pts, Pos2::new(rect.left() + nw, rect.top() + nw), nw, PI, 1.5 * PI);
    } else {
        push_unique_vertex(&mut pts, Pos2::new(rect.left(), rect.top()));
    }

    if ne > 0.5 {
        append_corner_arc(
            &mut pts,
            Pos2::new(rect.right() - ne, rect.top() + ne),
            ne,
            1.5 * PI,
            2.0 * PI,
        );
    } else {
        push_unique_vertex(&mut pts, Pos2::new(rect.right(), rect.top()));
    }

    if se > 0.5 {
        append_corner_arc(
            &mut pts,
            Pos2::new(rect.right() - se, rect.bottom() - se),
            se,
            0.0,
            0.5 * PI,
        );
    } else {
        push_unique_vertex(&mut pts, Pos2::new(rect.right(), rect.bottom()));
    }

    if sw > 0.5 {
        append_corner_arc(
            &mut pts,
            Pos2::new(rect.left() + sw, rect.bottom() - sw),
            sw,
            0.5 * PI,
            PI,
        );
    } else {
        push_unique_vertex(&mut pts, Pos2::new(rect.left(), rect.bottom()));
    }

    finish_closed_polygon(&mut pts);
    pts
}

#[inline]
fn edge_cross(a: Pos2, b: Pos2, p: Pos2) -> f32 {
    (b.x - a.x) * (p.y - a.y) - (b.y - a.y) * (p.x - a.x)
}

fn clip_polygon_to_convex_cw(mut subject: Vec<Pos2>, clip: &[Pos2]) -> Vec<Pos2> {
    if clip.len() < 3 || subject.len() < 3 {
        return Vec::new();
    }

    for i in 0..clip.len() {
        let a = clip[i];
        let b = clip[(i + 1) % clip.len()];
        if subject.len() < 3 {
            return Vec::new();
        }
        let mut output = Vec::with_capacity(subject.len() + 2);
        let mut s = *subject.last().unwrap();
        let mut s_cross = edge_cross(a, b, s);

        for &e in &subject {
            let e_cross = edge_cross(a, b, e);
            let s_in = s_cross >= -1e-4;
            let e_in = e_cross >= -1e-4;

            if e_in {
                if !s_in {
                    let denom = s_cross - e_cross;
                    let inter = if denom.abs() > 1e-8 {
                        let t = (s_cross / denom).clamp(0.0, 1.0);
                        Pos2::new(s.x + (e.x - s.x) * t, s.y + (e.y - s.y) * t)
                    } else {
                        e
                    };
                    push_unique_vertex(&mut output, inter);
                }
                push_unique_vertex(&mut output, e);
            } else if s_in {
                let denom = s_cross - e_cross;
                let inter = if denom.abs() > 1e-8 {
                    let t = (s_cross / denom).clamp(0.0, 1.0);
                    Pos2::new(s.x + (e.x - s.x) * t, s.y + (e.y - s.y) * t)
                } else {
                    s
                };
                push_unique_vertex(&mut output, inter);
            }
            s = e;
            s_cross = e_cross;
        }
        finish_closed_polygon(&mut output);
        subject = output;
    }

    subject
}

fn clipped_ripple_polygon(
    rect: Rect,
    corner_radius: CornerRadius,
    origin: Pos2,
    radius: f32,
) -> Vec<Pos2> {
    const CIRCLE_STEPS: usize = 36;
    let mut circle = Vec::with_capacity(CIRCLE_STEPS);
    for i in 0..CIRCLE_STEPS {
        let ang = (i as f32 / CIRCLE_STEPS as f32) * 2.0 * PI;
        circle.push(Pos2::new(
            origin.x + radius * ang.cos(),
            origin.y + radius * ang.sin(),
        ));
    }
    let clip = rounded_rect_polygon(rect, corner_radius);
    clip_polygon_to_convex_cw(circle, &clip)
}

fn paint_clipped_ripple_circle(
    painter: &egui::Painter,
    rect: Rect,
    corner_radius: CornerRadius,
    origin: Pos2,
    radius: f32,
    color: Color32,
) {
    if color.a() == 0 || radius <= 0.5 || rect.width() <= 0.0 || rect.height() <= 0.0 {
        return;
    }

    let max_dx = (origin.x - rect.left()).abs().max((rect.right() - origin.x).abs());
    let max_dy = (origin.y - rect.top()).abs().max((rect.bottom() - origin.y).abs());
    let cover_r = (radius - 0.5).max(0.0);
    if max_dx * max_dx + max_dy * max_dy <= cover_r * cover_r {
        painter.rect_filled(rect, corner_radius, color);
        return;
    }

    let [nw, ne, se, sw] = clamped_corner_radii(rect, corner_radius);
    if origin.x - radius >= rect.left() + nw.max(sw)
        && origin.x + radius <= rect.right() - ne.max(se)
        && origin.y - radius >= rect.top() + nw.max(ne)
        && origin.y + radius <= rect.bottom() - sw.max(se)
    {
        painter.circle_filled(origin, radius, color);
        return;
    }

    let pts = clipped_ripple_polygon(rect, corner_radius, origin, radius);
    if pts.len() >= 3 {
        painter.add(Shape::convex_polygon(pts, color, Stroke::NONE));
    }
}

/// Renders Flutter-accurate dual-layer `InkWell` feedback:
/// 1) Soft full-shape highlight fill while pressed/held.
/// 2) Feathered radial ink splash that expands from pointer-down toward center and fades smoothly after release,
/// clipped accurately to `corner_radius` inside `rect`.
pub fn paint_m3_ripple(
    ui: &Ui,
    rect: Rect,
    corner_radius: CornerRadius,
    response: &Response,
    tint: Color32,
    animations_enabled: bool,
) {
    let ripple_id = response.id.with("m3_ripple");
    if !animations_enabled {
        ui.ctx().data_mut(|d| d.remove::<M3RippleState>(ripple_id));
        return;
    }

    let now = ui.ctx().input(|i| i.time);
    let is_down = response.is_pointer_button_down_on();
    let clicked = response.clicked();
    let pointer_origin = response
        .interact_pointer_pos()
        .or_else(|| ui.ctx().input(|i| i.pointer.press_origin()))
        .unwrap_or(rect.center());
    let clamped_origin = Pos2::new(
        pointer_origin.x.clamp(rect.left(), rect.right()),
        pointer_origin.y.clamp(rect.top(), rect.bottom()),
    );

    let prev = ui.ctx().data(|d| d.get_temp::<M3RippleState>(ripple_id));
    let next = if is_down {
        match prev {
            Some(mut s) if s.was_down => {
                s.release_time = None;
                Some(s)
            }
            _ => Some(M3RippleState {
                origin: clamped_origin,
                press_start: now,
                release_time: None,
                was_down: true,
            }),
        }
    } else if let Some(mut s) = prev {
        if s.was_down {
            s.was_down = false;
            s.release_time = Some(now);
        }
        Some(s)
    } else if clicked {
        Some(M3RippleState {
            origin: clamped_origin,
            press_start: now,
            release_time: Some(now),
            was_down: false,
        })
    } else {
        None
    };

    let Some(s) = next else {
        return;
    };

    let max_dx = (s.origin.x - rect.left())
        .abs()
        .max((rect.right() - s.origin.x).abs());
    let max_dy = (s.origin.y - rect.top())
        .abs()
        .max((rect.bottom() - s.origin.y).abs());
    let max_r = (max_dx * max_dx + max_dy * max_dy).sqrt() + 3.0;

    let hold_elapsed = (now - s.press_start).max(0.0);
    let expand_dur = if s.release_time.is_some() { 0.24_f64 } else { 0.32_f64 };
    let expand_t = (hold_elapsed / expand_dur).clamp(0.0, 1.0) as f32;
    let eased_r = m3_emphasized_ease(expand_t);
    let radius = (max_r * (0.30 + 0.72 * eased_r)).max(3.0);

    let highlight_in = (hold_elapsed / 0.10).clamp(0.0, 1.0) as f32;
    let splash_in = (hold_elapsed / 0.06).clamp(0.0, 1.0) as f32;

    let fade_out = if let Some(rel) = s.release_time {
        let fade_dur = 0.28_f64;
        let fade_elapsed = (now - rel).max(0.0);
        if fade_elapsed >= fade_dur {
            ui.ctx().data_mut(|d| d.remove::<M3RippleState>(ripple_id));
            return;
        }
        (1.0 - (fade_elapsed / fade_dur) as f32).powf(1.5)
    } else {
        1.0
    };

    ui.ctx().data_mut(|d| d.insert_temp(ripple_id, s));

    // Flutter InkRipple drifts splash center from touch origin slightly toward box center.
    let c = rect.center();
    let drift_origin = Pos2::new(
        s.origin.x + (c.x - s.origin.x) * eased_r * 0.42,
        s.origin.y + (c.y - s.origin.y) * eased_r * 0.42,
    );

    let clipped = ui.painter().with_clip_rect(rect);

    // Layer 1: Soft InkWell pressed highlight (~5% peak opacity).
    let highlight_alpha = (13.0 * highlight_in * fade_out).round().clamp(0.0, 255.0) as u8;
    if highlight_alpha > 0 {
        clipped.rect_filled(
            rect,
            corner_radius,
            Color32::from_rgba_unmultiplied(tint.r(), tint.g(), tint.b(), highlight_alpha),
        );
    }

    // Layer 2: Soft feathered radial splash (~10% total peak across 3 concentric rings).
    let splash_peak = 26.0 * splash_in * fade_out;
    for (r_scale, weight) in [(1.08_f32, 0.28_f32), (0.92, 0.38), (0.72, 0.34)] {
        let layer_alpha = (splash_peak * weight).round().clamp(0.0, 255.0) as u8;
        if layer_alpha > 0 {
            paint_clipped_ripple_circle(
                &clipped,
                rect,
                corner_radius,
                drift_origin,
                radius * r_scale,
                Color32::from_rgba_unmultiplied(tint.r(), tint.g(), tint.b(), layer_alpha),
            );
        }
    }

    if s.release_time.is_some() || expand_t < 1.0 || highlight_in < 1.0 {
        ui.ctx().request_repaint();
    }
}

/// Borderless Material 3 tonal surface container.
pub fn m3_surface_card<R>(
    ui: &mut Ui,
    fill: Color32,
    radius: u8,
    margin: Margin,
    add_contents: impl FnOnce(&mut Ui) -> R,
) -> egui::InnerResponse<R> {
    Frame::NONE
        .fill(fill)
        .stroke(Stroke::NONE)
        .corner_radius(CornerRadius::same(radius))
        .inner_margin(margin)
        .show(ui, add_contents)
}

/// Borderless Material 3 tonal input field container (smooth animated 1.6px primary outline on focus).
pub fn m3_filled_input<R>(
    ui: &mut Ui,
    fill: Color32,
    focused: bool,
    radius: u8,
    margin: Margin,
    add_contents: impl FnOnce(&mut Ui) -> R,
) -> egui::InnerResponse<R> {
    let focus_id = ui.next_auto_id().with("m3_input_focus");
    let anim_dur = ui.style().animation_time.min(0.14);
    let focus_t = ui.ctx().animate_bool_with_time(focus_id, focused, anim_dur);
    let stroke = if focus_t > 0.01 {
        let p = palette(ui.ctx()).primary;
        let alpha = (255.0 * focus_t).round().clamp(0.0, 255.0) as u8;
        Stroke::new(
            1.0 + 0.6 * focus_t,
            Color32::from_rgba_unmultiplied(p.r(), p.g(), p.b(), alpha),
        )
    } else {
        Stroke::NONE
    };
    Frame::NONE
        .fill(fill)
        .stroke(stroke)
        .corner_radius(CornerRadius::same(radius))
        .inner_margin(margin)
        .show(ui, add_contents)
}

/// Full-pill Material 3 disabled button for busy or unavailable actions.
pub fn m3_disabled_button(ui: &mut Ui, text: &str, width: Option<f32>, height: f32) -> Response {
    let pal = palette(ui.ctx());
    let font_size = 11.8;
    let galley = ui.painter().layout_no_wrap(
        text.to_owned(),
        crate::ui::semibold_font(ui.ctx(), font_size),
        pal.outline,
    );
    let desired_w = width.unwrap_or_else(|| (galley.size().x + 26.0).max(height));
    let (rect, response) = ui.allocate_exact_size(Vec2::new(desired_w, height), Sense::hover());
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        let cr = CornerRadius::same((height * 0.5).round() as u8);
        p.rect_filled(rect, cr, pal.surface_container_highest);
        p.galley(
            Pos2::new(
                rect.center().x - galley.size().x * 0.5,
                rect.center().y - galley.size().y * 0.5,
            ),
            galley,
            pal.outline,
        );
    }
    response
}

/// Material 3 linear progress bar with smooth eased fill interpolation and traveling shimmer.
#[allow(clippy::too_many_arguments)]
pub fn m3_progress_bar(
    ui: &mut Ui,
    anim_id: egui::Id,
    target_frac: f32,
    height: f32,
    track_color: Color32,
    fill_color: Color32,
    active: bool,
    animations_enabled: bool,
    window_visible: bool,
) {
    let ctx = ui.ctx().clone();
    let width = ui.available_width().max(40.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
    let p = ui.painter();
    let cr = CornerRadius::same((height * 0.5).ceil().clamp(2.0, 8.0) as u8);
    p.rect_filled(rect, cr, track_color);

    let clamped_target = target_frac.clamp(0.0, 1.0);
    let anim_frac = ctx.animate_value_with_time(
        anim_id,
        clamped_target,
        if animations_enabled { 0.22 } else { 0.0 },
    );
    if window_visible && (anim_frac - clamped_target).abs() > 0.005 {
        ctx.request_repaint();
    }

    if anim_frac > 0.0 {
        let fill_w = (rect.width() * anim_frac).max(height);
        let fill_rect = Rect::from_min_size(rect.min, Vec2::new(fill_w, rect.height()));
        p.rect_filled(fill_rect, cr, fill_color);

        // Subtle traveling shimmer highlight matching the main menu loading bar.
        if animations_enabled && active && fill_w > 12.0 {
            let time = ctx.input(|i| i.time) as f32;
            let cycle = (time * 1.15).fract();
            let shimmer_w = (fill_w * 0.30).clamp(10.0, 48.0);
            let x = fill_rect.left() - shimmer_w + (fill_w + shimmer_w) * cycle;
            let clipped_min_x = x.max(fill_rect.left());
            let clipped_max_x = (x + shimmer_w).min(fill_rect.right());
            if clipped_max_x > clipped_min_x {
                let shimmer_rect = Rect::from_min_max(
                    Pos2::new(clipped_min_x, fill_rect.top()),
                    Pos2::new(clipped_max_x, fill_rect.bottom()),
                );
                p.rect_filled(shimmer_rect, cr, Color32::from_white_alpha(64));
            }
            if window_visible {
                ctx.request_repaint();
            }
        }
    }
}

/// Circular borderless Material 3 icon button with hover/press state layer and ripple.
#[allow(clippy::too_many_arguments)]
pub fn m3_icon_button(
    ui: &mut Ui,
    id_salt: impl Hash + Debug,
    icon: M3Icon,
    size: f32,
    tint: Color32,
    hover_tint: Color32,
    hover_overlay: Color32,
    spin_angle: f32,
    animations_enabled: bool,
) -> Response {
    let id = ui.make_persistent_id(id_salt);
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
    let response = response.on_hover_cursor(CursorIcon::PointingHand);

    let dur = if animations_enabled { 0.12 } else { 0.0 };
    let hover_t = ui
        .ctx()
        .animate_bool_with_time(id.with("hover"), response.hovered(), dur);
    let down = response.is_pointer_button_down_on();
    let overlay_alpha = if down && !animations_enabled {
        0.12
    } else {
        0.08 * hover_t
    };
    let fg = lerp_color(tint, hover_tint, hover_t);

    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        let center = rect.center();
        let r = size * 0.5;
        if overlay_alpha > 0.004 {
            let a = (overlay_alpha * 255.0).round().clamp(0.0, 255.0) as u8;
            p.circle_filled(
                center,
                r,
                Color32::from_rgba_unmultiplied(
                    hover_overlay.r(),
                    hover_overlay.g(),
                    hover_overlay.b(),
                    a,
                ),
            );
        }
        paint_m3_ripple(
            ui,
            rect,
            CornerRadius::same(r.round() as u8),
            &response,
            hover_overlay,
            animations_enabled,
        );
        let icon_scale = match icon {
            M3Icon::Gamepad => 0.68,
            M3Icon::User => 0.56,
            _ => 0.48,
        };
        paint_m3_icon(p, center, size * icon_scale, icon, fg, spin_angle);
    }

    response
}

/// Full-pill Material 3 tonal/filled button with optional vector icon, state layer, and ripple.
#[allow(clippy::too_many_arguments)]
pub fn m3_tonal_button(
    ui: &mut Ui,
    icon: Option<M3Icon>,
    text: &str,
    width: Option<f32>,
    height: f32,
    bg: Color32,
    fg: Color32,
    state_overlay: Color32,
    animations_enabled: bool,
) -> Response {
    let is_narrow = width.is_some_and(|w| w < 90.0);
    let font_size = if is_narrow { 11.0 } else { 11.8 };
    let pad_x = if icon.is_some() { 11.0 } else { 13.0 };
    let icon_sz = if icon.is_some() {
        if is_narrow { 14.5 } else { 16.5 }
    } else {
        0.0
    };
    let icon_gap = if icon.is_some() && !text.is_empty() {
        if is_narrow { 4.5 } else { 6.0 }
    } else {
        0.0
    };

    let text_galley = ui.painter().layout_no_wrap(
        text.to_owned(),
        crate::ui::semibold_font(ui.ctx(), font_size),
        fg,
    );
    let content_w = icon_sz + icon_gap + text_galley.size().x;
    let desired_w = width.unwrap_or_else(|| (content_w + pad_x * 2.0).max(height));
    let (rect, response) = ui.allocate_exact_size(Vec2::new(desired_w, height), Sense::click());
    let response = response.on_hover_cursor(CursorIcon::PointingHand);

    let dur = if animations_enabled { 0.12 } else { 0.0 };
    let hover_t = ui
        .ctx()
        .animate_bool_with_time(response.id.with("hover"), response.hovered(), dur);
    let layer_alpha = if response.is_pointer_button_down_on() && !animations_enabled {
        0.12
    } else {
        0.08 * hover_t
    };
    let fill = state_layer(bg, state_overlay, layer_alpha);
    let fg_now = lerp_color(fg, state_overlay, hover_t * 0.25);

    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        let cr = CornerRadius::same((height * 0.5).round() as u8);
        p.rect_filled(rect, cr, fill);
        paint_m3_ripple(ui, rect, cr, &response, state_overlay, animations_enabled);

        let galley = ui.painter().layout_no_wrap(
            text.to_owned(),
            crate::ui::semibold_font(ui.ctx(), font_size),
            fg_now,
        );
        let total_content_w = icon_sz + icon_gap + galley.size().x;
        let start_x = rect.center().x - total_content_w * 0.5;
        if let Some(ic) = icon {
            let ic_center = Pos2::new((start_x + icon_sz * 0.5).round(), rect.center().y.round());
            paint_m3_icon(p, ic_center, icon_sz, ic, fg_now, 0.0);
        }
        if !text.is_empty() {
            let text_pos = Pos2::new(
                start_x + icon_sz + icon_gap,
                rect.center().y - galley.size().y * 0.5,
            );
            p.galley(text_pos, galley, fg_now);
        }
    }

    response
}

/// Material 3 filter chip (`secondary_container` when selected, subtle outline when unselected).
pub fn m3_filter_chip(
    ui: &mut Ui,
    label: &str,
    selected: bool,
    width: Option<f32>,
    height: f32,
    animations_enabled: bool,
) -> Response {
    let pal = palette(ui.ctx());
    let font_size = 10.8;
    let base_fg = if selected {
        pal.on_secondary_container
    } else {
        pal.on_surface_variant
    };
    let galley = ui.painter().layout_no_wrap(
        label.to_owned(),
        crate::ui::semibold_font(ui.ctx(), font_size),
        base_fg,
    );
    let desired_w = width.unwrap_or_else(|| (galley.size().x + 20.0).max(40.0));
    let (rect, response) = ui.allocate_exact_size(Vec2::new(desired_w, height), Sense::click());
    let response = response.on_hover_cursor(CursorIcon::PointingHand);

    let dur = if animations_enabled { 0.12 } else { 0.0 };
    let hover_t = ui
        .ctx()
        .animate_bool_with_time(response.id.with("hover"), response.hovered(), dur);
    let layer_alpha = if response.is_pointer_button_down_on() && !animations_enabled {
        0.12
    } else {
        0.08 * hover_t
    };

    let base_bg = if selected {
        pal.secondary_container
    } else {
        pal.surface_container_low
    };
    let fill = state_layer(base_bg, pal.on_surface, layer_alpha);
    let fg = if selected {
        pal.on_secondary_container
    } else {
        lerp_color(pal.on_surface_variant, pal.on_surface, hover_t)
    };

    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        let cr = CornerRadius::same(12);
        p.rect_filled(rect, cr, fill);
        if !selected {
            let border = lerp_color(pal.outline_variant, pal.outline, hover_t);
            p.rect_stroke(rect, cr, Stroke::new(1.0, border), StrokeKind::Inside);
        }
        paint_m3_ripple(ui, rect, cr, &response, pal.primary, animations_enabled);

        let text_galley = ui.painter().layout_no_wrap(
            label.to_owned(),
            crate::ui::semibold_font(ui.ctx(), font_size),
            fg,
        );
        let pos = Pos2::new(
            rect.center().x - text_galley.size().x * 0.5,
            rect.center().y - text_galley.size().y * 0.5,
        );
        p.galley(pos, text_galley, fg);
    }

    response
}

/// Material 3 expressive Switch preserving `freeton_ios_toggle` animation ID stability.
pub fn m3_switch(
    ui: &mut Ui,
    id_salt: impl Hash + Debug,
    on: bool,
    connecting: bool,
    animations_enabled: bool,
    size: Vec2,
) -> Response {
    let pal = palette(ui.ctx());
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let response = response.on_hover_cursor(CursorIcon::PointingHand);

    let anim_time = if animations_enabled { 0.16 } else { 0.0 };
    // Preserve exact animation ID salt from `ios_toggle_switch` so collapsing banners never snap.
    let anim_id = egui::Id::unique("freeton_ios_toggle").with(id_salt);
    let t = ui.ctx().animate_bool_with_time(anim_id, on, anim_time);

    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        let radius = rect.height() * 0.5;
        let cr = CornerRadius::same(radius.round() as u8);

        let track_color = if connecting {
            pal.warning
        } else {
            lerp_color(pal.surface_container_highest, pal.primary, t)
        };

        if connecting && animations_enabled {
            let phase = (ui.ctx().input(|i| i.time) as f32 * 2.4).fract();
            let expand = phase * 5.0;
            let halo_alpha = ((1.0 - phase) * 90.0).round().clamp(0.0, 255.0) as u8;
            let halo_rect = rect.expand(expand);
            p.rect_stroke(
                halo_rect,
                CornerRadius::same((radius + expand).round().min(255.0) as u8),
                Stroke::new(
                    2.0,
                    Color32::from_rgba_unmultiplied(
                        pal.warning.r(),
                        pal.warning.g(),
                        pal.warning.b(),
                        halo_alpha,
                    ),
                ),
                StrokeKind::Outside,
            );
            ui.ctx().request_repaint();
        }

        p.rect_filled(rect, cr, track_color);

        if !connecting && t < 0.98 {
            let border_alpha = ((1.0 - t) * 255.0).round().clamp(0.0, 255.0) as u8;
            let outline = Color32::from_rgba_unmultiplied(
                pal.outline.r(),
                pal.outline.g(),
                pal.outline.b(),
                border_alpha,
            );
            p.rect_stroke(rect, cr, Stroke::new(2.0, outline), StrokeKind::Inside);
        }

        let hover_t = ui.ctx().animate_bool_with_time(
            anim_id.with("hover"),
            response.hovered(),
            if animations_enabled { 0.14 } else { 0.0 },
        );
        let pressed_t = ui.ctx().animate_bool_with_time(
            anim_id.with("press"),
            response.is_pointer_button_down_on(),
            if animations_enabled { 0.10 } else { 0.0 },
        );
        let off_r = (rect.height() * 0.25).max(5.5);
        let on_r = (rect.height() * 0.375).max(8.0);
        let base_r = off_r + (on_r - off_r) * t;
        let pressed_r = (rect.height() * 0.4375).max(on_r + 1.5);
        let knob_r = base_r + (pressed_r - base_r) * pressed_t;
        let min_x = rect.left() + radius;
        let max_x = rect.right() - radius;
        let ease_x = t * t * (3.0 - 2.0 * t);
        let knob_x = min_x + (max_x - min_x) * ease_x;
        let knob_center = Pos2::new(knob_x, rect.center().y);

        let state_alpha_f = (20.0 * hover_t).max(31.0 * pressed_t);
        if state_alpha_f > 0.5 {
            let halo_tint = if on { pal.primary } else { pal.on_surface };
            let state_r = (rect.height() * 0.625).max(on_r + 5.0);
            let halo_alpha = state_alpha_f.round().clamp(0.0, 255.0) as u8;
            p.circle_filled(
                knob_center,
                state_r,
                Color32::from_rgba_unmultiplied(
                    halo_tint.r(),
                    halo_tint.g(),
                    halo_tint.b(),
                    halo_alpha,
                ),
            );
        }

        let interact_t = hover_t.max(pressed_t);
        let thumb_color = if connecting {
            pal.warning_container
        } else {
            let off_thumb = lerp_color(pal.outline, pal.on_surface_variant, 0.55 * interact_t);
            let on_thumb = lerp_color(pal.on_primary, pal.primary_container, 0.35 * interact_t);
            lerp_color(off_thumb, on_thumb, t)
        };
        p.circle_filled(knob_center, knob_r, thumb_color);

        if t > 0.35 && !connecting {
            let check_alpha = (((t - 0.35) / 0.65) * 255.0).round().clamp(0.0, 255.0) as u8;
            let check_col = Color32::from_rgba_unmultiplied(
                pal.primary.r(),
                pal.primary.g(),
                pal.primary.b(),
                check_alpha,
            );
            paint_m3_icon(p, knob_center, knob_r * 1.15, M3Icon::Check, check_col, 0.0);
        }
    }

    response
}

/// Renders a Flutter `SwitchListTile`-style row with rounded hover/InkWell ripple and an M3 switch.
/// Returns `true` when clicked anywhere on the row or switch, preserving `id_salt` on `m3_switch`.
pub fn m3_toggle_list_row(
    ui: &mut Ui,
    id_salt: &str,
    label: &str,
    value: bool,
    animations_enabled: bool,
) -> bool {
    let pal = palette(ui.ctx());
    let row_w = ui.available_width().max(120.0);
    let row_h = 30.0;
    let switch_size = Vec2::new(44.0, 24.0);
    let pad_x = 6.0;

    let row_id = ui.make_persistent_id(id_salt).with("toggle_row");
    let hover_mem_id = row_id.with("hover_mem");
    let prev_hovered = ui.ctx().data(|d| d.get_temp::<bool>(hover_mem_id).unwrap_or(false));
    let hover_t = ui.ctx().animate_bool_with_time(
        row_id.with("hover_anim"),
        prev_hovered,
        if animations_enabled { 0.12 } else { 0.0 },
    );

    let (row_rect, row_resp) = ui.allocate_exact_size(Vec2::new(row_w, row_h), Sense::click());
    let row_resp = row_resp.on_hover_cursor(CursorIcon::PointingHand);

    if ui.is_rect_visible(row_rect) {
        let cr = CornerRadius::same(12);
        if hover_t > 0.004 {
            let alpha = (20.0 * hover_t).round().clamp(0.0, 255.0) as u8;
            ui.painter().rect_filled(
                row_rect,
                cr,
                Color32::from_rgba_unmultiplied(
                    pal.on_surface.r(),
                    pal.on_surface.g(),
                    pal.on_surface.b(),
                    alpha,
                ),
            );
        }
        paint_m3_ripple(ui, row_rect, cr, &row_resp, pal.primary, animations_enabled);
    }

    let switch_rect = Rect::from_min_size(
        Pos2::new(
            row_rect.right() - pad_x - switch_size.x,
            row_rect.center().y - switch_size.y * 0.5,
        ),
        switch_size,
    );
    let label_max_w = (switch_rect.left() - row_rect.left() - pad_x - 8.0).max(60.0);
    let label_galley = ui.painter().layout(
        label.to_owned(),
        egui::FontId::proportional(11.5),
        pal.on_surface,
        label_max_w,
    );
    if ui.is_rect_visible(row_rect) {
        ui.painter().galley(
            Pos2::new(
                row_rect.left() + pad_x,
                row_rect.center().y - label_galley.size().y * 0.5,
            ),
            label_galley,
            pal.on_surface,
        );
    }

    let mut switch_clicked = false;
    let mut switch_hovered = false;
    ui.scope_builder(
        egui::UiBuilder::new()
            .id_salt(row_id.with("sw_slot"))
            .max_rect(switch_rect),
        |ui| {
            let sw_resp = m3_switch(ui, id_salt, value, false, animations_enabled, switch_size);
            switch_clicked = sw_resp.clicked();
            switch_hovered = sw_resp.hovered();
        },
    );

    let now_hovered = row_resp.hovered() || switch_hovered;
    ui.ctx()
        .data_mut(|d| d.insert_temp(hover_mem_id, now_hovered));

    row_resp.clicked() || switch_clicked
}

#[cfg(test)]
mod tests {
    use super::*;

    fn point_inside_rounded_pill(pt: Pos2, rect: Rect, r: f32, eps: f32) -> bool {
        if pt.x < rect.left() - eps
            || pt.x > rect.right() + eps
            || pt.y < rect.top() - eps
            || pt.y > rect.bottom() + eps
        {
            return false;
        }
        let cx = pt.x.clamp(rect.left() + r, rect.right() - r);
        let cy = pt.y.clamp(rect.top() + r, rect.bottom() - r);
        let dx = pt.x - cx;
        let dy = pt.y - cy;
        (dx * dx + dy * dy).sqrt() <= r + eps
    }

    #[test]
    fn test_clipped_ripple_polygon_stays_strictly_inside_rounded_pill() {
        let rect = Rect::from_min_size(Pos2::new(14.0, 560.0), Vec2::new(110.0, 36.0));
        let cr = CornerRadius::same(18);
        let origin = Pos2::new(rect.left() + 26.0, rect.center().y);

        for radius in [14.0_f32, 24.0, 42.0, 72.0] {
            let pts = clipped_ripple_polygon(rect, cr, origin, radius);
            assert!(
                pts.len() >= 3,
                "clipped ripple polygon at r={radius} must be non-empty"
            );
            for pt in pts {
                assert!(
                    point_inside_rounded_pill(pt, rect, 18.0, 0.05),
                    "ripple vertex {pt:?} at radius={radius} leaked outside rounded pill {rect:?}"
                );
            }
        }
    }

    #[test]
    fn test_m3_ripple_expands_on_hold_and_fades_after_release() {
        let ctx = egui::Context::default();
        let mut btn_rect = Rect::NOTHING;
        let btn_center = Pos2::new(69.0, 26.0);

        let run_btn_frame = |time: f64, events: Vec<egui::Event>, btn_rect_out: &mut Rect| {
            let mut out = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(200.0, 80.0))),
                    time: Some(time),
                    events,
                    ..Default::default()
                },
                |ui| {
                    ui.add_space(8.0);
                    let resp = m3_tonal_button(
                        ui,
                        Some(M3Icon::Settings),
                        "Cài đặt",
                        Some(110.0),
                        36.0,
                        Color32::from_rgb(0x25, 0x2B, 0x2A),
                        Color32::WHITE,
                        Color32::WHITE,
                        true,
                    );
                    *btn_rect_out = resp.rect;
                },
            );
            out.textures_delta.clear();
        };

        // Warm-up frame so button rect is known.
        run_btn_frame(0.0, vec![], &mut btn_rect);
        let press_pos = btn_rect.center();

        // Pointer down & hold across t = 0.05, 0.20, 0.50 -> ripple stays active while held.
        run_btn_frame(
            0.05,
            vec![
                egui::Event::PointerMoved(press_pos),
                egui::Event::PointerButton {
                    pos: press_pos,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
            &mut btn_rect,
        );
        run_btn_frame(0.20, vec![], &mut btn_rect);
        run_btn_frame(0.50, vec![], &mut btn_rect);

        let ripple_id = ctx
            .memory(|m| {
                // Find stored ripple state via widget interaction at press_pos isn't needed;
                // compute exact button id the same way Ui::allocate_exact_size doesn't change.
                let _ = m;
            });
        let _ = ripple_id;

        // Check via shape geometry that a semi-transparent ripple layer is drawn while held,
        // fades after release at t = 0.60, and clears by t = 1.00.
        fn count_shapes(shapes: &[egui::epaint::ClippedShape]) -> usize {
            fn count_one(s: &egui::epaint::Shape) -> usize {
                match s {
                    egui::epaint::Shape::Vec(v) => v.iter().map(count_one).sum(),
                    egui::epaint::Shape::Noop => 0,
                    _ => 1,
                }
            }
            shapes.iter().map(|c| count_one(&c.shape)).sum()
        }

        let mut held_out = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(200.0, 80.0))),
                time: Some(0.55),
                ..Default::default()
            },
            |ui| {
                ui.add_space(8.0);
                let _ = m3_tonal_button(
                    ui,
                    Some(M3Icon::Settings),
                    "Cài đặt",
                    Some(110.0),
                    36.0,
                    Color32::from_rgb(0x25, 0x2B, 0x2A),
                    Color32::WHITE,
                    Color32::WHITE,
                    true,
                );
            },
        );
        held_out.textures_delta.clear();
        let held_shapes = count_shapes(&held_out.shapes);

        // Release pointer at t = 0.60 -> mid fade at t = 0.68 -> settled at t = 1.00.
        let _ = btn_center;
        run_btn_frame(
            0.60,
            vec![egui::Event::PointerButton {
                pos: press_pos,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            }],
            &mut btn_rect,
        );
        let mut fading_out = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(200.0, 80.0))),
                time: Some(0.68),
                ..Default::default()
            },
            |ui| {
                ui.add_space(8.0);
                let _ = m3_tonal_button(
                    ui,
                    Some(M3Icon::Settings),
                    "Cài đặt",
                    Some(110.0),
                    36.0,
                    Color32::from_rgb(0x25, 0x2B, 0x2A),
                    Color32::WHITE,
                    Color32::WHITE,
                    true,
                );
            },
        );
        fading_out.textures_delta.clear();
        let fading_shapes = count_shapes(&fading_out.shapes);

        let mut settled_out = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(200.0, 80.0))),
                time: Some(1.00),
                ..Default::default()
            },
            |ui| {
                ui.add_space(8.0);
                let _ = m3_tonal_button(
                    ui,
                    Some(M3Icon::Settings),
                    "Cài đặt",
                    Some(110.0),
                    36.0,
                    Color32::from_rgb(0x25, 0x2B, 0x2A),
                    Color32::WHITE,
                    Color32::WHITE,
                    true,
                );
            },
        );
        settled_out.textures_delta.clear();
        let settled_shapes = count_shapes(&settled_out.shapes);

        assert!(
            held_shapes > settled_shapes,
            "held press must render active ripple layer above settled baseline ({held_shapes} vs {settled_shapes})"
        );
        assert!(
            fading_shapes > settled_shapes,
            "released ripple must keep fading smoothly before clearing ({fading_shapes} vs {settled_shapes})"
        );
    }

    #[test]
    fn test_m3_switch_pressed_thumb_morphs_to_m3_28dp_ratio() {
        let ctx = egui::Context::default();
        let switch_size = Vec2::new(52.0, 32.0);
        let mut sw_rect = Rect::NOTHING;

        fn largest_circle_r(shapes: &[egui::epaint::ClippedShape]) -> f32 {
            fn visit(s: &egui::epaint::Shape, best: &mut f32) {
                match s {
                    egui::epaint::Shape::Circle(c) => {
                        if c.fill != Color32::TRANSPARENT && c.radius <= 16.0 {
                            *best = best.max(c.radius);
                        }
                    }
                    egui::epaint::Shape::Vec(v) => {
                        for item in v {
                            visit(item, best);
                        }
                    }
                    _ => {}
                }
            }
            let mut best = 0.0_f32;
            for c in shapes {
                visit(&c.shape, &mut best);
            }
            best
        }

        let mut out_idle = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(120.0, 80.0))),
                time: Some(0.0),
                ..Default::default()
            },
            |ui| {
                sw_rect = m3_switch(ui, "test_sw_morph", true, false, true, switch_size).rect;
            },
        );
        out_idle.textures_delta.clear();
        let idle_r = largest_circle_r(&out_idle.shapes);

        let press_pos = sw_rect.center();
        let mut out_down = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(120.0, 80.0))),
                time: Some(0.05),
                events: vec![
                    egui::Event::PointerMoved(press_pos),
                    egui::Event::PointerButton {
                        pos: press_pos,
                        button: egui::PointerButton::Primary,
                        pressed: true,
                        modifiers: egui::Modifiers::NONE,
                    },
                ],
                ..Default::default()
            },
            |ui| {
                let _ = m3_switch(ui, "test_sw_morph", true, false, true, switch_size);
            },
        );
        out_down.textures_delta.clear();

        let mut out_held = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(120.0, 80.0))),
                time: Some(0.25),
                ..Default::default()
            },
            |ui| {
                let _ = m3_switch(ui, "test_sw_morph", true, false, true, switch_size);
            },
        );
        out_held.textures_delta.clear();
        // Exclude the outer 40dp state-layer halo (radius = 20.0) already filtered by <= 16.0.
        let held_r = largest_circle_r(&out_held.shapes);

        assert!(
            held_r > idle_r + 1.2,
            "pressed M3 switch thumb must expand toward 28dp ratio (idle_r={idle_r:.2}, held_r={held_r:.2})"
        );
    }
}
