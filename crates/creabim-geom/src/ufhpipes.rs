//! The underfloor heating's pipes outside the coils as real pipes of the
//! model (George 2026-11-30): its loops' feeds and returns between the
//! manifold and the coils, and the radiators' supply and return from the
//! manifold with a thermostatic valve and a lockshield at each radiator.
//! They are pipes and valves like any other, so they are in 3D, in the
//! sections, in IFC with their DSS class; but they are the design's: laid
//! from the plan's ways ([`heatplan::runs`]), kept in step with every edit
//! ([`settle`], run by the document after each edit), and drawn in the
//! plans by the underfloor heating's own drawing, not as pipes.
//!
//! Heights from the floor's build-up under them: the loops' pipes on the
//! system board, the radiators' in the insulation under it (they lie
//! deeper; George 2026-11-29); at the manifold they rise to its supply
//! and return bars, at a radiator to its connections.

use crate::heatplan;
use creabim_core::mep::{is_ufh, Pipe, Valve, UFH_SOURCE};
use creabim_core::ops::Op;
use creabim_core::{fixture, Element, ElementId, ElementKind, Model, Source, Transaction};
use creabim_services::floorheat;
use glam::DVec3;
use std::collections::HashMap;

/// A stable id from a key: the same pipe keeps its id from edit to edit
/// (its valves stay on it, IFC exports keep its GlobalId).
pub fn id_of(key: &str) -> ElementId {
    // FNV-1a, twice over, for 128 bits that stay the same between runs
    let mut h: [u64; 2] = [0xcbf2_9ce4_8422_2325, 0x8422_2325_cbf2_9ce4];
    for (k, seed) in h.iter_mut().enumerate() {
        for b in key.bytes().chain(std::iter::once(k as u8)) {
            *seed ^= b as u64;
            *seed = seed.wrapping_mul(0x0100_0000_01b3);
        }
    }
    // a version 8 (custom) uuid
    let mut v = ((h[0] as u128) << 64) | h[1] as u128;
    v = (v & !(0xf << 76)) | (0x8 << 76);
    v = (v & !(0x3 << 62)) | (0x2 << 62);
    ElementId::from_u128(v)
}

fn element(key: &str, name: String, kind: ElementKind) -> Element {
    let mut e = Element::new(name, kind);
    e.id = id_of(key);
    e.source = Some(Source {
        file: UFH_SOURCE.to_string(),
        object: key.to_string(),
        stamp: 0,
    });
    e
}

/// What the pipe of a run is: its type, outer and inner diameter, mm.
struct Spec {
    pipe_type: String,
    outer: f64,
    inner: f64,
}

/// Every pipe and valve the underfloor heating's design lays: worked out
/// once for the same inputs ([`heatplan::inputs_key`]), so an edit that
/// does not change them (laying these, a label moved) costs nothing.
pub fn lay(model: &Model) -> Vec<Element> {
    use std::sync::{Arc, Mutex};
    static CACHE: Mutex<Option<(u64, Arc<Vec<Element>>)>> = Mutex::new(None);
    let key = heatplan::inputs_key(model);
    if let Some((k, v)) = CACHE.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
        if *k == key {
            return (**v).clone();
        }
    }
    let v = Arc::new(lay_now(model));
    *CACHE.lock().unwrap_or_else(|e| e.into_inner()) = Some((key, v.clone()));
    (*v).clone()
}

fn lay_now(model: &Model) -> Vec<Element> {
    let mut levels: Vec<ElementId> = vec![];
    for e in model.iter() {
        if let ElementKind::Room(r) = &e.kind {
            if r.ufh.is_some() && !levels.contains(&r.level) {
                levels.push(r.level);
            }
        }
    }
    if levels.is_empty() {
        return vec![];
    }
    let design = heatplan::design_of(model);
    let mut out = vec![];
    for level in levels {
        // the manifold's supply and return bars, over the storey
        let mut bars: Option<(f64, f64)> = None;
        let mut manifold = glam::DVec2::ZERO;
        for e in model.iter() {
            let ElementKind::Object(o) = &e.kind else {
                continue;
            };
            if o.level != level || !fixture::family_of(model, e).is_some_and(fixture::is_manifold) {
                continue;
            }
            let cs = fixture::connectors(model, e);
            let z = |code: &str| cs.iter().find(|c| c.kind.code() == code).map(|c| c.at.z);
            if let (Some(s), Some(r)) = (z("UKP"), z("UKS")) {
                bars = Some((s, r));
                manifold = o.position;
                break;
            }
        }
        // the radiators' connections, over the storey
        let conns = |id: ElementId, code: &str| -> Option<DVec3> {
            let e = model.get(id)?;
            fixture::connectors(model, e)
                .into_iter()
                .find(|c| c.kind.code() == code)
                .map(|c| c.at)
        };
        let feeds: HashMap<ElementId, &floorheat::RadiatorFeed> = design
            .manifolds
            .iter()
            .flat_map(|m| m.radiators.iter())
            .map(|f| (f.id, f))
            .collect();
        let rooms: HashMap<ElementId, &floorheat::RoomDesign> =
            design.rooms.iter().map(|r| (r.id, r)).collect();
        let mut counts: HashMap<(ElementId, usize, bool, bool), usize> = HashMap::new();
        // the radiators' pipes laid so far on this storey, by supply: the
        // radiators on one outlet share their way from the manifold, laid
        // once, the next one's going on from where it turns off (a tee;
        // George 2026-12-03: two pipes lay one on the other)
        let mut shared: Vec<(bool, DVec3, DVec3)> = vec![];
        let all = heatplan::runs(model, level);
        for run in all.iter() {
            if run.pts.len() < 2 {
                continue;
            }
            let (spec, ins, label) = if run.radiator {
                let Some(sp) = feeds.get(&run.owner).and_then(|f| f.pipe.as_ref()) else {
                    continue;
                };
                let ins = sp
                    .tube
                    .as_ref()
                    .map_or(sp.insulation_mm, |t| t.wall_mm as f64);
                let room = feeds
                    .get(&run.owner)
                    .map_or(String::new(), |f| f.room.clone());
                (
                    Spec {
                        pipe_type: sp.pipe.id.clone(),
                        outer: sp.pipe.outer_mm,
                        inner: sp.pipe.inner_mm,
                    },
                    ins,
                    format!("teleso {room}"),
                )
            } else {
                let Some(p) = design.pipe.as_ref() else {
                    continue;
                };
                let r = rooms.get(&run.owner);
                // insulated where it passes the rooms its transit pipes
                // would overheat (as the plans' labels write "iz")
                let ins = r
                    .and_then(|r| r.transit_tube.as_ref())
                    .filter(|_| r.is_some_and(|r| r.insulate))
                    .map_or(0.0, |t| t.wall_mm as f64);
                let name = r.map_or(String::new(), |r| {
                    if r.loops > 1 {
                        format!("okruh {}/{}", r.number, run.part + 1)
                    } else {
                        format!("okruh {}", r.number)
                    }
                });
                (
                    Spec {
                        pipe_type: p.id.clone(),
                        outer: p.outer_mm,
                        inner: p.inner_mm,
                    },
                    ins,
                    name,
                )
            };
            // the floor's build-up where it leaves the manifold
            let at = run.pts[0];
            let fb = floorheat::floor_build(model, level, at)
                .or_else(|| floorheat::floor_build(model, level, run.pts[run.pts.len() / 2]));
            let (top, above, board) =
                fb.map_or((0.0, 0.0, 0.0), |f| (f.top_z, f.above_board, f.board_t));
            let r = spec.outer / 2000.0;
            let z = if run.radiator {
                top - above - board - r - ins / 1000.0
            } else {
                top - above + r
            };
            let mut path: Vec<DVec3> = vec![];
            // up to the manifold's bars only where the run leaves the
            // manifold; one that starts at a doorway (a room heated off a
            // return, a spur) begins in the floor: no riser there
            // (George 2026-11-30: pipes stood up out of the floor)
            let at_manifold = at.distance(manifold) < 1.0;
            if let (Some((s, rr)), true) = (bars, at_manifold) {
                let bz = if run.supply { s } else { rr };
                path.push(at.extend(bz));
            }
            path.extend(run.pts.iter().map(|p| p.extend(z)));
            if run.radiator {
                let code = if run.supply { "UKP" } else { "UKS" };
                if let Some(c) = conns(run.owner, code) {
                    let end = *run.pts.last().unwrap_or(&at);
                    if end.distance(c.truncate()) > 1e-3 {
                        path.push(c.truncate().extend(z));
                    }
                    path.push(c);
                }
            }
            path.dedup_by(|a, b| a.distance(*b) < 1e-4);
            if path.len() < 2 {
                continue;
            }
            let n = counts
                .entry((run.owner, run.part, run.supply, run.radiator))
                .or_insert(0);
            let piece = *n;
            *n += 1;
            let what = if run.supply { "prívod" } else { "spiatočka" };
            let system = if run.supply { "UKP" } else { "UKS" };
            // its pieces, what another radiator's pipe lies on already
            // left out; the last (up to the radiator, its valve on it) flagged
            let segs = path.len() - 1;
            let mut pieces: Vec<([DVec3; 2], bool)> = vec![];
            for (j, w) in path.windows(2).enumerate() {
                let last = j + 1 == segs;
                if !run.radiator {
                    pieces.push(([w[0], w[1]], last));
                    continue;
                }
                let on: Vec<(DVec3, DVec3)> = shared
                    .iter()
                    .filter(|(s, _, _)| *s == run.supply)
                    .map(|(_, a, b)| (*a, *b))
                    .collect();
                for (a, b) in uncovered(w[0], w[1], &on) {
                    pieces.push(([a, b], last));
                }
            }
            if run.radiator {
                for w in path.windows(2) {
                    shared.push((run.supply, w[0], w[1]));
                }
            }
            for (k, (w, last)) in pieces.iter().enumerate() {
                let last = *last;
                let key = format!(
                    "{UFH_SOURCE}/{}/{}/{}/{}/{piece}/{k}",
                    run.owner.0,
                    run.part,
                    if run.supply { "s" } else { "r" },
                    if run.radiator { "rad" } else { "loop" },
                );
                let pipe = Pipe {
                    level,
                    system: system.to_string(),
                    start: w[0],
                    end: w[1],
                    pipe_type: spec.pipe_type.clone(),
                    nominal_mm: spec.outer,
                    outer_mm: spec.outer,
                    inner_mm: spec.inner,
                    height_mm: None,
                    insulation_mm: ins,
                    insulation_set: true,
                    mark: None,
                    marks: Vec::new(),
                    turn45: None,
                    fits: vec![],
                };
                if pipe.validate().is_err() {
                    continue;
                }
                let name = format!("Podlahové vykurovanie – {what}, {label}");
                let pe = element(&key, name, ElementKind::Pipe(pipe));
                // at a radiator: its thermostatic valve on the supply and
                // the lockshield on the return, on the riser up to it
                if run.radiator && last && path.len() >= 3 {
                    let kind = if run.supply {
                        "termostaticky"
                    } else {
                        "spiatocka"
                    };
                    // the thermostatic valve at its presetting from the
                    // design (HERZ's table), the return valve wide open
                    let mut valve = Valve::new(pe.id, 0.75, kind);
                    if run.supply {
                        valve.preset = feeds
                            .get(&run.owner)
                            .and_then(|f| f.trv_preset)
                            .map(str::to_string);
                    }
                    let v = element(
                        &format!("{key}/valve"),
                        format!("Podlahové vykurovanie – ventil, {label}"),
                        ElementKind::Valve(valve),
                    );
                    out.push(pe);
                    out.push(v);
                    continue;
                }
                out.push(pe);
            }
        }
    }
    out
}

/// What of the pipe from `a` to `b` none of `laid` lies along: the
/// pieces left, in order from `a`, none shorter than a millimetre.
fn uncovered(a: DVec3, b: DVec3, laid: &[(DVec3, DVec3)]) -> Vec<(DVec3, DVec3)> {
    const ON: f64 = 1e-3;
    let run = b - a;
    let len = run.length();
    if len < ON {
        return vec![];
    }
    let dir = run / len;
    let off = |p: DVec3| (p - a - dir * (p - a).dot(dir)).length();
    // the stretches of the pipe the laid ones cover, along it in metres
    let mut cover: Vec<(f64, f64)> = laid
        .iter()
        .filter(|(p, q)| off(*p) <= ON && off(*q) <= ON)
        .map(|(p, q)| {
            let (s, t) = ((*p - a).dot(dir), (*q - a).dot(dir));
            (s.min(t).max(0.0), s.max(t).min(len))
        })
        .filter(|(s, t)| t - s > ON)
        .collect();
    cover.sort_by(|x, y| x.0.total_cmp(&y.0));
    let mut out = vec![];
    let mut from = 0.0;
    for (s, t) in cover {
        if s - from > ON {
            out.push((a + dir * from, a + dir * s));
        }
        from = f64::max(from, t);
    }
    if len - from > ON {
        out.push((if from == 0.0 { a } else { a + dir * from }, b));
    }
    out
}

/// Whether an edit of these elements can change what the design lays.
fn matters(e: &Element) -> bool {
    !is_ufh(e)
        && !matches!(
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
                | ElementKind::Guide(_)
                | ElementKind::CropBox(_)
                | ElementKind::Sketch(_)
                | ElementKind::Detail(_)
                | ElementKind::Valve(_)
        )
}

/// The ops that bring the design's pipes and valves in the model in step
/// with `model` after the edit `tx`: none when the edit cannot touch them
/// or they are as laid already.
pub fn settle(model: &Model, tx: &Transaction) -> Transaction {
    let mut out = Transaction::new("Underfloor heating pipes");
    let touched = tx.ops.iter().any(|op| match op {
        Op::Insert(e) | Op::Remove(e) => matters(e),
        Op::Replace { before, after } => matters(before) || matters(after),
    });
    if !touched {
        return out;
    }
    let heated = model
        .iter()
        .any(|e| matches!(&e.kind, ElementKind::Room(r) if r.ufh.is_some()));
    let had: Vec<&Element> = model.iter().filter(|e| is_ufh(e)).collect();
    if !heated && had.is_empty() {
        return out;
    }
    sync(model, &had, lay(model), &mut out);
    out
}

/// The ops that turn `had` into `want`.
fn sync(model: &Model, had: &[&Element], want: Vec<Element>, out: &mut Transaction) {
    let want_ids: std::collections::HashSet<ElementId> = want.iter().map(|e| e.id).collect();
    // what is no longer laid, its valves before its pipes
    let mut gone: Vec<&Element> = had
        .iter()
        .copied()
        .filter(|e| !want_ids.contains(&e.id))
        .collect();
    // pieces cut off the design's pipes by an older version, which lost
    // its mark and stayed when the pipe was laid anew (George 2026-12-02:
    // the heating calc reported one as not joined to the network)
    let strays = strays(model, &want);
    for e in model.iter() {
        if matches!(&e.kind, ElementKind::Valve(v) if strays.contains(&v.pipe)) {
            gone.push(e);
        }
    }
    gone.extend(strays.iter().filter_map(|id| model.get(*id)));
    gone.sort_by_key(|e| !matches!(e.kind, ElementKind::Valve(_)));
    for e in gone {
        out.ops.push(Op::Remove(e.clone()));
    }
    // what is laid anew or otherwise, the pipes before their valves
    let mut want = want;
    want.sort_by_key(|e| matches!(e.kind, ElementKind::Valve(_)));
    for w in want {
        match model.get(w.id) {
            Some(e) if e.kind == w.kind && e.name == w.name && e.source == w.source => {}
            Some(e) => out.ops.push(Op::Replace {
                before: e.clone(),
                after: Element {
                    // what was set on it by hand stays (its mark, its lock)
                    mark: e.mark.clone(),
                    ..w
                },
            }),
            None => out.ops.push(Op::Insert(w)),
        }
    }
}

/// The pipes of `model` that are no design's yet lie wholly along one of
/// the design's pipes `want`: of its system and level, on its axis.
fn strays(model: &Model, want: &[Element]) -> Vec<ElementId> {
    const ON: f64 = 0.003;
    let laid: Vec<&Pipe> = want
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::Pipe(p) => Some(p),
            _ => None,
        })
        .collect();
    let along = |q: &Pipe, x: DVec3| {
        let run = q.end - q.start;
        let len2 = run.length_squared();
        if len2 < 1e-12 {
            return q.start.distance(x) <= ON;
        }
        let t = (x - q.start).dot(run) / len2;
        let len = len2.sqrt();
        t * len >= -ON && (1.0 - t) * len >= -ON && (q.start + run * t).distance(x) <= ON
    };
    model
        .iter()
        .filter(|e| !is_ufh(e))
        .filter_map(|e| match &e.kind {
            ElementKind::Pipe(p)
                if laid.iter().any(|q| {
                    q.system == p.system
                        && q.level == p.level
                        && along(q, p.start)
                        && along(q, p.end)
                }) =>
            {
                Some(e.id)
            }
            _ => None,
        })
        .collect()
}

/// The ops that lay the design's pipes and valves in `model` as it is,
/// for a model opened from a file saved before they were laid.
pub fn bring_up_to_date(model: &Model) -> Transaction {
    let mut out = Transaction::new("Underfloor heating pipes");
    let had: Vec<&Element> = model.iter().filter(|e| is_ufh(e)).collect();
    let heated = model
        .iter()
        .any(|e| matches!(&e.kind, ElementKind::Room(r) if r.ufh.is_some()));
    if heated || !had.is_empty() {
        sync(model, &had, lay(model), &mut out);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_gives_the_same_id_each_time_and_another_key_another() {
        assert_eq!(id_of("a/1"), id_of("a/1"));
        assert_ne!(id_of("a/1"), id_of("a/2"));
    }

    #[test]
    fn a_piece_cut_off_a_design_pipe_is_a_stray_but_a_pipe_of_its_own_is_not() {
        let m = creabim_core::starter::starter_house();
        let level = m.levels().next().unwrap().0.id;
        let pipe = |a: DVec3, b: DVec3| Pipe {
            level,
            system: "UKP".into(),
            start: a,
            end: b,
            pipe_type: "HERZFH".into(),
            nominal_mm: 16.0,
            outer_mm: 16.0,
            inner_mm: 12.0,
            height_mm: None,
            insulation_mm: 0.0,
            insulation_set: true,
            mark: None,
            marks: vec![],
            turn45: None,
            fits: vec![],
        };
        let laid = element(
            "t/1",
            "laid".into(),
            ElementKind::Pipe(pipe(
                DVec3::new(9.05, 8.68, -0.057),
                DVec3::new(9.05, 9.785, -0.057),
            )),
        );
        let cut = Element::new(
            "cut",
            ElementKind::Pipe(pipe(
                DVec3::new(9.05, 8.929, -0.057),
                DVec3::new(9.05, 9.785, -0.057),
            )),
        );
        let own = Element::new(
            "own",
            ElementKind::Pipe(pipe(
                DVec3::new(9.05, 9.0, -0.057),
                DVec3::new(9.5, 9.0, -0.057),
            )),
        );
        let (cut_id, own_id) = (cut.id, own.id);
        let tx = Transaction::new("x").insert(cut).insert(own);
        let mut doc = creabim_core::Document::from_model(m);
        doc.commit(tx).unwrap();
        let s = strays(doc.model(), &[laid]);
        assert!(s.contains(&cut_id) && !s.contains(&own_id));
    }

    #[test]
    fn a_pipe_lying_on_another_keeps_only_what_goes_on_from_it() {
        let v = |x: f64, y: f64| DVec3::new(x, y, -0.1);
        // the first radiator's way along y 8,784 to x 9,682
        let laid = [
            (v(6.005, 8.784), v(9.682, 8.784)),
            (v(6.005, 6.935), v(6.005, 8.784)),
        ];
        // the second's along the same way, then on to x 8,95 only: wholly on it
        assert!(uncovered(v(6.005, 6.935), v(6.005, 8.784), &laid).is_empty());
        assert!(uncovered(v(6.005, 8.784), v(8.95, 8.784), &laid).is_empty());
        // a way that goes on past the laid one keeps the rest
        let rest = uncovered(v(6.005, 8.784), v(10.5, 8.784), &laid);
        assert_eq!(rest.len(), 1);
        assert!(
            rest[0].0.distance(v(9.682, 8.784)) < 1e-9 && rest[0].1.distance(v(10.5, 8.784)) < 1e-9
        );
        // one beside it (the return, 25 mm off) is not on it
        let ret = uncovered(v(5.98, 6.935), v(5.98, 8.834), &laid);
        assert_eq!(ret.len(), 1);
    }

    #[test]
    fn a_model_without_underfloor_heating_lays_nothing() {
        let m = creabim_core::starter::starter_house();
        assert!(lay(&m).is_empty());
        let tx = Transaction::new("x");
        assert!(settle(&m, &tx).ops.is_empty());
    }
}
