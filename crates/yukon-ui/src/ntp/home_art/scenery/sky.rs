use super::masks::{HEIGHT, Mask, WIDTH};
use crate::fieldkit::Weather;
use crate::primitives::theme_bridge::hsla;
use crate::scale::px;
use gpui::{
    App, Bounds, Corners, Div, Easing, Pixels, TimedTransformation, Transformation, Window, canvas,
    div, point, prelude::*, size,
};
use std::time::Duration;
use yukon_theme::RgbaColor;
use yukon_theme::layout::home::scenes::{
    AURORA_GREEN, AURORA_VIOLET, MIST, OVERCAST, RAIN, SNOW, Sunlight,
};

pub(super) fn effects(light: Option<Sunlight>, weather: Weather, radius: f32) -> Div {
    div().absolute().inset_0().child(
        canvas(
            |_, _, _| (),
            move |frame, (), window, cx| {
                if !window.is_visible() || frame.intersect(&window.content_mask().bounds).is_empty()
                {
                    return;
                }
                window.with_rounded_clip(frame, Corners::all(px(radius)), |window| {
                    let mut sky = Sky { frame, window, cx };
                    if let Some(sun) = light {
                        sky.sunlight(sun);
                    }
                    match weather {
                        Weather::Rain => sky.precipitation(Mask::Rain, RAIN, [2.4, 1.65]),
                        Weather::Snow => sky.precipitation(Mask::Snow, SNOW, [19., 13.]),
                        Weather::Fog => sky.fog(),
                        Weather::Clouds => sky.clouds(),
                        Weather::Off => {}
                    }
                });
            },
        )
        .size_full(),
    )
}

struct Sky<'a> {
    frame: Bounds<Pixels>,
    window: &'a mut Window,
    cx: &'a App,
}

impl Sky<'_> {
    fn draw(
        &mut self,
        mask: Mask,
        bounds: Bounds<Pixels>,
        color: RgbaColor,
        animation: TimedTransformation,
    ) {
        if let Err(error) = self.window.paint_animated_image_mask(
            bounds,
            mask.image(),
            0,
            animation,
            hsla(color),
            self.cx,
        ) {
            log::debug!("sky layer unavailable: {error}");
        }
    }

    fn bank(
        &mut self,
        mask: Mask,
        color: RgbaColor,
        rect: [f32; 4],
        drift: [f32; 2],
        alpha: [f32; 2],
        seconds: f32,
    ) {
        let [x, y, width, height] = rect;
        let size = self.frame.size;
        let bounds = Bounds::new(
            self.frame.origin + point(size.width * x, size.height * y),
            gpui::size(size.width * width, size.height * height),
        );
        let offset = point(size.width * drift[0], size.height * drift[1]);
        let peak = alpha[0].max(alpha[1]);
        let color = color.with_alpha(color.a * peak);
        let animation = TimedTransformation::new(Duration::from_secs_f32(seconds))
            .from(Transformation::default().with_alpha(alpha[0] / peak))
            .to(Transformation::default()
                .with_translation(offset)
                .with_alpha(alpha[1] / peak))
            .with_easing(Easing::EaseInOut)
            .alternate()
            .with_max_fps(15.);
        self.draw(mask, bounds, color, animation);
    }

    fn sunlight(&mut self, sun: Sunlight) {
        self.bank(
            Mask::Glow,
            sun.glow,
            [0.05, sun.altitude - 0.58, 1.5, 1.16],
            [0., 0.],
            [1., 1.],
            0.,
        );
        if sun.aurora > 0. {
            self.bank(
                Mask::Curtain,
                AURORA_VIOLET.with_alpha(sun.aurora),
                [0.14, -0.15, 1.05, 0.6],
                [-0.043, 0.056],
                [0.28, 0.48],
                22.,
            );
            self.bank(
                Mask::Curtain,
                AURORA_GREEN.with_alpha(sun.aurora),
                [0.065, -0.09, 0.97, 0.57],
                [0.058, 0.018],
                [0.71, 0.47],
                15.,
            );
            self.bank(
                Mask::Curtain,
                AURORA_GREEN.with_alpha(sun.aurora),
                [0.34, -0.018, 0.8, 0.51],
                [-0.047, -0.028],
                [0.39, 0.65],
                18.,
            );
        }
    }

    fn fog(&mut self) {
        self.bank(
            Mask::Mist,
            MIST,
            [-0.26, 0.21, 1.42, 0.59],
            [0.18, 0.038],
            [0.34, 0.18],
            31.,
        );
        self.bank(
            Mask::Mist,
            MIST,
            [0.04, 0.33, 1.3, 0.71],
            [-0.24, -0.033],
            [0.32, 0.52],
            42.,
        );
        self.bank(
            Mask::Mist,
            SNOW,
            [-0.41, 0.56, 1.36, 0.52],
            [0.26, 0.013],
            [0.31, 0.42],
            27.,
        );
    }

    fn clouds(&mut self) {
        self.bank(
            Mask::Cloud,
            OVERCAST,
            [0.27, -0.084, 0.86, 0.45],
            [-0.16, 0.024],
            [0.39, 0.29],
            52.,
        );
        self.bank(
            Mask::Cloud,
            SNOW,
            [0.27, -0.12, 0.86, 0.45],
            [-0.16, 0.024],
            [0.62, 0.42],
            52.,
        );
        self.bank(
            Mask::Cloud,
            SNOW,
            [-0.28, 0.003, 0.92, 0.31],
            [0.29, -0.023],
            [0.42, 0.51],
            61.,
        );
        self.bank(
            Mask::Cloud,
            MIST,
            [0.55, 0.12, 0.62, 0.28],
            [-0.28, -0.026],
            [0.48, 0.23],
            42.,
        );
    }

    fn precipitation(&mut self, mask: Mask, color: RgbaColor, periods: [f32; 2]) {
        let step =
            (self.frame.size.width / WIDTH as f32).max(self.frame.size.height / HEIGHT as f32);
        let strength = if mask == Mask::Rain { 0.68 } else { 1. };
        for (z, alpha, period) in [(1., 0.47, periods[0]), (1.33, 0.83, periods[1])] {
            let unit = step * z;
            let width = unit * WIDTH as f32;
            let height = unit * HEIGHT as f32;
            let wind = unit * mask.wind() as f32;
            let origin = self.frame.origin
                + point(
                    (self.frame.size.width - width) * 0.38,
                    (self.frame.size.height - height) * 0.63 - height,
                );
            let bounds = Bounds::new(origin, size(width + wind, height * 2.));
            let animation = TimedTransformation::new(Duration::from_secs_f32(period))
                .to(Transformation::default().with_translation(point(-wind, height)))
                .with_max_fps(24.);
            self.draw(mask, bounds, color.with_alpha(alpha * strength), animation);
        }
    }
}
