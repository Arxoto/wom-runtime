use std::str::FromStr;

use strum::{EnumIter, EnumString, IntoEnumIterator};

use crate::{
    launcher::{LauncherItem, LauncherItemType, LauncherRuntime},
    plugin_framework::{
        Plugin, PluginItemActions, PluginItemDisplayDraft, PluginItemInnerType, PluginItemMetadata,
        PluginItemSearch,
    },
    sys_action::{SysAction, SysKeepAwakeHandler},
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

pub struct LauncherPlugin<SysHandler: SysKeepAwakeHandler> {
    pub sys_handler: SysHandler,
    pub launcher_runtime: LauncherRuntime,

    pub items: Vec<LauncherItem>,
}

impl<SysHandler: SysKeepAwakeHandler> LauncherPlugin<SysHandler> {
    pub fn new(
        sys_handler: SysHandler,
        launcher_runtime: LauncherRuntime,
        items: Vec<LauncherItem>,
    ) -> Self {
        Self {
            sys_handler,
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
                let stat = self.sys_handler.get_keep_awake_type();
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

    fn gen_display(&self, inner_id: usize, item: &LauncherItem) -> PluginItemDisplayDraft {
        let inner_type_id = item.get_type().as_index();

        let inner_type = PluginItemInnerType::Metadata(inner_type_id);
        let name = item.get_name().to_owned();
        let (desc, actions) = match item {
            LauncherItem::Sys { action, .. } => {
                let (desc, actions) = self.sys_desc_actions(action);
                (desc, PluginItemActions::Owned(actions))
            }
            LauncherItem::Web { url, .. } => {
                (url.clone(), PluginItemActions::Metadata(inner_type_id))
            }
            LauncherItem::Scan { path, .. } => {
                let path = path.to_string_lossy().into_owned();
                (path, PluginItemActions::Metadata(inner_type_id))
            }
            LauncherItem::Snip { snippets, .. } => {
                (snippets.clone(), PluginItemActions::Metadata(inner_type_id))
            }
        };

        PluginItemDisplayDraft {
            inner_id,
            inner_type,
            name,
            desc,
            actions,
        }
    }
}

impl<SysHandler: SysKeepAwakeHandler> Plugin for LauncherPlugin<SysHandler> {
    fn iter_len(&self) -> usize {
        self.items.len()
    }

    fn iter_get<'a>(&'a self, index: usize) -> Option<PluginItemSearch<'a>> {
        self.items.get(index).map(From::from)
    }

    fn get_display(&self, index: usize) -> Option<PluginItemDisplayDraft> {
        self.items
            .get(index)
            .map(move |item| self.gen_display(index, item))
    }

    fn gen_metadata(&self) -> Vec<PluginItemMetadata> {
        LauncherItemType::iter()
            .map(|item_type| {
                let inner_type = item_type.to_string();
                let actions = match item_type {
                    LauncherItemType::Sys => vec![],
                    LauncherItemType::Web => vec![ItemAction::Open.to_string()],
                    LauncherItemType::Scan => vec![
                        ItemAction::Open.to_string(),
                        #[cfg(feature = "reveal")]
                        ItemAction::Reveal.to_string(),
                        ItemAction::Copy.to_string(),
                    ],
                    LauncherItemType::Snip => vec![ItemAction::Copy.to_string()],
                };
                PluginItemMetadata(inner_type, actions)
            })
            .collect()
    }
}

// endregion
