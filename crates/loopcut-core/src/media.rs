//! Facts about a source video, read with ffprobe.

use crate::{Error, Result, ffmpeg::find_tool};
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::process::Command;

/// What an agent and the validation rules need to know about a source, never its picture or sound.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceFacts {
    /// Seconds, rounded down to the millisecond so every time up to it is a valid time.
    pub length: f64,
    /// Picture size as seen upright: phone rotation is already applied.
    pub width: u32,
    pub height: u32,
    pub fps: f64,
    pub has_audio: bool,
}

const PROBE_ENTRIES: &str = "format=duration:stream=index,codec_type,width,height,avg_frame_rate,r_frame_rate,duration:stream_side_data=rotation";

/// Asks ffprobe about `source`.
pub fn probe(source: &Path) -> Result<SourceFacts> {
    if !source.is_file() {
        return Err(Error(format!(
            "source video not found: {}",
            source.display()
        )));
    }
    let ffprobe = find_tool("ffprobe").ok_or_else(|| {
        Error("ffprobe not found: set LOOPCUT_FFMPEG_DIR or install FFmpeg".into())
    })?;
    let mut command = Command::new(ffprobe);
    command
        .args([
            "-v",
            "error",
            "-of",
            "json",
            "-show_entries",
            PROBE_ENTRIES,
            "-i",
        ])
        .arg(source);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW: no console flash from the GUI exe
    }
    let out = command
        .output()
        .map_err(|e| Error(format!("cannot run ffprobe: {e}")))?;
    if !out.status.success() {
        let why = String::from_utf8_lossy(&out.stderr);
        let why = why
            .lines()
            .map(str::trim)
            .rfind(|l| !l.is_empty())
            .unwrap_or("unreadable");
        return Err(Error(format!(
            "{} is not a video LoopCut can read ({why})",
            source.display()
        )));
    }
    parse(&String::from_utf8_lossy(&out.stdout)).map_err(|Error(why)| {
        Error(format!(
            "{} is not a video LoopCut can use ({why})",
            source.display()
        ))
    })
}

#[derive(Deserialize)]
struct Probe {
    format: Option<ProbeFormat>,
    #[serde(default)]
    streams: Vec<ProbeStream>,
}

#[derive(Deserialize)]
struct ProbeFormat {
    duration: Option<String>,
}

#[derive(Deserialize)]
struct ProbeStream {
    codec_type: Option<String>,
    width: Option<u32>,
    height: Option<u32>,
    avg_frame_rate: Option<String>,
    r_frame_rate: Option<String>,
    duration: Option<String>,
    #[serde(default)]
    side_data_list: Vec<SideData>,
}

#[derive(Deserialize)]
struct SideData {
    rotation: Option<f64>,
}

fn parse(json: &str) -> Result<SourceFacts> {
    let probe: Probe =
        serde_json::from_str(json).map_err(|e| Error(format!("unexpected ffprobe output: {e}")))?;
    let video = probe
        .streams
        .iter()
        .find(|s| s.codec_type.as_deref() == Some("video"))
        .ok_or_else(|| Error("it has no picture".into()))?;
    let seconds = |text: &Option<String>| {
        text.as_deref()
            .and_then(|t| t.parse::<f64>().ok())
            .filter(|s| s.is_finite() && *s > 0.0)
    };
    let length = seconds(&probe.format.and_then(|f| f.duration))
        .or_else(|| seconds(&video.duration))
        .ok_or_else(|| Error("it has no length".into()))?;
    let (width, height) = match (video.width, video.height) {
        (Some(w), Some(h)) if w > 0 && h > 0 => (w, h),
        _ => return Err(Error("it has no picture size".into())),
    };
    let fps = [&video.avg_frame_rate, &video.r_frame_rate]
        .into_iter()
        .filter_map(|rate| rate.as_deref().and_then(frame_rate))
        .find(|fps| *fps > 0.0)
        .ok_or_else(|| Error("it has no frame rate".into()))?;
    let quarter_turn = video
        .side_data_list
        .iter()
        .find_map(|d| d.rotation)
        .is_some_and(|degrees| degrees.rem_euclid(180.0) == 90.0);
    let (width, height) = if quarter_turn {
        (height, width)
    } else {
        (width, height)
    };
    Ok(SourceFacts {
        length: (length * 1000.0 + 1e-6).floor() / 1000.0,
        width,
        height,
        fps: (fps * 1000.0).round() / 1000.0,
        has_audio: probe
            .streams
            .iter()
            .any(|s| s.codec_type.as_deref() == Some("audio")),
    })
}

/// "30000/1001" or "25" as frames per second.
fn frame_rate(text: &str) -> Option<f64> {
    match text.split_once('/') {
        Some((num, den)) => {
            Some(num.parse::<f64>().ok()? / den.parse::<f64>().ok().filter(|d| *d != 0.0)?)
        }
        None => text.parse().ok(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn facts(json: &str) -> Result<SourceFacts> {
        parse(json)
    }

    #[test]
    fn a_turned_phone_picture_is_reported_upright_in_either_direction() {
        for rotation in ["90", "-90", "270"] {
            let f = facts(&format!(
                r#"{{"format":{{"duration":"2.0"}},"streams":[{{"codec_type":"video","width":1920,"height":1080,"avg_frame_rate":"30/1","side_data_list":[{{"rotation":{rotation}}}]}}]}}"#
            ))
            .unwrap();
            assert_eq!((f.width, f.height), (1080, 1920), "rotation {rotation}");
        }
        let flipped = facts(
            r#"{"format":{"duration":"2.0"},"streams":[{"codec_type":"video","width":1920,"height":1080,"avg_frame_rate":"30/1","side_data_list":[{"rotation":180}]}]}"#,
        )
        .unwrap();
        assert_eq!((flipped.width, flipped.height), (1920, 1080));
    }

    #[test]
    fn frame_rate_falls_back_to_the_stream_rate_and_length_to_the_stream_length() {
        let f = facts(
            r#"{"format":{},"streams":[{"codec_type":"video","width":10,"height":10,"avg_frame_rate":"0/0","r_frame_rate":"30000/1001","duration":"3.0009"}]}"#,
        )
        .unwrap();
        assert_eq!(f.fps, 29.97);
        assert_eq!(f.length, 3.0, "length is rounded down to the millisecond");
        assert!(!f.has_audio);
    }

    #[test]
    fn something_without_a_picture_or_a_length_is_refused() {
        assert!(
            facts(r#"{"format":{"duration":"2"},"streams":[{"codec_type":"audio"}]}"#).is_err()
        );
        assert!(facts(r#"{"format":{},"streams":[{"codec_type":"video","width":1,"height":1,"avg_frame_rate":"1/1"}]}"#).is_err());
    }
}
