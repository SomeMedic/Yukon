use super::{Dialog, SheetSize};
use crate::i18n::t;
use crate::icon_picker::symbols::SymbolWeight;
use crate::look::Palette;
use crate::primitives::controls::IconButton;
use crate::primitives::icons::Icon;
use crate::scale::px;
use gpui::{AnyElement, FontWeight, ParentElement, SharedString, Styled, div, prelude::*};
use yukon_theme::BrowserTheme;

const WIDTH: f32 = 457.;
const INSET: f32 = 27.;
const TITLE_SIZE: f32 = 25.;
const BODY_SIZE: f32 = 15.5;
pub(crate) const LEADING: f32 = 49.;
pub(crate) const LABEL: f32 = 15.;
pub(crate) const DETAIL: f32 = 13.;

pub(crate) fn panel_fill(p: &Palette) -> Option<gpui::Div> {
    p.browser_surface_fill.map(|_| {
        let fill = if p.glass {
            p.panel.alpha(if p.dark { 0.27 } else { 0.40 })
        } else {
            p.panel
        };
        div()
            .absolute()
            .inset_0()
            .rounded(px(corner(p.browser_theme)))
            .bg(fill)
            .when(p.browser_theme == BrowserTheme::Canoe, |layer| {
                layer.border(px(0.8)).border_color(p.text.opacity(0.38))
            })
    })
}

pub(crate) fn divider(p: &Palette) -> gpui::Div {
    crate::primitives::list::divider(p, false, 0.).h(px(0.8))
}

pub(crate) fn dim_popover(p: &Palette, progress: f32, panel: AnyElement) -> AnyElement {
    let tint = p.scrim.alpha(0.13 * progress);
    div()
        .absolute()
        .inset_0()
        .bg(tint)
        .child(crate::content::web_slot::page_shade(tint.a))
        .child(panel)
        .into_any_element()
}

pub(crate) fn corner(theme: BrowserTheme) -> f32 {
    match theme {
        BrowserTheme::Lagoon => 28.,
        BrowserTheme::Carbon => 14.,
        BrowserTheme::Canoe => 19.,
    }
}

fn geometry(theme: BrowserTheme, available: f32) -> (f32, f32) {
    let width = WIDTH.min((available - 24.).max(0.));
    let offset: f32 = match theme {
        BrowserTheme::Lagoon if !theme.narrow(available) => 125.,
        BrowserTheme::Carbon => 28.,
        _ => 0.,
    };
    (width, offset.min(((available - width) * 0.5 - 12.).max(0.)))
}

pub(crate) fn title(theme: BrowserTheme, label: impl Into<SharedString>, size: f32) -> gpui::Div {
    div()
        .min_w_0()
        .text_size(px(size))
        .line_height(px(size + 5.))
        .font_weight(if theme == BrowserTheme::Carbon {
            FontWeight::MEDIUM
        } else {
            FontWeight::BOLD
        })
        .when(theme == BrowserTheme::Canoe, |text| {
            text.font_family("Georgia")
        })
        .child(label.into())
}

pub(crate) fn close(
    id: &'static str,
    c: &crate::window::chrome::Chrome<'_>,
    click: impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static,
) -> IconButton {
    let p = c.p;
    IconButton::new(id, Icon::XMark, p)
        .symbol(std::sync::Arc::clone(c.host), "xmark")
        .glyph(14.)
        .weight(SymbolWeight::Medium)
        .color(p.text_secondary)
        .selector(id)
        .label(t("Close"))
        .tooltip("Close", p)
        .on_click(click)
}

pub(crate) struct AccessPrompt {
    pub id: &'static str,
    pub close_id: &'static str,
    pub glyph: AnyElement,
    pub source: SharedString,
    pub question: SharedString,
    pub description: SharedString,
    pub detail: Option<AnyElement>,
    pub decline: (&'static str, &'static str, crate::msg::Msg),
    pub accept: (&'static str, &'static str, crate::msg::Msg),
    pub dismiss: crate::msg::Msg,
}

impl AccessPrompt {
    pub(crate) fn dialog(self, c: &crate::window::chrome::Chrome<'_>, available: f32) -> Dialog {
        let p = c.p;
        let theme = p.browser_theme;
        let (width, offset) = geometry(theme, available);
        let mut dialog = Dialog::sheet(self.id, SheetSize::M, p)
            .selector(self.id)
            .pad(INSET)
            .on_dismiss(c.emit.dismiss(self.dismiss.clone()));
        dialog.width = width;
        dialog.access = Some((corner(theme), offset));
        let action = |(id, label, msg): (&'static str, &'static str, crate::msg::Msg), primary| {
            crate::pages::library_action(id, label, None, primary, p, c.emit.click(msg))
        };
        dialog
            .children(panel_fill(p))
            .child(
                div()
                    .id((self.id, 0usize))
                    .min_h_0()
                    .overflow_y_scroll()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(12.))
                            .pb(px(21.))
                            .child(self.glyph)
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .whitespace_normal()
                                    .text_size(px(LABEL))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(p.text_secondary)
                                    .child(self.source),
                            )
                            .child(div().mr(px(-5.)).child(close(
                                self.close_id,
                                c,
                                c.emit.click(self.dismiss),
                            ))),
                    )
                    .child(title(theme, self.question, TITLE_SIZE).whitespace_normal())
                    .child(
                        div()
                            .py(px(yukon_theme::tokens::space::L))
                            .text_size(px(BODY_SIZE))
                            .line_height(px(22.))
                            .text_color(p.text_secondary)
                            .whitespace_normal()
                            .child(self.description),
                    )
                    .children(self.detail),
            )
            .child(
                div()
                    .flex_none()
                    .flex()
                    .flex_wrap()
                    .justify_end()
                    .gap(px(11.))
                    .pt(px(INSET))
                    .child(action(self.decline, false))
                    .child(action(self.accept, true)),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn access_prompts_use_the_artboard_centers_and_fit_narrow_windows() {
        for (theme, offset) in BrowserTheme::ALL.into_iter().zip([125., 28., 0.]) {
            assert_eq!(geometry(theme, 1360.), (457., offset));
            for w in 250..=1360 {
                let (width, dx) = geometry(theme, w as f32);
                assert!(width + dx * 2. + 24. <= w as f32);
            }
        }
    }
}
