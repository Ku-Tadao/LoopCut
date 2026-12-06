//! The window's preview copy of a source it cannot play: where it is written, which one is
//! current, and removing it. Making it is the core's job (`loopcut_core::preview`).

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, SystemTime};
use tauri::{AppHandle, Manager, State};

const FOLDER: &str = "loopcut-previews";

/// A copy this old belongs to a run that crashed: no source stays open that long.
const STALE: Duration = Duration::from_secs(24 * 60 * 60);

/// The copy that exists now, if any. There is at most one: it is the open source's.
#[derive(Default)]
pub struct Current(Mutex<Option<PathBuf>>);

impl Current {
    /// Makes `copy` the current one and deletes the one before it.
    fn replace(&self, copy: Option<PathBuf>) {
        let old = std::mem::replace(&mut *self.0.lock().unwrap(), copy);
        if let Some(old) = old {
            let _ = std::fs::remove_file(old);
        }
    }

    /// Deletes the current copy, when its source is closed or the app exits.
    pub fn discard(&self) {
        self.replace(None);
    }
}

/// Deletes the files in `dir` that were last written before `now - age`.
fn remove_older(dir: &Path, now: SystemTime, age: Duration) {
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let written = entry.metadata().and_then(|m| m.modified());
        if written.is_ok_and(|t| now.duration_since(t).is_ok_and(|old| old > age)) {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

/// Clears copies left by an earlier run that did not get to remove them.
pub fn clean_stale() {
    remove_older(&std::env::temp_dir().join(FOLDER), SystemTime::now(), STALE);
}

/// Makes a copy of `path` that the window can play, allows the window to play it, and returns
/// where it is. The copy before it, if any, is deleted.
#[tauri::command]
pub async fn make_preview(app: AppHandle, path: PathBuf) -> Result<PathBuf, String> {
    // FFmpeg takes seconds or more: not on the thread that runs the window.
    tauri::async_runtime::spawn_blocking(move || {
        static COUNT: AtomicU32 = AtomicU32::new(0);
        let dir = std::env::temp_dir().join(FOLDER);
        std::fs::create_dir_all(&dir)
            .map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
        let copy = dir.join(format!(
            "{}-{}.mp4",
            std::process::id(),
            COUNT.fetch_add(1, Ordering::Relaxed)
        ));
        loopcut_core::preview::make(&path, &copy).map_err(|e| e.to_string())?;
        crate::gui::grant(&app, &copy)?;
        app.state::<Current>().replace(Some(copy.clone()));
        Ok(copy)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn discard_preview(current: State<Current>) {
    current.discard();
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::File;

    fn folder(label: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "loopcut-preview-test-{}-{label}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn a_new_copy_deletes_the_one_before_it_and_discarding_deletes_the_last() {
        let dir = folder("replace");
        let (first, second) = (dir.join("1.mp4"), dir.join("2.mp4"));
        File::create(&first).unwrap();
        File::create(&second).unwrap();
        let current = Current::default();
        current.replace(Some(first.clone()));
        current.replace(Some(second.clone()));
        assert!(!first.exists() && second.exists());
        current.discard();
        assert!(!second.exists());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn only_copies_older_than_the_limit_are_cleaned_up_at_start() {
        let dir = folder("stale");
        let (old, fresh) = (dir.join("old.mp4"), dir.join("fresh.mp4"));
        let now = SystemTime::now();
        File::create(&old)
            .unwrap()
            .set_modified(now - Duration::from_secs(3 * 60 * 60))
            .unwrap();
        File::create(&fresh).unwrap();
        remove_older(&dir, now, Duration::from_secs(2 * 60 * 60));
        assert!(!old.exists() && fresh.exists());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_missing_folder_is_nothing_to_clean() {
        remove_older(
            &std::env::temp_dir().join("loopcut-no-such-folder"),
            SystemTime::now(),
            STALE,
        );
    }
}
