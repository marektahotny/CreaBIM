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
//! So far closed hollow sections (jäkly) and round bars: an I, U or L
//! section waits for tab. 7.4 (outstand flanges) and the elastic
//! critical moment of lateral–torsional buckling.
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
            "STN EN 1993-1-1, 7.5.2, tab. 7.3",
            &["key", "class1", "class2", "class3", "text"],
            &[
                "bend", "compr", "mn_a", "mn_a_div", "mn_b", "psi_num", "psi_p0", "psi_p1",
                "psi_p2", "psi_m",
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
            &["hollow_hot", "hollow_cold", "u_t_solid"],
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
    pub k0: f64,
    pub alpha_sw: f64,
    pub phi0_pl: f64,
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
            k0: a(&mut v, "k0"),
            alpha_sw: a(&mut v, "alpha_sw"),
            phi0_pl: a(&mut v, "phi0_pl"),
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
    matches!(s.shape, Shape::Hollow | Shape::Bar)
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
    let cl = class(n, s, st, f);
    if cl == 4 {
        return (Util::new(f64::INFINITY, "trieda 4"), 4);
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

/// A member's buckling check between its braced points: forces at
/// evenly spaced points along it, its buckling length, the tab. 8.3 key.
#[allow(clippy::too_many_arguments)]
pub fn member(
    n: &Norm,
    s: &SectionData,
    st: &Steel,
    pts: &[Forces],
    lcr: f64,
    curve_key: &str,
    cl: u8,
) -> Option<Util> {
    let ned = pts.iter().fold(0.0f64, |a, f| a.max(-f.n));
    if ned <= 1e-9 || cl == 4 {
        return None;
    }
    let fy = st.fy;
    let nrk = s.area * fy;
    let ncr = |i: f64| std::f64::consts::PI.powi(2) * st.e * i / (lcr * lcr);
    let (ay, az) = match (n.alpha(curve_key, false, fy), n.alpha(curve_key, true, fy)) {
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
    // tab. 8.7, 8.8: hollow sections, not susceptible to torsional
    // deformations (8.3.3(8)), χLT = 1
    let (kyy, kzz, kyz, kzy) = if cl <= 2 {
        let kyy = if ly < 1.0 {
            cmy * (1.0 + (ly - 0.2) * ny)
        } else {
            cmy * (1.0 + 0.8 * ny)
        };
        let kzz = if lz < 1.0 {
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
    let e88 = ny + kyy * my / (myrk / n.gm1) + kyz * mz / (mzrk / n.gm1);
    let e89 = nz + kzy * my / (myrk / n.gm1) + kzz * mz / (mzrk / n.gm1);
    Some(if e88 >= e89 {
        Util::new(e88, "8.3.3 (8.88)")
    } else {
        Util::new(e89, "8.3.3 (8.89)")
    })
}

/// A wall too slender for shear without buckling (8.2.6(6)): hw/t >
/// 72ε/η.
pub fn shear_buckles(n: &Norm, s: &SectionData, st: &Steel) -> bool {
    s.shape == Shape::Hollow && (s.h - 2.0 * s.tw) / s.tw > n.shear_web * st.eps / n.eta_shear
}

/// The tab. 8.3 key of a section.
pub fn curve_key(s: &SectionData, hot_finished: bool) -> &'static str {
    match s.shape {
        Shape::Hollow if hot_finished => "hollow_hot",
        Shape::Hollow => "hollow_cold",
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
         #table stat_steel_imperfection\n#columns key\talpha\ttext\na\t0,2\t\nc\t0,5\t\n\
         #table stat_steel_curve\n#columns key\ty_low\tz_low\ty_high\tz_high\ttext\nhollow_cold\tc\tc\tc\tc\t\nhollow_hot\ta\ta\ta\ta\t\nu_t_solid\tc\tc\tc\tc\t\n\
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
        let u = member(&n, &s, &st, &pts, 3.0, "hollow_cold", 3).unwrap();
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
}
