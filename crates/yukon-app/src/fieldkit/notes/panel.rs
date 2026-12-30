use super::*;

const LIMIT: usize = 6;

fn paginate(panel: &mut Panel, title: &str, action: &str, list: &str, count: usize) -> usize {
    let pages = count.div_ceil(LIMIT);
    let at = action
        .strip_prefix(list)
        .and_then(|tail| tail.strip_prefix(':'))
        .and_then(|index| index.parse::<usize>().ok())
        .unwrap_or_default()
        .min(pages.saturating_sub(1));
    let mut row = Row::new(
        title,
        if pages > 1 {
            format!("{} / {pages}", at + 1)
        } else {
            count.to_string()
        },
    )
    .section();
    if at > 0 {
        row = row.button(t("Previous"), format!("{list}:{}", at - 1));
    }
    if at + 1 < pages {
        row = row.button(t("Next"), format!("{list}:{}", at + 1));
    }
    panel.rows.push(row);
    at * LIMIT
}

fn note_row(note: &Note) -> Row {
    let text = note.text.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut preview: String = text.chars().take(144).collect();
    if preview.len() < text.len() {
        preview.push('…');
    }
    Row::new(preview, format!("{} · {}", note.site, note.caption()))
        .button(t("Read and edit"), format!("edit:{}", note.revision))
        .button(t("Delete"), format!("delete:{}", note.revision))
}

pub(super) fn list(book: &Book, pages: &[Page], action: &str, input: &str) -> Panel {
    let mut panel = Panel::new(t(
        "Notes stay on this device. Page notes match one address. Site notes match the whole origin.",
    ));
    let query = input.trim().to_lowercase();
    if !query.is_empty() || action.starts_with("library:") {
        let matches = book
            .notes
            .iter()
            .filter(|note| {
                query.is_empty()
                    || [&note.site, &note.label, &note.text]
                        .iter()
                        .any(|text| text.to_lowercase().contains(&query))
            })
            .collect::<Vec<_>>();
        let skip = paginate(&mut panel, t("All notes"), action, "library", matches.len());
        panel
            .rows
            .extend(matches.into_iter().skip(skip).take(LIMIT).map(note_row));
        if panel.rows.len() == 1 {
            panel.rows.push(Row::new(t("No matching notes."), ""));
        }
        panel
            .rows
            .push(Row::new("", "").button(t("Back to notes"), ""));
        return panel;
    }
    if !book.notes.is_empty() {
        panel.rows.push(
            Row::new(t("Saved notes"), book.notes.len().to_string())
                .button(t("All notes"), "library:0"),
        );
        let mut related = book
            .notes
            .iter()
            .filter_map(|note| {
                pages
                    .iter()
                    .position(|page| note.matches(page))
                    .map(|at| (at, note))
            })
            .collect::<Vec<_>>();
        if !related.is_empty() {
            related.sort_by_key(|(at, _)| *at);
            let skip = paginate(
                &mut panel,
                t("Notes for open tabs"),
                action,
                "related",
                related.len(),
            );
            panel.rows.extend(
                related
                    .into_iter()
                    .skip(skip)
                    .take(LIMIT)
                    .map(|(_, item)| note_row(item)),
            );
        }
    }
    if pages.is_empty() {
        panel.rows.push(Row::new(
            t("Open a website in this window to add a note."),
            "",
        ));
        return panel;
    }
    let skip = paginate(&mut panel, t("New note"), action, "tabs", pages.len());
    for page in pages.iter().skip(skip).take(LIMIT) {
        panel.rows.push(
            Row::new(page.label.clone(), page.site.clone())
                .button(t("This page"), format!("new:page:{}", page.key))
                .button(t("Entire site"), format!("new:site:{}", page.key)),
        );
    }
    panel
}

pub(super) fn show(
    book: &Book,
    pages: &[Page],
    action: &str,
    input: &str,
) -> Result<Panel, &'static str> {
    let (kind, key) = action.split_once(':').unwrap_or_default();
    let (note, save) = match kind {
        "new" => (
            draft(key, pages).ok_or_else(|| t("The tab changed. Choose a page again."))?,
            key.to_owned(),
        ),
        "edit" | "delete" => {
            let at = book.position(key).ok_or_else(|| {
                t("This note changed in another window. Reopen it before saving.")
            })?;
            let note = &book.notes[at];
            if kind == "delete" {
                let mut panel = Panel::new(t("Delete this note from this device?"));
                panel.rows.push(
                    Row::new(
                        note.site.clone(),
                        note.text.chars().take(144).collect::<String>(),
                    )
                    .button(t("Cancel"), "")
                    .button(t("Delete note"), format!("remove:{}", note.revision)),
                );
                return Ok(panel);
            }
            (note.clone(), format!("update:{}", note.revision))
        }
        _ => return Ok(list(book, pages, action, input)),
    };
    let mut panel = Panel::new(format!("{} · {}", note.site, note.caption()));
    panel.editor = Some(Editor {
        text: note.text,
        save,
    });
    Ok(panel)
}
