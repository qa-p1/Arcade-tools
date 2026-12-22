# Changelog

All notable changes are listed here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and versions follow [Semantic Versioning](https://semver.org/).

## [Unreleased]

### Changed

- Home shows each app's whole description, and Learn's cards keep each app's name on one line.
- Everywhere's helper rows have the same frame as its other lists, and the buttons on an app's card line up with the
  rest of the card.

### Fixed

- A settings backup in which all eight apps keep their own tray icon can be restored again. It was refused as invalid,
  because the check still counted seven apps.

## [1.4.0] - 2026-12-15

### Added

- **Sounds for all Arcade apps.** Settings has one Sounds switch, Volume and Frequent sounds for the whole suite,
  saved where every Arcade app reads it (Arcade Link 1.5, SPEC §8.8); each app can still choose its own. Tools
  plays a short sound when an install, update or rollback you started finishes or fails, and when a new update is
  announced (silent during Do Not Disturb). Cancelling, removing apps and checking for updates stay silent.
- On Windows, Tools lists its sounds in the Sound control panel and removes an app's entries when the app is
  removed.

### Changed

- Arcade Link pinned to the 1.5.0 sound work (`feat/sounds`); moves to the `v1.5.0` tag when it is published.

## [1.3.0] - 2026-12-15

### Added

- **Shortcut tour.** Setup ends with each new app's shortcut, one at a time: press it from any app and Tools
  confirms it worked (it listens for the app's own `shortcut.used`), or use **Try it** and **It worked** where it
  can't hear the app. Skip and End tour are always there; the tour resumes from **Learn** and can be taken again.
- **What's new** on Home, once after an update to a new minor release; a new install starts with it read.
- **Print sheet** on Shortcuts: every shortcut as one plain page, printed or saved as a PDF.
- **Mica on Windows 11** behind the sidebar, in Tools' own light or dark theme; the content stays opaque. Older
  Windows, macOS and Linux keep the opaque window.
- **macOS: one shortcut family.** Home offers to move every Arcade app's shortcut to Option+Command once, with
  Revert; new installs start there.
- **New Arcade apps need no Tools release.** A catalog entry can carry an `install` object (contract 1: program
  names, bundle id, Windows Run name, start at login, extra data folders, all optional with safe defaults). For an
  app this build doesn't know, Tools validates it and then installs, updates, rolls back, repairs, launches, starts
  at login, backs up, diagnoses and removes the app, and lists it in the tray and on Learn, with no code change.
  The eight compiled apps keep their compiled contract. See `docs/dev/new-app.md`.

### Changed

- **Home shows your apps, not their processes.** Each app's tile says what it does, shows its shortcut and offers
  **Try it**; "Running / Not running", Start, Restart and the memory line are gone (they stay in the app's details
  and the tray). Something broken shows on its tile with one **Fix**, and a single health problem gets its fix
  right in the notice. Home no longer samples usage every 10 s.
- **Motion spec v2**, shared across the suite: dialogs, toasts and overlays enter in 160 ms from scale 0.97, menus
  pop from their trigger, buttons settle at 0.97 on press, hover fades in 80 ms; keyboard changes stay instant and
  reduced motion turns it all off.
- Updated `arcade-link` and `arcade-helper` to Arcade Link `v1.4.0` (pinned to the tag, as LINK-2 asks).

### Fixed

- **Windows: global shortcuts fire again**, the recorder hears every chord (Win combinations, chords other programs
  hold) through Link 1.4's hook, and a clash with another Arcade app offers **Take it from** that app.
- The recorder no longer misses a recording started right after the previous one ended.
- Linux: the recorder hears **Super**. WebKitGTK reports the Super key on its own but never marks the keys pressed
  with it, so Super+Alt+K was recorded as Alt+K; Tools now tracks the held Super key itself.
- An app's shortcut that was cleared (or taken by another app) stays in Shortcuts as **No shortcut**, so it can be
  given keys again from Tools.
- Shortcut keys show as printed: **/** rather than "Slash", arrows as ↑ ↓ ← →.
- The "see its shortcuts" hint on Shortcuts and at the end of setup shows the cheat-sheet shortcut you chose, not
  the default.
- Linux: a closed window gives back its memory after 8 s, inside the post-close memory budget.
- **Arcade Control's tray menu matches the other apps'.** It now offers Settings and its own items (Running apps, Updates, Storage) even when it isn't running, starting it on demand, plus Restart and Quit while it runs.
- **Arcade Control shows up right away on a fresh install or after updating Tools.** A catalog saved by an older
  Tools no longer hides apps the newer built-in catalog knows (the newer `updated` date wins), Tools refreshes the
  catalog once in the background shortly after it starts (when update checks are on) and the window, tray and Home
  pick up a changed catalog without a manual refresh, including after a scheduled update check.

- **Catalog now refreshes during update checks and includes Arcade Control (`N13`).** Checking for updates (manual, window-open, or scheduled) now refreshes and caches `catalog.json` when online, updates the UI immediately so newly cataloged apps like Arcade Control appear as installed and update-managed, logs refresh failures with their URL to `arcade-tools.log`, and surfaces refresh failures in the UI. Updated the built-in catalog snapshot from upstream.
- **Arcade helper progress window, notifications, and input de-duplication** via Arcade Link `v1.3.4` (`N14`..`N16`).

## [1.2.2] - 2026-12-11

### Fixed

- **Arcade helper picker and progress windows show the Arcade Tools icon** instead of the default egui icon (`TOOLS-002`).
- **Windows: single helper resident, clean paths, installed-browser-only native messaging, and stale endpoint cleanup** via Arcade Link `v1.3.3` (`LINK-001`..`LINK-004`).

### Changed

- Updated `arcade-link` and `arcade-helper` to Arcade Link `v1.3.3`.

## [1.2.1] - 2026-12-11

### Fixed

- **`arcade-helper.exe` no longer opens a console window on File Explorer context-menu actions.** Built with the
  Windows GUI subsystem while attaching safely to a parent console for CLI commands, and `--help` now exits with
  status 0.
- **`arcade-tools` and `arcade-tools-overlay` CLI flags attach safely to a parent console on Windows** while preserving
  redirected pipes and files.
- **Linux-only engine warnings no longer appear on Windows.** Home Attention and the Engines tab now filter out
  Tesseract for Arcade Lens and eSpeak NG for Arcade Box outside Linux.
- **Everywhere tab shows each app's own icon** for pinned and unpinned file actions instead of the generic Arcade Tools
  glyph.
- **Shortcuts overlay and Shortcuts tab show Windows system shortcuts** under the Window manager view when no Linux
  window manager is present.
- **Arcade Tools' window fits within the Windows desktop work area** at 125%+ DPI scaling so it no longer extends
  behind the taskbar.

## [1.2.0] - 2026-12-08

### Added

- **The fleet's next update-signing key.** Tools now trusts a second key (minisign key id 77572AEF081320ED) next to
  the current one. Arcade Control is the first app signed with it; the other apps move to it at the next rotation.
- **Arcade Control.** Tools installs, updates, repairs and removes Control like the other Arcade apps once its
  catalog entry is live, and shows its shortcut sheet from its docs. Control runs on demand, so its tray menu always
  offers "Open Arcade Control", never "Not running", and "Start all Arcade apps" leaves it alone.
- **System updates.** When Control's daily check finds updates, Tools' tray menu shows "System updates (N)", which
  opens Control's Updates page, and the update dot appears on Tools' icon (with the badge setting on).

### Changed

- Arcade Link 1.3.0 (Control's id and glyph, the on-demand profile), with the design kit synced from it.

## [1.1.7] - 2026-12-02

### Fixed

- **Apps that were running before an install or update are started again (in the background) if they were closed
  along the way.** On a Windows PC, Clipboard and Find were closed during a bundle install and stayed closed, so
  their shortcuts did nothing. The app being updated still reopens the way it was.

## [1.1.6] - 2026-12-02

### Fixed

- **Updating Tools on Windows no longer fails with "file in use".** The update now waits for the Arcade helper to
  actually exit, not just to say it is quitting, and ends anything still running from Tools' folder before the
  setup runs.
- **Automatic repair works for apps installed in `%LOCALAPPDATA%\Programs`.** It said they needed "a permanent
  installed app" because Windows' cache folder is all of `%LOCALAPPDATA%`, so every installed app looked temporary.
- An update that failed is no longer skipped forever after you install it by hand: the "rolled back" mark clears
  once that version (or a newer one) is installed.
- The copies a finished self-update ran from (`helpers\tools-helper-*`, about 24 MB each) are removed.
- Paths under Tools' cache are built one folder at a time, so Windows paths no longer mix `/` and `\`.

### Changed

- README: the apps are made on Linux (Hyprland); contributions for other systems are welcome.

## [1.1.5] - 2026-12-01

### Fixed

- **Windows: no more console windows.** Every program Tools starts (installers' helpers, `reg.exe`, PowerShell,
  engine checks, the Arcade helper, update and maintenance steps) now starts without a console window. Before, each
  one flashed a window, and the ones that kept running kept theirs open, so they stacked up on screen. A lint now
  rejects starting a program any other way, so it can't come back. Needs Arcade Link 1.1.4.

### Changed

- Built on Arcade Link 1.1.4.

### Security

- curve25519-dalek 5.1.0 (RUSTSEC-2026-0620).

## [1.1.4] - 2026-11-29

### Added
- Everywhere → **Browsers**: one row per browser on this computer with **Add to <browser>**. For Firefox, Zen and
  LibreWolf it downloads the Mozilla-signed Arcade add-on and opens it in that browser, which asks "Add Arcade?".
  For Chrome, Chromium, Edge, Brave and Vivaldi it unpacks the extension into a folder it keeps, copies the folder's
  path and opens a page in that browser with the three steps left and copy buttons (browsers ignore
  `chrome://extensions` from other programs). Each row says **Not added**, **Waiting
  for you in <browser>** or **Connected** with the extension's version, and updates by itself while it waits.

### Changed
- Ships Arcade Link 1.1.3: the Arcade helper registers with Zen (and with Firefox whose profiles are in
  `~/.config/mozilla`) through `~/.mozilla/native-messaging-hosts`, the folder they read; answers the extension's
  quick answers, device list and connection check.

## [1.1.3] - 2026-11-25

### Changed
- Every app shows its own coloured icon (Home, Apps, Updates, setup, Learn, Everywhere), the same one the desktop
  and Arcade Wheel show, instead of the same grey line icon for all of them.
- Setup installs the apps you picked with one confirmation, one after another, instead of a separate "Review &
  install" and confirmation for each.
- Setup ends with "Try your apps": each new app with its shortcut and a Try it button, instead of only "You're all
  set".

### Fixed
- Home no longer says "things need attention" because of the Arcade helper. The helper registers like an app, so
  every computer with a 1.1 app showed "arcade.helper: This app is absent from the catalog", which nothing could fix.
  The Everywhere page shows the helper's state.

## [1.1.2] - 2026-11-24

### Fixed
- The Arcade helper runs actions that take no input (Box's password generator, timer, IP, loan calculator…) when
  the browser extension asks for one, instead of answering "nothing to run on".
- Jobs started from the browser are announced once: the extension shows its own notification, so the helper's
  progress window no longer sends a second one.
- A job whose app can't measure a step yet (Box looking up a video, joining video and audio) shows a moving bar in
  the helper's progress window and the browser extension, instead of one sitting at 0.

### Changed
- Arcade Link 1.1.2 (from 1.1.1).

## [1.1.1] - 2026-11-23

### Added
- **Everywhere on macOS:** Arcade's actions in Finder, as Quick Actions in the right-click menu (and the Services
  menu): "Arcade…" and each pinned action. They follow your pins and the apps you install, like on Linux and
  Windows, and uninstalling Tools removes them.

### Fixed
- The Arcade helper stops by itself when its card is removed (for example when Tools is uninstalled while the helper
  is busy), instead of running on with no menus to serve.

### Changed
- Arcade Link 1.1.1 (from 1.1.0).
- The cookie library is updated to 0.18.3 for RUSTSEC-2026-0594 (private cookie nonces could repeat in processes
  that fork). Tools doesn't use private cookies; the update keeps the dependency check clean.

## [1.1.0] - 2026-11-23

### Added
- **Everywhere:** Arcade's actions in your file manager's right-click menu (Linux: Open With in every file manager,
  plus Files, Caja, Dolphin, Nemo and Thunar; Windows: File Explorer). Tools ships the Arcade helper that provides
  them, starts it at login, replaces it when Tools updates (after its running jobs finish) and removes it, with its
  menu entries, when Tools is uninstalled.
- An **Everywhere** page: whether the helper runs (with Start), the file managers and browsers it reached, up to 8
  pinned actions in your order, where results are saved (or ask every time), and which app to use when two do the
  same job.
- Tools shares the catalog it downloads with the helper, so the helper can suggest installing an app an action needs.

### Fixed
- An app that is starting (its program runs but it hasn't connected yet, for example right after login) shows
  "Starting…" on Home and its card instead of "Not running", and "Open all stopped apps" leaves it alone.

### Changed
- Arcade Link 1.1.0 (from 1.0.15).
- The tray lists every app in the catalog by its card's name instead of a list built into Tools, so a new Arcade app
  shows up without a Tools release.
- Dependencies: sysinfo 0.38, tiny-skia 0.12, x11rb 0.14, getrandom 0.4, zip 9.7, notify 8.2.2 and other patch
  updates; Svelte 5.58, Vite 8.3.8, Playwright 1.65; GitHub Actions checkout, setup-python, setup-node and
  upload-artifact v7, download-artifact v8, cache v6. Tauri stays on 2.11 (2.12 needs Rust 1.90; Arcade builds with
  1.88) and TypeScript on 6 (svelte-check doesn't support TypeScript 7 yet).

## [1.0.2] - 2026-11-22

### Fixed
- Updating an app that Tools didn't manage yet (one step: install the release and let Tools manage it) keeps the
  version it replaced. Roll back returns to it, and Tools still manages the app afterwards. Before, the only way back
  was downloading the old release by hand.
- Home no longer says an engine is missing when its version check is merely slow. At login, with every app starting
  at once, Tesseract took over 2 seconds to answer and Home said "Tesseract OCR is missing" until Check again; a check
  that times out is now tried once more with a longer limit, and a check that still times out is not reported as
  missing.
- On Linux the Tesseract download dialog no longer says "On Windows, finish the installer that opens". It says
  Arcade checks the download and sets it up.
- Error messages fade after 12 seconds instead of staying until closed, and wait while the pointer or keyboard focus
  is on them. A failed update or repair stays listed in Recent activity.
- Tools' tray icon has a thin dark edge, so the white mark stays visible on a light panel.
- A build of the same version installed outside Tools (an rc over the rc Tools installed) is no longer offered as an
  update to itself ("1.0.1 → 1.0.1"). The installed file's hash decides, not just the version.
- Recent activity and Previous versions name rc builds ("1.0.1-rc.3 → 1.0.1-rc.4", "Roll back to v1.0.1-rc.3")
  instead of "v1.0.1 reinstalled" between two rcs. Only the test channel has rcs.

### Changed
- Arcade Link 1.0.15 (from 1.0.7). Tools' own Tesseract download and its removal of the unpacked-copy marker are gone:
  Link does both now.

## [1.0.1] - 2026-11-22

### Fixed
- Tools offers its own update again. When Tools had installed itself, the tray counted its update but the Updates
  page, Home and the sidebar left it out, so there was no way to update Tools from inside Tools. A self-installed
  Tools now lists its own update with the apps', can turn on auto-update for itself, and its diagnostics name its
  channel instead of "development".
- A quit that arrives while Tools is still starting no longer leaves its Arcade Link endpoint behind.
- The Updates page lists every update the tray counts. An app installed from its own download (outside Tools) was
  counted in the tray, "Updates (3)", while the page said "You're up to date". The page, Home and the sidebar badge
  now list it, marked "installed outside Tools"; on Linux, Review update installs the new release and lets Tools
  manage the app in the same step, and on Windows and macOS the row offers "Let Tools manage it". Development builds
  are never checked or counted.
- One app whose release can't be read no longer fails the whole update check. A Clipboard 0.3 install (its releases
  have no manifest) turned the page into "Couldn't finish the last check. Check your connection" and hid the other
  apps' updates; the page now says which app couldn't be checked and why, and lists the rest.
- An app card shows the update the last check found ("Update 1.0.0" and its Update button). Before, a card showed
  it only after that card's own check button, so a just-adopted app looked up to date on the Apps page.
- A deleted app file is one item on Home, "Its app file is missing. Repair installs it again", instead of three in
  jargon whose first button, "Remove entry", would have made Tools forget the app.
- The card of an app that isn't installed no longer says "Update 1.0.0"; it offers Check & install.
- Recent activity on the Updates page lists the newest first. It showed the oldest 20 entries, oldest first, so after
  twenty updates the latest ones were missing. A repair reads "v1.0.0 reinstalled" instead of "1.0.0 → 1.0.0", and
  errors on the page and in Recent activity no longer start with an internal code ("network:").
- An update is recorded in Recent activity as soon as it is installed. Tools wrote the record after clearing its
  caches, so a Tools killed in between left the app updated but the update missing from the history.
- After a Tools that was killed during an update, the page no longer offers "Roll back to v1.0.0" while v1.0.0 is
  installed: a kept copy that is the installed build is not offered.
- Apps that Tools starts run from their unpacked copy again, so no AppImage mount stays behind them. Tools passed its
  own "already unpacked" marker on to every app it started (and to itself after a self-update), so Lens, Look, Shelf
  and the new Tools each kept a FUSE helper resident and read their files through the mount.
- Recent activity says what an app installed outside Tools was updated to ("0.3.1 → 1.0.0"); it showed only "from
  0.3.1".
- "Download with Arcade" for Tesseract works on Linux. It failed with "curl: symbol lookup error": the download ran
  the system's curl with libraries from Tools' own AppImage. It now runs with the user's environment.

### Changed
- The shortcut index's Lua sandbox tells the time with jiff instead of chrono, which is no longer maintained
  (RUSTSEC-2026-0543). `os.date` and `os.time` give the same results as before.

## [1.0.0] - 2026-11-15

### Added
- Signed updates: a release is trusted only through its `manifest.json`, signed with ed25519 and bound to the app,
  channel and tag. Release candidates live on a hidden test channel that Tools never offers.
- Delta updates: only the changed chunks of a new version are downloaded, assembled from the installed copy and kept
  packages, and verified chunk by chunk; any mismatch falls back to a full download, which resumes after an
  interruption.
- A release the catalog marks as bad is no longer offered, and Tools offers to roll back an installed copy.
- Apps on the Nightly channel show a badge; switching back to Stable backs up the app's data first.
- Third-party notices in Settings › About, and a security policy (`SECURITY.md`).
- Crash reports: when an Arcade app or Tools crashes, Home shows "<App> crashed". The full report opens first;
  from there it can be copied or opened as a pre-filled GitHub issue. Reports stay on this computer.

### Changed
- Arcade Link 1.0.3: the 1.0 runtime, release manifests and update primitives. 1.0.2 trims read-only data too
  (background memory about 40 → 15–18 MB PSS) and makes uninstall leave no lock file or empty icon/desktop cache;
  1.0.3 pages out every private mapping once the window closes (about 36 → 12 MB PSS while closed). 1.0.4 runs the
  desktop end-to-end tests against the app outside its checkout and adds the performance budgets CI checks;
  1.0.5 makes the Tier 2 smoke wait for the app to report it is running and counts wakeups per thread.
- Tools trims its memory again once startup settles and after each background update check.
- Tools runs from an unpacked copy of its AppImage and trims its memory, and the WebView's, while the window is open
  and after it closes; unused unpacked copies are removed.
- Tools' Linux desktop id and window class are `dev.arcade.Tools`, with a scalable and a symbolic icon.
- Details reads "Update to vX" only when an update exists, "Up to date" when current and "Check for updates" when
  the state is unknown.

### Fixed
- Design pass: spacing is on the kit's scale everywhere, error messages read "Couldn't …" with what to do
  next, and when the app list can't load, Home says so instead of "Loading your apps…". A shortcut-watching
  warning no longer points to a Rebuild button that doesn't exist.
- Updating to a release candidate on the test channel no longer fails in the installer, and an update that fails
  to install is not retried every minute; automatic updates wait for a newer release. Tools' own automatic update
  also respects a rollback now.
- Memory with the Tools window open no longer jumps by about 40 MB on some starts: glibc's malloc arenas are capped
  at two for Tools and its WebKit processes (a `MALLOC_ARENA_MAX` you set is kept).
- `--quit`, `--restart` and `--status` wait for a Tools that is still starting (just restarted or started at login)
  instead of failing with "didn't respond in time" or reporting it as not running.
- A self-installed AppImage at the same version as a published release with other bytes (the next release
  candidate) is offered that release; before, only the version was compared when Tools had not installed it.
- Tools started at login updates itself at the first check when automatic updates are on for it; a background
  start used to count as use, which put the update off by six hours.
- `--show-shortcuts` waits for the overlay, so the AppImage stays mounted while it is open.
- The packaged shortcut overlay no longer bundles libxkbcommon, which broke typing on newer X11 systems.
- Engine version checks no longer time out when GTK takes over child-process signals.
- The legacy data folder is retired once, keeping a copy of any conflicting file under `archived-legacy`, instead of
  being kept and logged on every start.
- Home names Arcade Tools, never asks for optional engines, and shows backup progress.
- `ARCADE_TOOLS_CHANNEL_OVERRIDE=test` is honoured for release testing, and a stored or restored "test" channel is
  refused.

### Security
- Dependencies with advisories updated (rustls, rustls-webpki, ammonia, pulldown-cmark, zip 9); `cargo deny` runs in CI.

## [0.4.6] — 2026-11-05

### Fixed
- Dispatch Linux notifications on a blocking worker, avoiding the notification plugin’s nested Tokio-runtime panic.
  Native tray checks fail on any logged Rust panic.
- Release closed Linux WebViews by disconnecting their retiring IPC callback, breaking Wry’s reference cycle without
  restarting the app. Native package checks require zero renderer processes after each close/reopen cycle.
- Automatically refresh registry metadata whose cached version disagrees with the installation receipt, even when its
  executable path is correct. Recover it from the verified installed app without restarting it or rewriting healthy
  launchers/login choices.
- Gate the actual AppImage on version-only registry damage and add a process/filesystem regression for this
  live-audit finding.

### Changed
- Keep the same resident process when windows close; remove the hidden 20-second memory-cleanup restart. Destroy the
  WebView and reclaim memory in place while preserving tray hosting, shortcuts and maintenance. Explicit Restart and
  updates still work.

## [0.4.5] — 2026-11-03

### Added
- Repair missing Arcade desktop launchers, command links and registry metadata automatically at startup and after
  integration files change, using the installed app offline; recover registry metadata from its validated read-only
  manifest.
- Back up affected integration, preserve customized launchers and disabled login choices, verify installed bytes and
  the repair result, and bound repair commands to 20 seconds. An unchanged failure is not retried continuously; one
  bad receipt does not block other apps.
- Add repeated-damage, ownership, future-receipt, disabled-login and actual AppImage maintenance gates. Windows
  repairs that require the native setup program remain explicit.

### Changed
- Refresh the Linux desktop application cache at startup and after launcher changes, including healthy customized
  launchers; bound optional cache commands and avoid idle polling.

### Fixed
- Honor the installed Linux login entry at release startup, including disabled or removed entries, instead of
  reapplying an older tray preference.
- Keep Tools usable if optional filesystem watching fails, and refresh Home health after automatic repairs.

## [0.4.4] — 2026-11-03

### Fixed
- Fix self-updating from pre-overhaul Tools: defer folder migration until the resident starts, preserving the
  executing AppImage and the old helper's transaction.
- Verify actual installer bytes when staging in the legacy cache in the packaged release gate.

## [0.4.3] — 2026-11-01

### Fixed

- Start at login for Arcade Wheel 0.5.0 and later uses `dev.arcade.Wheel.desktop`,
  the entry Wheel itself reads from 0.5.0, and `arcade-wheel.desktop` for older
  versions, so Tools and Wheel's own Settings agree on whether it starts at login.

## [0.4.2] — 2026-11-01

### Fixed

- Start at login finds and writes each app's login entry under the name that app
  reads: `dev.arcade.<App>` on Linux and macOS for Find from 0.5.0 and for Lens,
  Look and Shelf from 0.4.0, the earlier name for older versions. Switching it on
  replaces the entry under the other name, so the app starts once and its own
  Settings show the same state; switching it off removes both. Launch agents are
  labelled with their file name.

## [0.4.1] — 2026-10-28

### Fixed

- Installing, repairing, uninstalling and detecting an app also covers the desktop
  entry and window class it uses from Arcade Link 0.4.0 on (`dev.arcade.<App>`, such
  as `dev.arcade.Box`), as well as its earlier name. Apps released on Link 0.4.0
  are found and removed cleanly.

## [0.4.0] — 2026-10-28

Arcade design kit; one look and one set of conventions shared with every Arcade app.

### Changed

- The interface uses the Arcade design kit from Arcade Link 0.4.0: its colours,
  type scale, icons and the Inter typeface, with a new app icon and a
  monochrome tray icon (white or black to suit the panel).
- Settings follow the shared order: General, Shortcuts, Tray, Backup and
  restore, Connected apps, About (version, channel, logs folder, diagnostics and
  "Report a problem") and Uninstall last.
- Shortcuts are set by pressing the keys. A clash with another app or the desktop
  is shown before it applies, and "Reset to default" restores this system's default.
- Onboarding has three steps, can be skipped at any step, and leaves the sidebar
  once it is done; Settings › General › "Set up apps again" brings it back.
- The sidebar footer shows whether apps are connected; the "Connect apps" switch
  lives in Settings › Connected apps.
- App cards, onboarding and the tray describe each app by its one-line tagline.
- Every page shows a placeholder while loading, an empty state, and a message
  with Retry when loading fails. Messages and buttons use the same wording as
  the other apps.
- The shortcut sheet uses the kit's palette and Inter, follows Tools' Appearance
  setting, and has a hint bar (Esc Close, ↑ ↓ Move, Tab Scope, Type to filter).
- The tray menu follows the sidebar's order, in sentence case, with "Quit Arcade
  Tools" last after a separator.
- Tools' data moves to `arcade/tools` in the system's data and cache folders.
  The 0.3 folders (`arcade-tools`, `app.arcadetools`) move on first start and are
  only removed once the copy is verified.

### Added

- Settings › About: "Open logs folder" and "Copy diagnostics" with the shared
  Arcade header. Errors that would otherwise be lost go to the log folder.
- `scripts/dev`, `scripts/check` and `scripts/package` for development, and a
  single version source checked in CI.

### Fixed

- Links in the bundled guides that pointed outside the guide now open on
  GitHub, and their images are bundled; Learn has no dead links offline.
- The Shortcuts tab builds the shortcut list when it opens, instead of asking
  you to open the overlay or restart first.
- Every push to main publishes the Linux installer that Arcade Link's nightly
  ecosystem check installs, updates, repairs and removes.

## [0.3.8] — 2026-10-25

### Changed

- A calmer, consistent interface across Home, Apps, Updates, Shortcuts, Learn,
  Connections, Engines, Settings and onboarding: quieter cards, clearer actions,
  shared spacing and readable light and dark themes. Home keeps issues collapsed,
  app details use a focused layout, and Connections explains each workflow.
- Learn opens guides in a dedicated reader with bounded text, tables and images,
  and requests from other pages reliably open the selected guide.
- Opening Tools waits for the interface to be ready before showing the window,
  avoiding the brief blank flash, with a fallback if loading fails.
- Engine checks run in parallel and start quietly after launch. Engines shows
  placeholders while checking, uses the catalog's purpose labels, and offers a
  retry after a failed check instead of retrying forever.

## [0.3.7] — 2026-10-25

### Changed

- The shortcut sheet is calmer and easier to scan.
  Each shortcut is one line with its keys on the right, so a column holds about
  three times as many; a detail line shows only when it says something new.
  The panel, search field and keys have rounded corners and quiet borders,
  scopes are one segmented control, headings use a real medium weight, and a
  conflict is a small amber dot. A single scope keeps a narrow column so its
  keys sit beside their titles. The app glyph is now placed correctly on
  HiDPI screens.

## [0.3.6] — 2026-10-19

### Fixed

- Updating Tools while it runs now switches to the new version. Running a
  newer Tools you downloaded (or `--install` from the command line) only brought
  the running Tools forward, so the update offer never showed, and an install
  kept the old version running until you logged out. The running Tools is now
  asked to quit first; a busy Tools stays, and the new version starts the next
  time Tools starts.

## [0.3.5] — 2026-10-19

### Fixed

- Opening the Tools window, Settings or the Uninstall review no longer crashes
  Tools when it runs from its AppImage (0.3.2 to 0.3.4). Since 0.3.2 Tools
  moved to the folder you started it from, and the web view behind every Tools
  window then could not find its helper programs, which are looked up relative
  to the AppImage. Tools now stays in the AppImage's folder; programs it starts
  still begin in your home folder.
- The package check in CI now opens the Tools window from the AppImage and fails
  if Tools quits.

## [0.3.4] — 2026-10-19

### Fixed

- A helper an app starts from its own image (such as a settings window) keeps
  working after the app quits: the previous release stopped passing the AppImage
  runtime's keep-alive pipe to every program, its own helpers included, so
  quitting could unmount the image under them. Now only programs from another
  image (the installed copy, other Arcade apps, a restart through the AppImage
  file) drop it, so installing from Downloads still leaves nothing behind.

## [0.3.3] — 2026-10-19

### Fixed

- Installing or updating from your Downloads folder no longer leaves the
  downloaded AppImage mounted and its runtime running. The previous release
  stopped passing on the handle on the AppImage's mount, but the runtime also
  waits on a pipe the app inherits, and the installed copy still inherited that;
  now no inherited handle is passed on.

## [0.3.2] — 2026-10-18

### Fixed

- Updating or installing from your Downloads folder, closing the window (Tools
  restarts lean in the background) and starting other Arcade apps no longer
  leave the old AppImage mounted and its runtime (about 20 MB) running. A
  program the app started inherited an open handle on its AppImage mount and
  kept it busy.
- The launcher's "Open Settings" action opens Settings instead of Home
  (`arcade-tools --settings`).

## [0.3.1] — 2026-10-18

### Fixed

- Same app as 0.3.0, which could not be published: the release build's
  documentation snapshot now uses the workflow's token, so GitHub's anonymous
  rate limit no longer stops it.

## [0.3.0] — 2026-10-18

### Changed

- Apps started from Tools get your own environment instead of the AppImage's, so
  "Start all Arcade apps" starts Clipboard again.
- The window no longer renders blank on machines without GPU acceleration.
- Idle memory: after its window closes Tools continues in the background without
  WebKit, about 68 MiB instead of 158 MiB.
- Settings backups include Arcade Lens and Arcade Shelf; restore no longer races
  a running backup or update.
- GitHub rate limits fall back to the release files, so update checks keep working.
- Apps installed before the shared installer can be adopted; apps that removed
  themselves show as not installed; uninstalling an app also removes its extra
  terminal commands (and Look's WebView storage).
- Updates: cancelling during the backup works, auto-update no longer undoes a
  rollback, a busy app is detected before the download, and old Tools images are
  unmounted.
- Uninstalling Tools asks for confirmation and removes everything it installed
  (`--uninstall --silent` removes without asking, for scripts and terminals
  without a desktop); `--help` lists the command-line options.
- Interface: late answers no longer overwrite newer ones; clearer messages and
  confirmations; "Open all" opens apps in the background; readable update history,
  release notes and onboarding; the shortcut editor shows clashes while you type
  and requires a modifier; the page you pick during startup is kept.
- The shortcuts overlay picks up shortcut changes live on Windows and macOS too.
- Built against Arcade Link commit `2fc7c91`.

## [0.2.1] — 2026-10-15

### Fixed

- Restore portable settings as `file/any` inputs, which Link 0.3 requires;
  restoring Arcade Lens settings from a backup was rejected with
  `invalid_inputs`.
- Stop bundling Ubuntu's `libwayland-client` in the AppImage. On newer distributions
  (Arch, CachyOS, Fedora) it broke the host Mesa EGL and the Tools window rendered blank.

## [0.2.0] — 2026-10-14

### Added

- Replace the installer list with a Svelte hub: dashboard, catalog/bundles,
  updates, shortcuts, Learn, Connections, Engines, Settings and onboarding.
- Pin Arcade Link v0.3.0; use app-owned installers and receipts, adoption,
  compatibility holds, rollback, Tools self-update and confirmed removal.
- Compare stable updates by SemVer precedence and recorded package hashes;
  accept app receipts that omit release build metadata without repeating updates.
- Host app tray menus with per-app opt-out, update badge and immediate socket
  hand-back. Closing the window drops its webview while resident features run.
- Package the native shortcut overlay on Linux, Windows and macOS; add native
  or runtime registration, conflict checks, global rebinding and desktop readers.
- Bundle offline docs and catalog shortcut sheets, refresh exact-version guides,
  and render Markdown with a Rust sanitizer.
- Refresh catalog snapshot provenance and ecosystem guides from catalog `main`,
  while retaining labeled development guides for unreleased app documentation.
- Add visible-only process metrics, health fixes, local redacted diagnostics,
  portable settings backup and confirmed restore across isolated profiles.
- Share Windows PATH/receipt integration and canonical release metadata, with
  v0.3.0 provenance hashes. Test all three OSes on Rust 1.88 and package both binaries.

## [0.1.0] — 2026-10-10

### Added

- Verified per-user install, update, repair, launch and uninstall for Arcade apps.
