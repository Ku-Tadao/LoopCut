<script lang="ts">
  import { app, player, seek, select } from './state.svelte'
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

  function pressTrack(event: PointerEvent) {
    if (event.button !== 0) return
    const hit = hitTest(
      pointerX(event, track),
      event.clientY - track.getBoundingClientRect().top,
      view,
      width,
      opened.project.clips,
      opened.project.bookmarks,
      app.selection?.kind === 'clip' ? app.selection.id : null,
    )
    if (hit.kind === 'clip') {
      select({ kind: 'clip', id: hit.id })
    } else if (hit.kind === 'bookmark') {
      select({ kind: 'bookmark', id: hit.id })
      seek(opened.project.bookmarks.find((b) => b.id === hit.id)!.at)
    } else {
      // Empty space: seek here, and keep seeking while the pointer is dragged.
      select(null)
      scrub(event)
      track.setPointerCapture(event.pointerId)
    }
  }

  function scrub(event: PointerEvent) {
    seek(xToTime(pointerX(event, track), view, width, duration))
  }

  function dragTrack(event: PointerEvent) {
    if (track.hasPointerCapture(event.pointerId)) scrub(event)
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
    onpointerdown={pressTrack}
    onpointermove={dragTrack}
    role="application"
    aria-label="Timeline. Click to seek, scroll to zoom, shift and scroll to pan."
  >
    {#each ticks as tick (tick.time)}
      <span class="tick" style:left="{x(tick.time)}px">{tick.label}</span>
    {/each}
    {#each opened.project.clips as clip (clip.id)}
      {@const selected = app.selection?.kind === 'clip' && app.selection.id === clip.id}
      <div
        class="clip"
        class:selected
        class:off={!clip.export}
        style:top="{CLIP_TOP}px"
        style:bottom="{CLIP_MARGIN}px"
        style:left="{x(clip.in)}px"
        style:width="{Math.max(2, x(clip.out) - x(clip.in))}px"
        title="{clip.name}: {formatTime(clip.in)} to {formatTime(clip.out)}"
      >
        <span>{clip.name}</span>
      </div>
    {/each}
    {#each opened.project.bookmarks as bookmark (bookmark.id)}
      {@const selected = app.selection?.kind === 'bookmark' && app.selection.id === bookmark.id}
      <div
        class="bookmark"
        class:selected
        style:left="{x(bookmark.at)}px"
        title="{bookmark.name}: {formatTime(bookmark.at)}"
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
    cursor: crosshair;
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
    cursor: pointer;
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
    cursor: pointer;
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
