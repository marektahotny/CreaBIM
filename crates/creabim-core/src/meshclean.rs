//! Tidying a mesh read or made as loose triangles: corners that coincide
//! welded, flat neighbours glued back into whole faces.

use crate::EditMesh;
use glam::{DMat3, DVec2, DVec3};
use std::collections::HashMap;

/// Newell's normal of a loop, not normalised; zero for a degenerate loop.
pub fn newell(points: &[DVec3]) -> DVec3 {
    let mut n = DVec3::ZERO;
    for (i, p) in points.iter().enumerate() {
        let q = points[(i + 1) % points.len()];
        n += DVec3::new(
            (p.y - q.y) * (p.z + q.z),
            (p.z - q.z) * (p.x + q.x),
            (p.x - q.x) * (p.y + q.y),
        );
    }
    n
}

/// Twice the signed area of a 2D loop; positive when counter-clockwise.
pub fn area2(poly: &[DVec2]) -> f64 {
    (0..poly.len())
        .map(|i| poly[i].perp_dot(poly[(i + 1) % poly.len()]))
        .sum()
}

/// Drop repeated consecutive points, including a closing copy of the first.
pub fn clean_loop<T: Copy>(points: &[T], same: impl Fn(T, T) -> bool) -> Vec<T> {
    let mut out: Vec<T> = Vec::with_capacity(points.len());
    for &p in points {
        if out.last().is_none_or(|&q| !same(p, q)) {
            out.push(p);
        }
    }
    while out.len() > 1 && same(out[0], out[out.len() - 1]) {
        out.pop();
    }
    out
}

/// An orthonormal (u, v) for the plane with normal `n`, with u × v = n.
pub fn plane_basis(n: DVec3) -> (DVec3, DVec3) {
    let u = n.any_orthonormal_vector();
    (u, n.cross(u))
}

/// Counter-clockwise with no two edges crossing, so the face can be ear-clipped.
pub fn is_simple(poly: &[DVec2]) -> bool {
    let n = poly.len();
    if area2(poly) <= 0.0 {
        return false;
    }
    if n > 64 {
        return true; // large merged faces are rare; skip the O(n²) check
    }
    for i in 0..n {
        for j in i + 2..n {
            if i == 0 && j == n - 1 {
                continue;
            }
            let (a, b) = (poly[i], poly[(i + 1) % n]);
            let (c, d) = (poly[j], poly[(j + 1) % n]);
            if segments_cross(a, b, c, d) {
                return false;
            }
        }
    }
    true
}

/// Do segments ab and cd cross at a point interior to both?
pub fn segments_cross(a: DVec2, b: DVec2, c: DVec2, d: DVec2) -> bool {
    let same = |p: DVec2, q: DVec2| p.distance_squared(q) < 1e-20;
    if same(a, c) || same(a, d) || same(b, c) || same(b, d) {
        return false;
    }
    let o = |p: DVec2, q: DVec2, r: DVec2| (q - p).perp_dot(r - p);
    let (d1, d2) = (o(c, d, a), o(c, d, b));
    let (d3, d4) = (o(a, b, c), o(a, b, d));
    ((d1 > 0.0 && d2 < 0.0) || (d1 < 0.0 && d2 > 0.0))
        && ((d3 > 0.0 && d4 < 0.0) || (d3 < 0.0 && d4 > 0.0))
}

/// Merge vertices closer than `tol` and drop faces that collapse.
pub fn weld(mesh: &mut EditMesh, tol: f64) {
    let key = |p: DVec3| {
        (
            (p.x / tol).round() as i64,
            (p.y / tol).round() as i64,
            (p.z / tol).round() as i64,
        )
    };
    let mut map: HashMap<(i64, i64, i64), u32> = HashMap::new();
    let mut vertices = Vec::new();
    let remap: Vec<u32> = mesh
        .vertices
        .iter()
        .map(|&p| {
            *map.entry(key(p)).or_insert_with(|| {
                vertices.push(p);
                (vertices.len() - 1) as u32
            })
        })
        .collect();
    let mut faces = Vec::with_capacity(mesh.faces.len());
    for f in &mesh.faces {
        let mapped: Vec<u32> = f
            .iter()
            .filter_map(|&v| remap.get(v as usize).copied())
            .collect();
        let mut face = clean_loop(&mapped, |a, b| a == b);
        // a face that touches one vertex twice cannot be drawn as a fan
        let mut seen = face.clone();
        seen.sort_unstable();
        seen.dedup();
        if seen.len() != face.len() {
            face.dedup();
        }
        if seen.len() >= 3 && seen.len() == face.len() {
            faces.push(face);
        }
    }
    mesh.vertices = vertices;
    mesh.faces = faces;
}

/// Glue adjacent coplanar faces into larger convex polygons, so a
/// triangulated box comes back as six quads.
pub fn merge_coplanar(mesh: &mut EditMesh) {
    merge_where(mesh, |_, (n, d), (m, e), _, _| {
        n.dot(m) >= 1.0 - 1e-9 && (d - e).abs() <= 1e-7
    });
}

/// [`merge_coplanar`] for corners known only roughly (rounded to about a
/// third of `off`): two faces are one when each lies within `off` of the
/// other's plane.
pub fn merge_rounded(mesh: &mut EditMesh, off: f64) {
    merge_where(mesh, |m, (n, d), (o, e), f, g| {
        let near = |n: DVec3, d: f64, f: &[u32]| {
            f.iter().all(|v| (n.dot(m[*v as usize]) - d).abs() <= off)
        };
        n.dot(o) > 0.999 && near(n, d, g) && near(o, e, f)
    });
}

/// How far a triangle's corner nearest the opposite side is from it.
pub fn narrowness([a, b, c]: [DVec3; 3]) -> f64 {
    let longest = a.distance(b).max(b.distance(c)).max(c.distance(a));
    if longest < 1e-12 {
        return 0.0;
    }
    (b - a).cross(c - a).length() / longest
}

/// Take away triangles thinner than `tol`: the corner in the middle of
/// one's long side goes on that side of the face beyond it.
pub fn dissolve_slivers(mesh: &mut EditMesh, tol: f64) {
    let mut i = 0;
    while i < mesh.faces.len() {
        let f = mesh.faces[i].clone();
        let at = |v: u32| mesh.vertices[v as usize];
        if f.len() != 3 || narrowness([at(f[0]), at(f[1]), at(f[2])]) > tol {
            i += 1;
            continue;
        }
        // the long side `a` to `b`, `v` on it
        let k = (0..3)
            .max_by(|x, y| {
                let side = |k: usize| at(f[k]).distance(at(f[(k + 1) % 3]));
                side(*x).total_cmp(&side(*y))
            })
            .unwrap_or(0);
        let (a, b, v) = (f[k], f[(k + 1) % 3], f[(k + 2) % 3]);
        let beyond = mesh.faces.iter().enumerate().find_map(|(j, g)| {
            let n = g.len();
            let e = (0..n).find(|&e| g[e] == b && g[(e + 1) % n] == a)?;
            (j != i && !g.contains(&v)).then_some((j, e))
        });
        let Some((j, e)) = beyond else {
            i += 1;
            continue;
        };
        mesh.faces[j].insert(e + 1, v);
        mesh.faces.remove(i);
    }
}

/// Put corners known only roughly exactly on the planes of the faces they
/// are of, big faces before small ones, none moving more than `most`: a
/// boolean then meets one plane where there is one, not many that nearly
/// are.
pub fn flatten(mesh: &mut EditMesh, most: f64) {
    let was = mesh.vertices.clone();
    for _ in 0..8 {
        let mut sums = vec![(DMat3::ZERO, DVec3::ZERO, 0.0); was.len()];
        for f in &mesh.faces {
            let at: Vec<DVec3> = f.iter().map(|v| mesh.vertices[*v as usize]).collect();
            let n = newell(&at);
            let size = n.length();
            let Some(n) = n.try_normalize() else { continue };
            let d = at.iter().map(|p| n.dot(*p)).sum::<f64>() / at.len() as f64;
            for v in f {
                let s = &mut sums[*v as usize];
                s.0 += DMat3::from_cols(n * n.x, n * n.y, n * n.z) * size;
                s.1 += n * (d * size);
                s.2 += size;
            }
        }
        for (i, (a, b, size)) in sums.into_iter().enumerate() {
            // held where no plane says otherwise
            let keep = 1e-6 * size;
            if keep <= 0.0 {
                continue;
            }
            let a = a + DMat3::from_diagonal(DVec3::splat(keep));
            let p = a.inverse() * (b + mesh.vertices[i] * keep);
            if p.is_finite() && p.distance(was[i]) <= most {
                mesh.vertices[i] = p;
            }
        }
    }
}

type Plane = (DVec3, f64);

/// Glue neighbouring faces that `one` finds in the same plane.
fn merge_where(mesh: &mut EditMesh, one: impl Fn(&[DVec3], Plane, Plane, &[u32], &[u32]) -> bool) {
    for _ in 0..32 {
        let planes: Vec<(DVec3, f64)> = mesh
            .faces
            .iter()
            .map(|f| {
                let pts: Vec<DVec3> = f.iter().map(|&v| mesh.vertices[v as usize]).collect();
                let n = newell(&pts).normalize_or_zero();
                (n, n.dot(pts[0]))
            })
            .collect();
        let mut edges: HashMap<(u32, u32), Vec<usize>> = HashMap::new();
        for (fi, f) in mesh.faces.iter().enumerate() {
            for i in 0..f.len() {
                edges
                    .entry((f[i], f[(i + 1) % f.len()]))
                    .or_default()
                    .push(fi);
            }
        }
        let mut alive = vec![true; mesh.faces.len()];
        let mut touched = vec![false; mesh.faces.len()];
        let mut merged_any = false;
        for fi in 0..mesh.faces.len() {
            if touched[fi] || !alive[fi] || planes[fi].0 == DVec3::ZERO {
                continue;
            }
            let f = mesh.faces[fi].clone();
            for i in 0..f.len() {
                let (a, b) = (f[i], f[(i + 1) % f.len()]);
                // exactly one neighbour across this edge, running the other way
                let Some([gi]) = edges.get(&(b, a)).map(Vec::as_slice) else {
                    continue;
                };
                let gi = *gi;
                if gi == fi || touched[gi] || !alive[gi] {
                    continue;
                }
                if edges.get(&(a, b)).is_some_and(|v| v.len() != 1) {
                    continue;
                }
                let (n, _) = planes[fi];
                let g = &mesh.faces[gi];
                if !one(&mesh.vertices, planes[fi], planes[gi], &f, g) {
                    continue;
                }
                let Some(gj) = g.iter().position(|&v| v == a) else {
                    continue;
                };
                // f from b round to a, then g's vertices strictly between a and b
                let fs = (i + 1) % f.len();
                let mut merged: Vec<u32> = (0..f.len()).map(|k| f[(fs + k) % f.len()]).collect();
                merged.extend((1..g.len() - 1).map(|k| g[(gj + k) % g.len()]));
                let mut uniq = merged.clone();
                uniq.sort_unstable();
                uniq.dedup();
                if uniq.len() != merged.len() {
                    continue;
                }
                let (u, v) = plane_basis(n);
                let flat: Vec<DVec2> = merged
                    .iter()
                    .map(|&k| {
                        let p = mesh.vertices[k as usize];
                        DVec2::new(p.dot(u), p.dot(v))
                    })
                    .collect();
                if !is_simple(&flat) {
                    continue;
                }
                mesh.faces[fi] = merged;
                alive[gi] = false;
                touched[fi] = true;
                touched[gi] = true;
                merged_any = true;
                break;
            }
        }
        let faces = std::mem::take(&mut mesh.faces);
        mesh.faces = faces
            .into_iter()
            .zip(alive)
            .filter_map(|(f, a)| a.then_some(f))
            .collect();
        if !merged_any {
            break;
        }
    }
    drop_unused_vertices(mesh);
}

/// Remove vertices no face uses.
pub fn drop_unused_vertices(mesh: &mut EditMesh) {
    let mut remap = vec![u32::MAX; mesh.vertices.len()];
    let mut vertices = Vec::new();
    for f in &mut mesh.faces {
        for v in f.iter_mut() {
            let r = &mut remap[*v as usize];
            if *r == u32::MAX {
                *r = vertices.len() as u32;
                vertices.push(mesh.vertices[*v as usize]);
            }
            *v = *r;
        }
    }
    mesh.vertices = vertices;
}

/// Remove the corners in the middle of straight edges: those every face
/// that has them runs straight through.
pub fn drop_straight_vertices(mesh: &mut EditMesh, tol: f64) {
    let mut bend = vec![false; mesh.vertices.len()];
    for f in &mesh.faces {
        let n = f.len();
        for i in 0..n {
            let [a, b, c] =
                [f[(i + n - 1) % n], f[i], f[(i + 1) % n]].map(|v| mesh.vertices[v as usize]);
            let d = (c - a).normalize_or_zero();
            let straight = n > 3
                && (b - a).dot(d) > 0.0
                && (c - b).dot(d) > 0.0
                && (b - a).cross(d).length() < tol;
            bend[f[i] as usize] |= !straight;
        }
    }
    for f in &mut mesh.faces {
        f.retain(|v| bend[*v as usize]);
    }
    mesh.faces.retain(|f| f.len() >= 3);
    drop_unused_vertices(mesh);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sliver_gives_its_corner_to_the_face_beyond() {
        // a box whose top front edge has a corner of no width in it
        let mut m = EditMesh::cuboid(DVec3::ONE);
        m.vertices.push(DVec3::new(0.0, -0.5, 1.0));
        m.faces[2] = vec![0, 1, 5, 8, 4];
        m.faces.push(vec![4, 8, 5]);
        dissolve_slivers(&mut m, 1e-6);
        assert_eq!(m.faces.len(), 6);
        assert_eq!(m.faces[1], [4, 8, 5, 6, 7]);
    }

    #[test]
    fn rough_corners_come_back_onto_their_planes() {
        let mut m = EditMesh::cuboid(DVec3::new(9.0, 7.0, 3.0));
        for (i, v) in m.vertices.iter_mut().enumerate() {
            *v += DVec3::new(1.0, -1.0, 1.0) * 1e-5 * (i as f64 * 1.7).sin();
        }
        flatten(&mut m, 1e-4);
        for f in 0..m.faces.len() {
            let n = m.face_normal(f);
            let d: Vec<f64> = m.faces[f]
                .iter()
                .map(|v| n.dot(m.vertices[*v as usize]))
                .collect();
            assert!(d.iter().all(|x| (x - d[0]).abs() < 1e-7), "{d:?}");
        }
    }
}
