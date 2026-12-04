use eframe::egui;
use std::sync::Arc;
use std::time::Instant;

/// Complete Studio color & elevation palette shared across the PC desktop app
/// and live-synced with the 6 mobile/iPad themes.
#[derive(Clone, Copy)]
pub struct ThemePalette {
    pub id: &'static str,
    pub name: &'static str,
    pub subtitle: &'static str,
    pub is_light: bool,
    pub bg: egui::Color32,
    pub bg_deep: egui::Color32,
    pub rail: egui::Color32,
    pub surface: egui::Color32,
    pub surface_top: egui::Color32,
    pub surface_2: egui::Color32,
    pub well: egui::Color32,
    pub border: egui::Color32,
    pub border_hi: egui::Color32,
    pub ink: egui::Color32,
    pub ink_2: egui::Color32,
    pub accent: egui::Color32,
    pub accent_glow: egui::Color32,
    pub accent_ink: egui::Color32,
    pub ok: egui::Color32,
    pub warn: egui::Color32,
    pub danger: egui::Color32,
}

pub const THEMES: [ThemePalette; 6] = [
    ThemePalette {
        id: "obsidian",
        name: "Obsidian Studio",
        subtitle: "Than chì công nghiệp & điểm nhấn cam tín hiệu",
        is_light: false,
        bg: egui::Color32::from_rgb(13, 14, 18),
        bg_deep: egui::Color32::from_rgb(9, 10, 13),
        rail: egui::Color32::from_rgb(11, 12, 16),
        surface: egui::Color32::from_rgb(20, 22, 28),
        surface_top: egui::Color32::from_rgb(27, 30, 38),
        surface_2: egui::Color32::from_rgb(33, 37, 46),
        well: egui::Color32::from_rgb(11, 12, 16),
        border: egui::Color32::from_rgb(42, 46, 56),
        border_hi: egui::Color32::from_rgba_premultiplied(28, 28, 28, 28),
        ink: egui::Color32::from_rgb(244, 246, 250),
        ink_2: egui::Color32::from_rgb(148, 156, 172),
        accent: egui::Color32::from_rgb(249, 115, 22),
        accent_glow: egui::Color32::from_rgb(56, 189, 248),
        accent_ink: egui::Color32::WHITE,
        ok: egui::Color32::from_rgb(34, 197, 94),
        warn: egui::Color32::from_rgb(245, 158, 11),
        danger: egui::Color32::from_rgb(239, 68, 68),
    },
    ThemePalette {
        id: "midnight",
        name: "Midnight Cobalt",
        subtitle: "Xanh đậm chuẩn Apple Pro & đèn xanh dương",
        is_light: false,
        bg: egui::Color32::from_rgb(9, 12, 21),
        bg_deep: egui::Color32::from_rgb(6, 8, 15),
        rail: egui::Color32::from_rgb(8, 11, 19),
        surface: egui::Color32::from_rgb(15, 21, 34),
        surface_top: egui::Color32::from_rgb(22, 30, 48),
        surface_2: egui::Color32::from_rgb(27, 37, 58),
        well: egui::Color32::from_rgb(8, 11, 18),
        border: egui::Color32::from_rgb(36, 48, 74),
        border_hi: egui::Color32::from_rgba_premultiplied(23, 27, 32, 32),
        ink: egui::Color32::from_rgb(241, 245, 252),
        ink_2: egui::Color32::from_rgb(146, 164, 192),
        accent: egui::Color32::from_rgb(37, 136, 255),
        accent_glow: egui::Color32::from_rgb(129, 140, 248),
        accent_ink: egui::Color32::WHITE,
        ok: egui::Color32::from_rgb(52, 211, 153),
        warn: egui::Color32::from_rgb(251, 191, 36),
        danger: egui::Color32::from_rgb(248, 113, 113),
    },
    ThemePalette {
        id: "paper",
        name: "Daylight Paper",
        subtitle: "Nền giấy sáng tương phản cao cho bàn làm việc ban ngày",
        is_light: true,
        bg: egui::Color32::from_rgb(242, 241, 237),
        bg_deep: egui::Color32::from_rgb(233, 231, 224),
        rail: egui::Color32::from_rgb(236, 234, 228),
        surface: egui::Color32::from_rgb(252, 252, 250),
        surface_top: egui::Color32::from_rgb(255, 255, 255),
        surface_2: egui::Color32::from_rgb(240, 238, 232),
        well: egui::Color32::from_rgb(234, 231, 224),
        border: egui::Color32::from_rgb(212, 208, 199),
        border_hi: egui::Color32::from_rgba_premultiplied(190, 190, 190, 190),
        ink: egui::Color32::from_rgb(20, 22, 27),
        ink_2: egui::Color32::from_rgb(92, 98, 112),
        accent: egui::Color32::from_rgb(37, 99, 235),
        accent_glow: egui::Color32::from_rgb(14, 165, 233),
        accent_ink: egui::Color32::WHITE,
        ok: egui::Color32::from_rgb(5, 150, 105),
        warn: egui::Color32::from_rgb(217, 119, 6),
        danger: egui::Color32::from_rgb(220, 38, 38),
    },
    ThemePalette {
        id: "matcha",
        name: "Forest Console",
        subtitle: "Xanh rừng dịu mắt kết hợp phím ngọc lục bảo",
        is_light: false,
        bg: egui::Color32::from_rgb(10, 18, 15),
        bg_deep: egui::Color32::from_rgb(7, 13, 11),
        rail: egui::Color32::from_rgb(9, 15, 13),
        surface: egui::Color32::from_rgb(17, 29, 24),
        surface_top: egui::Color32::from_rgb(23, 39, 32),
        surface_2: egui::Color32::from_rgb(28, 46, 38),
        well: egui::Color32::from_rgb(8, 15, 12),
        border: egui::Color32::from_rgb(38, 62, 52),
        border_hi: egui::Color32::from_rgba_premultiplied(18, 26, 22, 26),
        ink: egui::Color32::from_rgb(236, 246, 241),
        ink_2: egui::Color32::from_rgb(146, 178, 161),
        accent: egui::Color32::from_rgb(34, 197, 94),
        accent_glow: egui::Color32::from_rgb(20, 184, 166),
        accent_ink: egui::Color32::from_rgb(6, 38, 19),
        ok: egui::Color32::from_rgb(74, 222, 128),
        warn: egui::Color32::from_rgb(245, 158, 11),
        danger: egui::Color32::from_rgb(248, 113, 113),
    },
    ThemePalette {
        id: "sakura",
        name: "Rose Quartz",
        subtitle: "Tím nhung trầm kết hợp điểm nhấn đỏ san hô",
        is_light: false,
        bg: egui::Color32::from_rgb(19, 13, 22),
        bg_deep: egui::Color32::from_rgb(13, 9, 16),
        rail: egui::Color32::from_rgb(15, 10, 18),
        surface: egui::Color32::from_rgb(29, 20, 34),
        surface_top: egui::Color32::from_rgb(39, 27, 45),
        surface_2: egui::Color32::from_rgb(47, 33, 55),
        well: egui::Color32::from_rgb(14, 10, 17),
        border: egui::Color32::from_rgb(66, 46, 76),
        border_hi: egui::Color32::from_rgba_premultiplied(28, 22, 25, 28),
        ink: egui::Color32::from_rgb(250, 242, 246),
        ink_2: egui::Color32::from_rgb(188, 162, 182),
        accent: egui::Color32::from_rgb(244, 63, 94),
        accent_glow: egui::Color32::from_rgb(192, 132, 252),
        accent_ink: egui::Color32::WHITE,
        ok: egui::Color32::from_rgb(52, 211, 153),
        warn: egui::Color32::from_rgb(251, 191, 36),
        danger: egui::Color32::from_rgb(251, 113, 133),
    },
    ThemePalette {
        id: "cyber",
        name: "Amber Terminal",
        subtitle: "Đen nhám cổ điển & đèn hổ phách tương phản cao",
        is_light: false,
        bg: egui::Color32::from_rgb(10, 11, 13),
        bg_deep: egui::Color32::from_rgb(6, 7, 8),
        rail: egui::Color32::from_rgb(8, 9, 11),
        surface: egui::Color32::from_rgb(18, 20, 24),
        surface_top: egui::Color32::from_rgb(26, 28, 34),
        surface_2: egui::Color32::from_rgb(32, 34, 41),
        well: egui::Color32::from_rgb(7, 8, 10),
        border: egui::Color32::from_rgb(66, 51, 26),
        border_hi: egui::Color32::from_rgba_premultiplied(28, 24, 16, 28),
        ink: egui::Color32::from_rgb(248, 244, 232),
        ink_2: egui::Color32::from_rgb(170, 160, 140),
        accent: egui::Color32::from_rgb(245, 158, 11),
        accent_glow: egui::Color32::from_rgb(20, 184, 166),
        accent_ink: egui::Color32::from_rgb(17, 18, 20),
        ok: egui::Color32::from_rgb(20, 184, 166),
        warn: egui::Color32::from_rgb(251, 191, 36),
        danger: egui::Color32::from_rgb(239, 68, 68),
    },
];

pub fn palette_by_id(id: &str) -> ThemePalette {
    THEMES
        .iter()
        .copied()
        .find(|t| t.id == id)
        .unwrap_or(THEMES[0])
}

pub fn accent_color(accent: &str, theme: &ThemePalette) -> egui::Color32 {
    match accent {
        "audio" => egui::Color32::from_rgb(16, 185, 129),
        "media" => egui::Color32::from_rgb(14, 165, 233),
        "sys" => egui::Color32::from_rgb(139, 92, 246),
        "edit" => egui::Color32::from_rgb(245, 158, 11),
        "rose" => egui::Color32::from_rgb(244, 63, 94),
        _ => theme.accent,
    }
}

// =============================================================================
// Color & Font Helpers
// =============================================================================

#[inline]
pub fn with_alpha(c: egui::Color32, a: u8) -> egui::Color32 {
    egui::Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), a)
}

#[inline]
pub fn lerp_color(a: egui::Color32, b: egui::Color32, t: f32) -> egui::Color32 {
    let t = t.clamp(0.0, 1.0);
    let inv = 1.0 - t;
    egui::Color32::from_rgba_unmultiplied(
        (a.r() as f32 * inv + b.r() as f32 * t).round() as u8,
        (a.g() as f32 * inv + b.g() as f32 * t).round() as u8,
        (a.b() as f32 * inv + b.b() as f32 * t).round() as u8,
        (a.a() as f32 * inv + b.a() as f32 * t).round() as u8,
    )
}

#[inline]
pub fn lighten(c: egui::Color32, amt: f32) -> egui::Color32 {
    lerp_color(c, egui::Color32::WHITE, amt)
}

#[inline]
pub fn darken(c: egui::Color32, amt: f32) -> egui::Color32 {
    lerp_color(c, egui::Color32::BLACK, amt)
}

pub fn font_semibold(size: f32) -> egui::FontId {
    egui::FontId::new(size, egui::FontFamily::Name("semibold".into()))
}

pub fn font_bold(size: f32) -> egui::FontId {
    egui::FontId::new(size, egui::FontFamily::Name("bold".into()))
}

pub fn font_mono_bold(size: f32) -> egui::FontId {
    egui::FontId::new(size, egui::FontFamily::Name("mono_bold".into()))
}

pub fn text_semibold(s: impl Into<String>, size: f32, color: egui::Color32) -> egui::RichText {
    egui::RichText::new(s)
        .font(font_semibold(size))
        .color(color)
}

pub fn text_bold(s: impl Into<String>, size: f32, color: egui::Color32) -> egui::RichText {
    egui::RichText::new(s).font(font_bold(size)).color(color)
}

pub fn install_studio_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();

    let load_first = |paths: &[&str]| -> Option<Vec<u8>> {
        for p in paths {
            if let Ok(bytes) = std::fs::read(p) {
                return Some(bytes);
            }
        }
        None
    };

    if let Some(bytes) = load_first(&[
        r"C:\Windows\Fonts\segoeui.ttf",
        r"C:\Windows\Fonts\arial.ttf",
        r"C:\Windows\Fonts\tahoma.ttf",
    ]) {
        fonts
            .font_data
            .insert("win_ui".to_owned(), Arc::new(egui::FontData::from_owned(bytes)));
        fonts
            .families
            .entry(egui::FontFamily::Proportional)
            .or_default()
            .insert(0, "win_ui".to_owned());
    }

    let sb_key = if let Some(bytes) = load_first(&[
        r"C:\Windows\Fonts\seguisb.ttf",
        r"C:\Windows\Fonts\segoeuib.ttf",
        r"C:\Windows\Fonts\arialbd.ttf",
    ]) {
        fonts.font_data.insert(
            "win_ui_sb".to_owned(),
            Arc::new(egui::FontData::from_owned(bytes)),
        );
        "win_ui_sb"
    } else {
        "win_ui"
    };

    let bold_key = if let Some(bytes) = load_first(&[
        r"C:\Windows\Fonts\segoeuib.ttf",
        r"C:\Windows\Fonts\seguisb.ttf",
        r"C:\Windows\Fonts\arialbd.ttf",
    ]) {
        fonts.font_data.insert(
            "win_ui_bold".to_owned(),
            Arc::new(egui::FontData::from_owned(bytes)),
        );
        "win_ui_bold"
    } else {
        sb_key
    };

    let mut sb_chain = vec![sb_key.to_owned()];
    let mut bold_chain = vec![bold_key.to_owned()];
    if let Some(prop) = fonts.families.get(&egui::FontFamily::Proportional).cloned() {
        for f in prop {
            if f != sb_key {
                sb_chain.push(f.clone());
            }
            if f != bold_key {
                bold_chain.push(f);
            }
        }
    }
    fonts
        .families
        .insert(egui::FontFamily::Name("semibold".into()), sb_chain);
    fonts
        .families
        .insert(egui::FontFamily::Name("bold".into()), bold_chain);

    if let Some(bytes) = load_first(&[r"C:\Windows\Fonts\consola.ttf"]) {
        fonts.font_data.insert(
            "win_mono".to_owned(),
            Arc::new(egui::FontData::from_owned(bytes)),
        );
        fonts
            .families
            .entry(egui::FontFamily::Monospace)
            .or_default()
            .insert(0, "win_mono".to_owned());
    }
    let mb_key = if let Some(bytes) = load_first(&[
        r"C:\Windows\Fonts\consolab.ttf",
        r"C:\Windows\Fonts\consola.ttf",
    ]) {
        fonts.font_data.insert(
            "win_mono_b".to_owned(),
            Arc::new(egui::FontData::from_owned(bytes)),
        );
        "win_mono_b"
    } else {
        "win_mono"
    };
    let mut mb_chain = vec![mb_key.to_owned()];
    if let Some(mono) = fonts.families.get(&egui::FontFamily::Monospace).cloned() {
        for f in mono {
            if f != mb_key {
                mb_chain.push(f);
            }
        }
    }
    if fonts.font_data.contains_key("win_ui") {
        fonts
            .families
            .entry(egui::FontFamily::Monospace)
            .or_default()
            .push("win_ui".to_owned());
        mb_chain.push("win_ui".to_owned());
    }
    fonts
        .families
        .insert(egui::FontFamily::Name("mono_bold".into()), mb_chain);

    ctx.set_fonts(fonts);
}

pub fn apply_desktop_theme(ctx: &egui::Context, pal: &ThemePalette) {
    let mut visuals = if pal.is_light {
        egui::Visuals::light()
    } else {
        egui::Visuals::dark()
    };
    visuals.window_fill = pal.bg;
    visuals.panel_fill = pal.bg;
    visuals.extreme_bg_color = pal.well;
    visuals.faint_bg_color = pal.surface;
    visuals.popup_shadow = egui::epaint::Shadow {
        offset: [0, 8],
        blur: 22,
        spread: 0,
        color: egui::Color32::from_black_alpha(if pal.is_light { 36 } else { 130 }),
    };
    visuals.window_corner_radius = egui::CornerRadius::same(12);
    visuals.menu_corner_radius = egui::CornerRadius::same(10);

    let r = egui::CornerRadius::same(9);
    visuals.widgets.noninteractive.bg_fill = pal.surface;
    visuals.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0_f32, pal.border);
    visuals.widgets.noninteractive.fg_stroke = egui::Stroke::new(1.0_f32, pal.ink);
    visuals.widgets.noninteractive.corner_radius = r;

    visuals.widgets.inactive.bg_fill = pal.well;
    visuals.widgets.inactive.weak_bg_fill = pal.surface_2;
    visuals.widgets.inactive.bg_stroke = egui::Stroke::new(1.0_f32, pal.border);
    visuals.widgets.inactive.fg_stroke = egui::Stroke::new(1.0_f32, pal.ink);
    visuals.widgets.inactive.corner_radius = r;

    visuals.widgets.hovered.bg_fill = pal.surface_2;
    visuals.widgets.hovered.weak_bg_fill = pal.surface_2;
    visuals.widgets.hovered.bg_stroke = egui::Stroke::new(1.15_f32, with_alpha(pal.accent, 195));
    visuals.widgets.hovered.fg_stroke = egui::Stroke::new(1.0_f32, pal.ink);
    visuals.widgets.hovered.corner_radius = r;

    visuals.widgets.active.bg_fill = pal.accent;
    visuals.widgets.active.weak_bg_fill = pal.accent;
    visuals.widgets.active.bg_stroke = egui::Stroke::new(1.2_f32, pal.accent);
    visuals.widgets.active.fg_stroke = egui::Stroke::new(1.0_f32, pal.accent_ink);
    visuals.widgets.active.corner_radius = r;

    visuals.widgets.open.bg_fill = pal.surface_2;
    visuals.widgets.open.bg_stroke = egui::Stroke::new(1.2_f32, pal.accent);
    visuals.widgets.open.fg_stroke = egui::Stroke::new(1.0_f32, pal.ink);
    visuals.widgets.open.corner_radius = r;

    visuals.selection.bg_fill = with_alpha(pal.accent, 68);
    visuals.selection.stroke = egui::Stroke::new(1.2_f32, pal.accent);

    ctx.set_visuals(visuals);

    let mut style = (*ctx.style()).clone();
    style.spacing.button_padding = egui::vec2(10.0, 6.0);
    style.spacing.combo_height = 240.0;
    style.spacing.scroll = egui::style::ScrollStyle {
        bar_width: 6.0,
        handle_min_length: 28.0,
        bar_inner_margin: 4.0,
        bar_outer_margin: 2.0,
        floating: true,
        ..egui::style::ScrollStyle::thin()
    };
    ctx.set_style(style);
}

// =============================================================================
// GPU Mesh Gradient & Radial Bloom Primitives
// =============================================================================

/// Builds a smooth rounded-rectangle GPU mesh with a vertical gradient and
/// an optional soft corner radial glow strictly clipped inside the rounded boundary.
pub fn rounded_gradient_mesh(
    rect: egui::Rect,
    radius: f32,
    top: egui::Color32,
    bottom: egui::Color32,
    glow: Option<(egui::Pos2, f32, egui::Color32, f32)>,
) -> egui::epaint::Mesh {
    let mut mesh = egui::epaint::Mesh::default();
    if rect.width() < 1.0 || rect.height() < 1.0 {
        return mesh;
    }

    let r = radius
        .min(rect.width() * 0.49)
        .min(rect.height() * 0.49)
        .max(0.0);

    // Build vertical slice y-coordinates + horizontal corner insets
    let arc_steps = 5usize;
    let mut slices: Vec<(f32, f32)> = Vec::with_capacity(arc_steps * 2 + 6);
    if r > 0.5 {
        for i in 0..=arc_steps {
            let a = (i as f32 / arc_steps as f32) * std::f32::consts::FRAC_PI_2;
            let y = rect.min.y + r * (1.0 - a.cos());
            let inset = r * (1.0 - a.sin());
            slices.push((y, inset));
        }
        // Middle slices so radial glow interpolates smoothly vertically
        let mid_top = rect.min.y + r;
        let mid_bot = rect.max.y - r;
        if mid_bot - mid_top > 12.0 {
            for s in 1..4 {
                let fy = mid_top + (mid_bot - mid_top) * (s as f32 / 4.0);
                slices.push((fy, 0.0));
            }
        }
        for i in 0..=arc_steps {
            let a = (i as f32 / arc_steps as f32) * std::f32::consts::FRAC_PI_2;
            let y = rect.max.y - r * (1.0 - a.sin());
            let inset = r * (1.0 - a.cos());
            slices.push((y, inset));
        }
    } else {
        for s in 0..=6 {
            let fy = rect.min.y + rect.height() * (s as f32 / 6.0);
            slices.push((fy, 0.0));
        }
    }

    let cols = if glow.is_some() { 7usize } else { 1usize };
    let stride = cols + 1;
    let inv_h = 1.0 / rect.height().max(1.0);

    for &(y, inset) in &slices {
        let vy = ((y - rect.min.y) * inv_h).clamp(0.0, 1.0);
        let base_c = lerp_color(top, bottom, vy);
        let x0 = rect.min.x + inset;
        let x1 = rect.max.x - inset;
        for c in 0..=cols {
            let fx = c as f32 / cols as f32;
            let x = x0 + (x1 - x0) * fx;
            let col = if let Some((g_pos, g_rad, g_col, g_strength)) = glow {
                let d = egui::pos2(x, y).distance(g_pos);
                let atten = (1.0 - (d / g_rad.max(1.0)).min(1.0)).powi(2) * g_strength;
                lerp_color(base_c, g_col, atten)
            } else {
                base_c
            };
            mesh.vertices.push(egui::epaint::Vertex {
                pos: egui::pos2(x, y),
                uv: egui::epaint::WHITE_UV,
                color: col,
            });
        }
    }

    for r_idx in 0..slices.len().saturating_sub(1) {
        let row_a = (r_idx * stride) as u32;
        let row_b = ((r_idx + 1) * stride) as u32;
        for c in 0..cols as u32 {
            let tl = row_a + c;
            let tr = row_a + c + 1;
            let bl = row_b + c;
            let br = row_b + c + 1;
            mesh.indices.extend_from_slice(&[tl, tr, br, tl, br, bl]);
        }
    }
    mesh
}

/// Paints a smooth radial ambient glow fan clipped to `clip_rect`.
pub fn paint_radial_bloom(
    painter: &egui::Painter,
    clip_rect: egui::Rect,
    center: egui::Pos2,
    radius: f32,
    color: egui::Color32,
    peak_alpha: u8,
) {
    if radius < 2.0 || peak_alpha == 0 {
        return;
    }
    let p = painter.with_clip_rect(clip_rect);
    let mut mesh = egui::epaint::Mesh::default();
    let segs = 32usize;
    let rings: [(f32, u8); 3] = [
        (0.0, peak_alpha),
        (radius * 0.45, (peak_alpha as f32 * 0.36) as u8),
        (radius, 0),
    ];

    mesh.vertices.push(egui::epaint::Vertex {
        pos: center,
        uv: egui::epaint::WHITE_UV,
        color: with_alpha(color, rings[0].1),
    });
    for &(rad, alpha) in &rings[1..] {
        for s in 0..segs {
            let ang = (s as f32 / segs as f32) * std::f32::consts::TAU;
            mesh.vertices.push(egui::epaint::Vertex {
                pos: egui::pos2(center.x + ang.cos() * rad, center.y + ang.sin() * rad),
                uv: egui::epaint::WHITE_UV,
                color: with_alpha(color, alpha),
            });
        }
    }

    let r1_start = 1u32;
    let r2_start = 1u32 + segs as u32;
    for s in 0..segs as u32 {
        let next = (s + 1) % segs as u32;
        mesh.indices.extend_from_slice(&[0, r1_start + s, r1_start + next]);
        let a = r1_start + s;
        let b = r1_start + next;
        let c = r2_start + next;
        let d = r2_start + s;
        mesh.indices.extend_from_slice(&[a, b, c, a, c, d]);
    }
    p.add(egui::Shape::mesh(mesh));
}

/// Paints the rich Studio ambient workspace background (vertical gradient + soft corner blooms).
pub fn paint_studio_backdrop(
    painter: &egui::Painter,
    rect: egui::Rect,
    pal: &ThemePalette,
    time: f64,
) {
    let bg_mesh = rounded_gradient_mesh(rect, 0.0, pal.bg, pal.bg_deep, None);
    painter.add(egui::Shape::mesh(bg_mesh));

    let drift_x = (time * 0.35).sin() as f32 * 18.0;
    let drift_y = (time * 0.27).cos() as f32 * 12.0;

    let a1 = if pal.is_light { 18 } else { 24 };
    let a2 = if pal.is_light { 14 } else { 18 };

    paint_radial_bloom(
        painter,
        rect,
        egui::pos2(rect.min.x + rect.width() * 0.14 + drift_x, rect.min.y + 36.0 + drift_y),
        (rect.width() * 0.42).clamp(240.0, 520.0),
        pal.accent,
        a1,
    );
    paint_radial_bloom(
        painter,
        rect,
        egui::pos2(rect.max.x - rect.width() * 0.12 - drift_x, rect.max.y - 40.0 - drift_y),
        (rect.width() * 0.38).clamp(220.0, 480.0),
        pal.accent_glow,
        a2,
    );

    // Subtle 1px top horizon sheen
    painter.line_segment(
        [
            egui::pos2(rect.min.x, rect.min.y + 0.5),
            egui::pos2(rect.max.x, rect.min.y + 0.5),
        ],
        egui::Stroke::new(1.0_f32, pal.border_hi),
    );
}

/// Builds the full vector of GPU shapes for an elevated glass Studio card.
pub fn card_shapes(
    rect: egui::Rect,
    radius: f32,
    pal: &ThemePalette,
    hover_t: f32,
    hero_accent: Option<egui::Color32>,
) -> Vec<egui::Shape> {
    let mut shapes = Vec::with_capacity(8);

    // 1. Multi-layer soft drop shadow
    let sh_alpha_1 = if pal.is_light {
        (11.0 + hover_t * 6.0) as u8
    } else {
        (56.0 + hover_t * 24.0) as u8
    };
    let sh_alpha_2 = if pal.is_light {
        (7.0 + hover_t * 4.0) as u8
    } else {
        (34.0 + hover_t * 14.0) as u8
    };
    shapes.push(egui::Shape::rect_filled(
        rect.translate(egui::vec2(0.0, 5.0 + hover_t * 2.0)).expand(2.5),
        radius + 2.0,
        egui::Color32::from_black_alpha(sh_alpha_2),
    ));
    shapes.push(egui::Shape::rect_filled(
        rect.translate(egui::vec2(0.0, 2.0 + hover_t * 1.0)).expand(0.8),
        radius + 0.8,
        egui::Color32::from_black_alpha(sh_alpha_1),
    ));

    // 2. Vertical glass surface gradient + optional corner radial glow
    let top_col = if pal.is_light {
        pal.surface_top
    } else {
        lerp_color(pal.surface_top, lighten(pal.surface_top, 0.06), hover_t)
    };
    let bot_col = if pal.is_light {
        lerp_color(pal.surface, pal.surface_top, hover_t * 0.4)
    } else {
        lerp_color(pal.surface, pal.surface_top, hover_t * 0.25)
    };

    let glow = hero_accent.map(|ac| {
        let strength = if pal.is_light {
            0.065 + hover_t * 0.03
        } else {
            0.13 + hover_t * 0.05
        };
        (
            egui::pos2(rect.min.x + rect.width() * 0.18, rect.min.y + 12.0),
            (rect.width() * 0.65).clamp(160.0, 380.0),
            ac,
            strength,
        )
    });
    shapes.push(egui::Shape::mesh(rounded_gradient_mesh(
        rect, radius, top_col, bot_col, glow,
    )));

    // 3. Outer crisp border with subtle hover illumination
    let target_border = hero_accent
        .map(|ac| lerp_color(pal.border, ac, 0.42))
        .unwrap_or_else(|| {
            if pal.is_light {
                darken(pal.border, 0.16)
            } else {
                lighten(pal.border, 0.24)
            }
        });
    let border_col = lerp_color(pal.border, target_border, hover_t * 0.85);
    shapes.push(egui::Shape::rect_stroke(
        rect,
        radius,
        egui::Stroke::new(1.0_f32, border_col),
        egui::StrokeKind::Inside,
    ));

    // 4. Crisp 1px top specular inner rim highlight (Linear/Apple glass sheen)
    let inset = (radius * 0.72).max(10.0);
    if rect.width() > inset * 2.0 + 4.0 {
        let hi_col = if let Some(ac) = hero_accent {
            lerp_color(pal.border_hi, with_alpha(ac, if pal.is_light { 70 } else { 88 }), 0.35 + hover_t * 0.35)
        } else {
            pal.border_hi
        };
        shapes.push(egui::Shape::line_segment(
            [
                egui::pos2(rect.min.x + inset, rect.min.y + 1.1),
                egui::pos2(rect.max.x - inset, rect.min.y + 1.1),
            ],
            egui::Stroke::new(1.0_f32, hi_col),
        ));
    }

    shapes
}

/// Renders an elevated Studio Glass Card behind arbitrary egui content with smooth hover polish.
pub fn studio_card<R>(
    ui: &mut egui::Ui,
    id_salt: &str,
    pal: &ThemePalette,
    hero_accent: Option<egui::Color32>,
    min_height: f32,
    padding: egui::Margin,
    add_contents: impl FnOnce(&mut egui::Ui) -> R,
) -> egui::InnerResponse<R> {
    let bg_idx = ui.painter().add(egui::Shape::Noop);
    let inner = egui::Frame::NONE
        .inner_margin(padding)
        .show(ui, |ui| {
            ui.with_layout(egui::Layout::top_down(egui::Align::LEFT), |ui| {
                if min_height > 0.0 {
                    let inner_min_h = (min_height - padding.top as f32 - padding.bottom as f32).max(0.0);
                    ui.set_min_height(inner_min_h);
                }
                add_contents(ui)
            })
            .inner
        });
    let rect = inner.response.rect;
    let hovered = ui.rect_contains_pointer(rect);
    let id = ui.make_persistent_id(id_salt);
    let hover_t = ui.ctx().animate_bool_with_time(id, hovered, 0.15);
    let shapes = card_shapes(rect, 16.0, pal, hover_t, hero_accent);
    ui.painter().set(bg_idx, egui::Shape::Vec(shapes));
    inner
}

/// Recessed dark well surface for grouping diagnostics, inputs, or status chips inside a card.
pub fn studio_well<R>(
    ui: &mut egui::Ui,
    pal: &ThemePalette,
    accent_border: Option<egui::Color32>,
    mut padding: egui::Margin,
    add_contents: impl FnOnce(&mut egui::Ui) -> R,
) -> egui::InnerResponse<R> {
    if accent_border.is_some() {
        padding.left = padding.left.saturating_add(4);
    }
    let bg_idx = ui.painter().add(egui::Shape::Noop);
    let inner = egui::Frame::NONE
        .inner_margin(padding)
        .show(ui, |ui| {
            ui.with_layout(egui::Layout::top_down(egui::Align::LEFT), add_contents)
                .inner
        });
    let rect = inner.response.rect;
    let r = 11.0;
    let top_w = if pal.is_light {
        darken(pal.well, 0.03)
    } else {
        darken(pal.well, 0.14)
    };
    let bot_w = pal.well;
    let border_col = accent_border
        .map(|ac| with_alpha(ac, if pal.is_light { 165 } else { 145 }))
        .unwrap_or_else(|| with_alpha(pal.border, 190));

    let mut shapes = vec![
        egui::Shape::mesh(rounded_gradient_mesh(rect, r, top_w, bot_w, None)),
        egui::Shape::rect_stroke(
            rect,
            r,
            egui::Stroke::new(1.0_f32, border_col),
            egui::StrokeKind::Inside,
        ),
    ];
    if let Some(ac) = accent_border {
        let strip = egui::Rect::from_min_size(
            egui::pos2(rect.min.x + 1.5, rect.min.y + 9.0),
            egui::vec2(3.0, (rect.height() - 18.0).max(8.0)),
        );
        shapes.push(egui::Shape::rect_filled(strip, 1.5, ac));
    }
    ui.painter().set(bg_idx, egui::Shape::Vec(shapes));
    inner
}

// =============================================================================
// Custom Vector Iconography (Crisp 1.6px Stroke Geometry)
// =============================================================================

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    Signal,
    Palette,
    Grid4,
    Cpu,
    Usb,
    Wifi,
    Globe,
    Android,
    QrCode,
    Monitor,
    Play,
    Stop,
    Copy,
    Refresh,
    Shield,
    Bolt,
    Plus,
    Trash,
    Check,
    External,
    Minimize,
    Power,
    Terminal,
    Sliders,
    Music,
    Keyboard,
    AppWindow,
    Key,
    Sparkles,
}

pub fn paint_icon(
    p: &egui::Painter,
    c: egui::Pos2,
    size: f32,
    icon: Icon,
    color: egui::Color32,
) {
    let r = size * 0.5;
    let sw = (size * 0.11).clamp(1.3, 2.0);
    let st = egui::Stroke::new(sw, color);

    match icon {
        Icon::Signal => {
            p.circle_filled(c, r * 0.22, color);
            for (rad, arc_span) in [(r * 0.56, 0.75_f32), (r * 0.92, 0.85_f32)] {
                for side in [-1.0_f32, 1.0_f32] {
                    let base = if side > 0.0 { 0.0 } else { std::f32::consts::PI };
                    let pts: Vec<egui::Pos2> = (0..=8)
                        .map(|i| {
                            let t = (i as f32 / 8.0) * 2.0 - 1.0;
                            let ang = base + t * arc_span;
                            egui::pos2(c.x + ang.cos() * rad, c.y + ang.sin() * rad)
                        })
                        .collect();
                    p.add(egui::Shape::line(pts, st));
                }
            }
        }
        Icon::Palette => {
            p.circle_stroke(c, r * 0.84, st);
            p.circle_filled(egui::pos2(c.x - r * 0.34, c.y - r * 0.22), r * 0.14, color);
            p.circle_filled(egui::pos2(c.x + r * 0.05, c.y - r * 0.42), r * 0.14, color);
            p.circle_filled(egui::pos2(c.x + r * 0.38, c.y - r * 0.14), r * 0.14, color);
            p.circle_filled(egui::pos2(c.x + r * 0.18, c.y + r * 0.32), r * 0.18, color);
        }
        Icon::Grid4 => {
            let g = r * 0.18;
            let sz = r * 0.72;
            for ry in 0..2 {
                for rx in 0..2 {
                    let x = c.x - sz - g * 0.5 + rx as f32 * (sz + g);
                    let y = c.y - sz - g * 0.5 + ry as f32 * (sz + g);
                    p.rect_stroke(
                        egui::Rect::from_min_size(egui::pos2(x, y), egui::vec2(sz, sz)),
                        2.2,
                        st,
                        egui::StrokeKind::Inside,
                    );
                }
            }
        }
        Icon::Cpu => {
            let core = egui::Rect::from_center_size(c, egui::vec2(r * 1.15, r * 1.15));
            p.rect_stroke(core, 2.5, st, egui::StrokeKind::Inside);
            p.rect_filled(
                egui::Rect::from_center_size(c, egui::vec2(r * 0.42, r * 0.42)),
                1.2,
                color,
            );
            for off in [-r * 0.26, r * 0.26] {
                p.line_segment([egui::pos2(c.x + off, core.min.y), egui::pos2(c.x + off, c.y - r * 0.92)], st);
                p.line_segment([egui::pos2(c.x + off, core.max.y), egui::pos2(c.x + off, c.y + r * 0.92)], st);
                p.line_segment([egui::pos2(core.min.x, c.y + off), egui::pos2(c.x - r * 0.92, c.y + off)], st);
                p.line_segment([egui::pos2(core.max.x, c.y + off), egui::pos2(c.x + r * 0.92, c.y + off)], st);
            }
        }
        Icon::Usb => {
            // Clean lightning/USB trident vector
            p.line_segment([egui::pos2(c.x, c.y + r * 0.78), egui::pos2(c.x, c.y - r * 0.65)], st);
            p.line_segment([egui::pos2(c.x, c.y - r * 0.78), egui::pos2(c.x - r * 0.25, c.y - r * 0.44)], st);
            p.line_segment([egui::pos2(c.x, c.y - r * 0.78), egui::pos2(c.x + r * 0.25, c.y - r * 0.44)], st);
            p.line_segment([egui::pos2(c.x, c.y + r * 0.2), egui::pos2(c.x - r * 0.5, c.y - r * 0.12)], st);
            p.circle_filled(egui::pos2(c.x - r * 0.54, c.y - r * 0.18), r * 0.15, color);
            p.line_segment([egui::pos2(c.x, c.y + r * 0.35), egui::pos2(c.x + r * 0.5, c.y + r * 0.02)], st);
            p.rect_filled(
                egui::Rect::from_center_size(egui::pos2(c.x + r * 0.54, c.y - r * 0.04), egui::vec2(r * 0.28, r * 0.28)),
                1.0,
                color,
            );
            p.circle_filled(egui::pos2(c.x, c.y + r * 0.78), r * 0.17, color);
        }
        Icon::Wifi => {
            let base = egui::pos2(c.x, c.y + r * 0.58);
            p.circle_filled(base, r * 0.16, color);
            for rad in [r * 0.52, r * 0.95, r * 1.36] {
                let pts: Vec<egui::Pos2> = (0..=10)
                    .map(|i| {
                        let a = -std::f32::consts::FRAC_PI_2 - 0.72 + (i as f32 / 10.0) * 1.44;
                        egui::pos2(base.x + a.cos() * rad, base.y + a.sin() * rad)
                    })
                    .collect();
                p.add(egui::Shape::line(pts, st));
            }
        }
        Icon::Globe => {
            p.circle_stroke(c, r * 0.84, st);
            p.line_segment([egui::pos2(c.x - r * 0.84, c.y), egui::pos2(c.x + r * 0.84, c.y)], st);
            p.line_segment([egui::pos2(c.x, c.y - r * 0.84), egui::pos2(c.x, c.y + r * 0.84)], st);
            let pts_l: Vec<egui::Pos2> = (0..=10)
                .map(|i| {
                    let a = -std::f32::consts::FRAC_PI_2 + (i as f32 / 10.0) * std::f32::consts::PI;
                    egui::pos2(c.x - a.cos() * r * 0.44, c.y + a.sin() * r * 0.84)
                })
                .collect();
            let pts_r: Vec<egui::Pos2> = (0..=10)
                .map(|i| {
                    let a = -std::f32::consts::FRAC_PI_2 + (i as f32 / 10.0) * std::f32::consts::PI;
                    egui::pos2(c.x + a.cos() * r * 0.44, c.y + a.sin() * r * 0.84)
                })
                .collect();
            p.add(egui::Shape::line(pts_l, st));
            p.add(egui::Shape::line(pts_r, st));
        }
        Icon::Android => {
            // Friendly clean robot dome
            let dome: Vec<egui::Pos2> = (0..=12)
                .map(|i| {
                    let a = std::f32::consts::PI + (i as f32 / 12.0) * std::f32::consts::PI;
                    egui::pos2(c.x + a.cos() * r * 0.72, c.y + r * 0.36 + a.sin() * r * 0.62)
                })
                .collect();
            p.add(egui::Shape::line(dome, st));
            p.line_segment([egui::pos2(c.x - r * 0.72, c.y + r * 0.36), egui::pos2(c.x + r * 0.72, c.y + r * 0.36)], st);
            p.line_segment([egui::pos2(c.x - r * 0.36, c.y - r * 0.24), egui::pos2(c.x - r * 0.56, c.y - r * 0.66)], st);
            p.line_segment([egui::pos2(c.x + r * 0.36, c.y - r * 0.24), egui::pos2(c.x + r * 0.56, c.y - r * 0.66)], st);
            p.circle_filled(egui::pos2(c.x - r * 0.28, c.y + r * 0.06), r * 0.11, color);
            p.circle_filled(egui::pos2(c.x + r * 0.28, c.y + r * 0.06), r * 0.11, color);
        }
        Icon::QrCode => {
            let s = r * 0.66;
            let tl = egui::Rect::from_min_size(egui::pos2(c.x - r * 0.84, c.y - r * 0.84), egui::vec2(s, s));
            let tr = egui::Rect::from_min_size(egui::pos2(c.x + r * 0.18, c.y - r * 0.84), egui::vec2(s, s));
            let bl = egui::Rect::from_min_size(egui::pos2(c.x - r * 0.84, c.y + r * 0.18), egui::vec2(s, s));
            for rr in [tl, tr, bl] {
                p.rect_stroke(rr, 1.5, st, egui::StrokeKind::Inside);
                p.rect_filled(rr.shrink(s * 0.32), 0.5, color);
            }
            p.rect_filled(egui::Rect::from_min_size(egui::pos2(c.x + r * 0.22, c.y + r * 0.22), egui::vec2(r * 0.24, r * 0.24)), 0.5, color);
            p.rect_filled(egui::Rect::from_min_size(egui::pos2(c.x + r * 0.58, c.y + r * 0.58), egui::vec2(r * 0.24, r * 0.24)), 0.5, color);
            p.rect_filled(egui::Rect::from_min_size(egui::pos2(c.x + r * 0.58, c.y + r * 0.22), egui::vec2(r * 0.24, r * 0.24)), 0.5, color);
        }
        Icon::Monitor => {
            let scr = egui::Rect::from_min_max(
                egui::pos2(c.x - r * 0.88, c.y - r * 0.72),
                egui::pos2(c.x + r * 0.88, c.y + r * 0.42),
            );
            p.rect_stroke(scr, 2.5, st, egui::StrokeKind::Inside);
            p.line_segment([egui::pos2(c.x, scr.max.y), egui::pos2(c.x, c.y + r * 0.78)], st);
            p.line_segment([egui::pos2(c.x - r * 0.44, c.y + r * 0.78), egui::pos2(c.x + r * 0.44, c.y + r * 0.78)], st);
        }
        Icon::Play => {
            let pts = vec![
                egui::pos2(c.x - r * 0.42, c.y - r * 0.62),
                egui::pos2(c.x + r * 0.68, c.y),
                egui::pos2(c.x - r * 0.42, c.y + r * 0.62),
            ];
            p.add(egui::Shape::convex_polygon(pts, color, egui::Stroke::NONE));
        }
        Icon::Stop => {
            p.rect_filled(
                egui::Rect::from_center_size(c, egui::vec2(r * 1.15, r * 1.15)),
                1.5,
                color,
            );
        }
        Icon::Copy => {
            let front = egui::Rect::from_min_max(
                egui::pos2(c.x - r * 0.36, c.y - r * 0.34),
                egui::pos2(c.x + r * 0.78, c.y + r * 0.82),
            );
            p.rect_stroke(front, 2.0, st, egui::StrokeKind::Inside);
            let back_pts = vec![
                egui::pos2(c.x - r * 0.36, c.y + r * 0.38),
                egui::pos2(c.x - r * 0.76, c.y + r * 0.38),
                egui::pos2(c.x - r * 0.76, c.y - r * 0.78),
                egui::pos2(c.x + r * 0.34, c.y - r * 0.78),
                egui::pos2(c.x + r * 0.34, c.y - r * 0.34),
            ];
            p.add(egui::Shape::line(back_pts, st));
        }
        Icon::Refresh => {
            let pts: Vec<egui::Pos2> = (0..=14)
                .map(|i| {
                    let a = -0.5 + (i as f32 / 14.0) * 4.85;
                    egui::pos2(c.x + a.cos() * r * 0.72, c.y + a.sin() * r * 0.72)
                })
                .collect();
            let tip = *pts.first().unwrap();
            p.add(egui::Shape::line(pts, st));
            p.line_segment([tip, egui::pos2(tip.x - r * 0.34, tip.y - r * 0.08)], st);
            p.line_segment([tip, egui::pos2(tip.x + r * 0.04, tip.y - r * 0.36)], st);
        }
        Icon::Shield => {
            let pts = vec![
                egui::pos2(c.x, c.y - r * 0.86),
                egui::pos2(c.x + r * 0.74, c.y - r * 0.52),
                egui::pos2(c.x + r * 0.64, c.y + r * 0.22),
                egui::pos2(c.x, c.y + r * 0.88),
                egui::pos2(c.x - r * 0.64, c.y + r * 0.22),
                egui::pos2(c.x - r * 0.74, c.y - r * 0.52),
                egui::pos2(c.x, c.y - r * 0.86),
            ];
            p.add(egui::Shape::line(pts, st));
        }
        Icon::Bolt => {
            let pts = vec![
                egui::pos2(c.x + r * 0.14, c.y - r * 0.86),
                egui::pos2(c.x - r * 0.54, c.y + r * 0.06),
                egui::pos2(c.x + r * 0.04, c.y + r * 0.06),
                egui::pos2(c.x - r * 0.16, c.y + r * 0.86),
                egui::pos2(c.x + r * 0.56, c.y - r * 0.08),
                egui::pos2(c.x - r * 0.02, c.y - r * 0.08),
                egui::pos2(c.x + r * 0.14, c.y - r * 0.86),
            ];
            p.add(egui::Shape::line(pts, st));
        }
        Icon::Plus => {
            p.line_segment([egui::pos2(c.x - r * 0.68, c.y), egui::pos2(c.x + r * 0.68, c.y)], st);
            p.line_segment([egui::pos2(c.x, c.y - r * 0.68), egui::pos2(c.x, c.y + r * 0.68)], st);
        }
        Icon::Trash => {
            p.line_segment([egui::pos2(c.x - r * 0.72, c.y - r * 0.45), egui::pos2(c.x + r * 0.72, c.y - r * 0.45)], st);
            p.line_segment([egui::pos2(c.x - r * 0.28, c.y - r * 0.76), egui::pos2(c.x + r * 0.28, c.y - r * 0.76)], st);
            let bin = egui::Rect::from_min_max(
                egui::pos2(c.x - r * 0.54, c.y - r * 0.45),
                egui::pos2(c.x + r * 0.54, c.y + r * 0.78),
            );
            p.rect_stroke(bin, 2.0, st, egui::StrokeKind::Inside);
            p.line_segment([egui::pos2(c.x - r * 0.18, c.y - r * 0.14), egui::pos2(c.x - r * 0.18, c.y + r * 0.48)], st);
            p.line_segment([egui::pos2(c.x + r * 0.18, c.y - r * 0.14), egui::pos2(c.x + r * 0.18, c.y + r * 0.48)], st);
        }
        Icon::Check => {
            let pts = vec![
                egui::pos2(c.x - r * 0.66, c.y + r * 0.04),
                egui::pos2(c.x - r * 0.16, c.y + r * 0.54),
                egui::pos2(c.x + r * 0.72, c.y - r * 0.48),
            ];
            p.add(egui::Shape::line(pts, egui::Stroke::new(sw * 1.15, color)));
        }
        Icon::External => {
            let box_pts = vec![
                egui::pos2(c.x + r * 0.05, c.y - r * 0.62),
                egui::pos2(c.x - r * 0.72, c.y - r * 0.62),
                egui::pos2(c.x - r * 0.72, c.y + r * 0.72),
                egui::pos2(c.x + r * 0.62, c.y + r * 0.72),
                egui::pos2(c.x + r * 0.62, c.y - r * 0.05),
            ];
            p.add(egui::Shape::line(box_pts, st));
            p.line_segment([egui::pos2(c.x - r * 0.12, c.y + r * 0.12), egui::pos2(c.x + r * 0.74, c.y - r * 0.74)], st);
            p.line_segment([egui::pos2(c.x + r * 0.24, c.y - r * 0.74), egui::pos2(c.x + r * 0.74, c.y - r * 0.74)], st);
            p.line_segment([egui::pos2(c.x + r * 0.74, c.y - r * 0.74), egui::pos2(c.x + r * 0.74, c.y - r * 0.24)], st);
        }
        Icon::Minimize => {
            p.line_segment([egui::pos2(c.x - r * 0.66, c.y + r * 0.42), egui::pos2(c.x + r * 0.66, c.y + r * 0.42)], st);
            p.line_segment([egui::pos2(c.x, c.y - r * 0.64), egui::pos2(c.x, c.y + r * 0.12)], st);
            p.line_segment([egui::pos2(c.x - r * 0.34, c.y - r * 0.18), egui::pos2(c.x, c.y + r * 0.14)], st);
            p.line_segment([egui::pos2(c.x + r * 0.34, c.y - r * 0.18), egui::pos2(c.x, c.y + r * 0.14)], st);
        }
        Icon::Power => {
            p.line_segment([egui::pos2(c.x, c.y - r * 0.86), egui::pos2(c.x, c.y - r * 0.08)], st);
            let pts: Vec<egui::Pos2> = (0..=14)
                .map(|i| {
                    let a = -0.85 + (i as f32 / 14.0) * 4.84;
                    egui::pos2(c.x + a.cos() * r * 0.72, c.y + r * 0.08 + a.sin() * r * 0.72)
                })
                .collect();
            p.add(egui::Shape::line(pts, st));
        }
        Icon::Terminal => {
            let box_r = egui::Rect::from_center_size(c, egui::vec2(r * 1.72, r * 1.42));
            p.rect_stroke(box_r, 2.5, st, egui::StrokeKind::Inside);
            let chev = vec![
                egui::pos2(c.x - r * 0.48, c.y - r * 0.26),
                egui::pos2(c.x - r * 0.14, c.y),
                egui::pos2(c.x - r * 0.48, c.y + r * 0.26),
            ];
            p.add(egui::Shape::line(chev, st));
            p.line_segment([egui::pos2(c.x + r * 0.06, c.y + r * 0.26), egui::pos2(c.x + r * 0.52, c.y + r * 0.26)], st);
        }
        Icon::Sliders => {
            for (y, kx) in [(-r * 0.48, -r * 0.24), (0.0, r * 0.32), (r * 0.48, -r * 0.08)] {
                p.line_segment([egui::pos2(c.x - r * 0.82, c.y + y), egui::pos2(c.x + r * 0.82, c.y + y)], st);
                p.circle_filled(egui::pos2(c.x + kx, c.y + y), r * 0.2, color);
            }
        }
        Icon::Music => {
            p.line_segment([egui::pos2(c.x - r * 0.16, c.y + r * 0.44), egui::pos2(c.x - r * 0.16, c.y - r * 0.56)], st);
            p.line_segment([egui::pos2(c.x + r * 0.56, c.y + r * 0.26), egui::pos2(c.x + r * 0.56, c.y - r * 0.74)], st);
            p.line_segment([egui::pos2(c.x - r * 0.16, c.y - r * 0.56), egui::pos2(c.x + r * 0.56, c.y - r * 0.74)], st);
            p.circle_filled(egui::pos2(c.x - r * 0.38, c.y + r * 0.46), r * 0.24, color);
            p.circle_filled(egui::pos2(c.x + r * 0.34, c.y + r * 0.28), r * 0.24, color);
        }
        Icon::Keyboard => {
            let box_r = egui::Rect::from_center_size(c, egui::vec2(r * 1.76, r * 1.24));
            p.rect_stroke(box_r, 2.5, st, egui::StrokeKind::Inside);
            for kx in [-0.48, -0.16, 0.16, 0.48] {
                p.circle_filled(egui::pos2(c.x + r * kx, c.y - r * 0.18), r * 0.09, color);
            }
            p.line_segment([egui::pos2(c.x - r * 0.44, c.y + r * 0.24), egui::pos2(c.x + r * 0.44, c.y + r * 0.24)], st);
        }
        Icon::AppWindow => {
            let box_r = egui::Rect::from_center_size(c, egui::vec2(r * 1.7, r * 1.44));
            p.rect_stroke(box_r, 2.5, st, egui::StrokeKind::Inside);
            p.line_segment([egui::pos2(box_r.min.x, box_r.min.y + r * 0.42), egui::pos2(box_r.max.x, box_r.min.y + r * 0.42)], st);
            p.circle_filled(egui::pos2(box_r.min.x + r * 0.3, box_r.min.y + r * 0.21), r * 0.08, color);
            p.circle_filled(egui::pos2(box_r.min.x + r * 0.58, box_r.min.y + r * 0.21), r * 0.08, color);
        }
        Icon::Key => {
            p.circle_stroke(egui::pos2(c.x - r * 0.38, c.y), r * 0.38, st);
            p.line_segment([egui::pos2(c.x, c.y), egui::pos2(c.x + r * 0.84, c.y)], st);
            p.line_segment([egui::pos2(c.x + r * 0.52, c.y), egui::pos2(c.x + r * 0.52, c.y + r * 0.32)], st);
            p.line_segment([egui::pos2(c.x + r * 0.82, c.y), egui::pos2(c.x + r * 0.82, c.y + r * 0.32)], st);
        }
        Icon::Sparkles => {
            let star = vec![
                egui::pos2(c.x, c.y - r * 0.88),
                egui::pos2(c.x + r * 0.22, c.y - r * 0.22),
                egui::pos2(c.x + r * 0.88, c.y),
                egui::pos2(c.x + r * 0.22, c.y + r * 0.22),
                egui::pos2(c.x, c.y + r * 0.88),
                egui::pos2(c.x - r * 0.22, c.y + r * 0.22),
                egui::pos2(c.x - r * 0.88, c.y),
                egui::pos2(c.x - r * 0.22, c.y - r * 0.22),
                egui::pos2(c.x, c.y - r * 0.88),
            ];
            p.add(egui::Shape::line(star, st));
        }
    }
}

// =============================================================================
// Flagship Animated Studio Widgets
// =============================================================================

/// Clean section header with glowing squircle icon badge, semibold title & subtle subtitle.
pub fn card_header(
    ui: &mut egui::Ui,
    pal: &ThemePalette,
    icon: Icon,
    accent: egui::Color32,
    title: &str,
    subtitle: &str,
) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 11.0;
        let (badge_r, _) = ui.allocate_exact_size(egui::vec2(34.0, 34.0), egui::Sense::hover());
        let p = ui.painter();
        let bg_a = if pal.is_light { 26 } else { 34 };
        let rim_a = if pal.is_light { 90 } else { 115 };
        p.rect_filled(badge_r, 10.0, with_alpha(accent, bg_a));
        p.rect_stroke(
            badge_r,
            10.0,
            egui::Stroke::new(1.0_f32, with_alpha(accent, rim_a)),
            egui::StrokeKind::Inside,
        );
        paint_icon(p, badge_r.center(), 16.0, icon, accent);

        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 1.5;
            ui.label(text_semibold(title, 15.2, pal.ink));
            if !subtitle.is_empty() {
                ui.label(egui::RichText::new(subtitle).size(11.4).color(pal.ink_2));
            }
        });
    });
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum BtnKind {
    Primary,
    Secondary,
    Success,
    Danger,
    Amber,
    Ghost,
}

/// Custom GPU-painted interactive button with smooth hover glow halo, gradient fill,
/// top inner specular highlight, vector icon, and tactile click press depth.
pub fn studio_btn(
    ui: &mut egui::Ui,
    id_salt: &str,
    icon: Option<Icon>,
    label: &str,
    kind: BtnKind,
    min_size: egui::Vec2,
    pal: &ThemePalette,
) -> egui::Response {
    let font = font_semibold(if min_size.y >= 38.0 { 13.4 } else { 12.0 });
    let galley = ui.fonts(|f| f.layout_no_wrap(label.to_string(), font.clone(), pal.ink));
    let icon_w = if icon.is_some() { 18.0 } else { 0.0 };
    let pad_x = if min_size.y >= 38.0 { 16.0 } else { 12.0 };
    let desired_w = (galley.size().x + icon_w + pad_x * 2.0).max(min_size.x);
    let desired_h = min_size.y.max(30.0);

    let (rect, resp) = ui.allocate_exact_size(egui::vec2(desired_w, desired_h), egui::Sense::click());
    let id = ui.make_persistent_id(id_salt);
    let hover_t = ui.ctx().animate_bool_with_time(id.with("h"), resp.hovered(), 0.13);
    let press_t = ui.ctx().animate_bool_with_time(id.with("p"), resp.is_pointer_button_down_on(), 0.06);

    let draw_r = rect.translate(egui::vec2(0.0, press_t * 1.1));
    let radius = (desired_h * 0.28).clamp(8.0, 11.5);
    let p = ui.painter();

    let (top_c, bot_c, border_c, fg_c, glow_c) = match kind {
        BtnKind::Primary => {
            let base = pal.accent;
            let top = lighten(base, 0.14 + hover_t * 0.08);
            let bot = darken(base, 0.10 - hover_t * 0.04);
            (top, bot, lighten(base, 0.25), pal.accent_ink, Some(base))
        }
        BtnKind::Success => {
            let base = pal.ok;
            let top = lighten(base, 0.12 + hover_t * 0.08);
            let bot = darken(base, 0.12 - hover_t * 0.04);
            let fg = if pal.is_light { egui::Color32::WHITE } else { egui::Color32::from_rgb(7, 26, 15) };
            (top, bot, lighten(base, 0.22), fg, Some(base))
        }
        BtnKind::Danger => {
            let base = pal.danger;
            let top = lerp_color(pal.surface_2, base, 0.20 + hover_t * 0.68);
            let bot = lerp_color(pal.surface, darken(base, 0.18), 0.16 + hover_t * 0.68);
            let fg = lerp_color(base, egui::Color32::WHITE, hover_t * 0.92);
            (top, bot, lerp_color(with_alpha(base, 120), lighten(base, 0.18), hover_t), fg, Some(base))
        }
        BtnKind::Amber => {
            let base = pal.warn;
            let top = lighten(base, 0.12 + hover_t * 0.08);
            let bot = darken(base, 0.10);
            (top, bot, lighten(base, 0.24), egui::Color32::from_rgb(18, 16, 12), Some(base))
        }
        BtnKind::Secondary => {
            let top = if pal.is_light {
                lerp_color(pal.surface_top, pal.surface_2, hover_t * 0.5)
            } else {
                lerp_color(pal.surface_2, lighten(pal.surface_2, 0.09), hover_t)
            };
            let bot = if pal.is_light {
                pal.surface_2
            } else {
                lerp_color(pal.surface, pal.surface_2, hover_t * 0.7)
            };
            let bd = lerp_color(pal.border, with_alpha(pal.accent, 185), hover_t * 0.65);
            (top, bot, bd, pal.ink, None)
        }
        BtnKind::Ghost => {
            let fill = with_alpha(pal.surface_2, (hover_t * 210.0) as u8);
            let bd = with_alpha(pal.border, (hover_t * 180.0) as u8);
            let fg = lerp_color(pal.ink_2, pal.ink, hover_t);
            (fill, fill, bd, fg, None)
        }
    };

    // Ambient outer hover glow halo for hero/accent buttons
    if let Some(gc) = glow_c {
        let halo_a = ((if kind == BtnKind::Danger { 0.0 } else { 22.0 }) + hover_t * 36.0) as u8;
        if halo_a > 2 {
            p.rect_filled(draw_r.expand(2.5), radius + 2.5, with_alpha(gc, halo_a));
        }
    }

    if kind != BtnKind::Ghost || hover_t > 0.02 {
        p.add(egui::Shape::mesh(rounded_gradient_mesh(
            draw_r, radius, top_c, bot_c, None,
        )));
        p.rect_stroke(
            draw_r,
            radius,
            egui::Stroke::new(1.0_f32, border_c),
            egui::StrokeKind::Inside,
        );
        // Top specular rim highlight
        if kind != BtnKind::Ghost {
            let hi = if matches!(kind, BtnKind::Primary | BtnKind::Success | BtnKind::Amber) {
                egui::Color32::from_rgba_unmultiplied(255, 255, 255, 65)
            } else {
                pal.border_hi
            };
            p.line_segment(
                [
                    egui::pos2(draw_r.min.x + radius * 0.7, draw_r.min.y + 1.0),
                    egui::pos2(draw_r.max.x - radius * 0.7, draw_r.min.y + 1.0),
                ],
                egui::Stroke::new(1.0_f32, hi),
            );
        }
    }

    // Centered icon + text
    let content_w = galley.size().x + if icon.is_some() { 19.0 } else { 0.0 };
    let start_x = draw_r.center().x - content_w * 0.5;
    if let Some(ic) = icon {
        paint_icon(
            p,
            egui::pos2(start_x + 6.5, draw_r.center().y),
            13.5,
            ic,
            fg_c,
        );
    }
    let text_x = if icon.is_some() { start_x + 19.0 } else { start_x };
    let text_galley = ui.fonts(|f| f.layout_no_wrap(label.to_string(), font, fg_c));
    p.galley(
        egui::pos2(text_x, draw_r.center().y - text_galley.size().y * 0.5),
        text_galley,
        fg_c,
    );

    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

/// Animated iOS/macOS pill toggle switch replacing plain checkboxes.
pub fn animated_toggle(
    ui: &mut egui::Ui,
    id_salt: &str,
    value: &mut bool,
    label: &str,
    sublabel: Option<&str>,
    pal: &ThemePalette,
) -> bool {
    let row_h = if sublabel.is_some() { 38.0 } else { 28.0 };
    let (rect, resp) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), row_h),
        egui::Sense::click(),
    );
    let mut changed = false;
    if resp.clicked() {
        *value = !*value;
        changed = true;
    }

    let id = ui.make_persistent_id(id_salt);
    let t = ui.ctx().animate_bool_with_time(id.with("on"), *value, 0.16);
    let h = ui.ctx().animate_bool_with_time(id.with("hv"), resp.hovered(), 0.12);
    let p = ui.painter();

    if h > 0.02 {
        p.rect_filled(rect, 8.0, with_alpha(pal.surface_2, (h * 90.0) as u8));
    }

    // Track on right side
    let track_w = 38.0;
    let track_h = 21.0;
    let track = egui::Rect::from_center_size(
        egui::pos2(rect.max.x - track_w * 0.5 - 4.0, rect.center().y),
        egui::vec2(track_w, track_h),
    );
    let off_bg = if pal.is_light { darken(pal.well, 0.10) } else { pal.surface_2 };
    let track_col = lerp_color(off_bg, pal.accent, t);

    if t > 0.05 {
        p.rect_filled(track.expand(2.0), track_h * 0.5 + 2.0, with_alpha(pal.accent, (t * 42.0) as u8));
    }
    p.rect_filled(track, track_h * 0.5, track_col);
    p.rect_stroke(
        track,
        track_h * 0.5,
        egui::Stroke::new(1.0_f32, lerp_color(pal.border, lighten(pal.accent, 0.15), t)),
        egui::StrokeKind::Inside,
    );

    let knob_r = 7.6;
    let kx = egui::lerp((track.min.x + knob_r + 3.0)..=(track.max.x - knob_r - 3.0), t);
    let kc = egui::pos2(kx, track.center().y);
    p.circle_filled(egui::pos2(kc.x, kc.y + 1.2), knob_r, egui::Color32::from_black_alpha(55));
    p.circle_filled(kc, knob_r, egui::Color32::WHITE);

    // Label on left
    let text_x = rect.min.x + 6.0;
    if let Some(sub) = sublabel {
        p.text(
            egui::pos2(text_x, rect.center().y - 7.5),
            egui::Align2::LEFT_CENTER,
            label,
            font_semibold(12.2),
            pal.ink,
        );
        p.text(
            egui::pos2(text_x, rect.center().y + 8.5),
            egui::Align2::LEFT_CENTER,
            sub,
            egui::FontId::proportional(10.6),
            pal.ink_2,
        );
    } else {
        p.text(
            egui::pos2(text_x, rect.center().y),
            egui::Align2::LEFT_CENTER,
            label,
            egui::FontId::proportional(12.0),
            pal.ink,
        );
    }

    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    changed
}

/// Sliding pill segmented selector driven by smooth `animate_value_with_time` glide.
pub fn animated_segmented_bar<T: Copy + PartialEq>(
    ui: &mut egui::Ui,
    id_salt: &str,
    items: &[(T, &str, Option<Icon>)],
    current: &mut T,
    height: f32,
    pal: &ThemePalette,
) -> bool {
    if items.is_empty() {
        return false;
    }
    let total_w = ui.available_width();
    let (bar_rect, _) = ui.allocate_exact_size(egui::vec2(total_w, height), egui::Sense::hover());
    let p = ui.painter();

    // Recessed track
    p.add(egui::Shape::mesh(rounded_gradient_mesh(
        bar_rect,
        10.5,
        darken(pal.well, if pal.is_light { 0.03 } else { 0.15 }),
        pal.well,
        None,
    )));
    p.rect_stroke(
        bar_rect,
        10.5,
        egui::Stroke::new(1.0_f32, pal.border),
        egui::StrokeKind::Inside,
    );

    let active_idx = items.iter().position(|(v, _, _)| *v == *current).unwrap_or(0);
    let id = ui.make_persistent_id(id_salt);
    let anim_idx = ui
        .ctx()
        .animate_value_with_time(id.with("slide"), active_idx as f32, 0.17);

    let pad = 3.0;
    let inner = bar_rect.shrink(pad);
    let seg_w = inner.width() / items.len() as f32;

    // Gliding active pill
    let pill_x = inner.min.x + anim_idx * seg_w;
    let pill_rect = egui::Rect::from_min_size(
        egui::pos2(pill_x, inner.min.y),
        egui::vec2(seg_w, inner.height()),
    );
    p.rect_filled(pill_rect.expand(1.5), 9.0, with_alpha(pal.accent, 34));
    p.add(egui::Shape::mesh(rounded_gradient_mesh(
        pill_rect,
        8.0,
        lighten(pal.accent, 0.14),
        darken(pal.accent, 0.08),
        None,
    )));
    p.line_segment(
        [
            egui::pos2(pill_rect.min.x + 7.0, pill_rect.min.y + 1.0),
            egui::pos2(pill_rect.max.x - 7.0, pill_rect.min.y + 1.0),
        ],
        egui::Stroke::new(1.0_f32, egui::Color32::from_rgba_unmultiplied(255, 255, 255, 65)),
    );

    let mut changed = false;
    for (i, &(val, lbl, icon)) in items.iter().enumerate() {
        let seg_r = egui::Rect::from_min_size(
            egui::pos2(inner.min.x + i as f32 * seg_w, inner.min.y),
            egui::vec2(seg_w, inner.height()),
        );
        let seg_resp = ui.interact(seg_r, id.with(i), egui::Sense::click());
        if seg_resp.clicked() && *current != val {
            *current = val;
            changed = true;
        }
        if seg_resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }

        let sel_factor = (1.0 - (anim_idx - i as f32).abs()).clamp(0.0, 1.0);
        let idle_fg = if seg_resp.hovered() { pal.ink } else { pal.ink_2 };
        let fg = lerp_color(idle_fg, pal.accent_ink, sel_factor);

        let font = font_semibold(11.8);
        let galley = ui.fonts(|f| f.layout_no_wrap(lbl.to_string(), font, fg));
        let has_ic = icon.is_some();
        let total_cw = galley.size().x + if has_ic { 17.0 } else { 0.0 };
        let sx = seg_r.center().x - total_cw * 0.5;
        if let Some(ic) = icon {
            paint_icon(p, egui::pos2(sx + 6.0, seg_r.center().y), 12.5, ic, fg);
        }
        p.galley(
            egui::pos2(
                if has_ic { sx + 17.0 } else { sx },
                seg_r.center().y - galley.size().y * 0.5,
            ),
            galley,
            fg,
        );
    }

    changed
}

/// Frosted status pill with optional breathing live pulse dot.
pub fn status_pill(
    ui: &mut egui::Ui,
    pal: &ThemePalette,
    color: egui::Color32,
    text: &str,
    pulsing: bool,
    time: f64,
) {
    let font = font_semibold(11.6);
    let galley = ui.fonts(|f| f.layout_no_wrap(text.to_string(), font, color));
    let w = galley.size().x + 30.0;
    let h = 27.0;
    let (rect, _) = ui.allocate_exact_size(egui::vec2(w, h), egui::Sense::hover());
    let p = ui.painter();

    let bg = lerp_color(pal.surface, color, if pal.is_light { 0.11 } else { 0.14 });
    let rim = with_alpha(color, if pal.is_light { 120 } else { 115 });
    p.rect_filled(rect, h * 0.5, bg);
    p.rect_stroke(rect, h * 0.5, egui::Stroke::new(1.0_f32, rim), egui::StrokeKind::Inside);

    let dot_c = egui::pos2(rect.min.x + 12.5, rect.center().y);
    if pulsing {
        let wave = (time * 2.4).sin() as f32 * 0.5 + 0.5;
        p.circle_filled(dot_c, 4.2 + wave * 3.8, with_alpha(color, ((1.0 - wave) * 115.0) as u8));
    }
    p.circle_filled(dot_c, 3.6, color);

    p.galley(
        egui::pos2(rect.min.x + 22.0, rect.center().y - galley.size().y * 0.5),
        galley,
        color,
    );
}

/// Elevated mini telemetry card with live GPU-shaded rolling area sparkline.
pub fn sparkline_card(
    ui: &mut egui::Ui,
    id_salt: &str,
    title: &str,
    value_text: &str,
    sub_text: &str,
    color: egui::Color32,
    samples: &[f32],
    pal: &ThemePalette,
) {
    studio_card(
        ui,
        id_salt,
        pal,
        Some(color),
        96.0,
        egui::Margin::symmetric(14, 11),
        |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 1.0;
                    ui.label(text_semibold(title, 11.2, pal.ink_2));
                    ui.label(
                        egui::RichText::new(value_text)
                            .font(font_bold(22.0))
                            .color(pal.ink),
                    );
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::TOP), |ui| {
                    let font = font_semibold(10.5);
                    let g = ui.fonts(|f| f.layout_no_wrap(sub_text.to_string(), font, color));
                    let (br, _) = ui.allocate_exact_size(
                        egui::vec2(g.size().x + 14.0, 20.0),
                        egui::Sense::hover(),
                    );
                    ui.painter().rect_filled(br, 6.0, with_alpha(color, if pal.is_light { 26 } else { 32 }));
                    ui.painter().galley(
                        egui::pos2(br.min.x + 7.0, br.center().y - g.size().y * 0.5),
                        g,
                        color,
                    );
                });
            });

            ui.add_space(6.0);
            let chart_h = 34.0;
            let (rect, _) = ui.allocate_exact_size(
                egui::vec2(ui.available_width(), chart_h),
                egui::Sense::hover(),
            );
            let p = ui.painter();

            // Subtle guide lines
            for frac in [0.25_f32, 0.5, 0.75] {
                let y = rect.min.y + rect.height() * frac;
                p.line_segment(
                    [egui::pos2(rect.min.x, y), egui::pos2(rect.max.x, y)],
                    egui::Stroke::new(0.6_f32, with_alpha(pal.border, 95)),
                );
            }

            if samples.len() >= 2 {
                let n = samples.len();
                let step = rect.width() / (n - 1) as f32;
                let mut pts = Vec::with_capacity(n);
                for (i, &v) in samples.iter().enumerate() {
                    let clamped = v.clamp(0.0, 100.0) / 100.0;
                    let x = rect.min.x + i as f32 * step;
                    let y = rect.max.y - clamped * (rect.height() - 4.0) - 2.0;
                    pts.push(egui::pos2(x, y));
                }

                // Translucent gradient area fill underneath curve
                let mut mesh = egui::epaint::Mesh::default();
                let top_a = if pal.is_light { 78 } else { 88 };
                for &pt in &pts {
                    mesh.vertices.push(egui::epaint::Vertex {
                        pos: pt,
                        uv: egui::epaint::WHITE_UV,
                        color: with_alpha(color, top_a),
                    });
                    mesh.vertices.push(egui::epaint::Vertex {
                        pos: egui::pos2(pt.x, rect.max.y),
                        uv: egui::epaint::WHITE_UV,
                        color: with_alpha(color, 0),
                    });
                }
                for i in 0..(n - 1) as u32 {
                    let a = i * 2;
                    let b = a + 1;
                    let c = a + 2;
                    let d = a + 3;
                    mesh.indices.extend_from_slice(&[a, c, d, a, d, b]);
                }
                p.add(egui::Shape::mesh(mesh));

                // Glowing smooth curve
                p.add(egui::Shape::line(pts.clone(), egui::Stroke::new(3.6_f32, with_alpha(color, 44))));
                p.add(egui::Shape::line(pts.clone(), egui::Stroke::new(1.8_f32, color)));

                // Live glowing endpoint dot
                if let Some(&last) = pts.last() {
                    p.circle_filled(last, 5.0, with_alpha(color, 72));
                    p.circle_filled(last, 2.6, egui::Color32::WHITE);
                }
            }
        },
    );
}

/// Floating frosted slide-up toast notification anchored at bottom-right.
pub fn render_floating_toast(
    ctx: &egui::Context,
    pal: &ThemePalette,
    msg: &str,
    since: Instant,
    is_err: bool,
) -> bool {
    let elapsed = since.elapsed().as_secs_f32();
    let total = 3.4_f32;
    if elapsed >= total || msg.is_empty() {
        return false;
    }
    let enter = (elapsed / 0.18).clamp(0.0, 1.0);
    let exit = ((total - elapsed) / 0.35).clamp(0.0, 1.0);
    let alpha_f = enter.min(exit);
    let slide_y = (1.0 - enter) * 14.0;

    let accent = if is_err { pal.danger } else { pal.ok };
    let a255 = (alpha_f * 245.0) as u8;

    egui::Area::new(egui::Id::new("studio_floating_toast"))
        .order(egui::Order::Foreground)
        .anchor(egui::Align2::RIGHT_BOTTOM, egui::vec2(-22.0, -42.0 + slide_y))
        .interactable(false)
        .show(ctx, |ui| {
            let font = font_semibold(12.0);
            let max_w = 420.0;
            let galley = ui.fonts(|f| {
                f.layout(
                    msg.to_string(),
                    font,
                    with_alpha(pal.ink, a255),
                    max_w,
                )
            });
            let w = (galley.size().x + 48.0).clamp(180.0, max_w + 52.0);
            let h = (galley.size().y + 20.0).max(38.0);
            let (rect, _) = ui.allocate_exact_size(egui::vec2(w, h), egui::Sense::hover());
            let p = ui.painter();

            p.rect_filled(
                rect.translate(egui::vec2(0.0, 4.0)).expand(2.0),
                13.0,
                egui::Color32::from_black_alpha((alpha_f * 105.0) as u8),
            );
            let top = with_alpha(pal.surface_top, a255);
            let bot = with_alpha(pal.surface, a255);
            p.add(egui::Shape::mesh(rounded_gradient_mesh(rect, 11.0, top, bot, None)));
            p.rect_stroke(
                rect,
                11.0,
                egui::Stroke::new(1.0_f32, with_alpha(accent, (alpha_f * 165.0) as u8)),
                egui::StrokeKind::Inside,
            );

            // Colored left bar + icon
            p.rect_filled(
                egui::Rect::from_min_size(
                    egui::pos2(rect.min.x + 2.0, rect.min.y + 8.0),
                    egui::vec2(3.0, rect.height() - 16.0),
                ),
                2.0,
                with_alpha(accent, a255),
            );
            paint_icon(
                p,
                egui::pos2(rect.min.x + 20.0, rect.center().y),
                14.0,
                if is_err { Icon::Bolt } else { Icon::Check },
                with_alpha(accent, a255),
            );
            p.galley(
                egui::pos2(rect.min.x + 34.0, rect.center().y - galley.size().y * 0.5),
                galley,
                with_alpha(pal.ink, a255),
            );
        });
    true
}
