use crate::primitives::a11y::Accessible;
use crate::primitives::theme_bridge::hsla;
use crate::window::chrome::Chrome;
use gpui::Hsla;
use yukon_state::tabs::Tab;

pub const ENGINE_MARK_MIN_ICON: f32 = 14.0;

pub fn engine_mark_plate(dark: bool) -> Hsla {
    if dark {
        hsla(yukon_theme::tokens::ICON_PLATE_DARK)
    } else {
        hsla(yukon_theme::RgbaColor::WHITE)
    }
}

pub fn engine_mark_box(size: f32) -> f32 {
    (size * 0.6).round()
}

type EngineSources = (
    std::sync::Arc<yukon_state::settings::Settings>,
    std::sync::Arc<yukon_state::state::TabMap>,
);

type EngineMarks =
    std::collections::HashMap<yukon_state::TabId, Option<yukon_state::model::PageEngine>>;

thread_local! {
    static ENGINE_MARKS: std::cell::RefCell<(Option<EngineSources>, EngineMarks)> =
        std::cell::RefCell::new((None, EngineMarks::new()));
}

pub fn marked_engine(c: &Chrome, tab: &Tab, size: f32) -> Option<yukon_state::model::PageEngine> {
    if size < ENGINE_MARK_MIN_ICON
        || !c.host.offers_engine_choice()
        || c.host.tab_capture(&tab.id).is_some()
    {
        return None;
    }
    ENGINE_MARKS.with(|cell| {
        let mut cell = cell.borrow_mut();
        let (sources, marks) = &mut *cell;
        let current = sources.as_ref().is_some_and(|(settings, tabs)| {
            std::sync::Arc::ptr_eq(settings, &c.state.settings)
                && std::sync::Arc::ptr_eq(tabs, &c.state.tabs)
        });
        if !current {
            *sources = Some((c.state.settings.clone(), c.state.tabs.clone()));
            marks.clear();
        }
        if let Some(&engine) = marks.get(&tab.id) {
            return engine;
        }
        let engine = yukon_state::engines::engine_mark(c.state, tab.id.as_str());
        marks.insert(tab.id.clone(), engine);
        engine
    })
}

pub fn engine_mark(c: &Chrome, tab: &Tab, size: f32) -> Option<gpui::AnyElement> {
    use gpui::{InteractiveElement, IntoElement, ParentElement, Styled, div, prelude::*, px};
    let active_engine = marked_engine(c, tab, size);
    let active = active_engine.is_some();
    let frame =
        crate::sidebar::tab_badge_motion::engine_mark(c.window.id.as_str(), &tab.id, active_engine);
    if !frame.visible() {
        return None;
    }
    let engine = frame.engine?;
    let side = engine_mark_box(size);
    let name = yukon_state::engines::engine_symbol(engine);
    let key = format!("engine-mark:{name}");
    Some(
        div()
            .id("engine-mark")
            .a11y(
                crate::primitives::a11y::Role::Group,
                crate::i18n::tf(
                    "Opens in {name}",
                    &[("name", yukon_state::engines::engine_name(engine))],
                ),
            )
            .absolute()
            .right(px(-side / 3.0))
            .bottom(px(-side / 3.0))
            .size(px(side))
            .rounded(px(side / 2.0))
            .flex()
            .items_center()
            .justify_center()
            .bg(engine_mark_plate(c.p.dark))
            .opacity(frame.presence)
            .scale(frame.scale())
            .when(active, |this| this.debug_selector(move || key))
            .child(
                crate::primitives::icons::symbol_icon(
                    name,
                    crate::primitives::icons::Icon::Globe,
                    (side - 3.0).max(1.0),
                    c.p.icon,
                )
                .weight(crate::icon_picker::symbols::SymbolWeight::Semibold)
                .centres_ink(),
            )
            .when(frame.moving, |this| {
                this.child(crate::sidebar::tab_row::frame_pump())
            })
            .into_any_element(),
    )
}
