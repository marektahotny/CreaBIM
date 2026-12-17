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
        None => [0.80, 0.80, 0.80],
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
}

pub fn meshes(model: &Model, w: &RoofWindow) -> Option<Meshes> {
    let p = roofwindow::place(model, w)?;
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
    })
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
    let b = w.band();
    let bs = b * cos;
    let half = w.width / 2.0 - b;
    let glass = vec![
        p.point(p.s0 + bs, -half),
        p.point(p.s0 + bs, half),
        p.point(p.s1 - bs, half),
        p.point(p.s1 - bs, -half),
    ];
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
}
