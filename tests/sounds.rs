//! Tools' sounds: update and install results, the update notice, and the
//! suite-wide Sounds switch every Arcade app reads (Link SPEC §8.8).
use arcade_link::sound::testing::Recorder;
use arcade_link::sound::{Options, OsGates, Sounds, SuitePrefs};
use arcade_tools_core::manager::Operation;
use arcade_tools_core::paths::Paths;
use arcade_tools_core::sounds::{self, SuiteSound};
use arcade_tools_core::Error;
use std::time::{Duration, Instant};

fn paths(tag: &str) -> (tempfile::TempDir, Paths) {
    let dir = tempfile::Builder::new()
        .prefix(&format!("tools-sounds-{tag}"))
        .tempdir()
        .unwrap();
    let paths = Paths::under(dir.path());
    (dir, paths)
}

fn recorder(paths: &Paths) -> (Recorder, Sounds) {
    let rec = Recorder::default();
    let options = Options {
        started: Instant::now() - Duration::from_secs(5),
        os: OsGates::default,
        ..Options::default()
    };
    let s = Sounds::with("arcade.tools", &paths.link, Box::new(rec.clone()), options);
    (rec, s)
}

fn clips(rec: &Recorder) -> Vec<String> {
    rec.events().into_iter().map(|e| e.0).collect()
}

#[test]
fn update_success_plays_done() {
    let (_d, p) = paths("done");
    let (rec, s) = recorder(&p);
    sounds::operation_finished(&s, Operation::Update, &Ok("1.2.0".into()));
    s.sync();
    assert_eq!(clips(&rec), ["success"]);
    assert_eq!(
        sounds::operation_event(Operation::Install, &Ok(String::new())),
        Some("tools.done")
    );
    assert_eq!(
        sounds::operation_event(Operation::Rollback, &Ok(String::new())),
        Some("tools.rollback")
    );
}

#[test]
fn failed_update_plays_fail() {
    let (_d, p) = paths("fail");
    let (rec, s) = recorder(&p);
    sounds::operation_finished(
        &s,
        Operation::Update,
        &Err(Error::new("download", "Offline.")),
    );
    s.sync();
    assert_eq!(clips(&rec), ["error"]);
    // Cancelling is the user's own choice, not a failure; removals are silent.
    assert_eq!(
        sounds::operation_event(
            Operation::Update,
            &Err(Error::new("cancelled", "Cancelled."))
        ),
        None
    );
    assert_eq!(
        sounds::operation_event(Operation::Uninstall, &Ok(String::new())),
        None
    );
}

#[test]
fn check_for_updates_is_silent() {
    assert_eq!(sounds::updates_event(0), None);
    assert_eq!(sounds::updates_event(2), Some("tools.available"));
}

#[test]
fn suite_switch_writes_sound_json() {
    let (_d, p) = paths("suite");
    assert_eq!(
        sounds::suite(&p),
        SuiteSound {
            enabled: true,
            volume: 60,
            frequent: true
        }
    );
    sounds::set_suite(
        &p,
        SuiteSound {
            enabled: false,
            volume: 140,
            frequent: false,
        },
    )
    .unwrap();
    let saved = SuitePrefs::load(&p.link);
    assert!(!saved.enabled && !saved.frequent);
    assert_eq!(saved.volume, 100, "volume is clamped to 0–100");
    assert!(p.link.sound_prefs().is_file());
    assert_eq!(
        sounds::suite(&p),
        SuiteSound {
            enabled: false,
            volume: 100,
            frequent: false
        }
    );
}
