//! Recents: the projects the user opened lately, most recent first, kept as a small JSON list in
//! the per-user app-data folder. The window adds to it; the MCP server reads it.

use crate::{Error, Result};
use std::path::{Path, PathBuf};

/// How many projects are remembered.
pub const CAP: usize = 20;
/// When set, the folder that holds the list instead of the per-user app-data folder.
pub const DATA_DIR_ENV: &str = "LOOPCUT_DATA_DIR";
const FILE_NAME: &str = "recents.json";

/// The per-user folder LoopCut keeps its own files in: `LOOPCUT_DATA_DIR`, else
/// `%APPDATA%\LoopCut` on Windows or `~/Library/Application Support/LoopCut` on macOS. `None`
/// if the user has no such folder.
pub fn data_folder() -> Option<PathBuf> {
    Some(match std::env::var_os(DATA_DIR_ENV).filter(|v| !v.is_empty()) {
        Some(dir) => PathBuf::from(dir),
        None if cfg!(windows) => PathBuf::from(std::env::var_os("APPDATA")?).join("LoopCut"),
        None => {
            PathBuf::from(std::env::var_os("HOME")?).join("Library/Application Support/LoopCut")
        }
    })
}

/// Where the list lives: in the data folder.
pub fn default_file() -> Option<PathBuf> {
    Some(data_folder()?.join(FILE_NAME))
}

/// The remembered project files, most recent first. Files that are gone are left out. A list
/// that is missing or unreadable is an empty one: it is only a convenience.
pub fn list(file: &Path) -> Vec<PathBuf> {
    read(file).into_iter().filter(|p| p.is_file()).collect()
}

/// Puts `project` (the path of a project file) first, dropping any earlier mention of it and
/// anything past `CAP`.
pub fn add(file: &Path, project: &Path) -> Result<()> {
    let mut paths = read(file);
    paths.retain(|p| p != project);
    paths.insert(0, project.to_path_buf());
    paths.truncate(CAP);
    let write = || -> std::io::Result<()> {
        if let Some(folder) = file.parent() {
            std::fs::create_dir_all(folder)?;
        }
        std::fs::write(file, serde_json::to_string_pretty(&paths)?)
    };
    write().map_err(|e| Error(format!("cannot write {}: {e}", file.display())))
}

fn read(file: &Path) -> Vec<PathBuf> {
    std::fs::read_to_string(file)
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A temp folder with a few real project files in it, removed on drop.
    struct Dir(PathBuf);

    impl Dir {
        fn new(label: &str) -> Dir {
            let dir = std::env::temp_dir()
                .join(format!("loopcut-recents-{}-{label}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            Dir(dir)
        }
        fn project(&self, name: &str) -> PathBuf {
            let path = self
                .0
                .join(format!("{name}{}", crate::project::FILE_SUFFIX));
            std::fs::write(&path, "{}").unwrap();
            path
        }
        fn list(&self) -> PathBuf {
            // Not yet there: `add` must create the folder as well as the file.
            self.0.join("data").join(FILE_NAME)
        }
    }

    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn nothing_is_remembered_at_first() {
        let dir = Dir::new("empty");
        assert!(list(&dir.list()).is_empty());
    }

    #[test]
    fn the_most_recent_project_comes_first_and_opening_one_again_moves_it_up() {
        let dir = Dir::new("order");
        let (a, b, c) = (dir.project("a"), dir.project("b"), dir.project("c"));
        for p in [&a, &b, &c, &a] {
            add(&dir.list(), p).unwrap();
        }
        assert_eq!(list(&dir.list()), [a, c, b]);
    }

    #[test]
    fn only_the_newest_few_are_kept() {
        let dir = Dir::new("cap");
        let projects: Vec<_> = (0..CAP + 3)
            .map(|i| dir.project(&format!("p{i}")))
            .collect();
        for p in &projects {
            add(&dir.list(), p).unwrap();
        }
        let kept = list(&dir.list());
        assert_eq!(kept.len(), CAP);
        assert_eq!(kept[0], projects[CAP + 2]);
        assert!(!kept.contains(&projects[0]));
    }

    #[test]
    fn a_project_that_is_gone_is_not_listed() {
        let dir = Dir::new("gone");
        let (a, b) = (dir.project("a"), dir.project("b"));
        add(&dir.list(), &a).unwrap();
        add(&dir.list(), &b).unwrap();
        std::fs::remove_file(&b).unwrap();
        assert_eq!(list(&dir.list()), [a]);
    }

    #[test]
    fn a_damaged_list_reads_as_empty_and_is_replaced_by_the_next_add() {
        let dir = Dir::new("damaged");
        let a = dir.project("a");
        std::fs::create_dir_all(dir.list().parent().unwrap()).unwrap();
        std::fs::write(dir.list(), "not json").unwrap();
        assert!(list(&dir.list()).is_empty());
        add(&dir.list(), &a).unwrap();
        assert_eq!(list(&dir.list()), [a]);
    }
}
