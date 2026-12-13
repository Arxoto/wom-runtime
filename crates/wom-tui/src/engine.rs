use std::path::PathBuf;

use color_eyre::eyre::{Ok, Result};
use serde::{Deserialize, Serialize};
use wom_core::{
    launcher::LauncherRuntime,
    plugin_impls::{LauncherPlugin, SysActionEx},
    runner_helper::{
        create_recommend_launcher_manifest_file, load_config_with_default, parse_launcher_manifest,
        wom_config_json_path, wom_launcher_manifest_path,
    },
    sys_thread::SysThread,
};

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
}

impl TuiKernel {
    pub fn new(launcher_runtime: LauncherRuntime, path: PathBuf) -> Result<Self> {
        let sys_thread = SysThread::spawn()?;
        let items = parse_launcher_manifest(&launcher_runtime, path)?;

        let launcher_plugin = LauncherPlugin::new(sys_thread, launcher_runtime, items);

        Ok(Self { launcher_plugin })
    }
}
