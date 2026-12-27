use gpui::{Context, Window};
use serde_json::Value;
use yukon_state::ProfileId;

use super::{
    Detail, SettingsCall, SettingsQuery, SettingsWindowView, Sheet, call, close_sheet, drop_search,
    profile_of, value,
};

pub(super) fn unlocked(view: &SettingsWindowView, profile: &ProfileId) -> bool {
    value(view, SettingsQuery::PasswordsUnlocked(profile.clone()))
        .and_then(|v| v.as_bool())
        .unwrap_or(false)
}

pub fn close_password_sheet_when_locked(
    view: &mut SettingsWindowView,
    window: &mut Window,
    cx: &mut Context<SettingsWindowView>,
) {
    if let Some(Sheet::Password { profile, .. }) = &view.sub.sheet
        && !unlocked(view, profile)
    {
        close_sheet(view, window, cx);
        view.sub.subscriptions.clear();
    }
    if view.sub.detail == Some(Detail::Passwords)
        && !profile_of(view).is_some_and(|profile| unlocked(view, &profile))
    {
        drop_search(view, cx);
        view.sub.memo.passwords = Default::default();
        view.sub.memo.passwords_shown = Default::default();
        view.sub.memo.never_saved = Default::default();
    }
}

pub(super) fn reveal_password(view: &mut SettingsWindowView, cx: &mut Context<SettingsWindowView>) {
    let Some(Sheet::Password { profile, saved, .. }) = view.sub.sheet.clone() else {
        return;
    };
    let asked_for = profile.clone();
    view.sub.reveal_ticket += 1;
    let ticket = view.sub.reveal_ticket;
    call(
        view,
        SettingsCall::RevealPassword {
            profile,
            origin: saved.origin.clone(),
            username: saved.username.clone(),
        },
        cx,
        move |view, result, _| {
            if view.sub.reveal_ticket != ticket || !unlocked(view, &asked_for) {
                return;
            }
            let secret = result
                .ok()
                .and_then(|v| v.get("password").and_then(Value::as_str).map(str::to_owned));
            if let Some(Sheet::Password {
                profile: open_for,
                saved: open,
                revealed,
                ..
            }) = view.sub.sheet.as_mut()
                && *open_for == asked_for
                && *open == saved
            {
                *revealed = secret;
            }
        },
    );
}
