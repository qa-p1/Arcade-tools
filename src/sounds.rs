//! Tools' sounds (Link SPEC §8.8): one for an install, update or rollback the
//! user started, one for a new update notice, and the suite-wide Sounds switch
//! that every Arcade app reads from `sound.json` beside the Link registry.

use crate::manager::Operation;
use crate::paths::Paths;
use crate::{Error, Result};
use arcade_link::sound::{Sounds, SuitePrefs};
use serde::{Deserialize, Serialize};

/// What the Settings tab shows and sets for every Arcade app at once.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SuiteSound {
    pub enabled: bool,
    pub volume: u8,
    pub frequent: bool,
}

/// The event for a finished operation. A cancel is the user's own choice and
/// removals and adoptions are housekeeping, so those are silent.
pub fn operation_event(operation: Operation, result: &Result<String>) -> Option<&'static str> {
    match (operation, result) {
        (Operation::Uninstall | Operation::Adopt, _) => None,
        (_, Err(error)) if error.code == "cancelled" => None,
        (_, Err(_)) => Some("tools.fail"),
        (Operation::Rollback, Ok(_)) => Some("tools.rollback"),
        (Operation::Install | Operation::Update | Operation::Repair, Ok(_)) => Some("tools.done"),
    }
}

/// Plays [`operation_event`] for a finished operation.
pub fn operation_finished(sounds: &Sounds, operation: Operation, result: &Result<String>) {
    if let Some(event) = operation_event(operation, result) {
        sounds.play(event);
    }
}

/// The event for an update check: only newly announced updates make a sound,
/// once per check however many there are.
pub fn updates_event(newly_announced: usize) -> Option<&'static str> {
    (newly_announced > 0).then_some("tools.available")
}

/// The suite value every app follows unless it has its own setting.
pub fn suite(paths: &Paths) -> SuiteSound {
    let p = SuitePrefs::load(&paths.link);
    SuiteSound {
        enabled: p.enabled,
        volume: p.volume.min(100),
        frequent: p.frequent,
    }
}

/// Saves the suite value; fields from newer versions are kept.
pub fn set_suite(paths: &Paths, value: SuiteSound) -> Result<()> {
    let mut p = SuitePrefs::load(&paths.link);
    p.enabled = value.enabled;
    p.volume = value.volume.min(100);
    p.frequent = value.frequent;
    p.save(&paths.link)
        .map_err(|e| Error::new("sound", format!("Saving sound settings: {e}")))
}
