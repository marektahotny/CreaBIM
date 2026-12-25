//! Which part of the water pipe in the ground a pipe is (TP BVS, a.s.,
//! 07/2025, čl. I.3 and I.9; George 2026-11-29: "BVS má podmienky pre
//! prípojky, čiže od verejného vodovodu po vodomernú šachtu"):
//!
//! - the water service connection ("vodovodná prípojka", VP): from the
//!   public main up to the meter; the water company's conditions hold
//!   for it;
//! - the owner's site pipe ("vnútorný areálový rozvod"): behind the meter
//!   in the direction of flow, from the meter shaft to the house; the
//!   company's conditions do not hold for it.
//!
//! The meter stands in the water meter shaft (the catalogue's
//! `starter/site-water-meter-shaft`), so the pipes in the ground are split where
//! they end in a shaft: the runs joined to the house behind it (to a pipe
//! not laid in the ground, or under the house's slab) are the site pipe,
//! the others the connection. Without a shaft the meter is in the house
//! and every pipe in the ground up to it is the connection; with a shaft,
//! a run in the ground that does not reach it is the site pipe (a garden
//! pipe from the house).

use crate::pipe_types;
use creabim_core::objects::type_of;
use creabim_core::{ElementId, ElementKind, Model};
use glam::{DVec2, DVec3};
use std::collections::HashMap;

/// The catalogue object of the water meter shaft.
pub const SHAFT: &str = "starter/site-water-meter-shaft";

/// How near two pipes' ends are to be joined, m.
const JOIN: f64 = 0.02;
/// How near a pipe's end is to a shaft's connection, m.
const REACH: f64 = 0.03;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ServicePart {
    /// Vodovodná prípojka: the public main to the meter.
    Connection,
    /// Vnútorný areálový rozvod: the meter to the house.
    Site,
}

impl ServicePart {
    /// Its name as English UI text (translated by `tr`).
    pub fn name(self) -> &'static str {
        match self {
            ServicePart::Connection => "water service connection",
            ServicePart::Site => "site water pipe behind the meter",
        }
    }
}

fn elev(model: &Model, level: ElementId) -> f64 {
    model.level(level).map_or(0.0, |l| l.elevation)
}

/// The plan outlines of the water meter shafts placed.
pub fn shafts(model: &Model) -> Vec<Vec<DVec2>> {
    model
        .iter()
        .filter_map(|e| {
            let ElementKind::Object(o) = &e.kind else {
                return None;
            };
            let t = type_of(model, e)?;
            // one meter or two (`…-shaft-2`)
            if !t.catalogue.as_deref().is_some_and(|c| c.starts_with(SHAFT)) {
                return None;
            }
            let (lo, hi) = t.bounds();
            let (s, c) = o.rotation.to_radians().sin_cos();
            Some(
                [
                    DVec2::new(lo.x, lo.y),
                    DVec2::new(hi.x, lo.y),
                    DVec2::new(hi.x, hi.y),
                    DVec2::new(lo.x, hi.y),
                ]
                .iter()
                .map(|p| o.position + DVec2::new(p.x * c - p.y * s, p.x * s + p.y * c))
                .collect(),
            )
        })
        .collect()
}

/// A water meter shaft's way in (from the public main) and ways out (one
/// per meter, to the site pipes), where pipes join it, m.
#[derive(Clone, Debug, PartialEq)]
pub struct Meters {
    pub shaft: ElementId,
    /// Its name as English UI text: "water meter".
    pub name: String,
    pub inlet: DVec3,
    pub outlets: Vec<DVec3>,
}

/// The meter shafts placed and their connections: the service pipe comes
/// in through one side wall, the site pipes leave through the other
/// (`creabim_core::catalogue::site`).
pub fn meters(model: &Model) -> Vec<Meters> {
    model
        .iter()
        .filter_map(|e| {
            let ElementKind::Object(o) = &e.kind else {
                return None;
            };
            let t = type_of(model, e)?;
            if !t.catalogue.as_deref().is_some_and(|c| c.starts_with(SHAFT)) {
                return None;
            }
            let local = creabim_core::fixture::part_connectors(t);
            let world = creabim_core::fixture::connectors(model, e);
            let floor = elev(model, o.level);
            let mut inlet = None;
            let mut outlets = vec![];
            for (l, w) in local.iter().zip(&world) {
                let at = w.at + DVec3::Z * floor;
                if l.at.x < 0.0 {
                    inlet = Some(at);
                } else {
                    outlets.push(at);
                }
            }
            // the lower way out first: the first meter's
            outlets.sort_by(|a, b| a.z.total_cmp(&b.z));
            Some(Meters {
                shaft: e.id,
                name: "water meter".into(),
                inlet: inlet?,
                outlets,
            })
        })
        .collect()
}

/// Whether a slab over height `z` covers `p`.
fn under_slab(model: &Model, p: DVec2, z: f64) -> bool {
    model.iter().any(|e| match &e.kind {
        ElementKind::Slab(s) => {
            s.top(elev(model, s.level)) > z && creabim_core::polygon::contains(&s.outline(), p)
        }
        _ => false,
    })
}

fn find(parent: &mut [usize], i: usize) -> usize {
    let mut r = i;
    while parent[r] != r {
        r = parent[r];
    }
    let mut i = i;
    while parent[i] != r {
        let next = parent[i];
        parent[i] = r;
        i = next;
    }
    r
}

/// The part of every cold water pipe laid in the ground.
pub fn parts(model: &Model) -> HashMap<ElementId, ServicePart> {
    // (id, ends absolute) of the water pipes in the ground, and the ends
    // of the other water pipes
    let mut ground: Vec<(ElementId, [DVec3; 2])> = vec![];
    let mut others: Vec<DVec3> = vec![];
    for e in model.iter() {
        let ElementKind::Pipe(p) = &e.kind else {
            continue;
        };
        if p.system != "SV" {
            continue;
        }
        let z = DVec3::Z * elev(model, p.level);
        let ends = [p.start + z, p.end + z];
        if pipe_types::by_id(&p.pipe_type).is_some_and(|t| t.in_ground) {
            ground.push((e.id, ends));
        } else {
            others.extend(ends);
        }
    }
    let mut out = HashMap::new();
    if ground.is_empty() {
        return out;
    }
    let shafts = shafts(model);
    let meters = meters(model);
    let at_inlet = |q: DVec3| meters.iter().any(|m| m.inlet.distance(q) < REACH);
    let at_outlet = |q: DVec3| {
        meters
            .iter()
            .any(|m| m.outlets.iter().any(|o| o.distance(q) < REACH))
    };
    let in_shaft = |q: DVec3| {
        at_inlet(q)
            || at_outlet(q)
            || shafts
                .iter()
                .any(|s| creabim_core::polygon::contains(s, q.truncate()))
    };
    // the runs joined end to end, not through a shaft: the meter
    // assembly in it stands between the two sides
    let n = ground.len();
    let mut parent: Vec<usize> = (0..n).collect();
    for i in 0..n {
        for j in i + 1..n {
            let joined = ground[i].1.iter().any(|a| {
                ground[j]
                    .1
                    .iter()
                    .any(|b| a.distance(*b) < JOIN && !in_shaft(*a))
            });
            if joined {
                let (a, b) = (find(&mut parent, i), find(&mut parent, j));
                parent[a] = b;
            }
        }
    }
    // each run's ties: to a shaft, to the house, to a shaft's way in or
    // out
    let mut ties: HashMap<usize, [bool; 4]> = HashMap::new();
    for (i, (_, ends)) in ground.iter().enumerate() {
        let r = find(&mut parent, i);
        let t = ties.entry(r).or_default();
        for q in ends {
            t[0] |= in_shaft(*q);
            t[1] |= others.iter().any(|o| o.distance(*q) < JOIN)
                || under_slab(model, q.truncate(), q.z);
            t[2] |= at_inlet(*q);
            t[3] |= at_outlet(*q);
        }
    }
    for (i, (id, _)) in ground.iter().enumerate() {
        let [shaft, house, inlet, outlet] = ties[&find(&mut parent, i)];
        // joined to the shaft's way in or out, that settles it (a site
        // pipe to a building not drawn reaches no house)
        let part = if inlet && !outlet {
            ServicePart::Connection
        } else if outlet && !inlet {
            ServicePart::Site
        } else if shafts.is_empty() || (shaft && !house) {
            ServicePart::Connection
        } else {
            ServicePart::Site
        };
        out.insert(*id, part);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use creabim_core::mep::Pipe;
    use creabim_core::{Element, Level, Transaction};

    fn pipe(level: ElementId, ty: &str, a: [f64; 3], b: [f64; 3]) -> Element {
        Element::new(
            "pipe",
            ElementKind::Pipe(Pipe {
                level,
                system: "SV".into(),
                start: DVec3::from(a),
                end: DVec3::from(b),
                pipe_type: ty.into(),
                nominal_mm: 32.0,
                outer_mm: 32.0,
                inner_mm: 26.0,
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

    fn model() -> (Model, ElementId) {
        let mut m = Model::new();
        let lv = Element::new(
            "1. NP",
            ElementKind::Level(Level {
                elevation: 0.0,
                height: 3.0,
            }),
        );
        let l = lv.id;
        Transaction::new("t").insert(lv).apply(&mut m).unwrap();
        (m, l)
    }

    #[test]
    fn the_shaft_splits_the_connection_from_the_site_pipe() {
        let (mut m, level) = model();
        let shaft = creabim_core::catalogue::site::water_meter_shaft();
        let (tx, _) = creabim_core::objects::place(&m, &shaft, level, DVec2::new(5.0, 0.0), 0.0);
        tx.apply(&mut m).unwrap();
        let outline = shafts(&m);
        assert_eq!(outline.len(), 1);
        let inside = outline[0].iter().fold(DVec2::ZERO, |s, p| s + *p) / 4.0;
        let (x0, x1) = (inside.x - 0.2, inside.x + 0.2);
        let y = inside.y;
        // the main at x = 0 to the shaft; out of it on to the house at
        // x = 15, where the pipe in the house takes over
        let main = pipe(level, "PE100V", [0.0, y, -1.2], [x0, y, -1.2]);
        let out = pipe(level, "PE100V", [x1, y, -1.2], [15.0, y, -1.2]);
        let rise = pipe(level, "PE100V", [15.0, y, -1.2], [15.0, y, 0.1]);
        let house = pipe(level, "HERZ", [15.0, y, 0.1], [16.0, y, 0.1]);
        let ids = [main.id, out.id, rise.id];
        Transaction::new("pipes")
            .insert(main)
            .insert(out)
            .insert(rise)
            .insert(house)
            .apply(&mut m)
            .unwrap();
        let p = parts(&m);
        assert_eq!(p.len(), 3);
        assert_eq!(p[&ids[0]], ServicePart::Connection);
        assert_eq!(p[&ids[1]], ServicePart::Site);
        assert_eq!(p[&ids[2]], ServicePart::Site);
    }

    #[test]
    fn a_shaft_with_two_meters_feeds_two_site_pipes() {
        let (mut m, level) = model();
        let shaft = creabim_core::catalogue::site::water_meter_shaft_two();
        let (tx, _) = creabim_core::objects::place(&m, &shaft, level, DVec2::new(5.0, 0.0), 0.0);
        tx.apply(&mut m).unwrap();
        let outline = shafts(&m);
        assert_eq!(outline.len(), 1);
        let inside = outline[0].iter().fold(DVec2::ZERO, |s, p| s + *p) / 4.0;
        let (x0, x1, y) = (inside.x - 0.2, inside.x + 0.2, inside.y);
        // the main to the shaft; out of it to two houses
        let main = pipe(level, "PE100V", [0.0, y, -1.2], [x0, y, -1.2]);
        let a = pipe(level, "PE100V", [x1, y, -1.2], [15.0, y, -1.2]);
        let b = pipe(level, "PE100V", [x1, y, -1.0], [15.0, y + 8.0, -1.0]);
        let ha = pipe(level, "HERZ", [15.0, y, -1.2], [16.0, y, -1.2]);
        let hb = pipe(level, "HERZ", [15.0, y + 8.0, -1.0], [16.0, y + 8.0, -1.0]);
        let ids = [main.id, a.id, b.id];
        Transaction::new("pipes")
            .insert(main)
            .insert(a)
            .insert(b)
            .insert(ha)
            .insert(hb)
            .apply(&mut m)
            .unwrap();
        let p = parts(&m);
        assert_eq!(p[&ids[0]], ServicePart::Connection);
        assert_eq!(p[&ids[1]], ServicePart::Site);
        assert_eq!(p[&ids[2]], ServicePart::Site);
    }

    #[test]
    fn without_a_shaft_the_pipe_in_the_ground_is_the_connection() {
        let (mut m, level) = model();
        let main = pipe(level, "PE100V", [0.0, 0.0, -1.2], [10.0, 0.0, -1.2]);
        let id = main.id;
        Transaction::new("pipe").insert(main).apply(&mut m).unwrap();
        assert_eq!(parts(&m)[&id], ServicePart::Connection);
    }
}
