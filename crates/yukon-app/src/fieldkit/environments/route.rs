use std::hash::{BuildHasher, RandomState};
use url::{Host, Url};
use yukon_state::TabId;
use yukon_state::tabs::{SecurityState, Tab};
use yukon_ui::i18n::t;

use super::super::{Origin, safe_url, timeline};
use super::catalog::Project;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Slot {
    Local,
    Staging,
    Production,
}

impl Slot {
    pub(super) const ALL: [Slot; 3] = [Self::Local, Self::Staging, Self::Production];

    pub(super) fn from_id(id: &str) -> Option<Self> {
        Self::ALL.get(id.parse::<usize>().ok()?).copied()
    }

    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Local => t("Local"),
            Self::Staging => t("Staging"),
            Self::Production => t("Production"),
        }
    }

    pub(super) fn origin(self, raw: &str) -> Option<String> {
        if raw.len() > 512
            || !clean_label(raw)
            || !safe_url(raw)
            || raw.contains(['@', '?', '#', '%'])
        {
            return None;
        }
        let authority = raw.split_once("://")?.1;
        let host_port = authority.strip_suffix('/').unwrap_or(authority);
        if host_port.contains('/') || host_port.ends_with(':') {
            return None;
        }
        let url = Url::parse(raw).ok()?;
        if url.port() == Some(0) || url.path() != "/" {
            return None;
        }
        let local = match url.host()? {
            Host::Domain(domain) => {
                if domain.len() > 253
                    || !domain.split('.').all(|label| {
                        (1..=63).contains(&label.len())
                            && !label.starts_with('-')
                            && !label.ends_with('-')
                            && label
                                .bytes()
                                .all(|c| c.is_ascii_alphanumeric() || c == b'-')
                    })
                {
                    return None;
                }
                domain == "localhost" || domain.ends_with(".localhost")
            }
            Host::Ipv4(ip) => {
                if ip.is_unspecified()
                    || ip.is_multicast()
                    || ip.is_broadcast()
                    || host_port.split(':').next()? != ip.to_string()
                {
                    return None;
                }
                ip.is_loopback()
            }
            Host::Ipv6(ip) => {
                if ip.is_unspecified() || ip.is_multicast() || ip.to_ipv4_mapped().is_some() {
                    return None;
                }
                ip.is_loopback()
            }
        };
        (local == (self == Self::Local) && (local || url.scheme() == "https"))
            .then(|| url.origin().ascii_serialization())
    }
}

pub(super) fn clean_label(raw: &str) -> bool {
    !raw.chars().any(|c| {
        c.is_control() || matches!(c, '\u{061c}' | '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}')
    })
}

pub(super) fn editable_draft(value: &str, address: bool) -> bool {
    if value.len() > 512
        || !clean_label(value)
        || value.contains(['@', '%', '?', '#', '=', ';', '\\'])
    {
        return false;
    }
    let lower = value.to_ascii_lowercase();
    let rest = if address {
        lower
            .strip_prefix("https://")
            .or_else(|| lower.strip_prefix("http://"))
            .unwrap_or(&lower)
    } else {
        if lower.contains(['/', ':']) {
            return false;
        }
        &lower
    };
    allowed_path(&format!("/{rest}"))
}

pub(in crate::fieldkit) fn allowed_path(path: &str) -> bool {
    if path.len() > 4096
        || path.as_bytes().iter().enumerate().any(|(i, &byte)| {
            byte == b'%'
                && !path
                    .as_bytes()
                    .get(i + 1..i + 3)
                    .is_some_and(|pair| pair.iter().all(u8::is_ascii_hexdigit))
        })
    {
        return false;
    }
    let encoded = format!("path={}", path.replace('&', "%26").replace('+', "%2B"));
    let Some((_, decoded)) = url::form_urlencoded::parse(encoded.as_bytes()).next() else {
        return false;
    };
    if !clean_label(&decoded)
        || decoded.contains("://")
        || decoded.contains(['@', '\\', '%', '?', '#', ';', '=', '\u{fffd}'])
    {
        return false;
    }
    if !timeline::eligible(&format!(
        "https://example.org{}",
        decoded.replace(' ', "%20")
    )) {
        return false;
    }
    !decoded.split('/').any(|part| {
        let lower = part.to_ascii_lowercase();
        matches!(
            lower.as_str(),
            "reset" | "authorize" | "invite" | "callback" | "verify" | "recovery"
        ) || (part.len() >= 32
            && part.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
            && part.bytes().any(|c| c.is_ascii_digit()))
            || lower.starts_with("eyj") && lower.contains('.')
            || lower.starts_with("sk-")
            || [
                "bearer",
                "authorization",
                "cookie",
                "ghp_",
                "github_pat_",
                "api-key",
                "private_key",
            ]
            .iter()
            .any(|marker| lower.contains(marker))
    })
}

#[derive(Debug)]
pub(super) struct Page {
    pub tab: TabId,
    pub position: usize,
    pub token: u64,
    pub origin: String,
    pub path: String,
}

impl Page {
    pub(super) fn from(
        tab: &Tab,
        origin: &Origin,
        tokens: &RandomState,
        position: usize,
    ) -> Option<Self> {
        if tab.window_id != origin.window
            || tab.profile_id != origin.profile
            || tab.is_incognito()
            || tab.live.peek
            || tab.live.account.is_some()
            || tab.live.discarded
            || tab.live.loading
            || !tab.page.has_page()
            || tab.live.security == SecurityState::Dangerous
            || !safe_url(&tab.url)
        {
            return None;
        }
        let address = Url::parse(&tab.url).ok()?;
        let (scheme, tail) = tab.url.split_once("://")?;
        let authority = tail.split(['/', '?', '#']).next()?;
        let raw_origin = format!("{scheme}://{authority}");
        let raw_path = tail.strip_prefix(authority)?.split(['?', '#']).next()?;
        if raw_path.is_ascii() && !raw_path.is_empty() && raw_path != address.path() {
            return None;
        }
        let site = address.origin().ascii_serialization();
        if !allowed_path(address.path())
            || !Slot::ALL
                .into_iter()
                .any(|slot| slot.origin(&raw_origin).as_deref() == Some(site.as_str()))
        {
            return None;
        }
        let token = tokens.hash_one((
            position,
            &origin.tab,
            &tab.id,
            &tab.profile_id,
            &tab.window_id,
            &tab.url,
            tab.profile_generation,
            tab.live.window_generation,
            tab.page.navigation_seq()?,
            &tab.live.engine_tab_id,
            &tab.live.navigation,
        ));
        Some(Self {
            tab: tab.id.clone(),
            position,
            token,
            origin: site,
            path: address.path().to_owned(),
        })
    }

    pub(super) fn target(&self, project: &Project, slot: Slot) -> Option<String> {
        let target = project.get(slot)?;
        if self.origin == target || project.slot(&self.origin).is_none() {
            return None;
        }
        let result = format!("{target}{}", self.path);
        let parsed = Url::parse(&result).ok()?;
        (parsed.origin().ascii_serialization() == target
            && parsed.path() == self.path
            && parsed.query().is_none()
            && parsed.fragment().is_none()
            && parsed.as_str() == result
            && yukon_state::omnibox::url::fixup_url(&result).as_deref() == Some(result.as_str()))
        .then_some(result)
    }
}
