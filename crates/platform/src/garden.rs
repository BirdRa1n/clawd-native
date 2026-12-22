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

/// The hills, filling `size` from the bottom, over nothing: the sky is the screen's own. With
/// `sky`, also the sun and clouds, or the moon and stars.
pub fn landscape(dark: bool, [width, height]: [f64; 2], sky: bool) -> String {
    const WHOLE: [f64; 2] = [760.0, 240.0];
    let colours = garden(dark);
    // As large as needed to leave no gap, cut at the top and the sides.
    let scale = (width / WHOLE[0]).max(height / WHOLE[1]).max(0.01);
    let (w, h) = (width / scale, height / scale);
    let (x, y) = ((WHOLE[0] - w) / 2.0, WHOLE[1] - h);
    let above = match (sky, dark) {
        (false, _) => String::new(),
        (true, true) => {
            const STARS: [[u32; 2]; 7] = [
                [120, 40],
                [190, 85],
                [270, 30],
                [360, 70],
                [470, 36],
                [540, 88],
                [700, 30],
            ];
            let stars = STARS.map(|[x, y]| {
                format!("<circle cx=\"{x}\" cy=\"{y}\" r=\"1.6\" fill=\"#f3ecd0\"/>")
            });
            format!(
                "{}<circle cx=\"590\" cy=\"62\" r=\"24\" fill=\"{}\"/>\
                 <circle cx=\"600\" cy=\"55\" r=\"21\" fill=\"{}\"/>",
                stars.concat(),
                css(colours.orb),
                css(colours.sky)
            )
        }
        (true, false) => format!(
            "<path d=\"M150 62a16 16 0 0 1 30-8 20 20 0 0 1 36 8zM440 44a14 14 0 0 1 26-6 18 18 0 \
             0 1 32 6z\" fill=\"#ffffff\"/><circle cx=\"590\" cy=\"62\" r=\"24\" fill=\"{}\"/>",
            css(colours.orb)
        ),
    };
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{width}\" height=\"{height}\" \
         viewBox=\"{x} {y} {w} {h}\">{above}\
         <path d=\"M0 170C120 110 240 120 360 160S620 120 760 150V240H0z\" fill=\"{}\"/>\
         <path d=\"M0 196C160 168 330 178 460 190S680 186 760 176V240H0z\" fill=\"{}\"/></svg>",
        css(colours.far_hill),
        css(colours.near_hill)
    )
}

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
    fn the_landscape_fills_any_size_from_the_bottom() {
        for size in [[760.0, 330.0], [216.0, 90.0], [1500.0, 236.0]] {
            let svg = landscape(true, size, true);
            let view = svg.split("viewBox=\"").nth(1).unwrap();
            let view: Vec<f64> = (view.split('"').next().unwrap().split(' '))
                .map(|n| n.parse().unwrap())
                .collect();
            let [x, y, w, h] = view[..] else { panic!() };
            assert!((w / h - size[0] / size[1]).abs() < 1e-6);
            assert!((y + h - 240.0).abs() < 1e-6);
            assert!(x >= -1e-6 && x + w <= 760.0 + 1e-6);
        }
        let plain = landscape(false, [216.0, 90.0], false);
        assert!(!plain.contains("circle"));
    }
}
