//! 关闭屏幕，目前仅支持 Windows 系统

#[cfg(windows)]
pub mod impl_windows {

    use windows::{
        Win32::{
            Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, WPARAM},
            System::LibraryLoader::GetModuleHandleW,
            UI::WindowsAndMessaging::{
                CW_USEDEFAULT, CreateWindowExW, DefWindowProcW, RegisterClassW, SC_MONITORPOWER,
                SendNotifyMessageW, WM_SYSCOMMAND, WNDCLASSW, WS_OVERLAPPED,
            },
        },
        core::{PCWSTR, Result, w},
    };

    const WINDOW_CLASS_NAME: PCWSTR = w!("MonitorPowerWindowClass");
    // See https://learn.microsoft.com/en-us/windows/win32/menurc/wm-syscommand
    const OFF_MONITORPOWER: LPARAM = LPARAM(2);

    /// 关闭屏幕，实际可能因为系统版本，进入“新型待机状态”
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
}

#[cfg(windows)]
pub use impl_windows::*;
