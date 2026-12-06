import { beforeEach, describe, expect, it, vi } from 'vitest'

vi.mock('@tauri-apps/api/core', () => ({ convertFileSrc: (path: string) => path }))
vi.mock('./api', () => ({
  openSource: vi.fn(),
  onProjectChanged: vi.fn(),
  pickSource: vi.fn(),
  setSettings: vi.fn(),
  exportClips: vi.fn(),
  cancelExport: vi.fn(),
  onExportProgress: vi.fn(),
  revealFile: vi.fn(),
}))

import * as api from './api'
import { cancel, exporting, exportSelectedOrAll, openFolder, shownResult, startExport, takeProgress } from './export.svelte'
import { progressText } from './exporting'
import { app, open, select } from './state.svelte'

const opened = {
  path: 'a.mp4.loopcut.json',
  sourcePath: 'a.mp4',
  project: {
    version: 1,
    source: 'a.mp4',
    settings: {} as never,
    clips: [{ id: 'c1', name: 'clip 1', in: 1, out: 2, export: true }],
    bookmarks: [],
  },
  facts: { length: 10, width: 1, height: 1, fps: 30, hasAudio: false },
}
const done = (over = {}) => ({ exported: [{ clip: 'c1', file: 'C:\\v\\a-clip 1.gif', bytes: 1000, attempts: 1 }], error: null, cancelled: false, ...over })
const progress = { clipId: 'c1', name: 'clip 1', index: 1, total: 1, percent: 30, attempt: 1 }

beforeEach(async () => {
  vi.mocked(api.openSource).mockResolvedValue(opened)
  vi.mocked(api.exportClips).mockReset()
  vi.mocked(api.cancelExport).mockReset()
  vi.mocked(api.revealFile).mockReset()
  app.opened = null
  await open('a.mp4')
  app.problem = null
  select(null)
  exporting.running = false
  exporting.progress = null
  exporting.result = null
  exporting.resultOf = null
})

describe('exporting', () => {
  it('exports every clip when nothing is selected and the selected clip when one is', async () => {
    vi.mocked(api.exportClips).mockResolvedValue(done())
    await exportSelectedOrAll()
    select({ kind: 'clip', id: 'c1' })
    await exportSelectedOrAll()
    select({ kind: 'bookmark', id: 'b1' })
    await exportSelectedOrAll()
    expect(vi.mocked(api.exportClips).mock.calls.map(([, clip]) => clip)).toEqual([null, 'c1', null])
  })

  it('keeps the result, and is not running when it is done', async () => {
    vi.mocked(api.exportClips).mockResolvedValue(done())
    await startExport(null)
    expect(exporting.running).toBe(false)
    expect(exporting.result?.exported[0].file).toBe('C:\\v\\a-clip 1.gif')
  })

  it('runs one at a time: a second start while one runs is ignored', async () => {
    let finish!: (result: ReturnType<typeof done>) => void
    vi.mocked(api.exportClips).mockReturnValueOnce(new Promise((resolve) => (finish = resolve)))
    const first = startExport(null)
    expect(exporting.running).toBe(true)
    await startExport('c1')
    await vi.waitFor(() => expect(api.exportClips).toHaveBeenCalledTimes(1))
    finish(done())
    await first
    expect(exporting.running).toBe(false)
  })

  it('shows the core message of a failure along with the files finished before it', async () => {
    vi.mocked(api.exportClips).mockResolvedValue(done({ error: 'clip c2 "x": cannot fit the 1 MB size target' }))
    await startExport(null)
    expect(exporting.result?.error).toContain('cannot fit the 1 MB size target')
    expect(exporting.result?.exported).toHaveLength(1)
  })

  it('says why when an export could not even start', async () => {
    vi.mocked(api.exportClips).mockRejectedValue('an export is already running')
    await startExport(null)
    expect(app.problem).toBe('an export is already running')
    expect(exporting.running).toBe(false)
  })

  it('takes progress only while it runs, so a late event does not bring back a finished bar', async () => {
    takeProgress(progress)
    expect(exporting.progress).toBeNull()
    let finish!: (result: ReturnType<typeof done>) => void
    vi.mocked(api.exportClips).mockReturnValueOnce(new Promise((resolve) => (finish = resolve)))
    const run = startExport(null)
    takeProgress(progress)
    expect(exporting.progress?.percent).toBe(30)
    finish(done())
    await run
    expect(exporting.progress).toBeNull()
    takeProgress(progress)
    expect(exporting.progress).toBeNull()
  })

  it('clears the last result when a new export starts', async () => {
    exporting.result = done()
    vi.mocked(api.exportClips).mockReturnValueOnce(new Promise(() => {}))
    void startExport(null)
    expect(exporting.result).toBeNull()
  })

  it('cancels through the backend', async () => {
    await cancel()
    expect(api.cancelExport).toHaveBeenCalled()
  })

  it('shows the result only while its project is the one open', async () => {
    vi.mocked(api.exportClips).mockResolvedValue(done())
    await startExport(null)
    expect(shownResult()?.exported).toHaveLength(1)
    vi.mocked(api.openSource).mockResolvedValue({ ...opened, path: 'other.mp4.loopcut.json' })
    await open('other.mp4')
    expect(shownResult()).toBeNull()
    await openFolder()
    expect(api.revealFile).not.toHaveBeenCalled()
  })

  it('says a clip is being prepared until there is a percentage', () => {
    expect(progressText({ ...progress, percent: 0 })).toBe('Clip 1 of 1, clip 1: preparing…')
    expect(progressText(progress)).toBe('Clip 1 of 1, clip 1: 30%')
  })

  it('shows the first exported file in its folder, and reports a refusal', async () => {
    vi.mocked(api.exportClips).mockResolvedValue(done())
    await startExport(null)
    await openFolder()
    expect(api.revealFile).toHaveBeenCalledWith('C:\\v\\a-clip 1.gif')
    vi.mocked(api.revealFile).mockRejectedValue('no such file')
    await openFolder()
    expect(app.problem).toContain('no such file')
  })
})
