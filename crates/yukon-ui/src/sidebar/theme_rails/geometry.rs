#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Page {
    Web,
    Internal,
    Home,
    PrivateHome,
}

#[derive(Clone, Copy, PartialEq)]
pub(super) struct Shelf {
    page: Page,
    pub overview: bool,
    pub narrow: bool,
    pub small: bool,
    pub address: f32,
    pub width: f32,
    pub height: f32,
    pub left: f32,
    pub bottom: f32,
    pub corner: f32,
    pub controls: f32,
    pub spacing: f32,
    pub inactive: f32,
    pub icon: f32,
    pub row: f32,
    pub side: f32,
    pub gutter: f32,
    pub visible: f32,
}

impl Shelf {
    pub fn private_home(self) -> bool {
        self.page == Page::PrivateHome
    }
    pub fn reload(self) -> bool {
        !self.narrow && matches!(self.page, Page::Web | Page::Internal)
    }
    pub fn centered(self) -> bool {
        !self.narrow && matches!(self.page, Page::Home | Page::Internal)
    }

    pub fn fit(width: f32, narrow: bool, page: Page, count: usize) -> Self {
        let private_home = page == Page::PrivateHome;
        let overview = !private_home || count > 1;
        let home = matches!(page, Page::Home | Page::PrivateHome);
        let centered = !narrow && matches!(page, Page::Home | Page::Internal);
        let small = width < 420.;
        let controls = if small { 30. } else { 40. };
        let side = if small {
            3.
        } else if narrow {
            9.
        } else {
            13.
        };
        let gutter = if small {
            2.
        } else if narrow {
            10.
        } else {
            14.
        };
        let reload = !narrow && !home;
        let spacing = if narrow { 0. } else { 7. };
        let inactive = if narrow { controls } else { 38. };
        let framing = 2. * (1. + side + gutter)
            + if narrow { 0. } else { 18. }
            + controls * (3 + usize::from(reload) + usize::from(overview)) as f32;
        let room = (width - 2. * if small { 4. } else { 12. } - framing).max(0.);
        let address = room.min(if private_home {
            yukon_theme::layout::session_pages::PRIVATE_TAB_WIDTH
        } else if narrow {
            237.
        } else if centered {
            225.
        } else {
            366.
        });
        let cap = if private_home {
            2
        } else if narrow {
            3
        } else {
            16
        };
        let others = count.saturating_sub(1).min(cap) as f32;
        let visible = (address + others * (inactive + spacing)).min(room);
        let shelf = framing + visible;
        Self {
            page,
            narrow,
            overview,
            small,
            width: shelf,
            height: if private_home {
                55.
            } else if narrow {
                51.
            } else {
                58.
            },
            bottom: if private_home {
                if narrow { 9. } else { 25. }
            } else if home {
                27.
            } else if narrow {
                10.
            } else {
                11.
            },
            corner: if private_home {
                30.
            } else if narrow {
                26.
            } else {
                34.
            },
            left: (width - shelf) / 2.,
            icon: if narrow { 19. } else { 20. },
            row: if narrow { 36. } else { 38. },
            address,
            controls,
            spacing,
            inactive,
            side,
            gutter,
            visible,
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct Rail {
    pub narrow: bool,
    pub width: f32,
    pub top: f32,
    pub gap: f32,
    pub row: f32,
    pub corner: f32,
    pub icon: f32,
    pub button: f32,
    pub plus: f32,
    pub tools: f32,
    pub avatar: f32,
    pub bottom: f32,
    pub actions: RailActions,
    pub list_height: f32,
}

#[derive(Clone, Copy)]
pub(super) struct RailActions {
    pub history: bool,
    pub settings: bool,
    pub bookmarks: bool,
}

impl Rail {
    pub fn fit(width: f32, top: f32, height: f32, narrow: bool, count: usize) -> Self {
        let gap = if height < 530. {
            7.
        } else if narrow {
            22.
        } else {
            18.
        };
        let row = if narrow { 37. } else { 42. };
        let button = if narrow { 25. } else { 33. };
        let plus = if narrow { 25. } else { 40. };
        let tools = if narrow { 25. } else { 27. };
        let avatar = if narrow { 28. } else { 32. };
        let top = top + if narrow { 10. } else { 0. };
        let bottom = if narrow { 26. } else { 25. };
        let history = height >= 390.;
        let settings = !narrow && height >= 450.;
        let bookmarks = height >= 360.;
        let actions = [history, settings, bookmarks]
            .into_iter()
            .filter(|v| *v)
            .count();
        let overhead = top
            + bottom
            + avatar
            + (tools + gap) * actions as f32
            + button
            + plus
            + 4. * gap
            + if narrow { 0. } else { 2. + gap };
        let content = count as f32 * row + count.saturating_sub(1) as f32 * gap;
        Self {
            narrow,
            width,
            top,
            gap,
            row,
            corner: if narrow { 9. } else { 11. },
            icon: if narrow { 18. } else { 20. },
            button,
            plus,
            tools,
            avatar,
            bottom,
            actions: RailActions {
                history,
                settings,
                bookmarks,
            },
            list_height: content.min((height - overhead).max(0.)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shelf_stays_below_the_page_and_keeps_the_address_in_view() {
        for (width, narrow, bottom, address, expected) in [
            (1360., false, 79., 366., 820.),
            (724., true, 69., 237., 557.),
        ] {
            let shelf = Shelf::fit(width, narrow, Page::Web, 5);
            assert_eq!(shelf.width, expected);
            assert_eq!(shelf.address, address);
            assert_eq!(2. * shelf.left + shelf.width, width);
            assert!(shelf.bottom + shelf.height < bottom);
        }
        assert_eq!(Shelf::fit(1360., false, Page::Home, 5).bottom, 27.);
    }

    #[test]
    fn internal_pages_keep_reload_and_center_the_short_address() {
        let shelf = Shelf::fit(1360., false, Page::Internal, 5);
        assert!(shelf.reload() && shelf.centered());
        assert_eq!(shelf.address, 225.);
        assert_eq!(shelf.width, 679.);
        assert_eq!(shelf.bottom, 11.);
        let narrow = Shelf::fit(724., true, Page::Internal, 5);
        assert!(!narrow.centered());
        assert_eq!(narrow.address, 237.);
    }

    #[test]
    fn private_shelf_expands_for_more_tabs() {
        let single = Shelf::fit(1360., false, Page::PrivateHome, 1);
        assert!(!single.overview && !single.reload());
        assert_eq!(single.visible, single.address);
        assert_eq!(single.width, 448.);
        let many = Shelf::fit(1360., false, Page::PrivateHome, 9);
        assert!(many.overview && !many.reload());
        assert!(many.visible > single.visible);
        assert_eq!(many.bottom, 25.);
        assert_eq!(many.height, 55.);
    }

    #[test]
    fn large_sessions_leave_controls_accessible() {
        for width in [320., 414., 724., 900., 1360., 1680.] {
            for page in [Page::Web, Page::Internal, Page::Home, Page::PrivateHome] {
                let shelf = Shelf::fit(width, width < 900., page, 100);
                assert!(shelf.left >= 4. && shelf.width <= width - 8.);
                assert!(shelf.address >= 130. && shelf.address <= shelf.visible);
            }
        }
        let rail = Rail::fit(66., 58., 852., false, 5);
        assert_eq!(rail.top + rail.button + rail.gap * 2. + 2., 129.);
        assert_eq!(rail.list_height, 282.);
        let many = Rail::fit(66., 58., 852., false, 100);
        let footer = 3. * many.tools + many.avatar + many.bottom;
        let header = many.top + many.button + 2.;
        let gaps = 8. * many.gap;
        assert_eq!(header + gaps + many.list_height + many.plus + footer, 852.);
    }
}
