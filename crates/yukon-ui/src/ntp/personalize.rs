mod layout;

use crate::scale::px;
use gpui::{
    AnyElement, App, ElementId, IntoElement, MouseButton, ParentElement, RenderOnce, SharedString,
    Styled, Window, div, prelude::*,
};
use yukon_state::model::{SidebarSide, TabLayout};
use yukon_state::{Action, ProfileId, ProfilePatch, WindowId};
use yukon_theme::tokens::{bar_button, capsule, icon_button, radius};
use yukon_theme::{BrowserTheme, ProfileColor, RgbaColor};

use crate::look::Palette;
use crate::msg::{Emit, Msg};
use crate::primitives::controls::{IconButton, tooltip};
use crate::primitives::icons::{Icon, icon};
use crate::primitives::tokens::space;
use crate::window::chrome::Chrome;
use layout::{Arrangement, tab_position};

pub const INSET: f32 = yukon_theme::tokens::space::XL;
pub const BUTTON: f32 = icon_button::TOOLBAR.box_size;
pub const GLYPH: f32 = bar_button::ICON_GLYPH;
pub const GLYPH_DROP: f32 = 1.5;
pub const PANEL_PRIORITY: usize = crate::window::overlay_layers::MODAL_PRIORITY;
pub const PANEL_GAP_ABOVE_BUTTON: f32 = space::M;
pub const PANEL_PAD: f32 = yukon_theme::tokens::space::XL;

struct PersonalizeUi {
    open: bool,
    selected: usize,
    focus: gpui::FocusHandle,
}

struct OpenOnLaunch;

impl gpui::Global for OpenOnLaunch {}

pub fn open_on_launch(cx: &mut App) {
    cx.set_global(OpenOnLaunch);
}

#[derive(IntoElement)]
pub struct PersonalizeCorner {
    window: WindowId,
    profile: Option<ProfileId>,
    chosen: Option<ProfileColor>,
    stored: Option<yukon_theme::ProfileTheme>,
    swatch: yukon_theme::RgbaColor,
    host: std::sync::Arc<dyn crate::host::UiHost>,
    layout: TabLayout,
    side: SidebarSide,
    arrangement: Arrangement,
    app_dark: bool,
    follows_app: bool,
    theme: Option<BrowserTheme>,
    glass: Option<AnyElement>,
    p: Palette,
    emit: Emit,
}

impl PersonalizeCorner {
    fn button_bounds(theme: Option<BrowserTheme>) -> (f32, f32, f32) {
        use yukon_theme::layout::home::{
            CARBON_BADGE, CARBON_INSET, LAGOON_CUSTOMIZE, LAGOON_CUSTOMIZE_INSETS,
        };
        match theme {
            Some(BrowserTheme::Lagoon) => {
                let [right, bottom] = LAGOON_CUSTOMIZE_INSETS;
                (LAGOON_CUSTOMIZE, right, bottom)
            }
            Some(BrowserTheme::Carbon) => (
                BUTTON,
                CARBON_INSET + 9. - BUTTON * 0.5,
                CARBON_INSET + (CARBON_BADGE - BUTTON) * 0.5,
            ),
            Some(BrowserTheme::Canoe) | None => (BUTTON, INSET, INSET - GLYPH_DROP),
        }
    }

    pub fn new(c: &Chrome, page_width: f32) -> Self {
        let profile = c.window.profile_id.clone();
        let shown = c.state.profile(profile.as_str());
        let stored = shown.and_then(|p| p.theme.as_deref().cloned());
        let swatch = shown.map_or(c.look.theme.hue(), |p| p.color.preset().spec().swatch);
        let chosen = c
            .state
            .profile(profile.as_str())
            .map(|shown| shown.color.preset());
        let theme = c.layout.browser_theme;
        let glass =
            (theme == Some(BrowserTheme::Lagoon) && c.p.glass && c.wallpaper_home()).then(|| {
                let (side, right, bottom) = Self::button_bounds(theme);
                let page = c.layout.page();
                let rect = crate::window::layout::Rect::new(
                    page.right() - right - side,
                    page.bottom() - bottom - side,
                    side,
                    side,
                );
                crate::window::browser_surface::water_glass(c, rect, capsule(side))
            });
        PersonalizeCorner {
            theme,
            glass,
            window: c.window.id.clone(),
            profile: c.state.profile(profile.as_str()).map(|_| profile),
            chosen,
            stored,
            swatch,
            host: std::sync::Arc::clone(c.host),
            layout: c.state.tab_layout(c.window.id.as_str()),
            side: c.state.settings.sidebar_side,
            arrangement: Arrangement::for_page(page_width),
            app_dark: c.look.app_dark(c.state),
            follows_app: c.state.settings.spaces_follow_appearance,
            p: *c.p,
            emit: c.emit.clone(),
        }
    }
}

fn write_theme(
    emit: &Emit,
    profile: &Option<ProfileId>,
    theme: Option<yukon_theme::ProfileTheme>,
    window: &mut Window,
    cx: &mut App,
) {
    let Some(profile) = profile.clone() else {
        return;
    };
    emit.send(
        Msg::Store(Action::UpdateProfile {
            profile,
            patch: ProfilePatch {
                theme: Some(theme.map(std::sync::Arc::new)),
                ..ProfilePatch::default()
            },
        }),
        window,
        cx,
    );
}

fn merged_personalize_theme(
    stored: Option<&yukon_theme::ProfileTheme>,
    edits_dark: bool,
    edited: yukon_theme::ProfileTheme,
) -> yukon_theme::ProfileTheme {
    match stored {
        Some(stored) if stored.dark.is_some() => {
            let mut next = stored.clone();
            if edits_dark {
                next.dark = Some(edited.look);
            } else {
                next.look = edited.look;
            }
            next.mode = edited.mode;
            next
        }
        _ => edited,
    }
}

fn theme_editor(
    corner: &PersonalizeCorner,
    selected: usize,
    ui: gpui::Entity<PersonalizeUi>,
) -> AnyElement {
    use crate::theme_editor::{
        ThemeEditor, is_untouched, preset_starting_theme, should_write_theme, with_texture,
    };
    use std::rc::Rc;
    use yukon_theme::profile_theme::LookSource;
    let original = preset_starting_theme(corner.swatch);
    let source = if corner.follows_app {
        LookSource::App
    } else {
        LookSource::Own
    };
    let edits_dark = corner
        .stored
        .as_ref()
        .is_some_and(|stored| stored.requested_dark(corner.app_dark, source));
    let (theme, editing_dark) = match corner.stored.as_ref() {
        Some(stored) if stored.dark.is_some() => (stored.resolved(edits_dark), Some(edits_dark)),
        Some(stored) => (stored.clone(), None),
        None => (original.clone(), None),
    };
    let change_emit = corner.emit.clone();
    let change_profile = corner.profile.clone();
    let change_stored = corner.stored.clone();
    let change_expected = std::cell::RefCell::new(corner.stored.clone());
    let change_original = original.clone();
    let change_host = std::sync::Arc::clone(&corner.host);
    let reset_emit = corner.emit.clone();
    let reset_profile = corner.profile.clone();
    let menu_emit = corner.emit.clone();
    let menu_profile = corner.profile.clone();
    let host = std::sync::Arc::clone(&corner.host);
    ThemeEditor {
        host: corner.host.clone(),
        shown: {
            let stored = corner.stored.clone();
            let app_dark = corner.app_dark;
            Rc::new(move |theme| {
                merged_personalize_theme(stored.as_ref(), edits_dark, theme.clone())
                    .shown(app_dark, source)
            })
        },
        id: SharedString::from(format!("personalize-theme:{}", corner.window.as_str())),
        editing_dark,
        subject: SharedString::from(
            corner
                .profile
                .as_ref()
                .map_or_else(String::new, |id| id.as_str().to_owned()),
        ),
        theme,
        start: Some(original),
        selected,
        presets: crate::theme_editor::profile_presets(
            "personalize-color:",
            corner.chosen,
            corner.profile.clone(),
            &corner.emit,
        ),
        native_form: false,
        p: corner.p,
        on_change: Rc::new(move |next, _, window, cx| {
            let merged = merged_personalize_theme(change_stored.as_ref(), edits_dark, next);
            let kept = (!is_untouched(&merged, &change_original)).then_some(merged);
            let current_stored = change_profile.as_ref().and_then(|id| {
                change_host
                    .store()
                    .snapshot()
                    .profile(id.as_str())
                    .and_then(|p| p.theme.clone())
            });
            let write = {
                let mut expected = change_expected.borrow_mut();
                should_write_theme(&mut expected, current_stored.as_deref(), kept.as_ref())
            };
            if !write {
                return;
            }
            write_theme(&change_emit, &change_profile, kept, window, cx)
        }),
        on_select: Rc::new(move |index, _, cx| {
            ui.update(cx, |ui, cx| {
                ui.selected = index;
                cx.notify();
            })
        }),
        on_reset: corner
            .stored
            .is_some()
            .then(|| -> crate::theme_editor::Action {
                Rc::new(move |window, cx| {
                    write_theme(&reset_emit, &reset_profile, None, window, cx)
                })
            }),
        on_texture: Rc::new(move |texture, window, cx| {
            let Some(profile_id) = menu_profile.as_ref() else {
                return;
            };
            let state = host.store().snapshot();
            let Some(live_profile) = state.profile(profile_id.as_str()) else {
                return;
            };
            let stored = live_profile.theme.as_deref();
            let original = preset_starting_theme(live_profile.color.preset().spec().swatch);
            let source = if state.settings.spaces_follow_appearance {
                LookSource::App
            } else {
                LookSource::Own
            };
            let system_dark = crate::look::system_dark(window.appearance());
            let app_dark = state.app_dark(system_dark);
            let edits_dark = stored.is_some_and(|s| s.requested_dark(app_dark, source));
            let current = match stored {
                Some(s) if s.dark.is_some() => s.resolved(edits_dark),
                Some(s) => s.clone(),
                None => original.clone(),
            };
            let next = with_texture(&current, texture);
            let merged = merged_personalize_theme(stored, edits_dark, next);
            let kept = (!is_untouched(&merged, &original)).then_some(merged);
            if stored.is_none() && kept.is_none() {
                return;
            }
            write_theme(&menu_emit, &menu_profile, kept, window, cx)
        }),
    }
    .render()
}

fn appearance_link(
    corner: &PersonalizeCorner,
    ui: gpui::Entity<PersonalizeUi>,
) -> impl IntoElement {
    use crate::pages::{InternalPage, OpenPlan, PageKind, plan_open};
    use crate::primitives::controls::{ButtonKind, PushButton};

    let host = std::sync::Arc::clone(&corner.host);
    let window_id = corner.window.clone();
    let emit = corner.emit.clone();
    PushButton::new("personalize-browser-theme", "Browser theme", &corner.p)
        .selector("personalize-browser-theme")
        .kind(ButtonKind::Link)
        .icon(Icon::Palette)
        .on_click(move |_, window, cx| {
            ui.update(cx, |state, cx| {
                state.open = false;
                cx.notify();
            });
            let state = host.store().snapshot();
            let url = InternalPage::Appearance.url();
            let msg = match plan_open(&state, &window_id, PageKind::Appearance) {
                OpenPlan::Activate(tab) => Msg::Store(Action::ActivateTab { tab }),
                OpenPlan::NavigateIn(tab) => Msg::Navigate { tab, input: url },
                OpenPlan::NewTab => Msg::Store(Action::NewTab {
                    window: window_id.clone(),
                    tab: yukon_state::NewTab {
                        url: Some(url),
                        ..Default::default()
                    },
                }),
            };
            emit.send(msg, window, cx);
        })
}

fn panel(
    corner: &PersonalizeCorner,
    height: gpui::Pixels,
    selected: usize,
    ui: gpui::Entity<PersonalizeUi>,
    focus: gpui::FocusHandle,
    close: impl Fn(&mut Window, &mut App) + 'static,
) -> AnyElement {
    let p = &corner.p;
    let (side, _, bottom) = PersonalizeCorner::button_bounds(corner.theme);
    let bottom = if corner.theme.is_none() {
        INSET
    } else {
        bottom
    };
    let catcher = crate::primitives::controls::PushButton::press_target(
        "personalize-catcher",
        "Close Personalize",
        move |_, window, cx| {
            cx.stop_propagation();
            close(window, cx);
        },
    )
    .absolute()
    .inset_0()
    .occlude();
    let sheet = p
        .popover_panel("personalize-panel", radius::card())
        .animated_panel(p.panel)
        .debug_selector(|| "personalize-panel".into())
        .absolute()
        .right(px(INSET))
        .bottom(px(bottom + side + PANEL_GAP_ABOVE_BUTTON))
        .occlude()
        .track_focus(&focus)
        .on_mouse_down(MouseButton::Left, move |_, window, cx| {
            if !window.default_prevented() && focus.contains_focused(window, cx) {
                window.focus(&focus, cx);
            }
            cx.stop_propagation();
        })
        .child(
            div()
                .id("personalize-scroll")
                .max_h(height - px(INSET + bottom + side + PANEL_GAP_ABOVE_BUTTON))
                .overflow_y_scroll()
                .child(
                    div()
                        .w(px(corner.arrangement.panel_width()))
                        .p(px(PANEL_PAD))
                        .flex()
                        .when(!corner.arrangement.side_by_side(), |this| this.flex_col())
                        .gap(px(PANEL_PAD))
                        .child(
                            div()
                                .flex_none()
                                .flex()
                                .flex_col()
                                .gap(px(space::M))
                                .when(corner.theme.is_some(), |body| {
                                    body.child(appearance_link(corner, ui.clone()))
                                })
                                .child(theme_editor(corner, selected, ui)),
                        )
                        .child(tab_position(corner)),
                ),
        );
    div()
        .absolute()
        .inset_0()
        .child(catcher)
        .child(sheet)
        .into_any_element()
}

impl RenderOnce for PersonalizeCorner {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = window.use_keyed_state(
            ElementId::Name(SharedString::from(format!(
                "personalize:{}",
                self.window.as_str()
            ))),
            cx,
            |_, cx| PersonalizeUi {
                open: cx.has_global::<OpenOnLaunch>(),
                selected: 0,
                focus: cx.focus_handle(),
            },
        );
        let open = state.read(cx).open;
        let selected = state.read(cx).selected;
        let panel_focus = state.read(cx).focus.clone();
        let editor_ui = state.clone();
        let p = self.p;
        let toggle = state.clone();
        let close = state;
        let (side, right, bottom) = Self::button_bounds(self.theme);
        let lagoon = self.theme == Some(BrowserTheme::Lagoon);
        let symbol = if self.theme.is_some() {
            Icon::Sliders
        } else {
            Icon::Palette
        };
        let solid = lagoon && self.glass.is_none();
        let glyph = if self.glass.is_some() {
            crate::primitives::theme_bridge::hsla(RgbaColor::WHITE)
        } else if open {
            p.icon
        } else if self.theme.is_none() {
            p.text_tertiary
        } else {
            p.text.opacity(0.75)
        };
        div()
            .absolute()
            .inset_0()
            .when(open, |this| {
                this.child(
                    gpui::deferred(panel(
                        &self,
                        window.viewport_size().height,
                        selected,
                        editor_ui,
                        panel_focus,
                        move |_, cx| {
                            close.update(cx, |open, cx| {
                                open.open = false;
                                cx.notify();
                            })
                        },
                    ))
                    .with_priority(PANEL_PRIORITY),
                )
            })
            .child(
                IconButton::toolbar_surface(
                    "ntp-customize",
                    "Personalize",
                    side,
                    capsule(side),
                    open,
                    &p,
                )
                .aria_expanded(open)
                .debug_selector(|| "ntp-customize".into())
                .absolute()
                .right(px(right))
                .bottom(px(bottom))
                .children(self.glass)
                .when(solid, |button| {
                    button.bg(p.panel).border_1().border_color(p.hairline)
                })
                .cursor_pointer()
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(move |_, _, cx| {
                    cx.stop_propagation();
                    toggle.update(cx, |open, cx| {
                        open.open = !open.open;
                        cx.notify();
                    })
                })
                .tooltip(tooltip("Personalize".into(), &p))
                .child(icon(symbol, GLYPH, glyph)),
            )
            .into_any_element()
    }
}
