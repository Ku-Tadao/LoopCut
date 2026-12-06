pub mod export;
pub mod ffmpeg;
pub mod media;
pub mod preview;
pub mod project;
pub mod recents;

/// A reason something was refused or failed, written to be shown to a user as one line.
#[derive(Debug, Clone, PartialEq)]
pub struct Error(pub String);

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Error {}

pub type Result<T> = std::result::Result<T, Error>;
