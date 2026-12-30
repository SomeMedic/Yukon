use base64::{Engine as _, engine::general_purpose::STANDARD};
use yukon_ui::fieldkit::Preview;
use yukon_ui::i18n::t;

use super::Row;
use super::requests::model::{Entry, Kind, Picture};
pub(super) use super::requests::{State, clear, run};

pub(super) fn groups() -> [(&'static str, &'static str); 5] {
    [
        ("all", t("All")),
        ("image", t("Images")),
        ("svg", "SVG"),
        ("font", t("Fonts")),
        ("other", t("Other")),
    ]
}

pub(super) fn matches(entry: &Entry, filter: &str) -> bool {
    match filter {
        "all" => true,
        "image" => entry.kind == Kind::Image,
        "svg" => entry.kind == Kind::Svg,
        "font" => entry.kind == Kind::Font,
        "other" => !matches!(entry.kind, Kind::Image | Kind::Svg | Kind::Font),
        _ => false,
    }
}

pub(super) fn summary(rows: &[Entry]) -> String {
    let count = |kind| rows.iter().filter(|r| r.kind == kind).count();
    format!(
        "{} {} · {} {} · SVG {} · {} {}",
        t("Resources"),
        rows.len(),
        t("Images"),
        count(Kind::Image),
        count(Kind::Svg),
        t("Fonts"),
        count(Kind::Font)
    )
}

pub(super) fn description(entry: &Entry) -> String {
    let mut parts = vec![entry.kind.label().to_owned()];
    if let (Some(w), Some(h)) = (entry.w, entry.h)
        && w > 0
        && h > 0
    {
        parts.push(format!("{w} × {h}"));
    }
    if let Some(style) = &entry.style {
        parts.push(style.clone());
    }
    if !entry.host.is_empty() {
        parts.push(entry.host.clone());
    }
    parts.join(" · ")
}

pub(super) fn row(entry: &Entry, action: String) -> Row {
    let label = if entry.viewable {
        t("Preview")
    } else {
        t("Details")
    };
    Row::new(entry.title(), description(entry)).button(label, action)
}

pub(super) fn preview(entry: &Entry, picture: &Picture) -> Option<Preview> {
    let (width, height) = (picture.w, picture.h);
    if !entry.viewable || !(1..=320).contains(&width) || !(1..=320).contains(&height) {
        return None;
    }
    let bytes = (width * height * 4) as usize;
    if picture.rgba.len() != bytes.div_ceil(3) * 4 {
        return None;
    }
    let mut pixels = STANDARD.decode(&picture.rgba).ok()?;
    if pixels.len() != bytes {
        return None;
    }
    for pixel in pixels.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
    }
    Some(Preview {
        title: entry.kind.label().into(),
        detail: format!("{width} × {height}"),
        width,
        height,
        bgra: pixels.into(),
    })
}
