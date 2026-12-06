// The preview copy: when the window cannot decode the source, the backend makes a small copy it
// can, and the player plays that instead. Times on it are source times, so nothing else changes.

import { convertFileSrc } from '@tauri-apps/api/core'
import { discardPreview, makePreview } from './api'
import { app } from './state.svelte'

export const preview = $state({
  /** Address of the copy being played, once there is one. */
  url: null as string | null,
  /** The source a copy is being made for. */
  preparingFor: null as string | null,
})

/** The source a copy was asked for, so that a source gets one try. */
let askedFor: string | null = null

/** Counts the sources opened, so that an answer for an earlier one is told apart. */
let generation = 0

/** The picture cannot be shown: make a preview copy, or say so if that has been tried already. */
export async function cannotPlay() {
  const sourcePath = app.opened?.sourcePath
  if (!sourcePath || preview.preparingFor === sourcePath) return
  if (askedFor === sourcePath) {
    app.problem = 'The window cannot play this video even as a preview copy, so there is no picture. Its project can still be read.'
    return
  }
  askedFor = sourcePath
  preview.preparingFor = sourcePath
  const mine = generation
  try {
    const copy = await makePreview(sourcePath)
    // After another source was opened the backend has already dropped this copy.
    if (mine === generation) preview.url = convertFileSrc(copy)
  } catch (why) {
    if (mine === generation) app.problem = `Could not prepare a preview of this video: ${why}`
  } finally {
    if (mine === generation) preview.preparingFor = null
  }
}

/** Another source is open: its copy, made or being made, is no longer needed. */
export function forgetPreview() {
  generation++
  askedFor = null
  if (preview.url || preview.preparingFor) void discardPreview()
  preview.url = null
  preview.preparingFor = null
}
