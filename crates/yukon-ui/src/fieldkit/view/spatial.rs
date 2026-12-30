use super::*;
use crate::fieldkit::{SpatialItem, SpatialKind};
use crate::scale::{logical_point, points};
use crate::window::place_at::PlaceAt;
use geometry::{Atlas, Pose, STEP, Scene};
use gpui::{CursorStyle, KeyDownEvent, ScrollDelta, ScrollEvent, ScrollPhase};

mod geometry;
mod render;

#[cfg(test)]
mod tests;

#[derive(Clone, Copy)]
struct Drag {
    from: (f32, f32),
    pose: Pose,
}

#[derive(Default)]
pub(super) struct Camera {
    atlas: Atlas,
    selected: usize,
    pose: Option<(Pose, bool)>,
    drag: Option<Drag>,
    moved: bool,
    fit: bool,
}

impl Camera {
    pub(super) fn load(items: &[SpatialItem]) -> Self {
        Self {
            atlas: Atlas::build(items),
            ..Self::default()
        }
    }

    fn pose(&self, view: Rect) -> Pose {
        let (scene, tall) = self.atlas.choose(view);
        if self.fit {
            return scene.centered(view, scene.fit(view));
        }
        if let Some((pose, previous)) = self.pose {
            if previous == tall {
                return pose.bounded(scene, view);
            }
            return scene
                .centered(view, pose.zoom)
                .reveal(self.selected, scene, view);
        }
        let fit = scene.fit(view);
        let zoom = if fit < 0.5 { 0.8 } else { fit.min(1.15) };
        let mut pose = scene.centered(view, zoom);
        pose.x = pose.x.max(space::XL);
        pose.y = pose.y.max(space::XL);
        pose.reveal(self.selected, scene, view)
    }

    fn zoom(&mut self, view: Rect, factor: f32, anchor: (f32, f32)) {
        let (scene, tall) = self.atlas.choose(view);
        let pose = self.pose(view).magnify(factor, anchor, scene, view);
        self.pose = Some((pose, tall));
        self.fit = false;
        self.drag = None;
    }

    fn scroll(&mut self, event: &ScrollEvent, view: Rect) {
        if event.momentum_phase != ScrollPhase::None {
            return;
        }
        let delta = match event.delta {
            ScrollDelta::Lines(l) => l.y,
            ScrollDelta::Pixels(p) => points(p.y) / (space::HUGE + space::M),
        };
        if delta != 0. && delta.is_finite() {
            self.zoom(
                view,
                STEP.powf(delta.clamp(-2., 2.)),
                anchor(event.position, view),
            );
        }
    }

    fn grab(&mut self, from: (f32, f32), view: Rect) {
        self.moved = false;
        self.drag = Some(Drag {
            from,
            pose: self.pose(view),
        });
    }

    fn pan(&mut self, (x, y): (f32, f32), view: Rect) -> bool {
        let Some(drag) = self.drag else {
            return false;
        };
        let dx = x - drag.from.0;
        let dy = y - drag.from.1;
        if !dx.is_finite() || !dy.is_finite() || (!self.moved && dx.hypot(dy) < space::XS) {
            return false;
        }
        let (scene, tall) = self.atlas.choose(view);
        let pose = Pose {
            x: drag.pose.x + dx,
            y: drag.pose.y + dy,
            ..drag.pose
        };
        self.pose = Some((pose.bounded(scene, view), tall));
        self.fit = false;
        self.moved = true;
        true
    }

    fn apply(&mut self, movement: Motion, view: Rect) {
        self.drag = None;
        let (scene, tall) = self.atlas.choose(view);
        let current = self.selected;
        let len = scene.slots.len();
        if len == 0 {
            return;
        }
        self.selected = match movement {
            Motion::Zoom(factor) => {
                self.zoom(view, factor, (view.w * 0.5, view.h * 0.5));
                return;
            }
            Motion::Fit => {
                self.fit = true;
                self.pose = None;
                return;
            }
            Motion::Reset => {
                self.pose = Some((scene.centered(view, 1.).reveal(current, scene, view), tall));
                self.fit = false;
                return;
            }
            Motion::Next => (current + 1) % len,
            Motion::Previous => (current + len - 1) % len,
            Motion::Direction(x, y) => scene.neighbor(current, (x, y)),
            Motion::First => 0,
            Motion::Last => len - 1,
        };
        let pose = self.pose(view).reveal(self.selected, scene, view);
        self.fit = false;
        self.pose = Some((pose, tall));
    }
}

fn anchor(input: gpui::Point<gpui::Pixels>, view: Rect) -> (f32, f32) {
    let (x, y) = logical_point(input);
    (x - view.x, y - view.y)
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Motion {
    Fit,
    Reset,
    Zoom(f32),
    First,
    Last,
    Next,
    Previous,
    Direction(f32, f32),
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Input {
    Back,
    Close,
    Open,
    Move(Motion),
}

fn key(event: &KeyDownEvent) -> Option<Input> {
    let stroke = &event.keystroke;
    let m = stroke.modifiers;
    if m.platform
        || m.alt
        || m.control
        || (m.shift && !matches!(stroke.key.as_str(), "tab" | "+" | "="))
    {
        return None;
    }
    Some(Input::Move(match stroke.key.as_str() {
        "escape" => return Some(Input::Close),
        "enter" | "space" if !event.is_held => return Some(Input::Open),
        "left" => Motion::Direction(-1., 0.),
        "right" => Motion::Direction(1., 0.),
        "up" => Motion::Direction(0., -1.),
        "down" => Motion::Direction(0., 1.),
        "home" => Motion::First,
        "end" => Motion::Last,
        "tab" if m.shift => Motion::Previous,
        "tab" => Motion::Next,
        "+" | "=" => Motion::Zoom(STEP),
        "-" => Motion::Zoom(1. / STEP),
        "0" => Motion::Reset,
        "f" | "а" => Motion::Fit,
        _ => return None,
    }))
}

fn route(item: &SpatialItem) -> Option<(Tool, &str)> {
    if let Some(action) = item.action.strip_prefix("note:") {
        return (item.kind == SpatialKind::Note && action.starts_with("edit:"))
            .then_some((Tool::Notes, action));
    }
    if let Some(action) = item.action.strip_prefix("snapshot:") {
        return (item.kind == SpatialKind::Document && action.starts_with("read:"))
            .then_some((Tool::Snapshots, action));
    }
    (item.kind != SpatialKind::Note && !item.action.is_empty())
        .then_some((Tool::Spatial, item.action.as_str()))
}

#[derive(Clone)]
struct Target {
    ui: Entity<Hub>,
    sequence: u64,
    view: Rect,
}

impl Target {
    fn update(&self, cx: &mut App, f: impl FnOnce(&mut Hub, &mut Context<Hub>)) {
        self.ui.update(cx, |hub, cx| {
            if hub.open
                && hub.session.selected == Some(Tool::Spatial)
                && !hub.session.busy
                && hub.session.sequence == self.sequence
            {
                f(hub, cx);
            }
        });
    }

    fn dispatch(&self, input: Input, window: &mut Window, cx: &mut App) {
        cx.stop_propagation();
        self.update(cx, |hub, cx| match input {
            Input::Close => hub.dismiss(false, cx),
            Input::Back => {
                hub.dismiss(true, cx);
                window.focus(&hub.focus, cx);
            }
            Input::Open => activate(hub, hub.spatial.selected, cx),
            Input::Move(movement) => {
                hub.spatial.apply(movement, self.view);
                cx.notify();
            }
        });
    }
}

fn activate(hub: &mut Hub, index: usize, cx: &mut Context<Hub>) {
    if let Some(item) = hub.session.panel.spatial.get(index)
        && let Some((tool, action)) = route(item)
    {
        if tool == Tool::Notes {
            hub.category = 2;
        }
        if tool == Tool::Snapshots {
            hub.category = 0;
        }
        hub.request(tool, action.to_owned(), cx);
    }
}

fn board(hub: &Hub, target: &Target, p: &Palette) -> AnyElement {
    let view = target.view;
    let start = target.clone();
    let drag = target.clone();
    let end = target.clone();
    let cancel = target.clone();
    let scroll = target.clone();
    let pinch = target.clone();
    let camera = &hub.spatial;
    let pose = camera.pose(view);
    let scene = camera.atlas.choose(view).0;
    div()
        .id("spatial-canvas")
        .debug_selector(|| "spatial-canvas".into())
        .absolute()
        .left_0()
        .right_0()
        .top(px(render::BAR))
        .h(px(view.h))
        .overflow_hidden()
        .cursor(if camera.drag.is_some() {
            CursorStyle::ClosedHand
        } else {
            CursorStyle::OpenHand
        })
        .capture_any_mouse_down(move |event, _, cx| {
            if event.button == MouseButton::Left {
                start.update(cx, |hub, cx| {
                    hub.spatial.grab(logical_point(event.position), view);
                    cx.notify();
                });
            }
        })
        .on_mouse_move(move |event, _, cx| {
            if event.pressed_button == Some(MouseButton::Left) {
                drag.update(cx, |hub, cx| {
                    if hub.spatial.pan(logical_point(event.position), view) {
                        cx.notify();
                    }
                });
            }
        })
        .on_mouse_up(MouseButton::Left, move |_, _, cx| {
            end.update(cx, |hub, cx| {
                hub.spatial.drag = None;
                cx.notify();
            });
        })
        .on_mouse_up_out(MouseButton::Left, move |_, _, cx| {
            cancel.update(cx, |hub, cx| {
                if hub.spatial.drag.take().is_some() {
                    cx.notify();
                }
            });
        })
        .on_scroll(move |event, _, cx| {
            cx.stop_propagation();
            scroll.update(cx, |hub, cx| {
                hub.spatial.scroll(event, view);
                cx.notify();
            });
        })
        .on_pinch(move |event, _, cx| {
            cx.stop_propagation();
            pinch.update(cx, |hub, cx| {
                hub.spatial
                    .zoom(view, 1. + event.delta, anchor(event.position, view));
                cx.notify();
            });
        })
        .child(render::grid(p, pose))
        .children(render::lanes(scene, pose, view, p))
        .children(render::cards(
            &hub.session.panel.spatial,
            camera.selected,
            scene,
            target,
            pose,
            p,
        ))
        .into_any_element()
}

pub(super) fn overlay(
    ui: &Entity<Hub>,
    p: &Palette,
    width: f32,
    height: f32,
    cx: &App,
) -> Option<AnyElement> {
    let hub = ui.read(cx);
    if !hub.open
        || hub.session.selected != Some(Tool::Spatial)
        || hub.session.panel.spatial.is_empty()
    {
        return None;
    }
    let margin = if width >= 700. { space::XXXL } else { space::M };
    let top = if height >= 420. {
        space::HUGE + space::XL
    } else {
        margin
    };
    let frame = Rect::new(
        margin,
        top,
        (width - 2. * margin).max(1.),
        (height - margin - top).max(1.),
    );
    let view = Rect::new(
        frame.x,
        frame.y + render::BAR,
        frame.w,
        (frame.h - 2. * render::BAR).max(1.),
    );
    let target = Target {
        ui: ui.clone(),
        sequence: hub.session.sequence,
        view,
    };
    let dismiss = target.clone();
    let keyboard = target.clone();
    let outside = target.clone();
    let panel = p
        .sheet_panel("spatial-overview", radius::sheet())
        .debug_selector(|| "spatial-overview".into())
        .place_at(frame)
        .occlude()
        .track_focus(&hub.focus)
        .on_action(move |_: &Dismiss, window, cx| dismiss.dispatch(Input::Close, window, cx))
        .on_key_down(move |event, window, cx| {
            if let Some(action) = key(event) {
                keyboard.dispatch(action, window, cx);
            }
        })
        .on_any_mouse_down(|_, _, cx| cx.stop_propagation())
        .child(render::toolbar(&target, hub, p))
        .child(board(hub, &target, p))
        .child(render::footer(&target, hub, p));
    Some(
        div()
            .absolute()
            .inset_0()
            .occlude()
            .bg(p.scrim)
            .on_scroll(|_, _, cx| cx.stop_propagation())
            .on_pinch(|_, _, cx| cx.stop_propagation())
            .child(
                PushButton::press_target("spatial-catcher", t("Close"), move |_, window, cx| {
                    outside.dispatch(Input::Close, window, cx);
                })
                .absolute()
                .inset_0()
                .occlude(),
            )
            .child(panel)
            .into_any_element(),
    )
}
