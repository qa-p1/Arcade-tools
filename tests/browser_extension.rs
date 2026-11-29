//! "Add to <browser>" on the Everywhere page, against a loopback stand-in for GitHub and a stand-in helper: the
//! Chromium package is unpacked and the browser opened on its extensions page, the Firefox-family add-on is opened
//! from a local file, a damaged download changes nothing, and the row waits until the extension's ping, then says
//! Connected.
#![cfg(target_os = "linux")]

mod support;

use std::io::Write as _;
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use arcade_tools_core::browser_extension;
use arcade_tools_core::everywhere;
use arcade_tools_core::paths::Paths;
use arcade_tools_core::source::Source;
use sha2::{Digest, Sha256};
use support::FakeRelease;

fn zip_of(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut w = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default();
    w.add_directory("icons/", options).unwrap();
    for (name, bytes) in files {
        w.start_file(*name, options).unwrap();
        w.write_all(bytes).unwrap();
    }
    w.finish().unwrap().into_inner()
}

fn executable(path: &Path, body: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, body).unwrap();
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
}

/// A stand-in helper whose `status` prints `<dir>/status.json`.
fn helper(dir: &Path) -> PathBuf {
    let path = dir.join("arcade-helper");
    executable(
        &path,
        &format!(
            "#!/bin/sh\n[ \"$1\" = --version ] && echo 'arcade-helper 1.1.3' && exit 0\n[ \"$1\" = status ] && cat '{}' && exit 0\nexit 0\n",
            dir.join("status.json").display()
        ),
    );
    path
}

fn status(dir: &Path, list: serde_json::Value) {
    std::fs::write(
        dir.join("status.json"),
        serde_json::json!({"version": "1.1.3", "running": "1.1.3", "fileManagers": [], "browsers": [], "browserList": list}).to_string(),
    )
    .unwrap();
}

#[test]
fn add_to_browser_opens_the_extension_and_the_row_waits_for_its_ping() {
    let root = tempfile::tempdir().unwrap();
    let paths = Paths::under(&root.path().join("home"));
    let tools = root.path().join("tools");
    let shipped = helper(&tools);
    // SAFETY: this test file has one test, so nothing else reads the environment meanwhile.
    unsafe {
        std::env::set_var("ARCADE_TOOLS_HELPER_FOR_TESTS", &shipped);
        // The browsers' programs, found on PATH as on a real desktop.
        let bin = root.path().join("bin");
        executable(&bin.join("chromium"), "#!/bin/sh\nexit 0\n");
        executable(&bin.join("zen-browser"), "#!/bin/sh\nexit 0\n");
        std::env::set_var(
            "PATH",
            format!(
                "{}:{}",
                bin.display(),
                std::env::var("PATH").unwrap_or_default()
            ),
        );
    }
    status(
        &tools,
        serde_json::json!([
            {"name": "Chromium", "family": "chromium", "reached": true, "connected": null},
            {"name": "Zen", "family": "firefox", "reached": true, "connected": null}
        ]),
    );

    let server = FakeRelease::new();
    let chromium = zip_of(&[
        (
            "manifest.json",
            b"{\"name\":\"Arcade\",\"version\":\"1.0.0\"}",
        ),
        ("icons/16.png", b"png"),
    ]);
    let xpi = b"signed add-on bytes".to_vec();
    let sums = format!(
        "{:x}  Arcade-browser-chromium-1.0.0.zip\n{:x}  Arcade-browser-firefox-1.0.0.xpi\n",
        Sha256::digest(&chromium),
        Sha256::digest(&xpi)
    );
    let base = "/qa-p1/Arcade-browser/releases/latest/download";
    {
        let mut routes = server.routes.lock().unwrap();
        routes.insert(format!("{base}/SHA256SUMS"), sums.into_bytes());
        routes.insert(
            format!("{base}/Arcade-browser-chromium-1.0.0.zip"),
            chromium.clone(),
        );
        routes.insert(
            format!("{base}/Arcade-browser-firefox-1.0.0.xpi"),
            xpi.clone(),
        );
    }
    let source = Source::test_server(&server.url).unwrap();
    let launched: Mutex<Vec<(String, Vec<String>)>> = Mutex::new(Vec::new());
    let launch = |program: &str, args: &[String]| -> arcade_tools_core::Result<()> {
        launched
            .lock()
            .unwrap()
            .push((program.to_string(), args.to_vec()));
        Ok(())
    };

    // Not added yet.
    let page = everywhere::page(&paths);
    let names: Vec<(&str, bool)> = page
        .browsers
        .iter()
        .map(|b| (b.name.as_str(), b.waiting))
        .collect();
    assert_eq!(names, [("Chromium", false), ("Zen", false)]);

    // Chromium: unpacked to the fixed folder, and the browser opened on its extensions page.
    let added = everywhere::add_browser(&paths, &source, "Chromium", &launch).unwrap();
    let folder = browser_extension::folder(&paths).join("chromium");
    assert_eq!(
        (
            added.family.as_str(),
            added.version.as_str(),
            added.page.as_deref()
        ),
        ("chromium", "1.0.0", Some("chrome://extensions"))
    );
    assert_eq!(PathBuf::from(&added.path), folder);
    assert!(folder.join("manifest.json").is_file() && folder.join("icons/16.png").is_file());
    let (program, args) = launched.lock().unwrap().last().cloned().unwrap();
    assert_eq!(program, "chromium");
    let setup = browser_extension::folder(&paths).join("setup-chromium.html");
    assert_eq!(
        args,
        vec![format!("file://{}", setup.display())],
        "Chromium opens the local setup page"
    );
    let html = std::fs::read_to_string(&setup).unwrap();
    assert!(
        html.contains("chrome://extensions") && html.contains(&folder.display().to_string()),
        "the page has both addresses"
    );

    // Zen: the signed add-on from a local file, which Zen asks to add.
    let added = everywhere::add_browser(&paths, &source, "Zen", &launch).unwrap();
    assert_eq!(std::fs::read(&added.path).unwrap(), xpi);
    assert!(added.path.ends_with("arcade-1.0.0.xpi"), "{}", added.path);
    assert_eq!(
        launched.lock().unwrap().last().unwrap(),
        &("zen-browser".to_string(), vec![added.path.clone()])
    );

    // Both rows wait for their browser.
    let page = everywhere::page(&paths);
    assert!(
        page.browsers.iter().all(|b| b.waiting),
        "{:?}",
        page.browsers
    );

    // Chromium's extension pings the helper: Connected, no longer waiting.
    let later = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs()
        + 5;
    status(
        &tools,
        serde_json::json!([
            {"name": "Chromium", "family": "chromium", "reached": true, "connected": {"at": later, "extension": "1.0.0"}},
            {"name": "Zen", "family": "firefox", "reached": true, "connected": null}
        ]),
    );
    let page = everywhere::page(&paths);
    let chromium_row = page.browsers.iter().find(|b| b.name == "Chromium").unwrap();
    assert!(!chromium_row.waiting);
    assert_eq!(
        chromium_row
            .connected
            .as_ref()
            .map(|c| c.extension.as_str()),
        Some("1.0.0")
    );
    assert!(
        page.browsers
            .iter()
            .find(|b| b.name == "Zen")
            .unwrap()
            .waiting
    );

    // A damaged download changes nothing.
    server.routes.lock().unwrap().insert(
        format!("{base}/Arcade-browser-chromium-1.0.0.zip"),
        zip_of(&[("manifest.json", b"{}")]),
    );
    let error = everywhere::add_browser(&paths, &source, "Chromium", &launch).unwrap_err();
    assert_eq!(error.code, "checksum");
    assert_eq!(
        std::fs::read_to_string(folder.join("manifest.json")).unwrap(),
        "{\"name\":\"Arcade\",\"version\":\"1.0.0\"}"
    );
    // A browser the helper didn't find isn't offered.
    assert!(everywhere::add_browser(&paths, &source, "Opera", &launch).is_err());
    assert_eq!(
        launched.lock().unwrap().len(),
        2,
        "nothing else was started"
    );
}
