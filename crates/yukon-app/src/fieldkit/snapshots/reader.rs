use uuid::Uuid;
use yukon_ui::i18n::t;

use super::{Panel, Row, Snapshot};

const CHUNK: usize = 800;
const PER_PAGE: usize = 4;

pub(super) fn header(copy: &Snapshot) -> Row {
    let when = jiff::Timestamp::from_millisecond(copy.at)
        .map(|at| {
            at.to_zoned_datetime(jiff::tz::TimeZone::system())
                .strftime("%Y-%m-%d %H:%M")
                .to_string()
        })
        .unwrap_or_default();
    let mut detail = format!("{when} · {}", copy.url);
    if copy.truncated {
        detail.push_str(" · ");
        detail.push_str(t("Partial snapshot"));
    }
    Row::new(&copy.title, detail)
}

pub(super) fn pager(title: &str, command: &str, page: usize, pages: usize) -> Row {
    let mut row = Row::new(
        title,
        if pages > 1 {
            format!("{} / {pages}", page + 1)
        } else {
            String::new()
        },
    );
    if page > 0 {
        row = row.button(t("Previous"), format!("{command}:{}", page - 1));
    }
    if page + 1 < pages {
        row = row.button(t("Next"), format!("{command}:{}", page + 1));
    }
    row
}

fn chunks(mut text: &str) -> Vec<&str> {
    let mut result = Vec::new();
    while let Some((mut end, _)) = text.char_indices().nth(CHUNK) {
        if let Some((space, split)) = text[..end].rmatch_indices(char::is_whitespace).next()
            && space > end / 2
        {
            end = space + split.len();
        }
        result.push(&text[..end]);
        text = &text[end..];
    }
    if !text.is_empty() {
        result.push(text);
    }
    result
}

pub(super) fn read(id: Uuid, copy: &Snapshot, page: usize, message: &str) -> Panel {
    let mut panel = Panel::new(message);
    panel.rows.push(
        header(copy)
            .button(t("Back"), "")
            .button(t("Compare"), format!("compare:{id}:0"))
            .button(t("Delete"), format!("remove:{id}")),
    );
    let parts = chunks(&copy.text);
    let pages = parts.len().div_ceil(PER_PAGE);
    let page = page.min(pages.saturating_sub(1));
    for text in parts.into_iter().skip(page * PER_PAGE).take(PER_PAGE) {
        panel.rows.push(Row::new("", text));
    }
    if pages > 1 {
        panel.rows.push(pager(
            t("Offline snapshot"),
            &format!("read:{id}"),
            page,
            pages,
        ));
    }
    panel
}

fn changed<'a>(before: &'a str, after: &'a str) -> (&'a str, &'a str) {
    let prefix = before
        .split_inclusive('\n')
        .zip(after.split_inclusive('\n'))
        .take_while(|(a, b)| a == b)
        .map(|(line, _)| line.len())
        .sum::<usize>();
    let (before, after) = (&before[prefix..], &after[prefix..]);
    let suffix = before
        .split_inclusive('\n')
        .rev()
        .zip(after.split_inclusive('\n').rev())
        .take_while(|(a, b)| a == b)
        .map(|(line, _)| line.len())
        .sum::<usize>();
    (
        &before[..before.len() - suffix],
        &after[..after.len() - suffix],
    )
}

pub(super) fn compare(id: Uuid, copy: &Snapshot, current: &Snapshot, page: usize) -> Panel {
    let partial = copy.truncated || current.truncated;
    let same = copy.text == current.text;
    let mut panel = Panel::new(match (same, partial) {
        (true, false) => t("The page text is unchanged."),
        (true, true) => t("The captured text matches. Only part of the page was compared."),
        (false, false) => t("Text changed. The differing section is shown below."),
        (false, true) => t("Text differs. Only part of the page was compared."),
    });
    panel.rows.push(
        header(copy)
            .button(t("Back"), "")
            .button(t("Read offline"), format!("read:{id}:0")),
    );
    if !same {
        let (old, new) = changed(&copy.text, &current.text);
        let (old, new) = (chunks(old), chunks(new));
        let count = PER_PAGE / 2;
        let pages = old.len().max(new.len()).div_ceil(count);
        let page = page.min(pages.saturating_sub(1));
        for (label, parts) in [(t("Saved text"), old), (t("Current text"), new)] {
            let mut section = parts.into_iter().skip(page * count).take(count);
            panel
                .rows
                .push(Row::new(label, section.next().unwrap_or("—")));
            for text in section {
                panel.rows.push(Row::new("", text));
            }
        }
        if pages > 1 {
            panel
                .rows
                .push(pager(t("Compare"), &format!("compare:{id}"), page, pages));
        }
    }
    panel
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pagination_preserves_characters_and_limits_rows() {
        for sample in ["Яйцо 你好🙂 \n", "が", "x", "a\u{2003}"] {
            for length in [1, CHUNK - 1, CHUNK, CHUNK + 1, CHUNK * PER_PAGE + 1] {
                let text = sample.repeat(length);
                let pieces = chunks(&text);
                assert_eq!(pieces.concat(), text);
                assert!(pieces.iter().all(|p| p.chars().count() <= CHUNK));
            }
        }
    }

    #[test]
    fn compare_trims_only_the_common_outside_paragraphs() {
        assert_eq!(changed("a\nb\nc", "a\nz\nc"), ("b\n", "z\n"));
        assert_eq!(changed("а\nб\nв", "а\nв"), ("б\n", ""));
        assert_eq!(changed("a\nc", "a\nb\nc"), ("", "b\n"));
        assert_eq!(changed("a\nb\na", "a\na\nb"), ("b\na", "a\nb"));
    }
}
