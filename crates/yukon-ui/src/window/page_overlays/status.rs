use yukon_state::omnibox::url::{to_app_url, url_for_display};

pub fn hover_status(text: &str) -> String {
    let trimmed = text.trim_start();
    let lower = trimmed.to_ascii_lowercase();
    for scheme in ["otpauth-migration:", "otpauth:"] {
        if lower.starts_with(scheme) {
            return scheme.to_owned();
        }
    }
    text.to_owned()
}

fn decode_uri(text: &str) -> String {
    const RESERVED: &[u8] = b";/?:@&=+$,#";
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while at < bytes.len() {
        let byte = bytes[at];
        if byte == b'%'
            && let Some(decoded) = bytes
                .get(at + 1..at + 3)
                .and_then(|hex| std::str::from_utf8(hex).ok())
                .and_then(|hex| u8::from_str_radix(hex, 16).ok())
            && !RESERVED.contains(&decoded)
        {
            out.push(decoded);
            at += 3;
            continue;
        }
        out.push(byte);
        at += 1;
    }
    String::from_utf8(out).unwrap_or_else(|_| text.to_owned())
}

pub fn status_display(url: &str) -> String {
    let lower = url.get(..8).unwrap_or(url).to_ascii_lowercase();
    let shown = if lower.starts_with("http://") || lower.starts_with("https://") {
        url_for_display(url)
    } else {
        to_app_url(url)
    };
    decode_uri(&shown)
}
