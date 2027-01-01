//! Shapes to triangles, in layer space.

use std::f64::consts::{FRAC_PI_2, PI, TAU};

use motion_core::{PathCommand, ShapeKind, Vec2};

const CUBIC_STEPS: u32 = 24;

/// Segments for a full circle whose on-screen radius is `radius_px`.
fn circle_steps(radius_px: f64) -> u32 {
    ((radius_px.max(0.0).sqrt() * 5.0).ceil() as u32).clamp(12, 256)
}

fn arc(
    center: Vec2,
    radius: Vec2,
    from: f64,
    sweep: f64,
    steps: u32,
) -> impl Iterator<Item = Vec2> {
    (0..=steps).map(move |i| {
        let angle = from + sweep * f64::from(i) / f64::from(steps);
        [
            center[0] + radius[0] * angle.cos(),
            center[1] + radius[1] * angle.sin(),
        ]
    })
}

/// Closed outlines of a shape. `scale` is layer units to pixels, which decides
/// how finely curves are cut.
pub fn outlines(shape: &ShapeKind, scale: f64) -> Vec<Vec<Vec2>> {
    match shape {
        ShapeKind::Rectangle {
            size,
            corner_radius,
        } => {
            let [w, h] = [size[0] / 2.0, size[1] / 2.0];
            let r = corner_radius.min(w).min(h).max(0.0);
            if r == 0.0 {
                return vec![vec![[-w, -h], [w, -h], [w, h], [-w, h]]];
            }
            let steps = (circle_steps(r * scale) / 4).max(3);
            let corners = [
                ([w - r, -h + r], -FRAC_PI_2),
                ([w - r, h - r], 0.0),
                ([-w + r, h - r], FRAC_PI_2),
                ([-w + r, -h + r], PI),
            ];
            vec![
                corners
                    .into_iter()
                    .flat_map(|(c, from)| arc(c, [r, r], from, FRAC_PI_2, steps))
                    .collect(),
            ]
        }
        ShapeKind::Ellipse { size } => {
            let radius = [size[0] / 2.0, size[1] / 2.0];
            let steps = circle_steps(radius[0].max(radius[1]) * scale);
            vec![
                arc([0.0, 0.0], radius, 0.0, TAU, steps)
                    .take(steps as usize)
                    .collect(),
            ]
        }
        ShapeKind::Star {
            points,
            inner_radius,
            outer_radius,
        } => vec![
            (0..points * 2)
                .map(|i| {
                    let radius = if i % 2 == 0 {
                        outer_radius
                    } else {
                        inner_radius
                    };
                    let angle = PI * f64::from(i) / f64::from(*points) - FRAC_PI_2;
                    [radius * angle.cos(), radius * angle.sin()]
                })
                .collect(),
        ],
        ShapeKind::Polygon { sides, radius } => vec![
            (0..*sides)
                .map(|i| {
                    let angle = TAU * f64::from(i) / f64::from(*sides) - FRAC_PI_2;
                    [radius * angle.cos(), radius * angle.sin()]
                })
                .collect(),
        ],
        ShapeKind::Path { commands } => path_outlines(commands),
    }
}

fn path_outlines(commands: &[PathCommand]) -> Vec<Vec<Vec2>> {
    let mut done = Vec::new();
    let mut current: Vec<Vec2> = Vec::new();
    for command in commands {
        match *command {
            PathCommand::MoveTo { to } => {
                done.push(std::mem::take(&mut current));
                current.push(to);
            }
            PathCommand::LineTo { to } => current.push(to),
            PathCommand::CubicTo { c1, c2, to } => {
                let from = current.last().copied().unwrap_or_default();
                current.extend((1..=CUBIC_STEPS).map(|i| {
                    let t = f64::from(i) / f64::from(CUBIC_STEPS);
                    let u = 1.0 - t;
                    let mix = |k: usize| {
                        u * u * u * from[k]
                            + 3.0 * u * u * t * c1[k]
                            + 3.0 * u * t * t * c2[k]
                            + t * t * t * to[k]
                    };
                    [mix(0), mix(1)]
                }));
            }
            PathCommand::Close => done.push(std::mem::take(&mut current)),
        }
    }
    done.push(current);
    done.retain(|outline| outline.len() >= 3);
    done
}

fn cross(o: Vec2, a: Vec2, b: Vec2) -> f64 {
    (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0])
}

/// Ear clipping for one simple polygon. Returns a flat triangle list. A
/// self-intersecting outline is filled only as far as ears can be found.
pub fn triangulate(outline: &[Vec2]) -> Vec<Vec2> {
    let mut points = outline.to_vec();
    points.dedup();
    if points.len() > 1 && points.first() == points.last() {
        points.pop();
    }
    if points.len() < 3 {
        return Vec::new();
    }
    let area: f64 = (1..points.len() - 1)
        .map(|i| cross(points[0], points[i], points[i + 1]))
        .sum();
    if area < 0.0 {
        points.reverse();
    }

    let mut triangles = Vec::with_capacity((points.len() - 2) * 3);
    while points.len() > 3 {
        let n = points.len();
        let ear = (0..n).find(|&i| {
            let (a, b, c) = (points[(i + n - 1) % n], points[i], points[(i + 1) % n]);
            let turn = cross(a, b, c);
            turn >= 0.0
                && (turn == 0.0
                    || !points.iter().any(|&p| {
                        p != a
                            && p != b
                            && p != c
                            && cross(a, b, p) >= 0.0
                            && cross(b, c, p) >= 0.0
                            && cross(c, a, p) >= 0.0
                    }))
        });
        let Some(i) = ear else {
            return triangles;
        };
        let (a, b, c) = (points[(i + n - 1) % n], points[i], points[(i + 1) % n]);
        if cross(a, b, c) > 0.0 {
            triangles.extend([a, b, c]);
        }
        points.remove(i);
    }
    if cross(points[0], points[1], points[2]) > 0.0 {
        triangles.extend(points);
    }
    triangles
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area(triangles: &[Vec2]) -> f64 {
        triangles
            .as_chunks::<3>()
            .0
            .iter()
            .map(|t| cross(t[0], t[1], t[2]).abs() / 2.0)
            .sum()
    }

    fn fill(shape: &ShapeKind) -> Vec<Vec2> {
        outlines(shape, 1.0)
            .iter()
            .flat_map(|o| triangulate(o))
            .collect()
    }

    #[test]
    fn rectangle_and_circle_areas() {
        let rect = ShapeKind::Rectangle {
            size: [20.0, 10.0],
            corner_radius: 0.0,
        };
        assert_eq!(area(&fill(&rect)), 200.0);
        let circle = ShapeKind::Ellipse {
            size: [200.0, 200.0],
        };
        assert!((area(&fill(&circle)) / (PI * 10_000.0) - 1.0).abs() < 0.01);
        let rounded = ShapeKind::Rectangle {
            size: [200.0, 200.0],
            corner_radius: 50.0,
        };
        let expected = 40_000.0 - (4.0 - PI) * 2_500.0;
        assert!((area(&fill(&rounded)) / expected - 1.0).abs() < 0.01);
    }

    #[test]
    fn concave_star_keeps_its_area_in_both_windings() {
        let star = ShapeKind::Star {
            points: 5,
            inner_radius: 4.0,
            outer_radius: 10.0,
        };
        // Ten triangles from the center, each spanning 36 degrees.
        let expected = 10.0 * 0.5 * 4.0 * 10.0 * (PI / 5.0).sin();
        let mut outline = outlines(&star, 1.0).remove(0);
        assert!((area(&triangulate(&outline)) - expected).abs() < 1e-9);
        outline.reverse();
        assert!((area(&triangulate(&outline)) - expected).abs() < 1e-9);
    }

    #[test]
    fn path_splits_subpaths_and_drops_degenerate_ones() {
        use PathCommand::{Close, LineTo, MoveTo};
        let path = [
            MoveTo { to: [0.0, 0.0] },
            LineTo { to: [1.0, 0.0] },
            LineTo { to: [1.0, 1.0] },
            Close,
            MoveTo { to: [5.0, 5.0] },
            LineTo { to: [6.0, 5.0] },
        ];
        assert_eq!(path_outlines(&path).len(), 1);
        assert!(triangulate(&[[0.0, 0.0], [1.0, 1.0], [2.0, 2.0]]).is_empty());
    }
}
