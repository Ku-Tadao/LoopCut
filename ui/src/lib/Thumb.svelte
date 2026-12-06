<script lang="ts">
  import { drawFrame, film, frameAt } from './film.svelte'

  /** The frame of the source at `time`, as a small square picture. */
  let { time, length }: { time: number; length: number } = $props()
  let canvas: HTMLCanvasElement

  $effect(() => {
    void film.ready
    const ctx = canvas.getContext('2d')!
    ctx.clearRect(0, 0, canvas.width, canvas.height)
    drawFrame(ctx, frameAt(time, length), 0, 0, canvas.width, canvas.height)
  })
</script>

<canvas bind:this={canvas} width="80" height="80"></canvas>

<style>
  canvas {
    width: 40px;
    height: 40px;
    border-radius: var(--rad-s);
    background: var(--bg);
    box-shadow: 0 0 0 1px var(--ln2);
  }
</style>
