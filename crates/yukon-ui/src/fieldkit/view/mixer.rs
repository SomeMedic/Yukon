use super::*;
use crate::primitives::controls::Slider;

impl HomeTools {
    pub(super) fn volume_control(&self, i: usize, row: &Row, ui: &Entity<Hub>) -> AnyElement {
        let p = &self.p;
        let level = row.volume.unwrap_or(100);
        let value = format!("{level}%");
        let glyph = match level {
            0 => Icon::SpeakerSlash,
            75.. => Icon::SpeakerLoudFill,
            _ => Icon::Speaker,
        };
        let ui = ui.clone();
        let prefix = row.level_action.clone();
        let slider = Slider::new(format!("tools-mixer-{prefix}"), f32::from(level) / 100., p)
            .steps(100)
            .contained()
            .keyboard(
                format!("{} · {}", t("Tab volume"), row.title),
                value.clone(),
            )
            .on_change(move |fraction, _, cx| {
                ui.update(cx, |hub, cx| {
                    if let Some(action) = move_thumb(&mut hub.session, i, &prefix, fraction) {
                        hub.request(Tool::Mixer, action, cx);
                    }
                });
            });
        div()
            .flex()
            .items_center()
            .gap(px(space::M))
            .debug_selector(move || format!("tools-volume-{i}"))
            .child(icon(
                glyph,
                space::XL,
                if level == 0 { p.text_secondary } else { p.text },
            ))
            .child(div().min_w_0().flex_1().child(slider))
            .child(
                TextRole::SupportingStrong
                    .apply(div())
                    .flex_none()
                    .min_w(px(space::HUGE + space::ML))
                    .text_right()
                    .text_color(p.text)
                    .child(value),
            )
            .into_any_element()
    }
}

fn move_thumb(session: &mut Session, i: usize, prefix: &str, fraction: f32) -> Option<String> {
    if session.selected != Some(Tool::Mixer) || !(0.0..=1.0).contains(&fraction) {
        return None;
    }
    let level = (fraction * 100.).round() as u8;
    let current = session.panel.rows.get_mut(i)?;
    if current.level_action != prefix || current.volume? == level {
        return None;
    }
    current.volume = Some(level);
    Some(format!("{prefix}{level}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fieldkit::Panel;

    #[test]
    fn dragging_preserves_the_panel_and_only_accepts_the_latest_reply() {
        let mut session = Session::default();
        let seq = session.begin(Tool::Mixer);
        let mut panel = Panel::default();
        panel.rows.push(Row::new("One", "").volume(100, "level:1:"));
        assert!(session.finish(seq, panel.clone()));
        let mut previous = seq;
        for level in 0..=100 {
            let value = f32::from(level) / 100.;
            assert_eq!(
                move_thumb(&mut session, 0, "level:1:", value),
                Some(format!("level:1:{level}"))
            );
            let next = session.begin(Tool::Mixer);
            assert!(!session.finish(previous, panel.clone()));
            assert_eq!(session.panel.rows[0].volume, Some(level));
            assert!(move_thumb(&mut session, 0, "level:1:", value).is_none());
            previous = next;
        }
        assert!(session.finish(previous, panel));
        assert!(move_thumb(&mut session, 0, "level:2:", 0.).is_none());
        assert!(move_thumb(&mut session, 1, "level:1:", 0.).is_none());
        assert!(move_thumb(&mut session, 0, "level:1:", f32::NAN).is_none());
        session.reset();
        assert!(move_thumb(&mut session, 0, "level:1:", 0.).is_none());
    }
}
