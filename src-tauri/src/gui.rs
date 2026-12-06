//! The window's backend: commands that wrap the core, and the watcher that tells the window when
//! the project file changes. It holds no project state and no edit logic.

use crate::edit;
use crate::export;
use crate::preview;
use crate::watch::{self, Watching};
use loopcut_core::media::SourceFacts;
use loopcut_core::project::{self, Loaded, Project};
use loopcut_core::recents;
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use tauri::{AppHandle, Emitter, Manager, RunEvent, State};

/// A project as the window sees it.
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Opened {
    /// The project file.
    path: PathBuf,
    source_path: PathBuf,
    project: Project,
    facts: SourceFacts,
}

/// What the `project-changed` event carries: the project read afresh, or why it cannot be read.
#[derive(Clone, Serialize)]
#[serde(untagged)]
enum Changed {
    Opened(Opened),
    Failed { error: String },
}

impl From<Loaded> for Opened {
    fn from(loaded: Loaded) -> Opened {
        Opened {
            source_path: loaded.project.source_path(&loaded.path),
            path: loaded.path,
            project: loaded.project,
            facts: loaded.facts,
        }
    }
}

/// The path given on the command line, if any.
struct StartPath(Option<PathBuf>);

/// Watches the project that is open; replacing it stops the old watch.
struct Watcher(Mutex<Option<Watching>>);

#[tauri::command]
fn start_path(start: State<StartPath>) -> Option<PathBuf> {
    start.0.clone()
}

/// A project in the window's list of recent ones: its file, and the video it is for.
#[derive(Serialize)]
struct Recent {
    path: PathBuf,
    source: PathBuf,
}

/// The projects opened lately, most recent first. One whose file cannot be read is left out.
#[tauri::command]
fn recent_projects() -> Vec<Recent> {
    let paths = recents::default_file().map(|file| recents::list(&file)).unwrap_or_default();
    paths
        .into_iter()
        .filter_map(|path| Some(Recent { source: project::source_of(&path)?, path }))
        .collect()
}

/// Lets the webview play `source`. It may only play files granted at run time, never a whole folder.
pub(crate) fn grant(app: &AppHandle, source: &Path) -> Result<(), String> {
    app.asset_protocol_scope().allow_file(source).map_err(|e| e.to_string())
}

/// Opens a source video or a project file, creating the project if there is none, and from then on
/// reports changes to its file.
#[tauri::command]
fn open_source(
    app: AppHandle,
    watcher: State<Watcher>,
    path: PathBuf,
) -> Result<Opened, String> {
    let mut path = std::path::absolute(&path).map_err(|e| e.to_string())?;
    // A project still kept beside its video is opened by the video, which moves it to the
    // projects folder.
    let moved_in = project::folder().is_some_and(|folder| path.parent() == Some(&folder));
    if path.to_string_lossy().ends_with(project::FILE_SUFFIX) && !moved_in {
        path = project::source_of(&path).unwrap_or(path);
    }
    let loaded = project::open_or_create(&path).map_err(|e| e.to_string())?;
    let loaded_now = loaded.clone();
    edit::remember(&loaded_now);
    let opened = Opened::from(loaded);
    grant(&app, &opened.source_path)?;
    // The list is a convenience: not being able to write it must not stop the video opening.
    if let Some(file) = recents::default_file() {
        let _ = recents::add(&file, &opened.path);
    }
    let emitter = app.clone();
    let watching = watch::watch(&loaded_now, move |result| {
        let changed = match result {
            // The file may now name another source, which the window must be allowed to play.
            Ok(loaded) => match grant(&emitter, &loaded.project.source_path(&loaded.path)) {
                Ok(()) => Changed::Opened(loaded.into()),
                Err(error) => Changed::Failed { error },
            },
            Err(e) => Changed::Failed { error: e.to_string() },
        };
        let _ = emitter.emit("project-changed", changed);
    })
    .map_err(|e| e.to_string())?;
    *watcher.0.lock().unwrap() = Some(watching);
    Ok(opened)
}

pub fn run(start: Option<PathBuf>) {
    preview::clean_stale();
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .manage(StartPath(start))
        .manage(Watcher(Mutex::new(None)))
        .manage(preview::Current::default())
        .manage(export::Running::default())
        .invoke_handler(tauri::generate_handler![
            start_path,
            open_source,
            recent_projects,
            preview::make_preview,
            preview::discard_preview,
            edit::add_clip,
            edit::set_clip,
            edit::remove_clip,
            edit::add_bookmark,
            edit::set_bookmark,
            edit::remove_bookmark,
            edit::set_settings,
            edit::restore,
            export::export_clips,
            export::cancel_export,
        ])
        .build(tauri::generate_context!())
        .expect("error while building LoopCut")
        .run(|app, event| {
            if let RunEvent::Exit = event {
                app.state::<export::Running>().cancel_and_wait();
                app.state::<preview::Current>().discard_and_wait();
            }
        });
}
