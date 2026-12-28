use yukon_state::model::Frame;
use yukon_state::saved_layout::SavedLayout;
use yukon_state::{BrowserState, ProfileId};
use yukon_ui::i18n::t;

pub(super) struct Moment {
    pub serial: u64,
    pub at: i64,
    pub profile: ProfileId,
    pub focused: Option<usize>,
    pub windows: Vec<(Option<Frame>, SavedLayout)>,
}

impl Moment {
    pub fn tab_count(&self) -> usize {
        self.windows
            .iter()
            .map(|(_, layout)| layout.tabs.len())
            .sum()
    }

    pub fn weight(&self) -> usize {
        self.windows
            .iter()
            .map(|(_, layout)| {
                layout
                    .tabs
                    .iter()
                    .map(|tab| tab.url.len() + 512)
                    .sum::<usize>()
                    + layout
                        .groups
                        .iter()
                        .map(|group| group.name.len() + 128)
                        .sum::<usize>()
            })
            .sum()
    }

    pub fn available(&self, browser: &BrowserState, profile: &ProfileId) -> bool {
        if &self.profile != profile || profile.is_incognito() {
            return false;
        }
        let (Some(owner), Some(history)) =
            (browser.profiles.get(profile), browser.history_of(profile))
        else {
            return false;
        };
        self.windows.iter().all(|(_, layout)| {
            layout.tabs.iter().all(|tab| {
                history.get(&tab.url).is_some()
                    && tab
                        .container
                        .as_ref()
                        .is_none_or(|id| owner.container(id).is_some())
            })
        })
    }

    pub fn label(&self, previous: Option<&Self>) -> &'static str {
        let Some(before) = previous else {
            return t("Session snapshot");
        };
        if self.windows.len() > before.windows.len() {
            t("Window opened")
        } else if self.windows.len() < before.windows.len() {
            t("Window closed")
        } else if self.focused != before.focused {
            t("Window switched")
        } else if self.tab_count() > before.tab_count() {
            t("Tab opened")
        } else if self.tab_count() < before.tab_count() {
            t("Tab closed")
        } else if self
            .windows
            .iter()
            .zip(&before.windows)
            .any(|((_, a), (_, b))| {
                a.tabs
                    .iter()
                    .zip(&b.tabs)
                    .any(|(x, y)| x.id == y.id && x.url != y.url)
            })
        {
            t("Page changed")
        } else if self
            .windows
            .iter()
            .zip(&before.windows)
            .any(|((_, a), (_, b))| a.active != b.active)
        {
            t("Tab switched")
        } else {
            t("Layout changed")
        }
    }

    pub fn stamp(&self) -> String {
        jiff::Timestamp::from_millisecond(self.at)
            .map(|at| {
                at.to_zoned_datetime(jiff::tz::TimeZone::system())
                    .strftime("%d.%m  %H:%M:%S")
                    .to_string()
            })
            .unwrap_or_default()
    }

    pub fn summary(&self) -> String {
        let sites = self
            .windows
            .iter()
            .filter_map(|(_, layout)| {
                let tab = layout.tabs.get(layout.active?)?;
                Some(url::Url::parse(&tab.url).ok()?.host_str()?.to_owned())
            })
            .take(3)
            .collect::<Vec<_>>()
            .join(", ");
        format!(
            "{} {}  ·  {} {}  ·  {sites}",
            t("Windows"),
            self.windows.len(),
            t("Tabs"),
            self.tab_count()
        )
    }
}
