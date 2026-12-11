pub mod search;

pub mod scan;

pub mod launcher;

// 模块重导出，实现跨平台兼容
// 不单独创建 platform_impl.rs 是为了加载模块和重导出写一个地方

#[cfg(windows)]
mod platform_impl {
    pub mod windows;
}

#[cfg(windows)]
pub use platform_impl::windows as platform;

mod error;

pub mod sys_action;
pub mod sys_thread;

pub mod runner_helper;

pub mod plugin_framework;

pub mod plugin_impls;

pub use error::{Error, Result};
