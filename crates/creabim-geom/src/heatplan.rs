//! A heating drawing's underfloor heating, as the office draws it: the
//! loops' supply a full red line and their return a dashed blue one, in
//! every heated room its circuits' table (the manifold and circuit, the
//! supply temperature, the spacing, a loop's length, the pipe, the loss
//! and flow, the floor laid and the room's temperature and loss), and
//! the manifold's mark with the number of its circuits.

use crate::annotation::{Annotation, Shape, TextLook};
use crate::plan::PlanItem;
use creabim_core::{fixture, room, ElementId, ElementKind, Model};
use creabim_services::{floorheat, ufhroute};
use glam::DVec2;

/// The supply's and the return's colour.
pub const SUPPLY: [f32; 3] = [0.84, 0.1, 0.1];
pub const RETURN: [f32; 3] = [0.1, 0.3, 0.82];
/// The edge of a heated field.
/// The radiators' pipes from the manifold, green (the office's legend).
pub const RADIATOR: [f32; 3] = [0.13, 0.8, 0.13];
pub const FIELD: [f32; 3] = [0.98, 0.82, 0.05];
/// The return's dash and gap, paper mm.
pub const DASH: (f64, f64) = (4.0, 1.5);
/// A loop's line, paper mm.
const WIDTH: f64 = 0.25;
/// The tables' letters, paper mm.
const TEXT: f64 = 2.0;
/// The area of transit pipes' wash.
pub const TRANSIT: [f32; 3] = [1.0, 0.96, 0.72];
/// The sleeves' dots, and how far a sleeve runs past a doorway's side, m.
pub const SLEEVE: [f32; 3] = [0.15, 0.15, 0.15];
/// Half a sleeve's width round a pipe in a doorway, m (drawn).
const SLEEVE_HALF: f64 = 0.016;
/// A sleeve's line, paper mm (thin).
const SLEEVE_W: f64 = 0.13;
/// How far a sleeve runs past each face of the partition, m.
const SLEEVE_PAST: f64 = 0.05;
/// A movement joint between loops, and its dashes, paper mm.
pub const JOINT: [f32; 3] = [0.0, 0.0, 0.0];
pub const JOINT_DASH: (f64, f64) = (6.0, 1.0);
/// Half a sleeve where a connecting pipe crosses a joint, m (STN EN
/// 1264-4 4.2.2.9.4: about 0.3 m).
const JOINT_SLEEVE_HALF: f64 = 0.15;
/// The pipes of a bundle apart, m.
const PITCH: f64 = 0.05;

/// The way through `pts` to `end` square to the plan: from each point
/// it goes on as it came, then turns onto the next.
pub fn square(pts: &[DVec2], end: DVec2) -> Vec<DVec2> {
    let mut all = pts.to_vec();
    all.push(end);
    let mut out: Vec<DVec2> = vec![];
    for (i, q) in all.iter().enumerate() {
        if let (Some(p), true) = (out.last().copied(), i > 0) {
            let d = q - p;
            if d.x.abs() > 1e-6 && d.y.abs() > 1e-6 {
                let came = if out.len() > 1 {
                    p - out[out.len() - 2]
                } else {
                    d
                };
                let (on, across) = (DVec2::new(q.x, p.y), DVec2::new(p.x, q.y));
                let first = if came.x.abs() >= came.y.abs() {
                    [on, across]
                } else {
                    [across, on]
                };
                // never an elbow that turns back on the way it came: tidied
                // away it would leave the pipe slanting across the others
                // (George 2026-11-29: no pipe may cross another)
                let elbow = if out.len() > 1 && (first[0] - p).dot(came) < -1e-9 {
                    first[1]
                } else {
                    first[0]
                };
                out.push(elbow);
            }
        }
        out.push(*q);
    }
    out
}

/// `pts` without repeated points, points on a straight run and points
/// where it turns back.
pub fn tidy(pts: &[DVec2]) -> Vec<DVec2> {
    let mut out: Vec<DVec2> = vec![];
    for (i, p) in pts.iter().enumerate() {
        // a step of a centimetre or so (the walls' own steps) left out;
        // the last point kept in place of the one before it
        if out.last().is_some_and(|q| q.distance(*p) < 0.015) {
            if i + 1 < pts.len() || out.len() < 2 {
                continue;
            }
            out.pop();
        }
        while out.len() >= 2 {
            let (a, b) = (out[out.len() - 2], out[out.len() - 1]);
            let (u, v) = ((b - a).normalize_or_zero(), (*p - b).normalize_or_zero());
            // straight on, or back the way it came
            if u.perp_dot(v).abs() < 1e-6 {
                out.pop();
            } else {
                break;
            }
        }
        out.push(*p);
    }
    out
}

/// The pipe `pipe` leaving the manifold at `at` towards `next`, pulled
/// in to `squeeze` of its offset there up to its first turn, where it
/// turns straight onto its place in the bundle (George 2026-11-29).
fn dense(pipe: &[DVec2], at: DVec2, next: Option<DVec2>, squeeze: f64) -> Vec<DVec2> {
    let (Some(next), true) = (next, pipe.len() >= 3) else {
        return pipe.to_vec();
    };
    let u = (next - at).normalize_or_zero();
    let lat = u.perp();
    let o = (pipe[0] - at).dot(lat);
    if u == DVec2::ZERO || (pipe[1] - pipe[0]).normalize_or_zero().dot(u) < 0.99 || o.abs() < 1e-9 {
        return pipe.to_vec();
    }
    let v = (pipe[2] - pipe[1]).normalize_or_zero();
    if v == DVec2::ZERO || u.perp_dot(v).abs() < 0.5 {
        return pipe.to_vec();
    }
    // its start and first stretch pulled in to `o · squeeze`, straight on
    // to where its second stretch runs and turned there (George
    // 2026-11-29: turned at once, no short piece at the manifold's pitch
    // and then spread out)
    let s0 = pipe[0] + lat * (o * (squeeze - 1.0));
    let t = (pipe[1] - s0).perp_dot(v) / u.perp_dot(v);
    let c = s0 + u * t;
    if t <= 0.0 || (c - pipe[1]).dot(v) >= pipe[1].distance(pipe[2]) {
        return pipe.to_vec();
    }
    let mut out = vec![s0, c];
    out.extend_from_slice(&pipe[2..]);
    tidy(&out)
}

/// A radiator's supply and return, its way and its pipe's label.
pub type RadiatorPipes = (
    ElementId,
    Vec<DVec2>,
    Vec<DVec2>,
    ufhroute::Route,
    Option<String>,
);

/// The radiators' pipes on `level` from the manifold: each radiator's
/// supply and return side by side along its way, square onto its two
/// connections, and the way itself.
pub fn radiator_pipes(model: &Model, level: ElementId) -> Vec<RadiatorPipes> {
    let design = design_of(model);
    let mut out = vec![];
    for rw in floorheat::radiator_ways(model, &design) {
        let on = matches!(model.get(rw.id).map(|e| &e.kind),
            Some(ElementKind::Object(o)) if o.level == level);
        if !on || rw.way.points.len() < 2 {
            continue;
        }
        let pts = tidy(&rw.way.points);
        if pts.len() < 2 {
            continue;
        }
        // the supply on the side of its connection
        let n = pts.len();
        let u = (pts[n - 1] - pts[n - 2]).normalize_or_zero();
        let left = u.perp_dot(rw.supply - rw.ret) > 0.0;
        let d = if left { PITCH / 2.0 } else { -PITCH / 2.0 };
        let sup = unspike(tidy(&square(&offset(&pts, d), rw.supply)));
        let ret = unspike(tidy(&square(&offset(&pts, -d), rw.ret)));
        out.push((rw.id, sup, ret, rw.way.clone(), rw.label.clone()));
    }
    out
}

/// How far `p` is from the segment `a`–`b`.
fn seg_dist(a: DVec2, b: DVec2, p: DVec2) -> f64 {
    let r = b - a;
    let t = ((p - a).dot(r) / r.length_squared().max(1e-12)).clamp(0.0, 1.0);
    p.distance(a + r * t)
}

/// The way without a short step back the way it came (where two offsets
/// meet at a corner): the step before it and the one after it meet
/// where their lines cross instead.
/// A loop's supply and return leads.
type Leads = (Vec<DVec2>, Vec<DVec2>);

/// A lead that runs past its end and hooks back onto it (George
/// 2026-11-30, 1.08: "preco to nejde do L") turned at its end's height
/// instead: straight on, then square onto it.
fn no_hook(mut pts: Vec<DVec2>) -> Vec<DVec2> {
    let n = pts.len();
    if n < 4 {
        return pts;
    }
    let (a, b, c, e) = (pts[n - 4], pts[n - 3], pts[n - 2], pts[n - 1]);
    let (ab, ce) = (b - a, e - c);
    if ab.length() < 1e-9 || ce.length() < 1e-9 {
        return pts;
    }
    let u = ab.normalize();
    if u.dot(ce.normalize()) > -0.9 {
        return pts;
    }
    let along = (e - a).dot(u);
    if along <= 1e-6 || along >= ab.length() - 1e-9 {
        return pts;
    }
    let f = a + u * along;
    pts.truncate(n - 3);
    pts.push(f);
    pts.push(e);
    pts
}

fn unspike(mut pts: Vec<DVec2>) -> Vec<DVec2> {
    let mut i = 1;
    while i + 2 < pts.len() {
        let (u, v) = (pts[i] - pts[i - 1], pts[i + 1] - pts[i]);
        let (lu, lv) = (u.length(), v.length());
        let back =
            lu > 1e-9 && lv > 1e-9 && u.dot(v) < 0.0 && (u.perp_dot(v) / (lu * lv)).abs() < 0.3;
        // or the same with a step of a few centimetres between
        if !back && lv < 0.05 && i + 3 < pts.len() {
            let x = pts[i + 2] - pts[i + 1];
            let lx = x.length();
            let back2 =
                lu > 1e-9 && lx > 1e-9 && u.dot(x) < 0.0 && (u.perp_dot(x) / (lu * lx)).abs() < 0.3;
            if back2 && lx < 0.3 {
                let w = pts[i + 3] - pts[i + 2];
                let den = u.perp_dot(w);
                if den.abs() > 1e-9 {
                    let t = (pts[i + 2] - pts[i - 1]).perp_dot(w) / den;
                    let p = pts[i - 1] + u * t;
                    pts.splice(i..=i + 2, [p]);
                    continue;
                }
            }
        }
        if back && lv < 0.3 {
            let w = pts[i + 2] - pts[i + 1];
            let den = u.perp_dot(w);
            if den.abs() > 1e-9 {
                let t = (pts[i + 1] - pts[i - 1]).perp_dot(w) / den;
                let x = pts[i - 1] + u * t;
                pts.splice(i..=i + 1, [x]);
                continue;
            }
        }
        i += 1;
    }
    pts
}

/// The open way `pts` along a room's wall moved `d` into the room
/// `outline`.
fn inward(pts: &[DVec2], d: f64, outline: &[DVec2]) -> Vec<DVec2> {
    let left = offset(pts, d);
    let probe = |q: &[DVec2]| {
        q.windows(2)
            .map(|w| (w[0] + w[1]) / 2.0)
            .filter(|m| creabim_core::polygon::contains(outline, *m))
            .count()
    };
    let right = offset(pts, -d);
    if probe(&left) >= probe(&right) {
        left
    } else {
        right
    }
}

/// A strip pipes pass through: washed yellow under a dashed edge.
fn band_items(out: &mut Vec<PlanItem>, id: ElementId, band: &[DVec2], mm: f64) {
    if band.len() < 3 {
        return;
    }
    out.push(PlanItem::Shade {
        id,
        points: band.to_vec(),
        rgb: TRANSIT,
    });
    let mut ring = band.to_vec();
    ring.push(band[0]);
    strips(out, id, &ring, FIELD, Some((1.5, 1.0)), mm);
}

/// The text of a note pointing at an underfloor heating pipe at `p` in
/// a plan of `level` (George 2026-11-28): the pipe's size, "16x2,0", with
/// "iz" where it runs insulated through a room ("16x2,0iz"); none where
/// no such pipe is within `tol` m.
pub fn pipe_note(model: &Model, level: ElementId, p: DVec2, tol: f64) -> Option<String> {
    // a radiator's pipe: its own size
    for (_, sup, ret, _, label) in radiator_pipes(model, level) {
        let hit = [&sup, &ret].iter().any(|q| {
            q.windows(2).any(|w| {
                let d = w[1] - w[0];
                let t = ((p - w[0]).dot(d) / d.length_squared().max(1e-12)).clamp(0.0, 1.0);
                (w[0] + d * t).distance(p) <= tol
            })
        });
        if hit {
            return label;
        }
    }
    let design = design_of(model);
    design.pipe.as_ref()?;
    let near = items(model, level, None, 0.05)
        .into_iter()
        .any(|it| match it {
            PlanItem::Shade { points, rgb, .. } if rgb == SUPPLY || rgb == RETURN => {
                let n = points.len();
                creabim_core::polygon::contains(&points, p)
                    || (0..n).any(|k| {
                        let (a, b) = (points[k], points[(k + 1) % n]);
                        let d = b - a;
                        let t = ((p - a).dot(d) / d.length_squared().max(1e-12)).clamp(0.0, 1.0);
                        (a + d * t).distance(p) <= tol
                    })
            }
            _ => false,
        });
    if !near {
        return None;
    }
    ufh_size(model, &design, level, p)
}

/// The point of the polyline `pts` nearest `p`, and how far along it, m.
fn near_on(pts: &[DVec2], p: DVec2) -> (DVec2, f64) {
    let mut best = (pts.first().copied().unwrap_or(p), 0.0, f64::MAX);
    let mut run = 0.0;
    for w in pts.windows(2) {
        let d = w[1] - w[0];
        let l = d.length();
        let t = if l < 1e-12 {
            0.0
        } else {
            ((p - w[0]).dot(d) / (l * l)).clamp(0.0, 1.0)
        };
        let q = w[0] + d * t;
        if q.distance(p) < best.2 {
            best = (q, run + l * t, q.distance(p));
        }
        run += l;
    }
    (best.0, best.1)
}

/// One loop as a ring `d` in from the walls of the room `outline`
/// (George 2026-11-30, his sketch): in by the point nearest `from`, the
/// supply round one half, the return round the other back beside it.
fn one_ring(
    outline: &[DVec2],
    from: Option<DVec2>,
    pass: &floorheat::Pass,
    t: f64,
) -> Option<creabim_core::underfloor::Spiral> {
    use creabim_core::underfloor::Spiral;
    let mut ring = floorheat::pass_ring(outline, from?, pass, t)?;
    let first = *ring.first()?;
    ring.push(first);
    let round: f64 = ring.windows(2).map(|w| w[0].distance(w[1])).sum();
    // from the point nearest where the way comes in, round the ring
    let (start, s0) = near_on(&ring, from.unwrap_or(first));
    let mut rot = vec![start];
    let mut at = 0.0;
    let mut before = vec![];
    for w in ring.windows(2) {
        at += w[0].distance(w[1]);
        if at > s0 + 1e-9 {
            rot.push(w[1]);
        } else {
            before.push(w[1]);
        }
    }
    rot.extend(before);
    rot.push(start);
    let rot = tidy(&rot);
    // the two ends apart as the pipes come in side by side
    let gap = 2.0 * PITCH;
    let piece = |s: f64, e: f64| {
        let mut p = vec![point_at(&rot, s)];
        let mut run = 0.0;
        for w in rot.windows(2) {
            let seg = w[0].distance(w[1]);
            if run + seg > s + 1e-9 && run + seg < e - 1e-9 {
                p.push(w[1]);
            }
            run += seg;
        }
        p.push(point_at(&rot, e));
        tidy(&p)
    };
    let half = (round - gap) / 2.0;
    let supply = piece(gap / 2.0, gap / 2.0 + half);
    let ret = piece(gap / 2.0 + half, round - gap / 2.0);
    if supply.len() < 2 || ret.len() < 2 {
        return None;
    }
    let length = round - gap;
    Some(Spiral {
        supply,
        ret,
        length,
        ..Spiral::default()
    })
}

/// The length of the polyline `pts`, m.
fn polylen(pts: &[DVec2]) -> f64 {
    pts.windows(2).map(|w| w[0].distance(w[1])).sum()
}

/// The point `s` m along the polyline `pts`.
fn point_at(pts: &[DVec2], s: f64) -> DVec2 {
    let mut run = 0.0;
    for w in pts.windows(2) {
        let l = w[0].distance(w[1]);
        if run + l >= s {
            return w[0].lerp(w[1], ((s - run) / l.max(1e-12)).clamp(0.0, 1.0));
        }
        run += l;
    }
    pts.last().copied().unwrap_or_default()
}

/// The polyline `pts` up to `a` m along it and on from `b`.
fn cut_at(pts: &[DVec2], a: f64, b: f64) -> (Vec<DVec2>, Vec<DVec2>) {
    let (mut first, mut last) = (vec![], vec![]);
    let mut run = 0.0;
    for (i, w) in pts.windows(2).enumerate() {
        let l = w[0].distance(w[1]);
        if i == 0 && a > 0.0 {
            first.push(w[0]);
        }
        if run < a && run + l >= a {
            first.push(point_at(pts, a));
        } else if run + l < a {
            first.push(w[1]);
        }
        if run <= b && run + l > b {
            last.push(point_at(pts, b));
            last.push(w[1]);
        } else if run > b {
            last.push(w[1]);
        }
        run += l;
    }
    (first, last)
}

/// `pts` moved `d` to its left, each corner mitred.
/// The way a pipe goes in to a coil's end (see the pipes to the loops).
#[derive(Clone, Copy)]
struct CoilIn {
    /// The coil's end.
    end: DVec2,
    /// Its first ring's first run from there.
    e1: DVec2,
    /// Along the wall it leaves towards, the way the coil lies.
    nw: DVec2,
    /// How far the end is off that wall, m.
    to_wall: f64,
    /// The coil's margin off the wall, m.
    edge: f64,
    /// The return's end.
    ret: bool,
}

/// How the pipes go in to a coil's two ends, the supply's and the
/// return's: through the gap its rings leave by its first corner.
fn coil_in(sp: &creabim_core::underfloor::Spiral, edge: f64) -> Option<(CoilIn, CoilIn)> {
    let (a, b) = (*sp.supply.first()?, *sp.ret.last()?);
    if sp.supply.len() < 2 {
        return None;
    }
    let e1 = (sp.supply[1] - sp.supply[0]).normalize_or_zero();
    let p = e1.perp();
    let nw = if (b - a).dot(p) >= 0.0 { p } else { -p };
    let tb = (b - a).dot(e1);
    Some((
        CoilIn {
            end: a,
            e1,
            nw,
            to_wall: edge,
            edge,
            ret: false,
        },
        CoilIn {
            end: b,
            e1,
            nw,
            to_wall: edge + tb,
            edge,
            ret: true,
        },
    ))
}

/// `out` on into the coil's end `c`: along its margin by the wall from
/// the side it comes from, the pipe turning in first kept off the wall,
/// the other passing between it and the wall; false when it cannot.
fn enter(out: &mut Vec<DVec2>, c: &CoilIn) -> bool {
    let Some(&q) = out.last() else { return false };
    let ahead = (q - c.end).dot(c.nw) > 0.0;
    let d = if ahead == c.ret { 0.75 } else { 0.25 } * c.edge;
    let stub = c.end - c.e1 * (c.to_wall - d);
    let far = stub + c.nw * if ahead { 50.0 } else { -50.0 };
    meet(out, &[far, stub, c.end])
}

/// How many times the polylines `p` and `q` cross.
fn crossings(p: &[DVec2], q: &[DVec2]) -> usize {
    let mut n = 0;
    for a in p.windows(2) {
        for b in q.windows(2) {
            let (r, t) = (a[1] - a[0], b[1] - b[0]);
            let den = r.perp_dot(t);
            if den.abs() < 1e-12 {
                continue;
            }
            let u = (b[0] - a[0]).perp_dot(t) / den;
            let v = (b[0] - a[0]).perp_dot(r) / den;
            if u > 1e-6 && u < 1.0 - 1e-6 && v > 1e-6 && v < 1.0 - 1e-6 {
                n += 1;
            }
        }
    }
    n
}

/// `out` carried on into `part` where their lines meet, square, without
/// stepping back (no pipe laid over another); false when they do not.
fn meet(out: &mut Vec<DVec2>, part: &[DVec2]) -> bool {
    let n = out.len();
    if n < 2 || part.len() < 2 {
        return false;
    }
    let (p, q) = (out[n - 2], out[n - 1]);
    let (u, v) = (q - p, part[1] - part[0]);
    let den = u.perp_dot(v);
    if den.abs() < 1e-9 {
        return false;
    }
    let t = (part[0] - p).perp_dot(v) / den;
    let x = p + u * t;
    if t <= 1e-9 || (x - part[0]).dot(v) / v.length_squared() >= 1.0 {
        return false;
    }
    out[n - 1] = x;
    out.extend(part.iter().skip(1).copied());
    true
}

pub fn offset(pts: &[DVec2], d: f64) -> Vec<DVec2> {
    let n = pts.len();
    if n < 2 {
        return pts.to_vec();
    }
    let dir = |i: usize| (pts[i + 1] - pts[i]).normalize_or_zero();
    (0..n)
        .map(|i| {
            let a = if i > 0 { dir(i - 1) } else { dir(0) };
            let b = if i + 1 < n { dir(i) } else { dir(n - 2) };
            let m = (a.perp() + b.perp()).normalize_or_zero();
            let c = m.dot(b.perp()).max(0.3);
            pts[i] + m * d / c
        })
        .collect()
}

/// The polyline `pts` with each segment set off by its own distance
/// `lat[i]` to its left (negative to its right), the segments meeting
/// where their lines cross.
pub fn offset_by(pts: &[DVec2], lat: &[f64]) -> Vec<DVec2> {
    let n = pts.len();
    if n < 2 || lat.len() + 1 < n {
        return pts.to_vec();
    }
    let seg = |i: usize| {
        let u = (pts[i + 1] - pts[i]).normalize_or_zero();
        (pts[i] + u.perp() * lat[i], u)
    };
    let mut out = vec![seg(0).0];
    for i in 1..n - 1 {
        let ((p0, u0), (p1, u1)) = (seg(i - 1), seg(i));
        let den = u0.perp_dot(u1);
        if den.abs() < 1e-6 {
            // straight on: a step across where the lane changes
            out.push(pts[i] + u0.perp() * lat[i - 1]);
            out.push(pts[i] + u1.perp() * lat[i]);
        } else {
            let t = (p1 - p0).perp_dot(u1) / den;
            out.push(p0 + u0 * t);
        }
    }
    let (p, u) = seg(n - 2);
    out.push(p + u * pts[n - 2].distance(pts[n - 1]));
    out
}

/// For each segment of `way`, how far to its `side` (1 left, -1 right) a
/// pipe beside the pipes already `drawn` alongside it goes: a pitch past
/// the outermost of those side by side round it, or half a pitch with
/// none.
fn beside(way: &[DVec2], drawn: &[(ElementId, Vec<DVec2>)], side: f64) -> Vec<f64> {
    way.windows(2)
        .map(|w| {
            let len = w[0].distance(w[1]);
            let u = (w[1] - w[0]) / len.max(1e-9);
            let n = u.perp();
            let mut offs: Vec<f64> = vec![];
            for (_, pipe) in drawn {
                for v in pipe.windows(2) {
                    let d = v[1] - v[0];
                    let l = d.length();
                    if l < 1e-6 || (d / l).perp_dot(u).abs() > 0.1 {
                        continue;
                    }
                    let (s0, s1) = ((v[0] - w[0]).dot(u), (v[1] - w[0]).dot(u));
                    let (lo, hi) = (s0.min(s1).max(0.0), s0.max(s1).min(len));
                    if hi - lo < 0.05 {
                        continue;
                    }
                    let off = ((v[0] + v[1]) / 2.0 - w[0]).dot(n) * side;
                    offs.push(off);
                }
            }
            // the bundle round the way: from the way outwards, pipe by
            // pipe while they lie side by side (not those past a wall)
            offs.sort_by(f64::total_cmp);
            let mut edge = -PITCH / 2.0;
            for off in offs {
                if off <= edge {
                    continue;
                }
                if off > edge + 2.5 * PITCH {
                    break;
                }
                edge = off;
            }
            side * (edge + PITCH)
        })
        .collect()
}

/// The outline `o` with its corners rounded off by `r` (an arc of a few
/// chords at each), closed.
pub fn rounded(o: &[DVec2], r: f64) -> Vec<DVec2> {
    let n = o.len();
    let mut out = vec![];
    for i in 0..n {
        let (p, c, q) = (o[(i + n - 1) % n], o[i], o[(i + 1) % n]);
        let (u, v) = ((p - c).normalize_or_zero(), (q - c).normalize_or_zero());
        let k = r.min(c.distance(p) / 2.0).min(c.distance(q) / 2.0);
        let (a, b) = (c + u * k, c + v * k);
        // a quadratic curve from a to b about c
        for j in 0..=4 {
            let t = j as f64 / 4.0;
            out.push(a * (1.0 - t) * (1.0 - t) + c * 2.0 * t * (1.0 - t) + b * t * t);
        }
    }
    if let Some(f) = out.first().copied() {
        out.push(f);
    }
    out
}

/// A room's edge zones, places of reduced output and holes as the
/// office draws them (George 2026-11-27): an edge zone a dashed line with
/// rounded corners and a small triangle; a place of reduced output
/// stippled with a folded corner and what it gives less; a hole outlined
/// and crossed.
pub fn zone_items(
    items: &mut Vec<PlanItem>,
    id: ElementId,
    u: &creabim_core::underfloor::Underfloor,
    mm: f64,
) {
    use crate::plan::Pen;
    use creabim_core::underfloor::ZoneKind;
    let line = |items: &mut Vec<PlanItem>, pen: Pen, pts: &[DVec2]| {
        for w in pts.windows(2) {
            items.push(PlanItem::Line {
                id,
                pen,
                a: w[0],
                b: w[1],
            });
        }
    };
    for z in u.zones.iter().filter(|z| z.on && z.outline.len() > 2) {
        let o = &z.outline;
        let (lo, hi) = o.iter().fold(
            (DVec2::splat(f64::MAX), DVec2::splat(f64::MIN)),
            |(lo, hi), p| (lo.min(*p), hi.max(*p)),
        );
        let mid = o.iter().copied().sum::<DVec2>() / o.len() as f64;
        match z.kind {
            ZoneKind::Edge { .. } if z.mark.is_some() => {
                // set off from an edge drawn along the field (George
                // 2026-11-28, as VYK.001): a dashed line at the zone's
                // width, an arrow on it pointing at the edge
                let [a, b, edge] = z.mark.unwrap_or_default();
                line(items, Pen::Hidden, &[a, b]);
                let m = (a + b) / 2.0;
                let dir = (edge - m).normalize_or_zero();
                if dir != DVec2::ZERO {
                    let along = dir.perp();
                    let (len, half) = (4.0 * mm, 1.2 * mm);
                    let tip = m + dir * len;
                    line(items, Pen::Symbol, &[m, tip]);
                    let head = [tip + dir * 1.5 * mm, tip + along * half, tip - along * half];
                    items.push(PlanItem::Shade {
                        id,
                        points: head.to_vec(),
                        rgb: [0.0, 0.0, 0.0],
                    });
                    line(items, Pen::Symbol, &[head[0], head[1], head[2], head[0]]);
                }
            }
            ZoneKind::Edge { .. } => {
                line(items, Pen::Hidden, &rounded(o, 0.12));
                // the triangle, pointing down
                let s = 2.5 * mm;
                let tri = [
                    mid + DVec2::new(-s, s * 0.6),
                    mid + DVec2::new(s, s * 0.6),
                    mid + DVec2::new(0.0, -s),
                    mid + DVec2::new(-s, s * 0.6),
                ];
                line(items, Pen::Symbol, &tri);
            }
            ZoneKind::Reduced { percent } => {
                items.push(PlanItem::Fill {
                    id,
                    points: o.clone(),
                    hatch: creabim_core::Hatch::Concrete,
                    rgb: None,
                });
                let mut ring = o.clone();
                ring.push(o[0]);
                line(items, Pen::Fine, &ring);
                // the folded corner at the top right
                let c = *o
                    .iter()
                    .max_by(|a, b| (a.x + a.y).total_cmp(&(b.x + b.y)))
                    .unwrap_or(&hi);
                let f = (0.25f64).min((hi - lo).min_element() / 3.0);
                line(
                    items,
                    Pen::Symbol,
                    &[
                        c - DVec2::new(f, 0.0),
                        c - DVec2::new(f, f),
                        c - DVec2::new(0.0, f),
                        c - DVec2::new(f, 0.0),
                    ],
                );
                items.push(PlanItem::Annotation {
                    id,
                    item: Box::new(Annotation {
                        shape: Shape::Along {
                            at: mid,
                            angle: 0.0,
                        },
                        text: format!("−{} %", num(percent, 0)),
                        look: TextLook {
                            size: TEXT,
                            ..Default::default()
                        },
                        mm,
                    }),
                });
            }
            ZoneKind::Hole => {
                let mut ring = o.clone();
                ring.push(o[0]);
                line(items, Pen::Projection, &ring);
                // each convex part crossed by itself, not the whole
                // bounding box (an L along the kitchen units)
                let _ = (lo, hi);
                for part in creabim_core::underfloor::convex_parts(o) {
                    let (a, b) = part.iter().fold(
                        (DVec2::splat(f64::MAX), DVec2::splat(f64::MIN)),
                        |(lo, hi), p| (lo.min(*p), hi.max(*p)),
                    );
                    line(items, Pen::Fine, &[a, b]);
                    line(
                        items,
                        Pen::Fine,
                        &[DVec2::new(a.x, b.y), DVec2::new(b.x, a.y)],
                    );
                }
            }
        }
    }
}

/// The line through `pts` as thin strips in `rgb`, `dashes` (dash and
/// gap, paper mm) running on round its corners; `mm` drawing units make
/// a paper millimetre.
pub fn strips(
    items: &mut Vec<PlanItem>,
    id: ElementId,
    pts: &[DVec2],
    rgb: [f32; 3],
    dashes: Option<(f64, f64)>,
    mm: f64,
) {
    strips_w(items, id, pts, rgb, dashes, mm, WIDTH);
}

type PipeLines = Vec<(ElementId, Vec<DVec2>, [f32; 3])>;

/// A pipe of the underfloor heating as the plan lays it, outside the
/// coils: a loop's feed or return between the manifold and its coil, or
/// a radiator's supply or return from the manifold.
#[derive(Clone, Debug, PartialEq)]
pub struct Run {
    /// The room of the loop (of a return spiral: the room it heats), or
    /// the radiator.
    pub owner: ElementId,
    /// Which of the room's loops; 0 for a radiator.
    pub part: usize,
    /// Its way in plan, from the manifold.
    pub pts: Vec<DVec2>,
    pub supply: bool,
    pub radiator: bool,
}

thread_local! {
    /// The lines drawn as strips while [`pipe_crossings`] collects them.
    static PIPE_LINES: std::cell::RefCell<Option<PipeLines>> = const { std::cell::RefCell::new(None) };
    /// The pipes outside the coils while [`runs`] collects them.
    static RUNS: std::cell::RefCell<Option<Vec<Run>>> = const { std::cell::RefCell::new(None) };
}

fn laid(owner: ElementId, part: usize, pts: &[DVec2], supply: bool, radiator: bool) {
    RUNS.with(|c| {
        if let Some(v) = c.borrow_mut().as_mut() {
            v.push(Run {
                owner,
                part,
                pts: pts.to_vec(),
                supply,
                radiator,
            });
        }
    });
}

/// The plan of `level` built once per [`inputs_key`] for what other
/// parts read of it: the lines drawn and the pipes outside the coils.
fn collected(model: &Model, level: ElementId) -> std::sync::Arc<(PipeLines, Vec<Run>)> {
    use std::sync::{Arc, Mutex};
    type Cached = (u64, ElementId, Arc<(PipeLines, Vec<Run>)>);
    static CACHE: Mutex<Vec<Cached>> = Mutex::new(Vec::new());
    let key = inputs_key(model);
    if let Some(c) = CACHE
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .iter()
        .find(|c| (c.0, c.1) == (key, level))
    {
        return c.2.clone();
    }
    PIPE_LINES.with(|c| *c.borrow_mut() = Some(vec![]));
    RUNS.with(|c| *c.borrow_mut() = Some(vec![]));
    build(model, level, None, 0.05, &mut vec![]);
    let lines = PIPE_LINES
        .with(|c| c.borrow_mut().take())
        .unwrap_or_default();
    let runs = RUNS.with(|c| c.borrow_mut().take()).unwrap_or_default();
    let got = Arc::new((lines, runs));
    let mut cache = CACHE.lock().unwrap_or_else(|e| e.into_inner());
    // the storeys of these inputs only
    cache.retain(|c| c.0 == key);
    cache.push((key, level, got.clone()));
    got
}

/// The underfloor heating's pipes of `level` outside the coils, as the
/// plan lays them (once per model revision).
pub fn runs(model: &Model, level: ElementId) -> Vec<Run> {
    collected(model, level).1.clone()
}

/// The size of the loops' pipe as the labels write it, "16x2,0", with
/// "iz" where it runs insulated (through a room whose transit pipes are).
fn ufh_size(
    model: &Model,
    design: &floorheat::Design,
    level: ElementId,
    p: DVec2,
) -> Option<String> {
    let pipe = design.pipe.as_ref()?;
    let size = format!(
        "{}x{}",
        num(pipe.outer_mm, 0),
        num((pipe.outer_mm - pipe.inner_mm) / 2.0, 1).replace('.', ",")
    );
    let insulated = design.rooms.iter().filter(|x| x.insulate).any(|x| {
        match model.get(x.id).map(|e| &e.kind) {
            Some(ElementKind::Room(r)) if r.level == level => room::shape_of(model, r)
                .is_some_and(|s| creabim_core::polygon::contains(&s.outline, p)),
            _ => false,
        }
    });
    Some(if insulated { format!("{size}iz") } else { size })
}

/// Where the line from `a` to `b` crosses the underfloor heating's
/// pipes of `level` (the loops, their feeds, the radiators' pipes from
/// the manifold), how far along it (0 to 1), and each pipe's size as
/// its label writes it: for a size line drawn by hand across several
/// pipes (George 2026-11-30).
pub fn pipe_crossings(model: &Model, level: ElementId, a: DVec2, b: DVec2) -> Vec<(f64, String)> {
    let got = collected(model, level);
    let lines = &got.0;
    let design = design_of(model);
    let mut out = vec![];
    let mut cross = |pts: &[DVec2], label: &dyn Fn(DVec2) -> Option<String>| {
        for w in pts.windows(2) {
            if let Some((t, p)) = segment_cross(a, b, w[0], w[1]) {
                if let Some(l) = label(p) {
                    out.push((t, l));
                }
            }
        }
    };
    // the radiators' pipes as drawn, from their outlets on: each its own size
    let radiators: Vec<(ElementId, Option<String>)> = if lines.iter().any(|l| l.2 == RADIATOR) {
        radiator_pipes(model, level)
            .into_iter()
            .map(|r| (r.0, r.4))
            .collect()
    } else {
        vec![]
    };
    for (id, pts, rgb) in lines.iter() {
        if *rgb == SUPPLY || *rgb == RETURN {
            cross(pts, &|p| ufh_size(model, &design, level, p));
        } else if *rgb == RADIATOR {
            let label = radiators
                .iter()
                .find(|r| r.0 == *id)
                .and_then(|r| r.1.clone());
            cross(pts, &|_| label.clone());
        }
    }
    out.sort_by(|x, y| x.0.total_cmp(&y.0));
    // a pipe drawn twice over (a loop's feed and its coil's lead) is
    // one pipe: crossings closer than 1 cm with the same size are one
    let len = a.distance(b).max(1e-9);
    out.dedup_by(|x, y| (x.0 - y.0) * len < 0.01 && x.1 == y.1);
    out
}

/// Where the segments `a`–`b` and `c`–`d` cross: how far along the first
/// (0 to 1) and the point.
pub fn segment_cross(a: DVec2, b: DVec2, c: DVec2, d: DVec2) -> Option<(f64, DVec2)> {
    let (r, s) = (b - a, d - c);
    let den = r.perp_dot(s);
    if den.abs() < 1e-12 {
        return None;
    }
    let t = (c - a).perp_dot(s) / den;
    let u = (c - a).perp_dot(r) / den;
    ((0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u)).then(|| (t, a + r * t))
}

/// As [`strips`], `width` paper mm wide.
fn strips_w(
    items: &mut Vec<PlanItem>,
    id: ElementId,
    pts: &[DVec2],
    rgb: [f32; 3],
    dashes: Option<(f64, f64)>,
    mm: f64,
    width: f64,
) {
    PIPE_LINES.with(|c| {
        if let Some(v) = c.borrow_mut().as_mut() {
            v.push((id, pts.to_vec(), rgb));
        }
    });
    let half = width / 2.0 * mm;
    let mut strip = |a: DVec2, b: DVec2| {
        let n = (b - a).perp().normalize_or_zero() * half;
        items.push(PlanItem::Shade {
            id,
            points: vec![a - n, b - n, b + n, a + n],
            rgb,
        })
    };
    // how far into the dash-and-gap the line is
    let mut phase = 0.0;
    for w in pts.windows(2) {
        let len = w[0].distance(w[1]);
        if len < 1e-9 {
            continue;
        }
        let u = (w[1] - w[0]) / len;
        let Some((dash, gap)) = dashes.map(|(d, g)| (d * mm, g * mm)) else {
            strip(w[0], w[1]);
            continue;
        };
        let mut x = -phase;
        while x < len {
            let (s, e) = (x.max(0.0), (x + dash).min(len));
            if e - s > 1e-9 {
                strip(w[0] + u * s, w[0] + u * e);
            }
            x += dash + gap;
        }
        phase = (phase + len) % (dash + gap);
    }
}

fn num(x: f64, places: usize) -> String {
    format!("{x:.places$}")
}

/// The underfloor heating of the rooms of `level` in a plan where `mm`
/// drawing units make a paper millimetre; `view`'s tables of the rooms
/// (their tags) where they were moved to.
/// The model's underfloor heating design as the window last wrote it,
/// worked out once per revision (every heating plan of every storey and
/// sheet draws from it).
pub fn design_of(model: &Model) -> std::sync::Arc<floorheat::Design> {
    use std::sync::{Arc, Mutex};
    static CACHE: Mutex<Option<(u64, Arc<floorheat::Design>)>> = Mutex::new(None);
    let key = inputs_key(model);
    if let Some((k, d)) = CACHE.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
        if *k == key {
            return d.clone();
        }
    }
    let settings: floorheat::Settings =
        creabim_core::results::settings_of(model, "floorheat").unwrap_or_default();
    let d = Arc::new(floorheat::design(
        model,
        &floorheat::heat_opts(model),
        &settings,
    ));
    *CACHE.lock().unwrap_or_else(|e| e.into_inner()) = Some((key, d.clone()));
    d
}

/// A fingerprint of what the underfloor heating's design and its plan's
/// ways are worked out from: every element but the annotations, views
/// and sheets and the pipes and valves (the design's own among them, so
/// laying them works nothing out again). Once per model revision.
pub fn inputs_key(model: &Model) -> u64 {
    use std::hash::{Hash, Hasher};
    use std::sync::Mutex;
    static CACHE: Mutex<Option<(u64, u64, u64)>> = Mutex::new(None);
    let at = (model as *const Model as u64, model.revision());
    if at.1 != 0 {
        if let Some((p, r, k)) = *CACHE.lock().unwrap_or_else(|e| e.into_inner()) {
            if (p, r) == at {
                return k;
            }
        }
    }
    let mut h = std::collections::hash_map::DefaultHasher::new();
    for e in model.iter() {
        if matches!(
            e.kind,
            ElementKind::Tag(_)
                | ElementKind::Note(_)
                | ElementKind::Dimension(_)
                | ElementKind::View(_)
                | ElementKind::Sheet(_)
                | ElementKind::Viewport(_)
                | ElementKind::PaperMark(_)
                | ElementKind::TextStyle(_)
                | ElementKind::StylePack(_)
                | ElementKind::Pipe(_)
                | ElementKind::Valve(_)
        ) {
            continue;
        }
        serde_json::to_string(e).unwrap_or_default().hash(&mut h);
    }
    let k = h.finish();
    if at.1 != 0 {
        *CACHE.lock().unwrap_or_else(|e| e.into_inner()) = Some((at.0, at.1, k));
    }
    k
}

pub fn items(model: &Model, level: ElementId, view: Option<ElementId>, mm: f64) -> Vec<PlanItem> {
    build(model, level, view, mm, &mut vec![])
}

/// A room's underfloor heating table in a plan: the room, its loop (of
/// several), whether it has a tag of its own there, and its box.
pub type TableBox = (ElementId, Option<usize>, bool, [DVec2; 4]);

/// The table under `w` in the plan that has no tag of its own yet (a
/// loop's added since the window last gave the tables theirs), to give
/// it one as it is dragged (George 2026-11-30).
pub fn untagged_table_at(
    model: &Model,
    level: ElementId,
    view: ElementId,
    mm: f64,
    w: DVec2,
) -> Option<(ElementId, Option<usize>)> {
    let mut boxes = vec![];
    build(model, level, Some(view), mm, &mut boxes);
    boxes
        .into_iter()
        .filter(|b| !b.2)
        .find(|b| {
            let (lo, hi) = (b.3[0].min(b.3[2]), b.3[0].max(b.3[2]));
            w.cmpge(lo).all() && w.cmple(hi).all()
        })
        .map(|b| (b.0, b.1))
}

/// A system board's name short enough for the table: its line before
/// the dash ("Wavin SIMPLE WHITE 50"), else its maker and order code
/// ("HERZ 3FS3113").
fn board_short(name: &str) -> String {
    let name = name.trim();
    if let Some((line, _)) = name.split_once(" – ") {
        return line.trim().to_string();
    }
    let code = name
        .rsplit_once('(')
        .and_then(|(_, c)| c.strip_suffix(')'))
        .map(str::trim);
    match (name.split_whitespace().next(), code) {
        (Some(maker), Some(code)) => format!("{maker} {code}"),
        _ => name.to_string(),
    }
}

/// The floor's top layer with its build-up's mark, as "P1: Laminát 8 mm".
fn top_layer(f: &floorheat::FloorBuild, mark: Option<String>) -> Option<String> {
    let (name, t) = f.top.as_ref()?;
    let mark = mark.unwrap_or_default();
    let layer = format!("{} {} mm", name.trim(), num(t * 1000.0, 0));
    Some(if mark.is_empty() {
        layer
    } else {
        format!("{mark}: {layer}")
    })
}

fn build(
    model: &Model,
    level: ElementId,
    view: Option<ElementId>,
    mm: f64,
    boxes: &mut Vec<TableBox>,
) -> Vec<PlanItem> {
    let mut rooms: Vec<_> = model
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::Room(r) if r.level == level => {
                Some((e, r, r.ufh.clone()?, room::shape_of(model, r)?))
            }
            _ => None,
        })
        .collect();
    if rooms.is_empty() {
        return vec![];
    }
    rooms.sort_by(|a, b| (&a.1.number, &a.0.name).cmp(&(&b.1.number, &b.0.name)));
    // as the window last wrote it
    let design = design_of(model);
    let settings: floorheat::Settings =
        creabim_core::results::settings_of(model, "floorheat").unwrap_or_default();
    // as many loops drawn as the design lays (George 2026-11-28)
    for rm in rooms.iter_mut() {
        if let Some(x) = design.rooms.iter().find(|x| x.id == rm.0.id && x.on) {
            rm.2.loops = x.loops.max(1);
            rm.2.wall = x.wall;
        }
    }
    let storey = model.get(level).map_or(String::new(), |e| e.name.clone());
    let pipe = design
        .pipe
        .as_ref()
        .map_or_else(|| "16x2".to_string(), |p| p.segment.replace(' ', ""));
    let mut out = vec![];
    let mut tables = vec![];
    let mut circuits = 0;
    // the rooms the pipes pass through with no loops of their own: the
    // area of transit pipes, washed yellow under a dashed edge
    let mut transit: Vec<ElementId> = vec![];
    for x in design.rooms.iter().filter(|x| x.on) {
        for t in x.route.iter().flat_map(|w| w.transit.iter()) {
            if !transit.contains(t) && !rooms.iter().any(|r| r.0.id == *t) {
                transit.push(*t);
            }
        }
    }
    for t in &transit {
        let Some(e) = model.get(*t) else { continue };
        let ElementKind::Room(r) = &e.kind else {
            continue;
        };
        if r.level != level {
            continue;
        }
        let Some(shape) = room::shape_of(model, r) else {
            continue;
        };
        if let Some(mut ring) = creabim_core::underfloor::inset_ring(
            &shape.outline,
            creabim_core::underfloor::EDGE / 2.0,
        ) {
            out.push(PlanItem::Shade {
                id: *t,
                points: ring.clone(),
                rgb: TRANSIT,
            });
            if let Some(first) = ring.first().copied() {
                ring.push(first);
            }
            strips(&mut out, *t, &ring, FIELD, Some((1.5, 1.0)), mm);
        }
    }
    // the loops whose pipes pass through a heated room along its walls,
    // and the strip they take there, yellow, its loops kept out of it
    // (George 2026-11-28)
    let mut passing: std::collections::HashMap<ElementId, Vec<(ElementId, usize)>> =
        Default::default();
    let mut walls: std::collections::HashMap<ElementId, Vec<DVec2>> = Default::default();
    for x in design.rooms.iter().filter(|x| x.on) {
        let Some(w) = x.route.as_ref() else { continue };
        for (r, i0, i1) in &w.hug {
            let Some(wall) = w.points.get(*i0..=*i1) else {
                continue;
            };
            for j in 0..x.loops as usize {
                passing.entry(*r).or_default().push((x.id, j));
            }
            let len = |q: &[DVec2]| q.windows(2).map(|v| v[0].distance(v[1])).sum::<f64>();
            let e = walls.entry(*r).or_default();
            if len(wall) > len(e) {
                *e = wall.to_vec();
            }
        }
    }
    let gap = creabim_core::underfloor::EDGE / 2.0;
    let pass_bands: std::collections::HashMap<ElementId, Vec<DVec2>> = rooms
        .iter()
        .filter_map(|(e, _, _, shape)| {
            let wall = walls.get(&e.id)?;
            let n = passing.get(&e.id).map_or(0, |v| v.len());
            let depth = gap + (2 * n) as f64 * PITCH;
            let mut band = wall.clone();
            let mut inner = inward(wall, depth, &shape.outline);
            inner.reverse();
            band.extend(inner);
            Some((e.id, band))
        })
        .collect();
    // each room's coils laid once, for its feeds and its loops
    let mut coils: std::collections::HashMap<ElementId, Vec<creabim_core::underfloor::Spiral>> =
        rooms
            .iter()
            .map(|(e, _, u, shape)| {
                let from = design
                    .rooms
                    .iter()
                    .find(|x| x.id == e.id)
                    .and_then(|x| x.route.as_ref())
                    .and_then(|w| w.points.last().copied());
                let extra: Vec<Vec<DVec2>> = pass_bands.get(&e.id).cloned().into_iter().collect();
                (
                    e.id,
                    creabim_core::underfloor::loops_banded(&shape.outline, u, from, &extra),
                )
            })
            .collect();
    // the single meanders laid the other way along their rows too
    let alts: std::collections::HashMap<ElementId, Vec<creabim_core::underfloor::Spiral>> = rooms
        .iter()
        .filter(|(_, _, u, _)| u.layout == creabim_core::underfloor::Layout::Meander)
        .map(|(e, _, u, shape)| {
            let from = design
                .rooms
                .iter()
                .find(|x| x.id == e.id)
                .and_then(|x| x.route.as_ref())
                .and_then(|w| w.points.last().copied());
            let extra: Vec<Vec<DVec2>> = pass_bands.get(&e.id).cloned().into_iter().collect();
            (
                e.id,
                creabim_core::underfloor::loops_banded_flip(&shape.outline, u, from, &extra, true),
            )
        })
        .collect();
    let mut flips: Vec<(ElementId, usize)> = vec![];
    // each loop's place in the bundle side by side along the way: those
    // peeling off to the left on the left, the first off outermost, those
    // to the right likewise on the right, those running on to its end in
    // the middle, so no pair crosses another as it peels off; the
    // manifold's outlets numbered as they come out, 1 on the left as one
    // faces it (George 2026-11-28)
    let mut order: Vec<(ElementId, usize, f64, f64)> = vec![];
    for (e, _, _, _) in &rooms {
        let Some(w) = design
            .rooms
            .iter()
            .find(|x| x.id == e.id)
            .and_then(|x| x.route.as_ref())
        else {
            continue;
        };
        // the room's own loops side by side as they go off into it: the
        // one going left on the left (no pair crossing another there)
        let lat = |j: usize| -> f64 {
            let n = w.points.len();
            let Some(sp) = coils.get(&e.id).and_then(|l| l.get(j)) else {
                return 0.0;
            };
            let to = match &sp.feed {
                Some([la, _]) if !la.is_empty() => la.last().copied(),
                _ => sp.supply.first().copied(),
            };
            match (to, n >= 2) {
                (Some(t), true) => {
                    let u = (w.points[n - 1] - w.points[n - 2]).normalize_or_zero();
                    u.perp_dot(t - w.points[n - 1])
                }
                _ => 0.0,
            }
        };
        let mut js: Vec<(usize, f64)> = (0..coils.get(&e.id).map_or(0, |l| l.len()))
            .map(|j| (j, lat(j)))
            .collect();
        js.sort_by(|a, b| b.1.total_cmp(&a.1));
        for (j, _) in js {
            order.push((e.id, j, w.peel.0, w.peel.1));
        }
    }
    let rank = |o: &(ElementId, usize, f64, f64)| match o.3 {
        x if x > 0.0 => (0, o.2),
        x if x < 0.0 => (2, -o.2),
        _ => (1, o.2),
    };
    order.sort_by(|a, b| {
        let (ra, rb) = (rank(a), rank(b));
        ra.0.cmp(&rb.0).then(ra.1.total_cmp(&rb.1))
    });
    let slots = order.len() * 2;
    // the pipes at the manifold: each outlet's supply and return half its
    // pitch apart (the return bar's outlets set off by half a pitch)
    let squeeze = {
        let set: floorheat::Settings =
            creabim_core::results::settings_of(model, "floorheat").unwrap_or_default();
        let pitch = set.range.map_or(50.0, |r| r.pitch_mm()) / 1000.0;
        (pitch / 2.0 / PITCH).min(1.0)
    };
    let slot_of = |room: ElementId, j: usize| {
        order
            .iter()
            .position(|o| o.0 == room && o.1 == j)
            .unwrap_or(0)
    };
    // the outlet of each loop: facing the manifold its left is the pipes'
    // right as they leave it
    let outlet = |room: ElementId, j: usize| order.len() - slot_of(room, j);
    // the strips the pipes to a room's farther loops run in, yellow, its
    // loops keeping out of them (George 2026-11-28): under the pipes
    for (e, _, u, shape) in &rooms {
        let from = design
            .rooms
            .iter()
            .find(|x| x.id == e.id)
            .and_then(|x| x.route.as_ref())
            .and_then(|w| w.points.last().copied());
        let extra: Vec<Vec<DVec2>> = pass_bands.get(&e.id).cloned().into_iter().collect();
        for band in creabim_core::underfloor::transit_bands(&shape.outline, u, from, &extra) {
            band_items(&mut out, e.id, &band, mm);
        }
        if let Some(band) = pass_bands.get(&e.id) {
            band_items(&mut out, e.id, band, mm);
        }
    }
    // the loops passing each room, in their order in the bundle
    for v in passing.values_mut() {
        v.sort_by_key(|(r, j)| slot_of(*r, *j));
    }
    let outlines: std::collections::HashMap<ElementId, &Vec<DVec2>> = rooms
        .iter()
        .map(|(e, _, _, s)| (e.id, &s.outline))
        .collect();
    // each loop's supply and return from the manifold, side by side
    let mut outlets: Vec<(ElementId, DVec2, usize)> = vec![];
    let mut rets: Vec<(ElementId, usize, Vec<DVec2>)> = vec![];
    // the pipes drawn, and the doorways they go through: in sleeves
    // across the partition there
    let mut drawn: Vec<(ElementId, Vec<DVec2>)> = vec![];
    let mut doorways: Vec<(ElementId, [DVec2; 2], f64)> = vec![];
    for (e, _, u, shape) in &rooms {
        let Some(w) = design
            .rooms
            .iter()
            .find(|x| x.id == e.id)
            .and_then(|x| x.route.as_ref())
        else {
            continue;
        };
        let Some(loops) = coils.get(&e.id) else {
            continue;
        };
        for (j, sp0) in loops.iter().enumerate() {
            // a single meander laid the other way along its rows too: the
            // one whose leads cross nothing (George 2026-11-30, 1.08)
            let alt = alts.get(&e.id).and_then(|l| l.get(j));
            let mut chosen: Option<(Leads, usize, bool)> = None;
            for (ci, sp) in std::iter::once(sp0).chain(alt).enumerate() {
                let (Some(a), Some(b)) = (sp.supply.first(), sp.ret.last()) else {
                    continue;
                };
                let idx = slot_of(e.id, j) * 2;
                // where the way peels off the main route
                let ip = (0..w.points.len())
                    .min_by(|a, b| {
                        w.points[*a]
                            .distance(w.peel_at)
                            .total_cmp(&w.points[*b].distance(w.peel_at))
                    })
                    .unwrap_or(0);
                let off = ((slots as f64 - 1.0) / 2.0 - idx as f64 - 1.0) * PITCH;
                // to the loop's ends, the last step straight onto them
                // along the way side by side, the last steps square onto
                // the loop's end
                // along the way side by side; through a heated room on the
                // way along its wall in its lane; into its own room and along
                // its wall to the loop when it is farther in
                let build = |end: DVec2,
                             (d, dl): (f64, f64),
                             lane: Option<&[DVec2]>,
                             ins: Option<&CoilIn>,
                             second: bool,
                             mine_left: bool| {
                    let pts = &w.points;
                    let mut out: Vec<DVec2> = vec![];
                    // the stretch from `a` to `b` of the way at its offset: in
                    // the bundle up to where it peels off, then side by side
                    // with the room's own pipes only, so they keep to the way
                    // (through the doorway, not in the walls beside it)
                    let stretch = |out: &mut Vec<DVec2>, a: usize, b: usize| {
                        let parts: Vec<Vec<DVec2>> = if ip > a && ip < b {
                            vec![
                                offset(&tidy(&pts[a..=ip]), d),
                                offset(&tidy(&pts[ip..=b]), dl),
                            ]
                        } else if ip <= a {
                            vec![offset(&tidy(&pts[a..=b]), dl)]
                        } else {
                            vec![offset(&tidy(&pts[a..=b]), d)]
                        };
                        for part in parts {
                            if !meet(out, &part) {
                                if out.is_empty() {
                                    *out = part;
                                } else if !part.is_empty() {
                                    let mut p = square(out, part[0]);
                                    p.extend(part.into_iter().skip(1));
                                    *out = p;
                                }
                            }
                        }
                    };
                    let push = |out: &mut Vec<DVec2>, part: Vec<DVec2>| {
                        if part.is_empty() {
                            return;
                        }
                        if out.is_empty() {
                            *out = part;
                        } else {
                            let mut p = square(out, part[0]);
                            p.extend(part.into_iter().skip(1));
                            *out = p;
                        }
                    };
                    let mut hugs = w.hug.clone();
                    hugs.sort_by_key(|h| h.1);
                    let mut k = 0usize;
                    for (r, i0, i1) in hugs {
                        if i0 < k || i1 >= pts.len() {
                            continue;
                        }
                        if i0 > k {
                            stretch(&mut out, k, i0);
                        }
                        let m = passing
                            .get(&r)
                            .and_then(|v| v.iter().position(|o| *o == (e.id, j)))
                            .unwrap_or(0);
                        // the pair in the order it comes in: the pipe on the
                        // wall's side of the bundle nearer the wall
                        let wall_left = match (pts.get(i0), pts.get(i0 + 1), outlines.get(&r)) {
                            (Some(p), Some(q), Some(o)) if p.distance(*q) > 1e-6 => {
                                let u = (*q - *p).normalize_or_zero();
                                !creabim_core::polygon::contains(
                                    o,
                                    (*p + *q) / 2.0 + u.perp() * 0.05,
                                )
                            }
                            _ => true,
                        };
                        let outer = if wall_left { mine_left } else { !mine_left };
                        let _ = second;
                        let depth =
                            gap + (2 * m + usize::from(!outer)) as f64 * PITCH + PITCH / 2.0;
                        match outlines.get(&r) {
                            Some(o) => push(&mut out, inward(&pts[i0..=i1], depth, o)),
                            None => push(&mut out, pts[i0..=i1].to_vec()),
                        }
                        k = i1;
                    }
                    if k + 1 < pts.len() {
                        stretch(&mut out, k, pts.len() - 1);
                    } else if out.is_empty() {
                        push(&mut out, pts.to_vec());
                    }
                    if let Some(l) = lane {
                        // on into the lane where its line meets the pipe's,
                        // not back to its start (no pipe over another)
                        if !meet(&mut out, l) {
                            push(&mut out, l.to_vec());
                        }
                    }
                    // in to the coil square through the gap its own rings leave
                    if let Some(c) = ins {
                        if enter(&mut out, c) {
                            return unspike(tidy(&out));
                        }
                    }
                    unspike(tidy(&square(&out, end)))
                };
                let along =
                    |end: DVec2, d: (f64, f64), ins: Option<&CoilIn>, second: bool, ml: bool| {
                        build(end, d, None, ins, second, ml)
                    };
                // the return outermost on the side it peels off to, so that a
                // spiral off it crosses no other pipe
                let right = w.peel.1 < 0.0;
                // into its lanes: the pipe whose lane it meets first on the
                // side the lanes turn to (no pair crossed over itself)
                let lane_left = match (&sp.feed, w.points.len()) {
                    (Some([la, lb]), n) if n >= 2 && la.len() >= 2 && lb.len() >= 2 => {
                        let u = (w.points[n - 1] - w.points[n - 2]).normalize_or_zero();
                        let turn = u.perp_dot(la[1] - la[0]);
                        let first_a = la[0].dot(u) < lb[0].dot(u);
                        (turn.abs() > 1e-9).then_some((turn > 0.0) == first_a)
                    }
                    _ => None,
                };
                // the coil's way in (George 2026-11-29: the pipes flow on into
                // it): along the wall it leaves towards, in its margin, the
                // supply nearer the wall onto its first ring's corner, the
                // return beside it out of the gap the rings leave there
                let edge_w = u
                    .wall
                    .filter(|x| *x > 0.0)
                    .unwrap_or(creabim_core::underfloor::EDGE);
                let ins = coil_in(sp, edge_w);
                // a loop an unheated room's spiral is cut into keeps its
                // return outermost on the side it peels off to
                // (the side the unheated room's own way peels off to)
                let host: Option<bool> = design.rooms.iter().find_map(|x| {
                    let (Some(h), Some(xw)) = (x.spiral.as_ref(), x.route.as_ref()) else {
                        return None;
                    };
                    if x.on || h.host != e.id {
                        return None;
                    }
                    // the loop the spiral is cut into, as below
                    let js = 0..loops.len();
                    let pick = if xw.peel.1 < 0.0 {
                        js.max_by_key(|k| slot_of(e.id, *k))
                    } else {
                        js.min_by_key(|k| slot_of(e.id, *k))
                    };
                    if pick != Some(j) {
                        return None;
                    }
                    // the side of this way its doorway lies on, else its peel
                    let n = xw.points.len();
                    let o = (n >= 2).then(|| xw.points[n - 2])?;
                    let seg = w
                        .points
                        .windows(2)
                        .filter(|s| s[0].distance(s[1]) > 1e-6)
                        .min_by(|s, t| seg_dist(s[0], s[1], o).total_cmp(&seg_dist(t[0], t[1], o)));
                    Some(match seg {
                        Some(s) => (s[1] - s[0]).perp_dot(o - s[0]) < 0.0,
                        None => xw.peel.1 < 0.0,
                    })
                });
                let left_first = match (lane_left, &ins, w.points.len()) {
                    (Some(v), _, _) => v,
                    _ if host.is_some() => host.unwrap_or(right),
                    (None, Some((c, _)), n) if n >= 2 => {
                        let u = (w.points[n - 1] - w.points[n - 2]).normalize_or_zero();
                        u.perp_dot(-c.nw) > 0.0
                    }
                    _ => right,
                };
                // its place among the room's own pipes only
                let off_l = {
                    let mut mine: Vec<usize> = (0..loops.len()).collect();
                    mine.sort_by_key(|k| slot_of(e.id, *k));
                    let m = mine.iter().position(|k| *k == j).unwrap_or(0);
                    ((2 * loops.len()) as f64 / 2.0 - 0.5 - (2 * m) as f64 - 1.0) * PITCH
                };
                // the pair laid each way it can be (which pipe on the left in
                // the bundle, which lane each takes): the one crossing least,
                // as worked out first when it is no worse (George 2026-11-29:
                // no pipe may cross another)
                let make = |lf: bool, swap: bool, fl: bool| {
                    let ins: Option<(CoilIn, CoilIn)> = ins.map(|(mut x, mut y)| {
                        if fl {
                            x.ret = !x.ret;
                            y.ret = !y.ret;
                        }
                        (x, y)
                    });
                    let (so, ro) = if lf {
                        ((off + PITCH, off_l + PITCH), (off, off_l))
                    } else {
                        ((off, off_l), (off + PITCH, off_l + PITCH))
                    };
                    match &sp.feed {
                        Some([la, lb]) if !la.is_empty() && !lb.is_empty() => {
                            let (la, lb) = if swap { (lb, la) } else { (la, lb) };
                            (
                                build(*a, so, Some(la), ins.as_ref().map(|x| &x.0), right, lf),
                                build(*b, ro, Some(lb), ins.as_ref().map(|x| &x.1), !right, !lf),
                            )
                        }
                        _ => (
                            along(*a, so, ins.as_ref().map(|x| &x.0), right, lf),
                            along(*b, ro, ins.as_ref().map(|x| &x.1), !right, !lf),
                        ),
                    }
                };
                let cost = |(p, q): &(Vec<DVec2>, Vec<DVec2>)| {
                    let mut n = crossings(p, q);
                    for (c, _) in sp.pieces() {
                        n += crossings(p, c) + crossings(q, c);
                    }
                    n
                };
                let mut best = make(left_first, false, false);
                let mut best_n = cost(&best);
                let lanes = sp.feed.is_some();
                for k in 1..8 {
                    let (lf, sw, fl) = (left_first ^ (k & 1 == 1), k & 2 == 2, k & 4 == 4);
                    if best_n == 0 || (host.is_some() && lf != left_first) || (sw && !lanes) {
                        continue;
                    }
                    let c = make(lf, sw, fl);
                    let n = cost(&c);
                    if n < best_n {
                        best = c;
                        best_n = n;
                    }
                }
                if chosen.as_ref().is_none_or(|c| best_n < c.1) {
                    chosen = Some((best, best_n, ci == 1));
                }
                if best_n == 0 {
                    break;
                }
            }
            let Some((best, _, flipped)) = chosen else {
                continue;
            };
            if flipped {
                flips.push((e.id, j));
            }
            let (sup, ret) = (no_hook(best.0), no_hook(best.1));
            // into the manifold close together, at its outlets' pitch,
            // then spread out to the bundle's (George 2026-11-29)
            let (sup, ret) = (
                dense(&sup, w.points[0], w.points.get(1).copied(), squeeze),
                dense(&ret, w.points[0], w.points.get(1).copied(), squeeze),
            );
            // the outlet's number at the manifold, between its two pipes
            if let (Some(p), Some(q)) = (sup.first(), ret.first()) {
                let u = sup
                    .get(1)
                    .map_or(DVec2::Y, |n| (*n - *p).normalize_or_zero());
                outlets.push((e.id, (*p + *q) / 2.0 - u * 1.8 * mm, outlet(e.id, j)));
            }
            for ((id, f), wd) in w.doors.iter().zip(&w.sides).zip(&w.widths) {
                if !doorways.iter().any(|x| x.0 == *id) {
                    doorways.push((*id, *f, *wd));
                }
            }
            // and where they cross a joint between the room's loops
            for j in creabim_core::underfloor::joints(&shape.outline, u) {
                for pipe in [&sup, &ret] {
                    for w in pipe.windows(2) {
                        let (a, b) = (w[0], w[1]);
                        let (r, q) = (b - a, j[1] - j[0]);
                        let den = r.perp_dot(q);
                        if den.abs() < 1e-12 {
                            continue;
                        }
                        let t = (j[0] - a).perp_dot(q) / den;
                        let v = (j[0] - a).perp_dot(r) / den;
                        if (0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&v) {
                            let x = a + r * t;
                            let d = r.normalize_or_zero() * JOINT_SLEEVE_HALF;
                            strips(
                                &mut out,
                                e.id,
                                &[x - d, x + d],
                                SLEEVE,
                                Some((0.3, 0.5)),
                                mm,
                            );
                        }
                    }
                }
            }
            strips(&mut out, e.id, &sup, SUPPLY, None, mm);
            laid(e.id, j, &sup, true, false);
            drawn.push((e.id, sup));
            rets.push((e.id, j, ret));
        }
    }
    for (id, j) in flips {
        let alt = alts.get(&id).and_then(|l| l.get(j)).cloned();
        if let (Some(l), Some(x)) = (coils.get_mut(&id), alt) {
            if let Some(slot) = l.get_mut(j) {
                *slot = x;
            }
        }
    }
    // the spirals off a loop's return into rooms with no loop of their
    // own (George 2026-11-28): the return cut where it passes the room's
    // way off the route, two leads in to the spiral and back out
    for x in design.rooms.iter().filter(|x| !x.on) {
        let (Some(sp), Some(w)) = (x.spiral.as_ref(), x.route.as_ref()) else {
            continue;
        };
        let Some(e) = model.get(x.id) else { continue };
        let ElementKind::Room(r) = &e.kind else {
            continue;
        };
        if r.level != level {
            continue;
        }
        let Some(shape) = room::shape_of(model, r) else {
            continue;
        };
        // the host room's loop outermost on the room's side, and of its
        // return the piece passing the way off (it may be cut already)
        let side = w.peel.1;
        let js: Vec<usize> = order
            .iter()
            .filter(|o| o.0 == sp.host)
            .map(|o| o.1)
            .collect();
        let Some(j) = (if side < 0.0 {
            js.iter().copied().max_by_key(|j| slot_of(sp.host, *j))
        } else {
            js.iter().copied().min_by_key(|j| slot_of(sp.host, *j))
        }) else {
            continue;
        };
        let Some(k) = rets
            .iter()
            .enumerate()
            .filter(|(_, h)| h.0 == sp.host && h.1 == j && h.2.len() > 1)
            .min_by(|a, b| {
                near_on(&a.1 .2, w.peel_at)
                    .0
                    .distance(w.peel_at)
                    .total_cmp(&near_on(&b.1 .2, w.peel_at).0.distance(w.peel_at))
            })
            .map(|(k, _)| k)
        else {
            continue;
        };
        let u = creabim_core::underfloor::Underfloor {
            spacing: sp.spacing,
            loops: 1,
            layout: creabim_core::underfloor::Layout::Spiral,
            // round the holes no coil goes in (George 2026-11-30)
            zones: r.ufh_holes.clone(),
            ..Default::default()
        };
        let holes = floorheat::ufh_holes(model, x.id);
        // one loop sized to the room's loss (George 2026-11-30): out by
        // the walls from where the way comes in, back beside it
        let coil = match sp.pass {
            Some(p) => one_ring(
                &floorheat::return_field(&shape.outline, &holes),
                w.points.last().copied(),
                &p,
                sp.spacing,
            ),
            None => {
                creabim_core::underfloor::loops_from(&shape.outline, &u, w.points.last().copied())
                    .into_iter()
                    .next()
            }
        };
        let Some(coil) = coil else {
            continue;
        };
        let (Some(a), Some(b)) = (coil.supply.first().copied(), coil.ret.last().copied()) else {
            continue;
        };
        // where the way to the room leaves the main route, the return
        // nearest it
        // (the way's own point there: along the walls of a heated room
        // on the way the point it peels off at may have moved)
        let i = (0..w.points.len())
            .min_by(|a, b| {
                w.points[*a]
                    .distance(w.peel_at)
                    .total_cmp(&w.points[*b].distance(w.peel_at))
            })
            .unwrap_or(0);
        let peel = w.points.get(i).copied().unwrap_or(w.peel_at);
        // cut straight across from the doorway the way goes in by, the
        // two leads straight through it (no pipe laid along another)
        let np = w.points.len();
        let door = (np >= 2).then(|| (w.points[np - 2], w.points[np - 1]));
        let (at, run) = match door {
            Some((o, _)) if near_on(&rets[k].2, o).0.distance(o) < 1.5 => near_on(&rets[k].2, o),
            _ => near_on(&rets[k].2, peel),
        };
        let _ = at;
        let (p0, p1) = (
            point_at(&rets[k].2, run - PITCH),
            point_at(&rets[k].2, run + PITCH),
        );
        // the way in after the route, from the return's two cut ends
        let tail: Vec<DVec2> = w.points[i..].to_vec();
        let lead = |from: DVec2, end: DVec2, d: f64| {
            let mut c = vec![from];
            c.extend(offset(&tail, d).into_iter().skip(1));
            unspike(tidy(&square(&c[..c.len().saturating_sub(1)], end)))
        };
        // in through the doorway, then along the wall in the coil's lanes
        let lane_lead = |from: DVec2, lane: &[DVec2], end: DVec2, d: f64| {
            let mut c = vec![from];
            c.extend(offset(&tail, d).into_iter().skip(1));
            let mut p = square(&tidy(&c), lane[0]);
            p.extend(lane.iter().skip(1).copied());
            // off the lane square where the coil's end lies beside it,
            // not on past it and back (over the coil's first ring)
            let n = p.len();
            if n >= 2 {
                let (s0, s1) = (p[n - 2], p[n - 1]);
                let r = s1 - s0;
                let t = (end - s0).dot(r) / r.length_squared().max(1e-12);
                if t > 0.0 && t < 1.0 {
                    p[n - 1] = s0 + r * t;
                }
            }
            unspike(tidy(&square(&p, end)))
        };
        let (l_in, l_out) = match &coil.feed {
            Some([la, lb]) if !la.is_empty() && !lb.is_empty() => (
                lane_lead(p0, la, a, PITCH / 2.0),
                lane_lead(p1, lb, b, -PITCH / 2.0),
            ),
            _ => match (door, coil_in(&coil, creabim_core::underfloor::EDGE)) {
                (Some((o, inner)), Some((ca, cb))) if o.distance(inner) > 1e-6 => {
                    let lat = (inner - o).normalize_or_zero().perp();
                    let straight = |from: DVec2, c: &CoilIn, end: DVec2| {
                        let k = lat.dot(from - o);
                        let mut l = tidy(&[from, o + lat * k, inner + lat * k]);
                        if !enter(&mut l, c) {
                            l = square(&l, end);
                        }
                        unspike(tidy(&l))
                    };
                    // the one nearer the coil's corner to its supply
                    let picked = if (p0 - p1).dot(-ca.nw) > 0.0 {
                        (straight(p0, &ca, a), straight(p1, &cb, b))
                    } else {
                        (straight(p1, &ca, a), straight(p0, &cb, b))
                    };
                    // a single ring off a return: each lead to the end on
                    // its own side, the shorter pair, so they never cross
                    // (George 2026-11-30)
                    if sp.pass.is_some() {
                        let other = if (p0 - p1).dot(-ca.nw) > 0.0 {
                            (straight(p1, &ca, a), straight(p0, &cb, b))
                        } else {
                            (straight(p0, &ca, a), straight(p1, &cb, b))
                        };
                        if polylen(&other.0) + polylen(&other.1) + 1e-6
                            < polylen(&picked.0) + polylen(&picked.1)
                        {
                            other
                        } else {
                            picked
                        }
                    } else {
                        picked
                    }
                }
                // each cut end to the coil's end on its own side, so the
                // two leads never cross (George 2026-11-30: a ring off a
                // return crossed itself at its doorway)
                _ => {
                    let straight = (lead(p0, a, PITCH / 2.0), lead(p1, b, -PITCH / 2.0));
                    let crossed = (lead(p0, b, PITCH / 2.0), lead(p1, a, -PITCH / 2.0));
                    if polylen(&crossed.0) + polylen(&crossed.1) + 1e-6
                        < polylen(&straight.0) + polylen(&straight.1)
                    {
                        crossed
                    } else {
                        straight
                    }
                }
            },
        };
        // the whole room yellow: heated off a return it is all transit
        // pipe (George 2026-11-29)
        if let Some(mut ring) = creabim_core::underfloor::inset_ring(
            &shape.outline,
            creabim_core::underfloor::EDGE / 2.0,
        ) {
            out.push(PlanItem::Shade {
                id: x.id,
                points: ring.clone(),
                rgb: TRANSIT,
            });
            if let Some(first) = ring.first().copied() {
                ring.push(first);
            }
            strips(&mut out, x.id, &ring, FIELD, Some((1.5, 1.0)), mm);
        }
        let cut = cut_at(&rets[k].2, run - PITCH, run + PITCH);
        rets[k].2 = cut.0;
        rets.push((sp.host, j, cut.1));
        for piece in [&l_in, &l_out] {
            strips(&mut out, x.id, piece, RETURN, Some(DASH), mm);
        }
        laid(x.id, 0, &l_in, false, false);
        laid(x.id, 0, &l_out, false, false);
        drawn.push((x.id, l_in));
        drawn.push((x.id, l_out));
        for ((id, f), wd) in w.doors.iter().zip(&w.sides).zip(&w.widths) {
            if !doorways.iter().any(|d| d.0 == *id) {
                doorways.push((*id, *f, *wd));
            }
        }
        for (pts, _) in coil.pieces() {
            strips(&mut out, x.id, pts, RETURN, Some(DASH), mm);
        }
    }
    for (id, j, ret) in &rets {
        strips(&mut out, *id, ret, RETURN, Some(DASH), mm);
        laid(*id, *j, ret, false, false);
    }
    drawn.extend(rets.iter().map(|r| (r.0, r.2.clone())));
    // the radiators' supply and return from the manifold, green, side by
    // side through the doorways to each radiator (George 2026-11-29)
    // their outlets on the manifold after the loops' (the numbers go on),
    // straight out of them like the loops' pipes, then to their way
    let pitch = squeeze * 2.0 * PITCH;
    let first = outlets.iter().min_by_key(|o| o.2).map(|o| o.1);
    let last = outlets.iter().max_by_key(|o| o.2).map(|o| o.1);
    let mut k_rad = 0usize;
    // the radiators with no outlet of their own share one: one pair out
    // of the manifold, branching where their ways part (George
    // 2026-11-30: "rozdeľovač by stačil so 14 vývodmi a nie 15")
    // the shared outlet's number, way, lanes and the radiators on it
    type Shared = (usize, Vec<DVec2>, Vec<f64>, Vec<ElementId>);
    let mut shared: Option<Shared> = None;
    let mut rad_ids: Vec<ElementId> = vec![];
    for mut rw in radiator_pipes(model, level) {
        let own = settings.own_outlet.contains(&rw.0);
        if let (Some(f), Some(l), true) = (first, last, rw.3.points.len() >= 2) {
            let u = (rw.3.points[1] - rw.3.points[0]).normalize_or_zero();
            let along = (l - f).normalize_or_zero();
            let along = if along == DVec2::ZERO {
                u.perp()
            } else {
                along
            };
            let reuse = if own {
                None
            } else {
                shared.as_ref().map(|s| s.0)
            };
            let k_here = reuse.unwrap_or_else(|| {
                k_rad += 1;
                k_rad
            });
            let mid = l + along * (pitch * k_here as f64);
            // the supply on the side the supply comes in on
            let side = |q: &[DVec2]| q.first().map_or(0.0, |a| (*a - mid).dot(along));
            let (ds, dr) = if side(&rw.1) < side(&rw.2) {
                (-pitch / 4.0, pitch / 4.0)
            } else {
                (pitch / 4.0, -pitch / 4.0)
            };
            // their own lanes beside the loops' pipes all the way, on the
            // side their outlets are on, a pitch past the outermost pipe
            // running alongside, never over one (they lie deeper, so
            // they may cross a loop peeling off; George 2026-11-30)
            let way = tidy(&rw.3.points);
            if way.len() >= 2 {
                let n0 = (way[1] - way[0]).normalize_or_zero().perp();
                let side = if (mid - way[0]).dot(n0) < 0.0 {
                    -1.0
                } else {
                    1.0
                };
                let others: Vec<(ElementId, Vec<DVec2>)> = match (&shared, own) {
                    (Some(sh), false) => drawn
                        .iter()
                        .filter(|d| !sh.3.contains(&d.0))
                        .cloned()
                        .collect(),
                    _ => drawn.clone(),
                };
                let mut lanes = beside(&way, &others, side);
                match (&mut shared, own) {
                    // on the shared pair's lanes as long as the ways run
                    // together
                    (Some(sh), false) => {
                        for i in 0..lanes.len().min(sh.2.len()) {
                            let same =
                                sh.1.get(i + 1)
                                    .is_some_and(|q| q.distance(way[i + 1]) < 1e-3)
                                    && sh.1[i].distance(way[i]) < 1e-3;
                            if !same {
                                break;
                            }
                            lanes[i] = sh.2[i];
                        }
                        sh.3.push(rw.0);
                    }
                    (None, false) => {
                        shared = Some((k_here, way.clone(), lanes.clone(), vec![rw.0]))
                    }
                    _ => {}
                }
                let first = (along * ds).dot(n0) * side < (along * dr).dot(n0) * side;
                for (q, extra) in [(&mut rw.1, !first), (&mut rw.2, first)] {
                    let Some(end) = q.last().copied() else {
                        continue;
                    };
                    let add = if extra { PITCH } else { 0.0 };
                    let lat: Vec<f64> = lanes.iter().map(|l| l + side * add).collect();
                    *q = unspike(tidy(&square(&offset_by(&way, &lat), end)));
                }
            }
            for (q, d) in [(&mut rw.1, ds), (&mut rw.2, dr)] {
                if q.len() < 2 {
                    continue;
                }
                let s0 = mid + along * d - u * (mid - q[0]).dot(u);
                let corner = s0 + u * (q[1] - s0).dot(u);
                let mut p = vec![s0, corner];
                p.extend_from_slice(&q[1..]);
                *q = unspike(tidy(&p));
            }
            if reuse.is_none() {
                rad_ids.push(rw.0);
                outlets.push((
                    rw.0,
                    mid,
                    outlets.iter().map(|o| o.2).max().unwrap_or(0) + 1,
                ));
            }
        }
        strips(&mut out, rw.0, &rw.1, RADIATOR, None, mm);
        strips(&mut out, rw.0, &rw.2, RADIATOR, Some(DASH), mm);
        laid(rw.0, 0, &rw.1, true, true);
        laid(rw.0, 0, &rw.2, false, true);
        drawn.push((rw.0, rw.1));
        drawn.push((rw.0, rw.2));
        for ((id, f), wd) in rw.3.doors.iter().zip(&rw.3.sides).zip(&rw.3.widths) {
            if !doorways.iter().any(|d| d.0 == *id) {
                doorways.push((*id, *f, *wd));
            }
        }
    }
    // each pipe through a doorway in its sleeve (George 2026-11-29): a
    // thin dashed rectangle round it, across the partition's thickness
    // and a little past each face
    for (_, [f0, f1], wd) in &doorways {
        let c = (*f0 + *f1) / 2.0;
        let n = (*f1 - *f0).normalize_or_zero();
        let along = n.perp();
        let half = f0.distance(*f1) / 2.0 + SLEEVE_PAST;
        for (id, pipe) in &drawn {
            for s in pipe.windows(2) {
                let r = s[1] - s[0];
                let den = r.dot(n);
                if den.abs() < 1e-9 {
                    continue;
                }
                let t = (c - s[0]).dot(n) / den;
                if !(0.0..=1.0).contains(&t) {
                    continue;
                }
                let h = s[0] + r * t;
                if (h - c).dot(along).abs() > *wd {
                    continue;
                }
                let (a, b) = (n * half, along * SLEEVE_HALF);
                // its long sides dashed, its ends closing it
                for side in [[h - a - b, h + a - b], [h - a + b, h + a + b]] {
                    strips_w(&mut out, *id, &side, SLEEVE, Some((0.8, 0.4)), mm, SLEEVE_W);
                }
                for end in [[h - a - b, h - a + b], [h + a - b, h + a + b]] {
                    strips_w(&mut out, *id, &end, SLEEVE, None, mm, SLEEVE_W);
                }
            }
        }
    }
    // the numbers narrowed to half their width so that all read at the
    // outlets' pitch, a radiator circuit's in its pipes' green (George
    // 2026-11-30)
    for (id, at, n) in &outlets {
        let radiator = rad_ids.contains(id);
        out.push(PlanItem::Annotation {
            id: *id,
            item: Box::new(Annotation {
                shape: Shape::Along {
                    at: *at,
                    angle: 0.0,
                },
                text: n.to_string(),
                look: TextLook {
                    size: TEXT * 0.8,
                    stretch: 0.5,
                    rgb: radiator.then_some(RADIATOR),
                    ..Default::default()
                },
                mm,
            }),
        });
    }
    // the holes in rooms with no loop of their own (George 2026-11-30)
    for e in model.iter() {
        let ElementKind::Room(r) = &e.kind else {
            continue;
        };
        if r.level != level || r.ufh.is_some() || r.ufh_holes.is_empty() {
            continue;
        }
        let u = creabim_core::underfloor::Underfloor {
            zones: r.ufh_holes.clone(),
            ..Default::default()
        };
        zone_items(&mut out, e.id, &u, mm);
    }
    for (e, r, u, shape) in &rooms {
        let Some(loops) = coils.get(&e.id) else {
            continue;
        };
        for sp in loops {
            for (pts, supply) in sp.pieces() {
                if supply {
                    strips(&mut out, e.id, pts, SUPPLY, None, mm);
                } else {
                    strips(&mut out, e.id, pts, RETURN, Some(DASH), mm);
                }
            }
        }
        zone_items(&mut out, e.id, u, mm);
        // the movement joints between its loops
        for j in creabim_core::underfloor::joints(&shape.outline, u) {
            strips(&mut out, e.id, &j, JOINT, Some(JOINT_DASH), mm);
        }
        let n = loops.len().max(1);
        let mut nums: Vec<usize> = (0..loops.len())
            .filter(|j| order.iter().any(|o| o.0 == e.id && o.1 == *j))
            .map(|j| outlet(e.id, j))
            .collect();
        nums.sort();
        let which = match nums.as_slice() {
            [] if n > 1 => format!("{}-{}", circuits + 1, circuits + n),
            [] => format!("{}", circuits + 1),
            [one] => format!("{one}"),
            many => many
                .iter()
                .map(|v| v.to_string())
                .collect::<Vec<_>>()
                .join(","),
        };
        let x = design.rooms.iter().find(|x| x.id == e.id);
        let edge = u.edges().next().map(|z| z.1);
        if n > 1 {
            // a table for each of its loops, at the middle of the loop,
            // its number its own outlet (George 2026-11-29)
            for (k, sp) in loops.iter().enumerate() {
                let pts = &sp.supply;
                let (lo, hi) = pts.iter().fold(
                    (DVec2::splat(f64::MAX), DVec2::splat(f64::MIN)),
                    |(lo, hi), p| (lo.min(*p), hi.max(*p)),
                );
                let mid = if pts.is_empty() {
                    r.at
                } else {
                    (lo + hi) / 2.0
                };
                let which = if order.iter().any(|o| o.0 == e.id && o.1 == k) {
                    outlet(e.id, k).to_string()
                } else {
                    (circuits + k + 1).to_string()
                };
                tables.push((
                    e.id,
                    mid,
                    which,
                    format!("{}/{} - {}", r.number, k + 1, e.name),
                    x,
                    shape.outline.clone(),
                    edge,
                    Some(k),
                ));
            }
        } else {
            tables.push((
                e.id,
                r.at,
                which,
                format!("{} - {}", r.number, e.name),
                x,
                shape.outline.clone(),
                edge,
                None,
            ));
        }
        circuits += n;
        // the heated field's edge, a yellow dashed line
        if let Some(mut ring) = creabim_core::underfloor::inset_ring(
            &shape.outline,
            creabim_core::underfloor::EDGE / 2.0,
        ) {
            if let Some(first) = ring.first().copied() {
                ring.push(first);
            }
            strips(&mut out, e.id, &ring, FIELD, Some((1.5, 1.0)), mm);
        }
    }
    // all its outlets: the loops' and the radiators' on it
    let circuits = design
        .manifolds
        .iter()
        .find(|m| m.level == level)
        .map_or(circuits, |m| (m.config.needed() as usize).max(circuits));
    let look = TextLook {
        size: TEXT,
        ..Default::default()
    };
    let note = |id, at, text: String, look| PlanItem::Annotation {
        id,
        item: Box::new(Annotation {
            shape: Shape::Along { at, angle: 0.0 },
            text,
            look,
            mm,
        }),
    };
    let floor_marks = crate::roomlegend::floor_marks(model);
    for (room_id, at, which, name, d, outline, edge, part) in tables {
        // the room's table tag in this view (of the loop, when it has
        // several): the table where it was moved to, picked and dragged
        // as the tag (George 2026-11-28)
        let tag = view.and_then(|v| {
            model.iter().find_map(|t| match &t.kind {
                ElementKind::Tag(x)
                    if x.ufh
                        && x.view == v
                        && x.host == room_id
                        && x.ufh_loop.unwrap_or(0) as usize == part.unwrap_or(0) =>
                {
                    Some((t.id, x.offset))
                }
                _ => None,
            })
        });
        // the loop's own share: its spacing, length, loss, flow and area
        let lp = part.and_then(|k| d.and_then(|d| d.parts.get(k)));
        let id = tag.map_or(room_id, |t| t.0);
        // two columns, as the office's table of a circuit (VYK.001,
        // George 2026-11-30: the system board, the floor's top layer with
        // its build-up's mark, the floor's surface temperature in the
        // floor zone PZ and the edge zone OZ)
        let mut left = vec![
            format!("RZ 1 - {storey} ({circuits}/{which})"),
            format!("tp = {} °C", num(settings.supply_c, 0)),
        ];
        let mut right = vec![];
        if let Some(d) = d {
            let build = d.floor.as_ref();
            // the build-up's mark and its top layer, as "P1: Laminát 8 mm"
            if let Some(top) = build.and_then(|f| {
                top_layer(
                    f,
                    crate::roomlegend::floor_mark_at(model, &floor_marks, level, at),
                )
            }) {
                right.push(top);
            }
            if let Some(b) = build.and_then(|f| f.board.as_ref()) {
                left.push(format!(
                    "{} {}",
                    creabim_core::words::tr("System"),
                    board_short(b)
                ));
            }
            // the edge zone's spacing beside the room's (VYK.001: Lpz/Loz)
            let spacing = match edge {
                Some(oz) => format!(
                    "Lpz/Loz = {}/{} mm",
                    num(d.spacing * 1000.0, 0),
                    num(oz * 1000.0, 0)
                ),
                None => format!("Lpz = {} mm", num(d.spacing * 1000.0, 0)),
            };
            let spacing = match lp {
                Some(p) => {
                    spacing.replacen(&num(d.spacing * 1000.0, 0), &num(p.spacing * 1000.0, 0), 1)
                }
                None => spacing,
            };
            let (len, dp, flow, area, w, tf) = match lp {
                Some(p) => (p.length, p.dp_kpa, p.flow_ls, p.area, p.covered, p.theta_f),
                None => (d.loop_len, d.dp_kpa, d.flow_ls, d.area, d.phi, d.theta_f),
            };
            left.push(spacing);
            let tf = if tf > 0.0 { tf } else { d.theta_f };
            left.push(format!("PZ: {} °C", num(tf, 1)));
            if edge.is_some() && d.theta_f_edge > 0.0 {
                left.push(format!("[OZ: {} °C]", num(d.theta_f_edge, 1)));
            }
            left.push(format!("S = {} m²", num(area, 1)));
            left.push(format!("Δp = {} kPa", num(dp, 1)));
            right.extend([
                format!("L = {} m", num(len, 1)),
                name,
                format!("{} {pipe}", creabim_core::words::tr("Pipe")),
                format!("{} l/min", num(flow * 60.0, 2)),
                format!("{} °C, {} W", num(d.ti, 0), num(w, 0)),
            ]);
        } else {
            right.push(name);
        }
        let n = left.len().max(right.len());
        left.resize(n, String::new());
        right.resize(n, String::new());
        let rows: Vec<(String, String)> = left.into_iter().zip(right).collect();
        let pad = 0.8;
        let row = TEXT * 1.5;
        let col = |pick: &dyn Fn(&(String, String)) -> &String| {
            rows.iter().map(|r| look.width(pick(r))).fold(0.0, f64::max) + 2.0 * pad
        };
        let (w0, w1) = (col(&|r| &r.0), col(&|r| &r.1));
        let h = rows.len() as f64 * row;
        // under the room's name, or where its tag was moved to
        let offset = tag.map_or(DVec2::Y * -9.0 * mm, |t| t.1);
        let top = at + offset - DVec2::X * (w0 + w1) / 2.0 * mm;
        let p = |x: f64, y: f64| top + DVec2::new(x, -y) * mm;
        // on a leader to the room's label point once out of the room
        let box_ = [p(0.0, 0.0), p(w0 + w1, 0.0), p(w0 + w1, h), p(0.0, h)];
        boxes.push((room_id, part, tag.is_some(), box_));
        let middle = p((w0 + w1) / 2.0, h / 2.0);
        if !creabim_core::polygon::contains(&outline, middle) {
            let (lo, hi) = (box_[3], box_[1]);
            let from = at.clamp(lo, hi);
            out.push(PlanItem::Line {
                id,
                pen: crate::plan::Pen::Fine,
                a: from,
                b: at,
            });
            let r = 0.6 * mm;
            out.push(PlanItem::Shade {
                id,
                points: (0..12)
                    .map(|k| {
                        let a = k as f64 / 12.0 * std::f64::consts::TAU;
                        at + DVec2::new(a.cos(), a.sin()) * r
                    })
                    .collect(),
                rgb: [0.0, 0.0, 0.0],
            });
        }
        // the table on white, over the loops
        out.push(PlanItem::Shade {
            id,
            points: box_.to_vec(),
            rgb: [1.0, 1.0, 1.0],
        });
        let mut rule = |a: DVec2, b: DVec2| {
            out.push(PlanItem::Line {
                id,
                pen: crate::plan::Pen::Fine,
                a,
                b,
            })
        };
        for k in 0..=rows.len() {
            let y = k as f64 * row;
            rule(p(0.0, y), p(w0 + w1, y));
        }
        for x in [0.0, w0, w0 + w1] {
            rule(p(x, 0.0), p(x, h));
        }
        for (k, (l, r)) in rows.into_iter().enumerate() {
            let y = (k as f64 + 0.5) * row;
            out.push(note(id, p(w0 / 2.0, y), l, look));
            out.push(note(id, p(w0 + w1 / 2.0, y), r, look));
        }
    }
    // the manifold's mark: its number and how many circuits leave it
    for e in model.iter() {
        let ElementKind::Object(ob) = &e.kind else {
            continue;
        };
        if ob.level == level && fixture::family_of(model, e).is_some_and(fixture::is_manifold) {
            let look = TextLook {
                size: 3.0,
                rgb: Some(crate::mep::LABEL_GREEN),
                ..Default::default()
            };
            let at = ob.to_plan(DVec2::ZERO) + DVec2::Y * 5.0 * mm;
            out.push(note(e.id, at, format!("RZ 1/{circuits}"), look));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_size_line_meets_a_segment_once_where_they_cross() {
        let (a, b) = (DVec2::new(0.0, 0.0), DVec2::new(2.0, 0.0));
        let (t, p) = segment_cross(a, b, DVec2::new(0.5, -1.0), DVec2::new(0.5, 1.0)).unwrap();
        assert!((t - 0.25).abs() < 1e-9 && p.distance(DVec2::new(0.5, 0.0)) < 1e-9);
        assert!(segment_cross(a, b, DVec2::new(3.0, -1.0), DVec2::new(3.0, 1.0)).is_none());
        assert!(segment_cross(a, b, DVec2::new(0.0, 1.0), DVec2::new(2.0, 1.0)).is_none());
    }

    #[test]
    fn lanes_beside_a_bundle_keep_a_pitch_past_its_outer_pipe() {
        let way = [DVec2::new(0.0, 0.0), DVec2::new(0.0, -3.0)];
        // pipes at x 0, 0.05, 0.10 beside the way and one past a wall at 1.0
        let drawn: Vec<(ElementId, Vec<DVec2>)> = [0.0, 0.05, 0.10, 1.0]
            .iter()
            .map(|x| {
                (
                    ElementId::new(),
                    vec![DVec2::new(*x, 0.0), DVec2::new(*x, -3.0)],
                )
            })
            .collect();
        // going down, its left is +x
        let l = beside(&way, &drawn, 1.0);
        assert!((l[0] - (0.10 + PITCH)).abs() < 1e-9, "{l:?}");
        let pts = offset_by(&way, &l);
        assert!((pts[0].x - (0.10 + PITCH)).abs() < 1e-9);
    }

    use super::*;
    use creabim_core::underfloor::Underfloor;
    use creabim_core::{Document, Element, Room, Transaction};

    #[test]
    fn dashes_run_on_round_corners() {
        let mut items = vec![];
        let id = ElementId::new();
        let pts = [DVec2::ZERO, DVec2::X * 5.0, DVec2::new(5.0, 6.0)];
        strips(&mut items, id, &pts, RETURN, Some((4.0, 1.5)), 1.0);
        // 11 mm of 4 + 1.5: dashes at 0-4, 5.5-9.5 (round the corner:
        // one strip a leg), 11
        let len: f64 = items
            .iter()
            .map(|i| match i {
                PlanItem::Shade { points, .. } => points[0].distance(points[1]),
                _ => 0.0,
            })
            .sum();
        assert!((len - 8.0).abs() < 1e-6, "{len}");
        let mut full = vec![];
        strips(&mut full, id, &pts, SUPPLY, None, 1.0);
        assert_eq!(full.len(), 2);
    }

    #[test]
    fn a_heated_room_gets_coloured_loops_and_its_table() {
        let mut doc = Document::from_model(creabim_core::sample::sample_house());
        let level = doc.model().levels().next().unwrap().0.id;
        assert!(items(doc.model(), level, None, 0.1).is_empty());
        let mut r = Room::new(level, DVec2::new(2.5, 3.0));
        r.number = "1.01".into();
        r.ufh = Some(Underfloor {
            spacing: 0.15,
            loops: 2,
            finish_r: None,
            ..Underfloor::default()
        });
        let room = Element::new("Kúpeľňa", ElementKind::Room(r));
        let id = room.id;
        doc.commit(Transaction::new("room").insert(room)).unwrap();
        let out = items(doc.model(), level, None, 0.1);
        let count = |c: [f32; 3]| {
            out.iter()
                .filter(|i| matches!(i, PlanItem::Shade { rgb, .. } if *rgb == c))
                .count()
        };
        // the return dashed: many more strips than the supply's
        assert!(count(SUPPLY) > 10 && count(RETURN) > 3 * count(SUPPLY));
        let table = out
            .iter()
            .filter_map(|i| match i {
                PlanItem::Annotation { id: i, item } if *i == id => Some(item.text.clone()),
                _ => None,
            })
            .collect::<Vec<_>>()
            .join("\n");
        // a table for each loop (George 2026-11-29)
        assert!(
            table.contains("(2/1)") && table.contains("(2/2)"),
            "{table}"
        );
        assert!(
            table.contains("1.01/1 - ") && table.contains("1.01/2 - "),
            "{table}"
        );
        assert!(
            table.contains("Lpz = 150 mm") && table.contains("16x2"),
            "{table}"
        );
        // framed: its rules, and the field's yellow edge
        assert!(out
            .iter()
            .any(|i| matches!(i, PlanItem::Line { id: i, .. } if *i == id)));
        assert!(count(FIELD) > 4);
        assert!(table.contains("l/min") && table.contains("kPa"), "{table}");
        // a note's leader on a pipe reads its size, nowhere else
        let on = out
            .iter()
            .find_map(|i| match i {
                PlanItem::Shade { points, rgb, .. } if *rgb == SUPPLY => Some(points[0]),
                _ => None,
            })
            .unwrap();
        let text = pipe_note(doc.model(), level, on, 0.03).unwrap();
        assert!(text.starts_with("16x2") && !text.ends_with("iz"), "{text}");
        assert!(pipe_note(doc.model(), level, DVec2::new(-50.0, -50.0), 0.03).is_none());
    }
}
