//! 在默认资源管理器中选中目标
//!
//! 基于 [`opener`] ，底层是 SHOpenFolderAndSelectItems
//! - 并非库的文档注释里说的 `explorer.exe /select, <path>`
//! - 详见 <https://github.com/Seeker14491/opener/blob/master/opener/src/windows/reveal.rs>
//!
//! 其他实现： tauri-plugin-opener
//! - 依赖整个 Tauri ，没法单独引用他的内部实现，并且他的实现比较复杂
//! - 详见 <https://github.com/tauri-apps/plugins-workspace/blob/v2/plugins/opener/src/reveal_item_in_dir.rs>

use std::path::Path;

use opener::{OpenError, reveal};

#[derive(Debug, thiserror::Error)]
pub enum RevealError {
    #[error("failed reveal, {0}")]
    FailedReveal(#[from] OpenError),
}

#[inline]
pub fn reveal_item(path: impl AsRef<Path>) -> Result<(), RevealError> {
    reveal(path)?;
    Ok(())
}
