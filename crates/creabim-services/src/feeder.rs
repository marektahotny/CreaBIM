//! The feeder from the electricity meter pillar to the distribution
//! board in the house (George 2026-12-18): a copper cable laid in the
//! ground, protected by the main breaker before the meter.
//!
//! Public sources (George: no ELI norms bought, ELI only marginally):
//! - Schneider Electric, Electrical Installation Guide, "Recommended
//!   simplified approach for cable sizing", fig. G23 "Buried cables"
//!   (after IEC 60364-5-52 table B.52-1): Iz of PVC copper cables in
//!   the ground, two and three loaded conductors.
//! - The same guide, "General method for cable sizing": the ground
//!   ratings are for 20 °C in the ground and a soil of 2,5 K·m/W;
//!   fig. G13 (table B.52.15) the factor k2 for another ground
//!   temperature, PVC; fig. G14 (table B.52.16) k3 for another soil,
//!   cables in buried ducts (ducts up to 0,8 m deep).
//! - The protection IB ≤ In ≤ Iz (STN 33 2000-4-43, 433.1, already in
//!   [`crate::electrical`]): the main breaker before the meter protects
//!   the feeder, so the feeder's Iz must carry the breaker's In.
//! - P. Mazáč, Připojení rodinného domu na distribuční síť, ČVUT FEL
//!   2015, p. 14–16 and 55–56: Pv = β · Pi, the feeder sized on the main
//!   breaker, its voltage drop added to the circuits'.
//! - George's practice (2026-12-18): with a heat pump the feeder is
//!   most often CYKY-J 5×10 and a control cable CYKY-O 3×1,5 runs from
//!   the ripple control (HDO) beside it; preset, the designer may change.
//! - The voltage drop: [`crate::electrical`] (annex G of
//!   STN 33 2000-5-52, limits from the origin of the installation, i.e.
//!   the meter): the feeder's drop plus each circuit's within the limit.

use crate::circuits::{self, CircuitResult, COS_PHI};
use crate::electrical::{self as el, BREAKER_IN};
use creabim_core::drywall::num as fmt_num;
use creabim_core::{boardbox, electrical as core_el, Element, ElementKind, Model};
use serde::{Deserialize, Serialize};

/// Cross-sections of the table, mm².
pub const S: [f64; 16] = [
    1.5, 2.5, 4.0, 6.0, 10.0, 16.0, 25.0, 35.0, 50.0, 70.0, 95.0, 120.0, 150.0, 185.0, 240.0, 300.0,
];

/// Iz in the ground, A (Schneider EIG fig. G23): copper, PVC, two and
/// three loaded conductors.
const IZ_TWO: [f64; 16] = [
    22.0, 29.0, 38.0, 47.0, 63.0, 81.0, 104.0, 125.0, 148.0, 183.0, 216.0, 246.0, 278.0, 312.0,
    361.0, 408.0,
];
const IZ_THREE: [f64; 16] = [
    18.0, 24.0, 31.0, 39.0, 52.0, 67.0, 86.0, 103.0, 122.0, 151.0, 179.0, 203.0, 230.0, 258.0,
    297.0, 336.0,
];

/// The ground temperature factor k2, PVC (EIG fig. G13), by °C.
const K2: [(f64, f64); 11] = [
    (10.0, 1.10),
    (15.0, 1.05),
    (20.0, 1.00),
    (25.0, 0.95),
    (30.0, 0.89),
    (35.0, 0.84),
    (40.0, 0.77),
    (45.0, 0.71),
    (50.0, 0.63),
    (55.0, 0.55),
    (60.0, 0.45),
];

/// The soil factor k3 for cables in buried ducts (EIG fig. G14), by
/// thermal resistivity K·m/W.
const K3: [(f64, f64); 7] = [
    (0.5, 1.28),
    (0.7, 1.20),
    (1.0, 1.18),
    (1.5, 1.10),
    (2.0, 1.05),
    (2.5, 1.00),
    (3.0, 0.96),
];

/// The factor of the table for `x`: the next row on the safe side
/// (the higher temperature or resistivity).
fn factor(table: &[(f64, f64)], x: f64) -> f64 {
    table
        .iter()
        .find(|(t, _)| *t >= x - 1e-9)
        .or(table.last())
        .map_or(1.0, |r| r.1)
}

/// Iz in the ground of a cross-section, A, before the factors.
pub fn iz_ground(three_phase: bool, s_mm2: f64) -> Option<f64> {
    let i = S.iter().position(|x| (x - s_mm2).abs() < 1e-6)?;
    Some(if three_phase { IZ_THREE[i] } else { IZ_TWO[i] })
}

/// What the designer sets for the feeder.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Opts {
    /// Three-phase (L1 L2 L3 N PE) or single-phase (L N PE).
    pub three_phase: bool,
    /// The main breaker before the meter, A; none takes the next
    /// preferred one over the design current.
    pub main_breaker: Option<f64>,
    /// Ground temperature, °C, and the soil's thermal resistivity, K·m/W
    /// (the table's own 20 °C and 2,5 K·m/W unless the designer knows
    /// the site).
    pub ground_c: f64,
    pub soil: f64,
    /// The cable's length, m; none measures it.
    pub length: Option<f64>,
    /// The cross-section the designer picks, mm²; none takes the
    /// proposal.
    pub s_mm2: Option<f64>,
    /// The HDO control cable beside the feeder; none: where there is a
    /// heat pump.
    pub hdo: Option<bool>,
}

impl Default for Opts {
    fn default() -> Self {
        Opts {
            three_phase: true,
            main_breaker: None,
            ground_c: 20.0,
            soil: 2.5,
            length: None,
            s_mm2: None,
            hdo: None,
        }
    }
}

/// The circuits window's settings, as far as the feeder reads them.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
struct Kept {
    beta: Option<f64>,
    feeder: Opts,
}

/// The simultaneity β and the feeder's settings written with the
/// circuits (none before the circuits are written).
pub fn kept(model: &Model) -> Option<(f64, Opts)> {
    let k: Kept = creabim_core::results::settings_of(model, "circuits")?;
    Some((k.beta.unwrap_or(1.0), k.feeder))
}

/// The least cross-section with a heat pump, mm² (George's practice).
pub const HEAT_PUMP_MIN_MM2: f64 = 10.0;
/// The ripple control's (HDO) control cable.
pub const HDO_CABLE: &str = "CYKY-O 3×1,5";

/// Is a heat pump's unit placed?
pub fn has_heat_pump(model: &Model) -> bool {
    model.iter().any(|e| {
        matches!(e.kind, ElementKind::Object(_))
            && creabim_core::objects::base_type_of(model, e)
                .and_then(|t| t.catalogue.as_deref())
                .and_then(creabim_core::catalogue::heat::of_key)
                .is_some_and(|(k, _)| k.is_heat_pump())
    })
}

/// The feeder reckoned.
#[derive(Clone, Debug, PartialEq)]
pub struct Feeder {
    pub board_id: creabim_core::ElementId,
    pub board: String,
    pub pillar_id: creabim_core::ElementId,
    pub pillar: String,
    pub three_phase: bool,
    /// Pi, Pv = β·Pi, W, and the design current, A.
    pub pi: f64,
    pub pv: f64,
    pub ib: f64,
    pub main_breaker: f64,
    pub length: f64,
    pub measured: bool,
    /// k2 · k3.
    pub k: f64,
    pub s_mm2: f64,
    /// Iz · k, A.
    pub iz: f64,
    /// The smallest cross-section that passes, and the least one taken
    /// for a heat pump.
    pub proposed: Option<f64>,
    pub min_mm2: Option<f64>,
    /// The HDO control cable beside it.
    pub hdo: bool,
    pub heat_pump: bool,
    /// The feeder's voltage drop, %, and the worst sum with a circuit.
    pub du: f64,
    pub du_total: f64,
    pub du_limit: f64,
    pub worst: Option<String>,
    pub issues: Vec<String>,
}

impl Feeder {
    pub fn ok(&self) -> bool {
        self.issues.is_empty()
    }

    /// "CYKY-J 5×10" / "CYKY-J 3×6".
    pub fn cable(&self) -> String {
        let cores = if self.three_phase { 5 } else { 3 };
        format!("CYKY-J {cores}×{}", fmt_num(self.s_mm2))
    }

    /// The supply as DSS writes it: "3/N/PE AC 400/230 V 50 Hz TN-C-S".
    pub fn voltage(&self) -> &'static str {
        if self.three_phase {
            "3/N/PE AC 400/230 V 50 Hz TN-C-S"
        } else {
            "1/N/PE AC 230 V 50 Hz TN-C-S"
        }
    }

    /// The main breaker as DSS writes it: "3x25A".
    pub fn breaker_dss(&self) -> String {
        format!(
            "{}x{}A",
            if self.three_phase { 3 } else { 1 },
            fmt_num(self.main_breaker)
        )
    }

    /// "3×25 A" / "1×32 A".
    pub fn breaker(&self) -> String {
        format!(
            "{}×{} A",
            if self.three_phase { 3 } else { 1 },
            fmt_num(self.main_breaker)
        )
    }
}

fn pillar(model: &Model) -> Option<&Element> {
    core_el::devices(model).into_iter().find_map(|d| {
        (d.2 == core_el::DeviceKind::Board && !boardbox::is_board(model, d.0)).then_some(d.0)
    })
}

/// The main board in the house: the one the most circuits leave.
pub fn main_board<'a>(model: &'a Model, results: &[CircuitResult]) -> Option<&'a Element> {
    let all = core_el::circuits(model);
    core_el::devices(model)
        .into_iter()
        .filter(|d| boardbox::is_board(model, d.0))
        .max_by_key(|d| {
            let n = all.iter().filter(|(_, c)| c.board == Some(d.0.id)).count();
            (n, std::cmp::Reverse(results.len()))
        })
        .map(|d| d.0)
}

/// Measured square (x, y and up) from the pillar to the board.
pub fn measured_length(model: &Model, pillar: &Element, board: &Element) -> f64 {
    let (ElementKind::Object(p), ElementKind::Object(b)) = (&pillar.kind, &board.kind) else {
        return 0.0;
    };
    let zp = creabim_core::objects::base_z(model, pillar).unwrap_or(0.0);
    let zb = creabim_core::objects::base_z(model, board).unwrap_or(0.0);
    let d = b.position - p.position;
    d.x.abs() + d.y.abs() + (zb - zp).abs()
}

fn drop(power_w: f64, three_phase: bool, length: f64, s: f64, in_a: f64) -> el::Check {
    el::check(&el::Circuit {
        power_w,
        cos_phi: COS_PHI,
        three_phase,
        length_m: length,
        s_mm2: s,
        in_a,
        curve: el::Curve::B,
        aluminium: false,
        method: el::Method::C,
        lighting: false,
        supply: el::Supply::Public,
        ze: None,
    })
}

/// The feeder, once there are a meter pillar and a board in the house.
pub fn reckon(model: &Model, beta: f64, o: &Opts) -> Option<Feeder> {
    let pillar = pillar(model)?;
    let results = circuits::results(model, el::Method::A2);
    let board = main_board(model, &results)?;
    let pi: f64 = results.iter().map(|r| r.power_w).sum();
    let pv = beta.clamp(0.0, 1.0) * pi;
    let ib = el::design_current(pv, COS_PHI, o.three_phase);
    let main_breaker = o
        .main_breaker
        .or_else(|| el::next_std(&BREAKER_IN, ib.max(1.0)))
        .unwrap_or(125.0);
    let measured = o.length.is_none();
    let length = o
        .length
        .unwrap_or_else(|| measured_length(model, pillar, board));
    let k = factor(&K2, o.ground_c) * factor(&K3, o.soil);
    let worst_circuit = |du: f64| {
        results
            .iter()
            .filter_map(|r| r.check.map(|c| (r, du + c.du, c.du_limit)))
            .max_by(|a, b| (a.1 - a.2).total_cmp(&(b.1 - b.2)))
    };
    let passes = |s: f64| {
        let iz = iz_ground(o.three_phase, s).unwrap_or(0.0) * k;
        let du = drop(pv, o.three_phase, length, s, main_breaker).du;
        let du_ok = match worst_circuit(du) {
            Some((_, t, lim)) => t <= lim + 1e-9,
            None => du <= el::du_limit(el::Supply::Public, false) + 1e-9,
        };
        iz >= main_breaker - 1e-9 && du_ok
    };
    let heat_pump = has_heat_pump(model);
    let min_mm2 = heat_pump.then_some(HEAT_PUMP_MIN_MM2);
    let proposed = S
        .iter()
        .copied()
        .filter(|s| *s >= min_mm2.unwrap_or(0.0) - 1e-9)
        .find(|s| passes(*s));
    let s_mm2 = o.s_mm2.or(proposed).unwrap_or(*S.last().unwrap());
    let iz = iz_ground(o.three_phase, s_mm2).unwrap_or(0.0) * k;
    let du = drop(pv, o.three_phase, length, s_mm2, main_breaker).du;
    let (worst, du_total, du_limit) = match worst_circuit(du) {
        Some((r, t, lim)) => (Some(r.name.clone()), t, lim),
        None => (None, du, el::du_limit(el::Supply::Public, false)),
    };
    let mut issues = vec![];
    if pi <= 0.0 {
        issues.push("no circuits with power yet".to_string());
    }
    if ib > main_breaker + 1e-9 {
        issues.push(format!(
            "IB {} A > In {} A",
            fmt_num((ib * 10.0).round() / 10.0),
            fmt_num(main_breaker)
        ));
    }
    if iz < main_breaker - 1e-9 {
        issues.push(format!(
            "In {} A > Iz {} A",
            fmt_num(main_breaker),
            fmt_num((iz * 10.0).round() / 10.0)
        ));
    }
    if du_total > du_limit + 1e-9 {
        issues.push(format!(
            "voltage drop {} % > {} %",
            fmt_num((du_total * 100.0).round() / 100.0),
            fmt_num(du_limit)
        ));
    }
    if length <= 0.0 {
        issues.push("give the feeder's length".to_string());
    }
    Some(Feeder {
        board_id: board.id,
        board: board.name.clone(),
        pillar_id: pillar.id,
        pillar: pillar.name.clone(),
        three_phase: o.three_phase,
        pi,
        pv,
        ib,
        main_breaker,
        length,
        measured,
        k,
        s_mm2,
        iz,
        proposed,
        min_mm2,
        hdo: o.hdo.unwrap_or(heat_pump),
        heat_pump,
        du,
        du_total,
        du_limit,
        worst,
        issues,
    })
}

/// The feeder as written with the circuits.
pub fn of_model(model: &Model) -> Option<Feeder> {
    let (beta, o) = kept(model)?;
    reckon(model, beta, &o)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tables_and_factors() {
        assert_eq!(iz_ground(true, 10.0), Some(52.0));
        assert_eq!(iz_ground(false, 16.0), Some(81.0));
        assert_eq!(iz_ground(true, 11.0), None);
        assert_eq!(factor(&K2, 20.0), 1.0);
        // between rows: the warmer one
        assert_eq!(factor(&K2, 22.0), 0.95);
        assert_eq!(factor(&K3, 2.5), 1.0);
        assert_eq!(factor(&K3, 1.2), 1.10);
        assert_eq!(factor(&K3, 9.0), 0.96);
    }

    #[test]
    fn nothing_without_a_pillar() {
        let m = Model::default();
        assert!(reckon(&m, 0.5, &Opts::default()).is_none());
    }
}
