---
status: accepted
---

# Projects are kept in the per-user data folder, not beside the video

A project used to be a file beside its video (`<video>.loopcut.json`), so that it travelled with the video and an agent could find it by adding a suffix. In use this left a JSON file in every folder a video was opened from, which the person using the window never asked for and found in the way. The window now lists recent projects, so nobody has to find the file by hand.

A source's project is now `projects/<video name>-<mark>.loopcut.json` in the per-user data folder (`%APPDATA%\LoopCut`, `~/Library/Application Support/LoopCut`, or the folder `LOOPCUT_DATA_DIR` names). The mark is a hash of the video's full path, and the file names its source by full path. Every command and tool still takes the source or the project file, and every answer carries the project file's path, so an agent does not need to know the rule.

A project still beside its video is moved in the first time the video is opened. A project file named outright (`loopcut init x.mp4.loopcut.json`) is still made at that place, with its source named relative to it.

## Considered Options

- **Keep the file beside the video and hide it** (a dot name, the hidden attribute). Rejected: still a file in the user's folder, and hidden files are shown on many setups.
- **One database for all projects.** Rejected: a project must stay a plain file an agent can read and the window can watch.

## Consequences

- Folders of videos stay clean. Exports still go beside the video.
- A video that is moved or renamed no longer has its project, because the project is found by the video's path. The old project stays in the folder, pointing at a path that is gone.
- Projects do not travel with a folder copied to another machine.
- Tests share one data folder (`target/test-data`), so a test that reuses a video path removes that path's project first.
