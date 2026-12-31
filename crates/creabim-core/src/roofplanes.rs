//! A roof put together of its own planes (George 2026-12-21): each slope
//! taken over from the roof's outline and pitch, then lifted, turned or
//! reshaped alone, so one can run on at another height than its
//! neighbour. Where two planes meet at different heights the roof steps,
//! its side upright.
//!
//! The planes cover the overhang too. The roof's outline follows them, so
//! what stands under its edge (gutters, soffits, walls) finds it there.

use crate::members::{offset_polygon, Roof, RoofFace};
use crate::Xform;
use glam::DVec2;

/// Points closer than this in plan are one corner.
const SAME: f64 = 1e-4;
/// The steepest a plane may be, degrees.
pub const MOST: f64 = 80.0;

/// Its slope, degrees from level.
pub fn pitch(f: &RoofFace) -> f64 {
    f.g.length().atan().to_degrees()
}

/// Which way it rises, degrees counter-clockwise from x.
pub fn rises_to(f: &RoofFace) -> f64 {
    f.g.to_angle().to_degrees().rem_euclid(360.0)
}

/// The height of its lowest corner over the roof's base.
pub fn foot(f: &RoofFace) -> f64 {
    f.outline.iter().map(|p| f.z(*p)).fold(f64::MAX, f64::min)
}

fn lowest(f: &RoofFace) -> DVec2 {
    f.outline
        .iter()
        .copied()
        .min_by(|a, b| f.z(*a).total_cmp(&f.z(*b)))
        .unwrap_or_default()
}

fn centre(o: &[DVec2]) -> DVec2 {
    o.iter().copied().sum::<DVec2>() / o.len().max(1) as f64
}

/// `f` sloping `pitch` degrees up towards `to`, its lowest corner staying
/// at its height.
pub fn set_slope(f: &mut RoofFace, pitch: f64, to: f64) {
    let foot = foot(f);
    f.g = DVec2::from_angle(to.to_radians()) * pitch.clamp(0.0, MOST).to_radians().tan();
    f.c = 0.0;
    f.c = foot - f.z(lowest(f));
}

/// `f` lifted so its lowest corner is `z` over the roof's base.
pub fn set_foot(f: &mut RoofFace, z: f64) {
    f.c += z - foot(f);
}

impl Roof {
    /// The roof's slopes made its own planes, as they are now.
    pub fn take_planes(&mut self) {
        if self.planes.is_none() {
            self.planes = Some(self.faces());
        }
    }

    /// The corners of its own planes, each place once, with the height of
    /// the highest plane there over the base.
    pub fn plane_corners(&self) -> Vec<(DVec2, f64)> {
        let mut out: Vec<(DVec2, f64)> = vec![];
        for f in self.planes.iter().flatten() {
            for p in &f.outline {
                let z = f.z(*p);
                match out.iter_mut().find(|(q, _)| q.distance(*p) < SAME) {
                    Some(x) => x.1 = x.1.max(z),
                    None => out.push((*p, z)),
                }
            }
        }
        out
    }

    /// Corner `i` of [`Roof::plane_corners`] put at `to`, in every plane
    /// that has it; the planes stay as steep and as high as they are.
    pub fn move_plane_corner(&mut self, i: usize, to: DVec2) {
        let Some((at, _)) = self.plane_corners().get(i).copied() else {
            return;
        };
        for p in self
            .planes
            .iter_mut()
            .flatten()
            .flat_map(|f| &mut f.outline)
        {
            if p.distance(at) < SAME {
                *p = to;
            }
        }
        self.follow_planes();
    }

    /// Plane `i` cut in two through its middle, down its slope or across
    /// it.
    pub fn split_plane(&mut self, i: usize, across: bool) -> bool {
        let Some(planes) = self.planes.as_mut() else {
            return false;
        };
        let Some(f) = planes.get(i).cloned() else {
            return false;
        };
        let up = if f.g.length() > 1e-9 {
            f.g.normalize()
        } else {
            // a level one along its longest side
            let n = f.outline.len();
            (0..n)
                .map(|i| f.outline[(i + 1) % n] - f.outline[i])
                .max_by(|a, b| a.length().total_cmp(&b.length()))
                .unwrap_or(DVec2::X)
                .normalize_or(DVec2::X)
                .perp()
        };
        let d = if across { up.perp() } else { up };
        let (lo, hi) = f
            .outline
            .iter()
            .map(|p| d.perp_dot(*p))
            .fold((f64::MAX, f64::MIN), |(a, b), v| (a.min(v), b.max(v)));
        let mid = (lo + hi) / 2.0;
        let rings = crate::split::split_ring(&f.outline, &|p| d.perp_dot(p) - mid, &|p| d.dot(p));
        if rings.len() < 2 {
            return false;
        }
        // the neighbours along the cut get its ends as corners too, so
        // dragging one takes them along
        let ends: Vec<DVec2> = rings
            .iter()
            .flatten()
            .copied()
            .filter(|p| !f.outline.iter().any(|q| q.distance(*p) < SAME))
            .collect();
        let new: Vec<RoofFace> = rings
            .into_iter()
            .map(|outline| RoofFace {
                outline,
                ..f.clone()
            })
            .collect();
        planes.splice(i..=i, new);
        for g in planes.iter_mut() {
            for p in &ends {
                put_on(&mut g.outline, *p);
            }
        }
        true
    }

    /// Plane `i` taken away; the last one stays.
    pub fn remove_plane(&mut self, i: usize) -> bool {
        let gone = match &mut self.planes {
            Some(p) if p.len() > 1 && i < p.len() => {
                p.remove(i);
                true
            }
            _ => false,
        };
        if gone {
            self.follow_planes();
        }
        gone
    }

    /// The corners neighbouring planes share moved to where the planes
    /// really meet, so the steps between them close: a corner of two
    /// planes along the roof's edge it is on, one of three where all three
    /// meet. Those of planes that never meet there (parallel ones, one
    /// over another) stay; so does one that would move further than
    /// `most`.
    pub fn meet_planes(&mut self, most: f64) -> bool {
        let Some(planes) = self.planes.clone() else {
            return false;
        };
        let mut moves: Vec<(DVec2, DVec2)> = vec![];
        for (at, _) in self.plane_corners() {
            let mut here: Vec<(DVec2, f64)> = vec![];
            let mut rim: Vec<DVec2> = vec![];
            for f in &planes {
                let n = f.outline.len();
                for i in (0..n).filter(|i| f.outline[*i].distance(at) < SAME) {
                    if !here
                        .iter()
                        .any(|(g, c)| g.distance(f.g) < 1e-9 && (c - f.c).abs() < 1e-9)
                    {
                        here.push((f.g, f.c));
                    }
                    for j in [(i + 1) % n, (i + n - 1) % n] {
                        let q = f.outline[j];
                        if !shared(&planes, at, q) {
                            rim.push((q - at).normalize_or_zero());
                        }
                    }
                }
            }
            // where two planes are level: (g1 − g2)·p = c2 − c1
            let level = |a: &(DVec2, f64), b: &(DVec2, f64)| (a.0 - b.0, b.1 - a.1);
            let lines: Vec<(DVec2, f64)> = match (&here[..], rim.first()) {
                ([a, b], Some(d)) => vec![level(a, b), (d.perp(), d.perp().dot(at))],
                ([a, b, c], _) => vec![level(a, b), level(b, c)],
                _ => continue,
            };
            let ((n, k), (m, l)) = (lines[0], lines[1]);
            let det = n.perp_dot(m);
            if det.abs() < 1e-6 {
                continue;
            }
            let to = DVec2::new(k * m.y - l * n.y, n.x * l - m.x * k) / det;
            if to.distance(at) > 1e-6 && to.distance(at) <= most {
                moves.push((at, to));
            }
        }
        if moves.is_empty() {
            return false;
        }
        for p in self
            .planes
            .iter_mut()
            .flatten()
            .flat_map(|f| &mut f.outline)
        {
            if let Some((_, to)) = moves.iter().find(|(at, _)| at.distance(*p) < SAME) {
                *p = *to;
            }
        }
        self.follow_planes();
        true
    }

    /// The outline round its own planes, counter-clockwise; none when they
    /// don't lie side by side as one piece.
    pub fn planes_outline(&self) -> Option<Vec<DVec2>> {
        let planes = self.planes.as_ref()?;
        let mut edges: Vec<(DVec2, DVec2)> = vec![];
        for f in planes {
            let ccw = crate::polygon::signed_area2(&f.outline) > 0.0;
            let n = f.outline.len();
            for i in 0..n {
                let (a, b) = (f.outline[i], f.outline[(i + 1) % n]);
                // cut where another plane has a corner along it
                let mut on: Vec<(f64, DVec2)> = planes
                    .iter()
                    .flat_map(|g| &g.outline)
                    .filter_map(|p| {
                        let d = b - a;
                        let t = (*p - a).dot(d) / d.length_squared().max(1e-18);
                        (t > 0.0 && t < 1.0 && p.distance(a + d * t) < SAME).then_some((t, *p))
                    })
                    .collect();
                on.sort_by(|x, y| x.0.total_cmp(&y.0));
                let mut from = a;
                for p in on.into_iter().map(|x| x.1).chain([b]) {
                    if p.distance(from) >= SAME {
                        edges.push(if ccw { (from, p) } else { (p, from) });
                        from = p;
                    }
                }
            }
        }
        let twin = |a: DVec2, b: DVec2, e: &[(DVec2, DVec2)]| {
            e.iter()
                .any(|(p, q)| p.distance(b) < SAME && q.distance(a) < SAME)
        };
        let mut rim: Vec<(DVec2, DVec2)> = edges
            .iter()
            .copied()
            .filter(|(a, b)| !twin(*a, *b, &edges))
            .collect();
        let (first, mut at) = rim.pop()?;
        let mut out = vec![first];
        while at.distance(first) >= SAME {
            let i = rim.iter().position(|(a, _)| a.distance(at) < SAME)?;
            out.push(at);
            at = rim.swap_remove(i).1;
        }
        if !rim.is_empty() || out.len() < 3 {
            return None;
        }
        // corners in line are none
        let n = out.len();
        Some(
            (0..n)
                .filter(|&i| {
                    let (a, b, c) = (out[(i + n - 1) % n], out[i], out[(i + 1) % n]);
                    (b - a)
                        .normalize_or_zero()
                        .perp_dot((c - b).normalize_or_zero())
                        .abs()
                        > 1e-6
                })
                .map(|i| out[i])
                .collect(),
        )
    }

    /// The roof's outline as its planes have it now: the wall plate stays
    /// the overhang in from their edge.
    pub fn follow_planes(&mut self) {
        let Some(rim) = self.planes_outline() else {
            return;
        };
        let now = self.eave_outline();
        let same = now.len() == rim.len()
            && rim
                .iter()
                .all(|p| now.iter().any(|q| q.distance(*p) < SAME));
        if same {
            return;
        }
        if rim.len() != self.boundary.len() {
            // its edges are others now
            self.slopes.clear();
            self.layer_edges.clear();
            self.butts.clear();
            self.edge = 0;
        }
        self.boundary = offset_polygon(&rim, -self.overhang);
    }

    /// Its own planes taken where `t` takes the roof.
    pub(crate) fn transform_planes(&mut self, t: &Xform) {
        let o = t.point2(DVec2::ZERO);
        let (x, y) = (t.point2(DVec2::X) - o, t.point2(DVec2::Y) - o);
        let det = x.perp_dot(y);
        if det.abs() < 1e-12 {
            return;
        }
        // heights grow with it as much as it does in plan: the slopes stay
        let k = det.abs().sqrt();
        for f in self.planes.iter_mut().flatten() {
            let g = DVec2::new(y.y * f.g.x - x.y * f.g.y, x.x * f.g.y - y.x * f.g.x) / det * k;
            f.c = k * f.c - g.dot(o);
            f.g = g;
            for p in &mut f.outline {
                *p = t.point2(*p);
            }
            if det < 0.0 {
                f.outline.reverse();
            }
        }
    }
}

/// Do two of `planes` have the edge from `a` to `b`?
fn shared(planes: &[RoofFace], a: DVec2, b: DVec2) -> bool {
    planes
        .iter()
        .filter(|f| {
            let n = f.outline.len();
            (0..n).any(|i| {
                let (p, q) = (f.outline[i], f.outline[(i + 1) % n]);
                (p.distance(a) < SAME && q.distance(b) < SAME)
                    || (p.distance(b) < SAME && q.distance(a) < SAME)
            })
        })
        .count()
        > 1
}

/// `p` made a corner of `o` where it lies on one of its sides.
fn put_on(o: &mut Vec<DVec2>, p: DVec2) {
    if o.iter().any(|q| q.distance(p) < SAME) {
        return;
    }
    let n = o.len();
    let side = (0..n).find(|&i| {
        let (a, d) = (o[i], o[(i + 1) % n] - o[i]);
        let t = ((p - a).dot(d) / d.length_squared().max(1e-18)).clamp(0.0, 1.0);
        p.distance(a + d * t) < SAME
    });
    if let Some(i) = side {
        o.insert(i + 1, p);
    }
}

/// Are a roof's own planes ones it can have?
pub fn validate(r: &Roof) -> Result<(), String> {
    let Some(planes) = &r.planes else {
        return Ok(());
    };
    if planes.is_empty() {
        return Err("a roof needs a plane".into());
    }
    for f in planes {
        if f.outline.len() < 3
            || f.outline.iter().any(|p| !p.is_finite())
            || crate::polygon::signed_area2(&f.outline).abs() < 1e-4
        {
            return Err("a roof plane needs an outline of some area".into());
        }
        if !f.g.is_finite() || !f.c.is_finite() || pitch(f) > MOST + 1e-6 {
            return Err("a roof plane is too steep".into());
        }
    }
    Ok(())
}

/// Where plane `i`'s own height grip stands: its middle.
pub fn middle(f: &RoofFace) -> (DVec2, f64) {
    let c = centre(&f.outline);
    (c, f.z(c))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::members::RoofShape;
    use crate::ElementId;

    fn gable() -> Roof {
        let o = vec![
            DVec2::ZERO,
            DVec2::new(10.0, 0.0),
            DVec2::new(10.0, 8.0),
            DVec2::new(0.0, 8.0),
        ];
        let mut r = Roof::new(ElementId::new(), o, RoofShape::Gable);
        r.pitch = 45.0;
        r
    }

    #[test]
    fn planes_taken_over_are_the_same_roof() {
        let mut r = gable();
        let was = r.clone();
        r.take_planes();
        assert_eq!(r.faces(), was.faces());
        assert_eq!(r.edges(), was.edges());
        let rim = r.planes_outline().unwrap();
        assert_eq!(rim.len(), 4);
        r.follow_planes();
        assert_eq!(r.boundary, was.boundary);
        assert!((r.slope_area() - was.slope_area()).abs() < 1e-9);
    }

    #[test]
    fn half_a_slope_runs_on_at_another_height() {
        let mut r = gable();
        r.take_planes();
        assert!(r.split_plane(0, false));
        let planes = r.planes.as_mut().unwrap();
        assert_eq!(planes.len(), 3);
        // the other slope has the cut's end on its ridge too
        assert_eq!(planes[2].outline.len(), 5);
        let z = foot(&planes[1]);
        set_foot(&mut planes[1], z + 0.6);
        let c = middle(&planes[1]).0;
        let step = r.underside_at(c) - was_at(&gable(), c);
        assert!((step - 0.6).abs() < 1e-9);
        // the outline is what it was; an edge for each height at the step
        assert_eq!(r.planes_outline().unwrap().len(), 4);
        assert!(r.edges().len() > gable().edges().len() + 1);
    }

    fn was_at(r: &Roof, p: DVec2) -> f64 {
        r.underside_at(p)
    }

    #[test]
    fn a_steeper_slope_meets_the_other_along_a_new_ridge() {
        let mut r = gable();
        r.take_planes();
        let planes = r.planes.as_mut().unwrap();
        let to = rises_to(&planes[0]);
        set_slope(&mut planes[0], 60.0, to);
        assert!((pitch(&planes[0]) - 60.0).abs() < 1e-9);
        assert!(r.meet_planes(5.0));
        // both slopes as high along the ridge
        let [a, b] = &r.planes.as_ref().unwrap()[..] else {
            panic!()
        };
        let ridge: Vec<DVec2> = a
            .outline
            .iter()
            .copied()
            .filter(|p| b.outline.iter().any(|q| q.distance(*p) < 1e-6))
            .collect();
        assert_eq!(ridge.len(), 2);
        for p in ridge {
            assert!((a.z(p) - b.z(p)).abs() < 1e-9);
        }
        // 9 m between the eaves: x·tan 60° = (9 − x)·tan 45°
        let x = 9.0 / (1.0 + 60f64.to_radians().tan());
        let deep = a.outline.iter().map(|p| p.y).fold(f64::MIN, f64::max)
            - a.outline.iter().map(|p| p.y).fold(f64::MAX, f64::min);
        assert!((deep - x).abs() < 1e-9 || (deep - 9.0 + x).abs() < 1e-9);
    }

    #[test]
    fn a_moved_corner_takes_the_outline_along_and_a_turn_the_planes() {
        let mut r = gable();
        r.take_planes();
        let i = r
            .plane_corners()
            .iter()
            .position(|(p, _)| p.distance(DVec2::new(10.5, -0.5)) < 1e-6)
            .unwrap();
        r.move_plane_corner(i, DVec2::new(12.0, -0.5));
        assert!(r
            .eave_outline()
            .iter()
            .any(|p| p.distance(DVec2::new(12.0, -0.5)) < 1e-6));
        let at = middle(&r.planes.as_ref().unwrap()[0]);
        let t = Xform::Rotate {
            center: DVec2::new(3.0, 1.0),
            degrees: 90.0,
        };
        r.transform_planes(&t);
        let now = middle(&r.planes.as_ref().unwrap()[0]);
        assert!(now.0.distance(t.point2(at.0)) < 1e-9 && (now.1 - at.1).abs() < 1e-9);
        assert!((pitch(&r.planes.as_ref().unwrap()[0]) - 45.0).abs() < 1e-9);
    }
}
