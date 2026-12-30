use yukon_theme::BrowserTheme;

use crate::primitives::tokens::{capsule, space};
use crate::window::layout::Rect;

#[derive(Clone, Copy)]
pub(super) struct Header {
    pub theme: BrowserTheme,
    pub height: f32,
    pub narrow: bool,
    pub action_count: usize,
    pub first: f32,
    pub nav: Rect,
    pub actions: Rect,
    pub field: Rect,
    pub corner: f32,
    pub has_sidebar: bool,
}

impl Header {
    fn extension_padding(&self) -> f32 {
        if self.narrow { 0. } else { 2. * space::S }
    }

    pub fn extension_room(&self) -> f32 {
        let available =
            self.actions.x - self.nav.right() - self.extension_padding() - 3. * space::S;
        let pair = space::HUGE + space::XS + crate::little_yukon::small_chrome::SMALL_BAR_BUTTON;
        let minimum = (available - pair).clamp(96., crate::content::toolbar::FIELD_MIN_WIDTH);
        (available - minimum).max(0.)
    }

    pub fn reserve_extensions(&mut self, width: f32) -> Rect {
        let width = width + self.extension_padding();
        let left = self.actions.x - space::S - width;
        let right = left - space::S;
        self.field.w = self.field.w.min(right - self.nav.right() - space::S);
        self.field.x = self.field.x.min(right - self.field.w);
        Rect::new(left, self.actions.y, width, self.actions.h)
    }

    pub fn new(theme: BrowserTheme, width: f32, sidebar: Option<Rect>) -> Self {
        let height = theme.insets(width)[1];
        let narrow = theme.narrow(width);
        let lagoon = theme == BrowserTheme::Lagoon;
        let has_sidebar = lagoon && !narrow && sidebar.is_some();
        let first = if has_sidebar {
            sidebar.map_or(0., |side| side.right())
        } else {
            0.
        };
        let action_count = if width < 420. {
            1
        } else if width < 480. || lagoon && width < 500. {
            2
        } else {
            3
        };
        let nav = match (theme, narrow) {
            (BrowserTheme::Lagoon, false) => {
                Rect::new(if has_sidebar { first + 17. } else { 126. }, 16., 83., 40.)
            }
            (BrowserTheme::Carbon, false) => Rect::new(102., 13., 107., 32.),
            (BrowserTheme::Canoe, _) => Rect::new(90., (height - 32.) / 2., 32., 32.),
            (_, true) => Rect::new(
                if lagoon { 123. } else { 81. },
                15.,
                if action_count == 1 || lagoon && action_count == 2 {
                    space::HUGE
                } else {
                    2. * space::HUGE
                },
                32.,
            ),
        };
        let actions = match (theme, narrow) {
            (_, true) => {
                let w = space::HUGE + 38. * (action_count - 1) as f32;
                Rect::new(width - w - 13., 15., w, space::HUGE)
            }
            (BrowserTheme::Lagoon, _) => Rect::new(width - 157., 16., 136., 40.),
            (BrowserTheme::Carbon, _) => Rect::new(width - 169., 13., 156., 32.),
            (BrowserTheme::Canoe, _) => Rect::new(width - 139., 10., 124., 34.),
        };
        let (target, field_height) = match (theme, narrow) {
            (BrowserTheme::Canoe, _) => (width, 32.),
            (_, true) => (311., 37.),
            (BrowserTheme::Lagoon, _) => (505., 40.),
            (BrowserTheme::Carbon, _) => (550., 34.),
        };
        let room = (actions.x - nav.right() - 2. * space::L).max(0.);
        let field_width = room.min(target);
        let x = (nav.right() + actions.x - field_width) / 2.;
        let field = Rect::new(
            x,
            nav.y + (nav.h - field_height) / 2.,
            field_width,
            field_height,
        );
        let corner = if lagoon {
            capsule(field_height)
        } else if narrow {
            10.
        } else {
            9.
        };
        Self {
            theme,
            height,
            narrow,
            action_count,
            first,
            nav,
            actions,
            field,
            corner,
            has_sidebar,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extensions_never_cover_navigation_or_collapse_the_address() {
        for theme in BrowserTheme::ALL {
            for width in 320..=1680 {
                let width = width as f32;
                let sidebar = (theme == BrowserTheme::Lagoon && width >= 900.)
                    .then_some(Rect::new(15., 15., 244., 822.));
                let original = Header::new(theme, width, sidebar);
                let room = original.extension_room();
                if width >= 520. / 1.5 {
                    assert!(room >= space::HUGE);
                }
                if width >= 460. {
                    assert!(
                        room >= space::HUGE
                            + space::XS
                            + crate::little_yukon::small_chrome::SMALL_BAR_BUTTON,
                        "{theme:?} at {width}"
                    );
                }
                for span in [28., room] {
                    if room < span || span < 28. {
                        continue;
                    }
                    let mut header = original;
                    let strip = header.reserve_extensions(span);
                    assert_eq!(header.nav, original.nav);
                    assert_eq!(header.actions, original.actions);
                    assert!(header.nav.right() < header.field.x);
                    assert!(header.field.w >= 96.);
                    assert!(header.field.right() < strip.x);
                    assert!(strip.right() < header.actions.x);
                    if width >= 1360. && span == 28. && theme != BrowserTheme::Canoe {
                        assert_eq!(header.field, original.field);
                    }
                }
            }
        }
    }

    #[test]
    fn reference_widths_and_page_boundaries() {
        for (theme, address, height) in [
            (BrowserTheme::Lagoon, 505., 40.),
            (BrowserTheme::Carbon, 550., 34.),
        ] {
            let panel = (theme == BrowserTheme::Lagoon).then_some(Rect::new(15., 15., 244., 822.));
            let large = Header::new(theme, 1360., panel);
            assert_eq!((large.field.w, large.field.h), (address, height));
            let small = Header::new(theme, 724., None);
            assert_eq!((small.field.w, small.field.h), (311., 37.));
            assert_eq!(small.height, 62.);
        }
        for theme in BrowserTheme::ALL {
            for width in [
                320.,
                520. / 1.5,
                419.,
                420.,
                479.,
                480.,
                500.,
                724.,
                899.,
                900.,
                1360.,
                1680.,
            ] {
                let sidebar = (theme == BrowserTheme::Lagoon && width >= 900.)
                    .then_some(Rect::new(15., 15., 244., 822.));
                let header = Header::new(theme, width, sidebar);
                assert!(header.nav.right() < header.field.x);
                assert!(header.field.right() < header.actions.x);
                assert!(header.actions.right() < width);
                assert!(header.field.w >= 96.);
                assert!(header.nav.x >= header.first);
                for rect in [header.nav, header.actions, header.field] {
                    assert!(rect.y >= 0. && rect.bottom() <= header.height);
                }
            }
        }
    }
}
