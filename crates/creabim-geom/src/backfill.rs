//! The earthworks' solids. A building pit only digs (George 2026-12-31):
//! it is taken out of the ground's solid and nothing is put back by it.
//! Levelling the ground cuts it down where it was higher and fills it
//! where it was lower or a pit was dug, up to its height, round the house
//! and up to the underside of its floor, each in layers of a material
//! from the library, from the top down.
//!
//! Projects from before keep the fill set on their pit (George
//! 2026-12-03, "Zásyp"), its layers from the bottom up; it never rises
//! above the ground, levelled or as it was.

use crate::scene::{boolean_mesh_anew as boolean_mesh, closed_volume, SceneItem, PLAIN_SURFACE};
use crate::triangulate::triangulate;
use crate::TriMesh;
use creabim_core::earthworks::{fill_order, touch, Work};
use creabim_core::site::{FillLayer, Site, SiteForm};
use creabim_core::{members, BoolOp, ElementId, ElementKind, LayerFunction, Model};
use glam::{DVec2, DVec3};

/// How far above its bottom a pit's body reaches, m: past any ground.
const REACH: f64 = 30.0;

/// The solid a pit takes, its sides sloping 1:`slope` out from its
/// bottom outline, `reach` high.
fn body(outline: &[DVec2], z: f64, slope: f64, reach: f64) -> TriMesh {
    let mut pts = outline.to_vec();
    if creabim_core::polygon::signed_area2(&pts) < 0.0 {
        pts.reverse();
    }
    let n = pts.len();
    let d = reach * slope.max(0.0);
    // each corner pushed out by mitre so the sides stay `d` out
    let top: Vec<DVec2> = (0..n)
        .map(|i| {
            let (a, p, b) = (pts[(i + n - 1) % n], pts[i], pts[(i + 1) % n]);
            let out = |u: DVec2| DVec2::new(u.y, -u.x);
            let n1 = out((p - a).normalize_or_zero());
            let n2 = out((b - p).normalize_or_zero());
            let k = 1.0 + n1.dot(n2);
            let m = if k > 1e-3 { (n1 + n2) / k } else { n1 };
            p + m * d
        })
        .collect();
    let tris = triangulate(&pts);
    let mut m = TriMesh::default();
    let bottom: Vec<DVec3> = pts.iter().map(|p| p.extend(z)).collect();
    let flipped: Vec<[usize; 3]> = tris.iter().map(|t| [t[0], t[2], t[1]]).collect();
    m.add_polygon(&bottom, &flipped, -DVec3::Z);
    let up: Vec<DVec3> = top.iter().map(|p| p.extend(z + reach)).collect();
    let tt = triangulate(&top);
    m.add_polygon(&up, &tt, DVec3::Z);
    for i in 0..n {
        let j = (i + 1) % n;
        let quad = [bottom[i], bottom[j], up[j], up[i]];
        let e = pts[j] - pts[i];
        let nrm = DVec3::new(e.y, -e.x, 0.0).normalize_or_zero();
        m.add_polygon(&quad, &[[0, 1, 2], [0, 2, 3]], nrm);
    }
    m
}

/// The solid under a levelled place: its outline at `z`, its sides
/// sloping 1:`slope` out down to `low`.
fn mound(outline: &[DVec2], z: f64, slope: f64, low: f64) -> TriMesh {
    // a pit's body upside down
    let mut m = body(outline, 0.0, slope, z - low);
    for p in &mut m.positions {
        p[2] = z as f32 - p[2];
    }
    for n in &mut m.normals {
        n[2] = -n[2];
    }
    for t in m.indices.chunks_exact_mut(3) {
        t.swap(1, 2);
    }
    m
}

/// A box over `lo`–`hi` in plan, from `z0` to `z1`.
fn block(lo: DVec2, hi: DVec2, z0: f64, z1: f64) -> TriMesh {
    let r = vec![lo, DVec2::new(hi.x, lo.y), hi, DVec2::new(lo.x, hi.y)];
    prism(&r, z0, z1)
}

/// A prism over the outline `pts`, from `z0` to `z1`.
fn prism(pts: &[DVec2], z0: f64, z1: f64) -> TriMesh {
    let mut pts = pts.to_vec();
    if creabim_core::polygon::signed_area2(&pts) < 0.0 {
        pts.reverse();
    }
    crate::scene::slab_mesh(&pts, z1, z1 - z0)
}

/// Is an element part of the house below the ground: what a pit's fill
/// goes round.
fn of_house(model: &Model, id: ElementId) -> bool {
    matches!(
        model.get(id).map(|e| &e.kind),
        Some(
            ElementKind::Wall(_)
                | ElementKind::Footing(_)
                | ElementKind::Slab(_)
                | ElementKind::Column(_)
                | ElementKind::Beam(_)
                | ElementKind::Stair(_)
                | ElementKind::Lift(_)
                | ElementKind::Escalator(_)
                | ElementKind::RetainingWall(_)
        )
    )
}

fn mesh_box(m: &TriMesh) -> Option<(DVec3, DVec3)> {
    m.bounds().map(|(a, b)| (a.as_dvec3(), b.as_dvec3()))
}

fn overlap(a: (DVec3, DVec3), b: (DVec3, DVec3)) -> bool {
    a.0.x < b.1.x
        && b.0.x < a.1.x
        && a.0.y < b.1.y
        && b.0.y < a.1.y
        && a.0.z < b.1.z
        && b.0.z < a.1.z
}

/// The pits: (pit, its outline, bottom, slope, its own fill outside and
/// under the floor, none in new projects).
#[allow(clippy::type_complexity)]
fn pits(
    model: &Model,
) -> Vec<(
    ElementId,
    Vec<DVec2>,
    f64,
    f64,
    Vec<FillLayer>,
    Vec<FillLayer>,
)> {
    model
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::Site(s) => match &s.form {
                SiteForm::Earthwork {
                    boundary,
                    bottom,
                    slope,
                    pit: true,
                    fill,
                    fill_under,
                    ..
                } if boundary.len() > 2 => Some((
                    e.id,
                    boundary.clone(),
                    members::elevation(model, s.level) + bottom,
                    *slope,
                    fill.clone(),
                    fill_under.clone(),
                )),
                _ => None,
            },
            _ => None,
        })
        .collect()
}

/// The places levelled: (id, its numbers, layers outside the house, under
/// its floor), in the order they are filled.
fn levelled(model: &Model) -> Vec<(ElementId, Work, Vec<FillLayer>, Vec<FillLayer>)> {
    let all: Vec<_> = model
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::Site(s) => {
                let w = Work::of(model, s).filter(|w| !w.pit && w.outline.len() > 2)?;
                let (out, under) = layers_of(model, s);
                Some((e.id, w, out, under))
            }
            _ => None,
        })
        .collect();
    let works: Vec<&Work> = all.iter().map(|l| &l.1).collect();
    fill_order(&works)
        .into_iter()
        .map(|i| all[i].clone())
        .collect()
}

/// An earthwork's layers outside the house and under its floor. Levelling
/// without any is filled with what the ground is of, and under the floor
/// with the same as outside.
fn layers_of(model: &Model, s: &Site) -> (Vec<FillLayer>, Vec<FillLayer>) {
    let SiteForm::Earthwork {
        pit,
        fill,
        fill_under,
        ..
    } = &s.form
    else {
        return (vec![], vec![]);
    };
    if *pit {
        return (fill.clone(), fill_under.clone());
    }
    let out = if fill.is_empty() {
        let material = model.iter().find_map(|e| match &e.kind {
            ElementKind::Site(t) if matches!(t.form, SiteForm::Terrain { .. }) => Some(t.material),
            _ => None,
        });
        vec![FillLayer {
            material: material.flatten(),
            thickness: 0.0,
        }]
    } else {
        fill.clone()
    };
    let under = if fill_under.is_empty() {
        out.clone()
    } else {
        fill_under.clone()
    };
    (out, under)
}

/// The house's floors on the ground (slabs at ±0,000 + 0,5 m or below):
/// their outlines and the underside of each, what is under the floor
/// filled up to.
fn floors(model: &Model, items: &[SceneItem]) -> Vec<(Vec<DVec2>, f64)> {
    model
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::Slab(s) => {
                let z = members::elevation(model, s.level);
                if z > 0.5 || s.boundary.len() < 3 {
                    return None;
                }
                let under = items
                    .iter()
                    .filter(|i| i.id == e.id)
                    .filter_map(|i| mesh_box(&i.mesh))
                    .map(|b| b.0.z)
                    .fold(f64::INFINITY, f64::min);
                under.is_finite().then(|| (s.boundary.clone(), under))
            }
            _ => None,
        })
        .collect()
}

/// `pts` moved in by `d` (a simple inward offset of its corners).
fn shrunk(pts: &[DVec2], d: f64) -> Vec<DVec2> {
    let mut p = pts.to_vec();
    if creabim_core::polygon::signed_area2(&p) < 0.0 {
        p.reverse();
    }
    let n = p.len();
    (0..n)
        .map(|i| {
            let (a, c, b) = (p[(i + n - 1) % n], p[i], p[(i + 1) % n]);
            let n1 = (c - a).normalize_or_zero().perp();
            let n2 = (b - c).normalize_or_zero().perp();
            let k = 1.0 + n1.dot(n2);
            let m = if k > 1e-3 { (n1 + n2) / k } else { n1 };
            c + m * d
        })
        .collect()
}

/// The house's solids round a pit (`pb` its box), as simple as they come
/// for the booleans: a wall as the prism of its joined footprint, a slab
/// as the prism of its outline, a footing, column or beam as its own
/// solid (whatever its layers, each element once).
fn house_solids(model: &Model, items: &[SceneItem], pb: (DVec3, DVec3)) -> Vec<TriMesh> {
    let joins = creabim_core::wall_joins(model);
    let mut ids: Vec<ElementId> = vec![];
    for it in items.iter().filter(|i| !i.ghost && of_house(model, i.id)) {
        if !ids.contains(&it.id) && mesh_box(&it.mesh).is_some_and(|b| overlap(b, pb)) {
            ids.push(it.id);
        }
    }
    let mut out = vec![];
    for id in ids {
        let parts: Vec<&SceneItem> = items.iter().filter(|i| i.id == id && !i.ghost).collect();
        let (z0, z1) = parts
            .iter()
            .filter_map(|i| mesh_box(&i.mesh))
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), (lo, hi)| {
                (a.min(lo.z), b.max(hi.z))
            });
        if z1 <= z0 {
            continue;
        }
        let outline = match model.get(id).map(|e| &e.kind) {
            Some(ElementKind::Wall(w)) if !w.is_arc() => {
                let ends = joins.get(&id).cloned().unwrap_or_default();
                let mut o = ends.footprint(w);
                // a plinth set back from the facade (or standing out of
                // it): the fill runs up to its face, with no slit of air
                // between (George 2026-12-10)
                let recess = creabim_core::plinth::recess(model, w);
                if recess.abs() > 1e-6 {
                    let t = w.thickness / 2.0;
                    // the exterior is on the right unless flipped
                    let (s, k) = if w.flip {
                        (t - recess, [0, 1])
                    } else {
                        (-t + recess, [3, 2])
                    };
                    let d = w.direction();
                    let n = d.perp();
                    let at = |u: f64| w.start + d * u + n * s;
                    o[k[0]] = at(ends.start_at(w, s));
                    o[k[1]] = at(ends.end_at(w, s));
                }
                Some(o.to_vec())
            }
            Some(ElementKind::Slab(s)) => Some(s.boundary.clone()),
            _ => None,
        };
        match outline {
            Some(o) if o.len() > 2 && creabim_core::polygon::signed_area2(&o).abs() > 1e-6 => {
                out.push(prism(&o, z0, z1));
            }
            _ => {
                for i in parts {
                    out.push(i.mesh.clone());
                }
            }
        }
    }
    out
}

/// A cut can't reach out of what it cuts (the box `b`): one that does is
/// the boolean failing on a rough solid, and is left out.
fn within(c: &TriMesh, b: (DVec3, DVec3)) -> bool {
    mesh_box(c).is_none_or(|(lo, hi)| {
        lo.cmpge(b.0 - DVec3::splat(0.01)).all() && hi.cmple(b.1 + DVec3::splat(0.01)).all()
    })
}

/// A mesh's separate solids: its triangles grouped by the corners they
/// share.
fn components(m: &TriMesh) -> Vec<TriMesh> {
    let key = |i: u32| {
        let p = m.positions[i as usize];
        p.map(|v| (v * 2000.0).round() as i64)
    };
    let mut ids: std::collections::HashMap<[i64; 3], usize> = Default::default();
    let mut parent: Vec<usize> = vec![];
    fn root(parent: &mut [usize], mut i: usize) -> usize {
        while parent[i] != i {
            parent[i] = parent[parent[i]];
            i = parent[i];
        }
        i
    }
    let tris: Vec<[usize; 3]> = m
        .indices
        .chunks_exact(3)
        .map(|t| {
            [0, 1, 2].map(|k| {
                let n = ids.len();
                *ids.entry(key(t[k])).or_insert_with(|| {
                    parent.push(n);
                    n
                })
            })
        })
        .collect();
    for t in &tris {
        let a = root(&mut parent, t[0]);
        for &v in &t[1..] {
            let b = root(&mut parent, v);
            parent[b] = a;
        }
    }
    // by the first corner, so the parts come in the same order every time
    let mut groups: std::collections::BTreeMap<usize, TriMesh> = Default::default();
    for (k, t) in m.indices.chunks_exact(3).enumerate() {
        let r = root(&mut parent, tris[k][0]);
        let g = groups.entry(r).or_default();
        let base = g.positions.len() as u32;
        for &i in t {
            g.positions.push(m.positions[i as usize]);
            g.normals.push(m.normals[i as usize]);
        }
        g.indices.extend([base, base + 1, base + 2]);
    }
    groups.into_values().collect()
}

/// Does the solid lie under the house's floors (most of its corners
/// inside their outlines)?
fn under_floors(m: &TriMesh, floors: &[(Vec<DVec2>, f64)]) -> bool {
    let n = m.positions.len().max(1);
    let inside = m
        .positions
        .iter()
        .filter(|p| {
            let q = DVec2::new(p[0] as f64, p[1] as f64);
            floors
                .iter()
                .any(|(f, _)| creabim_core::polygon::contains(f, q))
        })
        .count();
    inside * 10 > n * 9
}

/// The ground's solid under its surface over `lo`–`hi` in plan, down to
/// `z0`: a height field on a half-metre grid through the terrains'
/// surfaces (as platforms leave them). Built here rather than taken from
/// the terrain's own mesh, whose rough, many-sided solid the boolean
/// can't cut cleanly (George 2026-12-03: no fill outside the house).
fn below_ground(model: &Model, lo: DVec2, hi: DVec2, z0: f64) -> Option<TriMesh> {
    use creabim_core::earthworks::Ground;
    let grounds: Vec<(Ground, f64)> = model
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::Site(s) => match &s.form {
                SiteForm::Terrain { top, .. } => {
                    let mut t = s.clone();
                    if let Some(pts) = creabim_core::earthworks::edited_points(model, s) {
                        if let SiteForm::Terrain { points, .. } = &mut t.form {
                            *points = pts;
                        }
                    }
                    let flat = members::elevation(model, s.level) + top;
                    Ground::of(model, &t).map(|g| (g, flat))
                }
                _ => None,
            },
            _ => None,
        })
        .collect();
    if grounds.is_empty() {
        return None;
    }
    const STEP: f64 = 0.5;
    let nx = (((hi.x - lo.x) / STEP).ceil() as usize).max(1);
    let ny = (((hi.y - lo.y) / STEP).ceil() as usize).max(1);
    let (sx, sy) = ((hi.x - lo.x) / nx as f64, (hi.y - lo.y) / ny as f64);
    let at = |i: usize, j: usize| DVec2::new(lo.x + sx * i as f64, lo.y + sy * j as f64);
    let mut h = vec![f64::NAN; (nx + 1) * (ny + 1)];
    for j in 0..=ny {
        for i in 0..=nx {
            let p = at(i, j);
            h[j * (nx + 1) + i] = grounds
                .iter()
                .filter_map(|(g, _)| g.at(p))
                .fold(f64::NAN, f64::max);
        }
    }
    // off every terrain: its flat top
    let flat = grounds
        .iter()
        .map(|g| g.1)
        .fold(f64::NEG_INFINITY, f64::max);
    for v in h.iter_mut().filter(|v| v.is_nan()) {
        *v = flat;
    }
    let z = |i: usize, j: usize| h[j * (nx + 1) + i].max(z0 + 0.01);
    let v3 = |i: usize, j: usize| at(i, j).extend(z(i, j));
    let mut m = TriMesh::default();
    for j in 0..ny {
        for i in 0..nx {
            let (a, b, c, d) = (v3(i, j), v3(i + 1, j), v3(i + 1, j + 1), v3(i, j + 1));
            for t in [[a, b, c], [a, c, d]] {
                let n = (t[1] - t[0]).cross(t[2] - t[0]);
                m.add_polygon(&t, &[[0, 1, 2]], n);
            }
        }
    }
    let r = [lo, DVec2::new(hi.x, lo.y), hi, DVec2::new(lo.x, hi.y)];
    let bottom: Vec<DVec3> = r.iter().map(|p| p.extend(z0)).collect();
    m.add_polygon(&bottom, &[[0, 2, 1], [0, 3, 2]], -DVec3::Z);
    // the four sides, a quad under each grid edge round the rim
    let mut rim = vec![];
    rim.extend((0..nx).map(|i| ((i, 0), (i + 1, 0), -DVec3::Y)));
    rim.extend((0..ny).map(|j| ((nx, j), (nx, j + 1), DVec3::X)));
    rim.extend((0..nx).map(|i| ((i + 1, ny), (i, ny), DVec3::Y)));
    rim.extend((0..ny).map(|j| ((0, j + 1), (0, j), -DVec3::X)));
    for ((i0, j0), (i1, j1), n) in rim {
        let (a, b) = (at(i0, j0), at(i1, j1));
        let q = [a.extend(z0), b.extend(z0), v3(i1, j1), v3(i0, j0)];
        m.add_polygon(&q, &[[0, 1, 2], [0, 2, 3]], n);
    }
    Some(m)
}

/// The ground as it was, a closed solid for each terrain round `lo`–`hi`
/// in plan, down to `z0`: the very triangles the terrain is drawn with,
/// so a fill lies on it with no gap.
fn grounds_as_were(model: &Model, lo: DVec2, hi: DVec2, z0: f64) -> Vec<TriMesh> {
    let mut out = vec![];
    for e in model.iter() {
        let ElementKind::Site(s) = &e.kind else {
            continue;
        };
        if !matches!(s.form, SiteForm::Terrain { .. }) {
            continue;
        }
        let (pts, tris) = crate::parts::top_mesh_as_was(model, s);
        let tris: Vec<[usize; 3]> = tris
            .into_iter()
            .filter(|t| {
                let p = t.map(|i| pts[i].truncate());
                let (a, b) = (p[0].min(p[1]).min(p[2]), p[0].max(p[1]).max(p[2]));
                a.cmple(hi).all() && b.cmpge(lo).all()
            })
            .map(|t| {
                // every face looks up
                let p = t.map(|i| pts[i].truncate());
                if (p[1] - p[0]).perp_dot(p[2] - p[0]) < 0.0 {
                    [t[0], t[2], t[1]]
                } else {
                    t
                }
            })
            .collect();
        if tris.is_empty() {
            continue;
        }
        let edges: std::collections::HashSet<(usize, usize)> = tris
            .iter()
            .flat_map(|t| [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])])
            .collect();
        let mut m = TriMesh::default();
        for t in &tris {
            let p = t.map(|i| pts[i]);
            m.add_polygon(&p, &[[0, 1, 2]], (p[1] - p[0]).cross(p[2] - p[0]));
            let b = p.map(|p| p.truncate().extend(z0));
            m.add_polygon(&b, &[[0, 2, 1]], -DVec3::Z);
            for k in 0..3 {
                let (i, j) = (t[k], t[(k + 1) % 3]);
                if edges.contains(&(j, i)) {
                    continue;
                }
                let (a, b) = (pts[i], pts[j]);
                let d = b - a;
                m.add_polygon(
                    &[a.truncate().extend(z0), b.truncate().extend(z0), b, a],
                    &[[0, 1, 2], [0, 2, 3]],
                    DVec3::new(d.y, -d.x, 0.0),
                );
            }
        }
        out.push(m);
    }
    out
}

/// `a` less `b`, `a` as it is where they do not meet or the cut fails.
fn less(a: TriMesh, b: &TriMesh) -> TriMesh {
    let Some((ab, bb)) = mesh_box(&a).zip(mesh_box(b)) else {
        return a;
    };
    if !overlap(ab, bb) {
        return a;
    }
    let c = boolean_mesh(&a, b, BoolOp::Difference);
    if within(&c, ab) {
        c
    } else {
        a
    }
}

/// What `a` and `b` share; nothing where they do not meet.
fn both(a: &TriMesh, b: &TriMesh) -> TriMesh {
    if mesh_box(a)
        .zip(mesh_box(b))
        .is_some_and(|(a, b)| overlap(a, b))
    {
        boolean_mesh(a, b, BoolOp::Intersection)
    } else {
        TriMesh::default()
    }
}

fn lowered(m: &TriMesh, d: f64) -> TriMesh {
    let mut m = m.clone();
    for p in &mut m.positions {
        p[2] -= d as f32;
    }
    m
}

/// The look of a fill of `material`.
fn look(model: &Model, material: Option<ElementId>) -> ([f32; 3], [f32; 3]) {
    material
        .and_then(|m| match &model.get(m)?.kind {
            ElementKind::Material(m) => Some((m.color, m.surface())),
            _ => None,
        })
        .unwrap_or(([0.62, 0.55, 0.45], PLAIN_SURFACE))
}

/// A layer of a fill as the scene draws it.
fn layer_item(
    model: &Model,
    id: ElementId,
    index: usize,
    material: Option<ElementId>,
    mesh: TriMesh,
) -> SceneItem {
    let (color, surface) = look(model, material);
    SceneItem {
        id,
        mesh,
        color,
        surface,
        ghost: false,
        layer: Some(crate::scene::LayerPart {
            index,
            material,
            function: LayerFunction::Substrate,
            core: false,
            priority: 9,
        }),
        finish: None,
    }
}

/// The fill of the levelled places, on the ground as dug, round the house
/// and what is filled already (`more`).
fn level_fill(
    model: &Model,
    items: &[SceneItem],
    floors: &[(Vec<DVec2>, f64)],
    pits: &[(Vec<DVec2>, f64, f64)],
    more: &mut Vec<SceneItem>,
) {
    let places = levelled(model);
    for (id, w, layers, layers_under) in &places {
        // the pits it reaches into
        let mine: Vec<&(Vec<DVec2>, f64, f64)> =
            pits.iter().filter(|p| touch(&p.0, &w.outline)).collect();
        if w.to_ground && mine.is_empty() {
            continue;
        }
        let bounds = |r: f64| {
            w.outline
                .iter()
                .chain(mine.iter().flat_map(|p| p.0.iter()))
                .fold(
                    (DVec2::splat(f64::INFINITY), DVec2::splat(f64::NEG_INFINITY)),
                    |(a, b), p| (a.min(*p - r), b.max(*p + r)),
                )
        };
        // the ground's heights near it: how deep the fill may go
        let heights = |r: f64| {
            let (lo, hi) = bounds(r);
            grounds_as_were(model, lo, hi, -1e4)
                .iter()
                .flat_map(|m| m.positions.iter().map(|p| p[2] as f64))
                .filter(|z| *z > -9e3)
                .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), z| {
                    (a.min(z), b.max(z))
                })
        };
        let (glo, ghi) = heights(1.0);
        if !glo.is_finite() {
            continue;
        }
        let pit_low = mine.iter().map(|p| p.1).fold(f64::INFINITY, f64::min);
        let steep = mine.iter().map(|p| p.2).fold(w.slope, f64::max);
        let r = 1.0 + steep * (ghi.max(w.z) - glo.min(pit_low)).abs();
        let (glo, ghi) = heights(r);
        let low = glo.min(pit_low) - 0.1;
        let (lo2, hi2) = bounds(r + 1.0);
        let top = ghi.max(w.z) + 0.2;
        let was = grounds_as_were(model, lo2, hi2, low - 1.0);
        let bodies: Vec<TriMesh> = pits
            .iter()
            .filter(|p| p.1 < top)
            .map(|p| body(&p.0, p.1, p.2, top - p.1))
            .collect();
        let dug: Vec<TriMesh> = was
            .iter()
            .map(|g| bodies.iter().fold(g.clone(), less))
            .collect();
        // outside the house: down from its height to the ground as dug…
        let mut out: Vec<TriMesh> = vec![];
        if !w.to_ground {
            let mut m = mound(&w.outline, w.z, w.slope, low);
            // not past the ground's edge
            let edge = model.iter().find_map(|e| match &e.kind {
                ElementKind::Site(s) if matches!(s.form, SiteForm::Terrain { .. }) => s.boundary(),
                _ => None,
            });
            if let Some(b) = edge.filter(|b| {
                m.positions.iter().any(|p| {
                    !creabim_core::polygon::contains(b, DVec2::new(p[0] as f64, p[1] as f64))
                })
            }) {
                m = both(&m, &prism(b, low - 1.0, top + 1.0));
            }
            out.push(dug.iter().fold(m, less));
        }
        // …and the rest of the pits it reaches into, up to the ground as
        // it was or as it cuts it
        for (k, p) in mine.iter().enumerate() {
            let hole = body(&p.0, p.1, p.2, top - p.1);
            for g in &was {
                let mut m = both(&hole, g);
                if !w.to_ground {
                    m = less(m, &body(&w.outline, w.z, w.slope, (top - w.z).max(0.1)));
                }
                for q in &mine[..k] {
                    m = less(m, &body(&q.0, q.1, q.2, top - q.1));
                }
                for o in places.iter().filter(|o| o.0 != *id) {
                    m = less(m, &prism(&o.1.outline, low - 1.0, top + 1.0));
                }
                for o in &out {
                    m = less(m, o);
                }
                if !m.is_empty() {
                    out.push(m);
                }
            }
        }
        // under the floors, inside the outline, up to their undersides
        let mut under: Vec<(TriMesh, f64)> = vec![];
        let mut before: Vec<TriMesh> = vec![];
        for (f, bottom) in floors {
            if *bottom <= low || !touch(f, &w.outline) {
                continue;
            }
            let own = both(
                &prism(f, low, *bottom),
                &prism(&w.outline, low - 1.0, bottom + 1.0),
            );
            let mut m = before.iter().fold(own, less);
            m = dug.iter().fold(m, less);
            if w.to_ground {
                m = was.iter().fold(TriMesh::default(), |mut a, g| {
                    a.append(&both(&m, g));
                    a
                });
            }
            before.push(prism(&shrunk(f, 0.001), low - 2.0, top + 50.0));
            under.push((m, *bottom));
        }
        // the floors not in the outline: nothing is filled under them
        let tall: Vec<TriMesh> = floors
            .iter()
            .map(|(f, _)| prism(&shrunk(f, 0.001), low - 2.0, top + 50.0))
            .collect();
        let placed: Vec<TriMesh> = more.iter().map(|m| m.mesh.clone()).collect();
        let around = (
            lo2.extend(low - 1.0),
            hi2.extend(floors.iter().map(|f| f.1).fold(top, f64::max)),
        );
        let house = house_solids(model, items, around);
        let clear = |m: TriMesh| {
            let m = placed.iter().fold(m, less);
            house.iter().fold(m, less)
        };
        let out: Vec<(TriMesh, f64)> = out
            .into_iter()
            .map(|m| (clear(tall.iter().fold(m, less)), w.z))
            .collect();
        let under: Vec<(TriMesh, f64)> = under.into_iter().map(|(m, z)| (clear(m), z)).collect();
        for (pieces, layers, base, inside) in [
            (&out, layers, 0usize, false),
            (&under, layers_under, 100, true),
        ] {
            let mut deep = 0.0;
            for (i, l) in layers.iter().enumerate() {
                let last = i + 1 == layers.len() || l.thickness <= 0.0;
                let mut mesh = TriMesh::default();
                for (m, z) in pieces {
                    let mut m = m.clone();
                    if w.to_ground {
                        // measured down from the ground as it was
                        if i > 0 {
                            m = was.iter().fold(TriMesh::default(), |mut a, g| {
                                a.append(&both(&m, &lowered(g, deep)));
                                a
                            });
                        }
                        if !last {
                            m = was
                                .iter()
                                .fold(m, |m, g| less(m, &lowered(g, deep + l.thickness)));
                        }
                    } else if i > 0 || !last {
                        let up = if i == 0 { top + 60.0 } else { z - deep };
                        let down = if last {
                            low - 3.0
                        } else {
                            z - deep - l.thickness
                        };
                        m = both(&m, &block(lo2, hi2, down, up));
                    }
                    for c in components(&m) {
                        if closed_volume(&c) > 0.005 && (inside || !under_floors(&c, floors)) {
                            mesh.append(&c);
                        }
                    }
                }
                if !mesh.is_empty() {
                    more.push(layer_item(model, *id, base + i, l.material, mesh));
                }
                if last {
                    break;
                }
                deep += l.thickness;
            }
        }
    }
}

/// A fingerprint of what a pit's fill is built from: the pits, the
/// ground's and the house's solids near them. Rebuilding the fill takes
/// seconds of booleans; an edit elsewhere keeps the last one.
fn fingerprint(model: &Model, items: &[SceneItem]) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    for e in model.iter() {
        match &e.kind {
            ElementKind::Site(s)
                if matches!(
                    s.form,
                    SiteForm::Earthwork { .. } | SiteForm::Terrain { .. }
                ) =>
            {
                e.id.hash(&mut h);
                serde_json::to_string(s).unwrap_or_default().hash(&mut h);
                members::elevation(model, s.level).to_bits().hash(&mut h);
            }
            ElementKind::Material(m) => {
                e.id.hash(&mut h);
                m.color.map(f32::to_bits).hash(&mut h);
            }
            _ => {}
        }
    }
    for it in items.iter().filter(|i| !i.ghost && of_house(model, i.id)) {
        it.id.hash(&mut h);
        for p in &it.mesh.positions {
            p.map(f32::to_bits).hash(&mut h);
        }
    }
    h.finish()
}

type Cached = (u64, Vec<SceneItem>, Vec<(usize, TriMesh)>);
static CACHE: std::sync::Mutex<Vec<Cached>> = std::sync::Mutex::new(Vec::new());

/// The back-fill's scene items, and the ground dug out where the pits
/// are: added to `items`, the scene built so far (the house's solids in
/// it, the fill going round them).
pub fn add(model: &Model, items: &mut Vec<SceneItem>) {
    if pits(model).is_empty() && levelled(model).is_empty() {
        return;
    }
    let key = fingerprint(model, items);
    let hit = CACHE
        .lock()
        .ok()
        .and_then(|c| c.iter().find(|c| c.0 == key).cloned());
    let (more, cuts) = match hit {
        Some((_, more, cuts)) => (more, cuts),
        None => {
            let (more, cuts) = build(model, items);
            if let Ok(mut c) = CACHE.lock() {
                c.retain(|c| c.0 != key);
                c.push((key, more.clone(), cuts.clone()));
                if c.len() > 3 {
                    c.remove(0);
                }
            }
            (more, cuts)
        }
    };
    for (i, m) in cuts {
        if let Some(it) = items.get_mut(i) {
            it.mesh = m;
        }
    }
    items.extend(more);
}

/// The fill's items, and the ground's items cut by the pits (by index in
/// `items`).
fn build(model: &Model, items: &[SceneItem]) -> (Vec<SceneItem>, Vec<(usize, TriMesh)>) {
    let pits = pits(model);
    let holes: Vec<(Vec<DVec2>, f64, f64)> = pits.iter().map(|p| (p.1.clone(), p.2, p.3)).collect();
    let mut cuts: Vec<(usize, TriMesh)> = vec![];
    let floors = floors(model, items);
    let mut more = vec![];
    // where the ground is levelled its solid is taken as it was and cut
    // down to each height; what is filled is a solid of its own
    let cutting: Vec<Work> = levelled(model)
        .into_iter()
        .map(|l| l.1)
        .filter(|w| !w.to_ground)
        .collect();
    if !cutting.is_empty() {
        for (k, it) in items.iter().enumerate() {
            let Some(ElementKind::Site(s)) = model.get(it.id).map(|e| &e.kind) else {
                continue;
            };
            if !matches!(s.form, SiteForm::Terrain { .. }) || it.mesh.is_empty() {
                continue;
            }
            let mut was = vec![SceneItem {
                mesh: crate::parts::terrain_mesh_as_was(model, s),
                ..it.clone()
            }];
            crate::scene::apply_cuts(model, &mut was);
            let mut mesh = was.swap_remove(0).mesh;
            for w in &cutting {
                let Some(b) = mesh_box(&mesh) else { break };
                if b.1.z > w.z {
                    mesh = less(mesh, &body(&w.outline, w.z, w.slope, b.1.z - w.z + 0.2));
                }
            }
            cuts.push((k, mesh));
        }
    }
    for (id, outline, z, slope, fill, under) in pits {
        // as high as the ground round it reaches, no higher: a body far
        // above the ground's top leaves the boolean cutting slivers
        let is_terrain = |id: ElementId| {
            matches!(model.get(id).map(|e| &e.kind),
                Some(ElementKind::Site(s)) if matches!(s.form, SiteForm::Terrain { .. }))
        };
        let wide = body(&outline, z, slope, REACH);
        let Some(wb) = mesh_box(&wide) else { continue };
        let top = items
            .iter()
            .filter(|it| is_terrain(it.id))
            .filter_map(|it| mesh_box(&it.mesh))
            .filter(|b| overlap(*b, wb))
            .map(|b| b.1.z)
            .fold(f64::NEG_INFINITY, f64::max);
        if !top.is_finite() || top <= z {
            continue;
        }
        let pit = body(&outline, z, slope, top - z + 0.2);
        let Some(pb) = mesh_box(&pit) else { continue };
        // the ground: the pit dug out of it, the ground kept for the
        // fill's top
        let mut dug = false;
        for (k, it) in items.iter().enumerate() {
            if !is_terrain(it.id) || it.mesh.is_empty() {
                continue;
            }
            let Some(tb) = mesh_box(&it.mesh) else {
                continue;
            };
            if !overlap(tb, pb) {
                continue;
            }
            dug = true;
            match cuts.iter_mut().find(|c| c.0 == k) {
                Some(c) => c.1 = boolean_mesh(&c.1, &pit, BoolOp::Difference),
                None => cuts.push((k, boolean_mesh(&it.mesh, &pit, BoolOp::Difference))),
            }
        }
        if !dug || (fill.is_empty() && under.is_empty()) {
            continue;
        }
        let (glo, ghi) = (pb.0.truncate() - DVec2::ONE, pb.1.truncate() + DVec2::ONE);
        // not levelled: the terrain's own triangles, no grid's edges to
        // draw behind a section
        let ground: Option<TriMesh> = match grounds_as_were(model, glo, ghi, z - 2.0) {
            mut g if cutting.is_empty() && g.len() == 1 => g.pop(),
            _ => below_ground(model, glo, ghi, z - 2.0),
        };
        let house = house_solids(model, items, pb);
        let house: Vec<&TriMesh> = house.iter().collect();
        // the floors' prisms, each less those before it: floors touching
        // or overlapping counted once. Under the floor up to its
        // underside; the tall one is what is not outside the house
        let mut tall: Vec<TriMesh> = vec![];
        let mut under_floor: Vec<TriMesh> = vec![];
        for (f, bottom) in &floors {
            // a millimetre in, so floors side by side leave no faces on
            // one plane for the boolean to trip on
            let p = prism(&shrunk(f, 0.001), z - 1.0, pb.1.z + 1.0);
            if !mesh_box(&p).is_some_and(|b| overlap(b, pb)) {
                continue;
            }
            let less = |p: TriMesh, before: &[TriMesh]| {
                before.iter().fold(p, |m, q| {
                    if mesh_box(&m)
                        .zip(mesh_box(q))
                        .is_some_and(|(a, b)| overlap(a, b))
                    {
                        boolean_mesh(&m, q, BoolOp::Difference)
                    } else {
                        m
                    }
                })
            };
            let mut low = less(prism(f, z - 1.0, *bottom), &tall);
            // never above the ground: raising it is for levelling
            if let Some(g) = &ground {
                let least = g
                    .positions
                    .iter()
                    .filter(|p| p[2] as f64 > z - 1.9)
                    .filter(|p| {
                        creabim_core::polygon::contains(f, DVec2::new(p[0] as f64, p[1] as f64))
                    })
                    .map(|p| p[2] as f64)
                    .fold(f64::INFINITY, f64::min);
                if least < *bottom {
                    low = both(&low, g);
                }
            }
            if !low.is_empty() && *bottom > z {
                under_floor.push(low);
            }
            tall.push(p);
        }
        let (lo2, hi2) = (pb.0.truncate() - DVec2::ONE, pb.1.truncate() + DVec2::ONE);
        // each layer from closed solids first (the pit's slice, the floor's
        // prisms, the house), the ground's surface last: an open or rough
        // ground never spoils more than its own cut
        for (layers, base, inside) in [(&fill, 0usize, false), (&under, 100usize, true)] {
            if layers.is_empty() || (inside && under_floor.is_empty()) {
                continue;
            }
            let mut z0 = z - 1.0;
            let mut zl = z;
            for (i, l) in layers.iter().enumerate() {
                let last = i + 1 == layers.len() || l.thickness <= 0.0;
                let z1 = if last { pb.1.z + 1.0 } else { zl + l.thickness };
                let slice = boolean_mesh(&pit, &block(lo2, hi2, z0, z1), BoolOp::Intersection);
                // closed, simple solids first (the pit's slice, the
                // ground's height field, the floors' prisms), the house's
                // solids last: what the booleans cut cleanly before what
                // they may not
                let pieces: Vec<TriMesh> = if inside {
                    under_floor
                        .iter()
                        .map(|p| boolean_mesh(&slice, p, BoolOp::Intersection))
                        .collect()
                } else {
                    let Some(g) = ground.as_ref() else { break };
                    // under the ground, less the house; what is left round
                    // the house is the fill outside, what is left inside it
                    // (under its floors) is not
                    let mut below = boolean_mesh(&slice, g, BoolOp::Intersection);
                    if let Some(b) = mesh_box(&below) {
                        for p in &tall {
                            if mesh_box(p).is_some_and(|a| overlap(a, b)) {
                                let c = boolean_mesh(&below, p, BoolOp::Difference);
                                if within(&c, b) {
                                    below = c;
                                }
                            }
                        }
                        for h in &house {
                            if mesh_box(h).is_some_and(|a| overlap(a, b)) {
                                let c = boolean_mesh(&below, h, BoolOp::Difference);
                                if within(&c, b) {
                                    below = c;
                                }
                            }
                        }
                    }
                    vec![components(&below)
                        .into_iter()
                        .filter(|c| closed_volume(c) > 0.005 && !under_floors(c, &floors))
                        .fold(TriMesh::default(), |mut m, c| {
                            m.append(&c);
                            m
                        })]
                };
                let mut cut = TriMesh::default();
                for mut piece in pieces {
                    let Some(b) = mesh_box(&piece) else { continue };
                    for h in house.iter().filter(|_| inside) {
                        if mesh_box(h).is_some_and(|a| overlap(a, b)) {
                            let c = boolean_mesh(&piece, h, BoolOp::Difference);
                            if within(&c, b) {
                                piece = c;
                            }
                        }
                    }
                    if closed_volume(&piece) > 1e-4 {
                        cut.append(&piece);
                    }
                }
                if !cut.is_empty() {
                    more.push(layer_item(model, id, base + i, l.material, cut));
                }
                if last {
                    break;
                }
                z0 = z1;
                zl = z1;
            }
        }
    }
    level_fill(model, items, &floors, &holes, &mut more);
    (more, cuts)
}

/// A fill layer's take-off: (pit or levelled place, under the floor, layer, material,
/// volume m³), measured on `scene`.
pub fn volumes(
    model: &Model,
    scene: &[SceneItem],
) -> Vec<(ElementId, bool, usize, Option<ElementId>, f64)> {
    let works: Vec<ElementId> = pits(model)
        .into_iter()
        .map(|p| p.0)
        .chain(levelled(model).into_iter().map(|l| l.0))
        .collect();
    let mut out: Vec<(ElementId, bool, usize, Option<ElementId>, f64)> = vec![];
    for it in scene.iter().filter(|i| works.contains(&i.id)) {
        let Some(l) = it.layer else { continue };
        let (under, i) = (l.index >= 100, l.index % 100);
        let v = closed_volume(&it.mesh);
        match out
            .iter_mut()
            .find(|o| o.0 == it.id && o.1 == under && o.2 == i)
        {
            Some(o) => o.4 += v,
            None => out.push((it.id, under, i, l.material, v)),
        }
    }
    out
}

/// The back-fill's take-off lines: a line for each layer, outside the
/// house and under its floor apart, its volume measured on `scene`.
pub fn takeoff_lines(model: &Model, scene: &[SceneItem]) -> Vec<creabim_core::takeoff::Line> {
    use creabim_core::words::tr;
    let mut out = vec![];
    for (id, under, i, material, v) in volumes(model, scene) {
        let Some(ElementKind::Site(s)) = model.get(id).map(|e| &e.kind) else {
            continue;
        };
        let pit = matches!(s.form, SiteForm::Earthwork { pit: true, .. });
        let (out_layers, under_layers) = layers_of(model, s);
        let layers = if under { under_layers } else { out_layers };
        let Some(l) = layers.get(i) else { continue };
        let name = material
            .and_then(|m| model.get(m))
            .map_or_else(|| tr("Back-fill"), |m| tr(&m.name));
        let top = i + 1 == layers.len() || l.thickness <= 0.0;
        let how = if top {
            tr(if pit {
                "up to the ground"
            } else {
                "down to the ground"
            })
        } else {
            format!("{:.0} mm", l.thickness * 1000.0)
        };
        let place = tr(if under {
            "Back-fill under the floor"
        } else {
            "Back-fill outside the house"
        });
        out.push(creabim_core::takeoff::Line {
            element: id,
            category: "Backfill",
            level: Some(s.level),
            material,
            layer: Some((i, LayerFunction::Substrate)),
            thickness: if top { 0.0 } else { l.thickness },
            quantity: creabim_core::takeoff::Quantity {
                volume: v,
                ..Default::default()
            },
            perimeter: 0.0,
            label: Some(format!("{place} – {name}, {how}")),
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use creabim_core::site::Site;
    use creabim_core::{Element, Transaction};

    #[test]
    fn a_pit_is_filled_in_its_layers_round_the_house_and_under_its_floor() {
        let mut m = creabim_core::sample::sample_house();
        let ground = m
            .levels()
            .min_by(|a, b| a.1.elevation.total_cmp(&b.1.elevation))
            .unwrap()
            .0
            .id;
        let gz = members::elevation(&m, ground);
        // the house's walls' box
        let (lo, hi) = m
            .iter()
            .filter_map(|e| match &e.kind {
                ElementKind::Wall(w) if w.level == ground => Some([w.start, w.end]),
                _ => None,
            })
            .flatten()
            .fold((DVec2::splat(1e9), DVec2::splat(-1e9)), |(a, b), p| {
                (a.min(p), b.max(p))
            });
        let rect = |a: DVec2, b: DVec2| creabim_core::polygon::rectangle(a, b);
        let terrain = Site::terrain(
            ground,
            rect(lo - DVec2::splat(15.0), hi + DVec2::splat(15.0)),
            -0.15,
            3.0,
        );
        let mut pit = Site::earthwork(
            ground,
            rect(lo - DVec2::splat(0.8), hi + DVec2::splat(0.8)),
            -1.2,
            1.0,
            true,
        );
        if let SiteForm::Earthwork {
            fill, fill_under, ..
        } = &mut pit.form
        {
            *fill = vec![
                FillLayer {
                    material: None,
                    thickness: 0.3,
                },
                FillLayer {
                    material: None,
                    thickness: 0.0,
                },
            ];
            *fill_under = vec![FillLayer {
                material: None,
                thickness: 0.0,
            }];
        }
        let pe = Element::new("Pit", ElementKind::Site(pit));
        let pid = pe.id;
        Transaction::new("t")
            .insert(Element::new("Ground", ElementKind::Site(terrain)))
            .insert(pe)
            .apply(&mut m)
            .unwrap();
        let scene = crate::scene::build_scene(&m);
        let v = volumes(&m, &scene);
        let outside: Vec<_> = v.iter().filter(|x| x.0 == pid && !x.1).collect();
        let under: Vec<_> = v.iter().filter(|x| x.0 == pid && x.1).collect();
        assert_eq!(outside.len(), 2, "{v:?}");
        assert!(outside.iter().all(|x| x.4 > 0.1), "{v:?}");
        assert!(!under.is_empty() && under[0].4 > 0.0, "{v:?}");
        // the bottom layer is about its thickness over the pit's ring
        // round the house
        let _ = gz;
        let lines = takeoff_lines(&m, &scene);
        assert_eq!(lines.len(), 3);
        assert!(
            lines[0].label.as_deref().unwrap().ends_with("300 mm"),
            "{:?}",
            lines[0].label
        );
    }

    /// A house of one slab 10 × 8 m, its underside at −0,3, on ground
    /// falling from −0,2 to −1,2 m, with a pit to −1 under it.
    fn on_a_slope(more: Vec<Site>) -> (Model, Vec<ElementId>) {
        let lv = Element::new(
            "1.NP",
            ElementKind::Level(creabim_core::Level {
                elevation: 0.0,
                height: 3.0,
            }),
        );
        let level = lv.id;
        let rect = |a: f64, b: f64, c: f64, d: f64| {
            creabim_core::polygon::rectangle(DVec2::new(a, b), DVec2::new(c, d))
        };
        let mut ground = Site::terrain(level, rect(-20.0, -20.0, 30.0, 28.0), 0.0, 3.0);
        if let SiteForm::Terrain { points, .. } = &mut ground.form {
            for x in 0..=10 {
                for y in 0..=8 {
                    let x = -20.0 + 5.0 * x as f64;
                    let z = -0.2 - (x / 10.0).clamp(0.0, 1.0);
                    points.push(DVec3::new(x, -20.0 + 6.0 * y as f64, z));
                }
            }
        }
        let slab: creabim_core::Slab = serde_json::from_value(serde_json::json!({
            "level": level,
            "boundary": rect(0.0, 0.0, 10.0, 8.0),
            "thickness": 0.3,
        }))
        .unwrap();
        let mut els = vec![
            lv,
            Element::new("Terén", ElementKind::Site(ground)),
            Element::new("Doska", ElementKind::Slab(slab)),
        ];
        let mut ids = vec![];
        for mut s in more {
            s.level = level;
            let e = Element::new("Práca", ElementKind::Site(s));
            ids.push(e.id);
            els.push(e);
        }
        (Model::from_elements(els).unwrap(), ids)
    }

    fn work(pit: bool, z: f64, fill: &[f64], under: &[f64]) -> Site {
        let o = creabim_core::polygon::rectangle(DVec2::new(-1.0, -1.0), DVec2::new(11.0, 9.0));
        let mut s = Site::earthwork(ElementId::new(), o, z, 1.0, pit);
        let layers = |t: &[f64]| {
            t.iter()
                .map(|t| FillLayer {
                    material: None,
                    thickness: *t,
                })
                .collect::<Vec<_>>()
        };
        if let SiteForm::Earthwork {
            fill: f,
            fill_under: u,
            ..
        } = &mut s.form
        {
            *f = layers(fill);
            *u = layers(under);
        }
        s
    }

    fn top_of(scene: &[SceneItem], id: ElementId) -> f64 {
        scene
            .iter()
            .filter(|i| i.id == id)
            .filter_map(|i| mesh_box(&i.mesh))
            .fold(f64::NEG_INFINITY, |a, b| a.max(b.1.z))
    }

    #[test]
    fn a_pit_only_digs() {
        let (m, ids) = on_a_slope(vec![work(true, -1.0, &[], &[])]);
        let (m0, _) = on_a_slope(vec![]);
        let ground = |m: &Model| {
            crate::scene::build_scene(m)
                .iter()
                .filter(|i| matches!(m.get(i.id).map(|e| &e.kind), Some(ElementKind::Site(_))))
                .map(|i| closed_volume(&i.mesh))
                .sum::<f64>()
        };
        let cut = creabim_core::earthworks::schedule(&m).1[0].cut;
        let less = ground(&m0) - ground(&m);
        assert!(
            cut > 10.0 && (less - cut).abs() < 0.05 * cut,
            "{less} {cut}"
        );
        assert!(
            volumes(&m, &crate::scene::build_scene(&m)).is_empty(),
            "{ids:?}"
        );
    }

    #[test]
    fn a_pits_old_fill_stays_under_the_ground() {
        // the ground is at −1,2 on one side: the fill set on the pit used
        // to rise there to the slab at −0,3 (RD Sklenár, George 2026-12-31)
        let (m, ids) = on_a_slope(vec![work(true, -1.0, &[0.0], &[0.0])]);
        let scene = crate::scene::build_scene(&m);
        for i in scene.iter().filter(|i| i.id == ids[0]) {
            for p in &i.mesh.positions {
                let g = -0.2 - (p[0] as f64 / 10.0).clamp(0.0, 1.0);
                assert!((p[2] as f64) < g + 0.02, "{p:?} above the ground {g}");
            }
        }
        assert!(!volumes(&m, &scene).is_empty());
    }

    #[test]
    fn levelling_fills_the_pit_and_up_to_its_height_in_layers() {
        let (m, ids) = on_a_slope(vec![
            work(true, -1.0, &[], &[]),
            work(false, -0.1, &[0.2, 0.0], &[0.15, 0.3, 0.0]),
        ]);
        let scene = crate::scene::build_scene(&m);
        let v = volumes(&m, &scene);
        assert!(v.iter().all(|x| x.0 == ids[1]), "{v:?}");
        assert_eq!(v.iter().filter(|x| !x.1).count(), 2, "{v:?}");
        let under: Vec<f64> = v.iter().filter(|x| x.1).map(|x| x.4).collect();
        assert_eq!(under.len(), 3, "{v:?}");
        // under the whole slab: 80 m² × 0,15 and × 0,3
        assert!((under[0] - 12.0).abs() < 0.1, "{v:?}");
        assert!((under[1] - 24.0).abs() < 0.2, "{v:?}");
        // up to its height, no higher
        assert!((top_of(&scene, ids[1]) + 0.1).abs() < 1e-3);
        // the solids and the schedule's cells agree
        let t = &creabim_core::earthworks::schedule(&m).1;
        assert_eq!((t[0].fill, t[0].backfill), (0.0, 0.0));
        let all: f64 = v.iter().map(|x| x.4).sum();
        let cells = t[1].fill + t[1].backfill;
        assert!((all - cells).abs() < 0.03 * all, "{all} {cells} {t:?}");
    }

    #[test]
    fn a_fill_up_to_the_ground_leaves_the_ground_as_it_was() {
        let mut f = work(false, 5.0, &[0.2, 0.0], &[]);
        if let SiteForm::Earthwork { to_ground, .. } = &mut f.form {
            *to_ground = true;
        }
        let (m, ids) = on_a_slope(vec![work(true, -1.0, &[], &[]), f]);
        let scene = crate::scene::build_scene(&m);
        for i in scene.iter().filter(|i| i.id == ids[1]) {
            for p in &i.mesh.positions {
                let g = -0.2 - (p[0] as f64 / 10.0).clamp(0.0, 1.0);
                assert!((p[2] as f64) < g + 0.02, "{p:?} above the ground {g}");
            }
        }
        let all: f64 = volumes(&m, &scene).iter().map(|x| x.4).sum();
        let t = &creabim_core::earthworks::schedule(&m).1[1];
        assert!(
            all > 1.0 && (all - t.backfill).abs() < 0.04 * all,
            "{all} {t:?}"
        );
        assert!(t.fill < 1e-6, "{t:?}");
    }
}
