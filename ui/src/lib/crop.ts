// The maths of drawing a crop on the picture, with no DOM and no framework. A crop is kept as
// fractions of the upright picture (see the project file), so what the pointer means has to be
// worked out from where the picture really is: the video is letterboxed inside the stage, and the
// preview copy, being smaller, is letterboxed the same way.

import type { Crop } from './api'

export interface Size {
  w: number
  h: number
}

export interface Point {
  x: number
  y: number
}

export interface Rect extends Point, Size {}

/** The smallest side (as a fraction of the picture) a dragged crop may have; less is a stray click. */
export const MIN_CROP = 0.02

const clamp01 = (value: number) => Math.max(0, Math.min(1, value))
const round4 = (value: number) => Math.round(value * 10000) / 10000

/** Where a `picture` is drawn inside a `stage` of the same shape rules as `object-fit: contain`. */
export function pictureRect(stage: Size, picture: Size): Rect {
  if (stage.w <= 0 || stage.h <= 0 || picture.w <= 0 || picture.h <= 0) return { x: 0, y: 0, w: 0, h: 0 }
  const scale = Math.min(stage.w / picture.w, stage.h / picture.h)
  const w = picture.w * scale
  const h = picture.h * scale
  return { x: (stage.w - w) / 2, y: (stage.h - h) / 2, w, h }
}

/** A point in the stage as fractions of the picture drawn at `rect`; outside it, the nearest edge. */
export function toFraction(point: Point, rect: Rect): Point {
  if (rect.w <= 0 || rect.h <= 0) return { x: 0, y: 0 }
  return { x: clamp01((point.x - rect.x) / rect.w), y: clamp01((point.y - rect.y) / rect.h) }
}

/** The crop a drag from `a` to `b` (fractions of the picture) draws, or null if it is too small to be meant. */
export function cropFromDrag(a: Point, b: Point): Crop | null {
  const [x0, x1] = [round4(Math.min(a.x, b.x)), round4(Math.max(a.x, b.x))]
  const [y0, y1] = [round4(Math.min(a.y, b.y)), round4(Math.max(a.y, b.y))]
  if (x1 - x0 < MIN_CROP || y1 - y0 < MIN_CROP) return null
  return { x: x0, y: y0, w: round4(x1 - x0), h: round4(y1 - y0) }
}
