//! The look every screen shares: its colours, and the landscape the pet stands in. Day in light
//! windows, night in dark ones.

/// Red, green and blue.
pub type Paint = [u8; 3];

const fn hex(value: u32) -> Paint {
    [(value >> 16) as u8, (value >> 8) as u8, value as u8]
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Garden {
    /// Behind everything.
    pub ground: Paint,
    /// Behind a group of rows, and a bubble.
    pub panel: Paint,
    /// Behind something inside a panel, and the lines between rows.
    pub soft: Paint,
    pub ink: Paint,
    pub muted: Paint,
    pub accent: Paint,
    pub on_accent: Paint,
    pub danger: Paint,
    pub sky: Paint,
    pub far_hill: Paint,
    pub near_hill: Paint,
    /// Sun or moon.
    pub orb: Paint,
}

pub const DAY: Garden = Garden {
    ground: hex(0xfff7f2),
    panel: hex(0xffffff),
    soft: hex(0xfbe6da),
    ink: hex(0x3d1c18),
    muted: hex(0x7a5148),
    accent: hex(0xb34a29),
    on_accent: hex(0xffffff),
    danger: hex(0xa31f3a),
    sky: hex(0xffe6d5),
    far_hill: hex(0xfbcda9),
    near_hill: hex(0xa84f33),
    orb: hex(0xffb84d),
};

pub const NIGHT: Garden = Garden {
    ground: hex(0x1f1519),
    panel: hex(0x35252b),
    soft: hex(0x48343a),
    ink: hex(0xfdeee6),
    muted: hex(0xd3b6ad),
    accent: hex(0xf5a282),
    on_accent: hex(0x2b1210),
    danger: hex(0xff9f9f),
    sky: hex(0x2c1c33),
    far_hill: hex(0x4a2a3d),
    near_hill: hex(0x6e3433),
    orb: hex(0xffe3c4),
};

pub const fn garden(dark: bool) -> &'static Garden {
    if dark { &NIGHT } else { &DAY }
}

fn css([r, g, b]: Paint) -> String {
    format!("#{r:02x}{g:02x}{b:02x}")
}

fn svg([x, y, w, h]: [f64; 4], scale: f64, inside: &str) -> Picture {
    let size = [w * scale, h * scale];
    Picture {
        svg: format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{}\" height=\"{}\" \
             viewBox=\"{x} {y} {w} {h}\">{inside}</svg>",
            size[0], size[1]
        ),
        size,
    }
}

/// A part of the landscape, over nothing.
#[derive(Clone, Debug)]
pub struct Picture {
    pub svg: String,
    pub size: [f64; 2],
}

/// The hills, the far one and the near one, this wide and as if the whole were at least this
/// tall. They stand on the bottom of the landscape. In a very wide window they get longer, not
/// higher, so that the sky stays in sight.
pub fn hills(dark: bool, width: f64, tall: f64) -> [Picture; 2] {
    let colours = garden(dark);
    let scale = (width / 760.0).max(tall / 240.0).max(0.01);
    let high = scale.min((tall / 240.0).max(1.4)) / scale;
    let hill = |top: f64, line: &str, paint: Paint| {
        let shape = format!(
            "<path transform=\"scale(1 {high})\" d=\"{line}V240H0z\" fill=\"{}\"/>",
            css(paint)
        );
        svg(
            [0.0, top * high, 760.0, (240.0 - top) * high],
            scale,
            &shape,
        )
    };
    [
        hill(
            115.0,
            "M0 170C120 110 240 120 360 160S620 120 760 150",
            colours.far_hill,
        ),
        hill(
            170.0,
            "M0 196C160 168 330 178 460 190S680 186 760 176",
            colours.near_hill,
        ),
    ]
}

/// The sun, or the moon.
pub fn orb(dark: bool) -> Picture {
    let colours = garden(dark);
    let shape = if dark {
        // A circle without the part another one covers.
        "<path d=\"M21.49 0.13A24 24 0 1 0 45.57 34.53A21 21 0 0 1 21.49 0.13z\""
    } else {
        "<circle cx=\"24\" cy=\"24\" r=\"24\""
    };
    let inside = format!("{shape} fill=\"{}\"/>", css(colours.orb));
    svg([0.0, 0.0, 48.0, 48.0], 1.35, &inside)
}

pub fn cloud(scale: f64) -> Picture {
    let shape = "<path d=\"M0 30a16 16 0 0 1 30-8 20 20 0 0 1 36 8z\" fill=\"#ffffff\"/>";
    svg([0.0, 8.0, 68.0, 22.0], scale, shape)
}

/// Where the stars are, as parts of the sky's width and in points from its top.
pub const STARS: [[f64; 2]; 9] = [
    [0.05, 92.0],
    [0.16, 54.0],
    [0.25, 118.0],
    [0.36, 40.0],
    [0.47, 95.0],
    [0.56, 48.0],
    [0.66, 122.0],
    [0.71, 62.0],
    [0.93, 44.0],
];

/// A step of the guide, 30 by 32: a seed until it is reached, then a plant.
pub fn sprout(grown: bool) -> &'static str {
    if grown {
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"30\" height=\"32\" viewBox=\"0 0 30 32\">\
         <path d=\"M15 32V14\" stroke=\"#3f7f3a\" stroke-width=\"3\" stroke-linecap=\"round\"/>\
         <path d=\"M15 18C6 18 3 12 3 6c8 0 12 5 12 12z\" fill=\"#b7e39f\"/>\
         <path d=\"M15 14c0-7 4-11 12-12 0 8-4 12-12 12z\" fill=\"#e3f5c9\"/></svg>"
    } else {
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"30\" height=\"32\" viewBox=\"0 0 30 32\">\
         <path d=\"M5 32c0-6 5-8 10-8s10 2 10 8z\" fill=\"#eab590\"/></svg>"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// As WCAG 2.
    fn contrast(one: Paint, other: Paint) -> f64 {
        let light = |paint: Paint| {
            let [r, g, b] = paint.map(|part| {
                let part = f64::from(part) / 255.0;
                if part <= 0.04045 {
                    part / 12.92
                } else {
                    ((part + 0.055) / 1.055).powf(2.4)
                }
            });
            0.2126 * r + 0.7152 * g + 0.0722 * b + 0.05
        };
        let (one, other) = (light(one), light(other));
        one.max(other) / one.min(other)
    }

    #[test]
    fn every_word_can_be_read_by_day_and_by_night() {
        for dark in [false, true] {
            let g = garden(dark);
            for (what, letters, behind) in [
                ("ink on ground", g.ink, g.ground),
                ("ink on panel", g.ink, g.panel),
                ("ink on soft", g.ink, g.soft),
                ("ink on sky", g.ink, g.sky),
                ("muted on ground", g.muted, g.ground),
                ("muted on panel", g.muted, g.panel),
                ("muted on soft", g.muted, g.soft),
                ("on accent", g.on_accent, g.accent),
                ("danger on panel", g.danger, g.panel),
                ("steps on the hill", [255; 3], g.near_hill),
            ] {
                let found = contrast(letters, behind);
                assert!(found >= 4.5, "{what}, dark {dark}: {found:.2}");
            }
        }
    }

    #[test]
    fn wide_hills_leave_the_sky_in_sight() {
        let [far, _] = hills(true, 2300.0, 330.0);
        assert!((far.size[0] - 2300.0).abs() < 1.0);
        assert!(far.size[1] < 180.0, "{:?}", far.size);
    }

    #[test]
    fn the_hills_are_wide_enough_and_stand_on_the_bottom() {
        for [width, tall] in [[760.0, 0.0], [216.0, 90.0], [1500.0, 0.0]] {
            for hill in hills(true, width, tall) {
                assert!(hill.size[0] >= width - 1e-6, "{:?}", hill.size);
                assert!(hill.svg.contains("V240H0z"));
            }
        }
        let [far, near] = hills(false, 760.0, 0.0);
        assert!(far.size[1] > near.size[1]);
    }
}
