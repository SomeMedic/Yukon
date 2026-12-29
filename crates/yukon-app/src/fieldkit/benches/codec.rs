use serde::de::Error;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::Value;
use yukon_state::saved_layout::{LayoutSlot, SavedLayout};
use yukon_state::{GroupId, TabId};

use crate::fieldkit::timeline;
use crate::plugins::v3::host::layout::{layout_json, parse_restore};

fn canonical(layout: &mut SavedLayout) {
    layout.window = None;
    layout.profile = None;
    for (i, tab) in layout.tabs.iter_mut().enumerate() {
        tab.id = Some(TabId::new(i.to_string()));
        tab.pin_key = None;
    }
    for (i, group) in layout.groups.iter_mut().enumerate() {
        group.id = Some(GroupId::new(i.to_string()));
    }
}

pub(super) fn serialize<S: Serializer>(
    layout: &SavedLayout,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    let mut layout = layout.clone();
    canonical(&mut layout);
    layout_json(&layout).serialize(serializer)
}

fn proportions(values: impl Iterator<Item = f64>) -> bool {
    let mut sum = 0.0;
    for value in values {
        if !value.is_finite() || value <= 0.0 || value > 1.0 {
            return false;
        }
        sum += value;
    }
    (sum - 1.0).abs() < 1e-6
}

fn valid(layout: &SavedLayout) -> bool {
    if layout.active.is_none() || !layout.folders.is_empty() {
        return false;
    }
    for tab in &layout.tabs {
        if tab.url.is_empty()
            || tab.pin.is_some()
            || tab.pinned_url.is_some()
            || tab.favicon.is_some()
            || tab.container.as_ref().is_some_and(|id| !id.is_usable())
            || tab.title.chars().any(char::is_control)
            || tab
                .custom_title
                .as_deref()
                .is_some_and(|title| title.chars().any(char::is_control))
        {
            return false;
        }
    }
    for (i, group) in layout.groups.iter().enumerate() {
        if group.pinned
            || group.icon.is_some()
            || group.name.chars().any(char::is_control)
            || group.parent.is_some_and(|p| p >= i)
        {
            return false;
        }
    }
    layout.splits.iter().all(|split| {
        proportions(split.slots.iter().map(|slot| match slot {
            LayoutSlot::Pane { size, .. } | LayoutSlot::Stack { size, .. } => *size,
        })) && split.slots.iter().all(|slot| match slot {
            LayoutSlot::Pane { .. } => true,
            LayoutSlot::Stack { stack_sizes, .. } => proportions(stack_sizes.iter().copied()),
        })
    })
}

pub(super) fn deserialize<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<SavedLayout, D::Error> {
    let raw = Value::deserialize(deserializer)?;
    let invalid = || D::Error::custom("invalid workbench layout");
    let restored = parse_restore(
        raw.as_object().ok_or_else(invalid)?,
        |url| {
            timeline::eligible(url)
                .then(|| url.to_owned())
                .ok_or_else(|| "invalid page".to_owned())
        },
        |p| {
            if p.is_none() {
                Ok(None)
            } else {
                Err("unexpected profile".into())
            }
        },
    )
    .map_err(|_| invalid())?;
    let mut layout = restored.layout;
    canonical(&mut layout);
    if restored.close_others || !valid(&layout) || layout_json(&layout) != raw {
        return Err(invalid());
    }
    Ok(layout)
}
