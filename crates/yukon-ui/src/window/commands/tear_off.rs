pub const TORN_OFF_GRAB: (f64, f64) = (90.0, 70.0);

pub fn torn_off_frame(
    from: yukon_state::model::Frame,
    at: (f32, f32),
    scale: f32,
) -> yukon_state::model::Frame {
    let scale = f64::from(scale);
    let x = from.x + f64::from(at.0) * scale;
    let y = from.y + from.height - f64::from(at.1) * scale;
    yukon_state::model::Frame::new(
        (x - TORN_OFF_GRAB.0 * scale).round(),
        (y - from.height + TORN_OFF_GRAB.1 * scale).round(),
        from.width,
        from.height,
    )
}

#[cfg(test)]
mod torn_off_tests {
    use super::*;
    use yukon_state::model::Frame;

    #[test]
    fn a_tab_dropped_outside_opens_a_window_whose_grab_offsets_are_root_points_at_the_scale() {
        let from = Frame::new(5000.0, 0.0, 1000.0, 800.0);
        assert_eq!(
            torn_off_frame(from, (700.0, 100.0), 1.5),
            Frame::new(
                5000.0 + 1050.0 - 135.0,
                800.0 - 150.0 - 800.0 + 105.0,
                1000.0,
                800.0
            )
        );
        assert_eq!(
            torn_off_frame(Frame::new(100.0, 200.0, 1000.0, 800.0), (40.0, 60.0), 1.0),
            Frame::new(50.0, 210.0, 1000.0, 800.0)
        );
    }
}
