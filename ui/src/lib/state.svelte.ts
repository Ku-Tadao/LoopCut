// The one place the window's state lives. The project comes from the backend (the file is the
// truth, the window keeps no copy of its own edits); selection and the playhead are the window's.

import { convertFileSrc } from '@tauri-apps/api/core'
import * as backend from './api'
import { onProjectChanged, openSource, pickSource, type Changed, type Crop, type Opened, type Project, type SettingsPatch } from './api'
import { loopBack, newClip, nudged, setIn, setOut, type Range } from './edit'
import { type Point } from './crop'
import { History } from './history'
import { patchFor } from './settings'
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

export const crop = $state({
  /** C was pressed: the next drag on the picture draws a crop. */
  drawing: false,
  /** The drag in progress, in fractions of the picture, with where the capture area was when it began. */
  drag: null as { from: Point; to: Point; bounds: { left: number; top: number } } | null,
})

/** The states the project has been in this session, for undo and redo. Starts over per source. */
let history: History<Project>

/** Address the webview plays the open source from. */
export const sourceUrl = () => (app.opened ? convertFileSrc(app.opened.sourcePath) : '')

function apply(changed: Changed) {
  if ('error' in changed) {
    // Keep showing the last good project; a broken file is reported, not replaced.
    app.problem = changed.error
    return
  }
  const newSource = app.opened?.sourcePath !== changed.sourcePath
  // The window's own saves, undo's result and changes made from outside all arrive here.
  if (newSource) history = new History(changed.project)
  else history.record(changed.project)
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

/** Edits, undo and redo go one at a time, in the order asked: each writes the file and moves the history, and two at once would leave the history out of step with the file. */
let turn: Promise<unknown> = Promise.resolve()
const inTurn = <T>(task: () => Promise<T>): Promise<T> => {
  const result = turn.then(task)
  turn = result.catch(() => {})
  return result
}

/** Sends one edit to the backend, which has the core make it and save the file. If the core refuses, the reason is shown and nothing changes: the timeline snaps back to the file. */
async function send<T extends Opened>(request: (projectFile: string) => Promise<T>): Promise<T | null> {
  if (!app.opened) return null
  try {
    const saved = await request(app.opened.path)
    apply(saved)
    return saved
  } catch (why) {
    app.problem = String(why)
    return null
  }
}

const edit = <T extends Opened>(request: (projectFile: string) => Promise<T>) => inTurn(() => send(request))

const length = () => app.opened?.facts.length ?? 0

export const selectedClip = () =>
  app.selection?.kind === 'clip' ? app.opened?.project.clips.find((c) => c.id === app.selection!.id) : undefined

/** Changes the export settings of the project (`clipId` null) or of one clip. Undo takes it back like any edit. */
export const changeSettings = (clipId: string | null, change: SettingsPatch) =>
  edit((file) => backend.setSettings(file, clipId, change))

/** Sets the crop of the selected clip, or of the project when no clip is selected; null clears it. */
export const setCrop = (box: Crop | null) => changeSettings(selectedClip()?.id ?? null, patchFor('crop', box))

export function toggleCropMode() {
  crop.drawing = !crop.drawing
  crop.drag = null
}

/** Escape: stops drawing a crop if that is what is going on, else deselects. */
export function escape() {
  if (crop.drawing) {
    crop.drawing = false
    // Letting go after Escape must not draw the crop that was cancelled.
    crop.drag = null
  } else select(null)
}

/** Waits until the edits asked for so far are written to the file. */
export const settled = () => inTurn(async () => {})

export async function addClip(range: Range) {
  const added = await edit((file) => backend.addClip(file, range.in, range.out))
  if (added) select({ kind: 'clip', id: added.id })
}

/** What the I key does with nothing selected, and the N key always: a clip from the playhead. */
export const newClipAtPlayhead = () => addClip(newClip(player.time, length()))

export const changeClip = (id: string, change: { name?: string; inPoint?: number; outPoint?: number; export?: boolean }) =>
  edit((file) => backend.setClip(file, id, change))

/** Sets the selected clip's in point at the playhead; with no clip selected, starts a clip there. */
export function markIn() {
  const clip = selectedClip()
  return clip ? changeClip(clip.id, { inPoint: setIn(clip, player.time, length()) }) : newClipAtPlayhead()
}

export function markOut() {
  const clip = selectedClip()
  if (clip) return changeClip(clip.id, { outPoint: setOut(clip, player.time, length()) })
}

/** Moves the selected clip's in or out point by `seconds` and shows the frame it now lands on. */
export async function nudgeSelected(edge: 'in' | 'out', seconds: number) {
  const clip = selectedClip()
  if (!clip) return
  const to = nudged(clip, edge, seconds, length())
  if (to === clip[edge]) return
  const change = edge === 'in' ? { inPoint: to } : { outPoint: to }
  if (await changeClip(clip.id, change)) seek(to)
}

export async function addBookmark(at: number) {
  const added = await edit((file) => backend.addBookmark(file, at))
  if (added) select({ kind: 'bookmark', id: added.id })
}

export const addBookmarkAtPlayhead = () => addBookmark(player.time)

export const changeBookmark = (id: string, change: { name?: string; at?: number }) =>
  edit((file) => backend.setBookmark(file, id, change))

export async function removeSelected() {
  const chosen = app.selection
  if (!chosen) return
  const removed = await edit((file) =>
    chosen.kind === 'clip' ? backend.removeClip(file, chosen.id) : backend.removeBookmark(file, chosen.id),
  )
  if (removed) select(null)
}

/** Steps the project back or forward through the session's history, writing that state to the file. */
const travel = (step: 'undo' | 'redo') =>
  inTurn(async () => {
    const to = history[step]()
    if (to && !(await send((file) => backend.restoreProject(file, to)))) {
      history[step === 'undo' ? 'redo' : 'undo']() // it was refused, so the history stays where the file is
    }
  })

export const undo = () => travel('undo')
export const redo = () => travel('redo')

/** While the selected clip plays, sends the playhead back to its in point when it reaches the out point. */
export function loopSelected(playing = player.playing) {
  const video = player.video
  const clip = selectedClip()
  if (!video || !clip || !playing) return
  const to = loopBack(video.currentTime, clip)
  if (to === null) return
  seek(to)
  if (video.paused) void video.play().catch(() => {})
}

/**
 * The video paused. Playing off the end of the source stops it there, so a clip that ends where the
 * source ends loops from here. Seeking a paused video to the end is no playing and starts nothing.
 */
export function onPause() {
  const ranOff = player.playing && player.video?.ended
  player.playing = false
  if (ranOff) loopSelected(true)
}

/** A button keeps focus after a click, and then Space would press it again instead of playing. */
export const press = (action: () => void) => (event: MouseEvent) => {
  ;(event.currentTarget as HTMLElement).blur()
  action()
}

/** The right-click menu: where it is open, or null. It is for whatever is selected. */
export const menu = $state({ at: null as { x: number; y: number } | null })

/** A right click on a clip or bookmark: selects it and opens the menu there. */
export function openMenu(event: MouseEvent, selection: Selection) {
  event.preventDefault()
  select(selection)
  menu.at = { x: event.clientX, y: event.clientY }
}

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
