use std::cell::Cell;
use std::collections::HashMap;
use std::sync::{Arc, Weak};

use crate::scale::px;
use gpui::{
    AnyElement, App, Context, Entity, IntoElement, MouseButton, ParentElement, SharedString,
    Styled, Window, div, point, prelude::*,
};
use yukon_state::group_panel::fuzzy_score;
use yukon_state::groups::GroupColor;
use yukon_state::omnibox::url::{display_url, host_of};
use yukon_state::tab_search::TabQuery;
use yukon_state::tabs::Tab;
use yukon_state::{Action, BrowserState, EntryId, Millis, TabId, WindowId};

use crate::msg::Msg;
use crate::primitives::icons::{Icon, icon};
use crate::primitives::text_input::{InputEvent, InputStyle, TextInput, focus_input};
use crate::primitives::tokens::space;
use crate::primitives::virtual_list::{self, VirtualItem, virtual_list};
use crate::window::browser_window::BrowserWindowView;
use crate::window::chrome::Chrome;

mod filters;
mod overview;
mod results;

pub(crate) use overview::shortcuts;

pub const WIDTH: f32 = 560.0;
pub const TOP: f32 = 56.0;
pub const EDGE: f32 = space::L;
pub const ROW: f32 = 36.0;
pub const MAX_ROWS: f32 = 10.0;
pub const FIELD_ROW: f32 = 50.0;
pub const FIELD_PAD: f32 = yukon_theme::tokens::space::XL;
pub const SECTION_PAD: f32 = yukon_theme::tokens::space::S;
pub const LABEL_INSET: f32 = yukon_theme::tokens::space::ML;
pub const LABEL_PAD: f32 = yukon_theme::tokens::space::XS;
pub const URL_GAP: f32 = yukon_theme::tokens::space::XS;
pub const TITLE_LEAD: f32 = space::XXS;
pub const CLOSED_SHOWN: usize = 8;
pub const PANEL_RADIUS: f32 = yukon_theme::tokens::radius::PANEL;
pub fn title_size() -> f32 {
    crate::primitives::tokens::type_size::title()
}
pub const NO_MATCH_PAD: f32 = yukon_theme::tokens::space::XL;
const VIEWPORT_HEIGHT: f32 = ROW * MAX_ROWS + 60.0;

#[derive(Clone, Debug, PartialEq)]
pub enum RowKind {
    Tab {
        id: TabId,
        where_: Option<String>,
        current: bool,
    },
    Closed {
        id: EntryId,
        detail: String,
        group: Option<Option<GroupColor>>,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub kind: RowKind,
    pub title: String,
    pub url: String,
    pub favicon: Option<String>,
    pub icon: Option<String>,
}

impl Row {
    pub fn detail(&self) -> Option<String> {
        match &self.kind {
            RowKind::Tab {
                where_: None,
                current: true,
                ..
            } => Some("Current Tab".to_owned()),
            RowKind::Tab { where_, .. } => where_.clone(),
            RowKind::Closed { detail, .. } if !detail.is_empty() => Some(detail.clone()),
            RowKind::Closed { .. } => None,
        }
    }
}

fn snapshot_title(title: &str, custom: Option<&str>, url: &str) -> String {
    custom
        .filter(|t| !t.is_empty())
        .map(str::to_owned)
        .or_else(|| crate::window::chrome::internal_title(url).map(str::to_owned))
        .or_else(|| (!title.is_empty()).then(|| title.to_owned()))
        .unwrap_or_else(|| {
            if url.is_empty() {
                crate::i18n::t("New Tab").to_owned()
            } else {
                url.to_owned()
            }
        })
}

pub fn candidates(state: &BrowserState, window: &str) -> (Vec<Row>, Vec<Row>) {
    let Some(w) = state.window(window) else {
        return (Vec::new(), Vec::new());
    };
    let profile = w.profile_id.clone();
    let numbers: Vec<&WindowId> = state
        .window_order
        .iter()
        .filter(|id| {
            id.as_str() == window
                || state
                    .window(id.as_str())
                    .is_some_and(|w| w.kind != yukon_state::windows::WindowKind::Incognito)
        })
        .collect();
    let mut tabs: Vec<(&Tab, yukon_state::model::Millis)> =
        yukon_state::tab_share::open_tabs_by_use(state, &profile, &w.id);
    tabs.sort_by_key(|(_, used)| std::cmp::Reverse(*used));
    let open = tabs
        .into_iter()
        .map(|(t, _)| Row {
            kind: RowKind::Tab {
                id: t.id.clone(),
                where_: (t.window_id.as_str() != window).then(|| {
                    let n = numbers
                        .iter()
                        .position(|id| **id == t.window_id)
                        .map_or(0, |i| i + 1);
                    crate::i18n::tf("Window {n}", &[("n", &n.to_string())])
                }),
                current: state
                    .window(t.window_id.as_str())
                    .and_then(|w| w.active_tab_ids.get(&profile))
                    == Some(&t.id),
            },
            title: crate::window::chrome::display_title(t),
            url: t.url.clone(),
            favicon: t.favicon.clone(),
            icon: t.custom_icon.clone(),
        })
        .collect();
    let mut closed: Vec<(Millis, Row)> = state
        .closed
        .tabs
        .iter()
        .filter(|c| c.tab.profile_id == profile)
        .map(|c| {
            (
                c.closed_at,
                Row {
                    kind: RowKind::Closed {
                        id: c.id.clone(),
                        detail: String::new(),
                        group: None,
                    },
                    title: snapshot_title(&c.tab.title, c.tab.custom_title.as_deref(), &c.tab.url),
                    url: c.tab.url.clone(),
                    favicon: c.tab.favicon.clone(),
                    icon: c.tab.custom_icon.clone(),
                },
            )
        })
        .collect();
    closed.extend(state.closed.groups.iter().map(|g| {
        let first = g.tabs.first();
        (
            g.closed_at,
            Row {
                kind: RowKind::Closed {
                    id: g.id.clone(),
                    detail: crate::i18n::tf(
                        "Group · {tabs}",
                        &[("tabs", &crate::i18n::tab_count(g.tabs.len()))],
                    ),
                    group: Some(g.group.color),
                },
                title: g.group.name.clone(),
                url: first.map(|t| t.url.clone()).unwrap_or_default(),
                favicon: first.and_then(|t| t.favicon.clone()),
                icon: g.group.icon.clone(),
            },
        )
    }));
    closed.sort_by_key(|entry| std::cmp::Reverse(entry.0));
    (open, closed.into_iter().map(|(_, row)| row).collect())
}

fn row_score(query: &str, row: &Row) -> f64 {
    fuzzy_score(query, &row.title)
        .max(fuzzy_score(query, &host_of(&row.url)) * 0.9)
        .max(fuzzy_score(query, &row.url) * 0.6)
}

pub fn rank(query: &str, rows: Vec<Row>) -> Vec<Row> {
    rank_slice(query, &rows, None)
}

fn rank_slice(query: &str, rows: &[Row], limit: Option<usize>) -> Vec<Row> {
    rank_rows(query, rows.iter(), limit)
}

fn rank_rows<'a>(
    query: &str,
    rows: impl Iterator<Item = &'a Row>,
    limit: Option<usize>,
) -> Vec<Row> {
    let mut scored: Vec<_> = rows
        .filter_map(|row| {
            let score = row_score(query, row);
            (score > 0.0).then_some((score, row))
        })
        .collect();
    scored.sort_by(|a, b| b.0.total_cmp(&a.0));
    if let Some(limit) = limit {
        scored.truncate(limit);
    }
    scored.into_iter().map(|(_, row)| row.clone()).collect()
}

fn strip_order(state: &BrowserState, window: &str) -> Vec<TabId> {
    use crate::sidebar::strip_layout::{Entry, Member, strip_entries};
    let pinned = state
        .view_tabs(window, None)
        .into_iter()
        .filter(|t| t.pin.is_some())
        .map(|t| t.id.clone());
    let rest = strip_entries(state, window)
        .into_iter()
        .flat_map(|e| match e {
            Entry::Dock(_) => Vec::new(),
            Entry::Group { members, .. } => members.iter().flat_map(Member::tabs).collect(),
            Entry::Member(m) => m.tabs(),
        });
    let mut seen = std::collections::HashSet::new();
    pinned
        .chain(rest)
        .filter(|t| seen.insert(t.clone()))
        .collect()
}

pub fn strip_sections(
    state: &BrowserState,
    window: &str,
    open: &[Row],
) -> Option<Vec<(&'static str, Vec<Row>)>> {
    use yukon_state::settings::TabStripMode;
    use yukon_state::strip_mode::{ListSection, playing_in, strip_list_sections, strip_mode_of};
    let mode = strip_mode_of(state, window);
    let w = state.window(window)?;
    if mode == TabStripMode::Classic {
        return None;
    }
    let by_id: HashMap<&TabId, &Row> = open
        .iter()
        .filter_map(|r| match &r.kind {
            RowKind::Tab { id, .. } => Some((id, r)),
            RowKind::Closed { .. } => None,
        })
        .collect();
    let order: Vec<TabId> = strip_order(state, window)
        .into_iter()
        .filter(|t| by_id.contains_key(t))
        .collect();
    let genius = mode == TabStripMode::Genius;
    let playing = if genius {
        playing_in(state, window)
    } else {
        Vec::new()
    };
    let sections = strip_list_sections(
        genius,
        &order,
        &playing,
        |t| state.tab(t.as_str()).map_or(0, |t| t.last_active_at),
        w.active_tab_ids.get(&w.profile_id),
    );
    let mut out: Vec<(&'static str, Vec<Row>)> = sections
        .into_iter()
        .map(|(kind, ids)| {
            let title = match kind {
                ListSection::Playing => "Playing",
                ListSection::Recent => "Recent",
                ListSection::All => "All Tabs",
            };
            (
                title,
                ids.iter()
                    .filter_map(|t| by_id.get(t).map(|r| (*r).clone()))
                    .collect(),
            )
        })
        .collect();
    let in_strip: std::collections::HashSet<&TabId> = order.iter().collect();
    let elsewhere: Vec<Row> = open
        .iter()
        .filter(|r| !matches!(&r.kind, RowKind::Tab { id, .. } if in_strip.contains(id)))
        .cloned()
        .collect();
    if !elsewhere.is_empty() {
        out.push(("Other Windows", elsewhere));
    }
    Some(out)
}

fn first_selected_in(sections: &[(&'static str, Vec<Row>)]) -> usize {
    match sections {
        [("All Tabs", rows), ..] => rows
            .iter()
            .position(|r| matches!(r.kind, RowKind::Tab { current: true, .. }))
            .unwrap_or(0),
        _ => 0,
    }
}

pub fn first_selected(state: &BrowserState, window: &str) -> usize {
    let (open, _) = candidates(state, window);
    match strip_sections(state, window, &open).as_deref() {
        Some(sections) => first_selected_in(sections),
        None => 0,
    }
}

fn sections_from_candidates(
    state: &BrowserState,
    window: &str,
    query: &str,
    open: &[Row],
    closed: &[Row],
) -> Vec<(&'static str, Vec<Row>)> {
    let q = query.trim();
    if q.is_empty()
        && let Some(mut strip) = strip_sections(state, window, open)
    {
        let closed = closed.iter().take(CLOSED_SHOWN).cloned().collect();
        strip.push(("Recently Closed", closed));
        return strip;
    }
    let (open, closed) = if let Some(query) = TabQuery::parse(q) {
        (
            filters::matching_rows(&query, state, window, open),
            Vec::new(),
        )
    } else if q.is_empty() {
        (
            open.to_vec(),
            closed.iter().take(CLOSED_SHOWN).cloned().collect(),
        )
    } else {
        (
            rank_slice(q, open, None),
            rank_slice(q, closed, Some(CLOSED_SHOWN)),
        )
    };
    vec![("Open Tabs", open), ("Recently Closed", closed)]
}

pub fn sections(state: &BrowserState, window: &str, query: &str) -> Vec<(&'static str, Vec<Row>)> {
    let (open, closed) = candidates(state, window);
    sections_from_candidates(state, window, query, &open, &closed)
}

fn section_header_height() -> f32 {
    SECTION_PAD + 2.0 * LABEL_PAD + crate::primitives::tokens::line_height::caption()
}

fn list_key(window: &str) -> String {
    format!("search-tabs:{window}")
}

fn row_item_key(index: usize) -> SharedString {
    SharedString::from(format!("row:{index}"))
}

fn next_revision() -> u64 {
    REVISION.with(|r| {
        let next = r.get().wrapping_add(1).max(1);
        r.set(next);
        next
    })
}

type SectionList = Arc<[(&'static str, Vec<Row>)]>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum DisplayItem {
    Header(&'static str),
    Row {
        section: usize,
        offset: usize,
        index: usize,
    },
}

struct StateStamp {
    windows: Weak<yukon_state::state::WindowMap>,
    window_order: Weak<Vec<WindowId>>,
    tabs: Weak<yukon_state::state::TabMap>,
    groups: Weak<yukon_state::groups::Groups>,
    splits: Weak<yukon_state::state::SplitMap>,
    closed: Weak<yukon_state::closed::ClosedLists>,
    settings: Weak<yukon_state::settings::Settings>,
    private_site_mutes: Weak<yukon_state::state::PrivateSiteMutes>,
}

impl StateStamp {
    fn capture(state: &BrowserState) -> Self {
        Self {
            windows: Arc::downgrade(&state.windows),
            window_order: Arc::downgrade(&state.window_order),
            tabs: Arc::downgrade(&state.tabs),
            groups: Arc::downgrade(&state.groups),
            splits: Arc::downgrade(&state.splits),
            closed: Arc::downgrade(&state.closed),
            settings: Arc::downgrade(&state.settings),
            private_site_mutes: Arc::downgrade(&state.private_site_mutes),
        }
    }

    fn matches(&self, state: &BrowserState) -> bool {
        std::ptr::eq(self.windows.as_ptr(), Arc::as_ptr(&state.windows))
            && std::ptr::eq(self.window_order.as_ptr(), Arc::as_ptr(&state.window_order))
            && std::ptr::eq(self.tabs.as_ptr(), Arc::as_ptr(&state.tabs))
            && std::ptr::eq(self.groups.as_ptr(), Arc::as_ptr(&state.groups))
            && std::ptr::eq(self.splits.as_ptr(), Arc::as_ptr(&state.splits))
            && std::ptr::eq(self.closed.as_ptr(), Arc::as_ptr(&state.closed))
            && std::ptr::eq(self.settings.as_ptr(), Arc::as_ptr(&state.settings))
            && std::ptr::eq(
                self.private_site_mutes.as_ptr(),
                Arc::as_ptr(&state.private_site_mutes),
            )
    }
}

struct CachedCandidates {
    stamp: StateStamp,
    open: Vec<Row>,
    closed: Vec<Row>,
    themed: bool,
}

impl CachedCandidates {
    fn build(state: &BrowserState, window: &str, themed: bool) -> Self {
        let (open, closed) = candidates(state, window);
        Self {
            stamp: StateStamp::capture(state),
            open,
            closed,
            themed,
        }
    }
}

struct CachedSections {
    stamp: StateStamp,
    query: String,
    sections: SectionList,
    items: Arc<[DisplayItem]>,
    total: usize,
    revision: u64,
}

impl CachedSections {
    fn build(state: &BrowserState, window: &str, query: &str, cached: &CachedCandidates) -> Self {
        let trimmed = query.trim();
        let mut built =
            sections_from_candidates(state, window, trimmed, &cached.open, &cached.closed);
        if cached.themed
            && trimmed.is_empty()
            && let Some(("Open Tabs", rows)) = built.first_mut()
        {
            overview::order(state, window, rows);
        }
        let mut items = Vec::new();
        let mut total = 0usize;
        for (section, (title, rows)) in built.iter().enumerate() {
            if rows.is_empty() {
                continue;
            }
            items.push(DisplayItem::Header(title));
            for offset in 0..rows.len() {
                items.push(DisplayItem::Row {
                    section,
                    offset,
                    index: total,
                });
                total += 1;
            }
        }
        Self {
            stamp: StateStamp::capture(state),
            query: trimmed.to_owned(),
            sections: Arc::from(built),
            items: Arc::from(items),
            total,
            revision: next_revision(),
        }
    }

    fn matches(&self, state: &BrowserState, query: &str) -> bool {
        self.query == query.trim() && self.stamp.matches(state)
    }

    fn row(&self, mut index: usize) -> Option<&Row> {
        for (_, rows) in self.sections.iter() {
            if index < rows.len() {
                return Some(&rows[index]);
            }
            index -= rows.len();
        }
        None
    }

    fn scroll_estimate(&self, selected: usize) -> f32 {
        let header_h = section_header_height();
        let mut y = 0.0f32;
        for item in self.items.iter() {
            match item {
                DisplayItem::Header(_) => y += header_h,
                DisplayItem::Row { index, .. } => {
                    if *index == selected {
                        return (y + ROW - VIEWPORT_HEIGHT).max(0.0);
                    }
                    y += ROW;
                }
            }
        }
        0.0
    }
}

struct SearchCache {
    candidates: CachedCandidates,
    sections: CachedSections,
}

impl SearchCache {
    fn build(state: &BrowserState, window: &str, themed: bool) -> Self {
        let candidates = CachedCandidates::build(state, window, themed);
        let sections = CachedSections::build(state, window, "", &candidates);
        Self {
            candidates,
            sections,
        }
    }

    fn ensure(&mut self, state: &BrowserState, window: &str, query: &str) -> bool {
        if self.sections.matches(state, query) {
            return false;
        }
        if !self.candidates.stamp.matches(state) {
            self.candidates = CachedCandidates::build(state, window, self.candidates.themed);
        }
        self.sections = CachedSections::build(state, window, query, &self.candidates);
        true
    }

    fn sections(&self) -> &CachedSections {
        &self.sections
    }
}

struct Search {
    input: Entity<TextInput>,
    _blur: gpui::Subscription,
    query: String,
    selected: usize,
    needs_scroll: bool,
    cache: SearchCache,
    list: Option<bool>,
}

fn reveal_row_unclamped(vkey: &str, scroll: &gpui::ScrollHandle, selected: usize) {
    let view_height = crate::scale::points(scroll.bounds().size.height);
    if view_height <= 0.0 {
        return;
    }
    let Some(row_top) = virtual_list::item_top(vkey, &row_item_key(selected)) else {
        return;
    };
    let view_top = -crate::scale::points(scroll.offset().y);
    if let Some(target) = virtual_list::scroll_target(row_top, ROW, view_top, view_height) {
        scroll.set_offset(point(gpui::px(0.0), px(-target.max(0.0))));
    }
}

fn row_was_visible(vkey: &str, scroll: &gpui::ScrollHandle, index: usize) -> bool {
    let view_height = crate::scale::points(scroll.bounds().size.height);
    if view_height <= 0.0 {
        return false;
    }
    let Some(top) = virtual_list::item_top(vkey, &row_item_key(index)) else {
        return false;
    };
    let view_top = -crate::scale::points(scroll.offset().y);
    top + ROW > view_top && top < view_top + view_height
}

impl Search {
    fn ensure_sections(&mut self, state: &BrowserState, window: &str) -> bool {
        if self.cache.sections().matches(state, &self.query) {
            return false;
        }
        let vkey = list_key(window);
        let scroll = virtual_list::owned_scroll_handle(vkey.clone(), window);
        let was_visible = row_was_visible(&vkey, &scroll, self.selected);
        self.cache.ensure(state, window, &self.query);
        let total = self.cache.sections().total;
        if total == 0 {
            self.selected = 0;
            self.needs_scroll = false;
            scroll.set_offset(point(gpui::px(0.0), gpui::px(0.0)));
        } else if self.selected >= total {
            self.selected = total - 1;
            self.needs_scroll = true;
            if !self.cache.candidates.themed {
                let est = self.cache.sections().scroll_estimate(self.selected);
                scroll.set_offset(point(gpui::px(0.0), px(-est)));
            }
        } else if was_visible {
            self.needs_scroll = true;
        }
        true
    }
}

crate::window::forget::window_state! {
    static OPEN: HashMap<String, Search>;
}

thread_local! {
    static REVISION: Cell<u64> = const { Cell::new(0) };
}

pub fn is_open(window: &str) -> bool {
    OPEN.with(|o| o.borrow().contains_key(window))
}

#[cfg(test)]
pub(crate) fn query(window: &str) -> Option<String> {
    OPEN.with(|o| o.borrow().get(window).map(|search| search.query.clone()))
}

fn apply_filter(
    key: &str,
    input: &Entity<TextInput>,
    next: String,
    window: &mut Window,
    cx: &mut App,
) {
    input.update(cx, |field, cx| field.set_text(&next, false, cx));
    update_query(key, next);
    focus_input(input, window, cx);
    window.refresh();
}

fn update_query(key: &str, query: String) {
    OPEN.with(|o| {
        if let Some(search) = o.borrow_mut().get_mut(key) {
            let scroll = virtual_list::owned_scroll_handle(list_key(key), key);
            scroll.set_offset(point(gpui::px(0.0), gpui::px(0.0)));
            search.query = query;
            search.selected = 0;
            search.needs_scroll = false;
        }
    });
}

pub(crate) fn focus_search(key: &str, window: &mut Window, cx: &mut App) -> bool {
    let input = OPEN.with(|state| {
        state
            .borrow()
            .get(key)
            .filter(|search| search.cache.candidates.themed)
            .map(|search| search.input.clone())
    });
    if let Some(input) = input {
        focus_input(&input, window, cx);
        input.update(cx, |input, cx| input.select_all_text(cx));
        true
    } else {
        false
    }
}

pub fn close(window: &str) {
    OPEN.with(|o| o.borrow_mut().remove(window));
    virtual_list::forget(&list_key(window));
}

fn chosen_msg(row: &Row, window: &WindowId) -> Msg {
    match &row.kind {
        RowKind::Tab { id, .. } => Msg::SwitchToTab(id.clone()),
        RowKind::Closed { id, .. } => Msg::Store(Action::RestoreClosed {
            id: id.clone(),
            window: Some(window.clone()),
        }),
    }
}

pub fn open(view: &BrowserWindowView, window: &mut Window, cx: &mut Context<BrowserWindowView>) {
    let key = view.window_id.as_str().to_owned();
    if is_open(&key) {
        if let Some(input) = OPEN.with(|o| o.borrow().get(&key).map(|s| s.input.clone())) {
            focus_input(&input, window, cx);
        }
        return;
    }
    let look = view.look.p;
    let themed = view
        .layout
        .is_some_and(|layout| layout.browser_theme.is_some());
    let cache = SearchCache::build(&view.state, &key, themed);
    let first = if themed {
        overview::initial_index(&cache.sections().sections)
    } else {
        first_selected_in(&cache.sections().sections)
    };
    let initial_scroll = if themed {
        0.
    } else {
        cache.sections().scroll_estimate(first)
    };
    let vkey = list_key(&key);
    virtual_list::forget(&vkey);
    let scroll = virtual_list::owned_scroll_handle(vkey, &key);
    if initial_scroll > 0.0 {
        scroll.set_offset(point(gpui::px(0.0), px(-initial_scroll)));
    }
    let input = cx.new(|cx| {
        let mut input = TextInput::new(
            if themed {
                crate::i18n::t("Search tabs")
            } else {
                "Search Tabs"
            },
            cx,
        );
        input.set_style(
            InputStyle {
                text: look.text,
                placeholder: if themed {
                    look.text_secondary
                } else {
                    look.placeholder
                },
                caret: look.text,
                font_size: if themed {
                    yukon_theme::layout::tabs::SEARCH_LABEL
                } else {
                    title_size()
                },
                ..InputStyle::default()
            },
            cx,
        );
        input
    });
    let events_key = key.clone();
    cx.subscribe_in(
        &input,
        window,
        move |view: &mut BrowserWindowView, input, event: &InputEvent, window, cx| {
            let mut chosen: Option<Msg> = None;
            let mut closing = false;
            match event {
                InputEvent::Changed { .. } => {
                    let query = input.read(cx).text().to_owned();
                    update_query(&events_key, query);
                }
                InputEvent::Up | InputEvent::Down => {
                    let delta: i64 = if matches!(event, InputEvent::Up) {
                        -1
                    } else {
                        1
                    };
                    OPEN.with(|o| {
                        if let Some(search) = o.borrow_mut().get_mut(&events_key) {
                            let vkey = list_key(&events_key);
                            let scroll =
                                virtual_list::owned_scroll_handle(vkey.clone(), &events_key);
                            let rebuilt = search.ensure_sections(&view.state, &events_key);
                            let total = search.cache.sections().total;
                            let last = total.saturating_sub(1) as i64;
                            search.selected =
                                (search.selected as i64 + delta).clamp(0, last.max(0)) as usize;
                            if total > 0 {
                                if search.cache.candidates.themed {
                                    search.needs_scroll = true;
                                } else if search.selected == 0 {
                                    scroll.set_offset(point(gpui::px(0.0), gpui::px(0.0)));
                                    search.needs_scroll = false;
                                } else if !rebuilt
                                    && scroll.bounds().size.height > gpui::px(0.0)
                                    && virtual_list::scroll_to(
                                        &vkey,
                                        &row_item_key(search.selected),
                                    )
                                {
                                    search.needs_scroll = false;
                                } else {
                                    if scroll.bounds().size.height <= gpui::px(0.0) {
                                        let est = search
                                            .cache
                                            .sections()
                                            .scroll_estimate(search.selected);
                                        scroll.set_offset(point(gpui::px(0.0), px(-est)));
                                    }
                                    search.needs_scroll = true;
                                }
                            }
                        }
                    });
                }
                InputEvent::Submit(_) => {
                    OPEN.with(|o| {
                        if let Some(search) = o.borrow_mut().get_mut(&events_key) {
                            search.ensure_sections(&view.state, &events_key);
                            let selected = search.selected;
                            chosen = search
                                .cache
                                .sections()
                                .row(selected)
                                .map(|row| chosen_msg(row, &view.window_id));
                            closing = true;
                        }
                    });
                }
                InputEvent::Cancel => closing = true,
                InputEvent::Tab => {}
            }
            if closing {
                close(&events_key);
            }
            if let Some(msg) = chosen {
                view.handle(msg, window, cx);
            }
            cx.notify();
        },
    )
    .detach();
    let blur_key = key.clone();
    let blur_input = input.clone();
    let focus = gpui::Focusable::focus_handle(input.read(cx), cx);
    let blur = cx.on_blur(&focus, window, move |_, _, cx| {
        if OPEN.with(|o| {
            o.borrow()
                .get(&blur_key)
                .is_some_and(|search| search.input == blur_input)
        }) {
            close(&blur_key);
            cx.notify();
        }
    });
    OPEN.with(|o| {
        o.borrow_mut().insert(
            key,
            Search {
                input: input.clone(),
                _blur: blur,
                query: String::new(),
                selected: first,
                needs_scroll: initial_scroll > 0.0 || themed,
                cache,
                list: None,
            },
        )
    });
    focus_input(&input, window, cx);
    cx.notify();
}

fn select(window: String, index: usize) -> impl Fn(&bool, &mut Window, &mut App) + 'static {
    move |hovered, window_ref, _| {
        if !*hovered {
            return;
        }
        let changed = OPEN.with(|o| {
            o.borrow_mut().get_mut(&window).is_some_and(|search| {
                if search.selected == index {
                    return false;
                }
                search.selected = index;
                true
            })
        });
        if changed {
            window_ref.refresh();
        }
    }
}

pub fn panel(c: &Chrome) -> Option<AnyElement> {
    let key = c.window.id.as_str().to_owned();
    let (input, query, selected, needs_scroll, sections, items, revision, total) =
        OPEN.with(|o| {
            let mut o = o.borrow_mut();
            let search = o.get_mut(&key)?;
            search.ensure_sections(c.state, &key);
            let cached = search.cache.sections();
            Some((
                search.input.clone(),
                search.query.clone(),
                search.selected,
                search.needs_scroll,
                Arc::clone(&cached.sections),
                Arc::clone(&cached.items),
                cached.revision,
                cached.total,
            ))
        })?;
    if c.layout.browser_theme.is_some() {
        return Some(overview::render(
            c,
            input,
            &query,
            &sections,
            selected,
            needs_scroll,
            revision,
        ));
    }
    let p = *c.p;
    let width = c.layout.width;
    let vkey = list_key(&key);
    let scroll = virtual_list::owned_scroll_handle(vkey.clone(), &key);
    let header_h = section_header_height();
    let list = virtual_list(vkey.clone(), &scroll)
        .items_with(revision, items.len(), |ix| match items[ix] {
            DisplayItem::Header(title) => {
                VirtualItem::header(SharedString::from(format!("header:{title}")), header_h)
            }
            DisplayItem::Row { index, .. } => VirtualItem::new(row_item_key(index), ROW),
        })
        .viewport_hint(VIEWPORT_HEIGHT)
        .keep((total > 0).then(|| row_item_key(selected)))
        .empty(|| {
            div()
                .p(px(NO_MATCH_PAD))
                .text_size(px(crate::primitives::tokens::type_size::body()))
                .text_color(p.text_tertiary)
                .child(SharedString::from(crate::i18n::tf(
                    "No tabs match “{query}”",
                    &[("query", query.trim())],
                )))
                .into_any_element()
        })
        .render(|ix, _| match items[ix] {
            DisplayItem::Header(title) => div()
                .flex_none()
                .pt(px(SECTION_PAD))
                .child(results::section_label(c, title))
                .into_any_element(),
            DisplayItem::Row {
                section,
                offset,
                index,
            } => results::result_row(c, &sections[section].1[offset], index, index == selected),
        });
    if needs_scroll && scroll.bounds().size.height > gpui::px(0.0) {
        if total > 0 {
            reveal_row_unclamped(&vkey, &scroll, selected);
        }
        OPEN.with(|o| {
            if let Some(search) = o.borrow_mut().get_mut(&key) {
                search.needs_scroll = false;
            }
        });
    }
    let close_key = key.clone();
    Some(
        div()
            .id("search-tabs-layer")
            .absolute()
            .inset_0()
            .occlude()
            .on_mouse_down(MouseButton::Left, move |_, window, _| {
                close(&close_key);
                window.refresh();
            })
            .child(
                c.p.command_panel("search-tabs", PANEL_RADIUS)
                    .animated_panel(c.p.panel)
                    .debug_selector(|| "search-tabs".into())
                    .absolute()
                    .top(px(TOP))
                    .left(px(EDGE.max((width - WIDTH) / 2.0)))
                    .w(px(WIDTH.min(width - 2.0 * EDGE)))
                    .pb(px(SECTION_PAD))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(
                        div()
                            .h(px(FIELD_ROW))
                            .px(px(FIELD_PAD))
                            .flex()
                            .items_center()
                            .gap(px(space::S))
                            .child(
                                div()
                                    .flex_none()
                                    .size(px(16.0))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .child(icon(Icon::Search, 13.0, p.text_secondary)),
                            )
                            .child(div().flex_1().min_w_0().child(input)),
                    )
                    .child(crate::primitives::list::divider(&p, false, space::NONE))
                    .child(
                        div()
                            .id("search-tabs-results")
                            .debug_selector(|| "search-tabs-results".into())
                            .max_h(px(VIEWPORT_HEIGHT))
                            .overflow_y_scroll()
                            .track_scroll(&scroll)
                            .child(
                                div()
                                    .when(total > 0, |this| this.px(px(SECTION_PAD)))
                                    .child(list),
                            ),
                    ),
            )
            .into_any_element(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use yukon_state::ids::IdGen;

    fn row(title: &str, url: &str) -> Row {
        Row {
            kind: RowKind::Tab {
                id: TabId::new(title),
                where_: None,
                current: false,
            },
            title: title.to_owned(),
            url: url.to_owned(),
            favicon: None,
            icon: None,
        }
    }

    fn strip_world(mode: &str, count: usize) -> (BrowserState, IdGen, String, Vec<TabId>) {
        use yukon_state::actions::NewTab;
        use yukon_state::persistence::session::{LoadOptions, SessionData};
        use yukon_state::settings::SettingsPatch;
        let ids = IdGen::new(1);
        let mut s = BrowserState::from_session(SessionData::fresh(LoadOptions::default()), 1);
        let act = |s: &mut BrowserState, action: Action| s.apply(action, 2, &ids).expect("acts");
        act(
            &mut s,
            Action::UpdateSettings {
                patch: SettingsPatch::new()
                    .set("tabLayout", "top")
                    .set("tabStripMode", mode),
                from_sync: false,
            },
        );
        let window = act(
            &mut s,
            Action::OpenWindow {
                kind: yukon_state::windows::WindowKind::Main,
                profile: None,
                url: Some("https://t0.example/".into()),
                frame: None,
            },
        )
        .window
        .expect("a window");
        let mut tabs = vec![s.windows[&window].tab_ids[0].clone()];
        for i in 1..count {
            let tab = act(
                &mut s,
                Action::NewTab {
                    window: window.clone(),
                    tab: NewTab {
                        url: Some(format!("https://t{i}.example/")),
                        background: true,
                        ..NewTab::default()
                    },
                },
            )
            .tab
            .expect("a tab");
            tabs.push(tab);
        }
        (s, ids, window.to_string(), tabs)
    }

    fn titles(s: &BrowserState, window: &str) -> Vec<&'static str> {
        sections(s, window, "")
            .into_iter()
            .filter(|(_, rows)| !rows.is_empty())
            .map(|(title, _)| title)
            .collect()
    }

    #[test]
    fn simple_lists_every_tab_in_strip_order_and_starts_on_the_current_tab() {
        let (mut s, ids, window, tabs) = strip_world("simple", 5);
        s.apply(
            Action::ActivateTab {
                tab: tabs[3].clone(),
            },
            3,
            &ids,
        )
        .expect("acts");
        assert_eq!(titles(&s, &window), ["All Tabs"]);
        let all = &sections(&s, &window, "")[0].1;
        let order: Vec<TabId> = all
            .iter()
            .filter_map(|r| match &r.kind {
                RowKind::Tab { id, .. } => Some(id.clone()),
                RowKind::Closed { .. } => None,
            })
            .collect();
        assert_eq!(order, tabs);
        assert_eq!(first_selected(&s, &window), 3);
        assert_eq!(sections(&s, &window, "t2")[0].0, "Open Tabs");
    }

    #[test]
    fn geniuss_playing_section_follows_audio_that_starts_and_stops_while_the_list_is_open() {
        use yukon_state::actions::PageUpdate;
        let (mut s, ids, window, tabs) = strip_world("genius", 4);
        assert!(!titles(&s, &window).contains(&"Playing"));
        let audible = |on: bool| Action::UpdatePage {
            tab: tabs[2].clone(),
            update: PageUpdate {
                audible: Some(on),
                ..PageUpdate::default()
            },
        };
        s.apply(audible(true), 3, &ids).expect("acts");
        assert_eq!(titles(&s, &window)[0], "Playing");
        s.apply(audible(false), 4, &ids).expect("acts");
        assert!(!titles(&s, &window).contains(&"Playing"));
    }

    fn edit_tab<'a>(s: &'a mut BrowserState, id: &TabId) -> &'a mut Tab {
        Arc::make_mut(Arc::make_mut(&mut s.tabs).get_mut(id).unwrap())
    }

    #[test]
    fn smart_filters_combine_before_ranking_and_only_count_visible_pages() {
        use yukon_state::model::{PageKind, TabPin};
        let (mut s, _, window, tabs) = strip_world("simple", 7);
        let a = edit_tab(&mut s, &tabs[0]);
        a.url = "https://example.org/song".into();
        a.title = "Concert".into();
        a.pin = Some(TabPin::Row);
        a.live.audible = true;
        edit_tab(&mut s, &tabs[1]).url = "https://example.org/song/".into();
        edit_tab(&mut s, &tabs[2]).url = "https://example.org/song?other".into();
        edit_tab(&mut s, &tabs[3]).page.kind = PageKind::Asleep;
        edit_tab(&mut s, &tabs[4]).url.clear();
        edit_tab(&mut s, &tabs[5]).url.clear();
        let peek = edit_tab(&mut s, &tabs[6]);
        peek.url = "https://example.org/song?other".into();
        peek.live.peek = true;
        let hits = |q: &str| {
            let list = sections(&s, &window, q);
            assert!(list[1].1.is_empty());
            list[0]
                .1
                .iter()
                .map(|row| row.url.clone())
                .collect::<Vec<_>>()
        };
        assert_eq!(hits("@дубли").len(), 2);
        assert_eq!(hits("@duplicates @pinNED"), ["https://example.org/song"]);
        assert_eq!(hits("concert @ЗВУК @дубли"), ["https://example.org/song"]);
        assert_eq!(hits("@закреп @audio"), ["https://example.org/song"]);
        assert!(hits("@звук nowhere").is_empty());
        assert!(hits("@спят").contains(&"https://t3.example/".to_owned()));
    }

    #[test]
    fn smart_filters_exclude_private_other_profile_and_closed_matches() {
        use yukon_state::ProfileId;
        let (mut s, ids, window, tabs) = strip_world("simple", 4);
        for id in &tabs {
            edit_tab(&mut s, id).url = "https://music.example/".into();
        }
        s.apply(
            Action::CloseTabs {
                tabs: vec![tabs[3].clone()],
                last_closes_window: false,
            },
            10,
            &ids,
        )
        .unwrap();
        let private =
            ProfileId::incognito(&WindowId::new("private"), &ProfileId::default_profile());
        edit_tab(&mut s, &tabs[1]).profile_id = private;
        edit_tab(&mut s, &tabs[2]).profile_id = ProfileId::new("other");
        edit_tab(&mut s, &tabs[0]).live.audible = true;
        assert!(!sections(&s, &window, "music")[1].1.is_empty());
        assert!(
            sections(&s, &window, "@дубли")
                .iter()
                .all(|(_, rows)| rows.is_empty())
        );
        let playing = sections(&s, &window, "music @звук");
        assert_eq!(playing[0].1.len(), 1);
        assert!(playing[1].1.is_empty());
        let query = TabQuery::parse("@duplicates").unwrap();
        assert!(query.matching(&s, &window, tabs.iter()).is_empty());
    }

    #[test]
    fn smart_filters_respect_live_private_site_mutes() {
        let (mut s, ids, _, _) = strip_world("simple", 2);
        let private = s
            .apply(
                Action::OpenWindow {
                    kind: yukon_state::windows::WindowKind::Incognito,
                    profile: None,
                    url: Some("https://music.example/".into()),
                    frame: None,
                },
                20,
                &ids,
            )
            .unwrap()
            .window
            .unwrap();
        let id = s.windows[&private].tab_ids[0].clone();
        edit_tab(&mut s, &id).live.audible = true;
        let mut cache = SearchCache::build(&s, private.as_str(), true);
        cache.ensure(&s, private.as_str(), "@audio");
        assert_eq!(cache.sections().total, 1);
        Arc::make_mut(&mut s.private_site_mutes)
            .entry(private.clone())
            .or_default()
            .insert("music.example".into(), true);
        assert!(cache.ensure(&s, private.as_str(), "@audio"));
        assert_eq!(cache.sections().total, 0);
    }

    #[test]
    fn smart_filters_refresh_on_playback_and_mute_changes() {
        let (mut s, _, window, tabs) = strip_world("classic", 3);
        let mut cache = SearchCache::build(&s, &window, true);
        for (audible, muted, count) in [
            (false, false, 0),
            (true, false, 1),
            (true, true, 0),
            (false, false, 0),
        ] {
            let tab = edit_tab(&mut s, &tabs[1]);
            tab.live.audible = audible;
            tab.muted = muted;
            assert!(cache.ensure(&s, &window, "@audio"));
            assert_eq!(cache.sections().total, count);
        }
    }

    #[test]
    fn classic_keeps_the_open_tabs_list() {
        let (s, _, window, _) = strip_world("classic", 3);
        assert_eq!(titles(&s, &window), ["Open Tabs"]);
        assert_eq!(first_selected(&s, &window), 0);
    }

    #[test]
    fn ranking_prefers_titles_then_hosts_then_urls() {
        assert!(rank("", vec![row("Song", "https://example.org")]).is_empty());
        let rows = vec![
            row("Inbox", "https://mail.google.com/"),
            row("GitHub", "https://github.com/"),
            row("Docs", "https://example.com/github-notes"),
        ];
        let ranked = rank("git", rows);
        assert_eq!(ranked[0].title, "GitHub");
        assert_eq!(ranked.len(), 2);
    }

    #[test]
    fn details_name_the_window_or_the_current_tab() {
        let mut r = row("A", "");
        r.kind = RowKind::Tab {
            id: TabId::new("a"),
            where_: None,
            current: true,
        };
        assert_eq!(r.detail().as_deref(), Some("Current Tab"));
        r.kind = RowKind::Tab {
            id: TabId::new("a"),
            where_: Some("Window 2".to_owned()),
            current: true,
        };
        assert_eq!(r.detail().as_deref(), Some("Window 2"));
    }

    #[test]
    fn rank_slice_matches_rank_and_respects_limit() {
        let rows = vec![
            row("Inbox", "https://mail.google.com/"),
            row("GitHub Issues", "https://github.com/issues"),
            row("GitHub", "https://github.com/"),
            row("Docs", "https://example.com/github-notes"),
        ];
        assert_eq!(rank_slice("git", &rows, None), rank("git", rows.clone()));
        let limited = rank_slice("git", &rows, Some(2));
        assert_eq!(limited.len(), 2);
        assert_eq!(limited, rank("git", rows)[..2]);
    }

    #[test]
    fn search_cache_reuses_arc_and_invalidates_on_every_tracked_field() {
        use yukon_state::actions::PageUpdate;
        use yukon_state::settings::SettingsPatch;

        let (mut s, ids, window, tabs) = strip_world("genius", 10);
        let mut cache = SearchCache::build(&s, &window, false);

        let first = Arc::clone(&cache.sections().sections);
        assert!(!cache.ensure(&s, &window, "   "));
        assert!(Arc::ptr_eq(&first, &cache.sections().sections));

        assert!(cache.ensure(&s, &window, "t3"));
        let queried = Arc::clone(&cache.sections().sections);
        assert!(!Arc::ptr_eq(&first, &queried));
        assert!(cache.candidates.stamp.matches(&s));
        assert_eq!(queried.as_ref(), sections(&s, &window, "t3").as_slice());

        assert!(!cache.ensure(&s, &window, " t3 "));
        assert!(Arc::ptr_eq(&queried, &cache.sections().sections));

        assert!(cache.ensure(&s, &window, ""));
        let empty_again = Arc::clone(&cache.sections().sections);
        assert_eq!(empty_again.as_ref(), sections(&s, &window, "").as_slice());

        s.apply(
            Action::UpdatePage {
                tab: tabs[4].clone(),
                update: PageUpdate {
                    title: Some("Renamed Rocket Tab".into()),
                    audible: Some(true),
                    ..PageUpdate::default()
                },
            },
            10,
            &ids,
        )
        .expect("acts");
        assert!(cache.ensure(&s, &window, ""));
        let after_audible = Arc::clone(&cache.sections().sections);
        assert!(!Arc::ptr_eq(&empty_again, &after_audible));
        assert_eq!(after_audible[0].0, "Playing");
        assert_eq!(after_audible[0].1[0].title, "Renamed Rocket Tab");
        assert_eq!(after_audible.as_ref(), sections(&s, &window, "").as_slice());

        s.apply(
            Action::CloseTabs {
                tabs: vec![tabs[5].clone()],
                last_closes_window: false,
            },
            11,
            &ids,
        )
        .expect("acts");
        assert!(cache.ensure(&s, &window, ""));
        let after_close = Arc::clone(&cache.sections().sections);
        assert!(!Arc::ptr_eq(&after_audible, &after_close));
        assert!(
            after_close
                .iter()
                .any(|(title, rows)| *title == "Recently Closed" && !rows.is_empty())
        );

        s.apply(
            Action::UpdateSettings {
                patch: SettingsPatch::new().set("tabStripMode", "classic"),
                from_sync: false,
            },
            12,
            &ids,
        )
        .expect("acts");
        assert!(cache.ensure(&s, &window, ""));
        let after_mode = Arc::clone(&cache.sections().sections);
        assert!(!Arc::ptr_eq(&after_close, &after_mode));
        assert_eq!(after_mode[0].0, "Open Tabs");

        let mut windows_changed = s.clone();
        windows_changed.windows = Arc::new((*s.windows).clone());
        assert!(!cache.sections().matches(&windows_changed, ""));

        let mut order_changed = s.clone();
        order_changed.window_order = Arc::new((*s.window_order).clone());
        assert!(!cache.sections().matches(&order_changed, ""));

        let mut tabs_changed = s.clone();
        tabs_changed.tabs = Arc::new((*s.tabs).clone());
        assert!(!cache.sections().matches(&tabs_changed, ""));

        let mut groups_changed = s.clone();
        groups_changed.groups = Arc::new((*s.groups).clone());
        assert!(!cache.sections().matches(&groups_changed, ""));

        let mut splits_changed = s.clone();
        splits_changed.splits = Arc::new((*s.splits).clone());
        assert!(!cache.sections().matches(&splits_changed, ""));

        let mut closed_changed = s.clone();
        closed_changed.closed = Arc::new((*s.closed).clone());
        assert!(!cache.sections().matches(&closed_changed, ""));

        let mut settings_changed = s.clone();
        settings_changed.settings = Arc::new((*s.settings).clone());
        assert!(!cache.sections().matches(&settings_changed, ""));
    }

    #[gpui::test]
    fn virtualized_search_tabs_windows_rows_keeps_selection_visible_and_refreshes(
        cx: &mut gpui::TestAppContext,
    ) {
        use crate::host::UiHost;
        use crate::tests::support::Browser;
        use yukon_state::actions::{NewTab, PageUpdate};

        let browser = Browser::open(cx);
        for i in 1..120 {
            browser
                .host
                .store()
                .dispatch(Action::NewTab {
                    window: browser.window.clone(),
                    tab: NewTab {
                        url: Some(format!("https://tab{i}.example/")),
                        background: true,
                        ..NewTab::default()
                    },
                })
                .expect("new tab");
        }
        cx.run_until_parked();
        browser.redraw(cx);

        let nodes_closed = browser
            .handle
            .update(cx, |_, window, _| {
                window.pending_frame_demand().layout_nodes_last_frame
            })
            .expect("open");

        browser.keys(cx, "cmd-shift-a");
        assert!(is_open(browser.window.as_str()));
        browser.redraw(cx);

        let nodes_open = browser
            .handle
            .update(cx, |_, window, _| {
                window.pending_frame_demand().layout_nodes_last_frame
            })
            .expect("open");
        assert!(
            nodes_open.saturating_sub(nodes_closed) < 500,
            "virtualized 120-tab overlay should add bounded layout nodes, added {}",
            nodes_open.saturating_sub(nodes_closed)
        );
        assert!(browser.bounds(cx, "search-row:0").is_some());
        assert!(browser.bounds(cx, "search-row:119").is_none());

        let initial_sections = OPEN.with(|o| {
            Arc::clone(
                &o.borrow()
                    .get(browser.window.as_str())
                    .expect("open")
                    .cache
                    .sections()
                    .sections,
            )
        });

        for _ in 0..45 {
            browser.keys(cx, "down");
        }
        browser.redraw(cx);

        let after_arrows = OPEN.with(|o| {
            Arc::clone(
                &o.borrow()
                    .get(browser.window.as_str())
                    .expect("open")
                    .cache
                    .sections()
                    .sections,
            )
        });
        assert!(Arc::ptr_eq(&initial_sections, &after_arrows));

        let nodes_scrolled = browser
            .handle
            .update(cx, |_, window, _| {
                window.pending_frame_demand().layout_nodes_last_frame
            })
            .expect("open");
        assert!(
            nodes_scrolled.saturating_sub(nodes_closed) < 500,
            "scrolled 120-tab overlay should keep layout nodes bounded, added {}",
            nodes_scrolled.saturating_sub(nodes_closed)
        );

        let viewport = browser
            .bounds(cx, "search-tabs-results")
            .expect("results viewport");
        let selected_bounds = browser
            .bounds(cx, "search-row:45")
            .expect("selected row rendered");
        assert!(selected_bounds.top() >= viewport.top());
        assert!(selected_bounds.bottom() <= viewport.bottom());
        assert!(browser.bounds(cx, "search-row:0").is_none());

        for _ in 0..45 {
            browser.keys(cx, "up");
        }
        browser.redraw(cx);
        let scroll = virtual_list::owned_scroll_handle(
            list_key(browser.window.as_str()),
            browser.window.as_str(),
        );
        assert_eq!(f32::from(scroll.offset().y), 0.0);

        scroll.set_offset(point(gpui::px(0.0), px(-12.0)));
        browser.redraw(cx);
        let first_tab = browser.active();
        browser.act(
            cx,
            Action::UpdatePage {
                tab: first_tab,
                update: PageUpdate {
                    title: Some("Title Update Keeps Manual Scroll".into()),
                    ..PageUpdate::default()
                },
            },
        );
        browser.redraw(cx);
        assert_eq!(f32::from(scroll.offset().y), -12.0);

        for _ in 0..45 {
            browser.keys(cx, "down");
        }
        browser.redraw(cx);

        let expected = {
            let state = browser.state();
            let list = sections(&state, browser.window.as_str(), "");
            match &list[0].1[45].kind {
                RowKind::Tab { id, .. } => id.clone(),
                RowKind::Closed { .. } => panic!("expected an open tab"),
            }
        };

        browser.act(
            cx,
            Action::UpdatePage {
                tab: expected.clone(),
                update: PageUpdate {
                    title: Some("Updated Deep Target".into()),
                    ..PageUpdate::default()
                },
            },
        );
        browser.redraw(cx);

        let (updated_sections, updated_title) = OPEN.with(|o| {
            let map = o.borrow();
            let search = map.get(browser.window.as_str()).expect("open");
            (
                Arc::clone(&search.cache.sections().sections),
                search.cache.sections().row(45).map(|r| r.title.clone()),
            )
        });
        assert!(!Arc::ptr_eq(&initial_sections, &updated_sections));
        assert_eq!(updated_title.as_deref(), Some("Updated Deep Target"));

        browser.click(cx, "search-row:45");
        assert!(!is_open(browser.window.as_str()));
        assert!(!virtual_list::holds(&list_key(browser.window.as_str())));
        assert_eq!(browser.active(), expected);
    }

    #[gpui::test]
    fn multi_section_genius_keeps_deep_selection_visible_and_shrink_clamps_submit(
        cx: &mut gpui::TestAppContext,
    ) {
        use crate::host::UiHost;
        use crate::tests::support::Browser;
        use yukon_state::actions::{NewTab, PageUpdate};
        use yukon_state::settings::SettingsPatch;

        let browser = Browser::open(cx);
        browser.act(
            cx,
            Action::UpdateSettings {
                patch: SettingsPatch::new()
                    .set("tabLayout", "top")
                    .set("tabStripMode", "genius"),
                from_sync: false,
            },
        );
        let mut created = Vec::new();
        for i in 1..25 {
            let tab = browser
                .host
                .store()
                .dispatch(Action::NewTab {
                    window: browser.window.clone(),
                    tab: NewTab {
                        url: Some(format!("https://genius{i}.example/")),
                        background: true,
                        ..NewTab::default()
                    },
                })
                .expect("new tab")
                .tab
                .expect("tab id");
            created.push(tab);
        }
        browser.act(
            cx,
            Action::CloseTabs {
                tabs: vec![created[1].clone()],
                last_closes_window: false,
            },
        );
        browser
            .host
            .store()
            .dispatch(Action::OpenWindow {
                kind: yukon_state::windows::WindowKind::Main,
                profile: None,
                url: Some("https://other-window.example/".into()),
                frame: None,
            })
            .expect("second window");
        cx.run_until_parked();

        browser.keys(cx, "cmd-shift-a");
        assert!(is_open(browser.window.as_str()));
        browser.redraw(cx);

        let initial_total = OPEN.with(|o| {
            o.borrow()
                .get(browser.window.as_str())
                .expect("open")
                .cache
                .sections()
                .total
        });
        let last_index = initial_total - 1;
        for _ in 0..last_index {
            browser.keys(cx, "down");
        }
        browser.redraw(cx);

        browser.act(
            cx,
            Action::UpdatePage {
                tab: created[0].clone(),
                update: PageUpdate {
                    audible: Some(true),
                    ..PageUpdate::default()
                },
            },
        );
        browser.redraw(cx);

        let section_count = OPEN.with(|o| {
            o.borrow()
                .get(browser.window.as_str())
                .expect("open")
                .cache
                .sections()
                .sections
                .iter()
                .filter(|(_, rows)| !rows.is_empty())
                .count()
        });
        assert_eq!(section_count, 5);

        let last_selector: &'static str =
            Box::leak(format!("search-row:{last_index}").into_boxed_str());
        let viewport = browser
            .bounds(cx, "search-tabs-results")
            .expect("results viewport");
        let last_bounds = browser
            .bounds(cx, last_selector)
            .expect("bottom row stays visible when new Playing header grows list");
        assert!(last_bounds.top() >= viewport.top());
        assert!(last_bounds.bottom() <= viewport.bottom());

        let tabs_to_close: Vec<TabId> = created[2..22].to_vec();
        browser.act(
            cx,
            Action::CloseTabs {
                tabs: tabs_to_close,
                last_closes_window: false,
            },
        );
        browser.redraw(cx);

        let (clamped_selected, new_total) = OPEN.with(|o| {
            let map = o.borrow();
            let search = map.get(browser.window.as_str()).expect("open");
            (search.selected, search.cache.sections().total)
        });
        assert!(new_total < last_index);
        assert_eq!(clamped_selected, new_total - 1);

        let before_count = browser.tab_count();
        browser.keys(cx, "enter");
        assert!(!is_open(browser.window.as_str()));
        assert_eq!(browser.tab_count(), before_count + 1);
    }
}
