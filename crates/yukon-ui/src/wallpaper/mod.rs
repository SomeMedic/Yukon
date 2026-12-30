mod controls;
pub(crate) mod fit;
mod movie;
mod playback;
mod poster;
mod storage;
#[cfg(test)]
mod tests;

use gpui::{App, Global};
use std::path::{Path, PathBuf};
use storage::Kind;
use yukon_theme::BrowserTheme;

pub(crate) use controls::Picker;
pub(crate) use playback::layer;
pub(crate) use poster::{Poster, lagoon_glass};

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
struct Scene(usize);

impl Scene {
    const fn new(theme: BrowserTheme, dark: bool) -> Self {
        let base = match theme {
            BrowserTheme::Lagoon => 0,
            BrowserTheme::Carbon => 2,
            BrowserTheme::Canoe => 4,
        };
        Self(base + dark as usize)
    }

    fn is_lagoon(self) -> bool {
        self == Self::new(BrowserTheme::Lagoon, false)
            || self == Self::new(BrowserTheme::Lagoon, true)
    }

    fn name(self) -> &'static str {
        ["tide", "twilight", "silk", "ink", "paddle", "nocturne"][self.0]
    }

    fn path(self, root: &Path) -> PathBuf {
        root.join(self.name()).with_extension("media")
    }

    fn animation(self) -> &'static [u8] {
        static LOOPS: [&[u8]; 6] = [
            include_bytes!("../../assets/themes/tide.gif"),
            include_bytes!("../../assets/themes/twilight.gif"),
            include_bytes!("../../assets/themes/silk.gif"),
            include_bytes!("../../assets/themes/ink.gif"),
            include_bytes!("../../assets/themes/paddle.gif"),
            include_bytes!("../../assets/themes/nocturne.gif"),
        ];
        LOOPS[self.0]
    }
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
enum Problem {
    Size,
    Read,
    Format,
    Decode,
    Save,
}

#[derive(Clone, Copy, Default)]
struct Slot {
    custom: Option<Kind>,
    busy: bool,
    error: Option<Problem>,
    revision: usize,
}

struct Library {
    root: PathBuf,
    slots: [Slot; 6],
    previews: [poster::Preview; 6],
}

impl Global for Library {}

pub(crate) fn custom_lagoon(dark: bool, cx: &App) -> bool {
    has_custom(BrowserTheme::Lagoon, dark, cx)
}

pub(crate) fn has_custom(theme: BrowserTheme, dark: bool, cx: &App) -> bool {
    let scene = Scene::new(theme, dark);
    cx.try_global::<Library>()
        .is_some_and(|lib| lib.slots[scene.0].custom.is_some())
}

pub fn install(cx: &mut App, data_dir: &Path) {
    let root = data_dir.join("Wallpapers");
    cx.set_global(Library {
        root: root.clone(),
        slots: [Slot::default(); 6],
        previews: Default::default(),
    });
    let scan = cx.background_executor().spawn(async move {
        std::array::from_fn::<_, 6, _>(|i| storage::existing(&root, Scene(i)))
    });
    cx.spawn(async move |cx| {
        let files = scan.await;
        if files.iter().all(Option::is_none) {
            return;
        }
        cx.update(|cx| {
            let library = cx.global_mut::<Library>();
            for (slot, kind) in library.slots.iter_mut().zip(files) {
                if slot.revision == 0 {
                    slot.custom = kind;
                }
            }
            cx.refresh_windows();
        });
    })
    .detach();
}

fn begin(cx: &mut App, scene: Scene) -> Option<PathBuf> {
    let lib = cx.global_mut::<Library>();
    let slot = &mut lib.slots[scene.0];
    if slot.busy {
        return None;
    }
    slot.busy = true;
    slot.error = None;
    let root = lib.root.clone();
    cx.refresh_windows();
    Some(root)
}

fn finish(cx: &mut App, scene: Scene, result: Result<Option<Kind>, Problem>) {
    let lib = cx.global_mut::<Library>();
    let slot = &mut lib.slots[scene.0];
    slot.busy = false;
    match result {
        Ok(kind) => {
            lib.previews[scene.0] = poster::Preview::Empty;
            slot.custom = kind;
            slot.revision += 1;
        }
        Err(problem) => slot.error = Some(problem),
    }
    cx.refresh_windows();
}

fn choose(cx: &mut App, scene: Scene) {
    let paths = cx.prompt_for_paths(gpui::PathPromptOptions {
        files: true,
        directories: false,
        multiple: false,
        prompt: Some(crate::i18n::t("Choose a background").into()),
    });
    cx.spawn(async move |cx| {
        let path = match crate::file_prompt::picked_path(paths).await {
            Ok(Some(path)) => path,
            Ok(None) => return,
            Err(_) => {
                cx.update(|cx| {
                    if begin(cx, scene).is_some() {
                        finish(cx, scene, Err(Problem::Read));
                    }
                });
                return;
            }
        };
        let Some(root) = cx.update(|cx| begin(cx, scene)) else {
            return;
        };
        let result = cx
            .background_executor()
            .spawn(async move { storage::save(&root, scene, &path) })
            .await;
        cx.update(|cx| finish(cx, scene, result.map(Some)));
    })
    .detach();
}

fn restore(cx: &mut App, scene: Scene) {
    let Some(root) = begin(cx, scene) else { return };
    cx.spawn(async move |cx| {
        let result = cx
            .background_executor()
            .spawn(async move { storage::reset(&root, scene) })
            .await;
        cx.update(|cx| finish(cx, scene, result.map(|_| None)));
    })
    .detach();
}
