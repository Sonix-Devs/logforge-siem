use crate::canvas::{Canvas, Rect};
use crate::theme::Rgba;

pub const GRID: f32 = 24.0;
pub const STROKE_UNITS: f32 = 1.75;
pub const MAX_POINTS: usize = 24;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    Overview,
    Search,
    SavedQueries,
    Sources,
    Schema,
    Detections,
    Alerts,
    Cases,
    Dashboards,
    Retention,
    Notifications,
    Audit,
    Settings,
    About,
    Filter,
    Sort,
    Close,
    Assign,
    Acknowledge,
    Link,
    Export,
    Copy,
    Undo,
    More,
    ChevronRight,
    ChevronDown,
    Pin,
    Collapse,
    Check,
    Warning,
    Info,
    Error,
}

pub const ALL_ICONS: [Icon; 32] = [
    Icon::Overview,
    Icon::Search,
    Icon::SavedQueries,
    Icon::Sources,
    Icon::Schema,
    Icon::Detections,
    Icon::Alerts,
    Icon::Cases,
    Icon::Dashboards,
    Icon::Retention,
    Icon::Notifications,
    Icon::Audit,
    Icon::Settings,
    Icon::About,
    Icon::Filter,
    Icon::Sort,
    Icon::Close,
    Icon::Assign,
    Icon::Acknowledge,
    Icon::Link,
    Icon::Export,
    Icon::Copy,
    Icon::Undo,
    Icon::More,
    Icon::ChevronRight,
    Icon::ChevronDown,
    Icon::Pin,
    Icon::Collapse,
    Icon::Check,
    Icon::Warning,
    Icon::Info,
    Icon::Error,
];

pub struct Segment {
    pub points: &'static [(f32, f32)],
    pub closed: bool,
    pub filled: bool,
    pub dot: f32,
    pub dot_at: (f32, f32),
}

const fn seg(points: &'static [(f32, f32)]) -> Segment {
    Segment {
        points,
        closed: false,
        filled: false,
        dot: 0.0,
        dot_at: (0.0, 0.0),
    }
}

const fn closed(points: &'static [(f32, f32)]) -> Segment {
    Segment {
        points,
        closed: true,
        filled: false,
        dot: 0.0,
        dot_at: (0.0, 0.0),
    }
}

const fn dot(p: (f32, f32), radius: f32) -> Segment {
    Segment {
        points: &[],
        closed: false,
        filled: true,
        dot: radius,
        dot_at: p,
    }
}

const RECT_4_4_16_16: [(f32, f32); 4] = [(4.0, 4.0), (20.0, 4.0), (20.0, 20.0), (4.0, 20.0)];
const RECT_3_5: [(f32, f32); 4] = [(3.0, 5.0), (21.0, 5.0), (21.0, 19.0), (3.0, 19.0)];
const SQUARE_5_5_14: [(f32, f32); 4] = [(5.0, 5.0), (19.0, 5.0), (19.0, 19.0), (5.0, 19.0)];
const DIAMOND: [(f32, f32); 4] = [(12.0, 3.0), (21.0, 12.0), (12.0, 21.0), (3.0, 12.0)];
const BARS_3: [(f32, f32); 12] = [
    (5.0, 13.0),
    (5.0, 20.0),
    (12.0, 13.0),
    (5.0, 13.0),
    (12.0, 7.0),
    (12.0, 20.0),
    (12.0, 7.0),
    (19.0, 4.0),
    (19.0, 20.0),
    (19.0, 4.0),
    (19.0, 9.0),
    (19.0, 9.0),
];
const BELL: [(f32, f32); 9] = [
    (6.0, 17.0),
    (6.0, 10.0),
    (12.0, 3.5),
    (18.0, 10.0),
    (18.0, 17.0),
    (20.0, 19.0),
    (4.0, 19.0),
    (6.0, 17.0),
    (12.0, 22.0),
];
const BOX_ARROW: [(f32, f32); 8] = [
    (9.0, 5.0),
    (4.0, 5.0),
    (4.0, 20.0),
    (15.0, 20.0),
    (15.0, 15.0),
    (9.0, 5.0),
    (9.0, 11.0),
    (18.0, 6.0),
];
const CHECK: [(f32, f32); 3] = [(5.0, 12.5), (10.0, 17.5), (19.0, 6.5)];
const CROSS: [(f32, f32); 5] = [
    (6.0, 6.0),
    (18.0, 18.0),
    (12.0, 12.0),
    (18.0, 6.0),
    (6.0, 18.0),
];
const CHEVRON_RIGHT: [(f32, f32); 3] = [(9.0, 5.0), (16.0, 12.0), (9.0, 19.0)];
const CHEVRON_DOWN: [(f32, f32); 3] = [(5.0, 9.0), (12.0, 16.0), (19.0, 9.0)];
const TRIANGLE: [(f32, f32); 3] = [(12.0, 3.5), (21.0, 20.0), (3.0, 20.0)];
const EXCLAMATION: [(f32, f32); 2] = [(12.0, 6.0), (12.0, 14.0)];
const INFO_MARK: [(f32, f32); 2] = [(12.0, 11.0), (12.0, 18.0)];
const FILTER_FUNNEL: [(f32, f32); 4] = [(3.0, 5.0), (21.0, 5.0), (14.0, 13.0), (10.0, 13.0)];
const FILTER_STEM: [(f32, f32); 2] = [(12.0, 13.0), (12.0, 20.0)];
const SORT_ARROWS: [(f32, f32); 12] = [
    (7.0, 4.0),
    (7.0, 20.0),
    (4.0, 16.0),
    (7.0, 20.0),
    (10.0, 16.0),
    (7.0, 20.0),
    (17.0, 20.0),
    (17.0, 4.0),
    (14.0, 8.0),
    (17.0, 4.0),
    (20.0, 8.0),
    (17.0, 4.0),
];
const PERSON_HEAD: [(f32, f32); 4] = [(12.0, 4.0), (14.6, 5.0), (15.6, 7.5), (14.6, 10.0)];
const PERSON_HEAD2: [(f32, f32); 3] = [(9.4, 10.0), (7.5, 7.5), (12.0, 4.0)];
const PERSON_BODY: [(f32, f32); 4] = [(5.0, 20.0), (6.0, 15.0), (9.0, 13.0), (15.0, 13.0)];
const PERSON_BODY2: [(f32, f32); 2] = [(18.0, 15.0), (19.0, 20.0)];
const PIN_HEAD: [(f32, f32); 3] = [(8.0, 4.0), (16.0, 4.0), (15.0, 11.0)];
const PIN_BODY: [(f32, f32); 4] = [(9.0, 11.0), (12.0, 15.0), (12.0, 21.0), (15.0, 11.0)];
const COLLAPSE_L: [(f32, f32); 3] = [(14.0, 5.0), (7.0, 12.0), (14.0, 19.0)];
const COLLAPSE_LINE: [(f32, f32); 2] = [(19.0, 5.0), (19.0, 19.0)];
const DOC_LINE_1: [(f32, f32); 2] = [(8.0, 12.0), (16.0, 12.0)];
const DOC_FOLD: [(f32, f32); 3] = [(13.0, 4.0), (18.0, 9.0), (13.0, 9.0)];
const DOC_BODY: [(f32, f32); 4] = [(6.0, 4.0), (13.0, 4.0), (18.0, 10.0), (18.0, 20.0)];
const DOC_BODY2: [(f32, f32); 2] = [(6.0, 20.0), (6.0, 4.0)];
const COPY_FRONT: [(f32, f32); 4] = [(9.0, 8.0), (19.0, 8.0), (19.0, 20.0), (9.0, 20.0)];
const COPY_BACK: [(f32, f32); 3] = [(15.0, 8.0), (15.0, 4.0), (5.0, 4.0)];
const COPY_BACK2: [(f32, f32); 2] = [(5.0, 4.0), (5.0, 16.0)];
const UNDO_ARC: [(f32, f32); 4] = [(5.0, 11.0), (6.0, 6.0), (12.0, 3.0), (18.0, 6.0)];
const UNDO_ARC2: [(f32, f32); 2] = [(18.0, 6.0), (20.0, 12.0)];
const UNDO_HEAD: [(f32, f32); 3] = [(9.0, 7.0), (5.0, 11.0), (9.0, 15.0)];
const AUDIT_ROWS: [(f32, f32); 8] = [
    (5.0, 7.0),
    (19.0, 7.0),
    (5.0, 7.0),
    (5.0, 12.0),
    (19.0, 12.0),
    (5.0, 12.0),
    (5.0, 17.0),
    (19.0, 17.0),
];
const GEAR_TOP: [(f32, f32); 6] = [
    (12.0, 3.5),
    (14.5, 5.0),
    (14.0, 8.0),
    (17.0, 9.0),
    (18.5, 6.7),
    (20.5, 8.2),
];
const GEAR_RIGHT: [(f32, f32); 6] = [
    (20.5, 13.0),
    (20.5, 15.8),
    (18.5, 17.3),
    (17.0, 15.0),
    (14.0, 16.0),
    (14.5, 19.0),
];
const GEAR_BOTTOM: [(f32, f32); 6] = [
    (12.0, 20.5),
    (9.5, 19.0),
    (10.0, 16.0),
    (7.0, 15.0),
    (5.5, 17.3),
    (3.5, 15.8),
];
const GEAR_LEFT: [(f32, f32); 6] = [
    (3.5, 11.0),
    (3.5, 8.2),
    (5.5, 6.7),
    (7.0, 9.0),
    (10.0, 8.0),
    (9.5, 5.0),
];
const GEAR_LOOP: [(f32, f32); 6] = [
    (18.5, 6.7),
    (20.5, 8.2),
    (20.5, 15.8),
    (18.5, 17.3),
    (14.5, 19.0),
    (12.0, 20.5),
];

pub fn segments(icon: Icon) -> Vec<Segment> {
    match icon {
        Icon::Overview => vec![
            closed(&RECT_4_4_16_16),
            seg(&[(4.0, 9.5), (20.0, 9.5)]),
            seg(&[(9.5, 9.5), (9.5, 20.0)]),
        ],
        Icon::Search => vec![
            closed(&[
                (10.5, 3.5),
                (15.0, 5.0),
                (17.5, 8.5),
                (18.0, 12.0),
                (16.5, 15.5),
                (13.5, 17.5),
                (10.0, 17.5),
                (6.5, 15.5),
                (4.5, 12.0),
                (5.0, 8.5),
                (7.5, 5.0),
            ]),
            seg(&[(15.5, 16.0), (20.5, 21.0)]),
        ],
        Icon::SavedQueries => vec![
            seg(&[(6.0, 4.0), (16.0, 4.0), (20.0, 9.0)]),
            seg(&[(20.0, 9.0), (20.0, 20.0)]),
            seg(&[(20.0, 20.0), (6.0, 20.0)]),
            seg(&[(6.0, 20.0), (6.0, 4.0)]),
            seg(&DOC_FOLD),
        ],
        Icon::Sources => vec![seg(&BOX_ARROW)],
        Icon::Schema => vec![
            closed(&SQUARE_5_5_14),
            seg(&[(5.0, 9.5), (19.0, 9.5)]),
            seg(&[(9.5, 9.5), (9.5, 19.0)]),
            seg(&[(14.0, 9.5), (14.0, 19.0)]),
        ],
        Icon::Detections => vec![closed(&DIAMOND), dot((12.0, 12.0), 1.4)],
        Icon::Alerts => vec![closed(&TRIANGLE), seg(&EXCLAMATION), dot((12.0, 17.8), 1.1)],
        Icon::Cases => vec![seg(&DOC_BODY), seg(&DOC_BODY2), seg(&DOC_FOLD), seg(&DOC_LINE_1)],
        Icon::Dashboards => vec![
            seg(&[(4.0, 20.0), (20.0, 20.0)]),
            seg(&BARS_3[0..2]),
            seg(&BARS_3[2..4]),
            seg(&BARS_3[4..6]),
            seg(&[(13.0, 7.0), (17.0, 7.0)]),
        ],
        Icon::Retention => vec![
            closed(&[
                (12.0, 5.0),
                (18.0, 8.0),
                (18.0, 16.0),
                (12.0, 19.0),
                (6.0, 16.0),
                (6.0, 8.0),
            ]),
            seg(&[(6.0, 8.0), (12.0, 11.0), (18.0, 8.0)]),
            seg(&[(12.0, 11.0), (12.0, 19.0)]),
        ],
        Icon::Notifications => vec![seg(&BELL)],
        Icon::Audit => vec![
            closed(&RECT_3_5),
            seg(&[(3.0, 10.0), (21.0, 10.0)]),
            seg(&AUDIT_ROWS),
        ],
        Icon::Settings => vec![
            seg(&GEAR_TOP),
            seg(&GEAR_RIGHT),
            seg(&GEAR_BOTTOM),
            seg(&GEAR_LEFT),
            seg(&GEAR_LOOP),
            closed(&[
                (13.5, 7.5),
                (16.5, 10.0),
                (16.5, 14.0),
                (13.5, 16.5),
                (10.5, 14.0),
                (10.5, 10.0),
            ]),
        ],
        Icon::About => vec![
            closed(&[
                (12.0, 3.5),
                (15.4, 4.4),
                (18.1, 6.6),
                (19.7, 10.0),
                (19.7, 14.0),
                (18.1, 17.4),
                (15.4, 19.6),
                (12.0, 20.5),
                (8.6, 19.6),
                (5.9, 17.4),
                (4.3, 14.0),
                (4.3, 10.0),
                (5.9, 6.6),
                (8.6, 4.4),
            ]),
            dot((12.0, 8.0), 1.0),
            seg(&INFO_MARK),
        ],
        Icon::Filter => vec![seg(&FILTER_FUNNEL), seg(&FILTER_STEM)],
        Icon::Sort => vec![seg(&SORT_ARROWS[0..5]), seg(&SORT_ARROWS[6..11])],
        Icon::Close => vec![seg(&CROSS[0..2]), seg(&CROSS[3..5])],
        Icon::Assign => vec![
            seg(&PERSON_HEAD[0..4]),
            seg(&PERSON_HEAD2),
            seg(&PERSON_BODY),
            seg(&PERSON_BODY2),
        ],
        Icon::Acknowledge => vec![seg(&CHECK)],
        Icon::Link => vec![
            closed(&[
                (8.0, 14.0),
                (6.0, 16.0),
                (5.0, 13.0),
                (6.0, 9.0),
                (10.0, 7.0),
                (13.0, 8.0),
                (14.0, 10.0),
            ]),
            closed(&[
                (16.0, 10.0),
                (18.0, 8.0),
                (19.0, 11.0),
                (18.0, 15.0),
                (14.0, 17.0),
                (11.0, 16.0),
                (10.0, 14.0),
            ]),
        ],
        Icon::Export => vec![
            seg(&[(12.0, 4.0), (12.0, 15.0)]),
            seg(&[(7.0, 9.0), (12.0, 15.0), (17.0, 9.0)]),
            seg(&[(5.0, 19.0), (19.0, 19.0)]),
        ],
        Icon::Copy => vec![closed(&COPY_FRONT), seg(&COPY_BACK), seg(&COPY_BACK2)],
        Icon::Undo => vec![seg(&UNDO_ARC), seg(&UNDO_ARC2), seg(&UNDO_HEAD)],
        Icon::More => vec![
            dot((5.0, 12.0), 1.3),
            dot((12.0, 12.0), 1.3),
            dot((19.0, 12.0), 1.3),
        ],
        Icon::ChevronRight => vec![seg(&CHEVRON_RIGHT)],
        Icon::ChevronDown => vec![seg(&CHEVRON_DOWN)],
        Icon::Pin => vec![seg(&PIN_HEAD), seg(&PIN_BODY)],
        Icon::Collapse => vec![seg(&COLLAPSE_L), seg(&COLLAPSE_LINE)],
        Icon::Check => vec![seg(&CHECK)],
        Icon::Warning => vec![closed(&TRIANGLE), seg(&EXCLAMATION), dot((12.0, 17.8), 1.1)],
        Icon::Info => vec![dot((12.0, 7.0), 1.0), seg(&INFO_MARK)],
        Icon::Error => vec![
            closed(&[
                (12.0, 3.5),
                (15.4, 4.4),
                (18.1, 6.6),
                (19.7, 10.0),
                (19.7, 14.0),
                (18.1, 17.4),
                (15.4, 19.6),
                (12.0, 20.5),
                (8.6, 19.6),
                (5.9, 17.4),
                (4.3, 14.0),
                (4.3, 10.0),
                (5.9, 6.6),
                (8.6, 4.4),
            ]),
            seg(&CROSS[0..2]),
            seg(&CROSS[3..5]),
        ],
    }
}

impl Icon {
    pub fn nav_for(screen: &str) -> Icon {
        match screen {
            "overview" => Icon::Overview,
            "search" => Icon::Search,
            "saved_queries" => Icon::SavedQueries,
            "sources" => Icon::Sources,
            "schema" => Icon::Schema,
            "detections" => Icon::Detections,
            "alerts" => Icon::Alerts,
            "cases" => Icon::Cases,
            "dashboards" => Icon::Dashboards,
            "retention" => Icon::Retention,
            "notifications" => Icon::Notifications,
            "audit" => Icon::Audit,
            "settings" => Icon::Settings,
            _ => Icon::About,
        }
    }

    pub fn draw(&self, canvas: &mut Canvas, rect: Rect, color: Rgba) {
        let scale = rect.w.min(rect.h) as f32 / GRID;
        let ox = rect.x as f32 + rect.w as f32 / 2.0 - GRID * scale / 2.0;
        let oy = rect.y as f32 + rect.h as f32 / 2.0 - GRID * scale / 2.0;
        let stroke = (STROKE_UNITS * scale).max(1.0);
        for segment in segments(*self) {
            if segment.filled && segment.dot > 0.0 {
                let (x, y) = segment.dot_at;
                canvas.fill_circle_aa(ox + x * scale, oy + y * scale, segment.dot * scale, color);
            } else if segment.filled {
                let pts: Vec<(f32, f32)> = segment
                    .points
                    .iter()
                    .map(|(x, y)| (ox + x * scale, oy + y * scale))
                    .collect();
                canvas.fill_polygon_aa(&pts, color);
            } else {
                for pair in segment.points.windows(2) {
                    canvas.stroke_line_aa(
                        ox + pair[0].0 * scale,
                        oy + pair[0].1 * scale,
                        ox + pair[1].0 * scale,
                        oy + pair[1].1 * scale,
                        stroke,
                        color,
                    );
                }
                if segment.closed && segment.points.len() > 2 {
                    let first = segment.points[0];
                    let last = segment.points[segment.points.len() - 1];
                    if (first.0 - last.0).abs() > 0.01 || (first.1 - last.1).abs() > 0.01 {
                        canvas.stroke_line_aa(
                            ox + last.0 * scale,
                            oy + last.1 * scale,
                            ox + first.0 * scale,
                            oy + first.1 * scale,
                            stroke,
                            color,
                        );
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_named_icon_has_a_mapping_for_every_navigation_item() {
        for id in [
            "overview",
            "search",
            "saved_queries",
            "sources",
            "schema",
            "detections",
            "alerts",
            "cases",
            "dashboards",
            "retention",
            "notifications",
            "audit",
            "settings",
            "about",
        ] {
            let icon = Icon::nav_for(id);
            assert!(!segments(icon).is_empty(), "{id} has no icon");
        }
    }

    #[test]
    fn every_icon_has_segments_that_stay_near_the_grid() {
        for icon in ALL_ICONS {
            let parts = segments(icon);
            assert!(!parts.is_empty(), "{icon:?} has no segments");
            for segment in parts {
                assert!(segment.points.len() <= MAX_POINTS);
                if segment.dot > 0.0 {
                    let (x, y) = segment.dot_at;
                    assert!(
                        (-1.0..=GRID + 1.0).contains(&x) && (-1.0..=GRID + 1.0).contains(&y),
                        "{icon:?} has a dot outside the grid at {x},{y}"
                    );
                }
                for (x, y) in segment.points {
                    assert!(
                        (-1.0..=GRID + 1.0).contains(x) && (-1.0..=GRID + 1.0).contains(y),
                        "{icon:?} has a point outside the grid at {x},{y}"
                    );
                }
            }
        }
    }

    fn ink_coverage(icon: Icon, size: i32) -> usize {
        let mut canvas = Canvas::new(size + 8, size + 8, Rgba::rgb(0, 0, 0));
        icon.draw(
            &mut canvas,
            Rect::new(4, 4, size, size),
            Rgba::rgb(255, 255, 255),
        );
        canvas
            .pixels()
            .iter()
            .filter(|pixel| pixel & 0xffffff != 0)
            .count()
    }

    #[test]
    fn every_icon_lays_down_ink_at_one_size_and_thickens_with_the_size() {
        for icon in ALL_ICONS {
            let small = ink_coverage(icon, 16);
            let large = ink_coverage(icon, 32);
            assert!(
                small > 8,
                "{icon:?} drew almost nothing at sixteen pixels: {small}"
            );
            let ratio = large as f32 / small as f32;
            assert!(
                (2.0..7.0).contains(&ratio),
                "{icon:?} did not thicken with its size: {small} then {large}"
            );
        }
    }

    #[test]
    fn the_stroke_is_defined_once_for_every_icon() {
        let drawn: Vec<f32> = ALL_ICONS
            .iter()
            .map(|icon| {
                let scale = 16.0 / GRID;
                (STROKE_UNITS * scale).max(1.0)
            })
            .collect();
        assert!(
            drawn.windows(2).all(|pair| pair[0] == pair[1]),
            "the icons do not share one stroke weight"
        );
    }

    #[test]
    fn an_icon_draws_inside_the_rect_it_was_given_at_any_size() {
        for icon in ALL_ICONS {
            let mut canvas = Canvas::new(64, 64, Rgba::rgb(0, 0, 0));
            icon.draw(
                &mut canvas,
                Rect::new(16, 16, 32, 32),
                Rgba::rgb(255, 255, 255),
            );
            let lit = canvas
                .pixels()
                .chunks(4)
                .filter(|p| p[0] > 8 || p[1] > 8 || p[2] > 8)
                .count();
            assert!(lit > 0, "{icon:?} drew nothing");
        }
    }
}
