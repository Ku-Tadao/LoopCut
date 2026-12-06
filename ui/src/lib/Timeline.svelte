<script lang="ts">
  import { clipPart, drawn, movedClip, pastThreshold, setIn, setOut, type Range } from './edit'
  import { drawFrame, film, frameAt, loadFilm } from './film.svelte'
  import { preview } from './preview.svelte'
  import { addClip, app, changeBookmark, changeClip, openMenu, player, seek, select, sourceUrl } from './state.svelte'
  import {
    centerOn,
    CLIP_MARGIN,
    CLIP_TOP,
    followPlayhead,
    formatTime,
    hitTest,
    panBy,
    rulerTicks,
    timeToX,
    TRACK_HEIGHT,
    wheelZoomFactor,
    xToTime,
    zoomAt,
    type View,
  } from './timeline'

  const opened = $derived(app.opened!)
  const duration = $derived(opened.facts.length)

  let view = $state<View>({ start: 0, end: 1 })
  let width = $state(1000)
  let overviewWidth = $state(1000)
  let track: HTMLDivElement
  let overview: HTMLDivElement
  let lane: HTMLCanvasElement

  /** The filmstrip sits just inside the band the clips take. */
  const LANE_INSET = 2
  const LANE_HEIGHT = TRACK_HEIGHT - CLIP_TOP - CLIP_MARGIN - 2 * LANE_INSET

  // Derived, so that an edit (the project read again) does not take the frames again.
  const filmUrl = $derived(preview.url ?? sourceUrl())
  $effect(() => {
    void loadFilm(filmUrl, duration)
  })

  // A new source starts zoomed out.
  let shownSource = ''
  $effect(() => {
    if (opened.sourcePath !== shownSource) {
      shownSource = opened.sourcePath
      view = { start: 0, end: duration }
    }
  })

  // While playing, page the view on when the playhead runs off it.
  $effect(() => {
    if (player.playing) view = followPlayhead(view, player.time, duration)
  })

  const ticks = $derived(rulerTicks(view, width))
  const x = (time: number) => timeToX(time, view, width)
  const pointerX = (event: MouseEvent, element: HTMLElement) =>
    event.clientX - element.getBoundingClientRect().left

  /**
   * A press on the track that may become a drag: of an in or out handle, of a clip's body, of a
   * bookmark, or of empty space (which draws a clip). Until the pointer has moved past the
   * threshold it is only a click; the drag shows where things are going, and the project is
   * changed once, when the pointer is let go.
   */
  interface Drag {
    pointer: number
    kind: 'in' | 'out' | 'body' | 'bookmark' | 'draw'
    id: string
    startX: number
    /** The time under the pointer when it was pressed. */
    grab: number
    /** The clip as it was (a bookmark is a range of no length). */
    from: Range
    /** Where the dragged thing is now; null while this is still a click. */
    now: Range | null
  }
  let drag = $state<Drag | null>(null)
  let cursor = $state('crosshair')

  const shown = (clip: Range & { id: string }): Range =>
    drag?.now && drag.id === clip.id && drag.kind !== 'bookmark' && drag.kind !== 'draw' ? drag.now : clip

  // The filmstrip: frames along the part of the source in view, grey and dim except inside clips.
  $effect(() => {
    const ratio = window.devicePixelRatio || 1
    lane.width = Math.round(width * ratio)
    lane.height = Math.round(LANE_HEIGHT * ratio)
    if (!film.ready) return
    const ctx = lane.getContext('2d')!
    ctx.scale(ratio, ratio)
    const tile = (LANE_HEIGHT * film.w) / film.h
    const from = x(0)
    const to = x(duration)
    const frames = () => {
      for (let left = from + Math.max(0, Math.floor(-from / tile)) * tile; left < Math.min(width, to); left += tile) {
        const middle = xToTime(left + tile / 2, view, width, duration)
        drawFrame(ctx, frameAt(middle, duration), left, 0, tile, LANE_HEIGHT)
      }
    }
    ctx.beginPath()
    ctx.rect(from, 0, to - from, LANE_HEIGHT)
    ctx.clip()
    frames()
    ctx.globalCompositeOperation = 'saturation'
    ctx.fillStyle = '#0006'
    ctx.fillRect(0, 0, width, LANE_HEIGHT)
    ctx.globalCompositeOperation = 'source-over'
    ctx.fillStyle = '#0f1012b8'
    ctx.fillRect(0, 0, width, LANE_HEIGHT)
    ctx.beginPath()
    for (const clip of opened.project.clips) {
      const now = shown(clip)
      ctx.rect(x(now.in), 0, x(now.out) - x(now.in), LANE_HEIGHT)
    }
    if (drag?.kind === 'draw' && drag.now) ctx.rect(x(drag.now.in), 0, x(drag.now.out) - x(drag.now.in), LANE_HEIGHT)
    ctx.clip()
    frames()
  })

  function hitAt(event: MouseEvent) {
    return hitTest(
      pointerX(event, track),
      event.clientY - track.getBoundingClientRect().top,
      view,
      width,
      opened.project.clips,
      opened.project.bookmarks,
      app.selection?.kind === 'clip' ? app.selection.id : null,
    )
  }

  /** A right click on a clip or bookmark opens its menu; on empty space it does nothing. */
  function menuTrack(event: MouseEvent) {
    event.preventDefault()
    const hit = hitAt(event)
    if (hit.kind !== 'empty') openMenu(event, hit)
  }

  function pressTrack(event: PointerEvent) {
    if (event.button !== 0 || drag) return
    const hit = hitAt(event)
    const x = pointerX(event, track)
    const grab = xToTime(x, view, width, duration)
    const begin = (kind: Drag['kind'], id: string, from: Range) => {
      drag = { pointer: event.pointerId, kind, id, startX: x, grab, from, now: null }
      track.setPointerCapture(event.pointerId)
    }
    if (hit.kind === 'clip') {
      const clip = opened.project.clips.find((c) => c.id === hit.id)!
      select({ kind: 'clip', id: clip.id })
      begin(clipPart(x, clip, view, width), clip.id, clip)
    } else if (hit.kind === 'bookmark') {
      const at = opened.project.bookmarks.find((b) => b.id === hit.id)!.at
      select({ kind: 'bookmark', id: hit.id })
      seek(at)
      begin('bookmark', hit.id, { in: at, out: at })
    } else {
      // Empty space: a click seeks here, a drag draws a clip.
      select(null)
      seek(grab)
      begin('draw', '', { in: grab, out: grab })
    }
  }

  function moveTrack(event: PointerEvent) {
    if (!drag) {
      const hit = hitAt(event)
      cursor =
        hit.kind === 'clip'
          ? clipPart(pointerX(event, track), opened.project.clips.find((c) => c.id === hit.id)!, view, width) === 'body'
            ? 'grab'
            : 'ew-resize'
          : hit.kind === 'bookmark'
            ? 'ew-resize'
            : 'crosshair'
      return
    }
    const x = pointerX(event, track)
    if (drag.pointer !== event.pointerId || (!drag.now && !pastThreshold(drag.startX, x))) return
    const time = xToTime(x, view, width, duration)
    const { kind, from, grab } = drag
    if (kind === 'in') drag.now = { in: setIn(from, time, duration), out: from.out }
    else if (kind === 'out') drag.now = { in: from.in, out: setOut(from, time, duration) }
    else if (kind === 'body') drag.now = movedClip(from, time - grab, duration)
    else if (kind === 'bookmark') drag.now = { in: time, out: time }
    else drag.now = drawn(grab, time, duration)
    // The picture follows what is being dragged, so the exact frame is on show.
    if (kind === 'in') seek(drag.now.in)
    else if (kind === 'out') seek(drag.now.out)
    else if (kind === 'bookmark' || kind === 'draw') seek(time)
  }

  async function releaseTrack(event: PointerEvent) {
    const d = drag
    if (!d || d.pointer !== event.pointerId) return
    const { now } = d
    if (now && (now.in !== d.from.in || now.out !== d.from.out)) {
      // The drag stays on show until the core has answered. If it refuses, the timeline snaps back.
      if (d.kind === 'draw') await addClip(now)
      else if (d.kind === 'bookmark') await changeBookmark(d.id, { at: now.in })
      else if (d.kind === 'in') await changeClip(d.id, { inPoint: now.in })
      else if (d.kind === 'out') await changeClip(d.id, { outPoint: now.out })
      else await changeClip(d.id, { inPoint: now.in, outPoint: now.out })
    }
    drag = null
  }

  function pressOverview(event: PointerEvent) {
    if (event.button !== 0) return
    overview.setPointerCapture(event.pointerId)
    moveOverview(event)
  }

  function moveOverview(event: PointerEvent) {
    if (!overview.hasPointerCapture(event.pointerId)) return
    const time = xToTime(pointerX(event, overview), { start: 0, end: duration }, overviewWidth, duration)
    view = centerOn(view, time, duration)
  }

  // Wheel zooms at the cursor, shift-wheel (or a sideways scroll) pans. Not passive: the page
  // must not scroll or zoom as well.
  $effect(() => {
    function wheel(event: WheelEvent) {
      event.preventDefault()
      const sideways = event.shiftKey || Math.abs(event.deltaX) > Math.abs(event.deltaY)
      if (sideways) {
        const pixels = event.deltaX || event.deltaY
        view = panBy(view, (pixels / width) * (view.end - view.start), duration)
      } else {
        const at = xToTime(event.clientX - track.getBoundingClientRect().left, view, width, duration)
        view = zoomAt(view, at, wheelZoomFactor(event.deltaY), duration)
      }
    }
    track.addEventListener('wheel', wheel, { passive: false })
    return () => track.removeEventListener('wheel', wheel)
  })
</script>

<div class="timeline">
  <div
    class="track"
    bind:this={track}
    bind:clientWidth={width}
    style:height="{TRACK_HEIGHT}px"
    style:cursor
    onpointerdown={pressTrack}
    onpointermove={moveTrack}
    onpointerup={releaseTrack}
    onpointercancel={() => (drag = null)}
    oncontextmenu={menuTrack}
    role="application"
    aria-label="Timeline. Click to seek, drag to draw a clip, scroll to zoom, shift and scroll to pan."
  >
    {#each ticks as tick (tick.time)}
      <span class="tick" style:left="{x(tick.time)}px">{tick.label}</span>
    {/each}
    <canvas class="film" bind:this={lane} style:top="{CLIP_TOP + LANE_INSET}px" style:height="{LANE_HEIGHT}px"></canvas>
    {#each opened.project.clips as clip (clip.id)}
      {@const selected = app.selection?.kind === 'clip' && app.selection.id === clip.id}
      {@const now = shown(clip)}
      <div
        class="clip"
        class:selected
        class:off={!clip.export}
        style:top="{CLIP_TOP}px"
        style:bottom="{CLIP_MARGIN}px"
        style:left="{x(now.in)}px"
        style:width="{Math.max(2, x(now.out) - x(now.in))}px"
        title="{clip.name}: {formatTime(now.in)} to {formatTime(now.out)}"
      >
        <span>{clip.name}</span>
      </div>
    {/each}
    {#if drag?.kind === 'draw' && drag.now}
      <div
        class="clip selected"
        style:top="{CLIP_TOP}px"
        style:bottom="{CLIP_MARGIN}px"
        style:left="{x(drag.now.in)}px"
        style:width="{Math.max(2, x(drag.now.out) - x(drag.now.in))}px"
      ></div>
    {/if}
    {#each opened.project.bookmarks as bookmark (bookmark.id)}
      {@const selected = app.selection?.kind === 'bookmark' && app.selection.id === bookmark.id}
      {@const at = drag?.kind === 'bookmark' && drag.id === bookmark.id && drag.now ? drag.now.in : bookmark.at}
      <div
        class="bookmark"
        class:selected
        style:left="{x(at)}px"
        title="{bookmark.name}: {formatTime(at)}"
      ></div>
    {/each}
    <div class="playhead" style:left="{x(player.time)}px"></div>
  </div>

  <div
    class="overview"
    bind:this={overview}
    bind:clientWidth={overviewWidth}
    onpointerdown={pressOverview}
    onpointermove={moveOverview}
    role="application"
    aria-label="Whole video. Click or drag to move the timeline."
  >
    {#each opened.project.clips as clip (clip.id)}
      <div
        class="mini-clip"
        class:selected={app.selection?.kind === 'clip' && app.selection.id === clip.id}
        style:left="{(clip.in / duration) * 100}%"
        style:width="{((clip.out - clip.in) / duration) * 100}%"
      ></div>
    {/each}
    {#each opened.project.bookmarks as bookmark (bookmark.id)}
      <div class="mini-bookmark" style:left="{(bookmark.at / duration) * 100}%"></div>
    {/each}
    <div
      class="window"
      style:left="{(view.start / duration) * 100}%"
      style:width="{((view.end - view.start) / duration) * 100}%"
    ></div>
    <div class="mini-playhead" style:left="{(player.time / duration) * 100}%"></div>
  </div>
</div>

<style>
  .timeline {
    display: grid;
    gap: 8px;
    padding: 0 14px 12px;
  }
  .track {
    position: relative;
    overflow: hidden;
    user-select: none;
    touch-action: none;
  }
  .tick {
    position: absolute;
    top: 0;
    height: 22px;
    padding: 2px 0 0 5px;
    border-left: 1px solid var(--ln2);
    font: 10px var(--num);
    color: var(--mu);
    pointer-events: none;
    white-space: nowrap;
  }
  .film {
    position: absolute;
    left: 0;
    width: 100%;
    border-radius: var(--rad-s);
    background: var(--bg);
    box-shadow: inset 0 0 0 1px var(--ln);
    pointer-events: none;
  }
  .clip {
    position: absolute;
    overflow: hidden;
    border-radius: var(--rad-s);
    box-shadow: inset 0 0 0 1.5px var(--mu);
  }
  /* The in and out handles. */
  .clip::before,
  .clip::after {
    content: '';
    position: absolute;
    top: 0;
    bottom: 0;
    width: min(7px, 34%);
    background: var(--mu) linear-gradient(#0007, #0007) center / 1.5px 36% no-repeat;
  }
  .clip::before {
    left: 0;
  }
  .clip::after {
    right: 0;
  }
  .clip.off {
    opacity: 0.55;
  }
  .clip.selected {
    z-index: 2;
    overflow: visible;
    box-shadow:
      inset 0 0 0 2px var(--ac),
      0 6px 22px -6px var(--ac);
  }
  .clip.selected::before,
  .clip.selected::after {
    background-color: var(--ac);
  }
  .clip.selected::before {
    border-radius: var(--rad-s) 0 0 var(--rad-s);
  }
  .clip.selected::after {
    border-radius: 0 var(--rad-s) var(--rad-s) 0;
  }
  /* The clip's name, as a tab hanging from its top edge. */
  .clip span {
    position: absolute;
    left: 12px;
    top: 0;
    max-width: calc(100% - 24px);
    padding: 2px 7px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    border-radius: 0 0 3px 3px;
    background: #000c;
    color: #fff;
    font: 600 11px var(--ui);
    pointer-events: none;
  }
  .clip.selected span {
    background: var(--ac);
    color: var(--ink);
  }
  .bookmark {
    position: absolute;
    top: 12px;
    bottom: 2px;
    width: 0;
    border-left: 1.5px dashed var(--mark);
    z-index: 3;
  }
  /* Its flag. */
  .bookmark::before {
    content: '';
    position: absolute;
    left: -6px;
    top: 0;
    width: 10px;
    height: 12px;
    background: var(--mark);
    clip-path: polygon(0 0, 100% 0, 100% 100%, 50% 70%, 0 100%);
  }
  .bookmark.selected {
    border-left-style: solid;
    filter: drop-shadow(0 0 5px var(--mark));
  }
  .playhead {
    position: absolute;
    top: 0;
    bottom: 0;
    width: 1.5px;
    margin-left: -0.75px;
    background: var(--tx);
    z-index: 4;
    pointer-events: none;
  }
  .playhead::before {
    content: '';
    position: absolute;
    left: -6px;
    top: 0;
    width: 13.5px;
    height: 14px;
    background: var(--tx);
    clip-path: polygon(0 0, 100% 0, 100% 60%, 50% 100%, 0 60%);
  }
  .overview {
    position: relative;
    height: 20px;
    overflow: hidden;
    border: 1px solid var(--ln);
    border-radius: 2px;
    background: var(--bg);
    user-select: none;
    touch-action: none;
    cursor: pointer;
  }
  .mini-clip {
    position: absolute;
    top: 5px;
    bottom: 5px;
    min-width: 2px;
    border-radius: 2px;
    background: var(--mu);
  }
  .mini-clip.selected {
    background: var(--ac);
  }
  .mini-bookmark {
    position: absolute;
    top: 0;
    bottom: 0;
    width: 1.5px;
    background: var(--mark);
  }
  .window {
    position: absolute;
    top: -1px;
    bottom: -1px;
    min-width: 3px;
    border: 1px solid #ffffff59;
    border-radius: 2px;
    background: #ffffff0f;
    pointer-events: none;
  }
  .mini-playhead {
    position: absolute;
    top: 0;
    bottom: 0;
    width: 1px;
    background: var(--tx);
    pointer-events: none;
  }
</style>
