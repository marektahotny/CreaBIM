//! How walls keep their place as things around them change, as in Revit:
//!
//! - the location line a wall is drawn along stays put when the wall gets
//!   thicker, changes assembly or is flipped (it flips about that line);
//! - a top tied to a level follows that level, and the base follows its
//!   own, so moving or changing a level resizes the walls tied to it;
//! - a top attached to a roof or slab follows its underside, cut to the
//!   slope ([`top_profile`]).
//!
//! The first two are kept by [`settle`], which the [`crate::Document`] runs
//! after every edit, so each holds whatever made the change.

use crate::{
    assembly, ElementId, ElementKind, LocationLine, Model, Op, Opening, Transaction, Wall, WallTop,
};
use glam::DVec2;
use serde::{Deserialize, Serialize};

/// The span across a wall of its core, `(exterior side, interior side)`,
/// left of start → end positive. A wall without layers is all core.
pub fn core_span(model: &Model, wall: &Wall) -> (f64, f64) {
    let t = wall.thickness / 2.0;
    let (lo, hi) = wall
        .assembly
        .and_then(|a| match &model.get(a)?.kind {
            ElementKind::Assembly(asm) if !asm.layers.is_empty() && asm.total() > 1e-9 => {
                Some(assembly::wall_core(asm, wall))
            }
            _ => None,
        })
        .unwrap_or((-t, t));
    if wall.flip {
        (hi, lo)
    } else {
        (lo, hi)
    }
}

/// How far the wall's location line is from its centreline, across the
/// wall (left of start → end positive).
pub fn location_offset(model: &Model, wall: &Wall) -> f64 {
    offset_of(model, wall, wall.location)
}

/// Where `line` would lie across `wall`, from its centreline.
pub fn offset_of(model: &Model, wall: &Wall, line: LocationLine) -> f64 {
    let t = wall.thickness / 2.0;
    // the exterior is on the right unless the wall is flipped
    let ext = if wall.flip { t } else { -t };
    match line {
        LocationLine::Centre => 0.0,
        LocationLine::ExteriorFace => ext,
        LocationLine::InteriorFace => -ext,
        LocationLine::CoreCentre => {
            let (a, b) = core_span(model, wall);
            (a + b) / 2.0
        }
        LocationLine::CoreExterior => core_span(model, wall).0,
        LocationLine::CoreInterior => core_span(model, wall).1,
        LocationLine::Boundary(k) => boundary_offset(model, wall, k as usize).unwrap_or(0.0),
    }
}

/// What temporary dimensions measure a wall from, as PilonDesigner's
/// reference planes: its faces, the faces of its load-bearing core (the
/// default: plaster and insulation never count), the middle of the core,
/// or its centreline.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum WallRef {
    Face,
    #[default]
    CoreFace,
    CoreCentre,
    Centre,
}

impl WallRef {
    pub const ALL: [WallRef; 4] = [
        WallRef::Face,
        WallRef::CoreFace,
        WallRef::CoreCentre,
        WallRef::Centre,
    ];

    pub fn label(self) -> &'static str {
        match self {
            WallRef::Face => "Wall face",
            WallRef::CoreFace => "Core face",
            WallRef::CoreCentre => "Core centre",
            WallRef::Centre => "Wall centre",
        }
    }
}

/// The lines `r` names across `wall`, as offsets from its centreline (left
/// of start → end positive): two for faces, one for a middle.
pub fn ref_offsets(model: &Model, wall: &Wall, r: WallRef) -> Vec<f64> {
    let t = wall.thickness / 2.0;
    match r {
        WallRef::Face => vec![t, -t],
        WallRef::CoreFace => {
            let (a, b) = core_span(model, wall);
            if (a - b).abs() < 1e-9 {
                vec![a]
            } else {
                vec![a.max(b), a.min(b)]
            }
        }
        WallRef::CoreCentre => {
            let (a, b) = core_span(model, wall);
            vec![(a + b) / 2.0]
        }
        WallRef::Centre => vec![0.0],
    }
}

/// The lines of `wall` a dimension point can be tied to, each with where
/// it lies across the wall from its centreline: the faces, the core's
/// faces, the lines between layers and the centreline, faces first.
pub fn dimension_lines(model: &Model, wall: &Wall) -> Vec<(LocationLine, f64)> {
    let mut lines: Vec<LocationLine> = vec![
        LocationLine::ExteriorFace,
        LocationLine::InteriorFace,
        LocationLine::CoreExterior,
        LocationLine::CoreInterior,
    ];
    // between layers: the last boundary is the interior face, listed already
    lines.extend(
        (1..u8::MAX)
            .take_while(|k| boundary_offset(model, wall, *k as usize + 1).is_some())
            .map(LocationLine::Boundary),
    );
    lines.push(LocationLine::Centre);
    lines
        .into_iter()
        .map(|l| (l, offset_of(model, wall, l)))
        .collect()
}

/// The line of `wall` that a point `s` across it (left of start → end
/// positive) lies on: the nearest within `near`.
pub fn line_at(model: &Model, wall: &Wall, s: f64, near: f64) -> Option<LocationLine> {
    dimension_lines(model, wall)
        .into_iter()
        .map(|(l, o)| (l, (o - s).abs()))
        .filter(|(_, d)| *d <= near + 1e-12)
        // the first of lines lying together (a face before its core face)
        .fold(
            None,
            |best: Option<(LocationLine, f64)>, (l, d)| match best {
                Some((_, b)) if b <= d + 1e-9 => best,
                _ => Some((l, d)),
            },
        )
        .map(|(l, _)| l)
}

/// Where a dimension point on `wall` (or on a door or window in it) lies
/// across it: on the line it was tied to; a point from an older file
/// without one is put on the line within 3 mm of it, else stays.
pub fn across_of(model: &Model, wall: &Wall, p: &crate::HostPoint) -> f64 {
    match p.across.or_else(|| line_at(model, wall, p.local.y, 0.003)) {
        Some(l) => offset_of(model, wall, l),
        None => p.local.y,
    }
}

/// Where the line between layer `k - 1` and layer `k` (from the exterior)
/// lies across `wall`, from its centreline; `None` past its layers or for
/// a wall without them.
pub fn boundary_offset(model: &Model, wall: &Wall, k: usize) -> Option<f64> {
    let a = wall.assembly.and_then(|a| match &model.get(a)?.kind {
        crate::ElementKind::Assembly(a) => Some(a),
        _ => None,
    })?;
    let bands = crate::assembly::wall_bands(a, wall);
    let t = wall.thickness / 2.0;
    let ext = if wall.flip { t } else { -t };
    match k {
        0 => Some(ext),
        k if k == bands.len() => Some(-ext),
        k if k < bands.len() => Some(if wall.flip { bands[k].s1 } else { bands[k].s0 }),
        _ => None,
    }
}

/// The lines between a layered wall's layers, exterior face first: each
/// with what it lies between ("Render / Insulation").
pub fn layer_boundaries(model: &Model, wall: &Wall) -> Vec<(LocationLine, String)> {
    let Some(a) = wall.assembly.and_then(|a| match &model.get(a)?.kind {
        crate::ElementKind::Assembly(a) => Some(a),
        _ => None,
    }) else {
        return vec![];
    };
    let name = |i: usize| {
        a.layers
            .get(i)
            .and_then(|l| l.material)
            .and_then(|m| model.get(m))
            .map_or_else(|| format!("layer {}", i + 1), |m| m.name.clone())
    };
    let n = a.layers.len();
    (0..=n)
        .map(|k| {
            let text = match k {
                0 => format!("Outside of {}", name(0)),
                k if k == n => format!("Inside of {}", name(n - 1)),
                k => format!("{} / {}", name(k - 1), name(k)),
            };
            (LocationLine::Boundary(k.min(255) as u8), text)
        })
        .collect()
}

/// What wall `wall`'s location line is, in words.
pub fn location_label(model: &Model, wall: &Wall) -> String {
    match wall.location {
        LocationLine::Boundary(_) => layer_boundaries(model, wall)
            .into_iter()
            .find(|(l, _)| *l == wall.location)
            .map_or("A layer boundary".into(), |(_, t)| t),
        l => l.label().into(),
    }
}

/// Where the wall starts and ends along its location line, as `u` from
/// its start (George 2026-12-12): at a corner, where its location line
/// meets the same line of the wall it is joined to, not at its own end
/// point. A wall whose end stops a hair short of the corner (the join runs
/// it on to the other wall's face) then measures what is built and what a
/// dimension between the faces reads. A free end or a T stays where it is.
pub fn corner_span(model: &Model, id: crate::ElementId, wall: &Wall) -> (f64, f64) {
    let len = wall.length();
    let d = wall.direction();
    if len < 1e-9 || wall.is_arc() {
        return (0.0, len);
    }
    let (a, _) = location_line(model, wall);
    let at = |end: bool| -> Option<f64> {
        let o = crate::joins::corner_partner(model, id, end)?;
        let ElementKind::Wall(ow) = &model.get(o)?.kind else {
            return None;
        };
        if ow.is_arc() || ow.length() < 1e-9 {
            return None;
        }
        let od = ow.direction();
        let cross = d.perp_dot(od);
        if cross.abs() < 1e-3 {
            return None;
        }
        // the partner's line of the same kind as this wall's location line
        let q = ow.start + od.perp() * offset_of(model, ow, wall.location);
        let u = (q - a).perp_dot(od) / cross;
        let own = if end { len } else { 0.0 };
        // only a corner close by: never further than the partner is thick
        ((u - own).abs() <= ow.thickness.max(wall.thickness)).then_some(u)
    };
    let u0 = at(false).unwrap_or(0.0);
    let u1 = at(true).unwrap_or(len);
    if u1 - u0 > 1e-6 {
        (u0, u1)
    } else {
        (0.0, len)
    }
}

/// The wall's location line, start to end.
pub fn location_line(model: &Model, wall: &Wall) -> (DVec2, DVec2) {
    let off = location_offset(model, wall);
    let (u, v) = end_ways(wall.start, wall.end, wall.bulge);
    (wall.start + u.perp() * off, wall.end + v.perp() * off)
}

/// The ways a line or an arc from `a` to `b` runs at its two ends. An arc
/// set off to its side by square steps there keeps its centre and how far
/// it turns.
fn end_ways(a: DVec2, b: DVec2, bulge: f64) -> (DVec2, DVec2) {
    let back = crate::drawpath::end_direction(b, a, -bulge);
    (-back, crate::drawpath::end_direction(a, b, bulge))
}

/// Put the wall's location line at `a` → `b`: its centreline moves to suit.
/// An arc keeps its bulge, so its centreline is the arc set off from it.
pub fn set_location_line(model: &Model, wall: &mut Wall, a: DVec2, b: DVec2) {
    let off = location_offset(model, wall);
    let (u, v) = end_ways(a, b, wall.bulge);
    wall.start = a - u.perp() * off;
    wall.end = b - v.perp() * off;
}

/// The absolute height of the wall's base.
pub fn base_z(model: &Model, wall: &Wall) -> f64 {
    model.level(wall.level).map_or(0.0, |l| l.elevation) + wall.base_offset
}

/// The height the wall's top constraint gives it, when it is tied to a
/// level that exists.
pub fn constrained_height(model: &Model, wall: &Wall) -> Option<f64> {
    let WallTop::UpToLevel { level, offset } = wall.top else {
        return None;
    };
    let top = model.level(level)?.elevation + offset;
    Some(top - base_z(model, wall))
}

/// The lowest a wall's top may come down to its base.
pub const MIN_HEIGHT: f64 = 0.05;

/// A wall replaced by an edit, with where its location line was before.
#[derive(Clone, Debug)]
pub struct Kept {
    id: ElementId,
    line: (DVec2, DVec2),
}

/// The walls whose location line `tx` must leave where it is: those it
/// makes thicker or thinner, gives another assembly or flips, without
/// moving their ends or choosing another line. Read before `tx` applies.
pub fn lines_kept(model: &Model, tx: &Transaction) -> Vec<Kept> {
    tx.ops
        .iter()
        .filter_map(|op| {
            let Op::Replace { before, after } = op else {
                return None;
            };
            let (ElementKind::Wall(b), ElementKind::Wall(a)) = (&before.kind, &after.kind) else {
                return None;
            };
            let same_place = a.start == b.start && a.end == b.end && a.location == b.location;
            let reshaped =
                a.thickness != b.thickness || a.flip != b.flip || a.assembly != b.assembly;
            (same_place && reshaped && !b.location.is_centre()).then(|| Kept {
                id: before.id,
                line: location_line(model, b),
            })
        })
        .collect()
}

/// The edits that keep the model's walls where they belong after an edit:
/// the location lines in `kept` back where they were, and walls tied to a
/// level as tall as the levels make them. `levels` says whether the edit
/// touched levels or walls at all (else only `kept` is looked at).
pub fn settle(model: &Model, kept: &[Kept], levels: bool) -> Transaction {
    let mut tx = Transaction::new("Settle walls");
    let mut changed: Vec<crate::Element> = vec![];
    for k in kept {
        let Some(e) = model.get(k.id) else { continue };
        let ElementKind::Wall(w) = &e.kind else {
            continue;
        };
        let now = location_line(model, w);
        if now.0.distance(k.line.0) < 1e-9 && now.1.distance(k.line.1) < 1e-9 {
            continue;
        }
        let mut after = e.clone();
        if let ElementKind::Wall(nw) = &mut after.kind {
            set_location_line(model, nw, k.line.0, k.line.1);
        }
        changed.push(after);
    }
    if levels {
        for e in model.iter() {
            let ElementKind::Wall(w) = &e.kind else {
                continue;
            };
            let WallTop::UpToLevel { level, .. } = w.top else {
                continue;
            };
            let current = changed.iter().position(|c| c.id == e.id);
            let mut after = current.map_or_else(|| e.clone(), |i| changed[i].clone());
            let ElementKind::Wall(nw) = &mut after.kind else {
                continue;
            };
            if model.level(level).is_none() {
                // its top level is gone: it keeps the height it had
                nw.top = WallTop::Unconnected;
            } else if let Some(h) = constrained_height(model, nw) {
                if h >= MIN_HEIGHT && (h - nw.height).abs() > 1e-9 {
                    nw.height = h;
                }
            }
            if after != *e {
                match current {
                    Some(i) => changed[i] = after,
                    None => changed.push(after),
                }
            }
        }
    }
    for after in changed {
        if let Some(before) = model.get(after.id) {
            if after.validate().is_ok() {
                tx = tx.replace(before.clone(), after);
            }
        }
    }
    tx
}

/// Does `tx` touch levels or walls, so wall heights may need settling?
pub fn touches_walls(tx: &Transaction) -> bool {
    tx.ops.iter().any(|op| {
        let e = match op {
            Op::Insert(e) | Op::Remove(e) => e,
            Op::Replace { after, .. } => after,
        };
        matches!(e.kind, ElementKind::Level(_) | ElementKind::Wall(_))
    })
}

// ------------------------------------------------------------ attached tops

/// One flat piece of the underside a wall's top is attached to: its
/// outline in plan and the plane `z = c + g · p` (absolute heights).
#[derive(Clone, Debug, PartialEq)]
pub struct TopFace {
    pub outline: Vec<DVec2>,
    pub g: DVec2,
    pub c: f64,
}

impl TopFace {
    pub fn z(&self, p: DVec2) -> f64 {
        self.c + self.g.dot(p)
    }

    fn contains(&self, p: DVec2) -> bool {
        let poly = &self.outline;
        let n = poly.len();
        let mut inside = false;
        for i in 0..n {
            let (a, b) = (poly[i], poly[(i + 1) % n]);
            if (a.y > p.y) != (b.y > p.y) {
                let x = a.x + (p.y - a.y) / (b.y - a.y) * (b.x - a.x);
                if p.x < x {
                    inside = !inside;
                }
            }
        }
        inside
    }
}

/// The undersides over a wall that its top follows.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TopProfile {
    pub faces: Vec<TopFace>,
    /// How its faces lean ([`crate::wallshape`]); none for a plumb wall.
    pub lean: Option<crate::wallshape::Lean>,
    /// The tops of the sloped slabs the wall's base stands on
    /// ([`crate::Wall::attach_base`]); none for most walls.
    pub base: Vec<TopFace>,
}

impl TopProfile {
    /// The height of the top at `p` in plan: the lowest underside over it,
    /// or `None` where nothing it is attached to is overhead.
    pub fn z_at(&self, p: DVec2) -> Option<f64> {
        self.faces
            .iter()
            .filter(|f| f.contains(p))
            .map(|f| f.z(p))
            .fold(None, |m: Option<f64>, z| Some(m.map_or(z, |m| m.min(z))))
    }

    /// The height of the base at `p` in plan: the highest slab top under
    /// it, or `None` where no slab the base stands on is.
    pub fn base_at(&self, p: DVec2) -> Option<f64> {
        self.base
            .iter()
            .filter(|f| f.contains(p))
            .map(|f| f.z(p))
            .fold(None, |m: Option<f64>, z| Some(m.map_or(z, |m| m.max(z))))
    }

    /// Where along `a` → `b` (0..1) it crosses the edge of a face: where
    /// the top (or the base) bends or steps.
    pub fn breaks(&self, a: DVec2, b: DVec2) -> Vec<f64> {
        let d = b - a;
        let mut out = vec![];
        for f in self.faces.iter().chain(&self.base) {
            let n = f.outline.len();
            for i in 0..n {
                let (p, q) = (f.outline[i], f.outline[(i + 1) % n]);
                let e = q - p;
                let den = d.perp_dot(e);
                if den.abs() < 1e-12 {
                    continue;
                }
                let t = (p - a).perp_dot(e) / den;
                let s = (p - a).perp_dot(d) / den;
                if t > 1e-6 && t < 1.0 - 1e-6 && (-1e-9..=1.0 + 1e-9).contains(&s) {
                    out.push(t);
                }
            }
        }
        out.sort_by(f64::total_cmp);
        out.dedup_by(|x, y| (*x - *y).abs() < 1e-6);
        out
    }
}

/// The undersides of the roofs and slabs `ids`, as flat pieces.
pub fn undersides(model: &Model, ids: &[ElementId]) -> Vec<TopFace> {
    let mut out = vec![];
    for id in ids {
        match model.get(*id).map(|e| &e.kind) {
            Some(ElementKind::Roof(r)) => {
                let base = r.base(model);
                out.extend(r.faces().into_iter().map(|f| TopFace {
                    outline: f.outline,
                    g: f.g,
                    c: base + f.c,
                }));
            }
            Some(ElementKind::Slab(s)) => {
                let elevation = model.level(s.level).map_or(0.0, |l| l.elevation);
                // a sloped slab's underside tilts with its top
                let (g, at) = s
                    .slope
                    .map_or((DVec2::ZERO, DVec2::ZERO), |sl| (sl.g, sl.at));
                out.push(TopFace {
                    outline: s.outline(),
                    g,
                    c: s.top(elevation) - s.vertical_thickness() - g.dot(at),
                });
            }
            // a ceiling stops at the walls' faces: it holds up the
            // partitions under its edges too, so it reaches over them
            Some(ElementKind::Ceiling(c)) => {
                if let Some(outline) = c.outline(model) {
                    out.push(TopFace {
                        outline: grown(&outline, CEILING_REACH),
                        g: DVec2::ZERO,
                        c: c.span(model).0,
                    });
                }
            }
            _ => {}
        }
    }
    out
}

/// How far past its outline a ceiling holds up the walls under it: over
/// half the thickest partition, whose face its edge stops at.
pub const CEILING_REACH: f64 = 0.15;

/// `poly` (counter-clockwise) with every edge pushed out by `d`, corners
/// mitred.
pub fn grown(poly: &[DVec2], d: f64) -> Vec<DVec2> {
    let n = poly.len();
    if n < 3 {
        return poly.to_vec();
    }
    let ccw = crate::polygon::signed_area2(poly) >= 0.0;
    let s = if ccw { d } else { -d };
    (0..n)
        .map(|i| {
            let (a, b, c) = (poly[(i + n - 1) % n], poly[i], poly[(i + 1) % n]);
            // outward normals of the edges either side (right of a ccw edge)
            let n1 = -(b - a).normalize_or_zero().perp();
            let n2 = -(c - b).normalize_or_zero().perp();
            let m = n1 + n2;
            let k = 1.0 + n1.dot(n2);
            if k < 1e-6 {
                b + n1 * s
            } else {
                b + m * (s / k)
            }
        })
        .collect()
}

/// What a wall's top follows, when it is attached to something that is
/// still there or has an outline of its own.
pub fn top_profile(model: &Model, wall: &Wall) -> Option<TopProfile> {
    if wall.attach_top.is_empty() && wall.shape.is_none() {
        return None;
    }
    let mut faces = undersides(model, &wall.attach_top);
    faces.extend(crate::wallshape::top_planes(model, wall));
    (!faces.is_empty()).then_some(TopProfile {
        faces,
        ..Default::default()
    })
}

/// The tops of the slabs (and roofs) `ids`, as tilted (or flat) pieces.
pub fn slab_tops(model: &Model, ids: &[ElementId]) -> Vec<TopFace> {
    ids.iter()
        .filter_map(|id| match model.get(*id).map(|e| &e.kind) {
            Some(ElementKind::Slab(s)) => {
                let elevation = model.level(s.level).map_or(0.0, |l| l.elevation);
                let (g, at) = s
                    .slope
                    .map_or((DVec2::ZERO, DVec2::ZERO), |sl| (sl.g, sl.at));
                Some(vec![TopFace {
                    outline: s.outline(),
                    g,
                    c: s.top(elevation) - g.dot(at),
                }])
            }
            // a dormer's cheek stands on the main roof's top
            Some(ElementKind::Roof(r)) => {
                let base = r.base(model);
                Some(
                    r.faces()
                        .into_iter()
                        .map(|f| TopFace {
                            c: base + f.c + r.thickness * (1.0 + f.g.length_squared()).sqrt(),
                            outline: f.outline,
                            g: f.g,
                        })
                        .collect(),
                )
            }
            _ => None,
        })
        .flatten()
        .collect()
}

/// What a wall's solid follows: its attached top ([`top_profile`]) and
/// the sloped slabs its base stands on, when it has either.
pub fn wall_profile(model: &Model, wall: &Wall) -> Option<TopProfile> {
    let mut base = if wall.attach_base.is_empty() {
        vec![]
    } else {
        slab_tops(model, &wall.attach_base)
    };
    base.extend(crate::wallshape::base_planes(model, wall));
    let mut p = top_profile(model, wall).unwrap_or_default();
    p.base = base;
    p.lean = crate::wallshape::lean(model, wall);
    (!p.faces.is_empty() || !p.base.is_empty() || p.lean.is_some()).then_some(p)
}

/// The sloped slabs a wall's base could stand on: those of its level
/// under some of its axis.
pub fn base_candidates(model: &Model, wall_id: ElementId) -> Vec<ElementId> {
    let Some(ElementKind::Wall(w)) = model.get(wall_id).map(|e| &e.kind) else {
        return vec![];
    };
    let samples: Vec<DVec2> = (0..=8)
        .map(|i| w.start.lerp(w.end, i as f64 / 8.0))
        .collect();
    model
        .iter()
        .filter(|e| match &e.kind {
            ElementKind::Slab(s) => {
                s.level == w.level
                    && s.slope.is_some()
                    && samples
                        .iter()
                        .any(|p| crate::polygon::contains(&s.outline(), *p))
            }
            _ => false,
        })
        .map(|e| e.id)
        .collect()
}

/// The roofs, slabs and ceilings a wall's top would attach to: the lowest ones
/// overhead (their underside above the wall's base) over some of it.
pub fn attach_candidates(model: &Model, wall_id: ElementId) -> Vec<ElementId> {
    let Some(ElementKind::Wall(w)) = model.get(wall_id).map(|e| &e.kind) else {
        return vec![];
    };
    let base = base_z(model, w);
    let samples: Vec<DVec2> = (0..=8)
        .map(|i| w.start.lerp(w.end, i as f64 / 8.0))
        .collect();
    let mut found: Vec<(ElementId, f64)> = vec![];
    for e in model.iter() {
        if !matches!(
            e.kind,
            ElementKind::Roof(_) | ElementKind::Slab(_) | ElementKind::Ceiling(_)
        ) {
            continue;
        }
        let faces = undersides(model, &[e.id]);
        let profile = TopProfile {
            faces,
            ..Default::default()
        };
        let low = samples
            .iter()
            .filter_map(|p| profile.z_at(*p))
            .filter(|z| *z > base + MIN_HEIGHT)
            .fold(None, |m: Option<f64>, z| Some(m.map_or(z, |m| m.min(z))));
        if let Some(z) = low {
            found.push((e.id, z));
        }
    }
    // the nearest overhead, and anything else about as near (a roof and the
    // slab it sits on)
    let Some(lowest) = found.iter().map(|f| f.1).reduce(f64::min) else {
        return vec![];
    };
    found
        .into_iter()
        .filter(|f| f.1 < lowest + 0.5)
        .map(|f| f.0)
        .collect()
}

// --------------------------------------------------------------- flipping

/// The wall turned round: its exterior on the other side. It flips about
/// its location line ([`settle`] keeps the line where it was), and its
/// doors and windows turn with it.
pub fn flip_wall(wall: &mut Wall) {
    wall.flip = !wall.flip;
}

/// A door hinged on its other jamb.
pub fn flip_hand(o: &mut Opening) {
    o.flip_hand = !o.flip_hand;
}

/// A door opening the other way through the wall; a window facing out of
/// the other face.
pub fn flip_facing(o: &mut Opening) {
    o.flip_facing = !o.flip_facing;
}

/// How close to a wall's end an opening's jamb has to be for that jamb to
/// stay put when the opening is widened.
pub const NEAR_END: f64 = 0.5;

/// An opening made `o.width` wide from `old_width`, moved so it grows about
/// its centre, or from the jamb nearest a wall end when that one is within
/// [`NEAR_END`] of it, and kept inside its wall.
pub fn widen_in_place(model: &Model, old_width: f64, o: &mut Opening) {
    let d = o.width - old_width;
    if d.abs() < 1e-9 {
        return;
    }
    let Some(ElementKind::Wall(w)) = model.get(o.host).map(|e| &e.kind) else {
        return;
    };
    let len = w.length();
    let (left, right) = (o.offset, len - (o.offset + old_width));
    if left <= right && left < NEAR_END {
        // the jamb by the start stays
    } else if right < left && right < NEAR_END {
        o.offset -= d;
    } else {
        o.offset -= d / 2.0;
    }
    o.offset = o.offset.clamp(0.0, (len - o.width).max(0.0));
    clamp_opening(model, o);
}

/// The stretch of `wall` (distances from its start) a door or window can
/// take: from its start to its end, less what a wall joined at either end
/// covers there, so an opening never runs into the corner (MU23: a window
/// by a mitred corner cut into it). A wall too short for that keeps its
/// whole length.
pub fn clear_span(model: &Model, wall_id: ElementId) -> (f64, f64) {
    let Some(ElementKind::Wall(w)) = model.get(wall_id).map(|e| &e.kind) else {
        return (0.0, 0.0);
    };
    let len = w.length();
    let along = w.direction();
    let (mut lo, mut hi) = (0.0_f64, len);
    for e in model.iter() {
        let ElementKind::Wall(v) = &e.kind else {
            continue;
        };
        if e.id == wall_id || v.level != w.level || v.curtain.is_some() || v.length() < 1e-6 {
            continue;
        }
        let dir = v.direction();
        let sin = along.perp_dot(dir).abs();
        if sin < 0.2 {
            // (nearly) in line: not a corner
            continue;
        }
        let cos = along.dot(dir).abs();
        // how far back from this wall's end `p` the other one's body
        // reaches, on this wall's inner face: from `p` back to where it
        // leaves the other wall's face on this wall's side. A wall drawn
        // to the other's axis has half its thickness to go; one drawn
        // only up to its face (KVL: a partition stopping at a 650 mm
        // wall) has none, so a door can slide right up to that face.
        let reach = |p: DVec2, inward: DVec2| {
            let mut n = dir.perp();
            if n.dot(inward) < 0.0 {
                n = -n;
            }
            let d = (p - v.start).dot(n);
            ((v.thickness / 2.0 - d) / sin + w.thickness / 2.0 * cos / sin).max(0.0)
        };
        let near = |p: DVec2| {
            // the other wall's end, or its body, at this wall's end point
            let ends = [v.start, v.end]
                .iter()
                .any(|q| q.distance(p) < v.thickness.max(w.thickness));
            let t = ((p - v.start).dot(dir)).clamp(0.0, v.length());
            let on = (v.start + dir * t).distance(p) < v.thickness / 2.0 + 0.02;
            ends || on
        };
        if near(w.start) {
            lo = lo.max(reach(w.start, along));
        }
        if near(w.end) {
            hi = hi.min(len - reach(w.end, -along));
        }
    }
    if hi - lo < 0.1 {
        (0.0, len)
    } else {
        (lo, hi)
    }
}

/// `o`'s offset kept so it lies within its wall's [`clear_span`] (or the
/// whole wall, if it is wider than that).
pub fn clamp_opening(model: &Model, o: &mut Opening) {
    let Some(ElementKind::Wall(w)) = model.get(o.host).map(|e| &e.kind) else {
        return;
    };
    let (lo, hi) = clear_span(model, o.host);
    // a sliding door's pocket lies in the wall too
    let r = o.structural();
    let (before, after) = (
        (o.offset - r.offset).max(0.0),
        (r.offset + r.width - o.offset - o.width).max(0.0),
    );
    if hi - lo >= before + o.width + after - 1e-9 {
        o.offset = o.offset.clamp(lo + before, hi - o.width - after);
    } else if hi - lo >= o.width - 1e-9 {
        o.offset = o.offset.clamp(lo, hi - o.width);
    } else {
        o.offset = o.offset.clamp(0.0, (w.length() - o.width).max(0.0));
    }
}

/// Another wall on the host's level that an opening runs into: where two
/// walls join, a door or window there cuts through the other wall too.
pub fn opening_crosses_join(model: &Model, id: ElementId, o: &Opening) -> Option<ElementId> {
    let Some(ElementKind::Wall(w)) = model.get(o.host).map(|e| &e.kind) else {
        return None;
    };
    let along = w.direction();
    let n = 24;
    let span: Vec<DVec2> = (0..=n)
        .map(|i| w.start + along * (o.offset + o.width * i as f64 / n as f64))
        .collect();
    let dist = |p: DVec2, a: DVec2, b: DVec2| {
        let ab = b - a;
        let t = ((p - a).dot(ab) / ab.length_squared().max(1e-12)).clamp(0.0, 1.0);
        p.distance(a + ab * t)
    };
    model.iter().find_map(|e| match &e.kind {
        ElementKind::Wall(v)
            if e.id != o.host && e.id != id && v.level == w.level && v.curtain.is_none() =>
        {
            let (a, b) = (v.start, v.end);
            // a wall running through the opening, or one ending at the
            // host's face (a T or an L join) within the opening's width
            let through = span
                .iter()
                .any(|p| dist(*p, a, b) < v.thickness / 2.0 - 1e-3);
            let ends_here = [a, b].into_iter().any(|end| {
                let d = end - w.start;
                let at = d.dot(along);
                let across = d.dot(along.perp()).abs();
                across <= w.thickness / 2.0 + 0.02
                    && at > o.offset - v.thickness / 2.0 + 1e-3
                    && at < o.offset + o.width + v.thickness / 2.0 - 1e-3
            });
            (through || ends_here).then_some(e.id)
        }
        _ => None,
    })
}

/// Split wall `id` in two at the point of it nearest `at`: it keeps the
/// part from its start, a new wall the rest; the doors and windows past
/// the split move to the new one. Refused at an end, or through an
/// opening.
pub fn split_wall(model: &Model, id: ElementId, at: DVec2) -> Result<Transaction, String> {
    let e = model.get(id).ok_or("that wall is gone")?;
    let ElementKind::Wall(w) = &e.kind else {
        return Err("only a wall splits".into());
    };
    let len = w.length();
    let u = w.direction();
    let along = (at - w.start).dot(u);
    if along < 0.05 || along > len - 0.05 {
        return Err("too close to an end of the wall to split it there".into());
    }
    let p = w.start + u * along;
    let mut first = e.clone();
    let mut second = e.clone();
    second.id = ElementId::new();
    second.source = None;
    second.name = format!("{} (2)", e.name);
    if let ElementKind::Wall(a) = &mut first.kind {
        a.end = p;
        a.disallow_join[1] = false;
    }
    if let ElementKind::Wall(b) = &mut second.kind {
        b.start = p;
        b.disallow_join[0] = false;
    }
    let mut tx = Transaction::new(format!("Split {}", e.name)).insert(second.clone());
    for o in model.iter() {
        let ElementKind::Opening(op) = &o.kind else {
            continue;
        };
        if op.host != id {
            continue;
        }
        if op.offset < along && op.offset + op.width > along {
            return Err(format!(
                "{} is in the way: split the wall beside it",
                o.name
            ));
        }
        if op.offset >= along {
            let mut moved = o.clone();
            if let ElementKind::Opening(m) = &mut moved.kind {
                m.host = second.id;
                m.offset -= along;
            }
            tx = tx.replace(o.clone(), moved);
        }
    }
    Ok(tx.replace(e.clone(), first))
}

/// Doors and windows are set from their storey's floor, not from their
/// wall's base (George 2026-11-20): when `tx` sinks or raises a wall's
/// base, its openings' sills (kept from the base) change the other way,
/// so they stay where they were.
pub fn keep_openings(model: &Model, tx: &crate::Transaction) -> crate::Transaction {
    let mut out = crate::Transaction::new("Keep doors and windows");
    let mut moved: Vec<(ElementId, f64)> = vec![];
    let mut touched: Vec<ElementId> = vec![];
    for op in &tx.ops {
        if let crate::Op::Replace { before, after } = op {
            touched.push(after.id);
            if let (ElementKind::Wall(a), ElementKind::Wall(b)) = (&before.kind, &after.kind) {
                let d = b.base_offset - a.base_offset;
                if d.abs() > 1e-9 && a.level == b.level {
                    moved.push((after.id, d));
                }
            }
        }
    }
    if moved.is_empty() {
        return out;
    }
    for e in model.iter() {
        let ElementKind::Opening(o) = &e.kind else {
            continue;
        };
        if touched.contains(&e.id) {
            continue;
        }
        let Some((_, d)) = moved.iter().find(|(w, _)| *w == o.host) else {
            continue;
        };
        let mut now = e.clone();
        if let ElementKind::Opening(o) = &mut now.kind {
            o.sill -= d;
        }
        out = out.replace(e.clone(), now);
    }
    out
}

/// Where a wall meets another straight wall of its level, and at what
/// angle (George 2026-12-02: to see at once whether two walls are square).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WallAngle {
    /// The other wall.
    pub other: ElementId,
    /// Where the two centrelines cross.
    pub at: DVec2,
    /// Unit directions away from `at`: along this wall and along the other.
    pub mine: DVec2,
    pub theirs: DVec2,
    /// The angle between `mine` and `theirs`, in degrees (0–180).
    pub degrees: f64,
}

/// The angles at which the straight walls of `wall`'s level meet `wall`
/// (straight, `id` left out): at a corner where both end, the angle
/// between them; at a T, where one runs on past the other, the one not
/// over 90°. Walls that cross, run parallel or don't reach are left out.
/// A wall meets another when the centrelines cross within the thicker
/// one's thickness of the ends, as [`crate::joins`] joins them.
pub fn corner_angles(model: &Model, id: Option<ElementId>, wall: &Wall) -> Vec<WallAngle> {
    let mut out = vec![];
    if wall.is_arc() {
        return out;
    }
    let len = wall.start.distance(wall.end);
    if len < 1e-6 {
        return out;
    }
    let d = wall.direction();
    for e in model.iter() {
        let ElementKind::Wall(o) = &e.kind else {
            continue;
        };
        if Some(e.id) == id || o.level != wall.level || o.is_arc() {
            continue;
        }
        let olen = o.start.distance(o.end);
        if olen < 1e-6 {
            continue;
        }
        let od = o.direction();
        let cross = d.perp_dot(od);
        // parallel within ~0,05°: no corner
        if cross.abs() < 1e-3 {
            continue;
        }
        // where the centrelines cross, along each from its start
        let t = (o.start - wall.start).perp_dot(od) / cross;
        let s = (o.start - wall.start).perp_dot(d) / cross;
        let reach = wall.thickness.max(o.thickness);
        if t < -reach || t > len + reach || s < -reach || s > olen + reach {
            continue;
        }
        let at = wall.start + d * t;
        // the ways each wall runs from the crossing: one at an end, two
        // where it runs on through
        let ways = |t: f64, len: f64, d: DVec2| -> Vec<DVec2> {
            let (near_start, near_end) = (t <= reach, t >= len - reach);
            match (near_start, near_end) {
                (true, true) if t <= len / 2.0 => vec![d],
                (true, true) => vec![-d],
                (true, false) => vec![d],
                (false, true) => vec![-d],
                (false, false) => vec![d, -d],
            }
        };
        let (mine, theirs) = (ways(t, len, d), ways(s, olen, od));
        if mine.len() == 2 && theirs.len() == 2 {
            continue; // they cross
        }
        let best = mine
            .iter()
            .flat_map(|m| theirs.iter().map(move |o| (*m, *o)))
            .map(|(m, o)| (m, o, m.dot(o).clamp(-1.0, 1.0).acos().to_degrees()))
            .min_by(|a, b| a.2.total_cmp(&b.2));
        if let Some((m, o, deg)) = best {
            out.push(WallAngle {
                other: e.id,
                at,
                mine: m,
                theirs: o,
                degrees: deg,
            });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Document, Element, Level};

    #[test]
    fn corner_angles_read_corners_and_tees() {
        let mut doc = Document::new();
        let l0 = Element::new(
            "L0",
            ElementKind::Level(Level {
                elevation: 0.0,
                height: 3.0,
            }),
        );
        let level = l0.id;
        let mk = |a: DVec2, b: DVec2| Wall::new(level, a, b, 0.3, 3.0);
        let me = mk(DVec2::ZERO, DVec2::new(5.0, 0.0));
        // a corner at the start, half a degree off square
        let tilt = 0.5f64.to_radians();
        let up = DVec2::new(-tilt.sin(), tilt.cos()) * 4.0;
        let corner = Element::new("A", ElementKind::Wall(mk(DVec2::ZERO, up)));
        // a T into the middle, square, its end on the wall's face
        let tee = Element::new(
            "B",
            ElementKind::Wall(mk(DVec2::new(2.0, 0.15), DVec2::new(2.0, 3.0))),
        );
        // one far off, and one crossing it
        let far = Element::new(
            "C",
            ElementKind::Wall(mk(DVec2::new(20.0, 0.0), DVec2::new(20.0, 3.0))),
        );
        let through = Element::new(
            "D",
            ElementKind::Wall(mk(DVec2::new(4.0, -2.0), DVec2::new(4.0, 2.0))),
        );
        let (ca, tb) = (corner.id, tee.id);
        doc.commit(
            Transaction::new("setup")
                .insert(l0)
                .insert(corner)
                .insert(tee)
                .insert(far)
                .insert(through),
        )
        .unwrap();
        let mut got = corner_angles(doc.model(), None, &me);
        got.sort_by(|a, b| a.at.x.total_cmp(&b.at.x));
        assert_eq!(got.len(), 2, "{got:?}");
        assert_eq!(got[0].other, ca);
        assert!((got[0].degrees - 90.5).abs() < 1e-6, "{}", got[0].degrees);
        assert_eq!(got[1].other, tb);
        assert!((got[1].degrees - 90.0).abs() < 1e-6);
        assert!(got[1].at.distance(DVec2::new(2.0, 0.0)) < 1e-9);
    }

    fn setup() -> (Document, ElementId, ElementId, ElementId) {
        let mut doc = Document::new();
        let l0 = Element::new(
            "L0",
            ElementKind::Level(Level {
                elevation: 0.0,
                height: 3.0,
            }),
        );
        let l1 = Element::new(
            "L1",
            ElementKind::Level(Level {
                elevation: 3.0,
                height: 3.0,
            }),
        );
        let (a, b) = (l0.id, l1.id);
        let mut w = Wall::new(a, DVec2::ZERO, DVec2::new(5.0, 0.0), 0.2, 2.5);
        w.top = WallTop::UpToLevel {
            level: b,
            offset: -0.2,
        };
        let we = Element::new("W", ElementKind::Wall(w));
        let wid = we.id;
        doc.commit(Transaction::new("setup").insert(l0).insert(l1).insert(we))
            .unwrap();
        (doc, a, b, wid)
    }

    fn wall(doc: &Document, id: ElementId) -> Wall {
        match &doc.model().get(id).unwrap().kind {
            ElementKind::Wall(w) => w.clone(),
            _ => unreachable!(),
        }
    }

    #[test]
    fn a_wall_tied_to_a_level_follows_it() {
        let (mut doc, ground, first, wid) = setup();
        // inserting it already settled its height: up to 3.0 - 0.2
        assert!((wall(&doc, wid).height - 2.8).abs() < 1e-9);
        doc.commit(crate::levels::set(doc.model(), first, 3.5, 3.0))
            .unwrap();
        assert!((wall(&doc, wid).height - 3.3).abs() < 1e-9);
        // the base level moving up shortens it from below
        doc.commit(crate::levels::set(doc.model(), ground, 0.5, 3.0))
            .unwrap();
        assert!((wall(&doc, wid).height - 2.8).abs() < 1e-9);
        // and one undo puts each step back
        doc.undo();
        assert!((wall(&doc, wid).height - 3.3).abs() < 1e-9);
        // a base offset raises the base; the top stays at the level
        doc.edit(wid, "base", |e| {
            if let ElementKind::Wall(w) = &mut e.kind {
                w.base_offset = 0.3;
            }
        })
        .unwrap();
        assert!((wall(&doc, wid).height - 3.0).abs() < 1e-9);
        // its top level deleted (what is on it moved down): it keeps its height
        doc.commit(crate::levels::delete(
            doc.model(),
            first,
            crate::levels::OnDelete::MoveTo(ground),
        ))
        .unwrap();
        let w = wall(&doc, wid);
        assert_eq!(w.top, WallTop::Unconnected);
        assert!((w.height - 3.0).abs() < 1e-9);
    }

    #[test]
    fn a_thicker_wall_keeps_its_location_line() {
        let (mut doc, _, _, wid) = setup();
        doc.edit(wid, "loc", |e| {
            if let ElementKind::Wall(w) = &mut e.kind {
                w.location = LocationLine::ExteriorFace;
            }
        })
        .unwrap();
        // choosing the line moves nothing
        assert_eq!(wall(&doc, wid).start, DVec2::ZERO);
        let line = location_line(doc.model(), &wall(&doc, wid));
        assert!(line.0.distance(DVec2::new(0.0, -0.1)) < 1e-9);
        doc.edit(wid, "thick", |e| {
            if let ElementKind::Wall(w) = &mut e.kind {
                w.thickness = 0.5;
            }
        })
        .unwrap();
        let w = wall(&doc, wid);
        assert!((location_line(doc.model(), &w).0 - line.0).length() < 1e-9);
        // the wall grew inwards, to its left
        assert!(
            w.start.distance(DVec2::new(0.0, 0.15)) < 1e-9,
            "{:?}",
            w.start
        );
        // flipped, it turns about the exterior face: the body is now right of it
        doc.edit(wid, "flip", |e| {
            if let ElementKind::Wall(w) = &mut e.kind {
                flip_wall(w);
            }
        })
        .unwrap();
        let w = wall(&doc, wid);
        assert!((location_line(doc.model(), &w).0 - line.0).length() < 1e-9);
        assert!(
            w.start.distance(DVec2::new(0.0, -0.35)) < 1e-9,
            "{:?}",
            w.start
        );
        // undoing the flip puts the centreline back too
        doc.undo();
        assert!(wall(&doc, wid).start.distance(DVec2::new(0.0, 0.15)) < 1e-9);
    }

    #[test]
    fn walls_from_older_files_are_unconnected_centre_walls() {
        let level = serde_json::to_string(&ElementId::new()).unwrap();
        let old = format!(
            r#"{{"level":{level},"start":[0.0,0.0],"end":[4.0,0.0],"thickness":0.2,"height":3.0,"base_offset":0.0,"material":null}}"#
        );
        let w: Wall = serde_json::from_str(&old).unwrap();
        assert_eq!(w.location, LocationLine::Centre);
        assert_eq!(w.top, WallTop::Unconnected);
        assert_eq!(w.disallow_join, [false; 2]);
        assert!(w.attach_top.is_empty());
        assert_eq!(w.height, 3.0);
        // the defaults write nothing; set, they round-trip
        let text = serde_json::to_string(&w).unwrap();
        for k in ["location", "top", "disallow_join", "attach_top"] {
            assert!(!text.contains(k), "{text}");
        }
        let mut w = w;
        w.location = LocationLine::CoreInterior;
        w.top = WallTop::UpToLevel {
            level: ElementId::new(),
            offset: 0.25,
        };
        w.disallow_join = [false, true];
        w.attach_top = vec![ElementId::new()];
        let text = serde_json::to_string(&w).unwrap();
        assert_eq!(serde_json::from_str::<Wall>(&text).unwrap(), w);
    }

    #[test]
    fn openings_from_older_files_are_not_flipped() {
        let host = serde_json::to_string(&ElementId::new()).unwrap();
        let old = format!(
            r#"{{"host":{host},"kind":"Door","offset":1.0,"sill":0.0,"width":0.9,"height":2.1}}"#
        );
        let o: Opening = serde_json::from_str(&old).unwrap();
        assert!(!o.flip_hand && !o.flip_facing);
        assert!(!serde_json::to_string(&o).unwrap().contains("flip"));
        // a door opens into the interior: the left of an unflipped wall
        let w = Wall::new(ElementId::new(), DVec2::ZERO, DVec2::X, 0.2, 3.0);
        assert!(o.faces_left(&w));
        let mut o = o;
        flip_facing(&mut o);
        assert!(!o.faces_left(&w));
        let mut fw = w.clone();
        flip_wall(&mut fw);
        assert!(o.faces_left(&fw), "a flipped wall turns its doors round");
    }

    #[test]
    fn a_top_attached_to_a_gable_follows_its_slopes() {
        let (doc, ground, _, wid) = setup();
        let mut m = doc.model().clone();
        let r = crate::Roof::new(
            ground,
            vec![
                DVec2::new(-1.0, -1.0),
                DVec2::new(6.0, -1.0),
                DVec2::new(6.0, 1.0),
                DVec2::new(-1.0, 1.0),
            ],
            crate::RoofShape::Hip,
        );
        let re = Element::new("Roof", ElementKind::Roof(r));
        let rid = re.id;
        let mut d = Document::from_model(m.clone());
        d.commit(Transaction::new("roof").insert(re)).unwrap();
        m = d.model().clone();
        // on a level at 0 its base is at 0: lift it over the wall
        let mut d = Document::from_model(m);
        d.edit(rid, "lift", |e| {
            if let ElementKind::Roof(r) = &mut e.kind {
                r.base_offset = 2.0;
            }
        })
        .unwrap();
        assert_eq!(attach_candidates(d.model(), wid), vec![rid]);
        let mut w = wall(&d, wid);
        w.attach_top = vec![rid];
        let p = top_profile(d.model(), &w).unwrap();
        // the wall runs along the ridge's line (y = 0), 1 m in from each eave
        let slope = 30f64.to_radians().tan();
        let mid = p.z_at(DVec2::new(2.5, 0.0)).unwrap();
        assert!((mid - (2.0 + slope)).abs() < 1e-9, "{mid}");
        // near the hipped end the roof comes down
        let end = p.z_at(DVec2::new(5.5, 0.0)).unwrap();
        assert!(end < mid - 0.1);
        assert!(p.z_at(DVec2::new(20.0, 0.0)).is_none());
        // off the ridge line, a line along the roof crosses its hips
        assert_eq!(
            p.breaks(DVec2::new(-2.0, 0.3), DVec2::new(8.0, 0.3)).len(),
            4
        );
    }

    #[test]
    fn a_wall_splits_in_two_and_its_openings_go_with_their_half() {
        let m = crate::sample::sample_house();
        let (host, door) = m
            .iter()
            .find_map(|e| match &e.kind {
                ElementKind::Opening(o) => Some((o.host, e.id)),
                _ => None,
            })
            .unwrap();
        let ElementKind::Wall(w) = &m.get(host).unwrap().kind else {
            panic!()
        };
        let ElementKind::Opening(o) = &m.get(door).unwrap().kind else {
            panic!()
        };
        let len = w.length();
        // through the opening: refused
        let mid = w.start + w.direction() * (o.offset + o.width / 2.0);
        assert!(split_wall(&m, host, mid).is_err());
        assert!(split_wall(&m, host, w.start).is_err());
        // before the opening: it moves to the second wall
        let cut = o.offset / 2.0;
        assert!(cut > 0.05, "the sample door is clear of the wall start");
        let mut m2 = m.clone();
        split_wall(&m, host, w.start + w.direction() * cut)
            .unwrap()
            .apply(&mut m2)
            .unwrap();
        let ElementKind::Wall(a) = &m2.get(host).unwrap().kind else {
            panic!()
        };
        assert!((a.length() - cut).abs() < 1e-9);
        let ElementKind::Opening(moved) = &m2.get(door).unwrap().kind else {
            panic!()
        };
        assert_ne!(moved.host, host);
        assert!((moved.offset - (o.offset - cut)).abs() < 1e-9);
        let ElementKind::Wall(b) = &m2.get(moved.host).unwrap().kind else {
            panic!()
        };
        assert!((a.length() + b.length() - len).abs() < 1e-9);
    }
}

#[cfg(test)]
mod widen_tests {
    use super::*;
    use crate::{Element, Level, OpeningKind};

    fn wall_and_door(offset: f64) -> (Model, ElementId, Opening) {
        let mut m = Model::default();
        let l = Element::new(
            "L0",
            ElementKind::Level(Level {
                elevation: 0.0,
                height: 3.0,
            }),
        );
        let a = Element::new(
            "A",
            ElementKind::Wall(Wall::new(l.id, DVec2::ZERO, DVec2::new(6.0, 0.0), 0.2, 2.7)),
        );
        // a wall meeting A at a T, at x = 4
        let b = Element::new(
            "B",
            ElementKind::Wall(Wall::new(
                l.id,
                DVec2::new(4.0, 0.0),
                DVec2::new(4.0, 3.0),
                0.2,
                2.7,
            )),
        );
        let host = a.id;
        Transaction::new("setup")
            .insert(l)
            .insert(a)
            .insert(b)
            .apply(&mut m)
            .unwrap();
        let o = Opening {
            niche_depth: None,
            head: None,
            garage: None,
            host,
            kind: OpeningKind::Door,
            offset,
            sill: 0.0,
            width: 0.9,
            height: 2.1,
            material: None,
            frame: Default::default(),
            flip_hand: false,
            flip_facing: false,
            no_outer_sill: false,
            no_inner_sill: false,
            threshold: false,
            threshold_material: None,
            penetration: None,
            setback: None,
            reveal: None,
            division: None,
            door: None,
            texts: None,
            performance: None,
        };
        (m, host, o)
    }

    #[test]
    fn joined_wall_ends_go_exactly_onto_the_walls_they_join() {
        // George 2026-12-12: an end a few millimetres off the wall it
        // joins (the join hid it); the door in the wall stays where it was
        let (m, host, o) = wall_and_door(1.0);
        let mut doc = crate::Document::from_model(m);
        let ids: Vec<(ElementId, Wall)> = doc
            .model()
            .iter()
            .filter_map(|e| match &e.kind {
                ElementKind::Wall(w) => Some((e.id, w.clone())),
                _ => None,
            })
            .collect();
        let b = ids.iter().find(|x| x.0 != host).unwrap().0;
        let level = ids[0].1.level;
        let door = Element::new("D", ElementKind::Opening(o));
        let door_id = door.id;
        doc.commit(crate::Transaction::new("door").insert(door))
            .unwrap();
        let world = |doc: &crate::Document| {
            let Some(ElementKind::Opening(o)) = doc.model().get(door_id).map(|e| &e.kind) else {
                panic!()
            };
            let Some(ElementKind::Wall(w)) = doc.model().get(o.host).map(|e| &e.kind) else {
                panic!()
            };
            w.start + w.direction() * o.offset
        };
        let before = world(&doc);
        // A starts 3 mm short of the corner with C; B stops 4 mm short of
        // A's face
        let a0 = doc.model().get(host).unwrap().clone();
        let mut a1 = a0.clone();
        if let ElementKind::Wall(w) = &mut a1.kind {
            w.start = DVec2::new(0.003, 0.0);
        }
        let b0 = doc.model().get(b).unwrap().clone();
        let mut b1 = b0.clone();
        if let ElementKind::Wall(w) = &mut b1.kind {
            w.start = DVec2::new(4.0, 0.104);
        }
        let c = Element::new(
            "C",
            ElementKind::Wall(Wall::new(
                level,
                DVec2::new(0.0, 3.0),
                DVec2::ZERO,
                0.2,
                2.7,
            )),
        );
        doc.commit(
            crate::Transaction::new("off")
                .replace(a0, a1)
                .replace(b0, b1)
                .insert(c),
        )
        .unwrap();
        let wall = |id| match &doc.model().get(id).unwrap().kind {
            ElementKind::Wall(w) => w.clone(),
            _ => panic!(),
        };
        assert!(
            wall(host).start.distance(DVec2::ZERO) < 1e-9,
            "{}",
            wall(host).start
        );
        assert!(
            wall(b).start.distance(DVec2::new(4.0, 0.1)) < 1e-9,
            "{}",
            wall(b).start
        );
        // (the edit itself moved it 3 mm with A's start; the fix keeps that)
        assert!(world(&doc).distance(before + DVec2::new(0.003, 0.0)) < 1e-9);
        // nothing left to do
        assert!(crate::joins::ends_onto_joins(doc.model(), None)
            .ops
            .is_empty());
    }

    #[test]
    fn a_door_widens_about_its_centre_or_from_the_jamb_by_a_corner() {
        let (m, _, mut o) = wall_and_door(1.5);
        o.width = 1.2;
        widen_in_place(&m, 0.9, &mut o);
        assert!((o.offset - 1.35).abs() < 1e-9);
        // by the wall's start its jamb there stays
        let (m, _, mut o) = wall_and_door(0.2);
        o.width = 1.2;
        widen_in_place(&m, 0.9, &mut o);
        assert!((o.offset - 0.2).abs() < 1e-9);
        // by its end the other jamb stays
        let (m, _, mut o) = wall_and_door(4.9);
        o.width = 1.2;
        widen_in_place(&m, 0.9, &mut o);
        assert!((o.offset + o.width - 5.8).abs() < 1e-9);
    }

    #[test]
    fn an_opening_by_a_corner_stays_clear_of_the_wall_joined_there() {
        // MU23: a window by a mitred corner ran into the corner
        let (mut m, host, mut o) = wall_and_door(5.5);
        let l = match &m.get(host).unwrap().kind {
            ElementKind::Wall(w) => w.level,
            _ => unreachable!(),
        };
        let c = Element::new(
            "C",
            ElementKind::Wall(Wall::new(
                l,
                DVec2::new(6.0, 0.0),
                DVec2::new(6.0, 3.0),
                0.2,
                2.7,
            )),
        );
        Transaction::new("corner").insert(c).apply(&mut m).unwrap();
        let (lo, hi) = clear_span(&m, host);
        assert!(lo.abs() < 1e-9 && (hi - 5.9).abs() < 1e-9, "{lo} {hi}");
        o.width = 1.2;
        clamp_opening(&m, &mut o);
        assert!((o.offset + o.width - 5.9).abs() < 1e-9, "{}", o.offset);
    }

    #[test]
    fn a_door_slides_up_to_the_face_of_a_thick_wall_the_host_stops_at() {
        // KVL Radiológia: a 150 mm partition drawn up to the face of a
        // 650 mm wall (not to its axis); its door would not slide the
        // last 325 mm to that face
        let (mut m, host, mut o) = wall_and_door(4.5);
        let l = match &m.get(host).unwrap().kind {
            ElementKind::Wall(w) => w.level,
            _ => unreachable!(),
        };
        let thick = |x: f64| {
            Element::new(
                "T",
                ElementKind::Wall(Wall::new(
                    l,
                    DVec2::new(x, -3.0),
                    DVec2::new(x, 3.0),
                    0.65,
                    2.7,
                )),
            )
        };
        Transaction::new("thick")
            .insert(thick(6.325))
            .insert(thick(-0.325))
            .apply(&mut m)
            .unwrap();
        let (lo, hi) = clear_span(&m, host);
        assert!(lo.abs() < 1e-9 && (hi - 6.0).abs() < 1e-9, "{lo} {hi}");
        o.width = 0.7;
        o.offset = 9.0;
        clamp_opening(&m, &mut o);
        assert!((o.offset + o.width - 6.0).abs() < 1e-9, "{}", o.offset);
    }

    #[test]
    fn a_door_widened_into_a_join_is_found() {
        let (m, _, mut o) = wall_and_door(2.9);
        assert!(opening_crosses_join(&m, ElementId::new(), &o).is_none());
        o.width = 1.5;
        widen_in_place(&m, 0.9, &mut o);
        assert!(opening_crosses_join(&m, ElementId::new(), &o).is_some());
        // a wall that stops at the host's face counts too
        let (mut m, _, o) = wall_and_door(3.5);
        let b = m.iter().find(|e| e.name == "B").unwrap().clone();
        let mut b2 = b.clone();
        if let ElementKind::Wall(w) = &mut b2.kind {
            w.start = DVec2::new(4.0, 0.1);
        }
        Transaction::new("T at the face")
            .replace(b, b2)
            .apply(&mut m)
            .unwrap();
        assert!(opening_crosses_join(&m, ElementId::new(), &o).is_some());
        let (m, _, o) = wall_and_door(1.0);
        assert!(opening_crosses_join(&m, ElementId::new(), &o).is_none());
    }
}

#[cfg(test)]
mod sill_tests {
    use crate::*;

    /// George 2026-11-20: a window set 900 above the storey's floor stays
    /// 900 above it when its wall's base is sunk 190 lower.
    #[test]
    fn a_window_stays_over_the_floor_when_its_wall_is_sunk() {
        let mut doc = Document::from_model(sample::sample_house());
        let win = doc
            .model()
            .iter()
            .find(|e| matches!(&e.kind, ElementKind::Opening(o) if o.kind == OpeningKind::Window))
            .unwrap()
            .id;
        let sill = |doc: &Document| match &doc.model().get(win).unwrap().kind {
            ElementKind::Opening(o) => (o.sill_from_floor(doc.model()), o.host),
            _ => unreachable!(),
        };
        let (_, wall) = sill(&doc);
        let m = doc.model().clone();
        doc.edit(win, "sill", |e| {
            if let ElementKind::Opening(o) = &mut e.kind {
                o.set_sill_from_floor(&m, 0.9);
            }
        })
        .unwrap();
        assert!((sill(&doc).0 - 0.9).abs() < 1e-9);
        doc.edit(wall, "sink", |e| {
            if let ElementKind::Wall(w) = &mut e.kind {
                w.base_offset -= 0.19;
                w.height += 0.19;
            }
        })
        .unwrap();
        assert!((sill(&doc).0 - 0.9).abs() < 1e-9, "{}", sill(&doc).0);
        // one undo puts both back
        doc.undo();
        assert!((sill(&doc).0 - 0.9).abs() < 1e-9);
    }
}
