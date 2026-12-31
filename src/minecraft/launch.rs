//! Builds the command line and starts the game as a tracked child process.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::Path;
use std::process::{Child, Command, Stdio};

use super::install::Installed;
use super::version;
use crate::auth::{CLIENT_ID, Session};
use crate::settings::Settings;

pub fn start(
    installed: &Installed,
    session: &Session,
    settings: &Settings,
    game_dir: &Path,
    server: Option<&str>,
) -> Result<Child, String> {
    let fail = |e: std::io::Error| format!("Could not start Minecraft: {e}");
    fs::create_dir_all(game_dir.join("logs")).map_err(fail)?;
    apply_fps(game_dir, settings).map_err(fail)?;

    let separator = if cfg!(windows) { ";" } else { ":" };
    let text = |p: &Path| p.display().to_string();
    let classpath: Vec<String> = installed.classpath.iter().map(|p| text(p)).collect();
    let id = installed.version["id"]
        .as_str()
        .unwrap_or("minecraft")
        .to_owned();
    let values = HashMap::from([
        ("auth_player_name", session.profile.name.clone()),
        ("auth_uuid", session.profile.uuid.clone()),
        ("auth_access_token", session.access_token.clone()),
        (
            "auth_session",
            format!("token:{}:{}", session.access_token, session.profile.uuid),
        ),
        ("auth_xuid", String::new()),
        ("clientid", CLIENT_ID.to_owned()),
        ("user_type", "msa".to_owned()),
        ("user_properties", "{}".to_owned()),
        ("version_name", id),
        ("version_type", "Crystal Client".to_owned()),
        ("game_directory", text(game_dir)),
        ("assets_root", text(&installed.assets)),
        ("game_assets", text(&installed.game_assets)),
        (
            "assets_index_name",
            installed.version["assetIndex"]["id"]
                .as_str()
                .unwrap_or("legacy")
                .to_owned(),
        ),
        ("natives_directory", text(&installed.natives)),
        ("library_directory", text(&installed.libraries)),
        ("classpath_separator", separator.to_owned()),
        ("classpath", classpath.join(separator)),
        ("launcher_name", "CookieClient".to_owned()),
        ("launcher_version", env!("CARGO_PKG_VERSION").to_owned()),
        ("resolution_width", settings.width.to_string()),
        ("resolution_height", settings.height.to_string()),
        (
            "quickPlayMultiplayer",
            server.unwrap_or_default().to_owned(),
        ),
    ]);

    let mut features = HashSet::from(["has_custom_resolution"]);
    let quick_play = installed.version["arguments"]["game"]
        .to_string()
        .contains("is_quick_play_multiplayer");
    if server.is_some() && quick_play {
        features.insert("is_quick_play_multiplayer");
    }
    let mut jvm = vec![
        format!("-Xmx{}G", settings.memory_gb),
        "-Xms512M".to_owned(),
    ];
    jvm.extend(settings.java_args.split_whitespace().map(str::to_owned));
    let mut args = version::command_line(&installed.version, &jvm, &features, &values)?;
    if settings.game_fullscreen {
        args.push("--fullscreen".into());
    }
    if let Some(server) = server.filter(|_| !quick_play) {
        let (host, port) =
            crate::networking::server_status::parse_address(server).map_err(|e| e.to_string())?;
        args.extend(["--server".into(), host, "--port".into(), port.to_string()]);
    }

    // The command line holds the access token, so it is never logged.
    let log = fs::File::create(game_dir.join("logs").join("cookie-game.log")).map_err(fail)?;
    let mut command = Command::new(&installed.java);
    command
        .args(args)
        .current_dir(game_dir)
        .stdin(Stdio::null())
        .stdout(log.try_clone().map_err(fail)?)
        .stderr(log);
    command.spawn().map_err(fail)
}

/// Sets the frame rate settings before the game starts; every other line is kept.
/// With "maximum FPS" on there is no cap: no VSync, no frame limit and no slowdown
/// while away. Off leaves the player's own limits alone.
fn apply_fps(game_dir: &Path, settings: &Settings) -> std::io::Result<()> {
    let mut wanted = vec![(
        "enableVsync",
        (settings.game_vsync && !settings.max_fps).to_string(),
    )];
    if settings.max_fps {
        // 260 is the "Unlimited" end of Minecraft's own slider.
        wanted.push(("maxFps", "260".to_owned()));
        wanted.push(("inactivityFpsLimit", "\"minimized\"".to_owned()));
    }
    let path = game_dir.join("options.txt");
    let old = fs::read_to_string(&path).unwrap_or_default();
    let mut lines: Vec<String> = old
        .lines()
        .filter(|l| {
            !wanted
                .iter()
                .any(|(key, _)| l.split(':').next() == Some(*key))
        })
        .map(str::to_owned)
        .collect();
    lines.extend(wanted.iter().map(|(key, value)| format!("{key}:{value}")));
    fs::write(path, lines.join("\n") + "\n")
}

/// Last lines of the game log, for the crash screen.
pub fn log_tail(game_dir: &Path) -> String {
    let text = fs::read(game_dir.join("logs").join("cookie-game.log")).unwrap_or_default();
    let text = String::from_utf8_lossy(&text);
    let lines: Vec<&str> = text.lines().collect();
    lines[lines.len().saturating_sub(25)..].join("\n")
}
