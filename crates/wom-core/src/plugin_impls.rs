use std::{collections::HashMap, str::FromStr};

use strum::{EnumIter, EnumString};

use crate::{
    launcher::{LauncherItem, LauncherItemType, LauncherRuntime},
    plugin_framework::{Plugin, PluginItemActions, PluginItemDisplay, PluginItemSearch},
    sys_action::SysAction,
    sys_thread::SysThread,
};

// region: launcher

/// 基于 [`SysAction`] 封装，仅用于显示，实际触发仍然直接使用 [`SysAction`]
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

    #[cfg(windows)]
    TurnOffMonitors,

    /// 集成 [`SysAction::KeepAwake`] 和 [`SysAction::KeepDsiplay`]
    KeepAwake,
}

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
pub enum ItemAction {
    Open,
    #[cfg(feature = "reveal")]
    Reveal,
    Copy,
}

impl<'a> From<&'a LauncherItem> for PluginItemSearch<'a> {
    fn from(value: &'a LauncherItem) -> Self {
        Self {
            keywords: value.get_keywords(),
            priority: value.get_priority(),
        }
    }
}

pub struct LauncherPlugin {
    pub id: usize,

    pub sys_thread: SysThread,
    pub launcher_runtime: LauncherRuntime,

    pub items: Vec<LauncherItem>,
}

impl LauncherPlugin {
    pub fn new(
        sys_thread: SysThread,
        launcher_runtime: LauncherRuntime,
        items: Vec<LauncherItem>,
    ) -> Self {
        Self {
            id: Default::default(),
            sys_thread,
            launcher_runtime,
            items,
        }
    }

    fn sys_desc_actions(&self, action: &str) -> (String, Vec<String>) {
        let action = SysActionEx::from_str(action);
        let Ok(action) = action else {
            return ("".to_owned(), Vec::new());
        };
        let action: SysAction = match action {
            SysActionEx::KeepAwake => {
                let stat = self.sys_thread.current_keep_awake_type();
                if let Some(stat) = stat {
                    let desc = format!("current: Keep {}", stat);
                    let actions = vec![SysAction::CancelAwake.to_string()];
                    return (desc, actions);
                } else {
                    let desc = "current: not Keep Awake".to_owned();
                    let actions = vec![
                        SysAction::KeepAwake.to_string(),
                        SysAction::KeepDisplay.to_string(),
                    ];
                    return (desc, actions);
                }
            }
            SysActionEx::SysShutdown => SysAction::SysShutdown,
            SysActionEx::SysReboot => SysAction::SysReboot,
            SysActionEx::SysHibernate => SysAction::SysHibernate,
            SysActionEx::SysSleep => SysAction::SysSleep,
            SysActionEx::TurnOffMonitors => SysAction::TurnOffMonitors,
        };

        ("".to_owned(), vec![action.to_string()])
    }

    fn gen_display(&self, item: &LauncherItem) -> PluginItemDisplay {
        let inner_type = item.get_type().to_string();
        let name = item.get_name().to_owned();
        let (desc, actions) = match item {
            LauncherItem::Sys { action, .. } => {
                let (desc, actions) = self.sys_desc_actions(action);
                (desc, PluginItemActions::Owned(actions))
            }
            LauncherItem::Web { url, .. } => (url.clone(), PluginItemActions::MetaData(self.id)),
            LauncherItem::Scan { path, .. } => (
                path.to_string_lossy().into_owned(),
                PluginItemActions::MetaData(self.id),
            ),
            LauncherItem::Snip { snippets, .. } => {
                (snippets.clone(), PluginItemActions::MetaData(self.id))
            }
        };

        PluginItemDisplay {
            inner_type,
            name,
            desc,
            actions,
        }
    }

    fn gen_meta_actions(&self) -> HashMap<String, Vec<String>> {
        HashMap::from([
            (
                LauncherItemType::Web.to_string(),
                vec![ItemAction::Open.to_string()],
            ),
            (
                LauncherItemType::Scan.to_string(),
                vec![
                    ItemAction::Open.to_string(),
                    #[cfg(feature = "reveal")]
                    ItemAction::Reveal.to_string(),
                    ItemAction::Copy.to_string(),
                ],
            ),
            (
                LauncherItemType::Snip.to_string(),
                vec![ItemAction::Copy.to_string()],
            ),
        ])
    }
}

impl Plugin for LauncherPlugin {
    fn set_plugin_id(&mut self, id: usize) {
        self.id = id
    }

    fn get_plugin_id(&self) -> usize {
        self.id
    }

    fn iter_len(&self) -> usize {
        self.items.len()
    }

    fn iter_get<'a>(&'a self, index: usize) -> Option<PluginItemSearch<'a>> {
        self.items.get(index).map(From::from)
    }

    fn get_display(&self, index: usize) -> Option<PluginItemDisplay> {
        self.items.get(index).map(|item| self.gen_display(item))
    }

    fn gen_meta_actions(&self) -> HashMap<String, Vec<String>> {
        self.gen_meta_actions()
    }
}

// endregion
