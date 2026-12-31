use crate::app::state::{AppState, PingState, ServerRow};

use super::super::theme::*;
use super::super::widgets::{button, heading, panel, primary_button, thumbnail, title};

enum Action {
    Join(String),
    Refresh(usize),
    Edit(usize),
    Remove(usize),
}

pub fn show(ui: &mut egui::Ui, app: &mut AppState, logo: &egui::TextureHandle) {
    title(
        ui,
        logo,
        "Multiplayer",
        "Live server status. Join starts the selected installation right away.",
    );
    let mut action = None;
    panel(ui, |ui| {
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut app.direct_address)
                    .hint_text("Direct connect: address")
                    .desired_width(320.0)
                    .margin(8.0),
            );
            if button(ui, "Join").clicked() {
                let address = app.direct_address.trim().to_owned();
                match crate::networking::server_status::parse_address(&address) {
                    Ok(_) => action = Some(Action::Join(address)),
                    Err(error) => app.notice = Some(error.to_string()),
                }
            }
        });
        ui.horizontal(|ui| {
            let edit = |text| {
                egui::TextEdit::singleline(text)
                    .desired_width(200.0)
                    .margin(8.0)
            };
            ui.add(edit(&mut app.form.name).hint_text("Name (optional)"));
            let address = ui.add(edit(&mut app.form.address).hint_text("Server address"));
            let entered = address.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            let label = if app.form.editing.is_some() {
                "Save"
            } else {
                "Add"
            };
            if (button(ui, label).clicked() || entered)
                && let Some(index) = app.submit_form()
            {
                app.refresh(index, ui.ctx());
            }
            if app.form.editing.is_some() && button(ui, "Cancel").clicked() {
                app.form = Default::default();
            }
        });
        if let Some(error) = &app.form.error {
            ui.colored_label(DANGER, error);
        }
    });
    if app.servers.is_empty() {
        ui.colored_label(MUTED, "No saved servers yet.");
    } else if button(ui, "Refresh all").clicked() {
        app.refresh_all(ui.ctx());
    }
    for (index, server) in app.servers.iter().enumerate() {
        ui.push_id(index, |ui| {
            panel(ui, |ui| {
                row(ui, server, logo);
                ui.horizontal(|ui| {
                    if primary_button(ui, "JOIN", "", egui::vec2(110.0, 30.0), app.job.is_none())
                        .clicked()
                    {
                        action = Some(Action::Join(server.entry.address.clone()));
                    }
                    for (text, chosen) in [
                        ("Refresh", Action::Refresh(index)),
                        ("Edit", Action::Edit(index)),
                        ("Remove", Action::Remove(index)),
                    ] {
                        if button(ui, text).clicked() {
                            action = Some(chosen);
                        }
                    }
                });
            });
        });
    }
    match action {
        Some(Action::Join(address)) => app.play(Some(address)),
        Some(Action::Refresh(i)) => app.refresh(i, ui.ctx()),
        Some(Action::Edit(i)) => app.start_edit(i),
        Some(Action::Remove(i)) => app.remove_server(i),
        None => {}
    }
}

fn row(ui: &mut egui::Ui, server: &ServerRow, logo: &egui::TextureHandle) {
    ui.horizontal(|ui| {
        thumbnail(ui, server.icon.as_ref(), logo, 52.0);
        ui.vertical(|ui| {
            heading(ui, &server.entry.name);
            ui.colored_label(MUTED, &server.entry.address);
            match &server.ping {
                PingState::Idle => {
                    ui.colored_label(MUTED, "Not checked yet");
                }
                PingState::Loading => {
                    ui.spinner();
                }
                PingState::Online(s) => {
                    let text = format!(
                        "Online  |  {}/{} players  |  {} ms  |  {}",
                        s.online,
                        s.max,
                        s.latency.as_millis(),
                        s.version
                    );
                    ui.colored_label(SUCCESS, text);
                    ui.add(egui::Label::new(&s.motd).wrap());
                }
                PingState::Failed(message) => {
                    ui.colored_label(DANGER, format!("Unreachable: {message}"));
                }
            }
        });
    });
}
