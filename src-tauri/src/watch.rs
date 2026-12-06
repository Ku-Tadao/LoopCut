//! Watches the project file and reports each change, however it was made: the command line, an
//! agent, a text editor. One save makes several file events, so they are debounced into one report.

use loopcut_core::project::{self, Loaded};
use loopcut_core::{Error, Result};
use notify_debouncer_mini::notify::{RecommendedWatcher, RecursiveMode};
use notify_debouncer_mini::{DebounceEventResult, DebouncedEventBatch, Debouncer, new_debouncer};
use std::path::Path;
use std::time::Duration;

/// Quiet time that ends one save. Short enough that a change shows within a second.
const SETTLE: Duration = Duration::from_millis(150);

/// Keeps watching until dropped.
pub type Watching = Debouncer<RecommendedWatcher>;

/// Calls `report` with the project read afresh each time the file of `opened` changes, or with why
/// it cannot be read (hand-broken, deleted). The folder is watched, not the file, because saves
/// replace the file with a renamed temporary one.
pub fn watch(
    opened: &Loaded,
    report: impl Fn(Result<Loaded>) + Send + 'static,
) -> Result<Watching> {
    let project_file = opened.path.as_path();
    // The last project that read fine: a reload reuses its source facts instead of probing again.
    let mut last = opened.clone();
    let file = project_file.to_path_buf();
    let name = file.file_name().map(ToOwned::to_owned).unwrap_or_default();
    let folder = file.parent().unwrap_or(Path::new(".")).to_path_buf();
    let mut watching = new_debouncer(SETTLE, move |result: DebounceEventResult| {
        let ours = match result {
            Ok(DebouncedEventBatch::Events(events)) => events.iter().any(|e| {
                e.path
                    .file_name()
                    .is_some_and(|n| n.eq_ignore_ascii_case(&name))
            }),
            // Events were missed, so anything may have changed.
            Ok(_) => true,
            Err(_) => false,
        };
        if ours {
            let result = project::reload(&last);
            if let Ok(loaded) = &result {
                last = loaded.clone();
            }
            report(result);
        }
    })
    .map_err(|e| Error(format!("cannot watch {}: {e}", project_file.display())))?;
    watching
        .watcher()
        .watch(&folder, RecursiveMode::NonRecursive)
        .map_err(|e| Error(format!("cannot watch {}: {e}", folder.display())))?;
    Ok(watching)
}

#[cfg(test)]
mod tests {
    use super::*;
    use loopcut_core::ffmpeg::find_tool;
    use std::sync::mpsc::{Receiver, channel};
    use std::time::Instant;

    /// A watched project over a generated 2 s source, in a temp folder removed on drop.
    struct Watched {
        folder: std::path::PathBuf,
        source: std::path::PathBuf,
        reports: Receiver<Result<Loaded>>,
        _watching: Watching,
    }

    impl Watched {
        fn new(label: &str) -> Watched {
            let folder =
                std::env::temp_dir().join(format!("loopcut-watch-{}-{label}", std::process::id()));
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
            let loaded = project::create(&source).unwrap();
            let (send, reports) = channel();
            let _watching = watch(&loaded, move |r| {
                let _ = send.send(r);
            })
            .unwrap();
            Watched {
                folder,
                source,
                reports,
                _watching,
            }
        }

        /// The first report within a second of now that satisfies `wanted`.
        fn report_where(&self, wanted: impl Fn(&Result<Loaded>) -> bool) -> Option<Result<Loaded>> {
            let deadline = Instant::now() + Duration::from_secs(1);
            while let Some(left) = deadline.checked_duration_since(Instant::now()) {
                match self.reports.recv_timeout(left) {
                    Ok(report) if wanted(&report) => return Some(report),
                    Ok(_) => {}
                    Err(_) => return None,
                }
            }
            None
        }
    }

    impl Drop for Watched {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.folder);
        }
    }

    #[test]
    fn a_change_made_from_outside_is_reported_within_a_second() {
        let w = Watched::new("edit");
        project::update(&w.source, |p| Ok(p.add_clip(None, 0.5, 1.5, true))).unwrap();
        let report = w.report_where(|r| r.as_ref().is_ok_and(|l| l.project.clips.len() == 1));
        assert!(
            report.is_some(),
            "no report of the new clip within a second"
        );
    }

    #[test]
    fn a_project_broken_by_hand_is_reported_as_a_message() {
        let w = Watched::new("broken");
        std::fs::write(project::project_path(&w.source), "{ not json").unwrap();
        let report = w
            .report_where(|r| r.is_err())
            .expect("no report within a second");
        assert!(
            report
                .unwrap_err()
                .to_string()
                .contains("not a valid LoopCut project")
        );
    }

    #[test]
    fn other_files_in_the_folder_are_not_reported() {
        let w = Watched::new("other");
        // macOS replays the events of creating the project, just before watching began.
        while w.reports.recv_timeout(Duration::from_millis(500)).is_ok() {}
        std::fs::write(w.folder.join("notes.txt"), "hello").unwrap();
        assert!(w.report_where(|_| true).is_none());
    }
}
