---
status: accepted
---

# Tauri 2 with a Rust core, shipped as one binary

LoopCut must run on Windows 11 and on an Apple Silicon Mac, and be editable by an agent as well as by hand. We build it as a Rust core (project model and FFmpeg rendering) inside a Tauri 2 app with a Svelte + TypeScript frontend. One `loopcut` binary is the GUI, the CLI (`loopcut export …`) and the MCP server (`loopcut mcp`), so the Mac needs no Node or other runtime for Claude Desktop to reach it, and the download stays small.

## Considered Options

- **Electron + TypeScript.** Same Chromium on both machines, so a UI tested on Windows behaves the same on the Mac. Rejected for the size of the download and because the MCP server would need Node, or the Electron binary run as Node, on the Mac.
- **Native Rust GUI (egui, iced).** Rejected: video playback and a timeline would have to be built from scratch.

## Consequences

- On macOS the UI runs in WebKit, and the developer has no Mac. So everything except the timeline UI lives in Rust and is tested on a macOS runner in GitHub Actions; the webview is trusted only for drawing and video playback, and the Mac user is the tester for those.
- Rust does not make exports faster. FFmpeg does the encoding. The choice is about distribution and one-binary reach, not speed.
- FFmpeg and ffprobe ship inside the app as separate pinned binaries, fetched in CI. They run as their own processes, so their license does not bind LoopCut's MIT code.
- The Mac build is unnotarized (no paid Apple developer account). Each downloaded version needs one "Open Anyway" approval in System Settings.
