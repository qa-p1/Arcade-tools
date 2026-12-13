<script lang="ts">
  // The one way to set a global shortcut (STANDARD §5.1): shows the current
  // keys, records a new chord on click or Enter (using Link's native hook on
  // Windows so Win+, Print and held keys can be picked), checks conflicts and
  // applies at once. A clash asks first; Esc cancels; Backspace clears where allowed.
  import { onDestroy } from 'svelte';
  import Icon from './Icon.svelte';
  import { api, appEvents, type ShortcutApplyOptions, type ShortcutConflictInfo } from '../lib/api';
  import { chordFromEvent, chordParts, needsModifier, normalizeChord } from '../lib/chords';

  type Props = {
    value: string;
    label: string;
    defaultValue?: string;
    allowEmpty?: boolean;
    disabled?: boolean;
    targetApp?: string;
    targetShortcut?: string;
    conflictsFor?: (chord: string) => string[];
    onApply: (chord: string, options?: ShortcutApplyOptions) => Promise<void>;
  };
  let {
    value, label, defaultValue, allowEmpty = false, disabled = false,
    targetApp, targetShortcut, conflictsFor = () => [], onApply,
  }: Props = $props();

  type PendingConflict = {
    chord: string;
    message: string;
    canOverwrite: boolean;
    overwriteLabel: string;
    ownerApp?: string;
    ownerShortcut?: string;
  };

  let recording = $state(false);
  let nativeRecording = $state(false);
  let heldMods = $state('');
  let busy = $state(false);
  let pending = $state<PendingConflict | null>(null);
  let hint = $state('');
  let error = $state('');
  let button: HTMLButtonElement;
  let stopListener: (() => void) | null = null;
  let recordSession = 0;

  function stopNative(): void {
    recordSession += 1;
    stopListener?.();
    stopListener = null;
    if (nativeRecording) {
      nativeRecording = false;
      void api.stopShortcutRecording().catch(() => undefined);
    }
    heldMods = '';
  }

  onDestroy(stopNative);

  function start(): void {
    if (disabled || busy) return;
    stopNative();
    recording = true;
    pending = null;
    hint = '';
    error = '';
    const session = ++recordSession;
    void (async () => {
      try {
        const unlisten = await appEvents.shortcutRecord((event) => {
          if (session !== recordSession || !recording) return;
          if (event.kind === 'held') {
            heldMods = event.value ?? '';
          } else if (event.kind === 'invalid') {
            heldMods = '';
            hint = event.value ?? "That key can't be a shortcut. Choose another.";
          } else if (event.kind === 'cancel') {
            stopNative();
            recording = false;
            hint = '';
          } else if (event.kind === 'clear') {
            stopNative();
            recording = false;
            hint = '';
            if (allowEmpty) void apply('');
          } else if (event.kind === 'chord' && event.value) {
            stopNative();
            recording = false;
            hint = '';
            void reviewChord(event.value);
          }
        });
        if (session !== recordSession || !recording) {
          unlisten();
          return;
        }
        stopListener = unlisten;
        const started = await api.startShortcutRecording();
        if (session !== recordSession || !recording) {
          if (started) void api.stopShortcutRecording().catch(() => undefined);
          return;
        }
        nativeRecording = Boolean(started);
        if (!nativeRecording) {
          unlisten();
          stopListener = null;
        }
      } catch {
        // Fall back to browser keydown when native recording is unavailable.
      }
    })();
  }

  async function apply(chord: string, options?: ShortcutApplyOptions): Promise<void> {
    busy = true;
    error = '';
    try {
      await onApply(chord, options);
    } catch (failure) {
      error = `Couldn't set this shortcut. ${(failure as { message?: string }).message ?? String(failure)}`;
    } finally {
      busy = false;
    }
  }

  async function reviewChord(chord: string): Promise<void> {
    if (normalizeChord(chord) === normalizeChord(value)) return;
    if (targetApp && targetShortcut) {
      let backend: ShortcutConflictInfo | null = null;
      try {
        backend = await api.checkShortcutConflict(targetApp, targetShortcut, chord);
      } catch {
        backend = null;
      }
      if (backend) {
        pending = {
          chord,
          message: backend.message,
          canOverwrite: backend.canOverwrite,
          overwriteLabel: backend.overwriteLabel,
          ownerApp: backend.ownerApp,
          ownerShortcut: backend.ownerShortcut,
        };
        return;
      }
    }
    const owners = conflictsFor(chord);
    if (owners.length) {
      pending = {
        chord,
        message: `${chordParts(chord).join(' ')} is used by ${owners.join(', ')}.`,
        canOverwrite: true,
        overwriteLabel: 'Use anyway',
      };
      return;
    }
    await apply(chord);
  }

  function key(event: KeyboardEvent): void {
    if (!recording || nativeRecording) return;
    if (event.key === 'Tab') { stopNative(); recording = false; return; }
    event.preventDefault();
    event.stopPropagation();
    if (event.key === 'Escape') { stopNative(); recording = false; hint = ''; return; }
    const plain = !event.ctrlKey && !event.altKey && !event.shiftKey && !event.metaKey;
    if (event.key === 'Backspace' && plain && allowEmpty) {
      stopNative();
      recording = false;
      void apply('');
      return;
    }
    const chord = chordFromEvent(event);
    if (!chord) return;
    if (needsModifier(chord)) {
      hint = 'Add Ctrl, Alt or Super: on its own, this key would stop working everywhere else.';
      return;
    }
    stopNative();
    recording = false;
    hint = '';
    void reviewChord(chord);
  }

  function confirmOverwrite(): void {
    const current = pending;
    pending = null;
    if (!current) return;
    void apply(current.chord, {
      force: true,
      takeFromApp: current.ownerApp,
      takeFromShortcut: current.ownerShortcut,
    });
  }

  function chooseAnother(): void {
    pending = null;
    start();
    button?.focus();
  }
</script>

<div class="recorder">
  <button
    bind:this={button}
    type="button"
    class="shortcut-recorder"
    class:recording
    aria-label="{label}: {recording ? 'Press keys…' : value ? chordParts(value).join(' ') : 'No shortcut'}. {recording ? 'Escape cancels.' : 'Press Enter to change.'}"
    {disabled}
    onclick={start}
    onkeydown={key}
    onblur={() => { stopNative(); recording = false; }}
  >
    {#if recording}
      {#if heldMods}
        <span class="key-chip-list">{#each chordParts(heldMods) as part, i (`held-${part}-${i}`)}{#if i > 0}{' '}{/if}<kbd class="key-chip">{part}</kbd>{/each} + …</span>
      {:else}
        Press keys…
      {/if}
    {:else if value}
      <span class="key-chip-list">{#each chordParts(value) as part, i (`${part}-${i}`)}{#if i > 0}{' '}{/if}<kbd class="key-chip">{part}</kbd>{/each}</span>
    {:else}
      <span class="faint">No shortcut</span>
    {/if}
  </button>
  {#if defaultValue !== undefined && normalizeChord(value) !== normalizeChord(defaultValue)}
    <button type="button" class="btn ghost sm" disabled={disabled || busy} onclick={() => void apply(defaultValue)}>Reset to default</button>
  {/if}
</div>
{#if pending}
  <div class="notice warn recorder-notice" role="alert">
    <Icon name="alert" />
    <span class="row-main">{pending.message}</span>
    {#if pending.canOverwrite}
      <button type="button" class="btn sm" onclick={confirmOverwrite}>{pending.overwriteLabel}</button>
    {/if}
    <button type="button" class="btn sm ghost" onclick={chooseAnother}>Choose another</button>
  </div>
{/if}
{#if hint}<p class="status-warning recorder-hint" role="alert">{hint}</p>{/if}
{#if error}<p class="error-text" role="alert">{error}</p>{/if}

<style>
  .recorder { display: inline-flex; flex-wrap: wrap; align-items: center; gap: var(--sp-6); }
  .recorder-notice, .recorder-hint { width: 100%; margin-top: var(--sp-8); }
</style>
