LoopCut for Windows 11 and Apple Silicon Macs. Each download has FFmpeg inside, so there is nothing else to install.

- **Windows:** run `LoopCut_*_x64-setup.exe`. It installs for your user only, into `%LOCALAPPDATA%\LoopCut`.
- **Mac:** open `LoopCut_*_aarch64.dmg` and drag LoopCut to Applications. The app is not notarized, so macOS blocks the first launch: see "First launch on a Mac" in the [README](https://github.com/Ku-Tadao/LoopCut#install).

LoopCut runs only on your machine and makes no network calls.

## FFmpeg

LoopCut bundles FFmpeg 9.1 (`ffmpeg` and `ffprobe`) as separate programs. These builds are licensed under the [GNU GPL version 3](https://www.gnu.org/licenses/gpl-3.0.html). FFmpeg's source is at <https://ffmpeg.org/releases/ffmpeg-9.1.tar.xz>; the Windows build comes from <https://www.gyan.dev/ffmpeg/builds/> and the Apple Silicon build from <https://ffmpeg.martin-riedl.de>. Copies of the exact files are in the [ffmpeg-9.1-binaries](https://github.com/Ku-Tadao/LoopCut/releases/tag/ffmpeg-9.1-binaries) release. FFmpeg is a trademark of Fabrice Bellard.
