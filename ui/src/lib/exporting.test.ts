import { describe, expect, it } from 'vitest'
import { baseName, megabytes, progressText } from './exporting'

describe('showing an export', () => {
  it('names a file without its folder, on either kind of path', () => {
    expect(baseName('C:\\Videos\\demo-intro.gif')).toBe('demo-intro.gif')
    expect(baseName('/Users/me/demo-intro.gif')).toBe('demo-intro.gif')
    expect(baseName('demo.gif')).toBe('demo.gif')
  })

  it('writes a size in megabytes of 1,000,000 bytes, as the size target counts them', () => {
    expect(megabytes(1_234_567)).toBe('1.23 MB')
    expect(megabytes(0)).toBe('0.00 MB')
  })

  it('says which clip is encoding and how far', () => {
    const progress = { clipId: 'c2', name: 'intro', index: 2, total: 3, percent: 40, attempt: 1 }
    expect(progressText(progress)).toBe('Clip 2 of 3, intro: 40%')
  })

  it('says when a clip is being encoded again to fit the size target', () => {
    const progress = { clipId: 'c1', name: 'intro', index: 1, total: 1, percent: 5, attempt: 3 }
    expect(progressText(progress)).toBe('Clip 1 of 1, intro: 5% (attempt 3, over the size target before)')
  })
})
