//! The check of a classic timber roof (posúdenie klasického krovu),
//! George 2026-12-06, in the form and by the method of his sample ("Statika
//! Falusi", 04/2019: FIN EC, ENV 1995-1-1):
//!
//! 1. the loads per m² of the roof (its build-up layer by layer, the
//!    roofing, the snow) and of a ceiling hung on the lowest collar ties;
//! 2. each cross frame (väzba krovu) of the drawn timber as a plane frame
//!    ([`crate::frame2d`]): the rafter pair, the collar ties (a pair of
//!    boards one member, as the sample's "2 obdĺžniky (50,220,50)"), the
//!    posts, struts and tie beams in its plane; the wall plates and the
//!    purlins under the rafters its supports; load cases self-weight,
//!    permanent and snow; the combinations of STN EN 1990 (6.10);
//! 3. each middle purlin as a beam on its posts, loaded by the rafters'
//!    reactions, the posts and knee braces with it;
//! 4. each member checked by STN EN 1995-1-1: tension, compression,
//!    bending, shear, tension or compression with bending, buckling (kc)
//!    and lateral torsional buckling (kcrit); the deflections; the
//!    reactions on the wall plates.
//!
//! Every value of a norm comes from the project's tables
//! ([`crate::statics`]); an empty one leaves its check out and says what
//! it waits for, never guessed. George chose 2026-12-06 to take the values
//! his sample prints until he has the Eurocodes, labelled so: the tables
//! say where their values come from (edition), and the report repeats it.

#![allow(clippy::needless_range_loop)] // index loops over matrices and dofs

use crate::frame2d::DIVISIONS;
use crate::frame2d::{self, Case, LineLoad, Member, Node, NodeLoad, PointLoad, Solution};
use crate::resize::{self, Proposal};
use crate::statics::{
    self, value, Accidental, T_COMBINATION, T_PSI, T_TIMBER, T_TIMBER_DEFLECTION,
};
use crate::statics::{T_TIMBER_DURATION, T_TIMBER_GAMMA, T_TIMBER_KDEF, T_TIMBER_KMOD};
use crate::wind::{self, RoofWind};
use creabim_core::fireparams::ParamTable;
use creabim_core::framing::{self, EndFix, Role, SectionData};
use creabim_core::results::{CalcValue as V, ResultSet, Unit};
use creabim_core::{polygon, ElementId, ElementKind, Model};
use glam::{DVec2, DVec3};
use serde::{Deserialize, Serialize};

/// The coefficients of STN EN 1995-1-1 the checks take besides the
/// strength classes and kmod: in the project's tables like the rest.
pub const T_TIMBER_COEF: &str = "stat_timber_coef";

/// The calculation's key among the written results.
pub const CALC: &str = "roofcheck";

/// The rows of [`T_TIMBER_COEF`], every value empty (doplní sa z normy).
pub fn coef_template() -> ParamTable {
    let rows: [(&str, &str); 13] = [
        ("km", "km pre obdĺžnikový prierez (čl. 6.1.6(2))"),
        ("kcr", "kcr pre šmyk rastlého dreva (čl. 6.1.7(2) + NA)"),
        ("beta_c", "βc pre rastlé drevo (6.29)"),
        ("lambda_rel0", "λrel, do ktorej kc = 1 (čl. 6.3.2(2))"),
        ("sigma_crit", "c v σm,crit = c·b²·E0,05 / (h·lef) (6.32)"),
        ("lambda_m1", "λrel,m, do ktorej kcrit = 1 (6.34)"),
        ("lambda_m2", "λrel,m, nad ktorou kcrit = 1/λrel,m² (6.34)"),
        ("kcrit_a", "kcrit = a − b·λrel,m: a (6.34)"),
        ("kcrit_b", "kcrit = a − b·λrel,m: b (6.34)"),
        ("kh_ref", "kh: výška h [mm], pod ktorou kh > 1 (čl. 3.2(3))"),
        ("kh_exp", "kh = (h_ref / h)^exp, exponent (3.1)"),
        ("kh_max", "kh najviac (3.1)"),
        (
            "rho_selfweight",
            "hustota dreva pre vlastnú tiaž [kg/m³] (STN EN 1991-1-1, STN EN 338)",
        ),
    ];
    let mut rows: Vec<Vec<String>> = rows
        .iter()
        .map(|(k, t)| vec![k.to_string(), String::new(), t.to_string()])
        .collect();
    rows.push(vec![
        "snow_drift".into(),
        String::new(),
        "nerovnomerný sneh: μ na odľahčenej strane / μ1 (STN EN 1991-1-3, obr. 5.3)".into(),
    ]);
    ParamTable {
        id: T_TIMBER_COEF.into(),
        norm: "STN EN 1995-1-1 + NA, STN EN 1991-1-1, STN EN 1991-1-3".into(),
        edition: String::new(),
        columns: vec!["key".into(), "value".into(), "text".into()],
        rows,
        changed: vec![],
    }
}

/// The timber's density for self-weight, kg/m³ (the material list's
/// kg/m).
pub fn density(tables: &[ParamTable]) -> Option<f64> {
    coef(tables, "rho_selfweight")
}

fn coef(tables: &[ParamTable], key: &str) -> Option<f64> {
    value(tables, T_TIMBER_COEF, key, "value")
}

/// Where the values of table `id` come from, as the table says
/// (its edition): the report names it at each value.
pub fn source(tables: &[ParamTable], id: &str) -> String {
    let t = tables.iter().find(|t| t.id == id);
    match t {
        Some(t) if !t.edition.trim().is_empty() => format!("{} – {}", t.norm, t.edition.trim()),
        Some(t) => t.norm.clone(),
        None => id.to_string(),
    }
}

// -------------------------------------------------------------- settings

/// What the designer sets for the check, kept with its written results.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// The permanent load of the roof's build-up and roofing, kN/m² of
    /// the slope, typed (the sample's 0,70); none takes the roof's
    /// build-up from its layers' densities.
    pub roof_g: Option<f64>,
    /// The snow on the roof s, kN/m² of plan, typed; none takes
    /// μ1·Ce·Ct·sk from the tables and the project's snow zone.
    pub snow: Option<f64>,
    /// A ceiling hung on the lowest collar ties or tie beams, gk kN/m²
    /// (the sample: 0,40, "zaťaženie stropu").
    pub ceiling: f64,
    /// One wall-plate support of each frame slides across (the other
    /// holds): a frame with a tie between its feet. Off: both hold.
    pub slide: bool,
    /// The ridge purlin carries the rafters (off: only stiffens, as the
    /// sample's "stužujúca vrcholová väznica").
    pub ridge_support: bool,
    /// A rafter buckles in its plane over its whole length, eaves to
    /// ridge (the sample, on the safe side); off: between the frame's
    /// nodes.
    pub rafter_whole: bool,
    /// The frame shown in the window, by number.
    pub shown: usize,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            roof_g: None,
            snow: None,
            ceiling: 0.0,
            slide: true,
            ridge_support: false,
            rafter_whole: true,
            shown: 0,
        }
    }
}

// --------------------------------------------------------------- members

/// A member's section in a frame: one piece or a pair of boards either
/// side of the rafters, as one.
#[derive(Clone, Debug, PartialEq)]
pub struct Sect {
    /// "100/180", "2 × 50/220".
    pub name: String,
    /// One piece's width and height, m.
    pub b: f64,
    pub h: f64,
    pub pieces: usize,
    pub area: f64,
    pub iy: f64,
    pub iz: f64,
    pub wy: f64,
    pub wz: f64,
}

impl Sect {
    fn of(s: &SectionData, offsets: &[f64]) -> Sect {
        let n = offsets.len().max(1);
        let mean = offsets.iter().sum::<f64>() / n as f64;
        let iz: f64 = offsets
            .iter()
            .map(|e| s.iz + s.area * (e - mean).powi(2))
            .sum::<f64>()
            .max(s.iz);
        let reach = offsets.iter().map(|e| (e - mean).abs()).fold(0.0, f64::max) + s.b / 2.0;
        let label = framing::section_label(s);
        Sect {
            name: if n > 1 {
                format!("{n} × {label}")
            } else {
                label
            },
            b: s.b,
            h: s.h,
            pieces: n,
            area: s.area * n as f64,
            iy: s.iy * n as f64,
            iz,
            wy: s.wy * n as f64,
            wz: iz / reach.max(1e-6),
        }
    }
    pub fn i_y(&self) -> f64 {
        (self.iy / self.area).sqrt()
    }
    pub fn i_z(&self) -> f64 {
        (self.iz / self.area).sqrt()
    }
}

/// A member of a frame: one drawn member, or a pair of collar boards.
#[derive(Clone, Debug, PartialEq)]
pub struct FrameMember {
    pub ids: Vec<ElementId>,
    pub role: Role,
    pub mark: String,
    pub sect: Sect,
    pub grade: String,
    /// Its axis in the frame (x across, z up), m: as drawn, before it is
    /// cut back to the frame's nodes.
    pub a: DVec2,
    pub b: DVec2,
    pub ends: [EndFix; 2],
    /// The finite members it became, in order from `a`.
    pub fe: Vec<usize>,
}

impl FrameMember {
    pub fn label(&self) -> String {
        format!("{} {}", self.mark, role_name(self.role))
    }
}

/// A role's name as the report writes it.
pub fn role_name(r: Role) -> &'static str {
    match r {
        Role::Rafter => "krokva",
        Role::Purlin => "stredová väznica",
        Role::RidgePurlin => "vrcholová väznica",
        Role::WallPlate => "pomúrnica",
        Role::Post => "stĺpik",
        Role::Collar => "kleštiny",
        Role::Strut => "vzpera",
        Role::KneeBrace => "pásik",
        Role::TieBeam => "väzný trám",
        Role::Trimmer => "výmena",
        Role::ValleyRafter => "úžlabná krokva",
        Role::HipRafter => "nárožná krokva",
        Role::Sprocket => "námetok",
        Role::Joist => "stropný trám",
        _ => "prvok",
    }
}

/// What holds a frame at a node.
#[derive(Clone, Debug, PartialEq)]
pub struct Support {
    pub node: usize,
    /// The member it rests on (a wall plate, a purlin), or a post's foot.
    pub by: Option<ElementId>,
    pub what: String,
    /// Held across too (not sliding).
    pub holds_x: bool,
}

/// The load cases besides the wind's.
pub const CASES: [&str; 6] = [
    "Vlastná tiaž",
    "Stále",
    "Sneh",
    "Sneh – vľavo odľahčený",
    "Sneh – vpravo odľahčený",
    "Úžitkové – strecha kategórie H",
];

/// The roof's imposed load of category H (not accessible, maintenance
/// only): never with the snow or the wind (STN EN 1991-1-1, 3.3.2(1)).
pub const H: usize = 5;

/// Every load case: the six of [`CASES`], then the wind's (one each
/// wind direction and its zones' pressure or suction, [`wind::CASES`]).
pub const NC: usize = 6 + wind::CASES;

/// The first wind case.
pub const W0: usize = 6;

/// Factors of the cases, the first five given, H's and the wind's none.
pub fn factors(f: [f64; 5]) -> [f64; NC] {
    let mut out = [0.0; NC];
    out[..5].copy_from_slice(&f);
    out
}

/// A case's name: one of [`CASES`] or the wind's of the frame.
pub fn case_name(f: &Frame, i: usize) -> String {
    match i {
        i if i < W0 => CASES[i].to_string(),
        i => match f.wind_names.get(i - W0) {
            Some(n) if n.starts_with("vietor") => format!("V{}", &n[1..]),
            Some(n) if !n.is_empty() => format!("Vietor – {n}"),
            _ => format!("Vietor {}", i - W0 + 1),
        },
    }
}

/// A case's short mark in a combination: G1, G2, S, Sľ, Sp, H, W1…
pub fn case_mark(i: usize) -> String {
    match i {
        i if i < W0 => ["G1", "G2", "S", "Sľ", "Sp", "H"][i].to_string(),
        i => format!("W{}", i - W0 + 1),
    }
}

/// A combination of the cases.
#[derive(Clone, Debug, PartialEq)]
pub struct Combo {
    pub name: String,
    pub factors: [f64; NC],
    /// Ultimate (únosnosť) or serviceability (použiteľnosť).
    pub uls: bool,
    /// Of the accidental situation (exceptional snow): γM and kmod of
    /// accidental loads.
    pub accidental: bool,
    /// kmod of its shortest load; none while a table lacks it.
    pub kmod: Option<f64>,
    pub kmod_class: String,
    pub sol: Solution,
}

/// A frame: a cross frame (väzba) of a rafter pair or a purlin's.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Frame {
    pub name: String,
    /// A cross frame (true) or a purlin with its posts.
    pub cross: bool,
    /// The frame's plane in plan: a point and the direction its x runs.
    pub origin: DVec2,
    pub dir: DVec2,
    /// Width of roof it carries, m (half the gaps to its neighbours).
    pub width: f64,
    pub members: Vec<FrameMember>,
    pub fe: frame2d::Frame,
    /// The finite members' owner (an index of `members`).
    pub owner: Vec<usize>,
    pub supports: Vec<Support>,
    pub cases: Vec<Case>,
    pub combos: Vec<Combo>,
    pub notes: Vec<String>,
    /// Frames alike (same members and loads): this one stands for them.
    pub alike: usize,
    /// The roof's pitch at its rafters, °.
    pub pitch: f64,
    /// The wind cases' names (by [`wind::CASES`]), empty without wind.
    pub wind_names: Vec<String>,
    /// Assessed as an existing structure ([`statics::Assessment`]).
    pub existing: bool,
}

/// One row of the load table (the sample's "Zaťaženie strechy").
#[derive(Clone, Debug, PartialEq)]
pub struct LoadRow {
    pub name: String,
    pub thick: Option<f64>,
    pub unit: Option<f64>,
    pub gk: f64,
    pub gamma: Option<f64>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct LoadTable {
    pub title: String,
    pub rows: Vec<LoadRow>,
    /// The permanent load, kN/m², and the snow (plan) when known.
    pub g: f64,
    pub s: Option<f64>,
    pub s_note: String,
    /// The imposed load of category H, kN/m² of the roof's plan, when
    /// known.
    pub h: Option<f64>,
    /// Its point load Qk, kN, checked on its own.
    pub h_point: Option<f64>,
}

/// A check of one member: the governing point and every criterion.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Check {
    pub ids: Vec<ElementId>,
    pub mark: String,
    pub role: String,
    pub sect: String,
    pub grade: String,
    pub frame: String,
    /// System length of the member, m.
    pub length: f64,
    pub combo: String,
    /// Where along it, m from its start.
    pub at: f64,
    pub kmod: Option<f64>,
    pub gamma_m: Option<f64>,
    /// Design N (tension +), V, M at the governing point.
    pub n: f64,
    pub v: f64,
    pub m: f64,
    /// Stresses and design strengths, MPa: (σt or σc, τ, σm), (f…).
    pub sigma_n: f64,
    pub tau: f64,
    pub sigma_m: f64,
    pub f_n: Option<f64>,
    pub f_v: Option<f64>,
    pub f_m: Option<f64>,
    /// Each criterion: (label, ratio or none, the formula's number, note).
    pub lines: Vec<(String, Option<f64>, String, String)>,
    pub util: Option<f64>,
    /// What it still waits for.
    pub waits: Vec<String>,
}

impl Check {
    pub fn ok(&self) -> Option<bool> {
        self.util.map(|u| u <= 1.0 + 1e-9)
    }
}

/// A reaction of a frame on what carries it.
#[derive(Clone, Debug, PartialEq)]
pub struct Reaction {
    pub frame: String,
    pub what: String,
    pub by: Option<ElementId>,
    /// Characteristic per case (Rz up +) and the ULS extreme, kN.
    pub rz: [f64; NC],
    pub rx: [f64; NC],
    pub rz_d: Option<f64>,
    /// The least Rz of the ULS combinations: below 0 the support is
    /// lifted (kotviť).
    pub rz_min: Option<f64>,
    pub rx_d: Option<f64>,
    /// The largest Rz of the accidental combinations (exceptional snow),
    /// apart from the others: its γM are others.
    pub rz_a: Option<f64>,
    /// Per m of the support (the reaction over the frame's width), kN/m.
    pub per_m: Option<f64>,
}

/// The whole check.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RoofCheck {
    pub roof: LoadTable,
    pub ceiling: LoadTable,
    pub frames: Vec<Frame>,
    pub checks: Vec<Check>,
    pub reactions: Vec<Reaction>,
    /// Members drawn but not in any frame.
    pub left_out: Vec<String>,
    pub notes: Vec<String>,
    pub waits: Vec<String>,
    /// Sources of the values used, by table.
    pub sources: Vec<String>,
}

// -------------------------------------------------------------- geometry

struct Drawn {
    id: ElementId,
    role: Role,
    sec: SectionData,
    grade: String,
    ends: [EndFix; 2],
    a: DVec3,
    b: DVec3,
    mark: String,
}

fn drawn(model: &Model) -> Vec<Drawn> {
    let mut marks: Vec<(ElementId, String)> = vec![];
    for p in framing::positions(model, true) {
        for id in &p.members {
            marks.push((*id, p.mark.clone()));
        }
    }
    let mut out = vec![];
    for e in model.iter() {
        let Some(f) = framing::of(e) else { continue };
        if !f.role.is_timber() {
            continue;
        }
        let Some(sec) = framing::section(&f.section) else {
            continue;
        };
        let Some((a, b)) = framing::axis(model, e) else {
            continue;
        };
        if a.distance(b) < 1e-3 {
            continue;
        }
        out.push(Drawn {
            id: e.id,
            role: f.role,
            sec,
            grade: f.grade.trim().to_string(),
            ends: f.ends,
            a,
            b,
            mark: marks
                .iter()
                .find(|m| m.0 == e.id)
                .map(|m| m.1.clone())
                .unwrap_or_default(),
        });
    }
    out
}

fn canon(d: DVec2) -> DVec2 {
    if d.x < -1e-9 || (d.x.abs() <= 1e-9 && d.y < 0.0) {
        -d
    } else {
        d
    }
}

fn plan_dir(d: &Drawn) -> Option<DVec2> {
    let v = (d.b - d.a).truncate();
    (v.length() > 0.05).then(|| canon(v.normalize()))
}

/// Where segment p0-p1 and q0-q1 (2D) meet, each stretched by its
/// reach, as (point, t on p, t on q).
fn meet(p0: DVec2, p1: DVec2, q0: DVec2, q1: DVec2, rp: f64, rq: f64) -> Option<DVec2> {
    let (dp, dq) = (p1 - p0, q1 - q0);
    let den = dp.perp_dot(dq);
    if den.abs() < 1e-9 {
        return None;
    }
    let t = (q0 - p0).perp_dot(dq) / den;
    let u = (q0 - p0).perp_dot(dp) / den;
    let (lp, lq) = (dp.length(), dq.length());
    let ok = |t: f64, l: f64, r: f64| t * l >= -r && t * l <= l + r;
    (ok(t, lp, rp) && ok(u, lq, rq)).then(|| p0 + dp * t)
}

fn on_segment(p: DVec2, a: DVec2, b: DVec2, tol: f64) -> Option<f64> {
    let d = b - a;
    let l2 = d.length_squared();
    if l2 < 1e-12 {
        return None;
    }
    let t = (p - a).dot(d) / l2;
    if !(-1e-6..=1.0 + 1e-6).contains(&t) {
        return None;
    }
    let q = a + d * t.clamp(0.0, 1.0);
    (q.distance(p) <= tol).then_some(t)
}

// ----------------------------------------------------------------- loads

fn snow_on_roof(
    model: &Model,
    ss: &statics::Settings,
    s: &Settings,
    tables: &[ParamTable],
    pitch: f64,
) -> (Option<f64>, String) {
    if let Some(v) = s.snow {
        return (Some(v), "zadané v posúdení".into());
    }
    let altitude = statics::site_altitude(model, ss);
    let sk = statics::ground_snow(tables, &ss.snow_zone, altitude);
    // snow guards keep the snow on the slope: μ1 as on a flat roof (as
    // the take-down and the steel frame)
    let mu = statics::mu1(tables, if ss.snow_guards { 0.0 } else { pitch });
    let ce = value(tables, statics::T_SNOW_EXPOSURE, &ss.exposure, "value");
    let ct = value(tables, statics::T_SNOW_EXPOSURE, "Ct", "value");
    match (sk, mu, ce, ct) {
        (Some(sk), Some(mu), Some(ce), Some(ct)) => (
            Some(mu * ce * ct * sk),
            format!("s = μ1·Ce·Ct·sk = {:.2}·{:.2}·{:.2}·{:.2}", mu, ce, ct, sk).replace('.', ","),
        ),
        _ => (
            None,
            format!(
                "sneh na streche: {}",
                [
                    sk.is_none().then_some("snehová oblasť / sk"),
                    mu.is_none().then_some("μ1"),
                    ce.is_none().then_some("Ce"),
                    ct.is_none().then_some("Ct"),
                ]
                .into_iter()
                .flatten()
                .collect::<Vec<_>>()
                .join(", ")
                    + " doplní sa z normy, alebo zadaj s v posúdení"
            ),
        ),
    }
}

/// The roof over a plan point: its element, pitch and the self-weight of
/// its build-up per m² of slope with the layers.
fn roof_at(model: &Model, p: DVec2) -> Option<(ElementId, f64)> {
    model.iter().find_map(|e| match &e.kind {
        ElementKind::Roof(r) if r.boundary.len() >= 3 => {
            let o = creabim_core::walls::grown(&r.boundary, r.overhang + 0.05);
            polygon::contains(&o, p).then_some((e.id, r.pitch))
        }
        _ => None,
    })
}

fn roof_table(
    model: &Model,
    roof: Option<ElementId>,
    ss: &statics::Settings,
    s: &Settings,
    tables: &[ParamTable],
    snow: (Option<f64>, String),
    gg: Option<f64>,
) -> LoadTable {
    let mut t = LoadTable {
        title: "Zaťaženie strechy".into(),
        ..Default::default()
    };
    if let Some(g) = s.roof_g {
        t.rows.push(LoadRow {
            name: "skladba strechy a krytina (zadané v posúdení)".into(),
            thick: None,
            unit: None,
            gk: g,
            gamma: gg,
        });
        t.g = g;
        t.s = snow.0;
        t.s_note = snow.1;
        return t;
    }
    if let Some(r) = roof {
        let (_, parts) = statics::build_up(model, r);
        for p in parts {
            t.rows.push(LoadRow {
                name: p.name,
                thick: Some(p.size),
                unit: p.unit_weight,
                gk: p.load,
                gamma: gg,
            });
        }
    }
    if !ss.roofing.trim().is_empty() {
        if let Some(v) = value(tables, statics::T_ROOF_LOADS, ss.roofing.trim(), "value") {
            t.rows.push(LoadRow {
                name: format!("krytina ({})", ss.roofing.trim()),
                thick: None,
                unit: None,
                gk: v,
                gamma: gg,
            });
        }
    }
    t.g = t.rows.iter().map(|r| r.gk).sum();
    t.s = snow.0;
    t.s_note = snow.1;
    t
}

// ---------------------------------------------------------------- frames

struct Ctx<'a> {
    tables: &'a [ParamTable],
    s: &'a Settings,
    /// Self-weight density, kN/m³.
    unit_weight: Option<f64>,
    g_roof: f64,
    snow: Option<f64>,
    /// The imposed load of category H, kN/m² of the roof's plan.
    imposed: Option<f64>,
    drift: Option<f64>,
    /// The wind on the frame's roof.
    wind: Option<&'a RoofWind>,
}

fn e_mean(tables: &[ParamTable], grade: &str) -> Option<f64> {
    value(tables, T_TIMBER, grade, "E0_mean")
}

/// Build a frame from its members (in the frame's coordinates) and
/// supports at points; none when nothing holds it.
fn assemble(
    mut f: Frame,
    hold: Vec<(DVec2, Option<ElementId>, String, [bool; 3])>,
    cx: &Ctx,
) -> Option<Frame> {
    // nodes: the ends, where members meet, the supports
    let mut pts: Vec<DVec2> = vec![];
    let add = |pts: &mut Vec<DVec2>, p: DVec2| -> usize {
        if let Some(i) = pts.iter().position(|q| q.distance(p) < 0.01) {
            return i;
        }
        pts.push(p);
        pts.len() - 1
    };
    for m in &f.members {
        add(&mut pts, m.a);
        add(&mut pts, m.b);
    }
    let n = f.members.len();
    for i in 0..n {
        for j in i + 1..n {
            let (mi, mj) = (&f.members[i], &f.members[j]);
            let ri = mi.sect.h / 2.0 + mj.sect.h / 2.0 + 0.06;
            let rj = ri;
            if let Some(p) = meet(mi.a, mi.b, mj.a, mj.b, rj, ri) {
                add(&mut pts, p);
            }
        }
    }
    for (p, ..) in &hold {
        add(&mut pts, *p);
    }
    // each member's nodes along it; hinges at its ends as drawn
    let mut nodes_on: Vec<Vec<(f64, usize)>> = vec![];
    for m in &f.members {
        let mut on: Vec<(f64, usize)> = vec![];
        // stretch the member to the meeting points just past its ends
        let reach = m.sect.h / 2.0 + 0.30;
        let d = (m.b - m.a).normalize_or_zero();
        let (a, b) = (m.a - d * reach, m.b + d * reach);
        for (i, p) in pts.iter().enumerate() {
            if let Some(t) = on_segment(*p, a, b, 0.012) {
                on.push((t, i));
            }
        }
        on.sort_by(|x, y| x.0.total_cmp(&y.0));
        on.dedup_by(|x, y| x.1 == y.1);
        nodes_on.push(on);
    }
    // which nodes connect something: on two members or a support
    let mut uses = vec![0usize; pts.len()];
    for on in &nodes_on {
        for (_, i) in on {
            uses[*i] += 1;
        }
    }
    let held: Vec<usize> = hold
        .iter()
        .filter_map(|(p, ..)| pts.iter().position(|q| q.distance(*p) < 0.011))
        .collect();
    let joint = |i: usize| uses[i] >= 2 || held.contains(&i);
    // members cut back to the joints (rafters keep their ends: the eaves)
    let mut kept: Vec<Vec<usize>> = vec![];
    for (k, m) in f.members.iter().enumerate() {
        let on = &nodes_on[k];
        let ends_at = |i: usize| -> bool {
            let p = pts[i];
            p.distance(m.a) < 0.012 || p.distance(m.b) < 0.012
        };
        let mut list: Vec<usize> = on
            .iter()
            .map(|x| x.1)
            .filter(|&i| joint(i) || ends_at(i))
            .collect();
        if !matches!(m.role, Role::Rafter | Role::Sprocket) {
            while list.len() > 2 && !joint(list[0]) {
                list.remove(0);
            }
            while list.len() > 2 && !joint(*list.last().unwrap()) {
                list.pop();
            }
        }
        kept.push(list);
    }
    // the frame's nodes are those in use
    let mut map = vec![usize::MAX; pts.len()];
    let mut nodes = vec![];
    for list in &kept {
        for &i in list {
            if map[i] == usize::MAX {
                map[i] = nodes.len();
                nodes.push(Node::free(pts[i].x, pts[i].y));
            }
        }
    }
    let mut supports = vec![];
    for (p, by, what, fix) in &hold {
        let Some(i) = pts.iter().position(|q| q.distance(*p) < 0.011) else {
            continue;
        };
        if map[i] == usize::MAX {
            continue;
        }
        let nd = &mut nodes[map[i]];
        for k in 0..3 {
            nd.fix[k] |= fix[k];
        }
        supports.push(Support {
            node: map[i],
            by: *by,
            what: what.clone(),
            holds_x: fix[0],
        });
    }
    if supports.is_empty() {
        return None;
    }
    // finite members
    let mut fe = frame2d::Frame {
        nodes,
        members: vec![],
    };
    let mut owner = vec![];
    for (k, list) in kept.iter().enumerate() {
        if list.len() < 2 {
            continue;
        }
        let m = &f.members[k];
        let e = e_mean(cx.tables, &m.grade).unwrap_or(1.0) * 1000.0;
        let last = list.len() - 2;
        let mut ids = vec![];
        for (j, w) in list.windows(2).enumerate() {
            let (na, nb) = (map[w[0]], map[w[1]]);
            if na == nb {
                continue;
            }
            // a hinge at the member's own ends where it meets another
            let hinge_a = j == 0 && m.ends[0] == EndFix::Pinned && uses[w[0]] >= 2;
            let hinge_b = j == last && m.ends[1] == EndFix::Pinned && uses[w[1]] >= 2;
            ids.push(fe.members.len());
            owner.push(k);
            fe.members.push(Member {
                a: na,
                b: nb,
                ea: e * m.sect.area,
                ei: e * m.sect.iy,
                hinge: [hinge_a, hinge_b],
            });
        }
        f.members[k].fe = ids;
    }
    // rafters meeting at the ridge: the hinge is the joint's, once
    f.fe = fe;
    f.owner = owner;
    f.supports = supports;
    Some(f)
}

/// The reactions of a frame on what carries it, by case and design.
fn reactions_of(f: &Frame) -> Vec<Reaction> {
    let mut out = vec![];
    let mid = {
        let xs: Vec<f64> = f.fe.nodes.iter().map(|n| n.x).collect();
        (xs.iter().copied().fold(f64::MAX, f64::min) + xs.iter().copied().fold(f64::MIN, f64::max))
            / 2.0
    };
    for sp in &f.supports {
        let x = f.fe.nodes[sp.node].x;
        let side = if x < mid - 0.05 {
            " vľavo"
        } else if x > mid + 0.05 {
            " vpravo"
        } else {
            ""
        };
        let mut r = Reaction {
            frame: f.name.clone(),
            what: format!("{}{side}", sp.what),
            by: sp.by,
            rz: [0.0; NC],
            rx: [0.0; NC],
            rz_d: None,
            rz_min: None,
            rx_d: None,
            rz_a: None,
            per_m: None,
        };
        let sols: Vec<Option<Solution>> = f.cases.iter().map(|c| f.fe.solve(c)).collect();
        for (i, s) in sols.iter().enumerate() {
            if let Some(s) = s {
                r.rz[i] = s.reactions[sp.node][1];
                r.rx[i] = s.reactions[sp.node][0];
            }
        }
        for c in f.combos.iter().filter(|c| c.uls) {
            let z = c.sol.reactions[sp.node][1];
            let x = c.sol.reactions[sp.node][0];
            if c.accidental {
                if r.rz_a.is_none_or(|v| z.abs() > v.abs()) {
                    r.rz_a = Some(z);
                }
                continue;
            }
            if r.rz_d.is_none_or(|v| z.abs() > v.abs()) {
                r.rz_d = Some(z);
            }
            if r.rz_min.is_none_or(|v| z < v) {
                r.rz_min = Some(z);
            }
            if r.rx_d.is_none_or(|v| x.abs() > v.abs()) {
                r.rx_d = Some(x);
            }
        }
        r.per_m = if f.cross {
            r.rz_d.map(|z| z / f.width.max(1e-6))
        } else {
            None
        };
        out.push(r);
    }
    out
}

/// [`assemble`], leaving out the members that hang on the frame at one
/// point only (a post whose purlin runs across the frame, the stub of a
/// knee brace standing out of its plane): they carry nothing in it and
/// would turn on their hinge. Each one left out is said in the notes.
fn assemble_firm(
    mut f: Frame,
    hold: Vec<(DVec2, Option<ElementId>, String, [bool; 3])>,
    cx: &Ctx,
) -> Option<Frame> {
    let mut said: Vec<String> = vec![];
    loop {
        let mut a = assemble(f.clone(), hold.clone(), cx)?;
        let nodes_of = |k: usize| -> Vec<usize> {
            let mut v: Vec<usize> = a.members[k]
                .fe
                .iter()
                .flat_map(|&i| [a.fe.members[i].a, a.fe.members[i].b])
                .collect();
            v.sort_unstable();
            v.dedup();
            v
        };
        let sets: Vec<Vec<usize>> = (0..a.members.len()).map(nodes_of).collect();
        let loose: Vec<usize> = (0..a.members.len())
            .filter(|&k| {
                let anchors = sets[k]
                    .iter()
                    .filter(|&&n| {
                        a.fe.nodes[n].fix.iter().any(|x| *x)
                            || sets
                                .iter()
                                .enumerate()
                                .any(|(j, s)| j != k && s.contains(&n))
                    })
                    .count();
                anchors < 2
            })
            .collect();
        if loose.is_empty() {
            a.notes.extend(said);
            return Some(a);
        }
        for &k in loose.iter().rev() {
            said.push(format!(
                "{} v rovine tejto väzby nenesie (pripojený len v jednom bode), vynechaný.",
                f.members[k].label()
            ));
            f.members.remove(k);
        }
        if f.members.is_empty() {
            return None;
        }
    }
}

/// A frame that would move (a mechanism) held as the roof holds it: a
/// purlin along its length by the rafters on it, each part of a cross
/// frame across at its lowest support; said in the notes, and if it
/// still moves, that too.
fn steady(f: &mut Frame, probe: &Case, purlin: bool) {
    if f.fe.solve(probe).is_some() {
        return;
    }
    if purlin {
        let node = f
            .members
            .iter()
            .find(|m| matches!(m.role, Role::Purlin | Role::RidgePurlin))
            .and_then(|m| m.fe.first())
            .map(|&i| f.fe.members[i].a);
        if let Some(n) = node {
            f.fe.nodes[n].fix[0] = true;
            f.notes.push(
                "Väznica je v pozdĺžnom smere držaná krokvami (strešnou rovinou); \
                 stĺpiky s pásikmi by inak boli pohyblivé."
                    .into(),
            );
        }
    } else {
        hold_each_part(f, true);
    }
    if f.fe.solve(probe).is_none() {
        f.notes
            .push("Rám je pohyblivý (mechanizmus): skontroluj kĺby a podpery.".into());
    }
}

/// Each part of a frame that hangs together (rafters that do not meet
/// at the ridge are two) is held across somewhere: where none of its
/// supports holds it, its lowest one does, and the frame says so.
fn hold_each_part(f: &mut Frame, force: bool) {
    let n = f.fe.nodes.len();
    let mut root: Vec<usize> = (0..n).collect();
    fn find(r: &mut [usize], mut i: usize) -> usize {
        while r[i] != i {
            r[i] = r[r[i]];
            i = r[i];
        }
        i
    }
    for m in &f.fe.members {
        let (a, b) = (find(&mut root, m.a), find(&mut root, m.b));
        root[a] = b;
    }
    let part: Vec<usize> = (0..n).map(|i| find(&mut root, i)).collect();
    let mut parts: Vec<usize> = part.clone();
    parts.sort_unstable();
    parts.dedup();
    for p in parts {
        if !force && (0..n).any(|i| part[i] == p && f.fe.nodes[i].fix[0]) {
            continue;
        }
        // forced: the lowest member it rests on that does not hold it yet
        // (a post's foot holds nothing across for the rafter on it)
        let Some(k) = (0..f.supports.len())
            .filter(|&k| part[f.supports[k].node] == p)
            .filter(|&k| {
                !force || (f.supports[k].by.is_some() && !f.fe.nodes[f.supports[k].node].fix[0])
            })
            .min_by(|&a, &b| {
                f.fe.nodes[f.supports[a].node]
                    .z
                    .total_cmp(&f.fe.nodes[f.supports[b].node].z)
            })
        else {
            continue;
        };
        let node = f.supports[k].node;
        if f.fe.nodes[node].fix[0] {
            continue;
        }
        f.fe.nodes[node].fix[0] = true;
        f.supports[k].holds_x = true;
        f.notes.push(format!(
            "Časť väzby bez vodorovne pevnej podpery: {} uvažovaná ako pevná.",
            f.supports[k].what
        ));
    }
}

/// The load cases of a cross frame.
fn cross_cases(f: &Frame, cx: &Ctx) -> Vec<Case> {
    let mut cases = vec![Case::default(); NC];
    let lowest = f
        .members
        .iter()
        .filter(|m| matches!(m.role, Role::Collar | Role::TieBeam))
        .map(|m| (m.a.y + m.b.y) / 2.0)
        .fold(f64::INFINITY, f64::min);
    // the ridge: the rafters' highest point, splitting left and right
    let ridge_x = f
        .members
        .iter()
        .filter(|m| m.role == Role::Rafter)
        .map(|m| if m.a.y > m.b.y { m.a.x } else { m.b.x })
        .sum::<f64>()
        / f.members
            .iter()
            .filter(|m| m.role == Role::Rafter)
            .count()
            .max(1) as f64;
    for (i, m) in f.fe.members.iter().enumerate() {
        let fm = &f.members[f.owner[i]];
        let (p, q) = (f.fe.nodes[m.a], f.fe.nodes[m.b]);
        let l = ((q.x - p.x).powi(2) + (q.z - p.z).powi(2)).sqrt().max(1e-9);
        let cos = ((q.x - p.x) / l).abs();
        if let Some(w) = cx.unit_weight {
            cases[0].lines.push(LineLoad {
                member: i,
                qx: 0.0,
                qz: -w * fm.sect.area,
            });
        }
        if matches!(fm.role, Role::Rafter | Role::Sprocket) {
            cases[1].lines.push(LineLoad {
                member: i,
                qx: 0.0,
                qz: -cx.g_roof * f.width,
            });
            // the imposed load H per m² of the roof's plan, as the snow
            // (STN EN 1991-1-1, 6.3.4.2(1): "related to the projected
            // area of the roof"; values SK NA tab. 6.10)
            if let Some(h) = cx.imposed.filter(|h| *h > 0.0) {
                cases[H].lines.push(LineLoad {
                    member: i,
                    qx: 0.0,
                    qz: -h * f.width * cos,
                });
            }
            if let Some(sn) = cx.snow {
                let q = -sn * f.width * cos;
                cases[2].lines.push(LineLoad {
                    member: i,
                    qx: 0.0,
                    qz: q,
                });
                if let Some(k) = cx.drift {
                    let mid = (p.x + f.fe.nodes[m.b].x) / 2.0;
                    let (kl, kr) = if mid < ridge_x { (k, 1.0) } else { (1.0, k) };
                    cases[3].lines.push(LineLoad {
                        member: i,
                        qx: 0.0,
                        qz: q * kl,
                    });
                    cases[4].lines.push(LineLoad {
                        member: i,
                        qx: 0.0,
                        qz: q * kr,
                    });
                }
            }
        }
        // the wind: its pressure square to the slope, qp·cpe per m² of
        // the slope (STN EN 1991-1-4, 5.2), over the member the mean of
        // its zones along it, + toward the roof
        if let (Some(rw), true) = (cx.wind, matches!(fm.role, Role::Rafter | Role::Sprocket)) {
            let at = |x: f64| f.origin + f.dir * x;
            const STEPS: usize = 12;
            let mut sum = [0.0; wind::CASES];
            for k in 0..STEPS {
                let t = (k as f64 + 0.5) / STEPS as f64;
                let w = rw.at(at(p.x + (q.x - p.x) * t));
                for (s, v) in sum.iter_mut().zip(w) {
                    *s += v / STEPS as f64;
                }
            }
            // the roof's outward normal in the frame's plane
            let (tx, tz) = ((q.x - p.x) / l, (q.z - p.z) / l);
            let (nx, nz) = if tx >= 0.0 { (-tz, tx) } else { (tz, -tx) };
            for (c, w) in sum.iter().enumerate() {
                if w.abs() < 1e-9 {
                    continue;
                }
                cases[W0 + c].lines.push(LineLoad {
                    member: i,
                    qx: -w * f.width * nx,
                    qz: -w * f.width * nz,
                });
            }
        }
        if cx.s.ceiling > 0.0
            && matches!(fm.role, Role::Collar | Role::TieBeam)
            && ((fm.a.y + fm.b.y) / 2.0 - lowest).abs() < 0.05
        {
            cases[1].lines.push(LineLoad {
                member: i,
                qx: 0.0,
                qz: -cx.s.ceiling * f.width * cos,
            });
        }
    }
    cases
}

/// How the accidental situation of exceptional snow is taken, for the
/// notes; `timber` with its γM and duration class.
pub(crate) fn accidental_note(tables: &[ParamTable], a: &Accidental, timber: bool) -> String {
    let mut t = format!(
        "Mimoriadna návrhová situácia – výnimočné zaťaženie snehom (STN EN 1991-1-3, 4.3 + NA1): sAd = Cesl·sk, región {} → Cesl = {}, sneh na streche s = μ·Ce·Ct·sAd, rovnomerný aj naviaty; kombinácia {}·G + Cesl·S + ψ·(vietor {})",
        a.region,
        f2(a.cesl),
        f2(a.gamma_g),
        f2(a.w[0])
    );
    if timber {
        let gm = value(tables, T_TIMBER_GAMMA, "accidental", "value");
        t += &format!(
            "; γM = {}, trieda trvania zaťaženia mimoriadna",
            gm.map_or("—".into(), f2)
        );
    }
    t + ". Miestne účinky (kap. 6 normy) sa s mimoriadnym snehom neposudzujú (NA.2.7)."
}

/// kmod of a load's duration class, by the tables.
fn kmod(tables: &[ParamTable], service: u8, load: &str) -> (Option<f64>, String) {
    let t = tables.iter().find(|t| t.id == T_TIMBER_DURATION);
    let class = t
        .map(|t| t.cell(load, "class").trim().to_string())
        .unwrap_or_default();
    if class.is_empty() {
        return (None, String::new());
    }
    let row = format!("solid_{service}");
    (value(tables, T_TIMBER_KMOD, &row, &class), class)
}

/// A leading variable load: its case, its ψ0, the accompanying cases
/// with their ψ0.
type Lead = (usize, Option<f64>, Vec<(usize, f64)>);

const ORDER: [&str; 5] = ["instantaneous", "short", "medium", "long", "permanent"];

fn combos(
    cases: &[Option<Solution>],
    tables: &[ParamTable],
    service: u8,
    drift: bool,
    snow_key: &str,
    acc: Option<&Accidental>,
) -> (Vec<Combo>, Vec<String>) {
    let mut waits = vec![];
    let c = |k: &str| value(tables, T_COMBINATION, k, "value");
    let expr = tables
        .iter()
        .find(|t| t.id == T_COMBINATION)
        .map(|t| t.cell("expression", "value").trim().to_string())
        .unwrap_or_default();
    let (gs, gi, gq) = (c("gamma_G_sup"), c("gamma_G_inf"), c("gamma_Q"));
    let (km_g, cl_g) = kmod(tables, service, "G");
    let (km_s, cl_s) = kmod(tables, service, "S");
    let (km_w, cl_w) = kmod(tables, service, "W");
    let (km_q, cl_q) = kmod(tables, service, "Q");
    let mut out = vec![];
    let sol = |f: &[f64; NC]| -> Option<Solution> {
        let mut s = Solution::default();
        for (i, k) in f.iter().enumerate() {
            if *k == 0.0 {
                continue;
            }
            s.add_scaled(cases[i].as_ref()?, *k);
        }
        Some(s)
    };
    let name = |f: &[f64; NC]| -> String {
        let mut parts = vec![];
        for (i, k) in f.iter().enumerate() {
            if *k != 0.0 {
                parts.push(format!("{:.2}·{}", k, case_mark(i)).replace('.', ","));
            }
        }
        parts.join(" + ")
    };
    // the shortest class of the loads in it (instantaneous first)
    let rank = |c: &str| ORDER.iter().position(|x| *x == c).unwrap_or(9);
    let class_of = |f: &[f64; NC]| -> (Option<f64>, String) {
        let mut best = (km_g, cl_g.clone());
        let mut take = |k: (Option<f64>, String)| {
            if rank(&k.1) < rank(&best.1) {
                best = k;
            }
        };
        if f[2..H].iter().any(|v| *v != 0.0) {
            take((km_s, cl_s.clone()));
        }
        if f[H] != 0.0 {
            take((km_q, cl_q.clone()));
        }
        if f[W0..].iter().any(|v| *v != 0.0) {
            take((km_w, cl_w.clone()));
        }
        best
    };
    let snows: Vec<usize> = if drift { vec![2, 3, 4] } else { vec![2] };
    let snows: Vec<usize> = snows.into_iter().filter(|&i| cases[i].is_some()).collect();
    let winds: Vec<usize> = (W0..NC).filter(|&i| cases[i].is_some()).collect();
    let psi0 = |k: &str| value(tables, T_PSI, k, "psi0");
    let (p0s, p0w) = (psi0(snow_key), psi0("wind"));
    if !snows.is_empty() && !winds.is_empty() && (p0s.is_none() || p0w.is_none()) {
        waits.push(format!("ψ0 snehu a vetra ({})", source(tables, T_PSI)));
    }
    match (gs, gq) {
        (Some(gs), Some(gq)) => {
            let mut push = |f: [f64; NC]| {
                if out.iter().any(|o: &Combo| o.factors == f) {
                    return;
                }
                if let Some(s) = sol(&f) {
                    let km = class_of(&f);
                    out.push(Combo {
                        name: name(&f),
                        factors: f,
                        uls: true,
                        accidental: false,
                        kmod: km.0,
                        kmod_class: km.1,
                        sol: s,
                    });
                }
            };
            let g = |k: f64| factors([k, k, 0.0, 0.0, 0.0]);
            push(g(gs));
            // each variable load leading, each other kind with it by ψ0:
            // (lead, ψ0 of the lead, the others with their ψ0)
            let mut leads: Vec<Lead> = vec![];
            for &k in &snows {
                leads.push((k, p0s, vec![]));
                if let Some(p) = p0w {
                    for &w in &winds {
                        leads.push((k, p0s, vec![(w, p)]));
                    }
                }
            }
            for &w in &winds {
                leads.push((w, p0w, vec![]));
                if let Some(p) = p0s {
                    for &k in &snows {
                        leads.push((w, p0w, vec![(k, p)]));
                    }
                }
            }
            // H leads alone: never with the snow or the wind (STN EN
            // 1991-1-1, 3.3.2(1)), nothing with it by ψ0
            let has_h = cases[H].is_some();
            if has_h {
                leads.push((H, psi0("H"), vec![]));
            }
            for (lead, p0, acc) in &leads {
                if expr == "6.10ab" {
                    // 6.10a with every ψ0 and 6.10b with ξ: both checked
                    if let (Some(p0), Some(xi)) = (p0, c("xi")) {
                        let mut a = g(gs);
                        a[*lead] = gq * p0;
                        let mut b = g(xi * gs);
                        b[*lead] = gq;
                        for (i, p) in acc {
                            a[*i] = gq * p;
                            b[*i] = gq * p;
                        }
                        push(a);
                        push(b);
                    } else {
                        // never less combinations without a word
                        let w = format!(
                            "ξ a ψ0 pre rovnice 6.10a a 6.10b ({}, {})",
                            source(tables, T_COMBINATION),
                            source(tables, T_PSI)
                        );
                        if !waits.contains(&w) {
                            waits.push(w);
                        }
                    }
                } else {
                    let mut f = g(gs);
                    f[*lead] = gq;
                    for (i, p) in acc {
                        f[*i] = gq * p;
                    }
                    push(f);
                }
                // the permanent load favourable (lifting wind, one side)
                if let (Some(gi), true) = (gi, acc.is_empty() && *lead != H) {
                    let mut f = g(gi);
                    f[*lead] = gq;
                    push(f);
                }
            }
        }
        _ => waits.push(format!(
            "súčinitele zaťaženia γG, γQ ({})",
            source(tables, T_COMBINATION)
        )),
    }
    // exceptional snow (STN EN 1991-1-3, 4.3; STN EN 1990, 6.4.3.3): each
    // arrangement of the snow times Cesl, with the wind by its ψ
    if let Some(a) = acc.filter(|_| !snows.is_empty()) {
        let (km, class) = kmod(tables, service, "accidental");
        if km.is_none() {
            waits.push(format!(
                "trieda trvania mimoriadneho zaťaženia a jej kmod ({})",
                source(tables, T_TIMBER_DURATION)
            ));
        }
        let psi_w = a.w[0];
        for &k in &snows {
            let mut with = vec![None];
            if psi_w > 0.0 {
                with.extend(winds.iter().map(|w| Some(*w)));
            }
            for w in with {
                let mut f = factors([a.gamma_g, a.gamma_g, 0.0, 0.0, 0.0]);
                f[k] = a.cesl;
                if let Some(w) = w {
                    f[w] = psi_w;
                }
                if let Some(s) = sol(&f) {
                    out.push(Combo {
                        name: format!("{} (mimoriadna)", name(&f)),
                        factors: f,
                        uls: true,
                        accidental: true,
                        kmod: km,
                        kmod_class: class.clone(),
                        sol: s,
                    });
                }
            }
        }
    }
    if expr.is_empty() && gs.is_some() {
        waits.push("výraz kombinácie 6.10 / 6.10ab (STN EN 1990 + NA)".into());
    }
    if cases[H].is_some() && km_q.is_none() {
        waits.push(format!(
            "trieda trvania úžitkového zaťaženia Q a jej kmod ({})",
            source(tables, T_TIMBER_DURATION)
        ));
    }
    if !winds.is_empty() && km_w.is_none() {
        waits.push(format!(
            "trieda trvania zaťaženia vetra W a jej kmod ({})",
            source(tables, T_TIMBER_DURATION)
        ));
    }
    // serviceability: characteristic
    for (f, h) in [
        ([1.0, 1.0, 0.0, 0.0, 0.0], 0.0),
        ([1.0, 1.0, 1.0, 0.0, 0.0], 0.0),
        ([0.0, 0.0, 1.0, 0.0, 0.0], 0.0),
        ([1.0, 1.0, 0.0, 0.0, 0.0], 1.0),
        ([0.0, 0.0, 0.0, 0.0, 0.0], 1.0),
    ] {
        let mut f = factors(f);
        f[H] = h;
        if (cases[2].is_none() && f[2] != 0.0) || (cases[H].is_none() && h != 0.0) {
            continue;
        }
        if let Some(s) = sol(&f) {
            out.push(Combo {
                name: name(&f),
                factors: f,
                uls: false,
                accidental: false,
                kmod: None,
                kmod_class: String::new(),
                sol: s,
            });
        }
    }
    (out, waits)
}

/// The point load Qk of a roof of category H checked on its own (STN EN
/// 1991-1-1, 6.3.4.2(3)P): γG·G + γQ·Qk at each place given (a case
/// with the force and where it stands), never with qk, the snow or the
/// wind (3.3.2(1)); by 6.10ab the 6.10b form (ξ·γG), its 6.10a has ψ0 of
/// H = 0 and is the permanent load's own.
fn point_combos(
    fe: &frame2d::Frame,
    cases: &[Option<Solution>],
    places: &[(Case, String)],
    tables: &[ParamTable],
    service: u8,
) -> Vec<Combo> {
    let c = |k: &str| value(tables, T_COMBINATION, k, "value");
    let expr = tables
        .iter()
        .find(|t| t.id == T_COMBINATION)
        .map(|t| t.cell("expression", "value").trim().to_string())
        .unwrap_or_default();
    let (Some(gs), Some(gq)) = (c("gamma_G_sup"), c("gamma_Q")) else {
        return vec![];
    };
    let kg = if expr == "6.10ab" {
        match c("xi") {
            Some(xi) => xi * gs,
            None => return vec![],
        }
    } else {
        gs
    };
    let (km, class) = kmod(tables, service, "Q");
    let mut g = Solution::default();
    for i in 0..2 {
        if let Some(sol) = &cases[i] {
            g.add_scaled(sol, kg);
        }
    }
    let mut f = [0.0; NC];
    f[0] = kg;
    f[1] = kg;
    // only the places worst for some member (its |M| largest): the
    // others govern nothing
    let solved: Vec<(Solution, &String)> = places
        .iter()
        .filter_map(|(case, at)| Some((fe.solve(case)?, at)))
        .collect();
    let peak = |q: &Solution, i: usize| -> f64 {
        q.stations[i]
            .iter()
            .map(|st| st.m.abs())
            .fold(0.0, f64::max)
    };
    let mut keep = vec![false; solved.len()];
    for i in 0..fe.members.len() {
        {
            let best = (0..solved.len())
                .map(|k| (k, peak(&solved[k].0, i)))
                .filter(|x| x.1 > 1e-9)
                .max_by(|a, b| a.1.total_cmp(&b.1));
            if let Some((k, _)) = best {
                keep[k] = true;
            }
        }
    }
    let mut out = vec![];
    for (q, at) in solved.into_iter().zip(keep).filter(|x| x.1).map(|x| x.0) {
        let mut sol = g.clone();
        sol.add_scaled(&q, gq);
        out.push(Combo {
            name: format!("{:.2}·G1 + {:.2}·G2 + {:.2}·Qk ({at})", kg, kg, gq).replace('.', ","),
            factors: f,
            uls: true,
            accidental: false,
            kmod: km,
            kmod_class: class.clone(),
            sol,
        });
    }
    out
}

/// Where Qk stands on a cross frame: the middle of each span of the
/// members carrying the roof, and the free end of an overhang.
fn point_places(f: &Frame, qk: f64) -> Vec<(Case, String)> {
    let mut out = vec![];
    let (lo, hi) =
        f.fe.nodes
            .iter()
            .fold((f64::INFINITY, f64::NEG_INFINITY), |a, n| {
                (a.0.min(n.x), a.1.max(n.x))
            });
    let centre = (lo + hi) / 2.0;
    let attached = |n: usize| {
        let by = f.fe.members.iter().filter(|m| m.a == n || m.b == n).count();
        let held = f.fe.nodes[n].fix.iter().any(|x| *x) || f.supports.iter().any(|s| s.node == n);
        by > 1 || held
    };
    for (i, m) in f.fe.members.iter().enumerate() {
        let fm = &f.members[f.owner[i]];
        if !matches!(fm.role, Role::Rafter | Role::Sprocket) {
            continue;
        }
        let (fa, fb) = (attached(m.a), attached(m.b));
        let ks: Vec<usize> = match (fa, fb) {
            (true, true) => vec![DIVISIONS / 2],
            (false, true) => vec![0],
            (true, false) => vec![DIVISIONS],
            (false, false) => continue,
        };
        // where along the member as drawn
        let start: f64 = fm
            .fe
            .iter()
            .take_while(|&&j| j != i)
            .map(|&j| seg_length(f, j))
            .sum();
        let len = seg_length(f, i);
        // a rafter pair has one mark: which side
        let mid_x = (f.fe.nodes[m.a].x + f.fe.nodes[m.b].x) / 2.0;
        let twin = f
            .members
            .iter()
            .filter(|o| o.mark == fm.mark && o.role == fm.role)
            .count()
            > 1;
        let side = match (twin, mid_x < centre) {
            (false, _) => "",
            (true, true) => " vľavo",
            (true, false) => " vpravo",
        };
        for k in ks {
            let x = start + len * k as f64 / DIVISIONS as f64;
            out.push((
                Case {
                    points: vec![PointLoad {
                        member: i,
                        k,
                        fx: 0.0,
                        fz: -qk,
                    }],
                    ..Default::default()
                },
                format!("{}{side} {} m", fm.mark, f2(x)),
            ));
        }
    }
    out
}

fn seg_length(f: &Frame, i: usize) -> f64 {
    let m = f.fe.members[i];
    let (p, q) = (f.fe.nodes[m.a], f.fe.nodes[m.b]);
    ((q.x - p.x).powi(2) + (q.z - p.z).powi(2)).sqrt()
}

// ---------------------------------------------------------------- checks

struct Strength {
    fm: f64,
    ft: f64,
    fc: f64,
    fv: f64,
    e05: Option<f64>,
}

fn strength(tables: &[ParamTable], grade: &str) -> Option<Strength> {
    let v = |c: &str| value(tables, T_TIMBER, grade, c);
    Some(Strength {
        fm: v("fm_k")?,
        ft: v("ft0_k")?,
        fc: v("fc0_k")?,
        fv: v("fv_k")?,
        e05: v("E0_05"),
    })
}

/// kc for a slenderness (6.25–6.29), with the table's βc and λrel,0.
fn kc(tables: &[ParamTable], lam: f64, fc0k: f64, e05: f64) -> Option<(f64, f64)> {
    let beta = coef(tables, "beta_c")?;
    let l0 = coef(tables, "lambda_rel0")?;
    let rel = lam / std::f64::consts::PI * (fc0k / e05).sqrt();
    if rel <= l0 {
        return Some((1.0, rel));
    }
    let k = 0.5 * (1.0 + beta * (rel - l0) + rel * rel);
    Some(((1.0 / (k + (k * k - rel * rel).sqrt())).min(1.0), rel))
}

/// kcrit for lateral torsional buckling (6.32–6.34).
fn kcrit(
    tables: &[ParamTable],
    b: f64,
    h: f64,
    lef: f64,
    fmk: f64,
    e05: f64,
) -> Option<(f64, f64)> {
    let c = coef(tables, "sigma_crit")?;
    let (l1, l2) = (coef(tables, "lambda_m1")?, coef(tables, "lambda_m2")?);
    let (ka, kb) = (coef(tables, "kcrit_a")?, coef(tables, "kcrit_b")?);
    let crit = c * b * b * e05 / (h * lef);
    let rel = (fmk / crit).sqrt();
    let k = if rel <= l1 {
        1.0
    } else if rel <= l2 {
        ka - kb * rel
    } else {
        1.0 / (rel * rel)
    };
    Some((k.min(1.0), rel))
}

fn kh(tables: &[ParamTable], h: f64) -> f64 {
    match (
        coef(tables, "kh_ref"),
        coef(tables, "kh_exp"),
        coef(tables, "kh_max"),
    ) {
        (Some(r), Some(e), Some(mx)) if h * 1000.0 < r => {
            ((r / (h * 1000.0)).powf(e)).min(mx).max(1.0)
        }
        _ => 1.0,
    }
}

fn f2(v: f64) -> String {
    format!("{v:.2}").replace('.', ",")
}

/// Check one frame member over its finite members and the ULS combos.
fn check_member(f: &Frame, k: usize, tables: &[ParamTable], s: &Settings, _service: u8) -> Check {
    let m = &f.members[k];
    let mut c = Check {
        ids: m.ids.clone(),
        mark: m.mark.clone(),
        role: role_name(m.role).into(),
        sect: m.sect.name.clone(),
        grade: m.grade.clone(),
        frame: f.name.clone(),
        ..Default::default()
    };
    let gm = value(tables, T_TIMBER_GAMMA, "solid", "value");
    c.gamma_m = gm;
    let st = strength(tables, &m.grade);
    if st.is_none() {
        c.waits.push(format!(
            "pevnosti triedy {} ({})",
            m.grade,
            source(tables, T_TIMBER)
        ));
    }
    if gm.is_none() {
        c.waits
            .push(format!("γM ({})", source(tables, T_TIMBER_GAMMA)));
    }
    let gm_acc = value(tables, T_TIMBER_GAMMA, "accidental", "value");
    if gm_acc.is_none() && f.combos.iter().any(|x| x.accidental) {
        c.waits.push(format!(
            "γM mimoriadnej kombinácie ({})",
            source(tables, T_TIMBER_GAMMA)
        ));
    }
    let km = coef(tables, "km");
    let kcr = coef(tables, "kcr");
    // lengths: each finite member's, the member's whole
    let seg_len: Vec<f64> =
        m.fe.iter()
            .map(|&i| {
                let mm = f.fe.members[i];
                let (p, q) = (f.fe.nodes[mm.a], f.fe.nodes[mm.b]);
                ((q.x - p.x).powi(2) + (q.z - p.z).powi(2)).sqrt()
            })
            .collect();
    let total: f64 = seg_len.iter().sum();
    c.length = total;
    // in-plane buckling length: a rafter from its lowest support up
    let lef_y_whole = if m.role == Role::Rafter && s.rafter_whole {
        let sup: Vec<DVec2> = f
            .supports
            .iter()
            .filter(|sp| {
                m.fe.iter()
                    .any(|&i| f.fe.members[i].a == sp.node || f.fe.members[i].b == sp.node)
            })
            .map(|sp| DVec2::new(f.fe.nodes[sp.node].x, f.fe.nodes[sp.node].z))
            .collect();
        // its whole length, eaves to ridge, as the sample takes it
        // (kc,y = 0,31 of its rafter 100/180 is the whole 5,18 m)
        let _ = sup;
        m.a.distance(m.b)
            .max(seg_len.iter().cloned().fold(0.0, f64::max))
    } else if matches!(m.role, Role::Rafter | Role::Purlin | Role::RidgePurlin) {
        0.0
    } else {
        total
    };
    let (Some(st), Some(gm)) = (st, gm) else {
        return c;
    };
    let khv = kh(tables, m.sect.h);
    let mut best: Option<(f64, Check)> = None;
    for combo in f.combos.iter().filter(|x| x.uls) {
        let Some(kmod) = combo.kmod else {
            if !c.waits.iter().any(|w| w.starts_with("kmod")) {
                c.waits.push(format!(
                    "kmod pre {} ({}, {})",
                    combo.name,
                    source(tables, T_TIMBER_KMOD),
                    source(tables, T_TIMBER_DURATION)
                ));
            }
            continue;
        };
        let gm = match (combo.accidental, gm_acc) {
            (false, _) => gm,
            (true, Some(g)) => g,
            (true, None) => continue,
        };
        let fmd = kmod * khv * st.fm / gm;
        let ftd = kmod * khv * st.ft / gm;
        let fcd = kmod * st.fc / gm;
        let fvd = kmod * st.fv / gm;
        let mut at0 = 0.0;
        for (j, &i) in m.fe.iter().enumerate() {
            let lseg = seg_len[j];
            let lef_y = if lef_y_whole > 0.0 { lef_y_whole } else { lseg };
            let lef_z = lseg;
            // lateral torsional buckling over the piece between nodes
            // (lef = its length, as FIN EC takes the length of the part)
            let kcrit_v = st
                .e05
                .and_then(|e05| kcrit(tables, m.sect.b, m.sect.h, lef_z, st.fm, e05));
            let ky = st
                .e05
                .and_then(|e05| kc(tables, lef_y / m.sect.i_y(), st.fc, e05));
            let kz = st
                .e05
                .and_then(|e05| kc(tables, lef_z / m.sect.i_z(), st.fc, e05));
            for stn in &combo.sol.stations[i] {
                // kN, kNm → MPa: N/mm² = kN/m² / 1000
                let sig_n = stn.n / m.sect.area / 1000.0;
                let sig_m = stn.m.abs() / m.sect.wy / 1000.0;
                // a rectangle's (pieces') largest shear stress: 3/2 V/A,
                // kcr where the table gives it (FIN EC takes none)
                let tau = 1.5 * stn.v.abs() / (kcr.unwrap_or(1.0) * m.sect.area) / 1000.0;
                let kcr_m = kcrit_v.map(|k| k.0).unwrap_or(1.0);
                let r_m = sig_m / (kcr_m * fmd);
                let mut lines: Vec<(String, Option<f64>, String, String)> = vec![];
                lines.push((
                    if kcrit_v.is_some() {
                        format!("Ohyb (kcrit = {})", f2(kcr_m))
                    } else {
                        "Ohyb".into()
                    },
                    Some(r_m),
                    "6.1.6, 6.3.3".into(),
                    if kcrit_v.is_none() {
                        "klopenie: E0,05 doplní sa (STN EN 338)".into()
                    } else {
                        String::new()
                    },
                ));
                lines.push((
                    "Šmyk".into(),
                    Some(tau / fvd),
                    "6.1.7".into(),
                    if kcr.is_none() {
                        "bez kcr (ako FIN EC)".into()
                    } else {
                        String::new()
                    },
                ));
                if sig_n >= 0.0 {
                    lines.push((
                        "Ťah".into(),
                        Some(sig_n / ftd),
                        "6.1.2".into(),
                        String::new(),
                    ));
                    lines.push((
                        "Ťah + ohyb".into(),
                        Some(sig_n / ftd + r_m),
                        "6.2.3".into(),
                        String::new(),
                    ));
                } else {
                    let sc = -sig_n;
                    lines.push(("Tlak".into(), Some(sc / fcd), "6.1.4".into(), String::new()));
                    lines.push((
                        "Tlak + ohyb".into(),
                        Some((sc / fcd).powi(2) + r_m),
                        "6.2.4".into(),
                        String::new(),
                    ));
                    match (ky, kz, km) {
                        (Some((ky, _)), Some((kz, _)), Some(km)) => {
                            lines.push((
                                format!("Vzper + ohyb v rovine (kc,y = {})", f2(ky)),
                                Some(sc / (ky * fcd) + r_m),
                                "6.3.2".into(),
                                format!("lcr,y = {} m", f2(lef_y)),
                            ));
                            lines.push((
                                format!("Vzper + ohyb z roviny (kc,z = {})", f2(kz)),
                                Some(sc / (kz * fcd) + km * sig_m / fmd),
                                "6.3.2".into(),
                                format!("lcr,z = {} m", f2(lef_z)),
                            ));
                        }
                        _ => lines.push((
                            "Vzper".into(),
                            None,
                            "6.3.2".into(),
                            if st.e05.is_none() {
                                "E0,05 doplní sa (STN EN 338)".into()
                            } else {
                                "βc, km doplní sa".into()
                            },
                        )),
                    }
                }
                let worst = lines.iter().filter_map(|l| l.1).fold(0.0, f64::max);
                if best.as_ref().is_none_or(|b| worst > b.0) {
                    let mut g = c.clone();
                    g.combo = combo.name.clone();
                    g.at = at0 + stn.s;
                    g.kmod = Some(kmod);
                    g.gamma_m = Some(gm);
                    g.n = stn.n;
                    g.v = stn.v;
                    g.m = stn.m;
                    g.sigma_n = sig_n;
                    g.tau = tau;
                    g.sigma_m = sig_m;
                    g.f_n = Some(if sig_n >= 0.0 { ftd } else { fcd });
                    g.f_v = Some(fvd);
                    g.f_m = Some(fmd);
                    g.lines = lines;
                    g.util = Some(worst);
                    best = Some((worst, g));
                }
            }
            at0 += lseg;
        }
    }
    let waits = c.waits.clone();
    let mut out = best.map(|b| b.1).unwrap_or(c);
    for w in waits {
        if !out.waits.contains(&w) {
            out.waits.push(w);
        }
    }
    if khv > 1.0 {
        out.lines.push(("kh".into(), None, "(3.1)".into(), f2(khv)));
    }
    out
}

/// Deflections of a member (SLS) when E and the limits are known.
fn deflection(
    f: &Frame,
    k: usize,
    tables: &[ParamTable],
    service: u8,
    altitude: f64,
) -> Vec<(String, Option<f64>, String, String)> {
    let m = &f.members[k];
    let mut out = vec![];
    if !matches!(
        m.role,
        Role::Rafter | Role::Purlin | Role::RidgePurlin | Role::Collar | Role::TieBeam
    ) {
        return out;
    }
    let e = e_mean(tables, &m.grade);
    let kdef = value(tables, T_TIMBER_KDEF, &format!("solid_{service}"), "value");
    let psi2 = statics::snow_psi(tables, altitude, "psi2");
    // SK NA tab. 7.2: "prvky krovov – väznice, krokvy" (roof_member);
    // a table without that row falls back to the plain beam
    let lim = |col: &str| {
        value(tables, T_TIMBER_DEFLECTION, "roof_member", col)
            .or_else(|| value(tables, T_TIMBER_DEFLECTION, "beam", col))
    };
    let (Some(_), Some(kdef), Some(psi2)) = (e, kdef, psi2) else {
        let missing: Vec<&str> = [
            (e.is_none(), "E0,mean"),
            (kdef.is_none(), "kdef"),
            (psi2.is_none(), "ψ2"),
        ]
        .iter()
        .filter(|x| x.0)
        .map(|x| x.1)
        .collect();
        out.push((
            "Priehyb".into(),
            None,
            "čl. 7.2".into(),
            format!("{} doplní sa z normy", missing.join(", ")),
        ));
        return out;
    };
    let (Some(li), Some(ln), Some(lf)) = (lim("w_inst"), lim("w_net_fin"), lim("w_fin")) else {
        out.push((
            "Priehyb".into(),
            None,
            "tab. 7.2".into(),
            "medzné priehyby doplní sa z normy".into(),
        ));
        return out;
    };
    let find = |f0: [f64; 5], h: f64| {
        let mut want = factors(f0);
        want[H] = h;
        f.combos.iter().find(|c| !c.uls && c.factors == want)
    };
    let (Some(g), sn, hn) = (
        find([1.0, 1.0, 0.0, 0.0, 0.0], 0.0),
        find([0.0, 0.0, 1.0, 0.0, 0.0], 0.0),
        find([0.0, 0.0, 0.0, 0.0, 0.0], 1.0),
    ) else {
        return out;
    };
    // the largest displacement square to the chord between the member's
    // supported or end nodes, over each span
    let span_w = |sol: &Solution| -> (f64, f64) {
        let mut worst = (0.0f64, 0.0f64);
        let mut pts: Vec<(DVec2, DVec2)> = vec![];
        for &i in &m.fe {
            for st in &sol.stations[i] {
                let mm = f.fe.members[i];
                let (p, q) = (f.fe.nodes[mm.a], f.fe.nodes[mm.b]);
                let t = st.s / ((q.x - p.x).hypot(q.z - p.z)).max(1e-9);
                let at = DVec2::new(p.x + (q.x - p.x) * t, p.z + (q.z - p.z) * t);
                pts.push((at, DVec2::new(st.ux, st.uz)));
            }
        }
        if pts.len() < 2 {
            return worst;
        }
        let (a, b) = (pts[0], pts[pts.len() - 1]);
        let d = (b.0 - a.0).normalize_or_zero();
        let nrm = d.perp();
        let l = a.0.distance(b.0);
        for p in &pts {
            let t = (p.0 - a.0).dot(d) / l.max(1e-9);
            let chord = a.1 + (b.1 - a.1) * t;
            let w = (p.1 - chord).dot(nrm).abs();
            if w > worst.0 {
                worst = (w, l);
            }
        }
        worst
    };
    let (wg, l) = span_w(&g.sol);
    let (ws, _) = sn.map(|s| span_w(&s.sol)).unwrap_or((0.0, l));
    // the imposed load H instead of the snow when larger (never both;
    // its ψ2 by STN EN 1990 tab. A1.1)
    let (wh, _) = hn.map(|s| span_w(&s.sol)).unwrap_or((0.0, l));
    let psi2_h = value(tables, T_PSI, "H", "psi2").unwrap_or(0.0);
    if l <= 0.0 {
        return out;
    }
    let w_inst = wg + ws.max(wh);
    let w_fin = wg * (1.0 + kdef) + (ws * (1.0 + psi2 * kdef)).max(wh * (1.0 + psi2_h * kdef));
    out.push((
        format!("Priehyb w_inst = {} mm", f2(w_inst * 1000.0)),
        Some(w_inst / (l / li)),
        "tab. 7.2".into(),
        format!("l / {} = {} mm", li, f2(l / li * 1000.0)),
    ));
    out.push((
        format!("Priehyb w_net,fin = {} mm", f2(w_fin * 1000.0)),
        Some(w_fin / (l / ln)),
        "tab. 7.2".into(),
        format!("l / {} = {} mm", ln, f2(l / ln * 1000.0)),
    ));
    out.push((
        format!("Priehyb w_fin = {} mm", f2(w_fin * 1000.0)),
        Some(w_fin / (l / lf)),
        "(2.2)–(2.5)".into(),
        format!("l / {} = {} mm", lf, f2(l / lf * 1000.0)),
    ));
    out
}

// ------------------------------------------------------------------ main

/// Frames alike: same members' kinds, sections, lengths and loads.
fn signature(f: &Frame) -> String {
    let mut s = format!("{:.2}|{}|", f.width, f.existing);
    for m in &f.members {
        s += &format!(
            "{:?}{}{:.2}{:.2};",
            m.role,
            m.sect.name,
            m.a.distance(m.b),
            m.a.y.min(m.b.y)
        );
    }
    s
}

/// Does the whole frame stand now: its members and the timber they rest on
/// (a hanger on a new trimmer takes the frame's reaction)?
fn stands(model: &Model, f: &Frame, by: &statics::Assessment) -> bool {
    let timber = |id: &ElementId| model.get(*id).and_then(framing::of).is_some();
    by.all_existing(
        f.members
            .iter()
            .flat_map(|m| m.ids.iter().copied())
            .chain(f.supports.iter().filter_map(|s| s.by).filter(timber)),
    )
}

/// The highest utilisation of a frame's members.
fn worst(f: &Frame, tables: &[ParamTable], s: &Settings, service: u8) -> f64 {
    (0..f.members.len())
        .filter(|&k| !f.members[k].fe.is_empty())
        .filter_map(|k| check_member(f, k, tables, s, service).util)
        .fold(-1.0, f64::max)
}

/// Check the timber roof of `model`.
pub fn check(
    model: &Model,
    ss: &statics::Settings,
    s: &Settings,
    tables: &[ParamTable],
) -> RoofCheck {
    let mut out = RoofCheck::default();
    let all = drawn(model);
    if all.is_empty() {
        out.notes
            .push("V modeli nie je drevený krov (Statika › Drevený krov).".into());
        return out;
    }
    // the sources of the values, as the tables name them
    for id in [
        T_TIMBER,
        T_TIMBER_KMOD,
        T_TIMBER_GAMMA,
        T_TIMBER_DURATION,
        T_TIMBER_COEF,
        T_COMBINATION,
        T_PSI,
        T_TIMBER_KDEF,
        T_TIMBER_DEFLECTION,
        statics::T_WIND_ZONES,
        statics::T_WIND_TERRAIN,
        statics::T_WIND_BASIC,
    ]
    .into_iter()
    .chain(wind::TABLES)
    {
        if let Some(t) = tables.iter().find(|t| t.id == id) {
            if !t.edition.trim().is_empty() {
                out.sources
                    .push(format!("{} ({}): {}", t.norm, t.id, t.edition.trim()));
            }
        }
    }
    let rho = coef(tables, "rho_selfweight");
    if rho.is_none() {
        out.waits.push(format!(
            "hustota dreva pre vlastnú tiaž ({})",
            source(tables, T_TIMBER_COEF)
        ));
    }
    let gg = value(tables, T_COMBINATION, "gamma_G_sup", "value");
    let gq = value(tables, T_COMBINATION, "gamma_Q", "value");
    // the snow's ψ by the site's altitude (STN EN 1990 + NA1, tab. A1.1)
    let altitude = statics::site_altitude(model, ss);
    let snow_key = statics::snow_psi_key(altitude);
    // the roofs' imposed load H has ψ 0: only the wind goes with the snow
    let acc = match statics::accidental(tables, ss, "H") {
        Ok(a) => a,
        Err(e) => {
            out.notes
                .push(format!("Mimoriadny sneh sa neposudzuje: {e}."));
            None
        }
    };
    if let Some(a) = &acc {
        out.notes.push(accidental_note(tables, a, true));
    }
    // the planes of the rafters
    let rafters: Vec<usize> = (0..all.len())
        .filter(|&i| all[i].role == Role::Rafter)
        .collect();
    let mut planes: Vec<(DVec2, f64, Vec<usize>)> = vec![];
    for &i in &rafters {
        let Some(d) = plan_dir(&all[i]) else { continue };
        let n = d.perp();
        let o = all[i].a.truncate().dot(n);
        match planes
            .iter_mut()
            .find(|p| p.0.perp_dot(d).abs() < 0.02 && (p.1 - o).abs() < 0.03)
        {
            Some(p) => p.2.push(i),
            None => planes.push((d, o, vec![i])),
        }
    }
    // in order across the roof, each direction on its own
    planes.sort_by(|a, b| {
        a.0.x
            .total_cmp(&b.0.x)
            .then(a.0.y.total_cmp(&b.0.y))
            .then(a.1.total_cmp(&b.1))
    });
    let mut used = vec![false; all.len()];
    let by = statics::Assessment::new(model, tables, ss);
    // the wind on each roof (STN EN 1991-1-4 + NA): qp(ze), the zones
    let mut winds: Vec<(ElementId, Result<RoofWind, String>)> = vec![];
    for e in model.iter() {
        if let ElementKind::Roof(r) = &e.kind {
            winds.push((e.id, statics::roof_wind(r, r.base(model), tables, ss)));
        }
    }
    let mut snow_note = String::new();
    let mut roof_el: Option<ElementId> = None;
    let mut frames: Vec<Frame> = vec![];
    for (pi, (d, o, rs)) in planes.iter().enumerate() {
        let n = d.perp();
        let to2 = |p: DVec3| DVec2::new(p.truncate().dot(*d), p.z);
        let width_r = rs.iter().map(|&i| all[i].sec.b).fold(0.0, f64::max);
        // its width of roof: half the gaps to the neighbours in the same
        // direction; the end ones as far again
        let same: Vec<f64> = planes
            .iter()
            .filter(|p| p.0.perp_dot(*d).abs() < 0.02)
            .map(|p| p.1)
            .collect();
        let prev = same
            .iter()
            .filter(|x| **x < *o - 0.05)
            .cloned()
            .fold(f64::NEG_INFINITY, f64::max);
        let next = same
            .iter()
            .filter(|x| **x > *o + 0.05)
            .cloned()
            .fold(f64::INFINITY, f64::min);
        let width = match (prev.is_finite(), next.is_finite()) {
            (true, true) => (next - prev) / 2.0,
            (true, false) => *o - prev,
            (false, true) => next - *o,
            _ => 1.0,
        };
        // the rafters' extent along the plane
        let xs: Vec<f64> = rs
            .iter()
            .flat_map(|&i| [to2(all[i].a).x, to2(all[i].b).x])
            .collect();
        let (x0, x1) = (
            xs.iter().cloned().fold(f64::INFINITY, f64::min),
            xs.iter().cloned().fold(f64::NEG_INFINITY, f64::max),
        );
        let mut f = Frame {
            name: format!("Väzba {}", pi + 1),
            cross: true,
            origin: n * *o,
            dir: *d,
            width,
            ..Default::default()
        };
        // members in the plane
        let mut members: Vec<FrameMember> = vec![];
        for (i, m) in all.iter().enumerate() {
            let in_plane = if rs.contains(&i) {
                true
            } else if matches!(
                m.role,
                Role::Collar
                    | Role::Post
                    | Role::Strut
                    | Role::KneeBrace
                    | Role::TieBeam
                    | Role::Sprocket
            ) {
                let reach = width_r / 2.0 + m.sec.b / 2.0 + 0.03;
                let off_a = m.a.truncate().dot(n) - o;
                let off_b = m.b.truncate().dot(n) - o;
                let along = match plan_dir(m) {
                    Some(md) => md.perp_dot(*d).abs() < 0.02,
                    None => true, // upright
                };
                let (xa, xb) = (to2(m.a).x, to2(m.b).x);
                along
                    && off_a.abs() <= reach
                    && off_b.abs() <= reach
                    && xa.max(xb) >= x0 - 0.05
                    && xa.min(xb) <= x1 + 0.05
            } else {
                false
            };
            if !in_plane {
                continue;
            }
            let (a, b) = (to2(m.a), to2(m.b));
            let off = (m.a.truncate().dot(n) - o + m.b.truncate().dot(n) - o) / 2.0;
            // a pair of boards: the same axis in the plane
            if let Some(p) = members.iter_mut().find(|p| {
                p.role == m.role
                    && p.role == Role::Collar
                    && ((p.a.distance(a) < 0.03 && p.b.distance(b) < 0.03)
                        || (p.a.distance(b) < 0.03 && p.b.distance(a) < 0.03))
            }) {
                p.ids.push(m.id);
                let offs: Vec<f64> = p
                    .ids
                    .iter()
                    .map(|id| {
                        let q = all.iter().find(|x| x.id == *id).unwrap();
                        (q.a.truncate().dot(n) - o + q.b.truncate().dot(n) - o) / 2.0
                    })
                    .collect();
                p.sect = Sect::of(&m.sec, &offs);
                used[i] = true;
                continue;
            }
            used[i] = true;
            members.push(FrameMember {
                ids: vec![m.id],
                role: m.role,
                mark: m.mark.clone(),
                sect: Sect::of(&m.sec, &[off]),
                grade: m.grade.clone(),
                a,
                b,
                ends: m.ends,
                fe: vec![],
            });
        }
        // the supports under the rafters: wall plates, purlins
        let mut hold: Vec<(DVec2, Option<ElementId>, String, [bool; 3])> = vec![];
        let mut plates = 0;
        // jack rafters (námetky) end on a hip or valley rafter: it carries
        // them there; rafters cut at a chimney or a roof window end on
        // its trimmer (výmena, George 2026-12-19: hung in joist hangers)
        let widest = rs.iter().map(|&i| all[i].sec.b).fold(0.0, f64::max);
        for sm in all.iter().filter(|m| {
            matches!(
                m.role,
                Role::WallPlate
                    | Role::Purlin
                    | Role::RidgePurlin
                    | Role::HipRafter
                    | Role::ValleyRafter
                    | Role::Trimmer
            )
        }) {
            let hip = matches!(
                sm.role,
                Role::HipRafter | Role::ValleyRafter | Role::Trimmer
            );
            let Some(sd) = plan_dir(sm) else { continue };
            if sd.perp_dot(*d).abs() < 0.5 {
                continue;
            }
            // where its axis crosses the plane
            let (pa, pb) = (sm.a.truncate(), sm.b.truncate());
            let (oa, ob) = (pa.dot(n) - o, pb.dot(n) - o);
            if oa.signum() == ob.signum() && oa.abs() > 0.05 && ob.abs() > 0.05 {
                continue;
            }
            // a trimmer hangs on the rafters at its ends: it carries only
            // the ones it spans between
            if sm.role == Role::Trimmer
                && (oa.signum() == ob.signum() || oa.abs().min(ob.abs()) < widest / 2.0 + 0.01)
            {
                continue;
            }
            let t = if (oa - ob).abs() < 1e-9 {
                0.0
            } else {
                oa / (oa - ob)
            };
            let p3 = sm.a + (sm.b - sm.a) * t.clamp(0.0, 1.0);
            let sp0 = to2(p3);
            for &ri in rs {
                let r = &all[ri];
                let (ra, rb) = (to2(r.a), to2(r.b));
                // a hip meets a jack rafter at its end, give or take its cut
                let tol = if hip { r.sec.h + sm.sec.b } else { 1e-6 };
                if sp0.x < ra.x.min(rb.x) - tol || sp0.x > ra.x.max(rb.x) + tol {
                    continue;
                }
                let sp = DVec2::new(sp0.x.clamp(ra.x.min(rb.x), ra.x.max(rb.x)), sp0.y);
                let tt = (sp.x - ra.x) / (rb.x - ra.x);
                let zr = ra.y + (rb.y - ra.y) * tt;
                let cos = ((rb.x - ra.x) / ra.distance(rb)).abs().max(0.1);
                let gap = zr - sp.y;
                if (gap <= 0.0 && !hip) || gap > r.sec.h / 2.0 / cos + sm.sec.h / 2.0 + 0.10 {
                    continue;
                }
                if sm.role == Role::RidgePurlin && !s.ridge_support {
                    f.notes.push(format!(
                        "{} {} nepodopiera krokvy (stužujúca, podľa nastavenia).",
                        sm.mark,
                        role_name(sm.role)
                    ));
                    continue;
                }
                let at = DVec2::new(sp.x, zr);
                if hold.iter().any(|h| h.0.distance(at) < 0.01) {
                    continue;
                }
                let holds_x = match sm.role {
                    Role::WallPlate => {
                        plates += 1;
                        !(s.slide && plates > 1)
                    }
                    _ => false,
                };
                hold.push((
                    at,
                    Some(sm.id),
                    format!("{} {}", sm.mark, role_name(sm.role)),
                    [holds_x, true, false],
                ));
            }
        }
        // a frame on purlins only: one of them holds it across
        if !hold.is_empty() && !hold.iter().any(|h| h.3[0]) {
            hold[0].3[0] = true;
        }
        // posts in the plane standing on nothing of the frame: a foot
        for m in members.iter().filter(|m| m.role == Role::Post) {
            let foot = if m.a.y < m.b.y { m.a } else { m.b };
            let on_member = members.iter().any(|o| {
                !std::ptr::eq(o, m)
                    && o.role != Role::Post
                    && meet(o.a, o.b, m.a, m.b, 0.05, o.sect.h / 2.0 + 0.06)
                        .is_some_and(|p| p.distance(foot) < o.sect.h / 2.0 + 0.06)
            });
            if !on_member {
                hold.push((
                    foot,
                    None,
                    format!("{} {} – päta", m.mark, role_name(m.role)),
                    [true, true, false],
                ));
            }
        }
        f.members = members;
        // the roof over it and its loads
        let mid = (n * *o) + *d * ((x0 + x1) / 2.0);
        let roof = roof_at(model, mid);
        if roof_el.is_none() {
            roof_el = roof.map(|r| r.0);
        }
        let pitch = rs
            .iter()
            .map(|&i| {
                let (a, b) = (to2(all[i].a), to2(all[i].b));
                ((b.y - a.y) / (b.x - a.x)).atan().to_degrees().abs()
            })
            .fold(0.0, f64::max);
        f.pitch = pitch;
        let (snow, note) = snow_on_roof(model, ss, s, tables, pitch);
        if snow_note.is_empty() {
            snow_note = note.clone();
            out.roof = roof_table(model, roof.map(|r| r.0), ss, s, tables, (snow, note), gg);
            out.roof.h = statics::roof_h(tables, pitch);
            if let Some(h) = out.roof.h {
                out.roof.s_note += &format!(
                    "; úžitkové zaťaženie strechy kategórie H qk = {} kN/m² pôdorysu strechy (STN EN 1991-1-1, 6.3.4.2(1) a NA, tab. 6.10) – samostatný prípad, nikdy so snehom ani vetrom (3.3.2(1))",
                    f2(h)
                );
            }
            out.roof.h_point = statics::roof_h_point(tables, pitch);
            if let Some(q) = out.roof.h_point {
                out.roof.s_note += &format!(
                    "; bodové Qk = {} kN zvisle na krokve (v strede každého poľa a na konci previsu) a na väznice nad krokvou, posúdené samostatne – nie spolu s qk, snehom ani vetrom (6.3.4.2(3)P)",
                    f2(q)
                );
            }
        }
        let g_roof = s.roof_g.unwrap_or_else(|| {
            roof.map(|r| roof_table(model, Some(r.0), ss, s, tables, (None, String::new()), gg).g)
                .unwrap_or(0.0)
        });
        let rw = roof.and_then(|r| winds.iter().find(|w| w.0 == r.0));
        let cx = Ctx {
            tables,
            s,
            unit_weight: rho.map(|r| r * statics::GRAVITY / 1000.0),
            g_roof,
            snow,
            imposed: statics::roof_h(tables, pitch),
            drift: coef(tables, "snow_drift"),
            wind: rw.and_then(|w| w.1.as_ref().ok()),
        };
        let Some(mut f) = assemble_firm(f, hold, &cx) else {
            out.left_out.push(format!(
                "Väzba {}: krokvy neležia na pomúrnici ani väznici – bez podpier",
                pi + 1
            ));
            continue;
        };
        hold_each_part(&mut f, false);
        f.wind_names = cx.wind.map(|w| w.names.clone()).unwrap_or_default();
        f.cases = cross_cases(&f, &cx);
        if let Some(probe) = f.cases.first().cloned() {
            steady(&mut f, &probe, false);
        }
        let sols: Vec<Option<Solution>> = f
            .cases
            .iter()
            .enumerate()
            .map(|(i, c)| {
                let wind = i >= W0;
                let same = wind
                    && f.cases[W0..i]
                        .iter()
                        .any(|o| !o.lines.is_empty() && o.lines == c.lines);
                if (i == 2 && cx.snow.is_none())
                    || ((3..H).contains(&i) && cx.drift.is_none())
                    || (i == H && c.lines.is_empty())
                    || (wind && (c.lines.is_empty() || same))
                {
                    None
                } else {
                    f.fe.solve(c)
                }
            })
            .collect();
        if sols[0].is_none() && sols[1].is_none() {
            f.notes
                .push("Rám je pohyblivý (mechanizmus): skontroluj kĺby a podpery.".into());
        }
        f.existing = stands(model, &f, &by);
        let own = by.pick(f.existing);
        let (cs, waits) = combos(
            &sols,
            own,
            ss.service_class,
            cx.drift.is_some(),
            snow_key,
            acc.as_ref(),
        );
        for w in waits {
            if !out.waits.contains(&w) {
                out.waits.push(w);
            }
        }
        f.combos = cs;
        // the roof's point load Qk on its own (6.3.4.2(3)P)
        if let Some(qk) = statics::roof_h_point(tables, pitch).filter(|q| *q > 0.0) {
            let places = point_places(&f, qk);
            let more = point_combos(&f.fe, &sols, &places, own, ss.service_class);
            f.combos.extend(more);
        }
        frames.push(f);
    }
    // frames alike stand as one: the one worst off (the wind differs at
    // the gables and eaves) for them all
    let mut kept: Vec<Frame> = vec![];
    // the purlins take each frame's own reactions
    let each = frames.clone();
    for mut f in frames {
        let sig = signature(&f);
        if let Some(k) = kept.iter_mut().find(|k| signature(k) == sig) {
            let alike = k.alike + 1;
            if worst(&f, tables, s, ss.service_class) > worst(k, tables, s, ss.service_class) {
                std::mem::swap(k, &mut f);
            }
            k.alike = alike;
            // the members are checked once: their ids join
            for (a, b) in k.members.iter_mut().zip(&f.members) {
                a.ids.extend(b.ids.iter().copied());
            }
            continue;
        }
        f.alike = 1;
        kept.push(f);
    }
    for (i, f) in kept.iter_mut().enumerate() {
        f.name = format!("Väzba V{}", i + 1);
    }
    // the purlins on their posts, loaded by the rafters
    let mut purlin_frames = purlins(
        model,
        &by,
        &all,
        &each,
        &mut used,
        tables,
        ss,
        s,
        rho,
        snow_key,
        acc.as_ref(),
    );
    let (mut np, mut nt) = (0, 0);
    for f in purlin_frames.iter_mut() {
        // the trimmers by their own numbers, the purlins by P1, P2…
        if f.members.first().is_some_and(|m| m.role == Role::Trimmer) {
            nt += 1;
            f.name = format!("Výmena {nt} – {}", f.name);
            continue;
        }
        np += 1;
        f.name = format!("Väznica P{np} – {}", f.name);
    }
    for f in kept.iter_mut().chain(purlin_frames.iter_mut()) {
        f.notes.extend(by.note(f.existing));
    }
    for f in kept.iter().chain(purlin_frames.iter()) {
        out.reactions.extend(reactions_of(f));
    }
    // the checks
    for f in kept.iter().chain(purlin_frames.iter()) {
        for k in 0..f.members.len() {
            if f.members[k].fe.is_empty() {
                continue;
            }
            let mut c = check_member(f, k, tables, s, ss.service_class);
            let d = deflection(f, k, tables, ss.service_class, altitude);
            for l in d {
                if let Some(r) = l.1 {
                    c.util = Some(c.util.map_or(r, |u| u.max(r)));
                }
                c.lines.push(l);
            }
            // the same member in several frames: the worst stays
            if let Some(o) = out
                .checks
                .iter_mut()
                .find(|o| o.ids.iter().any(|id| c.ids.contains(id)) && o.role == c.role)
            {
                if c.util.unwrap_or(-1.0) > o.util.unwrap_or(-1.0) {
                    *o = c;
                }
                continue;
            }
            out.checks.push(c);
        }
    }
    for (i, m) in all.iter().enumerate() {
        if !used[i] && !matches!(m.role, Role::WallPlate) {
            out.left_out.push(format!(
                "{} {} {} – nie je v žiadnej väzbe ani pri väznici",
                m.mark,
                role_name(m.role),
                framing::section_label(&m.sec)
            ));
        }
    }
    // the wind, roof by roof (only those a frame stands under)
    let under: Vec<ElementId> = kept
        .iter()
        .filter_map(|f| {
            roof_at(
                model,
                f.origin
                    + f.dir * f.fe.nodes.iter().map(|n| n.x).sum::<f64>()
                        / f.fe.nodes.len().max(1) as f64,
            )
        })
        .map(|r| r.0)
        .collect();
    for (id, w) in &winds {
        if !under.contains(id) {
            continue;
        }
        match w {
            Ok(w) => out.notes.push(format!(
                "Vietor (STN EN 1991-1-4 + NA): {}; ze = {} m, qp(ze) = {} kN/m², e = {} m. \
                 Tlak kolmo na sklon we = qp·cpe,10 po oblastiach (na prút priemer oblastí \
                 pozdĺž neho), pod presahom cpe steny; vnútorný tlak cpi sa neuvažuje \
                 (pri uzavretom podkroví ho preber).",
                w.form.label(),
                f2(w.ze),
                format!("{:.3}", w.qp).replace('.', ","),
                f2(w.e_min)
            )),
            Err(e) => {
                let t = format!("vietor: {e}");
                if !out.waits.contains(&t) {
                    out.waits.push(t);
                }
            }
        }
    }
    out.notes.push(
        "Nosné prvky sú v rovinnom ráme: osi prútov, spoje kleštín, stĺpikov a vzpier kĺbové, \
         krokvy spojité cez podpery a kleštiny, vo vrchole kĺb (ako vzor)."
            .into(),
    );
    if let (Some(g), Some(q)) = (gg, gq) {
        let _ = (g, q);
    }
    if s.ceiling > 0.0 {
        out.ceiling = LoadTable {
            title: "Zaťaženie podhľadu na spodných kleštinách".into(),
            rows: vec![LoadRow {
                name: "podhľad (zadané v posúdení)".into(),
                thick: None,
                unit: None,
                gk: s.ceiling,
                gamma: gg,
            }],
            g: s.ceiling,
            s: None,
            h: None,
            h_point: None,
            s_note: String::new(),
        };
    }
    out.frames = kept;
    out.frames.extend(purlin_frames);
    out
}

/// Each middle purlin (and a carrying ridge purlin) as a beam on the
/// posts under it, with the knee braces in its plane.
#[allow(clippy::too_many_arguments)]
fn purlins(
    model: &Model,
    by: &statics::Assessment,
    all: &[Drawn],
    cross: &[Frame],
    used: &mut [bool],
    tables: &[ParamTable],
    ss: &statics::Settings,
    s: &Settings,
    rho: Option<f64>,
    snow_key: &str,
    acc: Option<&Accidental>,
) -> Vec<Frame> {
    let mut out = vec![];
    for (pi, p) in all.iter().enumerate() {
        if !matches!(p.role, Role::Purlin | Role::RidgePurlin | Role::Trimmer) {
            continue;
        }
        let trimmer = p.role == Role::Trimmer;
        // only a purlin the rafters rest on
        let loads: Vec<(DVec2, [f64; NC])> = cross
            .iter()
            .flat_map(|f| {
                f.supports
                    .iter()
                    .filter(|sp| sp.by == Some(p.id))
                    .map(move |sp| (f, sp))
            })
            .flat_map(|(f, sp)| {
                let sols: Vec<Option<Solution>> = f.cases.iter().map(|c| f.fe.solve(c)).collect();
                let mut r = [0.0; NC];
                for (i, s) in sols.iter().enumerate() {
                    if let Some(s) = s {
                        r[i] = s.reactions[sp.node][1];
                    }
                }
                // every frame alike stands for its own rafters
                let at = f.fe.nodes[sp.node];
                let mut v = vec![];
                for id in f
                    .members
                    .iter()
                    .filter(|m| m.role == Role::Rafter)
                    .flat_map(|m| m.ids.iter())
                {
                    if let Some(rf) = all.iter().find(|x| x.id == *id) {
                        // the rafter's crossing with the purlin, in plan
                        let d = f.dir;
                        let n = d.perp();
                        let o = rf.a.truncate().dot(n);
                        let plan = n * o + d * at.x;
                        v.push((plan, r));
                    }
                }
                v.sort_by(|a, b| a.0.x.total_cmp(&b.0.x).then(a.0.y.total_cmp(&b.0.y)));
                v.dedup_by(|a, b| a.0.distance(b.0) < 0.05);
                v
            })
            .collect();
        if loads.is_empty() && !trimmer {
            continue;
        }
        let Some(d) = plan_dir(p) else { continue };
        let n = d.perp();
        let o = p.a.truncate().dot(n);
        let to2 = |q: DVec3| DVec2::new(q.truncate().dot(d), q.z);
        let mut f = Frame {
            name: format!("{} {}", p.mark, role_name(p.role)),
            cross: false,
            origin: n * o,
            dir: d,
            width: 1.0,
            ..Default::default()
        };
        used[pi] = true;
        let (pa, pb) = (to2(p.a), to2(p.b));
        let mut members = vec![FrameMember {
            ids: vec![p.id],
            role: p.role,
            mark: p.mark.clone(),
            sect: Sect::of(&p.sec, &[0.0]),
            grade: p.grade.clone(),
            a: pa,
            b: pb,
            ends: p.ends,
            fe: vec![],
        }];
        let mut hold: Vec<(DVec2, Option<ElementId>, String, [bool; 3])> = vec![];
        let reach = p.sec.b / 2.0 + 0.05;
        // a trimmer: hinged at its ends on the members it hangs on
        if trimmer {
            for (k, end) in [p.a, p.b].into_iter().enumerate() {
                let e2 = end.truncate();
                let by = all.iter().filter(|m| m.id != p.id).find(|m| {
                    if !matches!(
                        m.role,
                        Role::Rafter | Role::HipRafter | Role::ValleyRafter | Role::Trimmer
                    ) {
                        return false;
                    }
                    let (ma, mb) = (m.a.truncate(), m.b.truncate());
                    let len = ma.distance(mb);
                    if len < 1e-6 {
                        return false;
                    }
                    let md = (mb - ma) / len;
                    let t = (e2 - ma).dot(md);
                    t > -0.02
                        && t < len + 0.02
                        && (e2 - (ma + md * t)).length() < m.sec.b / 2.0 + 0.03
                });
                if let Some(m) = by {
                    hold.push((
                        to2(end),
                        Some(m.id),
                        format!("{} {}", m.mark, role_name(m.role)),
                        [k == 0, true, false],
                    ));
                }
            }
            if hold.len() < 2 {
                f.notes.push(format!(
                    "{} výmena: oba konce musia byť pri krokve (zavesené v papučiach).",
                    p.mark
                ));
                continue;
            }
        }
        for (i, m) in all.iter().enumerate() {
            if trimmer || !matches!(m.role, Role::Post | Role::KneeBrace | Role::Strut) {
                continue;
            }
            let (oa, ob) = (m.a.truncate().dot(n) - o, m.b.truncate().dot(n) - o);
            if oa.abs() > reach + m.sec.b / 2.0 || ob.abs() > reach + m.sec.b / 2.0 {
                continue;
            }
            let along = plan_dir(m).is_none_or(|md| md.perp_dot(d).abs() < 0.02);
            if !along {
                continue;
            }
            let (a, b) = (to2(m.a), to2(m.b));
            if a.x.max(b.x) < pa.x.min(pb.x) - 0.05 || a.x.min(b.x) > pa.x.max(pb.x) + 0.05 {
                continue;
            }
            // a post must reach up to the purlin
            if m.role == Role::Post {
                let top = a.y.max(b.y);
                let under = pa.y.min(pb.y) - p.sec.h / 2.0;
                if (top - under).abs() > 0.15 && (top - pa.y).abs() > p.sec.h / 2.0 + 0.15 {
                    continue;
                }
                let foot = if a.y < b.y { a } else { b };
                hold.push((
                    foot,
                    None,
                    format!("{} {} – päta", m.mark, role_name(m.role)),
                    // a post's foot is fixed to what it stands on
                    [true, true, false],
                ));
            }
            used[i] = true;
            members.push(FrameMember {
                ids: vec![m.id],
                role: m.role,
                mark: m.mark.clone(),
                sect: Sect::of(&m.sec, &[0.0]),
                grade: m.grade.clone(),
                a,
                b,
                ends: m.ends,
                fe: vec![],
            });
        }
        if hold.is_empty() {
            f.notes.push("Pod väznicou nie sú stĺpiky.".into());
            continue;
        }
        // the load points on the purlin's axis
        let along = |q: DVec2| -> DVec2 {
            let x = q.dot(d);
            let t = ((x - pa.x) / (pb.x - pa.x)).clamp(0.0, 1.0);
            DVec2::new(x, pa.y + (pb.y - pa.y) * t)
        };
        let pts: Vec<(DVec2, [f64; NC])> = loads.iter().map(|(q, r)| (along(*q), *r)).collect();
        // the load points as nodes: a member of no length marks them
        f.members = members;
        let cx = Ctx {
            tables,
            s,
            unit_weight: rho.map(|r| r * statics::GRAVITY / 1000.0),
            g_roof: 0.0,
            snow: None,
            imposed: None,
            drift: None,
            wind: None,
        };
        // the purlin cut at each load point: hold list carries them as
        // free points (no fix)
        let mut all_hold = hold.clone();
        for (q, _) in &pts {
            all_hold.push((*q, None, String::new(), [false, false, false]));
        }
        let Some(mut f) = assemble_firm(f, all_hold, &cx) else {
            continue;
        };
        f.supports.retain(|sp| !sp.what.is_empty());
        let mut cases = vec![Case::default(); NC];
        for (i, m) in f.fe.members.iter().enumerate() {
            let fm = &f.members[f.owner[i]];
            if let Some(w) = cx.unit_weight {
                cases[0].lines.push(LineLoad {
                    member: i,
                    qx: 0.0,
                    qz: -w * fm.sect.area,
                });
            }
            let _ = m;
        }
        let mut has_snow = false;
        for (q, r) in &pts {
            let Some(node) =
                f.fe.nodes
                    .iter()
                    .position(|nd| DVec2::new(nd.x, nd.z).distance(*q) < 0.02)
            else {
                continue;
            };
            for c in 0..NC {
                if r[c] != 0.0 {
                    if c >= 2 {
                        has_snow = true;
                    }
                    cases[c].nodes.push(NodeLoad {
                        node,
                        fx: 0.0,
                        fz: -r[c],
                        m: 0.0,
                    });
                }
            }
        }
        steady(&mut f, &cases[0], true);
        let sols: Vec<Option<Solution>> = cases
            .iter()
            .enumerate()
            .map(|(i, c)| {
                let same = i >= W0
                    && cases[W0..i]
                        .iter()
                        .any(|o| !o.nodes.is_empty() && o.nodes == c.nodes);
                if (i >= 2 && cases[i].nodes.is_empty()) || same {
                    None
                } else {
                    f.fe.solve(c)
                }
            })
            .collect();
        let _ = has_snow;
        f.cases = cases;
        f.wind_names = cross
            .iter()
            .find(|c| !c.wind_names.is_empty())
            .map(|c| c.wind_names.clone())
            .unwrap_or_default();
        let drift = sols[3].is_some();
        f.existing = stands(model, &f, by);
        let own = by.pick(f.existing);
        let (cs, waits) = combos(&sols, own, ss.service_class, drift, snow_key, acc);
        f.combos = cs;
        // an existing purlin under new rafters: its own missing ξ
        let missing = waits.into_iter().filter(|w| w.starts_with('ξ'));
        f.notes.extend(missing.map(|w| format!("Chýba {w}")));
        // the roof's point load Qk on a rafter right over the purlin
        // gives it whole: at each rafter on its own (6.3.4.2(3)P)
        let pitch = cross.iter().map(|c| c.pitch).fold(0.0, f64::max);
        if let Some(qk) = statics::roof_h_point(tables, pitch).filter(|q| *q > 0.0) {
            let x0 = f.fe.nodes.iter().map(|n| n.x).fold(f64::INFINITY, f64::min);
            let places: Vec<(Case, String)> = pts
                .iter()
                .filter_map(|(q, _)| {
                    let node =
                        f.fe.nodes
                            .iter()
                            .position(|nd| DVec2::new(nd.x, nd.z).distance(*q) < 0.02)?;
                    let at = f2(f.fe.nodes[node].x - x0);
                    Some((
                        Case {
                            nodes: vec![NodeLoad {
                                node,
                                fx: 0.0,
                                fz: -qk,
                                m: 0.0,
                            }],
                            ..Default::default()
                        },
                        format!("nad krokvou {at} m"),
                    ))
                })
                .collect();
            let more = point_combos(&f.fe, &sols, &places, own, ss.service_class);
            f.combos.extend(more);
        }
        f.alike = 1;
        out.push(f);
    }
    out
}

/// The smallest timber size of the catalogue ([`framing::timber_sizes`])
/// for each member position (its mark) that does not pass: every size is
/// tried by checking the whole roof again with all members of that mark
/// in it (own weight and stiffness change the frame's forces), the first
/// with which they all pass is proposed (George 2026-12-20). Only
/// offered, the model is not changed.
pub fn proposals(
    model: &Model,
    ss: &statics::Settings,
    s: &Settings,
    tables: &[ParamTable],
    rc: &RoofCheck,
) -> Vec<Proposal> {
    // a member put in place of one that fails is a new one
    let ss = &ss.for_new();
    let mut marks: Vec<&str> = vec![];
    for c in &rc.checks {
        if c.util.is_some_and(|u| u > 1.0 + 1e-9) && !marks.contains(&c.mark.as_str()) {
            marks.push(&c.mark);
        }
    }
    let mut out = vec![];
    for mark in marks {
        let of_mark: Vec<&Check> = rc.checks.iter().filter(|c| c.mark == mark).collect();
        let mut ids: Vec<ElementId> = vec![];
        for c in &of_mark {
            for id in &c.ids {
                if !ids.contains(id) {
                    ids.push(*id);
                }
            }
        }
        let first = of_mark[0];
        let mut p = Proposal {
            name: format!("{} {}", first.mark, first.role),
            ids: ids.clone(),
            from: first.sect.clone(),
            to: None,
            util: None,
            note: String::new(),
            after: vec![],
        };
        let sizes = framing::timber_sizes_for(&first.grade);
        let found = resize::smallest(&sizes, |i| {
            let after = resize::timber_as(model, &ids, &sizes[i]);
            if after.len() != ids.len() {
                return None;
            }
            let m = resize::with(model, &after)?;
            let r = check(&m, ss, s, tables);
            let mut worst: Option<f64> = None;
            for c in r
                .checks
                .iter()
                .filter(|c| c.ids.iter().any(|i| ids.contains(i)))
            {
                worst = Some(worst.unwrap_or(-1.0).max(c.util?));
            }
            worst.filter(|u| *u <= 1.0 + 1e-9).map(|u| (u, after))
        });
        if let Some((i, u, after)) = found {
            let sec = &sizes[i];
            let pieces = first.sect.split_once(" × ").map(|x| x.0.to_string());
            p.to = Some(match pieces {
                // a pair of boards stays a pair
                Some(n) if n.parse::<usize>().is_ok() => format!("{n} × {}", sec.name),
                _ => sec.name.clone(),
            });
            p.util = Some(u);
            p.after = after;
            p.note = resize::glulam_note(&first.grade, sec);
        }
        if p.to.is_none() {
            p.note = "žiadny rozmer z katalógu reziva nevyhovuje – zmeňte statickú schému (podopretie, rozpätie, vzdialenosť prvkov) alebo triedu dreva".into();
        }
        out.push(p);
    }
    out
}

/// The findings as values on the members, for their properties and the
/// timber list: the utilisation and what governs.
pub fn results(r: &RoofCheck, s: &Settings) -> ResultSet {
    let mut set = ResultSet::new(CALC, "Posúdenie krovu", "STN EN 1995-1-1");
    for c in &r.checks {
        let mut v = vec![
            V::text(
                "member",
                "Prvok",
                format!("{} {} {}", c.mark, c.role, c.sect),
            ),
            V::text("frame", "Väzba", c.frame.clone()),
        ];
        match c.util {
            Some(u) => {
                v.push(V::num(
                    "utilisation",
                    "Využitie (max. jednotkový posudok)",
                    u,
                    Unit::Ratio,
                ));
                v.push(V::text(
                    "verdict",
                    "Posúdenie",
                    if u <= 1.0 { "vyhovuje" } else { "NEVYHOVUJE" },
                ));
                if let Some(l) = c
                    .lines
                    .iter()
                    .filter(|l| l.1.is_some())
                    .max_by(|a, b| a.1.unwrap().total_cmp(&b.1.unwrap()))
                {
                    v.push(V::text("governs", "Rozhoduje", format!("{} {}", l.0, l.2)));
                }
                v.push(V::text("combo", "Kombinácia", c.combo.clone()));
            }
            None => v.push(V::text("verdict", "Posúdenie", "čaká na hodnoty z noriem")),
        }
        for id in &c.ids {
            set.put(*id, v.clone());
        }
    }
    set.with_settings(s)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Made-up snow tables: sk 1,0 in zone "X", μ1 0,9 up to 40° then
    /// down to 0 at 60°.
    fn snow_tables() -> Vec<ParamTable> {
        creabim_core::fireparams::parse(
            "#table snow_zones\n#columns zone\ta\tb\nX\t1,0\t1000\n\
             #table stat_snow_shape\n#columns key\talpha_from\talpha_to\tmu1_from\tmu1_to\n\
             1\t0\t40\t0,9\t0,9\n2\t40\t60\t0,9\t0\n\
             #table stat_snow_exposure\n#columns key\tvalue\nCe_normal\t1,0\nCt\t1,0\n",
        )
    }

    #[test]
    fn snow_guards_keep_the_snow_of_a_flat_roof_on_a_steep_one() {
        let t = snow_tables();
        let m = Model::default();
        let mut ss = statics::Settings {
            snow_zone: "X".into(),
            altitude: Some(0.0),
            ..Default::default()
        };
        let s = Settings::default();
        let (free, _) = snow_on_roof(&m, &ss, &s, &t, 50.0);
        assert!((free.unwrap() - 0.45).abs() < 1e-9, "{free:?}");
        ss.snow_guards = true;
        let (held, _) = snow_on_roof(&m, &ss, &s, &t, 50.0);
        assert!((held.unwrap() - 0.9).abs() < 1e-9, "{held:?}");
    }

    #[test]
    fn the_snows_psi_follows_the_sites_altitude() {
        assert_eq!(statics::snow_psi_key(999.0), "snow_up_to_1000");
        assert_eq!(statics::snow_psi_key(1000.0), "snow_up_to_1000");
        assert_eq!(statics::snow_psi_key(1000.5), "snow_above_1000");
    }

    #[test]
    fn a_pair_of_boards_is_one_section_with_the_gap() {
        // the sample: 2 obdĺžniky (50,220,50): Iz = 5,958e7 mm⁴
        let s = framing::timber("50/220", 0.05, 0.22);
        let p = Sect::of(&s, &[-0.05, 0.05]);
        assert!((p.area - 0.022).abs() < 1e-12);
        assert!((p.iy - 8.873_333e-5).abs() < 1e-9, "{}", p.iy);
        assert!((p.iz - 5.958_333e-5).abs() < 1e-9, "{}", p.iz);
    }

    #[test]
    fn kc_follows_the_formula() {
        // made-up coefficients (the norm's are in the private tables):
        // kc = 1/(k + √(k² − λrel²)), k = 0,5·(1 + βc·(λrel − λ0) + λrel²)
        let row = |k: &str, v: &str| vec![k.to_string(), v.to_string(), String::new()];
        let t = ParamTable {
            id: T_TIMBER_COEF.into(),
            norm: String::new(),
            edition: String::new(),
            columns: vec!["key".into(), "value".into(), "text".into()],
            rows: vec![row("beta_c", "0,4"), row("lambda_rel0", "0,5")],
            changed: vec![],
        };
        let (lam, fck, e) = (100.0f64, 30.0f64, 10000.0f64);
        let lr = lam / std::f64::consts::PI * (fck / e).sqrt();
        let k = 0.5 * (1.0 + 0.4 * (lr - 0.5) + lr * lr);
        let want = 1.0 / (k + (k * k - lr * lr).sqrt());
        let (got, _) = kc(&[t], lam, fck, e).unwrap();
        assert!((got - want).abs() < 1e-12, "{got} {want}");
    }
}

/// The roof of George's sample (Statika Falusi 04/2019, výkres krovu
/// A-05) as drawn members, for checking the method against the sample:
/// rafters 100/180 at 17°, wall plates 180/180 3,92 m from the ridge
/// (where the sample's static scheme supports them), a lower collar
/// pair 2 × 50/220 inside them, an upper pair
/// 2 × 50/150 under the ridge, the hanging post 100/180; `frames` rafter
/// pairs `spacing` apart.
pub fn sample_roof(frames: usize, spacing: f64) -> Model {
    use creabim_core::framing::Framing;
    use creabim_core::{Beam, Column, Element, Level, Transaction};
    let lv = Element::new(
        "Krov",
        ElementKind::Level(Level {
            elevation: 0.0,
            height: 10.0,
        }),
    );
    let l = lv.id;
    let mut m = Model::from_elements([lv]).expect("a level");
    let tan = 17f64.to_radians().tan();
    // the sample's static scheme puts the supports 1,10× the collar
    // node's distance from the ridge out: ≈ 3,92 m; the rafter's axis
    // 9,4 cm over the plates' top (+2,730) there
    let plate = 3.92;
    let z_sup = 2.73 + 0.09 / 17f64.to_radians().cos();
    let z_at = |x: f64| z_sup + (plate - x.abs()) * tan;
    let beam = |name: &str, role: Role, sec: &str, a: DVec3, b: DVec3| -> Element {
        let mut f = Framing::new(role);
        f.section = sec.into();
        let h = framing::section(sec).map_or(0.18, |s| s.h);
        let mut bm = Beam::new(l, a.truncate(), b.truncate());
        bm.top_offset = 10.0 - (a.z + h / 2.0);
        bm.rise = [0.0, b.z - a.z];
        let mut e = Element::new(name, ElementKind::Beam(bm));
        framing::apply(&mut e, f);
        e
    };
    let mut tx = Transaction::new("Vzorový krov");
    let (eave, y0) = (4.949, 0.0);
    let ys: Vec<f64> = (0..frames).map(|i| y0 + i as f64 * spacing).collect();
    let (ya, yb) = (y0 - 0.5, ys.last().copied().unwrap_or(0.0) + 0.5);
    for x in [-plate, plate] {
        tx = tx.insert(beam(
            "Pomúrnica",
            Role::WallPlate,
            "180/180",
            DVec3::new(x, ya, 2.64),
            DVec3::new(x, yb, 2.64),
        ));
    }
    for &y in &ys {
        for sx in [-1.0, 1.0] {
            tx = tx.insert(beam(
                "Krokva",
                Role::Rafter,
                "100/180",
                DVec3::new(sx * eave, y, z_at(eave)),
                DVec3::new(0.0, y, z_at(0.0)),
            ));
        }
        for dy in [-0.075, 0.075] {
            tx = tx.insert(beam(
                "Kleštiny dolné",
                Role::Collar,
                "50/220",
                DVec3::new(-3.75, y + dy, z_at(3.558)),
                DVec3::new(3.75, y + dy, z_at(3.558)),
            ));
            tx = tx.insert(beam(
                "Kleštiny horné",
                Role::Collar,
                "50/150",
                DVec3::new(-0.60, y + dy, z_at(0.51)),
                DVec3::new(0.60, y + dy, z_at(0.51)),
            ));
        }
        let mut f = Framing::new(Role::Post);
        f.section = "100/180".into();
        let mut c = Column::new(
            l,
            DVec2::new(0.0, y),
            creabim_core::members::Profile::Rectangle {
                width: 0.1,
                depth: 0.18,
            },
        );
        c.base_offset = z_at(3.558);
        c.height = Some(z_at(0.0) - z_at(3.558));
        let mut e = Element::new("Vešiak", ElementKind::Column(c));
        framing::apply(&mut e, f);
        tx = tx.insert(e);
    }
    tx.apply(&mut m).expect("the sample roof");
    m
}

#[cfg(test)]
mod sample {
    use super::*;

    /// The norm values from the private parameter file
    /// (`CREABIM_ROOF_TSV=<pbs/statika-parametre.tsv>`): they are licensed
    /// and stay out of the repository, so without it the test is skipped.
    fn tables() -> Option<Vec<ParamTable>> {
        let path = std::env::var("CREABIM_ROOF_TSV").ok()?;
        let tsv = std::fs::read_to_string(path).ok()?;
        Some(creabim_core::fireparams::parse(&tsv))
    }

    #[test]
    fn a_failing_rafter_gets_the_smallest_passing_size() {
        let Some(tables) = tables() else {
            eprintln!("CREABIM_ROOF_TSV not set: skipped");
            return;
        };
        let m = sample_roof(3, 0.9);
        let s = Settings {
            roof_g: Some(0.70),
            snow: Some(1.9),
            ceiling: 0.40,
            ..Default::default()
        };
        let ss = statics::Settings::default();
        let r = check(&m, &ss, &s, &tables);
        let bad: Vec<_> = r.checks.iter().filter(|c| c.ok() == Some(false)).collect();
        assert!(!bad.is_empty(), "nothing fails");
        let t0 = std::time::Instant::now();
        let ps = proposals(&m, &ss, &s, &tables, &r);
        eprintln!("{} proposals in {:?}", ps.len(), t0.elapsed());
        for p in &ps {
            eprintln!("{}", p.text());
        }
        let p = ps
            .iter()
            .find(|p| p.name.contains("krokva"))
            .expect("rafter");
        let to = p.to.clone().expect("a size passes");
        // taken over, the rafters pass, and no smaller size of the list does
        let m2 = resize::with(&m, &p.after).unwrap();
        let r2 = check(&m2, &ss, &s, &tables);
        for c in r2.checks.iter().filter(|c| c.role == "krokva") {
            assert!(c.ok() == Some(true), "{} {:?}", c.sect, c.util);
        }
        let sizes = framing::timber_sizes_for("C24");
        let at = sizes.iter().position(|x| x.name == to).unwrap();
        for smaller in &sizes[..at] {
            let after = resize::timber_as(&m, &p.ids, smaller);
            let r3 = check(&resize::with(&m, &after).unwrap(), &ss, &s, &tables);
            // a shallower rafter may no longer bear on the plates: no check
            let rafters: Vec<_> = r3.checks.iter().filter(|c| c.role == "krokva").collect();
            assert!(
                rafters.is_empty() || rafters.iter().any(|c| c.ok() != Some(true)),
                "{} passes too",
                smaller.name
            );
        }
    }

    /// An existing roof goes by (6.10a) and (6.10b); in a renovation the
    /// frame with a new rafter stays by (6.10) and is listed on its own.
    #[test]
    fn a_frame_with_a_new_member_counts_as_new() {
        use creabim_core::reno::Reno;
        let Some(tables) = tables() else {
            eprintln!("CREABIM_ROOF_TSV not set: skipped");
            return;
        };
        let m = sample_roof(3, 0.9);
        let s = Settings {
            roof_g: Some(0.70),
            snow: Some(1.05),
            ceiling: 0.40,
            ..Default::default()
        };
        let old = statics::Settings {
            existing: true,
            ..Default::default()
        };
        let top = |r: &RoofCheck| {
            let it = r.checks.iter().filter(|c| c.role == "krokva");
            it.filter_map(|c| c.util).fold(0.0, f64::max)
        };
        let r = check(&m, &old.for_new(), &s, &tables);
        let e = check(&m, &old, &s, &tables);
        assert!(r.frames.iter().all(|f| !f.existing));
        assert!(e.frames.iter().all(|f| f.existing));
        assert!(top(&e) < top(&r), "{} {}", top(&e), top(&r));
        // ξ·γG = 0,85 · 1,35 with the snow leading
        assert!(e.frames[0]
            .combos
            .iter()
            .any(|c| (c.factors[0] - 1.1475).abs() < 1e-9));
        // all stands but one rafter
        let ids: Vec<ElementId> = m
            .iter()
            .filter(|e| framing::of(e).is_some())
            .map(|e| e.id)
            .collect();
        let new = m
            .iter()
            .find(|e| framing::of(e).is_some_and(|f| f.role == Role::Rafter))
            .unwrap()
            .id;
        let marked: Vec<creabim_core::Element> = ids
            .iter()
            .map(|id| {
                let mut x = m.get(*id).unwrap().clone();
                x.reno = Some(if *id == new {
                    Reno::New
                } else {
                    Reno::Existing
                });
                x
            })
            .collect();
        let m = resize::with(&m, &marked).unwrap();
        let x = check(&m, &old, &s, &tables);
        let cross: Vec<&Frame> = x.frames.iter().filter(|f| f.cross).collect();
        assert!(cross.iter().any(|f| f.existing) && cross.iter().any(|f| !f.existing));
        for f in cross {
            let has = f.members.iter().any(|m| m.ids.contains(&new));
            assert_eq!(f.existing, !has, "{}", f.name);
        }
        assert!((top(&x) - top(&r)).abs() < 1e-9);
    }

    #[test]
    fn the_sample_roof_comes_out_as_the_sample() {
        let Some(tables) = tables() else {
            eprintln!("CREABIM_ROOF_TSV not set: the sample check skipped");
            return;
        };
        let m = sample_roof(3, 0.9);
        let s = Settings {
            roof_g: Some(0.70),
            snow: Some(1.05),
            ceiling: 0.40,
            ..Default::default()
        };
        let ss = statics::Settings::default();
        let r = check(&m, &ss, &s, &tables);
        let cross: Vec<&Frame> = r.frames.iter().filter(|f| f.cross).collect();
        assert!(!cross.is_empty(), "{:?} {:?}", r.notes, r.left_out);
        for c in &r.checks {
            eprintln!(
                "{} {} {} {} N={:.1} M={:.2} V={:.1} util={:?} at={:.3} {}",
                c.frame, c.mark, c.role, c.sect, c.n, c.m, c.v, c.util, c.at, c.combo
            );
            for l in &c.lines {
                eprintln!("    {} {:?} {} {}", l.0, l.1, l.2, l.3);
            }
        }
        for x in &r.reactions {
            eprintln!("{} {} rz_d={:?} rz={:?}", x.frame, x.what, x.rz_d, x.rz);
        }
        eprintln!(
            "left out {:?}\nnotes {:?}\nwaits {:?}",
            r.left_out, r.notes, r.waits
        );
        let f = cross[0];
        eprintln!(
            "width {} members {} fe {} nodes {}",
            f.width,
            f.members.len(),
            f.fe.members.len(),
            f.fe.nodes.len()
        );
        for (i, n) in f.fe.nodes.iter().enumerate() {
            eprintln!("node {i} {:.3} {:.3} {:?}", n.x, n.z, n.fix);
        }
        for m in &f.fe.members {
            eprintln!("fe {}-{} hinge {:?}", m.a, m.b, m.hinge);
        }
        for c in f.combos.iter().filter(|c| c.uls) {
            let (mut nmin, mut mmax) = (0.0f64, 0.0f64);
            for (i, st) in c.sol.stations.iter().enumerate() {
                if f.members[f.owner[i]].role != Role::Rafter {
                    continue;
                }
                for x in st {
                    nmin = nmin.min(x.n);
                    mmax = mmax.max(x.m.abs());
                }
            }
            eprintln!("combo {} rafter Nmin {:.1} Mmax {:.2}", c.name, nmin, mmax);
        }
        // the sample (pages 16–17): rafter N −28,7 kN, M 3,5 kNm, 0,75;
        // lower collar N 27,4 kN, M 0,8 kNm, 0,19. The sample (ENV,
        // 2019) takes snow as short-term (kmod 0,90); STN EN 1995-1-1+A1/NA
        // tab. 2.2 makes it medium-term (0,80), so the rafter, governed by
        // the snow combination, comes out that much higher.
        let scale = 0.90 / kmod(&tables, 1, "S").0.unwrap();
        let rafter = r.checks.iter().find(|c| c.role == "krokva").unwrap();
        let u = rafter.util.unwrap() / scale;
        assert!((0.70..0.80).contains(&u), "{u}");
        assert!((-30.0..-26.0).contains(&rafter.n), "{}", rafter.n);
        assert!((3.2..3.8).contains(&rafter.m.abs()), "{}", rafter.m);
        let collar = r
            .checks
            .iter()
            .find(|c| c.role == "kleštiny" && c.n > 0.0)
            .unwrap();
        let u = collar.util.unwrap();
        assert!((0.16..0.23).contains(&u), "{u}");
        assert!((24.0..29.0).contains(&collar.n), "{}", collar.n);
    }

    /// The sample roof with a chimney in the left slope (George
    /// 2026-12-19, joist hangers): the middle left rafter cut, its two
    /// pieces ending on two trimmers (výmeny) hung on the rafters beside.
    pub(crate) fn roof_with_trimmers() -> (Model, Vec<ElementId>, Vec<ElementId>) {
        use creabim_core::framing::Framing;
        use creabim_core::{Beam, Element, Transaction};
        let mut m = sample_roof(5, 0.9);
        let l = m.levels().next().unwrap().0.id;
        let tan = 17f64.to_radians().tan();
        let z_sup = 2.73 + 0.09 / 17f64.to_radians().cos();
        let z_at = |x: f64| z_sup + (3.92 - x.abs()) * tan;
        let cut: Vec<ElementId> = m
            .iter()
            .filter(|e| {
                matches!(&e.kind, ElementKind::Beam(b)
                    if framing::of(e).is_some_and(|f| f.role == Role::Rafter)
                        && (b.start.y - 1.8).abs() < 1e-6
                        && b.start.x < 0.0)
            })
            .map(|e| e.id)
            .collect();
        assert_eq!(cut.len(), 1);
        let beam = |name: &str, role: Role, a: DVec3, b: DVec3| -> Element {
            let mut f = Framing::new(role);
            f.section = "100/180".into();
            let mut bm = Beam::new(l, a.truncate(), b.truncate());
            bm.top_offset = 10.0 - (a.z + 0.09);
            bm.rise = [0.0, b.z - a.z];
            let mut e = Element::new(name, ElementKind::Beam(bm));
            framing::apply(&mut e, f);
            e
        };
        let mut tx = Transaction::new("Komín").remove_cascade(&m, cut[0]);
        let mut trimmers = vec![];
        for x in [-2.0, -1.0] {
            let t = beam(
                "Výmena",
                Role::Trimmer,
                DVec3::new(x, 0.95, z_at(x)),
                DVec3::new(x, 2.65, z_at(x)),
            );
            trimmers.push(t.id);
            tx = tx.insert(t);
        }
        tx = tx.insert(beam(
            "Krokva",
            Role::Rafter,
            DVec3::new(-4.949, 1.8, z_at(-4.949)),
            DVec3::new(-2.05, 1.8, z_at(-2.05)),
        ));
        tx = tx.insert(beam(
            "Krokva",
            Role::Rafter,
            DVec3::new(-0.95, 1.8, z_at(-0.95)),
            DVec3::new(0.0, 1.8, z_at(0.0)),
        ));
        tx.apply(&mut m).unwrap();
        let beside: Vec<ElementId> = m
            .iter()
            .filter(|e| {
                matches!(&e.kind, ElementKind::Beam(b)
                    if framing::of(e).is_some_and(|f| f.role == Role::Rafter)
                        && ((b.start.y - 0.9).abs() < 1e-6 || (b.start.y - 2.7).abs() < 1e-6)
                        && b.start.x < 0.0)
            })
            .map(|e| e.id)
            .collect();
        (m, trimmers, beside)
    }

    #[test]
    fn trimmers_carry_the_cut_rafters_and_hang_on_the_rafters_beside() {
        let Some(tables) = tables() else {
            eprintln!("CREABIM_ROOF_TSV not set: the check skipped");
            return;
        };
        let (m, trimmers, beside) = roof_with_trimmers();
        let s = Settings {
            roof_g: Some(0.70),
            snow: Some(1.05),
            ceiling: 0.40,
            ..Default::default()
        };
        let r = check(&m, &statics::Settings::default(), &s, &tables);
        // the cut rafters rest on the trimmers
        assert!(
            r.reactions
                .iter()
                .any(|x| x.by.is_some_and(|b| trimmers.contains(&b))),
            "{:?}",
            r.reactions
                .iter()
                .map(|x| (&x.frame, &x.what))
                .collect::<Vec<_>>()
        );
        // each trimmer's ends on the rafters beside, pressing down
        for t in &trimmers {
            let f = r
                .frames
                .iter()
                .find(|f| f.members.first().is_some_and(|mm| mm.ids == vec![*t]))
                .expect("the trimmer's frame");
            let rs: Vec<&Reaction> = r.reactions.iter().filter(|x| x.frame == f.name).collect();
            assert_eq!(rs.len(), 2, "{rs:?}");
            for x in rs {
                assert!(x.by.is_some_and(|b| beside.contains(&b)), "{x:?}");
                assert!(x.rz_d.unwrap() > 0.3, "{x:?}");
            }
        }
        assert!(
            r.checks.iter().any(|c| c.role == "výmena"),
            "the trimmer is checked too"
        );
    }

    /// A Qk combination = γG·G + γQ·(the force alone): its moments less
    /// the permanent part are 1,5 × those of 1 kN at that place.
    #[test]
    fn a_point_load_combination_is_the_force_times_gamma_q() {
        let Some(tables) = tables() else {
            eprintln!("CREABIM_ROOF_TSV not set: the check skipped");
            return;
        };
        let m = sample_roof(1, 0.9);
        let s = Settings {
            roof_g: Some(0.70),
            snow: Some(0.20),
            ..Default::default()
        };
        let r = check(&m, &statics::Settings::default(), &s, &tables);
        let f = r.frames.iter().find(|f| f.cross).unwrap();
        let g = f
            .combos
            .iter()
            .find(|c| c.uls && c.name == "1,35·G1 + 1,35·G2")
            .unwrap();
        let places = point_places(f, 1.0);
        let q = f.combos.iter().find(|c| c.name.contains("Qk")).unwrap();
        let at = q.name.split('(').nth(1).unwrap().trim_end_matches(')');
        let (case, _) = places.iter().find(|p| p.1 == at).unwrap();
        let one = f.fe.solve(case).unwrap();
        for (i, st) in q.sol.stations.iter().enumerate() {
            for (k, x) in st.iter().enumerate() {
                let want = g.sol.stations[i][k].m + 1.5 * one.stations[i][k].m;
                assert!((x.m - want).abs() < 1e-9, "{} {}", x.m, want);
            }
        }
    }

    /// Little snow on the sample roof: the roof's imposed load H (SK NA
    /// tab. 6.10) governs the rafter, alone, never with the snow or wind.
    #[test]
    fn the_roofs_imposed_load_governs_over_little_snow() {
        let Some(tables) = tables() else {
            eprintln!("CREABIM_ROOF_TSV not set: the check skipped");
            return;
        };
        let m = sample_roof(3, 0.9);
        let mut s = Settings {
            roof_g: Some(0.70),
            snow: Some(0.20),
            ceiling: 0.40,
            ..Default::default()
        };
        let ss = statics::Settings::default();
        let r = check(&m, &ss, &s, &tables);
        let rafter = r.checks.iter().find(|c| c.role == "krokva").unwrap();
        assert!(rafter.combo.contains('H'), "{}", rafter.combo);
        assert!(!rafter.combo.contains('S'), "{}", rafter.combo);
        assert!(r.roof.h.is_some_and(|h| h > 0.2));
        // no combination takes H with the snow
        for f in &r.frames {
            for c in &f.combos {
                assert!(c.factors[H] == 0.0 || c.factors[2..H].iter().all(|v| *v == 0.0));
            }
        }
        // the point load Qk 1,0 kN on its own (6.3.4.2(3)P): only the
        // permanent load with it, on the cross frames and the purlins
        assert_eq!(r.roof.h_point, Some(1.0));
        for f in &r.frames {
            let qk: Vec<_> = f.combos.iter().filter(|c| c.name.contains("Qk")).collect();
            assert!(!qk.is_empty(), "{}", f.name);
            for c in qk {
                assert!(
                    c.uls && c.factors[2..].iter().all(|v| *v == 0.0),
                    "{}",
                    c.name
                );
                assert!(c.factors[0] > 1.0);
            }
        }
        // much snow: the snow governs as before
        s.snow = Some(1.05);
        let r = check(&m, &ss, &s, &tables);
        let rafter = r.checks.iter().find(|c| c.role == "krokva").unwrap();
        assert!(rafter.combo.contains('S'), "{}", rafter.combo);
    }
}
