use std::collections::hash_map::RandomState;
use std::hash::BuildHasher;
use std::time::Duration;

use yukon_engine::EngineTabId;
use yukon_state::model::PageEngine;
use yukon_state::omnibox::url::clean_url;
use yukon_state::tabs::Tab;
use yukon_state::windows::WindowKind;
use yukon_state::{BrowserState, ProfileId, TabId, WindowId};
use yukon_ui::i18n::t;

use super::{Origin, Panel, Row, Tool, marker, valid};
use crate::coordinator::AppCoordinator;
use crate::page_world::{PageWorld, evaluate_in_world};
use format::Format;

mod format;
mod menu;
#[cfg(test)]
mod tests;

const SCRIPT: &str = include_str!("cite/page.js");
const PAGE: usize = 6;
const WORLD: PageWorld = PageWorld {
    name: "Yukon Citation",
    deadline: Duration::from_secs(2),
};

#[derive(Default)]
pub(super) struct State {
    tokens: RandomState,
    serial: u64,
}

pub(super) fn clear(state: &mut State, _remove: impl Fn(&ProfileId) -> bool) {
    *state = State::default();
}

fn changed() -> &'static str {
    t("The page or selection changed. Select the text again.")
}

fn select() -> &'static str {
    t("Select up to 8,192 characters of visible text outside forms and editable fields.")
}

fn copied() -> &'static str {
    t("Quote copied with source.")
}

fn date() -> String {
    format!(
        "{} UTC",
        crate::report_local::utc_day(yukon_state::store::now_ms())
    )
}

struct Source {
    tab: TabId,
    window: WindowId,
    profile: ProfileId,
    engine: EngineTabId,
    token: u64,
    url: String,
    title: String,
    link: String,
}

impl Source {
    fn new(app: &AppCoordinator, state: &BrowserState, tab: &Tab) -> Option<Self> {
        let window = state.window(tab.window_id.as_str())?;
        if window.kind != WindowKind::Main
            || tab.live.account.is_some()
            || !marker::readable(tab, &window.profile_id)
            || yukon_state::engines::page_engine_of(state, tab) != PageEngine::Chromium
        {
            return None;
        }
        let created = state.profile(tab.profile_id.as_str())?.created_at;
        let engine = app.engine_tab(&tab.id)?;
        let document = app.bridge.lock().readers.document(&tab.id);
        let cleaned = url::Url::parse(&clean_url(&tab.url)).ok()?;
        if cleaned.as_str().contains(['<', '>', '\\']) || cleaned.fragment().is_some() {
            return None;
        }
        let title = format::title(&tab.title, cleaned.host_str()?);
        let link = cleaned.into();
        let token = app.fieldkit.cite.lock().tokens.hash_one((
            &tab.id,
            &tab.window_id,
            &tab.profile_id,
            created,
            tab.profile_generation,
            engine,
            document,
            tab.page.nav_seq,
            &tab.url,
            &title,
        ));
        Some(Self {
            tab: tab.id.clone(),
            window: tab.window_id.clone(),
            profile: tab.profile_id.clone(),
            engine,
            token,
            url: tab.url.clone(),
            title,
            link,
        })
    }

    fn stamp(&self, app: &AppCoordinator) -> Option<u64> {
        let state = app.shown_state();
        let current = Self::new(app, &state, state.tab(self.tab.as_str())?)?;
        if self.token != current.token || state.focus_order.first() != Some(&self.window) {
            return None;
        }
        marker::checked_stamp(app, &self.tab, &self.profile)
    }

    fn digest(&self, app: &AppCoordinator, text: &str) -> u64 {
        app.fieldkit.cite.lock().tokens.hash_one((self.token, text))
    }

    async fn read(&self, app: &AppCoordinator) -> Result<String, &'static str> {
        let stamp = self.stamp(app).ok_or_else(changed)?;
        let engine = app.engine().ok_or_else(changed)?;
        let script = format!("({SCRIPT})({})", serde_json::json!(&self.url));
        let serial = {
            let mut state = app.fieldkit.cite.lock();
            state.serial = state.serial.wrapping_add(1);
            state.serial
        };
        let (value, _) =
            evaluate_in_world(engine.as_ref(), self.engine, None, WORLD, &script).await;
        if self.stamp(app) != Some(stamp) || app.fieldkit.cite.lock().serial != serial {
            return Err(changed());
        }
        value
            .as_ref()
            .and_then(|v| v.as_str())
            .and_then(format::selection)
            .ok_or_else(select)
    }

    fn copy(&self, app: &AppCoordinator, format: Format, text: &str) {
        app.copy_text(format::render(
            format,
            &self.title,
            &self.link,
            &date(),
            text,
        ));
    }

    fn preview(&self, app: &AppCoordinator, text: &str) -> Panel {
        let mut panel = Panel::new(t("Quote preview"));
        let digest = self.digest(app, text);
        panel
            .rows
            .push(Row::new(self.title.clone(), self.link.clone()));
        panel.rows.push(
            Row::new(text, date())
                .button(t("Copy quote"), format!("plain:{}:{digest}", self.token))
                .button(t("Markdown"), format!("md:{}:{digest}", self.token)),
        );
        panel
            .rows
            .push(Row::new(t("Open tabs"), "").button(t("Back"), ""));
        panel
    }
}

fn list(sources: &[Source], page: usize, message: &str) -> Panel {
    let mut panel = Panel::new(message);
    let mut head = Row::new(t("Open tabs"), sources.len().to_string()).section();
    let page = page.min(sources.len().saturating_sub(1) / PAGE);
    if page > 0 {
        head = head.button(t("Previous"), format!("tabs:{}", page - 1));
    }
    if page + 1 < sources.len().div_ceil(PAGE) {
        head = head.button(t("Next"), format!("tabs:{}", page + 1));
    }
    panel.rows.push(head);
    if sources.is_empty() {
        panel.rows.push(Row::new(
            t("Open a website in this window and select some text."),
            "",
        ));
    }
    for source in sources.iter().skip(page * PAGE).take(PAGE) {
        let address = source.link.split('?').next().unwrap_or_default();
        panel.rows.push(
            Row::new(source.title.clone(), address)
                .button(t("Preview quote"), format!("preview:{}", source.token)),
        );
    }
    panel
}

async fn handle(
    app: &AppCoordinator,
    origin: &Origin,
    action: &str,
) -> Result<Panel, &'static str> {
    let state = app.shown_state();
    let mut tabs = state.view_tabs(origin.window.as_str(), Some(&origin.profile));
    tabs.sort_by_key(|t| std::cmp::Reverse(t.last_active_at));
    let sources: Vec<_> = tabs
        .into_iter()
        .filter(|t| t.window_id == origin.window && t.profile_id == origin.profile)
        .filter_map(|t| Source::new(app, &state, t))
        .collect();
    let parts: Vec<_> = action.split(':').collect();
    let initial = t("Select text on a website, then preview the quote here.");
    let (token, copy) = match parts.as_slice() {
        [""] => return Ok(list(&sources, 0, initial)),
        ["tabs", page] => {
            return Ok(list(
                &sources,
                page.parse().map_err(|_| changed())?,
                initial,
            ));
        }
        ["preview", token] => (token, None),
        [mode @ ("plain" | "md"), token, digest] => {
            let mode = if *mode == "plain" {
                Format::Plain
            } else {
                Format::Markdown
            };
            (
                token,
                Some((mode, digest.parse::<u64>().map_err(|_| changed())?)),
            )
        }
        _ => return Err(changed()),
    };
    let token = token.parse::<u64>().map_err(|_| changed())?;
    let source = sources
        .iter()
        .find(|s| s.token == token)
        .ok_or_else(changed)?;
    let text = source.read(app).await?;
    if !valid(&app.shown_state(), origin) {
        return Err(changed());
    }
    let Some((format, expected)) = copy else {
        return Ok(source.preview(app, &text));
    };
    if source.digest(app, &text) != expected {
        return Err(changed());
    }
    source.copy(app, format, &text);
    Ok(list(&sources, 0, copied()))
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
    handle(app, &origin, action)
        .await
        .unwrap_or_else(|message| {
            let mut panel = Panel::new(message);
            panel
                .rows
                .push(Row::new(t("Open tabs"), "").button(t("Back"), ""));
            panel
        })
}
