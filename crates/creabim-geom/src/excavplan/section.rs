//! The vertical section of the excavations: the ground dug along a line,
//! without the building. What is cut very thick over the hatch of
//! undisturbed ground, the ground as it was over the pit a thin dash and
//! two dots, the figures behind dashed where the ground hides them, the
//! bearing outer walls' outside a thick dash and two dots, the slopes
//! 1 : n. It is a section view marked as the excavations'
//! ([`is_section`]), so its line is moved in the plan like any other's.

use super::{axes, dug, span, walls, EDGE, GROUND, OUTLINE, WALLS};
use crate::annotate::Projector;
use crate::plan::{Pen, PlanItem};
use creabim_core::earthworks::{slope_ring, Dug, Ground, Trench, Work};
use creabim_core::polygon::contains;
use creabim_core::{
    Dimension, Element, ElementId, ElementKind, HostPoint, LineLook, LinePen, LineType, Model,
    View, ViewKind,
};
use glam::DVec2;

/// The ground a section shows dug: by the pits, before the levelling; where
/// there is none, the trenches are dug from what the levelling cuts.
fn ground_of(model: &Model) -> Dug {
    let all = Dug::of(model);
    if all.pits().next().is_some() {
        return all.pits_only();
    }
    all
}

/// A figure's bottom behind the section, hidden by the ground.
pub(super) const COVERED: Pen = Pen::Drafted(LineLook {
    pen: LinePen::Medium,
    kind: LineType::Dashed,
});

/// Bottoms at one level behind a section: a footing dug for, the level and
/// the stretches along the section's line.
type Behind = (ElementId, f64, Vec<(f64, f64)>);

/// Half the width of an edge's two sides.
const E: f64 = 1e-5;

/// Is `v` a section of the excavations?
pub fn is_section(v: &View) -> bool {
    matches!(v.kind, ViewKind::Section { cut: true, .. })
        && v.callout.is_none()
        && v.graphics.range.excavation
}

/// The sections of the excavations.
pub fn sections(model: &Model) -> Vec<ElementId> {
    model
        .iter()
        .filter(|e| matches!(&e.kind, ElementKind::View(v) if is_section(v)))
        .map(|e| e.id)
        .collect()
}

/// Where a line from `a` along `d` (a unit vector) crosses `outline`, m
/// from `a`, in order.
fn crossings(outline: &[DVec2], a: DVec2, d: DVec2) -> Vec<f64> {
    let mut out: Vec<f64> = (0..outline.len())
        .filter_map(|i| cross(outline[i], outline[(i + 1) % outline.len()], a, d))
        .collect();
    out.sort_by(f64::total_cmp);
    out
}

/// Where the line from `a` along `d` crosses the segment `p` → `q`.
fn cross(p: DVec2, q: DVec2, a: DVec2, d: DVec2) -> Option<f64> {
    let (sp, sq) = (d.perp_dot(p - a), d.perp_dot(q - a));
    ((sp > 0.0) != (sq > 0.0)).then(|| (p + (q - p) * (sp / (sp - sq)) - a).dot(d))
}

/// What a section cuts, along its line.
struct Cut {
    start: DVec2,
    d: DVec2,
    len: f64,
    ground: Dug,
    trenches: Vec<Trench>,
}

impl Cut {
    fn at(&self, s: f64) -> DVec2 {
        self.start + self.d * s
    }

    /// The bottom of what is dug at `s`.
    fn bottom(&self, s: f64) -> f64 {
        let q = self.at(s);
        self.trenches
            .iter()
            .filter(|t| contains(&t.outline, q))
            .map(|t| t.bottom)
            .fold(self.ground.at(q).unwrap_or(-0.15), f64::min)
    }

    /// Where the ground breaks: every edge crossed, taken from both sides,
    /// the slopes' top edges, and every 100 mm for the terrain between.
    fn stops(&self) -> Vec<f64> {
        let mut out: Vec<f64> = (0..=(self.len / 0.1).ceil() as usize)
            .map(|i| (i as f64 * 0.1).min(self.len))
            .collect();
        let outlines = self.trenches.iter().map(|t| &t.outline);
        for o in outlines.chain(self.ground.pits().map(|p| &p.1.outline)) {
            for s in crossings(o, self.start, self.d) {
                out.extend([s - E, s + E]);
            }
        }
        out.sort_by(f64::total_cmp);
        let digs = |s: f64| self.ground.is_dug(self.at(s));
        let mut tops = vec![];
        for w in out.windows(2) {
            let was = digs(w[0]);
            if was == digs(w[1]) {
                continue;
            }
            let (mut a, mut b) = (w[0], w[1]);
            for _ in 0..30 {
                let m = (a + b) / 2.0;
                if digs(m) == was {
                    a = m;
                } else {
                    b = m;
                }
            }
            tops.push(b);
        }
        out.extend(tops);
        out.retain(|s| (0.0..=self.len).contains(s));
        out.sort_by(f64::total_cmp);
        out.dedup();
        out
    }
}

/// The section `v` as drawn.
pub fn section(model: &Model, id: ElementId, v: &View) -> Vec<PlanItem> {
    let ViewKind::Section {
        start, end, depth, ..
    } = v.kind
    else {
        return vec![];
    };
    let (Some(frame), Some(d)) = (Projector::of(model, v), (end - start).try_normalize()) else {
        return vec![];
    };
    let mm = v.scale / 1000.0;
    let cut = Cut {
        start,
        d,
        len: start.distance(end),
        ground: ground_of(model),
        trenches: dug(model),
    };
    let len = cut.len;
    let to = |s: f64, z: f64| frame.project(cut.at(s).extend(z));
    let stops = cut.stops();
    let profile = simplified(stops.iter().map(|s| DVec2::new(*s, cut.bottom(*s))));
    let was = |s: f64| cut.ground.before(cut.at(s));
    let low = profile.iter().map(|p| p.y).fold(f64::INFINITY, f64::min);
    let high = stops
        .iter()
        .filter_map(|s| was(*s))
        .chain(profile.iter().map(|p| p.y))
        .fold(f64::NEG_INFINITY, f64::max);
    let mut items = vec![];
    let mut soil: Vec<DVec2> = profile.iter().map(|p| to(p.x, p.y)).collect();
    soil.extend([to(len, low - 1.0), to(0.0, low - 1.0)]);
    items.push(PlanItem::Fill {
        id,
        points: soil,
        hatch: creabim_core::Hatch::Ground,
        rgb: None,
    });
    let mut line = |pen: Pen, a: DVec2, b: DVec2, id: ElementId| {
        let (a, b) = (to(a.x, a.y), to(b.x, b.y));
        items.push(PlanItem::Line { id, pen, a, b })
    };
    for w in profile.windows(2) {
        line(EDGE, w[0], w[1], id);
    }
    // the ground as it was, over what is dug
    let mut runs: Vec<Vec<DVec2>> = vec![vec![]];
    for s in &stops {
        let open = was(*s).filter(|z| *z > cut.bottom(*s) - 1e-3 && cut.dug_near(*s));
        let last = runs.len() - 1;
        match open {
            Some(z) => runs[last].push(DVec2::new(*s, z)),
            None if !runs[last].is_empty() => runs.push(vec![]),
            None => {}
        }
    }
    let runs: Vec<Vec<DVec2>> = runs
        .into_iter()
        .map(simplified)
        .filter(|r| r.len() > 1)
        .collect();
    for w in runs.iter().flat_map(|r| r.windows(2)) {
        line(Pen::Overhead, w[0], w[1], id);
    }
    // the figures behind: their bottoms, hidden under the ground
    let look = d.perp();
    let along = |o: &[DVec2]| {
        let (a, b) = span(o.iter().copied(), d);
        (a - start.dot(d), b - start.dot(d))
    };
    let mut hidden: Vec<Behind> = vec![];
    for t in &cut.trenches {
        let (n0, n1) = span(t.outline.iter().copied(), look);
        if n1 - start.dot(look) < 0.01 || n0 - start.dot(look) > depth {
            continue;
        }
        let (a, b) = along(&t.outline);
        let (a, b) = (a.max(0.0), b.min(len));
        if a >= b {
            continue;
        }
        match hidden.iter_mut().find(|h| (h.1 - t.bottom).abs() < 1e-3) {
            Some(h) => h.2.push((a, b)),
            None => hidden.push((t.id, t.bottom, vec![(a, b)])),
        }
    }
    for (tid, z, spans) in &hidden {
        // each stretch once, where the ground cut stands before it
        let mut ends: Vec<f64> = profile.iter().map(|p| p.x).collect();
        ends.extend(spans.iter().flat_map(|s| [s.0, s.1]));
        ends.sort_by(f64::total_cmp);
        for w in ends.windows(2) {
            let m = (w[0] + w[1]) / 2.0;
            let in_one = spans.iter().any(|s| s.0 < m && m < s.1);
            if in_one && w[1] - w[0] > 0.01 && cut.bottom(m) > z + 0.01 {
                line(COVERED, DVec2::new(w[0], *z), DVec2::new(w[1], *z), *tid);
            }
        }
    }
    // the pits' far top edge, seen over their bottom
    let pits: Vec<(ElementId, &Work)> = cut.ground.pits().collect();
    if let Some(g) = terrain(model) {
        for (pid, w) in &pits {
            let ring = slope_ring(w, &g);
            for i in 0..ring.len() {
                let (p, q) = (&ring[i], &ring[(i + 1) % ring.len()]);
                let behind = |x: DVec2| (0.01..=depth).contains(&(x - start).dot(look));
                // (nor one running away from the section)
                let away = (q.1 - p.1).dot(look).abs() > (q.1 - p.1).dot(d).abs();
                if away || !behind(p.1) || !behind(q.1) {
                    continue;
                }
                let a = DVec2::new((p.1 - start).dot(d), p.2);
                let b = DVec2::new((q.1 - start).dot(d), q.2);
                let m = (a + b) / 2.0;
                let inside = [a, b].iter().all(|p| (0.0..=len).contains(&p.x));
                if inside && (b.x - a.x).abs() > 0.02 && m.y > cut.bottom(m.x) + 0.01 {
                    line(OUTLINE, a, b, *pid);
                }
            }
        }
    }
    // the bearing outer walls' outside, up from what is dug
    for (wid, p, q) in walls(model) {
        if let Some(s) = cross(p, q, start, d).filter(|s| (0.0..=len).contains(s)) {
            let (a, b) = (DVec2::new(s, cut.bottom(s)), DVec2::new(s, high + 1.0));
            line(WALLS, a, b, wid);
        }
    }
    let mut words = |at: DVec2, angle: f64, text: String, id: ElementId| {
        items.push(PlanItem::Annotation {
            id,
            item: Box::new(crate::annotation::Annotation {
                shape: crate::annotation::Shape::Along { at, angle },
                text,
                look: crate::annotation::TextLook::default(),
                mm,
            }),
        })
    };
    // PT on the ground as it was, at a third of it
    let long = |r: &[DVec2]| r[r.len() - 1].x - r[0].x;
    if let Some(r) = runs.iter().max_by(|a, b| long(a).total_cmp(&long(b))) {
        let s = r[0].x + long(r) / 3.0;
        let z = was(s).unwrap_or(high);
        // (with topsoil stripped the work starts lower)
        let stripped = pits.iter().any(|p| p.1.topsoil > 0.0);
        let text = if stripped { "PT" } else { "PP = PT" };
        words(to(s, z) - DVec2::Y * 2.2 * mm, 0.0, text.into(), id);
    }
    for (pid, w) in pits.iter().filter(|p| p.1.slope > 0.0) {
        for p in profile.windows(2) {
            let (a, b) = (p[0], p[1]);
            let foot = a.y.min(b.y);
            let mid = cut.at((a.x + b.x) / 2.0);
            // a slope of this pit, not a trench's wall or its bottom
            if (b.x - a.x).abs() < 0.05
                || (b.y - a.y).abs() < 0.1
                || (foot - w.z).abs() > 0.05
                || contains(&w.outline, mid)
                || !cut.ground.is_dug(mid)
            {
                continue;
            }
            let (pa, pb) = (to(a.x, a.y), to(b.x, b.y));
            let dir = (pb - pa).normalize_or(DVec2::X);
            let text = format!("1 : {}", super::ratio(w.slope));
            let wide = 9.0 * mm;
            if pa.distance(pb) > wide * 1.3 {
                let up = if dir.x < 0.0 { -dir.perp() } else { dir.perp() };
                words((pa + pb) / 2.0 + up * 2.4 * mm, dir.to_angle(), text, *pid);
            } else {
                // a short slope: level in the pit, by its foot
                let (foot, top) = if pa.y < pb.y { (pa, pb) } else { (pb, pa) };
                let off = DVec2::new(
                    (foot.x - top.x).signum() * (wide / 2.0 + 2.0 * mm),
                    2.0 * mm,
                );
                words(foot + off, 0.0, text, *pid);
            }
        }
    }
    items
}

impl Cut {
    /// Is something dug at `s`, or right beside it (an edge)?
    fn dug_near(&self, s: f64) -> bool {
        [s - 0.002, s, s + 0.002].iter().any(|s| {
            let was = self.ground.before(self.at(*s));
            was.is_some_and(|z| z > self.bottom(*s) + 1e-3)
        })
    }
}

fn terrain(model: &Model) -> Option<Ground> {
    model.iter().find_map(|e| match &e.kind {
        ElementKind::Site(s) => Ground::of(model, s),
        _ => None,
    })
}

/// A profile without the points that lie on the line of their neighbours.
fn simplified(pts: impl IntoIterator<Item = DVec2>) -> Vec<DVec2> {
    let mut out: Vec<DVec2> = vec![];
    for p in pts {
        while let [.., a, b] = out[..] {
            let l = a.distance(p);
            if l < 1e-9 || ((b - a).perp_dot(p - a) / l).abs() >= 5e-4 {
                break;
            }
            out.pop();
        }
        out.push(p);
    }
    out
}

/// A section across what is dug: square to its longer side, near its
/// middle, where it crosses the most trenches and runs along none.
pub(super) fn section_view(model: &Model, scale: f64) -> Option<View> {
    let all = dug(model);
    let ground = ground_of(model);
    let pits: Vec<(ElementId, Vec<DVec2>)> = ground
        .pits()
        .map(|(id, w)| (id, w.outline.clone()))
        .collect();
    if all.is_empty() && pits.is_empty() {
        return None;
    }
    let (x, y) = axes(&all, &pits);
    let every = || {
        all.iter()
            .flat_map(|t| t.outline.iter())
            .chain(pits.iter().flat_map(|p| p.1.iter()))
            .copied()
    };
    let (sx, sy) = (span(every(), x), span(every(), y));
    // along `d`, moved over `n`; it looks up or to the left of the drawing
    let (d, n, along, over) = if sx.1 - sx.0 >= sy.1 - sy.0 {
        (y, x, sy, sx)
    } else {
        (x, y, sx, sy)
    };
    let half = (over.1 - over.0) / 2.0;
    let score = |o: f64| {
        let a = n * o + d * (along.0 - 2.0);
        let mut score = -(o - over.0 - half).abs() / half;
        for t in &all {
            for w in crossings(&t.outline, a, d).chunks(2) {
                if let [p, q] = w {
                    // (one it runs along is no good)
                    score += if q - p > 1.6 { -5.0 } else { 1.0 };
                }
            }
        }
        score
    };
    let o = (0..=60)
        .map(|i| over.0 + (over.1 - over.0) * (0.2 + 0.01 * i as f64))
        .max_by(|a, b| score(*a).total_cmp(&score(*b)))?;
    // out past the slopes
    let end = |from: f64, sign: f64| {
        let mut s = from + sign;
        while ground.is_dug(n * o + d * s) && (s - from).abs() < 20.0 {
            s += sign * 0.25;
        }
        n * o + d * (s + sign)
    };
    let (a, b) = (end(along.0, -1.0), end(along.1, 1.0));
    let mut v = View::section(a, b, over.1 - over.0 + 5.0, true);
    v.scale = scale;
    v.graphics.range.excavation = true;
    Some(v)
}

/// The levels and depths section `view` starts with: the ground at its
/// ends, the bottoms of the pits and of a trench at each depth cut. They
/// are ordinary marks, the bottoms' kept on their pit or footing.
pub(super) fn section_marks(model: &Model, view: ElementId, v: &View) -> Vec<Element> {
    let ViewKind::Section { start, end, .. } = v.kind else {
        return vec![];
    };
    let Some(frame) = Projector::of(model, v) else {
        return vec![];
    };
    let k = v.scale / 1000.0;
    let len = start.distance(end);
    let d = (end - start).normalize_or(DVec2::X);
    let ground = ground_of(model);
    let all = dug(model);
    let pt = |s: f64, z: f64, host: Option<ElementId>| {
        let p = (start + d * s).extend(z);
        let free = HostPoint::free(frame.project(p));
        match host.and_then(|h| Some((h, crate::annotate::host_frame(model, h)?))) {
            Some((h, f)) => HostPoint {
                host: Some(h),
                body: Some(f.inverse().transform_point3(p)),
                ..free
            },
            None => free,
        }
    };
    let mut spots = vec![];
    let mut depths = vec![];
    for s in [0.3, len - 0.7] {
        if let Some(z) = ground.before(start + d * s) {
            spots.push((pt(s, z, None), Some(GROUND)));
        }
    }
    for (id, w) in ground.pits() {
        let c = crossings(&w.outline, start, d);
        let (Some(a), Some(b)) = (c.first(), c.last()) else {
            continue;
        };
        // where no trench is cut, as near the middle as can be
        let clear = |s: f64| {
            contains(&w.outline, start + d * s)
                && [-1.0, -0.5, 0.0, 0.5, 1.0].iter().all(|e| {
                    let q = start + d * (s + e);
                    !all.iter().any(|t| contains(&t.outline, q))
                })
        };
        let mid = (a + b) / 2.0;
        let free = (0..80)
            .map(|i| mid + (b - a) / 160.0 * i as f64 * if i % 2 == 0 { 1.0 } else { -1.0 })
            .find(|s| clear(*s));
        let Some(s) = free else { continue };
        spots.push((pt(s, w.z, Some(id)), None));
        if let Some(z) = ground.before(start + d * (s - 0.8)) {
            depths.push((pt(s - 0.8, w.z, Some(id)), pt(s - 0.8, z, None)));
        }
    }
    let mut seen: Vec<f64> = vec![];
    for t in &all {
        let c = crossings(&t.outline, start, d);
        let [a, b, ..] = c[..] else { continue };
        if seen.iter().any(|z| (z - t.bottom).abs() < 1e-3) {
            continue;
        }
        seen.push(t.bottom);
        let m = (a + b) / 2.0;
        spots.push((pt(m, t.bottom, Some(t.id)), None));
        if let Some(z) = ground.at(start + d * m) {
            depths.push((pt(a, t.bottom, Some(t.id)), pt(a, z, None)));
        }
    }
    let spots = spots.into_iter().map(|(p, pattern)| {
        let to = HostPoint::free(p.local + DVec2::new(4.0, 6.0) * k);
        let d = Dimension::spot(view, p, to, pattern.map(str::to_string));
        Element::new("Spot level", ElementKind::Dimension(d))
    });
    let depths = depths.into_iter().map(|(a, b)| {
        let mut x = Dimension::linear(view, a, b, 4.0 * k);
        x.back = true;
        Element::new("Dimension", ElementKind::Dimension(x))
    });
    spots.chain(depths).collect()
}

/// The next free letter for a section: C after A-A and B-B.
pub(super) fn letter(model: &Model) -> char {
    let used: Vec<String> = model
        .iter()
        .filter(|e| {
            matches!(&e.kind, ElementKind::View(v)
                if matches!(v.kind, ViewKind::Section { cut: true, .. }))
        })
        .map(|e| crate::markers::number_of(model, e.id))
        .collect();
    ('A'..='Z')
        .find(|c| !used.iter().any(|u| u.starts_with(*c)))
        .unwrap_or('Z')
}
