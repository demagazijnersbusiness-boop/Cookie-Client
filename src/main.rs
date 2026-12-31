// Hide the extra console window in Windows release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod auth;
mod content;
mod minecraft;
mod net;
mod networking;
mod rendering;
mod service;
mod settings;
mod ui;

use std::fs::{self, File};
use std::sync::Mutex;
use tracing_subscriber::EnvFilter;

fn main() {
    let store = settings::Store::open();
    init_logging(&store);
    tracing::info!("Crystal Client {} starting", env!("CARGO_PKG_VERSION"));

    if let Err(error) = app::run(store) {
        tracing::error!("fatal error: {error}");
        eprintln!("Crystal Client stopped: {error}");
        std::process::exit(1);
    }
}

/// Logs go to `cookie-client.log` next to the config files, so errors
/// stay readable even without a console window.
fn init_logging(store: &settings::Store) {
    let filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new("warn,cookie_client=info"));
    let builder = tracing_subscriber::fmt().with_env_filter(filter);
    let file = fs::create_dir_all(store.dir())
        .and_then(|()| File::create(store.dir().join("cookie-client.log")));
    match file {
        Ok(file) => builder
            .with_ansi(false)
            .with_writer(Mutex::new(file))
            .init(),
        Err(_) => builder.init(),
    }
}
