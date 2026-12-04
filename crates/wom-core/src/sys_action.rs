#[cfg(windows)]
mod impl_for_windows {
    use strum::{EnumIter, EnumString, IntoStaticStr};

    use crate::{Result, platform};

    #[derive(Debug, Clone, Copy, PartialEq, Eq, EnumIter, EnumString, IntoStaticStr)]
    pub enum SysAction {
        /// 关机
        SysShutdown,
        /// 重启
        SysRestart,
        /// 休眠
        SysHibernate,
        /// 睡眠
        SysSleep,
        /// 保持唤醒
        KeepAwake,
        /// 取消保持唤醒
        CancelAwake,
        /// 屏幕关闭
        TurnOffMonitors,
    }

    #[derive(Debug, Default)]
    pub struct SysActionHandler {
        keep_awake: Option<platform::KeepAwake>,
    }

    impl SysActionHandler {
        pub fn execute(&mut self, action: SysAction) -> Result<()> {
            match action {
                SysAction::SysShutdown => {
                    platform::shutdown();
                }
                SysAction::SysRestart => {
                    platform::restart();
                }
                SysAction::SysHibernate => {
                    platform::hibernate();
                }
                SysAction::SysSleep => {
                    platform::sleep();
                }
                SysAction::KeepAwake => {
                    if self.keep_awake.is_none() {
                        self.keep_awake = Some(platform::keep_awake_display()?);
                    }
                }
                SysAction::CancelAwake => {
                    if self.keep_awake.is_some() {
                        self.keep_awake = None;
                    }
                }
                SysAction::TurnOffMonitors => {
                    platform::turn_off_monitors()?;
                }
            }
            Ok(())
        }

        pub fn is_keep_awake(&self) -> bool {
            self.keep_awake.is_some()
        }
    }
}

#[cfg(windows)]
pub use impl_for_windows::*;
