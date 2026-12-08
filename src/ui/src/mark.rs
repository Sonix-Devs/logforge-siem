use crate::canvas::{Canvas, Rect};
use crate::theme::Rgba;

pub const MARK_VIEWBOX: (f32, f32, f32, f32) = (760.0, 590.0, 860.0, 420.0);

pub const MARK_PATHS: [&str; 3] = [
    "M792 566H1172Q1184 566 1192 575L1340 737H1257L1192 673H792Q770 673 770 651V588Q770 566 792 566Z",
    "M1405 598C1425 730 1480 785 1607 805C1480 828 1425 880 1397 1003C1390 930 1388 885 1378 850Q1370 820 1340 820H1255L1206 840Q1196 846 1185 846H792Q770 846 770 824V766Q770 744 792 744H1185Q1196 744 1206 750L1255 780H1340Q1370 780 1378 750C1388 705 1392 650 1405 598Z",
    "M792 1024H1172Q1184 1024 1192 1015L1340 853H1257L1192 917H792Q770 917 770 939V1002Q770 1024 792 1024Z",
];

#[derive(Clone, Copy, Debug)]
enum Cmd {
    Move(f32, f32),
    Line(f32, f32),
    Quad(f32, f32, f32, f32),
    Cubic(f32, f32, f32, f32, f32, f32),
    Close,
}

fn numbers(path: &str) -> Vec<f32> {
    let mut out = Vec::new();
    let mut current = String::new();
    let bytes: Vec<char> = path.chars().collect();
    let mut index = 0;
    while index < bytes.len() {
        let ch = bytes[index];
        let is_lead = ch == '-' || ch == '.';
        if ch.is_ascii_digit() || (is_lead && !current.is_empty()) || (is_lead && current.is_empty()) {
            current.push(ch);
        } else if !current.is_empty() {
            if let Ok(value) = current.parse::<f32>() {
                out.push(value);
            }
            current.clear();
        }
        index += 1;
    }
    if !current.is_empty() {
        if let Ok(value) = current.parse::<f32>() {
            out.push(value);
        }
    }
    out
}

fn pen_x(commands: &[Cmd]) -> f32 {
    commands
        .iter()
        .rev()
        .find_map(|c| match c {
            Cmd::Move(x, _) | Cmd::Line(x, _) => Some(*x),
            _ => None,
        })
        .unwrap_or(0.0)
}

fn pen_y(commands: &[Cmd]) -> f32 {
    commands
        .iter()
        .rev()
        .find_map(|c| match c {
            Cmd::Move(_, y) | Cmd::Line(_, y) => Some(*y),
            _ => None,
        })
        .unwrap_or(0.0)
}

fn parse(path: &str) -> Vec<Cmd> {
    let mut commands = Vec::new();
    let mut index = 0;
    let values = numbers(path);
    let mut cursor = 0;
    let chars: Vec<char> = path.chars().collect();
    let mut take = |count: usize| -> Vec<f32> {
        let slice = values[cursor..(cursor + count).min(values.len())].to_vec();
        cursor += count;
        slice
    };
    while index < chars.len() {
        let ch = chars[index];
        index += 1;
        match ch {
            'M' | 'm' => {
                let v = take(2);
                if v.len() == 2 {
                    commands.push(Cmd::Move(v[0], v[1]));
                }
            }
            'L' | 'l' => {
                let v = take(2);
                if v.len() == 2 {
                    commands.push(Cmd::Line(v[0], v[1]));
                }
            }
            'H' | 'h' => {
                let v = take(1);
                if v.len() == 1 {
                    let last = pen_y(&commands);
                    commands.push(Cmd::Line(v[0], last));
                }
            }
            'V' | 'v' => {
                let v = take(1);
                if v.len() == 1 {
                    let last = pen_x(&commands);
                    commands.push(Cmd::Line(last, v[0]));
                }
            }
            'Q' | 'q' => {
                let v = take(4);
                if v.len() == 4 {
                    commands.push(Cmd::Quad(v[0], v[1], v[2], v[3]));
                }
            }
            'C' | 'c' => {
                let v = take(6);
                if v.len() == 6 {
                    commands.push(Cmd::Cubic(v[0], v[1], v[2], v[3], v[4], v[5]));
                }
            }
            'Z' | 'z' => commands.push(Cmd::Close),
            _ => {}
        }
    }
    commands
}

fn flatten(commands: &[Cmd], step: f32) -> Vec<Vec<(f32, f32)>> {
    let mut polygons: Vec<Vec<(f32, f32)>> = Vec::new();
    let mut current: Vec<(f32, f32)> = Vec::new();
    let mut point = (0.0_f32, 0.0_f32);
    for command in commands {
        match *command {
            Cmd::Move(x, y) => {
                if current.len() >= 3 {
                    polygons.push(std::mem::take(&mut current));
                }
                current.clear();
                point = (x, y);
                current.push(point);
            }
            Cmd::Line(x, y) => {
                point = (x, y);
                current.push(point);
            }
            Cmd::Quad(cx, cy, x, y) => {
                let start = point;
                let mut t = 0.0;
                while t < 1.0 {
                    t += step;
                    let t = t.min(1.0);
                    let mt = 1.0 - t;
                    current.push((
                        mt * mt * start.0 + 2.0 * mt * t * cx + t * t * x,
                        mt * mt * start.1 + 2.0 * mt * t * cy + t * t * y,
                    ));
                }
                point = (x, y);
            }
            Cmd::Cubic(c1x, c1y, c2x, c2y, x, y) => {
                let start = point;
                let mut t = 0.0;
                while t < 1.0 {
                    t += step;
                    let t = t.min(1.0);
                    let mt = 1.0 - t;
                    current.push((
                        mt * mt * mt * start.0
                            + 3.0 * mt * mt * t * c1x
                            + 3.0 * mt * t * t * c2x
                            + t * t * t * x,
                        mt * mt * mt * start.1
                            + 3.0 * mt * mt * t * c1y
                            + 3.0 * mt * t * t * c2y
                            + t * t * t * y,
                    ));
                }
                point = (x, y);
            }
            Cmd::Close => {
                if current.len() >= 3 {
                    polygons.push(std::mem::take(&mut current));
                }
                current.clear();
            }
        }
    }
    if current.len() >= 3 {
        polygons.push(current);
    }
    polygons
}

pub fn paint_mark_in_tile(canvas: &mut Canvas, rect: Rect, tile: Rgba, mark: Rgba) {
    let radius = (rect.w as f32 * 0.22) as i32;
    canvas.fill_squircle(rect, radius, 0.6, tile);
    let inset = (rect.w as f32 * 0.22) as i32;
    paint_mark(
        canvas,
        Rect::new(
            rect.x + inset,
            rect.y + inset / 2,
            rect.w - inset * 2,
            rect.h - inset,
        ),
        mark,
    );
}

pub fn paint_mark(canvas: &mut Canvas, rect: Rect, color: Rgba) {
    let (vx, vy, vw, vh) = MARK_VIEWBOX;
    let scale = (rect.w as f32 / vw).min(rect.h as f32 / vh);
    let offset_x = rect.x as f32 + (rect.w as f32 - vw * scale) / 2.0;
    let offset_y = rect.y as f32 + (rect.h as f32 - vh * scale) / 2.0;
    let mut all: Vec<(f32, f32)> = Vec::new();
    for path in MARK_PATHS {
        for polygon in flatten(&parse(path), 0.08) {
            let mapped: Vec<(f32, f32)> = polygon
                .iter()
                .map(|(x, y)| {
                    (
                        offset_x + (x - vx) * scale,
                        offset_y + (y - vy) * scale,
                    )
                })
                .collect();
            all.extend(mapped.iter().copied());
            canvas.fill_polygon_aa(&mapped, color);
        }
    }
    let _ = all;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_three_paths_parse_into_closed_outlines() {
        let total: usize = MARK_PATHS
            .iter()
            .map(|path| flatten(&parse(path), 0.1).len())
            .sum();
        assert!(total >= 3, "expected one outline per path, got {total}");
    }

    #[test]
    fn the_mark_covers_a_plausible_share_of_its_box() {
        let mut canvas = Canvas::new(120, 60, Rgba::rgb(0, 0, 0));
        paint_mark(&mut canvas, Rect::new(0, 0, 120, 60), Rgba::rgb(255, 255, 255));
        let lit = canvas.pixels().iter().filter(|&&p| p != 0).count();
        let share = lit as f32 / (120.0 * 60.0);
        assert!(share > 0.12 && share < 0.75, "mark covers {share}");
    }

    #[test]
    fn every_path_command_is_consumed() {
        for path in MARK_PATHS {
            let commands = parse(path);
            assert!(!commands.is_empty(), "path produced no commands");
            let closers = commands.iter().filter(|c| matches!(c, Cmd::Close)).count();
            assert_eq!(closers, 1, "each path should close once");
        }
    }
}
