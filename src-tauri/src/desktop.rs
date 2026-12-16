#[path = "hub.rs"]
mod hub;
#[path = "maintenance.rs"]
mod maintenance;
#[path = "suite_commands.rs"]
mod suite_commands;
use crate::tray::hosting::Presence;
use crate::{hotkey, index_service, resident, tray};
use arcade_link::client::Client;
use arcade_link::manifest::ids;
use arcade_link::registry::{Registry, SharedRegistry};
use arcade_link::server::{Handler, InvokeContext, Reply};
use arcade_link::wire::{InvokeRequest, InvokeResult};
use arcade_link::LinkError;
use arcade_tools_core::catalog::Bundle;
use arcade_tools_core::catalog::Catalog;
use arcade_tools_core::docs::{DocSource, DocsResolver, SearchHit, SearchIndex};
use arcade_tools_core::engines::EngineCatalog;
use arcade_tools_core::engines::EngineUse;
use arcade_tools_core::manager::{
    AppView, CheckView, LaunchMode, Manager, Operation, Preferences, Request,
};
use arcade_tools_core::paths::Paths;
use arcade_tools_core::release::{Channel, Os};
use arcade_tools_core::source::Source;
use arcade_tools_core::updates::UpdateState;
use arcade_tools_core::{link, Error, Result};
use serde::Serialize;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager as TauriManager, State};

struct Desktop {
    manager: OnceLock<Arc<Manager>>,
    /// Tools' sound player (Link SPEC §8.8), made with the manager.
    sounds: OnceLock<arcade_link::sound::Sounds>,
    presence: Mutex<Option<Presence>>,
    registry: Mutex<Option<SharedRegistry>>,
    init: Mutex<()>,
    active: AtomicBool,
    cancellable: AtomicBool,
    cancel: AtomicBool,
    background: AtomicBool,
    link_enabled: AtomicBool,
    last_used: AtomicU64,
    selected: Mutex<Option<String>>,
    resident: Mutex<resident::Resident>,
    restarting: AtomicBool,
    /// Set, under the `presence` lock, when a quit has taken the presence. A presence started after that is
    /// dropped at once instead of stored, so its endpoint is withdrawn (a quit during start-up left it behind).
    quitting: AtomicBool,
    docs_index: Mutex<Option<Arc<SearchIndex>>>,
    metrics: Mutex<arcade_tools_core::dashboard::Metrics>,
    update_wake: Mutex<Option<std::sync::mpsc::Sender<()>>>,
    update_running: AtomicBool,
    /// A new window stays hidden until its page has drawn real content, so
    /// opening Tools never flashes an empty window.
    reveal_pending: AtomicBool,
    /// The open-window trimmer (OPEN1) is running.
    trimming: AtomicBool,
    /// When the window was last asked to show, until the page reports its first painted frame (PERF-3).
    show_requested: Mutex<Option<std::time::Instant>>,
    /// Request to first painted frame for the recent shows, for `app.status`'s `firstFrameMs`.
    first_frame: Mutex<arcade_tools_core::suite::FirstFrameStats>,
    #[cfg(debug_assertions)]
    audit: Mutex<()>,
}
impl Desktop {
    fn new(background: bool) -> Self {
        Self {
            manager: OnceLock::new(),
            sounds: OnceLock::new(),
            presence: Mutex::new(None),
            registry: Mutex::new(None),
            init: Mutex::new(()),
            active: AtomicBool::new(false),
            cancellable: AtomicBool::new(false),
            cancel: AtomicBool::new(false),
            background: AtomicBool::new(background),
            link_enabled: AtomicBool::new(true),
            // Starting in the background (at login) is not use: 0 lets the first update check auto-update Tools,
            // which "used within the last 10 minutes" otherwise put off until the next check, 6 hours later.
            last_used: AtomicU64::new(if background {
                0
            } else {
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_secs()
            }),
            selected: Mutex::new(None),
            resident: Mutex::new(resident::Resident::new(background)),
            restarting: AtomicBool::new(false),
            quitting: AtomicBool::new(false),
            docs_index: Mutex::new(None),
            metrics: Mutex::new(Default::default()),
            update_wake: Mutex::new(None),
            update_running: AtomicBool::new(false),
            reveal_pending: AtomicBool::new(false),
            trimming: AtomicBool::new(false),
            show_requested: Mutex::new(None),
            first_frame: Mutex::new(Default::default()),
            #[cfg(debug_assertions)]
            audit: Mutex::new(()),
        }
    }
    fn manager(&self) -> Result<Arc<Manager>> {
        self.manager
            .get()
            .cloned()
            .ok_or_else(|| Error::new("initializing", "Arcade Tools is starting."))
    }
    /// Plays a Tools event (`tools.*`); silent until the manager is ready.
    fn play(&self, event: &str) {
        if let Some(sounds) = self.sounds.get() {
            sounds.play(event);
        }
    }
    /// The sound for an operation the user started, and the Windows Sound panel
    /// entries of an app that is gone.
    fn operation_sound(&self, request: &Request, result: &Result<String>) {
        if let Some(event) = arcade_tools_core::sounds::operation_event(request.operation, result) {
            self.play(event);
        }
        if request.operation == Operation::Uninstall && result.is_ok() {
            let _ = arcade_link::sound::unregister(&request.id);
        }
    }
}
pub(crate) fn manager(app: &AppHandle) -> Result<Arc<Manager>> {
    desktop(app).manager()
}
fn desktop(app: &AppHandle) -> Arc<Desktop> {
    app.state::<Arc<Desktop>>().inner().clone()
}
#[cfg(target_os = "linux")]
fn release_webview_ipc_on_destroy(window: &tauri::WebviewWindow) -> tauri::Result<()> {
    use gtk::glib::{gobject_ffi, subclass::SignalId, translate::IntoGlib};
    use gtk::prelude::{ObjectExt, ObjectType, WidgetExt};
    use webkit2gtk::WebViewExt;

    window.with_webview(|native| {
        native.inner().connect_destroy(|webview| {
            let Some(manager) = webview.user_content_manager() else {
                return;
            };
            let Some(signal) = SignalId::lookup("script-message-received", manager.type_()) else {
                return;
            };
            // Wry's IPC signal closure owns a strong WebView reference, while
            // that view owns this manager. Break the cycle only on destruction.
            // Each Wry view has its own manager, even when contexts are shared.
            // SAFETY: manager stays strongly owned here on the GTK thread. The
            // signal id belongs to its type; only handlers of that signal on
            // this retiring manager are disconnected. Individual lookup works
            // on older GLib versions where disconnect_matched lacks ID support.
            unsafe {
                let instance = manager.as_ptr().cast();
                loop {
                    let handler = gobject_ffi::g_signal_handler_find(
                        instance,
                        gobject_ffi::G_SIGNAL_MATCH_ID,
                        signal.into_glib(),
                        0,
                        std::ptr::null_mut(),
                        std::ptr::null_mut(),
                        std::ptr::null_mut(),
                    );
                    if handler == 0 {
                        break;
                    }
                    gobject_ffi::g_signal_handler_disconnect(instance, handler);
                }
            }
        });
    })?;
    Ok(())
}

fn show(app: &AppHandle, state: &Desktop) {
    state.background.store(false, Ordering::SeqCst);
    state.last_used.store(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs(),
        Ordering::SeqCst,
    );
    let opened = state
        .resident
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .open();
    // A request while the window is already on screen only raises it: no frame to time. Asked before taking the
    // lock: `is_visible` waits for the main thread, which `window_painted` may hold on that lock.
    let visible = opened == resident::Open::ShowWindow
        && app
            .get_webview_window("main")
            .is_some_and(|window| window.is_visible().unwrap_or(false));
    if !visible {
        state
            .show_requested
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get_or_insert_with(std::time::Instant::now);
    }
    let app = app.clone();
    let handle = app.clone();
    let _ = handle.run_on_main_thread(move || {
        if let Some(window) = app.get_webview_window("main") {
            // Warm (closed within the grace) or already open: the page is drawn, so it shows at once.
            reveal(&window);
            return;
        }
        let window = app.config().app.windows.first().and_then(|config| {
            let builder = tauri::WebviewWindowBuilder::from_config(&app, config).ok()?;
            // Webview storage lives in arcade/tools/webview (Linux, Windows);
            // macOS keeps WebKit's per-bundle folders.
            let builder = match Paths::discover() {
                Ok(paths) => builder.data_directory(paths.webview()),
                Err(_) => builder,
            };
            // Windows 11: a transparent webview lets Mica show behind the sidebar; the page keeps its opaque
            // background until `window_material` answers, so nothing shows through before then.
            #[cfg(windows)]
            let builder = if suite_commands::windows_11() {
                builder.transparent(true)
            } else {
                builder
            };
            builder.build().ok().inspect(|window| {
                #[cfg(target_os = "linux")]
                if let Err(error) = release_webview_ipc_on_destroy(window) {
                    eprintln!("Could not attach WebView cleanup: {error}");
                }
                #[cfg(target_os = "linux")]
                let _ = window.with_webview(|webview| {
                    use webkit2gtk::{SettingsExt, WebViewExt};
                    if let Some(settings) = webview.inner().settings() {
                        // No retained page cache after the window closes.
                        // The acceleration policy stays WebKit's default:
                        // forcing "Never" after the view exists crashed
                        // the web process on X servers without DRI3 (VNC,
                        // xrdp, VMs, Xvfb) and left the window blank.
                        settings.set_enable_page_cache(false);
                    }
                });
                #[cfg(windows)]
                fit_to_work_area(window);
                #[cfg(not(any(target_os = "linux", windows)))]
                let _ = window;
            })
        });
        if window.is_some() {
            // Shown by window_ready once the page has drawn; the timer only
            // covers a page that never reports in.
            desktop(&app).reveal_pending.store(true, Ordering::SeqCst);
            let app = app.clone();
            std::thread::spawn(move || {
                std::thread::sleep(REVEAL_FALLBACK);
                reveal_pending_window(&app);
            });
        }
    });
}

/// The longest a new window waits for its page before it is shown anyway.
const REVEAL_FALLBACK: Duration = Duration::from_millis(1500);

#[cfg(windows)]
fn fit_to_work_area(window: &tauri::WebviewWindow) {
    let Ok(Some(monitor)) = window
        .current_monitor()
        .or_else(|_| window.primary_monitor())
    else {
        return;
    };
    let work = monitor.work_area();
    let Ok(outer) = window.outer_size() else {
        return;
    };
    let Ok(inner) = window.inner_size() else {
        return;
    };
    let frame_w = outer.width.saturating_sub(inner.width);
    let frame_h = outer.height.saturating_sub(inner.height);
    let margin = 24u32;
    let max_outer_w = work.size.width.saturating_sub(margin);
    let max_outer_h = work.size.height.saturating_sub(margin);
    let target_outer_w = outer.width.min(max_outer_w);
    let target_outer_h = outer.height.min(max_outer_h);
    if target_outer_w < outer.width || target_outer_h < outer.height {
        let scale = monitor.scale_factor();
        let min_inner_w = (640.0 * scale).round() as u32;
        let min_inner_h = (540.0 * scale).round() as u32;
        let new_inner_w = target_outer_w.saturating_sub(frame_w).max(min_inner_w);
        let new_inner_h = target_outer_h.saturating_sub(frame_h).max(min_inner_h);
        let _ = window.set_size(tauri::PhysicalSize::new(new_inner_w, new_inner_h));
    }
    let final_outer = window.outer_size().unwrap_or(outer);
    let x = work.position.x + ((work.size.width.saturating_sub(final_outer.width)) / 2) as i32;
    let y = work.position.y + ((work.size.height.saturating_sub(final_outer.height)) / 2) as i32;
    let _ = window.set_position(tauri::PhysicalPosition::new(x, y));
}

fn reveal(window: &tauri::WebviewWindow) {
    let _ = window.show();
    let _ = window.unminimize();
    let _ = window.set_focus();
    // The page answers with `window_painted` on its next animation frame, which closes the first-frame sample.
    let _ = window.emit("window-shown", ());
}

fn reveal_pending_window(app: &AppHandle) {
    if !desktop(app).reveal_pending.swap(false, Ordering::SeqCst) {
        return;
    }
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        if let Some(window) = handle.get_webview_window("main") {
            reveal(&window);
        }
    });
}

/// The page has drawn its first real content.
#[tauri::command]
fn window_ready(app: AppHandle) {
    reveal_pending_window(&app);
    trim_while_open(app);
}

/// The page painted a frame after the window was shown: the end of a first-frame sample (PERF-3).
#[tauri::command]
fn window_painted(app: AppHandle) {
    let state = desktop(&app);
    let started = state
        .show_requested
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .take();
    if let Some(started) = started {
        let ms = u32::try_from(started.elapsed().as_millis()).unwrap_or(u32::MAX);
        state
            .first_frame
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .record(ms);
        audit(&app, json!({"event": "first-frame", "ms": ms}));
    }
}

/// Tells `app.event` subscribers that something happened in Tools (its shortcut fired); nothing when Link is off.
pub(crate) fn publish_event(app: &AppHandle, event: &str, data: Value) {
    if let Some(presence) = desktop(app)
        .presence
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .as_ref()
    {
        presence.publish_event(event, data);
    }
}

/// OPEN1 (AUDIT/memory.md): while the window is open, this process gives freed heap and cold code pages back 2 s
/// after the page is ready and every 20 s after. Code refaults from the page cache in microseconds; WebKit's own
/// helper processes do the same through `libarcade-trim.so` (see `main.rs`).
fn trim_while_open(app: AppHandle) {
    if desktop(&app).trimming.swap(true, Ordering::SeqCst) {
        return;
    }
    std::thread::spawn(move || {
        std::thread::sleep(OPEN_TRIM_FIRST);
        while app.get_webview_window("main").is_some() {
            arcade_link::runtime::trim();
            std::thread::sleep(OPEN_TRIM_EVERY);
        }
        desktop(&app).trimming.store(false, Ordering::SeqCst);
    });
}
const OPEN_TRIM_FIRST: std::time::Duration = std::time::Duration::from_secs(2);
const OPEN_TRIM_EVERY: std::time::Duration = std::time::Duration::from_secs(20);

/// Start a successor that waits for this process, then quit. Apps keep their
/// tray icons hidden through Link's restart grace, so the tray doesn't flicker.
fn restart_process(app: &AppHandle, background: bool) -> std::io::Result<()> {
    let mut args = vec!["--wait-for-process".into(), std::process::id().to_string()];
    if background {
        args.push("--background".into());
    }
    announce_restarting(app);
    if let Err(error) =
        arcade_link::client::spawn_detached(&arcade_link::manifest::current_executable(), &args)
    {
        desktop(app).restarting.store(false, Ordering::SeqCst);
        return Err(error);
    }
    request_quit(app);
    Ok(())
}

// Closing the window releases GUI resources in place. Only an explicit
// restart or the update flow may replace the resident process.
/// W1 + W3b (AUDIT/memory.md): once no window is left, end WebKit's network process (WebKit starts a new one with
/// the next window), return freed heap and code pages, and let the kernel page out the idle heap (free unless memory
/// is short). After a close the wait lets GTK/WebKit finish deferred destruction and the network process flush
/// localStorage (the onboarding flag); after startup it runs once the manager is ready. No periodic idle timer.
fn reclaim_resident_memory(app: AppHandle, after: std::time::Duration) {
    std::thread::spawn(move || {
        std::thread::sleep(after);
        if app.webview_windows().is_empty() {
            arcade_link::runtime::release_webkit();
            arcade_link::runtime::page_out_hidden();
        }
    });
}
const RELEASE_AFTER_CLOSE: std::time::Duration = std::time::Duration::from_secs(3);
const RELEASE_AFTER_STARTUP: std::time::Duration = std::time::Duration::from_secs(15);

/// W0 after background work (a scheduled update check): give back what it faulted in while no window is open.
pub(crate) fn trim_if_hidden(app: &AppHandle) {
    if app.webview_windows().is_empty() {
        arcade_link::runtime::trim();
    }
}
fn audit(app: &AppHandle, event: Value) {
    #[cfg(debug_assertions)]
    {
        use std::io::Write;
        let state = desktop(app);
        let _audit = state.audit.lock().unwrap_or_else(|e| e.into_inner());
        if let (Some(path), Ok(manager)) =
            (std::env::var_os("ARCADE_TOOLS_SMOKE_LOG"), state.manager())
        {
            let path = std::path::PathBuf::from(path);
            // The Link e2e runner places its report beside ARCADE_HOME, while
            // Paths::discover() roots Tools under ARCADE_HOME itself.
            let runner_root = std::env::var_os("ARCADE_E2E_ROOT")
                .map(std::path::PathBuf::from)
                .filter(|root| root.starts_with("/tmp"));
            let inside_isolated_root = path.starts_with(manager.paths.home.parent().unwrap());
            let inside_runner_root = runner_root.is_some_and(|root| path.starts_with(root));
            if manager.paths.isolated && (inside_isolated_root || inside_runner_root) {
                if let Ok(mut file) = std::fs::OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(path)
                {
                    let _ = writeln!(file, "{event}");
                }
            }
        }
    }
    #[cfg(not(debug_assertions))]
    let _ = (app, event);
}
struct LinkHandler {
    app: AppHandle,
    state: Arc<Desktop>,
}
impl Handler for LinkHandler {
    fn methods(&self) -> Vec<String> {
        vec![
            "app.settings".into(),
            "app.restart".into(),
            "app.shortcuts.set".into(),
        ]
    }
    fn shortcuts_set(
        &self,
        id: &str,
        accelerator: &str,
    ) -> std::result::Result<arcade_link::app::ShortcutSetResult, LinkError> {
        if id != "cheat-sheet" {
            return Err(LinkError::not_found(format!("unknown shortcut {id:?}")));
        }
        let service =
            tray::service(&self.app).map_err(|error| LinkError::unavailable(error.message))?;
        let mut prefs = service.preferences();
        let trimmed = accelerator.trim();
        if trimmed.is_empty() {
            prefs.shortcuts_enabled = false;
        } else {
            prefs.shortcuts_enabled = true;
            prefs.shortcut = trimmed.to_owned();
        }
        service.apply_preferences(prefs).map_err(|error| {
            LinkError::new(arcade_link::ErrorCode::UnsupportedInput, error.message)
        })?;
        service.request_index_refresh();
        let status = hotkey::status(&self.app);
        let via = match status.via {
            Some(arcade_tools_overlay::registration::Via::HyprlandRuntime) => {
                arcade_link::app::ShortcutVia::HyprlandRuntime
            }
            Some(arcade_tools_overlay::registration::Via::Manual) => {
                arcade_link::app::ShortcutVia::Manual
            }
            _ => arcade_link::app::ShortcutVia::Native,
        };
        Ok(arcade_link::app::ShortcutSetResult {
            applied: status.error.is_none(),
            via,
            hint: status.hint.or(status.error),
        })
    }
    fn restart_ready(&self, _: &str) -> std::result::Result<(), LinkError> {
        if self.state.active.load(Ordering::SeqCst) {
            Err(LinkError::busy())
        } else {
            Ok(())
        }
    }
    fn restart(&self, mode: &str) -> std::result::Result<(), LinkError> {
        self.restart_ready(mode)?;
        restart_process(
            &self.app,
            mode == "background"
                || mode == "normal" && self.state.background.load(Ordering::SeqCst),
        )?;
        Ok(())
    }
    fn settings(&self) -> std::result::Result<(), LinkError> {
        if let Ok(service) = tray::service(&self.app) {
            service.navigate("settings");
        }
        show(&self.app, &self.state);
        Ok(())
    }
    fn describe(&self) -> Vec<arcade_link::Action> {
        if self.state.link_enabled.load(Ordering::SeqCst) {
            link::actions()
        } else {
            vec![]
        }
    }
    fn invoke(
        &self,
        request: InvokeRequest,
        _: &InvokeContext,
    ) -> std::result::Result<Reply, LinkError> {
        if !self.state.link_enabled.load(Ordering::SeqCst) {
            return Err(LinkError::denied("disabled"));
        }
        let id = link::install_target(&request)?;
        if self.state.active.load(Ordering::SeqCst) {
            return Err(LinkError::busy());
        }
        *self
            .state
            .selected
            .lock()
            .unwrap_or_else(|e| e.into_inner()) = Some(id.clone());
        show(&self.app, &self.state);
        let _ = self.app.emit("install-request", &id);
        audit(&self.app, json!({"event":"handoff", "id":id}));
        Ok(Reply::Done(InvokeResult {
            message: Some("Review the installation in Arcade Tools.".into()),
            data: Some(json!({"app": id, "confirmationRequired": true})),
            ..Default::default()
        }))
    }
    fn status(&self) -> Value {
        let background = self.state.background.load(Ordering::SeqCst);
        let first_frame = self
            .state
            .first_frame
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .to_json();
        json!({"mode": if background { "background" } else { "foreground" }, "background": background, "busy": self.state.active.load(Ordering::SeqCst), "lastUsed": self.state.last_used.load(Ordering::SeqCst), "firstFrameMs": first_frame})
    }
    fn activate(&self) -> std::result::Result<(), LinkError> {
        show(&self.app, &self.state);
        Ok(())
    }
    fn quit(&self) -> std::result::Result<(), LinkError> {
        if self.state.active.load(Ordering::SeqCst) {
            return Err(LinkError::busy());
        }
        request_quit(&self.app);
        Ok(())
    }
}
async fn worker<T: Send + 'static>(work: impl FnOnce() -> Result<T> + Send + 'static) -> Result<T> {
    tauri::async_runtime::spawn_blocking(work)
        .await
        .map_err(|e| Error::new("worker", e.to_string()))?
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Bootstrap {
    apps: Vec<AppView>,
    preferences: Preferences,
    updates: UpdateState,
    selected: Option<String>,
    diagnostics: Vec<(String, String)>,
    testing: bool,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct CatalogPayload {
    catalog: Catalog,
    engines: EngineCatalog,
    /// Set when a refresh couldn't reach the catalog and kept the saved copy.
    #[serde(skip_serializing_if = "Option::is_none")]
    offline: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct LearnAppView {
    id: String,
    name: String,
    installed_version: Option<String>,
    docs_version: Option<String>,
    available: bool,
    source: Option<DocSource>,
    needs_fetch: bool,
    docs_url: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct EngineView {
    id: String,
    name: String,
    homepage: String,
    binaries: Vec<String>,
    version_args: Vec<String>,
    minimum_version: Option<String>,
    used_by: Vec<EngineUse>,
    status: Value,
    install_hint: Option<String>,
    link_download: bool,
    downloaded: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ConnectionActionView {
    id: String,
    title: String,
    verb: String,
    available: bool,
    reason: Option<String>,
    accepts: Vec<String>,
    produces: Vec<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ConnectionPeerView {
    id: String,
    name: String,
    version: String,
    link_enabled: bool,
    reachable: bool,
    busy: Option<bool>,
    protocols: Vec<u32>,
    actions: Vec<ConnectionActionView>,
    connected_apps: Value,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ConnectionsView {
    link_enabled: bool,
    peers: Vec<ConnectionPeerView>,
}

/// The bundled THIRD_PARTY_NOTICES.md (the repository's copy in debug builds run from the tree).
fn notices_path(app: &AppHandle) -> PathBuf {
    let bundled = app
        .path()
        .resource_dir()
        .map(|root| root.join("THIRD_PARTY_NOTICES.md"))
        .unwrap_or_else(|_| PathBuf::from("__arcade_notices_missing__"));
    #[cfg(debug_assertions)]
    if !bundled.exists() {
        return PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../THIRD_PARTY_NOTICES.md");
    }
    bundled
}

fn docs_resource_dir(app: &AppHandle) -> PathBuf {
    let root = app
        .path()
        .resource_dir()
        .map(|root| root.join("docs"))
        .unwrap_or_else(|_| PathBuf::from("__arcade_docs_snapshot_missing__"));
    #[cfg(debug_assertions)]
    if !root.join("manifest.json").exists() {
        return PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("resources/docs");
    }
    root
}

fn docs_url(repo: &str, path: &str) -> String {
    let path = path.trim_start_matches('/');
    let path = if path == "README.md" {
        "docs/user"
    } else {
        path
    };
    let route = if path.to_ascii_lowercase().ends_with(".md") {
        "blob"
    } else {
        "tree"
    };
    format!("https://github.com/{repo}/{route}/main/{path}")
}

fn build_docs_index(app: &AppHandle, manager: &Manager) -> Result<SearchIndex> {
    let catalog = manager.catalog()?;
    let versions = manager
        .list(false)?
        .into_iter()
        .map(|entry| (entry.id, entry.version))
        .collect::<std::collections::BTreeMap<_, _>>();
    let resolver = DocsResolver::new(manager.paths.clone(), docs_resource_dir(app));
    let mut locations = Vec::new();
    for entry in catalog
        .apps
        .iter()
        .chain(catalog.install_entry(ids::TOOLS).as_ref())
    {
        if let Some(location) = resolver.resolve(
            &entry.id,
            versions.get(&entry.id).and_then(Option::as_deref),
            None,
        )? {
            locations.push(location);
        }
    }
    if let Some(location) = resolver.resolve("arcade.ecosystem", None, None)? {
        locations.push(location);
    }
    SearchIndex::build(&locations)
}

fn cached_docs_index(
    app: &AppHandle,
    state: &Desktop,
    manager: &Manager,
) -> Result<Arc<SearchIndex>> {
    if let Some(index) = state
        .docs_index
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
    {
        return Ok(index);
    }
    let index = Arc::new(build_docs_index(app, manager)?);
    let mut cached = state.docs_index.lock().unwrap_or_else(|e| e.into_inner());
    Ok(cached.get_or_insert_with(|| index.clone()).clone())
}

#[tauri::command]
async fn initialize(app: AppHandle) -> Result<Bootstrap> {
    worker(move || {
        let state = desktop(&app);
        let manager = initialize_desktop(&app)?;
        if !state.background.load(Ordering::SeqCst) {
            show(&app, &state);
        }
        let selected = state
            .selected
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take();
        let diagnostics = state
            .presence
            .lock()
            .unwrap()
            .as_ref()
            .map(|p| p.diagnostics())
            .unwrap_or_default();
        Ok(Bootstrap {
            apps: manager.list(true)?,
            preferences: manager.preferences()?,
            updates: manager.update_state()?,
            selected,
            diagnostics,
            testing: cfg!(debug_assertions) && manager.paths.isolated,
        })
    })
    .await
}
fn initialize_desktop(app: &AppHandle) -> Result<Arc<Manager>> {
    let state = desktop(app);
    let _init = state.init.lock().unwrap_or_else(|e| e.into_inner());
    if state.manager.get().is_none() {
        let paths = Paths::discover()?;
        #[cfg(debug_assertions)]
        let mut paths = paths;
        #[cfg(debug_assertions)]
        let source = if let Ok(url) = std::env::var("ARCADE_TOOLS_TEST_SOURCE") {
            let root = paths
                .home
                .parent()
                .ok_or_else(|| Error::new("isolation", "Test HOME has no parent."))?;
            if !root.starts_with("/tmp")
                || ![
                    &paths.config,
                    &paths.data,
                    &paths.cache,
                    &paths.link.registry,
                ]
                .iter()
                .all(|p| p.starts_with(root))
            {
                return Err(Error::new(
                    "isolation",
                    "A test source requires HOME, XDG and ARCADE_HOME inside one /tmp test root.",
                ));
            }
            paths.isolated = true;
            Source::test_server(&url)?
        } else {
            Source::github()?
        };
        #[cfg(not(debug_assertions))]
        let source = Source::github()?;
        let manager = Arc::new(Manager::new(paths, source));
        #[cfg(target_os = "macos")]
        if let Err(error) = manager.cleanup_stale_bundles() {
            eprintln!("Stale bundle cleanup: {error}");
        }
        if let Err(error) = manager.cleanup_orphan_records() {
            eprintln!("Uninstalled app records: {error}");
        }
        if let Err(error) = manager.cleanup_interrupted() {
            eprintln!("Interrupted operation cleanup: {error}");
        }
        // Quiet updates (plan move 11): someone who starts with this Tools gets auto-update for idle apps and no
        // What's new card; existing preferences are left as they are. Test runs keep their own preferences.
        if !manager.paths.isolated {
            if let Err(error) = manager.seed_first_run() {
                eprintln!("First-run preferences: {error}");
            }
        }
        let prefs = manager.preferences()?;
        state
            .link_enabled
            .store(prefs.link_enabled, Ordering::SeqCst);
        state
            .manager
            .set(manager.clone())
            .map_err(|_| Error::new("initializing", "Initialization already finished."))?;
        let _ = state.sounds.set(arcade_link::sound::Sounds::start(
            ids::TOOLS,
            &manager.paths.link,
        ));
        // Lists Tools' sounds in the Windows Sound panel; nothing elsewhere.
        if let Err(error) =
            arcade_link::sound::register(ids::TOOLS, "Arcade Tools", &manager.paths.data)
        {
            eprintln!("Sound panel: {error}");
        }
        let resources = app.path().resource_dir().ok();
        let options = index_service::Options::discover(&manager.paths, resources.as_deref())?;
        let handle = app.clone();
        let index = index_service::IndexService::start(options, move |status| {
            let _ = handle.emit("shortcut-index-built", status);
        })?;
        app.manage(index.clone());
        let tools_handle = app.clone();
        let settings_handle = app.clone();
        let registry_handle = app.clone();
        let tray = tray::Service::start(
            app.clone(),
            manager.clone(),
            move |action| match action {
                tray::model::Action::OpenTools => show(&tools_handle, &desktop(&tools_handle)),
                tray::model::Action::Updates => {
                    if let Ok(tray) = tray::service(&tools_handle) {
                        tray.navigate("updates");
                    }
                    show(&tools_handle, &desktop(&tools_handle));
                }
                tray::model::Action::QuitTools => request_quit(&tools_handle),
                _ => {}
            },
            move |prefs| {
                let state = desktop(&settings_handle);
                {
                    let mut resident = state.resident.lock().unwrap_or_else(|e| e.into_inner());
                    resident.hosting = prefs.host_icons;
                    resident.shortcuts = prefs.shortcuts_enabled;
                }
                if let Some(presence) = state
                    .presence
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .as_mut()
                {
                    presence.update(state.link_enabled.load(Ordering::SeqCst), &prefs);
                };
                hotkey::configure(&settings_handle, &prefs);
            },
            move || {
                index.changed();
                let _ = registry_handle.emit("registry-changed", ());
            },
        )?;
        let tray_prefs = tray.preferences();
        {
            let mut resident = state.resident.lock().unwrap_or_else(|e| e.into_inner());
            resident.hosting = tray_prefs.host_icons;
            resident.shortcuts = tray_prefs.shortcuts_enabled;
        }
        let presence = Presence::start(
            manager.paths.link.clone(),
            tray.host(),
            Arc::new(LinkHandler {
                app: app.clone(),
                state: state.clone(),
            }),
            prefs.link_enabled,
            &tray_prefs,
        );
        if std::env::args().any(|arg| arg == "--uninstall") {
            tray.navigate("uninstall");
        } else if std::env::args().any(|arg| arg == "--settings") {
            tray.navigate("settings");
        }
        app.manage(tray);
        {
            // A quit may arrive over Link as soon as the presence serves it, before this line. The quit then found no
            // presence to withdraw; dropping this one here withdraws its endpoint instead of leaving it stale.
            let mut slot = state.presence.lock().unwrap_or_else(|e| e.into_inner());
            if state.quitting.load(Ordering::SeqCst) {
                drop(slot);
                drop(presence);
            } else {
                *slot = Some(presence);
            }
        }
        hotkey::configure(app, &tray_prefs);
        let registry = SharedRegistry::load(&manager.paths.link);
        let handle = app.clone();
        let locations = manager.paths.link.clone();
        let initial = watch_state(&registry.snapshot(), &locations);
        let last = Mutex::new(initial);
        let docs_state = state.clone();
        if !registry.watch(move |registry| {
            // SharedRegistry also reports endpoint reads. Probing those files
            // must not trigger another probe or cost anything while idle.
            let current = watch_state(registry, &locations);
            let mut previous = last.lock().unwrap_or_else(|e| e.into_inner());
            if *previous != current {
                *previous = current;
                docs_state
                    .docs_index
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .take();
                let _ = handle.emit("registry-changed", ());
            }
        }) {
            return Err(Error::new("watch", "Couldn't watch the Arcade registry. App changes won't show until Tools restarts. Restart Tools."));
        }
        *state.registry.lock().unwrap_or_else(|e| e.into_inner()) = Some(registry);
        // Optional integration housekeeping must never prevent Tools itself
        // from starting when the OS denies a directory watch.
        if let Err(error) = maintenance::start(app.clone(), manager.clone()) {
            eprintln!("Automatic maintenance watcher: {error}");
            let fallback = manager.clone();
            std::thread::spawn(move || {
                if let Err(error) = fallback.maintain_integrations() {
                    eprintln!("Startup integration maintenance: {error}");
                }
            });
        }
        // Arcade's actions in the file managers and the browser: install the shipped helper and start it.
        let helper_paths = manager.paths.clone();
        std::thread::spawn(move || {
            match arcade_tools_core::everywhere::ensure_running(&helper_paths) {
                Ok(Some((_, arcade_tools_core::everywhere::Installed::Busy))) => {
                    eprintln!(
                        "The Arcade helper is busy; it is updated the next time Tools starts."
                    )
                }
                Ok(_) => {}
                Err(error) => eprintln!("Arcade helper: {}", error.message),
            }
        });
        hub::start_updates(app.clone(), state.clone(), manager)?;
    }
    state.manager()
}
fn watch_state(
    registry: &Registry,
    locations: &arcade_link::Locations,
) -> (String, Vec<Option<(std::time::SystemTime, u64)>>) {
    let manifests = serde_json::to_string(registry.apps()).unwrap_or_default();
    let endpoints = arcade_tools_core::apps::all()
        .iter()
        .map(String::as_str)
        .chain(std::iter::once("arcade.tools"))
        .map(|id| {
            std::fs::metadata(locations.endpoint(id))
                .ok()
                .and_then(|m| m.modified().ok().map(|time| (time, m.len())))
        })
        .collect();
    (manifests, endpoints)
}
#[tauri::command]
async fn list_apps(app: AppHandle) -> Result<Vec<AppView>> {
    worker(move || desktop(&app).manager()?.list(true)).await
}
#[tauri::command]
async fn check_release(app: AppHandle, id: String) -> Result<CheckView> {
    worker(move || desktop(&app).manager()?.check(&id)).await
}
#[tauri::command]
async fn update_state(app: AppHandle) -> Result<UpdateState> {
    worker(move || desktop(&app).manager()?.update_state()).await
}
#[tauri::command]
async fn set_update_checks(app: AppHandle, enabled: bool) -> Result<()> {
    worker(move || {
        let state = desktop(&app);
        state.manager()?.set_updates_enabled(enabled)?;
        hub::wake_updates(&state);
        Ok(())
    })
    .await
}
#[tauri::command]
async fn set_auto_update(app: AppHandle, id: String, enabled: bool) -> Result<()> {
    worker(move || desktop(&app).manager()?.set_auto_update(&id, enabled)).await
}
#[tauri::command]
async fn list_bundles(app: AppHandle) -> Result<Vec<Bundle>> {
    worker(move || Ok(desktop(&app).manager()?.catalog()?.bundles)).await
}
#[tauri::command]
async fn list_engines(app: AppHandle, refresh: bool) -> Result<Vec<EngineView>> {
    worker(move || {
        let manager = desktop(&app).manager()?;
        let catalog = manager.engines(refresh)?;
        let os = Os::current();
        let os_release = arcade_tools_core::engines::read_os_release().unwrap_or_default();
        let engines: Vec<_> = catalog
            .engines
            .into_iter()
            .filter_map(|mut engine| {
                engine
                    .used_by
                    .retain(|usage| usage.applies_to(&engine.id, os));
                (!engine.used_by.is_empty()).then_some(engine)
            })
            .collect();
        // Each probe may wait on a slow version command: run them together.
        let statuses: Vec<_> = std::thread::scope(|scope| {
            let probes: Vec<_> = engines
                .iter()
                .map(|engine| scope.spawn(|| engine.detect_current()))
                .collect();
            probes
                .into_iter()
                .map(|probe| {
                    probe
                        .join()
                        .unwrap_or_else(|_| Err(Error::new("engine", "The engine check failed.")))
                })
                .collect()
        });
        let mut statuses = statuses.into_iter();
        engines
            .into_iter()
            .map(|engine| {
                let install_hint = engine.install_hint(os, &os_release).map(str::to_owned);
                let status = match statuses.next().expect("one status per engine") {
                    Ok(status) => serde_json::to_value(status)?,
                    Err(error) => json!({"status":"error", "message":error.message}),
                };
                let link_download = engine.link_download
                    && engine.id == "tesseract"
                    && arcade_link::engines::tesseract_source().is_some();
                let downloaded = status
                    .get("path")
                    .and_then(Value::as_str)
                    .is_some_and(|path| {
                        PathBuf::from(path).starts_with(arcade_link::engines::engines_dir())
                    });
                Ok(EngineView {
                    id: engine.id,
                    name: engine.name,
                    homepage: engine.homepage,
                    binaries: engine.detect.binaries,
                    version_args: engine.detect.version_args,
                    minimum_version: engine.detect.min_version,
                    used_by: engine.used_by,
                    status,
                    install_hint,
                    link_download,
                    downloaded,
                })
            })
            .collect()
    })
    .await
}
/// The Everywhere page: the helper, pinned menu actions, where results go, same-job defaults.
#[tauri::command]
async fn everywhere_page(app: AppHandle) -> Result<arcade_tools_core::everywhere::Page> {
    worker(move || {
        Ok(arcade_tools_core::everywhere::page(
            &desktop(&app).manager()?.paths,
        ))
    })
    .await
}
#[tauri::command]
async fn everywhere_change(
    app: AppHandle,
    change: arcade_tools_core::everywhere::Change,
) -> Result<arcade_tools_core::everywhere::Page> {
    worker(move || arcade_tools_core::everywhere::change(&desktop(&app).manager()?.paths, change))
        .await
}
/// Starts the helper again (the page's "Start" when it isn't running).
#[tauri::command]
async fn everywhere_start(app: AppHandle) -> Result<arcade_tools_core::everywhere::Page> {
    worker(move || {
        let paths = desktop(&app).manager()?.paths.clone();
        arcade_tools_core::everywhere::ensure_running(&paths)?;
        // Give it a moment to answer before the page asks.
        std::thread::sleep(std::time::Duration::from_millis(500));
        Ok(arcade_tools_core::everywhere::page(&paths))
    })
    .await
}
/// "Add to <browser>": fetches the extension and opens it in that browser (see `browser_extension`).
#[tauri::command]
async fn everywhere_add_browser(
    app: AppHandle,
    browser: String,
) -> Result<arcade_tools_core::browser_extension::Added> {
    worker(move || {
        let manager = desktop(&app).manager()?;
        arcade_tools_core::everywhere::add_browser(
            &manager.paths,
            manager.source(),
            &browser,
            &arcade_tools_core::everywhere::launch_detached,
        )
    })
    .await
}
/// Asks for the folder Arcade's file-menu actions save into; None when the person cancels.
#[tauri::command]
async fn everywhere_choose_folder(app: AppHandle) -> Result<Option<String>> {
    use tauri_plugin_dialog::DialogExt;
    worker(move || {
        Ok(app
            .dialog()
            .file()
            .set_title("Save results to")
            .blocking_pick_folder()
            .and_then(|f| f.into_path().ok())
            .map(|p| p.to_string_lossy().into_owned()))
    })
    .await
}
#[tauri::command]
async fn list_connections(app: AppHandle) -> Result<ConnectionsView> {
    worker(move || {
        let manager = desktop(&app).manager()?;
        let link_enabled = manager.preferences()?.link_enabled;
        let registry = Registry::load(&manager.paths.link);
        let me = arcade_tools_core::manager::me();
        let peers = registry
            .peers(ids::TOOLS)
            .map(|manifest| {
                let (reachable, busy) = match Client::connect_with(
                    &manager.paths.link,
                    &manifest.id,
                    &me,
                    Duration::from_millis(500),
                ) {
                    Ok(mut client) => match client.status() {
                        Ok(status) => (
                            true,
                            status
                                .pointer("/status/busy")
                                .or_else(|| status.get("busy"))
                                .and_then(Value::as_bool),
                        ),
                        Err(_) => (false, None),
                    },
                    Err(_) => (false, None),
                };
                ConnectionPeerView {
                    id: manifest.id.clone(),
                    name: manifest.name.clone(),
                    version: manifest.version.clone(),
                    link_enabled: manifest.settings.link_enabled,
                    reachable,
                    busy,
                    protocols: manifest.link.protocol.clone(),
                    actions: manifest
                        .actions
                        .iter()
                        .map(|action| ConnectionActionView {
                            id: action.id.clone(),
                            title: action.title.clone(),
                            verb: action.verb.clone(),
                            available: action.available,
                            reason: action.reason.clone(),
                            accepts: action.accepts.clone(),
                            produces: action.produces.clone(),
                        })
                        .collect(),
                    connected_apps: registry
                        .document(&manifest.id)
                        .map(|document| {
                            serde_json::from_str::<Value>(&document.to_json())
                                .unwrap_or(Value::Null)["settings"]
                                .clone()
                        })
                        .unwrap_or(Value::Null),
                }
            })
            .collect();
        Ok(ConnectionsView {
            link_enabled,
            peers,
        })
    })
    .await
}
#[tauri::command]
async fn list_learn_apps(app: AppHandle) -> Result<Vec<LearnAppView>> {
    worker(move || {
        let manager = desktop(&app).manager()?;
        let catalog = manager.catalog()?;
        let versions = manager
            .list(false)?
            .into_iter()
            .map(|entry| (entry.id, entry.version))
            .collect::<std::collections::BTreeMap<_, _>>();
        let resolver = DocsResolver::new(manager.paths.clone(), docs_resource_dir(&app));
        let ecosystem = resolver.resolve("arcade.ecosystem", None, None)?;
        let mut apps = vec![LearnAppView {
            id: "arcade.ecosystem".into(),
            name: "Arcade guides".into(),
            installed_version: None,
            docs_version: ecosystem.as_ref().map(|location| location.version.clone()),
            available: ecosystem.is_some(),
            source: ecosystem.as_ref().map(|location| location.source),
            needs_fetch: false,
            docs_url: "https://github.com/qa-p1/Arcade-catalog/tree/main/docs".into(),
        }];
        let tools = catalog.install_entry(ids::TOOLS);
        let guides = catalog
            .apps
            .into_iter()
            .chain(tools)
            .map(|entry| {
                let installed_version = versions.get(&entry.id).cloned().flatten();
                let location = resolver.resolve(&entry.id, installed_version.as_deref(), None)?;
                Ok(LearnAppView {
                    id: entry.id,
                    name: entry.name,
                    docs_version: location.as_ref().map(|item| item.version.clone()),
                    available: location.is_some(),
                    source: location.as_ref().map(|item| item.source),
                    needs_fetch: installed_version.is_some()
                        && location.as_ref().is_none_or(|item| item.needs_fetch),
                    docs_url: docs_url(&entry.repo, &entry.docs),
                    installed_version,
                })
            })
            .collect::<Result<Vec<_>>>()?;
        apps.extend(guides);
        Ok(apps)
    })
    .await
}
#[tauri::command]
async fn search_docs(app: AppHandle, query: String) -> Result<Vec<SearchHit>> {
    worker(move || {
        let state = desktop(&app);
        let manager = state.manager()?;
        let index = cached_docs_index(&app, &state, &manager)?;
        Ok(index.search(&query, 30))
    })
    .await
}
#[tauri::command]
async fn fetch_docs(app: AppHandle, id: String, version: String) -> Result<()> {
    let state = desktop(&app);
    worker(move || {
        state.manager()?.fetch_docs(&id, &version)?;
        state
            .docs_index
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take();
        crate::tray::service(&app)?.request_index_refresh();
        Ok(())
    })
    .await
}
#[tauri::command]
async fn open_docs(app: AppHandle, id: String) -> Result<()> {
    worker(move || {
        use tauri_plugin_opener::OpenerExt;
        let manager = desktop(&app).manager()?;
        if id == "arcade.ecosystem" {
            return app
                .opener()
                .open_url(
                    "https://github.com/qa-p1/Arcade-catalog/tree/main/docs",
                    None::<&str>,
                )
                .map_err(|e| Error::new("open", e.to_string()));
        }
        let catalog = manager.catalog()?;
        let entry = catalog
            .install_entry(&id)
            .ok_or_else(|| Error::new("unavailable", "This app is absent from the catalog."))?;
        app.opener()
            .open_url(docs_url(&entry.repo, &entry.docs), None::<&str>)
            .map_err(|error| Error::new("open", error.to_string()))
    })
    .await
}
struct Active(Arc<Desktop>);
impl Drop for Active {
    fn drop(&mut self) {
        self.0.active.store(false, Ordering::SeqCst);
        self.0.cancellable.store(false, Ordering::SeqCst);
    }
}
#[tauri::command]
async fn operate(app: AppHandle, request: Request) -> Result<String> {
    let state = desktop(&app);
    if state
        .active
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .is_err()
    {
        return Err(Error::new("busy", "Another manager operation is running."));
    }
    state.cancel.store(false, Ordering::SeqCst);
    state.cancellable.store(true, Ordering::SeqCst);
    worker(move || {
        let _active = Active(state.clone());
        let manager = state.manager()?;
        let running = manager.running_ids();
        let result = manager.operate(&request, &state.cancel, &mut |progress| {
            state.cancellable.store(progress.cancellable, Ordering::SeqCst);
            let _ = app.emit("operation-progress", &progress);
        });
        let restarted = manager.restore_stopped(&running, Some(&request.id));
        if !restarted.is_empty() {
            eprintln!("Started again after {}: {}", request.id, restarted.join(", "));
        }
        state.operation_sound(&request, &result);
        audit(&app, json!({"event":"operation", "id":request.id, "operation":request.operation, "ok":result.is_ok()}));
        let _ = app.emit("registry-changed", ()); result
    }).await
}
#[tauri::command]
fn cancel_operation(state: State<'_, Arc<Desktop>>) -> Result<()> {
    if !state.active.load(Ordering::SeqCst) || !state.cancellable.load(Ordering::SeqCst) {
        return Err(Error::new(
            "unavailable",
            "The installer is committing changes. Wait for it to finish.",
        ));
    }
    state.cancel.store(true, Ordering::SeqCst);
    Ok(())
}
#[tauri::command]
async fn set_channel(app: AppHandle, id: String, channel: Channel) -> Result<()> {
    worker(move || desktop(&app).manager()?.set_channel(&id, channel)).await
}
#[tauri::command]
async fn launch_app(app: AppHandle, id: String, mode: LaunchMode) -> Result<()> {
    worker(move || desktop(&app).manager()?.launch(&id, mode)).await
}
#[tauri::command]
async fn set_login(app: AppHandle, id: String, enabled: bool) -> Result<()> {
    worker(move || desktop(&app).manager()?.start_at_login(&id, enabled)).await
}
#[tauri::command]
async fn set_link(app: AppHandle, enabled: bool) -> Result<()> {
    worker(move || {
        let state = desktop(&app);
        state.manager()?.set_link(enabled)?;
        state.link_enabled.store(enabled, Ordering::SeqCst);
        if let Some(presence) = state
            .presence
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_mut()
        {
            presence.update(enabled, &tray::service(&app)?.preferences());
        }
        Ok(())
    })
    .await
}
#[tauri::command]
async fn open_releases(app: AppHandle, id: String) -> Result<()> {
    worker(move || {
        use tauri_plugin_opener::OpenerExt;
        arcade_tools_core::paths::app_id(&id)?;
        // The catalog's repository (owner-allowlisted), so an app the catalog
        // taught this Tools opens its own releases.
        let url = desktop(&app)
            .manager()?
            .catalog()?
            .app(&id)
            .map(|entry| entry.releases_url())
            .unwrap_or_else(|| arcade_link::manifest::releases_url(&id).to_owned());
        app.opener()
            .open_url(url, None::<&str>)
            .map_err(|e| Error::new("open", e.to_string()))
    })
    .await
}
fn catalog_payload(manager: &Manager, refresh: bool) -> Result<CatalogPayload> {
    let (catalog, offline) = if refresh {
        manager.refresh_catalog_reporting()?
    } else {
        (manager.catalog()?, None)
    };
    let engines = manager.engines(refresh)?;
    Ok(CatalogPayload {
        catalog,
        engines,
        offline: offline.map(|error| error.message),
    })
}
#[tauri::command]
async fn catalog_data(app: AppHandle) -> Result<CatalogPayload> {
    worker(move || {
        let manager = desktop(&app).manager()?;
        catalog_payload(&manager, false)
    })
    .await
}
#[tauri::command]
async fn refresh_catalog(app: AppHandle) -> Result<CatalogPayload> {
    worker(move || {
        let manager = desktop(&app).manager()?;
        catalog_payload(&manager, true)
    })
    .await
}
#[tauri::command]
async fn open_catalog_docs(app: AppHandle, id: String) -> Result<()> {
    worker(move || {
        use tauri_plugin_opener::OpenerExt;
        let manager = desktop(&app).manager()?;
        let catalog = manager.catalog()?;
        let entry = catalog
            .app(&id)
            .ok_or_else(|| Error::new("unavailable", "This app is absent from the catalog."))?;
        let resource_kind = if std::path::Path::new(&entry.docs).extension().is_some() {
            "blob"
        } else {
            "tree"
        };
        let url = format!(
            "https://github.com/{}/{}/{}/{}",
            entry.repo, resource_kind, "main", entry.docs
        );
        app.opener()
            .open_url(url, None::<&str>)
            .map_err(|error| Error::new("open", error.to_string()))
    })
    .await
}
#[tauri::command]
async fn render_markdown(markdown: String) -> Result<String> {
    worker(move || {
        if markdown.len() > 1024 * 1024 {
            return Err(Error::new(
                "too_large",
                "Release notes exceed the rendering limit.",
            ));
        }
        Ok(arcade_tools_core::markdown::render(&markdown, &[]))
    })
    .await
}
#[tauri::command]
async fn ui_rendered(app: AppHandle, report: Value) -> Result<()> {
    worker(move || {
        audit(&app, json!({"event":"rendered", "report":report}));
        Ok(())
    })
    .await
}

fn request_close(app: &AppHandle) {
    let state = desktop(app);
    let close = state
        .resident
        .lock()
        .unwrap()
        .close(state.active.load(Ordering::SeqCst));
    if let resident::Close::HideWindow { hide } = close {
        state.background.store(true, Ordering::SeqCst);
        state.last_used.store(
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs(),
            Ordering::SeqCst,
        );
        *state
            .show_requested
            .lock()
            .unwrap_or_else(|e| e.into_inner()) = None;
        // Hidden, not destroyed: reopening within the grace shows the drawn page at once (PERF-3). After the grace
        // the window is destroyed and W1 releases its memory, as a close did before.
        if let Some(window) = app.get_webview_window("main") {
            let _ = window.hide();
        }
        let app = app.clone();
        std::thread::spawn(move || {
            std::thread::sleep(resident::WARM_GRACE);
            release_warm_window(&app, hide);
        });
    } else if close == resident::Close::Busy {
        let _ = app.emit(
            "manager-message",
            "Wait for the current operation to finish before closing Arcade Tools.",
        );
    } else {
        request_quit(app);
    }
}

/// Ends a warm window's grace: destroys it if it is still the window hidden by `hide`. Checked again on the main
/// thread, where a show that raced the timer has already marked it shown.
fn release_warm_window(app: &AppHandle, hide: u64) {
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        let state = desktop(&handle);
        if !state
            .resident
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .release(hide)
        {
            return;
        }
        if let Some(window) = handle.get_webview_window("main") {
            let _ = window.destroy();
        }
    });
}

fn request_quit(app: &AppHandle) {
    let state = desktop(app);
    if state.active.load(Ordering::SeqCst) {
        let _ = app.emit(
            "manager-message",
            "Wait for the current operation before quitting Arcade Tools.",
        );
        return;
    }
    let app = app.clone();
    // Quit always quits (D23): the cleanup below is best effort. If a step or the event loop's exit hangs, the
    // watchdog names the step on stderr (the app log) and ends the process, so a quit request can't leave Tools
    // running with its endpoint alive (Link real-fleet e2e run 42988304697).
    static STEP: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);
    const STEPS: [&str; 5] = ["start", "presence", "tray", "index", "event loop exit"];
    if STEP.swap(1, Ordering::SeqCst) == 0 {
        std::thread::spawn(|| {
            std::thread::sleep(QUIT_DEADLINE);
            let step = STEPS[usize::from(STEP.load(Ordering::SeqCst)).min(STEPS.len() - 1)];
            eprintln!(
                "Quit did not finish within {} s (stuck in: {step}); exiting",
                QUIT_DEADLINE.as_secs()
            );
            std::process::exit(0);
        });
    }
    std::thread::spawn(move || {
        STEP.store(1, Ordering::SeqCst);
        let presence = {
            let mut slot = state.presence.lock().unwrap_or_else(|e| e.into_inner());
            state.quitting.store(true, Ordering::SeqCst);
            slot.take()
        };
        drop(presence);
        STEP.store(2, Ordering::SeqCst);
        if let Ok(service) = tray::service(&app) {
            service.stop(state.restarting.load(Ordering::SeqCst));
        }
        STEP.store(3, Ordering::SeqCst);
        if let Some(index) = app.try_state::<Arc<index_service::IndexService>>() {
            index.stop();
        }
        STEP.store(4, Ordering::SeqCst);
        app.exit(0);
    });
}

/// How long a quit's cleanup may take before the process ends anyway.
const QUIT_DEADLINE: std::time::Duration = std::time::Duration::from_secs(5);

/// Core self-update/restart calls this on its worker before stopping Tools.
pub fn announce_restarting(app: &AppHandle) {
    desktop(app).restarting.store(true, Ordering::SeqCst);
    if let Some(presence) = desktop(app)
        .presence
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .as_mut()
    {
        presence.announce_restarting();
    }
}

/// Core calls this with its cached count, without checking the network here.
pub fn set_update_count(app: &AppHandle, count: usize) {
    if let Ok(service) = tray::service(app) {
        service.set_updates(count);
    }
}
/// The fleet's OS identity (`dev.arcade.<App>`, STANDARD §10): the X11 WM_CLASS and Wayland app_id, matching the
/// desktop entry (RD-TOOLS-6). GTK reads the program name when it starts, so this runs first. Linux only: Windows
/// and macOS take their identity from the bundle.
#[cfg(target_os = "linux")]
pub const OS_IDENTIFIER: &str = "dev.arcade.Tools";

pub fn run(background: bool, quit: bool) {
    #[cfg(target_os = "linux")]
    gtk::glib::set_prgname(Some(OS_IDENTIFIER));
    tauri::Builder::default()
        .manage(Arc::new(Desktop::new(background)))
        .manage(Arc::new(hotkey::Service::default()))
        .plugin(tauri_plugin_single_instance::init(|app, args, _| {
            if args.iter().any(|a| a == "--quit") {
                request_quit(app);
            } else if args.iter().any(|a| a == "--uninstall") {
                // The launcher's Uninstall action: review it in the window.
                if let Ok(service) = tray::service(app) {
                    service.navigate("uninstall");
                }
                show(app, &desktop(app));
            } else if args.iter().any(|a| a == "--settings") {
                // The launcher's Open Settings action.
                if let Ok(service) = tray::service(app) {
                    service.navigate("settings");
                }
                show(app, &desktop(app));
            } else if !args.iter().any(|a| a == "--background") {
                show(app, &desktop(app));
            }
        }))
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_dialog::init())
        .on_page_load(|window, payload| {
            audit(window.app_handle(), json!({"event":"page-load", "url":payload.url().as_str(), "stage":format!("{:?}", payload.event())}));
        })
        .setup(move |app| {
            if quit {
                // No existing instance: quit is a no-op, without initializing
                // the manager or writing a manifest.
                app.handle().exit(0);
                return Ok(());
            }
            let handle = app.handle().clone();
            let state = desktop(&handle);
            if !state.background.load(Ordering::SeqCst) {
                show(&handle, &state);
            }
            // Background presence must not depend on a hidden webview loading.
            std::thread::spawn(move || {
                if let Err(error) = initialize_desktop(&handle) {
                    let _ = handle.emit("manager-message", &error.message);
                    audit(
                        &handle,
                        json!({"event":"initialization-error", "message":error.message}),
                    );
                } else {
                    reclaim_resident_memory(handle.clone(), std::time::Duration::ZERO);
                    // The tray, Link's socket and the first update check run just after this and fault code back
                    // in; release it once more when they have settled (one pass, not a timer).
                    reclaim_resident_memory(handle, RELEASE_AFTER_STARTUP);
                }
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            initialize,
            crate::installation::self_install_proposal,
            crate::installation::confirm_self_install,
            crate::installation::dismiss_self_install,
            list_apps,
            check_release,
            operate,
            cancel_operation,
            set_channel,
            launch_app,
            set_login,
            set_link,
            open_releases,
            catalog_data,
            refresh_catalog,
            open_catalog_docs,
            render_markdown,
            update_state,
            set_update_checks,
            set_auto_update,
            list_bundles,
            list_engines,
            list_connections,
            everywhere_page,
            everywhere_add_browser,
            everywhere_change,
            everywhere_start,
            everywhere_choose_folder,
            list_learn_apps,
            search_docs,
            fetch_docs,
            open_docs,
            hub::check_updates,
            hub::check_updates_window_open,
            hub::preferences,
            hub::set_notifications,
            hub::sound_settings,
            hub::set_sound_settings,
            hub::set_theme,
            hub::complete_onboarding,
            hub::tools_app,
            hub::update_history,
            hub::release_history,
            hub::fetch_latest_docs,
            hub::refresh_shortcut_sheets,
            hub::dashboard,
            hub::health,
            hub::crash_reports,
            hub::crash_report,
            hub::dismiss_crash,
            hub::open_crash_issue,
            hub::fix_health,
            hub::open_app_settings,
            hub::restart_app,
            hub::create_diagnostics,
            hub::open_logs_folder,
            hub::third_party_notices,
            hub::diagnostics_text,
            hub::export_backup,
            hub::plan_restore,
            hub::restore_backup,
            hub::reveal_archive,
            hub::open_issue,
            hub::docs_pages,
            hub::read_doc,
            hub::install_catalog_bundle,
            hub::plan_uninstall_all,
            hub::uninstall_all,
            hub::uninstall_tools_only,
            hub::self_update,
            hub::self_rollback,
            hub::install_tools,
            hub::download_engine,
            ui_rendered,
            window_ready,
            window_painted,
            suite_commands::tour_watch,
            suite_commands::tour_stop,
            suite_commands::set_tour,
            suite_commands::whats_new_seen,
            suite_commands::mac_shortcut_plan,
            suite_commands::apply_mac_shortcuts,
            suite_commands::revert_mac_shortcuts,
            suite_commands::decline_mac_shortcuts,
            suite_commands::print_page,
            suite_commands::window_material,
            crate::shortcuts::shortcuts_index,
            crate::shortcuts::current_shortcut_app,
            crate::shortcuts::shortcut_labels,
            crate::shortcuts::set_shortcut_label,
            crate::shortcuts::start_shortcut_recording,
            crate::shortcuts::stop_shortcut_recording,
            crate::shortcuts::check_shortcut_conflict,
            crate::shortcuts::set_app_shortcut,
            tray::tray_get_settings,
            tray::tray_set_settings,
            tray::tray_ui_intent,
            tray::rebuild_shortcut_index,
            tray::shortcut_index_status,
            tray::configure_shortcut_sources
        ])
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                request_close(window.app_handle());
            }
            if let tauri::WindowEvent::Destroyed = event {
                desktop(window.app_handle()).resident.lock().unwrap_or_else(|e| e.into_inner()).destroyed();
                reclaim_resident_memory(window.app_handle().clone(), RELEASE_AFTER_CLOSE);
            }
        })
        .build(tauri::generate_context!())
        .expect("could not build Arcade Tools")
        .run(|app, event| {
            if let tauri::RunEvent::Exit = event { hotkey::stop(); }
            if let tauri::RunEvent::ExitRequested { code: None, api, .. } = event {
                if desktop(app).resident.lock().unwrap_or_else(|e| e.into_inner()).keeps_running() { api.prevent_exit(); }
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_background_start_is_not_use() {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs();
        assert_eq!(Desktop::new(true).last_used.load(Ordering::SeqCst), 0);
        assert!(Desktop::new(false).last_used.load(Ordering::SeqCst) >= now);
        // The first check's policy then allows Tools' own auto-update after a login start.
        let status = serde_json::json!({"busy": false, "status": {"busy": false, "lastUsed": 0}});
        let decision =
            arcade_tools_core::updates::auto_update_policy(true, &status, Some(0), now + 60);
        assert!(decision.eligible, "{}", decision.reason);
    }
}
