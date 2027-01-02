use std::{path::PathBuf, str::FromStr};

use color_eyre::eyre::Result;
use serde::{Deserialize, Serialize};
use thiserror::Error;
use wom_core::{
    launcher::{LauncherItem, LauncherRuntime},
    plugin_framework::{
        Plugin, PluginItemDisplayFinal, PluginItemId, PluginItemMetadata, search_sorted,
    },
    plugin_impls::{ItemAction, LauncherPlugin, SysActionEx},
    runner_helper::{
        create_recommend_launcher_manifest_file, get_version, load_config_with_default,
        overwrite_config_file, parse_launcher_manifest, wom_config_json_path,
        wom_launcher_manifest_path,
    },
    search::SearchResultMerged,
    sys_action::{StatChanged, SysAction},
    sys_thread::{SysHandle, SysThread},
};
use wom_runner_clipboard::Clipboard;
use wom_runner_open::open_that;
use wom_runner_reveal::reveal_item;

const PREFIX_TAG: &str = "tui";

/// [`Default`] 和 serde 的默认值应该保持一致：
/// - 首次使用， [`load_config_with_default`] 使用 [`Default`] 生成默认配置
/// - 升级新版， serde 反序列化时根据 `#[serde(default = "")]` 宏生成缺省值
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub struct Config {
    /// 允许缺省，只有这个字段的反序列化默认值与 [`Default`] 默认值不同
    #[serde(default)]
    version: String,
    #[serde(default)]
    pub launcher_manifest: String,

    field_split_tag: Option<String>,
    param_placeholder_tag: Option<String>,

    #[serde(default = "default_auto_unfocus_replace_mode")]
    pub auto_unfocus_replace_mode: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            version: get_version().to_owned(),
            launcher_manifest: Default::default(),
            field_split_tag: Default::default(),
            param_placeholder_tag: Default::default(),
            auto_unfocus_replace_mode: default_auto_unfocus_replace_mode(),
        }
    }
}

#[inline]
pub const fn default_auto_unfocus_replace_mode() -> bool {
    true
}

impl Config {
    fn get_launcher_manifest_path(&self) -> Result<PathBuf> {
        if self.launcher_manifest.is_empty() {
            Ok(wom_launcher_manifest_path(PREFIX_TAG)?)
        } else {
            Ok(PathBuf::from(self.launcher_manifest.clone()))
        }
    }

    fn gen_runtime(&self) -> LauncherRuntime {
        LauncherRuntime {
            field_split_tag: self.field_split_tag.clone(),
            param_placeholder_tag: self.param_placeholder_tag.clone(),
        }
    }
}

pub fn load_config() -> Result<Config> {
    let config_file = wom_config_json_path(PREFIX_TAG)?;
    println!("use config_file: {}", config_file.to_string_lossy());
    let mut config: Config = load_config_with_default(&config_file)?;
    if config.version != get_version() {
        // 版本升级时自动填充新配置的默认值
        config.version = get_version().to_owned();
        overwrite_config_file(&config_file, &config)?;
    }
    Ok(config)
}

pub fn gen_tui_kernel(config: &Config) -> Result<TuiKernel> {
    let mut launcher_runtime = config.gen_runtime();
    let manifest_path = config.get_launcher_manifest_path()?;
    println!("use launcher-manifest: {}", manifest_path.to_string_lossy());
    if !manifest_path.exists() {
        create_recommend_launcher_manifest_file::<SysActionEx>(
            &mut launcher_runtime,
            &manifest_path,
        )?;
    }
    TuiKernel::new(launcher_runtime, manifest_path)
}

pub struct TuiKernel {
    sys_thread: SysThread,
    launcher_plugin: LauncherPlugin<SysHandle>,
    // plugin_list: Vec<Box<dyn Plugin>>,
    /// tui 是单线程的，因此能够自动释放，无需手动调用 cleanup
    clipboard: Clipboard,
}

impl TuiKernel {
    pub fn new(launcher_runtime: LauncherRuntime, path: PathBuf) -> Result<Self> {
        let (sys_thread, sys_handle) = SysThread::spawn()?;
        let items = parse_launcher_manifest(&launcher_runtime, path)?;

        let launcher_plugin = LauncherPlugin::new(sys_handle, launcher_runtime, items);

        // let mut plugin_list = Vec::new();
        // plugin_list.push(Box::new(launcher_plugin) as Box<dyn Plugin>);

        Ok(Self {
            sys_thread,
            launcher_plugin,
            // plugin_list,
            clipboard: Clipboard::default(),
        })
    }

    pub fn cleanup(self) {
        drop(self.launcher_plugin);
        let _ = self.sys_thread.join();
        self.clipboard.cleanup();
    }

    pub fn gen_metadata(&self) -> Vec<Vec<PluginItemMetadata>> {
        vec![self.launcher_plugin.gen_metadata()]
    }

    pub fn search(&self, k_input: &str) -> SearchResultMerged<PluginItemId> {
        let binding = [&self.launcher_plugin as &dyn Plugin];
        let iter = binding.iter().copied();

        // let iter = self.plugin_list.iter().map(|p| p.as_ref());

        let res = search_sorted(k_input, iter.enumerate());
        res.merge()
    }

    pub fn get_item_display(&self, id: PluginItemId) -> Option<PluginItemDisplayFinal> {
        let PluginItemId {
            plugin_id,
            inner_id,
        } = id;

        // 只有一个，否则应该维护一个 plugin_id -> Box<dyn Plugin> 的映射（数组）
        assert_eq!(plugin_id, 0);

        self.launcher_plugin
            .get_display(inner_id)
            .map(|item| PluginItemDisplayFinal::of(plugin_id, item))
    }

    pub fn get_item(&self, id: PluginItemId) -> Option<&LauncherItem> {
        let PluginItemId {
            plugin_id,
            inner_id,
        } = id;

        // 只有一个，否则应该维护一个 plugin_id -> Box<dyn Plugin> 的映射（数组）
        assert_eq!(plugin_id, 0);
        self.launcher_plugin.items.get(inner_id)
    }

    /// 返回是否应该刷新状态
    pub fn execute(
        &mut self,
        id: PluginItemId,
        action: &str,
        params: &[impl AsRef<str>],
    ) -> Result<StatChanged> {
        let item = self.get_item(id).ok_or(TuiError::ItemNotFound)?;
        let wrapper = match item {
            LauncherItem::Sys { .. } => {
                let action = SysAction::from_str(action)?;
                let reply = self.launcher_plugin.sys_handler.send_action_reply(action);
                if let Some(reply) = reply {
                    let sys_stat_changed = reply.recv()??;
                    return Ok(sys_stat_changed);
                } else {
                    return Err(TuiError::SysThreadSendFailed.into());
                }
            }
            LauncherItem::Web { url, .. } => Wrapper::Str(url),
            LauncherItem::Scan { path, .. } => Wrapper::Path(path),
            LauncherItem::Snip { snippets, .. } => Wrapper::Str(snippets),
        };

        let action = ItemAction::from_str(action)?;

        match (action, wrapper) {
            (ItemAction::Open, Wrapper::Str(s)) => {
                let s = self
                    .launcher_plugin
                    .launcher_runtime
                    .replace_params(s.to_string(), params);
                open_that(s)?
            }
            (ItemAction::Reveal, Wrapper::Str(s)) => reveal_item(s)?,
            (ItemAction::Copy, Wrapper::Str(s)) => {
                let s = self
                    .launcher_plugin
                    .launcher_runtime
                    .replace_params(s.to_string(), params);
                self.clipboard.write_text(&s)?
            }
            (ItemAction::Open, Wrapper::Path(path)) => open_that(path)?,
            (ItemAction::Reveal, Wrapper::Path(path)) => reveal_item(path)?,
            (ItemAction::Copy, Wrapper::Path(path)) => {
                self.clipboard.write_text(&path.to_string_lossy())?
            }
        }

        Ok(StatChanged(false))
    }
}

enum Wrapper<'a> {
    Str(&'a String),
    Path(&'a PathBuf),
}

#[derive(Debug, Error)]
pub enum TuiError {
    #[error("item not found")]
    ItemNotFound,
    #[error("sys_thread send failed")]
    SysThreadSendFailed,
}
