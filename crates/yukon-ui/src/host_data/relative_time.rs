use yukon_state::model::Millis;

fn units(count: Millis, one: &'static str, many: &'static str, forms: [&str; 3]) -> String {
    if count == 1 {
        crate::i18n::t(one).to_owned()
    } else if crate::i18n::active() == crate::i18n::Locale::Russian {
        format!(
            "{} назад",
            crate::i18n::russian_count(count as usize, forms)
        )
    } else {
        crate::i18n::tf(many, &[("count", &count.to_string())])
    }
}

pub fn ago(now: Millis, then: Millis) -> String {
    let seconds = now.saturating_sub(then).max(0) as f64 / 1000.0;
    if seconds < 60.0 {
        return crate::i18n::t("just now").to_owned();
    }
    let minutes = (seconds / 60.0).floor() as Millis;
    if minutes < 60 {
        return units(
            minutes,
            "1 minute ago",
            "{count} minutes ago",
            ["минуту", "минуты", "минут"],
        );
    }
    let hours = minutes / 60;
    if hours < 24 {
        return units(
            hours,
            "1 hour ago",
            "{count} hours ago",
            ["час", "часа", "часов"],
        );
    }
    let days = hours / 24;
    match days {
        1..=6 => units(
            days,
            "yesterday",
            "{count} days ago",
            ["день", "дня", "дней"],
        ),
        7..=29 => units(
            days / 7,
            "1 week ago",
            "{count} weeks ago",
            ["неделю", "недели", "недель"],
        ),
        30..=364 => units(
            days / 30,
            "1 month ago",
            "{count} months ago",
            ["месяц", "месяца", "месяцев"],
        ),
        _ => units(
            days / 365,
            "1 year ago",
            "{count} years ago",
            ["год", "года", "лет"],
        ),
    }
}
