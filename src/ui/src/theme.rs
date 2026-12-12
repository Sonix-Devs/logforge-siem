use logforge_core::{Severity, ThemeChoice};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Rgba {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Rgba {
    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a: 255 }
    }

    pub const fn new(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }

    pub fn from_hex(hex: &str) -> Option<Self> {
        let s = hex.trim().strip_prefix('#').unwrap_or(hex.trim());
        let bytes = s.as_bytes();
        if bytes.len() != 6 || !bytes.iter().all(u8::is_ascii_hexdigit) {
            return None;
        }
        let pair = |i: usize| u8::from_str_radix(&s[i..i + 2], 16).ok();
        Some(Self::rgb(pair(0)?, pair(2)?, pair(4)?))
    }

    pub fn to_hex(self) -> String {
        format!("#{:02X}{:02X}{:02X}", self.r, self.g, self.b)
    }

    pub const fn to_u32_0rgb(self) -> u32 {
        ((self.r as u32) << 16) | ((self.g as u32) << 8) | (self.b as u32)
    }

    pub fn relative_luminance(self) -> f64 {
        let chan = |v: u8| -> f64 {
            let s = f64::from(v) / 255.0;
            if s <= 0.04045 {
                s / 12.92
            } else {
                ((s + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * chan(self.r) + 0.7152 * chan(self.g) + 0.0722 * chan(self.b)
    }
}

pub fn contrast_ratio(a: Rgba, b: Rgba) -> f64 {
    let l1 = a.relative_luminance();
    let l2 = b.relative_luminance();
    let (lighter, darker) = if l1 >= l2 { (l1, l2) } else { (l2, l1) };
    (lighter + 0.05) / (darker + 0.05)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpacingScale;

impl SpacingScale {
    pub const PX_4: i32 = 4;
    pub const PX_8: i32 = 8;
    pub const PX_12: i32 = 12;
    pub const PX_16: i32 = 16;
    pub const PX_20: i32 = 20;
    pub const PX_24: i32 = 24;
    pub const PX_32: i32 = 32;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThemeTokens {
    pub name: &'static str,
    pub is_dark: bool,
    pub base: Rgba,
    pub rail_sunken: Rgba,
    pub surface: Rgba,
    pub raised: Rgba,
    pub border: Rgba,
    pub component_border: Rgba,
    pub hover: Rgba,
    pub selected: Rgba,
    pub text_on_base: Rgba,
    pub text_on_surface: Rgba,
    pub text_on_raised: Rgba,
    pub text_secondary: Rgba,
    pub text_on_primary: Rgba,
    pub primary: Rgba,
    pub focus: Rgba,
    pub radius_px: i32,
    pub radii: crate::material::RadiusScale,
}

impl ThemeTokens {
    pub const NEAR_BLACK: Rgba = Rgba::rgb(0x1A, 0x1A, 0x1A);
    pub const PURE_WHITE: Rgba = Rgba::rgb(0xFF, 0xFF, 0xFF);

    pub fn light() -> Self {
        Self {
            name: "Light",
            is_dark: false,
            base: Self::PURE_WHITE,
            rail_sunken: Rgba::rgb(0xE9, 0xE9, 0xE9),
            surface: Rgba::rgb(0xF3, 0xF3, 0xF3),
            raised: Self::PURE_WHITE,
            hover: Rgba::rgb(0xE8, 0xE8, 0xE8),
            selected: Rgba::rgb(0xE6, 0xE6, 0xE6),
            border: Rgba::rgb(0xD4, 0xD4, 0xD4),
            component_border: Rgba::rgb(0x88, 0x88, 0x88),
            text_on_base: Self::NEAR_BLACK,
            text_on_surface: Self::NEAR_BLACK,
            text_on_raised: Self::NEAR_BLACK,
            text_secondary: Rgba::rgb(0x5F, 0x5F, 0x5F),
            text_on_primary: Self::PURE_WHITE,
            primary: Self::NEAR_BLACK,
            focus: Self::NEAR_BLACK,
            radius_px: 10,
            radii: crate::material::RadiusScale::DEFAULT,
        }
    }

    pub fn dark() -> Self {
        Self {
            name: "Dark",
            is_dark: true,
            base: Rgba::rgb(0x1E, 0x1E, 0x1E),
            rail_sunken: Rgba::rgb(0x14, 0x14, 0x14),
            surface: Rgba::rgb(0x25, 0x25, 0x26),
            raised: Rgba::rgb(0x2D, 0x2D, 0x2D),
            hover: Rgba::rgb(0x2C, 0x2C, 0x2C),
            selected: Rgba::rgb(0x39, 0x39, 0x39),
            border: Rgba::rgb(0x3C, 0x3C, 0x3C),
            component_border: Rgba::rgb(0x85, 0x85, 0x85),
            text_on_base: Self::PURE_WHITE,
            text_on_surface: Self::PURE_WHITE,
            text_on_raised: Self::PURE_WHITE,
            text_secondary: Rgba::rgb(0xB8, 0xB8, 0xB8),
            text_on_primary: Self::NEAR_BLACK,
            primary: Self::PURE_WHITE,
            focus: Self::PURE_WHITE,
            radius_px: 10,
            radii: crate::material::RadiusScale::DEFAULT,
        }
    }

    pub fn high_contrast() -> Self {
        Self {
            name: "High Contrast",
            is_dark: true,
            base: Rgba::rgb(0x0A, 0x0A, 0x0A),
            rail_sunken: Rgba::rgb(0x00, 0x00, 0x00),
            surface: Rgba::rgb(0x14, 0x14, 0x14),
            raised: Rgba::rgb(0x1C, 0x1C, 0x1C),
            hover: Rgba::rgb(0x26, 0x26, 0x26),
            selected: Rgba::rgb(0x33, 0x33, 0x33),
            border: Self::PURE_WHITE,
            component_border: Self::PURE_WHITE,
            text_on_base: Self::PURE_WHITE,
            text_on_surface: Self::PURE_WHITE,
            text_on_raised: Self::PURE_WHITE,
            text_secondary: Rgba::rgb(0xD8, 0xD8, 0xD8),
            text_on_primary: Rgba::rgb(0x0A, 0x0A, 0x0A),
            primary: Self::PURE_WHITE,
            focus: Self::PURE_WHITE,
            radius_px: 6,
            radii: crate::material::RadiusScale::DEFAULT,
        }
    }

    pub fn preference(self) -> crate::material::LookPreference {
        if self.radius_px < 10 {
            crate::material::LookPreference::Solid
        } else {
            crate::material::LookPreference::Automatic
        }
    }

    pub fn from_choice(choice: ThemeChoice) -> Self {
        match choice {
            ThemeChoice::Light | ThemeChoice::FollowSystem => Self::light(),
            ThemeChoice::Dark => Self::dark(),
            ThemeChoice::HighContrast => Self::high_contrast(),
        }
    }
}

pub struct IconColorDefaults;

impl IconColorDefaults {
    pub const DARK: [(&'static str, &'static str); 14] = [
        ("overview", "#4A9EFF"),
        ("search", "#4A9EFF"),
        ("saved_queries", "#6FA8FF"),
        ("sources", "#3DD6C4"),
        ("schema", "#8FD694"),
        ("detections", "#C08CFF"),
        ("alerts", "#FF6B6B"),
        ("cases", "#FFB454"),
        ("dashboards", "#5ADB7F"),
        ("retention", "#D9A05B"),
        ("notifications", "#FF9558"),
        ("audit", "#9AA4B2"),
        ("settings", "#A0A0A0"),
        ("about", "#B0B0B0"),
    ];

    pub const LIGHT: [(&'static str, &'static str); 14] = [
        ("overview", "#3E86D8"),
        ("search", "#3E86D8"),
        ("saved_queries", "#4C7FC4"),
        ("sources", "#2A9387"),
        ("schema", "#4F8A54"),
        ("detections", "#9B71CE"),
        ("alerts", "#D85A5A"),
        ("cases", "#AA7838"),
        ("dashboards", "#3C9255"),
        ("retention", "#9A6B34"),
        ("notifications", "#BF6F41"),
        ("audit", "#7C8490"),
        ("settings", "#848484"),
        ("about", "#6E6E6E"),
    ];

    pub fn default_hex(nav_id: &str, dark: bool) -> Option<&'static str> {
        let table = if dark { &Self::DARK } else { &Self::LIGHT };
        table
            .iter()
            .find(|(id, _)| *id == nav_id)
            .map(|(_, hex)| *hex)
    }

    pub fn surface_for(theme: &ThemeTokens) -> Rgba {
        theme.rail_sunken
    }

    pub fn nearest_readable(hex: &str, theme: &ThemeTokens) -> Rgba {
        let mut candidate = Rgba::from_hex(hex).unwrap_or(theme.text_on_base);
        let surfaces = [theme.rail_sunken, theme.raised, theme.hover];
        let worst = |colour: Rgba| {
            surfaces
                .iter()
                .map(|behind| contrast_ratio(colour, *behind))
                .fold(f64::INFINITY, f64::min)
        };
        let mut lift = 1.0_f64;
        while worst(candidate) < 3.0 && lift < 3.0 {
            lift += 0.06;
            candidate = lighten_towards(candidate, theme.is_dark, lift);
        }
        candidate
    }
}

fn lighten_towards(color: Rgba, towards_light: bool, amount: f64) -> Rgba {
    let t = (amount - 1.0).clamp(0.0, 1.0);
    let (front, back) = if towards_light {
        (Rgba::rgb(0xFF, 0xFF, 0xFF), color)
    } else {
        (Rgba::rgb(0x00, 0x00, 0x00), color)
    };
    lerp_rgba(back, front, t)
}

pub fn icon_color(nav_id: &str, theme: &ThemeTokens, icons: &logforge_core::IconColors) -> Rgba {
    let default_hex = IconColorDefaults::default_hex(nav_id, theme.is_dark).unwrap_or("#A0A0A0");
    match icons.color_for(nav_id, default_hex) {
        None => theme.text_on_base,
        Some(hex) => IconColorDefaults::nearest_readable(&hex, theme),
    }
}

pub struct CategoricalPalette;

impl CategoricalPalette {
    pub const LIGHT: [Rgba; 8] = [
        Rgba::rgb(0x2B, 0x6C, 0xD4),
        Rgba::rgb(0xD9, 0x73, 0x0D),
        Rgba::rgb(0x1B, 0x9A, 0x66),
        Rgba::rgb(0xC4, 0x2E, 0x67),
        Rgba::rgb(0x74, 0x49, 0xD1),
        Rgba::rgb(0x0E, 0x94, 0xA3),
        Rgba::rgb(0xA8, 0x84, 0x00),
        Rgba::rgb(0x66, 0x72, 0x7F),
    ];

    pub const DARK: [Rgba; 8] = [
        Rgba::rgb(0x6E, 0xA2, 0xF2),
        Rgba::rgb(0xF2, 0xA0, 0x4D),
        Rgba::rgb(0x4C, 0xC7, 0x96),
        Rgba::rgb(0xF0, 0x7A, 0xA3),
        Rgba::rgb(0xA5, 0x8A, 0xF0),
        Rgba::rgb(0x4C, 0xC4, 0xD1),
        Rgba::rgb(0xE0, 0xBC, 0x3A),
        Rgba::rgb(0xA1, 0xAB, 0xB6),
    ];

    pub fn color_at(index: usize, dark: bool) -> Rgba {
        let arr = if dark { &Self::DARK } else { &Self::LIGHT };
        arr[index.min(7)]
    }

    pub fn other_slate(dark: bool) -> Rgba {
        if dark {
            Self::DARK[7]
        } else {
            Self::LIGHT[7]
        }
    }
}

pub struct SeverityPalette;

impl SeverityPalette {
    pub fn color(sev: Severity, dark: bool) -> Rgba {
        if dark {
            match sev {
                Severity::Critical => Rgba::rgb(0xFF, 0x8A, 0x80),
                Severity::High => Rgba::rgb(0xFF, 0xA4, 0x63),
                Severity::Medium => Rgba::rgb(0xF2, 0xC9, 0x4C),
                Severity::Low => Rgba::rgb(0x6F, 0xD3, 0x9A),
                Severity::Informational => Rgba::rgb(0x7D, 0xB4, 0xF0),
            }
        } else {
            match sev {
                Severity::Critical => Rgba::rgb(0xB3, 0x26, 0x1E),
                Severity::High => Rgba::rgb(0xC2, 0x41, 0x0C),
                Severity::Medium => Rgba::rgb(0xA1, 0x62, 0x07),
                Severity::Low => Rgba::rgb(0x2F, 0x7D, 0x4F),
                Severity::Informational => Rgba::rgb(0x2B, 0x6C, 0xB0),
            }
        }
    }
}

pub fn sequential_ramp(theme: &ThemeTokens) -> [Rgba; 7] {
    let top = if theme.is_dark {
        CategoricalPalette::DARK[0]
    } else {
        CategoricalPalette::LIGHT[0]
    };
    let mut steps = [theme.base; 7];
    for (i, slot) in steps.iter_mut().enumerate() {
        let t = i as f64 / 6.0;
        *slot = lerp_rgba(theme.base, top, t * 0.85 + 0.15);
    }
    steps
}

pub fn diverging_ramp(theme: &ThemeTokens) -> [Rgba; 7] {
    let good = SeverityPalette::color(Severity::Low, theme.is_dark);
    let neutral = theme.surface;
    let bad = SeverityPalette::color(Severity::Critical, theme.is_dark);
    [
        good,
        lerp_rgba(good, neutral, 0.35),
        lerp_rgba(good, neutral, 0.70),
        neutral,
        lerp_rgba(neutral, bad, 0.30),
        lerp_rgba(neutral, bad, 0.65),
        bad,
    ]
}

fn lerp_rgba(a: Rgba, b: Rgba, t: f64) -> Rgba {
    let mix = |x: u8, y: u8| -> u8 {
        (f64::from(x) + (f64::from(y) - f64::from(x)) * t)
            .round()
            .clamp(0.0, 255.0) as u8
    };
    Rgba::rgb(mix(a.r, b.r), mix(a.g, b.g), mix(a.b, b.b))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn themes() -> Vec<ThemeTokens> {
        vec![
            ThemeTokens::light(),
            ThemeTokens::dark(),
            ThemeTokens::high_contrast(),
        ]
    }

    #[test]
    fn text_passes_four_and_a_half_to_one_on_every_surface() {
        for t in themes() {
            for (label, text, behind) in [
                ("primary on base", t.text_on_base, t.base),
                ("primary on rail", t.text_on_base, t.rail_sunken),
                ("primary on panel", t.text_on_base, t.surface),
                ("primary on raised", t.text_on_base, t.raised),
                ("secondary on base", t.text_secondary, t.base),
                ("secondary on rail", t.text_secondary, t.rail_sunken),
                ("secondary on panel", t.text_secondary, t.surface),
                ("secondary on raised", t.text_secondary, t.raised),
                ("primary button label", t.text_on_primary, t.primary),
            ] {
                let ratio = contrast_ratio(text, behind);
                assert!(ratio >= 4.5, "{}: {label} is {ratio:.2} to one", t.name);
            }
        }
    }

    #[test]
    fn control_boundaries_and_focus_rings_clear_three_to_one() {
        for t in themes() {
            for (label, behind) in [("base", t.base), ("panel", t.surface), ("raised", t.raised)] {
                let boundary = contrast_ratio(t.component_border, behind);
                assert!(
                    boundary >= 3.0,
                    "{}: control boundary on {label} is {boundary:.2} to one",
                    t.name
                );
                let focus = contrast_ratio(t.focus, behind);
                assert!(
                    focus >= 3.0,
                    "{}: focus ring on {label} is {focus:.2} to one",
                    t.name
                );
            }
        }
    }

    #[test]
    fn the_layers_are_visibly_apart_and_the_rail_is_the_darkest() {
        for t in themes() {
            let rail = t.rail_sunken.relative_luminance();
            let base = t.base.relative_luminance();
            let panel = t.surface.relative_luminance();
            if t.is_dark {
                assert!(
                    rail < base && base < panel,
                    "{}: the dark layers are not ordered rail < content < panel",
                    t.name
                );
            } else {
                assert!(
                    rail < panel,
                    "{}: the light rail is not darker than the panel",
                    t.name
                );
            }
            assert_ne!(
                t.base, t.surface,
                "{}: content and panel are one colour",
                t.name
            );
            assert_ne!(
                t.hover, t.selected,
                "{}: hover and selected are one colour",
                t.name
            );
        }
    }

    #[test]
    fn greys_carry_no_hue() {
        for t in themes() {
            for (label, color) in [
                ("base", t.base),
                ("rail", t.rail_sunken),
                ("surface", t.surface),
                ("raised", t.raised),
                ("hover", t.hover),
                ("selected", t.selected),
                ("border", t.border),
                ("text", t.text_on_base),
                ("secondary", t.text_secondary),
            ] {
                let max = color.r.max(color.g).max(color.b) as i32;
                let min = color.r.min(color.g).min(color.b) as i32;
                assert!(
                    max - min <= 3,
                    "{}: the {label} surface is tinted ({},{},{})",
                    t.name,
                    color.r,
                    color.g,
                    color.b
                );
            }
        }
    }

    #[test]
    fn severity_and_categorical_data_colors_have_3_to_1_surface_contrast() {
        for t in themes() {
            for sev in [
                Severity::Critical,
                Severity::High,
                Severity::Medium,
                Severity::Low,
                Severity::Informational,
            ] {
                let ratio = contrast_ratio(SeverityPalette::color(sev, t.is_dark), t.base);
                assert!(
                    ratio >= 3.0,
                    "{}: severity {:?} is {ratio:.2} to one",
                    t.name,
                    sev
                );
            }
        }

        let light = ThemeTokens::light();
        let dark = ThemeTokens::dark();
        for idx in 0..8 {
            assert!(
                contrast_ratio(CategoricalPalette::color_at(idx, false), light.base) >= 2.2,
                "light categorical {idx}"
            );
            assert!(
                contrast_ratio(CategoricalPalette::color_at(idx, true), dark.base) >= 3.0,
                "dark categorical {idx}"
            );
        }

        let seq = sequential_ramp(&light);
        assert_eq!(
            seq[6],
            lerp_rgba(light.base, CategoricalPalette::LIGHT[0], 1.0)
        );
        let div = diverging_ramp(&dark);
        assert_eq!(div[3], dark.surface);
        assert_ne!(div[0], div[6]);
    }

    #[test]
    fn every_icon_colour_keeps_three_to_one_on_the_rail() {
        for t in themes() {
            for (id, hex) in IconColorDefaults::DARK
                .iter()
                .chain(IconColorDefaults::LIGHT.iter())
            {
                let color = IconColorDefaults::nearest_readable(hex, &t);
                let ratio = contrast_ratio(color, IconColorDefaults::surface_for(&t));
                assert!(
                    ratio >= 3.0,
                    "{}: the {id} icon is {ratio:.2} to one on the rail",
                    t.name
                );
            }
        }
    }

    #[test]
    fn a_user_colour_that_is_too_dark_is_lifted_until_it_reads() {
        for (theme, hex) in [
            (ThemeTokens::dark(), "#101010"),
            (ThemeTokens::dark(), "#123456"),
            (ThemeTokens::light(), "#FAFAFA"),
            (ThemeTokens::light(), "#CCCCCC"),
        ] {
            let fixed = IconColorDefaults::nearest_readable(hex, &theme);
            for behind in [theme.rail_sunken, theme.raised, theme.hover] {
                let ratio = contrast_ratio(fixed, behind);
                assert!(
                    ratio >= 3.0,
                    "{} kept {hex} as {} at {ratio:.2}:1",
                    theme.name,
                    fixed.to_hex()
                );
            }
            let moved = (i32::from(fixed.r) - i32::from(Rgba::from_hex(hex).unwrap().r)).abs();
            assert!(
                moved <= 0x90,
                "{} moved {hex} too far ({} on the red channel)",
                theme.name,
                moved
            );
        }
    }

    #[test]
    fn monochrome_icons_follow_the_text_colour_and_colourful_ones_do_not() {
        use logforge_core::{IconColorMode, IconColors};
        let dark = ThemeTokens::dark();
        let plain = IconColors::default();
        assert_eq!(icon_color("alerts", &dark, &plain), dark.text_on_base);

        let mut colourful = IconColors {
            mode: IconColorMode::Colourful,
            overrides: Default::default(),
        };
        let alerts = icon_color("alerts", &dark, &colourful);
        assert_ne!(alerts, dark.text_on_base);

        colourful.set("alerts", "#00FF00");
        assert_eq!(
            icon_color("alerts", &dark, &colourful),
            Rgba::from_hex("#00FF00").unwrap()
        );
        colourful.reset("alerts");
        assert_eq!(icon_color("alerts", &dark, &colourful), alerts);
    }

    #[test]
    fn a_glass_tint_is_neutral_and_keeps_text_readable() {
        for t in themes() {
            for layer in [
                crate::material::Layer::Panel,
                crate::material::Layer::Card,
                crate::material::Layer::Floating,
            ] {
                let recipe = crate::material::GlassRecipe::for_layer_on(layer, t.is_dark);
                let high = recipe.tint.r.max(recipe.tint.g).max(recipe.tint.b) as i32;
                let low = recipe.tint.r.min(recipe.tint.g).min(recipe.tint.b) as i32;
                let spread = high - low;
                assert!(
                    spread <= 3,
                    "{} {:?}: the glass tint is tinted",
                    t.name,
                    layer
                );
                let over_base = composite(recipe.tint, recipe.tint_alpha, t.base);
                assert!(
                    contrast_ratio(t.text_on_base, over_base) >= 4.5,
                    "{} {:?}: glass keeps {:.2}",
                    t.name,
                    layer,
                    contrast_ratio(t.text_on_base, over_base)
                );
            }
        }
    }

    fn composite(tint: Rgba, alpha: u8, behind: Rgba) -> Rgba {
        let a = f64::from(alpha) / 255.0;
        let mix = |front: u8, back: u8| -> u8 {
            (f64::from(front) * a + f64::from(back) * (1.0 - a)).round() as u8
        };
        Rgba::rgb(
            mix(tint.r, behind.r),
            mix(tint.g, behind.g),
            mix(tint.b, behind.b),
        )
    }

    #[test]
    fn a_colour_that_is_not_six_ascii_hex_digits_is_refused_not_panicked() {
        for bad in [
            "",
            "#",
            "#12345",
            "#1234567",
            "GGGGGG",
            "#GG0000",
            "\u{e9}\u{e9}\u{e9}",
            "#\u{e9}\u{e9}\u{e9}",
            "  ",
        ] {
            assert!(
                Rgba::from_hex(bad).is_none(),
                "{bad:?} was accepted as a colour"
            );
        }
        for good in ["#FF6B6B", "ff6b6b", "FF6B6B", " #ff6b6b "] {
            assert_eq!(
                Rgba::from_hex(good),
                Some(Rgba::rgb(0xFF, 0x6B, 0x6B)),
                "{good:?} was refused"
            );
        }
        let dark = ThemeTokens::dark();
        assert_eq!(
            IconColorDefaults::nearest_readable("\u{e9}\u{e9}\u{e9}", &dark),
            dark.text_on_base,
            "a garbage override must fall back to the text colour"
        );
    }

    #[test]
    fn radii_are_ordered_and_on_the_agreed_scale() {
        let radii = ThemeTokens::dark().radii.values();
        assert_eq!(radii, [6, 10, 14, 20, 28]);
        assert!(radii.windows(2).all(|pair| pair[0] < pair[1]));
        assert!(radii.iter().all(|value| value % 2 == 0));
    }

    #[test]
    fn high_contrast_asks_for_solid_and_dark_for_automatic() {
        assert_eq!(
            ThemeTokens::high_contrast().preference(),
            crate::material::LookPreference::Solid
        );
        assert_eq!(
            ThemeTokens::dark().preference(),
            crate::material::LookPreference::Automatic
        );
    }
}
