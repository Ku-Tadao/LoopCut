//! The FFmpeg this machine would use must be able to produce all four export formats.

use loopcut_core::ffmpeg::find_tool;
use std::process::Command;

fn ffmpeg_lists(flag: &str) -> String {
    let ffmpeg = find_tool("ffmpeg").expect(
        "ffmpeg not found: run `node scripts/fetch-ffmpeg.mjs` then `cargo build --workspace`",
    );
    let out = Command::new(&ffmpeg)
        .args(["-hide_banner", flag])
        .output()
        .unwrap();
    assert!(out.status.success(), "{} {flag} failed", ffmpeg.display());
    println!("using {}", ffmpeg.display());
    String::from_utf8_lossy(&out.stdout).into_owned()
}

/// True if some line of an `-encoders` / `-filters` listing has `name` as its second word.
fn lists(listing: &str, name: &str) -> bool {
    listing
        .lines()
        .any(|line| line.split_whitespace().nth(1) == Some(name))
}

#[test]
fn found_ffmpeg_has_every_encoder_the_four_formats_need() {
    let encoders = ffmpeg_lists("-encoders");
    let needed = [
        "gif",          // GIF
        "libwebp_anim", // animated WebP
        "libvpx-vp9",   // WebM video
        "libopus",      // WebM audio
        "libx264",      // MP4 video
        "aac",          // MP4 audio
    ];
    let missing: Vec<_> = needed
        .iter()
        .filter(|name| !lists(&encoders, name))
        .collect();
    assert!(missing.is_empty(), "FFmpeg lacks encoders: {missing:?}");
}

#[test]
fn found_ffmpeg_has_the_gif_palette_filters() {
    let filters = ffmpeg_lists("-filters");
    for name in ["palettegen", "paletteuse"] {
        assert!(lists(&filters, name), "FFmpeg lacks filter {name}");
    }
}

#[test]
fn ffprobe_is_found_and_runs() {
    let ffprobe = find_tool("ffprobe").expect("ffprobe not found");
    assert!(
        Command::new(ffprobe)
            .arg("-version")
            .output()
            .unwrap()
            .status
            .success()
    );
}
