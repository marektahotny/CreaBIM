//! STN 73 6655 (výpočet vnútorných vodovodov) in the water calculations:
//! the fixtures' QA and pmin,Fl (table 1), the simultaneity φ (table 3),
//! the pressure flushers counted by table 2, the velocities (table 4),
//! the ζ of fittings (table 8) and single values of its clauses, read
//! from the norm tables the user loads (Manage › Norm tables; the tables
//! are the user's licensed copy, never part of the program). Without
//! them PilonHydraulika's values stand in and the result says so.

use crate::circulation::CircSettings;
use crate::settings::Settings;
use creabim_core::fireparams::{self, ParamTable};
use creabim_core::Model;

/// Table 1: columns `key`, `dn`, `qa` (l/s), `pmin` (kPa), `text`.
pub const QA: &str = "water_qa";
/// Table 3: columns `key`, `phi`, `text`.
pub const PHI: &str = "water_phi";
/// Table 4: columns `key`, `rec` (the recommended velocity, its upper
/// end), `max`, `text`; rows `ostatne`, `hluk`, `poziarny`, `cirk_med`,
/// `cirk_ine`.
pub const VELOCITY: &str = "water_v";
/// Table 8: columns `key`, `15`, `20`, `25`, `32`, `40`, `50` (the DN,
/// ≤ 15 and ≥ 50 at the ends), `text`; rows `koleno90`, `koleno45`,
/// `odbocenie`, `priechod`, `redukcia`.
pub const ZETA: &str = "water_zeta";
/// Single values: rows `hot_c` (4.8 a), `dt_circ` (4.9), `pmin_hose`
/// (table 1 footnote a), `flushers_from` and `flushers_share` (table 2),
/// `local_factor` (formula 14), `valve_ra` (7.2.1), `c_wh` and `rho_kg_l`
/// (5.5.2). Columns `key`, `value`, `text`.
pub const FACTORS: &str = "water_factors";
/// The tables of the norm.
pub const TABLES: [&str; 5] = [QA, PHI, VELOCITY, ZETA, FACTORS];

/// The norm's tables for model `model`: the project's, else the
/// application's.
pub fn tables_of(model: &Model) -> Vec<ParamTable> {
    let own = model
        .project_info()
        .map(|(_, p)| p.fire_params.clone())
        .unwrap_or_default();
    fireparams::effective(&own)
        .into_iter()
        .filter(|t| TABLES.contains(&t.id.as_str()))
        .collect()
}

fn table<'a>(tables: &'a [ParamTable], id: &str) -> Option<&'a ParamTable> {
    tables.iter().find(|t| t.id == id && !t.rows.is_empty())
}

fn value(tables: &[ParamTable], id: &str, key: &str, col: &str) -> Option<f64> {
    fireparams::number(table(tables, id)?.cell(key, col))
}

/// A single value of table [`FACTORS`].
pub fn factor(tables: &[ParamTable], key: &str) -> Option<f64> {
    value(tables, FACTORS, key, "value")
}

/// The columns of table [`ZETA`], DN.
const DN: [f64; 6] = [15.0, 20.0, 25.0, 32.0, 40.0, 50.0];

/// ζ of the fittings of table 8 by DN.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct NormZeta {
    pub elbow90: Option<[f64; 6]>,
    pub elbow45: Option<[f64; 6]>,
    pub tee_branch: Option<[f64; 6]>,
    pub tee_through: Option<[f64; 6]>,
    pub reducer: Option<[f64; 6]>,
}

impl NormZeta {
    /// The column for a pipe of inner diameter `inner_mm`: the first DN
    /// it does not exceed (a millimetre given), else DN 50.
    pub fn column(inner_mm: f64) -> usize {
        DN.iter()
            .position(|dn| inner_mm <= dn + 1.0)
            .unwrap_or(DN.len() - 1)
    }

    pub fn at(row: &Option<[f64; 6]>, inner_mm: f64) -> Option<f64> {
        row.map(|r| r[Self::column(inner_mm)])
    }
}

fn zeta_row(tables: &[ParamTable], key: &str) -> Option<[f64; 6]> {
    let t = table(tables, ZETA)?;
    let mut r = [0.0; 6];
    for (i, dn) in DN.iter().enumerate() {
        r[i] = fireparams::number(t.cell(key, &format!("{dn}")))?;
    }
    Some(r)
}

/// The tables `tables` lacks.
fn missing(tables: &[ParamTable]) -> Vec<String> {
    TABLES
        .iter()
        .filter(|id| table(tables, id).is_none())
        .map(|id| id.to_string())
        .collect()
}

/// `s` with the values of STN 73 6655 from `tables`, where they are.
pub fn apply(s: &mut Settings, tables: &[ParamTable]) {
    let w = &mut s.water;
    w.norm_missing = missing(tables);
    if let Some(t) = factor(tables, "hot_c") {
        w.hot_c = t;
    }
    if let Some(v) = value(tables, VELOCITY, "ostatne", "rec") {
        w.v_max_distribution = v;
    }
    if let Some(v) = value(tables, VELOCITY, "ostatne", "max") {
        w.v_max_connection = v;
    }
    if let (Some(from), Some(share)) = (
        factor(tables, "flushers_from"),
        factor(tables, "flushers_share"),
    ) {
        w.flushers = Some(crate::peak_flow::Flushers {
            half_from: from.round().max(1.0) as usize,
            share,
        });
    }
    let hose = factor(tables, "pmin_hose");
    for r in s
        .fixtures
        .iter_mut()
        .chain(std::iter::once(&mut s.unknown_fixture))
    {
        if !r.norm_qa.is_empty() {
            if let Some(q) = value(tables, QA, &r.norm_qa, "qa") {
                r.qa_stn = q;
            }
            if let Some(p) = value(tables, QA, &r.norm_qa, "pmin") {
                r.min_pressure_kpa = p;
            }
        }
        if r.hose {
            if let Some(h) = hose {
                r.min_pressure_kpa = r.min_pressure_kpa.max(h);
            }
        }
        if !r.norm_phi.is_empty() {
            if let Some(f) = value(tables, PHI, &r.norm_phi, "phi") {
                r.phi = f;
            }
        }
    }
    s.zeta.norm = NormZeta {
        elbow90: zeta_row(tables, "koleno90"),
        elbow45: zeta_row(tables, "koleno45"),
        tee_branch: zeta_row(tables, "odbocenie"),
        tee_through: zeta_row(tables, "priechod"),
        reducer: zeta_row(tables, "redukcia"),
    };
}

/// The water settings of model `model`: the defaults with the norm's
/// values.
pub fn settings(model: &Model) -> Settings {
    let mut s = Settings::default();
    apply(&mut s, &tables_of(model));
    s
}

/// `c` with the values of STN 73 6655 from `tables`, where they are.
pub fn apply_circ(c: &mut CircSettings, tables: &[ParamTable]) {
    // annex A with α of vyhláška č. 14/2016 Z. z. (George 2026-12-02)
    c.ql_annex_a = true;
    c.norm_tables = table(tables, FACTORS).is_some() && table(tables, VELOCITY).is_some();
    if let Some(t) = factor(tables, "hot_c") {
        c.hot_c = t;
    }
    if let Some(t) = factor(tables, "dt_circ") {
        c.dt = t;
    }
    if let Some(v) = value(tables, VELOCITY, "cirk_ine", "rec") {
        c.vmax = v;
    }
    if let Some(f) = factor(tables, "local_factor") {
        c.local_share = (f - 1.0).max(0.0);
    }
    if let Some(p) = factor(tables, "valve_ra") {
        c.valve_min_kpa = p;
    }
    if let (Some(cw), Some(rho)) = (factor(tables, "c_wh"), factor(tables, "rho_kg_l")) {
        c.heat_capacity = Some((cw, rho));
    }
}

/// The velocities of table 4 a water pipe is held to: the recommended
/// one and the most, in rooms with no demand on noise (`ostatne`) and,
/// where the table gives it, in rooms that ask for a low noise level
/// (`hluk`). Without the table PilonHydraulika's 1,5 and 2,0 m/s stand
/// in (`norm` false).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VelocityLimits {
    pub rec: f64,
    pub max: f64,
    pub quiet: Option<(f64, f64)>,
    pub norm: bool,
}

impl VelocityLimits {
    /// How velocity `v` (m/s) stands: `None` within the recommended one,
    /// `Some(false)` over it but within the most, `Some(true)` over the
    /// most.
    pub fn over(&self, v: f64) -> Option<bool> {
        // as shown, to two places
        let v = (v * 100.0).round() / 100.0;
        if v > self.max + 1e-9 {
            Some(true)
        } else if v > self.rec + 1e-9 {
            Some(false)
        } else {
            None
        }
    }
}

/// The velocity limits of table 4 for model `model`.
pub fn velocity_limits(model: &Model) -> VelocityLimits {
    limits_of(&tables_of(model))
}

fn limits_of(tables: &[ParamTable]) -> VelocityLimits {
    let rec = value(tables, VELOCITY, "ostatne", "rec");
    let max = value(tables, VELOCITY, "ostatne", "max");
    let quiet = value(tables, VELOCITY, "hluk", "rec").zip(value(tables, VELOCITY, "hluk", "max"));
    VelocityLimits {
        rec: rec.unwrap_or(1.5),
        max: max.unwrap_or(2.0),
        quiet,
        norm: rec.is_some() && max.is_some(),
    }
}

/// The circulation settings of model `model`.
pub fn circ_settings(model: &Model) -> CircSettings {
    let mut c = CircSettings::default();
    apply_circ(&mut c, &tables_of(model));
    c
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Made-up numbers in the shape of the tables: the tests check the
    /// plumbing, not the norm.
    fn tables() -> Vec<ParamTable> {
        fireparams::parse(
            "#table water_qa\n#columns key\tdn\tqa\tpmin\ttext\n\
             bateria_umyvadlo\t15\t0,7\t110\tx\n\
             vytokovy_ventil_15\t15\t0,6\t40\tx\n\
             #table water_phi\n#columns key\tphi\ttext\numyvadlo\t0,9\tx\n\
             #table water_v\n#columns key\trec\tmax\ttext\nostatne\t1,4\t1,9\tx\ncirk_ine\t0,9\t\tx\n\
             #table water_zeta\n#columns key\t15\t20\t25\t32\t40\t50\ttext\n\
             koleno90\t9\t8\t7\t6\t5\t4\tx\n\
             #table water_factors\n#columns key\tvalue\ttext\n\
             hot_c\t61\tx\ndt_circ\t4\tx\npmin_hose\t120\tx\n\
             flushers_from\t4\tx\nflushers_share\t0,5\tx\nlocal_factor\t1,2\tx\n\
             valve_ra\t7\tx\nc_wh\t1,1\tx\nrho_kg_l\t0,9\tx\n",
        )
    }

    #[test]
    fn the_norm_tables_set_the_fixtures_velocities_and_fittings() {
        let mut s = Settings::default();
        apply(&mut s, &tables());
        assert!(s.water.norm_missing.is_empty());
        assert_eq!(s.water.hot_c, 61.0);
        assert_eq!(
            (s.water.v_max_distribution, s.water.v_max_connection),
            (1.4, 1.9)
        );
        let basin = s.fixtures.iter().find(|r| r.name == "Umývadlo").unwrap();
        assert_eq!(
            (basin.qa_stn, basin.min_pressure_kpa, basin.phi),
            (0.7, 110.0, 0.9)
        );
        // a garden tap takes the hose's pressure
        let tap = s.fixtures.iter().find(|r| r.hose).unwrap();
        assert_eq!((tap.qa_stn, tap.min_pressure_kpa), (0.6, 120.0));
        assert_eq!(NormZeta::at(&s.zeta.norm.elbow90, 12.0), Some(9.0));
        assert_eq!(NormZeta::at(&s.zeta.norm.elbow90, 20.0), Some(8.0));
        assert_eq!(NormZeta::at(&s.zeta.norm.elbow90, 80.0), Some(4.0));
        assert_eq!(s.water.flushers.unwrap().half_from, 4);
        let mut c = CircSettings::default();
        apply_circ(&mut c, &tables());
        assert!(c.norm_tables);
        assert_eq!(
            (c.hot_c, c.dt, c.vmax, c.valve_min_kpa),
            (61.0, 4.0, 0.9, 7.0)
        );
        assert!((c.local_share - 0.2).abs() < 1e-12);
        assert_eq!(c.heat_capacity, Some((1.1, 0.9)));
    }

    #[test]
    fn without_the_tables_the_result_says_so() {
        let mut s = Settings::default();
        apply(&mut s, &[]);
        assert_eq!(s.water.norm_missing.len(), TABLES.len());
        assert_eq!(s.water.hot_c, Settings::default().water.hot_c);
    }

    #[test]
    fn a_velocity_over_the_recommended_one_is_flagged() {
        let l = limits_of(&tables());
        assert_eq!((l.rec, l.max, l.quiet, l.norm), (1.4, 1.9, None, true));
        assert_eq!(l.over(1.4), None);
        // 1,404 shows as 1,40
        assert_eq!(l.over(1.404), None);
        assert_eq!(l.over(1.45), Some(false));
        assert_eq!(l.over(1.95), Some(true));
        let bare = limits_of(&[]);
        assert_eq!((bare.rec, bare.max, bare.norm), (1.5, 2.0, false));
    }
}
