use gpui::{Bounds, Pixels};
use yukon_engine::Rect;

pub(super) fn has_area(bounds: Bounds<Pixels>) -> bool {
    f32::from(bounds.size.width) > 0.0 && f32::from(bounds.size.height) > 0.0
}

pub(super) fn hole_radius(points: f32, ui_scale: f32, paint_scale: f32, device_scale: f32) -> f64 {
    let radius = points * ui_scale * paint_scale * device_scale;
    if radius.is_finite() {
        f64::from(radius.max(0.0))
    } else {
        0.0
    }
}

fn float_noise(device_edge: f32) -> f32 {
    device_edge.abs().max(1.0) * 8.0 * f32::EPSILON
}

pub(super) fn covering_frame(bounds: Bounds<Pixels>, scale: f32) -> Option<Rect> {
    let edges = [
        f32::from(bounds.left()) * scale,
        f32::from(bounds.top()) * scale,
        f32::from(bounds.right()) * scale,
        f32::from(bounds.bottom()) * scale,
    ];
    if !edges.iter().all(|edge| edge.is_finite()) || edges[2] <= edges[0] || edges[3] <= edges[1] {
        return None;
    }
    let left = f64::from((edges[0] + float_noise(edges[0])).floor());
    let top = f64::from((edges[1] + float_noise(edges[1])).floor());
    let frame = Rect::new(
        left,
        top,
        f64::from((edges[2] - float_noise(edges[2])).ceil()) - left,
        f64::from((edges[3] - float_noise(edges[3])).ceil()) - top,
    );
    (frame.is_valid() && frame.width > 0.0 && frame.height > 0.0).then_some(frame)
}

pub(super) fn device_frame(bounds: Bounds<Pixels>, scale: f32) -> Option<Rect> {
    let snap = |edge: Pixels| {
        let scaled = f32::from(edge) * scale;
        f64::from((scaled.abs() - 0.5).ceil().copysign(scaled))
    };
    let left = snap(bounds.left());
    let top = snap(bounds.top());
    let frame = Rect::new(
        left,
        top,
        snap(bounds.right()) - left,
        snap(bounds.bottom()) - top,
    );
    (frame.is_valid() && frame.width > 0.0 && frame.height > 0.0).then_some(frame)
}
