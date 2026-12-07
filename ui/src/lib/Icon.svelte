<script lang="ts" module>
  // One line drawing per name, on a 16 by 16 grid.
  const PATHS = {
    open: 'M2 12V4h4l1.5 2H14v6z',
    undo: 'M6 4 3 7l3 3M3 7h6a4 4 0 0 1 0 8H7',
    redo: 'm10 4 3 3-3 3M13 7H7a4 4 0 0 0 0 8h2',
    prev: 'M10 4 6 8l4 4',
    next: 'm6 4 4 4-4 4',
    clip: 'M3 3v10M13 3v10M3 8h10',
    mark: 'M4 14V2h8v12l-4-3z',
    crop: 'M4 1v11h11M1 4h11v11',
    export: 'M8 10V2M5 5l3-3 3 3M3 10v4h10v-4',
    select: 'm3 2 9 5-4 1.5L6.5 13z',
    trash: 'M3 4h10M6 4V2h4v2M4.5 4l.5 10h6l.5-10',
    close: 'm4 4 8 8M12 4l-8 8',
    help: 'M8 1.5a6.5 6.5 0 1 0 0 13 6.5 6.5 0 0 0 0-13zM6 6.2a2 2 0 1 1 3 1.7c-.7.4-1 .8-1 1.6M8 11.8v.1',
  }
  const FILLED = { play: 'M5.5 3v10l8-5z', pause: 'M4 3h3v10H4zM9 3h3v10H9z' }
  export type IconName = keyof typeof PATHS | keyof typeof FILLED
</script>

<script lang="ts">
  let { name }: { name: IconName } = $props()
</script>

<svg viewBox="0 0 16 16" aria-hidden="true">
  {#if name in FILLED}
    <path d={FILLED[name as keyof typeof FILLED]} fill="currentColor" stroke="none" />
  {:else}
    <path d={PATHS[name as keyof typeof PATHS]} />
  {/if}
</svg>

<style>
  svg {
    width: 16px;
    height: 16px;
    flex: none;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.6;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
</style>
