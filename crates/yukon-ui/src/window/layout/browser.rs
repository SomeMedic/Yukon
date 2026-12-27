use super::{ChromeLayout, EffectiveLayout, HeldPageSpans, Rect, ToolbarPlace};
use yukon_theme::BrowserTheme;

impl ChromeLayout {
    pub(crate) fn apply_private_home(&mut self, full_screen: bool) {
        if self.browser_theme.is_none() || self.page_full_screen {
            return;
        }
        self.frame.radius = 0.;
        self.frame.inset = 0.;
        self.header = 0.;
        self.first_row_top = 0.;
        self.sidebar = None;
        self.sidebar_width = 0.;
        self.sidebar_clip = None;
        self.card = Rect::new(0., 0., self.width, self.height);
        self.unreserved_card = self.card;
        self.held = HeldPageSpans::new(self.card, self.card.w);
        self.lights = (!full_screen)
            .then_some([33., yukon_theme::layout::session_pages::PRIVATE_HEADER / 2.]);
        self.controls = self.lights;
    }

    pub(crate) fn apply_browser_theme(
        &mut self,
        theme: BrowserTheme,
        sidebar_shown: bool,
        full_screen: bool,
        home: bool,
    ) {
        if self.page_full_screen {
            return;
        }
        let [mut left, top, right, bottom] = theme.insets(self.width);
        let lagoon = theme == BrowserTheme::Lagoon;
        let docked = lagoon && sidebar_shown && !theme.narrow(self.width);
        if lagoon && !docked {
            left = right;
        }
        self.browser_theme = Some(theme);
        self.layout = EffectiveLayout::Sidebar;
        self.frame.inset = right;
        self.frame.radius = if home && theme == BrowserTheme::Carbon {
            14.
        } else {
            theme.radius()
        };
        self.frame.split_gap = 20.;
        self.frame.dock_gap = 14.;
        self.sidebar = docked.then(|| Rect::new(15., 15., 244., (self.height - 30.).max(0.)));
        self.sidebar_clip = self.sidebar;
        self.sidebar_width = self.sidebar.map_or(0., |s| s.w);
        self.sidebar_field = false;
        self.trailing = false;
        self.header = if docked { 52. } else { 0. };
        self.first_row_top = self.header;
        self.card = Rect::new(
            left,
            top,
            (self.width - left - right).max(0.),
            (self.height - top - bottom).max(0.),
        );
        self.unreserved_card = self.card;
        self.held = HeldPageSpans::new(self.card, self.card.w);
        self.toolbar = 0.;
        self.toolbar_row = 0.;
        self.toolbar_place = ToolbarPlace::AbovePage;
        self.peek = None;
        self.strip = None;
        self.resize = None;
        self.float_morph = 0.;
        self.float_peek = 0.;
        let spot = if docked { [45., 45.] } else { [28., top / 2.] };
        self.lights = (!full_screen).then_some(spot);
        self.controls = self.lights;
        self.caption_corner = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::window::layout::{LayoutInput, chrome_layout};

    #[test]
    fn six_page_frames_match_the_reference_windows_including_native_hit_testing() {
        let wide = [
            (273., 68., 1072., 769.),
            (66., 58., 1284., 784.),
            (12., 54., 1336., 719.),
        ];
        let narrow = [
            (12., 62., 700., 842.),
            (55., 62., 659., 842.),
            (12., 62., 700., 785.),
        ];
        for (i, theme) in BrowserTheme::ALL.into_iter().enumerate() {
            for (width, height, (x, y, w, h)) in [(1360., 852., wide[i]), (724., 916., narrow[i])] {
                let mut layout = chrome_layout(LayoutInput {
                    width,
                    height,
                    dock: 1.,
                    ..LayoutInput::for_tests(EffectiveLayout::Sidebar)
                });
                layout.apply_browser_theme(theme, true, false, false);
                assert_eq!(layout.page(), Rect::new(x, y, w, h));
                assert_eq!(layout.page(), layout.native_page(false, false));
                assert_eq!(layout.sidebar.is_some(), i == 0 && width == 1360.);
                assert_eq!(layout.page_corner_radius(), theme.radius());
                layout.reserve_side_panel_room(100.);
                assert_eq!(layout.page(), Rect::new(x, y, w - 100., h));
            }
        }
    }

    #[test]
    fn a_fullscreen_page_owns_every_pixel() {
        for theme in BrowserTheme::ALL {
            let mut layout = chrome_layout(LayoutInput {
                page_full_screen: true,
                ..LayoutInput::for_tests(EffectiveLayout::Sidebar)
            });
            let original = layout;
            layout.apply_browser_theme(theme, true, true, false);
            assert_eq!(layout, original);
        }
    }
}
