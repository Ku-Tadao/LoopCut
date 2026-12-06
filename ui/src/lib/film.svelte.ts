// The filmstrip: small frames of the source taken along its length, kept side by side in one
// canvas, for the timeline's lane and the clip list. The webview reads them from the same address
// the player plays, so nothing is written anywhere; a video it cannot read just has no filmstrip.

// ponytail: a fixed number of frames over the whole source, so a deep zoom repeats one frame.
// Take frames for the view on demand if that ever matters.
export const FRAMES = 48
/** Height (px) the frames are kept at: the timeline's lane on a dense screen. */
const HEIGHT = 120

export const film = $state({
  /** How many frames are taken so far; what is drawn from them is drawn again as this grows. */
  ready: 0,
  /** One frame's size in the strip. */
  w: 0,
  h: HEIGHT,
})

let strip: HTMLCanvasElement | null = null
/** Counts the strips started, so one for an earlier source stops. */
let run = 0

const heard = (video: HTMLVideoElement, event: string) =>
  new Promise<void>((resolve, reject) => {
    video.addEventListener(event, () => resolve(), { once: true })
    video.addEventListener('error', () => reject(new Error('unreadable')), { once: true })
  })

/** The frame a time falls in. */
export const frameAt = (time: number, length: number) =>
  Math.max(0, Math.min(FRAMES - 1, Math.floor((time / length) * FRAMES)))

/** Takes the frames of the video at `url`, `length` seconds long. An earlier strip is dropped. */
export async function loadFilm(url: string, length: number) {
  const mine = ++run
  strip = null
  film.ready = 0
  if (!url || !(length > 0)) return
  const video = document.createElement('video')
  video.muted = true
  video.preload = 'auto'
  video.src = url
  try {
    await heard(video, 'loadeddata')
    if (!video.videoWidth) return
    const w = Math.round((HEIGHT * video.videoWidth) / video.videoHeight)
    const canvas = document.createElement('canvas')
    canvas.width = w * FRAMES
    canvas.height = HEIGHT
    const ctx = canvas.getContext('2d')!
    for (let i = 0; i < FRAMES && mine === run; i++) {
      video.currentTime = ((i + 0.5) / FRAMES) * length
      await heard(video, 'seeked')
      if (mine !== run) break
      ctx.drawImage(video, i * w, 0, w, HEIGHT)
      strip = canvas
      film.w = w
      film.ready = i + 1
    }
  } catch {
    // No filmstrip; the player says so if the video cannot be shown at all.
  } finally {
    video.removeAttribute('src')
    video.load()
  }
}

/** Draws frame `index` into the box given, filling it. False when that frame is not taken yet. */
export function drawFrame(ctx: CanvasRenderingContext2D, index: number, x: number, y: number, w: number, h: number) {
  if (!strip || index >= film.ready) return false
  // The middle of the frame, cut to the box's shape.
  const sw = Math.min(film.w, (film.h * w) / h)
  const sh = Math.min(film.h, (film.w * h) / w)
  ctx.drawImage(strip, index * film.w + (film.w - sw) / 2, (film.h - sh) / 2, sw, sh, x, y, w, h)
  return true
}
