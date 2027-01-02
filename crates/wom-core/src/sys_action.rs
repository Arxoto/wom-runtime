use serde::Serialize;
use strum::{EnumIter, EnumString};

use crate::Result;

#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    EnumIter,
    EnumString,
    strum::Display,
    strum::AsRefStr,
    strum::IntoStaticStr,
)]
pub enum SysAction {
    /// 关机
    SysShutdown,
    /// 重启
    SysReboot,
    /// 休眠
    SysHibernate,
    /// 睡眠
    SysSleep,
    /// 屏幕关闭
    #[cfg(windows)]
    TurnOffMonitors,
    /// 保持唤醒
    KeepAwake,
    /// 保持唤醒和屏幕显示
    KeepDisplay,
    /// 取消保持唤醒
    CancelAwake,
}

/// 由于 KeepAwake 的特殊要求，必须在 **主线程/专用线程** 中执行，线程池和异步环境下使用会有问题，见 [`crate::platform::keep_awake`] 里的 `KeepAwake`
///
/// 参考使用 [`crate::sys_thread::SysThread`]
#[derive(Default)]
pub struct SysActionHandler {
    keep_awake: Option<(KeepAwakeType, keepawake::KeepAwake)>,
}

/// 内部状态是否修改，如 [`SysActionHandler`]
#[derive(Debug, Clone, Copy, Serialize)]
pub struct StatChanged(pub bool);

/// 参数详细解释参考 [`crate::platform::keep_awake`] 里的 `AwakeState`
#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    EnumIter,
    EnumString,
    strum::Display,
    strum::AsRefStr,
    strum::IntoStaticStr,
)]
pub enum KeepAwakeType {
    /// 保持唤醒
    Awake,
    /// 保持唤醒和屏幕显示
    Display,
}

impl SysActionHandler {
    /// 返回是否修改了内部状态
    pub fn execute(&mut self, action: SysAction) -> Result<StatChanged> {
        match action {
            SysAction::SysShutdown => {
                let _ = system_shutdown::shutdown();
            }
            SysAction::SysReboot => {
                let _ = system_shutdown::reboot();
            }
            SysAction::SysHibernate => {
                let _ = system_shutdown::hibernate();
            }
            SysAction::SysSleep => {
                let _ = system_shutdown::sleep();
            }
            #[cfg(windows)]
            SysAction::TurnOffMonitors => {
                use crate::platform::monoff;
                monoff::turn_off_monitors()?;
            }
            SysAction::KeepAwake => {
                self.set_keep_awake(Some(KeepAwakeType::Awake))?;
                return Ok(StatChanged(true));
            }
            SysAction::KeepDisplay => {
                self.set_keep_awake(Some(KeepAwakeType::Display))?;
                return Ok(StatChanged(true));
            }
            SysAction::CancelAwake => {
                self.set_keep_awake(None)?;
                return Ok(StatChanged(true));
            }
        }
        Ok(StatChanged(false))
    }

    /// 返回值并不完全可靠，详见 [`Self::set_keep_awake`] 文档注释
    pub fn current_keep_awake_type(&self) -> Option<KeepAwakeType> {
        self.keep_awake.as_ref().map(|t| t.0)
    }

    /// 需要注意的是，返回成功并不代表行为会符合预期
    /// - 若传入非空，则仅代表操作系统成功接收了请求
    /// - 若传入空，则仅代表进行了 `Drop` ，而是静默失败的
    pub fn set_keep_awake(&mut self, t: Option<KeepAwakeType>) -> Result<()> {
        let Some(t) = t else {
            self.keep_awake = None;
            return Ok(());
        };

        if let Some((current_type, _)) = &self.keep_awake {
            if *current_type == t {
                return Ok(());
            } else {
                // 显示 take 触发 drop
                // 先 drop 后 create 才能保证逻辑正确
                // 反之若先 create 重置了线程状态，然后 drop 又清理了状态，就会有问题
                self.keep_awake.take();
            }
        }

        let instance = keepawake::Builder::default()
            .idle(true)
            .display(t == KeepAwakeType::Display)
            .create()?;

        self.keep_awake = Some((t, instance));
        Ok(())
    }
}

pub trait SysKeepAwakeHandler: Send + Sync + 'static {
    fn get_keep_awake_type(&self) -> Option<KeepAwakeType>;
}

impl SysKeepAwakeHandler for SysActionHandler {
    fn get_keep_awake_type(&self) -> Option<KeepAwakeType> {
        self.current_keep_awake_type()
    }
}
