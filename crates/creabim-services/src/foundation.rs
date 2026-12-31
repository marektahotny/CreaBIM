//! Strip and pad footings by STN 73 1001 (04/2010) "Geotechnické
//! konštrukcie. Zakladanie stavieb", the norm STN EN 1997-1/NA sends the
//! bearing resistance and the settlement to in Slovakia (NA.3: annex D
//! of EN 1997-1 is not used; design approach 2 – NA.2.12). George
//! 2026-12-12: "mam otvorenu stn-73-1001".
//!
//! For each footing of the take-down:
//! - the depth of its underside under the adjusted terrain (the model's
//!   terrain at it, else the level typed) against the least depth
//!   (4.2.1.1.1: 0,8 m on soils, 0,4 m protected from frost, 1,6 m on
//!   volume-unstable soils);
//! - the soil over its ledges (what it is wider than the wall or column
//!   on it, up to the terrain) as permanent load;
//! - the contact pressure σd = Vd/A (3) with Vd by STN EN 1990 (6.10,
//!   set A1 = the statics' γ and ψ) against Rd: drained (10)–(23) and,
//!   with cu given, undrained (9), the smaller governing; rock R1–R6 by
//!   (24); groundwater by 4.2.1.1.2(6); or the survey's own Rd typed;
//! - the settlement (27)–(29) under the characteristic point (4.2.2(9)),
//!   the footing's own stress by table A.3, the other footings' by the
//!   corner formula A.1.2.1 summed over rectangles, down to where
//!   σz = m·σor (table 1); the building's mean settlement and the worst
//!   |Δs|/L between two footings against table 2. In the first
//!   geotechnical category the settlement is not checked (4.2.2(2)).
//!
//! Not yet: moments and horizontal forces into the footings (the take-down
//! carries none: the load is centric, θ = 0, no sliding check), sloping
//! terrain (j = 1), layered subsoil (one soil from the survey: the norm
//! then wants it individually, 4.2.1.1.2(8)).
//!
//! Every value of the norm comes from the project's tables (private, user
//! licensed, pbs/statika-parametre.tsv, `stat_geo1001_*`): one missing
//! stops the check and is named, never guessed. The soil's parameters
//! come from the geological survey (Settings › soil).

use crate::statics::{self, value, Load, PointKind, Settings, TakeDown};
use creabim_core::fireparams::ParamTable;
use creabim_core::site::SiteForm;
use creabim_core::{ElementId, ElementKind, Model};
use glam::DVec2;
use serde::{Deserialize, Serialize};
use std::f64::consts::PI;

pub const T_RULES: &str = "stat_geo1001_rules";
pub const T_ZONE: &str = "stat_geo1001_zone";
pub const T_ROCK_R: &str = "stat_geo1001_rock_r";
pub const T_ROCK_P: &str = "stat_geo1001_rock_p";
pub const T_M: &str = "stat_geo1001_m";
pub const T_SETTLE_LIM: &str = "stat_geo1001_settle_lim";
pub const T_CORNER: &str = "stat_geo1001_corner";
pub const T_CHAR: &str = "stat_geo1001_char";
/// Water's unit weight (STN EN 1991-1-1, annex A) is read from here.
pub const T_UNIT_WEIGHT: &str = "stat_unit_weight";

pub const TABLES: [&str; 8] = [
    T_RULES,
    T_ZONE,
    T_ROCK_R,
    T_ROCK_P,
    T_M,
    T_SETTLE_LIM,
    T_CORNER,
    T_CHAR,
];

/// The columns of tables A.2 and A.3 with their L/B.
const LB_COLS: [(&str, f64); 7] = [
    ("L1", 1.0),
    ("L1_5", 1.5),
    ("L2", 2.0),
    ("L3", 3.0),
    ("L5", 5.0),
    ("L10", 10.0),
    ("Linf", f64::INFINITY),
];

/// The ground under the building, from the geological survey.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Soil {
    /// Its class by STN 72 1001 (F1…F8, S1…S5, G1…G5, R1…R6); empty none.
    pub class: String,
    /// The survey's name of it (e.g. "F6 íl so strednou plasticitou").
    pub description: String,
    /// φk, degrees.
    pub phi: Option<f64>,
    /// ck, kPa.
    pub c: Option<f64>,
    /// cu,k (undrained), kPa: given, the undrained bearing (9) is checked
    /// too.
    pub cu: Option<f64>,
    /// γ, kN/m³.
    pub gamma: Option<f64>,
    /// Edef, MPa, and Poisson's ν: for the settlement.
    pub edef: Option<f64>,
    pub nu: Option<f64>,
    /// A fine soil not overconsolidated, of soft or stiff consistency
    /// (with Edef under the table's limit: m = 0,1, table 1).
    pub soft: bool,
    /// The groundwater level, m against ±0,000; none: out of reach.
    pub water: Option<f64>,
    /// Rock: its strength σc, MPa, and how dense its joints are (a key
    /// of [`T_ROCK_P`]).
    pub sigma_c: Option<f64>,
    pub joints: String,
    /// The adjusted terrain, m against ±0,000, where the model has no
    /// terrain over a footing.
    pub terrain: Option<f64>,
    /// The original terrain, m against ±0,000, for the original stress
    /// σor of the settlement: none is the adjusted one.
    pub original: Option<f64>,
    /// The ground is protected from frost (or the building is temporary):
    /// least depth 0,4 m; volume-unstable soil: 1,6 m.
    pub frost_protected: bool,
    pub unstable: bool,
    /// The kind of building for the limit settlements, a key of
    /// [`T_SETTLE_LIM`]; empty none.
    pub building: String,
    /// The geotechnical category, 1 or 2 (3.2).
    pub category: u8,
    /// No survey yet: the soil is the designer's assumption, prescribed
    /// for the construction (George 2026-12-16: "predpíšeme ju do
    /// projektu, s čím bolo počítané a že ak nebude splnené pri
    /// realizácii, tak sa bude musieť prepočítať").
    pub assumed: bool,
    /// The least depth of the footings' underside below the original
    /// (undisturbed, "rastlý") terrain, m, prescribed with the bearing Rd
    /// where no survey is at hand – a statician's report George sent
    /// 2026-12-16: "Základové pásy sú navrhnuté pre únosnosť základovej
    /// zeminy Rdt = 250 kPa v hĺbke min. 1,00 m do rastlého terénu."
    pub natural_depth: Option<f64>,
}

/// What a soil assumed with no survey starts from: the bearing Rd, kPa,
/// and the least depth below the original terrain, m, of the
/// statician's report George sent 2026-12-16 (see [`Soil::natural_depth`]).
pub const PRESCRIBED_RD: f64 = 250.0;
pub const PRESCRIBED_DEPTH: f64 = 1.0;

impl Default for Soil {
    fn default() -> Self {
        Self {
            class: String::new(),
            description: String::new(),
            phi: None,
            c: None,
            cu: None,
            gamma: None,
            edef: None,
            nu: None,
            soft: false,
            water: None,
            sigma_c: None,
            joints: String::new(),
            terrain: None,
            original: None,
            frost_protected: false,
            unstable: false,
            building: String::new(),
            category: 2,
            assumed: false,
            natural_depth: None,
        }
    }
}

impl Soil {
    /// A rock (R1–R6).
    pub fn is_rock(&self) -> bool {
        self.class.trim().starts_with('R')
    }

    /// A coarse soil of the wider shear zone (S1–S3, G1–G3: 4.2.1.1.2(5)).
    pub fn coarse(&self) -> bool {
        matches!(self.class.trim(), "S1" | "S2" | "S3" | "G1" | "G2" | "G3")
    }
}

/// The guiding values of soils by class and state (the withdrawn STN 73
/// 1001:1987 and the GEO5 catalogue, from secondary sources – see the
/// table's #edition) to start a soil assumed with no survey from.
pub const T_SOILS: &str = "stat_geo1987_soils";

/// One row of [`T_SOILS`]: ranges min–max where the source gives one.
#[derive(Clone, Debug, PartialEq)]
pub struct SoilPreset {
    pub key: String,
    pub class: String,
    pub state: String,
    pub name: String,
    pub gamma: Option<f64>,
    pub nu: Option<f64>,
    pub phi: Option<(f64, f64)>,
    pub c: Option<(f64, f64)>,
    pub cu: Option<f64>,
    pub edef: Option<(f64, f64)>,
    pub source: String,
    /// The tabular design bearing Rdt, kPa, where the source gives one,
    /// and what it holds for (depth, width).
    pub rdt: Option<f64>,
    pub rdt_note: String,
}

impl SoilPreset {
    /// What the picker shows: "F6 tuhá – íl … (GEO5 podľa …)".
    pub fn label(&self) -> String {
        // no source shown (George 2026-12-16 "zdroje nemusíš písať"): the
        // values themselves tell rows of one class and state apart
        let num = |v: f64| {
            let t = format!("{v:.2}");
            t.trim_end_matches('0')
                .trim_end_matches('.')
                .replace('.', ",")
        };
        let mut v: Vec<String> = vec![];
        if let Some(p) = self.phi {
            v.push(format!("φ {}°", num(p.0)));
        }
        if let Some(c) = self.c {
            v.push(format!("c {}", num(c.0)));
        }
        if let Some(e) = self.edef {
            v.push(format!("Edef {}", num(e.0)));
        }
        if let Some(r) = self.rdt {
            v.push(format!("Rdt {}", num(r)));
        }
        let mut t = format!("{} {} – {}", self.class, self.state, self.name);
        if !v.is_empty() {
            t = format!("{t}: {}", v.join(", "));
        }
        t
    }

    /// Fill the soil with it: the cautious lower bounds of the ranges
    /// (STN EN 1997-1, 2.4.5.2(2)); what the source does not give is
    /// cleared, to be entered from the survey.
    pub fn apply(&self, soil: &mut Soil) {
        soil.class = self.class.clone();
        soil.description = format!("{}, {}", self.name, self.state);
        soil.gamma = self.gamma;
        soil.nu = self.nu;
        soil.phi = self.phi.map(|r| r.0);
        soil.c = self.c.map(|r| r.0);
        soil.cu = self.cu;
        soil.edef = self.edef.map(|r| r.0);
        soil.soft = self.class.starts_with('F')
            && (self.state.starts_with("mäkk") || self.state.starts_with("tuh"));
    }
}

/// The rows of [`T_SOILS`].
pub fn presets(tables: &[ParamTable]) -> Vec<SoilPreset> {
    let Some(t) = tables.iter().find(|t| t.id == T_SOILS) else {
        return vec![];
    };
    let col = |r: &Vec<String>, name: &str| -> String {
        t.column(name)
            .and_then(|i| r.get(i))
            .map(|v| v.trim().to_string())
            .unwrap_or_default()
    };
    let num = |r: &Vec<String>, name: &str| creabim_core::fireparams::number(&col(r, name));
    let range = |r: &Vec<String>, a: &str, b: &str| match (num(r, a), num(r, b)) {
        (Some(x), Some(y)) => Some((x.min(y), x.max(y))),
        (Some(x), None) | (None, Some(x)) => Some((x, x)),
        _ => None,
    };
    t.rows
        .iter()
        .filter(|r| !r.is_empty() && !r[0].trim().is_empty())
        .map(|r| SoilPreset {
            key: r[0].trim().to_string(),
            class: col(r, "class"),
            state: col(r, "state"),
            name: col(r, "name"),
            gamma: num(r, "gamma"),
            nu: num(r, "nu"),
            phi: range(r, "phi_min", "phi_max"),
            c: range(r, "c_min", "c_max"),
            cu: num(r, "cu"),
            edef: range(r, "edef_min", "edef_max"),
            source: col(r, "source"),
            rdt: num(r, "rdt"),
            rdt_note: col(r, "rdt_note"),
        })
        .collect()
}

/// The soil classes to choose from: those of table 1 and the rocks.
pub fn classes(tables: &[ParamTable]) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = statics::keys(tables, T_M)
        .into_iter()
        .filter(|(k, _)| k != "F_soft")
        .collect();
    out.extend(statics::keys(tables, T_ROCK_R));
    out
}

// ------------------------------------------------------------ the rules

/// The norm's values the check reads.
#[derive(Clone, Debug, PartialEq)]
pub struct Rules {
    pub gk1_column: f64,
    pub gk1_wall: f64,
    pub depth_frost: f64,
    pub depth_frost_protected: f64,
    pub depth_unstable: f64,
    pub gamma_r: f64,
    pub gamma_cu: f64,
    pub gamma_phi: f64,
    pub gamma_c: f64,
    pub gamma_gamma: f64,
    pub u_sc_k: f64,
    pub u_sc_square: f64,
    pub ng_k: f64,
    pub sc_k: f64,
    pub sg_k: f64,
    pub dc_k: f64,
    pub dq_k: f64,
    pub char_point: f64,
    pub rock_gamma_r: f64,
    pub rock_gamma_m: f64,
    /// zs, ls, gw (× B) for the coarse soils and the others.
    pub zone_coarse: [f64; 3],
    pub zone_other: [f64; 3],
    pub gamma_w: f64,
}

impl Rules {
    pub fn of(tables: &[ParamTable]) -> Result<Rules, Vec<String>> {
        let mut miss: Vec<String> = vec![];
        let mut v = |id: &str, key: &str, col: &str| -> f64 {
            match value(tables, id, key, col) {
                Some(x) => x,
                None => {
                    let s = format!("{id}: {key} ({col})");
                    if !miss.contains(&s) {
                        miss.push(s);
                    }
                    f64::NAN
                }
            }
        };
        let mut r = |k: &str| v(T_RULES, k, "value");
        let rules = Rules {
            gk1_column: r("gk1_column"),
            gk1_wall: r("gk1_wall"),
            depth_frost: r("depth_frost"),
            depth_frost_protected: r("depth_frost_protected"),
            depth_unstable: r("depth_unstable"),
            gamma_r: r("gamma_R"),
            gamma_cu: r("gamma_cu"),
            gamma_phi: r("gamma_phi"),
            gamma_c: r("gamma_c"),
            gamma_gamma: r("gamma_gamma"),
            u_sc_k: r("u_sc_k"),
            u_sc_square: r("u_sc_square"),
            ng_k: r("d_ng_k"),
            sc_k: r("d_sc_k"),
            sg_k: r("d_sg_k"),
            dc_k: r("d_dc_k"),
            dq_k: r("d_dq_k"),
            char_point: r("char_point"),
            rock_gamma_r: r("rock_gamma_R"),
            rock_gamma_m: r("rock_gamma_M"),
            zone_coarse: [
                v(T_ZONE, "coarse", "zs"),
                v(T_ZONE, "coarse", "ls"),
                v(T_ZONE, "coarse", "gw"),
            ],
            zone_other: [
                v(T_ZONE, "other", "zs"),
                v(T_ZONE, "other", "ls"),
                v(T_ZONE, "other", "gw"),
            ],
            gamma_w: v(T_UNIT_WEIGHT, "water", "gamma_max"),
        };
        if miss.is_empty() {
            Ok(rules)
        } else {
            Err(miss)
        }
    }

    fn zone(&self, soil: &Soil) -> [f64; 3] {
        if soil.coarse() {
            self.zone_coarse
        } else {
            self.zone_other
        }
    }
}

/// A fraction or a number of a cell ("1/3", "0,8").
pub fn fraction(text: &str) -> Option<f64> {
    let t = text.trim();
    match t.split_once('/') {
        Some((a, b)) => {
            let (a, b) = (
                creabim_core::fireparams::number(a)?,
                creabim_core::fireparams::number(b)?,
            );
            (b != 0.0).then_some(a / b)
        }
        None => creabim_core::fireparams::number(t),
    }
}

// ----------------------------------------------------- the bearing (10)

/// The bearing capacity factors (11)–(14) at φd, degrees.
pub fn factors(phi_d: f64, ng_k: f64) -> (f64, f64, f64) {
    let p = phi_d.to_radians();
    let nq = (PI / 4.0 + p / 2.0).tan().powi(2) * (PI * p.tan()).exp();
    // (11), and π + 2 at φd = 0 – its limit (the norm's (12))
    let nc = if phi_d > 1e-9 {
        (nq - 1.0) / p.tan()
    } else {
        PI + 2.0
    };
    let ng = ng_k * (nq - 1.0) * p.tan();
    (nc, nq, ng)
}

/// The inputs of one bearing calculation: B ≤ L, m; D, m; q' the
/// effective overburden at the underside, kPa; γ under it (effective),
/// kN/m³; the design φd (°), cd (kPa).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bearing {
    pub b: f64,
    pub l: f64,
    pub d: f64,
    pub q: f64,
    pub gamma: f64,
    pub phi_d: f64,
    pub c_d: f64,
}

/// The parts of (10), for the steps shown.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Drained {
    pub nc: f64,
    pub nq: f64,
    pub ng: f64,
    pub sc: f64,
    pub sq: f64,
    pub sg: f64,
    pub dc: f64,
    pub dq: f64,
    /// Rd, kPa.
    pub rd: f64,
}

/// The drained design bearing resistance (10), kPa, the load vertical
/// (i = 1) and the terrain level (j = 1).
pub fn drained(r: &Rules, x: &Bearing) -> Drained {
    let (nc, nq, ng) = factors(x.phi_d, r.ng_k);
    let ratio = (x.b / x.l).clamp(0.0, 1.0);
    let sin = x.phi_d.to_radians().sin();
    let sc = 1.0 + r.sc_k * ratio;
    let sq = 1.0 + ratio * sin;
    let sg = 1.0 - r.sg_k * ratio;
    let db = (x.d / x.b).max(0.0);
    let dc = 1.0 + r.dc_k * db.sqrt();
    let dq = 1.0 + r.dq_k * (db * (2.0 * x.phi_d.to_radians()).sin().max(0.0)).sqrt();
    let rd =
        (x.c_d * nc * sc * dc + x.q * nq * sq * dq + x.gamma * x.b / 2.0 * ng * sg) / r.gamma_r;
    Drained {
        nc,
        nq,
        ng,
        sc,
        sq,
        sg,
        dc,
        dq,
        rd,
    }
}

/// The undrained design bearing resistance (9), kPa: cu,d, the total
/// overburden q, kPa; the load vertical (ic = 1).
pub fn undrained(r: &Rules, b: f64, l: f64, cu_d: f64, q: f64) -> f64 {
    let sc = if (b - l).abs() < 1e-9 {
        r.u_sc_square
    } else {
        1.0 + r.u_sc_k * (b / l).clamp(0.0, 1.0)
    };
    ((PI + 2.0) * cu_d * sc + q) / r.gamma_r
}

/// Rock's r (4.2.1.1.3(2)) for its class at σc, MPa: straight between
/// the table's two points, the end values outside them.
pub fn rock_r(tables: &[ParamTable], class: &str, sigma_c: f64) -> Option<f64> {
    let hi = value(tables, T_ROCK_R, class, "r_hi")?;
    let lo = value(tables, T_ROCK_R, class, "r_lo")?;
    let (s_hi, s_lo) = (
        value(tables, T_ROCK_R, class, "sc_hi"),
        value(tables, T_ROCK_R, class, "sc_lo"),
    );
    let (Some(s_hi), Some(s_lo)) = (s_hi, s_lo) else {
        // a constant r (R1, R2)
        return Some(hi);
    };
    if sigma_c >= s_hi {
        return Some(hi);
    }
    if sigma_c <= s_lo {
        return Some(lo);
    }
    Some(lo + (hi - lo) * (sigma_c - s_lo) / (s_hi - s_lo))
}

// ------------------------------------------------------- the settlement

/// σz/f under the corner of a uniformly loaded rectangle L × B at depth z
/// (STN 73 1001, A.1.2.1).
pub fn corner(l: f64, b: f64, z: f64) -> f64 {
    if l <= 0.0 || b <= 0.0 {
        return 0.0;
    }
    if z <= 1e-9 {
        return 0.25;
    }
    let r = (l * l + b * b + z * z).sqrt();
    1.0 / (2.0 * PI)
        * ((l * b / (z * r)).atan()
            + l * b * z / r * (1.0 / (l * l + z * z) + 1.0 / (b * b + z * z)))
}

/// σz/f at `p` (the rectangle's own axes: x along L, y along B, from its
/// centre) at depth z: the four corners' rectangles summed with signs.
pub fn under_rect(l: f64, b: f64, x: f64, y: f64, z: f64) -> f64 {
    let g = |xx: f64, yy: f64| xx.signum() * yy.signum() * corner(xx.abs(), yy.abs(), z);
    let (x1, x2) = (-l / 2.0 - x, l / 2.0 - x);
    let (y1, y2) = (-b / 2.0 - y, b / 2.0 - y);
    g(x2, y2) - g(x1, y2) - g(x2, y1) + g(x1, y1)
}

/// Table A.3 read: (z/B, the values by [`LB_COLS`]), z/B rising.
pub fn char_table(tables: &[ParamTable]) -> Option<Vec<(f64, [f64; 7])>> {
    let t = tables.iter().find(|t| t.id == T_CHAR)?;
    let mut rows = vec![];
    for r in &t.rows {
        let zb = creabim_core::fireparams::number(r.first()?)?;
        let mut v = [0.0; 7];
        for (i, (c, _)) in LB_COLS.iter().enumerate() {
            v[i] = creabim_core::fireparams::number(t.cell(&r[0], c))?;
        }
        rows.push((zb, v));
    }
    rows.sort_by(|a, b| a.0.total_cmp(&b.0));
    (!rows.is_empty()).then_some(rows)
}

/// σz/f under the characteristic point at z/B for B/L (0: a strip),
/// from table A.3: straight between its rows (1 at the underside) and
/// between its columns by B/L; 0 under its last row.
pub fn char_ratio(table: &[(f64, [f64; 7])], zb: f64, bl: f64) -> f64 {
    let bl = bl.clamp(0.0, 1.0);
    let at_row = |v: &[f64; 7]| -> f64 {
        // the columns by B/L: 1, 2/3, 1/2, 1/3, 1/5, 1/10, 0
        let xs: Vec<f64> = LB_COLS.iter().map(|c| 1.0 / c.1).collect();
        for i in 0..6 {
            let (a, b) = (xs[i], xs[i + 1]);
            if bl <= a && bl >= b {
                let t = if a > b { (bl - b) / (a - b) } else { 0.0 };
                return v[i + 1] + (v[i] - v[i + 1]) * t;
            }
        }
        v[0]
    };
    let first = table[0];
    if zb <= first.0 {
        let v0 = at_row(&first.1);
        return 1.0 + (v0 - 1.0) * (zb / first.0).max(0.0);
    }
    for w in table.windows(2) {
        let (a, b) = (w[0], w[1]);
        if zb <= b.0 {
            let (va, vb) = (at_row(&a.1), at_row(&b.1));
            return va + (vb - va) * (zb - a.0) / (b.0 - a.0);
        }
    }
    0.0
}

/// A footing as a loaded rectangle in plan.
#[derive(Clone, Debug, PartialEq)]
pub struct Rect {
    pub centre: DVec2,
    /// Unit vector along L.
    pub u: DVec2,
    pub l: f64,
    pub b: f64,
    /// Underside, m (absolute).
    pub base: f64,
    /// Contact pressure (characteristic, γF = 1, (4)), kPa.
    pub f: f64,
}

impl Rect {
    fn local(&self, p: DVec2) -> (f64, f64) {
        let d = p - self.centre;
        (d.dot(self.u), d.dot(self.u.perp()))
    }

    /// The four characteristic points (4.2.2(9)).
    fn char_points(&self, k: f64) -> [DVec2; 4] {
        let v = self.u.perp();
        [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)]
            .map(|(a, b)| self.centre + self.u * (a * k * self.l) + v * (b * k * self.b))
    }
}

/// The soil's settlement parameters.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Compress {
    /// Eoed, kPa.
    pub eoed: f64,
    pub m: f64,
    /// γ above the water and under it (effective), kN/m³.
    pub gamma: f64,
    pub gamma_sub: f64,
    /// The water level (absolute m), none out of reach.
    pub water: Option<f64>,
    /// The original terrain, absolute m.
    pub original: f64,
}

/// The original effective stress σor at height `z_abs` (absolute m).
fn sigma_or(c: &Compress, z_abs: f64) -> f64 {
    let depth = (c.original - z_abs).max(0.0);
    match c.water {
        Some(w) if w > z_abs => {
            let wet = (w.min(c.original) - z_abs).max(0.0);
            (depth - wet) * c.gamma + wet * c.gamma_sub
        }
        _ => depth * c.gamma,
    }
}

/// The settlement of footing `i` (m) under its worst characteristic
/// point, with the stress of all the others, and the depth of its
/// deformation zone (m under its underside).
pub fn settlement(
    rects: &[Rect],
    i: usize,
    c: &Compress,
    table: &[(f64, [f64; 7])],
    k: f64,
) -> (f64, f64) {
    let me = &rects[i];
    let bl = (me.b / me.l).clamp(0.0, 1.0);
    let dz = (me.b / 40.0).clamp(0.005, 0.05);
    let mut worst = (0.0f64, 0.0f64);
    for p in me.char_points(k) {
        let mut s = 0.0;
        let mut z = 0.0;
        let mut zone = 0.0;
        // to 20 B (the table's end) or 50 m at most
        while z < (20.0 * me.b).min(50.0) {
            let zm = z + dz / 2.0;
            let mut sz = me.f * char_ratio(table, zm / me.b, bl);
            let z_abs = me.base - zm;
            for (j, o) in rects.iter().enumerate() {
                if j == i || o.f <= 0.0 {
                    continue;
                }
                let depth = o.base - z_abs;
                if depth <= 0.0 {
                    continue;
                }
                let (x, y) = o.local(p);
                sz += o.f * under_rect(o.l, o.b, x, y, depth);
            }
            let net = sz - c.m * sigma_or(c, z_abs);
            if net <= 0.0 {
                break;
            }
            s += net / c.eoed * dz;
            z += dz;
            zone = z;
        }
        if s > worst.0 {
            worst = (s, zone);
        }
    }
    worst
}

// ------------------------------------------------------------ the check

/// One footing checked.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub id: ElementId,
    pub name: String,
    pub strip: bool,
    /// Its verdict ("VYHOVUJE …", "NEVYHOVUJE …", "nedá sa …").
    pub verdict: String,
    /// σd and Rd, kPa.
    pub sigma_d: Option<f64>,
    pub rd: Option<f64>,
    /// Its settlement, mm.
    pub s: Option<f64>,
    /// The steps, label and value.
    pub lines: Vec<(String, String)>,
}

/// The footings' check.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Check {
    pub rows: Vec<Row>,
    /// The building's settlement: mean sm, its limit; the worst |Δs|/L
    /// and between which footings, its limit (mm, -, text).
    pub summary: Vec<(String, String)>,
    /// What the check still waits for.
    pub missing: Vec<String>,
    pub notes: Vec<String>,
    /// The geotechnical category used.
    pub category: u8,
    /// The mean settlement, m.
    pub sm: Option<f64>,
}

/// The adjusted terrain at `p`, absolute m: the model's terrain over it,
/// else the level typed.
pub fn terrain_at(model: &Model, p: DVec2, typed: Option<f64>) -> Option<f64> {
    for e in model.iter() {
        let ElementKind::Site(s) = &e.kind else {
            continue;
        };
        let SiteForm::Terrain { boundary, .. } = &s.form else {
            continue;
        };
        if creabim_core::polygon::contains(boundary, p) {
            let base = creabim_core::members::elevation(model, s.level);
            return Some(base + s.ground_at(p));
        }
    }
    typed
}

fn f2(v: f64) -> String {
    format!("{v:.2}").replace('.', ",")
}

fn f1(v: f64) -> String {
    format!("{v:.1}").replace('.', ",")
}

/// A footing's geometry from the model: its rectangle (centre, along,
/// L, B), its top and underside, and the plan area what stands on it
/// takes of its top (for the soil over its ledges).
struct Geo {
    centre: DVec2,
    u: DVec2,
    l: f64,
    b: f64,
    top: f64,
    base: f64,
    /// Per m of a strip (m), or of a pad (m²).
    covered: f64,
}

fn geometry(model: &Model, id: ElementId) -> Option<Geo> {
    let e = model.get(id)?;
    let ElementKind::Footing(f) = &e.kind else {
        return None;
    };
    let top = f.top(model);
    let base = top - f.thickness;
    match f.kind {
        creabim_core::footing::FootingKind::Strip => {
            let (a, b) = f.line(model);
            let len = f.strip_length(model).max(1e-6);
            let covered = f.host_wall(model).map_or(0.0, |w| w.thickness);
            Some(Geo {
                centre: (a + b) / 2.0,
                u: (b - a).normalize_or(DVec2::X),
                l: len,
                b: f.width,
                top,
                base,
                covered,
            })
        }
        creabim_core::footing::FootingKind::Pad => {
            let (c, turn) = f.place(model);
            let covered = f.host_column(model).map_or(0.0, |c| c.profile.area());
            let r = DVec2::from_angle(turn.to_radians());
            // L along the longer side
            let (u, l, b) = if f.length >= f.width {
                (r.rotate(DVec2::Y), f.length, f.width)
            } else {
                (r, f.width, f.length)
            };
            Some(Geo {
                centre: c,
                u,
                l,
                b,
                top,
                base,
                covered,
            })
        }
        creabim_core::footing::FootingKind::Pile => None,
    }
}

/// The check of every strip and pad of the take-down.
pub fn check(model: &Model, td: &TakeDown, tables: &[ParamTable], s: &Settings) -> Check {
    let soil = &s.soil;
    let mut out = Check {
        category: soil.category.clamp(1, 2),
        ..Default::default()
    };
    let rules = match Rules::of(tables) {
        Ok(r) => Some(r),
        Err(m) => {
            out.missing.extend(m);
            None
        }
    };
    let by = statics::Assessment::new(model, tables, s);
    let cat = s.default_use.split('_').next().unwrap_or("A").to_string();
    let snow = statics::snow_psi_key(td.altitude);
    let survey_rd = s.ground_rd.filter(|r| *r > 0.0);
    // the soil's values the bearing needs
    // a bearing Rd given (survey or prescribed) needs no class
    if soil.class.trim().is_empty() && survey_rd.is_none() {
        out.missing
            .push("trieda zeminy podľa STN 72 1001 (z inžinierskogeologického prieskumu)".into());
    }
    if soil.gamma.is_none() {
        out.missing
            .push("objemová tiaž zeminy γ (z prieskumu)".into());
    }
    if survey_rd.is_none() {
        if soil.is_rock() {
            if soil.sigma_c.is_none() {
                out.missing.push("pevnosť horniny σc (z prieskumu)".into());
            }
            if soil.joints.trim().is_empty() {
                out.missing
                    .push("hustota diskontinuít horniny (z prieskumu)".into());
            }
        } else {
            if soil.phi.is_none() {
                out.missing
                    .push("uhol vnútorného trenia φk (z prieskumu)".into());
            }
            if soil.c.is_none() {
                out.missing
                    .push("súdržnosť ck (z prieskumu; 0 pri piesku a štrku)".into());
            }
        }
    }
    let Some(r) = rules else {
        return out;
    };
    // the footings: rectangles, loads
    struct F {
        id: ElementId,
        name: String,
        strip: bool,
        geo: Geo,
        /// per m (strip) or whole (pad), kN
        load: Load,
        /// the loads of the accidental situation
        acc: Option<Load>,
        /// m² per m (strip), m² (pad)
        unit_area: f64,
    }
    let mut fs: Vec<F> = vec![];
    for row in &td.footings {
        let Some(geo) = geometry(model, row.id) else {
            continue;
        };
        fs.push(F {
            id: row.id,
            name: row.name.clone(),
            strip: true,
            unit_area: geo.b,
            geo,
            load: row.base,
            acc: td
                .accidental()
                .and_then(|(_, t)| Some(t.footings.iter().find(|x| x.id == row.id)?.base)),
        });
    }
    for row in td.pads.iter().filter(|p| p.kind == PointKind::Pad) {
        let Some(geo) = geometry(model, row.id) else {
            continue;
        };
        fs.push(F {
            id: row.id,
            name: row.name.clone(),
            strip: false,
            unit_area: geo.b * geo.l,
            geo,
            load: row.base,
            acc: td
                .accidental()
                .and_then(|(_, t)| Some(t.pads.iter().find(|x| x.id == row.id)?.base)),
        });
    }
    if fs.is_empty() {
        return out;
    }
    // the geotechnical category: over the first's loads it is the second
    let sum = |l: &Load| l.g + l.q.unwrap_or(0.0) + l.s.unwrap_or(0.0);
    let over_gk1: Vec<String> = fs
        .iter()
        .filter(|f| {
            if f.strip {
                sum(&f.load) > r.gk1_wall
            } else {
                sum(&f.load) > r.gk1_column
            }
        })
        .map(|f| f.name.clone())
        .collect();
    if out.category == 1 && !over_gk1.is_empty() {
        out.category = 2;
        out.notes.push(format!(
            "Zaťaženie {} je nad hranicou 1. geotechnickej kategórie (stĺp {} kN, stena {} kN/m; STN 73 1001, 3.2) – posudzuje sa v 2. kategórii.",
            over_gk1.join(", "),
            f1(r.gk1_column),
            f1(r.gk1_wall)
        ));
    }
    let gamma = soil.gamma.unwrap_or(0.0) * r.gamma_gamma;
    let gw = r.gamma_w;
    let water = soil.water;
    let zone = r.zone(soil);
    let mut rects: Vec<Rect> = vec![];
    let mut terrain_missing = false;
    let mut rows: Vec<Row> = vec![];
    for f in fs.iter() {
        let g = &f.geo;
        let ground = terrain_at(model, g.centre, soil.terrain);
        let mut lines: Vec<(String, String)> = vec![];
        lines.push((
            "Rozmery B × L".into(),
            if f.strip {
                format!("{} × {} m (pás)", f2(g.b), f2(g.l))
            } else {
                format!("{} × {} m", f2(g.b), f2(g.l))
            },
        ));
        lines.push(("Základová škára".into(), format!("{} m", f2(g.base))));
        let Some(ground) = ground else {
            terrain_missing = true;
            rows.push(Row {
                id: f.id,
                name: f.name.clone(),
                strip: f.strip,
                verdict: "nedá sa posúdiť – chýba upravený terén".into(),
                sigma_d: None,
                rd: None,
                s: None,
                lines,
            });
            rects.push(Rect {
                centre: g.centre,
                u: g.u,
                l: g.l,
                b: g.b,
                base: g.base,
                f: 0.0,
            });
            continue;
        };
        let d = (ground - g.base).max(0.0);
        lines.push(("Upravený terén".into(), format!("{} m", f2(ground))));
        lines.push(("Hĺbka založenia D".into(), format!("{} m", f2(d))));
        // the soil over its ledges, permanent
        let fill_h = (ground - g.top).max(0.0);
        // a strip's per m: its width less the wall's; a pad's: its area
        // less the column's
        let fill = (f.unit_area - g.covered).max(0.0) * fill_h * gamma;
        if fill > 0.0 {
            lines.push((
                "Zemina nad presahmi".into(),
                format!(
                    "{} {} (výška {} m, γ = {} kN/m³)",
                    f2(fill),
                    if f.strip { "kN/m" } else { "kN" },
                    f2(fill_h),
                    f1(gamma)
                ),
            ));
        }
        let vk = Load {
            g: f.load.g + fill,
            ..f.load
        };
        let unit = if f.strip { "kN/m" } else { "kN" };
        lines.push((
            "Zaťaženie v škáre (charakt.)".into(),
            format!(
                "G {} | Q {} | S {} {unit}",
                f2(vk.g),
                vk.q.map_or("—".into(), f2),
                vk.s.map_or("—".into(), f2)
            ),
        ));
        let own = by.tables(f.id);
        let vd = vk.design(own, &cat, snow);
        // exceptional snow, against the bearing of the persistent
        // situation (on the safe side)
        let va = td.accidental().zip(f.acc).and_then(|((a, _), l)| {
            let v = a.design(&Load { g: l.g + fill, ..l })?;
            (l.s? > 1e-9).then_some((a, v))
        });
        let vd = match (vd, va) {
            (Some(v), Some((_, x))) => Some(v.max(x)),
            (v, _) => v,
        };
        let area = f.unit_area;
        let sigma_d = vd.map(|v| v / area);
        let sigma_k = sum(&vk) / area;
        match (vd, sigma_d) {
            (Some(v), Some(sd)) => {
                if let Some((a, x)) = va {
                    lines.push((
                        "Vd mimoriadna situácia so snehom".into(),
                        format!(
                            "{} {unit} (Cesl = {}, STN EN 1990, 6.4.3.3){}",
                            f2(x),
                            f2(a.cesl),
                            if x >= v - 1e-9 {
                                " – rozhoduje, únosnosť s γR trvalej situácie"
                            } else {
                                " – nerozhoduje"
                            }
                        ),
                    ));
                }
                let how = match va {
                    Some((_, x)) if x >= v - 1e-9 => "Vd (STN EN 1990, 6.4.3.3)".to_string(),
                    _ => format!("Vd (STN EN 1990, {})", statics::equation(own)),
                };
                lines.push((how, format!("{} {unit}", f2(v))));
                lines.push(("σd = Vd / A (3)".into(), format!("{} kPa", f2(sd))));
            }
            _ => lines.push(("Vd".into(), "doplní sa z normy (γ, ψ – STN EN 1990)".into())),
        }
        // the least depth (4.2.1.1.1)
        let d_min = if soil.unstable {
            r.depth_unstable
        } else if soil.frost_protected {
            r.depth_frost_protected
        } else {
            r.depth_frost
        };
        let mut depth_ok = soil.is_rock() || d + 1e-9 >= d_min;
        // the least depth below the original terrain, prescribed with Rd
        let mut natural_short: Option<(f64, f64)> = None;
        if let Some(req) = soil.natural_depth.filter(|v| *v > 0.0) {
            let top = soil.original.unwrap_or(ground);
            let dn = top - g.base;
            let ok = dn + 1e-9 >= req;
            lines.push((
                "Hĺbka pod rastlým terénom (predpísaná)".into(),
                format!(
                    "{} m (terén {} m{}) – najmenej {} m – {}",
                    f2(dn),
                    f2(top),
                    if soil.original.is_some() {
                        ""
                    } else {
                        ", pôvodný nie je zadaný – upravený"
                    },
                    f2(req),
                    if ok { "vyhovuje" } else { "NEVYHOVUJE" }
                ),
            ));
            if !ok {
                natural_short = Some((dn, req));
            }
            depth_ok &= ok;
        }
        if !soil.is_rock() {
            lines.push((
                "Najmenšia hĺbka (4.2.1.1.1)".into(),
                format!(
                    "{} m – {}",
                    f2(d_min),
                    if depth_ok { "vyhovuje" } else { "NEVYHOVUJE" }
                ),
            ));
        }
        // Rd
        let rd: Option<(f64, String)> = if let Some(rd) = survey_rd {
            Some((
                rd,
                if soil.assumed {
                    "predpísaná (prieskum nebol k dispozícii)".into()
                } else {
                    "z inžinierskogeologického prieskumu".into()
                },
            ))
        } else if soil.is_rock() {
            match (
                soil.sigma_c,
                value(tables, T_ROCK_P, soil.joints.trim(), "p"),
            ) {
                (Some(sc), Some(p)) => {
                    rock_r(tables, soil.class.trim(), sc / r.rock_gamma_m).map(|rr| {
                        let rd = sc / r.rock_gamma_m / (rr * p) / r.rock_gamma_r * 1000.0;
                        (
                            rd,
                            format!(
                                "skala (24): σc {} MPa / (r {} · p {})",
                                f2(sc),
                                f2(rr),
                                f2(p)
                            ),
                        )
                    })
                }
                _ => None,
            }
        } else if let (Some(phi), Some(c)) = (soil.phi, soil.c) {
            let phi_d = (phi.to_radians().tan() / r.gamma_phi).atan().to_degrees();
            let c_d = c / r.gamma_c;
            // the water: above the underside the overburden is buoyed
            // under its level, under it γ by 4.2.1.1.2(6)
            let wet_above = water.map_or(0.0, |w| (w.min(ground) - g.base).clamp(0.0, d));
            let q = (d - wet_above) * gamma + wet_above * (gamma - gw);
            let reach = zone[2] * g.b;
            let gamma_under = match water {
                None => gamma,
                Some(w) => {
                    let dw = g.base - w;
                    if dw >= reach {
                        gamma
                    } else if dw <= 0.0 {
                        gamma - gw
                    } else {
                        gamma - gw * (1.0 - dw / reach)
                    }
                }
            };
            if water.is_some_and(|w| g.base - w < reach) {
                lines.push((
                    "Podzemná voda (4.2.1.1.2(6))".into(),
                    format!("γ pod škárou {} kN/m³, q' = {} kPa", f2(gamma_under), f2(q)),
                ));
            }
            let x = Bearing {
                b: g.b,
                l: g.l,
                d,
                q,
                gamma: gamma_under,
                phi_d,
                c_d,
            };
            let dr = drained(&r, &x);
            lines.push((
                "Nc, Nq, Nγ (11)–(14)".into(),
                format!(
                    "{}; {}; {} (φd = {}°)",
                    f2(dr.nc),
                    f2(dr.nq),
                    f2(dr.ng),
                    f1(phi_d)
                ),
            ));
            lines.push((
                "sc, sq, sγ; dc, dq (15)–(19)".into(),
                format!(
                    "{}; {}; {}; {}; {}",
                    f2(dr.sc),
                    f2(dr.sq),
                    f2(dr.sg),
                    f2(dr.dc),
                    f2(dr.dq)
                ),
            ));
            lines.push((
                "Rd odvodnené (10)".into(),
                format!("{} kPa (γR = {})", f2(dr.rd), f1(r.gamma_r)),
            ));
            let mut best = (dr.rd, "odvodnené podmienky (10)".to_string());
            if let Some(cu) = soil.cu {
                let ru = undrained(&r, g.b, g.l, cu / r.gamma_cu, d * gamma);
                lines.push(("Rd neodvodnené (9)".into(), format!("{} kPa", f2(ru))));
                if ru < best.0 {
                    best = (ru, "neodvodnené podmienky (9)".into());
                }
            }
            Some(best)
        } else {
            None
        };
        if let Some((rd, how)) = &rd {
            lines.push(("Rd".into(), format!("{} kPa – {how}", f2(*rd))));
        }
        // the zone the formula holds in
        if !soil.is_rock() && survey_rd.is_none() {
            lines.push((
                "Dosah šmykových plôch (4.2.1.1.2(5))".into(),
                format!(
                    "zs = {} m, ls = {} m – podložie v ňom rovnorodé (inak individuálne)",
                    f2(zone[0] * g.b),
                    f2(zone[1] * g.b)
                ),
            ));
        }
        let verdict = match (sigma_d, &rd) {
            (Some(sd), Some((rd, _))) if *rd > 0.0 => {
                let u = sd / rd;
                lines.push(("Využitie σd / Rd".into(), format!("{} %", f1(u * 100.0))));
                if u <= 1.0 + 1e-9 && depth_ok {
                    format!("VYHOVUJE – σd/Rd = {}", f2(u))
                } else if let (false, Some((dn, req))) = (depth_ok, natural_short) {
                    format!(
                        "NEVYHOVUJE – hĺbka pod rastlým terénom {} m < {} m",
                        f2(dn),
                        f2(req)
                    )
                } else if !depth_ok {
                    format!("NEVYHOVUJE – hĺbka založenia {} m < {} m", f2(d), f2(d_min))
                } else {
                    format!("NEVYHOVUJE – σd/Rd = {}", f2(u))
                }
            }
            _ => "nedá sa posúdiť – chýbajú hodnoty (pozri nižšie)".into(),
        };
        rows.push(Row {
            id: f.id,
            name: f.name.clone(),
            strip: f.strip,
            verdict,
            sigma_d,
            rd: rd.map(|x| x.0),
            s: None,
            lines,
        });
        rects.push(Rect {
            centre: g.centre,
            u: g.u,
            l: g.l,
            b: g.b,
            base: g.base,
            f: sigma_k,
        });
    }
    if terrain_missing {
        out.missing
            .push("upravený terén: v modeli nie je terén nad základmi – zadajte jeho výšku".into());
    }
    // the settlement
    let table = char_table(tables);
    let settle_inputs = !soil.is_rock() && soil.edef.is_some() && soil.nu.is_some();
    if soil.is_rock() {
        out.notes
            .push("Skalné podložie: sadanie sa posudzuje individuálne (4.2.2).".into());
    } else if !settle_inputs {
        if out.category == 2 {
            out.missing.push(
                "modul pretvárnosti Edef a Poissonovo číslo ν (z prieskumu) – sadanie".into(),
            );
        }
    } else if table.is_none() {
        out.missing.push(format!("{T_CHAR}: tabuľka A.3 chýba"));
    }
    let m = if soil.is_rock() {
        None
    } else {
        let fine = soil.class.trim().starts_with('F');
        let soft_lim = value(tables, T_M, "F_soft", "edef_max");
        if fine && soil.soft && soil.edef.zip(soft_lim).is_some_and(|(e, l)| e < l) {
            value(tables, T_M, "F_soft", "m")
        } else {
            value(tables, T_M, soil.class.trim(), "m")
        }
    };
    if settle_inputs && m.is_none() && !soil.class.trim().is_empty() {
        out.missing
            .push(format!("{T_M}: m pre triedu {}", soil.class.trim()));
    }
    if let (true, Some(table), Some(m), Some(e), Some(nu)) =
        (settle_inputs, table.as_ref(), m, soil.edef, soil.nu)
    {
        let beta = 1.0 - 2.0 * nu * nu / (1.0 - nu);
        let eoed = e * 1000.0 / beta;
        let typed = soil.terrain;
        let mut ss: Vec<Option<f64>> = vec![];
        for (i, rect) in rects.iter().enumerate() {
            if rect.f <= 0.0 {
                ss.push(None);
                continue;
            }
            let original = soil
                .original
                .or_else(|| terrain_at(model, rect.centre, typed))
                .unwrap_or(rect.base);
            let c = Compress {
                eoed,
                m,
                gamma,
                gamma_sub: gamma - gw,
                water,
                original,
            };
            let (s, zone) = settlement(&rects, i, &c, table, r.char_point);
            ss.push(Some(s));
            let row = &mut rows[i];
            row.s = Some(s * 1000.0);
            row.lines.push((
                "Sadanie (27), char. bod".into(),
                format!(
                    "{} mm (Eoed = {} MPa, m = {}, deformačná zóna {} m)",
                    f1(s * 1000.0),
                    f1(eoed / 1000.0),
                    f2(m),
                    f2(zone)
                ),
            ));
        }
        let got: Vec<(usize, f64)> = ss
            .iter()
            .enumerate()
            .filter_map(|(i, s)| s.map(|s| (i, s)))
            .collect();
        if !got.is_empty() {
            let sm = got.iter().map(|x| x.1).sum::<f64>() / got.len() as f64;
            out.sm = Some(sm);
            // the worst |Δs| / L between two footings
            let mut worst: Option<(f64, usize, usize)> = None;
            for a in 0..got.len() {
                for b in a + 1..got.len() {
                    let (i, j) = (got[a].0, got[b].0);
                    let l = rects[i].centre.distance(rects[j].centre);
                    if l < 0.5 {
                        continue;
                    }
                    let v = (got[a].1 - got[b].1).abs() / l;
                    if worst.is_none_or(|w| v > w.0) {
                        worst = Some((v, i, j));
                    }
                }
            }
            let lim = soil.building.trim();
            let s_lim = value(tables, T_SETTLE_LIM, lim, "s_lim");
            let d_lim = value(tables, T_SETTLE_LIM, lim, "value");
            let gk1 = out.category == 1;
            let tag = |ok: bool| -> &'static str {
                if gk1 {
                    "informatívne (1. GK – 4.2.2(2))"
                } else if ok {
                    "vyhovuje"
                } else {
                    "NEVYHOVUJE"
                }
            };
            out.summary.push((
                "Priemerné sadanie sm".into(),
                match s_lim {
                    Some(l) => format!(
                        "{} mm ≤ {} mm – {}",
                        f1(sm * 1000.0),
                        f1(l),
                        tag(sm * 1000.0 <= l + 1e-9)
                    ),
                    None => format!("{} mm", f1(sm * 1000.0)),
                },
            ));
            if worst.is_some() && !lim.is_empty() {
                out.notes.push(
                    "Nerovnomerné sadanie: najväčšie |Δs|/L medzi dvoma základmi sa porovnáva s hodnotou tab. 2 aj pri Δs/LT a Δs/b (je väčšie ako pomerný priehyb – na bezpečnej strane).".into(),
                );
            }
            if let Some((v, i, j)) = worst {
                out.summary.push((
                    "Nerovnomerné sadanie |Δs|/L".into(),
                    match d_lim {
                        Some(l) => format!(
                            "{} ({} – {}) ≤ {} – {}",
                            format!("{v:.5}").replace('.', ","),
                            rows[i].name,
                            rows[j].name,
                            format!("{l}").replace('.', ","),
                            tag(v <= l + 1e-12)
                        ),
                        None => format!(
                            "{} ({} – {})",
                            format!("{v:.5}").replace('.', ","),
                            rows[i].name,
                            rows[j].name
                        ),
                    },
                ));
            }
            if s_lim.is_none() && !gk1 {
                out.missing
                    .push("druh stavby pre medzné sadanie (STN 73 1001, tab. 2)".into());
            }
            if !gk1 {
                let bad_s = s_lim.is_some_and(|l| sm * 1000.0 > l + 1e-9);
                let bad_d = d_lim.zip(worst).is_some_and(|(l, w)| w.0 > l + 1e-12);
                if bad_s || bad_d {
                    for row in rows.iter_mut() {
                        if row.verdict.starts_with("VYHOVUJE") {
                            row.verdict = format!("{} – sadanie stavby NEVYHOVUJE", row.verdict);
                        }
                    }
                }
            }
        }
    }
    if out.category == 1 {
        out.notes.push(
            "1. geotechnická kategória: medzný stav používateľnosti (sadanie) sa neposudzuje (STN 73 1001, 4.2.2(2)).".into(),
        );
    }
    if soil.assumed {
        out.notes.push(
            "Základová pôda je predpokladaná (bez prieskumu): predpisuje sa v súhrnnej technickej správe (B, 7) Základy); pred betonážou ju treba overiť, inak sa základy prepočítajú.".into(),
        );
    }
    out.notes.push(
        "Zaťaženie centrické, zvislé: momenty a vodorovné sily do základov sa zatiaľ neprenášajú (i = 1, posunutie sa neposudzuje); terén vodorovný (j = 1).".into(),
    );
    out.rows = rows;
    out
}

/// The least size, by 50 mm, of each strip (its width) and pad (both
/// sides) whose design contact pressure σd is over its Rd: each size is
/// checked again (the footing's own weight and the soil on its ledges by
/// the size, Rd by its width), the first with σd ≤ Rd is proposed (George
/// 2026-12-20). The depth is not changed: a footing too shallow is said
/// so. Only offered, the model is not changed.
pub fn proposals(
    model: &Model,
    td: &TakeDown,
    tables: &[ParamTable],
    s: &Settings,
    fc: &Check,
) -> Vec<crate::resize::Proposal> {
    // a footing enlarged is a new one
    let s = &s.for_new();
    use crate::resize::{self, Proposal};
    const STEP: f64 = 0.05;
    const MORE: f64 = 3.0;
    let mut out = vec![];
    for row in &fc.rows {
        let (Some(sd), Some(rd)) = (row.sigma_d, row.rd) else {
            continue;
        };
        if sd <= rd + 1e-9 {
            continue;
        }
        let Some(e) = model.get(row.id) else { continue };
        let ElementKind::Footing(f) = &e.kind else {
            continue;
        };
        let strip = row.strip;
        let (b0, l0) = (f.width, f.length);
        let mut p = Proposal {
            name: row.name.clone(),
            ids: vec![row.id],
            from: if strip {
                format!("šírka {} m", resize::m2(b0))
            } else {
                format!("{} × {} m", resize::m2(b0), resize::m2(l0))
            },
            to: None,
            util: None,
            note: String::new(),
            after: vec![],
        };
        let shallow = row
            .lines
            .iter()
            .any(|l| l.0.to_lowercase().contains("hĺbka") && l.1.contains("NEVYHOVUJE"));
        let mut b = resize::step_up(b0 + 1e-4, STEP);
        let mut l = resize::step_up(l0 + 1e-4, STEP);
        while b <= b0 + MORE + 1e-9 {
            let mut e2 = e.clone();
            if let ElementKind::Footing(f2) = &mut e2.kind {
                f2.width = b;
                if !strip {
                    f2.length = l;
                }
            }
            let Some(m) = resize::with(model, std::slice::from_ref(&e2)) else {
                break;
            };
            // its own weight by its size
            let mut td2 = td.clone();
            if strip {
                if let Some(r) = td2.footings.iter_mut().find(|r| r.id == row.id) {
                    r.base.g += r.own * (b / b0.max(1e-9) - 1.0);
                    r.width = b;
                }
            } else if let Some(r) = td2.pads.iter_mut().find(|r| r.id == row.id) {
                let k = b * l / (b0 * l0).max(1e-9);
                r.base.g += r.own * (k - 1.0);
                r.area *= k;
            }
            let c = check(&m, &td2, tables, s);
            if let Some(r) = c.rows.iter().find(|r| r.id == row.id) {
                if let (Some(sd), Some(rd)) = (r.sigma_d, r.rd) {
                    if sd <= rd + 1e-9 {
                        p.to = Some(if strip {
                            format!("šírka {} m", resize::m2(b))
                        } else {
                            format!("{} × {} m", resize::m2(b), resize::m2(l))
                        });
                        p.util = Some(sd / rd);
                        p.after = vec![e2];
                        break;
                    }
                }
            }
            b += STEP;
            l += STEP;
        }
        if p.to.is_some() && shallow {
            p.note = "hĺbka založenia nevyhovuje – šírka ju nenahradí, upravte ju zvlášť".into();
        }
        if p.to.is_none() {
            p.note = format!(
                "ani o {} m väčší základ nevyhovuje – zvážte hlbšie založenie alebo iný spôsob zakladania",
                resize::m2(MORE)
            );
        }
        out.push(p);
    }
    out
}

/// The soil the footings were checked with, as the report says it: what
/// was assumed (or found by the survey), the resistance and settlement it
/// gave, and – for a soil assumed – that it is to be verified before the
/// footings are cast and the footings recalculated where it differs.
/// None while no soil (nor the survey's Rd) is given.
pub fn report_text(
    soil: &Soil,
    ground_rd: Option<f64>,
    c: &Check,
    tables: &[ParamTable],
) -> Option<String> {
    let ground_rd = ground_rd.filter(|r| *r > 0.0);
    if soil.class.trim().is_empty() && ground_rd.is_none() {
        return None;
    }
    let mut parts: Vec<String> = vec![];
    if !soil.class.trim().is_empty() {
        let mut cl = format!("trieda {}", soil.class.trim());
        if !soil.description.trim().is_empty() {
            cl = format!("{cl} ({})", soil.description.trim());
        }
        parts.push(cl);
    }
    let num = |v: f64, d: usize| format!("{v:.d$}").replace('.', ",");
    if let Some(g) = soil.gamma {
        parts.push(format!("objemová tiaž γ = {} kN/m³", num(g, 1)));
    }
    if soil.is_rock() {
        if let Some(sc) = soil.sigma_c {
            parts.push(format!("pevnosť horniny σc = {} MPa", num(sc, 1)));
        }
        if let Some((_, t)) = statics::keys(tables, T_ROCK_P)
            .into_iter()
            .find(|k| k.0 == soil.joints.trim())
        {
            parts.push(format!("hustota diskontinuít: {t}"));
        }
    } else {
        if let Some(v) = soil.phi {
            parts.push(format!("uhol vnútorného trenia φk = {}°", num(v, 1)));
        }
        if let Some(v) = soil.c {
            parts.push(format!("súdržnosť ck = {} kPa", num(v, 1)));
        }
        if let Some(v) = soil.cu {
            parts.push(format!(
                "neodvodnená šmyková pevnosť cu = {} kPa",
                num(v, 1)
            ));
        }
        if let Some(v) = soil.edef {
            parts.push(format!("modul pretvárnosti Edef = {} MPa", num(v, 1)));
        }
        if let Some(v) = soil.nu {
            parts.push(format!("Poissonovo číslo ν = {}", num(v, 2)));
        }
    }
    parts.push(match soil.water {
        Some(w) => format!("hladina podzemnej vody na úrovni {} m", num(w, 2)),
        None => "podzemná voda v dosahu základov sa nepredpokladá".into(),
    });
    let depth = soil.natural_depth.filter(|v| *v > 0.0);
    if let Some(rd) = ground_rd {
        if !soil.assumed {
            parts.push(format!(
                "návrhová únosnosť základovej pôdy Rd = {} kPa",
                num(rd, 0)
            ));
        }
    }
    if let (Some(dn), false) = (depth, soil.assumed && ground_rd.is_some()) {
        parts.push(format!(
            "základová škára najmenej {} m pod rastlým terénom",
            num(dn, 2)
        ));
    }
    let mut t = if let (true, Some(rd)) = (soil.assumed, ground_rd) {
        // prescribed by its bearing, as a statician's report puts it
        let mut t = format!(
            "Inžinierskogeologický prieskum nebol k dispozícii. Základy sú navrhnuté (STN 73 1001, \
             STN EN 1997-1/NA – návrhový prístup 2) pre návrhovú únosnosť základovej pôdy \
             Rd = {} kPa",
            num(rd, 0)
        );
        if let Some(dn) = depth {
            t.push_str(&format!(
                " v hĺbke min. {} m do rastlého terénu",
                num(dn, 2)
            ));
        }
        t.push_str(", čo sa predpisuje pre realizáciu.");
        // the class and values, where given, too
        let mut rest: Vec<String> = parts.clone();
        let water = rest.pop();
        if !rest.is_empty() {
            t.push_str(&format!(
                " Predpokladaná základová pôda: {}",
                rest.join(", ")
            ));
            if let Some(w) = water {
                t.push_str(&format!(", {w}"));
            }
            t.push('.');
        } else if let Some(w) = water {
            let mut w = w;
            if let Some(f) = w.get_mut(0..1) {
                f.make_ascii_uppercase();
            }
            t.push_str(&format!(" {w}."));
        }
        t
    } else if soil.assumed {
        format!(
            "Inžinierskogeologický prieskum nebol k dispozícii. Statický výpočet základov \
             (STN 73 1001, STN EN 1997-1/NA – návrhový prístup 2) predpokladá túto základovú \
             pôdu, ktorá sa predpisuje pre realizáciu: {}.",
            parts.join(", ")
        )
    } else {
        format!(
            "Základy sú posúdené podľa STN 73 1001 a STN EN 1997-1/NA (návrhový prístup 2) na \
             základovú pôdu podľa inžinierskogeologického prieskumu: {}.",
            parts.join(", ")
        )
    };
    let rd_min = c
        .rows
        .iter()
        .filter_map(|r| r.rd)
        .fold(None, |a: Option<f64>, v| Some(a.map_or(v, |a| a.min(v))));
    let util = c
        .rows
        .iter()
        .filter_map(|r| {
            r.sigma_d
                .zip(r.rd)
                .filter(|x| x.1 > 0.0)
                .map(|(s, r)| s / r)
        })
        .fold(None, |a: Option<f64>, v| Some(a.map_or(v, |a| a.max(v))));
    if let (Some(_), Some(u), true, Some(_)) = (rd_min, util, soil.assumed, ground_rd) {
        t.push_str(&format!(
            " Najväčšie využitie únosnosti pod základmi σd/Rd = {}",
            num(u, 2)
        ));
        if let Some(sm) = c.sm {
            t.push_str(&format!(", priemerné sadanie {} mm", num(sm * 1000.0, 1)));
        }
        t.push('.');
    } else if let (Some(rd), Some(u)) = (rd_min, util) {
        t.push_str(&format!(
            " Pri nej vychádza najmenšia návrhová únosnosť pod základmi Rd = {} kPa a najväčšie \
             využitie σd/Rd = {}",
            num(rd, 1),
            num(u, 2)
        ));
        if let Some(sm) = c.sm {
            t.push_str(&format!(", priemerné sadanie {} mm", num(sm * 1000.0, 1)));
        }
        t.push('.');
    }
    if let (true, Some(rd)) = (soil.assumed, ground_rd) {
        t.push_str(&format!(
            "\n\nPred betonážou základov musí geotechnik alebo statik overiť základovú pôdu \
             zastihnutú v základovej škáre a zápisom do stavebného denníka potvrdiť, že jej \
             návrhová únosnosť je najmenej Rd = {} kPa{}. Ak to splnené nie je (nižšia únosnosť, \
             násyp alebo ornica v škáre, podzemná voda), statický výpočet základov sa musí \
             prepočítať a základy upraviť podľa skutočných pomerov.",
            num(rd, 0),
            if depth.is_some() {
                " a škára je v rastlom teréne v predpísanej hĺbke"
            } else {
                ""
            }
        ));
    } else if soil.assumed {
        t.push_str(
            "\n\nPred betonážou základov musí geotechnik alebo statik overiť základovú pôdu \
             zastihnutú v základovej škáre a zápisom do stavebného denníka potvrdiť, že zodpovedá \
             predpokladu. Ak mu nezodpovedá (iná trieda alebo konzistencia, horšie parametre, \
             podzemná voda), statický výpočet základov sa musí prepočítať a základy upraviť podľa \
             skutočných pomerov.",
        );
    }
    Some(t)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::resize;

    fn t(id: &str, cols: &[&str], rows: &[&[&str]]) -> ParamTable {
        ParamTable {
            id: id.into(),
            norm: String::new(),
            edition: String::new(),
            columns: cols.iter().map(|c| c.to_string()).collect(),
            rows: rows
                .iter()
                .map(|r| r.iter().map(|c| c.to_string()).collect())
                .collect(),
            changed: vec![],
        }
    }

    /// The values of pbs/statika-parametre.tsv the check reads (STN 73
    /// 1001), for the tests only.
    pub fn test_tables() -> Vec<ParamTable> {
        let kv = |k: &str, v: &str| -> Vec<String> { vec![k.into(), v.into()] };
        let rules = [
            ("gk1_column", "250"),
            ("gk1_wall", "100"),
            ("depth_frost", "0,8"),
            ("depth_frost_protected", "0,4"),
            ("depth_unstable", "1,6"),
            ("ecc_max", "1/3"),
            ("gamma_R", "1,4"),
            ("gamma_cu", "1,0"),
            ("gamma_phi", "1,0"),
            ("gamma_c", "1,0"),
            ("gamma_gamma", "1,0"),
            ("u_sc_k", "0,2"),
            ("u_sc_square", "1,2"),
            ("d_ng_k", "1,5"),
            ("d_sc_k", "0,2"),
            ("d_sg_k", "0,3"),
            ("d_dc_k", "0,1"),
            ("d_dq_k", "0,1"),
            ("char_point", "0,37"),
            ("rock_gamma_R", "1"),
            ("rock_gamma_M", "1"),
        ];
        let mut r = t(T_RULES, &["key", "value"], &[]);
        r.rows = rules.iter().map(|(k, v)| kv(k, v)).collect();
        vec![
            r,
            t(
                T_ZONE,
                &["key", "zs", "ls", "gw"],
                &[&["coarse", "2", "6", "2"], &["other", "1", "2,5", "1"]],
            ),
            t(
                T_ROCK_R,
                &["key", "sc_hi", "r_hi", "sc_lo", "r_lo"],
                &[&["R1", "", "15", "", "15"], &["R4", "15", "10", "5", "6"]],
            ),
            t(
                T_ROCK_P,
                &["key", "p"],
                &[&["small", "1"], &["medium", "1,8"]],
            ),
            t(
                T_M,
                &["key", "m", "edef_max"],
                &[
                    &["F_soft", "0,1", "4"],
                    &["F4", "0,2", ""],
                    &["S3", "0,3", ""],
                ],
            ),
            t(
                T_SETTLE_LIM,
                &["key", "s_lim", "kind", "value"],
                &[&["4.1", "80", "LT", "0,0015"]],
            ),
            t(
                T_CHAR,
                &["key", "L1", "L1_5", "L2", "L3", "L5", "L10", "Linf"],
                &[
                    &[
                        "0,05", "0,9811", "0,9819", "0,9884", "0,9894", "0,9895", "0,9897",
                        "0,9896",
                    ],
                    &[
                        "0,50", "0,4088", "0,4622", "0,5032", "0,5550", "0,6032", "0,6264",
                        "0,6299",
                    ],
                    &[
                        "1,00", "0,2342", "0,2786", "0,3078", "0,3488", "0,4008", "0,4504",
                        "0,4674",
                    ],
                    &[
                        "2,00", "0,0939", "0,1279", "0,1457", "0,1749", "0,2057", "0,2479",
                        "0,2883",
                    ],
                    &[
                        "5,00", "0,0183", "0,0268", "0,0345", "0,0502", "0,0646", "0,0838",
                        "0,1251",
                    ],
                    &[
                        "20,00", "0,0012", "0,0015", "0,0024", "0,0035", "0,0058", "0,0105",
                        "0,0318",
                    ],
                ],
            ),
            t(
                T_UNIT_WEIGHT,
                &["key", "gamma_min", "gamma_max"],
                &[&["water", "10,0", "10,0"]],
            ),
        ]
    }

    #[test]
    fn the_corner_formula_gives_table_a2() {
        // STN 73 1001, tab. A.2: z/B 1,0, L/B 1,0 → 0,1752; z/B 2, L/B 3 → 0,1316
        assert!((corner(1.0, 1.0, 1.0) - 0.1752).abs() < 1e-4);
        assert!((corner(3.0, 1.0, 2.0) - 0.1316).abs() < 3e-4);
        assert!((corner(1.0, 1.0, 0.25) - 0.2473).abs() < 1e-4);
    }

    #[test]
    fn the_rectangles_summed_give_table_a3() {
        // under the characteristic point, from the corner formula: within
        // 1 % of table A.3 (z/B 1, L/B 1: 0,2342; z/B 3, L/B 1: 0,0473)
        let at = |l: f64, b: f64, z: f64| under_rect(l, b, 0.37 * l, 0.37 * b, z);
        assert!((at(1.0, 1.0, 1.0) - 0.2342).abs() < 0.002);
        assert!((at(1.0, 1.0, 3.0) - 0.0473).abs() < 0.001);
        // a point outside the rectangle gets less than its edge
        assert!(under_rect(1.0, 1.0, 2.0, 0.0, 0.5) < under_rect(1.0, 1.0, 0.5, 0.0, 0.5));
        // the centre of a square at the surface: the whole load
        assert!((under_rect(1.0, 1.0, 0.0, 0.0, 1e-6) - 1.0).abs() < 1e-3);
    }

    #[test]
    fn table_a3_is_read_between_its_rows_and_columns() {
        let tables = test_tables();
        let tab = char_table(&tables).unwrap();
        assert!((char_ratio(&tab, 1.0, 1.0) - 0.2342).abs() < 1e-9);
        assert!((char_ratio(&tab, 1.0, 0.0) - 0.4674).abs() < 1e-9);
        // L/B 1,5 (B/L 2/3)
        assert!((char_ratio(&tab, 0.5, 1.0 / 1.5) - 0.4622).abs() < 1e-9);
        // straight to 1 at the underside
        assert!((char_ratio(&tab, 0.0, 1.0) - 1.0).abs() < 1e-9);
        assert_eq!(char_ratio(&tab, 25.0, 1.0), 0.0);
    }

    #[test]
    fn the_bearing_factors_are_the_norms() {
        // Nq at 30°: tg²60°·e^(π·tg30°) = 18,40; Nc = 30,14; Nγ = 1,5·17,40·tg30° = 15,07
        let (nc, nq, ng) = factors(30.0, 1.5);
        assert!((nq - 18.40).abs() < 0.01, "{nq}");
        assert!((nc - 30.14).abs() < 0.01, "{nc}");
        assert!((ng - 15.07).abs() < 0.01, "{ng}");
        // at 0: Nc = π + 2 (the limit of (11)), Nq = 1, Nγ = 0
        let (nc, nq, ng) = factors(0.0, 1.5);
        assert!((nc - (PI + 2.0)).abs() < 1e-9 && (nq - 1.0).abs() < 1e-9 && ng.abs() < 1e-9);
    }

    /// A pad too small for the bearing typed gets the least size by 50 mm
    /// with which σd ≤ Rd (its own weight growing with it); taken over it
    /// passes, 50 mm less does not.
    #[test]
    fn a_pad_too_small_gets_the_least_size_by_50_mm() {
        use creabim_core::{Column, Element, Footing, Level, Material, Profile, Transaction};
        let mut m = Model::new();
        let lv = Element::new(
            "1. NP",
            ElementKind::Level(Level {
                elevation: 0.0,
                height: 3.0,
            }),
        );
        let l = lv.id;
        let mat = Element::new(
            "Betón",
            ElementKind::Material(Material {
                density: Some(2500.0),
                ..Default::default()
            }),
        );
        let mat_id = mat.id;
        let mut c = Column::new(
            l,
            DVec2::ZERO,
            Profile::Rectangle {
                width: 0.3,
                depth: 0.3,
            },
        );
        c.height = Some(3.0);
        c.material = Some(mat_id);
        let c = Element::new("Stĺp", ElementKind::Column(c));
        let col = match &c.kind {
            ElementKind::Column(x) => x.clone(),
            _ => unreachable!(),
        };
        let mut pad = Footing::under_column(c.id, &col);
        pad.width = 0.6;
        pad.length = 0.6;
        pad.thickness = 0.5;
        pad.material = Some(mat_id);
        let pad = Element::new("Pätka", ElementKind::Footing(pad));
        let pad_id = pad.id;
        Transaction::new("t")
            .insert(lv)
            .insert(mat)
            .insert(c)
            .insert(pad)
            .apply(&mut m)
            .unwrap();
        let mut t = statics::template();
        let add = creabim_core::fireparams::parse(concat!(
            "#table stat_combination\n#columns key\tvalue\ttext\nexpression\t6.10\t\ngamma_G_sup\t1,35\t\ngamma_G_inf\t1,0\t\ngamma_Q\t1,5\t\nxi\t0,85\t\n",
            "#table stat_psi\n#columns key\tpsi0\tpsi1\tpsi2\ttext\nA\t0,7\t0,5\t0,3\t\nsnow_up_to_1000\t0,5\t0,2\t0\t\n",
        ));
        t.retain(|x| {
            !add.iter().any(|a| a.id == x.id) && !test_tables().iter().any(|a| a.id == x.id)
        });
        t.extend(add);
        t.extend(test_tables());
        let s = Settings {
            ground_rd: Some(30.0),
            soil: Soil {
                gamma: Some(19.0),
                terrain: Some(0.0),
                ..Default::default()
            },
            ..Default::default()
        };
        let td = statics::take_down(&m, &s, &t);
        let fc = check(&m, &td, &t, &s);
        let r = fc.rows.iter().find(|r| r.id == pad_id).expect("the pad");
        assert!(r.sigma_d.unwrap() > 30.0, "{r:?} {:?}", fc.missing);
        let ps = proposals(&m, &td, &t, &s, &fc);
        let p = ps
            .iter()
            .find(|p| p.ids == vec![pad_id])
            .expect("a proposal");
        assert!(p.to.is_some(), "{p:?}");
        let size = |m: &Model| match &m.get(pad_id).unwrap().kind {
            ElementKind::Footing(f) => (f.width, f.length),
            _ => unreachable!(),
        };
        let m2 = resize::with(&m, &p.after).unwrap();
        let (b, l) = size(&m2);
        assert!(((b * 20.0).round() - b * 20.0).abs() < 1e-9 && (b - l).abs() < 1e-9);
        let pass = |b: f64| {
            let mut e = m.get(pad_id).unwrap().clone();
            if let ElementKind::Footing(f) = &mut e.kind {
                f.width = b;
                f.length = b;
            }
            let m3 = resize::with(&m, &[e]).unwrap();
            let td3 = statics::take_down(&m3, &s, &t);
            let r = check(&m3, &td3, &t, &s)
                .rows
                .into_iter()
                .find(|r| r.id == pad_id)
                .unwrap();
            r.sigma_d.unwrap() <= r.rd.unwrap() + 1e-9
        };
        assert!(pass(b), "{b}");
        assert!(!pass(b - 0.05), "{b}");
    }

    #[test]
    fn a_strip_on_clay_by_hand() {
        // B 0,6, L 10, D 1,0, φ 20°, c 10 kPa, γ 19: (10) by hand
        let r = Rules::of(&test_tables()).unwrap();
        let x = Bearing {
            b: 0.6,
            l: 10.0,
            d: 1.0,
            q: 19.0,
            gamma: 19.0,
            phi_d: 20.0,
            c_d: 10.0,
        };
        let d = drained(&r, &x);
        let p = 20f64.to_radians();
        let nq = (PI / 4.0 + p / 2.0).tan().powi(2) * (PI * p.tan()).exp();
        let nc = (nq - 1.0) / p.tan();
        let ng = 1.5 * (nq - 1.0) * p.tan();
        let bl = 0.06;
        let sc = 1.0 + 0.2 * bl;
        let sq = 1.0 + bl * p.sin();
        let sg = 1.0 - 0.3 * bl;
        let dc = 1.0 + 0.1 * (1.0f64 / 0.6).sqrt();
        let dq = 1.0 + 0.1 * (1.0 / 0.6 * (2.0 * p).sin()).sqrt();
        let rd = (10.0 * nc * sc * dc + 19.0 * nq * sq * dq + 19.0 * 0.3 * ng * sg) / 1.4;
        assert!((d.rd - rd).abs() < 1e-9);
        assert!(d.rd > 200.0 && d.rd < 400.0, "{}", d.rd);
        // undrained (9): ((π+2)·cu·sc + q)/γR
        let u = undrained(&r, 1.0, 1.0, 50.0, 19.0);
        assert!((u - ((PI + 2.0) * 50.0 * 1.2 + 19.0) / 1.4).abs() < 1e-9);
    }

    #[test]
    fn rock_r_is_straight_between_its_points() {
        let tables = test_tables();
        assert_eq!(rock_r(&tables, "R1", 3.0), Some(15.0));
        assert_eq!(rock_r(&tables, "R4", 10.0), Some(8.0));
        assert_eq!(rock_r(&tables, "R4", 20.0), Some(10.0));
        assert_eq!(rock_r(&tables, "R4", 1.0), Some(6.0));
    }

    #[test]
    fn a_lone_pad_settles_as_the_formula_says() {
        // a 1 × 1 pad, 100 kPa, Eoed 10 MPa, m 0: s = f·B/Eoed·∫ I dz/B
        let tables = test_tables();
        let tab = char_table(&tables).unwrap();
        let rect = Rect {
            centre: DVec2::ZERO,
            u: DVec2::X,
            l: 1.0,
            b: 1.0,
            base: -1.0,
            f: 100.0,
        };
        let c = Compress {
            eoed: 10_000.0,
            m: 0.0,
            gamma: 19.0,
            gamma_sub: 9.0,
            water: None,
            original: 0.0,
        };
        let (s, zone) = settlement(std::slice::from_ref(&rect), 0, &c, &tab, 0.37);
        // ∫ table A.3 (L/B 1) over z/B 0…20 ≈ 1,2 → about 12 mm
        assert!(s > 0.009 && s < 0.015, "{s}");
        assert!((zone - 20.0).abs() < 0.06);
        // with m the zone ends where σz = m·σor, and it settles less
        let c2 = Compress { m: 0.2, ..c };
        let (s2, zone2) = settlement(std::slice::from_ref(&rect), 0, &c2, &tab, 0.37);
        assert!(s2 < s && zone2 < zone, "{s2} {zone2}");
        // a neighbour adds
        let other = Rect {
            centre: DVec2::new(1.5, 0.0),
            ..rect.clone()
        };
        let (s3, _) = settlement(&[rect, other], 0, &c2, &tab, 0.37);
        assert!(s3 > s2);
    }

    #[test]
    fn fractions_are_read() {
        assert!((fraction("1/3").unwrap() - 1.0 / 3.0).abs() < 1e-12);
        assert_eq!(fraction("0,8"), Some(0.8));
    }

    #[test]
    fn an_assumed_soil_is_prescribed_with_its_recalculation() {
        let soil = Soil {
            class: "F4".into(),
            description: "íl piesčitý, tuhý".into(),
            phi: Some(21.0),
            c: Some(12.0),
            gamma: Some(19.5),
            edef: Some(5.0),
            nu: Some(0.35),
            assumed: true,
            ..Default::default()
        };
        let c = Check {
            rows: vec![Row {
                id: ElementId::default(),
                name: "Základový pás 01".into(),
                strip: true,
                verdict: String::new(),
                sigma_d: Some(60.0),
                rd: Some(300.0),
                s: None,
                lines: vec![],
            }],
            sm: Some(0.0024),
            ..Default::default()
        };
        let t = report_text(&soil, None, &c, &test_tables()).unwrap();
        eprintln!("{t}");
        assert!(t.contains("predpokladá"));
        assert!(t.contains("trieda F4 (íl piesčitý, tuhý)"));
        assert!(t.contains("φk = 21,0°"));
        assert!(t.contains("Rd = 300,0 kPa"));
        assert!(t.contains("σd/Rd = 0,20"));
        assert!(t.contains("2,4 mm"));
        assert!(t.contains("prepočítať"));
        // from a survey: no prescription
        let survey = Soil {
            assumed: false,
            ..soil
        };
        let t = report_text(&survey, None, &c, &test_tables()).unwrap();
        assert!(t.contains("prieskumu") && !t.contains("prepočítať"));
        // nothing given: nothing said
        assert!(report_text(&Soil::default(), None, &c, &test_tables()).is_none());
    }

    #[test]
    fn a_preset_fills_the_cautious_bounds_and_clears_what_its_source_lacks() {
        let tables = vec![t(
            T_SOILS,
            &[
                "key", "class", "state", "name", "gamma", "nu", "phi_min", "phi_max", "c_min",
                "c_max", "cu", "edef_min", "edef_max", "source", "rdt", "rdt_note",
            ],
            &[
                &[
                    "F5_stiff",
                    "F5",
                    "tuhá",
                    "silt (ML, MI)",
                    "20,0",
                    "0,40",
                    "19",
                    "23",
                    "8",
                    "16",
                    "60",
                    "3",
                    "5",
                    "N",
                    "200",
                    "D ≤ 1,5 m",
                ],
                &[
                    "G1_medium",
                    "G1",
                    "stredne uľahnutá",
                    "štrk (GW)",
                    "",
                    "",
                    "36",
                    "41",
                    "",
                    "",
                    "",
                    "250",
                    "390",
                    "U",
                ],
            ],
        )];
        let p = presets(&tables);
        assert_eq!(p.len(), 2);
        let mut soil = Soil {
            c: Some(12.0),
            ..Default::default()
        };
        p[0].apply(&mut soil);
        assert_eq!(soil.class, "F5");
        assert_eq!(
            (soil.phi, soil.c, soil.edef),
            (Some(19.0), Some(8.0), Some(3.0))
        );
        assert_eq!(
            (soil.gamma, soil.nu, soil.cu),
            (Some(20.0), Some(0.4), Some(60.0))
        );
        assert!(soil.soft);
        p[1].apply(&mut soil);
        assert_eq!((soil.phi, soil.edef), (Some(36.0), Some(250.0)));
        // the gravel's source gives no c, γ, ν: none is kept from before
        assert_eq!(
            (soil.c, soil.gamma, soil.nu, soil.cu),
            (None, None, None, None)
        );
        assert!(!soil.soft);
        assert!(p[1].label().starts_with("G1 stredne uľahnutá – štrk (GW)"));
        assert_eq!((p[0].rdt, p[1].rdt), (Some(200.0), None));
        assert_eq!(
            p[0].label(),
            "F5 tuhá – silt (ML, MI): φ 19°, c 8, Edef 3, Rdt 200"
        );
        assert!(!p[1].label().contains('U'));
    }

    #[test]
    fn a_soil_prescribed_by_its_bearing_reads_as_a_staticians_report() {
        // George 2026-12-16, a statician's report: "Rdt = 250 kPa v hĺbke
        // min. 1,00 m do rastlého terénu"
        let soil = Soil {
            gamma: Some(19.0),
            assumed: true,
            natural_depth: Some(PRESCRIBED_DEPTH),
            ..Default::default()
        };
        let c = Check {
            rows: vec![Row {
                id: ElementId::default(),
                name: "Základový pás 01".into(),
                strip: true,
                verdict: String::new(),
                sigma_d: Some(60.0),
                rd: Some(PRESCRIBED_RD),
                s: None,
                lines: vec![],
            }],
            ..Default::default()
        };
        let t = report_text(&soil, Some(PRESCRIBED_RD), &c, &test_tables()).unwrap();
        eprintln!("{t}");
        assert!(t.contains("pre návrhovú únosnosť základovej pôdy Rd = 250 kPa v hĺbke min. 1,00 m do rastlého terénu"));
        assert!(t.contains("objemová tiaž γ = 19,0 kN/m³, podzemná voda"));
        assert!(t.contains("σd/Rd = 0,24"));
        assert!(t.contains("najmenej Rd = 250 kPa a škára je v rastlom teréne"));
        assert!(!t.contains("trieda"));
    }
}
