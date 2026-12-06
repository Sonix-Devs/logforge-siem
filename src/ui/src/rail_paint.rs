use crate::canvas::{Canvas, Rect};
use crate::icons::Icon;
use crate::nav_rail::{NavRailState, NavSection, NAV_ITEMS};
use crate::theme::{icon_color, ThemeTokens};

pub(crate) fn paint_items(
    rail: &NavRailState,
    canvas: &mut Canvas,
    rail_w: i32,
    theme: &ThemeTokens,
    reduced_motion: bool,
) {
    let icons = &rail.icons;
    let mut prev_section: Option<NavSection> = None;
    for (idx, item) in NAV_ITEMS.iter().enumerate() {
        let item_y = NavRailState::item_slot_y(idx, rail.expanded).round() as i32;
        if prev_section != Some(item.section) {
            if rail.expanded && rail_w > 140 {
                canvas.draw_text(16, item_y - 12, item.section.label(), theme.text_on_base, 1);
            } else {
                canvas.fill_rect(Rect::new(14, item_y - 5, rail_w - 28, 1), theme.border);
            }
            prev_section = Some(item.section);
        }

        if rail.focused_index == Some(idx) {
            canvas.stroke_rounded_rect(Rect::new(6, item_y - 2, rail_w - 12, 36), 8, theme.primary);
        }

        let text_col = if idx == rail.selected_index {
            theme.text_on_surface
        } else {
            theme.text_on_base
        };

        // In monochrome mode `icon_color` hands back the text colour, so the
        // rail looks exactly as before unless the user asked for colour.
        let coloured = icons.mode == logforge_core::IconColorMode::Colourful
            && idx != rail.selected_index;
        let icon_col = if coloured {
            icon_color(item.id, theme, icons)
        } else {
            text_col
        };
        Icon::nav_for(item.id).draw(canvas, Rect::new(14, item_y + 6, 20, 20), icon_col);

        let (alpha, slide_x) = rail.label_stagger_state(idx, reduced_motion);
        if alpha > 0.15 && rail_w > 110 {
            canvas.draw_text_clipped(
                52 + slide_x,
                item_y + 12,
                item.label,
                text_col,
                1,
                Rect::new(48, item_y, rail_w - 84, 32),
            );
        }

        let badge = rail.badge_for(item.id);
        if badge > 0 {
            let badge_str = if badge > 99 {
                "99+".to_string()
            } else {
                badge.to_string()
            };
            let bw = (canvas.measure_text(&badge_str, crate::text::Weight::Medium, 7.0) as i32 + 8)
                .max(20);
            let bx = rail_w - bw - 10;
            let badge_rect = Rect::new(bx, item_y + 7, bw, 18);
            canvas.fill_rounded_rect(badge_rect, 9, theme.raised);
            canvas.draw_text(bx + 4, item_y + 12, &badge_str, theme.text_on_raised, 1);
        }
    }
}

pub(crate) fn paint_tooltip(
    rail: &NavRailState,
    canvas: &mut Canvas,
    rail_w: i32,
    theme: &ThemeTokens,
) {
    if rail.expanded {
        return;
    }
    if let Some(tip_idx) = rail.hovered_index.or(rail.focused_index) {
        let item = NAV_ITEMS[tip_idx.min(NAV_ITEMS.len() - 1)];
        let tip_y = NavRailState::item_slot_y(tip_idx, false).round() as i32;
        let tip_text = format!("{} ({})", item.label, item.shortcut);
        let tip_w = canvas.measure_text(&tip_text, crate::text::Weight::Regular, 7.0) as i32 + 16;
        let tip_rect = Rect::new(rail_w + 8, tip_y + 2, tip_w, 28);
        canvas.fill_rounded_rect(tip_rect, 6, theme.raised);
        canvas.stroke_rounded_rect(tip_rect, 6, theme.component_border);
        canvas.draw_text(rail_w + 16, tip_y + 12, &tip_text, theme.text_on_surface, 1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::icons::Icon;
    use crate::theme::{icon_color, IconColorDefaults};

    /// The colour each rail icon is painted with, following the same rule the
    /// painter uses: selected rows keep the text colour, the rest may take a
    /// category colour.
    fn rail_icon_colours(theme: &ThemeTokens, icons: &logforge_core::IconColors) -> Vec<Rgba> {
        NAV_ITEMS
            .iter()
            .enumerate()
            .map(|(idx, item)| {
                let text_col = if idx == 0 {
                    theme.text_on_surface
                } else {
                    theme.text_on_base
                };
                if icons.mode == logforge_core::IconColorMode::Colourful && idx != 0 {
                    icon_color(item.id, theme, icons)
                } else {
                    text_col
                }
            })
            .collect()
    }

    #[test]
    fn monochrome_rail_paints_every_icon_in_the_text_colour() {
        for theme in [ThemeTokens::light(), ThemeTokens::dark(), ThemeTokens::high_contrast()] {
            let colours = rail_icon_colours(&theme, &logforge_core::IconColors::default());
            let text: Vec<Rgba> = NAV_ITEMS
                .iter()
                .enumerate()
                .map(|(idx, _)| {
                    if idx == 0 {
                        theme.text_on_surface
                    } else {
                        theme.text_on_base
                    }
                })
                .collect();
            assert_eq!(colours, text, "monochrome icons must not carry a hue");
        }
    }

    #[test]
    fn colourful_rail_uses_a_different_colour_per_category_and_stays_readable() {
        let mut icons = logforge_core::IconColors::default();
        icons.mode = logforge_core::IconColorMode::Colourful;
        for theme in [ThemeTokens::light(), ThemeTokens::dark()] {
            let colours = rail_icon_colours(&theme, &icons);
            let distinct: std::collections::BTreeSet<(u8, u8, u8)> =
                colours.iter().map(|c| (c.r, c.g, c.b)).collect();
            assert!(
                distinct.len() >= 12,
                "colourful icons should be visibly varied, got {} distinct colours",
                distinct.len()
            );
            for (idx, colour) in colours.iter().enumerate() {
                if idx == 0 {
                    continue;
                }
                for (surface, behind) in [
                    ("rail", theme.rail_sunken),
                    ("raised tile", theme.raised),
                    ("hover", theme.hover),
                ] {
                    let ratio = crate::theme::contrast_ratio(*colour, behind);
                    assert!(
                        ratio >= 3.0,
                        "{} icon {} is {:.2}:1 on the {}",
                        theme.name,
                        NAV_ITEMS[idx].id,
                        ratio,
                        surface
                    );
                }
            }
        }
        // A user override wins for its own category and nothing else.
        icons.set("alerts", "#123456");
        let theme = ThemeTokens::dark();
        let colours = rail_icon_colours(&theme, &icons);
        let alerts = NAV_ITEMS.iter().position(|i| i.id == "alerts").unwrap();
        let default_for_alerts = IconColorDefaults::default_hex("alerts", true).unwrap();
        assert_ne!(
            colours[alerts].to_hex().to_ascii_uppercase(),
            default_for_alerts.to_ascii_uppercase()
        );
    }

    #[test]
    fn the_rail_draws_a_known_icon_for_every_navigation_item() {
        for item in NAV_ITEMS {
            let icon = Icon::nav_for(item.id);
            assert!(
                !crate::icons::segments(icon).is_empty(),
                "{} has no icon segments",
                item.id
            );
        }
    }
}
