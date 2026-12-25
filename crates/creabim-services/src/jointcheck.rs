//! The check of steel joints by STN EN 1993-1-8 (George 2026-12-09:
//! "začni robiť posúdenie" of the joints, after the norm's values went
//! into the private tables): the fillet weld all round each member's end
//! of the steel frame (4.5.3.3, the simplified method, with the weld's
//! throat at the member's outline, 4.5.3.2(3)), the friction under each
//! column's base plate (6.2.2(6)) and a bolted shear joint typed by the
//! designer (3.5–3.8, tab. 3.3, 3.4).
//!
//! Every value of the norm comes from the project's tables (private,
//! user licensed, pbs/statika-parametre.tsv); the formulas are the
//! norm's, written out here. A bolt's tensile stress area As is not in
//! the norm: it waits for the table of bolt sizes (Ferona's catalogue).

use crate::frame3d::Forces;
use crate::statics::value;
use creabim_core::fireparams::{self, ParamTable};
use creabim_core::framing::{SectionData, Shape};
use serde::{Deserialize, Serialize};

/// γM2 (tab. 2.1).
pub const T_GAMMA: &str = "stat_steel_gamma";
/// fy, fu by grade (STN EN 1993-1-1:2024 tab. 5.1).
pub const T_STRENGTH: &str = "stat_steel_strength";
/// βw (tab. 4.1).
pub const T_WELD: &str = "stat_steel_weld";
/// a ≥ 3 mm, the least length… (4.5.1, 4.5.2).
pub const T_WELD_RULES: &str = "stat_steel_weld_rules";
/// fyb, fub, αv by bolt class (tab. 3.1, 3.4).
pub const T_BOLT: &str = "stat_steel_bolt";
/// The bolt sizes: d, As, dm (product standard / maker's catalogue).
pub const T_BOLT_SIZE: &str = "stat_steel_bolt_size";
/// e1, e2, p1, p2 least and largest (tab. 3.3).
pub const T_SPACING: &str = "stat_steel_bolt_spacing";
/// αv in the shank, k1, k2, 1,4, βLf… (tab. 3.4, 3.6.1, 3.8).
pub const T_BOLT_RES: &str = "stat_steel_bolt_res";
/// The base plate: Cf,d (6.2.2(6)).
pub const T_BASE: &str = "stat_steel_base";

pub const TABLES: [&str; 9] = [
    T_GAMMA,
    T_STRENGTH,
    T_WELD,
    T_WELD_RULES,
    T_BOLT,
    T_BOLT_SIZE,
    T_SPACING,
    T_BOLT_RES,
    T_BASE,
];

/// The table of bolt sizes to fill (As and dm from the maker).
pub fn bolt_size_template() -> ParamTable {
    let sizes = [8, 10, 12, 14, 16, 20, 22, 24, 27, 30];
    ParamTable {
        id: T_BOLT_SIZE.into(),
        norm: "Skrutky – menovitý priemer d, plocha jadra As, dm (katalóg výrobcu)".into(),
        edition: String::new(),
        columns: ["key", "d", "As", "dm", "text"]
            .iter()
            .map(|c| c.to_string())
            .collect(),
        rows: sizes
            .iter()
            .map(|d| {
                vec![
                    format!("M{d}"),
                    String::new(),
                    String::new(),
                    String::new(),
                    String::new(),
                ]
            })
            .collect(),
        changed: vec![],
    }
}

/// The numbers written in a cell, in order ("min(14·t; 200)" → 14,
/// 200; "4·t + 40" → 4, 40).
pub fn numbers(cell: &str) -> Vec<f64> {
    let mut out = vec![];
    let mut cur = String::new();
    let flush = |cur: &mut String, out: &mut Vec<f64>| {
        if !cur.is_empty() {
            if let Some(v) = fireparams::number(cur) {
                out.push(v);
            }
            cur.clear();
        }
    };
    for c in cell.chars() {
        if c.is_ascii_digit() || (c == ',' || c == '.') && !cur.is_empty() {
            cur.push(c);
        } else {
            flush(&mut cur, &mut out);
        }
    }
    flush(&mut cur, &mut out);
    out
}

fn cell<'a>(tables: &'a [ParamTable], id: &str, key: &str, col: &str) -> Option<&'a str> {
    let t = tables.iter().find(|t| t.id == id)?;
    let c = t.cell(key, col).trim();
    (!c.is_empty()).then_some(c)
}

/// What a check could not take from the tables.
#[derive(Default)]
struct Miss(Vec<String>);

impl Miss {
    fn v(&mut self, tables: &[ParamTable], id: &str, key: &str, col: &str) -> f64 {
        match value(tables, id, key, col) {
            Some(x) => x,
            None => {
                let s = format!("{id}: {key}");
                if !self.0.contains(&s) {
                    self.0.push(s);
                }
                f64::NAN
            }
        }
    }
}

/// fy, fu of a grade ("S235", "S235JRH"…) at the thickness t (m), MPa.
pub fn strength(tables: &[ParamTable], grade: &str, t: f64) -> Option<(f64, f64)> {
    let g: String = grade.trim().chars().take(4).collect();
    let col = if t <= 0.040 { "40" } else { "80" };
    Some((
        value(tables, T_STRENGTH, &g, &format!("fy_{col}"))?,
        value(tables, T_STRENGTH, &g, &format!("fu_{col}"))?,
    ))
}

/// βw of a grade (tab. 4.1, by its strength class).
pub fn beta_w(tables: &[ParamTable], grade: &str) -> Option<f64> {
    let g: String = grade.trim().chars().take(4).collect();
    value(tables, T_WELD, &g, "beta_w")
}

// ------------------------------------------------------------- welds

/// The weld all round a member's end: its line at the member's outline
/// (the throat at the root, 4.5.3.2(3)), the straight sides only – the
/// rounded corners of a cold formed hollow section are left out (on the
/// safe side).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WeldLine {
    /// Sides along the section's z (h) at y = ±b/2, and along y (b) at
    /// z = ±h/2, m.
    pub lz: f64,
    pub ly: f64,
    pub h: f64,
    pub b: f64,
}

impl WeldLine {
    /// Of a rectangular hollow section; none for other shapes.
    pub fn of(s: &SectionData) -> Option<Self> {
        if s.shape != Shape::Hollow {
            return None;
        }
        let t = s.tw;
        // outer corner radius of EN 10219-2 as the painted perimeter
        let ro = if t <= 0.006 + 1e-9 {
            2.0 * t
        } else if t <= 0.010 + 1e-9 {
            2.5 * t
        } else {
            3.0 * t
        };
        Some(Self {
            lz: (s.h - 2.0 * ro).max(0.0),
            ly: (s.b - 2.0 * ro).max(0.0),
            h: s.h,
            b: s.b,
        })
    }
    pub fn length(&self) -> f64 {
        2.0 * (self.lz + self.ly)
    }
    /// The line's second moments about y (distances z) and z, m³.
    fn i(&self) -> (f64, f64) {
        let iy = 2.0 * self.ly * (self.h / 2.0).powi(2) + 2.0 * self.lz.powi(3) / 12.0;
        let iz = 2.0 * self.lz * (self.b / 2.0).powi(2) + 2.0 * self.ly.powi(3) / 12.0;
        (iy, iz)
    }
    /// The largest resultant force per unit length of the weld, kN/m,
    /// from the member's end forces (kN, kNm): the normal flow of N, My,
    /// Mz at the ends of the sides, the shear flow of Vz on the sides
    /// along z, of Vy on those along y, the torsion's q = Mt/(2·b·h)
    /// added on both.
    pub fn force(&self, f: &Forces) -> f64 {
        let l = self.length();
        if l <= 0.0 {
            return f64::INFINITY;
        }
        let (iy, iz) = self.i();
        let n = f.n.abs() / l;
        let (my, mz) = (f.my.abs(), f.mz.abs());
        let q = f.mt.abs() / (2.0 * self.b * self.h);
        // a side along y (at z = ±h/2), its end y = ly/2
        let fn_y = n + my * (self.h / 2.0) / iy + mz * (self.ly / 2.0) / iz;
        let v_y = if self.ly > 0.0 {
            f.vy.abs() / (2.0 * self.ly)
        } else {
            f64::INFINITY
        } + q;
        // a side along z (at y = ±b/2), its end z = lz/2
        let fn_z = n + my * (self.lz / 2.0) / iy + mz * (self.b / 2.0) / iz;
        let v_z = if self.lz > 0.0 {
            f.vz.abs() / (2.0 * self.lz)
        } else {
            f64::INFINITY
        } + q;
        (fn_y * fn_y + v_y * v_y)
            .sqrt()
            .max((fn_z * fn_z + v_z * v_z).sqrt())
    }
}

/// The weld's norm values.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WeldNorm {
    pub gm2: f64,
    pub gm0: f64,
    /// a ≥ a_min, mm (4.5.2(2)).
    pub a_min: f64,
}

impl WeldNorm {
    pub fn of(tables: &[ParamTable]) -> Result<Self, Vec<String>> {
        let mut m = Miss::default();
        let n = Self {
            gm2: m.v(tables, T_GAMMA, "gamma_M2", "value"),
            gm0: m.v(tables, T_GAMMA, "gamma_M0", "value"),
            a_min: m.v(tables, T_WELD_RULES, "a_min", "value"),
        };
        for id in [T_STRENGTH, T_WELD] {
            if !tables.iter().any(|t| t.id == id) {
                m.0.push(id.into());
            }
        }
        if m.0.is_empty() {
            Ok(n)
        } else {
            Err(m.0)
        }
    }
    /// fvw,d = fu/(√3·βw·γM2), MPa (4.4).
    pub fn fvwd(&self, fu: f64, bw: f64) -> f64 {
        fu / (3f64.sqrt() * bw * self.gm2)
    }
}

/// The weld at one end of a member.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct WeldCheck {
    pub bar: usize,
    /// 0 its start, 1 its end.
    pub end: usize,
    /// What it is welded to: the other members' marks or the support.
    pub joint: String,
    /// The throat, mm.
    pub a: f64,
    /// fu of the weaker part, βw, fvw,d (MPa).
    pub fu: f64,
    pub beta_w: f64,
    pub fvwd: f64,
    /// The weld's length (straight sides), m.
    pub length: f64,
    /// Fw,Ed and Fw,Rd = fvw,d·a, kN/m.
    pub fw_ed: f64,
    pub fw_rd: f64,
    pub util: f64,
    pub combo: usize,
    /// The least throat that passes, mm (whole mm, ≥ a_min).
    pub a_need: f64,
    /// The throat for a weld as strong as the member's wall per unit
    /// length, t·fy/γM0 (7.3.1(4)), mm.
    pub a_full: f64,
    pub note: String,
}

/// The weld of one member's end, its forces in each ULS combination
/// given (combination index, forces). `fu`, `bw`: of the weaker part.
pub fn weld_end(
    n: &WeldNorm,
    s: &SectionData,
    fy: f64,
    fu: f64,
    bw: f64,
    a: f64,
    forces: &[(usize, Forces)],
) -> Option<WeldCheck> {
    let line = WeldLine::of(s)?;
    let fvwd = n.fvwd(fu, bw);
    let fw_rd = fvwd * a;
    let mut worst = (0.0f64, 0usize);
    for (c, f) in forces {
        let v = line.force(f);
        if v > worst.0 {
            worst = (v, *c);
        }
    }
    let a_need = (worst.0 / fvwd).ceil().max(n.a_min);
    let wall = s.tw * 1000.0 * fy / n.gm0;
    let a_full = (wall / fvwd * 10.0).ceil() / 10.0;
    let mut note = String::new();
    if a < n.a_min - 1e-9 {
        note = format!("a < {} mm (4.5.2(2))", n.a_min);
    }
    if s.tw < 0.0025 - 1e-9 {
        note = "stena < 2,5 mm (7.1.1(5))".into();
    }
    Some(WeldCheck {
        a,
        fu,
        beta_w: bw,
        fvwd,
        length: line.length(),
        fw_ed: worst.0,
        fw_rd,
        util: if fw_rd > 0.0 {
            worst.0 / fw_rd
        } else {
            f64::INFINITY
        },
        combo: worst.1,
        a_need,
        a_full,
        note,
        ..Default::default()
    })
}

// ------------------------------------------- a typed fillet weld

/// A fillet weld the designer types (BVK-PRO's "Posúdenie zvaru", here
/// by the norm): `count` equal welds of throat `a` and length `l`,
/// carrying a force along their axis and one across it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WeldJoint {
    /// The weaker part's grade and thickness, mm.
    pub grade: String,
    pub t: f64,
    /// The throat a and the length L of one weld, mm.
    pub a: f64,
    pub l: f64,
    /// Equal welds sharing the force.
    pub count: usize,
    /// The weld is full size over its whole length, its start and end
    /// included (4.5.1(1)): leff = L; else leff = L − 2·a.
    pub full_length: bool,
    /// The angle between the fusion faces (the plates), degrees.
    pub angle: f64,
    /// The joint's design force along the welds' axis and across it
    /// (parallel to one of the plates), kN.
    pub f_par: f64,
    pub f_perp: f64,
}

impl Default for WeldJoint {
    fn default() -> Self {
        Self {
            grade: "S235".into(),
            t: 10.0,
            a: 4.0,
            l: 100.0,
            count: 2,
            full_length: false,
            angle: 90.0,
            f_par: 0.0,
            f_perp: 0.0,
        }
    }
}

/// The typed fillet weld's check: the directional method (4.5.3.2,
/// (4.1)) with the simplified one (4.5.3.3) beside it. The force across
/// the weld parallel to one plate is split on the throat plane, which
/// halves the angle θ between the plates: σ⊥ = s·sin(θ/2),
/// τ⊥ = s·cos(θ/2) (at 90°: s/√2 each), s = F⊥/Aw; τ∥ = F∥/Aw.
pub fn weld_typed(w: &WeldJoint, tables: &[ParamTable]) -> BoltResult {
    let mut m = Miss::default();
    let mut out = BoltResult::default();
    let gm2 = m.v(tables, T_GAMMA, "gamma_M2", "value");
    let a_min = m.v(tables, T_WELD_RULES, "a_min", "value");
    let l_min_mm = m.v(tables, T_WELD_RULES, "l_min_mm", "value");
    let l_min_a = m.v(tables, T_WELD_RULES, "l_min_a", "value");
    let ang_min = m.v(tables, T_WELD_RULES, "fillet_angle_min", "value");
    let ang_max = m.v(tables, T_WELD_RULES, "fillet_angle_max", "value");
    let k_sigma = cell(tables, T_WELD_RULES, "sigma_perp_limit", "value")
        .and_then(|c| numbers(c).first().copied())
        .unwrap_or_else(|| {
            m.0.push(format!("{T_WELD_RULES}: sigma_perp_limit"));
            f64::NAN
        });
    let fu = strength(tables, &w.grade, w.t / 1000.0).map(|x| x.1);
    let bw = beta_w(tables, &w.grade);
    if fu.is_none() {
        m.0.push(format!("{T_STRENGTH}: {}", w.grade));
    }
    if bw.is_none() {
        m.0.push(format!("{T_WELD}: {}", w.grade));
    }
    if !m.0.is_empty() {
        out.missing = m.0;
        return out;
    }
    let (fu, bw) = (fu.unwrap_or(0.0), bw.unwrap_or(0.0));
    let rule = |out: &mut BoltResult, what: String, ed: String, rd: String, ok: bool| {
        if !ok {
            out.util = out.util.max(f64::INFINITY);
        }
        out.lines.push(BoltLine {
            what,
            ed,
            rd,
            util: f64::NAN,
            ok,
        });
    };
    let push = |out: &mut BoltResult, what: String, ed: String, rd: String, u: f64| {
        out.util = out.util.max(if u.is_finite() { u } else { f64::INFINITY });
        out.lines.push(BoltLine {
            what,
            ed,
            rd,
            util: u,
            ok: u <= 1.0 + 1e-9,
        });
    };
    let n = w.count.max(1) as f64;
    let leff = if w.full_length { w.l } else { w.l - 2.0 * w.a };
    rule(
        &mut out,
        "Účinná hrúbka a ≥ a,min (4.5.2(2))".into(),
        format!("{} mm", num(w.a, 1)),
        format!("≥ {} mm", num(a_min, 0)),
        w.a >= a_min - 1e-9,
    );
    let l_need = l_min_mm.max(l_min_a * w.a);
    rule(
        &mut out,
        if w.full_length {
            "Účinná dĺžka leff = L ≥ max(30 mm; 6·a) (4.5.1)".into()
        } else {
            "Účinná dĺžka leff = L − 2·a ≥ max(30 mm; 6·a) (4.5.1)".into()
        },
        format!("{} mm", num(leff, 1)),
        format!("≥ {} mm", num(l_need, 1)),
        leff >= l_need - 1e-9,
    );
    rule(
        &mut out,
        "Uhol tavných plôch kútového zvaru (4.3.2.1(1))".into(),
        format!("{}°", num(w.angle, 0)),
        format!("{}° – {}°", num(ang_min, 0), num(ang_max, 0)),
        w.angle >= ang_min - 1e-9 && w.angle <= ang_max + 1e-9,
    );
    if leff <= 0.0 {
        return out;
    }
    let aw = n * w.a * leff;
    let tau_par = w.f_par.abs() * 1000.0 / aw;
    let sv = w.f_perp.abs() * 1000.0 / aw;
    let half = (w.angle / 2.0).to_radians();
    let sigma = sv * half.sin();
    let tau_perp = sv * half.cos();
    let eq = (sigma * sigma + 3.0 * (tau_perp * tau_perp + tau_par * tau_par)).sqrt();
    let lim1 = fu / (bw * gm2);
    let lim2 = k_sigma * fu / gm2;
    let mpa = |v: f64| num(v, 1) + " MPa";
    out.info.push(format!(
        "Aw = {} × a {} × leff {} = {} mm²; fu = {} MPa, βw = {}, γM2 = {}.",
        w.count.max(1),
        num(w.a, 1),
        num(leff, 1),
        num(aw, 0),
        num(fu, 0),
        num(bw, 2),
        num(gm2, 2)
    ));
    out.info.push(format!(
        "Napätia v rovine účinnej hrúbky (obr. 4.5): sila naprieč s = F/Aw = {} MPa rozložená pod polovičným uhlom plechov {}°: σ kolmé = s·sin = {}, τ kolmé = s·cos = {} MPa; sila v smere zvarov τ rovnobežné = {} MPa.",
        num(sv, 1),
        num(w.angle / 2.0, 1),
        num(sigma, 1),
        num(tau_perp, 1),
        num(tau_par, 1)
    ));
    push(
        &mut out,
        "Smerová metóda: √(σ kolmé² + 3·(τ kolmé² + τ rovnobežné²)) ≤ fu/(βw·γM2) (4.5.3.2, 4.1)"
            .to_string(),
        mpa(eq),
        mpa(lim1),
        eq / lim1,
    );
    push(
        &mut out,
        format!("σ kolmé ≤ {}·fu/γM2 (4.1)", num(k_sigma, 1)),
        mpa(sigma),
        mpa(lim2),
        sigma / lim2,
    );
    // the simplified method for comparison: Fw,Ed per unit length
    let fvwd = fu / (3f64.sqrt() * bw * gm2);
    let fw_ed = (w.f_par.powi(2) + w.f_perp.powi(2)).sqrt() * 1000.0 / (n * leff);
    let fw_rd = fvwd * w.a;
    push(
        &mut out,
        format!(
            "Zjednodušená metóda: Fw,Ed ≤ fvw,d·a, fvw,d = {} (4.5.3.3)",
            mpa(fvwd)
        ),
        num(fw_ed, 1) + " N/mm",
        num(fw_rd, 1) + " N/mm",
        fw_ed / fw_rd,
    );
    // the simplified method suffices on its own (4.5.3.3(1)): the joint
    // holds when either method does
    let directional = out.lines[out.lines.len() - 3]
        .util
        .max(out.lines[out.lines.len() - 2].util);
    let simple = out.lines[out.lines.len() - 1].util;
    let rules_ok = out.lines[..out.lines.len() - 3].iter().all(|l| l.ok);
    out.util = if rules_ok {
        directional.min(simple)
    } else {
        f64::INFINITY
    };
    out
}

// ------------------------------------------------- base plate friction

/// The friction under a base plate (6.2.2(6)): Ff,Rd = Cf,d·Nc,Ed, kN;
/// none when the column pulls (Ff,Rd = 0).
pub fn friction(cf: f64, n_tension: f64) -> f64 {
    if n_tension >= 0.0 {
        0.0
    } else {
        cf * -n_tension
    }
}

// -------------------------------------------------------------- bolts

/// The holes of a bolted joint (tab. 3.4 note 1, 3.6.1(4)).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Holes {
    #[default]
    Normal,
    Oversized,
    /// Slotted with the slot across the force.
    SlottedAcross,
}

/// A bolted shear (and tension) joint the designer types: a plate of
/// thickness t with a grid of bolts, rows along the force.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct BoltJoint {
    /// "M16".
    pub size: String,
    /// "8.8".
    pub class: String,
    /// The plate's grade and thickness (the thinner part in bearing), mm.
    pub grade: String,
    pub t: f64,
    /// Bolts along the force (rows) and across it (columns).
    pub rows: usize,
    pub cols: usize,
    /// Shear planes through each bolt.
    pub planes: usize,
    /// The shear plane passes through the thread.
    pub thread: bool,
    /// Hole Ø d0, end and edge distances, pitches, mm.
    pub d0: f64,
    pub e1: f64,
    pub e2: f64,
    pub p1: f64,
    pub p2: f64,
    pub holes: Holes,
    /// A single lap joint with one row of bolts (3.6.1(10)).
    pub single_lap: bool,
    /// The steel is exposed to the weather (tab. 3.3 largest distances).
    pub exposed: bool,
    /// The joint's design shear and tension, kN (shared evenly, 3.12(3)).
    pub v_ed: f64,
    pub t_ed: f64,
    /// The plates clamped, for the bolt's length.
    pub length: BoltLength,
}

impl Default for BoltJoint {
    fn default() -> Self {
        Self {
            size: "M16".into(),
            class: "8.8".into(),
            grade: "S235".into(),
            t: 10.0,
            rows: 2,
            cols: 1,
            planes: 1,
            thread: true,
            d0: 18.0,
            e1: 40.0,
            e2: 30.0,
            p1: 60.0,
            p2: 60.0,
            holes: Holes::Normal,
            single_lap: false,
            exposed: true,
            v_ed: 0.0,
            t_ed: 0.0,
            length: BoltLength::default(),
        }
    }
}

/// One line of the bolts' check.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BoltLine {
    /// What is checked (Slovak, with the norm's place).
    pub what: String,
    /// Action and resistance, as text with units.
    pub ed: String,
    pub rd: String,
    /// Utilisation; NaN: a rule met or not (`ok`).
    pub util: f64,
    pub ok: bool,
}

/// The bolts' check: the lines, what the tables lack.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BoltResult {
    pub lines: Vec<BoltLine>,
    /// How the values were found, shown above the lines.
    pub info: Vec<String>,
    pub missing: Vec<String>,
    pub util: f64,
}

fn kn(v: f64) -> String {
    num(v, 2) + " kN"
}

pub fn num(v: f64, d: usize) -> String {
    format!("{v:.d$}").replace('.', ",")
}

/// An M12 or M14 bolt in a hole 2 mm larger (3.6.1(5)).
fn clearance_2mm(j: &BoltJoint, d: f64) -> bool {
    (j.size == "M12" || j.size == "M14") && j.d0 - d > 1.5
}

// ------------------------------------------------------- bolt length

/// Product dimensions of bolts, nuts and washers (ISO 261, 4032, 7089,
/// 4014/888), from the makers' published tables.
pub const T_BOLT_DIMS: &str = "stat_steel_bolt_dims";
/// The nominal lengths and the rules of a bolt's length.
pub const T_BOLT_LENGTHS: &str = "stat_steel_bolt_lengths";

/// The plates a bolt clamps, its washers and kind.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct BoltLength {
    /// The plates' thicknesses in order from the head, mm ("10 + 12").
    pub plates: String,
    /// Washers: 1 under the nut, 2 also under the head.
    pub washers: usize,
    pub preloaded: bool,
    /// A fit bolt (3.6.1(6)–(9)).
    pub fit: bool,
}

impl Default for BoltLength {
    fn default() -> Self {
        Self {
            plates: "10 + 10".into(),
            washers: 1,
            preloaded: false,
            fit: false,
        }
    }
}

/// The plates' thicknesses typed ("10 + 12", "10; 12"), mm.
pub fn plate_list(text: &str) -> Vec<f64> {
    text.split(['+', ';', ' ', '/'])
        .filter_map(|x| fireparams::number(x.trim()))
        .filter(|x| *x > 0.0)
        .collect()
}

/// The bolt's length: the shortest nominal length for the plates,
/// washers, nut and the end's protrusion, where its thread starts, the
/// thread in the grip and in each shear plane, and for a fit bolt
/// 3.6.1(7)(8).
pub fn bolt_length(j: &BoltJoint, tables: &[ParamTable]) -> BoltResult {
    let mut m = Miss::default();
    let mut out = BoltResult::default();
    let bl = &j.length;
    let pitch = m.v(tables, T_BOLT_DIMS, &j.size, "P");
    let nut = m.v(tables, T_BOLT_DIMS, &j.size, "m");
    let hw = m.v(tables, T_BOLT_DIMS, &j.size, "h_washer");
    let k_prot = m.v(tables, T_BOLT_LENGTHS, "protrusion_pitch", "value");
    let k_grip = m.v(
        tables,
        T_BOLT_LENGTHS,
        if bl.preloaded {
            "grip_threads_preloaded"
        } else {
            "grip_threads_plain"
        },
        "value",
    );
    let series: Vec<f64> = cell(tables, T_BOLT_LENGTHS, "series", "value")
        .map(numbers)
        .unwrap_or_default();
    if series.is_empty() {
        m.0.push(format!("{T_BOLT_LENGTHS}: series"));
    }
    let plates = plate_list(&bl.plates);
    if !m.0.is_empty() {
        out.missing = m.0;
        return out;
    }
    if plates.is_empty() {
        out.info.push("Zadajte hrúbky spájaných plechov.".into());
        return out;
    }
    let rule = |out: &mut BoltResult, what: String, ed: String, rd: String, ok: bool| {
        if !ok {
            out.util = f64::INFINITY;
        }
        out.lines.push(BoltLine {
            what,
            ed,
            rd,
            util: f64::NAN,
            ok,
        });
    };
    let mm = |x: f64| num(x, 1) + " mm";
    let washers = bl.washers.min(2);
    let head_w = if washers >= 2 { 1.0 } else { 0.0 };
    let sum_t: f64 = plates.iter().sum();
    let grip = sum_t + washers as f64 * hw;
    let l_min = grip + nut + k_prot * pitch;
    out.info.push(format!(
        "Zovretie Σt {} + podložky {} × {} = {}; matica m = {}, presah {} × P {}; teda l ≥ {}.",
        num(sum_t, 1),
        washers,
        num(hw, 1),
        mm(grip),
        num(nut, 1),
        num(k_prot, 0),
        num(pitch, 2),
        mm(l_min)
    ));
    let Some(l) = series.iter().copied().find(|x| *x >= l_min - 1e-9) else {
        rule(
            &mut out,
            "Menovitá dĺžka z radu ISO 4014 / ISO 888".into(),
            mm(l_min),
            format!("≤ {}", mm(series.last().copied().unwrap_or(0.0))),
            false,
        );
        return out;
    };
    let col = if l <= 125.0 {
        "b125"
    } else if l <= 200.0 {
        "b200"
    } else {
        "b_over"
    };
    let Some(b) = value(tables, T_BOLT_DIMS, &j.size, col) else {
        out.missing.push(format!("{T_BOLT_DIMS}: {} {col}", j.size));
        return out;
    };
    // the thread starts this far under the head (fully threaded when ≤ 0)
    let ls = (l - b).max(0.0);
    out.info.push(format!(
        "Navrhnutá skrutka {} × {} (ISO 4014): dĺžka závitu b = {}, driek bez závitu {}.",
        j.size,
        num(l, 0),
        mm(b),
        mm(ls)
    ));
    rule(
        &mut out,
        format!(
            "Presah za maticou ≥ {} stúpanie (EN 1090-2 8.2.2)",
            num(k_prot, 0)
        ),
        mm(l - grip - nut),
        format!("≥ {}", mm(k_prot * pitch)),
        l - grip - nut >= k_prot * pitch - 1e-9,
    );
    let in_grip = grip - ls;
    rule(
        &mut out,
        format!(
            "Závit v zovretí ≥ {} × P ({}, EN 1090-2 8.2.2)",
            num(k_grip, 0),
            if bl.preloaded {
                "predpätá"
            } else {
                "nepredpätá"
            }
        ),
        mm(in_grip),
        format!("≥ {}", mm(k_grip * pitch)),
        in_grip >= k_grip * pitch - 1e-9,
    );
    // the shear planes between the plates, from under the head
    let mut at = head_w * hw;
    let mut planes_in_thread = 0;
    for (i, t) in plates.iter().enumerate().take(plates.len() - 1) {
        at += t;
        let thread = at > ls + 1e-9;
        if thread {
            planes_in_thread += 1;
        }
        out.info.push(format!(
            "Strižná rovina {} ({} pod hlavou): {}.",
            i + 1,
            mm(at),
            if thread { "v závite" } else { "v drieku" }
        ));
    }
    if plates.len() - 1 != j.planes.max(1) {
        out.info.push(format!(
            "Pozor: {} plechy dávajú {} strižných rovín, v posúdení je zadaných {}.",
            plates.len(),
            plates.len() - 1,
            j.planes.max(1)
        ));
    }
    if planes_in_thread > 0 && !j.thread {
        rule(
            &mut out,
            "Strih v závite: posúdenie skrutky musí rátať so závitom v strižnej rovine".into(),
            "závit v rovine".into(),
            "posúdené v drieku".into(),
            false,
        );
    }
    if bl.fit {
        let div = value(tables, T_BOLT_LENGTHS, "fit_thread_divisor", "value").unwrap_or(3.0);
        rule(
            &mut out,
            "Lícovaná skrutka: závit nie v strižnej rovine (3.6.1(7))".into(),
            format!("{planes_in_thread} rovín v závite"),
            "0".into(),
            planes_in_thread == 0,
        );
        let last = plates[plates.len() - 1];
        let end = head_w * hw + sum_t;
        let start = end - last;
        let thread_len = (end - ls.max(start)).max(0.0);
        rule(
            &mut out,
            format!(
                "Lícovaná skrutka: závit v otlačovanej dĺžke ≤ t/{} (3.6.1(8))",
                num(div, 0)
            ),
            mm(thread_len),
            format!("≤ {}", mm(last / div)),
            thread_len <= last / div + 1e-9,
        );
    }
    out
}

/// The check of a typed bolted joint (concentric, shared evenly).
pub fn bolts(j: &BoltJoint, tables: &[ParamTable]) -> BoltResult {
    let mut m = Miss::default();
    let mut out = BoltResult::default();
    let gm2 = m.v(tables, T_GAMMA, "gamma_M2", "value");
    let fub = m.v(tables, T_BOLT, &j.class, "fub");
    let av_thread = m.v(tables, T_BOLT, &j.class, "alpha_v_thread");
    let av_shank = m.v(tables, T_BOLT_RES, "alpha_v_shank", "value");
    let k1_max = m.v(tables, T_BOLT_RES, "k1_max", "value");
    let k2 = m.v(tables, T_BOLT_RES, "k2", "value");
    let ct = m.v(tables, T_BOLT_RES, "combined_t_factor", "value");
    // d is the size's own number (M16: 16 mm) where the table leaves it out
    let d = value(tables, T_BOLT_SIZE, &j.size, "d")
        .or_else(|| {
            j.size
                .trim()
                .trim_start_matches(['M', 'm'])
                .replace(',', ".")
                .parse()
                .ok()
        })
        .unwrap_or_else(|| {
            m.0.push(format!("{T_BOLT_SIZE}: {} d", j.size));
            0.0
        });
    let a_s = value(tables, T_BOLT_SIZE, &j.size, "As");
    let (Some((_, fu)), true) = (
        strength(tables, &j.grade, j.t / 1000.0),
        tables.iter().any(|t| t.id == T_STRENGTH),
    ) else {
        m.0.push(format!("{T_STRENGTH}: {}", j.grade));
        out.missing = m.0;
        return out;
    };
    if !m.0.is_empty() {
        out.missing = m.0;
        return out;
    }
    let n = (j.rows * j.cols).max(1) as f64;
    let (rows, cols) = (j.rows.max(1), j.cols.max(1));
    let fv_ed = j.v_ed.abs() / n;
    let ft_ed = j.t_ed.abs() / n;
    let push = |out: &mut BoltResult, what: String, ed: String, rd: String, u: f64| {
        out.util = out.util.max(if u.is_finite() { u } else { 0.0 });
        out.lines.push(BoltLine {
            what,
            ed,
            rd,
            util: u,
            ok: u <= 1.0 + 1e-9,
        });
    };
    // ---- shear of the bolt (tab. 3.4), N
    let area = if j.thread {
        a_s
    } else {
        Some(std::f64::consts::PI * d * d / 4.0)
    };
    let mut fv_rd = None;
    if let Some(a) = area {
        let av = if j.thread { av_thread } else { av_shank };
        let mut v = av * fub * a / gm2 / 1000.0 * j.planes.max(1) as f64;
        let mut how = format!(
            "αv = {} · fub {} MPa · A {} mm² / γM2 × {} rovín",
            num(av, 1),
            num(fub, 0),
            num(a, 1),
            j.planes.max(1)
        );
        // 3.8 long joints
        let lj = (rows - 1) as f64 * j.p1;
        let lim = numbers(cell(tables, T_BOLT_RES, "long_joint_limit", "value").unwrap_or(""))
            .first()
            .copied();
        let lfmin = value(tables, T_BOLT_RES, "long_joint_min", "value");
        if let (Some(lim), Some(lfmin)) = (lim, lfmin) {
            if lj > lim * d {
                // (3.5)
                let b = (1.0 - (lj - lim * d) / (200.0 * d)).clamp(lfmin, 1.0);
                v *= b;
                how.push_str(&format!(", dlhý spoj βLf = {} (3.8)", num(b, 3)));
            }
        }
        // 3.6.1(5): M12/M14 in 2 mm clearance holes, × 0,85 for the
        // classes the clause names
        if clearance_2mm(j, d) && ["4.8", "5.8", "6.8", "8.8", "10.9"].contains(&j.class.as_str()) {
            if let Some(k) = value(tables, T_BOLT_RES, "m12_m14_2mm", "value") {
                v *= k;
                how.push_str(&format!(", × {} (3.6.1(5))", num(k, 2)));
            }
        }
        fv_rd = Some(v);
        push(
            &mut out,
            format!("Strih skrutky Fv,Rd (tab. 3.4): {how}"),
            kn(fv_ed),
            kn(v),
            fv_ed / v,
        );
    } else {
        out.missing
            .push(format!("{T_BOLT_SIZE}: {} As (strih v závite)", j.size));
    }
    // ---- bearing (tab. 3.4), each bolt by its place
    let factor = match j.holes {
        Holes::Normal => 1.0,
        Holes::Oversized => {
            value(tables, T_BOLT_RES, "bearing_oversized", "value").unwrap_or(f64::NAN)
        }
        Holes::SlottedAcross => {
            value(tables, T_BOLT_RES, "bearing_slotted_perp", "value").unwrap_or(f64::NAN)
        }
    };
    let ab_lim = (fub / fu).min(1.0);
    let mut fb_each = vec![];
    for r in 0..rows {
        for c in 0..cols {
            let ad = if r == 0 {
                j.e1 / (3.0 * j.d0)
            } else {
                j.p1 / (3.0 * j.d0) - 0.25
            };
            let edge = c == 0 || c + 1 == cols;
            // AC:2009 (STN EN 1993-1-8/AC, zmena 3.6.1): an edge bolt also
            // takes 1,4·p2/d0 − 1,7 where there is a p2 (more than one column)
            let k1 = if edge {
                let e = 2.8 * j.e2 / j.d0 - 1.7;
                if cols > 1 {
                    e.min(1.4 * j.p2 / j.d0 - 1.7)
                } else {
                    e
                }
            } else {
                1.4 * j.p2 / j.d0 - 1.7
            }
            .min(k1_max);
            let ab = ad.min(ab_lim);
            let mut fb = (k1 * ab * fu * d * j.t / gm2 / 1000.0).max(0.0) * factor;
            if j.single_lap && rows == 1 {
                // (3.2)
                fb = fb.min(1.5 * fu * d * j.t / gm2 / 1000.0);
            }
            fb_each.push((r, c, k1, ab, fb));
        }
    }
    let fb_min = fb_each.iter().map(|x| x.4).fold(f64::INFINITY, f64::min);
    let corner = fb_each
        .iter()
        .min_by(|a, b| a.4.partial_cmp(&b.4).unwrap_or(std::cmp::Ordering::Equal))
        .copied()
        .unwrap_or_default();
    push(
        &mut out,
        format!(
            "Otlačenie Fb,Rd = k1·αb·fu·d·t/γM2 (tab. 3.4), rozhodujúca skrutka: k1 = {}, αb = {}, fu = {} MPa",
            num(corner.2, 2),
            num(corner.3, 2),
            num(fu, 0)
        ),
        kn(fv_ed),
        kn(fb_min),
        fv_ed / fb_min,
    );
    // 3.6.1(5) as the corrigendum (STN EN 1993-1-8/AC) words it: in 2 mm
    // clearance holes the group's bearing no more than its bolt shear
    if let (true, Some(fv)) = (clearance_2mm(j, d), fv_rd) {
        let sum_fb: f64 = fb_each.iter().map(|x| x.4).sum();
        let sum_fv = n * fv;
        out.lines.push(BoltLine {
            what:
                "M12/M14 v otvoroch s vôľou 2 mm: otlačenie skupiny ≤ strih skupiny (3.6.1(5), AC)"
                    .into(),
            ed: kn(sum_fb),
            rd: format!("≤ {}", kn(sum_fv)),
            util: f64::NAN,
            ok: sum_fb <= sum_fv + 1e-9,
        });
        if sum_fb > sum_fv + 1e-9 {
            out.util = f64::INFINITY;
        }
    }
    // 3.7 group
    if let Some(fv) = fv_rd {
        let sum_fb: f64 = fb_each.iter().map(|x| x.4).sum();
        let group = if fb_each.iter().all(|x| fv >= x.4) {
            sum_fb
        } else {
            n * fv.min(fb_min)
        };
        push(
            &mut out,
            "Skupina skrutiek (3.7)".into(),
            kn(j.v_ed.abs()),
            kn(group),
            j.v_ed.abs() / group,
        );
    }
    // ---- tension, combined
    if j.t_ed.abs() > 0.0 {
        if let Some(a) = a_s {
            let ft_rd = k2 * fub * a / gm2 / 1000.0;
            push(
                &mut out,
                format!("Ťah Ft,Rd = k2·fub·As/γM2 (tab. 3.4), k2 = {}", num(k2, 2)),
                kn(ft_ed),
                kn(ft_rd),
                ft_ed / ft_rd,
            );
            if let Some(fv) = fv_rd {
                let u = fv_ed / fv + ft_ed / (ct * ft_rd);
                push(
                    &mut out,
                    format!(
                        "Strih + ťah Fv,Ed/Fv,Rd + Ft,Ed/({}·Ft,Rd) ≤ 1 (tab. 3.4)",
                        num(ct, 1)
                    ),
                    num(u, 2),
                    "1,00".into(),
                    u,
                );
            }
            match value(tables, T_BOLT_SIZE, &j.size, "dm") {
                Some(dm) => {
                    let bp = 0.6 * std::f64::consts::PI * dm * j.t * fu / gm2 / 1000.0;
                    push(
                        &mut out,
                        "Pretlačenie Bp,Rd = 0,6·π·dm·tp·fu/γM2 (tab. 3.4)".into(),
                        kn(ft_ed),
                        kn(bp),
                        ft_ed / bp,
                    );
                }
                None => out
                    .missing
                    .push(format!("{T_BOLT_SIZE}: {} dm (pretlačenie)", j.size)),
            }
        } else {
            out.missing
                .push(format!("{T_BOLT_SIZE}: {} As (ťah)", j.size));
        }
    }
    // ---- tab. 3.3 distances
    let t = j.t;
    let max_col = if j.exposed {
        "max_exposed"
    } else {
        "max_not_exposed"
    };
    let rule = |out: &mut BoltResult, key: &str, what: &str, v: f64, used: bool| {
        if !used {
            return;
        }
        let min = cell(tables, T_SPACING, key, "min")
            .and_then(|c| numbers(c).first().copied())
            .map(|k| k * j.d0);
        let max = cell(tables, T_SPACING, key, max_col).and_then(|c| {
            let ns = numbers(c);
            if c.contains("min(") && ns.len() >= 2 {
                Some((ns[0] * t).min(ns[1]))
            } else if c.contains("max(") && ns.len() >= 2 {
                Some((ns[0] * t).max(ns[1]))
            } else if c.contains('+') && ns.len() >= 2 {
                Some(ns[0] * t + ns[1])
            } else {
                None
            }
        });
        let ok = min.is_none_or(|m| v >= m - 1e-9) && max.is_none_or(|m| v <= m + 1e-9);
        let rd = match (min, max) {
            (Some(a), Some(b)) => format!("{} – {} mm", num(a, 1), num(b, 1)),
            (Some(a), None) => format!("≥ {} mm", num(a, 1)),
            (None, Some(b)) => format!("≤ {} mm", num(b, 1)),
            (None, None) => "—".into(),
        };
        out.lines.push(BoltLine {
            what: format!("{what} (tab. 3.3)"),
            ed: format!("{} mm", num(v, 1)),
            rd,
            util: f64::NAN,
            ok,
        });
        if !ok {
            out.util = out.util.max(1.0 + 1e-6);
        }
    };
    rule(&mut out, "e1", "Koncová vzdialenosť e1", j.e1, true);
    rule(&mut out, "e2", "Okrajová vzdialenosť e2", j.e2, true);
    rule(&mut out, "p1", "Rozstup p1", j.p1, rows > 1);
    rule(&mut out, "p2", "Rozstup p2", j.p2, cols > 1);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tables() -> Vec<ParamTable> {
        fireparams::parse(
            "#table stat_steel_gamma\n#columns key\tvalue\ttext\ngamma_M0\t1,00\t\ngamma_M2\t1,25\t\n\
             #table stat_steel_strength\n#columns key\tfy_40\tfu_40\tfy_80\tfu_80\ttext\nS235\t235\t360\t215\t360\t\n\
             #table stat_steel_weld\n#columns key\tbeta_w\ttext\nS235\t0,80\t\n\
             #table stat_steel_weld_rules\n#columns key\tvalue\ttext\na_min\t3\t\nl_min_mm\t30\t\nl_min_a\t6\t\nfillet_angle_min\t60\t\nfillet_angle_max\t120\t\nsigma_perp_limit\t0,9·fu/γM2\t\n\
             #table stat_steel_bolt\n#columns key\tfyb\tfub\talpha_v_thread\ttext\n8.8\t640\t800\t0,6\t\n\
             #table stat_steel_bolt_size\n#columns key\td\tAs\tdm\ttext\nM16\t16\t\t\t\n\
             #table stat_steel_bolt_spacing\n#columns key\tmin\tmax_exposed\tmax_not_exposed\tmax_weathering\ttext\n\
             e1\t1,2·d0\t4·t + 40\t\tmax(8·t; 125)\t\ne2\t1,2·d0\t4·t + 40\t\t\t\n\
             p1\t2,2·d0\tmin(14·t; 200)\tmin(14·t; 200)\t\t\np2\t2,4·d0\tmin(14·t; 200)\t\t\t\n\
             #table stat_steel_bolt_res\n#columns key\tvalue\ttext\nalpha_v_shank\t0,6\t\nk1_max\t2,5\t\nk2\t0,9\t\n\
             combined_t_factor\t1,4\t\nlong_joint_limit\t15·d\t\nlong_joint_min\t0,75\t\n",
        )
    }

    #[test]
    fn numbers_in_formula_cells() {
        assert_eq!(numbers("min(14·t; 200)"), vec![14.0, 200.0]);
        assert_eq!(numbers("4·t + 40"), vec![4.0, 40.0]);
        assert_eq!(numbers("1,2·d0"), vec![1.2, 0.0]);
        assert_eq!(numbers("max(8·t; 125)"), vec![8.0, 125.0]);
    }

    /// A pure axial force on an RHS 80×60×3: N/L over the straight sides.
    #[test]
    fn weld_of_an_axial_force() {
        let s = creabim_core::framing::steel_sections()
            .into_iter()
            .find(|s| s.name.contains("80x60x3") || s.name.contains("80×60×3"))
            .expect("RHS 80×60×3 in the catalogue");
        let line = WeldLine::of(&s).unwrap();
        // ro = 2t = 6 mm: sides 68 and 48 mm
        assert!((line.length() - 2.0 * (0.068 + 0.048)).abs() < 1e-9);
        let f = Forces {
            n: 23.2,
            ..Default::default()
        };
        assert!((line.force(&f) - 23.2 / 0.232).abs() < 1e-6);
        let n = WeldNorm::of(&tables()).unwrap();
        // fvw,d = 360/(√3·0,8·1,25) = 207,8 MPa
        assert!((n.fvwd(360.0, 0.8) - 207.846).abs() < 0.01);
        let w = weld_end(&n, &s, 235.0, 360.0, 0.8, 3.0, &[(0, f)]).unwrap();
        // 100 kN/m against 623,5 kN/m
        assert!((w.util - 100.0 / 623.54).abs() < 1e-3);
        assert_eq!(w.a_need, 3.0);
        // t·fy/γM0 = 3·235 = 705 kN/m → a = 705/207,85 = 3,4 mm
        assert!((w.a_full - 3.4).abs() < 1e-9);
    }

    fn dims() -> Vec<ParamTable> {
        let mut t = tables();
        t.extend(fireparams::parse(
            "#table stat_steel_bolt_dims\n#columns key\tP\tm\th_washer\tb125\tb200\tb_over\ttext\n\
             M16\t2\t14,8\t3\t38\t44\t57\t\nM12\t1,75\t10,8\t2,5\t30\t36\t\t\n\
             #table stat_steel_bolt_lengths\n#columns key\tvalue\ttext\n\
             series\t12; 16; 20; 25; 30; 35; 40; 45; 50; 55; 60; 65; 70; 80; 90; 100; 110; 120; 130; 140; 150; 160\t\n\
             protrusion_pitch\t1\t\ngrip_threads_plain\t1\t\ngrip_threads_preloaded\t4\t\nfit_thread_divisor\t3\t\n",
        ));
        t
    }

    /// M16 through 10 + 10 with one washer: l ≥ 20 + 3 + 14,8 + 2 =
    /// 39,8 → 40, b = 38: the thread starts 2 mm under the head, the
    /// shear plane at 10 mm lies in the thread.
    #[test]
    fn bolt_length_m16() {
        let j = BoltJoint::default();
        let r = bolt_length(&j, &dims());
        assert!(r.missing.is_empty(), "{:?}", r.missing);
        assert!(
            r.info.iter().any(|i| i.contains("M16 × 40")),
            "{:?}",
            r.info
        );
        assert!(r.info.iter().any(|i| i.contains("v závite")));
        assert!(r.lines.iter().all(|l| l.ok), "{:?}", r.lines);
        // assessed in the shank while the plane is in the thread: fails
        let r = bolt_length(
            &BoltJoint {
                thread: false,
                ..j.clone()
            },
            &dims(),
        );
        assert!(r.util.is_infinite());
        // thick plates 40 + 40, 2 washers: l ≥ 80 + 6 + 14,8 + 2 = 102,8
        // → 110, b 38: shank 72, plane at 3 + 40 = 43 in the shank
        let thick = BoltJoint {
            thread: false,
            length: BoltLength {
                plates: "40 + 40".into(),
                washers: 2,
                ..Default::default()
            },
            ..j.clone()
        };
        let r = bolt_length(&thick, &dims());
        assert!(
            r.info.iter().any(|i| i.contains("M16 × 110")),
            "{:?}",
            r.info
        );
        assert!(r.info.iter().any(|i| i.contains("v drieku")));
        // thread in grip 86 − 72 = 14 ≥ 2; preloaded needs 8: ok
        assert!(r.lines.iter().all(|l| l.ok), "{:?}", r.lines);
        // a fit bolt through 40 + 20: l ≥ 66 + 14,8 + 2 → 90, shank 52;
        // thread in the last plate 3 + 60 − 52 = 11 > 20/3
        let fit = BoltJoint {
            length: BoltLength {
                fit: true,
                plates: "40 + 20".into(),
                ..thick.length.clone()
            },
            ..thick
        };
        let r = bolt_length(&fit, &dims());
        assert!(
            r.lines.iter().any(|l| l.what.contains("3.6.1(8)") && !l.ok),
            "{:?}",
            r.lines
        );
    }

    /// AC 3.6.1(5): M12 in a 14 mm hole, bearing of the group above its
    /// shear fails.
    #[test]
    fn m12_in_2mm_holes() {
        let j = BoltJoint {
            size: "M12".into(),
            thread: false,
            d0: 14.0,
            t: 20.0,
            e1: 60.0,
            p1: 80.0,
            v_ed: 10.0,
            ..Default::default()
        };
        let r = bolts(&j, &tables());
        let l = r
            .lines
            .iter()
            .find(|l| l.what.contains("3.6.1(5)"))
            .unwrap();
        assert!(!l.ok, "{:?}", l);
    }

    /// AC:2009: an edge bolt of two columns close together takes
    /// k1 = min(2,8·e2/d0 − 1,7; 1,4·p2/d0 − 1,7; 2,5) = 1,4·40/18 − 1,7.
    #[test]
    fn edge_bolt_k1_by_the_corrigendum() {
        let j = BoltJoint {
            thread: false,
            rows: 1,
            cols: 2,
            e2: 30.0,
            p2: 40.0,
            v_ed: 20.0,
            ..Default::default()
        };
        let r = bolts(&j, &tables());
        assert!(r.missing.is_empty(), "{:?}", r.missing);
        let k1 = 1.4 * 40.0 / 18.0 - 1.7;
        assert!(
            r.lines
                .iter()
                .any(|l| l.what.contains(&format!("k1 = {}", num(k1, 2)))),
            "{:?}",
            r.lines
        );
    }

    /// A shear plane through the shank needs no As; bearing of an end
    /// bolt: k1 = min(2,8·30/18 − 1,7; 2,5) = 2,5, αb = 40/54 = 0,741.
    #[test]
    fn bolts_in_shear() {
        let j = BoltJoint {
            thread: false,
            rows: 2,
            cols: 1,
            v_ed: 60.0,
            ..Default::default()
        };
        let r = bolts(&j, &tables());
        assert!(r.missing.is_empty(), "{:?}", r.missing);
        // Fv,Rd = 0,6·800·201,06/1,25 = 77,21 kN
        let fv = 0.6 * 800.0 * std::f64::consts::PI * 64.0 / 1.25 / 1000.0;
        assert!((r.lines[0].util - 30.0 / fv).abs() < 1e-9);
        // Fb,Rd end bolt = 2,5·0,7407·360·16·10/1,25/1000 = 85,33 kN
        let fb = 2.5 * (40.0 / 54.0) * 360.0 * 16.0 * 10.0 / 1.25 / 1000.0;
        assert!((r.lines[1].util - 30.0 / fb).abs() < 1e-9);
        // e1 40 ≥ 1,2·18 = 21,6 and ≤ 4·10 + 40 = 80
        let e1 = r
            .lines
            .iter()
            .find(|l| l.what.starts_with("Koncová"))
            .unwrap();
        assert!(e1.ok && e1.rd == "21,6 – 80,0 mm", "{}", e1.rd);
        // the thread in the shear plane waits for As
        let r = bolts(&BoltJoint { thread: true, ..j }, &tables());
        assert!(r.missing.iter().any(|m| m.contains("As")));
    }

    /// The typed fillet weld: 2 × a 4 × L 100 (leff 92), S235, 50 kN
    /// across at 90°: σ⊥ = τ⊥ = s/√2 (4.5.3.2), the simplified method
    /// beside it.
    #[test]
    fn a_typed_weld_by_both_methods() {
        let w = WeldJoint {
            f_perp: 50.0,
            ..Default::default()
        };
        let r = weld_typed(&w, &tables());
        assert!(r.missing.is_empty(), "{:?}", r.missing);
        let s = 50_000.0 / (2.0 * 4.0 * 92.0);
        let sig = s / 2f64.sqrt();
        let eq = (4.0 * sig * sig).sqrt();
        let u_dir = eq / (360.0 / (0.8 * 1.25));
        let u_simple = (50_000.0 / 184.0) / (360.0 / (3f64.sqrt() * 0.8 * 1.25) * 4.0);
        assert!((r.util - u_dir.min(u_simple)).abs() < 1e-9, "{}", r.util);
        assert!(r.lines.iter().all(|l| l.ok));
        // a weld too short to count (4.5.1(2)) fails whatever the force
        let short = WeldJoint { l: 30.0, ..w };
        assert!(weld_typed(&short, &tables()).util.is_infinite());
    }
}
