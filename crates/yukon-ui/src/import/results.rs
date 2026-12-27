use super::kind_look;
use crate::host_data::{ImportProgress, StageState};

pub fn plural(n: usize, word: &str) -> String {
    if crate::i18n::active() == crate::i18n::Locale::Russian {
        let forms = match word {
            "tab" => ["вкладка", "вкладки", "вкладок"],
            "pinned tab" => [
                "закреплённая вкладка",
                "закреплённые вкладки",
                "закреплённых вкладок",
            ],
            "bookmark" => ["закладка", "закладки", "закладок"],
            "history item" => ["запись в истории", "записи в истории", "записей в истории"],
            "card" => ["карта", "карты", "карт"],
            "password" => ["пароль", "пароля", "паролей"],
            "address" => ["адрес", "адреса", "адресов"],
            "cookie" => ["файл cookie", "файла cookie", "файлов cookie"],
            "Air Traffic Control rule" => [
                "правило маршрутизации",
                "правила маршрутизации",
                "правил маршрутизации",
            ],
            "archived tab" => ["вкладка в архиве", "вкладки в архиве", "вкладок в архиве"],
            _ => return crate::i18n::item_count(n),
        };
        return crate::i18n::russian_count(n, forms);
    }
    if word == "address" && n != 1 {
        return format!("{n} addresses");
    }
    format!("{n} {word}{}", if n == 1 { "" } else { "s" })
}

pub fn summary(progress: &ImportProgress) -> Vec<String> {
    let counted = |key: &str, word: &str| {
        progress
            .stage(key)
            .filter(|stage| stage.state != StageState::Waiting && stage.done > 0)
            .map(|stage| plural(stage.done, word))
    };
    let autofill = progress.stage("autofill").map_or(0, |stage| stage.done);
    let addresses = progress.addresses.min(autofill);
    let cards = autofill - addresses
        + progress
            .stage("cards")
            .filter(|stage| stage.state != StageState::Waiting)
            .map_or(0, |stage| stage.done);
    [
        counted("bookmarks", "bookmark"),
        counted("history", "history item"),
        counted("passwords", "password"),
        counted("cookies", "cookie"),
        (addresses > 0).then(|| plural(addresses, "address")),
        (cards > 0).then(|| plural(cards, "card")),
        counted("tabs", "tab"),
        counted("linkRules", "Air Traffic Control rule"),
        counted("archive", "archived tab"),
    ]
    .into_iter()
    .flatten()
    .collect()
}

pub fn failures(progress: &ImportProgress) -> Vec<String> {
    progress
        .stages
        .iter()
        .filter(|stage| matches!(stage.state, StageState::Failed(_)))
        .map(|stage| {
            crate::i18n::tf(
                "{category} import failed",
                &[("category", crate::i18n::t(kind_look(&stage.key).0))],
            )
        })
        .collect()
}
