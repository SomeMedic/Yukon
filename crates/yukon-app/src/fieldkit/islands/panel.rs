use super::{Panel, Plan, Row, WindowId, changed, t};
use yukon_state::omnibox::safety::clean_label;

const PAGE_SIZE: usize = 24;

impl Plan<'_> {
    pub(super) fn reveal(&self, window: &WindowId, index: usize) -> Panel {
        let at = self
            .islands
            .iter()
            .flat_map(|group| &group.members)
            .position(|&i| i == index)
            .unwrap_or_default();
        self.panel(window, at / PAGE_SIZE * PAGE_SIZE)
    }

    pub(super) fn panel(&self, window: &WindowId, offset: usize) -> Panel {
        let total = self.pages.len();
        if total == 0 {
            return Panel::new(t("Open web pages in this profile to see tab islands."));
        }
        if offset >= total || !offset.is_multiple_of(PAGE_SIZE) {
            return changed();
        }
        let mut panel = Panel::new(t(
            "Tabs from the same site or opened from one another share an island. Sidebar groups stay unchanged.",
        ));
        let end = (offset + PAGE_SIZE).min(total);
        let mut start = 0;
        let mut solo = false;
        for island in &self.islands {
            let count = island.members.len();
            let first = offset.saturating_sub(start);
            let last = end.saturating_sub(start).min(count);
            start += count;
            if first >= last {
                continue;
            }
            if count > 1 {
                let site = &self.pages[island.members[0]].site;
                let other = island
                    .members
                    .iter()
                    .map(|&index| &self.pages[index].site)
                    .find(|&candidate| candidate != site);
                let (heading, how) = match other {
                    Some(other) => (format!("{site} ↔ {other}"), t("Linked tabs")),
                    None => (site.clone(), t("Same site")),
                };
                panel.rows.push(
                    Row::new(
                        clean_label(&heading, 96),
                        format!("{how} · {} {count}", t("Tabs")),
                    )
                    .section()
                    .button(t("Split island"), format!("split:{}", island.token)),
                );
            } else if !solo {
                panel
                    .rows
                    .push(Row::new(t("Individual tabs"), "").section());
                solo = true;
            }
            for &index in &island.members[first..last] {
                let page = &self.pages[index];
                let mut detail = clean_label(&page.tab.url, 180);
                if page.tab.window_id != *window {
                    detail = format!("{} · {detail}", t("Another window"));
                }
                let mut row = Row::new(clean_label(&page.tab.display_title(), 104), detail)
                    .depth(1)
                    .button(t("Show tab"), format!("switch:{}", page.token));
                if page.separate {
                    row = row.button(t("Allow grouping"), format!("restore:{}", page.token));
                } else if count > 1 {
                    row = row.button(t("Detach from island"), format!("detach:{}", page.token));
                }
                panel.rows.push(row);
            }
        }
        let mut more =
            Row::new(format!("{}–{end} / {total}", offset + 1), "").button(t("Refresh"), "");
        if offset >= PAGE_SIZE {
            more = more.button(t("Previous"), format!("page:{}", offset - PAGE_SIZE));
        }
        if end < total {
            more = more.button(t("Next"), format!("page:{end}"));
        }
        panel.rows.push(more);
        panel
    }
}
