use crate::app::state::AppState;
use crate::settings::{FPS_RANGE, SCALE_RANGE, Settings};

use super::super::theme::*;
use super::super::widgets::{button, chip, heading, panel, title, toggle};

pub fn show(ui: &mut egui::Ui, app: &mut AppState, logo: &egui::TextureHandle) {
    title(ui, logo, "Settings", "Saved automatically.");
    let before = app.settings.clone();
    let owned: Vec<bool> = (0..ACCENTS.len()).map(|i| app.owns_accent(i)).collect();
    let s = &mut app.settings;
    let mut dragging = false;
    let field = |ui: &mut egui::Ui, label: &str, text: &mut String, hint: &str| {
        ui.label(label);
        ui.add(
            egui::TextEdit::singleline(text)
                .hint_text(hint)
                .desired_width(f32::INFINITY)
                .margin(7.0),
        );
    };
    panel(ui, |ui| {
        heading(ui, "Minecraft");
        ui.add(egui::Slider::new(&mut s.memory_gb, 2..=16).text("GB memory"));
        ui.horizontal(|ui| {
            ui.label("Resolution");
            ui.add(egui::DragValue::new(&mut s.width).range(640..=7680));
            ui.label("x");
            ui.add(egui::DragValue::new(&mut s.height).range(360..=4320));
        });
        toggle(ui, &mut s.game_fullscreen, "Game in fullscreen");
        toggle(ui, &mut s.max_fps, "Maximum FPS in game (no limit)");
        ui.add_enabled_ui(!s.max_fps, |ui| {
            toggle(ui, &mut s.game_vsync, "VSync in game");
        });
    });
    panel(ui, |ui| {
        heading(ui, "Java and folders");
        field(
            ui,
            "Java program",
            &mut s.java_path,
            "Empty = the right Java from Mojang, automatically",
        );
        if button(ui, "Choose Java...").clicked()
            && let Some(file) = rfd::FileDialog::new().pick_file()
        {
            s.java_path = file.display().to_string();
        }
        field(ui, "Java arguments", &mut s.java_args, "");
        field(
            ui,
            "Download and install folder",
            &mut s.data_dir,
            "Empty = default folder",
        );
        if button(ui, "Choose folder...").clicked()
            && let Some(folder) = rfd::FileDialog::new().pick_folder()
        {
            s.data_dir = folder.display().to_string();
        }
    });
    panel(ui, |ui| {
        heading(ui, "Look and launcher");
        ui.horizontal(|ui| {
            ui.label("Accent colour");
            for (index, (name, _)) in ACCENTS.iter().enumerate() {
                if owned[index] {
                    if chip(ui, name, s.accent == index) {
                        s.accent = index;
                    }
                } else {
                    ui.colored_label(MUTED, format!("{name} (event pass)"));
                }
            }
        });
        // Applying the scale while dragging would move the slider under the mouse.
        let id = egui::Id::unique("scale-draft");
        let mut scale = ui.data(|d| d.get_temp::<f32>(id)).unwrap_or(s.ui_scale);
        let slider = ui.add(egui::Slider::new(&mut scale, SCALE_RANGE).text("Interface size"));
        if slider.dragged() {
            dragging = true;
            ui.data_mut(|d| d.insert_temp(id, scale));
        } else {
            s.ui_scale = scale;
            ui.data_mut(|d| d.remove::<f32>(id));
        }
        toggle(ui, &mut s.animations, "Animations");
        toggle(ui, &mut s.vsync, "Launcher VSync");
        ui.add(egui::Slider::new(&mut s.fps_limit, FPS_RANGE).text("Launcher FPS limit"));
        toggle(ui, &mut s.fullscreen, "Launcher in fullscreen");
        toggle(ui, &mut s.show_stats, "Show launcher FPS and frame time");
    });
    panel(ui, |ui| {
        heading(ui, "Crystal server");
        field(
            ui,
            "Address for crystals, Crystal+, friends and name badges",
            &mut s.service_url,
            "https://...",
        );
    });
    panel(ui, |ui| {
        ui.colored_label(
            MUTED,
            format!(
                "Crystal Client {}. Mods and modpacks come from Modrinth and belong to their makers.",
                env!("CARGO_PKG_VERSION")
            ),
        );
        ui.colored_label(
            MUTED,
            "Not an official Minecraft product. Not approved by or associated with Mojang or Microsoft.",
        );
    });
    ui.horizontal(|ui| {
        if button(ui, "Restore defaults").clicked() {
            let selected = std::mem::take(&mut s.selected_instance);
            *s = Settings {
                selected_instance: selected,
                ..Settings::default()
            };
        }
        if button(ui, "Open log folder").clicked()
            && let Err(error) = open::that_detached(app.store.dir())
        {
            app.notice = Some(error.to_string());
        }
    });
    if app.settings != before && !dragging {
        app.save_settings();
    }
}
