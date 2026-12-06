<script lang="ts">
  import { onMount } from 'svelte'
  import { onFileDrop, startPath } from './lib/api'
  import { exportSelectedOrAll, followExport } from './lib/export.svelte'
  import Player from './lib/Player.svelte'
  import SidePanel from './lib/SidePanel.svelte'
  import {
    addBookmarkAtPlayhead,
    app,
    escape,
    followProject,
    markIn,
    markOut,
    newClipAtPlayhead,
    open,
    pickAndOpen,
    player,
    press,
    redo,
    removeSelected,
    step,
    toggleCropMode,
    togglePlay,
    undo,
  } from './lib/state.svelte'
  import Timeline from './lib/Timeline.svelte'
  import { formatTime } from './lib/timeline'

  let holdingFile = $state(false)

  onMount(() => {
    const stops = [followProject(), followExport(), onFileDrop((holding) => (holdingFile = holding), (paths) => paths[0] && open(paths[0]))]
    startPath().then((path) => {
      if (path) void open(path)
    })
    return () => stops.forEach((stop) => stop.then((off) => off()))
  })

  function keydown(event: KeyboardEvent) {
    const target = event.target as HTMLElement
    if (event.altKey || !app.opened) return
    const key = event.key.toLowerCase()
    const field = target.closest<HTMLElement>('input, textarea, select')
    if ((event.ctrlKey || event.metaKey) && key === 'e') {
      event.preventDefault()
      // Leaving the field saves what was typed in it, and the export waits for that save.
      field?.blur()
      if (!event.repeat) void exportSelectedOrAll()
      return
    }
    if (field) return
    if (event.ctrlKey || event.metaKey) {
      if (key !== 'z') return
      event.preventDefault()
      void (event.shiftKey ? redo() : undo())
      return
    }
    const action: Record<string, () => unknown> = {
      ' ': togglePlay,
      ',': () => step(-1),
      '.': () => step(1),
      i: markIn,
      o: markOut,
      n: newClipAtPlayhead,
      b: addBookmarkAtPlayhead,
      c: toggleCropMode,
      delete: removeSelected,
      backspace: removeSelected, // the Delete key of a Mac keyboard
      escape,
    }
    const run = action[key]
    if (run) {
      event.preventDefault()
      // A held key repeats: only frame stepping should, not an edit or play/pause.
      if (!event.repeat || key === ',' || key === '.') void run()
    }
  }
</script>

<svelte:window onkeydown={keydown} />

<div class="window" class:holding={holdingFile}>
  <header>
    <button onclick={press(pickAndOpen)}>Open video…</button>
    {#if app.opened}
      <span class="source">{app.opened.project.source}</span>
    {/if}
  </header>

  {#if app.problem}
    <div class="problem" role="alert">
      <span>{app.problem}</span>
      <button class="dismiss" aria-label="Dismiss" onclick={() => (app.problem = null)}>×</button>
    </div>
  {/if}

  {#if app.opened}
    <main>
      <Player />
      <SidePanel />
    </main>
    <footer>
      <div class="transport">
        <button onclick={press(togglePlay)}>{player.playing ? 'Pause' : 'Play'}</button>
        <button aria-label="Back one frame" onclick={press(() => step(-1))}>‹</button>
        <button aria-label="Forward one frame" onclick={press(() => step(1))}>›</button>
        <span class="time">{formatTime(player.time)} / {formatTime(app.opened.facts.length)}</span>
        <span class="hint">Space play · I O in/out · N clip · B bookmark · C crop · Del delete · Ctrl+Z undo · Ctrl+E export · , . frame · wheel zoom</span>
      </div>
      <Timeline />
    </footer>
  {:else}
    <div class="welcome">
      <p>Open a video to start cutting it.</p>
      <button class="primary" onclick={press(pickAndOpen)}>Open video…</button>
      <p class="or">or drop one on this window</p>
    </div>
  {/if}

  {#if holdingFile}
    <div class="drop">Drop to open</div>
  {/if}
</div>

<style>
  :global(html, body, #app) {
    margin: 0;
    height: 100%;
    background: #1b1b1f;
    color: #e6e6ea;
    font: 13px system-ui, sans-serif;
  }
  :global(button) {
    font: inherit;
    color: inherit;
    padding: 4px 10px;
    background: #2c2c35;
    border: 1px solid #44444f;
    border-radius: 6px;
    cursor: pointer;
  }
  :global(button:hover) {
    background: #363642;
  }
  .window {
    display: flex;
    flex-direction: column;
    height: 100%;
    position: relative;
    overflow: hidden;
  }
  header {
    display: flex;
    gap: 12px;
    align-items: center;
    padding: 8px 10px;
  }
  .source {
    color: #9a9aa6;
  }
  .problem {
    display: flex;
    justify-content: space-between;
    gap: 12px;
    align-items: center;
    margin: 0 10px 8px;
    padding: 8px 12px;
    background: #4a1d24;
    border: 1px solid #b4414f;
    border-radius: 6px;
  }
  .dismiss {
    padding: 0 8px;
    background: transparent;
    border: 0;
    font-size: 16px;
  }
  main {
    flex: 1;
    display: grid;
    grid-template-columns: minmax(0, 1fr) 300px;
    grid-template-rows: minmax(0, 1fr);
    min-height: 0;
  }
  footer {
    display: grid;
    gap: 8px;
    padding: 10px;
  }
  .transport {
    display: flex;
    gap: 6px;
    align-items: center;
  }
  .time {
    margin-left: 8px;
    font: 13px ui-monospace, monospace;
  }
  .hint {
    margin-left: auto;
    font-size: 11px;
    color: #8a8a96;
  }
  .welcome {
    flex: 1;
    display: grid;
    place-content: center;
    justify-items: center;
    gap: 10px;
  }
  .welcome p {
    margin: 0;
  }
  .primary {
    padding: 8px 18px;
    background: #3b82f6;
    border-color: #60a5fa;
  }
  .or {
    color: #8a8a96;
  }
  .holding {
    outline: 2px dashed #60a5fa;
    outline-offset: -6px;
  }
  .drop {
    position: absolute;
    inset: 0;
    display: grid;
    place-items: center;
    font-size: 20px;
    background: #1b1b1fcc;
    pointer-events: none;
  }
</style>
