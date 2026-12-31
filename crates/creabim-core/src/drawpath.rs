//! The ways a line of walls or an outline is drawn: straight pieces, arcs
//! (by three points, about a centre, going on tangent, touching two
//! lines), whole shapes (a rectangle, a turned one, a circle, an ellipse,
//! a smooth curve) and walls along lines already drafted. Every way ends
//! in a [`DrawnPath`]: points joined by lines and arcs, which walls stand
//! along and slabs take as their outline. No interface here: what a click
//! does is in the app (drawways.rs).
//!
//! The arc constructions (tangent, two tangents and a point, a wall
//! between two lines) follow Lapin BIM's ui/src/viewport/arc.ts and
//! ui/src/modules/architecture/wallShapes.tsx, used under the MIT License:
//! Copyright (c) 2026 Ciuntuc BIM Studio S.R.L. Permission is granted,
//! free of charge, to deal in that software without restriction, provided
//! this notice is kept; it is provided "as is", without warranty of any
//! kind.

use crate::sketch::{bulge_through, Curve};
use glam::DVec2;
use std::f64::consts::{PI, TAU};

/// How far the arcs an ellipse or a smooth curve is made of may stray
/// from it, metres.
pub const TOLERANCE: f64 = 0.001;

/// The same for walls, in metres: a wall is one element an arc, so they
/// follow it in fewer, longer pieces.
pub const WALL_TOLERANCE: f64 = 0.005;

/// Two points nearer than this are one, metres.
const SAME: f64 = 1e-6;

/// A bulge past this is an arc all but closed on itself: no way to tell
/// which way it runs.
const WILD: f64 = 50.0;

/// Points joined by lines and arcs.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DrawnPath {
    pub points: Vec<DVec2>,
    /// How each piece bends, as a bulge (0 is straight): piece `i` runs
    /// from point `i` to the next, the last of a closed path back to the
    /// first.
    pub bulges: Vec<f64>,
    pub closed: bool,
}

impl DrawnPath {
    pub fn open(points: Vec<DVec2>, bulges: Vec<f64>) -> Self {
        DrawnPath {
            points,
            bulges,
            closed: false,
        }
    }

    /// One piece from `a` to `b`.
    pub fn piece(a: DVec2, b: DVec2, bulge: f64) -> Self {
        Self::open(vec![a, b], vec![bulge])
    }

    /// A closed ring of straight sides.
    fn ring(points: Vec<DVec2>) -> Self {
        DrawnPath {
            bulges: vec![0.0; points.len()],
            points,
            closed: true,
        }
    }

    /// Its pieces: from, to and bulge.
    pub fn pieces(&self) -> Vec<(DVec2, DVec2, f64)> {
        let n = self.points.len();
        let count = match (n, self.closed) {
            (0 | 1, _) => 0,
            (_, true) => n,
            (_, false) => n - 1,
        };
        (0..count)
            .map(|i| {
                (
                    self.points[i],
                    self.points[(i + 1) % n],
                    self.bulges.get(i).copied().unwrap_or(0.0),
                )
            })
            .collect()
    }

    /// The path as short straight pieces, for its ghost; a closed one
    /// ends where it starts.
    pub fn line(&self) -> Vec<DVec2> {
        let mut out: Vec<DVec2> = self.points.first().copied().into_iter().collect();
        for (a, b, k) in self.pieces() {
            out.extend(Curve::arc(a, b, k).points().into_iter().skip(1));
        }
        out
    }

    /// The path the other way round.
    pub fn reversed(&self) -> Self {
        let n = self.points.len();
        let mut bulges: Vec<f64> = (0..self.pieces().len())
            .map(|i| -self.bulges.get(i).copied().unwrap_or(0.0))
            .collect();
        bulges.reverse();
        let mut points = self.points.clone();
        points.reverse();
        if self.closed && n > 0 {
            // the piece closing the path back stays the last one
            bulges.rotate_left(1);
        }
        DrawnPath {
            points,
            bulges,
            closed: self.closed,
        }
    }

    /// A closed path turned to run anticlockwise, so that what is drawn to
    /// the right of it is outside.
    pub fn anticlockwise(self) -> Self {
        if self.closed && crate::polygon::signed_area2(&self.line()) < 0.0 {
            self.reversed()
        } else {
            self
        }
    }
}

/// The bulge of the arc leaving `a` along `dir` and ending at `b`; 0 when
/// `b` lies straight ahead, none when it lies straight behind.
pub fn tangent_bulge(a: DVec2, dir: DVec2, b: DVec2) -> Option<f64> {
    let chord = b - a;
    if chord.length() < SAME || dir.length() < 1e-9 {
        return None;
    }
    // the arc turns through twice the angle between its tangent and chord
    let k = (dir.angle_to(chord) / 2.0).tan();
    (k.is_finite() && k.abs() <= WILD).then_some(if k.abs() < 1e-9 { 0.0 } else { k })
}

/// The direction a piece leaves its end in.
pub fn end_direction(a: DVec2, b: DVec2, bulge: f64) -> DVec2 {
    // its chord, turned on by half the arc's sweep
    DVec2::from_angle(2.0 * bulge.atan()).rotate((b - a).normalize_or_zero())
}

/// The arc about `centre` from `start` towards `p`, to the point of the
/// circle on the way to `p`: its end and its bulge, anticlockwise when
/// `ccw`. None when `p` is on the start's own radius (a whole circle).
pub fn centre_arc(centre: DVec2, start: DVec2, p: DVec2, ccw: bool) -> Option<(DVec2, f64)> {
    let r = centre.distance(start);
    if r < SAME || centre.distance(p) < SAME {
        return None;
    }
    let (a0, a1) = ((start - centre).to_angle(), (p - centre).to_angle());
    let sweep = if ccw {
        (a1 - a0).rem_euclid(TAU)
    } else {
        -(a0 - a1).rem_euclid(TAU)
    };
    if sweep.abs() < 1e-4 || TAU - sweep.abs() < 1e-4 {
        return None;
    }
    let end = centre + DVec2::from_angle(a1) * r;
    Some((end, (sweep / 4.0).tan())).filter(|(_, k)| k.abs() <= WILD)
}

/// The bulge of an arc of `radius` from `a` to `b`, the shorter one, on
/// the side of the line between them `towards` is; none when the ends are
/// too far apart for it.
pub fn radius_bulge(a: DVec2, b: DVec2, radius: f64, towards: DVec2) -> Option<f64> {
    let half = a.distance(b) / 2.0;
    if half < SAME || radius < half - 1e-9 {
        return None;
    }
    let k = ((half / radius).min(1.0).asin() / 2.0).tan();
    // an anticlockwise arc bulges to the right of a → b
    let right = (b - a).perp_dot(towards - a) < 0.0;
    Some(if right { k } else { -k })
}

/// A whole circle as `n` arcs, anticlockwise from `p`.
pub fn circle(centre: DVec2, p: DVec2, n: usize) -> Option<DrawnPath> {
    let v = p - centre;
    if v.length() < SAME || n < 2 {
        return None;
    }
    let step = TAU / n as f64;
    Some(DrawnPath {
        points: (0..n)
            .map(|i| centre + DVec2::from_angle(step * i as f64).rotate(v))
            .collect(),
        bulges: vec![(step / 4.0).tan(); n],
        closed: true,
    })
}

/// The rectangle between two opposite corners, square to the axes.
pub fn rectangle(a: DVec2, b: DVec2) -> Option<DrawnPath> {
    let d = (b - a).abs();
    (d.min_element() > SAME).then(|| {
        let (lo, hi) = (a.min(b), a.max(b));
        DrawnPath::ring(vec![lo, DVec2::new(hi.x, lo.y), hi, DVec2::new(lo.x, hi.y)])
    })
}

/// The rectangle whose first side runs from `a` to `b` and which reaches
/// as far across from it as `p` lies.
pub fn turned_rectangle(a: DVec2, b: DVec2, p: DVec2) -> Option<DrawnPath> {
    let n = (b - a).normalize_or_zero().perp();
    let across = n * (p - a).dot(n);
    (a.distance(b) > SAME && across.length() > SAME)
        .then(|| DrawnPath::ring(vec![a, b, b + across, a + across]).anticlockwise())
}

/// The ellipse about `centre` with one semi-axis to `a` and the other as
/// long as `p` lies across from it, made of arcs.
pub fn ellipse(centre: DVec2, a: DVec2, p: DVec2, tolerance: f64) -> Option<DrawnPath> {
    let u = a - centre;
    let n = u.normalize_or_zero().perp();
    let v = n * (p - centre).dot(n).abs();
    if u.length() < SAME || v.length() < SAME {
        return None;
    }
    let at = |t: f64| {
        let (s, c) = (t * TAU).sin_cos();
        (centre + u * c + v * s, v * c - u * s)
    };
    // a quarter, mirrored about both axes, so it stays even about them
    let mut quarter = DrawnPath {
        closed: false,
        points: vec![at(0.0).0],
        bulges: vec![],
    };
    fit(&|t| at(t / 4.0), tolerance, &mut quarter);
    let mirror = |q: &DrawnPath, axis: DVec2| {
        let axis = axis.normalize_or_zero();
        let points: Vec<DVec2> = q
            .points
            .iter()
            .map(|p| {
                let d = *p - centre;
                centre + axis * (2.0 * d.dot(axis)) - d
            })
            .collect();
        // seen in a mirror it runs the other way round; run back, the same
        DrawnPath {
            closed: false,
            points: points.into_iter().rev().collect(),
            bulges: q.bulges.iter().rev().copied().collect(),
        }
    };
    let second = mirror(&quarter, v);
    let third = mirror(&second, u);
    let fourth = mirror(&third, v);
    let mut path = DrawnPath {
        closed: true,
        points: vec![at(0.0).0],
        bulges: vec![],
    };
    for q in [quarter, second, third, fourth] {
        path.points.extend(&q.points[1..]);
        path.bulges.extend(q.bulges);
    }
    path.points.pop();
    Some(path)
}

/// The smooth curve through `pts` (centripetal Catmull-Rom, as a drafted
/// curve runs), made of arcs; closed when the last point is the first.
/// Two points make a straight piece.
pub fn spline(pts: &[DVec2], tolerance: f64) -> Option<DrawnPath> {
    let mut p = pts.to_vec();
    p.dedup_by(|a, b| a.distance(*b) < SAME);
    let closed = p.len() > 3 && p[0].distance(p[p.len() - 1]) < SAME;
    if closed {
        p.pop();
    }
    let n = p.len();
    if n < 2 {
        return None;
    }
    if n == 2 {
        return Some(DrawnPath::piece(p[0], p[1], 0.0));
    }
    let knot = |i: isize| -> DVec2 {
        if closed {
            p[i.rem_euclid(n as isize) as usize]
        } else if i < 0 {
            p[0] * 2.0 - p[1]
        } else if i as usize >= n {
            p[n - 1] * 2.0 - p[n - 2]
        } else {
            p[i as usize]
        }
    };
    let mut path = DrawnPath {
        closed,
        points: vec![p[0]],
        bulges: vec![],
    };
    for k in 0..(if closed { n } else { n - 1 }) as isize {
        let (p0, p1, p2, p3) = (knot(k - 1), knot(k), knot(k + 1), knot(k + 2));
        let gap = |a: DVec2, b: DVec2| a.distance(b).sqrt().max(1e-9);
        let (d0, d1, d2) = (gap(p0, p1), gap(p1, p2), gap(p2, p3));
        // the curve's speed at the stretch's two ends, over the stretch
        let m1 = ((p1 - p0) / d0 - (p2 - p0) / (d0 + d1) + (p2 - p1) / d1) * d1;
        let m2 = ((p2 - p1) / d1 - (p3 - p1) / (d1 + d2) + (p3 - p2) / d2) * d1;
        let at = |t: f64| {
            let (t2, t3) = (t * t, t * t * t);
            (
                p1 * (2.0 * t3 - 3.0 * t2 + 1.0)
                    + m1 * (t3 - 2.0 * t2 + t)
                    + p2 * (3.0 * t2 - 2.0 * t3)
                    + m2 * (t3 - t2),
                (p1 - p2) * (6.0 * t2 - 6.0 * t)
                    + m1 * (3.0 * t2 - 4.0 * t + 1.0)
                    + m2 * (3.0 * t2 - 2.0 * t),
            )
        };
        fit(&at, tolerance, &mut path);
    }
    if closed {
        path.points.pop();
    }
    Some(path)
}

/// Add a curve's stretch from t = 0 to 1 to `path` as pairs of arcs that
/// keep its direction where they meet: as few as stay within `tolerance`
/// of it, straying from it alike. `at` gives the curve's point and
/// direction.
fn fit(at: &dyn Fn(f64) -> (DVec2, DVec2), tolerance: f64, path: &mut DrawnPath) {
    // a pair over a stretch, when it strays no more than `tol`
    let pair = |t0: f64, t1: f64, tol: f64| {
        let ((a, u), (b, v)) = (at(t0), at(t1));
        let (m, k1, k2) = biarc(a, u, b, v)?;
        let arcs = [Curve::arc(a, m, k1), Curve::arc(m, b, k2)];
        let stays = (1..16).all(|i| {
            let p = at(t0 + (t1 - t0) * i as f64 / 16.0).0;
            off_curve(&arcs[0], p).min(off_curve(&arcs[1], p)) <= tol
        });
        stays.then_some((m, k1, k2))
    };
    // each stretch as long as it can be; none when they are more than `most`
    let cuts = |tol: f64, most: usize| {
        let mut ts = vec![0.0];
        while ts.len() <= most {
            let from = ts[ts.len() - 1];
            if pair(from, 1.0, tol).is_some() {
                ts.push(1.0);
                return Some(ts);
            }
            let (mut lo, mut hi) = (from, 1.0);
            for _ in 0..16 {
                let mid = (lo + hi) / 2.0;
                if pair(from, mid, tol).is_some() {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
            if lo <= from {
                return None;
            }
            ts.push(lo);
        }
        None
    };
    const MOST: usize = 64;
    let Some(mut ts) = cuts(tolerance, MOST) else {
        // no smooth pairs there: straight pieces between its points
        for i in 1..=MOST {
            path.points.push(at(i as f64 / MOST as f64).0);
            path.bulges.push(0.0);
        }
        return;
    };
    // as many, straying as little as they can, so none is a stub
    let (mut lo, mut hi) = (0.0, tolerance);
    for _ in 0..10 {
        let mid = (lo + hi) / 2.0;
        match cuts(mid, ts.len() - 1) {
            Some(t) => {
                ts = t;
                hi = mid;
            }
            None => lo = mid,
        }
    }
    for w in ts.windows(2) {
        let end = at(w[1]).0;
        match pair(w[0], w[1], f64::INFINITY) {
            Some((m, k1, k2)) if k1.abs().max(k2.abs()) > 1e-6 => {
                path.points.extend([m, end]);
                path.bulges.extend([k1, k2]);
            }
            _ => {
                path.points.push(end);
                path.bulges.push(0.0);
            }
        }
    }
}

/// Two arcs from `a` along `u` to `b` along `v`, smooth where they meet:
/// that point and their bulges.
fn biarc(a: DVec2, u: DVec2, b: DVec2, v: DVec2) -> Option<(DVec2, f64, f64)> {
    let (u, v) = (u.normalize_or_zero(), v.normalize_or_zero());
    let c = b - a;
    if c.length() < SAME || u == DVec2::ZERO || v == DVec2::ZERO {
        return None;
    }
    let t = u + v;
    let (k, ct) = (2.0 * (1.0 - u.dot(v)), c.dot(t));
    let d = if k > 1e-9 {
        (-ct + (ct * ct + k * c.length_squared()).sqrt()) / k
    } else {
        c.length_squared() / (2.0 * ct)
    };
    if !d.is_finite() || d <= 0.0 {
        return None;
    }
    let m = (a + u * d + b - v * d) / 2.0;
    let k1 = tangent_bulge(a, u, m)?;
    // the second arc backwards from the end, along the way it came
    let k2 = -tangent_bulge(b, -v, m)?;
    Some((m, k1, k2))
}

/// How far `p` lies from a line or an arc's circle.
fn off_curve(c: &Curve, p: DVec2) -> f64 {
    match *c {
        Curve::Line(a, b) => (p - a).perp_dot((b - a).normalize_or_zero()).abs(),
        Curve::Arc { center, radius, .. } => (p.distance(center) - radius).abs(),
    }
}

/// The arc touching both lines and passing through `p`, from where it
/// touches the first to where it touches the second: the larger of the two
/// circles that do, so the arc rounds the corner off at the point.
pub fn two_tangents(l1: (DVec2, DVec2), l2: (DVec2, DVec2), p: DVec2) -> Option<DrawnPath> {
    let (u1, u2) = (
        (l1.1 - l1.0).normalize_or_zero(),
        (l2.1 - l2.0).normalize_or_zero(),
    );
    if u1 == DVec2::ZERO || u2 == DVec2::ZERO {
        return None;
    }
    let foot = |l: (DVec2, DVec2), u: DVec2, q: DVec2| l.0 + u * (q - l.0).dot(u);
    let cross = u1.perp_dot(u2);
    let (c, r) = if cross.abs() < 1e-7 {
        // side by side: half as wide as they are apart
        let n = u1.perp();
        let gap = (l2.0 - l1.0).dot(n);
        let r = gap.abs() / 2.0;
        let mid = l1.0 + n * (gap / 2.0);
        let across = (p - mid).dot(n);
        if r < SAME || across.abs() > r + 1e-6 {
            return None;
        }
        let along = (p - mid).dot(u1) - (r * r - across * across).max(0.0).sqrt();
        (mid + u1 * along, r)
    } else {
        // on one of the lines halving the angles where they cross
        let o = l1.0 + u1 * ((l2.0 - l1.0).perp_dot(u2) / cross);
        let d = p - o;
        let mut best: Option<(DVec2, f64)> = None;
        for (s1, s2) in [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
            let b = (u1 * s1 + u2 * s2).normalize_or_zero();
            let sin = b.perp_dot(u1).abs();
            let cos2 = 1.0 - sin * sin;
            let dot = d.dot(b);
            let disc = dot * dot - cos2 * d.length_squared();
            if cos2 < 1e-12 || disc < -1e-9 {
                continue;
            }
            for root in [-1.0, 1.0] {
                let s = (dot + root * disc.max(0.0).sqrt()) / cos2;
                let r = s * sin;
                if s > SAME && best.is_none_or(|(_, q)| r > q) {
                    best = Some((o + b * s, r));
                }
            }
        }
        best?
    };
    let (t1, t2) = (foot(l1, u1, c), foot(l2, u2, c));
    // through the point picked; or, when that is where it touches a line,
    // the shorter way round
    let near = (r * 1e-4).max(SAME);
    let through = if p.distance(t1) > near && p.distance(t2) > near {
        p
    } else {
        let out = ((t1 + t2) / 2.0 - c).normalize_or((t2 - t1).normalize_or_zero().perp());
        c + out * r
    };
    let k = bulge_through(t1, t2, through);
    (t1.distance(t2) > SAME && k.abs() <= WILD).then(|| DrawnPath::piece(t1, t2, k))
}

/// Why no wall fits between two lines.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotBetween {
    NotParallel,
    OnOneAnother,
    NotSideBySide,
}

/// The line half way between two parallel ones, over the length where
/// they run side by side, along the first; and how far apart they are.
pub fn between(
    l1: (DVec2, DVec2),
    l2: (DVec2, DVec2),
) -> Result<((DVec2, DVec2), f64), NotBetween> {
    let len = l1.0.distance(l1.1);
    let d = (l1.1 - l1.0).normalize_or_zero();
    let e = (l2.1 - l2.0).normalize_or_zero();
    // side by side within half a degree
    if len < SAME || e == DVec2::ZERO || d.perp_dot(e).abs() > (PI / 360.0).sin() {
        return Err(NotBetween::NotParallel);
    }
    let across = (l2.0 - l1.0).dot(d.perp());
    if across.abs() < 1e-4 {
        return Err(NotBetween::OnOneAnother);
    }
    let along = |q: DVec2| (q - l1.0).dot(d);
    let (a, b) = (along(l2.0), along(l2.1));
    let (from, to) = (a.min(b).max(0.0), a.max(b).min(len));
    if to - from < 1e-3 {
        return Err(NotBetween::NotSideBySide);
    }
    let at = |t: f64| l1.0 + d * t + d.perp() * (across / 2.0);
    Ok(((at(from), at(to)), across.abs()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(x: f64, y: f64) -> DVec2 {
        DVec2::new(x, y)
    }

    #[test]
    fn a_tangent_arc_goes_on_the_way_it_came() {
        // along +x, then to a point a quarter turn round
        let k = tangent_bulge(v(0.0, 0.0), DVec2::X, v(2.0, 2.0)).unwrap();
        let Curve::Arc {
            center,
            radius,
            sweep,
            ..
        } = Curve::arc(v(0.0, 0.0), v(2.0, 2.0), k)
        else {
            panic!("an arc");
        };
        assert!(center.distance(v(0.0, 2.0)) < 1e-9 && (radius - 2.0).abs() < 1e-9);
        assert!((sweep - PI / 2.0).abs() < 1e-9);
        assert!(end_direction(v(0.0, 0.0), v(2.0, 2.0), k).distance(DVec2::Y) < 1e-9);
        // straight ahead it is a line, straight behind nothing
        assert_eq!(tangent_bulge(v(0.0, 0.0), DVec2::X, v(3.0, 0.0)), Some(0.0));
        assert_eq!(tangent_bulge(v(0.0, 0.0), DVec2::X, v(-3.0, 0.0)), None);
    }

    #[test]
    fn an_arc_about_a_centre_keeps_its_radius() {
        let (end, k) = centre_arc(v(1.0, 1.0), v(3.0, 1.0), v(1.0, 9.0), true).unwrap();
        assert!(end.distance(v(1.0, 3.0)) < 1e-9);
        assert!((k - (PI / 8.0).tan()).abs() < 1e-9);
        // the other way round it is three quarters of the circle
        let (_, k) = centre_arc(v(1.0, 1.0), v(3.0, 1.0), v(1.0, 9.0), false).unwrap();
        assert!((k + (3.0 * PI / 8.0).tan()).abs() < 1e-9);
        assert!(centre_arc(v(1.0, 1.0), v(3.0, 1.0), v(5.0, 1.0), true).is_none());
    }

    #[test]
    fn a_typed_radius_gives_the_shorter_arc_on_the_pointers_side() {
        for side in [1.0, -1.0] {
            let k = radius_bulge(v(0.0, 0.0), v(2.0, 0.0), 2.0, v(1.0, side)).unwrap();
            let c = Curve::arc(v(0.0, 0.0), v(2.0, 0.0), k);
            let Curve::Arc { radius, .. } = c else {
                panic!("an arc");
            };
            assert!((radius - 2.0).abs() < 1e-9);
            assert!(c.at(0.5).y * side > 0.0, "{side}");
        }
        assert!(radius_bulge(v(0.0, 0.0), v(2.0, 0.0), 0.5, v(1.0, 1.0)).is_none());
    }

    #[test]
    fn an_ellipse_and_a_curve_stay_within_a_millimetre() {
        let e = ellipse(v(0.0, 0.0), v(4.0, 0.0), v(0.0, 2.0), TOLERANCE).unwrap();
        assert!(e.closed && e.points.len() == e.bulges.len());
        for p in e.line() {
            // on the ellipse, as far as a gradient tells
            let f = (p.x / 4.0).powi(2) + (p.y / 2.0).powi(2) - 1.0;
            let g = v(p.x / 8.0, p.y / 2.0).length();
            assert!((f / g).abs() < 1.5e-3, "{p} {}", f / g);
        }
        assert!(e.points.len() <= 40, "{} arcs", e.points.len());
        // walls follow it in fewer pieces
        let w = ellipse(v(0.0, 0.0), v(4.0, 0.0), v(0.0, 2.0), WALL_TOLERANCE).unwrap();
        assert!(w.points.len() <= 24, "{} arcs", w.points.len());
        // smooth where the arcs meet
        for path in [
            e,
            spline(
                &[v(0.0, 0.0), v(3.0, 2.0), v(6.0, -1.0), v(9.0, 0.0)],
                TOLERANCE,
            )
            .unwrap(),
        ] {
            for w in path.pieces().windows(2) {
                let out = end_direction(w[0].0, w[0].1, w[0].2);
                let back = -end_direction(w[1].1, w[1].0, -w[1].2);
                assert!(out.distance(back) < 1e-6, "{out} {back}");
            }
        }
    }

    #[test]
    fn a_curve_passes_through_its_points_and_closes_on_its_first() {
        let pts = [v(0.0, 0.0), v(3.0, 2.0), v(6.0, -1.0), v(9.0, 0.0)];
        let s = spline(&pts, TOLERANCE).unwrap();
        for p in pts {
            assert!(s.points.iter().any(|q| q.distance(p) < 1e-9));
        }
        assert!(!s.closed && s.bulges.len() + 1 == s.points.len());
        let ring = [v(0.0, 0.0), v(4.0, 0.0), v(4.0, 3.0), v(0.0, 0.0)];
        let s = spline(&ring, TOLERANCE).unwrap();
        assert!(s.closed && s.bulges.len() == s.points.len());
    }

    #[test]
    fn a_closed_path_turned_round_keeps_its_arcs() {
        let c = DrawnPath {
            points: vec![v(0.0, 0.0), v(0.0, 2.0), v(3.0, 2.0)],
            bulges: vec![0.0, 0.3, -0.1],
            closed: true,
        };
        let r = c.clone().anticlockwise();
        assert!(crate::polygon::signed_area2(&r.line()) > 0.0);
        let mut before: Vec<_> = c.pieces();
        for (a, b, k) in r.pieces() {
            before.retain(|(p, q, m)| !(*p == b && *q == a && *m == -k));
        }
        assert!(before.is_empty(), "{before:?}");
        assert_eq!(r.reversed().reversed(), r);
    }

    #[test]
    fn an_arc_touches_two_lines_and_passes_through_a_point() {
        // the corner of the axes, through the point nearest it of the
        // circle of radius 1
        let p = v(1.0, 1.0) - v(1.0, 1.0).normalize();
        let path = two_tangents((v(0.0, 0.0), v(5.0, 0.0)), (v(0.0, 0.0), v(0.0, 5.0)), p).unwrap();
        let (a, b, k) = path.pieces()[0];
        assert!(a.distance(v(1.0, 0.0)) < 1e-6 && b.distance(v(0.0, 1.0)) < 1e-6);
        let c = Curve::arc(a, b, k);
        assert!(c.at(0.5).distance(p) < 1e-6, "{}", c.at(0.5));
        // two lines side by side: a half circle between them
        let path = two_tangents(
            (v(0.0, 0.0), v(5.0, 0.0)),
            (v(0.0, 2.0), v(5.0, 2.0)),
            v(4.0, 1.0),
        )
        .unwrap();
        let (a, b, k) = path.pieces()[0];
        assert!(a.distance(v(3.0, 0.0)) < 1e-6 && b.distance(v(3.0, 2.0)) < 1e-6);
        assert!((k - 1.0).abs() < 1e-6);
    }

    #[test]
    fn a_wall_goes_half_way_between_two_lines_where_both_run() {
        let ((a, b), gap) =
            between((v(0.0, 0.0), v(5.0, 0.0)), (v(7.0, 0.3), v(1.0, 0.3))).unwrap();
        assert!(a.distance(v(1.0, 0.15)) < 1e-9 && b.distance(v(5.0, 0.15)) < 1e-9);
        assert!((gap - 0.3).abs() < 1e-9);
        let across = between((v(0.0, 0.0), v(5.0, 0.0)), (v(1.0, 0.0), v(1.0, 3.0)));
        assert_eq!(across, Err(NotBetween::NotParallel));
        let past = between((v(0.0, 0.0), v(5.0, 0.0)), (v(6.0, 1.0), v(8.0, 1.0)));
        assert_eq!(past, Err(NotBetween::NotSideBySide));
    }

    #[test]
    fn rectangles_and_circles_run_anticlockwise() {
        for path in [
            rectangle(v(3.0, 0.0), v(0.0, 2.0)).unwrap(),
            turned_rectangle(v(0.0, 0.0), v(3.0, 1.0), v(1.0, -4.0)).unwrap(),
            circle(v(1.0, 1.0), v(3.0, 1.0), 4).unwrap(),
        ] {
            assert!(path.closed);
            assert!(crate::polygon::signed_area2(&path.line()) > 0.0);
        }
    }
}
