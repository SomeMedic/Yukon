use crate::site::model::{self, CertificateView, SecurityLevel, SecurityView};

pub fn connection_copy(security: Option<&SecurityView>) -> (&'static str, Option<String>) {
    let level = security.map_or(SecurityLevel::None, |s| s.level);
    let secure = level == SecurityLevel::Secure;
    let local = matches!(level, SecurityLevel::Local | SecurityLevel::None);
    let title = if secure {
        "Connection is secure"
    } else if local {
        "This is a local or internal page"
    } else {
        "Connection is not secure"
    };
    let detail = match level {
        SecurityLevel::CertificateError => Some(
            "The site's certificate isn't valid. Don't enter passwords or payment details."
                .to_owned(),
        ),
        SecurityLevel::Mixed => {
            Some("Parts of this page aren't secure (such as images).".to_owned())
        }
        SecurityLevel::Insecure => {
            Some("Don't enter sensitive information on this site.".to_owned())
        }
        SecurityLevel::Secure => security.and_then(|s| s.certificate.as_ref()).map(|cert| {
            let issuer = cert
                .issuer_organizations
                .first()
                .filter(|o| !o.is_empty())
                .unwrap_or(&cert.issuer_common_name);
            crate::i18n::tf("Certificate issued by {issuer}", &[("issuer", issuer)])
        }),
        _ => None,
    };
    (
        crate::i18n::t(title),
        detail.map(|text| crate::i18n::tr(&text).to_owned()),
    )
}

pub fn certificate_date(ms: f64) -> String {
    use chrono::{DateTime, Local};
    let Some(at) = DateTime::from_timestamp_millis(ms as i64) else {
        return "—".to_owned();
    };
    let pattern = match crate::i18n::active() {
        crate::i18n::Locale::English => "%b %-d, %Y",
        crate::i18n::Locale::Russian => "%d.%m.%Y",
        crate::i18n::Locale::SimplifiedChinese => "%Y年%-m月%-d日",
    };
    at.with_timezone(&Local).format(pattern).to_string()
}

pub fn certificate_rows(
    cert: &CertificateView,
    protocol: Option<&str>,
) -> Vec<(&'static str, String)> {
    let first = |a: &str, b: &str| {
        if a.is_empty() {
            b.to_owned()
        } else {
            a.to_owned()
        }
    };
    let mut rows = vec![
        (
            "Issued to",
            first(&cert.subject_common_name, &cert.subject_display_name),
        ),
        (
            "Organization",
            if cert.subject_organizations.is_empty() {
                "—".to_owned()
            } else {
                cert.subject_organizations.join(", ")
            },
        ),
        (
            "Issued by",
            first(&cert.issuer_common_name, &cert.issuer_display_name),
        ),
        ("Valid from", certificate_date(cert.valid_from)),
        ("Expires", certificate_date(cert.valid_until)),
    ];
    if let Some(protocol) = protocol.filter(|p| !p.is_empty()) {
        rows.push(("Protocol", protocol.to_owned()));
    }
    if let Some(sha) = cert.sha256.as_deref().filter(|s| !s.is_empty()) {
        rows.push(("SHA-256", model::certificate_fingerprint(sha)));
    }
    rows.into_iter()
        .map(|(name, value)| (crate::i18n::t(name), value))
        .collect()
}
