use std::{any::Any, fmt::Debug, iter::FusedIterator};

use serde::{Deserialize, Serialize};

use crate::search::{self, HasKeywords, SearchResult};

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct PluginItemId {
    pub plugin_id: usize,
    pub inner_id: usize,
}

#[derive(Debug, Clone)]
pub struct PluginItemSearch<'a> {
    pub keywords: &'a [String],
    pub priority: i16,
}

impl<'a> HasKeywords for PluginItemSearch<'a> {
    fn keywords(&self) -> impl Iterator<Item = &str> {
        self.keywords.iter().map(|s| s.as_str())
    }
}

/// 检索并排序
///
/// 由于实际数据在插件内部，因此排序必须在每次检索后进行，无法在插件初始化的时候完成
pub fn search_sorted<'a>(
    k_input: &str,
    iter: impl Iterator<Item = (usize, &'a dyn Plugin)>,
) -> SearchResult<PluginItemId> {
    let mut res = SearchResult::new();

    for (plugin_id, plugin_imp) in iter {
        let iter = PluginIter::new(plugin_imp);
        // // `Box<dyn Trait>` -> `&dyn Trait`, or use `boxed.as_ref()`
        // let iter = PluginIter::new(&*plugin_imp);
        let search_result = search::search_items(iter, k_input);
        let search_result = search_result.map(move |(index, item)| {
            (
                PluginItemId {
                    plugin_id,
                    inner_id: index,
                },
                item.priority,
            )
        });
        res.extend(search_result);
    }

    res.sort_by_key(|(_, p)| *p);
    res.map(|(id, _)| id)
}

/// 一个 [`Plugin`] 中可能有大量重复的 inner_type ，使用枚举在序列化或数据传递的时候节省内存
///
/// 序列化时直接转换为基本类型 `number / string`
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum PluginItemInnerType {
    /// 跟随插件元数据，里面是类型元数据的索引。
    /// 根据 type_index 找到对应的 inner_type
    Metadata(usize),
    /// 自身独有的 inner_type
    Owned(String),
}

/// 同 [`PluginItemInnerType`] ，使用枚举在序列化或数据传递的时候节省内存
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum PluginItemActions {
    Metadata(usize),
    Owned(Vec<String>),
}

/// 最终前端展示时用的类型，最终态
///
/// 实际显示的内容需要与插件本身的生命周期解耦合，因此不能引用任何东西
#[derive(Debug, Clone, Serialize)]
pub struct PluginItemDisplayFinal {
    pub plugin_id: usize,

    pub inner_id: usize,
    pub inner_type: PluginItemInnerType,
    pub name: String,
    pub desc: String,
    pub actions: PluginItemActions,
}

impl PluginItemDisplayFinal {
    pub fn of(plugin_id: usize, value: PluginItemDisplayDraft) -> Self {
        Self {
            plugin_id,
            inner_id: value.inner_id,
            inner_type: value.inner_type,
            name: value.name,
            desc: value.desc,
            actions: value.actions,
        }
    }
}

/// [`Plugin`] 实现方法所用的类型，是一个中间态
#[derive(Debug, Clone)]
pub struct PluginItemDisplayDraft {
    pub inner_id: usize,
    pub inner_type: PluginItemInnerType,
    pub name: String,
    pub desc: String,
    pub actions: PluginItemActions,
}

#[derive(Clone)]
pub struct PluginIter<'a> {
    pub plugin: &'a dyn Plugin,
    pub index: usize,
}

impl<'a> PluginIter<'a> {
    pub fn new(plugin: &'a dyn Plugin) -> Self {
        Self { plugin, index: 0 }
    }
}

impl<'a> Iterator for PluginIter<'a> {
    type Item = PluginItemSearch<'a>;

    fn next(&mut self) -> Option<Self::Item> {
        let r = self.plugin.iter_get(self.index);
        if r.is_some() {
            self.index += 1;
        }
        r
    }

    /// 个数提示 下限和上限
    fn size_hint(&self) -> (usize, Option<usize>) {
        let remaining = self.plugin.iter_len().saturating_sub(self.index);
        (remaining, Some(remaining))
    }
}

/// 明确个数的迭代器
impl<'a> ExactSizeIterator for PluginIter<'a> {
    fn len(&self) -> usize {
        self.plugin.iter_len().saturating_sub(self.index)
    }
}

/// 一旦越界就一致为 None
impl<'a> FusedIterator for PluginIter<'a> {}

/// (inner_type, action_list)
#[derive(Debug, Clone, Serialize)]
pub struct PluginItemMetadata(pub String, pub Vec<String>);

/// 可以从动态分发中还原类型
/// `let any: &dyn Any = box.as_ref(); let opt = any.downcast_ref::<T>();`
pub trait Plugin: Any + Send + Sync {
    fn iter_len(&self) -> usize;
    fn iter_get<'a>(&'a self, index: usize) -> Option<PluginItemSearch<'a>>;

    fn get_display(&self, inner_id: usize) -> Option<PluginItemDisplayDraft>;

    fn gen_metadata(&self) -> Vec<PluginItemMetadata>;
}
