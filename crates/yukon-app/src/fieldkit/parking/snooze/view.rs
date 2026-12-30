use super::*;

pub(super) fn list(
    state: &BrowserState,
    origin: &Origin,
    zone: &TimeZone,
    selection: &str,
    saved: usize,
    open: usize,
    message: &str,
) -> Option<Panel> {
    let (window, profile) = (&origin.window, &origin.profile);
    if !available(state, window, profile) {
        return None;
    }
    let mut panel = Panel::new(message);
    let mut chosen = Vec::new();
    if !selection.is_empty() {
        let picked = selected(state, origin, selection)?;
        chosen = picked.into_iter().map(key).collect();
        panel.rows.push(
            Row::new(t("Selected tabs"), chosen.len().to_string())
                .button(t("Choose time"), format!("time:{selection}"))
                .button(t("Clear selection"), ""),
        );
    }
    let shelf = Shelf::load(state)?;
    let mut sleeping = shelf
        .entries
        .iter()
        .filter(|e| {
            e.owned_by(state, profile) && crate::fieldkit::timeline::eligible(&e.closed.tab.url)
        })
        .filter_map(|e| Some((e.wake.as_ref()?.at, &e.closed)))
        .collect::<Vec<_>>();
    sleeping.sort_by_key(|e| e.0);
    if !sleeping.is_empty() {
        let from = section(
            &mut panel,
            t("Snoozed tabs"),
            &format!("saved:{selection}"),
            saved,
            sleeping.len(),
        );
        for (at, entry) in sleeping.into_iter().skip(from).take(PAGE) {
            let time = local_time(at, zone).unwrap_or_default();
            let tab = &entry.tab;
            let name = tab.custom_title.as_deref().unwrap_or(&tab.title);
            let name = if name.is_empty() { &tab.url } else { name };
            panel.rows.push(
                Row::new(name, format!("{time}  ·  {}", tab.url))
                    .parked()
                    .button(t("Return now"), format!("early:{}", entry.id))
                    .button(t("Keep parked"), format!("keep:{}", entry.id)),
            );
        }
    }
    let tabs = state
        .view_tabs(window.as_str(), Some(profile))
        .into_iter()
        .filter(|tab| can_snooze(state, origin, tab))
        .collect::<Vec<_>>();
    let from = section(
        &mut panel,
        t("Background tabs"),
        &format!("select:{selection}"),
        open,
        tabs.len(),
    );
    for tab in tabs.into_iter().skip(from).take(PAGE) {
        let token = key(tab);
        let mut next = chosen.clone();
        let mut row = Row::new(tab.display_title(), &tab.url);
        let label = if let Some(i) = next.iter().position(|k| k == &token) {
            next.remove(i);
            t("Deselect")
        } else if next.len() == MAX_SELECTION {
            panel.rows.push(row);
            continue;
        } else {
            next.push(token);
            t("Select")
        };
        row = row.button(label, format!("select:{}:{open}", next.join(",")));
        panel.rows.push(row);
    }
    Some(panel)
}

fn picker(tabs: &[&Tab], selection: &str, now: i64, zone: &TimeZone, error: Option<&str>) -> Panel {
    let mut panel = Panel::new(error.unwrap_or_else(|| {
        t("Use local time. If you change time zones, the return instant stays the same.")
    }));
    let mut shortcuts = Row::new(t("Return time"), tabs.len().to_string());
    if deadline("evening", "", now, zone).is_some() {
        shortcuts = shortcuts.button(t("Tonight at 18:00"), format!("evening:{selection}"));
    }
    panel
        .rows
        .push(shortcuts.button(t("Tomorrow at 09:00"), format!("tomorrow:{selection}")));
    panel.prompt = Some(Prompt {
        placeholder: t("HH:MM or YYYY-MM-DD HH:MM").to_owned(),
        value: String::new(),
        submit: format!("custom:{selection}"),
        button: t("Review").to_owned(),
    });
    panel
        .rows
        .push(Row::new(t("Selected tabs"), "").button(t("Back"), format!("select:{selection}:0")));
    for tab in tabs {
        panel.rows.push(Row::new(tab.display_title(), &tab.url));
    }
    panel
}

fn summary(tabs: &[&Tab], selection: &str, when: i64, zone: &TimeZone) -> Option<Panel> {
    let mut panel = Panel::new(t(
        "These tabs will close and return in the background. Save your work first.",
    ));
    let time = local_time(when, zone)?;
    panel.rows.push(
        Row::new(time, format!("{} · {}", t("Selected tabs"), tabs.len()))
            .button(t("Snooze"), format!("confirm:{when}:{selection}"))
            .button(t("Change time"), format!("time:{selection}"))
            .button(t("Cancel"), ""),
    );
    for tab in tabs {
        panel.rows.push(Row::new(tab.display_title(), &tab.url));
    }
    Some(panel)
}

pub(super) fn handle(
    app: &AppCoordinator,
    request: &Request,
    now: i64,
    zone: &TimeZone,
) -> Option<Panel> {
    let origin = &request.origin;
    let state = app.store.snapshot();
    let message = t(
        "Select background tabs to return later. Keep parked cancels the timer and moves a tab to Tab Parking.",
    );
    let show = |text| list(&app.store.snapshot(), origin, zone, "", 0, 0, text);
    let (action, token) = request.action.split_once(':').unwrap_or(("", ""));
    match action {
        "" => show(message),
        "saved" => {
            let (selection, page) = token.split_once(':')?;
            list(
                &state,
                origin,
                zone,
                selection,
                page.parse().ok()?,
                0,
                message,
            )
        }
        "select" => {
            let (selection, page) = token.split_once(':')?;
            list(
                &state,
                origin,
                zone,
                selection,
                0,
                page.parse().ok()?,
                message,
            )
        }
        "time" => Some(picker(
            &selected(&state, origin, token)?,
            token,
            now,
            zone,
            None,
        )),
        "evening" | "tomorrow" | "custom" => {
            let tabs = selected(&state, origin, token)?;
            if let Some(at) = deadline(action, &request.input, now, zone) {
                return summary(&tabs, token, at, zone);
            }
            let mut panel = picker(
                &tabs,
                token,
                now,
                zone,
                Some(t("Choose a future local time that occurs exactly once.")),
            );
            if action == "custom" && request.input.len() <= 32 {
                panel.prompt.as_mut()?.value = request.input.clone();
            }
            Some(panel)
        }
        "confirm" => {
            let (stamp, selection) = token.split_once(':')?;
            let at = stamp.parse().ok()?;
            if at <= now {
                return Some(picker(
                    &selected(&state, origin, selection)?,
                    selection,
                    now,
                    zone,
                    Some(t("The return time has passed. Choose another time.")),
                ));
            }
            let Some(batch) = schedule(app, origin, selection, at, now) else {
                return show(t(
                    "No tabs were snoozed. Check for unsaved work or activity.",
                ));
            };
            let mut panel = show(t(
                "Tabs snoozed. They will return without switching your active tab.",
            ))?;
            panel.rows.insert(
                0,
                Row::new(t("Return time"), local_time(at, zone)?)
                    .button(t("Undo"), format!("undo:{batch}")),
            );
            Some(panel)
        }
        "keep" | "early" | "undo" => {
            let result = app.store.edit(|base| {
                let next = change(base, origin, action, token, app.store.ids(), now)?;
                Some((next, ()))
            });
            if result.is_none() {
                return show(t(
                    "Could not change the schedule. Refresh to see the current tabs.",
                ));
            }
            app.store.flush_soon();
            start(app);
            show(if action == "keep" {
                t("Timer cancelled. Find this tab in Tab Parking.")
            } else {
                t("Tabs returned.")
            })
        }
        _ => None,
    }
}
