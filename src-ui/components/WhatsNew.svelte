<script lang="ts">
  import Icon from './Icon.svelte';
  import { api } from '../lib/api';
  import { currentMinor } from '../lib/controller';
  import { ui } from '../lib/state.svelte';
  import type { ShellTab } from '../lib/tabs.svelte';

  type Props = { onSelectTab: (tab: ShellTab) => void; run: (action: () => Promise<void>, label?: string) => void };
  let { onSelectTab, run }: Props = $props();

  // Once per minor release, after an update: a new install starts with this release's card read.
  const visible = $derived(ui.onboardingComplete && ui.whatsNewSeen !== currentMinor());

  async function dismiss(): Promise<void> {
    ui.whatsNewSeen = currentMinor();
    await api.whatsNewSeen();
  }

  function open(tab: ShellTab): void {
    run(dismiss);
    onSelectTab(tab);
  }
</script>

{#if visible}
  <section class="card whats-new" aria-labelledby="whats-new-heading">
    <div class="whats-new-head">
      <Icon name="sparkle" />
      <h2 id="whats-new-heading">What's new in Arcade Tools {currentMinor()}</h2>
      <span class="spacer"></span>
      <button type="button" class="btn sm ghost" onclick={() => run(dismiss)}>Got it</button>
    </div>
    <ul>
      <li><strong>Home shows your apps</strong>: what each does, its shortcut and <em>Try it</em>.</li>
      <li><strong>Change any app's shortcut</strong> in Shortcuts. Clashes with other apps or the system show before you save, with <em>Take it from</em>.</li>
      <li><strong>A short tour</strong> checks each app's shortcut works on this computer.</li>
      <li><strong>Print your shortcuts</strong> as one sheet, or save it as a PDF.</li>
      <li><strong>New Arcade apps</strong> install from the catalog without a Tools update.</li>
    </ul>
    <div class="btn-group">
      <button type="button" class="btn sm" onclick={() => open('shortcuts')}>Open Shortcuts</button>
      <button type="button" class="btn sm ghost" onclick={() => open('learn')}>Take the tour</button>
    </div>
  </section>
{/if}

<style>
  .whats-new { display: grid; gap: 10px; margin-top: 12px; padding: 14px 16px; }
  .whats-new-head { display: flex; align-items: center; gap: 10px; }
  .whats-new h2 { margin: 0; font-size: var(--fs-heading); }
  .whats-new ul { margin: 0; padding-left: 20px; display: grid; gap: 4px; color: var(--muted); }
  .whats-new strong { color: var(--text); font-weight: 600; }
  .spacer { flex: 1; }
</style>
