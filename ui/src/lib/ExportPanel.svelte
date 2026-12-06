<script lang="ts">
  import { baseName, megabytes, progressText } from './exporting'
  import { cancel, exporting, openFolder, shownResult, startExport } from './export.svelte'
  import { app, press, selectedClip } from './state.svelte'

  const clip = $derived(selectedClip())
  const result = $derived(shownResult())
</script>

<section aria-label="Export">
  <h2>Export</h2>
  <div class="buttons">
    <button disabled={exporting.running} onclick={press(() => startExport(null))}>Export all</button>
    <button disabled={exporting.running || !clip} onclick={press(() => startExport(clip!.id))}>Export selected clip</button>
  </div>
  <p class="note">Ctrl/Cmd+E exports the selected clip, or all. Files go beside the video.</p>

  {#if exporting.running}
    <div class="running" role="status">
      <!-- No value yet (a GIF reads the whole clip for its colours first): a bar that moves, not one stuck at 0. -->
      <progress max="100" value={exporting.progress?.percent || undefined}></progress>
      <span data-testid="export-progress">{exporting.progress ? progressText(exporting.progress) : 'Starting…'}</span>
      <button onclick={press(cancel)}>Cancel</button>
    </div>
  {:else if result}
    <div class="result" role="status" data-testid="export-result">
      {#each result.exported as file (file.file)}
        <div class="file">
          <span class="name">{baseName(file.file)}</span>
          <span class="size">{megabytes(file.bytes)}{file.attempts > 1 ? `, ${file.attempts} attempts` : ''}</span>
        </div>
      {/each}
      {#if result.cancelled}
        <p class="note">Export cancelled.{result.exported.length ? ' Files finished before it are kept.' : ''}</p>
      {:else if result.error}
        <p class="error" role="alert">{result.error}</p>
      {:else}
        <p class="note">Done: {result.exported.length} {result.exported.length === 1 ? 'file' : 'files'}.</p>
      {/if}
      {#if result.exported.length}
        <button onclick={press(openFolder)}>Open folder</button>
      {/if}
    </div>
  {/if}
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
  }
  .buttons {
    display: flex;
    gap: 6px;
  }
  button:disabled {
    opacity: 0.5;
    cursor: default;
  }
  .note {
    margin: 0;
    font-size: 11px;
    color: #8a8a96;
  }
  .running,
  .result {
    display: grid;
    gap: 6px;
    padding: 8px;
    background: #26262e;
    border-radius: 6px;
  }
  progress {
    width: 100%;
  }
  .file {
    display: grid;
    gap: 1px;
  }
  .name {
    overflow-wrap: anywhere;
  }
  .size {
    font: 11px ui-monospace, monospace;
    color: #9a9aa6;
  }
  .error {
    margin: 0;
    color: #ff8a96;
    overflow-wrap: anywhere;
  }
</style>
