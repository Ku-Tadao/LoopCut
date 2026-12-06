//! Export: turning clips into files. `export` is the whole job (the command line, the MCP server
//! and the window all call it); `encode` is one FFmpeg run, which a size target can repeat with
//! other width, frame rate or quality.

use crate::ffmpeg::{find_tool, no_window};
use crate::media::SourceFacts;
use crate::project::{Clip, Format, Loaded, Overrides, Settings, check_settings};
use crate::{Error, Result};
use serde::Serialize;
use std::ffi::OsString;
use std::fmt::Write as _;
use std::io::{BufRead, BufReader, ErrorKind, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::Duration;

/// Browsers show a GIF frame shorter than 2 centiseconds as 10 fps, so GIF stops at 50 fps.
const GIF_MAX_FPS: f64 = 50.0;

/// Longest clip name used in a file name, in bytes: file systems stop at 255 bytes or characters
/// for the whole name, and the stem and extension come with it.
const MAX_NAME_BYTES: usize = 100;

/// What happened, for a progress bar or a log. Progress is per clip.
#[derive(Debug, Clone, PartialEq)]
pub enum Progress<'a> {
    /// Clip number `index` (counting from 1) of `total` is starting.
    Started {
        clip: &'a Clip,
        index: usize,
        total: usize,
    },
    /// How much of the clip is encoded, from 0 to 1.
    Encoding {
        clip: &'a Clip,
        fraction: f64,
    },
    Finished {
        clip: &'a Clip,
        file: &'a Path,
    },
}

/// An export that stopped early: why, and the files of the clips finished before it, which stay
/// on disk.
#[derive(Debug, Clone, PartialEq)]
pub struct Failed {
    pub exported: Vec<Exported>,
    pub error: Error,
}

impl From<Error> for Failed {
    fn from(error: Error) -> Failed {
        Failed {
            exported: Vec::new(),
            error,
        }
    }
}

/// A file written by an export.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Exported {
    pub clip: String,
    pub file: PathBuf,
}

/// The part of the upright picture to keep, in pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PixelCrop {
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
}

/// One FFmpeg run with every choice made, in output terms.
#[derive(Debug, Clone, PartialEq)]
pub struct Encode {
    pub format: Format,
    pub crop: Option<PixelCrop>,
    /// Output picture width; the height follows the aspect ratio.
    pub width: u32,
    pub fps: f64,
    /// Whether the file gets the source's sound.
    pub audio: bool,
}

/// Turns the effective export settings of a clip into one encode of this source: width never
/// larger than the kept picture, frame rate never above the source's, sound only where the
/// format and the source allow it, crop in pixels of the upright picture.
pub fn plan(settings: &Settings, facts: &SourceFacts) -> Result<Encode> {
    if facts.width < 2 || facts.height < 2 {
        return Err(Error("the source picture is too small to export".into()));
    }
    let even = |v: f64| (v / 2.0).floor() as u32 * 2;
    let (pw, ph) = (f64::from(facts.width), f64::from(facts.height));
    let crop = settings.crop.map(|c| {
        let w = even(c.w * pw).clamp(2, even(pw));
        let h = even(c.h * ph).clamp(2, even(ph));
        PixelCrop {
            w,
            h,
            x: even(c.x * pw).min(facts.width - w),
            y: even(c.y * ph).min(facts.height - h),
        }
    });
    let kept_width = crop.map_or(facts.width, |c| c.w);
    let fps = f64::from(settings.fps).min(facts.fps);
    Ok(Encode {
        format: settings.format,
        crop,
        width: even(f64::from(settings.width.min(kept_width))).max(2),
        fps: if settings.format == Format::Gif {
            fps.min(GIF_MAX_FPS)
        } else {
            fps
        },
        audio: matches!(settings.format, Format::Webm | Format::Mp4)
            && settings.audio
            && facts.has_audio,
    })
}

/// FFmpeg's arguments for encoding `seconds` of `source` from `start` into `out`.
fn args(e: &Encode, source: &Path, start: f64, seconds: f64, out: &Path) -> Vec<OsString> {
    let mut chain = String::new();
    if let Some(c) = e.crop {
        let _ = write!(chain, "crop={}:{}:{}:{},", c.w, c.h, c.x, c.y);
    }
    // ffmpeg turns a phone's rotation upright first, so the crop above is of the upright picture.
    let _ = write!(
        chain,
        "fps={}:start_time=0,scale={}:-2:flags=lanczos",
        e.fps, e.width
    );
    // -y is safe: `reserve` has just created `out` empty, so nothing of anyone's is replaced.
    let mut a: Vec<OsString> = ["-hide_banner", "-loglevel", "error", "-y", "-progress"]
        .into_iter()
        .chain(["pipe:1", "-nostats", "-ss"])
        .map(Into::into)
        .collect();
    a.extend([format!("{start:.3}").into(), "-i".into(), source.into()]);
    a.extend(["-t".into(), format!("{seconds:.3}").into()]);
    let more: Vec<String> = match e.format {
        Format::Gif => vec![
            "-an".into(),
            "-filter_complex".into(),
            format!(
                "[0:v:0]{chain},split[a][b];[a]palettegen=max_colors=256:stats_mode=diff[p];[b][p]paletteuse=dither=bayer:bayer_scale=3:diff_mode=rectangle"
            ),
            "-loop".into(),
            "0".into(),
        ],
        format => {
            let mut v = vec!["-map".into(), "0:v:0".into()];
            if e.audio {
                v.extend(["-map".into(), "0:a:0".into()]);
            } else {
                v.push("-an".into());
            }
            v.extend(["-vf".into(), chain]);
            let codecs: &[&str] = match format {
                Format::Webp => &[
                    "-c:v",
                    "libwebp_anim",
                    "-quality",
                    "70",
                    "-compression_level",
                    "4",
                    "-loop",
                    "0",
                    "-pix_fmt",
                    "yuv420p",
                ],
                Format::Webm => &[
                    "-c:v",
                    "libvpx-vp9",
                    "-b:v",
                    "0",
                    "-crf",
                    "33",
                    "-row-mt",
                    "1",
                    "-deadline",
                    "good",
                    "-cpu-used",
                    "2",
                    "-pix_fmt",
                    "yuv420p",
                    "-c:a",
                    "libopus",
                    "-b:a",
                    "96k",
                ],
                _ => &[
                    "-c:v",
                    "libx264",
                    "-preset",
                    "medium",
                    "-crf",
                    "23",
                    "-pix_fmt",
                    "yuv420p",
                    "-c:a",
                    "aac",
                    "-b:a",
                    "128k",
                    "-movflags",
                    "+faststart",
                ],
            };
            v.extend(codecs.iter().map(|s| s.to_string()));
            v
        }
    };
    a.extend(more.into_iter().map(Into::into));
    a.push(out.into());
    a
}

/// Runs one encode of `clip` into `out`, calling `on_fraction` (0 to 1) as it goes. When `cancel`
/// is set FFmpeg is stopped and an error is returned. `out` may be left partly written: removing
/// it is up to the caller.
pub fn encode(
    source: &Path,
    clip: &Clip,
    e: &Encode,
    out: &Path,
    cancel: &AtomicBool,
    on_fraction: &mut dyn FnMut(f64),
) -> Result<()> {
    let seconds = clip.out_point - clip.in_point;
    let ffmpeg = find_tool("ffmpeg").ok_or_else(|| {
        Error("ffmpeg not found: set LOOPCUT_FFMPEG_DIR or install FFmpeg".into())
    })?;
    let mut command = Command::new(ffmpeg);
    command
        .args(args(e, source, clip.in_point, seconds, out))
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    no_window(&mut command);
    let mut child = command
        .spawn()
        .map_err(|e| Error(format!("cannot run ffmpeg: {e}")))?;
    let stdout = child.stdout.take().expect("stdout is piped");
    let mut stderr = child.stderr.take().expect("stderr is piped");
    // Threads read both pipes so FFmpeg never blocks on a full one, and this loop can look at
    // `cancel` even while FFmpeg is silent (the GIF palette pass prints nothing for a while).
    let (times, progress) = mpsc::channel();
    std::thread::spawn(move || {
        for line in BufReader::new(stdout).lines().map_while(|l| l.ok()) {
            // `out_time_ms` is also microseconds, and either can be "N/A" early on.
            let micros = line
                .strip_prefix("out_time_us=")
                .and_then(|v| v.parse::<f64>().ok());
            if micros.is_some_and(|us| times.send(us).is_err()) {
                break;
            }
        }
    });
    let errors = std::thread::spawn(move || {
        let mut text = String::new();
        let _ = stderr.read_to_string(&mut text);
        text
    });
    let cancelled = loop {
        if cancel.load(Ordering::Relaxed) {
            let _ = child.kill();
            break true;
        }
        match progress.recv_timeout(Duration::from_millis(100)) {
            Ok(micros) => on_fraction((micros / 1e6 / seconds).clamp(0.0, 1.0)),
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => break false,
        }
    };
    let status = child
        .wait()
        .map_err(|e| Error(format!("cannot wait for ffmpeg: {e}")))?;
    let errors = errors.join().unwrap_or_default();
    if cancelled {
        return Err(Error("export cancelled".into()));
    }
    if !status.success() {
        let why = errors.lines().map(str::trim).rfind(|l| !l.is_empty());
        return Err(Error(format!(
            "ffmpeg failed ({})",
            why.unwrap_or("no reason given")
        )));
    }
    on_fraction(1.0);
    Ok(())
}

/// Replaces what a file name cannot hold on Windows or macOS, and cuts it to `MAX_NAME_BYTES`.
fn safe(name: &str) -> String {
    let mut bytes = 0;
    name.chars()
        .take_while(|c| {
            bytes += c.len_utf8();
            bytes <= MAX_NAME_BYTES
        })
        .map(|c| {
            if c.is_control() || "<>:\"/\\|?*".contains(c) {
                '_'
            } else {
                c
            }
        })
        .collect()
}

/// Creates, empty, the file `<stem>-<clip name>.<ext>` in `dir`, or the same with `-2`, `-3`, ...
/// before the extension if that is taken. Creating it is what claims the name, so two exports
/// at once cannot choose the same file.
fn reserve(dir: &Path, stem: &str, clip: &Clip, format: Format) -> Result<PathBuf> {
    let base = format!("{stem}-{}", safe(&clip.name));
    for n in 1u32.. {
        let file = match n {
            1 => format!("{base}.{format}"),
            _ => format!("{base}-{n}.{format}"),
        };
        let path = dir.join(file);
        match std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
        {
            Ok(_) => return Ok(path),
            Err(e) if e.kind() == ErrorKind::AlreadyExists => {}
            Err(e) => return Err(Error(format!("cannot create {}: {e}", path.display()))),
        }
    }
    unreachable!("the loop only ends by returning")
}

/// Exports clip `clip` of the project, or every clip whose export is switched on, one after
/// another, each as its own file in `out_dir` (default: beside the source). `overrides` are
/// one-run export settings: they replace the clip's and the project's and are not saved.
/// A clip asked for by id is exported even if its own export switch is off.
///
/// Everything is checked before the first file is written. When a clip fails, or `cancel` is set
/// (FFmpeg is stopped), its partial file is removed and the error comes back with the files of
/// the clips finished before it, which stay.
pub fn export(
    loaded: &Loaded,
    clip: Option<&str>,
    overrides: &Overrides,
    out_dir: Option<&Path>,
    cancel: &AtomicBool,
    progress: &mut dyn FnMut(Progress),
) -> std::result::Result<Vec<Exported>, Failed> {
    check_settings("one-run settings", overrides)?;
    let project = &loaded.project;
    let clips: Vec<&Clip> = match clip {
        Some(id) => vec![
            project
                .clips
                .iter()
                .find(|c| c.id == id)
                .ok_or_else(|| Error(format!("no clip with id {id}")))?,
        ],
        None => project.clips.iter().filter(|c| c.export).collect(),
    };
    if clips.is_empty() {
        return Err(
            Error("no clips to export: add a clip, or switch export on for one".into()).into(),
        );
    }
    let plans = clips
        .into_iter()
        .map(|c| {
            let settings = overrides.over(&c.settings.over(&project.settings));
            plan(&settings, &loaded.facts).map(|e| (c, e))
        })
        .collect::<Result<Vec<_>>>()?;

    let source = project.source_path(&loaded.path);
    let dir = match out_dir {
        Some(dir) => dir.to_path_buf(),
        None => source.parent().unwrap_or(Path::new("")).to_path_buf(),
    };
    // Absolute, so FFmpeg can never read a file name starting with "-" as an option. A bare file
    // name has no folder part: that is the current folder.
    let dir = if dir.as_os_str().is_empty() {
        PathBuf::from(".")
    } else {
        dir
    };
    let dir = std::path::absolute(&dir).unwrap_or(dir);
    std::fs::create_dir_all(&dir)
        .map_err(|e| Error(format!("cannot create {}: {e}", dir.display())))?;
    let stem = source
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();

    let total = plans.len();
    let mut done = Vec::new();
    for (i, (clip, e)) in plans.iter().enumerate() {
        progress(Progress::Started {
            clip,
            index: i + 1,
            total,
        });
        let result = reserve(&dir, &stem, clip, e.format).and_then(|file| {
            let encoded = encode(&source, clip, e, &file, cancel, &mut |fraction| {
                progress(Progress::Encoding { clip, fraction });
            });
            if encoded.is_err() {
                let _ = std::fs::remove_file(&file);
            }
            encoded.map(|()| file)
        });
        let file = match result {
            Ok(file) => file,
            Err(Error(why)) => {
                return Err(Failed {
                    exported: done,
                    error: Error(format!("clip {}: {why}", clip.id)),
                });
            }
        };
        progress(Progress::Finished { clip, file: &file });
        done.push(Exported {
            clip: clip.id.clone(),
            file,
        });
    }
    Ok(done)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::Crop;

    fn facts(width: u32, height: u32, fps: f64, has_audio: bool) -> SourceFacts {
        SourceFacts {
            length: 10.0,
            width,
            height,
            fps,
            has_audio,
        }
    }

    fn settings(format: Format, width: u32, fps: u32, audio: bool, crop: Option<Crop>) -> Settings {
        Settings {
            format,
            width,
            fps,
            size_target_mb: 10.0,
            audio,
            crop,
        }
    }

    fn planned(s: &Settings, f: &SourceFacts) -> Encode {
        plan(s, f).unwrap()
    }

    #[test]
    fn width_is_never_upscaled_and_always_even() {
        let f = facts(1080, 1920, 30.0, false);
        let width = |w| planned(&settings(Format::Mp4, w, 15, false, None), &f).width;
        assert_eq!(width(480), 480);
        assert_eq!(width(5000), 1080);
        assert_eq!(width(481), 480);
        assert_eq!(width(1), 2);
        // An odd source is one pixel narrower rather than rounded up.
        let odd = facts(321, 241, 30.0, false);
        assert_eq!(
            planned(&settings(Format::Mp4, 999, 15, false, None), &odd).width,
            320
        );
    }

    #[test]
    fn width_is_limited_by_the_cropped_picture() {
        let f = facts(1000, 500, 30.0, false);
        let crop = Crop {
            x: 0.5,
            y: 0.0,
            w: 0.25,
            h: 1.0,
        };
        let e = planned(&settings(Format::Gif, 480, 15, false, Some(crop)), &f);
        assert_eq!(e.width, 250);
        assert_eq!(
            e.crop,
            Some(PixelCrop {
                x: 500,
                y: 0,
                w: 250,
                h: 500
            })
        );
    }

    #[test]
    fn crop_is_in_even_pixels_inside_the_picture() {
        let f = facts(321, 241, 30.0, false);
        let at_the_edge = Crop {
            x: 0.9,
            y: 0.9,
            w: 0.1,
            h: 0.1,
        };
        let c = planned(
            &settings(Format::Mp4, 480, 15, false, Some(at_the_edge)),
            &f,
        )
        .crop
        .unwrap();
        assert!(
            c.w >= 2 && c.h >= 2 && c.w % 2 == 0 && c.h % 2 == 0,
            "{c:?}"
        );
        assert!(c.x + c.w <= 321 && c.y + c.h <= 241, "{c:?}");
        let sliver = Crop {
            x: 0.0,
            y: 0.0,
            w: 0.001,
            h: 0.001,
        };
        let c = planned(&settings(Format::Mp4, 480, 15, false, Some(sliver)), &f)
            .crop
            .unwrap();
        assert_eq!((c.w, c.h), (2, 2));
    }

    #[test]
    fn frame_rate_is_capped_at_the_sources_and_gif_at_fifty() {
        let fps = |format, asked, source| {
            planned(
                &settings(format, 480, asked, false, None),
                &facts(10, 10, source, false),
            )
            .fps
        };
        assert_eq!(fps(Format::Mp4, 60, 30.0), 30.0);
        assert_eq!(fps(Format::Mp4, 15, 30.0), 15.0);
        assert_eq!(fps(Format::Webm, 30, 29.97), 29.97);
        assert_eq!(fps(Format::Gif, 60, 60.0), 50.0);
        assert_eq!(fps(Format::Mp4, 60, 60.0), 60.0);
    }

    #[test]
    fn sound_needs_the_format_the_switch_and_a_source_with_sound() {
        for format in [Format::Gif, Format::Webp, Format::Webm, Format::Mp4] {
            for (on, has) in [(false, false), (true, false), (false, true), (true, true)] {
                let kept = planned(
                    &settings(format, 480, 15, on, None),
                    &facts(10, 10, 30.0, has),
                )
                .audio;
                let expected = matches!(format, Format::Webm | Format::Mp4) && on && has;
                assert_eq!(kept, expected, "{format} switch {on} source {has}");
            }
        }
    }

    #[test]
    fn a_picture_too_small_to_hold_is_refused() {
        assert!(
            plan(
                &settings(Format::Gif, 480, 15, false, None),
                &facts(1, 100, 30.0, false)
            )
            .is_err()
        );
    }

    #[test]
    fn file_names_replace_unsafe_characters() {
        assert_eq!(safe("a/b\\c:d*e?f\"g<h>i|j\tk"), "a_b_c_d_e_f_g_h_i_j_k");
        assert_eq!(safe("café 日本 -1"), "café 日本 -1");
        // A long name is cut (by bytes, so a file system limit holds for any script) between characters.
        assert_eq!(safe(&"a".repeat(300)).len(), MAX_NAME_BYTES);
        let cut = safe(&"日".repeat(300));
        assert!(cut.len() <= MAX_NAME_BYTES && cut.chars().all(|c| c == '日'));
    }

    #[test]
    fn a_taken_file_name_gets_a_number() {
        let dir = std::env::temp_dir().join(format!("loopcut-reserve-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let clip = Clip {
            id: "c1".into(),
            name: "a:b".into(),
            in_point: 0.0,
            out_point: 1.0,
            export: true,
            settings: Overrides::default(),
        };
        let names: Vec<_> = (0..3)
            .map(|_| reserve(&dir, "demo", &clip, Format::Webp).unwrap())
            .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(
            names,
            ["demo-a_b.webp", "demo-a_b-2.webp", "demo-a_b-3.webp"]
        );
    }
}
