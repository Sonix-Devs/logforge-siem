use crate::canvas::Canvas;
use crate::material::{Look, LookPreference};
use crate::nav_rail::{RAIL_COLLAPSED_WIDTH, RAIL_EXPANDED_WIDTH};
use crate::theme::ThemeTokens;
use logforge_core::{IconColorMode, IconColors};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Breakpoint {
    Medium,
    Expanded,
}

impl Breakpoint {
    pub fn width(self) -> u32 {
        match self {
            Breakpoint::Medium => 960,
            Breakpoint::Expanded => 1440,
        }
    }

    pub fn rail_width(self, expanded: bool) -> i32 {
        if expanded {
            RAIL_EXPANDED_WIDTH as i32
        } else {
            RAIL_COLLAPSED_WIDTH as i32
        }
    }

    pub fn height(self) -> u32 {
        900
    }

    pub fn name(self) -> &'static str {
        match self {
            Breakpoint::Medium => "medium",
            Breakpoint::Expanded => "expanded",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScreenId {
    Overview,
    Search,
    Alerts,
    Cases,
    Settings,
    Palette,
    EmptyState,
    ErrorState,
}

impl ScreenId {
    pub const ALL: [Self; 8] = [
        Self::Overview,
        Self::Search,
        Self::Alerts,
        Self::Cases,
        Self::Settings,
        Self::Palette,
        Self::EmptyState,
        Self::ErrorState,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Overview => "overview",
            Self::Search => "search",
            Self::Alerts => "alerts",
            Self::Cases => "cases",
            Self::Settings => "settings",
            Self::Palette => "palette",
            Self::EmptyState => "empty-state",
            Self::ErrorState => "error-state",
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Self::Overview => "Overview",
            Self::Search => "Search",
            Self::Alerts => "Alerts",
            Self::Cases => "Cases",
            Self::Settings => "Settings",
            Self::Palette => "Command palette",
            Self::EmptyState => "Empty state",
            Self::ErrorState => "Error state",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LookVariant {
    pub look: Look,
    pub dark: bool,
    pub icons: IconColorMode,
}

impl LookVariant {
    pub const ALL: [Self; 8] = [
        Self::new(Look::Solid, false, IconColorMode::Monochrome),
        Self::new(Look::Solid, true, IconColorMode::Monochrome),
        Self::new(Look::Glass, false, IconColorMode::Monochrome),
        Self::new(Look::Glass, true, IconColorMode::Monochrome),
        Self::new(Look::Solid, false, IconColorMode::Colourful),
        Self::new(Look::Solid, true, IconColorMode::Colourful),
        Self::new(Look::Glass, false, IconColorMode::Colourful),
        Self::new(Look::Glass, true, IconColorMode::Colourful),
    ];

    pub const fn new(look: Look, dark: bool, icons: IconColorMode) -> Self {
        Self { look, dark, icons }
    }

    pub fn icon_colors(self) -> IconColors {
        IconColors {
            mode: self.icons,
            ..IconColors::default()
        }
    }

    pub fn file_tag(self) -> &'static str {
        match (self.look, self.dark, self.icons) {
            (Look::Solid, false, IconColorMode::Monochrome) => "light-solid-mono",
            (Look::Solid, true, IconColorMode::Monochrome) => "dark-solid-mono",
            (Look::Glass, false, IconColorMode::Monochrome) => "light-glass-mono",
            (Look::Glass, true, IconColorMode::Monochrome) => "dark-glass-mono",
            (Look::Solid, false, IconColorMode::Colourful) => "light-solid-hue",
            (Look::Solid, true, IconColorMode::Colourful) => "dark-solid-hue",
            (Look::Glass, false, IconColorMode::Colourful) => "light-glass-hue",
            (Look::Glass, true, IconColorMode::Colourful) => "dark-glass-hue",
        }
    }

    pub fn theme(self) -> ThemeTokens {
        if self.dark {
            ThemeTokens::dark()
        } else {
            ThemeTokens::light()
        }
    }

    pub fn preference(self) -> LookPreference {
        match self.look {
            Look::Solid => LookPreference::Solid,
            Look::Glass => LookPreference::Glass,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shot {
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub screen: &'static str,
    pub breakpoint: &'static str,
    pub look: &'static str,
    pub dark: bool,
    pub icons: IconColorMode,
    pub png: Vec<u8>,
}

pub fn shot_name(screen: ScreenId, breakpoint: Breakpoint, variant: LookVariant) -> String {
    format!(
        "screen-{}-{}-{}",
        screen.name(),
        breakpoint.name(),
        variant.file_tag()
    )
}

pub fn collection() -> Vec<(ScreenId, Breakpoint, LookVariant)> {
    let mut jobs = Vec::with_capacity(ScreenId::ALL.len() * 2 * LookVariant::ALL.len());
    for screen in ScreenId::ALL {
        for breakpoint in [Breakpoint::Medium, Breakpoint::Expanded] {
            for variant in LookVariant::ALL {
                jobs.push((screen, breakpoint, variant));
            }
        }
    }
    jobs
}

pub fn render_shot(screen: ScreenId, breakpoint: Breakpoint, variant: LookVariant) -> Shot {
    let theme = variant.theme();
    let mut canvas = Canvas::new(breakpoint.width(), breakpoint.height(), theme.base);
    crate::gallery_scene::paint_scene(&mut canvas, screen, breakpoint, variant, &theme);
    let name = shot_name(screen, breakpoint, variant);
    let png = canvas
        .encode_png()
        .unwrap_or_else(|error| panic!("encode {name}: {error}"));
    Shot {
        name,
        width: canvas.width(),
        height: canvas.height(),
        screen: screen.title(),
        breakpoint: breakpoint.name(),
        look: match variant.look {
            Look::Solid => "Solid",
            Look::Glass => "Glass",
        },
        dark: variant.dark,
        icons: variant.icons,
        png,
    }
}

pub fn paint_window_scene(
    canvas: &mut Canvas,
    area: crate::canvas::Rect,
    screen: ScreenId,
    variant: LookVariant,
) {
    let theme = variant.theme();
    let mut inner = Canvas::new(area.w.max(1) as u32, area.h.max(1) as u32, theme.base);
    crate::gallery_scene::paint_scene(&mut inner, screen, Breakpoint::Expanded, variant, &theme);
    canvas.blit_canvas(area.x, area.y, &inner, area);
}

pub fn render_all() -> Vec<Shot> {
    collection()
        .into_iter()
        .map(|(screen, breakpoint, variant)| render_shot(screen, breakpoint, variant))
        .collect()
}

pub fn manifest(shots: &[Shot]) -> String {
    let mut text = String::from("name\twidth\theight\tscreen\tbreakpoint\tlook\ttheme\n");
    for shot in shots {
        text.push_str(&format!(
            "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\n",
            shot.name,
            shot.width,
            shot.height,
            shot.screen,
            shot.breakpoint,
            shot.look,
            if shot.dark { "Dark" } else { "Light" },
            if shot.icons == IconColorMode::Colourful {
                "Colourful"
            } else {
                "Monochrome"
            }
        ));
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_screen_is_rendered_at_both_breakpoints_every_look_and_both_icon_modes() {
        let jobs = collection();
        assert_eq!(jobs.len(), 8 * 2 * 8);
        let mut names: Vec<String> = jobs
            .iter()
            .map(|(screen, breakpoint, variant)| shot_name(*screen, *breakpoint, *variant))
            .collect();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), 128);
    }

    #[test]
    fn a_shot_is_a_png_of_the_requested_size() {
        let shot = render_shot(ScreenId::Overview, Breakpoint::Medium, LookVariant::ALL[1]);
        assert_eq!(shot.width, 960);
        assert_eq!(shot.height, 900);
        assert!(shot.png.starts_with(&[0x89, b'P', b'N', b'G']));
        assert_eq!(shot.name, "screen-overview-medium-dark-solid-mono");
    }

    #[test]
    fn the_manifest_has_one_row_per_shot() {
        let shots = [
            render_shot(ScreenId::Search, Breakpoint::Expanded, LookVariant::ALL[2]),
            render_shot(ScreenId::Alerts, Breakpoint::Medium, LookVariant::ALL[3]),
        ];
        let text = manifest(&shots);
        assert_eq!(text.lines().count(), 3);
        assert!(text.contains("screen-search-expanded-light-glass-mono"));
        assert!(text.contains("Dark"));
    }
}
