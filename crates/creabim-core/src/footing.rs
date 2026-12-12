//! Foundation footings: strip footings running under walls and pad
//! footings under columns (or placed on their own).
//!
//! A footing hangs off a level like everything else, its top `below` that
//! level. One placed under a wall or a column is hosted by it: a strip
//! follows its wall's centreline and sits `below` the wall's base, a pad
//! stays centred under its column and turns with it, so moving, turning or
//! re-levelling the host takes the footing along. Deleting the host
//! deletes its footing, as it would on site.
//!
//! Strip footings meet one another the way walls do: two strips whose
//! lines meet in an L are mitred, one ending on the middle of another (a
//! T) stops at its side, and crossing strips clean up (see
//! [`crate::joins`]). An end that meets nothing runs on past the wall by
//! as much as the footing is wider than it, so the footing stands proud of
//! the wall all round.

use crate::{
    joins::{plain_joins, WallEnds},
    Element, ElementId, ElementKind, Model, Transaction, Wall,
};
use glam::{DVec2, DVec3};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// What kind of footing it is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum FootingKind {
    /// A continuous strip under a wall (IFC's STRIP_FOOTING).
    #[default]
    Strip,
    /// A rectangular pad under a column (IFC's PAD_FOOTING).
    Pad,
    /// A bored pile: a round shaft `width` across, `thickness` long from
    /// its head down to its toe (IfcPile BORED), under a column or on its
    /// own, as PilonDesigner's `pilota`.
    Pile,
}

impl FootingKind {
    pub fn label(self) -> &'static str {
        match self {
            FootingKind::Strip => "Strip footing",
            FootingKind::Pad => "Pad footing",
            FootingKind::Pile => "Pile",
        }
    }

    /// The name a new footing of this kind is given in the model, in
    /// Slovak (George 2026-12-10: "všetky Strip footing premenuj na
    /// základový pás", the pads too).
    pub fn element_name(self) -> &'static str {
        match self {
            FootingKind::Strip => "Základový pás",
            FootingKind::Pad => "Základová pätka",
            FootingKind::Pile => "Pilóta",
        }
    }

    /// The IFC predefined type it exports as.
    pub fn ifc_type(self) -> &'static str {
        match self {
            FootingKind::Strip => "STRIP_FOOTING",
            FootingKind::Pad => "PAD_FOOTING",
            FootingKind::Pile => "BORED",
        }
    }

    /// Placed about a point (a pad or a pile), not along a line.
    pub fn at_point(self) -> bool {
        self != FootingKind::Strip
    }
}

/// Where a strip under a wall lies across it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum FootingAlign {
    /// Centred on the wall's centreline.
    #[default]
    Line,
    /// Its outer edge set by the outer face of the wall's load-bearing
    /// layer, `align_offset` proud of it.
    CoreExterior,
    /// Its inner edge set by the inner face of the load-bearing layer,
    /// `align_offset` proud of it.
    CoreInterior,
}

impl FootingAlign {
    pub const ALL: [FootingAlign; 3] = [
        FootingAlign::Line,
        FootingAlign::CoreExterior,
        FootingAlign::CoreInterior,
    ];

    pub fn label(self) -> &'static str {
        match self {
            FootingAlign::Line => "Centred on the wall",
            FootingAlign::CoreExterior => "To the core, outside",
            FootingAlign::CoreInterior => "To the core, inside",
        }
    }
}

/// A footing: a strip along a line, or a pad about a point.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Footing {
    pub level: ElementId,
    pub kind: FootingKind,
    /// A strip's line starts here; a pad is centred here. Under a host the
    /// host's position wins (this is kept for when it is let go).
    pub start: DVec2,
    /// Where a strip's line ends. Not used by a pad.
    #[serde(default)]
    pub end: DVec2,
    /// A pad's turn, degrees counter-clockwise (added to its column's).
    #[serde(default)]
    pub rotation: f64,
    /// Across a strip, or a pad's side along its own x axis.
    pub width: f64,
    /// A pad's side along its own y axis. Not used by a strip.
    #[serde(default)]
    pub length: f64,
    /// Top to underside.
    pub thickness: f64,
    /// How far the top sits below its level, or below the base of the
    /// wall or column it is under.
    #[serde(default)]
    pub below: f64,
    #[serde(default)]
    pub material: Option<ElementId>,
    /// The wall (for a strip) or column (for a pad) it is under.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub host: Option<ElementId>,
    /// Under a wall: where it lies across it.
    #[serde(default)]
    pub align: FootingAlign,
    /// How far its edge stands proud of the core face it is set by
    /// (negative: set back under the wall).
    #[serde(default)]
    pub align_offset: f64,
    /// Set on the level it is modelled on (George 2026-11-20): its
    /// underside this far above the level's floor (0: on it), moving with
    /// the level; `below` is then not used, under a host too. None is the
    /// old way: its top `below` under its level or its host's base.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base_offset: Option<f64>,
}

/// Default sizes: a strip 600 wide and 300 thick, a pad 1200 square and
/// 400 thick, both with their top on the level.
pub const STRIP_WIDTH: f64 = 0.6;
pub const STRIP_THICKNESS: f64 = 0.3;
pub const PAD_SIZE: f64 = 1.2;
pub const PAD_THICKNESS: f64 = 0.4;
/// The sides of the polygon a pile's circle is drawn with.
pub const PILE_SIDES: usize = 32;
/// A pile's default, as PilonDesigner's: Ø 600, its head 1.2 m under the
/// level's floor and its toe 9.2 m (8 m long), reinforced concrete.
pub const PILE_DIAMETER: f64 = 0.6;
pub const PILE_LENGTH: f64 = 8.0;
pub const PILE_HEAD_BELOW: f64 = 1.2;

impl Footing {
    /// A strip footing on `level` along `start` → `end`.
    pub fn strip(level: ElementId, start: DVec2, end: DVec2) -> Self {
        Self {
            level,
            kind: FootingKind::Strip,
            start,
            end,
            rotation: 0.0,
            width: STRIP_WIDTH,
            length: 0.0,
            thickness: STRIP_THICKNESS,
            below: 0.0,
            material: None,
            host: None,
            align: FootingAlign::Line,
            align_offset: 0.0,
            base_offset: None,
        }
    }

    /// A pad footing on `level` centred on `center`.
    pub fn pad(level: ElementId, center: DVec2) -> Self {
        Self {
            level,
            kind: FootingKind::Pad,
            start: center,
            end: center,
            rotation: 0.0,
            width: PAD_SIZE,
            length: PAD_SIZE,
            thickness: PAD_THICKNESS,
            below: 0.0,
            material: None,
            host: None,
            align: FootingAlign::Line,
            align_offset: 0.0,
            base_offset: None,
        }
    }

    /// A bored pile on `level`, its head's centre at `center`.
    pub fn pile(level: ElementId, center: DVec2) -> Self {
        Self {
            kind: FootingKind::Pile,
            width: PILE_DIAMETER,
            length: PILE_DIAMETER,
            thickness: PILE_LENGTH,
            below: PILE_HEAD_BELOW,
            ..Self::pad(level, center)
        }
    }

    /// A pile under column `id`, on the column's base level.
    pub fn pile_under_column(id: ElementId, column: &crate::Column) -> Self {
        let mut f = Self::pile(column.level, column.position);
        f.host = Some(id);
        f
    }

    /// A strip footing under wall `id`, on the wall's level.
    pub fn under_wall(id: ElementId, wall: &Wall) -> Self {
        let mut f = Self::strip(wall.level, wall.start, wall.end);
        f.host = Some(id);
        // at least as wide as the wall, standing proud of it either side
        f.width = f.width.max(wall.thickness + 0.3);
        f
    }

    /// A pad footing under column `id`, on the column's base level.
    pub fn under_column(id: ElementId, column: &crate::Column) -> Self {
        let mut f = Self::pad(column.level, column.position);
        f.host = Some(id);
        f
    }

    /// The wall it is under, when it is a strip under one that exists.
    pub fn host_wall<'a>(&self, model: &'a Model) -> Option<&'a Wall> {
        match (self.kind, model.get(self.host?).map(|e| &e.kind)) {
            (FootingKind::Strip, Some(ElementKind::Wall(w))) => Some(w),
            _ => None,
        }
    }

    /// The column it is under, when it is a pad under one that exists.
    pub fn host_column<'a>(&self, model: &'a Model) -> Option<&'a crate::Column> {
        match (self.kind, model.get(self.host?).map(|e| &e.kind)) {
            (FootingKind::Pad | FootingKind::Pile, Some(ElementKind::Column(c))) => Some(c),
            _ => None,
        }
    }

    /// The level whose plan it shows on: its host's, or its own.
    pub fn plan_level(&self, model: &Model) -> ElementId {
        if self.base_offset.is_some() && model.level(self.level).is_some() {
            return self.level;
        }
        if let Some(w) = self.host_wall(model) {
            return w.level;
        }
        if let Some(c) = self.host_column(model) {
            return c.level;
        }
        self.level
    }

    /// A strip's line as built: along its wall's centreline, or its own.
    pub fn line(&self, model: &Model) -> (DVec2, DVec2) {
        match self.host_wall(model) {
            Some(w) => {
                let n = (w.end - w.start).normalize_or_zero().perp();
                let d = self.shift(model, w);
                (w.start + n * d, w.end + n * d)
            }
            None => (self.start, self.end),
        }
    }

    /// How far across its wall (left of start → end positive) a strip's
    /// line lies from the wall's centreline.
    pub fn shift(&self, model: &Model, w: &Wall) -> f64 {
        // a curved wall keeps its strip on its own line
        if w.is_arc() {
            return 0.0;
        }
        // across the wall from its centreline, which `start` and `end` are
        let (ext, int) = crate::walls::core_span(model, w);
        let out = if ext < int { -1.0 } else { 1.0 };
        let h = self.width / 2.0;
        match self.align {
            FootingAlign::Line => 0.0,
            // the edge outside the core face by the offset, the strip in
            FootingAlign::CoreExterior => ext + out * self.align_offset - out * h,
            FootingAlign::CoreInterior => int - out * self.align_offset + out * h,
        }
    }

    /// A pad's centre and turn as built.
    pub fn place(&self, model: &Model) -> (DVec2, f64) {
        match self.host_column(model) {
            Some(c) => (c.position, c.rotation + self.rotation),
            None => (self.start, self.rotation),
        }
    }

    /// The absolute height of the top: below the host's base, or the level.
    pub fn top(&self, model: &Model) -> f64 {
        if let Some(o) = self.base_offset {
            return crate::members::elevation(model, self.level) + o + self.thickness;
        }
        let base = if let Some(w) = self.host_wall(model) {
            crate::walls::base_z(model, w)
        } else if let Some(c) = self.host_column(model) {
            c.span(model).0
        } else {
            crate::members::elevation(model, self.level)
        };
        base - self.below
    }

    /// Move it up by `dz`, whichever way it is set.
    pub fn lift(&mut self, dz: f64) {
        match &mut self.base_offset {
            Some(o) => *o += dz,
            None => self.below -= dz,
        }
    }

    /// A pad's outline in plan, counter-clockwise; a pile's circle.
    pub fn pad_outline(&self, model: &Model) -> Vec<DVec2> {
        let (c, turn) = self.place(model);
        if self.kind == FootingKind::Pile {
            let r = self.width / 2.0;
            return (0..PILE_SIDES)
                .map(|i| {
                    let a = std::f64::consts::TAU * i as f64 / PILE_SIDES as f64;
                    c + DVec2::new(a.cos(), a.sin()) * r
                })
                .collect();
        }
        let r = DVec2::from_angle(turn.to_radians());
        let (x, y) = (self.width / 2.0, self.length / 2.0);
        [(-x, -y), (x, -y), (x, y), (-x, y)]
            .iter()
            .map(|&(a, b)| c + r.rotate(DVec2::new(a, b)))
            .collect()
    }

    /// The plan length of a strip.
    pub fn strip_length(&self, model: &Model) -> f64 {
        // round the arc under a curved wall
        if let Some(w) = self.host_wall(model).filter(|w| w.is_arc()) {
            return w.length();
        }
        let (a, b) = self.line(model);
        a.distance(b)
    }

    /// The point grips and readouts start from: a strip's middle or a
    /// pad's centre, at its top.
    pub fn anchor(&self, model: &Model) -> DVec3 {
        let p = match self.kind {
            FootingKind::Strip => {
                let (a, b) = self.line(model);
                (a + b) / 2.0
            }
            FootingKind::Pad | FootingKind::Pile => self.place(model).0,
        };
        p.extend(self.top(model))
    }

    pub fn validate(&self) -> Result<(), String> {
        let positive = |v: f64, what: &str| {
            if v.is_finite() && v > 0.0 {
                Ok(())
            } else {
                Err(format!("{what} must be positive, got {v}"))
            }
        };
        positive(self.width, "footing width")?;
        positive(self.thickness, "footing thickness")?;
        if !(self.below.is_finite() && self.rotation.is_finite()) {
            return Err("footing depth and turn must be numbers".into());
        }
        if !(self.start.is_finite() && self.end.is_finite()) {
            return Err("footing position must be finite".into());
        }
        match self.kind {
            FootingKind::Pad | FootingKind::Pile => positive(self.length, "footing length"),
            FootingKind::Strip if self.host.is_none() => {
                positive(self.start.distance(self.end), "footing length")
            }
            FootingKind::Strip => Ok(()),
        }
    }
}

/// Every strip footing's plan pieces, by footing.
pub type Strips = HashMap<ElementId, Vec<Vec<DVec2>>>;

/// The plan outlines of every strip footing in the model, each in one
/// piece or more (crossing strips cut each other into pieces), mitred and
/// trimmed where strips meet.
pub fn strip_outlines(model: &Model) -> Strips {
    // worked out once per model revision (revisions are unique across
    // models): every footing's plan and mesh asks for all of them
    static LAST: std::sync::Mutex<Option<(u64, Strips)>> = std::sync::Mutex::new(None);
    let rev = model.revision();
    if rev != 0 {
        if let Some((r, m)) = LAST.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
            if *r == rev {
                return m.clone();
            }
        }
    }
    let out = strip_outlines_now(model);
    if rev != 0 {
        *LAST.lock().unwrap_or_else(|e| e.into_inner()) = Some((rev, out.clone()));
    }
    out
}

fn strip_outlines_now(model: &Model) -> HashMap<ElementId, Vec<Vec<DVec2>>> {
    // each strip as a wall as wide as it, on the level its plan is on
    let mut lines: Vec<(ElementId, Wall, f64)> = vec![];
    for e in model.iter() {
        let ElementKind::Footing(f) = &e.kind else {
            continue;
        };
        if f.kind != FootingKind::Strip {
            continue;
        }
        let (a, b) = f.line(model);
        let mut w = Wall::new(f.plan_level(model), a, b, f.width, 1.0);
        w.disallow_join = [false; 2];
        // under a curved wall, curved as it is
        w.bulge = f.host_wall(model).map_or(0.0, |hw| hw.bulge);
        // a free end runs on as far as the strip stands proud of its wall
        let proud = f
            .host_wall(model)
            .map_or(0.0, |hw| ((f.width - hw.thickness) / 2.0).max(0.0));
        lines.push((e.id, w, proud));
    }
    let walls: Vec<(ElementId, Wall)> = lines.iter().map(|(id, w, _)| (*id, w.clone())).collect();
    let joins = plain_joins(&walls);
    let mut out = HashMap::new();
    let mut curved = HashMap::new();
    for (id, w, proud) in &lines {
        if w.length() < 1e-6 {
            continue;
        }
        if w.is_arc() {
            // a band round the arc, its ends square; kept out of the
            // trimming below, which cuts convex pieces only
            let t = w.thickness / 2.0;
            let mut us = vec![0.0];
            us.extend(w.bends());
            us.push(w.length());
            let mut band: Vec<DVec2> = us.iter().map(|u| w.place(*u, -t)).collect();
            band.extend(us.iter().rev().map(|u| w.place(*u, t)));
            curved.insert(*id, vec![band]);
            continue;
        }
        let mut ends: WallEnds = joins.get(id).cloned().unwrap_or_default();
        for (k, p) in [(0, w.start), (1, w.end)] {
            let free = !lines.iter().any(|(oid, o, _)| {
                oid != id
                    && o.level == w.level
                    && segment_distance(p, o.start, o.end) <= (o.thickness + w.thickness) / 2.0
            });
            if free && *proud > 0.0 {
                if k == 0 {
                    ends.start = [*proud; 2];
                } else {
                    ends.end = [*proud; 2];
                }
            }
        }
        let d = w.direction();
        let n = d.perp();
        let t = w.thickness / 2.0;
        let pieces: Vec<Vec<DVec2>> = ends
            .local_outlines(w, (-t, t))
            .into_iter()
            .map(|piece| {
                piece
                    .into_iter()
                    .map(|q| w.start + d * q.x + n * q.y)
                    .collect()
            })
            .filter(|p: &Vec<DVec2>| p.len() >= 3)
            .collect();
        out.insert(*id, pieces);
    }
    let straight: Vec<_> = lines.iter().filter(|l| !l.1.is_arc()).cloned().collect();
    trim_overlaps(model, &straight, &mut out);
    out.extend(curved);
    out
}

/// Strips whose ends run into each other without joining (walls of
/// different thicknesses on different location lines leave their
/// centrelines apart, so the ends don't meet exactly) overlap. There the
/// stronger strip (wider, or first drawn) runs through and the other
/// loses what the stronger covers, as walls do: no concrete counted twice,
/// no overlapping solids, no part of either left out (A7-12).
fn trim_overlaps(
    model: &Model,
    lines: &[(ElementId, Wall, f64)],
    out: &mut HashMap<ElementId, Vec<Vec<DVec2>>>,
) {
    let depth = |id: ElementId| match model.get(id).map(|e| &e.kind) {
        Some(ElementKind::Footing(f)) => Some((f.top(model), f.thickness)),
        _ => None,
    };
    for (j, (lid, lw, _)) in lines.iter().enumerate() {
        for (i, (wid, ww, _)) in lines.iter().enumerate() {
            if wid == lid || ww.level != lw.level {
                continue;
            }
            // the stronger runs through
            let wins = ww.thickness > lw.thickness + 1e-9
                || ((ww.thickness - lw.thickness).abs() <= 1e-9 && i < j);
            if !wins {
                continue;
            }
            match (depth(*wid), depth(*lid)) {
                (Some((t1, d1)), Some((t2, d2)))
                    if (t1 - t2).abs() < 1e-6 && (d1 - d2).abs() < 1e-6 => {}
                _ => continue,
            }
            let (Some(win), Some(lose)) = (out.get(wid).cloned(), out.get(lid).cloned()) else {
                continue;
            };
            if !overlap_much(&lose, &win) {
                continue;
            }
            let mut pieces = lose;
            for w in &win {
                pieces = pieces
                    .into_iter()
                    .flat_map(|p| {
                        if overlap_area(&p, w) > MIN_OVERLAP {
                            minus_convex(&p, w)
                        } else {
                            vec![p]
                        }
                    })
                    .collect();
            }
            out.insert(*lid, pieces);
        }
    }
}

/// `p` less convex `q`: the parts of `p` outside each of `q`'s edges in
/// turn, as convex pieces that neither overlap nor leave a gap (slivers
/// dropped).
fn minus_convex(p: &[DVec2], q: &[DVec2]) -> Vec<Vec<DVec2>> {
    let ccw = crate::polygon::signed_area2(q) > 0.0;
    let mut rest = p.to_vec();
    let mut out = vec![];
    for k in 0..q.len() {
        let (a, b) = (q[k], q[(k + 1) % q.len()]);
        let d = b - a;
        let inward = if ccw { d.perp() } else { -d.perp() };
        let outside = clip_half_plane(&rest, a, -inward);
        if outside.len() >= 3 && crate::polygon::signed_area2(&outside).abs() / 2.0 > 1e-6 {
            out.push(outside);
        }
        rest = clip_half_plane(&rest, a, inward);
        if rest.len() < 3 {
            break;
        }
    }
    out
}

/// Overlaps smaller than this (m²) are strips that already join, their
/// edges touching.
const MIN_OVERLAP: f64 = 1e-4;

/// Do any of pieces `a` overlap any of pieces `b` by more than a touch?
fn overlap_much(a: &[Vec<DVec2>], b: &[Vec<DVec2>]) -> bool {
    a.iter()
        .any(|p| b.iter().any(|q| overlap_area(p, q) > MIN_OVERLAP))
}

/// The area two outlines share; `q` is convex (a strip piece).
fn overlap_area(p: &[DVec2], q: &[DVec2]) -> f64 {
    if !crate::polygon::overlap(p, q) {
        return 0.0;
    }
    let ccw = crate::polygon::signed_area2(q) > 0.0;
    let mut part = p.to_vec();
    for k in 0..q.len() {
        let (a, b) = (q[k], q[(k + 1) % q.len()]);
        let d = b - a;
        // inward normal: left of a counter-clockwise outline
        let inward = if ccw { d.perp() } else { -d.perp() };
        part = clip_half_plane(&part, a, inward);
        if part.len() < 3 {
            return 0.0;
        }
    }
    crate::polygon::signed_area2(&part).abs() / 2.0
}

/// The part of `poly` on the side of the line through `point` that
/// `normal` points to (Sutherland-Hodgman, one edge).
fn clip_half_plane(poly: &[DVec2], point: DVec2, normal: DVec2) -> Vec<DVec2> {
    let inside = |p: DVec2| (p - point).dot(normal) >= -1e-9;
    let mut out = vec![];
    for k in 0..poly.len() {
        let (a, b) = (poly[k], poly[(k + 1) % poly.len()]);
        let (ia, ib) = (inside(a), inside(b));
        if ia {
            out.push(a);
        }
        if ia != ib {
            let (da, db) = ((a - point).dot(normal), (b - point).dot(normal));
            out.push(a + (b - a) * (da / (da - db)));
        }
    }
    out
}

pub fn segment_distance(p: DVec2, a: DVec2, b: DVec2) -> f64 {
    let d = b - a;
    let t = ((p - a).dot(d) / d.length_squared().max(1e-12)).clamp(0.0, 1.0);
    p.distance(a + d * t)
}

/// The plan outlines of footing `e`: a pad's rectangle, or a strip's
/// pieces (given the model's [`strip_outlines`], to work them out once).
pub fn outlines(
    model: &Model,
    e: &Element,
    strips: Option<&HashMap<ElementId, Vec<Vec<DVec2>>>>,
) -> Vec<Vec<DVec2>> {
    let ElementKind::Footing(f) = &e.kind else {
        return vec![];
    };
    match f.kind {
        FootingKind::Pad | FootingKind::Pile => vec![f.pad_outline(model)],
        FootingKind::Strip => match strips {
            Some(s) => s.get(&e.id).cloned().unwrap_or_default(),
            None => strip_outlines(model).remove(&e.id).unwrap_or_default(),
        },
    }
}

/// Where the underside of footings steps: the plan edges two footings
/// share whose undersides lie at different heights, with the footing on
/// the deeper side's id (drawn heavy and dashed in plan).
pub fn steps(model: &Model) -> Vec<(ElementId, DVec2, DVec2)> {
    let strips = strip_outlines(model);
    let all: Vec<(ElementId, f64, Vec<Vec<DVec2>>)> = model
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::Footing(f) => Some((
                e.id,
                f.top(model) - f.thickness,
                outlines(model, e, Some(&strips)),
            )),
            _ => None,
        })
        .collect();
    let edges = |pieces: &Vec<Vec<DVec2>>| -> Vec<(DVec2, DVec2)> {
        pieces
            .iter()
            .flat_map(|p| (0..p.len()).map(move |i| (p[i], p[(i + 1) % p.len()])))
            .collect()
    };
    let mut out = vec![];
    for (i, (ia, za, pa)) in all.iter().enumerate() {
        for (ib, zb, pb) in &all[i + 1..] {
            if (za - zb).abs() < 1e-3 {
                continue;
            }
            let deeper = if za < zb { *ia } else { *ib };
            for (a0, a1) in edges(pa) {
                let len = a0.distance(a1);
                if len < 1e-6 {
                    continue;
                }
                let d = (a1 - a0) / len;
                for (b0, b1) in edges(pb) {
                    let on = |p: DVec2| (p - a0).perp_dot(d).abs() < 1e-4;
                    if !(on(b0) && on(b1)) {
                        continue;
                    }
                    let (t0, t1) = ((b0 - a0).dot(d), (b1 - a0).dot(d));
                    let (lo, hi) = (t0.min(t1).max(0.0), t0.max(t1).min(len));
                    if hi - lo > 1e-4 {
                        out.push((deeper, a0 + d * lo, a0 + d * hi));
                    }
                }
            }
        }
    }
    out
}

/// The footings already under `host`.
pub fn footings_under(model: &Model, host: ElementId) -> Vec<ElementId> {
    model
        .iter()
        .filter(|e| matches!(&e.kind, ElementKind::Footing(f) if f.host == Some(host)))
        .map(|e| e.id)
        .collect()
}

/// New footings under each of `hosts` that has none yet: a strip under
/// each wall, a pad under each column; `stamp` makes each an instance of
/// a type (or leaves it be). One undo step. Returns the edit and the new
/// footings' ids.
pub fn under(
    model: &Model,
    hosts: &[ElementId],
    stamp: &dyn Fn(&mut Element),
) -> (Transaction, Vec<ElementId>) {
    let mut tx = Transaction::new("Footings under selection");
    let mut ids = vec![];
    for id in hosts {
        if !footings_under(model, *id).is_empty() {
            continue;
        }
        let Some(e) = model.get(*id) else { continue };
        let (name, f) = match &e.kind {
            ElementKind::Wall(w) if w.curtain.is_none() => {
                let mut f = Footing::under_wall(*id, w);
                // its top at the underside of a ground slab the wall stands in
                // (or beside it: a floor between the walls stops at their
                // faces, and a slab drawn to their centrelines has its edge
                // right under the wall's middle)
                let base = crate::walls::base_z(model, w);
                let mid = (w.start + w.end) / 2.0;
                let n = (w.end - w.start).normalize_or_zero().perp();
                let off = w.thickness / 2.0 + 0.05;
                let depth = [mid, mid + n * off, mid - n * off]
                    .into_iter()
                    .filter_map(|p| crate::members::slab_depth_at(model, p, base))
                    .fold(None, |m: Option<f64>, d| Some(m.map_or(d, |m| m.max(d))));
                if let Some(d) = depth {
                    f.below = d;
                }
                (FootingKind::Strip.element_name(), f)
            }
            ElementKind::Column(c) => (
                FootingKind::Pad.element_name(),
                Footing::under_column(*id, c),
            ),
            _ => continue,
        };
        let mut fe = Element::new(name, ElementKind::Footing(f));
        stamp(&mut fe);
        ids.push(fe.id);
        tx = tx.insert(fe);
    }
    (tx, ids)
}

/// The footing let go of its host: where the host put it, its own.
pub fn detached(model: &Model, f: &Footing) -> Footing {
    let mut out = f.clone();
    match f.kind {
        FootingKind::Strip => {
            let (a, b) = f.line(model);
            out.start = a;
            out.end = b;
            if let Some(w) = f.host_wall(model).filter(|_| f.base_offset.is_none()) {
                out.level = w.level;
                out.below = f.below - w.base_offset;
            }
        }
        FootingKind::Pad | FootingKind::Pile => {
            let (c, turn) = f.place(model);
            out.start = c;
            out.end = c;
            out.rotation = turn;
            if let Some(col) = f.host_column(model).filter(|_| f.base_offset.is_none()) {
                out.level = col.level;
                out.below = f.below - col.base_offset;
            }
        }
    }
    out.host = None;
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Level, Profile};

    fn model_with(walls: &[(DVec2, DVec2)]) -> (Model, ElementId, Vec<ElementId>) {
        let mut m = Model::new();
        let level = Element::new(
            "L0",
            ElementKind::Level(Level {
                elevation: 0.0,
                height: 3.0,
            }),
        );
        let lid = level.id;
        let mut tx = Transaction::new("t").insert(level);
        let mut ids = vec![];
        for (a, b) in walls {
            let w = Element::new("W", ElementKind::Wall(Wall::new(lid, *a, *b, 0.3, 3.0)));
            ids.push(w.id);
            tx = tx.insert(w);
        }
        tx.apply(&mut m).unwrap();
        (m, lid, ids)
    }

    #[test]
    fn a_pile_under_a_column_sits_on_its_axis_as_a_round_shaft() {
        let (mut m, lid, _) = model_with(&[]);
        let c = crate::Column::new(
            lid,
            DVec2::new(3.0, 2.0),
            Profile::Rectangle {
                width: 0.3,
                depth: 0.3,
            },
        );
        let ce = Element::new("C", ElementKind::Column(c.clone()));
        let cid = ce.id;
        Transaction::new("c").insert(ce).apply(&mut m).unwrap();
        let f = Footing::pile_under_column(cid, &c);
        assert_eq!(f.kind, FootingKind::Pile);
        assert!(f.kind.at_point());
        // George's PilonDesigner defaults: Ø 600, 8 m long, head 1.2 m down
        assert_eq!((f.width, f.thickness, f.below), (0.6, 8.0, 1.2));
        let ring = f.pad_outline(&m);
        assert_eq!(ring.len(), PILE_SIDES);
        for p in &ring {
            assert!((p.distance(c.position) - 0.3).abs() < 1e-9);
        }
        let back: Footing = serde_json::from_str(&serde_json::to_string(&f).unwrap()).unwrap();
        assert_eq!(back.kind, FootingKind::Pile);
    }

    #[test]
    fn a_strip_set_by_the_core_stands_its_offset_proud_of_it() {
        let (m, _, ids) = model_with(&[(DVec2::ZERO, DVec2::new(10.0, 0.0))]);
        let ElementKind::Wall(w) = &m.get(ids[0]).unwrap().kind else {
            unreachable!()
        };
        let mut f = Footing::under_wall(ids[0], w);
        f.width = 0.6;
        assert!(f.line(&m).0.y.abs() < 1e-9);
        // the exterior is on the right (−y): the outer edge 50 mm out
        f.align = FootingAlign::CoreExterior;
        f.align_offset = 0.05;
        let y = f.line(&m).0.y;
        assert!((y - 0.1).abs() < 1e-9, "{y}");
        f.align = FootingAlign::CoreInterior;
        let y = f.line(&m).0.y;
        assert!((y + f.width / 2.0 - 0.2).abs() < 1e-9, "{y}");
    }

    #[test]
    fn a_strip_set_by_the_core_of_a_layered_wall_drawn_on_its_face() {
        let (mut m, _, ids) = model_with(&[(DVec2::ZERO, DVec2::new(10.0, 0.0))]);
        crate::skbase::add_base(&m).apply(&mut m).unwrap();
        // insulation 140, membrane 5, formwork blocks 300, outside first
        let asm = crate::assembly::assemblies(&m)
            .iter()
            .find(|(_, n, _)| n.starts_with("Nadzákladová stena"))
            .unwrap()
            .0;
        let before = m.get(ids[0]).unwrap().clone();
        let mut after = before.clone();
        if let ElementKind::Wall(w) = &mut after.kind {
            w.thickness = 0.445;
            w.assembly = Some(asm);
            // drawn on its outer face: start and end stay its centreline
            w.location = crate::LocationLine::ExteriorFace;
        }
        Transaction::new("t")
            .replace(before, after)
            .apply(&mut m)
            .unwrap();
        let ElementKind::Wall(w) = &m.get(ids[0]).unwrap().kind else {
            unreachable!()
        };
        let mut f = Footing::under_wall(ids[0], w);
        f.width = 0.6;
        f.align = FootingAlign::CoreExterior;
        f.align_offset = 0.15;
        // the outside (−y) face of the blocks lies 145 in from the wall's
        let core = -0.2225 + 0.145;
        let edge = f.line(&m).0.y - 0.3;
        assert!((edge - (core - 0.15)).abs() < 1e-9, "{edge}");
    }

    fn area(p: &[DVec2]) -> f64 {
        crate::polygon::signed_area2(p).abs() / 2.0
    }

    #[test]
    fn strips_under_a_circle_of_two_half_walls_fill_as_bands() {
        let mut m = Model::new();
        let level = Element::new(
            "L0",
            ElementKind::Level(Level {
                elevation: 0.0,
                height: 3.0,
            }),
        );
        let lid = level.id;
        let (a, b) = (DVec2::new(20.0, -3.0), DVec2::new(20.0 + 2.0 * 2.743, -3.0));
        let mut tx = Transaction::new("t").insert(level);
        let mut ids = vec![];
        for (s, e) in [(a, b), (b, a)] {
            let mut w = Wall::new(lid, s, e, 0.2, 3.0);
            w.bulge = 1.0;
            let we = Element::new("W", ElementKind::Wall(w));
            ids.push(we.id);
            tx = tx.insert(we);
        }
        tx.apply(&mut m).unwrap();
        let (tx, fids) = under(&m, &ids, &|_| {});
        tx.apply(&mut m).unwrap();
        let strips = strip_outlines(&m);
        for id in &fids {
            for band in &strips[id] {
                let tris = crate::polygon::triangulate(band);
                let filled: f64 = tris
                    .iter()
                    .map(|t| {
                        crate::polygon::signed_area2(&[band[t[0]], band[t[1]], band[t[2]]]).abs()
                            / 2.0
                    })
                    .sum();
                // half a ring 600 wide round radius 2.743
                let ring = std::f64::consts::PI * 2.743 * 0.6;
                assert!((area(band) - ring).abs() < 0.05, "{} vs {ring}", area(band));
                assert!(
                    (filled - area(band)).abs() < 1e-6,
                    "{filled} vs {}",
                    area(band)
                );
            }
        }
    }

    #[test]
    fn a_strip_under_a_curved_wall_follows_its_arc() {
        // a half circle of radius 2.5 round (2.5, 0)
        let mut m = Model::new();
        let level = Element::new(
            "L0",
            ElementKind::Level(Level {
                elevation: 0.0,
                height: 3.0,
            }),
        );
        let lid = level.id;
        let mut w = Wall::new(lid, DVec2::ZERO, DVec2::new(5.0, 0.0), 0.3, 3.0);
        w.bulge = 1.0;
        let we = Element::new("W", ElementKind::Wall(w));
        let wid = we.id;
        Transaction::new("t")
            .insert(level)
            .insert(we)
            .apply(&mut m)
            .unwrap();
        let (tx, ids) = under(&m, &[wid], &|_| {});
        tx.apply(&mut m).unwrap();
        let band = &strip_outlines(&m)[&ids[0]][0];
        let c = DVec2::new(2.5, 0.0);
        // every corner on one of its faces, 300 either side of the arc
        for p in band {
            let r = p.distance(c);
            assert!(
                (r - 2.2).abs() < 1e-6 || (r - 2.8).abs() < 1e-6,
                "{p} at {r}"
            );
        }
        assert!(band.len() > 10);
        // it fills as a band, not the half disc inside it
        let tris = crate::polygon::triangulate(band);
        let filled: f64 = tris
            .iter()
            .map(|t| {
                crate::polygon::signed_area2(&[band[t[0]], band[t[1]], band[t[2]]]).abs() / 2.0
            })
            .sum();
        assert!(
            (filled - area(band)).abs() < 1e-6,
            "{filled} vs {}",
            area(band)
        );
        let f = match &m.get(ids[0]).unwrap().kind {
            ElementKind::Footing(f) => f.clone(),
            _ => unreachable!(),
        };
        assert!((f.strip_length(&m) - 2.5 * std::f64::consts::PI).abs() < 1e-6);
    }

    #[test]
    fn strips_under_an_l_of_walls_mitre_at_the_corner() {
        let (mut m, _, walls) = model_with(&[
            (DVec2::ZERO, DVec2::new(5.0, 0.0)),
            (DVec2::new(5.0, 0.0), DVec2::new(5.0, 4.0)),
        ]);
        let (tx, ids) = under(&m, &walls, &|_| {});
        tx.apply(&mut m).unwrap();
        assert_eq!(ids.len(), 2);
        let outlines = strip_outlines(&m);
        let a = &outlines[&ids[0]][0];
        // 600 wide, mitred to the outer corner at x = 5.3, and proud of
        // the free end by (600 - 300) / 2
        let xmax = a.iter().map(|p| p.x).fold(f64::MIN, f64::max);
        let xmin = a.iter().map(|p| p.x).fold(f64::MAX, f64::min);
        assert!((xmax - 5.3).abs() < 1e-6, "{a:?}");
        assert!((xmin + 0.15).abs() < 1e-6, "{a:?}");
        // the two strips together cover the L with no overlap
        let b = &outlines[&ids[1]][0];
        let total = area(a) + area(b);
        // each as long as its faces on average: (5.45 + 4.85) / 2 and (4.45 + 3.85) / 2
        let expected = 5.15 * 0.6 + 4.15 * 0.6;
        assert!((total - expected).abs() < 1e-6, "{total} vs {expected}");
    }

    #[test]
    fn a_strip_follows_its_wall_and_a_pad_its_column() {
        let (mut m, lid, walls) = model_with(&[(DVec2::ZERO, DVec2::new(4.0, 0.0))]);
        let col = Element::new(
            "C",
            ElementKind::Column(crate::Column::new(
                lid,
                DVec2::new(2.0, 2.0),
                Profile::Rectangle {
                    width: 0.3,
                    depth: 0.3,
                },
            )),
        );
        let cid = col.id;
        Transaction::new("c").insert(col).apply(&mut m).unwrap();
        let (tx, ids) = under(&m, &[walls[0], cid], &|_| {});
        tx.apply(&mut m).unwrap();
        // a second time adds nothing
        assert!(under(&m, &[walls[0], cid], &|_| {}).1.is_empty());
        let mut w = m.get(walls[0]).unwrap().clone();
        if let ElementKind::Wall(w) = &mut w.kind {
            w.end = DVec2::new(6.0, 0.0);
            w.base_offset = 0.5;
        }
        let mut c = m.get(cid).unwrap().clone();
        if let ElementKind::Column(c) = &mut c.kind {
            c.position = DVec2::new(3.0, 3.0);
        }
        Transaction::new("move")
            .replace(m.get(walls[0]).unwrap().clone(), w)
            .replace(m.get(cid).unwrap().clone(), c)
            .apply(&mut m)
            .unwrap();
        let ElementKind::Footing(strip) = &m.get(ids[0]).unwrap().kind else {
            panic!()
        };
        assert_eq!(strip.line(&m).1, DVec2::new(6.0, 0.0));
        assert!((strip.top(&m) - 0.5).abs() < 1e-9);
        let ElementKind::Footing(pad) = &m.get(ids[1]).unwrap().kind else {
            panic!()
        };
        assert_eq!(pad.place(&m).0, DVec2::new(3.0, 3.0));
        // let go, it stays where it was
        let free = detached(&m, pad);
        assert_eq!(free.place(&m).0, DVec2::new(3.0, 3.0));
        assert!(free.host.is_none());
        // deleting the wall deletes its footing
        let tx = Transaction::new("del").remove_cascade(&m, walls[0]);
        tx.apply(&mut m).unwrap();
        assert!(m.get(ids[0]).is_none());
        assert!(m.get(ids[1]).is_some());
    }

    #[test]
    fn a_tee_stops_at_the_side_of_the_through_strip() {
        let (mut m, _, walls) = model_with(&[
            (DVec2::new(0.0, 0.0), DVec2::new(6.0, 0.0)),
            (DVec2::new(3.0, 0.0), DVec2::new(3.0, 4.0)),
        ]);
        let (tx, ids) = under(&m, &walls, &|_| {});
        tx.apply(&mut m).unwrap();
        let o = strip_outlines(&m);
        let stem = &o[&ids[1]][0];
        let ymin = stem.iter().map(|p| p.y).fold(f64::MAX, f64::min);
        assert!((ymin - 0.3).abs() < 1e-6, "{stem:?}");
    }

    #[test]
    fn footings_save_and_read_back_and_types_fit_their_kind() {
        let lid = ElementId::new();
        let f = Footing::pad(lid, DVec2::new(1.0, 2.0));
        let json = serde_json::to_string(&f).unwrap();
        assert!(!json.contains("host"));
        assert_eq!(serde_json::from_str::<Footing>(&json).unwrap(), f);
        // the fewest fields still read
        let bare = format!(
            r#"{{"level":"{}","kind":"Strip","start":[0.0,0.0],"width":0.6,"thickness":0.3}}"#,
            lid.0
        );
        let s: Footing = serde_json::from_str(&bare).unwrap();
        assert_eq!((s.below, s.length, s.host), (0.0, 0.0, None));
        let strip_type = crate::types::TypeParams::Footing(crate::types::FootingType {
            kind: FootingKind::Strip,
            width: 0.9,
            length: 0.0,
            thickness: 0.4,
            material: None,
        });
        assert!(!crate::types::fits(
            &strip_type,
            &ElementKind::Footing(f.clone())
        ));
        assert!(crate::types::fits(
            &strip_type,
            &ElementKind::Footing(s.clone())
        ));
        let mut e = Element::new("S", ElementKind::Footing(s));
        crate::types::apply(&Model::new(), &strip_type, &mut e, &[]);
        let ElementKind::Footing(s) = &e.kind else {
            panic!()
        };
        assert_eq!((s.width, s.thickness), (0.9, 0.4));
    }
}

#[cfg(test)]
mod join_tests {
    use super::*;

    /// The starter house's strip footings don't overlap anywhere, and
    /// every point under a wall with a footing is still on one (A7-12:
    /// four walls of different thicknesses meet at the stair hall).
    #[test]
    fn starter_strips_neither_overlap_nor_leave_walls_bare() {
        let m = crate::starter::starter_house();
        let strips = strip_outlines(&m);
        let pieces: Vec<(ElementId, &Vec<DVec2>)> = strips
            .iter()
            .flat_map(|(id, ps)| ps.iter().map(move |p| (*id, p)))
            .collect();
        let step = 0.01;
        let mut overlap = 0.0;
        for (k, (a, pa)) in pieces.iter().enumerate() {
            for (b, pb) in &pieces[k + 1..] {
                if a == b || !crate::polygon::overlap(pa, pb) {
                    continue;
                }
                let lo = pa
                    .iter()
                    .chain(pb.iter())
                    .fold(DVec2::MAX, |x, y| x.min(*y));
                let hi = pa
                    .iter()
                    .chain(pb.iter())
                    .fold(DVec2::MIN, |x, y| x.max(*y));
                let mut x = lo.x + step / 2.0;
                while x < hi.x {
                    let mut y = lo.y + step / 2.0;
                    while y < hi.y {
                        let p = DVec2::new(x, y);
                        if crate::polygon::contains(pa, p) && crate::polygon::contains(pb, p) {
                            overlap += step * step;
                        }
                        y += step;
                    }
                    x += step;
                }
            }
        }
        assert!(overlap < 2e-4, "strip footings overlap by {overlap:.4} m²");

        let joins = crate::wall_joins(&m);
        let mut bare = 0;
        for e in m.iter() {
            let ElementKind::Footing(f) = &e.kind else {
                continue;
            };
            let Some(wid) = f.host else {
                continue;
            };
            let Some(ElementKind::Wall(w)) = m.get(wid).map(|e| &e.kind) else {
                continue;
            };
            let ends = joins.get(&wid).cloned().unwrap_or_default();
            let fp = ends.footprint(w);
            // sample inside the wall's footprint, a centimetre in from its edges
            let (d, n) = (w.direction(), w.direction().perp());
            let (len, t) = (w.length(), w.thickness / 2.0);
            let mut u = 0.01;
            while u < len - 0.01 {
                for v in [-t + 0.01, 0.0, t - 0.01] {
                    let p = w.start + d * u + n * v;
                    if crate::polygon::contains(&fp, p)
                        && !pieces.iter().any(|(_, q)| crate::polygon::contains(q, p))
                    {
                        bare += 1;
                    }
                }
                u += 0.05;
            }
        }
        assert_eq!(bare, 0, "{bare} points under walls have no footing");
    }
}

#[cfg(test)]
mod slab_tests {
    use super::*;

    #[test]
    fn a_strip_footing_starts_under_the_slab_its_wall_stands_in() {
        let m = crate::sample::sample_house();
        let walls: Vec<ElementId> = m
            .iter()
            .filter(|e| matches!(&e.kind, ElementKind::Wall(w) if w.curtain.is_none()))
            .map(|e| e.id)
            .collect();
        let mut checked = 0;
        for id in walls {
            let ElementKind::Wall(w) = &m.get(id).unwrap().kind else {
                continue;
            };
            let base = crate::walls::base_z(&m, w);
            let Some(d) = crate::members::slab_depth_at(&m, (w.start + w.end) / 2.0, base) else {
                continue;
            };
            let mut m2 = m.clone();
            for f in footings_under(&m2, id) {
                let _ = m2.remove(f);
            }
            let (tx, ids) = under(&m2, &[id], &|_| {});
            let mut doc = crate::Document::from_model(m2);
            doc.commit(tx).unwrap();
            let ElementKind::Footing(f) = &doc.model().get(ids[0]).unwrap().kind else {
                unreachable!()
            };
            assert!((f.top(doc.model()) - (base - d)).abs() < 1e-6);
            checked += 1;
        }
        assert!(checked > 0, "some wall stands in a slab");
    }
}

/// Footings still named by the old English defaults ("Strip footing",
/// "Pad footing", "Pile") renamed in Slovak, once on loading; a name the
/// designer typed stays.
pub fn mend_names(model: &Model) -> Option<crate::Transaction> {
    let mut tx = crate::Transaction::new("Footing names in Slovak");
    for e in model.iter() {
        let ElementKind::Footing(f) = &e.kind else {
            continue;
        };
        let old = e.name.as_str();
        if [
            FootingKind::Strip.label(),
            FootingKind::Pad.label(),
            FootingKind::Pile.label(),
        ]
        .contains(&old)
        {
            let mut after = e.clone();
            after.name = f.kind.element_name().to_string();
            tx = tx.replace(e.clone(), after);
        }
    }
    (!tx.ops.is_empty()).then_some(tx)
}
