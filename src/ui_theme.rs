use eframe::egui;
use std::sync::Arc;
use std::time::Instant;

/// BankDash Studio palette shared across Windows PC Studio and live-synced
/// with all 6 mobile/iPad themes.
#[derive(Clone, Copy)]
pub struct ThemePalette {
    pub id: &'static str,
    pub name: &'static str,
    pub subtitle: &'static str,
    pub is_light: bool,
    pub bg: egui::Color32,
    pub rail: egui::Color32,
    pub surface: egui::Color32,
    pub surface_top: egui::Color32,
    pub surface_2: egui::Color32,
    pub well: egui::Color32,
    pub border: egui::Color32,
    pub input_border: egui::Color32,
    pub grid_line: egui::Color32,
    pub nav_pill: egui::Color32,
    pub ink: egui::Color32,
    pub ink_2: egui::Color32,
    pub accent: egui::Color32,
    pub accent_2: egui::Color32,
    pub teal: egui::Color32,
    pub accent_ink: egui::Color32,
    pub ok: egui::Color32,
    pub warn: egui::Color32,
    pub danger: egui::Color32,
}

pub const THEMES: [ThemePalette; 6] = [
    ThemePalette {
        id: "paper",
        name: "BankDash Light",
        subtitle: "Nền sáng tinh gọn chuẩn Figma BankDash — thoáng mắt & hiện đại",
        is_light: true,
        bg: egui::Color32::from_rgb(245, 247, 250),          // #F5F7FA
        rail: egui::Color32::from_rgb(255, 255, 255),        // #FFFFFF
        surface: egui::Color32::from_rgb(255, 255, 255),     // #FFFFFF
        surface_top: egui::Color32::from_rgb(255, 255, 255), // #FFFFFF
        surface_2: egui::Color32::from_rgb(245, 247, 250),   // #F5F7FA
        well: egui::Color32::from_rgb(245, 247, 250),        // #F5F7FA
        border: egui::Color32::from_rgb(230, 239, 245),      // #E6EFF5
        input_border: egui::Color32::from_rgb(223, 234, 242),// #DFEAF2
        grid_line: egui::Color32::from_rgb(243, 243, 245),   // #F3F3F5
        nav_pill: egui::Color32::from_rgb(238, 243, 255),    // #EEF3FF
        ink: egui::Color32::from_rgb(52, 60, 106),           // #343C6A
        ink_2: egui::Color32::from_rgb(113, 142, 191),       // #718EBF
        accent: egui::Color32::from_rgb(45, 96, 255),        // #2D60FF
        accent_2: egui::Color32::from_rgb(24, 20, 243),      // #1814F3
        teal: egui::Color32::from_rgb(22, 219, 204),         // #16DBCC
        accent_ink: egui::Color32::WHITE,
        ok: egui::Color32::from_rgb(16, 185, 152),
        warn: egui::Color32::from_rgb(245, 166, 35),
        danger: egui::Color32::from_rgb(254, 92, 115),       // #FE5C73
    },
    ThemePalette {
        id: "obsidian",
        name: "Obsidian Studio",
        subtitle: "Tối tinh gọn kiểu Studio — dịu mắt, tương phản chuẩn mực",
        is_light: false,
        bg: egui::Color32::from_rgb(15, 17, 23),
        rail: egui::Color32::from_rgb(20, 23, 31),
        surface: egui::Color32::from_rgb(24, 28, 38),
        surface_top: egui::Color32::from_rgb(27, 31, 42),
        surface_2: egui::Color32::from_rgb(31, 36, 48),
        well: egui::Color32::from_rgb(18, 21, 29),
        border: egui::Color32::from_rgb(40, 46, 61),
        input_border: egui::Color32::from_rgb(48, 56, 74),
        grid_line: egui::Color32::from_rgb(35, 41, 54),
        nav_pill: egui::Color32::from_rgb(32, 41, 62),
        ink: egui::Color32::from_rgb(241, 245, 252),
        ink_2: egui::Color32::from_rgb(142, 157, 184),
        accent: egui::Color32::from_rgb(76, 130, 255),
        accent_2: egui::Color32::from_rgb(59, 91, 253),
        teal: egui::Color32::from_rgb(22, 219, 204),
        accent_ink: egui::Color32::WHITE,
        ok: egui::Color32::from_rgb(22, 219, 204),
        warn: egui::Color32::from_rgb(255, 187, 56),
        danger: egui::Color32::from_rgb(254, 92, 115),
    },
    ThemePalette {
        id: "midnight",
        name: "Midnight Cobalt",
        subtitle: "Xanh đêm sâu lắng kết hợp điểm nhấn Royal Cobalt",
        is_light: false,
        bg: egui::Color32::from_rgb(11, 16, 28),
        rail: egui::Color32::from_rgb(15, 22, 38),
        surface: egui::Color32::from_rgb(19, 27, 46),
        surface_top: egui::Color32::from_rgb(22, 31, 52),
        surface_2: egui::Color32::from_rgb(26, 37, 61),
        well: egui::Color32::from_rgb(14, 20, 35),
        border: egui::Color32::from_rgb(36, 50, 80),
        input_border: egui::Color32::from_rgb(44, 60, 96),
        grid_line: egui::Color32::from_rgb(30, 42, 68),
        nav_pill: egui::Color32::from_rgb(27, 43, 79),
        ink: egui::Color32::from_rgb(241, 245, 252),
        ink_2: egui::Color32::from_rgb(146, 166, 200),
        accent: egui::Color32::from_rgb(58, 130, 255),
        accent_2: egui::Color32::from_rgb(37, 99, 235),
        teal: egui::Color32::from_rgb(22, 219, 204),
        accent_ink: egui::Color32::WHITE,
        ok: egui::Color32::from_rgb(52, 211, 153),
        warn: egui::Color32::from_rgb(255, 187, 56),
        danger: egui::Color32::from_rgb(254, 92, 115),
    },
    ThemePalette {
        id: "matcha",
        name: "Forest Console",
        subtitle: "Xanh rừng dịu mắt kết hợp điểm nhấn ngọc lục bảo",
        is_light: false,
        bg: egui::Color32::from_rgb(12, 20, 17),
        rail: egui::Color32::from_rgb(16, 26, 22),
        surface: egui::Color32::from_rgb(20, 33, 28),
        surface_top: egui::Color32::from_rgb(23, 38, 32),
        surface_2: egui::Color32::from_rgb(27, 45, 38),
        well: egui::Color32::from_rgb(15, 24, 20),
        border: egui::Color32::from_rgb(38, 62, 52),
        input_border: egui::Color32::from_rgb(46, 74, 62),
        grid_line: egui::Color32::from_rgb(31, 51, 43),
        nav_pill: egui::Color32::from_rgb(26, 52, 41),
        ink: egui::Color32::from_rgb(236, 246, 241),
        ink_2: egui::Color32::from_rgb(146, 178, 161),
        accent: egui::Color32::from_rgb(34, 197, 94),
        accent_2: egui::Color32::from_rgb(16, 163, 127),
        teal: egui::Color32::from_rgb(22, 219, 204),
        accent_ink: egui::Color32::WHITE,
        ok: egui::Color32::from_rgb(52, 211, 153),
        warn: egui::Color32::from_rgb(255, 187, 56),
        danger: egui::Color32::from_rgb(254, 92, 115),
    },
    ThemePalette {
        id: "sakura",
        name: "Rose Quartz",
        subtitle: "Tím nhung trầm kết hợp điểm nhấn hồng san hô tinh tế",
        is_light: false,
        bg: egui::Color32::from_rgb(21, 15, 25),
        rail: egui::Color32::from_rgb(27, 20, 32),
        surface: egui::Color32::from_rgb(33, 24, 40),
        surface_top: egui::Color32::from_rgb(37, 28, 45),
        surface_2: egui::Color32::from_rgb(44, 33, 53),
        well: egui::Color32::from_rgb(25, 18, 30),
        border: egui::Color32::from_rgb(63, 47, 74),
        input_border: egui::Color32::from_rgb(76, 57, 90),
        grid_line: egui::Color32::from_rgb(50, 38, 60),
        nav_pill: egui::Color32::from_rgb(56, 34, 58),
        ink: egui::Color32::from_rgb(250, 242, 246),
        ink_2: egui::Color32::from_rgb(188, 162, 182),
        accent: egui::Color32::from_rgb(244, 63, 94),
        accent_2: egui::Color32::from_rgb(190, 49, 110),
        teal: egui::Color32::from_rgb(22, 219, 204),
        accent_ink: egui::Color32::WHITE,
        ok: egui::Color32::from_rgb(52, 211, 153),
        warn: egui::Color32::from_rgb(255, 187, 56),
        danger: egui::Color32::from_rgb(254, 92, 115),
    },
    ThemePalette {
        id: "cyber",
        name: "Amber Terminal",
        subtitle: "Than trầm tối giản kết hợp điểm nhấn hổ phách thanh lịch",
        is_light: false,
        bg: egui::Color32::from_rgb(14, 15, 18),
        rail: egui::Color32::from_rgb(19, 20, 24),
        surface: egui::Color32::from_rgb(24, 26, 31),
        surface_top: egui::Color32::from_rgb(28, 30, 36),
        surface_2: egui::Color32::from_rgb(33, 36, 43),
        well: egui::Color32::from_rgb(17, 19, 23),
        border: egui::Color32::from_rgb(56, 48, 34),
        input_border: egui::Color32::from_rgb(72, 60, 40),
        grid_line: egui::Color32::from_rgb(38, 38, 44),
        nav_pill: egui::Color32::from_rgb(46, 39, 24),
        ink: egui::Color32::from_rgb(248, 244, 232),
        ink_2: egui::Color32::from_rgb(172, 163, 144),
        accent: egui::Color32::from_rgb(245, 158, 11),
        accent_2: egui::Color32::from_rgb(217, 119, 6),
        teal: egui::Color32::from_rgb(22, 219, 204),
        accent_ink: egui::Color32::from_rgb(18, 16, 12),
        ok: egui::Color32::from_rgb(22, 219, 204),
        warn: egui::Color32::from_rgb(255, 187, 56),
        danger: egui::Color32::from_rgb(254, 92, 115),
    },
];

pub fn palette_by_id(id: &str) -> ThemePalette {
    THEMES
        .iter()
        .copied()
        .find(|t| t.id == id)
        .unwrap_or(THEMES[0])
}

pub fn accent_color(accent: &str, _theme: &ThemePalette) -> egui::Color32 {
    match accent {
        "audio" => egui::Color32::from_rgb(22, 219, 204), // BankDash Mint/Teal
        "media" => egui::Color32::from_rgb(45, 96, 255),  // BankDash Royal Cobalt
        "sys" => egui::Color32::from_rgb(124, 92, 255),   // Calm Violet
        "edit" => egui::Color32::from_rgb(255, 187, 56),  // BankDash Amber
        "rose" => egui::Color32::from_rgb(255, 130, 172), // BankDash Pink/Rose
        _ => egui::Color32::from_rgb(14, 165, 233),       // Crisp Sky Cyan
    }
}

/// Signature BankDash pastel circular medallion palettes (bg, fg icon).
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum MedallionTone {
    Blue,
    Mint,
    Amber,
    Rose,
    Violet,
}

impl MedallionTone {
    pub fn from_accent(accent: &str) -> Self {
        match accent {
            "audio" => Self::Mint,
            "media" => Self::Blue,
            "sys" => Self::Violet,
            "edit" => Self::Amber,
            "rose" => Self::Rose,
            _ => Self::Blue,
        }
    }

    pub fn colors(self, pal: &ThemePalette) -> (egui::Color32, egui::Color32) {
        if pal.is_light {
            match self {
                Self::Blue => (
                    egui::Color32::from_rgb(231, 237, 255), // #E7EDFF
                    egui::Color32::from_rgb(57, 106, 255),  // #396AFF
                ),
                Self::Mint => (
                    egui::Color32::from_rgb(220, 250, 248), // #DCFAF8
                    egui::Color32::from_rgb(22, 219, 204),  // #16DBCC
                ),
                Self::Amber => (
                    egui::Color32::from_rgb(255, 245, 217), // #FFF5D9
                    egui::Color32::from_rgb(255, 187, 56),  // #FFBB38
                ),
                Self::Rose => (
                    egui::Color32::from_rgb(255, 224, 235), // #FFE0EB
                    egui::Color32::from_rgb(255, 130, 172), // #FF82AC
                ),
                Self::Violet => (
                    egui::Color32::from_rgb(239, 234, 255), // #EFEAFF
                    egui::Color32::from_rgb(124, 92, 255),  // #7C5CFF
                ),
            }
        } else {
            let fg = match self {
                Self::Blue => egui::Color32::from_rgb(96, 150, 255),
                Self::Mint => egui::Color32::from_rgb(22, 219, 204),
                Self::Amber => egui::Color32::from_rgb(255, 187, 56),
                Self::Rose => egui::Color32::from_rgb(255, 130, 172),
                Self::Violet => egui::Color32::from_rgb(167, 139, 250),
            };
            (lerp_color(pal.surface_2, fg, 0.16), fg)
        }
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
    visuals.window_fill = pal.surface;
    visuals.panel_fill = pal.bg;
    visuals.extreme_bg_color = if pal.is_light { pal.surface } else { pal.well };
    visuals.faint_bg_color = pal.surface_2;
    visuals.popup_shadow = egui::epaint::Shadow {
        offset: [0, 8],
        blur: 24,
        spread: 0,
        color: if pal.is_light {
            egui::Color32::from_rgba_unmultiplied(112, 144, 176, 36)
        } else {
            egui::Color32::from_black_alpha(120)
        },
    };
    visuals.window_corner_radius = egui::CornerRadius::same(16);
    visuals.menu_corner_radius = egui::CornerRadius::same(14);

    let r = egui::CornerRadius::same(11);
    visuals.widgets.noninteractive.bg_fill = pal.surface;
    visuals.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0_f32, pal.border);
    visuals.widgets.noninteractive.fg_stroke = egui::Stroke::new(1.0_f32, pal.ink);
    visuals.widgets.noninteractive.corner_radius = r;

    visuals.widgets.inactive.bg_fill = if pal.is_light { pal.surface } else { pal.well };
    visuals.widgets.inactive.weak_bg_fill = pal.surface_2;
    visuals.widgets.inactive.bg_stroke = egui::Stroke::new(1.0_f32, pal.input_border);
    visuals.widgets.inactive.fg_stroke = egui::Stroke::new(1.0_f32, pal.ink);
    visuals.widgets.inactive.corner_radius = r;

    visuals.widgets.hovered.bg_fill = pal.surface_2;
    visuals.widgets.hovered.weak_bg_fill = pal.nav_pill;
    visuals.widgets.hovered.bg_stroke = egui::Stroke::new(1.1_f32, pal.accent);
    visuals.widgets.hovered.fg_stroke = egui::Stroke::new(1.0_f32, pal.ink);
    visuals.widgets.hovered.corner_radius = r;

    visuals.widgets.active.bg_fill = pal.accent;
    visuals.widgets.active.weak_bg_fill = pal.accent;
    visuals.widgets.active.bg_stroke = egui::Stroke::new(1.2_f32, pal.accent);
    visuals.widgets.active.fg_stroke = egui::Stroke::new(1.0_f32, pal.accent_ink);
    visuals.widgets.active.corner_radius = r;

    visuals.widgets.open.bg_fill = pal.surface;
    visuals.widgets.open.bg_stroke = egui::Stroke::new(1.2_f32, pal.accent);
    visuals.widgets.open.fg_stroke = egui::Stroke::new(1.0_f32, pal.ink);
    visuals.widgets.open.corner_radius = r;

    visuals.selection.bg_fill = with_alpha(pal.accent, 52);
    visuals.selection.stroke = egui::Stroke::new(1.2_f32, pal.accent);

    ctx.set_visuals(visuals);

    let mut style = (*ctx.style()).clone();
    style.spacing.button_padding = egui::vec2(12.0, 7.0);
    style.spacing.combo_height = 240.0;
    style.spacing.scroll = egui::style::ScrollStyle {
        bar_width: 5.5,
        handle_min_length: 28.0,
        bar_inner_margin: 4.0,
        bar_outer_margin: 2.0,
        floating: true,
        ..egui::style::ScrollStyle::thin()
    };
    ctx.set_style(style);
}

// =============================================================================
// Silky DPI-Aware Feathered Rounded Meshes & Shadows (Preserved from 1cdd303)
// =============================================================================

#[inline]
fn scale_premul_alpha(c: egui::Color32, factor: f32) -> egui::Color32 {
    let f = factor.clamp(0.0, 1.0);
    if f <= 0.0 || c.a() == 0 {
        return egui::Color32::TRANSPARENT;
    }
    let [r, g, b, a] = c.to_array();
    egui::Color32::from_rgba_premultiplied(
        (r as f32 * f).round().clamp(0.0, 255.0) as u8,
        (g as f32 * f).round().clamp(0.0, 255.0) as u8,
        (b as f32 * f).round().clamp(0.0, 255.0) as u8,
        (a as f32 * f).round().clamp(0.0, 255.0) as u8,
    )
}

#[inline]
fn premul_over(fg: egui::Color32, bg: egui::Color32) -> egui::Color32 {
    if fg.a() == 0 {
        return bg;
    }
    if fg.a() == 255 || bg.a() == 0 {
        return fg;
    }
    let [fr, fg_, fb, fa] = fg.to_array();
    let [br, bg_, bb, ba] = bg.to_array();
    let inv_a = 1.0 - (fa as f32 / 255.0);
    egui::Color32::from_rgba_premultiplied(
        (fr as f32 + br as f32 * inv_a).round().clamp(0.0, 255.0) as u8,
        (fg_ as f32 + bg_ as f32 * inv_a).round().clamp(0.0, 255.0) as u8,
        (fb as f32 + bb as f32 * inv_a).round().clamp(0.0, 255.0) as u8,
        (fa as f32 + ba as f32 * inv_a).round().clamp(0.0, 255.0) as u8,
    )
}

#[inline]
fn eval_rect_fill(
    rect: egui::Rect,
    pos: egui::Pos2,
    top: egui::Color32,
    bottom: egui::Color32,
    glow: Option<(egui::Pos2, f32, egui::Color32, f32)>,
) -> egui::Color32 {
    let inv_h = 1.0 / rect.height().max(1.0);
    let vy = ((pos.y - rect.min.y) * inv_h).clamp(0.0, 1.0);
    let base_c = lerp_color(top, bottom, vy);
    if let Some((g_pos, g_rad, g_col, g_strength)) = glow {
        let d = pos.distance(g_pos);
        let atten = (1.0 - (d / g_rad.max(1.0)).min(1.0)).powi(2) * g_strength;
        lerp_color(base_c, g_col, atten)
    } else {
        base_c
    }
}

fn build_rounded_perimeter(
    rect: egui::Rect,
    radius: f32,
    ppp: f32,
    subdivide_edges: bool,
) -> Vec<(egui::Pos2, egui::Vec2)> {
    let r = radius
        .min(rect.width() * 0.499)
        .min(rect.height() * 0.499)
        .max(0.0);
    let r_px = r * ppp.max(1.0);
    let arc_steps = if r <= 0.05 {
        0usize
    } else {
        ((r_px * 1.15).ceil() as usize).clamp(16, 36)
    };

    if arc_steps == 0 {
        let mut pts = Vec::with_capacity(if subdivide_edges { 24 } else { 4 });
        let corners = [
            (rect.min, egui::vec2(-0.70710677, -0.70710677), egui::vec2(0.0, -1.0)),
            (egui::pos2(rect.max.x, rect.min.y), egui::vec2(0.70710677, -0.70710677), egui::vec2(1.0, 0.0)),
            (rect.max, egui::vec2(0.70710677, 0.70710677), egui::vec2(0.0, 1.0)),
            (egui::pos2(rect.min.x, rect.max.y), egui::vec2(-0.70710677, 0.70710677), egui::vec2(-1.0, 0.0)),
        ];
        for i in 0..4 {
            let (p0, n0, edge_n) = corners[i];
            let (p1, _, _) = corners[(i + 1) % 4];
            pts.push((p0, n0));
            if subdivide_edges && p0.distance(p1) > 20.0 {
                for s in 1..6 {
                    let t = s as f32 / 6.0;
                    pts.push((p0.lerp(p1, t), edge_n));
                }
            }
        }
        return pts;
    }

    let flat_w = rect.width() - 2.0 * r;
    let flat_h = rect.height() - 2.0 * r;
    let skip_nw_first = flat_h <= 1e-3;
    let skip_ne_first = flat_w <= 1e-3;
    let skip_se_first = flat_h <= 1e-3;
    let skip_sw_first = flat_w <= 1e-3;

    let quads = [
        (
            egui::pos2(rect.min.x + r, rect.min.y + r),
            std::f32::consts::PI,
            1.5 * std::f32::consts::PI,
            skip_nw_first,
            egui::vec2(0.0, -1.0),
            egui::pos2(rect.min.x + r, rect.min.y),
            egui::pos2(rect.max.x - r, rect.min.y),
            flat_w,
        ),
        (
            egui::pos2(rect.max.x - r, rect.min.y + r),
            1.5 * std::f32::consts::PI,
            std::f32::consts::TAU,
            skip_ne_first,
            egui::vec2(1.0, 0.0),
            egui::pos2(rect.max.x, rect.min.y + r),
            egui::pos2(rect.max.x, rect.max.y - r),
            flat_h,
        ),
        (
            egui::pos2(rect.max.x - r, rect.max.y - r),
            0.0,
            0.5 * std::f32::consts::PI,
            skip_se_first,
            egui::vec2(0.0, 1.0),
            egui::pos2(rect.max.x - r, rect.max.y),
            egui::pos2(rect.min.x + r, rect.max.y),
            flat_w,
        ),
        (
            egui::pos2(rect.min.x + r, rect.max.y - r),
            0.5 * std::f32::consts::PI,
            std::f32::consts::PI,
            skip_sw_first,
            egui::vec2(-1.0, 0.0),
            egui::pos2(rect.min.x, rect.max.y - r),
            egui::pos2(rect.min.x, rect.min.y + r),
            flat_h,
        ),
    ];

    let mut pts = Vec::with_capacity(arc_steps * 4 + 28);
    for (center, a0, a1, skip_first, edge_n, edge_p0, edge_p1, edge_len) in quads {
        let start_k = if skip_first { 1 } else { 0 };
        for k in start_k..=arc_steps {
            let t = k as f32 / arc_steps as f32;
            let a = a0 + (a1 - a0) * t;
            let n = egui::vec2(a.cos(), a.sin());
            pts.push((center + n * r, n));
        }
        if subdivide_edges && edge_len > 20.0 {
            let segs = ((edge_len / 48.0).ceil() as usize).clamp(2, 6);
            for s in 1..segs {
                let t = s as f32 / segs as f32;
                pts.push((edge_p0.lerp(edge_p1, t), edge_n));
            }
        }
    }
    pts
}

#[inline]
fn push_quad_strip(mesh: &mut egui::epaint::Mesh, ring_a: u32, ring_b: u32, n: u32) {
    for i in 0..n {
        let next = (i + 1) % n;
        let a0 = ring_a + i;
        let a1 = ring_a + next;
        let b0 = ring_b + i;
        let b1 = ring_b + next;
        mesh.indices.extend_from_slice(&[a0, a1, b1, a0, b1, b0]);
    }
}

/// Unified DPI-aware high-segment feathered rounded-rectangle mesh builder (`16..=36` segments + `1.0/ppp` AA).
pub fn smooth_rounded_mesh(
    rect: egui::Rect,
    radius: f32,
    top: egui::Color32,
    bottom: egui::Color32,
    glow: Option<(egui::Pos2, f32, egui::Color32, f32)>,
    stroke: Option<(f32, egui::Color32)>,
    ppp: f32,
) -> egui::epaint::Mesh {
    use egui::emath::GuiRounding as _;
    let mut mesh = egui::epaint::Mesh::default();
    let ppp = ppp.max(1.0);
    let rect = rect.round_to_pixels(ppp);
    if rect.width() < 0.5 || rect.height() < 0.5 {
        return mesh;
    }

    let r = radius
        .min(rect.width() * 0.499)
        .min(rect.height() * 0.499)
        .max(0.0);
    let stroke_opt = stroke.filter(|&(w, c)| w > 0.0 && c.a() > 0);
    let has_fill = top.a() > 0 || bottom.a() > 0 || glow.is_some();

    if r <= 0.05 && stroke_opt.is_none() {
        if !has_fill {
            return mesh;
        }
        let rows = if glow.is_some() { 8usize } else { 1usize };
        let cols = if glow.is_some() { 8usize } else { 1usize };
        let stride = cols + 1;
        for ry in 0..=rows {
            let fy = ry as f32 / rows as f32;
            let y = rect.min.y + rect.height() * fy;
            for cx in 0..=cols {
                let fx = cx as f32 / cols as f32;
                let x = rect.min.x + rect.width() * fx;
                let pos = egui::pos2(x, y);
                mesh.vertices.push(egui::epaint::Vertex {
                    pos,
                    uv: egui::epaint::WHITE_UV,
                    color: eval_rect_fill(rect, pos, top, bottom, glow),
                });
            }
        }
        for ry in 0..rows {
            let a = (ry * stride) as u32;
            let b = ((ry + 1) * stride) as u32;
            for c in 0..cols as u32 {
                mesh.indices
                    .extend_from_slice(&[a + c, a + c + 1, b + c + 1, a + c, b + c + 1, b + c]);
            }
        }
        return mesh;
    }

    if !has_fill && stroke_opt.is_none() {
        return mesh;
    }

    let feather = 1.0 / ppp;
    let perim = build_rounded_perimeter(rect, r, ppp, glow.is_some());
    let n = perim.len();
    if n < 3 {
        return mesh;
    }
    let n_u32 = n as u32;

    let max_in = (rect.width().min(rect.height()) * 0.45).min(if r > 0.05 { r * 0.92 } else { 1.0 });
    let offset_pos = |pos: egui::Pos2, normal: egui::Vec2, d: f32| -> egui::Pos2 {
        let clamped_d = if d < 0.0 { d.max(-max_in) } else { d };
        pos + normal * clamped_d
    };

    let fill_ring_idx: Option<u32>;

    if let Some((raw_sw, sc)) = stroke_opt {
        let sw = raw_sw.min(max_in.max(0.25));
        let outer_edge_idx = mesh.vertices.len() as u32;
        for &(pos, normal) in &perim {
            mesh.vertices.push(egui::epaint::Vertex {
                pos: offset_pos(pos, normal, 0.5 * feather),
                uv: egui::epaint::WHITE_UV,
                color: egui::Color32::TRANSPARENT,
            });
        }

        if sw >= feather {
            let outer_ridge_idx = mesh.vertices.len() as u32;
            for &(pos, normal) in &perim {
                let p_or = offset_pos(pos, normal, -0.5 * feather);
                let bg = if has_fill {
                    eval_rect_fill(rect, p_or, top, bottom, glow)
                } else {
                    egui::Color32::TRANSPARENT
                };
                mesh.vertices.push(egui::epaint::Vertex {
                    pos: p_or,
                    uv: egui::epaint::WHITE_UV,
                    color: premul_over(sc, bg),
                });
            }
            push_quad_strip(&mut mesh, outer_edge_idx, outer_ridge_idx, n_u32);

            let prev_ridge_idx = if (sw - feather).abs() > 1e-3 {
                let inner_ridge_idx = mesh.vertices.len() as u32;
                let d_ir = -sw + 0.5 * feather;
                for &(pos, normal) in &perim {
                    let p_ir = offset_pos(pos, normal, d_ir);
                    let bg = if has_fill {
                        eval_rect_fill(rect, p_ir, top, bottom, glow)
                    } else {
                        egui::Color32::TRANSPARENT
                    };
                    mesh.vertices.push(egui::epaint::Vertex {
                        pos: p_ir,
                        uv: egui::epaint::WHITE_UV,
                        color: premul_over(sc, bg),
                    });
                }
                push_quad_strip(&mut mesh, outer_ridge_idx, inner_ridge_idx, n_u32);
                inner_ridge_idx
            } else {
                outer_ridge_idx
            };

            let inner_edge_idx = mesh.vertices.len() as u32;
            let d_ie = -sw - 0.5 * feather;
            for &(pos, normal) in &perim {
                let p_ie = offset_pos(pos, normal, d_ie);
                let col = if has_fill {
                    eval_rect_fill(rect, p_ie, top, bottom, glow)
                } else {
                    egui::Color32::TRANSPARENT
                };
                mesh.vertices.push(egui::epaint::Vertex {
                    pos: p_ie,
                    uv: egui::epaint::WHITE_UV,
                    color: col,
                });
            }
            push_quad_strip(&mut mesh, prev_ridge_idx, inner_edge_idx, n_u32);
            fill_ring_idx = if has_fill { Some(inner_edge_idx) } else { None };
        } else {
            let opacity = (sw / feather).clamp(0.0, 1.0);
            let adj_sc = scale_premul_alpha(sc, opacity);
            let ridge_idx = mesh.vertices.len() as u32;
            for &(pos, normal) in &perim {
                let p_r = offset_pos(pos, normal, -0.5 * feather);
                let bg = if has_fill {
                    eval_rect_fill(rect, p_r, top, bottom, glow)
                } else {
                    egui::Color32::TRANSPARENT
                };
                mesh.vertices.push(egui::epaint::Vertex {
                    pos: p_r,
                    uv: egui::epaint::WHITE_UV,
                    color: premul_over(adj_sc, bg),
                });
            }
            push_quad_strip(&mut mesh, outer_edge_idx, ridge_idx, n_u32);

            let inner_edge_idx = mesh.vertices.len() as u32;
            for &(pos, normal) in &perim {
                let p_ie = offset_pos(pos, normal, -1.5 * feather);
                let col = if has_fill {
                    eval_rect_fill(rect, p_ie, top, bottom, glow)
                } else {
                    egui::Color32::TRANSPARENT
                };
                mesh.vertices.push(egui::epaint::Vertex {
                    pos: p_ie,
                    uv: egui::epaint::WHITE_UV,
                    color: col,
                });
            }
            push_quad_strip(&mut mesh, ridge_idx, inner_edge_idx, n_u32);
            fill_ring_idx = if has_fill { Some(inner_edge_idx) } else { None };
        }
    } else {
        let inner_idx = mesh.vertices.len() as u32;
        for &(pos, normal) in &perim {
            let p_in = offset_pos(pos, normal, -0.5 * feather);
            mesh.vertices.push(egui::epaint::Vertex {
                pos: p_in,
                uv: egui::epaint::WHITE_UV,
                color: eval_rect_fill(rect, p_in, top, bottom, glow),
            });
        }
        let outer_idx = mesh.vertices.len() as u32;
        for &(pos, normal) in &perim {
            mesh.vertices.push(egui::epaint::Vertex {
                pos: offset_pos(pos, normal, 0.5 * feather),
                uv: egui::epaint::WHITE_UV,
                color: egui::Color32::TRANSPARENT,
            });
        }
        push_quad_strip(&mut mesh, inner_idx, outer_idx, n_u32);
        fill_ring_idx = Some(inner_idx);
    }

    if let Some(outer_fill_ring) = fill_ring_idx {
        let center = rect.center();
        if glow.is_some() {
            let t_stops = [0.32_f32, 0.64_f32, 0.86_f32];
            let mut prev_ring = outer_fill_ring;
            let outer_positions: Vec<egui::Pos2> = (0..n)
                .map(|i| mesh.vertices[outer_fill_ring as usize + i].pos)
                .collect();
            for &t in t_stops.iter().rev() {
                let ring_idx = mesh.vertices.len() as u32;
                for &op in &outer_positions {
                    let p_r = center.lerp(op, t);
                    mesh.vertices.push(egui::epaint::Vertex {
                        pos: p_r,
                        uv: egui::epaint::WHITE_UV,
                        color: eval_rect_fill(rect, p_r, top, bottom, glow),
                    });
                }
                push_quad_strip(&mut mesh, ring_idx, prev_ring, n_u32);
                prev_ring = ring_idx;
            }
            let hub_idx = mesh.vertices.len() as u32;
            mesh.vertices.push(egui::epaint::Vertex {
                pos: center,
                uv: egui::epaint::WHITE_UV,
                color: eval_rect_fill(rect, center, top, bottom, glow),
            });
            for i in 0..n_u32 {
                let next = (i + 1) % n_u32;
                mesh.indices
                    .extend_from_slice(&[hub_idx, prev_ring + i, prev_ring + next]);
            }
        } else {
            let hub_idx = mesh.vertices.len() as u32;
            mesh.vertices.push(egui::epaint::Vertex {
                pos: center,
                uv: egui::epaint::WHITE_UV,
                color: eval_rect_fill(rect, center, top, bottom, None),
            });
            for i in 0..n_u32 {
                let next = (i + 1) % n_u32;
                mesh.indices
                    .extend_from_slice(&[hub_idx, outer_fill_ring + i, outer_fill_ring + next]);
            }
        }
    }

    mesh
}

pub fn smooth_shadow_mesh(
    rect: egui::Rect,
    radius: f32,
    blur: f32,
    color: egui::Color32,
    ppp: f32,
) -> egui::epaint::Mesh {
    let mut mesh = egui::epaint::Mesh::default();
    if rect.width() < 1.0 || rect.height() < 1.0 || color.a() == 0 || blur <= 0.1 {
        return mesh;
    }
    let ppp = ppp.max(1.0);
    let r = radius
        .min(rect.width() * 0.49)
        .min(rect.height() * 0.49)
        .max(0.0);

    let stops: [(f32, f32); 4] = [
        (0.0, 1.0),
        (blur * 0.28, 0.58),
        (blur * 0.62, 0.20),
        (blur, 0.0),
    ];

    let outer_r = r + blur;
    let r_px = outer_r * ppp;
    let arc_steps = ((r_px * 0.95).ceil() as usize).clamp(14, 28);

    let mut ring_starts: Vec<u32> = Vec::with_capacity(stops.len());
    let mut perim_len = 0u32;

    for (si, &(exp, alpha_f)) in stops.iter().enumerate() {
        let er = rect.expand(exp);
        let cr = r + exp;
        let pts = build_rounded_perimeter_fixed(er, cr, arc_steps);
        if si == 0 {
            perim_len = pts.len() as u32;
        }
        let c_ring = scale_premul_alpha(color, alpha_f);
        let start = mesh.vertices.len() as u32;
        ring_starts.push(start);
        for p in pts {
            mesh.vertices.push(egui::epaint::Vertex {
                pos: p,
                uv: egui::epaint::WHITE_UV,
                color: c_ring,
            });
        }
    }

    if perim_len < 3 {
        mesh.vertices.clear();
        return mesh;
    }

    let hub_idx = mesh.vertices.len() as u32;
    mesh.vertices.push(egui::epaint::Vertex {
        pos: rect.center(),
        uv: egui::epaint::WHITE_UV,
        color,
    });
    let r0 = ring_starts[0];
    for i in 0..perim_len {
        let next = (i + 1) % perim_len;
        mesh.indices.extend_from_slice(&[hub_idx, r0 + i, r0 + next]);
    }
    for k in 0..ring_starts.len() - 1 {
        push_quad_strip(&mut mesh, ring_starts[k], ring_starts[k + 1], perim_len);
    }

    mesh
}

fn build_rounded_perimeter_fixed(rect: egui::Rect, radius: f32, arc_steps: usize) -> Vec<egui::Pos2> {
    let r = radius
        .min(rect.width() * 0.499)
        .min(rect.height() * 0.499)
        .max(0.0);
    let quads = [
        (egui::pos2(rect.min.x + r, rect.min.y + r), std::f32::consts::PI, 1.5 * std::f32::consts::PI),
        (egui::pos2(rect.max.x - r, rect.min.y + r), 1.5 * std::f32::consts::PI, std::f32::consts::TAU),
        (egui::pos2(rect.max.x - r, rect.max.y - r), 0.0, 0.5 * std::f32::consts::PI),
        (egui::pos2(rect.min.x + r, rect.max.y - r), 0.5 * std::f32::consts::PI, std::f32::consts::PI),
    ];
    let mut pts = Vec::with_capacity((arc_steps + 1) * 4);
    for (center, a0, a1) in quads {
        for k in 0..=arc_steps {
            let t = k as f32 / arc_steps as f32;
            let a = a0 + (a1 - a0) * t;
            pts.push(center + egui::vec2(a.cos(), a.sin()) * r);
        }
    }
    pts
}

#[inline]
pub fn paint_smooth_rect(
    p: &egui::Painter,
    rect: egui::Rect,
    radius: f32,
    fill: egui::Color32,
    stroke: Option<(f32, egui::Color32)>,
) {
    let mesh = smooth_rounded_mesh(rect, radius, fill, fill, None, stroke, p.pixels_per_point());
    if !mesh.is_empty() {
        p.add(egui::Shape::mesh(mesh));
    }
}

#[inline]
pub fn paint_smooth_gradient_rect(
    p: &egui::Painter,
    rect: egui::Rect,
    radius: f32,
    top: egui::Color32,
    bottom: egui::Color32,
    glow: Option<(egui::Pos2, f32, egui::Color32, f32)>,
    stroke: Option<(f32, egui::Color32)>,
) {
    let mesh = smooth_rounded_mesh(
        rect,
        radius,
        top,
        bottom,
        glow,
        stroke,
        p.pixels_per_point(),
    );
    if !mesh.is_empty() {
        p.add(egui::Shape::mesh(mesh));
    }
}

#[inline]
pub fn paint_smooth_shadow(
    p: &egui::Painter,
    rect: egui::Rect,
    radius: f32,
    blur: f32,
    color: egui::Color32,
) {
    let mesh = smooth_shadow_mesh(rect, radius, blur, color, p.pixels_per_point());
    if !mesh.is_empty() {
        p.add(egui::Shape::mesh(mesh));
    }
}

/// Paints the calm, airy BankDash canvas background (pure alabaster `#F5F7FA` on Light,
/// calm refined matte canvas on Dark — zero muddy gradients or neon corner blobs).
pub fn paint_bankdash_backdrop(painter: &egui::Painter, rect: egui::Rect, pal: &ThemePalette) {
    painter.rect_filled(rect, 0.0, pal.bg);
}

// =============================================================================
// BankDash Surface Primitives: Cards, Royal-Blue Hero, Section Headings, Medallions
// =============================================================================

/// Clean editorial BankDash section title placed directly on the `#F5F7FA` canvas ABOVE cards.
pub fn section_title(ui: &mut egui::Ui, title: &str, pal: &ThemePalette) {
    ui.label(text_bold(title, 16.5, pal.ink));
}

/// Pure white (`#FFFFFF` on Light, calm matte surface on Dark) BankDash card with
/// smooth `22px` corners, whisper-soft shadow (`rgba(112, 144, 176, 0.08)`), and clean `1px` hairline.
pub fn bankdash_card<R>(
    ui: &mut egui::Ui,
    id_salt: &str,
    pal: &ThemePalette,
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
    let hover_t = ui.ctx().animate_bool_with_time(id, hovered, 0.16);
    let ppp = ui.ctx().pixels_per_point();
    let radius = 22.0;

    let sh_col = if pal.is_light {
        egui::Color32::from_rgba_unmultiplied(112, 144, 176, (20.0 + hover_t * 10.0) as u8)
    } else {
        egui::Color32::from_black_alpha((54.0 + hover_t * 18.0) as u8)
    };
    let bd_col = if pal.is_light {
        lerp_color(pal.border, egui::Color32::from_rgb(208, 222, 238), hover_t * 0.65)
    } else {
        lerp_color(pal.border, lighten(pal.border, 0.16), hover_t * 0.6)
    };

    let shapes = vec![
        egui::Shape::mesh(smooth_shadow_mesh(
            rect.translate(egui::vec2(0.0, 5.0 + hover_t * 1.5)),
            radius,
            13.0 + hover_t * 3.0,
            sh_col,
            ppp,
        )),
        egui::Shape::mesh(smooth_rounded_mesh(
            rect,
            radius,
            pal.surface_top,
            pal.surface,
            None,
            Some((1.0, bd_col)),
            ppp,
        )),
    ];
    ui.painter().set(bg_idx, egui::Shape::Vec(shapes));
    inner
}

/// The 1 signature BankDash Royal-Blue Gradient Hero Card (`#4C49ED -> #1814F3` on Light,
/// deep cobalt/accent gradient on Dark) with refined translucent decorative rings.
pub fn bankdash_hero_card<R>(
    ui: &mut egui::Ui,
    id_salt: &str,
    pal: &ThemePalette,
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
    let hover_t = ui.ctx().animate_bool_with_time(id, hovered, 0.16);
    let ppp = ui.ctx().pixels_per_point();
    let radius = 22.0;

    let (top_c, bot_c, glow_c, sh_col) = if pal.is_light {
        (
            egui::Color32::from_rgb(76, 73, 237),   // #4C49ED
            egui::Color32::from_rgb(24, 20, 243),   // #1814F3
            egui::Color32::from_rgb(83, 155, 255),  // #539BFF
            egui::Color32::from_rgba_unmultiplied(24, 20, 243, (46.0 + hover_t * 16.0) as u8),
        )
    } else {
        (
            lerp_color(pal.accent, egui::Color32::from_rgb(45, 58, 128), 0.32),
            darken(pal.accent_2, 0.34),
            lighten(pal.accent, 0.22),
            egui::Color32::from_black_alpha((75.0 + hover_t * 20.0) as u8),
        )
    };

    let mut shapes = vec![
        egui::Shape::mesh(smooth_shadow_mesh(
            rect.translate(egui::vec2(0.0, 7.0 + hover_t * 1.5)),
            radius,
            16.0 + hover_t * 3.0,
            sh_col,
            ppp,
        )),
        egui::Shape::mesh(smooth_rounded_mesh(
            rect,
            radius,
            top_c,
            bot_c,
            Some((
                egui::pos2(rect.max.x - rect.width() * 0.20, rect.min.y + rect.height() * 0.18),
                rect.width() * 0.68,
                glow_c,
                0.34,
            )),
            Some((1.0, egui::Color32::from_rgba_unmultiplied(255, 255, 255, 28))),
            ppp,
        )),
    ];
    // Iconic subtle BankDash credit-card overlapping circles (painted BEHIND foreground text, strictly inside bounds)
    let emblem_y = rect.center().y + 2.0;
    shapes.push(egui::Shape::circle_filled(
        egui::pos2(rect.max.x - 62.0, emblem_y),
        22.0,
        egui::Color32::from_rgba_unmultiplied(255, 255, 255, 22),
    ));
    shapes.push(egui::Shape::circle_filled(
        egui::pos2(rect.max.x - 40.0, emblem_y),
        22.0,
        egui::Color32::from_rgba_unmultiplied(255, 255, 255, 16),
    ));
    ui.painter().set(bg_idx, egui::Shape::Vec(shapes));
    inner
}

/// Paints a signature BankDash pastel circular icon medallion (`diameter`: typically 30, 40, or 46px).
pub fn paint_medallion(
    p: &egui::Painter,
    center: egui::Pos2,
    diameter: f32,
    icon: Icon,
    tone: MedallionTone,
    pal: &ThemePalette,
) {
    let (bg, fg) = tone.colors(pal);
    let r = egui::Rect::from_center_size(center, egui::vec2(diameter, diameter));
    paint_smooth_rect(p, r, diameter * 0.5, bg, None);
    paint_icon(p, center, diameter * 0.44, icon, fg);
}

// =============================================================================
// Custom Crisp Vector Iconography
// =============================================================================

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    Home,
    Signal,
    Palette,
    Grid4,
    Cpu,
    Usb,
    Wifi,
    Globe,
    Android,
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
    Sun,
    Moon,
}

pub fn paint_icon(
    p: &egui::Painter,
    c: egui::Pos2,
    size: f32,
    icon: Icon,
    color: egui::Color32,
) {
    let r = size * 0.5;
    let sw = (size * 0.115).clamp(1.35, 2.0);
    let st = egui::Stroke::new(sw, color);

    match icon {
        Icon::Home => {
            let roof = vec![
                egui::pos2(c.x - r * 0.86, c.y - r * 0.05),
                egui::pos2(c.x, c.y - r * 0.84),
                egui::pos2(c.x + r * 0.86, c.y - r * 0.05),
            ];
            p.add(egui::Shape::line(roof, st));
            let body = vec![
                egui::pos2(c.x - r * 0.62, c.y - r * 0.14),
                egui::pos2(c.x - r * 0.62, c.y + r * 0.78),
                egui::pos2(c.x + r * 0.62, c.y + r * 0.78),
                egui::pos2(c.x + r * 0.62, c.y - r * 0.14),
            ];
            p.add(egui::Shape::line(body, st));
            p.line_segment(
                [egui::pos2(c.x, c.y + r * 0.78), egui::pos2(c.x, c.y + r * 0.24)],
                st,
            );
        }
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
            let g = r * 0.20;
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
                egui::Rect::from_center_size(c, egui::vec2(r * 1.12, r * 1.12)),
                1.8,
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
            let tip = pts[0];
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
            p.line_segment([egui::pos2(c.x - r * 0.66, c.y + r * 0.46), egui::pos2(c.x + r * 0.66, c.y + r * 0.46)], st);
            p.line_segment([egui::pos2(c.x, c.y - r * 0.64), egui::pos2(c.x, c.y + r * 0.14)], st);
            p.line_segment([egui::pos2(c.x - r * 0.34, c.y - r * 0.16), egui::pos2(c.x, c.y + r * 0.16)], st);
            p.line_segment([egui::pos2(c.x + r * 0.34, c.y - r * 0.16), egui::pos2(c.x, c.y + r * 0.16)], st);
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
        Icon::Sun => {
            p.circle_stroke(c, r * 0.42, st);
            for i in 0..8 {
                let a = (i as f32 / 8.0) * std::f32::consts::TAU;
                let p0 = egui::pos2(c.x + a.cos() * r * 0.65, c.y + a.sin() * r * 0.65);
                let p1 = egui::pos2(c.x + a.cos() * r * 0.92, c.y + a.sin() * r * 0.92);
                p.line_segment([p0, p1], st);
            }
        }
        Icon::Moon => {
            // Crisp closed crescent moon facing top-right (Lucide-style exact circle intersection)
            let ro = r * 0.82;
            let ri = ro * 0.78;
            let ci = egui::pos2(c.x + ro * 0.42, c.y - ro * 0.42);
            let a_start = 0.108_f32;
            let a_end = std::f32::consts::TAU - 1.678_f32;
            let mut pts = Vec::with_capacity(28);
            for i in 0..=16 {
                let a = a_start + (a_end - a_start) * (i as f32 / 16.0);
                pts.push(egui::pos2(c.x + a.cos() * ro, c.y + a.sin() * ro));
            }
            let p_top = pts[16];
            let p_right = pts[0];
            let mut ai0 = (p_top.y - ci.y).atan2(p_top.x - ci.x);
            let mut ai1 = (p_right.y - ci.y).atan2(p_right.x - ci.x);
            if ai0 < 0.0 {
                ai0 += std::f32::consts::TAU;
            }
            if ai1 < 0.0 {
                ai1 += std::f32::consts::TAU;
            }
            // Sweep inner arc counterclockwise from p_top back down to p_right
            let delta = ai1 - ai0;
            let sweep = if delta > 0.0 { delta - std::f32::consts::TAU } else { delta };
            for i in 1..=10 {
                let a = ai0 + sweep * (i as f32 / 10.0);
                pts.push(egui::pos2(ci.x + a.cos() * ri, ci.y + a.sin() * ri));
            }
            p.add(egui::Shape::closed_line(pts, st));
        }
    }
}

// =============================================================================
// BankDash Interactive Components
// =============================================================================

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum BtnKind {
    Primary,
    HeroLight,
    HeroAmber,
    Secondary,
    Teal,
    DangerSoft,
    AmberSoft,
    Ghost,
}

/// Clean flat-modern BankDash button (`12-14px` smooth radius, zero gaming bevels).
pub fn bankdash_btn(
    ui: &mut egui::Ui,
    id_salt: &str,
    icon: Option<Icon>,
    label: &str,
    kind: BtnKind,
    min_size: egui::Vec2,
    pal: &ThemePalette,
) -> egui::Response {
    let font = font_semibold(if min_size.y >= 38.0 { 13.0 } else { 12.0 });
    let galley = ui.fonts(|f| f.layout_no_wrap(label.to_string(), font.clone(), pal.ink));
    let icon_w = if icon.is_some() { 18.0 } else { 0.0 };
    let pad_x = if min_size.y >= 38.0 { 18.0 } else { 13.0 };
    let desired_w = (galley.size().x + icon_w + pad_x * 2.0).max(min_size.x);
    let desired_h = min_size.y.max(30.0);

    let (rect, resp) = ui.allocate_exact_size(egui::vec2(desired_w, desired_h), egui::Sense::click());
    let id = ui.make_persistent_id(id_salt);
    let hover_t = ui.ctx().animate_bool_with_time(id.with("h"), resp.hovered(), 0.13);
    let press_t = ui.ctx().animate_bool_with_time(id.with("p"), resp.is_pointer_button_down_on(), 0.06);

    let draw_r = rect.translate(egui::vec2(0.0, press_t * 0.8));
    let radius = (desired_h * 0.36).clamp(10.0, 14.0);
    let p = ui.painter();

    let (fill_c, border_opt, fg_c, shadow_opt) = match kind {
        BtnKind::Primary => {
            let base = pal.accent;
            let hover_col = if pal.is_light { pal.accent_2 } else { lighten(pal.accent, 0.12) };
            let fill = lerp_color(base, hover_col, hover_t);
            let sh = if pal.is_light {
                Some(egui::Color32::from_rgba_unmultiplied(45, 96, 255, (28.0 + hover_t * 28.0) as u8))
            } else {
                Some(with_alpha(pal.accent, (22.0 + hover_t * 26.0) as u8))
            };
            (fill, None, pal.accent_ink, sh)
        }
        BtnKind::HeroLight => {
            let fill = egui::Color32::from_rgba_unmultiplied(255, 255, 255, (44.0 + hover_t * 32.0) as u8);
            let bd = egui::Color32::from_rgba_unmultiplied(255, 255, 255, (108.0 + hover_t * 50.0) as u8);
            (fill, Some((1.0_f32, bd)), egui::Color32::WHITE, None)
        }
        BtnKind::HeroAmber => {
            let fill = lerp_color(
                egui::Color32::from_rgb(255, 245, 217),
                egui::Color32::from_rgb(255, 224, 138),
                hover_t,
            );
            let fg = egui::Color32::from_rgb(52, 60, 106);
            (fill, None, fg, None)
        }
        BtnKind::Teal => {
            let fill = lerp_color(pal.teal, lighten(pal.teal, 0.10), hover_t);
            let fg = if pal.is_light { egui::Color32::WHITE } else { egui::Color32::from_rgb(7, 30, 28) };
            (fill, None, fg, Some(with_alpha(pal.teal, (24.0 + hover_t * 24.0) as u8)))
        }
        BtnKind::DangerSoft => {
            let soft_bg = if pal.is_light {
                egui::Color32::from_rgb(255, 232, 237)
            } else {
                lerp_color(pal.surface_2, pal.danger, 0.16)
            };
            let fill = lerp_color(soft_bg, pal.danger, hover_t);
            let fg = lerp_color(pal.danger, egui::Color32::WHITE, hover_t);
            (fill, None, fg, None)
        }
        BtnKind::AmberSoft => {
            let soft_bg = if pal.is_light {
                egui::Color32::from_rgb(255, 245, 217)
            } else {
                lerp_color(pal.surface_2, pal.warn, 0.22)
            };
            let fill = lerp_color(soft_bg, pal.warn, hover_t * 0.85);
            let fg = if pal.is_light {
                lerp_color(egui::Color32::from_rgb(168, 102, 0), egui::Color32::from_rgb(28, 22, 10), hover_t)
            } else {
                lerp_color(pal.warn, egui::Color32::from_rgb(18, 16, 12), hover_t)
            };
            (fill, None, fg, None)
        }
        BtnKind::Secondary => {
            let fill = lerp_color(pal.surface_2, pal.nav_pill, hover_t);
            let bd = lerp_color(pal.input_border, with_alpha(pal.accent, 145), hover_t * 0.7);
            let fg = lerp_color(pal.ink, pal.accent, hover_t * 0.75);
            (fill, Some((1.0_f32, bd)), fg, None)
        }
        BtnKind::Ghost => {
            let fill = with_alpha(pal.surface_2, (hover_t * 230.0) as u8);
            let fg = lerp_color(pal.ink_2, pal.accent, hover_t);
            (fill, None, fg, None)
        }
    };

    if let Some(sh) = shadow_opt {
        paint_smooth_shadow(p, draw_r.translate(egui::vec2(0.0, 2.5)), radius, 6.0, sh);
    }
    if kind != BtnKind::Ghost || hover_t > 0.02 {
        paint_smooth_rect(p, draw_r, radius, fill_c, border_opt);
    }

    let content_w = galley.size().x + if icon.is_some() { 18.0 } else { 0.0 };
    let start_x = draw_r.center().x - content_w * 0.5;
    if let Some(ic) = icon {
        paint_icon(p, egui::pos2(start_x + 6.5, draw_r.center().y), 13.5, ic, fg_c);
    }
    let text_x = if icon.is_some() { start_x + 18.0 } else { start_x };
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

/// Signature BankDash `38x38px` circular `#F5F7FA` header utility icon button.
#[allow(clippy::too_many_arguments)]
pub fn circle_icon_btn(
    ui: &mut egui::Ui,
    id_salt: &str,
    icon: Icon,
    icon_color: egui::Color32,
    hover_bg: egui::Color32,
    hover_icon_color: egui::Color32,
    tooltip: &str,
    pal: &ThemePalette,
) -> egui::Response {
    let sz = 38.0;
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(sz, sz), egui::Sense::click());
    let id = ui.make_persistent_id(id_salt);
    let h_t = ui.ctx().animate_bool_with_time(id, resp.hovered(), 0.13);
    let p = ui.painter();

    let bg = lerp_color(pal.surface_2, hover_bg, h_t);
    let fg = lerp_color(icon_color, hover_icon_color, h_t);
    paint_smooth_rect(p, rect, sz * 0.5, bg, None);
    paint_icon(p, rect.center(), 16.0, icon, fg);

    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp.on_hover_text(tooltip)
}

/// Authentic BankDash Teal (`#16DBCC`) pill toggle switch.
pub fn bankdash_toggle(
    ui: &mut egui::Ui,
    id_salt: &str,
    value: &mut bool,
    label: &str,
    sublabel: Option<&str>,
    pal: &ThemePalette,
) -> bool {
    let row_h = if sublabel.is_some() { 38.0 } else { 29.0 };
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
        paint_smooth_rect(p, rect, 10.0, with_alpha(pal.surface_2, (h * 150.0) as u8), None);
    }

    let track_w = 40.0;
    let track_h = 22.0;
    let track = egui::Rect::from_center_size(
        egui::pos2(rect.max.x - track_w * 0.5 - 4.0, rect.center().y),
        egui::vec2(track_w, track_h),
    );
    let off_bg = if pal.is_light {
        egui::Color32::from_rgb(223, 234, 242) // #DFEAF2
    } else {
        pal.input_border
    };
    let track_col = lerp_color(off_bg, pal.teal, t);
    paint_smooth_rect(p, track, track_h * 0.5, track_col, None);

    let knob_r = 8.0;
    let kx = egui::lerp((track.min.x + knob_r + 3.0)..=(track.max.x - knob_r - 3.0), t);
    let kc = egui::pos2(kx, track.center().y);
    p.circle_filled(egui::pos2(kc.x, kc.y + 1.0), knob_r, egui::Color32::from_black_alpha(28));
    p.circle_filled(kc, knob_r, egui::Color32::WHITE);

    let text_x = rect.min.x + 4.0;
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
            egui::FontId::proportional(12.2),
            pal.ink,
        );
    }

    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    changed
}

/// BankDash Settings-style horizontal underline tabs with smoothly gliding `#1814F3` indicator.
pub fn bankdash_underline_tabs<T: Copy + PartialEq>(
    ui: &mut egui::Ui,
    id_salt: &str,
    items: &[(T, &str, Option<Icon>)],
    current: &mut T,
    pal: &ThemePalette,
) -> bool {
    if items.is_empty() {
        return false;
    }
    let total_w = ui.available_width();
    let tab_h = 34.0;
    let (bar_rect, _) = ui.allocate_exact_size(egui::vec2(total_w, tab_h), egui::Sense::hover());
    let p = ui.painter();

    // Whisper-clean full-width bottom hairline
    p.line_segment(
        [
            egui::pos2(bar_rect.min.x, bar_rect.max.y - 0.5),
            egui::pos2(bar_rect.max.x, bar_rect.max.y - 0.5),
        ],
        egui::Stroke::new(1.0_f32, pal.border),
    );

    // Measure tab widths cleanly
    let font = font_semibold(12.8);
    let mut tab_rects: Vec<egui::Rect> = Vec::with_capacity(items.len());
    let mut cursor_x = bar_rect.min.x;
    for &(_, lbl, icon) in items {
        let g = ui.fonts(|f| f.layout_no_wrap(lbl.to_string(), font.clone(), pal.ink));
        let w = g.size().x + if icon.is_some() { 22.0 } else { 0.0 } + 24.0;
        tab_rects.push(egui::Rect::from_min_size(
            egui::pos2(cursor_x, bar_rect.min.y),
            egui::vec2(w, tab_h),
        ));
        cursor_x += w + 8.0;
    }

    let active_idx = items.iter().position(|(v, _, _)| *v == *current).unwrap_or(0);
    let target_r = tab_rects[active_idx];
    let id = ui.make_persistent_id(id_salt);
    let anim_x = ui.ctx().animate_value_with_time(id.with("ux"), target_r.min.x, 0.17);
    let anim_w = ui.ctx().animate_value_with_time(id.with("uw"), target_r.width(), 0.17);

    // Gliding 3px rounded Royal Cobalt underline bar
    let ul_r = egui::Rect::from_min_size(
        egui::pos2(anim_x + 4.0, bar_rect.max.y - 3.0),
        egui::vec2((anim_w - 8.0).max(16.0), 3.0),
    );
    paint_smooth_rect(p, ul_r, 1.5, pal.accent, None);

    let mut changed = false;
    for (i, &(val, lbl, icon)) in items.iter().enumerate() {
        let tr = tab_rects[i];
        let resp = ui.interact(tr, id.with(i), egui::Sense::click());
        if resp.clicked() && *current != val {
            *current = val;
            changed = true;
        }
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        let active = *current == val;
        let fg = if active {
            pal.accent
        } else if resp.hovered() {
            pal.ink
        } else {
            pal.ink_2
        };

        let g = ui.fonts(|f| f.layout_no_wrap(lbl.to_string(), font.clone(), fg));
        let cw = g.size().x + if icon.is_some() { 18.0 } else { 0.0 };
        let sx = tr.center().x - cw * 0.5;
        if let Some(ic) = icon {
            paint_icon(p, egui::pos2(sx + 6.0, tr.center().y - 1.0), 13.0, ic, fg);
        }
        p.galley(
            egui::pos2(if icon.is_some() { sx + 18.0 } else { sx }, tr.center().y - g.size().y * 0.5 - 1.0),
            g,
            fg,
        );
    }

    changed
}

/// Clean BankDash pill switcher (soft `#F5F7FA` capsule with gliding `#FFFFFF` / Cobalt active pill).
pub fn bankdash_pill_switch<T: Copy + PartialEq>(
    ui: &mut egui::Ui,
    id_salt: &str,
    items: &[(T, &str)],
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

    paint_smooth_rect(p, bar_rect, 11.0, pal.surface_2, Some((1.0, pal.border)));

    let active_idx = items.iter().position(|(v, _)| *v == *current).unwrap_or(0);
    let id = ui.make_persistent_id(id_salt);
    let anim_idx = ui
        .ctx()
        .animate_value_with_time(id.with("slide"), active_idx as f32, 0.17);

    let inner = bar_rect.shrink(3.0);
    let seg_w = inner.width() / items.len() as f32;
    let pill_r = egui::Rect::from_min_size(
        egui::pos2(inner.min.x + anim_idx * seg_w, inner.min.y),
        egui::vec2(seg_w, inner.height()),
    );
    let pill_bg = pal.accent;
    paint_smooth_rect(p, pill_r, 8.5, pill_bg, None);

    let mut changed = false;
    for (i, &(val, lbl)) in items.iter().enumerate() {
        let seg_r = egui::Rect::from_min_size(
            egui::pos2(inner.min.x + i as f32 * seg_w, inner.min.y),
            egui::vec2(seg_w, inner.height()),
        );
        let resp = ui.interact(seg_r, id.with(i), egui::Sense::click());
        if resp.clicked() && *current != val {
            *current = val;
            changed = true;
        }
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        let sel_f = (1.0 - (anim_idx - i as f32).abs()).clamp(0.0, 1.0);
        let fg = lerp_color(if resp.hovered() { pal.ink } else { pal.ink_2 }, pal.accent_ink, sel_f);
        let g = ui.fonts(|f| f.layout_no_wrap(lbl.to_string(), font_semibold(11.6), fg));
        p.galley(
            egui::pos2(seg_r.center().x - g.size().x * 0.5, seg_r.center().y - g.size().y * 0.5),
            g,
            fg,
        );
    }
    changed
}

/// Calm frosted BankDash status capsule pill with subtle breathing beacon dot.
pub fn status_pill(
    ui: &mut egui::Ui,
    pal: &ThemePalette,
    color: egui::Color32,
    text: &str,
    pulsing: bool,
    time: f64,
) {
    let font = font_semibold(11.6);
    let text_col = if pal.is_light && color == pal.teal {
        egui::Color32::from_rgb(13, 148, 136)
    } else {
        color
    };
    let galley = ui.fonts(|f| f.layout_no_wrap(text.to_string(), font, text_col));
    let w = galley.size().x + 30.0;
    let h = 30.0;
    let (rect, _) = ui.allocate_exact_size(egui::vec2(w, h), egui::Sense::hover());
    let p = ui.painter();

    let bg = if pal.is_light {
        lerp_color(egui::Color32::WHITE, color, 0.12)
    } else {
        lerp_color(pal.surface_2, color, 0.14)
    };
    paint_smooth_rect(p, rect, h * 0.5, bg, None);

    let dot_c = egui::pos2(rect.min.x + 13.0, rect.center().y);
    if pulsing {
        let wave = (time * 2.2).sin() as f32 * 0.5 + 0.5;
        p.circle_filled(dot_c, 3.8 + wave * 3.4, with_alpha(color, ((1.0 - wave) * 95.0) as u8));
    }
    p.circle_filled(dot_c, 3.5, color);

    p.galley(
        egui::pos2(rect.min.x + 22.0, rect.center().y - galley.size().y * 0.5),
        galley,
        text_col,
    );
}

/// Authentic BankDash KPI Card: `46px` pastel circular icon medallion + muted label + bold navy figure.
pub fn bankdash_kpi_card(
    ui: &mut egui::Ui,
    id_salt: &str,
    icon: Icon,
    tone: MedallionTone,
    label: &str,
    value: &str,
    pal: &ThemePalette,
) {
    bankdash_card(
        ui,
        id_salt,
        pal,
        82.0,
        egui::Margin::symmetric(16, 14),
        |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 13.0;
                let (mr, _) = ui.allocate_exact_size(egui::vec2(46.0, 46.0), egui::Sense::hover());
                paint_medallion(ui.painter(), mr.center(), 46.0, icon, tone, pal);

                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    ui.add_space(2.0);
                    ui.label(egui::RichText::new(label).size(11.8).color(pal.ink_2));
                    ui.label(text_bold(value, 19.5, pal.ink));
                });
            });
        },
    );
}

/// BankDash-style Dual-Series Rounded Capsule Bar + Smooth Spline Chart (`#1814F3` Cobalt & `#16DBCC` Teal).
#[allow(clippy::too_many_arguments)]
pub fn bankdash_dual_chart(
    ui: &mut egui::Ui,
    label_a: &str,
    col_a: egui::Color32,
    samples_a: &[f32],
    label_b: &str,
    col_b: egui::Color32,
    samples_b: &[f32],
    pal: &ThemePalette,
) {
    // Top legend row
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new("Tải 40 chu kỳ gần nhất (%)").size(11.5).color(pal.ink_2));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 12.0;
            for (lbl, col) in [(label_b, col_b), (label_a, col_a)] {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 5.0;
                    let (dr, _) = ui.allocate_exact_size(egui::vec2(10.0, 10.0), egui::Sense::hover());
                    ui.painter().circle_filled(dr.center(), 4.5, col);
                    ui.label(egui::RichText::new(lbl).size(11.4).color(pal.ink_2));
                });
            }
        });
    });

    ui.add_space(10.0);
    let chart_h = 152.0;
    let (rect, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), chart_h),
        egui::Sense::hover(),
    );
    let p = ui.painter();

    let axis_w = 28.0;
    let plot = egui::Rect::from_min_max(
        egui::pos2(rect.min.x + axis_w, rect.min.y + 6.0),
        egui::pos2(rect.max.x - 4.0, rect.max.y - 18.0),
    );

    // Whisper-clean horizontal gridlines + Y labels
    for pct in [0, 25, 50, 75, 100] {
        let frac = 1.0 - (pct as f32 / 100.0);
        let y = plot.min.y + plot.height() * frac;
        p.line_segment(
            [egui::pos2(plot.min.x, y), egui::pos2(plot.max.x, y)],
            egui::Stroke::new(1.0_f32, pal.grid_line),
        );
        p.text(
            egui::pos2(plot.min.x - 6.0, y),
            egui::Align2::RIGHT_CENTER,
            format!("{}", pct),
            egui::FontId::proportional(9.8),
            pal.ink_2,
        );
    }

    // Group 40 samples into 10 crisp BankDash paired capsule bars + smooth spline trend
    let groups = 10usize;
    let group_w = plot.width() / groups as f32;
    let bar_w = (group_w * 0.24).clamp(7.0, 13.0);
    let pair_gap = 4.0;
    let mut spline_a = Vec::with_capacity(groups);
    let mut spline_b = Vec::with_capacity(groups);

    let bucket_avg = |arr: &[f32], gi: usize| -> f32 {
        if arr.is_empty() {
            return 0.0;
        }
        let start = (gi * arr.len()) / groups;
        let end = (((gi + 1) * arr.len()) / groups).max(start + 1).min(arr.len());
        let sum: f32 = arr[start..end].iter().copied().sum();
        (sum / (end - start) as f32).clamp(3.0, 100.0)
    };

    for gi in 0..groups {
        let va = bucket_avg(samples_a, gi);
        let vb = bucket_avg(samples_b, gi);
        let cx = plot.min.x + (gi as f32 + 0.5) * group_w;

        let ha = (va / 100.0) * plot.height();
        let hb = (vb / 100.0) * plot.height();

        let ra = egui::Rect::from_min_max(
            egui::pos2(cx - pair_gap * 0.5 - bar_w, (plot.max.y - ha).min(plot.max.y - 4.0)),
            egui::pos2(cx - pair_gap * 0.5, plot.max.y),
        );
        let rb = egui::Rect::from_min_max(
            egui::pos2(cx + pair_gap * 0.5, (plot.max.y - hb).min(plot.max.y - 4.0)),
            egui::pos2(cx + pair_gap * 0.5 + bar_w, plot.max.y),
        );

        paint_smooth_rect(p, ra, bar_w * 0.5, col_a, None);
        paint_smooth_rect(p, rb, bar_w * 0.5, col_b, None);

        spline_a.push(egui::pos2(cx, plot.max.y - ha));
        spline_b.push(egui::pos2(cx, plot.max.y - hb));

        // Clean X-axis interval labels
        let xlbl = if gi + 1 == groups {
            "Nay".to_string()
        } else {
            format!("-{}s", (groups - 1 - gi) * 2)
        };
        p.text(
            egui::pos2(cx, plot.max.y + 11.0),
            egui::Align2::CENTER_CENTER,
            xlbl,
            egui::FontId::proportional(9.5),
            pal.ink_2,
        );
    }

    // Subtle smooth spline overlay tying the peaks together
    if spline_a.len() >= 2 {
        p.add(egui::Shape::line(
            spline_a,
            egui::Stroke::new(1.6_f32, with_alpha(col_a, 95)),
        ));
    }
    if spline_b.len() >= 2 {
        p.add(egui::Shape::line(
            spline_b,
            egui::Stroke::new(1.6_f32, with_alpha(col_b, 105)),
        ));
    }
}

/// Clean BankDash floating toast card anchored at bottom-right.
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
    let a255 = (alpha_f * 250.0) as u8;

    let tone = if is_err { MedallionTone::Rose } else { MedallionTone::Mint };
    let (m_bg, m_fg) = tone.colors(pal);

    egui::Area::new(egui::Id::new("studio_floating_toast"))
        .order(egui::Order::Foreground)
        .anchor(egui::Align2::RIGHT_BOTTOM, egui::vec2(-24.0, -24.0 + slide_y))
        .interactable(false)
        .show(ctx, |ui| {
            let font = font_semibold(12.0);
            let max_w = 400.0;
            let galley = ui.fonts(|f| {
                f.layout(msg.to_string(), font, with_alpha(pal.ink, a255), max_w)
            });
            let w = (galley.size().x + 56.0).clamp(200.0, max_w + 60.0);
            let h = (galley.size().y + 22.0).max(44.0);
            let (rect, _) = ui.allocate_exact_size(egui::vec2(w, h), egui::Sense::hover());
            let p = ui.painter();

            let sh = if pal.is_light {
                egui::Color32::from_rgba_unmultiplied(112, 144, 176, (alpha_f * 45.0) as u8)
            } else {
                egui::Color32::from_black_alpha((alpha_f * 115.0) as u8)
            };
            paint_smooth_shadow(p, rect.translate(egui::vec2(0.0, 5.0)), 16.0, 12.0, sh);
            paint_smooth_rect(
                p,
                rect,
                16.0,
                with_alpha(pal.surface, a255),
                Some((1.0, with_alpha(pal.border, a255))),
            );
            let mc = egui::pos2(rect.min.x + 22.0, rect.center().y);
            paint_smooth_rect(
                p,
                egui::Rect::from_center_size(mc, egui::vec2(26.0, 26.0)),
                13.0,
                with_alpha(m_bg, a255),
                None,
            );
            paint_icon(
                p,
                mc,
                13.0,
                if is_err { Icon::Bolt } else { Icon::Check },
                with_alpha(m_fg, a255),
            );
            p.galley(
                egui::pos2(rect.min.x + 42.0, rect.center().y - galley.size().y * 0.5),
                galley,
                with_alpha(pal.ink, a255),
            );
        });
    true
}
