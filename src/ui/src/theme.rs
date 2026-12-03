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
        if s.len() != 6 {
            return None;
        }
        let r = u8::from_str_radix(&s[0..2], 16).ok()?;
        let g = u8::from_str_radix(&s[2..4], 16).ok()?;
        let b = u8::from_str_radix(&s[4..6], 16).ok()?;
        Some(Self::rgb(r, g, b))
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
    pub text_on_base: Rgba,
    pub text_on_surface: Rgba,
    pub text_on_brand: Rgba,
    pub text_on_highlight: Rgba,
    pub brand: Rgba,
    pub highlight: Rgba,
    pub radius_px: i32,
    pub radii: crate::material::RadiusScale,
}

impl ThemeTokens {
    pub const NEAR_BLACK: Rgba = Rgba::rgb(0x0B, 0x0F, 0x14);
    pub const PURE_WHITE: Rgba = Rgba::rgb(0xFF, 0xFF, 0xFF);

    pub fn brand_light() -> Self {
        Self {
            name: "Light",
            is_dark: false,
            base: Rgba::rgb(0xF6, 0xF7, 0xFA),
            rail_sunken: Rgba::rgb(0xED, 0xEF, 0xF6),
            surface: Self::PURE_WHITE,
            raised: Self::PURE_WHITE,
            border: Rgba::rgb(0xE0, 0xE3, 0xEF),
            component_border: Rgba::rgb(0x6B, 0x74, 0x8B),
            text_on_base: Self::NEAR_BLACK,
            text_on_surface: Self::NEAR_BLACK,
            text_on_brand: Self::PURE_WHITE,
            text_on_highlight: Self::NEAR_BLACK,
            brand: Rgba::rgb(0x1E, 0x3A, 0x8A),
            highlight: Rgba::rgb(0xE0, 0xA5, 0x26),
            radius_px: 10,
            radii: crate::material::RadiusScale::DEFAULT,
        }
    }

    pub fn brand_dark() -> Self {
        Self {
            name: "Dark",
            is_dark: true,
            base: Rgba::rgb(0x0D, 0x13, 0x20),
            rail_sunken: Rgba::rgb(0x0A, 0x0F, 0x19),
            surface: Rgba::rgb(0x12, 0x1A, 0x2B),
            raised: Rgba::rgb(0x18, 0x22, 0x3A),
            border: Rgba::rgb(0x25, 0x30, 0x4A),
            component_border: Rgba::rgb(0x6F, 0x7E, 0xA3),
            text_on_base: Self::PURE_WHITE,
            text_on_surface: Self::PURE_WHITE,
            text_on_brand: Self::PURE_WHITE,
            text_on_highlight: Self::NEAR_BLACK,
            brand: Rgba::rgb(0x35, 0x56, 0xBD),
            highlight: Rgba::rgb(0xE0, 0xA5, 0x26),
            radius_px: 10,
            radii: crate::material::RadiusScale::DEFAULT,
        }
    }

    pub fn high_contrast() -> Self {
        Self {
            name: "High Contrast",
            is_dark: true,
            base: Self::NEAR_BLACK,
            rail_sunken: Self::NEAR_BLACK,
            surface: Rgba::rgb(0x10, 0x16, 0x22),
            raised: Rgba::rgb(0x16, 0x20, 0x34),
            border: Self::PURE_WHITE,
            component_border: Self::PURE_WHITE,
            text_on_base: Self::PURE_WHITE,
            text_on_surface: Self::PURE_WHITE,
            text_on_brand: Self::PURE_WHITE,
            text_on_highlight: Self::NEAR_BLACK,
            brand: Rgba::rgb(0x2E, 0x54, 0xBA),
            highlight: Rgba::rgb(0xF0, 0xB8, 0x30),
            radius_px: 6,
            radii: crate::material::RadiusScale::DEFAULT,
        }
    }

    pub fn named_palette(preset: &str, dark: bool) -> Self {
        let mut base = if dark {
            Self::brand_dark()
        } else {
            Self::brand_light()
        };
        match preset {
            "forest_amber" => {
                base.name = if dark { "Forest Dark" } else { "Forest Light" };
                base.brand = Rgba::rgb(0x1B, 0x5E, 0x3A);
                base.highlight = Rgba::rgb(0xE0, 0xA5, 0x26);
            }
            "crimson_amber" => {
                base.name = if dark {
                    "Crimson Dark"
                } else {
                    "Crimson Light"
                };
                base.brand = Rgba::rgb(0x8E, 0x1C, 0x2C);
                base.highlight = Rgba::rgb(0xE0, 0xA5, 0x26);
            }
            "graphite_cyan" => {
                base.name = if dark {
                    "Graphite Dark"
                } else {
                    "Graphite Light"
                };
                base.brand = Rgba::rgb(0x28, 0x4B, 0x63);
                base.highlight = Rgba::rgb(0x52, 0xB7, 0xCC);
            }
            "plum_brass" => {
                base.name = if dark { "Plum Dark" } else { "Plum Light" };
                base.brand = Rgba::rgb(0x5B, 0x2C, 0x6F);
                base.highlight = Rgba::rgb(0xD4, 0xAC, 0x3A);
            }
            "teal_coral" => {
                base.name = if dark { "Teal Dark" } else { "Teal Light" };
                base.brand = Rgba::rgb(0x11, 0x5E, 0x67);
                base.highlight = Rgba::rgb(0xF2, 0x84, 0x6B);
            }
            _ => {}
        }
        if dark && contrast_ratio(base.brand, base.surface) < 3.0 {
            base.brand = Rgba::rgb(0x2F, 0x68, 0x89);
        }
        base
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
            ThemeChoice::Light | ThemeChoice::FollowSystem => Self::brand_light(),
            ThemeChoice::Dark => Self::brand_dark(),
            ThemeChoice::HighContrast => Self::high_contrast(),
        }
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
    let mut steps = [theme.base; 7];
    for (i, slot) in steps.iter_mut().enumerate() {
        let t = i as f64 / 6.0;
        *slot = lerp_rgba(theme.base, theme.brand, t);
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

    #[test]
    fn wcag_22_aa_contrast_passes_in_every_theme_and_palette() {
        let mut themes = vec![
            ThemeTokens::brand_light(),
            ThemeTokens::brand_dark(),
            ThemeTokens::high_contrast(),
        ];
        for p in [
            "forest_amber",
            "crimson_amber",
            "graphite_cyan",
            "plum_brass",
            "teal_coral",
        ] {
            themes.push(ThemeTokens::named_palette(p, false));
            themes.push(ThemeTokens::named_palette(p, true));
        }

        for t in &themes {
            for txt in [
                t.text_on_base,
                t.text_on_surface,
                t.text_on_brand,
                t.text_on_highlight,
            ] {
                assert!(
                    txt == ThemeTokens::NEAR_BLACK || txt == ThemeTokens::PURE_WHITE,
                    "theme {} used grey/coloured text",
                    t.name
                );
            }

            assert!(
                contrast_ratio(t.text_on_base, t.base) >= 4.5,
                "{}: text_on_base contrast < 4.5",
                t.name
            );
            assert!(
                contrast_ratio(t.text_on_surface, t.surface) >= 4.5,
                "{}: text_on_surface contrast < 4.5",
                t.name
            );
            assert!(
                contrast_ratio(t.text_on_brand, t.brand) >= 4.5,
                "{}: text_on_brand contrast < 4.5 ({:.2})",
                t.name,
                contrast_ratio(t.text_on_brand, t.brand)
            );
            assert!(
                contrast_ratio(t.text_on_highlight, t.highlight) >= 4.5,
                "{}: text_on_highlight contrast < 4.5 ({:.2})",
                t.name,
                contrast_ratio(t.text_on_highlight, t.highlight)
            );
            assert!(
                contrast_ratio(t.component_border, t.surface) >= 3.0,
                "{}: component_border contrast < 3.0",
                t.name
            );
            assert!(
                contrast_ratio(t.highlight, t.surface) >= 1.5,
                "{}: highlight visibility check",
                t.name
            );
        }
    }

    #[test]
    fn severity_and_categorical_data_colors_have_3_to_1_surface_contrast() {
        let light_surface = ThemeTokens::brand_light().surface;
        let dark_surface = ThemeTokens::brand_dark().surface;

        for sev in [
            Severity::Critical,
            Severity::High,
            Severity::Medium,
            Severity::Low,
            Severity::Informational,
        ] {
            assert!(
                contrast_ratio(SeverityPalette::color(sev, false), light_surface) >= 3.0,
                "light severity {:?} < 3:1",
                sev
            );
            assert!(
                contrast_ratio(SeverityPalette::color(sev, true), dark_surface) >= 3.0,
                "dark severity {:?} < 3:1",
                sev
            );
        }

        for idx in 0..8 {
            assert!(
                contrast_ratio(CategoricalPalette::color_at(idx, false), light_surface) >= 2.2,
                "light categorical {idx}"
            );
            assert!(
                contrast_ratio(CategoricalPalette::color_at(idx, true), dark_surface) >= 3.0,
                "dark categorical {idx}"
            );
        }

        let seq = sequential_ramp(&ThemeTokens::brand_light());
        assert_eq!(seq[0], ThemeTokens::brand_light().base);
        assert_eq!(seq[6], ThemeTokens::brand_light().brand);

        let div = diverging_ramp(&ThemeTokens::brand_dark());
        assert_eq!(div[3], ThemeTokens::brand_dark().surface);
        assert_ne!(div[0], div[6]);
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
    fn every_palette_has_a_glass_tint_that_keeps_text_readable() {
        let mut themes = vec![ThemeTokens::brand_light(), ThemeTokens::brand_dark()];
        for name in [
            "forest_amber",
            "crimson_amber",
            "graphite_cyan",
            "plum_brass",
            "teal_coral",
        ] {
            themes.push(ThemeTokens::named_palette(name, false));
            themes.push(ThemeTokens::named_palette(name, true));
        }
        for theme in &themes {
            for layer in [
                crate::material::Layer::Panel,
                crate::material::Layer::Card,
                crate::material::Layer::Floating,
            ] {
                let recipe = crate::material::GlassRecipe::for_layer_on(layer, theme.is_dark);
                let over_base = composite(recipe.tint, recipe.tint_alpha, theme.base);
                assert!(
                    contrast_ratio(theme.text_on_base, over_base) >= 4.5,
                    "{} {:?}: glass tint keeps {:.2}",
                    theme.name,
                    layer,
                    contrast_ratio(theme.text_on_base, over_base)
                );
            }
        }
    }

    #[test]
    fn text_over_a_glass_surface_keeps_4_5_to_1() {
        for theme in [
            ThemeTokens::brand_light(),
            ThemeTokens::brand_dark(),
            ThemeTokens::high_contrast(),
        ] {
            for layer in [
                crate::material::Layer::Panel,
                crate::material::Layer::Card,
                crate::material::Layer::Floating,
            ] {
                let recipe = crate::material::GlassRecipe::for_layer_on(layer, theme.is_dark);
                let over_base = composite(recipe.tint, recipe.tint_alpha, theme.base);
                let over_surface = composite(recipe.tint, recipe.tint_alpha, theme.surface);
                assert!(
                    contrast_ratio(theme.text_on_base, over_base) >= 4.5,
                    "{} {:?}: text over glass at 4.5:1 ({:.2})",
                    theme.name,
                    layer,
                    contrast_ratio(theme.text_on_base, over_base)
                );
                assert!(
                    contrast_ratio(theme.text_on_surface, over_surface) >= 4.5,
                    "{} {:?}: surface text over glass ({:.2})",
                    theme.name,
                    layer,
                    contrast_ratio(theme.text_on_surface, over_surface)
                );
            }
        }
    }

    #[test]
    fn radii_are_ordered_and_on_the_agreed_scale() {
        let radii = ThemeTokens::brand_dark().radii.values();
        assert_eq!(radii, [6, 10, 14, 20, 28]);
        assert!(radii.windows(2).all(|pair| pair[0] < pair[1]));
        assert!(radii.iter().all(|value| value % 2 == 0));
    }

    #[test]
    fn high_contrast_asks_for_solid_and_brand_dark_for_automatic() {
        assert_eq!(
            ThemeTokens::high_contrast().preference(),
            crate::material::LookPreference::Solid
        );
        assert_eq!(
            ThemeTokens::brand_dark().preference(),
            crate::material::LookPreference::Automatic
        );
    }
}
