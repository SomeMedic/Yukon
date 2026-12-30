use yukon_ui::i18n::{t, tf};

use super::{Counts, MAX_PAGES, Panel, Row, Scope, Snapshot};

fn label(scope: Scope) -> &'static str {
    match scope {
        Scope::Window => t("Whole window"),
        Scope::Tab => t("This tab"),
    }
}

pub(super) fn base(scope: Scope, home: bool, message: &str) -> Panel {
    let mut panel = Panel::new(message);
    let mut controls = Row::new(label(scope), "")
        .section()
        .button(t("Refresh"), scope.key());
    if !home {
        let other = match scope {
            Scope::Window => Scope::Tab,
            Scope::Tab => Scope::Window,
        };
        controls = controls.button(label(other), other.key());
    }
    panel.rows.push(controls);
    panel
}

fn meter(label: &str, count: u64, total: u64, source: Option<&str>) -> Row {
    if total == 0 {
        return Row::new(
            label,
            source.map_or(t("No requests yet"), |_| t("No blocked requests")),
        );
    }
    let percent = ((count * 100 + total / 2) / total) as u8;
    let suffix = source.map_or_else(
        || match percent {
            0 if count > 0 => "<1 %".to_owned(),
            100 if count < total => ">99 %".to_owned(),
            _ => format!("{percent} %"),
        },
        str::to_owned,
    );
    let mut row = Row::new(label, format!("{count} / {total} · {suffix}"));
    row.meter = Some(percent);
    row
}

fn category(label: &str, count: Option<u64>, blocked: u64, source: &str) -> Row {
    match count {
        Some(n) => meter(label, n, blocked, Some(source)),
        None => Row::new(label, tf("{list} is unavailable", &[("list", source)])),
    }
}

pub(super) fn report(scope: Scope, home: bool, snapshot: &Snapshot, c: &Counts) -> Panel {
    let mut panel = base(
        scope,
        home,
        t("Open pages only. This report keeps no request log."),
    );
    if scope == Scope::Window {
        let mut detail = tf(
            "Pages reporting: {count} / {total}",
            &[
                ("count", &c.tabs.to_string()),
                ("total", &snapshot.pages.len().to_string()),
            ],
        );
        if snapshot.limited {
            detail = tf(
                "Pages reporting: {count} · Limit: {limit}",
                &[
                    ("count", &c.tabs.to_string()),
                    ("limit", &MAX_PAGES.to_string()),
                ],
            );
        }
        panel.rows[0].detail = detail;
    }
    if c.paused > 0 {
        panel.rows.push(Row::new(
            t("Filtering paused"),
            tf(
                "Pages without filtering: {count}",
                &[("count", &c.paused.to_string())],
            ),
        ));
    }
    panel.rows.extend([
        meter(t("Blocked"), c.blocked, c.total, None),
        category(t("To tracker domains"), c.trackers, c.blocked, "EasyPrivacy"),
        category(t("To ad domains"), c.ads, c.blocked, "EasyList"),
        meter(t("Third-party requests"), c.third_blocked, c.third, None),
        Row::new(
            t("How it is counted"),
            t("uBlock shows how many requests it blocked overall and to other sites. The ad and tracker counts cover only blocked requests matching bundled domain rules. They may overlap."),
        ),
    ]);
    panel
}
