<script lang="ts">
  import { clipPart, drawn, movedClip, pastThreshold, setIn, setOut, type Range } from './edit'
  import { addClip, app, changeBookmark, changeClip, player, seek, select } from './state.svelte'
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
  const pointerX = (event: PointerEvent, element: HTMLElement) =>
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

  function hitAt(event: PointerEvent) {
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
    role="application"
    aria-label="Timeline. Click to seek, drag to draw a clip, scroll to zoom, shift and scroll to pan."
  >
    {#each ticks as tick (tick.time)}
      <span class="tick" style:left="{x(tick.time)}px">{tick.label}</span>
    {/each}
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
    gap: 6px;
  }
  .track {
    position: relative;
    overflow: hidden;
    background: #23232a;
    border-radius: 6px;
    user-select: none;
    touch-action: none;
  }
  .tick {
    position: absolute;
    top: 0;
    height: 100%;
    padding: 2px 0 0 4px;
    border-left: 1px solid #3a3a45;
    font: 10px ui-monospace, monospace;
    color: #8a8a96;
    pointer-events: none;
    white-space: nowrap;
  }
  .clip {
    position: absolute;
    overflow: hidden;
    box-sizing: border-box;
    background: #3b82f655;
    border: 1px solid #60a5fa;
    border-radius: 3px;
  }
  /* The in and out handles. */
  .clip::before,
  .clip::after {
    content: '';
    position: absolute;
    top: 0;
    bottom: 0;
    width: 3px;
    background: #60a5fa;
  }
  .clip::before {
    left: 0;
  }
  .clip::after {
    right: 0;
  }
  .clip.selected::before,
  .clip.selected::after {
    background: #fbbf24;
  }
  .clip.off {
    border-style: dashed;
    opacity: 0.6;
  }
  .clip.selected {
    background: #f59e0b66;
    border-color: #fbbf24;
    z-index: 2;
  }
  .clip span {
    position: absolute;
    left: 5px;
    top: 4px;
    font-size: 11px;
    white-space: nowrap;
    pointer-events: none;
  }
  .bookmark {
    position: absolute;
    top: 0;
    bottom: 0;
    width: 3px;
    margin-left: -1px;
    background: #f43f5e;
    z-index: 3;
  }
  .bookmark.selected {
    width: 5px;
    margin-left: -2px;
    background: #fb7185;
  }
  .playhead {
    position: absolute;
    top: 0;
    bottom: 0;
    width: 1px;
    background: #fff;
    z-index: 4;
    pointer-events: none;
  }
  .overview {
    position: relative;
    height: 22px;
    background: #23232a;
    border-radius: 6px;
    overflow: hidden;
    user-select: none;
    touch-action: none;
    cursor: pointer;
  }
  .mini-clip {
    position: absolute;
    top: 6px;
    bottom: 6px;
    min-width: 2px;
    background: #60a5fa;
    opacity: 0.8;
  }
  .mini-bookmark {
    position: absolute;
    top: 0;
    bottom: 0;
    width: 2px;
    background: #f43f5e;
  }
  .window {
    position: absolute;
    top: 0;
    bottom: 0;
    min-width: 3px;
    box-sizing: border-box;
    border: 1px solid #ffffffcc;
    background: #ffffff1f;
    pointer-events: none;
  }
  .mini-playhead {
    position: absolute;
    top: 0;
    bottom: 0;
    width: 1px;
    background: #fff;
    pointer-events: none;
  }
</style>
