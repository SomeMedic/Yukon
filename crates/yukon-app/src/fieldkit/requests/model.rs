use std::hash::{BuildHasher, RandomState};

use serde::Deserialize;
use yukon_ui::i18n::t;

use super::{allowed_path, safe_url};

#[derive(Clone, Copy, PartialEq, Eq, Deserialize, Hash)]
#[serde(rename_all = "lowercase")]
pub(in crate::fieldkit) enum Kind {
    Document,
    Fetch,
    Xhr,
    Image,
    Svg,
    Font,
    Script,
    Css,
    Media,
    Other,
}

impl Kind {
    pub(in crate::fieldkit) fn label(self) -> &'static str {
        match self {
            Self::Document => t("Document"),
            Self::Fetch => "Fetch",
            Self::Xhr => "XHR",
            Self::Image => t("Image"),
            Self::Svg => "SVG",
            Self::Font => t("Font"),
            Self::Script => "JavaScript",
            Self::Css => "CSS",
            Self::Media => t("Media"),
            Self::Other => t("Other"),
        }
    }
}

#[derive(Deserialize, Hash)]
#[serde(deny_unknown_fields)]
pub(in crate::fieldkit) struct Entry {
    pub kind: Kind,
    path: Option<String>,
    name: Option<String>,
    pub style: Option<String>,
    pub loaded: Option<bool>,
    pub w: Option<u32>,
    pub h: Option<u32>,
    pub start: Option<u32>,
    pub duration: Option<u32>,
    pub bytes: Option<u64>,
    pub status: Option<u16>,
    #[serde(default)]
    pub viewable: bool,
    #[serde(skip)]
    pub host: String,
}

fn safe_label(label: &str) -> bool {
    !label.trim().is_empty()
        && label.len() <= 384
        && !label.contains(['/', ':', '%'])
        && allowed_path(&format!("/{label}"))
}

impl Entry {
    fn check(&mut self, assets: bool, site: &str) -> Option<()> {
        if self.duration.is_some_and(|n| n > 86_400_000)
            || self.start.is_some_and(|n| n > 86_400_000)
            || self.status.is_some_and(|n| !(100..600).contains(&n))
            || self.bytes.is_some_and(|n| n > 9_007_199_254_740_991)
            || self.w.is_some_and(|n| n > 100_000)
            || self.h.is_some_and(|n| n > 100_000)
        {
            return None;
        }
        let Some(raw) = &self.path else {
            if !assets || !matches!(self.kind, Kind::Svg | Kind::Font) || self.viewable {
                return None;
            }
            if !safe_label(self.name.as_deref()?)
                || self.style.as_deref().is_some_and(|s| !safe_label(s))
            {
                self.name = None;
                self.style = None;
            }
            return Some(());
        };
        if !safe_url(raw)
            || raw.len() > 2048
            || raw.contains(['?', '#'])
            || self.name.is_some()
            || self.style.is_some()
            || self.loaded.is_some()
        {
            return None;
        }
        let url = url::Url::parse(raw).ok()?;
        if url.as_str() != raw
            || self.viewable
                && (!assets
                    || !matches!(self.kind, Kind::Image | Kind::Svg)
                    || url.origin().ascii_serialization() != site
                    || self.w? == 0
                    || self.h? == 0)
        {
            return None;
        }
        self.host = url[url::Position::BeforeHost..url::Position::AfterPort].into();
        if !allowed_path(url.path()) {
            self.path = None;
            self.viewable = false;
        }
        Some(())
    }

    pub(in crate::fieldkit) fn address(&self) -> Option<&str> {
        self.path.as_deref()
    }

    pub(in crate::fieldkit) fn title(&self) -> &str {
        if let Some(name) = &self.name {
            return name;
        }
        if let Some(path) = &self.path {
            return path
                .rsplit('/')
                .find(|s| !s.is_empty())
                .unwrap_or(&self.host);
        }
        if self.host.is_empty() {
            self.kind.label()
        } else {
            t("Private path")
        }
    }

    pub(super) fn digest(&self, keys: &RandomState, page: u64) -> u64 {
        keys.hash_one((page, self))
    }

    pub(super) fn error(&self) -> bool {
        self.status.is_some_and(|s| s >= 400)
    }

    pub(super) fn code(&self) -> String {
        self.status.map_or_else(|| "—".into(), |n| n.to_string())
    }

    pub(super) fn matches(&self, query: &str) -> bool {
        query.is_empty()
            || [
                self.title(),
                self.address().unwrap_or_default(),
                &self.host,
                self.kind.label(),
                &self.code(),
                self.style.as_deref().unwrap_or_default(),
            ]
            .into_iter()
            .any(|s| s.to_lowercase().contains(query))
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::fieldkit) struct Picture {
    pub w: u32,
    pub h: u32,
    pub rgba: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Snapshot {
    pub rows: Vec<Entry>,
    pub truncated: bool,
    pub picture: Option<Picture>,
    pub load: Option<u32>,
}

impl Snapshot {
    pub(super) fn from_page(
        value: serde_json::Value,
        assets: bool,
        preview: Option<usize>,
        site: &str,
    ) -> Option<Self> {
        if value.get("rows")?.as_array()?.len() > 500 {
            return None;
        }
        let mut result: Self = serde_json::from_value(value).ok()?;
        if result.load.is_some_and(|n| n > 86_400_000) {
            return None;
        }
        for row in &mut result.rows {
            row.check(assets, site)?;
        }
        if result.picture.is_some()
            && !result
                .rows
                .get(preview?)
                .is_some_and(|entry| entry.viewable)
        {
            result.picture = None;
        }
        Some(result)
    }
}
