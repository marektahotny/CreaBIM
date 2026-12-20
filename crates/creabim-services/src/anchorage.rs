//! The design anchorage length lbd of a reinforcing bar by STN EN
//! 1992-1-1, 8.4 (George 2026-12-20 "začni ako navrhuješ"): the bond
//! stress fbd (8.2), the basic length lb,rqd (8.3), the coefficients
//! α1–α5 of tab. 8.2 with cd of fig. 8.3 and K of fig. 8.4, the limit
//! α2·α3·α5 ≥ 0,7 (8.5) and the least length lb,min (8.6, 8.7).
//!
//! Every value of the norm comes from the project's tables (private,
//! user licensed, pbs/statika-parametre.tsv); the formulas are the
//! norm's, written out here.

use crate::jointcheck::{num, BoltLine, BoltResult};
use crate::rclintel::{T_ANCHOR, T_DETAIL, T_STRAIN};
use crate::statics::{self, value};
use creabim_core::fireparams::ParamTable;
use serde::{Deserialize, Serialize};

/// The bar's shape at its end (fig. 8.1).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Shape {
    #[default]
    Straight,
    /// Bend or hook (fig. 8.1 b–d).
    Bent,
    /// Loop (fig. 8.3 c: cd = c).
    Loop,
}

impl Shape {
    pub const ALL: [Shape; 3] = [Shape::Straight, Shape::Bent, Shape::Loop];

    pub fn label(self) -> &'static str {
        match self {
            Shape::Straight => "Straight bar",
            Shape::Bent => "Bend or hook",
            Shape::Loop => "Loop",
        }
    }
}

/// Where the transverse bar lies against the anchored one (fig. 8.4).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Transverse {
    /// In the corner of a link: K = 0,1.
    Corner,
    /// Beside the bar, not in a corner: K = 0,05.
    Side,
    /// Away from the bar: K = 0.
    #[default]
    None,
}

impl Transverse {
    pub const ALL: [Transverse; 3] = [Transverse::Corner, Transverse::Side, Transverse::None];

    pub fn label(self) -> &'static str {
        match self {
            Transverse::Corner => "In the corner of a link (K = 0,1)",
            Transverse::Side => "Beside the bar, not in a corner (K = 0,05)",
            Transverse::None => "Away from the bar (K = 0)",
        }
    }

    fn key(self) -> &'static str {
        match self {
            Transverse::Corner => "K_corner",
            Transverse::Side => "K_side",
            Transverse::None => "K_none",
        }
    }
}

/// The anchored bar typed by the designer.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Anchor {
    /// Concrete class (C20/25…), steel grade (B500B…).
    pub concrete: String,
    pub steel: String,
    /// Bar diameter, mm; a pair of bars of a welded fabric (φn = φ·√2,
    /// 8.4.3(4)).
    pub phi: f64,
    pub pair: bool,
    /// Good bond conditions (fig. 8.2): η1 = 1,0, else 0,7.
    pub good_bond: bool,
    pub compression: bool,
    pub shape: Shape,
    /// As,req / As,prov: σsd = fyd·ratio (8.4.3(2)).
    pub ratio: f64,
    /// Clear spacing of the bars a, side cover c1, cover c (fig. 8.3),
    /// mm.
    pub a: f64,
    pub c1: f64,
    pub c: f64,
    /// A beam (ΣAst,min = 0,25·As), else a slab (0).
    pub beam: bool,
    /// ΣAst of the transverse bars along lbd, mm², and where they lie.
    pub ast: f64,
    pub transverse: Transverse,
    /// A welded transverse bar (fig. 8.1 e): α4.
    pub welded: bool,
    /// The transverse pressure p in ULS along lbd, MPa.
    pub p: f64,
    /// The length available for the anchorage, mm; 0: not checked.
    pub available: f64,
}

impl Default for Anchor {
    fn default() -> Self {
        Self {
            concrete: "C20/25".into(),
            steel: "B500B".into(),
            phi: 12.0,
            pair: false,
            good_bond: true,
            compression: false,
            shape: Shape::Straight,
            ratio: 1.0,
            a: 50.0,
            c1: 30.0,
            c: 30.0,
            beam: true,
            ast: 0.0,
            transverse: Transverse::None,
            welded: false,
            p: 0.0,
            available: 0.0,
        }
    }
}

/// The values found, for a caller that wants them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Found {
    pub fbd: f64,
    pub lb_rqd: f64,
    pub alpha: [f64; 5],
    pub lb_min: f64,
    pub lbd: f64,
}

/// What a check could not take from the tables.
#[derive(Default)]
struct Miss(Vec<String>);

impl Miss {
    fn v(&mut self, tables: &[ParamTable], id: &str, key: &str, col: &str) -> f64 {
        match value(tables, id, key, col) {
            Some(x) => x,
            None => {
                let s = format!("{id}: {key} ({col})");
                if !self.0.contains(&s) {
                    self.0.push(s);
                }
                f64::NAN
            }
        }
    }
}

/// The anchorage: info, the lines, what the tables lack, and the values.
pub fn check(an: &Anchor, tables: &[ParamTable]) -> (BoltResult, Found) {
    let mut m = Miss::default();
    let mut out = BoltResult::default();
    let mut f = Found::default();
    let fck = m.v(tables, statics::T_CONCRETE, &an.concrete, "fck");
    // fctk,0,05 no higher than that of C60/75 (8.4.2(2))
    let concrete = if fck > 60.0 {
        "C60/75"
    } else {
        an.concrete.as_str()
    };
    let fctk = m.v(tables, T_STRAIN, concrete, "fctk005");
    let gamma_c = m.v(tables, statics::T_CONCRETE_GAMMA, "gamma_c", "value");
    let gamma_s = m.v(tables, statics::T_CONCRETE_GAMMA, "gamma_s", "value");
    let alpha_ct = m.v(tables, statics::T_CONCRETE_GAMMA, "alpha_ct", "value");
    let fyk = m.v(tables, statics::T_REBAR, &an.steel, "fyk");
    let fbd_c = m.v(tables, T_DETAIL, "fbd_coef", "value");
    let eta1 = m.v(
        tables,
        T_DETAIL,
        if an.good_bond {
            "eta1_good"
        } else {
            "eta1_other"
        },
        "value",
    );
    let eta2_lim = m.v(tables, T_DETAIL, "eta2_limit", "value");
    let lbmin_k = m.v(
        tables,
        T_DETAIL,
        if an.compression {
            "lb_min_c"
        } else {
            "lb_min_t"
        },
        "value",
    );
    let a = |m: &mut Miss, k: &str| m.v(tables, T_ANCHOR, k, "value");
    let a1_hook = a(&mut m, "alpha1_hook");
    let a2_coef = a(&mut m, "alpha2_coef");
    let a2_min = a(&mut m, "alpha2_min");
    let a3_min = a(&mut m, "alpha3_min");
    let a4_w = a(&mut m, "alpha4");
    let a5_coef = a(&mut m, "alpha5_coef");
    let a235_min = a(&mut m, "alpha235_min");
    let k = a(&mut m, an.transverse.key());
    let ast_min_k = a(
        &mut m,
        if an.beam {
            "Ast_min_beam"
        } else {
            "Ast_min_slab"
        },
    );
    if !m.0.is_empty() {
        out.missing = m.0;
        return (out, f);
    }
    let phi = if an.pair {
        an.phi * 2f64.sqrt()
    } else {
        an.phi
    };
    let fctd = alpha_ct * fctk / gamma_c;
    let eta2 = if an.phi <= eta2_lim {
        1.0
    } else {
        (132.0 - an.phi) / 100.0
    };
    let fbd = fbd_c * eta1 * eta2 * fctd;
    let fyd = fyk / gamma_s;
    let ratio = an.ratio.clamp(0.0, 1.0);
    let sigma = fyd * ratio;
    let lb_rqd = phi / 4.0 * sigma / fbd;
    out.info.push(format!(
        "fctd = αct·fctk,0,05/γc = {}·{}/{} = {} MPa{}; η1 = {}, η2 = {}; fbd = {}·η1·η2·fctd = {} MPa (8.2).",
        num(alpha_ct, 2),
        num(fctk, 2),
        num(gamma_c, 2),
        num(fctd, 3),
        if fck > 60.0 { " (fctk,0,05 ako C60/75)" } else { "" },
        num(eta1, 1),
        num(eta2, 2),
        num(fbd_c, 2),
        num(fbd, 3)
    ));
    out.info.push(format!(
        "σsd = fyd·As,req/As,prov = {}·{} = {} MPa; lb,rqd = (φ/4)·σsd/fbd = ({}/4)·{}/{} = {} mm (8.3){}.",
        num(fyd, 1),
        num(ratio, 2),
        num(sigma, 1),
        num(phi, 1),
        num(sigma, 1),
        num(fbd, 3),
        num(lb_rqd, 0),
        if an.pair { ", φn = φ·√2 (8.4.3(4))" } else { "" }
    ));
    // cd (fig. 8.3)
    let cd = match an.shape {
        Shape::Straight => (an.a / 2.0).min(an.c1).min(an.c),
        Shape::Bent => (an.a / 2.0).min(an.c1),
        Shape::Loop => an.c,
    };
    let (a1, a2, a3, a5);
    if an.compression {
        (a1, a2, a3, a5) = (1.0, 1.0, 1.0, 1.0);
    } else {
        a1 = if an.shape == Shape::Straight {
            1.0
        } else if cd > 3.0 * phi + 1e-9 {
            a1_hook
        } else {
            1.0
        };
        let base = if an.shape == Shape::Straight {
            phi
        } else {
            3.0 * phi
        };
        a2 = (1.0 - a2_coef * (cd - base) / phi).clamp(a2_min, 1.0);
        let as_bar = std::f64::consts::PI * an.phi * an.phi / 4.0 * if an.pair { 2.0 } else { 1.0 };
        let lambda = (an.ast - ast_min_k * as_bar) / as_bar;
        a3 = (1.0 - k * lambda).clamp(a3_min, 1.0);
        a5 = (1.0 - a5_coef * an.p.max(0.0)).clamp(a3_min, 1.0);
        out.info.push(format!(
            "cd = {} mm (obr. 8.3); λ = (ΣAst − ΣAst,min)/As = ({} − {}·{})/{} = {}, K = {} (obr. 8.4).",
            num(cd, 1),
            num(an.ast, 0),
            num(ast_min_k, 2),
            num(as_bar, 0),
            num(as_bar, 0),
            num(lambda, 3),
            num(k, 2)
        ));
    }
    let a4 = if an.welded { a4_w } else { 1.0 };
    let p235 = a2 * a3 * a5;
    let p235_used = p235.max(a235_min);
    let prod = a1 * a4 * p235_used;
    let lb_min = (lbmin_k * lb_rqd).max(10.0 * phi).max(100.0);
    let lbd = (prod * lb_rqd).max(lb_min);
    out.info.push(format!(
        "α1 = {}, α2 = {}, α3 = {}, α4 = {}, α5 = {}{}; α2·α3·α5 = {}{} (8.5).",
        num(a1, 2),
        num(a2, 3),
        num(a3, 3),
        num(a4, 2),
        num(a5, 3),
        if an.compression { " (tlak)" } else { "" },
        num(p235, 3),
        if p235 < a235_min - 1e-12 {
            format!(", použije sa {}", num(a235_min, 2))
        } else {
            String::new()
        }
    ));
    out.info.push(format!(
        "lb,min = max({}·lb,rqd; 10φ; 100 mm) = {} mm ({}).",
        num(lbmin_k, 1),
        num(lb_min, 0),
        if an.compression { "8.7" } else { "8.6" }
    ));
    if !an.compression && an.shape != Shape::Straight {
        out.info.push(format!(
            "Zjednodušene (8.4.4(2)): lb,eq = α1·lb,rqd = {} mm.",
            num(a1 * lb_rqd, 0)
        ));
    }
    let what = format!(
        "Návrhová kotevná dĺžka lbd = α1·α2·α3·α4·α5·lb,rqd = {}·{} ≥ lb,min (8.4)",
        num(prod, 3),
        num(lb_rqd, 0)
    );
    if an.available > 0.0 {
        out.lines.push(BoltLine {
            what,
            ed: format!("{} mm", num(lbd, 0)),
            rd: format!("{} mm k dispozícii", num(an.available, 0)),
            util: lbd / an.available,
            ok: lbd <= an.available + 1e-9,
        });
    } else {
        out.info.push(format!("{what}: lbd = {} mm.", num(lbd, 0)));
    }
    out.util = if an.available > 0.0 {
        lbd / an.available
    } else {
        0.0
    };
    f = Found {
        fbd,
        lb_rqd,
        alpha: [a1, a2, a3, a4, a5],
        lb_min,
        lbd,
    };
    (out, f)
}

#[cfg(test)]
mod tests {
    use super::*;
    use creabim_core::fireparams;

    fn tables() -> Vec<ParamTable> {
        fireparams::parse(
            "#table stat_concrete\n#columns key\tfck\tfck_cube\tfcm\tfctm\tEcm\ttext\nC20/25\t20\t25\t28\t2,2\t30\t\nC70/85\t70\t85\t78\t4,6\t41\t\nC60/75\t60\t75\t68\t4,4\t39\t\n\
             #table stat_concrete_strain\n#columns key\tfctk005\ttext\nC20/25\t1,5\t\nC60/75\t3,1\t\nC70/85\t3,2\t\n\
             #table stat_concrete_gamma\n#columns key\tvalue\ttext\ngamma_c\t1,5\t\ngamma_s\t1,15\t\nalpha_ct\t1,0\t\n\
             #table stat_rebar\n#columns key\tfyk\tEs\ttext\nB500B\t500\t200\t\n\
             #table stat_concrete_detailing\n#columns key\tvalue\ttext\nfbd_coef\t2,25\t\neta1_good\t1,0\t\neta1_other\t0,7\t\neta2_limit\t32\t\nlb_min_t\t0,3\t\nlb_min_c\t0,6\t\n\
             #table stat_concrete_anchorage\n#columns key\tvalue\ttext\nalpha1_hook\t0,7\t\nalpha2_coef\t0,15\t\nalpha2_min\t0,7\t\nalpha3_min\t0,7\t\nalpha4\t0,7\t\n\
             alpha5_coef\t0,04\t\nalpha235_min\t0,7\t\nK_corner\t0,1\t\nK_side\t0,05\t\nK_none\t0\t\nAst_min_beam\t0,25\t\nAst_min_slab\t0\t\n",
        )
    }

    /// By hand: C20/25, φ12 B500B, good bond: fctd = 1,0·1,5/1,5 = 1,0,
    /// fbd = 2,25 MPa, lb,rqd = 3·434,78/2,25 = 579,7 mm. Straight,
    /// a 50 c1 30 c 30: cd = 25, α2 = 1 − 0,15·13/12 = 0,8375 →
    /// lbd = 485,5 mm.
    #[test]
    fn a_straight_bar_by_hand() {
        let (r, f) = check(&Anchor::default(), &tables());
        assert!(r.missing.is_empty(), "{:?}", r.missing);
        let lb = 3.0 * (500.0 / 1.15) / 2.25;
        assert!((f.lb_rqd - lb).abs() < 1e-9);
        assert!((f.alpha[1] - (1.0 - 0.15 * 13.0 / 12.0)).abs() < 1e-12);
        assert!((f.lbd - 0.8375 * lb).abs() < 1e-9);
    }

    /// A hook with cd = min(100/2; 40) = 40 > 3φ = 36 → α1 0,7, α2 = 1 −
    /// 0,15·(40 − 36)/12 = 0,95. Poor bond: fbd × 0,7.
    #[test]
    fn a_hook_and_poor_bond() {
        let an = Anchor {
            shape: Shape::Bent,
            a: 100.0,
            c1: 40.0,
            good_bond: false,
            ..Default::default()
        };
        let (_, f) = check(&an, &tables());
        assert!((f.fbd - 2.25 * 0.7).abs() < 1e-9);
        assert_eq!(f.alpha[0], 0.7);
        assert!((f.alpha[1] - 0.95).abs() < 1e-12);
        let lb = 3.0 * (500.0 / 1.15) / (2.25 * 0.7);
        assert!((f.lbd - 0.7 * 0.95 * lb).abs() < 1e-9);
        // cd = 30 ≤ 36: α1 back to 1,0
        let (_, f2) = check(&Anchor { c1: 30.0, ..an }, &tables());
        assert_eq!(f2.alpha[0], 1.0);
    }

    /// Transverse pressure and links push α2·α3·α5 under 0,7 → 0,7;
    /// lb,min governs a short bar; compression takes 0,6·lb,rqd.
    #[test]
    fn limits() {
        let an = Anchor {
            a: 200.0,
            c1: 60.0,
            c: 60.0,
            ast: 4.0 * 50.27,
            transverse: Transverse::Corner,
            p: 10.0,
            ..Default::default()
        };
        let (r, f) = check(&an, &tables());
        assert!(
            r.info.iter().any(|i| i.contains("použije sa 0,70")),
            "{:?}",
            r.info
        );
        assert!((f.lbd - (0.7 * f.lb_rqd).max(f.lb_min)).abs() < 1e-9);
        let (_, c) = check(
            &Anchor {
                compression: true,
                ..Default::default()
            },
            &tables(),
        );
        assert!((c.lb_min - 0.6 * c.lb_rqd).abs() < 1e-9);
        assert!((c.lbd - c.lb_rqd).abs() < 1e-9);
        // a short available length fails
        let (r, _) = check(
            &Anchor {
                available: 300.0,
                ..Default::default()
            },
            &tables(),
        );
        assert!(r.util > 1.0 && !r.lines[0].ok);
        // C70/85 bonds like C60/75
        let (_, h) = check(
            &Anchor {
                concrete: "C70/85".into(),
                ..Default::default()
            },
            &tables(),
        );
        assert!((h.fbd - 2.25 * 3.1 / 1.5).abs() < 1e-9);
    }
}
