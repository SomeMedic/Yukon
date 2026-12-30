use super::*;
use crate::window::chrome::Chrome;
use crate::window::place_at::PlaceAt;

pub(crate) struct ToolMount {
    ui: Entity<Hub>,
    home: Home,
}

impl ToolMount {
    pub(crate) fn for_tab(
        host: &Arc<dyn UiHost>,
        tab: Option<&Tab>,
        p: Palette,
        browser: &yukon_state::windows::BrowserWindow,
        visible: bool,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<Self> {
        let tab = tab.filter(|tab| {
            visible
                && browser.kind == yukon_state::windows::WindowKind::Main
                && browser.profile_id == tab.profile_id
                && browser.id == tab.window_id
                && !browser.profile_id.is_incognito()
                && !tab.is_incognito()
                && !tab.live.peek
        })?;
        let origin = Origin {
            window: tab.window_id.clone(),
            profile: tab.profile_id.clone(),
            tab: tab.id.clone(),
        };
        let navigation = tab.page.nav_seq;
        let home = host.fieldkit_home(&origin);
        let key = SharedString::from(format!(
            "window-tools:{}:{}:{}:{}:{}",
            origin.window, origin.profile, origin.tab, navigation, home.generation
        ));
        let ui = window.use_keyed_state(key, cx, |_, cx| {
            cx.on_release(|hub: &mut Hub, cx| hub.gallery.clear(cx))
                .detach();
            Hub {
                pending: None,
                compared: 0,
                gallery: preview::Gallery::default(),
                focus: cx.focus_handle(),
                input: None,
                open: false,
                category: 0,
                editing: notes::Editing::default(),
                palette: p,
                deck: deck::Cursor::default(),
                spatial: spatial::Camera::default(),
                session: Session::default(),
                origin: origin.clone(),
                navigation,
                generation: home.generation,
                host: host.clone(),
            }
        });
        Some(Self { ui, home })
    }

    pub(crate) fn is_open(&self, cx: &App) -> bool {
        self.ui.read(cx).open
    }

    pub(crate) fn button(&self, p: &Palette, cx: &App) -> impl IntoElement + use<> {
        let open = self.is_open(cx);
        let toggle = self.ui.clone();
        let label = t("Yukon tools");
        IconButton::floating_toolbar_surface("ntp-tools", label, space::HUGE, open, false, p)
            .aria_expanded(open)
            .debug_selector(|| "ntp-tools".into())
            .flex_none()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(move |_, window, cx| {
                cx.stop_propagation();
                toggle.update(cx, |hub, cx| {
                    hub.dismiss(!open, cx);
                    if hub.open {
                        window.focus(&hub.focus, cx);
                    }
                });
            })
            .tooltip(tooltip(label.into(), p))
            .child(
                div()
                    .size(px(space::XXXL))
                    .rounded_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .bg(if open { p.text } else { p.accent })
                    .child(icon(
                        Icon::Compass,
                        space::XL,
                        if open { p.panel } else { p.on_accent },
                    )),
            )
    }

    pub(crate) fn overlay(&self, c: &Chrome, window: &mut Window, cx: &mut App) -> AnyElement {
        let ui = &self.ui;
        let home = &self.home;
        let number = home.compare;
        if number != 0 && ui.read(cx).compared != number {
            let pending = ui.downgrade();
            let palette = *c.p;
            window.defer(cx, move |window, cx| {
                let _ = pending.update(cx, |hub, cx| {
                    if hub.compared != number {
                        hub.compared = number;
                        cx.notify();
                        if !hub.open || hub.session.selected == Some(Tool::Diff) {
                            hub.category = 3;
                            hub.show(Tool::Diff, &palette, window, cx);
                        }
                    }
                });
            });
        }
        if ui.read(cx).editing.focus {
            let pending = ui.downgrade();
            window.defer(cx, move |window, cx| {
                let _ = pending.update(cx, |hub, cx| {
                    if hub.open && hub.editing.focus {
                        hub.editing.focus = false;
                        if let Some(input) = &hub.input {
                            focus_input(input, window, cx);
                        }
                        cx.notify();
                    }
                });
            });
        }
        if let Some(map) = spatial::overlay(ui, c.p, c.layout.width, c.layout.height, cx) {
            return div()
                .absolute()
                .inset_0()
                .child(gpui::deferred(map).with_priority(PANEL_PRIORITY))
                .into_any_element();
        }
        let page = c.layout.page();
        let theme = c.layout.browser_theme;
        let home_page = c.active.is_some_and(|tab| tab.shows_new_tab());
        let limit = if ui.read(cx).gallery.is_empty() {
            tools::MAX_WIDTH
        } else {
            tools::GALLERY_WIDTH
        };
        let width = (c.layout.width - 2. * INSET).clamp(160., limit);
        let edge = crate::window::caption_buttons::page_top_clear_of_corner(
            c.layout,
            c.layout.width - INSET - width,
            width,
            page.y,
        );
        let offset = if theme.is_some() {
            space::S
        } else {
            space::HUGE + space::L
        };
        let top = edge + offset;
        let draw = HomeTools {
            p: *c.p,
            theme,
            home_page,
            page: Rect::new(0., top, width, (page.bottom() - top).max(0.)),
        };
        let (size, _, bottom) = PersonalizeCorner::button_bounds(theme);
        div()
            .absolute()
            .inset_0()
            .when(home_page && !home.tiles.is_empty(), |body| {
                body.child(div().place_at(page).child(draw.tiles(
                    home,
                    ui,
                    bottom + size + space::M,
                )))
            })
            .when(theme.is_none(), |body| {
                body.child(
                    div()
                        .absolute()
                        .top(px(edge + space::S))
                        .right(px(INSET))
                        .child(self.button(c.p, cx)),
                )
            })
            .when(self.is_open(cx), |body| {
                body.child(gpui::deferred(draw.panel(ui, cx)).with_priority(PANEL_PRIORITY))
            })
            .into_any_element()
    }
}
