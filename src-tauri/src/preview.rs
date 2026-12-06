//! The window's preview copy of a source it cannot play: where it is written, which one is
//! current, and removing it. Making it is the core's job (`loopcut_core::preview`).

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, SystemTime};
use tauri::{AppHandle, Manager, State};

const FOLDER: &str = "loopcut-previews";

/// A copy this old belongs to a run that crashed: no source stays open that long.
const STALE: Duration = Duration::from_secs(24 * 60 * 60);

/// How long exiting waits for FFmpeg to be stopped and its half-written copy deleted.
const STOP_WAIT: Duration = Duration::from_secs(3);

#[derive(Default)]
struct Copies {
    /// The finished copy, if any. It is the open source's.
    copy: Option<PathBuf>,
    /// The cancel flag of the newest copy being made.
    making: Option<Arc<AtomicBool>>,
    /// How many copies are being made, stopped ones that have not finished stopping included.
    running: u32,
}

/// The copy that exists now and the one being made. A copy is made for the open source only: when
/// another is opened, or the app exits, the one being made is stopped and the one made is deleted.
#[derive(Default)]
pub struct Current {
    copies: Mutex<Copies>,
    stopped: Condvar,
}

impl Current {
    /// A copy is about to be made: stops the one being made, deletes the one there is, and
    /// returns the flag that stops this one.
    fn begin(&self) -> Arc<AtomicBool> {
        let mut copies = self.copies.lock().unwrap();
        copies.stop();
        let cancel = Arc::new(AtomicBool::new(false));
        copies.making = Some(cancel.clone());
        copies.running += 1;
        cancel
    }

    /// The copy being made with `cancel` has ended, and `made` is where it was written if it
    /// worked. It becomes the current copy, unless it was stopped meanwhile: then it is deleted
    /// and this returns false.
    fn end(&self, cancel: &Arc<AtomicBool>, made: Option<PathBuf>) -> bool {
        let mut copies = self.copies.lock().unwrap();
        copies.running -= 1;
        if copies
            .making
            .as_ref()
            .is_some_and(|m| Arc::ptr_eq(m, cancel))
        {
            copies.making = None;
        }
        let current = !cancel.load(Ordering::Relaxed);
        if let Some(made) = made {
            if current {
                copies.copy = Some(made);
            } else {
                let _ = std::fs::remove_file(made);
            }
        }
        self.stopped.notify_all();
        current
    }

    /// Stops the copy being made and deletes the one made, when its source is closed.
    pub fn discard(&self) {
        self.copies.lock().unwrap().stop();
    }

    /// `discard`, then waits for FFmpeg to be gone and its partial file deleted: the app is exiting
    /// and nothing would clean up after it.
    pub fn discard_and_wait(&self) {
        let mut copies = self.copies.lock().unwrap();
        copies.stop();
        let _ = self
            .stopped
            .wait_timeout_while(copies, STOP_WAIT, |c| c.running > 0);
    }
}

impl Copies {
    fn stop(&mut self) {
        if let Some(making) = self.making.take() {
            making.store(true, Ordering::Relaxed);
        }
        if let Some(copy) = self.copy.take() {
            let _ = std::fs::remove_file(copy);
        }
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
/// where it is. The copy before it, if any, is deleted. Opening another source or exiting stops it.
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
        let current = app.state::<Current>();
        let cancel = current.begin();
        let made = loopcut_core::preview::make(&path, &copy, &cancel)
            .map_err(|e| e.to_string())
            .and_then(|()| crate::gui::grant(&app, &copy));
        if made.is_err() {
            let _ = std::fs::remove_file(&copy);
        }
        if !current.end(&cancel, made.is_ok().then(|| copy.clone())) {
            return Err("preview cancelled".into());
        }
        made.map(|()| copy)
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

    /// A file that stands for the copy `end` was handed.
    fn copy_in(dir: &Path, name: &str) -> PathBuf {
        let copy = dir.join(name);
        File::create(&copy).unwrap();
        copy
    }

    #[test]
    fn a_new_copy_deletes_the_one_before_it_and_discarding_deletes_the_last() {
        let dir = folder("replace");
        let current = Current::default();
        let first = copy_in(&dir, "1.mp4");
        let cancel = current.begin();
        assert!(current.end(&cancel, Some(first.clone())));
        assert!(first.exists());

        let second = copy_in(&dir, "2.mp4");
        let cancel = current.begin();
        assert!(
            !first.exists(),
            "the first copy outlived the next one's start"
        );
        assert!(current.end(&cancel, Some(second.clone())));
        current.discard();
        assert!(!second.exists());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_copy_being_made_is_stopped_when_another_source_is_opened_and_is_then_deleted() {
        let dir = folder("superseded");
        let current = Current::default();
        let slow = current.begin();
        let next = current.begin();
        assert!(slow.load(Ordering::Relaxed) && !next.load(Ordering::Relaxed));

        let stopped = copy_in(&dir, "slow.mp4");
        assert!(!current.end(&slow, Some(stopped.clone())));
        assert!(!stopped.exists());
        // The stopped one's end does not disturb the newer one.
        let wanted = copy_in(&dir, "next.mp4");
        assert!(current.end(&next, Some(wanted.clone())));
        assert!(wanted.exists());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn exiting_stops_the_copy_being_made_and_waits_until_it_has_gone() {
        let dir = folder("exit");
        let current = Arc::new(Current::default());
        let cancel = current.begin();
        let partial = copy_in(&dir, "partial.mp4");
        let maker = {
            let (current, partial) = (current.clone(), partial.clone());
            std::thread::spawn(move || {
                // FFmpeg takes a moment to die, as the real one does.
                while !cancel.load(Ordering::Relaxed) {
                    std::thread::sleep(Duration::from_millis(5));
                }
                std::thread::sleep(Duration::from_millis(200));
                let _ = std::fs::remove_file(&partial);
                current.end(&cancel, None);
            })
        };

        current.discard_and_wait();

        assert!(
            !partial.exists(),
            "exit returned before the partial copy was deleted"
        );
        maker.join().unwrap();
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
