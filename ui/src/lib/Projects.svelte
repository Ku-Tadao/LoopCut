<script lang="ts">
  import { recentProjects } from './api'
  import { baseName } from './exporting'
  import Icon from './Icon.svelte'
  import { app, open, pickAndOpen } from './state.svelte'

  /** The projects opened lately, to go back to one, and the way to another video. `onpick` is told when one is chosen. */
  let { onpick = () => {} }: { onpick?: () => void } = $props()

  let recent = $state<string[]>([])
  // Read each time the list comes on show, so it has what was opened since.
  recentProjects().then((paths) => (recent = paths))

  const name = (path: string) => baseName(path).replace(/\.loopcut\.json$/, '')
  const folder = (path: string) => path.slice(0, path.length - baseName(path).length - 1)

  function pick(path: string) {
    onpick()
    if (path !== app.opened?.path) void open(path)
  }
</script>

<div class="projects">
  <h2 class="heading">Recent projects <span>{recent.length}</span></h2>
  <div class="list">
    {#each recent as path (path)}
      <button class="row" class:current={path === app.opened?.path} title={path} onclick={() => pick(path)}>
        <b>{name(path)}</b>
        <small>{folder(path)}</small>
      </button>
    {:else}
      <p class="empty">Videos you open are listed here, to pick up where you left off.</p>
    {/each}
  </div>
  <button
    class="btn"
    onclick={() => {
      onpick()
      void pickAndOpen()
    }}
  >
    <Icon name="open" />Open another video
  </button>
</div>

<style>
  .projects {
    display: flex;
    flex-direction: column;
    width: 300px;
    min-height: 0;
    padding: 16px;
    background: var(--panel);
    border-right: 1px solid var(--ln);
  }
  .list {
    flex: 1;
    min-height: 0;
    margin: 0 -7px 12px;
    overflow-y: auto;
  }
  .row {
    display: grid;
    width: 100%;
    padding: 7px;
    text-align: left;
    background: none;
    border: 1px solid transparent;
    border-radius: var(--rad);
    transition: background 0.12s;
  }
  .row:hover {
    background: var(--r);
  }
  .row.current {
    background: var(--r);
    border-color: var(--ac);
  }
  b,
  small {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  b {
    font-weight: 600;
  }
  small {
    margin-top: 1px;
    color: var(--mu);
    font: 11px var(--num);
    /* Cut at the start, so the folder nearest the video stays in view. */
    direction: rtl;
    text-align: left;
  }
  .empty {
    margin: 0 7px;
    font-size: 12px;
    color: var(--mu);
  }
  .btn {
    display: flex;
    gap: 8px;
    align-items: center;
    justify-content: center;
    height: 32px;
  }
</style>
