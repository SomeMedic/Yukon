use crate::RgbaColor;

pub const AURORA_GREEN: RgbaColor = RgbaColor::hex(0x64ffce);
pub const AURORA_VIOLET: RgbaColor = RgbaColor::hex(0x9e8dff);
pub const RAIN: RgbaColor = RgbaColor::hex(0xc5eaff);
pub const SNOW: RgbaColor = RgbaColor::hex(0xf6fcff);
pub const MIST: RgbaColor = RgbaColor::hex(0xd0e1ec);
pub const OVERCAST: RgbaColor = RgbaColor::hex(0x334f70);
pub const SNOW_HAZE: RgbaColor = MIST.with_alpha(0.06);
pub const FOG: [RgbaColor; 2] = [MIST.with_alpha(0.025), MIST.with_alpha(0.22)];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sunlight {
    pub night: f32,
    pub zenith: RgbaColor,
    pub horizon: RgbaColor,
    pub glow: RgbaColor,
    pub altitude: f32,
    pub aurora: f32,
}

const NIGHT: Sunlight = Sunlight {
    night: 1.,
    zenith: RgbaColor::hexa(0x1013443a),
    horizon: RgbaColor::hexa(0x02294e29),
    glow: RgbaColor::hexa(0x7faffc32),
    altitude: 0.21,
    aurora: 0.,
};

const AURORA: Sunlight = Sunlight {
    zenith: RgbaColor::hexa(0x1020453e),
    horizon: RgbaColor::hexa(0x00454822),
    glow: RgbaColor::hexa(0x54fcd232),
    aurora: 1.,
    ..NIGHT
};

const DAWN: Sunlight = Sunlight {
    night: 0.67,
    zenith: RgbaColor::hexa(0x625ca667),
    horizon: RgbaColor::hexa(0xff9a7325),
    glow: RgbaColor::hexa(0xffac8aa1),
    altitude: 0.45,
    aurora: 0.,
};

const MORNING: Sunlight = Sunlight {
    night: 0.,
    zenith: RgbaColor::hexa(0x83cfeb2e),
    horizon: RgbaColor::hexa(0xffca7416),
    glow: RgbaColor::hexa(0xffdb9c79),
    altitude: 0.28,
    aurora: 0.,
};

const DAY: Sunlight = Sunlight {
    night: 0.,
    zenith: RgbaColor::hexa(0x309fff16),
    horizon: RgbaColor::hexa(0x07d0c908),
    glow: RgbaColor::hexa(0xd3faff35),
    altitude: 0.06,
    aurora: 0.,
};

const SUNSET: Sunlight = Sunlight {
    night: 0.27,
    zenith: RgbaColor::hexa(0x79275366),
    horizon: RgbaColor::hexa(0xff80383f),
    glow: RgbaColor::hexa(0xff994aba),
    altitude: 0.47,
    aurora: 0.,
};

const SKY: [(u16, Sunlight); 10] = [
    (90, AURORA),
    (180, AURORA),
    (265, NIGHT),
    (345, DAWN),
    (480, MORNING),
    (780, DAY),
    (975, DAY),
    (1110, SUNSET),
    (1305, NIGHT),
    (1395, NIGHT),
];

pub fn sunlight(minute: u16) -> Sunlight {
    let minute = minute % 1440;
    let minute = if minute < SKY[0].0 {
        minute + 1440
    } else {
        minute
    };
    let i = SKY.partition_point(|(start, _)| *start <= minute);
    let (a, from) = SKY[i - 1];
    let (b, to) = SKY.get(i).copied().unwrap_or((1440 + SKY[0].0, SKY[0].1));
    let t = f32::from(minute - a) / f32::from(b - a);
    let t = t * t * (3. - 2. * t);
    let mix = |x: f32, y: f32| x + (y - x) * t;
    Sunlight {
        night: mix(from.night, to.night),
        zenith: from.zenith.mix(to.zenith, t),
        horizon: from.horizon.mix(to.horizon, t),
        glow: from.glow.mix(to.glow, t),
        altitude: mix(from.altitude, to.altitude),
        aurora: mix(from.aurora, to.aurora),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clock_cycles_through_all_six_skies_without_a_midnight_jump() {
        for (minute, expected) in SKY {
            assert_eq!(sunlight(minute), expected);
        }
        for minute in 0..1440 {
            let current = sunlight(minute);
            let next = sunlight(minute + 1);
            assert_eq!(current, sunlight(minute + 1440));
            for (a, b) in [
                (current.night, next.night),
                (current.aurora, next.aurora),
                (current.altitude, next.altitude),
            ] {
                assert!((0.0..=1.0).contains(&a));
                assert!((a - b).abs() < 0.02);
            }
            assert!(current.zenith.distance(next.zenith) < 0.02);
            assert!(current.horizon.distance(next.horizon) < 0.02);
            assert!(current.glow.distance(next.glow) < 0.02);
        }
    }
}
