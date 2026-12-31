//! Temporary dimensions (brief 02, 2.10 part 3): selecting a wall, a grid
//! line, a door or window, a column, or any other element on a level
//! (furniture, fixtures, equipment, a stair…) in a plan shows blue
//! dimensions to its nearest neighbours. As in PilonDesigner they measure
//! walls from the faces of their load-bearing core by default, never from
//! plaster, insulation or the centreline (the view strip's *Measure from*). Click a value and type a new one: the element
//! moves to make it true, and what it carries follows (the doors in a wall,
//! the walls on a grid line, the walls joined to a moved wall). The padlock
//! beside a value keeps it as a dimension that holds the spacing (see
//! [`creabim_core::holds`]); clicking a closed padlock lets it go.
//!
//! The typing is the tracker's (2.10 part 1): digits and length marks go in,
//! Backspace takes back, Enter sets it, Esc stops, and Tab moves on to the
//! next value.

use creabim_core::holds::{self, Place};
use creabim_core::walls::{self, WallRef};
use creabim_core::{Dimension, Element, ElementId, ElementKind, Model, Transaction, ViewKind};
use eframe::egui::{self, Color32, Painter, Pos2, Rect, Stroke, Vec2};
use glam::DVec2;
use std::collections::HashSet;

/// How a temporary dimension's value moves its element.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum How {
    /// The whole element moves along `n` (unit, from the neighbour toward
    /// the element): a wall, grid line or column.
    Spacing { n: DVec2 },
    /// A door or window slides along its wall; the value is the gap on its
    /// start side or its end side.
    Along { start_side: bool },
    /// A wall's own length (A4-7): typing it moves its `end` (else its
    /// start), the end nearer the middle of the view.
    Length { end: bool },
    /// A site area's or earthwork's own size across `n` (+X or +Y): typing
    /// it moves its side furthest along `n` (George 2026-12-03: "a
    /// vnutorne rozmery").
    Extent { n: DVec2 },
    /// A pipe's or duct's height at its end `end` (0 start, 1 end), above
    /// its floor, as Revit's elevation control at a pipe's end (George
    /// 2026-12-06): typing it raises or drops that end, so ends at
    /// different heights make a fall; the pipes joined there follow.
    Height { end: usize },
    /// A drafted circle's or arc's radius, from its centre `a` to `b` on
    /// it (George 2026-12-11): typing it makes the circle that size about
    /// the same centre.
    Radius,
}

/// One temporary dimension, in the plan's drawing.
#[derive(Clone, Debug, PartialEq)]
pub struct TempDim {
    /// The selected element, which moves.
    pub owner: ElementId,
    /// The neighbour measured to; none for a wall's end.
    pub other: Option<ElementId>,
    /// The point on the element, and the one on the neighbour.
    pub a: DVec2,
    pub b: DVec2,
    pub value: f64,
    pub how: How,
    /// The held dimension between the two already, if there is one.
    pub held: Option<ElementId>,
    /// What the neighbour is called in the status bar: "grid A", "W03".
    pub to: String,
    /// When `b` is on the neighbour's line run on past its end (an element
    /// outside the house measured to the house's outline), that end: a
    /// thin witness line joins the two.
    pub reach: Option<DVec2>,
}

/// The temporary dimension being typed into: in which view, for which
/// element, which of its values, and what has been typed.
#[derive(Clone, Debug, Default)]
pub struct TempState {
    pub editing: Option<(ElementId, ElementId, usize)>,
    pub typed: crate::tracker::Tracker,
    /// Where the pane was last clicked (drawing units): a dimension between
    /// two levels moves the level at the end nearer it (A5-2).
    pub click: Option<DVec2>,
    /// The selected wall's angle being typed into (George 2026-12-07):
    /// in which view, for which wall, which of its angles.
    pub angle: Option<(ElementId, ElementId, usize)>,
}

/// A drafted circle or arc drawn in `view`, selected: its radius from its
/// centre to the middle of the arc (to the right of a whole circle).
pub fn circle_dims(model: &Model, view: ElementId, id: ElementId) -> Vec<TempDim> {
    let Some(ElementKind::Detail(d)) = model.get(id).map(|e| &e.kind) else {
        return vec![];
    };
    let Some((c, r, a0, sweep)) = d.circle() else {
        return vec![];
    };
    if d.view != view {
        return vec![];
    }
    let at = if d.is_whole_circle() {
        0.0
    } else {
        a0 + sweep / 2.0
    };
    vec![TempDim {
        owner: id,
        other: None,
        a: c,
        b: c + DVec2::from_angle(at) * r,
        value: r,
        how: How::Radius,
        held: None,
        to: String::new(),
        reach: None,
    }]
}

/// A placed dimension whose two ends are on levels (in a section or
/// elevation): each end's level and its point in the drawing.
pub fn dim_levels(model: &Model, id: ElementId) -> Option<[(ElementId, DVec2); 2]> {
    let ElementKind::Dimension(d) = &model.get(id)?.kind else {
        return None;
    };
    let end = |p: &creabim_core::HostPoint| {
        let h = p.host?;
        let ElementKind::Level(l) = &model.get(h)?.kind else {
            return None;
        };
        Some((h, DVec2::new(p.local.x, l.elevation + p.local.y)))
    };
    let (a, b) = (end(&d.a)?, end(&d.b)?);
    (a.0 != b.0).then_some([a, b])
}

/// The value box of a placed dimension between two levels: typing moves
/// the level at the end nearer `click`, the other stays (A5-2).
fn dim_level_temp(model: &Model, id: ElementId, click: DVec2) -> Option<TempDim> {
    let [p, q] = dim_levels(model, id)?;
    let (mine, other) = if p.1.distance(click) <= q.1.distance(click) {
        (p, q)
    } else {
        (q, p)
    };
    let z = |l: ElementId| model.level(l).map_or(0.0, |l| l.elevation);
    let (zm, zo) = (z(mine.0), z(other.0));
    Some(TempDim {
        owner: mine.0,
        other: Some(other.0),
        a: mine.1,
        b: other.1,
        value: (zm - zo).abs(),
        how: How::Spacing {
            n: DVec2::new(0.0, if zm >= zo { 1.0 } else { -1.0 }),
        },
        held: matches!(&model.get(id)?.kind, ElementKind::Dimension(d) if d.held.is_some())
            .then_some(id),
        to: name_of(model, other.0),
        reach: None,
    })
}

fn name_of(model: &Model, id: ElementId) -> String {
    match model.get(id).map(|e| &e.kind) {
        Some(ElementKind::Grid(g)) => {
            format!("grid {}", creabim_core::grids::display_label(model, g))
        }
        Some(_) => model.get(id).map(|e| e.name.clone()).unwrap_or_default(),
        None => String::new(),
    }
}

fn level_of(model: &Model, id: ElementId) -> Option<ElementId> {
    match &model.get(id)?.kind {
        ElementKind::Wall(w) => Some(w.level),
        ElementKind::Column(c) => Some(c.level),
        ElementKind::Opening(o) => level_of(model, o.host),
        ElementKind::Object(o) => Some(o.level),
        ElementKind::Stair(s) => Some(s.level),
        ElementKind::Slab(s) => Some(s.level),
        ElementKind::Beam(b) => Some(b.level),
        ElementKind::Footing(f) => Some(f.level),
        ElementKind::Railing(r) => Some(r.level),
        ElementKind::RetainingWall(w) => Some(w.level),
        ElementKind::Fence(f) => Some(f.level),
        ElementKind::Pipe(p) => Some(p.level),
        // hard landscape and earthworks, measured from the house (George
        // 2026-12-03)
        ElementKind::Site(s) if site_measured(s) => Some(s.level),
        _ => None,
    }
}

/// A site element measured by temporary dimensions: an area or an
/// earthwork, not the ground or a plant.
fn site_measured(s: &creabim_core::Site) -> bool {
    matches!(
        s.form,
        creabim_core::site::SiteForm::Area { .. }
            | creabim_core::site::SiteForm::Building { .. }
            | creabim_core::site::SiteForm::Earthwork { .. }
    )
}

/// How far out a site element is measured to the house, m.
const SITE_REACH: f64 = 60.0;

/// From a point being drawn outside the house straight out to the
/// house's outline (the load-bearing faces, or the lines `wref` names) on
/// each side: (from, to) pairs, for the outline tools drawing hard
/// landscape or earthworks (George 2026-12-03: "docasne koty aspon od
/// domu").
pub fn from_house(model: &Model, level: ElementId, p: DVec2, wref: WallRef) -> Vec<(DVec2, DVec2)> {
    let outline = outline_lines(model, level, ElementId::new(), wref);
    let mut out = vec![];
    for dir in [DVec2::X, -DVec2::X, DVec2::Y, -DVec2::Y] {
        let hit = outline
            .iter()
            .filter(|(_, a, b)| (*b - *a).normalize_or_zero().dot(dir).abs() < 2e-3)
            .filter_map(|(_, a, b)| ray_hit(p, dir, *a - (*b - *a) * 1e4, *b + (*b - *a) * 1e4))
            .filter(|t| *t > 0.001 && *t <= SITE_REACH)
            .min_by(|x, y| x.total_cmp(y));
        if let Some(t) = hit {
            out.push((p, p + dir * t));
        }
    }
    out
}

/// The lines a selected element measures to, in a plan of `level`: grid
/// lines, and the walls on that level (but not `id` itself), each wall by
/// the lines `wref` names on it (its core's faces unless set otherwise):
/// (owner, a, b).
fn ref_lines(
    model: &Model,
    level: ElementId,
    id: ElementId,
    wref: WallRef,
) -> Vec<(ElementId, DVec2, DVec2)> {
    let mut out = vec![];
    for e in model.iter().filter(|e| e.id != id) {
        match &e.kind {
            ElementKind::Grid(g) if g.start.distance(g.end) > 1e-6 => {
                out.push((e.id, g.start, g.end))
            }
            ElementKind::Wall(w) if w.level == level && w.length() > 1e-6 => {
                let n = w.direction().perp();
                for o in walls::ref_offsets(model, w, wref) {
                    out.push((e.id, w.start + n * o, w.end + n * o));
                }
            }
            // not the insulation round a column or the XPS on a wall
            // column: dimensions run to load-bearing construction
            // (George 2026-11-22)
            ElementKind::Column(c)
                if c.level == level
                    && c.piece.is_none()
                    && !c.in_wall.as_ref().is_some_and(|w| w.of.is_some()) =>
            {
                let pts = c.outline();
                for i in 0..pts.len() {
                    out.push((e.id, pts[i], pts[(i + 1) % pts.len()]));
                }
            }
            // furniture and fixtures measure to one another too (George
            // 2026-11-22: "aj od iného zariaďovacieho predmetu")
            ElementKind::Object(o)
                if o.level == level
                    && matches!(model.get(id).map(|s| &s.kind), Some(ElementKind::Object(_))) =>
            {
                let Some(t) = creabim_core::objects::type_of(model, e) else {
                    continue;
                };
                let (lo, hi) = t.bounds();
                let pts = [
                    o.to_plan(DVec2::new(lo.x, lo.y)),
                    o.to_plan(DVec2::new(hi.x, lo.y)),
                    o.to_plan(DVec2::new(hi.x, hi.y)),
                    o.to_plan(DVec2::new(lo.x, hi.y)),
                ];
                for i in 0..4 {
                    out.push((e.id, pts[i], pts[(i + 1) % 4]));
                }
            }
            _ => {}
        }
    }
    out
}

/// The lines an element outside the house measures to, run on past their
/// ends: grid lines, and the walls on the house's outline by their outer
/// core face (the lines `wref` names when not measuring core faces). A wall
/// is on the outline when nothing stands out from its middle on one side
/// (its outer side); a free-standing wall gives both its faces; a wall
/// inside the house none.
fn outline_lines(
    model: &Model,
    level: ElementId,
    id: ElementId,
    wref: WallRef,
) -> Vec<(ElementId, DVec2, DVec2)> {
    let walls_here: Vec<(ElementId, &creabim_core::Wall)> = model
        .iter()
        .filter(|o| o.id != id)
        .filter_map(|o| match &o.kind {
            ElementKind::Wall(w) if w.level == level && w.length() > 1e-6 => Some((o.id, w)),
            _ => None,
        })
        .collect();
    let mut out = vec![];
    for o in model.iter().filter(|o| o.id != id) {
        if let ElementKind::Grid(g) = &o.kind {
            if g.start.distance(g.end) > 1e-6 {
                out.push((o.id, g.start, g.end));
            }
        }
    }
    for &(wid, w) in &walls_here {
        let n = w.direction().perp();
        let mid = (w.start + w.end) / 2.0;
        // nothing out from its middle on side `s` (within 50 m)
        let free = |s: f64| {
            let d = n * s;
            let from = mid + d * (w.thickness / 2.0 + 0.01);
            !walls_here.iter().any(|&(oid, ow)| {
                oid != wid && {
                    let e = ow.direction() * (ow.thickness / 2.0);
                    ray_hit(from, d, ow.start - e, ow.end + e).is_some_and(|t| t <= 50.0)
                }
            })
        };
        let sides: Vec<f64> = [1.0, -1.0].into_iter().filter(|s| free(*s)).collect();
        if sides.is_empty() {
            continue;
        }
        let offs: Vec<f64> = if wref == WallRef::CoreFace {
            let (a, b) = walls::core_span(model, w);
            sides
                .iter()
                .map(|s| if *s > 0.0 { a.max(b) } else { a.min(b) })
                .collect()
        } else {
            walls::ref_offsets(model, w, wref)
        };
        for k in offs {
            out.push((wid, w.start + n * k, w.end + n * k));
        }
    }
    out
}

/// Where the ray from `p` along unit `d` first crosses the segment `a`–`b`:
/// the distance along the ray.
fn ray_hit(p: DVec2, d: DVec2, a: DVec2, b: DVec2) -> Option<f64> {
    let e = b - a;
    let den = d.perp_dot(e);
    if den.abs() < 1e-9 {
        return None;
    }
    let w = a - p;
    let t = w.perp_dot(e) / den;
    let s = w.perp_dot(d) / den;
    (t > 1e-6 && (-1e-9..=1.0 + 1e-9).contains(&s)).then_some(t)
}

/// The box an element covers in plan, from its own shape where that is
/// quick to know, else from `foot` (its 3D body's box, from the pane).
fn footprint(model: &Model, id: ElementId, foot: Option<(DVec2, DVec2)>) -> Option<(DVec2, DVec2)> {
    let bbox = |pts: &[DVec2]| {
        let first = *pts.first()?;
        Some(
            pts.iter()
                .fold((first, first), |(lo, hi), p| (lo.min(*p), hi.max(*p))),
        )
    };
    match &model.get(id)?.kind {
        ElementKind::Column(c) => bbox(&c.outline()),
        ElementKind::Object(o) => {
            let Some(t) = creabim_core::objects::type_of(model, model.get(id)?) else {
                return foot;
            };
            let (lo, hi) = t.bounds();
            bbox(&[
                o.to_plan(DVec2::new(lo.x, lo.y)),
                o.to_plan(DVec2::new(hi.x, lo.y)),
                o.to_plan(DVec2::new(hi.x, hi.y)),
                o.to_plan(DVec2::new(lo.x, hi.y)),
            ])
        }
        ElementKind::Slab(s) => bbox(&s.boundary),
        ElementKind::Site(s) => bbox(s.boundary()?),
        _ => foot,
    }
}

/// The temporary dimensions of `id` in a plan of `level`. `near` (a drawing
/// point, the middle of the pane) places a grid line's dimensions where they
/// can be seen. Walls are measured by `wref` (PilonDesigner: the faces of
/// their load-bearing core, never plaster or the centreline); `foot` is the
/// box the element's body covers, for elements measured by their sides.
pub fn find(
    model: &Model,
    level: ElementId,
    id: ElementId,
    near: DVec2,
    wref: WallRef,
    foot: Option<(DVec2, DVec2)>,
) -> Vec<TempDim> {
    let Some(e) = model.get(id) else {
        return vec![];
    };
    if let ElementKind::Pipe(p) = &e.kind {
        return pipe_heights(model, id, p);
    }
    // a level in a section or elevation (A5-2): its height above the level
    // below and below the level above, at the middle of the pane
    if let ElementKind::Level(l) = &e.kind {
        let z = l.elevation;
        let others: Vec<(ElementId, f64)> = model
            .iter()
            .filter(|o| o.id != id)
            .filter_map(|o| match &o.kind {
                ElementKind::Level(m) => Some((o.id, m.elevation)),
                _ => None,
            })
            .collect();
        let below = others
            .iter()
            .filter(|o| o.1 < z - 1e-9)
            .max_by(|a, b| a.1.total_cmp(&b.1));
        let above = others
            .iter()
            .filter(|o| o.1 > z + 1e-9)
            .min_by(|a, b| a.1.total_cmp(&b.1));
        return [below, above]
            .into_iter()
            .flatten()
            .map(|&(o, oz)| TempDim {
                owner: id,
                other: Some(o),
                a: DVec2::new(near.x, z),
                b: DVec2::new(near.x, oz),
                value: (z - oz).abs(),
                // from the neighbour toward the level
                how: How::Spacing {
                    n: DVec2::new(0.0, if z > oz { 1.0 } else { -1.0 }),
                },
                held: holds::holding(model, id, o),
                to: name_of(model, o),
                reach: None,
            })
            .collect();
    }
    // a grid line is in every plan; the rest must be on this level
    if !matches!(e.kind, ElementKind::Grid(_)) && level_of(model, id) != Some(level) {
        return vec![];
    }
    let held = |other: ElementId| holds::holding(model, id, other);
    match &e.kind {
        ElementKind::Wall(_) | ElementKind::Grid(_) => {
            let Some(Place::Line(p, q)) = holds::place_of(model, id) else {
                return vec![];
            };
            let u = (q - p).normalize_or_zero();
            let n0 = u.perp();
            let len = p.distance(q);
            let is_grid = matches!(e.kind, ElementKind::Grid(_));
            // the element's own lines across it: a wall's by `wref`
            let mine: Vec<f64> = match &e.kind {
                ElementKind::Wall(w) => walls::ref_offsets(model, w, wref),
                _ => vec![0.0],
            };
            // a grid measures to grids; a wall to walls and grids
            let mut best: [Option<(f64, TempDim)>; 2] = [None, None];
            for o in model.iter().filter(|o| o.id != id) {
                let (r, s, theirs) = match &o.kind {
                    ElementKind::Grid(g) if g.start.distance(g.end) > 1e-6 => {
                        (g.start, g.end, vec![0.0])
                    }
                    ElementKind::Wall(w) if !is_grid && w.level == level && w.length() > 1e-6 => {
                        (w.start, w.end, walls::ref_offsets(model, w, wref))
                    }
                    _ => continue,
                };
                let oid = o.id;
                let v = (s - r).normalize_or_zero();
                if u.perp_dot(v).abs() > 2e-3 {
                    continue;
                }
                let off = (r - p).dot(n0);
                // a neighbour more than 10 m off measures nothing useful
                // (A4-7)
                if off.abs() < 0.001 || off.abs() > 10.0 {
                    continue;
                }
                let other_is_grid = matches!(o.kind, ElementKind::Grid(_));
                // where along the element the dimension sits: the middle of
                // where the two run side by side; a grid line's, nearest
                // the middle of the pane
                let (r0, r1) = {
                    let (x, y) = ((r - p).dot(u), (s - p).dot(u));
                    (x.min(y), x.max(y))
                };
                let (lo, hi) = (r0.max(0.0), r1.min(len));
                let t = if is_grid {
                    (near - p).dot(u).clamp(lo.min(hi), hi.max(lo))
                } else if lo < hi {
                    (lo + hi) / 2.0
                } else if other_is_grid {
                    len / 2.0
                } else {
                    // walls side by side only
                    continue;
                };
                // the neighbour's lines in this element's frame (it may run
                // the other way)
                let flip = if v.perp().dot(n0) < 0.0 { -1.0 } else { 1.0 };
                let theirs: Vec<f64> = theirs.iter().map(|x| off + x * flip).collect();
                let max = |v: &[f64]| v.iter().copied().fold(f64::MIN, f64::max);
                let min = |v: &[f64]| v.iter().copied().fold(f64::MAX, f64::min);
                // from this element's line on the neighbour's side to the
                // neighbour's line facing it
                let (from, to) = if off > 0.0 {
                    (max(&mine), min(&theirs))
                } else {
                    (min(&mine), max(&theirs))
                };
                let gap = (to - from) * off.signum();
                if gap < 0.001 {
                    continue;
                }
                let side = usize::from(off < 0.0);
                if best[side].as_ref().is_some_and(|(d, _)| *d <= gap) {
                    continue;
                }
                let a = p + u * t + n0 * from;
                best[side] = Some((
                    gap,
                    TempDim {
                        owner: id,
                        other: Some(oid),
                        a,
                        b: p + u * t + n0 * to,
                        value: gap,
                        how: How::Spacing {
                            n: -n0 * off.signum(),
                        },
                        held: held(oid),
                        to: name_of(model, oid),
                        reach: None,
                    },
                ));
            }
            let mut out: Vec<TempDim> = best.iter().flatten().map(|(_, d)| d.clone()).collect();
            // a wall always shows its own length, beside it on the side
            // with no gap shown (A4-7)
            if let ElementKind::Wall(w) = &e.kind {
                let side = if best[0].is_some() && best[1].is_none() {
                    -1.0
                } else {
                    1.0
                };
                let off = n0 * side * (w.thickness / 2.0 + 0.6);
                let end = (near - q).length() < (near - p).length();
                // corner to corner along its location line, where it meets
                // the same line of the walls at its corners: the faces a
                // dimension snaps to (George 2026-12-12: a wall stopping
                // 2 mm short of the corner read 9678 beside his 9 680)
                let (u0, u1) = walls::corner_span(model, id, w);
                out.push(TempDim {
                    owner: id,
                    other: None,
                    a: p + u * u0 + off,
                    b: p + u * u1 + off,
                    value: u1 - u0,
                    how: How::Length { end },
                    held: None,
                    to: "its length".into(),
                    reach: None,
                });
            }
            out
        }
        ElementKind::Opening(o) => {
            let Some(ElementKind::Wall(w)) = model.get(o.host).map(|h| &h.kind) else {
                return vec![];
            };
            let len = w.length();
            let d = w.direction();
            let n = d.perp();
            let (u0, u1) = (o.offset, o.offset + o.width);
            // what a jamb measures to along its wall: the wall's ends,
            // other openings' jambs, and where the walls meeting this one
            // have their reference lines (PilonDesigner: the core faces of
            // the adjoining walls, not their centrelines)
            let mut cands: Vec<(f64, Option<ElementId>)> = vec![(0.0, None), (len, None)];
            for x in model.iter().filter(|x| x.id != id) {
                match &x.kind {
                    ElementKind::Opening(p) if p.host == o.host => {
                        cands.push((p.offset, Some(x.id)));
                        cands.push((p.offset + p.width, Some(x.id)));
                    }
                    ElementKind::Wall(ow)
                        if x.id != o.host && ow.level == w.level && ow.length() > 1e-6 =>
                    {
                        let ou = ow.direction();
                        if d.perp_dot(ou).abs() < 0.2 {
                            continue;
                        }
                        // it must meet this wall: its centreline reaches it
                        let Some(tw) = ray_hit(w.start - d * 1e3, d, ow.start, ow.end)
                            .map(|t| t - 1e3)
                            .or_else(|| {
                                // or stops within this wall's thickness of it
                                let near_end = [ow.start, ow.end].into_iter().find(|e| {
                                    ((*e - w.start).dot(n)).abs() <= w.thickness / 2.0 + 0.05
                                })?;
                                Some((near_end - w.start).dot(d))
                            })
                        else {
                            continue;
                        };
                        if tw < -ow.thickness || tw > len + ow.thickness {
                            continue;
                        }
                        let on = ou.perp();
                        for off in walls::ref_offsets(model, ow, wref) {
                            if let Some(t) = ray_hit(
                                w.start - d * 1e3,
                                d,
                                ow.start + on * off - ou * 1e3,
                                ow.end + on * off + ou * 1e3,
                            ) {
                                cands.push((t - 1e3, Some(x.id)));
                            }
                        }
                    }
                    _ => {}
                }
            }
            let s = w.thickness / 2.0 + 0.35;
            let on = |u: f64| w.start + d * u + n * s;
            let to = |o: Option<ElementId>| match o {
                Some(x) => name_of(model, x),
                None => "the wall's end".to_string(),
            };
            let mut out = vec![];
            // the nearest on each side of the opening
            let left = cands
                .iter()
                .filter(|c| c.0 < u0 - 1e-4)
                .max_by(|a, b| a.0.total_cmp(&b.0));
            if let Some(&(at, other)) = left {
                out.push(TempDim {
                    owner: id,
                    other,
                    a: on(u0),
                    b: on(at),
                    value: u0 - at,
                    how: How::Along { start_side: true },
                    held: None,
                    to: to(other),
                    reach: None,
                });
            }
            let right = cands
                .iter()
                .filter(|c| c.0 > u1 + 1e-4)
                .min_by(|a, b| a.0.total_cmp(&b.0));
            if let Some(&(at, other)) = right {
                out.push(TempDim {
                    owner: id,
                    other,
                    a: on(u1),
                    b: on(at),
                    value: at - u1,
                    how: How::Along { start_side: false },
                    held: None,
                    to: to(other),
                    reach: None,
                });
            }
            out
        }
        // a column, furniture, a fixture, equipment, a stair, a footing…:
        // from the middle of each side of its box straight out to the
        // nearest wall core, column or grid line (PilonDesigner: every
        // element has its controlling dimensions, equipment too)
        _ => {
            let Some((lo, hi)) = footprint(model, id, foot) else {
                return vec![];
            };
            let c = (lo + hi) / 2.0;
            let inside = |p: DVec2| {
                p.x > lo.x - 1e-3 && p.x < hi.x + 1e-3 && p.y > lo.y - 1e-3 && p.y < hi.y + 1e-3
            };
            let lines: Vec<(ElementId, DVec2, DVec2)> = ref_lines(model, level, id, wref)
                .into_iter()
                .filter(|(_, a, b)| !(inside(*a) && inside(*b)))
                .collect();
            // the lines run on past their ends for what lies outside the
            // house (George 2026-11-22: "od obvodu domu"): grid lines, and
            // the outer core face of each wall on the house's outline
            let outline = outline_lines(model, level, id, wref);
            // a paved area or an earthwork lies further out
            let reach_max = if matches!(e.kind, ElementKind::Site(_)) {
                SITE_REACH
            } else {
                10.0
            };
            let mut out = vec![];
            for (from, dir) in [
                (DVec2::new(hi.x, c.y), DVec2::X),
                (DVec2::new(lo.x, c.y), -DVec2::X),
                (DVec2::new(c.x, hi.y), DVec2::Y),
                (DVec2::new(c.x, lo.y), -DVec2::Y),
            ] {
                // from a hair inside its side, so what it stands against
                // (flush, 0 mm) is measured too
                const BACK: f64 = 1e-4;
                let hit = lines
                    .iter()
                    .filter_map(|(o, a, b)| {
                        let t = ray_hit(from - dir * BACK, dir, *a, *b)? - BACK;
                        Some((t.max(0.0), *o, None))
                    })
                    .filter(|(t, _, _)| *t <= 10.0)
                    .min_by(|x, y| x.0.total_cmp(&y.0));
                // nothing straight out (an element outside the house): to
                // the nearest wall face or grid line square to the ray, run
                // on past its end (George 2026-11-22: to the outline too)
                let hit = hit.or_else(|| {
                    outline
                        .iter()
                        .filter(|(_, a, b)| (*b - *a).normalize_or_zero().dot(dir).abs() < 2e-3)
                        .filter_map(|(o, a, b)| {
                            let t = ray_hit(from, dir, *a - (*b - *a) * 1e4, *b + (*b - *a) * 1e4)?;
                            let at = from + dir * t;
                            let end = if at.distance(*a) < at.distance(*b) {
                                *a
                            } else {
                                *b
                            };
                            Some((t, *o, Some(end)))
                        })
                        .filter(|(t, _, _)| *t > 0.001 && *t <= reach_max)
                        .min_by(|x, y| x.0.total_cmp(&y.0))
                });
                let Some((t, oid, reach)) = hit else { continue };
                out.push(TempDim {
                    owner: id,
                    other: Some(oid),
                    a: from,
                    b: from + dir * t,
                    value: t,
                    how: How::Spacing { n: -dir },
                    held: held(oid),
                    to: name_of(model, oid),
                    reach,
                });
            }
            // a paved area or an earthwork: its own width and length
            if matches!(e.kind, ElementKind::Site(_)) {
                const OFF: f64 = 0.6;
                out.push(TempDim {
                    owner: id,
                    other: None,
                    // under it: the house's dimension often runs up from
                    // its top side's middle
                    a: DVec2::new(lo.x, lo.y - OFF),
                    b: DVec2::new(hi.x, lo.y - OFF),
                    value: hi.x - lo.x,
                    how: How::Extent { n: DVec2::X },
                    held: None,
                    to: "its width".into(),
                    reach: None,
                });
                out.push(TempDim {
                    owner: id,
                    other: None,
                    a: DVec2::new(lo.x - OFF, lo.y),
                    b: DVec2::new(lo.x - OFF, hi.y),
                    value: hi.y - lo.y,
                    how: How::Extent { n: DVec2::Y },
                    held: None,
                    to: "its length".into(),
                    reach: None,
                });
            }
            out
        }
    }
}

/// `d` made `value` long: the transaction that moves its element, with the
/// status bar's message; else why it can't.
/// A pipe's two end heights: each chip beside its end, out to the side
/// of the run (a vertical pipe's bottom below, its top above).
fn pipe_heights(model: &Model, id: ElementId, p: &creabim_core::mep::Pipe) -> Vec<TempDim> {
    let (a, b) = (p.start.truncate(), p.end.truncate());
    // a riser's ends from ±0,000, as in Properties (George 2026-12-10)
    let (up, to) = if a.distance(b) < 1e-6 {
        (
            model.level(p.level).map_or(0.0, |l| l.elevation),
            "±0,000".to_string(),
        )
    } else {
        (0.0, crate::i18n::tr("the floor"))
    };
    let run = (b - a).normalize_or_zero();
    let side = if run == DVec2::ZERO {
        DVec2::X
    } else {
        run.perp()
    };
    let lower = usize::from(p.end.z < p.start.z);
    [(0, a, p.start.z), (1, b, p.end.z)]
        .into_iter()
        .map(|(end, at, z)| {
            // which way the chip sits: off the run's end, to its side; on a
            // riser below its bottom and above its top
            let away = if run == DVec2::ZERO {
                if end == lower {
                    DVec2::new(0.6, -1.0)
                } else {
                    DVec2::new(0.6, 1.0)
                }
            } else {
                let out = if end == 0 { -run } else { run };
                out + side
            };
            TempDim {
                owner: id,
                other: None,
                a: at,
                b: at + away.normalize() * 1e-3,
                value: z + up,
                how: How::Height { end },
                held: None,
                to: to.clone(),
                reach: None,
            }
        })
        .collect()
}

/// A pipe's end `end` set to `z` above its floor; what is joined there
/// follows.
fn set_height(
    model: &Model,
    d: &TempDim,
    end: usize,
    z: f64,
) -> Result<(Transaction, String), String> {
    let e = model.get(d.owner).ok_or("It is gone.")?;
    let mut n = e.clone();
    let ElementKind::Pipe(p) = &mut n.kind else {
        return Err("It is not a pipe.".into());
    };
    // a riser's chips are from ±0,000
    let typed = z;
    let z = if p.start.truncate().distance(p.end.truncate()) < 1e-6 {
        z - model.level(p.level).map_or(0.0, |l| l.elevation)
    } else {
        z
    };
    let q = if end == 0 { &mut p.start } else { &mut p.end };
    if (q.z - z).abs() < 1e-7 {
        return Err("Already that high.".into());
    }
    q.z = z;
    if p.length() < 0.005 {
        return Err("That would leave the pipe with no length.".into());
    }
    let mut changed = vec![n.clone()];
    let (follow, dropped) = creabim_core::joins::follow_dropping(model, &mut changed);
    let mut tx = Transaction::new(format!("Set the height of {}", e.name)).replace(e.clone(), n);
    for (o, f) in follow {
        if o.id != e.id {
            tx = tx.replace(o, f);
        }
    }
    // a vertical piece whose ends the height brought together goes
    // (George 2026-12-10: a 2 cm stub left on a drain's tee)
    for id in dropped {
        tx = tx.remove_cascade(model, id);
    }
    Ok((
        tx,
        format!("{} Z {}", crate::i18n::tr("Height set:"), bare(typed)),
    ))
}

pub fn set(model: &Model, d: &TempDim, value: f64) -> Result<(Transaction, String), String> {
    if let How::Height { end } = d.how {
        return set_height(model, d, end, value);
    }
    if d.how == How::Radius {
        if value <= 0.0 {
            return Err("Type a radius more than zero.".into());
        }
        let e = model.get(d.owner).ok_or("It is gone.")?;
        let mut now = e.clone();
        let ElementKind::Detail(c) = &mut now.kind else {
            return Err("It is not a circle.".into());
        };
        c.set_radius(value);
        let msg = format!(
            "Radius {} → {}. Ctrl+Z to undo.",
            crate::units::len(d.value),
            crate::units::len(value)
        );
        return Ok((
            Transaction::new("Set circle radius").replace(e.clone(), now),
            msg,
        ));
    }
    // 0 sets it flush against what it measures to; a length must be more
    if value < 0.0 || (value == 0.0 && matches!(d.how, How::Length { .. } | How::Extent { .. })) {
        return Err(if value < 0.0 {
            "Type a distance of zero or more.".into()
        } else {
            "Type a length more than zero.".into()
        });
    }
    let e = model.get(d.owner).ok_or("It is gone.")?;
    let delta = value - d.value;
    if delta.abs() < 1e-7 {
        return Err("Already that far.".into());
    }
    let label = format!("Set {} from {}", e.name, d.to);
    let mut tx = Transaction::new(label);
    match d.how {
        How::Spacing { n } => {
            let keep: HashSet<ElementId> = d.other.into_iter().collect();
            for (o, now) in holds::shift(model, d.owner, n * delta, &keep) {
                tx = tx.replace(o, now);
            }
            // a held spacing typed anew is held at the new value
            if let Some(h) = d.held.and_then(|h| model.get(h)) {
                let mut now = h.clone();
                if let ElementKind::Dimension(dim) = &mut now.kind {
                    dim.held = Some(value);
                }
                tx = tx.replace(h.clone(), now);
            }
        }
        How::Length { end } => {
            // the end moves as its grip would, walls joined to it following
            let kind = crate::handles::HandleKind::WallEnd { end };
            let ElementKind::Wall(w) = &e.kind else {
                return Err("It is not a wall.".into());
            };
            // from the end of its location line, where the grip is: a
            // centreline point there would shift the end across by the
            // line's offset and turn the wall (George 2026-12-08)
            let (a, b) = creabim_core::walls::location_line(model, w);
            let (from, dir) = if end {
                (b, w.direction())
            } else {
                (a, -w.direction())
            };
            let z = model.level(w.level).map_or(0.0, |l| l.elevation);
            let (orig, joined) = crate::handles::originals(model, d.owner, kind);
            let out = crate::handles::apply(
                model,
                &orig,
                &joined,
                kind,
                from.extend(z),
                (from + dir * delta).extend(z),
                0.0,
            )?;
            for (o, now) in orig.into_iter().zip(out) {
                tx = tx.replace(o, now);
            }
        }
        How::Height { .. } => unreachable!("heights are set above"),
        How::Radius => unreachable!("radii are set above"),
        How::Extent { n } => {
            // the points on its far side along `n` move out
            let ElementKind::Site(site) = &e.kind else {
                return Err("It is not a site area.".into());
            };
            let far = site
                .boundary()
                .ok_or("It has no outline.")?
                .iter()
                .map(|p| p.dot(n))
                .fold(f64::MIN, f64::max);
            let mut now = e.clone();
            if let ElementKind::Site(s) = &mut now.kind {
                use creabim_core::site::SiteForm;
                let pts: Option<&mut Vec<DVec2>> = match &mut s.form {
                    SiteForm::Area { boundary, .. }
                    | SiteForm::Building { boundary, .. }
                    | SiteForm::Earthwork { boundary, .. } => Some(boundary),
                    _ => None,
                };
                for p in pts.into_iter().flatten() {
                    if (p.dot(n) - far).abs() < 1e-6 {
                        *p += n * delta;
                    }
                }
            }
            tx = tx.replace(e.clone(), now);
        }
        How::Along { start_side } => {
            let ElementKind::Opening(o) = &e.kind else {
                return Err("It is not in a wall.".into());
            };
            let len = match model.get(o.host).map(|h| &h.kind) {
                Some(ElementKind::Wall(w)) => w.length(),
                _ => return Err("It is not in a wall.".into()),
            };
            let offset = o.offset + if start_side { delta } else { -delta };
            if offset < -1e-9 || offset + o.width > len + 1e-9 {
                return Err(format!("{} would run past the end of its wall.", e.name));
            }
            let mut now = e.clone();
            if let ElementKind::Opening(o) = &mut now.kind {
                o.offset = offset.max(0.0);
            }
            tx = tx.replace(e.clone(), now);
        }
    }
    let way = if delta > 0.0 { "+" } else { "−" };
    let msg = format!(
        "Moved {} {way}{}: {} → {} from {}. Ctrl+Z to undo.",
        e.name,
        crate::units::len(delta.abs()),
        crate::units::len(d.value),
        crate::units::len(value),
        d.to
    );
    Ok((tx, msg))
}

/// The padlock: keep `d` as a dimension in `view` that holds its spacing,
/// or, when it is held already, let it go.
pub fn padlock(model: &Model, view: ElementId, d: &TempDim) -> Option<(Transaction, String)> {
    if let Some(h) = d.held.and_then(|h| model.get(h)) {
        let mut now = h.clone();
        if let ElementKind::Dimension(dim) = &mut now.kind {
            dim.held = None;
        }
        return Some((
            Transaction::new("Unlock dimension").replace(h.clone(), now),
            format!(
                "Unlocked: {} no longer holds its spacing to {}.",
                name_of(model, d.owner),
                d.to
            ),
        ));
    }
    let other = d.other?;
    let How::Spacing { .. } = d.how else {
        return None;
    };
    let ElementKind::View(v) = &model.get(view)?.kind else {
        return None;
    };
    // levels are locked in a section or elevation, the rest in plans
    let level = matches!(model.get(d.owner)?.kind, ElementKind::Level(_));
    if level != matches!(v.kind, ViewKind::Section { .. }) {
        return None;
    }
    // a dimension already placed between two levels here holds itself
    // rather than gaining a twin (A5-2)
    if level {
        let placed = model.iter().find(|e| match &e.kind {
            ElementKind::Dimension(dim) => {
                dim.view == view
                    && dim_levels(model, e.id).is_some_and(|[p, q]| {
                        (p.0 == d.owner && q.0 == other) || (p.0 == other && q.0 == d.owner)
                    })
            }
            _ => false,
        });
        if let Some(e) = placed {
            let mut now = e.clone();
            if let ElementKind::Dimension(dim) = &mut now.kind {
                dim.held = Some(d.value);
            }
            return Some((
                Transaction::new("Lock dimension").replace(e.clone(), now),
                format!(
                    "Locked: {} keeps {} from {}. Moving either moves the other.",
                    name_of(model, d.owner),
                    crate::units::len(d.value),
                    d.to
                ),
            ));
        }
    }
    let a = creabim_geom::annotate::attach(model, v, Some(d.owner), d.a);
    let b = creabim_geom::annotate::attach(model, v, Some(other), d.b);
    let mut dim = Dimension::linear(view, a, b, 0.0);
    dim.held = Some(d.value);
    let e = Element::new("Dimension", ElementKind::Dimension(dim));
    Some((
        Transaction::new("Lock dimension").insert(e),
        format!(
            "Locked: {} keeps {} from {}. Moving either moves the other.",
            name_of(model, d.owner),
            crate::units::len(d.value),
            d.to
        ),
    ))
}

/// A wall's angle to a wall it meets, as written by it: `90°` when square
/// (within 0,005°), else to two places with how far it is off square when
/// it is near it: `89,47° (−0,53°)`.
pub fn angle_text(deg: f64) -> String {
    // three decimals (George 2026-12-12): a wall off square by less than
    // a hundredth of a degree shows too
    let c = |v: f64| format!("{v:.3}").replace('.', ",");
    let off = deg - 90.0;
    if is_square(deg) {
        "90,000°".into()
    } else if off.abs() < 10.0 {
        let sign = if off < 0.0 { "−" } else { "+" };
        format!("{}° ({sign}{}°)", c(deg), c(off.abs()))
    } else {
        format!("{}°", c(deg))
    }
}

/// Is the angle square, as [`angle_text`] writes it (to three decimals)?
pub fn is_square(deg: f64) -> bool {
    (deg - 90.0).abs() < 0.0005
}

/// Draw the angles at which walls meet (George 2026-12-02): an arc between
/// the two in the temporary dimensions' blue, a square mark when they are
/// square, and the value in a chip, orange when not square.
/// Draw [`from_house`]'s dimensions: each a thin blue line with its
/// length on a chip at its middle.
pub fn draw_from_house(
    painter: &Painter,
    xf: &crate::planview::Xf,
    dims: &[(DVec2, DVec2)],
    dark: bool,
) {
    let ink = blue(dark);
    let mut taken: Vec<Rect> = chips_taken(painter.ctx());
    let before = taken.len();
    for (a, b) in dims {
        let (p, q) = (xf.to_screen(*a), xf.to_screen(*b));
        painter.extend(egui::Shape::dashed_line(
            &[p, q],
            Stroke::new(1.0, ink),
            6.0,
            3.0,
        ));
        for e in [p, q] {
            painter.circle_filled(e, 2.0, ink);
        }
        let text = crate::units::len(a.distance(*b));
        let galley = painter.layout_no_wrap(text, egui::FontId::proportional(12.0), Color32::WHITE);
        let size = galley.size() + Vec2::new(8.0, 4.0);
        let r = Rect::from_center_size(p + (q - p) / 2.0, size);
        let r = r.translate(clear_of(r, q - p, &taken));
        taken.push(r);
        painter.rect_filled(r, 3.0, ink);
        painter.galley(r.min + Vec2::new(4.0, 2.0), galley, Color32::WHITE);
    }
    chips_add(painter.ctx(), &taken[before..]);
}

pub fn draw_angles(
    painter: &Painter,
    xf: &crate::planview::Xf,
    angles: &[creabim_core::walls::WallAngle],
    dark: bool,
) {
    draw_angles_with(painter, xf, angles, dark, None, None);
}

/// [`draw_angles`], with the angle `edit.0` showing what is typed into it
/// (`edit.1`) on a white chip, and the chip under `over` outlined; returns
/// where each value's chip is on screen.
fn draw_angles_with(
    painter: &Painter,
    xf: &crate::planview::Xf,
    angles: &[creabim_core::walls::WallAngle],
    dark: bool,
    edit: Option<(usize, &str)>,
    over: Option<Pos2>,
) -> Vec<Rect> {
    let ink = blue(dark);
    let stroke = Stroke::new(1.2, ink);
    let k = 1.0 / xf.scale.max(1e-6) as f64;
    let mut used: Vec<Rect> = vec![];
    let others = chips_taken(painter.ctx());
    for (i, a) in angles.iter().enumerate() {
        let sq = is_square(a.degrees);
        let typing = edit.filter(|e| e.0 == i).map(|e| e.1);
        let r = 40.0 * k;
        if sq {
            let q = 11.0 * k;
            let pts = [
                a.at + a.mine * q,
                a.at + (a.mine + a.theirs) * q,
                a.at + a.theirs * q,
            ];
            painter.add(egui::Shape::line(
                pts.iter().map(|p| xf.to_screen(*p)).collect(),
                stroke,
            ));
        } else {
            let sweep = a.degrees.to_radians() * a.mine.perp_dot(a.theirs).signum();
            let n = 24;
            let pts: Vec<Pos2> = (0..=n)
                .map(|i| {
                    let t = sweep * i as f64 / n as f64;
                    let d = a.mine * t.cos() + a.mine.perp() * t.sin();
                    xf.to_screen(a.at + d * r)
                })
                .collect();
            painter.add(egui::Shape::line(pts, stroke));
        }
        let bis = (a.mine + a.theirs).normalize_or(a.mine.perp());
        let text = match typing {
            Some("") => "|°".to_string(),
            Some(t) => format!("{}|°", t.replace('.', ",")),
            None => angle_text(a.degrees),
        };
        let galley = painter.layout_no_wrap(text, egui::FontId::proportional(12.0), Color32::WHITE);
        let size = galley.size() + Vec2::new(10.0, 4.0);
        // the chip just past the arc, on the line halving the angle
        let c0 = xf.to_screen(a.at);
        let out = (xf.to_screen(a.at + bis * k * 10.0) - c0).normalized();
        let edge = (size.x / 2.0 / out.x.abs().max(1e-3)).min(size.y / 2.0 / out.y.abs().max(1e-3));
        let mut c = c0 + out * (40.0 + 4.0 + edge);
        // pushed further out past one already drawn at the same corner
        for _ in 0..8 {
            if !used
                .iter()
                .chain(&others)
                .any(|u| u.intersects(Rect::from_center_size(c, size)))
            {
                break;
            }
            c += out * 14.0;
        }
        let rect = Rect::from_center_size(c, size);
        used.push(rect);
        let hot = over.is_some_and(|p| rect.expand(2.0).contains(p));
        let (ground, number, edge) = if typing.is_some() {
            let (g, t) = chip(true);
            (g, t, CHIP)
        } else if sq {
            (CHIP, Color32::WHITE, Color32::WHITE)
        } else {
            (
                Color32::from_rgb(215, 105, 15),
                Color32::WHITE,
                Color32::WHITE,
            )
        };
        painter.rect(
            rect,
            5.0,
            ground,
            Stroke::new(if hot || typing.is_some() { 2.0 } else { 1.0 }, edge),
            egui::StrokeKind::Inside,
        );
        painter.galley_with_override_text_color(rect.min + Vec2::new(5.0, 2.0), galley, number);
    }
    chips_add(painter.ctx(), &used);
    used
}

/// The typed angle in degrees, as written with a comma or a point and
/// with or without the degree mark.
pub fn parse_angle(t: &str) -> Option<f64> {
    let t = t.trim().trim_end_matches('°').trim().replace(',', ".");
    let v: f64 = t.parse().ok()?;
    v.is_finite().then_some(v)
}

/// Turn the selected wall `id` so it meets the other wall of `a` at `deg`
/// degrees (George 2026-12-07): the wall turns about the corner, as a
/// temporary length dimension moves the selected element; the other wall
/// stays, the walls joined to the turned wall's far end follow it.
pub fn set_angle(
    model: &Model,
    id: ElementId,
    a: &creabim_core::walls::WallAngle,
    deg: f64,
) -> Result<(Transaction, String), String> {
    if !(deg > 0.0 && deg < 180.0) {
        return Err("Type an angle more than 0° and less than 180°.".into());
    }
    let delta = deg - a.degrees;
    if delta.abs() < 1e-6 {
        return Err("Already that angle.".into());
    }
    // `mine` turned from `theirs` counter-clockwise (+) or clockwise (−)
    let side = if a.theirs.perp_dot(a.mine) >= 0.0 {
        1.0
    } else {
        -1.0
    };
    let keep: HashSet<ElementId> = [a.other].into_iter().collect();
    let tx = creabim_geom::annotate::turned_about(model, id, a.at, side * delta, &keep)?;
    let msg = format!(
        "Turned {} to {} from {}. Ctrl+Z to undo.",
        name_of(model, id),
        angle_text(deg),
        name_of(model, a.other)
    );
    Ok((tx, msg))
}

/// The selected wall's angles to the walls it meets, drawn in a plan.
/// As a temporary length dimension's (George 2026-12-07), a click on an
/// angle's value lets a new one be typed: Enter turns the wall about the
/// corner to it, the other wall staying; Tab goes on to the next angle,
/// Esc stops. Some(result) when this frame's input was theirs. `live`
/// is off while the wall's end is dragged: then they are only drawn.
#[allow(clippy::too_many_arguments)]
pub fn wall_angles(
    ui: &egui::Ui,
    doc: &mut creabim_core::Document,
    view: ElementId,
    level: ElementId,
    id: ElementId,
    xf: &crate::planview::Xf,
    painter: &Painter,
    response: &egui::Response,
    temp: &mut TempState,
    status: &mut Option<String>,
    hint: &mut Option<&'static str>,
    live: bool,
) -> Option<Option<String>> {
    let dark = crate::theme::Palette::of(ui.ctx()).dark;
    let angles = match doc.model().get(id).map(|e| &e.kind) {
        Some(ElementKind::Wall(w)) if w.level == level => {
            walls::corner_angles(doc.model(), Some(id), w)
        }
        _ => vec![],
    };
    let editing = temp
        .angle
        .filter(|(v, w, i)| live && *v == view && *w == id && *i < angles.len());
    if temp.angle.is_some_and(|e| e.0 == view) && editing.is_none() {
        temp.angle = None;
        temp.typed.clear();
    }
    if angles.is_empty() {
        return None;
    }
    let pointer = ui
        .input(|i| i.pointer.hover_pos())
        .filter(|p| live && response.rect.contains(*p));
    let typed = temp.typed.fields[0].clone();
    let chips = draw_angles_with(
        painter,
        xf,
        &angles,
        dark,
        editing.map(|e| (e.2, typed.as_str())),
        pointer,
    );
    if !live {
        return None;
    }
    let over = pointer.and_then(|p| chips.iter().position(|r| r.expand(2.0).contains(p)));
    if over.is_some() {
        *hint = Some("Click the angle and type a new one: the wall turns about the corner, the other wall stays");
    }
    if let (Some(i), true) = (over, response.clicked()) {
        ui.ctx().request_repaint();
        temp.editing = None;
        temp.angle = Some((view, id, i));
        temp.typed.clear();
        *status = Some(format!(
            "Type the angle to {}, then Enter. Tab: the next angle; Esc: stop.",
            name_of(doc.model(), angles[i].other)
        ));
        return Some(None);
    }
    let (_, _, i) = editing?;
    if ui.ctx().egui_wants_keyboard_input() {
        return None;
    }
    let typing = temp.typed.typing();
    let stop = ui.input_mut(|inp| {
        if !typing {
            inp.consume_key(egui::Modifiers::NONE, egui::Key::Backspace);
        }
        inp.consume_key(egui::Modifiers::NONE, egui::Key::Delete);
        !typing && inp.consume_key(egui::Modifiers::NONE, egui::Key::Escape)
    });
    if stop {
        temp.angle = None;
        temp.typed.clear();
        *status = None;
        return Some(None);
    }
    let keys = temp.typed.keys(ui.ctx());
    if keys != crate::tracker::Keys::None {
        ui.ctx().request_repaint();
    }
    if temp.typed.active != 0 {
        // Tab: on to the next angle
        temp.typed.clear();
        temp.angle = Some((view, id, (i + 1) % angles.len()));
        return Some(None);
    }
    if keys != crate::tracker::Keys::Enter {
        return None;
    }
    let value = parse_angle(&temp.typed.fields[0]);
    temp.typed.clear();
    temp.angle = None;
    let Some(v) = value else {
        *status = Some("That doesn't read as an angle.".into());
        return Some(None);
    };
    match set_angle(doc.model(), id, &angles[i], v) {
        Ok((tx, msg)) => {
            if let Err(e) = doc.commit(tx) {
                return Some(Some(e.to_string()));
            }
            *status = Some(msg);
        }
        Err(m) => *status = Some(m),
    }
    Some(None)
}

/// The blue of temporary dimensions, for the theme.
fn blue(dark: bool) -> Color32 {
    if dark {
        Color32::from_rgb(120, 170, 245)
    } else {
        Color32::from_rgb(30, 100, 200)
    }
}

/// The ground of a temporary dimension's value.
const CHIP: Color32 = Color32::from_rgb(20, 80, 175);

/// Ground and number of a value chip: white on solid blue, or dark
/// blue on white while a value is typed.
fn chip(typing: bool) -> (Color32, Color32) {
    if typing {
        (Color32::WHITE, Color32::from_rgb(10, 30, 80))
    } else {
        (CHIP, Color32::WHITE)
    }
}

#[test]
fn chips_read() {
    let light = |c: Color32| 0.299 * c.r() as f32 + 0.587 * c.g() as f32 + 0.114 * c.b() as f32;
    for on in [false, true] {
        let (g, t) = chip(on);
        assert!((light(g) - light(t)).abs() > 150.0);
    }
}

#[test]
fn angles_read() {
    assert_eq!(angle_text(90.0004), "90,000°");
    assert_eq!(angle_text(90.001), "90,001° (+0,001°)");
    assert_eq!(angle_text(89.47), "89,470° (−0,530°)");
    assert_eq!(angle_text(90.5), "90,500° (+0,500°)");
    assert_eq!(angle_text(135.0), "135,000°");
}

/// A length's number alone, in the project's units.
fn bare(metres: f64) -> String {
    let s = crate::units::len(metres);
    let unit = format!(" {}", crate::units::symbol());
    s.strip_suffix(&unit).map(str::to_string).unwrap_or(s)
}

/// Where a dimension's value and padlock are drawn on screen.
struct Spot {
    value: Rect,
    lock: Option<Rect>,
}

fn layout(
    painter: &Painter,
    a: Pos2,
    b: Pos2,
    text: &str,
    lock: bool,
) -> (Spot, std::sync::Arc<egui::Galley>) {
    let g = painter.layout_no_wrap(
        text.to_string(),
        egui::FontId::proportional(13.0),
        Color32::WHITE,
    );
    let mid = a + (b - a) / 2.0;
    let size = g.size() + Vec2::new(12.0, 6.0);
    let lock_w = if lock { 18.0 } else { 0.0 };
    let whole = Rect::from_center_size(mid, Vec2::new(size.x + lock_w, size.y));
    let value = Rect::from_min_size(whole.min, size);
    let lock = lock.then(|| {
        Rect::from_min_size(
            Pos2::new(value.right() + 2.0, whole.top()),
            Vec2::new(16.0, size.y),
        )
    });
    (Spot { value, lock }, g)
}

/// The value chips drawn so far in this frame, in any view (length
/// values, angle values, the dimensions while drawing): each next one
/// keeps clear of them.
pub fn chips_taken(ctx: &egui::Context) -> Vec<Rect> {
    let frame = ctx.cumulative_frame_nr();
    ctx.data(|d| d.get_temp::<(u64, Vec<Rect>)>(egui::Id::new("tempdims.chips")))
        .filter(|(f, _)| *f == frame)
        .map(|(_, r)| r)
        .unwrap_or_default()
}

/// Note the chips drawn (see [`chips_taken`]).
pub fn chips_add(ctx: &egui::Context, rects: &[Rect]) {
    let mut all = chips_taken(ctx);
    all.extend_from_slice(rects);
    let frame = ctx.cumulative_frame_nr();
    ctx.data_mut(|d| d.insert_temp(egui::Id::new("tempdims.chips"), (frame, all)));
}

/// How far to slide a value chip `r` along its dimension line (`along`,
/// on screen) so it covers none of the chips in `taken`: nothing when it
/// is clear, else the nearest step either way that is (George 2026-12-07:
/// a vertical and a horizontal dimension's values on each other).
pub fn clear_of(r: Rect, along: Vec2, taken: &[Rect]) -> Vec2 {
    let hits = |r: Rect| taken.iter().any(|t| t.expand(2.0).intersects(r));
    if !hits(r) {
        return Vec2::ZERO;
    }
    let d = along.normalized();
    if !d.is_finite() || d == Vec2::ZERO {
        return Vec2::ZERO;
    }
    let step = 4.0;
    for k in 1..=60 {
        for sign in [1.0, -1.0] {
            let off = d * (step * k as f32 * sign);
            if !hits(r.translate(off)) {
                return off;
            }
        }
    }
    Vec2::ZERO
}

#[test]
fn chips_keep_clear() {
    let a = Rect::from_center_size(Pos2::new(100.0, 100.0), Vec2::new(40.0, 18.0));
    // a vertical dimension's chip on the same spot slides up or down
    let off = clear_of(a, Vec2::new(0.0, 50.0), &[a]);
    assert!(off.x == 0.0 && off.y.abs() >= 18.0);
    assert!(!a.expand(2.0).intersects(a.translate(off)));
    // clear already: stays
    let far = a.translate(Vec2::new(200.0, 0.0));
    assert_eq!(clear_of(far, Vec2::X, &[a]), Vec2::ZERO);
}

/// A small padlock, closed or open.
/// The mark by a dimension that holds its spacing: a small padlock,
/// `size` pixels high, centred on `c`. `current` (the dimension or one of
/// its ends selected) draws it strong and filled in the temporary
/// dimensions' blue; otherwise it is a faint grey outline, a ghost that
/// stays out of the way of the drawing.
pub fn held_mark(painter: &Painter, c: Pos2, size: f32, current: bool) {
    let k = size / 14.0 * if current { 1.0 } else { 0.85 };
    let colour = if current {
        Color32::from_rgb(40, 110, 220)
    } else {
        Color32::from_rgba_unmultiplied(110, 116, 128, 90)
    };
    let body = Rect::from_center_size(c + Vec2::new(0.0, 2.0 * k), Vec2::new(9.0 * k, 7.0 * k));
    let top = c.y - 5.5 * k;
    let pts = vec![
        Pos2::new(body.left() + 1.8 * k, body.top()),
        Pos2::new(body.left() + 1.8 * k, top + 2.0 * k),
        Pos2::new(c.x - 1.0 * k, top),
        Pos2::new(c.x + 1.0 * k, top),
        Pos2::new(body.right() - 1.8 * k, top + 2.0 * k),
        Pos2::new(body.right() - 1.8 * k, body.top()),
    ];
    let width = if current { 1.3 * k.max(0.8) } else { 1.0 };
    painter.add(egui::Shape::line(pts, Stroke::new(width, colour)));
    if current {
        painter.rect_filled(body, 1.5 * k, colour);
    } else {
        painter.rect_stroke(
            body,
            1.5 * k,
            Stroke::new(1.0, colour),
            egui::StrokeKind::Inside,
        );
    }
}

fn draw_lock(painter: &Painter, r: Rect, closed: bool, color: Color32, ground: Color32) {
    let c = r.center();
    let body = Rect::from_center_size(c + Vec2::new(0.0, 2.5), Vec2::new(10.0, 7.5));
    let shackle_x = if closed { 0.0 } else { 3.0 };
    let top = c.y - 6.0;
    let pts = [
        Pos2::new(body.left() + 2.0 + shackle_x, body.top()),
        Pos2::new(body.left() + 2.0 + shackle_x, top + 2.0),
        Pos2::new(c.x - 1.0 + shackle_x, top),
        Pos2::new(c.x + 1.0 + shackle_x, top),
        Pos2::new(body.right() - 2.0 + shackle_x, top + 2.0),
        Pos2::new(
            body.right() - 2.0 + shackle_x,
            body.top() - if closed { 0.0 } else { 2.5 },
        ),
    ];
    painter.rect_filled(r, 4.0, ground);
    painter.add(egui::Shape::line(pts.to_vec(), Stroke::new(1.4, color)));
    if closed {
        painter.rect_filled(body, 1.5, color);
    } else {
        painter.rect_stroke(body, 1.5, Stroke::new(1.4, color), egui::StrokeKind::Inside);
    }
}

/// Where the selected element's own padlock goes in plan: by the lower
/// right of what it covers, a wall's past its end.
fn lock_anchor(
    model: &Model,
    level: ElementId,
    id: ElementId,
    foot: Option<(DVec2, DVec2)>,
) -> Option<DVec2> {
    let e = model.get(id)?;
    if !creabim_core::lock::lockable(&e.kind) || level_of(model, id) != Some(level) {
        return None;
    }
    match &e.kind {
        ElementKind::Wall(w) => {
            // past the end nearer the top right, beside the wall
            let n = w.direction().perp();
            let end = if (w.end.x + w.end.y) >= (w.start.x + w.start.y) {
                w.end
            } else {
                w.start
            };
            let side = if n.x + n.y >= 0.0 { n } else { -n };
            Some(end + side * (w.thickness / 2.0 + 0.15))
        }
        ElementKind::Opening(o) => {
            let ElementKind::Wall(w) = &model.get(o.host)?.kind else {
                return None;
            };
            let (mid, along) = w.opening_mid(o);
            let n = along.perp();
            let side = if n.x + n.y >= 0.0 { n } else { -n };
            Some(mid + side * (w.thickness / 2.0 + 0.15))
        }
        // its lower right corner, clear of the dimensions from its sides
        _ => footprint(model, id, foot).map(|(lo, hi)| DVec2::new(hi.x, lo.y)),
    }
}

/// The selected element's padlock in plan (George 2026-11-22): open while
/// it can move, closed and blue when it is locked; a click locks or
/// unlocks it (see [`creabim_core::lock`]).
#[allow(clippy::too_many_arguments)]
fn element_lock(
    ui: &egui::Ui,
    doc: &mut creabim_core::Document,
    level: ElementId,
    id: ElementId,
    xf: &crate::planview::Xf,
    painter: &Painter,
    response: &egui::Response,
    foot: Option<(DVec2, DVec2)>,
    status: &mut Option<String>,
    hint: &mut Option<&'static str>,
) -> Option<Option<String>> {
    let at = lock_anchor(doc.model(), level, id, foot)?;
    let locked = doc.model().get(id)?.locked;
    let c = xf.to_screen(at) + Vec2::new(16.0, 16.0);
    let r = Rect::from_center_size(c, Vec2::new(20.0, 20.0));
    if !painter.clip_rect().contains(c) {
        return None;
    }
    let pal = crate::theme::Palette::of(ui.ctx());
    let over = ui
        .input(|i| i.pointer.hover_pos())
        .is_some_and(|p| response.rect.contains(p) && r.expand(2.0).contains(p));
    let (ground, ink) = if locked {
        (CHIP, Color32::WHITE)
    } else {
        (pal.raise, blue(pal.dark))
    };
    painter.rect(
        r,
        5.0,
        ground,
        Stroke::new(
            if over { 2.0 } else { 1.0 },
            if locked {
                Color32::WHITE
            } else {
                blue(pal.dark)
            },
        ),
        egui::StrokeKind::Inside,
    );
    crate::svgicon::paint(
        painter,
        r.shrink(3.0),
        if locked { "lock" } else { "lock-open" },
        ink,
    );
    if over {
        *hint = Some(if locked {
            "Locked: it can't be moved. Click the padlock to unlock it"
        } else {
            "Click the padlock to lock it against moving"
        });
    }
    if !(over && response.clicked()) {
        return None;
    }
    ui.ctx().request_repaint();
    let before = doc.model().get(id)?.clone();
    let mut after = before.clone();
    after.locked = !locked;
    let tx = Transaction::new(if locked { "Unlock" } else { "Lock" }).replace(before, after);
    if let Err(e) = doc.commit(tx) {
        return Some(Some(e.to_string()));
    }
    *status = Some(
        if locked {
            "Unlocked: it moves again."
        } else {
            "Locked: it can't be moved until you unlock it."
        }
        .into(),
    );
    Some(None)
}

/// Draw `id`'s temporary dimensions in a plan and take clicks and typing on
/// them. `quiet` while something else is going on (a drag, a modal edit):
/// they then stay hidden. Some(result) when this frame's input was theirs,
/// so the pane does nothing else with it.
#[allow(clippy::too_many_arguments)]
pub fn interact(
    ui: &egui::Ui,
    doc: &mut creabim_core::Document,
    view: ElementId,
    level: ElementId,
    xf: &crate::planview::Xf,
    painter: &Painter,
    response: &egui::Response,
    temp: &mut TempState,
    selection: &crate::selection::Selection,
    status: &mut Option<String>,
    hint: &mut Option<&'static str>,
    quiet: bool,
    wref: WallRef,
    foot: Option<(DVec2, DVec2)>,
) -> Option<Option<String>> {
    let id = match (selection.active, selection.others.is_empty()) {
        (Some(id), true) if !quiet => id,
        _ => {
            if temp.editing.is_some_and(|e| e.0 == view) {
                temp.editing = None;
                temp.typed.clear();
            }
            return None;
        }
    };
    if let Some(r) = element_lock(
        ui, doc, level, id, xf, painter, response, foot, status, hint,
    ) {
        return Some(r);
    }
    let near = xf.to_world(painter.clip_rect().center());
    let mut dims = circle_dims(doc.model(), view, id);
    if dims.is_empty() {
        dims = find(doc.model(), level, id, near, wref, foot);
    }
    if dims.is_empty() {
        dims.extend(dim_level_temp(doc.model(), id, temp.click.unwrap_or(near)));
    }
    let editing = temp
        .editing
        .filter(|(v, o, i)| *v == view && *o == id && *i < dims.len());
    if temp.editing.is_some_and(|e| e.0 == view) && editing.is_none() {
        temp.editing = None;
        temp.typed.clear();
    }
    if dims.is_empty() {
        return None;
    }
    let pal = crate::theme::Palette::of(ui.ctx());
    let ink = blue(pal.dark);
    let look = crate::handles::PillLook::of(&pal);
    let pointer = ui
        .input(|i| i.pointer.hover_pos())
        .filter(|p| response.rect.contains(*p));
    let mut clicked: Option<(usize, bool)> = None;
    // the value chips already placed: the next keeps clear of them
    // (George 2026-12-07, a vertical and a horizontal value on each other)
    let mut taken: Vec<Rect> = chips_taken(ui.ctx());
    let before = taken.len();
    // grips win over values (A4-7): where a value box would come within
    // 12 px of a grip, the dimension line steps further out
    let grips: Vec<Pos2> = crate::handles::handles_in(doc.model(), id, None, false)
        .iter()
        .map(|h| xf.to_screen(h.at.truncate()))
        .collect();
    for (i, d) in dims.iter().enumerate() {
        let (mut a, mut b) = (xf.to_screen(d.a), xf.to_screen(d.b));
        let height = matches!(d.how, How::Height { .. });
        if height {
            // a chip by the end, no dimension line
            let at = a + (b - a).normalized() * 30.0;
            a = at;
            b = at;
        }
        let out = {
            let from = a;
            let n = Vec2::new(-(b - a).y, (b - a).x).normalized();
            // away from the element's middle
            let mid =
                grips.iter().fold(Vec2::ZERO, |s, g| s + g.to_vec2()) / grips.len().max(1) as f32;
            if (from.to_vec2() - mid).dot(n) < 0.0 {
                -n
            } else {
                n
            }
        };
        let text_w = bare(d.value).len() as f32 * 7.0 + 30.0;
        for _ in 0..if height { 0 } else { 4 } {
            let mid = a + (b - a) / 2.0;
            let boxed = Rect::from_center_size(mid, Vec2::new(text_w, 20.0)).expand(12.0);
            if !grips.iter().any(|g| boxed.contains(*g)) {
                break;
            }
            a += out * 20.0;
            b += out * 20.0;
        }
        let (a, b) = (a, b);
        if let Some(r) = d.reach {
            // a thin witness from the neighbour's end out to where the
            // dimension measures its line run on
            let r = xf.to_screen(r);
            painter.add(egui::Shape::dashed_line(
                &[r, b],
                Stroke::new(1.0, ink.gamma_multiply(0.8)),
                5.0,
                4.0,
            ));
        }
        if !height {
            let along = (b - a).normalized();
            let tick = Vec2::new(-along.y, along.x) * 5.0;
            let stroke = Stroke::new(1.2, ink);
            painter.line_segment([a, b], stroke);
            for p in [a, b] {
                painter.line_segment([p - tick - along * 3.0, p + tick + along * 3.0], stroke);
            }
        }
        let on = editing.is_some_and(|e| e.2 == i);
        let text = if on && temp.typed.typing() {
            format!("{}|", temp.typed.fields[0])
        } else if on {
            "|".to_string()
        } else if height {
            format!("Z {}", bare(d.value))
        } else if d.how == How::Radius {
            format!("R {}", bare(d.value))
        } else {
            bare(d.value)
        };
        let lockable = d.held.is_some()
            || (d.other.is_some()
                && matches!(d.how, How::Spacing { .. })
                && holds::place_of(doc.model(), d.owner).is_some()
                && d.other
                    .and_then(|o| holds::place_of(doc.model(), o))
                    .is_some());
        let (mut spot, galley) = layout(painter, a, b, &text, lockable);
        let whole = spot.lock.map_or(spot.value, |l| spot.value.union(l));
        let shift = clear_of(whole, b - a, &taken);
        spot.value = spot.value.translate(shift);
        spot.lock = spot.lock.map(|l| l.translate(shift));
        taken.push(whole.translate(shift));
        let over_value = pointer.is_some_and(|p| spot.value.expand(2.0).contains(p));
        let over_lock =
            pointer.is_some_and(|p| spot.lock.is_some_and(|l| l.expand(2.0).contains(p)));
        // a solid chip with a white number, or white with a dark number
        // while typing: readable on any plan colour and in either theme
        let (ground, color) = chip(on);
        painter.rect(
            spot.value,
            5.0,
            ground,
            Stroke::new(
                if on || over_value { 2.0 } else { 1.0 },
                if on { CHIP } else { Color32::WHITE },
            ),
            egui::StrokeKind::Inside,
        );
        painter.galley_with_override_text_color(
            spot.value.min + Vec2::new(6.0, 3.0),
            galley,
            color,
        );
        if let Some(l) = spot.lock {
            draw_lock(
                painter,
                l,
                d.held.is_some(),
                if over_lock { look.number } else { ink },
                pal.raise,
            );
        }
        if over_value && d.how == How::Radius {
            *hint = Some("Click the value and type a new radius");
        } else if over_value {
            *hint = Some("Click the value and type a new one: the element moves to make it true");
        } else if over_lock {
            *hint = Some(if d.held.is_some() {
                "Click the padlock to let the spacing go"
            } else {
                "Click the padlock to keep this spacing: moving either then moves the other"
            });
        }
        if response.clicked() && (over_value || over_lock) {
            clicked = Some((i, over_lock));
        }
    }
    chips_add(ui.ctx(), &taken[before..]);
    if let Some((i, lock)) = clicked {
        ui.ctx().request_repaint();
        if lock {
            if let Some((tx, msg)) = padlock(doc.model(), view, &dims[i]) {
                if let Err(e) = doc.commit(tx) {
                    return Some(Some(e.to_string()));
                }
                *status = Some(msg);
            }
        } else {
            temp.editing = Some((view, id, i));
            temp.angle = None;
            temp.typed.clear();
            *status = Some(
                if matches!(dims[i].how, How::Height { .. }) && dims[i].to == "±0,000" {
                    crate::i18n::tr("Type the height of this end of the riser from ±0,000, then Enter. Tab: the other end; Esc: stop.")
                } else if dims[i].how == How::Radius {
                    crate::i18n::tr("Type the circle's radius, then Enter. Esc: stop.")
                } else if matches!(dims[i].how, How::Height { .. }) {
                    crate::i18n::tr("Type the height of this end above the floor (minus for below), then Enter. Tab: the other end; Esc: stop.")
                } else {
                    format!(
                        "Type the distance to {}, then Enter. Tab: the next value; Esc: stop.",
                        dims[i].to
                    )
                },
            );
        }
        return Some(None);
    }
    // typing into the value being edited
    if let Some((_, _, i)) = editing {
        if !ui.ctx().egui_wants_keyboard_input() {
            let typing = temp.typed.typing();
            // Backspace and Delete stay here, not deleting the element; Esc
            // with nothing typed stops
            let stop = ui.input_mut(|inp| {
                if !typing {
                    inp.consume_key(egui::Modifiers::NONE, egui::Key::Backspace);
                }
                inp.consume_key(egui::Modifiers::NONE, egui::Key::Delete);
                !typing && inp.consume_key(egui::Modifiers::NONE, egui::Key::Escape)
            });
            if stop {
                temp.editing = None;
                temp.typed.clear();
                *status = None;
                return Some(None);
            }
            let keys = temp.typed.keys(ui.ctx());
            if keys != crate::tracker::Keys::None {
                ui.ctx().request_repaint();
            }
            if temp.typed.active != 0 {
                // Tab: on to the next value
                temp.typed.clear();
                temp.editing = Some((view, id, (i + 1) % dims.len()));
                return Some(None);
            }
            if keys == crate::tracker::Keys::Enter {
                // a height may be below the floor
                let typed = if matches!(dims[i].how, How::Height { .. }) {
                    let t = temp.typed.fields[0].trim().to_string();
                    (!t.is_empty()).then(|| crate::units::parse(&t)).flatten()
                } else {
                    temp.typed.distance()
                };
                temp.typed.clear();
                temp.editing = None;
                let Some(v) = typed else {
                    *status = Some("That doesn't read as a length.".into());
                    return Some(None);
                };
                match set(doc.model(), &dims[i], v) {
                    Ok((tx, msg)) => {
                        if let Err(e) = doc.commit(tx) {
                            return Some(Some(e.to_string()));
                        }
                        *status = Some(msg);
                    }
                    Err(m) => *status = Some(m),
                }
                return Some(None);
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typing_a_walls_angle_turns_it_about_the_corner_the_other_wall_staying() {
        let level = Element::new(
            "1. NP",
            ElementKind::Level(Level {
                elevation: 0.0,
                height: 2.7,
            }),
        );
        let lid = level.id;
        let wall = |n: &str, a: DVec2, b: DVec2| {
            Element::new(n, ElementKind::Wall(Wall::new(lid, a, b, 0.3, 2.7)))
        };
        // W2 leaves the corner at 92° to W1; W3 is joined to W2's far end
        let far = DVec2::from_angle(92f64.to_radians()) * 4.0;
        let (w1, w2, w3) = (
            wall("W1", DVec2::new(5.0, 0.0), DVec2::ZERO),
            wall("W2", DVec2::ZERO, far),
            wall("W3", far, DVec2::new(5.0, far.y)),
        );
        let (i1, i2, i3) = (w1.id, w2.id, w3.id);
        let mut doc = Document::new();
        doc.commit(
            Transaction::new("p")
                .insert(level)
                .insert(w1)
                .insert(w2)
                .insert(w3),
        )
        .unwrap();
        let ends = |doc: &Document, id: ElementId| match &doc.model().get(id).unwrap().kind {
            ElementKind::Wall(w) => (w.start, w.end),
            _ => unreachable!(),
        };
        let angle_to = |doc: &Document, other: ElementId| {
            let ElementKind::Wall(w) = &doc.model().get(i2).unwrap().kind else {
                unreachable!()
            };
            walls::corner_angles(doc.model(), Some(i2), w)
                .into_iter()
                .find(|a| a.other == other)
                .unwrap()
        };
        let a = angle_to(&doc, i1);
        assert!((a.degrees - 92.0).abs() < 1e-6);
        assert_eq!(angle_text(a.degrees), "92,000° (+2,000°)");
        let before = ends(&doc, i1);
        let (tx, _) = set_angle(doc.model(), i2, &a, 90.0).unwrap();
        doc.commit(tx).unwrap();
        // square now; W1 untouched, W2 still starts at the corner, W3 followed
        assert!(is_square(angle_to(&doc, i1).degrees));
        assert_eq!(ends(&doc, i1), before);
        let (s2, e2) = ends(&doc, i2);
        assert!(s2.distance(DVec2::ZERO) < 1e-9);
        assert!(e2.distance(DVec2::new(0.0, 4.0)) < 1e-9);
        assert!(ends(&doc, i3).0.distance(e2) < 1e-9);
        // typed the other way round too
        let (tx, _) = set_angle(doc.model(), i2, &angle_to(&doc, i1), 75.5).unwrap();
        doc.commit(tx).unwrap();
        assert!((angle_to(&doc, i1).degrees - 75.5).abs() < 1e-6);
        assert!(set_angle(doc.model(), i2, &angle_to(&doc, i1), 180.0).is_err());
        assert!(set_angle(doc.model(), i2, &angle_to(&doc, i1), 75.5).is_err());
        assert_eq!(parse_angle("89,5°"), Some(89.5));
        assert_eq!(parse_angle(" 90 "), Some(90.0));
        assert_eq!(parse_angle("x"), None);
    }

    #[test]
    fn a_pipes_end_heights_show_and_typing_one_makes_a_fall_the_joined_pipe_following() {
        let mut doc = Document::from_model(creabim_core::sample::sample_house());
        let level = doc.model().levels().next().unwrap().0.id;
        let draft = crate::pipesui::PipeDraft::default();
        let mut a = draft.pipe(level, DVec2::new(0.0, 0.0), DVec2::new(4.0, 0.0));
        a.start.z = 0.5;
        a.end.z = 0.5;
        let mut b = draft.pipe(level, DVec2::new(4.0, 0.0), DVec2::new(4.0, 3.0));
        b.start.z = 0.5;
        b.end.z = 0.5;
        let (ea, eb) = (
            Element::new("a", ElementKind::Pipe(a)),
            Element::new("b", ElementKind::Pipe(b)),
        );
        let (ia, ib) = (ea.id, eb.id);
        doc.commit(Transaction::new("p").insert(ea).insert(eb))
            .unwrap();
        let dims = find(
            doc.model(),
            level,
            ia,
            DVec2::ZERO,
            WallRef::default(),
            None,
        );
        assert_eq!(dims.len(), 2);
        assert!(dims.iter().all(|d| (d.value - 0.5).abs() < 1e-12));
        let end = dims
            .iter()
            .find(|d| d.how == How::Height { end: 1 })
            .unwrap();
        let (tx, _) = set(doc.model(), end, 0.46).unwrap();
        doc.commit(tx).unwrap();
        let z = |id: ElementId| match &doc.model().get(id).unwrap().kind {
            ElementKind::Pipe(p) => (p.start.z, p.end.z),
            _ => panic!(),
        };
        assert_eq!(z(ia), (0.5, 0.46));
        // the pipe joined there drops with it; below the floor is fine
        assert!((z(ib).0 - 0.46).abs() < 1e-12);
        let end = &find(
            doc.model(),
            level,
            ib,
            DVec2::ZERO,
            WallRef::default(),
            None,
        )[1];
        assert!(set(doc.model(), end, -0.07).is_ok());
    }
    use creabim_core::{Document, Grid, Level, Wall};

    fn setup() -> (Document, ElementId, [ElementId; 3], ElementId) {
        crate::units::set(creabim_core::Units::metric());
        let level = Element::new(
            "Level 0",
            ElementKind::Level(Level {
                elevation: 0.0,
                height: 2.7,
            }),
        );
        let lid = level.id;
        let grid = |l: &str, x: f64| {
            Element::new(
                l,
                ElementKind::Grid(Grid {
                    label: l.into(),
                    start: DVec2::new(x, -2.0),
                    end: DVec2::new(x, 8.0),
                    group: None,
                }),
            )
        };
        let (a, b, c) = (grid("A", 0.0), grid("B", 3.4), grid("C", 7.0));
        let ids = [a.id, b.id, c.id];
        let wall = Element::new(
            "W01",
            ElementKind::Wall(Wall::new(
                lid,
                DVec2::new(3.4, 0.0),
                DVec2::new(3.4, 6.0),
                0.2,
                2.7,
            )),
        );
        let wid = wall.id;
        let plan = Element::new("Plan", ElementKind::View(creabim_core::View::plan(lid)));
        let mut doc = Document::new();
        doc.commit(
            Transaction::new("set up")
                .insert(level)
                .insert(plan)
                .insert(a)
                .insert(b)
                .insert(c)
                .insert(wall),
        )
        .unwrap();
        (doc, lid, ids, wid)
    }

    fn x(doc: &Document, id: ElementId) -> f64 {
        match &doc.model().get(id).unwrap().kind {
            ElementKind::Grid(g) => g.start.x,
            ElementKind::Wall(w) => w.start.x,
            _ => unreachable!(),
        }
    }

    #[test]
    fn a_wall_shows_its_length_and_typing_it_lengthens_the_wall() {
        let m = creabim_core::sample::sample_house();
        let (id, level, len) = m
            .iter()
            .find_map(|e| match &e.kind {
                ElementKind::Wall(w) => Some((e.id, w.level, w.length())),
                _ => None,
            })
            .unwrap();
        let dims = find(&m, level, id, DVec2::new(1e3, 1e3), WallRef::CoreFace, None);
        let d = dims
            .iter()
            .find(|d| matches!(d.how, How::Length { .. }))
            .expect("a wall's own length");
        assert!((d.value - len).abs() < 1e-9);
        // no gap to anything more than 10 m away
        assert!(dims
            .iter()
            .all(|d| d.value <= 10.0 || matches!(d.how, How::Length { .. })));
        let (tx, _) = set(&m, d, len + 0.5).unwrap();
        let mut doc = Document::from_model(m);
        doc.commit(tx).unwrap();
        let ElementKind::Wall(w) = &doc.model().get(id).unwrap().kind else {
            panic!()
        };
        assert!((w.length() - (len + 0.5)).abs() < 1e-6, "{}", w.length());
    }

    #[test]
    fn a_wall_stopping_short_of_its_corner_measures_to_the_corner() {
        // George 2026-12-12 (RD Sklenár): walls drawn on their core's
        // exterior face, one end 2,34 mm short of the corner; the join
        // closes it, his dimension reads 9 680, the length chip read 9678
        crate::units::set(creabim_core::Units::metric());
        let level = Element::new(
            "Level 0",
            ElementKind::Level(Level {
                elevation: 0.0,
                height: 2.7,
            }),
        );
        let lid = level.id;
        let wall = |a: DVec2, b: DVec2| {
            Element::new("W", ElementKind::Wall(Wall::new(lid, a, b, 0.3, 2.7)))
        };
        let side = wall(DVec2::new(0.0, 0.0), DVec2::new(0.0, 9.68 - 0.00234));
        let top = wall(DVec2::new(0.0, 9.68), DVec2::new(5.0, 9.68));
        let foot = wall(DVec2::new(5.0, 0.0), DVec2::new(0.0, 0.0));
        let sid = side.id;
        // as an old file has it: not yet put onto the corner
        let mut m = creabim_core::Model::default();
        Transaction::new("set up")
            .insert(level)
            .insert(side)
            .insert(top)
            .insert(foot)
            .apply(&mut m)
            .unwrap();
        let mut doc = Document::from_model(m);
        let dims = find(
            doc.model(),
            lid,
            sid,
            DVec2::new(1e3, 1e3),
            WallRef::CoreFace,
            None,
        );
        let d = dims
            .iter()
            .find(|d| matches!(d.how, How::Length { .. }))
            .expect("a wall's own length");
        assert!((d.value - 9.68).abs() < 1e-9, "{}", d.value);
        // typing it lengthens the wall by the difference
        let (tx, _) = set(doc.model(), d, 9.70).unwrap();
        doc.commit(tx).unwrap();
        let ElementKind::Wall(w) = &doc.model().get(sid).unwrap().kind else {
            panic!()
        };
        // corner to corner 9 700 (the end itself now exactly at the corner)
        let (u0, u1) = walls::corner_span(doc.model(), sid, w);
        assert!((u1 - u0 - 9.70).abs() < 1e-6, "{} {}", u1 - u0, w.length());
        assert!((w.length() - 9.70).abs() < 1e-6, "{}", w.length());
    }

    #[test]
    fn typing_the_length_of_a_wall_off_its_centreline_keeps_its_direction() {
        // George 2026-12-08: a 650 mm wall drawn along its core's exterior
        // face turned when its length was typed
        let (mut doc, lid, _, wid) = setup();
        let mut e = doc.model().get(wid).unwrap().clone();
        let before = e.clone();
        if let ElementKind::Wall(w) = &mut e.kind {
            w.thickness = 0.65;
            w.location = creabim_core::LocationLine::CoreExterior;
        }
        doc.commit(Transaction::new("thick").replace(before, e))
            .unwrap();
        let ElementKind::Wall(w0) = doc.model().get(wid).unwrap().kind.clone() else {
            panic!()
        };
        let dims = find(
            doc.model(),
            lid,
            wid,
            DVec2::new(1e3, 1e3),
            WallRef::CoreFace,
            None,
        );
        let d = dims
            .iter()
            .find(|d| matches!(d.how, How::Length { .. }))
            .expect("a wall's own length");
        let (tx, _) = set(doc.model(), d, d.value + 0.3).unwrap();
        doc.commit(tx).unwrap();
        let ElementKind::Wall(w) = &doc.model().get(wid).unwrap().kind else {
            panic!()
        };
        assert!(
            (w.length() - (w0.length() + 0.3)).abs() < 1e-6,
            "{}",
            w.length()
        );
        assert!(
            w.direction().distance(w0.direction()) < 1e-9,
            "{:?} → {:?}",
            w0.direction(),
            w.direction()
        );
    }

    #[test]
    fn typing_a_grid_spacing_moves_the_grid_and_the_walls_on_it() {
        let (mut doc, lid, [a, b, c], wall) = setup();
        let dims = find(
            doc.model(),
            lid,
            b,
            DVec2::new(3.0, 3.0),
            WallRef::CoreFace,
            None,
        );
        assert_eq!(dims.len(), 2);
        let to_a = dims.iter().find(|d| d.other == Some(a)).unwrap();
        assert!((to_a.value - 3.4).abs() < 1e-9);
        let (tx, msg) = set(doc.model(), to_a, 3.6).unwrap();
        doc.commit(tx).unwrap();
        assert!((x(&doc, b) - 3.6).abs() < 1e-9, "{msg}");
        assert!((x(&doc, wall) - 3.6).abs() < 1e-9);
        assert!((x(&doc, a)).abs() < 1e-9 && (x(&doc, c) - 7.0).abs() < 1e-9);
    }

    #[test]
    fn a_locked_spacing_holds_when_grid_a_moves() {
        let (mut doc, lid, [a, b, _], _) = setup();
        let view = doc
            .model()
            .iter()
            .find(|e| matches!(e.kind, ElementKind::View(_)))
            .unwrap()
            .id;
        let dims = find(
            doc.model(),
            lid,
            b,
            DVec2::new(3.0, 3.0),
            WallRef::CoreFace,
            None,
        );
        let to_a = dims.iter().find(|d| d.other == Some(a)).unwrap();
        let (tx, _) = padlock(doc.model(), view, to_a).unwrap();
        doc.commit(tx).unwrap();
        // grid A moves 0.3 left: B keeps 3400 from it
        let dims_a = find(
            doc.model(),
            lid,
            a,
            DVec2::new(3.0, 3.0),
            WallRef::CoreFace,
            None,
        );
        let a_to_b = dims_a.iter().find(|d| d.other == Some(b)).unwrap();
        assert!(a_to_b.held.is_some());
        let before = doc.model().get(a).unwrap().clone();
        let mut after = before.clone();
        if let ElementKind::Grid(g) = &mut after.kind {
            g.start.x -= 0.3;
            g.end.x -= 0.3;
        }
        doc.commit(Transaction::new("Move A").replace(before, after))
            .unwrap();
        assert!((x(&doc, b) - 3.1).abs() < 1e-9);
        // and typing the held spacing anew keeps it held at the new value
        let dims = find(
            doc.model(),
            lid,
            b,
            DVec2::new(3.0, 3.0),
            WallRef::CoreFace,
            None,
        );
        let to_a = dims.iter().find(|d| d.other == Some(a)).unwrap();
        let (tx, _) = set(doc.model(), to_a, 3.0).unwrap();
        doc.commit(tx).unwrap();
        assert!((x(&doc, b) - 2.7).abs() < 1e-9);
        assert!((x(&doc, a) + 0.3).abs() < 1e-9);
    }

    #[test]
    fn a_door_slides_to_the_gap_typed_from_the_wall_end_or_its_neighbour() {
        let (mut doc, lid, _, wall) = setup();
        let door = |offset: f64| {
            Element::new(
                "D01",
                ElementKind::Opening(creabim_core::Opening {
                    niche_depth: None,
                    head: None,
                    garage: None,
                    host: wall,
                    kind: creabim_core::OpeningKind::Door,
                    offset,
                    sill: 0.0,
                    width: 0.9,
                    height: 2.1,
                    material: None,
                    frame: Default::default(),
                    flip_hand: false,
                    flip_facing: false,
                    no_outer_sill: false,
                    no_inner_sill: false,
                    threshold: false,
                    threshold_material: None,
                    penetration: None,
                    setback: None,
                    reveal: None,
                    division: None,
                    door: None,
                    texts: None,
                    performance: None,
                }),
            )
        };
        let (d1, d2) = (door(1.0), door(4.0));
        let (i1, i2) = (d1.id, d2.id);
        doc.commit(Transaction::new("doors").insert(d1).insert(d2))
            .unwrap();
        let dims = find(doc.model(), lid, i1, DVec2::ZERO, WallRef::CoreFace, None);
        // to the wall's start (1000) and to the next door (4000 − 1900)
        let start = dims
            .iter()
            .find(|d| d.how == How::Along { start_side: true })
            .unwrap();
        let end = dims
            .iter()
            .find(|d| d.how == How::Along { start_side: false })
            .unwrap();
        assert!((start.value - 1.0).abs() < 1e-9 && start.other.is_none());
        assert!((end.value - 2.1).abs() < 1e-9 && end.other == Some(i2));
        let (tx, _) = set(doc.model(), end, 1.5).unwrap();
        doc.commit(tx).unwrap();
        let ElementKind::Opening(o) = &doc.model().get(i1).unwrap().kind else {
            unreachable!()
        };
        assert!((o.offset - 1.6).abs() < 1e-9);
        // past the wall's end is refused
        let dims = find(doc.model(), lid, i1, DVec2::ZERO, WallRef::CoreFace, None);
        let start = dims
            .iter()
            .find(|d| d.how == How::Along { start_side: true })
            .unwrap();
        assert!(set(doc.model(), start, 9.0).is_err());
    }
}

#[cfg(test)]
mod level_tests {
    use super::*;
    use creabim_core::{Dimension, Document, HostPoint, Level};

    fn levels() -> (Document, [ElementId; 3]) {
        crate::units::set(creabim_core::Units::metric());
        let mk = |n: &str, z: f64| {
            Element::new(
                n,
                ElementKind::Level(Level {
                    elevation: z,
                    height: 3.0,
                }),
            )
        };
        let (a, b, c) = (mk("Ground", 0.0), mk("First", 3.0), mk("Roof", 6.0));
        let ids = [a.id, b.id, c.id];
        let mut doc = Document::new();
        doc.commit(Transaction::new("levels").insert(a).insert(b).insert(c))
            .unwrap();
        (doc, ids)
    }

    #[test]
    fn a_level_measures_to_the_levels_below_and_above_and_typing_moves_it() {
        let (mut doc, [g, f, r]) = levels();
        let dims = find(
            doc.model(),
            ElementId::new(),
            f,
            DVec2::new(5.0, 0.0),
            WallRef::CoreFace,
            None,
        );
        assert_eq!(dims.len(), 2);
        assert_eq!(dims[0].other, Some(g));
        assert_eq!(dims[1].other, Some(r));
        assert!((dims[0].value - 3.0).abs() < 1e-9 && (dims[1].value - 3.0).abs() < 1e-9);
        // 2.5 m below the roof: the first floor goes up half a metre
        let (tx, _) = set(doc.model(), &dims[1], 2.5).unwrap();
        doc.commit(tx).unwrap();
        assert!((doc.model().level(f).unwrap().elevation - 3.5).abs() < 1e-9);
        assert!((doc.model().level(r).unwrap().elevation - 6.0).abs() < 1e-9);
        assert!((doc.model().level(g).unwrap().elevation).abs() < 1e-9);
    }

    #[test]
    fn a_dimension_between_two_levels_moves_the_level_nearer_the_click() {
        let (mut doc, [g, f, _]) = levels();
        let v = Element::new(
            "Section A",
            ElementKind::View(creabim_core::View::section(
                DVec2::ZERO,
                DVec2::new(10.0, 0.0),
                5.0,
                true,
            )),
        );
        let view = v.id;
        doc.commit(Transaction::new("view").insert(v)).unwrap();
        let on = |h: ElementId, x: f64| HostPoint {
            host: Some(h),
            local: DVec2::new(x, 0.0),
            from_end: false,
            body: None,
            step: None,
            across: None,
        };
        let dim = Element::new(
            "Dimension",
            ElementKind::Dimension(Dimension::linear(view, on(g, 2.0), on(f, 2.0), 0.5)),
        );
        let id = dim.id;
        doc.commit(Transaction::new("dim").insert(dim)).unwrap();
        // clicked near its top end: the first floor moves, the ground stays
        let d = dim_level_temp(doc.model(), id, DVec2::new(2.0, 2.8)).unwrap();
        assert_eq!(d.owner, f);
        let (tx, _) = set(doc.model(), &d, 2.7).unwrap();
        doc.commit(tx).unwrap();
        assert!((doc.model().level(f).unwrap().elevation - 2.7).abs() < 1e-9);
        assert!(doc.model().level(g).unwrap().elevation.abs() < 1e-9);
        // clicked near the bottom: the ground moves instead
        let d = dim_level_temp(doc.model(), id, DVec2::new(2.0, 0.1)).unwrap();
        assert_eq!(d.owner, g);
    }

    #[test]
    fn a_locked_level_spacing_carries_the_level_above() {
        let (mut doc, [g, f, r]) = levels();
        let v = Element::new(
            "Section A",
            ElementKind::View(creabim_core::View::section(
                DVec2::ZERO,
                DVec2::new(10.0, 0.0),
                5.0,
                true,
            )),
        );
        let view = v.id;
        doc.commit(Transaction::new("view").insert(v)).unwrap();
        // lock First to Roof, then type First 3.4 m above the ground
        let dims = find(
            doc.model(),
            view,
            f,
            DVec2::new(5.0, 0.0),
            WallRef::CoreFace,
            None,
        );
        let (tx, _) = padlock(doc.model(), view, &dims[1]).unwrap();
        doc.commit(tx).unwrap();
        let dims = find(
            doc.model(),
            view,
            f,
            DVec2::new(5.0, 0.0),
            WallRef::CoreFace,
            None,
        );
        assert_eq!(dims[0].other, Some(g));
        let (tx, _) = set(doc.model(), &dims[0], 3.4).unwrap();
        doc.commit(tx).unwrap();
        assert!((doc.model().level(f).unwrap().elevation - 3.4).abs() < 1e-9);
        assert!(
            (doc.model().level(r).unwrap().elevation - 6.4).abs() < 1e-9,
            "the roof keeps 3 m above"
        );
    }
}

#[cfg(test)]
mod core_tests {
    use super::*;
    use creabim_core::{Document, Level, Wall};

    fn level() -> Element {
        Element::new(
            "Ground",
            ElementKind::Level(Level {
                elevation: 0.0,
                height: 3.0,
            }),
        )
    }

    fn wall(level: ElementId, a: (f64, f64), b: (f64, f64), t: f64) -> Element {
        Element::new(
            "W",
            ElementKind::Wall(Wall::new(
                level,
                DVec2::new(a.0, a.1),
                DVec2::new(b.0, b.1),
                t,
                2.7,
            )),
        )
    }

    #[test]
    fn parallel_walls_measure_face_to_face_of_their_cores() {
        let l = level();
        let lid = l.id;
        // centrelines 4 m apart, 300 and 200 thick, no layers: all core
        let (a, b) = (
            wall(lid, (0.0, 0.0), (0.0, 5.0), 0.3),
            wall(lid, (4.0, 0.0), (4.0, 5.0), 0.2),
        );
        let (ia, ib) = (a.id, b.id);
        let mut doc = Document::new();
        doc.commit(Transaction::new("set up").insert(l).insert(a).insert(b))
            .unwrap();
        let dims = find(doc.model(), lid, ia, DVec2::ZERO, WallRef::CoreFace, None);
        let to_b = dims.iter().find(|d| d.other == Some(ib)).unwrap();
        assert!((to_b.value - 3.75).abs() < 1e-9, "{}", to_b.value);
        // the centre lines as before, when asked
        let dims = find(doc.model(), lid, ia, DVec2::ZERO, WallRef::Centre, None);
        let to_b = dims.iter().find(|d| d.other == Some(ib)).unwrap();
        assert!((to_b.value - 4.0).abs() < 1e-9);
        // typing the core gap moves the wall by the difference
        let dims = find(doc.model(), lid, ib, DVec2::ZERO, WallRef::CoreFace, None);
        let to_a = dims.iter().find(|d| d.other == Some(ia)).unwrap();
        let (tx, _) = set(doc.model(), to_a, 3.5).unwrap();
        doc.commit(tx).unwrap();
        let ElementKind::Wall(w) = &doc.model().get(ib).unwrap().kind else {
            unreachable!()
        };
        assert!((w.start.x - 3.75).abs() < 1e-9, "{}", w.start.x);
    }

    #[test]
    fn a_held_core_gap_holds_between_the_faces() {
        let l = level();
        let lid = l.id;
        let plan = Element::new("Plan", ElementKind::View(creabim_core::View::plan(lid)));
        let view = plan.id;
        let (a, b) = (
            wall(lid, (0.0, 0.0), (0.0, 5.0), 0.3),
            wall(lid, (4.0, 0.0), (4.0, 5.0), 0.2),
        );
        let (ia, ib) = (a.id, b.id);
        let mut doc = Document::new();
        doc.commit(
            Transaction::new("set up")
                .insert(l)
                .insert(plan)
                .insert(a)
                .insert(b),
        )
        .unwrap();
        let dims = find(doc.model(), lid, ib, DVec2::ZERO, WallRef::CoreFace, None);
        let to_a = dims.iter().find(|d| d.other == Some(ia)).unwrap();
        let (tx, _) = padlock(doc.model(), view, to_a).unwrap();
        doc.commit(tx).unwrap();
        // wall A moves 0.5 right: B follows and keeps 3750 between faces
        let before = doc.model().get(ia).unwrap().clone();
        let mut after = before.clone();
        if let ElementKind::Wall(w) = &mut after.kind {
            w.start.x += 0.5;
            w.end.x += 0.5;
        }
        doc.commit(Transaction::new("Move A").replace(before, after))
            .unwrap();
        let ElementKind::Wall(w) = &doc.model().get(ib).unwrap().kind else {
            unreachable!()
        };
        assert!((w.start.x - 4.5).abs() < 1e-9, "{}", w.start.x);
    }

    #[test]
    fn a_door_measures_to_the_core_face_of_the_wall_it_meets() {
        let l = level();
        let lid = l.id;
        // host along x; a 300 wall meets it at x = 0 (an L) and one at x = 6
        let host = wall(lid, (0.0, 0.0), (6.0, 0.0), 0.3);
        let left = wall(lid, (0.0, 0.0), (0.0, 4.0), 0.3);
        let right = wall(lid, (6.0, 0.0), (6.0, 4.0), 0.3);
        let (hid, lid_w) = (host.id, left.id);
        let door = Element::new(
            "D01",
            ElementKind::Opening(creabim_core::Opening {
                niche_depth: None,
                head: None,
                garage: None,
                host: hid,
                kind: creabim_core::OpeningKind::Door,
                offset: 1.0,
                sill: 0.0,
                width: 0.9,
                height: 2.1,
                material: None,
                frame: Default::default(),
                flip_hand: false,
                flip_facing: false,
                no_outer_sill: false,
                no_inner_sill: false,
                threshold: false,
                threshold_material: None,
                penetration: None,
                setback: None,
                reveal: None,
                division: None,
                door: None,
                texts: None,
                performance: None,
            }),
        );
        let did = door.id;
        let mut doc = Document::new();
        doc.commit(
            Transaction::new("set up")
                .insert(l)
                .insert(host)
                .insert(left)
                .insert(right)
                .insert(door),
        )
        .unwrap();
        let dims = find(doc.model(), lid, did, DVec2::ZERO, WallRef::CoreFace, None);
        let start = dims
            .iter()
            .find(|d| d.how == How::Along { start_side: true })
            .unwrap();
        // from the inner face of the left wall (x = 0.15) to the jamb at 1.0
        assert!((start.value - 0.85).abs() < 1e-9, "{}", start.value);
        assert_eq!(start.other, Some(lid_w));
    }

    /// George 2026-11-22: a fixture measures to the walls' cores or to
    /// the fixture beside it, and 0 sets it flush.
    #[test]
    fn a_fixture_measures_to_the_wall_core_or_its_neighbour_and_goes_flush_at_zero() {
        let l = level();
        let lid = l.id;
        let w = wall(lid, (0.0, -5.0), (0.0, 5.0), 0.3);
        let wid = w.id;
        let mut doc = Document::new();
        doc.commit(Transaction::new("set up").insert(l).insert(w))
            .unwrap();
        let mut put = |key: &str, at: DVec2| {
            let c = creabim_core::catalogue::starter(key).unwrap();
            let (tx, id) = creabim_core::objects::place(doc.model(), &c, lid, at, 0.0);
            doc.commit(tx).unwrap();
            id
        };
        let wc = put("starter/wc", DVec2::new(1.0, 0.0));
        let basin = put("starter/washbasin", DVec2::new(2.2, 0.0));
        let dims = find(doc.model(), lid, wc, DVec2::ZERO, WallRef::CoreFace, None);
        assert!(dims.iter().any(|d| d.other == Some(basin)), "{dims:?}");
        let to_w = dims.iter().find(|d| d.other == Some(wid)).unwrap();
        assert!(to_w.value > 0.3, "{}", to_w.value);
        let (tx, _) = set(doc.model(), to_w, 0.0).unwrap();
        doc.commit(tx).unwrap();
        let dims = find(doc.model(), lid, wc, DVec2::ZERO, WallRef::CoreFace, None);
        let to_w = dims.iter().find(|d| d.other == Some(wid)).unwrap();
        assert!(to_w.value.abs() < 1e-6, "flush: {}", to_w.value);
        // a negative gap, or a wall 0 long, is refused
        assert!(set(doc.model(), to_w, -0.1).is_err());
    }

    #[test]
    fn a_column_measures_from_its_sides_to_the_wall_cores() {
        let l = level();
        let lid = l.id;
        let w = wall(lid, (0.0, 0.0), (0.0, 5.0), 0.3);
        let wid = w.id;
        let col = Element::new(
            "C01",
            ElementKind::Column(creabim_core::Column::new(
                lid,
                DVec2::new(2.0, 2.0),
                creabim_core::Profile::Rectangle {
                    width: 0.4,
                    depth: 0.4,
                },
            )),
        );
        let cid = col.id;
        let mut doc = Document::new();
        doc.commit(Transaction::new("set up").insert(l).insert(w).insert(col))
            .unwrap();
        let dims = find(doc.model(), lid, cid, DVec2::ZERO, WallRef::CoreFace, None);
        let to_w = dims.iter().find(|d| d.other == Some(wid)).unwrap();
        // from the column's left side (1.8) to the wall's face (0.15)
        assert!((to_w.value - 1.65).abs() < 1e-9, "{}", to_w.value);
        let (tx, _) = set(doc.model(), to_w, 1.0).unwrap();
        doc.commit(tx).unwrap();
        let ElementKind::Column(c) = &doc.model().get(cid).unwrap().kind else {
            unreachable!()
        };
        assert!((c.position.x - 1.35).abs() < 1e-9, "{}", c.position.x);
    }

    #[test]
    fn a_wrapped_column_measures_from_its_core_and_outside_the_house_to_the_walls_run_on() {
        // George 2026-11-22: a column wrapped in insulation, out in front
        // of the house, measures from its load-bearing core (not the
        // boards) and across to the side wall's line run on
        let l = level();
        let lid = l.id;
        // the front wall along x, a side wall up from its left end
        let front = wall(lid, (0.0, 0.0), (8.0, 0.0), 0.3);
        let side = wall(lid, (0.0, 0.0), (0.0, 6.0), 0.3);
        let (fid, sid) = (front.id, side.id);
        let mut c = creabim_core::Column::new(
            lid,
            DVec2::new(3.0, -2.0),
            creabim_core::Profile::Rectangle {
                width: 0.25,
                depth: 0.25,
            },
        );
        let mut doc = Document::new();
        let (w, mats) = creabim_core::wrap::new_wrap(doc.model(), [0.1; 4]);
        c.wrap = Some(w);
        let col = Element::new("C01", ElementKind::Column(c));
        let cid = col.id;
        let mut tx = Transaction::new("set up")
            .insert(l)
            .insert(front)
            .insert(side)
            .insert(col);
        for m in mats {
            tx = tx.insert(m);
        }
        doc.commit(tx).unwrap();
        assert!(doc
            .model()
            .iter()
            .any(|e| matches!(&e.kind, ElementKind::Column(c) if c.piece.is_some())));
        let dims = find(doc.model(), lid, cid, DVec2::ZERO, WallRef::CoreFace, None);
        // up to the front wall's face (-0.15) from the core's top (-1.875)
        let up = dims.iter().find(|d| d.other == Some(fid)).unwrap();
        assert!((up.value - 1.725).abs() < 1e-9, "{}", up.value);
        // left to the side wall's outer face run on (the house's
        // outline), from the core's left side (2.875)
        let left = dims.iter().find(|d| d.other == Some(sid)).unwrap();
        let ElementKind::Wall(sw) = &doc.model().get(sid).unwrap().kind else {
            unreachable!()
        };
        let outer = sw.direction().perp().x * walls::core_span(doc.model(), sw).0;
        assert!(
            (left.value - (2.875 - outer)).abs() < 1e-9,
            "{} {outer}",
            left.value
        );
        assert!(left.reach.is_some());
        // no dimension stops on its own insulation
        assert!(dims.iter().all(|d| d.value > 0.2), "{dims:?}");
    }

    #[test]
    fn a_paved_area_far_out_measures_to_the_house_and_moves_by_typing() {
        // George 2026-12-03: a parking space 14 m in front of the house
        let l = level();
        let lid = l.id;
        let front = wall(lid, (0.0, 0.0), (8.0, 0.0), 0.3);
        let side = wall(lid, (0.0, 0.0), (0.0, 6.0), 0.3);
        let fid = front.id;
        let area = creabim_core::Site::area(
            lid,
            creabim_core::polygon::rectangle(DVec2::new(2.0, -19.0), DVec2::new(4.5, -14.0)),
            0.52,
            Default::default(),
        );
        let ae = Element::new("Parking", ElementKind::Site(area));
        let aid = ae.id;
        let mut doc = Document::new();
        doc.commit(
            Transaction::new("set up")
                .insert(l)
                .insert(front)
                .insert(side)
                .insert(ae),
        )
        .unwrap();
        let dims = find(doc.model(), lid, aid, DVec2::ZERO, WallRef::CoreFace, None);
        let up = dims
            .iter()
            .find(|d| d.other == Some(fid))
            .expect("to the front wall");
        let ElementKind::Wall(fw) = &doc.model().get(fid).unwrap().kind else {
            unreachable!()
        };
        let face = fw.direction().perp().y * walls::core_span(doc.model(), fw).0;
        assert!(
            (up.value - (face + 14.0)).abs() < 1e-9,
            "{} {face}",
            up.value
        );
        let (tx, _) = set(doc.model(), up, 10.0).unwrap();
        doc.commit(tx).unwrap();
        let again = find(doc.model(), lid, aid, DVec2::ZERO, WallRef::CoreFace, None);
        let up = again.iter().find(|d| d.other == Some(fid)).unwrap();
        assert!((up.value - 10.0).abs() < 1e-9, "{}", up.value);
        // its own width and length, typed
        let w = again
            .iter()
            .find(|d| matches!(d.how, How::Extent { n } if n.x > 0.5))
            .unwrap();
        assert!((w.value - 2.5).abs() < 1e-9);
        let (tx, _) = set(doc.model(), w, 3.0).unwrap();
        doc.commit(tx).unwrap();
        let now = find(doc.model(), lid, aid, DVec2::ZERO, WallRef::CoreFace, None);
        let w = now
            .iter()
            .find(|d| matches!(d.how, How::Extent { n } if n.x > 0.5))
            .unwrap();
        assert!((w.value - 3.0).abs() < 1e-9);
        let l = now
            .iter()
            .find(|d| matches!(d.how, How::Extent { n } if n.y > 0.5))
            .unwrap();
        assert!((l.value - 5.0).abs() < 1e-9);
        // while one is drawn: from the pointer to the house
        let d = from_house(doc.model(), lid, DVec2::new(3.0, -5.0), WallRef::CoreFace);
        assert!(d.iter().any(|(a, b)| (b.y - a.y) > 4.0));
    }

    #[test]
    fn plaster_and_insulation_are_left_out_of_the_gap() {
        use creabim_core::{Assembly, Layer, LayerFunction};
        let l = level();
        let lid = l.id;
        // 20 plaster | 300 masonry | 150 insulation | 10 render = 480;
        // exterior on the right of start → end
        let asm = Element::new(
            "Ext",
            ElementKind::Assembly(Assembly {
                usage: Default::default(),
                layers: vec![
                    Layer::new(LayerFunction::Finish, None, 0.01),
                    Layer::new(LayerFunction::Insulation, None, 0.15),
                    Layer::new(LayerFunction::Structure, None, 0.3),
                    Layer::new(LayerFunction::Finish, None, 0.02),
                ],
                description: String::new(),
                fire_resistance: String::new(),
                wrap: Default::default(),
                thermal: None,
                plinth: None,
                r_required: None,
                grid: None,
                drywall: None,
            }),
        );
        let mut a = wall(lid, (0.0, 0.0), (0.0, 5.0), 0.48);
        if let ElementKind::Wall(w) = &mut a.kind {
            w.assembly = Some(asm.id);
        }
        let b = wall(lid, (4.0, 0.0), (4.0, 5.0), 0.2);
        let (ia, ib) = (a.id, b.id);
        let mut doc = Document::new();
        doc.commit(
            Transaction::new("set up")
                .insert(l)
                .insert(asm)
                .insert(a)
                .insert(b),
        )
        .unwrap();
        let core = walls::ref_offsets(
            doc.model(),
            match &doc.model().get(ia).unwrap().kind {
                ElementKind::Wall(w) => w,
                _ => unreachable!(),
            },
            WallRef::CoreFace,
        );
        let dims = find(doc.model(), lid, ia, DVec2::ZERO, WallRef::CoreFace, None);
        let to_b = dims.iter().find(|d| d.other == Some(ib)).unwrap();
        // the wall runs up y, so its exterior (render, insulation) faces
        // B at +x: from the masonry's face (x = 0.08) to B's face (3.9)
        assert!(
            (to_b.value - 3.82).abs() < 1e-9,
            "{} {:?}",
            to_b.value,
            core
        );
        let dims = find(doc.model(), lid, ia, DVec2::ZERO, WallRef::Face, None);
        let to_b2 = dims.iter().find(|d| d.other == Some(ib)).unwrap();
        assert!((to_b.value - to_b2.value - 0.16).abs() < 1e-9);
    }
}
