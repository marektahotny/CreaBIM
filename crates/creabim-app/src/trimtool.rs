//! Trim, extend and split, as Revit's Modify tools do it (George
//! 2026-12-06: "skús preveriť ako to má Revit"): Trim/Extend to Corner
//! (two clicks, each on the part that stays: both run to where their axes
//! meet), Trim/Extend to a reference (the reference, then any number of
//! elements: each runs to it, the part clicked staying) and Split (a
//! click cuts the element there in two). Walls, beams, grid lines and
//! pipes and ducts of every trade; a pipe's new end takes the height its
//! own run gives there, so a falling one keeps its fall; two pipes
//! meeting at a corner at different heights get a vertical piece.

use crate::pipesui::{halves, insert};
use creabim_core::{Element, ElementId, ElementKind, Model, Transaction};
use creabim_geom::PlanItem;
use glam::DVec2;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TrimMode {
    /// Two elements to the corner where their axes meet.
    #[default]
    Corner,
    /// Elements to a reference line, one after the other.
    Reference,
    /// An element cut in two where it is clicked.
    Split,
}

impl TrimMode {
    pub const ALL: [TrimMode; 3] = [TrimMode::Corner, TrimMode::Reference, TrimMode::Split];

    pub fn label(self) -> &'static str {
        match self {
            TrimMode::Corner => "To corner",
            TrimMode::Reference => "To a reference",
            TrimMode::Split => "Split",
        }
    }

    pub fn hint(self) -> &'static str {
        match self {
            TrimMode::Corner => "Trim or extend two walls, beams, pipes, ducts or grid lines to the corner where they meet: click each on the part that stays",
            TrimMode::Reference => "Click the reference line, then each wall, beam, pipe, duct or grid line to trim or extend to it, on the part that stays",
            TrimMode::Split => "Click a wall, beam, pipe, duct or grid line where it is cut in two",
        }
    }

    /// The status line for the next click.
    pub fn first_step(self) -> &'static str {
        match self {
            TrimMode::Corner => {
                "Trim/Extend to corner: click the first element on the part that stays."
            }
            TrimMode::Reference => {
                "Trim/Extend: click the reference line (a wall, beam, pipe, guide or grid line)."
            }
            TrimMode::Split => {
                "Split: click a wall, beam, pipe, duct or grid line where it is cut."
            }
        }
    }
}

/// The tool's picks so far.
#[derive(Clone, Debug, Default)]
pub struct TrimState {
    pub mode: TrimMode,
    /// The first element of a corner and where it was clicked.
    pub first: Option<(ElementId, DVec2)>,
    /// The reference line, in the view it was picked in.
    pub reference: Option<(ElementId, DVec2, DVec2)>,
}

impl TrimState {
    pub fn clear(&mut self) {
        self.first = None;
        self.reference = None;
    }

    pub fn has_input(&self) -> bool {
        self.first.is_some() || self.reference.is_some()
    }
}

/// The axis of an element in plan, if the tool takes it: (start, end).
pub fn axis(e: &Element) -> Option<(DVec2, DVec2)> {
    let (a, b) = match &e.kind {
        ElementKind::Wall(w) => (w.start, w.end),
        ElementKind::Beam(b) => (b.start, b.end),
        ElementKind::Grid(g) => (g.start, g.end),
        ElementKind::Pipe(p) => (p.start.truncate(), p.end.truncate()),
        _ => return None,
    };
    (a.distance(b) > 1e-6).then_some((a, b))
}

fn seg_dist(p: DVec2, a: DVec2, b: DVec2) -> f64 {
    let d = b - a;
    let t = ((p - a).dot(d) / d.length_squared()).clamp(0.0, 1.0);
    (a + d * t).distance(p)
}

/// The element the tool takes under `p`: one drawn in this view (so a
/// heating pipe hidden in a water plan is never taken), whose axis is
/// nearest, within `tol` of its drawing or of its axis.
pub fn element_at(model: &Model, items: &[PlanItem], p: DVec2, tol: f64) -> Option<Element> {
    let shown: std::collections::HashSet<ElementId> = items.iter().map(|i| i.id()).collect();
    // the drawing under the pointer first (a wall's face), then axes
    let edge = crate::annotate::segment_at(items, p, tol).map(|(id, ..)| id);
    if let Some(e) = edge
        .and_then(|id| model.get(id))
        .filter(|e| axis(e).is_some())
    {
        return Some(e.clone());
    }
    let mut best: Option<(f64, &Element)> = None;
    for e in model.iter() {
        if !shown.contains(&e.id) {
            continue;
        }
        let Some((a, b)) = axis(e) else { continue };
        let reach = match &e.kind {
            ElementKind::Pipe(q) => tol.max(q.outer_mm / 2000.0 + tol),
            _ => tol,
        };
        let d = seg_dist(p, a, b);
        if d <= reach && best.is_none_or(|(bd, _)| d < bd) {
            best = Some((d, e));
        }
    }
    best.map(|(_, e)| e.clone())
}

/// Where along `a`–`b` the point `p` lies (0 at `a`, 1 at `b`).
fn along(a: DVec2, b: DVec2, p: DVec2) -> f64 {
    let d = b - a;
    (p - a).dot(d) / d.length_squared()
}

/// Which end (0 start, 1 end) of `a`–`b` goes to `hit`, the part with
/// the click `click` staying: where the meeting point is inside it, the
/// end beyond it on the other side from the click (a trim); else the
/// end nearer the meeting point (an extension).
pub fn end_to_move(a: DVec2, b: DVec2, hit: DVec2, click: DVec2) -> usize {
    let t = along(a, b, hit);
    let len = a.distance(b);
    if t * len > 1e-4 && (1.0 - t) * len > 1e-4 {
        usize::from(along(a, b, click) < t)
    } else {
        usize::from(hit.distance(b) < hit.distance(a))
    }
}

/// `e` with its end `i` at `to` in plan; a pipe's end takes the height
/// its run gives there (a falling one keeps its fall). Its height there.
fn with_end(e: &Element, i: usize, to: DVec2) -> (Element, Option<f64>) {
    let mut n = e.clone();
    let mut z = None;
    match &mut n.kind {
        ElementKind::Wall(w) => *if i == 0 { &mut w.start } else { &mut w.end } = to,
        ElementKind::Beam(b) => *if i == 0 { &mut b.start } else { &mut b.end } = to,
        ElementKind::Grid(g) => *if i == 0 { &mut g.start } else { &mut g.end } = to,
        ElementKind::Pipe(p) => {
            let (a, b) = (p.start.truncate(), p.end.truncate());
            let t = along(a, b, to);
            let h = p.start.z + (p.end.z - p.start.z) * t;
            z = Some(h);
            *if i == 0 { &mut p.start } else { &mut p.end } = to.extend(h);
        }
        _ => {}
    }
    (n, z)
}

fn too_short(e: &Element) -> bool {
    axis(e).is_none_or(|(a, b)| a.distance(b) < 0.01)
}

/// The pipes joined to the end of a pipe that moved go with it.
fn followers(model: &Model, moved: &[Element]) -> Vec<(Element, Element)> {
    let pipes: Vec<Element> = moved
        .iter()
        .filter(|e| matches!(e.kind, ElementKind::Pipe(_)))
        .cloned()
        .collect();
    if pipes.is_empty() {
        return vec![];
    }
    let skip: Vec<ElementId> = moved.iter().map(|e| e.id).collect();
    let mut fake = pipes;
    creabim_core::joins::follow(model, &mut fake)
        .into_iter()
        .filter(|(o, _)| !skip.contains(&o.id))
        .collect()
}

/// Trim/Extend to corner: `a` (clicked at `ca`) and `b` (at `cb`) to
/// where their axes meet, the parts clicked staying. Two pipes at
/// different heights there get a vertical piece between them.
pub fn corner(
    model: &Model,
    a: &Element,
    ca: DVec2,
    b: &Element,
    cb: DVec2,
) -> Result<Transaction, &'static str> {
    if a.id == b.id {
        return Err("Click two different elements.");
    }
    let ((a0, a1), (b0, b1)) = (
        axis(a).ok_or("That can't be trimmed or extended.")?,
        axis(b).ok_or("That can't be trimmed or extended.")?,
    );
    let hit = creabim_geom::annotation::line_intersection(a0, a1, b0, b1)
        .ok_or("They run parallel, so they never meet.")?;
    let (na, za) = with_end(a, end_to_move(a0, a1, hit, ca), hit);
    let (nb, zb) = with_end(b, end_to_move(b0, b1, hit, cb), hit);
    if too_short(&na) || too_short(&nb) {
        return Err("That would leave one of them with no length.");
    }
    let mut tx = Transaction::new("Trim/Extend to corner");
    for (o, n) in followers(model, &[na.clone(), nb.clone()]) {
        tx = tx.replace(o, n);
    }
    tx = tx.replace(a.clone(), na).replace(b.clone(), nb);
    if let (Some(za), Some(zb), ElementKind::Pipe(pb)) = (za, zb, &b.kind) {
        if (za - zb).abs() > 0.005 {
            let mut r = pb.clone();
            r.start = hit.extend(zb);
            r.end = hit.extend(za);
            tx = insert(tx, r).0;
        }
    }
    Ok(tx)
}

/// Trim/Extend `e` (clicked at `click`) to the line `r0`–`r1`.
pub fn to_reference(
    model: &Model,
    e: &Element,
    click: DVec2,
    r0: DVec2,
    r1: DVec2,
) -> Result<Transaction, &'static str> {
    let (a, b) = axis(e).ok_or("That can't be trimmed or extended.")?;
    let hit = creabim_geom::annotation::line_intersection(a, b, r0, r1)
        .ok_or("It runs parallel to the reference, so it never meets it.")?;
    let (n, _) = with_end(e, end_to_move(a, b, hit, click), hit);
    if too_short(&n) {
        return Err("That would leave it with no length.");
    }
    if n == *e {
        return Err("It meets the reference already.");
    }
    let mut tx = Transaction::new("Trim/Extend to reference");
    for (o, f) in followers(model, std::slice::from_ref(&n)) {
        tx = tx.replace(o, f);
    }
    Ok(tx.replace(e.clone(), n))
}

/// Split `e` in two at the point of its axis nearest `p`.
pub fn split(model: &Model, e: &Element, p: DVec2) -> Result<Transaction, String> {
    let (a, b) = axis(e).ok_or("That can't be split here.")?;
    let t = along(a, b, p);
    let len = a.distance(b);
    if t * len < 0.01 || (1.0 - t) * len < 0.01 {
        return Err("Click a little away from its ends.".into());
    }
    let at = a + (b - a) * t;
    match &e.kind {
        ElementKind::Pipe(q) => {
            let at3 = q.start + (q.end - q.start) * t;
            let (first, second, valves) = halves(model, e, t, at3);
            let mut tx = Transaction::new("Split")
                .replace(e.clone(), first)
                .insert(second);
            for (o, n) in valves {
                tx = tx.replace(o, n);
            }
            Ok(tx)
        }
        ElementKind::Wall(_) => {
            // the wall's own split (its doors and windows go with their
            // part), along a line square to it
            let n = (b - a).perp().normalize();
            let line = creabim_core::split::Line {
                a: at - n,
                b: at + n,
            };
            creabim_core::split::split(model, &[e.id], line).map(|s| s.tx)
        }
        _ => {
            let (mut first, _) = with_end(e, 1, at);
            let (mut second, _) = with_end(e, 0, at);
            second.id = ElementId::new();
            if matches!(e.kind, ElementKind::Grid(_)) {
                // a grid line's second part takes its label with a prime
                if let ElementKind::Grid(g) = &mut second.kind {
                    g.label = format!("{}'", g.label);
                }
            }
            first.name = e.name.clone();
            Ok(Transaction::new("Split")
                .replace(e.clone(), first)
                .insert(second))
        }
    }
}

/// A sewer manhole's (R.Š., Wavin Tegra) two drain connections, in the
/// model (m), when `e` is one.
pub fn manhole_ends(model: &Model, e: &Element) -> Option<[glam::DVec3; 2]> {
    let key = creabim_core::objects::type_of(model, e)?
        .catalogue
        .as_deref()?;
    if creabim_core::catalogue::site::abbreviation(key) != Some("R.Š.") {
        return None;
    }
    let ElementKind::Object(o) = &e.kind else {
        return None;
    };
    let floor = glam::DVec3::Z * model.level(o.level).map_or(0.0, |l| l.elevation);
    let at: Vec<glam::DVec3> = creabim_core::fixture::connectors(model, e)
        .into_iter()
        .filter(|c| c.kind == creabim_core::fixture::ConnKind::K)
        .map(|c| c.at + floor)
        .collect();
    match at.as_slice() {
        [a, b, ..] => Some([*a, *b]),
        _ => None,
    }
}

/// How near a manhole's connection a pipe's axis passes in plan to be
/// the one through it, m (as the drain's network joins them).
const THROUGH: f64 = 0.1;

/// The drain pipe that runs on through manhole `shaft` (its axis by both
/// its connections in plan, neither at its ends), and where along it
/// each connection lies, in order.
fn pipe_through(model: &Model, shaft: &Element) -> Option<(Element, f64, f64)> {
    let ends = manhole_ends(model, shaft)?;
    let mut best: Option<(f64, Element, f64, f64)> = None;
    for e in model.iter() {
        let ElementKind::Pipe(q) = &e.kind else {
            continue;
        };
        if q.kind() != creabim_core::mep::SystemKind::Sanitary {
            continue;
        }
        let (a, b) = (q.start.truncate(), q.end.truncate());
        let len = a.distance(b);
        if len < 1e-6 {
            continue;
        }
        let d = seg_dist(ends[0].truncate(), a, b) + seg_dist(ends[1].truncate(), a, b);
        let (t0, t1) = (
            along(a, b, ends[0].truncate()),
            along(a, b, ends[1].truncate()),
        );
        let inside = |t: f64| t * len > 0.01 && (1.0 - t) * len > 0.01;
        if d > 2.0 * THROUGH || !inside(t0) || !inside(t1) {
            continue;
        }
        if best.as_ref().is_none_or(|x| d < x.0) {
            best = Some((d, e.clone(), t0.min(t1), t0.max(t1)));
        }
    }
    best.map(|(_, e, a, b)| (e, a, b))
}

/// The drain pipe running on through sewer manhole `shaft` cut there
/// (George 2026-12-12 "ako rozdeliť potrubie cez šachtu"): its part up
/// to the connection it comes in by and its part on from the one it
/// leaves by, keeping its line and fall; the piece inside the chamber
/// goes, and so do valves on it.
pub fn through_shaft(model: &Model, shaft: &Element) -> Result<Transaction, String> {
    if manhole_ends(model, shaft).is_none() {
        return Err("That is no sewer manhole.".into());
    }
    let (e, ta, tb) = pipe_through(model, shaft)
        .ok_or("No drain pipe runs on through the manhole: draw it across the manhole first (one already joined to its connections stays as it is).")?;
    let ElementKind::Pipe(q) = &e.kind else {
        return Err("That can't be split here.".into());
    };
    let at = |t: f64| q.start + (q.end - q.start) * t;
    let (first, mut second, valves) = halves(model, &e, ta, at(ta));
    if let ElementKind::Pipe(x) = &mut second.kind {
        x.start = at(tb);
    }
    let second_id = second.id;
    let mut tx = Transaction::new("Pipe through manhole")
        .replace(e.clone(), first)
        .insert(second);
    // the second half began at ta: its valves past the chamber stay on it
    let s = (tb - ta) / (1.0 - ta);
    for (o, mut n) in valves {
        let ElementKind::Valve(v) = &mut n.kind else {
            continue;
        };
        if v.pipe != second_id {
            tx = tx.replace(o, n);
        } else if v.t >= s {
            v.t = (v.t - s) / (1.0 - s);
            tx = tx.replace(o, n);
        } else {
            tx = tx.remove_cascade(model, o.id);
        }
    }
    Ok(tx)
}

/// The sewer manhole a click at `p` on drain pipe `e` falls in: one the
/// pipe runs through, `p` between its two connections.
fn manhole_at(model: &Model, e: &Element, p: DVec2) -> Option<Element> {
    model.iter().find_map(|m| {
        let ends = manhole_ends(model, m)?;
        let (x, _, _) = pipe_through(model, m)?;
        if x.id != e.id {
            return None;
        }
        let (a, b) = (ends[0].truncate(), ends[1].truncate());
        let t = along(a, b, p);
        (seg_dist(p, a, b) <= a.distance(b).max(0.5) && (-0.25..=1.25).contains(&t))
            .then(|| m.clone())
    })
}

/// The pipes joined end to end with pipe `id` (the run, its branches
/// and risers, across storeys), of its own system: Revit's Tab on a
/// pipe run (George 2026-12-06).
pub fn connected_run(model: &Model, id: ElementId) -> Vec<ElementId> {
    let world = |p: &creabim_core::mep::Pipe| {
        let up = model.level(p.level).map_or(0.0, |l| l.elevation);
        [p.start + glam::DVec3::Z * up, p.end + glam::DVec3::Z * up]
    };
    let Some(ElementKind::Pipe(first)) = model.get(id).map(|e| &e.kind) else {
        return vec![];
    };
    let pipes: Vec<(ElementId, [glam::DVec3; 2])> = model
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::Pipe(p) if p.system == first.system => Some((e.id, world(p))),
            _ => None,
        })
        .collect();
    let mut seen = vec![id];
    let mut i = 0;
    while i < seen.len() {
        let Some(ends) = pipes.iter().find(|p| p.0 == seen[i]).map(|p| p.1) else {
            i += 1;
            continue;
        };
        for (other, o) in &pipes {
            if seen.contains(other) {
                continue;
            }
            // end to end, or an end on the other's middle (a tee not
            // split there)
            let on = |p: glam::DVec3, s: [glam::DVec3; 2]| {
                let d = s[1] - s[0];
                let t = ((p - s[0]).dot(d) / d.length_squared().max(1e-12)).clamp(0.0, 1.0);
                (s[0] + d * t).distance(p) < 0.003
            };
            let meets = ends.iter().any(|a| on(*a, *o)) || o.iter().any(|b| on(*b, ends));
            if meets {
                seen.push(*other);
            }
        }
        i += 1;
    }
    seen
}

/// What a click does: the transaction to commit, if any, and the status.
pub fn click(
    model: &Model,
    state: &mut TrimState,
    items: &[PlanItem],
    p: DVec2,
    tol: f64,
) -> (Option<Transaction>, String) {
    let tr = |s: &str| crate::i18n::tr(s).to_string();
    let under = element_at(model, items, p, tol);
    match state.mode {
        TrimMode::Split => match under {
            // a drain pipe clicked in a sewer manhole it runs through:
            // cut by the manhole's two connections
            Some(e) if manhole_at(model, &e, p).is_some() => {
                let m = manhole_at(model, &e, p).expect("just found");
                match through_shaft(model, &m) {
                    Ok(tx) => (
                        Some(tx),
                        tr("The pipe now runs into the manhole and on out of it."),
                    ),
                    Err(m) => (None, tr(&m)),
                }
            }
            Some(e) => match split(model, &e, p) {
                Ok(tx) => (
                    Some(tx),
                    tr("Split. Click more elements to split them; Esc ends."),
                ),
                Err(m) => (None, tr(&m)),
            },
            None => (None, tr(TrimMode::Split.first_step())),
        },
        TrimMode::Corner => {
            let Some(e) = under else {
                return (None, tr("Click a wall, beam, pipe, duct or grid line."));
            };
            let Some((first, at)) = state.first.take() else {
                state.first = Some((e.id, p));
                return (
                    None,
                    tr("Now click the second element on the part that stays. Esc cancels."),
                );
            };
            let Some(a) = model.get(first) else {
                return (None, tr(TrimMode::Corner.first_step()));
            };
            match corner(model, a, at, &e, p) {
                Ok(tx) => (
                    Some(tx),
                    tr("Trimmed/extended to the corner. Click the next first element."),
                ),
                Err(m) => (None, tr(m)),
            }
        }
        TrimMode::Reference => {
            let Some((rid, r0, r1)) = state.reference else {
                // the reference: an element's axis, else the line drawn there
                let line = under
                    .as_ref()
                    .and_then(|e| axis(e).map(|(a, b)| (e.id, a, b)))
                    .or_else(|| crate::annotate::segment_at(items, p, tol));
                return match line {
                    Some(l) => {
                        state.reference = Some(l);
                        (
                            None,
                            tr("Now click each element to trim or extend to it, on the part that stays. Esc lets the reference go."),
                        )
                    }
                    None => (None, tr(TrimMode::Reference.first_step())),
                };
            };
            match under.filter(|e| e.id != rid) {
                Some(e) => match to_reference(model, &e, p, r0, r1) {
                    Ok(tx) => (
                        Some(tx),
                        tr("Trimmed/extended to the reference. Click more; Esc lets it go."),
                    ),
                    Err(m) => (None, tr(m)),
                },
                None => (None, tr("Click a wall, beam, pipe, duct or grid line.")),
            }
        }
    }
}

/// The picks so far drawn in the pane: the reference line, the first
/// element of a corner.
pub fn draw(
    painter: &eframe::egui::Painter,
    xf: &crate::planview::Xf,
    model: &Model,
    state: &TrimState,
) {
    use eframe::egui::{Color32, Stroke};
    let accent = crate::theme::interaction();
    let line = |a: DVec2, b: DVec2, c: Color32| {
        painter.line_segment([xf.to_screen(a), xf.to_screen(b)], Stroke::new(2.5, c));
    };
    if let Some((_, a, b)) = state.reference {
        line(a, b, accent);
    }
    if let Some((id, _)) = state.first {
        if let Some((a, b)) = model.get(id).and_then(axis) {
            line(a, b, accent);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pipesui::PipeDraft;
    use creabim_core::Document;
    use glam::DVec3;

    fn pipe(doc: &mut Document, level: ElementId, a: DVec3, b: DVec3) -> Element {
        let mut p = PipeDraft::default().pipe(level, a.truncate(), b.truncate());
        p.start = a;
        p.end = b;
        let e = Element::new("p", ElementKind::Pipe(p));
        doc.commit(Transaction::new("p").insert(e.clone())).unwrap();
        e
    }

    fn setup() -> (Document, ElementId) {
        let doc = Document::from_model(creabim_core::sample::sample_house());
        let level = doc.model().levels().next().unwrap().0.id;
        (doc, level)
    }

    fn get(doc: &Document, id: ElementId) -> creabim_core::mep::Pipe {
        match &doc.model().get(id).unwrap().kind {
            ElementKind::Pipe(p) => p.clone(),
            _ => panic!(),
        }
    }

    #[test]
    fn the_end_beyond_the_meeting_point_goes_the_clicked_part_stays() {
        let (a, b) = (DVec2::ZERO, DVec2::new(4.0, 0.0));
        // meeting at x 3: clicked at x 1 → the end at x 4 is trimmed
        assert_eq!(
            end_to_move(a, b, DVec2::new(3.0, 0.0), DVec2::new(1.0, 0.0)),
            1
        );
        // clicked at x 3.5 → the start is trimmed to x 3
        assert_eq!(
            end_to_move(a, b, DVec2::new(3.0, 0.0), DVec2::new(3.5, 0.0)),
            0
        );
        // meeting beyond the end: the nearer end extends
        assert_eq!(
            end_to_move(a, b, DVec2::new(6.0, 0.0), DVec2::new(1.0, 0.0)),
            1
        );
        assert_eq!(
            end_to_move(a, b, DVec2::new(-1.0, 0.0), DVec2::new(3.0, 0.0)),
            0
        );
    }

    #[test]
    fn a_falling_pipe_trimmed_to_a_corner_keeps_its_fall_and_gets_a_riser() {
        let (mut doc, level) = setup();
        // a drain falling 2 % along x, and one crossing it higher up
        let a = pipe(
            &mut doc,
            level,
            DVec3::new(0.0, 0.0, 0.5),
            DVec3::new(4.0, 0.0, 0.42),
        );
        let b = pipe(
            &mut doc,
            level,
            DVec3::new(3.0, -1.0, 0.8),
            DVec3::new(3.0, 2.0, 0.8),
        );
        let tx = corner(
            doc.model(),
            &a,
            DVec2::new(1.0, 0.0),
            &b,
            DVec2::new(3.0, 1.5),
        )
        .unwrap();
        doc.commit(tx).unwrap();
        let pa = get(&doc, a.id);
        assert!(
            pa.end.distance(DVec3::new(3.0, 0.0, 0.44)) < 1e-9,
            "{:?}",
            pa.end
        );
        let pb = get(&doc, b.id);
        assert!(
            pb.start.distance(DVec3::new(3.0, 0.0, 0.8)) < 1e-9,
            "{:?}",
            pb.start
        );
        let risers = doc
            .model()
            .iter()
            .filter_map(|e| match &e.kind {
                ElementKind::Pipe(p)
                    if p.start.truncate().distance(DVec2::new(3.0, 0.0)) < 1e-9
                        && p.end.truncate().distance(DVec2::new(3.0, 0.0)) < 1e-9 =>
                {
                    Some(p.clone())
                }
                _ => None,
            })
            .count();
        assert_eq!(risers, 1);
    }

    #[test]
    fn a_drain_drawn_across_a_manhole_is_cut_by_its_connections() {
        // George 2026-12-12: "ako rozdeliť potrubie cez šachtu"
        for by_click in [false, true] {
            let (mut doc, level) = setup();
            let o = creabim_core::catalogue::starter("starter/site-tegra-600").unwrap();
            let (tx, shaft) =
                creabim_core::objects::place(doc.model(), &o, level, DVec2::new(5.0, 5.0), 0.0);
            doc.commit(tx).unwrap();
            let e = doc.model().get(shaft).unwrap().clone();
            let [c0, c1] = manhole_ends(doc.model(), &e).expect("a manhole");
            let (a, b) = (c0.truncate(), c1.truncate());
            let d = (b - a).normalize();
            let (from, to) = (a - d * 3.0, b + d * 3.0);
            let len = from.distance(to);
            let mut p = PipeDraft::for_system(creabim_core::mep::system("K").unwrap())
                .pipe(level, from, to);
            p.start = from.extend(-0.6);
            p.end = to.extend(-0.6 - 0.02 * len);
            let pe = Element::new("p", ElementKind::Pipe(p));
            doc.commit(Transaction::new("p").insert(pe.clone()))
                .unwrap();
            let n = doc.model().iter().count();
            let tx = if by_click {
                state_split(doc.model(), (a + b) / 2.0)
            } else {
                through_shaft(doc.model(), &e).unwrap()
            };
            doc.commit(tx).unwrap();
            assert_eq!(doc.model().iter().count(), n + 1);
            let first = get(&doc, pe.id);
            assert!(first.end.truncate().distance(a) < 1e-9, "{first:?}");
            let second = doc
                .model()
                .iter()
                .find_map(|x| match &x.kind {
                    ElementKind::Pipe(q) if x.id != pe.id && q.system == "K" => Some(q.clone()),
                    _ => None,
                })
                .unwrap();
            assert!(second.start.truncate().distance(b) < 1e-9, "{second:?}");
            assert!(second.end.truncate().distance(to) < 1e-9);
            // the fall kept: 2 % on both parts, on one line
            let fall = |q: &creabim_core::mep::Pipe| {
                (q.start.z - q.end.z) / q.start.truncate().distance(q.end.truncate())
            };
            assert!((fall(&first) - 0.02).abs() < 1e-9 && (fall(&second) - 0.02).abs() < 1e-9);
            assert!((first.end.z - (-0.6 - 0.06)).abs() < 1e-9, "{first:?}");
            // once through, nothing more to cut
            let e = doc.model().get(shaft).unwrap().clone();
            assert!(through_shaft(doc.model(), &e).is_err());
        }
    }

    /// What a Split click at `p` on the pipe there does.
    fn state_split(model: &Model, p: DVec2) -> Transaction {
        let e = model
            .iter()
            .filter(|e| matches!(e.kind, ElementKind::Pipe(_)))
            .find(|e| axis(e).is_some_and(|(a, b)| seg_dist(p, a, b) < 0.05))
            .unwrap()
            .clone();
        let m = manhole_at(model, &e, p).expect("in the manhole");
        through_shaft(model, &m).unwrap()
    }

    #[test]
    fn extending_to_a_reference_and_splitting_a_pipe() {
        let (mut doc, level) = setup();
        let a = pipe(
            &mut doc,
            level,
            DVec3::new(0.0, 5.0, 0.3),
            DVec3::new(2.0, 5.0, 0.28),
        );
        let tx = to_reference(
            doc.model(),
            &a,
            DVec2::new(0.5, 5.0),
            DVec2::new(3.0, 0.0),
            DVec2::new(3.0, 9.0),
        )
        .unwrap();
        doc.commit(tx).unwrap();
        let p = get(&doc, a.id);
        assert!(
            p.end.distance(DVec3::new(3.0, 5.0, 0.27)) < 1e-9,
            "{:?}",
            p.end
        );
        let e = doc.model().get(a.id).unwrap().clone();
        let n = doc.model().iter().count();
        let tx = split(doc.model(), &e, DVec2::new(1.5, 5.02)).unwrap();
        doc.commit(tx).unwrap();
        assert_eq!(doc.model().iter().count(), n + 1);
        let p = get(&doc, a.id);
        assert!(
            p.end.distance(DVec3::new(1.5, 5.0, 0.285)) < 1e-9,
            "{:?}",
            p.end
        );
    }

    #[test]
    fn the_connected_run_is_its_systems_pipes_end_to_end() {
        let (mut doc, level) = setup();
        let a = pipe(
            &mut doc,
            level,
            DVec3::new(0.0, 7.0, 0.3),
            DVec3::new(2.0, 7.0, 0.3),
        );
        let b = pipe(
            &mut doc,
            level,
            DVec3::new(2.0, 7.0, 0.3),
            DVec3::new(2.0, 7.0, 1.2),
        );
        let c = pipe(
            &mut doc,
            level,
            DVec3::new(2.0, 7.0, 1.2),
            DVec3::new(2.0, 9.0, 1.2),
        );
        // a branch teed into a's middle
        let e = pipe(
            &mut doc,
            level,
            DVec3::new(1.0, 7.0, 0.3),
            DVec3::new(1.0, 6.0, 0.3),
        );
        // apart, and level with a but not touching it
        let d = pipe(
            &mut doc,
            level,
            DVec3::new(0.0, 7.5, 0.3),
            DVec3::new(2.0, 7.5, 0.3),
        );
        let run = connected_run(doc.model(), a.id);
        assert_eq!(run.len(), 4);
        assert!(run.contains(&e.id));
        assert!(run.contains(&b.id) && run.contains(&c.id) && !run.contains(&d.id));
    }

    #[test]
    fn new_pipes_slope_off_down_or_up_as_set() {
        use crate::pipesui::SlopeDir;
        let mut d = PipeDraft::for_system(creabim_core::mep::system("SV").unwrap());
        assert_eq!(d.slope_dir, SlopeDir::Off);
        d.slope_pct = 0.5;
        let flat = d.pipe(ElementId::new(), DVec2::ZERO, DVec2::new(4.0, 0.0));
        assert_eq!(flat.start.z, flat.end.z);
        d.slope_dir = SlopeDir::Up;
        let up = d.pipe(ElementId::new(), DVec2::ZERO, DVec2::new(4.0, 0.0));
        assert!((up.end.z - up.start.z - 0.02).abs() < 1e-9);
        d.slope_dir = SlopeDir::Down;
        let down = d.pipe(ElementId::new(), DVec2::ZERO, DVec2::new(4.0, 0.0));
        assert!((down.start.z - down.end.z - 0.02).abs() < 1e-9);
    }
}
