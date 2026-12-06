// The only file that talks to the Rust backend: its commands and its events.

import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import { getCurrentWebview } from '@tauri-apps/api/webview'
import { open as pickFile } from '@tauri-apps/plugin-dialog'
import { revealItemInDir } from '@tauri-apps/plugin-opener'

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
  /** In MB; null: no size target. */
  sizeTargetMb: number | null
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

/** An edit that adds: the project, and the id the new clip or bookmark was given. */
export type Edited = Opened & { id: string }

/** The `project-changed` event: the project read afresh, or why it cannot be read. */
export type Changed = Opened | { error: string }

/** The video or project given on the command line, if any. */
export const startPath = () => invoke<string | null>('start_path')

/** Opens a source or a project file, creating the project if there is none. Rejects with a message. */
export const openSource = (path: string) => invoke<Opened>('open_source', { path })

/** A project opened lately: its file, and the video it is for. */
export interface Recent {
  path: string
  source: string
}

/** The projects opened lately, most recent first; those that are gone are left out. */
export const recentProjects = () => invoke<Recent[]>('recent_projects')

// Edits. Each is one core operation on the project file, written at once; each answers with the
// project as saved, or rejects with the rule that refused it.

export const addClip = (path: string, inPoint: number, outPoint: number) =>
  invoke<Edited>('add_clip', { path, inPoint, outPoint })

export const setClip = (
  path: string,
  id: string,
  change: { name?: string; inPoint?: number; outPoint?: number; export?: boolean },
) => invoke<Opened>('set_clip', { path, id, ...change })

export const removeClip = (path: string, id: string) => invoke<Opened>('remove_clip', { path, id })

export const addBookmark = (path: string, at: number) => invoke<Edited>('add_bookmark', { path, at })

export const setBookmark = (path: string, id: string, change: { name?: string; at?: number }) =>
  invoke<Opened>('set_bookmark', { path, id, ...change })

export const removeBookmark = (path: string, id: string) =>
  invoke<Opened>('remove_bookmark', { path, id })

/** A change to export settings; what is not named stays as it is. */
export interface SettingsPatch {
  format?: ExportSettings['format']
  width?: number
  fps?: number
  sizeTargetMb?: number
  noSizeTarget?: boolean
  audio?: boolean
  crop?: Crop
  noCrop?: boolean
  /** Settings of a clip to give back to the project's: format, width, fps, size-target, audio, crop. */
  reset?: string[]
}

/** Changes the export settings of the project (`clip` null) or of one clip. */
export const setSettings = (path: string, clip: string | null, change: SettingsPatch) =>
  invoke<Opened>('set_settings', { path, clip, change })

/** Writes a state of the project back to its file: undo and redo. */
export const restoreProject = (path: string, project: Project) =>
  invoke<Opened>('restore', { path, project })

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

/** How far the clip being exported has got. `attempt` is 1 unless the size target made it start again. */
export interface ExportProgress {
  clipId: string
  name: string
  index: number
  total: number
  percent: number
  attempt: number
}

export interface ExportedFile {
  clip: string
  file: string
  bytes: number
  attempts: number
}

/** How an export ended: the files finished (kept even if a later clip failed), and why it stopped early, if it did. */
export interface ExportResult {
  exported: ExportedFile[]
  error: string | null
  cancelled: boolean
}

/** Exports one clip, or every clip whose export is on (`clip` null), beside the source. Rejects only if it could not start. */
export const exportClips = (path: string, clip: string | null) => invoke<ExportResult>('export_clips', { path, clip })

/** Stops the export that is running: FFmpeg is killed and the unfinished file removed. */
export const cancelExport = () => invoke<void>('cancel_export')

/** Calls `handler` as the export that is running goes on. Returns how to stop. */
export const onExportProgress = (handler: (progress: ExportProgress) => void) =>
  listen<ExportProgress>('export-progress', (event) => handler(event.payload))

/** Shows `file` in its folder in the system's file browser. */
export const revealFile = (file: string) => revealItemInDir(file)
