//! Sizing of the ventilation ducts drawn, by the velocity of the air:
//! every stretch carries the air of the terminals beyond it
//! ([`crate::airbalance::terminal_flow`]); a round duct takes the
//! smallest diameter of the series (STN EN 1506) that keeps the air at
//! or under the velocity recommended, a rectangular one is checked as it
//! is. The velocities are table "Doporučené rychlosti proudění ve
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

use crate::{airbalance, heatloss, tree};
use creabim_core::fireparams::{number, ParamTable};
use creabim_core::{ElementId, Model};

/// The diameters round ducts are made in, mm (STN EN 1506).
pub const ROUND_MM: [f64; 12] = [
    63.0, 80.0, 100.0, 125.0, 160.0, 200.0, 250.0, 315.0, 400.0, 500.0, 630.0, 800.0,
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
    /// A rectangular duct: checked as drawn.
    pub rect: Option<(f64, f64)>,
    /// The diameter drawn (a rectangular duct's equivalent), mm, and
    /// the air's velocity in it, m/s.
    pub drawn_mm: f64,
    pub v_drawn: f64,
    /// The diameter proposed, mm, the velocity and the friction loss in
    /// it, Pa/m; none for a rectangular duct.
    pub proposed_mm: Option<f64>,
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

/// The smallest diameter of the series that keeps `flow_m3h` at or under
/// `v_max`.
pub fn round_for(flow_m3h: f64, v_max: f64) -> f64 {
    ROUND_MM
        .iter()
        .copied()
        .find(|d| velocity(flow_m3h, *d) <= v_max + 1e-9)
        .unwrap_or(ROUND_MM[ROUND_MM.len() - 1])
}

/// The ducts of air system `code`, sized; none when it has no ducts.
pub fn size(model: &Model, code: &str, o: &heatloss::Opts, limits: Limits) -> Option<Vec<Row>> {
    let t = tree::build(model, code)?;
    let below = t.terminals_below();
    let kids = t.children();
    let flow_of: Vec<f64> = t
        .terminals
        .iter()
        .map(|x| airbalance::terminal_flow(model, o, x.id))
        .collect();
    let mut rows = vec![];
    for (id, stretches) in t.by_pipe() {
        let flow = stretches
            .iter()
            .map(|&i| below[i].iter().map(|&k| flow_of[k]).sum::<f64>())
            .fold(0.0, f64::max);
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
            Some((w, h)) => {
                // the equivalent diameter for the same friction
                let de = 1.3 * (w * h).powf(0.625) / (w + h).powf(0.25);
                (de, flow / 3600.0 / (w * h / 1.0e6))
            }
            None => (pipe.nominal_mm, velocity(flow, pipe.nominal_mm.max(1.0))),
        };
        let proposed_mm = rect.is_none().then(|| round_for(flow, limit));
        let d = proposed_mm.unwrap_or(drawn_mm);
        rows.push(Row {
            id,
            flow_m3h: flow,
            length,
            branch,
            rect,
            drawn_mm,
            v_drawn,
            proposed_mm,
            v: if rect.is_some() {
                v_drawn
            } else {
                velocity(flow, d)
            },
            r_pa_m: friction(flow, d),
            limit,
            max,
        });
    }
    Some(rows)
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
}
