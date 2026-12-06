<script lang="ts">
  import type { Crop } from './api'
  import { effective, isOverridden, patchFor, resetFor, type Field } from './settings'
  import { app, changeSettings, crop, press, selectedClip, setCrop, toggleCropMode } from './state.svelte'

  const FORMATS = ['gif', 'webp', 'webm', 'mp4'] as const
  const NAMES = { gif: 'GIF', webp: 'WebP', webm: 'WebM', mp4: 'MP4' }
  /** What the size target is when it is switched back on and the project has none to give. */
  const DEFAULT_TARGET_MB = 10

  const project = $derived(app.opened!.project)
  const clip = $derived(selectedClip())
  const settings = $derived(effective(project, clip))

  const save = <F extends Field>(field: F, value: Parameters<typeof patchFor<F>>[1]) =>
    changeSettings(clip?.id ?? null, patchFor(field, value))
  const reset = (field: Field) => changeSettings(clip!.id, resetFor(field))

  /** Saves a number when the field is left or Enter is pressed. A refused or unreadable one is replaced by the saved value. */
  function commit(event: Event, field: 'width' | 'fps' | 'sizeTargetMb', saved: number | null) {
    const input = event.currentTarget as HTMLInputElement
    const value = input.valueAsNumber
    const whole = field !== 'sizeTargetMb'
    if (Number.isNaN(value) || (whole && !Number.isInteger(value))) {
      app.problem = `${LABELS[field]} must be ${whole ? 'a whole number' : 'a number'}`
      input.value = String(saved ?? '')
      return
    }
    void save(field, value).then((done) => !done && (input.value = String(saved ?? '')))
  }
  const LABELS = { width: 'Width', fps: 'Frame rate', sizeTargetMb: 'Size target' }

  const percent = (c: Crop) => `${Math.round(c.x * 100)}%, ${Math.round(c.y * 100)}% · ${Math.round(c.w * 100)}% × ${Math.round(c.h * 100)}%`
</script>

{#snippet source(field: Field)}
  {#if clip}
    {#if isOverridden(clip, field)}
      <button class="reset" title="Use the project's value again" onclick={press(() => reset(field))}>reset</button>
    {:else}
      <i class="inherited">project's</i>
    {/if}
  {/if}
{/snippet}

{#snippet number(field: 'width' | 'fps' | 'sizeTargetMb', unit: string, min: string, step: string)}
  <div class="cell">
    <div class="label"><label for={field}>{LABELS[field]}</label>{@render source(field)}</div>
    <div class="unit">
      <input
        id={field}
        class="field"
        type="number"
        {min}
        {step}
        disabled={settings[field] === null}
        value={settings[field] ?? ''}
        onchange={(e) => commit(e, field, settings[field])}
        onkeydown={(e) => e.key === 'Enter' && e.currentTarget.blur()}
      />
      <span>{unit}</span>
    </div>
  </div>
{/snippet}

<section aria-label="Export settings">
  <h2 class="heading">Export settings <span>{clip ? clip.name : 'whole project'}</span></h2>

  <div class="label"><span>Format</span>{@render source('format')}</div>
  <div class="seg" role="group" aria-label="Format">
    {#each FORMATS as format (format)}
      <button aria-pressed={settings.format === format} onclick={press(() => settings.format !== format && save('format', format))}>
        {NAMES[format]}
      </button>
    {/each}
  </div>

  <div class="cells">
    {@render number('width', 'px', '1', '1')}
    {@render number('fps', 'fps', '1', '1')}
    {@render number('sizeTargetMb', 'MB', '0.1', '0.5')}
    <label class="check low">
      <input
        type="checkbox"
        checked={settings.sizeTargetMb === null}
        onchange={(e) => {
          const box = e.currentTarget
          box.blur()
          void save('sizeTargetMb', box.checked ? null : (project.settings.sizeTargetMb ?? DEFAULT_TARGET_MB)).then((done) => !done && (box.checked = settings.sizeTargetMb === null))
        }}
      />
      No size target
    </label>
  </div>

  <div class="line">
    <label class="check">
      <input
        type="checkbox"
        checked={settings.audio}
        onchange={(e) => {
          const box = e.currentTarget
          box.blur()
          void save('audio', box.checked).then((done) => !done && (box.checked = settings.audio))
        }}
      />
      Keep sound
    </label>
    {@render source('audio')}
  </div>
  {#if !app.opened!.facts.hasAudio}
    <p class="note">This video has no sound.</p>
  {:else if settings.format === 'gif' || settings.format === 'webp'}
    <p class="note">Only WebM and MP4 keep sound.</p>
  {/if}

  <div class="label crop"><span>Crop</span>{@render source('crop')}</div>
  <div class="line">
    <span class="value" data-testid="crop-text">{settings.crop ? percent(settings.crop) : 'none'}</span>
    <button class="btn" class:on={crop.drawing} onclick={press(toggleCropMode)}>Draw</button>
    <button class="btn" disabled={!settings.crop} onclick={press(() => setCrop(null))}>Clear</button>
  </div>
</section>

<style>
  .label {
    display: flex;
    justify-content: space-between;
    align-items: baseline;
    margin-bottom: 5px;
    font-size: 11px;
    color: var(--mu);
  }
  .label.crop {
    margin-top: 14px;
  }
  .seg {
    display: grid;
    grid-auto-flow: column;
    grid-auto-columns: 1fr;
    gap: 2px;
    padding: 3px;
    border: 1px solid var(--ln);
    border-radius: var(--rad);
    background: var(--bg);
  }
  .seg button {
    padding: 6px 0;
    border: 0;
    border-radius: var(--rad-s);
    background: none;
    color: var(--mu);
    font-weight: 600;
    transition: color 0.12s;
  }
  .seg button:hover {
    color: var(--tx);
  }
  .seg button[aria-pressed='true'] {
    background: var(--r2);
    color: var(--tx);
    box-shadow:
      var(--hi),
      0 1px 3px #0006;
  }
  .cells {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 10px 8px;
    margin-top: 12px;
  }
  .unit {
    position: relative;
  }
  .unit input {
    padding-right: 34px;
    font-family: var(--num);
    appearance: textfield;
    -moz-appearance: textfield;
  }
  .unit input::-webkit-inner-spin-button {
    appearance: none;
  }
  .unit span {
    position: absolute;
    right: 10px;
    top: 8px;
    color: var(--mu);
    font: 12px var(--num);
    pointer-events: none;
  }
  .check {
    display: flex;
    gap: 8px;
    align-items: center;
  }
  .check.low {
    align-self: end;
    height: 32px;
    font-size: 12px;
  }
  .line {
    display: flex;
    gap: 6px;
    align-items: center;
    justify-content: space-between;
    margin-top: 12px;
  }
  .label + .line {
    margin-top: 0;
  }
  .inherited,
  .note {
    font-size: 11px;
    font-style: normal;
    color: var(--mu);
  }
  .inherited {
    opacity: 0.7;
  }
  .note {
    margin: 6px 0 0;
  }
  .value {
    flex: 1;
    font: 11px var(--num);
  }
  .reset {
    padding: 0;
    border: 0;
    background: none;
    color: var(--ac);
    font-size: 11px;
  }
  .reset:hover {
    text-decoration: underline;
  }
  .btn.on {
    background: var(--ac);
    border-color: var(--ac);
    color: var(--ink);
  }
</style>
