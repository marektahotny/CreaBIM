//! A roof window drawn: its frame and glass in the roof's plane, the
//! inner lining (ostenie) round the cut in the build-up, lower plumb and
//! upper level as the makers' installation sheets show it, and its
//! outline in plans.

use crate::plan::{Pen, PlanItem};
use crate::TriMesh;
use creabim_core::roofwindow::{self, Place, RoofWindow};
use creabim_core::{Element, Model};
use glam::DVec3;

/// The inner lining's board: plasterboard 12,5 mm, as the roof's inner
/// face is lined.
pub const LINING: f64 = 0.0125;

/// The frame's colour by its finish.
pub fn frame_color(w: &RoofWindow) -> [f32; 3] {
    match w.series().map(|s| s.finish) {
        Some(roofwindow::Finish::WoodClear) => [0.80, 0.64, 0.42],
        Some(roofwindow::Finish::WoodWhite)
        | Some(roofwindow::Finish::WoodPu)
        | Some(roofwindow::Finish::Pvc) => [0.94, 0.94, 0.92],
        // a sun tunnel's black polyurethane frame (the maker's EPD)
        Some(roofwindow::Finish::Pur) => [0.16, 0.16, 0.17],
        Some(roofwindow::Finish::Unstated) | None => [0.80, 0.80, 0.80],
    }
}

/// A closed six-sided solid from its four bottom and four top corners
/// (each four going round the same way).
pub fn hexahedron(c: [DVec3; 8]) -> TriMesh {
    let mut m = TriMesh::default();
    let centre = c.iter().copied().sum::<DVec3>() / 8.0;
    let faces: [[usize; 4]; 6] = [
        [0, 1, 2, 3],
        [4, 5, 6, 7],
        [0, 1, 5, 4],
        [1, 2, 6, 5],
        [2, 3, 7, 6],
        [3, 0, 4, 7],
    ];
    for f in faces {
        let q = [c[f[0]], c[f[1]], c[f[2]], c[f[3]]];
        let mut n = (q[1] - q[0]).cross(q[2] - q[0]);
        if n.length_squared() < 1e-18 {
            n = (q[2] - q[0]).cross(q[3] - q[0]);
        }
        let mid = q.iter().copied().sum::<DVec3>() / 4.0;
        if n.dot(mid - centre) < 0.0 {
            n = -n;
        }
        m.add_quad(q, n);
    }
    m
}

/// A box lying in the window's plane: `s` up the slope (plan), `t`
/// across, `lift` square to the plane.
fn slab(p: &Place, s: [f64; 2], t: [f64; 2], lift: [f64; 2]) -> TriMesh {
    let q = |s: f64, t: f64, l: f64| p.on_plane(s, t, l);
    hexahedron([
        q(s[0], t[0], lift[0]),
        q(s[1], t[0], lift[0]),
        q(s[1], t[1], lift[0]),
        q(s[0], t[1], lift[0]),
        q(s[0], t[0], lift[1]),
        q(s[1], t[0], lift[1]),
        q(s[1], t[1], lift[1]),
        q(s[0], t[1], lift[1]),
    ])
}

/// A plate standing upright along the slope: the outline `sz` (up the
/// slope in plan, height) from `t0` to `t1` across.
fn plate(p: &Place, sz: [(f64, f64); 4], t0: f64, t1: f64) -> TriMesh {
    let q = |(s, z): (f64, f64), t: f64| p.point(s, t).extend(z);
    hexahedron([
        q(sz[0], t0),
        q(sz[1], t0),
        q(sz[2], t0),
        q(sz[3], t0),
        q(sz[0], t1),
        q(sz[1], t1),
        q(sz[2], t1),
        q(sz[3], t1),
    ])
}

/// The window's meshes: its frame and sash, its glass, and its inner
/// lining; none where it is not on a sloped face.
pub struct Meshes {
    pub frame: TriMesh,
    pub glass: TriMesh,
    pub lining: TriMesh,
    /// A rooflight's kerb (and wedge adapter) under its frame.
    pub kerb: TriMesh,
    /// A sun tunnel's tube down to the ceiling, and its ring there.
    pub tube: TriMesh,
}

/// A sun tunnel's tube's colour: its reflective inside, silvery.
pub const TUBE_COLOR: [f32; 3] = [0.78, 0.79, 0.81];

/// A rooflight's kerb's colour.
pub const KERB_COLOR: [f32; 3] = [0.62, 0.63, 0.64];

pub fn meshes(model: &Model, w: &RoofWindow) -> Option<Meshes> {
    let p = roofwindow::place(model, w)?;
    if w.is_tunnel() {
        return tunnel_meshes(model, w, &p);
    }
    if w.on_kerb() {
        return kerb_meshes(w, &p);
    }
    let cos = 1.0 / (1.0 + p.grad * p.grad).sqrt();
    // the frame from the window's plane up to its top, square to the slope
    let mid = p.point(0.0, 0.0);
    let depth = ((p.frame_top(mid) - p.plane(mid)) * cos).max(0.03);
    let b = w.band();
    let bs = b * cos;
    let half = w.width / 2.0;
    let (s0, s1) = (p.s0, p.s1);
    let mut frame = TriMesh::default();
    frame.append(&slab(&p, [s0, s0 + bs], [-half, half], [0.0, depth]));
    frame.append(&slab(&p, [s1 - bs, s1], [-half, half], [0.0, depth]));
    frame.append(&slab(
        &p,
        [s0 + bs, s1 - bs],
        [-half, -half + b],
        [0.0, depth],
    ));
    frame.append(&slab(
        &p,
        [s0 + bs, s1 - bs],
        [half - b, half],
        [0.0, depth],
    ));
    // the glass near the frame's top
    let g = (depth - 0.035).max(0.0);
    let glass = slab(
        &p,
        [s0 + bs, s1 - bs],
        [-half + b, half - b],
        [g, g + 0.024_f64.min(depth)],
    );
    let mut lining = TriMesh::default();
    if !w.no_lining {
        let lo = p.point(s0, 0.0);
        let hi = p.point(s1, 0.0);
        let (z_lo_under, z_lo_plane) = (p.under(lo), p.plane(lo));
        let zh = p.plane(hi);
        let run = (zh - p.under(hi)) / p.grad;
        let s_end = s1 + run;
        if z_lo_plane - z_lo_under > LINING {
            // the lower lining, plumb
            lining.append(&plate(
                &p,
                [
                    (s0, z_lo_under),
                    (s0 + LINING, z_lo_under + LINING * p.grad),
                    (s0 + LINING, z_lo_plane + LINING * p.grad),
                    (s0, z_lo_plane),
                ],
                -half,
                half,
            ));
        }
        if run > LINING {
            // the upper lining, level
            lining.append(&plate(
                &p,
                [
                    (s1, zh - LINING),
                    (s_end - LINING / p.grad, zh - LINING),
                    (s_end, zh),
                    (s1, zh),
                ],
                -half,
                half,
            ));
        }
        // the side linings, between the two, under the window's plane
        let side = [(s0, z_lo_under), (s_end, zh), (s1, zh), (s0, z_lo_plane)];
        if z_lo_plane - z_lo_under > LINING {
            lining.append(&plate(&p, side, -half, -half + LINING));
            lining.append(&plate(&p, side, half - LINING, half));
        }
    }
    Some(Meshes {
        frame,
        glass,
        lining,
        kerb: TriMesh::default(),
        tube: TriMesh::default(),
    })
}

/// A ring lying on the roof's plane between the rectangles `outer` and
/// `inner` (each half-length up the slope in plan, half-width across),
/// its underside and top `lift`ed square to the plane by the functions
/// of `s` given (a wedge's top rises along the slope).
fn ring(
    p: &Place,
    outer: (f64, f64),
    inner: (f64, f64),
    bottom: &dyn Fn(f64) -> f64,
    top: &dyn Fn(f64) -> f64,
) -> TriMesh {
    let block = |s: [f64; 2], t: [f64; 2]| {
        let q = |s: f64, t: f64, l: &dyn Fn(f64) -> f64| p.on_plane(s, t, l(s));
        hexahedron([
            q(s[0], t[0], bottom),
            q(s[1], t[0], bottom),
            q(s[1], t[1], bottom),
            q(s[0], t[1], bottom),
            q(s[0], t[0], top),
            q(s[1], t[0], top),
            q(s[1], t[1], top),
            q(s[0], t[1], top),
        ])
    };
    let (so, to) = outer;
    let (si, ti) = inner;
    let mut m = TriMesh::default();
    m.append(&block([-so, -si], [-to, to]));
    m.append(&block([si, so], [-to, to]));
    m.append(&block([-si, si], [-to, -ti]));
    m.append(&block([-si, si], [ti, to]));
    m
}

/// A rooflight (George 2026-12-16 "strešné svetlíky … aj do plochej
/// strechy"), as the maker's detailed sizes draw it: its kerb on the
/// roof's top (the kerb's inside round the building opening, its outside
/// under the frame), the wedge adapter on a roof too flat for its
/// glazing, the frame and flat glazing or a dome over it, and the
/// opening lined plumb all round up into the kerb.
fn kerb_meshes(w: &RoofWindow, p: &Place) -> Option<Meshes> {
    let s = w.series()?;
    let z = w.size()?;
    let cos = 1.0 / (1.0 + p.grad * p.grad).sqrt();
    let mm = |v: f64| v / 1000.0;
    // half-sizes: up the slope in plan, across
    let half = |a: f64, b: f64| (mm(b) / 2.0 * cos, mm(a) / 2.0);
    let frame_out = (w.length / 2.0 * cos, w.width / 2.0);
    let [ka, kb] = z.kerb_in.unwrap_or([z.w - 200.0, z.h - 200.0]);
    let kerb_in = half(ka, kb);
    let [ga, gb] = z.glass.unwrap_or([z.w - 340.0, z.h - 340.0]);
    let glass_in = half(ga, gb);
    // the kerb on the roof's top, then the wedge rising along the slope
    let k = p.kerb;
    let wedge = |s: f64| match p.wedge {
        Some((lo, hi)) => lo + (hi - lo) * (s - p.s0) / (p.s1 - p.s0),
        None => 0.0,
    };
    let mut kerb = ring(p, frame_out, kerb_in, &|_| 0.0, &|_| k);
    if p.wedge.is_some() {
        kerb.append(&ring(p, frame_out, kerb_in, &|_| k, &|s| k + wedge(s)));
    }
    // the frame: flat glazing's whole height, a dome's frame as tall as
    // the flat one's (the same profile in the maker's sections)
    let frame_h = match s.kind {
        roofwindow::Kind::Dome => 0.191_f64.min(p.body),
        _ => p.body,
    };
    let base = |s: f64| k + wedge(s);
    let frame = ring(p, frame_out, glass_in, &base, &|s| base(s) + frame_h);
    let glass = if s.kind == roofwindow::Kind::Dome {
        // the dome from the frame's middle up to the window's height
        let rim = (
            (frame_out.0 + glass_in.0) / 2.0,
            (frame_out.1 + glass_in.1) / 2.0,
        );
        let rise = (p.body - frame_h).max(0.02);
        // polycarbonate 3 mm up to size 06, 4 mm from 07 (the maker)
        let small = ["01K", "02K", "03K", "04K", "05K", "06K"].contains(&z.code.as_str());
        let t = if small { 0.003 } else { 0.004 };
        dome(p, rim, frame_h, rise, t)
    } else {
        // the glazing near the frame's top
        let q = |s: f64, t: f64, l: f64| p.on_plane(s, t, base(s) + frame_h + l);
        let (gs, gt) = glass_in;
        hexahedron([
            q(-gs, -gt, -0.035),
            q(gs, -gt, -0.035),
            q(gs, gt, -0.035),
            q(-gs, gt, -0.035),
            q(-gs, -gt, -0.011),
            q(gs, -gt, -0.011),
            q(gs, gt, -0.011),
            q(-gs, gt, -0.011),
        ])
    };
    let mut lining = TriMesh::default();
    if !w.no_lining {
        // the building opening lined plumb, from the roof's underside up
        // into the kerb
        let (a, b) = w.nominal();
        let (os, ot) = (b / 2.0 * cos, a / 2.0);
        let z_at = |s: f64| (p.under(p.point(s, 0.0)), p.top(p.point(s, 0.0)) + k);
        let wall = |s0: f64, s1: f64, t0: f64, t1: f64| {
            let (u0, h0) = z_at(s0);
            let (u1, h1) = z_at(s1);
            plate(p, [(s0, u0), (s1, u1), (s1, h1), (s0, h0)], t0, t1)
        };
        lining.append(&wall(-os, os, -ot, -ot + LINING));
        lining.append(&wall(-os, os, ot - LINING, ot));
        lining.append(&wall(-os, -os + LINING, -ot + LINING, ot - LINING));
        lining.append(&wall(os - LINING, os, -ot + LINING, ot - LINING));
    }
    Some(Meshes {
        frame,
        glass,
        lining,
        kerb,
        tube: TriMesh::default(),
    })
}

/// A closed round disc (a short cylinder) from `a` to `b`, radius `r`.
pub fn disc(a: DVec3, b: DVec3, r: f64) -> TriMesh {
    // facets under 8° apart, so a view draws only the outline
    const N: usize = 64;
    let d = (b - a).normalize_or(DVec3::Z);
    let u = d.any_orthonormal_vector();
    let v = d.cross(u);
    let at = |k: usize| {
        let t = k as f64 / N as f64 * std::f64::consts::TAU;
        u * t.cos() + v * t.sin()
    };
    let mut m = TriMesh::default();
    for k in 0..N {
        let (o0, o1) = (at(k), at(k + 1));
        // the side
        m.add_quad(
            [a + o0 * r, a + o1 * r, b + o1 * r, b + o0 * r],
            (o0 + o1).normalize(),
        );
        // the two caps, a triangle each
        m.add_polygon(&[a, a + o1 * r, a + o0 * r], &[[0, 1, 2]], -d);
        m.add_polygon(&[b, b + o0 * r, b + o1 * r], &[[0, 1, 2]], d);
    }
    m
}

/// How thick a sun tunnel's tube's wall is drawn: the maker gives none.
const TUBE_WALL: f64 = 0.003;

/// A closed hollow cylinder from `a` to `b`, outer radius `r`, its wall
/// `t` thick.
pub fn hollow(a: DVec3, b: DVec3, r: f64, t: f64) -> TriMesh {
    // facets under 8° apart, so a view draws only the outline
    const N: usize = 64;
    let d = (b - a).normalize_or(DVec3::Z);
    let u = d.any_orthonormal_vector();
    let v = d.cross(u);
    let at = |k: usize| {
        let x = k as f64 / N as f64 * std::f64::consts::TAU;
        u * x.cos() + v * x.sin()
    };
    let ri = (r - t).max(0.0);
    let mut m = TriMesh::default();
    for k in 0..N {
        let (o0, o1) = (at(k), at(k + 1));
        let n = (o0 + o1).normalize();
        m.add_quad([a + o0 * r, a + o1 * r, b + o1 * r, b + o0 * r], n);
        m.add_quad([a + o1 * ri, a + o0 * ri, b + o0 * ri, b + o1 * ri], -n);
        m.add_quad([a + o0 * ri, a + o1 * ri, a + o1 * r, a + o0 * r], -d);
        m.add_quad([b + o0 * r, b + o1 * r, b + o1 * ri, b + o0 * ri], d);
    }
    m
}

/// How thick a sun tunnel's frame and glass module are drawn: the maker
/// gives no height over the roofing, so it lies thin on it.
const TUNNEL_SKIN: f64 = 0.01;

/// A sun tunnel (George 2026-12-17, the maker's sections and sheets): its
/// square frame on the roofing round the opening, its round glass module
/// in it, its tube square to the roof through the build-up and plumb down
/// to the ceiling, and its ring in the ceiling's hole.
fn tunnel_meshes(model: &Model, w: &RoofWindow, p: &Place) -> Option<Meshes> {
    let z = w.size()?;
    let cos = 1.0 / (1.0 + p.grad * p.grad).sqrt();
    let frame_out = (w.length / 2.0 * cos, w.width / 2.0);
    let r = z.tube.unwrap_or(350.0) / 2000.0;
    // the frame's inside: the round module's square
    let frame_in = (r * cos, r);
    let frame = ring(p, frame_out, frame_in, &|_| 0.0, &|_| TUNNEL_SKIN);
    // the glass module: a disc square to the slope
    let n = p.normal();
    let c0 = w.at.extend(p.top(w.at));
    let glass = disc(c0, c0 + n * TUNNEL_SKIN, r);
    let mut tube = TriMesh::default();
    if let Some(t) = roofwindow::tube(model, w) {
        let end = t.end.unwrap_or(t.elbow);
        let mut path = vec![t.top];
        if (t.top - t.elbow).truncate().length() > 1e-4 {
            path.push(t.elbow);
        }
        path.push(end);
        // its thin wall, closed, so a section cuts two strips of it; at
        // the elbow each part runs on past the bend's corner so they meet
        // with no notch
        let r = t.d / 2.0;
        let bend = |i: usize| -> f64 {
            if i == 0 || i + 1 >= path.len() {
                return 0.0;
            }
            let a = (path[i] - path[i - 1]).normalize_or_zero();
            let b = (path[i + 1] - path[i]).normalize_or_zero();
            r * (a.angle_between(b) / 2.0).tan()
        };
        for i in 0..path.len() - 1 {
            let dir = (path[i + 1] - path[i]).normalize_or_zero();
            let a = path[i] - dir * bend(i);
            let b = path[i + 1] + dir * bend(i + 1);
            tube.append(&hollow(a, b, r, TUBE_WALL));
        }
        if t.end.is_some() {
            // the ring and diffuser in the ceiling's hole, flush under it
            tube.append(&disc(end, end - DVec3::Z * TUNNEL_SKIN, t.hole / 2.0));
        }
    }
    Some(Meshes {
        frame,
        glass,
        lining: TriMesh::default(),
        kerb: TriMesh::default(),
        tube,
    })
}

/// A dome's shell over the rectangle `rim` (half-sizes up the slope in
/// plan and across) standing on the frame `base` over the kerb, rising
/// `rise` in its middle, `t` thick: a closed shell.
fn dome(p: &Place, rim: (f64, f64), base: f64, rise: f64, t: f64) -> TriMesh {
    const N: usize = 16;
    let k = p.kerb;
    let lift0 = |s: f64| {
        k + base
            + match p.wedge {
                Some((lo, hi)) => lo + (hi - lo) * (s - p.s0) / (p.s1 - p.s0),
                None => 0.0,
            }
    };
    let height = |u: f64, v: f64| rise * ((1.0 - u * u).max(0.0) * (1.0 - v * v).max(0.0)).sqrt();
    let at = |i: usize, j: usize, inner: bool| {
        let u = -1.0 + 2.0 * i as f64 / N as f64;
        let v = -1.0 + 2.0 * j as f64 / N as f64;
        let s = u * rim.0;
        let h = height(u, v);
        let l = if inner { (h - t).max(0.0) - t } else { h };
        p.on_plane(s, v * rim.1, lift0(s) + l)
    };
    let centre = p.on_plane(0.0, 0.0, lift0(0.0) - rise);
    let mut m = TriMesh::default();
    let mut quad = |q: [DVec3; 4], out: bool| {
        let mut n = (q[2] - q[0]).cross(q[3] - q[1]);
        let mid = q.iter().copied().sum::<DVec3>() / 4.0;
        if (n.dot(mid - centre) > 0.0) != out {
            n = -n;
        }
        m.add_quad(q, n);
    };
    for i in 0..N {
        for j in 0..N {
            for inner in [false, true] {
                quad(
                    [
                        at(i, j, inner),
                        at(i + 1, j, inner),
                        at(i + 1, j + 1, inner),
                        at(i, j + 1, inner),
                    ],
                    !inner,
                );
            }
        }
    }
    // the rim: the outer and inner edges joined all round
    for i in 0..N {
        for (a, b) in [
            ((i, 0), (i + 1, 0)),
            ((i, N), (i + 1, N)),
            ((0, i), (0, i + 1)),
            ((N, i), (N, i + 1)),
        ] {
            quad(
                [
                    at(a.0, a.1, false),
                    at(b.0, b.1, false),
                    at(b.0, b.1, true),
                    at(a.0, a.1, true),
                ],
                true,
            );
        }
    }
    m
}

/// Every roof window's cut in the mesh of `roof`.
pub fn cut_roof(model: &Model, roof: &Element, mesh: TriMesh) -> TriMesh {
    let cuts = roofwindow::roof_cuts(model, roof.id);
    if cuts.is_empty() {
        return mesh;
    }
    cuts.iter().fold(mesh, |m, (outline, z0, z1)| {
        let mut o = outline.clone();
        if creabim_core::polygon::signed_area2(&o) < 0.0 {
            o.reverse();
        }
        let tool = crate::scene::slab_mesh(&o, *z1, z1 - z0);
        crate::scene::boolean_mesh(&m, &tool, creabim_core::BoolOp::Difference)
    })
}

/// A roof window in a plan cut `z` high: its frame's outline and its
/// glass, a thin dash and two dots where it is over the cut (an attic's
/// plan), seen where it is under it (the roof plan).
pub fn plan_items(model: &Model, e: &Element, w: &RoofWindow, z: f64) -> Vec<PlanItem> {
    let Some(p) = roofwindow::place(model, w) else {
        return vec![];
    };
    let low = p.plane(p.point(p.s0, 0.0));
    let pen = if low > z + 1e-6 {
        Pen::Overhead
    } else {
        Pen::Projection
    };
    let outline = roofwindow::outline(&p, w);
    let cos = 1.0 / (1.0 + p.grad * p.grad).sqrt();
    if w.is_tunnel() {
        return tunnel_plan(model, e, w, &p, z, pen);
    }
    let glass = match w.size().and_then(|z| z.glass).filter(|_| w.on_kerb()) {
        // a rooflight: its glazing's size from the maker's sections
        Some([a, b]) => {
            let (s, t) = (b / 2000.0 * cos, a / 2000.0);
            vec![
                p.point(-s, -t),
                p.point(-s, t),
                p.point(s, t),
                p.point(s, -t),
            ]
        }
        None => {
            let b = w.band();
            let bs = b * cos;
            let half = w.width / 2.0 - b;
            vec![
                p.point(p.s0 + bs, -half),
                p.point(p.s0 + bs, half),
                p.point(p.s1 - bs, half),
                p.point(p.s1 - bs, -half),
            ]
        }
    };
    let mut out = vec![];
    for ring in [outline, glass] {
        for i in 0..ring.len() {
            out.push(PlanItem::Line {
                id: e.id,
                pen,
                a: ring[i],
                b: ring[(i + 1) % ring.len()],
            });
        }
    }
    out
}

/// A sun tunnel in plan: its frame's outline and its round module on
/// the roof, and its ring in the ceiling, each a thin dash and two dots
/// over the cut.
fn tunnel_plan(
    model: &Model,
    e: &Element,
    w: &RoofWindow,
    p: &Place,
    z: f64,
    pen: Pen,
) -> Vec<PlanItem> {
    let cos = 1.0 / (1.0 + p.grad * p.grad).sqrt();
    let r = w.size().and_then(|z| z.tube).unwrap_or(350.0) / 2000.0;
    let module: Vec<glam::DVec2> = (0..32)
        .map(|i| {
            let t = std::f64::consts::TAU * i as f64 / 32.0;
            p.point(t.sin() * r * cos, t.cos() * r)
        })
        .collect();
    let mut rings: Vec<(Vec<glam::DVec2>, Pen)> =
        vec![(roofwindow::outline(p, w), pen), (module, pen)];
    if let Some((end, t)) = roofwindow::tube(model, w).and_then(|t| Some((t.end?, t))) {
        let ring_pen = if end.z > z + 1e-6 {
            Pen::Overhead
        } else {
            Pen::Projection
        };
        rings.push((roofwindow::circle(end.truncate(), t.hole), ring_pen));
    }
    let mut out = vec![];
    for (ring, pen) in rings {
        for i in 0..ring.len() {
            out.push(PlanItem::Line {
                id: e.id,
                pen,
                a: ring[i],
                b: ring[(i + 1) % ring.len()],
            });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hexahedron_is_closed_and_outward() {
        let c = [
            DVec3::new(0.0, 0.0, 0.0),
            DVec3::new(1.0, 0.0, 0.0),
            DVec3::new(1.0, 1.0, 0.0),
            DVec3::new(0.0, 1.0, 0.0),
            DVec3::new(0.0, 0.0, 1.0),
            DVec3::new(1.0, 0.0, 1.0),
            DVec3::new(1.0, 1.0, 1.0),
            DVec3::new(0.0, 1.0, 1.0),
        ];
        let m = hexahedron(c);
        assert!(m.is_closed());
        assert!((m.volume() - 1.0).abs() < 1e-6);
    }

    fn flat_roof() -> (Model, creabim_core::ElementId) {
        use creabim_core::{ElementKind, Level, Roof, RoofShape, Transaction};
        let mut m = Model::new();
        let level = Element::new(
            "Strecha",
            ElementKind::Level(Level {
                elevation: 3.0,
                height: 3.0,
            }),
        );
        let lid = level.id;
        let mut r = Roof::new(
            lid,
            creabim_core::polygon::rectangle(glam::DVec2::ZERO, glam::DVec2::new(10.0, 8.0)),
            RoofShape::Flat,
        );
        r.overhang = 0.0;
        r.thickness = 0.4;
        let roof = Element::new("Strecha", ElementKind::Roof(r));
        let rid = roof.id;
        Transaction::new("t")
            .insert(level)
            .insert(roof)
            .apply(&mut m)
            .unwrap();
        (m, rid)
    }

    #[test]
    fn a_rooflight_has_a_kerb_a_frame_and_closed_glazing_or_dome() {
        let (m, rid) = flat_roof();
        for (series, size) in [("flat-fixed-b", "06K"), ("dome-electric-b", "08K")] {
            let w = RoofWindow::new(&m, rid, glam::DVec2::new(5.0, 4.0), series, size).unwrap();
            let ms = meshes(&m, &w).unwrap();
            assert!(!ms.kerb.indices.is_empty());
            assert!(ms.glass.is_closed(), "{series}");
            assert!(ms.frame.is_closed(), "{series}");
            // the dome's top at the window's height over the kerb
            let top = ms
                .glass
                .positions
                .iter()
                .map(|p| p[2] as f64)
                .fold(f64::MIN, f64::max);
            let p = roofwindow::place(&m, &w).unwrap();
            let roof_top = p.top(w.at);
            let want = roof_top + p.kerb + p.wedge.map_or(0.0, |(a, b)| a.max(b)) + p.body;
            if series.starts_with("dome") {
                assert!((top - want).abs() < 0.005, "{top} {want}");
            } else {
                assert!(top < want + 1e-6);
            }
            // its plan: the frame and the glazing
            let e = m.get(rid).unwrap();
            assert_eq!(plan_items(&m, e, &w, 1.0).len(), 8);
        }
    }

    #[test]
    fn a_sun_tunnel_has_its_frame_module_and_tube_to_the_ceiling() {
        use creabim_core::{ElementKind, Slab, Transaction};
        let (mut m, rid) = flat_roof();
        let lid = match &m.get(rid).unwrap().kind {
            ElementKind::Roof(r) => r.level,
            _ => unreachable!(),
        };
        let mut slab = Slab::new(
            lid,
            creabim_core::polygon::rectangle(glam::DVec2::ZERO, glam::DVec2::new(10.0, 8.0)),
            0.25,
        );
        slab.top_offset = -1.0;
        let w =
            RoofWindow::new(&m, rid, glam::DVec2::new(5.0, 4.0), "tunnel-flat-v", "0K14").unwrap();
        let we = Element::new("Svetlovod", ElementKind::RoofWindow(w.clone()));
        Transaction::new("t")
            .insert(Element::new("Strop", ElementKind::Slab(slab)))
            .insert(we)
            .apply(&mut m)
            .unwrap();
        let ms = meshes(&m, &w).unwrap();
        assert!(ms.glass.is_closed());
        assert!(!ms.frame.indices.is_empty());
        // the tube reaches down to the slab's underside
        let low = ms
            .tube
            .positions
            .iter()
            .map(|p| p[2] as f64)
            .fold(f64::MAX, f64::min);
        assert!(
            (low - (3.0 - 1.0 - 0.25 - TUNNEL_SKIN)).abs() < 1e-4,
            "{low}"
        );
        // its plan: the frame, the round module and the ceiling's ring
        let e = m.get(rid).unwrap();
        assert_eq!(plan_items(&m, e, &w, 1.0).len(), 4 + 32 + 32);
    }
}
