<script lang="ts">
  import { onDestroy } from 'svelte';
  import AppMark from './AppMark.svelte';
  import Icon from './Icon.svelte';
  import KeyChips from './KeyChips.svelte';
  import { api, appEvents, type AppView } from '../lib/api';
  import { launchApp } from '../lib/controller';
  import { ui } from '../lib/state.svelte';
  import type { ShortcutsIndex } from '../lib/shortcuts';

  type Props = {
    active: boolean;
    apps: AppView[];
    shortcuts: ShortcutsIndex | null;
    run: (action: () => Promise<void>, label?: string) => void;
    onFinished?: () => void;
  };
  let { active, apps, shortcuts, run, onFinished }: Props = $props();

  // One step per installed app with a global shortcut, in the order Home lists them. Steps already confirmed or
  // skipped are left out, so the tour resumes where it stopped.
  const steps = $derived(
    apps
      .filter((app) => app.installed || app.managed)
      .map((app) => ({ app, shortcut: shortcuts?.arcade.find((item) => item.app === app.id && item.keys.length > 0) ?? null }))
      .filter((step): step is { app: AppView; shortcut: NonNullable<typeof step.shortcut> } => step.shortcut !== null),
  );
  const remaining = $derived(steps.filter((step) => !ui.tour.done.includes(step.app.id)));
  const current = $derived(remaining[0] ?? null);
  const position = $derived(current ? steps.length - remaining.length + 1 : steps.length);

  // live: Tools hears the app's own `shortcut.used`; otherwise the step offers Try it and "It worked".
  let live = $state(false);
  let confirmed = $state(false);
  let watching = '';
  let advance: ReturnType<typeof setTimeout> | null = null;

  $effect(() => {
    const step = current;
    if (!active || !step) return;
    const key = `${step.app.id}/${step.shortcut.id}`;
    if (key === watching) return;
    watching = key;
    live = false;
    confirmed = false;
    void api.tourWatch(step.app.id, step.shortcut.id)
      .then((answer) => { if (watching === key) live = answer.live; })
      .catch(() => { if (watching === key) live = false; });
  });

  const unlisten = appEvents.tourShortcut((pressed) => {
    const step = current;
    if (!step || pressed.app !== step.app.id) return;
    confirmed = true;
    advance = setTimeout(() => run(() => markDone(step.app.id)), 900);
  });

  onDestroy(() => {
    if (advance) clearTimeout(advance);
    void unlisten.then((stop) => stop());
    void api.tourStop().catch(() => undefined);
  });

  async function save(done: string[], finished: boolean): Promise<void> {
    ui.tour = { finished, done };
    await api.setTour(done, finished);
  }

  async function markDone(id: string): Promise<void> {
    advance = null;
    watching = '';
    const done = [...new Set([...ui.tour.done, id])];
    const finished = steps.every((step) => done.includes(step.app.id));
    await save(done, finished);
    if (finished) {
      await api.tourStop();
      onFinished?.();
    }
  }

  async function end(): Promise<void> {
    await api.tourStop();
    await save(ui.tour.done, true);
    onFinished?.();
  }

  async function restart(): Promise<void> {
    watching = '';
    await save([], false);
  }
</script>

{#if steps.length}
  <section class="card tour" aria-labelledby="tour-heading" aria-live="polite">
    {#if current && !ui.tour.finished}
      <div class="tour-head">
        <h2 id="tour-heading">Try your shortcuts</h2>
        <span class="meta">{position} of {steps.length}</span>
      </div>
      <div class="tour-step">
        <AppMark id={current.app.id} />
        <div class="row-main">
          <div class="row-title">{current.shortcut.title || current.app.name}</div>
          <div class="row-sub">
            {#if confirmed}It works.{:else if live}Press it now, from any app. Tools is listening.{:else}Press it, or use Try it, then tell Tools it worked.{/if}
          </div>
        </div>
        <span class="tour-keys" class:ok={confirmed}><KeyChips keys={current.shortcut.display} os={shortcuts?.os ?? 'linux'} /></span>
        {#if confirmed}<span class="tour-check"><Icon name="check" size={18} /></span>{/if}
      </div>
      <div class="btn-group">
        {#if !live && !confirmed}
          <button type="button" class="btn sm" onclick={() => run(() => launchApp(current.app, 'foreground'), current.app.name)}>Try it</button>
          <button type="button" class="btn sm primary" onclick={() => run(() => markDone(current.app.id))}>It worked</button>
        {/if}
        <button type="button" class="btn sm ghost" disabled={confirmed} onclick={() => run(() => markDone(current.app.id))}>Skip</button>
        <span class="spacer"></span>
        <button type="button" class="btn sm ghost" onclick={() => run(end)}>End tour</button>
      </div>
    {:else}
      <div class="tour-head">
        <h2 id="tour-heading">Your shortcuts</h2>
        <span class="spacer"></span>
        <button type="button" class="btn sm ghost" onclick={() => run(restart)}>Take the tour again</button>
      </div>
      <p class="muted">Each app opens from any app with its shortcut. Change them in Shortcuts.</p>
    {/if}
  </section>
{/if}

<style>
  .tour { display: grid; gap: 12px; padding: 14px 16px; }
  .tour-head { display: flex; align-items: center; gap: 10px; }
  .tour h2 { margin: 0; font-size: var(--fs-heading); }
  .tour-step { display: flex; align-items: center; gap: 12px; min-width: 0; }
  .tour-keys { display: inline-flex; padding: 4px; border-radius: var(--radius-sm, 6px); transition: box-shadow var(--dur-hover-in, 80ms); }
  .tour-keys.ok { box-shadow: 0 0 0 2px var(--accent); }
  .tour-check { color: var(--accent-ink); display: inline-flex; }
  .meta { color: var(--muted); font-size: var(--fs-small); }
  .spacer { flex: 1; }
</style>
