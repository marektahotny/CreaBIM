//! The roof framing drawing ("výkres krovu", George 2026-12-06: "malo by
//! to byť v časti ASR … ako podorysný slepák a potom do toho sa bude
//! vkladať buď sústava z priehradových väzníkov, alebo klasický krov"),
//! drawn in the lines of the office's sample A-05 Výkres krovu:
//!
//! - the eaves a thin solid line, the ridges, hips, valleys and verges a
//!   heavy line of a dash and two dots; the gutters by their outlines
//!   with the downpipes' circles;
//! - the masonry the plan cuts (a gable) a heavy outline without hatch,
//!   the walls under it as their load-bearing core in a thin solid line;
//! - the timber: a rafter (and a hip or valley rafter) its axis alone in
//!   a thin dash-dot line, the other members their thin outline broken
//!   under the members over them, what the plan cuts heavy and hatched
//!   (collars, posts); a truss its chord's outline with its axis;
//! - no rooms, furniture, floors, ceilings, stairs or pipes.
//!
//! Its marks are ordinary tags and spot levels, each moved on its own
//! with its leader kept on its element (George 2026-12-06): a member's
//! position (D-01, V-01) in a circle, a level member's underside
//! (`S.H.=+2,550`) and the crown of the masonry and ring beams (`+2,713`)
//! in a box, the roof's folds' heights as spot levels.

use crate::plan::{Pen, PlanItem};
use creabim_core::words::tr;
use creabim_core::{
    Dimension, Element, ElementId, ElementKind, HostPoint, LineLook, LinePen, LineType, Model, Tag,
    View, ViewKind,
};
use glam::DVec2;
use std::collections::{HashMap, HashSet};

/// The drawing's name, untranslated.
pub const NAME: &str = "Roof framing drawing";

/// A ridge, hip, valley or verge: heavy, a dash and two dots (A-05).
fn fold_pen() -> Pen {
    Pen::Drafted(LineLook {
        pen: LinePen::VeryThick,
        kind: LineType::DashDotDot,
    })
}

fn elevation(model: &Model, level: ElementId) -> f64 {
    model.level(level).map_or(0.0, |l| l.elevation)
}

/// Is `v` a roof framing drawing?
pub fn is_roof_framing(v: &View) -> bool {
    matches!(v.kind, ViewKind::Plan { .. }) && v.graphics.range.roof_framing
}

/// The level a framing member stands on.
fn member_level(e: &Element) -> Option<ElementId> {
    creabim_core::framing::of(e)?;
    match &e.kind {
        ElementKind::Beam(b) => Some(b.level),
        ElementKind::Column(c) => Some(c.level),
        _ => None,
    }
}

/// The roofs' eaves and top, m from ±0,000: the lowest and the highest
/// point of their undersides' faces.
fn roof_heights(model: &Model, r: &creabim_core::Roof) -> (f64, f64) {
    let base = r.base(model);
    let zs: Vec<f64> = r
        .faces()
        .iter()
        .flat_map(|f| f.outline.iter().map(|p| f.z(*p)).collect::<Vec<_>>())
        .collect();
    let lo = zs.iter().copied().fold(f64::INFINITY, f64::min);
    let hi = zs.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    if lo.is_finite() && hi.is_finite() {
        (base + lo, base + hi)
    } else {
        (base, base)
    }
}

/// The level the roof framing drawing is a plan of and its cut, m over
/// that level: the level most of the krov or the trusses stand on, else
/// the highest roof's; cut half way between the eaves and the ridge, so
/// it passes through the posts, collars and gables as A-05 does. None
/// when there is neither a roof nor any framing.
pub fn level_and_cut(model: &Model) -> Option<(ElementId, f64)> {
    let mut count: HashMap<ElementId, usize> = HashMap::new();
    for e in model.iter() {
        if let Some(l) = member_level(e) {
            if model.level(l).is_some() {
                *count.entry(l).or_default() += 1;
            }
        }
    }
    let roof = model
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::Roof(r) => Some(r),
            _ => None,
        })
        .max_by(|a, b| {
            roof_heights(model, a)
                .1
                .total_cmp(&roof_heights(model, b).1)
        });
    let level = count
        .iter()
        .max_by_key(|(_, n)| **n)
        .map(|(l, _)| *l)
        .or_else(|| roof.map(|r| r.level).filter(|l| model.level(*l).is_some()))?;
    let z0 = elevation(model, level);
    let cut = match roof {
        Some(r) => {
            let (lo, hi) = roof_heights(model, r);
            if hi - lo > 0.3 {
                lo + (hi - lo) / 2.0
            } else {
                lo + 0.2
            }
        }
        // a krov without a roof drawn: a metre and a half over its level
        None => z0 + 1.5,
    };
    Some((level, (cut - z0).max(0.1)))
}

/// The roof framing drawing when the project has none yet and has a
/// roof or roof framing: a blind plan at 1:50.
pub fn view(model: &Model) -> Option<(String, View)> {
    let has = model
        .iter()
        .any(|e| matches!(&e.kind, ElementKind::View(v) if is_roof_framing(v)));
    if has {
        return None;
    }
    let (level, cut) = level_and_cut(model)?;
    let mut v = View::plan(level);
    v.kind = ViewKind::Plan {
        level,
        cut_height: cut,
    };
    v.scale = 50.0;
    v.graphics.range.roof_framing = true;
    use creabim_core::visibility::Category as C;
    for c in [
        C::Pipes,
        C::Rooms,
        C::Objects,
        C::Slabs,
        C::Ceilings,
        C::Stairs,
        C::Railings,
        C::Footings,
        C::Site,
        C::Planting,
        C::FreeMeshes,
    ] {
        v.hidden.set_category(c, true);
    }
    // a view already named so (one drawn by hand) keeps its name
    let base = tr(NAME);
    let taken = |n: &str| {
        model
            .iter()
            .any(|e| e.name == n && matches!(e.kind, ElementKind::View(_)))
    };
    let name = if taken(&base) {
        (2..)
            .map(|i| format!("{base} {i}"))
            .find(|n| !taken(n))
            .unwrap_or(base)
    } else {
        base
    };
    Some((name, v))
}

/// The view with its marks, as a new project or the drawing set gets
/// it: the view element first.
pub fn view_with_marks(model: &Model) -> Option<Vec<Element>> {
    let (name, v) = view(model)?;
    let e = Element::new(name, ElementKind::View(v.clone()));
    let id = e.id;
    let mut out = vec![e];
    out.extend(marks(model, id, &v));
    Some(out)
}

/// The marks the roof framing drawing `id` starts with: each framing
/// member's position tag (and a level one's underside), the crowns of the
/// masonry and the ring beams under the roof, and the roof's folds'
/// heights. All of them ordinary tags and spot levels.
pub fn marks(model: &Model, id: ElementId, v: &View) -> Vec<Element> {
    let ViewKind::Plan { level, cut_height } = v.kind else {
        return vec![];
    };
    let k = v.scale / 1000.0;
    let mut out = member_tags(model, id, v, &representatives(model, level));
    out.extend(gable_tags(model, id, level, k));
    out.extend(crown_tags(
        model,
        id,
        level,
        elevation(model, level) + cut_height,
        k,
    ));
    out.extend(fold_spots(model, id, k));
    out.extend(axis_chains(model, id, level, k));
    out
}

/// The chains of dimensions A-05 has over and under the krov: the
/// rafters' (or trusses') axes between the roof's edges, and outside it
/// the roof's edges with the outer walls' faces. Ordinary dimensions,
/// the axes' points kept on their members.
fn axis_chains(model: &Model, view: ElementId, level: ElementId, k: f64) -> Vec<Element> {
    use creabim_core::framing::Role;
    let members: Vec<(&Element, &creabim_core::Beam)> = model
        .iter()
        .filter(|e| member_level(e) == Some(level))
        .filter(|e| {
            creabim_core::framing::of(e)
                .is_some_and(|f| matches!(f.role, Role::Rafter | Role::Truss))
        })
        .filter_map(|e| match &e.kind {
            ElementKind::Beam(b) if b.start.distance(b.end) > 0.1 => Some((e, b)),
            _ => None,
        })
        .collect();
    // their main direction: the one most of their length runs along
    let mut dirs: Vec<(DVec2, f64)> = vec![];
    for (_, b) in &members {
        let d = (b.end - b.start).normalize();
        let len = b.start.distance(b.end);
        match dirs.iter_mut().find(|(x, _)| x.dot(d).abs() > 0.995) {
            Some(x) => x.1 += len,
            None => dirs.push((d, len)),
        }
    }
    let Some((d, _)) = dirs.into_iter().max_by(|a, b| a.1.total_cmp(&b.1)) else {
        return vec![];
    };
    // a direction pointing right or up
    let d = if d.x < -1e-9 || (d.x.abs() < 1e-9 && d.y < 0.0) {
        -d
    } else {
        d
    };
    let n = -d.perp();
    let roofs: Vec<DVec2> = model
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::Roof(r) => Some(r.faces().into_iter().flat_map(|f| f.outline)),
            _ => None,
        })
        .flatten()
        .collect();
    if roofs.is_empty() {
        return vec![];
    }
    let span = |pts: &[DVec2], v: DVec2| {
        pts.iter().fold((f64::MAX, f64::MIN), |(lo, hi), p| {
            (lo.min(p.dot(v)), hi.max(p.dot(v)))
        })
    };
    let (n0, n1) = span(&roofs, n);
    let (d0, d1) = span(&roofs, d);
    // the members' axes across, each place once
    let mut axes: Vec<(f64, HostPoint)> = vec![];
    for (e, b) in &members {
        if (b.end - b.start).normalize().dot(d).abs() < 0.995 {
            continue;
        }
        let mid = (b.start + b.end) / 2.0;
        let at = mid.dot(n);
        if axes.iter().any(|(x, _)| (x - at).abs() < 0.005) || at <= n0 + 0.005 || at >= n1 - 0.005
        {
            continue;
        }
        let p = match crate::annotate::host_frame(model, e.id) {
            Some(f) => HostPoint {
                host: Some(e.id),
                body: Some(f.inverse().transform_point3(mid.extend(b.top(model)))),
                ..HostPoint::free(mid)
            },
            None => HostPoint::free(mid),
        };
        axes.push((at, p));
    }
    if axes.is_empty() {
        return vec![];
    }
    // the outer walls' faces across
    let outer: Vec<DVec2> = model
        .levels()
        .flat_map(|(e, _)| crate::sitefoot::outer_walls(model, e.id))
        .filter_map(|id| match model.get(id).map(|e| &e.kind) {
            Some(ElementKind::Wall(w)) if !w.is_arc() => {
                let (h, l) = (w.thickness / 2.0, w.length());
                Some(vec![
                    w.place(0.0, h),
                    w.place(0.0, -h),
                    w.place(l, h),
                    w.place(l, -h),
                ])
            }
            _ => None,
        })
        .flatten()
        .collect();
    let mut out = vec![];
    for (side, line) in [(-1.0, d0), (1.0, d1)] {
        let at = |s: f64, gap: f64| n * s + d * (line + side * gap * k);
        let chain = |a: f64, b: f64, mids: Vec<HostPoint>, gap: f64| {
            let mut x = Dimension::linear(
                view,
                HostPoint::free(at(a, gap)),
                HostPoint::free(at(b, gap)),
                0.0,
            );
            x.mids = mids;
            x.short = true;
            Element::new("Dimension", ElementKind::Dimension(x))
        };
        out.push(chain(n0, n1, axes.iter().map(|(_, p)| *p).collect(), 8.0));
        let mut mids = vec![];
        if !outer.is_empty() {
            let (w0, w1) = span(&outer, n);
            for w in [w0, w1] {
                if w > n0 + 0.005 && w < n1 - 0.005 {
                    mids.push(HostPoint::free(at(w, 16.0)));
                }
            }
        }
        out.push(chain(n0, n1, mids, 16.0));
        out.push(chain(n0, n1, vec![], 24.0));
    }
    out
}

/// One member of each position (D-01, V-01) on `level`, as A-05 marks a
/// position once: the one nearest the middle of its fellows.
fn representatives(model: &Model, level: ElementId) -> Vec<ElementId> {
    let mine: HashSet<ElementId> = member_ids(model, level).into_iter().collect();
    let mut out = vec![];
    for timber in [true, false] {
        for p in creabim_core::framing::positions(model, timber) {
            let ms: Vec<ElementId> = p
                .members
                .iter()
                .copied()
                .filter(|m| mine.contains(m))
                .collect();
            let mid = |m: &ElementId| crate::annotate::centre(model, *m).map(|c| c.truncate());
            let pts: Vec<DVec2> = ms.iter().filter_map(mid).collect();
            if pts.is_empty() {
                continue;
            }
            let c = pts.iter().copied().sum::<DVec2>() / pts.len() as f64;
            if let Some(m) = ms.iter().min_by(|a, b| {
                let d = |m: &ElementId| mid(m).map_or(f64::MAX, |p| p.distance(c));
                d(a).total_cmp(&d(b))
            }) {
                out.push(*m);
            }
        }
    }
    out
}

/// Tags for the members `ids` just drawn in the roof framing drawing
/// `view`: only for a position it has no mark of yet.
pub fn new_member_tags(
    model: &Model,
    view: ElementId,
    v: &View,
    ids: &[ElementId],
) -> Vec<Element> {
    let tagged: HashSet<ElementId> = model
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::Tag(t) if t.view == view && !t.top => Some(t.host),
            _ => None,
        })
        .collect();
    let mut out = vec![];
    let mut done: HashSet<String> = HashSet::new();
    for timber in [true, false] {
        for p in creabim_core::framing::positions(model, timber) {
            if p.members.iter().any(|m| tagged.contains(m)) || done.contains(&p.mark) {
                continue;
            }
            if let Some(m) = p.members.iter().find(|m| ids.contains(m)) {
                done.insert(p.mark.clone());
                out.extend(member_tags(model, view, v, &[*m]));
            }
        }
    }
    out
}

/// The framing members standing on `level`.
fn member_ids(model: &Model, level: ElementId) -> Vec<ElementId> {
    model
        .iter()
        .filter(|e| member_level(e) == Some(level))
        .map(|e| e.id)
        .collect()
}

/// Members `ids`' tags in the roof framing drawing `view`: the position
/// mark in a circle to one side, a level beam's underside in a box to
/// the other (a truss only its mark), 7 mm off on paper.
pub fn member_tags(model: &Model, view: ElementId, v: &View, ids: &[ElementId]) -> Vec<Element> {
    let reach = 0.007 * v.scale;
    let mut out = vec![];
    for id in ids {
        let Some(e) = model.get(*id) else { continue };
        if creabim_core::framing::of(e).is_none() {
            continue;
        }
        let (across, level_beam) = match &e.kind {
            ElementKind::Beam(b) => (
                (b.end - b.start).normalize_or(DVec2::X).perp(),
                (b.rise[1] - b.rise[0]).abs() < 1e-6 && !creabim_core::truss::is_truss(e),
            ),
            ElementKind::Column(_) => (DVec2::new(-0.7, 0.7), false),
            _ => continue,
        };
        let mut t = Tag::new(view, *id, across * reach);
        t.placed = true;
        out.push(Element::new("Tag", ElementKind::Tag(t)));
        if level_beam {
            let mut t = Tag::new(view, *id, -across * reach);
            t.underside = true;
            t.placed = true;
            out.push(Element::new("Tag", ElementKind::Tag(t)));
        }
    }
    out
}

/// The highest storey below `level` that has walls.
fn storey_below(model: &Model, level: ElementId) -> Option<ElementId> {
    let z0 = elevation(model, level);
    model
        .levels()
        .filter(|(e, l)| {
            l.elevation < z0 - 1e-6
                && model
                    .iter()
                    .any(|x| matches!(&x.kind, ElementKind::Wall(w) if w.level == e.id))
        })
        .max_by(|a, b| a.1.elevation.total_cmp(&b.1.elevation))
        .map(|(e, _)| e.id)
}

/// The beams under the roof that carry it where no wall does (a porch's
/// or a wing's beams on its posts): not lintels in a wall, ring beams or
/// timber, of the storey below or this one, their top under the cut.
fn beams_under(model: &Model, level: ElementId, cut: f64) -> Vec<ElementId> {
    let below = storey_below(model, level);
    model
        .iter()
        .filter(|e| match &e.kind {
            ElementKind::Beam(b) => {
                (Some(b.level) == below || b.level == level)
                    && b.lintel.is_none()
                    && b.piece.is_none()
                    && b.framing.is_none()
                    && !creabim_core::truss::is_truss(e)
                    && !creabim_core::structural::is_ring_beam(e)
                    && b.length() > 1e-6
                    && b.top(model) <= cut + 1e-6
            }
            _ => false,
        })
        .map(|e| e.id)
        .collect()
}

/// The posts under the roof (not in a wall, not timber): those of the
/// storey below or this one, or running up through the storey below,
/// their top under the cut.
fn columns_under(model: &Model, level: ElementId, cut: f64) -> Vec<ElementId> {
    let below = storey_below(model, level);
    model
        .iter()
        .filter(|e| match &e.kind {
            ElementKind::Column(c) => {
                c.piece.is_none()
                    && c.framing.is_none()
                    && c.in_wall.is_none()
                    && (Some(c.level) == below
                        || c.level == level
                        || below.is_some_and(|b| c.crosses(model, b, 1.0)))
                    && c.span(model).1 <= cut + 1e-6
            }
            _ => false,
        })
        .map(|e| e.id)
        .collect()
}

/// The walls under the roof framing drawing's level: the load-bearing
/// walls of the highest storey below it that has any, whose crown lies
/// under the cut `cut` (m from ±0,000).
fn walls_under(model: &Model, level: ElementId, cut: f64) -> Vec<ElementId> {
    let rules = creabim_core::masonry::rules(model);
    let below = storey_below(model, level);
    model
        .iter()
        .filter(|e| match &e.kind {
            ElementKind::Wall(w) => {
                (Some(w.level) == below || w.level == level)
                    && w.curtain.is_none()
                    && creabim_core::masonry::is_bearing(model, w, &rules)
                    && crate::framing::top(model, e.id).is_some_and(|t| t <= cut + 1e-6)
            }
            _ => false,
        })
        .map(|e| e.id)
        .collect()
}

/// The crown heights in boxes: one tag for each height the outer walls'
/// tops (their ring beams' where they have them) stand at, on the
/// longest of them.
fn crown_tags(model: &Model, view: ElementId, level: ElementId, cut: f64, k: f64) -> Vec<Element> {
    let walls = walls_under(model, level, cut);
    let outer: HashSet<ElementId> = model
        .levels()
        .flat_map(|(e, _)| crate::sitefoot::outer_walls(model, e.id))
        .collect();
    // each outer wall and what crowns it
    let rings: Vec<(&Element, &creabim_core::Beam)> = model
        .iter()
        .filter(|e| creabim_core::structural::is_ring_beam(e))
        .filter_map(|e| match &e.kind {
            ElementKind::Beam(b) => Some((e, b)),
            _ => None,
        })
        .collect();
    let mut best: Vec<(i64, ElementId, f64, DVec2)> = vec![];
    for wid in walls.iter().filter(|w| outer.contains(w)) {
        let Some(ElementKind::Wall(w)) = model.get(*wid).map(|e| &e.kind) else {
            continue;
        };
        let len = w.length();
        let mid = (w.start + w.end) / 2.0;
        // a ring beam along it (its middle on the wall's line)
        let d = (w.end - w.start).normalize_or(DVec2::X);
        let ring = rings.iter().find(|(_, b)| {
            let m = (b.start + b.end) / 2.0 - w.start;
            m.perp_dot(d).abs() < w.thickness && (0.0..=len).contains(&m.dot(d))
        });
        let host = ring.map_or(*wid, |(e, _)| e.id);
        let Some(z) = crate::framing::top(model, host) else {
            continue;
        };
        let key = (z * 1000.0).round() as i64;
        match best.iter_mut().find(|b| b.0 == key) {
            Some(b) if b.2 >= len => {}
            Some(b) => *b = (key, host, len, mid),
            None => best.push((key, host, len, mid)),
        }
    }
    best.into_iter()
        .map(|(_, host, _, _)| {
            // 9 mm up and out on paper
            let mut t = Tag::new(view, host, DVec2::new(0.9, 0.9) * k * 10.0);
            t.top = true;
            t.placed = true;
            Element::new("Tag", ElementKind::Tag(t))
        })
        .collect()
}

/// A box with the height of each rising crown's high end (A-05's
/// `+3,664` by the gable), its leader ending there: on the walls of the
/// drawing's level and the storey under it.
fn gable_tags(model: &Model, view: ElementId, level: ElementId, k: f64) -> Vec<Element> {
    let z0 = elevation(model, level);
    let under = model
        .levels()
        .filter(|(_, l)| l.elevation < z0 - 1e-6)
        .max_by(|a, b| a.1.elevation.total_cmp(&b.1.elevation))
        .map(|(e, _)| e.id);
    let mut out = vec![];
    for e in model.iter() {
        let ElementKind::Wall(w) = &e.kind else {
            continue;
        };
        if w.level != level && Some(w.level) != under {
            continue;
        }
        let Some(c) = crate::annotate::centre(model, e.id) else {
            continue;
        };
        let c = c.truncate();
        for (low, high, ..) in sloped_runs(model, w) {
            let d = (high - low).normalize_or(DVec2::X);
            let end = high - d * 1.5 * k - c;
            let mut t = Tag::new(view, e.id, end + (d.perp() * 8.0 - d * 6.0) * k);
            t.end = Some(end);
            t.top = true;
            t.placed = true;
            out.push(Element::new("Tag", ElementKind::Tag(t)));
        }
    }
    out
}

/// Every roof edge once, with how many faces share it (a seam within one
/// slope left out, see [`creabim_core::Roof::edges`]).
fn roof_edges(r: &creabim_core::Roof) -> Vec<(DVec2, DVec2, usize, f64, f64)> {
    r.edges()
        .into_iter()
        .map(|e| (e.a, e.b, e.faces, e.za, e.zb))
        .collect()
}

/// The roof's folds' heights (the ridges and the eaves): spot levels kept
/// on the roof, its top surface read where they stand. A ridge's in its
/// middle; the eaves' at the middle of the longest eave of each height.
fn fold_spots(model: &Model, view: ElementId, k: f64) -> Vec<Element> {
    let mut out = vec![];
    for e in model.iter() {
        let ElementKind::Roof(r) = &e.kind else {
            continue;
        };
        let edges = roof_edges(r);
        let level = |a: &(DVec2, DVec2, usize, f64, f64)| (a.3 - a.4).abs() < 1e-3;
        let mut picked: Vec<(DVec2, DVec2)> = vec![];
        // ridges: level folds
        let mut ridges: Vec<i64> = vec![];
        for s in edges.iter().filter(|s| s.2 > 1 && level(s)) {
            let key = (s.3 * 1000.0).round() as i64;
            if !ridges.contains(&key) {
                ridges.push(key);
                picked.push((s.0, s.1));
            }
        }
        // eaves: level free edges, the longest of each height, and the
        // longest across from it (A-05 marks both eaves)
        let mut eaves: Vec<&(DVec2, DVec2, usize, f64, f64)> =
            edges.iter().filter(|s| s.2 == 1 && level(s)).collect();
        eaves.sort_by(|a, b| b.0.distance(b.1).total_cmp(&a.0.distance(a.1)));
        let mut heights: Vec<(i64, usize)> = vec![];
        for s in eaves {
            let key = (s.3 * 1000.0).round() as i64;
            let n = heights.iter_mut().find(|h| h.0 == key);
            match n {
                Some(h) if h.1 >= 2 => continue,
                Some(h) => h.1 += 1,
                None => heights.push((key, 1)),
            }
            picked.push((s.0, s.1));
        }
        for (a, b) in picked {
            let at = (a + b) / 2.0;
            let d = (b - a).normalize_or(DVec2::X);
            let p = HostPoint {
                host: Some(e.id),
                ..HostPoint::free(at)
            };
            let text = at + (d + d.perp()) * 6.0 * k;
            let d = Dimension::spot(view, p, HostPoint::free(text), None);
            out.push(Element::new("Spot level", ElementKind::Dimension(d)));
        }
    }
    out
}

/// Turn the plan drawn for the roof framing drawing `v` into it (see the
/// module's notes). `full` is the whole model, for the gutters.
pub fn apply(model: &Model, full: &Model, v: &View, items: &mut Vec<PlanItem>) {
    let ViewKind::Plan { level, cut_height } = v.kind else {
        return;
    };
    let cut = elevation(model, level) + cut_height;
    // what the drawing keeps
    let mut keep: HashMap<ElementId, bool> = HashMap::new();
    let rules = creabim_core::masonry::rules(model);
    items.retain(|it| {
        let id = it.id();
        *keep.entry(id).or_insert_with(|| match model.get(id) {
            None => true,
            Some(e) => match &e.kind {
                ElementKind::Wall(w) => {
                    w.curtain.is_none() && creabim_core::masonry::is_bearing(model, w, &rules)
                }
                ElementKind::Column(_) => creabim_core::wrap::piece_of(e).is_none(),
                ElementKind::Beam(_) => creabim_core::framing::of(e).is_some(),
                ElementKind::Part(p) => p.chimney.is_some(),
                ElementKind::Slab(_)
                | ElementKind::Ceiling(_)
                | ElementKind::Room(_)
                | ElementKind::RoomSeparator(_)
                | ElementKind::Object(_)
                | ElementKind::Stair(_)
                | ElementKind::Lift(_)
                | ElementKind::Escalator(_)
                | ElementKind::RetainingWall(_)
                | ElementKind::Fence(_)
                | ElementKind::Railing(_)
                | ElementKind::Opening(_)
                | ElementKind::Pipe(_)
                | ElementKind::Valve(_)
                | ElementKind::Circuit(_)
                | ElementKind::Footing(_)
                | ElementKind::Site(_)
                | ElementKind::FreeMesh(_)
                | ElementKind::Shaft(_)
                | ElementKind::Roof(_)
                | ElementKind::Flashing(_)
                | ElementKind::Soffit(_) => false,
                _ => true,
            },
        })
    });
    // no washes over the timber seen (A-05 draws it in lines alone), no
    // elevations' marks
    items.retain(|it| {
        let elevation_mark = matches!(model.get(it.id()).map(|e| &e.kind),
            Some(ElementKind::View(x)) if matches!(x.kind, ViewKind::Section { cut: false, .. }));
        let wash = matches!(it, PlanItem::Shade { .. } | PlanItem::Tint { .. })
            && model
                .get(it.id())
                .and_then(creabim_core::framing::of)
                .is_some();
        !elevation_mark && !wash
    });
    // the masonry cut: outlines without hatch (A-05's gable)
    crate::structural::outline_walls(model, items);
    // the timber seen whole from above: over the cut too in thin solid
    // lines, broken under the members over it
    let mut members: Vec<ElementId> = vec![];
    let mut by_member: HashMap<ElementId, Vec<PlanItem>> = HashMap::new();
    let mut rest = vec![];
    for it in std::mem::take(items) {
        let id = it.id();
        if model.get(id).and_then(creabim_core::framing::of).is_some() {
            if !by_member.contains_key(&id) {
                members.push(id);
            }
            by_member.entry(id).or_default().push(it);
        } else {
            rest.push(it);
        }
    }
    *items = rest;
    for id in members {
        let Some(e) = model.get(id) else { continue };
        let mut its = by_member.remove(&id).unwrap_or_default();
        for it in &mut its {
            if let PlanItem::Line { pen, .. }
            | PlanItem::Polygon { pen, .. }
            | PlanItem::Arc { pen, .. } = it
            {
                if matches!(pen, Pen::Overhead | Pen::Hidden) {
                    *pen = Pen::Projection;
                }
            }
        }
        items.extend(crate::framing::plan_items(model, e, its));
        // a truss: its chord's thin outline with its axis (George
        // 2026-12-06, as the krov of A-05)
        if let (true, ElementKind::Beam(b)) = (creabim_core::truss::is_truss(e), &e.kind) {
            let o = b.outline();
            for i in 0..o.len() {
                items.push(PlanItem::Line {
                    id,
                    pen: Pen::Projection,
                    a: o[i],
                    b: o[(i + 1) % o.len()],
                });
            }
        }
    }
    // the walls under the roof as their load-bearing core, thin and solid
    let drawn: HashSet<ElementId> = items.iter().map(|it| it.id()).collect();
    let joins = creabim_core::wall_joins(model);
    let under = walls_under(model, level, cut);
    for &wid in &under {
        if drawn.contains(&wid) {
            continue;
        }
        let Some(ElementKind::Wall(w)) = model.get(wid).map(|e| &e.kind) else {
            continue;
        };
        let len = w.length();
        if w.is_arc() || len < 1e-6 {
            continue;
        }
        let d = (w.end - w.start) / len;
        let n = d.perp();
        let ends = joins.get(&wid).cloned().unwrap_or_default();
        let (s0, s1) = creabim_core::walls::core_span(model, w);
        let at = |u: f64, s: f64| w.start + d * ends.place(w, u, s, true) + n * s;
        for s in [s0, s1] {
            items.push(PlanItem::Line {
                id: wid,
                pen: Pen::Projection,
                a: at(0.0, s),
                b: at(len, s),
            });
        }
        // a free end closed across
        for u in [0.0, len] {
            if !joined_at(model, wid, w.start + d * u, &under) {
                items.push(PlanItem::Line {
                    id: wid,
                    pen: Pen::Projection,
                    a: at(u, s0),
                    b: at(u, s1),
                });
            }
        }
    }
    // the beams carrying the roof where no wall does (the wing's beams on
    // its posts), their load-bearing core thin and solid, joined into one
    // outline where they meet; the posts under them dashed (George
    // 2026-12-07)
    let (beam_id, beams): (Vec<ElementId>, Vec<Vec<DVec2>>) = beams_under(model, level, cut)
        .into_iter()
        .filter_map(|id| match model.get(id).map(|e| &e.kind) {
            Some(ElementKind::Beam(b)) => Some((id, b.outline())),
            _ => None,
        })
        .unzip();
    for (k, a, b) in outer_edges(&beams) {
        items.push(PlanItem::Line {
            id: beam_id[k],
            pen: Pen::Projection,
            a,
            b,
        });
    }
    for id in columns_under(model, level, cut) {
        let Some(ElementKind::Column(c)) = model.get(id).map(|e| &e.kind) else {
            continue;
        };
        items.retain(|it| it.id() != id);
        let o = c.outline();
        for i in 0..o.len() {
            items.push(PlanItem::Line {
                id,
                pen: Pen::Hidden,
                a: o[i],
                b: o[(i + 1) % o.len()],
            });
        }
    }
    // a crown that rises (a gable's ring beam up to the ridge): its axis
    // dashed with the arrow of its rise (George 2026-12-06)
    let k = v.scale / 1000.0;
    let walls: HashSet<ElementId> = items
        .iter()
        .map(|it| it.id())
        .filter(|id| matches!(model.get(*id).map(|e| &e.kind), Some(ElementKind::Wall(_))))
        .collect();
    for wid in walls {
        let Some(ElementKind::Wall(w)) = model.get(wid).map(|e| &e.kind) else {
            continue;
        };
        for (low, high, ..) in sloped_runs(model, w) {
            rise_mark(wid, low, high, k, items);
        }
    }
    // the roofs' edges: the eaves thin and solid, the folds and verges
    // heavy, a dash and two dots (A-05)
    for e in full.iter() {
        let ElementKind::Roof(r) = &e.kind else {
            continue;
        };
        for (a, b, faces, za, zb) in roof_edges(r) {
            let eave = faces == 1 && (za - zb).abs() < 1e-3;
            items.push(PlanItem::Line {
                id: e.id,
                pen: if eave { Pen::Projection } else { fold_pen() },
                a,
                b,
            });
        }
    }
    // the gutters and downpipes by their own outlines, with their marks
    items.extend(crate::flashing::roof_plan(full, v.scale));
    // the chimneys through the roof, cut where the plan passes them
    for e in full.iter() {
        let ElementKind::Part(p) = &e.kind else {
            continue;
        };
        if p.chimney.is_none() || drawn.contains(&e.id) {
            continue;
        }
        let Some(l) = creabim_core::members::level_of(&e.kind) else {
            continue;
        };
        items.extend(crate::parts::plan_items(full, e, cut - elevation(full, l)));
    }
}

/// The stretches of wall `w`'s axis where its crown rises (a gable or
/// a sloped ring beam following the roof): each from its low end to its
/// high end, with the heights there.
pub fn sloped_runs(model: &Model, w: &creabim_core::Wall) -> Vec<(DVec2, DVec2, f64, f64)> {
    let Some(profile) = creabim_core::walls::top_profile(model, w) else {
        return vec![];
    };
    let flat = elevation(model, w.level) + w.base_offset + w.height;
    let read = |p: DVec2| profile.z_at(p).unwrap_or(flat);
    let mut ts = vec![0.0, 1.0];
    ts.extend(profile.breaks(w.start, w.end));
    ts.sort_by(f64::total_cmp);
    let mut out = vec![];
    for t in ts.windows(2) {
        let (a, b) = (w.start.lerp(w.end, t[0]), w.start.lerp(w.end, t[1]));
        if a.distance(b) < 0.05 {
            continue;
        }
        // read a hair inside, off the faces' edges
        let e = (b - a).normalize_or_zero() * 1e-3;
        let (za, zb) = (read(a + e), read(b - e));
        if (za - zb).abs() < 0.01 {
            continue;
        }
        out.push(if za < zb {
            (a, b, za, zb)
        } else {
            (b, a, zb, za)
        });
    }
    out
}

/// A rising crown's mark (A-05): a thin dashed line along the wall's axis
/// with an open triangle at its high end pointing up the slope, `k` m a
/// paper mm.
fn rise_mark(id: ElementId, low: DVec2, high: DVec2, k: f64, out: &mut Vec<PlanItem>) {
    let d = (high - low).normalize_or(DVec2::X);
    let (len, half) = (2.2 * k, 1.0 * k);
    let tip = high - d * 0.8 * k;
    let base = tip - d * len;
    let dashed = Pen::Drafted(LineLook {
        pen: LinePen::Thin,
        kind: LineType::Dashed,
    });
    out.push(PlanItem::Line {
        id,
        pen: dashed,
        a: low + d * 0.8 * k,
        b: base,
    });
    let (l, r) = (base + d.perp() * half, base - d.perp() * half);
    for (a, b) in [(l, tip), (tip, r), (r, l)] {
        out.push(PlanItem::Line {
            id,
            pen: Pen::Symbol,
            a,
            b,
        });
    }
}

/// The edges of the outlines' union, each piece with the outline it is
/// of: a piece of an edge goes where just past it lies another outline
/// (a joint of two beams, or one running into another), even when they
/// meet a few millimetres off as drawn by hand.
fn outer_edges(outlines: &[Vec<DVec2>]) -> Vec<(usize, DVec2, DVec2)> {
    const PAST: f64 = 0.005;
    let mut out = vec![];
    for (k, o) in outlines.iter().enumerate() {
        let n = o.len();
        if n < 3 {
            continue;
        }
        let ccw = creabim_core::polygon::signed_area2(o) > 0.0;
        for i in 0..n {
            let (a, b) = (o[i], o[(i + 1) % n]);
            let d = b - a;
            let len = d.length();
            if len < 1e-9 {
                continue;
            }
            // outward: right of the edge for a counter-clockwise outline
            let away = if ccw { -d.perp() } else { d.perp() } / len;
            // cut where the other outlines' edges cross it
            let mut ts = vec![0.0, 1.0];
            for (j, q) in outlines.iter().enumerate() {
                if j == k {
                    continue;
                }
                for m in 0..q.len() {
                    let (p, r) = (q[m], q[(m + 1) % q.len()]);
                    let e = r - p;
                    let den = d.perp_dot(e);
                    if den.abs() < 1e-12 {
                        // in line: its ends cut it
                        for c in [p, r] {
                            if (c - a).perp_dot(d).abs() / len < PAST {
                                ts.push(((c - a).dot(d) / (len * len)).clamp(0.0, 1.0));
                            }
                        }
                        continue;
                    }
                    let t = (p - a).perp_dot(e) / den;
                    let u = (p - a).perp_dot(d) / den;
                    if (0.0..=1.0).contains(&t) && (-1e-9..=1.0 + 1e-9).contains(&u) {
                        ts.push(t);
                    }
                }
            }
            ts.sort_by(f64::total_cmp);
            ts.dedup_by(|x, y| (*x - *y).abs() * len < 1e-6);
            let mut last: Option<(DVec2, DVec2)> = None;
            for w in ts.windows(2) {
                let (p, q) = (a + d * w[0], a + d * w[1]);
                let past = (p + q) / 2.0 + away * PAST;
                let covered = outlines
                    .iter()
                    .enumerate()
                    .any(|(j, x)| j != k && creabim_core::polygon::contains(x, past));
                if covered {
                    if let Some(l) = last.take() {
                        out.push((k, l.0, l.1));
                    }
                    continue;
                }
                last = match last {
                    Some((s, e)) if e.distance(p) < 1e-9 => Some((s, q)),
                    Some(l) => {
                        out.push((k, l.0, l.1));
                        Some((p, q))
                    }
                    None => Some((p, q)),
                };
            }
            if let Some(l) = last {
                out.push((k, l.0, l.1));
            }
        }
    }
    out
}

/// Does another of the walls drawn (`drawn`) meet wall `id` at its end
/// `p`: an end of it there, or its body? A wall meeting it that the
/// drawing leaves out (a partition) leaves the end open, so it is closed
/// across (George 2026-12-07).
fn joined_at(model: &Model, id: ElementId, p: DVec2, drawn: &[ElementId]) -> bool {
    drawn.iter().filter(|o| **o != id).any(|o| {
        let Some(ElementKind::Wall(w)) = model.get(*o).map(|e| &e.kind) else {
            return false;
        };
        let reach = w.thickness.max(0.05);
        if w.start.distance(p) < reach || w.end.distance(p) < reach {
            return true;
        }
        // butting into its side
        let d = w.end - w.start;
        let len2 = d.length_squared();
        if len2 < 1e-12 || w.is_arc() {
            return false;
        }
        let t = ((p - w.start).dot(d) / len2).clamp(0.0, 1.0);
        (w.start + d * t).distance(p) < w.thickness / 2.0 + 0.05
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use creabim_core::Transaction;

    /// The starter house with its roof framing drawing and its marks.
    fn with_drawing(mut m: Model) -> (Model, ElementId) {
        let made = view_with_marks(&m).expect("a house with a roof gets one");
        let id = made[0].id;
        let mut tx = Transaction::new("krov");
        for e in made {
            tx = tx.insert(e);
        }
        tx.apply(&mut m).unwrap();
        (m, id)
    }

    fn is_fold(pen: &Pen) -> bool {
        matches!(pen, Pen::Drafted(l) if l.kind == LineType::DashDotDot && l.pen == LinePen::VeryThick)
    }

    #[test]
    fn a_blind_plan_with_the_roofs_lines_of_a_05() {
        let m = creabim_core::starter::starter_house();
        let (m, id) = with_drawing(m);
        // once only
        assert!(view(&m).is_none());
        let d = crate::section::view_drawing(&m, id).unwrap();
        let kind = |id: ElementId| m.get(id).map(|e| &e.kind);
        // nothing of the storeys' rooms, floors or furniture
        assert!(!d.items.iter().any(|it| matches!(
            kind(it.id()),
            Some(
                ElementKind::Slab(_)
                    | ElementKind::Room(_)
                    | ElementKind::Object(_)
                    | ElementKind::Stair(_)
            )
        )));
        // the roof: its folds heavy, a dash and two dots; its eaves thin
        let roof_lines: Vec<&Pen> = d
            .items
            .iter()
            .filter_map(|it| match it {
                PlanItem::Line { id, pen, .. }
                    if matches!(kind(*id), Some(ElementKind::Roof(_))) =>
                {
                    Some(pen)
                }
                _ => None,
            })
            .collect();
        assert!(roof_lines.iter().any(|p| is_fold(p)), "no fold");
        assert!(
            roof_lines.iter().any(|p| matches!(p, Pen::Projection)),
            "no eave"
        );
        // the walls without hatch
        assert!(!d
            .items
            .iter()
            .any(|it| matches!(it, PlanItem::Fill { id, .. }
            if matches!(kind(*id), Some(ElementKind::Wall(_))))));
        assert!(d
            .items
            .iter()
            .any(|it| matches!(kind(it.id()), Some(ElementKind::Wall(_)))));
        // the folds' heights marked, as spot levels on the roof
        assert!(m.iter().any(|e| matches!(&e.kind,
            ElementKind::Dimension(x) if x.view == id && x.kind == creabim_core::annotation::DimensionKind::Spot)));
        // and it is no storey's plan: the drawing set keeps the floor plans
        let ElementKind::View(v) = &m.get(id).unwrap().kind else {
            unreachable!()
        };
        assert!(!v.graphics.range.is_storey());
    }

    /// Baláž's wing beams on their posts (George 2026-12-07): drawn as one
    /// outline, no line across where they meet, though drawn a little off.
    #[test]
    fn beams_meeting_show_one_outline() {
        let rect = |x0: f64, y0: f64, x1: f64, y1: f64| {
            vec![
                DVec2::new(x0, y0),
                DVec2::new(x1, y0),
                DVec2::new(x1, y1),
                DVec2::new(x0, y1),
            ]
        };
        // a leg down to the cross beam, the cross beam 1,6 mm into it
        let beams = vec![
            rect(5.775, -1.15, 5.975, 0.0),
            rect(5.775, -1.3484, 8.175, -1.1484),
        ];
        let edges = outer_edges(&beams);
        let across = |y: f64, x0: f64, x1: f64| {
            edges.iter().any(|(_, a, b)| {
                (a.y - y).abs() < 1e-3
                    && (b.y - y).abs() < 1e-3
                    && a.x.min(b.x) < x0 + 1e-3
                    && a.x.max(b.x) > x1 - 1e-3
            })
        };
        assert!(!across(-1.15, 5.8, 5.95), "no joint line: {edges:?}");
        assert!(!across(-1.1484, 5.8, 5.95), "no joint line: {edges:?}");
        assert!(across(-1.1484, 5.975, 8.175), "the cross beam's inner face");
        assert!(across(-1.3484, 5.775, 8.175), "the cross beam's outer face");
    }

    /// A load-bearing wall meeting only a partition (left out of the
    /// drawing) is closed across its end there.
    #[test]
    fn a_wall_end_at_a_partition_is_closed() {
        let level = Element::new(
            "L",
            ElementKind::Level(creabim_core::Level {
                elevation: 0.0,
                height: 3.0,
            }),
        );
        let l = level.id;
        let w = |a: DVec2, b: DVec2| {
            Element::new(
                "Wall",
                ElementKind::Wall(creabim_core::Wall::new(l, a, b, 0.3, 3.0)),
            )
        };
        let walls = [
            w(DVec2::ZERO, DVec2::new(5.0, 0.0)),
            w(DVec2::new(0.0, -2.0), DVec2::new(0.0, 2.0)),
            w(DVec2::new(5.0, -2.0), DVec2::new(5.0, 2.0)),
        ];
        let (bearing, cross) = (walls[0].id, walls[1].id);
        let m = Model::from_elements(std::iter::once(level).chain(walls)).unwrap();
        // the partition (walls[2]) is not drawn
        let drawn = [bearing, cross];
        assert!(
            joined_at(&m, bearing, DVec2::ZERO, &drawn),
            "butts into a drawn wall"
        );
        assert!(
            !joined_at(&m, bearing, DVec2::new(5.0, 0.0), &drawn),
            "only a partition there"
        );
    }

    #[test]
    fn trusses_drawn_by_their_chords_outline_and_axis_one_mark_a_position() {
        let mut m = creabim_core::starter::starter_house();
        let roof = m
            .iter()
            .find(|e| matches!(e.kind, ElementKind::Roof(_)))
            .map(|e| e.id)
            .unwrap();
        let s = creabim_core::truss::LayoutSettings::default();
        let (tx, _) = creabim_core::truss::place(&m, roof, &s).unwrap();
        tx.apply(&mut m).unwrap();
        let (m, id) = with_drawing(m);
        let d = crate::section::view_drawing(&m, id).unwrap();
        let truss = m
            .iter()
            .find(|e| creabim_core::truss::is_truss(e))
            .unwrap()
            .id;
        let pens: Vec<&Pen> = d
            .items
            .iter()
            .filter_map(|it| match it {
                PlanItem::Line { id, pen, .. } if *id == truss => Some(pen),
                _ => None,
            })
            .collect();
        assert!(
            pens.iter().any(|p| matches!(p, Pen::Projection)),
            "{pens:?}"
        );
        assert!(pens
            .iter()
            .any(|p| matches!(p, Pen::Drafted(l) if l.kind == LineType::DashDot)));
        // one position mark a position, not one a truss
        let trusses = m
            .iter()
            .filter(|e| creabim_core::truss::is_truss(e))
            .count();
        let marks = m
            .iter()
            .filter(|e| matches!(&e.kind, ElementKind::Tag(t) if t.view == id && !t.top && !t.underside))
            .count();
        let positions = creabim_core::framing::positions(&m, true).len();
        assert_eq!(marks, positions);
        assert!(marks < trusses, "{marks} marks for {trusses} trusses");
        // the axes dimensioned in chains
        assert!(m.iter().any(|e| matches!(&e.kind,
            ElementKind::Dimension(x) if x.view == id && !x.mids.is_empty())));
    }

    #[test]
    fn the_drawing_set_puts_it_on_a_sheet_once() {
        let m = creabim_core::starter::starter_house();
        let (tx, _) = crate::docset::drawing_set(&m).unwrap();
        let mut m = m;
        tx.apply(&mut m).unwrap();
        let krov: Vec<ElementId> = m
            .iter()
            .filter(|e| matches!(&e.kind, ElementKind::View(v) if is_roof_framing(v)))
            .map(|e| e.id)
            .collect();
        assert_eq!(krov.len(), 1);
        let on = m
            .iter()
            .filter(|e| matches!(&e.kind, ElementKind::Viewport(vp) if vp.view == krov[0]))
            .count();
        assert_eq!(on, 1);
        // again: nothing more of it
        if let Some((tx, _)) = crate::docset::drawing_set(&m) {
            tx.apply(&mut m).unwrap();
        }
        assert_eq!(
            m.iter()
                .filter(|e| matches!(&e.kind, ElementKind::Viewport(vp) if krov.contains(&vp.view)))
                .count(),
            1
        );
    }
}
