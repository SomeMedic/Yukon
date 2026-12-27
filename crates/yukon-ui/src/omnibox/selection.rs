use super::CommandPanel;
use crate::primitives::list::wrapped_step;

impl CommandPanel {
    pub fn selected_index(&self) -> usize {
        self.selected
            .unwrap_or(0)
            .min(self.result.items.len().saturating_sub(1))
    }

    pub(super) fn set_selection(&mut self, selected: Option<usize>) {
        self.selected = selected;
        if let Some(index) = selected {
            let row = self
                .visible_order
                .get()
                .map_or(index, |order| order.row(index));
            self.scroll.scroll_to_item(row);
        }
    }

    pub fn step(&mut self, delta: i32) {
        self.set_selection(wrapped_step(self.selected, self.result.items.len(), delta));
    }

    pub fn select(&mut self, index: usize, cx: &mut gpui::App) {
        if self.result.items.is_empty() {
            return;
        }
        self.set_selection(Some(index.min(self.result.items.len() - 1)));
        self.apply_field(cx);
    }
}

pub(super) fn inserted_many(before: &str, after: &str, inserted: usize) -> bool {
    inserted > 1 || after.chars().count() > before.chars().count() + 1
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct RowOrder {
    count: usize,
    first_at_bottom: bool,
}

impl RowOrder {
    pub(crate) fn new(count: usize, first_at_bottom: bool) -> Self {
        Self {
            count,
            first_at_bottom,
        }
    }

    pub(crate) fn item(self, row: usize) -> usize {
        if self.first_at_bottom && self.count > 0 {
            (row + 1) % self.count
        } else {
            row
        }
    }

    pub(crate) fn row(self, item: usize) -> usize {
        if self.first_at_bottom {
            item.checked_sub(1)
                .unwrap_or_else(|| self.count.saturating_sub(1))
        } else {
            item
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn canoe_keeps_the_default_at_the_input_and_navigation_follows_visible_rows() {
        let order = RowOrder::new(5, true);
        assert_eq!(
            (0..5).map(|i| order.item(i)).collect::<Vec<_>>(),
            vec![1, 2, 3, 4, 0]
        );
        for count in 1..24 {
            for bottom in [false, true] {
                let order = RowOrder::new(count, bottom);
                for row in 0..count {
                    let item = order.item(row);
                    assert_eq!(order.row(item), row);
                    for delta in [-1, 1] {
                        let next = wrapped_step(Some(item), count, delta).unwrap();
                        assert_eq!(Some(order.row(next)), wrapped_step(Some(row), count, delta));
                    }
                }
            }
        }
        assert_eq!(RowOrder::new(0, true).item(0), 0);
    }
}
