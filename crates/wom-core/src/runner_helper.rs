//! 库选择
//!
//! - percent_encoding - url 库的底层依赖，由 Servo 项目组维护

use std::{
    fs::{self, File},
    io::{self, BufRead, BufReader, Write},
    path::{Path, PathBuf},
};

use percent_encoding::{NON_ALPHANUMERIC, percent_decode_str, utf8_percent_encode};
use serde::{Deserialize, Serialize};
use strum::IntoEnumIterator;
use thiserror::Error;

use crate::{
    launcher::{
        self, LauncherItem, LauncherItemType, LauncherParseError, LauncherParsed, LauncherRuntime,
    },
    scan::{BaseDir, FileType},
    sys_action::SysAction,
};

/// 返回本项目的版本号（作为依赖时返回依赖包的版本）
#[inline]
pub const fn get_version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

#[derive(Debug, Error)]
pub enum WomConfigError {
    #[error("home dir not found")]
    HomeNotFound,
    #[error("io error, {0}")]
    Io(#[from] io::Error),
    #[error("json error, {0}")]
    Json(#[from] serde_json::Error),
}

pub fn wom_config_dir() -> Result<PathBuf, WomConfigError> {
    let home_dir = dirs::home_dir().ok_or(WomConfigError::HomeNotFound)?;
    let config_dir = home_dir.join(".wom");
    if !config_dir.exists() {
        fs::create_dir_all(config_dir.clone())?;
    }
    Ok(config_dir)
}

pub fn wom_config_json_path(prefix: &str) -> Result<PathBuf, WomConfigError> {
    let dir = wom_config_dir()?;
    let file_name = format!("{}.config.json", prefix);
    Ok(dir.join(file_name))
}

pub fn load_config_with_default<T>(config_file: impl AsRef<Path>) -> Result<T, WomConfigError>
where
    T: Default + for<'a> Deserialize<'a> + Serialize,
{
    if config_file.as_ref().exists() {
        let file = File::open(config_file)?;
        let config: T = serde_json::from_reader(file)?;
        Ok(config)
    } else {
        let file = File::create(config_file)?;
        let config = T::default();
        serde_json::to_writer_pretty(file, &config)?;
        Ok(config)
    }
}

pub fn overwrite_config_file<T>(file: impl AsRef<Path>, data: T) -> Result<(), WomConfigError>
where
    T: Serialize,
{
    let file = File::create(file)?;
    serde_json::to_writer_pretty(file, &data)?;
    Ok(())
}

pub fn wom_launcher_manifest_path(prefix: &str) -> Result<PathBuf, WomConfigError> {
    let dir = wom_config_dir()?;
    let file_name = format!("{}.launcher-manifest.txt", prefix);
    Ok(dir.join(file_name))
}

/// 会重置 [`LauncherRuntime::init`]
pub fn create_recommend_launcher_manifest_file<T>(
    launcher_runtime: &mut LauncherRuntime,
    file_path: impl AsRef<Path>,
) -> Result<(), WomConfigError>
where
    T: IntoEnumIterator + ToString,
{
    launcher_runtime.init();
    let mut context = String::new();

    for ele in T::iter() {
        let sys_name = ele.to_string();
        let line = launcher_runtime.gen_sys_line_simple(sys_name);
        context.push_str(&line);
        context.push('\n');
    }
    context.push('\n');
    context.push_str(recommend_launcher_manifest());

    // 覆盖写或新建
    File::create(file_path)?.write_all(context.as_bytes())?;
    Ok(())
}

const GLOBAL_HOTKEY_AHK_SCRIPT: &str = include_str!("../global_hotkey.ahk");
const GLOBAL_HOTKEY_AHK_TARGET_NAME: &str = "wom";

pub fn get_global_hotkey_ahk(replace_target_nam: &str) -> String {
    GLOBAL_HOTKEY_AHK_SCRIPT.replacen(GLOBAL_HOTKEY_AHK_TARGET_NAME, replace_target_nam, 1)
}

pub fn recommend_launcher_manifest() -> &'static str {
    include_str!("../recommend-launcher-manifest.txt")
}

pub fn parse_launcher_manifest(
    launcher_runtime: &LauncherRuntime,
    file_path: impl AsRef<Path>,
) -> Result<Vec<LauncherItem>, LauncherParseError> {
    // let conetnt = fs::read_to_string(file_path)?;
    let file = File::open(file_path)?;
    let reader = BufReader::new(file);

    let mut items: Vec<LauncherItem> = Vec::new();
    for line in reader.lines() {
        let line = line?;

        let parsed = launcher_runtime.parse_line(&line)?;

        match parsed {
            LauncherParsed::None => {}
            LauncherParsed::One(launcher_item) => items.push(launcher_item),
            LauncherParsed::Vec(launcher_items) => items.extend(launcher_items),
        }
    }

    Ok(items)
}

/// 提示用户有哪些枚举类型
#[derive(Debug)]
pub struct ListTypes {
    pub launcher_item_types: Vec<String>,
    pub base_dir_types: Vec<String>,
    pub file_types: Vec<String>,
    pub sys_action_types: Vec<String>,
}

impl ListTypes {
    fn collect_list<T: Into<&'static str>>(ii: impl Iterator<Item = T>) -> Vec<String> {
        ii.map(|s| s.into().to_string()).collect()
    }
}

pub fn help_list_types() -> ListTypes {
    ListTypes {
        launcher_item_types: ListTypes::collect_list(LauncherItemType::iter()),
        base_dir_types: ListTypes::collect_list(BaseDir::iter()),
        file_types: ListTypes::collect_list(FileType::iter()),
        sys_action_types: ListTypes::collect_list(SysAction::iter()),
    }
}

/// 百分比编码（ URL 编码）
pub fn encode_percent(input: &str) -> String {
    utf8_percent_encode(input, NON_ALPHANUMERIC).to_string()
}

/// 百分比编码（ URL 编码）的解码
pub fn decode_percent(input: &str) -> Result<String, std::str::Utf8Error> {
    percent_decode_str(input)
        .decode_utf8()
        .map(|s| s.to_string())
}

pub fn replace_params(tag: &str, content: String, params: &[impl AsRef<str>]) -> String {
    launcher::replace_params(tag, content, params)
}

/// return: (search_key, param_list)
pub fn parse_search_input(s: &str) -> (&str, Vec<&str>) {
    let no_key = s.starts_with(char::is_whitespace);
    let mut iter = s.split_whitespace();
    if no_key {
        ("", iter.collect())
    } else {
        (iter.next().unwrap_or(""), iter.collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_search() {
        let (k, p) = parse_search_input("");
        assert_eq!(k, "");
        assert_eq!(p, Vec::<&str>::new());
        let (k, p) = parse_search_input(" ");
        assert_eq!(k, "");
        assert_eq!(p, Vec::<&str>::new());
        let (k, p) = parse_search_input(" a");
        assert_eq!(k, "");
        assert_eq!(p, vec!["a"]);
        let (k, p) = parse_search_input("a ");
        assert_eq!(k, "a");
        assert_eq!(p, Vec::<&str>::new());
        let (k, p) = parse_search_input("a b");
        assert_eq!(k, "a");
        assert_eq!(p, vec!["b"]);
    }

    #[test]
    fn test_global_hotkey_ahk() {
        let finded: Vec<_> = GLOBAL_HOTKEY_AHK_SCRIPT
            .match_indices(GLOBAL_HOTKEY_AHK_TARGET_NAME)
            .collect();
        // 必须存在切只存在一次，这样允许替换
        assert_eq!(finded.len(), 1);
    }
}
