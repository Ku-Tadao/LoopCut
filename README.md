# LoopCut

LoopCut is a local-first video trimmer for Windows 11 and Apple Silicon Macs. Open one Source video, mark Clips on it, and Export each Clip as its own GIF, WebP, WebM or MP4. Everything runs on your machine: the app makes no network calls and collects nothing, so it is safe for confidential footage.

The whole edit (the Project) lives in one readable file next to the Source. The app, a command line and an MCP server all edit that same file, so an Agent can adjust an edit while you watch. An Agent sees the Project and facts about the Source, never the picture or sound. Words are used as in [GLOSSARY.md](GLOSSARY.md).

**Status:** work in progress toward v0.1.0. Today the `loopcut` binary opens an empty window and answers `--version` and `--help`. There are no installers yet.

## Build

You need [Rust](https://rustup.rs) (stable), [Node.js](https://nodejs.org) 22, and on Windows the Visual Studio C++ build tools (WebView2 ships with Windows 11) or on macOS the Xcode command line tools.

```sh
node scripts/fetch-ffmpeg.mjs   # pinned FFmpeg + ffprobe, SHA-256 checked, into src-tauri/binaries/
npm ci
npm run build -w ui             # the frontend; the Rust build embeds ui/dist
cargo build --workspace
cargo test --workspace
```

The fetch script must run before any `cargo` command, because the Tauri build fails when the FFmpeg files are missing. Downloads are cached in a per-user folder outside the repo (`%LOCALAPPDATA%\LoopCut` on Windows, `~/Library/Caches/LoopCut` on macOS), so repeat runs and other checkouts do not download again. The pinned version and checksums are in `scripts/ffmpeg-pins.json`.

To work on the window with live reload run `npm run tauri dev`. To build a release binary at `target/release/loopcut` (`loopcut.exe` on Windows) run `npm run tauri build -- --no-bundle`. A plain `cargo build --release` produces a binary that looks for the dev server instead of its own frontend.

## Use

```sh
loopcut              # open the window
loopcut --version
loopcut --help
```

On Windows the release binary is a GUI program that attaches to the terminal that started it, so its output shows up in the terminal. `cmd` and PowerShell return the prompt before it finishes, though, and do not set the exit code: in scripts use `Start-Process -Wait`, pipe the output (`loopcut export ... | Out-String`), or use Git Bash.

### Where FFmpeg is found

LoopCut looks for `ffmpeg` and `ffprobe` in the folder named by the `LOOPCUT_FFMPEG_DIR` environment variable, then beside the `loopcut` binary (where the bundled copies are), then on the system `PATH`.

## Layout

| Path | What |
| --- | --- |
| `crates/loopcut-core` | Core library: finding FFmpeg now; the Project model and rendering to come |
| `src-tauri` | The `loopcut` binary: command line and Tauri window |
| `ui` | The frontend: Svelte 5, Vite, TypeScript |
| `scripts/fetch-ffmpeg.mjs` | Downloads and verifies the pinned FFmpeg |
| `docs` | Architecture decision records and research notes |

## FFmpeg

LoopCut exports with [FFmpeg](https://ffmpeg.org), shipped as separate `ffmpeg` and `ffprobe` programs that LoopCut starts as their own processes. The pinned builds (FFmpeg 9.1) are GPL v3 builds: for Windows from [gyan.dev](https://www.gyan.dev/ffmpeg/builds/) (via the [GyanD/codexffmpeg](https://github.com/GyanD/codexffmpeg) releases) and for Apple Silicon from [ffmpeg.martin-riedl.de](https://ffmpeg.martin-riedl.de). FFmpeg's source is at <https://ffmpeg.org/download.html> and the license text at <https://www.gnu.org/licenses/gpl-3.0.html>. FFmpeg is a trademark of Fabrice Bellard.

## License

LoopCut is released under the [MIT license](LICENSE). The bundled FFmpeg keeps its own license, described above.
