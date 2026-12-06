// The maths of editing on the timeline, with no DOM and no framework: telling a click from a drag,
// which part of a clip is grabbed, and where an in point, an out point or a whole clip may go.
// Times are kept to the millisecond, as the project keeps them. The core has the last word on what
// is valid; this keeps what the pointer can do inside those rules so a drag never ends refused.

import { timeToX, type View } from './timeline'

export interface Range {
  in: number
  out: number
}

/** The shortest a clip may be, in seconds (a rule of the project). */
export const MIN_CLIP = 0.1
/** How far (px) a pointer must move before a press becomes a drag. */
export const DRAG_THRESHOLD = 4
/** How wide (px) the in and out handles at a clip's ends are, at most. */
export const HANDLE_WIDTH = 7
/** The nudge buttons, in seconds, in the order they are shown. */
export const NUDGES = [-0.5, -0.1, 0.1, 0.5]
/** How long (s) a clip made with a key is. */
export const NEW_CLIP_LENGTH = 1

const clamp = (value: number, low: number, high: number) => Math.max(low, Math.min(high, value))
const millis = (seconds: number) => Math.round(seconds * 1000) / 1000

export const pastThreshold = (startX: number, x: number) => Math.abs(x - startX) > DRAG_THRESHOLD

export type ClipPart = 'in' | 'out' | 'body'

/** What of `clip` pixel `x` is on: an end handle, or the body. Narrow clips give a third to each handle. */
export function clipPart(x: number, clip: Range, view: View, width: number): ClipPart {
  const left = timeToX(clip.in, view, width)
  const right = timeToX(clip.out, view, width)
  const grab = Math.min(HANDLE_WIDTH, (right - left) / 3)
  if (x <= left + grab) return 'in'
  if (x >= right - grab) return 'out'
  return 'body'
}

/** The in point for a drag to `time`: inside the source, and a minimum clip length before the out point. */
export const setIn = (clip: Range, time: number, length: number) =>
  millis(clamp(time, 0, Math.min(length, clip.out - MIN_CLIP)))

/** The out point for a drag to `time`: inside the source, and a minimum clip length after the in point. */
export const setOut = (clip: Range, time: number, length: number) =>
  millis(clamp(time, clip.in + MIN_CLIP, length))

/** The new in or out point after a nudge button of `seconds` (negative is earlier). */
export const nudged = (clip: Range, edge: 'in' | 'out', seconds: number, length: number) =>
  edge === 'in' ? setIn(clip, clip.in + seconds, length) : setOut(clip, clip.out + seconds, length)

/** `clip` shifted by `seconds` with its length kept; it stops at the ends of the source. */
export function movedClip(clip: Range, seconds: number, length: number): Range {
  const size = clip.out - clip.in
  const start = clamp(clip.in + seconds, 0, length - size)
  return { in: millis(start), out: millis(start + size) }
}

/**
 * The clip drawn by a drag from `from` to `to` (both inside the source). A drag shorter than a
 * clip may be grows to the minimum in the direction of the drag, or back from the end of the source.
 */
export function drawn(from: number, to: number, length: number): Range {
  let low = Math.min(from, to)
  let high = Math.max(from, to)
  if (high - low < MIN_CLIP) {
    if (to < from) {
      low = Math.max(0, high - MIN_CLIP)
      high = low + MIN_CLIP
    } else {
      high = Math.min(length, low + MIN_CLIP)
      low = high - MIN_CLIP
    }
  }
  return { in: millis(low), out: millis(high) }
}

/** The clip an I or N key makes at the playhead: a second long, ending at the source's end at the latest. */
export function newClip(time: number, length: number): Range {
  const out = Math.min(length, time + NEW_CLIP_LENGTH)
  return { in: millis(Math.max(0, Math.min(time, out - MIN_CLIP))), out: millis(out) }
}

/** Where to jump when a playing selected clip has reached its out point; null while it has not. */
export const loopBack = (time: number, clip: Range): number | null => (time >= clip.out ? clip.in : null)
