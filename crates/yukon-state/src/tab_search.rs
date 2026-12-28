use std::collections::{HashMap, HashSet};

use crate::duplicate_tabs::same_page_key;
use crate::{BrowserState, TabId};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TabFilter {
    Audio,
    Duplicates,
    Pinned,
    Sleeping,
}

impl TabFilter {
    pub const ALL: [Self; 4] = [Self::Audio, Self::Duplicates, Self::Pinned, Self::Sleeping];

    pub fn token(self, russian: bool) -> &'static str {
        let (en, ru) = match self {
            Self::Audio => ("@audio", "@звук"),
            Self::Duplicates => ("@duplicates", "@дубли"),
            Self::Pinned => ("@pinned", "@закреп"),
            Self::Sleeping => ("@sleeping", "@спят"),
        };
        if russian { ru } else { en }
    }

    fn parse(word: &str) -> Option<Self> {
        if !word.starts_with('@') || word.len() > 16 {
            return None;
        }
        let key = word.to_lowercase();
        Self::ALL
            .into_iter()
            .find(|f| key == f.token(false) || key == f.token(true))
    }

    pub fn toggle(self, query: &str, russian: bool) -> String {
        let kept: String = query
            .split_inclusive(char::is_whitespace)
            .filter(|word| Self::parse(word.trim_end()) != Some(self))
            .collect();
        if kept.len() == query.len() {
            format!("{} {query}", self.token(russian))
        } else {
            kept
        }
    }
}

pub struct TabQuery {
    filters: Vec<TabFilter>,
    pub text: String,
}

impl TabQuery {
    pub fn parse(query: &str) -> Option<Self> {
        if !query.contains('@') {
            return None;
        }
        let mut filters = Vec::new();
        let mut text = Vec::new();
        for word in query.split_whitespace() {
            if let Some(filter) = TabFilter::parse(word) {
                if !filters.contains(&filter) {
                    filters.push(filter);
                }
            } else {
                text.push(word);
            }
        }
        (!filters.is_empty()).then(|| Self {
            filters,
            text: text.join(" "),
        })
    }

    pub fn includes(&self, filter: TabFilter) -> bool {
        self.filters.contains(&filter)
    }

    pub fn matching<'a>(
        &self,
        state: &BrowserState,
        window: &str,
        ids: impl Iterator<Item = &'a TabId>,
    ) -> HashSet<&'a TabId> {
        let Some(owner) = state.window(window) else {
            return HashSet::new();
        };
        let mut counts = HashMap::new();
        let duplicates = self.includes(TabFilter::Duplicates);
        let tabs: Vec<_> = ids
            .filter_map(|id| {
                let tab = state.tab(id.as_str())?;
                if tab.live.peek
                    || tab.profile_id != owner.profile_id
                    || (tab.is_incognito() && tab.window_id != owner.id)
                {
                    return None;
                }
                if duplicates && !tab.url.is_empty() {
                    *counts.entry(same_page_key(&tab.url)).or_insert(0usize) += 1;
                }
                Some((id, tab))
            })
            .collect();
        tabs.into_iter()
            .filter_map(|(id, tab)| {
                self.filters
                    .iter()
                    .all(|filter| match filter {
                        TabFilter::Audio => tab.live.audible && !crate::mute::silenced(state, tab),
                        TabFilter::Duplicates => {
                            counts.get(&same_page_key(&tab.url)).is_some_and(|n| *n > 1)
                        }
                        TabFilter::Pinned => state.in_pinned_container(id.as_str()),
                        TabFilter::Sleeping => tab.page.is_asleep(),
                    })
                    .then_some(id)
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filters_require_whole_words_and_preserve_other_search_terms() {
        for ordinary in [
            "a@audio",
            "@audio.com",
            "@unknown",
            "https://example.org/@дубли",
            "concert",
        ] {
            assert!(TabQuery::parse(ordinary).is_none());
        }
        let query = TabQuery::parse("@Дубли  hello @audio @ЗВУК @unknown world").unwrap();
        assert_eq!(query.filters, [TabFilter::Duplicates, TabFilter::Audio]);
        assert_eq!(query.text, "hello @unknown world");
    }

    #[test]
    fn toggling_does_not_rewrite_the_search_or_join_the_next_word_to_a_filter() {
        let query = "@звук  My  song ";
        let both = TabFilter::Pinned.toggle(query, true);
        assert_eq!(TabFilter::Pinned.toggle(&both, false), query);
        assert_eq!(TabFilter::Pinned.toggle("@закреп @звук ", true), "@звук ");
    }

    #[test]
    fn every_filter_combination_round_trips_in_either_language() {
        for mask in 0..16 {
            for russian in [false, true] {
                let mut text = String::from("My song");
                for (i, f) in TabFilter::ALL.into_iter().enumerate() {
                    if mask & (1 << i) != 0 {
                        text = f.toggle(&text, russian);
                    }
                }
                let parsed = TabQuery::parse(&text);
                for (i, f) in TabFilter::ALL.into_iter().enumerate() {
                    assert_eq!(
                        parsed.as_ref().is_some_and(|q| q.includes(f)),
                        mask & (1 << i) != 0
                    );
                    if mask & (1 << i) != 0 {
                        text = f.toggle(&text, !russian);
                    }
                }
                assert_eq!(text, "My song");
            }
        }
    }
}
