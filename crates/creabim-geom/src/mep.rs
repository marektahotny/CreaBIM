//! Pipes and ducts in 3D and in plan: a pipe a cylinder (a rectangular
//! duct a box) along its axis, in its system's colour; in plan its
//! outline, washed in that colour, cut or seen below as other members.
//!
//! Where pipes meet end to end they are drawn joined: two rigid pipes at
//! a corner mitre into each other (an elbow), a pipe that is bent rather
//! than fitted (multilayer pipe from a coil, up to the size its maker
//! allows) turns in an arc of the maker's bending radius, and at a tee or
//! a cross no end is closed. The model stays straight pipes sharing a
//! point; the joints are how they are drawn (PilonDesigner's
//! `pipebends.ts`).

use crate::mesh::TriMesh;
use crate::plan::{Pen, PlanItem};
use creabim_core::mep::Pipe;
use creabim_core::{Element, ElementId, Model};
use glam::{DVec2, DVec3};

/// Sides of a pipe's cylinder.
const SIDES: usize = 16;

/// Sides of a turned body (a hood, a valve): its facets meet at 7.5°, so
/// elevations and sections draw only its outline, not a rib at every seam
/// (George 2026-12-05).
const LATHE_SIDES: usize = 48;

/// A system's colour, sRGB 0..1; grey when the system is unknown.
pub fn color(p: &Pipe) -> [f32; 3] {
    let c = p.system_def().map_or(0x8c8c8c, |s| s.color);
    [
        ((c >> 16) & 0xff) as f32 / 255.0,
        ((c >> 8) & 0xff) as f32 / 255.0,
        (c & 0xff) as f32 / 255.0,
    ]
}

/// Radiator pipes from an underfloor heating manifold, green (George
/// 2026-11-29, the office's legend): they lie deeper, in the extra
/// insulation.
pub const RADIATOR_PIPE: u32 = 0x22cc22;
/// The pipes from the heat source to the manifold, dark blue (George
/// 2026-11-29), also in the extra insulation under the nub-foil board.
pub const SOURCE_PIPE: u32 = 0x1a2a9c;

/// What a heating pipe is for in a model with underfloor heating, when
/// its run (the pipes joined end to end, a tee onto another) ties an
/// underfloor heating manifold to radiators (`RADIATOR_PIPE`) or to the
/// heat source (`SOURCE_PIPE`): its colour then. Worked out once per
/// revision.
pub fn heating_roles(model: &Model) -> std::sync::Arc<std::collections::HashMap<ElementId, u32>> {
    use std::collections::HashMap;
    use std::sync::{Arc, Mutex};
    type Roles = Arc<HashMap<ElementId, u32>>;
    static CACHE: Mutex<Option<(u64, u64, Roles)>> = Mutex::new(None);
    let key = (model as *const Model as u64, model.revision());
    if key.1 != 0 {
        if let Some((p, r, d)) = CACHE.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
            if (*p, *r) == key {
                return d.clone();
            }
        }
    }
    let d = Arc::new(roles_of(model));
    if key.1 != 0 {
        *CACHE.lock().unwrap_or_else(|e| e.into_inner()) = Some((key.0, key.1, d.clone()));
    }
    d
}

fn roles_of(model: &Model) -> std::collections::HashMap<ElementId, u32> {
    use creabim_core::fixture;
    use creabim_core::mep::SystemKind as K;
    use creabim_core::ElementKind;
    let mut out = std::collections::HashMap::new();
    if !model
        .iter()
        .any(|e| matches!(&e.kind, ElementKind::Room(r) if r.ufh.is_some()))
    {
        return out;
    }
    let pipes: Vec<(ElementId, &Pipe)> = model
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::Pipe(p)
                if matches!(p.kind(), K::HeatingSupply | K::HeatingReturn)
                    && !creabim_core::mep::is_ufh(e) =>
            {
                Some((e.id, p))
            }
            _ => None,
        })
        .collect();
    if pipes.is_empty() {
        return out;
    }
    // the runs: pipes joined at their ends or teed onto another
    let n = pipes.len();
    let mut up: Vec<usize> = (0..n).collect();
    fn root(up: &mut [usize], mut i: usize) -> usize {
        while up[i] != i {
            up[i] = up[up[i]];
            i = up[i];
        }
        i
    }
    let seg = |i: usize| (pipes[i].1.start.truncate(), pipes[i].1.end.truncate());
    let near_seg = |p: DVec2, (a, b): (DVec2, DVec2)| {
        let r = b - a;
        let t = ((p - a).dot(r) / r.length_squared().max(1e-12)).clamp(0.0, 1.0);
        p.distance(a + r * t) < 0.02
    };
    for i in 0..n {
        for j in i + 1..n {
            if pipes[i].1.level != pipes[j].1.level {
                continue;
            }
            let (a, b) = seg(i);
            let (c, d) = seg(j);
            if near_seg(a, (c, d))
                || near_seg(b, (c, d))
                || near_seg(c, (a, b))
                || near_seg(d, (a, b))
            {
                let (x, y) = (root(&mut up, i), root(&mut up, j));
                up[x] = y;
            }
        }
    }
    // what each run reaches: 1 a manifold, 2 a radiator, 4 a source
    let mut reach: std::collections::HashMap<usize, u8> = Default::default();
    for e in model.iter() {
        let ElementKind::Object(o) = &e.kind else {
            continue;
        };
        let conns: Vec<DVec2> = fixture::connectors(model, e)
            .into_iter()
            .filter(|c| matches!(c.kind, fixture::ConnKind::UKP | fixture::ConnKind::UKS))
            .map(|c| c.at.truncate())
            .collect();
        if conns.is_empty() {
            continue;
        }
        let what = match fixture::family_of(model, e) {
            Some(f) if fixture::is_manifold(f) => 1,
            Some(f) if fixture::is_heating(f) => 2,
            _ => 4,
        };
        for (i, (_, p)) in pipes.iter().enumerate() {
            if p.level != o.level {
                continue;
            }
            let (a, b) = seg(i);
            if conns
                .iter()
                .any(|c| c.distance(a) < 0.15 || c.distance(b) < 0.15)
            {
                let r = root(&mut up, i);
                *reach.entry(r).or_default() |= what;
            }
        }
    }
    for (i, (id, _)) in pipes.iter().enumerate() {
        let r = root(&mut up, i);
        match reach.get(&r).copied().unwrap_or(0) {
            x if x & 1 != 0 && x & 2 != 0 => {
                out.insert(*id, RADIATOR_PIPE);
            }
            x if x & 1 != 0 && x & 4 != 0 => {
                out.insert(*id, SOURCE_PIPE);
            }
            _ => {}
        }
    }
    out
}

/// A pipe's colour in the model's drawings: its system's, or green or
/// dark blue for what it is for (see [`heating_roles`]).
pub fn color_in(model: &Model, id: ElementId, p: &Pipe) -> [f32; 3] {
    match heating_roles(model).get(&id) {
        Some(c) => [
            ((c >> 16) & 0xff) as f32 / 255.0,
            ((c >> 8) & 0xff) as f32 / 255.0,
            (c & 0xff) as f32 / 255.0,
        ],
        None => color(p),
    }
}

/// Its ends in the model, m.
pub fn ends(model: &Model, p: &Pipe) -> (DVec3, DVec3) {
    let z = DVec3::Z * model.level(p.level).map_or(0.0, |l| l.elevation);
    (p.start + z, p.end + z)
}

/// Two axes square to `d` (a unit vector): the first level, unless `d` is
/// upright.
fn across(d: DVec3) -> (DVec3, DVec3) {
    let side = if d.truncate().length() > 1e-9 {
        DVec3::Z.cross(d).normalize()
    } else {
        DVec3::X
    };
    (side, d.cross(side).normalize())
}

/// How one end of a pipe meets other pipes.
#[derive(Clone, Debug, PartialEq)]
pub enum Joint {
    /// Nothing there: the end is closed.
    Free,
    /// One other pipe, bent into: the pipe stops at `at`, where the arc
    /// `arc` (from this pipe's stop to the other's) begins; one of the
    /// two draws it.
    Bend {
        at: DVec3,
        arc: Vec<DVec3>,
        owner: bool,
    },
    /// One other rigid pipe at an angle: `to` is the way it leaves.
    Elbow { to: DVec3, owner: bool },
    /// Two or more others (a tee, a cross), or one straight on.
    Node { owner: bool },
}

use creabim_services::fittings::{bend, key};

/// How the pipe's start and end meet the model's other pipes.
pub fn joints(model: &Model, p: &Pipe) -> [Joint; 2] {
    let (a, b) = ends(model, p);
    let mut out = [Joint::Free, Joint::Free];
    if a.distance(b) < 1e-6 {
        return out;
    }
    // the others at each end: (their pipe, their far end)
    let mut at: [Vec<(&Pipe, DVec3)>; 2] = [vec![], vec![]];
    let keys = [key(a), key(b)];
    for e in model.iter() {
        let creabim_core::ElementKind::Pipe(q) = &e.kind else {
            continue;
        };
        let (qa, qb) = ends(model, q);
        if (key(qa) == keys[0] && key(qb) == keys[1]) || (key(qa) == keys[1] && key(qb) == keys[0])
        {
            // itself (or one laid over it)
            continue;
        }
        for (i, k) in keys.iter().enumerate() {
            if key(qa) == *k {
                at[i].push((q, qb));
            } else if key(qb) == *k {
                at[i].push((q, qa));
            }
        }
    }
    // of those at a node, the one whose far end comes first draws what is shared
    let first = |x: DVec3, y: DVec3| (x.x, x.y, x.z) < (y.x, y.y, y.z);
    for (i, others) in at.iter().enumerate() {
        let (node, far) = if i == 0 { (a, b) } else { (b, a) };
        let owner = others.iter().all(|(_, f)| first(far, *f));
        out[i] = match others.as_slice() {
            [] => Joint::Free,
            [(q, qfar)] => {
                let (ua, la) = ((far - node).normalize(), far.distance(node));
                let lb = qfar.distance(node);
                if lb < 1e-6 {
                    Joint::Node { owner }
                } else {
                    let ub = (*qfar - node) / lb;
                    // the angle between the two arms, and how far the run turns
                    let th = ua.dot(ub).clamp(-1.0, 1.0).acos();
                    let dev = std::f64::consts::PI - th;
                    let least = 5.0_f64.to_radians();
                    if dev < least || th < least {
                        Joint::Node { owner }
                    } else {
                        let bent = bend(p, q, la, lb, th).map(|r| {
                            let t = r / (th / 2.0).tan();
                            {
                                let (t1, t2) = (node + ua * t, node + ub * t);
                                let c = node + (ua + ub).normalize() * (r / (th / 2.0).sin());
                                let (r1, r2) = (t1 - c, t2 - c);
                                let n =
                                    ((dev / (std::f64::consts::PI / 16.0)).ceil() as usize).max(4);
                                let s = dev.sin();
                                let arc = (0..=n)
                                    .map(|k| {
                                        let f = k as f64 / n as f64;
                                        c + r1 * (((1.0 - f) * dev).sin() / s)
                                            + r2 * ((f * dev).sin() / s)
                                    })
                                    .collect();
                                (t1, arc)
                            }
                        });
                        match bent {
                            Some((at, arc)) => Joint::Bend { at, arc, owner },
                            None => Joint::Elbow { to: ub, owner },
                        }
                    }
                }
            }
            _ => Joint::Node { owner },
        };
    }
    out
}

/// Rings of a round pipe of radius `r` along `path`, each square to the
/// way the path runs there, as a tube without ends.
pub(crate) fn tube(m: &mut TriMesh, path: &[DVec3], r: f64) {
    let path: Vec<(DVec3, f64)> = path.iter().map(|p| (*p, r)).collect();
    taper(m, &path)
}

/// As [`tube`], each ring of its own radius: a reducer is a cone.
pub(crate) fn taper(m: &mut TriMesh, path: &[(DVec3, f64)]) {
    if path.len() < 2 {
        return;
    }
    let (path, radii): (Vec<DVec3>, Vec<f64>) = path.iter().copied().unzip();
    let path = path.as_slice();
    let dir = |i: usize| {
        let (lo, hi) = (i.saturating_sub(1), (i + 1).min(path.len() - 1));
        (path[hi] - path[lo]).normalize_or_zero()
    };
    let (mut u, _) = across(dir(0));
    let base = m.positions.len() as u32;
    for (i, c) in path.iter().enumerate() {
        let d = dir(i);
        let r = radii[i];
        // carried along the path, so the rings don't twist
        u = (u - d * u.dot(d)).normalize_or(across(d).0);
        let v = d.cross(u);
        for k in 0..SIDES {
            let t = k as f64 / SIDES as f64 * std::f64::consts::TAU;
            let n = u * t.cos() + v * t.sin();
            m.positions.push((*c + n * r).as_vec3().to_array());
            m.normals.push(n.as_vec3().to_array());
        }
    }
    let s = SIDES as u32;
    for i in 0..path.len() as u32 - 1 {
        for k in 0..s {
            let j = (k + 1) % s;
            let (a0, a1, b0, b1) = (
                base + i * s + k,
                base + i * s + j,
                base + (i + 1) * s + k,
                base + (i + 1) * s + j,
            );
            m.indices.extend([a0, a1, b1, a0, b1, b0]);
        }
    }
}

/// A solid turned about the axis `d` (a unit vector): rings square to it
/// at each (centre, radius), one after another, a flat ring where two
/// centres coincide (a step, a face), each piece shaded as its slope.
pub(crate) fn lathe(m: &mut TriMesh, rings: &[(DVec3, f64)], d: DVec3) {
    let (Some(first), Some(last)) = (rings.first(), rings.last()) else {
        return;
    };
    // the way the rings run, so the faces look outwards
    let d = if (last.0 - first.0).dot(d) < 0.0 {
        -d
    } else {
        d
    };
    let (u, v) = across(d);
    let s = LATHE_SIDES as u32;
    for w in rings.windows(2) {
        let ((c0, r0), (c1, r1)) = (w[0], w[1]);
        let along = (c1 - c0).dot(d);
        if along.abs() < 1e-9 && (r1 - r0).abs() < 1e-9 {
            continue;
        }
        let base = m.positions.len() as u32;
        for k in 0..LATHE_SIDES {
            let t = k as f64 / LATHE_SIDES as f64 * std::f64::consts::TAU;
            let radial = u * t.cos() + v * t.sin();
            // square to the piece's slope, outwards
            let n = (radial * along - d * (r1 - r0)).normalize_or(radial);
            for (c, r) in [(c0, r0), (c1, r1)] {
                m.positions.push((c + radial * r).as_vec3().to_array());
                m.normals.push(n.as_vec3().to_array());
            }
        }
        for k in 0..s {
            let j = (k + 1) % s;
            let (a0, a1, b0, b1) = (
                base + 2 * k,
                base + 2 * k + 1,
                base + 2 * j,
                base + 2 * j + 1,
            );
            // wound as the normal faces
            m.indices.extend([a0, b0, b1, a0, b1, a1]);
        }
    }
}

/// A ball of radius `r` at `c`: what an elbow or a tee is in 3D.
pub(crate) fn ball(m: &mut TriMesh, c: DVec3, r: f64) {
    const RINGS: usize = 8;
    let base = m.positions.len() as u32;
    for i in 0..=RINGS {
        let lat = i as f64 / RINGS as f64 * std::f64::consts::PI;
        for k in 0..SIDES {
            let lon = k as f64 / SIDES as f64 * std::f64::consts::TAU;
            let n = DVec3::new(lat.sin() * lon.cos(), lat.sin() * lon.sin(), lat.cos());
            m.positions.push((c + n * r).as_vec3().to_array());
            m.normals.push(n.as_vec3().to_array());
        }
    }
    let s = SIDES as u32;
    for i in 0..RINGS as u32 {
        for k in 0..s {
            let j = (k + 1) % s;
            let (a0, a1, b0, b1) = (
                base + i * s + k,
                base + i * s + j,
                base + (i + 1) * s + k,
                base + (i + 1) * s + j,
            );
            m.indices.extend([a0, b1, a1, a0, b0, b1]);
        }
    }
}

/// The socket of a fitting on a round pipe's end, as it is drawn: its
/// radius and its length along the pipe, m. A drain's socket (hrdlo) is
/// a little wider than the pipe and about half its diameter deep; a
/// press or welded water fitting's sleeve wider and shorter. None on an
/// insulated pipe, whose insulation hides it.
pub fn socket(p: &Pipe) -> Option<(f64, f64)> {
    if p.height_mm.is_some() || p.insulation_mm > 0.0 {
        return None;
    }
    // a flexible hose (ATREA GP) is laid in one piece: no fitting
    if creabim_services::pipe_types::by_id(&p.pipe_type).is_some_and(|t| t.flex) {
        return None;
    }
    let d = p.outer_mm;
    let drain = creabim_services::pipe_types::by_id(&p.pipe_type).map_or_else(
        || p.system == "K" || p.system.starts_with('K'),
        |t| {
            t.media
                .contains(&creabim_services::pipe_types::Medium::Kanal)
        },
    );
    let (r, l) = if drain {
        (d * 0.56 + 3.0, d * 0.5 + 15.0)
    } else {
        (d * 0.68 + 2.0, d * 0.8 + 10.0)
    };
    Some((r / 1000.0, l / 1000.0))
}

/// A bare drain pipe's socket as its maker's catalogue sizes it: its
/// radius and depth, m.
fn drain_socket(p: &Pipe) -> Option<(f64, f64)> {
    if !creabim_services::fittings::is_drain(p.kind()) || p.insulation_mm > 0.0 {
        return None;
    }
    let s = creabim_services::pipe_types::by_id(&p.pipe_type)?
        .sizes
        .iter()
        .find(|s| (s.outer_mm - p.outer_mm).abs() < 0.6)?;
    Some((s.socket_outer_mm? / 2000.0, s.socket_mm? / 1000.0))
}

/// Does this end of the pipe sit in a fitting (an elbow, a tee, a
/// branch, a cross)?
fn fitted(j: &Joint) -> bool {
    matches!(j, Joint::Elbow { .. } | Joint::Node { .. })
}

/// How long a reducer from `big` to `small` (outside diameters, mm) is
/// drawn, m.
fn taper_len(big: f64, small: f64) -> f64 {
    ((big - small) * 1.5).max(30.0) / 1000.0
}

/// The model's drain nodes and their pieces, worked out once for each
/// revision: every drain pipe's solid asks for the ones at its ends.
fn drain_nodes_kept(model: &Model) -> std::rc::Rc<Vec<creabim_services::fittings::DrainNode>> {
    use std::cell::RefCell;
    use std::rc::Rc;
    thread_local! {
        static KEPT: RefCell<Option<(u64, Rc<Vec<creabim_services::fittings::DrainNode>>)>> =
            const { RefCell::new(None) };
    }
    let work = || Rc::new(creabim_services::fittings::drain_nodes_over(model, 0.0));
    let rev = model.revision();
    if rev == 0 {
        return work();
    }
    KEPT.with(|k| {
        if let Some((r, v)) = &*k.borrow() {
            if *r == rev {
                return v.clone();
            }
        }
        let v = work();
        *k.borrow_mut() = Some((rev, v.clone()));
        v
    })
}

/// How the drain fitting at a pipe's end sits on it (see
/// [`creabim_services::fittings::arm_look`]): `node` the end, `out` the
/// way along the pipe from it.
fn drain_look(
    model: &Model,
    p: &Pipe,
    node: DVec3,
    out: DVec3,
) -> Option<creabim_services::fittings::ArmLook> {
    if !creabim_services::fittings::is_drain(p.kind()) || p.insulation_mm > 0.0 {
        return None;
    }
    let nodes = drain_nodes_kept(model);
    let k = key(node);
    let n = nodes.iter().find(|n| key(n.pos) == k)?;
    let i = n
        .arms
        .iter()
        .position(|a| a.dir.dot(out) > 0.999 && (a.outer - p.outer_mm).abs() < 0.6)?;
    creabim_services::fittings::arm_look(model, n, i)
}

/// The pipe's solid, insulation included, with what joins it to the
/// pipes at its ends: the arc it is bent in, or a ball where it is
/// fitted to them. A drain's fittings in their maker's sizes: their
/// body out to the laying lengths, the sockets where the catalogue puts
/// them, a reducer as long as it is (George 2026-12-12).
pub fn pipe_mesh(model: &Model, p: &Pipe) -> TriMesh {
    let (mut a, mut b) = ends(model, p);
    let mut m = TriMesh::default();
    if a.distance(b) < 1e-9 {
        return m;
    }
    let ins = p.insulation_mm / 1000.0;
    let (w, h) = p.section_m();
    let round = p.height_mm.is_none();
    let air = p.kind().is_air();
    let js = joints(model, p);
    // a drain's fittings of the maker's sizes at its ends
    let looks = if round {
        let along = (b - a).normalize_or_zero();
        [
            drain_look(model, p, a, along),
            drain_look(model, p, b, -along),
        ]
    } else {
        [None, None]
    };
    if round {
        let r = w / 2.0 + ins;
        // narrower than the largest pipe at an end: a cone from its size
        let red = creabim_services::fittings::reductions_of(model, p);
        let along = (b - a).normalize_or_zero();
        for (i, big) in red.iter().enumerate() {
            let (Some(big), false) = (big, matches!(js[i], Joint::Bend { .. })) else {
                continue;
            };
            let (node, out) = if i == 0 { (a, along) } else { (b, -along) };
            let rb = big / 2000.0 + ins;
            let l = looks[i]
                .and_then(|l| l.reducer)
                .filter(|l| *l > 0.005)
                .unwrap_or_else(|| taper_len(*big, p.outer_mm))
                .min(a.distance(b) / 2.0);
            taper(&mut m, &[(node, rb), (node + out * l, r)]);
        }
        for (i, j) in js.iter().enumerate() {
            let node = if i == 0 { a } else { b };
            match j {
                Joint::Bend { at, arc, owner } => {
                    if *owner {
                        tube(&mut m, arc, r);
                    }
                    if i == 0 {
                        a = *at;
                    } else {
                        b = *at;
                    }
                }
                // a duct has no ball: its elbows are mitred, its tees
                // open into the main (George 2026-12-05)
                // a drain's fitting of known sizes: its body as round as
                // the pipe, its sockets apart
                // mitred to the other (an elbow) or ending in the run it
                // branches off (a tee): no ball
                Joint::Elbow { owner: true, .. } | Joint::Node { owner: true }
                    if !air && looks[i].is_none() =>
                {
                    ball(&mut m, node, socket(p).map_or(r, |s| s.0))
                }
                _ => {}
            }
        }
        // the fitting's socket on each fitted end, stepping down to the
        // pipe where it ends
        if let Some((rs, ls)) = socket(p) {
            let along = (b - a).normalize_or_zero();
            let ls = ls.min(a.distance(b) / 2.0);
            for (i, j) in js.iter().enumerate() {
                let (node, out) = if i == 0 { (a, along) } else { (b, -along) };
                if let Some(l) = looks[i] {
                    // the catalogue's socket where it is along the arm
                    let half = a.distance(b) / 2.0;
                    let (lo, hi) = (l.from.min(half), l.to.min(half));
                    let rs = l.socket_d / 2.0;
                    if hi - lo > 1e-3 {
                        let (s0, s1) = (node + out * lo, node + out * hi);
                        taper(
                            &mut m,
                            &[
                                (s0 - out * 1e-4, r),
                                (s0, rs),
                                (s1, rs),
                                (s1 + out * 1e-4, r),
                            ],
                        );
                    }
                    continue;
                }
                if !fitted(j) || red[i].is_some() {
                    continue;
                }
                // a drain joined plainly: the socket of the pipe the water
                // goes on in, in its catalogue's size
                if let Some((cd, cl)) = drain_socket(p) {
                    if out.z > 1e-4 {
                        continue;
                    }
                    let tip = node + out * cl.min(a.distance(b) / 2.0);
                    taper(&mut m, &[(node, cd), (tip, cd), (tip + out * 1e-4, r)]);
                    continue;
                }
                let tip = node + out * ls;
                taper(&mut m, &[(node, rs), (tip, rs), (tip + out * 1e-4, r)]);
            }
        }
    }
    let d = (b - a).normalize_or_zero();
    if d == DVec3::ZERO {
        return m;
    }
    let (u, v) = across(d);
    match p.height_mm {
        Some(_) => {
            let (hw, hh) = (w / 2.0 + ins, h / 2.0 + ins);
            let corner = |s: f64, t: f64| u * s * hw + v * t * hh;
            let ring = [
                corner(-1.0, -1.0),
                corner(1.0, -1.0),
                corner(1.0, 1.0),
                corner(-1.0, 1.0),
            ];
            for i in 0..4 {
                let (c0, c1) = (ring[i], ring[(i + 1) % 4]);
                let n = (c0 + c1).normalize();
                m.add_quad([a + c0, a + c1, b + c1, b + c0], n);
            }
            m.add_polygon(&ring.map(|c| a + c), &[[0, 1, 2], [0, 2, 3]], -d);
            m.add_polygon(&ring.map(|c| b + c), &[[0, 1, 2], [0, 2, 3]], d);
        }
        None => {
            let r = w / 2.0 + ins;
            // a duct round as its hood, so an elevation draws its outline
            // only
            let sides = if air { LATHE_SIDES } else { SIDES };
            let ring: Vec<DVec3> = (0..sides)
                .map(|i| {
                    let t = i as f64 / sides as f64 * std::f64::consts::TAU;
                    (u * t.cos() + v * t.sin()) * r
                })
                .collect();
            // a duct's elbow: each piece cut square to the bisector of the
            // two, so they meet in one plane (a mitre)
            let mitre = |i: usize| match (&js[i], air || looks[i].is_some()) {
                (Joint::Elbow { to, .. }, true) => {
                    let ua = if i == 0 { d } else { -d };
                    let n = (ua - *to).try_normalize()?;
                    let k = ua.dot(n);
                    (k > 0.2).then_some((ua, n, k))
                }
                _ => None,
            };
            let mitres = [mitre(0), mitre(1)];
            let at = |end: DVec3, i: usize, c: DVec3| match mitres[i] {
                Some((ua, n, k)) => end + ua * (-c.dot(n) / k) + c,
                None => end + c,
            };
            // the pieces the duct is drawn in: broken where a device sits in
            // it (a fan, a silencer), which stands in for it there
            let len = a.distance(b);
            let mut pieces = vec![(0.0, len)];
            if air {
                for (g0, g1) in air_gaps(model, p, a, d) {
                    pieces = pieces
                        .into_iter()
                        .flat_map(|(s0, s1): (f64, f64)| {
                            [(s0, g0.min(s1)), (g1.max(s0), s1)]
                                .into_iter()
                                .filter(|(x, y)| y - x > 1e-4)
                                .collect::<Vec<_>>()
                        })
                        .collect();
                }
            }
            let fan: Vec<[usize; 3]> = (1..sides - 1).map(|i| [0, i, i + 1]).collect();
            for (s0, s1) in pieces {
                let ends = [(a + d * s0, s0 < 1e-9), (a + d * s1, s1 > len - 1e-9)];
                // smooth sides: a normal at each vertex
                let base = m.positions.len() as u32;
                for c in &ring {
                    let n = c.normalize().as_vec3().to_array();
                    for (i, (end, whole)) in ends.into_iter().enumerate() {
                        let q = if whole { at(end, i, *c) } else { end + *c };
                        m.positions.push(q.as_vec3().to_array());
                        m.normals.push(n);
                    }
                }
                for i in 0..sides as u32 {
                    let j = (i + 1) % sides as u32;
                    let (a0, b0, a1, b1) = (
                        base + 2 * i,
                        base + 2 * i + 1,
                        base + 2 * j,
                        base + 2 * j + 1,
                    );
                    m.indices.extend([a0, a1, b1, a0, b1, b0]);
                }
                let cap = |end: DVec3| ring.iter().map(|c| end + *c).collect::<Vec<_>>();
                if !(ends[0].1 && mitres[0].is_some()) {
                    m.add_polygon(&cap(ends[0].0), &fan, -d);
                }
                if !(ends[1].1 && mitres[1].is_some()) {
                    m.add_polygon(&cap(ends[1].0), &fan, d);
                }
            }
        }
    }
    m
}

/// Where along a duct (m from `a`, the way `d`) a device sits in it in
/// place of the duct, a fan, a silencer, a damper: the stretch its body
/// takes ([`crate::valves::air_body`]), where it is wider than the duct. Plate valves and roof caps sit on
/// its ends and take none.
pub fn air_gaps(model: &Model, p: &Pipe, a: DVec3, d: DVec3) -> Vec<(f64, f64)> {
    let mut out = vec![];
    for e in model.iter() {
        let creabim_core::ElementKind::Valve(v) = &e.kind else {
            continue;
        };
        if !v.host(model).is_some_and(|q| std::ptr::eq(q, p)) {
            continue;
        }
        if v.kind_def().is_some_and(|k| k.terminal) || v.kind == "vyfukVzt" {
            continue;
        }
        let Some((rings, _)) = crate::valves::air_body(model, v) else {
            continue;
        };
        // what is wider than the duct: a fan's spigots go into it
        let half = p.section_m().0 / 2.0;
        let along = rings
            .iter()
            .filter(|(_, r)| *r > half + 1e-6)
            .map(|(c, _)| (*c - a).dot(d));
        let (lo, hi) = along.fold((f64::INFINITY, f64::NEG_INFINITY), |(l, h), x| {
            (l.min(x), h.max(x))
        });
        if lo < hi {
            out.push((lo, hi));
        }
    }
    out
}

/// The least radius a riser's circle is drawn with in plan, m.
pub const RISER_MARK: f64 = 0.035;

/// The pipe as one line along its axis, as a services drawing shows it
/// (the office's ZTI and ÚK plans, PilonDesigner's "výkres TZB"): the
/// view gives the line its system's colour and line type. A riser is a
/// small circle; a bent pipe turns in its arc.
pub fn pipe_line(model: &Model, e: &Element, p: &Pipe) -> Vec<PlanItem> {
    let pen = Pen::Projection;
    let line = |a: DVec2, b: DVec2| PlanItem::Line {
        id: e.id,
        pen,
        a,
        b,
    };
    let (mut a, mut b) = (p.start.truncate(), p.end.truncate());
    if a.distance(b) < 1e-6 {
        // a drain's stack or offset: a circle of its real outside
        // diameter (George 2026-12-09, his sample plans)
        let r = if creabim_services::fittings::is_drain(p.kind()) && p.outer_mm > 0.0 {
            p.outer_mm / 2000.0
        } else {
            RISER_MARK
        };
        let sides = if r > RISER_MARK { 2 * SIDES } else { SIDES };
        return vec![PlanItem::Polygon {
            id: e.id,
            pen,
            points: (0..sides)
                .map(|i| {
                    let t = i as f64 / sides as f64 * std::f64::consts::TAU;
                    a + DVec2::new(t.cos(), t.sin()) * r
                })
                .collect(),
        }];
    }
    let z = model.level(p.level).map_or(0.0, |l| l.elevation);
    let flat = |q: DVec3| (q - DVec3::Z * z).truncate();
    let mut items = vec![];
    for (i, j) in joints(model, p).iter().enumerate() {
        if let Joint::Bend { at, arc, owner } = j {
            if i == 0 {
                a = flat(*at);
            } else {
                b = flat(*at);
            }
            if *owner {
                let pts: Vec<DVec2> = arc.iter().map(|q| flat(*q)).collect();
                items.extend(pts.windows(2).map(|w| line(w[0], w[1])));
            }
        }
    }
    items.push(line(a, b));
    items
}

/// The solid triangles a scheme marks a pipe's reducers with (see
/// [`creabim_services::fittings::run_reductions`]): the base square
/// across the line at the node, `w` wide, the point `l` into the smaller
/// pipe (at most half its length), set a little off the node after a tee,
/// filled in `rgb`; m in the plan.
pub fn reducer_marks(
    id: ElementId,
    reds: &[creabim_services::fittings::Reduction],
    l: f64,
    w: f64,
    rgb: [f32; 3],
) -> Vec<PlanItem> {
    reds.iter()
        .filter(|r| r.pipe == id)
        .filter_map(|r| {
            // the smaller pipe rising or dropping there, seen end on: a
            // plain reducer marked on the wider pipe, its point at the
            // node (George 2026-12-02: every change of size is marked);
            // after a tee there is no way to show it from above
            let flat = |v: DVec3| {
                let d = v.truncate();
                (d.length() > 0.5).then(|| d.normalize())
            };
            let (d, len, to_node) = match flat(r.dir) {
                Some(d) => (d, r.len, false),
                None if !r.tee => (flat(r.big_dir)?, r.big_len, true),
                None => return None,
            };
            let node = r.pos.truncate();
            // after a tee or a branch: a little way along the smaller pipe
            let gap = if r.tee { (l * 0.4).min(len / 4.0) } else { 0.0 };
            let near = node + d * gap;
            let far = near + d * l.min(len / 2.0);
            let (base, tip) = if to_node { (far, node) } else { (near, far) };
            let n = d.perp() * w / 2.0;
            Some(PlanItem::Shade {
                id,
                points: vec![base - n, tip, base + n],
                rgb,
            })
        })
        .collect()
}

/// The marks where a pipe goes over to another material (a transition,
/// e.g. PE 100 into HERZ PipeFix): the symbol "Spoj šroubením" of
/// tzb-info's "Grafické značky armatur a uložení potrubí" (George
/// 2026-12-03 chose it): a bracket square across the line, open along
/// it, `h` tall with its ends a quarter of that long, and a shorter bar
/// just past them; on the first pipe of each transition, the bracket
/// towards it, in `rgb`; m in the plan.
pub fn transition_marks(
    model: &Model,
    id: ElementId,
    fits: &[creabim_services::fittings::Fitting],
    h: f64,
    rgb: [f32; 3],
) -> Vec<PlanItem> {
    let Some(creabim_core::ElementKind::Pipe(p)) = model.get(id).map(|e| &e.kind) else {
        return vec![];
    };
    let mut out = vec![];
    for f in fits {
        if f.kind != creabim_services::fittings::FittingKind::Transition
            || f.pipes.first() != Some(&id)
        {
            continue;
        }
        // along the pipe, away from the node
        let node = f.pos.truncate();
        let (a, b) = (p.start.truncate(), p.end.truncate());
        let far = if a.distance(node) < b.distance(node) {
            b
        } else {
            a
        };
        let Some(d) = (far - node).try_normalize() else {
            continue;
        };
        let n = d.perp();
        let tick = h * 0.29;
        let bracket = node + d * tick * 0.5;
        let back = -d;
        out.push(PlanItem::Curve {
            id,
            points: vec![
                bracket + n * h / 2.0 + back * tick,
                bracket + n * h / 2.0,
                bracket - n * h / 2.0,
                bracket - n * h / 2.0 + back * tick,
            ],
            rgb,
            dashed: false,
            width: 0.0,
        });
        let bar = bracket + back * tick;
        out.push(PlanItem::Curve {
            id,
            points: vec![bar + n * h * 0.27, bar - n * h * 0.27],
            rgb,
            dashed: false,
            width: 0.0,
        });
    }
    out
}

/// The arm of a drain node a plan draws its marks from: the one the water
/// leaves by where it is not seen end on, else the first one that is not.
fn drain_carrier(n: &creabim_services::fittings::DrainNode) -> Option<usize> {
    let flat = |i: usize| n.arms[i].dir.truncate().length() > 0.5;
    (0..n.arms.len())
        .find(|&i| n.arms[i].out && flat(i))
        .or_else(|| (0..n.arms.len()).find(|&i| flat(i)))
}

/// What a plan writes at a drain node: its pieces' marks a line each, the
/// elbows of one pipe on one line ("15°+30°"); an elbow where one pipe
/// rises or drops (a stack's foot) is not written.
pub fn drain_fitting_text(n: &creabim_services::fittings::DrainNode) -> String {
    use creabim_services::fittings::FittingKind as F;
    let seen_end_on = n.arms.iter().any(|a| a.dir.truncate().length() <= 0.5);
    let mut lines: Vec<String> = vec![];
    let mut elbows: Vec<(Option<usize>, Vec<String>)> = vec![];
    for p in &n.parts {
        match p.kind {
            F::Elbow => {
                if n.arms.len() == 2 && seen_end_on {
                    continue;
                }
                match elbows.iter_mut().find(|e| e.0 == p.arm) {
                    Some(e) => e.1.push(p.mark.clone()),
                    None => elbows.push((p.arm, vec![p.mark.clone()])),
                }
            }
            // a seal in a connection piece is not written
            _ if p.mark.is_empty() => {}
            _ => lines.push(p.mark.clone()),
        }
    }
    lines.extend(elbows.into_iter().map(|e| e.1.join("+")));
    lines.join("\n")
}

/// The colour of the drains' sockets and reducers in a plan, green as the
/// office's sewer plans draw them (George 2026-12-09, his samples).
pub const FITTING_GREEN: [f32; 3] = [0.05, 0.62, 0.12];

/// How a plan draws a drain node's fittings (George 2026-12-09, his
/// sample plans): each pipe stops at the mouth of the socket it goes
/// into, the socket a "V" (its point the way the water goes, its arms
/// [`SOCKET_MM`] long at 45°), a fitting's body a short line in the
/// pipe's colour, a reducer a rhombus, a branch a short stub at its own
/// angle (a 45° one on a lying run, the elbows on the branch pipe bent
/// before it), an elbow bent at the corner (two cut it), a stack or an
/// offset seen end on a circle of its real size with its foot's elbow
/// widening to the pipe's socket.
#[derive(Default)]
pub struct DrainLayout {
    /// How far each arm's pipe stops short of the node, m in the plan:
    /// (arm, distance).
    pub trims: Vec<(usize, f64)>,
    /// The fittings' bodies, in the pipe's colour.
    pub bodies: Vec<Vec<DVec2>>,
    /// The sockets and reducers, in [`FITTING_GREEN`].
    pub sockets: Vec<Vec<DVec2>>,
}

/// A socket's arm on paper, mm.
pub const SOCKET_MM: f64 = 2.2;

/// The layout of a drain node's fittings in a plan (see [`DrainLayout`]);
/// `mm` is a paper millimetre in the plan, m.
pub fn drain_layout(n: &creabim_services::fittings::DrainNode, mm: f64) -> DrainLayout {
    use creabim_services::fittings::FittingKind as F;
    let mut out = DrainLayout::default();
    let c = std::f64::consts::FRAC_1_SQRT_2;
    let s = SOCKET_MM * mm;
    // the mouth's depth and half width
    let m = s * c;
    // a reducer's rhombus: long and half wide
    let (rl, rw) = (1.6 * s, 0.55 * s);
    let node = n.pos.truncate();
    let flat = |i: usize| {
        let d = n.arms[i].dir.truncate();
        (d.length() > 0.5).then(|| d.normalize())
    };
    if n.parts.iter().any(|p| p.kind == F::Plug) {
        return out;
    }
    let count = |k: F, i: usize| {
        n.parts
            .iter()
            .filter(|p| p.kind == k && p.arm == Some(i))
            .count()
    };
    let elbows = n.parts.iter().filter(|p| p.kind == F::Elbow).count();
    // reducers by arm; of two pipes turning, after the elbow, on the
    // pipe the water leaves by
    let mut reds: Vec<usize> = (0..n.arms.len()).map(|i| count(F::Reducer, i)).collect();
    if n.arms.len() == 2 && elbows > 0 {
        let total: usize = reds.iter().sum();
        for (i, r) in reds.iter_mut().enumerate() {
            *r = if n.arms[i].out { total } else { 0 };
        }
    }
    let len = |i: usize| n.arms[i].len * n.arms[i].dir.truncate().length();
    // a "V" with its point at `at`, open to `open`
    let vee = |at: DVec2, open: DVec2| {
        let v = open.perp();
        vec![at + (open * c + v * c) * s, at, at + (open * c - v * c) * s]
    };
    let rhombus = |from: DVec2, u: DVec2| {
        let v = u.perp();
        vec![
            from,
            from + u * rl / 2.0 + v * rw,
            from + u * rl,
            from + u * rl / 2.0 - v * rw,
            from,
        ]
    };
    // the pipe's line stops `d` from the node; short of it (the fitting
    // set off the node), the line goes on to it
    let trim = |out: &mut DrainLayout, i: usize, u: DVec2, d: f64| {
        let d = d.min(len(i) * 0.45);
        if d < 0.0 {
            out.bodies.push(vec![node, node + u * d]);
        }
        out.trims.push((i, d.max(0.0)));
    };
    // a pipe the water comes in by: the fitting's body `l0` from `from`,
    // its reducers, its socket open to the pipe
    let inflow = |out: &mut DrainLayout, i: usize, from: DVec2, u: DVec2, l0: f64| {
        let mut at = from + u * l0;
        if l0 > 1e-9 {
            out.bodies.push(vec![from, at]);
        }
        for _ in 0..reds[i] {
            out.sockets.push(rhombus(at, u));
            at += u * rl;
        }
        out.sockets.push(vee(at, u));
        trim(out, i, u, (at - node).dot(u) + m);
    };
    // the pipe the water leaves by: the fitting's spigot `sp` from `from`
    // into the next socket (a reducer's, then the pipe's)
    let outflow = |out: &mut DrainLayout, i: usize, from: DVec2, u: DVec2, sp: f64| {
        let mut at = from + u * sp;
        if sp > 1e-9 {
            out.bodies.push(vec![from, at]);
        }
        if reds[i] > 0 {
            at += u * m;
            out.sockets.push(vee(at, -u));
            for _ in 0..reds[i] {
                out.sockets.push(rhombus(at, u));
                at += u * rl;
            }
        }
        at += u * m;
        out.sockets.push(vee(at, -u));
        trim(out, i, u, (at - node).dot(u));
    };
    let arms: Vec<usize> = (0..n.arms.len()).collect();
    let o = arms.iter().copied().find(|&i| n.arms[i].out);
    // a stack or an offset seen end on: its circle, the flat pipes'
    // fittings round it
    let end_on: Vec<usize> = arms
        .iter()
        .copied()
        .filter(|&i| flat(i).is_none())
        .collect();
    if !end_on.is_empty() {
        let r = end_on
            .iter()
            .map(|&i| n.arms[i].outer / 2000.0)
            .fold(0.0, f64::max);
        for &i in &arms {
            let Some(u) = flat(i) else { continue };
            let v = u.perp();
            if n.arms[i].out {
                // the stack's foot: the elbow widening from the circle to
                // the pipe's socket
                let mouth = r + r.max(0.5 * s);
                for side in [1.0, -1.0] {
                    out.bodies.push(vec![
                        node + u * (0.8 * r) + v * (0.6 * r * side),
                        node + u * mouth + v * (m * side),
                    ]);
                }
                let mut at = node + u * (mouth + m);
                out.bodies.push(vee(at, -u));
                for _ in 0..reds[i] {
                    out.sockets.push(rhombus(at, u));
                    at += u * rl;
                }
                if reds[i] > 0 {
                    at += u * m;
                    out.sockets.push(vee(at, -u));
                }
                trim(&mut out, i, u, (at - node).dot(u));
            } else {
                inflow(&mut out, i, node + u * r, u, 0.35 * s);
            }
        }
        return out;
    }
    let Some(o) = o else {
        return out;
    };
    let Some(uo) = flat(o) else { return out };
    match (n.arms.len(), n.branch) {
        (2, _) => {
            let i = 1 - o;
            let Some(ui) = flat(i) else { return out };
            if elbows == 0 {
                inflow(&mut out, i, node, ui, 0.0);
                outflow(&mut out, o, node, uo, 0.3 * s);
            } else if elbows == 1 || ui.dot(uo) < -0.9 {
                inflow(&mut out, i, node, ui, 0.75 * s);
                outflow(&mut out, o, node, uo, 0.7 * s);
            } else {
                // two elbows and more: the corner cut, a socket between
                let (p1, p2) = (node + ui * s, node + uo * s);
                let e = (p2 - p1).normalize_or_zero();
                let ld = p1.distance(p2);
                let sp = p1 + e * ((ld - m) / 2.0).max(0.0);
                let v2 = sp + e * m;
                out.bodies.push(vec![p1, sp]);
                out.bodies.push(vec![v2, p2]);
                out.sockets.push(vee(v2, -e));
                inflow(&mut out, i, p1, ui, 0.75 * s);
                outflow(&mut out, o, p2, uo, 0.7 * s);
            }
        }
        (3, Some(bi)) if bi != o => {
            let ru = arms
                .iter()
                .copied()
                .find(|&i| i != o && i != bi)
                .unwrap_or(0);
            let (Some(uu), Some(ub)) = (flat(ru), flat(bi)) else {
                return out;
            };
            let alpha = n
                .parts
                .iter()
                .find(|p| p.kind == F::Branch)
                .and_then(|p| p.angle)
                .unwrap_or(45.0)
                .to_radians();
            let br = ub.dot(uu).clamp(-1.0, 1.0).acos();
            let turns = count(F::Elbow, bi);
            // the branch pipe bent before the tee: the bend on the pipe's
            // line, the tee's stub at its own angle to the run upstream
            let stub = 0.65 * s;
            let jb = stub + reds[bi] as f64 * rl + m + 0.85 * s;
            let bent = (turns > 0 && br.sin() > 0.2).then(|| {
                let l = jb * alpha.sin() / br.sin();
                let sh = jb * (br - alpha).sin() / br.sin();
                let j = node - uu * sh;
                let b = node + ub * l;
                (j, b, l)
            });
            let j = bent.map_or(node, |x| x.0);
            inflow(&mut out, ru, j, uu, 0.9 * s);
            outflow(&mut out, o, j, uo, 1.0 * s);
            match bent {
                None => inflow(&mut out, bi, node, ub, stub),
                Some((j, b, l)) => {
                    let t = (b - j).normalize_or_zero();
                    let mut at = j + t * stub;
                    out.bodies.push(vec![j, at]);
                    for _ in 0..reds[bi] {
                        out.sockets.push(rhombus(at, t));
                        at += t * rl;
                    }
                    out.sockets.push(vee(at, t));
                    // the elbow: from its spigot in that socket to the
                    // bend, then along the pipe to its own socket
                    let inlet = b + ub * 0.9 * s;
                    out.bodies.push(vec![at + t * m, b, inlet]);
                    out.sockets.push(vee(inlet, ub));
                    trim(&mut out, bi, ub, l + 0.9 * s + m);
                }
            }
        }
        _ => {
            for &i in &arms {
                let Some(u) = flat(i) else { continue };
                if i == o {
                    outflow(&mut out, i, node, u, 1.0 * s);
                } else {
                    inflow(&mut out, i, node, u, 0.9 * s);
                }
            }
        }
    }
    out
}

/// Cut a drain pipe's plan lines (`items`, the pipe `id`'s) short of the
/// nodes it meets at fittings, as [`drain_layout`] lays them out.
pub fn trim_drain_lines(
    items: &mut Vec<PlanItem>,
    nodes: &[creabim_services::fittings::DrainNode],
    id: ElementId,
    mm: f64,
) {
    for n in nodes {
        if !n.arms.iter().any(|a| a.pipe == id) {
            continue;
        }
        let node = n.pos.truncate();
        for (i, d) in drain_layout(n, mm).trims {
            let a = &n.arms[i];
            if a.pipe != id || d <= 1e-9 {
                continue;
            }
            let Some(u) = a.dir.truncate().try_normalize() else {
                continue;
            };
            let mut next = Vec::with_capacity(items.len() + 1);
            for it in items.drain(..) {
                let PlanItem::Line {
                    id: lid,
                    pen,
                    a: p,
                    b: q,
                } = it
                else {
                    next.push(it);
                    continue;
                };
                // only the pipe's own line through the node
                let off = |x: DVec2| (x - node).perp_dot(u).abs();
                if lid != id || off(p) > 2e-3 || off(q) > 2e-3 {
                    next.push(it);
                    continue;
                }
                let (sp, sq) = ((p - node).dot(u), (q - node).dot(u));
                let (lo, hi) = (-1e-6, d);
                let at = |sv: f64| p + (q - p) * ((sv - sp) / (sq - sp));
                let mut keep: Vec<(f64, f64)> = vec![];
                let (s0, s1) = (sp.min(sq), sp.max(sq));
                if s1 - s0 < 1e-9 {
                    next.push(it);
                    continue;
                }
                if s0 < lo {
                    keep.push((s0, s1.min(lo)));
                }
                if s1 > hi {
                    keep.push((s0.max(hi), s1));
                }
                for (x, y) in keep {
                    if y - x > 1e-6 {
                        next.push(PlanItem::Line {
                            id: lid,
                            pen,
                            a: at(x),
                            b: at(y),
                        });
                    }
                }
            }
            *items = next;
        }
    }
}

/// The marks of the drains' fittings (George 2026-12-09, his sample
/// drawings) a plan draws on the pipe `id`, where it is the node's
/// [`drain_carrier`]: a socket "V" at each joint, its point the way the
/// water goes (the fitting's sockets at the node, the next pipe's a
/// little after it), a cross "X" for each reducer, and the pieces' marks
/// written beside the node ("R125/160", "O160/125", "45°"), dragged
/// where the view keeps them (`moves`, paper mm) with a leader back when
/// far, on an opaque patch with `back`. Returns the symbols and the
/// labels apart, the labels to go over everything; m in the plan.
pub fn drain_fitting_marks(
    nodes: &[creabim_services::fittings::DrainNode],
    id: ElementId,
    moves: &[creabim_core::LabelMove],
    mm: f64,
    rgb: [f32; 3],
    back: bool,
) -> (Vec<PlanItem>, Vec<PlanItem>) {
    use crate::annotation::{Annotation, Shape, TextLook};
    use creabim_services::fittings::FittingKind as F;
    let (mut marks, mut labels) = (vec![], vec![]);
    let line = |pts: Vec<DVec2>, rgb: [f32; 3]| PlanItem::Curve {
        id,
        points: pts,
        rgb,
        dashed: false,
        width: 0.0,
    };
    for n in nodes {
        let Some(ci) = drain_carrier(n) else { continue };
        if n.arms[ci].pipe != id {
            continue;
        }
        let node = n.pos.truncate();
        let lay = drain_layout(n, mm);
        marks.extend(lay.bodies.into_iter().map(|b| line(b, rgb)));
        marks.extend(lay.sockets.into_iter().map(|b| line(b, FITTING_GREEN)));
        // a plug on a free end: a cap square across it, twice
        if n.parts.iter().any(|p| p.kind == F::Plug) {
            if let Some(u) = n.arms[0].dir.truncate().try_normalize() {
                let v = u.perp();
                for off in [0.0, 0.5 * mm] {
                    let at = node - u * off;
                    marks.push(line(vec![at + v * 1.4 * mm, at - v * 1.4 * mm], rgb));
                }
            }
        }
        let text = drain_fitting_text(n);
        if text.is_empty() {
            continue;
        }
        let look = TextLook {
            size: 2.0,
            rgb: Some(LABEL_GREEN),
            back,
            ..TextLook::default()
        };
        // beside the node, clear of every pipe there (the stack's other
        // nodes over it too): across the carrier first, on the side fewer
        // of its pipes go to, else along it
        let uc = n.arms[ci].dir.truncate().normalize();
        let score = |s: DVec2| {
            n.arms
                .iter()
                .enumerate()
                .filter(|(i, _)| *i != ci)
                .map(|(_, a)| a.dir.truncate().dot(s))
                .sum::<f64>()
        };
        let across = if uc.x.abs() >= uc.y.abs() {
            DVec2::Y
        } else {
            DVec2::X
        };
        let along = across.perp();
        let first = if score(across) <= score(-across) {
            across
        } else {
            -across
        };
        let here: Vec<DVec2> = nodes
            .iter()
            .filter(|o| o.pos.truncate().distance(node) < 1e-3)
            .flat_map(|o| o.arms.iter())
            .filter_map(|a| {
                let d = a.dir.truncate();
                (d.length() > 0.5).then(|| d.normalize())
            })
            .collect();
        let worst = |s: DVec2| here.iter().map(|d| d.dot(s)).fold(-1.0, f64::max);
        let candidates = [first, -first, along, -along];
        let side = candidates
            .iter()
            .copied()
            .find(|s| worst(*s) <= 0.35)
            .unwrap_or_else(|| {
                candidates
                    .iter()
                    .copied()
                    .min_by(|a, b| worst(*a).total_cmp(&worst(*b)))
                    .unwrap_or(first)
            });
        let rows: Vec<&str> = text.split('\n').collect();
        let step = look.size * 1.5 * mm;
        let w = rows.iter().map(|l| look.width(l)).fold(0.0, f64::max) * mm;
        let h = rows.len() as f64 * step;
        let reach = side.x.abs() * w + side.y.abs() * h;
        let mid = node + side * (2.5 * mm + reach / 2.0);
        // other nodes of a stack at the same point in plan (branches at
        // two heights, George 2026-12-10 K2): the higher one's label
        // first, this one past it, never over it
        let before: usize = nodes
            .iter()
            .enumerate()
            .filter(|(j, o)| {
                o.pos.truncate().distance(node) < 1e-3
                    && (o.pos.z > n.pos.z + 1e-6
                        || (o.pos.z - n.pos.z).abs() <= 1e-6
                            && *j < nodes.iter().position(|x| std::ptr::eq(x, n)).unwrap_or(0))
            })
            .map(|(_, o)| {
                let t = drain_fitting_text(o);
                if t.is_empty() {
                    0
                } else {
                    t.split('\n').count()
                }
            })
            .sum();
        let away = if side.y.abs() > 0.5 { side } else { -DVec2::Y };
        let mid = mid + away * (before as f64 * step);
        let home = mid + DVec2::new(-w / 2.0, (rows.len() as f64 - 1.0) * step / 2.0);
        let k = n.arms[ci].n;
        let by = moves
            .iter()
            .find(|m| m.of == id && m.n == k)
            .map_or(DVec2::ZERO, |m| m.by);
        let at = home + by * mm;
        // dragged away: a leader back to the node
        let leader = (by.length() > 6.0).then_some(node);
        labels.push(PlanItem::Annotation {
            id,
            item: Box::new(Annotation {
                shape: Shape::Note {
                    at,
                    leader,
                    elbow: None,
                    angle: 0.0,
                },
                text,
                look,
                mm,
            }),
        });
    }
    (marks, labels)
}

/// Where a drain fitting's label of the pipe `id` sits by itself in a
/// plan, and its number among the pipe's ([`creabim_core::LabelMove::n`]):
/// the drag of a label finds which it is from where it was put.
pub fn drain_label_homes(
    nodes: &[creabim_services::fittings::DrainNode],
    id: ElementId,
    mm: f64,
) -> Vec<(u32, DVec2)> {
    let mut out = vec![];
    for (it, n) in drain_fitting_marks(nodes, id, &[], mm, [0.0; 3], false)
        .1
        .iter()
        .zip(nodes.iter().filter(|n| {
            drain_carrier(n).is_some_and(|ci| n.arms[ci].pipe == id)
                && !drain_fitting_text(n).is_empty()
        }))
    {
        if let PlanItem::Annotation { item, .. } = it {
            if let crate::annotation::Shape::Note { at, .. } = item.shape {
                let ci = drain_carrier(n).unwrap_or(0);
                out.push((n.arms[ci].n, at));
            }
        }
    }
    out
}

/// Where a drain accessory's label (a vent head "HL810-DN100", an air
/// admittance valve "HL900N-DN100", a cleanout "ČK-DN100") sits by
/// itself in a plan: beside and below the valve.
pub fn drain_valve_home(at: DVec2, mm: f64) -> DVec2 {
    at + DVec2::new(3.0, -3.5) * mm
}

/// The label a plan writes at a drain accessory, as the office's drawings
/// do ("HL600-DN100" under a rainwater stack, George 2026-12-09): its
/// product, dragged where the view keeps it (`moves`, its number 0) with
/// a leader back when far, on an opaque patch with `back`; with
/// `under_mark` (a roof plan) a line under its stack's mark and size.
#[allow(clippy::too_many_arguments)]
pub fn drain_valve_label(
    model: &Model,
    e: &Element,
    x: &creabim_core::mep::Valve,
    moves: &[creabim_core::LabelMove],
    mm: f64,
    back: bool,
    under_mark: bool,
) -> Option<PlanItem> {
    use crate::annotation::{Annotation, Shape, TextLook};
    let Some(creabim_core::ElementKind::Pipe(p)) = model.get(x.pipe).map(|h| &h.kind) else {
        return None;
    };
    if !creabim_services::fittings::is_drain(p.kind()) {
        return None;
    }
    let product = creabim_services::drainacc::of_valve(&x.kind, p, x.product.as_deref())?;
    let node = x.at(p).truncate();
    let by = moves
        .iter()
        .find(|m| m.of == e.id && m.n == 0)
        .map_or(DVec2::ZERO, |m| m.by);
    // the accessories of one stack (a vent head over a cleanout) one
    // line under another, the highest first, so none hides another
    // (2026-12-12: the cleanout's mark covered HL810's)
    let z_of = |v: &creabim_core::mep::Valve, q: &Pipe| {
        model.level(q.level).map_or(0.0, |l| l.elevation) + v.at(q).z
    };
    let me = (z_of(x, p), e.id);
    let above = model
        .iter()
        .filter(|o| o.id != e.id)
        .filter_map(|o| match &o.kind {
            creabim_core::ElementKind::Valve(v) => {
                let q = v.host(model)?;
                (creabim_services::fittings::is_drain(q.kind())
                    && v.at(q).truncate().distance(node) < 0.05
                    && creabim_services::drainacc::of_valve(&v.kind, q, v.product.as_deref())
                        .is_some())
                .then(|| (z_of(v, q), o.id))
            }
            _ => None,
        })
        .filter(|o| o.0 > me.0 + 1e-6 || (o.0 - me.0).abs() <= 1e-6 && o.1 < me.1)
        .count();
    // in the roof plan a vent head's under its stack's mark and size, a
    // line lower ("K1.110 / HL810-DN100", George's ZTI roof sample
    // 2026-12-13), not over the size
    let lower = if under_mark
        && p.start.truncate().distance(p.end.truncate()) < 1e-6
        && stack_mark(model, p).is_some()
    {
        4.7
    } else {
        0.0
    };
    let at =
        drain_valve_home(node, mm) + by * mm - DVec2::Y * (3.2 * mm * above as f64 + lower * mm);
    Some(PlanItem::Annotation {
        id: e.id,
        item: Box::new(Annotation {
            shape: Shape::Note {
                at,
                leader: (by.length() > 6.0).then_some(node),
                elbow: None,
                angle: 0.0,
            },
            text: product.mark,
            look: TextLook {
                size: 2.0,
                rgb: Some(LABEL_GREEN),
                back,
                ..TextLook::default()
            },
            mm,
        }),
    })
}

/// What a services drawing writes at a pipe, as the office's: a water
/// pipe its system's code and outside diameter by wall (`SV 25x3.5`), a drain its
/// `DN`, the rest their system's code and size.
pub fn pipe_text(p: &Pipe) -> String {
    use creabim_core::mep::SystemKind as K;
    let n = |v: f64| {
        if (v - v.round()).abs() < 0.05 {
            format!("{v:.0}")
        } else {
            format!("{v:.1}")
        }
    };
    // an insulated pipe with an `i` after its size (George 2026-11-26)
    let i = if p.insulation() > 0.0 { "i" } else { "" };
    let size = format!(
        "{}x{}{i}",
        n(p.outer_mm),
        n((p.outer_mm - p.inner_mm).max(0.0) / 2.0)
    );
    match p.kind() {
        // SV, TV, C before the size (George 2026-11-26)
        K::ColdWater => format!("SV {size}"),
        K::HotWater => format!("TV {size}"),
        K::Circulation => format!("C {size}"),
        // a duct: its diameter, and its insulation under it, as VZT
        // drawings write them (George 2026-11-25)
        // and its height above the floor, as the samples write it: a
        // round duct's axis "OS 2800 NP", a rectangular one's bottom
        // edge "SH 2400 NP", its size "400/200" (George 2026-11-25)
        K::AirSupply | K::AirExhaust => {
            let mut lines = vec![match p.height_mm {
                Some(h) => format!("{}/{}", n(p.nominal_mm), n(h)),
                None => format!("Ø{}", n(p.nominal_mm)),
            }];
            if (p.start.z - p.end.z).abs() < 1e-3 && !p.is_vertical() {
                let z = p.start.z * 1000.0;
                lines.push(match p.height_mm {
                    Some(h) => format!("SH {:.0} NP", z - h / 2.0),
                    None => format!("OS {z:.0} NP"),
                });
            }
            if p.insulation() > 0.0 {
                lines.push(format!(
                    "{} {} mm",
                    creabim_core::words::tr("insulation"),
                    n(p.insulation())
                ));
            }
            lines.join("\n")
        }
        // a drain by its outside diameter, and its fall where wider than
        // D50, as the office's plans write it: "D125 - 2%" (George
        // 2026-12-09, foul and rainwater alike)
        K::Sanitary | K::Storm => {
            let (a, b) = (p.start, p.end);
            let run = a.truncate().distance(b.truncate());
            let fall = (a.z - b.z).abs();
            let slope = (run > 1e-6 && !p.is_vertical()).then_some(fall / run * 100.0);
            match slope.filter(|s| *s > 0.05 && p.outer_mm > 50.1) {
                Some(s) => {
                    let s = (s * 10.0).round() / 10.0;
                    let s = if (s - s.round()).abs() < 1e-9 {
                        format!("{s:.0}")
                    } else {
                        format!("{s:.1}").replace('.', ",")
                    };
                    format!("D{}{i} - {s}%", n(p.outer_mm))
                }
                None => format!("D{}{i}", n(p.outer_mm)),
            }
        }
        K::Flue => {
            format!("DN{}{i}", n(p.nominal_mm))
        }
        // a split heat pump's set: its liquid and gas pipe, insulated,
        // and the communication cable with them (George 2026-11-29)
        K::Refrigerant => {
            let i = if p.insulation() > 0.0 { "i" } else { "" };
            let mm = |v: f64| format!("{v:.2}").replace('.', ",");
            format!(
                "CH Cu {}/{}{i} + {}",
                mm(p.nominal_mm),
                mm(p.outer_mm),
                creabim_core::words::tr("cable")
            )
        }
        // heating: its size and "iz" when insulated, as the office's
        // plans write it: "16x2,0", "17x2,0iz" (George 2026-11-29)
        K::HeatingSupply | K::HeatingReturn => {
            let c = |v: f64| n(v).replace('.', ",");
            let iz = if p.insulation() > 0.0 { "iz" } else { "" };
            format!(
                "{}x{:.1}{iz}",
                c(p.outer_mm),
                (p.outer_mm - p.inner_mm).max(0.0) / 2.0
            )
            .replace('.', ",")
        }
        _ => format!("{} {size}", p.system),
    }
}

/// The letter of the stacks of a system's kind, as the office's drawings
/// mark them: `K` foul drains, `D` rainwater, `V` water, `P` gas, `S`
/// heating, `M` medical gases (George 2026-12-09). None for the rest.
pub fn stack_letter(k: creabim_core::mep::SystemKind) -> Option<&'static str> {
    use creabim_core::mep::SystemKind as K;
    match k {
        K::Sanitary => Some("K"),
        K::Storm => Some("D"),
        K::ColdWater | K::HotWater | K::Circulation => Some("V"),
        K::Gas => Some("P"),
        K::HeatingSupply | K::HeatingReturn => Some("S"),
        K::MedGas => Some("M"),
        _ => None,
    }
}

/// The mark of the stack a riser is of, as the office's drawings number
/// them ([`stack_letter`]), with its number among the model's stacks of
/// that letter, counted from the left and then from the bottom of the
/// plan, so a stack has one mark on every floor. None for the other
/// systems' risers.
pub fn stack_mark(model: &Model, p: &Pipe) -> Option<String> {
    stack_mark_at(model, p.kind(), p.start.truncate())
}

/// The mark of the stack of system kind `kind` standing at `at` in plan
/// ([`stack_mark`]); a downpipe's foot is a rainwater stack's place.
pub fn stack_mark_at(
    model: &Model,
    kind: creabim_core::mep::SystemKind,
    at: DVec2,
) -> Option<String> {
    use creabim_core::ElementKind;
    let letter = stack_letter;
    let l = letter(kind)?;
    // a foul fixture's drop through the floor into the collector is part
    // of its connecting pipe, no stack (STN 73 6760 tab. 6; George
    // 2026-12-11: the sink's and the washing machine's D50 drops got K
    // marks)
    let drops = if kind == creabim_core::mep::SystemKind::Sanitary {
        creabim_services::drainnorm::drops(model)
    } else {
        vec![]
    };
    // a stack's place, to the centimetre; water risers standing together
    // (cold, hot, circulation within 30 cm) are one stack, and so are a
    // heating supply and return, the medical gases' pipes side by side
    let cell = |q: DVec2| ((q.x * 100.0).round() as i64, (q.y * 100.0).round() as i64);
    // the vertical pipes of the letter: their places and heights
    let upright: Vec<((i64, i64), f64, f64)> = model
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::Pipe(o)
                if letter(o.kind()) == Some(l)
                    && o.start.truncate().distance(o.end.truncate()) < 1e-6
                    && !drops.contains(&e.id) =>
            {
                let z = model.level(o.level).map_or(0.0, |l| l.elevation);
                Some((
                    cell(o.start.truncate()),
                    z + o.start.z.min(o.end.z),
                    z + o.start.z.max(o.end.z),
                ))
            }
            _ => None,
        })
        .collect();
    // a stack goes through a ceiling into another storey; a rise or a
    // drop within its storey, into the floor too, is none (the office's
    // rule of drawing, for every trade)
    let floors = floors_between(model);
    let through = |c: (i64, i64)| {
        let here = upright.iter().filter(|u| u.0 == c);
        let lo = here.clone().map(|u| u.1).fold(f64::MAX, f64::min);
        let hi = here.map(|u| u.2).fold(f64::MIN, f64::max);
        floors.iter().any(|f| lo < f - CEILING && hi > f - 1e-6)
    };
    let mut places: Vec<(i64, i64)> = upright.iter().map(|u| u.0).collect();
    places.sort();
    places.dedup();
    places.retain(|c| through(*c));
    // the downpipes drawn on the facades are the rainwater stacks too, a
    // D mark each in the ZTI plans, numbered with the others (George
    // 2026-12-13: "D3-110")
    if l == "D" {
        places.extend(
            crate::rainplan::feet_places(model)
                .into_iter()
                .map(|(_, q)| cell(q)),
        );
        places.sort();
        places.dedup();
    }
    let near = if matches!(l, "V" | "S" | "M") { 30 } else { 0 };
    let mut stacks: Vec<(i64, i64)> = vec![];
    for q in places {
        if !stacks
            .iter()
            .any(|s| (s.0 - q.0).abs() <= near && (s.1 - q.1).abs() <= near)
        {
            stacks.push(q);
        }
    }
    let me = cell(at);
    let i = stacks
        .iter()
        .position(|s| (s.0 - me.0).abs() <= near && (s.1 - me.1).abs() <= near)?;
    Some(format!("{l}{}", i + 1))
}

/// Does a riser from `lo` to `hi` (absolute heights, m) go through a
/// ceiling into another storey, so it is a stack with a mark ([`stack_mark`])?
pub fn passes_ceiling(model: &Model, lo: f64, hi: f64) -> bool {
    floors_between(model)
        .iter()
        .any(|f| lo < f - CEILING && hi > f - 1e-6)
}

/// Which way a riser goes on out of the storey of plan `level`: up into
/// a level over it, down into one under it: into another level's height,
/// from the top of the level under that one, by more than 5 cm. The
/// riser is taken with the vertical pipes of its system standing in its
/// place and joining it, so a stack drawn a piece a storey is one. Every
/// level counts, the foundations' too (George 2026-12-13: the stacks and
/// the D50 drops going down from the ground floor into the ground get
/// their arrow down there, up in the foundations' plan). A rise or a drop
/// within the storey goes neither way.
pub fn stack_ways(model: &Model, storeys: &Storeys, p: &Pipe, level: ElementId) -> (bool, bool) {
    use creabim_core::ElementKind;
    let at = p.start.truncate();
    if at.distance(p.end.truncate()) > 1e-6 {
        return (false, false);
    }
    let Some(&(_, e0, _, _)) = storeys.get(level) else {
        return (false, false);
    };
    let abs = |o: &Pipe| {
        let z = model.level(o.level).map_or(0.0, |l| l.elevation);
        (z + o.start.z.min(o.end.z), z + o.start.z.max(o.end.z))
    };
    let upright: Vec<(f64, f64)> = model
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::Pipe(o)
                if o.kind() == p.kind()
                    && o.start.truncate().distance(o.end.truncate()) < 1e-6
                    && o.start.truncate().distance(at) < 0.01 =>
            {
                Some(abs(o))
            }
            _ => None,
        })
        .collect();
    // grown by the pieces it meets, up and down
    let (mut lo, mut hi) = abs(p);
    loop {
        let (l0, h0) = (lo, hi);
        for (a, b) in &upright {
            if *a <= hi + 0.02 && *b >= lo - 0.02 {
                lo = lo.min(*a);
                hi = hi.max(*b);
            }
        }
        if (l0, h0) == (lo, hi) {
            break;
        }
    }
    let (mut up, mut down) = (false, false);
    for s in &storeys.0 {
        if s.0 == level || (s.1 - e0).abs() < 1e-6 || !storeys.first_at(s.0) {
            continue;
        }
        // its height as its plan shows pipes: from the top of the level
        // under it (George 2026-12-13: a shower's drop up to the floor
        // goes up out of the foundations)
        if hi.min(s.1 + s.2) - lo.max(storeys.floor_of(s.1)) > 0.05 {
            if s.1 > e0 {
                up = true;
            } else {
                down = true;
            }
        }
    }
    // out over the highest level's top, through the roof: up as well
    let top = storeys
        .0
        .iter()
        .map(|s| s.1 + s.2)
        .fold(f64::NEG_INFINITY, f64::max);
    up |= hi > top + 0.05;
    (up, down)
}

/// Whether a point of a plan lies on one of its labels' texts or tags'
/// bubbles (with a little margin): what a riser's arrow keeps clear of.
/// `mm` is plan units per paper mm.
pub fn on_label(labels: &[PlanItem], q: DVec2, mm: f64) -> bool {
    use crate::paper::Anchor;
    labels.iter().any(|it| match it {
        PlanItem::Tag { at, text, look, .. } => {
            q.distance(*at) < (look.width(text) / 2.0 + 1.2) * mm
        }
        PlanItem::Annotation { item, .. } => {
            // set on their middle: half a letter up and down
            let h = item.look.size * 0.45 * mm;
            item.marks(mm).texts.iter().any(|t| {
                let w = item.look.width(&t.text) * mm;
                let x0 = match t.anchor {
                    Anchor::Middle => -w / 2.0,
                    Anchor::End => -w,
                    _ => 0.0,
                };
                // into the text's own frame
                let l = DVec2::from_angle(-t.angle).rotate(q - t.at);
                let pad = 0.4 * mm;
                l.x > x0 - pad && l.x < x0 + w + pad && l.y.abs() < h + pad
            })
        }
        // a text set on its middle (a downpipe's mark, crate::rainplan)
        PlanItem::Text {
            at,
            text,
            size,
            align,
            ..
        } => {
            let w = crate::annotation::TextLook {
                size: *size,
                ..Default::default()
            }
            .width(text)
                * mm;
            let x0 = match align {
                Anchor::Middle => -w / 2.0,
                Anchor::End => -w,
                _ => 0.0,
            };
            let l = q - *at;
            let pad = 0.4 * mm;
            l.x > x0 - pad && l.x < x0 + w + pad && l.y.abs() < 0.5 * size * mm + pad
        }
        _ => false,
    })
}

/// The arrows a riser's circle is drawn with in the plan of `level`, as
/// the office's drawings show it (George 2026-12-12, his samples): a thin
/// line out of the circle, up and to the right with an open head where it
/// goes up into a level over it, down and to the left where it goes down
/// into one under it, both through the circle where it passes on. Solid,
/// in the pipe's colour; none where it only rises or drops within the
/// storey ([`stack_ways`]). `along` are the ways the plan's lying pipes
/// leave its place: the arrow is turned off them, never drawn along one
/// (George 2026-12-13). `mm` is plan units per paper mm.
#[allow(clippy::too_many_arguments)]
pub fn stack_arrows(
    model: &Model,
    storeys: &Storeys,
    e: &Element,
    p: &Pipe,
    level: ElementId,
    along: &[DVec2],
    labels: &[PlanItem],
    spatial: bool,
    mm: f64,
) -> Vec<PlanItem> {
    let (up, down) = stack_ways(model, storeys, p, level);
    if !up && !down {
        return vec![];
    }
    let a = p.start.truncate();
    // the circle it starts from, as wide as it is drawn
    let (w, h) = p.section_m();
    let r = if p.kind().is_air() || spatial {
        w.max(h) / 2.0 + p.insulation_mm / 1000.0
    } else if creabim_services::fittings::is_drain(p.kind()) && p.outer_mm > 0.0 {
        p.outer_mm / 2000.0
    } else {
        RISER_MARK
    }
    .max(RISER_MARK);
    let pen = Pen::Drafted(creabim_core::LineLook {
        pen: creabim_core::LinePen::Thick,
        kind: creabim_core::LineType::Solid,
    });
    riser_arrow_lines(a, r, up, down, along, labels, mm)
        .into_iter()
        .map(|(a, b)| PlanItem::Line {
            id: e.id,
            pen,
            a,
            b,
        })
        .collect()
}

/// The lines of a riser's arrows out of its circle (centre `a`, radius
/// `r`): up and to the right into the level over it, down and to the
/// left into the one under it, one line with a head at each end passing
/// on ([`stack_arrows`]); turned off the pipes leaving it (`along`) and
/// the labels written about it. Also a downpipe's in the ZTI plans
/// (George 2026-12-13).
#[allow(clippy::too_many_arguments)]
pub fn riser_arrow_lines(
    a: DVec2,
    r: f64,
    up: bool,
    down: bool,
    along: &[DVec2],
    labels: &[PlanItem],
    mm: f64,
) -> Vec<(DVec2, DVec2)> {
    if !up && !down {
        return vec![];
    }
    let line = |a: DVec2, b: DVec2| (a, b);
    // 8 mm out of the circle on paper, a narrow open head 2 mm long
    let (len, head, spread) = (8.0 * mm, 2.0 * mm, 17f64.to_radians());
    // its slant: 45° unless a pipe leaves the circle that way or a label
    // stands across it, then the nearest that stays clear of them (of
    // the pipes at least), up and to the left only where nothing to the
    // right is clear; drawn over the labels
    let off_pipes = |d: DVec2| along.iter().all(|o| d.dot(*o) < 18f64.to_radians().cos());
    // how much of it a label covers: points along it on a label
    let covered = |d: DVec2| {
        (1..=8)
            .filter(|k| on_label(labels, a + d * (r + len * *k as f64 / 8.0), mm))
            .count()
    };
    let slants: Vec<DVec2> = [45.0, 60.0, 30.0, 70.0, 135.0, 120.0, 150.0, 20.0]
        .iter()
        .map(|deg: &f64| DVec2::from_angle(deg.to_radians()))
        .collect();
    let fits = |d: DVec2| (!up || off_pipes(d)) && (!down || off_pipes(-d));
    let cover = |d: DVec2| (if up { covered(d) } else { 0 }) + if down { covered(-d) } else { 0 };
    // the first clear of both, else the least covered of those clear of
    // the pipes
    let ne = slants
        .iter()
        .copied()
        .filter(|d| fits(*d))
        .min_by_key(|d| cover(*d))
        .unwrap_or(slants[0]);
    let mut out = vec![];
    for (on, d) in [(up, ne), (down, -ne)] {
        if !on {
            continue;
        }
        let tip = a + d * (r + len);
        // passing on: one line through the circle, a head at each end
        let from = if up && down {
            a - d * (r + len)
        } else {
            a + d * r
        };
        if !(up && down && d == -ne) {
            out.push(line(from, tip));
        }
        for s in [spread, -spread] {
            out.push(line(tip, tip - DVec2::from_angle(s).rotate(d) * head));
        }
    }
    out
}

/// As far under a storey's floor as its ceiling below may reach, m: a
/// pipe that only dips into the floor stays above it.
pub const CEILING: f64 = 0.5;

/// The ceilings a stack may go through: the floors that have a storey
/// under them and the top storey's ceiling.
fn floors_between(model: &Model) -> Vec<f64> {
    let mut z: Vec<f64> = model.levels().map(|(_, l)| l.elevation).collect();
    // and the top storey's ceiling, which a vent goes through to the roof
    let top = model
        .levels()
        .map(|(_, l)| l.elevation + l.height)
        .fold(f64::MIN, f64::max);
    z.push(top);
    z.sort_by(f64::total_cmp);
    z.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
    z.into_iter().skip(1).collect()
}

/// Does a rainwater pipe lead on from the stack standing at `at`: one
/// that is no riser, with an end at the stack?
pub(crate) fn led_away(model: &Model, at: DVec2) -> bool {
    use creabim_core::mep::SystemKind as K;
    model.iter().any(|e| match &e.kind {
        creabim_core::ElementKind::Pipe(o) if o.kind() == K::Storm => {
            let (a, b) = (o.start.truncate(), o.end.truncate());
            a.distance(b) > 1e-6 && (a.distance(at) < 0.05 || b.distance(at) < 0.05)
        }
        _ => false,
    })
}

/// The green the office's services drawings write their pipes' sizes
/// and fixtures' marks in.
pub const LABEL_GREEN: [f32; 3] = [0.0, 0.6, 0.32];

/// Where a lying pipe runs about its floor, as its label says.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Bed {
    /// In the floor's build-up, over its slab's load-bearing layer.
    Floor,
    /// In the slab's load-bearing layer.
    Slab,
    /// Under the lowest storey's slab, in the ground.
    UnderSlab,
    /// In the ground out of the building.
    Ground,
    /// Hung under the slab over a storey.
    Ceiling,
}

impl Bed {
    fn text(self) -> &'static str {
        match self {
            Bed::Floor => "in the floor",
            Bed::Slab => "in the slab",
            Bed::UnderSlab => "in the ground under the slab",
            Bed::Ground => "in the ground",
            Bed::Ceiling => "under the ceiling",
        }
    }
}

/// How far under a slab a pipe still hangs from it, m.
const UNDER_CEILING: f64 = 0.5;

/// Where a lying pipe `z` over level `level` runs at `p` in plan, by its
/// height against the slab over it there and that slab's layers (its
/// build-up over the first load-bearing layer): `floors` the storeys'
/// elevations, the lowest first. None where it runs free in a room.
fn bed(
    model: &Model,
    floors: &[f64],
    level: creabim_core::ElementId,
    p: DVec2,
    z: f64,
) -> Option<Bed> {
    use creabim_core::ElementKind;
    let elev = |l| model.level(l).map_or(0.0, |x| x.elevation);
    let zw = elev(level) + z;
    let lowest = floors.first().copied().unwrap_or(0.0);
    // the slab over it (or the one it lies in): its top, build-up, depth
    let mut over: Option<(f64, f64, f64)> = None;
    for e in model.iter() {
        let ElementKind::Slab(s) = &e.kind else {
            continue;
        };
        if s.slope.is_some()
            || s.boundary.len() < 3
            || !creabim_core::polygon::contains(&s.boundary, p)
            || s.holes
                .iter()
                .any(|h| h.len() > 2 && creabim_core::polygon::contains(h, p))
        {
            continue;
        }
        let top = elev(s.level) + s.top_offset;
        if top < zw - 0.1 || over.is_some_and(|o| o.0 <= top) {
            continue;
        }
        let build = match creabim_core::assembly::assembly_of(model, e) {
            Some((_, a))
                if a.layers
                    .iter()
                    .any(|l| l.function == creabim_core::assembly::LayerFunction::Structure) =>
            {
                a.spans(s.thickness)[a.core().0].0
            }
            // a slab of no layers: all of it the floor
            _ => s.thickness,
        };
        over = Some((top, build, s.thickness));
    }
    let Some((top, build, depth)) = over else {
        return if zw < lowest - 0.05 {
            Some(Bed::Ground)
        } else if z < 0.1 {
            Some(Bed::Floor)
        } else {
            None
        };
    };
    let ground = top <= lowest + 0.3;
    if zw >= top - build - 1e-3 {
        Some(Bed::Floor)
    } else if zw >= top - depth - 1e-3 {
        Some(Bed::Slab)
    } else if ground {
        Some(Bed::UnderSlab)
    } else if zw >= top - depth - UNDER_CEILING {
        Some(Bed::Ceiling)
    } else {
        None
    }
}

/// The labels of a services plan's pipes: pipes running side by side
/// share one, a line each in their order across, turned along them and
/// set beside the bundle, with where they run (in the floor, in a wall)
/// under them; a riser has its size beside its circle. The same label is
/// not written again within four metres. `mm` is drawing units per paper
/// mm; `view` the drawing, whose own places of risers' marks are taken.
pub fn pipe_labels(
    model: &Model,
    pipes: &[&Element],
    mm: f64,
    view: Option<creabim_core::ElementId>,
) -> Vec<PlanItem> {
    use crate::annotation::{Annotation, Shape, TextLook};
    use creabim_core::ElementKind;
    let look = TextLook {
        size: 2.0,
        rgb: Some(LABEL_GREEN),
        ..TextLook::default()
    };
    let label = |id, at: DVec2, angle: f64, text: String| PlanItem::Annotation {
        id,
        item: Box::new(Annotation {
            shape: Shape::Along { at, angle },
            text,
            look,
            mm,
        }),
    };
    struct Run {
        id: creabim_core::ElementId,
        a: DVec2,
        u: DVec2,
        len: f64,
        z: f64,
        level: creabim_core::ElementId,
        text: String,
        /// where its label was dragged to, from where it falls by itself
        moved: Option<DVec2>,
        /// half its width with the insulation, m: a duct's label stands
        /// clear of its outline
        half: f64,
        /// a duct: "in the floor" only, low as it was
        air: bool,
    }
    let mut out = vec![];
    let mut runs: Vec<Run> = vec![];
    // the stacks met: mark, the first riser and its place, their sizes
    type Stack = (
        String,
        creabim_core::ElementId,
        DVec2,
        Vec<String>,
        Option<DVec2>,
    );
    let mut stacks: Vec<Stack> = vec![];
    for e in pipes {
        let ElementKind::Pipe(p) = &e.kind else {
            continue;
        };
        let (a, b) = (p.start.truncate(), p.end.truncate());
        let len = a.distance(b);
        if len < 1e-6 {
            // a riser: its stack's mark in a circle up and to the right
            // (K1, D2, V1), its size beside that
            let text = pipe_text(p);
            let Some(mark) = stack_mark(model, p) else {
                let home = a + DVec2::X * (RISER_MARK + (look.width(&text) / 2.0 + 1.0) * mm);
                // dragged away: the label alone, no leader (George
                // 2026-11-25)
                let at = home + p.mark_in(view).unwrap_or(DVec2::ZERO);
                out.push(label(e.id, at, 0.0, text));
                continue;
            };
            // risers of one stack share its mark, a line of sizes each
            // and its circle where it was dragged in this drawing, the
            // line kept on the riser (George 2026-11-30)
            match stacks.iter_mut().find(|s| s.0 == mark) {
                Some(s) => {
                    if !s.3.contains(&text) {
                        s.3.push(text);
                    }
                }
                None => stacks.push((mark, e.id, a, vec![text], p.mark_in(view))),
            }
            continue;
        }
        if len < (0.8f64).max(14.0 * mm) {
            continue;
        }
        // reading left to right, or upwards
        let (a, b) =
            if (b.x - a.x).abs() > 1e-9 && b.x < a.x || (b.x - a.x).abs() <= 1e-9 && b.y < a.y {
                (b, a)
            } else {
                (a, b)
            };
        runs.push(Run {
            id: e.id,
            a,
            u: (b - a) / len,
            len,
            z: (p.start.z + p.end.z) / 2.0,
            level: p.level,
            text: pipe_text(p),
            moved: p.mark,
            half: if p.kind().is_air() {
                p.section_m().0 / 2.0 + p.insulation_mm / 1000.0
            } else {
                0.0
            },
            air: p.kind().is_air(),
        });
    }
    // a rainwater riser at a downpipe's foot is that downpipe's stack: its
    // label "D3-110" says it (crate::rainplan)
    let feet = if stacks.iter().any(|s| s.0.starts_with('D')) {
        crate::rainplan::feet_places(model)
    } else {
        vec![]
    };
    for (mark, id, a, sizes, moved) in stacks {
        if mark.starts_with('D')
            && feet
                .iter()
                .any(|(_, q)| q.distance(a) < crate::rainplan::REACH)
        {
            continue;
        }
        // the line starts at the riser; the circle goes where it was put
        // down and to the right of it: up and to the right goes the arrow
        // of a stack going up, down and to the left of one going down
        // (George 2026-12-12)
        let at = a + moved.unwrap_or(DVec2::new(5.0, -5.0) * mm);
        out.push(PlanItem::Tag {
            id,
            anchor: a,
            at,
            elbow: None,
            text: mark.clone(),
            round: true,
            look,
        });
        let mut sizes = sizes;
        // a rainwater pipe nothing leads away from under the ground
        // empties onto it
        if mark.starts_with('D') && !led_away(model, a) {
            sizes.push(creabim_core::words::tr("Discharge above the ground"));
        }
        let w = sizes.iter().map(|t| look.width(t)).fold(0.0, f64::max);
        let beside = at + DVec2::X * (3.5 + w / 2.0) * mm;
        out.push(label(id, beside, 0.0, sizes.join("\n")));
    }
    runs.sort_by(|x, y| y.len.total_cmp(&x.len));
    let in_wall = |level, q: DVec2| {
        model.iter().any(|e| match &e.kind {
            ElementKind::Wall(w) if w.level == level && !w.is_arc() => {
                let d = w.end - w.start;
                let t = ((q - w.start).dot(d) / d.length_squared().max(1e-12)).clamp(0.0, 1.0);
                (w.start + d * t).distance(q) < w.thickness / 2.0
            }
            _ => false,
        })
    };
    let floors = creabim_services::drainnorm::storey_floors(model);
    // a plan of the foundations, under the lowest storey: all there lies
    // in the ground, no need to say so (George 2026-12-12: "nedávaj mi
    // tu ten popis vôbec v základoch")
    let foundations = view
        .and_then(|v| match &model.get(v)?.kind {
            ElementKind::View(v) => match &v.kind {
                creabim_core::ViewKind::Plan { level, .. } => model.level(*level),
                _ => None,
            },
            _ => None,
        })
        .is_some_and(|l| l.elevation < floors.first().copied().unwrap_or(0.0) - 0.05);
    let mut used = vec![false; runs.len()];
    let mut placed: Vec<(String, DVec2)> = vec![];
    for i in 0..runs.len() {
        if used[i] {
            continue;
        }
        used[i] = true;
        let seed = &runs[i];
        let (u, n) = (seed.u, seed.u.perp());
        // along the seed: where the bundle's pipes all run, and each
        // one's place across
        let (mut lo, mut hi) = (0.0, seed.len);
        let mut members = vec![(0.0, i)];
        for j in i + 1..runs.len() {
            let r = &runs[j];
            if used[j] || r.u.perp_dot(u).abs() > 0.02 {
                continue;
            }
            let across = (r.a - seed.a).dot(n);
            let (s0, s1) = (
                (r.a - seed.a).dot(u),
                (r.a - seed.a).dot(u) + r.len * r.u.dot(u),
            );
            let (s0, s1) = (s0.min(s1), s0.max(s1));
            let both = s1.min(hi) - s0.max(lo);
            if across.abs() < 0.4 && both >= 0.5 * r.len.min(hi - lo) {
                used[j] = true;
                members.push((across, j));
                (lo, hi) = (lo.max(s0), hi.min(s1));
            }
        }
        // top line first, as they lie across
        members.sort_by(|x, y| y.0.total_cmp(&x.0));
        let mut lines: Vec<String> = vec![];
        for (_, j) in &members {
            if !lines.contains(&runs[*j].text) {
                lines.push(runs[*j].text.clone());
            }
        }
        let mid = seed.a + u * (lo + hi) / 2.0;
        // where they run by their real height against the floor's build-up
        // and slab (George 2026-12-12: drawn on the ground floor at -0,6 m,
        // they lie under the slab, not in the floor)
        let beds: Vec<Option<Bed>> = members
            .iter()
            .map(|(c, j)| {
                let r = &runs[*j];
                if r.air {
                    (r.z < 0.1).then_some(Bed::Floor)
                } else {
                    bed(model, &floors, r.level, mid + n * *c, r.z)
                }
            })
            .collect();
        let wall = members
            .iter()
            .all(|(c, _)| in_wall(seed.level, mid + n * *c));
        if wall {
            lines.push(creabim_core::words::tr("in the wall"));
        } else if foundations {
        } else if let Some(Some(b)) = beds.first().filter(|f| beds.iter().all(|x| x == *f)) {
            lines.push(creabim_core::words::tr(b.text()));
        }
        let text = lines.join("\n");
        if placed
            .iter()
            .any(|(t, at)| *t == text && at.distance(mid) < 4.0)
        {
            continue;
        }
        placed.push((text.clone(), mid));
        // beside the bundle, clear of its outermost pipe
        let top = members.first().map_or(0.0, |m| m.0);
        let half = lines.len() as f64 * look.size * 1.25 / 2.0;
        let wide = members
            .iter()
            .map(|(_, j)| runs[*j].half)
            .fold(0.0, f64::max);
        let home = mid + n * (top + wide + (half + 1.0) * mm);
        let moved = seed.moved.unwrap_or(DVec2::ZERO);
        // dragged away: the label alone, no leader (George 2026-11-25)
        let at = home + moved;
        out.push(label(seed.id, at, u.to_angle(), text));
    }
    out
}

/// One position of a VZT drawing: a kind of device on the ducts (an
/// extract valve, a fan, a roof outlet, a silencer), each product and
/// size once, numbered as the legend lists them (George 2026-11-25).
#[derive(Clone, Debug, PartialEq)]
pub struct AirPosition {
    /// Its device (zariadenie) and its number in it, as George's sample
    /// VZT drawings number positions: "1.12".
    pub device: usize,
    pub number: usize,
    /// What the device is: "Rekuperácia", "Odvetranie 1.07+1.08", or empty
    /// for the devices drawn by hand.
    pub device_name: String,
    pub name: String,
    pub valves: Vec<creabim_core::ElementId>,
}

impl AirPosition {
    /// "1.12"
    pub fn label(&self) -> String {
        format!("{}.{}", self.device, self.number)
    }
}

/// The devices on the model's ducts, as positions: in the order of the
/// valve kinds, then by name.
pub fn air_positions(model: &Model) -> Vec<AirPosition> {
    use creabim_core::ElementKind;
    use creabim_services::extractfans as xf;
    let mut out: Vec<(usize, AirPosition)> = vec![];
    for e in model.iter() {
        let ElementKind::Valve(v) = &e.kind else {
            continue;
        };
        let Some(p) = v.host(model) else { continue };
        // its device: what its duct's name starts with ("Rekuperácia –
        // …", "Odvetranie 1.07 – …"), as the designs name them
        let device_name = model
            .get(v.pipe)
            .and_then(|d| d.name.split_once(" – ").map(|x| x.0.to_string()))
            .unwrap_or_default();
        if !p.kind().is_air() {
            continue;
        }
        let product = v.product.as_deref().unwrap_or("");
        let name = if let Some(f) = xf::fan(product) {
            let speed = v.preset.as_deref().filter(|_| f.speeds.len() > 1);
            match speed {
                Some(s) => format!("{} {} ({s})", f.maker, f.name),
                None => format!("{} {}", f.maker, f.name),
            }
        } else if let Some(a) = xf::valve(product) {
            format!("{} {}", a.maker, a.name)
        } else {
            let kind = v.kind_def().map_or(v.kind.clone(), |k| k.name.to_string());
            let dn = p.nominal_mm;
            format!("{kind} Ø{dn:.0}")
        };
        let order = creabim_core::mep::VALVE_KINDS
            .iter()
            .position(|k| k.code == v.kind)
            .unwrap_or(usize::MAX);
        match out
            .iter_mut()
            .find(|x| x.1.name == name && x.1.device_name == device_name)
        {
            Some(x) => x.1.valves.push(e.id),
            None => out.push((
                order,
                AirPosition {
                    device: 0,
                    number: 0,
                    device_name,
                    name,
                    valves: vec![e.id],
                },
            )),
        }
    }
    // the devices: heat recovery first, then by name, the hand-drawn last
    let rank = |d: &str| (d.is_empty(), !d.starts_with("Rekuper"), d.to_string());
    out.sort_by(|a, b| {
        rank(&a.1.device_name)
            .cmp(&rank(&b.1.device_name))
            .then(a.0.cmp(&b.0))
            .then_with(|| a.1.name.cmp(&b.1.name))
    });
    let mut devices: Vec<String> = vec![];
    let mut counts: Vec<usize> = vec![];
    out.into_iter()
        .map(|(_, mut x)| {
            let d = match devices.iter().position(|d| *d == x.device_name) {
                Some(d) => d,
                None => {
                    devices.push(x.device_name.clone());
                    counts.push(0);
                    devices.len() - 1
                }
            };
            counts[d] += 1;
            x.device = d + 1;
            x.number = counts[d];
            x
        })
        .collect()
}

/// The position marks the VZT plans still lack, as tags (the Tag tool's
/// own, George 2026-11-25: dragged with the mouse like any tag): each
/// device on the ducts in each ventilation plan of its storey, its number
/// in a circle up and to the right of it, in the label green.
pub fn air_position_tags(model: &Model) -> Vec<Element> {
    use creabim_core::viewmodes::{DisplayMode, Trade};
    use creabim_core::{ElementKind, ViewKind};
    let positions = air_positions(model);
    if positions.is_empty() {
        return vec![];
    }
    let tagged: std::collections::HashSet<(creabim_core::ElementId, creabim_core::ElementId)> =
        model
            .iter()
            .filter_map(|e| match &e.kind {
                ElementKind::Tag(t) if !t.ufh => Some((t.view, t.host)),
                _ => None,
            })
            .collect();
    let mut out = vec![];
    for ve in model.iter() {
        let ElementKind::View(v) = &ve.kind else {
            continue;
        };
        let ViewKind::Plan { level, .. } = v.kind else {
            continue;
        };
        if v.callout.is_some()
            || v.graphics.range.from_above
            || DisplayMode::of(v) != DisplayMode::Services
            || v.trade.is_some_and(|t| t != Trade::Ventilation)
        {
            continue;
        }
        let mm = v.scale / 1000.0;
        for pos in &positions {
            for &id in &pos.valves {
                let Some(ElementKind::Valve(x)) = model.get(id).map(|e| &e.kind) else {
                    continue;
                };
                if x.host(model).is_none_or(|p| p.level != level) || tagged.contains(&(ve.id, id)) {
                    continue;
                }
                let mut t =
                    creabim_core::Tag::new(ve.id, id, x.mark.unwrap_or(DVec2::new(6.0, 6.0) * mm));
                t.color = Some(LABEL_GREEN);
                out.push(Element::new("Position tag", ElementKind::Tag(t)));
            }
        }
    }
    out
}

/// The labels of a pump `id` on a pipe of `level`: one in each plan of
/// that storey for its `trade` (the services plans of no trade or of
/// it), up and to the right of it, dragged like any tag.
pub fn pump_tags(
    model: &Model,
    id: creabim_core::ElementId,
    level: creabim_core::ElementId,
    trade: creabim_core::viewmodes::Trade,
) -> Vec<Element> {
    use creabim_core::viewmodes::DisplayMode;
    use creabim_core::{ElementKind, ViewKind};
    let tagged: Vec<creabim_core::ElementId> = model
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::Tag(t) if t.host == id => Some(t.view),
            _ => None,
        })
        .collect();
    let mut out = vec![];
    for ve in model.iter() {
        let ElementKind::View(v) = &ve.kind else {
            continue;
        };
        let ViewKind::Plan { level: l, .. } = v.kind else {
            continue;
        };
        if l != level
            || v.callout.is_some()
            || v.graphics.range.from_above
            || DisplayMode::of(v) != DisplayMode::Services
            || v.trade.is_some_and(|t| t != trade)
            || tagged.contains(&ve.id)
        {
            continue;
        }
        let mm = v.scale / 1000.0;
        let mut t = creabim_core::Tag::new(ve.id, id, DVec2::new(8.0, 8.0) * mm);
        t.back = true;
        out.push(Element::new("Pump tag", ElementKind::Tag(t)));
    }
    out
}

/// A device's position mark in a VZT drawing: its number in a circle,
/// the leader from the device, the circle where it was dragged to or up
/// and to the right. `mm` is drawing units per paper mm.
pub fn air_mark(
    model: &Model,
    e: &Element,
    v: &creabim_core::mep::Valve,
    number: &str,
    mm: f64,
) -> Option<PlanItem> {
    let pipe = v.host(model)?;
    let anchor = v.at(pipe).truncate();
    let at = anchor + v.mark.unwrap_or(DVec2::new(6.0, 6.0) * mm);
    Some(PlanItem::Tag {
        id: e.id,
        anchor,
        at,
        elbow: None,
        text: number.to_string(),
        round: true,
        look: crate::annotation::TextLook {
            size: 2.5,
            rgb: Some(LABEL_GREEN),
            ..Default::default()
        },
    })
}

/// Which way the air runs in each duct: `true` from its start to its end.
/// The ducts of one system joined end to end are walked from their root:
/// the end at a ventilation unit (an object within 1 m in plan of a loose
/// end), else every loose end without an air terminal on it (a fan's
/// roof outlet). Supply and exhaust to outdoors run away from it, extract
/// and outdoor air towards it. A duct the walk doesn't reach is left out.
pub fn air_flows(model: &Model) -> std::collections::HashMap<creabim_core::ElementId, bool> {
    use creabim_core::mep::SystemKind;
    use creabim_core::ElementKind;
    use std::collections::{HashMap, VecDeque};
    let key = |p: DVec3| {
        (
            (p.x * 500.0).round() as i64,
            (p.y * 500.0).round() as i64,
            (p.z * 500.0).round() as i64,
        )
    };
    let world = |p: &Pipe| {
        let z = DVec3::Z * model.level(p.level).map_or(0.0, |l| l.elevation);
        [p.start + z, p.end + z]
    };
    // ducts per system, and the ends they share
    let ducts: Vec<(&Element, &Pipe)> = model
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::Pipe(p) if p.kind().is_air() => Some((e, p)),
            _ => None,
        })
        .collect();
    // (system, end) to the ducts' ends there
    type Ends = HashMap<(String, (i64, i64, i64)), Vec<(usize, usize)>>;
    let mut at: Ends = HashMap::new();
    for (i, (_, p)) in ducts.iter().enumerate() {
        for (k, q) in world(p).into_iter().enumerate() {
            at.entry((p.system.clone(), key(q)))
                .or_default()
                .push((i, k));
        }
    }
    // the air terminals' ends, and the units
    let mut terminal = vec![[false; 2]; ducts.len()];
    for e in model.iter() {
        if let ElementKind::Valve(v) = &e.kind {
            if v.is_air_terminal() {
                if let Some(i) = ducts.iter().position(|(d, _)| d.id == v.pipe) {
                    terminal[i][usize::from(v.t > 0.5)] = true;
                }
            }
        }
    }
    let units: Vec<DVec2> = model
        .iter()
        .filter_map(|e| match &e.kind {
            // an air handling or heat recovery unit (the catalogue's
            // vzt/duplex/…, a room unit vzt/dec/…)
            ElementKind::Object(o)
                if creabim_core::objects::type_of(model, e)
                    .and_then(|t| t.catalogue.as_deref())
                    .is_some_and(|c| c.starts_with("vzt/duplex/") || c.starts_with("vzt/dec/")) =>
            {
                Some(o.position)
            }
            _ => None,
        })
        .collect();
    let loose = |i: usize, k: usize| {
        let p = ducts[i].1;
        at.get(&(p.system.clone(), key(world(p)[k])))
            .is_none_or(|v| v.len() == 1)
    };
    // the roots of each system's ducts
    let mut seen = vec![[None::<usize>; 2]; ducts.len()];
    let mut queue = VecDeque::new();
    let mut systems: Vec<&str> = ducts.iter().map(|(_, p)| p.system.as_str()).collect();
    systems.sort_unstable();
    systems.dedup();
    for sys in systems {
        let ends: Vec<(usize, usize)> = (0..ducts.len())
            .filter(|&i| ducts[i].1.system == sys)
            .flat_map(|i| [(i, 0), (i, 1)])
            .filter(|&(i, k)| loose(i, k))
            .collect();
        let at_unit: Vec<(usize, usize)> = ends
            .iter()
            .copied()
            .filter(|&(i, k)| {
                let q = world(ducts[i].1)[k].truncate();
                units.iter().any(|u| u.distance(q) < 1.0)
            })
            .collect();
        let roots = if at_unit.is_empty() {
            ends.into_iter().filter(|&(i, k)| !terminal[i][k]).collect()
        } else {
            at_unit
        };
        for (i, k) in roots {
            seen[i][k] = Some(0);
            queue.push_back((i, k));
        }
    }
    // walk out: through a duct to its other end, then to the ducts there
    while let Some((i, k)) = queue.pop_front() {
        let d = seen[i][k].unwrap_or(0);
        let o = 1 - k;
        if seen[i][o].is_none() {
            seen[i][o] = Some(d + 1);
            let p = ducts[i].1;
            for &(j, m) in at
                .get(&(p.system.clone(), key(world(p)[o])))
                .into_iter()
                .flatten()
            {
                if seen[j][m].is_none() {
                    seen[j][m] = Some(d + 1);
                    queue.push_back((j, m));
                }
            }
        }
    }
    let mut out = HashMap::new();
    for (i, (e, p)) in ducts.iter().enumerate() {
        let (Some(a), Some(b)) = (seen[i][0], seen[i][1]) else {
            continue;
        };
        if a == b {
            continue;
        }
        // away from the root: from the start when the start is nearer
        let away = a < b;
        let outward = matches!(p.system.as_str(), "VZP" | "VZE")
            || (p.system_def().map(|s| s.kind) == Some(SystemKind::AirSupply) && p.system != "VZC");
        out.insert(e.id, away == outward);
    }
    out
}

/// A duct as a VZT drawing shows it (George 2026-11-25): its outline in
/// true size in its system's colour (the view colours the lines), washed
/// lightly in that colour, and where it is insulated the insulation's
/// outline round it, thin and dashed in the same colour.
pub fn duct_plan(
    model: &Model,
    e: &Element,
    p: &Pipe,
    flow: Option<bool>,
    mm: f64,
) -> Vec<PlanItem> {
    let rgb = color(p);
    let mut bare = p.clone();
    bare.insulation_mm = 0.0;
    let mut items: Vec<PlanItem> = pipe_plan(model, e, &bare, f64::INFINITY)
        .into_iter()
        .map(|it| match it {
            // a light wash: the outline tells the duct
            PlanItem::Shade { id, points, .. } => PlanItem::Tint {
                id,
                points,
                rgb: rgb.map(|c| c + (1.0 - c) * 0.6),
            },
            other => other,
        })
        .collect();
    if p.insulation_mm > 0.0 {
        for it in pipe_plan(model, e, p, f64::INFINITY) {
            if let PlanItem::Line { id, a, b, .. } = it {
                items.push(PlanItem::Curve {
                    id,
                    points: vec![a, b],
                    rgb,
                    dashed: true,
                    width: 0.0,
                });
            }
        }
    }
    // its axis, thin dash-dot, with an arrow the way the air runs
    // (George's sample VZT drawings)
    let (a, b) = (p.start.truncate(), p.end.truncate());
    if a.distance(b) > 1e-6 {
        let look = creabim_core::LineLook {
            pen: creabim_core::LinePen::Thin,
            kind: creabim_core::LineType::DashDot,
        };
        items.push(PlanItem::Line {
            id: e.id,
            pen: Pen::Drafted(look),
            a,
            b,
        });
        if let Some(fwd) = flow {
            let d = if fwd { b - a } else { a - b }.normalize();
            let len = 2.0 * mm;
            // on longer runs only: a short piece between fittings would
            // be all arrow
            if a.distance(b) > 4.0 * len {
                let tip = (a + b) / 2.0 + d * len / 2.0;
                let solid = creabim_core::LineLook {
                    pen: creabim_core::LinePen::Thin,
                    kind: creabim_core::LineType::Solid,
                };
                for side in [1.0, -1.0] {
                    items.push(PlanItem::Line {
                        id: e.id,
                        pen: Pen::Drafted(solid),
                        a: tip,
                        b: tip - d * len + d.perp() * side * len * 0.4,
                    });
                }
            }
        }
    }
    items
}

/// The storeys a plan may show a pipe in: each level's id, elevation,
/// height and how many walls it holds (of two levels at one elevation,
/// a helper level such as the terrain's gives way to the storey).
pub struct Storeys(Vec<(ElementId, f64, f64, usize)>);

impl Storeys {
    pub fn new(model: &Model) -> Self {
        let mut v: Vec<(ElementId, f64, f64, usize)> = model
            .levels()
            .map(|(e, l)| (e.id, l.elevation, l.height, 0))
            .collect();
        for e in model.iter() {
            if let creabim_core::ElementKind::Wall(w) = &e.kind {
                if let Some(s) = v.iter_mut().find(|s| s.0 == w.level) {
                    s.3 += 1;
                }
            }
        }
        // the highest first, the one with more walls first at one height
        v.sort_by(|a, b| b.1.total_cmp(&a.1).then(b.3.cmp(&a.3)));
        Storeys(v)
    }

    /// Every level: its id, elevation, height and walls, the highest first.
    pub fn levels(&self) -> &[(ElementId, f64, f64, usize)] {
        &self.0
    }

    /// The storey `z` (absolute) lies in: the highest level at or under
    /// it whose height reaches it.
    pub fn at(&self, z: f64) -> Option<ElementId> {
        self.0
            .iter()
            .find(|s| s.1 <= z + 1e-6 && z <= s.1 + s.2 + 1e-6)
            .map(|s| s.0)
    }

    /// The storey a piece of riser at `z` (absolute) belongs to: the
    /// highest level at or under it, else the lowest (a stack's foot in
    /// the ground under the lowest floor).
    pub fn holding(&self, z: f64) -> Option<ElementId> {
        self.0
            .iter()
            .find(|s| s.1 <= z + 1e-6)
            .or_else(|| {
                let low = self.0.iter().map(|s| s.1).fold(f64::MAX, f64::min);
                self.0.iter().find(|s| (s.1 - low).abs() < 1e-6)
            })
            .map(|s| s.0)
    }

    /// Whether a level is the one drawn at its elevation.
    fn first_at(&self, id: ElementId) -> bool {
        self.0
            .iter()
            .find(|s| self.0.iter().any(|t| t.0 == id && (t.1 - s.1).abs() < 1e-6))
            .is_some_and(|s| s.0 == id)
    }

    /// Where the storey at elevation `e0` begins: the top of the storey
    /// under it (a pipe in its floor is its), at most its floor.
    pub fn floor_of(&self, e0: f64) -> f64 {
        self.0
            .iter()
            .filter(|s| s.1 < e0 - 1e-6)
            .map(|s| s.1 + s.2)
            .fold(f64::NEG_INFINITY, f64::max)
            .min(e0)
    }

    fn get(&self, id: ElementId) -> Option<&(ElementId, f64, f64, usize)> {
        self.0.iter().find(|s| s.0 == id)
    }
}

/// The heights a plan of `level` shows pipes between, absolute: its
/// range's bottom and top where they are set (George 2026-11-30: "musí
/// to byť podľa nastavenia aj zobrazenia výšky pohľadu, spodná a horná
/// hranica"), else its storey: from the top of the storey under it to
/// its own height.
pub fn pipe_window(
    model: &Model,
    storeys: &Storeys,
    level: ElementId,
    range: &creabim_core::graphics::PlanRange,
) -> Option<(f64, f64)> {
    if range.bottom.is_none() && range.top.is_none() {
        return None;
    }
    let &(_, e0, h0, _) = storeys.get(level)?;
    let bottom = range
        .bottom
        .map_or_else(|| storeys.floor_of(e0), |b| b.z(model, e0));
    let top = range.top.map_or(e0 + h0, |t| t.z(model, e0));
    Some((bottom, top))
}

/// Whether the plan of `level` shows a pipe: within its range's heights
/// where the range sets them ([`pipe_window`]), else as
/// [`pipe_levels`] puts it.
pub fn pipe_shown(
    storeys: &Storeys,
    p: &Pipe,
    level: ElementId,
    window: Option<(f64, f64)>,
) -> bool {
    let Some((bottom, top)) = window else {
        return pipe_levels(storeys, p).contains(&level);
    };
    let e0 = storeys.get(p.level).map_or(0.0, |s| s.1);
    let (lo, hi) = (e0 + p.start.z.min(p.end.z), e0 + p.start.z.max(p.end.z));
    lo <= top + 1e-6 && hi >= bottom - 1e-6
}

/// Whether the plan of `level` shows a valve or a drain accessory on a
/// pipe it shows ([`pipe_shown`]): within the plan's heights, or out of
/// them with no storey between (a vent head over the roof in the top
/// storey's plan). George 2026-12-11: the stacks' vent heads and air
/// admittance valves (HL810, HL900N) were drawn in the foundations'
/// plan, which only shows the stack going on up.
pub fn valve_shown(
    model: &Model,
    storeys: &Storeys,
    v: &creabim_core::mep::Valve,
    level: ElementId,
    window: Option<(f64, f64)>,
) -> bool {
    let Some(p) = v.host(model) else {
        return false;
    };
    if !pipe_shown(storeys, p, level, window) {
        return false;
    }
    let z = model.level(p.level).map_or(0.0, |l| l.elevation) + v.at(p).z;
    let e0 = model.level(level).map_or(0.0, |l| l.elevation);
    let (bottom, top) = window.unwrap_or_else(|| {
        let h = storeys.get(level).map_or(3.0, |s| s.2);
        (storeys.floor_of(e0), e0 + h)
    });
    if z >= bottom - 1e-6 && z <= top + 1e-6 {
        return true;
    }
    // a storey's floor between the plan and the valve: that storey's
    let floors = creabim_services::drainnorm::storey_floors(model);
    if z > top {
        !floors.iter().any(|f| *f > e0 + 1e-6 && *f <= z + 1e-6)
    } else {
        !floors.iter().any(|f| *f < e0 - 1e-6 && *f >= z - 1e-6)
            && !floors
                .iter()
                .any(|f| (*f - e0).abs() < 1e-6 && z < *f - CEILING)
    }
}

/// The levels whose plans show a pipe (George 2026-11-30: a water
/// service pipe drawn in the foundations' plan, rising to 500 over the
/// ground floor, went on there; the run after the riser lay still in the
/// foundations' plan): a run in the plan of the storey its height lies in
/// (its own level's while it stays within that storey, under its floor
/// down to the top of the storey below included); a riser in its own
/// level's plan and in every other storey's it passes through. A vertical
/// offset within one storey is not a riser and stays in that storey.
pub fn pipe_levels(storeys: &Storeys, p: &Pipe) -> Vec<ElementId> {
    let own = p.level;
    let Some(&(_, e0, h0, _)) = storeys.get(own) else {
        return vec![own];
    };
    let (lo, hi) = (e0 + p.start.z.min(p.end.z), e0 + p.start.z.max(p.end.z));
    if p.start.truncate().distance(p.end.truncate()) < 1e-6 {
        let mut out = vec![own];
        for s in &storeys.0 {
            let overlap = hi.min(s.1 + s.2) - lo.max(s.1);
            if s.0 != own && overlap > 0.05 && storeys.first_at(s.0) && (s.1 - e0).abs() > 1e-6 {
                out.push(s.0);
            }
        }
        return out;
    }
    let mid = (lo + hi) / 2.0;
    if mid > storeys.floor_of(e0) + 1e-6 && mid <= e0 + h0 + 1e-6 {
        return vec![own];
    }
    vec![storeys.at(mid).unwrap_or(own)]
}

/// The pipe in a plan cut `cut` above its level: its outline in plan,
/// washed in its system's colour, in the lightest line where it is cut
/// or seen below, dashed above. Its ends are closed only where it meets no
/// other pipe: at a corner its sides mitre into the other's, a bent pipe
/// turns in its arc.
pub fn pipe_plan(model: &Model, e: &Element, p: &Pipe, cut: f64) -> Vec<PlanItem> {
    let mut items = Vec::new();
    let (a, b) = (p.start, p.end);
    let (w, _) = p.section_m();
    let half = w / 2.0 + p.insulation_mm / 1000.0;
    let (a2, b2) = (a.truncate(), b.truncate());
    let run = b2 - a2;
    let lo = a.z.min(b.z) - half;
    let hi = a.z.max(b.z) + half;
    // the lightest line, cut or seen below: a heavier one would blot a
    // pipe a few millimetres wide at a drawing's scale
    let pen = if hi <= cut || lo < cut {
        Pen::Fine
    } else {
        Pen::Hidden
    };
    let line = |items: &mut Vec<PlanItem>, a: DVec2, b: DVec2| {
        items.push(PlanItem::Line {
            id: e.id,
            pen,
            a,
            b,
        })
    };
    // a riser shows as its section: a square or a circle round its axis
    if run.length() < 1e-6 {
        // no smaller than a drawing still shows: a thin pipe's own
        // section is a dot at 1:50
        let r = half.max(RISER_MARK);
        let pts: Vec<DVec2> = (0..SIDES)
            .map(|i| {
                let t = i as f64 / SIDES as f64 * std::f64::consts::TAU;
                a2 + DVec2::new(t.cos(), t.sin()) * r
            })
            .collect();
        // the riser's stroke: out of the circle, up and to the right
        let d = DVec2::new(1.0, 1.0).normalize();
        line(&mut items, a2 + d * r, a2 + d * (r + 2.0 * RISER_MARK));
        items.push(PlanItem::Shade {
            id: e.id,
            points: pts.clone(),
            rgb: color_in(model, e.id, p),
        });
        for i in 0..pts.len() {
            line(&mut items, pts[i], pts[(i + 1) % pts.len()]);
        }
        return items;
    }
    // joints are found in the model's heights; the plan is level
    let z = model.level(p.level).map_or(0.0, |l| l.elevation);
    let flat = |q: DVec3| (q - DVec3::Z * z).truncate();
    let js = joints(model, p);
    let d = run.normalize();
    let n = d.perp() * half;
    // each end's two corners (right of the run, left of it), whether it
    // is closed, and the arc drawn from it
    let mut corners = [[a2 - n, a2 + n], [b2 - n, b2 + n]];
    let mut closed = [true, true];
    let mut arcs: Vec<Vec<DVec2>> = vec![];
    for (i, j) in js.iter().enumerate() {
        // out of the pipe, at this end
        let out = if i == 0 { -d } else { d };
        match j {
            Joint::Free => {}
            Joint::Node { .. } => closed[i] = false,
            Joint::Bend { at, arc, owner } => {
                let c = flat(*at);
                corners[i] = [c - n, c + n];
                closed[i] = false;
                if *owner {
                    arcs.push(arc.iter().map(|q| flat(*q)).collect());
                }
            }
            Joint::Elbow { to, .. } => {
                let to = to.truncate();
                // a riser there, or nearly back on itself: closed as it is
                let Some(to) = to.try_normalize() else {
                    continue;
                };
                let turn = out.perp_dot(to);
                let cos = out.dot(to);
                if cos < -0.94 {
                    continue;
                }
                // the sides meet the other pipe's on the line that halves
                // the corner: the inner side shorter, the outer longer
                let k = half * turn / (1.0 + cos) * if i == 0 { -1.0 } else { 1.0 };
                let node = if i == 0 { a2 } else { b2 };
                corners[i] = [node - n + out * k, node + n - out * k];
                closed[i] = false;
            }
        }
    }
    // narrower than the largest pipe at an end: a solid triangle there,
    // pointing into this pipe (STN EN ISO 6412)
    let red = creabim_services::fittings::reductions_of(model, p);
    for (i, big) in red.iter().enumerate() {
        let (Some(big), false) = (big, matches!(js[i], Joint::Bend { .. })) else {
            continue;
        };
        let (node, into) = if i == 0 { (a2, d) } else { (b2, -d) };
        let nb = d.perp() * (big / 2000.0 + p.insulation_mm / 1000.0);
        let tip = node + into * taper_len(*big, p.outer_mm).min(run.length() / 2.0);
        // the pipe's own corners are square again: the triangle covers them
        corners[i] = [node - n, node + n];
        closed[i] = false;
        items.push(PlanItem::Shade {
            id: e.id,
            points: vec![node - nb, tip - n, tip + n, node + nb],
            rgb: color_in(model, e.id, p),
        });
        line(&mut items, node - nb, tip - n);
        line(&mut items, node + nb, tip + n);
        line(&mut items, node - nb, node + nb);
    }
    // the fitting's socket on each fitted end: a band a little wider
    // than the pipe, in a darker wash
    if let Some((rs, ls)) = socket(p) {
        let ls = ls.min(run.length() / 2.0);
        let ns = d.perp() * rs;
        let c = color_in(model, e.id, p);
        let dark = [c[0] * 0.7, c[1] * 0.7, c[2] * 0.7];
        for (i, j) in js.iter().enumerate() {
            if !fitted(j) || red[i].is_some() {
                continue;
            }
            let (node, into) = if i == 0 { (a2, d) } else { (b2, -d) };
            let tip = node + into * ls;
            let pts = vec![node - ns, tip - ns, tip + ns, node + ns];
            items.push(PlanItem::Shade {
                id: e.id,
                points: pts.clone(),
                rgb: dark,
            });
            line(&mut items, pts[0], pts[1]);
            line(&mut items, pts[1], pts[2]);
            line(&mut items, pts[2], pts[3]);
        }
    }
    let [[ar, al], [br, bl]] = corners;
    items.push(PlanItem::Shade {
        id: e.id,
        points: vec![ar, br, bl, al],
        rgb: color_in(model, e.id, p),
    });
    line(&mut items, ar, br);
    line(&mut items, al, bl);
    if closed[0] {
        line(&mut items, ar, al);
    }
    if closed[1] {
        line(&mut items, br, bl);
    }
    for arc in arcs {
        // the arc's two sides, each point set off square to the way it runs
        let side = |s: f64| -> Vec<DVec2> {
            (0..arc.len())
                .map(|i| {
                    let (lo, hi) = (i.saturating_sub(1), (i + 1).min(arc.len() - 1));
                    let t = (arc[hi] - arc[lo]).normalize_or_zero();
                    arc[i] + t.perp() * half * s
                })
                .collect()
        };
        let (r, l) = (side(-1.0), side(1.0));
        let mut points = r.clone();
        points.extend(l.iter().rev());
        items.push(PlanItem::Shade {
            id: e.id,
            points,
            rgb: color_in(model, e.id, p),
        });
        for s in [&r, &l] {
            for q in s.windows(2) {
                line(&mut items, q[0], q[1]);
            }
        }
    }
    items
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drain_pipes_stop_at_the_sockets_of_their_fittings() {
        use creabim_services::fittings::{DrainArm, DrainNode, DrainPart, FittingKind as F};
        let (a, b, c) = (ElementId::new(), ElementId::new(), ElementId::new());
        let arm = |pipe, dir: DVec3, outer, out, n| DrainArm {
            pipe,
            dir,
            len: 3.0,
            outer,
            out,
            n,
        };
        let part = |kind, arm, mark: &str, angle| DrainPart {
            kind,
            arm,
            mark: mark.into(),
            label: String::new(),
            code: String::new(),
            d: vec![],
            angle,
        };
        // George's sample: a D125 run on as D160, a square D110 branch
        // into it by a 45° branch and a 45° elbow
        let n = DrainNode {
            pos: DVec3::ZERO,
            arms: vec![
                arm(a, DVec3::Y, 125.0, false, 1),
                arm(b, -DVec3::Y, 160.0, true, 0),
                arm(c, DVec3::X, 110.0, false, 1),
            ],
            parts: vec![
                part(F::Reducer, Some(0), "R125/160", None),
                part(F::Branch, None, "O160/110", Some(45.0)),
                part(F::Elbow, Some(2), "45°", Some(45.0)),
            ],
            branch: Some(2),
        };
        let mm = 0.05;
        let lay = drain_layout(&n, mm);
        // every pipe stops short of the node, the branch further than the
        // run upstream (its elbow is bent before the branch)
        assert_eq!(lay.trims.len(), 3);
        let t = |i| lay.trims.iter().find(|x| x.0 == i).unwrap().1;
        assert!(t(0) > 0.0 && t(1) > 0.0 && t(2) > t(0), "{:?}", lay.trims);
        // sockets: the reducer's, its rhombus, the next pipe's, the
        // branch's and the elbow's
        assert_eq!(lay.sockets.len(), 5);
        // the 45° branch's stub joins the run downstream of the node
        let low = lay
            .bodies
            .iter()
            .flatten()
            .map(|p| p.y)
            .fold(f64::MAX, f64::min);
        assert!(low < -SOCKET_MM * mm);
        // the pipe's line cut there, the rest kept
        let mut items = vec![PlanItem::Line {
            id: c,
            pen: Pen::Projection,
            a: DVec2::new(3.0, 0.0),
            b: DVec2::ZERO,
        }];
        trim_drain_lines(&mut items, std::slice::from_ref(&n), c, mm);
        let PlanItem::Line { a: p, b: q, .. } = items[0] else {
            panic!()
        };
        assert!((p.x.min(q.x) - t(2)).abs() < 1e-9 && p.x.max(q.x) == 3.0);
        // a stack's foot: the pipe starts past the circle of the stack's
        // real size and its widening elbow
        let foot = DrainNode {
            pos: DVec3::ZERO,
            arms: vec![
                arm(a, DVec3::Z, 110.0, false, 1),
                arm(b, DVec3::X, 110.0, true, 0),
            ],
            parts: vec![
                part(F::Elbow, Some(0), "45°", Some(45.0)),
                part(F::Elbow, Some(0), "45°", Some(45.0)),
            ],
            branch: None,
        };
        let lay = drain_layout(&foot, mm);
        assert_eq!(lay.trims.len(), 1);
        assert!(lay.trims[0].1 > 0.11);
        assert_eq!(lay.bodies.len(), 3);
    }
    use creabim_core::{ElementKind, Level, Transaction};

    fn model_with(p: impl FnOnce(creabim_core::ElementId) -> Pipe) -> (Model, Element) {
        let mut m = Model::new();
        let l = Element::new(
            "Ground",
            ElementKind::Level(Level {
                elevation: 0.0,
                height: 3.0,
            }),
        );
        let e = Element::new("Pipe", ElementKind::Pipe(p(l.id)));
        Transaction::new("pipe")
            .insert(l)
            .insert(e.clone())
            .apply(&mut m)
            .unwrap();
        (m, e)
    }

    #[test]
    fn a_transition_is_marked_as_a_threaded_joint_on_its_first_pipe() {
        let mut m = Model::new();
        let l = Element::new(
            "1. NP",
            ElementKind::Level(Level {
                elevation: 0.0,
                height: 3.0,
            }),
        );
        let (a, b) = (
            Element::new("Pipe", ElementKind::Pipe(pipe(l.id, None))),
            Element::new("Pipe", ElementKind::Pipe(pipe(l.id, None))),
        );
        let f = creabim_services::fittings::Fitting {
            kind: creabim_services::fittings::FittingKind::Transition,
            pos: DVec3::new(0.0, 0.0, 0.3),
            level: l.id,
            system: "SV".into(),
            pipe_type: "HERZ".into(),
            d: vec![20.0, 20.0],
            angle: None,
            pipes: vec![a.id, b.id],
            label: String::new(),
            code: String::new(),
        };
        Transaction::new("pipes")
            .insert(l)
            .insert(a.clone())
            .insert(b.clone())
            .apply(&mut m)
            .unwrap();
        let marks = transition_marks(&m, a.id, std::slice::from_ref(&f), 0.24, [0.0; 3]);
        assert_eq!(marks.len(), 2);
        // the bracket square across the pipe, on its side of the node
        let PlanItem::Curve { points, .. } = &marks[0] else {
            panic!()
        };
        assert_eq!(points.len(), 4);
        assert!((points[1].y - 0.12).abs() < 1e-9 && points[1].x > 0.0);
        assert!(transition_marks(&m, b.id, &[f], 0.24, [0.0; 3]).is_empty());
    }

    fn pipe(level: creabim_core::ElementId, height_mm: Option<f64>) -> Pipe {
        Pipe {
            level,
            system: "SV".into(),
            start: DVec3::new(0.0, 0.0, 0.3),
            end: DVec3::new(2.0, 0.0, 0.3),
            pipe_type: "HERZ".into(),
            nominal_mm: 16.0,
            outer_mm: 20.0,
            inner_mm: 16.0,
            height_mm,
            insulation_mm: 0.0,
            insulation_set: false,
            mark: None,
            marks: Vec::new(),
            turn45: None,
            fits: vec![],
        }
    }

    #[test]
    fn a_stack_gets_its_arrows_by_where_it_goes_on_from_each_storey() {
        // George 2026-12-12: up = it goes on into the storey over it,
        // down = into the one under it, both = it passes on; a rise or a
        // drop within the storey keeps its circle alone
        let mut m = Model::new();
        let lv = |n: &str, z: f64| {
            Element::new(
                n,
                ElementKind::Level(Level {
                    elevation: z,
                    height: 3.0,
                }),
            )
        };
        let (l1, l2, l3) = (lv("1. NP", 0.0), lv("2. NP", 3.0), lv("3. NP", 6.0));
        let riser = |level, x: f64, z0: f64, z1: f64, system: &str| {
            let mut p = pipe(level, None);
            p.system = system.into();
            p.start = DVec3::new(x, 0.0, z0);
            p.end = DVec3::new(x, 0.0, z1);
            p
        };
        // a water stack drawn a piece a storey, from the ground floor up
        // into the top one; a heating offset within the middle storey
        let pieces = [
            riser(l1.id, 0.0, 0.3, 3.0, "SV"),
            riser(l2.id, 0.0, 0.0, 3.0, "SV"),
            riser(l3.id, 0.0, 0.0, 1.0, "SV"),
            riser(l2.id, 5.0, 0.3, 2.5, "UKP"),
        ];
        let mut tx = Transaction::new("stack")
            .insert(l1.clone())
            .insert(l2.clone())
            .insert(l3.clone());
        let mut els = vec![];
        for p in pieces {
            let e = Element::new("Pipe", ElementKind::Pipe(p));
            els.push(e.clone());
            tx = tx.insert(e);
        }
        tx.apply(&mut m).unwrap();
        let p = |i: usize| match &els[i].kind {
            ElementKind::Pipe(p) => p.clone(),
            _ => unreachable!(),
        };
        let st = Storeys::new(&m);
        assert_eq!(stack_ways(&m, &st, &p(0), l1.id), (true, false));
        assert_eq!(stack_ways(&m, &st, &p(1), l2.id), (true, true));
        assert_eq!(stack_ways(&m, &st, &p(2), l3.id), (false, true));
        assert_eq!(stack_ways(&m, &st, &p(3), l2.id), (false, false));
        // drawn: one line out of the circle and its head's two strokes;
        // passing on, one line through it and two heads
        let mm = 0.05;
        let up = stack_arrows(&m, &st, &els[0], &p(0), l1.id, &[], &[], false, mm);
        assert_eq!(up.len(), 3);
        let both = stack_arrows(&m, &st, &els[1], &p(1), l2.id, &[], &[], false, mm);
        assert_eq!(both.len(), 5);
        let down = stack_arrows(&m, &st, &els[2], &p(2), l3.id, &[], &[], false, mm);
        assert_eq!(down.len(), 3);
        // up and to the right, down and to the left, solid in its pipe's
        // pen
        let tip = |items: &[PlanItem]| match items[0] {
            PlanItem::Line {
                pen: Pen::Drafted(l),
                b,
                ..
            } => {
                assert_eq!(l.kind, creabim_core::LineType::Solid);
                b
            }
            _ => panic!(),
        };
        assert!(tip(&up).x > 0.3 && tip(&up).y > 0.3);
        assert!(tip(&down).x < -0.3 && tip(&down).y < -0.3);
        assert!(stack_arrows(&m, &st, &els[3], &p(3), l2.id, &[], &[], false, mm).is_empty());
        // a pipe leaving the circle up and to the right: the arrow turned
        // off it, still up and to the right
        let ne = DVec2::new(1.0, 1.0).normalize();
        let turned = stack_arrows(&m, &st, &els[0], &p(0), l1.id, &[ne], &[], false, mm);
        let d = tip(&turned).normalize();
        assert!(d.dot(ne) < 18f64.to_radians().cos() && d.x > 0.0 && d.y > 0.0);
    }

    #[test]
    fn a_pipe_shows_in_the_storey_its_height_lies_in_a_riser_in_both() {
        // George 2026-11-30: foundations −1,30 (0,88 high), ground floor
        // ±0,000; the service pipe drawn in the foundations rises to 500
        // over the ground floor and goes on there
        let mut m = Model::new();
        let lv = |n: &str, z: f64, h: f64| {
            Element::new(
                n,
                ElementKind::Level(Level {
                    elevation: z,
                    height: h,
                }),
            )
        };
        let (f, g) = (lv("Základy", -1.3, 0.884), lv("1. NP", 0.0, 3.0));
        let (fid, gid) = (f.id, g.id);
        Transaction::new("levels")
            .insert(f)
            .insert(g)
            .apply(&mut m)
            .unwrap();
        let at = |a: [f64; 3], b: [f64; 3]| Pipe {
            start: DVec3::from(a),
            end: DVec3::from(b),
            ..pipe(fid, None)
        };
        let s = Storeys::new(&m);
        let under = at([0.0, 0.0, 0.1], [4.0, 0.0, 0.08]);
        let riser = at([4.0, 0.0, 0.08], [4.0, 0.0, 1.8]);
        let over = at([4.0, 0.0, 1.8], [5.0, 0.0, 1.8]);
        assert_eq!(pipe_levels(&s, &under), vec![fid]);
        assert_eq!(pipe_levels(&s, &riser), vec![fid, gid]);
        assert_eq!(pipe_levels(&s, &over), vec![gid]);
        // a ground floor pipe in the floor's build-up stays there, and a
        // vertical offset within the storey is no riser
        let floor = Pipe {
            start: DVec3::new(0.0, 0.0, -0.05),
            end: DVec3::new(2.0, 0.0, -0.05),
            ..pipe(gid, None)
        };
        assert_eq!(pipe_levels(&s, &floor), vec![gid]);
        let up = Pipe {
            start: DVec3::new(0.0, 0.0, -0.05),
            end: DVec3::new(0.0, 0.0, 1.0),
            ..pipe(gid, None)
        };
        assert_eq!(pipe_levels(&s, &up), vec![gid]);
        // the ground floor's plan with its range's bottom lowered to the
        // foundations shows the pipe under the ground too; its top set
        // under 500 leaves the run over the floor out
        let mut range = creabim_core::graphics::PlanRange::default();
        assert_eq!(pipe_window(&m, &s, gid, &range), None);
        range.bottom = Some(creabim_core::graphics::RangeLimit {
            level: fid,
            offset: 0.0,
        });
        let w = pipe_window(&m, &s, gid, &range);
        assert_eq!(w, Some((-1.3, 3.0)));
        assert!(pipe_shown(&s, &under, gid, w));
        assert!(pipe_shown(&s, &over, gid, w));
        range.top = Some(creabim_core::graphics::RangeLimit {
            level: gid,
            offset: 0.3,
        });
        let w = pipe_window(&m, &s, gid, &range);
        assert!(pipe_shown(&s, &under, gid, w) && pipe_shown(&s, &riser, gid, w));
        assert!(!pipe_shown(&s, &over, gid, w));
    }

    #[test]
    fn a_pipe_is_a_closed_cylinder_in_its_systems_colour() {
        let (m, e) = model_with(|l| pipe(l, None));
        let ElementKind::Pipe(p) = &e.kind else {
            unreachable!()
        };
        let mesh = pipe_mesh(&m, p);
        assert!(mesh.is_closed());
        let (lo, hi) = mesh.bounds().unwrap();
        assert!((hi.z - lo.z - 0.02).abs() < 1e-3 && (hi.x - 2.0).abs() < 1e-6);
        assert!((mesh.volume() - std::f64::consts::PI * 0.01 * 0.01 * 2.0).abs() < 2e-5);
        assert_eq!(
            color(p),
            [
                0x2f as f32 / 255.0,
                0x6f as f32 / 255.0,
                0xde as f32 / 255.0
            ]
        );
    }

    #[test]
    fn a_duct_is_a_box() {
        let (m, e) = model_with(|l| {
            let mut p = pipe(l, Some(200.0));
            p.nominal_mm = 400.0;
            p
        });
        let ElementKind::Pipe(p) = &e.kind else {
            unreachable!()
        };
        let mesh = pipe_mesh(&m, p);
        assert!(mesh.is_closed());
        assert!((mesh.volume() - 0.4 * 0.2 * 2.0).abs() < 1e-6);
    }

    /// Two pipes of `kind` meeting at (2, 0) at a right angle, and the
    /// first of them.
    fn corner(kind: &str) -> (Model, Element) {
        let (mut m, e) = model_with(|l| {
            let mut p = pipe(l, None);
            p.pipe_type = kind.into();
            p
        });
        let ElementKind::Pipe(p) = &e.kind else {
            unreachable!()
        };
        let mut q = p.clone();
        q.start = p.end;
        q.end = DVec3::new(2.0, 3.0, 0.3);
        Transaction::new("second")
            .insert(Element::new("Pipe", ElementKind::Pipe(q)))
            .apply(&mut m)
            .unwrap();
        (m, e)
    }

    #[test]
    fn a_services_drawing_marks_its_sanitary_fixtures() {
        use creabim_core::viewmodes::DisplayMode;
        use creabim_core::{Document, ViewKind};
        let mut doc = Document::from_model(creabim_core::sample::furnished_house());
        let rows = creabim_services::fixturespec::legend(doc.model(), None);
        assert!(!rows.is_empty());
        let marks = |m: &Model, view| -> Vec<String> {
            crate::section::view_drawing(m, view)
                .unwrap()
                .items
                .into_iter()
                .filter_map(|i| match i {
                    PlanItem::Annotation { id, item }
                        if matches!(m.get(id).map(|e| &e.kind), Some(ElementKind::Object(_)))
                            && item.look.rgb == Some(LABEL_GREEN) =>
                    {
                        Some(item.text.clone())
                    }
                    _ => None,
                })
                .collect()
        };
        let views: Vec<_> = doc
            .model()
            .iter()
            .filter(|e| {
                matches!(&e.kind, ElementKind::View(v) if matches!(v.kind, ViewKind::Plan { .. }))
            })
            .map(|e| e.id)
            .collect();
        assert!(views.iter().all(|v| marks(doc.model(), *v).is_empty()));
        for v in &views {
            doc.edit(*v, "mode", |e| {
                if let ElementKind::View(v) = &mut e.kind {
                    DisplayMode::Services.apply(v);
                }
            })
            .unwrap();
        }
        let all: Vec<String> = views.iter().flat_map(|v| marks(doc.model(), *v)).collect();
        // every mark written is one of the legend's
        assert!(!all.is_empty());
        assert!(all.iter().all(|m| rows.iter().any(|r| r.spec.mark == *m)));
    }

    #[test]
    fn a_pipe_is_labelled_where_it_really_runs() {
        // George 2026-12-12: a drain drawn on the ground floor at -0,6 m
        // lies in the ground under the slab, not "in the floor"
        let m = creabim_core::sample::sample_house();
        let floors = creabim_services::drainnorm::storey_floors(&m);
        let (level, l) = m
            .levels()
            .find(|(_, l)| (l.elevation - floors[0]).abs() < 1e-6)
            .unwrap();
        let s = m
            .iter()
            .find_map(|e| match &e.kind {
                ElementKind::Slab(s)
                    if (m.level(s.level).unwrap().elevation + s.top_offset - l.elevation).abs()
                        < 0.3 =>
                {
                    Some(s.clone())
                }
                _ => None,
            })
            .expect("a ground floor slab");
        let p = s.boundary.iter().fold(DVec2::ZERO, |a, b| a + *b) / s.boundary.len() as f64;
        let top = m.level(s.level).unwrap().elevation + s.top_offset - l.elevation;
        let at = |z: f64| bed(&m, &floors, level.id, p, z);
        assert_eq!(at(top - 0.01), Some(Bed::Floor));
        assert_eq!(at(top - s.thickness - 0.25), Some(Bed::UnderSlab));
        assert_eq!(at(top + 1.2), None);
        // out of the building, under the ground floor's level
        assert_eq!(
            bed(&m, &floors, level.id, p + DVec2::splat(100.0), -0.6),
            Some(Bed::Ground)
        );
        // the label says so in the storey's plan, but not in the
        // foundations' (George 2026-12-12: "nedávaj mi tu ten popis vôbec
        // v základoch")
        let mut m = m.clone();
        let mut d = pipe(level.id, None);
        d.system = "K".into();
        (d.outer_mm, d.inner_mm, d.nominal_mm) = (110.0, 103.6, 100.0);
        let z = top - s.thickness - 0.25;
        d.start = (p - DVec2::X).extend(z);
        d.end = (p + DVec2::X).extend(z - 0.04);
        let e = Element::new("Drain", ElementKind::Pipe(d));
        let base = Element::new(
            "Foundations",
            ElementKind::Level(creabim_core::Level {
                elevation: floors[0] - 1.3,
                height: 0.9,
            }),
        );
        let storey = Element::new(
            "Plan",
            ElementKind::View(creabim_core::View::plan(level.id)),
        );
        let under = Element::new("Plan", ElementKind::View(creabim_core::View::plan(base.id)));
        // the storeys are the levels with rooms
        let room = Element::new(
            "Room",
            ElementKind::Room(creabim_core::Room {
                level: level.id,
                at: p,
                ..Default::default()
            }),
        );
        creabim_core::Transaction::new("t")
            .insert(e.clone())
            .insert(room)
            .insert(base)
            .insert(storey.clone())
            .insert(under.clone())
            .apply(&mut m)
            .unwrap();
        let said = |view| {
            pipe_labels(&m, &[&e], 0.05, Some(view)).iter().any(|l| {
                matches!(l, PlanItem::Annotation { item, .. }
                    if item.text.contains(&creabim_core::words::tr("in the ground under the slab")))
            })
        };
        assert!(said(storey.id));
        assert!(!said(under.id));
    }

    #[test]
    fn a_drain_elbow_is_drawn_in_its_makers_sizes() {
        // George 2026-12-12: "trošku reálnejšie by to chcelo kresliť tie
        // tvarovky". Wavin KG KGB 45° 110 (SF650200W): z1 25, z2 29, socket
        // depth t 76, socket outside 125 mm (Wavin KG katalóg pp. 178, 181)
        let mut m = creabim_core::sample::sample_house();
        let level = m.levels().next().unwrap().0.id;
        let kg = |a: [f64; 3], b: [f64; 3]| {
            let mut p = pipe(level, None);
            p.system = "K".into();
            p.pipe_type = "KG".into();
            (p.outer_mm, p.inner_mm, p.nominal_mm) = (110.0, 103.6, 100.0);
            p.start = DVec3::from(a);
            p.end = DVec3::from(b);
            p
        };
        let s = std::f64::consts::FRAC_1_SQRT_2;
        let up = kg([0.0, 0.0, -0.50], [1.0, 0.0, -0.52]);
        let down = kg([1.0, 0.0, -0.52], [1.0 + s, s, -0.54]);
        let (eu, ed) = (
            Element::new("K", ElementKind::Pipe(up.clone())),
            Element::new("K", ElementKind::Pipe(down.clone())),
        );
        creabim_core::Transaction::new("t")
            .insert(eu)
            .insert(ed)
            .apply(&mut m)
            .unwrap();
        let node = DVec3::new(1.0, 0.0, -0.52);
        // where its widest part runs along each pipe from the node
        let socket = |p: &Pipe, out: DVec3| {
            let mesh = pipe_mesh(&m, p);
            let (a, _) = ends(&m, p);
            let lift = a - p.start;
            let (mut lo, mut hi, mut r) = (f64::MAX, f64::MIN, 0.0_f64);
            for v in &mesh.positions {
                let q = DVec3::new(v[0] as f64, v[1] as f64, v[2] as f64) - lift - node;
                let t = q.dot(out);
                let rad = (q - out * t).length();
                r = r.max(rad);
                if rad > 0.06 {
                    lo = lo.min(t);
                    hi = hi.max(t);
                }
            }
            (r, lo, hi)
        };
        let back = (up.start - up.end).normalize();
        let on = (down.end - down.start).normalize();
        // the water comes in by the elbow's socket: 29 to 105 mm
        let (r, lo, hi) = socket(&up, back);
        assert!((r - 0.0625).abs() < 1e-3, "{r}");
        assert!(
            (lo - 0.029).abs() < 2e-3 && (hi - 0.105).abs() < 2e-3,
            "{lo} {hi}"
        );
        // leaves by its spigot into the next pipe's socket: KG's z1 stops
        // where that socket begins, 25 to 101 mm
        let (_, lo, hi) = socket(&down, on);
        assert!(
            (lo - 0.025).abs() < 2e-3 && (hi - 0.101).abs() < 2e-3,
            "{lo} {hi}"
        );
    }

    #[test]
    fn pipes_side_by_side_share_a_label() {
        use crate::annotation::Shape;
        let m = creabim_core::sample::sample_house();
        let level = m.levels().next().unwrap().0.id;
        let run = |system: &str, y: f64, outer: f64, inner: f64| {
            let mut p = pipe(level, None);
            p.system = system.into();
            p.start = DVec3::new(1.0, y, 0.0);
            p.end = DVec3::new(4.0, y, 0.0);
            (p.outer_mm, p.inner_mm, p.nominal_mm) = (outer, inner, outer);
            // bare: none picked
            p.insulation_set = true;
            Element::new("Pipe", ElementKind::Pipe(p))
        };
        let mut riser = pipe(level, None);
        riser.system = "K".into();
        riser.nominal_mm = 100.0;
        (riser.outer_mm, riser.inner_mm) = (110.0, 103.6);
        riser.start = DVec3::new(6.0, 3.0, 0.0);
        riser.end = DVec3::new(6.0, 3.0, 2.5);
        // a rise within its storey is no stack: it has no mark
        {
            let mut m = m.clone();
            let e = Element::new("Rise", ElementKind::Pipe(riser.clone()));
            creabim_core::Transaction::new("t")
                .insert(e.clone())
                .apply(&mut m)
                .unwrap();
            let labels = pipe_labels(&m, &[&e], 0.05, None);
            assert!(!labels.iter().any(|l| matches!(l, PlanItem::Tag { .. })));
        }
        // through the ceiling into the storey above it is one
        riser.end = DVec3::new(6.0, 3.0, 4.0);
        let es = [
            run("SV", 2.0, 25.0, 18.0),
            run("TV", 2.1, 25.0, 18.0),
            run("C", 2.2, 20.0, 14.4),
            Element::new("Riser", ElementKind::Pipe(riser)),
        ];
        let ElementKind::Pipe(p) = &es[2].kind else {
            unreachable!()
        };
        assert_eq!(pipe_text(p), "C 20x2.8");
        // insulation by its system writes the `i` too (George 2026-12-03:
        // SV with "podľa systému" was labelled bare)
        let mut auto = p.clone();
        (auto.insulation_mm, auto.insulation_set) = (0.0, false);
        assert_eq!(pipe_text(&auto), "C 20x2.8i");
        // heating: its size, "iz" when insulated (George 2026-11-29)
        let mut h = p.clone();
        h.system = "UKP".into();
        (h.outer_mm, h.inner_mm, h.insulation_mm) = (16.0, 12.0, 0.0);
        assert_eq!(pipe_text(&h), "16x2,0");
        h.insulation_set = false;
        assert_eq!(pipe_text(&h), "16x2,0iz");
        h.insulation_set = true;
        (h.outer_mm, h.inner_mm, h.insulation_mm) = (17.0, 13.0, 9.0);
        assert_eq!(pipe_text(&h), "17x2,0iz");
        let mut doc = creabim_core::Document::from_model(m);
        let mut tx = creabim_core::Transaction::new("pipes");
        for e in &es {
            tx = tx.insert(e.clone());
        }
        doc.commit(tx).unwrap();
        let m = doc.model().clone();
        let refs: Vec<&Element> = es.iter().collect();
        let labels = pipe_labels(&m, &refs, 0.05, None);
        let read = |i: &PlanItem| match i {
            PlanItem::Annotation { item, .. } => (item.text.clone(), item.shape.clone()),
            _ => unreachable!(),
        };
        assert_eq!(labels.len(), 3);
        // the riser: its stack's mark in a circle, and its size
        assert!(matches!(&labels[0], PlanItem::Tag { text, round: true, .. } if text == "K1"));
        let (text, _) = read(&labels[1]);
        // a drain by its outside diameter, as the office's plans write it
        // (George 2026-12-09: "K1-110", "D125 - 2%")
        assert_eq!(text, "D110");
        // one label for the three, the one farthest up first, and where
        // they run
        let (text, shape) = read(&labels[2]);
        assert_eq!(text, "C 20x2.8\nTV 25x3.5\nSV 25x3.5\nin the floor");
        let Shape::Along { at, angle } = shape else {
            unreachable!()
        };
        assert_eq!(angle, 0.0);
        assert!((at.x - 2.5).abs() < 1e-9 && at.y > 2.2);
        // dragged away: the label goes with the drag, no leader
        let mut moved = es[0].clone();
        if let ElementKind::Pipe(p) = &mut moved.kind {
            p.mark = Some(DVec2::new(0.5, 1.0));
        }
        let lone = pipe_labels(&m, &[&moved], 0.05, None);
        let (_, shape) = read(lone.last().unwrap());
        let Shape::Along { at: now, .. } = shape else {
            unreachable!()
        };
        let mut home = es[0].clone();
        if let ElementKind::Pipe(p) = &mut home.kind {
            p.mark = None;
        }
        let first = pipe_labels(&m, &[&home], 0.05, None);
        let (_, shape) = read(first.last().unwrap());
        let Shape::Along { at: was, .. } = shape else {
            unreachable!()
        };
        assert!((now - was - DVec2::new(0.5, 1.0)).length() < 1e-9);
        assert!(lone.len() == 1 && first.len() == 1);
    }

    #[test]
    fn a_trades_drawing_leaves_the_other_trades_pipes_out() {
        use creabim_core::viewmodes::{DisplayMode, Trade};
        use creabim_core::{Document, Transaction, ViewKind};
        let mut doc = Document::from_model(creabim_core::sample::sample_house());
        let (view, level) = doc
            .model()
            .iter()
            .find_map(|e| match &e.kind {
                ElementKind::View(v) => match v.kind {
                    ViewKind::Plan { level, .. } => Some((e.id, level)),
                    _ => None,
                },
                _ => None,
            })
            .unwrap();
        let mut water = pipe(level, None);
        water.start = DVec3::new(1.0, 1.0, 0.3);
        water.end = DVec3::new(3.0, 1.0, 0.3);
        let mut heat = water.clone();
        heat.start.y = 2.0;
        heat.end.y = 2.0;
        heat.system = creabim_core::mep::systems()
            .iter()
            .find(|s| s.kind == creabim_core::mep::SystemKind::HeatingSupply)
            .unwrap()
            .code
            .to_string();
        assert!(Trade::Plumbing.shows(water.kind()) && Trade::Heating.shows(heat.kind()));
        let (water, heat) = (
            Element::new("Water", ElementKind::Pipe(water)),
            Element::new("Heating", ElementKind::Pipe(heat)),
        );
        let (w, h) = (water.id, heat.id);
        doc.commit(Transaction::new("pipes").insert(water).insert(heat))
            .unwrap();
        let shown = |doc: &Document, id| {
            crate::section::view_drawing(doc.model(), view)
                .unwrap()
                .items
                .iter()
                .any(|i| i.id() == id)
        };
        for (trade, water_on, heat_on) in [
            (None, true, true),
            (Some(Trade::Plumbing), true, false),
            (Some(Trade::Heating), false, true),
        ] {
            doc.edit(view, "mode", |e| {
                if let ElementKind::View(v) = &mut e.kind {
                    DisplayMode::Services.apply(v);
                    v.trade = trade;
                }
            })
            .unwrap();
            assert_eq!(shown(&doc, w), water_on, "{trade:?}");
            assert_eq!(shown(&doc, h), heat_on, "{trade:?}");
        }
    }

    /// A services drawing is a scheme (a line a pipe, a valve's symbol
    /// the same size on paper at every scale) or shows the pipes and
    /// valves as they lie in space.
    #[test]
    fn a_services_drawing_is_a_scheme_or_in_space() {
        use creabim_core::viewmodes::DisplayMode;
        use creabim_core::{Document, Transaction, ViewKind};
        let mut doc = Document::from_model(creabim_core::sample::sample_house());
        let (view, level) = doc
            .model()
            .iter()
            .find_map(|e| match &e.kind {
                ElementKind::View(v) => match v.kind {
                    ViewKind::Plan { level, .. } => Some((e.id, level)),
                    _ => None,
                },
                _ => None,
            })
            .unwrap();
        let mut run = pipe(level, None);
        run.start = DVec3::new(1.0, 1.0, 0.3);
        run.end = DVec3::new(3.0, 1.0, 0.3);
        let run = Element::new("Pipe", ElementKind::Pipe(run));
        let valve = Element::new(
            "Valve",
            ElementKind::Valve(creabim_core::mep::Valve {
                pipe: run.id,
                t: 0.5,
                kind: "uzaver".into(),
                area_m2: None,
                coef: None,
                hydrant: None,
                flow_lmin: None,
                flow_m3h: None,
                power_kw: None,
                gas_cat: None,
                product: None,
                preset: None,
                mark: None,
                under_ceiling: false,
                flow_back: false,
                head_m: None,
            }),
        );
        let (run_id, valve_id) = (run.id, valve.id);
        doc.commit(Transaction::new("pipes").insert(run).insert(valve))
            .unwrap();
        let set = |doc: &mut Document, spatial: bool, scale: f64| {
            doc.edit(view, "mode", |e| {
                if let ElementKind::View(v) = &mut e.kind {
                    DisplayMode::Services.apply(v);
                    v.spatial = spatial;
                    v.scale = scale;
                }
            })
            .unwrap();
        };
        let of = |m: &Model, id| -> Vec<PlanItem> {
            crate::section::view_drawing(m, view)
                .unwrap()
                .items
                .into_iter()
                .filter(|i| i.id() == id)
                .collect()
        };
        let width = |items: &[PlanItem]| {
            let xs: Vec<f64> = items.iter().flat_map(|i| i.extent()).map(|p| p.x).collect();
            xs.iter().cloned().fold(f64::MIN, f64::max)
                - xs.iter().cloned().fold(f64::MAX, f64::min)
        };
        // a scheme: the pipe one line; the valve's symbol twice as large
        // in the model at 1:100 as at 1:50
        set(&mut doc, false, 50.0);
        assert_eq!(lines(&of(doc.model(), run_id)).len(), 1);
        let at_50 = width(&of(doc.model(), valve_id));
        set(&mut doc, false, 100.0);
        let at_100 = width(&of(doc.model(), valve_id));
        assert!((at_100 / at_50 - 2.0).abs() < 0.05, "{at_50} {at_100}");
        // in space: the pipe's two sides, the valve's body on it
        set(&mut doc, true, 50.0);
        assert!(of(doc.model(), run_id).len() > 2);
        let body = of(doc.model(), valve_id);
        assert!(body.iter().any(|i| matches!(i, PlanItem::Polygon { .. })));
        assert!(width(&body) < 0.2);
    }

    #[test]
    fn a_services_drawing_shows_a_pipe_as_a_line_of_its_system() {
        use creabim_core::viewmodes::DisplayMode;
        use creabim_core::{Document, Transaction, ViewKind};
        let mut doc = Document::from_model(creabim_core::sample::sample_house());
        let (view, level) = doc
            .model()
            .iter()
            .find_map(|e| match &e.kind {
                ElementKind::View(v) => match v.kind {
                    ViewKind::Plan { level, .. } => Some((e.id, level)),
                    _ => None,
                },
                _ => None,
            })
            .unwrap();
        let mut run = pipe(level, None);
        run.start = DVec3::new(1.0, 1.0, 0.3);
        run.end = DVec3::new(3.0, 1.0, 0.3);
        let mut riser = pipe(level, None);
        riser.start = DVec3::new(4.0, 2.0, 0.0);
        riser.end = DVec3::new(4.0, 2.0, 4.0);
        let (run, riser) = (
            Element::new("Pipe", ElementKind::Pipe(run)),
            Element::new("Riser", ElementKind::Pipe(riser)),
        );
        let (run_id, riser_id) = (run.id, riser.id);
        doc.commit(Transaction::new("pipes").insert(run).insert(riser))
            .unwrap();
        let of = |m: &Model, id| -> Vec<PlanItem> {
            crate::section::view_drawing(m, view)
                .unwrap()
                .items
                .into_iter()
                .filter(|i| i.id() == id)
                .collect()
        };
        // the architect's drawing leaves the trades' pipes out
        assert!(of(doc.model(), run_id).is_empty());
        doc.edit(view, "mode", |e| {
            if let ElementKind::View(v) = &mut e.kind {
                DisplayMode::Services.apply(v);
            }
        })
        .unwrap();
        let m = doc.model();
        let items = of(m, run_id);
        assert_eq!(
            lines(&items),
            vec![(DVec2::new(1.0, 1.0), DVec2::new(3.0, 1.0))]
        );
        // the line and its label
        assert_eq!(items.len(), 2);
        assert!(matches!(items[1], PlanItem::Annotation { .. }));
        // a riser is its small circle, with its stack's mark and its size
        // beside it, and over them its arrow up out through the roof (a
        // line and its head's two strokes)
        assert!(matches!(
            of(m, riser_id)[..],
            [
                PlanItem::Polygon { .. },
                PlanItem::Tag { .. },
                PlanItem::Annotation { .. },
                PlanItem::Line { .. },
                PlanItem::Line { .. },
                PlanItem::Line { .. }
            ]
        ));
        // drawn in cold water's blue, dash and dot
        let ElementKind::View(v) = &m.get(view).unwrap().kind else {
            unreachable!()
        };
        let looks = crate::looks::Looks::for_view(m, view, v);
        let (stroke, rgb, dashes) = looks.stroke(run_id, Pen::Projection);
        assert_eq!(stroke.width, crate::looks::PIPE_LINE);
        let ElementKind::Pipe(p) = &m.get(run_id).unwrap().kind else {
            unreachable!()
        };
        let (rgb, want) = (rgb.unwrap(), color(p));
        assert!((0..3).all(|i| (rgb[i] - want[i]).abs() < 1e-5), "{rgb:?}");
        assert_eq!(dashes, Some(vec![5.0, 1.2, 0.0, 1.2]));
    }

    fn lines(items: &[PlanItem]) -> Vec<(DVec2, DVec2)> {
        items
            .iter()
            .filter_map(|i| match i {
                PlanItem::Line { a, b, .. } => Some((*a, *b)),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn rigid_pipes_mitre_at_a_corner() {
        let (m, e) = corner("PPR");
        let ElementKind::Pipe(p) = &e.kind else {
            unreachable!()
        };
        let js = joints(&m, p);
        assert_eq!(js[0], Joint::Free);
        assert!(matches!(js[1], Joint::Elbow { .. }));
        // closed at its free start only; at the corner the outer side
        // runs on by half the width and the inner stops as short
        let l = lines(&pipe_plan(&m, &e, p, 1.2));
        // the elbow's socket on the fitted end, three lines, first
        assert_eq!(l.len(), 6);
        let ends: Vec<DVec2> = l.iter().skip(3).take(2).map(|(_, b)| *b).collect();
        assert!(
            (ends[0] - DVec2::new(2.01, -0.01)).length() < 1e-9,
            "{ends:?}"
        );
        assert!(
            (ends[1] - DVec2::new(1.99, 0.01)).length() < 1e-9,
            "{ends:?}"
        );
        // in 3D one of the two has the elbow's ball
        let other = m
            .iter()
            .find_map(|x| match &x.kind {
                ElementKind::Pipe(q) if x.id != e.id => Some(q.clone()),
                _ => None,
            })
            .unwrap();
        let balls = [p, &other]
            .iter()
            .filter(|q| pipe_mesh(&m, q).positions.len() > 200)
            .count();
        assert_eq!(balls, 1);
    }

    #[test]
    fn a_pipe_from_a_coil_turns_in_an_arc() {
        // multilayer pipe, 20 mm outside: bent at 5 d = 100 mm
        let (m, e) = corner("HERZ");
        let ElementKind::Pipe(p) = &e.kind else {
            unreachable!()
        };
        let js = joints(&m, p);
        let Joint::Bend { at, arc, .. } = &js[1] else {
            panic!("{js:?}")
        };
        assert!((*at - DVec3::new(1.9, 0.0, 0.3)).length() < 1e-9);
        assert!((*arc.last().unwrap() - DVec3::new(2.0, 0.1, 0.3)).length() < 1e-9);
        // every point of the arc is 100 mm from its centre
        let c = DVec3::new(1.9, 0.1, 0.3);
        assert!(arc.iter().all(|q| (q.distance(c) - 0.1).abs() < 1e-9));
        // the straight part stops where the arc begins, and is not closed there
        let l = lines(&pipe_plan(&m, &e, p, 1.2));
        assert!((l[0].1.x - 1.9).abs() < 1e-9 && (l[1].1.x - 1.9).abs() < 1e-9);
        // too short an arm for the arc: a fitting, as rigid pipe
        let (mut m, e) = corner("HERZ");
        let other = m
            .iter()
            .find(|x| x.id != e.id && matches!(x.kind, ElementKind::Pipe(_)))
            .unwrap()
            .clone();
        let mut short = other.clone();
        if let ElementKind::Pipe(q) = &mut short.kind {
            q.end = DVec3::new(2.0, 0.15, 0.3);
        }
        Transaction::new("short")
            .replace(other, short)
            .apply(&mut m)
            .unwrap();
        assert!(matches!(joints(&m, p)[1], Joint::Elbow { .. }));
    }

    #[test]
    fn a_tee_leaves_the_ends_open() {
        let (mut m, e) = corner("PPR");
        let ElementKind::Pipe(p) = &e.kind else {
            unreachable!()
        };
        let mut on = p.clone();
        on.start = p.end;
        on.end = DVec3::new(4.0, 0.0, 0.3);
        Transaction::new("on")
            .insert(Element::new("Pipe", ElementKind::Pipe(on)))
            .apply(&mut m)
            .unwrap();
        assert!(matches!(joints(&m, p)[1], Joint::Node { .. }));
        // the tee's socket, two sides and the cap of the free start
        assert_eq!(lines(&pipe_plan(&m, &e, p, 1.2)).len(), 6);
    }

    #[test]
    fn a_pipe_is_cut_or_seen_in_plan() {
        let (m, e) = model_with(|l| pipe(l, None));
        let ElementKind::Pipe(p) = &e.kind else {
            unreachable!()
        };
        let pen = |cut| match pipe_plan(&m, &e, p, cut)[1] {
            PlanItem::Line { pen, .. } => pen,
            _ => unreachable!(),
        };
        assert_eq!(pen(0.3), Pen::Fine);
        assert_eq!(pen(1.2), Pen::Fine);
        assert_eq!(pen(0.1), Pen::Hidden);
        assert!(matches!(
            pipe_plan(&m, &e, p, 1.2)[0],
            PlanItem::Shade { .. }
        ));
    }
}
