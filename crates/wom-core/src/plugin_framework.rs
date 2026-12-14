use std::{collections::HashMap, fmt::Debug, iter::FusedIterator};

use serde::Serialize;

use crate::search::{self, HasKeywords, SearchResult};

#[derive(Debug, Clone, Copy)]
pub struct PluginItemId {
    pub plugin_id: usize,
    pub inner_index: usize,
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
    iter: impl Iterator<Item = &'a dyn Plugin>,
) -> SearchResult<PluginItemId> {
    let mut res = SearchResult::new();

    for plugin_imp in iter {
        let plugin_id = plugin_imp.get_plugin_id();
        let iter = PluginIter::new(plugin_imp);
        // // `Box<dyn Trait>` -> `&dyn Trait`, or use `boxed.as_ref()`
        // let iter = PluginIter::new(&*plugin_imp);
        let search_result = search::search_items(iter, k_input);
        let search_result = search_result.map(move |(index, item)| {
            (
                PluginItemId {
                    plugin_id,
                    inner_index: index,
                },
                item.priority,
            )
        });
        res.extend(search_result);
    }

    res.sort_by_key(|(_, p)| *p);
    res.map(|(id, _)| id)
}

#[derive(Debug, Clone, Serialize)]
pub enum PluginItemActions {
    /// 跟随插件元数据，根据 plugin_id + inner_type 找到对应的 action 列表
    MetaData,
    /// 自身独有的 action 列表
    Owned(Vec<String>),
    // todo 这里增加一个类型“实时渲染”，在 Plugin::gen_display 返回的时候，对于需要实时刷新的 action ，返回这个类型，实际渲染的时候实时获取（但是如何识别脏标记？不能每帧都新访问吧）
    // 或者另一个方案：触发 action 进入拓展页，拓展页里再获取（无法直接看到状态，需要多跳一层）
}

/// 实际显示的内容需要与插件本身的生命周期解耦合，因此不能引用任何东西
#[derive(Debug, Clone, Serialize)]
pub struct PluginItemDisplay {
    pub inner_type: String,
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

pub trait Plugin {
    fn set_plugin_id(&mut self, id: usize);
    fn get_plugin_id(&self) -> usize;

    fn iter_len(&self) -> usize;
    fn iter_get<'a>(&'a self, index: usize) -> Option<PluginItemSearch<'a>>;

    fn get_display(&self, index: usize) -> Option<PluginItemDisplay>;
    fn gen_meta_actions(&self) -> HashMap<String, Vec<String>>;
}
