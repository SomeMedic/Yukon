use gpui::{AnyElement, App, Div, MouseButton, SharedString, Stateful, div, prelude::*};
use std::cell::RefCell;
use std::sync::{Arc, Weak};
use yukon_state::bookmarks::BookmarkNode;
use yukon_state::history::History;
use yukon_state::omnibox::url::site_origin;
use yukon_state::tabs::Tab;
use yukon_state::{BookmarkId, ProfileId};
use yukon_theme::{BrowserTheme, RgbaColor};

use crate::bookmarks_bar::{self, BarCtx};
use crate::host::UiHost;
use crate::i18n::t;
use crate::msg::Msg;
use crate::pages::{history_model::host_label, links};
use crate::primitives::controls::{PushButton, tooltip};
use crate::primitives::favicon::{
    Favicon, FaviconInker, favicon_tone, letter_tile, render_favicon, white_glyph,
};
use crate::primitives::icons::{Icon, icon};
use crate::primitives::site_icons::SiteIcon;
use crate::primitives::theme_bridge::hsla;
use crate::primitives::tokens::{self, opacity, space, typography::TextRole};
use crate::scale::px;
use crate::window::{chrome::Chrome, layout::Rect};
use yukon_theme::layout::home::*;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Mark {
    Standard,
    Silhouette,
    Tall,
    Vivid,
}

impl Mark {
    fn for_icon(icon: &Favicon) -> Self {
        match icon {
            Favicon::Site(SiteIcon::Github) => Self::Silhouette,
            Favicon::Site(SiteIcon::Figma | SiteIcon::Linear) => Self::Tall,
            Favicon::Site(SiteIcon::Spotify) => Self::Vivid,
            Favicon::Template {
                inker: FaviconInker::DarkClassic(_),
                ..
            } => Self::Silhouette,
            Favicon::Template {
                inker: FaviconInker::Light(_),
                ..
            } => Self::Vivid,
            Favicon::Image(image) => Self::from_raster(image).unwrap_or(Self::Standard),
            _ => Self::Standard,
        }
    }

    fn from_raster(image: &gpui::RenderImage) -> Option<Self> {
        if image.is_half_float() {
            return None;
        }
        let pixels = image.as_bytes(0)?;
        let size = image.size(0);
        let (w, h) = (size.width.0 as usize, size.height.0 as usize);
        if w == 0 || h == 0 || pixels.get(3).is_none_or(|a| *a >= 128) {
            return None;
        }
        let tone = favicon_tone(image)?;
        if tone.bright.contrast_ratio(RgbaColor::BLACK) < 2.5
            && tone.bright.distance(tone.deep) < 0.18
        {
            return Some(Self::Silhouette);
        }
        if tone.deep.contrast_ratio(RgbaColor::WHITE) < 1.5 {
            return Some(Self::Vivid);
        }
        if tone.bright.contrast_ratio(RgbaColor::WHITE) >= 3. {
            return None;
        }

        let (mut left, mut right, mut top, mut bottom) = (w, 0, h, 0);
        for y in (0..h).step_by(h.div_ceil(16)) {
            for x in (0..w).step_by(w.div_ceil(16)) {
                if pixels[(y * w + x) * 4 + 3] >= 128 {
                    left = left.min(x);
                    right = right.max(x + 1);
                    top = top.min(y);
                    bottom = bottom.max(y + 1);
                }
            }
        }
        let width = right.checked_sub(left)? as f32;
        let height = bottom.checked_sub(top)? as f32;
        if width < 0.8 * height {
            Some(Self::Tall)
        } else if height >= 0.85 * width && tone.bright.luminance() < 0.85 {
            Some(Self::Vivid)
        } else {
            None
        }
    }

    fn tile_ratio(self) -> f32 {
        match self {
            Self::Standard => 0.64,
            Self::Silhouette => 0.68,
            Self::Tall => 0.88,
            Self::Vivid => 0.74,
        }
    }
}

#[derive(Clone, Copy)]
struct Link<'a> {
    bookmark: Option<&'a BookmarkId>,
    url: &'a str,
    title: &'a str,
    icon: Option<&'a str>,
}

impl Link<'_> {
    fn label(self) -> String {
        if self.title.trim().is_empty() {
            host_label(self.url)
        } else {
            self.title.trim().to_owned()
        }
    }

    fn button(self, index: usize, c: &Chrome, tab: &Tab) -> Stateful<Div> {
        let host = Arc::clone(c.host);
        let window = c.window.id.clone();
        let current = tab.id.clone();
        let url = self.url.to_owned();
        let p = *c.p;
        let profile = tab.profile_id.clone();
        let favorite = self.bookmark.is_some();
        let selector = if favorite && p.browser_theme == BrowserTheme::Carbon {
            "ntp-favorite"
        } else {
            "ntp-link"
        };
        PushButton::surface((selector, index), self.label(), move |event, _, _| {
            let keys = event.modifiers();
            let mode = links::open_mode_for(
                crate::keybindings::primary_held(&keys),
                keys.shift,
                keys.alt,
                false,
            );
            if favorite {
                bookmarks_bar::favorites::request_favorite_icon(host.as_ref(), &profile, &url);
            }
            links::open_url(&host, &window, &current, &url, mode);
        })
        .debug_selector(move || format!("{selector}-{index}").into())
        .when_some(self.bookmark.cloned(), |button, id| {
            let context = favorite_context(c, tab);
            button.on_mouse_down(MouseButton::Right, move |event, window, cx| {
                cx.stop_propagation();
                if let Some(ctx) = context(cx) {
                    bookmarks_bar::favorites::open_favorite_menu(
                        &ctx,
                        id.clone(),
                        event.position,
                        window.window_handle(),
                        cx,
                    );
                }
            })
        })
        .tooltip(tooltip(self.label().into(), &p))
        .cursor_pointer()
        .flex()
        .items_center()
    }

    fn resolve(self, host: &dyn UiHost, profile: &ProfileId) -> Favicon {
        if self.bookmark.is_some() {
            if let Some(icon) = crate::primitives::favicon::page_favicon_of(host, profile, self.url)
            {
                return icon;
            }
            let stored = self.icon.filter(|value| !value.trim().is_empty());
            if let Some(icon) = stored.filter(|value| value.starts_with("data:")) {
                return crate::primitives::favicon::favicon_of(
                    self.url,
                    Some(icon),
                    None,
                    self.title,
                );
            }
            let cached = stored
                .and_then(|icon| host.cached_favicon_image(profile, icon))
                .or_else(|| {
                    bookmarks_bar::favorites::favorite_icon_url(self.url)
                        .and_then(|icon| host.cached_favicon_image(profile, &icon))
                });
            return cached.map(Favicon::Image).unwrap_or_else(|| {
                crate::primitives::favicon::favicon_of(self.url, None, None, self.title)
            });
        }
        bookmarks_bar::bookmark_favicon(host, profile, self.url, self.icon, self.title)
    }

    fn tile(self, c: &Chrome, tab: &Tab) -> AnyElement {
        let resolved = self.resolve(c.host.as_ref(), &tab.profile_id);
        let mark = Mark::for_icon(&resolved);
        let dark = mark != Mark::Standard;
        let side = LAGOON_FAVORITE * mark.tile_ratio();
        super::home::lagoon_tile(LAGOON_FAVORITE, dark)
            .child(self.draw(c, &resolved, mark, side, dark))
            .into_any_element()
    }

    fn glyph(self, c: &Chrome, tab: &Tab, side: f32) -> AnyElement {
        let resolved = self.resolve(c.host.as_ref(), &tab.profile_id);
        let mark = if c.p.dark {
            Mark::for_icon(&resolved)
        } else {
            Mark::Standard
        };
        if mark == Mark::Tall {
            return div()
                .size(px(side))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .bg(hsla(FAVORITE_LIGHT_TILE))
                .rounded(px(side * LAGOON_CORNER_RATIO))
                .child(self.draw(c, &resolved, mark, side * 0.94, false))
                .into_any_element();
        }
        self.draw(c, &resolved, mark, side, c.p.dark)
    }

    fn draw(self, c: &Chrome, resolved: &Favicon, mark: Mark, side: f32, dark: bool) -> AnyElement {
        if dark && mark == Mark::Silhouette {
            if let Favicon::Template {
                inker: FaviconInker::DarkClassic(image),
                ..
            } = resolved
            {
                return render_favicon(&Favicon::Image(Arc::clone(image)), side, c.p);
            }
            if let Some(glyph) = white_glyph(resolved, side) {
                return glyph;
            }
        }
        let initial = match resolved {
            Favicon::Glyph(Icon::Globe) => self
                .title
                .chars()
                .find(|ch| ch.is_alphanumeric())
                .and_then(|ch| ch.to_uppercase().next()),
            Favicon::Letter(letter) => Some(*letter),
            _ => None,
        };
        if let Some(initial) = initial {
            let colors = yukon_theme::ProfileColor::NEW_PROFILE_CYCLE;
            let tile = colors[initial as usize % colors.len()].spec().swatch;
            let mut palette = *c.p;
            palette.favicon_tile = hsla(tile);
            palette.text_secondary = hsla(if tile.is_light() {
                RgbaColor::BLACK
            } else {
                RgbaColor::WHITE
            });
            return letter_tile(initial, side, &palette);
        }
        let mut palette = *c.p;
        palette.dark = dark;
        render_favicon(resolved, side, &palette)
    }
}

fn favorites<'a>(c: &'a Chrome, tab: &Tab, limit: usize) -> Vec<Link<'a>> {
    let Some(tree) = c.state.suggestion_bookmarks(&tab.profile_id) else {
        return Vec::new();
    };
    tree.children(tree.bar().as_str())
        .iter()
        .filter_map(|id| {
            let BookmarkNode::Url {
                url,
                title,
                favicon,
                ..
            } = tree.get(id.as_str())?
            else {
                return None;
            };
            site_origin(url).map(|_| Link {
                bookmark: Some(id),
                url,
                title,
                icon: favicon.as_deref(),
            })
        })
        .take(limit)
        .collect()
}

pub(crate) fn overview_favorites(c: &Chrome, tab: &Tab, size: f32) -> Vec<AnyElement> {
    if !c.state.settings.show_bookmarks || tab.profile_id.is_incognito() {
        return Vec::new();
    }
    favorites(c, tab, 5)
        .into_iter()
        .map(|link| link.glyph(c, tab, size))
        .collect()
}

fn favorite_context(c: &Chrome, tab: &Tab) -> impl Fn(&mut App) -> Option<BarCtx> + use<> {
    let host = Arc::clone(c.host);
    let emit = c.emit.clone();
    let owner = c.window.id.clone();
    let profile = tab.profile_id.clone();
    let active = tab.id.clone();
    let p = *c.p;
    let glass = c.look.glass;
    move |cx| {
        let snapshot = host.store().snapshot();
        let current = snapshot.active_tab(owner.as_str())?;
        if current.id != active
            || current.profile_id != profile
            || profile.is_incognito()
            || !current.shows_new_tab()
        {
            return None;
        }
        BarCtx::for_window(&host, &emit, &owner, &p, glass, cx).filter(|ctx| ctx.profile == profile)
    }
}

fn add(c: &Chrome, tab: &Tab, lagoon: bool) -> AnyElement {
    let context = favorite_context(c, tab);
    let p = *c.p;
    let tile = hsla(FAVORITE_LIGHT_TILE);
    let (hover, ink) = if lagoon {
        (tile.opacity(opacity::NEAR_OPAQUE), hsla(RgbaColor::BLACK))
    } else {
        (p.control_hover, p.text.opacity(opacity::NEAR_OPAQUE))
    };
    let side = if lagoon { LAGOON_FAVORITE } else { CANOE_ADD };
    PushButton::surface("ntp-add-favorite", "Add Bookmark", move |_, window, cx| {
        if let Some(ctx) = context(cx) {
            bookmarks_bar::dialog::open_favorite(&ctx, None, window, cx);
        }
    })
    .debug_selector(|| "ntp-add-favorite".into())
    .tooltip(tooltip("Add Bookmark".into(), &p))
    .flex_none()
    .size(px(side))
    .flex()
    .items_center()
    .justify_center()
    .rounded(px(if lagoon {
        side * LAGOON_CORNER_RATIO
    } else {
        side / 2.0
    }))
    .cursor_pointer()
    .child(icon(Icon::Plus, if lagoon { 22.0 } else { 15.0 }, ink))
    .map(|target| {
        if lagoon {
            let target = target
                .continuous_corners()
                .shadow(tokens::shadows(&LAGOON_TILE_SHADOW, p.dark));
            PushButton::plate_feedback(target, tile, hover, tile.opacity(opacity::STRONG), None)
        } else {
            PushButton::plate_feedback(
                target,
                hover.opacity(0.),
                hover,
                p.control_pressed,
                Some(p.text.opacity(opacity::HALF)),
            )
        }
    })
}

fn lagoon(c: &Chrome, tab: &Tab, bar: Rect) -> AnyElement {
    let count = ((bar.w + LAGOON_GAP) / (LAGOON_TILE + LAGOON_GAP)).floor() as usize;
    let links = favorites(c, tab, count.min(6));
    let room = links.is_empty() || links.len() < count;
    let white = hsla(RgbaColor::WHITE);
    div()
        .absolute()
        .left(px(bar.x))
        .top(px(bar.bottom() + LAGOON_FAVORITES_TOP))
        .w(px(bar.w))
        .flex()
        .justify_center()
        .gap(px(LAGOON_GAP))
        .children(links.into_iter().enumerate().map(|(index, link)| {
            link.button(index, c, tab)
                .w(px(LAGOON_TILE))
                .flex_col()
                .gap(px(space::ML))
                .rounded(px(LAGOON_FAVORITE * LAGOON_CORNER_RATIO))
                .child(link.tile(c, tab))
                .child(
                    TextRole::Label
                        .apply(div())
                        .max_w_full()
                        .truncate()
                        .text_size(px(LAGOON_LABEL))
                        .text_color(white)
                        .child(SharedString::from(link.label())),
                )
                .map(|button| PushButton::row_feedback(button, c.p))
        }))
        .when(room, |row| row.child(add(c, tab, true)))
        .into_any_element()
}

fn compact_favorites(c: &Chrome, tab: &Tab, bar: Rect, top: f32) -> AnyElement {
    let gap = CANOE_FAVORITES_TOP;
    let inset = if c.p.browser_theme == BrowserTheme::Carbon {
        0.
    } else {
        9.
    };
    let count = (((bar.w - CANOE_ADD - inset) / 110.0).floor() as usize).min(4);
    let links = favorites(c, tab, count);
    let max_width = (bar.w - inset - CANOE_ADD) / links.len().max(1) as f32 - gap;
    div()
        .absolute()
        .left(px(bar.x + inset))
        .top(px(top))
        .w(px((bar.w - inset).max(0.0)))
        .flex()
        .items_center()
        .gap(px(gap))
        .children(links.into_iter().enumerate().map(|(index, link)| {
            link.button(index, c, tab)
                .max_w(px(max_width))
                .h(px(CANOE_ADD))
                .gap(px((space::M + space::S) / 2.))
                .child(link.glyph(c, tab, CANOE_LINK_ICON))
                .child(
                    TextRole::TitleEmphasis
                        .apply(div())
                        .truncate()
                        .min_w_0()
                        .text_color(c.p.text)
                        .child(SharedString::from(link.label())),
                )
                .map(|button| PushButton::row_feedback(button, c.p))
        }))
        .child(add(c, tab, false))
        .into_any_element()
}

const RECENT_COUNT: usize = 3;
type RecentSlots = [Option<usize>; RECENT_COUNT];

fn recent_slots(history: &Arc<History>) -> RecentSlots {
    thread_local! {
        static RECENT: RefCell<(Weak<History>, RecentSlots)> =
            const { RefCell::new((Weak::new(), [None; RECENT_COUNT])) };
    }

    RECENT.with_borrow_mut(|(version, slots)| {
        if version.as_ptr() != Arc::as_ptr(history) {
            let mut recent = history
                .recent(12)
                .into_iter()
                .filter(|entry| site_origin(&entry.url).is_some())
                .filter_map(|entry| history.slot_of(&entry.url));
            *slots = std::array::from_fn(|_| recent.next());
            *version = Arc::downgrade(history);
        }
        *slots
    })
}

fn carbon(c: &Chrome, tab: &Tab, bar: Rect, below: f32) -> AnyElement {
    let show_favorites = c.state.settings.show_bookmarks && below >= 115.;
    let history = c.state.suggestion_history(&tab.profile_id);
    let reserve = if show_favorites {
        CANOE_FAVORITES_TOP + CANOE_ADD
    } else {
        0.
    };
    let max_rows =
        (((below - 70. - 72. - reserve) / CARBON_ROW).floor() as usize).min(RECENT_COUNT);
    let slots = history.map(recent_slots).unwrap_or_default();
    let count = slots.iter().flatten().count().min(max_rows);
    let favorites_top = bar.bottom()
        + CANOE_FAVORITES_TOP
        + if count == 0 {
            0.
        } else {
            CARBON_RECENT_TOP + 19. + space::ML + count as f32 * CARBON_ROW
        };
    div()
        .absolute()
        .inset_0()
        .when_some(history.filter(|_| count > 0), |root, history| {
            root.child(recents(c, tab, bar, history, slots, count))
        })
        .when(show_favorites, |root| {
            root.child(compact_favorites(c, tab, bar, favorites_top))
        })
        .into_any_element()
}

fn recents(
    c: &Chrome,
    tab: &Tab,
    bar: Rect,
    history: &History,
    slots: RecentSlots,
    max_rows: usize,
) -> AnyElement {
    let rows = slots
        .into_iter()
        .flatten()
        .take(max_rows)
        .filter_map(|slot| history.entry_at(slot));
    let p = *c.p;
    let label = p.text.opacity(opacity::SLEEPING_TITLE_OPACITY);
    let shortcuts = crate::sidebar::search_tabs::shortcuts(c);
    div()
        .absolute()
        .left(px(bar.x))
        .top(px(bar.bottom() + CARBON_RECENT_TOP))
        .w(px(bar.w.min(CARBON_RECENT_WIDTH)))
        .flex()
        .flex_col()
        .child(
            PushButton::surface(
                "ntp-recent",
                "History",
                c.emit.click(Msg::command("showHistory")),
            )
            .flex()
            .items_center()
            .gap(px(space::M))
            .h(px(19.0))
            .mb(px(space::ML))
            .cursor_pointer()
            .child(
                TextRole::BodyEmphasis
                    .apply(div())
                    .text_size(px(CARBON_LABEL))
                    .child(t("Recent")),
            )
            .child(icon(Icon::ChevronDown, 10.0, label))
            .map(|button| PushButton::label_feedback(button, label, p.text)),
        )
        .children(rows.enumerate().map(|(index, entry)| {
            let link = Link {
                bookmark: None,
                url: &entry.url,
                title: &entry.title,
                icon: entry.favicon.as_deref(),
            };
            let domain = host_label(&entry.url);
            let title = link.label();
            let shortcut = shortcuts
                .iter()
                .filter_map(|(id, key)| {
                    let open = c.state.tab(id.as_str())?;
                    (open.profile_id == tab.profile_id && open.url == entry.url).then_some(key)
                })
                .min();
            link.button(index, c, tab)
                .w_full()
                .h(px(CARBON_ROW))
                .gap(px(space::L))
                .child(link.glyph(c, tab, CARBON_RECENT_ICON))
                .child(
                    TextRole::TitleEmphasis
                        .apply(div())
                        .min_w_0()
                        .truncate()
                        .text_color(p.text)
                        .child(SharedString::from(title.clone())),
                )
                .when(domain != title, |row| {
                    row.child(
                        div()
                            .min_w_0()
                            .truncate()
                            .text_size(px(CARBON_LABEL))
                            .text_color(p.text_secondary)
                            .child(SharedString::from(domain)),
                    )
                })
                .when_some(shortcut, |row, key| {
                    row.child(
                        div()
                            .ml_auto()
                            .flex_none()
                            .font_family("Menlo")
                            .text_size(px(12.))
                            .text_color(p.text_secondary)
                            .child(SharedString::from(key.replace('⌘', "⌘ "))),
                    )
                })
                .map(|button| PushButton::row_feedback(button, &p))
        }))
        .into_any_element()
}

pub(super) fn render(c: &Chrome, tab: &Tab, bar: Rect, below: f32) -> AnyElement {
    if tab.profile_id.is_incognito() {
        return div().into_any_element();
    }
    match c.p.browser_theme {
        BrowserTheme::Carbon => carbon(c, tab, bar, below),
        BrowserTheme::Lagoon if below >= 120.0 && c.state.settings.show_bookmarks => {
            lagoon(c, tab, bar)
        }
        BrowserTheme::Canoe if c.state.settings.show_bookmarks => {
            compact_favorites(c, tab, bar, bar.bottom() + CANOE_FAVORITES_TOP)
        }
        _ => div().into_any_element(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bookmark_bitmaps_and_bundled_marks_use_the_same_tile_treatment() {
        use crate::primitives::{favicon::favicon_from_rgba, web_image};
        for site in [
            SiteIcon::Github,
            SiteIcon::Figma,
            SiteIcon::Spotify,
            SiteIcon::Youtube,
            SiteIcon::Gmail,
            SiteIcon::Notion,
        ] {
            let pixels = web_image::thumbnail(site.bytes(false), 64).unwrap();
            let bitmap = Favicon::Image(favicon_from_rgba(pixels));
            assert_eq!(
                Mark::for_icon(&bitmap),
                Mark::for_icon(&Favicon::Site(site)),
                "{site:?}"
            );
        }
    }

    #[test]
    fn solid_favicons_keep_their_original_details() {
        let pixels = image::RgbaImage::from_pixel(16, 16, image::Rgba([8, 9, 12, 255]));
        let bitmap = crate::primitives::favicon::favicon_from_rgba(pixels);
        assert_eq!(Mark::for_icon(&Favicon::Image(bitmap)), Mark::Standard);
    }

    #[test]
    fn recent_links_follow_history_edits_and_never_cross_profiles() {
        let mut history = Arc::new(History::default());
        let first = Arc::make_mut(&mut history);
        first.record_visit("https://example.org/", "Example", None, 1);
        first.record_visit("file:///private", "Local", None, 2);
        assert_eq!(
            recent_slots(&history),
            [history.slot_of("https://example.org/"), None, None]
        );
        Arc::make_mut(&mut history).record_visit("https://new.example/", "News", None, 3);
        assert_eq!(
            recent_slots(&history)[0],
            history.slot_of("https://new.example/")
        );
        assert_eq!(
            recent_slots(&Arc::new(History::default())),
            [None; RECENT_COUNT]
        );
    }

    #[test]
    fn favorite_icon_requests_send_only_the_first_party_origin() {
        use crate::bookmarks_bar::favorites::favorite_icon_url;
        assert_eq!(
            favorite_icon_url("https://account:secret@books.example:8443/private?q=abc#settings")
                .as_deref(),
            Some("https://books.example:8443/favicon.ico"),
        );
        for invalid in [
            "data:,hello",
            "file:///private",
            "javascript:void(0)",
            "yukon://history",
        ] {
            assert!(favorite_icon_url(invalid).is_none());
        }
    }

    #[cfg(target_os = "macos")]
    #[gpui::test]
    fn home_favorites_add_edit_and_delete_the_selected_bookmark_in_every_theme(
        cx: &mut gpui::TestAppContext,
    ) {
        use crate::tests::support::{Browser, settle};
        use yukon_state::settings::SettingsPatch;
        let browser = Browser::open_themed(cx);
        cx.simulate_window_resize(
            browser.handle.into(),
            gpui::size(gpui::px(1360.), gpui::px(852.)),
        );
        let home = browser.new_tab(cx, "");
        browser.activate_tab(cx, &home);
        let profile = browser.profile();
        let address = "https://favorite.example/old";
        let changed = "https://news.example/article";
        browser.act(
            cx,
            yukon_state::Action::RecordVisit {
                profile: profile.clone(),
                title: "History".into(),
                url: address.into(),
                favicon: None,
            },
        );
        let menu = |cx: &mut gpui::TestAppContext, selector, choice| {
            let at = browser.drawn(cx, selector).center();
            let mut visual = browser.visual(cx);
            visual.simulate_mouse_down(at, MouseButton::Right, gpui::Modifiers::none());
            visual.simulate_mouse_up(at, MouseButton::Right, gpui::Modifiers::none());
            visual.run_until_parked();
            browser.redraw(cx);
            browser.click(cx, choice);
        };
        for theme in ["lagoon", "carbon", "canoe"] {
            browser.patch(cx, SettingsPatch::new().set("browserTheme", theme));
            settle(&browser, cx);
            browser.click(cx, "ntp-add-favorite");
            browser.click(cx, "bookmark-dialog-field:Name");
            browser.typed(cx, "First");
            browser.click(cx, "bookmark-dialog-field:URL");
            browser.typed(cx, address);
            browser.click(cx, "bookmark-dialog-button:Save");
            settle(&browser, cx);
            let selector = if theme == "carbon" {
                "ntp-favorite-0"
            } else {
                "ntp-link-0"
            };
            let id = browser
                .state()
                .bookmarks_of(&profile)
                .unwrap()
                .find_url(address)
                .unwrap()
                .id()
                .clone();
            menu(cx, selector, "bookmark-menu:Edit Bookmark…");
            browser.click(cx, "bookmark-dialog-field:Name");
            browser.keys(cx, "cmd-a");
            browser.typed(cx, "Edited");
            browser.click(cx, "bookmark-dialog-field:URL");
            browser.keys(cx, "cmd-a");
            browser.typed(cx, changed);
            browser.click(cx, "bookmark-dialog-button:Save");
            settle(&browser, cx);
            let state = browser.state();
            let tree = state.bookmarks_of(&profile).unwrap();
            assert!(tree.find_url(address).is_none());
            let updated = tree.find_url(changed).unwrap();
            assert_eq!(updated.id(), &id);
            assert_eq!(updated.title(), "Edited");

            let pixels = image::RgbaImage::from_pixel(16, 16, image::Rgba([54, 90, 128, 255]));
            let page_icon = crate::primitives::favicon::favicon_from_rgba(pixels);
            browser
                .host
                .set_page_favicon(changed, Arc::clone(&page_icon));
            let link = Link {
                bookmark: Some(&id),
                url: changed,
                title: updated.title(),
                icon: Some("data:image/png;base64,invalid"),
            };
            assert!(matches!(
                link.resolve(browser.host.as_ref(), &profile),
                Favicon::Image(found) if Arc::ptr_eq(&found, &page_icon)
            ));

            browser.act(
                cx,
                yukon_state::Action::RecordVisit {
                    profile: profile.clone(),
                    title: "History at the edited address".into(),
                    url: changed.into(),
                    favicon: None,
                },
            );
            settle(&browser, cx);
            menu(cx, selector, "bookmark-menu:Remove Bookmark");
            settle(&browser, cx);
            assert!(
                browser.bounds(cx, selector).is_none(),
                "{theme} must not repopulate favorites from history"
            );
            assert!(
                browser
                    .state()
                    .bookmarks_of(&profile)
                    .unwrap()
                    .get(id.as_str())
                    .is_none()
            );
            let state = browser.state();
            let history = state.history_of(&profile).unwrap();
            assert!(history.get(address).is_some());
            assert!(history.get(changed).is_some());
            assert_eq!(browser.active(), home);
        }
    }

    #[test]
    fn add_site_accepts_web_links_only() {
        use crate::bookmarks_bar::dialog::favorite_url as bookmark_url;
        assert!(bookmark_url("example.com").is_some());
        assert!(bookmark_url("https://example.com/page").is_some());
        for invalid in [
            "",
            "javascript:alert(1)",
            "data:text/plain,a",
            "file:///tmp/test",
            "https://user:secret@example.org/private",
            "chrome://settings",
        ] {
            assert_eq!(bookmark_url(invalid), None);
        }
    }
}
