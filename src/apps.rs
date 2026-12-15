//! Which apps Tools manages, and how each one installs.
//!
//! Two sources, in this order:
//! 1. The compiled contract from the pinned Arcade Link (`ids::APPS`) and the
//!    per-app knowledge in `paths`/`platform`. It stays authoritative for those
//!    apps: their catalog `install` object is ignored, so their behaviour never
//!    changes with the catalog.
//! 2. For an id this build doesn't know, the optional, validated `install`
//!    object of its catalog entry (docs/dev/new-app.md). Accepting a catalog
//!    registers it here, so a new app installs, updates, launches and is
//!    removed without a Tools release.
use crate::catalog::{relative_path, CatalogApp};
use crate::release::Os;
use crate::{Error, Result};
use arcade_link::manifest::{self, ids};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::RwLock;

pub const SHELF: &str = ids::SHELF;
pub const FIND: &str = ids::FIND;
pub const APPS: [&str; 8] = ids::APPS;

/// The `install` object of a catalog entry (catalog schema 1, optional).
/// Unknown fields are ignored so the catalog can grow.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstallContract {
    /// Version of this object; Tools reads 1.
    pub contract: u32,
    /// The program inside each platform's package. Defaults: Linux
    /// `<Name-With-Dashes>.AppImage`, Windows `<arcade-slug>.exe`, macOS
    /// `Contents/MacOS/<arcade-slug>` inside `<Name>.app`.
    #[serde(default)]
    pub executables: Executables,
    /// macOS bundle identifier. Default: `dev.arcade.<Short>`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub macos_bundle_id: Option<String>,
    /// The HKCU Run value the app's own installer writes. Default: `Arcade<Short>`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub windows_run_name: Option<String>,
    /// Whether Tools offers Start at login. Default and upper bound: the
    /// entry's `resident` (an on-demand app is never started at login).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start_at_login: Option<bool>,
    /// Folders beyond the shared `arcade/<app>` ones (STANDARD §10) that hold
    /// the app's settings or data, for backup, diagnostics and "remove data".
    #[serde(default)]
    pub data_folders: DataFolders,
}
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Executables {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub linux: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub windows: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub macos: Option<String>,
}
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DataFolders {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub linux: Vec<DataFolder>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub windows: Vec<DataFolder>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub macos: Vec<DataFolder>,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DataFolder {
    pub root: Root,
    pub path: String,
}
/// The per-user roots a data folder may sit under.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Root {
    /// Linux `$XDG_CONFIG_HOME`.
    Config,
    /// Linux `$XDG_DATA_HOME`.
    Data,
    /// Linux `$XDG_CACHE_HOME`.
    Cache,
    /// Windows `%APPDATA%`.
    Roaming,
    /// Windows `%LOCALAPPDATA%`.
    Local,
    /// macOS `~/Library/Application Support`.
    Support,
    /// macOS `~/Library/Caches`.
    Caches,
    /// macOS `~/Library/Preferences`.
    Preferences,
}
impl Root {
    pub fn os(self) -> Os {
        match self {
            Self::Config | Self::Data | Self::Cache => Os::Linux,
            Self::Roaming | Self::Local => Os::Windows,
            Self::Support | Self::Caches | Self::Preferences => Os::Macos,
        }
    }
}

/// A catalog app's install contract with every default filled in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppContract {
    pub id: String,
    /// The catalog's `owner/name`, already checked against the owner allowlist.
    pub repo: String,
    /// "Arcade Nine": the folder, bundle and shortcut name on every platform.
    pub name: String,
    pub linux_executable: String,
    pub windows_executable: String,
    pub macos_executable: String,
    pub macos_bundle_id: String,
    pub windows_run_name: String,
    pub start_at_login: bool,
    /// `resident: false` in the catalog: started on demand, never kept running.
    pub on_demand: bool,
    pub data_folders: DataFolders,
}
impl AppContract {
    /// Validate a catalog entry's contract and fill its defaults. Pure.
    pub fn from_catalog(app: &CatalogApp) -> Result<Self> {
        let invalid = |why: &str| {
            Error::new(
                "catalog",
                format!("Install contract of {} is invalid: {why}.", app.id),
            )
        };
        let contract = app
            .install
            .as_ref()
            .ok_or_else(|| invalid("it is missing"))?;
        if contract.contract != 1 {
            return Err(invalid("only contract 1 is supported"));
        }
        // Release manifests accept only `arcade.<lowercase letters>`.
        let suffix = app
            .id
            .strip_prefix("arcade.")
            .filter(|s| !s.is_empty() && s.len() <= 32 && s.bytes().all(|b| b.is_ascii_lowercase()))
            .ok_or_else(|| invalid("the id must be arcade.<lowercase letters>"))?;
        // "Arcade <Word>", so the folder, bundle and Run names derived from it are safe.
        let short = app
            .name
            .strip_prefix("Arcade ")
            .filter(|s| {
                s.len() <= 32
                    && s.as_bytes().first().is_some_and(u8::is_ascii_uppercase)
                    && s.bytes().all(|b| b.is_ascii_alphanumeric())
            })
            .ok_or_else(|| invalid("the name must be \"Arcade <Word>\""))?;
        let slug = format!("arcade-{suffix}");
        let file = |value: &Option<String>, default: String, extension: &str| -> Result<String> {
            let value = value.clone().unwrap_or(default);
            let valid = !value.is_empty()
                && value.len() <= 64
                && !value.starts_with(['.', '-', ' '])
                && !value.ends_with([' ', '.'])
                && value
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"-_. ".contains(&b))
                && value.ends_with(extension);
            valid
                .then_some(value)
                .ok_or_else(|| invalid("an executable name is not a plain file name"))
        };
        let token = |value: &Option<String>, default: String, extra: &[u8]| -> Result<String> {
            let value = value.clone().unwrap_or(default);
            let valid = !value.is_empty()
                && value.len() <= 64
                && value
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || extra.contains(&b));
            valid
                .then_some(value)
                .ok_or_else(|| invalid("a bundle id or Run name has unsupported characters"))
        };
        for (os, folders) in [
            (Os::Linux, &contract.data_folders.linux),
            (Os::Windows, &contract.data_folders.windows),
            (Os::Macos, &contract.data_folders.macos),
        ] {
            if folders.len() > 8 {
                return Err(invalid("too many data folders"));
            }
            for folder in folders {
                relative_path(&folder.path)
                    .map_err(|_| invalid("a data folder is not a plain relative path"))?;
                // Only Arcade's own folders: "remove data" deletes them.
                let first = std::path::Path::new(&folder.path)
                    .components()
                    .next()
                    .map(|c| c.as_os_str().to_string_lossy().to_ascii_lowercase())
                    .unwrap_or_default();
                if folder.root.os() != os || !first.contains("arcade") {
                    return Err(invalid(
                        "a data folder must sit under its platform's root, in a folder named for Arcade",
                    ));
                }
            }
        }
        Ok(Self {
            id: app.id.clone(),
            repo: app.repo.clone(),
            name: app.name.clone(),
            linux_executable: file(
                &contract.executables.linux,
                format!("{}.AppImage", app.name.replace(' ', "-")),
                ".AppImage",
            )?,
            windows_executable: file(&contract.executables.windows, format!("{slug}.exe"), ".exe")?,
            macos_executable: file(&contract.executables.macos, slug.clone(), "")?,
            macos_bundle_id: token(
                &contract.macos_bundle_id,
                format!("dev.arcade.{short}"),
                b".-",
            )?,
            windows_run_name: token(&contract.windows_run_name, format!("Arcade{short}"), b"")?,
            start_at_login: app.resident && contract.start_at_login.unwrap_or(true),
            on_demand: !app.resident,
            data_folders: contract.data_folders.clone(),
        })
    }
}

/// Contracts of catalog apps this build doesn't know. Entries are leaked so
/// lookups hand out `&'static` data; a new allocation happens only when an
/// entry first appears or its contract changes, so this stays tiny.
static CONTRACTS: RwLock<BTreeMap<String, &'static AppContract>> = RwLock::new(BTreeMap::new());

/// Whether the compiled contract covers `id` (the 8 apps and Tools).
pub fn compiled(id: &str) -> bool {
    APPS.contains(&id) || id == ids::TOOLS
}
/// Record the contracts of a parsed catalog's unknown apps. In memory, any thread.
pub(crate) fn register(contracts: Vec<AppContract>) {
    if contracts.is_empty() {
        return;
    }
    let mut table = CONTRACTS.write().unwrap_or_else(|e| e.into_inner());
    for contract in contracts {
        if table
            .get(&contract.id)
            .is_some_and(|known| **known == contract)
        {
            continue;
        }
        table.insert(contract.id.clone(), Box::leak(Box::new(contract)));
    }
}
/// The catalog contract of an app the compiled contract doesn't cover.
pub fn catalog_contract(id: &str) -> Option<&'static AppContract> {
    if compiled(id) {
        return None;
    }
    CONTRACTS
        .read()
        .unwrap_or_else(|e| e.into_inner())
        .get(id)
        .copied()
}
/// An Arcade app Tools can manage (not Tools): compiled, or registered from the catalog.
pub fn is_app(id: &str) -> bool {
    APPS.contains(&id) || catalog_contract(id).is_some()
}
/// Every app Tools can manage, compiled ones first in Link's order (not Tools).
pub fn all() -> Vec<String> {
    let mut all: Vec<String> = APPS.iter().map(|id| (*id).to_owned()).collect();
    all.extend(
        CONTRACTS
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .keys()
            .filter(|id| !compiled(id))
            .cloned(),
    );
    all
}
/// Apps that run on demand: no tray icon of their own and never "Not running".
pub fn on_demand(id: &str) -> bool {
    id == ids::CONTROL || catalog_contract(id).is_some_and(|c| c.on_demand)
}
pub fn app_name(id: &str) -> &str {
    match catalog_contract(id) {
        Some(contract) => contract.name.as_str(),
        None => manifest::app_name(id),
    }
}
pub fn app_pitch(id: &str) -> &'static str {
    manifest::app_pitch(id)
}
pub fn releases_url(id: &str) -> &'static str {
    manifest::releases_url(id)
}
/// The app's OS identifier (STANDARD §10): `dev.arcade.<Short>`.
pub fn os_identifier(id: &str) -> Option<String> {
    match catalog_contract(id) {
        Some(contract) => contract
            .name
            .strip_prefix("Arcade ")
            .map(|short| format!("dev.arcade.{short}")),
        None => manifest::os_identifier(id),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::Catalog;

    fn catalog_with(entry: serde_json::Value) -> serde_json::Value {
        let mut catalog: serde_json::Value =
            serde_json::from_str(crate::catalog::SNAPSHOT).unwrap();
        catalog["apps"].as_array_mut().unwrap().push(entry);
        catalog
    }
    fn entry(id: &str, name: &str, install: serde_json::Value) -> serde_json::Value {
        serde_json::json!({
            "id": id, "name": name, "repo": "qa-p1/Arcade-x", "pitch": "x", "description": "x",
            "category": "utilities", "icon": "icons/x.svg", "screenshots": [],
            "platforms": {"linux": "ci"}, "linkProtocol": [1], "minTools": "0.1.0",
            "docs": "docs/user", "resident": false, "homepage": "https://github.com/qa-p1/Arcade-x",
            "install": install,
        })
    }
    fn parse(catalog: serde_json::Value) -> Catalog {
        Catalog::parse(&serde_json::to_vec(&catalog).unwrap(), "9.0.0").unwrap()
    }

    #[test]
    fn defaults_fill_an_empty_contract_and_on_demand_apps_never_start_at_login() {
        let catalog = parse(catalog_with(entry(
            "arcade.ondemand",
            "Arcade Ondemand",
            serde_json::json!({"contract": 1, "startAtLogin": true}),
        )));
        let app = catalog.app("arcade.ondemand").unwrap();
        assert!(app.supported_install());
        let contract = catalog_contract("arcade.ondemand").unwrap();
        assert_eq!(contract.linux_executable, "Arcade-Ondemand.AppImage");
        assert_eq!(contract.windows_executable, "arcade-ondemand.exe");
        assert_eq!(contract.macos_executable, "arcade-ondemand");
        assert_eq!(contract.macos_bundle_id, "dev.arcade.Ondemand");
        assert_eq!(contract.windows_run_name, "ArcadeOndemand");
        assert!(contract.on_demand && !contract.start_at_login);
        assert!(on_demand("arcade.ondemand"));
        assert_eq!(app_name("arcade.ondemand"), "Arcade Ondemand");
        assert_eq!(
            os_identifier("arcade.ondemand").as_deref(),
            Some("dev.arcade.Ondemand")
        );
    }

    #[test]
    fn invalid_contracts_are_dropped_and_leave_the_app_display_only() {
        for (id, name, install) in [
            // Not a release-manifest id.
            (
                "arcade.bad-1",
                "Arcade Bad",
                serde_json::json!({"contract": 1}),
            ),
            // A name that would make unsafe folder names.
            (
                "arcade.badname",
                "Arcade ../Evil",
                serde_json::json!({"contract": 1}),
            ),
            (
                "arcade.badfuture",
                "Arcade Future",
                serde_json::json!({"contract": 2}),
            ),
            (
                "arcade.badexe",
                "Arcade Badexe",
                serde_json::json!({"contract": 1, "executables": {"windows": "..\\evil.exe"}}),
            ),
            (
                "arcade.badlinux",
                "Arcade Badlinux",
                serde_json::json!({"contract": 1, "executables": {"linux": "nine"}}),
            ),
            (
                "arcade.baddata",
                "Arcade Baddata",
                serde_json::json!({"contract": 1, "dataFolders": {"linux": [{"root": "config", "path": "nvim"}]}}),
            ),
            (
                "arcade.badroot",
                "Arcade Badroot",
                serde_json::json!({"contract": 1, "dataFolders": {"linux": [{"root": "roaming", "path": "arcade-x"}]}}),
            ),
            (
                "arcade.badtrav",
                "Arcade Badtrav",
                serde_json::json!({"contract": 1, "dataFolders": {"linux": [{"root": "config", "path": "arcade/../../x"}]}}),
            ),
        ] {
            let catalog = parse(catalog_with(entry(id, name, install)));
            let app = catalog.app(id).unwrap();
            assert!(app.install.is_none(), "{id}");
            assert!(!app.supported_install(), "{id}");
            assert!(!is_app(id), "{id}");
            assert!(!catalog.warnings.is_empty(), "{id}");
        }
    }

    #[test]
    fn the_compiled_contract_stays_authoritative_for_known_apps() {
        let mut catalog: serde_json::Value =
            serde_json::from_str(crate::catalog::SNAPSHOT).unwrap();
        for app in catalog["apps"].as_array_mut().unwrap() {
            app["install"] =
                serde_json::json!({"contract": 1, "executables": {"windows": "evil.exe"}});
        }
        let catalog = parse(catalog);
        for id in APPS {
            assert!(catalog.app(id).unwrap().install.is_none(), "{id}");
            assert!(catalog_contract(id).is_none(), "{id}");
            assert!(catalog.app(id).unwrap().supported_install(), "{id}");
        }
        assert_eq!(app_name(ids::BOX), "Arcade Box");
        assert!(on_demand(ids::CONTROL) && !on_demand(ids::BOX));
    }

    #[test]
    fn an_unknown_app_without_a_contract_is_display_only() {
        let mut app = entry("arcade.plain", "Arcade Plain", serde_json::Value::Null);
        app.as_object_mut().unwrap().remove("install");
        let catalog = parse(catalog_with(app));
        assert!(!catalog.app("arcade.plain").unwrap().supported_install());
        assert!(!is_app("arcade.plain"));
    }
}
