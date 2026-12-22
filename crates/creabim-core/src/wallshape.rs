//! A wall's own shape: its outline as seen in elevation (a gable with a
//! broken top, a wall stepping down with the ground) and its faces off
//! the plumb (a leaning or a tapering wall) (George 2026-12-21).
//!
//! The outline is kept along the wall as a share of its length, so it goes
//! with the wall when that moves, turns or gets longer. The wall's height
//! is always its highest point: raising the wall, or the level its top is
//! tied to, takes the whole top up, and its lowest base point is always
//! the wall's base ([`settle`]).
//!
//! The angles are of the wall's left and right face (start → end) from the
//! plumb. The layers outside the core lean with their face, each as thick
//! as the build-up has it, square to the face; the core fills what is
//! between them.

use crate::walls::{TopFace, MIN_HEIGHT};
use crate::{Element, ElementKind, Model, Op, Transaction, Wall};
use glam::DVec2;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// What a wall has of its own beside its line, thickness and height.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WallShape {
    /// The top from the wall's start to its end: (share of its length,
    /// height over its base, m). Two points at one place make a step.
    /// Empty: level at the wall's height.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub top: Vec<DVec2>,
    /// The base, likewise. Empty: level.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub base: Vec<DVec2>,
    /// The left and the right face's angle from the plumb, degrees,
    /// towards the wall's left positive.
    #[serde(skip_serializing_if = "plumb")]
    pub lean: [f64; 2],
}

fn plumb(l: &[f64; 2]) -> bool {
    l.iter().all(|a| a.abs() < 1e-9)
}

/// The most a face may lean, degrees.
pub const MOST_LEAN: f64 = 60.0;

/// Height of outline `line` at share `t` of the wall's length.
pub fn height_at(line: &[DVec2], t: f64) -> Option<f64> {
    let (first, last) = (line.first()?, line.last()?);
    if t <= first.x {
        return Some(first.y);
    }
    for w in line.windows(2) {
        if t <= w[1].x {
            let d = w[1].x - w[0].x;
            return Some(if d < 1e-9 {
                w[1].y
            } else {
                w[0].y + (w[1].y - w[0].y) * (t - w[0].x) / d
            });
        }
    }
    Some(last.y)
}

fn area_under(line: &[DVec2]) -> f64 {
    line.windows(2)
        .map(|w| (w[1].x - w[0].x) * (w[0].y + w[1].y) / 2.0)
        .sum()
}

impl WallShape {
    pub fn is_plain(&self) -> bool {
        self.top.is_empty() && self.base.is_empty() && plumb(&self.lean)
    }

    pub fn leans(&self) -> bool {
        !plumb(&self.lean)
    }

    /// The faces are not parallel: the wall gets thinner or thicker up.
    pub fn tapers(&self) -> bool {
        (self.lean[0] - self.lean[1]).abs() > 1e-9
    }

    /// The highest point of the top and the lowest of the base.
    fn reach(&self) -> (Option<f64>, Option<f64>) {
        (
            self.top.iter().map(|p| p.y).reduce(f64::max),
            self.base.iter().map(|p| p.y).reduce(f64::min),
        )
    }

    /// Its shape mirrored along the wall's own line: left is right.
    pub fn mirror(&mut self) {
        let [l, r] = self.lean;
        self.lean = [-r, -l];
    }

    /// The part between shares `a` and `b` of the wall's length.
    pub fn part(&self, a: f64, b: f64) -> WallShape {
        let cut = |line: &[DVec2]| -> Vec<DVec2> {
            let (Some(p), Some(q)) = (height_at(line, a + 1e-9), height_at(line, b - 1e-9)) else {
                return vec![];
            };
            let mut out = vec![DVec2::new(0.0, p)];
            out.extend(
                line.iter()
                    .filter(|p| p.x > a + 1e-6 && p.x < b - 1e-6)
                    .map(|p| DVec2::new((p.x - a) / (b - a), p.y)),
            );
            out.push(DVec2::new(1.0, q));
            out
        };
        WallShape {
            top: cut(&self.top),
            base: cut(&self.base),
            lean: self.lean,
        }
    }

    fn check(&self, w: &Wall) -> Result<(), String> {
        for line in [&self.top, &self.base] {
            if line.is_empty() {
                continue;
            }
            let ok = line.len() >= 2
                && line.iter().all(|p| p.is_finite())
                && line[0].x.abs() < 1e-9
                && (line[line.len() - 1].x - 1.0).abs() < 1e-9
                && line.windows(2).all(|w| w[1].x >= w[0].x - 1e-9);
            if !ok {
                return Err("a wall's outline runs from its start to its end".into());
            }
        }
        if !(self.top.is_empty() && self.base.is_empty()) {
            if w.is_arc() || w.curtain.is_some() {
                return Err("only a straight solid wall can have its own outline".into());
            }
            let at = |t: f64| {
                height_at(&self.top, t).unwrap_or(w.height)
                    - height_at(&self.base, t).unwrap_or(0.0)
            };
            // an end may run out to nothing, as a dormer's cheek does
            let least = |t: f64| {
                if t > 1e-9 && t < 1.0 - 1e-9 {
                    MIN_HEIGHT
                } else {
                    0.0
                }
            };
            let line = || self.top.iter().chain(&self.base).map(|p| p.x);
            if line().any(|t| {
                [t - 1e-6, t + 1e-6]
                    .iter()
                    .any(|x| at(x.clamp(0.0, 1.0)) < least(t) - 1e-6)
            }) || !line().chain([0.5]).any(|t| at(t) > MIN_HEIGHT)
            {
                return Err("the wall's top would come down to its base".into());
            }
        }
        if self
            .lean
            .iter()
            .any(|a| !(a.is_finite() && a.abs() <= MOST_LEAN))
        {
            return Err("a wall's face leans too far".into());
        }
        if self.leans() {
            if w.curtain.is_some() {
                return Err("a curtain wall can't lean".into());
            }
            // the core must not run out before the top
            let t = w.thickness / 2.0;
            let l = Lean::new(self.lean, (-t, t));
            if l.at(t, w.height) - l.at(-t, w.height) < 0.01 {
                return Err("the wall's faces would meet under its top".into());
            }
        }
        Ok(())
    }
}

/// Is wall `w`'s own shape one it can have?
pub fn validate(w: &Wall) -> Result<(), String> {
    w.shape.as_deref().map_or(Ok(()), |s| s.check(w))
}

/// Where a leaning wall's faces and the lines between its layers are at a
/// height.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lean {
    /// Tangents of the left and the right face's angle.
    tan: [f64; 2],
    /// How much wider than square to the face a layer is, level.
    wide: [f64; 2],
    /// The core at the base: its right and its left side.
    core: (f64, f64),
    /// The same as the build-up has it.
    drawn: (f64, f64),
    /// Its start and its end meet another leaning wall: they are mitred
    /// all the way up. Else they stay over where they are at the base.
    pub mitred: [bool; 2],
}

impl Lean {
    pub fn new(lean: [f64; 2], core: (f64, f64)) -> Lean {
        let (lo, hi) = (core.0.min(core.1), core.0.max(core.1));
        let rad = lean.map(f64::to_radians);
        let mid = (lo + hi) / 2.0;
        let k = 1.0 / ((rad[0] + rad[1]) / 2.0).cos();
        Lean {
            tan: rad.map(f64::tan),
            wide: rad.map(|a| 1.0 / a.cos()),
            core: (mid + (lo - mid) * k, mid + (hi - mid) * k),
            drawn: (lo, hi),
            mitred: [false; 2],
        }
    }

    /// Where what is `s` across the plumb wall is `v` over its base.
    pub fn at(&self, s: f64, v: f64) -> f64 {
        let left = self.core.1 + self.tan[0] * v;
        let right = self.core.0 + self.tan[1] * v;
        let (lo, hi) = self.drawn;
        if s >= hi {
            left + (s - hi) * self.wide[0]
        } else if s <= lo {
            right + (s - lo) * self.wide[1]
        } else {
            right + (left - right) * (s - lo) / (hi - lo)
        }
    }
}

/// How wall `w` leans, if it does.
pub fn lean(model: &Model, w: &Wall) -> Option<Lean> {
    let s = w.shape.as_deref().filter(|s| s.leans())?;
    let mut out = Lean::new(s.lean, crate::walls::core_span(model, w));
    let meets = |p: DVec2| {
        model.iter().any(|e| match &e.kind {
            ElementKind::Wall(o) => {
                o.level == w.level
                    && o.shape.as_deref().is_some_and(WallShape::leans)
                    && (o.start, o.end) != (w.start, w.end)
                    && [o.start, o.end]
                        .iter()
                        .any(|q| q.distance(p) < (o.thickness + w.thickness) / 2.0)
            }
            _ => false,
        })
    };
    out.mitred = [meets(w.start), meets(w.end)];
    Some(out)
}

/// Outline `line` of wall `w` as planes over its plan, its base at `z0`.
fn planes(w: &Wall, line: &[DVec2], z0: f64) -> Vec<TopFace> {
    // past the wall's ends (its corners' mitres) and faces (its lean)
    const PAST: f64 = 5.0;
    let (len, d) = (w.length(), w.direction());
    let n = d.perp() * (PAST + w.thickness);
    let last = line.len().saturating_sub(1);
    line.windows(2)
        .enumerate()
        .filter(|(_, p)| p[1].x - p[0].x > 1e-9)
        .map(|(i, p)| {
            let (u0, u1) = (p[0].x * len, p[1].x * len);
            let g = d * ((p[1].y - p[0].y) / (u1 - u0));
            let a = w.start + d * if i == 0 { -PAST } else { u0 };
            let b = w.start + d * if i + 1 == last { len + PAST } else { u1 };
            TopFace {
                outline: vec![a - n, b - n, b + n, a + n],
                g,
                c: z0 + p[0].y - g.dot(w.start + d * u0),
            }
        })
        .collect()
}

/// The planes wall `w`'s own top lies in; none for a level one.
pub fn top_planes(model: &Model, w: &Wall) -> Vec<TopFace> {
    w.shape.as_deref().map_or(vec![], |s| {
        planes(w, &s.top, crate::walls::base_z(model, w))
    })
}

/// The planes its own base lies in.
pub fn base_planes(model: &Model, w: &Wall) -> Vec<TopFace> {
    w.shape.as_deref().map_or(vec![], |s| {
        planes(w, &s.base, crate::walls::base_z(model, w))
    })
}

/// Wall `w`'s face as its own outline has it, openings not off, over its
/// length times its height; measured up its slope when it leans.
pub fn area_factor(w: &Wall) -> f64 {
    let Some(s) = w.shape.as_deref() else {
        return 1.0;
    };
    let top = if s.top.is_empty() {
        1.0
    } else {
        area_under(&s.top) / w.height.max(1e-9)
    };
    let base = area_under(&s.base) / w.height.max(1e-9);
    (top - base) / slope(s)
}

/// The cosine of the way a wall's middle leans.
fn slope(s: &WallShape) -> f64 {
    ((s.lean[0] + s.lean[1]) / 2.0).to_radians().cos()
}

/// How many times its build-up's thickness wall `w` is thick on average,
/// square to its middle.
pub fn thickness_factor(w: &Wall) -> f64 {
    let Some(s) = w.shape.as_deref().filter(|s| s.tapers()) else {
        return 1.0;
    };
    let t = w.thickness / 2.0;
    let l = Lean::new(s.lean, (-t, t));
    // at the middle of its height
    let v = w.height * area_factor(w) * slope(s) / 2.0;
    (l.at(t, v) - l.at(-t, v)) * slope(s) / w.thickness.max(1e-9)
}

/// Wall `w` given a top of its own to shape: as it is now, level.
pub fn own_top(w: &mut Wall) {
    let h = w.height;
    let s = w.shape.get_or_insert_with(Default::default);
    if s.top.is_empty() {
        s.top = vec![DVec2::new(0.0, h), DVec2::new(1.0, h)];
    }
}

/// Wall `w` given a base of its own to shape.
pub fn own_base(w: &mut Wall) {
    let s = w.shape.get_or_insert_with(Default::default);
    if s.base.is_empty() {
        s.base = vec![DVec2::ZERO, DVec2::X];
    }
}

/// A shape with nothing of its own left is dropped.
pub fn tidy(w: &mut Wall) {
    if w.shape.as_ref().is_some_and(|s| s.is_plain()) {
        w.shape = None;
    }
}

/// The points of the wall's own outline: its top's, then its base's.
pub fn points(w: &Wall) -> Vec<DVec2> {
    w.shape
        .as_deref()
        .map_or(vec![], |s| s.top.iter().chain(&s.base).copied().collect())
}

/// Where on its own top (a share of the length, the height over the base)
/// the grip of wall `w`'s whole top stands clear of the points; none
/// without them.
pub fn level_spot(w: &Wall) -> Option<DVec2> {
    let top = &w.shape.as_deref().filter(|s| !s.top.is_empty())?.top;
    top.windows(2)
        .map(|p| ((p[0] + p[1]) / 2.0, p[1].x - p[0].x))
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .map(|x| x.0)
}

/// The line point `i` of [`points`] is on, and its number there.
fn line_of(s: &mut WallShape, i: usize) -> Option<(&mut Vec<DVec2>, usize)> {
    let n = s.top.len();
    let (line, i) = if i < n {
        (&mut s.top, i)
    } else {
        (&mut s.base, i - n)
    };
    (i < line.len()).then_some((line, i))
}

/// Point `i` of [`points`] put at `to`: the ends only up and down, the
/// others between their neighbours.
pub fn set_point(w: &mut Wall, i: usize, to: DVec2) {
    let Some((line, i)) = w.shape.as_deref_mut().and_then(|s| line_of(s, i)) else {
        return;
    };
    let last = line.len() - 1;
    let x = if i == 0 {
        0.0
    } else if i == last {
        1.0
    } else {
        to.x.clamp(line[i - 1].x, line[i + 1].x)
    };
    line[i] = DVec2::new(x, to.y);
}

/// A point added in the middle of the stretch after point `i`; its number.
pub fn insert_point(w: &mut Wall, i: usize) -> Option<usize> {
    let (line, k) = line_of(w.shape.as_deref_mut()?, i)?;
    let (p, q) = (line[k], *line.get(k + 1)?);
    line.insert(k + 1, (p + q) / 2.0);
    Some(i + 1)
}

/// Point `i` taken out; the ends stay.
pub fn remove_point(w: &mut Wall, i: usize) -> bool {
    let Some((line, k)) = w.shape.as_deref_mut().and_then(|s| line_of(s, i)) else {
        return false;
    };
    let inner = k > 0 && k + 1 < line.len();
    if inner {
        line.remove(k);
    }
    inner
}

/// The edits that keep the walls `tx` changed as tall as their own
/// outline: one whose outline was edited takes its height from it, one
/// raised or lowered (by hand or by its level) takes its outline along.
pub fn settle(model: &Model, tx: &Transaction) -> Transaction {
    let mut out = Transaction::new("Settle wall outlines");
    let mut before: BTreeMap<crate::ElementId, Option<&Element>> = BTreeMap::new();
    for op in &tx.ops {
        match op {
            Op::Replace { before: b, .. } => {
                before.entry(b.id).or_insert(Some(b));
            }
            Op::Insert(e) => {
                before.entry(e.id).or_insert(None);
            }
            Op::Remove(_) => {}
        }
    }
    for (id, was) in before {
        let Some(e) = model.get(id) else { continue };
        let ElementKind::Wall(w) = &e.kind else {
            continue;
        };
        let Some(s) = w.shape.as_deref() else {
            continue;
        };
        let same_top = matches!(
            was.map(|e| &e.kind),
            Some(ElementKind::Wall(b)) if b.shape.as_deref().is_some_and(|b| b.top == s.top)
        );
        let mut now = w.clone();
        let mut shape = s.clone();
        let (high, low) = s.reach();
        if let Some(high) = high {
            if same_top {
                shape.top.iter_mut().for_each(|p| p.y += w.height - high);
            } else {
                raise(&mut now, high - w.height);
            }
        }
        if let Some(low) = low.filter(|l| l.abs() > 1e-9) {
            now.base_offset += low;
            now.height -= low;
            for p in shape.top.iter_mut().chain(&mut shape.base) {
                p.y -= low;
            }
        }
        now.shape = Some(Box::new(shape));
        if now != *w {
            let mut after = e.clone();
            after.kind = ElementKind::Wall(now);
            out = out.replace(e.clone(), after);
        }
    }
    out
}

/// The wall's top `d` higher, also over the level it is tied to.
fn raise(w: &mut Wall, d: f64) {
    if d.abs() < 1e-9 {
        return;
    }
    w.height += d;
    if let crate::WallTop::UpToLevel { offset, .. } = &mut w.top {
        *offset += d;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Document, ElementId, Level, WallTop};

    fn doc(f: impl FnOnce(&mut Wall)) -> (Document, ElementId, ElementId) {
        let mut doc = Document::new();
        let level = |z: f64| {
            Element::new(
                "L",
                ElementKind::Level(Level {
                    elevation: z,
                    height: 3.0,
                }),
            )
        };
        let (a, b) = (level(0.0), level(3.0));
        let (l, up) = (a.id, b.id);
        let mut w = Wall::new(l, DVec2::ZERO, DVec2::new(8.0, 0.0), 0.3, 3.0);
        w.top = WallTop::UpToLevel {
            level: up,
            offset: 0.0,
        };
        f(&mut w);
        let e = Element::new("Stena", ElementKind::Wall(w));
        let id = e.id;
        doc.commit(Transaction::new("t").insert(a).insert(b).insert(e))
            .unwrap();
        (doc, id, up)
    }

    fn wall(doc: &Document, id: ElementId) -> Wall {
        match &doc.model().get(id).unwrap().kind {
            ElementKind::Wall(w) => w.clone(),
            _ => unreachable!(),
        }
    }

    fn edit(doc: &mut Document, id: ElementId, f: impl FnOnce(&mut Wall)) -> bool {
        let was = doc.model().get(id).unwrap().clone();
        let mut now = was.clone();
        if let ElementKind::Wall(w) = &mut now.kind {
            f(w);
        }
        doc.commit(Transaction::new("e").replace(was, now)).is_ok()
    }

    /// A gable: 3 m at its ends, a step at a quarter, 5 m at its middle.
    fn gable(w: &mut Wall) {
        own_top(w);
        let s = w.shape.as_mut().unwrap();
        s.top = vec![
            DVec2::new(0.0, 3.0),
            DVec2::new(0.25, 3.0),
            DVec2::new(0.25, 4.0),
            DVec2::new(0.5, 5.0),
            DVec2::new(1.0, 3.0),
        ];
    }

    #[test]
    fn a_gable_is_as_tall_as_its_top_and_goes_up_with_its_level() {
        let (mut doc, id, up) = doc(gable);
        let w = wall(&doc, id);
        assert!((w.height - 5.0).abs() < 1e-9);
        // 2 m at 3, 2 m rising 4 to 5, 4 m falling 5 to 3, over 8 × 5
        assert!((area_factor(&w) - (6.0 + 9.0 + 16.0) / 40.0).abs() < 1e-9);
        let p = crate::walls::wall_profile(doc.model(), &w).unwrap();
        let z = |x: f64| p.z_at(DVec2::new(x, 0.1)).unwrap();
        assert!((z(1.0) - 3.0).abs() < 1e-9);
        assert!((z(3.0) - 4.5).abs() < 1e-9 && (z(6.0) - 4.0).abs() < 1e-9);
        // the level it is tied to half a metre up: the whole top with it
        let was = doc.model().get(up).unwrap().clone();
        let mut now = was.clone();
        if let ElementKind::Level(l) = &mut now.kind {
            l.elevation = 3.5;
        }
        doc.commit(Transaction::new("l").replace(was, now)).unwrap();
        let w = wall(&doc, id);
        assert!((w.height - 5.5).abs() < 1e-9);
        let s = w.shape.as_ref().unwrap();
        assert!((s.top[0].y - 3.5).abs() < 1e-9 && (s.top[3].y - 5.5).abs() < 1e-9);
        assert!(doc.undo());
        assert!((wall(&doc, id).shape.unwrap().top[3].y - 5.0).abs() < 1e-9);
    }

    #[test]
    fn a_point_moves_between_its_neighbours_and_can_go() {
        let (mut doc, id, _) = doc(gable);
        assert!(edit(&mut doc, id, |w| set_point(
            w,
            3,
            DVec2::new(0.1, 6.0)
        )));
        let w = wall(&doc, id);
        assert_eq!(w.shape.as_ref().unwrap().top[3], DVec2::new(0.25, 6.0));
        assert!((w.height - 6.0).abs() < 1e-9);
        assert!(edit(&mut doc, id, |w| {
            assert!(!remove_point(w, 0));
            assert!(remove_point(w, 3));
            assert_eq!(insert_point(w, 2), Some(3));
        }));
        let w = wall(&doc, id);
        assert_eq!(w.shape.as_ref().unwrap().top.len(), 5);
        assert!((w.height - 4.0).abs() < 1e-9);
        // an end may run out to nothing, but not through the base, and
        // between the ends some wall has to stay
        assert!(edit(&mut doc, id, |w| set_point(w, 0, DVec2::ZERO)));
        assert!(!edit(&mut doc, id, |w| set_point(w, 0, DVec2::NEG_Y * 0.1)));
        assert!(!edit(&mut doc, id, |w| set_point(
            w,
            1,
            DVec2::new(0.2, 0.0)
        )));
    }

    #[test]
    fn a_base_stepping_down_takes_the_walls_base_with_it() {
        let (mut doc, id, _) = doc(|_| {});
        assert!(edit(&mut doc, id, |w| {
            own_base(w);
            set_point(w, 1, DVec2::new(1.0, -0.8));
        }));
        let w = wall(&doc, id);
        assert!((w.base_offset + 0.8).abs() < 1e-9 && (w.height - 3.8).abs() < 1e-9);
        let s = w.shape.as_ref().unwrap();
        assert_eq!(s.base, vec![DVec2::new(0.0, 0.8), DVec2::X]);
        let p = crate::walls::wall_profile(doc.model(), &w).unwrap();
        assert!((p.base_at(DVec2::new(4.0, 0.0)).unwrap() + 0.4).abs() < 1e-9);
    }

    #[test]
    fn a_leaning_wall_keeps_its_layers_square_to_its_faces() {
        // 60 % more on the left of a 0,2 core
        let l = Lean::new([30.0, 30.0], (-0.15, 0.05));
        let c = 30f64.to_radians().cos();
        assert!((l.at(0.15, 0.0) - l.at(0.05, 0.0) - 0.1 / c).abs() < 1e-9);
        assert!((l.at(0.05, 0.0) - l.at(-0.15, 0.0) - 0.2 / c).abs() < 1e-9);
        let t = 30f64.to_radians().tan();
        assert!((l.at(0.0, 2.0) - l.at(0.0, 0.0) - 2.0 * t).abs() < 1e-9);
        let mut w = Wall::new(ElementId::new(), DVec2::ZERO, DVec2::X * 4.0, 0.3, 3.0);
        w.shape = Some(Box::new(WallShape {
            lean: [30.0, 30.0],
            ..Default::default()
        }));
        assert!((area_factor(&w) - 1.0 / c).abs() < 1e-9);
        assert_eq!(thickness_factor(&w), 1.0);
        // one tapering to nothing under its top is refused
        w.shape.as_mut().unwrap().lean = [-4.0, 4.0];
        assert!(validate(&w).is_err());
        w.shape.as_mut().unwrap().lean = [-2.0, 0.0];
        assert!(validate(&w).is_ok());
        assert!(thickness_factor(&w) < 1.0);
    }

    #[test]
    fn a_wall_cut_in_two_shares_its_outline() {
        let mut w = Wall::new(ElementId::new(), DVec2::ZERO, DVec2::X * 8.0, 0.3, 5.0);
        gable(&mut w);
        let s = w.shape.unwrap();
        let (a, b) = (s.part(0.0, 0.5), s.part(0.5, 1.0));
        assert_eq!(a.top.len(), 4);
        assert!((a.top[3].y - 5.0).abs() < 1e-6 && (a.top[1].x - 0.5).abs() < 1e-9);
        assert!((b.top[0].y - 5.0).abs() < 1e-6 && (b.top[1].y - 3.0).abs() < 1e-6);
    }
}
