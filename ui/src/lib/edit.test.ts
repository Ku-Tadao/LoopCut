import { describe, expect, it } from 'vitest'
import {
  clipPart,
  DRAG_THRESHOLD,
  drawn,
  loopBack,
  movedClip,
  newClip,
  nudged,
  pastThreshold,
  setIn,
  setOut,
} from './edit'
import type { View } from './timeline'

const LENGTH = 10
const WIDTH = 1000
const view: View = { start: 0, end: 10 } // 100 px per second
const clip = { in: 2, out: 4 } // pixels 200 to 400

describe('telling a click from a drag', () => {
  it('is a click until the pointer has moved more than the threshold, in either direction', () => {
    expect(pastThreshold(100, 100)).toBe(false)
    expect(pastThreshold(100, 100 + DRAG_THRESHOLD)).toBe(false)
    expect(pastThreshold(100, 100 + DRAG_THRESHOLD + 1)).toBe(true)
    expect(pastThreshold(100, 100 - DRAG_THRESHOLD - 1)).toBe(true)
  })
})

describe('which part of a clip is under the pointer', () => {
  it('grabs the in point near the left edge, the out point near the right edge, else the body', () => {
    expect(clipPart(200, clip, view, WIDTH)).toBe('in')
    expect(clipPart(203, clip, view, WIDTH)).toBe('in')
    expect(clipPart(300, clip, view, WIDTH)).toBe('body')
    expect(clipPart(397, clip, view, WIDTH)).toBe('out')
    expect(clipPart(400, clip, view, WIDTH)).toBe('out')
  })

  it('keeps some body on a clip too narrow for two full handles', () => {
    const narrow = { in: 2, out: 2.15 } // 15 px wide: handles take a third each
    expect(clipPart(201, narrow, view, WIDTH)).toBe('in')
    expect(clipPart(207, narrow, view, WIDTH)).toBe('body')
    expect(clipPart(214, narrow, view, WIDTH)).toBe('out')
  })
})

describe('setting an in or out point', () => {
  it('keeps the in point inside the source and a minimum clip length before the out point', () => {
    expect(setIn(clip, 1, LENGTH)).toBe(1)
    expect(setIn(clip, -3, LENGTH)).toBe(0)
    expect(setIn(clip, 3.95, LENGTH)).toBe(3.9)
    expect(setIn(clip, 9, LENGTH)).toBe(3.9)
  })

  it('keeps the out point inside the source and a minimum clip length after the in point', () => {
    expect(setOut(clip, 5, LENGTH)).toBe(5)
    expect(setOut(clip, 99, LENGTH)).toBe(10)
    expect(setOut(clip, 2.05, LENGTH)).toBe(2.1)
    expect(setOut(clip, 0, LENGTH)).toBe(2.1)
  })

  it('rounds to the millisecond, as the project does', () => {
    expect(setIn({ in: 0, out: 1 }, 0.30000000000000004, LENGTH)).toBe(0.3)
    expect(setOut({ in: 0, out: 1 }, 0.7000000001, LENGTH)).toBe(0.7)
  })
})

describe('nudging', () => {
  it('moves the chosen point by the step and stops at the limits', () => {
    expect(nudged(clip, 'in', -0.5, LENGTH)).toBe(1.5)
    expect(nudged(clip, 'in', 0.1, LENGTH)).toBe(2.1)
    expect(nudged(clip, 'out', 0.5, LENGTH)).toBe(4.5)
    expect(nudged(clip, 'out', -0.1, LENGTH)).toBe(3.9)
    expect(nudged({ in: 0.2, out: 3 }, 'in', -0.5, LENGTH)).toBe(0)
    expect(nudged({ in: 9.7, out: 9.9 }, 'out', 0.5, LENGTH)).toBe(10)
    expect(nudged({ in: 1, out: 1.2 }, 'in', 0.5, LENGTH)).toBe(1.1)
    expect(nudged({ in: 1, out: 1.2 }, 'out', -0.5, LENGTH)).toBe(1.1)
  })

  it('does not drift in floating point over repeated nudges', () => {
    let range = { in: 1, out: 5 }
    for (let n = 0; n < 7; n++) range = { ...range, in: nudged(range, 'in', 0.1, LENGTH) }
    expect(range.in).toBe(1.7)
  })
})

describe('moving a whole clip', () => {
  it('keeps its length', () => {
    expect(movedClip(clip, 1.5, LENGTH)).toEqual({ in: 3.5, out: 5.5 })
    expect(movedClip(clip, -1, LENGTH)).toEqual({ in: 1, out: 3 })
  })

  it('stops against the ends of the source instead of shortening', () => {
    expect(movedClip(clip, -5, LENGTH)).toEqual({ in: 0, out: 2 })
    expect(movedClip(clip, 50, LENGTH)).toEqual({ in: 8, out: 10 })
  })
})

describe('drawing a clip', () => {
  it('runs from where the drag began to where it is, either way round', () => {
    expect(drawn(3, 6, LENGTH)).toEqual({ in: 3, out: 6 })
    expect(drawn(6, 3, LENGTH)).toEqual({ in: 3, out: 6 })
  })

  it('is never shorter than a clip may be, growing in the direction of the drag', () => {
    expect(drawn(3, 3.01, LENGTH)).toEqual({ in: 3, out: 3.1 })
    expect(drawn(3, 2.99, LENGTH)).toEqual({ in: 2.9, out: 3 })
  })

  it('stays inside the source when that growing would leave it', () => {
    expect(drawn(9.99, 10, LENGTH)).toEqual({ in: 9.9, out: 10 })
    expect(drawn(0.01, 0, LENGTH)).toEqual({ in: 0, out: 0.1 })
  })
})

describe('a new clip at the playhead', () => {
  it('is one second long from the playhead', () => {
    expect(newClip(3, LENGTH)).toEqual({ in: 3, out: 4 })
  })

  it('is cut short by the end of the source, and moved back to keep the minimum length', () => {
    expect(newClip(9.5, LENGTH)).toEqual({ in: 9.5, out: 10 })
    expect(newClip(9.98, LENGTH)).toEqual({ in: 9.9, out: 10 })
    expect(newClip(10, LENGTH)).toEqual({ in: 9.9, out: 10 })
  })
})

describe('looping the selected clip', () => {
  it('goes back to the in point once the playhead reaches the out point', () => {
    expect(loopBack(3.99, clip)).toBeNull()
    expect(loopBack(4, clip)).toBe(2)
    expect(loopBack(4.2, clip)).toBe(2)
  })

  it('leaves a playhead before the clip alone', () => {
    expect(loopBack(1, clip)).toBeNull()
  })
})
