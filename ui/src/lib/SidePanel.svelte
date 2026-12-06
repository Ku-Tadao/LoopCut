<script lang="ts">
  import ExportPanel from './ExportPanel.svelte'
  import ExportSettings from './ExportSettings.svelte'
  import Icon from './Icon.svelte'
  import { effective } from './settings'
  import { app, changeBookmark, changeClip, openMenu, press, removeSelected, seek, select } from './state.svelte'
  import Thumb from './Thumb.svelte'
  import { formatTime } from './timeline'

  const project = $derived(app.opened!.project)
  const length = $derived(app.opened!.facts.length)
  const isSelected = (kind: 'clip' | 'bookmark', id: string) =>
    app.selection?.kind === kind && app.selection.id === id
  const clip = $derived(
    app.selection?.kind === 'clip' ? project.clips.find((c) => c.id === app.selection!.id) : undefined,
  )
  const bookmark = $derived(
    app.selection?.kind === 'bookmark' ? project.bookmarks.find((b) => b.id === app.selection!.id) : undefined,
  )

  /** A time as the list has room for it: to the tenth of a second. */
  const tenths = (seconds: number) => formatTime(seconds).slice(0, -2)

  /** Saves a new name when the field is left or Enter is pressed. If the core refuses it, the field shows the saved name again. */
  function rename(event: Event, save: (name: string) => Promise<unknown>, saved: string) {
    const field = event.currentTarget as HTMLInputElement
    if (field.value !== saved) void save(field.value).then((done) => !done && (field.value = saved))
  }
</script>

<aside>
  {#if clip}
    <section class="editor" aria-label="Selected clip">
      <h2 class="heading">Selected clip <span>{(clip.out - clip.in).toFixed(3)} s</span></h2>
      <div class="named">
        <input
          class="field"
          aria-label="Clip name"
          value={clip.name}
          onchange={(e) => rename(e, (name) => changeClip(clip.id, { name }), clip.name)}
          onkeydown={(e) => e.key === 'Enter' && e.currentTarget.blur()}
        />
        <button class="ib" title="Delete clip (Del)" aria-label="Delete clip" onclick={press(removeSelected)}><Icon name="trash" /></button>
      </div>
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
    </section>
  {:else if bookmark}
    <section class="editor" aria-label="Selected bookmark">
      <h2 class="heading">Selected bookmark <span>{formatTime(bookmark.at)}</span></h2>
      <div class="named">
        <input
          class="field"
          aria-label="Bookmark name"
          value={bookmark.name}
          onchange={(e) => rename(e, (name) => changeBookmark(bookmark.id, { name }), bookmark.name)}
          onkeydown={(e) => e.key === 'Enter' && e.currentTarget.blur()}
        />
        <button class="ib" title="Delete bookmark (Del)" aria-label="Delete bookmark" onclick={press(removeSelected)}><Icon name="trash" /></button>
      </div>
    </section>
  {/if}

  <section>
    <h2 class="heading">Clips <span>{project.clips.length}</span></h2>
    {#each project.clips as clip (clip.id)}
      <button
        class="row"
        class:selected={isSelected('clip', clip.id)}
        class:off={!clip.export}
        oncontextmenu={(e) => openMenu(e, { kind: 'clip', id: clip.id })}
        onclick={() => {
          select({ kind: 'clip', id: clip.id })
          seek(clip.in)
        }}
      >
        <Thumb time={clip.in} {length} />
        <span class="about">
          <b>{clip.name}</b>
          <small>{tenths(clip.in)} – {tenths(clip.out)} · {(clip.out - clip.in).toFixed(1)} s</small>
        </span>
        <span class="tag" title={clip.export ? undefined : 'Not exported'}>{clip.export ? effective(project, clip).format : 'off'}</span>
      </button>
    {:else}
      <p class="empty">No clips yet. Drag on the timeline, or press N.</p>
    {/each}
  </section>

  <section>
    <h2 class="heading">Bookmarks <span>{project.bookmarks.length}</span></h2>
    {#each project.bookmarks as bookmark (bookmark.id)}
      <button
        class="row mark"
        oncontextmenu={(e) => openMenu(e, { kind: 'bookmark', id: bookmark.id })}
        class:selected={isSelected('bookmark', bookmark.id)}
        onclick={() => {
          select({ kind: 'bookmark', id: bookmark.id })
          seek(bookmark.at)
        }}
      >
        <Icon name="mark" />
        <span class="about">
          <b>{bookmark.name}</b>
          <small>{formatTime(bookmark.at)}</small>
        </span>
      </button>
    {:else}
      <p class="empty">No bookmarks yet. Press B at a moment worth finding again.</p>
    {/each}
  </section>

  <ExportSettings />
  <ExportPanel />
</aside>

<style>
  aside {
    overflow-y: auto;
    min-width: 0;
    background: var(--panel);
    border-left: 1px solid var(--ln);
  }
  aside > :global(section) {
    padding: 16px;
    border-bottom: 1px solid var(--ln);
  }
  .named {
    display: flex;
    gap: 6px;
  }
  .check {
    display: flex;
    gap: 8px;
    align-items: center;
    margin-top: 10px;
  }
  .row {
    display: grid;
    grid-template-columns: 40px minmax(0, 1fr) auto;
    gap: 11px;
    align-items: center;
    width: 100%;
    padding: 7px;
    text-align: left;
    background: none;
    border: 1px solid transparent;
    border-radius: var(--rad);
    transition: background 0.12s;
  }
  .row.mark {
    grid-template-columns: 16px minmax(0, 1fr);
    padding: 6px 7px;
  }
  .row.mark :global(svg) {
    color: var(--mark);
  }
  .row:hover {
    background: var(--r);
  }
  .row.selected {
    background: var(--r);
    border-color: var(--ac);
  }
  .row.off .about,
  .row.off :global(canvas) {
    opacity: 0.5;
  }
  .about {
    display: grid;
    min-width: 0;
  }
  .about b {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-weight: 600;
  }
  .about small {
    margin-top: 1px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    color: var(--mu);
    font: 11px var(--num);
  }
  .tag {
    padding: 3px 7px;
    border: 1px solid var(--ln2);
    border-radius: 2px;
    color: var(--mu);
    font: 600 10px var(--num);
    text-transform: uppercase;
  }
  .row.selected .tag {
    border-color: var(--ac);
    color: var(--ac);
  }
  .empty {
    margin: 0;
    font-size: 12px;
    color: var(--mu);
  }
</style>
