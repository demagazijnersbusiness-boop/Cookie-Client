use egui::{Align2, Color32, CornerRadius, Rect, Sense, Stroke, pos2, vec2};

use crate::app::state::{AppState, Screen};

use super::super::Ui;
use super::super::theme::*;
use super::super::widgets::{button, card, cover, heading, meter, paint_primary};

pub fn show(ui: &mut egui::Ui, app: &mut AppState, assets: &Ui) {
    hero(ui, app, assets);
    ui.add_space(14.0);
    pass_strip(ui, app, assets);
    ui.add_space(14.0);
    news(ui, app);
}

fn hero(ui: &mut egui::Ui, app: &mut AppState, assets: &Ui) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 340.0), Sense::hover());
    let painter = ui.painter_at(rect);
    cover(&painter, &assets.hero, rect, 14, Color32::WHITE);
    painter.rect_filled(rect, 14, Color32::from_black_alpha(95));

    let center = rect.center().x;
    let plus = app.is_plus();
    let mark = if plus { &assets.plus } else { &assets.logo };
    let logo = Rect::from_center_size(pos2(center, rect.top() + 70.0), vec2(92.0, 92.0));
    cover(&painter, mark, logo, 0, Color32::WHITE);
    painter.text(
        pos2(center, rect.top() + 143.0),
        Align2::CENTER_CENTER,
        "CRYSTAL CLIENT",
        heavy(32.0),
        Color32::WHITE,
    );

    // Launch button.
    let button = Rect::from_center_size(pos2(center, rect.top() + 214.0), vec2(330.0, 66.0));
    let busy = app.job.is_some() || app.running.is_some();
    let response = ui.interact(button, ui.scope_id().with("hero-play"), Sense::click());
    let title = if app.running.is_some() {
        "RUNNING".to_owned()
    } else if app.job.is_some() {
        "WORKING...".to_owned()
    } else {
        format!("LAUNCH {}", app.instance().game_version)
    };
    let detail = match app.profile() {
        Some(p) => format!("Play as {}", p.name),
        None => "Sign in first".to_owned(),
    };
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, !busy, &title));
    paint_primary(ui, button, &response, &title, &detail, !busy);
    if !busy
        && response
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .clicked()
    {
        app.play(None);
    }

    let picker = Rect::from_center_size(pos2(center, rect.top() + 290.0), vec2(330.0, 30.0));
    let mut area = ui.new_child(egui::UiBuilder::new().max_rect(picker));
    instance_picker(&mut area, app, "home-instance", 330.0);
}

fn pass_strip(ui: &mut egui::Ui, app: &mut AppState, assets: &Ui) {
    card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.add(egui::Image::new((assets.logo.id(), vec2(40.0, 40.0))));
            ui.vertical(|ui| {
                heading(ui, "2027 Event Pass");
                match &app.cookie {
                    Some(me) if me.pass.open => {
                        let per = me.pass.xp_per_tier.max(1);
                        ui.colored_label(MUTED, format!("Tier {}", me.pass.tier));
                        meter(ui, (me.pass.xp % per) as f32 / per as f32, 320.0, GOLD);
                    }
                    Some(_) => {
                        ui.colored_label(
                            MUTED,
                            "Starts January 1, 2027. Playing earns XP and crystals.",
                        );
                    }
                    None => {
                        ui.colored_label(MUTED, "Play to earn crystals and get Crystal+.");
                    }
                }
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if button(ui, "Open pass").clicked() {
                    app.go_to(Screen::Pass, ui.ctx());
                }
            });
        });
    });
}

pub fn instance_picker(ui: &mut egui::Ui, app: &mut AppState, id: &str, width: f32) {
    let current = app.instance();
    let label = format!("{}  ({})", current.name, current.describe());
    let mut chosen = None;
    egui::ComboBox::from_id_salt(id)
        .width(width)
        .selected_text(label)
        .show_ui(ui, |ui| {
            for instance in &app.instances {
                let selected = instance.id == app.settings.selected_instance;
                if ui
                    .selectable_label(
                        selected,
                        format!("{}  ({})", instance.name, instance.describe()),
                    )
                    .clicked()
                {
                    chosen = Some(instance.id.clone());
                }
            }
        });
    if let Some(id) = chosen {
        app.select(&id);
    }
}

/// Three news cards with the picture on top.
fn news(ui: &mut egui::Ui, app: &mut AppState) {
    heading(ui, "Minecraft news");
    if app.news.is_empty() {
        ui.colored_label(MUTED, "News has not loaded yet.");
        return;
    }
    let items: Vec<_> = app
        .news
        .iter()
        .take(3)
        .map(|n| (n.title.clone(), n.summary.clone(), n.image.clone()))
        .collect();
    ui.columns(3, |columns| {
        for (ui, (title, summary, url)) in columns.iter_mut().zip(items) {
            let texture = app.image(&url);
            let width = ui.available_width();
            let (rect, _) = ui.allocate_exact_size(vec2(width, 226.0), Sense::hover());
            ui.painter().rect(
                rect,
                10,
                PANEL,
                Stroke::new(1.0, BORDER),
                egui::StrokeKind::Inside,
            );
            let picture = Rect::from_min_size(rect.min, vec2(width, 130.0));
            match &texture {
                Some(texture) => cover(ui.painter(), texture, picture, 10, Color32::WHITE),
                None => {
                    ui.painter()
                        .rect_filled(picture, CornerRadius::same(10), PANEL_HOVER);
                }
            }
            let inner = Rect::from_min_max(
                pos2(rect.left() + 12.0, picture.bottom() + 8.0),
                rect.max - vec2(12.0, 8.0),
            );
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(inner));
            child.set_clip_rect(inner);
            child.spacing_mut().item_spacing.y = 3.0;
            child.add(egui::Label::new(egui::RichText::new(title).font(heavy(13.5))).truncate());
            child.add(egui::Label::new(egui::RichText::new(summary).small().color(MUTED)).wrap());
        }
    });
}
