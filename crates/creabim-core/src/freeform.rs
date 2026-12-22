//! Turning a wall, slab, roof, stair, column or beam into a free form
//! (George 2026-12-21: "poistka pre všetko, na čo odpútanie nestačí").
//!
//! The element stays what it was: its name, type, build-up, material,
//! level and IFC class, its doors and windows, its category and its place
//! in schedules and calculations. Only its body is its own from then on,
//! a mesh edited by points, edges and faces, which every drawing, the 3D
//! view and the exports show instead of the shape its sizes give.
//!
//! The body stands on the element's level and keeps its height when the
//! storey's height changes, unless its top is tied to a level over it
//! ([`FreeBody::top`]).
//!
//! Calculations take its area and volume from the body. What the body
//! can't tell (the U and the weight of a build-up of uneven thickness, an
//! irregular section) is [`missing`] until it is typed in [`CalcData`]:
//! the calculation then goes on with the original element's value and says
//! so, never leaving the element out in silence.

use crate::takeoff::Quantity;
use crate::transform::Xform;
use crate::{EditMesh, Element, ElementId, ElementKind, FreeMesh, Model, Op, Transaction, WallTop};
use glam::{DVec2, DVec3};
use serde::{Deserialize, Serialize};

/// The own shape of an element turned into a free form.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FreeBody {
    /// Its body, relative to the element's level. Doors, windows and
    /// holes are not in it: they are cut out of it as it is drawn.
    pub body: FreeMesh,
    /// The body's sizes as it was made: what was edited since is the
    /// difference.
    pub start: Measure,
    /// The element's take-off as it was made, its openings not taken off.
    pub gross: Gross,
    #[serde(default, skip_serializing_if = "CalcData::is_empty")]
    pub data: CalcData,
    /// Its top follows this level; none keeps its own height.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub top: Option<TopTie>,
}

/// A top that follows a level: the level and how high over the element's
/// own level it stood as the body last followed it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct TopTie {
    pub level: ElementId,
    pub rise: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Gross {
    pub area: f64,
    pub volume: f64,
    pub length: f64,
}

/// Calculation data typed by hand, over what the body gives.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct CalcData {
    /// Its face, openings taken off, m².
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub area: Option<f64>,
    /// m.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thickness: Option<f64>,
    /// W/(m²K), surface resistances included.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub u: Option<f64>,
    /// Self-weight per m² of its face, kN/m².
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub weight: Option<f64>,
    /// A column's or beam's section to calculate with, width and depth, m.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub section: Option<[f64; 2]>,
}

impl CalcData {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

/// What a body measures.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Measure {
    /// A wall: its face seen square to it. A slab, roof or stair: what
    /// faces up, along the slope.
    pub area: f64,
    pub volume: f64,
    /// A column's height, a beam's length.
    pub length: f64,
    /// Its area seen from above.
    pub plan: f64,
    pub height: f64,
}

/// A datum of [`CalcData`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Datum {
    Thickness,
    U,
    Weight,
    Section,
}

impl Datum {
    pub fn label(self) -> &'static str {
        match self {
            Datum::Thickness => "Thickness",
            Datum::U => "U",
            Datum::Weight => "Self-weight",
            Datum::Section => "Cross-section",
        }
    }
}

/// Sizes this much apart (1 %) are different ones.
const APART: f64 = 0.01;

fn differs(a: f64, b: f64) -> bool {
    (a - b).abs() > APART * b.abs().max(1e-3)
}

/// Why `e` can't be turned into a free form, or nothing when it can.
pub fn refusal(model: &Model, e: &Element) -> Option<&'static str> {
    if e.free.is_some() {
        return Some("It is a free form already.");
    }
    let made = match &e.kind {
        ElementKind::Wall(w) if w.curtain.is_some() => {
            return Some("A curtain wall can't be turned into a free form.")
        }
        ElementKind::Wall(_)
        | ElementKind::Slab(_)
        | ElementKind::Roof(_)
        | ElementKind::Stair(_) => false,
        ElementKind::Beam(_) if crate::truss::is_truss(e) => {
            return Some("A truss is made of its members, not of one body.")
        }
        ElementKind::Column(_) | ElementKind::Beam(_) => {
            crate::wrap::piece_of(e).is_some_and(|p| p.follows().is_some())
        }
        _ => return Some("Only a wall, slab, roof, stair, column or beam turns into a free form."),
    };
    if e.locked {
        return Some("It is locked.");
    }
    let of_dormer = model.iter().any(|d| {
        matches!(&d.kind, ElementKind::Dormer(x)
            if x.own.is_none() && x.parts.ids().contains(&e.id))
    });
    (made || of_dormer).then_some("The program keeps its shape: detach it first.")
}

fn level_of(e: &Element) -> Option<ElementId> {
    crate::levels::level_of(&e.kind)
}

fn elevation(model: &Model, level: Option<ElementId>) -> f64 {
    level
        .and_then(|l| model.level(l))
        .map_or(0.0, |l| l.elevation)
}

/// `e` with `world` (model coordinates) as its own body.
pub fn with_body(model: &Model, e: &Element, world: &EditMesh) -> Element {
    let level = level_of(e);
    let up = elevation(model, level);
    let (lo, hi) = world
        .vertices
        .iter()
        .fold((DVec3::MAX, DVec3::MIN), |(a, b), p| (a.min(*p), b.max(*p)));
    let at = DVec3::new((lo.x + hi.x) / 2.0, (lo.y + hi.y) / 2.0, lo.z);
    let mesh = EditMesh {
        vertices: world.vertices.iter().map(|v| *v - at).collect(),
        faces: world.faces.clone(),
    };
    let body = FreeMesh::new(level, at - DVec3::Z * up, mesh);
    let start = measure(&e.kind, &body);
    let gross = crate::takeoff::whole_of(model, e)
        .map(|q| {
            let (open, niches) = openings(model, e);
            let t = plate_thickness(e).unwrap_or(0.0);
            Gross {
                area: q.area + open,
                volume: q.volume + open * t + niches,
                length: q.length,
            }
        })
        .unwrap_or_default();
    // a wall or column standing up to a level goes on following it
    let tied = match &e.kind {
        ElementKind::Wall(w) => match w.top {
            WallTop::UpToLevel { level, .. } => Some(level),
            WallTop::Unconnected => None,
        },
        ElementKind::Column(c) => c.top_level(),
        _ => None,
    };
    let mut out = e.clone();
    // a wall's own outline and lean are the body's now
    if let ElementKind::Wall(w) = &mut out.kind {
        w.shape = None;
    }
    out.free = Some(Box::new(FreeBody {
        body,
        start,
        gross,
        data: CalcData::default(),
        top: tied.and_then(|l| tie(model, e, l)),
    }));
    out
}

/// `e`'s top tied to `level`, where the level stands now.
pub fn tie(model: &Model, e: &Element, level: ElementId) -> Option<TopTie> {
    let rise = model.level(level)?.elevation - elevation(model, level_of(e));
    Some(TopTie { level, rise })
}

/// The free forms among `ids` back to the shape their sizes give.
pub fn restore(model: &Model, ids: &[ElementId]) -> Transaction {
    let mut tx = Transaction::new("Return to the original shape");
    for e in ids.iter().filter_map(|id| model.get(*id)) {
        if e.free.is_some() {
            let mut after = e.clone();
            after.free = None;
            tx = tx.replace(e.clone(), after);
        }
    }
    tx
}

/// The thickness a wall's, slab's or roof's sizes give.
pub fn plate_thickness(e: &Element) -> Option<f64> {
    match &e.kind {
        ElementKind::Wall(w) => Some(w.thickness),
        ElementKind::Slab(s) => Some(s.thickness),
        ElementKind::Roof(r) => Some(r.thickness),
        _ => None,
    }
}

/// What the holes in a wall take: the area of its doors, windows and
/// holes, and the volume of its niches.
pub fn openings(model: &Model, e: &Element) -> (f64, f64) {
    let ElementKind::Wall(w) = &e.kind else {
        return (0.0, 0.0);
    };
    let (mut area, mut niches) = (0.0, 0.0);
    for d in model.dependents(e.id) {
        if let Some(ElementKind::Opening(o)) = model.get(d).map(|e| &e.kind) {
            if o.is_niche() {
                niches += o.width * o.height * o.niche_depth_in(w);
            } else {
                area += o.width * o.height;
            }
        }
    }
    (area, niches)
}

/// What `body` measures as an element of `kind`.
pub fn measure(kind: &ElementKind, body: &FreeMesh) -> Measure {
    let m = body.evaluated().mesh;
    let mut out = Measure {
        volume: m.volume().abs(),
        ..Measure::default()
    };
    // the way it is measured along: a beam's axis, else up
    let along = match kind {
        ElementKind::Beam(b) => (b.end - b.start).normalize_or_zero().extend(0.0),
        _ => DVec3::Z,
    };
    let extent = |d: DVec3| {
        let (lo, hi) = m.vertices.iter().fold((f64::MAX, f64::MIN), |(a, b), p| {
            (a.min(p.dot(d)), b.max(p.dot(d)))
        });
        (hi - lo).max(0.0)
    };
    out.length = extent(along);
    out.height = extent(DVec3::Z);
    let face = match kind {
        ElementKind::Wall(w) if !w.is_arc() => Some(w.direction().perp().extend(0.0)),
        _ => None,
    };
    for f in 0..m.faces.len() {
        for t in m.face_triangles(f) {
            let [a, b, c] = t.map(|v| m.vertices[v as usize]);
            let n = (b - a).cross(c - a) / 2.0;
            out.plan += n.z.max(0.0);
            out.area += match (kind, face) {
                // the mean of its two sides, mitred ends make them unlike
                (ElementKind::Wall(_), Some(d)) => n.dot(d).abs() / 2.0,
                // a curved wall: half of what stands upright, its ends
                // small against it
                (ElementKind::Wall(_), None) => n.truncate().length() / 2.0,
                (ElementKind::Column(_) | ElementKind::Beam(_), _) => 0.0,
                _ if n.z > 0.1 * n.length() => n.length(),
                _ => 0.0,
            };
        }
    }
    out
}

/// The take-off of free form `e`: what was measured as it was made,
/// changed by as much as its body was edited, its openings off.
pub fn quantity(model: &Model, e: &Element) -> Option<Quantity> {
    let f = e.free.as_deref()?;
    let now = measure(&e.kind, &f.body);
    let (open, niches) = openings(model, e);
    let t = plate_thickness(e).unwrap_or(0.0);
    let area = (f.gross.area + now.area - f.start.area - open).max(0.0);
    let volume = (f.gross.volume + now.volume - f.start.volume - open * t - niches).max(0.0);
    let length = match &e.kind {
        ElementKind::Column(_) | ElementKind::Beam(_) => {
            f.gross.length + now.length - f.start.length
        }
        _ => f.gross.length,
    };
    Some(Quantity {
        area: f.data.area.unwrap_or(area),
        // an area typed by hand has its volume by the mean thickness
        volume: match f.data.area {
            Some(a) if area > 1e-9 => volume * a / area,
            _ => volume,
        },
        length,
        count: 1,
    })
}

/// How many times its original area and volume free form `e` has, for
/// calculations measuring the element their own way; 1 and 1 for others.
///
/// A wall with an outline of its own or leaning faces likewise, against
/// its length times its height.
pub fn factors(model: &Model, e: &Element) -> (f64, f64) {
    if let (ElementKind::Wall(w), None) = (&e.kind, &e.free) {
        if w.shape.is_some() {
            let k = crate::wallshape::area_factor(w);
            let (open, niches) = openings(model, e);
            let gross = w.length() * w.height;
            let (was, now) = (gross - open, gross * k - open);
            if was < 1e-6 {
                return (1.0, 1.0);
            }
            let t = w.thickness;
            let solid = now.max(0.0) * t * crate::wallshape::thickness_factor(w) - niches;
            return (
                (now / was).max(0.0),
                (solid / (was * t - niches).max(1e-9)).max(0.0),
            );
        }
    }
    let (Some(f), Some(q)) = (e.free.as_deref(), quantity(model, e)) else {
        return (1.0, 1.0);
    };
    let (open, niches) = openings(model, e);
    let t = plate_thickness(e).unwrap_or(0.0);
    let ratio = |now: f64, was: f64| {
        if was > 1e-6 {
            (now / was).max(0.0)
        } else {
            1.0
        }
    };
    (
        ratio(q.area, f.gross.area - open),
        ratio(q.volume, f.gross.volume - open * t - niches),
    )
}

/// How many times the weight its sizes give free form `e` weighs: by its
/// body's volume, a column's or beam's against the section it has now.
pub fn weight_factor(model: &Model, e: &Element) -> f64 {
    if e.free.is_none() {
        return factors(model, e).1;
    }
    let sized = match &e.kind {
        ElementKind::Column(c) => c.profile.area() * c.height_in(model),
        ElementKind::Beam(b) => b.width * b.depth * b.length(),
        _ => return factors(model, e).1,
    };
    match quantity(model, e) {
        Some(q) if sized > 1e-9 => q.volume / sized,
        _ => 1.0,
    }
}

/// The thickness free form `e` has: typed, its original one while the
/// body kept it, or the body's mean one (then it is [`missing`]).
pub fn thickness(e: &Element) -> Option<f64> {
    let t = plate_thickness(e)?;
    let Some(f) = e.free.as_deref() else {
        return Some(t);
    };
    if let Some(typed) = f.data.thickness {
        return Some(typed);
    }
    let k = evenness(f, &measure(&e.kind, &f.body));
    Some(if differs(k, 1.0) { t * k } else { t })
}

/// The body's mean thickness (volume over area) by what it was made with.
fn evenness(f: &FreeBody, now: &Measure) -> f64 {
    let mean = |m: &Measure| m.volume / m.area.max(1e-9);
    if f.start.area < 1e-9 || f.start.volume < 1e-9 {
        return 1.0;
    }
    mean(now) / mean(&f.start)
}

/// The calculation data free form `e` lacks: its body no longer has the
/// thickness (section) its build-up (profile) says, and nobody typed
/// what to calculate with.
pub fn missing(e: &Element) -> Vec<Datum> {
    let Some(f) = e.free.as_deref() else {
        return vec![];
    };
    let now = measure(&e.kind, &f.body);
    match &e.kind {
        ElementKind::Column(_) | ElementKind::Beam(_) => {
            let section = |m: &Measure| m.volume / m.length.max(1e-9);
            if f.data.section.is_none() && differs(section(&now), section(&f.start)) {
                vec![Datum::Section]
            } else {
                vec![]
            }
        }
        ElementKind::Wall(_) | ElementKind::Slab(_) | ElementKind::Roof(_)
            if differs(evenness(f, &now), 1.0) =>
        {
            [
                (Datum::Thickness, f.data.thickness),
                (Datum::U, f.data.u),
                (Datum::Weight, f.data.weight),
            ]
            .into_iter()
            .filter(|(_, typed)| typed.is_none())
            .map(|(d, _)| d)
            .collect()
        }
        _ => vec![],
    }
}

/// Whether free form `e`'s body has other sizes than it was made with.
pub fn reshaped(e: &Element) -> bool {
    let Some(f) = e.free.as_deref() else {
        return false;
    };
    let (a, b) = (measure(&e.kind, &f.body), f.start);
    [
        (a.area, b.area),
        (a.volume, b.volume),
        (a.length, b.length),
        (a.plan, b.plan),
        (a.height, b.height),
    ]
    .into_iter()
    .any(|(x, y)| differs(x, y))
}

/// The U typed for free form `e`.
pub fn typed_u(e: &Element) -> Option<f64> {
    e.free.as_deref()?.data.u.filter(|u| *u > 0.0)
}

/// What moves an element as a whole: the points it is placed by.
fn anchors(kind: &ElementKind) -> Vec<DVec3> {
    let turned = |p: DVec2, deg: f64, z: f64| {
        vec![
            p.extend(z),
            (p + DVec2::from_angle(deg.to_radians())).extend(z),
        ]
    };
    match kind {
        ElementKind::Wall(w) => vec![w.start.extend(w.base_offset), w.end.extend(w.base_offset)],
        ElementKind::Slab(s) => s.boundary.iter().map(|p| p.extend(s.top_offset)).collect(),
        ElementKind::Roof(r) => r.boundary.iter().map(|p| p.extend(r.base_offset)).collect(),
        ElementKind::Column(c) => turned(c.position, c.rotation, c.base_offset),
        ElementKind::Beam(b) => vec![b.start.extend(b.top_offset), b.end.extend(b.top_offset)],
        ElementKind::Stair(s) => turned(s.start, s.direction, s.base_offset),
        _ => vec![],
    }
}

/// The move (and turn before it) that takes `a` onto `b`, both placed by
/// their [`anchors`]; none when it changed its shape too.
fn motion(a: &Element, b: &Element) -> Option<Vec<Xform>> {
    if plate_thickness(a) != plate_thickness(b) || level_of(a) != level_of(b) {
        return None;
    }
    let (p, q) = (anchors(&a.kind), anchors(&b.kind));
    if p.len() != q.len() || p.len() < 2 || p == q {
        return None;
    }
    let same = |x: DVec3, y: DVec3| x.distance(y) < 1e-7;
    let by = q[0] - p[0];
    if p.iter().zip(&q).all(|(x, y)| same(*x + by, *y)) {
        return Some(vec![Xform::Move(by)]);
    }
    let (u, v) = ((p[1] - p[0]).truncate(), (q[1] - q[0]).truncate());
    let turn = Xform::Rotate {
        center: p[0].truncate(),
        degrees: u.perp_dot(v).atan2(u.dot(v)).to_degrees(),
    };
    p.iter()
        .zip(&q)
        .all(|(x, y)| same(turn.point3(*x) + by, *y))
        .then(|| vec![turn, Xform::Move(by)])
}

/// Body `b` moved by `t`.
pub(crate) fn moved(model: &Model, b: &FreeMesh, t: &Xform) -> Option<FreeMesh> {
    let e = Element::new("", ElementKind::FreeMesh(b.clone()));
    match crate::transform::transformed(model, &e, t)?.kind {
        ElementKind::FreeMesh(m) => Some(m),
        _ => None,
    }
}

/// `f`'s upper half lifted by `d`: its top follows its level.
fn lift_top(f: &mut FreeBody, d: f64) {
    let b = f.body.clone();
    let z: Vec<f64> = b.mesh.vertices.iter().map(|v| b.to_model(*v).z).collect();
    let (lo, hi) = z
        .iter()
        .fold((f64::MAX, f64::MIN), |(a, c), z| (a.min(*z), c.max(*z)));
    let by = b.to_local(DVec3::Z * d);
    for (v, z) in f.body.mesh.vertices.iter_mut().zip(&z) {
        if *z > (lo + hi) / 2.0 {
            *v += by;
        }
    }
}

/// What keeps the bodies of free forms with their elements after `tx`: an
/// element moved or turned as a whole takes its body along, one put on
/// another level keeps its body on that level, and a body with a tied top
/// follows its level.
pub fn settle(model: &Model, tx: &Transaction) -> Transaction {
    let mut out = Transaction::new("");
    let mut levels = false;
    let mut seen: Vec<ElementId> = vec![];
    for op in &tx.ops {
        let (before, id) = match op {
            Op::Replace { before, after } => {
                levels |= matches!(after.kind, ElementKind::Level(_));
                if after.free.is_none() {
                    continue;
                }
                (Some(before), after.id)
            }
            Op::Insert(e) if e.free.is_some() => (None, e.id),
            _ => continue,
        };
        if seen.contains(&id) {
            continue;
        }
        seen.push(id);
        let Some(now) = model.get(id) else { continue };
        let Some(f) = now.free.as_deref() else {
            continue;
        };
        let mut body = f.body.clone();
        if let Some(b) = before.filter(|b| b.free == now.free) {
            for t in motion(b, now).unwrap_or_default() {
                if let Some(m) = moved(model, &body, &t) {
                    body = m;
                }
            }
        }
        body.level = level_of(now);
        if body != f.body {
            let mut after = now.clone();
            if let Some(f) = after.free.as_deref_mut() {
                f.body = body;
            }
            out = out.replace(now.clone(), after);
        }
    }
    if levels {
        for e in model.iter() {
            let Some(t) = e.free.as_deref().and_then(|f| f.top) else {
                continue;
            };
            let Some(now) = tie(model, e, t.level) else {
                continue;
            };
            if (now.rise - t.rise).abs() < 1e-9 || seen.contains(&e.id) {
                continue;
            }
            let mut after = e.clone();
            if let Some(f) = after.free.as_deref_mut() {
                lift_top(f, now.rise - t.rise);
                f.top = Some(now);
            }
            out = out.replace(e.clone(), after);
        }
    }
    out
}
