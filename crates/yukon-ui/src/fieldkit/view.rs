use super::{Home, Origin, Request, Row, Session, Tool};
use crate::host::UiHost;
use crate::i18n::t;
use crate::keybindings::Dismiss;
use crate::look::Palette;
use crate::ntp::personalize::{
    BUTTON, GLYPH, INSET, PANEL_GAP_ABOVE_BUTTON, PANEL_PRIORITY, PersonalizeCorner,
};
use crate::primitives::controls::{ButtonKind, IconButton, PushButton, Segmented, tooltip};
use crate::primitives::icons::{Icon, icon};
use crate::primitives::list::ListRow;
use crate::primitives::text_input::{InputEvent, InputStyle, TextInput, focus_input};
use crate::primitives::tokens::{opacity, space, typography::TextRole};
use crate::scale::px;
use crate::window::chrome::Chrome;
use crate::window::layout::Rect;
use gpui::{
    AnyElement, App, Context, Entity, FocusHandle, IntoElement, MouseButton, RenderOnce,
    SharedString, Window, div, prelude::*,
};
use std::sync::Arc;
use yukon_state::tabs::Tab;
use yukon_theme::{BrowserTheme, layout::home::tools, tokens::radius};

mod deck;
mod mixer;
mod notes;
mod picker;
pub(crate) mod shelf;

#[derive(IntoElement)]
pub(crate) struct HomeTools {
    host: Arc<dyn UiHost>,
    origin: Origin,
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
    session: Session,
    origin: Origin,
    generation: u64,
    host: Arc<dyn UiHost>,
}

impl Hub {
    fn reset(&mut self, open: bool, cx: &mut Context<Self>) {
        self.session.reset();
        self.input = None;
        self.editing = notes::Editing::default();
        self.deck = deck::Cursor::default();
        self.open = open;
        cx.notify();
    }

    fn show(&mut self, tool: Tool, p: &Palette, window: &mut Window, cx: &mut Context<Self>) {
        self.reset(true, cx);
        if tool == Tool::Notes {
            self.palette = *p;
            self.note_input(None, cx);
        } else if tool.submit().is_some() {
            let placeholder = match tool {
                Tool::Find => t("Search page text"),
                Tool::Benches => t("Workspace name"),
                _ => "https://example.com",
            };
            let input = cx.new(|cx| {
                let mut field = TextInput::new(placeholder, cx);
                field.set_style(InputStyle::palette(p), cx);
                field
            });
            cx.subscribe(&input, |ui, _, ev: &InputEvent, cx| match ev {
                InputEvent::Submit(_) => ui.submit(cx),
                InputEvent::Cancel => ui.reset(false, cx),
                _ => {}
            })
            .detach();
            focus_input(&input, window, cx);
            self.input = Some(input);
        } else {
            window.focus(&self.focus, cx);
        }
        self.request(tool, String::new(), cx);
    }

    fn submit(&mut self, cx: &mut Context<Self>) {
        if let Some(tool) = self.session.selected
            && let Some(action) = self
                .session
                .panel
                .editor
                .as_ref()
                .map(|editor| editor.save.as_str())
                .or_else(|| tool.submit())
            && !self.session.busy
        {
            self.request(tool, action.to_owned(), cx);
        }
    }

    fn request(&mut self, tool: Tool, action: String, cx: &mut Context<Self>) {
        if tool == Tool::Notes
            && action.is_empty()
            && let Some(field) = &self.input
        {
            field.update(cx, |input, cx| input.clear(cx));
        }
        let input = self.input.as_ref().map_or(String::new(), |field| {
            field.read(cx).text().trim().to_owned()
        });
        if input.len() > 8192 {
            self.session.panel.message = t("Shorten the text to 8 KB or less.").to_owned();
            cx.notify();
            return;
        }
        let sequence = self.session.begin(tool);
        if (tool == Tool::Accounts && !action.is_empty() || tool == Tool::Ghost && action == "open")
            && let Some(field) = &self.input
        {
            field.update(cx, |input, cx| input.clear(cx));
        }
        let receiver = self.host.fieldkit_request(Request {
            origin: self.origin.clone(),
            generation: self.generation,
            tool,
            action,
            input,
        });
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = receiver.await;
            let _ = this.update(cx, |hub, cx| {
                if hub.session.sequence != sequence {
                    return;
                }
                let Ok(panel) = result else {
                    hub.reset(false, cx);
                    return;
                };
                if tool == Tool::Notes {
                    hub.note_input(panel.editor.as_ref(), cx);
                }
                if hub.session.finish(sequence, panel) {
                    cx.notify();
                }
            });
        })
        .detach();
    }
}

impl HomeTools {
    pub(crate) fn new(c: &Chrome, tab: &Tab, page: Rect) -> Self {
        Self {
            host: c.host.clone(),
            p: *c.p,
            theme: c.layout.browser_theme,
            page,
            origin: Origin {
                window: c.window.id.clone(),
                profile: c.window.profile_id.clone(),
                tab: tab.id.clone(),
            },
        }
    }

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

    fn row(&self, i: usize, row: &Row, tool: Tool, ui: &Entity<Hub>) -> AnyElement {
        let p = &self.p;
        let compact = matches!(tool, Tool::Parking | Tool::Islands | Tool::Stack);
        let heading = tool == Tool::Parking && row.section;
        let inline = compact
            && !row.title.is_empty()
            && (row.buttons.len() <= 1 || self.page.w >= tools::GRID_MIN_WIDTH);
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
                let glyph = if row.section {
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
                                move |_: &gpui::ClickEvent, _: &mut Window, cx: &mut App| {
                                    ui.update(cx, |hub, cx| {
                                        if !hub.session.busy && hub.session.selected == Some(tool) {
                                            hub.request(tool, action.clone(), cx);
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
                            PushButton::new(id, b.label.clone(), p)
                                .on_click(activate)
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
        let width = (self.page.w - 2. * INSET).clamp(160., tools::MAX_WIDTH);
        let (side, _, base) = PersonalizeCorner::button_bounds(self.theme);
        let bottom = base + side + PANEL_GAP_ABOVE_BUTTON;
        let header = BUTTON + space::M + 2. * space::L;
        let editing = session.panel.editor.is_some();
        let working = session.busy
            && (session.selected != Some(Tool::Mixer) || session.panel.rows.is_empty());
        let controls = if hub.input.is_some() && !editing {
            BUTTON + space::XL
        } else {
            0.
        };
        let reserved = bottom + header + controls + INSET;
        let body = div()
            .flex()
            .flex_col()
            .gap(px(space::M))
            .p(px(space::L))
            .child(
                div()
                    .flex()
                    .items_center()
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
                    .child(picker::heading(
                        session.selected,
                        p,
                        width < tools::GRID_MIN_WIDTH,
                    ))
                    .when(session.selected.is_none(), |head| {
                        head.child(
                            Segmented::new("tools-category", hub.category, p)
                                .selector("tools-category")
                                .label(t("Yukon tools"))
                                .option(t("Overview"), None)
                                .option(
                                    if width < tools::MAX_WIDTH {
                                        t("Tabs")
                                    } else {
                                        t("Tabs and windows")
                                    },
                                    None,
                                )
                                .option(t("Materials"), None)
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
                    Some(Tool::Accounts) => t("New account"),
                    _ => t("Open"),
                };
                body.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(space::S))
                        .child(div().flex_1().min_w_0().child(input))
                        .child(
                            PushButton::new("tools-submit", label, p)
                                .kind(ButtonKind::Primary)
                                .disabled(session.busy)
                                .on_click(move |_, _, cx| {
                                    submit.update(cx, |ui, cx| ui.submit(cx))
                                }),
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
                    .max_h(px((self.page.h - reserved).clamp(96., 548.)))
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
                            .when_some(session.selected, |body, tool| {
                                body.children(
                                    session
                                        .panel
                                        .rows
                                        .iter()
                                        .enumerate()
                                        .map(|(i, r)| self.row(i, r, tool, ui)),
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
                    .bottom(px(bottom))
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

impl RenderOnce for HomeTools {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let home = self.host.fieldkit_home(&self.origin);
        let key = SharedString::from(format!(
            "home-tools:{}:{}:{}:{}",
            self.origin.window, self.origin.profile, self.origin.tab, home.generation
        ));
        let ui = window.use_keyed_state(key, cx, |_, cx| Hub {
            focus: cx.focus_handle(),
            input: None,
            open: false,
            category: 0,
            editing: notes::Editing::default(),
            palette: self.p,
            deck: deck::Cursor::default(),
            session: Session::default(),
            origin: self.origin.clone(),
            generation: home.generation,
            host: self.host.clone(),
        });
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
        let open = ui.read(cx).open;
        let toggle = ui.clone();
        let p = &self.p;
        let (size, right, bottom) = PersonalizeCorner::button_bounds(self.theme);
        let label = t("Yukon tools");
        div()
            .absolute()
            .inset_0()
            .child(self.tiles(&home, &ui, bottom + size + space::M))
            .child(
                IconButton::floating_toolbar_surface("ntp-tools", label, size, open, true, p)
                    .aria_expanded(open)
                    .debug_selector(|| "ntp-tools".into())
                    .absolute()
                    .right(px(right + size + space::M))
                    .bottom(px(bottom))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(move |_, window, cx| {
                        cx.stop_propagation();
                        toggle.update(cx, |hub, cx| {
                            hub.dismiss(!open, cx);
                            window.focus(&hub.focus, cx);
                        });
                    })
                    .tooltip(tooltip(label.into(), p))
                    .child(icon(Icon::Compass, GLYPH, p.text)),
            )
            .when(open, |body| {
                body.child(gpui::deferred(self.panel(&ui, cx)).with_priority(PANEL_PRIORITY))
            })
    }
}
