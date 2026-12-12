//! 保持唤醒，目前仅支持 Windows 系统，可使用库 [`keepawake`]

#[cfg(windows)]
pub mod impl_windows {

    use windows::{
        Win32::System::Power::{
            ES_AWAYMODE_REQUIRED, ES_CONTINUOUS, ES_DISPLAY_REQUIRED, ES_SYSTEM_REQUIRED,
            EXECUTION_STATE, SetThreadExecutionState,
        },
        core::{Error, Result},
    };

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
}

#[cfg(windows)]
pub use impl_windows::*;
