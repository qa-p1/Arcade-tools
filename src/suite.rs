//! Suite-wide pieces Tools 1.3 adds without Tauri (plan moves 1, 7, 8 and 11): the window's first-frame record
//! (PERF-3), the first-run tour's reading of `shortcut.used`, the macOS Option+Command offer and the What's new
//! version. Each is plain data so it is tested here, not in the desktop shell.
use crate::shortcut_control;
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::VecDeque;

/// How many recent shows the p95 covers (PERF-3: "p95 over the last 20 shows").
pub const FIRST_FRAME_WINDOW: usize = 20;

/// Milliseconds from a request to show the window to its first painted frame, for `app.status`'s
/// `status.firstFrameMs = {last, p95, samples}`.
#[derive(Debug, Clone, Default)]
pub struct FirstFrameStats {
    recent: VecDeque<u32>,
}

impl FirstFrameStats {
    pub fn record(&mut self, ms: u32) {
        if self.recent.len() == FIRST_FRAME_WINDOW {
            self.recent.pop_front();
        }
        self.recent.push_back(ms);
    }

    pub fn last(&self) -> Option<u32> {
        self.recent.back().copied()
    }

    /// Nearest-rank p95 of the recent shows; `None` before the first.
    pub fn p95(&self) -> Option<u32> {
        if self.recent.is_empty() {
            return None;
        }
        let mut sorted: Vec<u32> = self.recent.iter().copied().collect();
        sorted.sort_unstable();
        let rank = (sorted.len() * 95).div_ceil(100).max(1);
        sorted.get(rank - 1).copied()
    }

    pub fn to_json(&self) -> Value {
        json!({"last": self.last(), "p95": self.p95(), "samples": self.recent.len()})
    }
}

/// The event an app sends when its own global shortcut fires (Link 1.4 suite events).
pub const SHORTCUT_USED: &str = "shortcut.used";

/// Whether an app's manifest announces `shortcut.used`; older apps don't, and the tour falls back to Try it.
pub fn announces_shortcut_used(document: &arcade_link::manifest::ManifestDocument) -> bool {
    document
        .additions
        .events
        .iter()
        .any(|event| event.id == SHORTCUT_USED)
}

/// Reads one notification from `app`'s connection. Returns the shortcut id when it is that app's `shortcut.used`;
/// anything else, or a malformed id, is ignored. What a peer sends is data: the id is only compared, never run.
pub fn shortcut_used(method: Option<&str>, params: &Value, app: &str) -> Option<String> {
    if method != Some("app.event")
        || params["app"].as_str() != Some(app)
        || params["event"].as_str() != Some(SHORTCUT_USED)
    {
        return None;
    }
    let id = params["data"]["text"].as_str()?;
    let valid = !id.is_empty()
        && id.len() <= 64
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'));
    valid.then(|| id.to_owned())
}

/// One shortcut the macOS Option+Command offer would move.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FamilyChange {
    pub app: String,
    pub name: String,
    pub shortcut: String,
    pub title: String,
    pub from: String,
    pub to: String,
}

/// Look's key on macOS: Option+Command+Space opens Finder's search window.
const LOOK_MAC_KEY: &str = "Alt+Super+Y";

/// The Option+Command set for the user's current Ctrl+Option shortcuts (plan move 8): every rebindable app shortcut
/// that is exactly Ctrl+Alt plus a key moves to Alt+Super (Option+Command) with the same key, Look to
/// Option+Command+Y. A shortcut whose new chord clashes with anything in the index, or that is Ctrl+Option+Space
/// outside Look, stays as it is. Tools' own sheet shortcut is left alone.
pub fn option_command_plan(index: &Value) -> Vec<FamilyChange> {
    let mut changes = Vec::new();
    for shortcut in index["arcade"].as_array().into_iter().flatten() {
        let (Some(app), Some(id)) = (shortcut["app"].as_str(), shortcut["id"].as_str()) else {
            continue;
        };
        if app == arcade_link::ids::TOOLS || shortcut["rebindable"].as_bool() == Some(false) {
            continue;
        }
        let Some(from) = shortcut["keys"]
            .as_array()
            .and_then(|keys| keys.first())
            .and_then(Value::as_str)
        else {
            continue;
        };
        let Ok(canonical) = arcade_link::accelerator::normalize(from) else {
            continue;
        };
        let Some(key) = canonical.strip_prefix("Ctrl+Alt+") else {
            continue;
        };
        if key.contains('+') {
            continue;
        }
        let to = if app == arcade_link::ids::LOOK {
            LOOK_MAC_KEY.to_owned()
        } else if key == "Space" {
            continue;
        } else {
            format!("Alt+Super+{key}")
        };
        if shortcut_control::validate(index, app, id, &to).is_err() {
            continue;
        }
        changes.push(FamilyChange {
            app: app.into(),
            name: shortcut["name"].as_str().unwrap_or(app).into(),
            shortcut: id.into(),
            title: shortcut["title"].as_str().unwrap_or(id).into(),
            from: canonical,
            to,
        });
    }
    changes
}

/// `"1.3"` for `"1.3.0"` or `"1.3.0-rc.1"`: What's new appears once per minor release.
pub fn minor_version(version: &str) -> Option<String> {
    let mut parts = version.split(['.', '-', '+']);
    let major = parts.next()?.parse::<u64>().ok()?;
    let minor = parts.next()?.parse::<u64>().ok()?;
    Some(format!("{major}.{minor}"))
}

/// This Tools' minor release.
pub fn current_minor() -> String {
    minor_version(env!("CARGO_PKG_VERSION")).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_frame_keeps_the_last_twenty_and_reports_p95() {
        let mut stats = FirstFrameStats::default();
        assert_eq!(
            stats.to_json(),
            json!({"last": null, "p95": null, "samples": 0})
        );
        stats.record(40);
        assert_eq!(
            stats.to_json(),
            json!({"last": 40, "p95": 40, "samples": 1})
        );
        for ms in 1..=25 {
            stats.record(ms * 10);
        }
        // 6..=25 remain: 60..=250; nearest rank 19 of 20 is 240.
        assert_eq!(
            stats.to_json(),
            json!({"last": 250, "p95": 240, "samples": 20})
        );
    }

    #[test]
    fn only_that_apps_shortcut_used_with_a_plain_id_counts() {
        let event = |app: &str, event: &str, text: Value| json!({"app": app, "event": event, "data": {"text": text}});
        let find = "arcade.find";
        assert_eq!(
            shortcut_used(
                Some("app.event"),
                &event(find, SHORTCUT_USED, json!("show")),
                find
            ),
            Some("show".into())
        );
        assert_eq!(
            shortcut_used(
                Some("job.done"),
                &event(find, SHORTCUT_USED, json!("show")),
                find
            ),
            None
        );
        assert_eq!(
            shortcut_used(
                Some("app.event"),
                &event("arcade.box", SHORTCUT_USED, json!("show")),
                find
            ),
            None,
            "another app's event"
        );
        assert_eq!(
            shortcut_used(
                Some("app.event"),
                &event(find, "file.found", json!("show")),
                find
            ),
            None
        );
        for bad in [
            json!(""),
            json!(7),
            json!("a b"),
            json!("x".repeat(65)),
            json!("../x/y"),
        ] {
            assert_eq!(
                shortcut_used(
                    Some("app.event"),
                    &event(find, SHORTCUT_USED, bad.clone()),
                    find
                ),
                None,
                "{bad}"
            );
        }
    }

    #[test]
    fn the_event_is_read_from_the_manifest() {
        let mut document: arcade_link::manifest::ManifestDocument =
            arcade_link::manifest::Manifest::new("arcade.find", "1.2.0", "/x/find").into();
        assert!(!announces_shortcut_used(&document));
        document.additions.events = serde_json::from_value(json!([
            {"id": "file.found", "title": "File found"},
            {"id": "shortcut.used", "title": "Find shortcut pressed"}
        ]))
        .unwrap();
        assert!(announces_shortcut_used(&document));
    }

    fn index(arcade: Value) -> Value {
        json!({"schema": 1, "os": "macos", "apps": [], "arcade": arcade,
               "wm": {"name": "", "configKind": "", "groups": [], "warnings": []}, "conflicts": []})
    }
    fn entry(app: &str, id: &str, keys: &str) -> Value {
        json!({"app": app, "name": app, "id": id, "title": id, "keys": [keys], "display": [keys], "rebindable": true})
    }

    #[test]
    fn option_command_moves_ctrl_option_shortcuts_and_look_to_y() {
        let plan = option_command_plan(&index(json!([
            entry("arcade.find", "show", "Ctrl+Alt+F"),
            entry("arcade.look", "preview", "Ctrl+Alt+Space"),
            entry("arcade.box", "show", "Ctrl+Alt+Space"),
            entry("arcade.lens", "capture", "Ctrl+Alt+Shift+L"),
            entry("arcade.wheel", "show", "Super+W"),
            entry("arcade.tools", "shortcuts", "Ctrl+Alt+Slash"),
        ])));
        let moves: Vec<_> = plan
            .iter()
            .map(|c| (c.app.as_str(), c.from.as_str(), c.to.as_str()))
            .collect();
        assert_eq!(
            moves,
            [
                ("arcade.find", "Ctrl+Alt+F", "Alt+Super+F"),
                ("arcade.look", "Ctrl+Alt+Space", "Alt+Super+Y"),
            ]
        );
    }

    #[test]
    fn option_command_skips_a_clash_and_fixed_shortcuts() {
        let mut fixed = entry("arcade.shelf", "show", "Ctrl+Alt+S");
        fixed["rebindable"] = json!(false);
        let plan = option_command_plan(&index(json!([
            entry("arcade.find", "show", "Ctrl+Alt+F"),
            entry("arcade.clipboard", "history", "Alt+Super+F"),
            fixed,
        ])));
        assert!(plan.is_empty(), "{plan:?}");
    }

    #[test]
    fn minor_versions() {
        assert_eq!(minor_version("1.3.0").as_deref(), Some("1.3"));
        assert_eq!(minor_version("1.3.0-rc.2").as_deref(), Some("1.3"));
        assert_eq!(minor_version("12.40.1+build").as_deref(), Some("12.40"));
        assert_eq!(minor_version("garbage"), None);
        assert_eq!(current_minor(), "1.3");
    }
}
