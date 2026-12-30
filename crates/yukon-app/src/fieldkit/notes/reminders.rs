use super::*;

type Slot = Arc<Mutex<Option<Index>>>;

#[derive(Default)]
pub(in crate::fieldkit) struct State {
    owners: HashMap<ProfileId, (String, Slot)>,
    visits: HashMap<WindowId, Arc<Visit>>,
}

impl State {
    fn latest(&self, window: &WindowId, current: &Arc<Visit>) -> bool {
        self.visits
            .get(window)
            .is_some_and(|latest| Arc::ptr_eq(latest, current))
    }

    pub(super) fn slot(&mut self, profile: &ProfileId, key: &str) -> Slot {
        let entry = self.owners.entry(profile.clone()).or_default();
        if entry.0 != key {
            *entry = (key.to_owned(), Slot::default());
        }
        entry.1.clone()
    }
}

pub(in crate::fieldkit) fn clear(state: &mut State, remove: impl Fn(&ProfileId) -> bool) {
    state.visits.retain(|_, visit| !remove(&visit.profile));
    state.owners.retain(|profile, _| !remove(profile));
}

pub(super) struct Index {
    sites: HashSet<String>,
    pages: HashSet<String>,
}

impl Index {
    pub(super) fn new(book: &Book) -> Self {
        Self {
            sites: book
                .notes
                .iter()
                .filter(|n| n.page.is_none())
                .map(|n| n.site.clone())
                .collect(),
            pages: book.notes.iter().filter_map(|n| n.page.clone()).collect(),
        }
    }

    fn matches(&self, visit: &Visit, entered: bool) -> bool {
        self.pages.contains(&visit.page) || (entered && self.sites.contains(&visit.site))
    }
}

#[derive(Clone, PartialEq, Eq)]
struct Visit {
    profile: ProfileId,
    owner: String,
    site: String,
    page: String,
}

fn visit(browser: &BrowserState, window: &WindowId) -> Option<Visit> {
    let win = browser.windows.get(window)?;
    if win.kind != WindowKind::Main {
        return None;
    }
    let tab = browser.active_tab(window.as_str())?;
    let profile = &win.profile_id;
    let page = page_for(tab, window, profile)?;
    Some(Visit {
        profile: profile.clone(),
        owner: owner(browser, profile)?,
        site: page.site,
        page: page.page,
    })
}

pub(in crate::fieldkit) fn observe(app: &AppCoordinator) {
    if app.holds_windows() || app.config.data_dir.is_none() {
        return;
    }
    let browser = &app.shown_state();
    let mut notes = app.fieldkit.notes.lock();
    notes
        .visits
        .retain(|id, _| browser.windows.contains_key(id));
    for id in browser.window_order.iter() {
        let Some(current) = visit(browser, id) else {
            notes.visits.remove(id);
            continue;
        };
        let previous = notes.visits.get(id);
        if previous.map(Arc::as_ref) == Some(&current) {
            continue;
        }
        let entered = previous.is_none_or(|v| v.owner != current.owner || v.site != current.site);
        let current = Arc::new(current);
        notes.visits.insert(id.clone(), current.clone());
        let slot = notes.slot(&current.profile, &current.owner);
        if slot.try_lock().is_some_and(|cache| {
            cache
                .as_ref()
                .is_some_and(|index| !index.matches(&current, entered))
        }) {
            continue;
        }
        notify(app, id.clone(), current, entered, slot);
    }
}

fn notify(app: &AppCoordinator, window: WindowId, current: Arc<Visit>, entered: bool, slot: Slot) {
    let epoch = app.fieldkit.generation();
    let Some(root) = app.config.data_dir.clone() else {
        return;
    };
    let weak = app.weak();
    let Some(executor) = app.background_executor.get().cloned() else {
        return;
    };
    app.spawn_uncounted(async move {
        executor.timer(std::time::Duration::from_millis(250)).await;
        let Some(app) = weak.upgrade() else { return };
        let stale = || {
            app.fieldkit.generation() != epoch
                || !app.fieldkit.notes.lock().latest(&window, &current)
        };
        if stale() {
            return;
        }
        let target = current.clone();
        let found =
            crate::counted::prepare_in_background(Some(&executor), "note-index", move || {
                let mut index = slot.lock();
                if index.is_none() {
                    *index = Book::read(&root, target.owner.clone())
                        .ok()
                        .map(|book| Index::new(&book));
                }
                index
                    .as_ref()
                    .is_some_and(|index| index.matches(&target, entered))
            })
            .await;
        if found != Ok(true) || stale() {
            return;
        }
        let toast = yukon_ui::popovers::toast::toast(
            t("You have notes here. Open Site notes in Yukon tools."),
            ToastKind::Info,
            None,
            yukon_state::store::now_ms(),
        );
        app.dispatch_quietly_if(
            Action::PushToast {
                window: window.clone(),
                toast,
            },
            |state| visit(state, &window).as_ref() == Some(current.as_ref()),
        );
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn visit(site: &str, page: &str) -> Arc<Visit> {
        Arc::new(Visit {
            profile: ProfileId::default_profile(),
            owner: digest("owner"),
            site: site.into(),
            page: digest(&format!("{site}/{page}")),
        })
    }

    #[test]
    fn site_notes_only_announce_entry_and_page_notes_only_match_exact_pages() {
        let one = visit("https://parks.example.org", "one");
        let two = visit("https://parks.example.org", "two");
        let other = visit("https://maps.example.org", "one");
        for site in [false, true] {
            for exact in [false, true] {
                let index = Index {
                    sites: site.then(|| one.site.clone()).into_iter().collect(),
                    pages: exact.then(|| one.page.clone()).into_iter().collect(),
                };
                for entering in [false, true] {
                    assert_eq!(index.matches(&one, entering), exact || (site && entering));
                    assert_eq!(index.matches(&two, entering), site && entering);
                    assert!(!index.matches(&other, entering));
                }
            }
        }
    }

    #[test]
    fn revisiting_the_same_page_cancels_the_earlier_notification() {
        let mut state = State::default();
        let id = WindowId::new("one");
        let first = visit("https://parks.example.org", "a");
        let again = visit("https://parks.example.org", "a");
        for current in [&first, &visit("https://parks.example.org", "b"), &again] {
            state.visits.insert(id.clone(), current.clone());
            assert!(state.latest(&id, current));
            assert!(!state.latest(&WindowId::new("two"), current));
        }
        assert!(!state.latest(&id, &first));
        clear(&mut state, |_| true);
        assert!(!state.latest(&id, &again));
    }
}
