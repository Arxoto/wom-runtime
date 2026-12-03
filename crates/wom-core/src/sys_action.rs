use strum::{EnumIter, EnumString, IntoStaticStr};

use crate::{Result, platform};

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
    /// 保持唤醒
    #[cfg(windows)]
    KeepAwake,
    /// 取消保持唤醒
    #[cfg(windows)]
    CancelAwake,
    /// 屏幕关闭
    #[cfg(windows)]
    TurnOffMonitors,
}

#[derive(Debug, Default)]
pub struct SysActionHandler {
    #[cfg(windows)]
    keep_awake: Option<platform::KeepAwake>,
}

impl SysActionHandler {
    pub fn execute(&mut self, action: SysAction) -> Result<()> {
        match action {
            #[cfg(windows)]
            SysAction::SysShutdown => {
                platform::shutdown();
            }
            #[cfg(windows)]
            SysAction::SysRestart => {
                platform::restart();
            }
            #[cfg(windows)]
            SysAction::SysHibernate => {
                platform::hibernate();
            }
            #[cfg(windows)]
            SysAction::SysSleep => {
                platform::sleep();
            }
            #[cfg(windows)]
            SysAction::KeepAwake => {
                if self.keep_awake.is_none() {
                    self.keep_awake = Some(platform::keep_awake_display()?);
                }
            }
            #[cfg(windows)]
            SysAction::CancelAwake => {
                if self.keep_awake.is_some() {
                    self.keep_awake = None;
                }
            }
            #[cfg(windows)]
            SysAction::TurnOffMonitors => {
                platform::turn_off_monitors()?;
            }
        }
        Ok(())
    }

    #[cfg(windows)]
    pub fn is_keep_awake(&self) -> bool {
        self.keep_awake.is_some()
    }
}
