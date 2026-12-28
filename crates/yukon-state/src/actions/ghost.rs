use super::*;

impl Tx<'_> {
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
