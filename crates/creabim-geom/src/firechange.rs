//! A change of a building by STN 73 0834 (Zmeny stavieb, + Z1, Z2),
//! which decree 94/2004 Z. z. § 98 (2) lets a change follow where the
//! building's fire safety was designed and built by 30. 9. 2000 and its
//! documentation finished by 31. 12. 1981 (George 2026-12-15: "veď ju
//! predsa máme").
//!
//! - The group of the change (2.1, 2.2): III where the load-bearing
//!   ceilings change over a share of the original floor area or an
//!   extension makes over a share of a fire zone (2.2.5), else II where
//!   the use changes (2.1.2), else I. The shares are worked out from the
//!   renovation states of the model (existing, demolished, new).
//! - Group II eases the fire safety grade (3.2.2), see
//!   [`crate::firegrade`].
//!
//! Every number is read from the private parameter table `change_0834`
//! (pbs/pbs-parametre.tsv); without it nothing is worked out.

use creabim_core::fireparams::{self, ParamTable};
use creabim_core::firesetup::{FireSetup, Regime};
use creabim_core::reno::{self, Reno};
use creabim_core::{ElementId, ElementKind, Model};
use glam::DVec2;

/// Single values of STN 73 0834: `ceilings_two` (2.2.5 aa), %),
/// `ceilings_other` (ab), %), `extension` (2.2.5 b), %), `room_area`
/// (2.2.1 d), m²), `opening_grow` (2.2.2 c), m), `keep_resistance`
/// (2.2.2 a), min), `escape_factor` (3.5.2), `occupancy_plus` (3.5.1,
/// %), `distance_pn` (3.6.1 c), kg/m²), `an_limit` (3.2.2 b)),
/// `reduce_iv`, `reduce_v_high_an`, `reduce_v_low_an` (3.2.2, grades).
pub const CHANGE_0834: &str = "change_0834";

/// The groups of a change (2.1.1).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Group {
    I,
    II,
    III,
}

impl Group {
    pub fn roman(self) -> &'static str {
        match self {
            Group::I => "I",
            Group::II => "II",
            Group::III => "III",
        }
    }
}

/// The share of the original floor area whose load-bearing ceilings the
/// change touches (2.2.5 a)).
#[derive(Clone, Debug, PartialEq)]
pub struct Ceilings {
    /// Changed (taken down, or new over the original building), m².
    pub changed: f64,
    /// The original floor area of all storeys, m².
    pub original: f64,
    /// The original storeys.
    pub storeys: usize,
    /// The limit for so many storeys, %.
    pub limit: f64,
}

impl Ceilings {
    pub fn percent(&self) -> f64 {
        if self.original > 0.0 {
            self.changed / self.original * 100.0
        } else {
            0.0
        }
    }
}

/// What the program found about the change.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Change {
    pub group: Option<Group>,
    /// Why, each a reason in words.
    pub reasons: Vec<String>,
    /// The model has renovation states to work from.
    pub reno: bool,
    pub ceilings: Option<Ceilings>,
    /// Zones made more than the limit by an extension: code, share %.
    pub extensions: Vec<(String, f64, f64)>,
    /// New doors and windows in outer walls that stand now (2.2.2 c)).
    pub new_openings: Vec<ElementId>,
    /// The built volume grows: a room outside the original building or
    /// a new slab on a storey that had none (3.6.1 a)).
    pub grows: bool,
    /// Rooms over the area 2.2.1 d) allows.
    pub large_rooms: Vec<(ElementId, f64)>,
    /// The table is missing.
    pub no_table: bool,
}

/// The table `change_0834`; the project's own, else the application's.
pub fn table(model: &Model) -> Option<&ParamTable> {
    crate::firerisk::table(model, CHANGE_0834)
}

/// A single value of the table.
pub fn value(model: &Model, key: &str) -> Option<f64> {
    fireparams::number(table(model)?.cell(key, "value"))
}

fn setup(model: &Model) -> FireSetup {
    model
        .project_info()
        .map(|p| p.1.fire_setup.clone())
        .unwrap_or_default()
}

/// Is the project a change by STN 73 0834?
pub fn applies(model: &Model) -> bool {
    setup(model).regime() == Regime::Change0834
}

thread_local! {
    static KEPT: std::cell::RefCell<Option<(u64, Option<Change>)>> =
        const { std::cell::RefCell::new(None) };
}

/// The group of a change by STN 73 0834; `None` for a project that is
/// not one. Kept by the model's revision: the grades ask it often.
pub fn change(model: &Model) -> Option<Change> {
    let rev = model.revision();
    if rev == 0 {
        return work(model);
    }
    KEPT.with(|k| {
        if let Some((r, c)) = &*k.borrow() {
            if *r == rev {
                return c.clone();
            }
        }
        let c = work(model);
        *k.borrow_mut() = Some((rev, c.clone()));
        c
    })
}

fn work(model: &Model) -> Option<Change> {
    let s = setup(model);
    if s.regime() != Regime::Change0834 {
        return None;
    }
    let mut c = Change {
        reno: reno::in_use(model),
        no_table: table(model).is_none(),
        ..Default::default()
    };
    if c.no_table {
        return Some(c);
    }
    let v = |k: &str| value(model, k);
    let footprint = original_footprint(model);
    // 2.2.5 a): the ceilings (not for a monument, 4.1.1)
    if c.reno && !s.monument {
        c.ceilings = ceilings(model, &footprint, v("ceilings_two"), v("ceilings_other"));
    }
    // 2.2.5 b): a zone made mostly by an extension
    if c.reno {
        if let Some(limit) = v("extension") {
            for z in crate::firezones::zones(model) {
                if z.area <= 0.0 || footprint.is_empty() {
                    continue;
                }
                let new: f64 = z
                    .rooms
                    .iter()
                    .filter_map(|&id| room_outside(model, id, &footprint))
                    .sum();
                let share = new / z.area * 100.0;
                if share > limit + 1e-9 {
                    c.extensions.push((z.code.clone(), share, limit));
                }
            }
        }
        c.new_openings = new_outer_openings(model);
        c.grows = grows(model, &footprint);
    }
    // 2.2.1 d): rooms over the area
    if let Some(limit) = v("room_area") {
        for e in model.iter() {
            if let ElementKind::Room(r) = &e.kind {
                if let Some(shape) = creabim_core::room::shape(model, e.id) {
                    let a = creabim_core::room::net_area(model, r, &shape);
                    if a > limit + 1e-9 {
                        c.large_rooms.push((e.id, a));
                    }
                }
            }
        }
    }
    let tr = creabim_core::words::tr;
    let n = |v: f64| format!("{v:.1}").replace('.', ",");
    let mut group = Group::I;
    if s.as_group3 {
        group = Group::III;
        c.reasons
            .push(tr("solved as group III by the designer's choice (2.2.3)"));
    }
    if let Some(ce) = c
        .ceilings
        .as_ref()
        .filter(|ce| ce.percent() > ce.limit + 1e-9)
    {
        group = Group::III;
        c.reasons.push(format!(
            "{} {} % > {} % (2.2.5 a))",
            tr("load-bearing ceilings changed"),
            n(ce.percent()),
            n(ce.limit)
        ));
    }
    for (code, share, limit) in &c.extensions {
        group = Group::III;
        c.reasons.push(format!(
            "{} {code}: {} {} % > {} % (2.2.5 b))",
            tr("fire zone"),
            tr("extension"),
            n(*share),
            n(*limit)
        ));
    }
    if group < Group::III && s.change_use {
        group = Group::II;
        c.reasons
            .push(tr("the use of the building changes (2.1.2)"));
    }
    if group == Group::I {
        c.reasons.push(tr(
            "no change of use and no ceilings or extension over the limits: group I if the conditions of 2.2.2 are met, else group II (2.2.3)",
        ));
    }
    c.group = Some(group);
    Some(c)
}

/// The outlines of what stands now and stays or goes: the original
/// building's slabs (any storey).
fn original_footprint(model: &Model) -> Vec<Vec<DVec2>> {
    model
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::Slab(s)
                if matches!(e.reno, Some(Reno::Existing | Reno::Demolished))
                    && s.boundary.len() >= 3 =>
            {
                Some(s.boundary.clone())
            }
            _ => None,
        })
        .collect()
}

fn area(poly: &[DVec2]) -> f64 {
    creabim_core::polygon::signed_area2(poly).abs() / 2.0
}

fn centre(poly: &[DVec2]) -> DVec2 {
    let n = poly.len().max(1) as f64;
    poly.iter().copied().sum::<DVec2>() / n
}

fn inside(footprint: &[Vec<DVec2>], p: DVec2) -> bool {
    footprint
        .iter()
        .any(|f| creabim_core::polygon::contains(f, p))
}

/// A room's area where it stands outside the original building (an
/// extension); none where it stands inside.
fn room_outside(model: &Model, id: ElementId, footprint: &[Vec<DVec2>]) -> Option<f64> {
    let ElementKind::Room(r) = &model.get(id)?.kind else {
        return None;
    };
    let shape = creabim_core::room::shape(model, id)?;
    (!inside(footprint, centre(&shape.outline)))
        .then(|| creabim_core::room::net_area(model, r, &shape))
}

/// 2.2.5 a) by the renovation states: per storey the larger of the
/// ceilings taken down and the new ceilings over the original building
/// (a ceiling replaced counts once, a new storey on top counts), against
/// the original floor area of all storeys (note 3: the sum of the floor
/// areas of all storeys). A ceiling is a floor slab above the lowest
/// storey.
fn ceilings(
    model: &Model,
    footprint: &[Vec<DVec2>],
    two: Option<f64>,
    other: Option<f64>,
) -> Option<Ceilings> {
    use std::collections::BTreeMap;
    let lowest = model
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::Level(l) => Some(l.elevation),
            _ => None,
        })
        .fold(f64::INFINITY, f64::min);
    let mut original = 0.0;
    let mut levels: BTreeMap<ElementId, (f64, f64)> = BTreeMap::new();
    let mut storeys: Vec<ElementId> = vec![];
    for e in model.iter() {
        let ElementKind::Slab(s) = &e.kind else {
            continue;
        };
        if s.boundary.len() < 3 {
            continue;
        }
        let a = area(&s.boundary);
        let state = reno::state(e);
        if state != Reno::New {
            original += a;
            if !storeys.contains(&s.level) {
                storeys.push(s.level);
            }
        }
        let elevation = model.level(s.level).map_or(lowest, |l| l.elevation);
        let ceiling = creabim_core::slab::kind_of(model, s) == creabim_core::SlabKind::Floor
            && elevation > lowest + 1e-6;
        if !ceiling {
            continue;
        }
        let l = levels.entry(s.level).or_default();
        match state {
            Reno::Demolished => l.0 += a,
            Reno::New if inside(footprint, centre(&s.boundary)) => l.1 += a,
            _ => {}
        }
    }
    if original <= 0.0 {
        return None;
    }
    let limit = if storeys.len() <= 2 { two? } else { other? };
    Some(Ceilings {
        changed: levels.values().map(|(d, n)| d.max(*n)).sum::<f64>() + 0.0,
        original,
        storeys: storeys.len(),
        limit,
    })
}

/// 3.6.1 a): a room outside the original building, or a new slab on a
/// storey with no original one (a storey added on top).
fn grows(model: &Model, footprint: &[Vec<DVec2>]) -> bool {
    if footprint.is_empty() {
        return false;
    }
    let mut old_levels: Vec<ElementId> = vec![];
    for e in model.iter() {
        if let ElementKind::Slab(s) = &e.kind {
            if reno::state(e) != Reno::New {
                old_levels.push(s.level);
            }
        }
    }
    model.iter().any(|e| match &e.kind {
        ElementKind::Room(_) => room_outside(model, e.id, footprint).is_some(),
        ElementKind::Slab(s) => reno::state(e) == Reno::New && !old_levels.contains(&s.level),
        _ => false,
    })
}

/// New doors and windows in outer walls that stand now (2.2.2 c)).
fn new_outer_openings(model: &Model) -> Vec<ElementId> {
    let outer: Vec<ElementId> = crate::firezones::outer_walls(model)
        .iter()
        .map(|w| w.id)
        .collect();
    reno::new_holes(model)
        .into_iter()
        .filter(|&id| match model.get(id).map(|e| &e.kind) {
            Some(ElementKind::Opening(o)) => outer.contains(&o.host),
            _ => false,
        })
        .collect()
}

/// The grade a zone of group II may have by 3.2.2: the grade by the
/// rules for a new building eased by the table's steps; `an` the zone's
/// factor of the random load. The grade itself where the change is not
/// group II, or the table lacks a step.
pub fn eased(model: &Model, grade: u32, an: f64) -> u32 {
    let Some(c) = change(model) else {
        return grade;
    };
    if c.group != Some(Group::II) {
        return grade;
    }
    let v = |k: &str| value(model, k);
    let step = match grade {
        4 => v("reduce_iv"),
        5 => match v("an_limit") {
            Some(lim) if an > lim + 1e-9 => v("reduce_v_high_an"),
            Some(_) => v("reduce_v_low_an"),
            None => None,
        },
        _ => None,
    };
    let step = step.map_or(0, |s| s.round().max(0.0) as u32);
    grade.saturating_sub(step).max(1)
}
