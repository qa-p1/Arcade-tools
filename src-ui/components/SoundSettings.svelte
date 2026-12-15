<script lang="ts">
  import { api, type SuiteSound } from '../lib/api';

  // Sounds for every Arcade app (sound.json beside the Link registry); an app's own setting wins.
  let { busy, run }: { busy: boolean; run: (action: () => Promise<void>) => void } = $props();
  let sound = $state<SuiteSound | null>(null);
  void api.soundSettings().then((value) => (sound = value)).catch(() => {});
  async function setSound(change: Partial<SuiteSound>): Promise<void> {
    if (!sound) return;
    const next = { ...sound, ...change };
    await api.setSoundSettings(next);
    sound = next;
  }
</script>

{#if sound}
  <label class="row">
    <span class="row-main"><span class="row-title">Sounds for all Arcade apps</span><span class="row-sub">Each app can change this in its own settings.</span></span>
    <input class="switch" type="checkbox" aria-label="Sounds for all Arcade apps" checked={sound.enabled} disabled={busy} onchange={(event) => run(() => setSound({ enabled: event.currentTarget.checked }))} />
  </label>
  {#if sound.enabled}
    <label class="row">
      <span class="row-main"><span class="row-title">Volume</span><span class="row-sub">{sound.volume}%</span></span>
      <input type="range" min="0" max="100" step="5" aria-label="Sound volume" value={sound.volume} disabled={busy} onchange={(event) => run(() => setSound({ volume: Number(event.currentTarget.value) }))} />
    </label>
    <label class="row">
      <span class="row-main"><span class="row-title">Frequent sounds</span><span class="row-sub">Quiet ticks when hovering or moving through lists.</span></span>
      <input class="switch" type="checkbox" aria-label="Frequent sounds" checked={sound.frequent} disabled={busy} onchange={(event) => run(() => setSound({ frequent: event.currentTarget.checked }))} />
    </label>
  {/if}
{/if}
