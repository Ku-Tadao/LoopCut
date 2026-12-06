import { beforeEach, describe, expect, it, vi } from 'vitest'

vi.mock('@tauri-apps/api/core', () => ({ convertFileSrc: (path: string) => `asset:${path}` }))
vi.mock('./api', () => ({ makePreview: vi.fn(), discardPreview: vi.fn() }))

import { discardPreview, makePreview } from './api'
import { cannotPlay, forgetPreview, preview } from './preview.svelte'
import { app } from './state.svelte'

/** A request to the backend that the test finishes when it likes. */
function pending() {
  let done!: (copy: string) => void
  let failed!: (why: string) => void
  const promise = new Promise<string>((resolve, reject) => ((done = resolve), (failed = reject)))
  return { promise, done, failed }
}

/** What Player.svelte does when another source is opened. */
function open(sourcePath: string) {
  app.opened = { sourcePath } as typeof app.opened
  forgetPreview()
}

const flush = () => new Promise((resolve) => setTimeout(resolve))

beforeEach(() => {
  vi.mocked(makePreview).mockReset()
  vi.mocked(discardPreview).mockReset()
  app.problem = null
  open('none')
})

describe('the preview copy', () => {
  it('is played once it is made', async () => {
    vi.mocked(makePreview).mockResolvedValue('C:/tmp/a.mp4')
    open('a.avi')
    await cannotPlay()
    expect(preview.url).toBe('asset:C:/tmp/a.mp4')
    expect(preview.preparingFor).toBeNull()
  })

  it('is asked for again for a second source whose copy is still being made when it fails', async () => {
    const first = pending()
    const second = pending()
    vi.mocked(makePreview).mockReturnValueOnce(first.promise).mockReturnValueOnce(second.promise)
    open('a.mov')
    const forA = cannotPlay()
    expect(preview.preparingFor).toBe('a.mov')

    open('b.avi')
    const forB = cannotPlay()
    expect(makePreview).toHaveBeenLastCalledWith('b.avi')
    expect(preview.preparingFor).toBe('b.avi')

    // The backend gives up on the first copy: that is no news about the second source.
    first.failed('preview cancelled')
    await forA
    expect(app.problem).toBeNull()
    expect(preview.preparingFor).toBe('b.avi')

    second.done('C:/tmp/b.mp4')
    await forB
    expect(preview.url).toBe('asset:C:/tmp/b.mp4')
    expect(preview.preparingFor).toBeNull()
    expect(app.problem).toBeNull()
  })

  it('is not shown as being prepared for a source that plays, and its making is stopped', async () => {
    const first = pending()
    vi.mocked(makePreview).mockReturnValue(first.promise)
    open('a.mov')
    const forA = cannotPlay()
    expect(preview.preparingFor).toBe('a.mov')

    open('c.mp4') // plays fine: no error, no request
    expect(preview.preparingFor).toBeNull()
    expect(discardPreview).toHaveBeenCalled()

    // A copy that arrives for the source before is thrown away, not played.
    first.done('C:/tmp/a.mp4')
    await forA
    expect(preview.url).toBeNull()
    expect(preview.preparingFor).toBeNull()
  })

  it('is not asked for twice while it is being made', async () => {
    vi.mocked(makePreview).mockReturnValue(pending().promise)
    open('a.mov')
    void cannotPlay()
    await flush()
    await cannotPlay()
    expect(makePreview).toHaveBeenCalledTimes(1)
  })

  it('failing is reported for the open source only', async () => {
    const first = pending()
    vi.mocked(makePreview).mockReturnValue(first.promise)
    open('a.mov')
    const forA = cannotPlay()
    open('c.mp4')
    first.failed('ffmpeg failed')
    await forA
    expect(app.problem).toBeNull()

    vi.mocked(makePreview).mockRejectedValue('ffmpeg failed')
    open('d.avi')
    await cannotPlay()
    expect(app.problem).toContain('ffmpeg failed')
  })
})
