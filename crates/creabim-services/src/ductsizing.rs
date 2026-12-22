//! Sizing of the ventilation ducts drawn, by the velocity of the air:
//! every stretch carries the air of the terminals beyond it
//! ([`crate::airbalance::terminal_flow`]); a round duct takes the
//! smallest diameter of the series (STN EN 1506) that keeps the air at
//! or under the velocity recommended, a rectangular one the smallest
//! size the makers sell no higher than drawn ([`rect_for`]). The velocities are table "Doporučené rychlosti proudění ve
//! vzduchovodech" (Chyský, Hemzal: Technický průvodce Větrání a
//! klimatizace, after the ASHRAE Guide; George 2026-12-04, also on
//! hazmuka.com), from the user's table `duct_velocities` when loaded:
//! by the kind of building, mean and most; the main run as "hlavní
//! stoupačky", the branches to the terminals as "odbočky rozvodu v
//! podlaží", an exhaust's main run as "odvod vzduchu" (its branches as
//! the supply's, at most its main run's). A mean given as a range is
//! taken at its top. The designer may change them.
//! The friction loss of each stretch is Darcy's with Colebrook's λ for
//! galvanised sheet (k = 0.15 mm) and air of 1.2 kg/m³.

use crate::{airbalance, ductlosses, heatloss, tree};
use creabim_core::fireparams::{number, ParamTable};
use creabim_core::{ElementId, Model};

/// The diameters round ducts are made in, mm (STN EN 1506).
pub const ROUND_MM: [f64; 14] = [
    63.0, 80.0, 100.0, 125.0, 160.0, 200.0, 250.0, 315.0, 400.0, 500.0, 630.0, 800.0, 1000.0,
    1250.0,
];
const RHO: f64 = 1.2;
const NU: f64 = 15.0e-6;
const ROUGH: f64 = 0.15e-3;

/// The user's table of the velocities (Chyský, Hemzal).
pub const DUCT_VELOCITIES: &str = "duct_velocities";

/// The kind of building (and system) of the table.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Building {
    #[default]
    Residential,
    Public,
    Industrial,
    /// High pressure air conditioning.
    HighPressure,
}

/// One part of a duct system: the velocity recommended (the top of the
/// table's mean range) and the most, m/s.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Velocity {
    pub mean: f64,
    pub max: f64,
}

impl Building {
    pub const ALL: [Building; 4] = [
        Building::Residential,
        Building::Public,
        Building::Industrial,
        Building::HighPressure,
    ];
    pub fn name(self) -> &'static str {
        match self {
            Building::Residential => "Residential",
            Building::Public => "Public",
            Building::Industrial => "Industrial",
            Building::HighPressure => "High pressure air conditioning",
        }
    }
    /// Its column in the table.
    pub fn key(self) -> &'static str {
        match self {
            Building::Residential => "obytna",
            Building::Public => "verejna",
            Building::Industrial => "priemyselna",
            Building::HighPressure => "vysokotlaka",
        }
    }
    /// Main risers, floor branches, exhaust: the user's table, else the
    /// book's as hazmuka.com prints it.
    pub fn velocities(self, tables: &[ParamTable]) -> [Velocity; 3] {
        let own = |part: &str| {
            let t = tables.iter().find(|t| t.id == DUCT_VELOCITIES)?;
            let (p, b, m, x) = (
                t.column("part")?,
                t.column("building")?,
                t.column("mean")?,
                t.column("max")?,
            );
            let r = t.rows.iter().find(|r| {
                r.get(p).is_some_and(|v| v.trim() == part)
                    && r.get(b).is_some_and(|v| v.trim() == self.key())
            })?;
            Some(Velocity {
                mean: top_of(r.get(m)?)?,
                max: top_of(r.get(x)?)?,
            })
        };
        let v = |mean, max| Velocity { mean, max };
        let book = match self {
            Building::Residential => [v(4.5, 6.0), v(3.0, 5.0), v(3.5, 4.5)],
            Building::Public => [v(6.5, 8.0), v(4.5, 6.5), v(4.0, 5.5)],
            Building::Industrial => [v(9.0, 11.0), v(5.0, 9.0), v(5.0, 9.0)],
            Building::HighPressure => [v(12.0, 25.0), v(10.0, 18.0), v(8.0, 17.0)],
        };
        let parts = ["hlavne_stupacky", "odbocky_v_podlazi", "odvod_vzduchu"];
        [0, 1, 2].map(|i| own(parts[i]).unwrap_or(book[i]))
    }
}

/// A table's value, "3,5" or a range "3,5-4,5" at its top.
fn top_of(text: &str) -> Option<f64> {
    text.split(['-', '–'])
        .filter_map(number)
        .fold(None, |a: Option<f64>, x| Some(a.map_or(x, |a| a.max(x))))
}

/// The velocities sizing keeps to, m/s: the table's for the building,
/// as the designer may have changed them, and the most the table allows
/// on the main run, the branches and the exhaust.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Limits {
    pub building: Building,
    /// Supply: the run from the unit to the last branching, and a branch
    /// that ends at a terminal.
    pub supply_main: f64,
    pub supply_branch: f64,
    /// Exhaust: the same.
    pub exhaust_main: f64,
    pub exhaust_branch: f64,
    pub most: [f64; 3],
    /// The values came from the user's table.
    pub own_table: bool,
    /// How the round bends are made, and their radius in diameters
    /// (REMAK's ζ, [`ductlosses::bend`]).
    pub bends: ductlosses::BendKind,
    pub r_d: f64,
    /// How long a change of diameter is, mm; 0 counts it as a sudden
    /// change (the most it can lose) until the maker's length is known.
    pub reducer_mm: f64,
    /// The insulation of the ducts against condensation
    /// ([`crate::ductinsul`]).
    pub insul: crate::ductinsul::Opts,
}

impl Default for Limits {
    fn default() -> Self {
        Self::of(Building::Residential, &[])
    }
}

impl Limits {
    /// The table's velocities for `b`.
    pub fn of(b: Building, tables: &[ParamTable]) -> Self {
        let [main, branch, exhaust] = b.velocities(tables);
        Self {
            building: b,
            supply_main: main.mean,
            supply_branch: branch.mean,
            exhaust_main: exhaust.mean,
            exhaust_branch: branch.mean.min(exhaust.mean),
            most: [main.max, branch.max, exhaust.max],
            own_table: tables.iter().any(|t| t.id == DUCT_VELOCITIES),
            bends: ductlosses::BendKind::Spiro,
            r_d: 1.0,
            reducer_mm: 0.0,
            insul: crate::ductinsul::Opts::default(),
        }
    }
    /// The most the table allows: main run and branch, of system `code`.
    pub fn most(&self, code: &str) -> (f64, f64) {
        let [main, branch, exhaust] = self.most;
        if is_exhaust(code) {
            (exhaust, branch.min(exhaust))
        } else {
            (main, branch)
        }
    }
    /// The velocities sizing keeps to: main run and branch, of `code`.
    pub fn of_system(&self, code: &str) -> (f64, f64) {
        if is_exhaust(code) {
            (self.exhaust_main, self.exhaust_branch)
        } else {
            (self.supply_main, self.supply_branch)
        }
    }
}

/// An exhaust air system (VZO).
fn is_exhaust(code: &str) -> bool {
    code == "VZO"
}

/// One duct (a pipe element) sized.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub id: ElementId,
    /// The most air any of its stretches carries, m³/h.
    pub flow_m3h: f64,
    pub length: f64,
    /// It ends at a terminal: the branch's velocity applies.
    pub branch: bool,
    /// A rectangular duct as drawn, width × height mm.
    pub rect: Option<(f64, f64)>,
    /// An ATREA GP flexible duct (Ø75 of its system): kept as drawn,
    /// its friction from the maker's graph.
    pub gp: bool,
    /// The diameter drawn (a rectangular duct's equivalent), mm, and
    /// the air's velocity in it, m/s.
    pub drawn_mm: f64,
    pub v_drawn: f64,
    /// The diameter proposed, mm, the velocity and the friction loss in
    /// it, Pa/m; none for a rectangular duct.
    pub proposed_mm: Option<f64>,
    /// A rectangular duct's size proposed, width × height mm
    /// ([`rect_for`]).
    pub proposed_rect: Option<(f64, f64)>,
    pub v: f64,
    pub r_pa_m: f64,
    /// The velocity sized for, and the most the table allows, m/s.
    pub limit: f64,
    pub max: f64,
}

impl Row {
    /// The duct as drawn keeps the air under the velocity sized for.
    pub fn ok(&self) -> bool {
        self.v_drawn <= self.limit + 1e-9
    }
    /// The duct as drawn is over even the most the table allows.
    pub fn over_max(&self) -> bool {
        self.v_drawn > self.max + 1e-9
    }
}

/// The air's velocity in a round duct `d_mm` across, m/s.
pub fn velocity(flow_m3h: f64, d_mm: f64) -> f64 {
    let d = d_mm / 1000.0;
    flow_m3h / 3600.0 / (std::f64::consts::PI * d * d / 4.0)
}

/// Friction loss in a round duct, Pa/m.
pub fn friction(flow_m3h: f64, d_mm: f64) -> f64 {
    let d = d_mm / 1000.0;
    let v = velocity(flow_m3h, d_mm);
    if v <= 0.0 {
        return 0.0;
    }
    let re = v * d / NU;
    if re < 2300.0 {
        return 64.0 / re / d * RHO * v * v / 2.0;
    }
    // Colebrook, a few rounds from Swamee-Jain's start
    let mut l = 0.25 / (ROUGH / (3.7 * d) + 5.74 / re.powf(0.9)).log10().powi(2);
    for _ in 0..8 {
        l = 1.0 / (-2.0 * (ROUGH / (3.7 * d) + 2.51 / (re * l.sqrt())).log10()).powi(2);
    }
    l / d * RHO * v * v / 2.0
}

/// Friction loss of a duct, Pa/m: an ATREA GP one by the maker's graph
/// (catalogue 26/06 p. 53), else Darcy-Colebrook.
fn duct_friction(gp: bool, flow_m3h: f64, d_mm: f64) -> f64 {
    if gp {
        crate::recuperation::gp_friction(flow_m3h).1
    } else {
        friction(flow_m3h, d_mm)
    }
}

/// The rectangular duct sizes made, width × height mm (George
/// 2026-12-16: "pozri atrea, alebo systemair"; neither makes sheet
/// rectangular ducts, so a duct maker's): ATREA's flat galvanised floor
/// channels PKP 160 × 40 and 200 × 50 (Katalóg prvkov 26/06, Plochý
/// podlahový rozvod), and the standard sizes of Lindab's rectangular
/// duct system per EN 1505 (Product overview Rectangular, p. 7,
/// "Technical data for standard sizes": a 200–2000 × b 100–2000, the
/// cells it fills, a ≥ b).
pub const RECT_SIZES: &[(f64, f64)] = &[
    (160.0, 40.0),
    (200.0, 50.0),
    (200.0, 100.0),
    (250.0, 100.0),
    (300.0, 100.0),
    (400.0, 100.0),
    (200.0, 150.0),
    (250.0, 150.0),
    (300.0, 150.0),
    (400.0, 150.0),
    (500.0, 150.0),
    (600.0, 150.0),
    (200.0, 200.0),
    (250.0, 200.0),
    (300.0, 200.0),
    (400.0, 200.0),
    (500.0, 200.0),
    (600.0, 200.0),
    (800.0, 200.0),
    (250.0, 250.0),
    (300.0, 250.0),
    (400.0, 250.0),
    (500.0, 250.0),
    (600.0, 250.0),
    (800.0, 250.0),
    (1000.0, 250.0),
    (300.0, 300.0),
    (400.0, 300.0),
    (500.0, 300.0),
    (600.0, 300.0),
    (800.0, 300.0),
    (1000.0, 300.0),
    (1200.0, 300.0),
    (400.0, 400.0),
    (500.0, 400.0),
    (600.0, 400.0),
    (800.0, 400.0),
    (1000.0, 400.0),
    (1200.0, 400.0),
    (1400.0, 400.0),
    (1600.0, 400.0),
    (500.0, 500.0),
    (600.0, 500.0),
    (800.0, 500.0),
    (1000.0, 500.0),
    (1200.0, 500.0),
    (1400.0, 500.0),
    (1600.0, 500.0),
    (1800.0, 500.0),
    (2000.0, 500.0),
    (600.0, 600.0),
    (800.0, 600.0),
    (1000.0, 600.0),
    (1200.0, 600.0),
    (1400.0, 600.0),
    (1600.0, 600.0),
    (1800.0, 600.0),
    (2000.0, 600.0),
    (800.0, 800.0),
    (1000.0, 800.0),
    (1200.0, 800.0),
    (1400.0, 800.0),
    (1600.0, 800.0),
    (1800.0, 800.0),
    (2000.0, 800.0),
    (1000.0, 1000.0),
    (1200.0, 1000.0),
    (1400.0, 1000.0),
    (1600.0, 1000.0),
    (1800.0, 1000.0),
    (2000.0, 1000.0),
    (1200.0, 1200.0),
    (1400.0, 1200.0),
    (1600.0, 1200.0),
    (1800.0, 1200.0),
    (2000.0, 1200.0),
    (1400.0, 1400.0),
    (1600.0, 1400.0),
    (1800.0, 1400.0),
    (2000.0, 1400.0),
    (1600.0, 1600.0),
    (1800.0, 1600.0),
    (2000.0, 1600.0),
    (1800.0, 1800.0),
    (2000.0, 1800.0),
    (2000.0, 2000.0),
];

/// The air's velocity in a rectangular duct `w` × `h` mm, m/s.
pub fn rect_velocity(flow_m3h: f64, w: f64, h: f64) -> f64 {
    flow_m3h / 3600.0 / (w * h / 1.0e6)
}

/// The diameter of a round duct with the same friction as a rectangular
/// one `w` × `h` mm, mm.
pub fn rect_equivalent(w: f64, h: f64) -> f64 {
    1.3 * (w * h).powf(0.625) / (w + h).powf(0.25)
}

/// The rectangular size of [`RECT_SIZES`] for `flow_m3h` at or under
/// `v_max`, for a duct drawn `drawn_h` mm high: the smallest section (of
/// two as large the squarer, less sheet and friction) no
/// higher than drawn (it keeps to the space the duct was drawn in), else
/// the smallest of any height, else the largest made. The flat floor
/// channels only for a duct drawn as flat as they (50 mm or less).
pub fn rect_for(flow_m3h: f64, v_max: f64, drawn_h: f64) -> (f64, f64) {
    let sizes = || {
        RECT_SIZES
            .iter()
            .copied()
            .filter(|&(_, h)| h > 50.0 || drawn_h <= 50.0 + 0.5)
    };
    let smallest = |low: bool| {
        sizes()
            .filter(|&(w, h)| rect_velocity(flow_m3h, w, h) <= v_max + 1e-9)
            .filter(|&(_, h)| !low || h <= drawn_h + 0.5)
            .min_by(|a, b| {
                (a.0 * a.1)
                    .total_cmp(&(b.0 * b.1))
                    .then((a.0 + a.1).total_cmp(&(b.0 + b.1)))
            })
    };
    smallest(true)
        .or_else(|| smallest(false))
        .unwrap_or(RECT_SIZES[RECT_SIZES.len() - 1])
}

/// The height of [`RECT_SIZES`] made with width `w` nearest `want`, mm;
/// none where no size is that wide.
pub fn rect_height(w: f64, want: f64) -> Option<f64> {
    RECT_SIZES
        .iter()
        .filter(|s| (s.0 - w).abs() < 0.5)
        .map(|s| s.1)
        .min_by(|a, b| (a - want).abs().total_cmp(&(b - want).abs()))
}

/// The smallest diameter of the series that keeps `flow_m3h` at or under
/// `v_max`.
pub fn round_for(flow_m3h: f64, v_max: f64) -> f64 {
    ROUND_MM
        .iter()
        .copied()
        .find(|d| velocity(flow_m3h, *d) <= v_max + 1e-9)
        .unwrap_or(ROUND_MM[ROUND_MM.len() - 1])
}

/// The collar of a terminal's product, mm, where the app knows it (the
/// extract valves, roof outlets and fans of [`crate::extractfans`]).
fn neck_of(v: &creabim_core::mep::Valve) -> f64 {
    v.product
        .as_deref()
        .and_then(|p| {
            crate::extractfans::valve(p)
                .map(|a| a.dn)
                .or_else(|| crate::extractfans::fan(p).map(|f| f.dn))
        })
        .unwrap_or(0.0)
}

/// The ducts of air system `code`, sized; none when it has no ducts.
pub fn size(model: &Model, code: &str, o: &heatloss::Opts, limits: Limits) -> Option<Vec<Row>> {
    let t = tree::build_air(model, code)?;
    let below = t.terminals_below();
    let kids = t.children();
    let flow_of: Vec<f64> = t
        .terminals
        .iter()
        .map(|x| airbalance::terminal_flow(model, o, x.id))
        .collect();
    // the collar of the valve or fan at each terminal, mm: a duct is
    // never proposed narrower than what it joins (George 2026-12-05,
    // Ø80 proposed onto an EFF-100)
    let neck: Vec<f64> = t.terminals.iter().map(|x| neck_of(&x.valve)).collect();
    let mut rows = vec![];
    for (id, stretches) in t.by_pipe() {
        let flow = stretches
            .iter()
            .map(|&i| below[i].iter().map(|&k| flow_of[k]).sum::<f64>())
            .fold(0.0, f64::max);
        // a negative zero would show as "-0"
        let flow = if flow > 0.0 { flow } else { 0.0 };
        let length: f64 = stretches.iter().map(|&i| t.stretches[i].length()).sum();
        // a branch: nothing branches beyond its last stretch
        let branch = stretches
            .last()
            .is_some_and(|&i| kids[i].len() <= 1 && below[i].len() <= 1);
        let pipe = &t.stretches[stretches[0]].pipe;
        let (main, br) = limits.of_system(code);
        let (main_max, br_max) = limits.most(code);
        let (limit, max) = if branch {
            (br, br_max)
        } else {
            (main, main_max)
        };
        let rect = pipe.height_mm.map(|h| (pipe.nominal_mm, h));
        let (drawn_mm, v_drawn) = match rect {
            // the equivalent diameter for the same friction
            Some((w, h)) => (rect_equivalent(w, h), rect_velocity(flow, w, h)),
            None => (pipe.nominal_mm, velocity(flow, pipe.nominal_mm.max(1.0))),
        };
        let gp = pipe.pipe_type == "GP";
        // no air on it (beyond the terminals): nothing to size it by
        let floor = stretches
            .iter()
            .flat_map(|&i| below[i].iter().map(|&k| neck[k]))
            .fold(0.0, f64::max);
        let proposed_mm =
            (rect.is_none() && !gp && flow > 0.0).then(|| round_for(flow, limit).max(floor));
        let proposed_rect = rect
            .filter(|_| flow > 0.0)
            .map(|(_, h)| rect_for(flow, limit, h));
        let d = match proposed_rect {
            Some((w, h)) => rect_equivalent(w, h),
            None => proposed_mm.unwrap_or(drawn_mm),
        };
        rows.push(Row {
            id,
            flow_m3h: flow,
            length,
            branch,
            rect,
            gp,
            drawn_mm,
            v_drawn,
            proposed_mm,
            proposed_rect,
            v: match (proposed_rect, rect) {
                (Some((w, h)), _) => rect_velocity(flow, w, h),
                (None, Some(_)) => v_drawn,
                (None, None) => velocity(flow, d),
            },
            r_pa_m: duct_friction(gp, flow, d),
            limit,
            max,
        });
    }
    Some(rows)
}

/// The way from the unit to one terminal, its pressure lost.
#[derive(Clone, Debug, PartialEq)]
pub struct Route {
    pub terminal: ElementId,
    pub name: String,
    pub length: f64,
    /// By friction, Pa.
    pub friction: f64,
    /// The bends on it and what they lose, Pa.
    pub bends: usize,
    pub bends_pa: f64,
    /// The dampers and parts REMAK gives a ζ for, and what they lose, Pa.
    pub parts_pa: f64,
    /// Parts on it without a ζ (silencers, filters...), by name.
    pub unknown: Vec<String>,
    /// Tees passed and what they lose, Pa (ζ of the manufacturer's
    /// calculation aid, [`ductlosses::tee`]); tees at a radial hose
    /// manifold have none and are only counted.
    pub tees: usize,
    pub tees_pa: f64,
    pub tees_unknown: usize,
    /// Changes of diameter passed and what they lose, Pa.
    pub reducers: usize,
    pub reducers_pa: f64,
    /// The terminal's design flow, m³/h.
    pub flow: f64,
    /// Its valve, when its maker gives the curves
    /// ([`crate::airvalves`]), and what it loses fully open, Pa.
    pub valve: Option<&'static crate::airvalves::AirValve>,
    pub valve_pa: f64,
    /// The box a radial hose system's terminal sits on, Pa.
    pub box_pa: f64,
}

impl Route {
    pub fn total(&self) -> f64 {
        self.friction
            + self.bends_pa
            + self.parts_pa
            + self.tees_pa
            + self.reducers_pa
            + self.valve_pa
            + self.box_pa
    }

    /// The setting of its valve (mm) that throttles `extra` Pa more than
    /// fully open: none without a valve curve; Err with the Pa still
    /// missing when even the most closed setting throttles too little.
    pub fn setting(&self, extra: f64) -> Option<Result<f64, f64>> {
        let v = self.valve?;
        let want = self.valve_pa + extra;
        Some(
            v.setting(self.flow, want)
                .ok_or_else(|| want - v.dp(self.flow, v.closed())),
        )
    }

    /// Where its valve, the most closed, still throttles too little: the
    /// iris damper in its duct that takes the rest, and its setting (%)
    /// or the Pa it still lacks closed. None where the valve does or no
    /// damper's chart holds the flow.
    pub fn damper(
        &self,
        extra: f64,
    ) -> Option<(&'static crate::airvalves::Damper, Result<f64, f64>)> {
        let Err(short) = self.setting(extra)? else {
            return None;
        };
        let d = crate::airvalves::damper_for(self.flow)?;
        Some((d, d.setting(self.flow, short)))
    }
}

/// The iris dampers a radial hose system's terminals need besides their
/// valves (the ducts as sized by default, the drawn hoses as they are).
pub fn dampers(model: &Model) -> Vec<&'static crate::airvalves::Damper> {
    let o = heatloss::Opts::default();
    let mut out = vec![];
    for code in ["VZP", "VZO"] {
        let Some(rows) = size(model, code, &o, Limits::default()) else {
            continue;
        };
        let ways = routes(model, code, &o, Limits::default(), &rows);
        let extra = throttle(&ways);
        for (w, x) in ways.iter().zip(&extra) {
            if w.box_pa > 0.0 {
                out.extend(w.damper(*x).map(|d| d.0));
            }
        }
    }
    out
}

/// What each terminal has to throttle away so that every one gets its
/// design flow, Pa: the worst way's loss less its own (the index
/// terminal, the worst, stays fully open with 0). A terminal's own loss
/// fully open is in the ways where its valve has a curve.
pub fn throttle(routes: &[Route]) -> Vec<f64> {
    let worst = routes.iter().map(Route::total).fold(0.0, f64::max);
    routes
        .iter()
        .map(|r| (worst - r.total()).max(0.0))
        .collect()
}

/// A duct coming out of a tee is its straight way under this angle, °.
const STRAIGHT_DEG: f64 = 20.0;

/// The angle between two directions, degrees.
fn turn(a: glam::DVec3, b: glam::DVec3) -> f64 {
    let (a, b) = (a.normalize_or_zero(), b.normalize_or_zero());
    a.dot(b).clamp(-1.0, 1.0).acos().to_degrees()
}

/// The ζ of the tee at the far end of stretch `p` for the way into its
/// child `s`, to the velocity in `p` (the combined flow), or None at a
/// radial hose manifold. A child within [`STRAIGHT_DEG`] of `p` is the
/// straight way; with none, the tee is a split (both ways turn). With
/// more than two children, the other way is taken as all the others'
/// flow in the largest of them.
fn tee_zeta(
    t: &tree::Tree,
    kids: &[usize],
    sized: &[(f64, f64, f64)],
    p: usize,
    s: usize,
    supply: bool,
) -> Option<f64> {
    let gp = |i: usize| t.stretches[i].pipe.pipe_type == "GP";
    if gp(p) || kids.iter().any(|&k| gp(k)) {
        return None;
    }
    let (d0, q0, _) = sized[p];
    if q0 <= 0.0 || d0 <= 0.0 {
        return Some(0.0);
    }
    let dir = |i: usize| t.stretches[i].b - t.stretches[i].a;
    let angle = |i: usize| turn(dir(p), dir(i));
    let others: Vec<usize> = kids.iter().copied().filter(|&k| k != s).collect();
    let straight = kids
        .iter()
        .copied()
        .filter(|&k| angle(k) < STRAIGHT_DEG)
        .min_by(|a, b| angle(*a).total_cmp(&angle(*b)));
    let biggest = |of: &[usize]| of.iter().map(|&k| sized[k].0).fold(0.0, f64::max);
    let q = sized[s].1;
    let ratio = |d: f64| d / d0;
    Some(match straight {
        // this way goes on straight: the branch is the rest
        Some(k) if k == s => {
            let x = ((q0 - q) / q0).clamp(0.0, 1.0);
            let al = others
                .iter()
                .map(|&o| angle(o))
                .fold(0.0, f64::max)
                .min(90.0);
            ductlosses::tee(
                ductlosses::TeeKind::Branch,
                supply,
                al,
                x,
                ratio(biggest(&others)),
                ratio(sized[s].0),
            )
            .0
        }
        // this way branches off a straight run
        Some(k) => {
            ductlosses::tee(
                ductlosses::TeeKind::Branch,
                supply,
                angle(s).min(90.0),
                (q / q0).clamp(0.0, 1.0),
                ratio(sized[s].0),
                ratio(sized[k].0),
            )
            .1
        }
        None => {
            ductlosses::tee(
                ductlosses::TeeKind::Split,
                supply,
                90.0,
                (q / q0).clamp(0.0, 1.0),
                ratio(sized[s].0),
                ratio(biggest(&others)),
            )
            .1
        }
    })
}

/// The pressure lost on the way to each terminal of system `code`, with
/// the ducts as `rows` size them (a proposed diameter where there is
/// one): friction, the bends where a duct turns without branching
/// (REMAK's ζ by `limits.bends`), and dampers on it.
pub fn routes(
    model: &Model,
    code: &str,
    o: &heatloss::Opts,
    limits: Limits,
    rows: &[Row],
) -> Vec<Route> {
    let Some(t) = tree::build_air(model, code) else {
        return vec![];
    };
    let below = t.terminals_below();
    let kids = t.children();
    let flow_of: Vec<f64> = t
        .terminals
        .iter()
        .map(|x| airbalance::terminal_flow(model, o, x.id))
        .collect();
    // each stretch: its diameter (equivalent), flow, velocity
    let sized: Vec<(f64, f64, f64)> = t
        .stretches
        .iter()
        .enumerate()
        .map(|(i, s)| {
            let flow: f64 = below[i].iter().map(|&k| flow_of[k]).sum();
            let row = rows.iter().find(|r| r.id == s.id);
            let d = row.map_or(s.pipe.nominal_mm, |r| r.proposed_mm.unwrap_or(r.drawn_mm));
            let v = match row.and_then(|r| r.rect) {
                Some((w, h)) => flow / 3600.0 / (w * h / 1.0e6),
                _ => velocity(flow, d.max(1.0)),
            };
            (d, flow, v)
        })
        .collect();
    // the parts on the ducts: by the stretch they sit on
    let mut parts: Vec<Vec<(String, String)>> = vec![vec![]; t.stretches.len()];
    for e in model.iter() {
        let creabim_core::ElementKind::Valve(v) = &e.kind else {
            continue;
        };
        if v.kind_def().is_none_or(|k| k.terminal || k.nocalc) {
            continue;
        }
        let Some(pipe) = v.host(model) else {
            continue;
        };
        let floor = model.level(pipe.level).map_or(0.0, |l| l.elevation);
        let at = v.at(pipe) + glam::DVec3::Z * floor;
        let near = t
            .stretches
            .iter()
            .enumerate()
            .filter(|(_, s)| s.id == v.pipe)
            .map(|(i, s)| {
                let ab = s.b - s.a;
                let k = ((at - s.a).dot(ab) / ab.length_squared().max(1e-12)).clamp(0.0, 1.0);
                (i, (s.a + ab * k).distance(at))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1));
        if let Some((i, _)) = near {
            let name = v.kind_def().map_or(v.kind.clone(), |k| k.name.to_string());
            parts[i].push((v.kind.clone(), name));
        }
    }
    let supply = !is_exhaust(code);
    let mut out = vec![];
    for (k, term) in t.terminals.iter().enumerate() {
        let Some(last) = t.stretches.iter().position(|s| s.terminals.contains(&k)) else {
            continue;
        };
        let mut r = Route {
            terminal: term.id,
            name: term.name.clone(),
            length: 0.0,
            friction: 0.0,
            bends: 0,
            bends_pa: 0.0,
            parts_pa: 0.0,
            unknown: vec![],
            tees: 0,
            tees_pa: 0.0,
            tees_unknown: 0,
            reducers: 0,
            reducers_pa: 0.0,
            flow: flow_of[k],
            valve: None,
            valve_pa: 0.0,
            box_pa: 0.0,
        };
        if crate::recuperation::terminal_neck(model, &term.valve).is_some() {
            r.box_pa = crate::recuperation::box_loss(flow_of[k]);
        }
        if let Some(v) = crate::airvalves::of_terminal(model, &term.valve) {
            r.valve = Some(v);
            r.valve_pa = v.dp_open(flow_of[k]);
        }
        let mut i = Some(last);
        while let Some(s) = i {
            let st = &t.stretches[s];
            let (d, flow, v) = sized[s];
            let gp = st.pipe.pipe_type == "GP";
            r.length += st.length();
            r.friction += duct_friction(gp, flow, d.max(1.0)) * st.length();
            for (code, name) in &parts[s] {
                match ductlosses::part(code, d) {
                    Some(z) => r.parts_pa += z * ductlosses::dynamic(v),
                    None => {
                        if !r.unknown.contains(name) {
                            r.unknown.push(name.clone());
                        }
                    }
                }
            }
            if let Some(p) = st.parent {
                let ps = &t.stretches[p];
                if kids[p].len() > 1 {
                    r.tees += 1;
                    match tee_zeta(&t, &kids[p], &sized, p, s, supply) {
                        Some(z) => r.tees_pa += z * ductlosses::dynamic(sized[p].2),
                        None => r.tees_unknown += 1,
                    }
                } else {
                    let angle = turn(ps.b - ps.a, st.b - st.a);
                    if angle > 3.0 {
                        r.bends += 1;
                        // a GP duct's bend: ATREA gives no ζ, the
                        // ventilation design's assumption
                        let z = if gp {
                            crate::recuperation::Opts::default().zeta_bend
                                * ductlosses::bend(ductlosses::BendKind::Elbow, d, 1.0, angle)
                                / ductlosses::bend(ductlosses::BendKind::Elbow, d, 1.0, 90.0)
                        } else {
                            ductlosses::bend(limits.bends, d, limits.r_d, angle)
                        };
                        r.bends_pa += z * ductlosses::dynamic(v);
                    }
                    // a hose's spigot on a manifold is the manifold's: no ζ
                    let hose = gp || ps.pipe.pipe_type == "GP";
                    if (sized[p].0 - d).abs() > 0.5 && !hose {
                        r.reducers += 1;
                        // along the flow: from the unit on a supply, to
                        // it on an exhaust; to the faster velocity
                        let (from, to) = if supply {
                            (sized[p].0, d)
                        } else {
                            (d, sized[p].0)
                        };
                        let z = ductlosses::reducer(from, to, limits.reducer_mm);
                        r.reducers_pa += z * ductlosses::dynamic(sized[p].2.max(v));
                    }
                }
            }
            i = st.parent;
        }
        out.push(r);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_duct_takes_the_smallest_diameter_under_the_velocity() {
        // 150 m³/h at 2.5 m/s needs 146 mm: the series gives 160
        assert_eq!(round_for(150.0, 2.5), 160.0);
        assert!((velocity(150.0, 160.0) - 2.07).abs() < 0.01);
        // 300 m³/h at 4 m/s needs 163 mm: 200
        assert_eq!(round_for(300.0, 4.0), 200.0);
        assert_eq!(round_for(0.0, 2.5), 63.0);
    }

    #[test]
    fn a_rectangular_duct_takes_the_smallest_made_size_under_the_velocity() {
        // 1000 m³/h at 3 m/s needs 0,093 m²: 400×200 = 0,08 is too small,
        // 400×250 = 0,1 the smallest no higher than the drawn 300
        assert_eq!(rect_for(1000.0, 3.0, 300.0), (400.0, 250.0));
        assert!((rect_velocity(1000.0, 400.0, 250.0) - 2.78).abs() < 0.01);
        // drawn only 200 high: 500×200 = 0,1 keeps to it
        assert_eq!(rect_for(1000.0, 3.0, 200.0), (500.0, 200.0));
        // drawn only 100 high: 400×100 = 0,04 does not hold it, so the
        // smallest of any height
        assert_eq!(rect_for(1000.0, 3.0, 100.0), (400.0, 250.0));
        // 151 m³/h at 4,5 m/s: 200×100
        assert_eq!(rect_for(151.0, 4.5, 150.0), (200.0, 100.0));
        // the flat channels only for a duct drawn as flat as they
        assert_eq!(rect_for(60.0, 3.0, 50.0), (160.0, 40.0));
        assert_eq!(rect_for(80.0, 3.0, 50.0), (200.0, 50.0));
        assert_eq!(rect_for(80.0, 3.0, 200.0), (200.0, 100.0));
        // beyond the largest: the largest
        assert_eq!(rect_for(100_000.0, 3.0, 500.0), (2000.0, 2000.0));
        // the height made with a width nearest the one asked for
        assert_eq!(rect_height(400.0, 230.0), Some(250.0));
        assert_eq!(rect_height(160.0, 300.0), Some(40.0));
        assert_eq!(rect_height(350.0, 200.0), None);
        // equivalent round diameter of 500×250 per the usual formula ≈ 381
        assert!((rect_equivalent(500.0, 250.0) - 381.0).abs() < 2.0);
    }

    #[test]
    fn the_terminals_throttle_the_difference_to_the_worst_way() {
        let way = |friction: f64, bends_pa: f64| Route {
            terminal: ElementId::new(),
            name: String::new(),
            length: 0.0,
            friction,
            bends: 0,
            bends_pa,
            parts_pa: 0.0,
            unknown: vec![],
            tees: 0,
            tees_pa: 0.0,
            tees_unknown: 0,
            reducers: 0,
            reducers_pa: 0.0,
            flow: 60.0,
            valve: None,
            valve_pa: 0.0,
            box_pa: 0.0,
        };
        let t = throttle(&[way(20.0, 5.0), way(30.0, 8.4), way(10.0, 0.0)]);
        assert_eq!(t.len(), 3);
        assert!((t[0] - 13.4).abs() < 1e-9);
        assert_eq!(t[1], 0.0);
        assert!((t[2] - 28.4).abs() < 1e-9);
        assert!(throttle(&[]).is_empty());
        // with the extract valve Ø100 at 60 m³/h, fully open 17 Pa
        let v = crate::airvalves::get("SA-EFF-100-SW");
        let with = |friction: f64| Route {
            valve: v,
            valve_pa: v.unwrap().dp_open(60.0),
            ..way(friction, 0.0)
        };
        let ways = [with(40.0), with(13.0)];
        let t = throttle(&ways);
        assert_eq!(ways[0].setting(t[0]), Some(Ok(10.0)));
        // 27 Pa more: 44 Pa in all, the 0 mm setting
        assert_eq!(ways[1].setting(t[1]), Some(Ok(0.0)));
        // more than the most closed setting loses
        let short = with(0.0).setting(500.0).unwrap().unwrap_err();
        assert!((short - (517.0 - 137.0)).abs() < 1e-6);
        assert_eq!(way(1.0, 0.0).setting(5.0), None);
    }

    #[test]
    fn the_velocities_are_hazmukas_by_the_building() {
        let l = Limits::default();
        assert_eq!(l.of_system("VZP"), (4.5, 3.0));
        assert_eq!(l.of_system("VZO"), (3.5, 3.0));
        assert_eq!(l.most("VZP"), (6.0, 5.0));
        assert_eq!(l.most("VZO"), (4.5, 4.5));
        let p = Limits::of(Building::Public, &[]);
        assert_eq!(p.of_system("VZP"), (6.5, 4.5));
        assert_eq!(p.of_system("VZO"), (4.0, 4.0));
        // a house's 150 m³/h branch at 3 m/s: Ø160 (2,07 m/s), not Ø125
        assert_eq!(round_for(150.0, l.supply_branch), 160.0);
        // the user's table over the book's, a range at its top
        let t = creabim_core::fireparams::parse(
            "#table duct_velocities\n#columns part\tbuilding\tmean\tmax\nhlavne_stupacky\tobytna\t3,5-4\t5,5\n",
        );
        let own = Limits::of(Building::Residential, &t);
        assert!(own.own_table && !l.own_table);
        assert_eq!(own.of_system("VZP"), (4.0, 3.0));
        assert_eq!(own.most("VZP"), (5.5, 5.0));
        assert_eq!(top_of("3,5-4,5"), Some(4.5));
    }

    #[test]
    fn friction_is_about_what_the_charts_give() {
        // 300 m³/h in a 200 mm spiral duct: 2.65 m/s, about 0.45 Pa/m
        let r = friction(300.0, 200.0);
        assert!(r > 0.35 && r < 0.6, "{r}");
        assert_eq!(friction(0.0, 200.0), 0.0);
    }

    #[test]
    fn a_route_loses_by_friction_bends_and_dampers() {
        use creabim_core::mep::{Pipe, Valve};
        use creabim_core::{Document, Element, ElementKind, Room, Transaction};
        use glam::{DVec2, DVec3};
        let mut doc = Document::from_model(creabim_core::sample::sample_house());
        let level = doc.model().levels().next().unwrap().0.id;
        doc.commit(Transaction::new("room").insert(Element::new(
            "Obývacia izba",
            ElementKind::Room(Room::new(level, DVec2::new(8.0, 3.0))),
        )))
        .unwrap();
        let duct = |a: DVec3, b: DVec3| Pipe {
            level,
            system: "VZP".into(),
            start: a,
            end: b,
            pipe_type: "VZK".into(),
            nominal_mm: 160.0,
            outer_mm: 160.0,
            inner_mm: 159.0,
            height_mm: None,
            insulation_mm: 0.0,
            insulation_set: false,
            mark: None,
            marks: Vec::new(),
            turn45: None,
            fits: vec![],
        };
        // an L: 2 m, a 90° bend, 1 m to a diffuser of 100 m³/h; a fire
        // damper on the first leg
        let first = Element::new(
            "Duct",
            ElementKind::Pipe(duct(DVec3::new(8.0, 1.0, 2.7), DVec3::new(8.0, 3.0, 2.7))),
        );
        let second = Element::new(
            "Duct",
            ElementKind::Pipe(duct(DVec3::new(8.0, 3.0, 2.7), DVec3::new(9.0, 3.0, 2.7))),
        );
        let (a, b) = (first.id, second.id);
        let mut v = Valve::new(b, 1.0, "vyustP");
        v.flow_m3h = Some(100.0);
        doc.commit(
            Transaction::new("ducts")
                .insert(first)
                .insert(second)
                .insert(Element::new("Diffuser", ElementKind::Valve(v)))
                .insert(Element::new(
                    "Damper",
                    ElementKind::Valve(Valve::new(a, 0.5, "klapkaPoz")),
                ))
                .insert(Element::new(
                    "Silencer",
                    ElementKind::Valve(Valve::new(a, 0.3, "tlmic")),
                )),
        )
        .unwrap();
        let o = heatloss::Opts::default();
        let limits = Limits::default();
        let rows = size(doc.model(), "VZP", &o, limits).unwrap();
        // 100 m³/h at 3 m/s: Ø125 proposed; take the drawn Ø160
        let drawn: Vec<Row> = rows
            .into_iter()
            .map(|mut r| {
                r.proposed_mm = Some(160.0);
                r
            })
            .collect();
        let r = routes(doc.model(), "VZP", &o, limits, &drawn);
        assert_eq!(r.len(), 1);
        let r = &r[0];
        let pd = ductlosses::dynamic(velocity(100.0, 160.0));
        assert!((r.length - 3.0).abs() < 1e-9);
        assert!((r.friction - 3.0 * friction(100.0, 160.0)).abs() < 1e-9);
        assert_eq!((r.bends, r.tees, r.reducers), (1, 0, 0));
        assert!((r.bends_pa - 0.205 * pd).abs() < 1e-6);
        assert!((r.parts_pa - 1.55 * pd).abs() < 1e-6);
        assert_eq!(r.unknown, vec!["Tlmič hluku".to_string()]);
        assert!((r.total() - r.friction - 1.755 * pd).abs() < 1e-6);
    }

    #[test]
    fn a_route_loses_in_tees_and_reducers() {
        use creabim_core::mep::{Pipe, Valve};
        use creabim_core::{Document, Element, ElementKind, Room, Transaction};
        use glam::{DVec2, DVec3};
        let mut doc = Document::from_model(creabim_core::sample::sample_house());
        let level = doc.model().levels().next().unwrap().0.id;
        doc.commit(Transaction::new("room").insert(Element::new(
            "Obývacia izba",
            ElementKind::Room(Room::new(level, DVec2::new(8.0, 3.0))),
        )))
        .unwrap();
        let duct = |a: DVec3, b: DVec3, d: f64| Pipe {
            level,
            system: "VZP".into(),
            start: a,
            end: b,
            pipe_type: "VZK".into(),
            nominal_mm: d,
            outer_mm: d,
            inner_mm: d - 1.0,
            height_mm: None,
            insulation_mm: 0.0,
            insulation_set: false,
            mark: None,
            marks: Vec::new(),
            turn45: None,
            fits: vec![],
        };
        let z = 2.7;
        // a Ø200 main, on straight in Ø160 to 100 m³/h and then Ø125 to
        // the diffuser; a Ø125 branch at 90° to 50 m³/h
        let main = Element::new(
            "Duct",
            ElementKind::Pipe(duct(
                DVec3::new(8.0, 1.0, z),
                DVec3::new(8.0, 3.0, z),
                200.0,
            )),
        );
        let on = Element::new(
            "Duct",
            ElementKind::Pipe(duct(
                DVec3::new(8.0, 3.0, z),
                DVec3::new(8.0, 5.0, z),
                160.0,
            )),
        );
        let end = Element::new(
            "Duct",
            ElementKind::Pipe(duct(
                DVec3::new(8.0, 5.0, z),
                DVec3::new(8.0, 6.0, z),
                125.0,
            )),
        );
        let off = Element::new(
            "Duct",
            ElementKind::Pipe(duct(
                DVec3::new(8.0, 3.0, z),
                DVec3::new(9.0, 3.0, z),
                125.0,
            )),
        );
        let (e, f) = (end.id, off.id);
        let mut v1 = Valve::new(e, 1.0, "vyustP");
        v1.flow_m3h = Some(100.0);
        let mut v2 = Valve::new(f, 1.0, "vyustP");
        v2.flow_m3h = Some(50.0);
        doc.commit(
            Transaction::new("ducts")
                .insert(main)
                .insert(on)
                .insert(end)
                .insert(off)
                .insert(Element::new("A", ElementKind::Valve(v1)))
                .insert(Element::new("B", ElementKind::Valve(v2))),
        )
        .unwrap();
        let o = heatloss::Opts::default();
        let limits = Limits::default();
        let drawn: Vec<Row> = size(doc.model(), "VZP", &o, limits)
            .unwrap()
            .into_iter()
            .map(|mut r| {
                r.proposed_mm = Some(r.drawn_mm);
                r
            })
            .collect();
        let r = routes(doc.model(), "VZP", &o, limits, &drawn);
        assert_eq!(r.len(), 2);
        let v0 = velocity(150.0, 200.0);
        let a = r
            .iter()
            .find(|r| (r.length - 5.0).abs() < 1e-6)
            .expect("straight way");
        let b = r
            .iter()
            .find(|r| (r.length - 3.0).abs() < 1e-6)
            .expect("branch");
        assert_eq!((a.tees, a.reducers, a.tees_unknown), (1, 1, 0));
        assert_eq!((b.tees, b.reducers), (1, 0));
        let straight = ductlosses::tee(
            ductlosses::TeeKind::Branch,
            true,
            90.0,
            1.0 / 3.0,
            0.625,
            0.8,
        )
        .0;
        let branch = ductlosses::tee(
            ductlosses::TeeKind::Branch,
            true,
            90.0,
            1.0 / 3.0,
            0.625,
            0.8,
        )
        .1;
        assert!((a.tees_pa - straight * ductlosses::dynamic(v0)).abs() < 1e-9);
        assert!((b.tees_pa - branch * ductlosses::dynamic(v0)).abs() < 1e-9);
        assert!(
            b.tees_pa > a.tees_pa && a.tees_pa >= 0.0,
            "{} {}",
            a.tees_pa,
            b.tees_pa
        );
        // Ø160 → Ø125 narrowing as a sudden change, to the Ø125 velocity
        let zr = ductlosses::reducer(160.0, 125.0, 0.0);
        assert!(zr > 0.0);
        assert!((a.reducers_pa - zr * ductlosses::dynamic(velocity(100.0, 125.0))).abs() < 1e-9);
        assert!((a.total() - a.friction - a.tees_pa - a.reducers_pa).abs() < 1e-9);
    }
}
