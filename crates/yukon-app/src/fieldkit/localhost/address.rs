use super::ports::Listener;

#[derive(Clone, Debug, Eq, PartialEq, Hash)]
pub(super) struct Address {
    pub(super) site: String,
    pub(super) port: u16,
    v6: Option<bool>,
}

impl Address {
    pub(super) fn from_url(raw: &str) -> Option<Self> {
        let (scheme, tail) = raw.split_once("://")?;
        if !matches!(scheme, "http" | "https") {
            return None;
        }
        let authority = tail.split(['/', '?', '#']).next()?;
        let (host, port) = match authority.rsplit_once(':') {
            Some((host, digits)) if !digits.ends_with(']') => (host, number(digits)?),
            _ => (authority, if scheme == "https" { 443 } else { 80 }),
        };
        let v6 = match host.to_ascii_lowercase().as_str() {
            "localhost" => None,
            "127.0.0.1" => Some(false),
            "[::1]" => Some(true),
            _ => return None,
        };
        let parsed = url::Url::parse(raw).ok()?;
        if parsed.port_or_known_default()? != port || !parsed.host_str()?.eq_ignore_ascii_case(host)
        {
            return None;
        }
        Some(Self {
            site: parsed.origin().ascii_serialization(),
            port,
            v6,
        })
    }

    pub(super) fn listener(server: Listener) -> Option<Self> {
        let host = if server.v6 { "[::1]" } else { "127.0.0.1" };
        Self::from_url(&format!("http://{host}:{}", server.port))
    }

    pub(super) fn matches(&self, server: &Listener) -> bool {
        self.port == server.port && self.v6.is_none_or(|v6| v6 == server.v6)
    }
}

fn number(raw: &str) -> Option<u16> {
    if raw.len() > 5 || !raw.bytes().all(|c| c.is_ascii_digit()) {
        return None;
    }
    raw.parse().ok().filter(|&value| value != 0)
}

pub(super) fn label_ok(text: &str) -> bool {
    text.trim() == text
        && text.chars().count() <= 60
        && text
            .chars()
            .all(|c| c.is_alphanumeric() || " ._()-+".contains(c))
}

pub(super) fn input(raw: &str) -> Option<(Address, &str)> {
    if raw.len() > 384 || raw.chars().any(char::is_control) {
        return None;
    }
    let raw = raw.trim();
    let (value, label) = raw.split_once(' ').unwrap_or((raw, ""));
    let label = label.trim();
    if !label_ok(label) {
        return None;
    }
    let url = if let Some(port) = number(value.strip_prefix(':').unwrap_or(value)) {
        format!("http://localhost:{port}")
    } else if value.contains("://") {
        value.to_ascii_lowercase()
    } else {
        format!("http://{value}")
    };
    let tail = url.split_once("://")?.1;
    if tail
        .strip_suffix('/')
        .unwrap_or(tail)
        .contains(['/', '?', '#', '\\'])
    {
        return None;
    }
    Some((Address::from_url(&url)?, label))
}
