//! Facts about a source video, read with ffprobe.

use crate::{
    Error, Result,
    ffmpeg::{find_tool, no_window},
};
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

const PROBE_ENTRIES: &str = "format=format_name,duration:stream=index,codec_type,width,height,avg_frame_rate,r_frame_rate,duration:stream_disposition=attached_pic:stream_side_data=rotation";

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
    no_window(&mut command);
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
    format_name: Option<String>,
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
    disposition: Option<Disposition>,
}

#[derive(Deserialize)]
struct Disposition {
    attached_pic: Option<u8>,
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
        // Cover art in an audio file is a "video" stream too.
        .find(|s| {
            s.codec_type.as_deref() == Some("video")
                && s.disposition.as_ref().and_then(|d| d.attached_pic) != Some(1)
        })
        .ok_or_else(|| Error("it has no picture".into()))?;
    // A single image (JPEG, BMP, ...) has a picture and a 0.04 s length, but is not a video.
    let still = |name: &str| name == "image2" || name.ends_with("_pipe");
    if probe
        .format
        .as_ref()
        .and_then(|f| f.format_name.as_deref())
        .is_some_and(still)
    {
        return Err(Error("it is a still picture".into()));
    }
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
    // The faster of the average and the stream's own rate: a variable-rate recording that sat
    // still for a while has a low average but plays at the faster rate.
    let fps = [&video.avg_frame_rate, &video.r_frame_rate]
        .into_iter()
        .filter_map(|rate| rate.as_deref().and_then(frame_rate))
        .filter(|fps| *fps > 0.0)
        .max_by(f64::total_cmp)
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
    fn a_variable_rate_source_plays_at_its_fastest_rate_not_its_average() {
        // A phone screen recording: still for long stretches, so the average is far below.
        let f = facts(
            r#"{"format":{"duration":"6.0"},"streams":[{"codec_type":"video","width":10,"height":10,"avg_frame_rate":"33/6","r_frame_rate":"30/1"}]}"#,
        )
        .unwrap();
        assert_eq!(f.fps, 30.0);
    }

    #[test]
    fn cover_art_and_still_pictures_are_not_a_picture_of_a_video() {
        let cover = r#"{"format":{"format_name":"mp3","duration":"3.0"},"streams":[{"codec_type":"audio"},{"codec_type":"video","width":64,"height":64,"avg_frame_rate":"90000/1","disposition":{"attached_pic":1}}]}"#;
        let Error(why) = facts(cover).expect_err("cover art is not a picture");
        assert!(why.contains("no picture"), "{why}");
        let still = r#"{"format":{"format_name":"image2","duration":"0.04"},"streams":[{"codec_type":"video","width":64,"height":64,"avg_frame_rate":"25/1","disposition":{"attached_pic":0}}]}"#;
        let Error(why) = facts(still).expect_err("a still is not a video");
        assert!(why.contains("still picture"), "{why}");
        // A real picture next to cover art is still found.
        let both = cover.replace(r#""streams":["#, r#""streams":[{"codec_type":"video","width":320,"height":240,"avg_frame_rate":"30/1","disposition":{"attached_pic":0}},"#);
        assert_eq!(facts(&both).unwrap().width, 320);
    }

    #[test]
    fn something_without_a_picture_or_a_length_is_refused() {
        assert!(
            facts(r#"{"format":{"duration":"2"},"streams":[{"codec_type":"audio"}]}"#).is_err()
        );
        assert!(facts(r#"{"format":{},"streams":[{"codec_type":"video","width":1,"height":1,"avg_frame_rate":"1/1"}]}"#).is_err());
    }
}
