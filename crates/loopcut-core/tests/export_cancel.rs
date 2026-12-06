//! Cancelling an export stops FFmpeg and leaves no partial file behind.

use loopcut_core::export::{Progress, export};
use loopcut_core::ffmpeg::find_tool;
use loopcut_core::project::{self, Format, Overrides};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};

#[test]
fn cancelling_stops_the_encode_and_removes_the_partial_file() {
    let dir = std::env::temp_dir().join(format!("loopcut-cancel-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let source = dir.join("long.mp4");
    // Twenty seconds of 720p is far more than VP9 can encode before the first progress report.
    let made = Command::new(find_tool("ffmpeg").expect("ffmpeg not found"))
        .args(["-y", "-v", "error", "-f", "lavfi", "-i"])
        .arg("testsrc2=size=1280x720:rate=30:duration=20")
        .args([
            "-c:v",
            "libx264",
            "-preset",
            "ultrafast",
            "-pix_fmt",
            "yuv420p",
        ])
        .arg(&source)
        .output()
        .unwrap();
    assert!(
        made.status.success(),
        "{}",
        String::from_utf8_lossy(&made.stderr)
    );
    let mut loaded = project::create(&source).unwrap();
    loaded
        .project
        .add_clip(Some("long".into()), 0.0, 20.0, true);
    let slow = Overrides {
        format: Some(Format::Webm),
        width: Some(1280),
        fps: Some(30),
        ..Overrides::default()
    };

    let cancel = AtomicBool::new(false);
    let mut reported = Vec::new();
    let result = export(&loaded, None, &slow, None, &cancel, &mut |progress| {
        if let Progress::Encoding { .. } = progress {
            cancel.store(true, Ordering::Relaxed);
        }
        reported.push(matches!(progress, Progress::Finished { .. }));
    });

    let why = result.expect_err("a cancelled export is an error").0;
    assert!(why.contains("cancelled"), "{why}");
    assert!(
        reported.len() >= 2,
        "the encode was cancelled before it began"
    );
    assert!(
        !reported.contains(&true),
        "a cancelled clip is not finished"
    );
    let mut left: Vec<_> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    left.sort();
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(left, ["long.mp4", "long.mp4.loopcut.json"]);
}
