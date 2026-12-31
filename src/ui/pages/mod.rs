//! One file per screen.

mod account;
mod content;
mod home;
mod library;
mod multiplayer;
mod settings;
mod social;
mod staff;

use crate::app::state::{AppState, Screen};

use super::Ui;

pub fn show(ui: &mut egui::Ui, app: &mut AppState, assets: &Ui) {
    let logo = &assets.logo;
    match app.screen {
        Screen::Home => home::show(ui, app, assets),
        Screen::Play => library::play(ui, app, logo),
        Screen::Versions => library::versions(ui, app, logo),
        Screen::Mods => content::mods(ui, app, assets),
        Screen::Modpacks => content::modpacks(ui, app, logo),
        Screen::Multiplayer => multiplayer::show(ui, app, logo),
        Screen::Cosmetics => account::wardrobe(ui, app, logo),
        Screen::Accounts => account::accounts(ui, app, logo),
        Screen::Settings => settings::show(ui, app, logo),
        Screen::Pass => social::pass(ui, app, assets),
        Screen::Plus => social::plus(ui, app, assets),
        Screen::Friends => social::friends(ui, app, assets),
        Screen::Staff => staff::show(ui, app, assets),
    }
}
