import { describe, expect, it } from 'vitest'
import {
  centerOn,
  CLIP_TOP,
  TRACK_HEIGHT,
  CLIP_MARGIN,
  followPlayhead,
  formatTime,
  hitTest,
  MIN_SPAN,
  panBy,
  rulerTicks,
  stepFrame,
  timeToX,
  wheelZoomFactor,
  xToTime,
  zoomAt,
  type View,
} from './timeline'

const DURATION = 100
const WIDTH = 1000
const whole: View = { start: 0, end: DURATION }

describe('time and pixels', () => {
  it('maps a time to a pixel and back across the view', () => {
    const view = { start: 20, end: 30 }
    expect(timeToX(20, view, WIDTH)).toBe(0)
    expect(timeToX(25, view, WIDTH)).toBe(500)
    expect(timeToX(30, view, WIDTH)).toBe(1000)
    expect(xToTime(250, view, WIDTH, DURATION)).toBe(22.5)
  })

  it('never turns a pixel into a time outside the source', () => {
    expect(xToTime(-50, whole, WIDTH, DURATION)).toBe(0)
    expect(xToTime(5000, whole, WIDTH, DURATION)).toBe(DURATION)
    expect(xToTime(-50, { start: 40, end: 50 }, WIDTH, DURATION)).toBe(40 - 0.5)
  })
})

describe('zoom', () => {
  it('keeps the time under the cursor where it is', () => {
    const view = zoomAt({ start: 10, end: 60 }, 35, 0.5, DURATION)
    expect(view.end - view.start).toBe(25)
    // 35 was half way across and still is.
    expect(timeToX(35, view, WIDTH)).toBe(500)
  })

  it('stays inside the source when zooming out', () => {
    expect(zoomAt({ start: 10, end: 60 }, 10, 10, DURATION)).toEqual(whole)
    const view = zoomAt({ start: 80, end: 100 }, 100, 2, DURATION)
    expect(view.end).toBe(DURATION)
    expect(view.end - view.start).toBe(40)
  })

  it('stops at the closest zoom', () => {
    const view = zoomAt({ start: 10, end: 10.4 }, 10.2, 0.01, DURATION)
    expect(view.end - view.start).toBeCloseTo(MIN_SPAN, 9)
  })

  it('a source shorter than the closest zoom is always shown whole', () => {
    expect(zoomAt({ start: 0, end: 0.15 }, 0.1, 0.5, 0.15)).toEqual({ start: 0, end: 0.15 })
  })

  it('the wheel zooms in when it rolls up and out when it rolls down', () => {
    expect(wheelZoomFactor(-100)).toBeLessThan(1)
    expect(wheelZoomFactor(100)).toBeGreaterThan(1)
    expect(wheelZoomFactor(0)).toBe(1)
  })
})

describe('pan', () => {
  it('moves the view without changing its length and stops at the ends', () => {
    expect(panBy({ start: 10, end: 20 }, 5, DURATION)).toEqual({ start: 15, end: 25 })
    expect(panBy({ start: 10, end: 20 }, -50, DURATION)).toEqual({ start: 0, end: 10 })
    expect(panBy({ start: 85, end: 95 }, 50, DURATION)).toEqual({ start: 90, end: 100 })
  })

  it('centres on a time', () => {
    expect(centerOn({ start: 0, end: 10 }, 50, DURATION)).toEqual({ start: 45, end: 55 })
    expect(centerOn({ start: 40, end: 50 }, 1, DURATION)).toEqual({ start: 0, end: 10 })
  })

  it('follows a playhead that leaves the view, and leaves the view alone while it is inside', () => {
    const view = { start: 10, end: 20 }
    expect(followPlayhead(view, 15, DURATION)).toBe(view)
    expect(followPlayhead(view, 20.5, DURATION)).toEqual({ start: 20.5, end: 30.5 })
    expect(followPlayhead(view, 3, DURATION)).toEqual({ start: 3, end: 13 })
    expect(followPlayhead(view, 99, DURATION)).toEqual({ start: 90, end: 100 })
  })
})

describe('hit testing', () => {
  const MID = CLIP_TOP + 10 // a height inside the clips' band
  const view = { start: 0, end: 100 } // 10 px per second
  const clips = [
    { id: 'c1', in: 10, out: 20 },
    { id: 'c2', in: 15, out: 30 },
    { id: 'tiny', in: 50, out: 50.1 },
  ]
  const bookmarks = [{ id: 'b1', at: 18 }]
  const hit = (seconds: number, selected?: string | null) =>
    hitTest(seconds * 10, MID, view, WIDTH, clips, bookmarks, selected)

  it('finds nothing on empty space', () => {
    expect(hit(5)).toEqual({ kind: 'empty' })
    expect(hit(40)).toEqual({ kind: 'empty' })
  })

  it('finds the clip under the pointer, the one drawn last where clips overlap', () => {
    expect(hit(12)).toEqual({ kind: 'clip', id: 'c1' })
    expect(hit(17)).toEqual({ kind: 'clip', id: 'c2' })
    expect(hit(25)).toEqual({ kind: 'clip', id: 'c2' })
  })

  it('prefers the selected clip where clips overlap', () => {
    expect(hit(17, 'c1')).toEqual({ kind: 'clip', id: 'c1' })
    expect(hit(25, 'c1')).toEqual({ kind: 'clip', id: 'c2' })
  })

  it('a bookmark wins over a clip it sits on, and is easy to hit', () => {
    expect(hit(18)).toEqual({ kind: 'bookmark', id: 'b1' })
    expect(hitTest(18 * 10 + 3, MID, view, WIDTH, clips, bookmarks)).toEqual({ kind: 'bookmark', id: 'b1' })
    expect(hitTest(18 * 10 + 9, MID, view, WIDTH, clips, bookmarks)).toEqual({ kind: 'clip', id: 'c2' })
  })

  it('a clip too short to see can still be hit', () => {
    expect(hit(50.05)).toEqual({ kind: 'clip', id: 'tiny' })
    expect(hitTest(503, MID, view, WIDTH, clips, bookmarks)).toEqual({ kind: 'clip', id: 'tiny' })
    expect(hitTest(520, MID, view, WIDTH, clips, bookmarks)).toEqual({ kind: 'empty' })
  })

  it('a clip is hit only inside its own box: the ruler above and the margin below seek', () => {
    expect(hitTest(120, CLIP_TOP - 1, view, WIDTH, clips, bookmarks)).toEqual({ kind: 'empty' })
    expect(hitTest(120, 4, view, WIDTH, clips, bookmarks)).toEqual({ kind: 'empty' })
    expect(hitTest(120, TRACK_HEIGHT - CLIP_MARGIN + 1, view, WIDTH, clips, bookmarks)).toEqual({ kind: 'empty' })
    expect(hitTest(120, CLIP_TOP, view, WIDTH, clips, bookmarks)).toEqual({ kind: 'clip', id: 'c1' })
  })

  it('a bookmark is hit at any height', () => {
    expect(hitTest(180, 4, view, WIDTH, clips, bookmarks)).toEqual({ kind: 'bookmark', id: 'b1' })
  })

  it('follows the zoom: the same pixel is a different time', () => {
    expect(hitTest(105, MID, view, WIDTH, clips, bookmarks)).toEqual({ kind: 'clip', id: 'c1' })
    expect(hitTest(105, MID, { start: 30.5, end: 40.5 }, WIDTH, clips, bookmarks)).toEqual({ kind: 'empty' })
    expect(hitTest(105, MID, { start: 12, end: 14 }, WIDTH, clips, bookmarks)).toEqual({ kind: 'clip', id: 'c1' })
  })
})

describe('frames', () => {
  it('steps to the next and the previous frame', () => {
    const next = stepFrame(1, 30, 1, DURATION)
    expect(Math.floor(next * 30)).toBe(31)
    expect(Math.floor(stepFrame(next, 30, -1, DURATION) * 30)).toBe(30)
    expect(Math.floor(stepFrame(1, 30, -1, DURATION) * 30)).toBe(29)
  })

  it('lands inside the frame, not on the edge where rounding can show its neighbour', () => {
    const t = stepFrame(0, 30, 1, DURATION)
    expect(t).toBeGreaterThan(1 / 30)
    expect(t).toBeLessThan(2 / 30)
  })

  it('stays inside the source', () => {
    expect(stepFrame(0, 30, -1, DURATION)).toBeGreaterThanOrEqual(0)
    expect(stepFrame(DURATION, 30, 1, DURATION)).toBeLessThanOrEqual(DURATION)
  })
})

describe('labels', () => {
  it('writes a time as minutes, seconds and milliseconds', () => {
    expect(formatTime(0)).toBe('0:00.000')
    expect(formatTime(5.5)).toBe('0:05.500')
    expect(formatTime(74.0504)).toBe('1:14.050')
    expect(formatTime(3725.25)).toBe('1:02:05.250')
  })

  it('puts a ruler tick on round times inside the view, fewer when zoomed out', () => {
    const near = rulerTicks({ start: 0, end: 10 }, WIDTH)
    expect(near.every((t) => t.time >= 0 && t.time <= 10)).toBe(true)
    expect(near.map((t) => t.time)).toContain(5)
    const far = rulerTicks({ start: 0, end: 3600 }, WIDTH)
    expect(far.length).toBeLessThan(near.length + 20)
    expect(far.length).toBeGreaterThan(2)
    for (const tick of far) expect(tick.time % 60 === 0).toBe(true)
  })

  it('labels ticks with only the digits they need', () => {
    const ticks = rulerTicks({ start: 0, end: 1 }, WIDTH)
    expect(ticks.find((t) => t.time === 0.5)?.label).toBe('0:00.5')
    expect(rulerTicks({ start: 0, end: 60 }, WIDTH).find((t) => t.time === 10)?.label).toBe('0:10')
  })
})
