use gpui::{AnyElement, Div, SharedString, Stateful, div, prelude::*};
use std::cell::RefCell;
use std::sync::{Arc, Weak};
use yukon_state::Action;
use yukon_state::bookmarks::BookmarkNode;
use yukon_state::history::History;
use yukon_state::omnibox::url::{fixup_url, site_origin};
use yukon_state::tabs::Tab;
use yukon_theme::{BrowserTheme, RgbaColor};

use crate::host::TextPrompt;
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
use crate::primitives::tokens::{self, space, typography::TextRole};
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
        PushButton::surface(("ntp-link", index), self.label(), move |event, _, _| {
            let keys = event.modifiers();
            let mode = links::open_mode_for(
                crate::keybindings::primary_held(&keys),
                keys.shift,
                keys.alt,
                false,
            );
            links::open_url(&host, &window, &current, &url, mode);
        })
        .debug_selector(move || format!("ntp-link-{index}").into())
        .tooltip(tooltip(self.label().into(), &p))
        .cursor_pointer()
        .flex()
        .items_center()
        .hover(move |style| style.bg(p.row_hover))
    }

    fn resolve(self, c: &Chrome, tab: &Tab) -> Favicon {
        crate::bookmarks_bar::bookmark_favicon(
            c.host.as_ref(),
            &tab.profile_id,
            self.url,
            self.icon,
            self.title,
        )
    }

    fn tile(self, c: &Chrome, tab: &Tab) -> AnyElement {
        let resolved = self.resolve(c, tab);
        let mark = Mark::for_icon(&resolved);
        let dark = mark != Mark::Standard;
        let side = LAGOON_FAVORITE * mark.tile_ratio();
        super::home::lagoon_tile(LAGOON_FAVORITE, dark)
            .child(self.draw(c, &resolved, mark, side, dark))
            .into_any_element()
    }

    fn glyph(self, c: &Chrome, tab: &Tab, side: f32) -> AnyElement {
        let resolved = self.resolve(c, tab);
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
                .bg(hsla(RgbaColor::WHITE))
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

fn bookmark_url(typed: &str) -> Option<String> {
    let url = fixup_url(typed)?;
    site_origin(&url)?;
    Some(url)
}

fn add(c: &Chrome, tab: &Tab, lagoon: bool) -> Stateful<Div> {
    let host = Arc::clone(c.host);
    let emit = c.emit.clone();
    let owner = c.window.id.clone();
    let profile = tab.profile_id.clone();
    let p = *c.p;
    let white = hsla(RgbaColor::WHITE);
    let ink = if lagoon { p.text } else { p.text.opacity(0.9) };
    let side = if lagoon { LAGOON_FAVORITE } else { CANOE_ADD };
    PushButton::surface("ntp-add-favorite", "Add Bookmark", move |_, window, cx| {
        let prompt = TextPrompt {
            title: t("Add Bookmark").into(),
            message: t("Bookmarks Bar").into(),
            value: String::new(),
            placeholder: "https://".into(),
            confirm: t("Add").into(),
        };
        let Some(answer) = host.prompt_in_window(owner.clone(), prompt, window, cx) else {
            emit.send(Msg::command("manageBookmarks"), window, cx);
            return;
        };
        let host = Arc::clone(&host);
        let profile = profile.clone();
        let owner = owner.clone();
        window
            .spawn(cx, async move |cx| {
                let Ok(Some(typed)) = answer.await else {
                    return;
                };
                let _ = cx.update(|_, _| {
                    let state = host.store().snapshot();
                    if !state
                        .window(owner.as_str())
                        .is_some_and(|w| w.profile_id == profile)
                    {
                        return;
                    }
                    let Some(url) = bookmark_url(&typed) else {
                        host.dispatch(Action::PushToast {
                            window: owner,
                            toast: crate::popovers::toast::toast(
                                t("Enter an HTTP or HTTPS address."),
                                yukon_state::windows::ToastKind::Info,
                                None,
                                crate::sidebar::motion_clock::now_ms(),
                            ),
                        });
                        return;
                    };
                    host.dispatch(Action::AddBookmarkAt {
                        profile,
                        parent: None,
                        index: Some(0),
                        title: host_label(&url),
                        url,
                    });
                });
            })
            .detach();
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
    .when(lagoon, |button| {
        button
            .bg(white)
            .continuous_corners()
            .shadow(tokens::shadows(&LAGOON_TILE_SHADOW, p.dark))
    })
    .when(!lagoon, |button| {
        button.border_1().border_color(p.text.opacity(0.5))
    })
    .cursor_pointer()
    .hover(move |style| style.bg(p.control_hover))
    .child(icon(
        Icon::Plus,
        if lagoon { 22.0 } else { 15.0 },
        if lagoon { hsla(RgbaColor::BLACK) } else { ink },
    ))
}

fn lagoon(c: &Chrome, tab: &Tab, bar: Rect) -> AnyElement {
    let count = ((bar.w + LAGOON_GAP) / (LAGOON_TILE + LAGOON_GAP)).floor() as usize;
    let links = favorites(c, tab, count.min(6));
    let empty = links.is_empty();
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
        }))
        .when(empty, |row| row.child(add(c, tab, true)))
        .into_any_element()
}

fn canoe(c: &Chrome, tab: &Tab, bar: Rect) -> AnyElement {
    let gap = CANOE_FAVORITES_TOP;
    let count = (((bar.w - CANOE_ADD - 9.0) / 110.0).floor() as usize).min(4);
    let links = favorites(c, tab, count);
    let max_width = (bar.w - 9.0 - CANOE_ADD) / links.len().max(1) as f32 - gap;
    div()
        .absolute()
        .left(px(bar.x + 9.0))
        .top(px(bar.bottom() + CANOE_FAVORITES_TOP))
        .w(px((bar.w - 9.0).max(0.0)))
        .flex()
        .items_center()
        .gap(px(gap))
        .children(links.into_iter().enumerate().map(|(index, link)| {
            link.button(index, c, tab)
                .max_w(px(max_width))
                .h(px(CANOE_ADD))
                .gap(px(7.0))
                .child(link.glyph(c, tab, CANOE_LINK_ICON))
                .child(
                    TextRole::TitleEmphasis
                        .apply(div())
                        .truncate()
                        .min_w_0()
                        .text_color(c.p.text)
                        .child(SharedString::from(link.label())),
                )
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
    let Some(history) = c.state.suggestion_history(&tab.profile_id) else {
        return div().into_any_element();
    };
    let max_rows = (((below - 70.0 - 72.0) / CARBON_ROW).floor() as usize).min(RECENT_COUNT);
    if max_rows == 0 {
        return div().into_any_element();
    }
    let slots = recent_slots(history);
    if slots[0].is_none() {
        return div().into_any_element();
    }
    let rows = slots
        .into_iter()
        .flatten()
        .take(max_rows)
        .filter_map(|slot| history.entry_at(slot));
    let p = *c.p;
    let label = p.text.opacity(0.60);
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
            .text_color(label)
            .hover(move |style| style.text_color(p.text))
            .child(
                TextRole::BodyEmphasis
                    .apply(div())
                    .text_size(px(CARBON_LABEL))
                    .child(t("Recent")),
            )
            .child(icon(Icon::ChevronDown, 10.0, label)),
        )
        .children(rows.enumerate().map(|(index, entry)| {
            let link = Link {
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
        }))
        .into_any_element()
}

pub(super) fn render(c: &Chrome, tab: &Tab, bar: Rect, below: f32) -> AnyElement {
    match c.p.browser_theme {
        BrowserTheme::Carbon => carbon(c, tab, bar, below),
        BrowserTheme::Lagoon if below >= 120.0 && c.state.settings.show_bookmarks => {
            lagoon(c, tab, bar)
        }
        BrowserTheme::Canoe if c.state.settings.show_bookmarks => canoe(c, tab, bar),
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
    fn add_site_accepts_web_links_only() {
        assert!(bookmark_url("example.com").is_some());
        assert!(bookmark_url("https://example.com/page").is_some());
        for invalid in [
            "",
            "javascript:alert(1)",
            "data:text/plain,a",
            "file:///tmp/test",
            "chrome://settings",
        ] {
            assert_eq!(bookmark_url(invalid), None);
        }
    }
}
