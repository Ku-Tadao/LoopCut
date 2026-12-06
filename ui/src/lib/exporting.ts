// Words for an export, with no DOM and no framework.

import type { ExportProgress } from './api'

/** The file name at the end of a path of either kind. */
export const baseName = (path: string) => path.split(/[\\/]/).pop() ?? path

/** A size the way the size target counts it: a megabyte is 1,000,000 bytes. */
export const megabytes = (bytes: number) => `${(bytes / 1_000_000).toFixed(2)} MB`

export function progressText(p: ExportProgress): string {
  const text = `Clip ${p.index} of ${p.total}, ${p.name}: ${p.percent ? `${p.percent}%` : 'preparing…'}`
  return p.attempt > 1 ? `${text} (attempt ${p.attempt}, over the size target before)` : text
}
