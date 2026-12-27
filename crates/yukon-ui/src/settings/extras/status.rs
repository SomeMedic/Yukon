use super::*;
use crate::i18n::{t, tf, tr};

pub(super) fn localized_control_note(note: String) -> String {
    if let Some(count) = note
        .strip_prefix("Connected now: ")
        .and_then(|rest| rest.strip_suffix(" sessions."))
        .filter(|number| number.parse::<usize>().is_ok())
    {
        return tf("Connected now: {count} sessions.", &[("count", count)]);
    }
    tr(&note).to_owned()
}

pub fn origin_text(detail: &PluginDetail) -> Option<String> {
    if detail.ignores_user_folder {
        return Some(tf(
            "Official (the folder of the same name in {folder} is ignored)",
            &[("folder", &detail.plugins_folder)],
        ));
    }
    detail.official.then(|| t("Official").to_owned())
}

pub fn status_of(detail: &PluginDetail, describe: bool) -> String {
    let stopped = !detail.loads || (!detail.active && !detail.unsaved);
    if stopped && !detail.problems.is_empty() {
        return detail
            .problems
            .iter()
            .take(2)
            .map(String::as_str)
            .collect::<Vec<_>>()
            .join("; ");
    }
    state_of(detail, describe)
}

pub fn page_status(detail: &PluginDetail) -> String {
    let state = state_of(detail, false);
    if state.is_empty() && detail.enabled && !detail.active && !detail.problems.is_empty() {
        crate::i18n::t("Not running. See Problems below.").to_owned()
    } else {
        state
    }
}

fn state_of(detail: &PluginDetail, describe: bool) -> String {
    if !detail.loads {
        return crate::i18n::t("This plugin can't load").to_owned();
    }
    if detail.unsaved && !detail.active {
        return t(UNSAVED).to_owned();
    }
    if detail.needs_review {
        return t("Its plugin.json changed. Review it to turn it back on.").to_owned();
    }
    let running = if detail.active {
        detail.status.as_deref().map(|status| tr(status).to_owned())
    } else {
        None
    };
    [
        describe.then(|| {
            if detail.official || detail.name == "pdf-viewer" {
                tr(&detail.description).to_owned()
            } else {
                detail.description.clone()
            }
        }),
        running,
    ]
    .into_iter()
    .flatten()
    .filter(|text| !text.is_empty())
    .collect::<Vec<_>>()
    .join(" · ")
}

pub fn plugin_row_line(detail: &PluginDetail) -> String {
    joined(
        [
            origin_text(detail),
            detail
                .full_control
                .then(|| t(FULL_CONTROL_SUMMARY).to_owned()),
            Some(status_of(detail, true)),
        ]
        .into_iter()
        .flatten(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::i18n::{Locale, with_locale};

    #[test]
    fn russian_plugin_rows_translate_status_without_rewriting_a_user_description() {
        let mut detail = PluginDetail {
            name: "third-party".into(),
            description: "Save".into(),
            loads: true,
            active: true,
            status: Some("Running".into()),
            ..PluginDetail::default()
        };
        with_locale(Locale::Russian, || {
            assert_eq!(plugin_row_line(&detail), "Save · Работает");
            detail.name = "cli".into();
            detail.official = true;
            detail.description = "Drive Yukon from your terminal or an agent.".into();
            assert_eq!(
                plugin_row_line(&detail),
                "Официальный · Управляйте Yukon из терминала или через агента. · Работает"
            );
            assert_eq!(
                localized_control_note("Connected now: 12 sessions.".into()),
                "Активных сеансов — 12."
            );
        });
        assert_eq!(page_status(&detail), "Running");
    }
}
