//! Tools 1.3's premium pieces in the window: the first-run tour's live confirmation, What's new, the macOS
//! Option+Command offer, the printable shortcut sheet and the system material. Each degrades to what Tools did
//! before when a peer, Link or the platform can't do it.
use super::{desktop, worker};
use arcade_link::client::{Client, ConnectionControl};
use arcade_link::registry::Registry;
use arcade_tools_core::manager::{me, LaunchMode};
use arcade_tools_core::suite::{self, FamilyChange};
use arcade_tools_core::{Error, Result};
use serde::Serialize;
use serde_json::json;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager as TauriManager};

/// The tour's one live subscription: which watch it is, and how to end it.
static WATCH: Mutex<Option<(u64, ConnectionControl)>> = Mutex::new(None);
static WATCHES: AtomicU64 = AtomicU64::new(0);

/// How long the tour waits for a resident app it started to answer on Link.
const WATCH_START: Duration = Duration::from_secs(4);

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TourWatch {
    /// Tools listens for the app's `shortcut.used`; false means the step falls back to Try it and "It worked".
    live: bool,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct ShortcutPressed {
    app: String,
    shortcut: String,
}

fn stop_watch() {
    if let Some((_, control)) = WATCH.lock().unwrap_or_else(|e| e.into_inner()).take() {
        control.close();
    }
}

/// Listens for `app`'s own `shortcut.used` with `shortcut` while the tour shows its step, and emits
/// `tour-shortcut` once it comes. Starts a resident app in the background first (its shortcut needs it running).
/// Not live when Link is off, the app is older (no `shortcut.used` in its manifest), runs on demand and isn't
/// running, or doesn't answer: the step then offers Try it and "It worked" instead.
#[tauri::command]
pub async fn tour_watch(app: AppHandle, id: String, shortcut: String) -> Result<TourWatch> {
    arcade_tools_core::paths::app_id(&id)?;
    stop_watch();
    let generation = WATCHES.fetch_add(1, Ordering::SeqCst) + 1;
    worker(move || {
        let state = desktop(&app);
        let manager = state.manager()?;
        if !state.link_enabled.load(Ordering::SeqCst) {
            return Ok(TourWatch { live: false });
        }
        let registry = Registry::load(&manager.paths.link);
        let Some(document) = registry.document(&id) else {
            return Ok(TourWatch { live: false });
        };
        if !document.manifest.settings.link_enabled || !suite::announces_shortcut_used(&document) {
            return Ok(TourWatch { live: false });
        }
        let mut client = match Client::connect(&manager.paths.link, &id, &me()) {
            Ok(client) => client,
            Err(_) if !arcade_tools_core::apps::on_demand(&id) => {
                if manager.launch(&id, LaunchMode::Background).is_err() {
                    return Ok(TourWatch { live: false });
                }
                let deadline = Instant::now() + WATCH_START;
                loop {
                    if let Ok(client) = Client::connect_with(
                        &manager.paths.link,
                        &id,
                        &me(),
                        Duration::from_millis(250),
                    ) {
                        break client;
                    }
                    if Instant::now() >= deadline || WATCHES.load(Ordering::SeqCst) != generation
                    {
                        return Ok(TourWatch { live: false });
                    }
                    std::thread::sleep(Duration::from_millis(60));
                }
            }
            Err(_) => return Ok(TourWatch { live: false }),
        };
        if client.subscribe(&["app.event"]).is_err() {
            return Ok(TourWatch { live: false });
        }
        {
            let mut slot = WATCH.lock().unwrap_or_else(|e| e.into_inner());
            // A newer step began while this one connected: it owns the watch.
            if WATCHES.load(Ordering::SeqCst) != generation {
                return Ok(TourWatch { live: false });
            }
            if let Some((_, old)) = slot.replace((generation, client.connection_control())) {
                old.close();
            }
        }
        std::thread::spawn(move || {
            loop {
                let Ok(message) = client.next_notification(None) else {
                    break;
                };
                if let Some(pressed) =
                    suite::shortcut_used(message.method.as_deref(), message.params(), &id)
                {
                    if pressed == shortcut {
                        let _ = app.emit(
                            "tour-shortcut",
                            ShortcutPressed {
                                app: id.clone(),
                                shortcut: pressed,
                            },
                        );
                        break;
                    }
                }
            }
            let mut slot = WATCH.lock().unwrap_or_else(|e| e.into_inner());
            if slot.as_ref().is_some_and(|(owner, _)| *owner == generation) {
                slot.take();
            }
        });
        Ok(TourWatch { live: true })
    })
    .await
}

/// Ends the tour's subscription (the step changed, or the tour closed).
#[tauri::command]
pub fn tour_stop() {
    WATCHES.fetch_add(1, Ordering::SeqCst);
    stop_watch();
}

/// Saves the tour's progress so it resumes from Help.
#[tauri::command]
pub async fn set_tour(app: AppHandle, done: Vec<String>, finished: bool) -> Result<()> {
    worker(move || desktop(&app).manager()?.set_tour(done, finished)).await
}

/// The What's new card for this minor release was read or dismissed.
#[tauri::command]
pub async fn whats_new_seen(app: AppHandle) -> Result<()> {
    worker(move || {
        desktop(&app)
            .manager()?
            .set_whats_new_seen(&suite::current_minor())
    })
    .await
}

fn shortcut_index() -> Result<serde_json::Value> {
    crate::shortcuts::read_index()?
        .ok_or_else(|| Error::new("shortcuts_index", "Rebuild the shortcut index first."))
}

/// The Option+Command set for the current shortcuts; empty except on macOS.
#[tauri::command]
pub async fn mac_shortcut_plan() -> Result<Vec<FamilyChange>> {
    worker(move || {
        if !cfg!(target_os = "macos") {
            return Ok(vec![]);
        }
        Ok(suite::option_command_plan(&shortcut_index()?))
    })
    .await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FamilyResult {
    applied: usize,
    /// Apps that kept their shortcut, with why.
    failed: Vec<String>,
}

/// Applies the Option+Command set through each app (`app.shortcuts.set`) and remembers what each had, for Revert.
#[tauri::command]
pub async fn apply_mac_shortcuts(app: AppHandle) -> Result<FamilyResult> {
    worker(move || {
        if !cfg!(target_os = "macos") {
            return Err(Error::new("unsupported", "Only for macOS."));
        }
        let manager = desktop(&app).manager()?;
        let index = shortcut_index()?;
        let mut previous = manager.preferences()?.mac_shortcuts.previous;
        let mut failed = Vec::new();
        let mut applied = 0;
        for change in suite::option_command_plan(&index) {
            match arcade_tools_core::shortcut_control::set(
                &manager,
                &index,
                &change.app,
                &change.shortcut,
                &change.to,
            ) {
                Ok(_) => {
                    applied += 1;
                    previous
                        .entry(format!("{}/{}", change.app, change.shortcut))
                        .or_insert(change.from);
                }
                Err(error) => failed.push(format!("{}: {}", change.name, error.message)),
            }
        }
        manager.set_mac_shortcuts(previous)?;
        index_changed(&app);
        Ok(FamilyResult { applied, failed })
    })
    .await
}

/// Puts back the shortcuts the Option+Command offer changed.
#[tauri::command]
pub async fn revert_mac_shortcuts(app: AppHandle) -> Result<FamilyResult> {
    worker(move || {
        let manager = desktop(&app).manager()?;
        let index = shortcut_index()?;
        let mut kept = BTreeMap::new();
        let mut failed = Vec::new();
        let mut applied = 0;
        for (key, accelerator) in manager.preferences()?.mac_shortcuts.previous {
            let Some((id, shortcut)) = key.split_once('/') else {
                continue;
            };
            match arcade_tools_core::shortcut_control::set(
                &manager,
                &index,
                id,
                shortcut,
                &accelerator,
            ) {
                Ok(_) => applied += 1,
                Err(error) => {
                    failed.push(format!(
                        "{}: {}",
                        arcade_tools_core::apps::app_name(id),
                        error.message
                    ));
                    kept.insert(key, accelerator);
                }
            }
        }
        manager.set_mac_shortcuts(kept)?;
        index_changed(&app);
        Ok(FamilyResult { applied, failed })
    })
    .await
}

/// "Not now" on the offer: it isn't asked again.
#[tauri::command]
pub async fn decline_mac_shortcuts(app: AppHandle) -> Result<()> {
    worker(move || {
        let manager = desktop(&app).manager()?;
        let previous = manager.preferences()?.mac_shortcuts.previous;
        manager.set_mac_shortcuts(previous)
    })
    .await
}

fn index_changed(app: &AppHandle) {
    if let Some(service) =
        app.try_state::<std::sync::Arc<crate::index_service::IndexService>>()
    {
        service.changed();
    }
}

/// Opens the system print dialog for the page (the shortcut sheet; Save as PDF is in it). WKWebView ignores
/// `window.print()`, so the window prints through Tauri on every platform.
#[tauri::command]
pub fn print_page(app: AppHandle) -> Result<()> {
    let window = app
        .get_webview_window("main")
        .ok_or_else(|| Error::new("print", "The window is closed."))?;
    window
        .print()
        .map_err(|error| Error::new("print", error.to_string()))
}

/// The system material behind the window, if this platform has one Tools uses: Mica on Windows 11, the sidebar
/// vibrancy on macOS. Linux and older Windows keep the opaque window (STANDARD §7), and the page paints its
/// opaque background unless this answers.
pub(crate) fn material() -> Option<&'static str> {
    #[cfg(windows)]
    {
        windows_11().then_some("mica")
    }
    #[cfg(target_os = "macos")]
    {
        Some("vibrancy")
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        None
    }
}

/// Windows 11 is build 22000 or later; Mica needs it (older builds keep the opaque window).
#[cfg(windows)]
pub(crate) fn windows_11() -> bool {
    use windows_sys::Win32::System::Registry::{RegGetValueW, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ};
    let key: Vec<u16> = "SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion\0"
        .encode_utf16()
        .collect();
    let name: Vec<u16> = "CurrentBuildNumber\0".encode_utf16().collect();
    let mut buffer = [0u16; 32];
    let mut size = std::mem::size_of_val(&buffer) as u32;
    // SAFETY: both names are NUL-terminated; the buffer and its size in bytes describe the same array.
    let status = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            key.as_ptr(),
            name.as_ptr(),
            RRF_RT_REG_SZ,
            std::ptr::null_mut(),
            buffer.as_mut_ptr().cast(),
            &mut size,
        )
    };
    if status != 0 {
        return false;
    }
    let chars = (size as usize / 2).min(buffer.len());
    String::from_utf16_lossy(&buffer[..chars])
        .trim_end_matches('\0')
        .trim()
        .parse::<u32>()
        .is_ok_and(|build| build >= 22000)
}

/// Applies the material to a new window, matching the page's theme (`dark`) where the system material has one.
pub(crate) fn apply_material(window: &tauri::WebviewWindow, dark: Option<bool>) {
    #[cfg(any(windows, target_os = "macos"))]
    {
        use tauri::window::{Effect, EffectState, EffectsBuilder};
        if material().is_none() {
            return;
        }
        let effect = if cfg!(windows) {
            match dark {
                Some(true) => Effect::MicaDark,
                Some(false) => Effect::MicaLight,
                None => Effect::Mica,
            }
        } else {
            Effect::Sidebar
        };
        let _ = window.set_effects(
            EffectsBuilder::new()
                .effect(effect)
                .state(EffectState::FollowsWindowActiveState)
                .build(),
        );
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    let _ = (window, dark);
}

/// The page asks which material is behind it (`null` paints opaque, as before), and passes its theme so the
/// material's light or dark variant matches Tools' own theme, not only the system's.
#[tauri::command]
pub fn window_material(app: AppHandle, dark: Option<bool>) -> Option<&'static str> {
    let material = material()?;
    if let Some(window) = app.get_webview_window("main") {
        apply_material(&window, dark);
    }
    Some(material)
}

#[cfg(test)]
mod tests {
    #[test]
    fn linux_keeps_the_opaque_window() {
        #[cfg(target_os = "linux")]
        assert_eq!(super::material(), None);
    }
}

#[allow(dead_code)]
fn _json_is_used() -> serde_json::Value {
    json!({})
}
