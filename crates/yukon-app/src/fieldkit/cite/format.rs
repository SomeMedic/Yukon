#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Format {
    Plain,
    Markdown,
}

fn unsafe_char(ch: char) -> bool {
    (ch.is_control() && !matches!(ch, '\t' | '\n' | '\r'))
        || matches!(
            ch,
            '\u{061c}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}'
        )
}

pub(super) fn selection(text: &str) -> Option<String> {
    if text.len() > 32768 || text.encode_utf16().count() > 8192 || text.chars().any(unsafe_char) {
        return None;
    }
    let text = text.trim();
    (!text.is_empty()).then(|| {
        text.replace("\r\n", "\n")
            .replace(['\r', '\u{2028}', '\u{2029}'], "\n")
    })
}

pub(super) fn title(title: &str, host: &str) -> String {
    let title = title.trim();
    if title.is_empty() || title.contains("://") || title.chars().any(unsafe_char) {
        return host.to_owned();
    }
    let short = title.chars().take(512).collect::<String>();
    short.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn escape(text: &str) -> String {
    let mut rendered = String::new();
    for ch in text.chars() {
        if "\\`*_~{}[]<>#!|&$".contains(ch) {
            rendered.push('\\');
        }
        rendered.push(ch);
    }
    rendered
}

fn markdown_line(line: &str) -> String {
    let line = line.trim();
    if line.is_empty() {
        return ">".to_owned();
    }
    let mut content = escape(line);
    let digits = line.bytes().take_while(u8::is_ascii_digit).count();
    if line.starts_with(['-', '+', '=']) {
        content.insert(0, '\\');
    } else if (1..=9).contains(&digits) && line[digits..].starts_with(['.', ')']) {
        content.insert(digits, '\\');
    }
    format!("> {content}")
}

pub(super) fn render(
    format: Format,
    title: &str,
    url: &str,
    date: &str,
    selection: &str,
) -> String {
    match format {
        Format::Plain => format!("«{selection}»\n\n{title} · {date}\n{url}"),
        Format::Markdown => {
            let quote = selection
                .lines()
                .map(markdown_line)
                .collect::<Vec<_>>()
                .join("\n");
            let title = escape(title);
            let url = url.replace('&', "&amp;");
            format!("{quote}\n\n[{title}](<{url}>) · {date}")
        }
    }
}

#[test]
fn plain_and_markdown_keep_line_breaks_and_neutralize_page_markup() {
    const CLEAN: &str = "https://example.org/River_(Yukon)?chapter=2";
    let title = title("  North\n  [River]  ", "example.org");
    assert_eq!(title, "North [River]");

    let text = selection("\r\n Юкон 🍁\r\n\r\n1. North\n- **East**\n<img>\n![x](url) \n").unwrap();
    assert_eq!(
        render(Format::Plain, &title, CLEAN, "2026-03-31 UTC", &text),
        format!(
            "«Юкон 🍁\n\n1. North\n- **East**\n<img>\n![x](url)»\n\nNorth [River] · 2026-03-31 UTC\n{CLEAN}"
        )
    );
    assert_eq!(
        render(Format::Markdown, &title, CLEAN, "2026-03-31 UTC", &text),
        format!(
            "> Юкон 🍁\n>\n> 1\\. North\n> \\- \\*\\*East\\*\\*\n> \\<img\\>\n> \\!\\[x\\](url)\n\n[North \\[River\\]](<{CLEAN}>) · 2026-03-31 UTC"
        )
    );
    for title in ["", "\u{202e}other", CLEAN] {
        assert_eq!(self::title(title, "example.org"), "example.org");
    }
    for text in [
        "",
        "  ",
        "\0",
        "abc\u{202e}",
        "abc\u{2069}",
        &"🍁".repeat(4097),
    ] {
        assert!(selection(text).is_none());
    }
    assert!(selection(&"🍁".repeat(4096)).is_some());
}
