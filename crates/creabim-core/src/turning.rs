//! Turning areas at the end of a dead-end road, as the draft of the new
//! STN 73 6110 for public discussion draws them (14.1, figures 34, 35,
//! 36 and 38, table 58; SKSI 2023). George 2026-12-17: "sprav to ako je
//! to v navrhu normy. bolo to tak schvalene" (STN 73 6110:2024, 14.1).
//!
//! Each figure is laid in its own axes: +x along the road into the
//! turning area, +y to the left, the origin on the road's axis where it
//! starts to widen. The road is 5,50 m wide in all four. The outline is
//! a chain of corners rounded by their radii, from the road's right edge
//! round to its left edge; the mouth across the road closes it. Figures
//! 33 (cars), 37 (lorries' loop) and 39 (articulated buses) leave radii
//! or the island's place undimensioned, so they are not drawn.

use crate::sketch::SegmentKind;
use glam::DVec2;
use serde::{Deserialize, Serialize};

/// The width of the road coming to every figure, m.
pub const ROAD: f64 = 5.5;

/// The free zone round the outer sides (table 58 note *): 1,00 m.
pub const FREE_ZONE: f64 = 1.0;

/// Which figure of the draft.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TurningFigure {
    /// Obr. 34: vehicles up to 9,00 m (2-axle refuse lorry).
    Fig34,
    /// Obr. 35: 2-axle refuse collection lorry.
    Fig35,
    /// Obr. 36: 3-axle refuse collection lorry, round an island.
    Fig36,
    /// Obr. 38: vehicles up to 10,00 m (3-axle refuse lorry).
    #[default]
    Fig38,
}

impl TurningFigure {
    pub const ALL: [TurningFigure; 4] = [
        TurningFigure::Fig34,
        TurningFigure::Fig35,
        TurningFigure::Fig36,
        TurningFigure::Fig38,
    ];

    /// Its name, as UI text.
    pub fn label(self) -> &'static str {
        match self {
            TurningFigure::Fig34 => "Fig. 34: vehicles up to 9,00 m",
            TurningFigure::Fig35 => "Fig. 35: 2-axle refuse lorry",
            TurningFigure::Fig36 => "Fig. 36: 3-axle refuse lorry, island",
            TurningFigure::Fig38 => "Fig. 38: vehicles up to 10,00 m",
        }
    }

    /// Its number in the draft.
    pub fn number(self) -> u32 {
        match self {
            TurningFigure::Fig34 => 34,
            TurningFigure::Fig35 => 35,
            TurningFigure::Fig36 => 36,
            TurningFigure::Fig38 => 38,
        }
    }

    /// The vehicle, as the figure's caption names it, short (Slovak,
    /// printed in the note).
    pub fn vehicle_sk(self) -> &'static str {
        match self {
            TurningFigure::Fig34 => "vozidlá s dĺžkou do 9,00 m",
            TurningFigure::Fig35 => "2-nápravové vozidlo na zber odpadu",
            TurningFigure::Fig36 => "3-nápravové vozidlo na zber odpadu",
            TurningFigure::Fig38 => "vozidlá s dĺžkou do 10,00 m",
        }
    }

    /// Does it widen to one side only (the left, 14.1.5)?
    pub fn one_sided(self) -> bool {
        matches!(self, TurningFigure::Fig35 | TurningFigure::Fig36)
    }
}

/// A turning area: the figure, and whether it is drawn mirrored (widening
/// to the right of the way in).
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct TurningArea {
    pub figure: TurningFigure,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub mirrored: bool,
}

/// Corners of an outline with their radii; `open` chains come in along
/// +x and leave along -x (the road's edges).
struct Chain {
    corners: Vec<(DVec2, f64)>,
    open: bool,
}

/// A dimension in the figure's axes: from `a` to `b`, its line `offset`
/// to the left of a→b, its witness lines from `from`.
#[derive(Clone, Debug, PartialEq)]
pub struct FigureDim {
    pub a: DVec2,
    pub b: DVec2,
    pub offset: f64,
    pub from: [DVec2; 2],
    pub text: String,
}

/// A text of the figure (a radius) at a point, in its axes.
#[derive(Clone, Debug, PartialEq)]
pub struct FigureText {
    pub at: DVec2,
    pub text: String,
}

/// A figure laid out: its outline (points and segment kinds, the last
/// segment the mouth), its islands, its free zone line (open), its
/// dimensions and its radii, all in the figure's axes.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TurningShape {
    pub points: Vec<DVec2>,
    pub kinds: Vec<SegmentKind>,
    pub islands: Vec<(Vec<DVec2>, Vec<SegmentKind>)>,
    pub free_zone: (Vec<DVec2>, Vec<SegmentKind>),
    pub island_zones: Vec<(Vec<DVec2>, Vec<SegmentKind>)>,
    pub dims: Vec<FigureDim>,
    pub texts: Vec<FigureText>,
    /// Where the note naming the figure sits, clear of the island and
    /// the radii.
    pub note: DVec2,
}

const H: f64 = ROAD / 2.0;

fn v(x: f64, y: f64) -> DVec2 {
    DVec2::new(x, y)
}

/// The figure's corners, unmirrored.
fn chains(f: TurningFigure) -> (Chain, Vec<Chain>) {
    match f {
        // 45° (50 gon) flanks 5,00 out and 5,00 along, 4,00 straight,
        // 15,50 across; every corner R 1,00
        TurningFigure::Fig34 => (
            Chain {
                corners: vec![
                    (v(0.0, -H), 1.0),
                    (v(5.0, -H - 5.0), 1.0),
                    (v(9.0, -H - 5.0), 1.0),
                    (v(9.0, H + 5.0), 1.0),
                    (v(5.0, H + 5.0), 1.0),
                    (v(0.0, H), 1.0),
                ],
                open: true,
            },
            vec![],
        ),
        // the left edge turns 50 gon on R 9,00, runs 10,22 at 45°, turns
        // back on R 9,00; the intersection points 12,50 apart either way,
        // 9,00 on to the end; 18,00 across; the far corners R 1,00
        TurningFigure::Fig35 => {
            let t = 9.0 * (std::f64::consts::PI / 8.0).tan();
            let top = -H + 18.0;
            let end = t + 12.5 + t + 9.0;
            (
                Chain {
                    corners: vec![
                        (v(0.0, -H), 0.0),
                        (v(end, -H), 1.0),
                        (v(end, top), 1.0),
                        (v(t + 12.5, top), 9.0),
                        (v(t, H), 9.0),
                        (v(0.0, H), 0.0),
                    ],
                    open: true,
                },
                vec![],
            )
        }
        // R 8,00 up into a square 19,00 × 20,50 round an island
        // 5,00 × 11,50 (7,00 and 4,50 from the sides); corners R 1,00
        TurningFigure::Fig36 => {
            let top = -H + 20.5;
            (
                Chain {
                    corners: vec![
                        (v(0.0, -H), 0.0),
                        (v(27.0, -H), 1.0),
                        (v(27.0, top), 1.0),
                        (v(8.0, top), 1.0),
                        (v(8.0, H), 8.0),
                        (v(0.0, H), 0.0),
                    ],
                    open: true,
                },
                vec![Chain {
                    corners: vec![
                        (v(15.0, -H + 4.5), 1.0),
                        (v(20.0, -H + 4.5), 1.0),
                        (v(20.0, -H + 16.0), 1.0),
                        (v(15.0, -H + 16.0), 1.0),
                    ],
                    open: false,
                }],
            )
        }
        // flanks out to 2,50 short of the end, 15,50 + 2 × 2,50 across,
        // 13,00 long; every corner R 1,00
        TurningFigure::Fig38 => (
            Chain {
                corners: vec![
                    (v(0.0, -H), 1.0),
                    (v(10.5, -H - 7.5), 1.0),
                    (v(13.0, -H - 5.0), 1.0),
                    (v(13.0, H + 5.0), 1.0),
                    (v(10.5, H + 7.5), 1.0),
                    (v(0.0, H), 1.0),
                ],
                open: true,
            },
            vec![],
        ),
    }
}

/// Mirror a chain across the road's axis, keeping it counter-clockwise.
fn mirror(c: Chain) -> Chain {
    let mut corners: Vec<(DVec2, f64)> = c
        .corners
        .into_iter()
        .map(|(p, r)| (v(p.x, -p.y), r))
        .collect();
    corners.reverse();
    Chain {
        corners,
        open: c.open,
    }
}

/// The chain's outline `d` outside it (0: itself), its corners rounded:
/// convex ones by r + d, concave ones by r - d (never below 0).
fn rounded(c: &Chain, d: f64) -> (Vec<DVec2>, Vec<SegmentKind>) {
    let n = c.corners.len();
    let p = |i: usize| c.corners[i].0;
    let dir = |a: DVec2, b: DVec2| (b - a).normalize_or_zero();
    let right = |u: DVec2| v(u.y, -u.x);
    let mut pts: Vec<DVec2> = vec![];
    let mut kinds = vec![];
    for i in 0..n {
        let (u, w) = if c.open {
            (
                if i == 0 {
                    DVec2::X
                } else {
                    dir(p(i - 1), p(i))
                },
                if i + 1 == n {
                    -DVec2::X
                } else {
                    dir(p(i), p(i + 1))
                },
            )
        } else {
            (dir(p((i + n - 1) % n), p(i)), dir(p(i), p((i + 1) % n)))
        };
        let cross = u.perp_dot(w);
        // the corner where the two edges, moved out by d, meet
        let q = if cross.abs() < 1e-9 {
            p(i) + right(u) * d
        } else {
            let s = (right(w) * d - right(u) * d).perp_dot(w) / cross;
            p(i) + right(u) * d + u * s
        };
        let r0 = c.corners[i].1;
        let r = if r0 <= 0.0 {
            0.0
        } else if cross > 0.0 {
            r0 + d
        } else {
            (r0 - d).max(0.0)
        };
        let turn = cross.atan2(u.dot(w));
        if !pts.is_empty() {
            kinds.push(SegmentKind::Line);
        }
        if r > 1e-9 && turn.abs() > 1e-9 {
            let t = r * (turn.abs() / 2.0).tan();
            pts.push(q - u * t);
            kinds.push(SegmentKind::Arc {
                bulge: (turn / 4.0).tan(),
            });
            pts.push(q + w * t);
        } else {
            pts.push(q);
        }
    }
    (pts, kinds)
}

fn num(x: f64) -> String {
    format!("{x:.2}").replace('.', ",")
}

/// The figure laid out in its axes.
pub fn shape(area: TurningArea) -> TurningShape {
    let (outer, islands) = chains(area.figure);
    let (outer, islands) = if area.mirrored {
        (mirror(outer), islands.into_iter().map(mirror).collect())
    } else {
        (outer, islands)
    };
    let (points, kinds) = rounded(&outer, 0.0);
    let free_zone = rounded(&outer, FREE_ZONE);
    let island_shapes: Vec<_> = islands.iter().map(|c| rounded(c, 0.0)).collect();
    // the free zone inside an island's kerb, as round the outer edge
    let island_zones = islands.iter().map(|c| rounded(c, -FREE_ZONE)).collect();
    let (dims, texts) = annotations(area.figure);
    let note = match area.figure {
        TurningFigure::Fig34 => v(4.0, 0.0),
        TurningFigure::Fig35 => v(15.0, 4.0),
        TurningFigure::Fig36 => v(17.5, -0.5),
        TurningFigure::Fig38 => v(6.5, 1.0),
    };
    let flip = |p: DVec2| if area.mirrored { v(p.x, -p.y) } else { p };
    let dims = dims
        .into_iter()
        .map(|d| FigureDim {
            a: flip(d.a),
            b: flip(d.b),
            offset: if area.mirrored { -d.offset } else { d.offset },
            from: [flip(d.from[0]), flip(d.from[1])],
            text: d.text,
        })
        .collect();
    let texts = texts
        .into_iter()
        .map(|t| FigureText {
            at: flip(t.at),
            text: t.text,
        })
        .collect();
    TurningShape {
        points,
        kinds,
        islands: island_shapes,
        free_zone,
        island_zones,
        dims,
        texts,
        note: flip(note),
    }
}

/// The dimensions and radii the figure writes, unmirrored. Dimension
/// lines stand 2,50 m off the outline, past the free zone.
fn annotations(f: TurningFigure) -> (Vec<FigureDim>, Vec<FigureText>) {
    const OFF: f64 = 2.5;
    let dim = |a: DVec2, b: DVec2, from: [DVec2; 2]| FigureDim {
        a,
        b,
        offset: OFF,
        from,
        text: num(a.distance(b)),
    };
    // a chain of dimensions along x below the area at `y`, right to left
    // so the line stands outside (below)
    let below = |y: f64, xs: &[(f64, DVec2)]| -> Vec<FigureDim> {
        xs.windows(2)
            .map(|w| dim(v(w[1].0, y), v(w[0].0, y), [w[1].1, w[0].1]))
            .collect()
    };
    // a chain along y right of the area at `x`, top to bottom
    let beside = |x: f64, ys: &[(f64, DVec2)]| -> Vec<FigureDim> {
        ys.windows(2)
            .map(|w| dim(v(x, w[1].0), v(x, w[0].0), [w[1].1, w[0].1]))
            .collect()
    };
    // across the road's mouth, a little back along it
    let road = FigureDim {
        a: v(-3.0, -H),
        b: v(-3.0, H),
        offset: 0.0,
        from: [v(-3.0, -H), v(-3.0, H)],
        text: num(ROAD),
    };
    let r = |x: f64, y: f64, rad: f64| FigureText {
        at: v(x, y),
        text: format!("R = {}", num(rad)),
    };
    match f {
        TurningFigure::Fig34 => {
            let lo = -H - 5.0;
            let mut d = below(
                lo,
                &[(0.0, v(0.0, -H)), (5.0, v(5.0, lo)), (9.0, v(9.0, lo))],
            );
            d.extend(beside(
                9.0,
                &[
                    (lo, v(9.0, lo)),
                    (-H, v(9.0, -H)),
                    (H, v(9.0, H)),
                    (H + 5.0, v(9.0, H + 5.0)),
                ],
            ));
            d.push(road);
            (d, vec![r(7.0, -5.0, 1.0)])
        }
        TurningFigure::Fig35 => {
            let t = 9.0 * (std::f64::consts::PI / 8.0).tan();
            let top = -H + 18.0;
            let end = t + 12.5 + t + 9.0;
            // over the top, left to right, so the line stands above
            let xs = [0.0, t, t + 12.5, t + 12.5 + t, end];
            let mut d: Vec<FigureDim> = xs
                .windows(2)
                .map(|w| {
                    dim(
                        v(w[0], top),
                        v(w[1], top),
                        [v(w[0], top.min(H + w[0])), v(w[1], top)],
                    )
                })
                .collect();
            // the first starts where the left edge leaves the road
            d[0].from[0] = v(0.0, H);
            d[1].from[0] = v(t, H);
            d.extend(below(-H, &[(0.0, v(0.0, -H)), (end, v(end, -H))]));
            d.extend(beside(end, &[(-H, v(end, -H)), (top, v(end, top))]));
            d.push(road);
            (
                d,
                vec![
                    r(t - 1.5, H + 4.0, 9.0),
                    r(t + 12.5 + 1.0, top - 3.0, 9.0),
                    r(end - 4.0, 0.0, 1.0),
                ],
            )
        }
        TurningFigure::Fig36 => {
            let top = -H + 20.5;
            let mut d = vec![dim(v(8.0, top), v(27.0, top), [v(8.0, top), v(27.0, top)])];
            d[0].offset = OFF + 2.0;
            d.extend(
                [8.0, 15.0, 20.0, 27.0]
                    .windows(2)
                    .map(|w| dim(v(w[0], top), v(w[1], top), [v(w[0], top), v(w[1], top)])),
            );
            d.extend(beside(
                27.0,
                &[
                    (-H, v(27.0, -H)),
                    (-H + 4.5, v(20.0, -H + 4.5)),
                    (-H + 16.0, v(20.0, -H + 16.0)),
                    (top, v(27.0, top)),
                ],
            ));
            let mut total = dim(v(27.0, top), v(27.0, -H), [v(27.0, top), v(27.0, -H)]);
            total.offset = OFF + 2.0;
            d.push(total);
            d.push(road);
            (d, vec![r(3.0, H + 3.0, 8.0), r(24.0, 14.5, 1.0)])
        }
        TurningFigure::Fig38 => {
            let lo = -H - 7.5;
            let mut d = below(lo, &[(0.0, v(0.0, -H)), (13.0, v(13.0, -H - 5.0))]);
            d.extend(beside(
                13.0,
                &[
                    (lo, v(10.5, lo)),
                    (-H - 5.0, v(13.0, -H - 5.0)),
                    (H + 5.0, v(13.0, H + 5.0)),
                    (H + 7.5, v(10.5, H + 7.5)),
                ],
            ));
            d.push(dim(
                v(10.5, H + 7.5),
                v(13.0, H + 7.5),
                [v(10.5, H + 7.5), v(13.0, H + 5.0)],
            ));
            d.push(road);
            (d, vec![r(6.5, -4.5, 1.0)])
        }
    }
}

/// The figure's axes of a sketch laid from it: origin and +x, from the
/// outline's first and last points (the road's edges at the mouth),
/// +x into the area. None if the sketch no longer has that shape.
pub fn frame_of(area: TurningArea, points: &[DVec2]) -> Option<(DVec2, DVec2)> {
    let s = shape(area);
    let (first, last) = (*points.first()?, *points.last()?);
    let (f0, l0) = (*s.points.first()?, *s.points.last()?);
    // across the mouth, in the figure and in the sketch
    let across = (l0 - f0).normalize_or_zero();
    let now = last - first;
    if (now.length() - (l0 - f0).length()).abs() > 0.05 {
        return None;
    }
    // rotate the figure's across onto the sketch's
    let rot = now.normalize_or_zero();
    let ang = rot.to_angle() - across.to_angle();
    let x = DVec2::from_angle(ang);
    let origin = first - x.rotate(f0);
    // a mirror tool may have turned it over: +x then points out of it
    let centre = points.iter().copied().sum::<DVec2>() / points.len() as f64;
    if (centre - origin).dot(x) < 0.0 {
        return None;
    }
    Some((origin, x))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bbox(p: &[DVec2]) -> (DVec2, DVec2) {
        p.iter().fold(
            (DVec2::splat(f64::MAX), DVec2::splat(f64::MIN)),
            |(lo, hi), q| (lo.min(*q), hi.max(*q)),
        )
    }

    /// The outlines keep the figures' overall sizes.
    #[test]
    fn the_figures_keep_their_sizes() {
        let size = |f| {
            let s = shape(TurningArea {
                figure: f,
                mirrored: false,
            });
            let (lo, hi) = bbox(&s.points);
            (hi - lo, s)
        };
        // fig. 34: 9,00 from the start of the flanks (the R 1,00 at the
        // road reaches a little back), 15,50 across
        let (d, _) = size(TurningFigure::Fig34);
        assert!((d.y - 15.5).abs() < 1e-6, "{d}");
        // fig. 35: 28,96 long, 18,00 across
        let (d, s) = size(TurningFigure::Fig35);
        assert!(
            (d.x - 28.96).abs() < 0.01 && (d.y - 18.0).abs() < 1e-6,
            "{d}"
        );
        assert!(s
            .dims
            .iter()
            .any(|d| d.text == "10,22" || d.text == "12,50"));
        // fig. 36: 27,00 with the R 8,00, 20,50 across, one island
        let (d, s) = size(TurningFigure::Fig36);
        assert!(
            (d.x - 27.0).abs() < 1e-6 && (d.y - 20.5).abs() < 1e-6,
            "{d}"
        );
        assert_eq!(s.islands.len(), 1);
        let (lo, hi) = bbox(&s.islands[0].0);
        assert!(((hi - lo) - v(5.0, 11.5)).length() < 1e-6);
        // fig. 38: 13,00 long past the road, 20,50 across its sharp
        // corners (rounded R 1,00, the outline stays a little inside)
        let (d, s) = size(TurningFigure::Fig38);
        assert!(d.y < 20.5 && d.y > 19.0, "{d}");
        let (_, hi) = bbox(&s.points);
        assert!((hi.x - 13.0).abs() < 1e-6);
        assert!(s.dims.iter().any(|d| d.text == "13,00"));
        assert!(s.dims.iter().any(|d| d.text == "15,50"));
    }

    /// The mouth: first and last points on the road's edges, 5,50 apart,
    /// the outline counter-clockwise, its arcs bulging the right way.
    #[test]
    fn the_outline_runs_round_from_the_right_edge_to_the_left() {
        for f in TurningFigure::ALL {
            for mirrored in [false, true] {
                let s = shape(TurningArea {
                    figure: f,
                    mirrored,
                });
                let (a, b) = (s.points[0], *s.points.last().unwrap());
                assert!((a.y + H).abs() < 1e-9 && (b.y - H).abs() < 1e-9, "{f:?}");
                assert!(a.x <= 1e-9 && b.x <= 1e-9);
                let area: f64 = (0..s.points.len())
                    .map(|i| s.points[i].perp_dot(s.points[(i + 1) % s.points.len()]))
                    .sum();
                assert!(area > 0.0, "{f:?} {mirrored}");
                assert_eq!(s.kinds.len(), s.points.len() - 1);
            }
        }
        // fig. 36's R 8,00 is concave: it bulges to the left (clockwise)
        let s = shape(TurningArea {
            figure: TurningFigure::Fig36,
            mirrored: false,
        });
        let big = s
            .points
            .windows(2)
            .zip(&s.kinds)
            .find(|(w, _)| w[0].distance(w[1]) > 10.0 && w[1].x < 1.0)
            .unwrap();
        assert!(matches!(big.1, SegmentKind::Arc { bulge } if *bulge < 0.0));
    }

    /// One-sided figures widen to the left, mirrored to the right.
    #[test]
    fn a_mirrored_one_widens_to_the_right() {
        let (_, hi) = bbox(
            &shape(TurningArea {
                figure: TurningFigure::Fig35,
                mirrored: false,
            })
            .points,
        );
        assert!(hi.y > 15.0);
        let (lo, hi) = bbox(
            &shape(TurningArea {
                figure: TurningFigure::Fig35,
                mirrored: true,
            })
            .points,
        );
        assert!(lo.y < -15.0 && hi.y < H + 1e-9);
    }

    /// The free zone stands 1,00 m outside the outline.
    #[test]
    fn the_free_zone_is_a_metre_out() {
        let s = shape(TurningArea {
            figure: TurningFigure::Fig38,
            mirrored: false,
        });
        let (_, hi) = bbox(&s.free_zone.0);
        assert!((hi.x - 14.0).abs() < 1e-6);
        let s = shape(TurningArea {
            figure: TurningFigure::Fig35,
            mirrored: false,
        });
        let (lo, hi) = bbox(&s.free_zone.0);
        assert!((lo.y + H + 1.0).abs() < 1e-6 && (hi.y - (H + 13.5)).abs() < 1e-6);
    }

    /// The axes come back from a sketch moved and turned.
    #[test]
    fn the_axes_come_back_from_the_outline() {
        let area = TurningArea::default();
        let s = shape(area);
        let o = v(100.0, -20.0);
        let x = DVec2::from_angle(0.7);
        let pts: Vec<DVec2> = s.points.iter().map(|p| o + x.rotate(*p)).collect();
        let (o2, x2) = frame_of(area, &pts).unwrap();
        assert!(o2.distance(o) < 1e-9 && x2.distance(x) < 1e-9);
    }
}
