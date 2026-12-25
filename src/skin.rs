//! Skin tokens: palettes (light and dark), fonts, egui visuals and menu
//! styles for the Windows 10, Luna and Mac looks. All colours are original
//! approximations; no assets of the imitated systems are used.
use crate::{config::Theme, highlight::Kind};
use eframe::egui::{
    self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, Shadow, Stroke, Style,
    TextStyle, style::StyleModifier,
};
use std::{fs, path::PathBuf, process::Command, sync::Arc};

#[derive(Clone, Copy, Debug)]
pub struct Palette {
    pub dark: bool,
    /// Window face behind panels.
    pub chrome: Color32,
    pub menu_bar: Color32,
    pub edit_bg: Color32,
    pub text: Color32,
    pub subtle: Color32,
    pub border: Color32,
    pub sel_bg: Color32,
    pub sel_fg: Color32,
    /// Top-level menu / tool button hover.
    pub hover: Color32,
    pub hover_border: Color32,
    pub menu_bg: Color32,
    pub menu_hl: Color32,
    pub menu_hl_text: Color32,
    pub status_bg: Color32,
    /// Surround of the Mac "Wrap to Page" column.
    pub page_bg: Color32,
    pub tab_bar: Color32,
    pub tab_active: Color32,
    pub error: Color32,
    pub radius: u8,
}

/// Phantom (Noir-Comic) accent and hover accent.
pub const PHANTOM_ACCENT: u32 = 0xD90416;
pub const PHANTOM_HOVER: u32 = 0xFF1F33;

pub fn rgb(hex: u32) -> Color32 {
    Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

/// XP had no dark mode, so the Luna skin stays light.
pub fn supports_dark(skin: Theme) -> bool {
    skin != Theme::Luna
}

pub fn palette(skin: Theme, dark: bool) -> Palette {
    let dark = dark && supports_dark(skin);
    match (skin, dark) {
        (Theme::Luna, _) => Palette {
            dark: false,
            chrome: rgb(0xECE9D8),
            menu_bar: rgb(0xECE9D8),
            edit_bg: Color32::WHITE,
            text: Color32::BLACK,
            subtle: rgb(0x3C3C3C),
            border: rgb(0xACA899),
            sel_bg: rgb(0x316AC5),
            sel_fg: Color32::WHITE,
            hover: rgb(0x316AC5),
            hover_border: rgb(0x316AC5),
            menu_bg: Color32::WHITE,
            menu_hl: rgb(0x316AC5),
            menu_hl_text: Color32::WHITE,
            status_bg: rgb(0xECE9D8),
            page_bg: rgb(0xECE9D8),
            tab_bar: rgb(0xECE9D8),
            tab_active: rgb(0xFCFCFE),
            error: rgb(0xB00020),
            radius: 3,
        },
        (Theme::Phantom, true) => Palette {
            dark: true,
            chrome: rgb(0x0A0A0C),
            menu_bar: rgb(0x141418),
            edit_bg: rgb(0x0A0A0C),
            text: Color32::WHITE,
            subtle: rgb(0xB8B8C0),
            border: Color32::WHITE,
            sel_bg: rgb(PHANTOM_ACCENT),
            sel_fg: Color32::WHITE,
            hover: rgb(PHANTOM_HOVER),
            hover_border: Color32::WHITE,
            menu_bg: rgb(0x141418),
            menu_hl: rgb(PHANTOM_ACCENT),
            menu_hl_text: Color32::WHITE,
            status_bg: rgb(0x141418),
            page_bg: rgb(0x0A0A0C),
            tab_bar: rgb(0x141418),
            tab_active: rgb(PHANTOM_ACCENT),
            error: rgb(PHANTOM_HOVER),
            radius: 0,
        },
        (Theme::Phantom, false) => Palette {
            dark: false,
            chrome: rgb(0xF5F5F5),
            menu_bar: Color32::WHITE,
            edit_bg: Color32::WHITE,
            text: rgb(0x0A0A0C),
            subtle: rgb(0x4A4A52),
            border: rgb(0x0A0A0C),
            sel_bg: rgb(PHANTOM_ACCENT),
            sel_fg: Color32::WHITE,
            hover: rgb(PHANTOM_HOVER),
            hover_border: rgb(0x0A0A0C),
            menu_bg: Color32::WHITE,
            menu_hl: rgb(PHANTOM_ACCENT),
            menu_hl_text: Color32::WHITE,
            status_bg: Color32::WHITE,
            page_bg: rgb(0xF5F5F5),
            tab_bar: rgb(0xF5F5F5),
            tab_active: rgb(PHANTOM_ACCENT),
            error: rgb(PHANTOM_ACCENT),
            radius: 0,
        },
        (Theme::Macos, false) => Palette {
            dark: false,
            chrome: rgb(0xECECEC),
            menu_bar: rgb(0xF4F4F5),
            edit_bg: Color32::WHITE,
            text: rgb(0x1D1D1F),
            subtle: rgb(0x86868B),
            border: rgb(0xD1D1D6),
            sel_bg: rgb(0xB3D7FF),
            sel_fg: rgb(0x1D1D1F),
            hover: rgb(0x2D6FE4),
            hover_border: rgb(0x2D6FE4),
            menu_bg: rgb(0xF2F2F3),
            menu_hl: rgb(0x2D6FE4),
            menu_hl_text: Color32::WHITE,
            status_bg: rgb(0xF6F6F6),
            page_bg: rgb(0xE3E3E5),
            tab_bar: rgb(0xDCDCDE),
            tab_active: rgb(0xF4F4F5),
            error: rgb(0xD70015),
            radius: 6,
        },
        (Theme::Macos, true) => Palette {
            dark: true,
            chrome: rgb(0x2A2A2C),
            menu_bar: rgb(0x2C2C2E),
            edit_bg: rgb(0x1E1E1E),
            text: rgb(0xE8E8EA),
            subtle: rgb(0x98989D),
            border: rgb(0x3D3D40),
            sel_bg: rgb(0x3F638B),
            sel_fg: Color32::WHITE,
            hover: rgb(0x2D6FE4),
            hover_border: rgb(0x2D6FE4),
            menu_bg: rgb(0x323234),
            menu_hl: rgb(0x2D6FE4),
            menu_hl_text: Color32::WHITE,
            status_bg: rgb(0x252527),
            page_bg: rgb(0x141415),
            tab_bar: rgb(0x1F1F21),
            tab_active: rgb(0x2C2C2E),
            error: rgb(0xFF6961),
            radius: 6,
        },
        (_, true) => Palette {
            dark: true,
            chrome: rgb(0x202020),
            menu_bar: rgb(0x2B2B2B),
            edit_bg: rgb(0x1E1E1E),
            text: rgb(0xE6E6E6),
            subtle: rgb(0xA8A8A8),
            border: rgb(0x3F3F3F),
            sel_bg: rgb(0x0078D7),
            sel_fg: Color32::WHITE,
            hover: rgb(0x3D3D3D),
            hover_border: rgb(0x555555),
            menu_bg: rgb(0x2B2B2B),
            menu_hl: rgb(0x414141),
            menu_hl_text: Color32::WHITE,
            status_bg: rgb(0x2B2B2B),
            page_bg: rgb(0x202020),
            tab_bar: rgb(0x2B2B2B),
            tab_active: rgb(0x1E1E1E),
            error: rgb(0xFF99A4),
            radius: 0,
        },
        (_, false) => Palette {
            dark: false,
            chrome: Color32::WHITE,
            menu_bar: Color32::WHITE,
            edit_bg: Color32::WHITE,
            text: Color32::BLACK,
            subtle: rgb(0x333333),
            border: rgb(0xD7D7D7),
            sel_bg: rgb(0x0078D7),
            sel_fg: Color32::WHITE,
            hover: rgb(0xE5F3FF),
            hover_border: rgb(0xCCE8FF),
            menu_bg: rgb(0xF2F2F2),
            menu_hl: rgb(0x91C9F7),
            menu_hl_text: Color32::BLACK,
            status_bg: rgb(0xF0F0F0),
            page_bg: rgb(0xF0F0F0),
            tab_bar: rgb(0xF0F0F0),
            tab_active: Color32::WHITE,
            error: rgb(0xB00020),
            radius: 0,
        },
    }
}

/// Section headings are bold uppercase in Phantom; other skins keep the text.
pub fn heading_text(skin: Theme, text: &str) -> String {
    if skin == Theme::Phantom {
        text.to_uppercase()
    } else {
        text.to_owned()
    }
}

/// Colour (and italics) for a highlighted token.
pub fn syntax_style(kind: Kind, dark: bool) -> (Color32, bool) {
    let c = |light: u32, dark_hex: u32| rgb(if dark { dark_hex } else { light });
    match kind {
        Kind::Comment => (c(0x6E7781, 0x8B949E), true),
        Kind::String => (c(0x0A7F3F, 0xA5D6A7), false),
        Kind::Number => (c(0xB35900, 0xF0A35E), false),
        Kind::Keyword => (c(0x0033B3, 0x79B8FF), false),
        Kind::Heading => (c(0x8250DF, 0xD2A8FF), false),
        Kind::Key => (c(0x953800, 0xFFAB70), false),
        Kind::Emphasis => (c(0x6F42C1, 0xD2A8FF), true),
        Kind::Code => (c(0xA3324F, 0xF4889A), false),
        Kind::Link => (c(0x0969DA, 0x58A6FF), false),
    }
}

/// Phantom keeps highlighting to crimson, the text colour and greys.
pub fn phantom_syntax_style(kind: Kind, dark: bool) -> (Color32, bool) {
    let c = |light: u32, dark_hex: u32| rgb(if dark { dark_hex } else { light });
    let red = c(PHANTOM_ACCENT, PHANTOM_HOVER);
    let grey = c(0x5E5E68, 0xB0B0BA);
    match kind {
        Kind::Comment => (c(0x84848E, 0x74747E), true),
        Kind::String | Kind::Code => (grey, false),
        Kind::Keyword | Kind::Heading | Kind::Key => (red, false),
        Kind::Number | Kind::Link => (red, true),
        Kind::Emphasis => (c(0x0A0A0C, 0xFFFFFF), true),
    }
}

/// UI text size per skin: Segoe UI 9 pt, Tahoma 8 pt, the Mac system font.
pub fn ui_text_size(skin: Theme) -> f32 {
    match skin {
        Theme::Luna => 12.0,
        Theme::Macos => 13.0,
        _ => 13.0,
    }
}

pub fn load_fonts(ctx: &egui::Context, skin: Theme) {
    let mut fonts = FontDefinitions::default();
    // fontconfig family lists are comma separated; the first installed
    // family wins, otherwise fontconfig's default sans/mono is returned.
    let pattern = match skin {
        Theme::Luna => "Tahoma,Verdana,DejaVu Sans",
        Theme::Macos => "SF Pro Text,Inter,Cantarell,Noto Sans",
        _ => "Segoe UI,Selawik,Noto Sans",
    };
    if let Some(bytes) = system_font(pattern) {
        fonts
            .font_data
            .insert("skin-ui".into(), Arc::new(FontData::from_owned(bytes)));
        if let Some(family) = fonts.families.get_mut(&FontFamily::Proportional) {
            family.insert(0, "skin-ui".into());
        }
    }
    // Bold face for the Mac application menu title and headings.
    let mut bold = fonts
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    if let Some(bytes) = system_font(&format!("{pattern}:bold")) {
        fonts
            .font_data
            .insert("skin-bold".into(), Arc::new(FontData::from_owned(bytes)));
        bold.insert(0, "skin-bold".into());
    }
    fonts.families.insert(bold_family(), bold);
    // Notepad's Consolas / Lucida Console and TextEdit's Menlo have no free
    // equivalents everywhere; prefer a common system monospace when present.
    let mono = match skin {
        Theme::Luna => "Lucida Console,DejaVu Sans Mono,monospace",
        Theme::Macos => "Menlo,DejaVu Sans Mono,monospace",
        _ => "Consolas,Cascadia Mono,DejaVu Sans Mono,monospace",
    };
    if let Some(bytes) = system_font(mono) {
        fonts
            .font_data
            .insert("skin-mono".into(), Arc::new(FontData::from_owned(bytes)));
        if let Some(family) = fonts.families.get_mut(&FontFamily::Monospace) {
            family.insert(0, "skin-mono".into());
        }
    }
    if skin == Theme::Phantom {
        crate::phantom::add_font(&mut fonts);
    }
    ctx.set_fonts(fonts);
}

/// Font family with a bold face (falls back to the regular UI font).
pub fn bold_family() -> FontFamily {
    FontFamily::Name("skin-bold".into())
}

/// Ask fontconfig for a system font; only plain `.ttf`/`.otf` files are used.
fn system_font(pattern: &str) -> Option<Vec<u8>> {
    let out = Command::new("fc-match")
        .args(["-f", "%{file}", pattern])
        .output()
        .ok()?;
    let path = PathBuf::from(String::from_utf8(out.stdout).ok()?);
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    if ext != "ttf" && ext != "otf" {
        return None;
    }
    if fs::metadata(&path).ok()?.len() > 20 * 1024 * 1024 {
        return None;
    }
    fs::read(path).ok()
}

fn set_fg(visuals: &mut egui::Visuals, color: Color32) {
    for w in [
        &mut visuals.widgets.noninteractive,
        &mut visuals.widgets.inactive,
        &mut visuals.widgets.hovered,
        &mut visuals.widgets.active,
        &mut visuals.widgets.open,
    ] {
        w.fg_stroke.color = color;
    }
}

pub fn palette_with_override(
    skin: Theme,
    dark: bool,
    custom: Option<&crate::active_theme::ActiveTheme>,
) -> Palette {
    let mut p = palette(skin, dark);
    let Some(active) = custom.filter(|t| t.use_custom_palette) else {
        return p;
    };
    let c = |s: &str, fallback: Color32| {
        crate::active_theme::parse_hex_color(s)
            .map(|[r, g, b]| Color32::from_rgb(r, g, b))
            .unwrap_or(fallback)
    };
    p.dark = active.color_mode == "dark";
    p.chrome = c(&active.palette.surface, p.chrome);
    p.tab_bar = p.chrome;
    p.menu_bar = c(&active.palette.surface_alt, p.menu_bar);
    p.status_bg = p.menu_bar;
    p.menu_bg = p.menu_bar;
    p.edit_bg = c(&active.palette.canvas, p.edit_bg);
    p.page_bg = p.edit_bg;
    p.text = c(&active.palette.text, p.text);
    p.subtle = c(&active.palette.subtle, p.subtle);
    p.sel_bg = c(&active.palette.accent, p.sel_bg);
    p.hover = p.sel_bg;
    p.menu_hl = p.sel_bg;
    p.tab_active = p.sel_bg;
    p.sel_fg = c(&active.palette.accent_text, p.sel_fg);
    p.menu_hl_text = p.sel_fg;
    p.border = c(&active.palette.border, p.border);
    p.hover_border = p.border;
    p.error = c(&active.palette.error, p.error);
    p.radius = active.palette.corner_radius;
    p
}

pub fn apply_visuals(ctx: &egui::Context, skin: Theme, dark: bool) {
    apply_visuals_with_palette(ctx, skin, palette(skin, dark));
}

pub fn apply_visuals_with_palette(ctx: &egui::Context, skin: Theme, p: Palette) {
    let mut visuals = if p.dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    let radius = CornerRadius::same(p.radius);
    visuals.override_text_color = None;
    set_fg(&mut visuals, p.text);
    visuals.panel_fill = p.chrome;
    visuals.window_fill = match skin {
        Theme::Windows10 if !p.dark => Color32::WHITE,
        _ => p.chrome,
    };
    visuals.extreme_bg_color = p.edit_bg;
    visuals.faint_bg_color = p.status_bg;
    visuals.selection.bg_fill = p.sel_bg;
    visuals.selection.stroke = Stroke::new(1.0_f32, p.sel_fg);
    visuals.window_corner_radius =
        CornerRadius::same(if skin == Theme::Macos { 10 } else { p.radius });
    visuals.menu_corner_radius = radius;
    let phantom = skin == Theme::Phantom;
    visuals.window_stroke = Stroke::new(if phantom { 2.0 } else { 1.0_f32 }, p.border);
    visuals.hyperlink_color = p.sel_bg;
    visuals.window_shadow = Shadow {
        offset: [0, 4],
        blur: 16,
        spread: 0,
        color: Color32::from_black_alpha(if p.dark { 120 } else { 50 }),
    };
    visuals.popup_shadow = Shadow {
        offset: [2, 3],
        blur: 6,
        spread: 0,
        color: Color32::from_black_alpha(if p.dark { 110 } else { 45 }),
    };
    if phantom {
        // Hard comic offset shadow instead of a soft blur.
        let hard = Shadow {
            offset: [3, 3],
            blur: 0,
            spread: 0,
            color: Color32::from_black_alpha(if p.dark { 200 } else { 90 }),
        };
        visuals.window_shadow = Shadow {
            offset: [6, 6],
            color: p.sel_bg,
            ..hard
        };
        visuals.popup_shadow = hard;
        // No blue caret and no orange warnings in this skin.
        visuals.text_cursor.stroke.color = p.sel_bg;
        visuals.warn_fg_color = p.sel_bg;
        visuals.error_fg_color = p.sel_bg;
    }
    for w in [
        &mut visuals.widgets.noninteractive,
        &mut visuals.widgets.inactive,
        &mut visuals.widgets.hovered,
        &mut visuals.widgets.active,
        &mut visuals.widgets.open,
    ] {
        w.corner_radius = radius;
        w.expansion = 0.0;
    }
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, p.border);
    let wv = &mut visuals.widgets;
    let set = |w: &mut egui::style::WidgetVisuals, fill: u32, stroke: u32| {
        w.weak_bg_fill = rgb(fill);
        w.bg_fill = rgb(fill);
        w.bg_stroke = Stroke::new(1.0_f32, rgb(stroke));
    };
    match (skin, p.dark) {
        (Theme::Phantom, _) => {
            // Flat cards with hard contours; active and hovered widgets are
            // filled with the accent and carry white text.
            let card = if p.dark { 0x141418 } else { 0xFFFFFF };
            let line = if p.dark { 0xFFFFFF } else { 0x0A0A0C };
            set(&mut wv.inactive, card, line);
            set(&mut wv.hovered, PHANTOM_HOVER, line);
            set(&mut wv.active, PHANTOM_ACCENT, line);
            set(&mut wv.open, PHANTOM_ACCENT, line);
            for w in [
                &mut wv.inactive,
                &mut wv.hovered,
                &mut wv.active,
                &mut wv.open,
            ] {
                w.bg_stroke.width = 1.5;
            }
            for w in [&mut wv.hovered, &mut wv.active, &mut wv.open] {
                w.fg_stroke.color = Color32::WHITE;
            }
            wv.noninteractive.bg_stroke.width = 1.5;
        }
        (Theme::Luna, _) => {
            // XP push buttons: light face, dark blue border, orange hover ring.
            set(&mut wv.inactive, 0xF4F3EE, 0x003C74);
            set(&mut wv.hovered, 0xFFF1C9, 0xE5A92A);
            set(&mut wv.active, 0xE2DFD2, 0x003C74);
            set(&mut wv.open, 0xE2DFD2, 0x003C74);
        }
        (Theme::Macos, false) => {
            set(&mut wv.inactive, 0xFFFFFF, 0xC9C9CE);
            set(&mut wv.hovered, 0xF7F7F8, 0xB9B9BF);
            set(&mut wv.active, 0xE3E3E6, 0xB0B0B6);
            set(&mut wv.open, 0xE3E3E6, 0xB0B0B6);
        }
        (Theme::Macos, true) => {
            set(&mut wv.inactive, 0x5A5A5E, 0x5A5A5E);
            set(&mut wv.hovered, 0x68686C, 0x68686C);
            set(&mut wv.active, 0x7A7A7E, 0x7A7A7E);
            set(&mut wv.open, 0x7A7A7E, 0x7A7A7E);
        }
        (_, false) => {
            // Windows 10 command buttons.
            set(&mut wv.inactive, 0xE1E1E1, 0xADADAD);
            set(&mut wv.hovered, 0xE5F1FB, 0x0078D7);
            set(&mut wv.active, 0xCCE4F7, 0x005499);
            set(&mut wv.open, 0xCCE4F7, 0x005499);
        }
        (_, true) => {
            set(&mut wv.inactive, 0x333333, 0x5A5A5A);
            set(&mut wv.hovered, 0x454545, 0x7A7A7A);
            set(&mut wv.active, 0x666666, 0x8A8A8A);
            set(&mut wv.open, 0x666666, 0x8A8A8A);
        }
    }
    ctx.set_visuals(visuals);
    let size = ui_text_size(skin);
    ctx.style_mut(|style| {
        style.spacing.item_spacing = egui::vec2(if skin == Theme::Macos { 8.0 } else { 6.0 }, 4.0);
        style.spacing.button_padding = egui::vec2(10.0, 3.0);
        style.spacing.interact_size.y = 22.0;
        style.interaction.selectable_labels = false;
        for (text_style, font) in style.text_styles.iter_mut() {
            match text_style {
                TextStyle::Body | TextStyle::Button => font.size = size,
                TextStyle::Small => font.size = size - 2.0,
                TextStyle::Heading => font.size = size + 3.0,
                _ => {}
            }
        }
    });
}

/// Style of the top-level menu titles.
pub fn menu_bar_style(skin: Theme, dark: bool) -> StyleModifier {
    let p = palette(skin, dark);
    StyleModifier::from(move |style: &mut Style| {
        egui::containers::menu::menu_style(style);
        style.spacing.button_padding = match skin {
            Theme::Macos => egui::vec2(8.0, 1.0),
            Theme::Luna => egui::vec2(6.0, 2.0),
            _ => egui::vec2(7.0, 2.0),
        };
        style.spacing.item_spacing.x = if skin == Theme::Macos { 2.0 } else { 0.0 };
        let w = &mut style.visuals.widgets;
        let (hl, hl_text, stroke) = match skin {
            Theme::Windows10 => (p.hover, p.text, Stroke::new(1.0_f32, p.hover_border)),
            _ => (p.menu_hl, p.menu_hl_text, Stroke::NONE),
        };
        for v in [&mut w.hovered, &mut w.open, &mut w.active] {
            v.weak_bg_fill = hl;
            v.bg_fill = hl;
            v.bg_stroke = stroke;
            v.fg_stroke.color = hl_text;
            v.corner_radius = CornerRadius::same(if skin == Theme::Macos { 4 } else { 0 });
        }
        w.inactive.fg_stroke.color = p.text;
    })
}

/// Style of drop-down menus (popups).
pub fn menu_popup_style(skin: Theme, dark: bool) -> StyleModifier {
    let p = palette(skin, dark);
    StyleModifier::from(move |style: &mut Style| {
        egui::containers::menu::menu_style(style);
        style.visuals.window_fill = p.menu_bg;
        style.visuals.window_stroke =
            Stroke::new(if skin == Theme::Phantom { 2.0 } else { 1.0_f32 }, p.border);
        style.visuals.menu_corner_radius =
            CornerRadius::same(if skin == Theme::Macos { 7 } else { 0 });
        style.spacing.menu_margin = match skin {
            Theme::Macos => egui::Margin::symmetric(5, 5),
            Theme::Luna => egui::Margin::same(2),
            _ => egui::Margin::symmetric(2, 3),
        };
        style.spacing.button_padding = match skin {
            Theme::Macos => egui::vec2(9.0, 2.0),
            _ => egui::vec2(18.0, 3.0),
        };
        style.spacing.item_spacing.y = 0.0;
        style.spacing.menu_width = 200.0;
        let w = &mut style.visuals.widgets;
        for v in [&mut w.hovered, &mut w.open, &mut w.active] {
            v.weak_bg_fill = p.menu_hl;
            v.bg_fill = p.menu_hl;
            v.bg_stroke = if skin == Theme::Phantom {
                Stroke::new(1.0_f32, p.border)
            } else {
                Stroke::NONE
            };
            v.fg_stroke.color = p.menu_hl_text;
            v.corner_radius = CornerRadius::same(if skin == Theme::Macos { 4 } else { 0 });
        }
        w.inactive.fg_stroke.color = p.text;
        w.noninteractive.fg_stroke.color = p.text;
        w.noninteractive.bg_stroke = Stroke::new(1.0_f32, p.border);
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dark_palettes_only_where_supported() {
        assert!(palette(Theme::Windows10, true).dark);
        assert!(palette(Theme::Macos, true).dark);
        assert!(!palette(Theme::Luna, true).dark, "XP had no dark mode");
        assert!(!palette(Theme::Windows10, false).dark);
    }

    #[test]
    fn skins_are_not_just_recolours() {
        let ten = palette(Theme::Windows10, false);
        let luna = palette(Theme::Luna, false);
        let mac = palette(Theme::Macos, false);
        assert_ne!(ten.menu_bar, luna.menu_bar);
        assert_ne!(ten.radius, mac.radius);
        assert_ne!(luna.menu_hl, ten.menu_hl);
    }

    #[test]
    fn phantom_palettes_follow_the_spec() {
        let dark = palette(Theme::Phantom, true);
        assert!(dark.dark);
        assert_eq!(dark.chrome, rgb(0x0A0A0C));
        assert_eq!(dark.menu_bg, rgb(0x141418));
        assert_eq!(dark.border, Color32::WHITE);
        assert_eq!(dark.text, Color32::WHITE);
        assert_eq!(dark.subtle, rgb(0xB8B8C0));
        let light = palette(Theme::Phantom, false);
        assert!(!light.dark);
        assert_eq!(light.chrome, rgb(0xF5F5F5));
        assert_eq!(light.edit_bg, Color32::WHITE);
        assert_eq!(light.border, rgb(0x0A0A0C));
        assert_eq!(light.text, rgb(0x0A0A0C));
        assert_eq!(light.subtle, rgb(0x4A4A52));
        for p in [dark, light] {
            assert_eq!(p.sel_bg, rgb(0xD90416));
            assert_eq!(p.tab_active, rgb(0xD90416));
            assert_eq!(p.menu_hl, rgb(0xD90416));
            assert_eq!(p.hover, rgb(0xFF1F33));
            assert_eq!(p.sel_fg, Color32::WHITE);
            assert_eq!(p.radius, 0);
        }
    }

    #[test]
    fn phantom_syntax_stays_red_and_grey_but_distinct() {
        for dark in [true, false] {
            let text = palette(Theme::Phantom, dark).text;
            let style = |kind| phantom_syntax_style(kind, dark).0;
            let (keyword, string, comment) = (
                style(Kind::Keyword),
                style(Kind::String),
                style(Kind::Comment),
            );
            for (a, b) in [(keyword, string), (string, comment), (string, text)] {
                assert_ne!(a, b);
            }
            for c in [keyword, string, comment, style(Kind::Emphasis)] {
                let grey = c.r().abs_diff(c.g()) <= 12 && c.g().abs_diff(c.b()) <= 12;
                let red = c.r() > 200 && c.g() < 40;
                assert!(grey || red, "{c:?}");
            }
        }
    }

    #[test]
    fn phantom_visuals_are_square_with_accent_selection() {
        for dark in [true, false] {
            let ctx = egui::Context::default();
            apply_visuals(&ctx, Theme::Phantom, dark);
            let v = ctx.style().visuals.clone();
            assert_eq!(v.window_corner_radius, CornerRadius::ZERO);
            assert_eq!(v.menu_corner_radius, CornerRadius::ZERO);
            for w in [
                v.widgets.noninteractive,
                v.widgets.inactive,
                v.widgets.hovered,
                v.widgets.active,
                v.widgets.open,
            ] {
                assert_eq!(w.corner_radius, CornerRadius::ZERO);
            }
            assert_eq!(v.selection.bg_fill, rgb(0xD90416));
            assert_eq!(v.widgets.active.bg_fill, rgb(0xD90416));
            assert_eq!(v.widgets.active.fg_stroke.color, Color32::WHITE);
            assert_eq!(
                v.panel_fill,
                if dark { rgb(0x0A0A0C) } else { rgb(0xF5F5F5) }
            );
            assert_eq!(v.dark_mode, dark);
        }
    }
}
