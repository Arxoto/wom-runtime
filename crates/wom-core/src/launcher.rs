use std::{io, path::PathBuf, str::FromStr};

use strum::{EnumIter, EnumString};
use thiserror::Error;

use crate::{
    scan::{self, LauncherScanConfig, ScanParseError, ScannedEntry},
    search::HasKeywords,
};

pub const DEFAULT_SPLIT_FIELD: &str = "<->";
pub const DEFAULT_PARAM_PLACEHOLDER: &str = "{}";

#[derive(Debug, Default)]
pub struct LauncherRuntime {
    pub field_split_tag: Option<String>,
    pub param_placeholder_tag: Option<String>,
}

impl LauncherRuntime {
    pub fn init(&mut self) {
        self.field_split_tag = None;
        self.param_placeholder_tag = None;
    }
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
#[repr(usize)]
pub enum LauncherItemType {
    Sys,
    Web,
    Scan,
    Snip,
}

impl LauncherItemType {
    /// `Self::iter()` 的 index
    pub fn as_index(self) -> usize {
        self as usize
    }

    pub fn example(self) -> Vec<String> {
        match self {
            LauncherItemType::Sys => vec![
                LauncherItemType::Sys.to_string(),
                "0".to_string(),
                "keyword1 keyword2".to_string(),
                "name_to_display".to_string(),
                "action_to_run".to_string(),
            ],
            LauncherItemType::Web => vec![
                LauncherItemType::Web.to_string(),
                "0".to_string(),
                "keyword1 keyword2".to_string(),
                "name_to_display".to_string(),
                "http://url.example.com/".to_string(),
            ],
            LauncherItemType::Scan => vec![
                LauncherItemType::Scan.to_string(),
                "0 1".to_string(),
                "keyword1 keyword2".to_string(),
                "name_to_display".to_string(),
                serde_json::to_string(&LauncherScanConfig::example()).unwrap_or("{}".to_string()),
            ],
            LauncherItemType::Snip => vec![
                LauncherItemType::Snip.to_string(),
                "0".to_string(),
                "keyword1 keyword2".to_string(),
                "name_to_display".to_string(),
                r#""json_str\n(new_line)""#.to_string(),
            ],
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LauncherItem {
    /// 系统控制
    Sys {
        priority: i16,
        keywords: Vec<String>,
        name: String,
        action: String,
    },
    /// 网页
    Web {
        priority: i16,
        keywords: Vec<String>,
        name: String,
        url: String,
    },
    /// 文件扫描
    Scan {
        priority: i16,
        keywords: Vec<String>,
        name: String,
        path: PathBuf,
    },
    /// 片段
    Snip {
        priority: i16,
        keywords: Vec<String>,
        name: String,
        snippets: String,
    },
}

impl LauncherItem {
    pub fn get_type(&self) -> LauncherItemType {
        match self {
            LauncherItem::Sys { .. } => LauncherItemType::Sys,
            LauncherItem::Web { .. } => LauncherItemType::Web,
            LauncherItem::Scan { .. } => LauncherItemType::Scan,
            LauncherItem::Snip { .. } => LauncherItemType::Snip,
        }
    }
    pub fn get_priority(&self) -> i16 {
        match self {
            LauncherItem::Sys { priority, .. } => *priority,
            LauncherItem::Web { priority, .. } => *priority,
            LauncherItem::Scan { priority, .. } => *priority,
            LauncherItem::Snip { priority, .. } => *priority,
        }
    }
    pub fn get_keywords(&self) -> &Vec<String> {
        match self {
            LauncherItem::Sys { keywords, .. } => keywords,
            LauncherItem::Web { keywords, .. } => keywords,
            LauncherItem::Scan { keywords, .. } => keywords,
            LauncherItem::Snip { keywords, .. } => keywords,
        }
    }
    pub fn get_name(&self) -> &str {
        match self {
            LauncherItem::Sys { name, .. } => name,
            LauncherItem::Web { name, .. } => name,
            LauncherItem::Scan { name, .. } => name,
            LauncherItem::Snip { name, .. } => name,
        }
    }
}

impl HasKeywords for LauncherItem {
    fn keywords(&self) -> impl Iterator<Item = &str> {
        self.get_keywords().iter().map(|s| s.as_str())
    }
}

impl HasKeywords for &LauncherItem {
    fn keywords(&self) -> impl Iterator<Item = &str> {
        self.get_keywords().iter().map(|s| s.as_str())
    }
}

#[derive(Debug, Error)]
pub enum LauncherParseError {
    #[error("unknown LauncherItemType: {0}")]
    UnknownType(String),
    #[error("file open/read error: {0}")]
    Io(#[from] io::Error),
    /// 字段数不对
    #[error("wrong number of fields: {0}")]
    WrongFieldNumber(String),
    /// 优先级字段解析失败
    #[error("failed to parse priority: {0}")]
    FailedParsePriority(String),
    /// 反序列化字段失败
    #[error("failed to deserialize field({field_name}): {value}")]
    FailedDeserializeField {
        field_name: &'static str,
        value: String,
    },
    /// 扫描失败
    #[error("failed to scan")]
    FailedScan(#[from] ScanParseError),
}

#[derive(Debug)]
pub enum LauncherParsed {
    None,
    One(LauncherItem),
    Vec(Vec<LauncherItem>),
}

impl LauncherRuntime {
    pub fn init_tag(&mut self) {
        self.field_split_tag = None;
        self.param_placeholder_tag = None;
    }

    fn get_tag_by_default<'a>(opt_tag: &'a Option<String>, default_tag: &'a str) -> &'a str {
        if let Some(opt_tag) = opt_tag {
            let opt_tag = opt_tag.trim();
            if !opt_tag.is_empty() {
                opt_tag
            } else {
                default_tag
            }
        } else {
            default_tag
        }
    }

    pub fn get_field_split_tag(&self) -> &str {
        Self::get_tag_by_default(&self.field_split_tag, DEFAULT_SPLIT_FIELD)
    }

    pub fn get_param_placeholder_tag(&self) -> &str {
        Self::get_tag_by_default(&self.param_placeholder_tag, DEFAULT_PARAM_PLACEHOLDER)
    }

    pub fn replace_params(&self, content: String, params: &[impl AsRef<str>]) -> String {
        let tag = self.get_param_placeholder_tag();
        replace_params(tag, content, params)
    }

    pub fn parse_line(&self, line: &str) -> Result<LauncherParsed, LauncherParseError> {
        let fields = split_fields(line, self.get_field_split_tag());
        if fields.len() <= 1 {
            return Ok(LauncherParsed::None);
        }

        let item_type_str = fields[0];
        let item_type = LauncherItemType::from_str(item_type_str)
            .map_err(|_| LauncherParseError::UnknownType(item_type_str.to_string()))?;

        let item: LauncherItem =
            match item_type {
                LauncherItemType::Sys => {
                    check_field_num(&fields, 4, line)?;
                    let priority = parse_priority(fields[1])?;
                    let keywords = split_keywords(fields[2]);
                    let name = fields[3].to_string();
                    let action = fields[4].to_string();
                    LauncherItem::Sys {
                        priority,
                        keywords,
                        name,
                        action,
                    }
                }
                LauncherItemType::Web => {
                    check_field_num(&fields, 4, line)?;
                    let priority = parse_priority(fields[1])?;
                    let keywords = split_keywords(fields[2]);
                    let name = fields[3].to_string();
                    let url = fields[4].to_string();
                    LauncherItem::Web {
                        priority,
                        keywords,
                        name,
                        url,
                    }
                }
                LauncherItemType::Scan => {
                    check_field_num(&fields, 4, line)?;
                    let priority_chain = parse_priority_chain(fields[1])?;
                    let keywords = split_keywords(fields[2]);
                    let name = fields[3].to_string();
                    let scan_conf_json = fields[4];
                    let scan_conf: LauncherScanConfig = serde_json::from_str(scan_conf_json)
                        .map_err(|_| LauncherParseError::FailedDeserializeField {
                            field_name: "scan_conf",
                            value: scan_conf_json.to_string(),
                        })?;
                    return Ok(LauncherParsed::Vec(do_scan(
                        priority_chain,
                        keywords,
                        name,
                        scan_conf,
                    )?));
                }
                LauncherItemType::Snip => {
                    check_field_num(&fields, 4, line)?;
                    let priority = parse_priority(fields[1])?;
                    let keywords = split_keywords(fields[2]);
                    let name = fields[3].to_string();
                    let snippets_raw = fields[4];
                    let snippets: String = if !snippets_raw.starts_with('"') {
                        snippets_raw.to_string()
                    } else {
                        let snippets_json = snippets_raw;
                        serde_json::from_str(snippets_json).map_err(|_| {
                            LauncherParseError::FailedDeserializeField {
                                field_name: "snip_snippets",
                                value: snippets_json.to_string(),
                            }
                        })?
                    };
                    LauncherItem::Snip {
                        priority,
                        keywords,
                        name,
                        snippets,
                    }
                }
            };

        Ok(LauncherParsed::One(item))
    }

    /// 只实现 Sys 类型，因为该类型不同的下游实现可能支持的不同
    pub fn gen_sys_line(&self, item: LauncherItem) -> String {
        match item {
            LauncherItem::Sys {
                priority,
                keywords,
                name,
                action,
            } => [
                LauncherItemType::Sys.to_string(),
                priority.to_string(),
                keywords.join(" "),
                name,
                action,
            ]
            .join(self.get_field_split_tag()),
            _ => Default::default(),
        }
    }

    pub fn gen_sys_line_simple(&self, action: String) -> String {
        let item = LauncherItem::Sys {
            priority: 0,
            keywords: vec![action.to_ascii_lowercase()],
            name: action.clone(),
            action,
        };
        self.gen_sys_line(item)
    }
}

fn check_field_num(fields: &[&str], num: usize, line: &str) -> Result<(), LauncherParseError> {
    // 第一个是 type 不算在内
    let actual_num = fields.len() - 1;
    if actual_num != num {
        Err(LauncherParseError::WrongFieldNumber(format!(
            "wanna {num}(exclude type-field), found {actual_num}, line: {line}"
        )))
    } else {
        Ok(())
    }
}

fn split_fields<'a>(line: &'a str, pat: &str) -> Vec<&'a str> {
    line.trim().split(pat).map(|s| s.trim()).collect()
}

fn split_keywords(field: &str) -> Vec<String> {
    field.split_whitespace().map(|s| s.to_string()).collect()
}

fn parse_priority(field: &str) -> Result<i16, LauncherParseError> {
    if field.is_empty() {
        return Ok(0);
    }
    let v: i16 = field.parse().map_err(|_| {
        LauncherParseError::FailedParsePriority(format!("invalid priority: {field}"))
    })?;
    Ok(v)
}

/// 解析格式 `i[ i]` 或直接缺省，中间允许多空格（与单空格等效）。
fn parse_priority_chain(raw: &str) -> Result<Vec<i16>, LauncherParseError> {
    let mut chain: Vec<i16> = Vec::new();

    for part in raw.split_whitespace() {
        let v: i16 = part.parse().map_err(|_| {
            LauncherParseError::FailedParsePriority(format!("invalid priority_chain: {raw}"))
        })?;
        chain.push(v);
    }
    Ok(chain)
}

/// 每一递归层级的优先级：下标即层级，越靠后的层级缺省沿用前一个（链尾）
fn priority_at(chain: &[i16], depth: usize) -> i16 {
    chain
        .get(depth)
        .or_else(|| chain.last())
        .copied()
        .unwrap_or(0)
}

fn do_scan(
    priority_chain: Vec<i16>,
    keywords: Vec<String>,
    name: String,
    conf: LauncherScanConfig,
) -> Result<Vec<LauncherItem>, LauncherParseError> {
    let mut ll: Vec<LauncherItem> = Vec::new();

    let root = conf.resolve_path()?;
    let max_depth = conf.max_depth;
    let follow_links = conf.follow_links;

    let scan_opt = conf.gen_scan_opt()?;
    let entries = scan::scan_path(root, max_depth, follow_links, &scan_opt);

    for entry in entries {
        let ScannedEntry {
            file_name,
            path,
            depth,
        } = entry;
        let priority = priority_at(&priority_chain, depth);

        let item = if depth == 0 {
            LauncherItem::Scan {
                priority,
                keywords: keywords.clone(),
                name: name.clone(),
                path,
            }
        } else {
            let mut keywords = keywords.clone();
            keywords.push(file_name.to_ascii_lowercase().clone());
            let group_name = &name;
            let mut name = file_name;
            name.push_str(" (");
            name.push_str(group_name);
            name.push(')');
            LauncherItem::Scan {
                priority,
                keywords,
                name,
                path,
            }
        };

        ll.push(item);
    }

    Ok(ll)
}

pub(crate) fn replace_params(tag: &str, mut content: String, params: &[impl AsRef<str>]) -> String {
    for param in params {
        content = content.replacen(tag, param.as_ref(), 1);
    }
    content
}

#[cfg(test)]
mod tests {
    use strum::IntoEnumIterator;

    use super::*;

    #[test]
    fn test_launcher_type_index() {
        for (index, item_type) in LauncherItemType::iter().enumerate() {
            assert_eq!(index, item_type.as_index())
        }
    }

    #[test]
    fn test_gen_sys_line() {
        let sys_names = ["0", "1", "a", "A"];
        let launcher_runtime = LauncherRuntime::default();

        for sys_name in sys_names {
            let gen_line = launcher_runtime.gen_sys_line_simple(sys_name.to_string());
            let r = launcher_runtime.parse_line(&gen_line);

            let r = r.expect("parse failed");
            let r = match r {
                LauncherParsed::One(r) => r,
                _ => panic!("not LauncherParsed::One"),
            };
            match r {
                LauncherItem::Sys {
                    priority: _,
                    keywords,
                    name,
                    action,
                } => {
                    assert_eq!(sys_name.to_ascii_lowercase(), keywords[0]);
                    assert_eq!(sys_name, name);
                    assert_eq!(sys_name, action);
                }
                _ => panic!("not LauncherItem::Sys"),
            }
        }
    }

    #[test]
    fn test_example() {
        for item_type in LauncherItemType::iter() {
            let line = item_type.example();
            let line = line.join(DEFAULT_SPLIT_FIELD);
            // println!("{}", line);

            let launcher_runtime = LauncherRuntime::default();
            let item = launcher_runtime.parse_line(&line).unwrap();

            // 检测反序列化
            fn check_deserialize(launcher_item: LauncherItem) {
                // println!("{:?}", launcher_item);
                match launcher_item {
                    LauncherItem::Sys {
                        priority: _,
                        keywords: _,
                        name: _,
                        action: _,
                    } => {
                        // skip check
                    }
                    LauncherItem::Web {
                        priority: _,
                        keywords: _,
                        name: _,
                        url: _,
                    } => {
                        // skip check
                    }
                    LauncherItem::Scan {
                        priority: _,
                        keywords: _,
                        name: _,
                        path: _,
                    } => {
                        // skip check
                    }
                    LauncherItem::Snip {
                        priority: _,
                        keywords: _,
                        name: _,
                        snippets,
                    } => {
                        assert!(!snippets.is_empty());
                    }
                }
            }
            match item {
                LauncherParsed::None => {}
                LauncherParsed::One(launcher_item) => {
                    check_deserialize(launcher_item);
                }
                LauncherParsed::Vec(launcher_items) => {
                    assert!(!launcher_items.is_empty());
                }
            }
        }
    }
}
