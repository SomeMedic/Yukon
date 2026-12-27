use super::{
    Chrome, MenuCtx, MenuEntry, MenuItem, Msg, hover_closes, hovers_and_moves, seeds_keyboard,
    shown_item,
};
use crate::i18n::{t, tab_count};
use crate::icon_picker::symbols::SymbolWeight;
use crate::primitives::controls::PushButton;
use crate::primitives::icons::{Icon, icon};
use crate::primitives::sheets::access::{self, DETAIL, LABEL};
use crate::scale::px;
use gpui::{
    AnyElement, FontWeight, IntoElement, ParentElement, Pixels, Point, SharedString, Styled, div,
    prelude::*,
};
use std::rc::Rc;
use yukon_theme::BrowserTheme;
use yukon_theme::layout::access::profiles::{
    self, AVATAR, FOOTER_HEIGHT, GAP, HEADING, INSET, PAD, ROW, TITLE_HEIGHT, WIDTH,
};
use yukon_theme::tokens::space;

struct Identity {
    badge: AnyElement,
    detail: String,
}

pub(super) struct ProfilePanel {
    pub(super) at: Point<Pixels>,
    width: f32,
    identities: Vec<Option<Identity>>,
}

fn anchor(theme: BrowserTheme, width: f32, height: f32, profiles: usize) -> Point<Pixels> {
    let panel_height = 2. * PAD + TITLE_HEIGHT + profiles as f32 * ROW + GAP + FOOTER_HEIGHT;
    let (x, y) = match theme {
        BrowserTheme::Lagoon => (73., 124.5),
        BrowserTheme::Carbon => (75., height - 54.5 - panel_height),
        BrowserTheme::Canoe => (width - WIDTH - 59., 83.5),
    };
    let x = x.clamp(8., (width - WIDTH - 8.).max(8.));
    gpui::point(px(x), px(y.clamp(8., (height - 8. - panel_height).max(8.))))
}

impl ProfilePanel {
    pub(super) fn new(c: &Chrome, entries: &mut Rc<Vec<MenuEntry>>) -> Option<Self> {
        let theme = c.layout.browser_theme?;
        let edit = entries
            .iter()
            .position(|entry| matches!(entry,MenuEntry::Item(item) if item.key.as_ref()=="edit"))?;
        let divider = entries
            .iter()
            .position(|entry| matches!(entry, MenuEntry::Separator))?;
        let entries = Rc::make_mut(entries);
        let settings = entries.remove(edit);
        entries.insert(
            divider,
            MenuItem::new("profile-private", "New Incognito Window")
                .icon(Icon::Incognito)
                .msg(Msg::command("newIncognitoWindow"))
                .entry(),
        );
        entries.insert(0, settings);
        let mut counts = std::collections::HashMap::new();
        for tab in c
            .state
            .tabs
            .values()
            .filter(|tab| !tab.profile_id.is_incognito())
        {
            *counts.entry(tab.profile_id.as_str()).or_insert(0usize) += 1;
        }
        let identities = entries
            .iter()
            .map(|entry| {
                let MenuEntry::Item(item) = entry else {
                    return None;
                };
                if item.key.as_ref() == "profile-private" {
                    return Some(Identity {
                        badge: div()
                            .size(px(AVATAR))
                            .flex()
                            .items_center()
                            .justify_center()
                            .bg(c.p.text.opacity(profiles::private_avatar_opacity(c.p.dark)))
                            .rounded_full()
                            .child(crate::icon_picker::symbols::symbol(
                                c.host.as_ref(),
                                "person",
                                17.,
                                AVATAR,
                                SymbolWeight::Medium,
                                c.p.text_secondary,
                            ))
                            .into_any_element(),
                        detail: t("Private browsing").into(),
                    });
                }
                let profile_id = item.key.strip_prefix("profile:")?;
                let profile = c.state.profile(profile_id)?;
                Some(Identity {
                    badge: crate::profiles::profile_badge(c.host.as_ref(), profile, AVATAR),
                    detail: tab_count(counts.get(profile_id).copied().unwrap_or_default()),
                })
            })
            .collect();
        Some(Self {
            at: anchor(theme, c.layout.width, c.layout.height, divider + 1),
            width: WIDTH.min((c.layout.width - 16.).max(0.)),
            identities,
        })
    }

    pub(super) fn render(self, ctx: &MenuCtx, entries: &[MenuEntry]) -> AnyElement {
        let p = &ctx.p;
        let edge = if p.glass {
            0.
        } else {
            crate::primitives::controls::POPOVER_BORDER
        };
        let rows =
            entries
                .iter()
                .zip(self.identities)
                .enumerate()
                .map(|(index, (entry, identity))| {
                    let MenuEntry::Item(primary) = entry else {
                        return div()
                            .flex_none()
                            .h(px(GAP))
                            .flex()
                            .flex_col()
                            .justify_center()
                            .child(access::divider(p))
                            .into_any_element();
                    };
                    let item = shown_item(primary, ctx.alternates);
                    let label = if item.key.as_ref() == "new" {
                        t("Add Profile").into()
                    } else if item.verbatim {
                        item.title.clone()
                    } else {
                        crate::i18n::shared(item.title.clone())
                    };
                    let key = SharedString::from(format!("menu-{}", primary.key));
                    let selector = key.clone();
                    let selected = ctx.highlight.first() == Some(&index);
                    let emit = ctx.emit.clone();
                    let picked = item.key.clone();
                    let msgs = item.msgs.clone();
                    let name = identity.as_ref().map_or_else(
                        || label.to_string(),
                        |identity| format!("{}, {}", label, identity.detail),
                    );
                    let row = PushButton::profile_choice(
                        key,
                        name,
                        item.checked,
                        selected,
                        p,
                        move |_, window, cx| {
                            crate::press_telemetry::note_menu_pick(&picked);
                            emit.send(Msg::Menu(None), window, cx);
                            for msg in msgs.iter().cloned() {
                                emit.send(msg, window, cx);
                            }
                        },
                    )
                    .debug_selector(move || selector.to_string());
                    let row = match identity {
                        Some(identity) => row
                            .h(px(ROW))
                            .child(identity.badge)
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .flex()
                                    .flex_col()
                                    .gap(px(profiles::DETAIL_GAP))
                                    .child(
                                        div()
                                            .truncate()
                                            .text_size(px(LABEL))
                                            .line_height(px(18.))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .child(label),
                                    )
                                    .child(
                                        div()
                                            .truncate()
                                            .text_size(px(DETAIL))
                                            .line_height(px(16.))
                                            .text_color(p.text_secondary)
                                            .child(identity.detail),
                                    ),
                            )
                            .when(item.checked, |row| {
                                row.child(
                                    icon(Icon::Check, 15., p.accent).weight(SymbolWeight::Bold),
                                )
                            }),
                        None if primary.key.as_ref() == "edit" => row
                            .h(px(TITLE_HEIGHT))
                            .px(px(space::ML))
                            .pb(px(profiles::TITLE_BOTTOM))
                            .justify_between()
                            .child(access::title(p.browser_theme, t("Profiles"), HEADING))
                            .child(
                                icon(Icon::Gear, 16., p.text_secondary)
                                    .weight(SymbolWeight::Medium),
                            ),
                        None => row
                            .h(px(FOOTER_HEIGHT))
                            .px(px(space::L))
                            .gap(px(profiles::FOOTER_GAP))
                            .text_color(p.accent)
                            .text_size(px(LABEL))
                            .font_weight(FontWeight::MEDIUM)
                            .child(icon(Icon::Plus, 16., p.accent).weight(SymbolWeight::Medium))
                            .child(div().truncate().child(label)),
                    };
                    hovers_and_moves(
                        seeds_keyboard(row, &ctx.keys, Some(vec![index])),
                        ctx.keys.clone(),
                        hover_closes(ctx, 0, index, Some(index)),
                    )
                    .into_any_element()
                });
        p.popover_panel("profile-switcher", access::corner(p.browser_theme))
            .animated_panel(p.panel)
            .debug_selector(|| "context-menu".into())
            .w(px(self.width))
            .flex()
            .flex_col()
            .text_color(p.text)
            .px(px(INSET - edge))
            .py(px(PAD - edge))
            .children(access::panel_fill(p))
            .child(
                div()
                    .id("profile-switcher-rows")
                    .debug_selector(|| "profile-switcher".into())
                    .max_h(px((ctx.room - PAD * 2.).max(ROW)))
                    .overflow_y_scroll()
                    .when_some(ctx.scrolls.first(), |rows, scroll| {
                        rows.track_scroll(scroll)
                    })
                    .flex()
                    .flex_col()
                    .children(rows),
            )
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::support::{Browser, send_and_park};
    use yukon_state::settings::SettingsPatch;

    #[test]
    fn profile_panel_stays_by_the_same_edge_as_profiles_are_added() {
        for (theme, x, y) in [
            (BrowserTheme::Lagoon, 73., 124.5),
            (BrowserTheme::Carbon, 75., 464.5),
            (BrowserTheme::Canoe, 981., 83.5),
        ] {
            assert_eq!(anchor(theme, 1360., 852., 3), gpui::point(px(x), px(y)));
            let extra = if theme == BrowserTheme::Carbon {
                ROW
            } else {
                0.
            };
            assert_eq!(
                anchor(theme, 1360., 852., 4),
                gpui::point(px(x), px(y - extra))
            );
            assert_eq!(anchor(theme, 300., 240., 7), gpui::point(px(8.), px(8.)));
        }
    }

    #[gpui::test]
    fn profile_panel_keeps_the_active_profile_when_dismissed(cx: &mut gpui::TestAppContext) {
        for theme in ["lagoon", "carbon", "canoe"] {
            let browser = Browser::open_themed(cx);
            browser.patch(cx, SettingsPatch::new().set("browserTheme", theme));
            let active = browser.profile();
            send_and_park(&browser, cx, Msg::command("openProfileMenu"));
            browser.redraw(cx);
            let panel = browser.drawn(cx, "context-menu");
            assert_eq!(panel.size.width, px(WIDTH));
            let rows = browser.drawn(cx, "profile-switcher");
            assert_eq!(rows.left() - panel.left(), px(INSET), "{theme}");
            assert_eq!(rows.top() - panel.top(), px(PAD), "{theme}");
            for selector in ["menu-edit", "menu-new", "menu-profile-private"] {
                assert!(browser.bounds(cx, selector).is_some(), "{theme} {selector}");
            }
            browser.keys(cx, "escape");
            assert!(browser.bounds(cx, "profile-switcher").is_none());
            assert_eq!(browser.profile(), active);
        }
    }
}
