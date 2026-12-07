LoopCut for Windows 11 and Apple Silicon Macs. Each download has FFmpeg inside, so there is nothing else to install.

## Install

- **Windows:** download and run `LoopCut_*_x64-setup.exe`. If Windows shows "Windows protected your PC", click **More info**, then **Run anyway**. It installs for your user only, into `%LOCALAPPDATA%\LoopCut`.
- **Mac (Apple Silicon):** open `LoopCut_*_aarch64.dmg` and drag LoopCut to Applications. The app is not notarized, so macOS blocks the first launch: open **System Settings**, **Privacy & Security**, and click **Open Anyway**. The steps are in the [README](https://github.com/Ku-Tadao/LoopCut#install-on-a-mac).

Installing over an older version keeps your projects.

## New in 0.2.1

- The start screen shows the four steps to a first clip.
- A **?** button at the top (or the `?` key) shows those steps and every shortcut.

## New in 0.2

- A new look for the window, with a filmstrip of the video on the timeline and a thumbnail for every clip.
- The start screen lists your recent projects. Click the LoopCut mark at the top left to switch between them.
- Right-click a clip or bookmark to remove it.
- Projects are kept in LoopCut's own folder (`%APPDATA%\LoopCut\projects`, or `~/Library/Application Support/LoopCut/projects` on a Mac) and no longer beside the video. A project from 0.1 is moved there the first time its video is opened.

LoopCut runs only on your machine and makes no network calls.

## FFmpeg

LoopCut bundles FFmpeg 9.1 (`ffmpeg` and `ffprobe`) as separate programs. These builds are licensed under the [GNU GPL version 3](https://www.gnu.org/licenses/gpl-3.0.html). FFmpeg's source is at <https://ffmpeg.org/releases/ffmpeg-9.1.tar.xz>; the Windows build comes from <https://www.gyan.dev/ffmpeg/builds/> and the Apple Silicon build from <https://ffmpeg.martin-riedl.de>. Copies of the exact files are in the [ffmpeg-9.1-binaries](https://github.com/Ku-Tadao/LoopCut/releases/tag/ffmpeg-9.1-binaries) release. FFmpeg is a trademark of Fabrice Bellard.
