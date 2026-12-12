use std::ffi::OsStr;

#[derive(Debug, thiserror::Error)]
pub enum OpenError {
    #[error("failed open, {0}")]
    FailedOpen(#[from] std::io::Error),
}

#[inline]
pub fn open_that(path: impl AsRef<OsStr>) -> Result<(), OpenError> {
    open::that(path)?;
    Ok(())
}
