use super::{
    Chrome, CommandPanel, DROPDOWN_LIST_X, Icon, IconButton, LIST_X, Msg, PanelMsg, Suggestion,
    Variant, font_title, hsla, icon, icon_button, list_below, list_height, list_room,
    suggestion_icon, themes,
};
use crate::chrome_slots::{self, SlotId};
use crate::omnibox::labels::{removable_url, row_hint, suggestion_labels};
use crate::omnibox::selection::RowOrder;
use crate::primitives::a11y::Role;
use crate::primitives::hover_fill::{bounds_probe, press_state, resolve_interaction, track_press};
use crate::primitives::suggestion::{self, row_slot};
use crate::primitives::tokens::{Curve, duration, type_size};
use crate::scale::px;
use crate::sidebar::motion_clock;
use gpui::{
    Animation, AnimationExt, AnyElement, App, Div, FontWeight, Hsla, IntoElement, RenderOnce,
    SharedString, Stateful, Window, div, prelude::*,
};
use yukon_theme::BrowserTheme;
use yukon_theme::layout::search::{self, SearchLayout};

pub(super) fn suggestion_list(
    c: &Chrome,
    panel: &CommandPanel,
    variant: Variant,
) -> Option<AnyElement> {
    let look = crate::omnibox::motion::look().map(|look| look.list);
    if !panel.list_shown() && look.as_ref().is_none_or(|l| l.height <= 0.0) {
        return None;
    }
    let themed = themes::enabled(c);
    let dropdown = variant == Variant::Dropdown;
    let selected = panel.selected_index();
    let trailing = panel.tab_scope_hint();
    let live = crate::omnibox::motion::live();
    let shown = panel.result.items.len();
    let order = RowOrder::new(shown, themed && c.p.browser_theme == BrowserTheme::Canoe);
    let metrics = SearchLayout::of(c.p.browser_theme);
    let group = themes::group(c, panel).filter(|_| themed);
    let window = c.window.id.as_str();
    let custom = chrome_slots::shown_in(SlotId::OmniboxResultRow, window)
        || chrome_slots::inspection::inspecting(SlotId::OmniboxResultRow);
    let rows_in = look.as_ref().and_then(|l| l.rows_in);
    let height = if themed {
        themes::geometry(c, panel).list
    } else {
        look.as_ref().map_or_else(
            || {
                let room = list_room(c, variant, panel.compact_at_start(&c.state.settings));
                list_height(c, variant, shown).min(room)
            },
            |look| look.height,
        )
    };
    if super::snap(c, height) <= 0.0 {
        return None;
    }
    if live
        && (panel.visible_order.replace(Some(order)) != Some(order)
            || (panel.scroll.bounds().size.height - px(height)).abs() > gpui::px(0.01))
    {
        panel.scroll.scroll_to_item(order.row(selected));
    }
    let list = div()
        .id("command-suggestions")
        .debug_selector(|| "command-suggestions-viewport".into())
        .role(Role::ListBox)
        .flex()
        .flex_col()
        .flex_none()
        .h(px(height))
        .overflow_hidden()
        .when(live, |this| this.overflow_y_scroll())
        .track_scroll(&panel.scroll)
        .map(|this| {
            if themed {
                this.p(px(search::LIST_INSET)).gap(px(search::ROW_GAP))
            } else {
                this.px(px(if dropdown { DROPDOWN_LIST_X } else { LIST_X }))
                    .pb(px(yukon_theme::fit::fit_inset(
                        height,
                        list_below(variant),
                        1,
                    )))
            }
        })
        .children((0..shown).map(|display| {
            let index = order.item(display);
            let row = suggestion_row(
                c,
                index,
                &panel.result.items[index],
                index == selected,
                (index == 0).then(|| trailing.clone()).flatten(),
                live,
            );
            let row = if custom {
                chrome_slots::compose(
                    SlotId::OmniboxResultRow,
                    window,
                    Some(&index.to_string()),
                    || row,
                )
            } else {
                row
            };
            if themed {
                let heading = group == Some(index);
                let height = metrics.row + if heading { search::GROUP_HEIGHT } else { 0. };
                return div()
                    .flex_none()
                    .h(px(height))
                    .when(heading, |this| {
                        this.child(
                            div()
                                .h(px(search::GROUP_HEIGHT))
                                .pl(px(search::ROW_PAD))
                                .pt(px(search::ICON_GAP))
                                .text_size(px(type_size::small()))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(c.p.text_secondary)
                                .child(crate::i18n::t("In the browser")),
                        )
                    })
                    .child(row);
            }
            match rows_in {
                Some((from, alpha)) if index >= from => row_slot(row).opacity(alpha),
                _ => row_slot(row),
            }
        }))
        .when_some(look.as_ref(), |this, look| {
            this.children(look.rows_out.iter().enumerate().map(|(at, s)| {
                row_slot(suggestion_row(c, shown + at, s, false, None, false))
                    .opacity(look.out_alpha)
            }))
        });
    Some(if themed && live && shown > 0 && !c.look.high_contrast {
        ResultList(list).into_any_element()
    } else {
        list.into_any_element()
    })
}

#[derive(IntoElement)]
struct ResultList(Stateful<Div>);

impl RenderOnce for ResultList {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let span = duration::fast();
        if motion_clock::still() || cx.reduce_motion() || !window.is_visible() || span.is_zero() {
            return self.0.into_any_element();
        }
        self.0
            .with_animation(
                "command-results-enter",
                Animation::new(span).with_easing(|t| Curve::Enter.ease(t)),
                |list, t| list.opacity(0.7 + 0.3 * t),
            )
            .into_any_element()
    }
}

fn suggestion_row(
    c: &Chrome,
    index: usize,
    s: &Suggestion,
    selected: bool,
    trailing: Option<String>,
    live: bool,
) -> AnyElement {
    let themed = themes::enabled(c);
    let switch = themed
        && matches!(
            s,
            Suggestion::Page {
                tab_id: Some(_),
                ..
            }
        );
    let hint = trailing
        .or_else(|| row_hint(s))
        .or_else(|| switch.then(|| crate::i18n::t("Switch to Tab").to_owned()));
    let mut palette = *c.p;
    if selected
        && themed
        && palette.browser_surface_fill.is_some()
        && palette.browser_theme == yukon_theme::BrowserTheme::Lagoon
        && !c.look.high_contrast
    {
        palette.text = hsla(yukon_theme::RgbaColor::WHITE);
        palette.text_secondary = palette.text.opacity(0.86);
        palette.text_tertiary = palette.text_secondary;
        palette.icon = palette.text;
    } else if switch {
        palette.text_tertiary = if palette.browser_theme == yukon_theme::BrowserTheme::Lagoon {
            palette.accent
        } else {
            palette.text_secondary
        };
    }
    let p = &palette;
    let removable = live && removable_url(Some(s)).is_some();
    let group = SharedString::from(format!("suggestion-row-{index}"));
    let pick = c.emit.clone();
    let remove = c.emit.clone();
    let remove_shown = removable;
    let (title, detail) = suggestion_labels(s);
    let detail = match s {
        Suggestion::Page { url, .. } if switch => {
            let host = yukon_state::omnibox::url::host_of(url);
            (!host.is_empty()).then_some(host)
        }
        Suggestion::Search {
            engine,
            bang: false,
            ..
        } if themed => Some(crate::i18n::tf(
            "Search with {engine}",
            &[("engine", engine.as_str())],
        )),
        _ => detail,
    };
    let spoken = suggestion::spoken(&title, detail.as_deref());
    let parsed_hint = hint.map(|hint| {
        match hint
            .strip_suffix("  \u{21e5}")
            .or_else(|| hint.strip_suffix('\u{21e5}'))
        {
            Some(prefix) => (prefix.trim_end().to_owned(), true),
            None => (hint, false),
        }
    });
    let spoken = match &parsed_hint {
        Some((label, true)) => format!("{spoken} \u{2014} {label}, Press Tab"),
        Some((label, false)) => format!("{spoken} \u{2014} {label}"),
        None => spoken,
    };
    let spoken = crate::i18n::shared(spoken.into());
    let row = if themed {
        suggestion::browser_option(("suggestion", index), spoken, selected, c.look)
    } else {
        suggestion::option(("suggestion", index), spoken, selected, c.look)
    };
    let row = row
        .debug_selector(move || format!("suggestion-{index}"))
        .group(group.clone())
        .when(live, |this| {
            this.on_click(move |_, window, cx| {
                pick.send(Msg::Panel(PanelMsg::Pick(index)), window, cx)
            })
        })
        .child(
            div()
                .flex_none()
                .debug_selector(move || format!("suggestion-icon-{index}"))
                .child(if themed {
                    suggestion::browser_icon(
                        c.host.as_ref(),
                        &c.window.id,
                        &c.window.profile_id,
                        c.look,
                        p,
                        s,
                    )
                    .into_any_element()
                } else {
                    suggestion_icon(c, s, p.text_secondary)
                }),
        )
        .child(
            (if themed {
                suggestion::browser_title(p, title, detail)
            } else {
                suggestion::title(p, title, detail, None)
            })
            .debug_selector(move || format!("suggestion-title-{index}")),
        )
        .child(div().flex_1())
        .when_some(parsed_hint, |this, (label, has_tab)| {
            this.child(
                suggestion::hint(p, label, has_tab)
                    .debug_selector(move || format!("suggestion-hint-{index}")),
            )
        })
        .when(themed && selected && index == 0 && !removable, |this| {
            this.child(icon(Icon::Return, font_title(), p.text_secondary))
        });
    let remove_button = remove_shown.then(|| {
        div()
            .debug_selector(move || format!("suggestion-remove-{index}"))
            .flex_none()
            .child(
                IconButton::new(("suggestion-remove", index), Icon::XMark, p)
                    .size(icon_button::S)
                    .tooltip("Remove from History", c.p)
                    .on_click(move |_, window, cx| {
                        remove.send(Msg::Panel(PanelMsg::Remove(index)), window, cx);
                    }),
            )
    });
    if themed && live {
        return ResultFeedback {
            row,
            index,
            selected,
            hover: p.command_hover,
            remove_button,
        }
        .into_any_element();
    }
    row.when_some(remove_button, |row, button| {
        row.child(button.when(!selected, |button| {
            button
                .opacity(0.)
                .group_hover(group, |style| style.opacity(1.))
        }))
    })
    .into_any_element()
}

#[derive(IntoElement)]
struct ResultFeedback {
    row: Stateful<Div>,
    index: usize,
    selected: bool,
    hover: Hsla,
    remove_button: Option<Div>,
}

impl RenderOnce for ResultFeedback {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = press_state(&("suggestion", self.index).into(), window, cx);
        let shown = resolve_interaction(
            &state,
            None,
            |hover, pressed| hover || pressed,
            motion_clock::still() || !window.is_visible(),
            window,
            cx,
        );
        track_press(self.row, &state)
            .child(bounds_probe(&state))
            .when(!self.selected && shown.fill > 0., |row| {
                row.bg(self.hover.opacity(shown.fill))
            })
            .when_some(self.remove_button, |row, button| {
                row.child(button.opacity(if self.selected { 1. } else { shown.fill }))
            })
    }
}

#[cfg(all(test, target_os = "macos"))]
#[gpui::test]
fn themed_results_keep_geometry_and_follow_keys_during_entry(cx: &mut gpui::TestAppContext) {
    use crate::tests::support::{Browser, FRAME, SteppedClock};
    use yukon_state::settings::SettingsPatch;

    let _clock = SteppedClock::start();
    for theme in ["lagoon", "carbon", "canoe"] {
        let browser = Browser::open_themed(cx);
        browser.patch(cx, SettingsPatch::new().set("browserTheme", theme));
        browser.redraw(cx);
        browser.keys(cx, "cmd-t");
        browser.typed(cx, "example.com");
        browser.redraw(cx);
        let viewport = browser.drawn(cx, "command-suggestions-viewport");
        browser.drawn(cx, "suggestion-1");
        for (key, index) in [("down", 1), ("up", 0)] {
            motion_clock::advance(FRAME);
            cx.executor().advance_clock(FRAME);
            browser.keys(cx, key);
            browser.redraw(cx);
            assert_eq!(
                browser.view(cx, |view| view.panel.selected_index()),
                index,
                "{theme}"
            );
            assert_eq!(
                browser.drawn(cx, "command-suggestions-viewport"),
                viewport,
                "{theme}"
            );
        }
        browser.remove_window(cx);
    }
}
