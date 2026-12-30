use super::*;
use crate::primitives::file_drag::{plain_path, verified_file};
use gpui::{ClipboardEntry, ClipboardItem, ExternalDragPayload, FileDragPaths, Render};
use std::cell::Cell;
use std::path::Path;
use std::rc::Rc;

struct Preview(Icon, Palette);

impl Render for Preview {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .size(px(panel::ROW_HEIGHT))
            .flex()
            .items_center()
            .justify_center()
            .bg(self.1.panel)
            .rounded(px(radius::control()))
            .child(icon(self.0, panel::ICON_SIZE, self.1.accent))
    }
}

fn from_items(items: &ExternalItems, image: Option<Image>) -> Vec<ShelfValue> {
    if let Some(image) = image {
        return vec![ShelfValue::Image(Arc::new(image))];
    }
    if !items.urls.is_empty() {
        if items.urls.len() > ShelfSnapshot::LIMIT || items.urls.iter().any(|url| url.len() > 8192)
        {
            return Vec::new();
        }
        return items.urls.iter().cloned().map(ShelfValue::Link).collect();
    }
    items
        .text()
        .filter(|text| text.len() <= ShelfSnapshot::TEXT_BYTES)
        .map(|text| ShelfValue::Text(text.to_owned()))
        .into_iter()
        .collect()
}

fn checked(path: &Path, identity: FileIdentity) -> bool {
    verified_file(path, None) == Some(identity)
}

fn files(paths: Vec<PathBuf>) -> Option<Vec<ShelfValue>> {
    paths
        .into_iter()
        .map(|path| {
            let identity = verified_file(&path, None)?;
            Some(ShelfValue::File(path, identity))
        })
        .collect()
}

fn payload(item: &ShelfValue, ready: bool) -> Option<ExternalDragPayload> {
    Some(match item {
        ShelfValue::Text(value) => ExternalDragPayload::Text(value.clone()),
        ShelfValue::Link(value) => ExternalDragPayload::Url(value.clone()),
        ShelfValue::Image(image) => ExternalDragPayload::Image(image.clone()),
        ShelfValue::File(path, _) if ready => {
            ExternalDragPayload::Files(FileDragPaths::new([(path.clone(), false)]))
        }
        ShelfValue::File(_, _) => return None,
    })
}

fn clipboard(item: &ShelfValue) -> ClipboardItem {
    match item {
        ShelfValue::Text(value) | ShelfValue::Link(value) => {
            ClipboardItem::new_string(value.clone())
        }
        ShelfValue::Image(image) => ClipboardItem::new_image(image),
        ShelfValue::File(path, _) => {
            let paths = ExternalPaths(std::iter::once(path.clone()).collect());
            let mut item = ClipboardItem::new_string(path.to_string_lossy().into_owned());
            item.entries.insert(0, ClipboardEntry::ExternalPaths(paths));
            item
        }
    }
}

impl Target {
    fn message(&self, message: &'static str) {
        self.send(ShelfAction::Message(self.session, message));
    }

    pub(super) fn receive(&self, items: &ExternalItems, window: &mut Window, cx: &mut App) {
        if !items.paths().is_empty() {
            self.receive_files(items.paths(), window, cx);
            return;
        }
        let items = from_items(items, window.dropped_image(ShelfSnapshot::IMAGE_BYTES));
        self.send(ShelfAction::Add(self.session, items));
    }

    pub(super) fn receive_files(&self, paths: &[PathBuf], window: &mut Window, cx: &mut App) {
        if paths.is_empty()
            || paths.len() > ShelfSnapshot::LIMIT
            || paths
                .iter()
                .any(|path| path.as_os_str().len() > 8192 || !plain_path(path))
        {
            self.message(t("Drop up to 24 regular files."));
            return;
        }
        let paths = paths.to_vec();
        let target = self.clone();
        window.spawn(cx, async move |cx| {
            let values = cx.background_executor().spawn(async move { files(paths) }).await;
            let _ = cx.update(|_, _| {
                if let Some(values) = values {
                    target.send(ShelfAction::Add(target.session, values));
                } else {
                    target.message(t("Could not add these files. Choose regular files without symbolic links."));
                }
            });
        }).detach();
    }

    fn verify_file(
        &self,
        id: u64,
        window: &mut Window,
        cx: &mut App,
        done: impl FnOnce(bool, &mut Window, &mut App) + 'static,
    ) {
        let Some(value) = self.item(id) else { return };
        let ShelfValue::File(path, identity) = value.as_ref() else {
            return;
        };
        let path = path.clone();
        let identity = *identity;
        let target = self.clone();
        window
            .spawn(cx, async move |cx| {
                let ok = cx
                    .background_executor()
                    .spawn(async move { checked(&path, identity) })
                    .await;
                let _ = cx.update(|window, cx| {
                    let current = target.item(id).is_some();
                    if current && !ok {
                        target.message(t("File changed or unavailable. Drop it again."));
                    }
                    done(ok && current, window, cx);
                });
            })
            .detach();
    }

    pub(super) fn copy(&self, id: u64, window: &mut Window, cx: &mut App) {
        let Some(item) = self.item(id) else { return };
        let target = self.clone();
        let copy = move |ok: bool, _: &mut Window, cx: &mut App| {
            if ok && let Some(value) = target.item(id) {
                let copied = cx.write_to_clipboard(clipboard(&value));
                target.message(if copied {
                    t("Copied")
                } else {
                    t("Could not copy this item.")
                });
            }
        };
        if matches!(item.as_ref(), ShelfValue::File(..)) {
            self.verify_file(id, window, cx, copy);
        } else {
            copy(true, window, cx);
        }
    }
}

struct Ticket(Rc<Cell<bool>>);

pub(super) fn draggable(
    row: ListRow,
    target: Target,
    id: u64,
    p: &Palette,
    glyph: Icon,
) -> ListRow {
    let source = target.clone();
    let palette = *p;
    row.on_drag(Ticket(Rc::default()), move |ticket, _, window, cx| {
        let ghost = cx.new(|_| Preview(glyph, palette));
        ticket.0.set(false);
        if source
            .item(id)
            .is_some_and(|item| matches!(item.as_ref(), ShelfValue::File(..)))
        {
            let ready = ticket.0.clone();
            let drag = ghost.entity_id();
            source.verify_file(id, window, cx, move |ok, window, cx| {
                if cx.active_drag_view_id() == Some(drag) {
                    if ok {
                        ready.set(true);
                        window.offer_active_drag_to_platform(cx);
                    } else {
                        cx.stop_active_drag(window);
                    }
                }
            });
        }
        ghost
    })
    .native_drag_payload(move |ticket: &Ticket, _, _| {
        payload(target.item(id)?.as_ref(), ticket.0.get())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drag_preserves_each_native_type_without_duplicating_link_text() {
        let link = "https://example.test/a";
        let items = ExternalItems {
            text: Some(link.into()),
            urls: vec![link.into()],
            ..Default::default()
        };
        let batch = from_items(&items, None);
        assert_eq!(batch.len(), 1);
        assert_eq!(
            payload(&batch[0], false),
            Some(ExternalDragPayload::Url(link.into()))
        );
        let photo = Image::from_bytes(gpui::ImageFormat::Png, vec![1, 2]);
        let batch = from_items(&items, Some(photo.clone()));
        assert_eq!(batch.len(), 1);
        assert_eq!(
            payload(&batch[0], false),
            Some(ExternalDragPayload::Image(photo.into()))
        );
        let text = " a\nстрока ";
        let batch = from_items(
            &ExternalItems {
                text: Some(text.into()),
                ..Default::default()
            },
            None,
        );
        assert_eq!(
            payload(&batch[0], false),
            Some(ExternalDragPayload::Text(text.into()))
        );
        assert_eq!(clipboard(&batch[0]).text().as_deref(), Some(text));
    }

    #[test]
    fn replaced_paths_and_unverified_drags_are_blocked() {
        let scratch = std::env::temp_dir().join(format!("yukon-shelf-{}", std::process::id()));
        std::fs::create_dir(&scratch).unwrap();
        let scratch = std::fs::canonicalize(scratch).unwrap();
        let path = scratch.join("item.txt");
        std::fs::write(&path, b"example").unwrap();
        let items = files(vec![path.clone()]).unwrap();
        let ShelfValue::File(_, identity) = items[0] else {
            panic!()
        };
        assert!(checked(&path, identity));
        assert!(payload(&items[0], false).is_none());
        assert_eq!(
            payload(&items[0], true),
            Some(ExternalDragPayload::Files(FileDragPaths::new([(
                path.clone(),
                false
            )])))
        );
        std::fs::rename(&path, scratch.join("kept.txt")).unwrap();
        std::fs::write(&path, b"different").unwrap();
        assert!(!checked(&path, identity));
        assert!(files(vec![path, scratch.clone()]).is_none());
        std::fs::remove_dir_all(scratch).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn a_new_symlink_in_the_parent_path_blocks_export_even_for_the_same_file() {
        let scratch = tempfile::tempdir().unwrap();
        let parent = scratch.path().canonicalize().unwrap().join("original");
        let renamed = parent.with_file_name("renamed");
        std::fs::create_dir(&parent).unwrap();
        let path = parent.join("file");
        std::fs::write(&path, b"example").unwrap();
        let identity = verified_file(&path, None).unwrap();
        std::fs::rename(&parent, &renamed).unwrap();
        std::os::unix::fs::symlink(&renamed, &parent).unwrap();
        assert!(!checked(&path, identity));
    }
}
