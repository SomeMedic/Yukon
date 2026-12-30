use std::collections::{HashMap, HashSet, hash_map::RandomState};
use std::sync::Arc;

use futures::lock::Mutex;
use uuid::Uuid;
use yukon_state::{Action, NewTab, ProfileId, TabId, WindowId};
use yukon_ui::i18n::t;

use super::{Origin, Panel, Row, Tool, valid};
use crate::coordinator::AppCoordinator;
use archive::{Change, Color, Library, Mark, Owner, library};
pub(super) use page::observe;
use page::{Jump, Source};

mod archive;
mod page;
#[cfg(test)]
mod tests;

const PAGE: usize = 6;
const COLORS: [Color; 4] = [Color::Yellow, Color::Green, Color::Blue, Color::Pink];

#[derive(Default)]
pub(super) struct State {
    disk: Arc<Mutex<()>>,
    books: HashMap<Owner, Arc<Library>>,
    tokens: RandomState,
    visible: HashMap<TabId, (ProfileId, u64)>,
    jumps: HashMap<TabId, Jump>,
    queued: HashSet<TabId>,
    installed: HashMap<TabId, (ProfileId, String)>,
    serial: u64,
}

pub(super) fn clear(state: &mut State, remove: impl Fn(&ProfileId) -> bool) {
    state.books.retain(|owner, _| !remove(&owner.profile));
    state.visible.retain(|_, (profile, _)| !remove(profile));
    state.installed.retain(|_, (profile, _)| !remove(profile));
    state.jumps.retain(|_, jump| !remove(&jump.owner.profile));
}

impl Color {
    fn label(self) -> &'static str {
        match self {
            Self::Yellow => t("Yellow"),
            Self::Green => t("Green"),
            Self::Blue => t("Blue"),
            Self::Pink => t("Pink"),
        }
    }

    fn parse(value: &str) -> Option<Self> {
        COLORS.get(value.parse::<usize>().ok()?).copied()
    }
}

fn palette(row: Row, action: &str) -> Row {
    COLORS.iter().enumerate().fold(row, |row, (i, color)| {
        row.highlight(color.label(), format!("{action}:{i}"), i)
    })
}

fn heading(title: &str, action: &str, page: usize, total: usize) -> Row {
    let count = total.div_ceil(PAGE);
    let mut row = Row::new(title, total.to_string()).section();
    if page > 0 {
        row = row.button(t("Previous"), format!("{action}:{}", page - 1));
    }
    if page + 1 < count {
        row = row.button(t("Next"), format!("{action}:{}", page + 1));
    }
    row
}

fn summary(mark: &Mark) -> Row {
    let excerpt = mark
        .anchor
        .text
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    let address = mark.url.split('?').next().unwrap_or_default();
    Row::new(
        excerpt.chars().take(180).collect::<String>(),
        format!(
            "{} · {}",
            mark.color.label(),
            address.chars().take(120).collect::<String>()
        ),
    )
}

pub(super) fn readable(tab: &yukon_state::tabs::Tab, profile: &ProfileId) -> bool {
    page::ready(tab, profile) && archive::allowed(&tab.url)
}

pub(super) fn checked_stamp(app: &AppCoordinator, tab: &TabId, profile: &ProfileId) -> Option<u64> {
    let owner = Owner::from(&app.shown_state(), profile)?;
    Some(Source::current(app, tab, &owner)?.token(app))
}

fn panel(
    app: &AppCoordinator,
    window: &WindowId,
    owner: &Owner,
    book: &Library,
    message: &str,
    saved: usize,
    tabs: usize,
) -> Panel {
    let mut panel = Panel::new(message);
    let saved = saved.min(book.marks.len().saturating_sub(1) / PAGE);
    panel.rows.push(heading(
        t("Saved highlights"),
        "saved",
        saved,
        book.marks.len(),
    ));
    for mark in book.marks.iter().skip(saved * PAGE).take(PAGE) {
        let id = mark.id;
        panel.rows.push(
            summary(mark)
                .button(t("Go to highlight"), format!("go:{id}"))
                .button(t("Change color"), format!("color:{id}"))
                .button(t("Delete"), format!("remove:{id}")),
        );
    }
    let browser = app.shown_state();
    let mut pages = browser.view_tabs(window.as_str(), Some(&owner.profile));
    pages.retain(|tab| tab.window_id == *window && readable(tab, &owner.profile));
    pages.sort_by_key(|tab| std::cmp::Reverse(tab.last_active_at));
    let tabs = tabs.min(pages.len().saturating_sub(1) / PAGE);
    panel
        .rows
        .push(heading(t("Open tabs"), "tabs", tabs, pages.len()));
    if pages.is_empty() {
        panel.rows.push(Row::new(
            t("Open a website in this window and select some text."),
            "",
        ));
    }
    for tab in pages.into_iter().skip(tabs * PAGE).take(PAGE) {
        let Some(source) = Source::current(app, &tab.id, owner) else {
            continue;
        };
        let address = source.url.split('?').next().unwrap_or_default();
        let title = tab.own_title();
        let title = if title.trim().is_empty() || title.starts_with("http") {
            address
        } else {
            &title
        };
        let row = Row::new(
            title.chars().take(96).collect::<String>(),
            address.chars().take(120).collect::<String>(),
        );
        panel
            .rows
            .push(palette(row, &format!("save:{}", source.token(app))));
    }
    panel
}

fn follow(app: &AppCoordinator, origin: &Origin, owner: Owner, mark: &Mark) -> Option<()> {
    let browser = app.shown_state();
    if !valid(&browser, origin)
        || browser.focus_order.first() != Some(&origin.window)
        || !archive::allowed(&mark.url)
    {
        return None;
    }
    let tab = browser
        .view_tabs(origin.window.as_str(), Some(&owner.profile))
        .into_iter()
        .filter(|tab| tab.url == mark.url && tab.window_id == origin.window)
        .max_by_key(|tab| tab.last_active_at)
        .and_then(|tab| Source::current(app, &tab.id, &owner));
    let target = if let Some(source) = tab {
        app.dispatch_action(Action::ActivateTab {
            tab: source.tab.clone(),
        })
        .ok()?;
        source.tab
    } else {
        app.dispatch_action(Action::NewTab {
            window: origin.window.clone(),
            tab: NewTab {
                url: Some(mark.url.clone()),
                require_profile: Some(owner.profile.clone()),
                ..NewTab::default()
            },
        })
        .ok()?
        .tab?
    };
    {
        let mut state = app.fieldkit.marker.lock();
        state.visible.remove(&target);
        state.jumps.insert(
            target,
            Jump {
                owner,
                url: mark.url.clone(),
                id: mark.id,
            },
        );
    }
    observe(app, &app.shown_state());
    app.mark_dirty();
    Some(())
}

fn changed() -> &'static str {
    t("The page changed. Go back and select it again.")
}

async fn handle(app: &AppCoordinator, origin: Origin, action: &str) -> Result<Panel, &'static str> {
    let window = &origin.window;
    let owner = Owner::from(&app.shown_state(), &origin.profile).ok_or_else(changed)?;
    let mut book = library(app, &owner, None).await?;
    if !valid(&app.shown_state(), &origin) {
        return Err(changed());
    }
    let mut message = t(
        "Select text on a website, then choose a color next to its tab. Highlights are saved in this profile.",
    );
    let mut saved = 0;
    let mut tabs = 0;
    let parts: Vec<_> = action.split(':').collect();
    let mut edit = None;
    match parts.as_slice() {
        [""] => {}
        ["saved", page] => saved = page.parse().map_err(|_| changed())?,
        ["tabs", page] => tabs = page.parse().map_err(|_| changed())?,
        ["save", token, color] => {
            let token: u64 = token.parse().map_err(|_| changed())?;
            let color = Color::parse(color).ok_or_else(changed)?;
            let browser = app.shown_state();
            let source = browser
                .view_tabs(window.as_str(), Some(&owner.profile))
                .into_iter()
                .filter(|tab| &tab.window_id == window)
                .filter_map(|tab| Source::current(app, &tab.id, &owner))
                .find(|s| s.token(app) == token)
                .ok_or_else(changed)?;
            let anchor = source.capture(app).await.ok_or_else(|| {
                t("Select up to 1,024 characters of visible text outside forms and editable fields.")
            })?;
            if !valid(&app.shown_state(), &origin) {
                return Err(changed());
            }
            let mark = Mark {
                id: Uuid::new_v4(),
                url: source.url.clone(),
                color,
                anchor,
            };
            edit = Some((source.url, Change::Save(mark)));
            message = t("Highlight saved.");
        }
        [verb, key] | [verb, key, _] => {
            let id = Uuid::parse_str(key).map_err(|_| changed())?;
            let mark = book
                .find(id)
                .ok_or_else(|| t("This highlight no longer exists."))?;
            match (*verb, parts.get(2)) {
                ("color", None) => {
                    let mut panel = Panel::new(t("Change color"));
                    panel
                        .rows
                        .push(palette(summary(mark), &format!("set:{id}")).button(t("Cancel"), ""));
                    return Ok(panel);
                }
                ("remove", None) => {
                    let mut panel = Panel::new(t("Delete this highlight?"));
                    panel.rows.push(
                        summary(mark)
                            .button(t("Cancel"), "")
                            .button(t("Delete"), format!("delete:{id}")),
                    );
                    return Ok(panel);
                }
                ("go", None) => {
                    follow(app, &origin, owner, mark).ok_or_else(changed)?;
                    return Ok(Panel::new(t("Go to highlight")));
                }
                ("set", Some(code)) => {
                    let color = Color::parse(code).ok_or_else(changed)?;
                    edit = Some((mark.url.clone(), Change::Recolor(id, color)));
                    message = t("Highlight color updated.");
                }
                ("delete", None) => {
                    edit = Some((mark.url.clone(), Change::Delete(id)));
                    message = t("Highlight deleted.");
                }
                _ => return Err(changed()),
            }
        }
        _ => return Err(changed()),
    }
    if let Some((url, change)) = edit {
        book = library(app, &owner, Some(change)).await?;
        page::refresh(app, &owner, &book, &url).await;
    }
    Ok(panel(app, window, &owner, &book, message, saved, tabs))
}

pub(super) async fn run(
    app: &AppCoordinator,
    window: &WindowId,
    profile: &ProfileId,
    _tool: Tool,
    action: &str,
    _input: &str,
) -> Panel {
    let state = app.shown_state();
    let Some(tab) = state.active_tab(window.as_str()) else {
        return Panel::new(changed());
    };
    let origin = Origin {
        window: window.clone(),
        profile: profile.clone(),
        tab: tab.id.clone(),
    };
    if !valid(&state, &origin) {
        return Panel::new(changed());
    }
    handle(app, origin, action).await.unwrap_or_else(|message| {
        let mut panel = Panel::new(message);
        panel
            .rows
            .push(Row::new(t("Saved highlights"), "").button(t("Back"), ""));
        panel
    })
}
