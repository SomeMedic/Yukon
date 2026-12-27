use std::collections::HashMap;
use std::io::Read;
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;
use std::sync::Arc;

use gpui::{
    AnyElement, App, Entity, IntoElement, ObjectFit, RenderImage, RenderOnce, Window, img,
    prelude::*,
};
use yukon_state::DownloadId;
use yukon_state::downloads::{Download, DownloadState, FileIdentity};
use yukon_theme::layout::library;

use super::{Ctx, DownloadsUi, file_exists};
use crate::primitives::{favicon::render_image_from_rgba, web_image};
use crate::scale::px;

const SOURCE_LIMIT: u64 = 12 * 1024 * 1024;
const PREVIEW_LIMIT: usize = 96;

#[derive(Default)]
pub(super) struct Cache(HashMap<DownloadId, Entry>);

struct Entry {
    file: FileIdentity,
    image: Option<Arc<RenderImage>>,
}

impl Cache {
    pub(super) fn prune(&mut self, items: &[Download]) {
        if self.0.is_empty() {
            return;
        }
        let mut valid = std::collections::HashSet::with_capacity(self.0.len());
        for item in items {
            if let Some(entry) = self.0.get(&item.id)
                && eligible(item) == Some(entry.file)
            {
                valid.insert(&item.id);
                if valid.len() == self.0.len() {
                    return;
                }
            }
        }
        self.0.retain(|id, _| valid.contains(id));
    }
}

fn eligible(download: &Download) -> Option<FileIdentity> {
    (download.state == DownloadState::Finished
        && download.dangerous != Some(true)
        && download.off_the_record != Some(true)
        && download.staging.is_none()
        && Path::new(&download.path).is_absolute())
    .then_some(download.file)
    .flatten()
}

fn decode(path: &str, expected: FileIdentity) -> Option<image::RgbaImage> {
    let file = std::fs::File::options()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK | libc::O_CLOEXEC)
        .open(path)
        .ok()?;
    let meta = file.metadata().ok()?;
    if !meta.is_file() || meta.len() > SOURCE_LIMIT || FileIdentity::of_file(&file)? != expected {
        return None;
    }
    let mut bytes = Vec::with_capacity(meta.len() as usize);
    (&file)
        .take(SOURCE_LIMIT + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    if bytes.len() as u64 != meta.len() || FileIdentity::of_file(&file)? != expected {
        return None;
    }
    if !matches!(
        image::guess_format(&bytes).ok()?,
        image::ImageFormat::Jpeg | image::ImageFormat::Png | image::ImageFormat::WebP
    ) {
        return None;
    }
    web_image::thumbnail(&bytes, (library::FILE_ICON * 2.) as u32)
}

pub(super) struct Preview {
    ui: Entity<DownloadsUi>,
    id: DownloadId,
    path: String,
    file: FileIdentity,
}

impl Preview {
    pub(super) fn new(ctx: &Ctx, download: &Download) -> Option<Self> {
        let file = eligible(download)?;
        file_exists(download).then(|| Self {
            ui: ctx.ui.clone(),
            id: download.id.clone(),
            path: download.path.clone(),
            file,
        })
    }

    pub(super) fn or_badge(self, badge: AnyElement) -> AnyElement {
        Tile(self, badge).into_any_element()
    }

    fn resolve(self, cx: &mut App) -> Option<Arc<RenderImage>> {
        let Self { ui, id, path, file } = self;
        ui.update(cx, |ui, cx| {
            let cache = &mut ui.thumbnails.0;
            if let Some(entry) = cache.get(&id)
                && entry.file == file
            {
                return entry.image.clone();
            }
            if cache.len() >= PREVIEW_LIMIT {
                return None;
            }
            cache.insert(id.clone(), Entry { file, image: None });
            let raster = cx
                .background_executor()
                .spawn(async move { decode(&path, file) });
            cx.spawn(async move |ui, cx| {
                let Some(image) = raster.await else { return };
                let _ = ui.update(cx, |ui, cx| {
                    if let Some(entry) = ui.thumbnails.0.get_mut(&id)
                        && entry.file == file
                    {
                        entry.image = Some(render_image_from_rgba(image));
                        cx.notify();
                    }
                });
            })
            .detach();
            None
        })
    }
}

#[derive(IntoElement)]
struct Tile(Preview, AnyElement);

impl RenderOnce for Tile {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let Some(image) = self.0.resolve(cx) else {
            return self.1;
        };
        img(image)
            .size(px(library::FILE_ICON))
            .rounded(px(yukon_theme::tokens::space::M))
            .object_fit(ObjectFit::Cover)
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn restricts_previews_to_finished_nonprivate_downloads_and_evicts_removed_items() {
        let file = tempfile::NamedTempFile::new().unwrap();
        let path = file.path().to_str().unwrap();
        let identity = FileIdentity::of(path).unwrap();
        let mut download: Download = serde_json::from_value(serde_json::json!({
            "id": "image", "state": "finished", "path": path,
        }))
        .unwrap();
        assert!(eligible(&download).is_none());
        download.file = Some(identity);
        assert_eq!(eligible(&download), Some(identity));
        let mut cache = Cache::default();
        cache.0.insert(
            download.id.clone(),
            Entry {
                file: identity,
                image: None,
            },
        );
        cache.prune(std::slice::from_ref(&download));
        assert_eq!(cache.0.len(), 1);
        cache.prune(&[]);
        assert!(cache.0.is_empty());

        download.off_the_record = Some(true);
        assert!(eligible(&download).is_none());
        download.off_the_record = None;
        download.dangerous = Some(true);
        assert!(eligible(&download).is_none());
        download.dangerous = None;
        download.staging = Some("staged".into());
        assert!(eligible(&download).is_none());
        download.staging = None;
        download.state = DownloadState::Downloading;
        assert!(eligible(&download).is_none());
    }

    #[test]
    fn reads_only_the_original_regular_file_and_bounds_the_preview() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("saved.png");
        image::RgbaImage::new(240, 120).save(&file).unwrap();
        let path = file.to_str().unwrap();
        let identity = FileIdentity::of(path).unwrap();
        let preview = decode(path, identity).unwrap();
        assert_eq!(preview.dimensions(), (86, 43));
        let alias = dir.path().join("alias.png");
        std::os::unix::fs::symlink(&file, &alias).unwrap();
        assert!(decode(alias.to_str().unwrap(), identity).is_none());
        std::fs::write(&file, b"changed").unwrap();
        assert!(decode(path, identity).is_none());
    }
}
