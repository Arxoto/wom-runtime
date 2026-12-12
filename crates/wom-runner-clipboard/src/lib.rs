//! 实现参考 <https://github.com/tauri-apps/plugins-workspace/blob/v2/plugins/clipboard-manager/src/desktop.rs>

use std::sync::Mutex;

/// Alias for `Result<T, Error>` used throughout this crate.
pub type ClipboardResult<T> = Result<T, ClipboardError>;

/// Errors that can occur while interacting with the system clipboard.
#[derive(Debug, thiserror::Error)]
pub enum ClipboardError {
    #[error("Clipboard error, {0}")]
    Clipboard(String),
}

impl From<arboard::Error> for ClipboardError {
    fn from(error: arboard::Error) -> Self {
        Self::Clipboard(error.to_string())
    }
}

impl From<&arboard::Error> for ClipboardError {
    fn from(error: &arboard::Error) -> Self {
        Self::Clipboard(error.to_string())
    }
}

/// Access to the clipboard APIs.
///  
/// 进程退出前必须确保执行 [`Self::cleanup`]
pub struct Clipboard {
    // According to arboard docs the clipboard must be dropped before exit.
    // Since tauri doesn't call drop on exit we'll use an Option to take() on RunEvent::Exit.
    clipboard: Result<Mutex<Option<arboard::Clipboard>>, arboard::Error>,
}

impl Default for Clipboard {
    fn default() -> Self {
        Self {
            clipboard: arboard::Clipboard::new().map(|c| Mutex::new(Some(c))),
        }
    }
}

// 正常退出的兜底措施
impl Drop for Clipboard {
    fn drop(&mut self) {
        self.cleanup();
    }
}

impl Clipboard {
    fn with_clipboard<T>(
        &self,
        f: impl FnOnce(&mut arboard::Clipboard) -> Result<T, arboard::Error>,
    ) -> Result<T, ClipboardError> {
        match &self.clipboard {
            Ok(clipboard) => f(clipboard.lock().unwrap().as_mut().unwrap()).map_err(Into::into),
            Err(e) => Err(ClipboardError::from(e)),
        }
    }

    /// Writes plain text to the system clipboard.
    ///
    /// # Errors
    ///
    /// Returns [`ClipboardError::Clipboard`] if the clipboard could not be initialized or the
    /// underlying [`arboard`] operation fails.
    pub fn write_text(&self, text: &str) -> ClipboardResult<()> {
        self.with_clipboard(|c| c.set_text(text))
    }

    /// Warning: This method should not be used on the main thread! Otherwise the underlying libraries may deadlock on Linux, freezing the whole app, when trying to copy data copied from this app, for example if the user copies text from the WebView.
    pub fn read_text(&self) -> ClipboardResult<String> {
        self.with_clipboard(|c| c.get_text())
    }

    /// Writes HTML to the system clipboard, with an optional plain text fallback for targets
    /// that cannot render it.
    ///
    /// # Errors
    ///
    /// Returns [`ClipboardError::Clipboard`] if the clipboard could not be initialized or the
    /// underlying [`arboard`] operation fails.
    pub fn write_html(&self, html: &str, alt_text: Option<&str>) -> ClipboardResult<()> {
        self.with_clipboard(|c| c.set_html(html, alt_text))
    }

    /// Clears the system clipboard.
    ///
    /// # Errors
    ///
    /// Returns [`ClipboardError::Clipboard`] if the clipboard could not be initialized or the
    /// underlying [`arboard`] operation fails.
    pub fn clear(&self) -> ClipboardResult<()> {
        self.with_clipboard(|c| c.clear())
    }

    pub fn cleanup(&self) {
        if let Ok(clipboard) = &self.clipboard {
            clipboard.lock().unwrap().take();
        }
    }
}
