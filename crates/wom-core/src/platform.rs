//! Windows 端能力实现
//!
//! 基于 [`windows`] 库，需要用到的 API 依赖哪些 Feature ，详见（但是并不完全准确） <https://microsoft.github.io/windows-rs/features/>

pub mod power;

pub mod monoff;

pub mod keep_awake;
