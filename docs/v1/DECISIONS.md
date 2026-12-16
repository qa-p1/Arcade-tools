# Arcade Tools v1 decisions

Decisions the plan left open, made by the v1 session. Each one cites the part of `dev/v1/README.md` it follows.
Newest last.

## D1 — Stable promotion waits for the signing secret (blocker B1)

The `ARCADE_UPDATE_SIGNING_KEY` Actions secret does not exist and this session cannot create it (Link
`docs/v1/DECISIONS.md` D1). Tools still gets the full verifier: it checks `manifest.json.sig` against the built-in keys,
and the tests sign with throwaway keys made inside each test run. rc releases on the hidden `test` channel need no
signature to be built and published, so all rc work and every rc exit gate continue. `promote.yml` refuses to run
without the secret, so `1.0.0` is promoted only after the owner runs step 1 of catalog `dev/v1/LOCAL.md` and the
public key is committed here as the current key. README: "never publish unsigned stable".

## D2 — Spec and audit copied at catalog `2f2e19b`

`docs/v1/SPEC.md` is `specs/TOOLS.md`; `docs/v1/audit/` holds `AUDIT/tools.md` with its evidence folder,
`FINDINGS.md`, `memory.md` (with the Tools measurement files in `memory-tools/`) and `real-desktop.md`, all from
catalog commit `2f2e19b`. Line references in the spec are for Tools 0.4.6 (`60f92ea`).

## D3 — Known-bug tests, and TL-11 re-measured

A behaviour-lock test for a known bug is `#[should_panic(expected = "KNOWN BUG <id>")]` and its failing assertion
names the finding. It passes while the bug is there; once the fix lands the test stops panicking and fails, so the
marker has to be removed with the fix (PLAN.md step 1: "marked expected-to-fail until step 3 fixes them").

TL-11 said every download is capped at 120 s in total. `tests/lock_downloads.rs` shows otherwise for the blocking
client Tools uses: a 3.4 s body with 200 ms gaps completes under a 1 s timeout, and a 1.5 s gap fails it. reqwest's
blocking `Response` applies the timeout to each read, so it already acts as an idle timeout once the body starts. The
other half of TL-11 holds: there is no Range request, so an interrupted download restarts at byte 0
(`an_interrupted_download_resumes_where_it_stopped`, known bug). Step 3 still sets an explicit 30 s read-idle
timeout as the spec asks, and adds resume.

## D4 — Untangle (skill steps 2–5; both extras chosen by the owner)

Read from the skeleton (`grep` of every item) and the module graph; git history shows `manager.rs` changes in nearly
every commit, whatever the feature. Fixes first, the problems each one solves under it.

- Split `Manager` into one file per area under `src/manager/` (`preferences`, `records`, `checks`, `operations`,
  `self_update`, `uninstall`, `maintenance`, `launch`); `mod.rs` keeps the types, the struct and the shared helpers.
  Mechanical (`impl Manager` blocks moved whole, private methods became `pub(super)`); the compiler checks it.
  - `src/manager.rs` was 3 292 lines with nine unrelated reasons to change; an update fix and an uninstall fix
    touched the same file and re-read all of it.
- Hash installed executables in one place, `Manager::cached_checksum`, keyed by size, times and inode.
  - `record()`'s mismatch branch and `record_from_receipt` called the uncached `checksum` (TL-8: 12 % CPU on Home).
- Work out an app's channel in one function that returns both the selected and the installed channel.
  - `list_catalog` and `checked` each computed `prefs.channels.get(id).or(record.channel)` on their own.
  - The UI could only show the selected one (TL-9).
- One retention rule for installers: keep the installed package and one rollback package per app, applied after
  each successful operation and at startup.
  - `installation::retain` wrote packages that nothing ever removed; `cleanup_interrupted` only knew downloads
    and snapshots (TL-7).
- One "back one step" rule for Escape, in the overlay and in the window: close a picker, then clear a filter, then
  leave a detail or reader view; only the top level closes (the overlay) or does nothing (the window).
  - The overlay's `key` returned "close" for Escape unconditionally (TL-6).
  - The window had no Escape handling at all (TL-3).
- Downloads move into the updater redesign (`specs/LINK.md` §3): one download path with an explicit read-idle
  timeout and Range resume, used by full and delta downloads alike.
  - The timeout was a module constant shared by catalog fetches and installers; nothing could resume (TL-11).

Special cases kept on purpose: the 30 s parent wait in `finish_self_update` (the old process must exit before its
file is replaced) and the per-OS installer kinds (the platforms differ).

## D5 — Updater design (SPEC.md §Updater work, Link `release` API)

- **Link 1.0.0** is the dependency (all crates, one copy), with the `release` feature for manifests and deltas.
- **Channels:** `Stable`, `Nightly`, `Test`. Discovery lists `/releases` (ETag-conditional): Stable is the newest
  published release tagged `vX.Y.Z`; Nightly the newest prerelease tagged `vX.Y.Z-nightly.YYYYMMDD.N`; Test the
  newest prerelease tagged `vX.Y.Z-rc.N`. The old moving `nightly` tag is no longer followed (its builds are
  unsigned, so they could not pass the signature rule anyway). `Test` is never stored or shown: it applies only while
  `ARCADE_TOOLS_CHANNEL_OVERRIDE=test` is set (the release gates): `Channel::followed()` maps every app to Test
  while it is set and a stored Test (an rc's record) to Stable otherwise; `set_channel` refuses Test, backups never
  write it, and a production source refuses to check Test without the override (its manifests are unsigned). No
  hidden CLI flag: the environment variable is the one way in (SPEC allowed either). When the API's anonymous limit is hit, Stable
  falls back to `releases/latest/download/` as before; Nightly and Test report the limit and retry later.
- **Trust:** a release must carry `manifest.json`; Stable and Nightly also `manifest.json.sig`, verified against the
  keys built into Tools (`resources/update-keys.pub`: current and next). The trusted comment must name this app and
  channel. The chosen asset's size and SHA-256 must equal its manifest entry; `arcade-release.json` only supplies
  install arguments. Test manifests are unsigned (Link D4) and are reachable only through the override. Until the
  owner added the public key (B1, done 2026-11-11, key id 960D066D55F93A94), the key file was empty and stable/nightly updates were refused with a
  clear message: never unsigned. Debug-only loopback test sources trust a fixed test key whose secret lives in
  `tests/support`; release builds cannot use it.
- **Chunk store:** the "shared store" is the files Tools already keeps: every installed executable and every retained
  package, each indexed by its own manifest entry (saved next to the package as `<sha256>.manifest.json`), so indexing
  costs nothing and no chunk is stored twice. A file without a saved entry (a pre-1.0 install) is chunked once on
  demand. Missing ranges are fetched with HTTP Range, neighbouring ranges less than 256 KiB apart in one request.
- **Ladder:** delta → full download with resume (`downloads/<sha256>.part`, `Range: bytes=N-`, up to 3 attempts) →
  error. Downloads use a 30 s read-idle timeout. Progress counts the bytes to download, not the file size.
- **Delta details** (`src/delta.rs`): a delta is tried only when it skips at least 20 % of the file; fetched pieces
  are split at chunk boundaries to ≤ 4 MiB and merged into Range requests of ≤ 8 MiB, so memory stays bounded. A
  host that answers a Range request with anything but the exact 206 range fails the delta, which falls back to the full
  download. A response shorter than its own Content-Length is an interruption (resumed); a complete response with the
  wrong bytes is a checksum error (the `.part` is discarded). Startup cleanup keeps `.part` files younger than 7 days.
- **Bad releases:** a catalog app (or `tools`) may list `bad: [{tag, reason}]` (catalog schema, Arcade-catalog
  7549858). Entries name release tags, not versions, because many nightlies share one base version. Discovery skips
  withdrawn tags (the next newest on the channel is offered) and never reuses a cached release that has since been
  withdrawn. Retained packages record their tag, so an installed withdrawn release shows the reason in the app's
  Manage card and in Updates › Withdrawn versions, with the rollback when one is kept.

## D6 — Nightly switch (TL-9, SPEC.md §Updater 2)

- `AppView` reports the selected `channel` and the `installedChannel` separately. Choosing a channel in the card or
  Details stores it and immediately opens the reviewed update for it; declining keeps the choice, and the card and
  Manage card say "Switching to …: not installed yet." until it is installed. An installed nightly shows a Nightly
  badge.
- A channel change counts as an update even to a lower version (`updates::is_newer` already did this; now tested).
- Nightly → Stable backs up the app's settings and data folders (not its cache) to
  `state/channel-backups/<app>/<nightly version>/` with a `backup.json` index, after the download and before the
  swap, and the result message names the folder. One backup per app; a later switch replaces it. Larger than 2 GiB
  refuses the switch rather than fill the disk. The live data is left for the app's own FS-2 downgrade rule, which
  may restore this backup.

## D7 — Memory (PLAN step 5; SPEC.md §Memory, AUDIT/memory.md)

- **U1:** a resident start (no arguments, `--background`, `--settings`) calls Link's `relaunch_unpacked` and exits;
  one-shot calls (`--status`, `--quit`, installers…) return before it, so they never pay for the ~250 MB copy, and a
  copy that is offering to install itself (Downloads) keeps running from its mount. Tools removes unpacked copies of
  every app that no process runs from (`runtime_gc.rs`), keeping each installed app's newest copy of the version
  its receipt names, at startup and after every operation. Link's `remove_unpacked_except` needs the folder key,
  which only the app can compute (it hashes the AppImage's size and time), so Tools decides by name and use instead.
- **W1 + W3b:** 3 s after the last window is destroyed (the audit's minimum before ending the network process, which
  holds only the onboarding flag's localStorage), `release_webkit` then `page_out_hidden`; also once after startup.
  This replaces `resident/memory.rs`, whose PAGEOUT of library pages the audit measured as ineffective.
- **OPEN1:** while the window is open, `runtime::trim` 2 s after the page is ready and every 20 s; WebKit's helper
  processes load `libarcade-trim.so` (Link's preload trimmer, vendored and built by `prepare-overlay.py`, placed in
  the AppImage's `usr/lib`) through `LD_PRELOAD`, set in `main` only when the library is inside `$APPDIR`. Link's
  child environment already drops entries inside `$APPDIR`, so apps Tools starts never inherit it. OPEN2 (software
  compositing) is not applied: motion is unproven and the spec doesn't list it.
- **TD1:** Home shows each app's tree PSS (descendants plus its AppImage's FUSE helper) on Linux; other platforms
  keep the main process's resident size.
- **Budgets** are Link's `tools/fleet/budgets.json` (`xvfb` section in CI: background and closed 30 PSS / 50 RSS,
  window open 225 / 310). Tools CI measures its packaged AppImage with Link's `fleet_budget.py --only tools` once it
  pins Link 1.0.1 (the version that can follow an unpacked relaunch).

## D8 — CI and releases on Link's shape (PLAN step 6, Link SPEC §4)

- **Release** (`release.yml`) runs only on a release-candidate tag `vX.Y.Z-rc.N` whose base is the app version (the
  built files already say `X.Y.Z`, so promotion needs no rebuild). It keeps the LTO build matrix and every package
  gate, then hands the installers (`release-<os>` artifacts, spaces in names replaced) to Link's reusable
  `app-publish.yml`: a hidden prerelease on the test channel with `arcade-release.json` and an unsigned manifest.
  `tag.yml` creates only rc tags and starts Release on them (a tag pushed with the workflow token starts no workflow).
- **Promote** (`promote.yml`, Link `app-promote.yml`) republishes a verified rc's bytes as `vX.Y.Z` with a signed
  manifest; it publishes nothing without `ARCADE_UPDATE_SIGNING_KEY` (B1).
- **Nightly** (`nightly.yml`, Link `app-nightly.yml`) republishes main CI's tested installers as
  `vX.Y.Z-nightly.YYYYMMDD.N`, signed. They are CI's non-LTO builds, by design: a nightly is exactly what was
  tested, and LTO only matters for the stable files, which come from Release. The old moving `nightly` release is
  no longer updated (D5 stopped following it); it is kept, never deleted.
- **CI** keeps one job per OS (lint, tests, package, package smoke). Every apt, npm and Playwright step has a timeout
  and three tries. Linux also runs `scripts/tray-resident-e2e.py` (tray host, resident window, single instance,
  crash recovery, Link-off quit) on the debug build the tests produced, with Link's cached CLI.

## D9 — Schema versions and the downgrade rule for Tools' own files

README Round 5: every settings and data file carries a schema version, with migrations tested from each released 0.x,
and Stable reads data from a newer Tools without breaking it.

| File | Schema | Notes |
|---|---|---|
| `preferences.json` | `schema` 1 (new) | 0.x wrote none: read as 0 (the same fields), stamped 1 on load and on every save, restored backups included |
| `tray-preferences.json` | `schema` 1 (new) | same rule |
| `updates.json` | `schema` 1 (since 0.2) | a higher schema was refused, which would have stopped update checks after a downgrade; now read |
| `update-history.jsonl` | none | append-only lines; unknown fields are ignored on read and the file is never rewritten |
| receipts, self-update plans, backups, channel backups | `schema` 1 | unchanged (Link receipts; Tools-written plans and archives) |
| `maintenance/latest.json`, caches | — | regenerated reports and caches, not user data |

A file from a newer Tools keeps its higher schema number and every field this version does not know (a flattened
map), so a Nightly → Stable switch never loses settings; the switch also backs up the app's data first (D6). The
three 0.x shapes (0.1.0; 0.2.0–0.2.1; 0.3.0–0.4.6), each in its own folder (`<data>/arcade-tools` until 0.3.8), are
loaded in `tests/schema_migrations.rs`; the tray file in `tray::settings` tests.

## D10 — Window-open memory on Xvfb is above the 225 PSS ratchet; no UX trade to close it

PLAN's checklist asks for every per-app budget. Link's `budgets.json` `xvfb` section gives Tools 30/50 in the
background and after close, 225/310 with the window open, and calls the open and closed caps *ratchets*: "set to
today's achievable value, lowered as items land" (AUDIT/memory.md §7). The 225 came from the audit's lab estimate for
OPEN1 (210–228), not from a run of `fleet_budget.py`.

Measured 2026-11-08 with `fleet_budget.py --only tools --section xvfb --settle 30 --open tools --close-wait 20` on the
AppImage packaged locally (Ubuntu 24.04 and its WebKitGTK, Mesa 25.2 llvmpipe, 4 CPUs like GitHub's runners; CI
packages on 22.04, so the WebKit it bundles differs, one more reason the cap below comes from CI), PSS / RSS in MB:

| state | 0.4.6 code before this session | with Link's `r--p` trim and trims after startup | budget |
|---|---|---|---|
| background | 40 / 43 | **14.6–17.6 / 15.5–18.6** | 30 / 50 |
| open, at the gate's 6 s | 350–398 | 329–334 / 363–368 | 225 / 310 |
| open, after the helpers' 20 s trim | — | 261 / 278 | 225 / 310 |
| closed +20 s | 71 | 28–45 (29 and 34 with swap, 45 without) | 30 / 50 |

CI's own run (ubuntu-22.04 runner, the WebKit Tools ships, Link v1.0.2, 2026-11-08): background **12.6 / 13.3**,
window open **267.7 / 293.2**, closed +20 s **35.8 / 38.7**. Closed was over its 30 PSS because W3b's page-out
skipped the heap and the written pages of library mappings (libLLVM's RELRO alone is 6.6 MB under llvmpipe); Link
1.0.3 pages out every private mapping of a hidden app: locally background 15 → 4 and closed 29–34 → 12 PSS, reopen
latency unchanged (mean 1.41 → 1.40 s over 8 reopens). A second CI run gave open 263.3 / 288.8 and closed 36.0 / 38.8, so Link 1.0.3's
`budgets.json` sets Tools' open cap to **281 PSS** (267.7 + 5 %), RSS unchanged at 310.

What is left with the window open is WebKitWebProcess: 211 MB anonymous, of which ~123 MB is glibc malloc in use
(two thread arenas of 40 and 38 MB plus a 45 MB heap; `malloc_trim` already returns the free pages). Under llvmpipe
that is mostly compositing layers. The audit names only two levers that remove it, and both change UX: compositing
off (OPEN2, −50/−40, unproven motion) and paging out the open window (OPEN3, swap-in on interaction). README's rule is
that UX must not get worse, so neither is applied.

**Decision.** Tools keeps the UX-neutral set (U1, W1, W3b, OPEN1 with Link 1.0.2's trim). The open-window cap stays a
ratchet: it is set from Tools' own CI perf job (the same command on `ubuntu-24.04`, task 14) to the measured value
plus at most 5 %, stated in `budgets.json` with this decision as its source, and it is only ever lowered. The
background budget is met as written, and closed is held to 30/50 as written. README's fleet-level open-window budget
(PSS ≤ 500 / RSS ≤ 680) is checked at the Fleet step. Whether to trade UX for memory (OPEN2) is the owner's call,
listed in catalog `dev/v1/LOCAL.md`.

## D11 — N-1: which peers, and how they are run

PLAN's gate is that the rc talks to the previous released versions of its peers over Link. Tools' Link traffic with
an app is the tray (own → hosted, the hosted menu, a toggle, Start from the manifest) and status. The released apps
speak the Link of the release they were built with: Look and Clipboard v0.4.4, Find and Lens v0.4.14, Box and Shelf
v0.4.15 (Wheel has no Link crate pin).

**Decision.** CI runs the tray end to end a second and third time with the mock peer served by the v0.4.4 and v0.4.15
`arcade-link` CLIs (the oldest and newest Link among published apps; between them the library changed only its design
kit, install code and peer descriptions, not the wire format, so v0.4.14 is covered), while the current CLI watches the tray and reads status. Mocks are used instead of the published apps
because they exercise the same protocol code without each app's GUI, engines and 30 s of start-up per run. When apps
ship 1.0 on Link 1.0.x, the pair moves to the Link of the previous stable release of each peer.

## D12 — Performance budgets (cold start, show, idle CPU and wakeups, disk)

README asks for idle CPU ≈ 0 % with bounded wakeups (background and with the default page open), cold start, show
latency and disk use within budget, without numbers. Link's `perf_budget.py` measures them on the package in a private
Xvfb profile, and the limits live in the `perf` block of Link's `budgets.json`, beside the memory budgets (D7, D10).

**Decision.** Tools' limits, set from a local run of the same tool (cold start 690 ms, show 614 ms, CPU 0.0 / 0.4 /
0.03 %, wakeups 0.2 / 2.2 / 0.4 per second, disk 370 MB) with headroom for CI runners and llvmpipe: cold start
1500 ms, show 1000 ms, background and closed CPU 0.5 % and 5 wakeups/s, Home open 2.0 % and 20 wakeups/s, disk
400 MB. CI fails on any of them (exit 1) and on a metric it could not measure. Like D10, they are ratchets: lowered
once CI's measurements show room, never raised without a new decision here. Disk counts the installed AppImage and
its unpacked copy (U1, ~88 + 282 MB): the unpacked copy is what makes start and show fast and memory low.

**Correction (Link 1.0.5).** The open-window wakeups above (2.2/s locally) and CI's first figure (-2.3/s) were
undercounts: `perf_budget.py` differenced whole-tree totals, so threads that exited during the window (WebKit's
workers) took their lifetime of context switches out of the count. Counted per thread (Link 1.0.5), Tools' open
window does about 11 wakeups/s locally (11.2); background 0.2 and closed 0.4 were unaffected. The budget of 20
still holds, with less headroom than recorded; it stays a ratchet.

## D13 — Design pass: what "from the kit" means, and how it stays true

README's design pass asks that fonts, icons, spacing, colours and error wording come from the Link design kit, with
the same states (empty, list, settings, error; light and dark) captured for every app. STANDARD §11 checks colours and
font sizes only; §4 also says "Nothing off-scale" for spacing, and §9 fixes the error form.

**Decision.** `scripts/verify-design.py` (run by `scripts/check`, so CI's check job on every OS) fails on a colour
literal, a px font size or a font family outside the kit's variables, an undefined `var(--token)`, a padding, margin
or gap off the kit's spacing scale (1 px hairlines allowed), and a "Could not / Failed to / Unable to" message in the UI
or in Rust outside logging. The pass snapped six off-scale gaps (22, 28, 30 → 24 or 32; the Connections indent is
now the row's own `--sp-14 + --tile + --sp-12`) and rewrote eight Rust messages to "Couldn't <verb> <thing>. <Reason>.
<What to do>." One of them sent people to a "Rebuild" button that does not exist; it now says changes show after Tools
restarts, which is what happens. `screens.mjs` with `SCREENS_STATES=1` captures the four states in both themes for
the fleet sheet (`dev/v1/fleet-screens/`). Looking at them found the error state's header still reading "Loading your
apps…" and its toast repeating the bare reason; both now say "Couldn't list your apps".

## D14 — Exit gates on the published files: the Gates workflow, and what the self-update gate proves

PLAN Release §2 runs every exit gate against the published rc files, never a local build; CI and Release test what
they build. README: "Nothing ships unverified".

**Decision.** `gates.yml` (workflow_dispatch on an rc tag) is that run. One job downloads the rc's files from its
release, refuses a draft or a non-prerelease, checks `SHA256SUMS.txt` and the unsigned manifest
(`arcade-link verify-manifest --unsigned --files`) and hands the checked files to every other job as artifacts; the
gate scripts come from the tag's commit. It covers each PLAN gate that has a published file to test: conformance on
the AppImage; `verify-package.py --package` on the AppImage, exe and dmg (the Windows and macOS smoke); the upgrade
from the previous stable release (default `v0.4.6`); maintenance and resident checks; the tray test on the AppImage
itself and with the published apps' Link as the peer (N-1); the memory and performance budgets; Tier 1 and Tier 2.
`promote.yml` is run only on an rc whose Gates run is green.

- **Delta, signature, tampered chunk.** The previous stable release (0.4.x) has no manifest, so no copy of it can
  fetch 1.0.0 with a delta through GitHub, and rc manifests are unsigned (D1, B1). The `delta` job therefore runs
  Tools' own updater code (`tests/releases.rs`, `ARCADE_TOOLS_GATE_DELTA=OLD:NEW`) on the two published AppImages:
  NEW is served by the local release host with a manifest signed by the test key, Tools checks the signature, builds
  the delta from OLD and assembles NEW byte for byte; a tampered chunk falls back to the intact file and a bad
  signature is refused. Measured on 0.4.6 → the 1.0.0 build: 15.3 of 92.7 MB fetched.
- **Self-update through GitHub.** With `update-from` set, `verify-self-update.py` installs that earlier rc in a
  private profile with automatic updates on for Tools and the test channel forced, starts it as login does and
  touches nothing. It passes only if the first check replaces it with this rc's bytes, the restarted copy runs in
  the background, the receipt and history agree, and Tools logged the delta (a successful delta now prints
  "Downloaded <file> with a delta: N of M bytes"; before, only a failed one left a trace). So PLAN's "Tools updates
  itself twice" is rc.N → rc.N+1 through the test channel, then rc.N+1 → 1.0.0 after Promote (Release §4).
- **Found by writing it.** A background start counted as use, so the auto-update policy ("not used in the last
  10 minutes") put Tools' own update off from the first check to the next one, 6 hours later; a login start now
  leaves "last used" at 0 (`desktop.rs`, test `a_background_start_is_not_use`). An AppImage relaunches from its
  unpacked copy and the launcher exits, so `tray-resident-e2e.py` follows the resident process by its private
  ARCADE_HOME instead of the PID it started; a binary extracted from the AppImage is not a substitute (WebKit's
  helper path is relative to the AppDir, and AppRun's GTK environment is missing). The macOS release job compared
  `wc -l` output as a string, which macOS pads with spaces; it compares numbers now (rc.2 failed on it).

## D15 — An rc installs as Stable; a release that fails to install is not retried automatically

The rc.3 → rc.4 self-update gate (Gates run 42506931186, then reproduced locally on the published files) found that
Tools could not install any rc: it called the installer with `--channel test`, and the install contract (Tools' own
`--install`, every app's, and `/ARCADECHANNEL` on Windows) takes stable or nightly only. Tools rolled back,
restarted, and its first check a minute later tried again, every minute. The delta itself worked: 79 KB of 94 MB.

**Decision.** D5 already says Test is never stored, so an rc installs as Stable: installers get the stored channel,
the receipt is checked against it, and at equal versions an installed rc and the next rc are compared by package
hash, not by channel (`is_newer` compares stored channels). README: a failed update must never become a loop, so a
Tools release that fails to install is marked like a rollback (`updates.rolledBack`), and Tools' own auto-update now
honours that mark as apps' already did (it ignored even a manual rollback). A newer release or an update by hand
clears it. The test installer now refuses any other channel, as the real ones do, which is why the tests had not
caught it. Since the old Tools runs the new installer, the self-update gate needs two rc's with this fix: rc.5, then
rc.6 with `update-from: v1.0.0-rc.5`.

The gate's profile also changed: it set `ARCADE_HOME`, which marks a test profile in which Tools never runs timed
update checks, so no update could have happened. It now uses a private `HOME` and XDG folders, as a user has.

## D16 — A self-installed AppImage's executable hash stands for its package hash

Gates on rc.6 (run 42520824716, `update-from: v1.0.0-rc.5`) found rc.6 on GitHub but rc.5 offered no update, and
never updated (reproduced locally on the published files). Every rc of a release carries the same version, since
the last one is promoted byte for byte as `1.0.0`, so at equal versions `is_newer` decides by the installed package
hash. Tools installed from the downloaded file has a receipt but no record of the package it came from, so that hash
was unknown and the answer was always "no update". rc.5's "offers nothing on its own release" check (PROGRESS) passed
for the same wrong reason.

**Decision.** An AppImage installs by copying itself, so its executable is the package, byte for byte (the self-update
gate asserts exactly that). An AppImage that installed itself, with a receipt and no record from Tools, takes its
executable's hash as the package hash (`record_from_receipt`; adoption already did this, and now shares it). Bytes
replaced outside Tools under a record Tools wrote still get no hash, as before: they came from an unknown package, so
an equal version is not offered over them (the Wheel lifecycle test locks that). Other kinds unpack an installer, so their package hash stays unknown until Tools
installs them, as before: an equal-version rc is not offered to a self-installed Windows or macOS Tools. That matters
only on the test channel; stable versions always differ.

Since the old Tools makes this decision, the self-update gate needs two rc's with the fix: rc.7, then rc.8 with
`update-from: v1.0.0-rc.7`.

## D17 — Commands wait 2 s for the running Tools to answer

rc.8's Release failed in the Linux bundle's resident check (run 42528082923): after `--restart`, the next `--quit`
exited 1 with "Arcade Tools didn't respond in time", 0.85 s after the last close/reopen cycle. The same check had
failed once before on PR #42 (and the rc.3 bundle hung once at a different step). The diagnostics added then show the
cause: the restarted Tools had written its endpoint and was starting GTK and WebKit, and the command's `hello` used
Link's 150 ms `HELLO_TIMEOUT`, which is the liveness probe for background checks. A person's `--quit`, `--restart` or
`--status` right after a restart, or soon after a login start, could fail the same way, and `--status` reported such a
Tools as not running. The start-up check that keeps legacy folders from moving under a running Tools used the same
probe.

**Decision.** These commands, and the folder check, connect with 2 s, the time Link's server itself waits for a hello.
A Tools that is not running still fails at once (no endpoint, or the connection is refused), so only a live but busy
Tools is waited for. A CLI test serves a fake Tools that answers `hello` after 600 ms: it failed with 150 ms and
passes with 2 s. Link's background probes keep 150 ms. Since Release and Gates run from the tag, rc.8 stays
unpublished and the fix goes into rc.9, with the self-update gate run as `update-from: v1.0.0-rc.7`.

## D18 — Window-open memory has two levels on CI; find the cause before any rc passes on it

Gates on rc.9 (run 42535663129, `update-from: v1.0.0-rc.7`) passed every gate, the self-update included (rc.7 → rc.9
with a delta of 8.5 of 94.5 MB, back in the background after 67 s), except the open-window memory: PSS 297.5 / RSS
333.3 against D10's cap of 281 / 310. rc.6 measured 301.4 / 338.3. Every other run measured 255.8–262.2 PSS: 30 CI
runs and three Gates runs, rc.7's among them. Background (1.3) and closed (11.3) were normal in both high runs, and
so were the runner image and the WebKit installed. Locally the same file measures 141 at 6 s on every run (full speed
or pinned to one CPU): the memory peaks at 2.4 s and is flat from 4.4 s, so the sample does not sit on a slope there.
The high level is about 40 MB above the normal one, about one glibc thread arena of the WebKit process (D10 found two
of 38–40 MB), which a thread gets or not depending on lock contention; this is a hypothesis, not yet a finding.

The cap stays at 281 (D10: it is only lowered) and a run that fails it is not re-run until it passes: two of five
Gates runs measured above it, so the budget was not met. The memory probe workflow (run 42536860332) measured rc.9's
published AppImage on eight `ubuntu-22.04` runners (five CPU models) with the gate's own command, then with
`MALLOC_ARENA_MAX=2`:

| | runs | open-window PSS (MB) |
|---|---|---|
| default | 8 | 256.6, 256.9, 257.1, 259.1, 260.5, **298.0, 302.2, 307.5** |
| `MALLOC_ARENA_MAX=2` | 8 | 252.2–253.5 |

`scripts/open-memory.py` shows where it goes at the normal level: the WebKit process holds 72 MB in 28–30 thread
arenas and 25 MB in `[heap]`; capped, 3 arenas hold 26 MB and `[heap]` 68 MB. So the hypothesis holds: glibc gives a
thread its own arena when the main one is contended, how many the WebKit process made while the window opened
depended on timing, and every arena keeps the memory it handed out.

**Decision.** Tools caps malloc arenas at two, for itself and the WebKit processes it starts, unless the user set
`MALLOC_ARENA_MAX` (`platform::cap_malloc_arenas`, first in `main`: WebKit's processes inherit the variable, Tools
itself gets `mallopt`). Apps and installers Tools starts do not inherit it (`child_environment` removes it; a test
binary locks both). It removes the high level and lowers the normal one by about 4 MB. Fewer arenas means more lock
contention, so the gate's perf command was run on rc.9 with and without the cap, two rounds each, alternating (local,
4 CPUs): show 574 → 582 ms (means of 6), first start 1522 → 1391 ms, open-window wakeups 14.8 → 10.9 per second,
idle CPU 0 both, cold start 621 → 687 ms (means of 4; the ranges overlap, 581–637 and 602–750). Cold start may be
about 10 % slower, which four samples cannot settle. That is the wait from clicking the launcher, with Tools not
running, to its window, so it is a real cost if it holds: about 66 ms, against about 40 MB less while the window is
open on the starts that took the high level, and inside the 1500 ms budget the gate checks on every rc. If rc.10's
gate or later runs show it holds, this trade is recorded in catalog `LOCAL.md` for the owner with D10's OPEN2. They
did not: on CI, with the cap, PR #47's build measured 630 ms and rc.10's gate 388 ms (rc.7 without it, 350), so no
trade is recorded. rc.10's gate measured window-open PSS at 252.0. The cap stays 281 until rc.10's figures are in; lowering it is a Link `budgets.json`
change.


## D19 — Crash reports were missing from the 1.0 candidates

TOOLS.md §Crash reports (and the owner checklist) asks for "<App> crashed" with "Copy report" and "Open GitHub
issue", reviewed before anything is sent, and ARCADE_APP.md RT-4 for every app's own reports. rc.1–rc.10 had
neither: Tools never installed Link's crash handler and listed no reports. No exit gate checked it, so rc.10's green
Gates did not cover it; it was found while moving Box onto Link's runtime. rc.10 is therefore not a promotion
candidate.

- Tools installs `runtime::install_crash_reports` first in `main`. A CLI test sends SIGSEGV to the running binary and
  finds the report under `arcade/tools/crashes/`.
- `crashes.rs` lists the reports of Tools and every catalog app that are not dismissed, reads one (only a
  `*.crash` name in that app's folder), and remembers dismissals in `crashes-dismissed.json`, which forgets files
  Link has pruned. Home reads the list when shown, like health; nothing polls.
- The notice offers only View and Dismiss; Copy and Open GitHub issue live in the report dialog, so nothing leaves
  the machine before the text was on screen. The issue link is built in Rust from the catalog repository (checked
  against the owner allowlist), cut at a line boundary to GitHub's URL limit with a note; the browser shows it for
  the user to submit or not. A UI check covers the order (no issue before viewing), Escape and Dismiss.

## D20 — cargo deny checks the whole workspace

Found while setting up Box's `deny.toml` (2026-11-09): Tools' root `Cargo.toml` is itself a package, so
`cargo deny check` gathered only that crate's 266 dependencies and skipped the desktop app's (Tauri, GTK, zbus,
the overlay). The "clean cargo deny" of step 7 and rc.1–rc.10 therefore covered only part of Tools. CI now runs
`cargo deny --workspace --all-features check`. Across the workspace, a yanked `async-executor` 1.14.0 is updated
and ten "unmaintained" notices are accepted in `deny.toml`, each with its reason. None is a known vulnerability.
All come through Tauri 2 (urlpattern's unic-* crates, gtk-rs 0.18's proc-macro-error), zbus 5 (zvariant,
zbus_names, zvariant_derive) or cosmic-text (ttf-parser), with no maintained replacement that those can take yet.
Licences, bans and sources pass across the workspace.

## D21 — The open-window gate's second level was runner speed, not PR #49; one more trim and Link's arena cap

PR #49 (crash reports, D19/D20, Link v1.0.6) failed only the open-window gate: 309.3 / 346.7 MB PSS / RSS against
281 / 310. It was not the PR's code. The memory probe on **unchanged rc.10** (run 42750339792, 8 runners) measured
247.6–251.5 on seven runners and 281–295 on the eighth, where the gate's own command failed at 289.5. That runner
was the slow one (its dependency step took 108 s against 27–55 s). The difference was entirely WebKitWebProcess's
file-backed pages, 104 MB instead of 56 (libwebkit2gtk 34, libLLVM 18, libjavascriptcoregtk 16 MB). Link's WebKit
trimmer dropped those clean code pages once 2 s after the helper started and then every 20 s; when the page was
still loading at 2 s, the code it ran afterwards stayed resident until 22 s, past the gate's 6 s sample. rc.10's
252.0 and PR #47's 253.3 were samples on normal runners, so rc.10's green Gates did not prove the budget either. The
arena cap (D18) does reach WebKit: `/proc/<pid>/environ` of both helpers holds `MALLOC_ARENA_MAX=2` on both builds.
Ruled out with evidence: `install_crash_reports` (no thread, environment change or exec), Link's v1.0.5..v1.0.6 diff
under `crates/` (nothing in relaunch, trim or the fleet tool), the crash-report UI (the gate opens Settings; the
process breakdown is the same for rc.10 and the branch).

- **Fix (Link v1.0.7, Link D14):** for its first 15 s a WebKit helper's trimmer trims again each time the page
  faults stop, then every 20 s as before. Locally the gate command on PR #49's own AppImage read 302–351 MB before
  and 265–274 after, idle or with every CPU busy.
- **Also found (rc.10 has it):** apps and installers Tools started inherited `MALLOC_ARENA_MAX=2`, against D18. The
  AppImage launcher set the cap and the unpacked relaunch (U1) passed it on; the resident then took it for the
  user's value and did not remove it. Link v1.0.7's `relaunch_unpacked` drops a cap its process set, with a test that
  failed before. Tools now uses Link's `runtime::cap_malloc_arenas` (Link D13) instead of its own copy, because only
  Link's cap is known to the relaunch and to `childenv::sanitize`.
- **Verification without re-running to green:** the memory probe can now measure a CI run's AppImage (`run`), and
  adds a pass with every CPU busy while the window opens (locally, that load reproduced the high level with rc.10's
  trimmer). A failing
  memory gate in CI now runs `open-memory.py` and uploads `memory.json` with the breakdown.
- **Background reading (1.4 MB PSS, 2 processes), unchanged since rc.3:** the two processes are the AppImage launcher,
  exited but not yet reaped by `fleet_budget.py` (0 MB), and the unpacked resident. 1.4 MB is the resident after
  `page_out_hidden` 15 s after start: PSS counts only pages in RAM, and the runners have swap (about 13 MB sits there;
  the same state reads 14–15 MB on a machine without swap). It is a real measure of RAM held, not a measurement bug.

Diagnosed with Fable 5.2's advice (owner rule, catalog PROGRESS 2026-11-10); reviewed, reproduced and fixed here.

**Follow-up (2026-11-10): the busy-CPU pass.** The probe on PR #49's CI build (run 42758214825) read 206–222 MB in
every pass on 7 runners, except the pass that keeps every CPU busy from 1 s before the open through the 6 s sample:
289.7 on runner 7, 263.0 on runner 3, 206–217 elsewhere (rc.10's trimmer read 292–296 in that pass). Locally the
excess at 6 s was file-backed code in the web process while the page was still loading, gone about 1 s after its CPU
went quiet. Before changing the gate on that, CI must show the same, judged by this rule fixed before the results:
on every runner, (a) the busy pass's 6 s excess over its own end-of-timeline level is file-backed in the web process,
with heap + arena + anon within 5 MB of the end level, and (b) the series falls to that runner's default-pass level
and stays there. A runner with anonymous growth, or that does not settle, means real memory: the gate is not changed.

**Result (probe run 42764576055, PR #49's CI build, 7 runners; runner 4 lost its apt step to the mirror outage):**
default passes 217.4–220.4 MB with the web process's file-backed part at 20.7–21.0. Busy pass, per second:

- (a) **met on all 7.** Five runners had already settled at 6 s (206.7–215.7, web file 19.8–20.7). Runners 1 and 8
  read 293.9 and 292.8 at 6 s with web file 101.0 and 94.7; their heap + arena + anon was 3.8 and 4.3 MB above the
  end level. The excess is file-backed code in the web process.
- (b) **met for the load, with one thing the rule did not foresee.** Every runner fell to its default-pass level
  (206–222) by 7–10 s after the open and stayed there, load or not, until about 27–29 s, when every runner rose to
  252–266 with web file at 60 and heap + arena + anon unchanged. That is not the load (the spinners end at 11 s):
  it is Tools' first update check, which every process delays by 60 s after its start (`FIRST_CHECK`,
  `src/updates.rs:16`); the probe opens the window 32 s after the start, so the check lands 28 s after the open and
  the page re-renders. The 20 s periodic trim before it shows at 24–27 s (186–199).

So the high 6 s reading under load is the page still loading, and the gate may wait for the app to be quiet (D22).
What the update check does to an open window is real and within the 281 cap (266 at most here), and it bounds how
far the cap can be lowered: recorded as an open item, with the trimmer's settle check after such a burst as the
possible follow-up. Still open: under load the gate's close request did not close the window (seen on CI once and
locally), so the busy pass's "closed" figures are not used.

## D22 — The open-window gate measures the open, idle window

Link's `fleet_budget.py` slept a fixed 6 s after opening the window. With every CPU busy the page was still loading
then on some runners, and the sample read its code (D21's result above). From Link v1.0.7 the gate measures 6 s
after the open when the app's process tree used under 5 % of a CPU in the 2 s before, and otherwise after its first
quiet 2 s; an app that is not quiet within 30 s fails the gate. An idle runner is measured exactly as before, never
earlier than 6 s, and the budget is unchanged. It does not measure load-time peaks; neither did the fixed 6 s (idle
runs peak at 268–312 MB at 2 s), and load time is held by the performance budgets (cold start, show latency).

## D23 — Quit always quits; the "close under load" item was Link's harness

- **Close under load (open item since rc.9):** not a Tools bug. Link's fleet harness `tools/fleet/wmclose.c` flushed
  and exited, and a loaded X server dropped its WM_DELETE_WINDOW unread (7 of 13 local runs; 0 of 10 with `XSync` +
  `XCloseDisplay`). Fixed in Link 1.0.7 (Link #61). Tools needed no close fix.
- **Install-relaunch quit (Link real-fleet e2e run 42988304697):** after `--install --silent` relaunched the
  installed copy, `app.quit` was answered but the process (same pid as the endpoint) was still running 15 s later.
  Not reproduced locally in 13 runs of the same check on the same code (rc.10 = c68b245 minus docs): headless, inside
  the e2e's own X session, and with all 12 cores saturated. The quit path's cleanup (presence, tray host and
  renderer, index watcher, then the event loop's exit) is best effort, but nothing bounded it.
- **Decision:** a quit request starts a 5 s watchdog. If the cleanup or the event loop's exit hasn't ended the process
  by then, Tools writes `Quit did not finish within 5 s (stuck in: <step>)` to stderr (its log) and exits. A quit
  can no longer leave Tools running with its endpoint alive, and the next occurrence names its own cause. Link's
  e2e now also prints each thread's state and kernel wait channel when an app does not quit.

## D24 — A self-installed Tools is managed for its own updates (1.0.1)

- **Owner's report (2026-11-21, Tools 0.4.6):** the tray said 6 updates; the Updates page offered 5, and never Tools.
- **Cause:** Tools' first-run install writes its own receipt as `SelfManaged`, so its class is `SelfInstalled`. The
  self-update, rollback and auto-update checks already accept a self-installed Tools, but the app view's `managed`
  flag counted only `Managed` and `LegacyManaged`, and the Updates page, Home, the sidebar count and "Review all"
  list only managed apps. The tray counts every available update. So a self-installed Tools, which is how Tools is
  normally installed, could never update itself from its window. The same code is in 0.4.6 and 1.0.0; it is not
  specific to the owner's machine.
- **Decision:** the app view treats Tools' own `SelfInstalled` install as managed, the rule `checks.rs` already uses.
  Other apps installed outside Tools are unchanged (they still need "Let Tools manage it"). Test:
  `receipt_policy::a_self_installed_tools_offers_its_own_update` (fails before the change).
- **Existing installs:** 0.4.6 and 1.0.0 cannot offer this update from inside, so those installs move to 1.0.1 once by
  hand (download it and run it; it replaces the installed copy). From 1.0.1 on, Tools updates itself.

## D25 — The delta gate follows Tools' own delta rule (1.0.1)

- Clipboard rc.2's gate failed: the delta from 0.3.2 fetched 7,908,165 of 15,751,672 bytes (50.2%), and the gate
  demanded under half. Tools' rule (`delta::plan`) takes a delta when it skips at least a fifth of the file, and the
  owner's earlier decision (#54) is that the gate checks whatever Tools chooses.
- **Decision:** when Tools plans a delta, the gate checks that the download fetched no more than the plan's requests
  and less than the whole file, then the tampered-chunk and signature checks as before. Run on Clipboard's real
  0.3.2 and rc.2 AppImages: passes, and the tampered chunk is still rejected.

## D26 — A quit during start-up withdraws the endpoint (1.0.1)

- `Presence::start` serves Link before the presence is stored in Tools' state, so an `app.quit` in between found no
  presence to drop and exited with the endpoint left behind (Link replaces stale endpoints, so the effect was small).
- **Decision:** the quit marks Tools as quitting under the presence lock while it takes the presence; start-up, under
  the same lock, drops a presence it would have stored after a quit. Either order withdraws the endpoint.

## D27 — The Updates page lists every update the tray counts (1.0.1)

- **Found in the real-user run (2026-11-21, Tools 1.0.0):** Lens 0.4.2, Shelf 0.4.0 and Wheel 0.5.0 installed from
  their own downloads, then Check for updates. The tray said "Updates (3)"; the Updates page said "You're up to
  date", and the app cards only said "Let Tools manage it to enable updates". The same mismatch as D24, for every app
  installed outside Tools: the tray counts each installed app with a newer release, the page listed only managed apps.
- **Decision:** the page, Home and the sidebar badge count what the tray counts: every installed app but a
  development build. A row for an app installed outside Tools says so. On Linux its Review update runs the update
  operation, which already adopted such an install with the latest release in one step (`adopts_on_update`, now one
  function shared by the operation and the app view); on Windows and macOS the row offers "Let Tools manage it",
  after which the update is listed as usual. Development builds are no longer checked, so the tray doesn't count
  them either. Tests: `receipt_policy::an_app_installed_outside_tools_lists_its_update_and_updates_in_one_step`, UI
  check "Updates: an app installed outside Tools lists its update, as the tray counts it (1.0.1)".

## D28 — One app's unreadable release is that app's error, not a failed check (1.0.1)

- **Found in the same run:** Clipboard 0.3.1 installed; its newest stable release (0.3.2) has no `manifest.json`.
  The check recorded that as the whole check's failure: the page showed "Couldn't finish the last check. Check your
  connection and try again." over the empty state, although Lens, Shelf and Wheel had been checked and had updates.
- **Decision:** only a transport failure (`network`, `rate_limited`) fails the check, and it still stops further
  requests. Any other error stays on that app's channel (`latest.error`), and the page names the app: "Couldn't
  check Arcade Clipboard v0.3.1 for updates: …". The bad-release test in `tests/updates.rs` now asserts that: no check
  failure, the app's error set, its cache and last good version kept.

## D29 — App cards show the last check's result (1.0.1)

- **Found in the real-user run:** after "Let Tools manage it", Shelf 0.4.0 was managed and listed on the Updates
  page, but its card on Apps showed no update until the card's own check button was pressed. The card read only
  this session's per-app checks; the detail view already fell back to the scheduler's last result (`latestFor`).
- **Decision:** cards use `latestFor` as the detail view does. UI check "Apps: a card shows the update the last check
  found, without its own check (1.0.1)".

## D30 — A missing app file is one health issue, fixed by Repair (1.0.1)

- **Found in the real-user run:** deleting Find's AppImage (managed by Tools) showed three issues on Home: "The
  registry executable is missing." with **Remove entry**, "An Arcade launcher or command link is broken." with
  Repair, and "An install receipt points at a missing file." with Repair. Repair on the third fixed all three (the
  file came back byte for byte the published 1.0.0); Remove entry, the first button, would have dropped Find from
  Link's registry.
- **Decision:** when the installed file of an app Tools manages is missing and Repair can reinstall it, that is the
  only issue shown for the app: "Its app file is missing. Repair installs it again; settings and data are kept." The
  stale registry entry and the broken launchers are what Repair fixes, so they are not listed separately. Other
  wordings are plain too (an app Tools didn't install; the copy kept for rolling back). Test: the health part of
  `hub_lifecycle_health_and_reviewed_uninstall_all` asserts one issue for the app, with Repair.

## D31 — Recent activity: the newest 20, newest first (1.0.1)

- **Found in the real-user run (rc.1):** after a rollback, "Just now" was the last row of Recent activity. The
  backend returns the history newest first (`Manager::history`, up to 200); the page took `slice(-20).reverse()`,
  which is the oldest 20, oldest first. After twenty entries the newest updates and rollbacks were not shown at all.
- **Decision:** the page keeps the first 20 as returned. A repair (same version before and after) reads "v1.0.0
  reinstalled", and errors shown on the page drop the internal code prefix (`network: `, `unavailable: `). UI check
  "Updates: recent activity lists the newest first and says what a repair did (1.0.1)" fails without the change.

## D32 — The history line is written before the cleanup (1.0.1)

- **Found in the real-user run (rc.1):** Tools was killed (SIGKILL) right after "Update" on Shelf 0.4.0. The update
  itself was complete and correct (file = published 1.0.0, receipt 1.0.0, Shelf restarted, its item kept), but
  Recent activity had no "0.4.0 → 1.0.0": the line was appended only after pruning the installer cache and the
  unpacked copies, which is where the kill landed.
- **Decision:** `operate_locked` writes the history line (and remembers the rollback) right after the operation,
  then cleans up. A history write error after a successful operation is still returned, as before. Covered by the
  existing operation tests (`hub_lifecycle`, 23 passed); the kill window itself is not reproducible in a test.

## D33 — A kept copy of the installed build is not a rollback (1.0.1)

- **Found in the real-user run (rc.1), with D32:** after the SIGKILL, Previous versions said "Arcade Shelf v1.0.0 now
  · v1.0.0 kept — Roll back to v1.0.0". The update had installed 1.0.0 but never committed its own kept copy (on the
  next start Tools removed that orphan snapshot, as designed), so `<id>.previous.json` still described the copy from
  the earlier rollback: 1.0.0, the build now installed. Rolling back would have reinstalled the same build (the
  checksum check passes), and 0.4.0 was no longer kept by Tools.
- **Decision:** `rollback_version` offers no rollback when the kept copy's executable hash is the installed record's.
  The installation itself was correct throughout (file = published 1.0.0, receipt 1.0.0, item kept). Test: the
  rollback part of `hub_lifecycle_install_update_rollback_repeated_updates_and_uninstall` fails without the change.

## D34 — Programs Tools starts don't inherit the unpacked-copy marker (1.0.1)

- **Found in the real-user run (rc.2):** after Tools updated itself from inside Tools (rc.1 → rc.2), the new Tools ran
  from `/tmp/.mount_Arcade…/usr/bin/arcade-tools` with `ARCADE_UNPACKED=1`. So did Lens, Look and Shelf, started by
  Tools: each kept a FUSE helper resident, which U1 (AUDIT/memory.md) removed. Tools' unpacked copy sets
  `ARCADE_UNPACKED=1`; Link 1.0.7's child environment passed it on, and to the started app `1` means "already the
  copy, never relaunch". Link 1.0.13 removes it from children, but Tools pins Link 1.0.7.
- **Decision:** `platform::sanitize` (used for apps, installers, the new Tools after a self-update and engine probes)
  removes `ARCADE_UNPACKED` after Link's sanitize. The update helper keeps Tools' environment, as before; it starts
  the new Tools through `spawn_detached`, which removes it. Moving Tools to Link 1.0.13+ is left for 1.0.2. Test:
  `child_environment` fails without the change.

## D35 — Update adopts an app that installed itself, decided by its class (1.0.1)

- **Found in the real-user run (rc.2):** Clipboard 0.3.1, installed from its own download, was listed on the Updates
  page as "installed outside Tools" with Review update (D27). Update then failed: "unmanaged: Choose “Let Tools
  manage it” for this app first." The one-step path required `old.is_none()`, but `Manager::record` builds a record
  from an app's own receipt, so only a registry-only (Manual) app ever took it. D27's test checked the listing, and
  the existing update test covered only a registry-only copy. Recent activity also showed the code prefix.
- **Decision:** the one-step adopt-and-update runs when `adopts_on_update(id, class)`; the record no longer matters.
  Recent activity rows go through `plain()` like the page's other errors. Tests: the self-installed case added to
  `hub_lifecycle_adopting_or_updating_a_pre_installer_copy_installs_the_release` fails without the change with the
  exact rc.2 error; the UI check for Recent activity fails without `plain()`.

## D36 — One-step update history; the next rc on the test channel (1.0.1)

- **Found in the real-user run (rc.3):** Update on Clipboard 0.3.1 (installed from its own download) now works: the
  file equals the published 1.0.0, the receipt says Tools, Clipboard restarted from its unpacked copy, both clips
  kept. But its history line had `"to": null`, so Recent activity read "from 0.3.1" only: the one-step path returns
  from `adopt_inner`, which never sets `history.to`.
- **Also found:** rc.2, which Tools had installed under the test override, was never offered rc.3. The record says
  Test, the receipt says stable (Test is never stored, D5); `Manager::record` compared them as written, treated the
  mismatch as "changed outside Tools" and dropped the package hash, and at equal versions (every rc is "1.0.1") only
  the hash shows an update. Real users never use the test channel; the owner and the gates do.
- **Decision:** the one-step path sets `history.to` from the new record. `Manager::record` compares the record's
  channel as stored. Tests: `hub_lifecycle_adopting_or_updating_a_pre_installer_copy_installs_the_release` (the
  history line) and `a_self_installed_appimage_sees_the_next_rc_of_the_same_version` (the rc after a Tools-installed
  rc) each fail without the change.
- **Not changed:** the one-step update keeps no rollback copy of the app's own 0.x install (the two-step "Let Tools
  manage it", then Update, keeps the adopted copy). Rolling back would restore a receipt managed by the app itself, so
  the app would leave Tools again; left for the owner to decide.

## D37 — The Tesseract download runs with the user's environment (1.0.1)

- **Found in the real-user run (rc.3):** Home said Lens needs Tesseract; Open Engines → Download with Arcade →
  Download failed: "curl: symbol lookup error: /lib/x86_64-linux-gnu/libcurl.so.4: undefined symbol:
  nghttp2_option_set_no_rfc9113_leading_and_trailing_ws_validation". Link's `engines::download_tesseract` (1.0.7 and
  still 1.0.13) runs curl, the AppImage's `--appimage-extract` and its `--version` with the caller's environment;
  Tools' `LD_LIBRARY_PATH` starts with its own `usr/lib`, whose `libnghttp2.so.14` is older than the system curl
  needs. So on a current distribution the one-click download never worked, in 1.0.0 either.
- **Decision:** `engines::download_tesseract` in Tools does Link's Linux steps (same pinned URL and SHA-256, same
  engines folder and launcher) with `platform::sanitize` on each program; Windows and macOS still call Link. Checked
  on the test desktop: the sanitized steps download the file (SHA-256 = the pinned one), unpack it, and Tesseract
  5.5.3 runs with eight languages. Test: `engine_download` (a fake curl records its environment) fails against Link's
  function. Link itself should sanitize there too (a Link PR); Tools can call it again once it moves to that Link.

## D38 — The installed file's hash decides, even at an equal version (1.0.2)

- **Found in the real-user run (1.0.1):** Tools installed rc.2; rc.3 and rc.4 were then installed by hand over it.
  Released 1.0.1 (= rc.4) was offered as "1.0.1 → 1.0.1": at equal versions `Manager::record` kept the record without
  comparing the file, so it still held rc.2's package hash, and at equal versions the hash is what shows an update.
- **Decision:** the cached executable hash decides whenever the record has one; only a file that can't be hashed
  (missing: Repair) or a record without a hash falls back to the version. A changed file drops the package hash, so
  an equal version is not offered over it. Test: `a_hand_installed_build_of_the_same_version_is_not_offered_again`
  fails without the change.

## D39 — The one-step update keeps the version it replaced (1.0.2)

- **Owner's call on D36's open item:** keep it, and keep the app managed after a rollback.
- **Decision:** when Update installs the release over an app that installed itself (`adopt_inner` with a download),
  Tools records the app as it was (from its own receipt) and keeps the snapshot as the previous installation, as a
  managed update does; the app's own `.previous` copy wins when it made one. Roll back reinstalls that copy through
  its own installer and claims the receipt, so Tools still manages the app. An app without a receipt (a manual file
  that ignores `--install`) keeps nothing, as before: Tools could not reinstall it. A path Tools may not snapshot
  leaves the update without a rollback copy rather than failing it. Test: the self-installed part of
  `hub_lifecycle_adopting_or_updating_a_pre_installer_copy_installs_the_release` rolls back to 1.0.0, managed by
  Tools, then updates again; it fails without the change ("no retained previous version").

## D40 — A slow engine check is not a missing engine (1.0.2)

- **Found in the real-user run (1.0.1):** Home briefly said "3 things need attention" and, after a fresh login on
  2026-11-22, "Tesseract OCR is missing" with Tesseract installed and working; Check again cleared it. At login all
  seven apps start together and Tesseract's first `--version` reads it from a cold disk; the 2 s check timed out and
  Home counted the timeout as missing.
- **Decision:** `Engine::detect_current` tries a timed-out check once more with 15 s (`detect_patiently`), and Home
  does not report an engine whose check still timed out (the Engines page shows the error). A delay before counting
  was considered and rejected: it hides the same false report a little later. Test:
  `a_slow_engine_is_found_on_the_patient_second_try`.

## D41 — Error messages fade (1.0.2)

- **Found in the real-user run (1.0.1):** a failed download's message followed the user across pages for about ten
  minutes, until closed.
- **Decision:** an error fades after 12 s (a notice after 5 s), and neither fades while the pointer or focus is on it,
  so it can be read and copied. A failed operation stays in Recent activity. UI check: "An error message fades on its
  own, but not while the pointer is on it".

## D42 — The Tesseract download dialog says what happens on this system (1.0.2)

- Linux said "On Windows, finish the installer that opens". Windows keeps that sentence; macOS says it uses Homebrew;
  Linux says Arcade checks the download and sets it up. UI check on the Engines tab.

## D43 — rc builds are named in Recent activity and Previous versions (1.0.2)

- Every rc of a release carries its version, so between two rcs Recent activity said "v1.0.1 reinstalled" and Previous
  versions "Roll back to v1.0.1". History lines carry `fromBuild`/`toBuild` and the app view `rollbackBuild`: the
  release tag without its "v" when it says more than the version ("1.0.1-rc.3"); stable releases have none, so
  nothing changes there. Display only; `from`, `to` and `rollbackVersion` keep the versions the logic compares.

## D44 — The tray mark has a dark edge (1.0.2)

- Linux can't reliably ask a panel its colour, and the white mark disappeared on light panels (openbox's tint2 in
  the real-user run, XFCE's default). The white mark keeps its pixels and gains a one-pixel translucent dark edge, so
  it reads on light and dark panels alike. macOS (template image) and Windows (taskbar contrast) keep their marks.
  Test: `the_white_mark_has_a_dark_edge_and_keeps_its_white`.

## D45 — Link 1.0.15 (1.0.2)

- Tools pinned Link 1.0.7. Link 1.0.11+ drops the unpacked-copy marker from children (D34's workaround removed) and
  1.0.15's `engines::download_tesseract` runs every program with the user's environment (D37's copy removed; the
  `engine_download` test now calls Link's function). Link 1.0.10's uninstall also removes the app's runtime copies,
  which `runtime_gc` already tolerates (it removes only what exists).

## D46 — Disk budget 405 MB (1.4.0)

- Link 1.5.0's sound kit embeds its clips in the binary (about 0.8 MB), and disk counts it twice: in the AppImage and
  in its unpacked copy (D12). CI measured 401.0 MB against D12's 400 (1.3.0 measured 399.6). The owner accepted the
  size, so Tools' disk limit is 405 MB; the other D12 limits are unchanged. Link's budgets.json at the tooling ref
  (v1.1.2) still says 400, so `scripts/perf-budgets.py` copies it with this one override, and fails once Link's own
  limit reaches it, so the override is dropped then. Still a ratchet.
