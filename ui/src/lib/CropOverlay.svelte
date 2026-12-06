<script lang="ts">
  import { cropFromDrag, pictureRect, toFraction, type Point, type Size } from './crop'
  import { app, crop, selectedClip, setCrop } from './state.svelte'
  import { effective } from './settings'

  /** The stage this covers, and the picture in it, both in pixels: the box is placed on the picture however it is letterboxed. */
  let { stage, picture }: { stage: Size; picture: Size } = $props()

  const rect = $derived(pictureRect(stage, picture))
  const saved = $derived(effective(app.opened!.project, selectedClip()).crop)
  /** The drag in progress, in fractions of the picture, with where the capture area was when it began. */
  let drag = $state<{ from: Point; to: Point; bounds: DOMRect } | null>(null)
  const shown = $derived((drag && cropFromDrag(drag.from, drag.to)) || saved)

  const at = (event: PointerEvent, bounds: DOMRect): Point =>
    toFraction({ x: event.clientX - bounds.left, y: event.clientY - bounds.top }, rect)

  function down(event: PointerEvent) {
    const bounds = (event.currentTarget as HTMLElement).getBoundingClientRect()
    const from = at(event, bounds)
    drag = { from, to: from, bounds }
  }

  // The window follows the drag, so it goes on over the side panel and past the edge of the window.
  function move(event: PointerEvent) {
    if (drag && event.buttons) drag.to = at(event, drag.bounds)
  }

  function up(event: PointerEvent) {
    if (!drag) return
    const box = cropFromDrag(drag.from, at(event, drag.bounds))
    drag = null
    // A click that drew nothing keeps the mode on: try again, or press Escape.
    if (!box) return
    crop.drawing = false
    void setCrop(box)
  }
</script>

<svelte:window onpointermove={move} onpointerup={up} onpointercancel={() => (drag = null)} />

<div class="picture" style:left="{rect.x}px" style:top="{rect.y}px" style:width="{rect.w}px" style:height="{rect.h}px">
  {#if shown}
    <div
      class="box"
      data-testid="crop-box"
      style:left="{shown.x * 100}%"
      style:top="{shown.y * 100}%"
      style:width="{shown.w * 100}%"
      style:height="{shown.h * 100}%"
    ></div>
  {/if}
</div>
{#if crop.drawing}
  <div
    class="capture"
    data-testid="crop-capture"
    role="application"
    aria-label="Drag on the picture to draw the crop"
    onpointerdown={down}
  >
    <span>Drag on the picture to crop · Esc cancels</span>
  </div>
{/if}

<style>
  .picture {
    position: absolute;
    overflow: hidden;
    pointer-events: none;
  }
  .box {
    position: absolute;
    box-sizing: border-box;
    border: 2px solid #f59e0b;
    /* Dims what the export leaves out; the picture's own edge clips it. */
    box-shadow: 0 0 0 9999px #000a;
  }
  .capture {
    position: absolute;
    inset: 0;
    cursor: crosshair;
    touch-action: none;
  }
  .capture span {
    position: absolute;
    top: 8px;
    left: 50%;
    transform: translateX(-50%);
    padding: 2px 10px;
    font-size: 12px;
    background: #000b;
    border-radius: 4px;
    pointer-events: none;
  }
</style>
