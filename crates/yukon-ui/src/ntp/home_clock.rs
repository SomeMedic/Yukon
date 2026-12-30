use std::sync::OnceLock;
use std::time::Duration;

use chrono::{DateTime, Datelike, Local};
use gpui::{App, FontWeight, SharedString, Subscription, Task, Window, div, prelude::*};
use yukon_state::settings::Language;

use super::home::tracked;
use crate::look::Palette;
use crate::primitives::a11y::{Accessible, Role};
use crate::primitives::tokens::space;
use crate::scale::px;
use crate::window::layout::Rect;
use yukon_theme::layout::home::{
    CARBON_CLOCK, CARBON_DATE, CARBON_DATE_TOP, CARBON_DAY, CARBON_TIME_DOT, CARBON_TIME_DOT_GAP,
    CARBON_TIME_SEPARATOR, CARBON_TRACKING,
};

struct MinuteTimer {
    task: Option<Task<()>>,
    _visibility: Subscription,
}

fn until_next_minute(ms: i64) -> Duration {
    Duration::from_millis((60_000 - ms.rem_euclid(60_000)) as u64)
}

impl MinuteTimer {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let task = window.is_visible().then(|| Self::tick(cx));
        let visibility = cx.observe_window_visibility(window, |timer, visibility, _, cx| {
            timer.task = visibility.is_visible().then(|| Self::tick(cx));
            if visibility.is_visible() {
                cx.notify();
            }
        });
        Self {
            task,
            _visibility: visibility,
        }
    }

    fn tick(cx: &mut Context<Self>) -> Task<()> {
        cx.spawn(async move |this, cx| {
            loop {
                let sleep = until_next_minute(Local::now().timestamp_millis());
                cx.background_executor().timer(sleep).await;
                if this.update(cx, |_, cx| cx.notify()).is_err() {
                    break;
                }
            }
        })
    }
}

pub(super) fn watch_minutes(key: &'static str, window: &mut Window, cx: &mut App) {
    window.use_keyed_state(key, cx, MinuteTimer::new);
}

#[derive(IntoElement)]
pub(super) struct Clock {
    pub(super) p: Palette,
    pub(super) watch: bool,
    pub(super) language: Language,
    pub(super) frame: Rect,
}

fn date(now: &DateTime<Local>, tag: &str) -> (String, String) {
    let day = now.weekday().num_days_from_monday() as usize;
    match tag.split(['-', '_']).next().unwrap_or_default() {
        "ru" => {
            let days = [
                "Понедельник",
                "Вторник",
                "Среда",
                "Четверг",
                "Пятница",
                "Суббота",
                "Воскресенье",
            ];
            let months = [
                "января",
                "февраля",
                "марта",
                "апреля",
                "мая",
                "июня",
                "июля",
                "августа",
                "сентября",
                "октября",
                "ноября",
                "декабря",
            ];
            (
                days[day].to_owned(),
                format!("{} {}", now.day(), months[now.month0() as usize]),
            )
        }
        "zh" => {
            let days = [
                "星期一",
                "星期二",
                "星期三",
                "星期四",
                "星期五",
                "星期六",
                "星期日",
            ];
            (
                days[day].to_owned(),
                format!("{}月{}日", now.month(), now.day()),
            )
        }
        _ => (
            now.format("%A").to_string(),
            now.format("%B %-d").to_string(),
        ),
    }
}

impl RenderOnce for Clock {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        if self.watch {
            watch_minutes("ntp-minute", window, cx);
        }
        let now = Local::now();
        let hours = now.format("%H").to_string();
        let minutes = now.format("%M").to_string();
        static SYSTEM_TAG: OnceLock<String> = OnceLock::new();
        let tag = match self.language {
            Language::System => SYSTEM_TAG
                .get_or_init(|| crate::i18n::system_tag().unwrap_or_default())
                .as_str(),
            _ => crate::i18n::active().tag(),
        };
        let (weekday, date) = date(&now, tag);
        let frame = self.frame;
        let size = CARBON_CLOCK.min(frame.h * 0.9).min(frame.w * 0.34);
        let scale = size / CARBON_CLOCK;
        let tracking = CARBON_TRACKING * scale;
        let ink = self.p;
        let dot = || {
            div()
                .size(px(CARBON_TIME_DOT * scale))
                .rounded_full()
                .bg(ink.text)
        };
        div()
            .id("ntp-clock")
            .debug_selector(|| "ntp-clock".into())
            .a11y_raw(Role::Heading, format!("{hours}:{minutes} {weekday} {date}"))
            .absolute()
            .left(px(frame.x))
            .top(px(frame.y))
            .w(px(frame.w))
            .h(px(frame.h))
            .flex()
            .items_center()
            .gap(px(space::XXXL))
            .text_color(ink.text)
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .child(tracked(&hours, size, tracking, FontWeight::LIGHT))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_none()
                            .items_center()
                            .w(px(CARBON_TIME_SEPARATOR * scale))
                            .pt(px(space::XS * scale))
                            .gap(px(CARBON_TIME_DOT_GAP * scale))
                            .child(dot())
                            .child(dot()),
                    )
                    .child(tracked(&minutes, size, tracking, FontWeight::LIGHT)),
            )
            .when(frame.w >= 400.0 && frame.h >= 64.0, |row| {
                row.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(space::XS))
                        .pt(px(CARBON_DATE_TOP))
                        .child(
                            div()
                                .text_size(px(CARBON_DAY))
                                .font_weight(FontWeight::MEDIUM)
                                .line_height(px(20.0))
                                .child(SharedString::from(weekday)),
                        )
                        .child(
                            div()
                                .text_color(ink.text_secondary)
                                .text_size(px(CARBON_DATE))
                                .line_height(px(19.0))
                                .child(SharedString::from(date)),
                        ),
                )
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    #[test]
    fn next_refresh_is_on_the_wall_clock_minute() {
        assert_eq!(until_next_minute(116_822), Duration::from_millis(3_178));
        assert_eq!(until_next_minute(120_000), Duration::from_secs(60));
        assert_eq!(until_next_minute(120_001), Duration::from_millis(59_999));
    }

    #[test]
    fn date_uses_the_current_language_and_local_calendar() {
        let now = Local.with_ymd_and_hms(2026, 12, 26, 9, 41, 0).unwrap();
        assert_eq!(date(&now, "ru-RU"), ("Суббота".into(), "26 декабря".into()));
        assert_eq!(date(&now, "zh-Hans"), ("星期六".into(), "12月26日".into()));
        assert_eq!(date(&now, "en"), ("Saturday".into(), "December 26".into()));
    }
}
