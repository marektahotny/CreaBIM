//! The fire equipment drawn in the model (George 2026-12-15: "mame pod
//! kontrolou aj hadicove navijaky (vzdialenosti medzi nimi) aj rucne
//! hasiace pristroje? ... tam su nejake limity na vysku osadenia"): the
//! portable extinguishers and hose systems placed from the catalogue
//! (their data sheet's figures in [`creabim_core::objects::FireEquipment`])
//! and the hydrants on the fire main, where they stand, in which fire
//! zone, how high.
//!
//! What the fire safety check holds them to, all from the decrees (law,
//! not a licensed norm) or the designer's parameter tables:
//! - vyhl. 347/2022 Z. z. § 6 ods. 9: an extinguisher's handle at most
//!   1.5 m above the floor ([`HANDLE_MAX`]);
//! - vyhl. 699/2004 Z. z. § 12 ods. 4 (STN 92 0400, 5.7): the farthest
//!   place of a fire zone at most 30 m from a hose reel and 20 m from a
//!   wall hydrant along the hose's real way ([`REEL_REACH`],
//!   [`HYDRANT_REACH`]); never more than the hose is long;
//! - vyhl. 699/2004 § 12 ods. 6 (STN 92 0400, 5.3): the valve at most
//!   1.3 m above the floor ([`VALVE_MAX`]);
//! - STN 92 0202:2026 table 1: an extinguisher's fire units by its
//!   rating, from the designer's table `extinguisher_hj`.

use creabim_core::fireparams;
use creabim_core::objects::{self, FireEquipment, FireKind};
use creabim_core::{ElementId, ElementKind, Model};
use glam::DVec2;

/// vyhl. 347/2022 § 6 ods. 9: the handle at most this high, m.
pub const HANDLE_MAX: f64 = 1.5;
/// vyhl. 699/2004 § 12 ods. 6: the valve at most this high, m.
pub const VALVE_MAX: f64 = 1.3;
/// vyhl. 699/2004 § 12 ods. 4: the farthest place from a hose reel, m.
pub const REEL_REACH: f64 = 30.0;
/// vyhl. 699/2004 § 12 ods. 4: the farthest place from a wall hydrant,
/// m.
pub const HYDRANT_REACH: f64 = 20.0;

/// Table 1 of STN 92 0202: an extinguisher's rating (8A, 34B...) to its
/// fire units; columns `key`, `hj`.
pub const EXTINGUISHER_HJ: &str = "extinguisher_hj";

/// A piece of fire equipment in the model.
#[derive(Clone, Debug, PartialEq)]
pub struct Placed {
    pub id: ElementId,
    pub name: String,
    pub level: ElementId,
    /// The middle of its footprint, in plan.
    pub at: DVec2,
    /// The room it stands in, and that room's fire zone ("" none).
    pub room: Option<ElementId>,
    pub zone: String,
    pub fire: FireEquipment,
    /// Its underside and top above its floor, m.
    pub bottom: f64,
    pub top: f64,
    /// A hydrant on the fire main (a valve of the pipes), not a cabinet
    /// of the catalogue: its height is its valve's.
    pub on_pipe: bool,
}

impl Placed {
    /// How far its hose reaches along its way, m: the decree's reach
    /// for its kind, no farther than its hose is long.
    pub fn reach(&self) -> f64 {
        let most = match self.fire.kind {
            FireKind::WallHydrant => HYDRANT_REACH,
            _ => REEL_REACH,
        };
        if self.fire.hose_m > 0.0 {
            most.min(self.fire.hose_m)
        } else {
            most
        }
    }
}

/// The room of `level` at `p`, and its fire zone.
fn room_at(model: &Model, level: ElementId, p: DVec2) -> (Option<ElementId>, String) {
    for e in model.iter() {
        if let ElementKind::Room(r) = &e.kind {
            if r.level != level {
                continue;
            }
            if let Some(s) = creabim_core::room::shape(model, e.id) {
                if creabim_core::polygon::contains(&s.outline, p) {
                    return (Some(e.id), r.fire_zone.trim().to_string());
                }
            }
        }
    }
    (None, String::new())
}

/// Every piece of fire equipment: the catalogue's extinguishers and hose
/// systems, and the hydrants on the fire main.
pub fn placed(model: &Model) -> Vec<Placed> {
    let mut out = vec![];
    for e in model.iter() {
        match &e.kind {
            ElementKind::Object(o) => {
                let Some(t) = objects::type_of(model, e) else {
                    continue;
                };
                let Some(f) = &t.fire else {
                    continue;
                };
                let (lo, hi) = t.bounds();
                let at = o.to_plan((lo.truncate() + hi.truncate()) / 2.0);
                let floor = model.level(o.level).map_or(0.0, |l| l.elevation);
                let base = objects::base_z_of(model, o, t) - floor;
                let (room, zone) = room_at(model, o.level, at);
                out.push(Placed {
                    id: e.id,
                    name: e.name.clone(),
                    level: o.level,
                    at,
                    room,
                    zone,
                    fire: f.clone(),
                    bottom: base + lo.z,
                    top: base + hi.z,
                    on_pipe: false,
                });
            }
            ElementKind::Valve(v) if v.kind == "hydrant" => {
                let Some(pipe) = v.host(model) else {
                    continue;
                };
                let p = v.at(pipe);
                let h = v.hydrant_def();
                let (kind, hose_mm) = match h.code {
                    "C52" => (FireKind::WallHydrant, 52.0),
                    "D19" => (FireKind::HoseReel, 19.0),
                    _ => (FireKind::HoseReel, 25.0),
                };
                let (room, zone) = room_at(model, pipe.level, p.truncate());
                out.push(Placed {
                    id: e.id,
                    name: h.name.to_string(),
                    level: pipe.level,
                    at: p.truncate(),
                    room,
                    zone,
                    fire: FireEquipment {
                        kind,
                        hose_mm,
                        ..FireEquipment::default()
                    },
                    bottom: p.z,
                    top: p.z,
                    on_pipe: true,
                });
            }
            _ => {}
        }
    }
    out
}

/// An extinguisher's fire units against fires of class A by table 1 of
/// STN 92 0202 (the designer's `extinguisher_hj`): none when it has no
/// class A rating or the table does not list it.
pub fn units_a(model: &Model, f: &FireEquipment) -> Option<f64> {
    let rating = f.class_rating('A')?;
    let t = crate::firerisk::table(model, EXTINGUISHER_HJ)?;
    t.row(&rating)?;
    fireparams::number(t.cell(&rating, "hj"))
}

/// The number of a class rating ("21A" → 21).
pub fn rating_number(rating: &str) -> Option<f64> {
    rating[..rating.len().saturating_sub(1)].parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hose_reaches_no_farther_than_the_decree_nor_its_hose() {
        let mut p = Placed {
            id: ElementId::NIL,
            name: String::new(),
            level: ElementId::NIL,
            at: DVec2::ZERO,
            room: None,
            zone: String::new(),
            fire: FireEquipment {
                kind: FireKind::HoseReel,
                hose_m: 30.0,
                ..FireEquipment::default()
            },
            bottom: 0.0,
            top: 0.0,
            on_pipe: false,
        };
        assert_eq!(p.reach(), 30.0);
        p.fire.hose_m = 20.0;
        assert_eq!(p.reach(), 20.0);
        p.fire.kind = FireKind::WallHydrant;
        p.fire.hose_m = 0.0;
        assert_eq!(p.reach(), 20.0);
        assert_eq!(rating_number("34A"), Some(34.0));
    }
}
