<script lang="ts">
  import { onMount } from 'svelte'
  import { onFileDrop, startPath } from './lib/api'
  import { exporting, exportSelectedOrAll, followExport, startExport } from './lib/export.svelte'
  import { baseName } from './lib/exporting'
  import Help from './lib/Help.svelte'
  import Icon from './lib/Icon.svelte'
  import Player from './lib/Player.svelte'
  import Projects from './lib/Projects.svelte'
  import SidePanel from './lib/SidePanel.svelte'
  import {
    addBookmarkAtPlayhead,
    app,
    crop,
    escape,
    followProject,
    markIn,
    markOut,
    menu,
    newClipAtPlayhead,
    open,
    pickAndOpen,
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
  import Transport from './lib/Transport.svelte'

  let holdingFile = $state(false)
  /** The list of recent projects, slid over an open project by the logo. With nothing open it is always there. */
  let showProjects = $state(false)
  let help: HTMLDialogElement

  const MAC = navigator.userAgent.includes('Mac')
  const facts = $derived(app.opened?.facts)
  const toExport = $derived(app.opened?.project.clips.filter((clip) => clip.export).length ?? 0)
  const oneClip = $derived(app.selection?.kind === 'clip')

  onMount(() => {
    const stops = [followProject(), followExport(), onFileDrop((holding) => (holdingFile = holding), (paths) => paths[0] && open(paths[0]))]
    startPath().then((path) => {
      if (path) void open(path)
    })
    return () => stops.forEach((stop) => stop.then((off) => off()))
  })

  function keydown(event: KeyboardEvent) {
    const target = event.target as HTMLElement
    if (help.open) return
    if (showProjects && event.key === 'Escape') {
      showProjects = false
      return
    }
    if (event.altKey || !app.opened) return
    if (menu.at) {
      menu.at = null
      if (event.key === 'Escape') return
    }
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
      '?': () => help.showModal(),
    }
    const run = action[key]
    if (run) {
      event.preventDefault()
      // A held key repeats: only frame stepping should, not an edit or play/pause.
      if (!event.repeat || key === ',' || key === '.') void run()
    }
  }
</script>

<svelte:window
  onkeydown={keydown}
  onblur={() => (menu.at = null)}
  onpointerdown={(e) => {
    const on = e.target as Element
    if (!on.closest('.menu')) menu.at = null
    if (!on.closest('.drawer, .logo')) showProjects = false
  }}
/>

<div class="window" class:holding={holdingFile}>
  <header>
    <button
      class="logo"
      title="Recent projects"
      aria-expanded={showProjects || !app.opened}
      disabled={!app.opened}
      onclick={press(() => (showProjects = !showProjects))}
    >
      <i></i>LoopCut
    </button>
    {#if app.opened && facts}
      <div class="file">
        <b>{baseName(app.opened.sourcePath)}</b>
        <small>{formatTime(facts.length)} · {facts.width}×{facts.height} · {Number(facts.fps.toFixed(2))} fps</small>
      </div>
    {/if}
    <span class="gap"></span>
    <button class="ib" title="How LoopCut works (?)" aria-label="Help" onclick={() => help.showModal()}><Icon name="help" /></button>
    <button class="ib" title="Open video" aria-label="Open video" onclick={press(pickAndOpen)}><Icon name="open" /></button>
    {#if app.opened}
      <button class="ib" title="Undo (Ctrl+Z)" aria-label="Undo" onclick={press(undo)}><Icon name="undo" /></button>
      <button class="ib" title="Redo (Ctrl+Shift+Z)" aria-label="Redo" onclick={press(redo)}><Icon name="redo" /></button>
      <button
        class="go"
        title="Files go beside the video"
        disabled={exporting.running || (!oneClip && !toExport)}
        onclick={press(exportSelectedOrAll)}
      >
        <Icon name="export" />
        {oneClip ? 'Export clip' : `Export ${toExport} ${toExport === 1 ? 'clip' : 'clips'}`}
        <kbd>{MAC ? '⌘E' : 'Ctrl E'}</kbd>
      </button>
    {/if}
  </header>

  {#if app.problem}
    <div class="problem" role="alert">
      <span>{app.problem}</span>
      <button class="ib" aria-label="Dismiss" onclick={() => (app.problem = null)}><Icon name="close" /></button>
    </div>
  {/if}

  {#if app.opened}
    <main>
      <nav aria-label="Tools">
        <button class="ib" class:cur={!crop.drawing} title="Select (Esc)" aria-label="Select" onclick={press(escape)}><Icon name="select" /></button>
        <button class="ib" title="New clip at the playhead (N)" aria-label="New clip" onclick={press(newClipAtPlayhead)}><Icon name="clip" /></button>
        <button class="ib" title="Bookmark at the playhead (B)" aria-label="Bookmark" onclick={press(addBookmarkAtPlayhead)}><Icon name="mark" /></button>
        <button class="ib" class:on={crop.drawing} title="Draw a crop (C)" aria-label="Draw a crop" aria-pressed={crop.drawing} onclick={press(toggleCropMode)}><Icon name="crop" /></button>
      </nav>
      <Player />
      <SidePanel />
    </main>
    <footer>
      <Transport />
      <Timeline />
    </footer>
    {#if showProjects}
      <div class="drawer"><Projects onpick={() => (showProjects = false)} /></div>
    {/if}
  {:else}
    <div class="start">
      <Projects />
      <div class="welcome">
        <div class="logo big"><i></i></div>
        <h1>Cut a video into loops</h1>
        <p>Open a video, or drop one on this window.</p>
        <button class="go" onclick={press(pickAndOpen)}><Icon name="open" />Open video</button>
        <div class="steps"><Help /></div>
      </div>
    </div>
  {/if}

  {#if menu.at && app.selection}
    {@const chosen = app.selection}
    <div class="menu" role="menu" style:left="{Math.min(menu.at.x, innerWidth - 190)}px" style:top="{Math.min(menu.at.y, innerHeight - 80)}px">
      {#if chosen.kind === 'clip'}
        <button role="menuitem" disabled={exporting.running} onclick={press(() => ((menu.at = null), startExport(chosen.id)))}>
          <Icon name="export" />Export this clip
        </button>
      {/if}
      <button role="menuitem" class="danger" onclick={press(() => ((menu.at = null), removeSelected()))}>
        <Icon name="trash" />Remove {chosen.kind}
      </button>
    </div>
  {/if}

  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions (Esc closes it; the click is for the backdrop) -->
  <dialog bind:this={help} aria-label="How LoopCut works" onclick={(e) => e.target === help && help.close()}>
    <div class="help">
      <h2 class="heading">How LoopCut works <button class="ib" aria-label="Close" onclick={() => help.close()}><Icon name="close" /></button></h2>
      <Help keys />
    </div>
  </dialog>

  {#if holdingFile}
    <div class="drop">Drop to open</div>
  {/if}
</div>

<style>
  .window {
    display: flex;
    flex-direction: column;
    height: 100%;
    position: relative;
  }
  header {
    flex: none;
    display: flex;
    align-items: center;
    gap: 8px;
    height: 48px;
    padding: 0 12px;
    background: var(--panel);
    box-shadow: var(--hi);
    border-bottom: 1px solid var(--ln);
  }
  .logo {
    display: flex;
    gap: 9px;
    align-items: center;
    height: 32px;
    margin-left: -6px;
    padding: 0 14px 0 6px;
    border: 0;
    border-radius: var(--rad-s);
    background: none;
    transition: background 0.12s;
    font-weight: 700;
    font-size: 11px;
    letter-spacing: 0.16em;
    text-transform: uppercase;
  }
  button.logo:not(:disabled):hover,
  button.logo[aria-expanded='true']:not(:disabled) {
    background: var(--r);
  }
  button.logo:disabled {
    opacity: 1;
  }
  .logo i {
    width: 22px;
    height: 22px;
    display: grid;
    place-items: center;
    border-radius: 2px;
    background: var(--ac);
  }
  .logo i::before {
    content: '';
    width: 10px;
    height: 10px;
    border: 2.5px solid var(--ink);
    border-right-color: transparent;
    border-radius: 50%;
    transform: rotate(-45deg);
  }
  .file {
    display: flex;
    gap: 10px;
    align-items: baseline;
    min-width: 0;
    padding-left: 14px;
    border-left: 1px solid var(--ln2);
  }
  .file b {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-weight: 600;
  }
  .file small {
    flex: none;
    color: var(--mu);
    font: 11px var(--num);
  }
  .gap {
    flex: 1;
  }
  .go {
    margin-left: 6px;
  }
  .problem {
    flex: none;
    display: flex;
    justify-content: space-between;
    gap: 12px;
    align-items: center;
    padding: 4px 6px 4px 14px;
    background: #ff5d7314;
    border-bottom: 1px solid #ff5d7366;
    user-select: text;
    -webkit-user-select: text;
  }
  main {
    flex: 1;
    display: grid;
    grid-template-columns: 49px minmax(0, 1fr) 324px;
    grid-template-rows: minmax(0, 1fr);
    min-height: 0;
  }
  nav {
    display: grid;
    gap: 6px;
    align-content: start;
    padding: 10px 8px;
    background: var(--bg);
    border-right: 1px solid var(--ln);
  }
  nav .cur {
    background: var(--r);
    color: var(--tx);
  }
  footer {
    flex: none;
    background: var(--panel);
    box-shadow: var(--hi);
    border-top: 1px solid var(--ln);
  }
  .start {
    flex: 1;
    display: flex;
    min-height: 0;
  }
  .drawer {
    position: absolute;
    left: 0;
    top: 48px;
    bottom: 0;
    z-index: 5;
    display: flex;
    box-shadow: 24px 0 60px #000a;
  }
  .welcome {
    flex: 1;
    display: grid;
    place-content: center;
    justify-items: center;
    gap: 10px;
    background: var(--stage);
  }
  .welcome h1 {
    margin: 14px 0 0;
    font-size: 20px;
    font-weight: 600;
    letter-spacing: -0.01em;
  }
  .welcome p {
    margin: 0 0 14px;
    color: var(--mu);
  }
  .logo.big {
    height: auto;
    margin: 0;
    padding: 0;
  }
  .logo.big i {
    width: 44px;
    height: 44px;
    border-radius: var(--rad);
    box-shadow: 0 0 40px -6px var(--ac);
  }
  .logo.big i::before {
    width: 20px;
    height: 20px;
    border-width: 5px;
  }
  .steps {
    margin-top: 28px;
    padding-top: 24px;
    border-top: 1px solid var(--ln);
  }
  dialog {
    padding: 0;
    border: 1px solid var(--ln2);
    border-radius: var(--rad);
    background: var(--p);
    color: var(--tx);
    box-shadow: 0 24px 60px #000a;
  }
  dialog::backdrop {
    background: #0f1012b3;
  }
  .help {
    padding: 18px 22px 22px;
  }
  .help h2 {
    display: flex;
    justify-content: space-between;
    align-items: center;
  }
  .menu {
    position: fixed;
    z-index: 10;
    display: grid;
    min-width: 180px;
    padding: 4px;
    border: 1px solid var(--ln2);
    border-radius: var(--rad);
    background: var(--p);
    box-shadow:
      0 12px 32px #000a,
      var(--hi);
  }
  .menu button {
    display: flex;
    gap: 10px;
    align-items: center;
    padding: 7px 10px;
    border: 0;
    border-radius: var(--rad-s);
    background: none;
    text-align: left;
  }
  .menu button:not(:disabled):hover {
    background: var(--r2);
  }
  .menu .danger {
    color: var(--mark);
  }
  .holding {
    outline: 1.5px dashed var(--ac);
    outline-offset: -6px;
  }
  .drop {
    position: absolute;
    inset: 0;
    display: grid;
    place-items: center;
    font-size: 20px;
    font-weight: 600;
    background: #0f1012d9;
    pointer-events: none;
  }
</style>
