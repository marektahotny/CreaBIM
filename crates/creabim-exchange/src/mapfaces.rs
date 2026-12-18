//! The areas a map package's cadastre lines close, the map's edge taken
//! as a line too (George 2026-12-17: the long profile left the road's
//! parcel empty). Pilon Map Downloader cuts the parcels at the map's edge
//! and draws their boundaries as pieces from node to node, so a parcel
//! running off the map (a road) has no closed boundary of its own: its
//! boundary pieces end on the edge. Here the pieces are joined, the
//! edge closes what they leave open, and every area they bound comes out
//! as one ring.

use glam::DVec2;
use std::collections::HashMap;

/// How near two ends must be to be one point, and an end to the map's
/// edge to lie on it, metres.
const TOL: f64 = 0.005;

/// The areas (rings, counter-clockwise) that `lines` close with the map's
/// edge: the convex hull of `all` (every point the map draws; its contour
/// lines reach the edge all round). Lines ending off the edge just stick
/// into an area. Areas under 0,5 m² are left out.
pub fn faces(lines: &[Vec<DVec2>], all: &[DVec2]) -> Vec<Vec<DVec2>> {
    let mut g = Graph::default();
    for l in lines {
        for w in l.windows(2) {
            let (a, b) = (g.node(w[0]), g.node(w[1]));
            g.edge(a, b);
        }
    }
    // the map's edge, through the ends that lie on it
    let hull = convex_hull(all);
    if hull.len() >= 3 {
        let ends: Vec<DVec2> = (0..g.pts.len())
            .filter(|&i| g.adj[i].len() == 1)
            .map(|i| g.pts[i])
            .collect();
        let n = hull.len();
        let mut ring: Vec<DVec2> = vec![];
        for i in 0..n {
            let (a, b) = (hull[i], hull[(i + 1) % n]);
            ring.push(a);
            let d = b - a;
            let len2 = d.length_squared();
            if len2 < TOL * TOL {
                continue;
            }
            let mut on: Vec<(f64, DVec2)> = ends
                .iter()
                .filter_map(|&p| {
                    let t = (p - a).dot(d) / len2;
                    let off = (a + d * t.clamp(0.0, 1.0) - p).length();
                    (off <= TOL && t > 0.0 && t < 1.0).then_some((t, p))
                })
                .collect();
            on.sort_by(|x, y| x.0.total_cmp(&y.0));
            ring.extend(on.into_iter().map(|(_, p)| p));
        }
        // one point where the edge passes an end very near a corner
        let mut idx: Vec<usize> = ring.iter().map(|&p| g.node(p)).collect();
        idx.dedup();
        while idx.len() > 1 && idx.first() == idx.last() {
            idx.pop();
        }
        for k in 0..idx.len() {
            g.edge(idx[k], idx[(k + 1) % idx.len()]);
        }
    }
    g.faces()
}

#[derive(Default)]
struct Graph {
    pts: Vec<DVec2>,
    adj: Vec<Vec<usize>>,
    at: HashMap<(i64, i64), usize>,
}

impl Graph {
    /// The node at `p`: one already there within [`TOL`], else a new one.
    fn node(&mut self, p: DVec2) -> usize {
        let cell = |v: f64| (v / TOL).floor() as i64;
        let (cx, cy) = (cell(p.x), cell(p.y));
        for dx in -1..=1 {
            for dy in -1..=1 {
                if let Some(&i) = self.at.get(&(cx + dx, cy + dy)) {
                    if (self.pts[i] - p).length() <= TOL {
                        return i;
                    }
                }
            }
        }
        let i = self.pts.len();
        self.pts.push(p);
        self.adj.push(vec![]);
        self.at.insert((cx, cy), i);
        i
    }

    fn edge(&mut self, a: usize, b: usize) {
        if a == b || self.adj[a].contains(&b) {
            return;
        }
        self.adj[a].push(b);
        self.adj[b].push(a);
    }

    /// The bounded areas: walking each side of each edge, at every node
    /// turning to the next edge clockwise, goes round an area
    /// counter-clockwise (or round a whole group of lines from outside,
    /// clockwise, which is left out).
    fn faces(&self) -> Vec<Vec<DVec2>> {
        // each node's neighbours by angle
        let sorted: Vec<Vec<usize>> = (0..self.pts.len())
            .map(|v| {
                let mut n = self.adj[v].clone();
                let ang = |w: &usize| {
                    let d = self.pts[*w] - self.pts[v];
                    d.y.atan2(d.x)
                };
                n.sort_by(|a, b| ang(a).total_cmp(&ang(b)));
                n
            })
            .collect();
        let mut used: std::collections::HashSet<(usize, usize)> = Default::default();
        let mut out = vec![];
        for u in 0..self.pts.len() {
            for &v in &self.adj[u] {
                if used.contains(&(u, v)) {
                    continue;
                }
                let mut ring = vec![];
                let (mut a, mut b) = (u, v);
                let mut guard = 0;
                while used.insert((a, b)) && guard < 100_000 {
                    guard += 1;
                    ring.push(self.pts[a]);
                    // at b, the edge next clockwise from the one back to a
                    let around = &sorted[b];
                    let k = around.iter().position(|&w| w == a).unwrap_or(0);
                    let next = around[(k + around.len() - 1) % around.len()];
                    (a, b) = (b, next);
                }
                if signed_area(&ring) > 0.5 {
                    out.push(ring);
                }
            }
        }
        out
    }
}

fn signed_area(r: &[DVec2]) -> f64 {
    let n = r.len();
    (0..n).map(|i| r[i].perp_dot(r[(i + 1) % n])).sum::<f64>() / 2.0
}

/// Convex hull, counter-clockwise (Andrew's monotone chain).
fn convex_hull(pts: &[DVec2]) -> Vec<DVec2> {
    let mut p: Vec<DVec2> = pts.iter().copied().filter(|v| v.is_finite()).collect();
    p.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
    p.dedup();
    if p.len() < 3 {
        return p;
    }
    let cross = |o: DVec2, a: DVec2, b: DVec2| (a - o).perp_dot(b - o);
    let mut lower: Vec<DVec2> = vec![];
    for &q in &p {
        while lower.len() >= 2 && cross(lower[lower.len() - 2], lower[lower.len() - 1], q) <= 0.0 {
            lower.pop();
        }
        lower.push(q);
    }
    let mut upper: Vec<DVec2> = vec![];
    for &q in p.iter().rev() {
        while upper.len() >= 2 && cross(upper[upper.len() - 2], upper[upper.len() - 1], q) <= 0.0 {
            upper.pop();
        }
        upper.push(q);
    }
    lower.pop();
    upper.pop();
    lower.extend(upper);
    lower
}

/// A point well inside ring `r`, away from its sides: where to ask the
/// cadastre which parcel the area is (its answer is unsure on a boundary).
pub fn inner_point(r: &[DVec2]) -> Option<DVec2> {
    let (mut lo, mut hi) = (DVec2::splat(f64::INFINITY), DVec2::splat(f64::NEG_INFINITY));
    for p in r {
        lo = lo.min(*p);
        hi = hi.max(*p);
    }
    let n = r.len();
    let clear = |p: DVec2| {
        (0..n)
            .map(|i| {
                let (a, b) = (r[i], r[(i + 1) % n]);
                let d = b - a;
                let t = ((p - a).dot(d) / d.length_squared().max(1e-12)).clamp(0.0, 1.0);
                (a + d * t - p).length()
            })
            .fold(f64::INFINITY, f64::min)
    };
    let steps = 40;
    let mut best: Option<(f64, DVec2)> = None;
    for i in 0..=steps {
        for j in 0..=steps {
            let p = lo + (hi - lo) * DVec2::new(i as f64 / steps as f64, j as f64 / steps as f64);
            if !crate::kataster::ring_holds(r, p) {
                continue;
            }
            let c = clear(p);
            if best.is_none_or(|(b, _)| c > b) {
                best = Some((c, p));
            }
        }
    }
    best.map(|(_, p)| p)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(x: f64, y: f64) -> DVec2 {
        DVec2::new(x, y)
    }

    #[test]
    fn the_maps_edge_closes_a_road_cut_by_it() {
        // a 100 × 60 map; a plot 20..40 × 20..50 and a road 0..10 m high
        // across the whole map, both drawn as pieces from node to node
        let lines = vec![
            vec![v(0.0, 10.0), v(20.0, 10.0)],
            vec![v(20.0, 10.0), v(40.0, 10.0)],
            vec![v(40.0, 10.0), v(100.0, 10.0)],
            vec![v(20.0, 10.0), v(20.0, 50.0), v(40.0, 50.0), v(40.0, 10.0)],
        ];
        let edge = [v(0.0, 0.0), v(100.0, 0.0), v(100.0, 60.0), v(0.0, 60.0)];
        let f = faces(&lines, &edge);
        let area = |r: &Vec<DVec2>| signed_area(r);
        let mut a: Vec<f64> = f.iter().map(area).collect();
        a.sort_by(f64::total_cmp);
        // plot 20 × 40, road 100 × 10, the rest of the map 6000 − 1000 − 800
        assert_eq!(a, [800.0, 1000.0, 4200.0]);
        let road = f.iter().find(|r| area(r) == 1000.0).unwrap();
        assert!(crate::kataster::ring_holds(road, v(50.0, 5.0)));
        let p = inner_point(road).unwrap();
        assert!((p.y - 5.0).abs() < 0.5, "{p}");
    }
}
