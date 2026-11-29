//! Adding the Arcade extension to a browser from the Everywhere page (PLAN §4.7, "Installing it"). Browsers never let
//! an app install an extension silently, so Tools does everything up to the browser's own one confirmation:
//!
//! - Chromium family (Chrome, Chromium, Brave, Edge, Vivaldi): the release's zip is unpacked to a fixed folder (the
//!   manifest's fixed key gives it the same ID wherever it is), and the browser opens a local page with the three
//!   steps (open the extensions page, Developer mode, Load unpacked) and copy buttons; the folder path is copied too.
//! - Firefox family (Firefox, Zen, LibreWolf): the release's Mozilla-signed .xpi is opened in that browser from a
//!   local file, which asks "Add Arcade?".
//!
//! The row says "Connected" once the extension has pinged the helper from that browser (`arcade-helper status`).

use serde::{Deserialize, Serialize};
use std::io::Read as _;
use std::path::{Path, PathBuf};

use crate::paths::Paths;
use crate::source::Source;
use crate::{Error, Result};

/// Where the extension is released.
pub const REPO: &str = "qa-p1/Arcade-browser";
/// The largest release file Tools fetches for it.
const MAX_FILE: u64 = 16 * 1024 * 1024;
/// The most files the Chromium package may hold.
const MAX_ENTRIES: usize = 256;

/// One browser on the Everywhere page.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct BrowserRow {
    pub name: String,
    /// `chromium` or `firefox`.
    pub family: String,
    /// The helper's host file reaches it.
    pub reached: bool,
    /// The extension's last ping from it.
    pub connected: Option<Connected>,
    /// Tools opened the setup in it, and it hasn't pinged since.
    pub waiting: bool,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Connected {
    pub at: u64,
    pub extension: String,
}

/// What "Add to <browser>" did, for the page to show the step left.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Added {
    pub browser: String,
    pub family: String,
    pub version: String,
    /// The unpacked folder (Chromium family) or the .xpi (Firefox family).
    pub path: String,
    /// The page Tools opened (Chromium family): `chrome://extensions` or the browser's own name for it.
    pub page: Option<String>,
}

/// The extensions page in a Chromium browser.
pub fn extensions_page(browser: &str) -> &'static str {
    match browser {
        "Edge" => "edge://extensions",
        "Brave" => "brave://extensions",
        "Vivaldi" => "vivaldi://extensions",
        _ => "chrome://extensions",
    }
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

/// The page Tools opens in a Chromium browser: Chromium ignores `chrome://` addresses given on its command line
/// (checked on Chromium 156: it opens a new tab) and no web page may link to them, so this local page has the three
/// steps and copy buttons for the extensions page's address and the folder.
pub fn setup_page(browser: &str, page: &str, folder: &Path) -> String {
    let (browser, page, folder) = (
        escape(browser),
        escape(page),
        escape(&folder.to_string_lossy()),
    );
    format!(
        r#"<!doctype html>
<html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>Add Arcade to {browser}</title>
<style>
:root {{ color-scheme: light dark; --fg: #1d1d1f; --muted: #6b6b70; --bg: #fafafa; --card: #fff; --line: #e3e3e6; --accent: #16884b; }}
@media (prefers-color-scheme: dark) {{ :root {{ --fg: #f2f2f4; --muted: #a1a1a8; --bg: #161618; --card: #1f1f22; --line: #333338; }} }}
body {{ margin: 0; font: 15px/1.5 system-ui, -apple-system, "Segoe UI", sans-serif; color: var(--fg); background: var(--bg); }}
main {{ max-width: 640px; margin: 48px auto; padding: 0 16px; }}
h1 {{ font-size: 24px; margin: 0 0 4px; }} p.sub {{ color: var(--muted); margin: 0 0 24px; }}
ol {{ padding: 0; list-style: none; counter-reset: step; }}
li {{ counter-increment: step; background: var(--card); border: 1px solid var(--line); border-radius: 12px; padding: 16px 16px 16px 56px; margin: 0 0 12px; position: relative; }}
li::before {{ content: counter(step); position: absolute; left: 16px; top: 14px; width: 28px; height: 28px; border-radius: 50%; background: var(--accent); color: #fff; display: grid; place-items: center; font-weight: 600; }}
.copy {{ display: flex; gap: 8px; margin-top: 8px; }}
code {{ flex: 1; min-width: 0; overflow-wrap: anywhere; background: var(--bg); border: 1px solid var(--line); border-radius: 8px; padding: 6px 10px; font: 13px ui-monospace, monospace; }}
button {{ font: inherit; border: 1px solid var(--line); background: var(--card); color: var(--fg); border-radius: 8px; padding: 6px 14px; cursor: pointer; }}
button.done {{ border-color: var(--accent); color: var(--accent); }}
.end {{ color: var(--muted); }}
</style></head>
<body><main>
<h1>Add Arcade to {browser}</h1>
<p class="sub">Arcade Tools downloaded the extension. {browser} asks you to add it yourself, in three steps.</p>
<ol>
<li><strong>Open the extensions page.</strong> Copy this address, paste it into the address bar and press Enter.
<div class="copy"><code id="page">{page}</code><button data-copy="page">Copy</button></div></li>
<li><strong>Turn on Developer mode</strong> with the switch at the top right of that page (in Edge, on the left).</li>
<li><strong>Click Load unpacked</strong> and choose this folder. In the folder picker, paste the path
(press Ctrl+L first on Linux, or Cmd+Shift+G on a Mac) and click Select.
<div class="copy"><code id="folder">{folder}</code><button data-copy="folder">Copy</button></div></li>
</ol>
<p class="end">Done: Arcade Tools shows <strong>Connected</strong> for {browser}, and the Arcade button appears in the toolbar. You can close this page.</p>
</main>
<script>
for (const b of document.querySelectorAll('button[data-copy]')) b.addEventListener('click', async () => {{
  try {{ await navigator.clipboard.writeText(document.getElementById(b.dataset.copy).textContent); b.textContent = 'Copied'; b.classList.add('done'); }}
  catch {{ getSelection().selectAllChildren(document.getElementById(b.dataset.copy)); b.textContent = 'Press Ctrl+C'; }}
}});
</script>
</body></html>
"#
    )
}

/// Program names to start each browser with, most likely first (Linux: on PATH; Windows: App Paths names that
/// `start` finds; macOS: application names for `open -a`).
pub fn programs(browser: &str, os: crate::release::Os) -> &'static [&'static str] {
    use crate::release::Os;
    match (os, browser) {
        (Os::Linux, "Chrome") => &["google-chrome-stable", "google-chrome"],
        (Os::Linux, "Chrome Beta") => &["google-chrome-beta"],
        (Os::Linux, "Chrome Dev") => &["google-chrome-unstable"],
        (Os::Linux, "Chromium") => &["chromium", "chromium-browser"],
        (Os::Linux, "Brave") => &["brave-browser", "brave"],
        (Os::Linux, "Edge") => &["microsoft-edge-stable", "microsoft-edge"],
        (Os::Linux, "Vivaldi") => &["vivaldi-stable", "vivaldi"],
        (Os::Linux, "Firefox") => &["firefox", "firefox-esr"],
        (Os::Linux, "Zen") => &["zen-browser", "zen"],
        (Os::Linux, "LibreWolf") => &["librewolf"],
        (Os::Windows, "Chrome") => &["chrome"],
        (Os::Windows, "Chromium") => &["chromium"],
        (Os::Windows, "Brave") => &["brave"],
        (Os::Windows, "Edge") => &["msedge"],
        (Os::Windows, "Vivaldi") => &["vivaldi"],
        (Os::Windows, "Firefox") => &["firefox"],
        (Os::Windows, "Zen") => &["zen"],
        (Os::Macos, "Chrome") => &["Google Chrome"],
        (Os::Macos, "Chrome Beta") => &["Google Chrome Beta"],
        (Os::Macos, "Chromium") => &["Chromium"],
        (Os::Macos, "Brave") => &["Brave Browser"],
        (Os::Macos, "Edge") => &["Microsoft Edge"],
        (Os::Macos, "Vivaldi") => &["Vivaldi"],
        (Os::Macos, "Firefox") => &["Firefox"],
        (Os::Macos, "Zen") => &["Zen", "Zen Browser"],
        (Os::Macos, "LibreWolf") => &["LibreWolf"],
        _ => &[],
    }
}

/// The release file for `family` and its version, from the release's `SHA256SUMS` (read from github.com, outside the
/// API's anonymous limit).
fn pick(sums: &str, family: &str) -> Option<(String, String, String)> {
    sums.lines().find_map(|line| {
        let (hash, name) = line.split_once(char::is_whitespace)?;
        let name = name.trim().trim_start_matches('*');
        let version = match family {
            "chromium" => name
                .strip_prefix("Arcade-browser-chromium-")?
                .strip_suffix(".zip")?,
            _ => name
                .strip_prefix("Arcade-browser-firefox-")?
                .strip_suffix(".xpi")?,
        };
        (hash.len() == 64
            && hash.bytes().all(|b| b.is_ascii_hexdigit())
            && !version.is_empty()
            && !version.contains('/'))
        .then(|| {
            (
                name.to_string(),
                version.to_string(),
                hash.to_ascii_lowercase(),
            )
        })
    })
}

/// Fetches the latest release's package for `family`, checked against its SHA-256, and puts it where browsers load
/// it from: `<Tools state>/browser-extension/chromium/` (unpacked) or `.../arcade-<version>.xpi`.
pub fn fetch(source: &Source, paths: &Paths, family: &str) -> Result<(String, PathBuf)> {
    let sums = String::from_utf8(source.release_file(REPO, "SHA256SUMS", 64 * 1024)?)
        .map_err(|_| Error::new("release", "The extension's checksums aren't text."))?;
    let (name, version, hash) = pick(&sums, family).ok_or_else(|| {
        Error::new(
            "unavailable",
            if family == "firefox" {
                "The Arcade add-on for Firefox and Zen isn't signed by Mozilla yet, so Firefox won't install it."
            } else {
                "The latest Arcade extension release has no package for this browser."
            },
        )
    })?;
    let bytes = source.release_file(REPO, &name, MAX_FILE)?;
    let actual = format!("{:x}", <sha2::Sha256 as sha2::Digest>::digest(&bytes));
    if actual != hash {
        return Err(Error::new(
            "checksum",
            "The extension download doesn't match its checksum; nothing was changed.",
        ));
    }
    let root = folder(paths);
    std::fs::create_dir_all(&root)?;
    if family == "chromium" {
        Ok((version, unpack(&bytes, &root.join("chromium"))?))
    } else {
        let file = root.join(format!("arcade-{version}.xpi"));
        let tmp = root.join(format!(".arcade-{version}.xpi.part"));
        std::fs::write(&tmp, &bytes)?;
        std::fs::rename(&tmp, &file)?;
        Ok((version, file))
    }
}

pub fn folder(paths: &Paths) -> PathBuf {
    paths.state().join("browser-extension")
}

/// Unpacks the Chromium package into `dest`, replacing what was there in one step, so a browser that loaded the
/// folder picks up the new version when it reloads it.
pub fn unpack(zip_bytes: &[u8], dest: &Path) -> Result<PathBuf> {
    let parent = dest
        .parent()
        .ok_or_else(|| Error::new("usage", "No folder for the extension."))?;
    let staging = tempfile::Builder::new()
        .prefix(".unpacking-")
        .tempdir_in(parent)?;
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(zip_bytes))
        .map_err(|e| Error::new("archive", e.to_string()))?;
    if zip.len() > MAX_ENTRIES {
        return Err(Error::new(
            "too_large",
            "The extension package has too many files.",
        ));
    }
    let mut remaining = crate::archive::MAX_ARCHIVE;
    let mut has_manifest = false;
    for i in 0..zip.len() {
        let mut entry = zip
            .by_index(i)
            .map_err(|e| Error::new("archive", e.to_string()))?;
        let name = entry
            .name()
            .map_err(|e| Error::new("archive", e.to_string()))?
            .trim_end_matches('/')
            .to_string();
        if entry.is_dir() {
            continue;
        }
        crate::catalog::relative_path(&name)?;
        if entry
            .unix_mode()
            .is_some_and(|m| m & 0o170000 != 0 && m & 0o170000 != 0o100000)
            || entry.size() > remaining
        {
            return Err(Error::new(
                "archive",
                "Unsafe or oversized file in the extension package.",
            ));
        }
        let mut bytes = Vec::new();
        (&mut entry).take(remaining + 1).read_to_end(&mut bytes)?;
        if bytes.len() as u64 > remaining {
            return Err(Error::new(
                "too_large",
                "The extension package is too large.",
            ));
        }
        remaining -= bytes.len() as u64;
        has_manifest |= name == "manifest.json";
        let path = staging.path().join(&name);
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::write(path, bytes)?;
    }
    if !has_manifest {
        return Err(Error::new(
            "archive",
            "The extension package has no manifest.",
        ));
    }
    let staged = staging.keep();
    let old = parent.join(".previous-chromium");
    let _ = std::fs::remove_dir_all(&old);
    if dest.exists() {
        std::fs::rename(dest, &old)?;
    }
    if let Err(error) = std::fs::rename(&staged, dest) {
        let _ = std::fs::rename(&old, dest);
        let _ = std::fs::remove_dir_all(&staged);
        return Err(error.into());
    }
    let _ = std::fs::remove_dir_all(&old);
    Ok(dest.to_path_buf())
}

/// When Tools last opened the setup in each browser (seconds since 1970), so a row can say "Waiting for you".
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Opened(pub std::collections::BTreeMap<String, u64>);

fn opened_path(paths: &Paths) -> PathBuf {
    folder(paths).join("opened.json")
}

pub fn opened(paths: &Paths) -> Opened {
    std::fs::read_to_string(opened_path(paths))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

pub fn mark_opened(paths: &Paths, browser: &str, at: u64) -> Result<()> {
    let mut list = opened(paths);
    list.0.insert(browser.to_string(), at);
    std::fs::create_dir_all(folder(paths))?;
    std::fs::write(opened_path(paths), serde_json::to_vec_pretty(&list)?)?;
    Ok(())
}

/// The page's rows: the helper's installed browsers, each with its ping and whether Tools is waiting for it.
pub fn rows(list: &serde_json::Value, opened: &Opened) -> Vec<BrowserRow> {
    let mut rows: Vec<BrowserRow> = serde_json::from_value(list.clone()).unwrap_or_default();
    for row in &mut rows {
        let since = opened.0.get(&row.name).copied();
        row.waiting = since.is_some_and(|at| row.connected.as_ref().is_none_or(|c| c.at < at));
    }
    rows
}

/// How to start `browser` with `target` (a URL or a file): the program and its arguments.
pub fn command(
    browser: &str,
    target: &str,
    os: crate::release::Os,
    on_path: impl Fn(&str) -> bool,
) -> Option<(String, Vec<String>)> {
    use crate::release::Os;
    let names = programs(browser, os);
    match os {
        Os::Linux => names
            .iter()
            .find(|n| on_path(n))
            .map(|n| (n.to_string(), vec![target.to_string()])),
        // `start "" <program> <target>` finds the program through App Paths, as the Run box does.
        Os::Windows => names.first().map(|n| {
            (
                "cmd".to_string(),
                vec![
                    "/C".into(),
                    "start".into(),
                    String::new(),
                    n.to_string(),
                    target.to_string(),
                ],
            )
        }),
        Os::Macos => names.first().map(|n| {
            (
                "open".to_string(),
                vec!["-a".into(), n.to_string(), target.to_string()],
            )
        }),
    }
}

pub fn on_path(program: &str) -> bool {
    std::env::var_os("PATH")
        .is_some_and(|p| std::env::split_paths(&p).any(|dir| dir.join(program).is_file()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::release::Os;
    use std::io::Write as _;

    #[test]
    fn the_package_comes_from_the_checksums() {
        let a = "a".repeat(64);
        let b = "B".repeat(64);
        let sums = format!(
            "{a}  Arcade-browser-chromium-1.0.0.zip\n{b}  Arcade-browser-firefox-1.0.0.xpi\n{a}  Arcade-browser-source-1.0.0.zip\n"
        );
        assert_eq!(
            pick(&sums, "chromium"),
            Some((
                "Arcade-browser-chromium-1.0.0.zip".into(),
                "1.0.0".into(),
                a.clone()
            ))
        );
        assert_eq!(
            pick(&sums, "firefox"),
            Some((
                "Arcade-browser-firefox-1.0.0.xpi".into(),
                "1.0.0".into(),
                b.to_ascii_lowercase()
            ))
        );
        // Only an unsigned Firefox package: nothing Firefox would install.
        let unsigned = format!("{a}  Arcade-browser-firefox-1.0.0-unsigned.zip\n");
        assert_eq!(pick(&unsigned, "firefox"), None);
        assert_eq!(pick("nonsense", "chromium"), None);
    }

    #[test]
    fn rows_wait_until_the_browser_pings_after_the_setup_opened() {
        let list = serde_json::json!([
            {"name": "Chrome", "family": "chromium", "reached": true, "connected": {"at": 50, "extension": "1.0.0"}},
            {"name": "Zen", "family": "firefox", "reached": true, "connected": null},
            {"name": "Brave", "family": "chromium", "reached": true, "connected": {"at": 10, "extension": "1.0.0"}},
            {"name": "Edge", "family": "chromium", "reached": true, "connected": null}
        ]);
        let opened = Opened(
            [
                ("Chrome".to_string(), 40),
                ("Zen".to_string(), 40),
                ("Brave".to_string(), 40),
            ]
            .into(),
        );
        let rows = rows(&list, &opened);
        let waiting: Vec<(&str, bool)> =
            rows.iter().map(|r| (r.name.as_str(), r.waiting)).collect();
        assert_eq!(
            waiting,
            [
                ("Chrome", false),
                ("Zen", true),
                ("Brave", true),
                ("Edge", false)
            ]
        );
        assert_eq!(rows[0].connected.as_ref().unwrap().extension, "1.0.0");
    }

    #[test]
    fn each_browser_starts_with_its_own_program() {
        let have = |p: &str| p == "chromium" || p == "zen-browser";
        assert_eq!(
            command("Chromium", "chrome://extensions", Os::Linux, have),
            Some(("chromium".into(), vec!["chrome://extensions".into()]))
        );
        assert_eq!(
            command("Zen", "/x/arcade-1.0.0.xpi", Os::Linux, have),
            Some(("zen-browser".into(), vec!["/x/arcade-1.0.0.xpi".into()]))
        );
        assert_eq!(
            command("Chrome", "chrome://extensions", Os::Linux, have),
            None
        );
        assert_eq!(
            command("Edge", "edge://extensions", Os::Windows, have),
            Some((
                "cmd".into(),
                vec![
                    "/C".into(),
                    "start".into(),
                    String::new(),
                    "msedge".into(),
                    "edge://extensions".into()
                ]
            ))
        );
        assert_eq!(
            command("Firefox", "/x/a.xpi", Os::Macos, have),
            Some((
                "open".into(),
                vec!["-a".into(), "Firefox".into(), "/x/a.xpi".into()]
            ))
        );
        assert_eq!(extensions_page("Brave"), "brave://extensions");
        assert_eq!(extensions_page("Chrome"), "chrome://extensions");
    }

    #[test]
    fn the_setup_page_names_the_steps_and_escapes_the_folder() {
        let page = setup_page("Brave", "brave://extensions", Path::new("/home/a<b>/x"));
        assert!(page.contains("<title>Add Arcade to Brave</title>"));
        assert!(page.contains(">brave://extensions</code>"));
        assert!(page.contains("/home/a&lt;b&gt;/x"));
        assert!(!page.contains("a<b>"));
        assert!(page.contains("Load unpacked") && page.contains("Developer mode"));
    }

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

    #[test]
    fn unpacking_replaces_the_folder_and_refuses_unsafe_packages() {
        let root = std::env::temp_dir().join(format!("tools-browser-ext-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let dest = root.join("chromium");
        unpack(
            &zip_of(&[
                ("manifest.json", b"{\"version\":\"1.0.0\"}"),
                ("icons/16.png", b"png"),
                ("old.js", b"x"),
            ]),
            &dest,
        )
        .unwrap();
        assert!(dest.join("old.js").is_file());
        unpack(
            &zip_of(&[
                ("manifest.json", b"{\"version\":\"1.0.1\"}"),
                ("icons/16.png", b"png"),
            ]),
            &dest,
        )
        .unwrap();
        assert_eq!(
            std::fs::read_to_string(dest.join("manifest.json")).unwrap(),
            "{\"version\":\"1.0.1\"}"
        );
        assert!(
            !dest.join("old.js").exists(),
            "the new version replaces the old one whole"
        );
        assert!(unpack(
            &zip_of(&[("../evil.js", b"x"), ("manifest.json", b"{}")]),
            &dest
        )
        .is_err());
        assert!(unpack(&zip_of(&[("readme.txt", b"x")]), &dest).is_err());
        assert_eq!(
            std::fs::read_to_string(dest.join("manifest.json")).unwrap(),
            "{\"version\":\"1.0.1\"}",
            "a refused package leaves the folder alone"
        );
        assert_eq!(
            std::fs::read_dir(&root).unwrap().count(),
            1,
            "no staging folders are left behind"
        );
        let _ = std::fs::remove_dir_all(&root);
    }
}
