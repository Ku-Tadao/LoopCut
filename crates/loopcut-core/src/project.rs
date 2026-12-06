//! The Project: its file format, its validation rules and every edit operation. Everything that
//! loads, changes or saves a project goes through here.

use crate::media::{SourceFacts, probe};
use crate::{Error, Result};
use serde::{Deserialize, Deserializer, Serialize};
use std::fmt;
use std::io::Write;
use std::path::{Component, Path, PathBuf};
use std::str::FromStr;
use std::sync::atomic::{AtomicU64, Ordering};

pub const VERSION: u32 = 1;
/// A project file's name ends in this.
pub const FILE_SUFFIX: &str = ".loopcut.json";
const MIN_CLIP_SECONDS: f64 = 0.1;
const EPSILON: f64 = 1e-6;

const RULE_CLIP_RANGE: &str = "0 <= in < out <= source length";
const RULE_CLIP_LENGTH: &str = "a clip is at least 0.1 s long";
const RULE_BOOKMARK: &str = "a bookmark must lie within the source";
const RULE_CROP: &str = "crop must lie within the picture and not be empty";
const RULE_NAME: &str = "names must not be empty";
const RULE_ID: &str = "ids must be unique";
const RULE_WIDTH: &str = "width must be positive";
const RULE_FPS: &str = "fps must be positive";
const RULE_SIZE: &str = "size target must be positive";

fn broke(detail: String, rule: &str) -> Error {
    Error(format!("{detail} (rule: {rule})"))
}

// ---- the model ------------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Project {
    pub version: u32,
    /// Path of the source, relative to the project file.
    pub source: String,
    pub settings: Settings,
    pub clips: Vec<Clip>,
    pub bookmarks: Vec<Bookmark>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Settings {
    pub format: Format,
    pub width: u32,
    pub fps: u32,
    /// The largest file an export may be, in MB; `None`: no limit.
    pub size_target_mb: Option<f64>,
    pub audio: bool,
    pub crop: Option<Crop>,
}

impl Default for Settings {
    fn default() -> Settings {
        Settings {
            format: Format::Gif,
            width: 480,
            fps: 15,
            size_target_mb: Some(10.0),
            audio: false,
            crop: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Format {
    Gif,
    Webp,
    Webm,
    Mp4,
}

impl FromStr for Format {
    type Err = Error;
    fn from_str(text: &str) -> Result<Format> {
        match text.to_ascii_lowercase().as_str() {
            "gif" => Ok(Format::Gif),
            "webp" => Ok(Format::Webp),
            "webm" => Ok(Format::Webm),
            "mp4" => Ok(Format::Mp4),
            _ => Err(Error(format!(
                "format must be gif, webp, webm or mp4, not {text:?}"
            ))),
        }
    }
}

impl fmt::Display for Format {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Format::Gif => "gif",
            Format::Webp => "webp",
            Format::Webm => "webm",
            Format::Mp4 => "mp4",
        })
    }
}

/// The part of the upright source picture an export keeps, as fractions from 0 to 1.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Crop {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Clip {
    pub id: String,
    pub name: String,
    #[serde(rename = "in")]
    pub in_point: f64,
    #[serde(rename = "out")]
    pub out_point: f64,
    pub export: bool,
    #[serde(default, skip_serializing_if = "Overrides::is_empty")]
    pub settings: Overrides,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bookmark {
    pub id: String,
    pub name: String,
    pub at: f64,
}

/// Export settings a clip sets for itself; anything left `None` comes from the project.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Overrides {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub format: Option<Format>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub width: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fps: Option<u32>,
    /// Absent: use the project's size target. `null`: no size target for this clip.
    #[serde(
        default,
        deserialize_with = "present_even_if_null",
        skip_serializing_if = "Option::is_none"
    )]
    pub size_target_mb: Option<Option<f64>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub audio: Option<bool>,
    /// Absent: use the project's crop. `null`: no crop for this clip. A rectangle: this crop.
    #[serde(
        default,
        deserialize_with = "present_even_if_null",
        skip_serializing_if = "Option::is_none"
    )]
    pub crop: Option<Option<Crop>>,
}

fn present_even_if_null<'de, D: Deserializer<'de>, T: Deserialize<'de>>(
    d: D,
) -> std::result::Result<Option<Option<T>>, D::Error> {
    Option::<T>::deserialize(d).map(Some)
}

impl Overrides {
    fn is_empty(&self) -> bool {
        *self == Overrides::default()
    }

    fn of(settings: &Settings) -> Overrides {
        Overrides {
            format: Some(settings.format),
            width: Some(settings.width),
            fps: Some(settings.fps),
            size_target_mb: Some(settings.size_target_mb),
            audio: Some(settings.audio),
            crop: Some(settings.crop),
        }
    }

    /// These overrides on top of `base`.
    pub fn over(&self, base: &Settings) -> Settings {
        Settings {
            format: self.format.unwrap_or(base.format),
            width: self.width.unwrap_or(base.width),
            fps: self.fps.unwrap_or(base.fps),
            size_target_mb: self.size_target_mb.unwrap_or(base.size_target_mb),
            audio: self.audio.unwrap_or(base.audio),
            crop: self.crop.unwrap_or(base.crop),
        }
    }
}

// ---- edits ----------------------------------------------------------------------------------

/// What to change on a clip; `None` leaves that part as it is.
#[derive(Debug, Default)]
pub struct ClipChange {
    pub name: Option<String>,
    pub in_point: Option<f64>,
    pub out_point: Option<f64>,
    pub export: Option<bool>,
}

impl ClipChange {
    pub fn is_empty(&self) -> bool {
        self.name.is_none()
            && self.in_point.is_none()
            && self.out_point.is_none()
            && self.export.is_none()
    }
}

/// A setting a `reset` can take back: off a clip (so the project's value applies again) or, on
/// the project, back to the default.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field {
    Format,
    Width,
    Fps,
    SizeTarget,
    Audio,
    Crop,
}

impl FromStr for Field {
    type Err = Error;
    fn from_str(text: &str) -> Result<Field> {
        match text {
            "format" => Ok(Field::Format),
            "width" => Ok(Field::Width),
            "fps" => Ok(Field::Fps),
            "size-target" => Ok(Field::SizeTarget),
            "audio" => Ok(Field::Audio),
            "crop" => Ok(Field::Crop),
            _ => Err(Error(format!(
                "setting must be format, width, fps, size-target, audio or crop, not {text:?}"
            ))),
        }
    }
}

#[derive(Debug, Default)]
pub struct SettingsChange {
    pub format: Option<Format>,
    /// Signed so that a negative number reaches the rule and is refused by name.
    pub width: Option<i64>,
    pub fps: Option<i64>,
    /// `Some(None)` clears the size target.
    pub size_target_mb: Option<Option<f64>>,
    pub audio: Option<bool>,
    /// `Some(None)` clears the crop.
    pub crop: Option<Option<Crop>>,
    pub reset: Vec<Field>,
}

impl SettingsChange {
    pub fn is_empty(&self) -> bool {
        self.format.is_none()
            && self.width.is_none()
            && self.fps.is_none()
            && self.size_target_mb.is_none()
            && self.audio.is_none()
            && self.crop.is_none()
            && self.reset.is_empty()
    }
}

/// Times are kept to the millisecond.
fn millis(seconds: f64) -> f64 {
    (seconds * 1000.0).round() / 1000.0
}

/// `c1`, `c2`, ...: one more than the largest number in use, so an id never changes meaning
/// while its clip or bookmark exists.
fn next_id<'a>(prefix: char, ids: impl Iterator<Item = &'a str>) -> String {
    let largest = ids
        .filter_map(|id| id.strip_prefix(prefix)?.parse::<u64>().ok())
        .max()
        .unwrap_or(0);
    format!("{prefix}{}", largest + 1)
}

fn number(id: &str) -> &str {
    &id[1..]
}

/// `joined` with `.` and `..` folded away, by reading the path.
fn tidy(joined: &Path) -> PathBuf {
    let mut path = PathBuf::new();
    for part in joined.components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir
                if matches!(path.components().next_back(), Some(Component::Normal(_))) =>
            {
                path.pop();
            }
            _ => path.push(part),
        }
    }
    path
}

impl Project {
    pub fn new(source: String) -> Project {
        Project {
            version: VERSION,
            source,
            settings: Settings::default(),
            clips: vec![],
            bookmarks: vec![],
        }
    }

    /// Where the source is, with `.` and `..` folded away so that the same file always has the
    /// same path (the window's file access is granted by path). Done by reading the path, not
    /// the disk: `canonicalize` would add a `\?\` prefix on Windows.
    ///
    /// A project in the projects folder names its source by its full path. One kept beside its
    /// source (as all were once, and as one made at a path the caller chose still is) names it
    /// from the project file's folder.
    pub fn source_path(&self, project_path: &Path) -> PathBuf {
        tidy(
            &project_path
                .parent()
                .unwrap_or(Path::new(""))
                .join(&self.source),
        )
    }

    /// Adds a clip and returns its id. Nothing is checked here; `validate` does that.
    pub fn add_clip(
        &mut self,
        name: Option<String>,
        in_point: f64,
        out_point: f64,
        export: bool,
    ) -> String {
        let id = next_id('c', self.clips.iter().map(|c| c.id.as_str()));
        let name = name.unwrap_or_else(|| format!("clip {}", number(&id)));
        self.clips.push(Clip {
            id: id.clone(),
            name,
            in_point: millis(in_point),
            out_point: millis(out_point),
            export,
            settings: Overrides::default(),
        });
        id
    }

    fn clip_mut(&mut self, id: &str) -> Result<&mut Clip> {
        self.clips
            .iter_mut()
            .find(|c| c.id == id)
            .ok_or_else(|| Error(format!("no clip with id {id}")))
    }

    pub fn set_clip(&mut self, id: &str, change: ClipChange) -> Result<()> {
        let clip = self.clip_mut(id)?;
        if let Some(name) = change.name {
            clip.name = name;
        }
        if let Some(t) = change.in_point {
            clip.in_point = millis(t);
        }
        if let Some(t) = change.out_point {
            clip.out_point = millis(t);
        }
        if let Some(export) = change.export {
            clip.export = export;
        }
        Ok(())
    }

    pub fn remove_clip(&mut self, id: &str) -> Result<()> {
        self.clip_mut(id)?;
        self.clips.retain(|c| c.id != id);
        Ok(())
    }

    pub fn add_bookmark(&mut self, name: Option<String>, at: f64) -> String {
        let id = next_id('b', self.bookmarks.iter().map(|b| b.id.as_str()));
        let name = name.unwrap_or_else(|| format!("bookmark {}", number(&id)));
        self.bookmarks.push(Bookmark {
            id: id.clone(),
            name,
            at: millis(at),
        });
        id
    }

    fn bookmark_mut(&mut self, id: &str) -> Result<&mut Bookmark> {
        self.bookmarks
            .iter_mut()
            .find(|b| b.id == id)
            .ok_or_else(|| Error(format!("no bookmark with id {id}")))
    }

    pub fn set_bookmark(&mut self, id: &str, name: Option<String>, at: Option<f64>) -> Result<()> {
        let bookmark = self.bookmark_mut(id)?;
        if let Some(name) = name {
            bookmark.name = name;
        }
        if let Some(at) = at {
            bookmark.at = millis(at);
        }
        Ok(())
    }

    pub fn remove_bookmark(&mut self, id: &str) -> Result<()> {
        self.bookmark_mut(id)?;
        self.bookmarks.retain(|b| b.id != id);
        Ok(())
    }

    /// Changes the project's export settings, or clip `clip`'s own overrides of them.
    pub fn set_settings(&mut self, clip: Option<&str>, change: SettingsChange) -> Result<()> {
        // The project's settings are edited as overrides in which everything is set, so one
        // piece of code serves both; a reset leaves a gap that the defaults fill.
        let mut o = match clip {
            Some(id) => self.clip_mut(id)?.settings.clone(),
            None => Overrides::of(&self.settings),
        };
        for field in &change.reset {
            match field {
                Field::Format => o.format = None,
                Field::Width => o.width = None,
                Field::Fps => o.fps = None,
                Field::SizeTarget => o.size_target_mb = None,
                Field::Audio => o.audio = None,
                Field::Crop => o.crop = None,
            }
        }
        o.format = change.format.or(o.format);
        o.width = whole_width(change.width)?.or(o.width);
        o.fps = whole_fps(change.fps)?.or(o.fps);
        o.size_target_mb = change.size_target_mb.or(o.size_target_mb);
        o.audio = change.audio.or(o.audio);
        o.crop = change.crop.or(o.crop);
        match clip {
            Some(id) => self.clip_mut(id)?.settings = o,
            None => self.settings = o.over(&Settings::default()),
        }
        Ok(())
    }

    // ---- validation -------------------------------------------------------------------------

    /// Checks every rule against a source `length` seconds long.
    pub fn validate(&self, length: f64) -> Result<()> {
        if self.version != VERSION {
            return Err(Error(format!(
                "version must be {VERSION}, not {}",
                self.version
            )));
        }
        if self.source.trim().is_empty() {
            return Err(broke("source is empty".into(), "the source must be named"));
        }
        check_settings("project settings", &Overrides::of(&self.settings))?;
        let mut seen = std::collections::HashSet::new();
        for clip in &self.clips {
            let who = format!("clip {}", clip.id);
            if !seen.insert(&clip.id) {
                return Err(broke(format!("{who} appears more than once"), RULE_ID));
            }
            if clip.name.trim().is_empty() {
                return Err(broke(format!("{who} has no name"), RULE_NAME));
            }
            let (i, o) = (clip.in_point, clip.out_point);
            if !(i.is_finite() && o.is_finite() && i >= 0.0 && i < o && o <= length + EPSILON) {
                return Err(broke(
                    format!("{who} runs from {i} s to {o} s but the source is {length} s long"),
                    RULE_CLIP_RANGE,
                ));
            }
            if o - i < MIN_CLIP_SECONDS - EPSILON {
                return Err(broke(
                    format!("{who} is only {} s long", millis(o - i)),
                    RULE_CLIP_LENGTH,
                ));
            }
            check_settings(&who, &clip.settings)?;
        }
        for bookmark in &self.bookmarks {
            let who = format!("bookmark {}", bookmark.id);
            if !seen.insert(&bookmark.id) {
                return Err(broke(format!("{who} appears more than once"), RULE_ID));
            }
            if bookmark.name.trim().is_empty() {
                return Err(broke(format!("{who} has no name"), RULE_NAME));
            }
            let at = bookmark.at;
            if !(at.is_finite() && at >= 0.0 && at <= length + EPSILON) {
                return Err(broke(
                    format!("{who} is at {at} s but the source is {length} s long"),
                    RULE_BOOKMARK,
                ));
            }
        }
        Ok(())
    }
}

/// A width or frame rate from outside: a positive whole number or a refusal naming `rule`.
fn whole(what: &str, value: Option<i64>, rule: &str) -> Result<Option<u32>> {
    value
        .map(|v| {
            u32::try_from(v)
                .ok()
                .filter(|v| *v > 0)
                .ok_or_else(|| broke(format!("{what} is {v}"), rule))
        })
        .transpose()
}

/// A width from outside: a positive whole number or a refusal naming the rule.
pub fn whole_width(value: Option<i64>) -> Result<Option<u32>> {
    whole("width", value, RULE_WIDTH)
}

/// A frame rate from outside: a positive whole number or a refusal naming the rule.
pub fn whole_fps(value: Option<i64>) -> Result<Option<u32>> {
    whole("fps", value, RULE_FPS)
}

pub(crate) fn check_settings(who: &str, s: &Overrides) -> Result<()> {
    if s.width == Some(0) {
        return Err(broke(format!("{who}: width is 0"), RULE_WIDTH));
    }
    if s.fps == Some(0) {
        return Err(broke(format!("{who}: fps is 0"), RULE_FPS));
    }
    if let Some(Some(mb)) = s.size_target_mb
        && !(mb.is_finite() && mb > 0.0)
    {
        return Err(broke(format!("{who}: size target is {mb} MB"), RULE_SIZE));
    }
    if let Some(Some(c)) = s.crop {
        let inside = |v: f64| v.is_finite() && (0.0..=1.0).contains(&v);
        let fits = inside(c.x) && inside(c.y) && inside(c.w) && inside(c.h);
        if !(fits
            && c.w > 0.0
            && c.h > 0.0
            && c.x + c.w <= 1.0 + EPSILON
            && c.y + c.h <= 1.0 + EPSILON)
        {
            return Err(broke(
                format!(
                    "{who}: crop {},{},{},{} is not inside the picture",
                    c.x, c.y, c.w, c.h
                ),
                RULE_CROP,
            ));
        }
    }
    Ok(())
}

// ---- files ----------------------------------------------------------------------------------

/// A project on disk together with the facts of its source.
#[derive(Debug, Clone)]
pub struct Loaded {
    pub path: PathBuf,
    pub project: Project,
    pub facts: SourceFacts,
}

impl Loaded {
    /// What the command line (`--json`) and the MCP server tell a caller about a project: its
    /// path, the project and the facts of its source, plus `id` of the clip or bookmark just made
    /// or changed.
    pub fn report(&self, id: Option<&str>) -> serde_json::Value {
        let mut report = serde_json::json!({
            "path": self.path, "project": self.project, "facts": self.facts
        });
        if let Some(id) = id {
            report["id"] = id.into();
        }
        report
    }
}

/// The folder projects are kept in: `projects` in the per-user data folder. `None` if the user
/// has no such folder; projects are then kept beside their sources.
pub fn folder() -> Option<PathBuf> {
    Some(crate::recents::data_folder()?.join("projects"))
}

fn names_project(arg: &Path) -> bool {
    arg.to_string_lossy().ends_with(FILE_SUFFIX)
}

/// Where the project of a source was kept before projects had a folder of their own: beside it.
fn beside(source: &Path) -> PathBuf {
    let mut path = source.as_os_str().to_owned();
    path.push(FILE_SUFFIX);
    PathBuf::from(path)
}

/// The full path of `path`, without `.` or `..`.
fn full(path: &Path) -> PathBuf {
    tidy(&std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf()))
}

/// The project file for `arg`, which is either the source video or the project file itself. A
/// source's project is in the projects folder, named after the source and a mark made from its
/// full path, so that two videos of one name in different folders each have their own.
pub fn project_path(arg: &Path) -> PathBuf {
    project_path_in(folder().as_deref(), arg)
}

/// `project_path` with the projects folder given: `None` keeps projects beside their sources.
pub fn project_path_in(folder: Option<&Path>, arg: &Path) -> PathBuf {
    if names_project(arg) {
        return arg.to_path_buf();
    }
    let Some(folder) = folder else {
        return beside(arg);
    };
    let source = full(arg);
    let text = source.to_string_lossy();
    // Windows does not tell `Demo.mp4` from `demo.mp4`.
    let text = if cfg!(windows) {
        text.to_lowercase()
    } else {
        text.into_owned()
    };
    // FNV-1a: the mark must be the same in every version of LoopCut.
    let mark = text.bytes().fold(0x811c_9dc5_u32, |hash, byte| {
        (hash ^ u32::from(byte)).wrapping_mul(0x0100_0193)
    });
    let name = source.file_name().unwrap_or_default().to_string_lossy();
    folder.join(format!("{name}-{mark:08x}{FILE_SUFFIX}"))
}

/// `project_path`, after moving a project still kept beside its source into the projects folder.
fn located(arg: &Path) -> Result<PathBuf> {
    let path = project_path(arg);
    let old = beside(arg);
    if !names_project(arg) && path != old && !path.exists() && old.is_file() {
        let mut project = read(&old, arg)?;
        project.source = text_of(&full(&project.source_path(&old)))?;
        save(&path, &project)?;
        std::fs::remove_file(&old)
            .map_err(|e| Error(format!("cannot remove {}: {e}", old.display())))?;
    }
    Ok(path)
}

fn text_of(path: &Path) -> Result<String> {
    path.to_str()
        .map(str::to_string)
        .ok_or_else(|| Error(format!("path is not text: {}", path.display())))
}

/// Creates the project of a source, in the projects folder. `arg` is the source video; or a
/// project file's path, to make it at that very place, for the video beside it that it is named
/// after. Never replaces an existing project.
pub fn create(arg: &Path) -> Result<Loaded> {
    let source = arg
        .to_str()
        .and_then(|a| a.strip_suffix(FILE_SUFFIX))
        .map_or(arg, Path::new);
    let facts = probe(source)?;
    let (path, names) = if names_project(arg) {
        let name = source.file_name().unwrap_or_default();
        (arg.to_path_buf(), text_of(Path::new(name))?)
    } else {
        (located(arg)?, text_of(&full(source))?)
    };
    if path.exists() {
        return Err(Error(format!(
            "{} already exists; LoopCut will not replace it",
            path.display()
        )));
    }
    let project = Project::new(names);
    project.validate(facts.length)?;
    save(&path, &project)?;
    Ok(Loaded {
        path,
        project,
        facts,
    })
}

/// What opening a source in the window does: the project if there is one, else a new one.
pub fn open_or_create(arg: &Path) -> Result<Loaded> {
    if located(arg)?.exists() {
        open(arg)
    } else {
        create(arg)
    }
}

/// The source a project file is for, read from the file and nothing else checked. `None` if it
/// cannot be read.
pub fn source_of(project_file: &Path) -> Option<PathBuf> {
    let project = read(project_file, project_file).ok()?;
    Some(project.source_path(project_file))
}

/// Reads and checks the project for `arg` and probes its source.
pub fn open(arg: &Path) -> Result<Loaded> {
    let path = located(arg)?;
    let project = read(&path, arg)?;
    let facts = probe(&project.source_path(&path))?;
    checked(path, project, facts)
}

/// Reads the project file again after something changed it. The source is probed again only if
/// the file now names another one, so a change shows at once.
pub fn reload(previous: &Loaded) -> Result<Loaded> {
    let project = read(&previous.path, &previous.path)?;
    let facts = if project.source == previous.project.source {
        previous.facts.clone()
    } else {
        probe(&project.source_path(&previous.path))?
    };
    checked(previous.path.clone(), project, facts)
}

fn invalid(path: &Path, why: String) -> Error {
    Error(format!(
        "{} is not a valid LoopCut project: {why}",
        path.display()
    ))
}

/// Reads the project file at `path`; `arg` is what the user named, for the message if it is missing.
fn read(path: &Path, arg: &Path) -> Result<Project> {
    let text = std::fs::read_to_string(path).map_err(|e| {
        if e.kind() == std::io::ErrorKind::NotFound {
            Error(format!(
                "no project at {}; create one with: loopcut init {}",
                path.display(),
                arg.display()
            ))
        } else {
            Error(format!("cannot read {}: {e}", path.display()))
        }
    })?;
    #[derive(Deserialize)]
    struct Peek {
        version: u64,
    }
    let peek: Peek = serde_json::from_str(&text).map_err(|e| invalid(path, e.to_string()))?;
    if peek.version > u64::from(VERSION) {
        return Err(Error(format!(
            "{} is version {}, newer than the version {VERSION} this LoopCut knows; it was not read or changed",
            path.display(),
            peek.version
        )));
    }
    serde_json::from_str(&text).map_err(|e| invalid(path, e.to_string()))
}

fn checked(path: PathBuf, project: Project, facts: SourceFacts) -> Result<Loaded> {
    project
        .validate(facts.length)
        .map_err(|Error(why)| invalid(&path, why))?;
    Ok(Loaded {
        path,
        project,
        facts,
    })
}

/// Opens the project for `arg`, applies `edit` to it, checks every rule and saves it. If `edit`
/// or a rule refuses, the file on disk is not touched.
pub fn update<T>(arg: &Path, edit: impl FnOnce(&mut Project) -> Result<T>) -> Result<(Loaded, T)> {
    save_edited(open(arg)?, edit)
}

/// `update` for a project that is already open: its file is read again but the source is probed
/// again only if the file now names another one (probing takes a while, and an app that edits
/// on every gesture cannot wait for it).
pub fn update_open<T>(
    previous: &Loaded,
    edit: impl FnOnce(&mut Project) -> Result<T>,
) -> Result<(Loaded, T)> {
    save_edited(reload(previous)?, edit)
}

fn save_edited<T>(
    mut loaded: Loaded,
    edit: impl FnOnce(&mut Project) -> Result<T>,
) -> Result<(Loaded, T)> {
    let result = edit(&mut loaded.project)?;
    loaded.project.validate(loaded.facts.length)?;
    save(&loaded.path, &loaded.project)?;
    Ok((loaded, result))
}

/// Writes to a temporary file beside `path` and renames it into place, so a reader sees the old
/// project or the new one, never half of one.
fn save(path: &Path, project: &Project) -> Result<()> {
    let mut text = serde_json::to_string_pretty(project)
        .map_err(|e| Error(format!("cannot write project: {e}")))?;
    text.push('\n');
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    // Unique per call, not just per process: callers in one process may save at the same time.
    static SAVES: AtomicU64 = AtomicU64::new(0);
    let temp = path.with_file_name(format!(
        ".{name}.{}.{}.tmp",
        std::process::id(),
        SAVES.fetch_add(1, Ordering::Relaxed)
    ));
    let write = || -> std::io::Result<()> {
        if let Some(folder) = path.parent().filter(|f| !f.as_os_str().is_empty()) {
            std::fs::create_dir_all(folder)?;
        }
        let mut file = std::fs::File::create(&temp)?;
        file.write_all(text.as_bytes())?;
        file.sync_all()?;
        drop(file);
        // On Windows a rename over a file that another save, the window's watcher or a reader
        // holds open for a moment is refused with "Access denied". Try again briefly.
        let mut tries = 0;
        loop {
            match std::fs::rename(&temp, path) {
                Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied && tries < 50 => {
                    tries += 1;
                    std::thread::sleep(std::time::Duration::from_millis(10));
                }
                done => return done,
            }
        }
    };
    write().map_err(|e| {
        let _ = std::fs::remove_file(&temp);
        Error(format!("cannot write {}: {e}", path.display()))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const LENGTH: f64 = 10.0;

    fn project() -> Project {
        Project::new("demo.mp4".into())
    }

    /// Runs the edit then every rule, as `update` does.
    fn edited(edit: impl FnOnce(&mut Project) -> Result<()>) -> Result<Project> {
        let mut p = project();
        edit(&mut p)?;
        p.validate(LENGTH)?;
        Ok(p)
    }

    fn refused(result: Result<Project>, rule: &str) {
        let Error(why) = result.expect_err("should be refused");
        assert!(why.contains(rule), "{why:?} does not name {rule:?}");
    }

    #[test]
    fn a_new_project_has_the_default_export_settings() {
        let p = project();
        assert_eq!(p.version, 1);
        assert_eq!(
            p.settings,
            Settings {
                format: Format::Gif,
                width: 480,
                fps: 15,
                size_target_mb: Some(10.0),
                audio: false,
                crop: None
            }
        );
        p.validate(LENGTH).unwrap();
    }

    #[test]
    fn the_size_target_can_be_cleared_on_the_project_and_on_a_clip_and_set_again() {
        let change = |size_target_mb, reset| SettingsChange {
            size_target_mb,
            reset,
            ..Default::default()
        };
        let mut p = project();
        let id = p.add_clip(None, 1.0, 2.0, true);
        p.set_settings(None, change(Some(None), vec![])).unwrap();
        assert_eq!(p.settings.size_target_mb, None);
        p.validate(LENGTH).unwrap();
        // A clip can ask for a target the project does not have, and for none when it has one.
        p.set_settings(Some(&id), change(Some(Some(2.5)), vec![]))
            .unwrap();
        assert_eq!(
            p.clips[0].settings.over(&p.settings).size_target_mb,
            Some(2.5)
        );
        p.set_settings(None, change(Some(Some(4.0)), vec![]))
            .unwrap();
        p.set_settings(Some(&id), change(Some(None), vec![]))
            .unwrap();
        assert_eq!(p.clips[0].settings.over(&p.settings).size_target_mb, None);
        // Resetting takes the clip back to the project's, and the project back to 10 MB.
        p.set_settings(Some(&id), change(None, vec![Field::SizeTarget]))
            .unwrap();
        assert_eq!(
            p.clips[0].settings.over(&p.settings).size_target_mb,
            Some(4.0)
        );
        p.set_settings(None, change(Some(None), vec![])).unwrap();
        p.set_settings(None, change(None, vec![Field::SizeTarget]))
            .unwrap();
        assert_eq!(p.settings.size_target_mb, Some(10.0));
    }

    #[test]
    fn a_size_target_of_null_means_none_and_survives_the_file() {
        let json = r#"{"id":"c1","name":"x","in":1.0,"out":2.0,"export":true,"settings":{"sizeTargetMb":null}}"#;
        let clip: Clip = serde_json::from_str(json).unwrap();
        assert_eq!(clip.settings.size_target_mb, Some(None));
        assert_eq!(serde_json::to_string(&clip).unwrap(), json);
        let mut p = project();
        p.settings.size_target_mb = None;
        let text = serde_json::to_string(&p).unwrap();
        assert!(text.contains(r#""sizeTargetMb":null"#), "{text}");
        assert_eq!(serde_json::from_str::<Project>(&text).unwrap(), p);
    }

    #[test]
    fn clip_range_rule() {
        for (i, o) in [
            (-1.0, 2.0),
            (2.0, 2.0),
            (3.0, 2.0),
            (1.0, 10.5),
            (f64::NAN, 2.0),
        ] {
            refused(
                edited(|p| {
                    p.add_clip(None, i, o, true);
                    Ok(())
                }),
                RULE_CLIP_RANGE,
            );
        }
        edited(|p| {
            p.add_clip(None, 0.0, LENGTH, true);
            Ok(())
        })
        .unwrap();
    }

    #[test]
    fn a_clip_is_at_least_a_tenth_of_a_second() {
        refused(
            edited(|p| {
                p.add_clip(None, 1.0, 1.09, true);
                Ok(())
            }),
            RULE_CLIP_LENGTH,
        );
        edited(|p| {
            p.add_clip(None, 1.0, 1.1, true);
            Ok(())
        })
        .unwrap();
    }

    #[test]
    fn a_bookmark_lies_within_the_source() {
        for at in [-0.001, 10.001, f64::INFINITY] {
            refused(
                edited(|p| {
                    p.add_bookmark(None, at);
                    Ok(())
                }),
                RULE_BOOKMARK,
            );
        }
        edited(|p| {
            p.add_bookmark(None, 0.0);
            p.add_bookmark(None, LENGTH);
            Ok(())
        })
        .unwrap();
    }

    #[test]
    fn crop_lies_within_the_picture_and_is_not_empty() {
        let crop = |x, y, w, h| SettingsChange {
            crop: Some(Some(Crop { x, y, w, h })),
            ..Default::default()
        };
        for (x, y, w, h) in [
            (0.0, 0.0, 0.0, 1.0),
            (0.0, 0.0, 1.0, 0.0),
            (0.5, 0.0, 0.6, 1.0),
            (0.0, 0.5, 1.0, 0.6),
            (-0.1, 0.0, 0.5, 0.5),
            (0.0, 0.0, 1.2, 1.0),
        ] {
            refused(
                edited(|p| p.set_settings(None, crop(x, y, w, h))),
                RULE_CROP,
            );
        }
        edited(|p| p.set_settings(None, crop(0.0, 0.0, 1.0, 1.0))).unwrap();
        edited(|p| p.set_settings(None, crop(0.1, 0.2, 0.8, 0.4))).unwrap();
    }

    #[test]
    fn a_negative_width_or_fps_is_refused_by_the_rule_like_zero() {
        for (width, fps, rule) in [(Some(-5), None, RULE_WIDTH), (None, Some(-1), RULE_FPS)] {
            refused(
                edited(|p| {
                    p.set_settings(
                        None,
                        SettingsChange {
                            width,
                            fps,
                            ..Default::default()
                        },
                    )
                }),
                rule,
            );
        }
    }

    #[test]
    fn saving_at_the_same_time_never_fails_or_leaves_a_temporary_file() {
        let dir = std::env::temp_dir().join(format!("loopcut-save-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("demo.mp4.loopcut.json");
        let threads: Vec<_> = (0..8)
            .map(|_| {
                let path = path.clone();
                std::thread::spawn(move || {
                    (0..30)
                        .try_for_each(|_| save(&path, &project()))
                        .map_err(|e| e.0)
                })
            })
            .collect();
        let results: Vec<_> = threads.into_iter().map(|t| t.join().unwrap()).collect();
        let names: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        std::fs::remove_dir_all(&dir).unwrap();
        assert!(
            results.iter().all(std::result::Result::is_ok),
            "{results:?}"
        );
        assert_eq!(names, ["demo.mp4.loopcut.json"]);
    }

    #[test]
    fn width_fps_and_size_target_are_positive() {
        refused(
            edited(|p| {
                p.set_settings(
                    None,
                    SettingsChange {
                        width: Some(0),
                        ..Default::default()
                    },
                )
            }),
            RULE_WIDTH,
        );
        refused(
            edited(|p| {
                p.set_settings(
                    None,
                    SettingsChange {
                        fps: Some(0),
                        ..Default::default()
                    },
                )
            }),
            RULE_FPS,
        );
        for mb in [0.0, -1.0, f64::NAN] {
            refused(
                edited(|p| {
                    p.set_settings(
                        None,
                        SettingsChange {
                            size_target_mb: Some(Some(mb)),
                            ..Default::default()
                        },
                    )
                }),
                RULE_SIZE,
            );
        }
    }

    #[test]
    fn names_are_not_empty_but_need_not_be_unique() {
        refused(
            edited(|p| {
                p.add_clip(Some("  ".into()), 1.0, 2.0, true);
                Ok(())
            }),
            RULE_NAME,
        );
        refused(
            edited(|p| {
                p.add_bookmark(Some(String::new()), 1.0);
                Ok(())
            }),
            RULE_NAME,
        );
        edited(|p| {
            p.add_clip(Some("same".into()), 1.0, 3.0, true);
            p.add_clip(Some("same".into()), 2.0, 4.0, true); // overlapping too
            Ok(())
        })
        .unwrap();
    }

    #[test]
    fn ids_must_be_unique() {
        let mut p = project();
        p.add_clip(None, 1.0, 2.0, true);
        p.add_clip(None, 3.0, 4.0, true);
        p.clips[1].id = "c1".into();
        refused(p.validate(LENGTH).map(|()| p), RULE_ID);
    }

    #[test]
    fn a_clip_override_is_checked_like_the_project_setting() {
        refused(
            edited(|p| {
                let id = p.add_clip(None, 1.0, 2.0, true);
                p.set_settings(
                    Some(&id),
                    SettingsChange {
                        width: Some(0),
                        ..Default::default()
                    },
                )
            }),
            RULE_WIDTH,
        );
    }

    #[test]
    fn ids_are_one_more_than_the_largest_in_use_and_never_move_to_another_clip() {
        let mut p = project();
        let ids: Vec<_> = (0..3)
            .map(|i| p.add_clip(None, f64::from(i), f64::from(i) + 1.0, true))
            .collect();
        assert_eq!(ids, ["c1", "c2", "c3"]);
        p.remove_clip("c2").unwrap();
        assert_eq!(p.add_clip(None, 0.0, 1.0, true), "c4");
        assert_eq!(
            p.add_bookmark(None, 1.0),
            "b1",
            "bookmarks count separately"
        );
    }

    #[test]
    fn edits_change_what_they_name_and_nothing_else() {
        let mut p = project();
        let id = p.add_clip(Some("a".into()), 1.0, 2.0, true);
        p.set_clip(
            &id,
            ClipChange {
                out_point: Some(2.0004),
                export: Some(false),
                ..Default::default()
            },
        )
        .unwrap();
        let clip = &p.clips[0];
        assert_eq!(
            (
                clip.name.as_str(),
                clip.in_point,
                clip.out_point,
                clip.export
            ),
            ("a", 1.0, 2.0, false)
        );
        assert!(p.set_clip("c9", ClipChange::default()).is_err());
        assert!(p.remove_clip("c9").is_err());
        assert!(p.set_bookmark("b9", None, None).is_err());
        assert!(p.remove_bookmark("b9").is_err());
    }

    #[test]
    fn project_settings_reset_to_the_defaults_and_clip_settings_to_the_project() {
        let mut p = project();
        p.set_settings(
            None,
            SettingsChange {
                width: Some(100),
                format: Some(Format::Mp4),
                ..Default::default()
            },
        )
        .unwrap();
        p.set_settings(
            None,
            SettingsChange {
                reset: vec![Field::Width],
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!((p.settings.width, p.settings.format), (480, Format::Mp4));

        let id = p.add_clip(None, 1.0, 2.0, true);
        let crop = Crop {
            x: 0.0,
            y: 0.0,
            w: 0.5,
            h: 0.5,
        };
        p.set_settings(
            Some(&id),
            SettingsChange {
                width: Some(50),
                crop: Some(Some(crop)),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(p.clips[0].settings.crop, Some(Some(crop)));
        p.set_settings(
            Some(&id),
            SettingsChange {
                reset: vec![Field::Width, Field::Crop],
                ..Default::default()
            },
        )
        .unwrap();
        assert!(p.clips[0].settings.is_empty());
    }

    #[test]
    fn a_clip_crop_of_null_means_no_crop_and_survives_the_file() {
        let json =
            r#"{"id":"c1","name":"x","in":1.0,"out":2.0,"export":true,"settings":{"crop":null}}"#;
        let clip: Clip = serde_json::from_str(json).unwrap();
        assert_eq!(clip.settings.crop, Some(None));
        assert_eq!(serde_json::to_string(&clip).unwrap(), json);
    }

    #[test]
    fn project_paths_come_from_the_source_or_the_project() {
        let folder = Path::new("data/projects");
        let at = |arg: &str| project_path_in(Some(folder), Path::new(arg));
        let name = |path: PathBuf| path.file_name().unwrap().to_str().unwrap().to_string();
        // In the projects folder, named after the video and a mark of where it is.
        let kept = at("a/demo.mp4");
        assert_eq!(kept.parent(), Some(folder));
        let named = name(kept.clone());
        assert!(
            named.starts_with("demo.mp4-") && named.ends_with(FILE_SUFFIX),
            "{named}"
        );
        // The same video however it is spelt; another video of the same name has its own.
        assert_eq!(at("a/./x/../demo.mp4"), kept);
        assert_ne!(at("b/demo.mp4"), kept);
        // A project file is itself, wherever it is.
        assert_eq!(
            at("a/demo.mp4.loopcut.json"),
            PathBuf::from("a/demo.mp4.loopcut.json")
        );
        // With no projects folder, beside the video.
        assert_eq!(
            project_path_in(None, Path::new("a/demo.mp4")),
            PathBuf::from("a/demo.mp4.loopcut.json")
        );
        assert_eq!(
            project().source_path(Path::new("a/demo.mp4.loopcut.json")),
            PathBuf::from("a/demo.mp4")
        );
    }

    #[test]
    fn the_source_path_has_no_dots_in_it() {
        let file = Path::new("a/sub/demo.mp4.loopcut.json");
        let at = |source: &str| Project::new(source.to_string()).source_path(file);
        assert_eq!(at("../b.mp4"), PathBuf::from("a/b.mp4"));
        assert_eq!(at("./x/../b.mp4"), PathBuf::from("a/sub/b.mp4"));
        assert_eq!(at("../../../b.mp4"), PathBuf::from("../b.mp4"));
    }
}
