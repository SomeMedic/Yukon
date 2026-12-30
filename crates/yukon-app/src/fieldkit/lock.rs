use std::sync::{Arc, Weak};
use std::time::{Duration, Instant};

use futures::channel::oneshot;
use yukon_state::{BrowserState, ProfileId, TabId, Update, WindowId};
use yukon_ui::fieldkit::{LockScope, Panel, Request, Row};
use yukon_ui::i18n::t;

use self::records::Target;
use crate::coordinator::AppCoordinator;

mod records;
pub(super) use records::protect_tab_details;
#[cfg(test)]
mod tests;

#[derive(Default)]
pub(super) struct State {
    pending: Weak<Attempt>,
    invalidated: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Attempt {
    window: WindowId,
    created: i64,
    profile: ProfileId,
    active: Option<(TabId, u64)>,
    navigation: Option<u64>,
    target: Target,
    lock: bool,
}

impl Attempt {
    fn new(state: &BrowserState, window: &WindowId, scope: Option<LockScope>) -> Option<Self> {
        let owner = state.windows.get(window)?;
        let tab = state.active_tab(window.as_str());
        let target = match scope {
            Some(scope) => {
                if Target::visible(state, window).is_some() {
                    return None;
                }
                match scope {
                    LockScope::Tab => Target::tab(state, &tab?.id)?,
                    LockScope::Workspace => Target::workspace(state, &owner.profile_id)?,
                }
            }
            None => Target::visible(state, window)?,
        };
        Some(Self {
            window: window.clone(),
            created: owner.created_at,
            profile: owner.profile_id.clone(),
            active: tab.map(|tab| (tab.id.clone(), tab.profile_generation)),
            navigation: tab.map(|tab| tab.page.nav_seq),
            target,
            lock: scope.is_some(),
        })
    }

    fn current(&self, state: &BrowserState) -> bool {
        Self::new(state, &self.window, self.lock.then_some(self.target.scope)).as_ref()
            == Some(self)
    }

    fn reason(&self) -> &'static str {
        match (self.lock, self.target.scope) {
            (true, LockScope::Tab) => t("Lock this Yukon tab"),
            (true, LockScope::Workspace) => t("Lock this Yukon workspace"),
            (false, LockScope::Tab) => t("Unlock this Yukon tab"),
            (false, LockScope::Workspace) => t("Unlock this Yukon workspace"),
        }
    }
}

impl State {
    fn begin(&mut self, attempt: Attempt) -> Option<Arc<Attempt>> {
        if self.pending.upgrade().is_some() {
            return None;
        }
        let ticket = Arc::new(attempt);
        self.pending = Arc::downgrade(&ticket);
        self.invalidated = false;
        Some(ticket)
    }

    fn observe(&mut self, state: &BrowserState) {
        if let Some(ticket) = self.pending.upgrade() {
            self.invalidated |= !ticket.current(state);
        }
    }

    fn ready(&self, ticket: &Arc<Attempt>) -> bool {
        !self.invalidated && self.pending.ptr_eq(&Arc::downgrade(ticket))
    }

    fn end(&mut self, ticket: &Arc<Attempt>) {
        if self.pending.ptr_eq(&Arc::downgrade(ticket)) {
            self.pending = Weak::new();
        }
    }
}

pub(super) fn updated(app: &AppCoordinator, update: &Update) {
    app.fieldkit.lock.lock().observe(&update.state);
}

fn commit(app: &AppCoordinator, ticket: &Arc<Attempt>, authenticated: bool) -> bool {
    if !authenticated {
        return false;
    }
    let changed = app
        .store()
        .edit(|state| {
            if !app.fieldkit.lock.lock().ready(ticket) || !ticket.current(state) {
                return None;
            }
            let next = ticket.target.change(state, ticket.lock)?;
            Some((next, ()))
        })
        .is_some();
    if changed {
        app.fieldkit
            .epoch
            .fetch_add(1, std::sync::atomic::Ordering::AcqRel);
        app.store().flush_soon();
        if !ticket.lock {
            super::start_snooze(app);
        }
        app.note_menu_change();
        for window in app.shown_state().windows.keys() {
            app.touch(window.clone());
        }
        app.mark_dirty();
    }
    changed
}

async fn confirm(app: &AppCoordinator, ticket: Arc<Attempt>, current: impl Fn() -> bool) -> bool {
    if !current()
        || !app.fieldkit.lock.lock().ready(&ticket)
        || !ticket.current(&app.store().snapshot())
    {
        return false;
    }
    let reason = ticket.reason();
    let start = Instant::now();
    let granted = crate::counted::prepare_in_background(
        app.background_executor.get(),
        "private-lock",
        move || !cfg!(test) && yukon_sync::owner_check::confirm_fresh(reason),
    )
    .await
    .unwrap_or(false);
    finish(app, &ticket, current(), start.elapsed(), granted)
}

fn finish(
    app: &AppCoordinator,
    ticket: &Arc<Attempt>,
    current: bool,
    elapsed: Duration,
    granted: bool,
) -> bool {
    let ok = current && elapsed < Duration::from_secs(120) && commit(app, ticket, granted);
    app.fieldkit.lock.lock().end(ticket);
    ok
}

impl AppCoordinator {
    pub(crate) fn invalidate_private_auth(&self) {
        self.fieldkit.lock.lock().invalidated = true;
    }

    pub(crate) fn unlock_private(&self, window: &WindowId) -> oneshot::Receiver<bool> {
        let (sender, receiver) = oneshot::channel();
        let Some(ticket) = Attempt::new(&self.store().snapshot(), window, None)
            .and_then(|attempt| self.fieldkit.lock.lock().begin(attempt))
        else {
            let _ = sender.send(false);
            return receiver;
        };
        let weak = self.weak();
        self.spawn(async move {
            let Some(app) = weak.upgrade() else { return };
            let ok = confirm(&app, ticket, || !sender.is_canceled()).await;
            let _ = sender.send(ok);
        });
        receiver
    }

    #[cfg(test)]
    pub(crate) fn seed_private_lock(&self, window: &WindowId, scope: LockScope) -> bool {
        let Some(attempt) = Attempt::new(&self.store().snapshot(), window, Some(scope)) else {
            return false;
        };
        let Some(ticket) = self.fieldkit.lock.lock().begin(attempt) else {
            return false;
        };
        let ok = commit(self, &ticket, true);
        self.fieldkit.lock.lock().end(&ticket);
        ok
    }
}

fn choices(message: &'static str) -> Panel {
    let mut panel = Panel::new(message);
    panel.rows.push(
        Row::new(
            t("This tab"),
            t("Hide this page now and when you reopen Yukon."),
        )
        .button(t("Lock tab"), "tab"),
    );
    panel.rows.push(
        Row::new(
            t("This workspace"),
            t("Lock every window of this profile on this device."),
        )
        .button(t("Lock workspace"), "workspace"),
    );
    panel
}

pub(super) async fn run(
    app: &AppCoordinator,
    request: &Request,
    sender: &oneshot::Sender<Panel>,
) -> Panel {
    if !yukon_sync::owner_check::SUPPORTED {
        return Panel::new(t("System authentication is unavailable on this device."));
    }
    let scope = match request.action.as_str() {
        "tab" => LockScope::Tab,
        "workspace" => LockScope::Workspace,
        _ => {
            return choices(t(
                "Confirm your identity to lock and unlock. Locking hides content without encrypting it or stopping background activity.",
            ));
        }
    };
    let Some(ticket) = Attempt::new(&app.store().snapshot(), &request.origin.window, Some(scope))
        .and_then(|attempt| app.fieldkit.lock.lock().begin(attempt))
    else {
        return Panel::new(t("Reopen this tool from the compass."));
    };
    if confirm(app, ticket, || {
        !sender.is_canceled() && app.accepts_tool(request)
    })
    .await
    {
        Panel {
            dismiss: true,
            ..Panel::default()
        }
    } else {
        choices(t(
            "Could not lock this item. Check system authentication and try again.",
        ))
    }
}
