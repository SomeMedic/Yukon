use super::*;
use crate::primitives::tokens::opacity;
use gpui::{Hsla, Image, ImageFormat, img, linear_color_stop, linear_gradient};
use std::sync::OnceLock;

impl Tool {
    pub(super) fn title(self) -> &'static str {
        match self {
            Self::Timeline => "Time Machine",
            Self::Tiles => "Live Tiles",
            Self::Radar => "Radar",
            Self::Trail => "Trail",
            Self::Find => "Universal Find",
            Self::Ghost => "Ghost Tabs",
            Self::Snapshots => "Snapshots",
        }
    }

    fn subtitle(self) -> &'static str {
        match self {
            Self::Timeline => t("Restore windows and tabs from this session"),
            Self::Tiles => t("Pin part of a page"),
            Self::Radar => t("Get alerts when content changes"),
            Self::Trail => t("Trace your path between pages"),
            Self::Find => t("Search text across tabs"),
            Self::Ghost => t("Open an isolated temporary tab"),
            Self::Snapshots => t("Read offline and compare versions"),
        }
    }

    fn artwork(self) -> Arc<Image> {
        static ART: [OnceLock<Arc<Image>>; Tool::ALL.len()] =
            [const { OnceLock::new() }; Tool::ALL.len()];
        ART[self as usize]
            .get_or_init(|| {
                let bytes: &[u8] = match self {
                    Self::Timeline => include_bytes!("../../../assets/fieldkit/timeline.svg"),
                    Self::Tiles => include_bytes!("../../../assets/fieldkit/tiles.svg"),
                    Self::Radar => include_bytes!("../../../assets/fieldkit/radar.svg"),
                    Self::Trail => include_bytes!("../../../assets/fieldkit/trail.svg"),
                    Self::Find => include_bytes!("../../../assets/fieldkit/find.svg"),
                    Self::Ghost => include_bytes!("../../../assets/fieldkit/ghost.svg"),
                    Self::Snapshots => include_bytes!("../../../assets/fieldkit/snapshots.svg"),
                };
                Arc::new(Image::from_bytes(ImageFormat::Svg, bytes.to_vec()))
            })
            .clone()
    }
}

pub(super) fn heading(tool: Option<Tool>, p: &Palette) -> gpui::Div {
    let image = tool.map_or_else(crate::ntp::yukon_logo, Tool::artwork);
    div()
        .flex()
        .flex_1()
        .min_w_0()
        .items_center()
        .gap(px(space::ML))
        .when(tool.is_none(), |row| row.pl(px(space::XS)))
        .child(img(image).flex_none().size(px(space::XXXL)))
        .child(
            TextRole::Heading
                .apply(div())
                .min_w_0()
                .truncate()
                .text_color(p.text)
                .child(tool.map_or(t("Yukon tools"), Tool::title)),
        )
}

fn landscape(p: &Palette, base: Hsla, width: f32) -> gpui::Div {
    div()
        .absolute()
        .right_0()
        .top_0()
        .bottom_0()
        .w(px(width))
        .child(
            crate::wallpaper::fit::still(p.browser_theme, p.dark, radius::card())
                .absolute()
                .inset_0(),
        )
        .child(div().absolute().inset_0().bg(linear_gradient(
            90.,
            linear_color_stop(base, 0.12),
            linear_color_stop(base.opacity(0.), 0.78),
        )))
}

impl HomeTools {
    pub(super) fn tools(&self, ui: &Entity<Hub>, width: f32) -> AnyElement {
        let two_columns = width >= tools::GRID_MIN_WIDTH;
        let gap = if two_columns { space::ML } else { space::S };
        let p = self.p;
        let tile = |index: usize| {
            let tool = Tool::ALL[index];
            let primary = tool == Tool::Timeline;
            let ui = ui.clone();
            let fill = if primary {
                p.panel.blend(p.accent.opacity(opacity::WASH))
            } else {
                p.panel.blend(p.divider.opacity(opacity::MARKER))
            };
            let illustrated = primary && width >= tools::SCENE_MIN_WIDTH;
            let art_width = if two_columns {
                tools::SCENE_WIDTH
            } else {
                tools::NARROW_SCENE_WIDTH
            };
            let (height, icon_side) = tools::tile_size(two_columns, primary);
            let inset = if two_columns { space::L } else { space::M };
            let title = if primary {
                TextRole::Heading
            } else {
                TextRole::Title
            };
            ListRow::new(("home-tool", index), &p)
                .debug_selector(move || format!("tools-item-{index}"))
                .label(tool.title())
                .on_click(move |_, window, cx| {
                    ui.update(cx, |hub, cx| hub.show(tool, &p, window, cx))
                })
                .corner(radius::card())
                .padding(inset, if two_columns { space::L } else { space::XS })
                .min_w_0()
                .when(!primary, |el| el.flex_1())
                .min_h(px(height))
                .gap(px(inset))
                .bg(fill)
                .border_1()
                .border_color(p.divider.opacity(opacity::MUTED))
                .hover(move |el| el.border_color(p.accent.opacity(opacity::MUTED)))
                .when(illustrated, |el| el.child(landscape(&p, fill, art_width)))
                .child(img(tool.artwork()).flex_none().size(px(icon_side)))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_w_0()
                        .gap(px(if two_columns { space::XS } else { space::XXS }))
                        .when(illustrated, |el| {
                            el.mr(px(art_width * tools::SCENE_CLEARANCE))
                        })
                        .child(
                            title
                                .apply(div())
                                .text_color(p.text)
                                .debug_selector(move || format!("tools-name-{index}"))
                                .child(tool.title()),
                        )
                        .child(
                            TextRole::Supporting
                                .apply(div())
                                .text_color(p.text_secondary)
                                .debug_selector(move || format!("tools-hint-{index}"))
                                .child(tool.subtitle()),
                        ),
                )
                .when(!illustrated, |el| {
                    el.with_state(move |state| {
                        let color = if state.hovered {
                            p.accent
                        } else {
                            p.text_secondary.opacity(opacity::CAPTION_GLYPH)
                        };
                        icon(Icon::ChevronRight, space::L, color).into_any_element()
                    })
                })
        };
        let columns = if two_columns { 2 } else { 1 };
        div()
            .flex()
            .flex_col()
            .gap(px(gap))
            .child(tile(0))
            .children((1..Tool::ALL.len()).step_by(columns).map(|i| {
                div()
                    .flex()
                    .gap(px(gap))
                    .children((i..(i + columns).min(Tool::ALL.len())).map(&tile))
            }))
            .into_any_element()
    }
}
