use super::*;

impl Hub {
    pub(super) fn reset(&mut self, open: bool, cx: &mut Context<Self>) {
        self.pending = None;
        self.gallery.clear(cx);
        self.session.reset();
        self.input = None;
        self.editing = notes::Editing::default();
        self.deck = deck::Cursor::default();
        self.spatial = spatial::Camera::default();
        self.open = open;
        cx.notify();
    }

    pub(super) fn show(
        &mut self,
        tool: Tool,
        p: &Palette,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.reset(true, cx);
        self.palette = *p;
        if tool == Tool::Notes {
            self.note_input(None, cx);
        } else if tool.submit().is_some() {
            let placeholder = match tool {
                Tool::Find => t("Search page text"),
                Tool::Benches => t("Workspace name"),
                Tool::Localhost => t("Port or address, optional name"),
                _ => "https://example.com",
            };
            let input = self.field(placeholder.into(), String::new(), cx);
            focus_input(&input, window, cx);
            self.input = Some(input);
        } else {
            window.focus(&self.focus, cx);
        }
        self.request(tool, String::new(), cx);
    }

    fn field(
        &self,
        placeholder: SharedString,
        value: String,
        cx: &mut Context<Self>,
    ) -> Entity<TextInput> {
        let input = cx.new(|cx| {
            let mut field = TextInput::new(placeholder, cx);
            field.set_style(InputStyle::palette(&self.palette), cx);
            field.reset_text(value, cx);
            field
        });
        cx.subscribe(&input, |ui, _, ev: &InputEvent, cx| match ev {
            InputEvent::Submit(_) => ui.submit(cx),
            InputEvent::Cancel => ui.reset(false, cx),
            _ => {}
        })
        .detach();
        input
    }

    fn set_prompt(&mut self, prompt: Option<&crate::fieldkit::Prompt>, cx: &mut Context<Self>) {
        let Some(prompt) = prompt else {
            self.input = None;
            self.editing.focus = false;
            return;
        };
        self.input = Some(self.field(prompt.placeholder.clone().into(), prompt.value.clone(), cx));
        self.editing.focus = true;
    }

    pub(super) fn submit(&mut self, cx: &mut Context<Self>) {
        if let Some(tool) = self.session.selected
            && let Some(action) = self
                .session
                .panel
                .editor
                .as_ref()
                .map(|editor| editor.save.as_str())
                .or_else(|| {
                    self.session
                        .panel
                        .prompt
                        .as_ref()
                        .map(|form| form.submit.as_str())
                })
                .or_else(|| tool.submit())
            && !self.session.busy
        {
            self.request(tool, action.to_owned(), cx);
        }
    }

    pub(super) fn request(&mut self, tool: Tool, action: String, cx: &mut Context<Self>) {
        if tool == Tool::Notes
            && action.is_empty()
            && let Some(field) = &self.input
        {
            field.update(cx, |input, cx| input.clear(cx));
        }
        let input = self.input.as_ref().map_or(String::new(), |field| {
            field.read(cx).text().trim().to_owned()
        });
        if input.len() > 8192 {
            self.session.panel.message = t("Shorten the text to 8 KB or less.").to_owned();
            cx.notify();
            return;
        }
        let submitted = (tool == Tool::Localhost).then(|| input.clone());
        let sequence = self.session.begin(tool);
        self.gallery.clear(cx);
        if (tool == Tool::Accounts && !action.is_empty() || tool == Tool::Ghost && action == "open")
            && let Some(field) = &self.input
        {
            field.update(cx, |input, cx| input.clear(cx));
        }
        let receiver = self.host.fieldkit_request(Request {
            origin: self.origin.clone(),
            navigation: self.navigation,
            generation: self.generation,
            tool,
            action,
            input,
        });
        cx.notify();
        let task = cx.spawn(async move |this, cx| {
            let mut result = receiver.await;
            let mut gallery = preview::Gallery::default();
            if let Ok(panel) = &mut result
                && !panel.previews.is_empty()
            {
                let frames = std::mem::take(&mut panel.previews);
                match cx
                    .background_executor()
                    .spawn(async move { preview::Gallery::prepare(frames) })
                    .await
                {
                    Some(images) => gallery = images,
                    None => {
                        panel.message =
                            t("Could not display the previews. Please try again.").to_owned()
                    }
                }
            }
            let _ = this.update(cx, |hub, cx| {
                if hub.session.sequence != sequence {
                    return;
                }
                let Some(panel) = result.ok().filter(|panel| !panel.dismiss) else {
                    hub.reset(false, cx);
                    return;
                };
                if tool == Tool::Notes {
                    hub.note_input(panel.editor.as_ref(), cx);
                }
                if matches!(
                    tool,
                    Tool::Environments
                        | Tool::Json
                        | Tool::Requests
                        | Tool::Assets
                        | Tool::Snooze
                        | Tool::Pairs
                        | Tool::Collections
                ) {
                    hub.set_prompt(panel.prompt.as_ref(), cx);
                }
                if panel.clear_input
                    && let Some(field) = &hub.input
                    && submitted.as_deref() == Some(field.read(cx).text().trim())
                {
                    field.update(cx, |input, cx| input.clear(cx));
                }
                if hub.session.finish(sequence, panel) {
                    if tool == Tool::Spatial {
                        hub.spatial = spatial::Camera::load(&hub.session.panel.spatial);
                    }
                    hub.gallery = gallery;
                    cx.notify();
                }
            });
        });
        if tool == Tool::Responsive {
            self.pending = Some(task);
        } else {
            task.detach();
        }
    }
}
