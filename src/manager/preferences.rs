use super::*;

impl Manager {
    /// Read persisted preferences on a worker thread; no network work.
    pub fn preferences(&self) -> Result<Preferences> {
        let path = self.paths.state().join("preferences.json");
        let mut prefs: Preferences = match fs::read(&path) {
            Ok(bytes) => serde_json::from_slice(&bytes)?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Preferences::default()),
            Err(e) => return Err(e.into()),
        };
        prefs.schema = prefs.schema.max(PREFERENCES_SCHEMA);
        Ok(prefs)
    }
    pub(super) fn save_preferences(&self, prefs: &Preferences) -> Result<()> {
        // A restored 0.x backup carries no schema; what is written always does.
        let prefs = Preferences {
            schema: prefs.schema.max(PREFERENCES_SCHEMA),
            ..prefs.clone()
        };
        self.write(&self.paths.state().join("preferences.json"), &prefs)
    }
    pub fn validate_preferences(&self, prefs: &Preferences) -> Result<()> {
        if !matches!(prefs.theme.as_str(), "system" | "light" | "dark") {
            return Err(Error::new("preferences", "Unknown theme."));
        }
        for id in prefs
            .channels
            .keys()
            .chain(prefs.updates.auto_update.keys())
        {
            manager_id(id)?;
        }
        Ok(())
    }
    pub fn restore_preferences(&self, prefs: &Preferences) -> Result<()> {
        let _lock = self.lock()?;
        self.validate_preferences(prefs)?;
        self.save_preferences(prefs)
    }
    pub fn set_notifications(&self, enabled: bool) -> Result<()> {
        let _lock = self.lock()?;
        let mut prefs = self.preferences()?;
        prefs.notifications_enabled = enabled;
        self.save_preferences(&prefs)
    }
    pub fn set_theme(&self, theme: &str) -> Result<()> {
        let _lock = self.lock()?;
        let mut prefs = self.preferences()?;
        prefs.theme = theme.into();
        self.validate_preferences(&prefs)?;
        self.save_preferences(&prefs)
    }
    pub fn complete_onboarding(&self) -> Result<()> {
        let _lock = self.lock()?;
        let mut prefs = self.preferences()?;
        prefs.onboarding_complete = true;
        self.save_preferences(&prefs)
    }
    /// Persist a channel selection on a worker thread; no network work.
    pub fn set_channel(&self, id: &str, channel: Channel) -> Result<()> {
        manager_id(id)?;
        if channel == Channel::Test {
            return Err(Error::new(
                "invalid",
                "The test channel is only for release testing (ARCADE_TOOLS_CHANNEL_OVERRIDE=test).",
            ));
        }
        let _lock = self.lock()?;
        let mut prefs = self.preferences()?;
        prefs.channels.insert(id.into(), channel);
        self.save_preferences(&prefs)
    }
    /// Persist Link enablement on a worker thread; no IPC/network work.
    pub fn set_link(&self, enabled: bool) -> Result<()> {
        let _lock = self.lock()?;
        let mut prefs = self.preferences()?;
        prefs.link_enabled = enabled;
        self.save_preferences(&prefs)
    }
    /// Persist scheduler opt-in on a worker thread. No network work is started.
    pub fn set_updates_enabled(&self, enabled: bool) -> Result<()> {
        let _lock = self.lock()?;
        let mut prefs = self.preferences()?;
        prefs.updates.enabled = enabled;
        self.save_preferences(&prefs)
    }
    /// Persist per-app auto-update opt-in on a worker thread. No installation.
    pub fn set_auto_update(&self, id: &str, enabled: bool) -> Result<()> {
        manager_id(id)?;
        let _lock = self.lock()?;
        let mut prefs = self.preferences()?;
        prefs.updates.auto_update.insert(id.into(), enabled);
        self.save_preferences(&prefs)
    }
    /// Quiet updates and What's new for someone who starts with this Tools: with no preferences yet and no app
    /// installed (Tools' own receipt aside), apps update themselves while idle unless turned off, this release's
    /// What's new counts as seen, and the macOS Option+Command offer is not needed (each app defaults to it there).
    /// Anyone who already has preferences or apps keeps every setting. Returns whether it seeded.
    pub fn seed_first_run(&self) -> Result<bool> {
        let _lock = self.lock()?;
        if self.paths.state().join("preferences.json").exists() || self.has_app_receipts() {
            return Ok(false);
        }
        let mut prefs = Preferences::default();
        prefs.updates.auto_update_default = true;
        prefs.whats_new_seen = Some(crate::suite::current_minor());
        prefs.mac_shortcuts.offered = true;
        self.save_preferences(&prefs)?;
        Ok(true)
    }
    fn has_app_receipts(&self) -> bool {
        let store = Store::new(&self.paths.link);
        let Ok(entries) = fs::read_dir(store.dir()) else {
            return false;
        };
        entries.flatten().any(|entry| {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            name.ends_with(".json") && name != format!("{}.json", ids::TOOLS)
        })
    }
    /// The What's new card for `minor` was seen or dismissed.
    pub fn set_whats_new_seen(&self, minor: &str) -> Result<()> {
        if crate::suite::minor_version(minor).as_deref() != Some(minor) {
            return Err(Error::new("preferences", "Unknown version."));
        }
        let _lock = self.lock()?;
        let mut prefs = self.preferences()?;
        prefs.whats_new_seen = Some(minor.into());
        self.save_preferences(&prefs)
    }
    /// Saves the tour's progress: apps done (confirmed or skipped) and whether it ended.
    pub fn set_tour(&self, done: Vec<String>, finished: bool) -> Result<()> {
        for id in &done {
            manager_id(id)?;
        }
        let _lock = self.lock()?;
        let mut prefs = self.preferences()?;
        let mut done = done;
        done.sort();
        done.dedup();
        prefs.tour = TourProgress { finished, done };
        self.save_preferences(&prefs)
    }
    /// Records the answer to the macOS Option+Command offer and, when applied, the accelerators to put back.
    pub fn set_mac_shortcuts(&self, previous: BTreeMap<String, String>) -> Result<()> {
        for (key, accelerator) in &previous {
            let (app, shortcut) = key
                .split_once('/')
                .ok_or_else(|| Error::new("preferences", "Unknown shortcut."))?;
            manager_id(app)?;
            if shortcut.is_empty() || arcade_link::accelerator::normalize(accelerator).is_err() {
                return Err(Error::new("preferences", "Unknown shortcut."));
            }
        }
        let _lock = self.lock()?;
        let mut prefs = self.preferences()?;
        prefs.mac_shortcuts = MacShortcuts {
            offered: true,
            previous,
        };
        self.save_preferences(&prefs)
    }
}
