<script lang="ts">
  import { cropFromDrag, pictureRect, toFraction, type Point, type Size } from './crop'
  import { app, crop, selectedClip, setCrop } from './state.svelte'
  import { effective } from './settings'

  /** The stage this covers, and the picture in it, both in pixels: the box is placed on the picture however it is letterboxed. */
  let { stage, picture }: { stage: Size; picture: Size } = $props()

  const rect = $derived(pictureRect(stage, picture))
  const saved = $derived(effective(app.opened!.project, selectedClip()).crop)
  const shown = $derived((crop.drag && cropFromDrag(crop.drag.from, crop.drag.to)) || saved)

  const at = (event: PointerEvent, bounds: { left: number; top: number }): Point =>
    toFraction({ x: event.clientX - bounds.left, y: event.clientY - bounds.top }, rect)

  function down(event: PointerEvent) {
    const bounds = (event.currentTarget as HTMLElement).getBoundingClientRect()
    const from = at(event, bounds)
    crop.drag = { from, to: from, bounds }
  }

  // The window follows the drag, so it goes on over the side panel and past the edge of the window.
  function move(event: PointerEvent) {
    if (crop.drag && event.buttons) crop.drag.to = at(event, crop.drag.bounds)
  }

  function up(event: PointerEvent) {
    if (!crop.drag) return
    const box = cropFromDrag(crop.drag.from, at(event, crop.drag.bounds))
    crop.drag = null
    // A click that drew nothing keeps the mode on: try again, or press Escape.
    if (!box) return
    crop.drawing = false
    void setCrop(box)
  }
</script>

<svelte:window onpointermove={move} onpointerup={up} onpointercancel={() => (crop.drag = null)} />

<div class="picture" style:left="{rect.x}px" style:top="{rect.y}px" style:width="{rect.w}px" style:height="{rect.h}px">
  {#if shown}
    <div
      class="box"
      data-testid="crop-box"
      style:left="{shown.x * 100}%"
      style:top="{shown.y * 100}%"
      style:width="{shown.w * 100}%"
      style:height="{shown.h * 100}%"
    >
      <i></i><i></i><i></i><i></i>
    </div>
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
{:else if shown}
  <div class="chip">Crop <b>{Math.round(shown.w * 100)}% × {Math.round(shown.h * 100)}%</b></div>
{/if}

<style>
  .picture {
    position: absolute;
    overflow: hidden;
    border-radius: 4px;
    /* Lifts the picture off the stage; a ring, because a dark recording has no edge of its own. */
    box-shadow:
      0 0 0 1px #ffffff14,
      0 24px 70px #000b;
    pointer-events: none;
  }
  .box {
    position: absolute;
    border-radius: 2px;
    outline: 1.5px solid var(--ac);
    /* Dims what the export leaves out; the picture's own edge clips it. */
    box-shadow: 0 0 0 9999px #000a;
    /* Thirds, to line the crop up by. */
    background:
      linear-gradient(#fff5, #fff5) 33.3% 0 / 1px 100% no-repeat,
      linear-gradient(#fff5, #fff5) 66.6% 0 / 1px 100% no-repeat,
      linear-gradient(#fff5, #fff5) 0 33.3% / 100% 1px no-repeat,
      linear-gradient(#fff5, #fff5) 0 66.6% / 100% 1px no-repeat;
  }
  .box i {
    position: absolute;
    width: 14px;
    height: 14px;
    border: 3px solid var(--ac);
  }
  .box i:nth-child(1) {
    left: -3px;
    top: -3px;
    border-right: 0;
    border-bottom: 0;
  }
  .box i:nth-child(2) {
    right: -3px;
    top: -3px;
    border-left: 0;
    border-bottom: 0;
  }
  .box i:nth-child(3) {
    left: -3px;
    bottom: -3px;
    border-right: 0;
    border-top: 0;
  }
  .box i:nth-child(4) {
    right: -3px;
    bottom: -3px;
    border-left: 0;
    border-top: 0;
  }
  .capture {
    position: absolute;
    inset: 0;
    cursor: crosshair;
    touch-action: none;
  }
  .capture span,
  .chip {
    position: absolute;
    padding: 6px 10px;
    border: 1px solid var(--ln2);
    border-radius: var(--rad-s);
    background: #000a;
    backdrop-filter: blur(10px);
    font: 11px var(--num);
    color: var(--mu);
    pointer-events: none;
  }
  .capture span {
    top: 0;
    left: 50%;
    transform: translateX(-50%);
    color: var(--tx);
    white-space: nowrap;
  }
  .chip {
    right: 0;
    bottom: 0;
  }
  .chip b {
    color: var(--tx);
    font-weight: 500;
  }
</style>
