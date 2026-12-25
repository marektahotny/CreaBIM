//! The soffit of a truss roof's overhang (podhľad strechy, George
//! 2026-12-09, his build-up S3): a sandwich hung under the trusses where
//! their bottom chords run out past the walls, closing the overhang from
//! below and at the trusses' ends. Its layers wrap the trusses' outline:
//! the first (the OSB board) against the bottom chords' underside and the
//! trusses' ends, the next ones (the insulation of the ETICS, its render)
//! round it.
//!
//! In a section square to the eave: the outer face of the upright part
//! (the fascia) stands on the roof's eave line, so nothing sticks out past
//! the roof; it rises to the roof's underside. The part under the trusses
//! runs in from there to the wall's outer face. The trusses end the whole
//! build-up's thickness short of the eave ([`settle`]).
//!
//! The soffit follows a trace along the roof's eaves, clicked as a
//! gutter's is; one that ends where it began goes all the way round.

use crate::{Element, ElementId, ElementKind, Model, Transaction};
use glam::DVec2;
use serde::{Deserialize, Serialize};

/// How near the last point of a trace must come to its first to close it.
pub const CLOSE_REACH: f64 = 0.02;

/// A truss end this near a soffit's eave (inside the roof) is one the
/// soffit shortens, m.
const TRUSS_REACH: f64 = 0.25;

/// How far in from the eave a wall face is looked for, m.
const WALL_REACH: f64 = 3.0;

/// How far behind the wall's outer face its core is looked for: thicker
/// than any ETICS with its render, m.
const CORE_REACH: f64 = 0.6;

/// A soffit's build-up without an assembly: OSB 25 mm, insulation 30 mm,
/// render 5 mm (George's S3), m.
pub const DEFAULT_THICKNESS: f64 = 0.060;

/// The soffit under a roof's overhang.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Soffit {
    pub level: ElementId,
    /// The roof whose eaves it runs along.
    pub roof: ElementId,
    /// Its line along the roof's eaves, point by point, in plan.
    pub trace: Vec<DVec2>,
    /// What it is built of: an assembly of the ceilings' kind, layers
    /// from the trusses outwards.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub assembly: Option<ElementId>,
    /// Its thickness when it has no assembly, m.
    #[serde(default = "default_thickness")]
    pub thickness: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub material: Option<ElementId>,
    /// Its own shape, once detached from the roof and its trusses.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub own: Option<Shape>,
}

/// A detached soffit's shape: a corner for each point of its trace.
/// Heights are above its level.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Shape {
    pub corners: Vec<Corner>,
    /// The underside of the trusses it hung under, its flat part's top.
    pub bottom: f64,
}

/// The soffit across its overhang at one point of its trace.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Corner {
    /// Where its flat part ends in at the wall's outer face, in plan.
    pub inner: DVec2,
    /// Where its load-bearing layers end, in the wall's insulation.
    pub core: DVec2,
    /// The top of its fascia: at its outer face and at its inner one.
    pub top: [f64; 2],
}

fn default_thickness() -> f64 {
    DEFAULT_THICKNESS
}

/// One layer of the soffit, outwards from the trusses: `from` and `to`
/// its faces' distance from them, m.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SoffitLayer {
    pub index: usize,
    pub from: f64,
    pub to: f64,
    pub material: Option<ElementId>,
    pub function: crate::LayerFunction,
    pub core: bool,
    pub priority: u8,
}

/// Where a soffit lies, worked out from the model.
#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    /// The trace (its first point repeated at the end when closed).
    pub trace: Vec<DVec2>,
    pub closed: bool,
    /// Each stretch's unit normal out of the roof.
    pub outward: Vec<DVec2>,
    /// Each stretch's depth in from the eave to the wall's outer face, m.
    pub depth: Vec<f64>,
    /// Each stretch's depth in from the eave to the outer face of the
    /// wall's load-bearing core (at a ring beam the XPS in its formwork,
    /// part of the core), m: how far the soffit's load-bearing layers run
    /// in, through the wall's insulation (George 2026-12-10). The wall's
    /// outer face where no core is found.
    pub core_depth: Vec<f64>,
    /// The trusses' bottom chords' underside, absolute m.
    pub bottom: f64,
    /// The whole build-up's thickness, m.
    pub total: f64,
    /// A detached one's corners, their heights absolute.
    pub own: Option<Vec<Corner>>,
}

impl Place {
    /// The inner edge of its flat part, point by point: at the wall's
    /// outer face, or for its load-bearing layers (`core`) at the wall's
    /// core.
    pub fn inner(&self, core: bool) -> Vec<DVec2> {
        match &self.own {
            Some(c) => c
                .iter()
                .map(|c| if core { c.core } else { c.inner })
                .collect(),
            None if core => self.inset(|k| self.core_depth[k]),
            None => self.inset(|k| self.depth[k]),
        }
    }

    /// Its trace moved in from the eave by `by(k)` on stretch `k`.
    pub fn inset(&self, by: impl Fn(usize) -> f64) -> Vec<DVec2> {
        inset_line(&self.trace, &self.outward, self.closed, by)
    }

    /// How high its fascia reaches `inn` in from its outer face, at each
    /// point of its trace, absolute: to the underside of the roof.
    pub fn fascia_top(&self, model: &Model, s: &Soffit, inn: f64) -> Vec<f64> {
        if let Some(c) = &self.own {
            let t = if self.total > 1e-9 {
                inn / self.total
            } else {
                0.0
            };
            return c
                .iter()
                .map(|c| c.top[0] + (c.top[1] - c.top[0]) * t)
                .collect();
        }
        let Some(r) = s.roof_of(model) else {
            return vec![self.bottom; self.trace.len()];
        };
        let base = r.base(model);
        self.inset(|_| inn)
            .into_iter()
            .map(|q| base + r.underside_at(q))
            .collect()
    }
}

impl Soffit {
    pub fn new(level: ElementId, roof: ElementId, trace: Vec<DVec2>) -> Self {
        Self {
            level,
            roof,
            trace,
            assembly: None,
            thickness: DEFAULT_THICKNESS,
            material: None,
            own: None,
        }
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.trace.len() < 2 || self.trace.iter().any(|p| !p.is_finite()) {
            return Err("a soffit needs two finite points".into());
        }
        if !(self.thickness.is_finite() && self.thickness > 0.0) {
            return Err("soffit thickness must be positive".into());
        }
        if let Some(o) = &self.own {
            let finite = |c: &Corner| {
                c.inner.is_finite() && c.core.is_finite() && c.top.iter().all(|z| z.is_finite())
            };
            if o.corners.len() != self.trace.len()
                || !o.bottom.is_finite()
                || !o.corners.iter().all(finite)
            {
                return Err("a soffit's own shape needs a corner for each point".into());
            }
        }
        Ok(())
    }

    /// Whether it runs all the way round: its trace ends where it began.
    pub fn is_closed(&self) -> bool {
        self.trace.len() >= 4
            && self.trace[0].distance(self.trace[self.trace.len() - 1]) < CLOSE_REACH
    }

    pub fn roof_of<'a>(&self, model: &'a Model) -> Option<&'a crate::Roof> {
        match &model.get(self.roof)?.kind {
            ElementKind::Roof(r) => Some(r),
            _ => None,
        }
    }

    /// Its layers, outwards from the trusses: its assembly's, or one of
    /// its own material.
    pub fn layers(&self, model: &Model) -> Vec<SoffitLayer> {
        if let Some(ElementKind::Assembly(a)) =
            self.assembly.and_then(|a| model.get(a)).map(|e| &e.kind)
        {
            if !a.layers.is_empty() && a.total() > 1e-9 {
                return crate::assembly::depth_bands(a, a.total())
                    .into_iter()
                    .filter(|b| b.s1 - b.s0 > 1e-9)
                    .map(|b| SoffitLayer {
                        index: b.index,
                        from: b.s0,
                        to: b.s1,
                        material: b.material,
                        function: b.function,
                        core: b.core,
                        priority: b.priority,
                    })
                    .collect();
            }
        }
        vec![SoffitLayer {
            index: 0,
            from: 0.0,
            to: self.thickness,
            material: self.material,
            function: crate::LayerFunction::Structure,
            core: true,
            priority: crate::joins::layer_priority(crate::LayerFunction::Structure, None),
        }]
    }

    /// The whole build-up's thickness, m.
    pub fn total(&self, model: &Model) -> f64 {
        self.layers(model).iter().map(|l| l.to).fold(0.0, f64::max)
    }

    /// Each stretch's unit normal out of the roof.
    pub fn outward(&self, model: &Model) -> Vec<DVec2> {
        if let Some(o) = &self.own {
            // away from its inner edge
            return self
                .trace
                .windows(2)
                .zip(o.corners.windows(2))
                .map(|(w, c)| {
                    let right = -(w[1] - w[0]).normalize_or_zero().perp();
                    let inn = (c[0].inner + c[1].inner - w[0] - w[1]) / 2.0;
                    if right.dot(inn) > 0.0 {
                        -right
                    } else {
                        right
                    }
                })
                .collect();
        }
        let eaves = self.roof_of(model).map(|r| r.eave_outline());
        self.trace
            .windows(2)
            .map(|w| {
                let right = -(w[1] - w[0]).normalize_or_zero().perp();
                let mid = (w[0] + w[1]) / 2.0;
                match &eaves {
                    Some(o) if crate::polygon::contains(o, mid + right * 0.01) => -right,
                    _ => right,
                }
            })
            .collect()
    }

    /// Where it hangs: the trusses' underside, each stretch's depth to
    /// the wall. None without the roof.
    pub fn place(&self, model: &Model) -> Option<Place> {
        if let Some(o) = &self.own {
            let z = crate::members::elevation(model, self.level);
            return Some(Place {
                trace: self.trace.clone(),
                closed: self.is_closed(),
                outward: self.outward(model),
                depth: vec![],
                core_depth: vec![],
                bottom: z + o.bottom,
                total: self.total(model),
                own: Some(
                    o.corners
                        .iter()
                        .map(|c| Corner {
                            top: c.top.map(|t| t + z),
                            ..*c
                        })
                        .collect(),
                ),
            });
        }
        let r = self.roof_of(model)?;
        if self.trace.len() < 2 {
            return None;
        }
        let total = self.total(model);
        let bottom = trusses_bottom(model, self.roof)?;
        let outward = self.outward(model);
        let boundary = &r.boundary;
        let depth: Vec<f64> = self
            .trace
            .windows(2)
            .zip(&outward)
            .map(|(w, n)| {
                let inward = -*n;
                // the wall's outer face (its insulation and render) under
                // the overhang, the nearest of a few looks along it
                let wall = [0.2, 0.5, 0.8]
                    .iter()
                    .filter_map(|t| {
                        let at = w[0].lerp(w[1], *t);
                        crate::flashing::facade_distance(model, at, inward, bottom - 0.01)
                            .filter(|d| *d < WALL_REACH)
                    })
                    .fold(None, |m: Option<f64>, d| Some(m.map_or(d, |m| m.min(d))));
                // else the roof's own outline (its overhang)
                let to_boundary = || {
                    let mid = (w[0] + w[1]) / 2.0;
                    let n = boundary.len();
                    (0..n)
                        .filter_map(|i| {
                            let (a, b) = (boundary[i], boundary[(i + 1) % n]);
                            let e = b - a;
                            let den = inward.perp_dot(e);
                            if den.abs() < 1e-9 {
                                return None;
                            }
                            let s = (a - mid).perp_dot(e) / den;
                            let u = (a - mid).perp_dot(inward) / den;
                            (s > 1e-6 && (-1e-9..=1.0 + 1e-9).contains(&u)).then_some(s)
                        })
                        .fold(None, |m: Option<f64>, d| Some(m.map_or(d, |m| m.min(d))))
                        .unwrap_or(r.overhang)
                };
                wall.unwrap_or_else(to_boundary).max(total + 0.01)
            })
            .collect();
        // the wall's core behind its face, as near as the face is found
        let core_depth = self
            .trace
            .windows(2)
            .zip(&outward)
            .zip(&depth)
            .map(|((w, n), d)| {
                let inward = -*n;
                [0.2, 0.5, 0.8]
                    .iter()
                    .filter_map(|t| {
                        let at = w[0].lerp(w[1], *t);
                        core_distance(model, at, inward, bottom - 0.01)
                    })
                    // the core of the wall whose face it is, not one
                    // further in
                    .filter(|c| *c >= *d - 1e-6 && *c < *d + CORE_REACH)
                    .fold(None, |m: Option<f64>, c| Some(m.map_or(c, |m| m.min(c))))
                    .unwrap_or(*d)
            })
            .collect();
        Some(Place {
            trace: self.trace.clone(),
            closed: self.is_closed(),
            outward,
            depth,
            core_depth,
            bottom,
            total,
            own: None,
        })
    }

    /// Given a shape of its own, the one it has now.
    pub fn free(&mut self, model: &Model) -> Result<(), String> {
        const NONE: &str = "The soffit has no shape to keep";
        if self.own.is_some() {
            return Ok(());
        }
        let p = self.place(model).ok_or(NONE)?;
        let z = crate::members::elevation(model, self.level);
        let (out, inn) = (
            p.fascia_top(model, self, 0.0),
            p.fascia_top(model, self, p.total),
        );
        let corners: Vec<Corner> = p
            .inner(false)
            .into_iter()
            .zip(p.inner(true))
            .zip(out.into_iter().zip(inn))
            .map(|((inner, core), (a, b))| Corner {
                inner,
                core,
                top: [a - z, b - z],
            })
            .collect();
        self.own = Some(Shape {
            corners,
            bottom: p.bottom - z,
        });
        Ok(())
    }

    /// Under the roof's overhang again, along its own line.
    pub fn follow(&mut self, model: &Model) -> Result<(), String> {
        if self.roof_of(model).is_none() {
            return Err("The roof it followed is gone".into());
        }
        self.own = None;
        self.place(model)
            .map(|_| ())
            .ok_or_else(|| "The roof has no trusses for it any more".into())
    }

    /// The points of its trace to edit: a closed one's last is its first.
    pub fn points(&self) -> usize {
        self.trace.len() - usize::from(self.is_closed())
    }

    /// Change point `i` of its trace (and a closed one's last with its
    /// first), and its corner there.
    fn edit(&mut self, i: usize, f: impl Fn(&mut DVec2, &mut Corner)) {
        let closed = self.is_closed();
        let last = self.trace.len() - 1;
        let Some(o) = &mut self.own else { return };
        let both = [Some(i), (closed && i == 0).then_some(last)];
        for k in both.into_iter().flatten() {
            if let (Some(p), Some(c)) = (self.trace.get_mut(k), o.corners.get_mut(k)) {
                f(p, c);
            }
        }
    }

    /// Point `i` of a detached one's trace put at `p`; its inner edge
    /// stays.
    pub fn set_point(&mut self, i: usize, p: DVec2) {
        self.edit(i, |q, _| *q = p);
    }

    /// A point `p` of its own on stretch `i`.
    pub fn insert_point(&mut self, i: usize, p: DVec2) {
        let (Some(a), Some(b)) = (self.trace.get(i), self.trace.get(i + 1)) else {
            return;
        };
        let t = ((p - *a).dot(*b - *a) / (*b - *a).length_squared().max(1e-12)).clamp(0.0, 1.0);
        let Some(o) = &mut self.own else { return };
        let (c, d) = (o.corners[i], o.corners[i + 1]);
        let mid = |x: f64, y: f64| x + (y - x) * t;
        o.corners.insert(
            i + 1,
            Corner {
                inner: c.inner.lerp(d.inner, t),
                core: c.core.lerp(d.core, t),
                top: [mid(c.top[0], d.top[0]), mid(c.top[1], d.top[1])],
            },
        );
        self.trace.insert(i + 1, p);
    }

    /// Point `i` of its trace taken away.
    pub fn remove_point(&mut self, i: usize) {
        let closed = self.is_closed();
        let least = if closed { 4 } else { 2 };
        let Some(o) = &mut self.own else { return };
        if self.trace.len() <= least || i >= self.trace.len() {
            return;
        }
        self.trace.remove(i);
        o.corners.remove(i);
        if closed && i == 0 {
            // the next point is where it begins and ends now
            let last = self.trace.len() - 1;
            self.trace[last] = self.trace[0];
            o.corners[last] = o.corners[0];
        }
    }

    /// A detached one's grips after its trace's points: its inner edge's
    /// points, its fascia's tops, and its underside.
    pub fn grips(&self, model: &Model) -> Vec<crate::members::Grip> {
        use crate::members::{Grip, GripMove};
        let Some(p) = self.place(model) else {
            return vec![];
        };
        let Some(own) = &p.own else { return vec![] };
        let n = self.points();
        let at = |at, how| Grip { at, how };
        let mut out: Vec<Grip> = vec![];
        out.extend((0..n).map(|i| at(p.trace[i].extend(p.bottom), GripMove::Flat)));
        out.extend((0..n).map(|i| at(own[i].inner.extend(p.bottom), GripMove::Flat)));
        out.extend((0..n).map(|i| at(p.trace[i].extend(own[i].top[0]), GripMove::Vertical)));
        let mid = (p.trace[0] + p.trace[1] + own[0].inner + own[1].inner) / 4.0;
        out.push(at(mid.extend(p.bottom - p.total), GripMove::Vertical));
        out
    }

    /// Grip `i` of [`Self::grips`] dragged by `by`.
    pub fn drag(&mut self, i: usize, by: glam::DVec3) {
        let n = self.points();
        let side = by.truncate();
        match i / n {
            0 => self.edit(i, |p, _| *p += side),
            1 => self.edit(i - n, |_, c| {
                c.inner += side;
                c.core += side;
            }),
            2 => self.edit(i - 2 * n, |_, c| c.top.iter_mut().for_each(|t| *t += by.z)),
            _ => {
                if let Some(o) = &mut self.own {
                    o.bottom += by.z;
                }
            }
        }
    }
}

/// How far along `dir` from `at` the outer face of a wall's load-bearing
/// core lies (the nearest face of a core a wall standing below height `z`
/// has), m: as [`crate::flashing::facade_distance`] finds the wall's face.
pub fn core_distance(model: &Model, at: DVec2, dir: DVec2, z: f64) -> Option<f64> {
    let mut best: Option<f64> = None;
    for e in model.iter() {
        let ElementKind::Wall(w) = &e.kind else {
            continue;
        };
        if w.is_arc() || w.curtain.is_some() {
            continue;
        }
        let base = crate::members::elevation(model, w.level) + w.base_offset;
        if base >= z {
            continue;
        }
        let d = w.direction();
        let n = d.perp();
        let (s0, s1) = crate::walls::core_span(model, w);
        for side in [s0, s1] {
            let a = w.start - d * w.thickness + n * side;
            let b = w.end + d * w.thickness + n * side;
            let e2 = b - a;
            let den = dir.perp_dot(e2);
            if den.abs() < 1e-9 {
                continue;
            }
            let s = (a - at).perp_dot(e2) / den;
            let u = (a - at).perp_dot(dir) / den;
            if s > 1e-6
                && s < WALL_REACH + CORE_REACH
                && (0.0..=1.0).contains(&u)
                && best.is_none_or(|x| s < x)
            {
                best = Some(s);
            }
        }
    }
    best
}

/// Polyline `trace` (closed: its last point its first) with each stretch
/// `k` moved in along `-outward[k]` by `by(k)`, its corners where the
/// moved stretches meet (an open trace's ends square to its stretch).
pub fn inset_line(
    trace: &[DVec2],
    outward: &[DVec2],
    closed: bool,
    by: impl Fn(usize) -> f64,
) -> Vec<DVec2> {
    let k = trace.len();
    let segs = k.saturating_sub(1);
    if segs == 0 || outward.len() != segs {
        return trace.to_vec();
    }
    // stretch i moved: a point on it and its direction
    let line = |i: usize| (trace[i] - outward[i] * by(i), trace[i + 1] - trace[i]);
    let meet = |i: usize, j: usize, at: DVec2| -> DVec2 {
        let (p, d) = line(i);
        let (q, e) = line(j);
        let den = d.perp_dot(e);
        if den.abs() < 1e-9 * d.length().max(1e-9) * e.length().max(1e-9) {
            // straight on: the point moved by the one stretch
            return at - outward[i] * by(i);
        }
        p + d * ((q - p).perp_dot(e) / den)
    };
    (0..k)
        .map(|i| {
            let before = if i > 0 {
                Some(i - 1)
            } else if closed {
                Some(segs - 1)
            } else {
                None
            };
            let after = if i < segs {
                Some(i)
            } else if closed {
                Some(0)
            } else {
                None
            };
            match (before, after) {
                (Some(a), Some(b)) => meet(a, b, trace[i]),
                (Some(a), None) => trace[i] - outward[a] * by(a),
                (None, Some(b)) => trace[i] - outward[b] * by(b),
                (None, None) => trace[i],
            }
        })
        .collect()
}

/// The underside of the bottom chords of roof `roof`'s trusses, absolute
/// m: the lowest of them; without trusses, where they would bear.
pub fn trusses_bottom(model: &Model, roof: ElementId) -> Option<f64> {
    model
        .iter()
        .filter(|e| crate::truss::is_truss(e) && crate::truss::roof_of(model, e) == Some(roof))
        .filter_map(|e| match &e.kind {
            ElementKind::Beam(b) => Some(crate::truss::bearing(model, b)),
            _ => None,
        })
        .fold(None, |m: Option<f64>, z| Some(m.map_or(z, |m| m.min(z))))
        .or_else(|| crate::truss::bearing_for(model, roof))
}

/// The materials of George's S3, outwards from the trusses: the OSB
/// board, the ETICS insulation (BAUMIT with Nobasil FKD-RS), its render.
pub const S3_MATERIALS: [(&str, crate::LayerFunction); 3] = [
    // the board carries the rest: load-bearing (George 2026-12-10)
    ("OSB doska", crate::LayerFunction::Structure),
    (
        "Minerálna vlna – fasádna doska",
        crate::LayerFunction::Insulation,
    ),
    (
        "Omietka silikónová (tenkovrstvová)",
        crate::LayerFunction::Finish,
    ),
];

/// The build-up of a soffit as George's S3: OSB `mm[0]`, insulation
/// `mm[1]`, render `mm[2]` (mm; a zero leaves the layer out). The model's
/// assembly of just those layers, or a new one; the materials the model's
/// of those names, else the Slovak base's. Returns the assembly's id and
/// what to insert.
pub fn s3_assembly(model: &Model, mm: [f64; 3]) -> (ElementId, Vec<Element>) {
    let mut new: Vec<Element> = vec![];
    let mut layers = vec![];
    for ((name, function), t) in S3_MATERIALS.iter().zip(mm) {
        if t <= 0.0 {
            continue;
        }
        let have = model
            .iter()
            .find(|e| e.name == *name && matches!(e.kind, ElementKind::Material(_)))
            .map(|e| e.id);
        let id = have.or_else(|| {
            let e = crate::skbase::base_material(name)?;
            let id = e.id;
            new.push(e);
            Some(id)
        });
        layers.push(crate::Layer::new(*function, id, t / 1000.0));
    }
    let same = |a: &crate::Assembly| {
        a.usage == crate::AssemblyUse::Ceiling
            && a.layers.len() == layers.len()
            && a.layers.iter().zip(&layers).all(|(x, y)| {
                x.material.is_some()
                    && x.material == y.material
                    && (x.thickness - y.thickness).abs() < 1e-6
            })
    };
    if let Some(e) = model
        .iter()
        .find(|e| matches!(&e.kind, ElementKind::Assembly(a) if same(a)))
    {
        return (e.id, new);
    }
    let mut a = crate::Assembly::new(crate::AssemblyUse::Ceiling, layers);
    a.description =
        "Podhľad strechy (S3): OSB doska, zatepľovací systém BAUMIT s Nobasil FKD-RS, omietka"
            .into();
    let name = format!(
        "Podhľad strechy – OSB {} + MW {} + omietka {}",
        mm_text(mm[0]),
        mm_text(mm[1]),
        mm_text(mm[2])
    );
    let e = Element::new(name, ElementKind::Assembly(a));
    let id = e.id;
    new.push(e);
    (id, new)
}

/// How much soffit there is: for the take-off.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Size {
    /// Along the eave, m.
    pub length: f64,
    /// Its outer face: the part under the trusses in plan and the fascia
    /// up to the roof, m².
    pub area: f64,
}

/// The soffit's length along the eave and the area of its outer face.
pub fn takeoff(model: &Model, s: &Soffit) -> Size {
    let Some(p) = s.place(model) else {
        return Size::default();
    };
    let top = p.fascia_top(model, s, 0.0);
    let inner = p.inner(false);
    let mut out = Size::default();
    for k in 0..p.trace.len() - 1 {
        let (a, b) = (p.trace[k], p.trace[k + 1]);
        let (c, d) = (inner[k + 1], inner[k]);
        out.length += a.distance(b);
        out.area += crate::polygon::signed_area2(&[a, b, c, d]).abs() / 2.0;
        let high = |k: usize| top[k] - (p.bottom - p.total);
        out.area += a.distance(b) * (high(k) + high(k + 1)).max(0.0) / 2.0;
    }
    out
}

/// The soffit `e` is, if it is one.
pub fn of(e: &Element) -> Option<&Soffit> {
    match &e.kind {
        ElementKind::Soffit(s) => Some(s),
        _ => None,
    }
}

/// Where the truss end `end` (the other end `other`) meets a line, if it
/// lies within reach of stretch `a`→`b` (normal `n` out of the roof):
/// the point on the line through `a` moved in by `by`.
fn end_on(end: DVec2, other: DVec2, a: DVec2, b: DVec2, n: DVec2, by: f64) -> Option<DVec2> {
    let d = b - a;
    let len2 = d.length_squared();
    if len2 < 1e-12 {
        return None;
    }
    // inside the roof, near the eave, alongside the stretch
    let inside = (a - end).dot(n);
    let t = (end - a).dot(d) / len2;
    let slack = 0.3 / len2.sqrt();
    if !(-0.02..=TRUSS_REACH).contains(&inside) || t < -slack || t > 1.0 + slack {
        return None;
    }
    let dir = end - other;
    let den = dir.dot(n);
    // a truss running along the eave is no truss ending on it
    if den < 0.3 * dir.length() {
        return None;
    }
    // other + dir·s on the line (p − a)·n = −by
    let s = ((a - other).dot(n) - by) / den;
    Some(other + dir * s)
}

/// After an edit to soffits, roofs, trusses or assemblies: each truss end
/// at a soffit's eave stopped the soffit's thickness short of it; at an
/// eave whose soffit went, back out to the eave.
pub fn settle(model: &Model, tx: &Transaction) -> Transaction {
    let mut out = Transaction::new(tx.label.clone());
    let touches = |k: &ElementKind| {
        matches!(
            k,
            ElementKind::Soffit(_) | ElementKind::Roof(_) | ElementKind::Assembly(_)
        ) || matches!(k, ElementKind::Beam(b) if b.framing.as_ref().is_some_and(|f| f.truss.is_some()))
    };
    let mut gone: Vec<Soffit> = vec![];
    let mut any = false;
    for o in &tx.ops {
        match o {
            crate::Op::Insert(e) => any |= touches(&e.kind),
            crate::Op::Remove(e) => {
                any |= touches(&e.kind);
                if let ElementKind::Soffit(s) = &e.kind {
                    if s.own.is_none() && model.get(e.id).is_none() {
                        gone.push(s.clone());
                    }
                }
            }
            crate::Op::Replace { before, after } => {
                any |= touches(&after.kind) || touches(&before.kind);
                // where its trace was before, the trusses go back out
                if let ElementKind::Soffit(s) = &before.kind {
                    let freed = of(after).is_some_and(|s| s.own.is_some());
                    if s.own.is_none() && !freed {
                        gone.push(s.clone());
                    }
                }
            }
        }
    }
    if !any {
        return out;
    }
    // each soffit's stretches, and how far in its trusses stop
    let mut lines: Vec<(DVec2, DVec2, DVec2, f64)> = vec![];
    for (s, by) in model
        .iter()
        .filter_map(|e| of(e).map(|s| (s.clone(), s.total(model))))
        // a detached one leaves the trusses as they are
        .filter(|(s, _)| s.own.is_none())
        .chain(gone.into_iter().map(|s| (s, 0.0)))
    {
        let n = s.outward(model);
        for (w, n) in s.trace.windows(2).zip(n) {
            lines.push((w[0], w[1], n, by));
        }
    }
    if lines.is_empty() {
        return out;
    }
    for e in model.iter() {
        let ElementKind::Beam(b) = &e.kind else {
            continue;
        };
        // one whose members were set by hand stays as it is
        if crate::truss::of(e).is_none_or(|t| t.own.is_some()) {
            continue;
        }
        let mut nb = b.clone();
        for at_end in [false, true] {
            let (end, other) = if at_end {
                (b.end, b.start)
            } else {
                (b.start, b.end)
            };
            // the stretch it ends on that keeps it shortest (a hip truss
            // meets two at the corner)
            let best = lines
                .iter()
                .filter_map(|(a, c, n, by)| end_on(end, other, *a, *c, *n, *by))
                .min_by(|p, q| p.distance(other).total_cmp(&q.distance(other)));
            if let Some(p) = best {
                if p.distance(end) > 1e-5 && p.distance(other) > 0.3 {
                    if at_end {
                        nb.end = p;
                    } else {
                        nb.start = p;
                    }
                }
            }
        }
        if nb != *b {
            let mut ne = e.clone();
            ne.kind = ElementKind::Beam(nb);
            out = out.replace(e.clone(), ne);
        }
    }
    out
}

/// A thickness in mm as written on drawings: "25", "2,5".
fn mm_text(v: f64) -> String {
    let r = (v * 10.0).round() / 10.0;
    if (r - r.round()).abs() < 1e-9 {
        format!("{}", r.round() as i64)
    } else {
        format!("{r:.1}").replace('.', ",")
    }
}
