//! Windows 端能力实现
//!
//! 基于 [`windows`] 库，需要用到的 API 依赖哪些 Feature ，详见（但是并不完全准确） <https://microsoft.github.io/windows-rs/features/>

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
    core::{BOOL, Error, PCWSTR, Result, w},
};

// region: power

/// 关机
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
        // SetSuspendState(BOOL(1).into(), BOOL(0).into(), BOOL(0).into());
    }
}

/// 睡眠
pub fn sleep() {
    unsafe {
        // todo 待测试
        SetSuspendState(BOOL(0).into(), BOOL(0).into(), BOOL(0).into());
    }
}

// endregion

// region: monitor

const WINDOW_CLASS_NAME: PCWSTR = w!("MonitorPowerWindowClass");
// See https://learn.microsoft.com/en-us/windows/win32/menurc/wm-syscommand
const OFF_MONITORPOWER: LPARAM = LPARAM(2);

/// 关闭显式屏
///
/// 实现参考 <https://github.com/t-mart/monoff/>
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

pub fn keep_awake() -> Result<KeepAwake> {
    KeepAwake::new(true, false)
}

/// 必须长期持有，销毁时清理状态
///
/// 实现参考 <https://github.com/segevfiner/keepawake-rs/>
#[derive(Debug)]
pub struct KeepAwake {
    previous_state: EXECUTION_STATE,
}

impl KeepAwake {
    /// 创建实例，并立即开始保持系统唤醒
    /// - `display`: 同时保持显示器常量
    /// - `awaymod`: 强制让睡眠变成离开模式
    pub fn new(display: bool, awaymod: bool) -> Result<Self> {
        // ES_CONTINUOUS 使状态持久化
        // ES_SYSTEM_REQUIRED 阻止系统进入睡眠状态
        // ES_DISPLAY_REQUIRED 强制显示器保持开启
        // ES_AWAYMODE_REQUIRED 系统被触发睡眠时，切换到“离开模式”，而非真正的睡眠
        let mut flags = ES_CONTINUOUS | ES_SYSTEM_REQUIRED;
        if display {
            flags |= ES_DISPLAY_REQUIRED;
        }
        if awaymod {
            flags |= ES_AWAYMODE_REQUIRED;
        }

        let previous_state = unsafe { SetThreadExecutionState(flags) };
        if previous_state == EXECUTION_STATE(0) {
            return Err(Error::from_thread());
        }
        Ok(Self { previous_state })
    }
}

impl Drop for KeepAwake {
    fn drop(&mut self) {
        unsafe {
            // 恢复到之前的状态
            SetThreadExecutionState(self.previous_state);
        }
    }
}

// endregion
