# LoopCut

LoopCut cuts sections out of one existing video and exports each as its own file. It runs only on the user's machine.

## Language

**Source**:
The one existing video a project cuts from. LoopCut never changes it.
_Avoid_: Input, original, footage, recording

**Project**:
The description of everything cut from one source: its clips, its bookmarks and its export settings. One project per source.
_Avoid_: Edit, session, timeline, document

**Clip**:
A named range of the source, from an in point to an out point. A clip is the thing that gets exported, and each clip becomes its own file.
_Avoid_: Segment, cut, section, selection

**In point** / **Out point**:
The source timestamps where a clip starts and ends.
_Avoid_: Start/end, begin/finish, trim handles

**Bookmark**:
A named single timestamp on the source, kept as a reminder of where something is. A bookmark has no length and is never exported.
_Avoid_: Marker, tag, pin, ranged bookmark (a range is a clip)

**Export**:
Turning a clip into a file in a chosen format (GIF, WebP, WebM or MP4). An export always re-encodes, so it starts and ends exactly on the clip's in and out points.
_Avoid_: Render, save, convert, compact

**Export settings**:
The choices that shape an export: format, width, frame rate, size target, crop, and whether sound is kept.
_Avoid_: Preset, profile, options

**Crop**:
The rectangle of the source picture that an export keeps.

**Size target**:
The largest file size the user will accept for an export.
_Avoid_: Max size, compact mode, budget

**Agent**:
An AI assistant that reads and changes a project on the user's behalf. An agent sees the project and facts about the source (length, picture size, frame rate), never the picture or sound.
_Avoid_: AI, bot, Claude, assistant
