//! 库选择
//!
//! - percent_encoding - url 库的底层依赖，由 Servo 项目组维护

use percent_encoding::{NON_ALPHANUMERIC, percent_decode_str, utf8_percent_encode};
use strum::IntoEnumIterator;

use crate::{
    launcher::{self, LauncherItemType},
    scan::{BaseDir, FileType},
    sys_action::SysAction,
};

pub fn recommend_launcher_manifest() -> &'static str {
    include_str!("../recommend-launcher-manifest.txt")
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
}
