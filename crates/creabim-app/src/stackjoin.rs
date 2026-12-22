//! A drain branch joined to a stack, put right by the program (George
//! 2026-12-11: "potrebujem tie napojenia spraviť trochu blbuvzdorne ...
//! nech sú na výber napríklad dva typy napojenia a dorieši to program ale
//! korektne a správne"). Two ways, picked in the Pipe tool's bar and in
//! the branch pipe's Properties:
//!
//! * its own branch fitting (the default, George's pick): where it comes
//!   nearer another branch on the stack than the two fittings' laying
//!   lengths (the maker's z, Wavin AS+ manual 2019 pp. 24–26: the axis
//!   distance of two fittings is at least z_A + z_B), its junction goes
//!   down the stack until both fit, or up where its pipe still falls to
//!   the stack by the branch slope; the branch pipe's end goes with it,
//!   its far end staying where it is;
//! * a shared one: brought to the height of the nearest other branch on
//!   the stack, the two making one double or corner branch fitting from
//!   the maker's catalogue; where the maker has none for them, or the
//!   pipe would not fall, its own fitting as above.
//!
//! The fittings at the junction are then composed from the catalogue as
//! anywhere else (tee, reducer, elbows).

use creabim_core::mep::Pipe;
use creabim_core::{ElementId, ElementKind, Model, Transaction};
use creabim_services::fittings::{self, DrainCheck};
use eframe::egui;
use glam::{DVec2, DVec3};

/// How a branch is joined to a stack.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum StackJoin {
    /// Its own branch fitting, at the maker's distance from the others.
    #[default]
    Own,
    /// One double or corner fitting with the branch next to it.
    Shared,
}

impl StackJoin {
    pub const ALL: [StackJoin; 2] = [StackJoin::Own, StackJoin::Shared];
    pub fn code(self) -> &'static str {
        match self {
            StackJoin::Own => "own",
            StackJoin::Shared => "shared",
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            StackJoin::Own => "Own branch fitting",
            StackJoin::Shared => "Shared double or corner branch",
        }
    }
}

/// What was done, for the status bar.
pub struct Settled {
    pub tx: Transaction,
    pub note: String,
}

/// Within this in plan, a stack's axis, m.
const AXIS: f64 = 0.005;
/// Steeper than this from level (45°), a branch pipe is no lying pipe
/// any more: the junction is not moved that far.
const STEEPEST: f64 = 1.0;

fn elev(model: &Model, level: ElementId) -> f64 {
    model.level(level).map_or(0.0, |l| l.elevation)
}

fn pipe_of(model: &Model, id: ElementId) -> Option<&Pipe> {
    match &model.get(id)?.kind {
        ElementKind::Pipe(p) => Some(p),
        _ => None,
    }
}

fn upright(p: &Pipe) -> bool {
    p.start.truncate().distance(p.end.truncate()) < 1e-6
}

/// The stack's upright pieces at `at` in plan (model heights: lowest,
/// highest end) of `system`.
fn column(model: &Model, system: &str, at: DVec2) -> Vec<(f64, f64)> {
    model
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::Pipe(q)
                if q.system == system
                    && fittings::is_drain(q.kind())
                    && upright(q)
                    && q.start.truncate().distance(at) < AXIS =>
            {
                let z = elev(model, q.level);
                Some((q.start.z.min(q.end.z) + z, q.start.z.max(q.end.z) + z))
            }
            _ => None,
        })
        .collect()
}

/// A lying drain pipe's end on a stack: (its start?, the end and the far
/// end in model heights). The start where both are.
fn on_stack(model: &Model, id: ElementId) -> Option<(bool, DVec3, DVec3)> {
    let p = pipe_of(model, id)?;
    if !fittings::is_drain(p.kind()) || upright(p) || creabim_core::mep::is_ufh(model.get(id)?) {
        return None;
    }
    let z = DVec3::Z * elev(model, p.level);
    let (s, e) = (p.start + z, p.end + z);
    for (start, end, far) in [(true, s, e), (false, e, s)] {
        let col = column(model, &p.system, end.truncate());
        if col
            .iter()
            .any(|(lo, hi)| end.z >= lo - 0.003 && end.z <= hi + 0.003)
        {
            return Some((start, end, far));
        }
    }
    None
}

/// The other lying drain pipes with an end at `at` (model heights).
fn others_at(model: &Model, id: ElementId, system: &str, at: DVec3) -> usize {
    model
        .iter()
        .filter(|e| e.id != id)
        .filter(|e| match &e.kind {
            ElementKind::Pipe(q) if q.system == system && !upright(q) => {
                let z = DVec3::Z * elev(model, q.level);
                (q.start + z).distance(at) < 0.003 || (q.end + z).distance(at) < 0.003
            }
            _ => false,
        })
        .count()
}

/// How the pipe `id` is joined to a stack now, None where it is not a
/// lying drain pipe ending on one: shared where another branch ends at
/// the same point.
pub fn current(model: &Model, id: ElementId) -> Option<StackJoin> {
    let (_, end, _) = on_stack(model, id)?;
    let p = pipe_of(model, id)?;
    Some(if others_at(model, id, &p.system, end) > 0 {
        StackJoin::Shared
    } else {
        StackJoin::Own
    })
}

/// The pipe's stack end moved to `z` (model heights), the stack split
/// there for its branch.
fn place(model: &Model, id: ElementId, start: bool, z: f64) -> Option<Transaction> {
    let e = model.get(id)?;
    let ElementKind::Pipe(p) = &e.kind else {
        return None;
    };
    let lz = z - elev(model, p.level);
    let mut after = e.clone();
    let at = if let ElementKind::Pipe(n) = &mut after.kind {
        let end = if start { &mut n.start } else { &mut n.end };
        end.z = lz;
        *end
    } else {
        return None;
    };
    let tx = Transaction::new("Join a branch to the stack").replace(e.clone(), after);
    Some(crate::pipesui::split_at(model, tx, p.level, at, &p.system))
}

/// The branches too near (height, distance needed), whether one shares
/// the point, and the model as it would be.
type Crowd = (Vec<(f64, f64)>, bool, Model);

/// With the pipe's end at `z`: the other branches on the stack too near
/// it, as (their height, the distance the fittings need), and whether
/// another branch shares its point; None where it can't be applied.
fn crowd(
    model: &Model,
    tx: &Transaction,
    axis: DVec2,
    z: f64,
    id: ElementId,
    system: &str,
) -> Option<Crowd> {
    let mut m = model.clone();
    tx.apply(&mut m).ok()?;
    let near: Vec<(f64, f64)> = fittings::short_pieces(&m)
        .into_iter()
        .filter_map(|c| match c {
            DrainCheck::Short { at, len, need, .. }
                if at.truncate().distance(axis) < 0.01
                    && ((at.z - len / 2.0 - z).abs() < 0.003
                        || (at.z + len / 2.0 - z).abs() < 0.003) =>
            {
                Some((2.0 * at.z - z, need))
            }
            _ => None,
        })
        .collect();
    let shared = others_at(&m, id, system, axis.extend(z)) > 0;
    Some((near, shared, m))
}

/// The heights of the stack's other junctions with a lying branch.
fn junctions(model: &Model, axis: DVec2, z: f64) -> Vec<f64> {
    let mut out: Vec<f64> = fittings::drain_nodes_over(model, 0.0)
        .into_iter()
        .filter(|n| {
            n.pos.truncate().distance(axis) < 0.01
                && (n.pos.z - z).abs() > 0.003
                && n.arms.iter().any(|a| a.dir.z.abs() < 0.7)
        })
        .map(|n| n.pos.z)
        .collect();
    out.sort_by(f64::total_cmp);
    out
}

/// Puts the branch pipe `id` right on its stack the way `how` (see the
/// module). None where it is no lying drain pipe on a stack or nothing
/// wants changing; Err with what stops it.
pub fn settle(model: &Model, id: ElementId, how: StackJoin) -> Option<Result<Settled, String>> {
    let (start, end, far) = on_stack(model, id)?;
    let p = pipe_of(model, id)?;
    let system = p.system.clone();
    let axis = end.truncate();
    let h = far.truncate().distance(axis);
    if h < 0.01 {
        return None;
    }
    let min_fall = creabim_services::sanitary::DrainSettings::default().min_slope_branch;
    let (lo, hi) = column(model, &system, axis)
        .into_iter()
        .fold((f64::MAX, f64::MIN), |a, b| (a.0.min(b.0), a.1.max(b.1)));
    // its far end higher than the stack end by at least the branch fall,
    // no steeper than 45°
    let falls = |z: f64| {
        let f = (far.z - z) / h;
        f >= min_fall - 1e-6 && f <= STEEPEST + 1e-9
    };
    let mm = |v: f64| crate::i18n::num(v * 1000.0, 0);
    // a column piece's end within 1 cm on the way it goes (`down`): the
    // junction there, as the stack is never cut so near its ends
    // (one just behind: past it by the 1 cm)
    let snap = |z: f64, down: bool| {
        let near = column(model, &system, axis)
            .into_iter()
            .flat_map(|(a, b)| [a, b])
            .find(|e| (e - z).abs() < 0.01);
        match near {
            Some(e) if (down && e <= z) || (!down && e >= z) => e,
            Some(e) if down => e - 0.0101,
            Some(e) => e + 0.0101,
            None => z,
        }
    };
    let shared_now = others_at(model, id, &system, end) > 0;
    if how == StackJoin::Shared {
        if shared_now {
            return None;
        }
        // the nearest other branch on the stack, if the two make one piece
        let mut near = junctions(model, axis, end.z);
        near.sort_by(|a, b| (a - end.z).abs().total_cmp(&(b - end.z).abs()));
        for zj in near.into_iter().take(2) {
            if !falls(zj) && zj > end.z {
                continue;
            }
            if (far.z - zj) / h > STEEPEST {
                continue;
            }
            let Some(tx) = place(model, id, start, zj) else {
                continue;
            };
            let mut m = model.clone();
            if tx.apply(&mut m).is_err() {
                continue;
            }
            let bad = fittings::drain_checks(&m).into_iter().any(|c| match c {
                DrainCheck::NoPiece { at, .. } => at.distance(axis.extend(zj)) < 0.01,
                DrainCheck::Short { at, len, .. } => {
                    at.truncate().distance(axis) < 0.01
                        && ((at.z - len / 2.0 - zj).abs() < 0.003
                            || (at.z + len / 2.0 - zj).abs() < 0.003)
                }
                _ => false,
            });
            if bad {
                continue;
            }
            let dz = zj - end.z;
            return Some(Ok(Settled {
                tx,
                note: format!(
                    "{} {} mm.",
                    crate::i18n::tr("Joined into one branch fitting with the branch next to it: its end moved by"),
                    mm(dz)
                ),
            }));
        }
        // no shared piece: its own, as below
    }
    // its own fitting: down the stack until the fittings fit, else up
    let tried = |down: bool| -> Result<Option<(Transaction, f64)>, String> {
        // off a shared point: past the 1 cm within which a stack's
        // pieces are not cut, onto the nearest joint where there is one
        let step = if down { -0.011 } else { 0.011 };
        let mut z = if shared_now {
            snap(end.z + step, down)
        } else {
            end.z
        };
        for _ in 0..10 {
            if z <= lo + 0.01 || z >= hi - 0.01 {
                return Err("no room on the stack".into());
            }
            // down it falls more, up less: never under the branch fall
            if (!down && z > end.z && (far.z - z) / h < min_fall - 1e-6)
                || (far.z - z) / h > STEEPEST
            {
                return Err("its pipe would not fall".into());
            }
            let tx = place(model, id, start, z).ok_or("can't move it")?;
            let (near, shared, m) =
                crowd(model, &tx, axis, z, id, &system).ok_or("can't move it")?;
            if near.is_empty() && !shared {
                if (z - end.z).abs() < 1e-6 {
                    return Ok(None);
                }
                // the maker gives no laying lengths: never two branches a
                // few millimetres apart
                if junctions(&m, axis, z).iter().any(|j| (j - z).abs() < 0.03) {
                    return Err("the maker publishes no laying lengths".into());
                }
                return Ok(Some((tx, z)));
            }
            let next = if near.is_empty() {
                z + step
            } else if down {
                near.iter().map(|(o, n)| o - n).fold(f64::MAX, f64::min)
            } else {
                near.iter().map(|(o, n)| o + n).fold(f64::MIN, f64::max)
            };
            if (down && next >= z - 1e-6) || (!down && next <= z + 1e-6) {
                return Err("no room on the stack".into());
            }
            z = snap(next - if down { 0.001 } else { -0.001 }, down);
        }
        Err("no room on the stack".into())
    };
    let first = tried(true);
    let got = match first {
        Ok(x) => Ok(x),
        Err(e) => tried(false).map_err(|_| e),
    };
    match got {
        Ok(None) => None,
        Ok(Some((tx, z))) => {
            let dz = z - end.z;
            let way = if dz < 0.0 {
                crate::i18n::tr("lower")
            } else {
                crate::i18n::tr("higher")
            };
            Some(Ok(Settled {
                tx,
                note: format!(
                    "{} {} mm {} ({}).",
                    crate::i18n::tr("Its own branch fitting on the stack, moved"),
                    mm(dz.abs()),
                    way,
                    crate::i18n::tr("the maker's laying lengths of the two fittings"),
                ),
            }))
        }
        Err(e) => Some(Err(format!(
            "{}: {}.",
            crate::i18n::tr("The branch could not be put right on the stack"),
            crate::i18n::tr(&e)
        ))),
    }
}

/// [`settle`] committed as its own undo step: the status line to show,
/// None where nothing wanted changing.
pub fn settle_in(
    doc: &mut creabim_core::Document,
    id: ElementId,
    how: StackJoin,
) -> Option<String> {
    match settle(doc.model(), id, how)? {
        Ok(s) => Some(match doc.commit(s.tx) {
            Ok(_) => format!("{} {}", s.note, crate::i18n::tr("Ctrl+Z to undo.")),
            Err(e) => format!("{}: {e}", crate::i18n::tr("Couldn't do that")),
        }),
        Err(e) => Some(e),
    }
}

/// The branch pipe's join to its stack in its Properties: the way picked
/// there, where it differs from how it is now.
pub fn fields(ui: &mut egui::Ui, model: &Model, id: ElementId) -> Option<StackJoin> {
    let now = current(model, id)?;
    let mut pick = None;
    crate::app::helpui::combo(ui, "On a stack")
        .selected_text(crate::i18n::tr(now.name()))
        .show_ui(ui, |ui| {
            for v in StackJoin::ALL {
                let r = ui
                    .selectable_label(now == v, crate::i18n::tr(v.name()))
                    .on_hover_text(crate::i18n::tr("Its own branch fitting: moved down (or up, where the pipe still falls) until it is the maker's laying lengths away from the other branches. Shared: at the height of the branch next to it, one double or corner branch fitting, where the maker has one."));
                if r.clicked() && v != now {
                    pick = Some(v);
                }
            }
        });
    pick
}

#[cfg(test)]
mod tests {
    use super::*;
    use creabim_core::{Document, Element};

    /// George's K2 (2026-12-11): a Wavin AS+ stack, the WC's branch on
    /// its joint at +0,047, a D50 from the other side `dz` under it.
    fn k2(dz: f64) -> (Document, ElementId, ElementId) {
        let mut doc = Document::from_model(creabim_core::sample::sample_house());
        let level = doc.model().levels().next().unwrap().0.id;
        let ty = creabim_services::pipe_types::by_id("WAS").unwrap();
        let pipe = |a: [f64; 3], b: [f64; 3], dn: f64| {
            let z = ty.size(dn).unwrap();
            Element::new(
                "K",
                ElementKind::Pipe(Pipe {
                    level,
                    system: "K".into(),
                    start: DVec3::from_array(a),
                    end: DVec3::from_array(b),
                    pipe_type: ty.id.clone(),
                    nominal_mm: dn,
                    outer_mm: z.outer_mm,
                    inner_mm: z.inner_mm,
                    height_mm: None,
                    insulation_mm: 0.0,
                    insulation_set: false,
                    mark: None,
                    marks: Vec::new(),
                    turn45: None,
                    fits: vec![],
                }),
            )
        };
        let z = 0.047 - dz;
        let wc = pipe([2.45, 2.0, 0.06], [2.0, 2.0, 0.047], 100.0);
        let d50 = pipe([2.0, 2.6, z + 0.08], [2.0, 2.0, z], 50.0);
        let (wid, did) = (wc.id, d50.id);
        let mut tx = Transaction::new("K2")
            .insert(pipe([2.0, 2.0, 2.3], [2.0, 2.0, 0.047], 100.0))
            .insert(pipe([2.0, 2.0, 0.047], [2.0, 2.0, -0.6], 100.0))
            .insert(wc);
        // the D50 split into the lower piece, as the Pipe tool does
        tx = crate::pipesui::split_at(doc.model(), tx, level, DVec3::new(2.0, 2.0, z), "K");
        doc.commit(tx.insert(d50)).unwrap();
        (doc, wid, did)
    }

    fn end_z(doc: &Document, id: ElementId) -> f64 {
        match &doc.model().get(id).unwrap().kind {
            ElementKind::Pipe(p) => p.end.z,
            _ => unreachable!(),
        }
    }

    #[test]
    fn a_branch_too_near_another_on_a_stack_goes_down_to_the_makers_distance() {
        // 19 mm under the WC's branch: down to 172 mm (O110/110 z1 136
        // over it, O110/50 z3 36 under: Wavin AS+ manual 2019 p. 25)
        let (mut doc, wc, d50) = k2(0.019);
        assert_eq!(current(doc.model(), d50), Some(StackJoin::Own));
        let s = settle(doc.model(), d50, StackJoin::Own).unwrap().unwrap();
        doc.commit(s.tx).unwrap();
        let z = end_z(&doc, d50);
        assert!(z <= 0.047 - 0.17 && z > 0.047 - 0.25, "{z}");
        assert!((end_z(&doc, wc) - 0.047).abs() < 1e-9);
        // fits now: nothing more
        assert!(fittings::short_pieces(doc.model()).is_empty());
        assert!(settle(doc.model(), d50, StackJoin::Own).is_none());
        // far enough already: left as it is
        let (doc, _, d50) = k2(0.25);
        assert!(settle(doc.model(), d50, StackJoin::Own).is_none());
    }

    #[test]
    fn a_shared_branch_goes_to_the_other_ones_height_as_a_double_one() {
        let (mut doc, _, d50) = k2(0.019);
        let s = settle(doc.model(), d50, StackJoin::Shared)
            .unwrap()
            .unwrap();
        doc.commit(s.tx).unwrap();
        assert!((end_z(&doc, d50) - 0.047).abs() < 1e-9);
        assert_eq!(current(doc.model(), d50), Some(StackJoin::Shared));
        let codes: Vec<String> = fittings::drain_nodes(doc.model())
            .into_iter()
            .filter(|n| (n.pos.z - 0.047).abs() < 1e-6)
            .flat_map(|n| n.parts.into_iter().map(|p| p.code))
            .collect();
        // at a right angle: Wavin AS+ corner branch 87° (HF016520W) and
        // the reducer onto D50
        assert!(codes.iter().any(|c| c == "HF016520W"), "{codes:?}");
        // and back to its own: apart again
        let s = settle(doc.model(), d50, StackJoin::Own).unwrap().unwrap();
        doc.commit(s.tx).unwrap();
        assert!(end_z(&doc, d50) <= 0.047 - 0.17, "{}", end_z(&doc, d50));
    }
}

#[cfg(test)]
mod george {
    use super::*;

    /// On George's own file (STACKJOIN_FILE): his D50 into K2 brought to
    /// the WC's branch as one piece, then back to its own fitting.
    #[test]
    #[ignore]
    fn on_georges_k2() {
        let Ok(path) = std::env::var("STACKJOIN_FILE") else {
            return;
        };
        let mut doc = creabim_store::load(&path).unwrap();
        let id = doc
            .model()
            .iter()
            .find(|e| format!("{:?}", e.id).contains("3eab480f"))
            .unwrap()
            .id;
        let z = |doc: &creabim_core::Document| on_stack(doc.model(), id).unwrap().1.z;
        println!("now {:?} at {:.3}", current(doc.model(), id), z(&doc));
        for how in [StackJoin::Shared, StackJoin::Own] {
            match settle(doc.model(), id, how) {
                Some(Ok(s)) => {
                    println!("{how:?}: {}", s.note);
                    doc.commit(s.tx).unwrap();
                }
                Some(Err(e)) => println!("{how:?}: {e}"),
                None => println!("{how:?}: nothing"),
            }
            println!("  -> {:?} at {:.3}", current(doc.model(), id), z(&doc));
            let axis = on_stack(doc.model(), id).unwrap().1.truncate();
            for n in fittings::drain_nodes(doc.model()) {
                if n.pos.truncate().distance(axis) < 0.01 {
                    let parts: Vec<String> = n
                        .parts
                        .iter()
                        .map(|p| format!("{} {}", p.label, p.code))
                        .collect();
                    println!("  node {:.3}: {parts:?}", n.pos.z);
                }
            }
            for c in fittings::short_pieces(doc.model()) {
                println!("  short {c:?}");
            }
            if let Some(dir) = std::env::var_os("STACKJOIN_OUT") {
                let out = std::path::Path::new(&dir).join(format!("{how:?}.creabim"));
                creabim_store::save(&out, &doc).unwrap();
            }
        }
    }
}
