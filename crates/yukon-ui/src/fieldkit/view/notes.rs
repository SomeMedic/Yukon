use super::*;
use crate::fieldkit::Editor;
use crate::primitives::text_input::multiline_text_field;

#[derive(Default)]
pub(super) struct Editing {
    pub(super) focus: bool,
    discard: bool,
}

impl Hub {
    pub(super) fn note_input(&mut self, editor: Option<&Editor>, cx: &mut Context<Self>) {
        if self.input.is_some()
            && self.session.panel.editor.as_ref().map(|old| &old.save)
                == editor.map(|next| &next.save)
        {
            return;
        }
        let input = cx.new(|cx| {
            if let Some(editor) = editor {
                let mut field = TextInput::new(t("Write your note"), cx).multiline();
                field.reset_text(editor.text.clone(), cx);
                field
            } else {
                let mut field = TextInput::new(t("Search notes and sites"), cx);
                field.set_style(InputStyle::palette(&self.palette), cx);
                field
            }
        });
        cx.subscribe(&input, |ui, _, event: &InputEvent, cx| match event {
            InputEvent::Submit(_) => ui.submit(cx),
            InputEvent::Cancel => ui.dismiss(false, cx),
            _ => cx.notify(),
        })
        .detach();
        self.editing = Editing {
            focus: true,
            discard: false,
        };
        self.input = Some(input);
    }

    fn changed(&self, cx: &App) -> bool {
        self.session
            .panel
            .editor
            .as_ref()
            .zip(self.input.as_ref())
            .is_some_and(|(editor, input)| input.read(cx).text().trim() != editor.text.trim())
    }

    pub(super) fn dismiss(&mut self, open: bool, cx: &mut Context<Self>) {
        if self.changed(cx) {
            self.editing.discard = true;
            cx.notify();
            return;
        }
        self.reset(open, cx);
    }
}

pub(super) fn editor(hub: &Hub, ui: &Entity<Hub>, p: &Palette, cx: &App) -> Option<AnyElement> {
    let _ = hub.session.panel.editor.as_ref()?;
    let field = hub.input.as_ref()?;
    let text = field.read(cx).text().trim();
    let long = text.len() > 8192;
    let save = ui.clone();
    let cancel = ui.clone();
    let discard = hub.editing.discard;
    let resume = ui.clone();
    Some(
        div()
            .flex()
            .flex_col()
            .gap(px(space::M))
            .child(
                multiline_text_field(field, p, long).debug_selector(|| "tools-note-editor".into()),
            )
            .when(long || discard, |body| {
                body.child(
                    TextRole::Supporting
                        .apply(div())
                        .text_color(p.text)
                        .child(if discard {
                            t("Discard changes to this note?")
                        } else {
                            t("Shorten the text to 8 KB or less.")
                        }),
                )
            })
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(space::S))
                    .child(
                        PushButton::new("tools-note-save", t("Save"), p)
                            .kind(ButtonKind::Primary)
                            .disabled(hub.session.busy || text.is_empty() || long)
                            .on_click(move |_, _, cx| save.update(cx, |hub, cx| hub.submit(cx))),
                    )
                    .child(
                        PushButton::new(
                            "tools-note-cancel",
                            if discard {
                                t("Discard changes")
                            } else {
                                t("Cancel")
                            },
                            p,
                        )
                        .disabled(hub.session.busy)
                        .on_click(move |_, _, cx| {
                            cancel.update(cx, |hub, cx| {
                                if hub.session.busy || hub.session.panel.editor.is_none() {
                                    return;
                                }
                                if !discard && hub.changed(cx) {
                                    hub.dismiss(true, cx);
                                } else {
                                    hub.request(Tool::Notes, String::new(), cx);
                                }
                            })
                        }),
                    )
                    .when(discard, |bar| {
                        bar.child(
                            PushButton::new("tools-note-resume", t("Keep editing"), p).on_click(
                                move |_, _, cx| {
                                    resume.update(cx, |hub, cx| {
                                        hub.editing.discard = false;
                                        hub.editing.focus = true;
                                        cx.notify();
                                    })
                                },
                            ),
                        )
                    }),
            )
            .into_any_element(),
    )
}
