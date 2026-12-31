//! Custom-painted controls shared by every screen.

use egui::{Align2, Color32, FontId, Rect, Response, Sense, Stroke, Ui, pos2, vec2};

use super::theme::*;

pub fn card() -> egui::Frame {
    egui::Frame::new()
        .fill(PANEL)
        .stroke(Stroke::new(1.0, BORDER))
        .corner_radius(RADIUS)
        .inner_margin(16.0)
}

/// Full-width card.
pub fn panel<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    card()
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        })
        .inner
}

/// Page header with the cookie mark, used on every screen.
pub fn title(ui: &mut Ui, _logo: &egui::TextureHandle, text: &str, subtitle: &str) {
    ui.spacing_mut().item_spacing.y = 8.0;
    ui.heading(text);
    ui.colored_label(MUTED, subtitle);
    ui.add_space(8.0);
}

pub fn heading(ui: &mut Ui, text: &str) {
    ui.label(egui::RichText::new(text).font(heavy(15.0)));
}

/// The main call-to-action: a raised cookie-coloured block that lifts on hover.
pub fn primary_button(
    ui: &mut Ui,
    text: &str,
    detail: &str,
    size: egui::Vec2,
    enabled: bool,
) -> Response {
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(size, sense);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, text));
    paint_primary(ui, rect, &response, text, detail, enabled);
    if enabled {
        response.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        response
    }
}

pub fn paint_primary(
    ui: &Ui,
    rect: Rect,
    response: &Response,
    text: &str,
    detail: &str,
    enabled: bool,
) {
    let hover =
        ui.ctx()
            .animate_bool_with_time(response.id, enabled && response.hovered(), HOVER_SECONDS);
    let pressed = enabled && response.is_pointer_button_down_on();
    let face = rect.translate(vec2(0.0, if pressed { 3.0 } else { -2.0 * hover }));
    let color = if enabled { accent(ui.ctx()) } else { BORDER };
    let painter = ui.painter();
    if hover > 0.0 {
        painter.rect_filled(
            face.expand(5.0 * hover),
            RADIUS + 4,
            color.gamma_multiply(0.16 * hover),
        );
    }
    painter.rect_filled(
        rect.translate(vec2(0.0, 4.0)),
        RADIUS,
        color.lerp_to_gamma(Color32::BLACK, 0.45),
    );
    painter.rect_filled(
        face,
        RADIUS,
        color.lerp_to_gamma(Color32::WHITE, 0.14 * hover),
    );
    let ink = if enabled { ON_ACCENT } else { MUTED };
    let big = (rect.height() * 0.34).clamp(14.0, 24.0);
    if detail.is_empty() {
        painter.text(face.center(), Align2::CENTER_CENTER, text, heavy(big), ink);
    } else {
        painter.text(
            face.center() - vec2(0.0, 8.0),
            Align2::CENTER_CENTER,
            text,
            heavy(big),
            ink,
        );
        painter.text(
            face.center() + vec2(0.0, 15.0),
            Align2::CENTER_CENTER,
            detail,
            FontId::proportional(11.5),
            ink,
        );
    }
}

pub fn button(ui: &mut Ui, text: &str) -> Response {
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_owned(), FontId::proportional(13.0), TEXT);
    let size = vec2(galley.size().x + 28.0, 30.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), text));
    let hover = ui
        .ctx()
        .animate_bool_with_time(response.id, response.hovered(), HOVER_SECONDS);
    let fill = PANEL_HOVER.lerp_to_gamma(BORDER, hover);
    let edge = BORDER.lerp_to_gamma(accent(ui.ctx()), hover);
    ui.painter().rect(
        rect,
        8,
        fill,
        Stroke::new(1.0, edge),
        egui::StrokeKind::Inside,
    );
    ui.painter()
        .galley(rect.center() - galley.size() / 2.0, galley, TEXT);
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Selectable pill, used for tabs, categories and filters.
pub fn chip(ui: &mut Ui, text: &str, selected: bool) -> bool {
    let color = if selected { ON_ACCENT } else { MUTED };
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_owned(), FontId::proportional(13.0), color);
    let (rect, response) =
        ui.allocate_exact_size(vec2(galley.size().x + 26.0, 28.0), Sense::click());
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, selected, text));
    let fill = if selected {
        accent(ui.ctx())
    } else if response.hovered() {
        PANEL_HOVER
    } else {
        PANEL
    };
    ui.painter().rect(
        rect,
        14,
        fill,
        Stroke::new(1.0, BORDER),
        egui::StrokeKind::Inside,
    );
    ui.painter()
        .galley(rect.center() - galley.size() / 2.0, galley, color);
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .clicked()
}

/// On/off switch.
pub fn toggle(ui: &mut Ui, on: &mut bool, label: &str) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        let (rect, mut response) = ui.allocate_exact_size(vec2(36.0, 20.0), Sense::click());
        if response.clicked() {
            *on = !*on;
            changed = true;
            response.mark_changed();
        }
        response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, *on, label));
        let t = ui
            .ctx()
            .animate_bool_with_time(response.id, *on, HOVER_SECONDS);
        ui.painter()
            .rect_filled(rect, 10, BORDER.lerp_to_gamma(accent(ui.ctx()), t));
        let x = egui::lerp(rect.left() + 10.0..=rect.right() - 10.0, t);
        ui.painter()
            .circle_filled(pos2(x, rect.center().y), 7.5, TEXT);
        if !label.is_empty() {
            ui.label(label);
        }
    });
    changed
}

/// Fills `rect` with a texture without stretching it.
pub fn cover(
    painter: &egui::Painter,
    texture: &egui::TextureHandle,
    rect: Rect,
    radius: u8,
    tint: Color32,
) {
    let size = texture.resolution_vec2();
    let scale = (rect.width() / size.x).max(rect.height() / size.y);
    let part = rect.size() / (size * scale);
    let uv = Rect::from_center_size(pos2(0.5, 0.5), part);
    painter.add(egui::epaint::RectShape::filled(rect, radius, tint).with_texture(texture.id(), uv));
}

/// Square picture slot; shows the cookie while loading.
pub fn thumbnail(
    ui: &mut Ui,
    texture: Option<&egui::TextureHandle>,
    logo: &egui::TextureHandle,
    side: f32,
) {
    let (rect, _) = ui.allocate_exact_size(vec2(side, side), Sense::hover());
    match texture {
        Some(texture) => cover(ui.painter(), texture, rect, 10, Color32::WHITE),
        None => {
            ui.painter().rect_filled(rect, 10, PANEL_HOVER);
            cover(
                ui.painter(),
                logo,
                rect.shrink(side * 0.22),
                0,
                Color32::from_white_alpha(90),
            );
        }
    }
}

#[derive(Clone, Copy)]
pub enum Icon {
    Home,
    Play,
    Versions,
    Mods,
    Packs,
    Servers,
    Cosmetics,
    Settings,
    Pass,
    Plus,
    Friends,
    Staff,
}

/// Icon-only entry of the left rail; the name shows as a tooltip.
pub fn rail_button(ui: &mut Ui, icon: Icon, text: &str, selected: bool) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(44.0, 44.0), Sense::click());
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, selected, text));
    let hover = ui
        .ctx()
        .animate_bool_with_time(response.id, response.hovered(), HOVER_SECONDS);
    let accent = accent(ui.ctx());
    let painter = ui.painter();
    if selected {
        painter.rect_filled(rect, 10, accent.gamma_multiply(0.18));
        let bar = Rect::from_min_size(rect.left_top() + vec2(-10.0, 10.0), vec2(3.0, 24.0));
        painter.rect_filled(bar, 2, accent);
    } else {
        painter.rect_filled(rect, 10, PANEL_HOVER.gamma_multiply(hover));
    }
    let color = if selected {
        accent
    } else {
        MUTED.lerp_to_gamma(TEXT, hover)
    };
    draw_icon(painter, icon, rect.center(), color);
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(text)
}

/// Thin progress bar with rounded ends.
pub fn meter(ui: &mut Ui, fraction: f32, width: f32, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(vec2(width, 8.0), Sense::hover());
    ui.painter().rect_filled(rect, 4, BORDER);
    let mut filled = rect;
    filled.set_width(width * fraction.clamp(0.0, 1.0));
    if filled.width() > 0.5 {
        ui.painter().rect_filled(filled, 4, color);
    }
}

fn draw_icon(painter: &egui::Painter, icon: Icon, c: egui::Pos2, color: Color32) {
    let line = Stroke::new(1.7, color);
    let p = |x: f32, y: f32| c + vec2(x, y);
    let path = |points: &[(f32, f32)]| {
        painter.add(egui::Shape::line(
            points.iter().map(|(x, y)| p(*x, *y)).collect(),
            line,
        ));
    };
    let boxed = |x: f32, y: f32, w: f32, h: f32| {
        painter.rect_stroke(
            Rect::from_min_size(p(x, y), vec2(w, h)),
            2,
            line,
            egui::StrokeKind::Middle,
        );
    };
    match icon {
        // A megaphone.
        Icon::Staff => {
            path(&[
                (-8.0, -2.0),
                (-3.0, -2.0),
                (7.0, -7.0),
                (7.0, 7.0),
                (-3.0, 2.0),
                (-8.0, 2.0),
                (-8.0, -2.0),
            ]);
            path(&[(-5.0, 2.0), (-3.0, 8.0), (0.0, 7.0), (-1.0, 3.0)]);
        }
        Icon::Home => {
            path(&[(-8.0, -1.0), (0.0, -8.0), (8.0, -1.0)]);
            path(&[(-6.0, -1.0), (-6.0, 7.0), (6.0, 7.0), (6.0, -1.0)]);
        }
        Icon::Play => path(&[(-5.0, -7.0), (7.0, 0.0), (-5.0, 7.0), (-5.0, -7.0)]),
        Icon::Versions => {
            path(&[
                (0.0, -8.0),
                (8.0, -4.0),
                (0.0, 0.0),
                (-8.0, -4.0),
                (0.0, -8.0),
            ]);
            path(&[(-8.0, 0.0), (0.0, 4.0), (8.0, 0.0)]);
            path(&[(-8.0, 4.0), (0.0, 8.0), (8.0, 4.0)]);
        }
        Icon::Mods => {
            boxed(-8.0, -1.0, 7.0, 8.0);
            boxed(1.0, -1.0, 7.0, 8.0);
            boxed(-4.0, -8.0, 7.0, 7.0);
        }
        Icon::Packs => {
            path(&[
                (0.0, -8.0),
                (8.0, -4.0),
                (8.0, 4.0),
                (0.0, 8.0),
                (-8.0, 4.0),
                (-8.0, -4.0),
                (0.0, -8.0),
            ]);
            path(&[(-8.0, -4.0), (0.0, 0.0), (8.0, -4.0)]);
            path(&[(0.0, 0.0), (0.0, 8.0)]);
        }
        Icon::Servers => {
            for y in [-7.0, 1.0] {
                boxed(-8.0, y, 16.0, 6.0);
                painter.circle_filled(p(-4.0, y + 3.0), 1.2, color);
            }
        }
        Icon::Cosmetics => path(&[
            (-3.0, -7.0),
            (-8.0, -3.0),
            (-5.0, 0.0),
            (-4.0, -1.0),
            (-4.0, 8.0),
            (4.0, 8.0),
            (4.0, -1.0),
            (5.0, 0.0),
            (8.0, -3.0),
            (3.0, -7.0),
            (0.0, -5.0),
            (-3.0, -7.0),
        ]),
        Icon::Settings => {
            for (y, knob) in [(-5.0, 3.0), (0.0, -4.0), (5.0, 1.0)] {
                path(&[(-8.0, y), (8.0, y)]);
                painter.circle_filled(p(knob, y), 2.5, color);
            }
        }
        Icon::Pass => {
            boxed(-9.0, -6.0, 18.0, 12.0);
            path(&[(-3.0, -6.0), (-3.0, 6.0)]);
            painter.circle_filled(p(3.0, 0.0), 2.2, color);
        }
        Icon::Plus => {
            painter.circle_stroke(c, 8.5, line);
            path(&[(0.0, -4.0), (0.0, 4.0)]);
            path(&[(-4.0, 0.0), (4.0, 0.0)]);
        }
        Icon::Friends => {
            painter.circle_stroke(p(-3.0, -3.5), 3.4, line);
            path(&[
                (-9.0, 7.0),
                (-8.0, 3.0),
                (-5.0, 2.0),
                (-1.0, 2.0),
                (2.0, 3.0),
                (3.0, 7.0),
            ]);
            painter.circle_stroke(p(5.0, -4.5), 2.6, line);
            path(&[(5.0, 1.0), (8.0, 2.0), (9.0, 5.0)]);
        }
    }
}
