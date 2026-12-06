// Downloads the pinned FFmpeg and ffprobe, checks their SHA-256, and puts them in
// src-tauri/binaries/ under the names Tauri's externalBin expects (<tool>-<target triple>[.exe]).
// Run it before any cargo command: the build fails when those files are missing.
//
//   node scripts/fetch-ffmpeg.mjs [--target <triple>]
//
// Downloads are cached in a per-user folder outside the repo, so repeat runs and other
// checkouts do not download again. The pins live in scripts/ffmpeg-pins.json.

import { execFileSync } from 'node:child_process'
import { createHash } from 'node:crypto'
import { createReadStream, createWriteStream } from 'node:fs'
import { chmod, copyFile, mkdir, rename, rm, stat } from 'node:fs/promises'
import { homedir } from 'node:os'
import { dirname, join } from 'node:path'
import { Readable } from 'node:stream'
import { pipeline } from 'node:stream/promises'
import { fileURLToPath } from 'node:url'
import pins from './ffmpeg-pins.json' with { type: 'json' }

const hostTargets = { 'win32-x64': 'x86_64-pc-windows-msvc', 'darwin-arm64': 'aarch64-apple-darwin' }

function fail(message) {
  console.error(`fetch-ffmpeg: ${message}`)
  process.exit(1)
}

const flag = process.argv.indexOf('--target')
const target = flag > 0 ? process.argv[flag + 1] : hostTargets[`${process.platform}-${process.arch}`]
const archives = pins.targets[target]
if (!archives) fail(`no pinned FFmpeg for ${target ?? `${process.platform}-${process.arch}`}; supported: ${Object.keys(pins.targets).join(', ')}`)

const exe = target.includes('windows') ? '.exe' : ''
const binaries = join(dirname(fileURLToPath(import.meta.url)), '..', 'src-tauri', 'binaries')
const cacheRoot =
  process.platform === 'win32'
    ? join(process.env.LOCALAPPDATA ?? join(homedir(), 'AppData', 'Local'), 'LoopCut')
    : process.platform === 'darwin'
      ? join(homedir(), 'Library', 'Caches', 'LoopCut')
      : join(process.env.XDG_CACHE_HOME ?? join(homedir(), '.cache'), 'loopcut')
const cache = join(cacheRoot, `ffmpeg-${pins.version}`)

async function sha256(path) {
  const hash = createHash('sha256')
  try {
    await pipeline(createReadStream(path), hash)
  } catch (error) {
    if (error.code === 'ENOENT') return null
    throw error
  }
  return hash.digest('hex')
}

// Tries each URL in turn (the repo's own mirror first, then the original host) until one gives
// an archive with the pinned hash.
async function cachedArchive({ urls, sha256: expected }) {
  const path = join(cache, urls[0].split('/').at(-1))
  if ((await sha256(path)) === expected) {
    console.log(`cached  ${path}`)
    return path
  }
  await mkdir(cache, { recursive: true })
  const partial = `${path}.part`
  for (const url of urls) {
    console.log(`download ${url}`)
    try {
      const response = await fetch(url)
      if (!response.ok) throw new Error(`HTTP ${response.status}`)
      await pipeline(Readable.fromWeb(response.body), createWriteStream(partial))
      const actual = await sha256(partial)
      if (actual !== expected) throw new Error(`SHA-256 ${actual}, expected ${expected}`)
      await rename(partial, path)
      return path
    } catch (error) {
      console.error(`fetch-ffmpeg: ${url}: ${error.message}`)
      await rm(partial, { force: true })
    }
  }
  fail(`none of ${urls.join(', ')} gave the pinned archive`)
}

// bsdtar reads zip files. On Windows use the one Windows ships: Git Bash's GNU tar cannot.
const tar = process.platform === 'win32' ? join(process.env.SystemRoot ?? 'C:\\Windows', 'System32', 'tar.exe') : 'tar'

await mkdir(binaries, { recursive: true })
for (const archive of archives) {
  const wanted = archive.files.map((file) => ({ ...file, dest: join(binaries, `${file.name}-${target}${exe}`) }))
  const hashes = await Promise.all(wanted.map((file) => sha256(file.dest)))
  if (wanted.every((file, i) => hashes[i] === file.sha256)) {
    wanted.forEach((file) => console.log(`present ${file.dest}`))
    continue
  }
  const zip = await cachedArchive(archive)
  const scratch = join(cache, `extract-${process.pid}`)
  await rm(scratch, { recursive: true, force: true })
  await mkdir(scratch, { recursive: true })
  execFileSync(tar, ['-xf', zip, '-C', scratch, ...wanted.map((file) => file.member)], { stdio: 'inherit' })
  for (const file of wanted) {
    const extracted = join(scratch, file.member)
    const actual = await sha256(extracted)
    if (actual !== file.sha256) fail(`${file.member} has SHA-256 ${actual}, expected ${file.sha256}`)
    await copyFile(extracted, file.dest)
    await chmod(file.dest, 0o755)
    console.log(`wrote   ${file.dest} (${(await stat(file.dest)).size} bytes)`)
  }
  await rm(scratch, { recursive: true, force: true })
}
