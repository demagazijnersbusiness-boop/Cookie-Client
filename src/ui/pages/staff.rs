//! Owner and mod tools: announcements and free crystals. The server checks the
//! role again for every request; this page only shows the buttons.

use egui::vec2;
use serde_json::json;

use crate::app::state::AppState;

use super::super::Ui;
use super::super::theme::*;
use super::super::widgets::{button, heading, panel, primary_button, title};

pub fn show(ui: &mut egui::Ui, app: &mut AppState, assets: &Ui) {
    let role = app.role();
    if role.is_empty() {
        panel(ui, |ui| {
            ui.label("This page is for the Crystal Client staff.")
        });
        return;
    }
    title(
        ui,
        &assets.logo,
        "Staff",
        &format!("You are signed in as {}.", role.to_uppercase()),
    );

    panel(ui, |ui| {
        heading(ui, "Global announcement");
        ui.colored_label(
            MUTED,
            "Everyone on your Crystal server sees it, in the launcher and in game, for 10 minutes.",
        );
        ui.add(
            egui::TextEdit::singleline(&mut app.staff.message)
                .hint_text("Type your message...")
                .char_limit(120)
                .desired_width(f32::INFINITY),
        );
        ui.horizontal(|ui| {
            let ready = !app.staff.message.trim().is_empty();
            if primary_button(ui, "SEND TO EVERYONE", "", vec2(220.0, 40.0), ready).clicked() {
                let body = json!({ "text": app.staff.message.trim() });
                app.cookie_call("/v1/staff/announce", Some(body), "Announcement sent.");
                app.staff.message.clear();
            }
            if button(ui, "Remove current announcement").clicked() {
                app.cookie_call("/v1/staff/clear", Some(json!({})), "Announcement removed.");
            }
        });
    });
    ui.add_space(8.0);

    panel(ui, |ui| {
        heading(ui, "Give for free");
        ui.checkbox(&mut app.staff.everyone, "Everyone who is playing right now");
        ui.add_enabled(
            !app.staff.everyone,
            egui::TextEdit::singleline(&mut app.staff.to)
                .hint_text("Player name")
                .char_limit(16)
                .desired_width(260.0),
        );
        egui::Grid::new("gift")
            .spacing(vec2(12.0, 8.0))
            .show(ui, |ui| {
                ui.label("Crystals");
                ui.add(egui::DragValue::new(&mut app.staff.crystals).range(0..=10_000));
                ui.end_row();
                ui.label("Days of Crystal+");
                ui.add(egui::DragValue::new(&mut app.staff.days).range(0..=365));
                ui.end_row();
            });
        let ready = (app.staff.everyone || !app.staff.to.trim().is_empty())
            && (app.staff.crystals > 0 || app.staff.days > 0);
        if primary_button(ui, "GIVE", "", vec2(160.0, 40.0), ready).clicked() {
            let body = json!({
                "to": app.staff.to.trim(),
                "everyone": app.staff.everyone,
                "crystals": app.staff.crystals,
                "plus_days": app.staff.days,
            });
            app.cookie_call("/v1/staff/gift", Some(body), "Given.");
            // A second click must not give it twice.
            app.staff.crystals = 0;
            app.staff.days = 0;
        }
    });
}
