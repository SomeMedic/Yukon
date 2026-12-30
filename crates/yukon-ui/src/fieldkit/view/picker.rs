use super::*;
use crate::primitives::tokens::opacity;
use gpui::{Hsla, Image, ImageFormat, img, linear_color_stop, linear_gradient};
use std::sync::OnceLock;

pub(super) fn highlight_color(index: usize) -> Option<Hsla> {
    use yukon_theme::ProfileColor::{Blue, Green, Pink, Yellow};
    [Yellow, Green, Blue, Pink]
        .get(index)
        .map(|color| crate::primitives::theme_bridge::hsla(color.spec().swatch))
}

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
            Self::Islands => "Tab Islands",
            Self::Stack => "Tab Stack",
            Self::Benches => "Workbenches",
            Self::Branch => "Branch",
            Self::Parking => "Tab Parking",
            Self::Scroll => "Split Sync",
            Self::Accounts => "Multi-account",
            Self::Mixer => t("Audio mixer"),
            Self::Ocr => t("Text from image"),
            Self::Shot => t("Smart screenshots"),
            Self::Convert => t("File converter"),
            Self::Shelf => t("Drop shelf"),
            Self::Notes => t("Site notes"),
            Self::Marker => t("Highlighter"),
            Self::Cite => t("Copy citation"),
            Self::Localhost => t("Localhost Hub"),
            Self::Environments => t("Environments"),
            Self::Responsive => t("Responsive view"),
            Self::Diff => t("Visual diff"),
            Self::Json => t("JSON viewer"),
            Self::Requests => t("Request monitor"),
            Self::Assets => t("Page assets"),
            Self::Privacy => t("Protection report"),
            Self::Permissions => t("Temporary access"),
            Self::Cleaner => t("Clean link"),
            Self::Curtain => t("Presentation mode"),
            Self::Reset => t("Reset site"),
            Self::Lock => t("Private lock"),
            Self::Landscapes => t("Dynamic landscapes"),
            Self::Weather => t("Weather"),
            Self::Ambient => t("Ambient light"),
            Self::Wheel => t("Command wheel"),
            Self::Gestures => t("Mouse gestures"),
            Self::Cinema => t("Cinema mode"),
            Self::Spatial => t("Spatial overview"),
            Self::Snooze => t("Snooze tabs"),
            Self::Pairs => t("Saved pairs"),
            Self::Collections => t("Tab collections"),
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
            Self::Islands => t("Group related sites and journeys"),
            Self::Stack => t("Flip through a stack of tabs"),
            Self::Benches => t("Save and restore your workspace"),
            Self::Branch => t("Explore in a temporary branch"),
            Self::Parking => t("Set tabs aside and free memory"),
            Self::Scroll => t("Scroll two pages together"),
            Self::Accounts => t("Use separate accounts side by side"),
            Self::Mixer => t("Adjust each tab or listen to one"),
            Self::Ocr => t("Read a picture or video frame"),
            Self::Shot => t("Annotate or blur a capture"),
            Self::Convert => t("Convert images and PDFs"),
            Self::Shelf => t("Drag items between sites"),
            Self::Notes => t("Write for a page or a site"),
            Self::Marker => t("Mark passages in color"),
            Self::Cite => t("Add the title, link and date"),
            Self::Localhost => t("Open local projects and check ports"),
            Self::Environments => t("Switch sites and keep the path"),
            Self::Responsive => t("Compare three screen sizes"),
            Self::Diff => t("See what changed on the page"),
            Self::Json => t("Search values and copy JSON paths"),
            Self::Requests => t("Review load times and errors"),
            Self::Assets => t("Browse images, SVG and fonts"),
            Self::Privacy => t("See what uBlock blocked"),
            Self::Permissions => t("Manage camera, mic and location"),
            Self::Cleaner => t("Remove tracking tags before copying"),
            Self::Curtain => t("Share just the current page"),
            Self::Reset => t("Clear cookies and site data"),
            Self::Lock => t("Lock a tab or workspace"),
            Self::Landscapes => t("Follow the local time of day"),
            Self::Weather => t("Rain, snow, fog or clouds"),
            Self::Ambient => t("Match the page or video"),
            Self::Wheel => t("Quick actions at the pointer"),
            Self::Gestures => t("Draw shortcuts on a page"),
            Self::Cinema => t("Dim everything around a video"),
            Self::Spatial => t("Explore tabs, documents and notes"),
            Self::Snooze => t("Bring pages back at a chosen time"),
            Self::Pairs => t("Reopen two pages side by side"),
            Self::Collections => t("Gather links and notes to share"),
        }
    }

    fn artwork(self) -> Arc<Image> {
        static ART: [OnceLock<Arc<Image>>; Tool::COUNT] = [const { OnceLock::new() }; Tool::COUNT];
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
                    Self::Islands => include_bytes!("../../../assets/fieldkit/islands.svg"),
                    Self::Stack => include_bytes!("../../../assets/fieldkit/stack.svg"),
                    Self::Benches => include_bytes!("../../../assets/fieldkit/benches.svg"),
                    Self::Branch => include_bytes!("../../../assets/fieldkit/branch.svg"),
                    Self::Parking => include_bytes!("../../../assets/fieldkit/parking.svg"),
                    Self::Scroll => include_bytes!("../../../assets/fieldkit/scroll.svg"),
                    Self::Accounts => include_bytes!("../../../assets/fieldkit/accounts.svg"),
                    Self::Mixer => include_bytes!("../../../assets/fieldkit/mixer.svg"),
                    Self::Ocr => include_bytes!("../../../assets/fieldkit/ocr.svg"),
                    Self::Shot => include_bytes!("../../../assets/fieldkit/shot.svg"),
                    Self::Convert => include_bytes!("../../../assets/fieldkit/convert.svg"),
                    Self::Shelf => include_bytes!("../../../assets/fieldkit/shelf.svg"),
                    Self::Notes => include_bytes!("../../../assets/fieldkit/notes.svg"),
                    Self::Marker => include_bytes!("../../../assets/fieldkit/marker.svg"),
                    Self::Cite => include_bytes!("../../../assets/fieldkit/cite.svg"),
                    Self::Localhost => include_bytes!("../../../assets/fieldkit/localhost.svg"),
                    Self::Environments => {
                        include_bytes!("../../../assets/fieldkit/environments.svg")
                    }
                    Self::Responsive => include_bytes!("../../../assets/fieldkit/responsive.svg"),
                    Self::Diff => include_bytes!("../../../assets/fieldkit/diff.svg"),
                    Self::Json => include_bytes!("../../../assets/fieldkit/json.svg"),
                    Self::Requests => include_bytes!("../../../assets/fieldkit/requests.svg"),
                    Self::Assets => include_bytes!("../../../assets/fieldkit/assets.svg"),
                    Self::Privacy => include_bytes!("../../../assets/fieldkit/privacy.svg"),
                    Self::Permissions => include_bytes!("../../../assets/fieldkit/permissions.svg"),
                    Self::Cleaner => include_bytes!("../../../assets/fieldkit/cleaner.svg"),
                    Self::Curtain => include_bytes!("../../../assets/fieldkit/curtain.svg"),
                    Self::Reset => include_bytes!("../../../assets/fieldkit/reset.svg"),
                    Self::Lock => include_bytes!("../../../assets/fieldkit/lock.svg"),
                    Self::Landscapes => include_bytes!("../../../assets/fieldkit/landscapes.svg"),
                    Self::Weather => include_bytes!("../../../assets/fieldkit/weather.svg"),
                    Self::Ambient => include_bytes!("../../../assets/fieldkit/ambient.svg"),
                    Self::Wheel => include_bytes!("../../../assets/fieldkit/wheel.svg"),
                    Self::Gestures => include_bytes!("../../../assets/fieldkit/gestures.svg"),
                    Self::Cinema => include_bytes!("../../../assets/fieldkit/cinema.svg"),
                    Self::Spatial => include_bytes!("../../../assets/fieldkit/spatial.svg"),
                    Self::Snooze => include_bytes!("../../../assets/fieldkit/snooze.svg"),
                    Self::Pairs => include_bytes!("../../../assets/fieldkit/pairs.svg"),
                    Self::Collections => include_bytes!("../../../assets/fieldkit/collections.svg"),
                };
                Arc::new(Image::from_bytes(ImageFormat::Svg, bytes.to_vec()))
            })
            .clone()
    }
}

pub(super) fn heading(tool: Tool, p: &Palette) -> gpui::Div {
    div()
        .flex()
        .flex_1()
        .min_w_0()
        .items_center()
        .gap(px(space::ML))
        .child(img(tool.artwork()).flex_none().size(px(space::XXXL)))
        .child(
            TextRole::Heading
                .apply(div())
                .min_w_0()
                .truncate()
                .text_color(p.text)
                .child(tool.title()),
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
    pub(super) fn tools(&self, ui: &Entity<Hub>, width: f32, category: usize) -> AnyElement {
        let two_columns = width >= tools::GRID_MIN_WIDTH;
        let p = self.p;
        let items = Tool::GROUPS[category];
        let dense = !two_columns && items.len() > 7;
        let gap = if two_columns {
            space::ML
        } else if dense {
            space::XS
        } else {
            space::S
        };
        let tile = |index: usize| {
            let tool = items[index];
            let primary = index == 0;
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
            let (height, icon_side) = tools::tile_size(two_columns, primary, dense);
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
                .padding(
                    inset,
                    if two_columns {
                        space::L
                    } else if dense {
                        space::XXS
                    } else {
                        space::XS
                    },
                )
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
            .children((1..items.len()).step_by(columns).map(|i| {
                div()
                    .flex()
                    .gap(px(gap))
                    .children((i..(i + columns).min(items.len())).map(&tile))
            }))
            .into_any_element()
    }
}
