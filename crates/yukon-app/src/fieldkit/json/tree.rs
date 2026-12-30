use std::collections::HashSet;

use serde::de::IgnoredAny;
use serde_json::Deserializer;
use yukon_ui::i18n::t;

pub(super) const MAX_BYTES: usize = 512 * 1024;
const MAX_NODES: usize = 16_384;
const MAX_DEPTH: usize = 80;

pub(super) fn large() -> &'static str {
    t("JSON exceeds 512 KB, 16,384 nodes or 80 levels.")
}

fn invalid() -> &'static str {
    t("Invalid JSON. Check the quotes, commas and brackets.")
}

enum Label {
    Root,
    Field(String),
    Index(usize),
}

enum Value {
    Group { array: bool, len: usize },
    Text(String),
    Literal(String),
}

pub(super) struct Node {
    parent: Option<usize>,
    label: Label,
    value: Value,
    pub(super) depth: usize,
    pub(super) end: usize,
}

fn quoted(s: &str) -> String {
    let mut result = String::new();
    for c in serde_json::Value::String(s.to_owned()).to_string().chars() {
        match c {
            '\u{7f}'..='\u{9f}'
            | '\u{061c}'
            | '\u{200b}'..='\u{200f}'
            | '\u{2028}'..='\u{202e}'
            | '\u{2060}'..='\u{206f}'
            | '\u{feff}' => {
                result.push_str(&format!("\\u{:04x}", c as u32));
            }
            _ => result.push(c),
        }
    }
    result
}

pub(super) fn excerpt(s: &str, limit: usize) -> String {
    match s.char_indices().nth(limit) {
        Some((offset, _)) => format!("{}…", &s[..offset]),
        None => s.to_owned(),
    }
}

fn quoted_excerpt(s: &str, limit: usize) -> String {
    excerpt(&quoted(&excerpt(s, limit)), limit)
}

impl Node {
    pub(super) fn name(&self) -> String {
        match &self.label {
            Label::Root => "$".to_owned(),
            Label::Index(i) => format!("[{i}]"),
            Label::Field(key) => quoted_excerpt(key, 90),
        }
    }

    pub(super) fn summary(&self) -> String {
        match &self.value {
            Value::Group { array: true, len } => format!("[ {len} ]"),
            Value::Group { array: false, len } => format!("{{ {len} }}"),
            Value::Literal(s) => excerpt(s, 128),
            Value::Text(s) => quoted_excerpt(s, 128),
        }
    }

    pub(super) fn matches(&self, query: &str) -> bool {
        let label = match &self.label {
            Label::Root => query == "$",
            Label::Field(key) => key.to_lowercase().contains(query),
            Label::Index(i) => format!("[{i}]").contains(query),
        };
        label
            || match &self.value {
                Value::Text(s) | Value::Literal(s) => s.to_lowercase().contains(query),
                Value::Group { .. } => false,
            }
    }
}

pub(super) fn ancestors(nodes: &[Node], index: usize) -> impl Iterator<Item = usize> + '_ {
    std::iter::successors(nodes[index].parent, |&i| nodes[i].parent)
}

pub(super) fn preview_path(nodes: &[Node], index: usize) -> String {
    let mut parts = Vec::new();
    let mut left = 118;
    let mut root = "$";
    for i in std::iter::once(index).chain(ancestors(nodes, index)) {
        let node = &nodes[i];
        let part = match node.label {
            Label::Root => break,
            Label::Field(_) => format!("[{}]", node.name()),
            Label::Index(_) => node.name(),
        };
        let width = part.chars().count();
        if width > left {
            root = "$…";
            break;
        }
        left -= width;
        parts.push(part);
    }
    parts.reverse();
    format!("{root}{}", parts.concat())
}

pub(super) fn path(nodes: &[Node], index: usize) -> String {
    let chain: Vec<_> = std::iter::once(index)
        .chain(ancestors(nodes, index))
        .collect();
    let mut path = String::from("$");
    for &i in chain.iter().rev() {
        match &nodes[i].label {
            Label::Root => {}
            Label::Field(key) => {
                path.push('[');
                path.push_str(&quoted(key));
                path.push(']');
            }
            Label::Index(i) => path.push_str(&format!("[{i}]")),
        }
    }
    path
}

struct Reader<'a> {
    text: &'a str,
    nodes: Vec<Node>,
}

impl Reader<'_> {
    fn next(&mut self) -> Option<u8> {
        self.text = self.text.trim_start_matches([' ', '\n', '\r', '\t']);
        self.text.as_bytes().first().copied()
    }

    fn take(&mut self, byte: u8) -> bool {
        if self.next() != Some(byte) {
            return false;
        }
        self.text = &self.text[1..];
        true
    }

    fn string(&mut self) -> Result<String, &'static str> {
        let mut stream = Deserializer::from_str(self.text).into_iter::<String>();
        let text = stream.next().ok_or_else(invalid)?.map_err(|_| invalid())?;
        self.text = &self.text[stream.byte_offset()..];
        Ok(text)
    }

    fn value(
        &mut self,
        parent: Option<usize>,
        label: Label,
        depth: usize,
    ) -> Result<(), &'static str> {
        let index = self.nodes.len();
        if index >= MAX_NODES || depth >= MAX_DEPTH {
            return Err(large());
        }
        let lead = self.next().ok_or_else(invalid)?;
        let value = match lead {
            b'[' | b'{' => Value::Group {
                array: lead == b'[',
                len: 0,
            },
            b'"' => Value::Text(self.string()?),
            _ => {
                let mut stream = Deserializer::from_str(self.text).into_iter::<IgnoredAny>();
                stream.next().ok_or_else(invalid)?.map_err(|_| invalid())?;
                let (literal, tail) = self.text.split_at(stream.byte_offset());
                self.text = tail;
                Value::Literal(literal.to_owned())
            }
        };
        self.nodes.push(Node {
            parent,
            label,
            value,
            depth,
            end: index + 1,
        });
        if !matches!(lead, b'[' | b'{') {
            return Ok(());
        }
        let array = lead == b'[';
        let close = if array { b']' } else { b'}' };
        self.text = &self.text[1..];
        let mut len = 0;
        let mut keys = HashSet::new();
        if !self.take(close) {
            loop {
                let key = if array {
                    Label::Index(len)
                } else {
                    let key = self.string()?;
                    if !self.take(b':') {
                        return Err(invalid());
                    }
                    if !keys.insert(key.clone()) {
                        return Err(t("Duplicate JSON keys have ambiguous paths."));
                    }
                    Label::Field(key)
                };
                self.value(Some(index), key, depth + 1)?;
                len += 1;
                if self.take(close) {
                    break;
                }
                if !self.take(b',') {
                    return Err(invalid());
                }
                self.next();
            }
        }
        self.nodes[index].end = self.nodes.len();
        self.nodes[index].value = Value::Group { array, len };
        Ok(())
    }
}

pub(super) fn parse(text: &str) -> Result<Vec<Node>, &'static str> {
    if text.len() > MAX_BYTES {
        return Err(large());
    }
    let mut reader = Reader {
        text: text.strip_prefix('\u{feff}').unwrap_or(text),
        nodes: Vec::new(),
    };
    reader.value(None, Label::Root, 0)?;
    if reader.next().is_some() {
        return Err(invalid());
    }
    Ok(reader.nodes)
}
