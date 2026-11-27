use std::{path::PathBuf, str::FromStr};

use strum::{EnumString, IntoStaticStr};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum LauncherParseError {
    #[error("unknown LauncherItemType: {0}")]
    UnknownType(String),
    /// 字段数不对
    #[error("wrong number of fields: {0}")]
    WrongFields(String),
    /// 字段解析失败
    #[error("failed to parse field: {0}")]
    FailedParseField(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, EnumString, IntoStaticStr)]
pub enum LauncherItemType {
    Sys,
    Cmd,
    Web,
    Scan,
    Snip,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LauncherItem {
    /// 系统控制
    Sys {
        keywords: Vec<String>,
        priority: i16,
        name: String,
    },
    /// 执行命令
    Cmd {
        keywords: Vec<String>,
        priority: i16,
        name: String,
        program: String,
        args: Vec<String>,
    },
    /// 网页
    Web {
        keywords: Vec<String>,
        priority: i16,
        name: String,
        url: String,
    },
    /// 文件扫描
    Scan {
        keywords: Vec<String>,
        priority: i16,
        name: String,
        path: PathBuf,
    },
    /// 片段
    Snip {
        keywords: Vec<String>,
        priority: i16,
        name: String,
        snippets: String,
    },
}

impl FromStr for LauncherItem {
    type Err = LauncherParseError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        if let Ok(item_type) = LauncherItemType::from_str(s) {
            match item_type {
                LauncherItemType::Sys => todo!(),
                LauncherItemType::Cmd => todo!(),
                LauncherItemType::Web => todo!(),
                LauncherItemType::Scan => todo!(),
                LauncherItemType::Snip => todo!(),
            }
        }
        todo!()
    }
}

/// 解析格式 `i[,i]` 或直接缺省，中间允许空格，但是必须能够解析为数字。
/// 如，正确： `0, 1,2,3` ，错误： `0,,1` 或 `0,1,`
fn parse_priority_chain(raw: &str) -> Result<Vec<i16>, LauncherParseError> {
    let mut chain: Vec<i16> = Vec::new();

    for part in raw.split(',') {
        let part = part.trim();
        let v: i16 = part.parse().map_err(|_| {
            LauncherParseError::FailedParseField(format!("invalid scan priority: {raw}"))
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
