use super::{DividerKind, MIN_PANE, MIN_PANE_POINTS};
use yukon_state::splits::{SplitSlot, SplitView};
use yukon_state::{Action, SplitId};

pub fn resize_shares(
    sizes: &[f64],
    a: usize,
    delta: f32,
    total: f32,
    gap: f32,
) -> Option<Vec<f64>> {
    let b = a.checked_add(1).filter(|b| *b < sizes.len())?;
    if !delta.is_finite() {
        return None;
    }
    let free = f64::from((total - gap * sizes.len().saturating_sub(1) as f32).max(1.0));
    let points: Vec<f64> = sizes.iter().map(|share| share * free).collect();
    let pair = points[a] + points[b];
    let min = f64::from(MIN_PANE_POINTS).min(points[a]).min(points[b]);
    let left = (points[a] + f64::from(delta)).max(min).min(pair - min);
    let mut next = points;
    next[a] = left;
    next[b] = pair - left;
    Some(next.into_iter().map(|p| p / free).collect())
}

fn stack_sizes_of(split: &SplitView) -> Option<[f64; 2]> {
    split.slots.iter().find_map(|slot| match slot {
        SplitSlot::Stack { stack_sizes, .. } => Some(*stack_sizes),
        SplitSlot::Pane { .. } => None,
    })
}

pub(super) fn divider_sizes(split: &SplitView, divider: DividerKind) -> Vec<f64> {
    match divider {
        DividerKind::Root(_) => split.slots.iter().map(|slot| slot.size()).collect(),
        DividerKind::Stack => stack_sizes_of(split).map(Vec::from).unwrap_or_default(),
    }
}

pub fn evened(split: &SplitView, divider: DividerKind) -> Option<Action> {
    match divider {
        DividerKind::Root(index) => even_pair(split, index).map(|sizes| Action::ResizeSplit {
            split: split.id.clone(),
            sizes,
        }),
        DividerKind::Stack => stack_sizes_of(split).map(|_| Action::RestackSplit {
            split: split.id.clone(),
            stack_sizes: [0.5, 0.5],
        }),
    }
}

pub fn dragged(
    split: &SplitId,
    divider: DividerKind,
    start: &[f64],
    delta: f32,
    total: f32,
    gap: f32,
) -> Option<Action> {
    match divider {
        DividerKind::Root(index) => {
            resize_shares(start, index, delta, total, gap).map(|sizes| Action::ResizeSplit {
                split: split.clone(),
                sizes,
            })
        }
        DividerKind::Stack => resize_shares(start, 0, delta, total, gap)
            .filter(|sizes| sizes.len() == 2)
            .map(|sizes| Action::RestackSplit {
                split: split.clone(),
                stack_sizes: [sizes[0], sizes[1]],
            }),
    }
}

pub fn even_pair(split: &SplitView, handle: usize) -> Option<Vec<f64>> {
    let mut sizes: Vec<f64> = split.slots.iter().map(|slot| slot.size()).collect();
    let next = handle.checked_add(1).filter(|next| *next < sizes.len())?;
    let half = (sizes[handle] + sizes[next]) / 2.0;
    sizes[handle] = half;
    sizes[next] = half;
    Some(sizes)
}

pub fn resized(split: &SplitView, handle: usize, fraction: f64) -> Option<Vec<f64>> {
    let sizes: Vec<f64> = split.slots.iter().map(|slot| slot.size()).collect();
    let next_slot = handle.checked_add(1).filter(|next| *next < sizes.len())?;
    if !fraction.is_finite() {
        return None;
    }
    let before: f64 = sizes[..handle].iter().sum();
    let after = before + sizes[handle] + sizes[next_slot];
    let low = before + MIN_PANE;
    let high = after - MIN_PANE;
    if low > high {
        return None;
    }
    let boundary = fraction.clamp(low, high);
    let mut next = sizes;
    next[handle] = boundary - before;
    next[next_slot] = after - boundary;
    Some(next)
}
