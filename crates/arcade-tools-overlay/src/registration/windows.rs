//! Dedicated Win32 message-pumping thread for Tools' global shortcut.
//!
//! `RegisterHotKey` delivers `WM_HOTKEY` only to the thread that registered it,
//! and only while that thread pumps its Windows message queue (`GetMessageW`).
//! Keeping the hotkey on its own message-loop thread avoids coupling it to
//! Tauri's main thread or blocking on channels, and `Drop` posts `WM_QUIT` and
//! joins the thread so rebinding always unregisters the old chord first.

use std::ffi::c_void;
use std::sync::mpsc;
use std::thread::{self, JoinHandle};

const HOTKEY_ID: i32 = 0xA7C1;
const WM_QUIT: u32 = 0x0012;
const WM_HOTKEY: u32 = 0x0312;
const MOD_ALT: u32 = 0x0001;
const MOD_CONTROL: u32 = 0x0002;
const MOD_SHIFT: u32 = 0x0004;
const MOD_WIN: u32 = 0x0008;
const MOD_NOREPEAT: u32 = 0x4000;

#[repr(C)]
struct Msg {
    hwnd: *mut c_void,
    message: u32,
    wparam: usize,
    lparam: isize,
    time: u32,
    pt: [i32; 2],
    private: u32,
}

#[link(name = "user32")]
extern "system" {
    fn RegisterHotKey(hwnd: *mut c_void, id: i32, modifiers: u32, vk: u32) -> i32;
    fn UnregisterHotKey(hwnd: *mut c_void, id: i32) -> i32;
    fn GetMessageW(msg: *mut Msg, hwnd: *mut c_void, min: u32, max: u32) -> i32;
    fn PeekMessageW(msg: *mut Msg, hwnd: *mut c_void, min: u32, max: u32, remove: u32) -> i32;
    fn PostThreadMessageW(thread: u32, msg: u32, wparam: usize, lparam: isize) -> i32;
}

#[link(name = "kernel32")]
extern "system" {
    fn GetCurrentThreadId() -> u32;
    fn GetLastError() -> u32;
}

pub struct Active {
    thread_id: u32,
    handle: Option<JoinHandle<()>>,
}

impl Drop for Active {
    fn drop(&mut self) {
        // SAFETY: posting WM_QUIT to our own message-pump thread to end GetMessageW.
        unsafe {
            PostThreadMessageW(self.thread_id, WM_QUIT, 0, 0);
        }
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

/// Convert a canonical Link accelerator (e.g. `"Super+Slash"`, `"F8"`, `"Ctrl+Alt+Up"`)
/// into Win32 `(MOD_*, vk)` for `RegisterHotKey`.
pub fn parse_native(canonical: &str) -> Result<(u32, u32), String> {
    if canonical.contains(' ') {
        return Err("global shortcuts can't be key sequences".into());
    }
    let parts: Vec<&str> = canonical.split('+').collect();
    let Some((key, mods)) = parts.split_last() else {
        return Err("missing shortcut key".into());
    };
    let mut mask = 0u32;
    for modifier in mods {
        mask |= match *modifier {
            "Ctrl" => MOD_CONTROL,
            "Alt" => MOD_ALT,
            "Shift" => MOD_SHIFT,
            "Super" => MOD_WIN,
            other => return Err(format!("unsupported modifier: {other}")),
        };
    }
    let vk = vk_of(key).ok_or_else(|| format!("unsupported key: {key}"))?;
    Ok((mask, vk))
}

fn vk_of(key: &str) -> Option<u32> {
    if key.len() == 1 {
        let b = key.as_bytes()[0];
        if b.is_ascii_uppercase() || b.is_ascii_digit() {
            return Some(u32::from(b));
        }
    }
    if let Some(n) = key
        .strip_prefix('F')
        .and_then(|n| n.parse::<u32>().ok())
        .filter(|n| (1..=24).contains(n))
    {
        return Some(0x6F + n);
    }
    if let Some(n) = key
        .strip_prefix("Numpad")
        .and_then(|n| n.parse::<u32>().ok())
        .filter(|n| *n <= 9)
    {
        return Some(0x60 + n);
    }
    if let Some(n) = key
        .strip_prefix("Code")
        .and_then(|n| n.parse::<u32>().ok())
        .filter(|n| (1..0xFF).contains(n))
    {
        return Some(n);
    }
    Some(match key {
        "Enter" | "NumpadEnter" => 0x0D,
        "Space" => 0x20,
        "Tab" => 0x09,
        "Escape" => 0x1B,
        "Backspace" => 0x08,
        "Delete" => 0x2E,
        "Insert" => 0x2D,
        "Home" => 0x24,
        "End" => 0x23,
        "PageUp" => 0x21,
        "PageDown" => 0x22,
        "Up" => 0x26,
        "Down" => 0x28,
        "Left" => 0x25,
        "Right" => 0x27,
        "Minus" => 0xBD,
        "Equal" => 0xBB,
        "BracketLeft" => 0xDB,
        "BracketRight" => 0xDD,
        "Backslash" => 0xDC,
        "Semicolon" => 0xBA,
        "Quote" => 0xDE,
        "Backquote" => 0xC0,
        "Comma" => 0xBC,
        "Period" => 0xBE,
        "Slash" => 0xBF,
        "Print" => 0x2C,
        "Pause" => 0x13,
        "ScrollLock" => 0x91,
        "CapsLock" => 0x14,
        "NumLock" => 0x90,
        "Menu" => 0x5D,
        "NumpadAdd" => 0x6B,
        "NumpadSubtract" => 0x6D,
        "NumpadMultiply" => 0x6A,
        "NumpadDivide" => 0x6F,
        "NumpadDecimal" => 0x6E,
        "VolumeUp" => 0xAF,
        "VolumeDown" => 0xAE,
        "VolumeMute" => 0xAD,
        "MediaPlayPause" => 0xB3,
        "MediaNext" => 0xB0,
        "MediaPrevious" => 0xB1,
        "MediaStop" => 0xB2,
        _ => return None,
    })
}

pub fn register(
    canonical: &str,
    pressed: impl Fn() + Send + Sync + 'static,
) -> Result<Active, String> {
    let (mods, vk) = parse_native(canonical)?;
    let (ready_tx, ready_rx) = mpsc::sync_channel::<Result<u32, String>>(1);
    let handle = thread::Builder::new()
        .name("tools-hotkey".into())
        .spawn(move || {
            // SAFETY: thread-owned message queue and thread-bound RegisterHotKey/UnregisterHotKey.
            unsafe {
                let mut msg = std::mem::zeroed::<Msg>();
                // Force creation of this thread's message queue before returning thread_id
                // so a rapid PostThreadMessageW(WM_QUIT) from Drop is never lost.
                PeekMessageW(&mut msg, std::ptr::null_mut(), 0, 0, 0);
                let thread_id = GetCurrentThreadId();
                if RegisterHotKey(std::ptr::null_mut(), HOTKEY_ID, mods | MOD_NOREPEAT, vk) == 0 {
                    let code = GetLastError();
                    let reason = if code == 1409 {
                        "HotKey already registered".to_string()
                    } else {
                        format!("RegisterHotKey failed (Win32 error {code})")
                    };
                    let _ = ready_tx.send(Err(reason));
                    return;
                }
                let _ = ready_tx.send(Ok(thread_id));
                while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
                    if msg.message == WM_HOTKEY && msg.wparam == HOTKEY_ID as usize {
                        pressed();
                    }
                }
                UnregisterHotKey(std::ptr::null_mut(), HOTKEY_ID);
            }
        })
        .map_err(|error| error.to_string())?;

    match ready_rx.recv() {
        Ok(Ok(thread_id)) => Ok(Active {
            thread_id,
            handle: Some(handle),
        }),
        Ok(Err(error)) => {
            let _ = handle.join();
            Err(error)
        }
        Err(_) => {
            let _ = handle.join();
            Err("hotkey thread exited before registering".into())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_windows_default_and_standalone_keys() {
        assert_eq!(parse_native("Super+Slash").unwrap(), (MOD_WIN, 0xBF));
        assert_eq!(
            parse_native("Ctrl+Alt+Slash").unwrap(),
            (MOD_CONTROL | MOD_ALT, 0xBF)
        );
        assert_eq!(parse_native("F8").unwrap(), (0, 0x77));
        assert_eq!(parse_native("Print").unwrap(), (0, 0x2C));
        assert_eq!(
            parse_native("Ctrl+Shift+Up").unwrap(),
            (MOD_CONTROL | MOD_SHIFT, 0x26)
        );
        assert_eq!(parse_native("Numpad0").unwrap(), (0, 0x60));
    }

    #[test]
    fn registers_and_unregisters_cleanly_on_dedicated_pump_thread() {
        // Use an obscure chord unlikely to be held by the OS or other apps.
        let first = register("Ctrl+Alt+Shift+F20", || {}).unwrap();
        // While active, a second registration for the same chord must fail.
        assert!(register("Ctrl+Alt+Shift+F20", || {}).is_err());
        drop(first);
        // After Drop joins the thread and unregisters, it registers cleanly again.
        let second = register("Ctrl+Alt+Shift+F20", || {}).unwrap();
        drop(second);
    }
}
