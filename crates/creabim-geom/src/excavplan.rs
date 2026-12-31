//! The excavation plan ("výkres výkopov", George 2026-12-31: "ryhy
//! generovať do výkresu výkopov … doplniť do podoby, ako má vyzerať"):
//! what is dug before the footings are cast, not the building.
//!
//! - the building is left out: no walls, floors, footings or furniture;
//! - a trench under each strip footing and a shaft under each pad, worked
//!   out from the footings (so they follow them) as the schedule of
//!   earthworks counts them, their edges heavy and joined into one
//!   outline, a heavy dashed line where their bottoms step;
//! - the building pit by [`crate::parts::plan_items`]: its top edge heavy,
//!   its bottom thin, hachures down its slopes;
//! - its marks ([`marks`]) are ordinary dimensions, spot levels and tags,
//!   each changed on its own; the levels read the bottom of what they
//!   stand on, or the ground as it was;
//! - its legend ([`legend`]): the lines, the volumes dug and the notes.

use crate::plan::{Pen, PlanItem, PlanView};
use creabim_core::earthworks::{Dug, Trench, Work};
use creabim_core::footing::FootingKind;
use creabim_core::polygon::contains;
use creabim_core::visibility::Category;
use creabim_core::words::tr;
use creabim_core::{
    Dimension, DimensionKind, Element, ElementId, ElementKind, HostPoint, LineLook, LinePen,
    LineType, Model, ScheduleCategory, Site, Tag, Transaction, View, ViewKind,
};
use glam::DVec2;

/// The edge of what is dug.
pub const EDGE: Pen = Pen::Drafted(LineLook {
    pen: LinePen::VeryThick,
    kind: LineType::Solid,
});

/// The original ground's level.
pub const GROUND: &str = "PT {elevation}";

/// The notes a legend of excavations starts with, each switchable.
pub const NOTES: [&str; 5] = [
    "before digging, have the underground networks staked out by their operators",
    "the dimensions and levels of the excavations are without working space and shoring; the trenches are drawn with vertical walls along the footings",
    "dig the last layer above the footing bottom by hand just before concreting, do not leave the footing bottom open to rain and frost",
    "have the footing bottom taken over by the structural engineer or a geologist before concreting",
    "PT = original ground, heights from ±0,000",
];

/// Is `v` an excavation plan?
pub fn is_plan(v: &View) -> bool {
    matches!(v.kind, ViewKind::Plan { .. }) && v.graphics.range.excavation
}

/// Is `view` the legend of an excavation plan: a legend of materials
/// marked as one?
pub fn is_legend(model: &Model, view: ElementId) -> bool {
    matches!(model.get(view).map(|e| &e.kind), Some(ElementKind::View(v))
        if v.graphics.range.excavation
            && matches!(v.kind, ViewKind::Schedule { category: ScheduleCategory::MaterialLegend, .. }))
}

/// The trenches and shafts the plan draws: those really dug.
fn dug(model: &Model) -> Vec<Trench> {
    let mut all = creabim_core::earthworks::trenches(model);
    all.retain(|t| t.depth > 0.005);
    all
}

/// The height a spot level reads in an excavation plan: on a footing the
/// bottom of its trench, on a pit (or on the terrain in it) the pit's
/// surface, on or off the terrain else the ground as it was.
pub fn height(model: &Model, host: Option<ElementId>, at: DVec2) -> Option<f64> {
    match host.and_then(|h| model.get(h)).map(|e| &e.kind) {
        Some(ElementKind::Footing(f)) => Some(f.top(model) - f.thickness),
        None => Dug::of(model).at(at),
        Some(ElementKind::Site(s)) if s.boundary().is_some() => Dug::of(model).at(at),
        _ => None,
    }
}

/// What a tag on a building pit reads: its name and its slopes, 1:n.
pub fn pit_text(model: &Model, e: &Element, s: &Site) -> Option<String> {
    let w = Work::of(model, s).filter(|w| w.pit)?;
    let slope = if w.slope > 0.0 {
        let mut n = format!("{:.2}", w.slope);
        while n.ends_with('0') {
            n.pop();
        }
        let n = n.trim_end_matches('.').replace('.', ",");
        tr("slopes 1:{}").replace("{}", &n)
    } else {
        tr("vertical walls")
    };
    Some(format!("{}\n{slope}", tr(&e.name)))
}

/// The edges of the trenches: joined where they run into each other at one
/// depth, the deeper one's edge (true) where their bottoms step.
fn edges(all: &[Trench]) -> Vec<(ElementId, DVec2, DVec2, bool)> {
    const PAST: f64 = 0.005;
    let mut out: Vec<(ElementId, DVec2, DVec2, bool)> = vec![];
    for (k, t) in all.iter().enumerate() {
        let o = &t.outline;
        let ccw = creabim_core::polygon::signed_area2(o) > 0.0;
        for i in 0..o.len() {
            let (a, b) = (o[i], o[(i + 1) % o.len()]);
            let (d, len) = (b - a, a.distance(b));
            if len < 1e-9 {
                continue;
            }
            let away = if ccw { -d.perp() } else { d.perp() } / len;
            // cut where the others' edges cross it or end on it
            let mut ts = vec![0.0, 1.0];
            for (_, q) in all.iter().enumerate().filter(|(j, _)| *j != k) {
                let q = &q.outline;
                for m in 0..q.len() {
                    let (p, r) = (q[m], q[(m + 1) % q.len()]);
                    let e = r - p;
                    let den = d.perp_dot(e);
                    if den.abs() > 1e-12 {
                        let (t, u) = ((p - a).perp_dot(e) / den, (p - a).perp_dot(d) / den);
                        if (0.0..=1.0).contains(&t) && (-1e-6..=1.0 + 1e-6).contains(&u) {
                            ts.push(t);
                        }
                    }
                    if (p - a).perp_dot(d).abs() / len < PAST {
                        ts.push(((p - a).dot(d) / (len * len)).clamp(0.0, 1.0));
                    }
                }
            }
            ts.sort_by(f64::total_cmp);
            for w in ts.windows(2) {
                let (p, q) = (a + d * w[0], a + d * w[1]);
                if p.distance(q) < 1e-4 {
                    continue;
                }
                let past = (p + q) / 2.0 + away * PAST;
                let beside = all
                    .iter()
                    .enumerate()
                    .filter(|(j, x)| *j != k && contains(&x.outline, past))
                    .map(|(_, x)| x.bottom)
                    .fold(f64::INFINITY, f64::min);
                if beside <= t.bottom + 1e-3 {
                    continue;
                }
                let step = beside.is_finite();
                match out.last_mut() {
                    Some(l)
                        if l.0 == t.id && l.3 == step && l.2.distance(p) < 1e-4 && {
                            (l.2 - l.1).perp_dot(q - p).abs() < 1e-6
                        } =>
                    {
                        l.2 = q
                    }
                    _ => out.push((t.id, p, q, step)),
                }
            }
        }
    }
    out
}

/// Turn the plan drawn for the excavation plan `v` into it (see the
/// module's notes). `full` is the whole model: the trenches are drawn
/// whatever of the building the view hides, unless it hides the footings.
pub fn apply(model: &Model, full: &Model, v: &View, items: &mut Vec<PlanItem>) {
    items.retain(|it| match model.get(it.id()).map(|e| &e.kind) {
        None => true,
        Some(ElementKind::Site(s)) => Work::of(model, s).is_some(),
        Some(ElementKind::View(x)) => !matches!(x.kind, ViewKind::Section { cut: false, .. }),
        Some(k) => matches!(
            k,
            ElementKind::Grid(_)
                | ElementKind::Guide(_)
                | ElementKind::Level(_)
                | ElementKind::Dimension(_)
                | ElementKind::Tag(_)
                | ElementKind::Note(_)
                | ElementKind::Detail(_)
                | ElementKind::Sketch(_)
        ),
    });
    if v.hidden.hides_category(Category::Footings) {
        return;
    }
    // a footing hidden on its own hides its trench
    let hidden = &v.hidden.elements;
    let shown: Vec<Trench> = dug(full)
        .into_iter()
        .filter(|t| !hidden.contains(&t.id))
        .collect();
    for (id, a, b, step) in edges(&shown) {
        let pen = if step { Pen::HiddenCut } else { EDGE };
        items.push(PlanItem::Line { id, pen, a, b });
    }
}

/// The drawing's two directions: along most of the trenches' length (or a
/// pit's longest edge), pointing right, and square to it.
fn axes(all: &[Trench], pits: &[(ElementId, Vec<DVec2>)]) -> (DVec2, DVec2) {
    let mut dirs: Vec<(DVec2, f64)> = vec![];
    let outlines = all.iter().map(|t| &t.outline);
    for o in outlines.chain(pits.iter().map(|p| &p.1)) {
        for i in 0..o.len() {
            let e = o[(i + 1) % o.len()] - o[i];
            let Some(mut d) = e.try_normalize() else {
                continue;
            };
            // a quarter turn is the same grid
            while d.x <= 1e-9 || d.y < -1e-9 {
                d = d.perp();
            }
            if d.y > d.x + 1e-9 {
                d = -d.perp();
            }
            match dirs.iter_mut().find(|(x, _)| x.dot(d) > 0.9999) {
                Some(x) => x.1 += e.length(),
                None => dirs.push((d, e.length())),
            }
        }
    }
    let d = dirs
        .into_iter()
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .map_or(DVec2::X, |x| x.0);
    (d, d.perp())
}

fn span(pts: impl Iterator<Item = DVec2>, d: DVec2) -> (f64, f64) {
    pts.fold((f64::MAX, f64::MIN), |(lo, hi), p| {
        (lo.min(p.dot(d)), hi.max(p.dot(d)))
    })
}

/// A point of the drawing kept on `host`.
fn on(model: &Model, host: ElementId, p: DVec2) -> HostPoint {
    match crate::annotate::host_frame(model, host) {
        Some(f) => HostPoint {
            host: Some(host),
            body: Some(f.inverse().transform_point3(p.extend(f.translation.z))),
            ..HostPoint::free(p)
        },
        None => HostPoint::free(p),
    }
}

/// The marks an excavation plan `view` still lacks, of each kind it has
/// none of: chains of dimensions round it (the trenches' edges each side
/// reaches, outside them the pit's bottom), the bottoms' and the original
/// ground's levels, and the pits' tags with their slopes.
pub fn marks(model: &Model, view: ElementId) -> Vec<Element> {
    let Some(ElementKind::View(v)) = model.get(view).map(|e| &e.kind) else {
        return vec![];
    };
    let k = v.scale / 1000.0;
    let ground = Dug::of(model);
    let all = dug(model);
    let pits: Vec<(ElementId, Vec<DVec2>)> = ground
        .pits()
        .map(|(id, w)| (id, w.outline.clone()))
        .collect();
    if all.is_empty() && pits.is_empty() {
        return vec![];
    }
    let (mut dims, mut spots, mut tagged) = (true, true, vec![]);
    for e in model.iter() {
        match &e.kind {
            ElementKind::Dimension(d) if d.view == view => match d.kind {
                DimensionKind::Linear => dims = false,
                DimensionKind::Spot => spots = false,
                _ => {}
            },
            ElementKind::Tag(t) if t.view == view => tagged.push(t.host),
            _ => {}
        }
    }
    let mut out = vec![];
    if dims {
        out.extend(chains(model, view, k, &all, &pits));
    }
    if spots {
        out.extend(levels(view, k, &all, &pits, &ground));
    }
    for (id, o) in pits.iter().filter(|p| !tagged.contains(&p.0)) {
        // on its longest side, the words out past the slope
        let n = o.len();
        let Some(i) = (0..n).max_by(|a, b| {
            let l = |i: usize| o[i].distance(o[(i + 1) % n]);
            l(*a).total_cmp(&l(*b))
        }) else {
            continue;
        };
        let (a, b) = (o[i], o[(i + 1) % n]);
        let Some(c) = crate::annotate::centre(model, *id) else {
            continue;
        };
        let at = a.lerp(b, 0.25);
        let mut away = (b - a).normalize_or(DVec2::X).perp();
        if contains(o, at + away * 0.05) {
            away = -away;
        }
        let end = at + away * 0.1 - c.truncate();
        let mut t = Tag::new(view, *id, end + away * 22.0 * k);
        t.end = Some(end);
        t.placed = true;
        out.push(Element::new("Tag", ElementKind::Tag(t)));
    }
    out
}

/// The chains of dimensions on the four sides.
fn chains(
    model: &Model,
    view: ElementId,
    k: f64,
    all: &[Trench],
    pits: &[(ElementId, Vec<DVec2>)],
) -> Vec<Element> {
    let (x, y) = axes(all, pits);
    let mut out = vec![];
    let everything = || {
        all.iter()
            .flat_map(|t| t.outline.iter())
            .chain(pits.iter().flat_map(|p| p.1.iter()))
            .copied()
    };
    // the edges as drawn, with whose they are
    let lines = edges(all);
    let pit_lines: Vec<(ElementId, DVec2, DVec2)> = pits
        .iter()
        .flat_map(|(id, o)| (0..o.len()).map(|i| (*id, o[i], o[(i + 1) % o.len()])))
        .collect();
    // `d` along the dimension line, `n` out to its side
    for (d, n) in [(x, -y), (x, y), (y, -x), (y, x)] {
        let (_, edge) = span(everything(), n);
        let (lo, hi) = if all.is_empty() {
            (edge, edge)
        } else {
            span(all.iter().flat_map(|t| t.outline.iter().copied()), n)
        };
        let middle = (lo + hi) / 2.0;
        let chain = |stops: Vec<(f64, HostPoint)>, gap: f64| -> Option<Element> {
            let line = edge + gap * k;
            let mut stops = stops;
            stops.sort_by(|a, b| a.0.total_cmp(&b.0));
            stops.dedup_by(|a, b| (a.0 - b.0).abs() < 0.005);
            let (first, last) = (stops.first()?.0, stops.last()?.0);
            if last - first < 0.01 {
                return None;
            }
            // its first point holds the line's place, the rest their hosts
            let mut pts = stops.iter().map(|s| s.1);
            let a = pts.next()?;
            let b = pts.next_back()?;
            let from = a.local;
            // the offset is to the left of a → b
            let left = d.perp();
            let mut dim = Dimension::linear(view, a, b, (n * line - from).dot(left));
            dim.axis = creabim_core::DimAxis::Aligned;
            dim.mids = pts.collect();
            dim.short = true;
            Some(Element::new("Dimension", ElementKind::Dimension(dim)))
        };
        // one line square to `d` through each stop, taken where all lie at
        // one distance out, so the chain runs straight
        let base = middle;
        let stop = |id: ElementId, p: DVec2| {
            let at = d * p.dot(d) + n * base;
            (p.dot(d), on(model, id, at))
        };
        let across = |a: DVec2, b: DVec2| {
            let e = (b - a).normalize_or_zero();
            e.dot(d).abs() < 1e-3 && a.distance(b) > 0.02
        };
        let pad = |id: &ElementId| {
            all.iter()
                .any(|t| t.id == *id && t.kind != FootingKind::Strip)
        };
        // the edges of the strips' trenches, or of the pads' shafts, that
        // reach over to this side
        let near = |pads: bool| -> Vec<(f64, HostPoint)> {
            lines
                .iter()
                .filter(|(id, a, b, step)| {
                    !step
                        && pad(id) == pads
                        && across(*a, *b)
                        && a.dot(n).max(b.dot(n)) > middle + 0.01
                })
                .map(|(id, a, _, _)| stop(*id, *a))
                .collect()
        };
        // the outermost edges tie the chains to each other
        let mut ends: Vec<_> = lines
            .iter()
            .filter(|(_, a, b, step)| !step && across(*a, *b))
            .map(|(id, a, _, _)| stop(*id, *a))
            .collect();
        ends.sort_by(|a, b| a.0.total_cmp(&b.0));
        let ends: Vec<_> = ends
            .first()
            .into_iter()
            .chain(ends.last())
            .copied()
            .collect();
        // the shafts nearest, then the trenches, then the pit's bottom on
        // this side with the outermost edges in it
        let mut gap = 14.0;
        let pads = near(true);
        if !pads.is_empty() {
            out.extend(chain(pads.into_iter().chain(ends.clone()).collect(), gap));
            gap += 10.0;
        }
        let strips = near(false);
        if !strips.is_empty() {
            out.extend(chain(strips, gap));
            gap += 10.0;
        }
        let (pit_lo, pit_hi) = span(pits.iter().flat_map(|p| p.1.iter().copied()), n);
        let half = (pit_lo + pit_hi) / 2.0;
        let bottom: Vec<_> = pit_lines
            .iter()
            .filter(|(_, a, b)| across(*a, *b) && a.dot(n).max(b.dot(n)) > half + 0.01)
            .map(|(id, a, _)| stop(*id, *a))
            .collect();
        out.extend(chain(bottom.into_iter().chain(ends).collect(), gap));
    }
    out
}

/// The levels: every bottom once where trenches lie close together, the
/// pits' bottoms clear of the trenches, the ground at the corners.
fn levels(
    view: ElementId,
    k: f64,
    all: &[Trench],
    pits: &[(ElementId, Vec<DVec2>)],
    ground: &Dug,
) -> Vec<Element> {
    let mut out = vec![];
    let mut spot = |host: Option<ElementId>, at: DVec2, to: DVec2, pattern: Option<&str>| {
        let p = HostPoint {
            host,
            ..HostPoint::free(at)
        };
        let mut d = Dimension::spot(
            view,
            p,
            HostPoint::free(at + to * k),
            pattern.map(str::to_string),
        );
        d.back = true;
        out.push(Element::new("Spot level", ElementKind::Dimension(d)));
    };
    // the longest trenches first; a bottom at the same level is not
    // written again within 60 mm on paper
    let middle = |o: &[DVec2]| o.iter().copied().sum::<DVec2>() / o.len().max(1) as f64;
    let area = |t: &Trench| creabim_core::polygon::signed_area2(&t.outline).abs();
    let mut by_size: Vec<&Trench> = all.iter().collect();
    by_size.sort_by(|a, b| area(b).total_cmp(&area(a)));
    let mut written: Vec<(DVec2, f64)> = vec![];
    for t in by_size {
        let c = middle(&t.outline);
        // inside it (a bent piece's middle may not be)
        if t.kind == FootingKind::Pile
            || !contains(&t.outline, c)
            || written
                .iter()
                .any(|(p, z)| (z - t.bottom).abs() < 1e-3 && p.distance(c) < 60.0 * k)
        {
            continue;
        }
        written.push((c, t.bottom));
        spot(Some(t.id), c, DVec2::new(4.0, 6.0), None);
    }
    for (id, o) in pits {
        // the place in it farthest from the trenches and its own edge
        let (x0, x1) = span(o.iter().copied(), DVec2::X);
        let (y0, y1) = span(o.iter().copied(), DVec2::Y);
        let clear = |q: DVec2| {
            all.iter()
                .map(|t| &t.outline)
                .chain(std::iter::once(o))
                .flat_map(|p| (0..p.len()).map(move |i| (p[i], p[(i + 1) % p.len()])))
                .map(|(a, b)| creabim_core::footing::segment_distance(q, a, b))
                .fold(f64::INFINITY, f64::min)
        };
        const N: usize = 24;
        let best = (0..N * N)
            .map(|i| {
                let f = |j: usize| (j as f64 + 0.5) / N as f64;
                DVec2::new(x0 + (x1 - x0) * f(i % N), y0 + (y1 - y0) * f(i / N))
            })
            .filter(|q| contains(o, *q) && !all.iter().any(|t| contains(&t.outline, *q)))
            .map(|q| (clear(q), q))
            .max_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((_, q)) = best {
            spot(Some(*id), q, DVec2::new(4.0, 6.0), None);
        }
    }
    // the ground as it was, just off the four corners of what is dug
    let every = || {
        all.iter()
            .flat_map(|t| t.outline.iter())
            .chain(pits.iter().flat_map(|p| p.1.iter()))
            .copied()
    };
    let (x, y) = axes(all, pits);
    let ((x0, x1), (y0, y1)) = (span(every(), x), span(every(), y));
    for (px, sx) in [(x0, -1.0), (x1, 1.0)] {
        for (py, sy) in [(y0, -1.0), (y1, 1.0)] {
            let out = (x * sx + y * sy).normalize();
            let corner = x * px + y * py;
            // out past the slopes
            let Some(at) = (1..60)
                .map(|i| corner + out * (3.0 * k + i as f64 * 0.1))
                .find(|p| ground.before(*p).is_some() && !ground.is_dug(*p))
            else {
                continue;
            };
            spot(None, at, DVec2::new(4.0 * sx, 6.0 * sy), Some(GROUND));
        }
    }
    out
}

/// What the excavation drawing adds to a project: the plan when it has
/// none, the marks it lacks, and its legend. The plan's id and how many
/// elements are new; the transaction is empty when nothing is missing.
pub fn complete(model: &Model) -> Option<(Transaction, ElementId, usize)> {
    let mut m = model.clone();
    let mut made: Vec<Element> = vec![];
    let mut add = |m: &mut Model, e: Element| {
        let ok = Transaction::new("Excavation plan")
            .insert(e.clone())
            .apply(m)
            .is_ok();
        if ok {
            made.push(e);
        }
    };
    let found = m
        .iter()
        .find(|e| matches!(&e.kind, ElementKind::View(v) if is_plan(v)))
        .map(|e| e.id);
    let id = match found {
        Some(id) => id,
        None => {
            let (name, v) = crate::docset::excavation_view(&m)?;
            let e = Element::new(name, ElementKind::View(v));
            let id = e.id;
            add(&mut m, e);
            id
        }
    };
    for e in marks(&m, id) {
        add(&mut m, e);
    }
    let has_legend = m.iter().any(|e| is_legend(&m, e.id));
    if !has_legend {
        let mut v = View::schedule(ScheduleCategory::MaterialLegend);
        v.graphics.range.excavation = true;
        v.notes = NOTES.map(tr).join("\n");
        let name = tr("Legend of excavations");
        add(&mut m, Element::new(name, ElementKind::View(v)));
    }
    let n = made.len();
    let tx = made
        .into_iter()
        .fold(Transaction::new("Excavation plan"), |t, e| t.insert(e));
    Some((tx, id, n))
}

/// The legend of an excavation plan, paper mm: its lines, the volumes dug
/// as the schedule of earthworks has them, and its notes.
pub fn legend(view: ElementId, title: &str, model: &Model) -> PlanView {
    use crate::joinerylist::wrap;
    use crate::paper::Anchor;
    const HEAD: f64 = 3.2;
    const TEXT: f64 = 2.2;
    const LINE: f64 = 3.6;
    const PATCH: DVec2 = DVec2::new(16.0, 7.0);
    let (d0, d1) = crate::matlegend::COLUMNS;
    let (ind, tw) = crate::schedule::legend_columns(model, view, d0, d1);
    let mut items = vec![];
    let put = |items: &mut Vec<PlanItem>, x: f64, y: f64, t: &str, size: f64, align| {
        items.push(PlanItem::Text {
            id: view,
            at: DVec2::new(x, y),
            text: t.to_string(),
            size,
            align,
            mm: 1.0,
            rgb: None,
            bold: false,
        })
    };
    let head = 5.0 - HEAD / 2.0;
    put(
        &mut items,
        0.0,
        head,
        &title.to_uppercase(),
        HEAD + 0.8,
        Anchor::Start,
    );
    let ground = Dug::of(model);
    let all = dug(model);
    let line = |items: &mut Vec<PlanItem>, pen, a: DVec2, b: DVec2| {
        items.push(PlanItem::Line {
            id: view,
            pen,
            a,
            b,
        })
    };
    let mut y = 0.0;
    let mut row = |items: &mut Vec<PlanItem>, words: &str, lines: &[(Pen, DVec2, DVec2)]| {
        let words = wrap(words, tw, TEXT);
        let h = PATCH.y.max(words.len() as f64 * LINE);
        let c = y - h / 2.0;
        for (pen, a, b) in lines {
            line(
                items,
                *pen,
                DVec2::new(a.x, c + a.y),
                DVec2::new(b.x, c + b.y),
            );
        }
        let mut ty = c + (words.len() as f64 - 1.0) * LINE / 2.0;
        for l in &words {
            put(items, ind, ty, l, TEXT, Anchor::Start);
            ty -= LINE;
        }
        y -= h + 3.0;
    };
    let (w, h) = (PATCH.x, PATCH.y / 2.0);
    let at = DVec2::new;
    if !all.is_empty() {
        let lines = [h * 0.7, -h * 0.7].map(|v| (EDGE, at(0.0, v), at(w, v)));
        row(
            &mut items,
            &tr("Edges of trenches and shafts for the footings"),
            &lines,
        );
    }
    if edges(&all).iter().any(|e| e.3) {
        let lines = [(Pen::HiddenCut, at(0.0, 0.0), at(w, 0.0))];
        row(&mut items, &tr("Step of the trench bottom"), &lines);
    }
    if ground.pits().next().is_some() {
        let mut lines = vec![
            (EDGE, at(0.0, h), at(w, h)),
            (Pen::Projection, at(0.0, -h), at(w, -h)),
        ];
        for i in 0..8 {
            let u = 1.0 + i as f64 * 2.0;
            let to = if i % 2 == 0 { -h } else { 0.0 };
            lines.push((Pen::Fine, at(u, h), at(u, to)));
        }
        row(
            &mut items,
            &tr("Building pit: the top edge of the slope, the slope and the edge of the bottom"),
            &lines,
        );
    }
    let levelled = model.iter().any(|e| {
        matches!(&e.kind, ElementKind::Site(s)
            if Work::of(model, s).is_some_and(|w| !w.pit))
    });
    if levelled {
        let lines = [(Pen::Overhead, at(0.0, 0.0), at(w, 0.0))];
        row(
            &mut items,
            &tr("Outline of the ground levelling, done after the footings"),
            &lines,
        );
    }
    // what is dug, as the schedule of earthworks counts it
    let (rows, _) = creabim_core::earthworks::schedule(model);
    let rows: Vec<_> = rows
        .iter()
        .filter(|r| matches!(r.key, "topsoil" | "cut" | "pit" | "trenches" | "shafts"))
        .collect();
    if !rows.is_empty() {
        y -= 3.0;
        let t = tr("VOLUMES DUG");
        put(
            &mut items,
            0.0,
            y - HEAD / 2.0,
            &t,
            HEAD + 0.8,
            Anchor::Start,
        );
        y -= HEAD + 3.0;
        for r in rows {
            let words = match r.key {
                "topsoil" => "Topsoil stripped",
                "cut" => "Cut of the ground levelling",
                "pit" => "Building pit",
                "trenches" => "Trenches",
                _ => "Shafts for pads",
            };
            let qty = format!("{:.2} m³", r.qty).replace('.', ",");
            put(
                &mut items,
                0.0,
                y - LINE / 2.0,
                &tr(words),
                TEXT,
                Anchor::Start,
            );
            put(&mut items, 80.0, y - LINE / 2.0, &qty, TEXT, Anchor::End);
            y -= LINE + 1.0;
        }
    }
    let notes: Vec<String> = match model.get(view).map(|e| &e.kind) {
        Some(ElementKind::View(v)) => v
            .notes
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty() && !v.notes_off.iter().any(|o| o.trim() == *l))
            .map(|l| format!("- {}", l.trim_start_matches("- ")))
            .collect(),
        _ => vec![],
    };
    if !notes.is_empty() {
        y -= 3.0;
        put(
            &mut items,
            0.0,
            y - HEAD / 2.0,
            &tr("NOTES"),
            HEAD + 0.8,
            Anchor::Start,
        );
        y -= HEAD + 3.0;
        for n in &notes {
            for l in wrap(n, ind + tw, TEXT) {
                put(&mut items, 0.0, y - LINE / 2.0, &l, TEXT, Anchor::Start);
                y -= LINE;
            }
            y -= 1.0;
        }
    }
    PlanView { items }
}

#[cfg(test)]
mod tests {
    use super::*;
    use creabim_core::footing::Footing;

    fn square(s: f64) -> Vec<DVec2> {
        [(-s, -s), (s, -s), (s, s), (-s, s)]
            .map(DVec2::from)
            .to_vec()
    }

    /// Four strips 0,6 wide round 10 × 8 m, their bottom at −1,20, one
    /// across the middle 0,3 deeper, in ground at −0,3.
    fn model(pit: bool) -> Model {
        let mut m = Model::new();
        let l = Element::new(
            "L",
            ElementKind::Level(creabim_core::Level {
                elevation: 0.0,
                height: 3.0,
            }),
        );
        let lid = l.id;
        let strip = |a: (f64, f64), b: (f64, f64), z: f64| {
            let mut f = Footing::strip(lid, a.into(), b.into());
            f.thickness = 0.5;
            f.base_offset = Some(z);
            Element::new("Strip footing", ElementKind::Footing(f))
        };
        let mut tx = Transaction::new("t")
            .insert(l)
            .insert(Element::new(
                "Terrain",
                ElementKind::Site(Site::terrain(lid, square(20.0), -0.3, 0.5)),
            ))
            .insert(strip((-5.0, -4.0), (5.0, -4.0), -1.2))
            .insert(strip((5.0, -4.0), (5.0, 4.0), -1.2))
            .insert(strip((5.0, 4.0), (-5.0, 4.0), -1.2))
            .insert(strip((-5.0, 4.0), (-5.0, -4.0), -1.2))
            .insert(strip((0.0, -4.0), (0.0, 4.0), -1.5));
        if pit {
            tx = tx.insert(Element::new(
                "Building pit",
                ElementKind::Site(Site::earthwork(lid, square(7.0), -0.8, 0.5, true)),
            ));
        }
        tx.apply(&mut m).unwrap();
        m
    }

    #[test]
    fn trenches_come_from_the_footings_joined_with_their_steps() {
        let m = model(false);
        let e = edges(&dug(&m));
        // round the house 10,6 + 8,6 twice; inside two rooms of
        // 7,4 m by 4,4 m
        let len = |step: bool| {
            e.iter()
                .filter(|x| x.3 == step)
                .map(|x| x.1.distance(x.2))
                .sum::<f64>()
        };
        assert!(
            (len(false) - (38.4 + 2.0 * 23.6)).abs() < 0.05,
            "{}",
            len(false)
        );
        assert!(len(true) > 1.0, "{}", len(true));
        // a pit as deep as the footings leaves nothing to dig for them
        let mut deep = model(true);
        let mut p = deep
            .iter()
            .find(|e| e.name == "Building pit")
            .unwrap()
            .clone();
        let was = p.clone();
        if let ElementKind::Site(s) = &mut p.kind {
            if let creabim_core::site::SiteForm::Earthwork { bottom, .. } = &mut s.form {
                *bottom = -1.6;
            }
        }
        Transaction::new("t")
            .replace(was, p)
            .apply(&mut deep)
            .unwrap();
        assert!(dug(&deep).is_empty());
    }

    #[test]
    fn the_drawing_is_completed_once_and_reads_the_bottoms() {
        let mut m = model(true);
        let (tx, plan, n) = complete(&m).unwrap();
        assert!(n > 6);
        tx.apply(&mut m).unwrap();
        assert_eq!(complete(&m).unwrap().2, 0, "asked again it adds nothing");
        let d = crate::section::view_drawing(&m, plan).unwrap();
        // nothing of the footings but their trenches
        let footing = |id| matches!(m.get(id).map(|e| &e.kind), Some(ElementKind::Footing(_)));
        assert!(d.items.iter().filter(|i| footing(i.id())).all(|i| matches!(
            i, PlanItem::Line { pen, .. } if *pen == EDGE || *pen == Pen::HiddenCut)));
        assert!(d.items.iter().any(|i| footing(i.id())));
        let texts: Vec<String> = d
            .items
            .iter()
            .flat_map(|i| match i {
                PlanItem::Annotation { item, .. } => vec![item.text.clone()],
                PlanItem::Dimension { text, .. } | PlanItem::Tag { text, .. } => vec![text.clone()],
                _ => vec![],
            })
            .collect();
        let count = |t: &str| texts.iter().filter(|x| x.contains(t)).count();
        let deep = |z: f64| {
            creabim_core::annotation::spot_text(&m, creabim_core::annotation::SPOT_PATTERN, z)
        };
        assert!(
            count(&deep(-1.2)) >= 1 && count(&deep(-1.5)) == 1,
            "{texts:?}"
        );
        assert!(count(&deep(-0.8)) == 1, "{texts:?}");
        assert_eq!(count("PT "), 4, "{texts:?}");
        assert_eq!(count("1:0,5"), 1, "{texts:?}");
        let legend = m.iter().find(|e| is_legend(&m, e.id)).unwrap().id;
        let l = crate::section::view_drawing(&m, legend).unwrap();
        assert!(l
            .items
            .iter()
            .any(|i| matches!(i, PlanItem::Text { text, .. } if text.ends_with("m³"))));
    }
}
