# Arcade Tools v1 progress

Detail for `qa-p1/Arcade-catalog` › `dev/v1/PROGRESS.md`. Newest first.

## 2026-11-29 (cloud session) - 1.1.4 released

- 1.1.4 promoted from rc.1 (`bcc1af2`, #74): Everywhere › Browsers with Add to <browser> and Connected, Arcade Link
  1.1.3. [Release](https://github.com/qa-p1/Arcade-tools/actions/runs/46247453278);
  [Gates](https://github.com/qa-p1/Arcade-tools/actions/runs/46249964537) passed all 11 jobs with `previous` v1.1.3
  and `update-from` v1.1.3-rc.1; [Promote](https://github.com/qa-p1/Arcade-tools/actions/runs/46252119714). Checked
  with GitHub's asset digests: the AppImage, dmg, installer and SHA256SUMS.txt are the rc's, and the manifests differ
  only in channel, tag and notes; `manifest.json.sig` only in stable.

## 2026-11-25 (cloud session) - 1.1.3 released

- 1.1.3 promoted from rc.1 (`e34ba77`, #72): coloured app icons, one confirmation for the setup installs, "Try your
  apps" at the end of setup, the helper out of health. The UI shell stays at 235 KB of its 240 KB budget: the icons
  load as their own files and the setup screen loads when it opens. Release run 45609323132; Gates run 45614961587
  passed every job, with `previous` v1.1.2 and `update-from` v1.1.2-rc.1 (a first run, 45614763487, stopped at its
  first job because `update-from` was given the stable v1.1.2, which is not a prerelease). Promote run 45616174809;
  the AppImage, dmg, installer and SHA256SUMS.txt are byte for byte the rc's, and the manifests differ only in
  channel, tag and notes.

## 2026-11-24 (cloud session) - 1.1.2 released

- 1.1.2 promoted from rc.1 (`66799c5`, #70): Arcade Link 1.1.2 (no-input actions from the browser, one notification
  for browser jobs, a moving bar for progress with no number). Release run 45404048970; Gates run 45410396686 passed
  every job, with `previous` v1.1.1 and `update-from` v1.1.1-rc.1. Promote run 45413768741; the AppImage, dmg,
  installer and SHA256SUMS.txt are byte for byte the rc's, and the manifests differ only in channel, tag and notes.
- Main's CI on `66799c5`: the Sway desktop smoke failed before testing anything: that runner's `apt-get update`
  reached only packages.microsoft.com, so no Ubuntu package (sway, mutter, openbox, ...) could be found. Its one
  re-run passed.

## 2026-11-23 (cloud session) - 1.1.1 released

- 1.1.1 promoted from rc.1 (`3cb5543`, #67): Arcade Link 1.1.1 (Finder Quick Actions on macOS, the helper stops by
  itself when its card is removed) and cookie 0.18.3 (RUSTSEC-2026-0594). Gates run 45175279614 passed every job, with
  `previous` v1.1.0 and `update-from` v1.1.0-rc.2. Promote run 45178202926; the AppImage, dmg, installer and
  SHA256SUMS.txt are byte for byte the rc's, and the manifests differ only in channel, tag and notes.
- #67's CI: one of the eight memory probes (a diagnostic that ran because the PR changed its workflow) timed out
  installing packages: the Azure Ubuntu mirror didn't answer and apt then stalled on archive.ubuntu.com. The other
  seven ran the same steps and passed; its one re-run passed.
- Not run here: the Finder Quick Actions on a real Mac (`LOCAL-PROMPTS.md` prompt D).

## 2026-11-23 (cloud session) - 1.1.0 released

- 1.1.0 promoted from rc.2 (`9e01fa2`): Arcade Link 1.1.0, the Arcade helper (file manager menus on Linux and
  Windows, the browser extension's host) and the Everywhere page. Promote run 45142987914; the AppImage, dmg,
  installer and SHA256SUMS.txt are byte for byte the rc's, and the manifests differ only in channel, tag and notes.
- rc.1 failed Gates `verify-helper`: menu entries were left after uninstall. Reproduced locally with timestamps:
  the running helper rewrote them about 300 ms into the uninstall, after a catalog change. #65 stops the helper
  before taking its menus away, with a test that fails on the old code (6/6) and passes on the new (18/18). Link
  1.1.1 also makes the helper stop by itself when its card is removed.
- rc.2 Gates passed every job (run 45140616999), with `update-from` v1.0.2-rc.2 and `previous` v1.0.2.
- Next: Tools 1.1.1 with Link 1.1.1 (Finder Quick Actions on macOS).

## 2026-11-22 (cloud session) - 1.0.2

- Fixes from the 1.0.1 real-user report, with the owner's decisions: Link 1.0.15 (D45), the hash at equal versions
  (D38), a rollback copy for the one-step update that stays managed (D39), slow engine checks (D40, root cause of the
  "things need attention" flicker: found by reproducing it after a fresh login), fading errors (D41), the Linux
  Tesseract dialog (D42), rc build labels (D43), the tray mark's edge (D44).
- Not changed: an app that restarts itself keeps the environment it was started with (an inherited
  `ARCADE_UNPACKED=1` from a Tools before 1.0.1). "1" is the never-relaunch contract in every app; it clears at the
  next start or login.

## 2026-11-22 (cloud session) - 1.0.1 released

- **1.0.1 promoted from `v1.0.1-rc.4`** (b23b113) after both Gates runs passed every job: previous v1.0.0 with
  update-from rc.3 ([44965715622](https://github.com/qa-p1/Arcade-tools/actions/runs/44965715622)) and previous
  v0.4.6 ([44965712696](https://github.com/qa-p1/Arcade-tools/actions/runs/44965712696)), 11 of 11 each. AppImage, dmg,
  setup.exe and SHA256SUMS byte for byte as rc.4; the manifest differs only in `channel` and `tag`, and is signed.
- rc.2 and rc.3 passed their Gates too but were superseded by the real-user run's fixes (#57: D34, D35; #58: D36,
  D37). Real-user checks on rc.4: installed by hand over rc.3 (file = the asset), Download with Arcade installed
  Tesseract 5.5.3 and Home's "Lens needs Tesseract" cleared; Home shows nothing needing attention and no updates.
- Released 1.0.1 updating itself on the test desktop: Updates offered "1.0.1 → 1.0.1" because Tools' record still
  held rc.2's hash (Tools installed rc.2; rc.3 and rc.4 were then installed by hand, and at equal versions
  `Manager::record` keeps the record without re-hashing the file). Update reinstalled the published 1.0.1 (file and
  record = the asset, the new Tools from its unpacked copy, no mount left) and the page then said up to date. Only the
  owner's rc testing can reach it (on stable one version is one build); for 1.0.2, compare the cached executable hash
  at equal versions too.
- Link #79 (merged, not tagged) has the root fix for D37; Tools can drop its own Tesseract download once it moves to
  that Link (Tools still pins Link 1.0.7; moving is 1.0.2 work).

## 2026-11-21 (cloud session) - 1.0.1

- Real-user run on Linux (a desktop session as a normal user, old releases installed from their own downloads, then
  Tools 1.0.0): D27, the tray counted 3 updates the Updates page didn't list; D28, one app's release without a
  manifest (Clipboard 0.3.2) made the page say the check failed. Both fixed for 1.0.1 (rc.1 is superseded).
  D29: an adopted app's card showed no update. Verified on 1.0.0 in the same run: Lens 0.4.2 adopted, then updated
  from the Updates page to 1.0.0; the installed AppImage's SHA-256 equals the published v1.0.0 asset's, history
  says "0.4.2 → 1.0.0 Done" and v0.4.2 is kept for rollback.
  D30: a deleted app file showed three issues on Home; now one, with Repair. Also verified on 1.0.0: Shelf adopted
  and updated 0.4.0 → 1.0.0 with its item kept (SHA-256 = published asset), Find's deleted AppImage repaired (SHA-256
  = published asset). `e2e.py run -- cargo test --test hub_lifecycle`: 23 passed.
  Remove Look (keep data) and Check & install again: launcher, autostart and registry entry removed, settings kept
  byte for byte, reinstalled file = published asset. The not-installed card said "Update 1.0.0": fixed, with a UI
  check that fails without the fix.
  Tools 1.0.0 → 1.0.1 (rc.1) by hand, as an owner on 1.0.0 will: download, run, "Update or open installed Arcade
  Tools?" → Install; the installed file = the rc.1 asset, the download removed, one Tools running from its copy.
  Start at login off/on for Lens: the autostart entry removed and restored. Offline (the user's traffic rejected):
  the check says it couldn't connect; Shelf 1.0.0 → 0.4.0 rollback works offline, item kept, file = published
  0.4.0. D31: Recent activity showed the oldest entries first.
  Tools killed (SIGKILL) right after Update on Shelf: Shelf was correctly on 1.0.0 and Tools restarted cleanly from
  its launcher, but the update was missing from Recent activity (D32, fixed). Whole workspace under `e2e.py`: green.
  The same kill left "Roll back to v1.0.0" offered on 1.0.0 (D33, fixed).
  Tested locally: clippy `-D warnings`, `cargo test --test receipt_policy --test updates`, `npm run typecheck`,
  `npm run ui-checks` (with the new UI check).
  Tools rc.1 → rc.2 from inside Tools (Updates page, test channel): the installed file = the rc.2 asset, the history
  line recorded. D34: the new Tools, and Lens, Look and Shelf started by Tools, ran from their mounts with an
  inherited `ARCADE_UNPACKED=1` (fixed; rc.2 superseded). `cargo test --test child_environment` fails without it.
  D35: on rc.2, Update on Clipboard 0.3.1 (self-installed, listed with Review update) failed with "Choose Let Tools
  manage it"; fixed, the hub_lifecycle test reproduces the exact error without the fix (23 passed with it).
  rc.3 (gates started), installed by hand over rc.2 (rc.2 wasn't offered rc.3: D36): the file = the rc.3 asset, the
  download removed, one Tools from its copy. D34 verified: Find started and Lens restarted from Tools run from their
  unpacked copies. D35 verified: Update on Clipboard 0.3.1 installed the published 1.0.0 in one step, Tools manages it,
  both clips kept. D36: that history line had no "to"; fixed with the rc-after-rc offer (rc.3 superseded).
  Wheel 0.5.0 → 1.0.0 the same way: file = published, settings unchanged, delta download (3.8 of 48 MB). After Look
  and Shelf were restarted from Tools (Shelf quit and started: its own restart kept rc.2's inherited marker), no Arcade
  AppImage mount is left. D37: Download with Arcade for Tesseract failed (curl loaded Tools' libnghttp2); fixed.
- D24: a self-installed Tools offers its own update (owner's report from 0.4.6: tray 6 updates, Updates page 5, no
  Tools). D25: the delta gate follows Tools' delta rule (Clipboard rc.2). D26: a quit during start-up withdraws the
  endpoint. Version 1.0.1, CHANGELOG.
- Tested locally (toolchain 1.88.0): `cargo fmt --check`, `cargo clippy --workspace --all-targets -D warnings`,
  `cargo test --test receipt_policy` (8 passed; the new test fails without the fix), `cargo test --test releases`
  (6 passed), and the delta gate on Clipboard's published 0.3.2 and rc.2 AppImages (passes). The quit race has no
  automated test (it needs a quit inside a start-up window of a few milliseconds); the change is reviewed by reading.

## 2026-11-09 (session 2)

- **Not ready to promote rc.10:** TOOLS.md requires local crash reports ("<App> crashed", Copy report, Open
  GitHub issue) and rc.10 had none; no gate checked it. Built (50e5349, D19): Tools installs Link's crash reports,
  Home lists new reports from Tools and every catalog app, CLI test `a_fatal_signal_leaves_a_crash_report`. It
  needed Link 1.0.6's lazy crash folder (CLI-4: `--version` left `crashes/` behind). cargo deny now checks the whole
  workspace (85e46a0, D20: the job had been green while checking only the root package; 10 advisories, each fixed
  or accepted with a reason). Pins, workflows, VENDORED and notices move from Link v1.0.5 to v1.0.6 (cd380d6); the
  vendored files and the design kit are unchanged. Next: PR → green → merge → rc.11 → Gates with
  `update-from: v1.0.0-rc.10`.
- **rc.10 published** (873eab1, PR #47 with D18). **[Gates on rc.10](https://github.com/qa-p1/Arcade-tools/actions/runs/42544104046):
  every gate passed on the published files** (11 of 11 jobs), with `previous: v0.4.6` and `update-from: v1.0.0-rc.9`:
  checksums, manifest and prerelease; conformance; package smoke on Linux, Windows and macOS; upgrade 0.4.6 → 1.0.0
  keeping data and integration; maintenance; resident; tray; N-1; Tier 1 Hyprland and Tier 2 KWin, Mutter, sway, X11;
  delta from 0.4.6 (14.1 of 94.5 MB in 8 requests), signature and tampered chunk; **self-update rc.9 → rc.10 with a
  delta of 8.9 of 94.5 MB (9.5 %), back in the background after 65 s, receipt, history and Start at login agreeing**;
  budgets: PSS background 1.4, window open **252.0** (cap 281), closed 12.0; cold start 388 ms, show 342 ms, first
  start 956 ms; idle CPU 0.0 %, wakeups 0.3 / 11.0 / 0.7 per second; disk 371.5 MB. D18's cold-start question: 388 ms
  here, against rc.7's 350 and rc.9's CI 630 with the cap; no slowdown holds on CI, so no trade goes to the owner.
- **Tools is ready to promote, except B1**: `promote.yml` needs `ARCADE_UPDATE_SIGNING_KEY`, which only the owner can
  create (catalog `LOCAL.md`). rc.10 is the candidate; promote it byte for byte once the key is set.

## 2026-11-08 (session 2)

- **rc.9 published** (b6ac23f, PR #46). [Gates on rc.9](https://github.com/qa-p1/Arcade-tools/actions/runs/42535663129)
  with `update-from: v1.0.0-rc.7`: **every gate passed, the self-update included** (rc.7 → rc.9 with a delta of 8.5 of
  94.5 MB, 9 %, restarted in the background after 67 s; receipt, history and Start at login agree), **except the
  open-window memory**: 297.5 / 333.3 against 281 / 310, the second such reading after rc.6's 301.4. Not re-run to
  green (D18): a memory probe workflow measures the published file on eight runners, with and without
  `MALLOC_ARENA_MAX=2`, to find the cause first.
- **rc.8 not published**: its Release (run 42528082923, from d3f6c5b, PR #45) failed in the Linux bundle's resident
  check. The diagnostics from PR #42 caught it: after `--restart`, `--quit` exited 1 with "didn't respond in time"
  0.85 s later, because the restarted Tools, still starting, missed Link's 150 ms hello window. A real bug for anyone
  typing `--quit`/`--restart`/`--status` just after a (re)start, and the cause of PR #42's one-off failure. Fixed (D17):
  commands wait 2 s; CLI test with a fake Tools that answers hello after 600 ms fails at 150 ms and passes at 2 s. rc.9
  carries it, with Gates on rc.9 as `update-from: v1.0.0-rc.7` (rc.7 has D16). The rc.3 bundle's 25 s hang at the
  first window open is a different step and stays open.
- **rc.7 published** (f5b5ecc, PR #44 with D16). Checked on the published file: installed from the download with the
  test channel, its first check finds `v1.0.0-rc.7`, offers nothing and attempts no install, now by package hash (the
  same check on rc.5 passed only because it had no hash). It cannot pass the self-update gate itself (rc.6 decides
  without D16), so Gates on rc.7 run without `update-from`. rc.8 comes from the next commit, which makes the
  self-update gate print the update state without its chunk index and the receipt when it fails (the rc.6 failure
  printed only chunk hashes); Gates on rc.8 then run with `update-from: v1.0.0-rc.7`.
- **rc.6 published** (d7ad568, PR #43; every Release job green first time). [Gates on rc.6](https://github.com/qa-p1/Arcade-tools/actions/runs/42520824716)
  with `update-from: v1.0.0-rc.5`: the tray test passed (the race is fixed), and so did conformance, package smoke
  on all three OSes, upgrade, maintenance, resident, N-1, Tier 1 + 2 and the delta. Two failures:
  - **Self-update**: rc.5 found rc.6 and offered nothing. Reproduced locally on the published files: a self-installed
    Tools has no package hash, and rc's share the version `1.0.0`, so `is_newer` always said no. rc.5's "offers
    nothing on its own release" check passed for the same wrong reason. Fixed (D16) with a regression test that
    failed before. Next: rc.7, then rc.8 with `update-from: v1.0.0-rc.7`.
  - **Open-window memory**: PSS 301 / RSS 338 MB against budgets 281 / 310. Every other run today measured
    255.9–262.2 MB PSS (30 CI runs, 3 earlier Gates runs, PR #43 on the same code at 260). The rc.5 and rc.6
    AppImages measure the same locally (140.6 vs 141.7 MB, 3 rounds each, alternating), and the runner image and
    WebKit (2.50.4) were the same as rc.5's. Unexplained, one in 35: open item; the budget is unchanged, so rc.8 has
    to pass it.
- **rc.5 published** (f903b6e, PR #42). Its first check on the published binary finds rc.5 and offers nothing
  (local run: no re-offer, no install attempt). [Gates on rc.5](https://github.com/qa-p1/Arcade-tools/actions/runs/42514624358):
  everything passed except the tray test's last section. Reproduced locally (2 of 6 runs on the rc.5 AppImage) and
  traced: a second launch's AppImage launcher exits at once (U1), the test killed the resident before the launch's
  unpacked copy had handed over, so that copy became a foreground instance and the Link-off section's `--background`
  start handed over to it. A test race, not Tools: the test now waits for the hand-over (`handed_over`); 0 of 10
  failures after. Next: rc.6 with it, then Gates with `update-from: v1.0.0-rc.5`. Still open: verify-resident's two
  one-off launch failures (rc.3 bundle, PR #42), now printing their output.
- **rc.4 published** (0ea5ca2, PR #41; first attempt). [Gates on rc.4](https://github.com/qa-p1/Arcade-tools/actions/runs/42506931186)
  with `update-from: v1.0.0-rc.3`: every gate passed (the delta job too, now) except the self-update. Reproduced
  locally on the published files: the gate's `ARCADE_HOME` profile never runs timed checks (fixed in the script),
  and then the real bug (D15): Tools called the installer with `--channel test`, which every installer refuses, and
  retried every minute. The rc.3 → rc.4 delta was 79 KB of 94 MB. Fixed with regression tests (strict test
  installer, no-retry test, equal-version rc test). Next: rc.5 with the fix, Gates on it, then rc.6 and Gates with
  `update-from: v1.0.0-rc.5` (the old Tools runs the new installer, so the fix must be on both sides).
- **Gates on rc.3** ([run 42500704532](https://github.com/qa-p1/Arcade-tools/actions/runs/42500704532)), the
  workflow's first run, on the published files: SHA256SUMS, manifest and prerelease checks pass; conformance (every
  rule), package smoke on the AppImage, exe and dmg, upgrade 0.4.6 → 1.0.0 with data kept, maintenance, resident
  (3 cycles, PID stable), tray (window in 188 ms), N-1 on Link v0.4.4 and v0.4.15, Tier 1 Hyprland and Tier 2
  sway/KWin/Mutter/X11 all pass. Budgets met: PSS background 1.2 / open 257.8 / closed 11.5 MB; cold start 564 ms,
  show 536 ms, wakeups 0.3 bg / 9.7 open / 0.7 closed, disk 371.5 MB. The delta test passed (14.1 of 94.5 MB from
  0.4.6, tampered chunk and bad signature refused), but its step failed afterwards: `tee target/delta.log` ran before
  `target/` existed. The run is red, so rc.3 cannot be promoted; the fix (log to `$RUNNER_TEMP`) goes into rc.4,
  which is needed anyway for the rc.3 → rc.4 self-update.
- **rc.3 published** ([v1.0.0-rc.3](https://github.com/qa-p1/Arcade-tools/releases/tag/v1.0.0-rc.3), from f246c5b,
  PR #40). Release run 42497501163: the first attempt's Linux bundle timed out in `verify-resident.py` (the first
  window open after a background start did not return in 25 s); macOS and Windows passed. The same step passed on
  main CI for this commit, on rc.2's bundle and 3/3 locally on main CI's AppImage, and no reader of the `last_used`
  change runs then. One re-run of the failed job passed and published. **Open:** the hang is unexplained;
  `verify-resident.py` now prints the hung launch's output and the app's processes (09e7838, for rc.4), and Gates
  runs the same check on the published AppImage. Gates on rc.3 started.
- rc.2's Release (run 42492892679, from 6238329) built and checked Linux and Windows, but the macOS job failed
  after its package smoke passed: "Stage the installer" compared `wc -l` as a string, and macOS pads it with
  spaces. Nothing was published (publish needs every bundle). The comparison is numeric now, in Release and CI.
- **Gates workflow (D14).** `gates.yml` runs every exit gate against a published rc's files: download, then
  `SHA256SUMS.txt` and manifest checks, conformance, package smoke on all three installers
  (`verify-package.py --package`), the upgrade from v0.4.6, maintenance, resident, tray and N-1 on the AppImage
  itself, budgets, Tier 1 and Tier 2, and Tools' delta, signature and tampered-chunk checks on the published
  AppImages (`tests/releases.rs` gate test; on 0.4.6 → the 1.0.0 build it fetched 15.3 of 92.7 MB). With
  `update-from`, `verify-self-update.py` lets an earlier rc update itself to this one through GitHub with a delta.
- Found while writing it: a login (background) start counted as use, so Tools' first check never auto-updated
  Tools (put off 6 h); fixed with a test. A successful delta now logs a line, so the self-update gate can prove it.
  The tray test follows the resident process, so it runs on the AppImage (which relaunches unpacked).
- Next: PR → green CI → merge → rc.3 → Gates on rc.3 → rc.4 (a real change, so its bytes differ) → Gates on rc.4
  with `update-from: v1.0.0-rc.3`. Stable stays blocked on B1.
- **Step 8 started.** PR #23 green on every job at f3a609f (version 1.0.0, guide screenshots retaken, release
  steps in `docs/dev/packaging.md` rewritten for rc → Promote) and merged as 7682ac9. `v1.0.0-rc.1` tagged through
  "Tag a release", which started "Release" on the test channel (run 42487791767). Next, against the published
  rc files: upgrade from published 0.4.6 (`verify-upgrade.py`), N-1, desktop and performance; then rc.2 for the
  rc.1 → rc.2 self-update (delta path) under `ARCADE_TOOLS_CHANNEL_OVERRIDE=test`.
- rc.1's Release (run 42487791767) failed in `prepare` before building anything: `check-versions.py` needs
  `tomllib` (Python 3.11+) and that job used ubuntu-22.04's Python 3.10; CI's jobs install 3.12 first. Nothing was
  published. Release runs the workflow from the tag's commit, so rc.1 cannot be rebuilt: the fix goes to main and
  the next candidate is rc.2 (the rc.1 tag stays, as every tag does).
- On Link v1.0.5 (601af05): the Tier 2 smoke polls `--status` instead of a fixed 8 s sleep (the sway job once
  missed Tools' first start), and `perf_budget.py` counts wakeups per thread: CI's first perf run read open-window
  wakeups as -2.3/s, which passes any budget. Measured correctly: about 11/s open (budget 20), D12 corrected.
  PR #23 on 10e29ae was green on every job (Linux, Windows, macOS, Tier 1 Hyprland, all four Tier 2 desktops).
- Design pass (D13): `scripts/verify-design.py` in `scripts/check` holds the UI to the kit (colours, type, tokens,
  spacing scale) and the kit's error wording in UI and Rust; it found and the pass fixed 6 off-scale gaps and 8
  "Could not" messages (one pointed to a Rebuild button that does not exist). `SCREENS_STATES=1` captures empty,
  list, settings and error in both themes for the fleet sheet; reviewing them fixed the error state's header and
  toast. UI checks, typecheck and rustfmt pass locally.
- On Link v1.0.4 (37ba008; Link's crate code is unchanged from 1.0.3, the design kit re-syncs with no differences):
  the desktop workflows run the app from outside the checkout, and CI's Linux job runs `perf_budget.py` against the
  package with the budgets of D12 (3913326). Waiting for PR #23's full run.
- Delta gate, tampered chunk: `hub_lifecycle_updates_download_only_the_changed_chunks` now also has a mirror serve
  wrong bytes for the delta's Range requests (the fake server's `tampered_ranges`): the chunk is rejected (Link's
  per-chunk BLAKE3, then the file's SHA-256, then Tools' own check) and the intact whole file is installed; with the
  whole file tampered too, the update fails and the previous version stays. At rc time the same path runs on the
  published files: rc.N updates itself to rc.N+1 under `ARCADE_TOOLS_CHANNEL_OVERRIDE=test`.
- Upgrade gate script `scripts/verify-upgrade.py OLD NEW` (under `dbus-run-session -- xvfb-run -a`): installs the
  published OLD from a download with Start at login, runs it on a user's settings, tray choices, update state and
  history (in OLD's own file shapes, read back after OLD ran), installs NEW over it while OLD runs, then checks NEW
  replaced the copy in place, kept all of it and Start at login, and moved launcher, command and login entry to
  itself (0.4.6's `app.arcadetools.desktop` must not remain). Dry run: published 0.4.6 (SHA256SUMS verified) → local
  build passes. At rc time it runs against the published rc file. No Tools nightly has ever been published, so the
  Nightly → Stable half of that gate uses the first nightly built from 1.0 (recorded for step 8).
- N-1 (D11): CI runs the tray test's peer checks (hosting, cached menu toggle, Start) with the mock peer served by
  the v0.4.4 and v0.4.15 Link CLIs that the published apps were built with; both pass locally against this build
  (3 s each). The full tray test also passes locally with the overlay built: its `--show-shortcuts` step expected
  the old immediate return and now waits for the overlay to close. Bundling retries twice (GitHub's 504s on
  NSIS/linuxdeploy downloads). Docs: the guide's screenshots come from `screens.mjs` (`SCREENS_DOCS=1`, retaken at
  each version bump), and Features describes channels, signed manifests, deltas and withdrawn releases (d42c210).

- On Link v1.0.3 (6e4ac67): page-out of every private mapping after the window closes (closed PSS 36 → 12) and the
  window-open cap of 281 PSS from CI measurements (D10). Tier 1 Hyprland test fixed: a layer surface has `x/y/w/h`,
  not `at/size`; the pointer now goes to a part of the other window the centred overlay does not cover; Escape goes
  to the focused surface; the app runs from a private Downloads copy (the CI artifact sits in a git checkout, which
  Link treats as a dev build that refuses to install; fixed in Link PR #51 for 1.0.4). Bundler tools are cached in
  CI (a GitHub 504 on NSIS failed a run).
- Performance budgets: Link's new `perf_budget.py` (PR #51) measured locally: cold start 690 ms, show 614 ms, idle
  CPU 0.0 / 0.4 / 0.03 % (background / Home open 60 s / closed), wakeups 0.2 / 2.2 / 0.4 per second, disk 370 MB
  (88 AppImage + 282 unpacked runtime). The CI step joins once Tools moves to Link 1.0.4.
- Done since: schema versions + migrations from every 0.x (D9, a94668e); clean uninstall leaves nothing in a fresh
  home (lifecycle test + package smoke, 67355d2); accessibility checks (axe WCAG A/AA on every tab in both themes,
  Tab reachability with a visible ring, 125 %/150 % scaling, reduced motion; a8591a3) — the kit's tab-panel focus rule
  went upstream (Link PR https://github.com/qa-p1/Arcade-Link/pull/47); native-library notices for the AppImage
  (`scripts/native-notices.py`, 4c238cb; the recorded set comes from the CI artifact).
- CI fixes (5873625): the T3 and migration tests used Linux's legacy folder on every OS (now taken from Link's table
  per platform); the updates test still expected a newer `updates.json` to be refused (D9 reads it). `scripts/check`
  runs `cargo test --no-fail-fast` so one failing binary no longer hides the rest.
- Product bug found by the clean-uninstall smoke (36aa4fa): `--repair` run from another copy (the download) repointed
  the receipt, desktop entry and CLI at that copy; a later uninstall deleted the download and left the installed
  copy. The running copy is adopted only when the recorded file is gone.
- Memory (task: budgets). Measured on Xvfb (no swap locally): background 40 PSS, open 350, closed +20 s 71 vs budgets
  30 / 225 / 30. Causes: Link's trim dropped only `r-xp`, so read-only data (`r--p`: libwebkit ~10 MB, the binary's
  .rodata ~4 MB) stayed resident; the single trim at "manager ready" ran before the tray, Link socket and first
  update check faulted code back in. Link fix in PR #47 (smaps-checked `r--p` trim; also stops reverting written
  `r-xp` mappings, a latent bug). Tools re-trims once after startup settles and after each background update check.
  Result on a local package against the patched Link: background 15–18 PSS (met), closed +20 s 28–34 with swap
  (as on CI runners; 45 without), window open 261–334 vs 225 — WebKitWebProcess keeps ~123 MB of in-use malloc for
  llvmpipe compositing, removable only by UX trades; D10 records the decision (the open cap is set from CI's perf
  job, the owner's option is in catalog `LOCAL.md` §4).
- The Linux package smoke (CI on 7802262) found uninstall leaving `arcade.tools.lock`, `icon-theme.cache` and
  `mimeinfo.cache` in a fresh home: a Link bug, fixed in Link PR #47 (52bd02a). The local package built against it
  passes the whole lifecycle; Tools' CI passes once it pins Link 1.0.2. Release-only `unused_mut` warning in
  `trust.rs` fixed.

## 2026-11-08 (later)

- Link v1.0.1 tagged (a68e801) through its "Tag a release" after the desktop harness passed on main; Link PR
  https://github.com/qa-p1/Arcade-Link/pull/46 moves the template to v1.0.1 and passes `link-ref` explicitly.
- Tools on Link v1.0.1 (a0772f1): T3 flipped to a normal test (legacy folder retired once, conflicts archived under
  `archived-legacy`); full `scripts/check` green locally.
- Step 7 so far: `cargo deny check` clean (advisory updates; zip 2.4 → 9.4, `archive::parse` adapted; crates
  `publish = false`; Link git source allowed), deny job + Dependabot (cargo, npm, actions); `SECURITY.md`; CHANGELOG
  in Keep a Changelog form; Linux identity files (`dev.arcade.Tools.desktop`, scalable + symbolic icons) in the
  AppImage and installed; `arcade-link conformance .` passes every repository rule (ID-1..3, REPO-1/2, REL-1/2,
  LINK-2). CI runs conformance on the package and the fleet memory budget on the AppImage.
- THIRD_PARTY_NOTICES.md generated by `scripts/notices.py` (670 components, licence texts grouped; `--check` in
  `scripts/check`), bundled, and shown by Settings › About › Show licences (UI check covers it and Escape) (4a3e2c4).
- PR #23 CI was red: macOS/Windows built the Linux-only SIGCHLD test, and the package smoke treated U1's relaunch
  (launcher exits 0) as a crash. Fixed in fb9ada9 (the smoke now requires Tools running from its unpacked copy).
- Next: green CI on PR #23 and its timings; remaining step 7 items (schema versions, accessibility, design pass,
  docs/screenshots, clean uninstall, N-1); wire Link's desktop-e2e/tier2 workflows for the RT/UI/PERF rules; then rc.

## 2026-11-08

- D5 download ladder done: `src/delta.rs` (local chunk index from retained packages + installed file, bounded pieces and
  Range requests), `Source::download_from` (delta → whole file resumed from `<sha256>.part`, 3 attempts, 30 s idle),
  saved `<sha256>.manifest.json` beside retained packages and kept by pruning. TL-11's resume test is now a normal test;
  new hub test checks an update fetches < ¼ of the file and that a Range-ignoring host falls back to a full download.
- Catalog `bad` flag done (D5): schema + validator in the catalog, discovery/cache skip, `AppView.withdrawn`, UI notice
  and Updates section, hub test + UI check.
- TL-9 done (D6): `installedChannel`, Nightly badge, pending-switch notice, switch opens the reviewed update,
  Nightly→Stable backs up data first (`src/channel_backup.rs`); lock test flipped, hub test + UI check added.
- TL-1 done: `--show-shortcuts` runs the overlay and waits (`hotkey::run_overlay`), so an AppImage mount outlives it;
  the tray keeps the detached launch. CLI test with a fake overlay fails without the fix.
- TL-5 fixed in packaging: `libxkbcommon.so*` joins `libwayland-client.so*` in `LINUXDEPLOY_EXCLUDED_LIBRARIES`
  (CI, release, `scripts/package`; linuxdeploy splits on `;`), and `verify-package.py` asserts no bundled
  libxkbcommon. Ubuntu 22.04 runners can't reproduce the crash (host = bundled), so typing in the packaged overlay
  on a newer X11 host is part of the rc gate (Tier 2 X11 smoke).
- RD-TOOLS-2 fixed: engine version checks (and the overlay's Hyprland registration, which also runs inside Tools)
  wait by polling `try_wait` instead of the SIGCHLD-based `wait-timeout` crate, which GTK/GLib's own SIGCHLD handler
  starved. Unit test replaces the SIGCHLD handler and fails without the fix (timed out).
- Draft PR qa-p1/Arcade-tools#23 opened for CI; this session watches it.
- RD-TOOLS-3 fixed: Details falls back to the scheduler's last result for the selected channel; the action reads
  "Update to vX" only when one is available, "Up to date" (disabled) when current, "Check for updates" when unknown.
  UI check in `lock.mjs`.
- RD-TOOLS-6 fixed: GTK program name `dev.arcade.Tools` before Tauri starts (window class/app_id), and the Linux
  desktop id is `dev.arcade.Tools` with `app.arcadetools` kept as a legacy id Link cleans up. The Tauri `identifier`
  stays `app.arcadetools` (it keys the Windows installer and macOS bundle). The window class itself is to be checked
  in the desktop harness (PLAN step 6).
- TL-12 fixed: Home names Arcade Tools; optional engine uses (catalog `optional`, Arcade-catalog 382e1f3) never need
  attention, and missing-engine notices read as sentences; Back up shows "Backing up…" and clears the old result;
  Tools' own bundled guide comes from the tree being built (`docs-snapshot.py --self-version`, used by release.yml).
  Other apps' bundled guides are their latest stable at build time by design (Learn fetches newer ones).
- CI's Link checkout (for `tools/e2e.py`) moved from v0.4.0 to v1.0.0.
- VENDORED now records Link v1.0.0 (d60772c) for the release script and design kit; `scripts/arcade-release.py`
  gains the `test` channel and `arcade.css` the emoji font fallbacks, both copied unchanged. This fixed PR #23's red
  `verify-vendored` step ("VENDORED names Link tags ['v0.4.15'], but Cargo.toml pins v1.0.0").
- All audit findings for Tools are fixed except T3 (needs Link 1.0.1).
- Found in step 4: `ARCADE_TOOLS_CHANNEL_OVERRIDE=test` was never read, so the rc gates could not install rc files
  through Tools, and `set_channel("test")` or a restored backup could store Test and make Tools trust unsigned rc
  manifests. Fixed (D5 Test bullet), regression test `tests/channel_override.rs` (own binary: the variable is
  process-wide). Hub test helpers moved to `tests/support/hub.rs`.
- Step 4 (dead code): `cargo machete` clean. Removed the unused second backup implementation
  (`portable_backup.rs`, ~1,300 lines; the app uses `backup.rs` + `archive.rs`), keeping its live export screening
  as `settings_export.rs`; `archive::parse` gained unit tests for symlink entries, expansion bombs and garbage (the
  removed module had tested its own parser for these). Removed `issue_apps`; engines use the bounded
  `read_os_release`. knip: 14 exports used only in their own file are no longer exported; `design/format.ts` is
  vendored. `scripts/tray-resident-e2e.py` (tray, resident, crash recovery, guide screenshot) is not in CI yet:
  step 6 wires it in.
- Step 5 (memory, D7): U1 relaunch + runtime GC, W1/W3b after close, OPEN1 (self-trim + WebKit helper preload,
  bundled `libarcade-trim.so`, checked by `verify-package.py`), TD1 tree PSS on Home. Link's `fleet_budget.py`
  learned to follow unpacked relaunches and `--only` (in Link PR #45, also fixing its dbus arguments, which would
  have stopped the fleet job). The CI budget step lands with the Link 1.0.1 bump; numbers will be recorded here.
- Step 6 (CI, D8): Release builds rc tags only and publishes on the test channel through Link's `app-publish`;
  new `promote.yml` and `nightly.yml` call Link's reusable workflows; `tag.yml` makes rc tags and starts Release;
  network steps have timeouts and retries; the tray/resident e2e runs in CI. CI timing to be measured on the PR.
- Link 1.0.1 is up for review: https://github.com/qa-p1/Arcade-Link/pull/45.
- Next: tag Link v1.0.1, bump Tools to it and flip T3; PLAN steps 5 (memory), 6 (CI), 7 (round 5), 8 (rc).

## 2026-11-07 — paused for the usage-limit reset

Done on the branch (all pushed, core suite green under `tools/e2e.py run`):
- Lock (step 1), manager split (D4), fixes TL-8, TL-4, CLI-2, TL-6, TL-2, TL-3, TL-10, RD-TOOLS-1, TL-7.
- Link v1.0.0 dependency and `Channel::Test` (0fc0b47).
- D5 discovery from the `/releases?per_page=30` listing per channel (b34b615).
- D5 signed manifests (2580fb2): `src/trust.rs`, `resources/update-keys.pub` (empty until B1), test key secret in
  `tests/support` (`TEST_SIGNING_KEY`), FakeRelease signs every release; refusal test in `hub_lifecycle.rs`.
- Fake server honours single `Range: bytes=a-b` / `a-` requests (206 + Content-Range), for the next step.

Next, in order:
1. Download ladder (D5) in `Source::download`: delta from local chunks (installed executable + retained packages in
   `installation::installers`, saved `<sha256>.manifest.json` next to each retained package), Fetch pieces split at
   chunk boundaries to ≤ 4 MiB and coalesced across gaps < 256 KiB into ≤ 8 MiB Range requests, any failure → full
   download; full download resumes from `downloads/<sha256>.part` (`Range: bytes=N-`, 200 restarts, 3 attempts);
   `DOWNLOAD_TIMEOUT` 30 s idle. Then rewrite `an_interrupted_download_resumes_where_it_stopped` (one call, retry
   inside; trickle server must honour Range) and drop its `should_panic`.
2. Catalog `bad` flag + rollback notice; TL-9 (`installedChannel`, badge, backup before Nightly→Stable).
3. TL-1, TL-5, RD-TOOLS-2/3/6, TL-12; T3 after Link 1.0.1. Then PLAN steps 4–8 and rc releases.


Branch `claude/tender-feynman-3vt7dg` from main `60f92ea` (Tools 0.4.6).

- Step 0 done: spec and audit copied into `docs/v1` (D2); signing blocker recorded (D1).
- Next: PLAN.md loop step 1, the behaviour lock (CLI, `--status`, Link messages, data formats, every audit finding as
  an expected-to-fail regression test, fleet rules).
