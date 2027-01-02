use serde::Serialize;

pub trait HasKeywords {
    // 返回抽象类型，代价是无法 `Box<dyn HasKeywords>`
    fn keywords(&self) -> impl Iterator<Item = &str>;
}

pub struct SearchResult<T> {
    pub list_eq: Vec<T>,
    pub list_starts_with: Vec<T>,
    pub list_contains: Vec<T>,
    pub list_match: Vec<T>,
}

impl<T> Default for SearchResult<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T> SearchResult<T> {
    pub fn new() -> Self {
        Self {
            list_eq: Vec::new(),
            list_starts_with: Vec::new(),
            list_contains: Vec::new(),
            list_match: Vec::new(),
        }
    }

    pub fn total(&self) -> usize {
        self.list_eq.len()
            + self.list_starts_with.len()
            + self.list_contains.len()
            + self.list_match.len()
    }

    pub fn extend(&mut self, other: Self) {
        self.list_eq.extend(other.list_eq);
        self.list_starts_with.extend(other.list_starts_with);
        self.list_contains.extend(other.list_contains);
        self.list_match.extend(other.list_match);
    }

    pub fn sort_by_key<K, F>(&mut self, f: F)
    where
        F: Copy + (FnMut(&T) -> K),
        K: Ord,
    {
        self.list_eq.sort_by_key(f);
        self.list_starts_with.sort_by_key(f);
        self.list_contains.sort_by_key(f);
        self.list_match.sort_by_key(f);
    }

    pub fn map<B, F>(self, f: F) -> SearchResult<B>
    where
        F: Copy + (FnMut(T) -> B),
    {
        SearchResult {
            list_eq: self.list_eq.into_iter().map(f).collect(),
            list_starts_with: self.list_starts_with.into_iter().map(f).collect(),
            list_contains: self.list_contains.into_iter().map(f).collect(),
            list_match: self.list_match.into_iter().map(f).collect(),
        }
    }

    pub fn merge(self) -> SearchResultMerged<T> {
        self.into()
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct SearchResultMerged<T> {
    pub list: Vec<T>,
    pub start_eq: usize,
    pub start_starts_with: usize,
    pub start_contains: usize,
    pub start_match: usize,
}

impl<T> From<SearchResult<T>> for SearchResultMerged<T> {
    fn from(value: SearchResult<T>) -> Self {
        let capacity = value.total();
        let mut list = Vec::with_capacity(capacity);

        let start_eq = list.len();
        list.extend(value.list_eq);
        let start_starts_with = list.len();
        list.extend(value.list_starts_with);
        let start_contains = list.len();
        list.extend(value.list_contains);
        let start_match = list.len();
        list.extend(value.list_match);
        Self {
            list,
            start_eq,
            start_starts_with,
            start_contains,
            start_match,
        }
    }
}

pub fn search_items<'a, T: HasKeywords + 'a>(
    items: impl Iterator<Item = T>,
    k_input: &str,
) -> SearchResult<(usize, T)> {
    let mut list_eq: Vec<(usize, T)> = Vec::new();
    let mut list_starts_with: Vec<(usize, T)> = Vec::new();
    let mut list_contains: Vec<(usize, T)> = Vec::new();
    let mut list_match: Vec<(usize, T)> = Vec::new();

    for (index, ele) in items.enumerate() {
        let mode = ele
            .keywords()
            .filter_map(|keyword| MatchMode::try_match(keyword, k_input))
            .min();

        match mode {
            Some(MatchMode::Eq) => list_eq.push((index, ele)),
            Some(MatchMode::StartsWith) => list_starts_with.push((index, ele)),
            Some(MatchMode::Contains) => list_contains.push((index, ele)),
            Some(MatchMode::Match) => list_match.push((index, ele)),
            None => {}
        }
    }

    SearchResult {
        list_eq,
        list_starts_with,
        list_contains,
        list_match,
    }
}

/// 匹配模式，声明顺序即为优先级（越靠前优先级越高）
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MatchMode {
    /// 相等
    Eq,
    /// 前缀
    StartsWith,
    /// 包含
    Contains,
    /// 子序列
    Match,
}

impl MatchMode {
    pub fn try_match(keyword: &str, k_input: &str) -> Option<Self> {
        if keyword == k_input {
            Some(Self::Eq)
        } else if keyword.starts_with(k_input) {
            Some(Self::StartsWith)
        } else if keyword.contains(k_input) {
            Some(Self::Contains)
        } else if is_sub_sequence(keyword, k_input) {
            Some(Self::Match)
        } else {
            None
        }
    }
}

/// 子序列匹配：两个迭代器依次步进
fn is_sub_sequence(keyword: &str, k_input: &str) -> bool {
    if k_input.len() > keyword.len() {
        return false;
    }
    let mut key_iter = keyword.bytes();
    k_input.bytes().all(|s| key_iter.any(|t| t == s))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_match() {
        let keyword = "something";
        assert_eq!(
            MatchMode::Eq,
            MatchMode::try_match(keyword, keyword).unwrap()
        );
        assert_eq!(
            MatchMode::StartsWith,
            MatchMode::try_match(keyword, "some").unwrap()
        );
        assert_eq!(
            MatchMode::Contains,
            MatchMode::try_match(keyword, "thin").unwrap()
        );
        assert_eq!(
            MatchMode::Match,
            MatchMode::try_match(keyword, "song").unwrap()
        );
        assert_eq!(None, MatchMode::try_match(keyword, "nothing"));
    }
}
