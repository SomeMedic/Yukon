use super::*;
use crate::i18n::tf;
use crate::primitives::a11y::{Accessible, Role};
use crate::primitives::controls::{CloseButton, popover};
use crate::primitives::list::ListRowDensity;
use crate::window::chrome::Chrome;
use gpui::{ExternalItems, ExternalPaths, Image};
use std::path::PathBuf;
use yukon_state::downloads::FileIdentity;
use yukon_theme::layout::panel;
use yukon_theme::tokens::{icon_button, popover_width};

#[cfg(test)]
mod tests;
mod transfer;

pub enum ShelfValue {
    Text(String),
    Link(String),
    File(PathBuf, FileIdentity),
    Image(Arc<Image>),
}

pub enum ShelfAction {
    Inspect,
    Add(u64, Vec<ShelfValue>),
    Clear(u64),
    Remove(u64, u64),
    Fold(u64),
    Hide(u64),
    Message(u64, &'static str),
}

#[derive(Clone, Default)]
pub struct ShelfSnapshot {
    pub session: u64,
    pub visible: bool,
    pub folded: bool,
    pub items: Vec<(u64, Arc<ShelfValue>)>,
    pub message: Option<&'static str>,
}

impl ShelfSnapshot {
    pub const LIMIT: usize = 24;
    pub const TEXT_BYTES: usize = 64 * 1024;
    pub const IMAGE_BYTES: usize = 8 * 1024 * 1024;
}

#[derive(Clone)]
struct Target {
    host: Arc<dyn UiHost>,
    origin: Origin,
    session: u64,
    navigation: u64,
}

impl Target {
    fn send(&self, action: ShelfAction) -> ShelfSnapshot {
        if self
            .host
            .store()
            .snapshot()
            .active_tab(self.origin.window.as_str())
            .is_some_and(|tab| tab.id == self.origin.tab && tab.page.nav_seq == self.navigation)
        {
            self.host.fieldkit_shelf(&self.origin, action)
        } else {
            ShelfSnapshot::default()
        }
    }

    fn item(&self, id: u64) -> Option<Arc<ShelfValue>> {
        let shelf = self.send(ShelfAction::Inspect);
        if !shelf.visible || shelf.session != self.session {
            return None;
        }
        shelf
            .items
            .into_iter()
            .find(|(key, _)| *key == id)
            .map(|(_, item)| item)
    }

    fn header(&self, shelf: &ShelfSnapshot, p: &Palette) -> gpui::Div {
        let clear = self.clone();
        let fold = self.clone();
        let close = self.clone();
        let (arrow, label) = if shelf.folded {
            (Icon::ChevronUp, t("Expand shelf"))
        } else {
            (Icon::ChevronDown, t("Collapse shelf"))
        };
        div()
            .flex()
            .items_center()
            .gap(px(space::S))
            .pl(px(panel::INSET))
            .pr(px(panel::ROW_PADDING))
            .child(icon(Icon::Archivebox, panel::ICON_SIZE, p.accent))
            .child(
                TextRole::Label
                    .apply(div())
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .child(Tool::Shelf.title()),
            )
            .child(
                TextRole::Caption
                    .apply(div())
                    .text_color(p.text_secondary)
                    .child(format!("{}/{}", shelf.items.len(), ShelfSnapshot::LIMIT)),
            )
            .when(!shelf.folded && !shelf.items.is_empty(), |header| {
                header.child(
                    IconButton::new("shelf-clear", Icon::Trash, p)
                        .size(icon_button::S)
                        .label(t("Clear shelf"))
                        .tooltip(t("Clear shelf"), p)
                        .on_click(move |_, _, _| {
                            clear.send(ShelfAction::Clear(clear.session));
                        }),
                )
            })
            .child(
                IconButton::new("shelf-fold", arrow, p)
                    .size(icon_button::S)
                    .label(label)
                    .tooltip(label, p)
                    .on_click(move |_, _, _| {
                        fold.send(ShelfAction::Fold(fold.session));
                    }),
            )
            .child(
                CloseButton::new("shelf-close", p)
                    .tooltip(t("Hide shelf"))
                    .on_click(move |_, _, _| {
                        close.send(ShelfAction::Hide(close.session));
                    }),
            )
    }

    fn row(&self, id: u64, item: &ShelfValue, p: &Palette) -> AnyElement {
        let (glyph, name) = display(item);
        let copy = self.clone();
        let remove = self.clone();
        let drag = ListRow::new(("shelf-value", id), p)
            .density(ListRowDensity::Panel)
            .height(panel::ROW_HEIGHT)
            .label(name.clone())
            .flex_1()
            .min_w_0()
            .child(icon(glyph, panel::ICON_SIZE, p.text_secondary))
            .child(
                TextRole::Body
                    .apply(div())
                    .min_w_0()
                    .flex_1()
                    .truncate()
                    .child(name),
            );
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(space::XS))
            .child(transfer::draggable(drag, self.clone(), id, p, glyph))
            .child(
                IconButton::new(("shelf-copy", id), Icon::Copy, p)
                    .size(icon_button::S)
                    .label(t("Copy"))
                    .tooltip(t("Copy"), p)
                    .on_click(move |_, window, cx| copy.copy(id, window, cx)),
            )
            .child(
                IconButton::new(("shelf-remove", id), Icon::Trash, p)
                    .size(icon_button::S)
                    .label(t("Remove from shelf"))
                    .tooltip(t("Remove from shelf"), p)
                    .on_click(move |_, _, _| {
                        remove.send(ShelfAction::Remove(remove.session, id));
                    }),
            )
            .into_any_element()
    }
}

fn display(value: &ShelfValue) -> (Icon, String) {
    match value {
        ShelfValue::Link(url) => (Icon::Link, url.chars().take(160).collect()),
        ShelfValue::Text(text) => (
            Icon::DocPlaintext,
            yukon_state::tabs::single_line(&text.trim().chars().take(160).collect::<String>()),
        ),
        ShelfValue::File(path, _) => (
            Icon::Doc,
            path.file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned(),
        ),
        ShelfValue::Image(image) => (
            Icon::Photo,
            tf(
                "{format} image · {size} KiB",
                &[
                    ("format", &image.format.extension().to_uppercase()),
                    ("size", &image.bytes.len().div_ceil(1024).to_string()),
                ],
            ),
        ),
    }
}

pub(crate) fn shelf_overlay(c: &Chrome) -> Option<AnyElement> {
    let tab = c.active?;
    let page = c.layout.page();
    if tab.is_incognito()
        || tab.shows_new_tab()
        || tab.live.peek
        || c.layout.page_full_screen
        || page.w < popover_width::COMPACT + 2. * panel::INSET
        || page.h < panel::ROW_HEIGHT * 4.
    {
        return None;
    }
    let origin = Origin {
        window: c.window.id.clone(),
        profile: c.window.profile_id.clone(),
        tab: tab.id.clone(),
    };
    let shelf = c.host.fieldkit_shelf(&origin, ShelfAction::Inspect);
    if !shelf.visible {
        return None;
    }
    let target = Target {
        host: c.host.clone(),
        origin,
        session: shelf.session,
        navigation: tab.page.nav_seq,
    };
    let p = c.p;
    let items = target.clone();
    let files = target.clone();
    let width = if shelf.folded {
        popover_width::COMPACT + panel::ROW_HEIGHT
    } else {
        popover_width::S
    };
    let width = width.min(page.w - 2. * panel::INSET);
    let list_height =
        (page.h - 4. * panel::ROW_HEIGHT).clamp(panel::ROW_HEIGHT, panel::ROW_HEIGHT * 5.);
    let hint = shelf.message.unwrap_or_else(|| {
        if shelf.items.is_empty() {
            t("Drop links, images, text or files here")
        } else {
            t("Drag an item to the page or copy it")
        }
    });
    let accent = p.accent;
    Some(
        popover("drop-shelf", p.glass, width, p)
            .absolute()
            .left(px(page.right() - panel::INSET - width))
            .bottom(px(c.layout.height - page.bottom() + panel::INSET))
            .debug_selector(|| "drop-shelf".into())
            .a11y(Role::Group, Tool::Shelf.title())
            .drag_over::<ExternalItems>(move |style, _, _, _| style.border_1().border_color(accent))
            .drag_over::<ExternalPaths>(move |style, _, _, _| style.border_1().border_color(accent))
            .on_drop(move |data: &ExternalItems, window, cx| {
                cx.stop_propagation();
                items.receive(data, window, cx);
            })
            .on_drop(move |data: &ExternalPaths, window, cx| {
                cx.stop_propagation();
                files.receive_files(data.paths(), window, cx);
            })
            .child(target.header(&shelf, p))
            .when(!shelf.folded, |body| {
                body.child(
                    TextRole::Caption
                        .apply(div())
                        .mt(px(space::XS))
                        .px(px(panel::INSET))
                        .text_color(p.text_secondary)
                        .whitespace_normal()
                        .child(hint),
                )
                .when(!shelf.items.is_empty(), |body| {
                    body.child(
                        div()
                            .id("drop-shelf-items")
                            .mt(px(space::S))
                            .px(px(panel::ROW_INSET))
                            .max_h(px(list_height))
                            .overflow_y_scroll()
                            .children(
                                shelf
                                    .items
                                    .iter()
                                    .map(|(id, item)| target.row(*id, item, p)),
                            ),
                    )
                })
            })
            .into_any_element(),
    )
}
