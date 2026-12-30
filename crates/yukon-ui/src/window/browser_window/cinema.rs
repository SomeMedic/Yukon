use super::*;
use crate::fieldkit::Origin;
use crate::i18n::t;
use crate::primitives::controls::{ButtonKind, PushButton};
use crate::primitives::icons::Icon;
use crate::primitives::tokens::space;
use crate::scale::points;
use crate::window::layout::Rect;
use futures::{StreamExt, channel::mpsc};
use gpui::{KeyDownEvent, Modifiers};

#[cfg(test)]
mod tests;

const REFRESH: Duration = Duration::from_secs(1);
const BASIS: u32 = 10_000;

#[derive(Clone, Debug, PartialEq, Eq, gpui::Action)]
#[action(namespace = yukon_ui, no_json)]
pub(crate) struct StartCinema {
    pub(crate) tab: TabId,
    pub(crate) navigation: u64,
    pub(crate) generation: u64,
    pub(crate) video: [u16; 4],
}

pub(super) struct Cinema {
    source: StartCinema,
    native: yukon_engine::NativeViewHandle,
    started: Instant,
    viewport: gpui::Size<gpui::Pixels>,
    refresh: mpsc::Sender<()>,
    sampled: Option<Instant>,
    _watch: Task<()>,
}

impl Cinema {
    fn layout_changed(&mut self) {
        let now = motion_clock::now();
        if self
            .sampled
            .is_none_or(|last| now.saturating_duration_since(last) >= Duration::from_millis(80))
            && self.refresh.try_send(()).is_ok()
        {
            self.sampled = Some(now);
        }
    }
}

fn frame([x, y, w, h]: [u16; 4], width: f32, height: f32) -> Option<Rect> {
    let right = u32::from(x) + u32::from(w);
    let bottom = u32::from(y) + u32::from(h);
    if w == 0
        || h == 0
        || right > BASIS
        || bottom > BASIS
        || !width.is_finite()
        || !height.is_finite()
        || width <= 0.
        || height <= 0.
    {
        return None;
    }
    let left = (f32::from(x) * width / BASIS as f32).floor();
    let top = (f32::from(y) * height / BASIS as f32).floor();
    Some(Rect::new(
        left,
        top,
        (right as f32 * width / BASIS as f32).ceil().min(width) - left,
        (bottom as f32 * height / BASIS as f32).ceil().min(height) - top,
    ))
}

fn escape(event: &KeyDownEvent) -> bool {
    event.keystroke.key == "escape" && event.keystroke.modifiers == Modifiers::default()
}

pub(super) fn interceptor(window: &Window, cx: &mut Context<BrowserWindowView>) -> Subscription {
    let owner = window.window_handle().window_id();
    let view = cx.weak_entity();
    cx.take_keys_before_native_views(move |event, window, cx| {
        if owner != window.window_handle().window_id() || !escape(event) {
            return false;
        }
        view.update(cx, |view, cx| view.stop_cinema(cx))
            .unwrap_or(false)
    })
}

impl BrowserWindowView {
    fn cinema_source(&self, start: &StartCinema) -> Option<Origin> {
        let tab = self.state.active_tab(self.window_id.as_str())?;
        let browser = self.state.window(self.window_id.as_str())?;
        if self.removed
            || self.confirm_close.is_some()
            || self.report_sheet.is_some()
            || self.host.extension_install(&self.window_id).is_some()
            || self.host.extension_popup(&self.window_id).is_some()
            || self.host.pin_dialog_open(&self.window_id)
            || self.host.private_lock(&self.window_id).is_some()
            || self.host.curtain(&self.window_id).is_some()
            || self.host.private_tab_locked(&tab.id)
            || self.panel.is_open()
            || self.ui.menu.is_some()
            || self.overlays.history_open()
            || browser.chrome.popover.is_some()
            || browser.kind != yukon_state::windows::WindowKind::Main
            || self.shown_profile != tab.profile_id
            || self.shown_profile != browser.profile_id
            || self.window_id != tab.window_id
            || start.tab != tab.id
            || tab.live.find.open
            || !tab.live.prompts.is_empty()
            || !curtain::presentable(tab, start.navigation)
            || self.state.shown_peek(self.window_id.as_str()).is_some()
            || self.state.split_of(tab.id.as_str()).is_some()
            || crate::sidebar::tab_switcher::is_open(self.window_id.as_str())
            || !self.shows_current_page(&tab.id)
        {
            return None;
        }
        let origin = Origin {
            profile: tab.profile_id.clone(),
            window: self.window_id.clone(),
            tab: tab.id.clone(),
        };
        (self.host.fieldkit_home(&origin).generation == start.generation).then_some(origin)
    }

    pub(super) fn on_start_cinema(
        &mut self,
        start: &StartCinema,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(origin) = self.cinema_source(start) else {
            return;
        };
        let Some(native) = self.current_page_view(&start.tab) else {
            return;
        };
        if self.cinema.is_some() || frame(start.video, 1., 1.).is_none() {
            return;
        }
        let navigation = start.navigation;
        let (refresh, mut changes) = mpsc::channel(0);
        let watch = cx.spawn_in(window, async move |view, cx| {
            let mut misses = 0;
            loop {
                let idle = cx.background_executor().timer(REFRESH);
                if let futures::future::Either::Left((None, _)) =
                    futures::future::select(changes.next(), idle).await
                {
                    break;
                }
                let Ok(sample) = view.update_in(cx, |view, window, _| {
                    (window.is_visible() && window.is_window_active() && view.cinema.is_some())
                        .then(|| view.host.cinema_video(origin.clone(), navigation))
                }) else {
                    break;
                };
                let Some(sample) = sample else { continue };
                let video = sample.await.ok().flatten();
                let Ok(true) = view.update_in(cx, |view, window, cx| {
                    if !window.is_visible() || !window.is_window_active() {
                        return true;
                    }
                    let Some(session) = view.cinema.as_mut() else {
                        return false;
                    };
                    if let Some(video) = video {
                        misses = 0;
                        if session.source.video != video {
                            session.source.video = video;
                            cx.notify();
                        }
                    } else {
                        misses += 1;
                        if misses >= 3 {
                            view.stop_cinema(cx);
                            return false;
                        }
                    }
                    true
                }) else {
                    break;
                };
            }
        });
        self.cinema = Some(Cinema {
            source: start.clone(),
            native,
            started: motion_clock::now(),
            viewport: Default::default(),
            refresh,
            sampled: None,
            _watch: watch,
        });
        if self.overlay_state.occludes_page {
            self.host.set_page_inert(self.window_id.clone(), false);
            self.overlay_state.occludes_page = false;
        }
        self.overlay_state.keyboard_overlay_open = false;
        self.refocus_page(window, cx);
        cx.notify();
    }

    fn stop_cinema(&mut self, cx: &mut Context<Self>) -> bool {
        if self.cinema.take().is_none() {
            return false;
        }
        cx.notify();
        true
    }

    fn cinema_page(&self, window: &Window, cx: &App) -> Option<(NativeView, TabId, Rect, Instant)> {
        let session = self.cinema.as_ref()?;
        let origin = self.cinema_source(&session.source)?;
        if self.current_page_view(&origin.tab)? != session.native {
            return None;
        }
        let page = self.natives.view_of(&origin.tab, self.gpui_window, cx)?;
        let size = window.viewport_size();
        let player = frame(
            session.source.video,
            points(size.width),
            points(size.height),
        )?;
        Some((page, origin.tab, player, session.started))
    }

    pub(super) fn render_cinema(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let Some((page, tab, player, started)) = self.cinema_page(window, cx) else {
            self.cinema = None;
            return None;
        };
        self.natives.release_retired(self.gpui_window, cx);
        self.popup_natives.release_retired(self.gpui_window, cx);
        self.drawn_pages.begin();
        page.set_round_visible_clip(true);
        page.set_resting_offset(gpui::Point::default());
        self.natives
            .round(&tab, false, Default::default(), window, cx);
        self.drawn_pages.add(&self.natives, Some(&tab), Some(&page));
        let p = self.look.p;
        let size = window.viewport_size();
        let session = self.cinema.as_mut()?;
        if session.viewport != size {
            session.viewport = size;
            session.layout_changed();
        }
        let surround =
            crate::window::ambient::strips(player, points(size.width), points(size.height));
        let backdrop = gpui::Hsla { a: 1., ..p.scrim };
        let mut shade = backdrop;
        shade.a = if self.look.high_contrast { 1. } else { 0.86 };
        if !cx.reduce_motion() {
            let elapsed = motion_clock::now().saturating_duration_since(started);
            let progress = elapsed.as_secs_f32() / 0.2;
            if progress < 1. {
                shade.a *= 1. - (1. - progress).powi(3);
                window.request_animation_frame();
            }
        }
        let exit = PushButton::new("cinema-stop", t("Exit cinema mode"), &p)
            .selector("cinema-stop")
            .kind(ButtonKind::Primary)
            .icon(Icon::XMark)
            .on_click(cx.listener(|view, _, _, cx| {
                view.stop_cinema(cx);
                cx.stop_propagation();
            }));
        Some(
            div()
                .id("browser-window")
                .debug_selector(|| "cinema-mode".into())
                .key_context("YukonWindow BrowserWindow")
                .track_focus(&self.focus)
                .size_full()
                .relative()
                .overflow_hidden()
                .bg(backdrop)
                .font_family(ui_font())
                .text_color(p.text)
                .on_scroll(cx.listener(|view, _, _, _| {
                    if let Some(session) = view.cinema.as_mut() {
                        session.layout_changed();
                    }
                }))
                .on_key_down(cx.listener(|view, event, _, cx| {
                    if escape(event) && view.stop_cinema(cx) {
                        cx.stop_propagation();
                    }
                }))
                .on_action(cx.listener(|view, _: &crate::keybindings::Dismiss, _, cx| {
                    view.stop_cinema(cx);
                    cx.stop_propagation();
                }))
                .child(div().absolute().inset_0().child(page))
                .children(
                    surround
                        .into_iter()
                        .enumerate()
                        .filter(|(_, r)| r.w > 0. && r.h > 0.)
                        .map(|(i, r)| {
                            div()
                                .id(("cinema-shade", i))
                                .debug_selector(move || format!("cinema-shade-{i}"))
                                .place_at(r)
                                .occlude()
                                .bg(shade)
                        }),
                )
                .child(
                    div()
                        .absolute()
                        .right(px(space::XL))
                        .top(px(space::L))
                        .occlude()
                        .child(exit),
                )
                .into_any_element(),
        )
    }
}
