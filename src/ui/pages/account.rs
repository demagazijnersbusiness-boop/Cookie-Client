//! Microsoft accounts and the wardrobe (3D skin, skin upload, official capes).

use egui::vec2;

use crate::app::state::{AppState, Screen};

use super::super::skin;
use super::super::theme::*;
use super::super::widgets::{button, card, chip, heading, panel, primary_button, thumbnail, title};

pub fn accounts(ui: &mut egui::Ui, app: &mut AppState, logo: &egui::TextureHandle) {
    title(
        ui,
        logo,
        "Accounts",
        "Sign-in happens on Microsoft's own page, in your browser.",
    );
    let profiles = app.accounts.profiles.clone();
    for profile in profiles {
        let active = profile.uuid == app.accounts.selected;
        let face = profile.skin_url.as_deref().and_then(|u| app.skin(u));
        ui.push_id(&profile.uuid, |ui| {
            panel(ui, |ui| {
                ui.horizontal(|ui| {
                    match &face {
                        Some(picture) => {
                            let (rect, _) =
                                ui.allocate_exact_size(vec2(48.0, 48.0), egui::Sense::hover());
                            skin::head(ui.painter(), picture, rect.shrink(3.0));
                        }
                        None => thumbnail(ui, None, logo, 48.0),
                    }
                    ui.vertical(|ui| {
                        heading(ui, &profile.name);
                        let (color, text) = if active {
                            (SUCCESS, "Active account")
                        } else {
                            (MUTED, "Java Edition")
                        };
                        ui.colored_label(color, text);
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if button(ui, "Sign out").clicked() {
                            app.sign_out(&profile.uuid);
                        }
                        if !active && button(ui, "Use").clicked() {
                            app.sign_in(Some(profile.uuid.clone()));
                        }
                    });
                });
            });
        });
    }
    panel(ui, |ui| {
        ui.vertical_centered(|ui| {
            ui.add(egui::Image::new((logo.id(), vec2(72.0, 72.0))));
            heading(ui, "Add a Microsoft account");
            ui.colored_label(MUTED, "Crystal Client never asks for your password.");
            let free = app.job.is_none();
            if primary_button(ui, "SIGN IN WITH MICROSOFT", "", vec2(300.0, 46.0), free).clicked() {
                app.sign_in(None);
            }
        });
    });
}

pub fn wardrobe(ui: &mut egui::Ui, app: &mut AppState, logo: &egui::TextureHandle) {
    title(
        ui,
        logo,
        "Wardrobe",
        "Your official skin and capes. Everyone sees what you pick here.",
    );
    let Some(profile) = app.profile().cloned() else {
        panel(ui, |ui| ui.label("Sign in to see your skin and capes."));
        if button(ui, "Go to Accounts").clicked() {
            app.go_to(Screen::Accounts, ui.ctx());
        }
        return;
    };
    let active = profile.capes.iter().find(|c| c.active);
    let cape = active.and_then(|c| app.skin(&c.url));
    let worn = profile.skin_url.as_deref().and_then(|u| app.skin(u));
    let draft = app
        .skin_draft
        .as_ref()
        .map(|d| (d.image.clone(), d.file.clone()));
    let shown = draft.as_ref().map(|d| d.0.clone()).or(worn);
    let slim = if draft.is_some() {
        app.skin_slim
    } else {
        profile.slim
    };

    ui.horizontal_top(|ui| {
        card().show(ui, |ui| {
            ui.vertical_centered(|ui| {
                ui.set_width(300.0);
                match &shown {
                    Some(picture) => skin::player(
                        ui,
                        picture,
                        cape.as_deref(),
                        slim,
                        vec2(300.0, 410.0),
                        &mut app.turn,
                    ),
                    None => {
                        ui.add_space(150.0);
                        ui.spinner();
                        ui.add_space(230.0);
                    }
                }
                ui.colored_label(MUTED, "Drag to turn");
            });
        });
        ui.vertical(|ui| {
            panel(ui, |ui| {
                heading(ui, &profile.name);
                match &draft {
                    Some((_, file)) => {
                        ui.label(format!("Preview: {file}"));
                        ui.horizontal(|ui| {
                            if chip(ui, "Classic arms", !app.skin_slim) {
                                app.skin_slim = false;
                            }
                            if chip(ui, "Slim arms", app.skin_slim) {
                                app.skin_slim = true;
                            }
                        });
                        let free = app.job.is_none();
                        if primary_button(ui, "UPLOAD SKIN", "", vec2(220.0, 42.0), free).clicked()
                        {
                            app.change_skin(true);
                        }
                        if button(ui, "Cancel").clicked() {
                            app.skin_draft = None;
                        }
                    }
                    None => {
                        ui.colored_label(
                            MUTED,
                            "Pick a .png of 64x64, or drop it anywhere on this window.",
                        );
                        if primary_button(ui, "CHOOSE SKIN FILE", "", vec2(220.0, 42.0), true)
                            .clicked()
                            && let Some(file) = rfd::FileDialog::new()
                                .add_filter("Minecraft skin", &["png"])
                                .pick_file()
                        {
                            app.pick_skin(&file);
                        }
                        if button(ui, "Reset to default skin").clicked() {
                            app.change_skin(false);
                        }
                    }
                }
            });
            ui.add_space(8.0);
            heading(ui, "Capes");
            if profile.capes.is_empty() {
                ui.colored_label(MUTED, "This account has no official capes.");
            }
            ui.horizontal_wrapped(|ui| {
                for cape in &profile.capes {
                    let picture = app.skin(&cape.url);
                    card().show(ui, |ui| {
                        ui.vertical(|ui| {
                            ui.set_width(84.0);
                            if let Some(picture) = &picture {
                                skin::cape(ui, picture, 6.0);
                            }
                            ui.add(egui::Label::new(&cape.name).truncate());
                            if cape.active {
                                ui.colored_label(SUCCESS, "Equipped");
                            } else if button(ui, "Equip").clicked() {
                                app.set_cape(cape.id.clone());
                            }
                        });
                    });
                }
            });
        });
    });
}
