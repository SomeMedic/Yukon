use super::archive::Library;
use super::pages::{Choices, Entry, Pick, label};
use super::{Draft, Panel, Row};
use std::collections::HashSet;
use yukon_ui::fieldkit::Prompt;
use yukon_ui::i18n::{t, tf};

const PAGE: usize = 20;

#[derive(Clone, Copy)]
pub(super) enum Format {
    Links,
    Markdown,
}

fn escape(text: &str) -> String {
    let mut result = String::new();
    for c in text.chars() {
        if "\\`*_[]<>!|&~#".contains(c) {
            result.push('\\');
        }
        result.push(c);
    }
    result
}

pub(super) fn render(items: &[Pick], format: Format) -> Option<String> {
    let mut lines = Vec::new();
    for pick in items {
        match (&pick.item, format) {
            (Entry::Page { url, .. }, Format::Links) => lines.push(url.clone()),
            (Entry::Page { url, title }, Format::Markdown) => {
                lines.push(format!("- [{}](<{url}>)", escape(title)));
            }
            (Entry::Note { .. }, _) => {}
        }
    }
    if matches!(format, Format::Markdown) {
        for pick in items {
            if let Entry::Note { text, .. } = &pick.item {
                if !lines.is_empty() {
                    lines.push(String::new());
                }
                lines.extend(text.lines().map(|line| format!("> {}", escape(line))));
            }
        }
    }
    (!lines.is_empty()).then(|| lines.join("\n"))
}

fn row(item: &Entry) -> Row {
    match item {
        Entry::Page { url, title } => Row::new(title.clone(), url.clone()),
        Entry::Note { text, site } => Row::new(label(text, 160), site.clone()),
    }
}

fn summary(items: impl Iterator<Item = bool>) -> String {
    let mut pages = 0;
    let mut notes = 0;
    for page in items {
        if page { pages += 1 } else { notes += 1 }
    }
    tf(
        "Links: {pages} · Notes: {notes}",
        &[("pages", &pages.to_string()), ("notes", &notes.to_string())],
    )
}

impl Draft {
    pub fn panel(&self, choices: &Choices, library: &Library, message: &str) -> Panel {
        let stamp = self.stamp;
        if let Some((_, text)) = &self.preview {
            let mut panel = Panel::new(t("Check the exact text before copying."));
            panel.rows.push(
                Row::new("", text.clone())
                    .section()
                    .button(t("Copy text"), format!("copy:{stamp}"))
                    .button(t("Edit collection"), format!("edit:{stamp}")),
            );
            return panel;
        }
        let mut panel = Panel::new(if message.is_empty() {
            t("The link list omits notes. Markdown includes the notes you select.")
        } else {
            message
        });
        panel.prompt = Some(Prompt {
            placeholder: t("Collection name").to_owned(),
            value: self.name.clone(),
            submit: format!("save:{stamp}"),
            button: if self.saved.is_some() {
                t("Save changes")
            } else {
                t("Save collection")
            }
            .to_owned(),
        });
        let mut head = Row::new(
            summary(
                self.picks
                    .iter()
                    .map(|p| matches!(p.item, Entry::Page { .. })),
            ),
            t("Saved collections keep local copies of selected links and notes."),
        )
        .section();
        if self
            .picks
            .iter()
            .any(|pick| matches!(pick.item, Entry::Page { .. }))
        {
            head = head.button(t("Preview links"), format!("links:{stamp}"));
        }
        if !self.picks.is_empty() {
            head = head.button(t("Preview Markdown"), format!("markdown:{stamp}"));
        }
        if !self.picks.is_empty() || self.saved.is_some() {
            head = head.button(t("New collection"), format!("new:{stamp}"));
        }
        panel.rows.push(head);
        for (index, pick) in self.picks.iter().enumerate() {
            panel
                .rows
                .push(row(&pick.item).button(t("Remove"), format!("remove:{stamp}:{index}")));
        }
        let chosen = self
            .picks
            .iter()
            .map(|pick| pick.item.key())
            .collect::<HashSet<_>>();
        let mut options = choices
            .available
            .iter()
            .filter(|pick| !chosen.contains(&pick.item.key()))
            .collect::<Vec<_>>();
        options.sort_by_key(|pick| !matches!(pick.item, Entry::Note { .. }));
        if !options.is_empty() {
            let page = self.page.min((options.len() - 1) / PAGE);
            let mut head =
                Row::new(t("Available tabs and notes"), options.len().to_string()).section();
            if page > 0 {
                head = head.button(t("Previous"), format!("page:{stamp}:{}", page - 1));
            }
            if page + 1 < options.len().div_ceil(PAGE) {
                head = head.button(t("Next"), format!("page:{stamp}:{}", page + 1));
            }
            panel.rows.push(head);
            for pick in options.into_iter().skip(page * PAGE).take(PAGE) {
                if let Some(key) = &pick.source {
                    let add = match pick.item {
                        Entry::Page { .. } => t("Add page"),
                        Entry::Note { .. } => t("Add note"),
                    };
                    panel
                        .rows
                        .push(row(&pick.item).button(add, format!("add:{stamp}:{key}")));
                }
            }
        }
        let mut saved = library.visible(&choices.blocked).peekable();
        if saved.peek().is_some() {
            panel
                .rows
                .push(Row::new(t("Saved collections"), "").section());
            for item in saved {
                panel.rows.push(
                    Row::new(
                        item.name.clone(),
                        summary(
                            item.items
                                .iter()
                                .map(|entry| matches!(entry, Entry::Page { .. })),
                        ),
                    )
                    .button(
                        t("Open collection"),
                        format!("open:{stamp}:{}", item.revision),
                    )
                    .button(
                        t("Delete collection"),
                        format!("delete:{stamp}:{}", item.revision),
                    ),
                );
            }
        }
        panel
    }
}
