//! The preview copy: a small H.264 MP4 the window can play when it cannot decode the source
//! itself (an unusual phone codec). It has the source's length and starts at 0, so a time marked
//! on it is a source time; exports never read it.

use crate::ffmpeg::{find_tool, no_window};
use crate::media::probe;
use crate::{Error, Result};
use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

/// Picture width of the copy, or the source's if that is narrower.
const WIDTH: u32 = 480;

/// Writes the preview copy of `source` to `out`, replacing a file already there. A long source
/// takes a while: when `cancel` is set FFmpeg is stopped and an error is returned. On failure,
/// cancelling included, no file is left.
pub fn make(source: &Path, out: &Path, cancel: &AtomicBool) -> Result<()> {
    let facts = probe(source)?;
    let ffmpeg = find_tool("ffmpeg").ok_or_else(|| {
        Error("ffmpeg not found: set LOOPCUT_FFMPEG_DIR or install FFmpeg".into())
    })?;
    // Absolute, so FFmpeg can never read a file name starting with "-" as an option.
    let absolute = |p: &Path| std::path::absolute(p).unwrap_or_else(|_| p.to_path_buf());
    let width = facts.width.min(WIDTH).max(2) & !1;
    let mut command = Command::new(ffmpeg);
    command
        .args(["-hide_banner", "-loglevel", "error", "-y", "-i"])
        .arg(absolute(source))
        // The source's length, even if its sound runs a little longer than its picture.
        .args(["-t", &format!("{:.3}", facts.length), "-map", "0:v:0"])
        .args(["-vf", &format!("scale={width}:-2,format=yuv420p")])
        .args(["-c:v", "libx264", "-preset", "veryfast", "-crf", "28"]);
    if facts.has_audio {
        command.args(["-map", "0:a:0", "-c:a", "aac", "-b:a", "96k"]);
    } else {
        command.arg("-an");
    }
    command.args(["-movflags", "+faststart"]).arg(absolute(out));
    command.stdin(Stdio::null()).stderr(Stdio::piped());
    no_window(&mut command);
    let result = run(command, cancel);
    if result.is_err() {
        let _ = std::fs::remove_file(out);
    }
    result
}

/// Runs FFmpeg to the end, or kills it when `cancel` is set.
fn run(mut command: Command, cancel: &AtomicBool) -> Result<()> {
    let mut child = command
        .spawn()
        .map_err(|e| Error(format!("cannot run ffmpeg: {e}")))?;
    let mut stderr = child.stderr.take().expect("stderr is piped");
    // A thread reads the pipe so FFmpeg never blocks on a full one.
    let errors = std::thread::spawn(move || {
        let mut text = String::new();
        let _ = stderr.read_to_string(&mut text);
        text
    });
    let wait = |e| Error(format!("cannot wait for ffmpeg: {e}"));
    let status = loop {
        if cancel.load(Ordering::Relaxed) {
            let _ = child.kill();
            child.wait().map_err(wait)?;
            return Err(Error("preview cancelled".into()));
        }
        match child.try_wait().map_err(wait)? {
            Some(status) => break status,
            None => std::thread::sleep(Duration::from_millis(50)),
        }
    };
    if status.success() {
        return Ok(());
    }
    let errors = errors.join().unwrap_or_default();
    let why = errors.lines().map(str::trim).rfind(|l| !l.is_empty());
    Err(Error(format!(
        "ffmpeg failed ({})",
        why.unwrap_or("no reason given")
    )))
}
