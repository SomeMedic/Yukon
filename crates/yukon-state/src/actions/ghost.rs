use super::*;

impl Tx<'_> {
    pub(super) fn opening_account(
        &self,
        tab: &Tab,
        source: NewTabSource,
        after: Option<&TabId>,
        address: Option<&str>,
    ) -> Result<Option<crate::tabs::TabAccount>, ActionError> {
        if source == NewTabSource::Ghost {
            return Ok(None);
        }
        let site = address
            .and_then(crate::engines::site_of)
            .ok_or(ActionError::Invalid("an account needs a web address"))?;
        let same_context = |t: &Tab| t.profile_id == tab.profile_id && t.window_id == tab.window_id;
        match source {
            NewTabSource::NewAccount => {
                let number = self
                    .s
                    .tabs
                    .values()
                    .filter(|t| same_context(t))
                    .filter_map(|t| t.live.account.as_ref().map(|a| a.number))
                    .max()
                    .unwrap_or(0)
                    .checked_add(1)
                    .ok_or(ActionError::Invalid("too many accounts"))?;
                Ok(Some(crate::tabs::TabAccount {
                    id: tab.id.clone(),
                    number,
                    site,
                }))
            }
            NewTabSource::JoinAccount => {
                let account = after
                    .and_then(|id| self.s.tabs.get(id))
                    .filter(|t| same_context(t) && t.is_ghost())
                    .and_then(|t| t.live.account.as_ref())
                    .filter(|a| a.site == site)
                    .ok_or(ActionError::Invalid("account unavailable for this site"))?;
                Ok(Some(account.clone()))
            }
            _ => Err(ActionError::Invalid("expected an isolated tab")),
        }
    }

    pub(super) fn group_candidates(&self, tabs: Vec<TabId>) -> Result<Vec<TabId>, ActionError> {
        let members = self.with_split_partners(tabs);
        if members
            .iter()
            .any(|id| self.s.tabs.get(id).is_some_and(|t| t.is_ghost()))
        {
            return Err(ActionError::Invalid("a ghost tab cannot join a group"));
        }
        Ok(members)
    }

    pub(super) fn require_split_tab(&self, id: &TabId) -> Result<Arc<Tab>, ActionError> {
        let tab = self.require_listed_tab(id)?;
        if tab.is_ghost() {
            return Err(ActionError::Invalid("ghost tabs cannot join a split"));
        }
        Ok(tab)
    }

    pub(super) fn edit_engine(
        &mut self,
        id: &TabId,
        edit: impl FnOnce(&mut Tab),
    ) -> Result<(), ActionError> {
        if self.s.tabs.get(id).is_some_and(|t| t.is_ghost()) {
            return Err(ActionError::Invalid("a ghost tab cannot change its engine"));
        }
        self.edit_tab(id, Topics::TABS, false, edit).map(|_| ())
    }
}
