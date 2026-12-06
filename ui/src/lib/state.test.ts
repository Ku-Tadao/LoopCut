import { beforeEach, describe, expect, it, vi } from 'vitest'

vi.mock('@tauri-apps/api/core', () => ({ convertFileSrc: (path: string) => path }))
vi.mock('./api', () => ({
  openSource: vi.fn(),
  restoreProject: vi.fn(),
  addBookmark: vi.fn(),
  setSettings: vi.fn(),
  onProjectChanged: vi.fn(),
  pickSource: vi.fn(),
}))

import * as api from './api'
import {
  addBookmarkAtPlayhead,
  app,
  changeSettings,
  crop,
  escape,
  loopSelected,
  onPause,
  open,
  player,
  redo,
  select,
  setCrop,
  toggleCropMode,
  undo,
} from './state.svelte'

const project = (marks: number) => ({
  version: 1,
  source: 'a.mp4',
  settings: {} as never,
  clips: [{ id: 'c1', name: 'clip 1', in: 6, out: 10, export: true }],
  bookmarks: Array.from({ length: marks }, (_, n) => ({ id: `b${n}`, name: `b${n}`, at: n })),
})
const opened = (marks: number) => ({
  path: 'a.mp4.loopcut.json',
  sourcePath: 'a.mp4',
  project: project(marks),
  facts: { length: 10, width: 1, height: 1, fps: 30, hasAudio: false },
})
const video = (over: Partial<HTMLVideoElement>) => {
  const fake = { currentTime: 0, paused: true, ended: false, play: vi.fn(() => Promise.resolve()), pause: vi.fn(), ...over }
  player.video = fake as unknown as HTMLVideoElement
  return fake
}

beforeEach(async () => {
  vi.mocked(api.openSource).mockResolvedValue(opened(0))
  app.opened = null
  await open('a.mp4')
  select({ kind: 'clip', id: 'c1' })
  player.playing = false
})

describe('looping the selected clip', () => {
  it('does not start playback when a paused video was seeked to the very end', () => {
    const v = video({ currentTime: 10, paused: true, ended: true })
    loopSelected()
    expect(v.play).not.toHaveBeenCalled()
    expect(v.currentTime).toBe(10)
  })

  it('sends a playing video back to the in point at the out point', () => {
    player.playing = true
    const v = video({ currentTime: 10, paused: false })
    loopSelected()
    expect(v.currentTime).toBe(6)
  })

  it('loops a clip that ends where the source ends: playing ran off the end', () => {
    player.playing = true
    const v = video({ currentTime: 10, paused: true, ended: true }) // the browser has paused it at the end
    onPause()
    expect(v.currentTime).toBe(6)
    expect(v.play).toHaveBeenCalled()
    expect(player.playing).toBe(false) // until the video's own play event says otherwise
  })

  it('a pause at the end that the user caused while nothing played starts nothing', () => {
    const v = video({ currentTime: 10, paused: true, ended: true })
    onPause()
    expect(v.play).not.toHaveBeenCalled()
  })
})

describe('undo and redo', () => {
  /** Edits the window made: the project with n bookmarks, for n = 1..count, ending with the first state undone-to. */
  async function editedTimes(count: number) {
    for (let n = 1; n <= count; n++) {
      vi.mocked(api.addBookmark).mockResolvedValueOnce({ ...opened(n), id: `b${n - 1}` })
      await addBookmarkAtPlayhead()
    }
  }
  const restored = () => vi.mocked(api.restoreProject).mock.calls.map(([, p]) => p.bookmarks.length)

  beforeEach(() => {
    vi.mocked(api.restoreProject).mockReset()
    vi.mocked(api.addBookmark).mockReset()
  })

  it('runs one at a time, so a second undo waits for the first one to be written', async () => {
    await editedTimes(4)
    let finish!: () => void
    vi.mocked(api.restoreProject).mockImplementationOnce(
      (_, p) => new Promise((done) => (finish = () => done({ ...opened(p.bookmarks.length) }))),
    )
    vi.mocked(api.restoreProject).mockImplementation(async (_, p) => opened(p.bookmarks.length))
    const first = undo()
    const second = undo()
    await Promise.resolve()
    expect(restored()).toEqual([3]) // the second has not started
    finish()
    await Promise.all([first, second])
    expect(restored()).toEqual([3, 2])
  })

  it('keeps the history in step with the file when two undos are pressed at once', async () => {
    await editedTimes(4)
    vi.mocked(api.restoreProject).mockImplementation(async (_, p) => opened(p.bookmarks.length))
    await Promise.all([undo(), undo()])
    await undo()
    expect(restored()).toEqual([3, 2, 1])
    await redo()
    expect(restored()).toEqual([3, 2, 1, 2])
  })
})

describe('drawing a crop', () => {
  const box = { x: 0.1, y: 0.2, w: 0.5, h: 0.4 }
  beforeEach(() => {
    vi.mocked(api.setSettings).mockReset()
    vi.mocked(api.setSettings).mockResolvedValue(opened(0))
    crop.drawing = false
  })

  it('sets the crop of the selected clip', async () => {
    await setCrop(box)
    expect(api.setSettings).toHaveBeenCalledWith('a.mp4.loopcut.json', 'c1', { crop: box })
  })

  it('sets the crop of the project when nothing is selected, or only a bookmark is', async () => {
    select(null)
    await setCrop(box)
    select({ kind: 'bookmark', id: 'b0' })
    await setCrop(null)
    expect(vi.mocked(api.setSettings).mock.calls.map(([, clip, change]) => [clip, change])).toEqual([
      [null, { crop: box }],
      [null, { noCrop: true }],
    ])
  })

  it('goes through the same queue as other edits, so undo can take it back', async () => {
    await changeSettings('c1', { fps: 10 })
    expect(api.setSettings).toHaveBeenCalledWith('a.mp4.loopcut.json', 'c1', { fps: 10 })
  })

  it('is asked for with C, which Escape takes back before it deselects anything', () => {
    toggleCropMode()
    expect(crop.drawing).toBe(true)
    escape()
    expect(crop.drawing).toBe(false)
    expect(app.selection).toEqual({ kind: 'clip', id: 'c1' })
    escape()
    expect(app.selection).toBeNull()
  })

  it('Escape in the middle of a drag drops the drag, so letting go draws nothing', () => {
    toggleCropMode()
    crop.drag = { from: { x: 0.2, y: 0.2 }, to: { x: 0.5, y: 0.6 }, bounds: { left: 0, top: 0 } }
    escape()
    expect(crop.drag).toBeNull()
  })
})
