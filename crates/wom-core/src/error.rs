use thiserror::Error;

use crate::launcher::LauncherParseError;

#[derive(Debug, Error)]
#[non_exhaustive]
pub enum Error {
    #[error(transparent)]
    LauncherError(#[from] LauncherParseError),
}

pub type Result<T> = std::result::Result<T, Error>;
