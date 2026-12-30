use std::collections::HashSet;

use yukon_ui::fieldkit::Prompt;
use yukon_ui::i18n::t;

use super::tree::{self, Node};
use super::{Panel, Row, changed};

const PAGE: usize = 12;

pub(super) struct Viewer {
    nodes: Vec<Node>,
    expanded: HashSet<usize>,
    query: String,
    page: usize,
    focus: Option<usize>,
    site: String,
}

impl Viewer {
    pub(super) fn new(text: &str, site: &str) -> Result<Self, &'static str> {
        let nodes = tree::parse(text)?;
        Ok(Self {
            nodes,
            expanded: HashSet::from([0]),
            query: String::new(),
            page: 0,
            focus: None,
            site: site.to_owned(),
        })
    }

    fn visible(&self) -> Vec<usize> {
        if !self.query.is_empty() {
            let needle = self.query.to_lowercase();
            return self
                .nodes
                .iter()
                .enumerate()
                .filter_map(|(id, node)| node.matches(&needle).then_some(id))
                .collect();
        }
        let mut positions = Vec::new();
        let mut i = 0;
        while i < self.nodes.len() {
            positions.push(i);
            i = if self.expanded.contains(&i) {
                i + 1
            } else {
                self.nodes[i].end
            };
        }
        positions
    }

    fn displayed(&self, id: usize) -> bool {
        self.visible()
            .into_iter()
            .skip(self.page * PAGE)
            .take(PAGE)
            .any(|i| i == id)
    }

    pub(super) fn change(
        &mut self,
        command: &str,
        arg: Option<usize>,
        text: &str,
    ) -> Result<Option<String>, &'static str> {
        match (command, arg) {
            ("search", None) | ("reset", None) => {
                self.query = if command == "reset" {
                    String::new()
                } else {
                    text.trim().to_owned()
                };
                self.page = 0;
                self.focus = None;
            }
            ("page", Some(page)) if page < self.visible().len().div_ceil(PAGE) => {
                self.page = page;
                self.focus = None;
            }
            ("toggle", Some(i))
                if self.query.is_empty() && self.displayed(i) && self.nodes[i].end > i + 1 =>
            {
                if !self.expanded.remove(&i) {
                    self.expanded.insert(i);
                }
                self.focus = None;
            }
            ("show", Some(i)) if !self.query.is_empty() && self.displayed(i) => {
                self.expanded.extend(tree::ancestors(&self.nodes, i));
                self.query.clear();
                self.page = self
                    .visible()
                    .iter()
                    .position(|&id| id == i)
                    .ok_or_else(changed)?
                    / PAGE;
                self.focus = Some(i);
            }
            ("copy", Some(i)) if self.displayed(i) => {
                return Ok(Some(tree::path(&self.nodes, i)));
            }
            _ => return Err(changed()),
        }
        Ok(None)
    }

    pub(super) fn panel(&self, token: &str, copied: bool) -> Panel {
        let mut panel = Panel::new(if copied {
            t("JSON path copied.").to_owned()
        } else {
            format!("{} · JSON", self.site)
        });
        panel.prompt = Some(Prompt {
            placeholder: t("Search keys and values").into(),
            value: self.query.clone(),
            submit: format!("search:{token}"),
            button: t("Search").into(),
        });
        let visible = self.visible();
        let searching = !self.query.is_empty();
        let mut head = if searching {
            Row::new(t("Matches"), visible.len().to_string())
                .button(t("Clear search"), format!("reset:{token}"))
        } else {
            Row::new(t("JSON nodes"), self.nodes.len().to_string()).button(t("Other tab"), "tabs:0")
        };
        head = head.button(t("Paste JSON"), "paste");
        panel.rows.push(head.section());
        let pages = visible.len().div_ceil(PAGE);
        if pages > 1 {
            let mut page = Row::new(format!("{} / {}", self.page + 1, pages), "");
            if self.page > 0 {
                page = page.button(t("Previous"), format!("page:{token}:{}", self.page - 1))
            }
            if self.page + 1 < pages {
                page = page.button(t("Next"), format!("page:{token}:{}", self.page + 1))
            }
            panel.rows.push(page.section());
        }
        for i in visible.into_iter().skip(self.page * PAGE).take(PAGE) {
            let node = &self.nodes[i];
            let title = if searching {
                tree::preview_path(&self.nodes, i)
            } else if self.focus == Some(i) {
                format!("→ {}", node.name())
            } else {
                node.name()
            };
            let mut row = Row::new(title, node.summary());
            if searching {
                row = row.button(t("In tree"), format!("show:{token}:{i}"));
            } else {
                row = row.depth(node.depth);
                if node.end > i + 1 {
                    let label = if self.expanded.contains(&i) {
                        t("Collapse")
                    } else {
                        t("Expand")
                    };
                    row = row.button(label, format!("toggle:{token}:{i}"));
                }
            }
            panel
                .rows
                .push(row.button(t("Path"), format!("copy:{token}:{i}")));
        }
        panel
    }
}
