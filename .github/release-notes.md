LoopCut for Windows 11 and Apple Silicon Macs. Each download has FFmpeg inside, so there is nothing else to install.

## Install

- **Windows:** download and run `LoopCut_*_x64-setup.exe`. If Windows shows "Windows protected your PC", click **More info**, then **Run anyway**. It installs for your user only, into `%LOCALAPPDATA%\LoopCut`.
- **Mac (Apple Silicon):** open `LoopCut_*_aarch64.dmg` and drag LoopCut to Applications. The app is not notarized, so macOS blocks the first launch: open **System Settings**, **Privacy & Security**, and click **Open Anyway**. The steps are in the [README](https://github.com/Ku-Tadao/LoopCut#install-on-a-mac).

Installing over an older version keeps your projects.

## LoopCut 1.0

The first full release. LoopCut cuts the good parts out of a video and saves each one as a GIF, WebP, WebM or MP4.

- Drag on a filmstrip timeline to make clips, crop the picture, and export every clip at once.
- A size target keeps each file under the size you set.
- The start screen lists your recent projects and the four steps to a first clip. The **?** button shows every shortcut.
- An AI assistant such as Claude can edit a project through the built-in MCP server, and there is a command line.

LoopCut runs only on your machine and makes no network calls.

## FFmpeg

LoopCut bundles FFmpeg 9.1 (`ffmpeg` and `ffprobe`) as separate programs. These builds are licensed under the [GNU GPL version 3](https://www.gnu.org/licenses/gpl-3.0.html). FFmpeg's source is at <https://ffmpeg.org/releases/ffmpeg-9.1.tar.xz>; the Windows build comes from <https://www.gyan.dev/ffmpeg/builds/> and the Apple Silicon build from <https://ffmpeg.martin-riedl.de>. Copies of the exact files are in the [ffmpeg-9.1-binaries](https://github.com/Ku-Tadao/LoopCut/releases/tag/ffmpeg-9.1-binaries) release. FFmpeg is a trademark of Fabrice Bellard.
