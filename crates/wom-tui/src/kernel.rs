use std::{collections::HashMap, path::PathBuf, str::FromStr};

use color_eyre::eyre::Result;
use serde::{Deserialize, Serialize};
use wom_core::{
    launcher::{LauncherItem, LauncherRuntime},
    plugin_framework::{Plugin, PluginItemDisplay, PluginItemId, search_sorted},
    plugin_impls::{ItemAction, LauncherPlugin, SysActionEx},
    runner_helper::{
        create_recommend_launcher_manifest_file, load_config_with_default, parse_launcher_manifest,
        wom_config_json_path, wom_launcher_manifest_path,
    },
    search::SearchResultMerged,
    sys_action::SysAction,
    sys_thread::SysThread,
};
use wom_runner_clipboard::Clipboard;
use wom_runner_open::open_that;
use wom_runner_reveal::reveal_item;

const PREFIX_TAG: &str = "tui";

#[derive(Debug, Default, Clone, PartialEq, Eq, Deserialize, Serialize)]
struct Config {
    #[serde(default)]
    launcher_manifest: String,

    field_split_tag: Option<String>,
    param_placeholder_tag: Option<String>,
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

pub fn load_config() -> Result<(LauncherRuntime, PathBuf)> {
    let config_file = wom_config_json_path(PREFIX_TAG)?;
    println!("use config_file: {}", config_file.to_string_lossy());
    let config: Config = load_config_with_default(config_file)?;

    let mut launcher_runtime = config.gen_runtime();
    let manifest_path = config.get_launcher_manifest_path()?;
    println!("use launcher-manifest: {}", manifest_path.to_string_lossy());
    if !manifest_path.exists() {
        create_recommend_launcher_manifest_file::<SysActionEx>(
            &mut launcher_runtime,
            &manifest_path,
        )?;
    }

    Ok((launcher_runtime, manifest_path))
}

pub struct TuiKernel {
    launcher_plugin: LauncherPlugin,
    // plugin_list: Vec<Box<dyn Plugin>>,
    /// tui 是单线程的，因此能够自动释放，无需手动调用 cleanup
    clipboard: Clipboard,
}

impl TuiKernel {
    pub fn new(launcher_runtime: LauncherRuntime, path: PathBuf) -> Result<Self> {
        let sys_thread = SysThread::spawn()?;
        let items = parse_launcher_manifest(&launcher_runtime, path)?;

        let mut launcher_plugin = LauncherPlugin::new(sys_thread, launcher_runtime, items);
        launcher_plugin.set_plugin_id(0);

        // let mut plugin_list = Vec::new();
        // plugin_list.push(Box::new(launcher_plugin) as Box<dyn Plugin>);

        Ok(Self {
            launcher_plugin,
            // plugin_list,
            clipboard: Clipboard::default(),
        })
    }

    pub fn gen_action_metadata(&self) -> HashMap<usize, HashMap<String, Vec<String>>> {
        HashMap::from([(0, self.launcher_plugin.gen_meta_actions())])
    }

    pub fn search(&self, k_input: &str) -> SearchResultMerged<PluginItemId> {
        let binding = [&self.launcher_plugin as &dyn Plugin];
        let iter = binding.iter().copied();

        // let iter = self.plugin_list.iter().map(|p| p.as_ref());

        let res = search_sorted(k_input, iter);
        res.merge()
    }

    pub fn get_display_list(&self, id: PluginItemId) -> Option<PluginItemDisplay> {
        let PluginItemId {
            plugin_id,
            inner_index,
        } = id;

        // 只有一个，否则应该维护一个 plugin_id -> Box<dyn Plugin> 的映射（数组）
        assert_eq!(plugin_id, 0);

        self.launcher_plugin.get_display(inner_index)
    }

    pub fn get_item(&self, id: PluginItemId) -> Option<&LauncherItem> {
        let PluginItemId {
            plugin_id,
            inner_index,
        } = id;

        // 只有一个，否则应该维护一个 plugin_id -> Box<dyn Plugin> 的映射（数组）
        assert_eq!(plugin_id, 0);
        self.launcher_plugin.items.get(inner_index)
    }

    pub fn execute(&mut self, id: PluginItemId, action: &str) -> String {
        let Some(item) = self.get_item(id) else {
            return "the item not found".to_owned();
        };
        let wrapper = match item {
            LauncherItem::Sys { action, .. } => {
                let action = SysAction::from_str(action);
                match action {
                    Ok(action) => {
                        let (send_suc, rx) =
                            self.launcher_plugin.sys_thread.send_with_channel(action);
                        if !send_suc {
                            return "sys_thread send failed".to_owned();
                        } else {
                            let recv = rx.recv();
                            match recv {
                                Ok(Ok(())) => return "".to_string(),
                                Ok(Err(e)) => return e.to_string(),
                                Err(e) => return e.to_string(),
                            }
                        }
                    }
                    Err(e) => return e.to_string(),
                }
            }
            LauncherItem::Web { url, .. } => Wrapper::Str(url),
            LauncherItem::Scan { path, .. } => Wrapper::Path(path),
            LauncherItem::Snip { snippets, .. } => Wrapper::Str(snippets),
        };

        let action = ItemAction::from_str(action);
        let action = match action {
            Ok(action) => action,
            Err(e) => {
                return e.to_string();
            }
        };

        match (action, wrapper) {
            (ItemAction::Open, Wrapper::Str(s)) => open_that(s)
                .map(|_| "".to_owned())
                .unwrap_or_else(|e| e.to_string()),
            (ItemAction::Reveal, Wrapper::Str(s)) => reveal_item(s)
                .map(|_| "".to_owned())
                .unwrap_or_else(|e| e.to_string()),
            (ItemAction::Copy, Wrapper::Str(s)) => self
                .clipboard
                .write_text(s)
                .map(|_| "".to_owned())
                .unwrap_or_else(|e| e.to_string()),
            (ItemAction::Open, Wrapper::Path(path)) => open_that(path)
                .map(|_| "".to_owned())
                .unwrap_or_else(|e| e.to_string()),
            (ItemAction::Reveal, Wrapper::Path(path)) => reveal_item(path)
                .map(|_| "".to_owned())
                .unwrap_or_else(|e| e.to_string()),
            (ItemAction::Copy, Wrapper::Path(path)) => self
                .clipboard
                .write_text(&path.to_string_lossy())
                .map(|_| "".to_owned())
                .unwrap_or_else(|e| e.to_string()),
        }
    }
}

enum Wrapper<'a> {
    Str(&'a String),
    Path(&'a PathBuf),
}
