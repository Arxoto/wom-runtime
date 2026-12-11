use std::{path::PathBuf, str::FromStr};

use serde::Serialize;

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
/// 对 [`SysAction::KeepAwake`] 系列的特殊实现
pub const SYS_ACTION_SWITCH_AWAKE: &str = "SwitchAwake";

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

    pub actions_sys_when_awake: Vec<String>,
    pub actions_sys_not_awake: Vec<String>,
    pub actions_web: Vec<String>,
    pub actions_scan: Vec<String>,
    pub actions_snip: Vec<String>,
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
            actions_sys_when_awake: vec![SysAction::CancelAwake.to_string()],
            actions_sys_not_awake: vec![
                SysAction::KeepAwake.to_string(),
                SysAction::KeepDsiplay.to_string(),
            ],
            actions_web: vec![],
            actions_scan: vec![],
            actions_snip: vec![],
        }
    }

    pub fn create_item_switch_awake(
        priority: i16,
        keywords: Vec<String>,
    ) -> PluginItem<'static, PluginDesc> {
        PluginItem {
            plugin_id: PLUGIN_ID_LAUNCHER,
            inner_type: SYS_ACTION_SWITCH_AWAKE.to_owned(),
            priority,
            keywords,
            name: SYS_ACTION_SWITCH_AWAKE.to_owned(),
            desc: PluginDesc::None,
        }
    }

    fn get_actions_by_type(&self, t: LauncherItemType) -> &[String] {
        match t {
            LauncherItemType::Sys => &[],
            LauncherItemType::Web => &self.actions_web,
            LauncherItemType::Scan => &self.actions_scan,
            LauncherItemType::Snip => &self.actions_snip,
        }
    }

    fn get_actions_special(&self, t: &str) -> Option<&[String]> {
        if t == SYS_ACTION_SWITCH_AWAKE {
            let current_type = self.sys_thread.current_keep_awake_type();
            if current_type.is_none() {
                Some(&self.actions_sys_not_awake)
            } else {
                Some(&self.actions_sys_when_awake)
            }
        } else {
            None
        }
    }

    fn execute_special(
        sys_thread: &mut SysThread,
        t: &str,
        action: Option<&str>,
    ) -> Option<Result<(), String>> {
        if t == SYS_ACTION_SWITCH_AWAKE {
            let Some(action) = action else {
                return Some(Err("need a switch_awake action input".to_string()));
            };
            let action = SysAction::from_str(action);
            let Ok(action) = action else {
                return Some(Err("need a switch_awake action input".to_string()));
            };
            let r = match action {
                SysAction::KeepAwake | SysAction::KeepDsiplay => {
                    if sys_thread.current_keep_awake_type().is_none() {
                        sys_thread.send_action(action);
                        Ok(())
                    } else {
                        Err("already keep_awake or keep_display".to_string())
                    }
                }
                SysAction::CancelAwake => {
                    if sys_thread.current_keep_awake_type().is_some() {
                        sys_thread.send_action(action);
                        Ok(())
                    } else {
                        Err("already cancel_awake".to_string())
                    }
                }
                _ => Err("need a switch_awake action input".to_string()),
            };
            Some(r)
        } else {
            None
        }
    }

    fn execute_sys(sys_thread: &mut SysThread, action: SysAction) {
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

    fn get_actions(&self, inner_index: usize) -> &[String] {
        let Some(item) = self.items.get(inner_index) else {
            return &[];
        };

        let t = &item.inner_type;
        let actions = self.get_actions_special(t);
        if let Some(actions) = actions {
            return actions;
        }

        let t = LauncherItemType::from_str(t);
        if let Ok(t) = t {
            self.get_actions_by_type(t)
        } else {
            return &[];
        }
    }

    fn execute(
        &mut self,
        inner_index: usize,
        action: Option<&str>,
        params: &[impl AsRef<str>],
    ) -> Result<(), Box<dyn std::error::Error>> {
        let Some(item) = self.items.get(inner_index) else {
            return Err(PluginError::ItemNotFound.into());
        };

        let t = &item.inner_type;
        let r = Self::execute_special(&mut self.sys_thread, &t, action);
        if let Some(r) = r {
            r.map_err(|s| PluginError::Err(s))?;
            return Ok(());
        }

        let t = LauncherItemType::from_str(t);
        let Ok(t) = t else {
            return Err(PluginError::InnerTypeInvalid {
                plugin_id: self.get_plugin_id().to_string(),
                inner_type: item.inner_type.clone(),
            }
            .into());
        };

        match t {
            LauncherItemType::Sys => {
                let action = &item.name;
                let Ok(action) = SysAction::from_str(action) else {
                    return Err(PluginError::Err("not a sys_action".to_string()).into());
                };
                Self::execute_sys(&mut self.sys_thread, action)
            }
            LauncherItemType::Web => todo!(),
            LauncherItemType::Scan => todo!(),
            LauncherItemType::Snip => todo!(),
        }

        Ok(())
    }
}

// endregion
