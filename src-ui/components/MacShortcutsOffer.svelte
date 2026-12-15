<script lang="ts">
  import Icon from './Icon.svelte';
  import { api, type FamilyChange } from '../lib/api';
  import { ui } from '../lib/state.svelte';

  type Props = { active: boolean; os: string; run: (action: () => Promise<void>, label?: string) => void };
  let { active, os, run }: Props = $props();

  // macOS only, asked once: every Arcade app's shortcut in the Option+Command family. New installs start there.
  let plan = $state<FamilyChange[]>([]);
  let loaded = false;
  let result = $state<string | null>(null);

  $effect(() => {
    if (!active || loaded || os !== 'macos' || ui.macOffered) return;
    loaded = true;
    void api.macShortcutPlan().then((changes) => (plan = changes)).catch(() => (plan = []));
  });

  async function apply(): Promise<void> {
    const done = await api.applyMacShortcuts();
    ui.macOffered = true;
    ui.macReverts = done.applied;
    result = done.failed.length
      ? `${done.applied} changed. Kept: ${done.failed.join('; ')}`
      : `${done.applied} ${done.applied === 1 ? 'shortcut' : 'shortcuts'} changed.`;
    plan = [];
  }

  async function revert(): Promise<void> {
    const done = await api.revertMacShortcuts();
    ui.macReverts = done.failed.length;
    result = done.failed.length ? `Couldn't put back: ${done.failed.join('; ')}` : 'Your previous shortcuts are back.';
  }

  async function decline(): Promise<void> {
    await api.declineMacShortcuts();
    ui.macOffered = true;
    plan = [];
  }
</script>

{#if plan.length && !ui.macOffered}
  <section class="card mac-offer" aria-labelledby="mac-offer-heading">
    <h2 id="mac-offer-heading">One shortcut family for your Arcade apps</h2>
    <p class="muted">Every app moves to Option+Command, so the keys are easy to remember and stay clear of macOS. You can put them back.</p>
    <ul class="list plain">
      {#each plan as change (`${change.app}/${change.shortcut}`)}
        <li class="row"><span class="row-main">{change.name}: {change.title}</span><kbd class="key-chip">{change.from}</kbd><Icon name="chevronRight" size={12} /><kbd class="key-chip">{change.to}</kbd></li>
      {/each}
    </ul>
    <div class="btn-group">
      <button type="button" class="btn sm primary" onclick={() => run(apply)}>Use Option+Command</button>
      <button type="button" class="btn sm ghost" onclick={() => run(decline)}>Not now</button>
    </div>
  </section>
{:else if result}
  <div class="notice ok mac-offer-result" role="status">
    <span class="row-main">{result}</span>
    {#if ui.macReverts}<button type="button" class="btn sm" onclick={() => run(revert)}>Revert</button>{/if}
    <button type="button" class="btn sm ghost" onclick={() => (result = null)}>Close</button>
  </div>
{/if}

<style>
  .mac-offer { display: grid; gap: 8px; margin-top: 12px; padding: 14px 16px; }
  .mac-offer h2 { margin: 0; font-size: var(--fs-heading); }
  .plain { margin: 0; padding: 0; list-style: none; }
  .mac-offer-result { margin-top: 12px; }
</style>
