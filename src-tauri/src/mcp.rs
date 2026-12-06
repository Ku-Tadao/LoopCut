//! `loopcut mcp`: an MCP server on stdio. Every tool is a thin call into `loopcut_core`, so an
//! Agent is held to the same rules as the command line and the window, and a refused change leaves
//! the project file as it was. An Agent gets the project and the facts of the source, as text; no
//! tool takes or returns picture, sound or transcripts. Stdout is the protocol, nothing else may
//! be written to it.

use crate::cli::{nothing_to_change, remember};
use loopcut_core::export;
use loopcut_core::project::{self, ClipChange, Crop, Field, Overrides, Project, SettingsChange};
use loopcut_core::{Error, recents};
use rmcp::handler::server::wrapper::Parameters;
use rmcp::service::RequestContext;
use rmcp::{RoleServer, ServiceExt, tool, tool_handler, tool_router, transport::stdio};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::json;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// Runs the server until the client closes stdin.
pub fn serve() -> loopcut_core::Result<()> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| Error(format!("cannot start the MCP server: {e}")))?;
    runtime.block_on(async {
        let running = LoopCut
            .serve(stdio())
            .await
            .map_err(|e| Error(format!("MCP handshake failed: {e}")))?;
        running
            .waiting()
            .await
            .map_err(|e| Error(format!("MCP server stopped: {e}")))?;
        Ok(())
    })
}

#[derive(Clone)]
struct LoopCut;

/// A tool's answer: JSON text, or the reason it was refused (also text, with `isError` set).
type Reply = Result<String, String>;

#[derive(Deserialize, JsonSchema)]
struct PathArg {
    /// The project file (`demo.mp4.loopcut.json`) or the source video it belongs to.
    path: String,
}

#[derive(Deserialize, JsonSchema)]
struct ClipAdd {
    /// The project file or its source video.
    path: String,
    /// In point, in seconds.
    #[serde(rename = "in")]
    in_point: f64,
    /// Out point, in seconds.
    #[serde(rename = "out")]
    out_point: f64,
    /// Defaults to "clip N".
    name: Option<String>,
    /// Whether the clip is part of exports. Default true.
    export: Option<bool>,
}

#[derive(Deserialize, JsonSchema)]
struct ClipSet {
    /// The project file or its source video.
    path: String,
    /// The clip's id, like "c1".
    id: String,
    /// New in point, in seconds.
    #[serde(rename = "in")]
    in_point: Option<f64>,
    /// New out point, in seconds.
    #[serde(rename = "out")]
    out_point: Option<f64>,
    name: Option<String>,
    /// Whether the clip is part of exports.
    export: Option<bool>,
}

#[derive(Deserialize, JsonSchema)]
struct IdArg {
    /// The project file or its source video.
    path: String,
    /// The id of the clip or bookmark, like "c1" or "b1".
    id: String,
}

#[derive(Deserialize, JsonSchema)]
struct BookmarkAdd {
    /// The project file or its source video.
    path: String,
    /// Where, in seconds.
    at: f64,
    /// Defaults to "bookmark N".
    name: Option<String>,
}

#[derive(Deserialize, JsonSchema)]
struct BookmarkSet {
    /// The project file or its source video.
    path: String,
    /// The bookmark's id, like "b1".
    id: String,
    at: Option<f64>,
    name: Option<String>,
}

/// The part of the upright picture to keep, as fractions of it from 0 to 1.
#[derive(Deserialize, JsonSchema)]
struct CropArg {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
}

impl From<CropArg> for Crop {
    fn from(c: CropArg) -> Crop {
        Crop {
            x: c.x,
            y: c.y,
            w: c.w,
            h: c.h,
        }
    }
}

#[derive(Deserialize, JsonSchema)]
struct SettingsSet {
    /// The project file or its source video.
    path: String,
    /// Change this clip's own export settings (which replace the project's) instead of the project's.
    clip: Option<String>,
    /// gif, webp, webm or mp4.
    format: Option<String>,
    /// Width in pixels, a positive whole number.
    width: Option<i64>,
    /// Frames per second, a positive whole number.
    fps: Option<i64>,
    /// Size target in MB (1 MB = 1,000,000 bytes).
    size_target_mb: Option<f64>,
    /// No size target: exports are not limited in size. Not together with `size_target_mb`.
    no_size_target: Option<bool>,
    /// Keep sound (WebM and MP4 only).
    audio: Option<bool>,
    /// Keep this part of the upright picture.
    crop: Option<CropArg>,
    /// Keep the whole picture. Not together with `crop`.
    no_crop: Option<bool>,
    /// Settings to take back: off the clip so the project's applies again, or on the project back
    /// to its default. Each one of format, width, fps, size-target, audio, crop.
    reset: Option<Vec<String>>,
}

/// The settings given here apply to this run only and replace the clip's and the project's.
#[derive(Deserialize, JsonSchema)]
struct ExportArgs {
    /// The project file or its source video.
    path: String,
    /// Export only this clip (by id), even if its export is off. Default: every clip whose export is on.
    clip: Option<String>,
    /// gif, webp, webm or mp4.
    format: Option<String>,
    /// Width in pixels (never larger than the picture).
    width: Option<i64>,
    /// Frames per second (never above the source's).
    fps: Option<i64>,
    /// Size target in MB (1 MB = 1,000,000 bytes): the file is made to fit under it.
    size_target_mb: Option<f64>,
    /// No size target: the file is not limited in size. Not together with `size_target_mb`.
    no_size_target: Option<bool>,
    /// Keep sound (WebM and MP4 only).
    audio: Option<bool>,
    /// Keep this part of the upright picture.
    crop: Option<CropArg>,
    /// Keep the whole picture. Not together with `crop`.
    no_crop: Option<bool>,
    /// Write the files here (made if missing) instead of beside the source.
    out_dir: Option<String>,
}

/// Opens the project, applies `edit` and saves it, then answers with the changed project. The
/// answer carries `id` when `edit` returns one.
fn changed(
    path: &str,
    edit: impl FnOnce(&mut Project) -> loopcut_core::Result<Option<String>>,
) -> Reply {
    let (loaded, id) = project::update(Path::new(path), edit).map_err(|e| e.0)?;
    remember(&loaded);
    Ok(loaded.report(id.as_deref()).to_string())
}

/// A value and its "none" switch as the core wants them: `Some(Some(v))`, `Some(None)` or `None`.
fn choice<T>(
    value: Option<T>,
    none: Option<bool>,
    (name, none_name): (&str, &str),
) -> Result<Option<Option<T>>, String> {
    match (value, none) {
        (Some(_), Some(true)) => Err(format!("give either {name} or {none_name}, not both")),
        (Some(v), _) => Ok(Some(Some(v))),
        (None, Some(true)) => Ok(Some(None)),
        (None, _) => Ok(None),
    }
}

fn crop_choice(
    crop: Option<CropArg>,
    no_crop: Option<bool>,
) -> Result<Option<Option<Crop>>, String> {
    choice(crop.map(Crop::from), no_crop, ("crop", "no_crop"))
}

fn size_target_choice(mb: Option<f64>, none: Option<bool>) -> Result<Option<Option<f64>>, String> {
    choice(mb, none, ("size_target_mb", "no_size_target"))
}

#[tool_router]
impl LoopCut {
    #[tool(
        description = "The projects opened lately, most recent first, as paths of project files. Projects whose file is gone are left out.",
        annotations(read_only_hint = true)
    )]
    fn list_recent_projects(&self) -> Reply {
        let projects = recents::default_file()
            .map(|f| recents::list(&f))
            .unwrap_or_default();
        Ok(json!({ "projects": projects }).to_string())
    }

    #[tool(
        description = "Create the project for a source video. Refuses if one exists. Takes the source video (or its project file's path). Returns the project and the facts of the source."
    )]
    fn create_project(&self, Parameters(a): Parameters<PathArg>) -> Reply {
        let loaded = project::create(Path::new(&a.path)).map_err(|e| e.0)?;
        remember(&loaded);
        Ok(loaded.report(None).to_string())
    }

    #[tool(
        description = "Read a project and the facts of its source (length in seconds, upright picture size, frame rate, whether it has sound). Times are seconds from the start of the source. You never get the picture or the sound.",
        annotations(read_only_hint = true)
    )]
    fn read_project(&self, Parameters(a): Parameters<PathArg>) -> Reply {
        let loaded = project::open(Path::new(&a.path)).map_err(|e| e.0)?;
        remember(&loaded);
        Ok(loaded.report(None).to_string())
    }

    #[tool(
        description = "Add a clip: a named range of the source from an in point to an out point, 0.1 s or longer, inside the source. Returns the changed project and the new clip's id."
    )]
    fn add_clip(&self, Parameters(a): Parameters<ClipAdd>) -> Reply {
        changed(&a.path, |p| {
            Ok(Some(p.add_clip(
                a.name,
                a.in_point,
                a.out_point,
                a.export.unwrap_or(true),
            )))
        })
    }

    #[tool(
        description = "Change a clip's in point, out point, name or export switch. Give at least one. Returns the changed project."
    )]
    fn set_clip(&self, Parameters(a): Parameters<ClipSet>) -> Reply {
        let change = ClipChange {
            name: a.name,
            in_point: a.in_point,
            out_point: a.out_point,
            export: a.export,
        };
        if change.is_empty() {
            return Err(nothing_to_change("in, out, name or export").0);
        }
        changed(&a.path, |p| {
            p.set_clip(&a.id, change).map(|()| Some(a.id.clone()))
        })
    }

    #[tool(description = "Remove a clip. Returns the changed project.")]
    fn remove_clip(&self, Parameters(a): Parameters<IdArg>) -> Reply {
        changed(&a.path, |p| p.remove_clip(&a.id).map(|()| None))
    }

    #[tool(
        description = "Add a bookmark: a named single timestamp, a reminder of where something is. It is never exported. Returns the changed project and the new bookmark's id."
    )]
    fn add_bookmark(&self, Parameters(a): Parameters<BookmarkAdd>) -> Reply {
        changed(&a.path, |p| Ok(Some(p.add_bookmark(a.name, a.at))))
    }

    #[tool(
        description = "Move or rename a bookmark. Give at least one of at and name. Returns the changed project."
    )]
    fn set_bookmark(&self, Parameters(a): Parameters<BookmarkSet>) -> Reply {
        if a.at.is_none() && a.name.is_none() {
            return Err(nothing_to_change("at or name").0);
        }
        changed(&a.path, |p| {
            p.set_bookmark(&a.id, a.name, a.at)
                .map(|()| Some(a.id.clone()))
        })
    }

    #[tool(description = "Remove a bookmark. Returns the changed project.")]
    fn remove_bookmark(&self, Parameters(a): Parameters<IdArg>) -> Reply {
        changed(&a.path, |p| p.remove_bookmark(&a.id).map(|()| None))
    }

    #[tool(
        description = "Change the export settings of the project (format, width, fps, size target or no size target, sound, crop), or with clip of one clip alone. Give at least one setting. Returns the changed project."
    )]
    fn set_export_settings(&self, Parameters(a): Parameters<SettingsSet>) -> Reply {
        let change = (|| -> loopcut_core::Result<SettingsChange> {
            Ok(SettingsChange {
                format: a.format.as_deref().map(str::parse).transpose()?,
                width: a.width,
                fps: a.fps,
                size_target_mb: size_target_choice(a.size_target_mb, a.no_size_target)
                    .map_err(Error)?,
                audio: a.audio,
                crop: crop_choice(a.crop, a.no_crop).map_err(Error)?,
                reset: a
                    .reset
                    .iter()
                    .flatten()
                    .map(|f| f.parse::<Field>())
                    .collect::<loopcut_core::Result<_>>()?,
            })
        })()
        .map_err(|e| e.0)?;
        if change.is_empty() {
            return Err(nothing_to_change(
                "format, width, fps, size_target_mb, no_size_target, audio, crop, no_crop or reset",
            )
            .0);
        }
        changed(&a.path, |p| {
            p.set_settings(a.clip.as_deref(), change).map(|()| None)
        })
    }

    #[tool(
        description = "Export clips as files: every clip whose export is on, or one clip. Each clip becomes its own file beside the source (or in out_dir), named <source>-<clip name>.<format>; nothing is overwritten. Re-encodes, so a file starts and ends on the clip's in and out points. The settings given here apply to this run only. Can take a while. Returns the files written. If a clip fails, the error says why and lists the files finished before it."
    )]
    async fn export(
        &self,
        Parameters(a): Parameters<ExportArgs>,
        context: RequestContext<RoleServer>,
    ) -> Reply {
        // The client cancelling the request (or going away) stops FFmpeg and removes the partial file.
        let cancel = Arc::new(AtomicBool::new(false));
        let watcher = {
            let (cancel, ct) = (Arc::clone(&cancel), context.ct.clone());
            tokio::spawn(async move {
                ct.cancelled().await;
                cancel.store(true, Ordering::Relaxed);
            })
        };
        let result = tokio::task::spawn_blocking(move || run_export(a, &cancel))
            .await
            .map_err(|e| format!("export stopped: {e}"))
            .and_then(|r| r);
        watcher.abort();
        result
    }
}

fn run_export(a: ExportArgs, cancel: &AtomicBool) -> Reply {
    let loaded = project::open(Path::new(&a.path)).map_err(|e| e.0)?;
    remember(&loaded);
    let overrides = Overrides {
        format: a
            .format
            .as_deref()
            .map(str::parse)
            .transpose()
            .map_err(|e: Error| e.0)?,
        width: project::whole_width(a.width).map_err(|e| e.0)?,
        fps: project::whole_fps(a.fps).map_err(|e| e.0)?,
        size_target_mb: size_target_choice(a.size_target_mb, a.no_size_target)?,
        audio: a.audio,
        crop: crop_choice(a.crop, a.no_crop)?,
    };
    let out_dir = a.out_dir.map(PathBuf::from);
    match export::export(
        &loaded,
        a.clip.as_deref(),
        &overrides,
        out_dir.as_deref(),
        cancel,
        &mut |_| {},
    ) {
        Ok(exported) => Ok(json!({ "exported": exported }).to_string()),
        Err(failed) => {
            let mut why = failed.error.0;
            if !failed.exported.is_empty() {
                why += &format!(
                    "\nfinished before it and kept: {}",
                    json!({ "exported": failed.exported })
                );
            }
            Err(why)
        }
    }
}

#[tool_handler(
    name = "loopcut",
    instructions = "LoopCut cuts clips out of one source video and exports each as a GIF, WebP, WebM or MP4. A project is the clips, bookmarks and export settings of one source, kept as a JSON file in LoopCut's own folder; the path of that file is in every answer. Every tool but list_recent_projects takes the project file's path or the source's. You see the project and facts about the source (length, picture size, frame rate, whether it has sound), never the picture or the sound. Times are seconds from the start of the source."
)]
impl rmcp::ServerHandler for LoopCut {}
