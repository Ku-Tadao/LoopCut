//! Drives the built `loopcut` binary through `export`, against sources that FFmpeg generates at
//! test time, and measures the files a user would get: their length, picture size and streams.
//! Output is always piped, so on Windows each call waits for the GUI-subsystem exe to finish.

use loopcut_core::ffmpeg::find_tool;
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU32, Ordering};

// ---- fixtures: 5 s, 30 fps colour test patterns ----------------------------------------------

struct Fixtures {
    /// 320x240 with sound.
    landscape: PathBuf,
    /// 320x240 without sound.
    silent: PathBuf,
    /// 180x320 as coded: a vertical video.
    vertical: PathBuf,
    /// The landscape video coded sideways: 320x240 plus "turn it 90 degrees", upright 240x320.
    rotated: PathBuf,
    /// 321x241 (4:4:4, the only way H.264 holds an odd size).
    odd: PathBuf,
    /// 320x240 with sound and heavy noise: hard to compress, so a small size target bites.
    busy: PathBuf,
}

/// A temp folder removed on drop.
struct TempDir(PathBuf);

impl TempDir {
    fn new() -> TempDir {
        static COUNT: AtomicU32 = AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!(
            "loopcut-export-{}-{}",
            std::process::id(),
            COUNT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&dir).unwrap();
        TempDir(dir)
    }
    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn ffmpeg(args: &[&str]) {
    let ffmpeg =
        find_tool("ffmpeg").expect("ffmpeg not found: run `node scripts/fetch-ffmpeg.mjs`");
    let out = Command::new(ffmpeg)
        .args(["-y", "-v", "error"])
        .args(args)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

fn fixtures() -> &'static Fixtures {
    static FIXTURES: OnceLock<Fixtures> = OnceLock::new();
    FIXTURES.get_or_init(|| {
        let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("export-fixtures");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let make = |size: &str, sound: bool, pix_fmt: &str, out: &Path| {
            let video = format!("testsrc2=size={size}:rate=30:duration=5");
            let mut args = vec!["-f", "lavfi", "-i", video.as_str()];
            if sound {
                args.extend(["-f", "lavfi", "-i", "sine=frequency=440:duration=5"]);
                args.extend(["-c:a", "aac"]);
            }
            args.extend([
                "-c:v",
                "libx264",
                "-pix_fmt",
                pix_fmt,
                out.to_str().unwrap(),
            ]);
            ffmpeg(&args);
        };
        let f = Fixtures {
            landscape: dir.join("landscape.mp4"),
            silent: dir.join("silent.mp4"),
            vertical: dir.join("vertical.mp4"),
            rotated: dir.join("rotated.mp4"),
            odd: dir.join("odd.mp4"),
            busy: dir.join("busy.mp4"),
        };
        ffmpeg(&[
            "-f",
            "lavfi",
            "-i",
            "testsrc2=size=320x240:rate=30:duration=4,noise=alls=40:allf=t+u",
            "-f",
            "lavfi",
            "-i",
            "sine=frequency=440:duration=4",
            "-c:v",
            "libx264",
            "-crf",
            "12",
            "-pix_fmt",
            "yuv420p",
            "-c:a",
            "aac",
            f.busy.to_str().unwrap(),
        ]);
        make("320x240", true, "yuv420p", &f.landscape);
        make("320x240", false, "yuv420p", &f.silent);
        make("180x320", true, "yuv420p", &f.vertical);
        make("321x241", false, "yuv444p", &f.odd);
        ffmpeg(&[
            "-display_rotation",
            "90",
            "-i",
            f.landscape.to_str().unwrap(),
            "-c",
            "copy",
            f.rotated.to_str().unwrap(),
        ]);
        f
    })
}

// ---- running the binary and measuring what it wrote ------------------------------------------

fn loopcut(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_loopcut"))
        .args(args)
        .output()
        .unwrap()
}

fn ok(args: &[&str]) -> String {
    let out = loopcut(args);
    assert!(
        out.status.success(),
        "loopcut {args:?} failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).into_owned()
}

/// stderr of a run that must fail: exactly one line.
fn refused(args: &[&str]) -> String {
    let out = loopcut(args);
    assert_eq!(out.status.code(), Some(1), "loopcut {args:?} should fail");
    assert!(out.stdout.is_empty());
    let why = String::from_utf8_lossy(&out.stderr).into_owned();
    assert_eq!(why.lines().count(), 1, "{why:?}");
    why
}

/// A copy of `fixture` in a folder of its own with a project for it, so exports do not meet.
fn workspace(fixture: &Path) -> (TempDir, String) {
    let dir = TempDir::new();
    let source = dir.path().join("demo.mp4");
    fs::copy(fixture, &source).unwrap();
    // A project outlives the folder of its video: drop what an earlier run left for this path.
    let _ = std::fs::remove_file(loopcut_core::project::project_path(&source));
    let source = source.to_str().unwrap().to_string();
    ok(&["init", &source]);
    (dir, source)
}

fn add_clip(source: &str, name: &str, from: &str, to: &str) {
    ok(&[
        "clip", "add", source, "--in", from, "--out", to, "--name", name,
    ]);
}

fn probe(file: &Path, entries: &str) -> Value {
    let out = Command::new(find_tool("ffprobe").unwrap())
        .args(["-v", "error", "-of", "json", "-show_entries", entries, "-i"])
        .arg(file)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}: {}",
        file.display(),
        String::from_utf8_lossy(&out.stderr)
    );
    serde_json::from_slice(&out.stdout).unwrap()
}

/// What a viewer of an exported file gets.
#[derive(Debug)]
struct Measured {
    seconds: f64,
    width: u32,
    height: u32,
    has_audio: bool,
}

/// FFmpeg cannot read animated WebP, so its picture size and frame durations come from the file.
fn measure_webp(file: &Path) -> Measured {
    let bytes = fs::read(file).unwrap();
    assert!(
        &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP",
        "not a WebP"
    );
    let le = |b: &[u8]| b.iter().rev().fold(0u32, |n, &x| (n << 8) | u32::from(x));
    let (mut at, mut millis, mut size, mut loops) = (12, 0, (0, 0), None);
    while at + 8 <= bytes.len() {
        let len = le(&bytes[at + 4..at + 8]) as usize;
        let body = &bytes[at + 8..at + 8 + len];
        match &bytes[at..at + 4] {
            b"VP8X" => size = (le(&body[4..7]) + 1, le(&body[7..10]) + 1),
            b"ANIM" => loops = Some(le(&body[4..6])),
            b"ANMF" => millis += le(&body[12..15]),
            _ => {}
        }
        at += 8 + len + len % 2;
    }
    assert_eq!(loops, Some(0), "an animated WebP must loop forever");
    Measured {
        seconds: f64::from(millis) / 1000.0,
        width: size.0,
        height: size.1,
        has_audio: false,
    }
}

fn measure(file: &Path) -> Measured {
    if file.extension().is_some_and(|e| e == "webp") {
        return measure_webp(file);
    }
    let json = probe(file, "format=duration:stream=codec_type,width,height");
    let streams = json["streams"].as_array().unwrap();
    let video = streams.iter().find(|s| s["codec_type"] == "video").unwrap();
    Measured {
        seconds: json["format"]["duration"]
            .as_str()
            .unwrap()
            .parse()
            .unwrap(),
        width: video["width"].as_u64().unwrap() as u32,
        height: video["height"].as_u64().unwrap() as u32,
        has_audio: streams.iter().any(|s| s["codec_type"] == "audio"),
    }
}

/// The files in `dir` other than the source and its project.
fn names(dir: &Path) -> Vec<String> {
    let mut names: Vec<_> = fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|n| !n.starts_with("demo.mp4"))
        .collect();
    names.sort();
    names
}

fn assert_length(file: &Path, expected: f64, fps: f64) {
    let got = measure(file).seconds;
    assert!(
        (got - expected).abs() <= 1.0 / fps,
        "{}: {got} s, expected {expected} s within one frame at {fps} fps",
        file.display()
    );
}

// ---- the tests -------------------------------------------------------------------------------

#[test]
fn every_format_exports_a_file_as_long_as_the_clip() {
    let (dir, source) = workspace(&fixtures().landscape);
    add_clip(&source, "intro", "1.1", "3.6");
    for format in ["gif", "webp", "webm", "mp4"] {
        ok(&["export", &source, "--format", format, "--fps", "15"]);
        let file = dir.path().join(format!("demo-intro.{format}"));
        assert!(file.is_file(), "{format} was not written beside the source");
        assert_length(&file, 2.5, 15.0);
        // 320 wide is the source's width: the default width of 480 is not an upscale.
        let m = measure(&file);
        assert_eq!((m.width, m.height), (320, 240), "{format}");
        fs::remove_file(&file).unwrap();
    }
}

#[test]
fn width_keeps_the_shape_and_is_never_upscaled_and_fps_is_capped_at_the_sources() {
    let (dir, source) = workspace(&fixtures().vertical);
    add_clip(&source, "tall", "0", "2");
    ok(&[
        "export", &source, "--format", "mp4", "--width", "90", "--fps", "60",
    ]);
    let narrow = measure(&dir.path().join("demo-tall.mp4"));
    assert_eq!((narrow.width, narrow.height), (90, 160));
    ok(&["export", &source, "--format", "mp4", "--width", "1000"]);
    let wide = measure(&dir.path().join("demo-tall-2.mp4"));
    assert_eq!((wide.width, wide.height), (180, 320));
    // 60 fps was asked for from a 30 fps source: 2 s is 60 frames, not 120.
    let json = probe(
        &dir.path().join("demo-tall.mp4"),
        "stream=nb_frames,codec_type",
    );
    let video = &json["streams"][0];
    assert_eq!(video["nb_frames"], "60", "{video}");
}

#[test]
fn rotated_phone_video_exports_upright_in_every_format() {
    let (dir, source) = workspace(&fixtures().rotated);
    add_clip(&source, "up", "0.5", "2.5");
    for format in ["gif", "webp", "webm", "mp4"] {
        ok(&["export", &source, "--format", format]);
        let m = measure(&dir.path().join(format!("demo-up.{format}")));
        assert_eq!((m.width, m.height), (240, 320), "{format} is not upright");
    }
}

#[test]
fn crop_is_a_fraction_of_the_upright_picture() {
    let (dir, source) = workspace(&fixtures().rotated);
    add_clip(&source, "band", "0", "1");
    // The upright picture is 240x320: the top half is 240x160. On the coded 320x240 picture the
    // same fractions would give 320x120.
    ok(&["export", &source, "--format", "mp4", "--crop", "0,0,1,0.5"]);
    let m = measure(&dir.path().join("demo-band.mp4"));
    assert_eq!((m.width, m.height), (240, 160));
    // The kept part is never upscaled: 0.5 of 240 is 120 wide however much is asked for.
    ok(&[
        "export",
        &source,
        "--format",
        "webm",
        "--crop",
        "0.1,0.1,0.5,0.5",
        "--width",
        "1000",
    ]);
    let m = measure(&dir.path().join("demo-band.webm"));
    assert_eq!((m.width, m.height), (120, 160));
}

#[test]
fn a_source_with_odd_picture_dimensions_exports_in_every_format() {
    let (dir, source) = workspace(&fixtures().odd);
    add_clip(&source, "odd", "0", "2");
    for format in ["gif", "webp", "webm", "mp4"] {
        ok(&["export", &source, "--format", format, "--width", "999"]);
        let file = dir.path().join(format!("demo-odd.{format}"));
        let m = measure(&file);
        assert!(
            m.width.is_multiple_of(2) && m.height.is_multiple_of(2),
            "{format}: {m:?}"
        );
        assert!(m.width >= 320 && m.height >= 240, "{format}: {m:?}");
        assert_length(&file, 2.0, 15.0);
    }
}

#[test]
fn sound_is_kept_only_for_webm_and_mp4_when_on_and_when_the_source_has_it() {
    let (dir, with_sound) = workspace(&fixtures().landscape);
    add_clip(&with_sound, "s", "0", "2");
    let audible = |name: &str| measure(&dir.path().join(name)).has_audio;
    // Sound is off in a new project.
    ok(&["export", &with_sound, "--format", "mp4"]);
    assert!(!audible("demo-s.mp4"));
    ok(&["export", &with_sound, "--format", "mp4", "--audio"]);
    assert!(audible("demo-s-2.mp4"));
    ok(&["export", &with_sound, "--format", "webm", "--audio"]);
    assert!(audible("demo-s.webm"));
    // The project's own switch applies when no override is given.
    ok(&["settings", "set", &with_sound, "--format", "mp4", "--audio"]);
    ok(&["export", &with_sound]);
    assert!(audible("demo-s-3.mp4"));
    ok(&["export", &with_sound, "--no-audio"]);
    assert!(!audible("demo-s-4.mp4"));
    // GIF and WebP have no sound track to keep.
    ok(&["export", &with_sound, "--format", "gif", "--audio"]);
    ok(&["export", &with_sound, "--format", "webp", "--audio"]);
    assert!(!audible("demo-s.gif") && !audible("demo-s.webp"));

    let (dir, silent) = workspace(&fixtures().silent);
    add_clip(&silent, "q", "0", "2");
    for format in ["mp4", "webm"] {
        ok(&["export", &silent, "--format", format, "--audio"]);
        let file = dir.path().join(format!("demo-q.{format}"));
        assert!(
            !measure(&file).has_audio,
            "{format} of a silent source has sound"
        );
        assert_length(&file, 2.0, 30.0);
    }
}

#[test]
fn a_clips_own_settings_replace_the_projects_and_clips_switched_off_are_skipped() {
    let (dir, source) = workspace(&fixtures().landscape);
    add_clip(&source, "one", "0", "1");
    add_clip(&source, "two", "1", "2");
    add_clip(&source, "three", "2", "3");
    ok(&[
        "settings", "set", &source, "--format", "webp", "--width", "100",
    ]);
    ok(&[
        "settings", "set", &source, "--clip", "c2", "--format", "gif", "--width", "200",
    ]);
    ok(&["clip", "set", &source, "c3", "--no-export"]);
    ok(&["export", &source]);
    assert_eq!(names(dir.path()), ["demo-one.webp", "demo-two.gif"]);
    assert_eq!(measure(&dir.path().join("demo-one.webp")).width, 100);
    assert_eq!(measure(&dir.path().join("demo-two.gif")).width, 200);
}

#[test]
fn one_run_overrides_beat_the_project_and_the_clip_and_leave_the_project_file_alone() {
    let (dir, source) = workspace(&fixtures().landscape);
    add_clip(&source, "one", "0", "1");
    ok(&[
        "settings",
        "set",
        &source,
        "--clip",
        "c1",
        "--format",
        "gif",
        "--crop",
        "0,0,0.5,0.5",
    ]);
    let project = loopcut_core::project::project_path(Path::new(&source));
    let before = fs::read(&project).unwrap();
    let out = dir.path().join("elsewhere");
    ok(&[
        "export",
        &source,
        "--format",
        "mp4",
        "--width",
        "100",
        "--fps",
        "10",
        "--no-crop",
        "--out",
        out.to_str().unwrap(),
    ]);
    assert_eq!(fs::read(&project).unwrap(), before);
    // The folder is made on demand; nothing lands beside the source.
    assert_eq!(names(&out), ["demo-one.mp4"]);
    assert_eq!(names(dir.path()), ["elsewhere"]);
    let m = measure(&out.join("demo-one.mp4"));
    assert_eq!((m.width, m.height), (100, 76)); // no crop: the whole 4:3 picture, height made even
}

#[test]
fn nothing_is_overwritten_and_unsafe_characters_are_replaced() {
    let (dir, source) = workspace(&fixtures().silent);
    add_clip(&source, "a/b: c?", "0", "1");
    ok(&["export", &source]);
    let first = dir.path().join("demo-a_b_ c_.gif");
    let bytes = fs::read(&first).unwrap();
    ok(&["export", &source]);
    ok(&["export", &source]);
    assert_eq!(
        names(dir.path()),
        [
            "demo-a_b_ c_-2.gif",
            "demo-a_b_ c_-3.gif",
            "demo-a_b_ c_.gif"
        ]
    );
    assert_eq!(fs::read(&first).unwrap(), bytes);
}

#[test]
fn one_clip_can_be_exported_alone_and_the_result_is_reported_as_json() {
    let (dir, source) = workspace(&fixtures().silent);
    add_clip(&source, "one", "0", "1");
    add_clip(&source, "two", "1", "2");
    let out = ok(&["export", &source, "--clip", "c2", "--json"]);
    let report: Value = serde_json::from_str(&out).unwrap();
    let files = report["exported"].as_array().unwrap();
    assert_eq!(files.len(), 1);
    assert_eq!(files[0]["clip"], "c2");
    assert_eq!(
        Path::new(files[0]["file"].as_str().unwrap()),
        dir.path().join("demo-two.gif")
    );
    assert_eq!(names(dir.path()), ["demo-two.gif"]);
    // A clip asked for by id is exported even with its switch off.
    ok(&["clip", "set", &source, "c1", "--no-export"]);
    ok(&["export", &source, "--clip", "c1"]);
    assert!(dir.path().join("demo-one.gif").is_file());
}

#[test]
fn text_output_names_each_file_written() {
    let (dir, source) = workspace(&fixtures().silent);
    add_clip(&source, "one", "0", "1");
    let out = ok(&["export", &source]);
    assert!(out.contains("c1") && out.contains("demo-one.gif"), "{out}");
    assert!(dir.path().join("demo-one.gif").is_file());
}

#[test]
fn bad_requests_fail_with_one_line_and_write_nothing() {
    let (dir, source) = workspace(&fixtures().silent);
    assert!(refused(&["export", &source]).contains("no clips"));
    add_clip(&source, "one", "0", "1");
    assert!(refused(&["export", &source, "--clip", "c9"]).contains("c9"));
    assert!(refused(&["export", &source, "--width", "0"]).contains("width"));
    assert!(refused(&["export", &source, "--crop", "0.5,0.5,0.9,0.9"]).contains("crop"));
    ok(&["clip", "set", &source, "c1", "--no-export"]);
    assert!(refused(&["export", &source]).contains("no clips"));
    assert!(names(dir.path()).is_empty());
}

#[test]
fn a_bare_relative_source_name_starting_with_a_dash_exports_beside_it() {
    let dir = TempDir::new();
    fs::copy(&fixtures().silent, dir.path().join("-x.mp4")).unwrap();
    // Run from the source's folder with the name as typed: it has no folder part to make absolute.
    let in_dir = |args: &[&str]| {
        let out = Command::new(env!("CARGO_BIN_EXE_loopcut"))
            .current_dir(dir.path())
            .args(args)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "loopcut {args:?} failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    };
    in_dir(&["init", "--", "-x.mp4"]);
    in_dir(&[
        "clip", "add", "--in", "0", "--out", "1", "--name", "a", "--", "-x.mp4",
    ]);
    in_dir(&["export", "--", "-x.mp4"]);
    assert!(dir.path().join("-x-a.gif").is_file());
}

// ---- size target -----------------------------------------------------------------------------

fn bytes_in(mb: f64) -> u64 {
    (mb * 1_000_000.0) as u64
}

/// Exports with `--json` and returns the one file written, as reported.
fn export_one(source: &str, args: &[&str]) -> Value {
    let mut all = vec!["export", source, "--json"];
    all.extend(args);
    let report: Value = serde_json::from_str(&ok(&all)).unwrap();
    let files = report["exported"].as_array().unwrap();
    assert_eq!(files.len(), 1, "{report}");
    files[0].clone()
}

#[test]
fn every_format_comes_out_at_or_under_the_size_target() {
    let (dir, source) = workspace(&fixtures().busy);
    add_clip(&source, "hard", "0.5", "3.5");
    // Each target is well below what the clip needs at full quality, so every format has to work.
    // WebM's is the least tight: it can need most of the attempts, and a slower machine may need one more.
    for (format, mb) in [("gif", 0.5), ("webp", 0.3), ("webm", 0.2), ("mp4", 0.12)] {
        let target = mb.to_string();
        let done = export_one(
            &source,
            &["--format", format, "--audio", "--size-target", &target],
        );
        let file = PathBuf::from(done["file"].as_str().unwrap());
        let size = fs::metadata(&file).unwrap().len();
        assert!(
            size <= bytes_in(mb),
            "{format}: {size} bytes is over {mb} MB"
        );
        assert_eq!(
            done["bytes"], size,
            "{format}: the reported size is the file's"
        );
        // The first encode is at full quality, which is far over every target here.
        assert!(done["attempts"].as_u64().unwrap() > 1, "{format}: {done}");
        // The cut itself is unharmed: 3 s, within one frame of the lowest frame rate tried.
        assert_length(&file, 3.0, 8.0);
        fs::remove_file(&file).unwrap();
    }
    assert!(names(dir.path()).is_empty());
}

#[test]
fn a_clip_that_already_fits_is_encoded_once_at_full_quality() {
    let (_dir, source) = workspace(&fixtures().busy);
    add_clip(&source, "easy", "0", "2");
    for format in ["gif", "webp", "webm", "mp4"] {
        // The project's own size target is 10 MB: far above what 2 s at 320x240 comes to.
        let with_target = export_one(&source, &["--format", format]);
        let without = export_one(&source, &["--format", format, "--no-size-target"]);
        assert_eq!(with_target["attempts"], 1, "{format}: {with_target}");
        assert_eq!(without["attempts"], 1);
        let (a, b) = (with_target["encode"].clone(), without["encode"].clone());
        assert_eq!(a["width"], 320, "{format}: not scaled down");
        assert_eq!(a["fps"], 15.0, "{format}: frame rate kept");
        // The same settings, with no bitrate ceiling, and so the same file as with no target.
        assert_eq!(a, b, "{format}");
        assert_eq!(with_target["bytes"], without["bytes"], "{format}");
    }
}

#[test]
fn a_clip_that_cannot_fit_fails_naming_the_clip_and_the_target_and_leaves_no_file() {
    let (dir, source) = workspace(&fixtures().busy);
    add_clip(&source, "hopeless", "0", "1.5");
    let project = loopcut_core::project::project_path(Path::new(&source));
    let before = fs::read(&project).unwrap();
    for format in ["gif", "webp", "webm", "mp4"] {
        let why = refused(&[
            "export",
            &source,
            "--json",
            "--format",
            format,
            "--audio",
            "--size-target",
            "0.001",
        ]);
        assert!(
            why.contains("c1") && why.contains("hopeless"),
            "{format}: the clip is not named: {why}"
        );
        assert!(
            why.contains("0.001 MB") && why.contains("size target"),
            "{format}: the target is not named: {why}"
        );
        assert!(
            names(dir.path()).is_empty(),
            "{format} left {:?}",
            names(dir.path())
        );
    }
    assert_eq!(fs::read(&project).unwrap(), before);
}

#[test]
fn a_miss_keeps_the_files_of_the_clips_that_fit_and_the_target_can_be_set_per_clip_or_dropped() {
    let (dir, source) = workspace(&fixtures().busy);
    add_clip(&source, "fine", "0", "1");
    add_clip(&source, "tight", "1", "3");
    ok(&[
        "settings",
        "set",
        &source,
        "--clip",
        "c2",
        "--size-target",
        "0.001",
    ]);
    let out = loopcut(&["export", &source, "--json"]);
    assert_eq!(out.status.code(), Some(1));
    let report: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(report["exported"].as_array().unwrap().len(), 1);
    assert!(String::from_utf8_lossy(&out.stderr).contains("c2"));
    assert_eq!(names(dir.path()), ["demo-fine.gif"]);
    // One run can drop the target, whatever the clip and the project say.
    ok(&["settings", "set", &source, "--size-target", "0.001"]);
    ok(&["export", &source, "--clip", "c2", "--no-size-target"]);
    assert!(dir.path().join("demo-tight.gif").is_file());
    // ... or replace it, and neither changes the project file.
    ok(&["export", &source, "--clip", "c2", "--size-target", "5"]);
    assert!(dir.path().join("demo-tight-2.gif").is_file());
    let shown = ok(&["show", &source, "--json"]);
    let project: Value = serde_json::from_str(&shown).unwrap();
    assert_eq!(project["project"]["settings"]["sizeTargetMb"], 0.001);
}

#[test]
fn text_output_says_when_an_export_is_retried_and_with_what() {
    let (_dir, source) = workspace(&fixtures().busy);
    add_clip(&source, "hard", "0", "3");
    let out = ok(&["export", &source, "--size-target", "0.3"]);
    assert!(out.contains("over the size target"), "{out}");
    assert!(out.contains("attempt 2"), "{out}");
    assert!(out.contains("wrote") && out.contains("MB"), "{out}");
}
