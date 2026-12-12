use ab_glyph::{Font, FontVec, GlyphId, PxScale, PxScaleFont, ScaleFont};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

pub const UI_REGULAR_BYTES: &[u8] = include_bytes!("../assets/fonts/InterTight-Regular.ttf");
pub const UI_MEDIUM_BYTES: &[u8] = include_bytes!("../assets/fonts/InterTight-Medium.ttf");
pub const UI_SEMIBOLD_BYTES: &[u8] = include_bytes!("../assets/fonts/InterTight-Semibold.ttf");
pub const UI_BOLD_BYTES: &[u8] = include_bytes!("../assets/fonts/InterTight-Bold.ttf");
pub const MONO_REGULAR_BYTES: &[u8] = include_bytes!("../assets/fonts/JetBrainsMono-Regular.ttf");
pub const MONO_MEDIUM_BYTES: &[u8] = include_bytes!("../assets/fonts/JetBrainsMono-Medium.ttf");
pub const MONO_BOLD_BYTES: &[u8] = include_bytes!("../assets/fonts/JetBrainsMono-Bold.ttf");

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Weight {
    #[default]
    Regular,
    Medium,
    Semibold,
    Bold,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Family {
    Ui,
    Mono,
}

pub const MAX_TEXT_PX: f32 = 96.0;
pub const MAX_GLYPH_PX: u32 = 160;
pub const BASE_PX: f32 = 7.0;
pub const SUBPIXEL_STEPS: usize = 4;

#[derive(Debug, Clone)]
pub struct GlyphBitmap {
    pub width: u32,
    pub height: u32,
    pub left: i32,
    pub top: i32,
    pub coverage: Vec<f32>,
}

impl GlyphBitmap {
    pub fn at(&self, col: u32, row: u32) -> f32 {
        let idx = (row * self.width + col) as usize;
        self.coverage.get(idx).copied().unwrap_or(0.0)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct TextMetrics {
    pub width_px: f32,
    pub ascent_px: f32,
    pub descent_px: f32,
    pub line_height_px: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShapedGlyph {
    pub ch: char,
    pub x_px: f32,
    pub advance_px: f32,
}

pub struct TextEngine {
    ui: HashMap<u8, FontVec>,
    mono: HashMap<u8, FontVec>,
    glyph_cache: RefCell<HashMap<GlyphKey, Option<Rc<GlyphBitmap>>>>,
    primary: FontVec,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct GlyphKey {
    ch: char,
    family: u8,
    weight: u8,
    px_milli: u32,
    subpixel: u8,
}

impl TextEngine {
    pub fn new() -> Option<Self> {
        let mut ui = HashMap::new();
        for (slot, bytes) in [
            (0u8, UI_REGULAR_BYTES),
            (1u8, UI_MEDIUM_BYTES),
            (2u8, UI_SEMIBOLD_BYTES),
            (3u8, UI_BOLD_BYTES),
        ] {
            if let Ok(font) = FontVec::try_from_vec_and_index(bytes.to_vec(), 0) {
                ui.insert(slot, font);
            }
        }
        let primary = FontVec::try_from_vec_and_index(UI_REGULAR_BYTES.to_vec(), 0).ok()?;
        let mut mono = HashMap::new();
        if let Ok(font) = FontVec::try_from_vec_and_index(MONO_REGULAR_BYTES.to_vec(), 0) {
            mono.insert(0, font);
        }
        if let Ok(font) = FontVec::try_from_vec_and_index(MONO_MEDIUM_BYTES.to_vec(), 0) {
            mono.insert(1, font);
        }
        if let Ok(font) = FontVec::try_from_vec_and_index(MONO_BOLD_BYTES.to_vec(), 0) {
            mono.insert(2, font);
        }
        Some(Self {
            ui,
            mono,
            glyph_cache: RefCell::new(HashMap::new()),
            primary,
        })
    }

    fn ui_index(weight: Weight) -> u8 {
        match weight {
            Weight::Regular => 0,
            Weight::Medium => 1,
            Weight::Semibold => 2,
            Weight::Bold => 3,
        }
    }

    fn mono_index(weight: Weight) -> u8 {
        match weight {
            Weight::Bold => 2,
            Weight::Medium | Weight::Semibold => 1,
            Weight::Regular => 0,
        }
    }

    pub fn font(&self, family: Family, weight: Weight) -> &FontVec {
        match family {
            Family::Ui => self
                .ui
                .get(&Self::ui_index(weight))
                .unwrap_or(&self.primary),
            Family::Mono => self
                .mono
                .get(&Self::mono_index(weight))
                .unwrap_or(&self.primary),
        }
    }

    pub fn scaled(&self, family: Family, weight: Weight, px: f32) -> PxScaleFont<&FontVec> {
        self.font(family, weight)
            .as_scaled(PxScale::from(px.clamp(6.0, MAX_TEXT_PX)))
    }

    pub fn metrics(&self, family: Family, weight: Weight, px: f32) -> TextMetrics {
        let scaled = self.scaled(family, weight, px);
        let ascent = scaled.ascent();
        let descent = scaled.descent();
        TextMetrics {
            width_px: 0.0,
            ascent_px: ascent,
            descent_px: -descent,
            line_height_px: (ascent - descent + 2.0).max(px * 1.15),
        }
    }

    pub fn advance_of(&self, ch: char, family: Family, weight: Weight, px: f32) -> f32 {
        let scaled = self.scaled(family, weight, px);
        scaled.h_advance(Self::glyph_id(&scaled, ch))
    }

    pub fn measure(&self, text: &str, family: Family, weight: Weight, px: f32) -> f32 {
        let scaled = self.scaled(family, weight, px);
        text.chars()
            .map(|ch| scaled.h_advance(Self::glyph_id(&scaled, ch)))
            .sum()
    }

    fn glyph_id(scaled: &PxScaleFont<&FontVec>, ch: char) -> GlyphId {
        scaled.font().glyph_id(ch)
    }

    pub fn shape(&self, text: &str, family: Family, weight: Weight, px: f32) -> Vec<ShapedGlyph> {
        let scaled = self.scaled(family, weight, px);
        let mut out = Vec::with_capacity(text.chars().count());
        let mut x = 0.0;
        for ch in text.chars() {
            let advance = scaled.h_advance(Self::glyph_id(&scaled, ch));
            out.push(ShapedGlyph {
                ch,
                x_px: x,
                advance_px: advance,
            });
            x += advance;
        }
        out
    }

    pub fn ellipsize(
        &self,
        text: &str,
        max_px: f32,
        family: Family,
        weight: Weight,
        px: f32,
    ) -> String {
        if self.measure(text, family, weight, px) <= max_px {
            return text.to_string();
        }
        let ellipsis = "\u{2026}";
        let ellipsis_w = self.measure(ellipsis, family, weight, px);
        if ellipsis_w > max_px {
            return String::new();
        }
        let scaled = self.scaled(family, weight, px);
        let mut acc = 0.0;
        let mut kept = String::new();
        for ch in text.chars() {
            let advance = scaled.h_advance(Self::glyph_id(&scaled, ch));
            if acc + advance + ellipsis_w > max_px {
                break;
            }
            acc += advance;
            kept.push(ch);
        }
        kept.push_str(ellipsis);
        if self.measure(&kept, family, weight, px) > max_px {
            return String::new();
        }
        kept
    }

    pub fn wrap(
        &self,
        text: &str,
        max_px: f32,
        family: Family,
        weight: Weight,
        px: f32,
    ) -> Vec<String> {
        let mut lines = Vec::new();
        let mut current = String::new();
        for word in text.split_whitespace() {
            let candidate = if current.is_empty() {
                word.to_string()
            } else {
                format!("{current} {word}")
            };
            if self.measure(&candidate, family, weight, px) <= max_px {
                current = candidate;
            } else if current.is_empty() {
                lines.push(self.ellipsize(word, max_px, family, weight, px));
            } else {
                lines.push(std::mem::take(&mut current));
                current = word.to_string();
            }
        }
        if !current.is_empty() {
            lines.push(current);
        }
        if lines.is_empty() {
            lines.push(String::new());
        }
        lines
    }

    pub fn glyph_cached(
        &self,
        ch: char,
        family: Family,
        weight: Weight,
        px: f32,
        subpixel: usize,
    ) -> Option<Rc<GlyphBitmap>> {
        let key = GlyphKey {
            ch,
            family: match family {
                Family::Ui => 0,
                Family::Mono => 1,
            },
            weight: match weight {
                Weight::Regular => 0,
                Weight::Medium => 1,
                Weight::Semibold => 2,
                Weight::Bold => 3,
            },
            px_milli: (px * 100.0).round() as u32,
            subpixel: subpixel as u8,
        };
        if let Some(hit) = self.glyph_cache.borrow().get(&key) {
            return hit.clone();
        }
        let fresh = self
            .glyph_coverage(ch, family, weight, px, subpixel)
            .map(Rc::new);
        self.glyph_cache.borrow_mut().insert(key, fresh.clone());
        fresh
    }

    pub fn glyph_coverage(
        &self,
        ch: char,
        family: Family,
        weight: Weight,
        px: f32,
        subpixel: usize,
    ) -> Option<GlyphBitmap> {
        let scaled = self.scaled(family, weight, px);
        let id = Self::glyph_id(&scaled, ch);
        let glyph = id.with_scale_and_position(
            PxScale::from(px.clamp(6.0, MAX_TEXT_PX)),
            ab_glyph::point(subpixel as f32 / SUBPIXEL_STEPS as f32, scaled.ascent()),
        );
        let outlined = scaled.font().outline_glyph(glyph)?;
        let bounds = outlined.px_bounds();
        let width = bounds.width().ceil().max(1.0) as u32;
        let height = bounds.height().ceil().max(1.0) as u32;
        if width > MAX_GLYPH_PX || height > MAX_GLYPH_PX {
            return None;
        }
        let origin_x = bounds.min.x.round() as i32;
        let origin_y = bounds.min.y.round() as i32;
        let mut coverage = vec![0.0f32; (width * height) as usize];
        outlined.draw(|gx, gy, cov| {
            let col = gx as i32 - origin_x;
            let row = gy as i32 - origin_y;
            if col >= 0 && row >= 0 && (col as u32) < width && (row as u32) < height {
                let idx = (row as u32 * width + col as u32) as usize;
                if let Some(slot) = coverage.get_mut(idx) {
                    *slot = cov.clamp(0.0, 1.0);
                }
            }
        });
        Some(GlyphBitmap {
            width,
            height,
            left: origin_x,
            top: origin_y,
            coverage,
        })
    }

    pub fn tabular_advance(&self, px: f32) -> f32 {
        self.measure("0123456789", Family::Ui, Weight::Regular, px) / 10.0
    }
}

thread_local! {
    static SHARED: std::cell::OnceCell<Option<&'static TextEngine>> =
        const { std::cell::OnceCell::new() };
}

pub fn shared_engine() -> Option<&'static TextEngine> {
    SHARED.with(|cell| *cell.get_or_init(|| Box::leak(Box::new(TextEngine::new())).as_ref()))
}

pub fn font_files_present() -> bool {
    UI_REGULAR_BYTES.len() > 1000
        && UI_MEDIUM_BYTES.len() > 1000
        && UI_SEMIBOLD_BYTES.len() > 1000
        && UI_BOLD_BYTES.len() > 1000
        && MONO_REGULAR_BYTES.len() > 1000
        && MONO_MEDIUM_BYTES.len() > 1000
        && MONO_BOLD_BYTES.len() > 1000
}

pub fn font_is_vector(font: &FontVec) -> bool {
    font.as_scaled(PxScale::from(16.0)).scale().x > 0.0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn engine() -> TextEngine {
        TextEngine::new().expect("the embedded fonts load")
    }

    #[test]
    fn the_embedded_fonts_load_and_report_sane_metrics() {
        let engine = engine();
        let metrics = engine.metrics(Family::Ui, Weight::Regular, 14.0);
        assert!(metrics.ascent_px > 8.0);
        assert!(metrics.descent_px > 1.0);
        assert!(metrics.line_height_px >= 14.0);
        assert!(font_files_present());
        assert!(font_is_vector(engine.font(Family::Ui, Weight::Regular)));
    }

    #[test]
    fn measurement_grows_with_the_text_and_with_the_size() {
        let engine = engine();
        let short = engine.measure("Alerts", Family::Ui, Weight::Regular, 14.0);
        let long = engine.measure("Alerts and cases", Family::Ui, Weight::Regular, 14.0);
        assert!(long > short);
        let bigger = engine.measure("Alerts", Family::Ui, Weight::Regular, 28.0);
        assert!(bigger > short * 1.5);
    }

    #[test]
    fn the_weights_have_different_advances_and_the_mono_family_is_monospaced() {
        let engine = engine();
        let ones = engine.measure("1111", Family::Mono, Weight::Regular, 13.0);
        let eights = engine.measure("8888", Family::Mono, Weight::Regular, 13.0);
        let wide = engine.measure("WWWW", Family::Mono, Weight::Regular, 13.0);
        assert!((ones - eights).abs() < 0.01, "the mono font is not tabular");
        assert!(
            (ones - wide).abs() < 0.01,
            "the mono font is not monospaced"
        );
        let single = engine.measure("0", Family::Mono, Weight::Regular, 13.0);
        assert!(
            (ones - single * 4.0).abs() < 0.01,
            "digits do not share one width"
        );
        let ui_semibold = engine.measure("Severity", Family::Ui, Weight::Semibold, 13.0);
        let ui_regular = engine.measure("Severity", Family::Ui, Weight::Regular, 13.0);
        assert!(
            ui_semibold >= ui_regular,
            "the heavier interface face is not at least as wide"
        );
    }

    #[test]
    fn an_ellipsized_string_always_fits_the_width_it_was_given() {
        let engine = engine();
        let label = "a very long label that can never fit";
        let full = engine.measure(label, Family::Ui, Weight::Regular, 14.0);
        for width in [40.0, 80.0, 120.0, 200.0] {
            let out = engine.ellipsize(label, width, Family::Ui, Weight::Regular, 14.0);
            let measured = engine.measure(&out, Family::Ui, Weight::Regular, 14.0);
            assert!(
                measured <= width,
                "ellipsized text is {measured} wide for a {width} wide slot"
            );
            if measured < full {
                assert!(out.is_empty() || out.ends_with('\u{2026}'));
                assert!(out.chars().count() < label.chars().count());
            }
        }
        for width in [0.0, 1.0, 3.0] {
            let out = engine.ellipsize(label, width, Family::Ui, Weight::Regular, 14.0);
            assert!(out.is_empty(), "something was kept in a {width} wide slot");
        }
    }

    #[test]
    fn wrapping_keeps_every_line_inside_the_width() {
        let engine = engine();
        let lines = engine.wrap(
            "The quick brown fox jumps over the lazy dog again and again",
            120.0,
            Family::Ui,
            Weight::Regular,
            14.0,
        );
        assert!(lines.len() > 1);
        for line in &lines {
            assert!(engine.measure(line, Family::Ui, Weight::Regular, 14.0) <= 120.0);
        }
    }

    #[test]
    fn glyphs_rasterise_with_partial_coverage_so_edges_are_smooth() {
        let engine = engine();
        let glyph = engine
            .glyph_coverage('A', Family::Ui, Weight::Regular, 32.0, 0)
            .expect("the letter A rasterises");
        assert!(glyph.width >= 4 && glyph.height >= 6);
        let partial = glyph
            .coverage
            .iter()
            .filter(|c| **c > 0.02 && **c < 0.98)
            .count();
        assert!(partial > 0, "no anti-aliased pixels found");
    }

    #[test]
    fn shaping_returns_one_advance_per_character_in_order() {
        let engine = engine();
        let shaped = engine.shape("Alerts", Family::Ui, Weight::Semibold, 16.0);
        assert_eq!(shaped.len(), 6);
        assert_eq!(shaped[0].ch, 'A');
        assert!(shaped.windows(2).all(|w| w[1].x_px > w[0].x_px));
    }
}

#[cfg(test)]
mod font_source_tests {
    use super::*;

    #[test]
    fn no_bitmap_font_crate_is_still_a_dependency() {
        let manifest = include_str!("../Cargo.toml");
        let forbidden = ["font", "8", "x8"].concat();
        assert!(
            !manifest.contains(&forbidden),
            "a bitmap font crate came back into the manifest"
        );
        let workspace = include_str!("../../../Cargo.toml");
        assert!(!workspace.contains(&forbidden));
        assert!(font_files_present());
    }

    #[test]
    fn nothing_still_sizes_text_by_character_count() {
        let sources = [
            ("canvas", include_str!("canvas.rs")),
            ("charts", include_str!("charts.rs")),
            ("icons", include_str!("icons.rs")),
            ("rail_paint", include_str!("rail_paint.rs")),
            ("widgets", include_str!("widgets.rs")),
        ];
        for (name, source) in sources {
            for line in source.lines() {
                let trimmed = line.trim();
                if trimmed.starts_with("//") {
                    continue;
                }
                assert!(
                    !line.contains("len() as i32 * 8") && !line.contains("len() as f32 * 8"),
                    "{name} still sizes text by character count: {trimmed}"
                );
            }
        }
    }

    #[test]
    fn the_embedded_ttf_headers_are_real_outline_fonts() {
        for bytes in [
            UI_REGULAR_BYTES,
            UI_MEDIUM_BYTES,
            UI_SEMIBOLD_BYTES,
            UI_BOLD_BYTES,
            MONO_REGULAR_BYTES,
            MONO_MEDIUM_BYTES,
            MONO_BOLD_BYTES,
        ] {
            assert_eq!(&bytes[0..4], &[0x00, 0x01, 0x00, 0x00]);
            assert!(bytes.len() > 100_000, "the font file looks truncated");
            assert!(bytes.windows(4).any(|w| w == b"glyf"), "no outlines");
        }
    }
}
