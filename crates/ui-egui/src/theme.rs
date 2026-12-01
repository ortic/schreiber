//! Colours, fonts and sizes: every panel takes them from [`Tokens`], so
//! the light and dark themes apply everywhere.

use std::sync::Arc;

use egui::{Color32, FontData, FontDefinitions, FontFamily, FontId, Stroke};

#[derive(Clone, Debug)]
pub struct Tokens {
    pub dark: bool,
    /// Toolbar and panel chrome.
    pub chrome: Color32,
    pub chrome_border: Color32,
    pub binder_bg: Color32,
    pub selection: Color32,
    pub selection_text: Color32,
    pub selection_unfocused: Color32,
    pub ink: Color32,
    pub muted: Color32,
    pub faint: Color32,
    pub accent: Color32,
    /// Around the page.
    pub desk: Color32,
    pub paper: Color32,
    pub paper_ink: Color32,
    pub paper_border: Color32,
    pub markup: Color32,
    pub cork: Color32,
    pub cork_speck: Color32,
    pub card: Color32,
    pub card_ink: Color32,
    pub card_rule: Color32,
    pub card_lines: Color32,
    pub shadow: Color32,
    pub stamp: Color32,
    pub inspector_bg: Color32,
    pub composition_backdrop: Color32,
    pub composition_paper: Color32,
    pub composition_ink: Color32,
    pub progress: Color32,
    pub progress_done: Color32,
    pub danger: Color32,
    pub folder: Color32,
    pub document: Color32,
}

impl Tokens {
    pub fn light() -> Self {
        Tokens {
            dark: false,
            chrome: Color32::from_rgb(0xEE, 0xED, 0xEB),
            chrome_border: Color32::from_rgb(0xCF, 0xCD, 0xC9),
            binder_bg: Color32::from_rgb(0xE6, 0xEA, 0xEF),
            selection: Color32::from_rgb(0x2F, 0x6F, 0xD0),
            selection_text: Color32::WHITE,
            selection_unfocused: Color32::from_rgb(0xC8, 0xD3, 0xE3),
            ink: Color32::from_rgb(0x22, 0x22, 0x22),
            muted: Color32::from_rgb(0x5E, 0x5E, 0x5E),
            faint: Color32::from_rgb(0x9A, 0x9A, 0x9A),
            accent: Color32::from_rgb(0x2F, 0x6F, 0xD0),
            desk: Color32::from_rgb(0xE4, 0xE2, 0xDE),
            paper: Color32::WHITE,
            paper_ink: Color32::from_rgb(0x1E, 0x1E, 0x1E),
            paper_border: Color32::from_rgb(0xD6, 0xD3, 0xCE),
            markup: Color32::from_rgb(0xA8, 0xA4, 0x9E),
            cork: Color32::from_rgb(0xB9, 0x8B, 0x5C),
            cork_speck: Color32::from_rgba_unmultiplied(0x5A, 0x3A, 0x1C, 0x50),
            card: Color32::from_rgb(0xFF, 0xFE, 0xF8),
            card_ink: Color32::from_rgb(0x26, 0x26, 0x26),
            card_rule: Color32::from_rgb(0xD2, 0x4B, 0x45),
            card_lines: Color32::from_rgb(0xD5, 0xE3, 0xF0),
            shadow: Color32::from_black_alpha(70),
            stamp: Color32::from_rgba_unmultiplied(0xC0, 0x30, 0x30, 0x48),
            inspector_bg: Color32::from_rgb(0xF4, 0xF3, 0xF1),
            composition_backdrop: Color32::from_rgb(0x1B, 0x1C, 0x1E),
            composition_paper: Color32::from_rgb(0xF8, 0xF4, 0xEA),
            composition_ink: Color32::from_rgb(0x2A, 0x26, 0x20),
            progress: Color32::from_rgb(0xE0, 0x8A, 0x2E),
            progress_done: Color32::from_rgb(0x3C, 0x9A, 0x50),
            danger: Color32::from_rgb(0xC0, 0x39, 0x2B),
            folder: Color32::from_rgb(0x5B, 0x8D, 0xD6),
            document: Color32::from_rgb(0x70, 0x70, 0x70),
        }
    }

    pub fn dark() -> Self {
        Tokens {
            dark: true,
            chrome: Color32::from_rgb(0x2A, 0x2A, 0x2C),
            chrome_border: Color32::from_rgb(0x40, 0x40, 0x44),
            binder_bg: Color32::from_rgb(0x23, 0x26, 0x2B),
            selection: Color32::from_rgb(0x2F, 0x6F, 0xD0),
            selection_text: Color32::WHITE,
            selection_unfocused: Color32::from_rgb(0x3A, 0x45, 0x55),
            ink: Color32::from_rgb(0xE4, 0xE4, 0xE4),
            muted: Color32::from_rgb(0xA8, 0xA8, 0xA8),
            faint: Color32::from_rgb(0x78, 0x78, 0x78),
            accent: Color32::from_rgb(0x6A, 0x9E, 0xF0),
            desk: Color32::from_rgb(0x1C, 0x1C, 0x1E),
            paper: Color32::from_rgb(0x28, 0x28, 0x2A),
            paper_ink: Color32::from_rgb(0xE2, 0xE0, 0xDC),
            paper_border: Color32::from_rgb(0x3A, 0x3A, 0x3E),
            markup: Color32::from_rgb(0x80, 0x7C, 0x76),
            cork: Color32::from_rgb(0x5C, 0x45, 0x30),
            cork_speck: Color32::from_rgba_unmultiplied(0x10, 0x08, 0x00, 0x60),
            card: Color32::from_rgb(0x3A, 0x39, 0x34),
            card_ink: Color32::from_rgb(0xEC, 0xEA, 0xE4),
            card_rule: Color32::from_rgb(0xE0, 0x6A, 0x60),
            card_lines: Color32::from_rgb(0x4A, 0x52, 0x5A),
            shadow: Color32::from_black_alpha(120),
            stamp: Color32::from_rgba_unmultiplied(0xF0, 0x70, 0x70, 0x50),
            inspector_bg: Color32::from_rgb(0x26, 0x26, 0x28),
            composition_backdrop: Color32::from_rgb(0x10, 0x10, 0x12),
            composition_paper: Color32::from_rgb(0x22, 0x21, 0x1E),
            composition_ink: Color32::from_rgb(0xE6, 0xE0, 0xD4),
            progress: Color32::from_rgb(0xE8, 0x9A, 0x40),
            progress_done: Color32::from_rgb(0x5C, 0xB8, 0x6C),
            danger: Color32::from_rgb(0xE0, 0x5A, 0x4C),
            folder: Color32::from_rgb(0x7A, 0xA6, 0xE8),
            document: Color32::from_rgb(0xB0, 0xB0, 0xB0),
        }
    }

    /// egui's own widgets in the same colours.
    pub fn apply(&self, ctx: &egui::Context) {
        let mut visuals = if self.dark {
            egui::Visuals::dark()
        } else {
            egui::Visuals::light()
        };
        visuals.panel_fill = self.chrome;
        visuals.window_fill = self.inspector_bg;
        visuals.extreme_bg_color = self.paper;
        visuals.selection.bg_fill = self.selection.gamma_multiply(0.35);
        visuals.selection.stroke = Stroke::new(1.0, self.accent);
        visuals.hyperlink_color = self.accent;
        visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, self.chrome_border);
        visuals.override_text_color = None;
        let theme = if self.dark {
            egui::Theme::Dark
        } else {
            egui::Theme::Light
        };
        ctx.set_theme(theme);
        ctx.set_visuals_of(theme, visuals);
        ctx.all_styles_mut(|s| {
            s.spacing.item_spacing = egui::vec2(6.0, 4.0);
            s.spacing.button_padding = egui::vec2(6.0, 3.0);
        });
    }
}

/// The families the editor uses: a serif for the page, its bold.
pub fn serif() -> FontFamily {
    FontFamily::Name("Serif".into())
}

pub fn serif_bold() -> FontFamily {
    FontFamily::Name("SerifBold".into())
}

pub fn ui_bold() -> FontFamily {
    FontFamily::Name("UiBold".into())
}

pub fn page_font(size: f32) -> FontId {
    FontId::new(size, serif())
}

/// Serif fonts installed with the system, in order of preference; the
/// editor falls back to the interface font without one.
const SERIF: &[(&str, &str)] = &[
    (
        "/System/Library/Fonts/Supplemental/Georgia.ttf",
        "/System/Library/Fonts/Supplemental/Georgia Bold.ttf",
    ),
    (
        "C:\\Windows\\Fonts\\georgia.ttf",
        "C:\\Windows\\Fonts\\georgiab.ttf",
    ),
    (
        "/mnt/c/Windows/Fonts/georgia.ttf",
        "/mnt/c/Windows/Fonts/georgiab.ttf",
    ),
    (
        "/usr/share/fonts/truetype/dejavu/DejaVuSerif.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSerif-Bold.ttf",
    ),
    (
        "/usr/share/fonts/TTF/DejaVuSerif.ttf",
        "/usr/share/fonts/TTF/DejaVuSerif-Bold.ttf",
    ),
    (
        "/usr/share/fonts/truetype/liberation/LiberationSerif-Regular.ttf",
        "/usr/share/fonts/truetype/liberation/LiberationSerif-Bold.ttf",
    ),
    (
        "/usr/share/fonts/noto/NotoSerif-Regular.ttf",
        "/usr/share/fonts/noto/NotoSerif-Bold.ttf",
    ),
];

/// Bold for headings in the interface.
const UI_BOLD: &[&str] = &[
    "/usr/share/fonts/truetype/ubuntu/Ubuntu-B.ttf",
    "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf",
    "C:\\Windows\\Fonts\\segoeuib.ttf",
    "/mnt/c/Windows/Fonts/segoeuib.ttf",
    "/System/Library/Fonts/Supplemental/Arial Bold.ttf",
];

/// egui's fonts plus the serif and bold families.
pub fn fonts() -> FontDefinitions {
    let mut defs = FontDefinitions::default();
    let fallback: Vec<String> = defs
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    let serif_pair = SERIF
        .iter()
        .find_map(|(r, b)| std::fs::read(r).ok().map(|r| (r, std::fs::read(b).ok())));
    let (regular, bold) = match serif_pair {
        Some((r, b)) => {
            defs.font_data
                .insert("serif".into(), Arc::new(FontData::from_owned(r)));
            let bold = match b {
                Some(b) => {
                    defs.font_data
                        .insert("serif-bold".into(), Arc::new(FontData::from_owned(b)));
                    "serif-bold"
                }
                None => "serif",
            };
            (Some("serif"), Some(bold))
        }
        None => (None, None),
    };
    let family = |first: Option<&str>| {
        let mut v: Vec<String> = first.map(String::from).into_iter().collect();
        v.extend(fallback.iter().cloned());
        v
    };
    defs.families.insert(serif(), family(regular));
    defs.families.insert(serif_bold(), family(bold));
    let ui_bold_font = UI_BOLD.iter().find_map(|p| std::fs::read(p).ok()).map(|b| {
        defs.font_data
            .insert("ui-bold".into(), Arc::new(FontData::from_owned(b)));
        "ui-bold"
    });
    defs.families.insert(ui_bold(), family(ui_bold_font));
    defs
}
