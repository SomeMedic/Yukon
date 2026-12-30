use super::*;
use gpui::{Bounds, Hsla, canvas, fill, point, size};

pub(super) const BAR: f32 = space::HUGE + space::XL;

fn button(
    target: &Target,
    p: &Palette,
    name: &'static str,
    label: &'static str,
    glyph: Icon,
    input: Input,
) -> IconButton {
    let owner = target.clone();
    IconButton::new(name, glyph, p)
        .selector(name)
        .label(label)
        .on_click(move |_, window, cx| owner.dispatch(input, window, cx))
        .tooltip(label, p)
}

pub(super) fn toolbar(target: &Target, hub: &Hub, p: &Palette) -> AnyElement {
    let width = target.view.w;
    let zoom = hub.spatial.pose(target.view).zoom;
    let action = |name, label, glyph, input| button(target, p, name, label, glyph, input);
    let controls = |name, label, glyph, motion| action(name, label, glyph, Input::Move(motion));
    div()
        .absolute()
        .top_0()
        .left_0()
        .right_0()
        .h(px(BAR))
        .px(px(space::L))
        .flex()
        .items_center()
        .gap(px(space::S))
        .child(action(
            "spatial-back",
            t("Back"),
            Icon::ChevronLeft,
            Input::Back,
        ))
        .when_else(
            width >= 428.,
            |bar| bar.child(picker::heading(Tool::Spatial, p)),
            |bar| bar.child(div().flex_1()),
        )
        .child(
            controls(
                "spatial-zoom-out",
                t("Zoom out"),
                Icon::Minus,
                Motion::Zoom(1. / STEP),
            )
            .disabled(zoom <= hub.spatial.atlas.choose(target.view).0.minimum(target.view)),
        )
        .child(
            PushButton::new("spatial-reset", format!("{:.0}%", zoom * 100.), p)
                .selector("spatial-reset")
                .tooltip(t("Reset zoom"))
                .on_click({
                    let owner = target.clone();
                    move |_, window, cx| owner.dispatch(Input::Move(Motion::Reset), window, cx)
                }),
        )
        .child(
            controls(
                "spatial-zoom-in",
                t("Zoom in"),
                Icon::Plus,
                Motion::Zoom(STEP),
            )
            .disabled(zoom >= geometry::MAX),
        )
        .child(controls(
            "spatial-fit",
            t("Fit to view"),
            Icon::Expand,
            Motion::Fit,
        ))
        .child(div().w(px(space::XXS)).h(px(space::XL)).bg(p.hairline))
        .child(action(
            "spatial-close",
            t("Close"),
            Icon::XMark,
            Input::Close,
        ))
        .into_any_element()
}

pub(super) fn footer(target: &Target, hub: &Hub, p: &Palette) -> AnyElement {
    let panel = &hub.session.panel;
    let selected = hub.spatial.selected;
    let owner = target.clone();
    let item = &panel.spatial[selected];
    let (glyph, _, _) = style(item.kind, p);
    let label = if !panel.message.is_empty() {
        panel.message.as_str()
    } else {
        t("Drag to move · Scroll to zoom")
    };
    div()
        .absolute()
        .bottom_0()
        .left_0()
        .right_0()
        .h(px(BAR))
        .px(px(space::XL))
        .flex()
        .items_center()
        .gap(px(space::ML))
        .child(icon(glyph, space::XL, p.icon))
        .child(
            TextRole::SupportingStrong
                .apply(div())
                .text_color(p.text)
                .child(format!("{} / {}", selected + 1, panel.spatial.len())),
        )
        .child(
            TextRole::Body
                .apply(div())
                .text_color(p.text)
                .flex_1()
                .min_w_0()
                .truncate()
                .child(if !panel.message.is_empty() && target.view.w < 680. {
                    label.to_owned()
                } else {
                    item.title.clone()
                }),
        )
        .when(target.view.w >= 680., |bar| {
            bar.child(
                TextRole::Supporting
                    .apply(div())
                    .text_color(p.text_secondary)
                    .truncate()
                    .child(label.to_owned()),
            )
        })
        .child(
            PushButton::new("spatial-open", t("Open"), p)
                .selector("spatial-open")
                .kind(ButtonKind::Primary)
                .on_click(move |_, window, cx| owner.dispatch(Input::Open, window, cx)),
        )
        .into_any_element()
}

pub(super) fn grid(p: &Palette, pose: Pose) -> AnyElement {
    let background = p.canvas();
    let color = p.text.opacity(opacity::STATUS_EDGE);
    let spacing = (space::HUGE * pose.zoom).clamp(space::XXL, space::HUGE * 2.);
    canvas(
        |_, _, _| (),
        move |bounds, _, window, _| {
            window.paint_quad(fill(bounds, background));
            let diameter = px(space::XXS);
            let mut x = pose.x.rem_euclid(spacing);
            while x < points(bounds.size.width) {
                let mut y = pose.y.rem_euclid(spacing);
                while y < points(bounds.size.height) {
                    let origin = bounds.origin + point(px(x), px(y));
                    let area = Bounds::new(origin, size(diameter, diameter));
                    window.paint_quad(fill(area, color).corner_radii(diameter * 0.5));
                    y += spacing;
                }
                x += spacing;
            }
        },
    )
    .absolute()
    .inset_0()
    .into_any_element()
}

fn style(kind: SpatialKind, p: &Palette) -> (Icon, Hsla, &'static str) {
    match kind {
        SpatialKind::Tab => (Icon::Globe, p.accent, t("Tabs")),
        SpatialKind::Document => (Icon::DocText, p.success, t("Documents")),
        SpatialKind::Note => (Icon::Pencil, p.warning, t("Notes")),
    }
}

pub(super) fn lanes(scene: &Scene, pose: Pose, view: Rect, p: &Palette) -> Vec<AnyElement> {
    scene
        .groups
        .iter()
        .filter_map(|group| {
            let header = pose.project(group.bounds);
            if !geometry::intersects(header, view) {
                return None;
            }
            let (glyph, ink, name) = style(group.kind, p);
            let role = if header.h >= space::HUGE {
                TextRole::Title
            } else {
                TextRole::CaptionStrong
            };
            Some(
                div()
                    .place_at(header)
                    .flex()
                    .items_center()
                    .gap(px(space::M))
                    .overflow_hidden()
                    .when(header.h >= space::L, |row| {
                        row.child(icon(glyph, space::XL.min(header.h), p.text))
                            .child(
                                role.apply(div())
                                    .min_w_0()
                                    .truncate()
                                    .text_color(p.text)
                                    .child(name),
                            )
                            .child(
                                TextRole::CaptionStrong
                                    .apply(div())
                                    .px(px(space::S))
                                    .rounded(px(radius::badge()))
                                    .bg(ink.opacity(opacity::TINT_WASH))
                                    .text_color(p.text)
                                    .child(group.count.to_string()),
                            )
                    })
                    .child(
                        div()
                            .flex_1()
                            .h(px(space::XXS))
                            .rounded_full()
                            .bg(ink.opacity(opacity::MARKER)),
                    )
                    .into_any_element(),
            )
        })
        .collect()
}

pub(super) fn cards(
    items: &[SpatialItem],
    selected: usize,
    scene: &Scene,
    target: &Target,
    pose: Pose,
    p: &Palette,
) -> Vec<AnyElement> {
    let visible = scene
        .slots
        .iter()
        .enumerate()
        .filter_map(|(index, source)| {
            let rect = pose.project(*source);
            geometry::intersects(rect, target.view).then_some((index, rect))
        });
    visible
        .map(|(index, rect)| {
            let item = &items[index];
            let (glyph, ink, _) = style(item.kind, p);
            let active = index == selected;
            let compact = rect.h < space::HUGE * 2.;
            let mini = rect.h < space::HUGE;
            let large = rect.h > space::HUGE * 4.;
            let title = if large {
                TextRole::Heading
            } else if compact {
                TextRole::CaptionStrong
            } else {
                TextRole::BodyStrong
            };
            let secondary = if large {
                TextRole::Body
            } else {
                TextRole::Supporting
            };
            let pad = (rect.h * 0.12).clamp(space::XS, space::XL);
            let fill = p.panel.blend(ink.opacity(if active {
                opacity::TINT_WASH
            } else {
                opacity::WASH
            }));
            let edge = if active { p.accent } else { p.panel_border };
            let hover = p.accent;
            let owner = target.clone();
            let hit = PushButton::surface(
                ("spatial-card", index),
                item.title.clone(),
                move |event, _, cx| {
                    owner.update(cx, |hub, cx| {
                        if matches!(event, gpui::ClickEvent::Mouse(_)) && hub.spatial.moved {
                            hub.spatial.drag = None;
                            cx.notify();
                            return;
                        }
                        activate(hub, index, cx);
                    });
                },
            )
            .debug_selector(move || format!("spatial-card-{index}"))
            .tooltip(tooltip(item.title.clone().into(), p))
            .place_at(rect)
            .cursor_pointer();
            let card = div()
                .size_full()
                .rounded(px(if compact {
                    radius::badge()
                } else {
                    radius::card()
                }))
                .overflow_hidden()
                .bg(if mini {
                    p.panel.blend(ink.opacity(opacity::MUTED))
                } else {
                    fill
                })
                .when_else(active, |card| card.border_2(), |card| card.border_1())
                .border_color(edge)
                .hover(move |el| el.border_color(hover))
                .when(!mini, |card| {
                    card.p(px(pad))
                        .flex()
                        .when_else(
                            compact,
                            |card| card.items_center().gap(px(space::S)),
                            |card| card.flex_col().justify_center().gap(px(space::XXS)),
                        )
                        .when(rect.h >= space::HUGE + space::XXS, |card| {
                            card.child(
                                div()
                                    .flex()
                                    .flex_none()
                                    .items_center()
                                    .justify_between()
                                    .when(!compact, |row| row.mb(px(space::XS)))
                                    .child(icon(
                                        glyph,
                                        if large { space::XXXL } else { space::XL },
                                        p.icon,
                                    ))
                                    .when(active && !compact, |row| {
                                        row.child(icon(Icon::ArrowUpRight, space::XL, p.text))
                                    }),
                            )
                        })
                        .child(
                            title
                                .apply(div())
                                .min_w_0()
                                .truncate()
                                .text_color(p.text)
                                .child(item.title.clone()),
                        )
                        .when(
                            !compact
                                && rect.h >= space::HUGE * 2. + space::ML
                                && !item.detail.is_empty(),
                            |card| {
                                card.child(
                                    secondary
                                        .apply(div())
                                        .min_w_0()
                                        .truncate()
                                        .text_color(p.text_secondary)
                                        .child(item.detail.clone()),
                                )
                            },
                        )
                });
            hit.child(card).into_any_element()
        })
        .collect()
}
