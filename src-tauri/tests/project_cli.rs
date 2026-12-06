//! Drives the built `loopcut` binary through the project commands, against sources that FFmpeg
//! generates at test time, and checks the project file and the output a user would see.
//! Output is always piped, so on Windows each call waits for the GUI-subsystem exe to finish.

use loopcut_core::ffmpeg::find_tool;
use serde_json::{Value, json};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU32, Ordering};

// ---- fixtures: 5 s, 320x240, 30 fps colour test pattern -------------------------------------

struct Fixtures {
    with_sound: PathBuf,
    silent: PathBuf,
    rotated: PathBuf,
    /// An mp3 with a picture attached as its cover: audio that has a "video" stream.
    cover_art: PathBuf,
    /// One still picture.
    still: PathBuf,
}

/// A temp folder removed on drop.
struct TempDir(PathBuf);

impl TempDir {
    fn new() -> TempDir {
        static COUNT: AtomicU32 = AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!(
            "loopcut-test-{}-{}",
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

fn ffmpeg(args: &[&std::ffi::OsStr]) {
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
        // Cargo's scratch folder for integration tests, wiped on `cargo clean`. A static is never
        // dropped, so the fixtures cannot live in a `TempDir`; each run starts from an empty folder.
        let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("fixtures");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let (with_sound, silent, rotated, cover_art, still) = (
            dir.join("with-sound.mp4"),
            dir.join("silent.mp4"),
            dir.join("rotated.mp4"),
            dir.join("cover-art.mp3"),
            dir.join("still.jpg"),
        );
        let video = "testsrc2=size=320x240:rate=30:duration=5";
        let encode = |extra: &[&str], out: &Path| {
            let mut args: Vec<&std::ffi::OsStr> = vec![
                "-f".as_ref(),
                "lavfi".as_ref(),
                "-i".as_ref(),
                video.as_ref(),
            ];
            args.extend(extra.iter().map(|s| std::ffi::OsStr::new(*s)));
            args.extend([
                "-c:v".as_ref(),
                "libx264".as_ref(),
                "-pix_fmt".as_ref(),
                "yuv420p".as_ref(),
                out.as_os_str(),
            ]);
            ffmpeg(&args);
        };
        encode(
            &[
                "-f",
                "lavfi",
                "-i",
                "sine=frequency=440:duration=5",
                "-c:a",
                "aac",
            ],
            &with_sound,
        );
        encode(&[], &silent);
        // Phone rotation: the same picture with a display matrix saying "turn it 90 degrees".
        ffmpeg(&[
            "-display_rotation".as_ref(),
            "90".as_ref(),
            "-i".as_ref(),
            silent.as_os_str(),
            "-c".as_ref(),
            "copy".as_ref(),
            rotated.as_os_str(),
        ]);
        let picture = "testsrc2=size=64x64:rate=1:duration=1";
        ffmpeg(&[
            "-f".as_ref(),
            "lavfi".as_ref(),
            "-i".as_ref(),
            picture.as_ref(),
            "-frames:v".as_ref(),
            "1".as_ref(),
            still.as_os_str(),
        ]);
        ffmpeg(&[
            "-f".as_ref(),
            "lavfi".as_ref(),
            "-i".as_ref(),
            "sine=frequency=440:duration=3".as_ref(),
            "-i".as_ref(),
            still.as_os_str(),
            "-map".as_ref(),
            "0".as_ref(),
            "-map".as_ref(),
            "1".as_ref(),
            "-c:a".as_ref(),
            "libmp3lame".as_ref(),
            "-c:v".as_ref(),
            "mjpeg".as_ref(),
            "-disposition:v".as_ref(),
            "attached_pic".as_ref(),
            cover_art.as_os_str(),
        ]);
        Fixtures {
            with_sound,
            silent,
            rotated,
            cover_art,
            still,
        }
    })
}

// ---- a temp folder holding a copy of one source ---------------------------------------------

struct Sandbox {
    dir: TempDir,
    source: PathBuf,
}

struct Run {
    code: i32,
    stdout: String,
    stderr: String,
}

impl Sandbox {
    fn with(source: &Path) -> Sandbox {
        let dir = TempDir::new();
        let copy = dir.path().join("demo.mp4");
        fs::copy(source, &copy).unwrap();
        // A project outlives the folder of its video: drop what an earlier run left for this path.
        let _ = std::fs::remove_file(loopcut_core::project::project_path(&copy));
        Sandbox { dir, source: copy }
    }
    fn new() -> Sandbox {
        Sandbox::with(&fixtures().with_sound)
    }
    /// A sandbox that already has a project.
    fn started() -> Sandbox {
        let s = Sandbox::new();
        s.ok(&["init", s.source_arg()]);
        s
    }
    fn source_arg(&self) -> &str {
        self.source.to_str().unwrap()
    }
    fn project_path(&self) -> PathBuf {
        loopcut_core::project::project_path(&self.source)
    }
    /// Puts `text` where the project is kept, its `"demo.mp4"` made the source's full path as a
    /// project there has it.
    fn plant(&self, text: &str) {
        let path = self.project_path();
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        let source = serde_json::to_string(self.source_arg()).unwrap();
        fs::write(path, text.replace("\"demo.mp4\"", &source)).unwrap();
    }
    fn planted(&self) -> String {
        let source = serde_json::to_string(self.source_arg()).unwrap();
        fs::read_to_string(self.project_path())
            .unwrap()
            .replace(&source, "\"demo.mp4\"")
    }
    fn project_arg(&self) -> String {
        self.project_path().to_str().unwrap().to_string()
    }
    fn project_bytes(&self) -> Vec<u8> {
        fs::read(self.project_path()).unwrap()
    }
    fn project(&self) -> Value {
        serde_json::from_slice(&self.project_bytes()).unwrap()
    }
    fn run(&self, args: &[&str]) -> Run {
        let out = Command::new(env!("CARGO_BIN_EXE_loopcut"))
            .args(args)
            .output()
            .unwrap();
        Run {
            code: out.status.code().unwrap_or(-1),
            stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
            stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
        }
    }
    /// Runs a command that must fail because there is no project, and returns the command line
    /// the message suggests.
    fn refused_with_hint(&self, args: &[&str]) -> String {
        let run = self.run(args);
        assert_ne!(run.code, 0);
        run.stderr
            .split("create one with: ")
            .nth(1)
            .unwrap_or_else(|| panic!("no hint in {:?}", run.stderr))
            .trim()
            .to_string()
    }
    fn ok(&self, args: &[&str]) -> Run {
        let run = self.run(args);
        assert_eq!(run.code, 0, "{args:?} failed: {}", run.stderr);
        run
    }
    /// `args` with the source path after the first `n` words, run with `--json`.
    fn json(&self, args: &[&str]) -> Value {
        let mut all = args.to_vec();
        all.push("--json");
        serde_json::from_str(&self.ok(&all).stdout).unwrap()
    }
    /// Runs a command that must be refused: non-zero exit, one line on stderr naming
    /// `reason`, nothing on stdout, and the project file byte for byte as before.
    fn refused(&self, args: &[&str], reason: &str) {
        let before = self.project_path().exists().then(|| self.project_bytes());
        let run = self.run(args);
        assert_ne!(run.code, 0, "{args:?} should be refused");
        assert!(run.stdout.is_empty(), "stdout: {}", run.stdout);
        assert_eq!(
            run.stderr.trim().lines().count(),
            1,
            "stderr: {}",
            run.stderr
        );
        assert!(
            run.stderr.contains(reason),
            "{args:?}: wanted {reason:?} in {:?}",
            run.stderr
        );
        let after = self.project_path().exists().then(|| self.project_bytes());
        assert_eq!(before, after, "{args:?} changed the project file");
    }
}

fn default_settings() -> Value {
    json!({ "format": "gif", "width": 480, "fps": 15, "sizeTargetMb": 10.0, "audio": false, "crop": null })
}

// ---- init -----------------------------------------------------------------------------------

#[test]
fn init_writes_the_project_file_in_the_projects_folder_with_the_defaults() {
    let s = Sandbox::new();
    s.ok(&["init", s.source_arg()]);
    assert_eq!(
        s.project(),
        json!({ "version": 1, "source": s.source_arg(), "settings": default_settings(), "clips": [], "bookmarks": [] })
    );
    assert!(!project_beside(&s.source).exists(), "nothing beside the video");
    let text = fs::read_to_string(s.project_path()).unwrap();
    assert!(
        text.contains("\n  \"source\""),
        "pretty-printed, readable text: {text}"
    );
}

#[test]
fn init_refuses_to_overwrite_an_existing_project() {
    let s = Sandbox::started();
    s.ok(&["clip", "add", s.source_arg(), "--in", "1", "--out", "2"]);
    s.refused(&["init", s.source_arg()], "already exists");
}

#[test]
fn init_on_a_file_that_is_not_a_video_is_refused_and_writes_nothing() {
    let s = Sandbox::new();
    let text = s.dir.path().join("notes.txt");
    fs::write(&text, "not a video").unwrap();
    let run = s.run(&["init", text.to_str().unwrap()]);
    assert_ne!(run.code, 0);
    assert!(run.stderr.contains("notes.txt"), "{}", run.stderr);
    assert!(!s.dir.path().join("notes.txt.loopcut.json").exists());
}

#[test]
fn init_takes_the_project_path_too_and_the_hint_for_a_missing_project_works_as_typed() {
    let s = Sandbox::new();
    // A project file named outright is made at that very place, for the video beside it.
    let beside = project_beside(&s.source);
    let hint = s.refused_with_hint(&["show", beside.to_str().unwrap()]);
    assert!(hint.starts_with("loopcut init "), "{hint}");
    let init: Vec<&str> = hint.split_whitespace().skip(1).collect();
    s.ok(&init);
    let made: Value = serde_json::from_slice(&fs::read(&beside).unwrap()).unwrap();
    assert_eq!(made["source"], "demo.mp4");
}

#[test]
fn init_on_a_picture_or_on_audio_with_cover_art_is_refused_and_writes_nothing() {
    // Each keeps its own file name: FFmpeg reads a .jpg as an image sequence, a .mp3 as audio.
    for source in [&fixtures().still, &fixtures().cover_art] {
        let s = Sandbox::new();
        let copy = s.dir.path().join(source.file_name().unwrap());
        fs::copy(source, &copy).unwrap();
        let arg = copy.to_str().unwrap();
        s.refused(&["init", arg], "is not a video LoopCut can use");
        s.refused(&["info", arg], "is not a video LoopCut can use");
        assert!(!project_beside(&copy).exists());
    }
}

fn project_beside(source: &Path) -> PathBuf {
    let mut name = source.as_os_str().to_owned();
    name.push(".loopcut.json");
    PathBuf::from(name)
}

#[test]
fn init_on_a_missing_source_is_refused() {
    let s = Sandbox::new();
    let gone = s.dir.path().join("gone.mp4");
    s.refused(&["init", gone.to_str().unwrap()], "gone.mp4");
}

// ---- info and show --------------------------------------------------------------------------

#[test]
fn info_prints_length_upright_size_frame_rate_and_sound() {
    let s = Sandbox::new();
    let v = s.json(&["info", s.source_arg()]);
    let facts = &v["facts"];
    assert_eq!(facts["length"], 5.0);
    assert_eq!(
        (&facts["width"], &facts["height"]),
        (&json!(320), &json!(240))
    );
    assert_eq!(facts["fps"], 30.0);
    assert_eq!(facts["hasAudio"], true);
    let text = s.ok(&["info", s.source_arg()]).stdout;
    for part in ["5.000 s", "320x240", "30 fps", "sound"] {
        assert!(text.contains(part), "{part:?} missing from {text:?}");
    }
}

#[test]
fn info_reports_a_source_without_sound() {
    let s = Sandbox::with(&fixtures().silent);
    assert_eq!(
        s.json(&["info", s.source_arg()])["facts"]["hasAudio"],
        false
    );
    assert!(s.ok(&["info", s.source_arg()]).stdout.contains("no sound"));
}

#[test]
fn info_reports_the_picture_the_way_it_will_be_seen_when_the_phone_rotated_it() {
    let s = Sandbox::with(&fixtures().rotated);
    let facts = &s.json(&["info", s.source_arg()])["facts"];
    assert_eq!(
        (&facts["width"], &facts["height"]),
        (&json!(240), &json!(320))
    );
}

#[test]
fn info_works_from_the_project_path_too_and_needs_no_project() {
    let s = Sandbox::started();
    assert_eq!(s.json(&["info", &s.project_arg()])["facts"]["length"], 5.0);
    let fresh = Sandbox::new();
    assert_eq!(
        fresh.json(&["info", fresh.source_arg()])["facts"]["length"],
        5.0
    );
    assert!(
        !fresh.project_path().exists(),
        "info must not create a project"
    );
}

#[test]
fn show_prints_the_project_and_the_source_facts_from_either_path() {
    let s = Sandbox::started();
    s.ok(&[
        "clip",
        "add",
        s.source_arg(),
        "--in",
        "1",
        "--out",
        "2.5",
        "--name",
        "intro",
    ]);
    for arg in [s.source_arg().to_string(), s.project_arg()] {
        let v = s.json(&["show", &arg]);
        assert_eq!(v["project"], s.project());
        assert_eq!(v["facts"]["length"], 5.0);
        assert_eq!(v["path"], s.project_arg().as_str());
        let text = s.ok(&["show", &arg]).stdout;
        assert!(text.contains("intro") && text.contains("c1"), "{text}");
    }
}

#[test]
fn show_without_a_project_says_how_to_make_one() {
    let s = Sandbox::new();
    s.refused(&["show", s.source_arg()], "loopcut init");
}

// ---- clips ----------------------------------------------------------------------------------

#[test]
fn a_clip_can_be_added_changed_renamed_switched_off_and_removed() {
    let s = Sandbox::started();
    let src = s.source_arg();

    let added = s.json(&["clip", "add", src, "--in", "1", "--out", "2.5"]);
    assert_eq!(added["id"], "c1");
    assert_eq!(
        s.project()["clips"],
        json!([{ "id": "c1", "name": "clip 1", "in": 1.0, "out": 2.5, "export": true }])
    );

    s.ok(&[
        "clip",
        "set",
        src,
        "c1",
        "--out",
        "3.25",
        "--name",
        "intro",
        "--no-export",
    ]);
    assert_eq!(
        s.project()["clips"],
        json!([{ "id": "c1", "name": "intro", "in": 1.0, "out": 3.25, "export": false }])
    );

    s.ok(&["clip", "set", src, "c1", "--in", "0.5", "--export"]);
    assert_eq!(s.project()["clips"][0]["in"], 0.5);
    assert_eq!(s.project()["clips"][0]["export"], true);

    s.ok(&["clip", "rm", src, "c1"]);
    assert_eq!(s.project()["clips"], json!([]));
}

#[test]
fn clip_ids_are_short_and_stay_attached_to_their_clip() {
    let s = Sandbox::started();
    let src = s.source_arg();
    for (i, name) in ["a", "b", "c"].iter().enumerate() {
        let id = s.json(&[
            "clip",
            "add",
            src,
            "--in",
            &i.to_string(),
            "--out",
            &(i + 1).to_string(),
            "--name",
            name,
        ]);
        assert_eq!(id["id"], format!("c{}", i + 1));
    }
    s.ok(&["clip", "rm", src, "c2"]);
    s.ok(&["clip", "set", src, "c3", "--name", "renamed"]);
    let clips = s.project()["clips"].clone();
    assert_eq!(clips[0]["id"], "c1");
    assert_eq!(clips[1]["id"], "c3");
    assert_eq!(clips[1]["name"], "renamed");
    assert_eq!(
        s.json(&["clip", "add", src, "--in", "0", "--out", "1"])["id"],
        "c4"
    );
}

#[test]
fn clips_may_overlap_and_share_a_name() {
    let s = Sandbox::started();
    let src = s.source_arg();
    s.ok(&[
        "clip", "add", src, "--in", "1", "--out", "3", "--name", "same",
    ]);
    s.ok(&[
        "clip", "add", src, "--in", "2", "--out", "4", "--name", "same",
    ]);
    assert_eq!(s.project()["clips"].as_array().unwrap().len(), 2);
}

#[test]
fn a_clip_may_run_to_the_very_end_of_the_source_and_start_at_zero() {
    let s = Sandbox::started();
    s.ok(&["clip", "add", s.source_arg(), "--in", "0", "--out", "5"]);
}

#[test]
fn times_are_kept_to_the_millisecond() {
    let s = Sandbox::started();
    s.ok(&[
        "clip",
        "add",
        s.source_arg(),
        "--in",
        "1.00049",
        "--out",
        "2.0006",
    ]);
    let clip = &s.project()["clips"][0];
    assert_eq!((&clip["in"], &clip["out"]), (&json!(1.0), &json!(2.001)));
}

#[test]
fn every_validation_rule_refuses_with_its_name_and_leaves_the_file_alone() {
    let s = Sandbox::started();
    let src = s.source_arg();
    s.ok(&[
        "clip", "add", src, "--in", "1", "--out", "2", "--name", "keep",
    ]);
    s.ok(&["bookmark", "add", src, "--at", "1"]);

    let refusals: &[(&[&str], &str)] = &[
        (
            &["clip", "add", src, "--in", "-1", "--out", "2"],
            "0 <= in < out <= source length",
        ),
        (
            &["clip", "add", src, "--in", "1", "--out", "5.5"],
            "0 <= in < out <= source length",
        ),
        (
            &["clip", "add", src, "--in", "3", "--out", "3"],
            "0 <= in < out <= source length",
        ),
        (
            &["clip", "add", src, "--in", "3", "--out", "2"],
            "0 <= in < out <= source length",
        ),
        (
            &["clip", "add", src, "--in", "1", "--out", "1.05"],
            "at least 0.1 s",
        ),
        (
            &["clip", "add", src, "--in", "1", "--out", "2", "--name", " "],
            "names must not be empty",
        ),
        (
            &["clip", "set", src, "c1", "--out", "9"],
            "0 <= in < out <= source length",
        ),
        (
            &["clip", "set", src, "c1", "--in", "1.95"],
            "at least 0.1 s",
        ),
        (
            &["clip", "set", src, "c1", "--name", ""],
            "names must not be empty",
        ),
        (
            &["clip", "set", src, "c9", "--name", "x"],
            "no clip with id c9",
        ),
        (&["clip", "rm", src, "c9"], "no clip with id c9"),
        (&["clip", "set", src, "c1"], "nothing to change"),
        (
            &["bookmark", "add", src, "--at", "5.5"],
            "a bookmark must lie within the source",
        ),
        (
            &["bookmark", "add", src, "--at", "-0.5"],
            "a bookmark must lie within the source",
        ),
        (
            &["bookmark", "add", src, "--at", "2", "--name", ""],
            "names must not be empty",
        ),
        (
            &["bookmark", "set", src, "b1", "--at", "6"],
            "a bookmark must lie within the source",
        ),
        (
            &["bookmark", "set", src, "b9", "--at", "1"],
            "no bookmark with id b9",
        ),
        (&["bookmark", "rm", src, "b9"], "no bookmark with id b9"),
        (
            &["settings", "set", src, "--width", "0"],
            "width must be positive",
        ),
        (
            &["settings", "set", src, "--fps", "0"],
            "fps must be positive",
        ),
        (
            &["settings", "set", src, "--width", "-1"],
            "width must be positive",
        ),
        (
            &["settings", "set", src, "--fps", "-3"],
            "fps must be positive",
        ),
        (
            &["settings", "set", src, "--clip", "c1", "--width", "-1"],
            "width must be positive",
        ),
        (
            &["settings", "set", src, "--size-target", "0"],
            "size target must be positive",
        ),
        (
            &["settings", "set", src, "--crop", "0.5,0.5,0.6,0.5"],
            "crop must lie within the picture",
        ),
        (
            &["settings", "set", src, "--crop", "0,0,0,0.5"],
            "crop must lie within the picture",
        ),
        (
            &["settings", "set", src, "--crop", "-0.1,0,0.5,0.5"],
            "crop must lie within the picture",
        ),
        (
            &["settings", "set", src, "--clip", "c1", "--width", "0"],
            "width must be positive",
        ),
        (
            &[
                "settings",
                "set",
                src,
                "--clip",
                "c1",
                "--crop",
                "0,0,1.5,1",
            ],
            "crop must lie within the picture",
        ),
        (
            &["settings", "set", src, "--clip", "c9", "--width", "10"],
            "no clip with id c9",
        ),
        (
            &["settings", "set", src, "--format", "avi"],
            "gif, webp, webm or mp4",
        ),
        (&["settings", "set", src], "nothing to change"),
    ];
    for (args, reason) in refusals {
        s.refused(args, reason);
    }
}

// ---- bookmarks ------------------------------------------------------------------------------

#[test]
fn a_bookmark_can_be_added_changed_renamed_and_removed() {
    let s = Sandbox::started();
    let src = s.source_arg();
    assert_eq!(s.json(&["bookmark", "add", src, "--at", "4"])["id"], "b1");
    assert_eq!(
        s.project()["bookmarks"],
        json!([{ "id": "b1", "name": "bookmark 1", "at": 4.0 }])
    );

    s.ok(&[
        "bookmark",
        "set",
        src,
        "b1",
        "--at",
        "4.5",
        "--name",
        "look here",
    ]);
    assert_eq!(
        s.project()["bookmarks"],
        json!([{ "id": "b1", "name": "look here", "at": 4.5 }])
    );

    s.ok(&["bookmark", "add", src, "--at", "0", "--name", "start"]);
    s.ok(&["bookmark", "rm", src, "b1"]);
    assert_eq!(
        s.project()["bookmarks"],
        json!([{ "id": "b2", "name": "start", "at": 0.0 }])
    );
}

// ---- export settings ------------------------------------------------------------------------

#[test]
fn project_export_settings_can_be_set_and_crop_can_be_set_and_cleared() {
    let s = Sandbox::started();
    let src = s.source_arg();
    s.ok(&[
        "settings",
        "set",
        src,
        "--format",
        "webm",
        "--width",
        "320",
        "--fps",
        "24",
        "--size-target",
        "2.5",
        "--audio",
        "--crop",
        "0.1,0.2,0.8,0.4",
    ]);
    assert_eq!(
        s.project()["settings"],
        json!({
            "format": "webm", "width": 320, "fps": 24, "sizeTargetMb": 2.5, "audio": true,
            "crop": { "x": 0.1, "y": 0.2, "w": 0.8, "h": 0.4 }
        })
    );
    s.ok(&["settings", "set", src, "--no-crop", "--no-audio"]);
    assert_eq!(s.project()["settings"]["crop"], Value::Null);
    assert_eq!(s.project()["settings"]["audio"], false);
    assert_eq!(
        s.project()["settings"]["format"],
        "webm",
        "untouched settings stay"
    );

    s.ok(&[
        "settings", "set", src, "--reset", "format", "--reset", "width",
    ]);
    assert_eq!(s.project()["settings"]["format"], "gif");
    assert_eq!(s.project()["settings"]["width"], 480);
}

#[test]
fn the_size_target_starts_at_10_mb_and_can_be_cleared_and_taken_back() {
    let s = Sandbox::started();
    let src = s.source_arg();
    assert_eq!(s.project()["settings"]["sizeTargetMb"], 10.0);
    s.ok(&["settings", "set", src, "--no-size-target"]);
    assert_eq!(s.project()["settings"]["sizeTargetMb"], Value::Null);
    assert!(s.ok(&["show", src]).stdout.contains("no size target"));
    s.ok(&["settings", "set", src, "--size-target", "3"]);
    assert_eq!(s.project()["settings"]["sizeTargetMb"], 3.0);
    s.ok(&["settings", "set", src, "--no-size-target"]);
    s.ok(&["settings", "set", src, "--reset", "size-target"]);
    assert_eq!(s.project()["settings"]["sizeTargetMb"], 10.0);

    // A clip can have none while the project has one; resetting hands it back to the project.
    s.ok(&["clip", "add", src, "--in", "1", "--out", "2"]);
    s.ok(&["settings", "set", src, "--clip", "c1", "--no-size-target"]);
    assert_eq!(
        s.project()["clips"][0]["settings"],
        json!({ "sizeTargetMb": null })
    );
    s.ok(&[
        "settings",
        "set",
        src,
        "--clip",
        "c1",
        "--reset",
        "size-target",
    ]);
    assert!(s.project()["clips"][0].get("settings").is_none());
    s.refused(
        &[
            "settings",
            "set",
            src,
            "--size-target",
            "2",
            "--no-size-target",
        ],
        "cannot be used with",
    );
}

#[test]
fn a_clip_can_override_settings_and_crop_and_clear_the_override() {
    let s = Sandbox::started();
    let src = s.source_arg();
    s.ok(&["settings", "set", src, "--crop", "0,0,0.5,0.5"]);
    s.ok(&["clip", "add", src, "--in", "1", "--out", "2"]);
    s.ok(&["clip", "add", src, "--in", "2", "--out", "3"]);

    s.ok(&[
        "settings",
        "set",
        src,
        "--clip",
        "c1",
        "--crop",
        "0.1,0.2,0.8,0.4",
        "--width",
        "200",
        "--format",
        "mp4",
    ]);
    s.ok(&["settings", "set", src, "--clip", "c2", "--no-crop"]);
    let clips = s.project()["clips"].clone();
    assert_eq!(
        clips[0]["settings"],
        json!({ "format": "mp4", "width": 200, "crop": { "x": 0.1, "y": 0.2, "w": 0.8, "h": 0.4 } })
    );
    assert_eq!(
        clips[1]["settings"],
        json!({ "crop": null }),
        "no crop at all, whatever the project says"
    );
    assert_eq!(
        s.project()["settings"]["crop"]["w"],
        0.5,
        "the project's own settings are untouched"
    );

    s.ok(&[
        "settings", "set", src, "--clip", "c1", "--reset", "crop", "--reset", "width",
    ]);
    assert_eq!(
        s.project()["clips"][0]["settings"],
        json!({ "format": "mp4" })
    );
    s.ok(&["settings", "set", src, "--clip", "c1", "--reset", "format"]);
    assert!(
        s.project()["clips"][0].get("settings").is_none(),
        "an empty override is not written"
    );
}

// ---- paths, output and failure --------------------------------------------------------------

#[test]
fn every_command_takes_the_source_path_or_the_project_path() {
    let s = Sandbox::started();
    s.ok(&["clip", "add", s.source_arg(), "--in", "1", "--out", "2"]);
    s.ok(&["clip", "add", &s.project_arg(), "--in", "2", "--out", "3"]);
    s.ok(&["bookmark", "add", &s.project_arg(), "--at", "1"]);
    s.ok(&["settings", "set", &s.project_arg(), "--width", "100"]);
    assert_eq!(s.project()["clips"].as_array().unwrap().len(), 2);
    assert_eq!(s.project()["settings"]["width"], 100);
}

#[test]
fn json_output_of_a_change_is_the_changed_project() {
    let s = Sandbox::started();
    let v = s.json(&["clip", "add", s.source_arg(), "--in", "1", "--out", "2"]);
    assert_eq!(v["project"], s.project());
    assert_eq!(v["facts"]["hasAudio"], true);
}

#[test]
fn a_failure_is_one_line_on_stderr_and_a_non_zero_exit() {
    let s = Sandbox::started();
    let run = s.run(&[
        "clip",
        "add",
        s.source_arg(),
        "--in",
        "9",
        "--out",
        "10",
        "--json",
    ]);
    assert_eq!(run.code, 1);
    assert!(run.stdout.is_empty());
    assert_eq!(run.stderr.trim().lines().count(), 1);
    assert!(run.stderr.starts_with("loopcut: "), "{}", run.stderr);
}

#[test]
fn a_successful_write_leaves_no_temporary_file_behind() {
    let s = Sandbox::started();
    s.ok(&["clip", "add", s.source_arg(), "--in", "1", "--out", "2"]);
    let mut names: Vec<_> = fs::read_dir(s.dir.path())
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    assert_eq!(names, ["demo.mp4"]);
    let project = s.project_path();
    let mine = project.file_name().unwrap().to_str().unwrap();
    let left: Vec<_> = fs::read_dir(project.parent().unwrap())
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter(|name| name.contains(mine))
        .collect();
    assert_eq!(left, [mine]);
}

// ---- damaged and newer project files --------------------------------------------------------

#[test]
fn a_project_file_with_a_newer_version_is_reported_and_never_rewritten() {
    let s = Sandbox::new();
    s.plant(r#"{ "version": 2, "source": "demo.mp4", "future": true }"#);
    for args in [
        vec!["show", s.source_arg()],
        vec!["clip", "add", s.source_arg(), "--in", "1", "--out", "2"],
        vec!["settings", "set", s.source_arg(), "--width", "100"],
    ] {
        s.refused(&args, "version 2");
    }
}

#[test]
fn a_project_file_that_is_not_valid_is_reported_and_never_rewritten() {
    let s = Sandbox::new();
    for broken in [
        "{ this is not json".to_string(),
        r#"{ "version": 1, "source": "demo.mp4" }"#.to_string(), // fields missing
        r#"{ "version": 1, "source": "demo.mp4", "settings": {"format":"gif","width":480,"fps":15,"sizeTargetMb":10.0,"audio":false,"crop":null}, "clips": [{"id":"c1","name":"x","in":4,"out":9,"export":true}], "bookmarks": [] }"#.to_string(), // out past the end
    ] {
        s.plant(&broken);
        s.refused(&["clip", "add", s.source_arg(), "--in", "1", "--out", "2"], ".loopcut.json");
        assert_eq!(s.planted(), broken);
    }
}

#[test]
fn a_project_file_whose_clip_lies_past_the_end_of_the_source_names_the_rule() {
    let s = Sandbox::new();
    let broken = r#"{ "version": 1, "source": "demo.mp4", "settings": {"format":"gif","width":480,"fps":15,"sizeTargetMb":10.0,"audio":false,"crop":null}, "clips": [{"id":"c1","name":"x","in":4,"out":9,"export":true}], "bookmarks": [] }"#;
    s.plant(broken);
    s.refused(&["show", s.source_arg()], "0 <= in < out <= source length");
}

#[test]
fn json_may_come_before_or_after_the_subcommand() {
    let s = Sandbox::started();
    let before = s.ok(&["--json", "show", s.source_arg()]).stdout;
    let after = s.ok(&["show", s.source_arg(), "--json"]).stdout;
    assert_eq!(before, after);
}

#[test]
fn a_usage_mistake_says_what_is_missing() {
    let s = Sandbox::started();
    for (args, wanted) in [
        (&["clip"][..], &["subcommand"][..]),
        (&["bookmark"], &["subcommand"]),
        (&["settings"], &["subcommand"]),
        (&["clip", "add"], &["<PATH>", "--in", "--out"]),
        (&["clip", "set", s.source_arg()], &["<ID>"]),
    ] {
        let run = s.run(args);
        assert_eq!(run.code, 2, "{args:?}");
        assert_eq!(run.stderr.trim().lines().count(), 1, "{}", run.stderr);
        for word in wanted {
            assert!(
                run.stderr.contains(word),
                "{args:?}: {word} not in {}",
                run.stderr
            );
        }
    }
}

#[test]
fn a_usage_mistake_is_also_one_line_on_stderr_and_non_zero() {
    let s = Sandbox::started();
    for args in [
        &["clip", "add"][..],
        &["clip", "add", s.source_arg(), "--in", "soon", "--out", "2"],
        &["bogus"],
    ] {
        let run = s.run(args);
        assert_ne!(run.code, 0, "{args:?}");
        assert!(run.stdout.is_empty());
        assert_eq!(
            run.stderr.trim().lines().count(),
            1,
            "{args:?}: {}",
            run.stderr
        );
        assert!(run.stderr.starts_with("loopcut: "), "{}", run.stderr);
    }
}
