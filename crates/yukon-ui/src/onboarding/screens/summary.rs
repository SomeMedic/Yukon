use super::{copy, ctrl_tab_answer};
use crate::i18n::{t, tf};

pub(super) fn theme(name: &'static str, edited: bool) -> Vec<String> {
    let name = t(name);
    vec![if edited {
        tf("{name} theme, edited", &[("name", name)])
    } else {
        tf("{name} theme", &[("name", name)])
    }]
}

pub(super) fn ctrl_tab(order: &str, view: &str) -> Vec<String> {
    let Some(answer) = ctrl_tab_answer(order, view) else {
        return Vec::new();
    };
    let keys = crate::settings::rows::shown_keys(copy::SWITCH_TABS_KEY);
    vec![if answer == "step" {
        tf("{keys} steps through your tabs", &[("keys", &keys)])
    } else {
        tf("{keys} opens the recent tabs switcher", &[("keys", &keys)])
    }]
}

pub(super) fn pins(count: usize) -> Vec<String> {
    match count {
        0 => Vec::new(),
        1 => vec!["1 app pinned".to_owned()],
        n => vec![tf("{count} apps pinned", &[("count", &n.to_string())])],
    }
}
