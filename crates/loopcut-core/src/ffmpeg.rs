//! Finding FFmpeg and ffprobe: the folder named by `LOOPCUT_FFMPEG_DIR`, then beside the
//! running binary (the bundled copies), then the system path.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Folder that, when set, is searched first for FFmpeg and ffprobe.
pub const FFMPEG_DIR_ENV: &str = "LOOPCUT_FFMPEG_DIR";

/// Full path of `name` (`"ffmpeg"` or `"ffprobe"`), or `None` if it is nowhere.
pub fn find_tool(name: &str) -> Option<PathBuf> {
    let env_dir = dir_from_env(std::env::var_os(FFMPEG_DIR_ENV));
    find_in(
        name,
        env_dir.as_deref(),
        exe_dir().as_deref(),
        std::env::var_os("PATH"),
    )
}

/// An empty value counts as not set: joined onto a file name it would mean the current folder.
fn dir_from_env(value: Option<OsString>) -> Option<PathBuf> {
    value.filter(|v| !v.is_empty()).map(PathBuf::from)
}

fn find_in(
    name: &str,
    env_dir: Option<&Path>,
    exe_dir: Option<&Path>,
    path: Option<OsString>,
) -> Option<PathBuf> {
    let file = file_name(name);
    let path_dirs = path.iter().flat_map(std::env::split_paths);
    env_dir
        .map(Path::to_path_buf)
        .into_iter()
        .chain(exe_dir.map(Path::to_path_buf))
        .chain(path_dirs)
        .map(|dir| dir.join(&file))
        .find(|candidate| candidate.is_file())
}

fn file_name(name: &str) -> OsString {
    let mut file = OsString::from(name);
    file.push(std::env::consts::EXE_SUFFIX);
    file
}

/// Keeps a console window from flashing up when the GUI program starts `command`.
#[cfg_attr(not(windows), allow(unused_variables))]
pub(crate) fn no_window(command: &mut Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
}

/// Folder of the running binary, where the bundled FFmpeg and ffprobe are installed.
fn exe_dir() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    // On Windows canonicalize adds a \?\ prefix, so only resolve symlinks elsewhere.
    #[cfg(unix)]
    let exe = std::fs::canonicalize(exe).ok()?;
    Some(exe.parent()?.to_path_buf())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    /// A temp folder that may hold a fake FFmpeg, removed on drop.
    struct Dir(PathBuf);

    impl Dir {
        fn new(label: &str, holding_tool: bool) -> Dir {
            let dir = std::env::temp_dir().join(format!("loopcut-{}-{label}", std::process::id()));
            fs::create_dir_all(&dir).unwrap();
            if holding_tool {
                fs::write(dir.join(file_name("ffmpeg")), b"").unwrap();
            }
            Dir(dir)
        }
        fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn path_var(dir: &Dir) -> Option<std::ffi::OsString> {
        Some(std::env::join_paths([dir.path()]).unwrap())
    }

    fn expect(dir: &Dir) -> Option<PathBuf> {
        Some(dir.path().join(file_name("ffmpeg")))
    }

    #[test]
    fn environment_folder_wins_over_beside_binary_and_system_path() {
        let (env, beside, sys) = (
            Dir::new("env1", true),
            Dir::new("beside1", true),
            Dir::new("sys1", true),
        );
        let found = find_in(
            "ffmpeg",
            Some(env.path()),
            Some(beside.path()),
            path_var(&sys),
        );
        assert_eq!(found, expect(&env));
    }

    #[test]
    fn beside_binary_wins_over_system_path() {
        let (beside, sys) = (Dir::new("beside2", true), Dir::new("sys2", true));
        let found = find_in("ffmpeg", None, Some(beside.path()), path_var(&sys));
        assert_eq!(found, expect(&beside));
    }

    #[test]
    fn environment_folder_without_the_tool_falls_through() {
        let (env, beside) = (Dir::new("env3", false), Dir::new("beside3", true));
        let found = find_in("ffmpeg", Some(env.path()), Some(beside.path()), None);
        assert_eq!(found, expect(&beside));
    }

    #[test]
    fn system_path_is_the_last_resort() {
        let (beside, sys) = (Dir::new("beside4", false), Dir::new("sys4", true));
        let found = find_in("ffmpeg", None, Some(beside.path()), path_var(&sys));
        assert_eq!(found, expect(&sys));
    }

    #[test]
    fn an_empty_environment_value_is_the_same_as_unset() {
        assert_eq!(dir_from_env(Some(OsString::new())), None);
        assert_eq!(dir_from_env(None), None);
        assert_eq!(
            dir_from_env(Some("tools".into())),
            Some(PathBuf::from("tools"))
        );
    }

    #[test]
    fn nothing_found_is_none() {
        let empty = Dir::new("empty5", false);
        assert_eq!(
            find_in("ffmpeg", None, Some(empty.path()), path_var(&empty)),
            None
        );
    }
}
