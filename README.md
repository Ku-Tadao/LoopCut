# LoopCut

LoopCut is a local-first video trimmer for Windows 11 and Apple Silicon Macs. Open one Source video, mark Clips on it, and Export each Clip as its own GIF, WebP, WebM or MP4. Everything runs on your machine: the app makes no network calls and collects nothing, so it is safe for confidential footage.

The whole edit (the Project) lives in one readable file next to the Source. The app, a command line and an MCP server all edit that same file, so an Agent can adjust an edit while you watch. An Agent sees the Project and facts about the Source, never the picture or sound. Words are used as in [GLOSSARY.md](GLOSSARY.md).

**Status:** work in progress toward v0.1.0, with every feature in place. The `loopcut` window opens a Source, plays it (through a small temporary preview copy, made with FFmpeg and deleted when you are done, if the window cannot decode the Source itself), lets you draw, drag, nudge, rename and delete Clips and Bookmarks on a zoomable timeline, draw a Crop on the picture, set the Export settings of the Project or of one Clip, and Export one Clip or all of them with a progress bar and a cancel button, with undo (Ctrl/Cmd+Z) for every edit. The command line edits the same Project, and `loopcut mcp` serves it to an Agent. Installers are built on every pull request and attached to each tagged pre-release (see Install).

## Install

Download the installer for your system from the [releases](https://github.com/Ku-Tadao/LoopCut/releases) page. FFmpeg is inside, so there is nothing else to install.

### Windows 11

Run `LoopCut_<version>_x64-setup.exe`. It installs for your user only (no administrator rights needed), into `%LOCALAPPDATA%\LoopCut`, and adds a Start menu entry. The installer is not code-signed, so Windows SmartScreen may warn about an unknown publisher: choose More info, then Run anyway.

### Mac (Apple Silicon)

Open `LoopCut_<version>_aarch64.dmg` and drag LoopCut to Applications. Intel Macs are not supported.

**First launch on a Mac.** The app is ad-hoc signed but not notarized (notarizing needs a paid Apple developer account), so macOS blocks it the first time:

1. Open LoopCut from Applications. macOS says it cannot check the app for malicious software. Click Done.
2. Open System Settings > Privacy & Security, scroll to the Security section and click Open Anyway next to LoopCut. Confirm, and enter your password or use Touch ID if asked.

After that LoopCut opens normally. Or skip the dialog by clearing the download quarantine flag once, in Terminal:

```sh
xattr -dr com.apple.quarantine /Applications/LoopCut.app
```

The same step is needed again after you install a new version.

### Where the binary is (command line and Agents)

The installer does not put `loopcut` on your `PATH`. The one binary is both the window and the command line (see Use), so call it by its full path:

| System | Path |
| --- | --- |
| Windows | `%LOCALAPPDATA%\LoopCut\loopcut.exe` |
| macOS | `/Applications/LoopCut.app/Contents/MacOS/loopcut` |

`ffmpeg` and `ffprobe` are in the same folder, and on Windows so is `loopcut-cli.cmd`, the way to run commands from `cmd` or PowerShell (see Use). Give an Agent this full path (or add the folder to your `PATH`, or on macOS `alias loopcut=/Applications/LoopCut.app/Contents/MacOS/loopcut`).

## Build

You need [Rust](https://rustup.rs) (stable), [Node.js](https://nodejs.org) 22, and on Windows the Visual Studio C++ build tools (WebView2 ships with Windows 11) or on macOS the Xcode command line tools.

```sh
node scripts/fetch-ffmpeg.mjs   # pinned FFmpeg + ffprobe, SHA-256 checked, into src-tauri/binaries/
npm ci
npm run build -w ui             # the frontend; the Rust build embeds ui/dist
cargo build --workspace
cargo test --workspace
```

The fetch script must run before any `cargo` command, because the Tauri build fails when the FFmpeg files are missing. Downloads are cached in a per-user folder outside the repo (`%LOCALAPPDATA%\LoopCut` on Windows, `~/Library/Caches/LoopCut` on macOS), so repeat runs and other checkouts do not download again. The pinned version, checksums and download URLs (this repository's mirror first, then the original hosts) are in `scripts/ffmpeg-pins.json`.

To work on the window with live reload run `npm run tauri dev`. To build a release binary at `target/release/loopcut` (`loopcut.exe` on Windows) run `npm run tauri build -- --no-bundle`. A plain `cargo build --release` produces a binary that looks for the dev server instead of its own frontend.

## Use

```sh
loopcut              # open the window, then pick a video or drop one on it
loopcut demo.mp4     # open the window on a video (or on its project file); the project is created if there is none
loopcut --version
loopcut --help
```

In the window, open a video with the button, by dropping it on the window, or by naming it on the command line. Space plays and pauses, a click or drag on empty timeline space seeks, `,` and `.` step a frame, the wheel zooms at the cursor and shift+wheel pans. The window follows the Project file: an edit made by the command line or an Agent shows within a second. The Projects you opened lately are remembered (newest first, at most 20) in `recents.json` in `%APPDATA%\LoopCut` (macOS: `~/Library/Application Support/LoopCut`), or in the folder named by `LOOPCUT_DATA_DIR`.

**Recent projects.** The window starts with a list of the Projects opened lately, most recent first; pick one to go on with it. With a Project open, the LoopCut mark at the top left shows the same list, to switch to another or open another video.

**Remove.** Right-click a Clip or Bookmark, on the timeline or in the side panel, and choose Remove; or select it and press Delete. Undo brings it back.

**Crop.** Press `C`, then drag on the picture. With a Clip selected the Crop is that Clip's own; with nothing selected it is the Project's. The part that stays is drawn on the picture, with the rest dimmed, and the side panel can clear it (and, for a Clip, give back the Project's). Escape cancels a Crop you have not drawn yet.

**Export settings.** The side panel edits the Project's format (GIF, WebP, WebM or MP4), width, frame rate, Size target (or none) and sound, or, with a Clip selected, that Clip's own: each setting shows the value the Clip inherits from the Project and can be changed for the Clip alone, then given back with its `reset` button.

**Export.** `Export all` writes every Clip whose export is on, `Export selected` the selected one, and the Export button at the top, like Ctrl/Cmd+E, does whichever fits (the selected Clip, else all). A bar shows the Clip being encoded and how far it is, and says so when a Size target made it start again. Cancel stops FFmpeg and removes the unfinished file; closing the window does the same. Files go beside the Source, nothing is overwritten, and one Export runs at a time (Clips of an Export run one after another). When it ends the panel lists each file with its size, or the reason it stopped (a Clip that cannot meet the Size target says so), and keeps the files finished before that; `Open folder` shows the first of them in your file browser. Everything the window changes is written to the Project file at once, as with the command line.

A Project is one JSON file, kept in LoopCut's own folder and not beside the video: `%APPDATA%\LoopCut\projects` on Windows, `~/Library/Application Support/LoopCut/projects` on macOS (or `projects` in the folder `LOOPCUT_DATA_DIR` names). It is named after the video plus a mark of the video's folder, and holds the video's full path, so a video that is moved or renamed starts a new Project. A Project file from an older LoopCut, still beside its video, is moved there the first time that video is opened. `loopcut show demo.mp4 --json` prints where a video's Project file is.

The command line edits that Project file. Every command takes the Source or the Project file, accepts `--json`, and on failure exits non-zero with one line on stderr. A refused change leaves the file as it was.

Width and fps are whole numbers (so 29.97 fps cannot be set). A Source must have moving picture: a still image, or audio with cover art, is refused.

```sh
loopcut init demo.mp4                                   # create the Project
loopcut info demo.mp4                                   # length, upright picture size, frame rate, sound
loopcut show demo.mp4                                   # the Project and those facts
loopcut clip add demo.mp4 --in 5 --out 9.25 --name intro
loopcut clip set demo.mp4 c1 --out 9.5 --no-export      # also --in, --name, --export
loopcut clip rm demo.mp4 c1
loopcut bookmark add demo.mp4 --at 14 --name "look here"   # also: bookmark set, bookmark rm
loopcut settings set demo.mp4 --format webp --width 320 --crop 0.1,0.2,0.8,0.4
loopcut settings set demo.mp4 --clip c1 --no-crop       # this Clip's own Export settings
loopcut settings set demo.mp4 --clip c1 --reset crop    # back to the Project's
loopcut settings set demo.mp4 --size-target 5           # in MB; --no-size-target clears it, --reset size-target gives back 10
loopcut export demo.mp4                                 # every Clip whose export is on
loopcut export demo.mp4 --clip c1 --format mp4 --width 720 --audio --out clips/
loopcut recents                                         # projects opened lately, newest first
loopcut mcp                                             # the MCP server, see below
```

`export` writes one file per Clip as `<source stem>-<clip name>.<ext>` beside the Source (or in `--out`, made if missing); a name already taken gets `-2`, `-3`, and nothing is ever overwritten. It re-encodes, so a file starts and ends on the Clip's In point and Out point. `--format`, `--width`, `--fps`, `--size-target` / `--no-size-target`, `--audio` / `--no-audio` and `--crop` / `--no-crop` apply to this run only, replace the Clip's and the Project's settings, and leave the Project file alone. Width is never larger than the cropped picture and fps never above the Source's (its fastest rate, if it is variable; GIF stops at 50). Sound is kept only in WebM and MP4, when it is on and the Source has it. If a Clip fails or the export is cancelled (Ctrl-C in a terminal), FFmpeg is stopped and the unfinished file removed; files of Clips finished before that stay, and `--json` still lists them on stdout before the error. The Ctrl-C hookup itself has no automated test.

A new Project has a Size target of 10 MB (1 MB is 1,000,000 bytes), which can be changed per Project or per Clip, or cleared (`null` in the file). With one set, every file is at or under it:

- WebM and MP4 are encoded at the normal quality first. If that is over, the Clip is encoded again with a ceiling on the bitrate worked out from the Size target and the Clip's length (leaving room for sound), and each further attempt lowers the ceiling by how far over the last one was. A Clip that fits anyway is encoded once and comes out exactly as it would with no Size target.
- GIF and WebP are encoded at full quality first. If that is over, they are retried down a fixed ladder of five rungs, each lower than the last: fewer colours (GIF) or lower quality (WebP), then a lower frame rate (15, 12, 10, then 8 fps), then a narrower picture (85, 70, 55, then 40 % of the planned width, but not below 160 px). It stops at the first rung that fits.
- A Clip that does not fit even on the last attempt fails, with a line that names the Clip and the Size target and says how far over the smallest file was. Its files are removed; Clips finished before it stay. The exit code is 1.

At most six encodes are made per Clip. The text output prints a line for each retry with the settings tried, and `--json` reports, for each file, its `bytes`, the number of `attempts` and the `encode` settings that produced it. The Size target is a limit and not an aim: a Clip may come out well under it, and a hard-to-compress WebM can need several tries.

Every command that opens a Project (and every MCP tool) puts it on the recents list, a small JSON file in your app-data folder (`%APPDATA%\LoopCut\recents.json` on Windows, `~/Library/Application Support/LoopCut/recents.json` on macOS; the folder named by `LOOPCUT_DATA_DIR` instead, if set). It keeps the newest 20 and `recents` leaves out Projects whose file is gone.

On Windows, run commands from `cmd` or PowerShell through `loopcut-cli.cmd`, which is beside `loopcut.exe` and takes the same arguments (`& "$env:LOCALAPPDATA\LoopCut\loopcut-cli.cmd" export video.mp4`). `loopcut.exe` is a window program, which those shells do not wait for: started directly, the prompt comes back before the output and the exit code is not set. The wrapper waits and passes the exit code on. Give an Agent `loopcut.exe` itself; it reads the output through a pipe, which waits.

### Agents: the MCP server

`loopcut mcp` is an [MCP](https://modelcontextprotocol.io) server on stdin and stdout, so an Agent in Claude Desktop or Claude Code can read and edit a Project, and the open window shows the change. It is the same binary as the window and the command line, so use its full path (see Where the binary is). Every tool but `list_recent_projects` takes the path of the Project file or of the Source.

| Tool | What |
| --- | --- |
| `list_recent_projects` | the recents list |
| `create_project` | a Project for a Source |
| `read_project` | the Project and the facts of its Source (length, upright picture size, frame rate, sound) |
| `add_clip`, `set_clip`, `remove_clip` | Clips |
| `add_bookmark`, `set_bookmark`, `remove_bookmark` | Bookmarks |
| `set_export_settings` | format, width, fps, size target, sound and Crop, for the Project or one Clip |
| `export` | Export every Clip whose export is on, or one Clip |

Tools that change a Project answer with the changed Project (and the id of a new Clip or Bookmark). A refused change comes back as an error that names the rule, and the file is left as it was. An Agent never receives picture, sound, thumbnails, waveforms or transcripts, and the server makes no network calls. If the client cancels an `export` or goes away, FFmpeg is stopped and the unfinished file removed.

**Claude Desktop.** Add the server to `claude_desktop_config.json` (Settings > Developer > Edit Config) and restart Claude Desktop. The file is `%APPDATA%\Claude\claude_desktop_config.json` on Windows and `~/Library/Application Support/Claude/claude_desktop_config.json` on macOS. Use your own user name in the Windows path:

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

**Claude Code.** Add it once from a terminal (add `--scope user` to have it in every folder):

```sh
# Windows (PowerShell)
claude mcp add loopcut -- "$env:LOCALAPPDATA\LoopCut\loopcut.exe" mcp

# macOS
claude mcp add loopcut -- /Applications/LoopCut.app/Contents/MacOS/loopcut mcp
```

### Where FFmpeg is found

LoopCut looks for `ffmpeg` and `ffprobe` in the folder named by the `LOOPCUT_FFMPEG_DIR` environment variable, then beside the `loopcut` binary (where the bundled copies are), then on the system `PATH`.

## Layout

| Path | What |
| --- | --- |
| `crates/loopcut-core` | Core library: the Project model, FFmpeg discovery, Source facts, Export and recents |
| `src-tauri` | The `loopcut` binary: command line and Tauri window |
| `ui` | The frontend: Svelte 5, Vite, TypeScript |
| `scripts/fetch-ffmpeg.mjs` | Downloads and verifies the pinned FFmpeg |
| `scripts/check-bundle.mjs` | CI check that a packaged app has FFmpeg beside `loopcut` and that it runs |
| `.github/workflows` | `ci.yml` (build, test, package), `package.yml` (installer and disk image), `release.yml` (tag to pre-release) |
| `docs` | Architecture decision records and research notes |

## FFmpeg

LoopCut exports with [FFmpeg](https://ffmpeg.org), shipped as separate `ffmpeg` and `ffprobe` programs that LoopCut starts as their own processes. The pinned builds (FFmpeg 9.1) are GPL v3 builds: for Windows from [gyan.dev](https://www.gyan.dev/ffmpeg/builds/) (via the [GyanD/codexffmpeg](https://github.com/GyanD/codexffmpeg) releases) and for Apple Silicon from [ffmpeg.martin-riedl.de](https://ffmpeg.martin-riedl.de). FFmpeg's source is at <https://ffmpeg.org/releases/ffmpeg-9.1.tar.xz> (more at <https://ffmpeg.org/download.html>) and the license text at <https://www.gnu.org/licenses/gpl-3.0.html>. The exact build files are also kept in the [ffmpeg-9.1-binaries](https://github.com/Ku-Tadao/LoopCut/releases/tag/ffmpeg-9.1-binaries) release of this repository, which the fetch script downloads from first. FFmpeg is a trademark of Fabrice Bellard.

## License

LoopCut is released under the [MIT license](LICENSE). The bundled FFmpeg keeps its own license, described above.
