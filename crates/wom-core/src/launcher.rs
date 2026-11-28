use std::{path::PathBuf, str::FromStr};

use strum::{EnumIter, EnumString, IntoStaticStr};
use thiserror::Error;

use crate::{
    scan::{self, LauncherScanConfig, ScanParseError, ScannedEntry},
    search::HasKeywords,
};

pub const DEFAULT_SPLIT_FIELD: &str = "<->";

#[derive(Debug, Default)]
pub struct LauncherRuntime {
    pub field_split_tag: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, EnumIter, EnumString, IntoStaticStr)]
pub enum LauncherItemType {
    Sys,
    Cmd,
    Web,
    Scan,
    Snip,
}

impl LauncherItemType {
    pub fn example(self) -> Vec<String> {
        match self {
            LauncherItemType::Sys => vec![
                Into::<&str>::into(LauncherItemType::Sys).to_string(),
                "0".to_string(),
                "keyword1 keyword2".to_string(),
                "name_to_display".to_string(),
            ],
            LauncherItemType::Cmd => vec![
                Into::<&str>::into(LauncherItemType::Cmd).to_string(),
                "0".to_string(),
                "keyword1 keyword2".to_string(),
                "name_to_display".to_string(),
                "program_to_execute".to_string(),
                r#"["param1", "param2"]"#.to_string(),
            ],
            LauncherItemType::Web => vec![
                Into::<&str>::into(LauncherItemType::Web).to_string(),
                "0".to_string(),
                "keyword1 keyword2".to_string(),
                "name_to_display".to_string(),
                "http://url.example.com/".to_string(),
            ],
            LauncherItemType::Scan => vec![
                Into::<&str>::into(LauncherItemType::Scan).to_string(),
                "0 1".to_string(),
                "keyword1 keyword2".to_string(),
                "name_to_display".to_string(),
                serde_json::to_string(&LauncherScanConfig::example()).unwrap_or("{}".to_string()),
            ],
            LauncherItemType::Snip => vec![
                Into::<&str>::into(LauncherItemType::Snip).to_string(),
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
    ///
    /// 持久化格式：`{type} <-> {priority} <-> {k1} {k2} <-> {name}`
    Sys {
        priority: i16,
        keywords: Vec<String>,
        name: String,
    },
    /// 执行命令
    ///
    /// 持久化格式：`{type} <-> {priority} <-> {k1} {k2} <-> {name} <-> {program} <-> {json(args)}`
    Cmd {
        priority: i16,
        keywords: Vec<String>,
        name: String,
        program: String,
        args: Vec<String>,
    },
    /// 网页
    ///
    /// 持久化格式：`{type} <-> {priority} <-> {k1} {k2} <-> {name} <-> {url}`
    Web {
        priority: i16,
        keywords: Vec<String>,
        name: String,
        url: String,
    },
    /// 文件扫描
    ///
    /// 持久化格式：`{type} <-> {p1} {p2} <-> {k1} {k2} <-> {name} <-> {json(scan_conf)}` [`LauncherScanConfig`]
    Scan {
        priority: i16,
        keywords: Vec<String>,
        name: String,
        path: PathBuf,
    },
    /// 片段
    ///
    /// 持久化格式：`{type} <-> {priority} <-> {k1} {k2} <-> {name} <-> {json(snippets)}`
    Snip {
        priority: i16,
        keywords: Vec<String>,
        name: String,
        snippets: String,
    },
}

impl LauncherItem {
    pub fn get_priority(&self) -> i16 {
        match self {
            LauncherItem::Sys { priority, .. } => *priority,
            LauncherItem::Cmd { priority, .. } => *priority,
            LauncherItem::Web { priority, .. } => *priority,
            LauncherItem::Scan { priority, .. } => *priority,
            LauncherItem::Snip { priority, .. } => *priority,
        }
    }
    pub fn get_keywords(&self) -> &Vec<String> {
        match self {
            LauncherItem::Sys { keywords, .. } => keywords,
            LauncherItem::Cmd { keywords, .. } => keywords,
            LauncherItem::Web { keywords, .. } => keywords,
            LauncherItem::Scan { keywords, .. } => keywords,
            LauncherItem::Snip { keywords, .. } => keywords,
        }
    }
}

impl HasKeywords for LauncherItem {
    fn keywords(&self) -> impl Iterator<Item = &str> {
        self.get_keywords().iter().map(|s| s.as_str())
    }
}

#[derive(Debug, Error)]
pub enum LauncherParseError {
    #[error("unknown LauncherItemType: {0}")]
    UnknownType(String),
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
    #[error("failed to scan: {0}")]
    FailedScan(#[from] ScanParseError),
}

#[derive(Debug)]
pub enum LauncherParsed {
    None,
    One(LauncherItem),
    Vec(Vec<LauncherItem>),
}

impl LauncherRuntime {
    pub fn parse_line(&self, line: &str) -> Result<LauncherParsed, LauncherParseError> {
        let fields = split_fields(line, &self.field_split_tag);
        if fields.is_empty() {
            return Ok(LauncherParsed::None);
        }

        let item_type_str = fields[0];
        let item_type = LauncherItemType::from_str(item_type_str)
            .map_err(|_| LauncherParseError::UnknownType(item_type_str.to_string()))?;

        let item: LauncherItem =
            match item_type {
                LauncherItemType::Sys => {
                    check_field_num(&fields, 3, line)?;
                    let priority = parse_priority(fields[1])?;
                    let keywords = split_keywords(fields[2]);
                    let name = fields[3].to_string();
                    LauncherItem::Sys {
                        priority,
                        keywords,
                        name,
                    }
                }
                LauncherItemType::Cmd => {
                    check_field_num(&fields, 5, line)?;
                    let priority = parse_priority(fields[1])?;
                    let keywords = split_keywords(fields[2]);
                    let name = fields[3].to_string();
                    let program = fields[4].to_string();
                    let args_json = fields[5];
                    let args: Vec<String> = serde_json::from_str(args_json).map_err(|_| {
                        LauncherParseError::FailedDeserializeField {
                            field_name: "cmd_args",
                            value: args_json.to_string(),
                        }
                    })?;
                    LauncherItem::Cmd {
                        priority,
                        keywords,
                        name,
                        program,
                        args,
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
                    let snippets_json = fields[4];
                    let snippets: String = serde_json::from_str(snippets_json).map_err(|_| {
                        LauncherParseError::FailedDeserializeField {
                            field_name: "snip_snippets",
                            value: snippets_json.to_string(),
                        }
                    })?;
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

fn split_fields<'a>(line: &'a str, opt_tag: &Option<String>) -> Vec<&'a str> {
    let pat = if let Some(opt_tag) = opt_tag {
        let opt_tag = opt_tag.trim();
        if !opt_tag.is_empty() {
            opt_tag
        } else {
            DEFAULT_SPLIT_FIELD
        }
    } else {
        DEFAULT_SPLIT_FIELD
    };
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
            keywords.push(file_name.clone());
            let mut name = name.clone();
            name.push_str(": ");
            name.push_str(&file_name);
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

#[cfg(test)]
mod tests {
    use strum::IntoEnumIterator;

    use super::*;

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
                    } => {
                        // skip check
                    }
                    LauncherItem::Cmd {
                        priority: _,
                        keywords: _,
                        name: _,
                        program: _,
                        args,
                    } => {
                        assert!(!args.is_empty());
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
