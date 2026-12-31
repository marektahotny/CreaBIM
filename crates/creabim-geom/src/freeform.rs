//! The bodies of free forms ([`creabim_core::freeform`]): made of the shape
//! an element had, and shown split into its build-up's layers with its
//! doors, windows and holes cut out.

use crate::mesh::TriMesh;
use crate::plan::{Pen, PlanItem};
use crate::scene::{boolean_mesh, edit_mesh_to_tri, polygons_mesh, slab_mesh, sloped};
use creabim_core::assembly::{self, Assembly, Band};
use creabim_core::{
    csg, meshclean, BoolOp, EditMesh, Element, ElementId, ElementKind, FreeMesh, Model, Opening,
    Transaction, Wall,
};
use glam::{DVec2, DVec3};
use std::collections::HashMap;

/// Corners are kept to a hundredth of a millimetre: the drawings' meshes
/// are of single precision.
const GRID: f64 = 1e-5;

/// Past everything a body can have.
const FAR: f64 = 200.0;

/// `ids` turned into free forms of the shape they have now, as one step.
pub fn convert(model: &Model, ids: &[ElementId]) -> Result<Transaction, String> {
    let joins = creabim_core::wall_joins(model);
    let mut tx = Transaction::new("Turn into a free form");
    for id in ids {
        let Some(e) = model.get(*id) else { continue };
        if let Some(why) = creabim_core::freeform::refusal(model, e) {
            return Err(format!("{}: {}", e.name, creabim_core::words::tr(why)));
        }
        let shape = shape_of(model, e, &joins)
            .map(|m| to_edit(&m))
            .filter(|m| m.validate().is_ok() && m.volume() > 1e-9)
            .ok_or_else(|| {
                format!(
                    "{}: {}",
                    e.name,
                    creabim_core::words::tr("It has no solid shape to turn into a free form.")
                )
            })?;
        let after = creabim_core::freeform::with_body(model, e, &shape);
        tx = tx.replace(e.clone(), after);
    }
    Ok(tx)
}

/// The solid `e`'s sizes give, its openings and holes not cut.
fn shape_of(
    model: &Model,
    e: &Element,
    joins: &HashMap<ElementId, creabim_core::WallEnds>,
) -> Option<TriMesh> {
    let layers = assembly::assembly_of(model, e).map(|(_, a)| a);
    match &e.kind {
        ElementKind::Wall(w) => {
            let z = model.level(w.level)?.elevation;
            let ends = joins.get(&e.id).cloned().unwrap_or_default();
            let top = creabim_core::walls::wall_profile(model, w);
            let piece = |band: (f64, f64), core: bool, ext: [f64; 2], vext: [f64; 2]| {
                crate::wall::wall_layer_mesh_v(
                    w,
                    z,
                    &[],
                    &ends,
                    top.as_ref(),
                    band,
                    core,
                    ext,
                    vext,
                )
            };
            let t = w.thickness / 2.0;
            let whole = || piece((-t, t), false, [0.0; 2], [0.0; 2]);
            // neighbouring layers that end alike are one piece
            let mut runs: Vec<Band> = vec![];
            for b in layers
                .map(|a| assembly::wall_bands(a, w))
                .unwrap_or_default()
            {
                match runs.last_mut() {
                    Some(r) if r.core == b.core && r.ext == b.ext && r.vext == b.vext => {
                        r.s0 = r.s0.min(b.s0);
                        r.s1 = r.s1.max(b.s1);
                    }
                    _ => runs.push(b),
                }
            }
            if runs.is_empty() {
                return Some(whole());
            }
            glued(
                runs.iter()
                    .map(|b| piece((b.s0, b.s1), b.core, b.ext, b.vext))
                    .collect(),
            )
            .or_else(|| Some(whole()))
        }
        ElementKind::Slab(s) => {
            let top = s.top(model.level(s.level)?.elevation);
            let k = s.slope_factor();
            let piece = |outline: &[DVec2], d0: f64, d1: f64| {
                sloped(s, slab_mesh(outline, top - d0 * k, (d1 - d0) * k))
            };
            let mut runs: Vec<(Vec<DVec2>, f64, f64)> = vec![];
            for b in layers
                .map(|a| assembly::depth_bands(a, s.thickness))
                .unwrap_or_default()
            {
                let outline = s.layer_outline(b.index);
                match runs.last_mut() {
                    Some(r) if r.0 == outline => r.2 = b.s1,
                    _ => runs.push((outline, b.s0, b.s1)),
                }
            }
            let whole = || piece(&s.outline(), 0.0, s.thickness);
            if runs.is_empty() {
                return Some(whole());
            }
            glued(runs.iter().map(|(o, a, b)| piece(o, *a, *b)).collect()).or_else(|| Some(whole()))
        }
        ElementKind::Roof(r) => {
            let base = r.base(model);
            let tv = r.vertical_thickness();
            let k = tv / r.thickness.max(1e-9);
            let mut runs: Vec<(Vec<DVec2>, usize, f64, f64)> = vec![];
            for b in layers
                .map(|a| assembly::depth_bands(a, r.thickness))
                .unwrap_or_default()
            {
                let eaves = r.layer_eaves(b.index);
                match runs.last_mut() {
                    Some(x) if x.0 == eaves => x.3 = b.s1,
                    _ => runs.push((eaves, b.index, b.s0, b.s1)),
                }
            }
            if runs.len() < 2 {
                return Some(crate::members::roof_mesh(r, base));
            }
            glued(
                runs.iter()
                    .map(|(_, i, a, b)| {
                        crate::members::roof_layer_mesh(r, base, tv - b * k, tv - a * k, Some(*i))
                    })
                    .collect(),
            )
            .or_else(|| Some(crate::members::roof_mesh(r, base)))
        }
        ElementKind::Stair(st) => {
            let mut p = crate::members::stair_parts(st, st.base(model), st.rise(model));
            p.carrier.append(&p.treads);
            p.carrier.append(&p.risers);
            Some(p.carrier)
        }
        ElementKind::Column(_) | ElementKind::Beam(_) => {
            crate::members::member_mesh(model, e).map(|m| m.0)
        }
        _ => None,
    }
}

/// Pieces lying against each other as one solid; none when that fails.
fn glued(mut pieces: Vec<TriMesh>) -> Option<TriMesh> {
    if pieces.len() < 2 {
        return pieces.pop();
    }
    let sum: f64 = pieces.iter().map(TriMesh::volume).sum();
    let one = pieces
        .iter()
        .skip(1)
        .fold(pieces[0].clone(), |m, p| boolean_mesh(&m, p, BoolOp::Union));
    ((one.volume() - sum).abs() <= 0.002 * sum.abs()).then_some(one)
}

/// Loose triangles as a mesh to edit: whole faces with shared corners.
fn to_edit(m: &TriMesh) -> EditMesh {
    let round = |v: f32| (f64::from(v) / GRID).round() * GRID;
    let mut out = EditMesh {
        vertices: m
            .positions
            .iter()
            .map(|p| DVec3::new(round(p[0]), round(p[1]), round(p[2])))
            .collect(),
        faces: m.indices.chunks_exact(3).map(<[u32]>::to_vec).collect(),
    };
    meshclean::weld(&mut out, 2.0 * GRID);
    meshclean::merge_rounded(&mut out, 3.0 * GRID);
    meshclean::drop_straight_vertices(&mut out, 3.0 * GRID);
    meshclean::dissolve_slivers(&mut out, 3.0 * GRID);
    meshclean::flatten(&mut out, 10.0 * GRID);
    out
}

/// Free form `e`'s whole body in model coordinates, nothing cut out.
pub fn uncut(model: &Model, e: &Element) -> Option<TriMesh> {
    placed(model, e).map(|m| edit_mesh_to_tri(&m, DVec3::ZERO))
}

/// [`uncut`] as it is edited, to full precision.
fn placed(model: &Model, e: &Element) -> Option<EditMesh> {
    let f = &e.free.as_deref()?.body;
    let up = f
        .level
        .and_then(|l| model.level(l))
        .map_or(0.0, |l| l.elevation);
    let at = f.origin + DVec3::Z * up;
    let mut m = f.evaluated().mesh;
    m.vertices.iter_mut().for_each(|v| *v += at);
    Some(m)
}

/// A mesh's triangles, but those of no width: which way one of them faces
/// says nothing, and a boolean would cut by it.
fn wide_triangles(m: &EditMesh) -> impl Iterator<Item = [u32; 3]> + '_ {
    (0..m.faces.len())
        .flat_map(|f| m.face_triangles(f))
        .filter(|t| meshclean::narrowness(t.map(|v| m.vertices[v as usize])) > GRID)
}

/// A mesh's triangles for a boolean.
fn triangles(m: &EditMesh) -> Vec<csg::Polygon> {
    wide_triangles(m)
        .filter_map(|t| csg::Polygon::new(t.map(|v| m.vertices[v as usize]).to_vec()))
        .collect()
}

/// The face of free form `e`'s body a point of its picture lies on, the
/// picture facing `normal` there: its layers and the holes cut in it have
/// faces of their own.
pub fn face_at(model: &Model, e: &Element, point: DVec3, normal: DVec3) -> Option<usize> {
    let f = &e.free.as_deref()?.body;
    let up = f
        .level
        .and_then(|l| model.level(l))
        .map_or(0.0, |l| l.elevation);
    face_of_body(f, up, point, normal)
}

/// [`face_at`] of a body on a level `up` high.
pub fn face_of_body(f: &FreeMesh, up: f64, point: DVec3, normal: DVec3) -> Option<usize> {
    const NEAR: f64 = 2e-3;
    let at = f.origin + DVec3::Z * up;
    let ev = f.evaluated();
    (0..ev.mesh.faces.len())
        .filter(|i| ev.mesh.face_normal(*i).dot(normal) > 0.999)
        .find(|i| {
            ev.mesh.face_triangles(*i).iter().any(|t| {
                let [a, b, c] = t.map(|v| ev.mesh.vertices[v as usize] + at);
                let n = (b - a).cross(c - a).normalize_or_zero();
                (point - a).dot(n).abs() < NEAR
                    && [(a, b), (b, c), (c, a)].iter().all(|(p, q)| {
                        (*q - *p).normalize_or_zero().cross(point - *p).dot(n) > -NEAR
                    })
            })
        })
        .and_then(|i| ev.source.get(i).copied().flatten())
}

/// Free form `e`'s body in model coordinates, one solid, its doors,
/// windows and holes cut out of it.
pub fn body(model: &Model, e: &Element) -> Option<TriMesh> {
    let whole = uncut(model, e)?;
    Some(match &e.kind {
        ElementKind::Wall(w) => {
            let z = model.level(w.level)?.elevation;
            let owned = creabim_core::curtain::wall_openings(model, e.id);
            cut_openings(whole, w, z, &owned.iter().collect::<Vec<_>>())
        }
        ElementKind::Slab(_) | ElementKind::Roof(_) => cut_plate(model, e, whole),
        _ => whole,
    })
}

fn cut_plate(model: &Model, e: &Element, m: TriMesh) -> TriMesh {
    let holes = creabim_core::slab::holes_of(model, e);
    let m = crate::members::cut_holes(m, &holes);
    match e.kind {
        ElementKind::Roof(_) => crate::roofwindow::cut_roof(model, e, m),
        _ => m,
    }
}

/// A box in wall `w`: along it, up from its base and across it.
fn wall_box(w: &Wall, z0: f64, u: (f64, f64), v: (f64, f64), s: (f64, f64)) -> EditMesh {
    // round the arc on a curved wall
    let n = if w.is_arc() { 8 } else { 1 };
    let us: Vec<f64> = (0..=n)
        .map(|i| u.0 + (u.1 - u.0) * f64::from(i) / f64::from(n))
        .collect();
    let mut outline: Vec<DVec2> = us.iter().map(|u| w.place(*u, s.0)).collect();
    outline.extend(us.iter().rev().map(|u| w.place(*u, s.1)));
    if creabim_core::polygon::signed_area2(&outline) < 0.0 {
        outline.reverse();
    }
    let k = outline.len() as u32;
    let mut faces: Vec<Vec<u32>> = vec![(0..k).rev().collect(), (k..2 * k).collect()];
    faces.extend((0..k).map(|i| {
        let j = (i + 1) % k;
        vec![i, j, j + k, i + k]
    }));
    EditMesh {
        vertices: [v.0, v.1]
            .iter()
            .flat_map(|v| outline.iter().map(|p| p.extend(z0 + v)).collect::<Vec<_>>())
            .collect(),
        faces,
    }
}

fn cut_openings(mesh: TriMesh, w: &Wall, level_z: f64, openings: &[&Opening]) -> TriMesh {
    let z0 = level_z + w.base_offset;
    let mut out = mesh;
    for o in openings {
        let Some(c) = crate::wall::Cut::of(o, w) else {
            continue;
        };
        let clear = if crate::opening::cuts_round(o, w) {
            crate::opening::ROUND_CLEAR
        } else {
            0.0
        };
        // through whatever the body's thickness is; a niche from its face
        // to its back
        let t = w.thickness / 2.0;
        let out_by = if w.is_arc() { 0.05 } else { 1.0 };
        let across = if o.is_niche() {
            let Some((a, b)) = o.niche_span(w) else {
                continue;
            };
            (
                if a <= -t + 1e-6 { a - out_by } else { a },
                if b >= t - 1e-6 { b + out_by } else { b },
            )
        } else {
            (-t - out_by, t + out_by)
        };
        // a door standing on the body's bottom cuts on through it
        let low = out.bounds().map_or(z0, |b| f64::from(b.0.z));
        let under = if c.v0 < 1e-6 && low > z0 - 1e-4 {
            0.05
        } else {
            0.0
        };
        let tool = wall_box(
            w,
            z0,
            (c.u0 - clear, c.u1 + clear),
            (c.v0 - clear - under, c.v1 + clear),
            across,
        );
        let tool = edit_mesh_to_tri(&tool, DVec3::ZERO);
        out = boolean_mesh(&out, &tool, BoolOp::Difference);
    }
    out
}

/// The layers' solids, if together they are the whole.
fn sound(parts: Vec<(Band, TriMesh)>, whole: &TriMesh) -> Vec<(Band, TriMesh)> {
    // about its own middle: what a boolean leaves open at a seam is then
    // as small as the seam, however far from the origin the body stands
    let middle = whole.positions.iter().fold(DVec3::ZERO, |a, p| {
        a + glam::Vec3::from(*p).as_dvec3() / whole.positions.len().max(1) as f64
    });
    let volume = |m: &TriMesh| -> f64 {
        m.indices
            .chunks_exact(3)
            .map(|t| {
                let [a, b, c] = [t[0], t[1], t[2]]
                    .map(|i| glam::Vec3::from(m.positions[i as usize]).as_dvec3() - middle);
                a.dot(b.cross(c)) / 6.0
            })
            .sum()
    };
    let v = volume(whole);
    let sum: f64 = parts.iter().map(|p| volume(&p.1)).sum();
    if (sum - v).abs() <= 0.01 * v.abs().max(1e-6) {
        return parts;
    }
    // one solid of what carries it, rather than a wrong split
    let of = parts
        .iter()
        .map(|p| p.0)
        .find(|b| b.core)
        .or_else(|| parts.first().map(|p| p.0));
    of.map(|b| vec![(b, whole.clone())]).unwrap_or_default()
}

/// Free wall `e`'s layers: its body cut by the planes between the
/// build-up's layers, the outermost ones taking all that lies past them.
/// None when it is no free form.
pub fn wall_layers(
    model: &Model,
    e: &Element,
    w: &Wall,
    a: &Assembly,
    openings: &[&Opening],
) -> Option<Vec<(Band, TriMesh)>> {
    let solid = placed(model, e)?;
    let whole = edit_mesh_to_tri(&solid, DVec3::ZERO);
    let z = model.level(w.level)?.elevation;
    let bands: Vec<Band> = assembly::wall_bands(a, w)
        .into_iter()
        .filter(|b| b.s1 - b.s0 > 1e-9)
        .collect();
    let (lo, hi) = bands
        .iter()
        .fold((f64::MAX, f64::MIN), |(x, y), b| (x.min(b.s0), y.max(b.s1)));
    // past the wall's faces and ends; round an arc only as far as it goes
    let (far, along) = if w.is_arc() {
        (0.5, (0.0, w.length()))
    } else {
        (FAR, (-FAR, w.length() + FAR))
    };
    let parts = bands
        .iter()
        .map(|b| {
            let s = (
                if b.s0 <= lo + 1e-9 { lo - far } else { b.s0 },
                if b.s1 >= hi - 1e-9 { hi + far } else { b.s1 },
            );
            if s == (lo - far, hi + far) {
                return (*b, whole.clone());
            }
            let strip = wall_box(w, z, along, (-FAR, FAR), s);
            let m = csg::boolean(triangles(&solid), triangles(&strip), BoolOp::Intersection);
            (*b, polygons_mesh(&m))
        })
        .collect();
    Some(
        sound(parts, &whole)
            .into_iter()
            .map(|(b, m)| (b, cut_openings(m, w, z, openings)))
            .filter(|(_, m)| !m.is_empty())
            .collect(),
    )
}

/// Free slab's or roof's layers: they follow the body's top, the lowest
/// one taking all under it.
pub fn plate_layers(model: &Model, e: &Element, a: &Assembly) -> Vec<(Band, TriMesh)> {
    let (Some(solid), Some(t)) = (placed(model, e), creabim_core::freeform::plate_thickness(e))
    else {
        return vec![];
    };
    let whole = edit_mesh_to_tri(&solid, DVec3::ZERO);
    let bands: Vec<Band> = assembly::depth_bands(a, t)
        .into_iter()
        .filter(|b| b.s1 - b.s0 > 1e-9)
        .collect();
    // layers whose edges were moved by hand stand out as steps
    let stepped = match &e.kind {
        ElementKind::Slab(s) => bands
            .iter()
            .any(|b| s.layer_outline(b.index) != s.outline()),
        ElementKind::Roof(r) => bands
            .iter()
            .any(|b| r.layer_eaves(b.index) != r.eave_outline()),
        _ => false,
    };
    let tops = Tops::of(&solid, if stepped { t } else { 0.0 });
    let last = bands.len().saturating_sub(1);
    // a plain plate, its underside right under its top: by its corners
    if let Some(parts) = (!stepped && last > 0)
        .then(|| tops.plate(&solid, &bands))
        .flatten()
    {
        return parts
            .into_iter()
            .map(|(b, m)| (b, cut_plate(model, e, m)))
            .filter(|(_, m)| !m.is_empty())
            .collect();
    }
    let parts = bands
        .iter()
        .enumerate()
        .map(|(i, b)| {
            if last == 0 {
                return (*b, whole.clone());
            }
            let to = if i == last { FAR } else { b.s1 };
            let mut m = TriMesh::default();
            for shell in tops.shells(b.s0, to) {
                m.append(&polygons_mesh(&csg::boolean(
                    triangles(&solid),
                    triangles(&shell),
                    BoolOp::Intersection,
                )));
            }
            (*b, m)
        })
        .collect();
    sound(parts, &whole)
        .into_iter()
        .map(|(b, m)| (b, cut_plate(model, e, m)))
        .filter(|(_, m)| !m.is_empty())
        .collect()
}

/// How high triangle `t` is at `p` in plan, if it reaches there.
fn height_at(t: &[DVec3; 3], p: DVec2) -> Option<f64> {
    let [a, b, c] = *t;
    let n = (b - a).cross(c - a);
    let inside = [(a, b), (b, c), (c, a)].iter().all(|(q, r)| {
        let e = (*r - *q).truncate();
        e.normalize_or_zero().perp_dot(p - q.truncate()) * n.z.signum() > -10.0 * GRID
    });
    inside.then(|| a.z - (n.truncate().dot(p - a.truncate())) / n.z)
}

/// What of a body faces up.
struct Tops {
    points: Vec<DVec3>,
    /// How much taller upright than square to its slope a thickness is at
    /// each point.
    k: Vec<f64>,
    /// Triangles and how deep under the body's main top each one starts
    /// (a layer standing out past those over it).
    faces: Vec<([u32; 3], f64)>,
}

impl Tops {
    fn of(m: &EditMesh, steps: f64) -> Tops {
        Tops::steeper(m, steps, 0.1)
    }

    /// [`Tops::of`], of the faces whose normals rise more than `least`.
    fn steeper(m: &EditMesh, steps: f64, least: f64) -> Tops {
        let mut mesh = EditMesh {
            vertices: m.vertices.clone(),
            faces: wide_triangles(m).map(|t| t.to_vec()).collect(),
        };
        meshclean::weld(&mut mesh, GRID);
        let points = mesh.vertices;
        let mut faces: Vec<([u32; 3], DVec3)> = vec![];
        for f in &mesh.faces {
            let [a, b, c] = [f[0], f[1], f[2]];
            let at = |i: u32| points[i as usize];
            let n = (at(b) - at(a)).cross(at(c) - at(a)).normalize_or_zero();
            if n.z > least {
                faces.push(([a, b, c], n));
            }
        }
        let mut k = vec![(0.0, 0.0); points.len()];
        for (f, n) in &faces {
            for v in f {
                k[*v as usize].0 += 1.0 / n.z;
                k[*v as usize].1 += 1.0;
            }
        }
        let planes: Vec<(DVec3, f64)> = faces
            .iter()
            .map(|(f, n)| (*n, n.dot(points[f[0] as usize])))
            .collect();
        let faces = faces
            .iter()
            .zip(&planes)
            .map(|((f, n), (_, d))| {
                let under = planes
                    .iter()
                    .filter(|(o, _)| o.dot(*n) > 1.0 - 1e-6)
                    .map(|(_, e)| e - d)
                    .filter(|x| *x > 1e-4 && *x <= steps + 1e-4)
                    .fold(0.0, f64::max);
                (*f, under)
            })
            .collect();
        Tops {
            points,
            k: k.into_iter()
                .map(|(s, n)| if n > 0.0 { s / n } else { 1.0 })
                .collect(),
            faces,
        }
    }

    /// The layers of a body that stands upright from an underside under all
    /// of its top, each corner's as deep as the body is there; none when
    /// the body is not so.
    fn plate(&self, m: &EditMesh, bands: &[Band]) -> Option<Vec<(Band, TriMesh)>> {
        let under: Vec<[DVec3; 3]> = wide_triangles(m)
            .map(|t| t.map(|v| m.vertices[v as usize]))
            .filter(|[a, b, c]| (*b - *a).cross(*c - *a).normalize_or_zero().z < -1e-3)
            .collect();
        let used: std::collections::HashSet<u32> =
            self.faces.iter().flat_map(|(f, _)| *f).collect();
        let mut deep = vec![0.0; self.points.len()];
        for v in used {
            let p = self.points[v as usize];
            deep[v as usize] = under
                .iter()
                .filter_map(|t| Some(p.z - height_at(t, p.truncate())?))
                .filter(|d| *d > GRID)
                .min_by(f64::total_cmp)?;
        }
        let all: Vec<[u32; 3]> = self.faces.iter().map(|(f, _)| *f).collect();
        let last = bands.len() - 1;
        let at = |s: f64| -> Vec<f64> {
            (0..deep.len())
                .map(|v| (s * self.k[v]).min(deep[v]))
                .collect()
        };
        let mut sum = 0.0;
        let parts: Vec<(Band, TriMesh)> = bands
            .iter()
            .enumerate()
            .map(|(i, b)| {
                let to = if i == last { deep.clone() } else { at(b.s1) };
                let solid = self.between(&all, &at(b.s0), &to);
                sum += solid.volume();
                (*b, edit_mesh_to_tri(&solid, DVec3::ZERO))
            })
            .collect();
        let whole = m.volume();
        ((sum - whole).abs() <= 1e-3 * whole.abs()).then_some(parts)
    }

    /// The closed solids between depths `from` and `to` under the top.
    fn shells(&self, from: f64, to: f64) -> Vec<EditMesh> {
        let mut depths: Vec<f64> = vec![];
        for (_, d) in &self.faces {
            if !depths.iter().any(|x| (x - d).abs() < 1e-4) {
                depths.push(*d);
            }
        }
        depths
            .into_iter()
            .filter_map(|under| {
                let (a, b) = (from - under, to - under);
                // a step starts at its own layer
                let a = a.max(0.0);
                (b > 1e-4).then(|| self.shell(under, a, b))
            })
            .collect()
    }

    fn shell(&self, under: f64, from: f64, to: f64) -> EditMesh {
        let mine: Vec<[u32; 3]> = self
            .faces
            .iter()
            .filter(|(_, d)| (d - under).abs() < 1e-4)
            .map(|(f, _)| *f)
            .collect();
        let depth = |d: f64| -> Vec<f64> { self.k.iter().map(|k| d * k).collect() };
        self.between(&mine, &depth(from), &depth(to))
    }

    /// The closed solid under top triangles `mine` between two depths, one
    /// for each corner.
    fn between(&self, mine: &[[u32; 3]], from: &[f64], to: &[f64]) -> EditMesh {
        let at = |v: u32, d: &[f64]| self.points[v as usize] - DVec3::Z * d[v as usize];
        let edges: std::collections::HashSet<(u32, u32)> = mine
            .iter()
            .flat_map(|f| [(f[0], f[1]), (f[1], f[2]), (f[2], f[0])])
            .collect();
        let mut m = EditMesh::default();
        let mut add = |corners: &[DVec3]| {
            let first = m.vertices.len() as u32;
            m.vertices.extend(corners);
            m.faces
                .push((first..first + corners.len() as u32).collect());
        };
        for [a, b, c] in mine {
            add(&[at(*a, from), at(*b, from), at(*c, from)]);
            add(&[at(*c, to), at(*b, to), at(*a, to)]);
        }
        for &(a, b) in &edges {
            if !edges.contains(&(b, a)) {
                add(&[at(a, to), at(b, to), at(b, from), at(a, from)]);
            }
        }
        m
    }
}

/// The lowest and highest point of free form `e`, in model coordinates.
pub fn span(model: &Model, e: &Element) -> Option<(f64, f64)> {
    let (lo, hi) = uncut(model, e)?.bounds()?;
    Some((f64::from(lo.z), f64::from(hi.z)))
}

/// An edge of free form `e` seen from above.
pub struct SeenEdge {
    pub a: DVec3,
    pub b: DVec3,
    /// The end of a face, not a fold between two.
    pub outline: bool,
}

/// The edges of free form `e` seen from above, each place in plan once.
pub fn seen_edges(model: &Model, e: &Element) -> Vec<SeenEdge> {
    placed(model, e).map_or(vec![], |m| edges_of(&Tops::of(&m, 0.0)))
}

fn edges_of(tops: &Tops) -> Vec<SeenEdge> {
    let mut faces: HashMap<(u32, u32), Vec<DVec3>> = HashMap::new();
    let mut order: Vec<(u32, u32)> = vec![];
    for (f, _) in &tops.faces {
        let [a, b, c] = f.map(|i| tops.points[i as usize]);
        let n = (b - a).cross(c - a).normalize_or_zero();
        for (a, b) in [(f[0], f[1]), (f[1], f[2]), (f[2], f[0])] {
            let k = (a.min(b), a.max(b));
            faces.entry(k).or_default().push(n);
            if !order.contains(&k) {
                order.push(k);
            }
        }
    }
    let mut out: Vec<SeenEdge> = vec![];
    for k in order {
        let ns = &faces[&k];
        let outline = ns.len() == 1;
        if !outline && ns.iter().all(|n| n.dot(ns[0]) > 1.0 - 1e-6) {
            continue;
        }
        let (a, b) = (tops.points[k.0 as usize], tops.points[k.1 as usize]);
        let (p, q) = (a.truncate(), b.truncate());
        let same = |x: &SeenEdge| {
            let (r, s) = (x.a.truncate(), x.b.truncate());
            (r.distance(p) < 1e-4 && s.distance(q) < 1e-4)
                || (r.distance(q) < 1e-4 && s.distance(p) < 1e-4)
        };
        if p.distance(q) > 1e-6 && !out.iter().any(same) {
            out.push(SeenEdge { a, b, outline });
        }
    }
    out
}

/// The faces of free form `e` that look up, as triangles in plan.
pub fn seen_faces(model: &Model, e: &Element) -> Vec<Vec<DVec2>> {
    placed(model, e).map_or(vec![], |m| {
        let tops = Tops::of(&m, 0.0);
        tops.faces
            .iter()
            .map(|(f, _)| {
                f.iter()
                    .map(|i| tops.points[*i as usize].truncate())
                    .collect()
            })
            .collect()
    })
}

/// A part of an edge, if it has one.
type Part = Option<(DVec3, DVec3)>;

/// An edge's parts under and over height `z`.
fn split(a: DVec3, b: DVec3, z: f64) -> (Part, Part) {
    let (a, b) = if a.z <= b.z { (a, b) } else { (b, a) };
    if b.z <= z + 1e-6 {
        return (Some((a, b)), None);
    }
    if a.z >= z - 1e-6 {
        return (None, Some((a, b)));
    }
    let m = a + (b - a) * ((z - a.z) / (b.z - a.z));
    (Some((a, m)), Some((m, b)))
}

/// The lines of free form `e` seen under the plan's cut at `z`, but those
/// lying in the cut's own outline `cut`.
pub fn below_cut(model: &Model, e: &Element, z: f64, cut: &[Vec<DVec2>]) -> Vec<PlanItem> {
    lines_under(e.id, seen_edges(model, e), z, cut)
}

fn lines_under(id: ElementId, edges: Vec<SeenEdge>, z: f64, cut: &[Vec<DVec2>]) -> Vec<PlanItem> {
    let on_cut = |p: DVec2, q: DVec2| {
        cut.iter().any(|c| {
            (0..c.len()).any(|i| {
                let (s, d) = (c[i], c[(i + 1) % c.len()] - c[i]);
                [p, q].iter().all(|p| {
                    let t = ((*p - s).dot(d) / d.length_squared().max(1e-12)).clamp(0.0, 1.0);
                    p.distance(s + d * t) < 1e-4
                })
            })
        })
    };
    edges
        .into_iter()
        .filter_map(|x| {
            let (a, b) = split(x.a, x.b, z).0?;
            let (a, b) = (a.truncate(), b.truncate());
            (a.distance(b) > 1e-6 && !on_cut(a, b)).then_some(PlanItem::Line {
                id,
                pen: Pen::Projection,
                a,
                b,
            })
        })
        .collect()
}

/// Free slab `e` seen from above: its outlines whole, then its folds.
pub fn slab_seen(model: &Model, e: &Element) -> Vec<PlanItem> {
    let (rim, folds): (Vec<_>, Vec<_>) = seen_edges(model, e).into_iter().partition(|x| x.outline);
    let mut left: Vec<(DVec2, DVec2)> = rim
        .iter()
        .map(|x| (x.a.truncate(), x.b.truncate()))
        .collect();
    let mut out = vec![];
    while let Some((a, b)) = left.pop() {
        let mut ring = vec![a, b];
        while let Some(i) = left.iter().position(|(p, q)| {
            let end = ring[ring.len() - 1];
            p.distance(end) < 1e-4 || q.distance(end) < 1e-4
        }) {
            let (p, q) = left.swap_remove(i);
            let end = ring[ring.len() - 1];
            ring.push(if p.distance(end) < 1e-4 { q } else { p });
            if ring[ring.len() - 1].distance(a) < 1e-4 {
                break;
            }
        }
        if ring.len() > 3 && ring[ring.len() - 1].distance(a) < 1e-4 {
            ring.pop();
            out.push(PlanItem::Polygon {
                id: e.id,
                pen: Pen::Projection,
                points: ring,
            });
        } else {
            out.extend(ring.windows(2).map(|w| PlanItem::Line {
                id: e.id,
                pen: Pen::Projection,
                a: w[0],
                b: w[1],
            }));
        }
    }
    out.extend(folds.into_iter().map(|x| PlanItem::Line {
        id: e.id,
        pen: Pen::Projection,
        a: x.a.truncate(),
        b: x.b.truncate(),
    }));
    out
}

/// Its outline as all that stands over a plan's cut.
pub fn over_cut(model: &Model, e: &Element) -> Vec<PlanItem> {
    seen_edges(model, e)
        .into_iter()
        .filter(|x| x.outline)
        .map(|x| PlanItem::Line {
            id: e.id,
            pen: Pen::Overhead,
            a: x.a.truncate(),
            b: x.b.truncate(),
        })
        .collect()
}

/// Free member `e` (a column, beam, roof or stair) in a plan cut at `z`;
/// `sized` is how its sizes draw it, whose signs (a stair's walking line,
/// a roof's holes) it keeps.
pub fn member_plan(model: &Model, e: &Element, z: f64, sized: Vec<PlanItem>) -> Vec<PlanItem> {
    let Some((lo, hi)) = span(model, e) else {
        return vec![];
    };
    match &e.kind {
        ElementKind::Stair(_) => {
            let above = Pen::StairAbove { hidden: false };
            let mut out: Vec<PlanItem> = vec![];
            for x in seen_edges(model, e) {
                let (under, over) = split(x.a, x.b, z);
                for (part, pen) in [(under, Pen::Projection), (over, above)] {
                    if let Some((a, b)) = part {
                        out.push(PlanItem::Line {
                            id: e.id,
                            pen,
                            a: a.truncate(),
                            b: b.truncate(),
                        });
                    }
                }
            }
            out.extend(sized.into_iter().filter(|i| {
                matches!(
                    i,
                    PlanItem::Label { .. }
                        | PlanItem::Line {
                            pen: Pen::Symbol,
                            ..
                        }
                )
            }));
            out
        }
        ElementKind::Roof(_) => {
            let mut out = if lo > z + 1e-6 {
                over_cut(model, e)
            } else {
                seen_edges(model, e)
                    .into_iter()
                    .map(|x| PlanItem::Line {
                        id: e.id,
                        pen: Pen::Projection,
                        a: x.a.truncate(),
                        b: x.b.truncate(),
                    })
                    .collect()
            };
            let pen = if lo > z + 1e-6 {
                Pen::Overhead
            } else {
                Pen::Projection
            };
            let dormers = creabim_core::dormer::roof_holes(model, e.id);
            for h in creabim_core::slab::holes_of(model, e) {
                if !dormers.contains(&h) {
                    out.extend(crate::plan::hole_marks(e.id, &h, pen));
                }
            }
            out
        }
        _ if lo >= z => over_cut(model, e),
        _ => {
            let cut = if hi > z {
                uncut(model, e).map_or(vec![], |m| crate::slice::slice(&m, z))
            } else {
                vec![]
            };
            let mut out = below_cut(model, e, z, &cut);
            out.extend(cut.into_iter().map(|points| PlanItem::Polygon {
                id: e.id,
                pen: Pen::Cut,
                points,
            }));
            out
        }
    }
}

/// Free wall `e` cut by a plan at `z`: each layer's outlines (the whole
/// wall's with no layer), its openings not cut.
pub fn wall_cut(model: &Model, e: &Element, w: &Wall, z: f64) -> Vec<(Option<Band>, Vec<DVec2>)> {
    let layers = match assembly::assembly_of(model, e) {
        Some((_, a)) => wall_layers(model, e, w, a, &[])
            .unwrap_or_default()
            .into_iter()
            .map(|(b, m)| (Some(b), m))
            .collect(),
        None => uncut(model, e).map_or(vec![], |m| vec![(None, m)]),
    };
    layers
        .into_iter()
        .flat_map(|(b, m)| crate::slice::slice(&m, z).into_iter().map(move |p| (b, p)))
        .collect()
}

/// Does a plan cut `v` over wall `w`'s base have to follow its own shape:
/// it leans, or its outline passes the cut?
pub fn cuts_shape(w: &Wall, v: f64) -> bool {
    w.shape.as_deref().is_some_and(|s| {
        s.leans() || s.top.iter().any(|p| p.y <= v + 1e-3) || s.base.iter().any(|p| p.y >= v - 1e-3)
    })
}

/// A wall with a shape of its own as a plan cut at `z` shows it: the cut
/// of each of its layers, its openings not cut, and what is seen of it
/// under the cut.
#[allow(clippy::type_complexity)]
pub fn shaped_cut(
    model: &Model,
    e: &Element,
    w: &Wall,
    joins: &HashMap<ElementId, creabim_core::WallEnds>,
    z: f64,
) -> (Vec<(Option<Band>, Vec<DVec2>)>, Vec<PlanItem>) {
    let base = model.level(w.level).map_or(0.0, |l| l.elevation);
    let ends = joins.get(&e.id).cloned().unwrap_or_default();
    let top = creabim_core::walls::wall_profile(model, w);
    let t = w.thickness / 2.0;
    let bands: Vec<Option<Band>> = match assembly::assembly_of(model, e) {
        Some((_, a)) => assembly::wall_bands(a, w).into_iter().map(Some).collect(),
        None => vec![None],
    };
    let cut = bands
        .into_iter()
        .filter(|b| b.is_none_or(|b| b.s1 - b.s0 > 1e-9))
        .flat_map(|b| {
            let (span, core, ext, vext) = b.map_or(((-t, t), false, [0.0; 2], [0.0; 2]), |b| {
                ((b.s0, b.s1), b.core, b.ext, b.vext)
            });
            let m = crate::wall::wall_layer_mesh_v(
                w,
                base,
                &[],
                &ends,
                top.as_ref(),
                span,
                core,
                ext,
                vext,
            );
            crate::slice::slice(&m, z).into_iter().map(move |p| (b, p))
        })
        .collect();
    let mut under = vec![];
    if let Some(m) = shape_of(model, e, joins) {
        let edges = edges_of(&Tops::steeper(&to_edit(&m), 0.0, 1e-3));
        under = lines_under(e.id, edges, z, &crate::slice::slice(&m, z));
    }
    (cut, under)
}
