//! Install and launch end to end with pre-seeded files and `echo` as Java.

use std::fs;

use super::{install, launch};
use crate::auth::{Profile, Session};
use crate::content::Loader;
use crate::settings::Settings;

#[test]
fn install_then_launch() {
    let root = std::env::temp_dir().join(format!("cookie-pipeline-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let data = root.join("data");
    let game = root.join("game");
    let write = |path: &str, text: &str| {
        let path = data.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    };
    write(
        "versions/t1/t1.json",
        r#"{"id":"t1","mainClass":"Main","downloads":{"client":{"url":"https://invalid/c.jar"}},
        "assetIndex":{"id":"t","url":"https://invalid/i.json"},
        "arguments":{"jvm":["-cp","${classpath}"],"game":["--username","${auth_player_name}","--gameDir","${game_directory}"]}}"#,
    );
    write("versions/t1/t1.jar", "jar");
    write("assets/indexes/t.json", r#"{"objects":{}}"#);

    let request = install::Request {
        data: &data,
        game_dir: &game,
        game_version: "t1",
        loader: Loader::Vanilla,
        java_path: "/bin/echo",
    };
    let installed = install::install(&request, &Default::default(), &|_, _| {}).unwrap();
    let session = Session {
        profile: Profile {
            name: "Koek".into(),
            uuid: "u".into(),
            ..Default::default()
        },
        access_token: "secret".into(),
    };
    let mut child = launch::start(
        &installed,
        &session,
        &Settings::default(),
        &game,
        Some("mc.example.org"),
    )
    .unwrap();
    assert!(child.wait().unwrap().success());
    let log = launch::log_tail(&game);
    assert!(
        log.contains("-Xmx4G") && log.contains("Main --username Koek"),
        "{log}"
    );
    assert!(
        log.contains("--width 1280") || log.contains("--server mc.example.org"),
        "{log}"
    );
    let options = fs::read_to_string(game.join("options.txt")).unwrap();
    for line in [
        "enableVsync:false",
        "maxFps:260",
        "inactivityFpsLimit:\"minimized\"",
    ] {
        assert!(options.lines().any(|l| l == line), "{options}");
    }
}
