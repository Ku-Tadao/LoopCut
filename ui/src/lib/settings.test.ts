import { describe, expect, it } from 'vitest'
import type { Clip, ExportSettings, Project } from './api'
import { effective, isOverridden, patchFor, resetFor } from './settings'

const base: ExportSettings = { format: 'gif', width: 480, fps: 15, sizeTargetMb: 10, audio: false, crop: null }
const clip = (settings?: Clip['settings']): Clip => ({ id: 'c1', name: 'c', in: 0, out: 1, export: true, settings })
const project = (clips: Clip[] = []): Project => ({ version: 1, source: 'a.mp4', settings: base, clips, bookmarks: [] })

describe('the settings a clip exports with', () => {
  it('are the project settings when nothing is selected or the clip sets none', () => {
    expect(effective(project(), undefined)).toEqual(base)
    expect(effective(project(), clip())).toEqual(base)
  })

  it('take the clip own values over the project ones, field by field', () => {
    const own = clip({ format: 'webp', width: 320 })
    expect(effective(project(), own)).toEqual({ ...base, format: 'webp', width: 320 })
  })

  it('treat a clip null as a choice: no size target and no crop for this clip', () => {
    const crop = { x: 0.1, y: 0.1, w: 0.5, h: 0.5 }
    const p = { ...project(), settings: { ...base, sizeTargetMb: 5, crop } }
    const own = clip({ sizeTargetMb: null, crop: null })
    expect(effective(p, own)).toMatchObject({ sizeTargetMb: null, crop: null })
    expect(effective(p, clip())).toMatchObject({ sizeTargetMb: 5, crop })
  })
})

describe('which settings a clip overrides', () => {
  it('counts a field present in the clip, even a null one, and nothing else', () => {
    const own = clip({ fps: 10, crop: null })
    expect(isOverridden(own, 'fps')).toBe(true)
    expect(isOverridden(own, 'crop')).toBe(true)
    expect(isOverridden(own, 'width')).toBe(false)
    expect(isOverridden(undefined, 'fps')).toBe(false)
    expect(isOverridden(clip(), 'fps')).toBe(false)
  })
})

describe('the change the backend is asked for', () => {
  it('sets a value as it is', () => {
    expect(patchFor('width', 320)).toEqual({ width: 320 })
    expect(patchFor('format', 'mp4')).toEqual({ format: 'mp4' })
    expect(patchFor('audio', true)).toEqual({ audio: true })
    expect(patchFor('sizeTargetMb', 2.5)).toEqual({ sizeTargetMb: 2.5 })
    const crop = { x: 0, y: 0, w: 0.5, h: 0.5 }
    expect(patchFor('crop', crop)).toEqual({ crop })
  })

  it('clears the size target and the crop with a switch of their own', () => {
    expect(patchFor('sizeTargetMb', null)).toEqual({ noSizeTarget: true })
    expect(patchFor('crop', null)).toEqual({ noCrop: true })
  })

  it('resets a field under the name the core knows it by', () => {
    expect(resetFor('sizeTargetMb')).toEqual({ reset: ['size-target'] })
    expect(resetFor('fps')).toEqual({ reset: ['fps'] })
  })
})
