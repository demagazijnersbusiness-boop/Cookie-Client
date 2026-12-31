//! Design system: every colour, radius, font and timing comes from here.

use std::sync::Arc;

use egui::{
    Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Stroke, TextStyle,
};

pub const BACKGROUND: Color32 = Color32::from_rgb(17, 13, 26);
pub const SIDEBAR: Color32 = Color32::from_rgb(11, 8, 18);
pub const PANEL: Color32 = Color32::from_rgb(27, 20, 42);
pub const PANEL_HOVER: Color32 = Color32::from_rgb(40, 30, 62);
pub const BORDER: Color32 = Color32::from_rgb(62, 46, 92);
pub const TEXT: Color32 = Color32::from_rgb(245, 240, 255);
pub const MUTED: Color32 = Color32::from_rgb(167, 155, 192);
pub const ON_ACCENT: Color32 = Color32::from_rgb(23, 10, 44);
pub const SUCCESS: Color32 = Color32::from_rgb(70, 204, 120);
pub const DANGER: Color32 = Color32::from_rgb(240, 96, 92);
pub const GOLD: Color32 = Color32::from_rgb(255, 201, 51);

/// The first is free; the others unlock in the 2027 event pass.
pub const ACCENTS: [(&str, Color32); 5] = [
    ("Crystal", Color32::from_rgb(181, 123, 255)),
    ("Mint", Color32::from_rgb(88, 214, 169)),
    ("Berry", Color32::from_rgb(232, 100, 148)),
    ("Sky", Color32::from_rgb(92, 172, 245)),
    ("Gold", Color32::from_rgb(255, 201, 51)),
];

pub const RADIUS: u8 = 10;
pub const HOVER_SECONDS: f32 = 0.14;

pub fn accent(ctx: &egui::Context) -> Color32 {
    ctx.global_style().visuals.hyperlink_color
}

pub fn heavy(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("heavy".into()))
}

pub fn apply(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    for (name, bytes) in [
        (
            "inter",
            &include_bytes!("../../assets/fonts/Inter-Medium.otf")[..],
        ),
        (
            "inter-heavy",
            &include_bytes!("../../assets/fonts/Inter-ExtraBold.otf")[..],
        ),
    ] {
        fonts
            .font_data
            .insert(name.into(), Arc::new(FontData::from_static(bytes)));
    }
    let mut heavy_family = vec!["inter-heavy".to_owned()];
    let normal = fonts.families.entry(FontFamily::Proportional).or_default();
    heavy_family.extend(normal.iter().cloned());
    normal.insert(0, "inter".into());
    fonts
        .families
        .insert(FontFamily::Name("heavy".into()), heavy_family);
    ctx.set_fonts(fonts);

    ctx.set_theme(egui::Theme::Dark);
    ctx.all_styles_mut(|style| {
        style.text_styles.insert(TextStyle::Heading, heavy(26.0));
        for (text_style, size) in [
            (TextStyle::Body, 13.5),
            (TextStyle::Button, 13.5),
            (TextStyle::Small, 11.5),
        ] {
            style
                .text_styles
                .insert(text_style, FontId::new(size, FontFamily::Proportional));
        }
        style.spacing.item_spacing = egui::vec2(10.0, 8.0);
        style.spacing.button_padding = egui::vec2(14.0, 7.0);
        style.spacing.slider_width = 240.0;
        style.spacing.interact_size.y = 30.0;
        style.interaction.selectable_labels = false;
        let visuals = &mut style.visuals;
        visuals.override_text_color = Some(TEXT);
        visuals.panel_fill = BACKGROUND;
        visuals.window_fill = PANEL;
        visuals.window_stroke = Stroke::new(1.0, BORDER);
        visuals.extreme_bg_color = SIDEBAR;
    });
    set_accent(ctx, 0);
}

pub fn set_accent(ctx: &egui::Context, index: usize) {
    let color = ACCENTS[index.min(ACCENTS.len() - 1)].1;
    ctx.all_styles_mut(|style| {
        let visuals = &mut style.visuals;
        visuals.hyperlink_color = color;
        visuals.selection.bg_fill = color.gamma_multiply(0.4);
        visuals.selection.stroke = Stroke::new(1.0, color);
        let widgets = &mut visuals.widgets;
        for (widget, fill, border) in [
            (&mut widgets.noninteractive, PANEL, BORDER),
            (&mut widgets.inactive, PANEL_HOVER, BORDER),
            (&mut widgets.hovered, PANEL_HOVER, color),
            (&mut widgets.active, BORDER, color),
            (&mut widgets.open, PANEL_HOVER, BORDER),
        ] {
            widget.bg_fill = fill;
            widget.weak_bg_fill = fill;
            widget.bg_stroke = Stroke::new(1.0, border);
            widget.corner_radius = CornerRadius::same(8);
        }
    });
}
