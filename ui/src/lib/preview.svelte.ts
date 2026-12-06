// The preview copy: when the window cannot decode the source, the backend makes a small copy it
// can, and the player plays that instead. Times on it are source times, so nothing else changes.

import { convertFileSrc } from '@tauri-apps/api/core'
import { discardPreview, makePreview } from './api'
import { app } from './state.svelte'

export const preview = $state({
  /** Address of the copy being played, once there is one. */
  url: null as string | null,
  /** A copy is being made. */
  preparing: false,
})

/** The source a copy was asked for, so that a source gets one try. */
let askedFor: string | null = null

/** The picture cannot be shown: make a preview copy, or say so if that has been tried already. */
export async function cannotPlay() {
  const sourcePath = app.opened?.sourcePath
  if (!sourcePath || preview.preparing) return
  if (askedFor === sourcePath) {
    app.problem = 'The window cannot play this video even as a preview copy, so there is no picture. Its project can still be read.'
    return
  }
  askedFor = sourcePath
  preview.preparing = true
  try {
    const copy = await makePreview(sourcePath)
    if (app.opened?.sourcePath === sourcePath) preview.url = convertFileSrc(copy)
    else void discardPreview() // another source was opened meanwhile
  } catch (why) {
    app.problem = `Could not prepare a preview of this video: ${why}`
  } finally {
    preview.preparing = false
  }
}

/** Another source is open: its copy is no longer needed. */
export function forgetPreview() {
  askedFor = null
  if (preview.url) void discardPreview()
  preview.url = null
}
