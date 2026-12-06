<script lang="ts">
  import { baseName, megabytes, progressText } from './exporting'
  import { cancel, exporting, openFolder, shownResult, startExport } from './export.svelte'
  import { app, press, selectedClip } from './state.svelte'

  const clip = $derived(selectedClip())
  const result = $derived(shownResult())
</script>

<section aria-label="Export">
  <h2 class="heading">Export <span>beside the video</span></h2>
  <div class="buttons">
    <button class="btn" disabled={exporting.running} onclick={press(() => startExport(null))}>Export all</button>
    <button class="btn" disabled={exporting.running || !clip} onclick={press(() => startExport(clip!.id))}>Export selected</button>
  </div>

  {#if exporting.running}
    <div class="running" role="status">
      <!-- No value yet (a GIF reads the whole clip for its colours first): a bar that moves, not one stuck at 0. -->
      <progress max="100" value={exporting.progress?.percent || undefined}></progress>
      <span data-testid="export-progress">{exporting.progress ? progressText(exporting.progress) : 'Starting…'}</span>
      <button class="btn" onclick={press(cancel)}>Cancel</button>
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
        <button class="btn" onclick={press(openFolder)}>Open folder</button>
      {/if}
    </div>
  {/if}
</section>

<style>
  .buttons {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 8px;
  }
  .note {
    margin: 0;
    font-size: 11px;
    color: var(--mu);
  }
  .running,
  .result {
    display: grid;
    gap: 8px;
    margin-top: 12px;
    padding: 10px;
    border: 1px solid var(--ln);
    border-radius: var(--rad);
    background: var(--bg);
    user-select: text;
    -webkit-user-select: text;
  }
  .running span {
    font-size: 12px;
  }
  progress {
    width: 100%;
    height: 4px;
    accent-color: var(--ac);
  }
  .file {
    display: grid;
    gap: 1px;
  }
  .name {
    overflow-wrap: anywhere;
  }
  .size {
    font: 11px var(--num);
    color: var(--mu);
  }
  .error {
    margin: 0;
    color: var(--mark);
    overflow-wrap: anywhere;
  }
</style>
