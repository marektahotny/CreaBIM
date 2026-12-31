//! A fence's bodies and its plan: the posts and walls cut or seen from
//! above, the gates open with their swing or the way they slide, the
//! footings under the ground thin dashed. The gates' plan symbols are after
//! Lapin BIM's Gates.cs (MIT License, Copyright (c) 2026 Ciuntuc BIM
//! Studio S.R.L.).

use crate::plan::{Pen, PlanItem};
use crate::scene::LayerPart;
use crate::TriMesh;
use creabim_core::fence::{
    Fence, FenceInfill, FenceLayout, FencePart, FenceShape, GateKind, GatePlace,
};
use creabim_core::{polygon, Element, ElementId, ElementKind, Hatch, Model};
use glam::{DVec2, DVec3};

/// The colour of a part where the fence has no material for it.
pub fn color(f: &Fence, part: FencePart) -> [f32; 3] {
    match part {
        FencePart::Post | FencePart::Mesh | FencePart::Leaf => f.color.rgb(),
        FencePart::Concrete => [0.70, 0.70, 0.68],
        FencePart::Blocks => [0.74, 0.72, 0.68],
        FencePart::Plate => [0.58, 0.57, 0.55],
        FencePart::Boards => [0.56, 0.41, 0.28],
        FencePart::Motor => [0.20, 0.21, 0.22],
        FencePart::Footing => [0.66, 0.66, 0.64],
    }
}

/// Is it a part the fence's own material is for?
pub fn takes_material(part: FencePart) -> bool {
    matches!(
        part,
        FencePart::Concrete | FencePart::Blocks | FencePart::Boards
    )
}

/// How a part is hatched where it is cut and has no material.
fn hatch(part: FencePart) -> Hatch {
    match part {
        FencePart::Concrete => Hatch::Reinforced,
        FencePart::Blocks => Hatch::FormBlock,
        FencePart::Plate | FencePart::Footing => Hatch::Concrete,
        FencePart::Boards => Hatch::Timber,
        FencePart::Post | FencePart::Mesh | FencePart::Leaf | FencePart::Motor => Hatch::Solid,
    }
}

/// Where a fence's parts start among the layers of the scene's items, far
/// past any build-up's.
const LAYERS: usize = usize::MAX - 100;

/// A part as a layer of its fence, a piece of its own in a section.
pub fn layer(f: &Fence, part: FencePart) -> LayerPart {
    let i = FencePart::ALL.iter().position(|p| *p == part).unwrap_or(0);
    LayerPart {
        index: LAYERS + i,
        material: f.material.filter(|_| takes_material(part)),
        function: creabim_core::LayerFunction::Structure,
        core: false,
        // what stands in another cuts it: a post its footing
        priority: match part {
            FencePart::Footing => 3,
            FencePart::Blocks | FencePart::Plate => 2,
            FencePart::Concrete => 1,
            _ => 0,
        },
    }
}

/// The part of fence `id` a layer is.
pub(crate) fn part_of(model: &Model, id: ElementId, l: LayerPart) -> Option<FencePart> {
    let i = l.index.checked_sub(LAYERS)?;
    matches!(model.get(id)?.kind, ElementKind::Fence(_))
        .then(|| FencePart::ALL.get(i).copied())
        .flatten()
}

/// The hatch and the merging key of a cut part of fence `id`.
pub(crate) fn cut_look(model: &Model, id: ElementId, l: LayerPart) -> Option<(Hatch, u8)> {
    let part = part_of(model, id, l)?;
    Some((hatch(part), 200 + (l.index - LAYERS) as u8))
}

pub fn is_metal(part: FencePart) -> bool {
    matches!(part, FencePart::Post | FencePart::Mesh | FencePart::Leaf)
}

/// An upright prism with its ends closed.
fn prism(m: &mut TriMesh, ring: &[DVec2], (z0, z1): (f64, f64)) {
    let mut ring = ring.to_vec();
    if polygon::signed_area2(&ring) < 0.0 {
        ring.reverse();
    }
    for (i, a) in ring.iter().enumerate() {
        let b = ring[(i + 1) % ring.len()];
        let n = -(b - *a).normalize_or_zero().perp();
        if n == DVec2::ZERO {
            continue;
        }
        m.add_quad(
            [a.extend(z0), b.extend(z0), b.extend(z1), a.extend(z1)],
            n.extend(0.0),
        );
    }
    let tris = polygon::triangulate(&ring);
    for (z, n) in [(z0, -DVec3::Z), (z1, DVec3::Z)] {
        let pts: Vec<DVec3> = ring.iter().map(|p| p.extend(z)).collect();
        m.add_polygon(&pts, &tris, n);
    }
}

/// A wire as a three-sided bar as thick as it is.
fn wire(m: &mut TriMesh, a: DVec3, b: DVec3, d: f64) {
    let along = (b - a).normalize_or_zero();
    if along == DVec3::ZERO {
        return;
    }
    let side = if along.z.abs() > 0.9 {
        DVec3::X
    } else {
        DVec3::Z
    }
    .cross(along)
    .normalize_or(DVec3::X);
    let up = along.cross(side);
    let at = |i: usize| {
        let t = std::f64::consts::TAU * (i % 3) as f64 / 3.0;
        (side * t.cos() + up * t.sin()) * (d * 0.5)
    };
    for i in 0..3 {
        let (p, q) = (at(i), at(i + 1));
        m.add_quad([a + p, a + q, b + q, b + p], (p + q).normalize_or_zero());
    }
    m.add_polygon(&[a + at(2), a + at(1), a + at(0)], &[[0, 1, 2]], -along);
    m.add_polygon(&[b + at(0), b + at(1), b + at(2)], &[[0, 1, 2]], along);
}

/// A run's outline in plan.
fn run_ring(ends: &[[DVec2; 2]; 2]) -> [DVec2; 4] {
    [ends[0][1], ends[1][1], ends[1][0], ends[0][0]]
}

fn add(m: &mut TriMesh, s: &FenceShape) {
    match s {
        FenceShape::Prism { ring, z } => prism(m, ring, *z),
        FenceShape::Run { ends, z, .. } => prism(m, &run_ring(ends), *z),
        FenceShape::Wire { a, b, d } => wire(m, *a, *b, *d),
    }
}

/// The bodies of one by what they are of.
pub fn parts(model: &Model, f: &Fence) -> Vec<(FencePart, TriMesh)> {
    let mut out: Vec<(FencePart, TriMesh)> = vec![];
    for p in f.pieces(model) {
        let i = out
            .iter()
            .position(|(q, _)| *q == p.part)
            .unwrap_or_else(|| {
                out.push((p.part, TriMesh::default()));
                out.len() - 1
            });
        add(&mut out[i].1, &p.shape);
    }
    out
}

/// The whole of it as one body.
pub fn mesh(model: &Model, f: &Fence) -> TriMesh {
    let mut m = TriMesh::default();
    for (_, p) in parts(model, f) {
        m.append(&p);
    }
    m
}

/// The whole of it but its gates, and each gate with where it stands.
pub fn apart(model: &Model, f: &Fence) -> (TriMesh, Vec<(GatePlace, TriMesh)>) {
    let body = |pieces: Vec<creabim_core::fence::FencePiece>| {
        let mut m = TriMesh::default();
        for p in &pieces {
            add(&mut m, &p.shape);
        }
        m
    };
    let mut lay = f.layout(model);
    let gates = std::mem::take(&mut lay.gates);
    let still = body(f.pieces_of(&lay));
    let gates = gates
        .into_iter()
        .map(|g| (g, body(f.pieces_of_gate(&lay, &g))))
        .collect();
    (still, gates)
}

/// The wires as an elevation draws them: one line each, and of those close
/// together only one every 200 mm, so that a fence in 1:100 is no black
/// patch.
pub fn wire_lines(model: &Model, f: &Fence) -> Vec<(DVec3, DVec3)> {
    let mut out = vec![];
    // the last one drawn in every direction
    let mut last: Vec<(DVec3, DVec3)> = vec![];
    for p in f.pieces(model) {
        let FenceShape::Wire { a, b, .. } = p.shape else {
            continue;
        };
        let along = (b - a).normalize_or_zero();
        let mid = (a + b) / 2.0;
        match last.iter_mut().find(|(d, _)| d.dot(along).abs() > 0.9999) {
            Some((_, m)) => {
                let off = mid - *m;
                let across = (off - along * off.dot(along)).length();
                if across < 0.19 && off.length() < 1.0 {
                    continue;
                }
                *m = mid;
            }
            None => last.push((along, mid)),
        }
        out.push((a, b));
    }
    out
}

/// Is it cut by a plane at height `z`?
pub fn cut_at(model: &Model, f: &Fence, z: f64) -> bool {
    let (lo, hi) = f.span(model);
    lo < z && z < hi
}

/// The fence in a site plan: seen from above, its footings under the
/// ground left out as the building's are.
pub fn site_items(model: &Model, e: &Element, f: &Fence) -> Vec<PlanItem> {
    items(model, e, f, f64::INFINITY, false)
}

/// The plan of one cut at height `z`.
pub fn plan_items(model: &Model, e: &Element, f: &Fence, z: f64) -> Vec<PlanItem> {
    items(model, e, f, z, true)
}

/// A plan being drawn.
struct Draw {
    id: ElementId,
    out: Vec<PlanItem>,
}

impl Draw {
    fn line(&mut self, pen: Pen, a: DVec2, b: DVec2) {
        let id = self.id;
        self.out.push(PlanItem::Line { id, pen, a, b });
    }

    fn outline(&mut self, pen: Pen, ring: &[DVec2]) {
        self.edges(pen, ring, [true; 2]);
    }

    /// An outline, a run's without its joints with the next fields.
    fn edges(&mut self, pen: Pen, ring: &[DVec2], open: [bool; 2]) {
        for (i, a) in ring.iter().enumerate() {
            if !(i == 1 && !open[1] || i == 3 && !open[0]) {
                self.line(pen, *a, ring[(i + 1) % ring.len()]);
            }
        }
    }
}

fn items(model: &Model, e: &Element, f: &Fence, z: f64, footings: bool) -> Vec<PlanItem> {
    let lay = f.layout(model);
    let mut d = Draw {
        id: e.id,
        out: vec![],
    };
    let own = creabim_core::material_of(model, e).map(|(_, m)| (m.hatch, m.color));
    let fill = |d: &mut Draw, part: FencePart, ring: &[DVec2]| {
        let own = own.filter(|_| takes_material(part));
        d.out.push(PlanItem::Fill {
            id: e.id,
            points: ring.to_vec(),
            hatch: own.map_or(hatch(part), |o| o.0),
            rgb: own.map(|o| o.1),
        });
    };
    // the gates are drawn as symbols, open
    let still = FenceLayout {
        gates: vec![],
        ..lay.clone()
    };
    let upright = matches!(f.infill, FenceInfill::Pickets { .. });
    let plate = f.wall.is_some_and(|w| w.plate[2] > 0.0);
    // slabs and boards one over another draw once
    let mut seen: Vec<(FencePart, [i64; 4])> = vec![];
    for p in f.pieces_of(&still) {
        let part = p.part;
        let (ring, (z0, z1), open) = match p.shape {
            FenceShape::Prism { ring, z } => (ring, z, [true; 2]),
            FenceShape::Run { ends, open, z } => (run_ring(&ends).to_vec(), z, open),
            FenceShape::Wire { .. } => continue,
        };
        // upright boards are drawn by the field, below
        if upright && part == FencePart::Boards {
            continue;
        }
        if z0 < z && z < z1 {
            fill(&mut d, part, &ring);
            d.edges(Pen::Cut, &ring, open);
            continue;
        }
        let pen = match part {
            _ if z < z1 => continue,
            FencePart::Footing if !footings => continue,
            FencePart::Footing => Pen::Hidden,
            // under a plate wider than they are
            FencePart::Blocks if plate => continue,
            _ => Pen::Projection,
        };
        let (lo, hi) = ring
            .iter()
            .fold((DVec2::MAX, DVec2::MIN), |(a, b), p| (a.min(*p), b.max(*p)));
        let key = [lo.x, lo.y, hi.x, hi.y].map(|v| (v * 1000.0).round() as i64);
        if !seen.contains(&(part, key)) {
            seen.push((part, key));
            d.edges(pen, &ring, open);
        }
    }
    for fl in &lay.fields {
        if fl.base >= z || fl.a.distance(fl.b) < 0.01 {
            continue;
        }
        match f.infill {
            // a thin mesh is a single light line even where it is cut
            FenceInfill::Panels { .. } | FenceInfill::ChainLink { .. } => {
                d.line(
                    if z < fl.top {
                        Pen::Symbol
                    } else {
                        Pen::Projection
                    },
                    fl.a,
                    fl.b,
                );
            }
            FenceInfill::Pickets { thickness, .. } => {
                let n = (fl.b - fl.a).normalize_or_zero().perp();
                let (y0, y1) = (0.02, 0.02 + thickness);
                let ring = [fl.a + n * y0, fl.b + n * y0, fl.b + n * y1, fl.a + n * y1];
                if z < fl.top {
                    fill(&mut d, FencePart::Boards, &ring);
                    d.outline(Pen::Cut, &ring);
                } else {
                    d.outline(Pen::Projection, &ring);
                }
            }
            _ => {}
        }
    }
    for g in lay.gates.iter().filter(|g| g.ground < z) {
        gate(&mut d, f, &lay, g);
    }
    d.out
}

/// The lines of gate `i` of a fence in plan, for showing it before it is
/// put in; none where it has no room.
pub fn gate_lines(model: &Model, f: &Fence, i: usize) -> Vec<(DVec2, DVec2)> {
    let lay = f.layout(model);
    let mut d = Draw {
        id: f.level,
        out: vec![],
    };
    for g in lay.gates.iter().filter(|g| g.gate == i) {
        gate(&mut d, f, &lay, g);
    }
    d.out
        .into_iter()
        .filter_map(|i| match i {
            PlanItem::Line { a, b, .. } => Some((a, b)),
            _ => None,
        })
        .collect()
}

/// A gate's plan symbol: its leaves open with their swing, or closed with
/// the way they slide and where they park.
fn gate(d: &mut Draw, f: &Fence, lay: &FenceLayout, g: &GatePlace) {
    let own = &f.gates[g.gate];
    let (from, way) = if own.far {
        (g.b, -g.dir())
    } else {
        (g.a, g.dir())
    };
    let n = g.dir().perp();
    let s = if own.right { -1.0 } else { 1.0 };
    let w = g.width();
    let at = |x: f64, y: f64| from + way * x + n * y;
    let pen = Pen::Symbol;
    // half a leaf's thickness
    let t = 0.02;
    if own.kind.slides() {
        let y = f.slide_offset(lay, g);
        let l = match own.kind {
            GateKind::Cantilever => own.leaf() - 0.1,
            _ => 0.1,
        };
        d.outline(
            pen,
            &[
                at(-l, y - t),
                at(w + 0.1, y - t),
                at(w + 0.1, y + t),
                at(-l, y + t),
            ],
        );
        // where it parks, open, and the way it goes there
        let park = own.leaf();
        d.outline(
            Pen::Hidden,
            &[
                at(-park, y - 0.1),
                at(0.0, y - 0.1),
                at(0.0, y + 0.1),
                at(-park, y + 0.1),
            ],
        );
        let y = y + s * 0.3;
        d.line(pen, at(0.75 * w, y), at(0.25 * w, y));
        for v in [-0.06, 0.06] {
            d.line(pen, at(0.25 * w + 0.12, y + v), at(0.25 * w, y));
        }
        return;
    }
    // each leaf open a right angle, with its swing
    let leaves: &[(f64, f64)] = match own.kind {
        GateKind::Double => &[(0.0, 1.0), (1.0, -1.0)],
        _ => &[(0.0, 1.0)],
    };
    let r = w / leaves.len() as f64;
    for (hinge, turn) in leaves {
        let x = hinge * w;
        d.outline(
            pen,
            &[
                at(x, 0.0),
                at(x + turn * 2.0 * t, 0.0),
                at(x + turn * 2.0 * t, s * r),
                at(x, s * r),
            ],
        );
        let arc = |i: i32| {
            let a = std::f64::consts::FRAC_PI_2 * f64::from(i) / 16.0;
            at(x + turn * r * a.cos(), s * r * a.sin())
        };
        for i in 0..16 {
            d.line(pen, arc(i), arc(i + 1));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use creabim_core::drawpath::{rectangle, DrawnPath};
    use creabim_core::fence::{Gate, KINDS};
    use creabim_core::{Level, Transaction};

    fn fence(path: DrawnPath, kind: &str) -> (Model, Fence) {
        let mut m = Model::new();
        let e = Element::new(
            "L",
            ElementKind::Level(Level {
                elevation: 0.0,
                height: 3.0,
            }),
        );
        let mut f = Fence::new(e.id, path);
        KINDS.iter().find(|k| k.key == kind).unwrap().apply(&mut f);
        Transaction::new("l").insert(e).apply(&mut m).unwrap();
        (m, f)
    }

    fn bent() -> DrawnPath {
        let p = DVec2::new;
        DrawnPath::open(
            vec![p(0.0, 0.0), p(12.0, 0.0), p(12.0, 9.0)],
            vec![0.0, 0.3],
        )
    }

    #[test]
    fn every_kind_has_closed_bodies() {
        for k in &KINDS {
            for path in [
                bent(),
                rectangle(DVec2::ZERO, DVec2::new(9.0, 6.0)).unwrap(),
            ] {
                let (m, mut f) = fence(path, k.key);
                for g in creabim_core::fence::GateKind::ALL {
                    f.gates = vec![Gate::new(DVec2::new(5.0, 0.0), g)];
                    f.gates[0].motor = true;
                    assert_eq!(f.layout(&m).gates.len(), 1, "{} {g:?}", k.key);
                    // piece by piece: slabs stand on one another
                    for p in f.pieces(&m) {
                        let mut mesh = TriMesh::default();
                        add(&mut mesh, &p.shape);
                        assert!(mesh.is_closed(), "{} {p:?}", k.key);
                        assert!(mesh.volume() > 0.0, "{} {p:?}", k.key);
                    }
                }
            }
        }
    }

    #[test]
    fn a_cut_takes_the_posts_and_a_site_plan_no_footings() {
        for k in &KINDS {
            let (m, f) = fence(bent(), k.key);
            let e = Element::new("F", ElementKind::Fence(Box::new(f.clone())));
            let has = |items: &[PlanItem], p: Pen| {
                items
                    .iter()
                    .any(|i| matches!(i, PlanItem::Line { pen, .. } if *pen == p))
            };
            let cut = plan_items(&m, &e, &f, 1.0);
            assert!(
                has(&cut, Pen::Cut) && has(&cut, Pen::Hidden),
                "{}: its posts cut, its footings under them",
                k.key
            );
            let site = site_items(&m, &e, &f);
            assert!(has(&site, Pen::Projection), "{}", k.key);
            assert!(!has(&site, Pen::Hidden) && !has(&site, Pen::Cut));
            assert!(site.len() < 1000, "{} {}", k.key, site.len());
        }
    }

    #[test]
    fn an_elevation_thins_the_wires_out() {
        for k in ["panel-3d", "panel-2d", "chain-link"] {
            let (m, f) = fence(DrawnPath::piece(DVec2::ZERO, DVec2::new(10.0, 0.0), 0.0), k);
            let all = f
                .pieces(&m)
                .iter()
                .filter(|p| matches!(p.shape, FenceShape::Wire { .. }))
                .count();
            let drawn = wire_lines(&m, &f).len();
            assert!(drawn > 40 && drawn * 2 < all, "{k}: {drawn} of {all}");
        }
    }
}
