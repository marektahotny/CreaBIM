//! The long profiles of the water and sewer connections (George
//! 2026-12-14: "nemáme pozdĺžny profil prípojky vody", "aj pozdĺžny
//! profil kanalizačnej prípojky"), drawn as the office's samples draw
//! them (ZTI-08, "Pozdĺžny profil vodovodnej a kanalizačnej prípojky",
//! and praha-suchdol.cz, "Přípojky splaškové kanalizace"): the terrain,
//! the pipe and the shafts at 1:200/100 or so, and under them the rows
//! of the excavation's depth and level, the pipe bottom's depth and
//! level, the original terrain's level over the comparison plane, the
//! stationing, the pipe, its fall and its bedding.
//!
//! The heights: George enters how deep the public main's pipe bottom
//! lies under the ground ([`creabim_core::utility::UtilityLine::depth`],
//! on its line in the site plan); "treba dopočítať výšky": every level
//! of the profile is the model's height from ±0,000 plus the project's
//! ±0,000 above sea level (Bpv, [`creabim_core::project::ProjectInfo`]
//! `elevation`), the ground the drawn terrain's.
//!
//! - The water connection runs from the public main to the meter in the
//!   water meter shaft ([`creabim_services::servicepart`]): the pipes of
//!   the connection laid in the model, or, where it is only drawn as a
//!   line of the site plan, that line, its bottom at the main as deep as
//!   the main's and its end at the shaft's way in, in a straight grade.
//! - The sewer connection runs from the public sewer, the cesspit or the
//!   domestic treatment plant (ČOV) it ends in up to the first
//!   inspection chamber (Wavin Tegra) or, without one, up to the house's
//!   outer wall (George 2026-12-15): the KG pipes laid in the
//!   model; a short stretch on to the public sewer's line, where the pipe
//!   stops short of it, goes on in the grade of its first pipe.

use crate::beddingdetail::{self, Kind, BED};
use crate::cesspitdetail::{Pen2, ABOVE, CUT, EDGE, HEAD, TEXT, THIN, TITLE};
use crate::paper::Anchor;
use crate::plan::{PlanItem, PlanView};
use creabim_core::mep::Pipe;
use creabim_core::objects::{base_z, type_of};
use creabim_core::utility::{NetFamily, NetState, UtilityLine};
use creabim_core::words::tr;
use creabim_core::{Element, ElementId, ElementKind, LineLook, LinePen, LineType, Model};
use creabim_core::{ScheduleCategory, View};
use creabim_services::servicecheck::ground;
use creabim_services::servicepart::{self, ServicePart};
use glam::{DVec2, DVec3};

/// How near two pipes' ends are to be joined, m.
const JOIN: f64 = 0.03;
/// How far from the shaft's way in the connection's line may end, m.
const NEAR_SHAFT: f64 = 3.0;
/// How far from the pipe's end the public main's line may run, m.
const NEAR_MAIN: f64 = 5.0;
/// A run steeper than this goes up into the house, not along the trench.
const STEEP: f64 = 0.5;
/// The terrain is read this often along the profile, m.
const STEP: f64 = 0.5;

const TERRAIN: crate::plan::Pen = crate::plan::Pen::Drafted(LineLook {
    pen: LinePen::Thin,
    kind: LineType::DashDot,
});

/// Which connection.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Net {
    Water,
    Sewer,
}

/// A break of the profile: how far along it, m, where in plan and its
/// pipe's axis, m from ±0,000.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Station {
    pub s: f64,
    pub at: DVec2,
    pub axis: f64,
}

/// A stretch's pipe: its label, outer and inner diameter, m.
#[derive(Clone, Debug, PartialEq)]
pub struct Stretch {
    pub label: String,
    pub od: f64,
    pub id: f64,
}

/// The shaft at the profile's end: its bottom and top, m from ±0,000,
/// its width along the profile, m, and its mark.
#[derive(Clone, Debug, PartialEq)]
pub struct Shaft {
    pub bottom: f64,
    pub top: f64,
    pub width: f64,
    pub mark: String,
}

/// One connection's long profile, from the public main.
#[derive(Clone, Debug, PartialEq)]
pub struct Profile {
    pub net: Net,
    pub stations: Vec<Station>,
    /// One per stretch between two stations.
    pub stretches: Vec<Stretch>,
    /// The public main's pipe bottom, m from ±0,000, and its depth, m.
    pub main: Option<(f64, f64)>,
    pub shaft: Option<Shaft>,
    /// The tank the sewer connection ends in at its start, a cesspit or a
    /// domestic wastewater treatment plant (George 2026-12-15: "od
    /// kanalizačnej šachty po verejnú kanalizáciu, alebo po žumpu,
    /// prípadne po ČOV"); none ends in the public main.
    pub tank: Option<Shaft>,
    /// What the designer should know, as UI text.
    pub notes: Vec<String>,
    /// Its heights could not be worked out (the main's depth missing).
    pub unknown: bool,
}

impl Profile {
    pub fn length(&self) -> f64 {
        self.stations.last().map_or(0.0, |s| s.s)
    }

    /// The ground at a station, m from ±0,000.
    pub fn ground(&self, model: &Model, at: DVec2) -> f64 {
        ground(model, at).unwrap_or(0.0)
    }

    /// The pipe's bottom inside (its invert) at station `i`, m from ±0.
    pub fn invert(&self, i: usize) -> f64 {
        self.stations[i].axis - self.stretch_at(i).id / 2.0
    }

    /// The excavation's bottom at station `i`: under the pipe's outside
    /// and its sand bed, m from ±0.
    pub fn dig(&self, i: usize) -> f64 {
        self.stations[i].axis - self.stretch_at(i).od / 2.0 - BED
    }

    fn stretch_at(&self, i: usize) -> &Stretch {
        let n = self.stretches.len();
        &self.stretches[i.min(n.saturating_sub(1))]
    }
}

fn elev(model: &Model, level: ElementId) -> f64 {
    model.level(level).map_or(0.0, |l| l.elevation)
}

fn bpv_base(model: &Model) -> f64 {
    model.project_info().map_or(0.0, |(_, i)| i.elevation)
}

/// Metres to two places with a decimal comma: "185,75".
fn m2(v: f64) -> String {
    format!("{v:.2}").replace('.', ",")
}

/// The network lines of the site plan, their points in plan.
pub(crate) fn lines(model: &Model) -> Vec<(UtilityLine, Vec<DVec2>)> {
    model
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::Sketch(s) => {
                let net = s.net.clone()?;
                let pts: Vec<DVec2> = s.model_points().iter().map(|p| p.truncate()).collect();
                (pts.len() >= 2).then_some((net, pts))
            }
            _ => None,
        })
        .collect()
}

/// The nearest point of polyline `pts` to `p` and how far it is.
pub(crate) fn nearest(pts: &[DVec2], p: DVec2) -> (DVec2, f64) {
    let mut best = (pts[0], f64::INFINITY);
    for w in pts.windows(2) {
        let (a, b) = (w[0], w[1]);
        let ab = b - a;
        let t = if ab.length_squared() < 1e-12 {
            0.0
        } else {
            ((p - a).dot(ab) / ab.length_squared()).clamp(0.0, 1.0)
        };
        let q = a + ab * t;
        let d = q.distance(p);
        if d < best.1 {
            best = (q, d);
        }
    }
    best
}

/// The depth entered on the public main of `family` nearest to `p`,
/// within [`NEAR_MAIN`]: the point on it and the depth.
fn main_near(model: &Model, p: DVec2, water: bool) -> Option<(DVec2, f64, Option<f64>)> {
    let fits = |n: &UtilityLine| {
        let f = n.kind.family();
        if water {
            f == NetFamily::Water
        } else {
            matches!(
                f,
                NetFamily::Foul | NetFamily::Storm | NetFamily::OtherSewer
            )
        }
    };
    lines(model)
        .into_iter()
        .filter(|(n, _)| fits(n) && n.state == NetState::Existing)
        .map(|(n, pts)| {
            let (q, d) = nearest(&pts, p);
            (q, d, n.depth)
        })
        .filter(|(_, d, _)| *d <= NEAR_MAIN)
        .min_by(|a, b| a.1.total_cmp(&b.1))
}

/// A pipe laid in the ground: its ends, m from ±0,000, and its stretch.
struct Run {
    ends: [DVec3; 2],
    stretch: Stretch,
}

fn run_of(model: &Model, p: &Pipe, label: String) -> Run {
    let z = DVec3::Z * elev(model, p.level);
    Run {
        ends: [p.start + z, p.end + z],
        stretch: Stretch {
            label,
            od: p.outer_mm / 1000.0,
            id: p.inner_mm / 1000.0,
        },
    }
}

/// Walk joined runs from `from`, picking at each joint the next by
/// `better`, while `go` lets it on: the points walked and the runs'
/// indices.
fn walk(
    runs: &[Run],
    from: DVec3,
    go: impl Fn(&Run, DVec3, DVec3) -> bool,
) -> (Vec<DVec3>, Vec<usize>) {
    let mut at = from;
    let mut pts = vec![from];
    let mut used: Vec<usize> = vec![];
    loop {
        let next = runs
            .iter()
            .enumerate()
            .filter(|(i, _)| !used.contains(i))
            .filter_map(|(i, r)| {
                let k = r.ends.iter().position(|e| e.distance(at) < JOIN)?;
                Some((i, r.ends[1 - k]))
            })
            // the biggest pipe, then the longest, goes on
            .max_by(|a, b| {
                let (ra, rb) = (&runs[a.0], &runs[b.0]);
                ra.stretch.od.total_cmp(&rb.stretch.od).then(
                    ra.ends[0]
                        .distance(ra.ends[1])
                        .total_cmp(&rb.ends[0].distance(rb.ends[1])),
                )
            });
        let Some((i, other)) = next else {
            break;
        };
        if !go(&runs[i], at, other) {
            break;
        }
        used.push(i);
        pts.push(other);
        at = other;
    }
    (pts, used)
}

/// Stations along points walked, m along in plan.
fn stations(pts: &[DVec3]) -> Vec<Station> {
    let mut s = 0.0;
    let mut out: Vec<Station> = vec![];
    for (i, p) in pts.iter().enumerate() {
        if i > 0 {
            s += p.truncate().distance(pts[i - 1].truncate());
        }
        out.push(Station {
            s,
            at: p.truncate(),
            axis: p.z,
        });
    }
    out
}

/// The water connection's profile, from the public main to the first
/// meter shaft's way in.
pub fn water(model: &Model) -> Option<Profile> {
    let meters = servicepart::meters(model);
    let m = meters.first()?;
    let shaft_el = model.get(m.shaft)?;
    let shaft = shaft_box(
        model,
        shaft_el,
        &tr("WATER METER ASSEMBLY IN THE WATER METER SHAFT"),
    );
    let parts = servicepart::parts(model);
    // the pipes of the connection laid in the model
    let mut runs: Vec<Run> = vec![];
    for e in model.iter() {
        let ElementKind::Pipe(p) = &e.kind else {
            continue;
        };
        if parts.get(&e.id) != Some(&ServicePart::Connection) {
            continue;
        }
        let label = beddingdetail_label(p).unwrap_or_else(|| e.name.clone());
        runs.push(run_of(model, p, label));
    }
    let mut notes = vec![];
    if !runs.is_empty() {
        let (pts, used) = walk(&runs, m.inlet, |_, _, _| true);
        if used.is_empty() {
            return None;
        }
        let mut pts = pts;
        pts.reverse();
        let mut stretches: Vec<Stretch> = used
            .iter()
            .rev()
            .map(|i| runs[*i].stretch.clone())
            .collect();
        stretches.dedup_by(|_, _| false);
        let st = stations(&pts);
        let main = main_near(model, st[0].at, true)
            .and_then(|(_, _, d)| d.map(|d| (ground(model, st[0].at).unwrap_or(0.0) - d, d)));
        let mut p = Profile {
            net: Net::Water,
            stations: st,
            stretches,
            main,
            shaft,
            tank: None,
            notes,
            unknown: false,
        };
        p.notes = water_checks(model, &p);
        return Some(p);
    }
    // only a line of the site plan: the connection, not the public main
    let (_, mut pts) = lines(model)
        .into_iter()
        .filter(|(n, _)| {
            n.kind.family() == NetFamily::Water
                && matches!(n.state, NetState::ExistingConnection | NetState::Proposed)
        })
        .filter_map(|(n, pts)| {
            let a = pts[0].distance(m.inlet.truncate());
            let b = pts[pts.len() - 1].distance(m.inlet.truncate());
            let mut pts = pts;
            if a < b {
                pts.reverse();
            }
            let d = a.min(b);
            (d <= NEAR_SHAFT).then_some((d, (n, pts)))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, x)| x)?;
    // it ends at the shaft's way in
    let last = *pts.last().unwrap();
    if last.distance(m.inlet.truncate()) > 0.05 {
        if last.distance(m.inlet.truncate()) < 0.6 {
            *pts.last_mut().unwrap() = m.inlet.truncate();
        } else {
            pts.push(m.inlet.truncate());
        }
    }
    // the pipe: the service pipe of PE the model lays in the ground
    let stretch = beddingdetail::kinds(model)
        .into_iter()
        .find(|k| k.0 == Kind::Water)
        .map(|(_, od, label)| {
            let id = water_inner(model, od).unwrap_or(od * 0.8);
            Stretch { label, od, id }
        })
        .unwrap_or(Stretch {
            label: "PE 100 32x3".into(),
            od: 0.032,
            id: 0.026,
        });
    let (main_pt, depth) = match main_near(model, pts[0], true) {
        Some((q, _, Some(d))) => (q, Some(d)),
        _ => (pts[0], None),
    };
    let _ = main_pt;
    let mut flat: Vec<DVec3> = pts.iter().map(|p| p.extend(m.inlet.z)).collect();
    let length: f64 = pts.windows(2).map(|w| w[0].distance(w[1])).sum();
    let (main, unknown) = match depth {
        Some(d) => {
            let bottom = ground(model, pts[0]).unwrap_or(0.0) - d;
            // the connection's bottom where it joins the main: the main's
            // (the office's sample), then a straight grade to the meter
            let start = bottom + stretch.id / 2.0;
            let mut s = 0.0;
            for (i, p) in flat.iter_mut().enumerate() {
                if i > 0 {
                    s += pts[i].distance(pts[i - 1]);
                }
                let t = if length > 1e-9 { s / length } else { 1.0 };
                p.z = start + (m.inlet.z - start) * t;
            }
            (Some((bottom, d)), false)
        }
        None => {
            notes.push(tr("The depth of the public water main is not entered: pick its line in the site plan and enter the depth of its pipe's bottom in Properties."));
            (None, true)
        }
    };
    let st = stations(&flat);
    let n = st.len() - 1;
    let mut p = Profile {
        net: Net::Water,
        stations: st,
        stretches: vec![stretch; n],
        main,
        shaft,
        tank: None,
        notes,
        unknown,
    };
    if !unknown {
        p.notes = water_checks(model, &p);
    }
    Some(p)
}

fn beddingdetail_label(p: &Pipe) -> Option<String> {
    let t = creabim_services::pipe_types::by_id(&p.pipe_type)?;
    let size = t.size_label(p.nominal_mm, p.height_mm);
    let short = t.short.clone().unwrap_or_else(|| t.material.clone());
    Some(format!("{short} {size}"))
}

/// The inner diameter of the model's water pipe in the ground `od` round.
fn water_inner(model: &Model, od: f64) -> Option<f64> {
    model.iter().find_map(|e| match &e.kind {
        ElementKind::Pipe(p) if (p.outer_mm / 1000.0 - od).abs() < 1e-6 && p.system == "SV" => {
            Some(p.inner_mm / 1000.0)
        }
        _ => None,
    })
}

/// TP BVS 07/2025 on the connection: frost-free 0,80 m over its top
/// (VI.2i), rising to the meter more than 3 ‰ (VI.2g).
fn water_checks(model: &Model, p: &Profile) -> Vec<String> {
    let mut out = vec![];
    let shallow = p.stations.iter().enumerate().any(|(i, s)| {
        let top = s.axis + p.stretch_at(i).od / 2.0;
        ground(model, s.at)
            .is_some_and(|g| g - top < creabim_services::servicecheck::LEAST_DEPTH - 1e-3)
    });
    if shallow {
        out.push(tr("The connection lies less than 0,80 m under the ground: TP BVS čl. VI.2i asks it frost-free, else insulated."));
    }
    let (a, b) = (p.stations[0], p.stations[p.stations.len() - 1]);
    if b.s > 1e-9 && (b.axis - a.axis) / b.s < creabim_services::servicecheck::LEAST_FALL - 1e-6 {
        out.push(tr(
            "The connection does not rise to the meter by more than 3 ‰ (TP BVS čl. VI.2g).",
        ));
    }
    out
}

/// A placed shaft's box: its bottom, top and width.
fn shaft_box(model: &Model, e: &Element, mark: &str) -> Option<Shaft> {
    let t = type_of(model, e)?;
    let z = base_z(model, e)?;
    let (lo, hi) = t.bounds();
    Some(Shaft {
        bottom: z + lo.z,
        top: z + hi.z,
        width: (hi.x - lo.x).min(hi.y - lo.y),
        mark: mark.to_string(),
    })
}

/// The inspection chambers placed: the element, its axis in plan and
/// radius, m.
pub(crate) fn chambers(model: &Model) -> Vec<(&Element, DVec2, f64)> {
    model
        .iter()
        .filter_map(|e| {
            let ElementKind::Object(o) = &e.kind else {
                return None;
            };
            let t = type_of(model, e)?;
            let key = t.catalogue.as_deref()?;
            if !key.contains("site-tegra-") {
                return None;
            }
            let (lo, hi) = t.bounds();
            // the chamber's body, not its stubs of pipe
            let r = ((hi.y - lo.y) / 2.0).max(0.2);
            Some((e, o.position, r))
        })
        .collect()
}

/// The sewer connection's profile, from the public sewer.
pub fn sewer(model: &Model) -> Option<Profile> {
    let mut runs: Vec<Run> = vec![];
    for e in model.iter() {
        let ElementKind::Pipe(p) = &e.kind else {
            continue;
        };
        let Some(label) = beddingdetail_label(p) else {
            continue;
        };
        let t = creabim_services::pipe_types::by_id(&p.pipe_type)?;
        let kg = t.id == "KG" || t.id.starts_with("KG ") || t.id.starts_with("KG-");
        if kg {
            runs.push(run_of(model, p, label));
        }
    }
    if runs.is_empty() {
        return None;
    }
    // the outfall: a free end in a cesspit or a treatment plant, or by
    // the public sewer; else the lowest end joined to no other pipe
    let free = |q: DVec3, me: usize| {
        !runs
            .iter()
            .enumerate()
            .any(|(j, r)| j != me && r.ends.iter().any(|e| e.distance(q) < JOIN))
    };
    let ends: Vec<DVec3> = runs
        .iter()
        .enumerate()
        .flat_map(|(i, r)| r.ends.iter().map(move |e| (i, *e)))
        .filter(|(i, e)| free(*e, *i))
        .map(|(_, e)| e)
        .collect();
    let tanks = tanks(model);
    let tank_at = |q: DVec3| {
        tanks
            .iter()
            .find(|t| creabim_core::polygon::contains(&t.2, q.truncate()))
    };
    let lowest = |a: &DVec3, b: &DVec3| a.z.total_cmp(&b.z);
    let outfall = ends
        .iter()
        .filter(|e| tank_at(**e).is_some())
        .min_by(|a, b| lowest(a, b))
        .or_else(|| {
            ends.iter()
                .filter(|e| main_near(model, e.truncate(), false).is_some())
                .min_by(|a, b| lowest(a, b))
        })
        .or_else(|| ends.iter().min_by(|a, b| lowest(a, b)))
        .copied()?;
    let tank = tank_at(outfall).and_then(|(e, mark, _)| shaft_box(model, e, mark));
    let rooms = chambers(model);
    let in_chamber = |q: DVec3| {
        rooms
            .iter()
            .find(|(_, c, r)| c.distance(q.truncate()) <= r + 0.35)
            .map(|(e, _, _)| *e)
    };
    // up to the first chamber or to where it turns up into the house
    let reached = std::cell::Cell::new(None::<ElementId>);
    let (mut pts, used) = walk(&runs, outfall, |_, a, b| {
        if reached.get().is_some() {
            return false;
        }
        let run = a.truncate().distance(b.truncate());
        if run < 0.05 || (b.z - a.z).abs() / run > STEEP {
            return false;
        }
        if let Some(e) = in_chamber(b) {
            reached.set(Some(e.id));
        }
        true
    });
    if used.is_empty() {
        return None;
    }
    let mut used = used;
    // without a chamber it starts at the house: cut where it goes in under
    // an outer wall (George 2026-12-15: "ak nie je kanalizačná šachta
    // potrebná, tak vtedy to pôjde od domu")
    if reached.get().is_none() {
        let walls = house_walls(model);
        if let Some((i, q)) = (0..pts.len() - 1)
            .find_map(|i| enters(&walls, pts[i].truncate(), pts[i + 1].truncate()).map(|t| (i, t)))
        {
            let cut = pts[i].lerp(pts[i + 1], q);
            if cut.truncate().distance(pts[i].truncate()) > 0.05 {
                pts.truncate(i + 1);
                pts.push(cut);
                used.truncate(i + 1);
            } else {
                pts.truncate(i + 1);
                used.truncate(i);
            }
        }
        if used.is_empty() {
            return None;
        }
    }
    let mut stretches: Vec<Stretch> = used.iter().map(|i| runs[*i].stretch.clone()).collect();
    let mut notes = vec![];
    // on to the public sewer, in the first pipe's grade
    let near = if tank.is_some() {
        None
    } else {
        main_near(model, outfall.truncate(), false)
    };
    let mut main = None;
    let mut unknown = false;
    match near {
        Some((q, d, depth)) => {
            if d > 0.05 {
                let first = pts[1];
                let run = outfall.truncate().distance(first.truncate()).max(1e-9);
                let grade = (first.z - outfall.z) / run;
                pts.insert(0, q.extend(outfall.z - grade * d));
                stretches.insert(0, stretches[0].clone());
                notes.push(
                    tr("The last {d} m on to the public sewer, not laid in the model, go on in the grade of its pipe.")
                        .replace("{d}", &m2(d)),
                );
            }
            match depth {
                Some(depth) => main = Some((ground(model, q).unwrap_or(0.0) - depth, depth)),
                None => notes.push(tr("The depth of the public sewer is not entered: pick its line in the site plan and enter the depth of its pipe's bottom in Properties.")),
            }
        }
        None if tank.is_some() => {}
        None => {
            unknown = false;
            notes.push(tr(
                "No public sewer, cesspit or treatment plant is at the pipe's end in the site plan.",
            ));
        }
    }
    let shaft = reached
        .get()
        .and_then(|id| model.get(id))
        .and_then(|e| shaft_box(model, e, "R.Š."));
    let st = stations(&pts);
    let mut p = Profile {
        net: Net::Sewer,
        stations: st,
        stretches,
        main,
        shaft,
        tank,
        notes,
        unknown,
    };
    if let Some((bottom, _)) = p.main {
        if p.invert(0) < bottom - 0.005 {
            p.notes.push(tr(
                "The connection's bottom lies under the public sewer's bottom where it joins it.",
            ));
        }
    }
    Some(p)
}

/// The tanks a sewer connection may end in: cesspits (KLARTEC) and
/// domestic wastewater treatment plants (an object named ČOV, none in the
/// catalogue yet): the element, its mark and its outline in plan, a
/// little wider for a pipe stopping at its wall.
fn tanks(model: &Model) -> Vec<(&Element, &'static str, Vec<DVec2>)> {
    model
        .iter()
        .filter_map(|e| {
            let ElementKind::Object(o) = &e.kind else {
                return None;
            };
            let t = type_of(model, e)?;
            let key = t.catalogue.as_deref().unwrap_or("");
            let mark = if creabim_core::catalogue::cesspit::is_cesspit(key) {
                "ŽUMPA"
            } else if is_wwtp(&e.name) {
                "ČOV"
            } else {
                return None;
            };
            let (lo, hi) = t.bounds();
            let m = 0.35;
            let (c, s) = (o.rotation.to_radians().cos(), o.rotation.to_radians().sin());
            let at = |x: f64, y: f64| o.position + DVec2::new(x * c - y * s, x * s + y * c);
            let poly = vec![
                at(lo.x - m, lo.y - m),
                at(hi.x + m, lo.y - m),
                at(hi.x + m, hi.y + m),
                at(lo.x - m, hi.y + m),
            ];
            Some((e, mark, poly))
        })
        .collect()
}

/// Does a name say a domestic wastewater treatment plant (ČOV)?
fn is_wwtp(name: &str) -> bool {
    let n = name.to_lowercase();
    n.split(|c: char| !c.is_alphanumeric())
        .any(|w| w == "čov" || w == "cov" || w == "dčov")
        || n.contains("čistiar")
        || n.contains("cistiar")
        || n.contains("treatment plant")
}

/// The house's outer walls in plan, each as its outline.
fn house_walls(model: &Model) -> Vec<Vec<DVec2>> {
    let mut out = vec![];
    for (l, _) in model.levels() {
        for id in crate::sitefoot::outer_walls(model, l.id) {
            let Some(ElementKind::Wall(w)) = model.get(id).map(|e| &e.kind) else {
                continue;
            };
            let n = w.direction().perp() * (w.thickness / 2.0);
            out.push(vec![w.start + n, w.end + n, w.end - n, w.start - n]);
        }
    }
    out
}

/// How far along `a`→`b` it first enters one of `walls`, 0 to 1.
fn enters(walls: &[Vec<DVec2>], a: DVec2, b: DVec2) -> Option<f64> {
    let mut best: Option<f64> = None;
    for w in walls {
        if creabim_core::polygon::contains(w, a) {
            return Some(0.0);
        }
        for k in 0..w.len() {
            let (c, d) = (w[k], w[(k + 1) % w.len()]);
            let (r, e) = (b - a, d - c);
            let den = r.perp_dot(e);
            if den.abs() < 1e-12 {
                continue;
            }
            let t = (c - a).perp_dot(e) / den;
            let u = (c - a).perp_dot(r) / den;
            if (0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u) {
                best = Some(best.map_or(t, |x: f64| x.min(t)));
            }
        }
    }
    best
}

/// The profiles the model has: water, then sewer.
pub fn profiles(model: &Model) -> Vec<Profile> {
    [water(model), sewer(model)].into_iter().flatten().collect()
}

/// Is `v` the drawing of the connections' long profiles?
pub fn is_drawing(v: &View) -> bool {
    matches!(v.kind, creabim_core::ViewKind::Schedule { category, .. }
        if category == ScheduleCategory::ConnectionProfile)
}

/// The drawing made already, if any.
pub fn view(model: &Model) -> Option<ElementId> {
    model
        .iter()
        .find(|e| matches!(&e.kind, ElementKind::View(v) if is_drawing(v)))
        .map(|e| e.id)
}

/// A new drawing of the long profiles; none when the model has no
/// connection to profile.
pub fn new_view(model: &Model) -> Option<Element> {
    if profiles(model).is_empty() {
        return None;
    }
    let mut v = View::schedule(ScheduleCategory::ConnectionProfile);
    v.scale = 100.0;
    v.sheet_title.hidden = true;
    Some(Element::new(
        tr("Long profiles of the connections"),
        ElementKind::View(v),
    ))
}

/// The profiles' stations as a table (for the exports).
pub fn schedule(model: &Model) -> crate::schedule::Schedule {
    use crate::schedule::{Column, Row, Schedule};
    let col = |title: &'static str, width: f64, numeric: bool| Column {
        title,
        field: None,
        width,
        numeric,
        align: None,
    };
    let id = view(model).unwrap_or_default();
    let base = bpv_base(model);
    let mut rows: Vec<Row> = vec![];
    for p in profiles(model) {
        if p.unknown {
            continue;
        }
        for (i, s) in p.stations.iter().enumerate() {
            let g = p.ground(model, s.at);
            rows.push(Row {
                id,
                cells: vec![
                    tr(match p.net {
                        Net::Water => "Water connection",
                        Net::Sewer => "Sewer connection",
                    }),
                    m2(s.s),
                    m2(base + g),
                    m2(base + p.invert(i)),
                    m2(g - p.invert(i)),
                    m2(base + p.dig(i)),
                    m2(g - p.dig(i)),
                ],
                group: false,
            });
        }
    }
    Schedule {
        category: ScheduleCategory::ConnectionProfile,
        columns: vec![
            col("Service connection", 34.0, false),
            col("Station, m", 16.0, true),
            col("Original terrain", 18.0, true),
            col("Pipe bottom level", 18.0, true),
            col("Pipe bottom depth", 18.0, true),
            col("Excavation level", 18.0, true),
            col("Excavation depth", 18.0, true),
        ],
        listed: rows.len(),
        rows,
        totals: vec![],
        above_totals: vec![],
    }
}

/// Text turned upright, reading upwards from `at` (its first letter's
/// left end, mid-height).
fn upright(p: &mut Pen2, at: DVec2, text: &str, size: f64) {
    p.items.push(PlanItem::Annotation {
        id: p.id,
        item: Box::new(crate::annotation::Annotation {
            shape: crate::annotation::Shape::Note {
                at,
                leader: None,
                elbow: None,
                angle: std::f64::consts::FRAC_PI_2,
            },
            text: text.to_string(),
            look: crate::annotation::TextLook {
                size,
                ..Default::default()
            },
            mm: 1.0,
        }),
    });
}

/// The horizontal scale: the smallest of the usual ones that keeps the
/// profile within 300 mm; the heights twice as large.
fn scales(length: f64) -> (f64, f64) {
    let h = [50.0, 100.0, 200.0, 250.0, 500.0, 1000.0, 2000.0]
        .into_iter()
        .find(|h| length * 1000.0 / h <= 300.0)
        .unwrap_or(5000.0);
    (h, h / 2.0)
}

/// The drawing of view `view` in paper millimetres, its top left corner
/// at the origin.
pub fn drawing(view: ElementId, model: &Model) -> PlanView {
    let mut items = vec![];
    let mut p = Pen2 {
        items: &mut items,
        id: view,
    };
    let all = profiles(model);
    if all.is_empty() {
        p.text(
            DVec2::ZERO,
            &tr("The model has no water meter shaft and no sewer pipe of KG in the ground to profile."),
            TEXT,
            Anchor::Start,
        );
        return PlanView { items };
    }
    let mut x = 0.0;
    let mut bottom: f64 = 0.0;
    for pr in &all {
        let (w, b) = profile(&mut p, model, pr, x);
        x += w + 25.0;
        bottom = bottom.min(b);
    }
    // under them all
    let base = bpv_base(model);
    let mut y = bottom - 10.0;
    p.text(
        DVec2::new(0.0, y),
        &tr(
            "THE LEVELS OF THE EXISTING UTILITY NETWORKS MUST BE CHECKED BEFORE THE WORKS START !!",
        ),
        HEAD,
        Anchor::Start,
    );
    y -= 7.0;
    p.text(
        DVec2::new(0.0, y),
        &format!(
            "±0,000 = {} m n. m. Bpv",
            format!("{base:.3}").replace('.', ",")
        ),
        HEAD,
        Anchor::Start,
    );
    PlanView { items }
}

/// One profile at `x0`: its title, header rows, the profile, the rows
/// of levels and the boxes of its pipe. Its width and lowest y, paper mm.
fn profile(p: &mut Pen2, model: &Model, pr: &Profile, x0: f64) -> (f64, f64) {
    let base = bpv_base(model);
    let info = model.project_info().map(|(_, i)| i.clone());
    let (hs, vs) = scales(pr.length());
    let kx = 1000.0 / hs;
    let kz = 1000.0 / vs;
    let label_w = 62.0;
    let gx = x0 + label_w;
    let len = pr.length() * kx;
    let width = label_w + len.max(60.0) + 10.0;
    let sx = |s: f64| gx + s * kx;
    // the title
    let title = match pr.net {
        Net::Water => tr("LONG PROFILE OF THE WATER CONNECTION"),
        Net::Sewer => tr("LONG PROFILE OF THE SEWER CONNECTION"),
    };
    p.text(DVec2::new(x0, 0.0), &title, TITLE, Anchor::Start);
    // the header rows: cadastre, parcels, surface, length
    let mut y = -12.0;
    let row_h = 6.0;
    let box_w = len.max(60.0);
    let cadastre = info
        .as_ref()
        .map(|i| i.cadastre.clone())
        .unwrap_or_default();
    let parcels = parcel_bands(model, pr, info.as_ref().map(|i| i.parcels.as_str()));
    let surface = surface_bands(model, pr);
    let mut head: Vec<(String, Vec<Band>, Anchor)> = vec![
        (
            tr("CADASTRE"),
            vec![(0.0, pr.length(), cadastre)],
            Anchor::Middle,
        ),
        (tr("PARCEL NUMBERS"), parcels, Anchor::Start),
        (tr("KIND OF SURFACE"), surface, Anchor::Middle),
    ];
    if pr.net == Net::Sewer {
        head.push((
            tr("DISTANCE OF THE SHAFTS"),
            vec![(0.0, pr.length(), m2(pr.length()))],
            Anchor::Start,
        ));
    }
    // a band's ends on the row: the profile's stations, stretched over
    // the row's least width
    let bx = |s: f64| gx + s / pr.length().max(1e-9) * box_w;
    for (label, bands, anchor) in &head {
        p.text(
            DVec2::new(x0, y - row_h / 2.0 - 1.0),
            label,
            TEXT,
            Anchor::Start,
        );
        for (a, b, value) in bands {
            let (xa, xb) = (bx(*a), bx(*b));
            p.rect(DVec2::new(xa, y - row_h), DVec2::new(xb, y), THIN);
            // too long for its piece even small: the kind without its
            // description
            let room = xb - xa - 3.0;
            let fits = |t: &str| t.chars().count() as f64 * 0.6 * fitting(t, room) <= room;
            let value = match value.split_once(" – ") {
                Some((kind, _)) if !fits(value) => kind.to_string(),
                _ => value.clone(),
            };
            let value = &value;
            let size = fitting(value, room);
            let (tx, anchor) = match anchor {
                Anchor::Middle => ((xa + xb) / 2.0, Anchor::Middle),
                _ if bands.len() > 1 => ((xa + xb) / 2.0, Anchor::Middle),
                _ => (xa + 1.5, Anchor::Start),
            };
            p.text(
                DVec2::new(tx, y - row_h / 2.0 - size * 0.4),
                value,
                size,
                anchor,
            );
        }
        y -= row_h;
    }
    if pr.net == Net::Sewer {
        y -= 5.0;
        p.text(
            DVec2::new(x0, y),
            &tr("MARKS OF THE SHAFTS"),
            TEXT,
            Anchor::Start,
        );
        let start = pr
            .tank
            .as_ref()
            .map_or_else(|| tr("SEWER"), |t| t.mark.clone());
        p.text(DVec2::new(gx, y), &start, TEXT, Anchor::Start);
        let end = pr
            .shaft
            .as_ref()
            .map_or_else(|| tr("HOUSE"), |s| s.mark.clone());
        p.text(DVec2::new(gx + box_w, y), &end, TEXT, Anchor::End);
    }
    y -= 9.0;
    p.text(
        DVec2::new(x0, y),
        &tr("LEGEND OF THE LINES"),
        TEXT,
        Anchor::Start,
    );
    y -= 5.0;
    p.text(
        DVec2::new(x0, y),
        &tr("ORIGINAL TERRAIN"),
        TEXT,
        Anchor::Start,
    );
    p.line(
        DVec2::new(x0 + 36.0, y + 1.0),
        DVec2::new(x0 + 56.0, y + 1.0),
        TERRAIN,
    );
    y -= 7.0;
    p.text(
        DVec2::new(x0, y),
        &format!("{} 1:{}/{}", tr("SCALE"), hs.round(), vs.round()),
        TEXT,
        Anchor::Start,
    );
    let top_of_graph = y - 4.0;
    if pr.unknown {
        let mut yy = top_of_graph - 6.0;
        for n in &pr.notes {
            p.text(DVec2::new(x0, yy), n, TEXT, Anchor::Start);
            yy -= 5.0;
        }
        return (width, yy);
    }
    // the heights the graph spans, m from ±0
    let n = pr.stations.len();
    let grounds: Vec<f64> = pr.stations.iter().map(|s| pr.ground(model, s.at)).collect();
    let mut lo = (0..n).map(|i| pr.dig(i)).fold(f64::INFINITY, f64::min);
    if let Some((b, _)) = pr.main {
        lo = lo.min(b - 0.1);
    }
    for s in pr.shaft.iter().chain(pr.tank.iter()) {
        lo = lo.min(s.bottom);
    }
    let mut hi = grounds.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    for s in pr.shaft.iter().chain(pr.tank.iter()) {
        hi = hi.max(s.top);
    }
    // the comparison plane: whole metres, half a metre under the lowest
    let datum = ((base + lo) - 0.5).floor();
    // the graph over the rows; labels written upright over the ground
    let rows: [&str; 5] = [
        "EXCAVATION DEPTH",
        "EXCAVATION LEVEL",
        "PIPE BOTTOM DEPTH",
        "PIPE BOTTOM LEVEL",
        "ORIGINAL TERRAIN LEVEL",
    ];
    let rh = 12.0;
    // room over the ground for the words written upright at the ends
    let word = match (pr.net, pr.tank.as_ref().map(|t| t.mark.as_str())) {
        (Net::Water, _) => tr("CONNECT TO THE PUBLIC WATER MAIN"),
        (Net::Sewer, Some("ŽUMPA")) => tr("INTO THE CESSPIT"),
        (Net::Sewer, Some(_)) => tr("INTO THE WASTEWATER TREATMENT PLANT"),
        (Net::Sewer, None) => tr("CONNECT TO THE PUBLIC SEWER"),
    };
    let end_word = pr
        .shaft
        .as_ref()
        .map_or_else(|| tr("TO THE HOUSE"), |s| s.mark.clone());
    let words = word.chars().count().max(end_word.chars().count()) as f64;
    let graph_h = (base + hi - datum) * kz + words * TEXT * 0.62 + 16.0;
    let datum_y = top_of_graph - graph_h - rows.len() as f64 * rh;
    let zy = |z: f64| datum_y + rows.len() as f64 * rh + (base + z - datum) * kz;
    let rows_top = datum_y + rows.len() as f64 * rh;
    // the terrain along it
    let mut terrain = vec![];
    for w in pr.stations.windows(2) {
        let (a, b) = (w[0], w[1]);
        let steps = ((b.s - a.s) / STEP).ceil().max(1.0) as usize;
        for k in 0..steps {
            let t = k as f64 / steps as f64;
            let at = a.at.lerp(b.at, t);
            terrain.push(DVec2::new(
                sx(a.s + (b.s - a.s) * t),
                zy(pr.ground(model, at)),
            ));
        }
    }
    let last = pr.stations[n - 1];
    terrain.push(DVec2::new(sx(last.s), zy(grounds[n - 1])));
    p.lines(&terrain, TERRAIN);
    // the pipe: its outside, top and bottom (a water pipe one heavy line)
    for (i, w) in pr.stations.windows(2).enumerate() {
        let (a, b) = (w[0], w[1]);
        let st = &pr.stretches[i.min(pr.stretches.len() - 1)];
        match pr.net {
            Net::Water => p.line(
                DVec2::new(sx(a.s), zy(a.axis)),
                DVec2::new(sx(b.s), zy(b.axis)),
                CUT,
            ),
            Net::Sewer => {
                for d in [-st.od / 2.0, st.od / 2.0] {
                    p.line(
                        DVec2::new(sx(a.s), zy(a.axis + d)),
                        DVec2::new(sx(b.s), zy(b.axis + d)),
                        EDGE,
                    );
                }
            }
        }
    }
    // the public main: its pipe's section at its bottom, and the words
    let x_main = sx(0.0);
    if let Some((bottom, depth)) = pr.main {
        let r = 2.0;
        p.circle(DVec2::new(x_main, zy(bottom) + r), r, EDGE);
        p.text(
            DVec2::new(x_main - r - 1.5, zy(bottom) + r - 1.0),
            &format!(
                "{} {} ({} {})",
                tr("bottom"),
                m2(base + bottom),
                tr("depth"),
                m2(depth)
            ),
            2.0,
            Anchor::End,
        );
    }
    let g0 = zy(grounds[0]);
    p.line(
        DVec2::new(x_main, rows_top),
        DVec2::new(x_main, g0 + 8.0),
        THIN,
    );
    // the tank it runs into: its wall at the inlet, its top and bottom a
    // little way back, open where it goes on
    if let Some(t) = &pr.tank {
        let back = (t.width * kx).min(12.0);
        let (b, tp) = (zy(t.bottom), zy(t.top));
        p.lines(
            &[
                DVec2::new(x_main - back, tp),
                DVec2::new(x_main, tp),
                DVec2::new(x_main, b),
                DVec2::new(x_main - back, b),
            ],
            EDGE,
        );
        for y in [tp, b] {
            p.line(
                DVec2::new(x_main - back - 3.0, y),
                DVec2::new(x_main - back, y),
                ABOVE,
            );
        }
    }
    upright(p, DVec2::new(x_main - 2.0, g0 + 10.0), &word, TEXT);
    // the shaft at the end
    let x_end = sx(last.s);
    if let Some(s) = &pr.shaft {
        let w = (s.width * kx).max(1.5);
        let (a, b) = (
            DVec2::new(x_end, zy(s.bottom)),
            DVec2::new(x_end + w, zy(s.top)),
        );
        p.rect(a, b, EDGE);
        p.line(DVec2::new(x_end, rows_top), DVec2::new(x_end, a.y), THIN);
        upright(
            p,
            DVec2::new(x_end + w + 2.5, zy(s.top) + 2.0),
            &s.mark,
            TEXT,
        );
    } else {
        p.line(
            DVec2::new(x_end, rows_top),
            DVec2::new(x_end, zy(grounds[n - 1]) + 8.0),
            THIN,
        );
        upright(
            p,
            DVec2::new(x_end - 2.0, zy(grounds[n - 1]) + 10.0),
            &end_word,
            TEXT,
        );
    }
    // the stations' lines down through the rows, those in between too
    for s in &pr.stations[1..n - 1] {
        p.line(
            DVec2::new(sx(s.s), datum_y),
            DVec2::new(sx(s.s), zy(s.axis)),
            THIN,
        );
    }
    p.line(
        DVec2::new(x_main, datum_y),
        DVec2::new(x_main, rows_top),
        THIN,
    );
    p.line(
        DVec2::new(x_end, datum_y),
        DVec2::new(x_end, rows_top),
        THIN,
    );
    // the rows: labels left, the values upright at each station
    let labelled = spread(pr, kx);
    for (r, label) in rows.iter().enumerate() {
        let top = rows_top - r as f64 * rh;
        p.text(
            DVec2::new(x0, top - rh / 2.0 - 1.0),
            &tr(label),
            TEXT,
            Anchor::Start,
        );
        for &i in &labelled {
            let s = pr.stations[i];
            let g = grounds[i];
            let v = match r {
                0 => g - pr.dig(i),
                1 => base + pr.dig(i),
                2 => g - pr.invert(i),
                3 => base + pr.invert(i),
                _ => base + g,
            };
            upright(p, DVec2::new(sx(s.s) - 1.4, top - rh + 1.5), &m2(v), 2.2);
        }
    }
    // the comparison plane and the stationing
    p.line(
        DVec2::new(x0, datum_y),
        DVec2::new(sx(last.s) + 2.0, datum_y),
        EDGE,
    );
    p.text(
        DVec2::new(x0, datum_y - 4.0),
        &tr("COMPARISON PLANE"),
        TEXT,
        Anchor::Start,
    );
    p.text(
        DVec2::new(gx - 3.0, datum_y - 4.0),
        &format!("{datum:.2}").replace('.', ","),
        TEXT,
        Anchor::End,
    );
    let sy = datum_y - 14.0;
    p.text(
        DVec2::new(x0, sy + 2.0),
        &tr("STATIONING [m]"),
        TEXT,
        Anchor::Start,
    );
    for &i in &labelled {
        let s = pr.stations[i];
        p.line(
            DVec2::new(sx(s.s), datum_y),
            DVec2::new(sx(s.s), datum_y - 2.0),
            THIN,
        );
        upright(p, DVec2::new(sx(s.s) - 1.4, sy - 4.0), &m2(s.s), 2.2);
    }
    // the boxes: the pipe, its fall, its bedding
    let mut by = sy - 12.0;
    let bh = 6.5;
    let (l1, l2) = match pr.net {
        Net::Water => (tr("MATERIAL, PIPE, LENGTH"), tr("FALL ALONG THE LENGTH")),
        Net::Sewer => (
            tr("PIPE [mm]-MATERIAL-LENGTH [m]"),
            tr("GRADE [‰]-LENGTH [m]"),
        ),
    };
    // the pipe, by stretches of one size
    p.text(
        DVec2::new(x0, by - bh / 2.0 - 1.0),
        &l1,
        TEXT,
        Anchor::Start,
    );
    for (a, b, st) in groups(pr, |i| pr.stretches[i].label.clone()) {
        let (xa, xb) = (sx(pr.stations[a].s), sx(pr.stations[b].s));
        p.rect(DVec2::new(xa, by - bh), DVec2::new(xb, by), THIN);
        let label = &pr.stretches[st].label;
        let length = m2(pr.stations[b].s - pr.stations[a].s);
        let size = fitting(&format!("{label}   {length}"), xb - xa - 3.0);
        p.text(
            DVec2::new(xa + 1.5, by - bh / 2.0 - size / 2.0),
            label,
            size,
            Anchor::Start,
        );
        p.text(
            DVec2::new(xb - 1.5, by - bh / 2.0 - size / 2.0),
            &length,
            size,
            Anchor::End,
        );
    }
    by -= bh;
    // the fall, by stretches of one grade
    p.text(
        DVec2::new(x0, by - bh / 2.0 - 1.0),
        &l2,
        TEXT,
        Anchor::Start,
    );
    let grade = |i: usize| {
        let (a, b) = (pr.stations[i], pr.stations[i + 1]);
        if b.s - a.s < 1e-9 {
            0.0
        } else {
            (b.axis - a.axis) / (b.s - a.s)
        }
    };
    for (a, b) in grade_groups(pr, &grade) {
        let (xa, xb) = (sx(pr.stations[a].s), sx(pr.stations[b].s));
        let (sa, sb) = (pr.stations[a], pr.stations[b]);
        let g = if sb.s - sa.s < 1e-9 {
            0.0
        } else {
            (sb.axis - sa.axis) / (sb.s - sa.s)
        };
        p.rect(DVec2::new(xa, by - bh), DVec2::new(xb, by), THIN);
        let text = match pr.net {
            Net::Water => format!("{} %", format!("{:.2}", g.abs() * 100.0).replace('.', ",")),
            Net::Sewer => format!(
                "{}-{}",
                format!("{:.1}", g.abs() * 1000.0).replace('.', ","),
                m2(sb.s - sa.s)
            ),
        };
        // a text wider than its box written smaller
        let size = fitting(&text, xb - xa - 3.0);
        p.text(
            DVec2::new(xa + 1.5, by - bh / 2.0 - size / 2.0),
            &text,
            size,
            Anchor::Start,
        );
        // an arrow down the fall
        let mid = (xa + xb) / 2.0 + 8.0;
        let ay = by - bh / 2.0;
        let half = ((xb - xa) / 2.0 - 10.0).clamp(0.0, 8.0);
        if half > 2.0 {
            let (from, to) = if g >= 0.0 {
                (mid + half, mid - half)
            } else {
                (mid - half, mid + half)
            };
            p.line(DVec2::new(from, ay), DVec2::new(to, ay), THIN);
            let d = if to < from { 1.5 } else { -1.5 };
            p.line(DVec2::new(to, ay), DVec2::new(to + d, ay + 0.8), THIN);
            p.line(DVec2::new(to, ay), DVec2::new(to + d, ay - 0.8), THIN);
        }
    }
    by -= bh;
    // the bedding, as the drawing of the pipes in the ground
    p.text(
        DVec2::new(x0, by - bh / 2.0 - 1.0),
        &tr("PIPE BEDDING"),
        TEXT,
        Anchor::Start,
    );
    let (xa, xb) = (sx(0.0), sx(last.s).max(sx(0.0) + 60.0));
    p.rect(DVec2::new(xa, by - bh), DVec2::new(xb, by), THIN);
    let bed = match pr.net {
        Net::Water => tr("SAND BED 150 mm, SAND SURROUND 300 mm OVER THE PIPE + TRACING WIRE"),
        Net::Sewer => tr("SAND BED 150 mm, SAND SURROUND 300 mm OVER THE PIPE"),
    };
    p.text(
        DVec2::new(xa + 1.5, by - bh / 2.0 - 1.0),
        &bed,
        2.0,
        Anchor::Start,
    );
    by -= bh + 6.0;
    // what the designer should know
    for n in &pr.notes {
        p.text(DVec2::new(x0, by), &format!("– {n}"), TEXT, Anchor::Start);
        by -= 4.5;
    }
    (width, by)
}

/// The stations whose values are written: the ends always, the others
/// where they leave room (3,5 mm on paper).
fn spread(pr: &Profile, kx: f64) -> Vec<usize> {
    let n = pr.stations.len();
    let mut out: Vec<usize> = vec![0];
    for i in 1..n {
        let x = pr.stations[i].s * kx;
        let last = pr.stations[*out.last().unwrap()].s * kx;
        if x - last >= 3.5 {
            out.push(i);
        } else if i == n - 1 {
            // the end wins over the one before it
            if out.len() > 1 {
                out.pop();
            }
            out.push(i);
        }
    }
    out
}

/// The letters' height that fits `text` in `room` mm: the usual, or
/// smaller down to 1,4 mm.
fn fitting(text: &str, room: f64) -> f64 {
    let wide = text.chars().count() as f64 * 0.6;
    (room / wide.max(1.0)).clamp(1.4, TEXT)
}

/// Runs of stretches of one grade, within 1 ‰ of the run's first (the
/// pipes drawn by hand differ by a hair): first and last station.
fn grade_groups(pr: &Profile, grade: &dyn Fn(usize) -> f64) -> Vec<(usize, usize)> {
    let n = pr.stations.len().saturating_sub(1);
    let mut out: Vec<(usize, usize)> = vec![];
    let mut start: Option<usize> = None;
    for i in 0..n {
        // a drop (no length) joins the run it is in
        if pr.stations[i + 1].s - pr.stations[i].s < 1e-6 {
            continue;
        }
        match start {
            Some(a) if (grade(i) - grade(a)).abs() <= 0.001 => {}
            Some(a) => {
                out.push((a, i));
                start = Some(i);
            }
            None => start = Some(i),
        }
    }
    if let Some(a) = start {
        out.push((a, n));
    }
    out
}

/// Runs of stretches alike by `key`: first and last station and a
/// stretch of it.
fn groups(pr: &Profile, key: impl Fn(usize) -> String) -> Vec<(usize, usize, usize)> {
    let n = pr.stations.len().saturating_sub(1);
    let mut out: Vec<(usize, usize, usize)> = vec![];
    let mut start = 0;
    for i in 0..n {
        if i + 1 == n || key(i + 1) != key(start) {
            out.push((start, i + 1, start));
            start = i + 1;
        }
    }
    // a zero-length piece (a drop) is not a box of its own
    out.retain(|(a, b, _)| pr.stations[*b].s - pr.stations[*a].s > 1e-6);
    out
}

/// A piece of a row: from and to, m along the profile, and its text.
type Band = (f64, f64, String);

/// The point `s` m along the profile, in plan.
fn point_at(pr: &Profile, s: f64) -> DVec2 {
    for w in pr.stations.windows(2) {
        if s <= w[1].s + 1e-9 {
            let t = ((s - w[0].s) / (w[1].s - w[0].s).max(1e-9)).clamp(0.0, 1.0);
            return w[0].at.lerp(w[1].at, t);
        }
    }
    pr.stations.last().map_or(DVec2::ZERO, |st| st.at)
}

/// The profile cut into pieces by what `key` says along it: each piece's
/// start and end, m along, and its text; a change found to a centimetre.
fn bands(pr: &Profile, key: &dyn Fn(DVec2) -> String) -> Vec<Band> {
    let len = pr.length();
    let mut out: Vec<Band> = vec![];
    let steps = ((len / 0.1).ceil() as usize).max(1);
    let mut at = 0.0;
    let mut now = key(point_at(pr, 0.0));
    for k in 1..=steps {
        let s = len * k as f64 / steps as f64;
        let here = key(point_at(pr, s));
        if here != now {
            // where it changes, between the last step and this one
            let (mut lo, mut hi) = (len * (k - 1) as f64 / steps as f64, s);
            for _ in 0..12 {
                let mid = (lo + hi) / 2.0;
                if key(point_at(pr, mid)) == now {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
            out.push((at, hi, now));
            at = hi;
            now = here;
        }
    }
    out.push((at, len, now));
    // a sliver under 10 cm (a boundary drawn a hair off) goes to its
    // neighbour
    while out.len() > 1 {
        let Some(i) = out.iter().position(|(a, b, _)| b - a < 0.1) else {
            break;
        };
        if i > 0 {
            out[i - 1].1 = out[i].1;
        } else {
            out[1].0 = out[0].0;
        }
        out.remove(i);
        out.dedup_by(|b, a| {
            if a.2 == b.2 {
                a.1 = b.1;
                true
            } else {
                false
            }
        });
    }
    out
}

/// The parcels the route crosses, from the cadastre's map in the model
/// ([`crate::parcels`]); without a map, the parcels of the project's
/// information over its whole length.
fn parcel_bands(model: &Model, pr: &Profile, info: Option<&str>) -> Vec<Band> {
    let parcels = crate::parcels::of_model(model);
    let whole = || vec![(0.0, pr.length(), info.unwrap_or_default().to_string())];
    if parcels.is_empty() {
        return whole();
    }
    let key = |at: DVec2| {
        parcels
            .iter()
            .filter(|(_, ring)| creabim_core::polygon::contains(ring, at))
            .min_by(|a, b| {
                let area = |r: &[DVec2]| creabim_core::polygon::signed_area2(r).abs();
                area(&a.1).total_cmp(&area(&b.1))
            })
            .map(|(n, _)| n.clone())
            .unwrap_or_default()
    };
    let out = bands(pr, &key);
    if out.iter().all(|b| b.2.is_empty()) {
        return whole();
    }
    out
}

/// The surfaces outlined in the site plan ("Druh povrchu", George
/// 2026-12-15): each closed outline's polygon in plan and its text.
pub fn surface_areas(model: &Model) -> Vec<(Vec<DVec2>, String)> {
    model
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::Sketch(sk) => {
                let g = sk.surface.as_ref()?;
                let pts: Vec<DVec2> = sk
                    .outline()
                    .iter()
                    .map(|p| sk.plane.to_model(*p).truncate())
                    .collect();
                if !sk.closed || pts.len() < 3 {
                    return None;
                }
                let mut text = tr(g.kind.caps());
                if !g.note.trim().is_empty() {
                    text = format!("{text} – {}", g.note.trim().to_uppercase());
                }
                Some((pts, text))
            }
            _ => None,
        })
        .collect()
}

/// The surfaces the route crosses: the outlines of the kind of surface
/// drawn in the site plan, then the site's paved areas by name, else the
/// unpaved ground.
fn surface_bands(model: &Model, pr: &Profile) -> Vec<Band> {
    let outlined = surface_areas(model);
    let paved: Vec<(Vec<DVec2>, String)> = model
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::Site(s) => match &s.form {
                creabim_core::site::SiteForm::Area { boundary, .. } => {
                    Some((boundary.clone(), e.name.to_uppercase()))
                }
                _ => None,
            },
            _ => None,
        })
        .collect();
    let key = |at: DVec2| {
        outlined
            .iter()
            .chain(paved.iter())
            .find(|(poly, _)| creabim_core::polygon::contains(poly, at))
            .map_or_else(|| tr("UNPAVED GROUND"), |(_, t)| t.clone())
    };
    bands(pr, &key)
}

#[cfg(test)]
mod tests {
    use super::*;
    use creabim_core::utility::NetKind;
    use creabim_core::{Document, Sketch, Transaction, Workplane};

    fn pipe(level: ElementId, ty: &str, a: [f64; 3], b: [f64; 3], od: f64, id: f64) -> Element {
        Element::new(
            "Pipe",
            ElementKind::Pipe(Pipe {
                level,
                system: if ty == "KG" { "K".into() } else { "SV".into() },
                start: DVec3::from(a),
                end: DVec3::from(b),
                pipe_type: ty.into(),
                nominal_mm: if ty == "KG" { 150.0 } else { 32.0 },
                outer_mm: od,
                inner_mm: id,
                height_mm: None,
                insulation_mm: 0.0,
                insulation_set: false,
                mark: None,
                marks: Vec::new(),
                turn45: None,
                fits: vec![],
            }),
        )
    }

    fn net(kind: NetKind, state: NetState, pts: &[[f64; 2]], depth: Option<f64>) -> Element {
        let pts: Vec<DVec2> = pts.iter().map(|p| DVec2::from(*p)).collect();
        let mut sk = Sketch::polyline(None, Workplane::ground(0.0), pts, false);
        sk.net = Some(UtilityLine {
            kind,
            state,
            note: String::new(),
            depth,
        });
        Element::new("net", ElementKind::Sketch(sk))
    }

    fn doc() -> (Document, ElementId) {
        let doc = Document::from_model(creabim_core::sample::sample_house());
        let level = doc.model().levels().next().unwrap().0.id;
        (doc, level)
    }

    #[test]
    fn the_sewer_profile_takes_the_public_sewers_depth_and_the_kg_pipes_heights() {
        let (mut doc, l) = doc();
        let ground0 = ground(doc.model(), DVec2::new(-31.0, -30.0)).unwrap_or(0.0);
        // a KG DN 150 falling 2 % over 10 m, out at x = -30, far off the house
        let mut tx = Transaction::new("t");
        tx = tx.insert(pipe(
            l,
            "KG",
            [-20.0, -30.0, -1.0],
            [-30.0, -30.0, -1.2],
            160.0,
            150.6,
        ));
        // the public sewer 1 m on, its bottom 2,5 m under the ground
        tx = tx.insert(net(
            NetKind::FoulSewer,
            NetState::Existing,
            &[[-31.0, -40.0], [-31.0, -20.0]],
            Some(2.5),
        ));
        doc.commit(tx).unwrap();
        let m = doc.model();
        let p = sewer(m).unwrap();
        assert_eq!(p.stations.len(), 3, "{p:?}");
        // 1 m on in the pipe's grade: 2 cm lower
        assert!((p.stations[0].axis - (-1.2 - 0.02)).abs() < 1e-9, "{p:?}");
        assert!((p.length() - 11.0).abs() < 1e-9);
        let (bottom, depth) = p.main.unwrap();
        assert!((bottom - (ground0 - 2.5)).abs() < 1e-9 && (depth - 2.5).abs() < 1e-9);
        // its bottom: the axis less half the inside; the dig under the
        // outside and the bed
        assert!((p.invert(0) - (-1.22 - 0.0753)).abs() < 1e-9);
        assert!((p.dig(0) - (-1.22 - 0.08 - BED)).abs() < 1e-9);
        assert!(p.notes.iter().any(|n| n.contains("1,00")), "{:?}", p.notes);
        let d = drawing(ElementId::new(), m);
        assert!(d.items.len() > 30);
        assert!(schedule(m).rows.len() == 3);
    }

    #[test]
    fn the_sewer_profile_ends_in_the_cesspit_even_with_a_lower_free_end() {
        let (mut doc, l) = doc();
        // a cesspit KL AN 6 (2,7 m long) its wall by x = -30, the pipe ending
        // in it there
        let t = creabim_core::catalogue::cesspit::by_code("KL AN 6").unwrap();
        let c = creabim_core::catalogue::cesspit::cesspit(t, "B125");
        let (tx, _) =
            creabim_core::objects::place(doc.model(), &c, l, DVec2::new(-31.3, -30.0), 0.0);
        doc.commit(tx).unwrap();
        let mut tx = Transaction::new("t");
        tx = tx.insert(pipe(
            l,
            "KG",
            [-20.0, -30.0, -1.0],
            [-30.0, -30.0, -1.2],
            160.0,
            150.6,
        ));
        // a branch from the same joint ending lower, not in the tank
        tx = tx.insert(pipe(
            l,
            "KG",
            [-20.0, -30.0, -1.0],
            [-20.0, -24.0, -1.6],
            160.0,
            150.6,
        ));
        doc.commit(tx).unwrap();
        let p = sewer(doc.model()).unwrap();
        assert!(
            (p.stations[0].at - DVec2::new(-30.0, -30.0)).length() < 1e-9,
            "{p:?}"
        );
        assert_eq!(p.tank.as_ref().map(|t| t.mark.as_str()), Some("ŽUMPA"));
        assert!(p.main.is_none());
        // no word of a missing public sewer
        assert!(p.notes.is_empty(), "{:?}", p.notes);
    }

    #[test]
    fn the_rows_split_where_the_route_crosses_an_outlined_surface() {
        let (mut doc, l) = doc();
        let tx = Transaction::new("t").insert(pipe(
            l,
            "KG",
            [-20.0, -30.0, -1.0],
            [-30.0, -30.0, -1.2],
            160.0,
            150.6,
        ));
        // a green strip from x = -27 to -24 across the route
        let ring = vec![
            DVec2::new(-27.0, -35.0),
            DVec2::new(-24.0, -35.0),
            DVec2::new(-24.0, -25.0),
            DVec2::new(-27.0, -25.0),
        ];
        let mut sk = Sketch::polyline(None, Workplane::ground(0.0), ring, true);
        sk.surface = Some(creabim_core::utility::GroundSurface {
            kind: creabim_core::utility::SurfaceKind::GreenStrip,
            note: String::new(),
            fire_access: None,
            turning: None,
        });
        let tx = tx.insert(Element::new("surface", ElementKind::Sketch(sk)));
        doc.commit(tx).unwrap();
        let m = doc.model();
        let p = sewer(m).unwrap();
        // the route runs from x = -30: 3 m unpaved, 3 m green, 4 m unpaved
        let b = surface_bands(m, &p);
        assert_eq!(b.len(), 3, "{b:?}");
        assert!(
            (b[0].1 - 3.0).abs() < 0.01 && (b[1].1 - 6.0).abs() < 0.01,
            "{b:?}"
        );
        assert_eq!(b[1].2, "GREEN STRIP");
        assert_eq!(b[0].2, b[2].2);
    }

    #[test]
    fn a_sewer_without_a_chamber_starts_at_the_houses_outer_wall() {
        let walls = vec![vec![
            DVec2::new(0.0, -0.2),
            DVec2::new(10.0, -0.2),
            DVec2::new(10.0, 0.2),
            DVec2::new(0.0, 0.2),
        ]];
        // a pipe from outside at y = -5 running in under the wall
        let t = enters(&walls, DVec2::new(5.0, -5.0), DVec2::new(5.0, 5.0)).unwrap();
        assert!((t - 0.48).abs() < 1e-9, "{t}");
        assert!(enters(&walls, DVec2::new(5.0, -5.0), DVec2::new(5.0, -1.0)).is_none());
    }

    #[test]
    fn a_water_connection_drawn_as_a_line_gets_its_heights_from_the_mains_depth() {
        let (mut doc, l) = doc();
        let c = creabim_core::catalogue::site::water_meter_shaft();
        let (tx, _) =
            creabim_core::objects::place(doc.model(), &c, l, DVec2::new(-10.0, -25.0), 0.0);
        doc.commit(tx).unwrap();
        let inlet = servicepart::meters(doc.model())[0].inlet;
        let tx = Transaction::new("t").insert(net(
            NetKind::Water,
            NetState::ExistingConnection,
            &[[inlet.x, inlet.y], [inlet.x - 10.0, inlet.y]],
            None,
        ));
        doc.commit(tx).unwrap();
        // no depth yet: said so, no heights
        let p = water(doc.model()).unwrap();
        assert!(p.unknown && !p.notes.is_empty());
        let tx = Transaction::new("t").insert(net(
            NetKind::Water,
            NetState::Existing,
            &[[inlet.x - 10.0, -40.0], [inlet.x - 10.0, 0.0]],
            Some(1.6),
        ));
        doc.commit(tx).unwrap();
        let m = doc.model();
        let p = water(m).unwrap();
        assert!(!p.unknown);
        let g = ground(m, DVec2::new(inlet.x - 10.0, inlet.y)).unwrap_or(0.0);
        let (bottom, _) = p.main.unwrap();
        assert!((bottom - (g - 1.6)).abs() < 1e-9);
        // its bottom at the main the main's, its end the shaft's way in
        assert!((p.invert(0) - bottom).abs() < 1e-9);
        let last = p.stations.last().unwrap();
        assert!((last.axis - inlet.z).abs() < 1e-9);
        assert!((p.length() - 10.0).abs() < 1e-6);
        assert!(p.shaft.is_some());
        let d = drawing(ElementId::new(), m);
        assert!(d.items.len() > 30);
    }
}
