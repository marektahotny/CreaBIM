//! Editing a mesh by its points in a drawing: what lies behind one another
//! on the paper goes together, and points are added to and taken off its
//! edges.

use crate::EditMesh;
use glam::DVec3;

/// Points this near each other on the paper are one, m.
const SAME: f64 = 1e-4;

/// `vs` and every other corner seen at the same place looking `along`
/// (the mesh's own axes): the far corner of a wall seen from its side, the
/// lower corners of a slab seen from above.
pub fn behind(m: &EditMesh, vs: &[u32], along: DVec3) -> Vec<u32> {
    let n = along.normalize_or_zero();
    let flat = |v: u32| {
        let p = m.vertices[v as usize];
        p - n * p.dot(n)
    };
    let at: Vec<DVec3> = vs.iter().map(|v| flat(*v)).collect();
    (0..m.vertices.len() as u32)
        .filter(|v| at.iter().any(|p| flat(*v).distance(*p) < SAME))
        .collect()
}

/// A new corner on the edge between `a` and `b`, `t` of the way along it;
/// none where they have no edge.
fn split_edge(m: &mut EditMesh, a: u32, b: u32, t: f64) -> Option<u32> {
    let new = m.vertices.len() as u32;
    let mut found = false;
    for f in &mut m.faces {
        let n = f.len();
        let at = (0..n).find(|&i| {
            let (p, q) = (f[i], f[(i + 1) % n]);
            (p, q) == (a, b) || (p, q) == (b, a)
        });
        if let Some(i) = at {
            f.insert(i + 1, new);
            found = true;
        }
    }
    let (p, q) = (m.vertices[a as usize], m.vertices[b as usize]);
    found.then(|| m.vertices.push(p + (q - p) * t))?;
    Some(new)
}

/// A corner added on the edge between `a` and `b`, `t` of the way along
/// it. Drawn looking `along`, every edge seen running there gets one (a
/// wall's far edge, longer or shorter where its ends are mitred), and a face reaching from one to the other is split between them, so
/// that a flat top can be broken there. Gives the new corners.
pub fn add_point(m: &mut EditMesh, a: u32, b: u32, t: f64, along: Option<DVec3>) -> Vec<u32> {
    let mut edges = vec![(a, b, t)];
    if let Some(n) = along.map(DVec3::normalize_or_zero) {
        let flat = |v: u32| {
            let p = m.vertices[v as usize];
            p - n * p.dot(n)
        };
        let way = (flat(b) - flat(a)).normalize_or_zero();
        let here = flat(a).lerp(flat(b), t);
        for f in &m.faces {
            for i in 0..f.len() {
                let (p, q) = (f[i], f[(i + 1) % f.len()]);
                let known = |e: &(u32, u32, f64)| (e.0, e.1) == (p, q) || (e.0, e.1) == (q, p);
                let d = flat(q) - flat(p);
                // on the paper it lies along the first one, over the place
                if edges.iter().any(known) || d.normalize_or_zero().dot(way).abs() < 1.0 - 1e-6 {
                    continue;
                }
                let k = (here - flat(p)).dot(d) / d.length_squared();
                if (flat(p) + d * k).distance(here) < SAME && k > 1e-3 && k < 1.0 - 1e-3 {
                    edges.push((p, q, k));
                }
            }
        }
    }
    let new: Vec<u32> = edges
        .into_iter()
        .filter_map(|(p, q, t)| split_edge(m, p, q, t))
        .collect();
    let mut faces = vec![];
    for f in std::mem::take(&mut m.faces) {
        let at: Vec<usize> = (0..f.len()).filter(|&i| new.contains(&f[i])).collect();
        match at[..] {
            [i, j] if j - i > 1 && i + f.len() - j > 1 => {
                faces.push(f[i..=j].to_vec());
                faces.push(f[j..].iter().chain(&f[..=i]).copied().collect());
            }
            _ => faces.push(f),
        }
    }
    m.faces = faces;
    new
}

/// Corners `vs` taken off, the faces about them closed over; an
/// explanation when too little would be left.
pub fn remove_points(m: &mut EditMesh, vs: &[u32]) -> Result<(), String> {
    let mut out = m.clone();
    for f in &mut out.faces {
        f.retain(|v| !vs.contains(v));
    }
    out.faces.retain(|f| f.len() > 2);
    // what lost its neighbour: the edges round the hole left there
    let edges: Vec<(u32, u32)> = out
        .faces
        .iter()
        .flat_map(|f| (0..f.len()).map(move |i| (f[i], f[(i + 1) % f.len()])))
        .collect();
    let mut open: Vec<(u32, u32)> = edges
        .iter()
        .filter(|(a, b)| !edges.contains(&(*b, *a)))
        .map(|(a, b)| (*b, *a))
        .collect();
    while let Some((first, mut end)) = open.pop() {
        let mut face = vec![first];
        while end != first {
            face.push(end);
            let i = open
                .iter()
                .position(|(a, _)| *a == end)
                .ok_or("The body would stay open: remove the points about it too.")?;
            end = open.swap_remove(i).1;
        }
        if face.len() > 2 {
            out.faces.push(face);
        }
    }
    crate::meshclean::drop_unused_vertices(&mut out);
    out.validate()?;
    if out.faces.len() < 4 || out.volume().abs() < 1e-9 {
        return Err("Too little would be left of the body.".into());
    }
    *m = out;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every edge has its neighbour going the other way.
    fn closed(m: &EditMesh) -> bool {
        let e: Vec<(u32, u32)> = m
            .faces
            .iter()
            .flat_map(|f| (0..f.len()).map(move |i| (f[i], f[(i + 1) % f.len()])))
            .collect();
        e.iter().all(|(a, b)| e.contains(&(*b, *a)))
    }

    #[test]
    fn a_wall_seen_from_its_side_gets_a_broken_top() {
        // 4 m long, 0.3 thick, 3 high
        let mut m = EditMesh::cuboid(DVec3::new(4.0, 0.3, 3.0));
        let v = m.volume();
        let top = (0..8u32)
            .filter(|i| m.vertices[*i as usize].z > 2.9 && m.vertices[*i as usize].y < 0.0)
            .collect::<Vec<_>>();
        let new = add_point(&mut m, top[0], top[1], 0.5, Some(DVec3::Y));
        assert_eq!(new.len(), 2);
        // the top is two faces now, all else the same
        assert_eq!(m.faces.len(), 7);
        assert!(closed(&m) && (m.volume() - v).abs() < 1e-9);
        m.translate_vertices(&new, DVec3::Z);
        assert!((m.volume() - v - 4.0 * 0.3 / 2.0).abs() < 1e-9);
        // and off again
        remove_points(&mut m, &new).unwrap();
        assert!(closed(&m) && (m.volume() - v).abs() < 1e-9);
        assert_eq!(m.vertices.len(), 8);
    }

    #[test]
    fn a_corner_taken_off_is_closed_over_and_a_body_never_vanishes() {
        let mut m = EditMesh::cuboid(DVec3::ONE);
        remove_points(&mut m, &[0]).unwrap();
        assert!(closed(&m));
        assert!((m.volume() - 5.0 / 6.0).abs() < 1e-9);
        let before = m.clone();
        assert!(remove_points(&mut m, &[0, 1, 2, 3]).is_err());
        assert_eq!(m, before);
    }

    #[test]
    fn what_lies_behind_goes_with_a_corner() {
        let m = EditMesh::cuboid(DVec3::new(2.0, 1.0, 3.0));
        assert_eq!(behind(&m, &[0], DVec3::Y).len(), 2);
        assert_eq!(behind(&m, &[0], DVec3::Z).len(), 2);
    }
}
