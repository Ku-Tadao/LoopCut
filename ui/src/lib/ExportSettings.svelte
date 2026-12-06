<script lang="ts">
  import type { Crop } from './api'
  import { effective, isOverridden, patchFor, resetFor, type Field } from './settings'
  import { app, changeSettings, crop, press, selectedClip, setCrop, toggleCropMode } from './state.svelte'

  const FORMATS = ['gif', 'webp', 'webm', 'mp4'] as const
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
      <span class="inherited">project's</span>
    {/if}
  {/if}
{/snippet}

<section aria-label="Export settings">
  <h2>{clip ? `Export settings of ${clip.name}` : 'Export settings of the project'}</h2>

  <div class="row">
    <label for="format">Format</label>
    <select id="format" value={settings.format} onchange={(e) => { const box = e.currentTarget; box.blur(); void save('format', box.value as (typeof FORMATS)[number]).then((done) => !done && (box.value = settings.format)) }}>
      {#each FORMATS as format (format)}<option value={format}>{format.toUpperCase()}</option>{/each}
    </select>
    {@render source('format')}
  </div>

  <div class="row">
    <label for="width">Width (px)</label>
    <input id="width" type="number" min="1" step="1" value={settings.width} onchange={(e) => commit(e, 'width', settings.width)} onkeydown={(e) => e.key === 'Enter' && e.currentTarget.blur()} />
    {@render source('width')}
  </div>

  <div class="row">
    <label for="fps">Frame rate</label>
    <input id="fps" type="number" min="1" step="1" value={settings.fps} onchange={(e) => commit(e, 'fps', settings.fps)} onkeydown={(e) => e.key === 'Enter' && e.currentTarget.blur()} />
    {@render source('fps')}
  </div>

  <div class="row">
    <label for="target">Size target (MB)</label>
    <input
      id="target"
      type="number"
      min="0.1"
      step="0.5"
      disabled={settings.sizeTargetMb === null}
      value={settings.sizeTargetMb ?? ''}
      onchange={(e) => commit(e, 'sizeTargetMb', settings.sizeTargetMb)}
      onkeydown={(e) => e.key === 'Enter' && e.currentTarget.blur()}
    />
    {@render source('sizeTargetMb')}
  </div>
  <label class="check">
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

  <div class="row">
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
  <p class="note">
    {#if !app.opened!.facts.hasAudio}This video has no sound.{:else if settings.format === 'gif' || settings.format === 'webp'}Only WebM and MP4 keep sound.{/if}
  </p>

  <div class="row">
    <span class="label">Crop</span>
    <span class="value" data-testid="crop-text">{settings.crop ? percent(settings.crop) : 'none'}</span>
    {@render source('crop')}
  </div>
  <div class="row buttons">
    <button class:on={crop.drawing} onclick={press(toggleCropMode)}>Draw crop (C)</button>
    <button disabled={!settings.crop} onclick={press(() => setCrop(null))}>Clear crop</button>
  </div>
</section>

<style>
  section {
    display: grid;
    gap: 6px;
  }
  h2 {
    margin: 14px 0 2px;
    font-size: 11px;
    font-weight: 600;
    letter-spacing: 0.06em;
    text-transform: uppercase;
    color: #8a8a96;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .row {
    display: flex;
    gap: 6px;
    align-items: center;
  }
  .row > label:not(.check),
  .label {
    width: 7.5em;
  }
  input:not([type='checkbox']),
  select {
    width: 5.5em;
    font: inherit;
    color: inherit;
    padding: 3px 5px;
    background: #1b1b1f;
    border: 1px solid #44444f;
    border-radius: 4px;
  }
  input:disabled {
    opacity: 0.5;
  }
  .check {
    display: flex;
    gap: 6px;
    align-items: center;
  }
  .inherited,
  .note {
    font-size: 11px;
    color: #8a8a96;
  }
  .note {
    margin: 0;
  }
  .value {
    font: 11px ui-monospace, monospace;
  }
  .reset {
    padding: 0 6px;
    font-size: 11px;
  }
  .buttons button.on {
    background: #3b82f6;
    border-color: #60a5fa;
  }
</style>
