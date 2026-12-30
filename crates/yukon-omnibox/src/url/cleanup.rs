use super::{SITE_TRACKERS, TRACKING_PARAMS, TRACKING_PREFIXES};

#[cfg(test)]
mod tests;

#[derive(Debug, Default, PartialEq, Eq)]
pub struct LinkCleanup {
    pub url: String,
    pub removed: usize,
    pub tags: Vec<String>,
    pub signed: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Purpose {
    Copy,
    Navigation,
}

fn signature(name: &str) -> bool {
    matches!(
        name,
        "sig"
            | "sign"
            | "signature"
            | "hmac"
            | "oauth_signature"
            | "x-amz-signature"
            | "x-goog-signature"
            | "x-ms-signature"
            | "x-oss-signature"
            | "x-cos-signature"
            | "x-amz-credential"
            | "x-goog-credential"
            | "key-pair-id"
            | "hdnts"
            | "hdnea"
            | "auth_key"
            | "q-signature"
            | "midsig"
            | "x-signature"
            | "x-ms-sig"
    )
}

fn campaign(name: &str) -> bool {
    let Some((prefix, suffix)) = name.split_once('_') else {
        return false;
    };
    match prefix {
        "utm" => matches!(
            suffix,
            "source"
                | "medium"
                | "campaign"
                | "id"
                | "term"
                | "content"
                | "source_platform"
                | "marketing_tactic"
                | "creative_format"
                | "reader"
                | "referrer"
                | "brand"
                | "social"
                | "social-type"
                | "cid"
                | "name"
                | "campaign_id"
        ),
        "pk" | "mtm" | "piwik" | "matomo" => matches!(
            suffix,
            "campaign"
                | "kwd"
                | "keyword"
                | "source"
                | "medium"
                | "content"
                | "cid"
                | "group"
                | "placement"
                | "creative"
                | "campaign_id"
        ),
        "hsa" => matches!(
            suffix,
            "acc" | "cam" | "grp" | "ad" | "src" | "tgt" | "kw" | "mt" | "net" | "ver" | "la"
        ),
        "stm" => matches!(
            suffix,
            "source" | "medium" | "campaign" | "term" | "content"
        ),
        _ => false,
    }
}

fn tracks(key: &str, host: &str, purpose: Purpose) -> bool {
    if TRACKING_PARAMS.contains(&key) {
        return true;
    }
    match purpose {
        Purpose::Navigation
            if TRACKING_PREFIXES
                .iter()
                .any(|prefix| key.starts_with(prefix)) =>
        {
            return true;
        }
        Purpose::Copy
            if matches!(
                key,
                "img_index"
                    | "context"
                    | "psc"
                    | "_encoding"
                    | "share_url"
                    | "midtoken"
                    | "content-id"
            ) =>
        {
            return false;
        }
        Purpose::Copy
            if campaign(key)
                || matches!(
                    key,
                    "gad_adgroupid"
                        | "fb_action_ids"
                        | "fb_action_types"
                        | "_branch_match_id"
                        | "ymclid"
                ) =>
        {
            return true;
        }
        _ => {}
    }
    SITE_TRACKERS.iter().any(|(sites, names, prefixes)| {
        (names.contains(&key) || prefixes.iter().any(|prefix| key.starts_with(prefix)))
            && sites.iter().any(|site| {
                host == *site || host.strip_suffix(site).is_some_and(|s| s.ends_with('.'))
            })
    })
}

fn tag_name(key: &str) -> &str {
    if key.starts_with("pd_rd_") {
        "pd_rd_*"
    } else if key.starts_with("pf_rd_") {
        "pf_rd_*"
    } else {
        key
    }
}

fn strip(url: &str, purpose: Purpose, mut report: Option<&mut LinkCleanup>) -> Option<String> {
    let (base, rest) = url
        .split_once('?')
        .filter(|(base, _)| !base.contains('#'))?;
    let parsed = url::Url::parse(url).ok()?;
    if !matches!(parsed.scheme(), "http" | "https") {
        return None;
    }
    let host = parsed.host_str()?;
    let host = if purpose == Purpose::Copy {
        host.trim_end_matches('.')
    } else {
        host
    };
    let (params, fragment) = rest
        .find('#')
        .and_then(|at| rest.split_at_checked(at))
        .unwrap_or((rest, ""));
    let mut result = String::with_capacity(url.len());
    result.push_str(base);
    let mut delimiter = '?';
    for pair in params.split('&').filter(|s| !s.is_empty()) {
        let name = pair.split_once('=').map_or(pair, |(key, _)| key);
        let key = percent_encoding::percent_decode_str(name)
            .decode_utf8_lossy()
            .to_lowercase();
        if purpose == Purpose::Copy && signature(&key) {
            if let Some(report) = report {
                report.signed = true;
                report.tags.clear();
                report.removed = 0;
            }
            return None;
        }
        if tracks(&key, host, purpose) {
            if let Some(report) = report.as_deref_mut() {
                report.removed += 1;
                let name = tag_name(&key);
                if report.tags.len() < 12 && !report.tags.iter().any(|s| s == name) {
                    report.tags.push(name.to_owned());
                }
            }
        } else {
            result.push(delimiter);
            result.push_str(pair);
            delimiter = '&';
        }
    }
    result.push_str(fragment);
    Some(result)
}

pub fn clean_url_report(url: &str) -> LinkCleanup {
    let mut report = LinkCleanup::default();
    report.url = strip(url, Purpose::Copy, Some(&mut report)).unwrap_or_else(|| url.to_owned());
    report
}

pub fn clean_url(url: &str) -> String {
    strip(url, Purpose::Copy, None).unwrap_or_else(|| url.to_owned())
}

pub fn navigation_url(url: &str) -> String {
    strip(url, Purpose::Navigation, None).unwrap_or_else(|| url.to_owned())
}
