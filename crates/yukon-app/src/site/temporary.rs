use serde_json::Value;
use yukon_engine::{EngineTabId, PermissionRequest, PermissionResult, Services};
use yukon_state::{BrowserState, ProfileId, TabId, Topics, Update, WindowId};
use yukon_ui::site::model::site_origin;

use crate::coordinator::AppCoordinator;
use crate::prompts::PromptEntry;

#[cfg(test)]
mod tests;

#[derive(Clone, Debug, PartialEq, Eq)]
enum Recipient {
    Chromium(EngineTabId, String),
    Webkit(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Owner {
    tab: TabId,
    profile: ProfileId,
    generation: u64,
    epoch: u64,
    origin: String,
    recipient: Recipient,
}

pub(crate) struct StaleChoice;

pub(crate) struct Choice {
    owner: Owner,
    kinds: Vec<&'static str>,
}

#[derive(Clone, Debug)]
pub(crate) struct Grant {
    pub id: u64,
    pub kind: &'static str,
    retiring: bool,
    owner: Owner,
}

#[derive(Default)]
pub(super) struct Grants {
    next: u64,
    items: Vec<Grant>,
}

pub(crate) enum Revocation {
    Changed,
    Shared,
    Unconfirmed,
    Unchanged,
}

fn kind(name: &str) -> Option<&'static str> {
    match name {
        "camera" => Some("camera"),
        "microphone" => Some("microphone"),
        "location" | "geolocation" => Some("location"),
        _ => None,
    }
}

fn kinds(permissions: &[String]) -> Option<Vec<&'static str>> {
    if permissions.is_empty() || permissions.len() > 3 {
        return None;
    }
    permissions.iter().map(|name| kind(name)).collect()
}

fn rule<'a>(value: &'a Value, kind: &str) -> Option<(&'a str, bool)> {
    let entry = value.get("settings").unwrap_or(value).get(kind)?;
    let value = entry.get("value")?.as_str()?;
    let default = entry.get("isDefault")?.as_bool()?;
    matches!(value, "allow" | "block" | "ask" | "default").then_some((value, default))
}

fn can_reset(value: &Value, kind: &str) -> bool {
    rule(value, kind) == Some(("allow", true))
}

fn on_site(tab: &yukon_state::tabs::Tab, origin: &str) -> bool {
    !tab.shows_new_tab()
        && site_origin(&tab.url).as_deref() == Some(origin)
        && tab
            .live
            .navigation
            .as_deref()
            .is_none_or(|target| site_origin(target).as_deref() == Some(origin))
}

impl Owner {
    fn current(&self, state: &BrowserState) -> bool {
        state.tab(self.tab.as_str()).is_some_and(|tab| {
            tab.profile_id == self.profile
                && tab.profile_generation == self.generation
                && on_site(tab, &self.origin)
                && match (
                    &self.recipient,
                    yukon_state::engines::tab_engine(state, self.tab.as_str()),
                ) {
                    (Recipient::Webkit(store), yukon_state::model::PageEngine::Webkit) => {
                        *store == state.engine_profile(&self.profile)
                    }
                    (Recipient::Chromium(_, _), yukon_state::model::PageEngine::Chromium) => {
                        !tab.is_incognito() && tab.container_id.is_none()
                    }
                    _ => false,
                }
        })
    }

    fn same_store(&self, other: &Self) -> bool {
        self.origin == other.origin
            && match (&self.recipient, &other.recipient) {
                (Recipient::Chromium(_, a), Recipient::Chromium(_, b)) => a == b,
                _ => self == other,
            }
    }
}

impl Grant {
    pub(crate) fn origin(&self) -> &str {
        &self.owner.origin
    }

    fn shown(&self, state: &BrowserState, window: &WindowId, profile: &ProfileId) -> bool {
        !self.retiring
            && &self.owner.profile == profile
            && !profile.is_incognito()
            && self.owner.current(state)
            && state
                .tab(self.owner.tab.as_str())
                .is_some_and(|tab| !tab.is_incognito() && &tab.window_id == window)
    }
}

impl Grants {
    fn record(&mut self, choice: Choice) {
        for kind in choice.kinds {
            self.items
                .retain(|grant| grant.owner != choice.owner || grant.kind != kind);
            self.next = self.next.wrapping_add(1);
            self.items.push(Grant {
                id: self.next,
                kind,
                retiring: false,
                owner: choice.owner.clone(),
            });
        }
    }

    fn another_owner(&self, grant: &Grant) -> bool {
        self.items.iter().any(|other| {
            !other.retiring
                && other.id != grant.id
                && other.kind == grant.kind
                && other.owner.same_store(&grant.owner)
        })
    }

    fn forget(&mut self, id: u64) {
        self.items.retain(|grant| grant.id != id);
    }

    fn covers(&self, owner: &Owner, kinds: &[&str]) -> bool {
        !kinds.is_empty()
            && kinds.iter().all(|kind| {
                self.items
                    .iter()
                    .any(|grant| !grant.retiring && &grant.owner == owner && grant.kind == *kind)
            })
    }

    fn expire(&mut self, state: &BrowserState, deleted: &[ProfileId]) -> Vec<Grant> {
        let mut expired = Vec::new();
        for grant in &mut self.items {
            if !grant.retiring
                && (!grant.owner.current(state) || deleted.contains(&grant.owner.profile))
            {
                grant.retiring = true;
                expired.push(grant.clone());
            }
        }
        expired
    }

    fn contains(&self, grant: &Grant) -> bool {
        self.items
            .iter()
            .any(|entry| entry.id == grant.id && entry.retiring == grant.retiring)
    }
}

impl AppCoordinator {
    fn tab_permission_owner(&self, tab: &TabId, origin: &str, webkit: bool) -> Option<Owner> {
        let state = self.store().snapshot();
        let listed = state.tab(tab.as_str())?;
        let origin = site_origin(origin)?;
        let profile = listed.profile_id.clone();
        let recipient = if webkit {
            let (store, _) = self.webkit_page_profile(tab)?;
            Recipient::Webkit(store)
        } else {
            Recipient::Chromium(self.engine_tab(tab)?, self.service_profile_dir(&profile)?)
        };
        let owner = Owner {
            tab: tab.clone(),
            epoch: self.bridge.lock().profile_generation(&profile),
            profile,
            generation: listed.profile_generation,
            origin,
            recipient,
        };
        owner.current(&state).then_some(owner)
    }

    pub(crate) fn temporary_choice(
        &self,
        id: &str,
        answer: PermissionResult,
        remember: bool,
    ) -> Result<Option<Choice>, StaleChoice> {
        if answer != PermissionResult::Accept {
            return Ok(None);
        }
        let (tab, origin, kinds) = {
            let bridge = self.bridge.lock();
            let Some((tab, _)) = bridge.prompts.request(id) else {
                return Ok(None);
            };
            let Some((origin, permissions)) =
                bridge
                    .prompts
                    .entries(&tab)
                    .iter()
                    .find_map(|entry| match entry {
                        PromptEntry::Permission {
                            request_id,
                            origin,
                            permissions,
                            ..
                        } if request_id == id => Some((origin.clone(), permissions)),
                        _ => None,
                    })
            else {
                return Ok(None);
            };
            let Some(kinds) = kinds(permissions) else {
                return Ok(None);
            };
            (tab, origin, kinds)
        };
        let webkit = id.starts_with(crate::webkit::permissions::REQUEST_PREFIX);
        let state = self.store().snapshot();
        let listed = state.tab(tab.as_str()).ok_or(StaleChoice)?;
        let requested = site_origin(&origin).ok_or(StaleChoice)?;
        if !on_site(listed, &requested) {
            return Err(StaleChoice);
        }
        if remember || (!webkit && (listed.is_incognito() || listed.container_id.is_some())) {
            return Ok(None);
        }
        let owner = self
            .tab_permission_owner(&tab, &origin, webkit)
            .ok_or(StaleChoice)?;
        if let Recipient::Webkit(store) = &owner.recipient
            && !crate::webkit::permissions::pending_for(id, &tab, store, &origin)
        {
            return Err(StaleChoice);
        }
        Ok(Some(Choice { owner, kinds }))
    }

    pub(crate) fn accepted_for_webkit_tab(&self, tab: &TabId, request: &PermissionRequest) -> bool {
        let Some(kinds) = kinds(&request.permissions) else {
            return false;
        };
        let Some(owner) = self.tab_permission_owner(tab, &request.origin, true) else {
            return false;
        };
        let Recipient::Webkit(store) = &owner.recipient else {
            return false;
        };
        crate::webkit::permissions::pending_for(&request.id, tab, store, &request.origin)
            && self.bridge.lock().site.temporary.covers(&owner, &kinds)
    }

    pub(crate) fn forget_webkit_permission(
        &self,
        store: &str,
        origin: &str,
        changed: Option<&str>,
    ) {
        self.bridge.lock().site.temporary.items.retain(|grant| {
            !(grant.owner.origin == origin
                && changed.is_none_or(|name| name == grant.kind)
                && matches!(&grant.owner.recipient, Recipient::Webkit(id) if id == store))
        });
    }

    pub(super) fn forget_site_permission(&self, dir: &str, origin: &str, changed: Option<&str>) {
        let state = self.store().snapshot();
        let mut bridge = self.bridge.lock();
        let stores: Vec<_> = bridge
            .profile_paths
            .iter()
            .filter(|(_, path)| path.as_str() == dir)
            .map(|(id, _)| state.engine_profile(id))
            .collect();
        bridge.site.temporary.items.retain(|grant| {
            !(grant.owner.origin == origin
                && changed.is_none_or(|name| name == grant.kind)
                && match &grant.owner.recipient {
                    Recipient::Chromium(_, path) => path == dir,
                    Recipient::Webkit(store) => stores.contains(store),
                })
        });
    }

    pub(crate) fn record_tab_permission(&self, choice: Choice) {
        self.bridge.lock().site.temporary.record(choice);
    }

    pub(crate) fn expire_tab_permissions(&self, update: &Update) {
        if !update.changes.topics.intersects(
            Topics::TABS
                | Topics::WINDOWS
                | Topics::PROFILES
                | Topics::LIVE
                | Topics::HISTORY
                | Topics::CLOSED
                | Topics::SETTINGS,
        ) {
            return;
        }
        let expired = self
            .bridge
            .lock()
            .site
            .temporary
            .expire(&update.state, &update.changes.history_deleted_profiles);
        if expired.is_empty() {
            return;
        }
        self.post(move |app| {
            for grant in expired {
                let weak = app.weak();
                app.spawn(async move {
                    if let Some(app) = weak.upgrade() {
                        app.end_permission(&grant).await;
                        app.bridge.lock().site.temporary.forget(grant.id);
                    }
                });
            }
        });
    }

    pub(crate) fn tab_permissions(&self, window: &WindowId, profile: &ProfileId) -> Vec<Grant> {
        let state = self.shown_state();
        let bridge = self.bridge.lock();
        let epoch = bridge.profile_generation(profile);
        bridge
            .site
            .temporary
            .items
            .iter()
            .filter(|grant| grant.owner.epoch == epoch && grant.shown(&state, window, profile))
            .cloned()
            .collect()
    }

    fn ready_to_end(&self, grant: &Grant) -> Result<(), Revocation> {
        let mut bridge = self.bridge.lock();
        if bridge.profile_generation(&grant.owner.profile) != grant.owner.epoch {
            bridge.site.temporary.forget(grant.id);
            return Err(Revocation::Unchanged);
        }
        let leases = &mut bridge.site.temporary;
        if !leases.contains(grant) {
            return Err(Revocation::Unchanged);
        }
        if leases.another_owner(grant) {
            leases.forget(grant.id);
            return Err(Revocation::Shared);
        }
        Ok(())
    }

    pub(crate) async fn end_permission(&self, grant: &Grant) -> Revocation {
        let owner = &grant.owner;
        if let Err(status) = self.ready_to_end(grant) {
            return status;
        }
        let outcome = match &owner.recipient {
            Recipient::Webkit(store) => {
                if self.webkit_page_profile(&owner.tab).as_ref()
                    == Some(&(store.clone(), owner.origin.clone()))
                {
                    crate::webkit::page::stop_capture(&owner.tab, grant.kind);
                }
                Revocation::Changed
            }
            Recipient::Chromium(_, dir) => {
                if self.service_profile_dir(&owner.profile).as_ref() != Some(dir) {
                    return Revocation::Unconfirmed;
                }
                let Some(engine) = self.engine() else {
                    return Revocation::Unconfirmed;
                };
                let services = Services::new(engine.as_ref(), dir);
                let sites = services.sites();
                let Ok(current) = sites.settings(&owner.origin).await else {
                    return Revocation::Unconfirmed;
                };
                if let Err(status) = self.ready_to_end(grant) {
                    return status;
                }
                if can_reset(&current, grant.kind) {
                    if self
                        .write_site_setting(services, &owner.origin, Some((grant.kind, "default")))
                        .await
                        .is_err()
                    {
                        return Revocation::Unconfirmed;
                    }
                    match sites.settings(&owner.origin).await {
                        Ok(checked)
                            if rule(&checked, grant.kind)
                                .is_some_and(|(value, _)| value != "allow") =>
                        {
                            Revocation::Changed
                        }
                        _ => return Revocation::Unconfirmed,
                    }
                } else if rule(&current, grant.kind).is_some() {
                    Revocation::Unchanged
                } else {
                    return Revocation::Unconfirmed;
                }
            }
        };
        self.bridge.lock().site.temporary.forget(grant.id);
        outcome
    }
}
