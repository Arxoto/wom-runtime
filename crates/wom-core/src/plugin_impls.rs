use std::{path::PathBuf, str::FromStr};

use serde::Serialize;
use strum::{EnumIter, EnumString};

use crate::{
    launcher::{LauncherItem, LauncherItemType, LauncherRuntime},
    plugin_framework::{Plugin, PluginDescTrait, PluginError, PluginItem},
    sys_action::SysAction,
    sys_thread::SysThread,
};

#[derive(Debug, Clone, Serialize)]
pub enum PluginDesc {
    None,
    Str(String),
    Path(PathBuf),
}

impl From<String> for PluginDesc {
    fn from(value: String) -> Self {
        Self::Str(value)
    }
}

impl From<PathBuf> for PluginDesc {
    fn from(value: PathBuf) -> Self {
        Self::Path(value)
    }
}

impl PluginDescTrait for PluginDesc {}

// region: launcher

pub const PLUGIN_ID_LAUNCHER: &str = "launcher";

/// 基于 [`SysAction`] 增强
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
pub enum SysActionEx {
    SysShutdown,
    SysReboot,
    SysHibernate,
    SysSleep,
    SwitchAwake,
    #[cfg(windows)]
    TurnOffMonitors,
}

impl From<LauncherItem> for PluginItem<'static, PluginDesc> {
    fn from(value: LauncherItem) -> Self {
        let plugin_id = PLUGIN_ID_LAUNCHER;
        let inner_type = value.get_type().to_string();
        match value {
            LauncherItem::Sys {
                priority,
                keywords,
                name,
            } => Self {
                plugin_id,
                inner_type,
                priority,
                keywords,
                name,
                desc: PluginDesc::None,
            },
            LauncherItem::Web {
                priority,
                keywords,
                name,
                url,
            } => Self {
                plugin_id,
                inner_type,
                priority,
                keywords,
                name,
                desc: url.into(),
            },
            LauncherItem::Scan {
                priority,
                keywords,
                name,
                path,
            } => Self {
                plugin_id,
                inner_type,
                priority,
                keywords,
                name,
                desc: path.into(),
            },
            LauncherItem::Snip {
                priority,
                keywords,
                name,
                snippets,
            } => Self {
                plugin_id,
                inner_type,
                priority,
                keywords,
                name,
                desc: snippets.into(),
            },
        }
    }
}

pub struct LauncherPlugin {
    pub sys_thread: SysThread,
    pub launcher_runtime: LauncherRuntime,

    pub items: Vec<PluginItem<'static, PluginDesc>>,

    actions_sys_when_awake: Vec<&'static str>,
    actions_sys_not_awake: Vec<&'static str>,
    actions_web: Vec<&'static str>,
    actions_scan: Vec<&'static str>,
    actions_snip: Vec<&'static str>,
}

impl LauncherPlugin {
    fn new(
        sys_thread: SysThread,
        launcher_runtime: LauncherRuntime,
        items: Vec<PluginItem<'static, PluginDesc>>,
    ) -> Self {
        Self {
            sys_thread,
            launcher_runtime,
            items,
            actions_sys_when_awake: vec![SysAction::CancelAwake.into()],
            actions_sys_not_awake: vec![SysAction::KeepAwake.into(), SysAction::KeepDsiplay.into()],
            actions_web: vec![],
            actions_scan: vec![],
            actions_snip: vec![],
        }
    }

    fn actions_sys(&self, action: SysActionEx) -> &[&str] {
        match action {
            SysActionEx::SwitchAwake => {
                if self.sys_thread.current_keep_awake_type().is_none() {
                    &self.actions_sys_not_awake
                } else {
                    &self.actions_sys_when_awake
                }
            }
            _ => &[],
        }
    }

    fn execute_sys(sys_thread: &mut SysThread, item: SysActionEx, action: Option<&str>) {
        let action = match item {
            SysActionEx::SysShutdown => SysAction::SysShutdown,
            SysActionEx::SysReboot => SysAction::SysReboot,
            SysActionEx::SysHibernate => SysAction::SysHibernate,
            SysActionEx::SysSleep => SysAction::SysSleep,
            SysActionEx::SwitchAwake => {
                let Some(action) = action else {
                    return;
                };
                let Ok(action) = SysAction::from_str(action) else {
                    return;
                };
                action
            }
            SysActionEx::TurnOffMonitors => SysAction::TurnOffMonitors,
        };
        sys_thread.send_action(action);
    }
}

impl Plugin<'static, PluginDesc> for LauncherPlugin {
    fn get_plugin_id(&self) -> &str {
        PLUGIN_ID_LAUNCHER
    }

    fn get_items(&self) -> &[PluginItem<'static, PluginDesc>] {
        &self.items
    }

    fn get_actions(&self, inner_index: usize) -> &[&str] {
        let Some(item) = self.items.get(inner_index) else {
            return &[];
        };

        let t = LauncherItemType::from_str(&item.inner_type);
        let Ok(t) = t else {
            return &[];
        };
        match t {
            LauncherItemType::Sys => {
                let Ok(action) = SysActionEx::from_str(&item.name) else {
                    return &[];
                };
                self.actions_sys(action)
            }
            LauncherItemType::Web => &self.actions_web,
            LauncherItemType::Scan => &self.actions_scan,
            LauncherItemType::Snip => &self.actions_snip,
        }
    }

    fn execute(
        &mut self,
        inner_index: usize,
        action: Option<&str>,
        _params: &[impl AsRef<str>],
    ) -> Result<(), PluginError> {
        let Some(item) = self.items.get(inner_index) else {
            return Err(PluginError::ItemNotFound);
        };

        let t = LauncherItemType::from_str(&item.inner_type);
        let Ok(t) = t else {
            return Err(PluginError::InnerTypeInvalid {
                plugin_id: self.get_plugin_id().to_string(),
                inner_type: item.inner_type.clone(),
            });
        };

        match t {
            LauncherItemType::Sys => {
                let Ok(item) = SysActionEx::from_str(&item.name) else {
                    return Err(PluginError::Msg(format!("error sys_action: {}", item.name)));
                };
                Self::execute_sys(&mut self.sys_thread, item, action);
            }
            LauncherItemType::Web => todo!(),
            LauncherItemType::Scan => todo!(),
            LauncherItemType::Snip => todo!(),
        }

        Ok(())
    }
}

// endregion
