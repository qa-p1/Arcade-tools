//! Global shortcut helpers adapted from Arcade Find's `hotkey.rs`
//! (MIT OR Apache-2.0), whose Hyprland implementation credits Arcade Lens.
//! Native registration lives in Tools. Hyprland uses a runtime bind; other
//! Wayland desktops return a user-owned bind hint.

#[cfg(not(windows))]
use std::cell::RefCell;
use std::str::FromStr;

use global_hotkey::hotkey::{Code, HotKey, Modifiers};
#[cfg(target_os = "macos")]
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};
use serde::Serialize;

pub const MANUAL_HINT: &str =
    "Bind `arcade-tools --show-shortcuts` in Settings → Keyboard → Custom Shortcuts";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Via {
    Native,
    HyprlandRuntime,
    Manual,
}

#[derive(Debug, Serialize)]
pub struct Registration {
    pub via: Via,
    pub hint: Option<String>,
}

#[cfg(target_os = "linux")]
mod hypr_runtime;
#[cfg(windows)]
mod windows;
#[cfg(target_os = "linux")]
mod x11;
#[cfg(target_os = "linux")]
enum Active {
    X11(x11::Active),
    Hyprland(hypr_runtime::Active),
}
#[cfg(target_os = "macos")]
struct Active(GlobalHotKeyManager, HotKey);
#[cfg(target_os = "linux")]
impl Drop for Active {
    fn drop(&mut self) {
        match self {
            Self::X11(active) => {
                let _ = active;
            }
            Self::Hyprland(active) => {
                let _ = active;
            }
        }
    }
}
#[cfg(not(windows))]
thread_local! { static ACTIVE: RefCell<Option<Active>> = const { RefCell::new(None) }; }
#[cfg(windows)]
static ACTIVE: std::sync::Mutex<Option<windows::Active>> = std::sync::Mutex::new(None);

pub fn default_accelerator() -> &'static str {
    if cfg!(target_os = "macos") {
        "Command+/"
    } else if cfg!(windows) {
        "Win+/"
    } else {
        "Super+/"
    }
}

/// Validates and returns the canonical Link accelerator for a global shortcut.
/// Accepts any valid combination (including standalone function/media/Print keys)
/// and rejects plain typing keys or Shift-only chords.
pub fn validate(accelerator: &str) -> Result<String, String> {
    let canonical =
        arcade_link::accelerator::normalize(accelerator).map_err(|error| error.to_string())?;
    if let Some(reason) = arcade_link::hotkeys::unusable(&canonical) {
        return Err(reason.into());
    }
    #[cfg(windows)]
    windows::parse_native(&canonical)?;
    Ok(canonical)
}

fn to_global_hotkey_key(key: &str) -> &str {
    match key {
        "Up" => "ArrowUp",
        "Down" => "ArrowDown",
        "Left" => "ArrowLeft",
        "Right" => "ArrowRight",
        "Print" => "PrintScreen",
        "Menu" => "ContextMenu",
        "VolumeUp" => "AudioVolumeUp",
        "VolumeDown" => "AudioVolumeDown",
        "VolumeMute" => "AudioVolumeMute",
        "MediaNext" => "MediaTrackNext",
        "MediaPrevious" => "MediaTrackPrevious",
        other => other,
    }
}

pub fn parse(accelerator: &str) -> Result<HotKey, String> {
    let canonical = validate(accelerator)?;
    let parts: Vec<&str> = canonical.split('+').collect();
    let Some((key, mods)) = parts.split_last() else {
        return Err("missing shortcut key".into());
    };
    let mut rendered: Vec<&str> = mods.to_vec();
    rendered.push(to_global_hotkey_key(key));
    HotKey::from_str(&rendered.join("+")).map_err(|error| error.to_string())
}

pub fn backend_for(hyprland: bool, wayland: bool) -> Via {
    if hyprland {
        Via::HyprlandRuntime
    } else if wayland {
        Via::Manual
    } else {
        Via::Native
    }
}

fn overlay_executable() -> std::path::PathBuf {
    let name = if cfg!(windows) {
        "arcade-tools-overlay.exe"
    } else {
        "arcade-tools-overlay"
    };
    std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|parent| parent.join(name)))
        .filter(|exe| exe.is_file())
        .unwrap_or_else(|| name.into())
}

/// Call on the Tools main thread on macOS (required by global-hotkey).
/// On Windows, registration runs on its own dedicated message-pumping thread.
#[cfg(target_os = "macos")]
type Pressed = Box<dyn Fn() + Send + Sync>;
#[cfg(target_os = "macos")]
static PRESSED: std::sync::Mutex<Option<(u32, Pressed)>> = std::sync::Mutex::new(None);
#[cfg(target_os = "macos")]
static HANDLER: std::sync::Once = std::sync::Once::new();

pub fn register(accelerator: &str) -> Result<Registration, String> {
    let executable = overlay_executable();
    register_with_handler(accelerator, move || {
        if let Ok(mut child) = arcade_link::process::command(&executable)
            .arg("--toggle")
            .spawn()
        {
            let _ = std::thread::spawn(move || {
                let _ = child.wait();
            });
        }
    })
}

/// Native registration must run on the Tools main thread on macOS. On Windows,
/// registration uses a dedicated Win32 message-pumping thread so WM_HOTKEY is
/// always dispatched reliably. The event callback must not block the loop.
pub fn register_with_handler(
    accelerator: &str,
    pressed: impl Fn() + Send + Sync + 'static,
) -> Result<Registration, String> {
    let canonical = validate(accelerator)?;
    #[cfg(not(windows))]
    let hotkey = parse(&canonical)?;
    unregister()?;
    let hyprland =
        cfg!(target_os = "linux") && std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE").is_some();
    let wayland = cfg!(target_os = "linux")
        && (std::env::var_os("WAYLAND_DISPLAY").is_some()
            || std::env::var("XDG_SESSION_TYPE").is_ok_and(|session| session == "wayland"));
    let via = backend_for(hyprland, wayland);
    #[cfg(not(windows))]
    if via == Via::Manual {
        return Ok(Registration {
            via,
            hint: Some(manual_hint(hotkey, hyprland)?),
        });
    }
    #[cfg(windows)]
    {
        let registration = windows::register(&canonical, pressed)?;
        *ACTIVE.lock().unwrap_or_else(|e| e.into_inner()) = Some(registration);
        Ok(Registration { via, hint: None })
    }
    #[cfg(target_os = "linux")]
    {
        let registration = if hyprland {
            Active::Hyprland(hypr_runtime::register(hotkey, &overlay_executable())?)
        } else {
            Active::X11(x11::register(hotkey, pressed)?)
        };
        ACTIVE.with(|active| *active.borrow_mut() = Some(registration));
        Ok(Registration { via, hint: None })
    }
    #[cfg(target_os = "macos")]
    {
        let manager = GlobalHotKeyManager::new().map_err(|error| error.to_string())?;
        manager
            .register(hotkey)
            .map_err(|error| error.to_string())?;
        // global-hotkey keeps its first handler for the process: install one
        // that calls whatever is registered now.
        *PRESSED.lock().unwrap_or_else(|e| e.into_inner()) = Some((hotkey.id(), Box::new(pressed)));
        HANDLER.call_once(|| {
            GlobalHotKeyEvent::set_event_handler(Some(|event: GlobalHotKeyEvent| {
                if event.state == HotKeyState::Pressed {
                    if let Some((id, pressed)) =
                        PRESSED.lock().unwrap_or_else(|e| e.into_inner()).as_ref()
                    {
                        if *id == event.id {
                            pressed();
                        }
                    }
                }
            }));
        });
        ACTIVE.with(|active| *active.borrow_mut() = Some(Active(manager, hotkey)));
        Ok(Registration { via, hint: None })
    }
}

#[cfg(any(not(windows), test))]
fn manual_hint(key: HotKey, hyprland: bool) -> Result<String, String> {
    if !hyprland {
        return Ok(MANUAL_HINT.into());
    }
    let command = "arcade-tools --show-shortcuts";
    let lua = hyprland::bind_arguments(key, command, true)?;
    let conf = hyprland::bind_arguments(key, command, false)?;
    Ok(format!(
        "Add a bind to your Hyprland configuration.\nLua: {}\nhyprlang: bind = {}",
        lua[1], conf[2]
    ))
}

pub fn unregister() -> Result<(), String> {
    #[cfg(windows)]
    {
        // Drop posts WM_QUIT and joins the hotkey thread so UnregisterHotKey completes.
        let _ = ACTIVE.lock().unwrap_or_else(|e| e.into_inner()).take();
        Ok(())
    }
    #[cfg(target_os = "linux")]
    {
        ACTIVE.with(|active| active.borrow_mut().take());
        Ok(())
    }
    #[cfg(target_os = "macos")]
    ACTIVE.with(|active| match active.borrow_mut().take() {
        Some(Active(manager, key)) => {
            *PRESSED.lock().unwrap_or_else(|e| e.into_inner()) = None;
            manager.unregister(key).map_err(|error| error.to_string())
        }
        None => Ok(()),
    })
}

pub mod hyprland {
    use super::*;

    pub fn shell_quote(value: &str) -> String {
        format!("'{}'", value.replace('\'', "'\\''"))
    }
    pub(super) fn lua_string(value: &str) -> String {
        format!(
            "\"{}\"",
            value
                .replace('\\', "\\\\")
                .replace('"', "\\\"")
                .replace('\n', "\\n")
                .replace('\r', "\\r")
        )
    }

    pub(super) fn keys(key: HotKey) -> Result<(String, String), String> {
        let modifiers: Vec<_> = [
            (Modifiers::SUPER, "SUPER"),
            (Modifiers::CONTROL, "CTRL"),
            (Modifiers::ALT, "ALT"),
            (Modifiers::SHIFT, "SHIFT"),
        ]
        .iter()
        .filter(|(modifier, _)| key.mods.contains(*modifier))
        .map(|(_, name)| *name)
        .collect();
        let name = format!("{:?}", key.key);
        let symbol = if let Some(letter) = name
            .strip_prefix("Key")
            .or_else(|| name.strip_prefix("Digit"))
        {
            letter.to_owned()
        } else if name.starts_with('F') && name[1..].parse::<u8>().is_ok() {
            name
        } else {
            match key.key {
                Code::Slash => "slash",
                Code::Space => "space",
                Code::Tab => "Tab",
                Code::Enter => "Return",
                Code::Escape => "Escape",
                Code::Minus => "minus",
                Code::Equal => "equal",
                Code::Comma => "comma",
                Code::Period => "period",
                Code::ArrowUp => "Up",
                Code::ArrowDown => "Down",
                Code::ArrowLeft => "Left",
                Code::ArrowRight => "Right",
                _ => return Err("unsupported Hyprland key".into()),
            }
            .into()
        };
        Ok((modifiers.join(" "), symbol))
    }

    pub fn bind_arguments(key: HotKey, command: &str, lua: bool) -> Result<Vec<String>, String> {
        let (modifiers, symbol) = keys(key)?;
        if lua {
            let chord = format!("{} + {symbol}", modifiers.replace(' ', " + "));
            Ok(vec![
                "eval".into(),
                format!(
                    "hl.bind({}, hl.dsp.exec_cmd({}))",
                    lua_string(&chord),
                    lua_string(command)
                ),
            ])
        } else {
            Ok(vec![
                "keyword".into(),
                "bind".into(),
                format!("{modifiers}, {symbol}, exec, {command}"),
            ])
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn platform_selection_and_manual_hint_without_registering() {
        assert_eq!(backend_for(true, true), Via::HyprlandRuntime);
        assert_eq!(backend_for(false, true), Via::Manual);
        assert_eq!(backend_for(false, false), Via::Native);
        assert_eq!(
            MANUAL_HINT,
            "Bind `arcade-tools --show-shortcuts` in Settings → Keyboard → Custom Shortcuts"
        );
    }

    #[test]
    fn defaults_and_lua_056_arguments() {
        for shortcut in [
            "Super+/",
            "Win+/",
            "Command+/",
            "Ctrl+Alt+/",
            "Ctrl+Option+/",
            "F8",
            "Print",
        ] {
            assert!(parse(shortcut).is_ok(), "failed to parse {shortcut}");
        }
        let key = parse("Super+/").unwrap();
        let hint = manual_hint(key, true).unwrap();
        assert!(hint.contains("hl.bind"));
        assert!(hint.contains("bind = SUPER, slash, exec, arcade-tools --show-shortcuts"));
        assert!(!hint.contains("/tmp/"));
        assert_eq!(
            hyprland::bind_arguments(key, "'arcade-tools-overlay' --toggle", true).unwrap(),
            [
                "eval",
                "hl.bind(\"SUPER + slash\", hl.dsp.exec_cmd(\"'arcade-tools-overlay' --toggle\"))"
            ]
        );
        assert_eq!(
            hyprland::bind_arguments(key, "overlay --toggle", false).unwrap(),
            ["keyword", "bind", "SUPER, slash, exec, overlay --toggle"]
        );
        assert_eq!(hyprland::shell_quote("/a b/it's"), "'/a b/it'\\''s'");
        assert!(parse("/").is_err());
        assert!(parse("Shift+S").is_err());
    }
}
