// The only file that talks to the Rust backend: its commands and its events.

import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import { getCurrentWebview } from '@tauri-apps/api/webview'
import { open as pickFile } from '@tauri-apps/plugin-dialog'

export interface Crop {
  x: number
  y: number
  w: number
  h: number
}

export interface ExportSettings {
  format: 'gif' | 'webp' | 'webm' | 'mp4'
  width: number
  fps: number
  sizeTargetMb: number
  audio: boolean
  crop: Crop | null
}

export interface Clip {
  id: string
  name: string
  in: number
  out: number
  export: boolean
  settings?: Partial<ExportSettings>
}

export interface Bookmark {
  id: string
  name: string
  at: number
}

export interface Project {
  version: number
  source: string
  settings: ExportSettings
  clips: Clip[]
  bookmarks: Bookmark[]
}

/** What ffprobe says about the source. */
export interface SourceFacts {
  length: number
  width: number
  height: number
  fps: number
  hasAudio: boolean
}

/** A project as the backend hands it over. */
export interface Opened {
  /** The project file. */
  path: string
  sourcePath: string
  project: Project
  facts: SourceFacts
}

/** The `project-changed` event: the project read afresh, or why it cannot be read. */
export type Changed = Opened | { error: string }

/** The video or project given on the command line, if any. */
export const startPath = () => invoke<string | null>('start_path')

/** Opens a source or a project file, creating the project if there is none. Rejects with a message. */
export const openSource = (path: string) => invoke<Opened>('open_source', { path })

/** Asks for a video with the system's file picker; null if the user cancels. */
export async function pickSource(): Promise<string | null> {
  const picked = await pickFile({
    multiple: false,
    directory: false,
    filters: [
      { name: 'Video', extensions: ['mp4', 'mov', 'm4v', 'mkv', 'webm', 'avi'] },
      { name: 'All files', extensions: ['*'] },
    ],
  })
  return picked
}

/** Calls `handler` whenever the project file changes on disk. Returns how to stop. */
export const onProjectChanged = (handler: (changed: Changed) => void) =>
  listen<Changed>('project-changed', (event) => handler(event.payload))

/** Calls `over` when files are held over the window or let go, and `drop` with what was dropped. */
export const onFileDrop = (over: (holding: boolean) => void, drop: (paths: string[]) => void) =>
  getCurrentWebview().onDragDropEvent(({ payload }) => {
    if (payload.type === 'enter') over(true)
    else if (payload.type === 'leave') over(false)
    else if (payload.type === 'drop') {
      over(false)
      drop(payload.paths)
    }
  })

/** Makes a small copy of a source the window can play, and gives its path. Rejects with a message. */
export const makePreview = (path: string) => invoke<string>('make_preview', { path })

/** Deletes the preview copy, if there is one. */
export const discardPreview = () => invoke<void>('discard_preview')
