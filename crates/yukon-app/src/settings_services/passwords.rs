use std::time::{Duration, Instant};

use yukon_state::ProfileId;
use yukon_ui::host_data::HostTopics;
use yukon_ui::settings::data::{CallReply, SettingsCall, SettingsQuery};

use super::{SettingsServices, refused};
use crate::coordinator::{AppCoordinator, Bridge};

const UNLOCK_FOR: Duration = Duration::from_secs(5 * 60);

impl SettingsServices {
    fn grant(&self, profile: &ProfileId, now: Instant) -> Option<Instant> {
        self.unlocked
            .get(profile)
            .copied()
            .filter(|at| now.saturating_duration_since(*at) < UNLOCK_FOR)
    }

    pub fn unlocked(&self, profile: &ProfileId, now: Instant) -> bool {
        self.grant(profile, now).is_some()
    }

    pub(super) fn can_read(&self, query: &SettingsQuery) -> bool {
        match query {
            SettingsQuery::Passwords(profile) | SettingsQuery::NeverSaved(profile) => {
                self.unlocked(profile, Instant::now())
            }
            _ => true,
        }
    }

    fn lock_passwords(&mut self, profile: &ProfileId) {
        self.unlocked.remove(profile);
        self.forget(&[
            SettingsQuery::Passwords(profile.clone()),
            SettingsQuery::NeverSaved(profile.clone()),
        ]);
    }

    fn screen_locked(&mut self) {
        self.screen_epoch = self.screen_epoch.wrapping_add(1);
        self.unlocked.clear();
        let keep = |query: &SettingsQuery| {
            !matches!(
                query,
                SettingsQuery::Passwords(_) | SettingsQuery::NeverSaved(_)
            )
        };
        self.asked.retain(keep);
        self.values.entries.retain(|query, _| keep(query));
    }
}

#[derive(Clone, Copy)]
pub(crate) struct PasswordRequest {
    screen_epoch: u64,
    profile_generation: u64,
    granted: Option<Instant>,
}

impl PasswordRequest {
    fn new(bridge: &Bridge, profile: &ProfileId, granted: Option<Instant>) -> Self {
        Self {
            screen_epoch: bridge.settings_services.screen_epoch,
            profile_generation: bridge.profile_generation(profile),
            granted,
        }
    }

    pub(super) fn current(&self, bridge: &Bridge, profile: &ProfileId) -> bool {
        let services = &bridge.settings_services;
        self.screen_epoch == services.screen_epoch
            && self.profile_generation == bridge.profile_generation(profile)
            && self
                .granted
                .is_none_or(|at| services.grant(profile, Instant::now()) == Some(at))
    }
}

impl AppCoordinator {
    pub(crate) fn lock_passwords_for_screen(&self) {
        self.bridge.lock().settings_services.screen_locked();
        self.signal.emit(HostTopics::SYNC);
    }

    pub(crate) fn password_request(
        &self,
        call: &SettingsCall,
    ) -> Result<Option<PasswordRequest>, CallReply> {
        let profile = match call {
            SettingsCall::UnlockPasswords(profile)
            | SettingsCall::RevealPassword { profile, .. }
            | SettingsCall::UpdatePassword { profile, .. }
            | SettingsCall::RemovePassword { profile, .. }
            | SettingsCall::AllowSaving { profile, .. } => profile,
            _ => return Ok(None),
        };
        let bridge = self.bridge.lock();
        if matches!(call, SettingsCall::UnlockPasswords(_)) {
            return Ok(Some(PasswordRequest::new(&bridge, profile, None)));
        }
        let grant = bridge
            .settings_services
            .grant(profile, Instant::now())
            .ok_or_else(|| refused("Not authenticated"))?;
        Ok(Some(PasswordRequest::new(&bridge, profile, Some(grant))))
    }

    pub(super) fn password_query(
        &self,
        query: &SettingsQuery,
    ) -> Result<Option<PasswordRequest>, ()> {
        let (SettingsQuery::Passwords(profile) | SettingsQuery::NeverSaved(profile)) = query else {
            return Ok(None);
        };
        let mut bridge = self.bridge.lock();
        let Some(grant) = bridge.settings_services.grant(profile, Instant::now()) else {
            bridge.settings_services.asked.remove(query);
            return Err(());
        };
        Ok(Some(PasswordRequest::new(&bridge, profile, Some(grant))))
    }

    pub(super) fn relock_later(&self, profile: ProfileId) {
        let me = self.weak();
        let wait = crate::content_blocker::delay(UNLOCK_FOR);
        self.spawn(async move {
            let _ = wait.await;
            if let Some(me) = me.upgrade() {
                let now = Instant::now();
                let locked = {
                    let mut bridge = me.bridge.lock();
                    let services = &mut bridge.settings_services;
                    let expired = !services.unlocked(&profile, now);
                    if expired {
                        services.lock_passwords(&profile);
                    }
                    expired
                };
                if locked {
                    me.signal.emit(HostTopics::SYNC);
                }
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn unlocking_lasts_five_minutes() {
        let mut services = SettingsServices::default();
        let profile = ProfileId::from("p".to_owned());
        let at = Instant::now();
        services.unlocked.insert(profile.clone(), at);
        assert!(services.unlocked(&profile, at + Duration::from_secs(60)));
        assert!(!services.unlocked(&profile, at + UNLOCK_FOR));
    }

    #[test]
    fn locking_clears_every_profile_without_evicting_unrelated_settings() {
        let profiles = [
            ProfileId::from("a".to_owned()),
            ProfileId::from("b".to_owned()),
        ];
        let now = Instant::now();
        for sequence in 0..5u32.pow(5) {
            let mut steps = sequence;
            let mut services = SettingsServices::default();
            let mut open = [false; 2];
            let public = SettingsQuery::SavedInstallId;
            services.values.insert(public.clone(), json!(1));
            services.asked.insert(public.clone());
            for _ in 0..5 {
                let event = steps % 5;
                steps /= 5;
                let index = (event % 2) as usize;
                let profile = &profiles[index];
                match event {
                    0 | 1 => {
                        services.unlocked.insert(profile.clone(), now);
                        open[index] = true;
                        for query in [
                            SettingsQuery::Passwords(profile.clone()),
                            SettingsQuery::NeverSaved(profile.clone()),
                        ] {
                            services.values.insert(query.clone(), json!([]));
                            services.asked.insert(query);
                        }
                    }
                    2 | 3 => {
                        services.lock_passwords(profile);
                        open[index] = false;
                    }
                    _ => {
                        services.screen_locked();
                        open.fill(false);
                    }
                }
                for (profile, expected) in profiles.iter().zip(open) {
                    assert_eq!(services.unlocked(profile, now), expected);
                    for query in [
                        SettingsQuery::Passwords(profile.clone()),
                        SettingsQuery::NeverSaved(profile.clone()),
                    ] {
                        assert_eq!(services.values.contains_key(&query), expected);
                        assert_eq!(services.asked.contains(&query), expected);
                    }
                }
                assert!(services.values.contains_key(&public));
                assert!(services.asked.contains(&public));
            }
        }
    }
}
