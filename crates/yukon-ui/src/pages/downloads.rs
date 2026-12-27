use crate::primitives::tokens::typography::TextRole;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

use crate::primitives::a11y::Accessible;
use crate::scale::px;
use gpui::{
    AnyElement, App, ClickEvent, ElementId, Entity, IntoElement, MouseButton, ObjectFit,
    ParentElement, Pixels, Point, RenderOnce, SharedString, Styled, Window, anchored, deferred,
    div, img, prelude::*,
};
use yukon_engine::DownloadCommand;
use yukon_state::downloads::{Download, DownloadList, DownloadState, TrashRequest};
use yukon_state::windows::WindowKind;
use yukon_state::{Action, BrowserState, TabId, WindowId};
use yukon_theme::layout::{library, panel};
use yukon_theme::tokens::icon_button;

use super::history_model::matches_query;
use super::links::site_link;
use super::shell::{PAGE_WIDTH, page_frame_with, page_header};
use crate::host::{HostCommand, NativeMenuItem, UiHost};
use crate::look::Palette;
use crate::primitives::controls::{
    ButtonKind, IconButton, MenuRow, PushButton, popover, progress_bar, search_field_box, separator,
};
use crate::primitives::icons::{Icon, icon};
use crate::primitives::list::{self, ListRow, group_frame};
use crate::primitives::text_input::{InputEvent, InputStyle, TextInput};
use crate::primitives::virtual_list::{self, VirtualItem, virtual_list};
use crate::window::chrome::Chrome;

pub const CARD_GAP: f32 = yukon_theme::tokens::space::XL;
pub const CARD_PAD: f32 = yukon_theme::tokens::space::XL;
pub const CARD_ICON: f32 = 36.0;
pub const CARD_TEXT_GAP: f32 = yukon_theme::tokens::space::XS;
pub const PROGRESS_HEIGHT: f32 = crate::primitives::shapes::PROGRESS_TRACK_HEIGHT;
pub const PROGRESS_TOP: f32 = 3.0;
pub const PROGRESS_MIN: f64 = 0.03;
pub const LIST_GAP: f32 = yukon_theme::tokens::space::M;
pub const LIST_END_PAD: f32 = 40.0;
pub const MENU_WIDTH: f32 = 220.0;
pub const FILE_ICON_GLYPH_SHARE: f32 = 0.62;
pub const CARD_HEIGHT: f32 = 86.0;

pub const FILE_MANAGER: &str = crate::platform_copy::FILE_MANAGER;

pub use crate::popovers::downloads::{
    awaits_keep, human_bytes as format_bytes, status_line as download_status,
};

pub(crate) fn format_duration(seconds: f64) -> String {
    let (template, n) = if seconds < 60. {
        ("{n} sec left", seconds.round().max(1.))
    } else if seconds < 3600. {
        ("{n} min left", (seconds / 60.).round())
    } else {
        ("{n} hr left", (seconds / 3600.).round())
    };
    crate::i18n::tf(template, &[("n", &n.to_string())])
}

pub fn danger_warning(download: &Download) -> &'static str {
    crate::popovers::downloads::danger_warning(download, false)
}

pub use yukon_state::downloads::download_visible_in;
use yukon_state::downloads::private_session;

#[derive(Clone, PartialEq)]
struct WindowScope {
    incognito: bool,
    private: Option<String>,
    engine: String,
}

fn window_scope(state: &BrowserState, window: &WindowId) -> Option<WindowScope> {
    let shown = state.window(window.as_str())?;
    Some(WindowScope {
        incognito: shown.kind == WindowKind::Incognito,
        private: private_session(state, &shown.profile_id),
        engine: state.engine_profile(&shown.profile_id),
    })
}

#[derive(Clone)]
pub struct ShownDownloads {
    pub held: bool,
    pub items: Rc<[Download]>,
    pub keys: Rc<[SharedString]>,
    pub revision: u64,
}

struct ShownMemo {
    list: Arc<DownloadList>,
    scope: Option<WindowScope>,
    shown: ShownDownloads,
}

crate::window::forget::window_state! {
    static SHOWN: HashMap<WindowId, ShownMemo>;
}

pub fn shown_downloads(state: &BrowserState, window: &WindowId) -> ShownDownloads {
    let scope = window_scope(state, window);
    SHOWN.with(|cell| {
        let mut memos = cell.borrow_mut();
        if let Some(memo) = memos.get(window)
            && Arc::ptr_eq(&memo.list, &state.downloads)
            && memo.scope == scope
        {
            return memo.shown.clone();
        }
        let items: Rc<[Download]> = if scope.is_some() {
            state
                .downloads
                .items()
                .iter()
                .filter(|download| download_visible_in(state, download, window))
                .cloned()
                .collect()
        } else {
            Rc::from([])
        };
        let keys = items
            .iter()
            .map(|download| SharedString::from(download.id.to_string()))
            .collect();
        let shown = ShownDownloads {
            held: items.iter().any(awaits_keep),
            items,
            keys,
            revision: virtual_list::next_revision(),
        };
        if memos
            .get(window)
            .is_none_or(|memo| !Arc::ptr_eq(&memo.list, &state.downloads))
        {
            recheck_when_finished_changed(&state.downloads);
        }
        for download in shown.items.iter() {
            known_file(download);
        }
        memos.retain(|id, _| state.window(id.as_str()).is_some());
        memos.insert(
            window.clone(),
            ShownMemo {
                list: Arc::clone(&state.downloads),
                scope,
                shown: shown.clone(),
            },
        );
        shown
    })
}

pub use super::download_files::{
    MenuScope, after_file_probe, file_exists, forget_menu_requests, probe_files_after_draw,
    recheck_file, recheck_files, trash_request,
};
use super::download_files::{known_file, recheck_when_finished_changed};

pub fn newest_draggable_download(state: &BrowserState, window: &WindowId) -> Option<Download> {
    shown_downloads(state, window)
        .items
        .first()
        .filter(|download| crate::primitives::file_drag::draggable_download(download))
        .cloned()
}

pub fn trash_download(host: &dyn UiHost, request: TrashRequest, cx: &mut App) {
    let answer = host.move_to_trash(request.clone());
    let dispatch_if = host.conditional_dispatch();
    cx.spawn(async move |_: &mut gpui::AsyncApp| {
        let moved = answer.await == Ok(true);
        recheck_file(request.path());
        if moved {
            let id = request.download.id.to_string();
            dispatch_if(
                Action::RemoveDownload { id },
                Box::new(move |state| {
                    request.still_names(state.downloads.get(request.download.id.as_str()))
                }),
            );
        }
    })
    .detach();
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DownloadMenuItem {
    WhenDone,
    Keep,
    Discard,
    Pause,
    Resume,
    Cancel,
    Open,
    Reveal,
    CopyLink,
    Remove,
    Trash,
}

pub fn download_menu_choice(id: &str) -> Option<DownloadMenuItem> {
    Some(match id {
        "whenDone" => DownloadMenuItem::WhenDone,
        "keep" => DownloadMenuItem::Keep,
        "discard" => DownloadMenuItem::Discard,
        "pause" => DownloadMenuItem::Pause,
        "resume" => DownloadMenuItem::Resume,
        "cancel" => DownloadMenuItem::Cancel,
        "open" => DownloadMenuItem::Open,
        "reveal" => DownloadMenuItem::Reveal,
        "copy" => DownloadMenuItem::CopyLink,
        "remove" => DownloadMenuItem::Remove,
        "trash" => DownloadMenuItem::Trash,
        _ => return None,
    })
}

pub fn download_menu(
    download: &Download,
    exists: bool,
    opens_when_done: bool,
) -> Vec<NativeMenuItem> {
    let downloading = download.state == DownloadState::Downloading;
    let file_exists = download.state == DownloadState::Finished && exists;
    let mut items = if awaits_keep(download) {
        vec![
            NativeMenuItem::command("keep", "Keep", "checkmark.circle"),
            NativeMenuItem::command("discard", "Discard", "xmark.circle"),
        ]
    } else if downloading {
        vec![
            NativeMenuItem::command("whenDone", "Open When Done", "").checked(opens_when_done),
            if download.paused {
                NativeMenuItem::command("resume", "Resume", "play")
            } else {
                NativeMenuItem::command("pause", "Pause", "pause")
            },
            NativeMenuItem::command("cancel", "Cancel", "xmark.circle"),
        ]
    } else {
        vec![
            NativeMenuItem::command("open", "Open", "arrow.up.forward.app").enabled(file_exists),
            NativeMenuItem::new(
                "reveal",
                crate::i18n::t(crate::platform_copy::SHOW_IN_FILE_MANAGER),
                "folder",
            )
            .enabled(file_exists),
        ]
    };
    items.push(NativeMenuItem::separator());
    items.push(
        NativeMenuItem::command("copy", "Copy Link", "link").enabled(!download.address_cleared()),
    );
    items.push(NativeMenuItem::separator());
    items.push(
        NativeMenuItem::command("remove", "Remove from List", "minus.circle").enabled(!downloading),
    );
    if file_exists {
        items.push(NativeMenuItem::new(
            "trash",
            crate::i18n::t(crate::platform_copy::MOVE_TO_TRASH),
            "trash",
        ));
    }
    items
}

mod card;
#[cfg(unix)]
mod thumbnail;

pub struct DownloadsUi {
    #[cfg(unix)]
    thumbnails: thumbnail::Cache,
    pub search: Entity<TextInput>,
    pub menu: Option<(String, Point<Pixels>)>,
    filtered: Option<Filtered>,
}

struct Filtered {
    source_revision: u64,
    query: String,
    revision: u64,
    rows: Rc<[FileRow]>,
    themed: bool,
    items: Rc<[VirtualItem]>,
    clearable: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FileGroup {
    Active,
    Day(i64),
    Earlier,
}

impl FileGroup {
    fn of(download: &Download) -> Self {
        if download.state == DownloadState::Downloading {
            Self::Active
        } else if let Some(ms) = download
            .start_time
            .filter(|time| time.is_finite() && *time > 0.)
        {
            Self::Day(super::history_model::day_start(ms as i64))
        } else {
            Self::Earlier
        }
    }

    fn label(self, now: i64) -> String {
        match self {
            Self::Active => crate::i18n::t("Now").to_owned(),
            Self::Day(start) => super::history_model::library_date(start, now, true),
            Self::Earlier => crate::i18n::t("Earlier").to_owned(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct FileRow {
    index: usize,
    heading: Option<FileGroup>,
    last: bool,
}

impl FileRow {
    fn height(self, download: &Download, first: bool, themed: bool) -> f32 {
        if !themed {
            return if download.state == DownloadState::Downloading {
                CARD_HEIGHT + PROGRESS_TOP + PROGRESS_HEIGHT + CARD_TEXT_GAP
            } else {
                CARD_HEIGHT
            };
        }
        self.library_header(first) + self.library_height(download)
    }

    fn library_header(self, first: bool) -> f32 {
        if self.heading.is_none() {
            0.
        } else if first {
            library::FILE_SECTION
        } else {
            library::FILE_SECTION + library::FILE_GROUP_SPACE
        }
    }

    fn library_height(self, download: &Download) -> f32 {
        let content = if download.state == DownloadState::Downloading {
            library::FILE_ACTIVE
        } else {
            library::FILE_ROW
        };
        if self.last {
            content
        } else {
            content + crate::primitives::tokens::THICK_HAIRLINE
        }
    }
}

fn file_rows(items: &[Download], query: &str, themed: bool) -> Vec<FileRow> {
    let mut rows: Vec<_> = items
        .iter()
        .enumerate()
        .filter(|(_, download)| matches_query(query, &[&download.filename, &download.url]))
        .map(|(index, _)| FileRow {
            index,
            heading: None,
            last: true,
        })
        .collect();
    if themed {
        rows.sort_by_key(|row| items[row.index].state != DownloadState::Downloading);
        let mut previous = None;
        let mut bucket = 0..0;
        for index in 0..rows.len() {
            let download = &items[rows[index].index];
            let group = if download.state != DownloadState::Downloading
                && download
                    .start_time
                    .is_some_and(|ms| ms.is_finite() && ms > 0. && bucket.contains(&(ms as i64)))
            {
                FileGroup::Day(bucket.start)
            } else {
                let group = FileGroup::of(download);
                if let FileGroup::Day(day) = group {
                    bucket = day..super::history_model::next_day_start(day);
                }
                group
            };
            if Some(group) != previous {
                rows[index].heading = Some(group);
                previous = Some(group);
            } else {
                rows[index - 1].last = false;
            }
        }
    }
    rows
}

impl DownloadsUi {
    fn filtered(&mut self, shown: &ShownDownloads, query: &str, themed: bool) -> &Filtered {
        let stale = self.filtered.as_ref().is_none_or(|f| {
            f.source_revision != shown.revision || f.query != query || f.themed != themed
        });
        if stale {
            #[cfg(unix)]
            self.thumbnails.prune(&shown.items);
            let rows: Rc<[FileRow]> = file_rows(&shown.items, query, themed).into();
            let items = rows
                .iter()
                .enumerate()
                .map(|(at, row)| {
                    let height = row.height(&shown.items[row.index], at == 0, themed);
                    VirtualItem::new(shown.keys[row.index].clone(), height)
                })
                .collect();
            self.filtered = Some(Filtered {
                source_revision: shown.revision,
                query: query.to_owned(),
                revision: virtual_list::next_revision(),
                rows,
                themed,
                items,
                clearable: shown
                    .items
                    .iter()
                    .any(|download| download.state != DownloadState::Downloading),
            });
        }
        self.filtered.as_ref().expect("filtered downloads")
    }
}

fn list_key(window: &WindowId, tab: &TabId) -> SharedString {
    SharedString::from(format!("downloads-page:{window}:{tab}"))
}

#[derive(Clone)]
struct Ctx {
    tab: TabId,
    window: WindowId,
    host: Arc<dyn UiHost>,
    ui: Entity<DownloadsUi>,
    p: Palette,
}

impl Ctx {
    fn command(&self, id: &str, command: DownloadCommand) {
        self.host
            .send(HostCommand::Download(id.to_owned(), command));
    }

    fn remove(&self, id: &str) {
        self.host
            .dispatch(Action::RemoveDownload { id: id.to_owned() });
    }

    fn close_menu(&self, cx: &mut App) {
        forget_menu_requests(MenuScope::Page);
        self.ui.update(cx, |ui, cx| {
            ui.menu = None;
            cx.notify();
        });
    }

    fn run(&self, download: &Download, item: DownloadMenuItem, cx: &mut App) {
        self.close_menu(cx);
        let id = download.id.as_str();
        match item {
            DownloadMenuItem::WhenDone => self
                .host
                .send(HostCommand::ToggleOpenWhenDone(id.to_owned())),
            DownloadMenuItem::Trash => {
                if let Some(request) = trash_request(download) {
                    trash_download(self.host.as_ref(), request, cx);
                }
            }
            DownloadMenuItem::Keep => self.command(id, DownloadCommand::Keep),
            DownloadMenuItem::Discard | DownloadMenuItem::Cancel => {
                self.command(id, DownloadCommand::Cancel)
            }
            DownloadMenuItem::Pause => self.command(id, DownloadCommand::Pause),
            DownloadMenuItem::Resume => self.command(id, DownloadCommand::Resume),
            DownloadMenuItem::Open => self
                .host
                .send(HostCommand::OpenDownload(download.path.clone())),
            DownloadMenuItem::Reveal => self
                .host
                .send(HostCommand::RevealPath(download.path.clone())),
            DownloadMenuItem::CopyLink => {
                let state = self.host.store().snapshot();
                if let Some(row) = state.downloads.get(id).filter(|d| !d.address_cleared()) {
                    cx.write_to_clipboard(gpui::ClipboardItem::new_string(row.url.clone()));
                    yukon_telemetry::counts::count("url_copies_uncleaned");
                }
            }
            DownloadMenuItem::Remove => self.remove(id),
        }
    }
}

#[derive(IntoElement)]
pub struct DownloadsPage {
    tab: TabId,
    window: WindowId,
    downloads: ShownDownloads,
    folder_profile: yukon_state::ProfileId,
    host: Arc<dyn UiHost>,
    p: Palette,
}

impl DownloadsPage {
    pub fn new(c: &Chrome, tab: &yukon_state::tabs::Tab) -> Self {
        DownloadsPage {
            tab: tab.id.clone(),
            window: tab.window_id.clone(),
            downloads: shown_downloads(c.state, &tab.window_id),
            folder_profile: if c.state.settings.separate_download_folders {
                tab.profile_id.suggestion_source()
            } else if c
                .state
                .profile(&c.state.settings.default_profile_id)
                .is_some()
            {
                yukon_state::ProfileId::from(c.state.settings.default_profile_id.clone())
            } else {
                c.state.last_active_profile()
            },
            host: Arc::clone(c.host),
            p: *c.p,
        }
    }
}

impl RenderOnce for DownloadsPage {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = self.p;
        let key = list_key(&self.window, &self.tab);
        let forget_key = key.clone();
        let ui = window.use_keyed_state(
            ElementId::Name(SharedString::from(format!("downloads-ui:{}", self.tab))),
            cx,
            move |_, cx| {
                virtual_list::forget(&forget_key);
                recheck_files();
                let style = InputStyle::palette(&p);
                let search = cx.new(|cx| {
                    let mut input = TextInput::new("Search downloads", cx);
                    input.set_style(style, cx);
                    input
                });
                cx.subscribe(&search, |_, _, event: &InputEvent, cx| {
                    if matches!(event, InputEvent::Changed { .. }) {
                        cx.notify();
                    }
                })
                .detach();
                DownloadsUi {
                    #[cfg(unix)]
                    thumbnails: Default::default(),
                    search,
                    menu: None,
                    filtered: None,
                }
            },
        );
        let ctx = Ctx {
            tab: self.tab.clone(),
            window: self.window.clone(),
            host: Arc::clone(&self.host),
            ui: ui.clone(),
            p,
        };
        let search = ui.read(cx).search.clone();
        if self.host.supports_browser_themes() {
            super::shell::bind_search(&self.window, &self.tab, &search, &p, cx);
        }
        let query = search.read(cx).text().to_owned();
        let themed = ctx.host.supports_browser_themes();
        let (revision, files, items, clearable) = ui.update(cx, |ui, _| {
            let filtered = ui.filtered(&self.downloads, &query, themed);
            (
                filtered.revision,
                Rc::clone(&filtered.rows),
                Rc::clone(&filtered.items),
                filtered.clearable,
            )
        });
        let action = clearable.then(|| {
            let clear = ctx.clone();
            div()
                .debug_selector(|| "downloads-clear-all".into())
                .child(
                    PushButton::new("downloads-clear-all", "Clear All", &p)
                        .kind(ButtonKind::Destructive)
                        .on_click(move |_, _, _| {
                            clear.host.dispatch(Action::ClearDownloads {
                                window: Some(clear.window.clone()),
                            });
                        }),
                )
                .into_any_element()
        });
        let field = Some(search_field_box(&search, &p));
        let header = if themed {
            super::shell::library_header(
                "Downloads",
                field,
                downloads_folder_action(&ctx, &self.folder_profile),
                action,
                &p,
            )
        } else {
            page_header("Downloads", field, action, &p, false)
        };
        let body = if files.is_empty() {
            list::empty_state(
                Icon::ArrowDownCircle,
                crate::i18n::t(if query.is_empty() {
                    "Files you download appear here"
                } else {
                    "No search results found"
                }),
                None,
                &p,
            )
            .size_full()
            .into_any_element()
        } else {
            let handle = virtual_list::scroll_handle(key.clone());
            let all = Rc::clone(&self.downloads.items);
            let rows = virtual_list(key, &handle)
                .items_with(revision, items.len(), |ix| items[ix].clone())
                .gap(if themed { 0. } else { LIST_GAP })
                .render(|ix, _| {
                    let position = files[ix];
                    let download = &all[position.index];
                    let row = card::download_card(&ctx, download, themed);
                    if !themed {
                        return row;
                    }
                    card::library_file(&ctx.p, position, download, ix == 0, row)
                });
            div()
                .id("downloads-list")
                .debug_selector(|| "downloads-list".into())
                .size_full()
                .overflow_y_scroll()
                .track_scroll(&handle)
                .child(if themed {
                    super::shell::board_frame()
                        .child(super::shell::board().pb(px(LIST_END_PAD)).child(rows))
                } else {
                    div()
                        .w_full()
                        .pt(px(yukon_theme::tokens::space::M))
                        .pb(px(LIST_END_PAD))
                        .flex()
                        .flex_col()
                        .items_center()
                        .child(div().w(px(PAGE_WIDTH - 32.)).max_w_full().child(rows))
                })
                .into_any_element()
        };
        let menu = ui.read(cx).menu.clone().and_then(|(id, at)| {
            let download = self
                .downloads
                .items
                .iter()
                .find(|download| download.id.as_str() == id)?;
            Some(download_menu_popover(&ctx, download, at))
        });
        probe_files_after_draw(cx);
        page_frame_with("downloads-page", header, body, menu)
    }
}

fn downloads_folder_action(ctx: &Ctx, profile: &yukon_state::ProfileId) -> Option<AnyElement> {
    let folder = ctx
        .host
        .download_settings(profile)
        .map(|settings| settings.folder)
        .filter(|path| std::path::Path::new(path).is_absolute())?;
    let opener = ctx.host.clone();
    Some(super::library_action(
        "downloads-folder",
        "Open Folder",
        Some(Icon::Folder),
        false,
        &ctx.p,
        move |_, _, _| {
            opener.send(HostCommand::OpenPath(folder.clone()));
        },
    ))
}

fn open_download_menu(ctx: &Ctx, download: &Download, at: Point<Pixels>, cx: &mut App) {
    let ctx = ctx.clone();
    let id = download.id.clone();
    after_file_probe(download, MenuScope::Page, cx, move |cx| {
        let state = ctx.host.store().snapshot();
        let still_here = state.active_tab(ctx.window.as_str()).is_some_and(|tab| {
            tab.id == ctx.tab
                && super::InternalPage::of(&tab.url)
                    .is_some_and(|page| page.kind() == super::PageKind::Downloads)
        });
        if still_here && let Some(shown) = state.downloads.get(id.as_str()) {
            show_download_menu(&ctx, shown, at, cx)
        }
    });
}

fn show_download_menu(ctx: &Ctx, download: &Download, at: Point<Pixels>, cx: &mut App) {
    let items = download_menu(
        download,
        file_exists(download),
        ctx.host.opens_when_done(download.id.as_str()),
    );
    if let Some(answer) = ctx.host.show_menu(items) {
        let run = ctx.clone();
        let chosen = download.clone();
        let consent = yukon_telemetry::counts::consent_in_scope();
        cx.spawn(async move |cx: &mut gpui::AsyncApp| {
            if let Ok(Some(choice)) = answer.await
                && let Some(item) = download_menu_choice(&choice)
            {
                cx.update(|cx| {
                    yukon_telemetry::counts::counting_under(consent, || run.run(&chosen, item, cx))
                });
            }
        })
        .detach();
        return;
    }
    let id = download.id.to_string();
    ctx.ui.update(cx, |ui, cx| {
        ui.menu = Some((id, at));
        cx.notify();
    });
}

fn download_menu_popover(ctx: &Ctx, download: &Download, at: Point<Pixels>) -> AnyElement {
    let p = ctx.p;
    let exists = file_exists(download);
    let mut rows: Vec<AnyElement> = Vec::new();
    let items = download_menu(
        download,
        exists,
        ctx.host.opens_when_done(download.id.as_str()),
    );
    for entry in items {
        if entry.separator {
            rows.push(separator(&p).into_any_element());
            continue;
        }
        let Some(item) = download_menu_choice(&entry.id) else {
            continue;
        };
        let run = ctx.clone();
        let shown = download.clone();
        let glyph = match item {
            DownloadMenuItem::WhenDone => None,
            DownloadMenuItem::Keep => Some(Icon::Check),
            DownloadMenuItem::Discard | DownloadMenuItem::Cancel => Some(Icon::XMark),
            DownloadMenuItem::Pause => Some(Icon::Pause),
            DownloadMenuItem::Resume => Some(Icon::Play),
            DownloadMenuItem::Open => Some(Icon::ArrowUp),
            DownloadMenuItem::Reveal => Some(Icon::Folder),
            DownloadMenuItem::CopyLink => Some(Icon::Link),
            DownloadMenuItem::Remove => Some(Icon::Minus),
            DownloadMenuItem::Trash => Some(Icon::Trash),
        };
        let mut row = MenuRow::new(
            SharedString::from(format!("download-menu-{item:?}")),
            entry.title.clone(),
            &p,
        )
        .checked(entry.checked)
        .disabled(!entry.enabled)
        .on_click(move |_, _, cx| run.run(&shown, item, cx));
        if let Some(glyph) = glyph {
            row = row.icon(glyph);
        }
        rows.push(row.into_any_element());
    }
    let dismiss = ctx.clone();
    div()
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        .child(
            div()
                .id("download-menu-dismiss")
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .on_mouse_down(MouseButton::Left, move |_, _, cx| dismiss.close_menu(cx)),
        )
        .child(
            deferred(
                anchored()
                    .position(at)
                    .snap_to_window_with_margin(px(panel::POPOVER_MARGIN))
                    .child(
                        popover("download-menu", p.glass, MENU_WIDTH, &p)
                            .debug_selector(|| "download-menu".into())
                            .occlude()
                            .children(rows),
                    ),
            )
            .with_priority(crate::window::overlay_layers::POPOVER_PRIORITY),
        )
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::card::library_status;
    use super::*;
    use crate::pages::download_files::settle_file_probes_now;
    use yukon_state::DownloadId;

    fn download(state: DownloadState) -> Download {
        Download {
            id: DownloadId::new("d"),
            url: "https://files.example/a.zip".into(),
            filename: "a.zip".into(),
            path: "/nowhere/a.zip".into(),
            state,
            failure_reason: None,
            paused: false,
            dangerous: None,
            received: 2_500_000.0,
            total: 10_000_000.0,
            speed: 1_000_000.0,
            mime_type: String::new(),
            profile: None,
            off_the_record: None,
            staging: None,
            start_time: None,
            file: None,
            tab: None,
            extra: Default::default(),
        }
    }

    #[test]
    fn themed_file_groups_follow_the_filtered_rows_and_preserve_transfer_order() {
        let mut saved = download(DownloadState::Finished);
        saved.start_time =
            Some((super::super::history_model::day_start(1_800_000_000_000) + 43_200_000) as f64);
        let mut active = download(DownloadState::Downloading);
        active.filename = "video.mov".to_owned();
        let mut earlier = saved.clone();
        earlier.start_time = Some(saved.start_time.unwrap() - 100.);
        let files = [
            saved,
            active.clone(),
            earlier,
            active,
            download(DownloadState::Cancelled),
        ];
        let rows = file_rows(&files, "", true);
        assert_eq!(
            rows.iter().map(|r| r.index).collect::<Vec<_>>(),
            [1, 3, 0, 2, 4]
        );
        assert_eq!(rows[0].heading, Some(FileGroup::Active));
        assert!(!rows[0].last);
        assert_eq!(
            rows[0].height(&files[1], true, true),
            library::FILE_SECTION
                + library::FILE_ACTIVE
                + crate::primitives::tokens::THICK_HAIRLINE
        );
        assert!(rows[1].heading.is_none() && rows[1].last);
        assert!(matches!(rows[2].heading, Some(FileGroup::Day(_))));
        assert_eq!(
            rows[2].height(&files[0], false, true),
            library::FILE_SECTION
                + library::FILE_GROUP_SPACE
                + library::FILE_ROW
                + crate::primitives::tokens::THICK_HAIRLINE
        );
        assert!(rows[3].heading.is_none() && rows[3].last);
        assert_eq!(rows[4].heading, Some(FileGroup::Earlier));
        let filtered = file_rows(&files, "video", true);
        assert_eq!(filtered.len(), 2);
        assert_eq!(filtered, rows[..2]);
        let plain = file_rows(&files, "", false);
        assert!(
            plain
                .iter()
                .enumerate()
                .all(|(i, row)| i == row.index && row.heading.is_none())
        );
    }

    #[test]
    fn file_group_rules_keep_the_full_row_height_and_end_at_the_last_item() {
        use crate::primitives::tokens::THICK_HAIRLINE;
        for (state, height) in [
            (DownloadState::Downloading, library::FILE_ACTIVE),
            (DownloadState::Finished, library::FILE_ROW),
            (DownloadState::Failed, library::FILE_ROW),
        ] {
            let item = download(state);
            for count in 1..=6 {
                let downloads = vec![item.clone(); count];
                let rows = file_rows(&downloads, "", true);
                let total = rows
                    .iter()
                    .enumerate()
                    .map(|(index, row)| row.height(&downloads[index], index == 0, true))
                    .sum::<f32>();
                assert_eq!(
                    total,
                    library::FILE_SECTION
                        + count as f32 * height
                        + (count - 1) as f32 * THICK_HAIRLINE
                );
            }
        }
    }

    #[test]
    fn finished_files_preserve_fractional_megabytes_and_localized_units() {
        use crate::i18n::{Locale, with_locale};
        let mut item = download(DownloadState::Finished);
        item.total = 12_800_000.;
        with_locale(Locale::English, || {
            assert_eq!(library_status(&item, true), "12.8 MB");
            assert_eq!(download_status(&item, true), "13 MB");
            assert_eq!(library_status(&item, false), "Deleted");
        });
        with_locale(Locale::Russian, || {
            assert_eq!(library_status(&item, true), "12,8 МБ");
            item.total = 10_000_000.;
            assert_eq!(library_status(&item, true), "10 МБ");
            item.total = 0.;
            item.received = 3_200_000.;
            assert_eq!(library_status(&item, true), "3,2 МБ");
        });
    }

    #[test]
    fn library_transfers_share_units_and_never_replace_a_safety_warning() {
        let mut item = download(DownloadState::Downloading);
        assert_eq!(library_status(&item, true), "2.5 of 10 MB   ·   8 sec left");
        item.paused = true;
        assert_eq!(library_status(&item, true), "Paused   ·   2.5 of 10 MB");
        item.received = 100_000.;
        assert_eq!(library_status(&item, true), "Paused   ·   100 KB of 10 MB");
        item.dangerous = Some(true);
        assert_eq!(library_status(&item, true), download_status(&item, true));
    }

    #[test]
    fn failed_downloads_show_the_reason_even_without_a_file() {
        let mut failed = download(DownloadState::Failed);
        failed.failure_reason = Some(yukon_state::downloads::DownloadFailureReason::PathTooLong);
        assert_eq!(download_status(&failed, false), "Failed — Path too long");
    }

    #[test]
    fn statuses_read_like_the_old_app() {
        let mut active = download(DownloadState::Downloading);
        assert_eq!(
            download_status(&active, true),
            "2.5 MB of 10 MB, 1.0 MB/s — 8 sec left"
        );
        active.paused = true;
        assert_eq!(download_status(&active, true), "2.5 MB of 10 MB — Paused");
        active.dangerous = Some(true);
        assert_eq!(
            download_status(&active, true),
            "This type of file can harm your computer"
        );
        let done = download(DownloadState::Finished);
        assert_eq!(download_status(&done, true), "10 MB");
        assert_eq!(download_status(&done, false), "Deleted");
        assert_eq!(
            download_status(&download(DownloadState::Failed), true),
            "Failed to Download"
        );
        assert_eq!(format_bytes(512.0), "512 B");
        assert_eq!(format_bytes(12_345.0), "12 KB");
    }

    #[test]
    fn menus_follow_the_download_state() {
        let active = download(DownloadState::Downloading);
        let menu = download_menu(&active, true, true);
        assert_eq!(menu[0].title, "Open When Done");
        assert!(menu[0].checked);
        assert_eq!(menu[1].id, "pause");
        let remove = menu.iter().find(|item| item.id == "remove").unwrap();
        assert!(!remove.enabled, "an active download can't be removed");
        assert!(menu.iter().all(|item| item.id != "trash"));
        let done = download(DownloadState::Finished);
        let menu = download_menu(&done, false, false);
        assert_eq!(
            download_menu_choice(&menu[0].id),
            Some(DownloadMenuItem::Open)
        );
        assert!(!menu[0].enabled, "a deleted file can't be opened");
        assert!(
            menu.iter().all(|item| item.id != "trash"),
            "a deleted file can't be trashed"
        );
        let kept = download_menu(&done, true, false);
        assert_eq!(
            kept.last().unwrap().title,
            crate::platform_copy::MOVE_TO_TRASH
        );
    }

    #[gpui::test]
    fn a_download_menu_never_copies_an_address_cleared_while_it_was_opening(
        cx: &mut gpui::TestAppContext,
    ) {
        let browser = crate::tests::support::Browser::open(cx);
        let ui = cx.new(|cx| DownloadsUi {
            #[cfg(unix)]
            thumbnails: Default::default(),
            search: cx.new(|cx| TextInput::new("Search downloads", cx)),
            menu: None,
            filtered: None,
        });
        browser.host.hold_menus();
        for clears_before_the_menu in [true, false] {
            let mut item = download(DownloadState::Finished);
            item.id = DownloadId::new(format!("{clears_before_the_menu}.zip"));
            browser.upsert_download(cx, item.clone());
            browser.new_tab(cx, "yukon://downloads");
            let theme = yukon_theme::Theme::preset(
                yukon_theme::ThemeFamily::Preset(yukon_theme::ProfileColor::Plum),
                false,
            );
            let ctx = Ctx {
                tab: browser.active(),
                window: browser.window.clone(),
                host: browser.host.clone(),
                ui: ui.clone(),
                p: Palette::new(&theme, &theme.treatment(), theme.roles.text_primary),
            };
            let clear = |until| {
                browser.host.dispatch(Action::ClearDownloadAddresses {
                    engine_profile: String::new(),
                    since: None,
                    until,
                });
            };
            cx.update(|cx| {
                cx.write_to_clipboard(gpui::ClipboardItem::new_string("untouched".into()));
                open_download_menu(&ctx, &item, Point::default(), cx);
            });
            if clears_before_the_menu {
                clear(None);
            }
            cx.run_until_parked();
            let menu = browser
                .host
                .calls()
                .into_iter()
                .rev()
                .find_map(|call| match call {
                    crate::mock::HostCall::ShowMenu(items) => Some(items),
                    _ => None,
                });
            let menu = menu.expect("the menu opens");
            let copy = menu
                .iter()
                .find(|item| item.id == "copy")
                .expect("Copy Link");
            assert_eq!(copy.enabled, !clears_before_the_menu);
            if !clears_before_the_menu {
                clear(None);
            }
            assert!(browser.host.resolve_menu(Some("copy".into())));
            cx.run_until_parked();
            let held = cx.read_from_clipboard().and_then(|item| item.text());
            assert_eq!(held.as_deref(), Some("untouched"));
            clear(Some(0));
        }
    }

    #[gpui::test]
    fn a_download_without_its_address_keeps_its_card_and_offers_no_link(
        cx: &mut gpui::TestAppContext,
    ) {
        use crate::tests::support::InWindow;
        use gpui::accesskit::Role;

        let copy_link = |download: &Download| {
            let menu = download_menu(download, true, false);
            menu.iter()
                .find(|item| item.id == "copy")
                .expect("the menu keeps its item")
                .enabled
        };
        let browser = crate::tests::support::Browser::open(cx);
        for (name, url) in [
            ("kept.zip", "https://files.example/kept.zip"),
            ("forgotten.zip", ""),
        ] {
            let mut item = download(DownloadState::Finished);
            item.id = DownloadId::new(name);
            item.filename = name.into();
            item.url = url.into();
            assert_eq!(copy_link(&item), !url.is_empty());
            browser.upsert_download(cx, item);
        }
        browser.new_tab(cx, "yukon://downloads");
        browser.update(cx, |_, window, _| window.activate_a11y_for_tests());
        browser.redraw(cx);
        cx.in_window(browser.handle.into(), |_, window, _| {
            let tree = window.a11y_tree_for_tests().expect("downloads tree");
            let count = |role: Role, label: &str| {
                tree.nodes
                    .iter()
                    .filter(|(_, node)| {
                        node.role() == role && node.label().unwrap_or_default() == label
                    })
                    .count()
            };
            assert_eq!(count(Role::Group, "kept.zip"), 1);
            assert_eq!(count(Role::Group, "forgotten.zip"), 1);
            assert_eq!(count(Role::Link, "files.example"), 1);
            assert_eq!(count(Role::Link, ""), 0, "an empty link nobody can see");
        });
    }

    #[test]
    fn a_progress_tick_keeps_the_file_check_and_a_newly_finished_download_rechecks() {
        let dir = std::env::temp_dir().join(format!("yukon-download-check-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("dir");
        let path = dir.join("kept.zip");
        let mut done = download(DownloadState::Finished);
        done.path = path.to_string_lossy().into_owned();
        let mut active = download(DownloadState::Downloading);
        active.id = DownloadId::new("active");
        let window = WindowId::new("no-window");
        let mut state = BrowserState::from_session(
            yukon_state::persistence::session::SessionData::fresh(Default::default()),
            0,
        );
        state.downloads = Arc::new(DownloadList::from_saved(vec![done.clone(), active.clone()]));
        shown_downloads(&state, &window);
        file_exists(&done);
        settle_file_probes_now();
        assert!(!file_exists(&done));
        std::fs::write(&path, b"x").expect("the file");
        active.received += 1.0;
        state.downloads = Arc::new(DownloadList::from_saved(vec![done.clone(), active.clone()]));
        shown_downloads(&state, &window);
        file_exists(&done);
        settle_file_probes_now();
        assert!(
            !file_exists(&done),
            "a progress tick doesn't look at the disk again"
        );
        let mut second = download(DownloadState::Finished);
        second.id = DownloadId::new("second");
        state.downloads = Arc::new(DownloadList::from_saved(vec![done.clone(), active, second]));
        shown_downloads(&state, &window);
        assert!(
            !file_exists(&done),
            "the row keeps what it knew while the disk is looked at off the UI thread"
        );
        settle_file_probes_now();
        assert!(
            file_exists(&done),
            "a newly finished download checks the files again"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn drawing_a_finished_download_never_looks_at_the_disk() {
        let mut gone = download(DownloadState::Finished);
        gone.id = DownloadId::new("gone");
        gone.path = std::env::temp_dir()
            .join(format!("yukon-never-there-{}.zip", std::process::id()))
            .to_string_lossy()
            .into_owned();
        assert!(
            file_exists(&gone),
            "a file nobody has looked for yet draws as present"
        );
        assert_eq!(
            download_status(&gone, file_exists(&gone)),
            format_bytes(gone.total)
        );
        assert!(trash_request(&gone).is_some());
        settle_file_probes_now();
        assert!(
            !file_exists(&gone),
            "the background probe strikes a missing file through"
        );
        assert_eq!(download_status(&gone, file_exists(&gone)), "Deleted");
        assert!(trash_request(&gone).is_none());
        let mut nowhere = gone;
        nowhere.path.clear();
        assert!(
            !file_exists(&nowhere),
            "a finished download without a path has no file"
        );
    }

    #[test]
    fn shown_downloads_lists_newest_first_for_live_and_saved_downloads() {
        let store = yukon_state::BrowserStore::in_memory(
            BrowserState::from_session(
                yukon_state::persistence::session::SessionData::fresh(Default::default()),
                0,
            ),
            yukon_state::ids::IdGen::with_launch("downloads-order"),
        );
        let window = store
            .dispatch(Action::OpenWindow {
                kind: WindowKind::Main,
                profile: None,
                url: None,
                frame: None,
            })
            .expect("window opens")
            .window
            .expect("window id");
        let mut state = (*store.snapshot()).clone();
        let make = |id: &str, name: &str, start_time: f64| {
            let mut d = download(DownloadState::Finished);
            d.id = DownloadId::new(id);
            d.filename = name.into();
            d.url = format!("https://files.example/{name}");
            d.path = format!("/nowhere/{name}");
            d.start_time = Some(start_time);
            d
        };
        let mut live = DownloadList::default();
        live.upsert(make("oldest", "oldest.zip", 1_000.0));
        live.upsert(make("newer", "newer.zip", 2_000.0));
        live.upsert(make("newest", "newest.zip", 3_000.0));
        state.downloads = Arc::new(live.clone());
        let shown = shown_downloads(&state, &window);
        let live_ids: Vec<&str> = shown.items.iter().map(|d| d.id.as_str()).collect();
        let live_keys: Vec<&str> = shown.keys.iter().map(|k| k.as_ref()).collect();
        assert_eq!(live_ids, ["newest", "newer", "oldest"]);
        assert_eq!(live_keys, ["newest", "newer", "oldest"]);

        state.downloads = Arc::new(DownloadList::from_saved(live.saved()));
        let saved = shown_downloads(&state, &window);
        let saved_names: Vec<&str> = saved.items.iter().map(|d| d.filename.as_str()).collect();
        assert_eq!(saved_names, ["newest.zip", "newer.zip", "oldest.zip"]);
    }

    #[gpui::test]
    fn only_present_finished_downloads_expose_an_openable_filename(cx: &mut gpui::TestAppContext) {
        use crate::tests::support::InWindow;
        use gpui::accesskit::{Action as AxAction, Role};

        let browser = crate::tests::support::Browser::open(cx);
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml");
        for (name, state, file) in [
            ("saved.zip", DownloadState::Finished, path),
            ("missing.zip", DownloadState::Finished, ""),
            ("pending.zip", DownloadState::Downloading, path),
        ] {
            let mut item = download(state);
            item.id = DownloadId::new(name);
            item.filename = name.into();
            item.path = file.into();
            browser.upsert_download(cx, item);
        }
        browser.new_tab(cx, "yukon://downloads");
        browser.update(cx, |_, window, _| window.activate_a11y_for_tests());
        browser.redraw(cx);
        cx.in_window(browser.handle.into(), |_, window, cx| {
            let tree = window.a11y_tree_for_tests().expect("downloads tree");
            for label in ["saved.zip", "missing.zip", "pending.zip"] {
                assert!(
                    tree.nodes.iter().any(|(_, node)| {
                        node.role() == Role::Group && node.label() == Some(label)
                    }),
                    "missing download card {label}"
                );
            }
            let mut links = tree.nodes.iter().filter(|(_, node)| {
                node.role() == Role::Link && node.label().is_some_and(|name| name.ends_with(".zip"))
            });
            let (id, link) = links.next().expect("finished file link");
            assert_eq!(link.label(), Some("saved.zip"));
            assert!(links.next().is_none());
            window.perform_a11y_action_for_tests(*id, AxAction::Click, cx);
        });
        cx.run_until_parked();
        assert!(browser.host.calls().iter().any(|call| {
            matches!(call, crate::mock::HostCall::OpenDownload(opened) if opened == path)
        }));
    }

    #[gpui::test]
    fn the_downloads_page_renders_newest_download_above_older_ones(cx: &mut gpui::TestAppContext) {
        let browser = crate::tests::support::Browser::open(cx);
        for (id, start_time) in [("oldest", 1_000.0), ("newer", 2_000.0), ("newest", 3_000.0)] {
            let mut d = download(DownloadState::Finished);
            d.id = DownloadId::new(id);
            d.filename = format!("{id}.zip");
            d.url = format!("https://files.example/{id}.zip");
            d.path = format!("/nowhere/{id}.zip");
            d.start_time = Some(start_time);
            browser.act(
                cx,
                Action::UpsertDownload {
                    download: Box::new(d),
                },
            );
        }
        browser.new_tab(cx, "yukon://downloads");
        browser.redraw(cx);
        let newest = browser
            .bounds(cx, "download-more-newest")
            .expect("newest download card");
        let newer = browser
            .bounds(cx, "download-more-newer")
            .expect("newer download card");
        let oldest = browser
            .bounds(cx, "download-more-oldest")
            .expect("oldest download card");
        assert!(
            newest.top() < newer.top() && newer.top() < oldest.top(),
            "newest ({:?}) < newer ({:?}) < oldest ({:?})",
            newest.top(),
            newer.top(),
            oldest.top()
        );
    }
}
