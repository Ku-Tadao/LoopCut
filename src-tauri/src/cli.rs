//! The command line: parses arguments, calls the core, prints the result. It holds no edit or
//! validation logic.

use clap::{Args, Parser, Subcommand};
use loopcut_core::export::{self, Progress};
use loopcut_core::project::{
    self, ClipChange, Crop, Field, Format, Loaded, Overrides, SettingsChange,
};
use loopcut_core::{Error, Result, media, recents};
use serde_json::json;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// Cut sections out of a video and export them as GIF, WebP, WebM or MP4.
///
/// Every command takes the path of the source video or of its project file.
#[derive(Parser)]
#[command(bin_name = "loopcut", version, about)]
pub struct Cli {
    /// A video or project to open in the window.
    pub path: Option<PathBuf>,

    #[command(subcommand)]
    pub command: Option<Command>,

    /// Print machine-readable JSON instead of text.
    #[arg(long, global = true)]
    pub json: bool,
}

#[derive(Subcommand)]
pub enum Command {
    /// Create the project for a source video, in LoopCut's projects folder.
    Init { source: PathBuf },
    /// Print a project and the facts of its source.
    Show { path: PathBuf },
    /// Print the facts of a source: length, upright picture size, frame rate, sound.
    Info { path: PathBuf },
    /// Add, change or remove clips.
    #[command(subcommand)]
    Clip(ClipCommand),
    /// Add, change or remove bookmarks.
    #[command(subcommand)]
    Bookmark(BookmarkCommand),
    /// Change export settings, of the project or of one clip.
    #[command(subcommand)]
    Settings(SettingsCommand),
    /// Export every clip whose export is on, or one clip, as files. Ctrl-C cancels and removes
    /// the unfinished file.
    Export(ExportArgs),
    /// Print the projects opened lately, most recent first, one path per line.
    Recents,
    /// Run the MCP server on stdin and stdout, for an agent in Claude Desktop or Claude Code.
    Mcp,
}

#[derive(Subcommand)]
#[command(subcommand_required = true, arg_required_else_help = false)]
pub enum ClipCommand {
    /// Add a clip.
    Add {
        path: PathBuf,
        /// In point, in seconds.
        #[arg(long = "in", allow_negative_numbers = true)]
        in_point: f64,
        /// Out point, in seconds.
        #[arg(long = "out", allow_negative_numbers = true)]
        out_point: f64,
        /// Defaults to "clip N".
        #[arg(long)]
        name: Option<String>,
        /// Keep the clip out of exports.
        #[arg(long)]
        no_export: bool,
    },
    /// Change a clip's in point, out point, name or export switch.
    Set {
        path: PathBuf,
        id: String,
        #[arg(long = "in", allow_negative_numbers = true)]
        in_point: Option<f64>,
        #[arg(long = "out", allow_negative_numbers = true)]
        out_point: Option<f64>,
        #[arg(long)]
        name: Option<String>,
        /// Include the clip in exports.
        #[arg(long, conflicts_with = "no_export")]
        export: bool,
        /// Keep the clip out of exports.
        #[arg(long)]
        no_export: bool,
    },
    /// Remove a clip.
    Rm { path: PathBuf, id: String },
}

#[derive(Subcommand)]
#[command(subcommand_required = true, arg_required_else_help = false)]
pub enum BookmarkCommand {
    /// Add a bookmark.
    Add {
        path: PathBuf,
        /// Where, in seconds.
        #[arg(long, allow_negative_numbers = true)]
        at: f64,
        /// Defaults to "bookmark N".
        #[arg(long)]
        name: Option<String>,
    },
    /// Move or rename a bookmark.
    Set {
        path: PathBuf,
        id: String,
        #[arg(long, allow_negative_numbers = true)]
        at: Option<f64>,
        #[arg(long)]
        name: Option<String>,
    },
    /// Remove a bookmark.
    Rm { path: PathBuf, id: String },
}

#[derive(Subcommand)]
#[command(subcommand_required = true, arg_required_else_help = false)]
pub enum SettingsCommand {
    /// Set export settings. With --clip they apply to that clip alone and replace the project's.
    Set(SetSettings),
}

#[derive(Args)]
pub struct SetSettings {
    path: PathBuf,
    /// Change this clip's own settings instead of the project's.
    #[arg(long, value_name = "ID")]
    clip: Option<String>,
    /// gif, webp, webm or mp4.
    #[arg(long)]
    format: Option<Format>,
    /// Width in pixels.
    #[arg(long, allow_negative_numbers = true)]
    width: Option<i64>,
    /// Frames per second, a whole number.
    #[arg(long, allow_negative_numbers = true)]
    fps: Option<i64>,
    /// Size target in MB (1 MB = 1,000,000 bytes): exports are made to fit under it.
    #[arg(
        long,
        value_name = "MB",
        allow_negative_numbers = true,
        conflicts_with = "no_size_target"
    )]
    size_target: Option<f64>,
    /// No size target: exports are not limited in size.
    #[arg(long)]
    no_size_target: bool,
    /// Keep sound (WebM and MP4 only).
    #[arg(long, conflicts_with = "no_audio")]
    audio: bool,
    /// Drop sound.
    #[arg(long)]
    no_audio: bool,
    /// Keep this part of the upright picture, as fractions of it from 0 to 1.
    #[arg(long, value_name = "X,Y,W,H", value_parser = parse_crop, allow_hyphen_values = true, conflicts_with = "no_crop")]
    crop: Option<Crop>,
    /// Keep the whole picture.
    #[arg(long)]
    no_crop: bool,
    /// Take a setting back: off the clip so the project's applies again, or on the project back
    /// to its default. One of format, width, fps, size-target, audio, crop. Repeatable.
    #[arg(long, value_name = "SETTING")]
    reset: Vec<Field>,
}

/// The settings given here apply to this run only and replace the clip's and the project's.
#[derive(Args)]
pub struct ExportArgs {
    path: PathBuf,
    /// Export only this clip, even if its export is off.
    #[arg(long, value_name = "ID")]
    clip: Option<String>,
    /// gif, webp, webm or mp4.
    #[arg(long)]
    format: Option<Format>,
    /// Width in pixels (never larger than the picture).
    #[arg(long)]
    width: Option<u32>,
    /// Frames per second, a whole number (never above the source's).
    #[arg(long)]
    fps: Option<u32>,
    /// Size target in MB (1 MB = 1,000,000 bytes): the file is made to fit under it.
    #[arg(
        long,
        value_name = "MB",
        allow_negative_numbers = true,
        conflicts_with = "no_size_target"
    )]
    size_target: Option<f64>,
    /// No size target: the file is not limited in size.
    #[arg(long)]
    no_size_target: bool,
    /// Keep sound (WebM and MP4 only).
    #[arg(long, conflicts_with = "no_audio")]
    audio: bool,
    /// Drop sound.
    #[arg(long)]
    no_audio: bool,
    /// Keep this part of the upright picture, as fractions of it from 0 to 1.
    #[arg(long, value_name = "X,Y,W,H", value_parser = parse_crop, allow_hyphen_values = true, conflicts_with = "no_crop")]
    crop: Option<Crop>,
    /// Keep the whole picture.
    #[arg(long)]
    no_crop: bool,
    /// Write the files here (made if missing) instead of beside the source.
    #[arg(long, value_name = "DIR")]
    out: Option<PathBuf>,
}

fn parse_crop(text: &str) -> std::result::Result<Crop, String> {
    let parts: Vec<f64> = text
        .split(',')
        .map(|p| p.trim().parse())
        .collect::<std::result::Result<_, _>>()
        .map_err(|_| "crop is four numbers: x,y,w,h".to_string())?;
    match parts[..] {
        [x, y, w, h] => Ok(Crop { x, y, w, h }),
        _ => Err("crop is four numbers: x,y,w,h".into()),
    }
}

/// `--flag` / `--no-flag` as `Some(true)`, `Some(false)` or `None`.
fn switch(on: bool, off: bool) -> Option<bool> {
    if on {
        Some(true)
    } else if off {
        Some(false)
    } else {
        None
    }
}

/// Parses the process arguments. A usage mistake is reported as one line on stderr, exit code 2,
/// like every other failure; `--help` and `--version` print as clap does and exit 0.
pub fn parse() -> Cli {
    let cli = Cli::try_parse().unwrap_or_else(|e| {
        if !e.use_stderr() {
            e.exit();
        }
        // "error: <reason>", or "error: <what is missing>:" followed by one line per name.
        let text = e.to_string();
        let mut lines = text.lines().map(str::trim).filter(|l| !l.is_empty());
        let mut reason = lines
            .next()
            .unwrap_or("bad arguments")
            .trim_start_matches("error: ")
            .to_string();
        if reason.ends_with(':') {
            let names: Vec<_> = lines.take_while(|l| l.starts_with(['-', '<'])).collect();
            reason += &format!(" {}", names.join(", "));
        }
        eprintln!("loopcut: {reason}");
        std::process::exit(2)
    });
    // A mistyped subcommand looks like a path; say so instead of opening an empty window.
    if let Some(path) = cli.path.as_ref().filter(|p| !p.exists()) {
        eprintln!("loopcut: no such file or command: {}", path.display());
        std::process::exit(2);
    }
    cli
}

/// Runs a command and returns the process exit code: 0, or 1 with a one-line reason on stderr.
pub fn run(command: Command, json: bool) -> i32 {
    match execute(command, json) {
        Ok(()) => 0,
        Err(Error(why)) => {
            eprintln!("loopcut: {}", why.lines().next().unwrap_or("failed"));
            1
        }
    }
}

fn execute(command: Command, json: bool) -> Result<()> {
    match command {
        Command::Recents => {
            let projects = recents::default_file()
                .map(|file| recents::list(&file))
                .unwrap_or_default();
            if json {
                println!("{}", json!({ "projects": projects }));
            }
            for project in projects.iter().filter(|_| !json) {
                println!("{}", project.display());
            }
        }
        Command::Mcp => crate::mcp::serve()?,
        Command::Init { source } => {
            let loaded = project::create(&source)?;
            print(
                json,
                &loaded,
                None,
                format!("created {}", loaded.path.display()),
            );
        }
        Command::Show { path } => {
            let loaded = project::open(&path)?;
            print(json, &loaded, None, describe(&loaded));
        }
        Command::Info { path } => {
            let source = if path.to_string_lossy().ends_with(project::FILE_SUFFIX) {
                let loaded = project::open(&path)?;
                remember(&loaded);
                loaded.project.source_path(&loaded.path)
            } else {
                path
            };
            let facts = media::probe(&source)?;
            if json {
                println!("{}", json!({ "source": source, "facts": facts }));
            } else {
                println!("{}: {}", source.display(), facts_line(&facts));
            }
        }
        Command::Clip(ClipCommand::Add {
            path,
            in_point,
            out_point,
            name,
            no_export,
        }) => {
            let (loaded, id) = project::update(&path, |p| {
                Ok(p.add_clip(name, in_point, out_point, !no_export))
            })?;
            let clip = loaded.project.clips.iter().find(|c| c.id == id).unwrap();
            print(
                json,
                &loaded,
                Some(&id),
                format!(
                    "added clip {id} {:?}, {} - {} s",
                    clip.name, clip.in_point, clip.out_point
                ),
            );
        }
        Command::Clip(ClipCommand::Set {
            path,
            id,
            in_point,
            out_point,
            name,
            export,
            no_export,
        }) => {
            let change = ClipChange {
                name,
                in_point,
                out_point,
                export: switch(export, no_export),
            };
            if change.is_empty() {
                return Err(nothing_to_change(
                    "--in, --out, --name, --export or --no-export",
                ));
            }
            let (loaded, ()) = project::update(&path, |p| p.set_clip(&id, change))?;
            print(json, &loaded, Some(&id), format!("changed clip {id}"));
        }
        Command::Clip(ClipCommand::Rm { path, id }) => {
            let (loaded, ()) = project::update(&path, |p| p.remove_clip(&id))?;
            print(json, &loaded, None, format!("removed clip {id}"));
        }
        Command::Bookmark(BookmarkCommand::Add { path, at, name }) => {
            let (loaded, id) = project::update(&path, |p| Ok(p.add_bookmark(name, at)))?;
            let bookmark = loaded
                .project
                .bookmarks
                .iter()
                .find(|b| b.id == id)
                .unwrap();
            print(
                json,
                &loaded,
                Some(&id),
                format!(
                    "added bookmark {id} {:?} at {} s",
                    bookmark.name, bookmark.at
                ),
            );
        }
        Command::Bookmark(BookmarkCommand::Set { path, id, at, name }) => {
            if at.is_none() && name.is_none() {
                return Err(nothing_to_change("--at or --name"));
            }
            let (loaded, ()) = project::update(&path, |p| p.set_bookmark(&id, name, at))?;
            print(json, &loaded, Some(&id), format!("changed bookmark {id}"));
        }
        Command::Bookmark(BookmarkCommand::Rm { path, id }) => {
            let (loaded, ()) = project::update(&path, |p| p.remove_bookmark(&id))?;
            print(json, &loaded, None, format!("removed bookmark {id}"));
        }
        Command::Settings(SettingsCommand::Set(s)) => {
            let change = SettingsChange {
                format: s.format,
                width: s.width,
                fps: s.fps,
                size_target_mb: s.size_target.map(Some).or(s.no_size_target.then_some(None)),
                audio: switch(s.audio, s.no_audio),
                crop: s.crop.map(Some).or(s.no_crop.then_some(None)),
                reset: s.reset,
            };
            if change.is_empty() {
                return Err(nothing_to_change(
                    "--format, --width, --fps, --size-target, --no-size-target, --audio, --no-audio, --crop, --no-crop or --reset",
                ));
            }
            let (loaded, ()) =
                project::update(&s.path, |p| p.set_settings(s.clip.as_deref(), change))?;
            let whose = s
                .clip
                .map_or("project".to_string(), |id| format!("clip {id}"));
            print(json, &loaded, None, format!("changed settings of {whose}"));
        }
        Command::Export(a) => {
            let loaded = project::open(&a.path)?;
            remember(&loaded);
            let overrides = Overrides {
                format: a.format,
                width: a.width,
                fps: a.fps,
                size_target_mb: a.size_target.map(Some).or(a.no_size_target.then_some(None)),
                audio: switch(a.audio, a.no_audio),
                crop: a.crop.map(Some).or(a.no_crop.then_some(None)),
            };
            let cancel = Arc::new(AtomicBool::new(false));
            let on_ctrl_c = Arc::clone(&cancel);
            // If no handler can be set, Ctrl-C ends the process as usual.
            let _ = ctrlc::set_handler(move || on_ctrl_c.store(true, Ordering::Relaxed));
            // The attempt of the clip being exported that was last announced.
            let mut tried = 1;
            let result = export::export(
                &loaded,
                a.clip.as_deref(),
                &overrides,
                a.out.as_deref(),
                &cancel,
                &mut |progress| {
                    if json {
                        return;
                    }
                    match progress {
                        Progress::Started { clip, index, total } => {
                            tried = 1;
                            println!(
                                "[{index}/{total}] exporting clip {} {:?}",
                                clip.id, clip.name
                            );
                        }
                        Progress::Encoding {
                            attempt, encode, ..
                        } if attempt > tried => {
                            tried = attempt;
                            println!("  over the size target; attempt {attempt}: {encode}");
                        }
                        Progress::Finished { file, .. } => {
                            let size = std::fs::metadata(file).map_or(0, |m| m.len());
                            println!("  wrote {} ({} MB)", file.display(), megabytes(size));
                        }
                        Progress::Encoding { .. } => {}
                    }
                },
            );
            // On a failure the files of the clips finished before it are still reported.
            let (exported, error) = match result {
                Ok(exported) => (exported, None),
                Err(failed) => (failed.exported, Some(failed.error)),
            };
            if json && (error.is_none() || !exported.is_empty()) {
                println!("{}", json!({ "exported": exported }));
            }
            if let Some(error) = error {
                return Err(error);
            }
        }
    }
    Ok(())
}

/// Puts a project on the recents list. The list is only a convenience, so a failure to write it
/// never fails what the user asked for.
pub(crate) fn remember(loaded: &Loaded) {
    if let Some(file) = recents::default_file() {
        let path = std::path::absolute(&loaded.path).unwrap_or_else(|_| loaded.path.clone());
        let _ = recents::add(&file, &path);
    }
}

/// A size in bytes as MB (1 MB = 1,000,000 bytes), without trailing zeros: `0.3`, `12.5`.
fn megabytes(bytes: u64) -> String {
    let text = format!("{:.3}", bytes as f64 / 1e6);
    text.trim_end_matches('0').trim_end_matches('.').to_string()
}

pub(crate) fn nothing_to_change(options: &str) -> Error {
    Error(format!("nothing to change: give at least one of {options}"))
}

/// One line for a success without `--json`, or the project and its source facts with it. Every
/// command that edits or shows a project reports through here, so it is remembered here.
fn print(json: bool, loaded: &Loaded, id: Option<&str>, line: String) {
    remember(loaded);
    if json {
        println!("{}", loaded.report(id));
    } else {
        println!("{line}");
    }
}

fn facts_line(f: &media::SourceFacts) -> String {
    format!(
        "{:.3} s, {}x{}, {} fps, {}",
        f.length,
        f.width,
        f.height,
        f.fps,
        if f.has_audio { "sound" } else { "no sound" }
    )
}

fn describe(loaded: &Loaded) -> String {
    let p = &loaded.project;
    let mut out = format!(
        "{} (version {})\nsource: {}: {}\n",
        loaded.path.display(),
        p.version,
        p.source,
        facts_line(&loaded.facts)
    );
    out += &format!("settings: {}\n", settings_line(&p.settings));
    out += "clips:\n";
    for c in &p.clips {
        let overrides = serde_json::to_string(&c.settings).unwrap();
        out += &format!(
            "  {}  {:?}  {:.3} - {:.3} s ({:.3} s)  {}{}\n",
            c.id,
            c.name,
            c.in_point,
            c.out_point,
            c.out_point - c.in_point,
            if c.export { "export" } else { "not exported" },
            if overrides == "{}" {
                String::new()
            } else {
                format!("  settings {overrides}")
            },
        );
    }
    out += "bookmarks:\n";
    for b in &p.bookmarks {
        out += &format!("  {}  {:?}  {:.3} s\n", b.id, b.name, b.at);
    }
    out.trim_end().to_string()
}

fn settings_line(s: &project::Settings) -> String {
    let crop = s.crop.map_or("no crop".to_string(), |c| {
        format!("crop {},{},{},{}", c.x, c.y, c.w, c.h)
    });
    let size = s.size_target_mb.map_or("no size target".to_string(), |mb| {
        format!("size target {mb} MB")
    });
    format!(
        "{}, width {}, {} fps, {size}, {}, {crop}",
        s.format,
        s.width,
        s.fps,
        if s.audio { "sound on" } else { "sound off" }
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str]) -> Cli {
        Cli::try_parse_from(std::iter::once("loopcut").chain(args.iter().copied()))
            .unwrap_or_else(|e| panic!("{e}"))
    }

    #[test]
    fn a_bare_path_is_left_for_the_window_and_is_not_a_command() {
        for path in ["some.mp4", "C:\\clips\\some.mp4.loopcut.json"] {
            let cli = parse(&[path]);
            assert_eq!(cli.path, Some(PathBuf::from(path)));
            assert!(cli.command.is_none());
        }
        assert!(parse(&[]).path.is_none());
    }

    #[test]
    fn a_subcommand_is_a_command_even_with_a_path_after_it() {
        let cli = parse(&["show", "some.mp4"]);
        assert!(cli.path.is_none() && matches!(cli.command, Some(Command::Show { .. })));
    }

    #[test]
    fn json_is_accepted_after_any_subcommand() {
        assert!(parse(&["clip", "rm", "x.mp4", "c1", "--json"]).json);
    }
}
