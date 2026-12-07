# LoopCut

Cut the good parts out of a video and save each one as a GIF, WebP, WebM or MP4.

LoopCut runs entirely on your computer. It never goes online and collects nothing, so it is safe for footage you may not share. It works on Windows 11 and on Apple Silicon Macs.

![The LoopCut window: a video with a crop drawn on it, three clips on a filmstrip timeline, and the export settings](docs/screenshot.png)

## Download

| Your computer | Download |
| --- | --- |
| Windows 11 | [LoopCut_0.2.1_x64-setup.exe](https://github.com/Ku-Tadao/LoopCut/releases/download/v0.2.1/LoopCut_0.2.1_x64-setup.exe) |
| Mac with Apple Silicon (M1 or newer) | [LoopCut_0.2.1_aarch64.dmg](https://github.com/Ku-Tadao/LoopCut/releases/download/v0.2.1/LoopCut_0.2.1_aarch64.dmg) |

Everything LoopCut needs is inside the download. Older versions are on the [releases page](https://github.com/Ku-Tadao/LoopCut/releases). Intel Macs are not supported.

## Install on Windows

1. Download `LoopCut_0.2.1_x64-setup.exe` from the table above and open it.
2. Windows may show a blue box saying "Windows protected your PC". Click **More info**, then **Run anyway**. (It appears because the installer is not code-signed.)
3. Click through the installer. It needs no administrator password and installs only for you.
4. Open **LoopCut** from the Start menu.

To update, download the newer installer and run it the same way. Your projects are kept.

## Install on a Mac

1. Download `LoopCut_0.2.1_aarch64.dmg` from the table above and open it.
2. Drag **LoopCut** onto the **Applications** folder in the window that appears.
3. Open **LoopCut** from Applications. macOS says it cannot check the app for malicious software. Click **Done**. (It appears because the app is not notarized by Apple.)
4. Open **System Settings**, go to **Privacy & Security**, scroll down to **Security**, and click **Open Anyway** next to LoopCut. Confirm, and enter your password or use Touch ID if asked.
5. LoopCut opens. From now on it opens like any other app.

If you prefer the Terminal, this one line replaces steps 3 and 4:

```sh
xattr -dr com.apple.quarantine /Applications/LoopCut.app
```

To update, drag the newer LoopCut onto Applications, replace the old one, and do steps 3 and 4 once more. Your projects are kept.

## Your first clip

1. Open LoopCut and click **Open video**, or drop a video on the window.
2. **Drag along the timeline** at the bottom to mark the part you want. That is a clip. Drag its ends to adjust it.
3. Pick a format in the side panel on the right: **GIF**, **WebP**, **WebM** or **MP4**.
4. Click **Export** at the top right.
5. The file appears in the same folder as your video, named `<video>-<clip name>`. **Open folder** in the side panel takes you there.

You can make as many clips as you like from one video. Each becomes its own file.

LoopCut saves as you go. There is no Save button, and Ctrl+Z (Cmd+Z on a Mac) undoes any change. Next time, the start screen lists your recent projects, so you carry on where you stopped.

## Using the window

### Clips

| To do this | Do this |
| --- | --- |
| Make a clip | Drag on an empty part of the timeline, or press `N` for a one-second clip at the playhead |
| Change where it starts or ends | Drag an end of the clip, or use the `−0.5 −0.1 +0.1 +0.5` buttons above the timeline |
| Set the start or end at the playhead | `I` for the start, `O` for the end |
| Move a clip | Drag its middle |
| Rename it | Select it and type in the name field at the top of the side panel |
| Remove it | Right-click it and choose **Remove clip**, or select it and press `Delete` |
| Leave it out of "export all" | Select it and untick **Export this clip** |

A selected clip plays in a loop, so you see exactly what the file will contain.

### Playing and moving around

| To do this | Do this |
| --- | --- |
| Play or pause | `Space`, or click the picture |
| Jump somewhere | Click the timeline |
| Step one frame | `,` back and `.` forward |
| Zoom the timeline | Scroll the mouse wheel over it |
| Slide the timeline sideways | Hold `Shift` and scroll, or drag the bar under the timeline |

### Bookmarks

A bookmark is a note on one moment of the video, to find it again. Press `B` to drop one at the playhead. Drag it to move it, rename it in the side panel, and right-click it to remove it. Bookmarks are not exported.

### Crop

To keep only part of the picture, press `C` and drag a box on the picture. `Esc` cancels. **Clear** in the side panel removes the crop.

With a clip selected, the crop belongs to that clip. With nothing selected, it applies to every clip that has no crop of its own.

### Export settings

| Setting | What it does |
| --- | --- |
| Format | GIF, WebP, WebM or MP4 |
| Width | Width of the file in pixels. The height follows. Never larger than the video itself |
| Frame rate | Frames per second. Never higher than the video's own |
| Size target | The file is made to fit under this many MB (10 by default). Tick **No size target** for the best quality at any size |
| Keep sound | Only WebM and MP4 can have sound |

With nothing selected you set them for the whole project. Select a clip to give that clip its own. A **reset** link next to a setting gives the clip the project's value again.

### Exporting

- **Export** at the top right (or Ctrl+E, Cmd+E on a Mac) exports the selected clip. With no clip selected it exports all of them.
- **Export all** and **Export selected** in the side panel do one or the other.
- A bar shows progress. **Cancel** stops and removes the unfinished file.
- Files go in the same folder as the video. An existing file is never overwritten: a second export of the same clip gets `-2` at the end of its name.
- If a clip cannot be made to fit under the size target, LoopCut says so and tells you by how much. Raise the target, shorten the clip, or lower the width.

### Recent projects

LoopCut starts with a list of the videos you worked on lately. Click one to carry on. While a video is open, click the **LoopCut** mark at the top left to see the list again and switch.

### All shortcuts

| Key | Does |
| --- | --- |
| `Space` | Play or pause |
| `,` `.` | One frame back, forward |
| `N` | New clip at the playhead |
| `I` `O` | Set the selected clip's start, end at the playhead |
| `B` | Bookmark at the playhead |
| `C` | Draw a crop |
| `Delete` | Remove the selected clip or bookmark |
| `Esc` | Cancel the crop, close a menu, or deselect |
| Ctrl+Z, Ctrl+Shift+Z | Undo, redo (Cmd on a Mac) |
| Ctrl+E | Export (Cmd on a Mac) |
| `?` | Show the help: the first steps and these shortcuts |

## Good to know

- **Your video is never changed.** LoopCut only reads it.
- **Where your work is kept.** The clips, bookmarks and settings of a video are its project: a small text file in LoopCut's own folder, `%APPDATA%\LoopCut\projects` on Windows and `~/Library/Application Support/LoopCut/projects` on a Mac. Nothing is added to your video's folder except the files you export.
- **Do not move or rename a video you are working on.** LoopCut finds a video's project by where the video is. A moved video opens as a new, empty project.
- **Some videos need a moment to open.** If the window cannot play a video's format directly, it first makes a small preview copy. The copy is temporary and removed afterwards, and exports are always made from the original.
- **What counts as a video.** A file with moving picture. A still image or a music file is refused.

## Let Claude edit for you

LoopCut can be driven by an AI assistant such as Claude: ask it to "tighten the second clip by half a second" or "bookmark every clip", and the open window shows the change within a second. The assistant sees the project (names, times, settings) and facts about the video (length, size, frame rate). It never receives the picture or the sound.

This works through an [MCP](https://modelcontextprotocol.io) server built into LoopCut. Set it up once.

**Claude Desktop.** Open Settings, then Developer, then Edit Config, and add LoopCut to `claude_desktop_config.json`. Restart Claude Desktop afterwards.

On Windows (put your own user name in the path):

```json
{
  "mcpServers": {
    "loopcut": {
      "command": "C:\\Users\\you\\AppData\\Local\\LoopCut\\loopcut.exe",
      "args": ["mcp"]
    }
  }
}
```

On a Mac:

```json
{
  "mcpServers": {
    "loopcut": {
      "command": "/Applications/LoopCut.app/Contents/MacOS/loopcut",
      "args": ["mcp"]
    }
  }
}
```

**Claude Code.** Run one command in a terminal (add `--scope user` to have it in every folder).

On Windows, in PowerShell:

```powershell
claude mcp add loopcut -- "$env:LOCALAPPDATA\LoopCut\loopcut.exe" mcp
```

On a Mac:

```sh
claude mcp add loopcut -- /Applications/LoopCut.app/Contents/MacOS/loopcut mcp
```

Then tell the assistant which video you mean by its path.

<details>
<summary>The tools the assistant gets</summary>

| Tool | What |
| --- | --- |
| `list_recent_projects` | the projects opened lately |
| `create_project` | a project for a video |
| `read_project` | the project and the facts of its video (length, upright picture size, frame rate, sound) |
| `add_clip`, `set_clip`, `remove_clip` | clips |
| `add_bookmark`, `set_bookmark`, `remove_bookmark` | bookmarks |
| `set_export_settings` | format, width, fps, size target, sound and crop, for the project or one clip |
| `export` | export every clip whose export is on, or one clip |

Every tool but `list_recent_projects` takes the path of the video or of its project file. Tools that change a project answer with the changed project (and the id of a new clip or bookmark). A refused change comes back as an error that names the rule, and the file is left as it was. The server makes no network calls. If the client cancels an `export` or goes away, FFmpeg is stopped and the unfinished file removed.

</details>

## Command line

The installed program is also a command line. It is not put on your `PATH`, so call it by its full path:

| System | Run this |
| --- | --- |
| Windows (cmd or PowerShell) | `%LOCALAPPDATA%\LoopCut\loopcut-cli.cmd` |
| macOS | `/Applications/LoopCut.app/Contents/MacOS/loopcut` |

On Windows, use `loopcut-cli.cmd` and not `loopcut.exe` in a terminal: it waits for the command to finish and passes on its output and exit code. In PowerShell that is `& "$env:LOCALAPPDATA\LoopCut\loopcut-cli.cmd" show video.mp4`. On a Mac, `alias loopcut=/Applications/LoopCut.app/Contents/MacOS/loopcut` saves typing. The examples below write `loopcut` for short.

```sh
loopcut                                                 # open the window
loopcut demo.mp4                                        # open the window on a video
loopcut init demo.mp4                                   # create the project
loopcut info demo.mp4                                   # length, upright picture size, frame rate, sound
loopcut show demo.mp4                                   # the project and those facts
loopcut clip add demo.mp4 --in 5 --out 9.25 --name intro
loopcut clip set demo.mp4 c1 --out 9.5 --no-export      # also --in, --name, --export
loopcut clip rm demo.mp4 c1
loopcut bookmark add demo.mp4 --at 14 --name "look here"   # also: bookmark set, bookmark rm
loopcut settings set demo.mp4 --format webp --width 320 --crop 0.1,0.2,0.8,0.4
loopcut settings set demo.mp4 --clip c1 --no-crop       # this clip's own export settings
loopcut settings set demo.mp4 --clip c1 --reset crop    # back to the project's
loopcut settings set demo.mp4 --size-target 5           # in MB; --no-size-target clears it, --reset size-target gives back 10
loopcut export demo.mp4                                 # every clip whose export is on
loopcut export demo.mp4 --clip c1 --format mp4 --width 720 --audio --out clips/
loopcut recents                                         # projects opened lately, newest first
loopcut mcp                                             # the MCP server
loopcut --help
```

Every command takes the video or its project file, accepts `--json`, and on failure exits non-zero with one line on stderr. A refused change leaves the project as it was. The window follows the project file, so a change made here shows in an open window within a second.

<details>
<summary>Details: export, the size target, and where files are</summary>

**Export.** `export` writes one file per clip as `<video name>-<clip name>.<ext>` beside the video (or in `--out`, made if missing). A name already taken gets `-2`, `-3`, and nothing is ever overwritten. It re-encodes, so a file starts and ends exactly on the clip's in and out points. `--format`, `--width`, `--fps`, `--size-target` / `--no-size-target`, `--audio` / `--no-audio` and `--crop` / `--no-crop` apply to this run only and leave the project alone. Width and fps are whole numbers (so 29.97 fps cannot be set). Width is never larger than the cropped picture and fps never above the video's (its fastest rate, if it is variable; GIF stops at 50). Sound is kept only in WebM and MP4, when it is on and the video has it. If a clip fails or the export is cancelled (Ctrl-C), FFmpeg is stopped and the unfinished file removed. Files of clips finished before that stay, and `--json` still lists them on stdout before the error. The Ctrl-C hookup itself has no automated test.

**Size target.** A new project has a size target of 10 MB (1 MB is 1,000,000 bytes). It can be changed per project or per clip, or cleared. With one set, every file is at or under it:

- WebM and MP4 are encoded at the normal quality first. If that is over, the clip is encoded again with a ceiling on the bitrate worked out from the size target and the clip's length (leaving room for sound), and each further attempt lowers the ceiling by how far over the last one was. A clip that fits anyway is encoded once and comes out exactly as it would with no size target.
- GIF and WebP are encoded at full quality first. If that is over, they are retried down a fixed ladder of five rungs, each lower than the last: fewer colours (GIF) or lower quality (WebP), then a lower frame rate (15, 12, 10, then 8 fps), then a narrower picture (85, 70, 55, then 40 % of the planned width, but not below 160 px). It stops at the first rung that fits.
- A clip that does not fit even on the last attempt fails, with a line that names the clip and the size target and says how far over the smallest file was. Its files are removed and clips finished before it stay. The exit code is 1.

At most six encodes are made per clip. The text output prints a line for each retry with the settings tried, and `--json` reports, for each file, its `bytes`, the number of `attempts` and the `encode` settings that produced it. The size target is a limit and not an aim: a clip may come out well under it.

**Project files.** A project is one JSON file in `%APPDATA%\LoopCut\projects` (Windows) or `~/Library/Application Support/LoopCut/projects` (macOS), named after the video plus a mark of the video's folder. It holds the video's full path. `loopcut show demo.mp4 --json` prints where a video's project file is. A project file from LoopCut 0.1, still beside its video, is moved there the first time that video is opened.

**Recent projects.** Every command and tool that opens a project puts it on the recents list, `recents.json` in `%APPDATA%\LoopCut` (macOS: `~/Library/Application Support/LoopCut`). It keeps the newest 20 and leaves out projects whose file is gone.

**Environment variables.** `LOOPCUT_DATA_DIR` names another folder for projects and the recents list. `LOOPCUT_FFMPEG_DIR` names a folder to take `ffmpeg` and `ffprobe` from. Without it LoopCut uses the copies beside its own program, then the ones on the system `PATH`.

</details>

## Build from source

You need [Rust](https://rustup.rs) (stable), [Node.js](https://nodejs.org) 22, and on Windows the Visual Studio C++ build tools (WebView2 ships with Windows 11) or on macOS the Xcode command line tools.

```sh
node scripts/fetch-ffmpeg.mjs   # pinned FFmpeg + ffprobe, SHA-256 checked, into src-tauri/binaries/
npm ci
npm run build -w ui             # the frontend; the Rust build embeds ui/dist
cargo build --workspace
cargo test --workspace
```

The fetch script must run before any `cargo` command, because the Tauri build fails when the FFmpeg files are missing. Downloads are cached in a per-user folder outside the repo (`%LOCALAPPDATA%\LoopCut` on Windows, `~/Library/Caches/LoopCut` on macOS). The pinned version, checksums and download URLs are in `scripts/ffmpeg-pins.json`.

- `npm run tauri dev` runs the window with live reload.
- `npm run tauri build -- --no-bundle` builds a release binary at `target/release/loopcut` (`loopcut.exe` on Windows). A plain `cargo build --release` produces a binary that looks for the dev server instead of its own frontend.
- `cargo test` and `cargo run` keep their projects in `target/test-data`, not in your own data folder.
- A release is made by pushing a tag `v<version>` that matches the version in `src-tauri/tauri.conf.json`. CI builds the installer and the disk image and attaches them to a GitHub release.

| Path | What |
| --- | --- |
| `crates/loopcut-core` | Core library: the project model, FFmpeg discovery, video facts, export and recents |
| `src-tauri` | The `loopcut` binary: command line, MCP server and Tauri window |
| `ui` | The frontend: Svelte 5, Vite, TypeScript |
| `scripts/fetch-ffmpeg.mjs` | Downloads and verifies the pinned FFmpeg |
| `scripts/check-bundle.mjs` | CI check that a packaged app has FFmpeg beside `loopcut` and that it runs |
| `.github/workflows` | `ci.yml` (build, test, package), `package.yml` (installer and disk image), `release.yml` (tag to release) |
| `docs` | Architecture decision records and research notes |
| `GLOSSARY.md` | What the project's words mean (source, project, clip, bookmark, crop, size target) |

## FFmpeg

LoopCut exports with [FFmpeg](https://ffmpeg.org), shipped as separate `ffmpeg` and `ffprobe` programs that LoopCut starts as their own processes. The pinned builds (FFmpeg 9.1) are GPL v3 builds: for Windows from [gyan.dev](https://www.gyan.dev/ffmpeg/builds/) (via the [GyanD/codexffmpeg](https://github.com/GyanD/codexffmpeg) releases) and for Apple Silicon from [ffmpeg.martin-riedl.de](https://ffmpeg.martin-riedl.de). FFmpeg's source is at <https://ffmpeg.org/releases/ffmpeg-9.1.tar.xz> (more at <https://ffmpeg.org/download.html>) and the license text at <https://www.gnu.org/licenses/gpl-3.0.html>. The exact build files are also kept in the [ffmpeg-9.1-binaries](https://github.com/Ku-Tadao/LoopCut/releases/tag/ffmpeg-9.1-binaries) release of this repository, which the fetch script downloads from first. FFmpeg is a trademark of Fabrice Bellard.

## License

LoopCut is released under the [MIT license](LICENSE). The bundled FFmpeg keeps its own license, described above.
