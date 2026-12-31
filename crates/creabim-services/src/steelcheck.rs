//! The check of steel members by STN EN 1993-1-1:2024 (George
//! 2026-12-08: "viem, či navrhnuté prvky vyhovujú zaťaženiu, alebo môžu
//! byť menšieho profilu, alebo musia byť väčšieho profilu?"): the
//! section's class (7.5, tab. 7.3), its resistance (8.2: tension,
//! compression, shear with torsion, bending with the axial force about
//! both axes, 8.2.9.1(6) and (9), class 3 elastically 8.2.9.2), the
//! member's flexural buckling (8.3.1) and bending with compression
//! (8.3.3, tab. 8.7–8.9; hollow sections need no lateral–torsional check,
//! 8.3.2.1(2)), and the lightest section of the catalogue that passes.
//!
//! Closed hollow sections (jäkly) and round bars; rolled I and H
//! sections (IPE, HEA, HEB) with the outstand flanges of tab. 7.4 and
//! lateral–torsional buckling by the simplified method of 8.3.2.4 (the
//! equivalent compressed flange, no Mcr needed: George 2026-12-20 "sprav
//! to s tým čo máme"); channels (UPN) without lateral–torsional buckling
//! only where their compressed flange is held (8.3.2.1(2), the designer's
//! word), the norm gives no Mcr for them; angles in tension only (tab.
//! 7.5; a pressed angle buckles about its principal axis v, whose
//! inertia the catalogue lacks).
//!
//! Every value of the norm comes from the project's tables (private,
//! user licensed, pbs/statika-parametre.tsv); the formulas are the
//! norm's, written out here.

use crate::frame3d::Forces;
use crate::statics::value;
use creabim_core::fireparams::{self, ParamTable};
use creabim_core::framing::{SectionData, Shape};

/// γM0, γM1, γM2 (8.1).
pub const T_GAMMA: &str = "stat_steel_gamma";
/// fy, fu by the grade and the thickness (5.2.1, tab. 5.1).
pub const T_STRENGTH: &str = "stat_steel_strength";
/// The limits of the classes of internal compression parts (tab. 7.3).
pub const T_CLASS: &str = "stat_steel_class";
/// The imperfection factor α of the buckling curves (tab. 8.2).
pub const T_IMPERF: &str = "stat_steel_imperfection";
/// The choice of the buckling curve (tab. 8.3).
pub const T_CURVE: &str = "stat_steel_curve";
/// The global analysis' limits, the sway imperfection, ηV, η… (7.2.1,
/// 7.3.2, 8.2.6, 8.2.8, 8.3.1.1).
pub const T_ANALYSIS: &str = "stat_steel_analysis";

pub const TABLES: [&str; 6] = [T_GAMMA, T_STRENGTH, T_CLASS, T_IMPERF, T_CURVE, T_ANALYSIS];

/// The tables to fill, every value empty (doplní sa z normy).
pub fn templates() -> Vec<ParamTable> {
    let mk = |id: &str, norm: &str, cols: &[&str], keys: &[&str]| ParamTable {
        id: id.into(),
        norm: norm.into(),
        edition: String::new(),
        columns: cols.iter().map(|c| c.to_string()).collect(),
        rows: keys
            .iter()
            .map(|k| {
                let mut r = vec![String::new(); cols.len()];
                r[0] = k.to_string();
                r
            })
            .collect(),
        changed: vec![],
    };
    vec![
        mk(
            T_GAMMA,
            "STN EN 1993-1-1, 8.1",
            &["key", "value", "text"],
            &["gamma_M0", "gamma_M1", "gamma_M2", "gamma_M5"],
        ),
        mk(
            T_STRENGTH,
            "STN EN 1993-1-1, 5.2.1, tab. 5.1",
            &["key", "fy_40", "fu_40", "fy_80", "fu_80", "text"],
            &["S235", "S275", "S355", "S420", "S460"],
        ),
        mk(
            T_CLASS,
            "STN EN 1993-1-1, 7.5.2, tab. 7.3, 7.4, 7.5",
            &["key", "class1", "class2", "class3", "text"],
            &[
                "bend",
                "compr",
                "mn_a",
                "mn_a_div",
                "mn_b",
                "psi_num",
                "psi_p0",
                "psi_p1",
                "psi_p2",
                "psi_m",
                "outstand",
                "angle_h_t",
                "angle_bh_2t",
            ],
        ),
        mk(
            T_IMPERF,
            "STN EN 1993-1-1, 8.3.1.3, tab. 8.2",
            &["key", "alpha", "text"],
            &["a0", "a", "b", "c", "d"],
        ),
        mk(
            T_CURVE,
            "STN EN 1993-1-1, 8.3.1.3, tab. 8.3",
            &["key", "y_low", "z_low", "y_high", "z_high", "text"],
            &[
                "hollow_hot",
                "hollow_cold",
                "u_t_solid",
                "i_rolled_hb12_tf40",
                "i_rolled_tf100",
                "l_rolled",
                "ltb_flange_rolled",
            ],
        ),
        mk(
            T_ANALYSIS,
            "STN EN 1993-1-1, 7.2.1, 7.3.2, 8.2.6, 8.2.8, 8.3.1.1",
            &["key", "value", "text"],
            &[
                "k0",
                "alpha_sw",
                "phi0_el",
                "phi0_pl",
                "fh_ratio",
                "ksw_min",
                "eta_v",
                "eta_shear",
                "shear_web",
                "lambda0",
                "ncr_ratio",
            ],
        ),
    ]
}

/// The norm's values for the check.
#[derive(Clone, Debug, PartialEq)]
pub struct Norm {
    pub gm0: f64,
    pub gm1: f64,
    /// tab. 7.3: bending, compression (class 1, 2, 3).
    bend: [f64; 3],
    compr: [f64; 3],
    /// αc rows: numerator (cl. 1, 2), its αc factor, the αc ≤ 0,5 one.
    mn_a: [f64; 2],
    mn_a_div: [f64; 2],
    mn_b: [f64; 2],
    /// Class 3 by ψ: num/(p0 + p1ψ + p2ψ²), m(1 − ψ).
    psi: [f64; 5],
    /// tab. 7.4: a rolled outstand flange wholly pressed (class 1, 2, 3);
    /// none: the project's tables are older, I and U wait.
    outstand: Option<[f64; 3]>,
    /// tab. 7.5: an angle's class 3, h/t and (b + h)/2t.
    angle: Option<[f64; 2]>,
    pub k0: f64,
    pub alpha_sw: f64,
    pub phi0_pl: f64,
    pub phi0_el: f64,
    pub fh_ratio: f64,
    pub ksw_min: f64,
    eta_v: f64,
    eta_shear: f64,
    shear_web: f64,
    lambda0: f64,
    ncr_ratio: f64,
    tables: Vec<ParamTable>,
}

impl Norm {
    /// From the tables; else what is missing.
    pub fn of(tables: &[ParamTable]) -> Result<Norm, Vec<String>> {
        let mut miss = vec![];
        let mut v = |id: &str, key: &str, col: &str| -> f64 {
            match value(tables, id, key, col) {
                Some(x) => x,
                None => {
                    let s = format!("{id}: {key}");
                    if !miss.contains(&s) {
                        miss.push(s);
                    }
                    f64::NAN
                }
            }
        };
        let row3 = |v: &mut dyn FnMut(&str, &str, &str) -> f64, key: &str| {
            [
                v(T_CLASS, key, "class1"),
                v(T_CLASS, key, "class2"),
                v(T_CLASS, key, "class3"),
            ]
        };
        let row2 = |v: &mut dyn FnMut(&str, &str, &str) -> f64, key: &str| {
            [v(T_CLASS, key, "class1"), v(T_CLASS, key, "class2")]
        };
        let bend = row3(&mut v, "bend");
        let compr = row3(&mut v, "compr");
        let mn_a = row2(&mut v, "mn_a");
        let mn_a_div = row2(&mut v, "mn_a_div");
        let mn_b = row2(&mut v, "mn_b");
        let psi = [
            v(T_CLASS, "psi_num", "class3"),
            v(T_CLASS, "psi_p0", "class3"),
            v(T_CLASS, "psi_p1", "class3"),
            v(T_CLASS, "psi_p2", "class3"),
            v(T_CLASS, "psi_m", "class3"),
        ];
        let opt = |key: &str, col: &str| value(tables, T_CLASS, key, col);
        let outstand = match (
            opt("outstand", "class1"),
            opt("outstand", "class2"),
            opt("outstand", "class3"),
        ) {
            (Some(a), Some(b), Some(c)) => Some([a, b, c]),
            _ => None,
        };
        let angle = opt("angle_h_t", "class3")
            .zip(opt("angle_bh_2t", "class3"))
            .map(|(a, b)| [a, b]);
        let a = |v: &mut dyn FnMut(&str, &str, &str) -> f64, k: &str| v(T_ANALYSIS, k, "value");
        let n = Norm {
            gm0: v(T_GAMMA, "gamma_M0", "value"),
            gm1: v(T_GAMMA, "gamma_M1", "value"),
            bend,
            compr,
            mn_a,
            mn_a_div,
            mn_b,
            psi,
            outstand,
            angle,
            k0: a(&mut v, "k0"),
            alpha_sw: a(&mut v, "alpha_sw"),
            phi0_pl: a(&mut v, "phi0_pl"),
            phi0_el: a(&mut v, "phi0_el"),
            fh_ratio: a(&mut v, "fh_ratio"),
            ksw_min: a(&mut v, "ksw_min"),
            eta_v: a(&mut v, "eta_v"),
            eta_shear: a(&mut v, "eta_shear"),
            shear_web: a(&mut v, "shear_web"),
            lambda0: a(&mut v, "lambda0"),
            ncr_ratio: a(&mut v, "ncr_ratio"),
            tables: tables
                .iter()
                .filter(|t| [T_STRENGTH, T_IMPERF, T_CURVE].contains(&t.id.as_str()))
                .cloned()
                .collect(),
        };
        for id in [T_STRENGTH, T_IMPERF, T_CURVE] {
            if !tables.iter().any(|t| t.id == id) {
                miss.push(id.to_string());
            }
        }
        if miss.is_empty() {
            Ok(n)
        } else {
            Err(miss)
        }
    }

    /// fy, fu of a grade ("S235", "S235JRH"…) at the thickness t, MPa.
    pub fn strength(&self, grade: &str, t: f64) -> Option<(f64, f64)> {
        let g: String = grade.trim().chars().take(4).collect();
        let col = if t <= 0.040 { "40" } else { "80" };
        let fy = value(&self.tables, T_STRENGTH, &g, &format!("fy_{col}"))?;
        let fu = value(&self.tables, T_STRENGTH, &g, &format!("fu_{col}"))?;
        Some((fy, fu))
    }

    /// The buckling curve's α for a section kind (a tab. 8.3 key), axis
    /// y or z, the grade's fy.
    pub fn alpha(&self, key: &str, z: bool, fy: f64) -> Option<(String, f64)> {
        let t = self.tables.iter().find(|t| t.id == T_CURVE)?;
        // S235–S420 / S460–S700
        let col = match (z, fy > 420.0) {
            (false, false) => "y_low",
            (true, false) => "z_low",
            (false, true) => "y_high",
            (true, true) => "z_high",
        };
        let curve = t.cell(key, col).trim().to_string();
        if curve.is_empty() {
            return None;
        }
        let a = value(&self.tables, T_IMPERF, &curve, "alpha")?;
        Some((curve, a))
    }
}

/// The material of a member: fy, MPa → kN/m², ε, E kN/m².
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Steel {
    pub fy: f64,
    pub eps: f64,
    pub e: f64,
}

impl Steel {
    /// fy MPa, E MPa.
    pub fn new(fy: f64, e: f64) -> Self {
        Self {
            fy: fy * 1000.0,
            // (5.1)
            eps: (235.0 / fy).sqrt(),
            e: e * 1000.0,
        }
    }
}

/// What a section can be checked as.
pub fn checkable(s: &SectionData) -> bool {
    matches!(
        s.shape,
        Shape::Hollow | Shape::Bar | Shape::I | Shape::U | Shape::L
    )
}

/// The torsion constant It of a section, m⁴: the maker's, else from the
/// walls (closed: Bredt; thin open walls Σ b·t³/3; a round bar π·d⁴/32).
pub fn torsion_constant(s: &SectionData) -> f64 {
    if let Some(it) = creabim_core::steeltables::torsion_constant(&s.name) {
        return it;
    }
    match s.shape {
        Shape::Hollow => {
            let t = s.tw;
            let am = (s.h - t) * (s.b - t);
            let p = 2.0 * ((s.h - t) + (s.b - t));
            4.0 * am * am * t / p
        }
        Shape::I | Shape::U => (2.0 * s.b * s.tf.powi(3) + (s.h - 2.0 * s.tf) * s.tw.powi(3)) / 3.0,
        Shape::L => (s.h + s.b - s.tw) * s.tw.powi(3) / 3.0,
        Shape::Bar => std::f64::consts::PI * s.b.powi(4) / 32.0,
        Shape::Timber => {
            let (a, b) = (s.h.max(s.b), s.h.min(s.b));
            a * b.powi(3) / 3.0 * (1.0 - 0.63 * b / a)
        }
    }
}

/// The web's depth between the flanges hw and the flat part c of an I
/// or U web (tab. 7.3: rolled, c = h − 2tf − 2r), m.
fn web(s: &SectionData) -> (f64, f64) {
    let hw = s.h - 2.0 * s.tf;
    (hw, hw - 2.0 * s.r)
}

/// The flat outstand c of a rolled I or U flange (tab. 7.4: from the
/// root radius to the tip), m.
fn outstand(s: &SectionData) -> f64 {
    match s.shape {
        Shape::I => (s.b - s.tw - 2.0 * s.r) / 2.0,
        _ => s.b - s.tw - s.r,
    }
}

/// The thickness deciding fy (tab. 5.1).
pub fn thickness(s: &SectionData) -> f64 {
    match s.shape {
        Shape::Bar => s.b,
        _ => s.tw.max(s.tf),
    }
}

// ------------------------------------------------------------ class 7.5

/// The class of one internal part c/t with its edge stresses (compression
/// +), the plastic αc given.
fn part_class(n: &Norm, ct: f64, eps: f64, s1: f64, s2: f64, alpha_plastic: f64) -> u8 {
    let (hi, lo) = if s1 >= s2 { (s1, s2) } else { (s2, s1) };
    if hi <= 0.0 {
        // all in tension
        return 1;
    }
    let psi = (lo / hi).clamp(-50.0, 1.0);
    // classes 1 and 2: wholly pressed → the compression row, else αc
    let (l1, l2) = if psi >= 0.0 {
        (n.compr[0] * eps, n.compr[1] * eps)
    } else {
        // the plastic αc, never below the elastic pressed share
        let ac = alpha_plastic.max(1.0 / (1.0 - psi)).clamp(1e-3, 1.0);
        let lim = |k: usize| {
            if ac > 0.5 {
                n.mn_a[k] * eps / (n.mn_a_div[k] * ac - 1.0)
            } else {
                n.mn_b[k] * eps / ac
            }
        };
        (lim(0), lim(1))
    };
    let l3 = if psi > -1.0 {
        n.psi[0] * eps / (n.psi[1] + n.psi[2] * psi + n.psi[3] * psi * psi)
    } else {
        n.psi[4] * eps * (1.0 - psi)
    };
    if ct <= l1 {
        1
    } else if ct <= l2 {
        2
    } else if ct <= l3 {
        3
    } else {
        4
    }
}

/// A section's class under N (tension +), My, Mz (kN, kNm).
pub fn class(n: &Norm, s: &SectionData, st: &Steel, f: &Forces) -> u8 {
    match s.shape {
        Shape::Bar => 1,
        Shape::Hollow => {
            let t = s.tw;
            let (h, b) = (s.h, s.b);
            // tab. 7.3: c = h − 3t, b − 3t
            let (ch, cb) = (h - 3.0 * t, b - 3.0 * t);
            let sn = -f.n / s.area;
            let smy = |z: f64| f.my * z / s.iy;
            let smz = |y: f64| f.mz * y / s.iz;
            // compression +: My + presses z > 0 (a sagging moment's top);
            // the sign does not matter, both sides are taken
            let nc = (-f.n).max(0.0);
            let fy = st.fy;
            let mut worst = 1;
            for side in [-1.0, 1.0] {
                // the walls of height h at y = ±b/2: webs of My
                let y = side * b / 2.0;
                let s1 = sn + smy(ch / 2.0) + smz(y);
                let s2 = sn + smy(-ch / 2.0) + smz(y);
                let ac = 0.5 * (1.0 + nc / (2.0 * ch * t * fy));
                worst = worst.max(part_class(n, ch / t, st.eps, s1, s2, ac));
                // the walls of width b at z = ±h/2: webs of Mz
                let z = side * h / 2.0;
                let s1 = sn + smz(cb / 2.0) + smy(z);
                let s2 = sn + smz(-cb / 2.0) + smy(z);
                let ac = 0.5 * (1.0 + nc / (2.0 * cb * t * fy));
                worst = worst.max(part_class(n, cb / t, st.eps, s1, s2, ac));
            }
            worst
        }
        Shape::I | Shape::U => {
            let Some(lim) = n.outstand else {
                return 4;
            };
            let fy = st.fy;
            let sn = -f.n / s.area;
            let nc = (-f.n).max(0.0);
            // the web: an internal part of tab. 7.3 under N and My
            let (_, c) = web(s);
            let smy = |z: f64| f.my * z / s.iy;
            let mut worst = 1;
            for side in [-1.0, 1.0] {
                let s1 = sn + side * smy(c / 2.0);
                let s2 = sn - side * smy(c / 2.0);
                let ac = (0.5 * (1.0 + nc / (c * s.tw * fy))).min(1.0);
                worst = worst.max(part_class(n, c / s.tw, st.eps, s1, s2, ac));
            }
            // the flanges: outstands of tab. 7.4 (rolled); any pressure on
            // one takes the wholly pressed column (its limits are the
            // lowest of 1 and 2; class 3: 14ε against 21ε√kσ, kσ ≥ 0,43)
            let co = outstand(s);
            let ct = co / s.tf;
            let zf = (s.h - s.tf) / 2.0;
            let tip = match s.shape {
                Shape::I => s.b / 2.0,
                // a channel's flanges reach out on one side of the web
                _ => s.b,
            };
            for side in [-1.0, 1.0] {
                let base = sn + f.my * side * zf / s.iy;
                let mut press = false;
                for y in [-tip, 0.0, tip] {
                    if base + f.mz * y / s.iz > 1e-9 * fy {
                        press = true;
                    }
                }
                if press {
                    let e = st.eps;
                    let cl = if ct <= lim[0] * e {
                        1
                    } else if ct <= lim[1] * e {
                        2
                    } else if ct <= lim[2] * e {
                        3
                    } else {
                        4
                    };
                    worst = worst.max(cl);
                }
            }
            worst
        }
        Shape::L => {
            // tab. 7.5: an angle wholly in tension is no matter; pressed,
            // at best class 3
            if f.n >= 0.0 && f.my.abs() < 1e-9 && f.mz.abs() < 1e-9 {
                return 1;
            }
            let Some([a, bh]) = n.angle else {
                return 4;
            };
            let (h, b, t) = (s.h.max(s.b), s.h.min(s.b), s.tw);
            if h / t <= a * st.eps && (b + h) / (2.0 * t) <= bh * st.eps {
                3
            } else {
                4
            }
        }
        _ => 4,
    }
}

// ------------------------------------------------------- resistance 8.2

/// One check's result: the utilisation (≤ 1 passes) and the clause.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Util {
    pub u: f64,
    pub what: String,
}

impl Util {
    fn new(u: f64, what: &str) -> Self {
        Self {
            u,
            what: what.into(),
        }
    }
    fn max(self, o: Util) -> Util {
        if o.u > self.u {
            o
        } else {
            self
        }
    }
}

/// The section's resistance used at a point: the largest utilisation of
/// 8.2 with its clause, and its class.
pub fn section(n: &Norm, s: &SectionData, st: &Steel, f: &Forces) -> (Util, u8) {
    let fy = st.fy;
    let npl = s.area * fy / n.gm0;
    if s.shape == Shape::Bar {
        // a round bar: the axial force (a rod)
        return (
            Util::new(f.n.abs() / npl, if f.n >= 0.0 { "8.2.3" } else { "8.2.4" }),
            1,
        );
    }
    if s.shape == Shape::L {
        // an angle in tension only (8.2.3); else not checked here
        return if f.n >= 0.0 {
            (Util::new(f.n / npl, "8.2.3"), 1)
        } else {
            (Util::new(f64::INFINITY, "uholník v tlaku"), 4)
        };
    }
    if matches!(s.shape, Shape::I | Shape::U) && n.outstand.is_none() {
        return (Util::new(f64::INFINITY, "chýba tab. 7.4"), 4);
    }
    let cl = class(n, s, st, f);
    if cl == 4 {
        return (Util::new(f64::INFINITY, "trieda 4"), 4);
    }
    if matches!(s.shape, Shape::I | Shape::U) {
        return (open_section(n, s, st, f, cl), cl);
    }
    let t = s.tw;
    let (h, b) = (s.h, s.b);
    let tau_rd = fy / 3f64.sqrt() / n.gm0;
    // 8.2.7: Bredt's shear flow of the torsion
    let am = (h - t) * (b - t);
    let tau_t = f.mt.abs() / (2.0 * am * t);
    let mut u = Util::new(f.n.abs() / npl, if f.n >= 0.0 { "8.2.3" } else { "8.2.4" });
    u = u.max(Util::new(tau_t / tau_rd, "8.2.7"));
    // 8.2.6(3) g): Av = A·h/(b + h) along h, A·b/(b + h) along b
    let vpl_z = s.area * h / (b + h) * tau_rd;
    let vpl_y = s.area * b / (b + h) * tau_rd;
    // (8.33)
    let red = (1.0 - tau_t / tau_rd).max(0.0);
    let (vtz, vty) = (vpl_z * red, vpl_y * red);
    u = u.max(Util::new(f.vz.abs() / vtz.max(1e-12), "8.2.6"));
    u = u.max(Util::new(f.vy.abs() / vty.max(1e-12), "8.2.6"));
    // 8.2.8, 8.2.10: a large shear lowers fy (on the whole section: on
    // the safe side)
    let rho = |v: f64, vpl: f64| {
        if v.abs() <= n.eta_v * vpl || vpl <= 0.0 {
            0.0
        } else {
            (2.0 * v.abs() / vpl - 1.0).powi(2).min(1.0)
        }
    };
    let (rz, ry) = (rho(f.vz, vtz), rho(f.vy, vty));
    if cl <= 2 {
        let (Some(wply), Some(wplz)) = (s.wply, s.wplz) else {
            return (Util::new(f64::INFINITY, "chýba Wpl"), cl);
        };
        let nn = f.n.abs() / npl;
        if nn >= 1.0 {
            return (u, cl);
        }
        let mply = wply * fy * (1.0 - rz) / n.gm0;
        let mplz = wplz * fy * (1.0 - ry) / n.gm0;
        // (8.51), (8.52)
        let aw = ((s.area - 2.0 * b * t) / s.area).min(0.5);
        let af = ((s.area - 2.0 * h * t) / s.area).min(0.5);
        let mny = (mply * (1.0 - nn) / (1.0 - 0.5 * aw)).min(mply);
        let mnz = (mplz * (1.0 - nn) / (1.0 - 0.5 * af)).min(mplz);
        // (8.56)
        let ex = if nn <= 0.8 {
            (1.66 / (1.0 - 1.13 * nn * nn)).min(6.0)
        } else {
            6.0
        };
        let ry_ = f.my.abs() / mny.max(1e-12);
        let rz_ = f.mz.abs() / mnz.max(1e-12);
        let biax = if f.my.abs() < 1e-9 || f.mz.abs() < 1e-9 {
            ry_.max(rz_)
        } else {
            ry_.powf(ex) + rz_.powf(ex)
        };
        u = u.max(Util::new(biax, "8.2.9.1"));
    } else {
        // 8.2.9.2 (8.57): the extreme fibre, elastically
        let fyy = fy * (1.0 - rz.max(ry));
        let sx = f.n.abs() / s.area + f.my.abs() / s.wy + f.mz.abs() / s.wz;
        u = u.max(Util::new(sx / (fyy / n.gm0).max(1e-12), "8.2.9.2"));
    }
    (u, cl)
}

/// The resistance of a rolled I, H or U section (8.2) in class 1–3.
/// NA.5.10.1 (STN EN 1993-1-1:2024/NA:2025): the theoretical shear area
/// of an I/H section loaded along its web, hf = h − tf between the
/// flanges' middles.
pub fn shear_area_na(s: &SectionData) -> f64 {
    let hf = s.h - s.tf;
    if hf <= 0.0 || s.tw <= 0.0 {
        return 0.0;
    }
    let (tt, bh) = (s.tf / s.tw, s.b / hf);
    let num = (1.0 / 6.0 + tt * bh * (1.0 + (s.tf / hf).powi(2) / 3.0)).powi(2);
    let den = 1.0 / 30.0 + tt * bh * (1.0 / 3.0 + bh * (tt + s.b / (6.0 * hf)));
    hf * s.tw * num / den
}

/// NA.5.7.5 / NA.5.7.6 (STN EN 1993-1-1:2024/NA:2025): the exact
/// my = MN,y/Mpl,y of a doubly symmetric I/H section of three
/// rectangles under n = N/Npl, with Aw/A = (A − 2btf)/A and tw/b.
pub fn m_n_exact(s: &SectionData, n: f64) -> f64 {
    let n = n.abs().min(1.0);
    let w = ((s.area - 2.0 * s.b * s.tf) / s.area).clamp(0.0, 1.0);
    let k = 1.0 - s.tw / s.b;
    let d = 1.0 - (w - 1.0).powi(2) * k;
    if d <= 0.0 {
        return 0.0;
    }
    let m = if n <= w {
        1.0 - n * n / d
    } else {
        1.0 - (n * n - (w - n).powi(2) * k) / d
    };
    m.clamp(0.0, 1.0)
}

fn open_section(n: &Norm, s: &SectionData, st: &Steel, f: &Forces, cl: u8) -> Util {
    let fy = st.fy;
    let npl = s.area * fy / n.gm0;
    let tau_rd = fy / 3f64.sqrt() / n.gm0;
    let (hw, _) = web(s);
    // 8.2.7: St Venant's torsion, τt = Mt·t/It in the thickest wall
    let it = torsion_constant(s);
    let tau_t = f.mt.abs() * s.tw.max(s.tf) / it.max(1e-18);
    let mut u = Util::new(f.n.abs() / npl, if f.n >= 0.0 { "8.2.3" } else { "8.2.4" });
    u = u.max(Util::new(tau_t / tau_rd, "8.2.7"));
    // 8.2.6(3): the shear area along the web a) rolled I/H: A − 2btf +
    // (tw + 2r)tf ≥ η·hw·tw (η 1,0, the note's conservative value);
    // c) rolled channel: A − 2btf + (tw + r)tf; along the flanges b)
    // rolled I/H 2btf (a rolled channel isn't listed: the same 2btf)
    // NA.5.10: for small I/H sections the area a) is unrealistically big
    // (HEM 100: 1,88·hw·tw against 1,17); the smaller of a) and the
    // theoretical area (NA.5.10.1) is used
    let avz = match s.shape {
        Shape::I => (s.area - 2.0 * s.b * s.tf + (s.tw + 2.0 * s.r) * s.tf)
            .max(hw * s.tw)
            .min(shear_area_na(s)),
        _ => s.area - 2.0 * s.b * s.tf + (s.tw + s.r) * s.tf,
    };
    let avy = 2.0 * s.b * s.tf;
    // with torsion: Vpl,T,Rd = (1 − τt/τRd)·Vpl,Rd, on the safe side of
    // (8.31)/(8.32)
    let red = (1.0 - tau_t / tau_rd).max(0.0);
    let (vtz, vty) = (avz * tau_rd * red, avy * tau_rd * red);
    u = u.max(Util::new(f.vz.abs() / vtz.max(1e-12), "8.2.6"));
    u = u.max(Util::new(f.vy.abs() / vty.max(1e-12), "8.2.6"));
    let rho = |v: f64, vpl: f64| {
        if v.abs() <= n.eta_v * vpl || vpl <= 0.0 {
            0.0
        } else {
            (2.0 * v.abs() / vpl - 1.0).powi(2).min(1.0)
        }
    };
    // 8.2.8: a large shear lowers fy (on the whole section: safe side)
    let (rz, ry) = (rho(f.vz, vtz), rho(f.vy, vty));
    let nn = f.n.abs() / npl;
    if cl <= 2 && s.wply.is_some() && s.wplz.is_some() && nn < 1.0 {
        let mply = s.wply.unwrap_or(s.wy) * fy * (1.0 - rz) / n.gm0;
        let mplz = s.wplz.unwrap_or(s.wz) * fy * (1.0 - ry) / n.gm0;
        let ry_ = f.my.abs() / mply.max(1e-12);
        let rz_ = f.mz.abs() / mplz.max(1e-12);
        if s.shape == Shape::I {
            // 8.2.9.1: rolled I and H, MN,y,Rd and MN,z,Rd with a
            let a = ((s.area - 2.0 * s.b * s.tf) / s.area).min(0.5);
            // (8.48), and NA.5.7: it is up to ~7 % unsafe for a small n,
            // so the exact m–n relation (NA.5.7.5)/(NA.5.7.6) also holds
            let mny = (mply * (1.0 - nn) / (1.0 - 0.5 * a))
                .min(mply)
                .min(mply * m_n_exact(s, nn));
            let mnz = if nn <= a {
                mplz
            } else {
                mplz * (1.0 - ((nn - a) / (1.0 - a)).powi(2))
            };
            let (ay, bz) = (2.0, (5.0 * nn).max(1.0));
            let biax =
                (f.my.abs() / mny.max(1e-12)).powf(ay) + (f.mz.abs() / mnz.max(1e-12)).powf(bz);
            let one = if f.mz.abs() < 1e-9 {
                f.my.abs() / mny.max(1e-12)
            } else if f.my.abs() < 1e-9 {
                f.mz.abs() / mnz.max(1e-12)
            } else {
                biax
            };
            u = u.max(Util::new(one, "8.2.9.1, NA.5.7"));
        } else {
            // a channel: the linear sum of the utilisations, always on
            // the safe side
            u = u.max(Util::new(nn + ry_ + rz_, "8.2.9.1 (lineárne)"));
        }
    } else {
        // 8.2.9.2: the extreme fibre, elastically
        let fyy = fy * (1.0 - rz.max(ry));
        // a channel's Wel,z in the table is the smaller one (the tips)
        let sx = f.n.abs() / s.area + f.my.abs() / s.wy + f.mz.abs() / s.wz;
        u = u.max(Util::new(sx / (fyy / n.gm0).max(1e-12), "8.2.9.2"));
    }
    u
}

// ---------------------------------------------------------- members 8.3

/// The equivalent uniform moment factor Cm (tab. 8.9) of a moment
/// diagram sampled evenly along a member (uniform transverse load).
pub fn cm(m: &[f64]) -> f64 {
    let k = m.len();
    if k < 2 {
        return 1.0;
    }
    let (ma, mb) = (m[0], m[k - 1]);
    let peak = m.iter().fold(0.0f64, |a, v| a.max(v.abs()));
    if peak < 1e-9 {
        return 1.0;
    }
    let lin = |i: usize| ma + (mb - ma) * i as f64 / (k - 1) as f64;
    let dev = (0..k).fold(0.0f64, |a, i| a.max((m[i] - lin(i)).abs()));
    let (mh, other) = if ma.abs() >= mb.abs() {
        (ma, mb)
    } else {
        (mb, ma)
    };
    let psi = if mh.abs() > 1e-12 {
        (other / mh).clamp(-1.0, 1.0)
    } else {
        0.0
    };
    if dev <= 1e-3 * peak {
        return (0.6 + 0.4 * psi).max(0.4);
    }
    let ms = m[k / 2];
    if mh.abs() >= ms.abs() && mh.abs() > 1e-12 {
        let a = (ms / mh).clamp(-1.0, 1.0);
        if a >= 0.0 {
            (0.2 + 0.8 * a).max(0.4)
        } else if psi >= 0.0 {
            (0.1 - 0.8 * a).max(0.4)
        } else {
            (0.1 * (1.0 - psi) - 0.8 * a).max(0.4)
        }
    } else {
        let a = if ms.abs() > 1e-12 {
            (mh / ms).clamp(-1.0, 1.0)
        } else {
            0.0
        };
        if a >= 0.0 || psi >= 0.0 {
            0.95 + 0.05 * a
        } else {
            0.95 + 0.05 * a * (1.0 + 2.0 * psi)
        }
    }
}

/// χ of (8.73), (8.74).
fn chi(alpha: f64, lam: f64) -> f64 {
    let phi = 0.5 * (1.0 + alpha * (lam - 0.2) + lam * lam);
    (1.0 / (phi + (phi * phi - lam * lam).max(0.0).sqrt())).min(1.0)
}

/// kc of tab. 8.6 for a moment diagram sampled evenly between lateral
/// supports: a straight one (ψ), a parabola with no end moments 0,94,
/// else 1,0 (on the safe side, as the table allows for M0/Mh < 0).
pub fn kc(m: &[f64]) -> f64 {
    let k = m.len();
    if k < 2 {
        return 1.0;
    }
    let (ma, mb) = (m[0], m[k - 1]);
    let peak = m.iter().fold(0.0f64, |a, v| a.max(v.abs()));
    if peak < 1e-9 {
        return 1.0;
    }
    let lin = |i: usize| ma + (mb - ma) * i as f64 / (k - 1) as f64;
    let dev = (0..k).fold(0.0f64, |a, i| a.max((m[i] - lin(i)).abs()));
    if dev <= 1e-3 * peak {
        let (mh, other) = if ma.abs() >= mb.abs() {
            (ma, mb)
        } else {
            (mb, ma)
        };
        let psi = if mh.abs() > 1e-12 {
            (other / mh).clamp(-1.0, 1.0)
        } else {
            0.0
        };
        return 1.0 / (1.33 - 0.33 * psi);
    }
    if ma.abs().max(mb.abs()) <= 1e-3 * peak {
        return 0.94;
    }
    1.0
}

/// Lateral–torsional buckling of a rolled I or H by the simplified
/// method of 8.3.2.4 (fork supports at the ends of the length lc): the
/// utilisation My,Ed/Mb,Rd (8.83) and χ = χc,z. The equivalent compressed
/// flange takes half the web (Ac = Af + Aw/2: the load on the compressed
/// flange, the case giving the largest slenderness).
pub fn ltb(
    n: &Norm,
    s: &SectionData,
    st: &Steel,
    pts: &[Forces],
    lc: f64,
    cl: u8,
) -> Option<(Util, f64)> {
    if s.shape != Shape::I {
        return None;
    }
    let my = pts.iter().fold(0.0f64, |a, f| a.max(f.my.abs()));
    if my <= 1e-9 || lc <= 0.0 {
        return None;
    }
    let Some((_, alpha)) = n.alpha("ltb_flange_rolled", true, st.fy / 1000.0) else {
        return Some((Util::new(f64::INFINITY, "chýba krivka 8.3.2.4(3)"), 0.0));
    };
    let (hw, _) = web(s);
    let af = s.b * s.tf;
    let aw = hw * s.tw;
    let ac = af + 0.5 * aw;
    // the equivalent flange's second moment about z: the flange and the
    // half web beside it
    let icz = s.tf * s.b.powi(3) / 12.0 + 0.5 * hw * s.tw.powi(3) / 12.0;
    let ncr = std::f64::consts::PI.powi(2) * st.e * icz / (lc * lc);
    // (8.85)
    let lam = (ac * st.fy / ncr).sqrt();
    // (8.87): a rolled section, tf,max = tf,min
    let beta = (0.06 * s.h / s.tf / (lam + 1.0)).sqrt().min(1.0);
    let k = kc(&pts.iter().map(|f| f.my).collect::<Vec<_>>());
    // (8.86)
    let lmod = k * beta * lam;
    let x = chi(alpha, lmod);
    let wy = if cl <= 2 {
        s.wply.unwrap_or(s.wy)
    } else {
        s.wy
    };
    // (8.84)
    let mbrd = x * wy * st.fy / n.gm1;
    Some((Util::new(my / mbrd, "8.3.2.4 (8.83)"), x))
}

/// A member's buckling check between its braced points: forces at
/// evenly spaced points along it, its buckling length, the tab. 8.3 key;
/// `lt`: the length between lateral supports for lateral–torsional
/// buckling of an I or H (none: not susceptible or its flange held).
#[allow(clippy::too_many_arguments)]
pub fn member(
    n: &Norm,
    s: &SectionData,
    st: &Steel,
    pts: &[Forces],
    lcr: f64,
    curve_key: &str,
    cl: u8,
    lt: Option<f64>,
) -> Option<Util> {
    if cl == 4 {
        return None;
    }
    let lt = lt.and_then(|l| ltb(n, s, st, pts, l, cl));
    let ned = pts.iter().fold(0.0f64, |a, f| a.max(-f.n));
    if ned <= 1e-9 {
        // bending alone: only lateral–torsional buckling
        return lt.map(|x| x.0);
    }
    if let Some((u, _)) = &lt {
        if !u.u.is_finite() {
            return Some(u.clone());
        }
    }
    let chi_lt = lt.as_ref().map_or(1.0, |x| x.1);
    let fy = st.fy;
    let nrk = s.area * fy;
    let ncr = |i: f64| std::f64::consts::PI.powi(2) * st.e * i / (lcr * lcr);
    let (ay, az) = match (
        n.alpha(curve_key, false, fy / 1000.0),
        n.alpha(curve_key, true, fy / 1000.0),
    ) {
        (Some(a), Some(b)) => (a.1, b.1),
        _ => return Some(Util::new(f64::INFINITY, "chýba vzperná krivka")),
    };
    let lam = |i: f64| (nrk / ncr(i)).sqrt();
    let (ly, lz) = (lam(s.iy), lam(s.iz));
    let skip = |l: f64, i: f64| l <= n.lambda0 || ned <= n.ncr_ratio * ncr(i);
    let cy = if skip(ly, s.iy) { 1.0 } else { chi(ay, ly) };
    let cz = if skip(lz, s.iz) { 1.0 } else { chi(az, lz) };
    if s.shape == Shape::Bar {
        return Some(Util::new(ned / (cy.min(cz) * nrk / n.gm1), "8.3.1"));
    }
    let my = pts.iter().fold(0.0f64, |a, f| a.max(f.my.abs()));
    let mz = pts.iter().fold(0.0f64, |a, f| a.max(f.mz.abs()));
    let (wy, wz) = if cl <= 2 {
        (s.wply.unwrap_or(s.wy), s.wplz.unwrap_or(s.wz))
    } else {
        (s.wy, s.wz)
    };
    let (myrk, mzrk) = (wy * fy, wz * fy);
    let cmy = cm(&pts.iter().map(|f| f.my).collect::<Vec<_>>());
    let cmz = cm(&pts.iter().map(|f| f.mz).collect::<Vec<_>>());
    // (8.91), (8.92)
    let ny = ned / (cy * nrk / n.gm1);
    let nz = ned / (cz * nrk / n.gm1);
    let open = matches!(s.shape, Shape::I | Shape::U);
    // tab. 8.7 (not susceptible to torsional deformations: hollow
    // sections, 8.3.3(8), and members whose compressed flange is held)
    let (kyy, kzz, kyz, mut kzy) = if cl <= 2 {
        let kyy = if ly < 1.0 {
            cmy * (1.0 + (ly - 0.2) * ny)
        } else {
            cmy * (1.0 + 0.8 * ny)
        };
        let kzz = if open {
            // I and H sections
            if lz < 1.0 {
                cmz * (1.0 + (2.0 * lz - 0.6) * nz)
            } else {
                cmz * (1.0 + 1.4 * nz)
            }
        } else if lz < 1.0 {
            cmz * (1.0 + (lz - 0.2) * nz)
        } else {
            cmz * (1.0 + 0.8 * nz)
        };
        (kyy, kzz, 0.6 * kzz, 0.6 * kyy)
    } else {
        let kyy = cmy * (1.0 + 0.6 * ly.min(1.0) * ny);
        let kzz = cmz * (1.0 + 0.6 * lz.min(1.0) * nz);
        (kyy, kzz, kzz, 0.8 * kyy)
    };
    if lt.is_some() {
        // tab. 8.8: susceptible to torsional deformations, CmLT of the
        // moment between the lateral supports (tab. 8.9)
        let cmlt = cmy;
        kzy = if cl <= 2 {
            if lz < 0.4 {
                (0.6 + lz).min(1.0 - 0.1 * lz * nz / (cmlt - 0.25))
            } else {
                (1.0 - 0.1 * lz.min(1.0) * nz / (cmlt - 0.25)).max(1.0 - 0.1 * nz / (cmlt - 0.25))
            }
        } else {
            (1.0 - 0.05 * lz.min(1.0) * nz / (cmlt - 0.25)).max(1.0 - 0.05 * nz / (cmlt - 0.25))
        };
    }
    let e88 = ny + kyy * my / (chi_lt * myrk / n.gm1) + kyz * mz / (mzrk / n.gm1);
    let e89 = nz + kzy * my / (chi_lt * myrk / n.gm1) + kzz * mz / (mzrk / n.gm1);
    let inter = if e88 >= e89 {
        Util::new(e88, "8.3.3 (8.88)")
    } else {
        Util::new(e89, "8.3.3 (8.89)")
    };
    Some(match lt {
        Some((u, _)) if u.u > inter.u => u,
        _ => inter,
    })
}

/// A wall too slender for shear without buckling (8.2.6(6)): hw/t >
/// 72ε/η.
pub fn shear_buckles(n: &Norm, s: &SectionData, st: &Steel) -> bool {
    match s.shape {
        Shape::Hollow => (s.h - 2.0 * s.tw) / s.tw > n.shear_web * st.eps / n.eta_shear,
        Shape::I | Shape::U => (s.h - 2.0 * s.tf) / s.tw > n.shear_web * st.eps / n.eta_shear,
        _ => false,
    }
}

/// The tab. 8.3 key of a section.
pub fn curve_key(s: &SectionData) -> &'static str {
    match s.shape {
        Shape::Hollow if s.hot_finished => "hollow_hot",
        Shape::Hollow => "hollow_cold",
        // rolled I: by h/b and tf (tab. 8.3)
        Shape::I if s.h / s.b > 1.2 && s.tf <= 0.040 => "i_rolled_hb12_tf40",
        Shape::I if s.h / s.b <= 1.2 && s.tf <= 0.100 => "i_rolled_tf100",
        Shape::I => "",
        Shape::L => "l_rolled",
        _ => "u_t_solid",
    }
}

/// Parse a number cell (for the analysis' values).
pub fn number(t: &str) -> Option<f64> {
    fireparams::number(t)
}

/// Made-up numbers in the tables' shape (not the norm's), for tests.
#[cfg(test)]
pub(crate) fn test_tables() -> Vec<ParamTable> {
    fireparams::parse(
        "#table stat_steel_gamma\n#columns key\tvalue\ttext\ngamma_M0\t1\t\ngamma_M1\t1\t\ngamma_M2\t1,2\t\n\
         #table stat_steel_strength\n#columns key\tfy_40\tfu_40\tfy_80\tfu_80\ttext\nS235\t235\t360\t215\t360\t\n\
         #table stat_steel_class\n#columns key\tclass1\tclass2\tclass3\ttext\nbend\t70\t80\t120\t\ncompr\t30\t35\t40\t\n\
         mn_a\t120\t180\t\t\nmn_a_div\t5\t6\t\t\nmn_b\t35\t40\t\t\npsi_num\t\t\t40\t\npsi_p0\t\t\t0,6\t\n\
         psi_p1\t\t\t0,35\t\npsi_p2\t\t\t0,05\t\npsi_m\t\t\t60\t\n\
         outstand\t9\t10\t14\t\nangle_h_t\t\t\t15\t\nangle_bh_2t\t\t\t11,5\t\n\
         #table stat_steel_imperfection\n#columns key\talpha\ttext\na\t0,2\t\nb\t0,34\t\nc\t0,5\t\n\
         #table stat_steel_curve\n#columns key\ty_low\tz_low\ty_high\tz_high\ttext\nhollow_cold\tc\tc\tc\tc\t\nhollow_hot\ta\ta\ta\ta\t\nu_t_solid\tc\tc\tc\tc\t\n\
         i_rolled_hb12_tf40\ta\tb\ta\ta\t\nl_rolled\tb\tb\ta\ta\t\nltb_flange_rolled\tc\tc\tc\tc\t\n\
         #table stat_steel_analysis\n#columns key\tvalue\ttext\nk0\t20\t\nalpha_sw\t10\t\nphi0_el\t0,002\t\nphi0_pl\t0,004\t\n\
         fh_ratio\t0,1\t\nksw_min\t3\t\neta_v\t0,5\t\neta_shear\t1,2\t\nshear_web\t70\t\nlambda0\t0,2\t\nncr_ratio\t0,04\t\n",
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tables() -> Vec<ParamTable> {
        test_tables()
    }

    fn rhs() -> SectionData {
        creabim_core::framing::section("RHS 120×60×3").unwrap()
    }

    #[test]
    fn the_norm_reads_and_reports_what_is_missing() {
        let n = Norm::of(&tables()).unwrap();
        assert_eq!(n.strength("S235JRH", 0.003), Some((235.0, 360.0)));
        assert_eq!(n.alpha("hollow_cold", true, 235.0).unwrap().1, 0.5);
        let miss = Norm::of(&[]).unwrap_err();
        assert!(miss.iter().any(|m| m.contains("gamma_M0")), "{miss:?}");
    }

    #[test]
    fn pure_bending_uses_the_plastic_modulus() {
        let n = Norm::of(&tables()).unwrap();
        let s = rhs();
        let st = Steel::new(235.0, 210000.0);
        let f = Forces {
            my: 5.0,
            ..Default::default()
        };
        let (u, cl) = section(&n, &s, &st, &f);
        assert_eq!(cl, 1);
        let mpl = s.wply.unwrap() * 235000.0;
        assert!((u.u - 5.0 / mpl).abs() < 1e-9, "{u:?}");
    }

    #[test]
    fn a_pin_ended_strut_buckles_by_its_curve() {
        let n = Norm::of(&tables()).unwrap();
        let s = rhs();
        let st = Steel::new(235.0, 210000.0);
        let pts = vec![
            Forces {
                n: -20.0,
                ..Default::default()
            };
            11
        ];
        let u = member(&n, &s, &st, &pts, 3.0, "hollow_cold", 3, None).unwrap();
        let ncr = std::f64::consts::PI.powi(2) * 210e6 * s.iz / 9.0;
        let lam = (s.area * 235000.0 / ncr).sqrt();
        let x = chi(0.5, lam);
        // N alone: (8.89) = NEd / (χz NRk / γM1)
        assert!((u.u - 20.0 / (x * s.area * 235000.0)).abs() < 1e-9, "{u:?}");
    }

    #[test]
    fn cm_follows_the_moment_diagram() {
        // linear, one end zero: 0,6
        let lin: Vec<f64> = (0..11).map(|i| i as f64).collect();
        assert!((cm(&lin) - 0.6).abs() < 1e-9);
        // a simple span's parabola: Mh = 0 → 0,95
        let par: Vec<f64> = (0..11).map(|i| (i * (10 - i)) as f64).collect();
        assert!((cm(&par) - 0.95).abs() < 1e-9);
        // constant: 1
        assert!((cm(&[3.0; 11]) - 1.0).abs() < 1e-9);
    }

    fn ipe200() -> SectionData {
        creabim_core::framing::section("IPE 200").unwrap()
    }

    #[test]
    fn a_rolled_i_is_classed_by_its_web_and_outstand_flanges() {
        let n = Norm::of(&tables()).unwrap();
        let st = Steel::new(235.0, 210000.0);
        let f = Forces {
            n: -100.0,
            my: 20.0,
            ..Default::default()
        };
        // flange c = (100 − 5,6 − 24)/2 = 35,2; c/t 4,1 ≤ 9: class 1;
        // web 159/5,6 = 28,4
        assert_eq!(class(&n, &ipe200(), &st, &f), 1);
        // without tab. 7.4 the I waits
        let mut t = tables();
        for tb in t.iter_mut() {
            tb.rows.retain(|r| r[0] != "outstand");
        }
        let n2 = Norm::of(&t).unwrap();
        let (u, _) = section(&n2, &ipe200(), &st, &f);
        assert!(!u.u.is_finite() && u.what.contains("7.4"), "{u:?}");
    }

    #[test]
    fn an_i_bent_alone_checks_its_plastic_moment() {
        let n = Norm::of(&tables()).unwrap();
        let st = Steel::new(235.0, 210000.0);
        let f = Forces {
            my: 20.0,
            ..Default::default()
        };
        let (u, cl) = section(&n, &ipe200(), &st, &f);
        assert_eq!(cl, 1);
        // Mpl,y = 220,64 cm³ · 235 MPa = 51,85 kNm
        assert!((u.u - 20.0 / 51.85).abs() < 1e-3, "{u:?}");
    }

    #[test]
    fn the_shear_area_follows_na_5_10() {
        // tab. NA.5.10.1: Avz/(hw·tw) = 1,01 for IPE 100
        let s = SectionData {
            shape: Shape::I,
            h: 0.100,
            b: 0.055,
            tw: 0.0041,
            tf: 0.0057,
            ..ipe200()
        };
        let r = shear_area_na(&s) / ((s.h - 2.0 * s.tf) * s.tw);
        assert!((r - 1.01).abs() < 5e-3, "{r}");
        // and 1,17 for HEM 100 (120 × 106 × 12 × 20)
        let s = SectionData {
            h: 0.120,
            b: 0.106,
            tw: 0.012,
            tf: 0.020,
            ..s
        };
        let r = shear_area_na(&s) / ((s.h - 2.0 * s.tf) * s.tw);
        assert!((r - 1.17).abs() < 1e-2, "{r}");
    }

    #[test]
    fn the_exact_m_n_relation_of_na_5_7() {
        let s = ipe200();
        assert!((m_n_exact(&s, 0.0) - 1.0).abs() < 1e-12);
        assert!(m_n_exact(&s, 1.0).abs() < 1e-12);
        // continuous where the neutral axis leaves the web
        let w = (s.area - 2.0 * s.b * s.tf) / s.area;
        assert!((m_n_exact(&s, w - 1e-9) - m_n_exact(&s, w + 1e-9)).abs() < 1e-6);
        // (8.48) says 1,0 at n = a/2, the exact relation is lower
        let a = w.min(0.5);
        assert!(m_n_exact(&s, a / 2.0) < 1.0);
        // and the check takes the lower one
        let n = Norm::of(&tables()).unwrap();
        let st = Steel::new(235.0, 210000.0);
        let npl = s.area * st.fy;
        let f = Forces {
            n: -a / 2.0 * npl,
            my: 40.0,
            ..Default::default()
        };
        let (u, _) = section(&n, &s, &st, &f);
        let mpl = s.wply.unwrap() * st.fy;
        let want = 40.0 / (mpl * m_n_exact(&s, a / 2.0));
        assert!((u.u - want).abs() < 1e-6, "{u:?} {want}");
    }

    #[test]
    fn lateral_torsional_buckling_by_the_equivalent_flange() {
        let n = Norm::of(&tables()).unwrap();
        let st = Steel::new(235.0, 210000.0);
        let pts = vec![
            Forces {
                my: 10.0,
                ..Default::default()
            };
            11
        ];
        // by hand: Ac = 850 + 1024,8/2 = 1362,4 mm², Ic,z = 8,5·100³/12 +
        // 91,5·5,6³/12 = 709 672 mm⁴, Ncr = 91,93 kN, λ = 1,866,
        // βc = 0,702, kc 1, λmod 1,310, χ (α 0,5 here) 0,3825,
        // Mb,Rd = 0,3825·220,64·235 = 19,83 kNm
        let (u, x) = ltb(&n, &ipe200(), &st, &pts, 4.0, 1).unwrap();
        assert!((x - 0.3825).abs() < 2e-3, "{x}");
        assert!((u.u - 10.0 / 19.83).abs() < 5e-3, "{u:?}");
        // the member's check takes it (bending alone)
        let m = member(
            &n,
            &ipe200(),
            &st,
            &pts,
            4.0,
            "i_rolled_hb12_tf40",
            1,
            Some(4.0),
        )
        .unwrap();
        assert_eq!(m.what, "8.3.2.4 (8.83)");
        // held: no lateral–torsional buckling, no compression: nothing
        assert!(member(&n, &ipe200(), &st, &pts, 4.0, "i_rolled_hb12_tf40", 1, None).is_none());
    }

    #[test]
    fn kc_follows_tab_8_6() {
        assert!((kc(&[1.0; 11]) - 1.0).abs() < 1e-9);
        let lin: Vec<f64> = (0..=10).map(|i| 1.0 - 0.1 * i as f64).collect();
        // ψ = 0: 1/1,33
        assert!((kc(&lin) - 1.0 / 1.33).abs() < 1e-9);
        let par: Vec<f64> = (0..=10)
            .map(|i| {
                let x = i as f64 / 10.0;
                4.0 * x * (1.0 - x)
            })
            .collect();
        assert!((kc(&par) - 0.94).abs() < 1e-9);
    }

    #[test]
    fn an_angle_is_checked_in_tension_only() {
        let n = Norm::of(&tables()).unwrap();
        let st = Steel::new(235.0, 210000.0);
        let l = creabim_core::framing::section("L 50×50×5").unwrap();
        let pull = Forces {
            n: 50.0,
            ..Default::default()
        };
        let (u, _) = section(&n, &l, &st, &pull);
        // Npl = 4,8 cm² · 235 = 112,8 kN
        assert!((u.u - 50.0 / 112.8).abs() < 1e-3, "{u:?}");
        let push = Forces {
            n: -5.0,
            ..Default::default()
        };
        assert!(!section(&n, &l, &st, &push).0.u.is_finite());
    }

    #[test]
    fn the_curve_is_picked_by_the_grade_in_mpa() {
        let n = Norm::of(&tables()).unwrap();
        assert_eq!(n.alpha(curve_key(&ipe200()), false, 235.0).unwrap().0, "a");
        assert_eq!(n.alpha(curve_key(&ipe200()), true, 235.0).unwrap().0, "b");
    }
}
