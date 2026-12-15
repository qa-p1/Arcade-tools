use super::*;

impl Manager {
    pub(super) fn cached_checksum(&self, path: &Path) -> Result<String> {
        let before = Fingerprint::of(path)?;
        if let Some((seen, hash)) = self
            .hashes
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(path)
        {
            if *seen == before {
                return Ok(hash.clone());
            }
        }
        let hash = checksum(path)?;
        // Only cache when nothing changed while hashing.
        if Fingerprint::of(path).is_ok_and(|after| after == before) {
            self.hashes
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .insert(path.to_path_buf(), (before, hash.clone()));
        }
        Ok(hash)
    }
    pub(super) fn write(&self, path: &std::path::Path, value: &impl Serialize) -> Result<()> {
        self.paths.guard(path)?;
        arcade_link::paths::write_atomic(path, &serde_json::to_vec_pretty(value)?, true)?;
        Ok(())
    }
    /// Read an installation record on a worker thread; no network work.
    pub fn record(&self, id: &str) -> Result<Option<Record>> {
        manager_id(id)?;
        let supplemental = match fs::read(self.paths.state().join(format!("{id}.json"))) {
            Ok(bytes) => {
                let record: Record = serde_json::from_slice(&bytes)?;
                if record.id != id {
                    return Err(Error::new(
                        "state",
                        "Installed record has a mismatched app ID.",
                    ));
                }
                Some(record)
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
            Err(e) => return Err(e.into()),
        };
        if let Some(receipt) = self.receipt(id)? {
            if receipt.method == InstallMethod::Dev {
                return Ok(None);
            }
            let executable = installation::executable(&self.paths, &receipt);
            if let Some(mut record) = supplemental {
                // Keep release hashes/rollback metadata when the app rewrites
                // only its build suffix, but never trust changed executable bytes.
                // Build metadata (Wheel's "0.3.1+build.56" release vs its "0.3.1"
                // receipt) reaches the hash on every list/Home refresh, so the
                // hash is cached until the file's size, times or inode change.
                // The hash decides even at an equal version: every rc of a release carries the same version, and a
                // hand-installed rc over one Tools installed kept the older package hash, so the published build was
                // offered as "1.0.1 → 1.0.1" (D38). A file that can't be hashed (missing: needs repair) and a record
                // without a hash fall back to the version.
                let same_bytes = match self.cached_checksum(&executable) {
                    Ok(hash) if !record.executable_sha256.is_empty() => {
                        hash == record.executable_sha256
                    }
                    _ => record.version == receipt.version,
                };
                if !crate::release::versions_match(
                    &record.version,
                    &receipt.version,
                    record.channel,
                ) || !same_bytes
                    // An rc installed under the test override is recorded as Test; its receipt says stable, as Test is
                    // never stored (D5). Compared as stored, so its package hash stays and the next rc is offered (D36).
                    || record.channel.stored().as_str() != receipt.channel
                    || record
                        .executable
                        .as_ref()
                        .is_some_and(|path| path != &executable)
                {
                    record.version = receipt.version.clone();
                    record.channel = receipt_channel(&receipt)?;
                    record.package = None;
                    // Bytes changed outside Tools come from an unknown package: no hash, so an equal version is
                    // not offered over them.
                    record.sha256 = String::new();
                    record.executable_sha256 =
                        self.cached_checksum(&executable).unwrap_or_default();
                }
                record.executable = Some(executable);
                return Ok(Some(record));
            }
            return Ok(Some(self.record_from_receipt(&receipt)?));
        }
        // An app that installed itself and then uninstalled itself (its own
        // menu entry or --uninstall) removed its receipt and executable: it is
        // not installed, not "needs repair".
        if supplemental
            .as_ref()
            .is_some_and(|record| self.uninstalled_by_app(record))
        {
            return Ok(None);
        }
        Ok(supplemental)
    }
    pub(super) fn uninstalled_by_app(&self, record: &Record) -> bool {
        record.installed_by_app && !self.executable(record).exists()
    }
    /// Read a validated Link receipt on a worker; no migration or writes.
    pub fn receipt(&self, id: &str) -> Result<Option<Receipt>> {
        manager_id(id)?;
        self.paths.guard_receipt(id)?;
        Ok(Store::new(&self.paths.link).read(id)?)
    }
    pub(super) fn record_from_receipt(&self, receipt: &Receipt) -> Result<Record> {
        let executable = installation::executable(&self.paths, receipt);
        let kind = match receipt.method {
            InstallMethod::Appimage => Kind::Appimage,
            InstallMethod::MacosBundle => Kind::Dmg,
            InstallMethod::Tarball => Kind::Tarball,
            InstallMethod::WindowsInstaller => {
                windows_kind(receipt.integration.uninstaller.as_deref())
            }
            _ => match Os::current() {
                Os::Linux => Kind::Appimage,
                Os::Windows => windows_kind(receipt.integration.uninstaller.as_deref()),
                Os::Macos => Kind::Dmg,
            },
        };
        let executable_sha256 = self.cached_checksum(&executable).unwrap_or_default();
        Ok(Record {
            id: receipt.id.clone(),
            version: receipt.version.clone(),
            channel: receipt_channel(receipt)?,
            kind,
            sha256: package_hash(kind, &executable_sha256),
            executable_sha256,
            last_mode: None,
            executable: Some(executable),
            package: None,
            installed_by_app: true,
        })
    }
    pub(super) fn executable(&self, record: &Record) -> PathBuf {
        record.executable.clone().unwrap_or_else(|| {
            self.paths
                .executable(&record.id, Os::current(), record.kind == Kind::Tarball)
        })
    }
    pub(super) fn class(
        &self,
        id: &str,
        registry: &Registry,
        receipt: Option<&Receipt>,
    ) -> Result<InstallationClass> {
        let dev = registry.additions(id).and_then(|extra| extra.install)
            == Some(InstallMethod::Dev)
            || registry.get(id).is_some_and(|peer| {
                arcade_link::install::is_dev_build(Path::new(&peer.executable))
            })
            || receipt.is_some_and(|receipt| {
                receipt.method == InstallMethod::Dev
                    || arcade_link::install::is_dev_build(&receipt.path)
            });
        if dev {
            return Ok(InstallationClass::Dev);
        }
        Ok(match receipt.map(|r| r.managed_by) {
            Some(ManagedBy::Tools) => InstallationClass::Managed,
            Some(ManagedBy::SelfManaged) => InstallationClass::SelfInstalled,
            None if self.paths.state().join(format!("{id}.json")).is_file()
                && self.record(id)?.is_some() =>
            {
                InstallationClass::LegacyManaged
            }
            None => InstallationClass::Manual,
        })
    }
    /// Classify registry installs for the adoption dialog on a worker. Dev builds
    /// are launchable but never eligible for any installation mutation.
    pub fn adoptions(&self) -> Result<Vec<Adoption>> {
        let registry = Registry::load(&self.paths.link);
        let mut result = Vec::new();
        for id in self.app_ids().iter().map(String::as_str) {
            let peer = registry.get(id);
            let receipt = self.receipt(id)?;
            let Some((executable, version)) = peer
                .map(|peer| (PathBuf::from(&peer.executable), peer.version.clone()))
                .or_else(|| {
                    receipt.as_ref().map(|receipt| {
                        (
                            installation::executable(&self.paths, receipt),
                            receipt.version.clone(),
                        )
                    })
                })
            else {
                continue;
            };
            let class = self.class(id, &registry, receipt.as_ref())?;
            let can_adopt = matches!(
                class,
                InstallationClass::Manual | InstallationClass::SelfInstalled
            );
            result.push(Adoption {
                id: id.to_string(),
                class,
                executable,
                version,
                can_adopt,
                reason: if class == InstallationClass::Dev {
                    Some("Development build; Arcade Tools will never modify it.".into())
                } else {
                    None
                },
            });
        }
        Ok(result)
    }
    /// Read one-step rollback metadata on a worker, without network or mutation.
    pub fn rollback_version(&self, id: &str) -> Result<Option<String>> {
        Ok(self.rollback_record(id)?.map(|record| record.version))
    }
    /// The kept build's rc label ("1.0.1-rc.3"), when its version alone doesn't tell it from the installed one (D43).
    pub fn rollback_build(&self, id: &str) -> Result<Option<String>> {
        Ok(self.rollback_record(id)?.as_ref().and_then(build_label))
    }
    fn rollback_record(&self, id: &str) -> Result<Option<Record>> {
        manager_id(id)?;
        // A kept copy of the build that is installed now is nothing to go back to. It happens when Tools is killed
        // between installing an update and keeping the replaced build: the copy from an earlier operation stays, and
        // the page offered "Roll back to v1.0.0" on 1.0.0 (DECISIONS.md D33).
        let current = self.record(id)?.map(|record| record.executable_sha256);
        Ok(PreviousInstallation::read(&self.paths, id)?
            .filter(|previous| previous.pointer(&self.paths).is_some())
            .filter(|previous| {
                current.as_deref() != Some(previous.record.executable_sha256.as_str())
            })
            .map(|previous| previous.record))
    }
    /// Disk/optional IPC work on a worker thread; no network refresh.
    pub fn list(&self, probe: bool) -> Result<Vec<AppView>> {
        self.list_catalog(probe, false)
    }
    pub fn tools_view(&self) -> Result<Option<AppView>> {
        Ok(self
            .list_catalog(false, true)?
            .into_iter()
            .find(|app| app.id == ids::TOOLS))
    }
    pub(super) fn list_catalog(&self, probe: bool, include_tools: bool) -> Result<Vec<AppView>> {
        let registry = Registry::load(&self.paths.link);
        let prefs = self.preferences()?;
        let mut catalog = self.catalog()?;
        if include_tools {
            if let Some(tools) = catalog.install_entry(ids::TOOLS) {
                catalog.apps.push(tools);
            }
        }
        // Programs that run, read once and only when an app's card may need "Starting…".
        let mut programs: Option<Vec<PathBuf>> = None;
        catalog.apps.iter().map(|app| {
            let id = app.id.as_str();
            let record = if app.supported_install() { self.record(id)? } else { None };
            let receipt = if app.supported_install() { self.receipt(id)? } else { None };
            // Tools installs itself (its receipt says SelfManaged) and updates itself, so its own view counts as
            // managed, as the self-update and auto-update checks already do. Without this the tray counted Tools'
            // update but the Updates page and Home hid it, and Tools had no way to update itself.
            let class = self.class(id, &registry, receipt.as_ref())?;
            let peer = registry.get(id);
            let executable = record.as_ref().map(|r| self.executable(r)).or_else(|| peer.map(|m| PathBuf::from(&m.executable)));
            let running = probe && Client::connect(&self.paths.link, id, &me()).is_ok();
            let starting = probe && !running && peer.is_none_or(|m| m.settings.link_enabled) && executable.as_ref().is_some_and(|exe| {
                let exe = std::fs::canonicalize(exe).unwrap_or_else(|_| exe.clone());
                programs.get_or_insert_with(running_programs).iter().any(|p| p.starts_with(&exe))
            });
            let healthy = executable.as_ref().is_some_and(|p| p.is_file());
            let reason = if class == InstallationClass::Dev { Some("Development build; launch is available, installation changes are disabled.".into()) }
                else if super::adopts_on_update(id, class) && (peer.is_some() || receipt.is_some()) { Some("Installed outside Arcade Tools. Updating it lets Tools manage it from then on.".into()) }
                else if id != ids::TOOLS && matches!(class, InstallationClass::Manual | InstallationClass::SelfInstalled) && (peer.is_some() || receipt.is_some()) { Some("Installed outside Arcade Tools. Choose “Let Tools manage it” to enable updates.".into()) }
                else if peer.is_some_and(|m| !m.settings.link_enabled) { Some("Arcade Link is disabled in this app. Close it before changing its installation.".into()) }
                else if record.is_some() && !healthy { Some("Installed executable is missing. Choose Repair.".into()) }
                else { record.as_ref().and_then(first_update_rollback_notice).map(str::to_owned) };
            Ok(AppView { id: id.to_string(), name: app.name.clone(), pitch: app.pitch.clone(), tagline: app.display_tagline(), releases_url: app.releases_url(),
                version: record.as_ref().map(|r| r.version.clone()).or_else(|| peer.map(|m| m.version.clone())), managed: matches!(class, InstallationClass::Managed | InstallationClass::LegacyManaged) || (id == ids::TOOLS && class == InstallationClass::SelfInstalled), installed: healthy,
                running, starting, on_demand: !app.resident || crate::apps::on_demand(id), channel: prefs.channels.get(id).copied().or(record.as_ref().map(|r| r.channel)).unwrap_or_default(),
                installed_channel: record.as_ref().map(|r| r.channel).or_else(|| receipt.as_ref().and_then(|r| receipt_channel(r).ok())), healthy,
                start_at_login: platform::autostart_enabled(&self.paths, id), login_supported: app.supported_install() && platform::login_supported(id, Os::current()), executable: executable.map(|p| p.display().to_string()),
                data_folders: self.paths.data_folders(id, Os::current()).iter().map(|p| p.display().to_string()).collect(), reason,
                description: app.description.clone(), category: app.category.clone(), icon: app.icon.clone(),
                platforms: app.platforms.clone(), min_tools: app.min_tools.clone(), install_reason: app.install_reason.clone(),
                install_supported: app.supported_install(), installation_class: class, adopts_on_update: super::adopts_on_update(id, class), rollback_version: if app.supported_install() { self.rollback_version(id)? } else { None },
                rollback_build: if app.supported_install() { self.rollback_build(id)? } else { None },
                withdrawn: record.as_ref().and_then(|r| r.package.as_ref()?.tag.as_deref()).and_then(|tag| app.withdrawn_reason(tag)).map(str::to_owned) })
        }).collect()
    }
}
/// The executables of the processes that run now (canonical paths). An AppImage's runtime process runs the AppImage
/// file itself; a macOS app's program sits inside the `.app` the record points at, hence `starts_with` above.
fn running_programs() -> Vec<PathBuf> {
    use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};
    let mut system = System::new();
    system.refresh_processes_specifics(
        ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::nothing()
            .with_exe(UpdateKind::OnlyIfNotSet)
            .without_tasks(),
    );
    system
        .processes()
        .values()
        .filter_map(|p| p.exe())
        .map(|p| std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf()))
        .collect()
}
/// The release tag of a record's package without its "v", when it says more than the version: "1.0.1-rc.4" for an
/// rc of 1.0.1, none for the 1.0.1 release itself (D43).
pub(crate) fn build_label(record: &Record) -> Option<String> {
    tag_label(&record.version, record.package.as_ref()?.tag.as_deref()?)
}
pub(crate) fn tag_label(version: &str, tag: &str) -> Option<String> {
    let build = tag.strip_prefix('v').unwrap_or(tag);
    (build != version && build.starts_with(version)).then(|| build.to_owned())
}
/// The hash of the package an app installed itself from, when Tools has no record of it. An AppImage installs by
/// copying itself, so its executable is the package, byte for byte, and every rc of a release has the same version:
/// without this hash an installed rc never saw the next one (D16). Other kinds unpack an installer, so their package
/// hash is unknown until Tools installs them.
fn package_hash(kind: Kind, executable_sha256: &str) -> String {
    if kind == Kind::Appimage {
        executable_sha256.to_owned()
    } else {
        String::new()
    }
}
