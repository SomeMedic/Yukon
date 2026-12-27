use gpui::Hsla;
use yukon_theme::{BrowserTheme, layout::search, tokens};

use super::Palette;
use crate::primitives::theme_bridge::hsla;

impl Palette {
    pub(super) fn apply_browser_theme(&mut self, theme: BrowserTheme, keep_custom: bool) {
        self.browser_theme = theme;
        if keep_custom {
            return;
        }
        let colors = theme.colors(self.dark);
        self.browser_surface_fill = Some(hsla(colors.surface));
        let accent = hsla(colors.accent);
        let selected = hsla(colors.selected);
        let text = hsla(colors.text);
        self.text = text;
        self.text_tab = text;
        self.text_secondary = hsla(colors.secondary);
        self.text_selected = text;
        self.tab_selected_text = text;
        self.icon = text;
        self.divider = hsla(colors.divider);
        self.panel = hsla(colors.panel);
        self.theme_panel = self.panel;
        self.popover_fill = self.panel;
        self.group_fill = self.panel;
        self.field = self.panel;
        self.url_pill = self.panel;
        self.go = accent;
        self.go_hover = accent.opacity(tokens::opacity::NEAR_OPAQUE);
        self.go_pressed = accent.opacity(search::ACCENT_PRESSED_ALPHA);
        self.accent = accent;
        self.form_accent = accent;
        self.form_accent_pressed = self.go_pressed;
        self.caret = accent;
        self.on_accent = hsla(colors.on_accent);
        self.on_go = self.on_accent;
        self.row_selected = selected;
        self.command_selected = selected;
        self.destructive = hsla(colors.error);
        self.success = hsla(colors.success);
    }

    pub fn browser_surface(&self) -> Hsla {
        self.browser_surface_fill.unwrap_or_else(|| self.canvas())
    }

    pub fn canvas(&self) -> Hsla {
        if self.dark {
            self.panel.blend(hsla(tokens::DESIGN_CANVAS_SHADE))
        } else {
            self.panel
        }
    }
}
