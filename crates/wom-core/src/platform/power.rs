//! 电源控制，目前仅支持 Windows 系统，可使用库 [`system_shutdown`]

#[cfg(windows)]
pub mod impl_windows {

    use windows::{
        Win32::{
            System::Power::SetSuspendState,
            UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_HIDE},
        },
        core::w,
    };

    /// 关机
    ///
    /// 完整实现可参考 <https://github.com/risoflora/system_shutdown>
    pub fn shutdown() {
        unsafe {
            // 通过 shutdown 工具间接执行，无需提升进程权限
            // 并且无需知道执行结果，否则应该使用 ShellExecuteExW
            ShellExecuteW(None, None, w!("shutdown"), w!("/s /t 0"), None, SW_HIDE);
        }
    }

    /// 重启
    pub fn restart() {
        unsafe {
            ShellExecuteW(None, None, w!("shutdown"), w!("/r /t 0"), None, SW_HIDE);
        }
    }

    /// 休眠
    pub fn hibernate() {
        unsafe {
            ShellExecuteW(None, None, w!("shutdown"), w!("/h"), None, SW_HIDE);
            // SetSuspendState(true, false, false);
        }
    }

    /// 睡眠
    pub fn sleep() {
        unsafe {
            SetSuspendState(false, false, false);
        }
    }
}

#[cfg(windows)]
pub use impl_windows::*;
