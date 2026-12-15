//! Window lifetime decisions, independent of Tauri and the tray backend.

pub mod login;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Close {
    /// Hide the window and keep it warm; release it with `release(hide)` after the grace.
    HideWindow {
        hide: u64,
    },
    Quit,
    Busy,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Open {
    CreateWindow,
    ShowWindow,
}

/// The window, as the resident sees it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Window {
    None,
    Shown,
    /// Closed by the user but kept, hidden, for `WARM_GRACE` so reopening it is instant (PERF-3's warm surface).
    Warm,
}

/// How long a closed window stays warm before it is destroyed and its memory released (W1). Bounded like the
/// suite's on-demand apps (60 s on Windows/macOS; 8 s on Linux so WebKitWebProcess and idle memory reclaim
/// complete inside the 20 s post-close budget window).
pub const WARM_GRACE: std::time::Duration = if cfg!(target_os = "linux") {
    std::time::Duration::from_secs(8)
} else {
    std::time::Duration::from_secs(60)
};

#[derive(Debug, Clone, Copy)]
pub struct Resident {
    pub hosting: bool,
    pub shortcuts: bool,
    pub maintenance: bool,
    window: Window,
    /// Counts hides, so a grace that ends after the window was reopened (and hidden again) does nothing.
    hides: u64,
}

impl Resident {
    pub fn new(background: bool) -> Self {
        Self {
            hosting: true,
            shortcuts: true,
            maintenance: true,
            window: if background {
                Window::None
            } else {
                Window::Shown
            },
            hides: 0,
        }
    }

    pub fn keeps_running(&self) -> bool {
        self.hosting || self.shortcuts || self.maintenance
    }

    pub fn close(&mut self, busy: bool) -> Close {
        if self.keeps_running() {
            self.window = Window::Warm;
            self.hides += 1;
            Close::HideWindow { hide: self.hides }
        } else if busy {
            Close::Busy
        } else {
            self.window = Window::None;
            Close::Quit
        }
    }

    pub fn open(&mut self) -> Open {
        let action = match self.window {
            Window::None => Open::CreateWindow,
            Window::Shown | Window::Warm => Open::ShowWindow,
        };
        self.window = Window::Shown;
        action
    }

    /// The grace after `hide` ended: true when the window is still the one hidden then, and should be destroyed.
    pub fn release(&mut self, hide: u64) -> bool {
        self.window == Window::Warm && self.hides == hide
    }

    /// Whether the window exists but is hidden.
    #[cfg(test)]
    pub fn warm(&self) -> bool {
        self.window == Window::Warm
    }

    pub fn destroyed(&mut self) {
        self.window = Window::None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn close_hides_reopen_shows_and_the_grace_releases_only_that_hide() {
        let mut state = Resident::new(false);
        assert_eq!(state.open(), Open::ShowWindow);
        let Close::HideWindow { hide } = state.close(true) else {
            panic!("a resident Tools keeps running when its window closes");
        };
        assert!(state.warm());
        // Reopened within the grace: the same window, and the old grace releases nothing.
        assert_eq!(state.open(), Open::ShowWindow);
        assert!(!state.release(hide));
        let Close::HideWindow { hide: second } = state.close(false) else {
            panic!();
        };
        assert!(!state.release(hide), "an older grace");
        assert!(state.release(second));
        state.destroyed();
        assert!(!state.warm());
        assert_eq!(state.open(), Open::CreateWindow);
        assert_eq!(Resident::new(true).open(), Open::CreateWindow);
    }

    #[test]
    fn either_feature_keeps_running_and_quit_respects_busy() {
        let mut state = Resident::new(false);
        state.hosting = false;
        assert!(matches!(state.close(false), Close::HideWindow { .. }));
        state.shortcuts = false;
        state.maintenance = false;
        assert_eq!(state.close(true), Close::Busy);
        assert_eq!(state.close(false), Close::Quit);
        state.hosting = true;
        assert!(state.keeps_running());
    }

    #[test]
    fn maintenance_stays_resident_without_tray_hosting_or_shortcuts() {
        let mut state = Resident::new(false);
        state.hosting = false;
        state.shortcuts = false;
        assert!(state.keeps_running());
        let Close::HideWindow { hide } = state.close(false) else {
            panic!();
        };
        assert!(state.release(hide));
        state.destroyed();
        assert_eq!(state.open(), Open::CreateWindow);
    }

    #[test]
    fn the_grace_is_bounded_like_the_suites_warm_surfaces() {
        assert!(WARM_GRACE <= std::time::Duration::from_secs(60));
    }
}
