#![cfg(target_os = "linux")]
mod support;
use arcade_link::manifest::{Manifest, ManifestAdditions, ManifestDocument};
use arcade_link::receipt::{ManagedBy, Store};
use arcade_link::server::{Handler, InvokeContext, Reply, Server, ServerConfig};
use arcade_link::wire::{InvokeRequest, PeerInfo};
use arcade_link::{Action, LinkError};
use arcade_tools_core::health::{FixAction, HealthKind};
use arcade_tools_core::manager::{InstallationClass, LaunchMode, Manager, Operation, Request};
use arcade_tools_core::release::{checksum, Os};
use arcade_tools_core::self_update::{SelfUpdatePlan, StagedSelfUpdate};
use arcade_tools_core::source::Source;
use arcade_tools_core::updates::{Clock, HistoryEntry, HistoryResult};
use serde_json::{json, Value};
use sha2::Digest;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use support::hub::{fake_app, fixture, installed, operate, publish, request, wait_for};

fn history(manager: &Manager) -> Vec<HistoryEntry> {
    fs::read_to_string(manager.paths.state().join("update-history.jsonl"))
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

#[test]
fn hub_lifecycle_wheel_build_metadata_receipts_updates_and_rollback() {
    let (server, manager) = fixture();
    let id = "arcade.wheel";
    let publish_build = |version: &str| {
        let mut bytes = fake_app(&manager.paths, id, "0.3.0", false);
        bytes.extend_from_slice(format!("\n# {version}\n").as_bytes());
        server.publish(
            id,
            version,
            "stable",
            &[("Wheel_x64.AppImage", &bytes)],
            "inno",
        );
        server.amend_manifest(id, version, "stable", |manifest| {
            manifest["assets"][0]["installArgs"] = json!(["--install", "--silent"]);
        });
    };
    publish_build("0.3.0+build.40");
    operate(&manager, id, Operation::Install).unwrap();
    wait_for(
        &manager.paths.link.registry.join(format!("{id}.json")),
        |text| text.contains("0.3.0"),
    );
    let record = manager.record(id).unwrap().unwrap();
    assert_eq!(record.version, "0.3.0+build.40");
    assert!(record.package.is_some() && !record.sha256.is_empty());
    let mut receipt = manager.receipt(id).unwrap().unwrap();
    assert_eq!(receipt.version, "0.3.0");
    assert!(!manager.check(id).unwrap().update_available);
    assert_eq!(
        operate(&manager, id, Operation::Update).unwrap(),
        "Already up to date."
    );

    // A Tools-written build version and the app's plain version are both valid.
    receipt.version = "0.3.0+build.40".into();
    Store::new(&manager.paths.link).write(&receipt).unwrap();
    assert_eq!(manager.record(id).unwrap().unwrap().sha256, record.sha256);
    receipt.version = "0.3.0".into();
    Store::new(&manager.paths.link).write(&receipt).unwrap();
    assert_eq!(manager.record(id).unwrap().unwrap().sha256, record.sha256);
    let mut wrong = receipt.clone();
    wrong.version = "0.2.9".into();
    assert!(arcade_tools_core::installation::validate_receipt(
        &manager.paths,
        &wrong,
        id,
        "0.3.0+build.40",
        arcade_tools_core::release::Channel::Stable,
    )
    .is_err());
    wrong.version = "0.3.0".into();
    wrong.channel = "nightly".into();
    assert!(arcade_tools_core::installation::validate_receipt(
        &manager.paths,
        &wrong,
        id,
        "0.3.0+build.40",
        arcade_tools_core::release::Channel::Nightly,
    )
    .is_err());

    publish_build("0.3.0+build.41");
    assert!(manager.check(id).unwrap().update_available);
    operate(&manager, id, Operation::Update).unwrap();
    assert_eq!(
        manager.record(id).unwrap().unwrap().version,
        "0.3.0+build.41"
    );
    assert!(!manager.check(id).unwrap().update_available);
    assert_eq!(
        manager.rollback_version(id).unwrap().as_deref(),
        Some("0.3.0+build.40")
    );
    operate(&manager, id, Operation::Rollback).unwrap();
    assert_eq!(
        manager.record(id).unwrap().unwrap().version,
        "0.3.0+build.40"
    );
    assert_eq!(manager.receipt(id).unwrap().unwrap().version, "0.3.0");
    record
        .package
        .as_ref()
        .unwrap()
        .verify(&manager.paths, id)
        .unwrap();

    // An older release published later is never offered: the listing's newest version (build 41,
    // which the user rolled back from) stays the update, as it would on GitHub (D5).
    publish_build("0.2.9+build.99");
    let check = manager.check(id).unwrap();
    assert!(check.update_available);
    assert_eq!(check.version, "0.3.0+build.41");
    publish_build("0.3.0+build.40");
    let mut plain_record = manager.record(id).unwrap().unwrap();
    plain_record.version = "0.3.0".into();
    fs::write(
        manager.paths.state().join(format!("{id}.json")),
        serde_json::to_vec(&plain_record).unwrap(),
    )
    .unwrap();
    receipt.version = "0.3.0+build.40".into();
    Store::new(&manager.paths.link).write(&receipt).unwrap();
    let reconciled = manager.record(id).unwrap().unwrap();
    assert_eq!(reconciled.sha256, plain_record.sha256);
    assert!(reconciled.package.is_some());
    assert!(!manager.check(id).unwrap().update_available);

    // A metadata-only receipt rewrite must not preserve a hash for other bytes.
    let executable = plain_record.executable.as_ref().unwrap();
    fs::write(executable, b"replaced outside Tools").unwrap();
    let changed = manager.record(id).unwrap().unwrap();
    assert!(changed.sha256.is_empty() && changed.package.is_none());
    assert!(
        !manager.check(id).unwrap().update_available,
        "An equal stable version without a recorded package hash is not an update"
    );
}

#[test]
fn hub_lifecycle_nightly_receipts_can_record_the_compiled_base_version() {
    let (server, manager) = fixture();
    for id in ["arcade.look", "arcade.lens", "arcade.clipboard"] {
        server.publish(
            id,
            "0.2.0-nightly.42",
            "nightly",
            &[(
                "App_x64.AppImage",
                &fake_app(&manager.paths, id, "0.2.0", false),
            )],
            "nsis",
        );
        server.amend_manifest(id, "0.2.0-nightly.42", "nightly", |manifest| {
            manifest["assets"][0]["installArgs"] = json!(["--install", "--silent"]);
        });
        manager
            .set_channel(id, arcade_tools_core::release::Channel::Nightly)
            .unwrap();
        operate(&manager, id, Operation::Install).unwrap();
        assert_eq!(manager.receipt(id).unwrap().unwrap().version, "0.2.0");
        assert_eq!(
            manager.record(id).unwrap().unwrap().version,
            "0.2.0-nightly.42"
        );
        assert!(!manager.check(id).unwrap().update_available);
    }
}

#[test]
fn hub_lifecycle_install_update_rollback_repeated_updates_and_uninstall() {
    let (server, manager) = fixture();
    installed(&server, &manager, "arcade.look");
    let receipt = manager.receipt("arcade.look").unwrap().unwrap();
    assert_eq!(receipt.managed_by, ManagedBy::Tools);
    assert!(
        manager
            .record("arcade.look")
            .unwrap()
            .unwrap()
            .installed_by_app
    );
    assert!(
        fs::read_to_string(manager.paths.home.join("installer-events"))
            .unwrap()
            .contains("\"--install\", \"--silent\", \"--channel\", \"stable\", \"--no-launch\"")
    );
    let retained = manager
        .record("arcade.look")
        .unwrap()
        .unwrap()
        .package
        .unwrap();
    retained.verify(&manager.paths, "arcade.look").unwrap();
    let data = manager.paths.data_folders("arcade.look", Os::Linux)[0].clone();
    fs::create_dir_all(&data).unwrap();
    fs::write(data.join("keep"), "settings").unwrap();
    publish(&server, &manager, "arcade.look", "2.0.0", false);
    operate(&manager, "arcade.look", Operation::Update).unwrap();
    assert_eq!(
        manager.rollback_version("arcade.look").unwrap().as_deref(),
        Some("1.0.0")
    );
    assert_eq!(
        manager
            .receipt("arcade.look")
            .unwrap()
            .unwrap()
            .previous
            .unwrap()
            .version,
        "1.0.0"
    );
    operate(&manager, "arcade.look", Operation::Rollback).unwrap();
    assert_eq!(
        manager.record("arcade.look").unwrap().unwrap().version,
        "1.0.0"
    );
    // A Tools killed between installing an update and keeping the replaced build leaves the copy from an earlier
    // operation; when that copy is the installed build, there is nothing to go back to (D33).
    let kept = manager.paths.state().join("arcade.look.previous.json");
    let original = fs::read(&kept).unwrap();
    let mut stale: serde_json::Value = serde_json::from_slice(&original).unwrap();
    stale["record"]["executableSha256"] = manager
        .record("arcade.look")
        .unwrap()
        .unwrap()
        .executable_sha256
        .into();
    fs::write(&kept, serde_json::to_vec(&stale).unwrap()).unwrap();
    assert_eq!(manager.rollback_version("arcade.look").unwrap(), None);
    fs::write(&kept, original).unwrap();
    assert_eq!(
        manager.rollback_version("arcade.look").unwrap().as_deref(),
        Some("2.0.0")
    );
    assert!(matches!(
        history(&manager).last().unwrap().result,
        HistoryResult::RolledBack
    ));
    retained.verify(&manager.paths, "arcade.look").unwrap();
    publish(&server, &manager, "arcade.look", "3.0.0", false);
    operate(&manager, "arcade.look", Operation::Update).unwrap();
    assert_eq!(
        manager.rollback_version("arcade.look").unwrap().as_deref(),
        Some("1.0.0")
    );
    operate(&manager, "arcade.look", Operation::Uninstall).unwrap();
    assert!(data.join("keep").exists());
    assert!(manager.receipt("arcade.look").unwrap().is_none());
    assert!(!receipt.path.exists());
    // Reinstalling takes the newest listed release, 3.0.0 (D5).
    operate(&manager, "arcade.look", Operation::Install).unwrap();
    wait_for(
        &manager.paths.link.registry.join("arcade.look.json"),
        |text| text.contains("3.0.0"),
    );
    let mut removal = request("arcade.look", Operation::Uninstall);
    removal.remove_data = true;
    manager
        .operate(&removal, &AtomicBool::new(false), &mut |_| {})
        .unwrap();
    assert!(!data.exists());
    assert!(
        fs::read_to_string(manager.paths.home.join("installer-events"))
            .unwrap()
            .contains("\"--uninstall\", \"--silent\", \"--remove-data\"")
    );
}

#[test]
fn hub_lifecycle_installer_failure_restores_receipt_integration_and_history() {
    let (server, manager) = fixture();
    installed(&server, &manager, "arcade.look");
    let before = manager.receipt("arcade.look").unwrap().unwrap();
    let old_bytes = fs::read(&before.path).unwrap();
    let old_desktop = fs::read(before.integration.desktop_entry.as_ref().unwrap()).unwrap();
    publish(&server, &manager, "arcade.look", "2.0.0", true);
    assert_eq!(
        operate(&manager, "arcade.look", Operation::Update)
            .unwrap_err()
            .code,
        "installer"
    );
    assert_eq!(fs::read(&before.path).unwrap(), old_bytes);
    assert_eq!(manager.receipt("arcade.look").unwrap().unwrap(), before);
    assert_eq!(
        fs::read(before.integration.desktop_entry.as_ref().unwrap()).unwrap(),
        old_desktop
    );
    assert_eq!(
        fs::read_link(before.integration.cli.as_ref().unwrap()).unwrap(),
        before.path
    );
    assert!(matches!(
        history(&manager).last().unwrap().result,
        HistoryResult::RolledBack
    ));
}

#[test]
fn hub_lifecycle_adopt_manual_self_and_refuse_dev() {
    let (server, manager) = fixture();
    for (id, self_install) in [("arcade.look", false), ("arcade.lens", true)] {
        let manual = manager
            .paths
            .home
            .join("Downloads")
            .join(format!("{id}.AppImage"));
        fs::create_dir_all(manual.parent().unwrap()).unwrap();
        fs::write(&manual, fake_app(&manager.paths, id, "1.0.0", false)).unwrap();
        fs::set_permissions(&manual, fs::Permissions::from_mode(0o755)).unwrap();
        if self_install {
            arcade_tools_core::installation::run_app_installer(
                &manager.paths,
                &manual,
                vec!["--install".into(), "--silent".into(), "--no-launch".into()],
            )
            .unwrap();
        }
        let exe = if self_install {
            manager.paths.executable(id, Os::Linux, false)
        } else {
            manual.clone()
        };
        // A current app's manifest says how it installs itself.
        arcade_link::manifest::write_document(
            &manager.paths.link,
            &ManifestDocument {
                manifest: Manifest::new(id, "1.0.0", exe.to_str().unwrap()),
                additions: ManifestAdditions {
                    install: Some(arcade_link::receipt::InstallMethod::Appimage),
                    ..Default::default()
                },
            },
        )
        .unwrap();
        if self_install {
            arcade_link::manifest::remove_manifest(&manager.paths.link, id).unwrap();
        }
        let adoption = manager
            .adoptions()
            .unwrap()
            .into_iter()
            .find(|entry| entry.id == id)
            .unwrap();
        assert_eq!(
            adoption.class,
            if self_install {
                InstallationClass::SelfInstalled
            } else {
                InstallationClass::Manual
            }
        );
        operate(&manager, id, Operation::Adopt).unwrap();
        assert_eq!(
            manager.receipt(id).unwrap().unwrap().managed_by,
            ManagedBy::Tools
        );
        assert!(manual.exists());
    }
    let dev = manager.paths.home.join("source/target/debug/app");
    fs::create_dir_all(dev.parent().unwrap()).unwrap();
    fs::write(&dev, "development").unwrap();
    fs::create_dir_all(manager.paths.home.join("source/.git")).unwrap();
    let doc = ManifestDocument {
        manifest: Manifest::new("arcade.find", "1.0.0", dev.to_str().unwrap()),
        additions: ManifestAdditions {
            install: Some(arcade_link::receipt::InstallMethod::Dev),
            ..Default::default()
        },
    };
    arcade_link::manifest::write_document(&manager.paths.link, &doc).unwrap();
    assert_eq!(
        operate(&manager, "arcade.find", Operation::Adopt)
            .unwrap_err()
            .code,
        "dev_build"
    );
    assert_eq!(fs::read_to_string(&dev).unwrap(), "development");
    assert!(manager.receipt("arcade.find").unwrap().is_none());
    assert!(server
        .requests
        .lock()
        .unwrap()
        .iter()
        .all(|(route, _)| !route.contains("releases")));
}

#[test]
fn hub_lifecycle_adopting_or_updating_a_pre_installer_copy_installs_the_release() {
    let (server, manager) = fixture();
    for (id, operation) in [
        ("arcade.look", Operation::Adopt),
        ("arcade.lens", Operation::Update),
    ] {
        publish(&server, &manager, id, "1.1.0", false);
        // An app from before the Arcade installer: it ignores --install and
        // its manifest says nothing about installing.
        let manual = manager
            .paths
            .home
            .join("Apps")
            .join(format!("{id}.AppImage"));
        fs::create_dir_all(manual.parent().unwrap()).unwrap();
        fs::write(&manual, "#!/bin/sh\nexit 0\n").unwrap();
        fs::set_permissions(&manual, fs::Permissions::from_mode(0o755)).unwrap();
        arcade_link::manifest::write_manifest(
            &manager.paths.link,
            &Manifest::new(id, "0.1.1", manual.to_str().unwrap()),
        )
        .unwrap();
        let message = operate(&manager, id, operation).unwrap();
        assert!(message.contains("1.1.0"), "{message}");
        let receipt = manager.receipt(id).unwrap().unwrap();
        assert_eq!(receipt.managed_by, ManagedBy::Tools);
        assert_eq!(receipt.version, "1.1.0");
        assert_eq!(manager.record(id).unwrap().unwrap().version, "1.1.0");
        assert!(!manager.check(id).unwrap().update_available);
        // The user's own file is left alone.
        assert_eq!(fs::read_to_string(&manual).unwrap(), "#!/bin/sh\nexit 0\n");
    }
    // An app that installed itself from its own download has a receipt (managed by itself), so Tools builds a record
    // from it. The Updates page offers its update; Update installs the release and Tools manages it from then on.
    // rc.2 refused it with "Choose Let Tools manage it" (D35).
    let id = "arcade.find";
    let download = manager.paths.home.join("Downloads/Arcade-Find.AppImage");
    fs::create_dir_all(download.parent().unwrap()).unwrap();
    fs::write(&download, fake_app(&manager.paths, id, "1.0.0", false)).unwrap();
    fs::set_permissions(&download, fs::Permissions::from_mode(0o755)).unwrap();
    arcade_tools_core::installation::run_app_installer(
        &manager.paths,
        &download,
        vec!["--install".into(), "--silent".into(), "--no-launch".into()],
    )
    .unwrap();
    assert_eq!(
        manager.receipt(id).unwrap().unwrap().managed_by,
        ManagedBy::SelfManaged
    );
    assert!(
        manager.record(id).unwrap().is_some(),
        "a self-installed app has a record from its receipt"
    );
    publish(&server, &manager, id, "1.1.0", false);
    let message = operate(&manager, id, Operation::Update).unwrap();
    assert!(message.contains("1.1.0"), "{message}");
    // Recent activity says "1.0.0 → 1.1.0", not just "from 1.0.0" (D36).
    let line = history(&manager)
        .into_iter()
        .find(|entry| entry.app == id)
        .unwrap();
    assert_eq!(
        (line.from.as_deref(), line.to.as_deref()),
        (Some("1.0.0"), Some("1.1.0"))
    );
    let receipt = manager.receipt(id).unwrap().unwrap();
    assert_eq!(receipt.managed_by, ManagedBy::Tools);
    assert_eq!(receipt.version, "1.1.0");
    assert!(!manager.check(id).unwrap().update_available);
    // The version it replaced is kept: Roll back returns to it, and Tools still manages the app (D39). 1.0.1 kept
    // nothing, so the app could only be rolled back by downloading the old release by hand.
    assert_eq!(
        manager.rollback_version(id).unwrap().as_deref(),
        Some("1.0.0")
    );
    let message = operate(&manager, id, Operation::Rollback).unwrap();
    assert!(message.contains("1.0.0"), "{message}");
    let receipt = manager.receipt(id).unwrap().unwrap();
    assert_eq!(receipt.managed_by, ManagedBy::Tools);
    assert_eq!(receipt.version, "1.0.0");
    assert_eq!(manager.record(id).unwrap().unwrap().version, "1.0.0");
    assert!(
        manager.check(id).unwrap().update_available,
        "1.1.0 is offered again"
    );
    operate(&manager, id, Operation::Update).unwrap();
    assert_eq!(manager.receipt(id).unwrap().unwrap().version, "1.1.0");
}

#[test]
fn hub_lifecycle_rate_limited_checks_and_updates_use_release_downloads() {
    let (server, manager) = fixture();
    installed(&server, &manager, "arcade.look");
    publish(&server, &manager, "arcade.look", "2.0.0", false);
    let repo = support::catalog_repo("arcade.look");
    // GitHub's anonymous API limit is used up...
    server.replies.lock().unwrap().insert(
        format!("/repos/{repo}/releases?per_page=30"),
        support::HttpReply {
            status: "403 Forbidden".into(),
            headers: vec![
                ("x-ratelimit-remaining".into(), "0".into()),
                ("x-ratelimit-reset".into(), "9999999999".into()),
            ],
            body: b"{\"message\":\"API rate limit exceeded\"}".to_vec(),
        },
    );
    // When the download host fails too, the rate limit is what's reported.
    let fallback = format!("/{repo}/releases/latest/download/manifest.json");
    server.replies.lock().unwrap().insert(
        fallback.clone(),
        support::HttpReply {
            status: "502 Bad Gateway".into(),
            headers: vec![],
            body: vec![],
        },
    );
    let check = manager.check("arcade.look");
    assert_eq!(
        check.as_ref().unwrap_err().code,
        "rate_limited",
        "{check:?}"
    );
    assert!(check.unwrap_err().message.contains("Try again in"));
    server.replies.lock().unwrap().remove(&fallback);
    // ...but release files on github.com don't count against the limit.
    {
        let mut routes = server.routes.lock().unwrap();
        let prefix = "/assets/arcade-look-2.0.0-stable/";
        // The signed manifest and its signature are release files too.
        for file in ["arcade-release.json", "manifest.json", "manifest.json.sig"] {
            let bytes = routes[&format!("{prefix}{file}")].clone();
            routes.insert(format!("/{repo}/releases/latest/download/{file}"), bytes);
        }
        let image = routes[&format!("{prefix}App_x64.AppImage")].clone();
        routes.insert(
            format!("/{repo}/releases/download/v2.0.0/App_x64.AppImage"),
            image,
        );
    }
    let check = manager.check("arcade.look").unwrap();
    assert!(check.update_available);
    operate(&manager, "arcade.look", Operation::Update).unwrap();
    assert_eq!(
        manager.record("arcade.look").unwrap().unwrap().version,
        "2.0.0"
    );
}

#[test]
fn hub_lifecycle_an_app_that_removed_itself_is_not_installed() {
    let (server, manager) = fixture();
    installed(&server, &manager, "arcade.look");
    let receipt = manager.receipt("arcade.look").unwrap().unwrap();
    // The app's own --uninstall removes its receipt, file and manifest.
    fs::remove_file(&receipt.path).unwrap();
    fs::remove_file(manager.paths.guard_receipt("arcade.look").unwrap()).unwrap();
    let _ = arcade_link::manifest::remove_manifest(&manager.paths.link, "arcade.look");
    assert!(manager.record("arcade.look").unwrap().is_none());
    assert!(!manager
        .list(false)
        .unwrap()
        .iter()
        .any(|app| app.id == "arcade.look" && app.installed));
    // Startup cleanup removes Tools' leftover record, interrupted downloads
    // and snapshots nothing points at.
    let downloads = manager.paths.downloads();
    fs::create_dir_all(&downloads).unwrap();
    fs::write(downloads.join("partial.download"), "half").unwrap();
    let orphan = manager
        .paths
        .home
        .join("Applications/Arcade/.previous/tools-arcade.look-orphan");
    fs::create_dir_all(&orphan).unwrap();
    fs::write(orphan.join("0-copy"), "old").unwrap();
    assert_eq!(
        manager.cleanup_orphan_records().unwrap(),
        vec!["arcade.look"]
    );
    assert!(manager.cleanup_interrupted().unwrap() > 0);
    assert!(!manager.paths.state().join("arcade.look.json").exists());
    assert!(!downloads.join("partial.download").exists());
    assert!(!orphan.exists());
}

#[test]
fn hub_lifecycle_uninstall_all_keeps_tools_when_an_app_stays() {
    let (server, manager) = fixture();
    installed(&server, &manager, "arcade.look");
    let tools = manager.paths.executable("arcade.tools", Os::Linux, false);
    fs::write(
        &tools,
        fake_app(&manager.paths, "arcade.tools", "1.0.0", false),
    )
    .unwrap();
    fs::set_permissions(&tools, fs::Permissions::from_mode(0o755)).unwrap();
    arcade_tools_core::platform::CommandSpec {
        program: tools.clone(),
        args: vec!["--install".into(), "--silent".into(), "--no-launch".into()],
    }
    .run(&manager.paths)
    .unwrap();
    let plan = manager.plan_uninstall_all(false).unwrap();
    assert!(plan
        .apps
        .iter()
        .any(|app| app.id == "arcade.tools" && app.can_uninstall));
    // Look can't be removed: Arcade Link is off in it, so Tools can't close it.
    let mut manifest: Value = serde_json::from_slice(
        &fs::read(manager.paths.link.registry.join("arcade.look.json")).unwrap(),
    )
    .unwrap();
    manifest["settings"]["linkEnabled"] = json!(false);
    fs::write(
        manager.paths.link.registry.join("arcade.look.json"),
        serde_json::to_vec(&manifest).unwrap(),
    )
    .unwrap();
    let plan = manager.plan_uninstall_all(false).unwrap();
    let outcome = manager
        .uninstall_all(&plan, &AtomicBool::new(false), &mut |_| {})
        .unwrap();
    assert!(outcome.self_uninstall.is_none(), "Tools would be removed");
    let kept = outcome
        .results
        .iter()
        .find(|r| r.app == "arcade.tools")
        .unwrap();
    assert!(
        !kept.removed && kept.reason.contains("Arcade Look"),
        "{}",
        kept.reason
    );
    assert!(tools.exists());
}

#[test]
fn hub_lifecycle_updates_run_only_on_the_reviewed_channel_and_version() {
    let (server, manager) = fixture();
    installed(&server, &manager, "arcade.look");
    publish(&server, &manager, "arcade.look", "2.0.0", false);
    let reviewed = |channel, version: &str| Request {
        channel: Some(channel),
        version: Some(version.into()),
        ..request("arcade.look", Operation::Update)
    };
    let cancel = AtomicBool::new(false);
    use arcade_tools_core::release::Channel;
    for stale in [
        reviewed(Channel::Nightly, "2.0.0"),
        reviewed(Channel::Stable, "1.5.0"),
    ] {
        let error = manager.operate(&stale, &cancel, &mut |_| {}).unwrap_err();
        assert_eq!(error.code, "state_changed", "{error:?}");
    }
    assert_eq!(
        manager.record("arcade.look").unwrap().unwrap().version,
        "1.0.0"
    );
    manager
        .operate(&reviewed(Channel::Stable, "2.0.0"), &cancel, &mut |_| {})
        .unwrap();
    assert_eq!(
        manager.record("arcade.look").unwrap().unwrap().version,
        "2.0.0"
    );
}

struct Time(u64);
impl Clock for Time {
    fn now(&self) -> u64 {
        self.0
    }
}
#[test]
fn hub_lifecycle_auto_update_executes_only_opted_in_idle_compatible_apps() {
    let (server, manager) = fixture();
    installed(&server, &manager, "arcade.look");
    publish(&server, &manager, "arcade.look", "2.0.0", false);
    let calls = server.requests.lock().unwrap().len();
    let run = |last_used| {
        manager
            .auto_update(
                "arcade.look",
                last_used,
                &Time(1000),
                &AtomicBool::new(false),
                &mut |_| {},
            )
            .unwrap()
    };
    assert!(!run(Some(0)).decision.eligible);
    manager.set_auto_update("arcade.look", true).unwrap();
    assert!(!run(Some(500)).decision.eligible);
    manager.set_updates_enabled(false).unwrap();
    assert!(!run(Some(0)).decision.eligible);
    assert_eq!(server.requests.lock().unwrap().len(), calls);
    manager.set_updates_enabled(true).unwrap();
    let result = run(Some(0));
    assert!(result.decision.eligible && result.message.is_some());
    assert_eq!(
        manager.record("arcade.look").unwrap().unwrap().version,
        "2.0.0"
    );
    let peer = manager.paths.home.join("Applications/peer");
    fs::write(&peer, "peer").unwrap();
    let mut manifest = Manifest::new("arcade.lens", "1.0.0", peer.to_str().unwrap());
    manifest.link.protocol = vec![2];
    arcade_link::manifest::write_manifest(&manager.paths.link, &manifest).unwrap();
    publish(&server, &manager, "arcade.look", "3.0.0", false);
    let outcome = run(Some(0));
    assert!(!outcome.decision.eligible && outcome.decision.reason.contains("protocol"));
    assert_eq!(
        manager.record("arcade.look").unwrap().unwrap().version,
        "2.0.0"
    );
}

#[test]
fn hub_lifecycle_auto_update_does_not_undo_a_rollback() {
    let (server, manager) = fixture();
    installed(&server, &manager, "arcade.look");
    publish(&server, &manager, "arcade.look", "2.0.0", false);
    manager.set_auto_update("arcade.look", true).unwrap();
    operate(&manager, "arcade.look", Operation::Update).unwrap();
    operate(&manager, "arcade.look", Operation::Rollback).unwrap();
    let version = || manager.record("arcade.look").unwrap().unwrap().version;
    assert_eq!(version(), "1.0.0");
    let run = || {
        manager.check_updates().unwrap();
        manager
            .auto_update(
                "arcade.look",
                Some(0),
                &Time(1000),
                &AtomicBool::new(false),
                &mut |_| {},
            )
            .unwrap()
    };
    let outcome = run();
    assert!(!outcome.decision.eligible, "{:?}", outcome.decision);
    assert!(outcome.decision.reason.contains("rolled back from 2.0.0"));
    assert_eq!(version(), "1.0.0");
    // A newer release than the one rolled back from is installed again.
    publish(&server, &manager, "arcade.look", "2.1.0", false);
    assert!(run().decision.eligible);
    assert_eq!(version(), "2.1.0");
    assert!(manager
        .preferences()
        .unwrap()
        .updates
        .rolled_back
        .is_empty());
}

#[test]
fn hub_lifecycle_cancel_during_snapshot_keeps_the_old_version() {
    let (server, manager) = fixture();
    installed(&server, &manager, "arcade.look");
    publish(&server, &manager, "arcade.look", "2.0.0", false);
    // A large installed app widens the snapshot window (the audit used 256 MiB).
    let executable = manager.receipt("arcade.look").unwrap().unwrap().path;
    let mut padding = b"\n#".to_vec();
    padding.resize(96 << 20, b'x');
    let mut file = fs::OpenOptions::new()
        .append(true)
        .open(&executable)
        .unwrap();
    std::io::Write::write_all(&mut file, &padding).unwrap();
    drop(file);
    let before = fs::read(&executable).unwrap();
    let snapshots = manager.paths.home.join("Applications/Arcade/.previous");
    let existing: Vec<_> = fs::read_dir(&snapshots)
        .map(|entries| entries.flatten().map(|e| e.path()).collect())
        .unwrap_or_default();
    let cancel = Arc::new(AtomicBool::new(false));
    let watcher = {
        let cancel = cancel.clone();
        std::thread::spawn(move || {
            let deadline = Instant::now() + Duration::from_secs(30);
            while Instant::now() < deadline {
                let started = fs::read_dir(&snapshots)
                    .is_ok_and(|entries| entries.flatten().any(|e| !existing.contains(&e.path())));
                if started {
                    cancel.store(true, Ordering::SeqCst);
                    return true;
                }
                std::thread::sleep(Duration::from_micros(200));
            }
            false
        })
    };
    let result = manager.operate(
        &request("arcade.look", Operation::Update),
        &cancel,
        &mut |_| {},
    );
    assert!(watcher.join().unwrap(), "the snapshot never started");
    assert_eq!(result.unwrap_err().code, "cancelled");
    assert_eq!(
        manager.record("arcade.look").unwrap().unwrap().version,
        "1.0.0"
    );
    assert!(fs::read(&executable).unwrap() == before);
}

#[test]
fn hub_lifecycle_removing_tools_hands_apps_back_to_themselves() {
    let (server, manager) = fixture();
    installed(&server, &manager, "arcade.look");
    publish(&server, &manager, "arcade.look", "2.0.0", false);
    operate(&manager, "arcade.look", Operation::Update).unwrap();
    let receipt = manager.receipt("arcade.look").unwrap().unwrap();
    assert_eq!(receipt.managed_by, ManagedBy::Tools);
    let snapshots = manager.paths.home.join("Applications/Arcade/.previous");
    let tools_snapshots = || {
        fs::read_dir(&snapshots)
            .map(|entries| {
                entries
                    .flatten()
                    .filter(|e| e.file_name().to_string_lossy().starts_with("tools-"))
                    .count()
            })
            .unwrap_or(0)
    };
    assert!(tools_snapshots() > 0);
    assert_eq!(manager.release_managed_apps().unwrap(), vec!["arcade.look"]);
    let released = manager.receipt("arcade.look").unwrap().unwrap();
    assert_eq!(released.managed_by, ManagedBy::SelfManaged);
    assert_eq!(released.version, "2.0.0");
    assert!(released.path.exists());
    assert_eq!(tools_snapshots(), 0);
    assert!(released.previous.as_ref().is_none_or(|p| p.path.exists()));
}

#[test]
fn hub_lifecycle_health_and_reviewed_uninstall_all() {
    let (server, manager) = fixture();
    installed(&server, &manager, "arcade.look");
    let stale = manager.paths.home.join("Applications/gone");
    arcade_link::manifest::write_manifest(
        &manager.paths.link,
        &Manifest::new("arcade.lens", "1.0.0", stale.to_str().unwrap()),
    )
    .unwrap();
    let download = manager.paths.home.join("Downloads/Find.AppImage");
    fs::create_dir_all(download.parent().unwrap()).unwrap();
    fs::write(&download, "manual").unwrap();
    let mut manifest = Manifest::new("arcade.find", "1.0.0", download.to_str().unwrap());
    manifest.settings.link_enabled = false;
    manifest.link.protocol = vec![2];
    arcade_link::manifest::write_manifest(&manager.paths.link, &manifest).unwrap();
    // The Arcade helper is never an app with problems, wherever it runs from and whatever the catalog lists.
    let helper = manager.paths.home.join("Downloads/arcade-helper");
    fs::write(&helper, "helper").unwrap();
    arcade_link::manifest::write_manifest(
        &manager.paths.link,
        &Manifest::new("arcade.helper", "1.1.2", helper.to_str().unwrap()),
    )
    .unwrap();
    let issues = manager.health().unwrap();
    assert!(
        issues.iter().all(|issue| issue.app != "arcade.helper"),
        "{issues:?}"
    );
    for kind in [
        HealthKind::StaleRegistry,
        HealthKind::TemporaryExecutable,
        HealthKind::UnsupportedVersion,
        HealthKind::LinkOff,
    ] {
        assert!(issues.iter().any(|issue| issue.kind == kind));
    }
    manifest.link.protocol = vec![1];
    arcade_link::manifest::write_manifest(&manager.paths.link, &manifest).unwrap();
    manager
        .fix_health(
            "arcade.lens",
            FixAction::RemoveStaleRegistry,
            &AtomicBool::new(false),
            &mut |_| {},
        )
        .unwrap();
    let receipt = manager.receipt("arcade.look").unwrap().unwrap();
    fs::remove_file(&receipt.path).unwrap();
    // One deleted file is one issue, fixed by Repair; no "Remove entry" that would forget the app (D30).
    let look: Vec<_> = manager
        .health()
        .unwrap()
        .into_iter()
        .filter(|issue| issue.app == "arcade.look")
        .collect();
    assert_eq!(look.len(), 1, "{look:?}");
    assert!(
        look[0].kind == HealthKind::MissingReceiptFile && look[0].fix_action == FixAction::Repair
    );
    manager
        .fix_health(
            "arcade.look",
            FixAction::Repair,
            &AtomicBool::new(false),
            &mut |_| {},
        )
        .unwrap();
    let plan = manager.plan_uninstall_all(true).unwrap();
    assert!(plan
        .apps
        .iter()
        .any(|app| app.id == "arcade.find" && !app.can_uninstall));
    assert!(plan
        .apps
        .iter()
        .find(|app| app.id == "arcade.look")
        .unwrap()
        .data_folders
        .contains(&manager.paths.data_folders("arcade.look", Os::Linux)[0]));
    let mut changed = plan.clone();
    changed.apps[0]
        .folders
        .push(manager.paths.home.join("unreviewed"));
    assert_eq!(
        manager
            .uninstall_all(&changed, &AtomicBool::new(false), &mut |_| {})
            .unwrap_err()
            .code,
        "state_changed"
    );
    let outcome = manager
        .uninstall_all(&plan, &AtomicBool::new(false), &mut |_| {})
        .unwrap();
    assert!(outcome
        .results
        .iter()
        .any(|result| result.app == "arcade.look" && result.removed));
    assert!(download.exists());
}

#[test]
fn hub_lifecycle_tools_self_update_handoff_verification_and_helper_flow() {
    let (server, manager) = fixture();
    let file = manager.paths.executable("arcade.tools", Os::Linux, false);
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(
        &file,
        fake_app(&manager.paths, "arcade.tools", "1.0.0", false),
    )
    .unwrap();
    fs::set_permissions(&file, fs::Permissions::from_mode(0o755)).unwrap();
    arcade_tools_core::platform::CommandSpec {
        program: file.clone(),
        args: vec!["--install".into(), "--silent".into(), "--no-launch".into()],
    }
    .run(&manager.paths)
    .unwrap();
    assert_eq!(
        manager.receipt("arcade.tools").unwrap().unwrap().managed_by,
        ManagedBy::SelfManaged
    );
    let busy_tools = Arc::new(RunningApp {
        server: Mutex::new(None),
        busy: AtomicBool::new(true),
        quit: AtomicBool::new(false),
    });
    let tools_server = Server::start(
        ServerConfig {
            app: PeerInfo {
                id: "arcade.tools".into(),
                version: "1.0.0".into(),
            },
            locations: manager.paths.link.clone(),
        },
        busy_tools.clone(),
    )
    .unwrap();
    server.publish(
        "arcade.tools",
        "2.0.0+build.40",
        "stable",
        &[(
            "Tools_x64.AppImage",
            &fake_app(&manager.paths, "arcade.tools", "2.0.0", false),
        )],
        "nsis",
    );
    server.amend_manifest("arcade.tools", "2.0.0+build.40", "stable", |manifest| {
        manifest["assets"][0]["installArgs"] = json!(["--install", "--silent"]);
    });
    let mut called = false;
    let staged = manager
        .prepare_self_update(
            LaunchMode::Background,
            &AtomicBool::new(false),
            &mut |_| {},
            &mut |staged: &StagedSelfUpdate| {
                assert_eq!(
                    SelfUpdatePlan::read(&manager.paths, &staged.file)
                        .unwrap()
                        .expected_sha256,
                    checksum(&file).unwrap()
                );
                called = true;
                Ok(())
            },
        )
        .unwrap();
    assert!(called && staged.file.exists());
    drop(tools_server);
    assert!(!busy_tools.quit.load(Ordering::SeqCst));
    assert_eq!(
        manager
            .finish_self_update(&staged.plan, &AtomicBool::new(false), &mut |_| {})
            .unwrap_err()
            .code,
        "self_update"
    );
    let mut plan = staged.plan.clone();
    plan.parent_pid = 2_000_000_000; // nonexistent parent represents the exited helper handoff
    manager
        .finish_self_update(&plan, &AtomicBool::new(false), &mut |_| {})
        .unwrap();
    assert_eq!(
        manager.receipt("arcade.tools").unwrap().unwrap().version,
        "2.0.0"
    );
    assert_eq!(
        manager.record("arcade.tools").unwrap().unwrap().version,
        "2.0.0+build.40"
    );
    assert!(!manager.check("arcade.tools").unwrap().update_available);
    wait_for(
        &manager.paths.link.registry.join("arcade.tools.json"),
        |text| text.contains("2.0.0"),
    );
    let rollback = manager
        .prepare_self_rollback(LaunchMode::Background, &AtomicBool::new(false), &mut |_| {
            Ok(())
        })
        .unwrap();
    let mut rollback: arcade_tools_core::self_update::SelfRollbackPlan =
        serde_json::from_slice(&fs::read(rollback).unwrap()).unwrap();
    assert_eq!(
        manager
            .finish_self_rollback(&rollback, &AtomicBool::new(false), &mut |_| {})
            .unwrap_err()
            .code,
        "self_update"
    );
    rollback.parent_pid = 2_000_000_000;
    let mut changed = rollback.clone();
    changed.expected_sha256 = "0".repeat(64);
    assert_eq!(
        manager
            .finish_self_rollback(&changed, &AtomicBool::new(false), &mut |_| {})
            .unwrap_err()
            .code,
        "state_changed"
    );
    manager
        .finish_self_rollback(&rollback, &AtomicBool::new(false), &mut |_| {})
        .unwrap();
    assert_eq!(
        manager.record("arcade.tools").unwrap().unwrap().version,
        "1.0.0"
    );
    wait_for(
        &manager.paths.link.registry.join("arcade.tools.json"),
        |text| text.contains("1.0.0"),
    );
    let mut removal = manager.prepare_self_uninstall(false).unwrap();
    removal.parent_pid = 2_000_000_000;
    manager
        .finish_self_uninstall(&removal, &AtomicBool::new(false))
        .unwrap();
    assert!(!file.exists());
    assert!(history(&manager)
        .iter()
        .any(|entry| entry.app == "arcade.tools"));
}

/// A Tools release that fails to install is not tried again automatically. The restarted Tools checks a minute after
/// it starts, so it used to download and try the same release every minute (found by the rc self-update gate).
#[test]
fn hub_lifecycle_a_tools_release_that_fails_to_install_is_not_retried_automatically() {
    let (server, manager) = fixture();
    let file = manager.paths.executable("arcade.tools", Os::Linux, false);
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(
        &file,
        fake_app(&manager.paths, "arcade.tools", "1.0.0", false),
    )
    .unwrap();
    fs::set_permissions(&file, fs::Permissions::from_mode(0o755)).unwrap();
    arcade_tools_core::platform::CommandSpec {
        program: file.clone(),
        args: vec!["--install".into(), "--silent".into(), "--no-launch".into()],
    }
    .run(&manager.paths)
    .unwrap();
    manager.set_updates_enabled(true).unwrap();
    manager.set_auto_update("arcade.tools", true).unwrap();
    let release = |version: &str, fail: bool| {
        server.publish(
            "arcade.tools",
            version,
            "stable",
            &[(
                "Tools_x64.AppImage",
                &fake_app(&manager.paths, "arcade.tools", version, fail),
            )],
            "nsis",
        );
        server.amend_manifest("arcade.tools", version, "stable", |manifest| {
            manifest["assets"][0]["installArgs"] = json!(["--install", "--silent"]);
        });
        manager.check_updates().unwrap();
    };
    let auto = |manager: &Manager| {
        manager
            .prepare_auto_self_update(
                Some(0),
                &Time(10_000_000_000),
                LaunchMode::Background,
                &AtomicBool::new(false),
                &mut |_: &StagedSelfUpdate| Ok(()),
            )
            .unwrap()
    };

    release("2.0.0", true);
    let staged = auto(&manager).expect("2.0.0 is offered and staged");
    let mut plan = staged.plan.clone();
    plan.parent_pid = 2_000_000_000; // the exited parent
    assert!(manager
        .finish_self_update(&plan, &AtomicBool::new(false), &mut |_| {})
        .is_err());
    assert_eq!(
        manager
            .preferences()
            .unwrap()
            .updates
            .rolled_back
            .get("arcade.tools")
            .map(String::as_str),
        Some("2.0.0")
    );
    manager.check_updates().unwrap();
    assert!(auto(&manager).is_none(), "2.0.0 is not tried again");

    release("3.0.0", false);
    assert!(auto(&manager).is_some(), "a newer release is");
}

struct RunningApp {
    server: Mutex<Option<Server>>,
    busy: AtomicBool,
    quit: AtomicBool,
}
impl Handler for RunningApp {
    fn describe(&self) -> Vec<Action> {
        vec![]
    }
    fn invoke(&self, _: InvokeRequest, _: &InvokeContext) -> Result<Reply, LinkError> {
        Err(LinkError::busy())
    }
    fn status(&self) -> Value {
        json!({ "busy": self.busy.load(Ordering::SeqCst), "background": true })
    }
    fn activate(&self) -> Result<(), LinkError> {
        Ok(())
    }
    fn quit(&self) -> Result<(), LinkError> {
        self.quit.store(true, Ordering::SeqCst);
        self.server.lock().unwrap().take();
        Ok(())
    }
}
fn running(manager: &Manager) -> Arc<RunningApp> {
    let app = Arc::new(RunningApp {
        server: Mutex::new(None),
        busy: AtomicBool::new(true),
        quit: AtomicBool::new(false),
    });
    let server = Server::start(
        ServerConfig {
            app: PeerInfo {
                id: "arcade.look".into(),
                version: "1.0.0".into(),
            },
            locations: manager.paths.link.clone(),
        },
        app.clone(),
    )
    .unwrap();
    *app.server.lock().unwrap() = Some(server);
    app
}

#[test]
fn hub_lifecycle_busy_holds_verification_before_quit_and_same_mode_restart() {
    let (server, manager) = fixture();
    installed(&server, &manager, "arcade.look");
    let app = running(&manager);
    publish(&server, &manager, "arcade.look", "2.0.0", false);
    let downloads = || {
        server
            .requests
            .lock()
            .unwrap()
            .iter()
            .filter(|(route, _)| {
                route.contains("/assets/arcade-look-2.0.0") && route.ends_with(".AppImage")
            })
            .count()
    };
    assert_eq!(
        operate(&manager, "arcade.look", Operation::Update)
            .unwrap_err()
            .code,
        "busy"
    );
    assert!(!app.quit.load(Ordering::SeqCst));
    // The busy refusal comes before the download (m19).
    assert_eq!(downloads(), 0);
    manager.set_auto_update("arcade.look", true).unwrap();
    assert!(
        !manager
            .auto_update(
                "arcade.look",
                Some(0),
                &Time(1000),
                &AtomicBool::new(false),
                &mut |_| {}
            )
            .unwrap()
            .decision
            .eligible
    );
    let mut held: Value = serde_json::from_str(arcade_tools_core::catalog::SNAPSHOT).unwrap();
    for entry in held["apps"].as_array_mut().unwrap() {
        entry["minTools"] = json!("9.0.0");
    }
    // Reuse the catalog client to populate its real envelope, not a synthetic
    // manager setting; minTools is checked before download/quit.
    server.routes.lock().unwrap().insert(
        "/held/catalog.json".into(),
        serde_json::to_vec(&held).unwrap(),
    );
    arcade_tools_core::catalog::CatalogClient::with_url(
        manager.paths.clone(),
        Source::test_server(&server.url).unwrap(),
        &format!("{}held/catalog.json", server.url),
    )
    .unwrap()
    .refresh_catalog();
    assert_eq!(
        operate(&manager, "arcade.look", Operation::Update)
            .unwrap_err()
            .code,
        "version_mismatch"
    );
    assert!(!app.quit.load(Ordering::SeqCst));
    arcade_tools_core::catalog::CatalogClient::with_url(
        manager.paths.clone(),
        Source::test_server(&server.url).unwrap(),
        &format!("{}catalog.json", server.url),
    )
    .unwrap()
    .refresh_catalog();
    app.busy.store(false, Ordering::SeqCst);
    let mut verified = false;
    manager
        .operate(
            &request("arcade.look", Operation::Update),
            &AtomicBool::new(false),
            &mut |progress| {
                if progress.phase == "Verified SHA-256" {
                    verified = true;
                    assert!(!app.quit.load(Ordering::SeqCst));
                }
                if progress.phase == "Installing" {
                    assert!(verified && app.quit.load(Ordering::SeqCst));
                }
            },
        )
        .unwrap();
    wait_for(&manager.paths.home.join("installer-events"), |text| {
        text.lines().any(|line| {
            serde_json::from_str::<Value>(line).is_ok_and(|event| {
                event["version"] == "2.0.0" && event["args"] == json!(["--background"])
            })
        })
    });
}

#[test]
fn hub_lifecycle_refuses_corrupt_rollback_and_cleans_first_install_failure() {
    let (server, manager) = fixture();
    publish(&server, &manager, "arcade.look", "1.0.0", true);
    assert_eq!(
        operate(&manager, "arcade.look", Operation::Install)
            .unwrap_err()
            .code,
        "installer"
    );
    assert!(manager.receipt("arcade.look").unwrap().is_none());
    assert!(!manager
        .paths
        .executable("arcade.look", Os::Linux, false)
        .exists());
    assert!(!manager
        .paths
        .data
        .join("applications/arcade-look.desktop")
        .exists());
    assert!(fs::symlink_metadata(manager.paths.home.join(".local/bin/arcade-look")).is_err());
    installed(&server, &manager, "arcade.look");
    publish(&server, &manager, "arcade.look", "2.0.0", false);
    operate(&manager, "arcade.look", Operation::Update).unwrap();
    let record: Value = serde_json::from_slice(
        &fs::read(manager.paths.state().join("arcade.look.previous.json")).unwrap(),
    )
    .unwrap();
    let package = record["record"]["package"]["path"].as_str().unwrap();
    fs::write(package, "corrupted").unwrap();
    let before = manager.receipt("arcade.look").unwrap().unwrap();
    assert_eq!(
        operate(&manager, "arcade.look", Operation::Rollback)
            .unwrap_err()
            .code,
        "checksum"
    );
    assert_eq!(manager.receipt("arcade.look").unwrap().unwrap(), before);
}

#[test]
fn hub_lifecycle_releases_need_a_trusted_signature_and_a_matching_manifest() {
    use arcade_link::release as link;
    let (server, manager) = fixture();
    installed(&server, &manager, "arcade.look");
    publish(&server, &manager, "arcade.look", "2.0.0", false);
    let prefix = "/assets/arcade-look-2.0.0-stable/";
    let refused = |code: &str| {
        let error = manager.check("arcade.look").unwrap_err();
        assert_eq!(error.code, code, "{error:?}");
        assert_eq!(
            operate(&manager, "arcade.look", Operation::Update)
                .unwrap_err()
                .code,
            code
        );
        assert_eq!(
            manager.record("arcade.look").unwrap().unwrap().version,
            "1.0.0"
        );
    };
    // A valid signature from a key Tools doesn't trust is no signature.
    let sig_route = format!("{prefix}manifest.json.sig");
    let genuine = server.routes.lock().unwrap()[&sig_route].clone();
    let json = server.routes.lock().unwrap()[&format!("{prefix}manifest.json")].clone();
    let foreign = link::SecretKey::generate().unwrap();
    let (_, signature) =
        link::sign_manifest(&link::ReleaseManifest::from_json(&json).unwrap(), &foreign);
    server
        .routes
        .lock()
        .unwrap()
        .insert(sig_route.clone(), signature.into_bytes());
    refused("signature");
    server.routes.lock().unwrap().insert(sig_route, genuine);
    // arcade-release.json is unsigned: an installer the signed manifest doesn't describe is refused.
    server.amend_manifest("arcade.look", "2.0.0", "stable", |manifest| {
        manifest["assets"][0]["sha256"] = json!("0".repeat(64));
    });
    refused("manifest");
    let sha = checksum(
        &server
            .root
            .path()
            .join("arcade-look-2.0.0-stable/App_x64.AppImage"),
    )
    .unwrap();
    server.amend_manifest("arcade.look", "2.0.0", "stable", |manifest| {
        manifest["assets"][0]["sha256"] = json!(sha);
    });
    assert!(manager.check("arcade.look").unwrap().update_available);
}

#[test]
fn hub_lifecycle_updates_download_only_the_changed_chunks() {
    let (server, manager) = fixture();
    let id = "arcade.look";
    // The script changes between versions; a large shared payload (a comment) does not.
    let mut x = 0x9e37_79b9_7f4a_7c15u64;
    let payload: String = (0..512 * 1024)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            format!("{:02x}", x as u8)
        })
        .collect();
    let release = |version: &str| {
        let mut bytes = fake_app(&manager.paths, id, version, false);
        bytes.extend_from_slice(format!("\n# {payload}\n").as_bytes());
        server.publish(
            id,
            version,
            "stable",
            &[("App_x64.AppImage", &bytes)],
            "nsis",
        );
        server.amend_manifest(id, version, "stable", |manifest| {
            manifest["assets"][0]["installArgs"] = json!(["--install", "--silent"]);
        });
        bytes.len() as u64
    };
    release("1.0.0");
    operate(&manager, id, Operation::Install).unwrap();
    wait_for(
        &manager.paths.link.registry.join(format!("{id}.json")),
        |text| text.contains("1.0.0"),
    );
    let size = release("2.0.0");
    server.requests.lock().unwrap().clear();
    operate(&manager, id, Operation::Update).unwrap();
    assert_eq!(manager.record(id).unwrap().unwrap().version, "2.0.0");
    let installer = "/assets/arcade-look-2.0.0-stable/App_x64.AppImage";
    let ranges: Vec<(u64, u64)> = server
        .requests
        .lock()
        .unwrap()
        .iter()
        .filter(|(route, _)| route == installer)
        .map(|(_, headers)| {
            let spec = headers
                .iter()
                .find_map(|h| {
                    h.strip_prefix("range: bytes=")
                        .or(h.strip_prefix("Range: bytes="))
                })
                .expect("every installer request asks for a range");
            let (a, b) = spec.split_once('-').unwrap();
            (a.parse().unwrap(), b.parse().unwrap())
        })
        .collect();
    let fetched: u64 = ranges.iter().map(|(a, b)| b - a + 1).sum();
    assert!(
        !ranges.is_empty() && fetched * 4 < size,
        "{ranges:?} of {size} bytes"
    );
    // The new package's chunk list is kept for the next update; the old one goes with its package.
    let installers = arcade_tools_core::installation::installers(&manager.paths, id);
    let saved = fs::read_dir(&installers)
        .unwrap()
        .filter(|e| {
            e.as_ref()
                .unwrap()
                .file_name()
                .to_string_lossy()
                .ends_with(".manifest.json")
        })
        .count();
    assert!(saved >= 1);

    // A host that ignores Range (answers 200 with the whole file) breaks the delta; the full download still works.
    release("3.0.0");
    let route = "/assets/arcade-look-3.0.0-stable/App_x64.AppImage".to_string();
    let whole = server.routes.lock().unwrap()[&route].clone();
    server.replies.lock().unwrap().insert(
        route,
        support::HttpReply {
            status: "200 OK".into(),
            headers: vec![],
            body: whole,
        },
    );
    operate(&manager, id, Operation::Update).unwrap();
    assert_eq!(manager.record(id).unwrap().unwrap().version, "3.0.0");

    // A tampered chunk is rejected (PLAN exit gate): a mirror serves wrong bytes for the delta's ranges, the
    // assembled file fails its check, and the intact whole file is installed instead.
    release("4.0.0");
    let route = "/assets/arcade-look-4.0.0-stable/App_x64.AppImage".to_string();
    let published = server.routes.lock().unwrap()[&route].clone();
    let tampered: Vec<u8> = published.iter().map(|b| b ^ 0x5a).collect();
    server
        .tampered_ranges
        .lock()
        .unwrap()
        .insert(route.clone(), tampered);
    server.requests.lock().unwrap().clear();
    operate(&manager, id, Operation::Update).unwrap();
    let record = manager.record(id).unwrap().unwrap();
    assert_eq!(record.version, "4.0.0");
    assert_eq!(
        record.sha256,
        format!("{:x}", sha2::Sha256::digest(&published)),
        "the installed package is the published one"
    );
    let asked: Vec<Option<String>> = server
        .requests
        .lock()
        .unwrap()
        .iter()
        .filter(|(r, _)| *r == route)
        .map(|(_, headers)| {
            headers.iter().find_map(|h| {
                h.to_ascii_lowercase()
                    .strip_prefix("range: bytes=")
                    .map(str::to_owned)
            })
        })
        .collect();
    assert!(
        asked
            .iter()
            .any(|r| r.as_deref().is_some_and(|r| !r.ends_with('-'))),
        "the delta was tried: {asked:?}"
    );
    assert!(
        asked
            .iter()
            .any(|r| r.as_deref().is_none_or(|r| r.ends_with('-'))),
        "then the whole file was fetched: {asked:?}"
    );

    // A tampered file is never installed: when the host serves wrong bytes for the delta and the whole file alike,
    // the update fails and 4.0.0 stays. (Bytes the delta takes from the installed copy are never fetched, so the
    // tampering covers the whole file.)
    release("5.0.0");
    let route = "/assets/arcade-look-5.0.0-stable/App_x64.AppImage".to_string();
    {
        let mut routes = server.routes.lock().unwrap();
        for byte in routes.get_mut(&route).unwrap().iter_mut() {
            *byte ^= 0x5a;
        }
    }
    assert!(operate(&manager, id, Operation::Update).is_err());
    let record = manager.record(id).unwrap().unwrap();
    assert_eq!(record.version, "4.0.0");
    assert_eq!(
        record.sha256,
        format!("{:x}", sha2::Sha256::digest(&published))
    );
}

#[test]
fn hub_lifecycle_a_withdrawn_release_is_never_offered_and_installed_copies_are_told_to_roll_back() {
    let (server, manager) = fixture();
    installed(&server, &manager, "arcade.look");
    publish(&server, &manager, "arcade.look", "2.0.0", false);
    operate(&manager, "arcade.look", Operation::Update).unwrap();
    let view = |manager: &Manager| {
        manager
            .list(false)
            .unwrap()
            .into_iter()
            .find(|app| app.id == "arcade.look")
            .unwrap()
    };
    assert_eq!(view(&manager).withdrawn, None);
    // The catalog withdraws 2.0.0.
    let mut catalog: Value =
        serde_json::from_slice(&server.routes.lock().unwrap()["/catalog.json"]).unwrap();
    for app in catalog["apps"].as_array_mut().unwrap() {
        if app["id"] == "arcade.look" {
            app["bad"] = json!([{"tag": "v2.0.0", "reason": "Loses your settings on start."}]);
        }
    }
    server.routes.lock().unwrap().insert(
        "/withdrawn/catalog.json".into(),
        serde_json::to_vec(&catalog).unwrap(),
    );
    arcade_tools_core::catalog::CatalogClient::with_url(
        manager.paths.clone(),
        Source::test_server(&server.url).unwrap(),
        &format!("{}withdrawn/catalog.json", server.url),
    )
    .unwrap()
    .refresh_catalog();
    assert_eq!(
        view(&manager).withdrawn.as_deref(),
        Some("Loses your settings on start.")
    );
    // Discovery skips it: the newest release Tools offers is 1.0.0, which is older, so no update.
    let check = manager.check("arcade.look").unwrap();
    assert_eq!(check.version, "1.0.0");
    assert!(!check.update_available);
    operate(&manager, "arcade.look", Operation::Rollback).unwrap();
    assert_eq!(
        manager.record("arcade.look").unwrap().unwrap().version,
        "1.0.0"
    );
    assert_eq!(view(&manager).withdrawn, None);
}

#[test]
fn hub_lifecycle_nightly_and_back_to_stable_installs_and_backs_up_the_data_first() {
    let (server, manager) = fixture();
    let id = "arcade.look";
    installed(&server, &manager, id);
    let data = manager.paths.data_folders(id, Os::Linux)[0].clone();
    fs::create_dir_all(&data).unwrap();
    fs::write(data.join("settings.json"), r#"{"schema":1}"#).unwrap();
    // Stable 1.0.0 → Nightly 1.1.0: the switch is an update even though stable is current.
    server.publish(
        id,
        "1.1.0",
        "nightly",
        &[(
            "App_x64.AppImage",
            &fake_app(&manager.paths, id, "1.1.0", false),
        )],
        "nsis",
    );
    server.amend_manifest(id, "1.1.0", "nightly", |manifest| {
        manifest["assets"][0]["installArgs"] = json!(["--install", "--silent"]);
    });
    manager
        .set_channel(id, arcade_tools_core::release::Channel::Nightly)
        .unwrap();
    let view = |manager: &Manager| {
        let value = serde_json::to_value(
            manager
                .list(false)
                .unwrap()
                .into_iter()
                .find(|app| app.id == id)
                .unwrap(),
        )
        .unwrap();
        (value["channel"].clone(), value["installedChannel"].clone())
    };
    assert_eq!(view(&manager), (json!("nightly"), json!("stable")));
    assert!(manager.check(id).unwrap().update_available);
    operate(&manager, id, Operation::Update).unwrap();
    assert_eq!(view(&manager), (json!("nightly"), json!("nightly")));
    // The nightly migrates the data forward.
    fs::write(data.join("settings.json"), r#"{"schema":2}"#).unwrap();
    // Back to Stable: the lower stable version is installed, after a backup of the data.
    manager
        .set_channel(id, arcade_tools_core::release::Channel::Stable)
        .unwrap();
    let check = manager.check(id).unwrap();
    assert_eq!(check.version, "1.0.0");
    assert!(check.update_available);
    let message = operate(&manager, id, Operation::Update).unwrap();
    assert!(message.contains("backed up"), "{message}");
    assert_eq!(manager.record(id).unwrap().unwrap().version, "1.0.0");
    assert_eq!(view(&manager), (json!("stable"), json!("stable")));
    let backup = arcade_tools_core::channel_backup::root(&manager.paths, id);
    let copied: Vec<_> = walk(&backup)
        .into_iter()
        .filter(|p| p.file_name().is_some_and(|n| n == "settings.json"))
        .collect();
    assert_eq!(copied.len(), 1, "{copied:?}");
    assert_eq!(fs::read_to_string(&copied[0]).unwrap(), r#"{"schema":2}"#);
    assert_eq!(
        fs::read_to_string(data.join("settings.json")).unwrap(),
        r#"{"schema":2}"#,
        "the live data is left for the app's own downgrade rule"
    );
}

fn walk(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() {
            out.extend(walk(&path));
        } else {
            out.push(path);
        }
    }
    out
}

#[test]
fn quiet_updates_are_on_for_a_new_install_only() {
    // A new install: no preferences, no app receipts.
    let (_server, manager) = fixture();
    assert!(manager.seed_first_run().unwrap());
    let prefs = manager.preferences().unwrap();
    assert!(prefs.updates.auto_update_default);
    assert!(prefs.updates.auto_update_for("arcade.look"));
    assert_eq!(
        prefs.whats_new_seen.as_deref(),
        Some(arcade_tools_core::suite::current_minor().as_str()),
        "a new install never shows What's new"
    );
    assert!(prefs.mac_shortcuts.offered);
    // A choice of the user's own still wins, and seeding never runs twice.
    manager.set_auto_update("arcade.look", false).unwrap();
    assert!(!manager
        .preferences()
        .unwrap()
        .updates
        .auto_update_for("arcade.look"));
    assert!(!manager.seed_first_run().unwrap());

    // Someone with preferences already (an update from 1.2) keeps auto-update off and sees What's new.
    let (_server, existing) = fixture();
    existing.complete_onboarding().unwrap();
    assert!(!existing.seed_first_run().unwrap());
    let prefs = existing.preferences().unwrap();
    assert!(!prefs.updates.auto_update_for("arcade.look"));
    assert_eq!(prefs.whats_new_seen, None);
    assert!(!prefs.mac_shortcuts.offered);

    // Someone with an app installed but no preferences file is not new either.
    let (server, with_app) = fixture();
    installed(&server, &with_app, "arcade.look");
    let _ = fs::remove_file(with_app.paths.state().join("preferences.json"));
    assert!(!with_app.seed_first_run().unwrap());
    assert!(!with_app
        .preferences()
        .unwrap()
        .updates
        .auto_update_for("arcade.look"));
}

#[test]
fn tour_whats_new_and_mac_offer_are_kept_and_validated() {
    let (_server, manager) = fixture();
    manager
        .set_tour(
            vec![
                "arcade.find".into(),
                "arcade.box".into(),
                "arcade.find".into(),
            ],
            false,
        )
        .unwrap();
    manager.set_whats_new_seen("1.3").unwrap();
    assert!(manager.set_whats_new_seen("1.3.0").is_err());
    assert!(manager.set_tour(vec!["../etc".into()], true).is_err());
    manager
        .set_mac_shortcuts(std::collections::BTreeMap::from([(
            "arcade.find/show".to_owned(),
            "Ctrl+Alt+F".to_owned(),
        )]))
        .unwrap();
    assert!(manager
        .set_mac_shortcuts(std::collections::BTreeMap::from([(
            "arcade.find".to_owned(),
            "Ctrl+Alt+F".to_owned(),
        )]))
        .is_err());
    let prefs = manager.preferences().unwrap();
    assert_eq!(prefs.tour.done, ["arcade.box", "arcade.find"]);
    assert!(!prefs.tour.finished);
    assert_eq!(prefs.whats_new_seen.as_deref(), Some("1.3"));
    assert!(prefs.mac_shortcuts.offered);
    assert_eq!(
        prefs.mac_shortcuts.previous["arcade.find/show"],
        "Ctrl+Alt+F"
    );
    // An older Tools that reads this file keeps the new fields (they land in its `extra`).
    let text = fs::read_to_string(manager.paths.state().join("preferences.json")).unwrap();
    let raw: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(raw["tour"]["done"], json!(["arcade.box", "arcade.find"]));
    assert_eq!(raw["whatsNewSeen"], "1.3");
}
