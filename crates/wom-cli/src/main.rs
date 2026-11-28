use std::{
    fs::{self, File},
    io::{self, BufRead, BufReader, Write},
    path::{Path, PathBuf},
};

use anyhow::{Ok, Result};
use serde::{Deserialize, Serialize};
use thiserror::Error;
use wom_core::{
    launcher::{LauncherItem, LauncherRuntime},
    runner_helper,
};

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
struct Config {
    #[serde(default)]
    launcher_manifest: String,
    field_split_tag: Option<String>,
}

fn config_dir() -> Result<PathBuf> {
    let home_dir = dirs::home_dir().ok_or(CliError::HomeNotFound)?;
    let config_dir = home_dir.join(".wom");
    if !config_dir.exists() {
        fs::create_dir_all(config_dir.clone())?;
    }
    Ok(config_dir)
}

fn load_config() -> Result<Config> {
    let config_file = config_dir()?.join("config.json");
    if config_file.exists() {
        let file = File::open(config_file)?;
        let config: Config = serde_json::from_reader(file)?;
        Ok(config)
    } else {
        let file = File::create(config_file)?;
        let config = Config::default();
        serde_json::to_writer_pretty(file, &config)?;
        Ok(config)
    }
}

fn default_launcher_manifest_path() -> Result<PathBuf> {
    Ok(config_dir()?.join("launcher-manifest.txt"))
}

impl Config {
    fn get_launcher_manifest_path(&self) -> Result<PathBuf> {
        if self.launcher_manifest.is_empty() {
            default_launcher_manifest_path()
        } else {
            Ok(PathBuf::from(self.launcher_manifest.clone()))
        }
    }

    fn gen_runtime(&self) -> LauncherRuntime {
        LauncherRuntime {
            field_split_tag: self.field_split_tag.clone(),
        }
    }
}

fn load_launcher_items(
    path: impl AsRef<Path>,
    launcher_runtime: &mut LauncherRuntime,
) -> Result<Vec<LauncherItem>> {
    let mut items: Vec<LauncherItem> = Vec::new();

    let path = path.as_ref();
    if !path.exists() {
        let mut file = File::create(path)?;
        file.write_all(runner_helper::recommend_launcher_manifest().as_bytes())?;
        launcher_runtime.field_split_tag = None;
    }

    // let conetnt = fs::read_to_string(path)?;
    let file = File::open(path)?;

    let reader = BufReader::new(file);
    for line in reader.lines() {
        let line = line?;

        let parsed = launcher_runtime.parse_line(&line)?;

        match parsed {
            wom_core::launcher::LauncherParsed::None => {}
            wom_core::launcher::LauncherParsed::One(launcher_item) => items.push(launcher_item),
            wom_core::launcher::LauncherParsed::Vec(launcher_items) => items.extend(launcher_items),
        }
    }

    items.sort_by_key(|item| item.get_priority());
    Ok(items)
}

struct CliEngine {
    items: Vec<LauncherItem>,
}

impl CliEngine {
    fn new(
        launcher_manifest_path: impl AsRef<Path>,
        mut launcher_runtime: LauncherRuntime,
    ) -> Result<Self> {
        let items = load_launcher_items(launcher_manifest_path, &mut launcher_runtime)?;
        Ok(CliEngine { items })
    }

    fn before_each_round() -> &'static str {
        r#"
        "#
    }

    fn run_cmd(&self, cmd_line: &str) -> Result<()> {
        println!("run: {}", cmd_line);
        Ok(())
    }
}

#[derive(Debug, Error)]
enum CliError {
    #[error("home dir not found")]
    HomeNotFound,
}

fn main() -> Result<()> {
    let config = load_config()?;
    let launcher_manifest_path = config.get_launcher_manifest_path()?;
    let launcher_runtime = config.gen_runtime();
    let cli_engine = CliEngine::new(launcher_manifest_path, launcher_runtime)?;

    println!("hello!");

    ctrlc::set_handler(|| {
        println!("\nquit!");
        std::process::exit(130);
    })?;

    let mut reader = io::stdin().lock();
    let mut input = String::new();

    // repl-cli
    loop {
        println!("{}", CliEngine::before_each_round());
        print!("input > ");
        io::stdout().flush()?;

        input.clear();
        match reader.read_line(&mut input)? {
            0 => {
                // EOF：Unix 下 Ctrl+D
                println!("\nbye!");
                return Ok(());
            }
            _ => {
                let command = input.trim();
                if command.is_empty() {
                    continue;
                }
                cli_engine.run_cmd(command)?;
            }
        }
    }
}
