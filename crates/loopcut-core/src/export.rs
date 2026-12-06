//! Export: turning clips into files. `export` is the whole job (the command line, the MCP server
//! and the window all call it); `encode` is one FFmpeg run, which a size target can repeat with
//! other width, frame rate or quality.

use crate::ffmpeg::{find_tool, no_window};
use crate::media::SourceFacts;
use crate::project::{Clip, Format, Loaded, Overrides, Settings, check_settings};
use crate::{Error, Result};
use serde::Serialize;
use std::ffi::OsString;
use std::fmt::{self, Write as _};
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
    /// How much of the clip is encoded, from 0 to 1, by attempt number `attempt`, which
    /// counts from 1, with the settings `encode`. With a size target the fraction starts over for
    /// each attempt; one after the first means the attempt before it was over the target.
    Encoding {
        clip: &'a Clip,
        fraction: f64,
        attempt: usize,
        encode: &'a Encode,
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
    /// The size of the file.
    pub bytes: u64,
    /// How many encodes it took: 1 unless a size target made it try again.
    pub attempts: usize,
    /// The settings of the attempt that produced the file.
    pub encode: Encode,
}

/// The part of the upright picture to keep, in pixels.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct PixelCrop {
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
}

/// One FFmpeg run with every choice made, in output terms.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Encode {
    pub format: Format,
    pub crop: Option<PixelCrop>,
    /// Output picture width; the height follows the aspect ratio.
    pub width: u32,
    pub fps: f64,
    /// Whether the file gets the source's sound.
    pub audio: bool,
    /// GIF: the most colours in the palette. WebP: the encoder's quality, 0 to 100. Not used by
    /// WebM and MP4, which have their own fixed quality.
    pub quality: u32,
    /// WebM and MP4: the most video bits per second the encoder may use, which is how a size
    /// target holds. `None`: only the fixed quality limits it.
    pub bitrate: Option<u64>,
    /// WebM and MP4: bits per second for the sound, when `audio` is on.
    pub audio_bitrate: u64,
}

/// Fewest pixels the ladder makes a picture, unless the picture was narrower to begin with.
const MIN_WIDTH: u32 = 160;
/// Encodes a size target may take for one clip: the first and the ladder's five more rungs.
const MAX_ATTEMPTS: usize = 6;
/// Share of the size target a first guess at the bitrate aims for: the container and the
/// encoder's own misses take the rest.
const AIM: f64 = 0.93;
/// After an overshoot the bitrate is cut to what would land on this share of the target (a bit
/// lower than the first aim, because VP9 follows a cut in bitrate only part of the way).
const RETRY_AIM: f64 = 0.90;
/// Least video bitrate tried; below this a picture is not worth encoding.
const MIN_VIDEO_BITRATE: u64 = 10_000;

/// Retry rungs of the GIF and WebP ladder after the first encode, which is the planned one:
/// width as a share of the planned width, the highest frame rate, and the quality (GIF colours,
/// WebP quality). Rungs lower in the table are smaller files.
const GIF_LADDER: [(f64, f64, u32); 5] = [
    (1.0, f64::INFINITY, 128),
    (0.85, 15.0, 128),
    (0.70, 12.0, 96),
    (0.55, 10.0, 64),
    (0.40, 8.0, 48),
];
const WEBP_LADDER: [(f64, f64, u32); 5] = [
    (1.0, f64::INFINITY, 50),
    (0.85, 15.0, 50),
    (0.70, 12.0, 40),
    (0.55, 10.0, 35),
    (0.40, 8.0, 30),
];

/// Largest even number not above `v`.
fn even(v: f64) -> u32 {
    (v / 2.0).floor() as u32 * 2
}

/// Turns the effective export settings of a clip into one encode of this source: width never
/// larger than the kept picture, frame rate never above the source's, sound only where the
/// format and the source allow it, crop in pixels of the upright picture.
pub fn plan(settings: &Settings, facts: &SourceFacts) -> Result<Encode> {
    if facts.width < 2 || facts.height < 2 {
        return Err(Error("the source picture is too small to export".into()));
    }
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
        quality: match settings.format {
            Format::Gif => 256,
            Format::Webp => 70,
            _ => 0,
        },
        bitrate: None,
        audio_bitrate: if settings.format == Format::Webm {
            96_000
        } else {
            128_000
        },
    })
}

/// `e`, a WebM or MP4 encode that came out over `target` bytes, with a bitrate cap worked out
/// from the target and the length of the clip, `seconds`. The cap leaves room for the sound (a
/// fifth of the bits, but within the usual range for the codec) and for the container. It is
/// only used after an encode with no cap came out over, so a clip that fits is never held back
/// by it.
fn capped(e: &Encode, target: u64, seconds: f64) -> Encode {
    let total = target as f64 * 8.0 * AIM / seconds;
    let (least, most) = if e.format == Format::Webm {
        (32_000.0, 96_000.0)
    } else {
        (48_000.0, 128_000.0)
    };
    let audio = if e.audio {
        (total * 0.2).clamp(least, most)
    } else {
        0.0
    };
    Encode {
        bitrate: Some(((total - audio) as u64).max(MIN_VIDEO_BITRATE)),
        audio_bitrate: if e.audio {
            audio as u64
        } else {
            e.audio_bitrate
        },
        ..e.clone()
    }
}

/// The encode to try after `last`, which was the `tried`th and came out `size` bytes, over
/// `target`; `None` when nothing smaller is left to try. `first` is the planned encode.
/// GIF and WebP take the next rung of their ladder, skipping a rung that would change nothing.
/// WebM and MP4 first get a bitrate cap from the target (`capped`), then scale it by how far the
/// video part of the file was over its share.
fn lower(
    first: &Encode,
    last: &Encode,
    tried: usize,
    size: u64,
    target: u64,
    seconds: f64,
) -> Option<Encode> {
    if tried >= MAX_ATTEMPTS {
        return None;
    }
    let ladder = match first.format {
        Format::Gif => &GIF_LADDER,
        Format::Webp => &WEBP_LADDER,
        _ => {
            // The video's share of the file is what scales with the bitrate; the sound's is fixed.
            let sound = if last.audio {
                last.audio_bitrate as f64 * seconds / 8.0
            } else {
                0.0
            };
            let Some(cap) = last.bitrate else {
                return Some(capped(first, target, seconds));
            };
            let scale = ((RETRY_AIM * target as f64 - sound) / (size as f64 - sound)).max(0.0);
            let bitrate = ((cap as f64 * scale) as u64).max(MIN_VIDEO_BITRATE);
            return (Some(bitrate) != last.bitrate).then(|| Encode {
                bitrate: Some(bitrate),
                ..last.clone()
            });
        }
    };
    let mut rungs = vec![first.clone()];
    rungs.extend(ladder.iter().map(|&(share, fps, quality)| {
        Encode {
            width: even(f64::from(first.width) * share)
                .max(MIN_WIDTH.min(first.width))
                .min(first.width),
            fps: first.fps.min(fps),
            quality: quality.min(first.quality),
            ..first.clone()
        }
    }));
    rungs.dedup();
    rungs.get(tried).cloned()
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
    let quality = e.quality.to_string();
    let more: Vec<String> = match e.format {
        Format::Gif => vec![
            "-an".into(),
            "-filter_complex".into(),
            format!(
                "[0:v:0]{chain},split[a][b];[a]palettegen=max_colors={}:stats_mode=diff[p];[b][p]paletteuse=dither=bayer:bayer_scale=3:diff_mode=rectangle",
                e.quality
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
            let rate = e.bitrate.map(|b| b.to_string());
            let audio_rate = e.audio_bitrate.to_string();
            let codecs: Vec<&str> = match format {
                Format::Webp => vec![
                    "-c:v",
                    "libwebp_anim",
                    "-quality",
                    &quality,
                    "-compression_level",
                    "4",
                    "-loop",
                    "0",
                    "-pix_fmt",
                    "yuv420p",
                ],
                // With a bitrate this is constrained quality: the fixed quality, unless that
                // would need more than the bitrate.
                Format::Webm => vec![
                    "-c:v",
                    "libvpx-vp9",
                    "-b:v",
                    rate.as_deref().unwrap_or("0"),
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
                    &audio_rate,
                ],
                _ => {
                    let mut x264 = vec!["-c:v", "libx264", "-preset", "medium", "-crf", "23"];
                    if let Some(rate) = &rate {
                        x264.extend(["-maxrate", rate, "-bufsize", rate]);
                    }
                    x264.extend([
                        "-pix_fmt",
                        "yuv420p",
                        "-c:a",
                        "aac",
                        "-b:a",
                        &audio_rate,
                        "-movflags",
                        "+faststart",
                    ]);
                    x264
                }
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

/// The choices of one attempt, for a person: "width 408, 12 fps, 128 colours".
impl fmt::Display for Encode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "width {}, {} fps", self.width, self.fps)?;
        match (self.format, self.bitrate) {
            (Format::Gif, _) => write!(f, ", {} colours", self.quality),
            (Format::Webp, _) => write!(f, ", quality {}", self.quality),
            (_, Some(bits)) => write!(f, ", at most {} kbit/s", bits / 1000),
            _ => Ok(()),
        }
    }
}

/// A file written by `fit`: the attempt that made it, its size, and how many it took.
struct Fitted {
    encode: Encode,
    bytes: u64,
    attempts: usize,
}

/// Encodes `clip` into `out` and, when there is a size target (in MB), encodes again with
/// smaller settings until the file is at most that many bytes. The last attempt's file is left
/// in `out`; if no attempt fits, that is an error and the file is for the caller to remove.
fn fit(
    source: &Path,
    clip: &Clip,
    first: &Encode,
    target_mb: Option<f64>,
    out: &Path,
    cancel: &AtomicBool,
    progress: &mut dyn FnMut(Progress),
) -> Result<Fitted> {
    let seconds = clip.out_point - clip.in_point;
    let target = target_mb.map(|mb| (mb * 1_000_000.0) as u64);
    let mut e = first.clone();
    let mut smallest = u64::MAX;
    for attempt in 1.. {
        encode(source, clip, &e, out, cancel, &mut |fraction| {
            progress(Progress::Encoding {
                clip,
                fraction,
                attempt,
                encode: &e,
            });
        })?;
        let bytes = std::fs::metadata(out)
            .map_err(|e| Error(format!("cannot read {}: {e}", out.display())))?
            .len();
        let Some(target) = target.filter(|t| bytes > *t) else {
            return Ok(Fitted {
                encode: e,
                bytes,
                attempts: attempt,
            });
        };
        smallest = smallest.min(bytes);
        let Some(next) = lower(first, &e, attempt, bytes, target, seconds) else {
            let mb = |bytes: u64| bytes as f64 / 1e6;
            return Err(Error(format!(
                "cannot fit the {} MB size target: the smallest file is {:.3} MB, {:.3} MB over (after {attempt} attempt{}); shorten the clip or raise the size target",
                mb(target),
                mb(smallest),
                mb(smallest - target),
                if attempt == 1 { "" } else { "s" },
            )));
        };
        e = next;
    }
    unreachable!("`lower` ends the loop")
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
/// With a size target (the clip's, or the project's, or the one-run override) a file that comes
/// out larger is encoded again with smaller settings, down to the floor of the ladder (see
/// `lower`); a clip that cannot fit even then fails with no file left. A clip that fits at once
/// is encoded once, at full quality.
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
            plan(&settings, &loaded.facts).map(|e| (c, e, settings.size_target_mb))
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
    for (i, (clip, e, target)) in plans.iter().enumerate() {
        progress(Progress::Started {
            clip,
            index: i + 1,
            total,
        });
        let result = reserve(&dir, &stem, clip, e.format).and_then(|file| {
            let fitted = fit(&source, clip, e, *target, &file, cancel, progress);
            if fitted.is_err() {
                let _ = std::fs::remove_file(&file);
            }
            fitted.map(|fitted| (file, fitted))
        });
        let (file, fitted) = match result {
            Ok(done) => done,
            Err(Error(why)) => {
                return Err(Failed {
                    exported: done,
                    error: Error(format!("clip {} {:?}: {why}", clip.id, clip.name)),
                });
            }
        };
        progress(Progress::Finished { clip, file: &file });
        done.push(Exported {
            clip: clip.id.clone(),
            file,
            bytes: fitted.bytes,
            attempts: fitted.attempts,
            encode: fitted.encode,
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
            size_target_mb: Some(10.0),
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

    fn encode_of(format: Format, width: u32, fps: u32, audio: bool) -> Encode {
        plan(
            &settings(format, width, fps, audio, None),
            &facts(1280, 720, 30.0, true),
        )
        .unwrap()
    }

    #[test]
    fn the_bitrate_cap_comes_from_the_target_and_the_length() {
        // 1 MB over 4 s is 2,000,000 bit/s; 93 % of it is aimed for.
        let silent = capped(&encode_of(Format::Mp4, 480, 15, false), 1_000_000, 4.0);
        assert_eq!(silent.bitrate, Some(1_860_000));
        // Sound takes a fifth of that, within 48 to 128 kbit/s for AAC and 32 to 96 for Opus.
        let with = capped(&encode_of(Format::Mp4, 480, 15, true), 1_000_000, 4.0);
        assert_eq!(with.audio_bitrate, 128_000);
        assert_eq!(with.bitrate, Some(1_860_000 - 128_000));
        let quiet = capped(&encode_of(Format::Webm, 480, 15, true), 50_000, 4.0);
        assert_eq!(quiet.audio_bitrate, 32_000);
        // A target no bitrate can meet still gets a bitrate to try, at the floor.
        let tiny = capped(&encode_of(Format::Webm, 480, 15, false), 100, 4.0);
        assert_eq!(tiny.bitrate, Some(MIN_VIDEO_BITRATE));
    }

    #[test]
    fn webm_and_mp4_are_capped_only_after_an_uncapped_encode_is_over() {
        for format in [Format::Webm, Format::Mp4] {
            let first = encode_of(format, 480, 15, false);
            assert_eq!(first.bitrate, None);
            let next = lower(&first, &first, 1, 1_050_000, 1_000_000, 4.0).unwrap();
            assert_eq!(next, capped(&first, 1_000_000, 4.0), "{format}");
        }
    }

    #[test]
    fn an_overshoot_scales_the_bitrate_down_until_the_floor() {
        let planned = encode_of(Format::Mp4, 480, 15, false);
        let first = capped(&planned, 1_000_000, 4.0);
        // 1,050,000 bytes where 900,000 (90 % of the target) is wanted.
        let next = lower(&planned, &first, 2, 1_050_000, 1_000_000, 4.0).unwrap();
        assert_eq!(next.bitrate, Some(1_594_285));
        // Sound is not scaled: 128 kbit/s for 4 s is 64,000 bytes of the 1,050,000.
        let planned_loud = encode_of(Format::Mp4, 480, 15, true);
        let loud = capped(&planned_loud, 1_000_000, 4.0);
        let next = lower(&planned_loud, &loud, 2, 1_050_000, 1_000_000, 4.0).unwrap();
        assert_eq!(
            next.bitrate,
            Some((1_732_000.0 * 836_000.0 / 986_000.0) as u64)
        );
        assert_eq!(next.audio_bitrate, 128_000);
        assert_eq!((next.width, next.fps), (first.width, first.fps));
        // Nothing lower than the floor, and no more than MAX_ATTEMPTS encodes.
        let floor = Encode {
            bitrate: Some(MIN_VIDEO_BITRATE),
            ..first.clone()
        };
        assert_eq!(lower(&planned, &floor, 3, 5_000_000, 1_000_000, 4.0), None);
        assert_eq!(
            lower(&planned, &next, MAX_ATTEMPTS, 2_000_000, 1_000_000, 4.0),
            None
        );
    }

    #[test]
    fn gif_and_webp_walk_a_ladder_of_smaller_settings_and_stop_at_its_floor() {
        for format in [Format::Gif, Format::Webp] {
            let first = encode_of(format, 480, 15, false);
            let mut rungs = vec![first.clone()];
            while let Some(next) = lower(&first, rungs.last().unwrap(), rungs.len(), 9, 1, 3.0) {
                rungs.push(next);
            }
            assert_eq!(rungs.len(), MAX_ATTEMPTS, "{format}");
            for pair in rungs.windows(2) {
                let (a, b) = (&pair[0], &pair[1]);
                assert!(
                    b.width <= a.width && b.fps <= a.fps && b.quality <= a.quality,
                    "{format}: {a:?} then {b:?}"
                );
                assert_ne!(a, b);
            }
            let floor = rungs.last().unwrap();
            assert_eq!((floor.width, floor.fps), (192, 8.0), "{format}");
            assert!(floor.quality < first.quality);
        }
    }

    #[test]
    fn the_ladder_never_widens_a_picture_and_skips_rungs_that_change_nothing() {
        // A 100 px picture is already under the 160 px floor, and a 5 fps source is under every
        // rung's frame rate: only the quality can still go down.
        let narrow = plan(
            &settings(Format::Gif, 100, 5, false, None),
            &facts(100, 100, 5.0, false),
        )
        .unwrap();
        let mut rungs = vec![narrow.clone()];
        while let Some(next) = lower(&narrow, rungs.last().unwrap(), rungs.len(), 9, 1, 3.0) {
            rungs.push(next);
        }
        assert!(rungs.iter().all(|r| r.width == 100 && r.fps == 5.0));
        assert_eq!(
            rungs.iter().map(|r| r.quality).collect::<Vec<_>>(),
            [256, 128, 96, 64, 48]
        );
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
