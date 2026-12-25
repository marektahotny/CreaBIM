//! Ducts in a services section or elevation as the office's VZT drawings
//! show them (George 2026-12-05, after the sample D.3.3 "Rezopohľady
//! A-A´, B-B´"): a duct by its outline in true size, in its system's
//! colour, its insulation a dashed outline round it, its axis thin
//! dash-dot with the way the air runs; where ducts meet, their outlines
//! join (mitred at an elbow, open into the next piece or a tee), with no
//! balls; a duct seen end on is a circle. What sits on a duct (a plate
//! valve, a silencer, a roof head) is the outline of its body.
//!
//! The 3D model keeps its solids: this is only how a section draws them,
//! in place of their meshes' edges.

use crate::plan::{Pen, PlanItem};
use crate::section::SectionFrame;
use creabim_core::mep::{Pipe, Valve};
use creabim_core::{ElementId, ElementKind, Model};
use glam::{DVec2, DVec3};
use std::collections::{HashMap, HashSet};

/// Points on a ring when it is projected.
const RING: usize = 32;

/// Whether a section draws the element here: a duct, or what sits on one.
pub fn is_air(model: &Model, id: ElementId) -> bool {
    match model.get(id).map(|e| &e.kind) {
        Some(ElementKind::Pipe(p)) => p.kind().is_air(),
        Some(ElementKind::Valve(v)) => v.host(model).is_some_and(|p| p.kind().is_air()),
        _ => false,
    }
}

/// How one end of a duct's outline ends.
#[derive(Clone, Copy, Debug)]
enum End {
    /// Closed by a line across: a free end, or where the view cuts it.
    Cap,
    /// Open: it runs on into the next piece.
    Open,
    /// Open, mitred to the piece that leaves the node the way given
    /// (in the drawing).
    Mitre(DVec2),
    /// Open, short of the node by this much: a branch into a wider duct.
    Trim(f64),
    /// Closed past the node by the outline's own half width: an elbow
    /// turning to or from the viewer, the bend's outline seen side on.
    Past,
}

/// The ducts and what sits on them, of `ids`, in the section from
/// `start` to `end`, `depth` deep, in its stretches (from, to, aside).
/// `mm` is a paper millimetre in the model's metres.
pub fn items(
    model: &Model,
    ids: &HashSet<ElementId>,
    start: DVec2,
    end: DVec2,
    depth: f64,
    stretches: &[(f64, f64, f64)],
    mm: f64,
) -> Vec<PlanItem> {
    let base = SectionFrame::new(start, end, depth);
    let flows = crate::mep::air_flows(model);
    let nodes = nodes(model);
    let mut out = vec![];
    let mut ordered: Vec<ElementId> = ids.iter().copied().collect();
    ordered.sort();
    for &(from, to, aside) in stretches {
        let frame = SectionFrame {
            origin: base.origin + base.look * aside,
            ..base
        };
        let view = View {
            frame,
            depth,
            x: (from, to),
        };
        for id in &ordered {
            match model.get(*id).map(|e| &e.kind) {
                Some(ElementKind::Pipe(p)) if p.kind().is_air() => duct(
                    model,
                    *id,
                    p,
                    &view,
                    &nodes,
                    flows.get(id).copied(),
                    mm,
                    &mut out,
                ),
                Some(ElementKind::Valve(v)) => valve(model, *id, v, &view, &mut out),
                _ => {}
            }
        }
    }
    out
}

struct View {
    frame: SectionFrame,
    depth: f64,
    x: (f64, f64),
}

impl View {
    /// World point → (along, height, depth in front of the cut).
    fn at(&self, p: DVec3) -> DVec3 {
        self.frame.project(p)
    }

    /// A direction in the world as the drawing shows it.
    fn dir(&self, v: DVec3) -> DVec2 {
        DVec2::new(v.truncate().dot(self.frame.along), v.z)
    }

    /// Whether a projected point is in the view's slab.
    fn inside(&self, q: DVec3) -> bool {
        (-1e-6..=self.depth + 1e-6).contains(&q.z)
            && (self.x.0 - 1e-6..=self.x.1 + 1e-6).contains(&q.x)
    }

    /// The part of the projected segment `a`..`b` in the view's slab, as
    /// the parameters along it (Liang–Barsky).
    fn clip(&self, a: DVec3, b: DVec3) -> Option<(f64, f64)> {
        let d = b - a;
        let (mut t0, mut t1) = (0.0_f64, 1.0_f64);
        for (p, q) in [
            (-d.z, a.z),
            (d.z, self.depth - a.z),
            (-d.x, a.x - self.x.0),
            (d.x, self.x.1 - a.x),
        ] {
            if p.abs() < 1e-12 {
                if q < -1e-6 {
                    return None;
                }
            } else {
                let r = q / p;
                if p < 0.0 {
                    t0 = t0.max(r);
                } else {
                    t1 = t1.min(r);
                }
            }
        }
        (t0 < t1 - 1e-9).then_some((t0, t1))
    }
}

/// The air pipes at each node: (pipe, its far end, its radius), insulation
/// left out.
type Nodes = HashMap<[i64; 3], Vec<(ElementId, DVec3, f64)>>;

fn nodes(model: &Model) -> Nodes {
    use creabim_services::fittings::key;
    let mut map: Nodes = HashMap::new();
    for e in model.iter() {
        let ElementKind::Pipe(p) = &e.kind else {
            continue;
        };
        if !p.kind().is_air() {
            continue;
        }
        let (a, b) = crate::mep::ends(model, p);
        if a.distance(b) < 1e-6 {
            continue;
        }
        let r = half(p);
        map.entry(key(a)).or_default().push((e.id, b, r));
        map.entry(key(b)).or_default().push((e.id, a, r));
    }
    map
}

/// Half a duct's width (a round one's radius), m.
fn half(p: &Pipe) -> f64 {
    p.section_m().0 / 2.0
}

fn line(id: ElementId, a: DVec2, b: DVec2) -> PlanItem {
    PlanItem::Line {
        id,
        pen: Pen::Projection,
        a,
        b,
    }
}

fn dashed(id: ElementId, points: Vec<DVec2>, rgb: [f32; 3]) -> PlanItem {
    PlanItem::Curve {
        id,
        points,
        rgb,
        dashed: true,
        width: 0.0,
    }
}

/// The duct `p`: its outline, its insulation's, its axis.
#[allow(clippy::too_many_arguments)]
fn duct(
    model: &Model,
    id: ElementId,
    p: &Pipe,
    view: &View,
    nodes: &Nodes,
    flow: Option<bool>,
    mm: f64,
    out: &mut Vec<PlanItem>,
) {
    use crate::mep::Joint;
    let (a, b) = crate::mep::ends(model, p);
    if a.distance(b) < 1e-6 {
        return;
    }
    let rgb = crate::mep::color(p);
    let ins = p.insulation_mm.max(0.0) / 1000.0;
    let r = half(p);
    let js = crate::mep::joints(model, p);
    let (mut a3, mut b3) = (a, b);
    let mut arcs = vec![];
    for (i, j) in js.iter().enumerate() {
        if let Joint::Bend { at, arc, owner } = j {
            if i == 0 {
                a3 = *at;
            } else {
                b3 = *at;
            }
            if *owner {
                arcs.push(arc.clone());
            }
        }
    }
    // a rectangular duct: the outline of its box, piece by piece
    if p.height_mm.is_some() {
        let (w, h) = p.section_m();
        for (grow, dash) in [(0.0, false), (ins, true)] {
            if dash && grow <= 0.0 {
                continue;
            }
            if let Some(hull) = box_outline(view, a3, b3, w / 2.0 + grow, h / 2.0 + grow) {
                if dash {
                    let mut pts = hull.clone();
                    pts.push(hull[0]);
                    out.push(dashed(id, pts, rgb));
                } else {
                    for k in 0..hull.len() {
                        out.push(line(id, hull[k], hull[(k + 1) % hull.len()]));
                    }
                }
            }
        }
        axis(id, view, a3, b3, flow, mm, out);
        return;
    }
    let (qa, qb) = (view.at(a3), view.at(b3));
    if let Some((t0, t1)) = view.clip(qa, qb) {
        let (pa3, pb3) = (qa.lerp(qb, t0), qa.lerp(qb, t1));
        let (pa, pb) = (pa3.truncate(), pb3.truncate());
        if pa.distance(pb) < 1e-4 {
            // seen end on: a circle, the insulation's dashed round it
            out.extend(circle(id, pa, r));
            if ins > 0.0 {
                out.push(dashed(id, ring2(pa, r + ins, true), rgb));
            }
        } else {
            let d = (pb - pa).normalize();
            let first = if t0 > 1e-9 {
                End::Cap
            } else {
                end_of(model, view, nodes, id, p, &js[0], a, b, d)
            };
            let last = if t1 < 1.0 - 1e-9 {
                End::Cap
            } else {
                end_of(model, view, nodes, id, p, &js[1], b, a, -d)
            };
            // broken where a device (a fan) stands in for it, each break
            // closed
            let len = a3.distance(b3);
            let mut pieces = vec![(t0, t1, first, last)];
            if len > 1e-9 {
                let along = (b3 - a3) / len;
                for (g0, g1) in crate::mep::air_gaps(model, p, a3, along) {
                    let (g0, g1) = (g0 / len, g1 / len);
                    pieces = pieces
                        .into_iter()
                        .flat_map(|(u0, u1, e0, e1)| {
                            if g1 <= u0 || g0 >= u1 {
                                return vec![(u0, u1, e0, e1)];
                            }
                            [(u0, g0, e0, End::Cap), (g1, u1, End::Cap, e1)]
                                .into_iter()
                                .filter(|x| x.1 - x.0 > 1e-6)
                                .collect()
                        })
                        .collect();
                }
            }
            for (u0, u1, e0, e1) in pieces {
                let (s0, s1) = (qa.lerp(qb, u0).truncate(), qa.lerp(qb, u1).truncate());
                for (rr, dash) in [(r, false), (r + ins, true)] {
                    if dash && ins <= 0.0 {
                        continue;
                    }
                    outline(id, &[s0, s1], rr, [e0, e1], dash.then_some(rgb), out);
                }
            }
        }
    }
    axis(id, view, a3, b3, flow, mm, out);
    // its bend, an arc
    for arc in arcs {
        let q: Vec<DVec3> = arc.iter().map(|x| view.at(*x)).collect();
        if !q.iter().all(|x| view.inside(*x)) {
            continue;
        }
        let pts: Vec<DVec2> = q.iter().map(|x| x.truncate()).collect();
        for (rr, dash) in [(r, false), (r + ins, true)] {
            if dash && ins <= 0.0 {
                continue;
            }
            outline(
                id,
                &pts,
                rr,
                [End::Open, End::Open],
                dash.then_some(rgb),
                out,
            );
        }
        out.extend(pts.windows(2).map(|w| axis_line(id, w[0], w[1])));
    }
}

/// How the duct's end at `node` (the other end `far`) ends, by what
/// meets it there; `d` the way the duct leaves the node in the drawing.
#[allow(clippy::too_many_arguments)]
fn end_of(
    model: &Model,
    view: &View,
    nodes: &Nodes,
    id: ElementId,
    p: &Pipe,
    joint: &crate::mep::Joint,
    node: DVec3,
    far: DVec3,
    d: DVec2,
) -> End {
    use crate::mep::Joint;
    let _ = model;
    match joint {
        Joint::Free => End::Cap,
        Joint::Bend { .. } => End::Open,
        Joint::Elbow { to, .. } => {
            let e = view.dir(*to);
            if e.length() < 1e-6 {
                End::Past
            } else {
                End::Mitre(e.normalize())
            }
        }
        Joint::Node { .. } => {
            let own = (far - node).normalize_or_zero();
            let r = half(p);
            let others: Vec<(DVec3, f64)> = nodes
                .get(&creabim_services::fittings::key(node))
                .map(|v| {
                    v.iter()
                        .filter(|(o, _, _)| *o != id)
                        .map(|(_, f, rr)| ((*f - node).normalize_or_zero(), *rr))
                        .collect()
                })
                .unwrap_or_default();
            let straight = 5.0_f64.to_radians().cos();
            // runs on straight into another piece: open; a step where it
            // goes on narrower
            if let Some(&(_, ro)) = others.iter().find(|(u, _)| u.dot(own) < -straight) {
                return if r > ro + 0.0005 { End::Cap } else { End::Open };
            }
            // a branch: stops at the wider duct's outline
            match others
                .iter()
                .filter(|(_, rr)| *rr >= r - 1e-6)
                .max_by(|x, y| x.1.total_cmp(&y.1))
            {
                Some(&(u, ro)) => {
                    let m = view.dir(u);
                    let sin = if m.length() < 1e-6 {
                        1.0
                    } else {
                        d.perp_dot(m.normalize()).abs().max(0.2)
                    };
                    End::Trim(ro / sin)
                }
                None => End::Open,
            }
        }
    }
}

/// The outline of a round duct along `pts` (the drawing), `r` either
/// side, mitred at its bends, ended as `ends` say; dashed in `rgb` when
/// given (the insulation's), else the duct's own lines.
fn outline(
    id: ElementId,
    pts: &[DVec2],
    r: f64,
    ends: [End; 2],
    dash: Option<[f32; 3]>,
    out: &mut Vec<PlanItem>,
) {
    let mut pts: Vec<DVec2> = pts.to_vec();
    pts.dedup_by(|x, y| x.distance(*y) < 1e-6);
    let n = pts.len();
    if n < 2 {
        return;
    }
    // trimmed ends
    let len0 = pts[0].distance(pts[1]);
    let len1 = pts[n - 2].distance(pts[n - 1]);
    let d0 = (pts[1] - pts[0]).normalize();
    let dl = (pts[n - 1] - pts[n - 2]).normalize();
    match ends[0] {
        End::Trim(t) => pts[0] += d0 * t.min(len0 * 0.9),
        End::Past => pts[0] -= d0 * r,
        _ => {}
    }
    match ends[1] {
        End::Trim(t) => pts[n - 1] -= dl * t.min(len1 * 0.9),
        End::Past => pts[n - 1] += dl * r,
        _ => {}
    }
    let pts = pts;
    let dir = |i: usize| (pts[i + 1] - pts[i]).normalize();
    let mitre = |n_in: DVec2, n_out: DVec2| {
        let c = 1.0 + n_in.dot(n_out);
        (c > 0.05).then(|| (n_in + n_out) / c)
    };
    let mut sides = vec![];
    for s in [1.0, -1.0] {
        let mut side = Vec::with_capacity(n);
        for (i, pt) in pts.iter().enumerate() {
            let off = if i == 0 {
                let n_out = dir(0).perp();
                match ends[0] {
                    End::Mitre(e) => mitre((-e).perp(), n_out).unwrap_or(n_out),
                    _ => n_out,
                }
            } else if i == n - 1 {
                let n_in = dir(n - 2).perp();
                match ends[1] {
                    End::Mitre(e) => mitre(n_in, e.perp()).unwrap_or(n_in),
                    _ => n_in,
                }
            } else {
                let (n_in, n_out) = (dir(i - 1).perp(), dir(i).perp());
                mitre(n_in, n_out).unwrap_or(n_out)
            };
            side.push(*pt + off * s * r);
        }
        sides.push(side);
    }
    let mut paths: Vec<Vec<DVec2>> = sides.clone();
    for (k, e) in ends.iter().enumerate() {
        if matches!(e, End::Cap | End::Past) {
            let i = if k == 0 { 0 } else { n - 1 };
            paths.push(vec![sides[0][i], sides[1][i]]);
        }
    }
    for path in paths {
        match dash {
            Some(rgb) => out.push(dashed(id, path, rgb)),
            None => out.extend(path.windows(2).map(|w| line(id, w[0], w[1]))),
        }
    }
}

/// The duct's axis, thin dash-dot, with an arrow the way the air runs
/// on longer pieces (as [`crate::mep::duct_plan`] draws it in plan).
fn axis(
    id: ElementId,
    view: &View,
    a: DVec3,
    b: DVec3,
    flow: Option<bool>,
    mm: f64,
    out: &mut Vec<PlanItem>,
) {
    let (qa, qb) = (view.at(a), view.at(b));
    let Some((t0, t1)) = view.clip(qa, qb) else {
        return;
    };
    let (pa, pb) = (qa.lerp(qb, t0).truncate(), qa.lerp(qb, t1).truncate());
    if pa.distance(pb) < 1e-4 {
        return;
    }
    out.push(axis_line(id, pa, pb));
    if let Some(fwd) = flow {
        let d = if fwd { pb - pa } else { pa - pb }.normalize();
        let len = 2.0 * mm;
        if pa.distance(pb) > 4.0 * len {
            let tip = (pa + pb) / 2.0 + d * len / 2.0;
            let solid = creabim_core::LineLook {
                pen: creabim_core::LinePen::Thin,
                kind: creabim_core::LineType::Solid,
            };
            for side in [1.0, -1.0] {
                out.push(PlanItem::Line {
                    id,
                    pen: Pen::Drafted(solid),
                    a: tip,
                    b: tip - d * len + d.perp() * side * len * 0.4,
                });
            }
        }
    }
}

fn axis_line(id: ElementId, a: DVec2, b: DVec2) -> PlanItem {
    PlanItem::Line {
        id,
        pen: Pen::Drafted(creabim_core::LineLook {
            pen: creabim_core::LinePen::Thin,
            kind: creabim_core::LineType::DashDot,
        }),
        a,
        b,
    }
}

/// A circle of radius `r` round `c`, closed when `closed`.
fn ring2(c: DVec2, r: f64, closed: bool) -> Vec<DVec2> {
    let n = if closed { RING + 1 } else { RING };
    (0..n)
        .map(|i| {
            let t = i as f64 / RING as f64 * std::f64::consts::TAU;
            c + DVec2::new(t.cos(), t.sin()) * r
        })
        .collect()
}

fn circle(id: ElementId, c: DVec2, r: f64) -> Vec<PlanItem> {
    let pts = ring2(c, r, true);
    pts.windows(2).map(|w| line(id, w[0], w[1])).collect()
}

/// The ring of radius `r` round `c` square to the unit `d`, in the world.
fn ring3(c: DVec3, d: DVec3, r: f64) -> Vec<DVec3> {
    let side = if d.truncate().length() > 1e-9 {
        DVec3::Z.cross(d).normalize()
    } else {
        DVec3::X
    };
    let up = d.cross(side).normalize();
    (0..RING)
        .map(|i| {
            let t = i as f64 / RING as f64 * std::f64::consts::TAU;
            c + (side * t.cos() + up * t.sin()) * r
        })
        .collect()
}

/// The convex hull of points, anticlockwise (Andrew's monotone chain).
pub(crate) fn hull(mut pts: Vec<DVec2>) -> Vec<DVec2> {
    pts.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
    pts.dedup_by(|a, b| a.distance(*b) < 1e-9);
    if pts.len() < 3 {
        return pts;
    }
    let cross = |o: DVec2, a: DVec2, b: DVec2| (a - o).perp_dot(b - o);
    let mut lower: Vec<DVec2> = vec![];
    for p in &pts {
        while lower.len() >= 2 && cross(lower[lower.len() - 2], lower[lower.len() - 1], *p) <= 0.0 {
            lower.pop();
        }
        lower.push(*p);
    }
    let mut upper: Vec<DVec2> = vec![];
    for p in pts.iter().rev() {
        while upper.len() >= 2 && cross(upper[upper.len() - 2], upper[upper.len() - 1], *p) <= 0.0 {
            upper.pop();
        }
        upper.push(*p);
    }
    lower.pop();
    upper.pop();
    lower.extend(upper);
    lower
}

/// The outline of a solid of rings (a cylinder, a disc), seen in the
/// view: the hull of its projected rings; none when it lies outside.
fn rings_outline(view: &View, rings: &[(DVec3, f64)], d: DVec3) -> Option<Vec<DVec2>> {
    let c = rings.iter().map(|x| x.0).sum::<DVec3>() / rings.len() as f64;
    if !view.inside(view.at(c)) {
        return None;
    }
    let pts: Vec<DVec2> = rings
        .iter()
        .flat_map(|(c, r)| ring3(*c, d, *r))
        .map(|p| view.at(p).truncate())
        .collect();
    let h = hull(pts);
    (h.len() >= 3).then_some(h)
}

/// A rectangular duct's box from `a` to `b`, `hw` and `hh` either side
/// (its width level, its height upright), seen in the view.
fn box_outline(view: &View, a: DVec3, b: DVec3, hw: f64, hh: f64) -> Option<Vec<DVec2>> {
    let (qa, qb) = (view.at(a), view.at(b));
    let (t0, t1) = view.clip(qa, qb)?;
    let (a, b) = (a.lerp(b, t0), a.lerp(b, t1));
    let d = (b - a).normalize_or_zero();
    if d == DVec3::ZERO {
        return None;
    }
    let side = if d.truncate().length() > 1e-9 {
        DVec3::Z.cross(d).normalize()
    } else {
        DVec3::X
    };
    let up = d.cross(side).normalize();
    let mut pts = vec![];
    for end in [a, b] {
        for (s, t) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            pts.push(view.at(end + side * s * hw + up * t * hh).truncate());
        }
    }
    let h = hull(pts);
    (h.len() >= 3).then_some(h)
}

/// What sits on a duct, by its body's outline: piece by piece, the
/// solid the 3D model shows ([`crate::valves::air_body`]).
fn valve(model: &Model, id: ElementId, v: &Valve, view: &View, out: &mut Vec<PlanItem>) {
    let Some((rings, d)) = crate::valves::air_body(model, v) else {
        return;
    };
    // what lies within the duct (a valve's neck, a fan's spigots) is not
    // seen
    let duct = v.host(model).map_or(0.0, half);
    let mut parts: Vec<Vec<DVec2>> = vec![];
    for w in rings.windows(2) {
        if w[0].0.distance(w[1].0) < 1e-9 || w[0].1.max(w[1].1) <= duct + 1e-6 {
            continue;
        }
        if let Some(h) = rings_outline(view, w, d) {
            parts.push(h);
        }
    }
    for h in parts {
        for k in 0..h.len() {
            out.push(line(id, h[k], h[(k + 1) % h.len()]));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(items: &[PlanItem]) -> Vec<(DVec2, DVec2)> {
        items
            .iter()
            .filter_map(|it| match it {
                PlanItem::Line {
                    pen: Pen::Projection,
                    a,
                    b,
                    ..
                } => Some((*a, *b)),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn a_straight_duct_is_two_lines_and_its_caps() {
        let mut out = vec![];
        let id = ElementId::new();
        outline(
            id,
            &[DVec2::ZERO, DVec2::new(2.0, 0.0)],
            0.05,
            [End::Cap, End::Cap],
            None,
            &mut out,
        );
        let ls = lines(&out);
        assert_eq!(ls.len(), 4);
        assert!(ls
            .iter()
            .any(|(a, b)| (a.y - 0.05).abs() < 1e-9 && (b.y - 0.05).abs() < 1e-9));
        assert!(ls
            .iter()
            .any(|(a, b)| (a.y + 0.05).abs() < 1e-9 && (b.y + 0.05).abs() < 1e-9));
    }

    #[test]
    fn an_elbow_is_mitred() {
        // along x into the node at the origin, then up
        let mut out = vec![];
        let id = ElementId::new();
        outline(
            id,
            &[DVec2::new(-1.0, 0.0), DVec2::ZERO],
            0.05,
            [End::Cap, End::Mitre(DVec2::Y)],
            None,
            &mut out,
        );
        let ls = lines(&out);
        // the outer corner at (0.05, -0.05), the inner at (-0.05, 0.05)
        let ends: Vec<DVec2> = ls.iter().map(|l| l.1).collect();
        assert!(ends
            .iter()
            .any(|p| p.distance(DVec2::new(0.05, -0.05)) < 1e-9));
        assert!(ends
            .iter()
            .any(|p| p.distance(DVec2::new(-0.05, 0.05)) < 1e-9));
    }

    #[test]
    fn hull_of_a_square_and_its_middle() {
        let h = hull(vec![
            DVec2::ZERO,
            DVec2::X,
            DVec2::ONE,
            DVec2::Y,
            DVec2::splat(0.5),
        ]);
        assert_eq!(h.len(), 4);
    }
}
