#![allow(clippy::disallowed_methods)] // Tests start programs directly; the no-console rule is for the app.
#![cfg(target_os = "linux")]
//! A ninth Arcade app, published after this Tools build, installs, launches,
//! starts at login, updates and is removed with no change to Tools' code:
//! only its catalog entry and its install contract (docs/dev/new-app.md).
mod support;
use arcade_tools_core::apps;
use arcade_tools_core::manager::{LaunchMode, Manager, Operation, Request};
use arcade_tools_core::paths::Paths;
use arcade_tools_core::platform;
use arcade_tools_core::release::Os;
use arcade_tools_core::source::Source;
use std::fs;
use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant};
use support::FakeRelease;

const NINE: &str = "arcade.nine";

fn request(operation: Operation) -> Request {
    Request {
        id: NINE.into(),
        operation,
        mode: Some(LaunchMode::Background),
        remove_data: false,
        app_closed: false,
        channel: None,
        version: None,
    }
}
fn program(server: &FakeRelease, version: &str) -> Vec<u8> {
    format!(
        "#!/bin/sh\nprintf '%s\\n' '{}:'\"$*\" >> '{}'\n",
        version,
        server.root.path().join("launches").display()
    )
    .into_bytes()
}
fn wait_for(path: &std::path::Path, text: &str) {
    let deadline = Instant::now() + Duration::from_secs(3);
    while Instant::now() < deadline {
        if fs::read_to_string(path).is_ok_and(|s| s.contains(text)) {
            return;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    panic!("{} never contained {text}", path.display());
}
fn entry() -> serde_json::Value {
    serde_json::json!({
        "id": NINE, "name": "Arcade Nine", "repo": "qa-p1/Arcade-nine",
        "pitch": "A ninth app.", "tagline": "A ninth app, added by its catalog entry.",
        "description": "Proves a new app needs no Tools release.", "category": "utilities",
        "icon": "icons/nine.svg", "screenshots": [],
        "platforms": {"linux": "ci", "windows": "ci", "macos": "ci"},
        "linkProtocol": [1], "minTools": "0.1.0", "docs": "docs/user", "resident": true,
        "homepage": "https://github.com/qa-p1/Arcade-nine",
        "install": {
            "contract": 1,
            "executables": {"windows": "nine.exe"},
            "dataFolders": {"linux": [{"root": "config", "path": "arcade-nine-legacy"}]}
        }
    })
}

#[test]
fn a_catalog_only_app_installs_launches_updates_and_uninstalls() {
    support::require_isolated_session();
    let server = FakeRelease::new();
    let paths = Paths::under(&server.root.path().join("user"));
    let manager = Manager::new(paths.clone(), Source::test_server(&server.url).unwrap());
    assert!(
        !apps::is_app(NINE),
        "this build has no compiled entry for it"
    );
    server.add_catalog_app(entry());

    // Listed, installable, named and placed by its contract.
    let view = manager
        .list(true)
        .unwrap()
        .into_iter()
        .find(|app| app.id == NINE)
        .expect("listed from the catalog");
    assert!(view.install_supported && !view.installed);
    assert!(apps::is_app(NINE) && apps::all().iter().any(|id| id == NINE));
    assert_eq!(apps::app_name(NINE), "Arcade Nine");
    assert!(!apps::on_demand(NINE));
    assert!(platform::login_supported(NINE, Os::Linux));
    assert_eq!(platform::windows_run_name(NINE), "ArcadeNine");
    assert!(paths
        .executable(NINE, Os::Windows, false)
        .ends_with("Programs/Arcade Nine/nine.exe"));
    assert!(paths
        .executable(NINE, Os::Macos, false)
        .ends_with("Applications/Arcade Nine.app/Contents/MacOS/arcade-nine"));
    let folders = paths.data_folders(NINE, Os::Linux);
    assert!(folders.contains(&paths.config.join("arcade-nine-legacy")));
    assert!(folders.contains(&paths.config.join("arcade/nine")));

    let cancel = AtomicBool::new(false);
    server.publish(
        NINE,
        "1.0.0",
        "stable",
        &[("Nine_x64.AppImage", &program(&server, "1"))],
        "nsis",
    );
    manager
        .operate(&request(Operation::Install), &cancel, &mut |_| {})
        .unwrap();
    let exe = paths.executable(NINE, Os::Linux, false);
    assert!(exe.ends_with("Applications/Arcade/Arcade-Nine.AppImage"));
    assert!(exe.is_file());
    wait_for(&server.root.path().join("launches"), "1:--background");

    manager.launch(NINE, LaunchMode::Foreground).unwrap();
    wait_for(&server.root.path().join("launches"), "1:");

    manager.start_at_login(NINE, true).unwrap();
    let login = paths.autostart(NINE, Os::Linux);
    assert!(fs::read_to_string(&login)
        .unwrap()
        .contains(&exe.display().to_string()));
    manager.start_at_login(NINE, false).unwrap();
    assert!(!login.exists());

    let data = paths.data_folders(NINE, Os::Linux)[0].clone();
    fs::create_dir_all(&data).unwrap();
    fs::write(data.join("settings.json"), "remove me").unwrap();

    server.publish(
        NINE,
        "1.1.0",
        "stable",
        &[("Nine_x64.AppImage", &program(&server, "2"))],
        "nsis",
    );
    assert!(manager.check(NINE).unwrap().update_available);
    manager
        .operate(&request(Operation::Update), &cancel, &mut |_| {})
        .unwrap();
    assert_eq!(manager.record(NINE).unwrap().unwrap().version, "1.1.0");

    let mut remove = request(Operation::Uninstall);
    remove.remove_data = true;
    manager.operate(&remove, &cancel, &mut |_| {}).unwrap();
    assert!(!exe.exists() && !paths.link.manifest(NINE).exists());
    assert!(!data.exists());
    println!(
        "catalog-only ninth app: install → launch → login → update → uninstall with data: PASS"
    );
}
