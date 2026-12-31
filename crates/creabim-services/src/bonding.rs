//! Protective equipotential bonding (George 2026-12-18: "pospájanie,
//! pohľadaj na internete", no norm bought for the electrical part). The
//! rules, each from a public source:
//!
//! - Main bonding joins the conductive parts entering the building (the
//!   metal pipes of water, gas, heating, the ventilation's ducts), the
//!   foundation earth electrode and the board's protective conductor at
//!   the main earthing terminal (TU Košice, D. Medveď, ch. 16
//!   "Vyhotovenie elektrických inštalácií v objektoch budov"; ČVUT FEL,
//!   "Ochrana pospojováním"; Kostka, Navrátilová, "Vybrané kapitoly z
//!   elektrotechnologie" 2013, ch. 16).
//! - Its conductor is at least half the largest protective conductor, at
//!   least 6 mm² copper, never more than 25 mm² needed (Schneider
//!   Electric, Electrical Installation Guide, "Equipotential conductor",
//!   after IEC 60364-5-54).
//! - A room with a bath or shower gets supplementary bonding of its metal
//!   parts (pipes of water, waste, heating, ducts) with the sockets'
//!   protective conductors, copper at least 4 mm² (TU Košice ch. 16,
//!   Kostka ch. 13, both after STN/ČSN 33 2000-7-701); plastic pipes are
//!   not bonded (Kostka ch. 13: only parts that can bring a potential).
//! - The foundation earth electrode's lead to the terminal: steel strip
//!   30 × 3,5 mm or round 10 mm, 1,5 m long inside the building from where
//!   it comes in (DEHN, "Základový zemnič", DS162/CZ/0415).

use creabim_core::electrical::{self as el, DeviceKind};
use creabim_core::{Element, ElementId, ElementKind, Model};
use glam::DVec2;

/// The least main bonding conductor, copper, mm².
pub const MAIN_MIN_MM2: f64 = 6.0;
/// The most a main bonding conductor needs, copper, mm².
pub const MAIN_MAX_MM2: f64 = 25.0;
/// The least supplementary bonding conductor in a bathroom, copper, mm².
pub const BATH_MM2: f64 = 4.0;
/// The foundation earth electrode's lead inside the building, m (DEHN).
pub const EARTH_LEAD_M: f64 = 1.5;

/// Is the main earthing terminal's catalogue key `key`?
pub fn is_terminal_key(key: &str) -> bool {
    key.ends_with("main-earthing-terminal")
}

/// The main earthing terminals placed in the model.
pub fn terminals(model: &Model) -> Vec<&Element> {
    model
        .iter()
        .filter(|e| {
            matches!(e.kind, ElementKind::Object(_))
                && creabim_core::objects::base_type_of(model, e)
                    .and_then(|t| t.catalogue.as_deref())
                    .is_some_and(is_terminal_key)
        })
        .collect()
}

/// Does a pipe of type `id` conduct (copper, steel, stainless, a
/// galvanised duct, an aluminium hose)? Plastic and multilayer pipes,
/// their outer skin plastic, don't.
pub fn is_metal(pipe_type: &str) -> bool {
    let Some(t) = crate::pipe_types::by_id(pipe_type) else {
        return false;
    };
    let m = t.material.to_lowercase();
    ["meď", "oceľ", "nerez", "plech", "hliník (flexi)"]
        .iter()
        .any(|k| m.starts_with(k))
}

/// A bonding conductor.
#[derive(Clone, Debug, PartialEq)]
pub struct Bond {
    pub level: ElementId,
    /// Where it starts (the terminal, a bathroom's socket) and ends (on
    /// the pipe, at the board), in plan.
    pub from: DVec2,
    pub to: DVec2,
    /// What it bonds: the pipe's system ("SV", "P"), "PE" for the board.
    pub what: String,
    /// The element it ends at.
    pub target: ElementId,
    /// Copper, mm².
    pub mm2: f64,
    /// Supplementary (in a bathroom), not main.
    pub local: bool,
}

impl Bond {
    pub fn length(&self) -> f64 {
        self.from.distance(self.to)
    }

    /// As drawings write it: "CY 6".
    pub fn conductor(&self) -> String {
        format!("CY {}", num(self.mm2))
    }
}

fn num(v: f64) -> String {
    if v.fract().abs() < 1e-9 {
        format!("{v:.0}")
    } else {
        format!("{v}").replace('.', ",")
    }
}

/// The nearest point of segment `a`–`b` to `p`.
fn nearest(a: DVec2, b: DVec2, p: DVec2) -> DVec2 {
    let d = b - a;
    let l = d.length_squared();
    if l < 1e-12 {
        return a;
    }
    a + d * ((p - a).dot(d) / l).clamp(0.0, 1.0)
}

/// The main bonding conductor's cross-section for a largest protective
/// conductor `pe` mm².
pub fn main_mm2(pe: f64) -> f64 {
    (pe / 2.0).clamp(MAIN_MIN_MM2, MAIN_MAX_MM2)
}

/// The metal pipes of the model: (element, level, start, end, system).
fn metal_pipes(model: &Model) -> Vec<(&Element, ElementId, DVec2, DVec2, String)> {
    model
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::Pipe(p) if is_metal(&p.pipe_type) => Some((
                e,
                p.level,
                p.start.truncate(),
                p.end.truncate(),
                p.system.clone(),
            )),
            _ => None,
        })
        .collect()
}

/// The main bonding at each main earthing terminal: one conductor to the
/// nearest metal pipe of each system on its storey, one to each board on
/// its storey.
pub fn main(model: &Model) -> Vec<Bond> {
    let pipes = metal_pipes(model);
    let pe = el::circuits(model)
        .iter()
        .filter_map(|(_, c)| c.cable_mm2)
        .fold(0.0, f64::max);
    let mm2 = main_mm2(pe);
    let mut out = vec![];
    for t in terminals(model) {
        let ElementKind::Object(o) = &t.kind else {
            continue;
        };
        let at = o.position;
        let mut systems: Vec<(String, DVec2, ElementId, f64)> = vec![];
        for (e, level, a, b, sys) in &pipes {
            if *level != o.level {
                continue;
            }
            let p = nearest(*a, *b, at);
            let d = p.distance(at);
            match systems.iter_mut().find(|s| &s.0 == sys) {
                Some(s) if d < s.3 => *s = (sys.clone(), p, e.id, d),
                Some(_) => {}
                None => systems.push((sys.clone(), p, e.id, d)),
            }
        }
        systems.sort_by(|a, b| a.0.cmp(&b.0));
        for (sys, p, id, _) in systems {
            out.push(Bond {
                level: o.level,
                from: at,
                to: p,
                what: sys,
                target: id,
                mm2,
                local: false,
            });
        }
        for (e, b, kind) in el::devices(model) {
            if kind != DeviceKind::Board
                || b.level != o.level
                || !creabim_core::boardbox::is_board(model, e)
            {
                continue;
            }
            out.push(Bond {
                level: o.level,
                from: at,
                to: b.position,
                what: "PE".into(),
                target: e.id,
                mm2,
                local: false,
            });
        }
    }
    out
}

/// The rooms with a bath or a shower: (room, level, outline).
fn wet_rooms(model: &Model) -> Vec<(ElementId, ElementId, Vec<DVec2>)> {
    let fixtures: Vec<(ElementId, DVec2)> = model
        .iter()
        .filter_map(|e| {
            let ElementKind::Object(o) = &e.kind else {
                return None;
            };
            let t = creabim_core::objects::type_of(model, e)?;
            let f = creabim_core::fixture::family_of_type(t)?;
            (f == "Vaňa" || f == "Sprcha").then_some((o.level, o.position))
        })
        .collect();
    model
        .iter()
        .filter_map(|e| {
            let ElementKind::Room(r) = &e.kind else {
                return None;
            };
            let poly = creabim_core::room::outline(model, e.id)?;
            fixtures
                .iter()
                .any(|(l, p)| *l == r.level && creabim_core::polygon::contains(&poly, *p))
                .then_some((e.id, r.level, poly))
        })
        .collect()
}

/// A bathroom's supplementary bonding: from its socket nearest the metal
/// parts (its protective conductor) to each metal pipe in it, one per
/// system. A bathroom with only plastic pipes gets none.
pub fn supplementary(model: &Model) -> Vec<(ElementId, Vec<Bond>)> {
    let pipes = metal_pipes(model);
    let sockets: Vec<(ElementId, DVec2)> = el::devices(model)
        .into_iter()
        .filter(|d| d.2 == DeviceKind::Socket)
        .map(|(_, o, _)| (o.level, o.position))
        .collect();
    let mut out = vec![];
    for (room, level, poly) in wet_rooms(model) {
        // the metal parts in the room, one per system
        let mut parts: Vec<(String, DVec2, ElementId)> = vec![];
        for (e, l, a, b, sys) in &pipes {
            if *l != level || parts.iter().any(|p| &p.0 == sys) {
                continue;
            }
            let mid = (*a + *b) / 2.0;
            let inside = [*a, *b, mid]
                .into_iter()
                .find(|p| creabim_core::polygon::contains(&poly, *p));
            if let Some(p) = inside {
                parts.push((sys.clone(), p, e.id));
            }
        }
        if parts.is_empty() {
            out.push((room, vec![]));
            continue;
        }
        // where the conductors meet: the room's socket, else its first
        // metal part
        let centre = parts[0].1;
        let from = sockets
            .iter()
            .filter(|(l, p)| *l == level && creabim_core::polygon::contains(&poly, *p))
            .map(|(_, p)| *p)
            .min_by(|a, b| a.distance(centre).total_cmp(&b.distance(centre)))
            .unwrap_or(centre);
        let bonds = parts
            .into_iter()
            .filter(|(_, p, _)| p.distance(from) > 1e-6)
            .map(|(sys, p, id)| Bond {
                level,
                from,
                to: p,
                what: sys,
                target: id,
                mm2: BATH_MM2,
                local: true,
            })
            .collect();
        out.push((room, bonds));
    }
    out
}

/// Every bonding conductor: main, then the bathrooms'.
pub fn all(model: &Model) -> Vec<Bond> {
    let mut out = main(model);
    for (_, b) in supplementary(model) {
        out.extend(b);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_main_conductor_is_half_the_largest_pe_within_6_and_25() {
        assert_eq!(main_mm2(2.5), 6.0);
        assert_eq!(main_mm2(16.0), 8.0);
        assert_eq!(main_mm2(70.0), 25.0);
    }

    #[test]
    fn copper_and_steel_conduct_plastic_does_not() {
        assert!(is_metal("Cu"));
        let plastic: Vec<_> = crate::pipe_types::all()
            .iter()
            .filter(|t| t.material.starts_with("PP") || t.material.starts_with("PVC"))
            .map(|t| t.id.clone())
            .collect();
        assert!(!plastic.is_empty());
        assert!(plastic.iter().all(|id| !is_metal(id)));
    }
}
