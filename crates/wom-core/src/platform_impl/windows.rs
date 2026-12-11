//! Windows 端能力实现
//!
//! 基于 [`windows`] 库，需要用到的 API 依赖哪些 Feature ，详见（但是并不完全准确） <https://microsoft.github.io/windows-rs/features/>

use std::path::Path;

use windows::{
    Win32::{
        Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, WPARAM},
        System::{
            LibraryLoader::GetModuleHandleW,
            Power::{
                ES_AWAYMODE_REQUIRED, ES_CONTINUOUS, ES_DISPLAY_REQUIRED, ES_SYSTEM_REQUIRED,
                EXECUTION_STATE, SetSuspendState, SetThreadExecutionState,
            },
        },
        UI::{
            Shell::ShellExecuteW,
            WindowsAndMessaging::{
                CW_USEDEFAULT, CreateWindowExW, DefWindowProcW, RegisterClassW, SC_MONITORPOWER,
                SW_HIDE, SendNotifyMessageW, WM_SYSCOMMAND, WNDCLASSW, WS_OVERLAPPED,
            },
        },
    },
    core::{Error, PCWSTR, Result, w},
};

// region: power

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

// endregion

// region: monitor

const WINDOW_CLASS_NAME: PCWSTR = w!("MonitorPowerWindowClass");
// See https://learn.microsoft.com/en-us/windows/win32/menurc/wm-syscommand
const OFF_MONITORPOWER: LPARAM = LPARAM(2);

/// 关闭显式屏，实际可能因为系统版本，进入“新型待机状态”
///
/// 实现参考 <https://github.com/t-mart/monoff/>
///
/// 系统日志见 `eventvwr.msc > Windows 日志 > 系统` ，找到 Kernel-Power 来源的事件
pub fn turn_off_monitors() -> Result<()> {
    // This function creates an invisible window that will accept a message to
    // turn off the monitors. Then, we send that message. (If this sounds
    // strange, then know that this is just how Windows works.)
    unsafe {
        let instance: HINSTANCE = GetModuleHandleW(None)?.into();

        let window_class = WNDCLASSW {
            hInstance: instance,
            lpszClassName: WINDOW_CLASS_NAME,
            lpfnWndProc: Some(window_proc),
            ..Default::default()
        };
        RegisterClassW(&window_class);

        let window = CreateWindowExW(
            Default::default(),
            WINDOW_CLASS_NAME,
            PCWSTR::null(),
            WS_OVERLAPPED,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            None,
            None,
            Some(instance),
            None,
        )?;

        SendNotifyMessageW(
            window,
            WM_SYSCOMMAND,
            WPARAM(SC_MONITORPOWER as usize),
            OFF_MONITORPOWER,
        )
    }
}

/// Handler for messages sent to our window.
extern "system" fn window_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    // As far as handling monitor power system command, we don't know how to do
    // it, but DefWindowProcW does, so we just passthrough to that.
    //
    // Why don't we just use DefWindowProcW directly, you ask? Because
    // DefWindowProcW is unsafe, but the interface for the lpfnWndProc field of
    // the WNDCLASSW wants a safe function. So, essentially, this is just a safe
    // wrapper function on an unsafe function. This might be a bug, at least
    // questionable design. See discussion here:
    //   - https://github.com/microsoft/windows-rs/issues/711
    //   - https://github.com/microsoft/windows-rs/issues/2556
    unsafe { DefWindowProcW(window, message, wparam, lparam) }
}

// endregion

// region: keep_awake

pub fn keep_awake_display() -> Result<KeepAwake> {
    KeepAwake::new(AwakeState::KeepDisplay)
}

/// 详见 <https://learn.microsoft.com/zh-cn/windows/win32/api/winbase/nf-winbase-setthreadexecutionstate>
/// - ES_CONTINUOUS 状态长期有效
/// - ES_SYSTEM_REQUIRED 重置系统空闲计时器，强制系统处于工作状态
/// - ES_DISPLAY_REQUIRED 重置显示空闲计时器，强制显示处于打开状态
/// - ES_AWAYMODE_REQUIRED 启用离开模式，单独使用时不影响睡眠空闲计时器
#[derive(Debug, Clone, Copy)]
pub enum AwakeState {
    /// 默认电源计划
    None,
    /// 低功耗的离开模式
    AwayMode,
    /// 保持唤醒
    KeepAwake,
    /// 保持唤醒和屏幕显示
    KeepDisplay,
}

impl AwakeState {
    pub fn get_esflags(self) -> EXECUTION_STATE {
        match self {
            AwakeState::None => ES_CONTINUOUS,
            AwakeState::AwayMode => ES_CONTINUOUS | ES_SYSTEM_REQUIRED | ES_AWAYMODE_REQUIRED,
            AwakeState::KeepAwake => ES_CONTINUOUS | ES_SYSTEM_REQUIRED,
            AwakeState::KeepDisplay => ES_CONTINUOUS | ES_SYSTEM_REQUIRED | ES_DISPLAY_REQUIRED,
        }
    }
}

/// 必须长期持有，销毁时清理状态，必须在 **主线程/专用线程** 上使用（不可跨线程调用）
///
/// 实现参考 <https://github.com/segevfiner/keepawake-rs/>
#[derive(Debug)]
pub struct KeepAwake(AwakeState);

impl KeepAwake {
    /// 创建实例，并立即开始保持系统唤醒
    pub fn new(state: AwakeState) -> Result<Self> {
        Self::set(state.get_esflags())?;
        Ok(Self(state))
    }

    pub fn set_state(&mut self, state: AwakeState) -> Result<()> {
        Self::set(state.get_esflags())?;
        self.0 = state;
        Ok(())
    }

    pub fn cleanup(&mut self) -> Result<()> {
        self.set_state(AwakeState::None)
    }

    pub fn set(esflags: EXECUTION_STATE) -> Result<EXECUTION_STATE> {
        let previous_state = unsafe { SetThreadExecutionState(esflags) };
        if previous_state == EXECUTION_STATE(0) {
            return Err(Error::from_thread());
        }
        Ok(previous_state)
    }
}

impl Drop for KeepAwake {
    fn drop(&mut self) {
        let _ = self.cleanup();
    }
}

// endregion

// region: reveal_or_select

/// 为什么自己实现：
/// - opener 虽然支持 reveal ，但是他是基于 `explorer.exe /select, <path>` 实现的，实测鲁棒性不强
/// - tauri-plugin-opener 也是自己实现的，但是他依赖过重（ Tauri ），只能参考他实现
///
/// see <https://github.com/tauri-apps/plugins-workspace/blob/v2/plugins/opener/src/reveal_item_in_dir.rs>
pub fn reveal_item_in_dir(_path: impl AsRef<Path>) {
    todo!("把所有的 runner 都移到 core 项目中，并根据功能进行区分，内部再根据平台各自实现")
}

// endregion
