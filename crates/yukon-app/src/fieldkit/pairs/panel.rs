use std::collections::hash_map::RandomState;
use std::hash::BuildHasher;
use yukon_state::model::Orientation;
use yukon_ui::fieldkit::Prompt;

use super::{BrowserState, Library, Origin, Pair, Panel, Request, Row, pair, t};

pub(super) enum Response {
    Show(Panel),
    Save(&'static str),
    Open(Pair),
}

fn description(pair: &Pair) -> String {
    let a = (pair.sizes[0] * 100.0).round() as u32;
    format!("{} · {a}% / {}%", pair.label(), 100 - a)
}

fn candidates(
    state: &BrowserState,
    origin: &Origin,
    book: &Library,
    salt: &RandomState,
) -> Vec<(u64, Pair, bool)> {
    pair::candidates(state, origin, salt, &book.owner)
        .into_iter()
        .map(|(key, mut pair)| {
            let saved = book.entries.iter().find(|saved| saved.same_pages(&pair));
            if let Some(item) = saved {
                pair.name.clone_from(&item.name)
            }
            let current = saved.map(|entry| entry.key(salt, &book.owner));
            (salt.hash_one((key, current)), pair, saved.is_some())
        })
        .collect()
}

pub(super) fn list(
    state: &BrowserState,
    origin: &Origin,
    book: &Library,
    salt: &RandomState,
    message: Option<&str>,
) -> Panel {
    let mut panel = Panel::new(message.unwrap_or_else(|| t("Save two pages from a split view. Opening a pair reuses tabs and keeps your other pages open.")));
    let active = candidates(state, origin, book, salt);
    panel.rows.push(Row::new(t("Open pairs"), "").section());
    if active.is_empty() {
        panel.rows.push(Row::new(
            t("Split two different web pages in this window."),
            t("Private pages and sensitive links are excluded."),
        ));
    }
    for (key, pair, saved) in active {
        let label = if saved {
            t("Update pair")
        } else {
            t("Save pair")
        };
        panel.rows.push(
            Row::new(pair.name.clone(), description(&pair)).button(label, format!("capture:{key}")),
        );
    }
    panel.rows.push(Row::new(t("Saved pairs"), "").section());
    let mut count = 0;
    let blocked = pair::locked_sites(state, &origin.profile);
    for pair in &book.entries {
        if pair.blocked(&blocked) {
            continue;
        }
        count += 1;
        let key = pair.key(salt, &book.owner);
        panel.rows.push(
            Row::new(pair.name.clone(), description(pair))
                .button(t("Open pair"), format!("open:{key}"))
                .button(t("Edit"), format!("edit:{key}")),
        );
    }
    if count == 0 {
        panel.rows.push(Row::new(t("No saved pairs to show."), ""))
    }
    panel
}

fn form(pair: &Pair, key: u64, new: bool) -> Panel {
    let mut panel = Panel::new(description(pair));
    panel.prompt = Some(Prompt {
        placeholder: t("Pair name").into(),
        value: pair.name.clone(),
        submit: if new {
            format!("save:{key}")
        } else {
            format!("rename:{key}")
        },
        button: if new { t("Save pair") } else { t("Rename") }.into(),
    });
    let sides = match pair.orientation {
        Orientation::Horizontal => [t("Left"), t("Right")],
        Orientation::Vertical => [t("Top"), t("Bottom")],
    };
    for (side, page) in sides.iter().zip(&pair.pages) {
        panel.rows.push(Row::new(
            *side,
            page.url.chars().take(180).collect::<String>(),
        ));
    }
    if !new {
        panel.rows.push(
            Row::new(t("Layout"), "")
                .button(t("Swap pages"), format!("swap:{key}"))
                .button(t("Rotate split"), format!("rotate:{key}"))
                .button(t("Equal sizes"), format!("equal:{key}")),
        );
    }
    let row = Row::new(t("Saved pairs"), "").button(t("Back"), "");
    panel.rows.push(if new {
        row
    } else {
        row.button(t("Delete pair"), format!("remove:{key}"))
    });
    panel
}

pub(super) fn handle(
    state: &BrowserState,
    request: &Request,
    book: &mut Library,
    salt: &RandomState,
) -> Result<Response, &'static str> {
    let origin = &request.origin;
    if request.action.is_empty() {
        return Ok(Response::Show(list(state, origin, book, salt, None)));
    }
    let changed = t("The pages or saved pair changed. Reopen the list and try again.");
    let (verb, raw) = request.action.split_once(':').ok_or(changed)?;
    let key = raw.parse::<u64>().map_err(|_| changed)?;
    let name = request.input.trim();
    if matches!(verb, "save" | "rename") && !pair::valid_name(name) {
        return Err(t("Enter a pair name of 1 to 80 characters."));
    }
    if matches!(verb, "capture" | "save") {
        let (_, mut pair, _) = candidates(state, origin, book, salt)
            .into_iter()
            .find(|(id, _, _)| *id == key)
            .ok_or(changed)?;
        if verb == "capture" {
            return Ok(Response::Show(form(&pair, key, true)));
        }
        pair.name = name.to_owned();
        if !book.save(pair) {
            return Err(t("Delete an older pair before saving more than 64 pairs."));
        }
        return Ok(Response::Save(t("Pair saved on this device.")));
    }
    let index = book
        .entries
        .iter()
        .position(|pair| {
            pair.key(salt, &book.owner) == key
                && !pair.blocked(&pair::locked_sites(state, &origin.profile))
        })
        .ok_or(changed)?;
    let pair = &mut book.entries[index];
    match verb {
        "open" => return Ok(Response::Open(pair.clone())),
        "edit" => return Ok(Response::Show(form(pair, key, false))),
        "rename" => pair.name = name.to_owned(),
        "swap" => {
            pair.pages.reverse();
            pair.sizes.reverse();
        }
        "rotate" => {
            pair.orientation = match pair.orientation {
                Orientation::Vertical => Orientation::Horizontal,
                Orientation::Horizontal => Orientation::Vertical,
            }
        }
        "equal" => pair.sizes = [0.5; 2],
        "remove" => {
            let mut panel = Panel::new(t("Delete this saved pair? Open tabs will stay in place."));
            panel.rows.push(
                Row::new(pair.name.clone(), description(pair))
                    .button(t("Cancel"), "")
                    .button(t("Delete pair"), format!("delete:{key}")),
            );
            return Ok(Response::Show(panel));
        }
        "delete" => {
            book.entries.remove(index);
            return Ok(Response::Save(t("Pair deleted.")));
        }
        _ => return Err(changed),
    }
    Ok(Response::Save(t("Pair updated.")))
}
