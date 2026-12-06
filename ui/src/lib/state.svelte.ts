// The one place the window's state lives. The project comes from the backend (the file is the
// truth, the window keeps no copy of its own edits); selection and the playhead are the window's.

import { convertFileSrc } from '@tauri-apps/api/core'
import { onProjectChanged, openSource, pickSource, type Changed, type Opened } from './api'
import { stepFrame } from './timeline'

export interface Selection {
  kind: 'clip' | 'bookmark'
  id: string
}

export const app = $state({
  opened: null as Opened | null,
  /** Why the last open or reload failed, shown until the next one works. */
  problem: null as string | null,
  selection: null as Selection | null,
})

export const player = $state({
  /** Playhead, in seconds. */
  time: 0,
  playing: false,
  video: null as HTMLVideoElement | null,
})

/** Address the webview plays the open source from. */
export const sourceUrl = () => (app.opened ? convertFileSrc(app.opened.sourcePath) : '')

function apply(changed: Changed) {
  if ('error' in changed) {
    // Keep showing the last good project; a broken file is reported, not replaced.
    app.problem = changed.error
    return
  }
  const newSource = app.opened?.sourcePath !== changed.sourcePath
  app.opened = changed
  app.problem = null
  if (newSource) {
    player.time = 0
    player.playing = false
    app.selection = null
  } else if (app.selection) {
    const { kind, id } = app.selection
    const items = kind === 'clip' ? changed.project.clips : changed.project.bookmarks
    if (!items.some((item) => item.id === id)) app.selection = null
  }
}

export async function open(path: string) {
  try {
    apply(await openSource(path))
  } catch (why) {
    app.problem = String(why)
  }
}

export async function pickAndOpen() {
  const path = await pickSource()
  if (path) await open(path)
}

/** Follows the project file while the window is open. Returns how to stop. */
export const followProject = () => onProjectChanged(apply)

export function select(selection: Selection | null) {
  app.selection = selection
}

export function seek(time: number) {
  const length = app.opened?.facts.length ?? 0
  const clamped = Math.max(0, Math.min(length, time))
  player.time = clamped
  if (player.video) player.video.currentTime = clamped
}

export function togglePlay() {
  const video = player.video
  if (!video || !app.opened) return
  if (video.paused) void video.play().catch(() => {})
  else video.pause()
}

export function step(direction: -1 | 1) {
  const opened = app.opened
  if (!opened) return
  player.video?.pause()
  seek(stepFrame(player.time, opened.facts.fps, direction, opened.facts.length))
}
