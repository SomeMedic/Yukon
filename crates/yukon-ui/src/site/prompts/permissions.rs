use super::{
    Chrome, Msg, PermissionAsk, PermissionResult, Rc, Showing, SiteMsg, SiteUi, SymbolWeight,
    check_row, model, permission_key, sym_weight,
};
use crate::i18n::t;
use crate::primitives::sheets::access::{AccessPrompt, LEADING};
use crate::primitives::tokens::space;
use crate::scale::px;
use gpui::{AnyElement, InteractiveElement, IntoElement, ParentElement, Styled, div};

fn temporary(ask: &PermissionAsk) -> bool {
    !ask.permissions.is_empty()
        && ask.permissions.iter().all(|kind| {
            matches!(
                kind.as_str(),
                "camera" | "microphone" | "location" | "geolocation"
            )
        })
}

fn remember(ask: &PermissionAsk, choice: Option<&PermissionAsk>, result: PermissionResult) -> bool {
    result != PermissionResult::Dismiss && (!temporary(ask) || choice == Some(ask))
}

pub(super) fn access_prompt(
    c: &Chrome,
    ui: &SiteUi,
    ask: &PermissionAsk,
    showing: Showing,
) -> AnyElement {
    let p = c.p;
    let key = permission_key(ask);
    let resolve = |result| {
        Msg::Site(SiteMsg::Guarded {
            key: key.clone(),
            then: vec![Msg::Permission {
                request: ask.id.clone(),
                result,
                remember: remember(ask, ui.permission_remember.as_ref(), result),
            }],
        })
    };
    let copy = model::describe_permission(ask);
    let location = matches!(
        ask.permissions.as_slice(),
        [kind] if matches!(kind.as_str(), "location" | "geolocation")
    );
    let glyph = if location {
        "location.fill"
    } else {
        copy.icons.first().copied().unwrap_or("questionmark.circle")
    };
    let badge = div()
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .size(px(LEADING))
        .rounded_full()
        .bg(p.row_selected)
        .child(sym_weight(
            c,
            glyph,
            23.,
            LEADING,
            SymbolWeight::Medium,
            p.accent,
        ));
    let detail = temporary(ask).then(|| {
        let request = ask.clone();
        let emit = c.emit.clone();
        let on = ui.permission_remember.as_ref() == Some(ask);
        div()
            .pt(px(space::S))
            .child(check_row(
                c,
                "permission-remember",
                on,
                t("Remember this choice for this site"),
                Rc::new(move |on, window, cx| {
                    emit.send(
                        Msg::Site(SiteMsg::PermissionRemember {
                            request: request.clone(),
                            on,
                        }),
                        window,
                        cx,
                    );
                }),
            ))
            .into_any_element()
    });
    let title = if location {
        t("Share location?").to_owned()
    } else {
        copy.question
    };
    let once = temporary(ask) && ui.permission_remember.as_ref() != Some(ask);
    let description = if once
        && c.active
            .is_none_or(|tab| tab.is_incognito() || tab.container_id.is_some())
    {
        t("The browser engine manages temporary access. Other tabs on this site may share it.")
    } else if once {
        t(
            "On leaving the site or closing this tab, Yukon requests revocation. Chromium may share access with other tabs on this site.",
        )
    } else if location {
        t("This site is asking for your current location.")
    } else {
        t("Click the lock to change this any time")
    };
    let prompt = AccessPrompt {
        id: "permission-prompt",
        close_id: "permission-prompt-close",
        glyph: badge.into_any_element(),
        source: model::security_display_origin(&ask.origin).into(),
        question: title.into(),
        description: description.into(),
        detail,
        decline: ("prompt-block", "Deny", resolve(PermissionResult::Deny)),
        accept: (
            "prompt-allow",
            if once { "Allow temporarily" } else { "Allow" },
            resolve(PermissionResult::Accept),
        ),
        dismiss: resolve(PermissionResult::Dismiss),
    };
    div()
        .debug_selector(|| "site-permission-prompt".into())
        .absolute()
        .size_full()
        .child(prompt.dialog(c, c.layout.width).showing(showing))
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[gpui::test]
    fn location_uses_the_selected_scope_only_after_an_explicit_answer(
        cx: &mut gpui::TestAppContext,
    ) {
        use crate::mock::HostCall;
        use crate::tests::support::Browser;
        use yukon_state::settings::SettingsPatch;
        for (theme, sticky, result, button) in [
            ("lagoon", false, PermissionResult::Accept, "prompt-allow"),
            ("carbon", true, PermissionResult::Deny, "prompt-block"),
            (
                "canoe",
                true,
                PermissionResult::Dismiss,
                "permission-prompt-close",
            ),
        ] {
            let browser = Browser::open_themed(cx);
            browser.patch(cx, SettingsPatch::new().set("browserTheme", theme));
            let tab = browser.new_tab(cx, "https://maps.example/");
            browser.host.set_site_page(
                tab,
                Some(model::SitePage {
                    permission: Some(PermissionAsk {
                        id: "location-test".into(),
                        origin: "https://maps.example".into(),
                        permissions: vec!["location".into()],
                    }),
                    ..Default::default()
                }),
            );
            browser.redraw(cx);
            assert!(browser.bounds(cx, "permission-remember").is_some());
            if sticky {
                browser.click(cx, "permission-remember");
            }
            assert!(
                !browser
                    .host
                    .calls()
                    .iter()
                    .any(|call| matches!(call, HostCall::Permission { .. }))
            );
            browser.click(cx, button);
            let answers: Vec<_> = browser
                .host
                .calls()
                .into_iter()
                .filter_map(|call| match call {
                    HostCall::Permission {
                        request,
                        result,
                        remember,
                    } => Some((request, result, remember)),
                    _ => None,
                })
                .collect();
            assert_eq!(
                answers,
                vec![(
                    "location-test".to_string(),
                    result,
                    sticky && result != PermissionResult::Dismiss
                )],
                "{theme}"
            );
        }
    }

    #[test]
    fn one_time_choices_stay_with_the_original_request_and_dismiss_never_persists() {
        for permissions in [
            vec!["location"],
            vec!["geolocation"],
            vec!["camera"],
            vec!["microphone"],
            vec!["microphone", "camera"],
            vec!["notifications"],
            vec!["camera", "notifications"],
            vec![],
        ] {
            let ask = PermissionAsk {
                id: "a".into(),
                origin: "https://example.org".into(),
                permissions: permissions.iter().map(|p| p.to_string()).collect(),
            };
            let other = PermissionAsk {
                id: "b".into(),
                ..ask.clone()
            };
            let changed = PermissionAsk {
                origin: "https://other.example".into(),
                ..ask.clone()
            };
            let persistent = permissions.is_empty() || permissions.contains(&"notifications");
            for result in [PermissionResult::Accept, PermissionResult::Deny] {
                assert_eq!(remember(&ask, None, result), persistent);
                assert_eq!(remember(&ask, Some(&other), result), persistent);
                assert_eq!(remember(&ask, Some(&changed), result), persistent);
                assert!(remember(&ask, Some(&ask), result));
            }
            assert!(!remember(&ask, Some(&ask), PermissionResult::Dismiss));
            assert!(!remember(&ask, None, PermissionResult::Dismiss));
        }
    }
}
