use super::{Home, Origin, Request, Row, Session, Tool};
use crate::host::UiHost;
use crate::i18n::t;
use crate::keybindings::Dismiss;
use crate::look::Palette;
use crate::ntp::personalize::{
    BUTTON, INSET, PANEL_GAP_ABOVE_BUTTON, PANEL_PRIORITY, PersonalizeCorner,
};
use crate::primitives::controls::{ButtonKind, IconButton, PushButton, Segmented, tooltip};
use crate::primitives::icons::{Icon, icon};
use crate::primitives::list::ListRow;
use crate::primitives::text_input::{InputEvent, InputStyle, TextInput, focus_input};
use crate::primitives::tokens::{opacity, space, typography::TextRole};
use crate::scale::px;
use crate::window::layout::Rect;
use gpui::{
    AnyElement, App, Context, Entity, FocusHandle, IntoElement, MouseButton, SharedString, Window,
    div, prelude::*,
};
use std::sync::Arc;
use yukon_state::tabs::Tab;
use yukon_theme::{BrowserTheme, layout::home::tools, tokens::radius};

mod deck;
mod hub;
mod mixer;
pub(super) mod mount;
mod notes;
mod picker;
mod preview;
pub(crate) mod shelf;
mod spatial;

struct HomeTools {
    home_page: bool,
    theme: Option<BrowserTheme>,
    p: Palette,
    page: Rect,
}

struct Hub {
    focus: FocusHandle,
    input: Option<Entity<TextInput>>,
    open: bool,
    category: usize,
    editing: notes::Editing,
    palette: Palette,
    deck: deck::Cursor,
    spatial: spatial::Camera,
    gallery: preview::Gallery,
    pending: Option<gpui::Task<()>>,
    compared: u64,
    session: Session,
    origin: Origin,
    navigation: u64,
    generation: u64,
    host: Arc<dyn UiHost>,
}

impl HomeTools {
    fn tiles(&self, home: &Home, ui: &Entity<Hub>, bottom: f32) -> AnyElement {
        let p = &self.p;
        let limit = if self.page.h < 430. {
            0
        } else {
            ((self.page.w - 156.) / 206.).floor().clamp(0., 3.) as usize
        };
        div()
            .absolute()
            .right(px(INSET))
            .bottom(px(bottom))
            .flex()
            .gap(px(space::S))
            .children(home.tiles.iter().take(limit).enumerate().map(|(i, row)| {
                let ui = ui.clone();
                let palette = *p;
                PushButton::press_target(
                    ("home-tile", i),
                    row.title.clone(),
                    move |_, window, cx| {
                        ui.update(cx, |ui, cx| ui.show(Tool::Tiles, &palette, window, cx));
                    },
                )
                .w(px(196.))
                .px(px(space::L))
                .py(px(space::M))
                .rounded(px(radius::card()))
                .bg(p.panel)
                .border_1()
                .border_color(p.panel_border)
                .hover(|el| el.border_color(p.accent))
                .child(
                    TextRole::Caption
                        .apply(div())
                        .text_color(p.text_secondary)
                        .truncate()
                        .child(row.title.clone()),
                )
                .child(
                    TextRole::BodyStrong
                        .apply(div())
                        .text_color(p.text)
                        .truncate()
                        .child(row.detail.clone()),
                )
            }))
            .into_any_element()
    }

    fn row(
        &self,
        i: usize,
        row: &Row,
        tool: Tool,
        ui: &Entity<Hub>,
        session_busy: bool,
    ) -> AnyElement {
        let p = &self.p;
        let compact = matches!(
            tool,
            Tool::Parking | Tool::Islands | Tool::Stack | Tool::Gestures
        ) || tool == Tool::Json && !row.section
            || matches!(tool, Tool::Requests | Tool::Assets)
                && !row.section
                && row.buttons.len() == 1
                && row.buttons[0].action.starts_with("detail:");
        let heading = tool == Tool::Parking && row.section;
        let single_action = matches!(tool, Tool::Collections | Tool::Pairs | Tool::Snooze)
            && !row.section
            && row.buttons.len() == 1;
        let inline = !row.title.is_empty()
            && (single_action
                || compact && (row.buttons.len() <= 1 || self.page.w >= tools::GRID_MIN_WIDTH));
        let text = div()
            .min_w_0()
            .flex()
            .when(inline, |el| el.flex_1())
            .when(heading, |el| el.items_center().gap(px(space::S)))
            .when(!heading, |el| el.flex_col().gap(px(space::XS)))
            .when(!row.title.is_empty(), |body| {
                body.child(
                    TextRole::BodyStrong
                        .apply(div())
                        .text_color(p.text)
                        .when(compact, |text| text.truncate())
                        .child(row.title.clone()),
                )
            })
            .when(!row.detail.is_empty(), |body| {
                let role = if compact {
                    TextRole::Caption
                } else {
                    TextRole::Body
                };
                body.child(
                    role.apply(div())
                        .whitespace_normal()
                        .text_color(p.text_secondary)
                        .when(compact, |text| text.truncate())
                        .when(heading, |text| {
                            text.flex_none()
                                .px(px(space::S))
                                .rounded(px(radius::control()))
                                .bg(p.accent.opacity(opacity::WASH))
                        })
                        .child(row.detail.clone()),
                )
            })
            .when_some(row.meter, |body, level| {
                body.child(
                    crate::primitives::controls::progress_bar(
                        f32::from(level.min(100)) / 100.,
                        p.control,
                        p.accent,
                    )
                    .height(space::XS),
                )
            });
        div()
            .ml(px(
                (row.depth.min(6) as f32 * space::L).min(self.page.w * 0.18)
            ))
            .flex()
            .when(inline, |el| el.items_center())
            .when(!inline, |el| el.flex_col())
            .min_w_0()
            .gap(px(space::M))
            .p(px(space::L))
            .rounded(px(radius::control()))
            .border_1()
            .border_color(p.panel_border)
            .debug_selector(move || format!("tools-row-{i}"))
            .when(row.section, |el| {
                el.bg(p.panel.blend(p.accent.opacity(opacity::WASH)))
                    .border_color(p.accent.opacity(opacity::MARKER))
            })
            .when(row.parked, |el| {
                el.border_b_2()
                    .border_color(p.accent.opacity(opacity::MARKER))
            })
            .when(inline && (row.section || tool == Tool::Parking), |el| {
                let glyph = if tool == Tool::Gestures {
                    Icon::Compass
                } else if row.section {
                    Icon::Folder
                } else {
                    Icon::Globe
                };
                el.child(icon(
                    glyph,
                    space::XL,
                    if row.parked || row.section {
                        p.accent
                    } else {
                        p.text_secondary
                    },
                ))
            })
            .when(!row.title.is_empty() || !row.detail.is_empty(), |body| {
                body.child(text)
            })
            .when(row.volume.is_some() && tool == Tool::Mixer, |body| {
                body.child(self.volume_control(i, row, ui))
            })
            .when(!row.buttons.is_empty(), |body| {
                body.child(
                    div()
                        .flex()
                        .when(inline, |el| el.flex_none())
                        .flex_wrap()
                        .gap(px(space::S))
                        .children(row.buttons.iter().enumerate().map(|(k, b)| {
                            let ui = ui.clone();
                            let action = b.action.clone();
                            let id = SharedString::from(format!("tool-row-{i}-{k}"));
                            let activate =
                                move |_: &gpui::ClickEvent, window: &mut Window, cx: &mut App| {
                                    ui.update(cx, |hub, cx| {
                                        if !hub.session.busy && hub.session.selected == Some(tool) {
                                            if tool == Tool::Wheel && action == "wheel:open" {
                                                hub.reset(false, cx);
                                                window.dispatch_action(
                                                    Box::new(crate::window::wheel::OpenWheel),
                                                    cx,
                                                );
                                            } else if tool == Tool::Cinema && action == "cinema:enter" {
                                                if let Some(video) = hub.session.panel.video {
                                                    let start = crate::window::browser_window::StartCinema {
                                                        tab: hub.origin.tab.clone(),
                                                        navigation: hub.navigation,
                                                        generation: hub.generation,
                                                        video,
                                                    };
                                                    hub.reset(false, cx);
                                                    window.dispatch_action(Box::new(start), cx);
                                                }
                                            } else {
                                                hub.request(tool, action.clone(), cx);
                                            }
                                        }
                                    });
                                };
                            if let Some(color) = b.swatch.and_then(picker::highlight_color) {
                                return crate::primitives::controls::color_swatch(
                                    id,
                                    b.label.clone(),
                                    color,
                                    false,
                                )
                                .on_click(activate)
                                .tooltip(tooltip(b.label.clone().into(), p))
                                .into_any_element();
                            }
                            div()
                                .debug_selector(move || format!("tool-row-{i}-{k}"))
                                .child(
                                    PushButton::new(id, b.label.clone(), p)
                                        .disabled(session_busy)
                                        .on_click(activate),
                                )
                                .into_any_element()
                        })),
                )
            })
            .into_any_element()
    }

    fn panel(&self, ui: &Entity<Hub>, cx: &App) -> AnyElement {
        let hub = ui.read(cx);
        let p = &self.p;
        let session = &hub.session;
        let focus = hub.focus.clone();
        let close = ui.clone();
        let dismiss = ui.clone();
        let outside = ui.clone();
        let back = ui.clone();
        let submit = ui.clone();
        let switch = ui.clone();
        let expanded = !hub.gallery.is_empty();
        let width = self.page.w;
        let (side, _, base) = PersonalizeCorner::button_bounds(self.theme);
        let bottom = if self.home_page {
            base + side + PANEL_GAP_ABOVE_BUTTON
        } else {
            INSET
        };
        let narrow = width < tools::GRID_MIN_WIDTH;
        let tight = width < 520.;
        let header = BUTTON + space::M + 2. * space::L;
        let editing = session.panel.editor.is_some();
        let working = session.busy
            && (session.selected != Some(Tool::Mixer) || session.panel.rows.is_empty());
        let controls = if hub.input.is_some() && !editing {
            BUTTON + space::XL
        } else {
            0.
        };
        let reserved = bottom + header + controls;
        let height = (self.page.h - reserved).clamp(
            96.,
            if expanded {
                tools::GALLERY_HEIGHT
            } else {
                548.
            },
        );
        let body = div()
            .flex()
            .flex_col()
            .gap(px(space::M))
            .p(px(space::L))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(space::M))
                    .when(session.selected.is_some(), |head| {
                        head.child(
                            IconButton::new("tools-back", Icon::ChevronLeft, p)
                                .selector("tools-back")
                                .label(t("Back"))
                                .on_click(move |_, window, cx| {
                                    back.update(cx, |hub, cx| {
                                        hub.dismiss(true, cx);
                                        window.focus(&hub.focus, cx);
                                    });
                                }),
                        )
                    })
                    .when_some(session.selected, |head, tool| {
                        head.child(picker::heading(tool, p))
                    })
                    .when(session.selected.is_none(), |head| {
                        head.child(
                            Segmented::new("tools-category", hub.category, p)
                                .selector("tools-category")
                                .label(t("Yukon tools"))
                                .option(t("Overview"), tight.then_some(Icon::Grid))
                                .option(t("Tabs"), tight.then_some(Icon::Tabs))
                                .option(t("Materials"), tight.then_some(Icon::Folder))
                                .option(
                                    if narrow { t("Dev") } else { t("Development") },
                                    tight.then_some(Icon::Hammer),
                                )
                                .option(t("Protection"), tight.then_some(Icon::Shield))
                                .option(t("Style"), tight.then_some(Icon::Palette))
                                .option(t("Sessions"), tight.then_some(Icon::Briefcase))
                                .on_select(move |index, window, cx| {
                                    switch.update(cx, |hub, cx| {
                                        hub.category = index;
                                        hub.reset(true, cx);
                                        window.focus(&hub.focus, cx);
                                    })
                                }),
                        )
                    })
                    .child(
                        IconButton::new("tools-close", Icon::XMark, p)
                            .selector("tools-close")
                            .label(t("Close"))
                            .on_click(move |_, _, cx| {
                                close.update(cx, |ui, cx| ui.dismiss(false, cx))
                            }),
                    ),
            )
            .when_some(hub.input.clone().filter(|_| !editing), |body, input| {
                let label = match session.selected {
                    Some(Tool::Find | Tool::Notes) => t("Search"),
                    Some(Tool::Benches) => t("Save"),
                    Some(Tool::Localhost) => t("Add"),
                    Some(Tool::Accounts) => t("New account"),
                    _ => t("Open"),
                };
                body.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(space::S))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .debug_selector(|| "tools-prompt".into())
                                .child(input),
                        )
                        .child(
                            PushButton::new(
                                "tools-submit",
                                session
                                    .panel
                                    .prompt
                                    .as_ref()
                                    .map_or_else(|| label.to_owned(), |form| form.button.clone()),
                                p,
                            )
                            .selector("tools-submit")
                            .kind(ButtonKind::Primary)
                            .disabled(session.busy)
                            .on_click(move |_, _, cx| submit.update(cx, |ui, cx| ui.submit(cx))),
                        ),
                )
            })
            .child(
                div()
                    .id(SharedString::from(format!(
                        "tool-scroll-{}",
                        if session.selected == Some(Tool::Mixer) {
                            0
                        } else {
                            session.sequence
                        }
                    )))
                    .debug_selector(|| "tools-list".into())
                    .overflow_y_scroll()
                    .max_h(px(height))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(space::M))
                            .when(working || !session.panel.message.is_empty(), |body| {
                                body.child(
                                    TextRole::Body
                                        .apply(div())
                                        .text_color(p.text_secondary)
                                        .child(if working {
                                            t("Working…").to_owned()
                                        } else {
                                            session.panel.message.clone()
                                        }),
                                )
                            })
                            .when_some(notes::editor(hub, ui, p, cx), |body, editor| {
                                body.child(editor)
                            })
                            .when(session.selected.is_none(), |body| {
                                body.child(self.tools(ui, width, hub.category))
                            })
                            .when_some(deck::render(hub, ui, p), |body, deck| body.child(deck))
                            .when(expanded, |body| {
                                body.child(hub.gallery.render(ui, p, width, height))
                            })
                            .when_some(session.selected, |body, tool| {
                                body.children(
                                    session
                                        .panel
                                        .rows
                                        .iter()
                                        .enumerate()
                                        .map(|(i, r)| self.row(i, r, tool, ui, session.busy)),
                                )
                            }),
                    ),
            );
        div()
            .absolute()
            .inset_0()
            .child(
                PushButton::press_target("tools-catcher", t("Close"), move |_, _, cx| {
                    cx.stop_propagation();
                    outside.update(cx, |ui, cx| ui.dismiss(false, cx));
                })
                .absolute()
                .inset_0()
                .occlude(),
            )
            .child(
                p.popover_panel("tools-panel", radius::panel())
                    .animated_panel(p.panel)
                    .debug_selector(|| "tools-panel".into())
                    .absolute()
                    .right(px(INSET))
                    .top(px(self.page.y))
                    .w(px(width))
                    .occlude()
                    .track_focus(&focus)
                    .on_action(move |_: &Dismiss, _, cx| {
                        dismiss.update(cx, |ui, cx| ui.dismiss(false, cx))
                    })
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(body),
            )
            .into_any_element()
    }
}
