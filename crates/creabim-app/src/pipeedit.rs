//! Changing pipes already drawn with the Pipe tool: an offset (odskok)
//! of part of a pipe to another height, with a vertical piece where it
//! starts, and two pipes joined where their lines meet (a corner, or a
//! tee into the other's middle) with a vertical piece where their
//! heights differ there (George 2026-11-30). Sloped pipes keep their
//! slope: heights along a pipe are taken from its own run.

use crate::pipesui::{halves, insert, PipeDraft};
use creabim_core::mep::Pipe;
use creabim_core::{Document, Element, ElementId, ElementKind, Model, ModelError, Transaction};
use glam::{DVec2, DVec3};

/// What a click with the Pipe tool does.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PipeMode {
    /// Draws new pipes.
    #[default]
    Draw,
    /// Takes part of a pipe up or down to the Height in the bar.
    Offset,
    /// Joins two pipes where their lines meet.
    Join,
    /// Places a riser where clicked, its bottom and top asked in a
    /// dialog, from the storey's floor or from ±0,000 (George 2026-12-09).
    Riser,
}

impl PipeMode {
    pub const ALL: [PipeMode; 4] = [
        PipeMode::Draw,
        PipeMode::Riser,
        PipeMode::Offset,
        PipeMode::Join,
    ];

    pub fn code(self) -> &'static str {
        match self {
            PipeMode::Draw => "draw",
            PipeMode::Offset => "offset",
            PipeMode::Join => "join",
            PipeMode::Riser => "riser",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            PipeMode::Draw => "Draw pipes",
            PipeMode::Offset => "Offset part of a pipe",
            PipeMode::Join => "Join two pipes",
            PipeMode::Riser => "Place a riser",
        }
    }

    /// The status line for its first click.
    pub fn first_hint(self) -> &'static str {
        match self {
            PipeMode::Draw => "",
            PipeMode::Offset => {
                "Offset: set the Height in the bar, then click the pipe where the offset is."
            }
            PipeMode::Join => {
                "Join: click the first pipe (a main one gets a tee where the other meets it)."
            }
            PipeMode::Riser => {
                "Riser: click where it stands; its bottom and top are asked, from the storey's floor or from ±0,000."
            }
        }
    }
}

/// How near a click must be to a pipe's axis in plan, m.
const REACH: f64 = 0.15;

/// The pipe of `level` under `p` in plan (not a vertical one), of the
/// trade of the system in the bar: it, where on its axis the click is
/// and how far along it that is (0 at its start, 1 at its end).
pub fn pipe_under(
    model: &Model,
    level: ElementId,
    p: DVec2,
    draft: &PipeDraft,
) -> Option<(Element, DVec3, f64)> {
    use creabim_core::viewmodes::Trade;
    let trade = Trade::of_system(draft.kind());
    let mut best: Option<(f64, Element, DVec3, f64)> = None;
    for e in model.iter() {
        let ElementKind::Pipe(q) = &e.kind else {
            continue;
        };
        // the underfloor heating's pipes follow its design, not edits
        if q.level != level || creabim_core::mep::is_ufh(e) {
            continue;
        }
        let same_trade =
            creabim_core::mep::system(&q.system).is_some_and(|s| Trade::of_system(s.kind) == trade);
        if !same_trade {
            continue;
        }
        let (a, b) = (q.start.truncate(), q.end.truncate());
        let run = b - a;
        if run.length_squared() < 1e-9 {
            continue;
        }
        let s = ((p - a).dot(run) / run.length_squared()).clamp(0.0, 1.0);
        let d = (a + run * s).distance(p);
        let reach = REACH.max(q.outer_mm / 2000.0 + 0.05);
        if d > reach {
            continue;
        }
        // a pipe of the system in the bar before another one of the
        // trade by it (George 2026-12-04: sewer beside water)
        let d = if q.system == draft.system { d } else { d + 1.0 };
        if best.as_ref().is_some_and(|b| b.0 <= d) {
            continue;
        }
        best = Some((d, e.clone(), q.start + (q.end - q.start) * s, s));
    }
    best.map(|(_, e, at, s)| (e, at, s))
}

fn pipe(e: &Element) -> Option<&Pipe> {
    match &e.kind {
        ElementKind::Pipe(p) => Some(p),
        _ => None,
    }
}

/// The pipe `e` with its end `i` (0 start, 1 end) moved to `to`.
fn with_end(e: &Element, i: usize, to: DVec3) -> Element {
    let mut n = e.clone();
    if let ElementKind::Pipe(p) = &mut n.kind {
        if i == 0 {
            p.start = to;
        } else {
            p.end = to;
        }
    }
    n
}

/// A vertical pipe like `like` at `at` in plan from `z0` to `z1`.
fn riser(like: &Pipe, at: DVec2, z0: f64, z1: f64) -> Pipe {
    let mut r = like.clone();
    r.start = at.extend(z0);
    r.end = at.extend(z1);
    r
}

/// The pipes joined to the ends of pipes that moved, carried along
/// (each `moved` given as it should be, but only the ends listed in
/// `ends` count as moved: (element, which end)).
fn carried(model: &Model, moved: &[(Element, usize, DVec3)]) -> Vec<(Element, Element)> {
    let mut fake: Vec<Element> = moved
        .iter()
        .filter_map(|(e, i, to)| model.get(e.id).map(|o| with_end(o, *i, *to)))
        .collect();
    let skip: Vec<ElementId> = moved.iter().map(|m| m.0.id).collect();
    creabim_core::joins::follow(model, &mut fake)
        .into_iter()
        .filter(|(o, _)| !skip.contains(&o.id))
        .collect()
}

/// A click with the Pipe tool in Offset or Join mode.
pub fn click(
    doc: &mut Document,
    level: ElementId,
    p: DVec2,
    draft: &mut PipeDraft,
    status: &mut Option<String>,
    selection: &mut crate::selection::Selection,
) -> Result<(), ModelError> {
    let model = doc.model();
    let tr = crate::i18n::tr;
    // an offset's second click only says which side moves
    if let (PipeMode::Offset, Some((id, at))) = (draft.mode, draft.edit_first) {
        if let Some(e) = model.get(id).cloned() {
            draft.edit_first = None;
            match offset(model, level, &e, at, p, draft.height) {
                Ok((tx, msg)) => {
                    doc.commit(tx)?;
                    *status = Some(tr(msg));
                }
                Err(m) => *status = Some(tr(m)),
            }
            return Ok(());
        }
    }
    let Some((e, at, s)) = pipe_under(model, level, p, draft) else {
        *status = Some(tr(
            "Click on a pipe of this trade (vertical pipes: use the pipe joined to them).",
        ));
        return Ok(());
    };
    let Some((first, first_at)) = draft
        .edit_first
        .filter(|f| model.get(f.0).is_some() && f.0 != e.id)
    else {
        if draft.mode == PipeMode::Offset {
            let q = pipe(&e).expect("a pipe");
            let len = q.start.truncate().distance(q.end.truncate());
            if s * len < 0.02 || (1.0 - s) * len < 0.02 {
                *status = Some(tr(
                    "Click a little away from the pipe's end: the offset goes into the pipe there.",
                ));
                return Ok(());
            }
        }
        draft.edit_first = Some((e.id, at));
        selection.only(e.id);
        *status = Some(
            match draft.mode {
                PipeMode::Offset => tr(
                    "Now click the part of this pipe, on either side of the point, that goes to the Height in the bar. Esc cancels.",
                ),
                _ => tr("Now click the second pipe, on the part of it that stays. Esc cancels."),
            },
        );
        return Ok(());
    };
    draft.edit_first = None;
    let _ = first_at;
    let result = join(model, first, &e, p);
    match result {
        Ok((tx, msg)) => {
            doc.commit(tx)?;
            *status = Some(tr(msg));
        }
        Err(m) => *status = Some(tr(m)),
    }
    Ok(())
}

/// The offset of pipe `e` at `at`: the part of it on the side of `side`
/// moves up or down so that it is at `height` there, keeping its slope,
/// with a vertical pipe at `at` between the two parts. Pipes joined to
/// the far end of the part that moves go with it.
pub fn offset(
    model: &Model,
    _level: ElementId,
    e: &Element,
    at: DVec3,
    side: DVec2,
    height: f64,
) -> Result<(Transaction, &'static str), &'static str> {
    let q = pipe(e).ok_or("Click on a pipe.")?;
    let run = q.end - q.start;
    let s = (at - q.start).dot(run) / run.length_squared();
    let delta = height - at.z;
    if delta.abs() < 0.001 {
        return Err("The pipe is at the Height in the bar there already: set the height the part should go to first.");
    }
    let (lower, upper, valves) = halves(model, e, s, at);
    // which part: the side of the point the click is on
    let toward_end = (side - at.truncate()).dot(run.truncate()) > 0.0;
    let up = DVec3::Z * delta;
    let (mut keep, mut moved) = if toward_end {
        (lower, upper)
    } else {
        (upper, lower)
    };
    if let ElementKind::Pipe(m) = &mut moved.kind {
        m.start += up;
        m.end += up;
    }
    // the far end of the moved part carries what is joined there
    let far = if toward_end {
        (e.clone(), 1, q.end + up)
    } else {
        (e.clone(), 0, q.start + up)
    };
    let carry = carried(model, &[far]);
    let mut tx = Transaction::new("Pipe offset");
    // the original element stays the part at its start
    if toward_end {
        tx = tx.replace(e.clone(), keep).insert(moved);
    } else {
        std::mem::swap(&mut keep, &mut moved);
        // keep is now the moved lower part: the original id goes with it
        tx = tx.replace(e.clone(), keep).insert(moved);
    }
    for (o, n) in valves {
        tx = tx.replace(o, n);
    }
    let (tx, _) = insert(tx, riser(q, at.truncate(), at.z, at.z + delta));
    let mut tx = tx;
    for (o, n) in carry {
        tx = tx.replace(o, n);
    }
    Ok((
        tx,
        "Offset done: part of the pipe moved to the height set, with a vertical piece.",
    ))
}

/// Joins pipe `b` (clicked at `click`, on the part that stays) to pipe
/// `a` where their lines meet: `a` gets a tee there when they meet in
/// its middle, else its nearer end goes there; `b`'s end on the other
/// side of the meeting point from the click goes there. Each keeps its
/// own slope; where their heights differ there a vertical pipe joins
/// them. Parallel pipes get a pipe between their nearest ends.
pub fn join(
    model: &Model,
    a_id: ElementId,
    b: &Element,
    click: DVec2,
) -> Result<(Transaction, &'static str), &'static str> {
    let a = model.get(a_id).ok_or("The first pipe is gone.")?;
    let (pa, pb) = (
        pipe(a).ok_or("Click on a pipe.")?,
        pipe(b).ok_or("Click on a pipe.")?,
    );
    if pa.level != pb.level {
        return Err("Both pipes must be in the same storey.");
    }
    // one system's pipes only, or the circulation onto the hot water: a
    // sewer pipe never meets a water pipe (George 2026-12-04)
    if !crate::pipesui::may_join(&pa.system, &pb.system) {
        return Err("The pipes are of different systems: only pipes of one system join (the circulation onto the hot water).");
    }
    let (a0, a1) = (pa.start.truncate(), pa.end.truncate());
    let (b0, b1) = (pb.start.truncate(), pb.end.truncate());
    let Some(hit) = creabim_geom::annotation::line_intersection(a0, a1, b0, b1) else {
        // side by side: a pipe between the nearest ends
        let ends = [
            (pa.start, pb.start),
            (pa.start, pb.end),
            (pa.end, pb.start),
            (pa.end, pb.end),
        ];
        let (x, y) = ends
            .into_iter()
            .min_by(|u, v| u.0.distance(u.1).total_cmp(&v.0.distance(v.1)))
            .expect("four pairs");
        if x.distance(y) < 0.005 {
            return Err("They are joined already.");
        }
        let mut c = pb.clone();
        c.start = y;
        c.end = x;
        let (tx, _) = insert(Transaction::new("Join pipes"), c);
        return Ok((
            tx,
            "Joined: the pipes run side by side, so a pipe now joins their nearest ends.",
        ));
    };
    let along = |p: &Pipe, h: DVec2| {
        let run = p.end.truncate() - p.start.truncate();
        (h - p.start.truncate()).dot(run) / run.length_squared()
    };
    let z_at = |p: &Pipe, t: f64| p.start.z + (p.end.z - p.start.z) * t;
    let inside = |p: &Pipe, t: f64| {
        let len = p.start.truncate().distance(p.end.truncate());
        t * len > 0.01 && (1.0 - t) * len > 0.01
    };
    let (ta, tb) = (along(pa, hit), along(pb, hit));
    let (za, zb) = (z_at(pa, ta), z_at(pb, tb));
    let mut tx = Transaction::new("Join pipes");
    let mut moved = vec![];
    if inside(pa, ta) {
        let (x, y, valves) = halves(model, a, ta, hit.extend(za));
        tx = tx.replace(a.clone(), x).insert(y);
        for (o, n) in valves {
            tx = tx.replace(o, n);
        }
    } else {
        let i = usize::from(hit.distance(a1) < hit.distance(a0));
        let n = with_end(a, i, hit.extend(za));
        moved.push((a.clone(), i, hit.extend(za)));
        tx = tx.replace(a.clone(), n);
    }
    let i = if inside(pb, tb) {
        // the end on the far side from the click
        usize::from(along(pb, click) < tb)
    } else {
        usize::from(hit.distance(b1) < hit.distance(b0))
    };
    let nb = with_end(b, i, hit.extend(zb));
    if pipe(&nb).is_some_and(|p| p.start.truncate().distance(p.end.truncate()) < 0.01) {
        return Err("That would leave the second pipe with no length.");
    }
    moved.push((b.clone(), i, hit.extend(zb)));
    tx = tx.replace(b.clone(), nb);
    for (o, n) in carried(model, &moved) {
        tx = tx.replace(o, n);
    }
    if (za - zb).abs() > 0.005 {
        let (t, _) = insert(tx, riser(pb, hit, zb, za));
        tx = t;
        return Ok((
            tx,
            "Joined, with a vertical pipe where their heights differ.",
        ));
    }
    Ok((tx, "Joined."))
}

/// A pipe's heights typed in Properties, as a transaction labelled
/// `label`: `before` is the pipe as it was, `after` as edited. What is
/// joined to its ends stays joined: a pipe or a riser meeting a moved end
/// (or sitting with its end on the pipe's middle, a tee not split there)
/// stretches to it (George 2026-12-10: "potrubie sa mi rozpojilo").
///
/// A level pipe given a new height (both ends together) takes along the
/// other `selected` pipes' ends at its old height, and with `whole_run`
/// also every level pipe of its system joined to it at that height, its
/// branches too: the whole run at 400 mm goes to 450 mm round its
/// corners, the pipes up to the fixtures and the risers stretching to it
/// (George 2026-12-10: "celú trasu v tej výške 400 mm ... posunúť na
/// výšku 450 mm").
pub fn heights_changed(
    model: &Model,
    before: &Element,
    after: &Element,
    selected: &[ElementId],
    whole_run: bool,
    label: &str,
) -> Option<Transaction> {
    let (ElementKind::Pipe(old), ElementKind::Pipe(new)) = (&before.kind, &after.kind) else {
        return None;
    };
    const NEAR: f64 = 0.003;
    const SAME: f64 = 0.001;
    let floor = |level| model.level(level).map_or(0.0, |l| l.elevation);
    let world = |p: &Pipe| {
        let up = DVec3::Z * floor(p.level);
        [p.start + up, p.end + up]
    };
    let flat = |p: &Pipe| {
        (p.start.z - p.end.z).abs() < SAME && p.start.truncate().distance(p.end.truncate()) > 1e-6
    };
    let on = |q: DVec3, s: [DVec3; 2]| {
        let d = s[1] - s[0];
        let t = ((q - s[0]).dot(d) / d.length_squared().max(1e-12)).clamp(0.0, 1.0);
        (s[0] + d * t).distance(q) < NEAR
    };
    let pipes: Vec<(&Element, &Pipe)> = model
        .iter()
        .filter(|e| !creabim_core::mep::is_ufh(e))
        .filter_map(|e| match &e.kind {
            ElementKind::Pipe(p) => Some((e, p)),
            _ => None,
        })
        .collect();
    let dz = new.start.z - old.start.z;
    let shifted = flat(old)
        && flat(new)
        && dz.abs() > 1e-7
        && (new.end.z - old.end.z - dz).abs() < 1e-7
        && old.start.truncate().distance(new.start.truncate()) < 1e-9
        && old.end.truncate().distance(new.end.truncate()) < 1e-9;
    // the pipes that go along whole or by their ends at the old height
    let mut carried: Vec<ElementId> = vec![before.id];
    let mut changed: Vec<Element> = vec![after.clone()];
    if shifted {
        let h = floor(old.level) + old.start.z;
        let at_h = |p: &Pipe| world(p).iter().any(|q| (q.z - h).abs() < SAME);
        for id in selected {
            if pipes.iter().any(|(e, p)| e.id == *id && at_h(p)) && !carried.contains(id) {
                carried.push(*id);
            }
        }
        if whole_run {
            // level pipes of its system at that height, joined to one
            // already going: end to end, or an end on the other's middle
            let mut i = 0;
            while i < carried.len() {
                let Some(ends) = pipes
                    .iter()
                    .find(|(e, _)| e.id == carried[i])
                    .map(|(_, p)| (world(p), p.system.clone()))
                else {
                    i += 1;
                    continue;
                };
                for (e, p) in &pipes {
                    if carried.contains(&e.id)
                        || !flat(p)
                        || !crate::pipesui::may_join(&p.system, &ends.1)
                        || (world(p)[0].z - h).abs() >= SAME
                    {
                        continue;
                    }
                    let o = world(p);
                    if ends.0.iter().any(|a| on(*a, o)) || o.iter().any(|b| on(*b, ends.0)) {
                        carried.push(e.id);
                    }
                }
                i += 1;
            }
        }
        for id in carried.iter().skip(1) {
            let Some((e, p)) = pipes.iter().find(|(e, _)| e.id == *id) else {
                continue;
            };
            let mut q = (*p).clone();
            let w = world(p);
            if (w[0].z - h).abs() < SAME {
                q.start.z += dz;
            }
            if (w[1].z - h).abs() < SAME {
                q.end.z += dz;
            }
            if q != **p && q.length() >= 0.005 {
                let mut n = (*e).clone();
                n.kind = ElementKind::Pipe(q);
                changed.push(n);
            }
        }
    }
    // the others stay joined: an end that sat where a moved end was, or
    // on a moved pipe's middle, goes up or down with it
    let moved: Vec<([DVec3; 2], [DVec3; 2], &str)> = changed
        .iter()
        .filter_map(|n| {
            let ElementKind::Pipe(now) = &n.kind else {
                return None;
            };
            let (_, was) = pipes.iter().find(|(e, _)| e.id == n.id)?;
            Some((world(was), world(now), was.system.as_str()))
        })
        .collect();
    let mut extra: Vec<Element> = vec![];
    for (e, p) in &pipes {
        if changed.iter().any(|n| n.id == e.id) {
            continue;
        }
        let w = world(p);
        let mut q = (*p).clone();
        for (end, at) in w.iter().enumerate() {
            // how far the pipe under this end went at this point
            let lift = moved.iter().find_map(|(was, now, system)| {
                if !crate::pipesui::may_join(&p.system, system) {
                    return None;
                }
                if let Some(k) = was.iter().position(|x| x.distance(*at) < NEAR) {
                    return Some(now[k].z - was[k].z);
                }
                let d = was[1] - was[0];
                if d.truncate().length() < 1e-6 || !on(*at, *was) {
                    return None;
                }
                let t = ((*at - was[0]).dot(d) / d.length_squared()).clamp(0.0, 1.0);
                Some((now[0].z + (now[1].z - now[0].z) * t) - at.z)
            });
            if let Some(lift) = lift.filter(|l| l.abs() > 1e-7) {
                if end == 0 {
                    q.start.z += lift;
                } else {
                    q.end.z += lift;
                }
            }
        }
        if q != **p && q.length() >= 0.005 && q.validate().is_ok() {
            let mut n = (*e).clone();
            n.kind = ElementKind::Pipe(q);
            extra.push(n);
        }
    }
    changed.extend(extra);
    let mut tx = Transaction::new(label);
    for n in changed {
        if let Some(was) = model.get(n.id) {
            if *was != n {
                tx = tx.replace(was.clone(), n);
            }
        }
    }
    (!tx.ops.is_empty()).then_some(tx)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup() -> (Document, ElementId) {
        let doc = Document::from_model(creabim_core::sample::sample_house());
        let level = doc.model().levels().next().unwrap().0.id;
        (doc, level)
    }

    fn add(doc: &mut Document, level: ElementId, a: DVec3, b: DVec3) -> ElementId {
        let mut p = PipeDraft::default().pipe(level, a.truncate(), b.truncate());
        p.start = a;
        p.end = b;
        let e = Element::new("p", ElementKind::Pipe(p));
        let id = e.id;
        doc.commit(Transaction::new("p").insert(e)).unwrap();
        id
    }

    fn pipes(doc: &Document) -> Vec<Pipe> {
        doc.model()
            .iter()
            .filter_map(|e| pipe(e).cloned())
            .filter(|p| {
                p.start.x > -0.5
                    && p.start.x < 5.0
                    && p.start.y > -0.5
                    && p.start.y < 4.0
                    && p.start.z > 0.2
            })
            .collect()
    }

    #[test]
    fn an_offset_takes_one_side_to_the_height_with_a_vertical_piece() {
        let (mut doc, level) = setup();
        let id = add(
            &mut doc,
            level,
            DVec3::new(0.0, 0.0, 1.0),
            DVec3::new(4.0, 0.0, 0.96),
        );
        let e = doc.model().get(id).unwrap().clone();
        let at = DVec3::new(1.0, 0.0, 0.99);
        let (tx, _) = offset(doc.model(), level, &e, at, DVec2::new(3.0, 0.0), 0.5).unwrap();
        doc.commit(tx).unwrap();
        let ps = pipes(&doc);
        assert_eq!(ps.len(), 3);
        // the moved part keeps its slope: 0.5 at x 1, 0.47 at x 4
        assert!(ps
            .iter()
            .any(|p| p.start.distance(DVec3::new(1.0, 0.0, 0.5)) < 1e-9
                && p.end.distance(DVec3::new(4.0, 0.0, 0.47)) < 1e-9));
        assert!(ps.iter().any(
            |p| p.start.distance(DVec3::new(0.0, 0.0, 1.0)) < 1e-9 && p.end.distance(at) < 1e-9
        ));
        assert!(ps
            .iter()
            .any(|p| p.start.truncate().distance(p.end.truncate()) < 1e-9
                && (p.start.z - 0.99).abs() < 1e-9
                && (p.end.z - 0.5).abs() < 1e-9));
    }

    #[test]
    fn a_sewer_pipe_never_joins_a_water_pipe() {
        let (mut doc, level) = setup();
        let main = add(
            &mut doc,
            level,
            DVec3::new(0.0, 0.0, 0.5),
            DVec3::new(4.0, 0.0, 0.5),
        );
        let branch = add(
            &mut doc,
            level,
            DVec3::new(2.0, 1.0, 1.0),
            DVec3::new(2.0, 3.0, 1.0),
        );
        let mut b = doc.model().get(branch).unwrap().clone();
        if let ElementKind::Pipe(p) = &mut b.kind {
            p.system = "K".into();
        }
        assert!(join(doc.model(), main, &b, DVec2::new(2.0, 2.5)).is_err());
    }

    #[test]
    fn joining_makes_a_tee_in_a_main_and_a_riser_between_heights() {
        let (mut doc, level) = setup();
        let main = add(
            &mut doc,
            level,
            DVec3::new(0.0, 0.0, 0.5),
            DVec3::new(4.0, 0.0, 0.5),
        );
        let branch = add(
            &mut doc,
            level,
            DVec3::new(2.0, 1.0, 1.0),
            DVec3::new(2.0, 3.0, 1.0),
        );
        let b = doc.model().get(branch).unwrap().clone();
        let (tx, _) = join(doc.model(), main, &b, DVec2::new(2.0, 2.5)).unwrap();
        doc.commit(tx).unwrap();
        let ps = pipes(&doc);
        // the main in two at x 2, the branch down to y 0, a riser 0.5–1.0
        assert_eq!(ps.len(), 4);
        assert!(ps
            .iter()
            .any(|p| p.end.distance(DVec3::new(2.0, 0.0, 0.5)) < 1e-9 && p.start.x < 1.0));
        assert!(ps
            .iter()
            .any(|p| p.start.distance(DVec3::new(2.0, 0.0, 1.0)) < 1e-9
                && p.end.distance(DVec3::new(2.0, 3.0, 1.0)) < 1e-9));
        assert!(ps
            .iter()
            .any(|p| p.start.truncate().distance(p.end.truncate()) < 1e-9
                && (p.start.z - 1.0).abs() < 1e-9
                && (p.end.z - 0.5).abs() < 1e-9));
    }

    #[test]
    fn two_pipes_meet_in_a_corner_each_keeping_its_slope() {
        let (mut doc, level) = setup();
        let a = add(
            &mut doc,
            level,
            DVec3::new(0.0, 0.0, 0.3),
            DVec3::new(2.0, 0.0, 0.28),
        );
        let b = add(
            &mut doc,
            level,
            DVec3::new(3.0, 1.0, 0.28),
            DVec3::new(3.0, 3.0, 0.26),
        );
        let be = doc.model().get(b).unwrap().clone();
        let (tx, _) = join(doc.model(), a, &be, DVec2::new(3.0, 2.0)).unwrap();
        doc.commit(tx).unwrap();
        let ps = pipes(&doc);
        let pa = ps.iter().find(|p| p.start.x < 0.1).unwrap();
        assert!(pa.end.distance(DVec3::new(3.0, 0.0, 0.27)) < 1e-9);
        let pb = ps.iter().find(|p| p.end.y > 2.9 && p.end.x > 2.9).unwrap();
        assert!(pb.start.distance(DVec3::new(3.0, 0.0, 0.29)) < 1e-9);
        // 0.29 vs 0.27: a vertical piece between them
        assert_eq!(ps.len(), 3);
    }

    /// A run of cold water at 400 mm round a corner, a branch teed into
    /// its middle, a pipe up to a fixture and a riser under its start.
    fn run_at_400(doc: &mut Document, level: ElementId) -> [ElementId; 6] {
        let v = |x, y, z| DVec3::new(x, y, z);
        [
            add(doc, level, v(0.0, 0.0, 0.4), v(3.0, 0.0, 0.4)),
            add(doc, level, v(3.0, 0.0, 0.4), v(3.0, 2.0, 0.4)),
            add(doc, level, v(3.0, 2.0, 0.4), v(3.0, 3.0, 0.4)),
            add(doc, level, v(1.5, 0.0, 0.4), v(1.5, 1.0, 0.4)),
            add(doc, level, v(3.0, 3.0, 0.4), v(3.0, 3.0, 0.6)),
            add(doc, level, v(0.0, 0.0, -0.5), v(0.0, 0.0, 0.4)),
        ]
    }

    fn raised(doc: &Document, id: ElementId, z: f64) -> (Element, Element) {
        let e = doc.model().get(id).unwrap().clone();
        let mut n = e.clone();
        if let ElementKind::Pipe(p) = &mut n.kind {
            p.start.z = z;
            p.end.z = z;
        }
        (e, n)
    }

    fn zs(doc: &Document, id: ElementId) -> (f64, f64) {
        let p = pipe(doc.model().get(id).unwrap()).unwrap();
        (
            (p.start.z * 1e4).round() / 1e4,
            (p.end.z * 1e4).round() / 1e4,
        )
    }

    #[test]
    fn a_level_pipe_raised_takes_its_whole_run_along() {
        let (mut doc, level) = setup();
        let [ab, bc, cd, branch, drop, riser] = run_at_400(&mut doc, level);
        let (e, n) = raised(&doc, ab, 0.45);
        let tx = heights_changed(doc.model(), &e, &n, &[ab], true, "Pipe height").unwrap();
        doc.commit(tx).unwrap();
        for id in [ab, bc, cd, branch] {
            assert_eq!(zs(&doc, id), (0.45, 0.45));
        }
        // the pipe up to the fixture keeps its top, the riser its foot
        assert_eq!(zs(&doc, drop), (0.45, 0.6));
        assert_eq!(zs(&doc, riser), (-0.5, 0.45));
    }

    #[test]
    fn without_the_whole_run_only_the_selected_go_and_the_rest_stays_joined() {
        let (mut doc, level) = setup();
        let [ab, bc, cd, branch, _, riser] = run_at_400(&mut doc, level);
        let (e, n) = raised(&doc, ab, 0.45);
        let tx = heights_changed(doc.model(), &e, &n, &[ab, bc], false, "Pipe height").unwrap();
        doc.commit(tx).unwrap();
        assert_eq!(zs(&doc, ab), (0.45, 0.45));
        assert_eq!(zs(&doc, bc), (0.45, 0.45));
        // joined at the corner, teed into the middle: they stretch to it
        assert_eq!(zs(&doc, cd), (0.45, 0.4));
        assert_eq!(zs(&doc, branch), (0.45, 0.4));
        assert_eq!(zs(&doc, riser), (-0.5, 0.45));
    }

    #[test]
    fn a_risers_end_typed_takes_the_joined_pipe_along() {
        let (mut doc, level) = setup();
        let [ab, bc, _, _, _, riser] = run_at_400(&mut doc, level);
        let e = doc.model().get(riser).unwrap().clone();
        let mut n = e.clone();
        if let ElementKind::Pipe(p) = &mut n.kind {
            p.end.z = 0.5;
        }
        let tx = heights_changed(doc.model(), &e, &n, &[riser], true, "Pipe height").unwrap();
        doc.commit(tx).unwrap();
        assert_eq!(zs(&doc, riser), (-0.5, 0.5));
        // a riser's end is no level run: the pipe on it stretches only
        assert_eq!(zs(&doc, ab).0, 0.5);
        assert_eq!(zs(&doc, bc), (0.4, 0.4));
    }
}
