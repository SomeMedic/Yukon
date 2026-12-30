use super::{Panel, Row, Tool};
use crate::coordinator::AppCoordinator;
use crate::site::temporary::Revocation;
use yukon_state::{ProfileId, WindowId};
use yukon_ui::i18n::t;
use yukon_ui::site::model::security_display_origin;

pub(super) async fn run(
    app: &AppCoordinator,
    window: &WindowId,
    profile: &ProfileId,
    _: Tool,
    action: &str,
    _: &str,
) -> Panel {
    let notice = if let Some(key) = action.strip_prefix("revoke:") {
        let current = app.tab_permissions(window, profile);
        let selected = current.iter().find(|grant| grant.id.to_string() == key);
        Some(match selected {
            Some(grant) => match app.end_permission(grant).await {
                Revocation::Changed => {
                    t("Temporary permission revoked. Reload the page to stop any ongoing activity.")
                }
                Revocation::Shared => t("Another tab still has temporary access to this site."),
                Revocation::Unconfirmed => t(
                    "Could not confirm revocation. Check the site permissions or close all tabs for this site.",
                ),
                Revocation::Unchanged => {
                    t("The permission has changed. Saved settings were left intact.")
                }
            },
            None => t("This permission is no longer listed."),
        })
    } else {
        None
    };
    let grants = app.tab_permissions(window, profile);
    let mut panel = Panel::new(notice.unwrap_or_else(|| if grants.is_empty() {
        t("No temporary permissions in this window. To grant one, allow access without remembering the choice.")
    } else {
        t("Temporary access in this window. In Chromium, other tabs on the same site may share access.")
    }));
    for grant in grants {
        let name = match grant.kind {
            "camera" => t("Camera"),
            "microphone" => t("Microphone"),
            "location" => t("Location"),
            _ => continue,
        };
        let detail = format!("{name} · {}", t("Revoke on exit"));
        panel.rows.push(
            Row::new(security_display_origin(grant.origin()), detail)
                .button(t("Revoke"), format!("revoke:{}", grant.id)),
        );
    }
    panel
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tab_lifecycle::tests::World;
    use futures::executor::block_on;
    use yukon_engine::{PermissionRequest, PermissionResult};

    #[test]
    fn only_a_current_row_for_this_window_and_profile_can_revoke() {
        let _scope = crate::control_scope::ControlScope::isolated();
        let world = World::new(1);
        let state = world.app.shown_state();
        let tab = state.tab(world.front.as_str()).unwrap();
        let grant = || {
            world.app.bridge.lock().prompts.permission(
                &world.front,
                &PermissionRequest {
                    id: "ask".into(),
                    origin: "https://front.example".into(),
                    permissions: vec!["camera".into()],
                    extra: Default::default(),
                },
            );
            let consent = world
                .app
                .temporary_choice("ask", PermissionResult::Accept, false)
                .ok()
                .flatten()
                .unwrap();
            world.app.record_tab_permission(consent);
        };
        let open = |window: &WindowId, profile: &ProfileId, action: &str| {
            block_on(run(
                &world.app,
                window,
                profile,
                Tool::Permissions,
                action,
                "",
            ))
        };
        let here = |action: &str| open(&tab.window_id, &tab.profile_id, action);
        assert!(here("").rows.is_empty());
        grant();
        let old = here("");
        assert_eq!(old.rows[0].title, "front.example");
        let action = &old.rows[0].buttons[0].action;
        assert!(
            open(&WindowId::new("other"), &tab.profile_id, action)
                .rows
                .is_empty()
        );
        assert!(
            open(&tab.window_id, &ProfileId::new("other"), action)
                .rows
                .is_empty()
        );
        assert_eq!(here("").rows.len(), 1);
        grant();
        let stale = here(action);
        assert_eq!(stale.rows.len(), 1);
        assert_ne!(&stale.rows[0].buttons[0].action, action);
    }
}
