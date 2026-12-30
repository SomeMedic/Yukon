mod masks;
mod sky;

use chrono::{Local, Timelike};
use gpui::{AnyElement, App, Div, Window, div, linear_color_stop, linear_gradient, prelude::*};
use yukon_theme::layout::home::CARBON_RADIUS;
use yukon_theme::layout::home::scenes::{FOG, OVERCAST, SNOW_HAZE, Sunlight, sunlight};
use yukon_theme::{BrowserTheme, RgbaColor};

use crate::fieldkit::Weather;
use crate::ntp::home_clock;
use crate::primitives::theme_bridge::hsla;
use crate::scale::px;
use crate::wallpaper;
use crate::window::chrome::Chrome;

pub(crate) fn scene_backdrop(c: &Chrome, theme: BrowserTheme) -> AnyElement {
    let scene = Scene::for_home(c);
    if scene.light.is_none() && scene.weather == Weather::Off {
        return super::home_backdrop(theme, c.p.dark);
    }
    Scenery { theme, scene }.into_any_element()
}

pub(crate) fn scene_dark(c: &Chrome) -> bool {
    Scene::for_home(c)
        .light
        .map_or(c.look.p.dark, |light| light.night >= 0.5)
}

pub(crate) fn scene_palette(c: &Chrome) -> crate::look::Palette {
    let mut p = *c.p;
    if p.browser_theme != BrowserTheme::Lagoon && Scene::for_home(c).light.is_some() {
        p.dark = scene_dark(c);
        let colors = p.browser_theme.colors(p.dark);
        p.text = hsla(colors.text);
        p.text_secondary = hsla(colors.secondary);
    }
    p
}

#[derive(IntoElement)]
struct Scenery {
    theme: BrowserTheme,
    scene: Scene,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Scene {
    dark: bool,
    light: Option<Sunlight>,
    weather: Weather,
    local_clock: bool,
}

impl Scene {
    fn for_home(c: &Chrome) -> Self {
        *c.memo.scenery.get_or_init(|| {
            let atmosphere = c.host.atmosphere(&c.window.profile_id);
            Self::new(
                c.look.p.dark,
                c.memo.custom_wallpaper,
                atmosphere,
                c.host.landscape_minute(),
                || {
                    let now = Local::now();
                    (now.hour() * 60 + now.minute()) as u16
                },
            )
        })
    }

    fn new(
        dark: bool,
        custom: bool,
        settings: crate::fieldkit::Atmosphere,
        minute: Option<u16>,
        clock: impl FnOnce() -> u16,
    ) -> Self {
        let dynamic = settings.dynamic && !custom;
        Self {
            dark,
            light: dynamic.then(|| sunlight(minute.unwrap_or_else(clock))),
            weather: settings.weather,
            local_clock: dynamic && minute.is_none(),
        }
    }

    fn player_dark(self, opposite_custom: bool) -> bool {
        match self.light {
            Some(sky) if !opposite_custom => sky.night >= 0.5,
            _ => self.dark,
        }
    }

    pub(in crate::ntp) fn ticks(c: &Chrome) -> bool {
        Self::for_home(c).local_clock
    }

    pub(in crate::ntp) fn active(c: &Chrome) -> bool {
        let scene = Self::for_home(c);
        scene.light.is_some() || scene.weather != Weather::Off
    }
}

impl RenderOnce for Scenery {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Self { theme, scene } = self;
        if scene.local_clock {
            home_clock::watch_minutes("ntp-landscape-minute", window, cx);
        }
        let player_dark = scene.player_dark(wallpaper::has_custom(theme, !scene.dark, cx));
        let night = scene
            .light
            .map_or(f32::from(scene.dark), |light| light.night);
        let radius = if theme == BrowserTheme::Carbon {
            CARBON_RADIUS
        } else {
            0.
        };
        super::background(theme, player_dark, night)
            .when_some(scene.light, |root, sun| {
                root.child(wash(radius, sun.zenith, sun.horizon))
            })
            .when_some(storm(scene.weather, night), |root, [top, bottom]| {
                root.child(wash(radius, top, bottom))
            })
            .child(sky::effects(scene.light, scene.weather, radius))
    }
}

fn storm(weather: Weather, night: f32) -> Option<[RgbaColor; 2]> {
    let overcast = |a: f32| OVERCAST.with_alpha(a * (1. - night * 0.6));
    match weather {
        Weather::Off => None,
        Weather::Rain => Some([overcast(0.36), overcast(0.16)]),
        Weather::Snow => Some([overcast(0.23), SNOW_HAZE]),
        Weather::Fog => Some(FOG),
        Weather::Clouds => Some([overcast(0.32), overcast(0.)]),
    }
}

fn wash(radius: f32, near: RgbaColor, far: RgbaColor) -> Div {
    div()
        .absolute()
        .inset_0()
        .rounded(px(radius))
        .bg(linear_gradient(
            180.,
            linear_color_stop(hsla(near), 0.),
            linear_color_stop(hsla(far), 1.),
        ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manual_weather_and_clock_are_independent_and_custom_images_are_never_substituted() {
        for dark in [false, true] {
            for weather in [
                Weather::Off,
                Weather::Rain,
                Weather::Snow,
                Weather::Fog,
                Weather::Clouds,
            ] {
                let mut settings = crate::fieldkit::Atmosphere {
                    weather,
                    ..Default::default()
                };
                let original = Scene {
                    dark,
                    light: None,
                    weather,
                    local_clock: false,
                };
                assert_eq!(
                    Scene::new(dark, false, settings, None, || unreachable!()),
                    original
                );
                settings.dynamic = true;
                assert_eq!(
                    Scene::new(dark, true, settings, None, || unreachable!()),
                    original
                );
                let opposite = if dark { 780 } else { 90 };
                let stock = Scene::new(dark, false, settings, None, || opposite);
                assert!(stock.local_clock);
                assert_eq!(stock.player_dark(false), !dark);
                assert_eq!(stock.player_dark(true), dark);
                assert_eq!(stock.light, Some(sunlight(opposite)));
                let fixed = Scene::new(dark, false, settings, Some(opposite), || unreachable!());
                assert_eq!(
                    fixed,
                    Scene {
                        local_clock: false,
                        ..stock
                    }
                );
                assert_eq!(
                    Scene::new(dark, true, settings, Some(opposite), || unreachable!()),
                    original
                );
            }
        }
    }

    #[gpui::test]
    fn switching_appearance_keeps_local_gifs_in_their_own_slots(cx: &mut gpui::TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("Wallpapers");
        std::fs::create_dir(&root).unwrap();
        let files = [
            (BrowserTheme::Lagoon, false, "tide.media"),
            (BrowserTheme::Carbon, true, "ink.media"),
            (BrowserTheme::Canoe, false, "paddle.media"),
        ];
        let still = image::RgbaImage::from_pixel(8, 4, image::Rgba([8, 18, 30, 255]));
        for (_, _, name) in files {
            still
                .save_with_format(root.join(name), image::ImageFormat::Gif)
                .unwrap();
        }
        cx.update(|cx| wallpaper::install(cx, dir.path()));
        cx.run_until_parked();
        let settings = crate::fieldkit::Atmosphere {
            dynamic: true,
            weather: Weather::Rain,
            ..Default::default()
        };
        for (theme, custom_dark, name) in files {
            for dark in [custom_dark, !custom_dark, custom_dark] {
                let custom = cx.update(|cx| wallpaper::has_custom(theme, dark, cx));
                assert_eq!(custom, dark == custom_dark);
                let minute = if custom_dark { 90 } else { 780 };
                let scene = Scene::new(dark, custom, settings, Some(minute), || unreachable!());
                assert_eq!(scene.light.is_none(), custom);
                assert_eq!(scene.weather, Weather::Rain);
                assert_eq!(scene.player_dark(!custom), dark);
            }
            let bytes = std::fs::read(root.join(name)).unwrap();
            assert_eq!(image::load_from_memory(&bytes).unwrap().to_rgba8(), still);
        }
    }

    struct SkyOnly;

    impl gpui::Render for SkyOnly {
        fn render(&mut self, _: &mut Window, _: &mut gpui::Context<Self>) -> impl IntoElement {
            div().size_full().child(sky::effects(
                Some(sunlight(90)),
                Weather::Snow,
                CARBON_RADIUS,
            ))
        }
    }

    #[gpui::test]
    fn hidden_or_reduced_motion_skies_need_no_animation_and_no_view_callbacks(
        cx: &mut gpui::TestAppContext,
    ) {
        use gpui::{AppContext as _, WindowVisibility};
        let handle: gpui::AnyWindowHandle = cx.add_window(|_, _| SkyOnly).into();
        let demand = |cx: &mut gpui::TestAppContext| {
            cx.update_window(handle, |_, window, cx| {
                window.refresh();
                window.draw(cx).clear(cx);
                let frames = window.pending_frame_demand();
                (frames.scene_animation, frames.next_frame_callbacks)
            })
            .unwrap()
        };
        cx.update(|cx| cx.set_reduce_motion(false));
        assert_eq!(demand(cx), (true, 0));
        cx.update(|cx| cx.set_reduce_motion(true));
        assert_eq!(demand(cx), (false, 0));
        cx.simulate_window_visibility_change(handle, WindowVisibility::Hidden);
        cx.update(|cx| cx.set_reduce_motion(false));
        assert_eq!(demand(cx), (false, 0));
        cx.simulate_window_visibility_change(handle, WindowVisibility::Visible);
        assert_eq!(demand(cx), (true, 0));
    }
}
