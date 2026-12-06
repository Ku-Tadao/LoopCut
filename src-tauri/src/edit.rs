//! The window's edits. Each command is one core operation on the project file, written at once;
//! the window keeps nothing unsaved. The rules and their messages are the core's, the same ones
//! the command line shows.

use crate::gui::Opened;
use loopcut_core::project::{self, ClipChange, Crop, Field, Format, Loaded, Project, SettingsChange};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// Each project as last edited, kept so that the next edit does not probe the source again (that
/// takes longer than a drag can wait). The file stays the truth: every edit reads it afresh.
static LAST_EDITED: Mutex<BTreeMap<PathBuf, Loaded>> = Mutex::new(BTreeMap::new());

/// The project after an add, and the id the new clip or bookmark was given.
#[derive(Serialize)]
pub struct Edited {
    id: String,
    #[serde(flatten)]
    opened: Opened,
}

/// Notes a project that was just opened, so even its first edit needs no probe of the source.
pub fn remember(loaded: &Loaded) {
    LAST_EDITED.lock().unwrap().insert(loaded.path.clone(), loaded.clone());
}

/// Applies `change` to the project file at `path` through the core, which refuses what breaks a
/// rule and then leaves the file as it was.
fn apply<T>(
    path: &Path,
    change: impl FnOnce(&mut Project) -> loopcut_core::Result<T>,
) -> Result<(Opened, T), String> {
    let mut known = LAST_EDITED.lock().unwrap();
    let (loaded, result) = match known.get(path) {
        Some(open) => project::update_open(open, change),
        None => project::update(path, change),
    }
    .map_err(|e| e.to_string())?;
    known.insert(loaded.path.clone(), loaded.clone());
    Ok((loaded.into(), result))
}

#[tauri::command]
pub fn add_clip(path: &Path, in_point: f64, out_point: f64) -> Result<Edited, String> {
    let (opened, id) = apply(path, |p| Ok(p.add_clip(None, in_point, out_point, true)))?;
    Ok(Edited { id, opened })
}

#[tauri::command]
pub fn set_clip(
    path: &Path,
    id: &str,
    name: Option<String>,
    in_point: Option<f64>,
    out_point: Option<f64>,
    export: Option<bool>,
) -> Result<Opened, String> {
    let change = ClipChange { name, in_point, out_point, export };
    apply(path, |p| p.set_clip(id, change)).map(|(opened, ())| opened)
}

#[tauri::command]
pub fn remove_clip(path: &Path, id: &str) -> Result<Opened, String> {
    apply(path, |p| p.remove_clip(id)).map(|(opened, ())| opened)
}

#[tauri::command]
pub fn add_bookmark(path: &Path, at: f64) -> Result<Edited, String> {
    let (opened, id) = apply(path, |p| Ok(p.add_bookmark(None, at)))?;
    Ok(Edited { id, opened })
}

#[tauri::command]
pub fn set_bookmark(
    path: &Path,
    id: &str,
    name: Option<String>,
    at: Option<f64>,
) -> Result<Opened, String> {
    apply(path, |p| p.set_bookmark(id, name, at)).map(|(opened, ())| opened)
}

#[tauri::command]
pub fn remove_bookmark(path: &Path, id: &str) -> Result<Opened, String> {
    apply(path, |p| p.remove_bookmark(id)).map(|(opened, ())| opened)
}

/// A change to export settings as the window sends it. The core tells "clear" from "leave alone"
/// by a nested option, which JSON cannot carry, so clearing has a switch of its own (like the
/// command line's `--no-crop`); `reset` names settings a clip gives back to the project's.
#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Patch {
    format: Option<Format>,
    width: Option<i64>,
    fps: Option<i64>,
    size_target_mb: Option<f64>,
    no_size_target: bool,
    audio: Option<bool>,
    crop: Option<Crop>,
    no_crop: bool,
    reset: Vec<String>,
}

/// Changes the export settings of the project, or of clip `clip`.
#[tauri::command]
pub fn set_settings(path: &Path, clip: Option<String>, change: Patch) -> Result<Opened, String> {
    let reset = change
        .reset
        .iter()
        .map(|name| name.parse::<Field>())
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;
    let change = SettingsChange {
        format: change.format,
        width: change.width,
        fps: change.fps,
        size_target_mb: change.size_target_mb.map(Some).or(change.no_size_target.then_some(None)),
        audio: change.audio,
        crop: change.crop.map(Some).or(change.no_crop.then_some(None)),
        reset,
    };
    apply(path, |p| p.set_settings(clip.as_deref(), change)).map(|(opened, ())| opened)
}

/// Writes an earlier (or later) state of the project back: what undo and redo do. It goes through
/// the same save and the same rules as any edit.
#[tauri::command]
pub fn restore(path: &Path, project: Project) -> Result<Opened, String> {
    apply(path, |p| {
        *p = project;
        Ok(())
    })
    .map(|(opened, ())| opened)
}

#[cfg(test)]
mod tests {
    use super::*;
    use loopcut_core::ffmpeg::find_tool;

    /// A project over a generated 2 s source, in a temp folder removed on drop.
    struct Folder(PathBuf);

    impl Folder {
        fn new(label: &str) -> Folder {
            let folder = std::env::temp_dir().join(format!("loopcut-edit-{}-{label}", std::process::id()));
            let _ = std::fs::remove_dir_all(&folder);
            std::fs::create_dir_all(&folder).unwrap();
            let source = folder.join("demo.mp4");
            let out = std::process::Command::new(find_tool("ffmpeg").expect("run `node scripts/fetch-ffmpeg.mjs`"))
                .args(["-y", "-v", "error", "-f", "lavfi", "-i", "testsrc2=size=160x120:rate=30:duration=2"])
                .arg(&source)
                .output()
                .unwrap();
            assert!(out.status.success());
            // A project outlives the folder of its video: drop what an earlier run left for this path.
            let _ = std::fs::remove_file(project::project_path(&source));
            project::create(&source).unwrap();
            Folder(folder)
        }

        fn file(&self) -> PathBuf {
            project::project_path(&self.0.join("demo.mp4"))
        }

        fn on_disk(&self) -> Project {
            project::open(&self.file()).unwrap().project
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn an_edit_is_in_the_project_file_when_the_command_returns() {
        let f = Folder::new("saved");
        let added = add_clip(&f.file(), 0.5, 1.5).unwrap();
        assert_eq!(added.id, "c1");
        set_clip(&f.file(), "c1", Some("intro".into()), Some(0.25), None, Some(false)).unwrap();
        let bookmark = add_bookmark(&f.file(), 1.0).unwrap();
        set_bookmark(&f.file(), &bookmark.id, Some("look".into()), Some(1.25)).unwrap();

        let saved = f.on_disk();
        let clip = &saved.clips[0];
        assert_eq!((clip.name.as_str(), clip.in_point, clip.out_point, clip.export), ("intro", 0.25, 1.5, false));
        assert_eq!((saved.bookmarks[0].name.as_str(), saved.bookmarks[0].at), ("look", 1.25));

        remove_clip(&f.file(), "c1").unwrap();
        remove_bookmark(&f.file(), "b1").unwrap();
        let saved = f.on_disk();
        assert!(saved.clips.is_empty() && saved.bookmarks.is_empty());
    }

    #[test]
    fn edits_go_on_without_probing_the_source_again() {
        let f = Folder::new("known");
        add_clip(&f.file(), 0.5, 1.5).unwrap();
        // Probing the source is what takes the time, so a second edit must not need it.
        std::fs::remove_file(f.0.join("demo.mp4")).unwrap();
        set_clip(&f.file(), "c1", Some("kept".into()), None, None, None).unwrap();
        let saved: Project =
            serde_json::from_str(&std::fs::read_to_string(f.file()).unwrap()).unwrap();
        assert_eq!(saved.clips[0].name, "kept");
    }

    #[test]
    fn a_refused_edit_says_what_the_command_line_says_and_leaves_the_file_alone() {
        let f = Folder::new("refused");
        add_clip(&f.file(), 0.5, 1.5).unwrap();
        let before = std::fs::read_to_string(f.file()).unwrap();

        let too_short = set_clip(&f.file(), "c1", None, None, Some(0.55), None).err().unwrap();
        assert!(too_short.contains("a clip is at least 0.1 s long"), "{too_short}");
        let unnamed = set_clip(&f.file(), "c1", Some(" ".into()), None, None, None).err().unwrap();
        assert!(unnamed.contains("has no name"), "{unnamed}");
        let past_end = add_clip(&f.file(), 1.0, 9.0).err().unwrap();
        assert!(past_end.contains("source is"), "{past_end}");
        let unknown = remove_clip(&f.file(), "c9").err().unwrap();
        assert_eq!(unknown, "no clip with id c9");

        assert_eq!(std::fs::read_to_string(f.file()).unwrap(), before);
    }

    #[test]
    fn restoring_a_state_writes_it_back_through_the_same_rules() {
        let f = Folder::new("restore");
        let before = f.on_disk();
        add_clip(&f.file(), 0.5, 1.5).unwrap();
        let after = f.on_disk();

        restore(&f.file(), before.clone()).unwrap();
        assert_eq!(f.on_disk(), before);
        restore(&f.file(), after.clone()).unwrap();
        assert_eq!(f.on_disk(), after);

        let mut broken = after;
        broken.clips[0].out_point = 99.0;
        assert!(restore(&f.file(), broken).err().unwrap().contains("source is"));
        assert_eq!(f.on_disk().clips[0].out_point, 1.5);
    }

    #[test]
    fn settings_are_saved_for_the_project_and_for_a_clip_and_a_clip_can_give_them_back() {
        let f = Folder::new("settings");
        add_clip(&f.file(), 0.5, 1.5).unwrap();
        let crop = Crop { x: 0.1, y: 0.2, w: 0.5, h: 0.4 };

        let patch = Patch { format: Some(Format::Webp), width: Some(320), crop: Some(crop), ..Patch::default() };
        set_settings(&f.file(), None, patch).unwrap();
        let saved = f.on_disk();
        assert_eq!((saved.settings.format, saved.settings.width, saved.settings.crop), (Format::Webp, 320, Some(crop)));

        // A clip's own values replace the project's: no size target and no crop are choices too.
        let own = Patch { fps: Some(8), no_size_target: true, no_crop: true, ..Patch::default() };
        set_settings(&f.file(), Some("c1".into()), own).unwrap();
        let own = f.on_disk().clips[0].settings.clone();
        assert_eq!((own.fps, own.size_target_mb, own.crop), (Some(8), Some(None), Some(None)));
        assert_eq!(f.on_disk().settings.fps, 15, "the project's own fps is untouched");

        let back = Patch { reset: vec!["crop".into(), "size-target".into()], ..Patch::default() };
        set_settings(&f.file(), Some("c1".into()), back).unwrap();
        let own = f.on_disk().clips[0].settings.clone();
        assert_eq!((own.fps, own.size_target_mb, own.crop), (Some(8), None, None));
    }

    #[test]
    fn a_refused_settings_change_says_the_rule_and_leaves_the_file_alone() {
        let f = Folder::new("settings-refused");
        let before = std::fs::read_to_string(f.file()).unwrap();
        let zero = set_settings(&f.file(), None, Patch { width: Some(0), ..Patch::default() }).err().unwrap();
        assert!(zero.contains("width"), "{zero}");
        let outside = Crop { x: 0.6, y: 0.0, w: 0.6, h: 0.5 };
        let outside = set_settings(&f.file(), None, Patch { crop: Some(outside), ..Patch::default() }).err().unwrap();
        assert!(outside.contains("crop"), "{outside}");
        let unknown = set_settings(&f.file(), None, Patch { reset: vec!["colour".into()], ..Patch::default() }).err().unwrap();
        assert!(unknown.contains("setting must be"), "{unknown}");
        let nobody = set_settings(&f.file(), Some("c9".into()), Patch { fps: Some(5), ..Patch::default() }).err().unwrap();
        assert_eq!(nobody, "no clip with id c9");
        assert_eq!(std::fs::read_to_string(f.file()).unwrap(), before);
    }
}
