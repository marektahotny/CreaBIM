//! The enclosed volume of a building by STN 73 4055 (read whole
//! 2026-12-23): the basic one, Op = Oz + Os + Ov + Ot (cl. 10), and the
//! partial ones of the parts lying outside the main building (cl. 22-30).
//! The norm's planes between the parts:
//! - the foundations end at the waterproofing, or, without one, at the
//!   underside of the floor or at the finished ground (cl. 13);
//! - the lower part, the storeys below ground, ends at the top of the
//!   load-bearing floor over it (cl. 15); a building without them has no
//!   lower part and its upper part starts at the foundations (cl. 16);
//! - the upper part ends at the top of the load-bearing ceiling over the
//!   last storey, or at the underside of the suspended ceiling under the
//!   roof's structure (cl. 19); open to the roof, it goes on to the roof's
//!   outer face (cl. 16), as an open shelter's does (fig. 14);
//! - parapets, chimneys and gables over the roof do not count (cl. 12).

use crate::mesh::TriMesh;
use crate::openprint::OpenPrint;
use crate::scene::SceneItem;
use crate::summary::Footprint;
use creabim_core::earthworks::Ground;
use creabim_core::polygon::{contains, signed_area2};
use creabim_core::site::SiteForm;
use creabim_core::{
    levels, members, room, ElementId, ElementKind, LayerFunction, Level, Model, Slab, Wall,
};
use glam::{DVec2, DVec3};
use std::collections::HashSet;

/// A partial enclosed volume: a part of the building outside its main
/// body, but belonging to it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Extra {
    /// Balconies reaching out more than 0.5 m and open galleries, 1 m
    /// high whatever they are (cl. 23).
    Balconies,
    /// Roof overhangs and canopies reaching out more than 1 m (cl. 24).
    Canopies,
    /// Porches, open lean-tos, covered drives and arcades (cl. 26).
    Porches,
    /// Terraces in front of the building (cl. 27).
    Terraces,
    /// Steps in front of it with more than 3 risers (cl. 28).
    Steps,
    /// Ramps wider than 0.5 m (cl. 29).
    Ramps,
}

impl Extra {
    pub const ALL: [Extra; 6] = [
        Extra::Balconies,
        Extra::Canopies,
        Extra::Porches,
        Extra::Terraces,
        Extra::Steps,
        Extra::Ramps,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Extra::Balconies => "Partial enclosed volume: balconies and galleries",
            Extra::Canopies => "Partial enclosed volume: roof overhangs over 1 m",
            Extra::Porches => "Partial enclosed volume: porches and open lean-tos",
            Extra::Terraces => "Partial enclosed volume: terraces",
            Extra::Steps => "Partial enclosed volume: outside steps",
            Extra::Ramps => "Partial enclosed volume: ramps",
        }
    }
}

/// The parts of the enclosed volume, m³.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Cubature {
    /// Oz: the load-bearing foundations' own volume.
    pub foundations: f64,
    /// Os: the lower part.
    pub lower: f64,
    /// Ov: the upper part.
    pub upper: f64,
    /// Ot: the roofing.
    pub roofing: f64,
    /// The partial volumes, those there are.
    pub extras: Vec<(Extra, f64)>,
}

impl Cubature {
    /// Op, the basic enclosed volume.
    pub fn basic(&self) -> f64 {
        self.foundations + self.lower + self.upper + self.roofing
    }

    /// The partial volumes together.
    pub fn partial(&self) -> f64 {
        self.extras.iter().map(|e| e.1).sum()
    }

    /// The enclosed volume: the basic and the partial ones (cl. 4).
    pub fn total(&self) -> f64 {
        self.basic() + self.partial()
    }
}

/// How high a cover must lie over a floor to be over the storey, not its
/// own floor, m.
const OVERHEAD: f64 = 1.3;

/// A grid of squares on the plan.
struct Grid {
    lo: DVec2,
    cell: f64,
    nx: usize,
    ny: usize,
}

impl Grid {
    fn at(&self, k: usize) -> DVec2 {
        self.lo + DVec2::new((k % self.nx) as f64 + 0.5, (k / self.nx) as f64 + 0.5) * self.cell
    }

    fn len(&self) -> usize {
        self.nx * self.ny
    }

    /// Raise `top` to the upward faces of `mesh` over each square.
    fn raise(&self, mesh: &TriMesh, top: &mut [f32]) {
        for t in mesh.indices.chunks_exact(3) {
            if mesh.normals[t[0] as usize][2] < 0.2 {
                continue;
            }
            let p = |i: u32| {
                let q = mesh.positions[i as usize];
                DVec3::new(q[0] as f64, q[1] as f64, q[2] as f64)
            };
            let (a, b, c) = (p(t[0]), p(t[1]), p(t[2]));
            let (a2, ab, ac) = (a.truncate(), (b - a).truncate(), (c - a).truncate());
            let d = ab.perp_dot(ac);
            if d.abs() < 1e-12 {
                continue;
            }
            let lo = a2.min(b.truncate()).min(c.truncate());
            let hi = a2.max(b.truncate()).max(c.truncate());
            let i0 = ((lo.x - self.lo.x) / self.cell).floor().max(0.0) as usize;
            let j0 = ((lo.y - self.lo.y) / self.cell).floor().max(0.0) as usize;
            let i1 = (((hi.x - self.lo.x) / self.cell).ceil().max(0.0) as usize).min(self.nx);
            let j1 = (((hi.y - self.lo.y) / self.cell).ceil().max(0.0) as usize).min(self.ny);
            for j in j0..j1 {
                for i in i0..i1 {
                    let k = j * self.nx + i;
                    let q = self.at(k) - a2;
                    let v = q.perp_dot(ac) / d;
                    let w = ab.perp_dot(q) / d;
                    if v < -1e-9 || w < -1e-9 || v + w > 1.0 + 1e-9 {
                        continue;
                    }
                    let h = (a.z + v * (b.z - a.z) + w * (c.z - a.z)) as f32;
                    top[k] = top[k].max(h);
                }
            }
        }
    }

    /// The distance of every square's middle from the nearest square of
    /// `mask`, m, and which that is (Felzenszwalb and Huttenlocher's
    /// exact transform).
    fn distances(&self, mask: &[bool]) -> Vec<(f64, usize)> {
        const FAR: f64 = 1e12;
        fn line(f: &[(f64, usize)]) -> Vec<(f64, usize)> {
            let n = f.len();
            let (mut v, mut z) = (vec![0usize; n], vec![0.0; n + 1]);
            let mut k = 0;
            z[0] = f64::NEG_INFINITY;
            z[1] = f64::INFINITY;
            for q in 1..n {
                loop {
                    let p = v[k];
                    let s = ((f[q].0 + (q * q) as f64) - (f[p].0 + (p * p) as f64))
                        / (2.0 * (q as f64 - p as f64));
                    if s <= z[k] && k > 0 {
                        k -= 1;
                        continue;
                    }
                    k += 1;
                    v[k] = q;
                    z[k] = s;
                    z[k + 1] = f64::INFINITY;
                    break;
                }
            }
            let mut k = 0;
            (0..n)
                .map(|q| {
                    while z[k + 1] < q as f64 {
                        k += 1;
                    }
                    let d = q as f64 - v[k] as f64;
                    (d * d + f[v[k]].0, f[v[k]].1)
                })
                .collect()
        }
        let mut d: Vec<(f64, usize)> = mask
            .iter()
            .enumerate()
            .map(|(k, m)| (if *m { 0.0 } else { FAR }, k))
            .collect();
        for j in 0..self.ny {
            let row = line(&d[j * self.nx..(j + 1) * self.nx]);
            d[j * self.nx..(j + 1) * self.nx].copy_from_slice(&row);
        }
        for i in 0..self.nx {
            let col: Vec<(f64, usize)> = (0..self.ny).map(|j| d[j * self.nx + i]).collect();
            for (j, v) in line(&col).into_iter().enumerate() {
                d[j * self.nx + i] = v;
            }
        }
        d.into_iter()
            .map(|(v, k)| (v.sqrt() * self.cell, k))
            .collect()
    }
}

/// The heights of a slab that the norm asks for, over the project's zero.
struct Heights {
    top: f64,
    /// The top of its load-bearing layer.
    structure: f64,
    /// The underside of its waterproofing, one with a load-bearing layer
    /// under it.
    damp: Option<f64>,
    bottom: f64,
}

fn heights(model: &Model, s: &Slab) -> Heights {
    let top = s.top(members::elevation(model, s.level));
    let bottom = top - s.thickness;
    let mut out = Heights {
        top,
        structure: top,
        damp: None,
        bottom,
    };
    let Some(ElementKind::Assembly(a)) = s.assembly.and_then(|a| model.get(a)).map(|e| &e.kind)
    else {
        return out;
    };
    let Some(first) = a
        .layers
        .iter()
        .position(|l| l.function == LayerFunction::Structure)
    else {
        return out;
    };
    let under = |n: usize| top - a.layers[..n].iter().map(|l| l.thickness).sum::<f64>();
    out.structure = under(first);
    let last = a
        .layers
        .iter()
        .rposition(|l| l.function == LayerFunction::Structure)
        .unwrap_or(first);
    out.damp = a.layers[..last]
        .iter()
        .rposition(|l| l.function == LayerFunction::Membrane)
        .map(|i| under(i + 1));
    out
}

fn area(p: &[DVec2]) -> f64 {
    signed_area2(p).abs() / 2.0
}

/// How much of `outline` lies on `fp`, 0 to 1, by a sample of points.
fn share(outline: &[DVec2], fp: &Footprint) -> f64 {
    let (lo, hi) = outline.iter().fold(
        (DVec2::splat(f64::MAX), DVec2::splat(f64::MIN)),
        |(lo, hi), p| (lo.min(*p), hi.max(*p)),
    );
    let (mut all, mut on) = (0, 0);
    for j in 0..12 {
        for i in 0..12 {
            let p = lo + (hi - lo) * DVec2::new(i as f64 + 0.5, j as f64 + 0.5) / 12.0;
            if contains(outline, p) {
                all += 1;
                on += usize::from(fp.contains(p));
            }
        }
    }
    on as f64 / all.max(1) as f64
}

/// A mean of (value, weight) pairs; none without weight.
fn mean(v: impl IntoIterator<Item = (f64, f64)>) -> Option<f64> {
    let (s, w) = v
        .into_iter()
        .fold((0.0, 0.0), |(s, w), (x, y)| (s + x * y, w + y));
    (w > 1e-9).then_some(s / w)
}

/// The finished ground: the terrains with their platforms.
struct Finished(Vec<Ground>);

impl Finished {
    fn of(model: &Model) -> Finished {
        Finished(
            model
                .iter()
                .filter_map(|e| match &e.kind {
                    ElementKind::Site(s) => {
                        let mut s = s.clone();
                        if let Some(edited) = creabim_core::earthworks::edited_points(model, &s) {
                            if let SiteForm::Terrain { points, .. } = &mut s.form {
                                *points = edited;
                            }
                        }
                        Ground::of(model, &s)
                    }
                    _ => None,
                })
                .collect(),
        )
    }

    fn at(&self, p: DVec2) -> Option<f64> {
        self.0.iter().filter_map(|g| g.at(p)).max_by(f64::total_cmp)
    }

    fn over(&self, ps: impl IntoIterator<Item = DVec2>) -> Option<f64> {
        mean(ps.into_iter().filter_map(|p| Some((self.at(p)?, 1.0))))
    }
}

/// The volume of `m` below `z`, for a body of one section all its height.
fn volume_below(m: &TriMesh, z: f64) -> f64 {
    let p = |i: u32| {
        let q = m.positions[i as usize];
        DVec3::new(q[0] as f64, q[1] as f64, q[2] as f64)
    };
    let v = m
        .indices
        .chunks_exact(3)
        .map(|t| p(t[0]).dot(p(t[1]).cross(p(t[2]))) / 6.0)
        .sum::<f64>()
        .abs();
    let (lo, hi) = m
        .positions
        .iter()
        .fold((f64::MAX, f64::MIN), |(lo, hi), q| {
            (lo.min(q[2] as f64), hi.max(q[2] as f64))
        });
    if hi - lo < 1e-9 {
        return 0.0;
    }
    v * ((z - lo) / (hi - lo)).clamp(0.0, 1.0)
}

struct Storey {
    id: ElementId,
    level: Level,
    print: Footprint,
    /// What its walls reach (its columns, for an open building).
    crown: f64,
}

/// The storeys of a walled building from the lowest up, and whether each
/// lies below ground. A level is a storey when it has rooms; one without
/// (the footings' level with its plinth walls, a loft, a flat roof's
/// parapet) only where the model has no rooms at all to go by, or, above
/// ground, where no roof covers it and its walls are a room high.
fn storeys(model: &Model) -> Vec<Storey> {
    let rooms: HashSet<ElementId> = model
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::Room(r) => Some(r.level),
            _ => None,
        })
        .collect();
    let roofed = model.iter().any(|e| matches!(e.kind, ElementKind::Roof(_)));
    let mut out: Vec<Storey> = vec![];
    for (id, _, level) in levels::sorted(model) {
        let walls: Vec<&Wall> = model
            .iter()
            .filter_map(|e| match &e.kind {
                ElementKind::Wall(w) if w.level == id => Some(w),
                _ => None,
            })
            .collect();
        let crown = walls
            .iter()
            .map(|w| level.elevation + w.base_offset + w.height)
            .fold(f64::MIN, f64::max);
        let above = room::storey_number(model, id) >= 1;
        // the ground floor stays a storey before its rooms are put in
        let first = above && !out.iter().any(|s| room::storey_number(model, s.id) >= 1);
        let high = walls.iter().any(|w| w.height >= OVERHEAD);
        let counts =
            rooms.contains(&id) || high && (rooms.is_empty() || (above && (first || !roofed)));
        if !counts {
            continue;
        }
        if let Some(print) = Footprint::of(&walls) {
            out.push(Storey {
                id,
                level,
                print,
                crown,
            });
        }
    }
    out
}

/// The plane bounding the foundations under `print`, whose floor is at
/// `level`: the waterproofing, else the underside of the floor, else the
/// finished ground, else the level itself.
fn foundation_plane(model: &Model, level: ElementId, print: &Footprint, ground: &Finished) -> f64 {
    let z = members::elevation(model, level);
    let floors = model.iter().filter_map(|e| match &e.kind {
        ElementKind::Slab(s)
            if s.level == level
                && (s.top(z) - z).abs() < 1.0
                && !creabim_core::baseplate::is_base_plate(model, s) =>
        {
            let h = heights(model, s);
            let o = s.outline();
            Some((h.damp.unwrap_or(h.bottom), area(&o) * share(&o, print)))
        }
        _ => None,
    });
    let paved = model.iter().filter_map(|e| match &e.kind {
        ElementKind::Site(s) => match &s.form {
            SiteForm::Area {
                boundary,
                top,
                thickness,
                ..
            } => {
                let base = members::elevation(model, s.level);
                Some((
                    base + top - thickness,
                    area(boundary) * share(boundary, print),
                ))
            }
            _ => None,
        },
        _ => None,
    });
    mean(floors)
        .or_else(|| mean(paved))
        .or_else(|| {
            let n = print.cells().count();
            ground.over(print.cells().step_by((n / 100).max(1)))
        })
        .unwrap_or(z)
}

/// Oz: the footings, and what of the load-bearing walls and slabs lies
/// under the plane bounding the foundations.
fn foundations(
    model: &Model,
    scene: &[SceneItem],
    lowest: &Storey,
    plane: f64,
    built: &HashSet<ElementId>,
) -> f64 {
    let z = lowest.level.elevation;
    let bears = |it: &SceneItem| {
        it.layer
            .is_none_or(|l| l.function == LayerFunction::Structure)
    };
    scene
        .iter()
        .filter(|it| !it.ghost)
        .map(|it| match model.get(it.id).map(|e| &e.kind) {
            Some(ElementKind::Footing(_)) => volume_below(&it.mesh, f64::MAX),
            // plinth walls on the footings
            Some(ElementKind::Wall(w))
                if bears(it)
                    && !built.contains(&w.level)
                    && members::elevation(model, w.level) < z - 1e-6 =>
            {
                volume_below(&it.mesh, plane)
            }
            Some(ElementKind::Slab(s))
                if bears(it)
                    && (s.level == lowest.id || members::elevation(model, s.level) < z - 1e-6)
                    && !creabim_core::baseplate::is_base_plate(model, s)
                    && share(&s.outline(), &lowest.print) > 0.5 =>
            {
                volume_below(&it.mesh, plane)
            }
            _ => 0.0,
        })
        .sum()
}

/// What covers a storey from above: over every square of its print the
/// height of the cover's outer face, and the plane where the roofing
/// starts.
struct Cover {
    top: Vec<f32>,
    plane: Option<f64>,
}

fn cover(model: &Model, scene: &[SceneItem], s: &Storey, last: bool) -> Cover {
    let g = s.print.grid();
    let g = Grid {
        lo: g.0,
        cell: g.1,
        nx: g.2,
        ny: g.3,
    };
    let floor = s.level.elevation;
    let mut top = vec![f32::NEG_INFINITY; g.len()];
    let mut over: Vec<ElementId> = vec![];
    for it in scene {
        if !it.ghost && is_cover(model, it.id, floor) && !over.contains(&it.id) {
            over.push(it.id);
        }
    }
    for id in &over {
        // a lower roof beside a higher storey is its own cover, not the
        // main roof's eaves over it
        let mut one = vec![f32::NEG_INFINITY; if last { 0 } else { g.len() }];
        for it in scene.iter().filter(|it| it.id == *id && !it.ghost) {
            g.raise(&it.mesh, if last { &mut top } else { &mut one });
        }
        for (t, o) in top.iter_mut().zip(&one) {
            if o.is_finite() && (!t.is_finite() || o < t) {
                *t = *o;
            }
        }
    }
    // roof windows and shafts are not taken off: a hole in a row takes
    // the height beside it
    for j in 0..g.ny {
        let row = j * g.nx..(j + 1) * g.nx;
        let Some(end) = row.clone().rev().find(|k| top[*k].is_finite()) else {
            continue;
        };
        let mut before = None;
        for t in &mut top[row.start..=end] {
            if t.is_finite() {
                before = Some(*t);
            } else if let Some(h) = before {
                *t = h;
            }
        }
    }
    let slabs = model.iter().filter_map(|e| match &e.kind {
        ElementKind::Slab(x) if is_cover(model, e.id, floor) => {
            let h = heights(model, x);
            let o = x.outline();
            // the ceiling of this storey, not of one higher up
            (h.bottom - floor < 1.5 * s.level.height.max(2.0))
                .then(|| (h.structure, area(&o) * share(&o, &s.print)))
        }
        _ => None,
    });
    let hung = model.iter().filter_map(|e| match &e.kind {
        ElementKind::Ceiling(c) if c.level == s.id => {
            let a = match c.room.filter(|_| c.boundary.is_empty()) {
                Some(r) => match &model.get(r)?.kind {
                    ElementKind::Room(x) => room::bare_area(model, x, &room::shape(model, r)?),
                    _ => return None,
                },
                None => area(&c.boundary),
            };
            Some((floor + c.height, a))
        }
        _ => None,
    });
    Cover {
        top,
        plane: mean(slabs).or_else(|| mean(hung)),
    }
}

/// Is `id` a roof, or a slab overhead, for a storey with its floor at
/// `floor`?
pub(crate) fn is_cover(model: &Model, id: ElementId, floor: f64) -> bool {
    match model.get(id).map(|e| &e.kind) {
        Some(ElementKind::Roof(_)) => true,
        Some(ElementKind::Slab(s)) => {
            s.top(members::elevation(model, s.level)) - s.thickness > floor + OVERHEAD
        }
        _ => false,
    }
}

/// The building's enclosed volume by STN 73 4055.
pub fn cubature(model: &Model) -> Cubature {
    let open: Option<OpenPrint> = crate::summary::open_print(model);
    let mut c = Cubature::default();
    let list: Vec<Storey> = match &open {
        Some(o) => {
            let Some(print) = Footprint::of_open(o) else {
                return c;
            };
            let Some(level) = model.level(o.level) else {
                return c;
            };
            vec![Storey {
                id: o.level,
                level: level.clone(),
                print,
                crown: o.crown,
            }]
        }
        None => storeys(model),
    };
    let Some(lowest) = list.first() else {
        return c;
    };
    let scene = crate::scene::shared_scene(model);
    let ground = Finished::of(model);
    let built: HashSet<ElementId> = list.iter().map(|s| s.id).collect();
    let first_up = list
        .iter()
        .position(|s| room::storey_number(model, s.id) >= 1)
        .unwrap_or(0);
    let plane = foundation_plane(model, lowest.id, &lowest.print, &ground);
    let plane_up = if first_up == 0 {
        plane
    } else {
        foundation_plane(model, list[first_up].id, &list[first_up].print, &ground)
    };
    c.foundations = foundations(model, &scene, lowest, plane, &built);

    // the top of the load-bearing floor under each storey, and its underside
    let floors: Vec<(f64, f64)> = list
        .iter()
        .map(|s| {
            let of = |pick: fn(&Heights) -> f64| {
                mean(model.iter().filter_map(|e| match &e.kind {
                    ElementKind::Slab(x) if x.level == s.id => {
                        let o = x.outline();
                        let h = heights(model, x);
                        ((h.top - s.level.elevation).abs() < 1.0)
                            .then(|| (pick(&h), area(&o) * share(&o, &s.print)))
                    }
                    _ => None,
                }))
                .unwrap_or(s.level.elevation)
            };
            (of(|h| h.structure), of(|h| h.bottom))
        })
        .collect();

    for (i, s) in list.iter().enumerate() {
        let over = cover(model, &scene, s, i + 1 == list.len());
        let (mut main, mut roofing) = (0.0, 0.0);
        for (k, p) in s.print.indexed() {
            let bottom = if i == 0 {
                plane
            } else if list[i - 1].print.contains(p) {
                floors[i].0
            } else if i == first_up {
                plane_up
            } else {
                floors[i].1
            };
            if list.get(i + 1).is_some_and(|n| n.print.contains(p)) {
                main += (floors[i + 1].0 - bottom).max(0.0);
                continue;
            }
            let top = over.top[k] as f64;
            if top.is_finite() && top > s.level.elevation + OVERHEAD {
                let split = over.plane.unwrap_or(f64::INFINITY).min(top);
                main += (split - bottom).max(0.0);
                roofing += top - split.max(bottom);
            } else {
                let crown = floors.get(i + 1).map_or(s.crown, |f| f.0);
                main += (crown - bottom).max(0.0);
            }
        }
        // the squares' area, set right to the exact one where it is known
        let unit = match &open {
            Some(o) => o.area() / s.print.indexed().count().max(1) as f64,
            None => s.print.cell_area(),
        };
        if i < first_up {
            c.lower += main * unit;
        } else {
            c.upper += main * unit;
        }
        c.roofing += roofing * unit;
    }
    c.extras = extras(model, &scene, &list[first_up..], open.is_some(), &ground);
    c
}

/// The partial volumes beside the storeys above ground.
fn extras(
    model: &Model,
    scene: &[SceneItem],
    list: &[Storey],
    open: bool,
    ground: &Finished,
) -> Vec<(Extra, f64)> {
    let first = &list[0];
    let zero = first.level.elevation;
    // the plan the building and what may stick out of it take up
    let mut outlines: Vec<Vec<DVec2>> = vec![];
    for e in model.iter() {
        match &e.kind {
            ElementKind::Roof(r) => outlines.push(r.eave_outline()),
            ElementKind::Slab(s) => outlines.push(s.outline()),
            ElementKind::Stair(s) => outlines.extend(s.flight_outlines(s.rise(model))),
            _ => {}
        }
    }
    let (mut lo, mut hi) = first.print.bounds();
    for s in list {
        let b = s.print.bounds();
        (lo, hi) = (lo.min(b.0), hi.max(b.1));
    }
    // only what lies by the building: a shed across the plot is its own
    let (near_lo, near_hi) = (lo - 0.5, hi + 0.5);
    for o in &outlines {
        let (a, b) = o.iter().fold(
            (DVec2::splat(f64::MAX), DVec2::splat(f64::MIN)),
            |(a, b), p| (a.min(*p), b.max(*p)),
        );
        if a.cmple(near_hi).all() && b.cmpge(near_lo).all() {
            (lo, hi) = (lo.min(a), hi.max(b));
        }
    }
    let (lo, hi) = (lo - 0.2, hi + 0.2);
    let cell = ((hi - lo).max_element() / 1200.0).max(0.02);
    let g = Grid {
        lo,
        cell,
        nx: ((hi.x - lo.x) / cell).ceil() as usize,
        ny: ((hi.y - lo.y) / cell).ceil() as usize,
    };
    let unit = cell * cell;
    let main: Vec<bool> = (0..g.len())
        .map(|k| list.iter().any(|s| s.print.contains(g.at(k))))
        .collect();
    let ground_of = |cells: &[usize]| {
        ground
            .over(
                cells
                    .iter()
                    .step_by((cells.len() / 60).max(1))
                    .map(|k| g.at(*k)),
            )
            .unwrap_or(zero)
    };
    let within = |o: &[DVec2]| -> Vec<usize> {
        let (a, b) = o.iter().fold(
            (DVec2::splat(f64::MAX), DVec2::splat(f64::MIN)),
            |(a, b), p| (a.min(*p), b.max(*p)),
        );
        let ix = |x: f64, n: usize| (x / cell).floor().clamp(0.0, n as f64) as usize;
        let mut out = vec![];
        for j in ix(a.y - lo.y, g.ny)..ix(b.y - lo.y + cell, g.ny) {
            for i in ix(a.x - lo.x, g.nx)..ix(b.x - lo.x + cell, g.nx) {
                let k = j * g.nx + i;
                if contains(o, g.at(k)) {
                    out.push(k);
                }
            }
        }
        out
    };
    let mut covers = vec![f32::NEG_INFINITY; g.len()];
    for it in scene {
        if !it.ghost && is_cover(model, it.id, zero) {
            g.raise(&it.mesh, &mut covers);
        }
    }
    let mut out = vec![];
    let mut put = |what: Extra, v: f64| {
        if v > 5e-3 {
            out.push((what, v));
        }
    };
    let mut taken = main.clone();
    let from_main = g.distances(&main);

    // porches: from the building to the outer faces of their columns,
    // under a roof that reaches the building
    let mut porches = 0.0;
    if !open {
        for part in porch_outlines(model, first, &g, &main) {
            let cells: Vec<usize> = within(&part)
                .into_iter()
                .filter(|k| !taken[*k] && covers[*k].is_finite())
                .collect();
            let z = ground_of(&cells);
            for k in cells {
                taken[k] = true;
                porches += (covers[k] as f64 - z).max(0.0) * unit;
            }
        }
    }

    let porch = taken.clone();

    // roof edges reaching out more than 1 m
    let from_body = g.distances(&taken);
    let mut canopies = 0.0;
    for e in model.iter() {
        let ElementKind::Roof(r) = &e.kind else {
            continue;
        };
        let o = r.eave_outline();
        let cells = within(&o);
        if !cells.iter().any(|k| taken[*k]) {
            continue;
        }
        let far = |p: DVec2| {
            let q = ((p - lo) / cell).floor().max(DVec2::ZERO);
            let (i, j) = ((q.x as usize).min(g.nx - 1), (q.y as usize).min(g.ny - 1));
            from_body[j * g.nx + i].0
        };
        let edges: Vec<(DVec2, DVec2, bool)> = (0..o.len())
            .map(|i| {
                let (a, b) = (o[i], o[(i + 1) % o.len()]);
                let reach = (1..20)
                    .map(|n| far(a.lerp(b, n as f64 / 20.0)))
                    .fold(f64::MAX, f64::min);
                (a, b, reach > 1.0 + cell)
            })
            .collect();
        if !edges.iter().any(|e| e.2) {
            continue;
        }
        let cells: Vec<usize> = cells.into_iter().filter(|k| !taken[*k]).collect();
        let z = ground_of(&cells);
        for k in cells {
            let p = g.at(k);
            // straight out from the building through the square to the eave
            let (reach, foot) = from_body[k];
            let out = (p - g.at(foot)).normalize_or_zero();
            let (d, long) = edges
                .iter()
                .filter_map(|(a, b, long)| {
                    let den = out.perp_dot(*b - *a);
                    if den.abs() < 1e-9 {
                        return None;
                    }
                    let t = (*a - p).perp_dot(*b - *a) / den;
                    let u = (*a - p).perp_dot(out) / den;
                    (t >= -1e-9 && (-1e-6..=1.0 + 1e-6).contains(&u)).then_some((t, *long))
                })
                .fold((f64::MAX, false), |m, x| if x.0 < m.0 { x } else { m });
            if !long || !covers[k].is_finite() {
                continue;
            }
            // the side face leans from the eave to the wall's foot
            // (fig. 14 to 17 and 19)
            let h = covers[k] as f64 - z;
            canopies += (h * (1.0 - reach / (reach + d).max(1e-9))).max(0.0) * unit;
            taken[k] = true;
        }
    }

    // slabs outside: balconies on the storeys above, terraces at the ground
    let (mut balconies, mut terraces) = (0.0, 0.0);
    for e in model.iter() {
        let ElementKind::Slab(s) = &e.kind else {
            continue;
        };
        if creabim_core::baseplate::is_base_plate(model, s) {
            continue;
        }
        let Some(i) = list.iter().position(|x| x.id == s.level) else {
            continue;
        };
        let cells: Vec<usize> = within(&s.outline())
            .into_iter()
            .filter(|k| !(if i > 0 { porch[*k] } else { taken[*k] }))
            .filter(|k| {
                let p = g.at(*k);
                !list[..=i].iter().any(|x| x.print.contains(p))
                    && !s.holes.iter().any(|h| contains(h, p))
            })
            .collect();
        let (near, reach) = cells.iter().fold((f64::MAX, 0.0f64), |(a, b), k| {
            (a.min(from_main[*k].0), b.max(from_main[*k].0))
        });
        if near > 0.1 {
            continue;
        }
        if i > 0 {
            if reach > 0.5 {
                balconies += cells.len() as f64 * unit;
            }
        } else if reach > 0.05 {
            let h = heights(model, s).top - ground_of(&cells);
            terraces += h.max(0.0) * cells.len() as f64 * unit;
            for k in cells {
                taken[k] = true;
            }
        }
    }

    // steps and ramps outside, down to the ground
    let (mut steps, mut ramps) = (0.0, 0.0);
    for e in model.iter() {
        let ElementKind::Stair(s) = &e.kind else {
            continue;
        };
        let counts = if s.ramp.is_some() {
            s.width > 0.5
        } else {
            s.layout(s.rise(model)).risers > 3
        };
        if !counts {
            continue;
        }
        let mut tops = vec![f32::NEG_INFINITY; g.len()];
        for it in scene.iter().filter(|it| it.id == e.id && !it.ghost) {
            g.raise(&it.mesh, &mut tops);
        }
        let all: Vec<usize> = (0..g.len()).filter(|k| tops[*k].is_finite()).collect();
        let cells: Vec<usize> = all.iter().copied().filter(|k| !taken[*k]).collect();
        // a stair inside, or one standing by itself on the plot
        if cells.len() * 2 < all.len()
            || cells
                .iter()
                .map(|k| from_main[*k].0)
                .fold(f64::MAX, f64::min)
                > 1.0
        {
            continue;
        }
        let z = ground_of(&cells);
        let v: f64 = cells
            .iter()
            .map(|k| (tops[*k] as f64 - z).max(0.0) * unit)
            .sum();
        if s.ramp.is_some() {
            ramps += v;
        } else {
            steps += v;
        }
    }
    put(Extra::Balconies, balconies);
    put(Extra::Canopies, canopies);
    put(Extra::Porches, porches);
    put(Extra::Terraces, terraces);
    put(Extra::Steps, steps);
    put(Extra::Ramps, ramps);
    out
}

/// The plan of the porches of a walled building: its columns standing
/// outside, those that see each other past the walls together, joined to
/// the nearest points of the building.
fn porch_outlines(model: &Model, first: &Storey, g: &Grid, main: &[bool]) -> Vec<Vec<DVec2>> {
    let z = first.level.elevation + 1.0;
    let mut posts: Vec<(DVec2, Vec<DVec2>)> = vec![];
    for e in model.iter() {
        let ElementKind::Column(c) = &e.kind else {
            continue;
        };
        let (a, b) = c.span(model);
        if a < z && b > z && !first.print.contains(c.position) {
            posts.push((c.position, c.outline()));
        }
    }
    let inside = |p: DVec2| first.print.contains(p);
    let mut groups: Vec<Vec<(DVec2, Vec<DVec2>)>> = vec![];
    for post in posts {
        let sees = |g: &Vec<(DVec2, Vec<DVec2>)>| {
            g.iter()
                .any(|(q, _)| !(0..=100).any(|n| inside(q.lerp(post.0, n as f64 / 100.0))))
        };
        let (with, mut rest): (Vec<_>, Vec<_>) = groups.into_iter().partition(sees);
        let mut one: Vec<_> = with.into_iter().flatten().collect();
        one.push(post);
        rest.push(one);
        groups = rest;
    }
    let edge: Vec<DVec2> = (0..g.len())
        .filter(|k| {
            let (i, j) = (k % g.nx, k / g.nx);
            main[*k]
                && (i == 0
                    || j == 0
                    || i + 1 == g.nx
                    || j + 1 == g.ny
                    || !main[k - 1]
                    || !main[k + 1]
                    || !main[k - g.nx]
                    || !main[k + g.nx])
        })
        .map(|k| g.at(k))
        .collect();
    groups
        .into_iter()
        .filter_map(|group| {
            let mut pts: Vec<DVec2> = vec![];
            for p in group.iter().flat_map(|c| &c.1) {
                let near = edge
                    .iter()
                    .min_by(|a, b| a.distance_squared(*p).total_cmp(&b.distance_squared(*p)))?;
                pts.push(*p);
                pts.push(*near);
            }
            // a roof over it that reaches the building, else a shelter of
            // its own (cl. 8)
            let joined = model.iter().any(|e| {
                let o = match &e.kind {
                    ElementKind::Roof(r) => r.eave_outline(),
                    ElementKind::Slab(s) if is_cover(model, e.id, first.level.elevation) => {
                        s.outline()
                    }
                    _ => return false,
                };
                group.iter().any(|c| contains(&o, c.0)) && edge.iter().any(|p| contains(&o, *p))
            });
            let h = creabim_core::objects::hull(&pts);
            (joined && h.len() > 2).then_some(h)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use creabim_core::{Column, Element, Footing, Profile, Roof, RoofShape};

    fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Vec<DVec2> {
        vec![
            DVec2::new(x0, y0),
            DVec2::new(x1, y0),
            DVec2::new(x1, y1),
            DVec2::new(x0, y1),
        ]
    }

    fn level(name: &str, elevation: f64) -> Element {
        let height = 3.0;
        Element::new(name, ElementKind::Level(Level { elevation, height }))
    }

    /// Four walls `t` thick, `h` high, 10 x 8 m over their outer faces.
    fn walls(id: ElementId, h: f64, base: f64) -> Vec<Element> {
        let c = rect(0.2, 0.2, 9.8, 7.8);
        (0..4)
            .map(|i| {
                let mut w = Wall::new(id, c[i], c[(i + 1) % 4], 0.4, h);
                w.base_offset = base;
                Element::new("Wall", ElementKind::Wall(w))
            })
            .collect()
    }

    fn slab(id: ElementId, o: Vec<DVec2>, top: f64, t: f64) -> Element {
        let mut s = Slab::new(id, o, t);
        s.top_offset = top;
        Element::new("Slab", ElementKind::Slab(s))
    }

    /// A flat roof with its outer face `top` over the level.
    fn roof(id: ElementId, o: Vec<DVec2>, top: f64) -> Element {
        let mut r = Roof::new(id, o, RoofShape::Flat);
        r.overhang = 0.0;
        r.thickness = 0.2;
        r.base_offset = top - 0.2;
        Element::new("Roof", ElementKind::Roof(r))
    }

    fn near(a: f64, b: f64) -> bool {
        (a - b).abs() < 0.01 * b.abs().max(1.0)
    }

    fn of(all: Vec<Element>) -> Cubature {
        cubature(&Model::from_elements(all).unwrap())
    }

    #[test]
    fn a_house_without_a_cellar_has_no_lower_part_and_its_parapet_does_not_count() {
        let l = level("1. NP", 0.0);
        let f = level("Zaklady", -1.2);
        let (id, low) = (l.id, f.id);
        // walls 4 m high round a roof 3.3 m up: 0.7 m of parapet
        let mut all = vec![l, f];
        all.extend(walls(id, 4.0, 0.0));
        all.extend(walls(low, 0.6, 0.4));
        all.push(slab(id, rect(0.4, 0.4, 9.6, 7.6), 0.0, 0.3));
        all.push(roof(id, rect(0.4, 0.4, 9.6, 7.6), 3.3));
        let c = of(all);
        assert_eq!(c.lower, 0.0, "{c:?}");
        assert!(c.extras.is_empty(), "{c:?}");
        // the plinth walls below the floor's underside
        let ring = 10.0 * 8.0 - 9.2 * 7.2;
        assert!(near(c.foundations, ring * 0.5), "{c:?}");
        // the walls' own squares take the roof's height only inside it
        let inner = 9.2 * 7.2 * 3.6;
        assert!(c.upper + c.roofing > inner && c.upper + c.roofing < 80.0 * 4.3);
    }

    #[test]
    fn a_cellar_is_the_lower_part_and_a_ceiling_starts_the_roofing() {
        let a = level("1. PP", -3.0);
        let b = level("1. NP", 0.0);
        let r = level("Strecha", 3.0);
        let (ia, ib, ir) = (a.id, b.id, r.id);
        let mut all = vec![a, b, r];
        all.extend(walls(ia, 3.0, 0.0));
        all.extend(walls(ib, 3.0, 0.0));
        let whole = rect(0.0, 0.0, 10.0, 8.0);
        all.push(slab(ia, whole.clone(), 0.0, 0.2));
        all.push(slab(ib, whole.clone(), 0.0, 0.2));
        all.push(slab(ir, whole.clone(), 0.0, 0.2));
        all.push(roof(ir, whole, 0.5));
        let c = of(all);
        assert!(near(c.lower, 80.0 * 3.2), "{c:?}");
        assert!(near(c.upper, 80.0 * 3.0), "{c:?}");
        assert!(near(c.roofing, 80.0 * 0.5), "{c:?}");
    }

    #[test]
    fn a_shelter_on_columns_goes_from_its_paving_to_the_top_of_its_roof() {
        let l = level("1. NP", 0.0);
        let id = l.id;
        let mut all = vec![l];
        for (x, y) in [(0.0, 0.0), (8.0, 0.0), (8.0, 3.5), (0.0, 3.5)] {
            let at = DVec2::new(x, y);
            let size = Profile::Rectangle {
                width: 0.08,
                depth: 0.08,
            };
            let mut c = Column::new(id, at, size);
            c.height = Some(2.4);
            all.push(Element::new("Post", ElementKind::Column(c)));
            let mut f = Footing::pad(id, at);
            (f.width, f.length, f.thickness) = (0.5, 0.5, 0.8);
            f.base_offset = Some(-1.0);
            all.push(Element::new("Pad", ElementKind::Footing(f)));
        }
        all.push(roof(id, rect(-0.1, -0.1, 8.1, 3.6), 2.6));
        let c = of(all.clone());
        let built = 8.08 * 3.58;
        assert!(near(c.upper, built * 2.6), "{c:?}");
        assert!(near(c.foundations, 4.0 * 0.2), "{c:?}");
        assert_eq!((c.lower, c.roofing), (0.0, 0.0));
        assert!(c.extras.is_empty(), "{c:?}");
        // its floor is paving 0.1 m thick
        all.push(Element::new(
            "Paving",
            ElementKind::Site(creabim_core::site::Site::area(
                id,
                rect(-1.0, -1.0, 9.0, 4.5),
                0.1,
                Default::default(),
            )),
        ));
        assert!(near(of(all).upper, built * 2.7));
    }

    #[test]
    fn what_stands_out_of_the_house_is_a_partial_volume() {
        let base = || {
            let l = level("1. NP", 0.0);
            let u = level("2. NP", 3.0);
            let (id, up) = (l.id, u.id);
            let mut all = vec![l, u];
            all.extend(walls(id, 3.0, 0.0));
            all.extend(walls(up, 3.0, 0.0));
            all.push(slab(up, rect(0.0, 0.0, 10.0, 8.0), 0.0, 0.2));
            (all, id, up)
        };
        let get =
            |c: &Cubature, what: Extra| c.extras.iter().find(|e| e.0 == what).map_or(0.0, |e| e.1);
        // a roof 6 m up, 2 m past one side and 0.8 m past the other: only
        // the first counts, a triangle in section
        let (mut all, _, up) = base();
        all.push(roof(up, rect(-0.8, 0.0, 12.0, 8.0), 3.0));
        let c = of(all);
        assert!(
            near(get(&c, Extra::Canopies), 0.5 * 2.0 * 6.0 * 8.0),
            "{c:?}"
        );
        assert_eq!(c.extras.len(), 1, "{c:?}");
        // balconies 1.2 and 0.4 m out
        let (mut all, _, up) = base();
        all.push(slab(up, rect(2.0, -1.2, 5.0, 0.0), 0.0, 0.2));
        all.push(slab(up, rect(6.0, -0.4, 9.0, 0.0), 0.0, 0.2));
        let c = of(all);
        assert!(near(get(&c, Extra::Balconies), 3.0 * 1.2), "{c:?}");
        // a porch on two columns under its own roof, and a terrace 0.5 m
        // up; a shed on the plot is no part of the house
        let (mut all, id, _) = base();
        let size = Profile::Rectangle {
            width: 0.2,
            depth: 0.2,
        };
        for (x, y) in [
            (2.1, -1.9),
            (4.9, -1.9),
            (30.0, 0.0),
            (33.0, 0.0),
            (33.0, 3.0),
        ] {
            let mut c = Column::new(id, DVec2::new(x, y), size);
            c.height = Some(2.5);
            all.push(Element::new("Post", ElementKind::Column(c)));
        }
        all.push(roof(id, rect(2.0, -2.0, 5.0, 0.1), 2.7));
        all.push(roof(id, rect(29.0, -1.0, 34.0, 4.0), 2.7));
        all.push(slab(id, rect(10.0, 2.0, 12.0, 6.0), 0.5, 0.2));
        let c = of(all);
        assert!(near(get(&c, Extra::Porches), 3.0 * 2.0 * 2.7), "{c:?}");
        assert!(near(get(&c, Extra::Terraces), 2.0 * 4.0 * 0.5), "{c:?}");
        assert_eq!(c.extras.len(), 2, "{c:?}");
        assert!(near(c.total(), c.basic() + c.partial()));
    }

    #[test]
    fn outside_steps_count_from_four_risers_and_ramps_when_wide() {
        let run = |height: f64, width: f64, ramp: Option<f64>| {
            let l = level("1. NP", 0.0);
            let id = l.id;
            let mut all = vec![l];
            all.extend(walls(id, 3.0, 0.0));
            let mut s = creabim_core::Stair::new(id, DVec2::new(5.0, -2.0), 90.0);
            s.height = Some(height);
            s.max_riser = 0.17;
            s.width = width;
            s.ramp = ramp;
            all.push(Element::new("Steps", ElementKind::Stair(s)));
            of(all)
        };
        let c = run(0.9, 1.2, None);
        assert_eq!(c.extras.len(), 1, "{c:?}");
        assert_eq!(c.extras[0].0, Extra::Steps);
        assert!(
            c.extras[0].1 > 0.3 && c.extras[0].1 < 1.2 * 2.0 * 0.9,
            "{c:?}"
        );
        assert!(run(0.45, 1.2, None).extras.is_empty());
        assert_eq!(run(0.2, 1.2, Some(0.1)).extras[0].0, Extra::Ramps);
        assert!(run(0.2, 0.4, Some(0.1)).extras.is_empty());
    }

    /// The row and column passes give the true distance.
    #[test]
    fn distances_are_exact() {
        let g = Grid {
            lo: DVec2::ZERO,
            cell: 0.5,
            nx: 9,
            ny: 7,
        };
        let mut mask = vec![false; g.len()];
        mask[2 * 9 + 3] = true;
        mask[6 * 9 + 8] = true;
        let d = g.distances(&mask);
        for (k, (far, from)) in d.into_iter().enumerate() {
            let want = [2 * 9 + 3, 6 * 9 + 8]
                .iter()
                .map(|m| g.at(*m).distance(g.at(k)))
                .fold(f64::MAX, f64::min);
            assert!((far - want).abs() < 1e-9);
            assert!((g.at(from).distance(g.at(k)) - want).abs() < 1e-9);
        }
    }
}
