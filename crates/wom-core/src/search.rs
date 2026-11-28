pub trait HasKeywords {
    // 返回抽象类型，代价是无法 `Box<dyn HasKeywords>`
    fn keywords(&self) -> impl Iterator<Item = &str>;
}

pub struct SearchResult<T> {
    pub list_eq: Vec<(usize, T)>,
    pub list_starts_with: Vec<(usize, T)>,
    pub list_contains: Vec<(usize, T)>,
    pub list_match: Vec<(usize, T)>,
}

pub fn search_items<'a, T: HasKeywords>(
    items: impl Iterator<Item = &'a T>,
    k_input: &str,
) -> SearchResult<&'a T> {
    let mut list_eq: Vec<(usize, &'a T)> = Vec::new();
    let mut list_starts_with: Vec<(usize, &'a T)> = Vec::new();
    let mut list_contains: Vec<(usize, &'a T)> = Vec::new();
    let mut list_match: Vec<(usize, &'a T)> = Vec::new();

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
