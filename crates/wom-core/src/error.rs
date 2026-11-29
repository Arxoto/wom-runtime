use thiserror::Error;

use crate::launcher::LauncherParseError;

#[derive(Debug, Error)]
#[non_exhaustive]
pub enum Error {
    #[error(transparent)]
    LauncherError(#[from] LauncherParseError),

    #[cfg(windows)]
    #[error(transparent)]
    WindowsError(#[from] windows::core::Error),
}

pub type Result<T> = std::result::Result<T, Error>;
