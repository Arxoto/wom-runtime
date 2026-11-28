use std::{
    env,
    path::{self, Path, PathBuf},
    str::FromStr,
};

use serde::{Deserialize, Serialize};
use strum::{EnumIter, EnumString, IntoStaticStr};
use thiserror::Error;
use walkdir::{DirEntry, WalkDir};

// region: base_dir

/// 基础目录常量
#[derive(Debug, Clone, Copy, PartialEq, Eq, EnumString, IntoStaticStr)]
pub enum BaseDirectory {
    /// - Linux `$HOME/.config`
    /// - Windows RoamingAppData
    Config,
    /// - Linux `$HOME/.local/share`
    /// - Windows RoamingAppData
    Data,
    /// - Linux `$HOME/.local/share`
    /// - Windows LocalAppData
    LocalData,

    /// - Linux `$HOME/Public`
    /// - Windows `Users\Public`
    Public,
    /// - Linux `$HOME`
    /// - Windows `%USERPROFILE%`
    Home,
    Desktop,
    Download,
    Document,
    Picture,
    Audio,
    Video,

    /// 即 [`std::env::temp_dir`] ，注意可能因环境变量有变化
    Temp,
}

#[derive(Debug, Error)]
pub enum BaseDirError {
    #[error("base dir type not found: {0}")]
    TypeNotFound(String),
    #[error("base dir unknown path: {0}")]
    UnknownPath(String),
}

impl BaseDirectory {
    pub fn resolve_base(base: &str) -> Result<PathBuf, BaseDirError> {
        let base_dir = BaseDirectory::from_str(base)
            .map_err(|_| BaseDirError::TypeNotFound(base.to_string()))?;

        match base_dir {
            BaseDirectory::Config => {
                dirs::config_dir().ok_or_else(|| BaseDirError::UnknownPath(base.to_string()))
            }
            BaseDirectory::Data => {
                dirs::data_dir().ok_or_else(|| BaseDirError::UnknownPath(base.to_string()))
            }
            BaseDirectory::LocalData => {
                dirs::data_local_dir().ok_or_else(|| BaseDirError::UnknownPath(base.to_string()))
            }
            BaseDirectory::Public => {
                dirs::public_dir().ok_or_else(|| BaseDirError::UnknownPath(base.to_string()))
            }
            BaseDirectory::Home => {
                dirs::home_dir().ok_or_else(|| BaseDirError::UnknownPath(base.to_string()))
            }
            BaseDirectory::Desktop => {
                dirs::desktop_dir().ok_or_else(|| BaseDirError::UnknownPath(base.to_string()))
            }
            BaseDirectory::Download => {
                dirs::download_dir().ok_or_else(|| BaseDirError::UnknownPath(base.to_string()))
            }
            BaseDirectory::Document => {
                dirs::document_dir().ok_or_else(|| BaseDirError::UnknownPath(base.to_string()))
            }
            BaseDirectory::Picture => {
                dirs::picture_dir().ok_or_else(|| BaseDirError::UnknownPath(base.to_string()))
            }
            BaseDirectory::Audio => {
                dirs::audio_dir().ok_or_else(|| BaseDirError::UnknownPath(base.to_string()))
            }
            BaseDirectory::Video => {
                dirs::video_dir().ok_or_else(|| BaseDirError::UnknownPath(base.to_string()))
            }
            BaseDirectory::Temp => Ok(std::env::temp_dir()),
        }
    }
}

// endregion

// region: file_type

/// 文件类型过滤
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, EnumString, IntoStaticStr, EnumIter)]
pub enum FileType {
    File,
    Dir,
    Symlink,
}

impl FileType {
    #[inline]
    const fn into_bit(self) -> usize {
        0b1 << (self as u8)
    }
}

#[derive(Debug, Default)]
pub struct FileTypeBitMask(usize);

impl FileTypeBitMask {
    pub fn and(&mut self, file_type: FileType) {
        self.0 |= file_type.into_bit();
    }

    pub fn has(&self, file_type: FileType) -> bool {
        let bit = file_type.into_bit();
        self.0 & bit == bit
    }

    pub fn is_empty(&self) -> bool {
        self.0 == 0
    }
}

// endregion

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
pub struct LauncherScanConfig {
    /// walkdir 参数，递归最大层数， 0 表示只取路径本身
    #[serde(default)]
    pub max_depth: usize,
    /// walkdir 参数，是否跟随符号链接
    #[serde(default)]
    pub follow_links: bool,
    /// 根路径变量，跨平台统一，优先级比 `env_path` 高
    #[serde(default)]
    pub base_path: String,
    /// 环境变量作为跟路径，优先级比 `base_path` 低
    #[serde(default)]
    pub env_path: String,
    /// `base_path` `env_path` 都为空时 `path` 应为绝对路径，否则是基于他们（二选一）的相对路径
    pub path: String,

    /// 要求必须显式声明文件类型，枚举值 [`FileType`]
    pub target_types: Vec<String>,
    /// 名称后缀，白名单形式匹配，特殊的为空时不进行过滤，大小写不敏感
    #[serde(default)]
    pub name_suffix: Vec<String>,
    /// 黑名单配置，只要名称里存在即被排除，大小写不敏感
    #[serde(default)]
    pub black_list: Vec<String>,
}

#[derive(Debug, Error)]
pub enum ScanParseError {
    #[error("file type not found: {0}")]
    FileTypeNotFound(String),
    #[error("base dir error: {0}")]
    BaseDirError(#[from] BaseDirError),
    #[error("env var not found: {0}")]
    EnvVarNotFound(#[from] env::VarError),
    #[error(
        "get abs path failed, base_path: {base_path}, env_path: {env_path}, resolved_path: {resolved_path}"
    )]
    AbsPathFailed {
        base_path: String,
        env_path: String,
        resolved_path: String,
        #[source]
        source: std::io::Error,
    },
}

impl LauncherScanConfig {
    pub fn example() -> Self {
        Self {
            max_depth: 1,
            follow_links: false,
            base_path: Into::<&str>::into(BaseDirectory::Home).to_string(),
            env_path: "".to_string(),
            path: "./".to_string(),
            target_types: vec![
                Into::<&str>::into(FileType::File).to_string(),
                Into::<&str>::into(FileType::Dir).to_string(),
                Into::<&str>::into(FileType::Symlink).to_string(),
            ],
            name_suffix: vec![],
            black_list: vec!["uninstall".to_string()],
        }
    }

    pub(super) fn resolve_path(&self) -> Result<PathBuf, ScanParseError> {
        let base_path = self.base_path.trim();
        let env_path = self.env_path.trim();
        let path = self.path.trim();

        let resolved = if !base_path.is_empty() {
            let base_dir = BaseDirectory::resolve_base(base_path)?;
            base_dir.join(path)
        } else if !env_path.is_empty() {
            let env_dir = env::var(env_path)?;
            PathBuf::from(env_dir).join(path)
        } else {
            PathBuf::from(path)
        };

        path::absolute(&resolved).map_err(|e| ScanParseError::AbsPathFailed {
            base_path: base_path.to_string(),
            env_path: env_path.to_string(),
            resolved_path: resolved.to_string_lossy().to_string(),
            source: e,
        })
    }

    pub(super) fn gen_scan_opt(self) -> Result<ScanOptions, ScanParseError> {
        let mut file_type_bit_mask = FileTypeBitMask::default();
        for s in self.target_types {
            let file_type =
                FileType::from_str(&s).map_err(|_| ScanParseError::FileTypeNotFound(s))?;
            file_type_bit_mask.and(file_type);
        }

        Ok(ScanOptions {
            target_types: file_type_bit_mask,
            name_suffix: self
                .name_suffix
                .iter()
                .map(|s| s.to_ascii_lowercase())
                .collect(),
            black_list: self
                .black_list
                .iter()
                .map(|s| s.to_ascii_lowercase())
                .collect(),
        })
    }
}

/// 扫描出来的一个条目：文件名、完整路径、递归层级
pub(super) struct ScannedEntry {
    pub(super) file_name: String,
    pub(super) path: PathBuf,
    pub(super) depth: usize,
}

/// 一次扫描的过滤条件，条件判定详见 [`LauncherScanConfig`] 对应字段
pub(super) struct ScanOptions {
    target_types: FileTypeBitMask,
    name_suffix: Vec<String>,
    black_list: Vec<String>,
}

/// 遍历并过滤，产出 `(文件名, 路径, 层级)`
pub(super) fn scan_path(
    root: impl AsRef<Path>,
    max_depth: usize,
    follow_links: bool,
    options: &ScanOptions,
) -> Vec<ScannedEntry> {
    let mut results = Vec::new();

    // max_depth 直接交给 walkdir：0 表示只取 root 本身（即原 file 类型）
    let walker = WalkDir::new(root)
        .follow_links(follow_links)
        .max_depth(max_depth);

    // 跳过无权限的目录
    for entry in walker.into_iter().filter_map(|r| r.ok()) {
        let depth = entry.depth();
        let file_name = entry.file_name().to_string_lossy();

        // 第 0 层是显式配置的 path，不受过滤条件约束
        if depth == 0 || is_match(get_file_type(&entry), &file_name, options) {
            results.push(ScannedEntry {
                file_name: file_name.into_owned(),
                path: entry.path().to_path_buf(),
                depth,
            });
        }
    }

    results
}

fn get_file_type(entry: &DirEntry) -> Option<FileType> {
    let ft = entry.file_type();
    let file_type = if ft.is_file() {
        FileType::File
    } else if ft.is_dir() {
        FileType::Dir
    } else if ft.is_symlink() {
        FileType::Symlink
    } else {
        return None;
    };

    Some(file_type)
}

/// 核心过滤逻辑
fn is_match(file_type: Option<FileType>, file_name: &str, options: &ScanOptions) -> bool {
    if let Some(file_type) = file_type {
        let type_matched = options.target_types.has(file_type);

        if !type_matched {
            return false;
        }
    } else {
        return false;
    }

    let file_name = file_name.to_ascii_lowercase();

    // 名称后缀条件为空则不检查
    if !options.name_suffix.is_empty() {
        let pattern_matched = options
            .name_suffix
            .iter()
            .any(|pattern| file_name.ends_with(pattern));

        if !pattern_matched {
            return false;
        }
    }

    // 黑名单条件为空则不检查
    if !options.black_list.is_empty() {
        let has_black_key = options
            .black_list
            .iter()
            .any(|black_key| file_name.contains(black_key));

        if has_black_key {
            return false;
        }
    }

    true
}

#[cfg(test)]
mod tests {
    use strum::IntoEnumIterator;

    use super::*;

    #[test]
    fn test_file_type_bit_mask() {
        // 默认没有
        for ele in FileType::iter() {
            let bit_mask = FileTypeBitMask::default();
            assert!(!bit_mask.has(ele));
        }

        // 单个检查
        for ele in FileType::iter() {
            let mut bit_mask = FileTypeBitMask::default();
            bit_mask.and(ele);
            assert!(bit_mask.has(ele));
        }

        // 乱序检查
        let mut bit_mask = FileTypeBitMask::default();
        bit_mask.and(FileType::File);
        bit_mask.and(FileType::File); // 重复 and 不影响
        bit_mask.and(FileType::Symlink);
        assert!(bit_mask.has(FileType::File));
        assert!(!bit_mask.has(FileType::Dir));
        assert!(bit_mask.has(FileType::Symlink));
    }

    #[test]
    fn test_is_match() {
        let options = {
            let mut file_type_bit_mask = FileTypeBitMask::default();
            file_type_bit_mask.and(FileType::File);
            file_type_bit_mask.and(FileType::Dir);

            ScanOptions {
                target_types: file_type_bit_mask,
                name_suffix: vec![".exe".to_string()],
                black_list: vec!["uninstall".to_string()],
            }
        };

        assert!(is_match(Some(FileType::File), "example.exe", &options));

        // target_types
        assert!(!is_match(Some(FileType::Symlink), "example.exe", &options));

        // name_suffix
        assert!(!is_match(Some(FileType::File), "example.dll", &options));

        // black_list
        assert!(!is_match(Some(FileType::File), "uninstall.exe", &options));

        let options = {
            let mut file_type_bit_mask = FileTypeBitMask::default();
            file_type_bit_mask.and(FileType::File);
            file_type_bit_mask.and(FileType::Dir);

            ScanOptions {
                target_types: file_type_bit_mask,
                name_suffix: vec![],
                black_list: vec![],
            }
        };

        // empty name_suffix and black_list
        assert!(is_match(Some(FileType::File), "example.dll", &options));
        assert!(is_match(Some(FileType::File), "uninstall.exe", &options));
    }
}
