//! An element redrawn by hand in one view (George 2026-12-21): its lines
//! there replaced by a drawing of one's own, the model as it is. The
//! drawing is ordinary drafting (lines, arcs, fills), each piece knowing
//! what it redraws ([`creabim_core::Redrawn`]), so it is picked, edited by
//! its points, printed and exported like any other drafted line.

use crate::looks::Looks;
use crate::plan::{Pen, PlanItem};
use crate::section::Drawing;
use creabim_core::{
    detail::{redrawn_in, redrawn_views},
    DetailItem, DetailKind, Element, ElementId, ElementKind, FillBack, FillLook, FillText, Hatch,
    LineLook, LinePen, LineType, LinesGist, Model, Redrawn,
};
use glam::DVec2;
use std::collections::{BTreeMap, HashMap, HashSet};

/// The element a drafted piece redraws, when `id` is one.
pub fn redraws(model: &Model, id: ElementId) -> Option<ElementId> {
    match &model.get(id)?.kind {
        ElementKind::Detail(d) => d.of.map(|r| r.element),
        _ => None,
    }
}

/// A fill standing for an element's cut on white paper: coloured by the
/// view's drawing style as the cut would be.
pub fn follows_style(d: &DetailItem) -> bool {
    d.of.is_some() && matches!(d.kind, DetailKind::Fill(f) if f.back == FillBack::White)
}

/// Its fills in its material's colour, for the drawing style to keep or
/// drop as it does a cut's.
pub(crate) fn as_cut(items: &mut [PlanItem], material: Option<crate::detail::FillMaterial>) {
    for it in items {
        if let PlanItem::Fill { rgb, .. } = it {
            *rgb = material.map(|m| m.1);
        }
    }
}

/// Can `e` be redrawn: something of the model, not annotation or a mark?
pub fn can_redraw(e: &Element) -> bool {
    !matches!(
        e.kind,
        ElementKind::Detail(_)
            | ElementKind::Dimension(_)
            | ElementKind::Tag(_)
            | ElementKind::Note(_)
            | ElementKind::View(_)
            | ElementKind::Grid(_)
            | ElementKind::Guide(_)
            | ElementKind::Level(_)
            | ElementKind::Room(_)
            | ElementKind::RoomSeparator(_)
    )
}

/// Pens for working or for marks: never an element's own lines.
fn aside(pen: Pen) -> bool {
    matches!(pen, Pen::Guide | Pen::Underlay | Pen::Working | Pen::Grid)
}

/// Is `it` one of the lines and fills a drawing by hand stands for? The
/// element's texts and tags stay, and a room's wash.
fn is_own(it: &PlanItem, pipe: bool) -> bool {
    match it {
        PlanItem::Line { pen, .. } | PlanItem::Polygon { pen, .. } | PlanItem::Arc { pen, .. } => {
            !aside(*pen)
        }
        PlanItem::Fill { .. } | PlanItem::Shade { .. } => true,
        // a duct's outline; on other elements a curve is a mark (the
        // fire-dangerous space of an opening)
        PlanItem::Curve { .. } => pipe,
        _ => false,
    }
}

fn is_pipe(model: &Model, id: ElementId) -> bool {
    matches!(model.get(id).map(|e| &e.kind), Some(ElementKind::Pipe(_)))
}

/// In the drawing of `view`, the elements redrawn there: their own lines
/// out and the pieces in their place, so they cover and are covered as
/// the element was. `full` is the model with what the view hides, `model`
/// without: an element hidden hides its drawing with it, and with every
/// piece hidden the element's own lines stay.
pub(crate) fn stand_in(full: &Model, model: &Model, view: ElementId, items: &mut Vec<PlanItem>) {
    for (host, pieces) in redrawn_in(full, view) {
        let shown = model.get(host).is_some();
        let pieces: HashSet<ElementId> = pieces
            .into_iter()
            .filter(|p| !shown || model.get(*p).is_some())
            .collect();
        if pieces.is_empty() {
            continue;
        }
        let pipe = is_pipe(full, host);
        let own = |it: &PlanItem| shown && it.id() == host && is_own(it, pipe);
        let count = items.iter().filter(|it| own(it)).count();
        if shown && count == 0 {
            // nothing to stand in for: drawn where drafting is
            continue;
        }
        let turn = |id: ElementId| match full.get(id).map(|e| &e.kind) {
            Some(ElementKind::Detail(DetailItem { of: Some(r), .. })) => {
                (r.turn as usize).min(count.max(1) - 1)
            }
            _ => 0,
        };
        let (drawn, rest): (Vec<PlanItem>, Vec<PlanItem>) = std::mem::take(items)
            .into_iter()
            .partition(|it| pieces.contains(&it.id()));
        if !shown {
            *items = rest;
            continue;
        }
        let mut turns: Vec<Vec<PlanItem>> = vec![vec![]; count];
        for it in drawn {
            turns[turn(it.id())].push(it);
        }
        // in one turn what is filled goes under its lines
        for t in &mut turns {
            t.sort_by_key(|it| match it {
                PlanItem::Room { .. } => 0,
                PlanItem::Fill { .. } | PlanItem::Shade { .. } => 1,
                _ => 2,
            });
        }
        let mut n = 0;
        for it in rest {
            if own(&it) {
                items.append(&mut turns[n]);
                n += 1;
            } else {
                items.push(it);
            }
        }
    }
}

/// The drawing of `view` with `elements` in their own lines.
fn unredrawn(model: &Model, view: ElementId, elements: &[ElementId]) -> Option<Drawing> {
    let pieces: HashSet<ElementId> = redrawn_in(model, view)
        .into_iter()
        .filter(|(host, _)| elements.contains(host))
        .flat_map(|(_, p)| p)
        .collect();
    if pieces.is_empty() {
        return crate::section::view_drawing(model, view);
    }
    let m = creabim_core::visibility::without(model, &pieces);
    crate::section::view_drawing(&m, view)
}

fn arc_points(center: DVec2, radius: f64, start: f64, end: f64) -> Vec<DVec2> {
    let n = crate::detail::arc_steps(end - start);
    (0..=n)
        .map(|i| center + DVec2::from_angle(start + (end - start) * i as f64 / n as f64) * radius)
        .collect()
}

fn ring(points: &[DVec2]) -> impl Iterator<Item = [DVec2; 2]> + '_ {
    let n = points.len();
    (0..n).map(move |i| [points[i], points[(i + 1) % n]])
}

fn gist(model: &Model, d: &Drawing, id: ElementId) -> Option<LinesGist> {
    let pipe = is_pipe(model, id);
    let (mut lines, mut fills): (Vec<[DVec2; 2]>, Vec<[DVec2; 2]>) = (vec![], vec![]);
    for it in d.items.iter().filter(|i| i.id() == id && is_own(i, pipe)) {
        match it {
            PlanItem::Line { a, b, .. } => lines.push([*a, *b]),
            PlanItem::Polygon { points, .. } => lines.extend(ring(points)),
            PlanItem::Curve { points, .. } => lines.extend(points.windows(2).map(|w| [w[0], w[1]])),
            PlanItem::Arc {
                center,
                radius,
                start,
                end,
                ..
            } => lines.extend(
                arc_points(*center, *radius, *start, *end)
                    .windows(2)
                    .map(|w| [w[0], w[1]]),
            ),
            PlanItem::Fill { points, .. } | PlanItem::Shade { points, .. } => {
                fills.extend(ring(points))
            }
            _ => {}
        }
    }
    LinesGist::of(if lines.is_empty() { &fills } else { &lines })
}

/// The elements redrawn in some view whose own lines there have changed
/// since: the drawing by hand does not follow the model. Each with the
/// view.
pub fn outdated(model: &Model) -> Vec<(ElementId, ElementId)> {
    let mut views: BTreeMap<ElementId, HashSet<ElementId>> = BTreeMap::new();
    for e in model.iter() {
        if let ElementKind::Detail(d) = &e.kind {
            if let Some(r) = d.of {
                views.entry(d.view).or_default().insert(r.element);
            }
        }
    }
    let mut out = vec![];
    for (view, hosts) in views {
        let mut hosts: Vec<ElementId> = hosts.into_iter().collect();
        hosts.sort();
        let Some(d) = unredrawn(model, view, &hosts) else {
            continue;
        };
        out.extend(
            hosts
                .into_iter()
                .filter(|h| changed(model, &d, view, *h))
                .map(|h| (h, view)),
        );
    }
    out
}

/// Have `element`'s own lines in `view` changed since it was redrawn?
pub fn is_outdated(model: &Model, view: ElementId, element: ElementId) -> bool {
    unredrawn(model, view, &[element]).is_some_and(|d| changed(model, &d, view, element))
}

fn changed(model: &Model, d: &Drawing, view: ElementId, element: ElementId) -> bool {
    let now = gist(model, d, element);
    // what the view hides is not drawn at all: nothing to compare
    let hidden = model.get(view).is_some_and(|e| match &e.kind {
        ElementKind::View(v) => creabim_core::visibility::ViewHidden::split(model, v)
            .0
            .contains(&element),
        _ => false,
    });
    if hidden {
        return false;
    }
    redrawn_in(model, view)
        .get(&element)
        .into_iter()
        .flatten()
        .filter_map(|p| match &model.get(*p)?.kind {
            ElementKind::Detail(d) => d.of?.was,
            _ => None,
        })
        .any(|was| !now.is_some_and(|n| was.same(&n)))
}

/// Does something filled in `items` lie over the box `lo`..`hi`?
fn covers(items: &[PlanItem], lo: DVec2, hi: DVec2) -> bool {
    items.iter().any(|it| {
        let points = match it {
            PlanItem::Fill { points, .. } | PlanItem::Shade { points, .. } => points,
            PlanItem::Polygon {
                pen: Pen::Cut,
                points,
                ..
            } => points,
            _ => return false,
        };
        let (a, b) = points
            .iter()
            .fold((DVec2::INFINITY, DVec2::NEG_INFINITY), |(a, b), p| {
                (a.min(*p), b.max(*p))
            });
        a.x < hi.x && b.x > lo.x && a.y < hi.y && b.y > lo.y
    })
}

const NOTHING: &str = "Nothing of it is drawn in this view.";

/// `element`'s own lines in `view` turned into drafting that redraws it:
/// the same picture, now edited piece by piece. In words why not, where
/// nothing of it is drawn there.
pub fn pieces(
    model: &Model,
    view: ElementId,
    element: ElementId,
) -> Result<Vec<DetailItem>, &'static str> {
    pieces_of_all(model, view, &[element])
        .pop()
        .map_or(Err(NOTHING), |p| p.1)
}

/// [`pieces`] of several elements, the view drawn once for them all.
#[allow(clippy::type_complexity)]
pub fn pieces_of_all(
    model: &Model,
    view: ElementId,
    elements: &[ElementId],
) -> Vec<(ElementId, Result<Vec<DetailItem>, &'static str>)> {
    let Some(ElementKind::View(v)) = model.get(view).map(|e| &e.kind) else {
        return vec![];
    };
    let Some(d) = unredrawn(model, view, elements) else {
        return vec![];
    };
    let v = creabim_core::styles::resolved(model, v);
    let looks = Looks::for_view(model, view, &v);
    elements
        .iter()
        .map(|e| (*e, drafted_pieces(model, view, *e, &d, &looks)))
        .collect()
}

fn drafted_pieces(
    model: &Model,
    view: ElementId,
    element: ElementId,
    d: &Drawing,
    looks: &Looks,
) -> Result<Vec<DetailItem>, &'static str> {
    let e = model.get(element).ok_or(NOTHING)?;
    if !can_redraw(e) {
        return Err("Only elements of the model are redrawn, not marks and texts.");
    }
    let materials = Materials::of(model, e);
    let pipe = is_pipe(model, element);
    // each with its turn among the element's own items
    let mut all: Vec<(u32, DetailKind, Vec<DVec2>)> = vec![];
    // the straight lines by their look, joined up to where something
    // filled is laid over them
    let mut lines: Vec<(u32, LineLook, Vec<[DVec2; 2]>)> = vec![];
    let look = |pen: Pen| {
        if let Pen::Drafted(l) = pen {
            return l;
        }
        let (s, _, long) = looks.stroke(element, pen);
        let dash = long.or(s.dash.map(|d| d.to_vec()));
        drafted(s.width, dash.as_deref())
    };
    let join = |lines: &mut Vec<(u32, LineLook, Vec<[DVec2; 2]>)>,
                all: &mut Vec<(u32, DetailKind, Vec<DVec2>)>| {
        for (turn, look, segments) in lines.drain(..) {
            all.extend(
                chains(&segments)
                    .into_iter()
                    .map(|p| (turn, DetailKind::Line(look), p)),
            );
        }
    };
    let own: Vec<usize> = (0..d.items.len())
        .filter(|n| d.items[*n].id() == element && is_own(&d.items[*n], pipe))
        .collect();
    let (mut from, mut lo, mut hi) = (0, DVec2::INFINITY, DVec2::NEG_INFINITY);
    for (turn, n) in own.into_iter().enumerate() {
        let turn = turn as u32;
        // up to and with this one, which may be a fill itself
        if !lines.is_empty() && covers(&d.items[from..=n], lo, hi) {
            join(&mut lines, &mut all);
            (lo, hi) = (DVec2::INFINITY, DVec2::NEG_INFINITY);
        }
        from = n + 1;
        let mut line = |look: LineLook, s: [DVec2; 2]| {
            lo = lo.min(s[0]).min(s[1]);
            hi = hi.max(s[0]).max(s[1]);
            match lines.iter_mut().find(|l| l.1 == look) {
                Some(l) => l.2.push(s),
                None => lines.push((turn, look, vec![s])),
            }
        };
        match &d.items[n] {
            PlanItem::Line { pen, a, b, .. } => line(look(*pen), [*a, *b]),
            PlanItem::Polygon { pen, points, .. } => {
                if *pen == Pen::Cut {
                    all.push((turn, materials.fill(Hatch::Solid, None), points.clone()));
                }
                ring(points).for_each(|s| line(look(*pen), s));
            }
            PlanItem::Curve {
                points,
                dashed,
                width,
                ..
            } => {
                let mm = if *width > 0.0 {
                    *width
                } else {
                    crate::plan::CURVE_WIDTH
                };
                let look = drafted(mm, dashed.then_some(&[3.0, 1.5][..]));
                points.windows(2).for_each(|w| line(look, [w[0], w[1]]));
            }
            PlanItem::Arc {
                pen,
                center,
                radius,
                start,
                end,
                ..
            } => {
                let at = |t: f64| *center + DVec2::from_angle(t) * *radius;
                let whole = (end - start).abs() > std::f64::consts::TAU - 1e-6;
                let (from, to) = if end < start {
                    (end, start)
                } else {
                    (start, end)
                };
                let to = if whole { at(*from) } else { at(*to) };
                all.push((
                    turn,
                    DetailKind::Circle(look(*pen)),
                    vec![*center, at(*from), to],
                ));
            }
            PlanItem::Fill {
                points, hatch, rgb, ..
            } if points.len() >= 3 => {
                all.push((turn, materials.fill(*hatch, *rgb), points.clone()));
            }
            PlanItem::Shade { points, rgb, .. } if points.len() >= 3 => all.push((
                turn,
                DetailKind::Fill(FillLook {
                    hatch: false,
                    back: own_colour(*rgb),
                    ..plain_fill()
                }),
                points.clone(),
            )),
            _ => {}
        }
    }
    join(&mut lines, &mut all);
    outline_fills(&mut all);
    if all.is_empty() {
        return Err(NOTHING);
    }
    let was = gist(model, d, element);
    Ok(all
        .into_iter()
        .map(|(turn, kind, points)| DetailItem {
            of: Some(Redrawn { element, was, turn }),
            ..DetailItem::new(view, kind, points)
        })
        .filter(|d| d.validate().is_ok())
        .collect())
}

/// A fill and the closed line round it made one: moved and reshaped
/// together. The line keeps its turn, the fill going up to it.
fn outline_fills(all: &mut Vec<(u32, DetailKind, Vec<DVec2>)>) {
    let corners = |p: &[DVec2]| {
        let closed = p.len() > 3 && p[0].distance(p[p.len() - 1]) < 1e-4;
        let mut ring = p.to_vec();
        if closed {
            ring.pop();
        }
        ring.push(ring[0]);
        ring.push(ring[1]);
        let mut c = straightened(ring);
        c.pop();
        c.remove(0);
        let mut c: Vec<(i64, i64)> = c
            .iter()
            .map(|p| ((p.x * 1e3).round() as i64, (p.y * 1e3).round() as i64))
            .collect();
        c.sort();
        c
    };
    let mut n = 0;
    while n < all.len() {
        let (turn, DetailKind::Line(look), path) = &all[n] else {
            n += 1;
            continue;
        };
        let round = path.len() > 3 && path[0].distance(path[path.len() - 1]) < 1e-4;
        let (turn, look) = (*turn, *look);
        // the fill next under it, nothing of the element's in between
        let line = round.then(|| corners(path));
        let fill = line.and_then(|line| {
            (0..all.len()).find(|k| {
                let (t, kind, points) = &all[*k];
                *t <= turn
                    && matches!(kind, DetailKind::Fill(f) if !f.outline)
                    && corners(points) == line
                    && !all
                        .iter()
                        .any(|(o, kind, _)| kind.is_area() && *o > *t && *o <= turn)
            })
        });
        let Some(k) = fill else {
            n += 1;
            continue;
        };
        if let DetailKind::Fill(f) = &mut all[k].1 {
            f.outline = true;
            f.line = look;
        }
        all.remove(n);
    }
}

/// The mark for drafting already drawn in `view` to redraw `element`.
pub fn mark(model: &Model, view: ElementId, element: ElementId) -> Redrawn {
    Redrawn {
        element,
        was: unredrawn(model, view, &[element]).and_then(|d| gist(model, &d, element)),
        turn: u32::MAX,
    }
}

/// The pieces drawing `element` in `view`, if it is redrawn there.
pub fn pieces_of(model: &Model, view: ElementId, element: ElementId) -> Vec<ElementId> {
    redrawn_views(model, element)
        .remove(&view)
        .unwrap_or_default()
}

fn plain_fill() -> FillLook {
    FillLook {
        outline: false,
        area: FillText::default(),
        ..FillLook::default()
    }
}

fn own_colour(rgb: [f32; 3]) -> FillBack {
    FillBack::Own(rgb.map(|c| (c.clamp(0.0, 1.0) * 255.0).round() as u8))
}

/// The drafted look nearest a line `mm` wide on paper, broken as `dashes`.
fn drafted(mm: f64, dashes: Option<&[f64]>) -> LineLook {
    let pen = LinePen::ALL
        .into_iter()
        .min_by(|a, b| (a.mm() - mm).abs().total_cmp(&(b.mm() - mm).abs()))
        .unwrap_or_default();
    let kind = match dashes.map(<[f64]>::len) {
        None | Some(0) => LineType::Solid,
        Some(1..=2) => LineType::Dashed,
        Some(3..=4) => LineType::DashDot,
        Some(_) => LineType::DashDotDot,
    };
    LineLook { pen, kind }
}

/// The project's materials a cut's fill is matched to, the element's own
/// first.
struct Materials(Vec<(ElementId, Hatch, [f32; 3])>);

impl Materials {
    fn of(model: &Model, e: &Element) -> Self {
        let mut ids: Vec<ElementId> = vec![];
        if let Some((_, a)) = creabim_core::assembly::assembly_of(model, e) {
            ids.extend(a.layers.iter().filter_map(|l| l.material));
        }
        ids.extend(creabim_core::material_of(model, e).map(|m| m.0.id));
        ids.extend(model.iter().map(|m| m.id));
        let mut seen = HashSet::new();
        Self(
            ids.into_iter()
                .filter(|i| seen.insert(*i))
                .filter_map(|i| match &model.get(i)?.kind {
                    ElementKind::Material(m) => Some((i, m.hatch, m.color)),
                    _ => None,
                })
                .collect(),
        )
    }

    /// A drafted fill like a cut hatched `hatch`, in `rgb` where the
    /// drawing's style colours it.
    fn fill(&self, hatch: Hatch, rgb: Option<[f32; 3]>) -> DetailKind {
        let base = FillLook {
            back: FillBack::White,
            ..plain_fill()
        };
        if hatch == Hatch::Empty {
            return DetailKind::Fill(FillLook {
                hatch: false,
                back: rgb.map_or(FillBack::White, own_colour),
                ..base
            });
        }
        let off =
            |c: &[f32; 3]| rgb.map_or(0.0, |r| (0..3).map(|i| (r[i] - c[i]).powi(2)).sum::<f32>());
        // the first of the nearest: the element's own before the others
        let found = self
            .0
            .iter()
            .filter(|m| m.1 == hatch)
            .min_by(|a, b| off(&a.2).total_cmp(&off(&b.2)));
        match found {
            Some(m) => DetailKind::Fill(FillLook {
                material: Some(m.0),
                ..base
            }),
            None if hatch == Hatch::Solid => DetailKind::Fill(base),
            None => DetailKind::Region { hatch },
        }
    }
}

/// Segments joined end to end into as few paths as follow them, straight
/// on through points in line; a closed one ends where it starts.
fn chains(segments: &[[DVec2; 2]]) -> Vec<Vec<DVec2>> {
    type Key = (i64, i64);
    let key = |p: DVec2| -> Key { ((p.x * 1e4).round() as i64, (p.y * 1e4).round() as i64) };
    let mut seen = HashSet::new();
    let segments: Vec<[DVec2; 2]> = segments
        .iter()
        .copied()
        .filter(|[a, b]| {
            let (a, b) = (key(*a), key(*b));
            a != b && seen.insert((a.min(b), a.max(b)))
        })
        .collect();
    let mut ends: HashMap<Key, Vec<usize>> = HashMap::new();
    for (n, [a, b]) in segments.iter().enumerate() {
        ends.entry(key(*a)).or_default().push(n);
        ends.entry(key(*b)).or_default().push(n);
    }
    let mut used = vec![false; segments.len()];
    let mut out = vec![];
    // from the ends and the crossings first, then what runs round
    let loose = |p: DVec2| ends[&key(p)].len() != 2;
    let starts = (0..segments.len())
        .flat_map(|n| [(n, false), (n, true)])
        .filter(|(n, back)| loose(segments[*n][*back as usize]))
        .chain((0..segments.len()).map(|n| (n, false)));
    for (n, back) in starts {
        if used[n] {
            continue;
        }
        let mut path = vec![segments[n][back as usize]];
        let mut next = Some(n);
        while let Some(n) = next {
            used[n] = true;
            let at = key(*path.last().expect("a path has a start"));
            let [a, b] = segments[n];
            let to = if key(a) == at { b } else { a };
            path.push(to);
            next = match &ends[&key(to)][..] {
                [x, y] => [*x, *y].into_iter().find(|s| !used[*s]),
                _ => None,
            };
        }
        out.push(straightened(path));
    }
    out
}

/// `path` without the points its line runs straight through.
fn straightened(path: Vec<DVec2>) -> Vec<DVec2> {
    let on = |a: DVec2, p: DVec2, b: DVec2| {
        let (u, w) = ((p - a).normalize_or_zero(), (b - p).normalize_or_zero());
        u.dot(w) > 0.0 && u.perp_dot(w).abs() < 1e-5
    };
    let mut out: Vec<DVec2> = vec![];
    for p in path {
        if let [.., a, b] = out[..] {
            if on(a, b, p) {
                out.pop();
            }
        }
        out.push(p);
    }
    // a closed one also over its start
    let n = out.len();
    if n > 4 && out[0].distance(out[n - 1]) < 1e-4 && on(out[n - 2], out[0], out[1]) {
        out.pop();
        out[0] = out[n - 2];
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn segments_chain_into_one_closed_path_and_leave_crossings() {
        let p = DVec2::new;
        // a square, one side in two pieces, drawn in any order
        let square = [
            [p(1.0, 1.0), p(1.0, 0.0)],
            [p(0.0, 0.0), p(0.4, 0.0)],
            [p(1.0, 0.0), p(0.4, 0.0)],
            [p(0.0, 1.0), p(0.0, 0.0)],
            [p(1.0, 1.0), p(0.0, 1.0)],
            [p(0.0, 1.0), p(1.0, 1.0)],
        ];
        let c = chains(&square);
        assert_eq!(c.len(), 1, "{c:?}");
        assert_eq!(c[0].len(), 5, "{c:?}");
        assert_eq!(c[0][0], c[0][4]);
        // three lines meeting stay three
        let y = [
            [p(0.0, 0.0), p(1.0, 0.0)],
            [p(0.0, 0.0), p(0.0, 1.0)],
            [p(0.0, 0.0), p(-1.0, -1.0)],
        ];
        assert_eq!(chains(&y).len(), 3);
    }

    #[test]
    fn a_line_takes_the_nearest_pen_and_type() {
        assert_eq!(
            drafted(0.5, None),
            LineLook {
                pen: LinePen::VeryThick,
                kind: LineType::Solid
            }
        );
        assert_eq!(drafted(0.13, Some(&[3.0, 1.5])).kind, LineType::Dashed);
        assert_eq!(
            drafted(0.1, Some(&[8.0, 1.5, 0.0, 1.5, 0.0, 1.5])).kind,
            LineType::DashDotDot
        );
    }
}
