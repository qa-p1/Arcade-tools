<script lang="ts">
  import AppMark from '../components/AppMark.svelte';
  import KeyChips from '../components/KeyChips.svelte';
  import { relativeInSentence } from '../lib/format';
  import { ui } from '../lib/state.svelte';
  import { refresh } from '../lib/controller';
  import { api, listsUpdates, type AppView, type CrashSummary, type HealthIssue, type Operation, type UpdateState } from '../lib/api';
  import type { ShortcutsIndex } from '../lib/shortcuts';
  import CrashReport from '../components/CrashReport.svelte';
  import type { ShellTab } from '../lib/tabs.svelte';
  import Icon from '../components/Icon.svelte';
  import { currentMinor } from '../lib/controller';

  type Props = {
    active: boolean;
    apps: AppView[];
    updates: UpdateState | null;
    shortcuts: ShortcutsIndex | null;
    busy: boolean;
    onOpen: (app: AppView) => Promise<void>;
    onCheckNow: () => Promise<void>;
    onSelectTab: (tab: ShellTab) => void;
    onFix: (app: AppView, operation: Operation) => Promise<void>;
    run: (action: () => Promise<void>, label?: string) => void;
  };
  let { active, apps, updates, shortcuts, busy, onOpen, onCheckNow, onSelectTab, onFix, run }: Props = $props();
  let issues = $state<HealthIssue[]>([]);
  // Both cards show rarely (after an update; once on macOS), so they load only then and stay out of the shell.
  let WhatsNewView = $state<typeof import('../components/WhatsNew.svelte').default | null>(null);
  let MacOfferView = $state<typeof import('../components/MacShortcutsOffer.svelte').default | null>(null);
  $effect(() => {
    if (!WhatsNewView && ui.onboardingComplete && ui.whatsNewSeen !== currentMinor()) void import('../components/WhatsNew.svelte').then((module) => WhatsNewView = module.default);
    if (!MacOfferView && active && shortcuts?.os === 'macos' && !ui.macOffered) void import('../components/MacShortcutsOffer.svelte').then((module) => MacOfferView = module.default);
  });
  // Home shows what each app does and how to reach it. Whether a process runs is plumbing: it lives in the app's
  // details and the tray, and Home speaks up only when something is broken (plan move 3).
  const installed = $derived(apps.filter((app) => app.installed));
  const updatesAvailable = $derived(apps.filter((app) => listsUpdates(app) && updates?.apps[app.id]?.updateAvailable && !updates.apps[app.id]?.heldBack));
  const lastChecked = $derived(updates?.lastCheck ? relativeInSentence(updates.lastCheck * 1000) : null);
  let showIssues = $state(false);
  const appName = (id: string) => apps.find((app) => app.id === id)?.name ?? (id === 'arcade.tools' ? 'Arcade Tools' : id);
  /** The app's own global shortcut (the first one it registers), shown on its tile. */
  const shortcutFor = (id: string) => shortcuts?.arcade.find((shortcut) => shortcut.app === id && shortcut.keys.length > 0) ?? null;
  /** Installed by Tools, but its program is gone: the one thing a tile itself offers to fix. */
  const broken = (app: AppView) => app.managed && !app.healthy;
  const fixLabels: Record<HealthIssue['fixAction'], string> = {
    repair: 'Repair', adopt: 'Let Tools manage it', remove_stale_registry: 'Remove entry', remove_stale_receipt: 'Remove record',
    open_settings: 'Open settings', check_updates: 'Check for updates', open_engines: 'Open Engines', open_shortcuts: 'Open Shortcuts',
  };
  const onlyIssue = $derived(issues.length === 1 && issues[0].canFix ? issues[0] : null);

  async function loadHealth(): Promise<void> {
    issues = await api.health();
  }

  // Crash reports are read when Home is shown, like health; nothing polls (RT-6).
  let crashes = $state<CrashSummary[]>([]);
  let viewing = $state<CrashSummary | null>(null);
  async function loadCrashes(): Promise<void> {
    crashes = await api.crashReports();
  }
  async function dismissCrash(crash: CrashSummary): Promise<void> {
    await api.dismissCrash(crash.app, crash.file);
    await loadCrashes();
  }

  async function fix(issue: HealthIssue): Promise<void> {
    const app = apps.find((candidate) => candidate.id === issue.app);
    switch (issue.fixAction) {
      case 'repair':
      case 'adopt':
        if (app) await onFix(app, issue.fixAction);
        else await api.fixHealth(issue.app, issue.fixAction);
        break;
      case 'open_settings': await api.openAppSettings(issue.app); break;
      case 'check_updates': await onCheckNow(); break;
      case 'open_engines': onSelectTab('engines'); return;
      case 'open_shortcuts': onSelectTab('shortcuts'); return;
      default: await api.fixHealth(issue.app, issue.fixAction);
    }
    await loadHealth();
  }

  // Repair completion refreshes apps; update the health notice with it.
  $effect(() => {
    void apps;
    if (active) void loadHealth().catch(() => undefined);
  });
  $effect(() => {
    if (active) void loadCrashes().catch(() => undefined);
  });
</script>

<div id="panel-home" class="tab-panel" role="tabpanel" aria-labelledby="tab-home" tabindex="0" hidden={!active}>
  <header class="page-head">
    <div>
      <h1>Home</h1>
      <p class="sub">
        {ui.loaded ? (installed.length === 1 ? '1 app, ready when you are' : `${installed.length} apps, ready when you are`) : ui.loadError ? "Couldn't list your apps" : 'Loading your apps…'}
      </p>
    </div>
    <div class="page-actions">
      <button type="button" class="btn" disabled={busy} onclick={() => run(onCheckNow)}><Icon name="refresh" size={14} />Check for updates</button>
    </div>
  </header>

  {#if WhatsNewView}<WhatsNewView {onSelectTab} {run} />{/if}
  {#if MacOfferView}<MacOfferView {active} os={shortcuts?.os ?? ''} {run} />{/if}

  {#if updatesAvailable.length}
    <div class="notice ok" role="status">
      <Icon name="updates" />
      <span class="row-main">{updatesAvailable.length === 1 ? `An update is ready for ${updatesAvailable[0].name}` : `${updatesAvailable.length} updates are ready`}</span>
      <button type="button" class="btn sm primary" onclick={() => onSelectTab('updates')}>Review</button>
    </div>
  {/if}

  {#each crashes as crash (`${crash.app}/${crash.file}`)}
    <div class="notice danger crash-notice" role="status">
      <Icon name="alert" />
      <span class="row-main"><span class="row-title">{appName(crash.app)} crashed {relativeInSentence(crash.created * 1000)}</span>{#if crash.message}<span class="row-sub">{crash.message}</span>{/if}</span>
      <button type="button" class="btn sm" onclick={() => (viewing = crash)}>View report</button>
      <button type="button" class="btn sm ghost" disabled={busy} onclick={() => run(() => dismissCrash(crash))}>Dismiss</button>
    </div>
  {/each}
  <CrashReport crash={viewing} appName={viewing ? appName(viewing.app) : ''} onClose={() => (viewing = null)} {run} />

  {#if issues.length}
    <section class="home-issues" aria-labelledby="home-health-heading">
      <div class="notice warn">
        <Icon name="alert" />
        <span class="row-main" id="home-health-heading">{onlyIssue ? `${appName(onlyIssue.app)}: ${onlyIssue.reason}` : issues.length === 1 ? '1 thing needs attention' : `${issues.length} things need attention`}</span>
        {#if onlyIssue}
          <button type="button" class="btn sm primary" disabled={busy} onclick={() => run(() => fix(onlyIssue), appName(onlyIssue.app))}>{fixLabels[onlyIssue.fixAction]}</button>
        {:else}
          {#if showIssues}<button type="button" class="btn sm ghost" disabled={busy} onclick={() => run(loadHealth)}>Check again</button>{/if}
          <button type="button" class="btn sm ghost" aria-expanded={showIssues} onclick={() => showIssues = !showIssues}>{showIssues ? 'Hide' : 'Show'}</button>
        {/if}
      </div>
      {#if showIssues && !onlyIssue}
        <div class="list issue-list">
          {#each issues as issue (`${issue.app}:${issue.kind}:${issue.path ?? ''}:${issue.reason}`)}
            <div class="row">
              <div class="row-main"><div class="row-title">{appName(issue.app)}</div><div class="row-sub">{issue.reason}</div></div>
              {#if issue.canFix}<button type="button" class="btn sm" disabled={busy} onclick={() => run(() => fix(issue), appName(issue.app))}>{fixLabels[issue.fixAction]}</button>{/if}
            </div>
          {/each}
        </div>
      {/if}
    </section>
  {/if}

  <section class="section" aria-labelledby="home-installed-heading">
    <div class="section-head"><h2 id="home-installed-heading">Your apps</h2>{#if lastChecked}<span class="meta">Updates checked {lastChecked}</span>{/if}</div>
    {#if installed.length}
      <div class="home-grid">
        {#each installed as app (app.id)}
          {@const shortcut = shortcutFor(app.id)}
          <article class="card home-tile" class:broken={broken(app)} aria-labelledby="home-tile-{app.id}">
            <div class="home-tile-top">
              <AppMark id={app.id} />
              <div class="row-main">
                <div class="row-title" id="home-tile-{app.id}">{app.name}</div>
                <div class="row-sub home-tile-pitch">{app.tagline || app.pitch}</div>
              </div>
            </div>
            {#if broken(app)}
              <div class="home-tile-alert" role="status"><Icon name="alert" size={14} /><span>Its app file is missing.</span></div>
            {/if}
            <div class="home-tile-actions">
              {#if shortcut}<span class="home-tile-keys" title={shortcut.title}><KeyChips keys={shortcut.display} os={shortcuts?.os ?? 'linux'} /></span>{/if}
              <span class="spacer"></span>
              {#if broken(app)}
                <button type="button" class="btn sm primary" disabled={busy} onclick={() => run(() => onFix(app, 'repair'), app.name)}>Fix</button>
              {:else}
                <button type="button" class="btn sm" disabled={busy || app.starting} aria-label="Try it: {app.name}" onclick={() => run(() => onOpen(app), app.name)}>Try it</button>
              {/if}
              <button type="button" class="btn ghost icon-only sm" title="Settings" aria-label="{app.name} settings" disabled={busy} onclick={() => run(() => api.openAppSettings(app.id), app.name)}><Icon name="settings" size={15} /></button>
            </div>
          </article>
        {/each}
      </div>
    {:else if !ui.loaded && ui.loadError}
      <div class="notice danger" role="alert"><Icon name="alert" /><span class="row-main">Couldn't list your apps. {ui.loadError}</span><button type="button" class="btn sm" onclick={() => run(refresh)}>Retry</button></div>
    {:else if !ui.loaded}
      <div class="home-grid">{#each [0, 1, 2] as item (item)}<div class="card home-tile"><div class="home-tile-top"><span class="glyph-tile skeleton"></span><div class="row-main"><div class="skeleton line home-skel-a"></div><div class="skeleton line home-skel-b"></div></div></div></div>{/each}</div>
    {:else}
      <div class="empty-state">
        <Icon name="apps" size={24} />
        <h3>No Arcade apps yet</h3>
        <p>Pick an app from the catalog. Nothing installs until you review and confirm it.</p>
        <div class="btn-group"><button type="button" class="btn primary" onclick={() => onSelectTab('apps')}>Browse apps</button></div>
      </div>
    {/if}
  </section>
</div>

<style>
  .home-issues { margin-top: 12px; }
  .issue-list { margin-top: 8px; }
  .home-grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(210px, 1fr)); gap: 12px; }
  .home-tile { display: flex; flex-direction: column; gap: 14px; padding: 14px; }
  .home-tile + .home-tile { margin-top: 0; }
  .home-tile-top { display: flex; align-items: flex-start; gap: 12px; min-width: 0; }
  .home-tile .row-title { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  /* What the app does: two lines kept free, a third when it needs one. A row shares its tallest tile's height. */
  .home-tile-pitch { display: -webkit-box; overflow: hidden; -webkit-box-orient: vertical; -webkit-line-clamp: 3; line-clamp: 3; min-height: calc(2 * 1.45em); line-height: 1.45; }
  .home-tile-actions { display: flex; align-items: center; gap: 4px; margin-top: auto; min-height: var(--h-control-sm, 28px); }
  .home-tile-keys { display: inline-flex; min-width: 0; overflow: hidden; }
  .home-tile-alert { display: flex; align-items: center; gap: 6px; color: var(--danger-ink); font-size: var(--fs-small); }
  .home-tile.broken { border-color: var(--danger-ink); }
  .spacer { flex: 1; }
  .home-skel-a { width: 60%; }
  .home-skel-b { width: 40%; margin-top: 8px; }
</style>
