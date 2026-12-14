use arcade_link::hotkeys::{self, ConflictKind, RecordEvent};
use arcade_link::manifest::ids;
use arcade_link::registry::Registry;
use arcade_tools_core::manager::me;
use arcade_tools_core::paths::Paths;
use arcade_tools_core::{Error, Result};
use serde::Serialize;
use serde_json::Value;
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tauri::{Emitter, Manager as _};

type RecordingSlot = Arc<Mutex<Option<hotkeys::Recording>>>;
static RECORDING: Mutex<Option<(u64, RecordingSlot)>> = Mutex::new(None);
static RECORDING_GEN: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct RecordPayload {
    kind: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    value: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShortcutConflictInfo {
    pub kind: &'static str,
    pub message: String,
    pub can_overwrite: bool,
    pub overwrite_label: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub owner_app: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub owner_shortcut: Option<String>,
}

const INDEX_PATH: &str = "arcade/tools/shortcuts-index.json";
const LABELS_PATH: &str = "arcade/tools/shortcut-labels.json";

fn cache_file() -> Result<PathBuf> {
    let cache = match std::env::var_os("ARCADE_HOME").filter(|value| !value.is_empty()) {
        Some(root) => PathBuf::from(root).join("cache"),
        None => Paths::discover()?.cache,
    };
    Ok(cache.join(INDEX_PATH))
}

fn labels_file() -> Result<PathBuf> {
    Ok(Paths::discover()?.config.join(LABELS_PATH))
}

pub(crate) fn read_index() -> Result<Option<Value>> {
    match fs::read(cache_file()?) {
        Ok(bytes) => serde_json::from_slice(&bytes)
            .map(Some)
            .map_err(|error| Error::new("shortcuts_index", error.to_string())),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error.into()),
    }
}

fn read_labels(path: &std::path::Path) -> Result<BTreeMap<String, String>> {
    match fs::read(path) {
        Ok(bytes) => serde_json::from_slice(&bytes)
            .map_err(|error| Error::new("shortcut_labels", error.to_string())),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(BTreeMap::new()),
        Err(error) => Err(error.into()),
    }
}

fn validate_label_key(key: &str) -> Result<()> {
    let Some((_, chord)) = key.split_once('|') else {
        return Err(Error::new(
            "unsupported_input",
            "A shortcut label key must have the form submap|chord.",
        ));
    };
    if chord.trim().is_empty() || key.len() > 512 || key.matches('|').count() != 1 {
        return Err(Error::new(
            "unsupported_input",
            "The shortcut label key is invalid.",
        ));
    }
    Ok(())
}

#[tauri::command]
pub async fn shortcuts_index() -> Result<Option<Value>> {
    tauri::async_runtime::spawn_blocking(read_index)
        .await
        .map_err(|error| Error::new("worker", error.to_string()))?
}

#[tauri::command]
pub async fn current_shortcut_app() -> Result<Option<String>> {
    tauri::async_runtime::spawn_blocking(|| {
        let Some(value) = read_index()? else {
            return Ok(None);
        };
        let index = arcade_tools_overlay::index::Index::parse(value.to_string().as_bytes())
            .map_err(|error| Error::new("shortcuts_index", error))?;
        let focus = arcade_tools_overlay::focus::detect();
        Ok(focus
            .identity
            .as_deref()
            .and_then(|identity| index.match_app(identity, focus.kind))
            .and_then(|position| index.apps.get(position))
            .map(|app| app.id.clone()))
    })
    .await
    .map_err(|error| Error::new("worker", error.to_string()))?
}

#[tauri::command]
pub async fn shortcut_labels() -> Result<BTreeMap<String, String>> {
    tauri::async_runtime::spawn_blocking(|| read_labels(&labels_file()?))
        .await
        .map_err(|error| Error::new("worker", error.to_string()))?
}

#[tauri::command]
pub async fn set_shortcut_label(key: String, label: Option<String>) -> Result<()> {
    tauri::async_runtime::spawn_blocking(move || {
        validate_label_key(&key)?;
        let path = labels_file()?;
        let mut labels = read_labels(&path)?;
        match label.map(|value| value.trim().to_owned()) {
            Some(value) if !value.is_empty() => {
                if value.chars().count() > 120 {
                    return Err(Error::new(
                        "unsupported_input",
                        "Shortcut labels must be 120 characters or fewer.",
                    ));
                }
                labels.insert(key, value);
            }
            _ => {
                labels.remove(&key);
            }
        }
        let bytes = serde_json::to_vec_pretty(&labels)?;
        arcade_link::paths::write_atomic(&path, &bytes, true)?;
        Ok(())
    })
    .await
    .map_err(|error| Error::new("worker", error.to_string()))?
}

fn stop_active_recording() {
    RECORDING_GEN.fetch_add(1, Ordering::SeqCst);
    if let Some((_, slot)) = RECORDING.lock().unwrap_or_else(|e| e.into_inner()).take() {
        slot.lock().unwrap_or_else(|e| e.into_inner()).take();
    }
}

/// Starts native low-level chord recording on Windows (sees Win+, Print and held chords).
/// Returns false on platforms where browser keydown handles recording.
#[tauri::command]
pub fn start_shortcut_recording(app: tauri::AppHandle) -> bool {
    stop_active_recording();
    // The previous recording's hook may still be letting go: retry briefly.
    let mut recording = None;
    for _ in 0..20 {
        recording = hotkeys::record();
        if recording.is_some() || !cfg!(windows) {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    let Some(recording) = recording else {
        return false;
    };
    let generation = RECORDING_GEN.load(Ordering::SeqCst);
    let slot = Arc::new(Mutex::new(Some(recording)));
    *RECORDING.lock().unwrap_or_else(|e| e.into_inner()) = Some((generation, slot.clone()));
    std::thread::Builder::new()
        .name("tools-shortcut-record-watch".into())
        .spawn(move || loop {
            if RECORDING_GEN.load(Ordering::SeqCst) != generation {
                slot.lock().unwrap_or_else(|e| e.into_inner()).take();
                break;
            }
            let event = {
                let guard = slot.lock().unwrap_or_else(|e| e.into_inner());
                let Some(rec) = guard.as_ref() else {
                    break;
                };
                rec.try_next()
            };
            if let Some(event) = event {
                let (payload, done) = match event {
                    RecordEvent::Held(mods) => (
                        RecordPayload {
                            kind: "held",
                            value: Some(mods),
                        },
                        false,
                    ),
                    RecordEvent::Chord(chord) => (
                        RecordPayload {
                            kind: "chord",
                            value: Some(chord),
                        },
                        true,
                    ),
                    RecordEvent::Invalid(why) => (
                        RecordPayload {
                            kind: "invalid",
                            value: Some(why),
                        },
                        false,
                    ),
                    RecordEvent::Cancel => (
                        RecordPayload {
                            kind: "cancel",
                            value: None,
                        },
                        true,
                    ),
                    RecordEvent::Clear => (
                        RecordPayload {
                            kind: "clear",
                            value: None,
                        },
                        true,
                    ),
                };
                let _ = app.emit("shortcut-record", payload);
                if done {
                    slot.lock().unwrap_or_else(|e| e.into_inner()).take();
                    let mut active = RECORDING.lock().unwrap_or_else(|e| e.into_inner());
                    if active.as_ref().is_some_and(|(g, _)| *g == generation) {
                        active.take();
                    }
                    break;
                }
            } else {
                std::thread::sleep(Duration::from_millis(15));
            }
        })
        .ok();
    true
}

/// Stops any active native chord recording and restores raw keyboard input.
#[tauri::command]
pub fn stop_shortcut_recording() {
    stop_active_recording();
}

/// Checks a candidate shortcut against Arcade apps (via Link's registry), the OS system
/// sheet + live hotkey probe (Windows), and active window-manager binds (Linux).
#[tauri::command]
pub async fn check_shortcut_conflict(
    app: tauri::AppHandle,
    target_app: String,
    target_shortcut: String,
    accelerator: String,
) -> Result<Option<ShortcutConflictInfo>> {
    tauri::async_runtime::spawn_blocking(move || {
        if accelerator.trim().is_empty() {
            return Ok(None);
        }
        let manager = crate::desktop::manager(&app)?;
        let registry = Registry::load(&manager.paths.link);
        let mut own = Vec::new();
        if target_app == ids::TOOLS {
            if let Ok(tray) = crate::tray::service(&app) {
                let prefs = tray.preferences();
                if prefs.shortcuts_enabled && !prefs.shortcut.trim().is_empty() {
                    own.push(prefs.shortcut);
                }
            }
        } else if let Some(manifest) = registry.get(&target_app) {
            for shortcut in &manifest.shortcuts {
                if shortcut.id == target_shortcut && !shortcut.accelerator.is_empty() {
                    own.push(shortcut.accelerator.clone());
                }
            }
        }
        let own_refs: Vec<&str> = own.iter().map(String::as_str).collect();
        // Check another shortcut within the same target app first.
        if let Some(manifest) = registry.get(&target_app) {
            for other in &manifest.shortcuts {
                if other.id != target_shortcut
                    && !other.accelerator.is_empty()
                    && arcade_link::accelerator::conflicts(&other.accelerator, &accelerator)
                        .unwrap_or(false)
                {
                    let shown =
                        arcade_link::accelerator::display(&accelerator, hotkeys::platform())
                            .unwrap_or_else(|_| accelerator.clone());
                    let short = manifest
                        .name
                        .strip_prefix("Arcade ")
                        .unwrap_or(&manifest.name);
                    return Ok(Some(ShortcutConflictInfo {
                        kind: "arcade",
                        message: format!("{} already uses {shown}.", manifest.name),
                        can_overwrite: true,
                        overwrite_label: format!("Take it from {short}"),
                        owner_app: Some(manifest.id.clone()),
                        owner_shortcut: Some(other.id.clone()),
                    }));
                }
            }
        }
        if let Some(conflict) =
            hotkeys::check(Some(&registry), &target_app, &accelerator, &own_refs)
        {
            let can_overwrite = conflict.can_overwrite();
            let overwrite_label = conflict.overwrite_label();
            let (kind, owner_app, owner_shortcut) = match &conflict.kind {
                ConflictKind::Arcade {
                    app_id,
                    shortcut_id,
                    ..
                } => ("arcade", Some(app_id.clone()), Some(shortcut_id.clone())),
                ConflictKind::System { .. } => ("system", None, None),
                ConflictKind::Held => ("held", None, None),
            };
            return Ok(Some(ShortcutConflictInfo {
                kind,
                message: conflict.message,
                can_overwrite,
                overwrite_label,
                owner_app,
                owner_shortcut,
            }));
        }
        // Check active Linux window-manager binds from the shortcut index.
        if let Some(index) = read_index()? {
            if let Ok(normalized) = arcade_link::accelerator::normalize(&accelerator) {
                for group in index["wm"]["groups"].as_array().into_iter().flatten() {
                    for shortcut in group["shortcuts"].as_array().into_iter().flatten() {
                        if shortcut["state"] == "configuredOnly" {
                            continue;
                        }
                        if target_app == ids::TOOLS && shortcut["label"] == "Arcade Tools shortcuts"
                        {
                            continue;
                        }
                        if shortcut["chord"].as_str().is_some_and(|key| {
                            arcade_link::accelerator::conflicts(&normalized, key).unwrap_or(false)
                        }) {
                            let label = shortcut["label"].as_str().unwrap_or("system binding");
                            let wm = index["wm"]["name"].as_str().unwrap_or("your desktop");
                            return Ok(Some(ShortcutConflictInfo {
                                kind: "wm",
                                message: format!("Used by {wm}: {label}."),
                                can_overwrite: true,
                                overwrite_label: "Use anyway".into(),
                                owner_app: None,
                                owner_shortcut: None,
                            }));
                        }
                    }
                }
            }
        }
        Ok(None)
    })
    .await
    .map_err(|e| Error::new("worker", e.to_string()))?
}

pub(crate) fn release_owner(
    app: &tauri::AppHandle,
    owner_app: &str,
    owner_shortcut: &str,
) -> Result<()> {
    if owner_app == ids::TOOLS {
        let tray = crate::tray::service(app)?;
        let mut prefs = tray.preferences();
        prefs.shortcuts_enabled = false;
        tray.apply_preferences(prefs)?;
        return Ok(());
    }
    let manager = crate::desktop::manager(app)?;
    if !hotkeys::release_from_peer(&manager.paths.link, &me(), owner_app, owner_shortcut) {
        let name = arcade_tools_core::apps::app_name(owner_app);
        return Err(Error::new(
            "conflict",
            format!(
                "Couldn't take this shortcut from {name}. Open {name} and change it there first."
            ),
        ));
    }
    Ok(())
}

#[tauri::command]
pub async fn set_app_shortcut(
    app: tauri::AppHandle,
    id: String,
    shortcut: String,
    accelerator: String,
    force: Option<bool>,
    take_from_app: Option<String>,
    take_from_shortcut: Option<String>,
) -> Result<arcade_link::app::ShortcutSetResult> {
    tauri::async_runtime::spawn_blocking(move || {
        if let (Some(owner_app), Some(owner_shortcut)) =
            (take_from_app.as_deref(), take_from_shortcut.as_deref())
        {
            release_owner(&app, owner_app, owner_shortcut)?;
        }
        let manager = crate::desktop::manager(&app)?;
        let index = read_index()?
            .ok_or_else(|| Error::new("shortcuts_index", "Rebuild the shortcut index first."))?;
        let force = force.unwrap_or(false) || take_from_app.is_some();
        let result = arcade_tools_core::shortcut_control::set_with_options(
            &manager,
            &index,
            &id,
            &shortcut,
            &accelerator,
            force,
        )?;
        if let Some(service) = app.try_state::<std::sync::Arc<crate::index_service::IndexService>>()
        {
            service.changed();
        }
        Ok(result)
    })
    .await
    .map_err(|e| Error::new("worker", e.to_string()))?
}
