//! How a window, a door or a bare hole ends at the top (George 2026-12-22:
//! "vyber horneho ukoncenia: obluky, trojuholniky"): an arch, a triangle,
//! a slope, or the whole opening round. Left out, its head is level.
//!
//! Every shape is convex and given by its top edge (and, for a round
//! opening, its bottom edge) over its width, so the wall's hole, the
//! frame, the glass, the drawings and the areas all follow one outline.
//! The kinds with arches and the rises they take when none is given follow
//! Lapin BIM's openingShape.ts, used under the MIT License: Copyright (c)
//! 2026 Ciuntuc BIM Studio S.R.L.

use crate::Opening;
use glam::DVec2;
use serde::{Deserialize, Serialize};
use std::f64::consts::PI;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HeadKind {
    /// A flat arch: a piece of a circle.
    Segmental,
    /// Half a circle on the opening's width.
    Round,
    /// Half an ellipse.
    Elliptical,
    /// A pointed (gothic) arch.
    Pointed,
    Triangle,
    /// Its two corners cut off.
    Trapezoid,
    /// Sloping one way.
    Slanted,
    /// Its two corners rounded.
    Radiused,
    /// The whole opening a circle, or an ellipse when it is not as wide as
    /// it is high.
    Circle,
}

impl HeadKind {
    pub const ALL: [HeadKind; 9] = [
        HeadKind::Segmental,
        HeadKind::Round,
        HeadKind::Elliptical,
        HeadKind::Pointed,
        HeadKind::Triangle,
        HeadKind::Trapezoid,
        HeadKind::Slanted,
        HeadKind::Radiused,
        HeadKind::Circle,
    ];

    pub fn label(self) -> &'static str {
        match self {
            HeadKind::Segmental => "Segmental arch",
            HeadKind::Round => "Semicircular arch",
            HeadKind::Elliptical => "Elliptical arch",
            HeadKind::Pointed => "Pointed arch",
            HeadKind::Triangle => "Triangle",
            HeadKind::Trapezoid => "Cut corners",
            HeadKind::Slanted => "Sloping head",
            HeadKind::Radiused => "Rounded corners",
            HeadKind::Circle => "Round (whole)",
        }
    }

    /// Is how far it rises (or its corners' radius) to be chosen?
    pub fn has_rise(self) -> bool {
        !matches!(self, HeadKind::Round | HeadKind::Circle)
    }

    /// What that size is called.
    pub fn rise_label(self) -> &'static str {
        match self {
            HeadKind::Radiused => "Corner radius",
            HeadKind::Trapezoid => "Corner cut",
            _ => "Rise of the head",
        }
    }
}

/// The head of an opening.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Head {
    pub kind: HeadKind,
    /// How far it rises above where the sides end, or its corners' radius,
    /// metres; left out, what its kind usually has.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rise: Option<f64>,
    /// A sloping head higher on its left seen from outside, not its right.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub flip: bool,
}

/// How many pieces half an arch is drawn in.
const STEPS: usize = 12;

impl Head {
    pub fn new(kind: HeadKind) -> Head {
        Head {
            kind,
            rise: None,
            flip: false,
        }
    }

    /// How far the head rises in an opening `w` wide and `h` high.
    pub fn rise_in(&self, w: f64, h: f64) -> f64 {
        let usual = match self.kind {
            HeadKind::Round => return (w / 2.0).min(h),
            HeadKind::Circle => return h / 2.0,
            HeadKind::Segmental => w / 6.0,
            HeadKind::Elliptical | HeadKind::Trapezoid | HeadKind::Slanted => w / 4.0,
            HeadKind::Pointed => w * 0.75_f64.sqrt(),
            HeadKind::Triangle => w / 2.0,
            HeadKind::Radiused => 0.15,
        };
        let r = self.rise.unwrap_or(usual);
        // an arch flatter than half a circle, a pointed one steeper
        match self.kind {
            HeadKind::Segmental => r.min(w / 2.0),
            HeadKind::Pointed => r.max(w / 2.0),
            HeadKind::Radiused | HeadKind::Trapezoid => r.min(w / 2.0),
            _ => r,
        }
        .clamp(0.0, h)
    }

    /// Its shape in an opening `w` wide and `h` high, seen from outside.
    pub fn profile(&self, w: f64, h: f64) -> Profile {
        let f = self.rise_in(w, h);
        let (m, spring) = (w / 2.0, h - f);
        // even steps round an arch, close together where it is steep
        let round = |i: usize| -(PI * i as f64 / (2 * STEPS) as f64).cos();
        let arch = |half: &dyn Fn(f64) -> f64| -> Vec<DVec2> {
            (0..=2 * STEPS)
                .map(|i| {
                    let t = round(i);
                    DVec2::new(m + m * t, spring + half(t))
                })
                .collect()
        };
        let p = DVec2::new;
        let top = match self.kind {
            _ if f < 1e-6 || w < 1e-6 => vec![p(0.0, h), p(w, h)],
            HeadKind::Round | HeadKind::Elliptical | HeadKind::Circle => {
                arch(&|t| f * (1.0 - t * t).max(0.0).sqrt())
            }
            HeadKind::Segmental => {
                let r = (m * m + f * f) / (2.0 * f);
                arch(&|t| (r * r - m * m * t * t).max(0.0).sqrt() - (r - f))
            }
            HeadKind::Pointed => {
                // two arcs about points on the line the sides end at
                let r = (m * m + f * f) / w;
                arch(&|t| {
                    let x = m - m * t.abs();
                    (r * r - (r - x) * (r - x)).max(0.0).sqrt()
                })
            }
            HeadKind::Triangle => vec![p(0.0, spring), p(m, h), p(w, spring)],
            HeadKind::Trapezoid if f >= m - 1e-6 => {
                vec![p(0.0, spring), p(m, h), p(w, spring)]
            }
            HeadKind::Trapezoid => vec![p(0.0, spring), p(f, h), p(w - f, h), p(w, spring)],
            HeadKind::Slanted if self.flip => vec![p(0.0, h), p(w, spring)],
            HeadKind::Slanted => vec![p(0.0, spring), p(w, h)],
            HeadKind::Radiused => {
                let corner = |i: usize| {
                    let a = PI / 2.0 * i as f64 / STEPS as f64;
                    (f - f * a.cos(), spring + f * a.sin())
                };
                let left = (0..=STEPS).map(corner);
                let right = (0..=STEPS).rev().map(corner).map(|(x, y)| (w - x, y));
                let mut v: Vec<DVec2> = left.chain(right).map(|(x, y)| p(x, y)).collect();
                v.dedup_by(|a, b| a.distance(*b) < 1e-9);
                v
            }
        };
        let bottom = match self.kind {
            HeadKind::Circle => top.iter().map(|q| p(q.x, h - q.y)).collect(),
            _ => vec![p(0.0, 0.0), p(w, 0.0)],
        };
        Profile { top, bottom }
    }
}

/// An opening's top and bottom edges, each from its left to its right,
/// metres from its bottom left corner.
#[derive(Clone, Debug, PartialEq)]
pub struct Profile {
    pub top: Vec<DVec2>,
    pub bottom: Vec<DVec2>,
}

fn at(line: &[DVec2], x: f64) -> f64 {
    let i = line
        .partition_point(|q| q.x < x)
        .clamp(1, line.len().max(2) - 1);
    let (a, b) = (line[i - 1], line[i]);
    let t = if b.x - a.x > 1e-12 {
        ((x - a.x) / (b.x - a.x)).clamp(0.0, 1.0)
    } else {
        0.0
    };
    a.y + (b.y - a.y) * t
}

impl Profile {
    /// How high the opening is at `x`.
    pub fn top_at(&self, x: f64) -> f64 {
        at(&self.top, x)
    }

    pub fn bottom_at(&self, x: f64) -> f64 {
        at(&self.bottom, x)
    }

    /// Seen from the other side.
    pub fn mirrored(mut self, w: f64) -> Profile {
        for line in [&mut self.top, &mut self.bottom] {
            line.reverse();
            for q in line.iter_mut() {
                q.x = w - q.x;
            }
        }
        self
    }

    /// The whole outline, counter-clockwise from its bottom left.
    pub fn outline(&self) -> Vec<DVec2> {
        let mut v = self.bottom.clone();
        v.extend(self.top.iter().rev());
        v.dedup_by(|a, b| a.distance(*b) < 1e-9);
        if v.len() > 1 && v[0].distance(v[v.len() - 1]) < 1e-9 {
            v.pop();
        }
        v
    }

    pub fn area(&self) -> f64 {
        crate::polygon::signed_area2(&self.outline()) / 2.0
    }
}

/// The part of a convex, counter-clockwise outline left of the line from
/// `a` along `d`.
fn half(poly: &[DVec2], a: DVec2, d: DVec2) -> Vec<DVec2> {
    let side = |p: DVec2| d.perp_dot(p - a);
    let mut out = Vec::with_capacity(poly.len() + 1);
    for (i, &p) in poly.iter().enumerate() {
        let q = poly[(i + 1) % poly.len()];
        let (s, t) = (side(p), side(q));
        if s >= 0.0 {
            out.push(p);
        }
        if (s > 0.0 && t < 0.0) || (s < 0.0 && t > 0.0) {
            out.push(p + (q - p) * (s / (s - t)));
        }
    }
    out.dedup_by(|a, b| a.distance(*b) < 1e-9);
    if out.len() > 1 && out[0].distance(out[out.len() - 1]) < 1e-9 {
        out.pop();
    }
    if out.len() < 3 {
        out.clear();
    }
    out
}

/// A convex outline with the part outside a rectangle cut off; empty when
/// nothing is left.
pub fn clipped(poly: &[DVec2], x0: f64, x1: f64, y0: f64, y1: f64) -> Vec<DVec2> {
    let mut p = poly.to_vec();
    for (a, d) in [
        (DVec2::new(x0, 0.0), DVec2::NEG_Y),
        (DVec2::new(x1, 0.0), DVec2::Y),
        (DVec2::new(0.0, y0), DVec2::X),
        (DVec2::new(0.0, y1), DVec2::NEG_X),
    ] {
        p = half(&p, a, d);
    }
    p
}

/// The part of the line from `a` to `b` inside a convex, counter-clockwise
/// outline.
pub fn cut_line(poly: &[DVec2], a: DVec2, b: DVec2) -> Option<(DVec2, DVec2)> {
    let (mut t0, mut t1) = (0.0_f64, 1.0_f64);
    for (i, &p) in poly.iter().enumerate() {
        let u = poly[(i + 1) % poly.len()] - p;
        let (s, t) = (u.perp_dot(a - p), u.perp_dot(b - p));
        if s < 0.0 && t < 0.0 {
            return None;
        }
        if s < 0.0 {
            t0 = t0.max(s / (s - t));
        } else if t < 0.0 {
            t1 = t1.min(s / (s - t));
        }
    }
    (poly.len() > 2 && t1 - t0 > 1e-9).then(|| (a + (b - a) * t0, a + (b - a) * t1))
}

/// A convex outline drawn in by `d` all round (out, when less than
/// nothing); with `stand`, its level bottom edge stays where it is.
/// Empty when nothing is left.
pub fn inset(poly: &[DVec2], d: f64, stand: bool) -> Vec<DVec2> {
    if poly.len() < 3 {
        return vec![];
    }
    let low = poly.iter().map(|p| p.y).fold(f64::MAX, f64::min);
    let mut out = if d < 0.0 {
        let (lo, hi) = poly
            .iter()
            .fold((poly[0], poly[0]), |(a, b), p| (a.min(*p), b.max(*p)));
        let (lo, hi) = (lo + DVec2::splat(4.0 * d), hi - DVec2::splat(4.0 * d));
        vec![lo, DVec2::new(hi.x, lo.y), hi, DVec2::new(lo.x, hi.y)]
    } else {
        poly.to_vec()
    };
    for (i, &a) in poly.iter().enumerate() {
        let b = poly[(i + 1) % poly.len()];
        let Some(u) = (b - a).try_normalize() else {
            continue;
        };
        let floor = stand && (a.y - low).abs() < 1e-9 && (b.y - low).abs() < 1e-9;
        let by = if floor { 0.0 } else { d };
        out = half(&out, a + u.perp() * by, u);
    }
    out
}

impl Opening {
    /// Its shape seen from outside, when its head is not level.
    pub fn profile(&self) -> Option<Profile> {
        let shaped = matches!(
            self.kind,
            crate::OpeningKind::Window | crate::OpeningKind::Door | crate::OpeningKind::Hole
        ) && !self.is_round()
            && !self.is_garage()
            && self.sliding().is_none();
        let h = self.head.filter(|_| shaped)?;
        // a door stands on the floor
        let kind = match h.kind {
            HeadKind::Circle if self.kind == crate::OpeningKind::Door => HeadKind::Round,
            k => k,
        };
        Some(Head { kind, ..h }.profile(self.width, self.height))
    }

    /// The same along its wall, from its edge nearest the wall's start.
    pub fn profile_on(&self, wall: &crate::Wall) -> Option<Profile> {
        let p = self.profile()?;
        // facing the wall's left, its left is at the wall's end
        Some(if self.faces_left(wall) {
            p.mirrored(self.width)
        } else {
            p
        })
    }

    /// How high a level opening as wide and as large is: for what takes
    /// windows only as rectangles.
    pub fn even_height(&self) -> f64 {
        match self.profile() {
            Some(p) if self.width > 1e-9 => p.area() / self.width,
            _ => self.height,
        }
    }

    /// Its head in the words of a list: "semicircular arch", with the rise
    /// where that is chosen.
    pub fn head_words(&self, tr: &dyn Fn(&str) -> String) -> Option<String> {
        self.profile()?;
        let h = self.head?;
        let name = tr(h.kind.label()).to_lowercase();
        Some(if h.kind.has_rise() {
            let r = h.rise_in(self.width, self.height) * 1000.0;
            format!(
                "{name} ({} {r:.0} mm)",
                tr(h.kind.rise_label()).to_lowercase()
            )
        } else {
            name
        })
    }

    /// All round the hole it makes, metres.
    pub fn perimeter(&self) -> f64 {
        match self.profile().map(|p| p.outline()) {
            Some(p) => (0..p.len())
                .map(|i| p[i].distance(p[(i + 1) % p.len()]))
                .sum(),
            None => 2.0 * (self.width + self.height),
        }
    }

    /// The area of the hole it makes, m².
    pub fn area(&self) -> f64 {
        self.profile()
            .map_or(self.width * self.height, |p| p.area())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_head_fits_its_opening_and_is_convex() {
        for kind in HeadKind::ALL {
            for rise in [None, Some(0.01), Some(0.4), Some(9.0)] {
                for (w, h) in [(1.0, 1.5), (2.4, 1.2), (0.6, 0.6)] {
                    let head = Head {
                        rise,
                        ..Head::new(kind)
                    };
                    let p = head.profile(w, h).outline();
                    let n = p.len();
                    for i in 0..n {
                        let (a, b, c) = (p[i], p[(i + 1) % n], p[(i + 2) % n]);
                        assert!((b - a).perp_dot(c - b) > -1e-9, "{kind:?} {rise:?} {w}");
                        assert!(a.x > -1e-9 && a.x < w + 1e-9 && a.y > -1e-9 && a.y < h + 1e-9);
                    }
                    let top = p.iter().map(|q| q.y).fold(f64::MIN, f64::max);
                    assert!((top - h).abs() < 1e-9, "{kind:?} reaches its height");
                }
            }
        }
    }

    #[test]
    fn areas_are_the_shapes_own() {
        let area = |k, w: f64, h: f64| Head::new(k).profile(w, h).area();
        // an arch drawn in chords is a little under its true area
        let near = |a: f64, b: f64| (a / b - 1.0).abs() < 0.005;
        assert!(near(area(HeadKind::Round, 1.0, 1.5), 1.0 + PI / 8.0));
        assert!(near(area(HeadKind::Circle, 1.0, 1.0), PI / 4.0));
        assert!(near(area(HeadKind::Triangle, 1.0, 1.5), 1.25));
        assert!(near(area(HeadKind::Slanted, 1.0, 1.5), 1.375));
        assert!(near(
            area(HeadKind::Radiused, 1.0, 1.0),
            1.0 - 2.0 * 0.0225 * (1.0 - PI / 4.0)
        ));
    }

    #[test]
    fn insets_and_cuts_stay_inside() {
        let p = Head::new(HeadKind::Radiused).profile(1.0, 1.5).outline();
        // further in than the corners' radius, the corners are square
        let q = inset(&p, 0.2, true);
        assert_eq!(q.len(), 4, "{q:?}");
        let area = |q: &[DVec2]| crate::polygon::signed_area2(q) / 2.0;
        assert!((area(&q) - 0.6 * 1.3).abs() < 1e-9);
        assert!(inset(&p, 0.6, false).is_empty());
        let out = inset(&p, -0.1, true);
        assert!(area(&out) > area(&p));
        assert!(out.iter().all(|q| q.y > -1e-9));
        let t = Head::new(HeadKind::Triangle).profile(1.0, 1.5).outline();
        let left = clipped(&t, 0.0, 0.5, 0.0, 9.0);
        assert!((area(&left) - 0.625).abs() < 1e-9);
        assert!(clipped(&t, 2.0, 3.0, 0.0, 1.0).is_empty());
        // a line across the triangle ends on its two slopes
        let (a, b) = cut_line(&t, DVec2::new(-1.0, 1.25), DVec2::new(2.0, 1.25)).unwrap();
        assert!((a.x - 0.25).abs() < 1e-9 && (b.x - 0.75).abs() < 1e-9);
        assert!(cut_line(&t, DVec2::new(0.0, 2.0), DVec2::new(1.0, 2.0)).is_none());
    }
}
