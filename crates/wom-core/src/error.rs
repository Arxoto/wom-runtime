use thiserror::Error;

use crate::launcher::LauncherParseError;

#[derive(Debug, Error)]
#[non_exhaustive]
pub enum Error {
    #[error("launcher parse failed: {0}")]
    LauncherError(#[from] LauncherParseError),

    #[cfg(windows)]
    #[error("windows platform error: {0}")]
    WindowsError(#[from] windows::core::Error),

    #[error("keepawake error, {0}")]
    KeepAwakeError(#[from] keepawake::Error),
}

pub type Result<T> = std::result::Result<T, Error>;
