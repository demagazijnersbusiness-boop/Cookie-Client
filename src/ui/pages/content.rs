//! Mod marketplace, installed mods and modpacks.

use egui::vec2;

use crate::app::state::{AppState, PackSource};
use crate::content::Loader;
use crate::content::modrinth::{CATEGORIES, Hit, PAGE, SORTS};

use super::super::Ui;
use super::super::theme::*;
use super::super::widgets::{
    button, chip, heading, panel, primary_button, thumbnail, title, toggle,
};
use super::home::instance_picker;

pub fn mods(ui: &mut egui::Ui, app: &mut AppState, assets: &Ui) {
    let logo = &assets.logo;
    title(
        ui,
        logo,
        "Mods",
        "From Modrinth, matched to the selected installation.",
    );
    ui.horizontal(|ui| {
        instance_picker(ui, app, "mods-instance", 300.0);
        if chip(ui, "Explore", !app.mods_tab_installed) {
            app.mods_tab_installed = false;
            if !app.mod_browser.searched {
                app.search(false);
            }
        }
        if chip(
            ui,
            &format!("Installed ({})", app.mods.len()),
            app.mods_tab_installed,
        ) {
            app.mods_tab_installed = true;
            app.refresh_mods();
        }
    });
    if app.instance().loader == Loader::Vanilla {
        panel(ui, |ui| {
            ui.label("Vanilla loads no mods. Pick or create a Fabric or Quilt installation.")
        });
    } else if app.mods_tab_installed {
        installed(ui, app, assets);
    } else {
        if !app.mod_browser.searched {
            app.search(false);
        }
        browser(ui, app, logo, false);
    }
}

fn installed(ui: &mut egui::Ui, app: &mut AppState, assets: &Ui) {
    panel(ui, |ui| {
        ui.horizontal(|ui| {
            ui.add(egui::Image::new((assets.broken.id(), vec2(56.0, 56.0))));
            ui.vertical(|ui| {
                heading(ui, "Drag a .jar onto this window to add it");
                ui.colored_label(
                    MUTED,
                    "A mod is a program. Only use files from makers you trust.",
                );
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if button(ui, "Browse...").clicked()
                    && let Some(files) = rfd::FileDialog::new()
                        .add_filter("Fabric mod", &["jar"])
                        .pick_files()
                {
                    // Same warning as dragging.
                    app.pending_mods = files;
                }
                if button(ui, "Update all").clicked() {
                    app.update_mods();
                }
            });
        });
    });
    if app.mods.is_empty() {
        ui.colored_label(
            MUTED,
            "No mods yet. The FPS mods are added on first launch.",
        );
    }
    for item in app.mods.clone() {
        ui.push_id(&item.file, |ui| {
            panel(ui, |ui| {
                ui.horizontal(|ui| {
                    let mut enabled = item.enabled;
                    if toggle(ui, &mut enabled, "") {
                        app.change_mod(&item.file, Some(enabled));
                    }
                    ui.vertical(|ui| {
                        heading(ui, &item.title);
                        ui.colored_label(MUTED, format!("{}  {}", item.file, item.number));
                        if let Some(warning) = &item.warning {
                            ui.colored_label(DANGER, warning);
                        }
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if button(ui, "Remove").clicked() {
                            app.change_mod(&item.file, None);
                        }
                        if !item.project.is_empty()
                            && button(ui, "Info").clicked()
                            && let Err(error) = open::that_detached(format!(
                                "https://modrinth.com/mod/{}",
                                item.project
                            ))
                        {
                            app.notice = Some(error.to_string());
                        }
                    });
                });
            });
        });
    }
}

pub fn modpacks(ui: &mut egui::Ui, app: &mut AppState, logo: &egui::TextureHandle) {
    title(
        ui,
        logo,
        "Modpacks",
        "Every modpack gets its own installation (Fabric, Quilt or Vanilla).",
    );
    if button(ui, "Import .mrpack...").clicked()
        && let Some(file) = rfd::FileDialog::new()
            .add_filter("Modrinth modpack", &["mrpack"])
            .pick_file()
    {
        app.install_pack(PackSource::File(file));
    }
    if !app.pack_browser.searched {
        app.search(true);
    }
    browser(ui, app, logo, true);
}

fn browser(ui: &mut egui::Ui, app: &mut AppState, logo: &egui::TextureHandle, packs: bool) {
    let state = if packs {
        &mut app.pack_browser
    } else {
        &mut app.mod_browser
    };
    let mut search = false;
    ui.horizontal(|ui| {
        let field = egui::TextEdit::singleline(&mut state.text)
            .hint_text("Search...")
            .desired_width(320.0)
            .margin(8.0);
        let response = ui.add(field);
        search |= response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        search |= button(ui, "Search").clicked();
        egui::ComboBox::from_id_salt(("sort", packs))
            .selected_text(SORTS[state.sort].1)
            .show_ui(ui, |ui| {
                for (index, (_, label)) in SORTS.iter().enumerate() {
                    search |= ui
                        .selectable_value(&mut state.sort, index, *label)
                        .changed();
                }
            });
    });
    if search {
        state.page = 0;
    }
    let (loading, error, page, hits) = (
        state.loading,
        state.error.clone(),
        state.page,
        state.hits.clone(),
    );
    let mut next_page = None;
    if loading {
        ui.horizontal(|ui| {
            ui.spinner();
            ui.label("Searching Modrinth...");
        });
    }
    if let Some(error) = error {
        ui.colored_label(DANGER, error);
        search |= button(ui, "Try again").clicked();
    } else if !loading && hits.is_empty() {
        ui.colored_label(MUTED, "Nothing found for this version and loader.");
    }
    let side = if packs { 0.0 } else { 168.0 };
    let category = app.mod_browser.category;
    let mut chosen = None;
    ui.horizontal_top(|ui| {
        let width = ui.available_width() - side - if packs { 0.0 } else { 12.0 };
        ui.vertical(|ui| {
            ui.set_width(width);
            for hit in &hits {
                ui.push_id(&hit.project_id, |ui| result_card(ui, app, logo, hit, packs));
            }
        });
        if !packs {
            ui.vertical(|ui| {
                ui.set_width(side);
                heading(ui, "Categories");
                for (index, (label, ..)) in CATEGORIES.iter().enumerate() {
                    if chip(ui, label, category == index) {
                        chosen = Some(index);
                    }
                }
            });
        }
    });
    if let Some(index) = chosen {
        app.mod_browser.category = index;
        app.mod_browser.page = 0;
        search = true;
    }
    ui.horizontal(|ui| {
        if page > 0 && button(ui, "Previous").clicked() {
            next_page = Some(page - 1);
        }
        ui.colored_label(MUTED, format!("Page {}", page + 1));
        if hits.len() == PAGE && button(ui, "Next").clicked() {
            next_page = Some(page + 1);
        }
    });
    if let Some(page) = next_page {
        if packs {
            app.pack_browser.page = page
        } else {
            app.mod_browser.page = page
        }
        search = true;
    }
    if search {
        app.search(packs);
    }
}

fn result_card(
    ui: &mut egui::Ui,
    app: &mut AppState,
    logo: &egui::TextureHandle,
    hit: &Hit,
    packs: bool,
) {
    let icon = app.image(&hit.icon);
    let installed = !packs && app.mods.iter().any(|m| m.project == hit.project_id);
    panel(ui, |ui| {
        ui.horizontal(|ui| {
            thumbnail(ui, icon.as_ref(), logo, 56.0);
            ui.vertical(|ui| {
                ui.set_width((ui.available_width() - 140.0).max(200.0));
                ui.horizontal(|ui| {
                    heading(ui, &hit.title);
                    ui.colored_label(MUTED, format!("by {}", hit.author));
                });
                ui.add(egui::Label::new(&hit.description).truncate());
                let loader = if packs {
                    "Modpack".to_owned()
                } else {
                    app.instance().loader.label().to_owned()
                };
                let detail = format!(
                    "{} downloads  |  {loader}  |  up to {}  |  {}",
                    compact(hit.downloads),
                    hit.latest_game,
                    hit.categories
                );
                ui.add(
                    egui::Label::new(egui::RichText::new(detail).small().color(MUTED)).truncate(),
                );
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let text = if installed {
                    "INSTALLED"
                } else if packs {
                    "INSTALL"
                } else {
                    "INSTALL"
                };
                let free = app.job.is_none() && !installed;
                if primary_button(ui, text, "", vec2(120.0, 36.0), free).clicked() {
                    if packs {
                        app.install_pack(PackSource::Modrinth(
                            hit.project_id.clone(),
                            hit.title.clone(),
                        ));
                    } else {
                        app.install_mod(hit.project_id.clone(), hit.title.clone());
                    }
                }
            });
        });
    });
}

fn compact(number: u64) -> String {
    match number {
        n if n >= 1_000_000 => format!("{:.1}M", n as f64 / 1e6),
        n if n >= 1_000 => format!("{:.1}k", n as f64 / 1e3),
        n => n.to_string(),
    }
}
