<script lang="ts">
  import { app, seek, select } from './state.svelte'
  import { formatTime } from './timeline'

  const project = $derived(app.opened!.project)
  const isSelected = (kind: 'clip' | 'bookmark', id: string) =>
    app.selection?.kind === kind && app.selection.id === id
</script>

<aside>
  <h2>Clips</h2>
  {#each project.clips as clip (clip.id)}
    <button
      class="row"
      class:selected={isSelected('clip', clip.id)}
      onclick={() => {
        select({ kind: 'clip', id: clip.id })
        seek(clip.in)
      }}
    >
      <span class="name">{clip.name}</span>
      <span class="times">
        {formatTime(clip.in)} to {formatTime(clip.out)} ({(clip.out - clip.in).toFixed(3)} s)
      </span>
      {#if !clip.export}<span class="note">not exported</span>{/if}
    </button>
  {:else}
    <p class="empty">No clips yet.</p>
  {/each}

  <h2>Bookmarks</h2>
  {#each project.bookmarks as bookmark (bookmark.id)}
    <button
      class="row"
      class:selected={isSelected('bookmark', bookmark.id)}
      onclick={() => {
        select({ kind: 'bookmark', id: bookmark.id })
        seek(bookmark.at)
      }}
    >
      <span class="name">{bookmark.name}</span>
      <span class="times">{formatTime(bookmark.at)}</span>
    </button>
  {:else}
    <p class="empty">No bookmarks yet.</p>
  {/each}
</aside>

<style>
  aside {
    overflow-y: auto;
    padding: 0 10px 10px;
    min-width: 0;
  }
  h2 {
    margin: 14px 0 6px;
    font-size: 11px;
    font-weight: 600;
    letter-spacing: 0.06em;
    text-transform: uppercase;
    color: #8a8a96;
  }
  .row {
    display: grid;
    gap: 2px;
    width: 100%;
    margin-bottom: 2px;
    padding: 6px 8px;
    text-align: left;
    color: inherit;
    font: inherit;
    background: transparent;
    border: 1px solid transparent;
    border-radius: 6px;
    cursor: pointer;
  }
  .row:hover {
    background: #26262e;
  }
  .row.selected {
    background: #3a2a10;
    border-color: #f59e0b;
  }
  .name {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .times,
  .note {
    font: 11px ui-monospace, monospace;
    color: #9a9aa6;
  }
  .empty {
    margin: 4px 0;
    font-size: 12px;
    color: #8a8a96;
  }
</style>
