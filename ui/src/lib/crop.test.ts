import { describe, expect, it } from 'vitest'
import { cropFromDrag, pictureRect, toFraction } from './crop'

describe('where the picture sits in the stage', () => {
  it('centres a tall picture with bars left and right', () => {
    // A 360x640 phone recording in an 800x400 stage fills the height: 225 px wide.
    const rect = pictureRect({ w: 800, h: 400 }, { w: 360, h: 640 })
    expect(rect).toEqual({ x: 287.5, y: 0, w: 225, h: 400 })
  })

  it('centres a wide picture with bars above and below', () => {
    const rect = pictureRect({ w: 400, h: 400 }, { w: 1280, h: 720 })
    expect(rect).toEqual({ x: 0, y: 87.5, w: 400, h: 225 })
  })

  it('a stage or a picture with no size has no picture', () => {
    expect(pictureRect({ w: 0, h: 400 }, { w: 360, h: 640 })).toEqual({ x: 0, y: 0, w: 0, h: 0 })
    expect(pictureRect({ w: 800, h: 400 }, { w: 0, h: 0 })).toEqual({ x: 0, y: 0, w: 0, h: 0 })
  })

  it('is the same picture whether the source or its smaller preview copy is playing', () => {
    const stage = { w: 900, h: 500 }
    const source = pictureRect(stage, { w: 1080, h: 1920 })
    const copy = pictureRect(stage, { w: 270, h: 480 })
    expect(copy.x).toBeCloseTo(source.x)
    expect(copy.w).toBeCloseTo(source.w)
    expect(copy.h).toBeCloseTo(source.h)
  })
})

describe('a pointer as a fraction of the picture', () => {
  const rect = { x: 287.5, y: 0, w: 225, h: 400 }

  it('maps the corners and the middle', () => {
    expect(toFraction({ x: 287.5, y: 0 }, rect)).toEqual({ x: 0, y: 0 })
    expect(toFraction({ x: 512.5, y: 400 }, rect)).toEqual({ x: 1, y: 1 })
    expect(toFraction({ x: 400, y: 200 }, rect)).toEqual({ x: 0.5, y: 0.5 })
  })

  it('keeps a pointer over the bars or outside the stage on the picture edge', () => {
    expect(toFraction({ x: 10, y: -30 }, rect)).toEqual({ x: 0, y: 0 })
    expect(toFraction({ x: 790, y: 999 }, rect)).toEqual({ x: 1, y: 1 })
  })

  it('has no fraction of a picture that is not there', () => {
    expect(toFraction({ x: 5, y: 5 }, { x: 0, y: 0, w: 0, h: 0 })).toEqual({ x: 0, y: 0 })
  })
})

describe('the crop a drag makes', () => {
  it('is the rectangle between the two points, whichever way it is dragged', () => {
    const down = cropFromDrag({ x: 0.1, y: 0.2 }, { x: 0.9, y: 0.6 })
    expect(down).toEqual({ x: 0.1, y: 0.2, w: 0.8, h: 0.4 })
    expect(cropFromDrag({ x: 0.9, y: 0.6 }, { x: 0.1, y: 0.2 })).toEqual(down)
  })

  it('stays inside the picture with no rounding spill', () => {
    const crop = cropFromDrag({ x: 1 / 3, y: 0.1 }, { x: 1, y: 2 / 3 })!
    expect(crop.x + crop.w).toBeLessThanOrEqual(1)
    expect(crop.y + crop.h).toBeLessThanOrEqual(1)
    expect(crop).toEqual({ x: 0.3333, y: 0.1, w: 0.6667, h: 0.5667 })
  })

  it('is nothing for a click or a sliver, so a stray click never crops', () => {
    expect(cropFromDrag({ x: 0.5, y: 0.5 }, { x: 0.5, y: 0.5 })).toBeNull()
    expect(cropFromDrag({ x: 0.2, y: 0.2 }, { x: 0.21, y: 0.9 })).toBeNull()
    expect(cropFromDrag({ x: 0.2, y: 0.2 }, { x: 0.9, y: 0.21 })).toBeNull()
  })

  it('may be the whole picture', () => {
    expect(cropFromDrag({ x: 0, y: 0 }, { x: 1, y: 1 })).toEqual({ x: 0, y: 0, w: 1, h: 1 })
  })
})
