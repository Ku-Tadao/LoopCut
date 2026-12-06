// The export that runs, as the window shows it: how far it has got, and how it ended.

import {
  cancelExport,
  exportClips,
  onExportProgress,
  revealFile,
  type ExportProgress,
  type ExportResult,
} from './api'
import { app, settled } from './state.svelte'

export const exporting = $state({
  running: false,
  progress: null as ExportProgress | null,
  /** How the last export ended, until the next one starts. */
  result: null as ExportResult | null,
  /** The project that result belongs to. */
  resultOf: null as string | null,
})

/** The last export's result, as long as its project is still the one open. */
export const shownResult = () => (exporting.resultOf === app.opened?.path ? exporting.result : null)

/** Follows the progress the backend tells. Returns how to stop. */
export const followExport = () => onExportProgress(takeProgress)

/** Only an export that runs has progress: a late event must not bring back a bar that is done. */
export function takeProgress(progress: ExportProgress) {
  if (exporting.running) exporting.progress = progress
}

/** Exports one clip, or every clip whose export is on (`clipId` null). One export at a time. */
export async function startExport(clipId: string | null) {
  if (exporting.running || !app.opened) return
  exporting.running = true
  exporting.progress = null
  exporting.result = null
  try {
    // An edit just made is in the file before the export reads it.
    await settled()
    const path = app.opened.path
    exporting.result = await exportClips(path, clipId)
    exporting.resultOf = path
  } catch (why) {
    app.problem = String(why)
  } finally {
    exporting.running = false
    exporting.progress = null
  }
}

/** What Ctrl/Cmd+E does: the selected clip if one is selected, else all. */
export const exportSelectedOrAll = () => startExport(app.selection?.kind === 'clip' ? app.selection.id : null)

export const cancel = () => cancelExport()

/** Shows the first file of the last export in its folder, which holds the rest. */
export async function openFolder() {
  const file = shownResult()?.exported[0]?.file
  if (!file) return
  try {
    await revealFile(file)
  } catch (why) {
    app.problem = `Could not open the folder: ${why}`
  }
}
