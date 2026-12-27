use super::{PasswordAsk, security_display_origin};
use crate::i18n::{t, tf};

pub fn password_title(ask: &PasswordAsk) -> String {
    if ask.update {
        t("Update saved password?").to_owned()
    } else {
        tf(
            "Save password for {site}?",
            &[("site", &security_display_origin(&ask.origin))],
        )
    }
}

pub fn password_message(ask: &PasswordAsk) -> String {
    if ask.update {
        tf(
            "It will be auto-filled on {site}",
            &[("site", &security_display_origin(&ask.origin))],
        )
    } else {
        t("That way, it'll be auto-filled next time").to_owned()
    }
}

pub fn password_username_line(ask: &PasswordAsk, username: &str) -> String {
    if !username.is_empty() {
        return username.to_owned();
    }
    match &ask.federation {
        Some(federation) => tf(
            "Signed in with {name}",
            &[("name", &security_display_origin(federation))],
        ),
        None => t("No username").to_owned(),
    }
}

pub fn password_dots(length: u32) -> String {
    "•".repeat(length.min(16) as usize)
}

pub fn password_choices(ask: &PasswordAsk) -> &[String] {
    if ask.update && ask.usernames.len() > 1 {
        &ask.usernames
    } else {
        &[]
    }
}
