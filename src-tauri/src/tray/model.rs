//! A cached model shared by SNI and the native Tauri renderer.

use super::settings::Preferences;
use arcade_link::manifest::{ids, ManifestDocument, MenuKind};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum PeerCommand {
    Open,
    Settings,
    Restart,
    Quit,
    Extra(String),
    /// Arcade Control's `control.show` at a page (its Updates page for the system updates entry).
    ControlPage(String),
}

/// Apps that run on demand (ARCADE_APP.md on-demand profile): no tray icon of their own and nothing to keep
/// running, so the menu opens them and never says "Not running" or offers to start them. Control, and any
/// catalog app whose entry says `resident: false` (`arcade_tools_core::apps::on_demand`).
fn on_demand(id: &str) -> bool {
    arcade_tools_core::apps::on_demand(id)
}

impl PeerCommand {
    pub fn call(&self) -> (&'static str, Value) {
        match self {
            Self::Open => ("app.activate", json!({})),
            Self::Settings => ("app.settings", json!({})),
            Self::Restart => ("app.restart", json!({"mode":"normal"})),
            Self::Quit => ("app.quit", json!({})),
            Self::Extra(id) => ("app.menu.invoke", json!({"id":id})),
            Self::ControlPage(page) => (
                "invoke",
                serde_json::to_value(
                    arcade_link::InvokeRequest::new("control.show", ids::TOOLS)
                        .options(json!({"page": page})),
                )
                .unwrap_or_default(),
            ),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Action {
    OpenTools,
    Shortcuts,
    Updates,
    Peer { app: String, command: PeerCommand },
    Login { app: String, enabled: bool },
    StartAll,
    QuitAll,
    QuitTools,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PeerState {
    pub running: bool,
    pub busy: bool,
    pub methods: Vec<String>,
    pub login: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Item {
    Action {
        id: String,
        title: String,
        enabled: bool,
        checked: Option<bool>,
        action: Action,
    },
    Submenu {
        title: String,
        glyph: String,
        items: Vec<Item>,
    },
    Separator,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TrayModel {
    pub items: Vec<Item>,
    pub badge: bool,
}

fn item(id: &str, title: impl Into<String>, action: Action) -> Item {
    Item::Action {
        id: id.into(),
        title: title.into(),
        enabled: true,
        checked: None,
        action,
    }
}

fn peer(app: &str, title: impl Into<String>, command: PeerCommand) -> Item {
    let (method, _) = command.call();
    let suffix = match &command {
        PeerCommand::Extra(id) => id.as_str(),
        _ => method,
    };
    item(
        &format!("{app}/{suffix}"),
        title,
        Action::Peer {
            app: app.into(),
            command,
        },
    )
}

/// The Troubleshooting submenu: process controls (Restart, Start all) one level down. No glyph (an empty one).
pub const TROUBLESHOOTING: &str = "Troubleshooting";
fn troubleshooting(items: Vec<Item>) -> Item {
    Item::Submenu {
        title: TROUBLESHOOTING.into(),
        glyph: String::new(),
        items,
    }
}

impl TrayModel {
    /// Arcade Control's system update count (its daily check, `updates.json`): an entry that opens Control's
    /// Updates page, after Tools' own updates, and the dot on Tools' icon (Control SPEC §4.3).
    pub fn with_system_updates(mut self, count: usize, prefs: &Preferences) -> Self {
        if count == 0 {
            return self;
        }
        let at = self
            .items
            .iter()
            .position(|item| matches!(item, Item::Separator))
            .unwrap_or(self.items.len());
        self.items.insert(
            at,
            peer(
                ids::CONTROL,
                format!("System updates ({count})"),
                PeerCommand::ControlPage("updates".into()),
            ),
        );
        self.badge |= prefs.show_update_badge;
        self
    }

    pub fn build(
        documents: &[ManifestDocument],
        states: &BTreeMap<String, PeerState>,
        prefs: &Preferences,
        updates: usize,
        overlay: bool,
    ) -> Self {
        // The sidebar's order: Home, then Updates (with its count, like the
        // sidebar badge), then Shortcuts.
        let mut items = vec![item("tools/open", "Open Arcade Tools", Action::OpenTools)];
        if updates > 0 {
            items.push(item(
                "tools/updates",
                format!("Updates ({updates})"),
                Action::Updates,
            ));
        }
        if overlay {
            items.push(item(
                "tools/shortcuts",
                if prefs.shortcuts_enabled {
                    format!("Show shortcuts    {}", prefs.shortcut)
                } else {
                    "Show shortcuts".into()
                },
                Action::Shortcuts,
            ));
        }
        items.push(Item::Separator);
        // Every app the catalog lists (the caller passes their cards), not a compiled list: a new app appears here
        // by publishing its card and its catalog entry. Its card's name wins.
        for document in documents.iter().filter(|document| {
            ![ids::TOOLS, "arcade.helper"].contains(&document.manifest.id.as_str())
        }) {
            let id = document.manifest.id.as_str();
            let state = states.get(id).cloned().unwrap_or_default();
            let on_demand = on_demand(id);
            let name = Some(document.manifest.name.trim())
                .filter(|name| !name.is_empty())
                .unwrap_or_else(|| arcade_tools_core::apps::app_name(id));
            // Open starts an app that isn't running (Link's launch), so the menu never says whether it runs
            // (UI-3 as changed by the premium plan: the machinery stays out of sight).
            let mut children = vec![peer(id, format!("Open {name}"), PeerCommand::Open)];
            if state.running {
                if state.methods.iter().any(|m| m == "app.settings") {
                    children.push(peer(id, "Settings", PeerCommand::Settings));
                }
                for extra in &document.additions.menu {
                    if extra.kind == MenuKind::Separator {
                        children.push(Item::Separator);
                    } else {
                        let mut entry =
                            peer(id, &extra.title, PeerCommand::Extra(extra.id.clone()));
                        if let Item::Action {
                            enabled, checked, ..
                        } = &mut entry
                        {
                            *enabled = extra.enabled
                                && state.methods.iter().any(|m| m == "app.menu.invoke");
                            *checked = (extra.kind == MenuKind::Toggle)
                                .then_some(extra.checked.unwrap_or(false));
                        }
                        children.push(entry);
                    }
                }
                children.push(Item::Separator);
                // Restart lives one level down, under Troubleshooting (UI-3 as changed by the premium plan).
                if state.methods.iter().any(|m| m == "app.restart") {
                    children.push(troubleshooting(vec![peer(
                        id,
                        format!("Restart {name}"),
                        PeerCommand::Restart,
                    )]));
                }
                children.push(peer(id, format!("Quit {name}"), PeerCommand::Quit));
            } else if on_demand {
                // An on-demand app is normally not running, yet its menu matches the suite's: Open, Settings and
                // its card's extras, each of which starts it (Restart and Quit only while it runs).
                children.push(peer(id, "Settings", PeerCommand::Settings));
                for extra in &document.additions.menu {
                    if extra.kind == MenuKind::Separator {
                        children.push(Item::Separator);
                    } else if extra.kind != MenuKind::Toggle {
                        children.push(peer(id, &extra.title, PeerCommand::Extra(extra.id.clone())));
                    }
                }
            } else if let Some(login) = state.login {
                let mut entry = item(
                    &format!("{id}/login"),
                    "Start at login",
                    Action::Login {
                        app: id.into(),
                        enabled: !login,
                    },
                );
                if let Item::Action { checked, .. } = &mut entry {
                    *checked = Some(login);
                }
                children.push(entry);
            }
            let mut title = name.to_owned();
            if !state.running && !on_demand && !document.manifest.settings.link_enabled {
                // With Arcade Link off, the app may well be running; Tools just can't reach it. Whether an app
                // runs is not shown otherwise.
                title.push_str(" · Connections off");
            }
            if prefs.excluded.iter().any(|e| e == id) {
                title.push_str(" · Own icon");
            }
            items.push(Item::Submenu {
                title,
                glyph: id.into(),
                items: children,
            });
        }
        items.extend([
            Item::Separator,
            item("tools/quit-all", "Quit all Arcade apps", Action::QuitAll),
            troubleshooting(vec![item(
                "tools/start-all",
                "Start all Arcade apps",
                Action::StartAll,
            )]),
            Item::Separator,
            item("tools/quit", "Quit Arcade Tools", Action::QuitTools),
        ]);
        Self {
            items,
            badge: updates > 0 && prefs.show_update_badge,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use arcade_link::manifest::Manifest;

    #[test]
    fn installed_apps_in_order_running_excluded_extras_and_login() {
        let find = ManifestDocument::from_json(include_str!("../../tests/fixtures/find-menu.json"))
            .unwrap();
        let box_doc = Manifest::new(ids::BOX, "1", "/fixture/box").into();
        let prefs = Preferences {
            excluded: vec![ids::FIND.into()],
            ..Default::default()
        };
        let states = BTreeMap::from([
            (
                ids::FIND.into(),
                PeerState {
                    running: true,
                    methods: vec![
                        "app.settings".into(),
                        "app.restart".into(),
                        "app.menu.invoke".into(),
                    ],
                    ..Default::default()
                },
            ),
            (
                ids::BOX.into(),
                PeerState {
                    login: Some(false),
                    ..Default::default()
                },
            ),
        ]);
        let model = TrayModel::build(&[box_doc, find], &states, &prefs, 2, true);
        assert!(model.badge);
        let submenus: Vec<_> = model
            .items
            .iter()
            .filter_map(|i| match i {
                Item::Submenu { title, items, .. } => Some((title, items)),
                _ => None,
            })
            .collect();
        assert_eq!(submenus[0].0, "Arcade Box", "never \"Not running\" (UI-3)");
        assert!(
            matches!(&submenus[0].1[0], Item::Action { title, .. } if title == "Open Arcade Box")
        );
        // Find runs: Restart is one level down, under Troubleshooting, never at the top of its menu.
        assert!(!submenus[1].1.iter().any(|i| matches!(
            i,
            Item::Action {
                action: Action::Peer {
                    command: PeerCommand::Restart,
                    ..
                },
                ..
            }
        )));
        assert!(submenus[1].1.iter().any(|i| matches!(i, Item::Submenu { title, items, .. } if title == TROUBLESHOOTING
            && matches!(&items[..], [Item::Action { title, action: Action::Peer { command: PeerCommand::Restart, .. }, .. }] if title == "Restart Arcade Find"))));
        assert_eq!(submenus[1].0, "Arcade Find · Own icon");
        assert!(submenus[0].1.iter().any(|i| matches!(
            i,
            Item::Action {
                checked: Some(false),
                action: Action::Login { enabled: true, .. },
                ..
            }
        )));
        assert!(submenus[1].1.iter().any(|i| matches!(i, Item::Action { checked: Some(true), action: Action::Peer { command: PeerCommand::Extra(id), .. }, .. } if id == "private")));
        assert!(submenus[1].1.iter().any(|i| matches!(i, Item::Action { enabled: false, action: Action::Peer { command: PeerCommand::Extra(id), .. }, .. } if id == "offline")));
        // An app with Arcade Link off is unreachable, not necessarily stopped.
        let mut off: ManifestDocument = Manifest::new(ids::BOX, "1", "/fixture/box").into();
        off.manifest.settings.link_enabled = false;
        let model = TrayModel::build(&[off], &states, &prefs, 0, false);
        assert!(model.items.iter().any(
            |i| matches!(i, Item::Submenu { title, .. } if title == "Arcade Box · Connections off")
        ));
        let empty = TrayModel::build(&[], &BTreeMap::new(), &prefs, 0, false);
        assert!(!empty.badge);
        assert!(!empty.items.iter().any(|i| matches!(
            i,
            Item::Action {
                action: Action::Updates | Action::Shortcuts,
                ..
            }
        )));
    }

    #[test]
    fn an_app_the_catalog_lists_appears_by_its_card_without_a_compiled_entry() {
        let mut notes: ManifestDocument =
            Manifest::new("arcade.notes", "1", "/fixture/notes").into();
        notes.manifest.name = "Arcade Notes".into();
        // The Arcade helper has a card too, but it is not an app with a menu of its own.
        let helper: ManifestDocument =
            Manifest::new("arcade.helper", "1", "/fixture/helper").into();
        let model = TrayModel::build(
            &[notes, helper],
            &BTreeMap::new(),
            &Preferences::default(),
            0,
            false,
        );
        let titles: Vec<_> = model
            .items
            .iter()
            .filter_map(|i| match i {
                Item::Submenu { title, .. } => Some(title.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(titles, ["Arcade Notes", TROUBLESHOOTING]);
    }

    #[test]
    fn menu_follows_the_sidebar_and_quit_comes_last_after_a_separator() {
        let model = TrayModel::build(&[], &BTreeMap::new(), &Preferences::default(), 3, true);
        let titles: Vec<&str> = model
            .items
            .iter()
            .map(|i| match i {
                Item::Action { title, .. } => title.as_str(),
                Item::Separator => "-",
                Item::Submenu { title, .. } => title.as_str(),
            })
            .collect();
        assert_eq!(&titles[..2], ["Open Arcade Tools", "Updates (3)"]);
        assert!(titles[2].starts_with("Show shortcuts"));
        assert_eq!(&titles[titles.len() - 2..], ["-", "Quit Arcade Tools"]);
        // Start all is machinery: under Troubleshooting, not at the top level.
        assert!(!titles.contains(&"Start all Arcade apps"));
        assert!(titles.contains(&TROUBLESHOOTING));
    }

    #[test]
    fn control_runs_on_demand_and_brings_system_updates() {
        let control: ManifestDocument =
            Manifest::new(ids::CONTROL, "1.0.0", "/fixture/control").into();
        let prefs = Preferences::default();
        let model = TrayModel::build(&[control.clone()], &BTreeMap::new(), &prefs, 0, false);
        assert!(!model.badge);
        let (title, items) = model
            .items
            .iter()
            .find_map(|i| match i {
                Item::Submenu { title, items, .. } => Some((title.clone(), items.clone())),
                _ => None,
            })
            .unwrap();
        assert_eq!(title, "Arcade Control", "on demand: never \"Not running\"");
        assert!(matches!(&items[0], Item::Action { title, .. } if title == "Open Arcade Control"));
        assert!(
            matches!(&items[1], Item::Action { title, .. } if title == "Settings"),
            "on demand: Settings without starting it first, like every other app"
        );
        let model = model.with_system_updates(4, &prefs);
        assert!(model.badge);
        let entry = model
            .items
            .iter()
            .position(|i| matches!(i, Item::Action { title, .. } if title == "System updates (4)"))
            .unwrap();
        assert!(
            entry
                < model
                    .items
                    .iter()
                    .position(|i| matches!(i, Item::Separator))
                    .unwrap()
        );
        let (method, params) = PeerCommand::ControlPage("updates".into()).call();
        assert_eq!(method, "invoke");
        assert_eq!(params["action"], "control.show");
        assert_eq!(params["options"]["page"], "updates");
        let quiet = Preferences {
            show_update_badge: false,
            ..Default::default()
        };
        let model = TrayModel::build(&[control], &BTreeMap::new(), &quiet, 0, false)
            .with_system_updates(4, &quiet);
        assert!(!model.badge);
        assert_eq!(
            TrayModel::default().with_system_updates(0, &prefs),
            TrayModel::default()
        );
    }

    #[test]
    fn calls_match_optional_link_methods() {
        assert_eq!(PeerCommand::Open.call(), ("app.activate", json!({})));
        assert_eq!(PeerCommand::Settings.call().0, "app.settings");
        assert_eq!(
            PeerCommand::Restart.call(),
            ("app.restart", json!({"mode":"normal"}))
        );
        assert_eq!(PeerCommand::Quit.call().0, "app.quit");
        assert_eq!(
            PeerCommand::Extra("private".into()).call(),
            ("app.menu.invoke", json!({"id":"private"}))
        );
    }

    #[test]
    fn old_peer_keeps_basic_controls_and_disables_unsupported_extras() {
        let find = ManifestDocument::from_json(include_str!("../../tests/fixtures/find-menu.json"))
            .unwrap();
        let states = BTreeMap::from([(
            ids::FIND.into(),
            PeerState {
                running: true,
                ..Default::default()
            },
        )]);
        let model = TrayModel::build(&[find], &states, &Preferences::default(), 0, true);
        let items = model
            .items
            .iter()
            .find_map(|item| match item {
                Item::Submenu { items, .. } => Some(items),
                _ => None,
            })
            .unwrap();
        assert!(items.iter().any(|item| matches!(
            item,
            Item::Action {
                action: Action::Peer {
                    command: PeerCommand::Open,
                    ..
                },
                enabled: true,
                ..
            }
        )));
        assert!(items.iter().any(|item| matches!(
            item,
            Item::Action {
                action: Action::Peer {
                    command: PeerCommand::Quit,
                    ..
                },
                enabled: true,
                ..
            }
        )));
        assert!(!items.iter().any(|item| matches!(
            item,
            Item::Action {
                action: Action::Peer {
                    command: PeerCommand::Settings | PeerCommand::Restart,
                    ..
                },
                ..
            }
        )));
        assert!(items.iter().all(|item| !matches!(
            item,
            Item::Action {
                action: Action::Peer {
                    command: PeerCommand::Extra(_),
                    ..
                },
                enabled: true,
                ..
            }
        )));
    }
}
