<script lang="ts">
  import { NUDGES } from './edit'
  import ExportPanel from './ExportPanel.svelte'
  import ExportSettings from './ExportSettings.svelte'
  import {
    app,
    changeBookmark,
    changeClip,
    nudgeSelected,
    press,
    removeSelected,
    seek,
    select,
  } from './state.svelte'
  import { formatTime } from './timeline'

  const project = $derived(app.opened!.project)
  const isSelected = (kind: 'clip' | 'bookmark', id: string) =>
    app.selection?.kind === kind && app.selection.id === id
  const clip = $derived(
    app.selection?.kind === 'clip' ? project.clips.find((c) => c.id === app.selection!.id) : undefined,
  )
  const bookmark = $derived(
    app.selection?.kind === 'bookmark' ? project.bookmarks.find((b) => b.id === app.selection!.id) : undefined,
  )

  const sign = (seconds: number) => (seconds > 0 ? '+' : '−') + Math.abs(seconds)

  /** Saves a new name when the field is left or Enter is pressed. If the core refuses it, the field shows the saved name again. */
  function rename(event: Event, save: (name: string) => Promise<unknown>, saved: string) {
    const field = event.currentTarget as HTMLInputElement
    if (field.value !== saved) void save(field.value).then((done) => !done && (field.value = saved))
  }
</script>

<aside>
  {#if clip}
    <section class="editor" aria-label="Selected clip">
      <input
        aria-label="Clip name"
        value={clip.name}
        onchange={(e) => rename(e, (name) => changeClip(clip.id, { name }), clip.name)}
        onkeydown={(e) => e.key === 'Enter' && e.currentTarget.blur()}
      />
      {#each ['in', 'out'] as const as edge (edge)}
        <div class="nudge">
          <b>{edge}</b>
          {#each NUDGES.filter((s) => s < 0) as seconds (seconds)}
            <button onclick={press(() => nudgeSelected(edge, seconds))}>{sign(seconds)}</button>
          {/each}
          <span class="at">{formatTime(clip[edge])}</span>
          {#each NUDGES.filter((s) => s > 0) as seconds (seconds)}
            <button onclick={press(() => nudgeSelected(edge, seconds))}>{sign(seconds)}</button>
          {/each}
        </div>
      {/each}
      <label class="check">
        <input
          type="checkbox"
          checked={clip.export}
          onchange={(e) => {
            const box = e.currentTarget
            box.blur()
            void changeClip(clip.id, { export: box.checked }).then((done) => !done && (box.checked = clip.export))
          }}
        />
        Export this clip
      </label>
      <button onclick={press(removeSelected)}>Delete clip</button>
    </section>
  {:else if bookmark}
    <section class="editor" aria-label="Selected bookmark">
      <input
        aria-label="Bookmark name"
        value={bookmark.name}
        onchange={(e) => rename(e, (name) => changeBookmark(bookmark.id, { name }), bookmark.name)}
        onkeydown={(e) => e.key === 'Enter' && e.currentTarget.blur()}
      />
      <span class="at">{formatTime(bookmark.at)}</span>
      <button onclick={press(removeSelected)}>Delete bookmark</button>
    </section>
  {/if}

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

  <ExportSettings />
  <ExportPanel />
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
  .editor {
    display: grid;
    gap: 8px;
    margin-top: 10px;
    padding: 8px;
    background: #26262e;
    border: 1px solid #f59e0b;
    border-radius: 6px;
  }
  .editor input:not([type='checkbox']) {
    font: inherit;
    color: inherit;
    padding: 4px 6px;
    background: #1b1b1f;
    border: 1px solid #44444f;
    border-radius: 4px;
  }
  .nudge {
    display: flex;
    gap: 4px;
    align-items: center;
  }
  .nudge b {
    width: 2.2em;
    font-weight: 600;
    text-transform: uppercase;
    font-size: 11px;
    color: #8a8a96;
  }
  .nudge button {
    padding: 2px 5px;
    font: 11px ui-monospace, monospace;
  }
  .at {
    flex: 1;
    text-align: center;
    font: 12px ui-monospace, monospace;
  }
  .check {
    display: flex;
    gap: 6px;
    align-items: center;
  }
  .empty {
    margin: 4px 0;
    font-size: 12px;
    color: #8a8a96;
  }
</style>
