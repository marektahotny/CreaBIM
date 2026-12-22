//! A steel column's base plate with anchor bolts by STN EN 1993-1-8
//! (George 2026-12-21, "aby vedel sám posúdiť, či je uloženie pevné,
//! alebo kĺbové"):
//!
//! - the compressed side: the equivalent T-stub in compression under a
//!   flange (6.2.5, 6.2.6.9, 6.2.6.10), fjd = βj·FRdu/(beff·leff) with
//!   FRdu by STN EN 1992-1-1 6.7 (6.63), the column's flange and web in
//!   compression (6.2.6.7);
//! - the pulled side: the base plate in bending with its anchor bolts as
//!   a T-stub (6.2.6.11 → 6.2.6.5, tab. 6.6 for a row past the flange,
//!   tab. 6.2 method 1), the bolts Ft,Rd (tab. 3.4), the column's web in
//!   tension (6.2.6.3, ω = 1);
//! - the moment resistance Mj,Rd at the column's N (6.2.8.3, tab. 6.7),
//!   the axial resistance of three T-stubs (6.2.8.2);
//! - the initial stiffness Sj,ini (6.3.4, tab. 6.11 k13, k15, k16,
//!   tab. 6.12) and the class (5.2.2.5(2)): rigid, else semi-rigid – a
//!   spring in the frame (5.1.2(3)/(4): Sj,ini, or Sj,ini/η where the
//!   moment passes 2/3·Mj,Rd);
//! - the shear: Fv,Rd = Ff,Rd + n·Fvb,Rd (6.2.2(6)–(8)) and each anchor
//!   in shear with tension (tab. 3.4).
//!
//! Only I/H and rectangular hollow columns (the walls square to the
//! bending as its flanges); the weak axis of an I/H (flange tips, not one
//! flange) and anchors not past the section are taken as hinged. Every
//! value of the norms is from the project's tables; nothing here is one.

use crate::jointcheck::{self as jc, BoltLine};
use crate::statics::{self, value};
use creabim_core::baseplate::{AnchorEnd, AnchorLayout, BasePlate};
use creabim_core::fireparams::ParamTable;
use creabim_core::framing::{SectionData, Shape};

/// The rules of the base and the joints' classes.
pub const T_BASE: &str = jc::T_BASE;
pub const T_CLASS: &str = "stat_steel_joint_class";

/// The tables this check reads.
pub const TABLES: [&str; 8] = [
    jc::T_GAMMA,
    jc::T_STRENGTH,
    jc::T_BOLT,
    jc::T_BOLT_SIZE,
    jc::T_BOLT_RES,
    T_BASE,
    T_CLASS,
    jc::T_BOLT_DIMS,
];

/// A fraction or a number in a cell ("2/3", "0,20").
fn frac(tables: &[ParamTable], id: &str, key: &str) -> Option<f64> {
    let t = tables.iter().find(|t| t.id == id)?;
    let c = t.cell(key, "value").trim().replace(',', ".");
    if let Some((a, b)) = c.split_once('/') {
        let a: f64 = a.trim().parse().ok()?;
        let b: f64 = b.trim().parse().ok()?;
        return (b != 0.0).then(|| a / b);
    }
    value(tables, id, key, "value")
}

#[derive(Default)]
struct Miss(Vec<String>);

impl Miss {
    fn v(&mut self, x: Option<f64>, what: String) -> f64 {
        x.unwrap_or_else(|| {
            if !self.0.contains(&what) {
                self.0.push(what);
            }
            f64::NAN
        })
    }
    fn t(&mut self, tables: &[ParamTable], id: &str, key: &str, col: &str) -> f64 {
        let x = if col == "value" {
            frac(tables, id, key)
        } else {
            value(tables, id, key, col)
        };
        self.v(x, format!("{id}: {key}"))
    }
}

/// The values of the norms the check takes (N, mm, MPa).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Norm {
    pub gm0: f64,
    pub gm2: f64,
    /// The plate's fy, the column's fy (MPa).
    pub fy_plate: f64,
    pub fy_col: f64,
    /// The anchors: d, As, fyb, fub, αv (thread), k2, the nut's height,
    /// the washer's thickness.
    pub d: f64,
    pub a_s: f64,
    pub fyb: f64,
    pub fub: f64,
    pub alpha_v: f64,
    pub k2: f64,
    pub combined: f64,
    pub nut_m: f64,
    pub washer: f64,
    /// fcd, Ecm of the foundation (MPa).
    pub fck: f64,
    pub fcd: f64,
    pub ecm: f64,
    /// E of steel (MPa).
    pub e: f64,
    pub beta_j: f64,
    pub beta_j_grout_t: f64,
    pub grout_50: f64,
    pub frdu_k_max: f64,
    pub spread_max: f64,
    pub cf_d: f64,
    pub alpha_b: (f64, f64),
    pub fyb_range: (f64, f64),
    pub n_max_m: f64,
    pub m_weld: f64,
    pub c_stiff: f64,
    pub k13: f64,
    pub k15: (f64, f64),
    pub k16: (f64, f64),
    pub lb_star: f64,
    pub lb_d: f64,
    pub eta: f64,
    pub psi: f64,
    pub mu_from: f64,
    pub rigid_k: f64,
    pub hook_fyb_max: f64,
    /// The pocket (STN EN 1992-1-1 10.9.6.3): l ≥ k·h, F1, F2 at a·l
    /// from its top and bottom.
    pub pocket_l_h: f64,
    pub pocket_a: f64,
}

impl Norm {
    pub fn of(
        tables: &[ParamTable],
        p: &BasePlate,
        col_grade: &str,
        col_t: f64,
        e: f64,
    ) -> Result<Self, Vec<String>> {
        let mut m = Miss::default();
        let fy_plate = m.v(
            jc::strength(tables, &p.grade, p.t / 1000.0).map(|v| v.0),
            format!("{}: {}", jc::T_STRENGTH, p.grade),
        );
        let fy_col = m.v(
            jc::strength(tables, col_grade, col_t).map(|v| v.0),
            format!("{}: {}", jc::T_STRENGTH, col_grade),
        );
        let gamma_c = m.t(tables, statics::T_CONCRETE_GAMMA, "gamma_c", "value");
        let alpha_cc = m.t(tables, statics::T_CONCRETE_GAMMA, "alpha_cc", "value");
        let fck = m.t(tables, statics::T_CONCRETE, &p.concrete, "fck");
        let ecm = m.t(tables, statics::T_CONCRETE, &p.concrete, "Ecm") * 1000.0;
        let d = value(tables, jc::T_BOLT_SIZE, &p.size, "d").unwrap_or_else(|| {
            p.size
                .trim()
                .trim_start_matches(['M', 'm'])
                .replace(',', ".")
                .parse()
                .unwrap_or(f64::NAN)
        });
        let n = Norm {
            gm0: m.t(tables, jc::T_GAMMA, "gamma_M0", "value"),
            gm2: m.t(tables, jc::T_GAMMA, "gamma_M2", "value"),
            fy_plate,
            fy_col,
            d,
            a_s: m.t(tables, jc::T_BOLT_SIZE, &p.size, "As"),
            fyb: m.t(tables, jc::T_BOLT, &p.class, "fyb"),
            fub: m.t(tables, jc::T_BOLT, &p.class, "fub"),
            alpha_v: m.t(tables, jc::T_BOLT, &p.class, "alpha_v_thread"),
            k2: m.t(tables, jc::T_BOLT_RES, "k2", "value"),
            combined: m.t(tables, jc::T_BOLT_RES, "combined_t_factor", "value"),
            nut_m: m.t(tables, jc::T_BOLT_DIMS, &p.size, "m"),
            washer: m.t(tables, jc::T_BOLT_DIMS, &p.size, "h_washer"),
            fck,
            fcd: alpha_cc * fck / gamma_c,
            ecm,
            e,
            beta_j: m.t(tables, T_BASE, "beta_j", "value"),
            beta_j_grout_t: m.t(tables, T_BASE, "beta_j_grout_t", "value"),
            grout_50: m.t(tables, T_BASE, "grout_50", "value"),
            frdu_k_max: m.t(tables, T_BASE, "FRdu_k_max", "value"),
            spread_max: m.t(tables, T_BASE, "Ac1_spread_max", "value"),
            cf_d: m.t(tables, T_BASE, "Cf_d", "value"),
            alpha_b: (
                m.t(tables, T_BASE, "alpha_b_a", "value"),
                m.t(tables, T_BASE, "alpha_b_b", "value"),
            ),
            fyb_range: (
                m.t(tables, T_BASE, "anchor_fyb_min", "value"),
                m.t(tables, T_BASE, "anchor_fyb_max", "value"),
            ),
            n_max_m: m.t(tables, T_BASE, "n_max_m", "value"),
            m_weld: m.t(tables, T_BASE, "m_weld", "value"),
            c_stiff: m.t(tables, T_BASE, "c_stiff", "value"),
            k13: m.t(tables, T_BASE, "k13", "value"),
            k15: (
                m.t(tables, T_BASE, "k15_prying", "value"),
                m.t(tables, T_BASE, "k15_free", "value"),
            ),
            k16: (
                m.t(tables, T_BASE, "k16_prying", "value"),
                m.t(tables, T_BASE, "k16_free", "value"),
            ),
            lb_star: m.t(tables, T_BASE, "Lb_star", "value"),
            lb_d: m.t(tables, T_BASE, "Lb_anchor_d", "value"),
            eta: m.t(tables, T_BASE, "eta_base", "value"),
            psi: m.t(tables, T_BASE, "psi_base", "value"),
            mu_from: m.t(tables, T_BASE, "mu_from", "value"),
            rigid_k: m.t(tables, T_CLASS, "base_rigid_k", "value"),
            hook_fyb_max: m.t(tables, T_BASE, "hook_fyb_max", "value"),
            pocket_l_h: if p.encased > 0.0 {
                m.t(tables, T_BASE, "pocket_l_h", "value")
            } else {
                0.0
            },
            pocket_a: if p.encased > 0.0 {
                m.t(tables, T_BASE, "pocket_a", "value")
            } else {
                0.0
            },
        };
        if m.0.is_empty() {
            Ok(n)
        } else {
            Err(m.0)
        }
    }

    /// Ft,Rd of one anchor (tab. 3.4), N.
    pub fn ft_rd(&self) -> f64 {
        self.k2 * self.fub * self.a_s / self.gm2
    }
}

/// One side of the joint in one plane (both sides alike): the pulled
/// T-stub and the pressed one.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Side {
    /// FT,Rd (6.2.8.3(2)) and FC,Rd (6.2.8.3(4)) of one side, N.
    pub ft: f64,
    pub fc: f64,
    /// The web's T-stub in compression (6.2.8.2, obr. 6.19), N.
    pub fc_web: f64,
    /// Lever arms from the column's axis, mm (6.2.8.1, obr. 6.18).
    pub zt: f64,
    pub zc: f64,
    /// Stiffness coefficients, mm (tab. 6.11): kT = k15 ⊕ k16, kC = k13.
    pub kt: f64,
    pub kc: f64,
    /// How each was found (Slovak).
    pub how: Vec<String>,
}

/// The plane of bending: about the column's y (strong) or z axis.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Plane {
    Y,
    Z,
}

impl Plane {
    pub fn name(self) -> &'static str {
        match self {
            Plane::Y => "y",
            Plane::Z => "z",
        }
    }
}

/// The class by stiffness (5.2.2.5(2)).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Class {
    Rigid,
    #[default]
    SemiRigid,
    /// No moment taken (anchors on the axis, or no T-stub model).
    Pinned,
}

impl Class {
    pub fn sk(self) -> &'static str {
        match self {
            Class::Rigid => "tuhá",
            Class::SemiRigid => "polotuhá",
            Class::Pinned => "kĺbová",
        }
    }
}

/// The joint in one plane.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Axis {
    /// None: hinged, the reason in `why`.
    pub side: Option<Side>,
    pub why: String,
    /// Sj,ini at the moment alone (N = 0), kNm/rad, and the rigid limit
    /// k·E·Ic/Lc, kNm/rad.
    pub sj_pure: f64,
    pub rigid_limit: f64,
    pub class: Class,
    /// Cast into the slab deep enough: the pocket's embedded length l,
    /// mm, and the column's width across the plane b, its depth h (the
    /// moment and shear go into the slab, STN EN 1992-1-1 10.9.6.3).
    pub pocket: Option<(f64, f64, f64)>,
}

/// The joint's moment resistance Mj,Rd at NEd (tension +) for a moment
/// pulling the left side (|MEd|), tab. 6.7; N, mm. 0 for no moment: the
/// force alone is [`axial`]'s.
pub fn mj_rd(s: &Side, n: f64, m: f64) -> f64 {
    let m = m.abs();
    if m < 1e-9 {
        return 0.0;
    }
    if n.abs() < 1e-9 {
        // e → ∞: the left side pulled, the right pressed
        return (s.ft * (s.zt + s.zc)).min(s.fc * (s.zt + s.zc));
    }
    let e = m / n;
    if n > 0.0 && e > s.zt || n <= 0.0 && e <= -s.zc {
        let z = s.zt + s.zc;
        (s.ft * z / (s.zc / e + 1.0)).min(-s.fc * z / (s.zt / e - 1.0))
    } else if n > 0.0 {
        // 0 < e ≤ zT: both sides pulled
        let z = 2.0 * s.zt;
        (s.ft * z / (s.zt / e + 1.0)).min(s.ft * z / (s.zt / e - 1.0))
    } else {
        // −zC < e < 0: both sides pressed
        let z = 2.0 * s.zc;
        (-s.fc * z / (s.zc / e + 1.0)).min(-s.fc * z / (s.zc / e - 1.0))
    }
}

/// Sj,ini (tab. 6.12, μ = 1) at NEd, MEd ≥ 0, N·mm/rad; `e_steel` MPa.
pub fn sj_ini(s: &Side, n: f64, m: f64, e_steel: f64) -> f64 {
    let m = m.abs();
    let (z, k1, k2, ek) = if n.abs() < 1e-9 || m / n.abs() > 1e12 {
        let ek = (s.zc * s.kc - s.zt * s.kt) / (s.kt + s.kc);
        (s.zt + s.zc, s.kt, s.kc, ek)
    } else {
        let e = m / n;
        if n > 0.0 && e > s.zt || n <= 0.0 && e <= -s.zc {
            let ek = (s.zc * s.kc - s.zt * s.kt) / (s.kt + s.kc);
            (s.zt + s.zc, s.kt, s.kc, ek)
        } else if n > 0.0 {
            (2.0 * s.zt, s.kt, s.kt, 0.0)
        } else {
            (2.0 * s.zc, s.kc, s.kc, 0.0)
        }
    };
    let base = e_steel * z * z / (1.0 / k1 + 1.0 / k2);
    if n.abs() < 1e-9 || m < 1e-9 {
        return base;
    }
    let e = m / n;
    let f = e / (e + ek);
    if f.is_finite() && f > 0.0 {
        base * f
    } else {
        base
    }
}

/// The axial resistance: pressed Nj,Rd of three T-stubs (6.2.8.2),
/// pulled both sides' FT,Rd; N.
pub fn axial(s: &Side, n: f64) -> f64 {
    if n > 0.0 {
        2.0 * s.ft
    } else {
        2.0 * s.fc + s.fc_web
    }
}

/// The pulled anchors' row force T, N (tab. 6.7's cases): the moment's
/// couple about the pressed side plus the axial force's share.
pub fn row_tension(s: &Side, n: f64, m: f64) -> f64 {
    let m = m.abs();
    if n > 0.0 && (m < 1e-9 || m / n < s.zt) {
        return n / 2.0 + m / (2.0 * s.zt);
    }
    let z = s.zt + s.zc;
    ((m + n * s.zc) / z).max(0.0)
}

/// The geometry of one plane: the column's size across it, its pressed
/// wall, the plate and bolts in its terms (mm).
struct Geo {
    /// The column's size in the plane (h for y), its flange thickness,
    /// the flange's length along the line square to it, the web's
    /// thickness (pulled) and webs.
    hc: f64,
    tf: f64,
    bf: f64,
    tw: f64,
    /// The plate along the plane and across it.
    lp: f64,
    bp: f64,
    /// The bolts: distance from the plate's end (along) and side
    /// (across), their spacing across.
    ex: f64,
    e: f64,
    w: f64,
}

fn geo(p: &BasePlate, s: &SectionData, plane: Plane) -> Result<Geo, String> {
    let mm = |v: f64| v * 1000.0;
    let (h, b, tw, tf) = (
        mm(s.h),
        mm(s.b),
        mm(s.tw),
        mm(if s.tf > 0.0 { s.tf } else { s.tw }),
    );
    if p.layout == AnchorLayout::Axis {
        return Err("kotvy v osi stĺpa: rameno pre ťah v kotvách nie je – kĺb".into());
    }
    match (s.shape, plane) {
        (Shape::I, Plane::Y) => Ok(Geo {
            hc: h,
            tf,
            bf: b,
            tw,
            lp: p.l,
            bp: p.b,
            ex: p.ex,
            e: p.e,
            w: p.b - 2.0 * p.e,
        }),
        (Shape::Hollow, Plane::Y) => Ok(Geo {
            hc: h,
            tf: tw,
            bf: b,
            tw: 2.0 * tw,
            lp: p.l,
            bp: p.b,
            ex: p.ex,
            e: p.e,
            w: p.b - 2.0 * p.e,
        }),
        (Shape::Hollow, Plane::Z) => Ok(Geo {
            hc: b,
            tf: tw,
            bf: h,
            tw: 2.0 * tw,
            lp: p.b,
            bp: p.l,
            ex: p.e,
            e: p.ex,
            w: p.l - 2.0 * p.ex,
        }),
        (Shape::I, Plane::Z) => Err(
            "slabá os I/H: tlačená je len hrana pásnic, model T-prierezu 6.2.8 nepasuje – uvažovaný kĺb"
                .into(),
        ),
        _ => Err("prierez nie je I/H ani obdĺžnikový dutý – pätka sa podľa 6.2.8 neurčí, uvažovaný kĺb".into()),
    }
}

fn num(v: f64, d: usize) -> String {
    jc::num(v, d)
}

/// The concentration factor kj = √(Ac1/Ac0) ≤ the norm's limit (STN EN
/// 1992-1-1 6.7, (6.63), obr. 6.29): Ac0 the plate (smaller than the
/// norm's beff·leff, so kj is less – on the safe side), Ac1 its like
/// centred in the foundation, as deep as it spreads.
fn kj(n: &Norm, p: &BasePlate) -> (f64, String) {
    if p.found_l <= 0.0 || p.found_b <= 0.0 {
        return (1.0, "základ nezadaný: kj = 1".into());
    }
    let mut k = (p.found_l / p.l).min(p.found_b / p.b).min(n.spread_max);
    if p.found_h > 0.0 {
        // h ≥ b2 − b1 and ≥ d2 − d1
        k = k.min(1.0 + p.found_h / p.l.max(p.b));
    } else {
        k = 1.0;
    }
    let k = k.max(1.0).min(n.frdu_k_max);
    (
        k,
        format!(
            "kj = √(Ac1/Ac0) = {} (Ac0 = doska {}×{} mm, Ac1 v základe {}×{}×{} mm, STN EN 1992-1-1 6.7)",
            num(k, 2),
            num(p.l, 0),
            num(p.b, 0),
            num(p.found_l, 0),
            num(p.found_b, 0),
            num(p.found_h, 0)
        ),
    )
}

/// The base in one plane: both sides' T-stubs (N, mm), or why hinged.
pub fn side(
    n: &Norm,
    p: &BasePlate,
    s: &SectionData,
    plane: Plane,
    fjd: f64,
) -> Result<Side, String> {
    let g = geo(p, s, plane)?;
    let mut how = vec![];
    let tp = p.t;
    // ---- pressed: T-stub round the flange (6.2.5), c (6.5)
    let c = tp * (n.fy_plate / (3.0 * fjd * n.gm0)).sqrt();
    let area = |c: f64| {
        let out = c.min(((g.lp - g.hc) / 2.0).max(0.0));
        let inn = c.min(((g.hc - 2.0 * g.tf) / 2.0).max(0.0));
        let beff = g.tf + out + inn;
        let leff = g.bf + 2.0 * c.min(((g.bp - g.bf) / 2.0).max(0.0));
        (beff, leff)
    };
    let (beff, leff) = area(c);
    let fc_pl = fjd * beff * leff;
    // the column's flange and web in compression (6.2.6.7): Mc,Rd/(h − tf),
    // Mc,Rd elastic (on the safe side, any class)
    let w = match plane {
        Plane::Y => s.wy,
        Plane::Z => s.wz,
    } * 1e9;
    let fc_fc = w * n.fy_col / n.gm0 / (g.hc - g.tf);
    let fc = fc_pl.min(fc_fc);
    how.push(format!(
        "tlak: c = {} mm (6.5), beff × leff = {} × {} mm, Fc,pl,Rd = {} kN; pásnica a stojina Fc,fc,Rd = {} kN (6.2.6.7); FC,Rd = {} kN",
        num(c, 1),
        num(beff, 0),
        num(leff, 0),
        num(fc_pl / 1000.0, 1),
        num(fc_fc / 1000.0, 1),
        num(fc / 1000.0, 1)
    ));
    // the web's T-stub between the flanges (6.2.8.2, obr. 6.19)
    let web_len = (g.hc - 2.0 * g.tf - 2.0 * c).max(0.0);
    let fc_web = fjd * web_len * (g.tw + 2.0 * c).min(g.bp);
    // ---- pulled: the bolt row past the flange (fig. 6.10, tab. 6.6)
    let zt = g.lp / 2.0 - g.ex;
    let x = zt - g.hc / 2.0;
    let mx = x - n.m_weld * p.weld_a * 2f64.sqrt();
    if mx <= 0.0 {
        return Err(format!(
            "kotvy nie sú za pásnicou (mx = {} mm) – uvažovaný kĺb",
            num(mx, 1)
        ));
    }
    let (ex, e, wb, bp) = (g.ex, g.e, g.w, g.bp);
    let pi = std::f64::consts::PI;
    let cp = (2.0 * pi * mx).min(pi * mx + wb).min(pi * mx + 2.0 * e);
    let nc = (4.0 * mx + 1.25 * ex)
        .min(e + 2.0 * mx + 0.625 * ex)
        .min(0.5 * bp)
        .min(0.5 * wb + 2.0 * mx + 0.625 * ex);
    let leff1 = nc.min(cp);
    let leff2 = nc;
    let mpl1 = 0.25 * leff1 * tp * tp * n.fy_plate / n.gm0;
    let mpl2 = 0.25 * leff2 * tp * tp * n.fy_plate / n.gm0;
    let nn = ex.min(n.n_max_m * mx);
    let ft1 = n.ft_rd();
    let sum_ft = 2.0 * ft1;
    let lb = n.lb_d * n.d + p.grout + tp + n.washer + n.nut_m / 2.0;
    let lb_star = n.lb_star * mx.powi(3) * n.a_s * 2.0 / (leff1 * tp.powi(3));
    let prying = lb <= lb_star;
    let (ft_pl, mode) = if prying {
        let f1 = 4.0 * mpl1 / mx;
        let f2 = (2.0 * mpl2 + nn * sum_ft) / (mx + nn);
        let f3 = sum_ft;
        let v = f1.min(f2).min(f3);
        let m = if v == f1 {
            "1"
        } else if v == f2 {
            "2"
        } else {
            "3"
        };
        (
            v,
            format!(
                "s páčením (Lb {} ≤ Lb* {} mm): 1: {}, 2: {}, 3: {} kN; rozhoduje spôsob {m}",
                num(lb, 0),
                num(lb_star, 0),
                num(f1 / 1000.0, 1),
                num(f2 / 1000.0, 1),
                num(f3 / 1000.0, 1)
            ),
        )
    } else {
        let f12 = 2.0 * mpl1 / mx;
        let f3 = sum_ft;
        let v = f12.min(f3);
        let m = if v == f12 { "1-2" } else { "3" };
        (
            v,
            format!(
                "bez páčenia (Lb {} > Lb* {} mm): 1-2: {}, 3: {} kN; rozhoduje spôsob {m}",
                num(lb, 0),
                num(lb_star, 0),
                num(f12 / 1000.0, 1),
                num(f3 / 1000.0, 1)
            ),
        )
    };
    // the column's web in tension (6.2.6.3), ω = 1 (no shear in its panel)
    let ft_wc = leff1 * g.tw * n.fy_col / n.gm0;
    let ft = ft_pl.min(ft_wc);
    how.push(format!(
        "ťah: mx = {} mm, ex = {} mm, w = {} mm, leff,1 = {} / leff,2 = {} mm (tab. 6.6), n = {} mm; tab. 6.2 {}; stojina Ft,wc,Rd = {} kN (6.2.6.3, ω = 1); FT,Rd = {} kN",
        num(mx, 1),
        num(ex, 0),
        num(wb, 0),
        num(leff1, 0),
        num(leff2, 0),
        num(nn, 1),
        mode,
        num(ft_wc / 1000.0, 1),
        num(ft / 1000.0, 1)
    ));
    // ---- stiffness (tab. 6.11): c = 1,25·tp for k13 (pozn. 1)
    let (b13, l13) = area(n.c_stiff * tp);
    let k13 = n.ecm * (b13 * l13).sqrt() / (n.k13 * n.e);
    let (c15, c16) = if prying {
        (n.k15.0, n.k16.0)
    } else {
        (n.k15.1, n.k16.1)
    };
    let k15 = c15 * leff1 * tp.powi(3) / mx.powi(3);
    let k16 = c16 * n.a_s / lb;
    // in series: one row's plate and bolts carry the same force (6.3.1(4))
    let kt = 1.0 / (1.0 / k15 + 1.0 / k16);
    how.push(format!(
        "tuhosť: k13 = {} mm (beff × leff = {} × {} pri c = {}·tp), k15 = {} mm, k16 = {} mm, kT = {} mm (sériovo)",
        num(k13, 2),
        num(b13, 0),
        num(l13, 0),
        num(n.c_stiff, 2),
        num(k15, 2),
        num(k16, 3),
        num(kt, 3)
    ));
    Ok(Side {
        ft,
        fc,
        fc_web,
        zt,
        zc: g.hc / 2.0 - g.tf / 2.0,
        kt,
        kc: k13,
        how,
    })
}

/// The forces at the column's foot in one ULS combination: N (tension
/// +), Vy, Vz, My, Mz in the column's own axes; kN, kNm.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Foot {
    pub combo: usize,
    pub n: f64,
    pub vy: f64,
    pub vz: f64,
    pub my: f64,
    pub mz: f64,
}

/// The whole base of one column.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BaseCheck {
    pub plate: BasePlate,
    /// fjd, MPa, and how.
    pub fjd: f64,
    pub info: Vec<String>,
    pub axes: [Axis; 2],
    pub lines: Vec<BoltLine>,
    pub util: f64,
    pub notes: Vec<String>,
    pub missing: Vec<String>,
}

/// What to know of the plate drawn under a column's foot: whence its sizes
/// are, or why it is not taken.
pub fn foot_notes(f: &creabim_core::baseplate::Foot) -> Vec<String> {
    use creabim_core::baseplate::Refusal;
    let size = |l: f64, b: f64, t: f64| format!("{} × {} × {} mm", num(l, 0), num(b, 0), num(t, 0));
    let follows = f.plate.as_ref().is_some_and(|p| p.drawn);
    let mut out = vec![];
    match &f.drawn {
        Some(Ok(d)) if follows => {
            out.push(format!(
                "Rozmery pätnej dosky sú z nakresleného plechu „{}“: {}.",
                d.name,
                size(d.full.0, d.full.1, d.t)
            ));
            if d.off_centre() {
                out.push(format!(
                    "Stĺp nestojí v strede plechu: počíta sa len jeho súmerná časť okolo stĺpa {} (na strane bezpečnosti), kotvy sa merajú od jej okrajov.",
                    size(d.l, d.b, d.t)
                ));
            }
            if d.grade.is_none() {
                out.push(format!(
                    "Materiál plechu neuvádza triedu ocele, počíta sa {} z vlastností stĺpa.",
                    f.plate.as_ref().map_or("", |p| p.grade.as_str())
                ));
            }
            if d.holes {
                out.push("Otvory nakreslené v plechu sa neodpočítavajú.".into());
            }
        }
        Some(Ok(d)) => {
            if let Some(p) = &f.plate {
                let same = (p.l - d.l).abs() < 1.0
                    && (p.b - d.b).abs() < 1.0
                    && (p.t - d.t).abs() < 0.5
                    && d.grade.as_ref().is_none_or(|g| p.grade.trim() == g);
                if !same {
                    out.push(format!(
                        "Pod stĺpom je nakreslený iný plech „{}“ {}{}, počíta sa doska zadaná vo vlastnostiach stĺpa.",
                        d.name,
                        size(d.full.0, d.full.1, d.t),
                        d.grade.as_ref().map_or(String::new(), |g| format!(" {g}"))
                    ));
                }
            }
        }
        Some(Err((name, why))) => {
            let why = match why {
                Refusal::NotRectangle => "nie je obdĺžnik".to_string(),
                Refusal::Sloped => "je v sklone".into(),
                Refusal::Turned => "je natočený voči prierezu stĺpa".into(),
                Refusal::TooThick => format!(
                    "je hrubší ako {} mm (STN EN 1993-1-1, tab. 5.1)",
                    num(creabim_core::baseplate::MAX_T * 1000.0, 0)
                ),
                Refusal::TooSmall => "neprekrýva celý prierez stĺpa".into(),
                Refusal::Shared(n) => format!(
                    "nesie {n} stĺpy, STN EN 1993-1-8 (6.2.8) rieši dosku pod jedným stĺpom"
                ),
                Refusal::Apart(d) if *d > 0.0 => {
                    format!("leží {} mm pod pätou stĺpa", num(d * 1000.0, 0))
                }
                Refusal::Apart(d) => format!("leží {} mm nad pätou stĺpa", num(-d * 1000.0, 0)),
            };
            out.push(format!(
                "Nakreslený plech „{name}“ sa neprevzal ako pätná doska: {why}.{}",
                if follows {
                    " Platia jeho posledné uložené rozmery."
                } else {
                    ""
                }
            ));
        }
        None if follows => out.push(
            "Nakreslený plech pod stĺpom už nie je, platia jeho posledné uložené rozmery.".into(),
        ),
        None => {}
    }
    if f.assumed {
        out.push("Kotvy, zvar, podliatie a betón základu nie sú zadané: počíta sa s predvolenými hodnotami programu – skontroluj ich vo vlastnostiach stĺpa.".into());
    }
    out
}

/// Prepare a base (its T-stubs and class), before the frame is solved:
/// `lc` the column's length, m; `i` its Iy, Iz, m⁴; `e` E, MPa.
pub fn prepare(
    p: &BasePlate,
    s: &SectionData,
    grade: &str,
    lc: f64,
    tables: &[ParamTable],
    e: f64,
) -> BaseCheck {
    let mut out = BaseCheck {
        plate: p.clone(),
        ..Default::default()
    };
    let n = match Norm::of(tables, p, grade, s.tf.max(s.tw), e) {
        Ok(n) => n,
        Err(miss) => {
            out.missing = miss;
            for a in out.axes.iter_mut() {
                a.class = Class::Pinned;
                a.why = "chýbajú hodnoty noriem".into();
            }
            return out;
        }
    };
    let (k, how) = kj(&n, p);
    out.fjd = n.beta_j * k * n.fcd;
    out.info.push(format!(
        "fjd = βj · kj · fcd = {} · {} · {} = {} MPa (6.2.5(7)); {how}",
        num(n.beta_j, 3),
        num(k, 2),
        num(n.fcd, 2),
        num(out.fjd, 2)
    ));
    if p.grout > n.beta_j_grout_t * p.l.min(p.b) {
        out.notes.push(format!(
            "Podliatie {} mm je hrubšie ako {}·{} mm: βj = 2/3 podľa 6.2.5(7) neplatí – zmenši podliatie.",
            num(p.grout, 0),
            num(n.beta_j_grout_t, 1),
            num(p.l.min(p.b), 0)
        ));
    }
    out.notes.push(if p.grout > n.grout_50 {
        format!(
            "Podliatie nad {} mm: pevnosť podlievky aspoň ako betón základu (6.2.5(7)).",
            num(n.grout_50, 0)
        )
    } else {
        "Predpoklad: charakteristická pevnosť podlievky ≥ 0,2·fck základu (6.2.5(7)).".into()
    });
    if p.end == AnchorEnd::Hook && n.fyb > n.hook_fyb_max {
        out.notes.push(format!(
            "Kotva s hákom len pre fyb ≤ {} MPa (6.2.6.12(5)); trieda {} má fyb = {} MPa – zvoľ kotevnú podložku.",
            num(n.hook_fyb_max, 0),
            p.class,
            num(n.fyb, 0)
        ));
    }
    out.notes.push(match p.end {
        AnchorEnd::WasherPlate => "Kotvy s kotevnou podložkou: súdržnosť sa neuvažuje (6.2.6.12(6)); vytrhnutie kužeľa betónu a pretlačenie pod podložkou podľa STN EN 1992-4 – norma nie je v podkladoch, neposúdené.".into(),
        AnchorEnd::Hook => "Kotvy s hákom: kotevná dĺžka podľa STN EN 1992-1-1 (6.2.6.12(5)) – pre závitovú tyč (nie rebierkovú) norma súdržnosť nedáva, neposúdené.".into(),
    });
    // cast into the slab: the column's length in it over the plate
    let embed = (p.encased - p.grout - p.t).max(0.0);
    let mm4 = 1e12;
    for (k, plane) in [Plane::Y, Plane::Z].into_iter().enumerate() {
        let ic = match plane {
            Plane::Y => s.iy,
            Plane::Z => s.iz,
        } * mm4;
        let a = &mut out.axes[k];
        a.rigid_limit = n.rigid_k * e * ic / (lc * 1000.0) / 1e6;
        match side(&n, p, s, plane, out.fjd) {
            Ok(sd) => {
                a.sj_pure = sj_ini(&sd, 0.0, 1.0, e) / 1e6;
                a.class = if a.sj_pure >= a.rigid_limit {
                    Class::Rigid
                } else {
                    Class::SemiRigid
                };
                a.side = Some(sd);
            }
            Err(why) => {
                a.class = Class::Pinned;
                a.why = why;
            }
        }
        if p.encased > 0.0 {
            let (h, b) = match plane {
                Plane::Y => (s.h, s.b),
                Plane::Z => (s.b, s.h),
            };
            let (h, b) = (h * 1000.0, b * 1000.0);
            if embed >= n.pocket_l_h * h {
                a.pocket = Some((embed, b, h));
                a.class = Class::Rigid;
                a.why = format!(
                    "zaliata v doske: kalich s hladkými stenami (STN EN 1992-1-1 10.9.6.3), l = {} mm ≥ {}·h = {} mm",
                    num(embed, 0),
                    num(n.pocket_l_h, 1),
                    num(n.pocket_l_h * h, 0)
                );
                // as good as fixed, for a plane beside a sprung one
                a.sj_pure = a.rigid_limit * 1000.0;
            } else {
                out.notes.push(format!(
                    "Rovina {}: zaliatie v doske {} mm sa nezapočítalo – dĺžka stĺpa v doske nad pätnou doskou l = {} mm < {}·h = {} mm (STN EN 1992-1-1 10.9.6.3(1)); pätka podľa STN EN 1993-1-8.",
                    plane.name(),
                    num(p.encased, 0),
                    num(embed, 0),
                    num(n.pocket_l_h, 1),
                    num(n.pocket_l_h * h, 0)
                ));
            }
        }
    }
    if out.axes.iter().any(|a| a.pocket.is_some()) {
        out.notes.push("Kalich v doske: pozor na výstuž dosky pre F1 pri hornom okraji, prenos F1 doskou do základu a pretlačenie (10.9.6.3(3)) – neposudzuje sa; betón dosky uvažovaný ako betón základu. Trenie μ (≤ 0,3) sa neuvažuje (na strane bezpečnosti).".into());
    }
    out
}

/// The stiffness for the frame per plane, kNm/rad (5.1.2): Sj,ini at
/// each combination's forces, divided by η where |M| > 2/3·Mj,Rd; the
/// least over the combinations. Rigid: none (fixed). Hinged: 0.
pub fn springs(b: &BaseCheck, feet: &[Foot], n: &Norm) -> [Option<f64>; 2] {
    let mut out = [Some(0.0), Some(0.0)];
    for (k, a) in b.axes.iter().enumerate() {
        let Some(sd) = &a.side else { continue };
        if a.class == Class::Rigid {
            out[k] = None;
            continue;
        }
        let mut least = a.sj_pure;
        for f in feet {
            let m = if k == 0 { f.my } else { f.mz } * 1e6;
            let nn = f.n * 1e3;
            let mut sj = sj_ini(sd, nn, m, n.e) / 1e6;
            let mj = mj_rd(sd, nn, m);
            if m.abs() > n.mu_from * mj {
                sj /= n.eta;
            }
            least = least.min(sj);
        }
        out[k] = Some(least);
    }
    out
}

/// Check the base for the feet's forces of the ULS combinations (after
/// the frame): moments, axial force, shear, anchors.
pub fn check(
    b: &mut BaseCheck,
    feet: &[Foot],
    tables: &[ParamTable],
    s: &SectionData,
    grade: &str,
    e: f64,
    names: &[String],
) {
    let n = match Norm::of(tables, &b.plate, grade, s.tf.max(s.tw), e) {
        Ok(n) => n,
        Err(_) => return,
    };
    let p = b.plate.clone();
    let push = |b: &mut BaseCheck, what: String, ed: String, rd: String, u: f64| {
        b.util = b.util.max(if u.is_finite() { u } else { 0.0 });
        b.lines.push(BoltLine {
            what,
            ed,
            rd,
            util: u,
            ok: u <= 1.0 + 1e-9,
        });
    };
    let cname = |c: usize| names.get(c).cloned().unwrap_or_default();
    // ---- moments and axial force, per combination: the worst
    let mut worst: Option<(f64, String, String, String)> = None;
    for f in feet {
        let nn = f.n * 1e3;
        let mut parts = vec![];
        let mut u = 0.0;
        let both = [f.my, f.mz]
            .iter()
            .zip(&b.axes)
            .filter(|(m, a)| a.side.is_some() && a.pocket.is_none() && m.abs() >= 0.01)
            .count()
            == 2;
        for (k, a) in b.axes.iter().enumerate() {
            let m = if k == 0 { f.my } else { f.mz };
            let Some(sd) = &a.side else { continue };
            if a.pocket.is_some() {
                continue;
            }
            let mm = m * 1e6;
            let mut mj = mj_rd(sd, nn, mm);
            if both {
                // two planes at once: each with the axial force only where it
                // takes away (on the safe side; the norm gives no rule)
                mj = mj.min(mj_rd(sd, 0.0, mm));
            }
            if m.abs() >= 0.01 {
                let uk = mm.abs() / mj;
                u += uk;
                parts.push(format!(
                    "M{} = {} / Mj,Rd = {} kNm",
                    a_name(k),
                    num(m.abs(), 2),
                    num(mj / 1e6, 2)
                ));
            }
        }
        // the axial force alone (6.2.8.2 / both sides pulled)
        if let Some(sd) = b.axes.iter().find_map(|a| a.side.as_ref()) {
            let nr = axial(sd, nn);
            let un = nn.abs() / nr;
            if un > u {
                u = un;
                parts = vec![format!(
                    "N = {} / Nj,Rd = {} kN",
                    num(f.n, 2),
                    num(nr / 1000.0, 1)
                )];
            }
        }
        if worst.as_ref().is_none_or(|w| u > w.0) {
            worst = Some((
                u,
                cname(f.combo),
                parts.join(", "),
                format!("N = {} kN", num(f.n, 2)),
            ));
        }
    }
    if let Some((u, c, parts, nline)) = worst {
        if !parts.is_empty() {
            push(
                b,
                format!("Pätka – ohyb a osová sila (6.2.8, tab. 6.7), {c}, {nline}"),
                parts,
                "Σ ≤ 1".into(),
                u,
            );
        }
    }
    // ---- the pocket (10.9.6.3, obr. 10.7 b): F1 at a·l under the top,
    // F2 at a·l over the bottom; F1·(1 − 2a)·l = M + Fh·(1 − a)·l, F2 =
    // F1 − Fh; each pressing the slab's concrete over 2·a·l × b (6.7,
    // Ac1 = Ac0 on the safe side)
    let axes = b.axes.clone();
    for (k, a) in axes.iter().enumerate() {
        let Some((l, bw, _)) = a.pocket else { continue };
        let mut worst: Option<(f64, Foot, f64, f64)> = None;
        for f in feet {
            let (m, fh) = if k == 0 { (f.my, f.vz) } else { (f.mz, f.vy) };
            let (m, fh) = (m.abs() * 1e6, fh.abs() * 1e3);
            let f1 = (m + fh * (1.0 - n.pocket_a) * l) / ((1.0 - 2.0 * n.pocket_a) * l);
            let f2 = (f1 - fh).max(0.0);
            let rd = n.fcd * 2.0 * n.pocket_a * l * bw;
            let u = f1.max(f2) / rd;
            if worst.is_none_or(|w| u > w.0) {
                worst = Some((u, *f, f1, rd));
            }
        }
        if let Some((u, f, f1, rd)) = worst {
            push(
                b,
                format!(
                    "Kalich v doske, rovina {} (STN EN 1992-1-1 10.9.6.3, 6.7), {}: l = {} mm, otlačenie {} × {} mm, fcd = {} MPa",
                    a_name(k),
                    cname(f.combo),
                    num(l, 0),
                    num(2.0 * n.pocket_a * l, 0),
                    num(bw, 0),
                    num(n.fcd, 2)
                ),
                format!("F1 = {} kN", num(f1 / 1000.0, 2)),
                format!("FRdu = {} kN", num(rd / 1000.0, 2)),
                u,
            );
        }
    }
    let pocketed = b.axes.iter().all(|a| a.pocket.is_some());
    // ---- shear: Fv,Rd = Ff,Rd + n·Fvb,Rd (6.2.2(8)); in a pocket both
    // ways the slab takes it (F1, F2)
    let count = p.layout.count() as f64;
    let fvb = if p.oversized {
        0.0
    } else {
        let f1 = n.alpha_v * n.fub * n.a_s / n.gm2;
        let ab = n.alpha_b.0 - n.alpha_b.1 * n.fyb;
        if n.fyb < n.fyb_range.0 || n.fyb > n.fyb_range.1 {
            b.notes.push(format!(
                "αb (6.2.2(7)) platí pre {} ≤ fyb ≤ {} MPa; trieda {} má fyb = {} MPa.",
                num(n.fyb_range.0, 0),
                num(n.fyb_range.1, 0),
                p.class,
                num(n.fyb, 0)
            ));
        }
        let f2 = ab * n.fub * n.a_s / n.gm2;
        f1.min(f2)
    };
    let mut worst_v: Option<(f64, Foot, f64, f64)> = None;
    for f in feet.iter().filter(|_| !pocketed) {
        let v = f.vy.hypot(f.vz) * 1e3;
        let ff = jc::friction(n.cf_d, f.n) * 1e3;
        let rd = ff + count * fvb;
        let u = if v < 1e-6 { 0.0 } else { v / rd };
        if worst_v.is_none_or(|w| u > w.0) {
            worst_v = Some((u, *f, ff, rd));
        }
    }
    if let Some((u, f, ff, rd)) = worst_v {
        push(
            b,
            format!(
                "Šmyk pätky Fv,Rd = Ff,Rd + n·Fvb,Rd (6.2.2(8)), {}: Ff,Rd = {} kN, Fvb,Rd = {} kN × {}{}",
                cname(f.combo),
                num(ff / 1000.0, 2),
                num(fvb / 1000.0, 2),
                count,
                if p.oversized { " (zväčšené otvory: kotvy šmyk neprenášajú, 6.2.2(5))" } else { "" }
            ),
            format!("{} kN", num(f.vy.hypot(f.vz), 2)),
            format!("{} kN", num(rd / 1000.0, 2)),
            u,
        );
    }
    // ---- one anchor: tension, and shear with tension (tab. 3.4)
    let ft1 = n.ft_rd();
    let mut worst_a: Option<(f64, f64, f64, usize)> = None;
    for f in feet {
        let nn = f.n * 1e3;
        let mut t: f64 = 0.0;
        for (k, a) in b.axes.iter().enumerate() {
            let Some(sd) = &a.side else { continue };
            let m = if a.pocket.is_some() {
                0.0
            } else if k == 0 {
                f.my * 1e6
            } else {
                f.mz * 1e6
            };
            t = t.max(row_tension(sd, nn, m) / 2.0);
        }
        if b.axes.iter().all(|a| a.side.is_none()) && nn > 0.0 {
            t = nn / count;
        }
        let v = f.vy.hypot(f.vz) * 1e3;
        let vb = if pocketed {
            0.0
        } else if fvb > 0.0 {
            (v - jc::friction(n.cf_d, f.n) * 1e3).max(0.0) / count
        } else {
            0.0
        };
        let u = if fvb > 0.0 {
            vb / fvb + t / (n.combined * ft1)
        } else {
            t / ft1
        };
        if worst_a.is_none_or(|w| u > w.0) {
            worst_a = Some((u, t, vb, f.combo));
        }
    }
    if let Some((u, t, vb, c)) = worst_a {
        push(
            b,
            format!(
                "Kotva {} {} – ťah a šmyk (tab. 3.4), {}: Ft,Rd = {} kN, Fvb,Rd = {} kN",
                p.size,
                p.class,
                cname(c),
                num(ft1 / 1000.0, 2),
                num(fvb / 1000.0, 2)
            ),
            format!(
                "Ft = {} kN, Fv = {} kN",
                num(t / 1000.0, 2),
                num(vb / 1000.0, 2)
            ),
            if fvb > 0.0 {
                format!("Fv/Fvb,Rd + Ft/({}·Ft,Rd) ≤ 1", num(n.combined, 1))
            } else {
                "Ft ≤ Ft,Rd".into()
            },
            u,
        );
    }
}

fn a_name(k: usize) -> &'static str {
    if k == 0 {
        "y"
    } else {
        "z"
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use creabim_core::fireparams;

    /// Made-up values in the norm's places (not the norm's own: the method
    /// only), round numbers so the hand sums are easy.
    pub fn tables() -> Vec<ParamTable> {
        fireparams::parse(
            "#table stat_steel_gamma\n#columns key\tvalue\ttext\ngamma_M0\t1,00\t\ngamma_M2\t1,25\t\n\
             #table stat_steel_strength\n#columns key\tfy_40\tfu_40\tfy_80\tfu_80\ttext\nS235\t235\t360\t215\t360\t\n\
             #table stat_steel_bolt\n#columns key\tfyb\tfub\talpha_v_thread\ttext\n4.6\t240\t400\t0,6\t\n\
             #table stat_steel_bolt_size\n#columns key\td\tAs\tdm\ttext\nM16\t16\t157\t25\t\n\
             #table stat_steel_bolt_dims\n#columns key\tP\tm\th_washer\ttext\nM16\t2\t14,8\t3\t\n\
             #table stat_steel_bolt_res\n#columns key\tvalue\ttext\nk2\t0,9\t\ncombined_t_factor\t1,4\t\n\
             #table stat_concrete\n#columns key\tfck\tfck_cube\tfcm\tfctm\tEcm\ttext\nC20/25\t20\t25\t28\t2,2\t30\t\n\
             #table stat_concrete_gamma\n#columns key\tvalue\ttext\ngamma_c\t1,50\t\nalpha_cc\t1,00\t\n\
             #table stat_steel_base\n#columns key\tvalue\ttext\nCf_d\t0,20\t\nbeta_j\t2/3\t\nbeta_j_grout_t\t0,2\t\ngrout_50\t50\t\n\
             FRdu_k_max\t3,0\t\nAc1_spread_max\t3\t\nalpha_b_a\t0,44\t\nalpha_b_b\t0,0003\t\nanchor_fyb_min\t235\t\nanchor_fyb_max\t640\t\n\
             n_max_m\t1,25\t\nm_weld\t0,8\t\nc_stiff\t1,25\t\nk13\t1,275\t\nk15_prying\t0,85\t\nk15_free\t0,425\t\n\
             k16_prying\t1,6\t\nk16_free\t2,0\t\nLb_star\t8,8\t\nLb_anchor_d\t8\t\neta_base\t3\t\npsi_base\t2,7\t\nmu_from\t2/3\t\nhook_fyb_max\t300\t\npocket_l_h\t1,2\t\npocket_a\t0,1\t\n\
             #table stat_steel_joint_class\n#columns key\tvalue\ttext\nbase_rigid_k\t30\t\n",
        )
    }

    fn hea160() -> SectionData {
        creabim_core::framing::section("HEA 160").expect("HEA 160")
    }

    #[test]
    fn a_fraction_in_a_cell() {
        let t = tables();
        assert!((frac(&t, T_BASE, "beta_j").unwrap() - 2.0 / 3.0).abs() < 1e-12);
        assert_eq!(frac(&t, T_BASE, "Cf_d"), Some(0.2));
    }

    /// HEA 160 on P 320 × 220 × 20 with 4 × M16 4.6 past the flanges, by
    /// hand: fcd = 20/1,5 = 13,33; kj 1 → fjd = 8,89 MPa;
    /// c = 20·√(235/(3·8,89)) = 59,4 mm.
    #[test]
    fn the_t_stubs_by_hand() {
        let t = tables();
        let s = hea160();
        let p = BasePlate {
            l: 320.0,
            b: 220.0,
            t: 20.0,
            ex: 40.0,
            e: 40.0,
            weld_a: 5.0,
            grout: 30.0,
            ..BasePlate::default()
        };
        let b = prepare(&p, &s, "S235", 3.0, &t, 210000.0);
        assert!(b.missing.is_empty(), "{:?}", b.missing);
        assert!((b.fjd - 2.0 / 3.0 * 20.0 / 1.5).abs() < 1e-9);
        let sd = b.axes[0].side.as_ref().expect("strong axis");
        // zt = 160 − 40 = 120; x = 120 − 76 = 44; mx = 44 − 0,8·5·√2 = 38,34
        assert!((sd.zt - 120.0).abs() < 1e-9);
        let mx = 44.0 - 0.8 * 5.0 * 2f64.sqrt();
        // leff: cp = min(2π·mx, π·mx + 140, π·mx + 80) = π·mx + 80 = 200,4
        // nc = min(4mx + 50, 40 + 2mx + 25, 110, 70 + 2mx + 25) = 110
        let leff1 = 110.0f64;
        let mpl = 0.25 * leff1 * 400.0 * 235.0;
        // Lb = 8·16 + 30 + 20 + 3 + 7,4 = 188,4; Lb* = 8,8·mx³·157·2/(110·8000)
        let lb_star = 8.8 * mx.powi(3) * 157.0 * 2.0 / (110.0 * 8000.0);
        assert!(188.4 > lb_star);
        // no prying: min(2·Mpl/mx, 2·Ft,Rd) ; Ft,Rd = 0,9·400·157/1,25
        let ft = 0.9 * 400.0 * 157.0 / 1.25;
        let want = (2.0 * mpl / mx).min(2.0 * ft);
        assert!((sd.ft - want).abs() < 1.0, "{} {}", sd.ft, want);
        // zc = 76 − 4,5
        assert!((sd.zc - 71.5).abs() < 1e-9);
        // c = 59,4: beff = 9 + min(c, 80) + min(c, 71) = 127,8;
        // leff = 160 + 2·min(c, 30) = 220
        let c = 20.0 * (235.0f64 / (3.0 * b.fjd)).sqrt();
        let fc = b.fjd * (9.0 + c + c) * 220.0;
        assert!((sd.fc - fc).abs() < 1.0, "{} {}", sd.fc, fc);
        // the weak axis of an I: hinged
        assert_eq!(b.axes[1].class, Class::Pinned);
    }

    /// Tab. 6.7 at its limits: pure moment = min(FT, FC)·z; pressed hard,
    /// both sides pressed; pulled, both sides pulled.
    #[test]
    fn moment_resistance_cases() {
        let s = Side {
            ft: 100e3,
            fc: 300e3,
            fc_web: 0.0,
            zt: 120.0,
            zc: 70.0,
            kt: 1.0,
            kc: 10.0,
            how: vec![],
        };
        assert!((mj_rd(&s, 0.0, 1.0) - 100e3 * 190.0).abs() < 1e-6);
        // a small compression helps the moment (e ≤ −zc: left pulled)
        let m1 = mj_rd(&s, -50e3, 20e6);
        assert!(m1 > 100e3 * 190.0, "{m1}");
        // tension takes it away
        assert!(mj_rd(&s, 50e3, 20e6) < 100e3 * 190.0);
        // proportional: at e = −zc/2 both pressed, Mj = FC·2zc/3
        let m2 = mj_rd(&s, -100e3, 3.5e6);
        assert!((m2 - 300e3 * 140.0 / 3.0).abs() < 1.0, "{m2}");
    }

    /// Tab. 6.12 at N = 0: E·z²/(1/kT + 1/kC).
    #[test]
    fn stiffness_at_moment_alone() {
        let s = Side {
            ft: 1.0,
            fc: 1.0,
            fc_web: 0.0,
            zt: 120.0,
            zc: 70.0,
            kt: 2.0,
            kc: 8.0,
            how: vec![],
        };
        let want = 210000.0 * 190.0f64.powi(2) / (0.5 + 0.125);
        assert!((sj_ini(&s, 0.0, 1e6, 210000.0) - want).abs() < 1e-3);
        // compression stiffens, tension softens
        assert!(sj_ini(&s, -100e3, 10e6, 210000.0) > want);
        assert!(sj_ini(&s, 10e3, 10e6, 210000.0) < want);
    }

    /// An SHS 100 cast 150 mm into the slab over a 15 mm plate on 20 mm
    /// of grout: l = 115 ≥ 1,2·100 fails, so not a pocket; 200 mm of
    /// slab gives l = 165 mm: a pocket both ways, rigid, F1 by hand.
    #[test]
    fn a_plate_cast_into_the_slab_is_a_pocket() {
        let s = creabim_core::framing::section("SHS 100×100×4")
            .or_else(|| creabim_core::framing::section("SHS 100x100x4"))
            .expect("SHS 100×100×4");
        let mut p = BasePlate {
            l: 260.0,
            b: 260.0,
            t: 15.0,
            grout: 20.0,
            encased: 150.0,
            ..BasePlate::default()
        };
        let t = tables();
        let b = prepare(&p, &s, "S235", 3.0, &t, 210000.0);
        assert!(b.axes.iter().all(|a| a.pocket.is_none()));
        p.encased = 200.0;
        let mut b = prepare(&p, &s, "S235", 3.0, &t, 210000.0);
        assert!(b
            .axes
            .iter()
            .all(|a| a.pocket.is_some() && a.class == Class::Rigid));
        let foot = Foot {
            combo: 0,
            n: -10.0,
            vy: 0.0,
            vz: 2.0,
            my: 1.5,
            mz: 0.0,
        };
        check(&mut b, &[foot], &t, &s, "S235", 210000.0, &["K1".into()]);
        // F1 = (1,5e6 + 2000·0,9·165)/(0,8·165) = 13 614 N over 33 × 100 mm
        let f1 = (1.5e6 + 2000.0 * 0.9 * 165.0) / (0.8 * 165.0);
        let rd = 20.0 / 1.5 * 33.0 * 100.0;
        let l = b
            .lines
            .iter()
            .find(|l| l.what.contains("rovina y"))
            .expect("pocket y");
        assert!((l.util - f1 / rd).abs() < 1e-6, "{} {}", l.util, f1 / rd);
        // no moment line through the plate, no shear line
        assert!(b
            .lines
            .iter()
            .all(|l| !l.what.contains("tab. 6.7") || !l.ed.contains("My")));
        assert!(b.lines.iter().all(|l| !l.what.starts_with("Šmyk")));
    }

    /// Anchors on the axis: a hinge in both planes.
    #[test]
    fn anchors_on_the_axis_are_a_hinge() {
        let p = BasePlate {
            layout: AnchorLayout::Axis,
            ..BasePlate::default()
        };
        let b = prepare(&p, &hea160(), "S235", 3.0, &tables(), 210000.0);
        assert!(b.axes.iter().all(|a| a.class == Class::Pinned));
    }
}
