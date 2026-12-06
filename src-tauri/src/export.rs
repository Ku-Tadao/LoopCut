//! The window's export: the core's `export` run on a background thread, a progress event per
//! clip, a cancel that stops FFmpeg, and the same cancel if the app exits mid-export. One export
//! runs at a time.

use loopcut_core::export::{self, Exported, Progress};
use loopcut_core::project::{self, Clip, Loaded};
use serde::Serialize;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager, State};

/// How long exiting waits for FFmpeg to be stopped and its unfinished file deleted.
const STOP_WAIT: Duration = Duration::from_secs(3);

/// The export that is running, if any: the flag that cancels it.
#[derive(Default)]
pub struct Running {
    cancel: Mutex<Option<Arc<AtomicBool>>>,
    ended: Condvar,
}

impl Running {
    /// An export is about to start: the flag that cancels it, or why it cannot.
    fn begin(&self) -> Result<Arc<AtomicBool>, String> {
        let mut running = self.cancel.lock().unwrap();
        if running.is_some() {
            return Err("an export is already running".into());
        }
        let cancel = Arc::new(AtomicBool::new(false));
        *running = Some(cancel.clone());
        Ok(cancel)
    }

    /// The export has ended, cleaned up after itself.
    fn end(&self) {
        *self.cancel.lock().unwrap() = None;
        self.ended.notify_all();
    }

    /// Stops the export that is running; nothing if none is.
    pub fn cancel(&self) {
        if let Some(cancel) = &*self.cancel.lock().unwrap() {
            cancel.store(true, Ordering::Relaxed);
        }
    }

    /// `cancel`, then waits for FFmpeg to be gone and the unfinished file deleted: the app is
    /// exiting and nothing would clean up after it.
    pub fn cancel_and_wait(&self) {
        self.cancel();
        let running = self.cancel.lock().unwrap();
        let _ = self
            .ended
            .wait_timeout_while(running, STOP_WAIT, |r| r.is_some());
    }
}

/// How far the clip being exported has got.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
struct Told {
    clip_id: String,
    name: String,
    /// Which clip of `total`, counting from 1.
    index: usize,
    total: usize,
    percent: u32,
    /// 1, unless the size target made the clip start again.
    attempt: usize,
}

/// How an export ended: the files finished (they stay even if a later clip failed) and why it
/// stopped early, if it did.
#[derive(Serialize)]
pub struct Outcome {
    exported: Vec<Exported>,
    error: Option<String>,
    cancelled: bool,
}

/// Exports clip `clip`, or every clip whose export is on, calling `told` when the news changes.
fn run(
    loaded: &Loaded,
    clip: Option<&str>,
    cancel: &AtomicBool,
    told: &mut dyn FnMut(Told),
) -> Outcome {
    let mut last: Option<Told> = None;
    let mut place = (0, 0);
    let mut tell = |clip: &Clip, (index, total): (usize, usize), percent: u32, attempt: usize| {
        let news = Told {
            clip_id: clip.id.clone(),
            name: clip.name.clone(),
            index,
            total,
            percent,
            attempt,
        };
        if last.as_ref() != Some(&news) {
            last = Some(news.clone());
            told(news);
        }
    };
    let result = export::export(
        loaded,
        clip,
        &Default::default(),
        None,
        cancel,
        &mut |progress| match progress {
            Progress::Started { clip, index, total } => {
                place = (index, total);
                tell(clip, place, 0, 1);
            }
            Progress::Encoding {
                clip,
                fraction,
                attempt,
                ..
            } => tell(clip, place, (fraction * 100.0) as u32, attempt),
            Progress::Finished { clip, .. } => tell(clip, place, 100, 1),
        },
    );
    match result {
        Ok(exported) => Outcome {
            exported,
            error: None,
            cancelled: false,
        },
        Err(failed) => Outcome {
            exported: failed.exported,
            error: Some(failed.error.to_string()),
            cancelled: cancel.load(Ordering::Relaxed),
        },
    }
}

/// Marks the export as ended when dropped, so a failure on the way cannot leave the app
/// believing one still runs.
struct Ends(AppHandle);

impl Drop for Ends {
    fn drop(&mut self) {
        self.0.state::<Running>().end();
    }
}

/// Exports one clip, or every clip whose export is on (`clip` is none), beside the source, and
/// tells the window `export-progress` as it goes. Answers when it is done, with the files made and
/// the reason it stopped early, if it did; it fails only if it could not start.
#[tauri::command]
pub async fn export_clips(
    app: AppHandle,
    running: State<'_, Running>,
    path: PathBuf,
    clip: Option<String>,
) -> Result<Outcome, String> {
    let cancel = running.begin()?;
    let ends = Ends(app.clone());
    // FFmpeg takes seconds or more: not on the thread that runs the window.
    tauri::async_runtime::spawn_blocking(move || {
        let _ends = ends;
        let loaded = project::open(&path).map_err(|e| e.to_string())?;
        Ok(run(&loaded, clip.as_deref(), &cancel, &mut |told| {
            let _ = app.emit("export-progress", told);
        }))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Stops the export that is running: FFmpeg is killed and the unfinished file removed.
#[tauri::command]
pub fn cancel_export(running: State<Running>) {
    running.cancel();
}

#[cfg(test)]
mod tests {
    use super::*;
    use loopcut_core::ffmpeg::find_tool;
    use loopcut_core::project::{self, Loaded, SettingsChange};
    use std::path::PathBuf;

    /// A project over a generated 2 s source, in a temp folder removed on drop.
    struct Folder(PathBuf);

    impl Folder {
        fn new(label: &str) -> (Folder, Loaded) {
            let folder =
                std::env::temp_dir().join(format!("loopcut-export-{}-{label}", std::process::id()));
            let _ = std::fs::remove_dir_all(&folder);
            std::fs::create_dir_all(&folder).unwrap();
            let source = folder.join("demo.mp4");
            let out = std::process::Command::new(
                find_tool("ffmpeg").expect("run `node scripts/fetch-ffmpeg.mjs`"),
            )
            .args([
                "-y",
                "-v",
                "error",
                "-f",
                "lavfi",
                "-i",
                "testsrc2=size=160x120:rate=30:duration=2",
            ])
            .arg(&source)
            .output()
            .unwrap();
            assert!(out.status.success());
            // A project outlives the folder of its video: drop what an earlier run left for this path.
            let _ = std::fs::remove_file(project::project_path(&source));
            (Folder(folder), project::create(&source).unwrap())
        }

        /// What is in the folder besides the source and the project file.
        fn exports(&self) -> Vec<String> {
            let mut names: Vec<String> = std::fs::read_dir(&self.0)
                .unwrap()
                .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
                .filter(|n| !n.starts_with("demo.mp4"))
                .collect();
            names.sort();
            names
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn with_clips(loaded: Loaded, ranges: &[(f64, f64)]) -> Loaded {
        let ranges = ranges.to_vec();
        project::update_open(&loaded, |p| {
            for (i, o) in ranges {
                p.add_clip(None, i, o, true);
            }
            Ok(())
        })
        .unwrap()
        .0
    }

    #[test]
    fn a_clip_is_exported_beside_the_source_and_progress_is_told_per_clip() {
        let (f, loaded) = Folder::new("one");
        let loaded = with_clips(loaded, &[(0.5, 1.5), (0.0, 0.5)]);
        let mut told = Vec::new();
        let outcome = run(&loaded, Some("c1"), &AtomicBool::new(false), &mut |p| {
            told.push(p)
        });

        assert_eq!(outcome.error, None);
        assert!(!outcome.cancelled);
        assert_eq!(outcome.exported.len(), 1, "only the clip asked for");
        assert_eq!(f.exports(), ["demo-clip 1.gif"]);
        assert!(outcome.exported[0].bytes > 0 && outcome.exported[0].attempts == 1);
        let first = told.first().unwrap();
        assert_eq!(
            (
                first.clip_id.as_str(),
                first.name.as_str(),
                first.index,
                first.total,
                first.percent
            ),
            ("c1", "clip 1", 1, 1, 0)
        );
        assert_eq!(told.last().unwrap().percent, 100);
        assert!(
            told.windows(2).all(|w| w[0].percent <= w[1].percent),
            "progress only goes forward"
        );
        assert!(
            told.windows(2).all(|w| w[0] != w[1]),
            "the same news is not sent twice"
        );
    }

    #[test]
    fn export_all_writes_every_clip_whose_export_is_on_one_after_another() {
        let (f, loaded) = Folder::new("all");
        let loaded = with_clips(loaded, &[(0.0, 0.5), (0.5, 1.0), (1.0, 1.5)]);
        let loaded = project::update_open(&loaded, |p| {
            p.set_clip(
                "c2",
                project::ClipChange {
                    export: Some(false),
                    ..Default::default()
                },
            )
        })
        .unwrap()
        .0;
        let mut seen = Vec::new();
        let outcome = run(&loaded, None, &AtomicBool::new(false), &mut |p| {
            seen.push((p.index, p.total))
        });

        assert_eq!(outcome.error, None);
        assert_eq!(f.exports(), ["demo-clip 1.gif", "demo-clip 3.gif"]);
        assert!(seen.contains(&(2, 2)), "{seen:?}");
    }

    #[test]
    fn cancelling_stops_the_export_and_leaves_no_partial_file() {
        let (f, loaded) = Folder::new("cancel");
        let loaded = with_clips(loaded, &[(0.0, 1.0), (1.0, 2.0)]);
        let cancel = AtomicBool::new(false);
        // The user presses cancel as the first clip starts.
        let outcome = run(&loaded, None, &cancel, &mut |_| {
            cancel.store(true, Ordering::Relaxed)
        });

        assert!(outcome.cancelled);
        assert!(outcome.error.is_some());
        assert!(outcome.exported.is_empty());
        assert_eq!(f.exports(), Vec::<String>::new());
    }

    #[test]
    fn a_clip_that_misses_the_size_target_fails_with_the_cores_message_and_earlier_files_stay() {
        let (f, loaded) = Folder::new("target");
        let loaded = with_clips(loaded, &[(0.0, 1.0), (1.0, 2.0)]);
        let loaded = project::update_open(&loaded, |p| {
            p.set_settings(
                None,
                SettingsChange {
                    size_target_mb: Some(Some(0.0005)),
                    ..Default::default()
                },
            )?;
            p.set_settings(
                Some("c1"),
                SettingsChange {
                    size_target_mb: Some(None),
                    ..Default::default()
                },
            )
        })
        .unwrap()
        .0;
        let mut attempts = Vec::new();
        let outcome = run(&loaded, None, &AtomicBool::new(false), &mut |p| {
            attempts.push(p.attempt)
        });

        let error = outcome.error.expect("the second clip cannot be 500 bytes");
        assert!(
            error.contains("clip c2") && error.contains("cannot fit the 0.0005 MB size target"),
            "{error}"
        );
        assert!(!outcome.cancelled);
        assert_eq!(
            outcome.exported.len(),
            1,
            "the clip finished before the failure is reported"
        );
        assert_eq!(
            f.exports(),
            ["demo-clip 1.gif"],
            "the failed clip leaves no file"
        );
        assert!(
            attempts.iter().any(|a| *a > 1),
            "the retries were told: {attempts:?}"
        );
    }

    #[test]
    fn nothing_to_export_is_the_cores_message() {
        let (_f, loaded) = Folder::new("none");
        let outcome = run(&loaded, None, &AtomicBool::new(false), &mut |_| {});
        assert!(outcome.error.unwrap().contains("no clips to export"));
    }

    #[test]
    fn only_one_export_runs_at_a_time() {
        let running = Running::default();
        let first = running.begin().unwrap();
        assert_eq!(
            running.begin().err().unwrap(),
            "an export is already running"
        );
        running.end();
        assert!(running.begin().is_ok());
        assert!(!first.load(Ordering::Relaxed));
    }

    #[test]
    fn cancel_stops_the_export_that_runs_and_is_nothing_when_none_does() {
        let running = Running::default();
        running.cancel();
        let cancel = running.begin().unwrap();
        running.cancel();
        assert!(cancel.load(Ordering::Relaxed));
    }

    #[test]
    fn exiting_cancels_the_export_and_waits_until_it_has_cleaned_up() {
        let running = Arc::new(Running::default());
        let cancel = running.begin().unwrap();
        let cleaned = Arc::new(AtomicBool::new(false));
        let worker = {
            let (running, cleaned) = (running.clone(), cleaned.clone());
            std::thread::spawn(move || {
                while !cancel.load(Ordering::Relaxed) {
                    std::thread::sleep(Duration::from_millis(5));
                }
                // FFmpeg takes a moment to die and its partial file to go, as the real one does.
                std::thread::sleep(Duration::from_millis(200));
                cleaned.store(true, Ordering::Relaxed);
                running.end();
            })
        };
        running.cancel_and_wait();
        assert!(
            cleaned.load(Ordering::Relaxed),
            "exit returned before the export had cleaned up"
        );
        worker.join().unwrap();
    }
}
