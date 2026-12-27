use super::{ROWS, Row, System};
use yukon_state::settings::Settings;

fn words(text: &str) -> impl Iterator<Item = String> + '_ {
    text.split(|c: char| !(c.is_alphanumeric() || "⌘⌥⇧⌃".contains(c)))
        .filter(|word| !word.is_empty())
        .map(str::to_lowercase)
}

fn finds(candidate: &str, word: &str) -> bool {
    candidate.starts_with(word)
        || (word.chars().any(crate::i18n::is_cjk) && candidate.contains(word))
}

fn starts_a_word(text: &str, word: &str) -> bool {
    words(text).any(|candidate| finds(&candidate, word))
}

fn shown_forms(english: &'static str) -> [&'static str; 2] {
    [english, crate::i18n::t(english)]
}

fn row_texts(row: &Row) -> [&'static str; 5] {
    [
        row.title,
        row.section,
        row.pane.title(),
        row.keywords,
        row.description,
    ]
}

fn row_fields(row: &Row) -> [[&'static str; 2]; 5] {
    row_texts(row).map(shown_forms)
}

pub fn tier(row: &Row, query: &str) -> Option<u8> {
    let wanted: Vec<String> = words(query).collect();
    if wanted.is_empty() {
        return None;
    }
    let fields = row_fields(row);
    let mut best = 0u8;
    for word in &wanted {
        let at = fields
            .iter()
            .position(|forms| forms.iter().any(|field| starts_a_word(field, word)))?;
        best = best.max(at as u8);
    }
    Some(best)
}

pub fn match_ranges(text: &str, query: &str) -> Vec<std::ops::Range<usize>> {
    let wanted: Vec<String> = words(query).collect();
    let mut out = Vec::new();
    let mut start = None;
    let push = |begin: usize, end: usize, out: &mut Vec<std::ops::Range<usize>>| {
        let word = text[begin..end].to_lowercase();
        if let Some(found) = wanted
            .iter()
            .filter(|w| word.starts_with(w.as_str()))
            .map(|w| w.len())
            .max()
        {
            let mut cut = begin;
            let mut seen = 0;
            for (offset, c) in text[begin..end].char_indices() {
                if seen >= found {
                    break;
                }
                seen += c.to_lowercase().map(char::len_utf8).sum::<usize>();
                cut = begin + offset + c.len_utf8();
            }
            out.push(begin..cut);
        }
    };
    for (at, c) in text.char_indices() {
        let word_char = c.is_alphanumeric() || "⌘⌥⇧⌃".contains(c);
        match (word_char, start) {
            (true, None) => start = Some(at),
            (false, Some(begin)) => {
                push(begin, at, &mut out);
                start = None;
            }
            _ => {}
        }
    }
    if let Some(begin) = start {
        push(begin, text.len(), &mut out);
    }
    for word in wanted.iter().filter(|w| w.chars().any(crate::i18n::is_cjk)) {
        for (at, found) in text.match_indices(word.as_str()) {
            let range = at..at + found.len();
            if !out
                .iter()
                .any(|known| known.start < range.end && range.start < known.end)
            {
                out.push(range);
            }
        }
    }
    out.sort_by_key(|range| range.start);
    out
}

pub fn keyword_note(row: &Row, query: &str) -> Option<(String, Vec<std::ops::Range<usize>>)> {
    let wanted: Vec<String> = words(query).collect();
    if wanted.is_empty() {
        return None;
    }
    let [title, section, pane, _, _] = row_fields(row);
    let shown: Vec<&str> = [title, section, pane].into_iter().flatten().collect();
    let covered = wanted
        .iter()
        .all(|word| shown.iter().any(|field| starts_a_word(field, word)));
    if covered {
        return None;
    }
    let phrases = crate::settings::keyword_phrases::phrases(row.id)?;
    let phrase = phrases.iter().find(|phrase| {
        wanted.iter().any(|word| {
            !shown.iter().any(|field| starts_a_word(field, word)) && starts_a_word(phrase, word)
        })
    })?;
    let ranges = match_ranges(phrase, query);
    let prefix = crate::i18n::t("Also called \u{201c}");
    let shift = prefix.len();
    Some((
        format!("{prefix}{phrase}\u{201d}"),
        ranges
            .into_iter()
            .map(|range| range.start + shift..range.end + shift)
            .collect(),
    ))
}

pub fn matches(row: &Row, query: &str) -> bool {
    query.trim().is_empty() || tier(row, query).is_some()
}

pub fn search(query: &str, settings: &Settings) -> Vec<&'static Row> {
    search_in(query, settings, &System::default())
}

type RowWords = [Vec<String>; 5];

fn row_words_in(locale: crate::i18n::Locale) -> Vec<RowWords> {
    ROWS.iter()
        .map(|row| {
            row_texts(row).map(|field| {
                let mut found: Vec<String> = words(field).collect();
                if let Some(local) = crate::i18n::lookup(locale, field) {
                    found.extend(words(local));
                }
                found
            })
        })
        .collect()
}

fn row_words() -> &'static [RowWords] {
    static ENGLISH: std::sync::OnceLock<Vec<RowWords>> = std::sync::OnceLock::new();
    static RUSSIAN: std::sync::OnceLock<Vec<RowWords>> = std::sync::OnceLock::new();
    static CHINESE: std::sync::OnceLock<Vec<RowWords>> = std::sync::OnceLock::new();
    match crate::i18n::active() {
        crate::i18n::Locale::English => {
            ENGLISH.get_or_init(|| row_words_in(crate::i18n::Locale::English))
        }
        crate::i18n::Locale::Russian => {
            RUSSIAN.get_or_init(|| row_words_in(crate::i18n::Locale::Russian))
        }
        crate::i18n::Locale::SimplifiedChinese => {
            CHINESE.get_or_init(|| row_words_in(crate::i18n::Locale::SimplifiedChinese))
        }
    }
}

fn tier_of(fields: &RowWords, wanted: &[String]) -> Option<u8> {
    if wanted.is_empty() {
        return None;
    }
    let mut best = 0u8;
    for word in wanted {
        let at = fields
            .iter()
            .position(|field| field.iter().any(|candidate| finds(candidate, word)))?;
        best = best.max(at as u8);
    }
    Some(best)
}

pub fn search_in(query: &str, settings: &Settings, system: &System) -> Vec<&'static Row> {
    let wanted: Vec<String> = words(query).collect();
    let fields = row_words();
    let mut hits: Vec<(u8, usize, &'static Row)> = ROWS
        .iter()
        .enumerate()
        .filter(|(_, row)| row.searchable_in(settings, system))
        .filter_map(|(index, row)| tier_of(&fields[index], &wanted).map(|tier| (tier, index, row)))
        .collect();
    hits.sort_by_key(|(tier, index, _)| (*tier, *index));
    hits.into_iter().map(|(_, _, row)| row).collect()
}
