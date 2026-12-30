//! Colours and widget style, following the Crafting Apps "Studio" look.
use eframe::egui::{self, Color32, CornerRadius, Stroke};

pub const CHROME: Color32 = Color32::from_rgb(20, 20, 21);
pub const CANVAS: Color32 = Color32::from_rgb(14, 14, 15);
pub const CARD: Color32 = Color32::from_rgb(26, 26, 28);
pub const BORDER: Color32 = Color32::from_rgb(40, 40, 44);
pub const FIELD: Color32 = Color32::from_rgb(35, 35, 38);
pub const TEXT: Color32 = Color32::from_rgb(236, 236, 240);
pub const TEXT_DIM: Color32 = Color32::from_rgb(150, 150, 158);
pub const ACCENT: Color32 = Color32::from_rgb(139, 124, 246);

pub fn apply(ctx: &egui::Context) {
    ctx.set_theme(egui::Theme::Dark);
    ctx.style_mut(|s| {
        s.spacing.item_spacing = egui::vec2(8.0, 6.0);
        s.spacing.button_padding = egui::vec2(10.0, 5.0);
        let v = &mut s.visuals;
        v.panel_fill = CHROME;
        v.window_fill = CARD;
        v.extreme_bg_color = FIELD;
        v.override_text_color = Some(TEXT);
        v.selection.bg_fill = ACCENT.gamma_multiply(0.4);
        v.selection.stroke = Stroke::new(1.0, ACCENT);
        let w = &mut v.widgets;
        w.noninteractive.bg_stroke = Stroke::new(1.0, BORDER);
        for (state, fill) in [
            (&mut w.inactive, FIELD),
            (&mut w.hovered, Color32::from_rgb(44, 44, 48)),
            (&mut w.active, Color32::from_rgb(56, 56, 62)),
            (&mut w.open, FIELD),
        ] {
            state.bg_fill = fill;
            state.weak_bg_fill = fill;
            state.corner_radius = CornerRadius::same(6);
        }
    });
}
