// The timeline's maths, with no DOM and no framework: where a time sits on screen, zooming and
// panning, what is under the pointer, which frame is next, how a time is written.

/** The part of the source the timeline shows, in seconds. */
export interface View {
  start: number
  end: number
}

export interface ClipSpan {
  id: string
  in: number
  out: number
}

export interface BookmarkAt {
  id: string
  at: number
}

export type Hit = { kind: 'bookmark' | 'clip'; id: string } | { kind: 'empty' }

/** The closest zoom: this many seconds across the whole timeline. */
export const MIN_SPAN = 0.2
/** The track's height, and where clips sit in it: below the ruler, above a margin. */
export const TRACK_HEIGHT = 104
export const CLIP_TOP = 30
export const CLIP_MARGIN = 8
/** How far (px) from a bookmark or clip a pointer still counts as on it. */
export const HIT_SLOP = 4

const clamp = (value: number, low: number, high: number) => Math.max(low, Math.min(high, value))

export function timeToX(time: number, view: View, width: number): number {
  return ((time - view.start) / (view.end - view.start)) * width
}

/** The source time under pixel `x`, kept inside the source. */
export function xToTime(x: number, view: View, width: number, duration: number): number {
  return clamp(view.start + (x / width) * (view.end - view.start), 0, duration)
}

/** Slides a view of `span` seconds so it starts at `start` without leaving the source. */
function placed(start: number, span: number, duration: number): View {
  const from = clamp(start, 0, Math.max(0, duration - span))
  return { start: from, end: from + span }
}

/** Zooms by `factor` (below 1 is closer in) keeping `anchor`, a time, at the same place on screen. */
export function zoomAt(view: View, anchor: number, factor: number, duration: number): View {
  const span = view.end - view.start
  const next = clamp(span * factor, Math.min(MIN_SPAN, duration), duration)
  const fraction = (anchor - view.start) / span
  return placed(anchor - fraction * next, next, duration)
}

/** How much one wheel notch zooms by: rolling up zooms in. */
export function wheelZoomFactor(deltaY: number): number {
  return Math.exp(deltaY * 0.002)
}

export function panBy(view: View, seconds: number, duration: number): View {
  return placed(view.start + seconds, view.end - view.start, duration)
}

export function centerOn(view: View, time: number, duration: number): View {
  const span = view.end - view.start
  return placed(time - span / 2, span, duration)
}

/** Pages the view on when the playhead has left it; the same object back when it has not. */
export function followPlayhead(view: View, time: number, duration: number): View {
  if (time >= view.start && time <= view.end) return view
  return placed(time, view.end - view.start, duration)
}

/**
 * What a pointer at pixel (`x`, `y`) on the track is on. A bookmark, drawn the full height, is hit at
 * any `y`; a clip only inside its own box, so the ruler above and the margin below are empty space
 * that seeks. A bookmark wins over a clip. Of overlapping clips the selected
 * one wins, then the one drawn last (the later in `clips`). Things thinner than the slop stay hittable.
 */
export function hitTest(
  x: number,
  y: number,
  view: View,
  width: number,
  clips: ClipSpan[],
  bookmarks: BookmarkAt[],
  selectedClip?: string | null,
): Hit {
  const bookmark = bookmarks
    .map((b) => ({ id: b.id, away: Math.abs(timeToX(b.at, view, width) - x) }))
    .filter((b) => b.away <= HIT_SLOP)
    .sort((a, b) => a.away - b.away)[0]
  if (bookmark) return { kind: 'bookmark', id: bookmark.id }
  const inBand = y >= CLIP_TOP && y <= TRACK_HEIGHT - CLIP_MARGIN
  const over = clips.filter((c) => {
    if (!inBand) return false
    const left = timeToX(c.in, view, width)
    const right = timeToX(c.out, view, width)
    const middle = (left + right) / 2
    const half = Math.max((right - left) / 2, HIT_SLOP)
    return x >= middle - half && x <= middle + half
  })
  const clip = over.find((c) => c.id === selectedClip) ?? over[over.length - 1]
  return clip ? { kind: 'clip', id: clip.id } : { kind: 'empty' }
}

/** The time to show the frame before (`-1`) or after (`1`) the one at `time`: inside that frame, not on its edge. */
export function stepFrame(time: number, fps: number, direction: -1 | 1, duration: number): number {
  const frame = Math.floor(time * fps + 1e-6) + direction
  return clamp((frame + 0.5) / fps, 0, duration)
}

/** `1:14.050`, or `1:02:05.250` from an hour on. */
export function formatTime(seconds: number): string {
  const ms = Math.floor(Math.max(0, seconds) * 1000 + 1e-6)
  const h = Math.floor(ms / 3_600_000)
  const m = Math.floor(ms / 60_000) % 60
  const s = Math.floor(ms / 1000) % 60
  const rest = String(ms % 1000).padStart(3, '0')
  const sec = String(s).padStart(2, '0')
  return h > 0 ? `${h}:${String(m).padStart(2, '0')}:${sec}.${rest}` : `${m}:${sec}.${rest}`
}

const TICK_STEPS = [0.1, 0.25, 0.5, 1, 2, 5, 10, 15, 30, 60, 120, 300, 600, 1800, 3600]
/** Room (px) each ruler label needs. */
const TICK_SPACING = 90

export interface Tick {
  time: number
  label: string
}

/** Ruler ticks on round times across the view, spaced so their labels do not touch. */
export function rulerTicks(view: View, width: number): Tick[] {
  const span = view.end - view.start
  const step = TICK_STEPS.find((s) => (s / span) * width >= TICK_SPACING) ?? 7200
  const digits = step % 1 === 0 ? 0 : (step * 10) % 1 === 0 ? 1 : 2
  const ticks: Tick[] = []
  for (let n = Math.ceil(view.start / step - 1e-9); n * step <= view.end + 1e-9; n++) {
    const time = Math.round(n * step * 1000) / 1000
    const full = formatTime(time)
    ticks.push({ time, label: full.slice(0, full.length - 3 + digits).replace(/\.$/, '') })
  }
  return ticks
}
