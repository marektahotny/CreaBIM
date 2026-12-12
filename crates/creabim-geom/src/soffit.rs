//! The soffit under a truss roof's overhang in 3D ([`creabim_core::soffit`]):
//! each layer an upright part at the eave (the fascia, closing the trusses'
//! ends) and a flat part under the trusses' bottom chords, wrapped round
//! the layers inside it.

use crate::mesh::TriMesh;
use creabim_core::soffit::{inset_line, Place, Soffit};
use creabim_core::Model;
use glam::{DVec2, DVec3};

/// The soffit's colour without a material.
pub const COLOUR: [f32; 3] = [0.86, 0.84, 0.80];

/// A solid between an outer and an inner line (point for point), its
/// underside and top at each point given (outer, inner): each stretch a
/// six-sided cell, the cells' shared sides left out, an open line's ends
/// closed.
fn band_solid(
    outer: &[DVec2],
    inner: &[DVec2],
    bottom: &[(f64, f64)],
    top: &[(f64, f64)],
    closed: bool,
) -> TriMesh {
    let mut m = TriMesh::default();
    let k = outer.len().min(inner.len());
    if k < 2 {
        return m;
    }
    let corner = |i: usize| {
        [
            outer[i].extend(bottom[i].0),
            inner[i].extend(bottom[i].1),
            outer[i].extend(top[i].0),
            inner[i].extend(top[i].1),
        ]
    };
    let face = |m: &mut TriMesh, q: [DVec3; 4], centre: DVec3| {
        let mid = q.iter().copied().sum::<DVec3>() / 4.0;
        let n = (q[2] - q[0]).cross(q[3] - q[1]);
        let n = if n.dot(mid - centre) < 0.0 { -n } else { n };
        if n.length_squared() > 1e-18 {
            m.add_quad(q, n);
        }
    };
    for i in 0..k - 1 {
        let (a, b) = (corner(i), corner(i + 1));
        let centre = (a.iter().chain(&b).copied().sum::<DVec3>()) / 8.0;
        // a: [outer bottom, inner bottom, outer top, inner top]
        face(&mut m, [a[0], b[0], b[1], a[1]], centre); // underside
        face(&mut m, [a[2], b[2], b[3], a[3]], centre); // top
        face(&mut m, [a[0], b[0], b[2], a[2]], centre); // outer side
        face(&mut m, [a[1], b[1], b[3], a[3]], centre); // inner side
        if !closed && i == 0 {
            face(&mut m, [a[0], a[1], a[3], a[2]], centre);
        }
        if !closed && i + 2 == k {
            face(&mut m, [b[0], b[1], b[3], b[2]], centre);
        }
    }
    m
}

/// One layer of the soffit, `from` to `to` out from the trusses: its
/// fascia from its own underside up to the roof's, and its flat part in
/// from the fascia to the wall: a load-bearing layer (`structure`, the
/// OSB board) through the wall's insulation to its core (George
/// 2026-12-10), the others to its outer face.
pub fn layer_mesh(
    model: &Model,
    s: &Soffit,
    p: &Place,
    from: f64,
    to: f64,
    structure: bool,
) -> TriMesh {
    let mut m = TriMesh::default();
    let Some(r) = s.roof_of(model) else {
        return m;
    };
    let base = r.base(model);
    let t = p.total;
    let line = |by: &dyn Fn(usize) -> f64| inset_line(&p.trace, &p.outward, p.closed, by);
    let fascia_out = line(&|_| t - to);
    let fascia_in = line(&|_| t - from);
    let flat_in = if structure {
        line(&|k| p.core_depth[k])
    } else {
        line(&|k| p.depth[k])
    };
    let low = p.bottom - to;
    let roof = |q: DVec2| (base + r.underside_at(q)).max(low + 1e-3);
    let fascia_top: Vec<(f64, f64)> = fascia_out
        .iter()
        .zip(&fascia_in)
        .map(|(a, b)| (roof(*a), roof(*b)))
        .collect();
    let fascia_low = vec![(low, low); fascia_out.len()];
    m.append(&band_solid(
        &fascia_out,
        &fascia_in,
        &fascia_low,
        &fascia_top,
        p.closed,
    ));
    let high = p.bottom - from;
    m.append(&band_solid(
        &fascia_in,
        &flat_in,
        &fascia_low,
        &vec![(high, high); fascia_in.len()],
        p.closed,
    ));
    m
}

/// The soffit as one solid of its whole thickness (no assembly).
pub fn mesh(model: &Model, s: &Soffit) -> TriMesh {
    match s.place(model) {
        Some(p) => layer_mesh(model, s, &p, 0.0, p.total, false),
        None => TriMesh::default(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_band_round_a_square_is_one_closed_solid() {
        let o = [
            DVec2::new(0.0, 0.0),
            DVec2::new(4.0, 0.0),
            DVec2::new(4.0, 4.0),
            DVec2::new(0.0, 4.0),
            DVec2::new(0.0, 0.0),
        ];
        let i = [
            DVec2::new(0.5, 0.5),
            DVec2::new(3.5, 0.5),
            DVec2::new(3.5, 3.5),
            DVec2::new(0.5, 3.5),
            DVec2::new(0.5, 0.5),
        ];
        let m = band_solid(&o, &i, &[(0.0, 0.0); 5], &[(0.1, 0.1); 5], true);
        assert!(m.is_closed());
        assert!(
            (m.volume() - (16.0 - 9.0) * 0.1).abs() < 1e-4,
            "{}",
            m.volume()
        );
        let open = band_solid(&o[..3], &i[..3], &[(0.0, 0.0); 3], &[(0.1, 0.1); 3], false);
        assert!(open.is_closed());
    }
}
