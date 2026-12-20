//! The pet's colour filters. They are the original's CSS filters, kept as text so they can be
//! compared with it, and turned into colour matrices as the Filter Effects specification
//! defines them. Each step is clamped to 0..1 before the next, as browsers draw them.

/// Rows for red, green and blue: the three inputs and a constant.
pub type ColorMatrix = [[f64; 4]; 3];

/// The CSS filter functions the recipes use.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CssFilter {
    /// Degrees.
    HueRotate(f64),
    Saturate(f64),
    Sepia(f64),
    Grayscale(f64),
    Brightness(f64),
    Contrast(f64),
}

impl CssFilter {
    pub fn matrix(self) -> ColorMatrix {
        let diagonal = |a: f64, bias: f64| {
            [
                [a, 0.0, 0.0, bias],
                [0.0, a, 0.0, bias],
                [0.0, 0.0, a, bias],
            ]
        };
        match self {
            Self::HueRotate(degrees) => {
                let (sin, cos) = degrees.to_radians().sin_cos();
                [
                    [
                        0.213 + cos * 0.787 - sin * 0.213,
                        0.715 - cos * 0.715 - sin * 0.715,
                        0.072 - cos * 0.072 + sin * 0.928,
                        0.0,
                    ],
                    [
                        0.213 - cos * 0.213 + sin * 0.143,
                        0.715 + cos * 0.285 + sin * 0.140,
                        0.072 - cos * 0.072 - sin * 0.283,
                        0.0,
                    ],
                    [
                        0.213 - cos * 0.213 - sin * 0.787,
                        0.715 - cos * 0.715 + sin * 0.715,
                        0.072 + cos * 0.928 + sin * 0.072,
                        0.0,
                    ],
                ]
            }
            Self::Saturate(s) => [
                [0.213 + 0.787 * s, 0.715 - 0.715 * s, 0.072 - 0.072 * s, 0.0],
                [0.213 - 0.213 * s, 0.715 + 0.285 * s, 0.072 - 0.072 * s, 0.0],
                [0.213 - 0.213 * s, 0.715 - 0.715 * s, 0.072 + 0.928 * s, 0.0],
            ],
            Self::Sepia(amount) => {
                let s = 1.0 - amount.clamp(0.0, 1.0);
                [
                    [0.393 + 0.607 * s, 0.769 - 0.769 * s, 0.189 - 0.189 * s, 0.0],
                    [0.349 - 0.349 * s, 0.686 + 0.314 * s, 0.168 - 0.168 * s, 0.0],
                    [0.272 - 0.272 * s, 0.534 - 0.534 * s, 0.131 + 0.869 * s, 0.0],
                ]
            }
            Self::Grayscale(amount) => {
                let s = 1.0 - amount.clamp(0.0, 1.0);
                [
                    [
                        0.2126 + 0.7874 * s,
                        0.7152 - 0.7152 * s,
                        0.0722 - 0.0722 * s,
                        0.0,
                    ],
                    [
                        0.2126 - 0.2126 * s,
                        0.7152 + 0.2848 * s,
                        0.0722 - 0.0722 * s,
                        0.0,
                    ],
                    [
                        0.2126 - 0.2126 * s,
                        0.7152 - 0.7152 * s,
                        0.0722 + 0.9278 * s,
                        0.0,
                    ],
                ]
            }
            Self::Brightness(a) => diagonal(a, 0.0),
            Self::Contrast(a) => diagonal(a, 0.5 - 0.5 * a),
        }
    }
}

/// `None` for anything but the functions above with a plain number, or degrees for a hue.
pub fn parse_filters(css: &str) -> Option<Vec<CssFilter>> {
    let mut steps = Vec::new();
    for part in css.split_whitespace() {
        let (name, rest) = part.split_once('(')?;
        let value = rest.strip_suffix(')')?;
        let number = |text: &str| text.parse::<f64>().ok().filter(|n| n.is_finite());
        let step = match name {
            "hue-rotate" => CssFilter::HueRotate(number(value.strip_suffix("deg")?)?),
            "saturate" => CssFilter::Saturate(number(value)?),
            "sepia" => CssFilter::Sepia(number(value)?),
            "grayscale" => CssFilter::Grayscale(number(value)?),
            "brightness" => CssFilter::Brightness(number(value)?),
            "contrast" => CssFilter::Contrast(number(value)?),
            _ => return None,
        };
        steps.push(step);
    }
    Some(steps)
}

/// One colour through the steps, clamped after each.
pub fn apply_steps(steps: &[ColorMatrix], rgb: [f64; 3]) -> [f64; 3] {
    steps.iter().fold(rgb, |[r, g, b], m| {
        m.map(|row| (row[0] * r + row[1] * g + row[2] * b + row[3]).clamp(0.0, 1.0))
    })
}

/// The original's colours, by its ids.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tint {
    #[default]
    None,
    Midnight,
    Gold,
    Vaporwave,
    Matcha,
    Mono,
}

impl Tint {
    pub const ALL: [Tint; 6] = [
        Self::None,
        Self::Midnight,
        Self::Gold,
        Self::Vaporwave,
        Self::Matcha,
        Self::Mono,
    ];

    /// Anything unknown, `"none"` included, is no colour.
    pub fn from_id(id: &str) -> Self {
        Self::ALL
            .into_iter()
            .find(|tint| *tint != Self::None && tint.id() == id)
            .unwrap_or_default()
    }

    pub fn id(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Midnight => "midnight",
            Self::Gold => "gold",
            Self::Vaporwave => "vaporwave",
            Self::Matcha => "matcha",
            Self::Mono => "mono",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::None => "Default",
            Self::Midnight => "Midnight",
            Self::Gold => "Gold",
            Self::Vaporwave => "Vaporwave",
            Self::Matcha => "Matcha",
            Self::Mono => "Monochrome",
        }
    }

    /// As upstream `pet-customization-catalog.js` writes them.
    pub fn css(self) -> &'static str {
        match self {
            Self::None => "",
            Self::Midnight => "hue-rotate(200deg) saturate(1.2) brightness(0.82)",
            Self::Gold => "sepia(0.8) saturate(2.2) hue-rotate(-18deg) brightness(1.05)",
            Self::Vaporwave => "hue-rotate(265deg) saturate(1.6) contrast(1.05)",
            Self::Matcha => "hue-rotate(75deg) saturate(1.25) brightness(1)",
            Self::Mono => "grayscale(1) brightness(1.05)",
        }
    }

    /// The matrices for this theme: none unless it allows colours. The recipes were made for
    /// an orange pet; the original swaps two of them for its blue built-in Cloudling, so that
    /// each looks like its name, and ours are blue too.
    pub fn steps(self, theme: &str, allows: bool, built_in: bool) -> Vec<ColorMatrix> {
        if !allows {
            return Vec::new();
        }
        let blue = built_in && matches!(theme, "cloudling" | "pebble" | "pebble-dots");
        let recipe = match (blue, self) {
            (true, Self::Vaporwave) => Self::Matcha,
            (true, Self::Matcha) => Self::Vaporwave,
            _ => self,
        };
        let steps = parse_filters(recipe.css()).expect("the recipes are checked by a test");
        steps.into_iter().map(CssFilter::matrix).collect()
    }
}

/// Light or dark drawings, for themes that have both. Kept per theme in `themeAppearance`, as the
/// original keeps it; no entry follows the system.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Appearance {
    #[default]
    System,
    Light,
    Dark,
}

impl Appearance {
    pub const ALL: [Appearance; 3] = [Self::System, Self::Light, Self::Dark];

    /// Anything but `"light"` or `"dark"` follows the system.
    pub fn from_setting(value: Option<&str>) -> Self {
        match value {
            Some("light") => Self::Light,
            Some("dark") => Self::Dark,
            _ => Self::System,
        }
    }

    pub fn setting(self) -> Option<&'static str> {
        match self {
            Self::System => None,
            Self::Light => Some("light"),
            Self::Dark => Some("dark"),
        }
    }

    pub fn is_dark(self, system_dark: bool) -> bool {
        match self {
            Self::System => system_dark,
            Self::Light => false,
            Self::Dark => true,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::System => "Follow System",
            Self::Light => "Light",
            Self::Dark => "Dark",
        }
    }
}
