//! The window's edits. Each command is one core operation on the project file, written at once;
//! the window keeps nothing unsaved. The rules and their messages are the core's, the same ones
//! the command line shows.

use crate::gui::Opened;
use loopcut_core::project::{self, ClipChange, Project};
use serde::Serialize;
use std::path::Path;

/// The project after an add, and the id the new clip or bookmark was given.
#[derive(Serialize)]
pub struct Edited {
    id: String,
    #[serde(flatten)]
    opened: Opened,
}

/// Applies `change` to the project file at `path` through the core, which refuses what breaks a
/// rule and then leaves the file as it was.
fn apply<T>(
    path: &Path,
    change: impl FnOnce(&mut Project) -> loopcut_core::Result<T>,
) -> Result<(Opened, T), String> {
    project::update(path, change)
        .map(|(loaded, result)| (loaded.into(), result))
        .map_err(|e| e.to_string())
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
    use std::path::PathBuf;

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
            project::create(&source).unwrap();
            Folder(folder)
        }

        fn file(&self) -> PathBuf {
            self.0.join("demo.mp4.loopcut.json")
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
}
