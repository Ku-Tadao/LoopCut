// Checks that a packaged LoopCut has FFmpeg and ffprobe beside the loopcut binary and that all
// three run. CI points it at the folder the program is installed or bundled into:
//
//   node scripts/check-bundle.mjs <folder holding loopcut, ffmpeg and ffprobe> [--installed]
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
const programs = [['loopcut' + exe, '--version'], ['ffmpeg' + exe, '-version'], ['ffprobe' + exe, '-version']]
// The wrapper that makes cmd and PowerShell wait for a command. The installer puts it beside
// loopcut.exe; the build output has no copy, so only `--installed` looks for it.
if (process.platform === 'win32' && process.argv[3] === '--installed') programs.push(['loopcut-cli.cmd', '--version'])

let failed = false
for (const [name, flag] of programs) {
  const path = join(dir, name)
  if (!existsSync(path)) {
    console.error(`missing ${path}`)
    failed = true
    continue
  }
  try {
    const [file, args] = name.endsWith('.cmd') ? ['cmd', ['/c', path, flag]] : [path, [flag]]
    const output = execFileSync(file, args, { encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe'], timeout: 60_000 })
    console.log(`ok ${path}: ${output.split(/\r?\n/)[0]}`)
  } catch (error) {
    console.error(`${path} ${flag} failed: ${error.message}`)
    failed = true
  }
}
process.exit(failed ? 1 : 0)
