//! A building pit's back-fill (George 2026-12-03, "Zásyp"): what of the
//! pit under the ground the house does not take, filled again in layers
//! from the bottom up, each of a material from the library and so thick,
//! the top one up to the ground. Outside the house and under its floor
//! (between the footings) apart, each with its own layers. The pit is dug
//! out of the ground's solid, so a section shows it filled in layers.

use crate::scene::{boolean_mesh_anew as boolean_mesh, closed_volume, SceneItem, PLAIN_SURFACE};
use crate::triangulate::triangulate;
use crate::TriMesh;
use creabim_core::site::{FillLayer, SiteForm};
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

/// The pits with a back-fill set: (pit, its outline, bottom, slope, fill
/// outside, fill under the floor).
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
                } if boundary.len() > 2 && !(fill.is_empty() && fill_under.is_empty()) => Some((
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
    if pits(model).is_empty() {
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
    let mut cuts: Vec<(usize, TriMesh)> = vec![];
    let floors = floors(model, items);
    let mut more = vec![];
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
        if !dug {
            continue;
        }
        let ground: Option<TriMesh> = below_ground(
            model,
            pb.0.truncate() - DVec2::ONE,
            pb.1.truncate() + DVec2::ONE,
            z - 2.0,
        );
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
            let low = less(prism(f, z - 1.0, *bottom), &tall);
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
                    let material = l.material;
                    let (color, surface) = material
                        .and_then(|m| match &model.get(m)?.kind {
                            ElementKind::Material(m) => Some((m.color, m.surface())),
                            _ => None,
                        })
                        .unwrap_or(([0.62, 0.55, 0.45], PLAIN_SURFACE));
                    more.push(SceneItem {
                        id,
                        mesh: cut,
                        color,
                        surface,
                        ghost: false,
                        layer: Some(crate::scene::LayerPart {
                            index: base + i,
                            material,
                            function: LayerFunction::Substrate,
                            core: false,
                            priority: 9,
                        }),
                        finish: None,
                    });
                }
                if last {
                    break;
                }
                z0 = z1;
                zl = z1;
            }
        }
    }
    (more, cuts)
}

/// A back-fill layer's take-off: (pit, under the floor, layer, material,
/// volume m³), measured on `scene`.
pub fn volumes(
    model: &Model,
    scene: &[SceneItem],
) -> Vec<(ElementId, bool, usize, Option<ElementId>, f64)> {
    let pits: Vec<ElementId> = pits(model).into_iter().map(|p| p.0).collect();
    let mut out: Vec<(ElementId, bool, usize, Option<ElementId>, f64)> = vec![];
    for it in scene.iter().filter(|i| pits.contains(&i.id)) {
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
        let SiteForm::Earthwork {
            fill, fill_under, ..
        } = &s.form
        else {
            continue;
        };
        let layers = if under { fill_under } else { fill };
        let Some(l) = layers.get(i) else { continue };
        let name = material
            .and_then(|m| model.get(m))
            .map_or_else(|| tr("Back-fill"), |m| tr(&m.name));
        let top = i + 1 == layers.len() || l.thickness <= 0.0;
        let how = if top {
            tr("up to the ground")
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
}
