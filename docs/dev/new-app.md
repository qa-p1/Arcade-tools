# Adding a new Arcade app

A new app reaches every Tools user without a Tools release. The app follows
Arcade Link's `NEW_APP_SPEC.md`; Tools learns everything else from the app's
entry in [Arcade-catalog](https://github.com/qa-p1/Arcade-catalog) and from the
Link card the app writes when it runs.

## What Tools reads, from where

| Need | Source | Default when absent |
| --- | --- | --- |
| Name, tagline, icon, category, screenshots | catalog entry | required |
| Releases and their signed manifests | catalog `repo` (owner allowlist) | required |
| Install, update, rollback, repair, remove | catalog `install` object | the app is shown but not installable |
| Program inside each package | `install.executables` | see below |
| Start at login offered | `resident` and `install.startAtLogin` | `resident` |
| On-demand (no "Start all", never "Not running") | `resident: false` | resident |
| Settings and data folders | Link's shared layout `arcade/<app>` + `install.dataFolders` | the shared layout only |
| Docs on Learn, search, offline snapshot | catalog `docs` (normally `docs/user`) | required |
| Shortcut sheet on Learn and the overlay | `docs/user/shortcuts.json` in the app repo | none |
| Tray menu, Settings, extra menu items | the app's Link card (`app.describe`, `tray.menu`) | Open only |
| Global shortcuts on Home and Shortcuts | the app's Link card | none |

The 8 apps compiled into this build (`arcade_link::manifest::ids::APPS`) keep
their compiled contract (`src/paths.rs`, `src/platform.rs`); their catalog
`install` object is ignored, so the catalog can never change how they install.

## The `install` object (contract 1)

```json
"install": {
  "contract": 1,
  "executables": { "linux": "Arcade-Notes.AppImage", "windows": "arcade-notes.exe", "macos": "arcade-notes" },
  "macosBundleId": "dev.arcade.Notes",
  "windowsRunName": "ArcadeNotes",
  "startAtLogin": true,
  "dataFolders": {
    "linux":   [{ "root": "config",  "path": "arcade-notes-old" }],
    "windows": [{ "root": "roaming", "path": "Arcade Notes Old" }],
    "macos":   [{ "root": "support", "path": "dev.arcade.notes-old" }]
  }
}
```

Every field but `contract` is optional. With `"install": {"contract": 1}` an app
that follows `NEW_APP_SPEC.md` installs as:

| Platform | Location | Program |
| --- | --- | --- |
| Linux | `~/Applications/Arcade/` | `Arcade-<Word>.AppImage` |
| Windows | `%LOCALAPPDATA%\Programs\Arcade <Word>\` | `arcade-<id suffix>.exe` |
| macOS | `~/Applications/Arcade <Word>.app` | `Contents/MacOS/arcade-<id suffix>` |

Other defaults: bundle id `dev.arcade.<Word>`, Windows Run value
`Arcade<Word>`, Start at login offered when `resident` is true.

### Validation (an invalid object is dropped with a warning; the app stays display-only)

- `id` is `arcade.<lowercase letters>` (what release manifests accept), at most 32 letters.
- `name` is `Arcade <Word>`: one ASCII word starting with a capital, no spaces or punctuation.
- Executable names are plain file names (letters, digits, `-_. `), no path, no leading dot or dash; Linux ends in
  `.AppImage`, Windows in `.exe`.
- `macosBundleId` is letters, digits, `.` and `-`; `windowsRunName` letters and digits.
- Each data folder is a plain relative path under its own platform's root (`config`/`data`/`cache` on Linux,
  `roaming`/`local` on Windows, `support`/`caches`/`preferences` on macOS) whose first folder name contains
  "arcade" (any case), because "Remove data" deletes it. At most 8 per platform.
- `startAtLogin` can only turn the offer off; an on-demand app (`resident: false`) is never started at login.

Security is unchanged: the `repo` must still pass the owner allowlist, release
manifests must still be signed with the Arcade key, and every path still goes
through `Paths::guard` (no symlinks, no `..`, only per-user roots).

## Steps for a new app

1. Build it to Link's `NEW_APP_SPEC.md`: Link card, `--background`, shared
   folders, `docs/user` with `shortcuts.json`, signed releases with
   `arcade-release.json`, AppImage / NSIS / DMG assets.
2. Publish a stable release.
3. Add the catalog entry with an `install` object, its icon and a later
   `updated` date (Arcade-catalog's `scripts/validate.py` checks it).
4. That's all. Tools refreshes the catalog once per start (when update checks
   are on) and on every update check, lists the app on Apps, installs and
   updates it, shows it in the tray from its Link card, and the next Tools
   release bundles its docs.

Known limits until the next Tools release: the tray and the shortcut overlay
draw the Tools glyph for an app they have no compiled icon for (the window uses
the catalog icon), and Link's peer sentences fall back to the app's tagline.

## Tests

`tests/new_app.rs` publishes a ninth app, Arcade Nine, through a fixture
catalog and proves install, launch, start at login, update and removal with
data work without code changes; `src/apps.rs` tests the validation and that the
compiled apps ignore the object.
