//! "Play" (your installations) and "Versions" (create new ones).

use egui::vec2;

use crate::app::state::{AppState, Screen};
use crate::content::Loader;
use crate::minecraft::manifest::Kind;

use super::super::theme::*;
use super::super::widgets::{button, chip, heading, panel, primary_button, thumbnail, title};

pub fn play(ui: &mut egui::Ui, app: &mut AppState, logo: &egui::TextureHandle) {
    title(
        ui,
        logo,
        "Play",
        "Each installation has its own mods, worlds and settings.",
    );
    let busy = app.job.is_some() || app.running.is_some();
    let instances = app.instances.clone();
    for instance in instances {
        let selected = instance.id == app.settings.selected_instance;
        ui.push_id(&instance.id, |ui| {
            panel(ui, |ui| {
                ui.horizontal(|ui| {
                    thumbnail(ui, None, logo, 52.0);
                    ui.vertical(|ui| {
                        heading(ui, &instance.name);
                        ui.colored_label(MUTED, instance.describe());
                        if selected {
                            ui.colored_label(accent(ui.ctx()), "Selected");
                        }
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if primary_button(ui, "PLAY", "", vec2(120.0, 40.0), !busy).clicked() {
                            app.select(&instance.id);
                            app.play(None);
                        }
                        if button(ui, "Mods").clicked() {
                            app.select(&instance.id);
                            app.go_to(Screen::Mods, ui.ctx());
                        }
                        if button(ui, "Open folder").clicked() {
                            let dir = instance.dir(&app.data_dir());
                            if let Err(error) = std::fs::create_dir_all(&dir)
                                .and_then(|()| open::that_detached(&dir))
                            {
                                app.notice = Some(format!("Cannot open the folder: {error}"));
                            }
                        }
                        if !selected && button(ui, "Select").clicked() {
                            app.select(&instance.id);
                        }
                        if app.instances.len() > 1 && button(ui, "Delete").clicked() {
                            app.delete_instance(&instance.id);
                            app.message = Some(
                                "Removed from the list. The folder with your worlds is still there.".into(),
                            );
                        }
                    });
                });
            });
        });
    }
    if button(ui, "+ New installation").clicked() {
        app.go_to(Screen::Versions, ui.ctx());
    }
}

pub fn versions(ui: &mut egui::Ui, app: &mut AppState, logo: &egui::TextureHandle) {
    title(
        ui,
        logo,
        "Versions",
        "Straight from Mojang's official version list.",
    );
    if let Some(error) = app.manifest_error.clone() {
        panel(ui, |ui| {
            ui.colored_label(DANGER, error);
            if button(ui, "Try again").clicked() {
                app.load_manifest();
            }
        });
        return;
    }
    if app.manifest.versions.is_empty() {
        ui.spinner();
        return;
    }
    panel(ui, |ui| {
        heading(ui, "New installation");
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut app.new_name)
                    .hint_text("Name (optional)")
                    .desired_width(200.0)
                    .margin(7.0),
            );
            for loader in Loader::ALL {
                if chip(ui, loader.label(), app.new_loader == loader) {
                    app.new_loader = loader;
                }
            }
        });
        ui.horizontal(|ui| {
            let text = format!(
                "Minecraft {} - {}",
                app.selected_version,
                app.new_loader.label()
            );
            if primary_button(
                ui,
                "CREATE INSTALLATION",
                "",
                vec2(220.0, 40.0),
                !app.selected_version.is_empty(),
            )
            .clicked()
            {
                app.create_instance();
            }
            ui.colored_label(MUTED, text);
        });
        ui.colored_label(
            MUTED,
            "Fabric and Quilt mostly support 1.14 and newer. Forge and NeoForge are not supported yet.",
        );
    });
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        for (index, label) in ["Releases", "Snapshots", "Beta", "Alpha"]
            .into_iter()
            .enumerate()
        {
            if chip(ui, label, app.version_filter[index]) {
                app.version_filter[index] = !app.version_filter[index];
            }
        }
        ui.add(
            egui::TextEdit::singleline(&mut app.version_search)
                .hint_text("Search, e.g. 1.8")
                .desired_width(140.0)
                .margin(6.0),
        );
    });

    let manifest = app.manifest.clone();
    let shown: Vec<_> = manifest
        .versions
        .iter()
        .filter(|v| {
            let index = match v.kind {
                Kind::Release => 0,
                Kind::Snapshot => 1,
                Kind::Beta => 2,
                Kind::Alpha => 3,
            };
            app.version_filter[index] && v.id.contains(app.version_search.trim())
        })
        .collect();
    // Only visible rows are drawn, so the long list stays fast.
    egui::ScrollArea::vertical()
        .id_salt("versions")
        .max_height(300.0)
        .auto_shrink([false, true])
        .show_rows(ui, 32.0, shown.len(), |ui, rows| {
            for version in &shown[rows] {
                let selected = app.selected_version == version.id;
                let latest = if version.id == manifest.latest {
                    "  (latest)"
                } else {
                    ""
                };
                ui.horizontal(|ui| {
                    if chip(ui, &version.id, selected) {
                        app.selected_version = version.id.clone();
                    }
                    ui.colored_label(
                        MUTED,
                        format!("{:?}  -  {}{latest}", version.kind, version.released),
                    );
                });
            }
        });
}
