// Checks that a packaged LoopCut has FFmpeg and ffprobe beside the loopcut binary and that all
// three run. CI points it at the folder the program is installed or bundled into:
//
//   node scripts/check-bundle.mjs <folder holding loopcut, ffmpeg and ffprobe>
//
// Output is read through a pipe, which also makes the Windows GUI-subsystem exe wait.

import { execFileSync } from 'node:child_process'
import { existsSync } from 'node:fs'
import { join } from 'node:path'

const dir = process.argv[2]
if (!dir) {
  console.error('usage: node scripts/check-bundle.mjs <folder holding loopcut, ffmpeg and ffprobe>')
  process.exit(2)
}

const exe = process.platform === 'win32' ? '.exe' : ''
let failed = false
for (const [name, flag] of [['loopcut', '--version'], ['ffmpeg', '-version'], ['ffprobe', '-version']]) {
  const path = join(dir, name + exe)
  if (!existsSync(path)) {
    console.error(`missing ${path}`)
    failed = true
    continue
  }
  try {
    const output = execFileSync(path, [flag], { encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe'], timeout: 60_000 })
    console.log(`ok ${path}: ${output.split(/\r?\n/)[0]}`)
  } catch (error) {
    console.error(`${path} ${flag} failed: ${error.message}`)
    failed = true
  }
}
process.exit(failed ? 1 : 0)
