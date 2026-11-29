//! 系统能力
//!
//! ## Windows
//!
//! 基于 `windows` 库，需要用到的 API 依赖哪些 Feature ，详见 <https://microsoft.github.io/windows-rs/features/>

use strum::{EnumIter, EnumString, IntoStaticStr};
use windows::{
    Win32::{
        System::Power::SetSuspendState,
        UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_HIDE},
    },
    core::{BOOL, w},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, EnumIter, EnumString, IntoStaticStr)]
pub enum SysAction {
    /// 关机
    #[cfg(windows)]
    SysShutdown,
    /// 重启
    #[cfg(windows)]
    SysRestart,
    /// 休眠
    #[cfg(windows)]
    SysHibernate,
    /// 睡眠
    #[cfg(windows)]
    SysSleep,
    // 保持唤醒
    // 屏幕关闭
}

pub fn execute(action: SysAction) {
    match action {
        SysAction::SysShutdown => unsafe {
            //间接执行，无需提升进程权限
            ShellExecuteW(None, None, w!("shutdown"), w!("/s /t 0"), None, SW_HIDE);
        },
        SysAction::SysRestart => unsafe {
            ShellExecuteW(None, None, w!("shutdown"), w!("/r /t 0"), None, SW_HIDE);
        },
        SysAction::SysHibernate => unsafe {
            ShellExecuteW(None, None, w!("shutdown"), w!("/h"), None, SW_HIDE);
            // SetSuspendState(BOOL(1).into(), BOOL(0).into(), BOOL(0).into());
        },
        SysAction::SysSleep => unsafe {
            // todo 待测试
            SetSuspendState(BOOL(0).into(), BOOL(0).into(), BOOL(0).into());
        },
    }
}
