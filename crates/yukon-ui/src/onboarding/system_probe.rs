use gpui::{AppContext, Context};

use super::OnboardingWindowView;
use crate::host::{OnboardingSystem, OnboardingSystemChoice};

impl OnboardingWindowView {
    pub(crate) fn system(&self) -> OnboardingSystem {
        self.probed_system.unwrap_or_default()
    }

    pub(crate) fn apply_system(&mut self) -> Vec<String> {
        let extras = &self.flow.extras;
        let set_default = extras.set_default.unwrap_or(false);
        let trial = !self.flow.redo && extras.trial.unwrap_or(false);
        let dock = extras.dock.unwrap_or(false);
        let system = self.system();
        let wants_default = !system.is_default && (set_default || trial);
        let choice = OnboardingSystemChoice {
            set_default: wants_default,
            trial: wants_default && !set_default,
            login: extras.login,
            dock: dock
                && self
                    .probed_system
                    .is_none_or(|probed| probed.dock_available && !probed.in_dock),
        };
        if choice.set_default || choice.dock || choice.login.is_some() {
            self.host.apply_onboarding_system(choice);
        }
        if !wants_default {
            Vec::new()
        } else if set_default {
            vec!["Yukon is your default browser".to_owned()]
        } else {
            vec!["A week as your default browser".to_owned()]
        }
    }

    pub(super) fn probe_system(&self, cx: &mut Context<Self>) {
        let host = self.host.clone();
        cx.spawn(async move |view, cx| {
            let system = cx
                .background_spawn(async move { host.onboarding_system() })
                .await;
            view.update(cx, |view, cx| {
                view.probed_system = Some(system);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
}
