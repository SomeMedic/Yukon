use std::sync::Arc;

use gpui::App;
use yukon_state::Action;
use yukon_state::windows::CommandBarState;
use yukon_ui::omnibox::key_loss::{BarKeyLoss, open_bars};

use crate::coordinator::{AppCoordinator, ShellEffect};

pub fn install(coordinator: &Arc<AppCoordinator>) {
    let weak = Arc::downgrade(coordinator);
    crate::platform::observe_screen_lock(move || {
        if let Some(coordinator) = weak.upgrade() {
            coordinator.invalidate_private_auth();
            coordinator.effect(ShellEffect::ScreenLocked);
        }
    });
}

pub fn locked(coordinator: &AppCoordinator, cx: &mut App) {
    coordinator.lock_passwords_for_screen();
    let bars = open_bars(&coordinator.store().snapshot());
    let close = cx.default_global::<BarKeyLoss>().screen_locked(&bars);
    for window in close {
        coordinator.dispatch_quietly(Action::SetCommandBar {
            window,
            state: CommandBarState::default(),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tab_lifecycle::tests::World;
    use serde_json::json;
    use yukon_state::ProfileId;
    use yukon_ui::settings::data::{Secret, SettingsCall, SettingsQuery};

    fn world() -> World {
        let world = World::new(0);
        for (method, result) in [
            ("ac_passwords_unlock", json!({"unlocked": true})),
            ("ac_passwords_list", json!({"passwords": []})),
            ("ac_passwords_exceptions", json!({"origins": []})),
            ("ac_passwords_reveal", json!({"password": "test"})),
            ("ac_passwords_update", json!({})),
            ("ac_passwords_allow", json!({})),
            ("ac_passwords_remove", json!({})),
        ] {
            world
                .engine
                .set_service_handler(method, move |_, _| Ok(result.clone()));
        }
        world
    }

    #[gpui::test]
    fn screen_lock_revokes_password_access_and_discards_cached_results(
        cx: &mut gpui::TestAppContext,
    ) {
        let _threads = crate::test_fixtures::AppThreads::may_wake_windows(cx);
        let world = world();
        let app = &world.app;
        let profile = ProfileId::default_profile();
        let unlocked = SettingsQuery::PasswordsUnlocked(profile.clone());
        let list = SettingsQuery::Passwords(profile.clone());
        let exceptions = SettingsQuery::NeverSaved(profile.clone());
        let mut reply = app.run_settings_call(SettingsCall::UnlockPasswords(profile.clone()));
        world.pump();
        assert_eq!(
            reply.try_recv().unwrap(),
            Some(Ok(json!({"unlocked": true})))
        );
        assert_eq!(app.settings_value_of(&unlocked), Some(json!(true)));
        app.settings_value_of(&exceptions);
        world.pump();
        assert!(app.cached_settings_value(&list).is_some());
        assert!(app.cached_settings_value(&exceptions).is_some());
        cx.update(|cx| locked(app, cx));
        assert_eq!(app.settings_value_of(&unlocked), Some(json!(false)));
        for query in [list, exceptions] {
            assert_eq!(app.settings_value_of(&query), None);
            world.pump();
            assert_eq!(app.cached_settings_value(&query), None);
        }
        let origin = "https://example.invalid".to_owned();
        let username = "test".to_owned();
        for call in [
            SettingsCall::RevealPassword {
                profile: profile.clone(),
                origin: origin.clone(),
                username: username.clone(),
            },
            SettingsCall::UpdatePassword {
                profile: profile.clone(),
                origin: origin.clone(),
                username: username.clone(),
                new_username: None,
                password: Secret("new".into()),
            },
            SettingsCall::RemovePassword {
                profile: profile.clone(),
                origin: origin.clone(),
                username,
            },
            SettingsCall::AllowSaving {
                profile: profile.clone(),
                origin,
            },
        ] {
            let mut reply = app.run_settings_call(call);
            world.pump();
            assert_eq!(
                reply.try_recv().unwrap(),
                Some(Err("Not authenticated".into()))
            );
        }
        let mut fresh = app.run_settings_call(SettingsCall::UnlockPasswords(profile));
        world.pump();
        assert_eq!(
            fresh.try_recv().unwrap(),
            Some(Ok(json!({"unlocked": true})))
        );
        assert_eq!(app.settings_value_of(&unlocked), Some(json!(true)));
    }

    #[gpui::test]
    fn a_screen_lock_drops_both_pending_authentication_and_pending_lists(
        cx: &mut gpui::TestAppContext,
    ) {
        let _threads = crate::test_fixtures::AppThreads::may_wake_windows(cx);
        let world = world();
        let app = &world.app;
        let gate = world.engine.gate();
        let profile = ProfileId::default_profile();
        for method in ["ac_passwords_unlock", "ac_passwords_list"] {
            gate.hold_services(&[method]);
            let mut reply = app.run_settings_call(SettingsCall::UnlockPasswords(profile.clone()));
            world.pump();
            let held = gate.held();
            assert_eq!(held.len(), 1);
            cx.update(|cx| locked(app, cx));
            gate.stop_holding();
            gate.release(held[0].id);
            app.poll_parked();
            world.pump();
            let result = reply.try_recv().unwrap().unwrap();
            if method == "ac_passwords_unlock" {
                assert!(result.is_err());
            } else {
                assert!(result.is_ok());
            }
            assert_eq!(
                app.settings_value_of(&SettingsQuery::PasswordsUnlocked(profile.clone())),
                Some(json!(false))
            );
            assert_eq!(
                app.cached_settings_value(&SettingsQuery::Passwords(profile.clone())),
                None
            );
        }
    }
}
