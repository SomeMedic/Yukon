use super::NtpGeometry;
use crate::window::layout::Rect;
use yukon_theme::BrowserTheme;

use yukon_theme::layout::home::{HomeLayout, LAGOON_CENTER_SHIFT, LAGOON_RAIL_BREAKPOINT};

pub(super) fn geometry(theme: BrowserTheme, page: Rect) -> NtpGeometry {
    let width = page.w.max(0.0);
    let height = page.h.max(0.0);
    let margin = (width * 0.05).min(18.0);
    let layout = HomeLayout::of(theme);
    let w = layout.width.min((width - 2.0 * margin).max(0.0));
    let h = layout.height.min(height);
    let center = (width - w) / 2.0;
    let left = match layout.leading {
        Some(leading) => center.min(leading),
        None if width >= LAGOON_RAIL_BREAKPOINT => center - LAGOON_CENTER_SHIFT,
        None => center,
    };
    let header = layout.heading;
    let gap = layout.heading_gap;
    let top = (layout.top * (height / 700.0).min(1.0))
        .max(header + gap)
        .min((height - h).max(0.0));
    let x = page.x + left;
    let y = page.y + top;
    NtpGeometry {
        bar: Rect::new(x, y, w, h),
        mark: Rect::new(
            x,
            (y - gap - header).max(page.y),
            w,
            (top - gap).clamp(0.0, header),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_tab_search_matches_the_six_approved_desktop_frames() {
        for (theme, page, bar) in [
            (
                BrowserTheme::Lagoon,
                Rect::new(273.0, 68.0, 1072.0, 769.0),
                Rect::new(494.5, 349.0, 614.0, 62.0),
            ),
            (
                BrowserTheme::Carbon,
                Rect::new(66.0, 58.0, 1284.0, 784.0),
                Rect::new(220.0, 321.0, 564.0, 57.0),
            ),
            (
                BrowserTheme::Canoe,
                Rect::new(12.0, 54.0, 1336.0, 719.0),
                Rect::new(112.0, 230.0, 540.0, 60.0),
            ),
        ] {
            assert_eq!(geometry(theme, page).bar, bar);
        }
    }

    #[test]
    fn header_and_input_stay_in_their_pane_on_resize() {
        for theme in BrowserTheme::ALL {
            for (w, h) in [
                (700.0, 785.0),
                (659.0, 842.0),
                (280.0, 180.0),
                (30.0, 15.0),
                (0.0, 0.0),
            ] {
                let page = Rect::new(17.0, 35.0, w, h);
                let NtpGeometry { bar, mark } = geometry(theme, page);
                assert!(mark.bottom() <= bar.y);
                for rect in [mark, bar] {
                    assert!(rect.x >= page.x && rect.y >= page.y);
                    assert!(rect.right() <= page.right() && rect.bottom() <= page.bottom());
                }
            }
        }
    }
}
