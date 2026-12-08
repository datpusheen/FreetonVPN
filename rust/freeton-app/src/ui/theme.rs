use egui::Color32;
use freeton_core::storage::UiThemeMode;

/// Material Design 3 dark tonal color roles used across Freeton VPN's UI.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct M3Palette {
    pub surface: Color32,
    pub surface_container_low: Color32,
    pub surface_container: Color32,
    pub surface_container_high: Color32,
    pub surface_container_highest: Color32,
    pub primary: Color32,
    pub on_primary: Color32,
    pub primary_container: Color32,
    pub on_primary_container: Color32,
    pub secondary_container: Color32,
    pub on_secondary_container: Color32,
    pub on_surface: Color32,
    pub on_surface_variant: Color32,
    pub outline: Color32,
    pub outline_variant: Color32,
    pub success: Color32,
    pub success_container: Color32,
    pub on_success_container: Color32,
    pub warning: Color32,
    pub warning_container: Color32,
    pub on_warning_container: Color32,
    pub error: Color32,
    pub error_container: Color32,
    pub on_error_container: Color32,
    pub globe_ocean: Color32,
    pub globe_land_connected: Color32,
    pub globe_land_idle: Color32,
    pub globe_horizon: Color32,
    pub globe_rim: Color32,
}

impl M3Palette {
    /// Resolves the active Material 3 dark palette for `mode`, falling back to `teal()`
    /// if `UiThemeMode::System` has no available Windows accent color.
    pub fn for_mode(mode: UiThemeMode, windows_accent: Option<(u8, u8, u8)>) -> Self {
        match mode {
            UiThemeMode::Teal => Self::teal(),
            UiThemeMode::Purple => Self::purple(),
            UiThemeMode::Oled => Self::oled(),
            UiThemeMode::System => windows_accent
                .map(|(r, g, b)| Self::from_seed_rgb(r, g, b))
                .unwrap_or_else(Self::teal),
        }
    }

    /// LocalSend-inspired Material 3 Dark tonal palette (Teal/Emerald).
    pub const fn teal() -> Self {
        Self {
            surface: Color32::from_rgb(0x0E, 0x15, 0x13),
            surface_container_low: Color32::from_rgb(0x16, 0x1D, 0x1B),
            surface_container: Color32::from_rgb(0x1A, 0x21, 0x1F),
            surface_container_high: Color32::from_rgb(0x25, 0x2B, 0x2A),
            surface_container_highest: Color32::from_rgb(0x2F, 0x36, 0x34),
            primary: Color32::from_rgb(0x80, 0xD5, 0xC6),
            on_primary: Color32::from_rgb(0x00, 0x37, 0x30),
            primary_container: Color32::from_rgb(0x00, 0x50, 0x47),
            on_primary_container: Color32::from_rgb(0x9C, 0xF2, 0xE2),
            secondary_container: Color32::from_rgb(0x27, 0x41, 0x3C),
            on_secondary_container: Color32::from_rgb(0xCC, 0xE8, 0xE2),
            on_surface: Color32::from_rgb(0xDD, 0xE4, 0xE1),
            on_surface_variant: Color32::from_rgb(0xB5, 0xC2, 0xBE),
            outline: Color32::from_rgb(0x89, 0x93, 0x90),
            outline_variant: Color32::from_rgb(0x39, 0x46, 0x43),
            success: Color32::from_rgb(0x80, 0xD5, 0xC6),
            success_container: Color32::from_rgb(0x00, 0x50, 0x47),
            on_success_container: Color32::from_rgb(0x9C, 0xF2, 0xE2),
            warning: Color32::from_rgb(0xF2, 0xC9, 0x7D),
            warning_container: Color32::from_rgb(0x3E, 0x2E, 0x14),
            on_warning_container: Color32::from_rgb(0xFC, 0xE2, 0xB0),
            error: Color32::from_rgb(0xF2, 0xB8, 0xB5),
            error_container: Color32::from_rgb(0x5C, 0x1E, 0x1B),
            on_error_container: Color32::from_rgb(0xF9, 0xDE, 0xDC),
            globe_ocean: Color32::from_rgb(0x11, 0x18, 0x17),
            globe_land_connected: Color32::from_rgb(0x63, 0xAC, 0xA2),
            globe_land_idle: Color32::from_rgb(0x45, 0x6E, 0x68),
            globe_horizon: Color32::from_rgb(0x22, 0x33, 0x30),
            globe_rim: Color32::from_rgb(0x52, 0x73, 0x6E),
        }
    }

    /// Freeton / Proton-inspired Material 3 Dark tonal palette (Lavender/Purple).
    pub const fn purple() -> Self {
        Self {
            surface: Color32::from_rgb(0x13, 0x12, 0x18),
            surface_container_low: Color32::from_rgb(0x1B, 0x1A, 0x21),
            surface_container: Color32::from_rgb(0x20, 0x1E, 0x26),
            surface_container_high: Color32::from_rgb(0x2A, 0x28, 0x32),
            surface_container_highest: Color32::from_rgb(0x35, 0x33, 0x3E),
            primary: Color32::from_rgb(0xCF, 0xBC, 0xFF),
            on_primary: Color32::from_rgb(0x38, 0x1E, 0x72),
            primary_container: Color32::from_rgb(0x4F, 0x37, 0x8B),
            on_primary_container: Color32::from_rgb(0xE9, 0xDD, 0xFF),
            secondary_container: Color32::from_rgb(0x3B, 0x33, 0x4F),
            on_secondary_container: Color32::from_rgb(0xE5, 0xDE, 0xFF),
            on_surface: Color32::from_rgb(0xE6, 0xE1, 0xE9),
            on_surface_variant: Color32::from_rgb(0xC5, 0xBF, 0xD0),
            outline: Color32::from_rgb(0x93, 0x8F, 0x99),
            outline_variant: Color32::from_rgb(0x44, 0x40, 0x4E),
            success: Color32::from_rgb(0x80, 0xD5, 0xC6),
            success_container: Color32::from_rgb(0x00, 0x50, 0x47),
            on_success_container: Color32::from_rgb(0x9C, 0xF2, 0xE2),
            warning: Color32::from_rgb(0xF2, 0xC9, 0x7D),
            warning_container: Color32::from_rgb(0x3E, 0x2E, 0x14),
            on_warning_container: Color32::from_rgb(0xFC, 0xE2, 0xB0),
            error: Color32::from_rgb(0xF2, 0xB8, 0xB5),
            error_container: Color32::from_rgb(0x5C, 0x1E, 0x1B),
            on_error_container: Color32::from_rgb(0xF9, 0xDE, 0xDC),
            globe_ocean: Color32::from_rgb(0x16, 0x14, 0x1E),
            globe_land_connected: Color32::from_rgb(0xA4, 0x8E, 0xDF),
            globe_land_idle: Color32::from_rgb(0x63, 0x57, 0x87),
            globe_horizon: Color32::from_rgb(0x2D, 0x28, 0x3E),
            globe_rim: Color32::from_rgb(0x6B, 0x62, 0x88),
        }
    }

    /// True-black AMOLED Material 3 palette with Teal accents.
    pub const fn oled() -> Self {
        Self {
            surface: Color32::from_rgb(0x00, 0x00, 0x00),
            surface_container_low: Color32::from_rgb(0x0B, 0x0F, 0x0E),
            surface_container: Color32::from_rgb(0x11, 0x17, 0x16),
            surface_container_high: Color32::from_rgb(0x1A, 0x22, 0x20),
            surface_container_highest: Color32::from_rgb(0x24, 0x2D, 0x2B),
            primary: Color32::from_rgb(0x80, 0xD5, 0xC6),
            on_primary: Color32::from_rgb(0x00, 0x37, 0x30),
            primary_container: Color32::from_rgb(0x00, 0x4D, 0x44),
            on_primary_container: Color32::from_rgb(0x9C, 0xF2, 0xE2),
            secondary_container: Color32::from_rgb(0x1A, 0x2E, 0x2B),
            on_secondary_container: Color32::from_rgb(0xC5, 0xE5, 0xDF),
            on_surface: Color32::from_rgb(0xE6, 0xEC, 0xEA),
            on_surface_variant: Color32::from_rgb(0xA5, 0xB4, 0xB0),
            outline: Color32::from_rgb(0x7A, 0x86, 0x83),
            outline_variant: Color32::from_rgb(0x26, 0x30, 0x2E),
            success: Color32::from_rgb(0x80, 0xD5, 0xC6),
            success_container: Color32::from_rgb(0x00, 0x4D, 0x44),
            on_success_container: Color32::from_rgb(0x9C, 0xF2, 0xE2),
            warning: Color32::from_rgb(0xF2, 0xC9, 0x7D),
            warning_container: Color32::from_rgb(0x36, 0x27, 0x10),
            on_warning_container: Color32::from_rgb(0xFC, 0xE2, 0xB0),
            error: Color32::from_rgb(0xF2, 0xB8, 0xB5),
            error_container: Color32::from_rgb(0x54, 0x1B, 0x18),
            on_error_container: Color32::from_rgb(0xF9, 0xDE, 0xDC),
            globe_ocean: Color32::from_rgb(0x06, 0x0A, 0x09),
            globe_land_connected: Color32::from_rgb(0x68, 0xB8, 0xAC),
            globe_land_idle: Color32::from_rgb(0x3E, 0x66, 0x60),
            globe_horizon: Color32::from_rgb(0x1A, 0x29, 0x26),
            globe_rim: Color32::from_rgb(0x47, 0x67, 0x62),
        }
    }

    /// Synthesizes a Material 3 dark tonal palette from a Windows seed RGB accent color
    /// using perceptual OKLCH space so extreme hues preserve balanced WCAG contrast.
    pub fn from_seed_rgb(r: u8, g: u8, b: u8) -> Self {
        let (_, seed_c, h) = rgb_to_oklch(r, g, b);
        let neutral_c = (seed_c * 0.14).clamp(0.008, 0.020);
        let primary_c = seed_c.clamp(0.075, 0.135);
        let secondary_c = (seed_c * 0.36).clamp(0.028, 0.052);

        Self {
            surface: oklch_to_color32(0.18, neutral_c, h),
            surface_container_low: oklch_to_color32(0.215, neutral_c, h),
            surface_container: oklch_to_color32(0.24, neutral_c, h),
            surface_container_high: oklch_to_color32(0.285, neutral_c, h),
            surface_container_highest: oklch_to_color32(0.33, neutral_c, h),
            primary: oklch_to_color32(0.83, primary_c, h),
            on_primary: oklch_to_color32(0.26, (primary_c * 0.7).clamp(0.03, 0.08), h),
            primary_container: oklch_to_color32(0.37, (primary_c * 0.85).clamp(0.05, 0.11), h),
            on_primary_container: oklch_to_color32(0.92, (primary_c * 0.55).clamp(0.03, 0.08), h),
            secondary_container: oklch_to_color32(0.33, secondary_c, h),
            on_secondary_container: oklch_to_color32(
                0.90,
                (secondary_c * 0.85).clamp(0.02, 0.05),
                h,
            ),
            on_surface: oklch_to_color32(0.91, neutral_c * 0.6, h),
            on_surface_variant: oklch_to_color32(0.79, neutral_c * 0.85, h),
            outline: oklch_to_color32(0.64, neutral_c * 0.8, h),
            outline_variant: oklch_to_color32(0.38, neutral_c * 1.1, h),
            success: Color32::from_rgb(0x80, 0xD5, 0xC6),
            success_container: Color32::from_rgb(0x00, 0x50, 0x47),
            on_success_container: Color32::from_rgb(0x9C, 0xF2, 0xE2),
            warning: Color32::from_rgb(0xF2, 0xC9, 0x7D),
            warning_container: Color32::from_rgb(0x3E, 0x2E, 0x14),
            on_warning_container: Color32::from_rgb(0xFC, 0xE2, 0xB0),
            error: Color32::from_rgb(0xF2, 0xB8, 0xB5),
            error_container: Color32::from_rgb(0x5C, 0x1E, 0x1B),
            on_error_container: Color32::from_rgb(0xF9, 0xDE, 0xDC),
            globe_ocean: oklch_to_color32(0.20, neutral_c * 1.15, h),
            globe_land_connected: oklch_to_color32(0.68, (primary_c * 0.82).clamp(0.05, 0.11), h),
            globe_land_idle: oklch_to_color32(0.48, (secondary_c * 1.15).clamp(0.03, 0.06), h),
            globe_horizon: oklch_to_color32(0.29, neutral_c * 1.3, h),
            globe_rim: oklch_to_color32(0.52, secondary_c, h),
        }
    }
}

/// Blends an M3 state-layer overlay (`overlay` at `alpha`) onto `base`.
pub fn state_layer(base: Color32, overlay: Color32, alpha: f32) -> Color32 {
    let a = alpha.clamp(0.0, 1.0);
    let inv = 1.0 - a;
    Color32::from_rgba_premultiplied(
        (base.r() as f32 * inv + overlay.r() as f32 * a).round() as u8,
        (base.g() as f32 * inv + overlay.g() as f32 * a).round() as u8,
        (base.b() as f32 * inv + overlay.b() as f32 * a).round() as u8,
        base.a(),
    )
}

fn active_palette_id() -> egui::Id {
    egui::Id::unique("freeton_active_m3_palette")
}

fn applied_visuals_palette_id() -> egui::Id {
    egui::Id::unique("freeton_applied_m3_visuals_palette")
}

/// Stores the active `M3Palette` in `ctx` temporary memory for widgets rendered this frame.
pub fn set_active_palette(ctx: &egui::Context, palette: M3Palette) {
    ctx.data_mut(|d| d.insert_temp(active_palette_id(), palette));
}

/// Reads the active `M3Palette` from `ctx`, defaulting to `M3Palette::teal()`.
pub fn palette(ctx: &egui::Context) -> M3Palette {
    ctx.data(|d| d.get_temp::<M3Palette>(active_palette_id()))
        .unwrap_or_else(M3Palette::teal)
}

/// Returns the dark-mode font alpha transfer curve tuned for the current monitor DPI.
///
/// At 100% scale and our 1.15x low-DPI upscale (`pixels_per_point <= 1.20`), `TwoCoverageMinusCoverageSq`
/// over-thickens anti-aliased fringes on small grayscale glyphs, making text look slightly blurry.
/// `Gamma(0.78)` tightens glyph contrast while leaving native HiDPI (`>= 125%`) untouched.
pub fn font_transfer_for_dpi(pixels_per_point: f32) -> egui::epaint::FontColorTransferFunction {
    if pixels_per_point <= 1.20 {
        egui::epaint::FontColorTransferFunction::Gamma(0.78)
    } else {
        egui::epaint::FontColorTransferFunction::DARK_MODE_DEFAULT
    }
}

/// Returns the vector-shape AA feather width in physical pixels for the current monitor DPI.
pub fn feathering_size_for_dpi(pixels_per_point: f32) -> f32 {
    if pixels_per_point <= 1.20 {
        0.75
    } else {
        1.0
    }
}

/// Synchronizes `egui::Visuals` and DPI-dependent text/shape sharpness options with `pal`.
pub fn apply_palette_to_visuals(ctx: &egui::Context, pal: &M3Palette) {
    let ppp = ctx.pixels_per_point();
    let is_low_dpi = ppp <= 1.20;
    let prev = ctx.data(|d| d.get_temp::<(M3Palette, bool)>(applied_visuals_palette_id()));
    if prev == Some((*pal, is_low_dpi)) {
        return;
    }

    let mut visuals = ctx.style_of(egui::Theme::Dark).visuals.clone();
    visuals.dark_mode = true;
    visuals.text_options.font_hinting = true;
    visuals.text_options.subpixel_binning = false;
    visuals.text_options.color_transfer_function = font_transfer_for_dpi(ppp);
    visuals.panel_fill = pal.surface;
    visuals.window_fill = pal.surface_container;
    visuals.extreme_bg_color = pal.surface;
    visuals.faint_bg_color = pal.surface_container_low;
    visuals.window_stroke = egui::Stroke::new(1.0, pal.outline_variant);
    visuals.window_corner_radius = egui::CornerRadius::same(20);
    visuals.selection.bg_fill = pal.primary_container;
    visuals.selection.stroke = egui::Stroke::new(1.0, pal.primary);

    visuals.widgets.noninteractive.bg_fill = pal.surface_container;
    visuals.widgets.noninteractive.weak_bg_fill = pal.surface_container;
    visuals.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0, pal.outline_variant);
    visuals.widgets.noninteractive.fg_stroke = egui::Stroke::new(1.0, pal.on_surface);
    visuals.widgets.noninteractive.corner_radius = egui::CornerRadius::same(12);

    visuals.widgets.inactive.bg_fill = pal.surface_container_high;
    visuals.widgets.inactive.weak_bg_fill = pal.surface_container_high;
    visuals.widgets.inactive.bg_stroke = egui::Stroke::new(1.0, pal.outline_variant);
    visuals.widgets.inactive.fg_stroke = egui::Stroke::new(1.0, pal.on_surface);
    visuals.widgets.inactive.corner_radius = egui::CornerRadius::same(12);

    let hover_fill = state_layer(pal.surface_container_high, pal.on_surface, 0.08);
    visuals.widgets.hovered.bg_fill = hover_fill;
    visuals.widgets.hovered.weak_bg_fill = hover_fill;
    visuals.widgets.hovered.bg_stroke = egui::Stroke::new(1.0, pal.primary);
    visuals.widgets.hovered.fg_stroke = egui::Stroke::new(1.0, pal.on_surface);
    visuals.widgets.hovered.corner_radius = egui::CornerRadius::same(12);

    let active_fill = state_layer(pal.surface_container_high, pal.on_surface, 0.12);
    visuals.widgets.active.bg_fill = active_fill;
    visuals.widgets.active.weak_bg_fill = active_fill;
    visuals.widgets.active.bg_stroke = egui::Stroke::new(1.0, pal.primary);
    visuals.widgets.active.fg_stroke = egui::Stroke::new(1.0, pal.on_surface);
    visuals.widgets.active.corner_radius = egui::CornerRadius::same(12);

    ctx.set_visuals_of(egui::Theme::Dark, visuals.clone());
    ctx.set_visuals(visuals);
    ctx.style_mut_of(egui::Theme::Dark, |style| {
        let mut scroll = egui::style::ScrollStyle::floating();
        scroll.bar_width = 5.0;
        scroll.floating_width = 3.5;
        scroll.handle_min_length = 24.0;
        scroll.bar_inner_margin = 2.0;
        scroll.bar_outer_margin = 2.0;
        scroll.dormant_background_opacity = 0.0;
        scroll.active_background_opacity = 0.0;
        scroll.interact_background_opacity = 0.12;
        scroll.dormant_handle_opacity = 0.0;
        scroll.active_handle_opacity = 0.55;
        scroll.interact_handle_opacity = 0.85;
        style.spacing.scroll = scroll;
        style.interaction.tooltip_delay = 0.32;
    });
    ctx.options_mut(|opt| {
        opt.tessellation_options.feathering_size_in_pixels = feathering_size_for_dpi(ppp);
    });
    ctx.data_mut(|d| d.insert_temp(applied_visuals_palette_id(), (*pal, is_low_dpi)));
}

fn srgb_to_linear(c: f32) -> f32 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

fn linear_to_srgb(c: f32) -> f32 {
    let c = c.clamp(0.0, 1.0);
    if c <= 0.0031308 {
        12.92 * c
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    }
}

/// Converts 8-bit sRGB to perceptual `(L, C, H)` in OKLCH space (`L in [0, 1]`, `H` in radians).
fn rgb_to_oklch(r: u8, g: u8, b: u8) -> (f32, f32, f32) {
    let lr = srgb_to_linear(r as f32 / 255.0);
    let lg = srgb_to_linear(g as f32 / 255.0);
    let lb = srgb_to_linear(b as f32 / 255.0);

    let l_ = (0.4122214708 * lr + 0.5363325363 * lg + 0.0514459929 * lb).cbrt();
    let m_ = (0.2119034982 * lr + 0.6806995451 * lg + 0.1073969566 * lb).cbrt();
    let s_ = (0.0883024619 * lr + 0.2817188376 * lg + 0.6299787005 * lb).cbrt();

    let ok_l = 0.2104542553 * l_ + 0.7936177850 * m_ - 0.0040720468 * s_;
    let ok_a = 1.9779984951 * l_ - 2.4285922050 * m_ + 0.4505937099 * s_;
    let ok_b = 0.0259040371 * l_ + 0.7827717662 * m_ - 0.8086757660 * s_;

    let c = (ok_a * ok_a + ok_b * ok_b).sqrt();
    let h = ok_b.atan2(ok_a);
    (ok_l, c, h)
}

/// Converts OKLCH `(L, C, H)` back to gamut-clamped `Color32`.
fn oklch_to_color32(l: f32, c: f32, h: f32) -> Color32 {
    let l = l.clamp(0.0, 1.0);
    let c = c.max(0.0);
    let ok_a = c * h.cos();
    let ok_b = c * h.sin();

    let l_ = l + 0.3963377774 * ok_a + 0.2158037573 * ok_b;
    let m_ = l - 0.1055613458 * ok_a - 0.0638541728 * ok_b;
    let s_ = l - 0.0894841775 * ok_a - 1.2914855480 * ok_b;

    let l3 = l_ * l_ * l_;
    let m3 = m_ * m_ * m_;
    let s3 = s_ * s_ * s_;

    let lr = 4.0767416621 * l3 - 3.3077115913 * m3 + 0.2309699292 * s3;
    let lg = -1.2684380046 * l3 + 2.6097574011 * m3 - 0.3413193965 * s3;
    let lb = -0.0041960863 * l3 - 0.7034186147 * m3 + 1.7076147010 * s3;

    let r = (linear_to_srgb(lr) * 255.0).round().clamp(0.0, 255.0) as u8;
    let g = (linear_to_srgb(lg) * 255.0).round().clamp(0.0, 255.0) as u8;
    let b = (linear_to_srgb(lb) * 255.0).round().clamp(0.0, 255.0) as u8;
    Color32::from_rgb(r, g, b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_m3_palettes_distinct_and_system_fallback() {
        let teal = M3Palette::for_mode(UiThemeMode::Teal, None);
        let purple = M3Palette::for_mode(UiThemeMode::Purple, None);
        let oled = M3Palette::for_mode(UiThemeMode::Oled, None);
        let sys_fallback = M3Palette::for_mode(UiThemeMode::System, None);
        let sys_blue = M3Palette::for_mode(UiThemeMode::System, Some((0x00, 0x78, 0xD4)));

        assert_eq!(teal, sys_fallback);
        assert_eq!(oled.surface, Color32::BLACK);
        assert_ne!(teal.primary, purple.primary);
        assert_ne!(teal.surface, purple.surface);
        assert_ne!(sys_blue.primary, teal.primary);
        assert_ne!(sys_blue.primary, sys_blue.on_primary);
        assert!(sys_blue.surface.r() < 40 && sys_blue.surface.g() < 40);
    }

    #[test]
    fn test_dpi_rendering_profile_preserves_hidpi_and_tightens_100pct() {
        assert_eq!(
            font_transfer_for_dpi(1.0),
            egui::epaint::FontColorTransferFunction::Gamma(0.78)
        );
        assert_eq!(
            font_transfer_for_dpi(1.15),
            egui::epaint::FontColorTransferFunction::Gamma(0.78)
        );
        assert_eq!(
            font_transfer_for_dpi(1.25),
            egui::epaint::FontColorTransferFunction::DARK_MODE_DEFAULT
        );
        assert_eq!(
            font_transfer_for_dpi(1.5),
            egui::epaint::FontColorTransferFunction::DARK_MODE_DEFAULT
        );
        assert_eq!(feathering_size_for_dpi(1.0), 0.75);
        assert_eq!(feathering_size_for_dpi(1.15), 0.75);
        assert_eq!(feathering_size_for_dpi(1.25), 1.0);
        assert_eq!(feathering_size_for_dpi(1.5), 1.0);

        let ctx = egui::Context::default();
        let pal = M3Palette::teal();
        ctx.set_pixels_per_point(1.0);
        let mut out_low = ctx.run_ui(egui::RawInput::default(), |ui| {
            apply_palette_to_visuals(ui.ctx(), &pal);
        });
        out_low.textures_delta.clear();
        assert_eq!(
            ctx.global_style().visuals.text_options.color_transfer_function,
            egui::epaint::FontColorTransferFunction::Gamma(0.78)
        );
        assert_eq!(
            ctx.options(|opt| opt.tessellation_options.feathering_size_in_pixels),
            0.75
        );

        ctx.set_pixels_per_point(1.5);
        let mut out_hi = ctx.run_ui(egui::RawInput::default(), |ui| {
            apply_palette_to_visuals(ui.ctx(), &pal);
        });
        out_hi.textures_delta.clear();
        assert_eq!(
            ctx.global_style().visuals.text_options.color_transfer_function,
            egui::epaint::FontColorTransferFunction::DARK_MODE_DEFAULT
        );
        assert_eq!(
            ctx.options(|opt| opt.tessellation_options.feathering_size_in_pixels),
            1.0
        );
    }

    #[test]
    fn test_oklch_from_seed_rgb_maintains_perceptual_contrast_across_hues() {
        let seeds = [
            (255, 215, 0),   // neon yellow
            (0, 50, 200),    // deep blue
            (220, 40, 40),   // crimson
            (128, 128, 128), // neutral gray
        ];
        for (r, g, b) in seeds {
            let pal = M3Palette::from_seed_rgb(r, g, b);
            let (l_surf, _, _) = rgb_to_oklch(pal.surface.r(), pal.surface.g(), pal.surface.b());
            let (l_prim, _, _) = rgb_to_oklch(pal.primary.r(), pal.primary.g(), pal.primary.b());
            let (l_on_prim, _, _) =
                rgb_to_oklch(pal.on_primary.r(), pal.on_primary.g(), pal.on_primary.b());
            let (l_on_surf, _, _) =
                rgb_to_oklch(pal.on_surface.r(), pal.on_surface.g(), pal.on_surface.b());

            assert!(l_surf < 0.25, "surface too bright for ({r},{g},{b}): {l_surf}");
            assert!(l_prim > 0.72, "primary too dim for ({r},{g},{b}): {l_prim}");
            assert!(l_on_prim < 0.35, "on_primary too bright for ({r},{g},{b}): {l_on_prim}");
            assert!(
                l_on_surf - l_surf > 0.65,
                "insufficient on_surface contrast for ({r},{g},{b}): {l_on_surf} vs {l_surf}"
            );
        }
    }
}
