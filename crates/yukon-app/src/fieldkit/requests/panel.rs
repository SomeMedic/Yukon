use std::hash::RandomState;

use yukon_ui::fieldkit::Prompt;

use super::super::assets;
use super::model::{Entry, Kind, Snapshot};
use super::{PAGE, Page, Panel, Row, t};

pub(super) struct List {
    pub token: u64,
    group: &'static str,
    page: usize,
    pub detail: Option<(usize, u64, bool)>,
}

fn ms(value: Option<u32>) -> String {
    value.map_or_else(|| "—".into(), |n| format!("{n} {}", t("ms")))
}

fn groups(assets: bool) -> Vec<(&'static str, &'static str)> {
    if assets {
        assets::groups().to_vec()
    } else {
        vec![
            ("all", t("All")),
            ("errors", t("Errors")),
            ("api", "Fetch / XHR"),
            ("slow", t("≥ 1 s")),
        ]
    }
}

fn requests_summary(data: &Snapshot) -> String {
    format!(
        "{} {} · {} {} · {} {}",
        t("Requests"),
        data.rows.len(),
        t("Errors"),
        data.rows.iter().filter(|e| e.error()).count(),
        t("Loading"),
        ms(data.load)
    )
}

fn request_row(entry: &Entry, action: String) -> Row {
    let title = format!("{} · {}", entry.code(), entry.title());
    let detail = format!(
        "{} · {} · {}",
        entry.host,
        entry.kind.label(),
        ms(entry.duration)
    );
    let row = Row::new(title, detail).button(t("Details"), action);
    if entry.error() { row.parked() } else { row }
}

impl List {
    pub(super) fn new(token: u64) -> Self {
        Self {
            token,
            group: "all",
            page: 0,
            detail: None,
        }
    }

    pub(super) fn parse(action: &str, assets: bool) -> Option<Self> {
        let mut parts = action.split(':');
        let op = parts.next()?;
        let token = parts.next()?.parse().ok()?;
        let filter = parts.next()?;
        let group = groups(assets)
            .into_iter()
            .find(|&(key, _)| key == filter)?
            .0;
        let page = parts.next()?.parse::<usize>().ok()?;
        if page > 499 / PAGE {
            return None;
        }
        let detail = match op {
            "list" => None,
            "detail" | "copy" => {
                let index = parts.next()?.parse::<usize>().ok()?;
                if index >= 500 {
                    return None;
                }
                Some((index, parts.next()?.parse().ok()?, op == "copy"))
            }
            _ => return None,
        };
        parts.next().is_none().then_some(Self {
            token,
            group,
            page,
            detail,
        })
    }

    pub(super) fn preview(&self, assets: bool) -> Option<usize> {
        if assets {
            self.detail.map(|d| d.0)
        } else {
            None
        }
    }

    fn action(&self, page: usize) -> String {
        format!("list:{}:{}:{page}", self.token, self.group)
    }

    fn matches(&self, entry: &Entry, assets: bool) -> bool {
        if assets {
            return assets::matches(entry, self.group);
        }
        match self.group {
            "all" => true,
            "errors" => entry.error(),
            "api" => matches!(entry.kind, Kind::Fetch | Kind::Xhr),
            "slow" => entry.duration.is_some_and(|n| n >= 1000),
            _ => false,
        }
    }

    fn prompt(&self, assets: bool, input: &str) -> Prompt {
        let placeholder = if assets {
            t("Name, type or address")
        } else {
            t("Address, type or status")
        };
        Prompt {
            placeholder: placeholder.into(),
            button: t("Find").into(),
            value: input.into(),
            submit: self.action(0),
        }
    }

    pub(super) fn render(
        &self,
        data: &Snapshot,
        source: &Page,
        assets: bool,
        input: &str,
        keys: &RandomState,
    ) -> Panel {
        let query = input.to_lowercase();
        let hits: Vec<_> = data
            .rows
            .iter()
            .enumerate()
            .filter(|(_, row)| self.matches(row, assets) && row.matches(&query))
            .collect();
        let count = hits.len();
        let page = self.page.min(count.saturating_sub(1) / PAGE);
        let token = self.token;
        let (summary, notice) = if assets {
            (
                assets::summary(&data.rows),
                t("Document resources and load records. No extra requests."),
            )
        } else {
            (
                requests_summary(data),
                t("Page snapshot. A dash means the status is unavailable."),
            )
        };
        let mut panel = Panel::new(notice);
        if data.truncated {
            panel.message.push(' ');
            panel
                .message
                .push_str(t("Only part of this page is shown."));
        }
        panel.prompt = Some(self.prompt(assets, input));
        let host = source
            .site
            .split_once("://")
            .map_or(&source.site[..], |v| v.1);
        panel.rows.push(
            Row::new(host, summary)
                .section()
                .button(t("Refresh"), self.action(0))
                .button(t("Tabs"), "tabs:0"),
        );
        let mut filters = Row::default();
        for (group, label) in groups(assets) {
            if group == self.group {
                filters.title = if count == 0 {
                    format!("{label} · 0")
                } else {
                    format!(
                        "{label} · {}–{} / {count}",
                        page * PAGE + 1,
                        count.min((page + 1) * PAGE)
                    )
                };
            }
            filters = filters.button(label, format!("list:{token}:{group}:0"));
        }
        panel.rows.push(filters);
        if hits.is_empty() {
            panel.rows.push(Row::new(
                t("No matches"),
                t("Try another filter or refresh the snapshot."),
            ));
        }
        for (index, entry) in hits.into_iter().skip(page * PAGE).take(PAGE) {
            let action = format!(
                "detail:{token}:{}:{page}:{index}:{}",
                self.group,
                entry.digest(keys, token)
            );
            let row = if assets {
                assets::row(entry, action)
            } else {
                request_row(entry, action)
            };
            panel.rows.push(row);
        }
        if count > PAGE {
            let mut paging = Row::default();
            if page > 0 {
                paging = paging.button(t("Previous"), self.action(page - 1));
            }
            if page + 1 < count.div_ceil(PAGE) {
                paging = paging.button(t("Next"), self.action(page + 1));
            }
            panel.rows.push(paging);
        }
        panel
    }

    pub(super) fn details(
        &self,
        data: &Snapshot,
        entry: &Entry,
        assets: bool,
        copied: bool,
        input: &str,
    ) -> Panel {
        let mut panel = Panel::new(if copied {
            t("Copied the address without parameters or fragment.")
        } else {
            t("URL parameters and fragments are omitted.")
        });
        panel.prompt = Some(self.prompt(assets, input));
        let description = if assets {
            assets::description(entry)
        } else {
            entry.kind.label().into()
        };
        let mut heading = Row::new(entry.title(), description)
            .section()
            .button(t("Back"), self.action(self.page));
        if let (Some((index, digest, _)), Some(_)) = (self.detail, entry.address()) {
            heading = heading.button(
                t("Copy clean address"),
                format!(
                    "copy:{}:{}:{}:{index}:{digest}",
                    self.token, self.group, self.page
                ),
            );
        }
        panel.rows.push(heading);
        if let Some(address) = entry.address() {
            panel.rows.push(Row::new(t("Address"), address));
        }
        if assets {
            if let Some(preview) = data
                .picture
                .as_ref()
                .and_then(|image| assets::preview(entry, image))
            {
                panel.previews.push(preview);
            } else if entry.viewable {
                panel.rows.push(Row::new(
                    t("Preview unavailable"),
                    t("Yukon only uses pixels the page can read."),
                ));
            }
            if let Some(loaded) = entry.loaded {
                panel.rows.push(Row::new(
                    t("Font"),
                    if loaded { t("Loaded") } else { t("Not loaded") },
                ));
            }
        }
        if !assets || entry.duration.is_some() {
            let mut timings = vec![format!("HTTP {}", entry.code())];
            if entry.start.is_some() {
                timings.push(format!("{} {}", t("Start time"), ms(entry.start)));
            }
            timings.push(format!("{} {}", t("Duration"), ms(entry.duration)));
            if let Some(bytes) = entry.bytes {
                timings.push(format!("{} {bytes} {}", t("Transferred"), t("bytes")));
            }
            panel.rows.push(Row::new(t("Timing"), timings.join(" · ")));
        }
        panel
    }
}
