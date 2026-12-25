//! Slab outlines found from the model: the room enclosed by walls around a
//! point, and the outline of a flat sketch.

use crate::{
    sketch::{SegmentKind, Sketch},
    ElementId, ElementKind, Model, Slab,
};
use glam::DVec2;
use std::collections::HashSet;

const TOL: f64 = 1e-6;

/// The thinnest slab, m: a steel plate is one too (George 2026-12-22).
pub const MIN_THICKNESS: f64 = 0.003;

/// The outline, counter-clockwise, of the smallest space around `p` that
/// the centre lines of the walls on `level` close off; `None` when `p` is
/// not enclosed. Walls that stop at another wall's face (short of its centre
/// line) still close the space; loose ends are ignored.
pub fn room_outline(model: &Model, level: ElementId, p: DVec2) -> Option<Vec<DVec2>> {
    let walls: Vec<&crate::Wall> = model
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::Wall(w) if w.level == level && w.length() > 1e-3 => Some(w),
            _ => None,
        })
        .collect();
    let reach = walls.iter().map(|w| w.thickness / 2.0).fold(0.0, f64::max) + 0.01;
    // centre lines, run on far enough to meet the centre line of a wall
    // they stop against; a curved wall's round its arc, piece by piece
    let mut segs: Vec<(DVec2, DVec2)> = vec![];
    for w in walls {
        if w.is_arc() {
            let mut us = vec![0.0];
            us.extend(w.bends());
            us.push(w.length());
            let mut pts: Vec<DVec2> = us.iter().map(|u| w.place(*u, 0.0)).collect();
            let last = pts.len() - 1;
            pts[0] -= w.tangent_at(0.0) * reach;
            pts[last] += w.tangent_at(w.length()) * reach;
            segs.extend(pts.windows(2).map(|k| (k[0], k[1])));
        } else {
            let d = (w.end - w.start).normalize();
            segs.push((w.start - d * reach, w.end + d * reach));
        }
    }
    // room separators set to bound slabs too, run on as far as the walls
    // are so one drawn to a wall's face still meets its centre line
    for e in model.iter() {
        if let ElementKind::RoomSeparator(s) = &e.kind {
            if s.bounds_slabs && s.level == level && s.a.distance(s.b) > 1e-6 {
                let d = (s.b - s.a).normalize();
                segs.push((s.a - d * reach.max(0.1), s.b + d * reach.max(0.1)));
            }
        }
    }
    room_in_lines(&segs, p)
}

/// [`room_outline`] for a slab with its floor on it (George
/// 2026-11-22): where a side runs along an outer wall (nothing closed
/// beyond it), it goes out to the outer face of that wall's load-bearing
/// core; inside the house it stays on the centre lines.
pub fn room_outline_to_core(model: &Model, level: ElementId, p: DVec2) -> Option<Vec<DVec2>> {
    let outline = room_outline(model, level, p)?;
    let walls: Vec<&crate::Wall> = model
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::Wall(w) if w.level == level && !w.is_arc() && w.length() > 1e-3 => Some(w),
            _ => None,
        })
        .collect();
    let n = outline.len();
    let area: f64 = (0..n)
        .map(|i| outline[i].perp_dot(outline[(i + 1) % n]))
        .sum();
    // outward of an edge a → b: its right when the outline runs
    // anticlockwise
    let ccw = area > 0.0;
    let outward = |a: DVec2, b: DVec2| {
        let d = (b - a).normalize_or_zero();
        if ccw {
            DVec2::new(d.y, -d.x)
        } else {
            DVec2::new(-d.y, d.x)
        }
    };
    let shift: Vec<f64> = (0..n)
        .map(|i| {
            let (a, b) = (outline[i], outline[(i + 1) % n]);
            let out = outward(a, b);
            let mid = (a + b) / 2.0;
            // the wall the side runs along, on its centre line
            let Some(w) = walls.iter().find(|w| {
                let d = (w.end - w.start).normalize();
                let along = |q: DVec2| (q - w.start).dot(d);
                (w.end - w.start).perp_dot(b - a).abs() < 1e-6 * (b - a).length().max(1.0)
                    && (mid - w.start).perp_dot(d).abs() < 1e-4
                    && along(mid) > -1e-6
                    && along(mid) < w.length() + 1e-6
            }) else {
                return 0.0;
            };
            // an inner wall: another room beyond it
            let beyond = mid + out * (w.thickness / 2.0 + 0.05);
            if room_outline(model, level, beyond).is_some() {
                return 0.0;
            }
            let (c0, c1) = crate::walls::core_span(model, w);
            let left = (w.end - w.start).normalize().perp();
            if out.dot(left) > 0.0 {
                c0.max(c1)
            } else {
                -c0.min(c1)
            }
        })
        .collect();
    if shift.iter().all(|d| d.abs() < 1e-9) {
        return Some(outline);
    }
    // every corner where its two sides, moved, meet
    let line = |i: usize| {
        let (a, b) = (outline[i], outline[(i + 1) % n]);
        let o = outward(a, b) * shift[i];
        (a + o, b - a)
    };
    let moved: Vec<DVec2> = (0..n)
        .map(|i| {
            let (p0, d0) = line((i + n - 1) % n);
            let (p1, d1) = line(i);
            let den = d0.perp_dot(d1);
            if den.abs() < 1e-12 {
                // straight on: the corner moves with the side after it
                p1
            } else {
                p0 + d0 * ((p1 - p0).perp_dot(d1) / den)
            }
        })
        .collect();
    Some(moved)
}

/// The smallest closed face of the line arrangement `segs` around `p`.
/// The segments split where others cross them or end on them: the nodes,
/// and the edges between them.
fn split(segs: &[(DVec2, DVec2)]) -> (Vec<DVec2>, HashSet<(usize, usize)>) {
    let mut nodes: Vec<DVec2> = Vec::new();
    // nodes by a 10 µm cell, its neighbours checked too: a lookup instead
    // of a scan of every node (curved walls bring hundreds of pieces)
    let mut cells: std::collections::HashMap<(i64, i64), Vec<usize>> = Default::default();
    let cell = |q: DVec2| ((q.x * 1e5).floor() as i64, (q.y * 1e5).floor() as i64);
    let mut node = |q: DVec2| -> usize {
        let (cx, cy) = cell(q);
        for dx in -1..=1 {
            for dy in -1..=1 {
                if let Some(ids) = cells.get(&(cx + dx, cy + dy)) {
                    if let Some(&i) = ids.iter().find(|&&i| nodes[i].distance(q) < 1e-6) {
                        return i;
                    }
                }
            }
        }
        nodes.push(q);
        cells.entry((cx, cy)).or_default().push(nodes.len() - 1);
        nodes.len() - 1
    };
    let mut edges: HashSet<(usize, usize)> = HashSet::new();
    for (i, &(a, b)) in segs.iter().enumerate() {
        let mut ts = vec![0.0, 1.0];
        for (j, &(c, d)) in segs.iter().enumerate() {
            if i != j {
                if let Some(t) = crossing(a, b, c, d) {
                    ts.push(t);
                }
                // and where another one, running along it, ends on it
                let len2 = (b - a).length_squared();
                for q in [c, d] {
                    let t = (q - a).dot(b - a) / len2;
                    if (0.0..=1.0).contains(&t) && a.lerp(b, t).distance(q) < 1e-9 {
                        ts.push(t);
                    }
                }
            }
        }
        ts.sort_by(f64::total_cmp);
        ts.dedup_by(|x, y| (*x - *y).abs() * a.distance(b) < 1e-6);
        let ids: Vec<usize> = ts.iter().map(|t| node(a.lerp(b, *t))).collect();
        for w in ids.windows(2) {
            if w[0] != w[1] {
                edges.insert((w[0].min(w[1]), w[0].max(w[1])));
            }
        }
    }
    (nodes, edges)
}

/// Edges with a loose end taken away until none is left: what bounds a space.
fn prune(nodes: usize, mut edges: HashSet<(usize, usize)>) -> HashSet<(usize, usize)> {
    loop {
        let mut degree = vec![0usize; nodes];
        for &(u, v) in &edges {
            degree[u] += 1;
            degree[v] += 1;
        }
        let before = edges.len();
        edges.retain(|&(u, v)| degree[u] > 1 && degree[v] > 1);
        if edges.len() == before {
            return edges;
        }
    }
}

/// The ends of `segs` that run on into nothing for more than `stub`: where
/// a wall stops short of closing a space. Each is the end's point and the
/// segment it ends.
pub(crate) fn loose_ends(segs: &[(DVec2, DVec2)], stub: f64) -> Vec<(DVec2, usize)> {
    let (nodes, edges) = split(segs);
    let kept = prune(nodes.len(), edges);
    let mut on = vec![false; nodes.len()];
    for &(u, v) in &kept {
        on[u] = true;
        on[v] = true;
    }
    let mut out = vec![];
    for (k, &(a, b)) in segs.iter().enumerate() {
        let len = a.distance(b);
        if len < 1e-9 {
            continue;
        }
        let dir = (b - a) / len;
        // how far along the segment the nearest node still bounding something is
        let along: Vec<f64> = nodes
            .iter()
            .zip(&on)
            .filter(|(q, on)| **on && (**q - a).perp_dot(dir).abs() < 1e-6)
            .map(|(q, _)| (*q - a).dot(dir))
            .filter(|t| (-1e-6..=len + 1e-6).contains(t))
            .collect();
        let first = along.iter().copied().fold(f64::INFINITY, f64::min);
        let last = along.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        if first > stub {
            out.push((a, k));
        }
        if len - last > stub {
            out.push((b, k));
        }
    }
    out
}

pub(crate) fn room_in_lines(segs: &[(DVec2, DVec2)], p: DVec2) -> Option<Vec<DVec2>> {
    // split every segment where others cross it
    let (nodes, edges) = split(segs);
    // loose ends bound nothing; in a fixed order, so the outline starts
    // at the same corner every time (drawings come out the same)
    let mut edges: Vec<(usize, usize)> = prune(nodes.len(), edges).into_iter().collect();
    edges.sort_unstable();
    let mut around: Vec<Vec<usize>> = vec![vec![]; nodes.len()];
    for &(u, v) in &edges {
        around[u].push(v);
        around[v].push(u);
    }
    // walk each face with it on the left: at each corner take the first
    // edge clockwise from the way back
    let mut seen: HashSet<(usize, usize)> = HashSet::new();
    let mut best: Option<(f64, Vec<DVec2>)> = None;
    for &(u0, v0) in &edges {
        for (u, v) in [(u0, v0), (v0, u0)] {
            if seen.contains(&(u, v)) {
                continue;
            }
            let mut face = vec![];
            let (mut a, mut b) = (u, v);
            while seen.insert((a, b)) {
                face.push(nodes[a]);
                let back = (nodes[a] - nodes[b]).to_angle();
                let next = around[b]
                    .iter()
                    .copied()
                    .filter(|&w| w != a || around[b].len() == 1)
                    .min_by(|&x, &y| {
                        let cw = |w: usize| {
                            (back - (nodes[w] - nodes[b]).to_angle())
                                .rem_euclid(std::f64::consts::TAU)
                        };
                        cw(x).total_cmp(&cw(y))
                    })?;
                (a, b) = (b, next);
            }
            let area = crate::polygon::signed_area2(&face) / 2.0;
            if area > TOL && contains(&face, p) && best.as_ref().is_none_or(|(ba, _)| area < *ba) {
                best = Some((area, face));
            }
        }
    }
    best.map(|(_, face)| drop_straight_corners(face))
}

/// Where segment ab meets segment cd, as a fraction along ab.
fn crossing(a: DVec2, b: DVec2, c: DVec2, d: DVec2) -> Option<f64> {
    let (r, s) = (b - a, d - c);
    let den = r.perp_dot(s);
    if den.abs() < 1e-12 {
        return None;
    }
    let t = (c - a).perp_dot(s) / den;
    let u = (c - a).perp_dot(r) / den;
    let e = 1e-9;
    ((-e..=1.0 + e).contains(&t) && (-e..=1.0 + e).contains(&u)).then_some(t.clamp(0.0, 1.0))
}

fn contains(poly: &[DVec2], p: DVec2) -> bool {
    let mut inside = false;
    let n = poly.len();
    for i in 0..n {
        let (a, b) = (poly[i], poly[(i + 1) % n]);
        if (a.y > p.y) != (b.y > p.y) && p.x < a.x + (p.y - a.y) / (b.y - a.y) * (b.x - a.x) {
            inside = !inside;
        }
    }
    inside
}

/// The polygon without corners where it runs straight on.
fn drop_straight_corners(mut poly: Vec<DVec2>) -> Vec<DVec2> {
    let mut i = 0;
    while poly.len() > 3 && i < poly.len() {
        let n = poly.len();
        let (a, b, c) = (poly[(i + n - 1) % n], poly[i], poly[(i + 1) % n]);
        let (u, v) = ((b - a).normalize(), (c - b).normalize());
        if u.perp_dot(v).abs() < 1e-9 && u.dot(v) > 0.0 {
            poly.remove(i);
        } else {
            i += 1;
        }
    }
    poly
}

/// A slab with the outline of a closed sketch that lies flat, its top on
/// the sketch's plane, arcs kept. The slab hangs off the sketch's level, or
/// the level nearest below it.
pub fn slab_from_sketch(model: &Model, sk: &Sketch, thickness: f64) -> Result<Slab, String> {
    let normal = sk.plane.normal();
    if normal.z.abs() < 0.999 {
        return Err("The sketch must lie flat (on a level or a floor) to become a slab.".into());
    }
    if !sk.closed {
        return Err("Close the sketch first: a slab needs a closed outline.".into());
    }
    sk.check()?;
    let elevation = |l: Option<ElementId>| l.and_then(|l| model.level(l)).map(|l| l.elevation);
    // the plane's height is relative to the sketch's level
    let z = sk.plane.origin.z + elevation(sk.level).unwrap_or(0.0);
    let level = sk
        .level
        .filter(|l| model.level(*l).is_some())
        .or_else(|| {
            let levels: Vec<(ElementId, f64)> =
                model.levels().map(|(e, l)| (e.id, l.elevation)).collect();
            levels
                .iter()
                .filter(|(_, el)| *el <= z + 1e-6)
                .max_by(|a, b| a.1.total_cmp(&b.1))
                .or_else(|| levels.iter().min_by(|a, b| a.1.total_cmp(&b.1)))
                .map(|(l, _)| *l)
        })
        .ok_or("Add a level first.")?;
    // a plane facing down mirrors the sketch's own axes, so its arcs turn
    // the other way in plan
    let flip = if normal.z < 0.0 { -1.0 } else { 1.0 };
    let plan = |q: DVec2| sk.plane.to_model(q).truncate();
    let (boundary, bulges) = match sk.circle {
        Some(c) => {
            let r = DVec2::new(c.radius, 0.0);
            (vec![plan(c.center + r), plan(c.center - r)], vec![flip; 2])
        }
        None => {
            let bulges = (0..sk.points.len())
                .map(|i| match sk.kind(i) {
                    SegmentKind::Line => 0.0,
                    SegmentKind::Arc { bulge } => bulge * flip,
                })
                .collect();
            (sk.points.iter().map(|q| plan(*q)).collect(), bulges)
        }
    };
    let mut slab = Slab::new(level, boundary, thickness);
    slab.top_offset = z - elevation(Some(level)).unwrap_or(0.0);
    if bulges.iter().any(|b: &f64| b.abs() > 1e-9) {
        slab.bulges = bulges;
    }
    slab.make_ccw();
    Ok(slab)
}

#[cfg(test)]
mod tests {

    #[test]
    fn a_room_outline_starts_at_the_same_corner_every_time() {
        let sq = |x: f64| {
            vec![
                (DVec2::new(x, 0.0), DVec2::new(x + 4.0, 0.0)),
                (DVec2::new(x + 4.0, 0.0), DVec2::new(x + 4.0, 3.0)),
                (DVec2::new(x + 4.0, 3.0), DVec2::new(x, 3.0)),
                (DVec2::new(x, 3.0), DVec2::new(x, 0.0)),
            ]
        };
        let mut segs = sq(0.0);
        segs.extend(sq(4.0));
        let first = super::room_in_lines(&segs, DVec2::new(1.0, 1.0)).unwrap();
        // each hash set is seeded anew: twenty tries would show a change
        for _ in 0..20 {
            assert_eq!(
                super::room_in_lines(&segs, DVec2::new(1.0, 1.0)).unwrap(),
                first
            );
        }
    }

    use super::*;
    use crate::{sample, Element, Level, Transaction, Wall, Workplane};
    use glam::DVec3;

    fn wall(level: ElementId, a: (f64, f64), b: (f64, f64)) -> Element {
        Element::new(
            "Wall",
            ElementKind::Wall(Wall {
                level,
                start: DVec2::new(a.0, a.1),
                end: DVec2::new(b.0, b.1),
                thickness: 0.2,
                height: 3.0,
                base_offset: 0.0,
                material: None,
                assembly: None,
                flip: false,
                location: Default::default(),
                top: Default::default(),
                disallow_join: [false; 2],
                attach_top: vec![],
                attach_base: vec![],
                curtain: None,
                layer_ends: vec![],
                bulge: 0.0,
                bearing: None,
                fire_partial: false,
                fire_partial_off: false,
                no_fire_barriers: false,
                shape: None,
                plinth_steps: Vec::new(),
            }),
        )
    }

    fn level_model() -> (Model, ElementId) {
        let lv = Element::new(
            "Ground",
            ElementKind::Level(Level {
                elevation: 0.0,
                height: 3.0,
            }),
        );
        let id = lv.id;
        (Model::from_elements([lv]).unwrap(), id)
    }

    #[test]
    fn four_walls_close_a_room_to_their_centre_lines() {
        let (mut m, l) = level_model();
        let mut tx = Transaction::new("walls");
        for (a, b) in [
            ((0.0, 0.0), (6.0, 0.0)),
            ((6.0, 0.0), (6.0, 4.0)),
            ((6.0, 4.0), (0.0, 4.0)),
            ((0.0, 4.0), (0.0, 0.0)),
        ] {
            tx = tx.insert(wall(l, a, b));
        }
        tx.apply(&mut m).unwrap();
        let room = room_outline(&m, l, DVec2::new(2.0, 1.0)).expect("enclosed");
        assert_eq!(room.len(), 4);
        assert!((crate::polygon::signed_area2(&room) / 2.0 - 24.0).abs() < 1e-9);
        for c in [(0.0, 0.0), (6.0, 0.0), (6.0, 4.0), (0.0, 4.0)] {
            assert!(room.iter().any(|q| q.distance(DVec2::new(c.0, c.1)) < 1e-9));
        }
        assert!(room_outline(&m, l, DVec2::new(7.0, 1.0)).is_none());

        // a wall across it, stopping at the outer walls' faces, splits it
        Transaction::new("split")
            .insert(wall(l, (3.0, 0.1), (3.0, 3.9)))
            .apply(&mut m)
            .unwrap();
        let left = room_outline(&m, l, DVec2::new(1.0, 1.0)).expect("enclosed");
        assert!((crate::polygon::signed_area2(&left) / 2.0 - 12.0).abs() < 1e-9);
        assert_eq!(left.len(), 4);
    }

    /// George: a slab filling a room did not stop at a room separator;
    /// one set to bound slabs splits it, as a wall's centre line does.
    #[test]
    fn a_room_separator_set_to_bound_slabs_splits_the_fill() {
        let (mut m, l) = level_model();
        let mut tx = Transaction::new("walls");
        for (a, b) in [
            ((0.0, 0.0), (6.0, 0.0)),
            ((6.0, 0.0), (6.0, 4.0)),
            ((6.0, 4.0), (0.0, 4.0)),
            ((0.0, 4.0), (0.0, 0.0)),
        ] {
            tx = tx.insert(wall(l, a, b));
        }
        // drawn between the inner faces
        let mut sep = crate::room::Separator {
            level: l,
            a: DVec2::new(2.0, 0.1),
            b: DVec2::new(2.0, 3.9),
            look: None,
            bounds_slabs: false,
        };
        let e = Element::new("Separator", ElementKind::RoomSeparator(sep));
        let id = e.id;
        tx.insert(e).apply(&mut m).unwrap();
        let whole = room_outline(&m, l, DVec2::new(1.0, 1.0)).unwrap();
        assert!((crate::polygon::signed_area2(&whole) / 2.0 - 24.0).abs() < 1e-9);
        sep.bounds_slabs = true;
        let mut e = m.get(id).unwrap().clone();
        e.kind = ElementKind::RoomSeparator(sep);
        Transaction::new("on")
            .replace(m.get(id).unwrap().clone(), e)
            .apply(&mut m)
            .unwrap();
        let left = room_outline(&m, l, DVec2::new(1.0, 1.0)).unwrap();
        assert!((crate::polygon::signed_area2(&left) / 2.0 - 8.0).abs() < 1e-9);
        let right = room_outline_to_core(&m, l, DVec2::new(4.0, 1.0)).unwrap();
        assert!(right.iter().any(|q| (q.x - 2.0).abs() < 1e-9));
    }

    #[test]
    fn a_floor_slab_reaches_the_outer_walls_cores_and_the_inner_walls_centres() {
        let (mut m, l) = level_model();
        let mut tx = Transaction::new("walls");
        for (a, b) in [
            ((0.0, 0.0), (6.0, 0.0)),
            ((6.0, 0.0), (6.0, 4.0)),
            ((6.0, 4.0), (0.0, 4.0)),
            ((0.0, 4.0), (0.0, 0.0)),
            ((3.0, 0.1), (3.0, 3.9)),
        ] {
            tx = tx.insert(wall(l, a, b));
        }
        tx.apply(&mut m).unwrap();
        // walls of no layers are all core: out to their outer faces,
        // 0.1 past the centre lines, and to the middle of the inner one
        let left = room_outline_to_core(&m, l, DVec2::new(1.0, 1.0)).unwrap();
        assert!(
            (crate::polygon::signed_area2(&left).abs() / 2.0 - 3.1 * 4.2).abs() < 1e-9,
            "{left:?}"
        );
        for c in [(-0.1, -0.1), (3.0, -0.1), (3.0, 4.1), (-0.1, 4.1)] {
            assert!(
                left.iter().any(|q| q.distance(DVec2::new(c.0, c.1)) < 1e-9),
                "{left:?}"
            );
        }
        // outer walls 450: 150 insulation outside, 300 masonry: out
        // only to the masonry's outer face, 75 past the centre line
        let asm = Element::new(
            "Masonry + ETICS",
            ElementKind::Assembly(crate::assembly::Assembly::new(
                crate::AssemblyUse::Wall,
                vec![
                    crate::assembly::Layer::new(
                        crate::assembly::LayerFunction::Insulation,
                        None,
                        0.15,
                    ),
                    crate::assembly::Layer::new(
                        crate::assembly::LayerFunction::Structure,
                        None,
                        0.3,
                    ),
                ],
            )),
        );
        let a = asm.id;
        let mut tx = Transaction::new("layers").insert(asm);
        for e in m.iter() {
            if let ElementKind::Wall(w) = &e.kind {
                if w.start.x != 3.0 {
                    let mut e2 = e.clone();
                    if let ElementKind::Wall(w2) = &mut e2.kind {
                        w2.assembly = Some(a);
                        w2.thickness = 0.45;
                    }
                    tx = tx.replace(e.clone(), e2);
                }
            }
        }
        tx.apply(&mut m).unwrap();
        let left = room_outline_to_core(&m, l, DVec2::new(1.0, 1.0)).unwrap();
        for c in [
            (-0.075, -0.075),
            (3.0, -0.075),
            (3.0, 4.075),
            (-0.075, 4.075),
        ] {
            assert!(
                left.iter().any(|q| q.distance(DVec2::new(c.0, c.1)) < 1e-9),
                "{left:?}"
            );
        }
    }

    #[test]
    fn three_walls_leave_the_room_open() {
        let (mut m, l) = level_model();
        let mut tx = Transaction::new("walls");
        for (a, b) in [
            ((0.0, 0.0), (6.0, 0.0)),
            ((6.0, 0.0), (6.0, 4.0)),
            ((6.0, 4.0), (0.0, 4.0)),
        ] {
            tx = tx.insert(wall(l, a, b));
        }
        tx.apply(&mut m).unwrap();
        assert!(room_outline(&m, l, DVec2::new(2.0, 1.0)).is_none());
    }

    #[test]
    fn the_sample_house_has_rooms() {
        let m = sample::sample_house();
        let (gf, _) = m
            .levels()
            .min_by(|a, b| a.1.elevation.total_cmp(&b.1.elevation))
            .unwrap();
        let mut found = false;
        for e in m.iter() {
            if let ElementKind::Wall(w) = &e.kind {
                if w.level == gf.id {
                    let mid = (w.start + w.end) / 2.0 + w.direction().perp() * 0.5;
                    found |= room_outline(&m, gf.id, mid).is_some();
                }
            }
        }
        assert!(found);
    }

    #[test]
    fn slabs_saved_before_top_offsets_and_arcs_load() {
        let level = ElementId::new();
        let json = format!(
            r#"{{"level":"{}","boundary":[[0.0,0.0],[3.0,0.0],[3.0,2.0]],"thickness":0.25,"material":null}}"#,
            level.0
        );
        let s: Slab = serde_json::from_str(&json).unwrap();
        assert_eq!(s, Slab::new(level, s.boundary.clone(), 0.25));
        assert_eq!(s.top_offset, 0.0);
        assert!(s.bulges.is_empty() && s.outline() == s.boundary);
        // and saved again, a slab without arcs writes no bulges
        let again = serde_json::to_string(&s).unwrap();
        assert!(!again.contains("bulges"));
        assert_eq!(serde_json::from_str::<Slab>(&again).unwrap(), s);
    }

    #[test]
    fn thickness_keeps_the_top_or_the_bottom() {
        let mut s = Slab::new(ElementId::new(), vec![DVec2::ZERO, DVec2::X, DVec2::Y], 0.2);
        s.set_thickness(0.3, false);
        assert_eq!((s.top_offset, s.thickness), (0.0, 0.3));
        let bottom = s.top_offset - s.thickness;
        s.set_thickness(0.5, true);
        assert!((s.top_offset - s.thickness - bottom).abs() < 1e-12);
        assert!((s.top_offset - 0.2).abs() < 1e-12);
    }

    #[test]
    fn arcs_follow_reversing_splitting_and_removing_corners() {
        let mut s = Slab::new(
            ElementId::new(),
            vec![
                DVec2::new(0.0, 0.0),
                DVec2::new(4.0, 0.0),
                DVec2::new(4.0, 2.0),
                DVec2::new(0.0, 2.0),
            ],
            0.2,
        );
        s.bulges = vec![0.0, 1.0, 0.0, 0.0];
        let area = s.area();
        let outline = s.outline();
        s.reverse();
        assert!((s.area() - area).abs() < 1e-9);
        assert!(crate::polygon::signed_area2(&s.outline()) < 0.0);
        for p in s.outline() {
            assert!(outline.iter().any(|q| q.distance(p) < 1e-9));
        }
        s.make_ccw();
        s.split_edge(1);
        assert_eq!(s.boundary.len(), 5);
        assert!(s.boundary[2].distance(DVec2::new(5.0, 1.0)) < 1e-9);
        assert!((s.area() - area).abs() < 0.01);
        s.remove_corner(2);
        assert_eq!(s.boundary.len(), 4);
        assert!((s.area() - 8.0).abs() < 1e-9);
    }

    #[test]
    fn a_flat_sketch_becomes_a_slab_with_its_arcs() {
        let (m, l) = level_model();
        // a D on a plane 0.5 m above the level: a straight side and a half circle
        let plane = Workplane {
            origin: DVec3::new(1.0, 1.0, 0.5),
            ..Workplane::ground(0.5)
        };
        let mut sk = Sketch::polyline(
            Some(l),
            plane,
            vec![DVec2::new(0.0, 2.0), DVec2::new(0.0, -2.0)],
            true,
        );
        sk.kinds = vec![SegmentKind::Line, SegmentKind::Arc { bulge: 1.0 }];
        let s = slab_from_sketch(&m, &sk, 0.2).unwrap();
        assert_eq!(s.level, l);
        assert!((s.top_offset - 0.5).abs() < 1e-12);
        assert_eq!(s.boundary.len(), 2);
        assert!(s.has_arcs());
        assert!((s.area() - std::f64::consts::PI * 2.0).abs() < 0.05);
        assert!(crate::polygon::signed_area2(&s.outline()) > 0.0);
        assert!(s
            .boundary
            .iter()
            .any(|p| p.distance(DVec2::new(1.0, 3.0)) < 1e-12));
        Element::new("Slab", ElementKind::Slab(s))
            .validate()
            .unwrap();

        // a circle, and a sketch that isn't flat or closed
        let c = Sketch::circle(Some(l), Workplane::ground(0.0), DVec2::ZERO, 1.0);
        let s = slab_from_sketch(&m, &c, 0.2).unwrap();
        assert!((s.area() - std::f64::consts::PI).abs() < 0.01);
        let wall_plane = Workplane::facing(DVec3::ZERO, DVec3::Y);
        let up = Sketch::circle(Some(l), wall_plane, DVec2::ZERO, 1.0);
        assert!(slab_from_sketch(&m, &up, 0.2).is_err());
        sk.closed = false;
        assert!(slab_from_sketch(&m, &sk, 0.2).is_err());
    }

    /// George 2026-11-27: a slab laid on strip footings is a base slab
    /// (KARI mesh); the same slab with no strips under it is a raft.
    #[test]
    fn a_slab_on_strip_footings_is_a_base_slab() {
        let (mut m, l) = level_model();
        let slab = Slab::new(
            l,
            vec![
                DVec2::ZERO,
                DVec2::new(4.0, 0.0),
                DVec2::new(4.0, 3.0),
                DVec2::new(0.0, 3.0),
            ],
            0.15,
        );
        let e = Element::new("Slab", ElementKind::Slab(slab));
        let id = e.id;
        Transaction::new("slab").insert(e).apply(&mut m).unwrap();
        let kind = |m: &Model| match &m.get(id).unwrap().kind {
            ElementKind::Slab(s) => kind_of(m, s),
            _ => unreachable!(),
        };
        assert_eq!(kind(&m), crate::SlabKind::Foundation);
        // a strip under the wall along its edge, its top under the slab
        let mut f =
            crate::footing::Footing::strip(l, DVec2::new(-0.1, -0.1), DVec2::new(4.1, -0.1));
        f.below = 0.15;
        Transaction::new("strip")
            .insert(Element::new("Footing", ElementKind::Footing(f)))
            .apply(&mut m)
            .unwrap();
        assert_eq!(kind(&m), crate::SlabKind::Base);
    }
}

/// A shaft: a vertical hole through every slab and roof between its base
/// (`base_offset` above `level`) and its top (`top_offset` above
/// `top_level`), for a stair well, a lift or a riser. Like Revit's shaft
/// opening, it is one element: move or reshape it and every floor it
/// passes through follows.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Shaft {
    pub level: ElementId,
    /// Its outline in plan, counter-clockwise.
    pub boundary: Vec<DVec2>,
    #[serde(default)]
    pub base_offset: f64,
    /// The level its top is tied to; none (or one that is gone) stops it at
    /// its own level's height above its base.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub top_level: Option<ElementId>,
    #[serde(default)]
    pub top_offset: f64,
    /// A penetration (prestup) through one slab, as PilonDesigner sets it
    /// up: its outline follows its size, its plan shows its mark and label.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub penetration: Option<crate::Penetration>,
}

impl Shaft {
    /// A penetration through slab `slab` (on its own level), `p` its
    /// size, centred on `centre`: from a little under the slab's bottom to
    /// a little over its top.
    pub fn through_slab(slab: &crate::Slab, p: crate::Penetration, centre: DVec2) -> Self {
        let mut s = Self::new(slab.level, p.slab_outline(centre), Some(slab.level));
        s.base_offset = slab.top_offset - slab.thickness - 0.01;
        s.top_offset = slab.top_offset + 0.01;
        s.penetration = Some(p);
        s
    }

    /// Its centre: the middle of its outline.
    pub fn centre(&self) -> DVec2 {
        let n = self.boundary.len().max(1) as f64;
        self.boundary.iter().copied().sum::<DVec2>() / n
    }

    pub fn new(level: ElementId, boundary: Vec<DVec2>, top_level: Option<ElementId>) -> Self {
        let mut boundary = boundary;
        if crate::polygon::signed_area2(&boundary) < 0.0 {
            boundary.reverse();
        }
        Self {
            level,
            boundary,
            base_offset: 0.0,
            top_level,
            top_offset: 0.0,
            penetration: None,
        }
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.boundary.len() < 3 || self.boundary.iter().any(|p| !p.is_finite()) {
            return Err("a shaft needs an outline of at least 3 points".into());
        }
        if crate::polygon::signed_area2(&self.boundary).abs() < 1e-6 {
            return Err("a shaft's outline has no area".into());
        }
        if !(self.base_offset.is_finite() && self.top_offset.is_finite()) {
            return Err("shaft offsets must be numbers".into());
        }
        Ok(())
    }

    /// Absolute heights of its base and its top.
    pub fn span(&self, model: &Model) -> (f64, f64) {
        let own = model.level(self.level);
        let z0 = own.map_or(0.0, |l| l.elevation) + self.base_offset;
        let z1 = match self.top_level.and_then(|t| model.level(t)) {
            Some(t) => t.elevation + self.top_offset,
            None => z0 + own.map_or(3.0, |l| l.height) + self.top_offset,
        };
        (z0, z1.max(z0 + 0.01))
    }
}

/// Holes must each be a polygon of at least 3 finite corners with an area.
pub fn check_holes(holes: &[Vec<DVec2>]) -> Result<(), String> {
    for h in holes {
        if h.len() < 3 || h.iter().any(|p| !p.is_finite()) {
            return Err("a hole needs at least 3 corners".into());
        }
        if crate::polygon::signed_area2(h).abs() < 1e-8 {
            return Err("a hole has no area".into());
        }
    }
    Ok(())
}

/// What is wrong with an outline and its holes, if anything: an outline or
/// hole crossing itself, a hole outside or across the outline, two holes
/// overlapping. `closed` is false for an open path (a railing's), which
/// has no holes. Checked live while an outline is reshaped, so a shape
/// like this is never kept.
pub fn outline_problem(outline: &[DVec2], closed: bool, holes: &[Vec<DVec2>]) -> Option<String> {
    use crate::polygon::{inside, outlines_cross, overlap, self_intersects};
    if self_intersects(outline, closed) {
        return Some("the outline would cross itself".into());
    }
    for (k, h) in holes.iter().enumerate() {
        if self_intersects(h, true) {
            return Some(format!("hole {} would cross itself", k + 1));
        }
        if closed && outlines_cross(h, outline) {
            return Some(format!("hole {} would cross the outline", k + 1));
        }
        if closed && !inside(h, outline) {
            return Some(format!("hole {} would be outside the outline", k + 1));
        }
        if let Some(j) = holes[..k].iter().position(|o| overlap(o, h)) {
            return Some(format!("holes {} and {} would overlap", j + 1, k + 1));
        }
    }
    None
}

/// The slabs and roofs a shaft passes through but doesn't cut because it
/// crosses their edge: it only cuts those whose outline holds it whole.
pub fn shaft_misses(model: &Model, shaft: &Shaft) -> Vec<ElementId> {
    let (b, t) = shaft.span(model);
    model
        .iter()
        .filter(|e| {
            let (outline, z0, z1) = match &e.kind {
                ElementKind::Slab(s) => {
                    let top = s.top(model.level(s.level).map_or(0.0, |l| l.elevation));
                    (s.outline(), top - s.thickness, top)
                }
                ElementKind::Roof(r) => {
                    let base = r.base(model);
                    (
                        r.eave_outline(),
                        base - r.vertical_thickness(),
                        base + r.peak(),
                    )
                }
                _ => return false,
            };
            let through = b < z1 - 1e-6 && t > z0 + 1e-6;
            through
                && crate::polygon::overlap(&shaft.boundary, &outline)
                && !shaft
                    .boundary
                    .iter()
                    .all(|p| crate::polygon::contains(&outline, *p))
        })
        .map(|e| e.id)
        .collect()
}

/// The outlines of the model's shafts passing through the heights `z0..z1`.
fn shafts_through(model: &Model, z0: f64, z1: f64) -> Vec<Vec<DVec2>> {
    model
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::Shaft(s) => {
                let (b, t) = s.span(model);
                (b < z1 - 1e-6 && t > z0 + 1e-6).then(|| s.boundary.clone())
            }
            _ => None,
        })
        .collect()
}

/// Every hole through a slab or roof as built: its own holes, and the
/// shafts passing through it that lie inside its outline. Empty for other
/// elements.
pub fn holes_of(model: &Model, e: &crate::Element) -> Vec<Vec<DVec2>> {
    let (outline, mut holes, z0, z1) = match &e.kind {
        ElementKind::Slab(s) => {
            let top = s.top(model.level(s.level).map_or(0.0, |l| l.elevation));
            (s.outline(), s.holes.clone(), top - s.thickness, top)
        }
        ElementKind::Roof(r) => {
            let base = r.base(model);
            (
                r.eave_outline(),
                r.holes.clone(),
                base - r.vertical_thickness(),
                base + r.peak(),
            )
        }
        _ => return vec![],
    };
    for h in shafts_through(model, z0, z1) {
        if h.iter().all(|p| crate::polygon::contains(&outline, *p)) {
            holes.push(h);
        }
    }
    // a lift's shaft
    for h in crate::lift::holes_through(model, z0, z1) {
        if h.iter().all(|p| crate::polygon::contains(&outline, *p)) {
            holes.push(h);
        }
    }
    // an escalator, and the room over its steps
    if matches!(e.kind, ElementKind::Slab(_)) {
        holes.extend(crate::escalator::holes_in(model, &outline, z0, z1));
    }
    // a sun tunnel's tube through a slab under its roof
    if matches!(e.kind, ElementKind::Slab(_)) {
        holes.extend(crate::roofwindow::tunnel_holes(model, e.id));
    }
    // a dormer's opening in the roof it stands on
    if matches!(e.kind, ElementKind::Roof(_)) {
        holes.extend(crate::dormer::roof_holes(model, e.id));
    }
    holes.retain(|h| h.len() >= 3);
    holes
}

/// The slabs and roofs a shaft cuts.
pub fn cut_by_shaft(model: &Model, shaft: &Shaft) -> Vec<ElementId> {
    model
        .iter()
        .filter(|e| matches!(e.kind, ElementKind::Slab(_) | ElementKind::Roof(_)))
        .filter(|e| holes_of(model, e).iter().any(|h| h == &shaft.boundary))
        .map(|e| e.id)
        .collect()
}

#[cfg(test)]
mod shaft_tests {
    use super::*;
    use crate::{Element, Level, Transaction};

    #[test]
    fn a_shaft_cuts_the_slabs_between_its_levels_and_old_slabs_have_no_holes() {
        let mut model = Model::new();
        let levels: Vec<Element> = [0.0, 3.0, 6.0]
            .iter()
            .map(|z| {
                Element::new(
                    format!("L{z}"),
                    ElementKind::Level(Level {
                        elevation: *z,
                        height: 3.0,
                    }),
                )
            })
            .collect();
        let mut tx = Transaction::new("setup");
        for l in &levels {
            tx = tx.insert(l.clone());
        }
        let outline = crate::polygon::rectangle(DVec2::ZERO, DVec2::new(8.0, 6.0));
        let slabs: Vec<Element> = levels
            .iter()
            .map(|l| {
                Element::new(
                    "Floor",
                    ElementKind::Slab(Slab::new(l.id, outline.clone(), 0.25)),
                )
            })
            .collect();
        for s in &slabs {
            tx = tx.insert(s.clone());
        }
        let well = crate::polygon::rectangle(DVec2::new(1.0, 1.0), DVec2::new(3.0, 4.0));
        let shaft = Shaft::new(levels[0].id, well.clone(), Some(levels[2].id));
        tx = tx.insert(Element::new("Shaft", ElementKind::Shaft(shaft.clone())));
        tx.apply(&mut model).unwrap();
        // the ground slab is under the shaft's base; the floors above are cut
        let cut = cut_by_shaft(&model, &shaft);
        assert_eq!(cut, vec![slabs[1].id, slabs[2].id]);
        // own holes count against the area, and round-trip
        let mut s = Slab::new(levels[0].id, outline.clone(), 0.25);
        s.holes = vec![well.clone()];
        assert!((s.area() - 42.0).abs() < 1e-9);
        let text = serde_json::to_string(&s).unwrap();
        assert_eq!(serde_json::from_str::<Slab>(&text).unwrap(), s);
        let plain = serde_json::to_string(&Slab::new(levels[0].id, outline, 0.25)).unwrap();
        assert!(!plain.contains("holes"));
        assert!(check_holes(&[vec![DVec2::ZERO, DVec2::X]]).is_err());
    }

    #[test]
    fn a_shaft_across_a_slab_edge_is_reported_not_silently_ignored() {
        let mut model = Model::new();
        let level = Element::new(
            "L0",
            ElementKind::Level(Level {
                elevation: 0.0,
                height: 3.0,
            }),
        );
        let upper = Element::new(
            "L1",
            ElementKind::Level(Level {
                elevation: 3.0,
                height: 3.0,
            }),
        );
        let outline = crate::polygon::rectangle(DVec2::ZERO, DVec2::new(8.0, 6.0));
        let floor = Element::new(
            "Floor",
            ElementKind::Slab(Slab::new(upper.id, outline.clone(), 0.25)),
        );
        // half in, half out of the floor above
        let well = crate::polygon::rectangle(DVec2::new(7.0, 1.0), DVec2::new(9.0, 3.0));
        let shaft = Shaft::new(level.id, well, Some(upper.id));
        let tx = Transaction::new("setup")
            .insert(level.clone())
            .insert(upper.clone())
            .insert(floor.clone())
            .insert(Element::new("Shaft", ElementKind::Shaft(shaft.clone())));
        tx.apply(&mut model).unwrap();
        assert!(cut_by_shaft(&model, &shaft).is_empty());
        assert_eq!(shaft_misses(&model, &shaft), vec![floor.id]);
        // moved inside, it cuts and nothing is reported
        let inner = Shaft::new(
            level.id,
            crate::polygon::rectangle(DVec2::new(5.0, 1.0), DVec2::new(6.0, 3.0)),
            Some(upper.id),
        );
        assert!(shaft_misses(&model, &inner).is_empty());
    }

    #[test]
    fn crossing_outlines_and_stray_holes_are_problems() {
        let sq = crate::polygon::rectangle(DVec2::ZERO, DVec2::new(4.0, 4.0));
        let h = |a: f64, b: f64, c: f64, d: f64| {
            crate::polygon::rectangle(DVec2::new(a, b), DVec2::new(c, d))
        };
        assert!(outline_problem(&sq, true, &[h(1.0, 1.0, 2.0, 2.0)]).is_none());
        let bow = vec![
            DVec2::ZERO,
            DVec2::new(4.0, 4.0),
            DVec2::new(4.0, 0.0),
            DVec2::new(0.0, 4.0),
        ];
        assert!(outline_problem(&bow, true, &[])
            .unwrap()
            .contains("cross itself"));
        assert!(outline_problem(&sq, true, &[h(3.0, 1.0, 5.0, 2.0)])
            .unwrap()
            .contains("cross the outline"));
        assert!(outline_problem(&sq, true, &[h(6.0, 1.0, 7.0, 2.0)])
            .unwrap()
            .contains("outside"));
        assert!(
            outline_problem(&sq, true, &[h(1.0, 1.0, 2.0, 2.0), h(1.5, 1.5, 3.0, 3.0)])
                .unwrap()
                .contains("overlap")
        );
    }
}

/// Whether `slab` is a floor/ceiling slab or a foundation slab: as set, or
/// else a slab with no other slab under it (one on the ground, the
/// lowest floor of a basement) is a foundation slab and any other a floor.
pub fn kind_of(model: &Model, slab: &Slab) -> crate::SlabKind {
    if let Some(k) = slab.kind {
        return k;
    }
    let top = |s: &Slab| s.top(model.level(s.level).map_or(0.0, |l| l.elevation));
    let bbox = |s: &Slab| {
        s.boundary.iter().fold(
            (DVec2::splat(f64::INFINITY), DVec2::splat(f64::NEG_INFINITY)),
            |(lo, hi), p| (lo.min(*p), hi.max(*p)),
        )
    };
    let bottom = top(slab) - slab.thickness;
    let (lo, hi) = bbox(slab);
    // plans overlapping by more than a few centimetres
    let under = model.iter().any(|e| match &e.kind {
        crate::ElementKind::Slab(o) if !std::ptr::eq(o, slab) && top(o) < bottom + 1e-3 => {
            let (a, b) = bbox(o);
            let over = hi.min(b) - lo.max(a);
            // a column's steel base plate is no slab to lie on
            over.x > 0.05 && over.y > 0.05 && !crate::baseplate::is_base_plate(model, o)
        }
        _ => false,
    });
    if under {
        return crate::SlabKind::Floor;
    }
    // laid on strip footings (George 2026-11-27): a base slab, which takes
    // a KARI mesh; a slab with no strips under it is a raft
    // (a strip under a wall along the slab's edge counts: its line within
    // half its width of the slab's box)
    let on_strips = model.iter().any(|e| match &e.kind {
        crate::ElementKind::Footing(f) if f.kind == crate::FootingKind::Strip => {
            let (a, b) = f.line(model);
            let m = f.width / 2.0 + 0.01;
            let near =
                |p: DVec2| p.x > lo.x - m && p.x < hi.x + m && p.y > lo.y - m && p.y < hi.y + m;
            f.top(model) < bottom + 1e-3 && (0..=20).any(|i| near(a.lerp(b, i as f64 / 20.0)))
        }
        _ => false,
    });
    if on_strips {
        crate::SlabKind::Base
    } else {
        crate::SlabKind::Foundation
    }
}

#[cfg(test)]
mod slope_tests {
    use crate::transform::Xform;
    use crate::{Element, ElementId, ElementKind, Model, Slab, Transaction};
    use glam::{DVec2, DVec3};

    fn ramp() -> Slab {
        // 4 × 10 m, the first edge along x at y = 0
        let mut s = Slab::new(
            ElementId::new(),
            crate::polygon::rectangle(DVec2::ZERO, DVec2::new(4.0, 10.0)),
            0.2,
        );
        s.make_ccw();
        s
    }

    #[test]
    fn a_slab_slopes_square_to_its_fixed_edge() {
        let mut s = ramp();
        let first = (0..4)
            .find(|i| s.boundary[*i].y.abs() < 1e-9 && s.boundary[(i + 1) % 4].y.abs() < 1e-9)
            .unwrap();
        s.slope_from_edge(first, 5.0);
        // the fixed edge keeps the top offset, the far side 0,5 m higher
        assert!(s.rise_at(DVec2::new(1.0, 0.0)).abs() < 1e-12);
        assert!((s.rise_at(DVec2::new(3.0, 10.0)) - 0.5).abs() < 1e-12);
        assert_eq!(s.top_range(1.0), (1.0, 1.5));
        let (edge, pct) = s.slope_edge().unwrap();
        assert_eq!(edge, first);
        assert!((pct - 5.0).abs() < 1e-9);
        // square to the slope: upright thicker, the top longer than in plan
        let k = (1.0f64 + 0.05 * 0.05).sqrt();
        assert!((s.vertical_thickness() - 0.2 * k).abs() < 1e-12);
        assert!((s.sloped_area() - 40.0 * k).abs() < 1e-9);
        // falling instead
        s.slope_from_edge(first, -5.0);
        assert!((s.rise_at(DVec2::new(0.0, 10.0)) + 0.5).abs() < 1e-12);
        assert!((s.slope_edge().unwrap().1 + 5.0).abs() < 1e-9);
        // 0 is level again, and a level slab is unchanged
        s.slope_from_edge(first, 0.0);
        assert!(s.slope.is_none());
        assert_eq!(s.vertical_thickness(), 0.2);
    }

    #[test]
    fn a_sloped_slab_round_trips_and_older_files_stay_level() {
        let mut s = ramp();
        let text = serde_json::to_string(&s).unwrap();
        assert!(!text.contains("slope"));
        s.slope_from_edge(0, 3.0);
        let text = serde_json::to_string(&s).unwrap();
        assert_eq!(serde_json::from_str::<Slab>(&text).unwrap(), s);
    }

    #[test]
    fn a_moved_or_turned_slab_keeps_its_slope() {
        let mut m = Model::default();
        let level = Element::new(
            "1. NP",
            ElementKind::Level(crate::Level {
                elevation: 0.0,
                height: 3.0,
            }),
        );
        let lid = level.id;
        let mut s = ramp();
        s.level = lid;
        s.slope_from_edge(0, 10.0);
        let e = Element::new("Ramp", ElementKind::Slab(s.clone()));
        let id = e.id;
        Transaction::new("t")
            .insert(level)
            .insert(e)
            .apply(&mut m)
            .unwrap();
        let far = s
            .outline()
            .into_iter()
            .max_by(|a, b| s.rise_at(*a).total_cmp(&s.rise_at(*b)))
            .unwrap();
        let high = s.rise_at(far);
        for t in [
            Xform::Move(DVec3::new(5.0, -2.0, 0.0)),
            Xform::Rotate {
                center: DVec2::new(1.0, 1.0),
                degrees: 90.0,
            },
        ] {
            let Some(Element {
                kind: ElementKind::Slab(moved),
                ..
            }) = crate::transform::transformed(&m, m.get(id).unwrap(), &t)
            else {
                panic!("not moved");
            };
            let p = t.point2(far);
            assert!((moved.rise_at(p) - high).abs() < 1e-9, "{t:?}");
            assert!((moved.slope.unwrap().percent() - 10.0).abs() < 1e-9);
        }
    }

    #[test]
    fn a_wall_base_follows_a_sloped_slab_only_when_switched_on() {
        let mut s = ramp();
        s.slope_from_edge(0, 10.0);
        let mut m = Model::default();
        let level = Element::new(
            "1. NP",
            ElementKind::Level(crate::Level {
                elevation: 0.0,
                height: 3.0,
            }),
        );
        s.level = level.id;
        let slab = Element::new("Ramp", ElementKind::Slab(s.clone()));
        let w = crate::Wall::new(
            level.id,
            DVec2::new(2.0, 0.5),
            DVec2::new(2.0, 9.5),
            0.2,
            3.0,
        );
        let wall = Element::new("Wall", ElementKind::Wall(w.clone()));
        let (sid, wid) = (slab.id, wall.id);
        Transaction::new("t")
            .insert(level)
            .insert(slab)
            .insert(wall)
            .apply(&mut m)
            .unwrap();
        // off: nothing to follow
        assert!(crate::walls::wall_profile(&m, &w).is_none());
        assert_eq!(crate::walls::base_candidates(&m, wid), vec![sid]);
        let mut w = w;
        w.attach_base = vec![sid];
        let p = crate::walls::wall_profile(&m, &w).unwrap();
        assert!(p.faces.is_empty());
        for q in [DVec2::new(2.0, 1.0), DVec2::new(2.0, 9.0)] {
            assert!((p.base_at(q).unwrap() - s.rise_at(q)).abs() < 1e-9);
        }
        // off the slab the base keeps its own height
        assert!(p.base_at(DVec2::new(2.0, 12.0)).is_none());
    }

    #[test]
    fn a_wall_attached_under_a_sloped_slab_follows_its_underside() {
        let mut s = ramp();
        s.top_offset = 3.0;
        s.slope_from_edge(0, 10.0);
        let mut m = Model::default();
        let level = Element::new(
            "1. NP",
            ElementKind::Level(crate::Level {
                elevation: 0.0,
                height: 3.0,
            }),
        );
        s.level = level.id;
        let e = Element::new("Ramp", ElementKind::Slab(s.clone()));
        let id = e.id;
        Transaction::new("t")
            .insert(level)
            .insert(e)
            .apply(&mut m)
            .unwrap();
        let faces = crate::walls::undersides(&m, &[id]);
        for p in [DVec2::new(1.0, 1.0), DVec2::new(2.0, 8.0)] {
            let want = 3.0 + s.rise_at(p) - s.vertical_thickness();
            assert!((faces[0].z(p) - want).abs() < 1e-9);
        }
    }
}
