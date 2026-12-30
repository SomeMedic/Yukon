use std::cmp::Reverse;

use yukon_state::omnibox::url::host_of;
use yukon_ui::fieldkit::Preview;
use yukon_ui::i18n::{Locale, active, tf};

use super::pixels::{DISPLAY, Difference, Image, TOLERANCE};
use super::{AppCoordinator, Error, Origin, Panel, Record, Row, Sample, capture, t};

const PAGE: usize = 8;

fn preview(title: &str, detail: String, image: &Image) -> Preview {
    Preview {
        title: title.into(),
        detail,
        width: image.width,
        height: image.height,
        bgra: image.bgra.clone(),
    }
}

fn shot(title: &str, sample: &Sample) -> Preview {
    let image = &sample.image;
    let host = sample.host.chars().take(64).collect::<String>();
    preview(
        title,
        format!("{host} · {} × {}", image.width, image.height),
        image,
    )
}

fn metrics(changes: &Difference) -> String {
    let count = changes.changed;
    let total = changes.image.bgra.len() / 4;
    let percent = 100.0 * count as f64 / total as f64;
    let number = if count > 0 && percent < 0.01 {
        "<0.01".to_string()
    } else if count < total && percent > 99.99 {
        ">99.99".to_string()
    } else {
        format!("{percent:.2}")
    };
    let number = if active() == Locale::Russian {
        number.replace('.', ",")
    } else {
        number
    };
    format!("{number}% · {count} / {total} px")
}

fn results(panel: &mut Panel, saved: &Record) {
    let id = saved.revision;
    let notice = tf(
        "Yukon compares previews up to {size} pixels on the longer side.",
        &[("size", &DISPLAY.to_string())],
    );
    panel.previews.push(shot(t("Before"), &saved.before));
    let controls = if let Some(pair) = &saved.comparison {
        let changes = &pair.changes;
        panel.previews.push(shot(t("After"), &pair.after));
        panel
            .previews
            .push(preview(t("Changes"), metrics(changes), &changes.image));
        panel.message = if changes.changed == 0 {
            t("No visible changes at this threshold.").into()
        } else {
            t("Changed pixels appear in red with a yellow outline.").into()
        };
        let (threshold, button) = if changes.exact {
            (1, t("Ignore minor differences"))
        } else {
            (TOLERANCE, t("All shades"))
        };
        Row::new(
            t("Difference threshold"),
            format!("{threshold} / 255 · {notice}"),
        )
        .button(button, format!("threshold/{id}"))
        .button(t("Use after as baseline"), format!("promote/{id}"))
    } else {
        panel.message = t("Update the page and compare it again, or choose another tab.").into();
        Row::new(
            t("Baseline"),
            format!("{} {notice}", t("Kept in memory for this profile only.")),
        )
    };
    panel
        .rows
        .push(controls.section().button(t("Reset"), format!("reset/{id}")));
}

pub(super) fn render(
    app: &AppCoordinator,
    origin: &Origin,
    saved: Option<&Record>,
    start: usize,
    error: Option<Error>,
) -> Panel {
    let mut panel = Panel::new(t(
        "Pick a baseline. Yukon briefly shows the tab to capture its visible area.",
    ));
    if let Some(record) = saved {
        results(&mut panel, record);
    }
    let browser = app.shown_state();
    let mut pages = browser
        .view_tabs(origin.window.as_str(), Some(&origin.profile))
        .into_iter()
        .enumerate()
        .filter_map(|(index, tab)| {
            Some((tab, index + 1, capture::target(app, &browser, origin, tab)?))
        })
        .collect::<Vec<_>>();
    pages.sort_by_key(|(tab, _, _)| {
        (
            saved.is_some_and(|s| s.before.tab != tab.id),
            Reverse(tab.last_active_at),
        )
    });
    let count = pages.len();
    let start = if start < count { start } else { 0 };
    if pages.is_empty() {
        let hint = t("Open a regular Chromium page in this window and wait for it to load.");
        if saved.is_none() {
            panel.message = hint.to_string();
        } else {
            panel.rows.push(Row::new(hint, ""));
        }
    }
    for (tab, index, key) in pages.into_iter().skip(start).take(PAGE) {
        let host = host_of(&tab.url);
        let title = tab.own_title();
        let label = if title.trim().is_empty() || title.starts_with("http") {
            host.as_str()
        } else {
            title.trim()
        };
        let detail = if saved.is_some_and(|s| s.before.tab == tab.id) {
            format!("{} · #{index} · {host}", t("Baseline"))
        } else {
            format!("#{index} · {host}")
        };
        let mut row = Row::new(label.chars().take(80).collect::<String>(), detail);
        if let Some(saved) = saved {
            let id = saved.revision;
            row = row
                .button(t("Compare"), format!("compare/{id}/{key}"))
                .button(t("New baseline"), format!("baseline/{id}/{key}"));
        } else {
            row = row.button(t("Set baseline"), format!("baseline/0/{key}"));
        }
        panel.rows.push(row);
    }
    if count > PAGE {
        let end = (start + PAGE).min(count);
        let next = if end == count { 0 } else { end };
        panel.rows.push(
            Row::new(format!("{}–{end} / {count}", start + 1), "")
                .button(t("More tabs"), format!("list/{next}")),
        );
    }
    if let Some(problem) = error {
        panel.message = match problem {
            Error::Busy => t("Another comparison is in progress. Try again shortly.").into(),
            Error::Changed => t("The tab or baseline changed. Choose it again.").into(),
            Error::Failed => {
                t("Could not capture this view. Try a smaller window or reload the page.").into()
            }
            Error::Size(w, h) => tf(
                "Restore the viewport to {size} pixels or set a new baseline.",
                &[("size", &format!("{w} × {h}"))],
            ),
        };
    }
    panel
}
