use super::*;
use crate::i18n::{t, tf};
use crate::primitives::tokens::border;
use yukon_theme::tokens::radius;

fn sign_in_note(progress: &ImportProgress) -> Option<&'static str> {
    let Some(cookies) = progress.stage("cookies") else {
        return (progress.stage("tabs").is_some() || progress.stage("passwords").is_some())
            .then_some("Cookies were not included. Sign in again where needed.");
    };
    Some(match (&cookies.state, cookies.done) {
        (_, 0) => "No cookies were added. Sign in again where needed.",
        (StageState::Done, _) => {
            "Cookies were imported. Some sites may still ask you to sign in again."
        }
        _ => "Only some cookies were imported. You may need to sign in again.",
    })
}

pub(super) fn details(
    progress: &ImportProgress,
    p: &crate::look::Palette,
) -> Option<gpui::AnyElement> {
    let note = sign_in_note(progress)?;
    let session = &progress.session;
    let mut stats = Vec::new();
    if session.windows > 0 {
        stats.push(tf(
            "Windows · {count}",
            &[("count", &session.windows.to_string())],
        ));
    }
    if session.reused > 0 {
        stats.push(tf(
            "Already open · {count}",
            &[("count", &session.reused.to_string())],
        ));
    }
    if session.omitted > 0 {
        stats.push(tf(
            "Skipped · {count}",
            &[("count", &session.omitted.to_string())],
        ));
    }
    Some(
        div()
            .debug_selector(|| "import-session".into())
            .w_full()
            .mt(px(space::L))
            .flex()
            .items_center()
            .gap(px(space::L))
            .rounded(px(radius::panel()))
            .border(px(border::DIVIDER))
            .border_color(p.divider)
            .bg(p.group_fill)
            .p(px(space::XL))
            .child(icon(
                if stats.is_empty() {
                    Icon::Lock
                } else {
                    Icon::Tabs
                },
                space::XXL,
                p.accent,
            ))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(space::XS))
                    .when(!stats.is_empty(), |this| {
                        this.child(
                            div()
                                .flex()
                                .flex_wrap()
                                .gap_x(px(space::XL))
                                .gap_y(px(space::XS))
                                .children(
                                    stats.into_iter().map(|stat| {
                                        TextRole::BodyEmphasis.apply(div()).child(stat)
                                    }),
                                ),
                        )
                    })
                    .child(
                        TextRole::Supporting
                            .apply(div())
                            .text_color(p.text_secondary)
                            .child(t(note)),
                    ),
            )
            .into_any_element(),
    )
}

impl ImportWindowView {
    pub(super) fn resume_import(&mut self, window: &mut Window) {
        if !matches!(self.stage, Stage::Started { .. }) || !self.showing_done() {
            return;
        }
        let Some(progress) = self
            .progress
            .as_mut()
            .filter(|p| p.finished && p.session.resume.is_some())
        else {
            return;
        };
        if self.host.resume_import(progress.run) {
            window.remove_window();
        } else {
            progress.session.resume = None;
            progress.notes.push(
                t("This tab is no longer available. Your imported data is still here.").to_owned(),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn credentials_and_cookies_report_distinct_outcomes() {
        let mut progress = ImportProgress::new(1, "Browser", Vec::new());
        assert_eq!(sign_in_note(&progress), None);
        progress
            .stages
            .push(ImportStage::new("passwords", "Passwords"));
        progress.stages[0].done = 15;
        assert!(sign_in_note(&progress).unwrap().contains("not included"));
        progress.stages.push(ImportStage::new("cookies", "Cookies"));
        progress.stages[1].state = StageState::Done;
        assert!(sign_in_note(&progress).unwrap().starts_with("No cookies"));
        progress.stages[1].done = 3;
        assert!(sign_in_note(&progress).unwrap().contains("Some sites"));
        progress.stages[1].state = StageState::Failed(String::new());
        assert!(sign_in_note(&progress).unwrap().starts_with("Only some"));
    }
}
