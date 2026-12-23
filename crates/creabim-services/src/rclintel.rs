//! Monolithic RC lintels and ring beams by STN EN 1992-1-1 + NA (George
//! 2026-12-08: "začni to riešiť" – the lintels and ring beams under the
//! roof trusses' reactions; the method as proposed on 2026-11-25).
//!
//! A lintel is a simple beam over its opening: the effective span
//! leff = ln + a1 + a2, ai = min(h/2; t/2) (5.3.2.2(1)). What it carries
//! (VUT FAST BL001 cvičenie 8, stavarna.com "ŽB preklady"): the masonry
//! of the equilateral triangle over it, v = 0,866·leff high, the rest of
//! the wall arching onto its sides – unless the wall's top (a slab, the
//! ring beam, the trusses) lies within the triangle, when the whole wall
//! over it, what its top carries and each truss over it as a point load
//! count. Its own weight from the unit weight of concrete + 1 kN/m³ for
//! the reinforcement (EN 1991-1-1 annex A).
//!
//! Checks: bending (rectangular stress block 3.1.7(3), ξ ≤ ξlim so the
//! steel yields), As,min and As,max (9.2.1.1), shear (6.2.2, 6.2.3 with
//! the stirrups, ρw,min and sl,max of 9.2.2 by the SK NA), partial fixity
//! at the supports β1 (9.2.1.2(1), SK 0,25), anchorage at the end
//! supports (9.2.1.4, 8.4), the slenderness l/d instead of the deflection
//! (7.4.2, 7.16), cracks without direct calculation (7.3.2, 7.3.3), the
//! bars' clear spacing (8.2, SK k1 = 1,5) and their cover (4.4.1, SK tab.
//! 4.3N). A ring beam is a peripheral tie (9.10.2.2): Ftie,per = li·q1 ≥
//! Q2 at the characteristic strength (9.10.1(4)).
//!
//! Every value of the norm comes from the project's tables (private,
//! user licensed, pbs/statika-parametre.tsv): an empty one stops the
//! check and is named, never guessed.

use crate::statics::{self, value, Accidental, Load, Settings, TakeDown};
use creabim_core::fireparams::ParamTable;
use creabim_core::{ElementId, ElementKind, Model};

pub const T_STRAIN: &str = "stat_concrete_strain";
pub const T_DETAIL: &str = "stat_concrete_detailing";
pub const T_NDP: &str = "stat_concrete_ndp";
pub const T_CLASSES: &str = "stat_concrete_cover_classes";
pub const T_CLASS_SK: &str = "stat_concrete_class_sk";
pub const T_WMAX: &str = "stat_concrete_wmax";
pub const T_CRACK: &str = "stat_concrete_crack_bars";
pub const T_LD: &str = "stat_concrete_ld";
pub const T_UNIT: &str = "stat_unit_weight";
pub const T_ANCHOR: &str = "stat_concrete_anchorage";
/// STN EN 1996-1-1: 6.1.3 and 8.1.6 (concentrated loads on masonry).
pub const T_MAS_CONC: &str = "stat_masonry_concentrated";
/// The masonry the program knows: its unit group and fk (makers').
pub const T_MAS_STRENGTH: &str = "stat_masonry_strength";
/// Tab. 3.3: K by unit and mortar; 3.6.1.2: the exponents and limits.
pub const T_MAS_K: &str = "stat_masonry_k";
pub const T_MAS_FK: &str = "stat_masonry_fk";
/// 2.4.3: γM.
pub const T_MAS_GAMMA: &str = "stat_masonry_gamma";

/// The diameters of B500B bars the design picks from, mm.
pub const BARS: [f64; 9] = [8.0, 10.0, 12.0, 14.0, 16.0, 20.0, 25.0, 28.0, 32.0];

/// The norm's values for one concrete, steel and exposure.
#[derive(Clone, Debug, PartialEq)]
pub struct Norm {
    pub concrete: String,
    pub exposure: String,
    /// MPa.
    pub fck: f64,
    pub fctm: f64,
    pub fctk005: f64,
    pub fcd: f64,
    pub fctd: f64,
    pub fyk: f64,
    pub fyd: f64,
    pub es: f64,
    /// εcu3, ‰ → –.
    pub eps_cu3: f64,
    pub gamma_c: f64,
    pub gamma_s: f64,
    /// γs over that of accidental situations: how much more the steel
    /// takes in them (2.4.2.4, tab. 2.1N); the concrete's γc gives more.
    pub acc_gain: Option<f64>,
    /// Reinforced concrete, kN/m³.
    pub gamma_rc: f64,
    /// cmin,dur and Δcdev, mm; the structural class (S1…S6).
    pub cmin_dur: f64,
    pub dc_dev: f64,
    pub class: usize,
    pub as_min_a: f64,
    pub as_min_b: f64,
    pub as_max: f64,
    pub crd_c: f64,
    pub vmin: f64,
    pub rho_l_max: f64,
    pub nu1_a: f64,
    pub nu1_fck: f64,
    pub alpha_cw: f64,
    pub cot_min: f64,
    pub cot_max: f64,
    pub rho_w_min: f64,
    pub sl_max: f64,
    pub sl_max_mm: f64,
    pub st_max: f64,
    pub st_max_mm: f64,
    /// 6.2.1(4): a lintel up to this span (m) where VEd ≤ VRd,c may go
    /// without the minimum shear reinforcement; none when the table has
    /// no value (then 9.2.2 holds in full).
    pub minor_span: Option<f64>,
    /// 7.3.3(3): the depth (mm) from which a beam takes skin bars on its
    /// side faces; none when the table has no value.
    pub skin_h: Option<f64>,
    pub beta1: f64,
    pub gap_k1: f64,
    pub gap_k2: f64,
    pub gap_min: f64,
    pub fbd: f64,
    pub eta1: f64,
    pub eta2_limit: f64,
    pub lb_min: f64,
    pub alpha1_hook: f64,
    pub k_simple: f64,
    /// K of a cantilever.
    pub k_cantilever: f64,
    pub wmax: f64,
    pub tie_q1: f64,
    pub tie_q2: f64,
    /// Tab. 7.2N / 7.3N rows: σs, φ*s by wk 0,4/0,3/0,2, smax by 0,4/0,3.
    crack: Vec<[f64; 6]>,
}

/// The exposure class's column of the cover classes' table.
fn class_column(exposure: &str) -> &'static str {
    match exposure {
        "X0" => "X0",
        "XC1" => "XC1",
        "XC2" | "XC3" => "XC2_XC3",
        "XC4" => "XC4",
        "XD1" | "XS1" => "XD1_XS1",
        "XD2" | "XS2" => "XD2_XS2",
        _ => "XD3_XS3",
    }
}

fn wmax_row(exposure: &str) -> &'static str {
    match exposure {
        "X0" | "XC1" => "X0_XC1",
        e if e.starts_with("XC") => "XC2_XC4",
        _ => "XD_XS",
    }
}

impl Norm {
    /// From the tables for a concrete class and an exposure class; else
    /// what is missing.
    pub fn of(tables: &[ParamTable], concrete: &str, exposure: &str) -> Result<Norm, Vec<String>> {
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
        let fck = v(statics::T_CONCRETE, concrete, "fck");
        let fctm = v(statics::T_CONCRETE, concrete, "fctm");
        let fctk005 = v(T_STRAIN, concrete, "fctk005");
        let eps_cu3 = v(T_STRAIN, concrete, "eps_cu3") / 1000.0;
        let g = |v: &mut dyn FnMut(&str, &str, &str) -> f64, k: &str| {
            v(statics::T_CONCRETE_GAMMA, k, "value")
        };
        let gamma_c = g(&mut v, "gamma_c");
        let gamma_s = g(&mut v, "gamma_s");
        let alpha_cc = g(&mut v, "alpha_cc");
        let alpha_ct = g(&mut v, "alpha_ct");
        let fyk = v(statics::T_REBAR, "B500B", "fyk");
        let es = v(statics::T_REBAR, "B500B", "Es") * 1000.0;
        // reinforced: plain concrete + 1 kN/m³ (EN 1991-1-1 tab. A.1)
        let gamma_rc = v(T_UNIT, "concrete_normal", "gamma_max") + 1.0;
        // the structural class: S4, one lower from the SK tab. 4.3N's
        // strength class on
        let fck_min = v(T_CLASS_SK, exposure, "fck_min");
        let class = if fck >= fck_min - 1e-9 { 3 } else { 4 };
        let cmin_dur = v(T_CLASSES, &format!("S{class}"), class_column(exposure));
        let dc_dev = v(statics::T_CONCRETE_COVER, exposure, "delta_c_dev");
        let d = |v: &mut dyn FnMut(&str, &str, &str) -> f64, k: &str| v(T_DETAIL, k, "value");
        let n = |v: &mut dyn FnMut(&str, &str, &str) -> f64, k: &str| v(T_NDP, k, "value");
        let as_min_a = d(&mut v, "As_min_a");
        let as_min_b = d(&mut v, "As_min_b");
        let as_max = n(&mut v, "As_max");
        let crd = d(&mut v, "CRd_c");
        let rho_l_max = d(&mut v, "rho_l_max");
        let fbd_coef = d(&mut v, "fbd_coef");
        let eta1 = d(&mut v, "eta1_good");
        let eta2_limit = d(&mut v, "eta2_limit");
        let lb_min = d(&mut v, "lb_min_t");
        let vmin = n(&mut v, "vmin_coef");
        let nu1_a = n(&mut v, "nu1_coef");
        let nu1_fck = n(&mut v, "nu1_fck");
        let alpha_cw = n(&mut v, "alpha_cw");
        let cot_min = n(&mut v, "cot_theta_min");
        let cot_max = n(&mut v, "cot_theta_max");
        let rho_w = n(&mut v, "rho_w_min");
        let sl_max = n(&mut v, "s_l_max");
        let sl_max_mm = n(&mut v, "s_l_max_mm");
        let st_max = n(&mut v, "s_t_max");
        let st_max_mm = n(&mut v, "s_t_max_mm");
        let beta1 = n(&mut v, "beta1");
        let gap_k1 = n(&mut v, "bar_gap_k1");
        let gap_k2 = n(&mut v, "bar_gap_k2");
        let gap_min = n(&mut v, "bar_gap_min");
        let tie_q1 = n(&mut v, "tie_q1");
        let tie_q2 = n(&mut v, "tie_q2");
        let alpha1_hook = v(T_ANCHOR, "alpha1_hook", "value");
        let k_simple = v(T_LD, "simple", "K");
        let k_cantilever = v(T_LD, "cantilever", "K");
        let wmax = v(T_WMAX, wmax_row(exposure), "rc_qp");
        let mut crack = vec![];
        match tables.iter().find(|t| t.id == T_CRACK) {
            Some(t) => {
                for r in &t.rows {
                    let c = |col: &str| {
                        t.column(col)
                            .and_then(|i| r.get(i))
                            .and_then(|x| creabim_core::fireparams::number(x))
                            .unwrap_or(f64::NAN)
                    };
                    let s = r.first().and_then(|x| creabim_core::fireparams::number(x));
                    if let Some(s) = s {
                        crack.push([
                            s,
                            c("phi_04"),
                            c("phi_03"),
                            c("phi_02"),
                            c("s_04"),
                            c("s_03"),
                        ]);
                    }
                }
            }
            None => miss.push(T_CRACK.to_string()),
        }
        if !miss.is_empty() {
            return Err(miss);
        }
        // the bond's fctk,0,05 no higher than that of C60/75 (8.4.2(2))
        let fctk_bond = value(tables, T_STRAIN, "C60/75", "fctk005").unwrap_or(f64::INFINITY);
        Ok(Norm {
            concrete: concrete.into(),
            exposure: exposure.into(),
            fck,
            fctm,
            fctk005,
            fcd: alpha_cc * fck / gamma_c,
            fctd: alpha_ct * fctk005.min(fctk_bond) / gamma_c,
            fyk,
            fyd: fyk / gamma_s,
            es,
            eps_cu3,
            gamma_c,
            gamma_s,
            acc_gain: value(tables, statics::T_CONCRETE_GAMMA, "gamma_s_acc", "value")
                .zip(value(
                    tables,
                    statics::T_CONCRETE_GAMMA,
                    "gamma_c_acc",
                    "value",
                ))
                .map(|(s, c)| (gamma_s / s).min(gamma_c / c).max(1.0)),
            gamma_rc,
            cmin_dur,
            dc_dev,
            class,
            as_min_a,
            as_min_b,
            as_max,
            crd_c: crd / gamma_c,
            vmin,
            rho_l_max,
            nu1_a,
            nu1_fck,
            alpha_cw,
            cot_min,
            cot_max,
            rho_w_min: rho_w,
            sl_max,
            sl_max_mm,
            st_max,
            st_max_mm,
            minor_span: value(tables, T_DETAIL, "lintel_minor_span", "value"),
            skin_h: value(tables, T_DETAIL, "skin_h", "value"),
            beta1,
            gap_k1,
            gap_k2,
            gap_min,
            fbd: fbd_coef,
            eta1,
            eta2_limit,
            lb_min,
            alpha1_hook,
            k_simple,
            k_cantilever,
            wmax,
            tie_q1,
            tie_q2,
            crack,
        })
    }

    /// η and λ of the rectangular stress block (3.19)–(3.22).
    pub(crate) fn block(&self) -> (f64, f64) {
        if self.fck <= 50.0 {
            (1.0, 0.8)
        } else {
            (
                1.0 - (self.fck - 50.0) / 200.0,
                0.8 - (self.fck - 50.0) / 400.0,
            )
        }
    }

    /// ξlim: the steel yields when the concrete fails (εcu3).
    pub fn xi_lim(&self) -> f64 {
        self.eps_cu3 / (self.eps_cu3 + self.fyd / self.es)
    }

    /// The bond stress fbd = 2,25·η1·η2·fctd (8.2), MPa.
    fn fbd(&self, phi: f64) -> f64 {
        let eta2 = if phi <= self.eta2_limit {
            1.0
        } else {
            (132.0 - phi) / 100.0
        };
        self.fbd * self.eta1 * eta2 * self.fctd
    }

    /// fbd (8.2) of a bar φ mm with η1 `eta1`, MPa.
    pub fn bond(&self, phi: f64, eta1: f64) -> f64 {
        self.fbd(phi) / self.eta1 * eta1
    }

    /// φ*s and smax of tab. 7.2N / 7.3N at σs for the wk limit:
    /// interpolated, none past the table.
    fn crack_limits(&self, sigma: f64) -> (Option<f64>, Option<f64>) {
        let (pi, si) = if self.wmax >= 0.4 - 1e-9 {
            (1, Some(4))
        } else if self.wmax >= 0.3 - 1e-9 {
            (2, Some(5))
        } else {
            (3, None)
        };
        let at = |col: usize| -> Option<f64> {
            let rows: Vec<(f64, f64)> = self
                .crack
                .iter()
                .filter(|r| r[col].is_finite())
                .map(|r| (r[0], r[col]))
                .collect();
            let first = rows.first()?;
            if sigma <= first.0 {
                return Some(first.1);
            }
            rows.windows(2).find_map(|w| {
                (sigma >= w[0].0 && sigma <= w[1].0)
                    .then(|| w[0].1 + (w[1].1 - w[0].1) * (sigma - w[0].0) / (w[1].0 - w[0].0))
            })
        };
        (at(pi), si.and_then(at))
    }
}

/// One RC lintel checked.
#[derive(Clone, Debug, PartialEq)]
pub struct LintelCheck {
    pub id: ElementId,
    pub name: String,
    /// b, h, clear span, bearing, leff, d: m.
    pub b: f64,
    pub h: f64,
    pub ln: f64,
    pub bearing: f64,
    pub leff: f64,
    pub d: f64,
    /// How its load was taken.
    pub load_mode: String,
    /// kNm, kN.
    pub m_ed: f64,
    pub v_ed: f64,
    pub m_qp: f64,
    /// mm².
    pub as_req: f64,
    pub as_min: f64,
    pub as_prov: f64,
    pub bottom: (usize, f64),
    pub top: (usize, f64),
    /// Stirrups: φ mm, spacing mm (at the supports), legs.
    pub stirrups: (f64, f64, usize),
    /// Skin bars on the side faces (7.3.3(3)), both faces together: count,
    /// φ mm; none (0) in a beam under 1 m deep.
    pub skin: (usize, f64),
    /// Closer stirrups at the ends where the shear needs them (from each
    /// end inward), and the middle's spacing, mm.
    pub zones: Vec<creabim_core::rebar::Zone>,
    pub stirrup_mid: f64,
    /// The bottom bars anchor at the supports only with hooks.
    pub bottom_hook: bool,
    pub cnom: f64,
    /// Each check: its name, what it compares, the utilisation (≤ 1 ok).
    pub items: Vec<(String, String, f64)>,
    pub notes: Vec<String>,
    /// When it fails: the least depth (by 50 mm, at the same width) at
    /// which it holds, m; none found up to 1,2 m is `Some(NAN)`.
    pub suggest_h: Option<f64>,
}

impl LintelCheck {
    /// The largest utilisation.
    pub fn utilisation(&self) -> f64 {
        self.items.iter().map(|i| i.2).fold(0.0, f64::max)
    }

    pub fn ok(&self) -> bool {
        self.utilisation() <= 1.0 + 1e-9
    }

    /// The reinforcement as a drawing writes it: "3Ø12 dole, 2Ø10 hore,
    /// strmene Ø6 á 150".
    pub fn reinforcement(&self) -> String {
        let mut sp: Vec<String> = self
            .zones
            .iter()
            .map(|z| format!("{:.0}", z.spacing))
            .collect();
        sp.push(format!("{:.0}", self.stirrup_mid));
        format!(
            "{}Ø{:.0} dole, {}Ø{:.0} hore, strmene Ø{:.0} á {}{}",
            self.bottom.0,
            self.bottom.1,
            self.top.0,
            self.top.1,
            self.stirrups.0,
            sp.join("/"),
            if self.stirrups.2 > 2 {
                format!(" ({}-strižné)", self.stirrups.2)
            } else {
                String::new()
            }
        )
    }
}

/// A ring beam as a peripheral tie.
#[derive(Clone, Debug, PartialEq)]
pub struct RingCheck {
    pub id: ElementId,
    pub name: String,
    pub length: f64,
    pub b: f64,
    pub h: f64,
    /// The tie's bay li, m (9.10.2.2).
    pub li: f64,
    /// kN; mm².
    pub f_tie: f64,
    pub as_req: f64,
    pub bars: (usize, f64),
    pub as_prov: f64,
    /// The trusses' reactions on it, characteristic kN, and the most they
    /// lift it by design (< 0), kN.
    pub reactions: Load,
    pub uplift: Option<f64>,
    pub notes: Vec<String>,
}

pub(crate) fn area(n: usize, phi: f64) -> f64 {
    n as f64 * std::f64::consts::PI * phi * phi / 4.0
}

fn f1(v: f64) -> String {
    format!("{v:.1}").replace('.', ",")
}

fn f2(v: f64) -> String {
    format!("{v:.2}").replace('.', ",")
}

/// The characteristic moment along the span and the supports' reactions
/// of a simple beam leff long, by case.
struct Diagram {
    xs: Vec<f64>,
    m: Vec<Load>,
    ra: Load,
    rb: Load,
}

fn diagram(l: f64, uniform: Load, tri_peak: f64, points: &[(f64, Load)]) -> Diagram {
    let mut xs: Vec<f64> = (0..=100).map(|i| l * i as f64 / 100.0).collect();
    xs.extend(points.iter().map(|p| p.0));
    xs.sort_by(f64::total_cmp);
    xs.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
    let mut ra = uniform.scaled(l / 2.0).plus(Load {
        g: tri_peak * l / 4.0,
        q: Some(0.0),
        s: Some(0.0),
    });
    let mut rb = ra;
    for (a, p) in points {
        ra = ra.plus(p.scaled((l - a) / l));
        rb = rb.plus(p.scaled(a / l));
    }
    let m = xs
        .iter()
        .map(|&x| {
            let mut m = uniform.scaled(x * (l - x) / 2.0);
            // the triangle, peak at the middle (symmetric)
            let xx = x.min(l - x);
            m.g += tri_peak * l / 4.0 * xx - tri_peak * xx.powi(3) / (3.0 * l);
            for (a, p) in points {
                let k = if x <= *a {
                    x * (l - a) / l
                } else {
                    a * (l - x) / l
                };
                m = m.plus(p.scaled(k));
            }
            m
        })
        .collect();
    Diagram { xs, m, ra, rb }
}

/// The quasi-permanent value: G + ψ2·Q + ψ2,s·S.
fn quasi(l: &Load, tables: &[ParamTable], cat: &str, altitude: f64) -> Option<f64> {
    let p2q = value(tables, statics::T_PSI, cat, "psi2")?;
    let p2s = statics::snow_psi(tables, altitude, "psi2")?;
    Some(l.g + p2q * l.q? + p2s * l.s?)
}

/// The bars of one layer: n × φ fitting into the width b (mm) between
/// the stirrups, at the least area of at least `need` mm² (2 bars at
/// least): fewer bars when the areas tie.
pub(crate) fn pick_bars(
    n: &Norm,
    b: f64,
    cover_w: f64,
    phi_w: f64,
    need: f64,
    dg: f64,
    phi_min: f64,
) -> Option<(usize, f64)> {
    pick_from(n, b, cover_w, phi_w, need, dg, phi_min)
        .or_else(|| pick_from(n, b, cover_w, phi_w, need, dg, 0.0))
}

/// [`pick_bars`] from the diameters `phi_min` and up.
fn pick_from(
    n: &Norm,
    b: f64,
    cover_w: f64,
    phi_w: f64,
    need: f64,
    dg: f64,
    phi_min: f64,
) -> Option<(usize, f64)> {
    let mut best: Option<(usize, f64, f64)> = None;
    for &phi in BARS.iter().filter(|p| **p >= phi_min - 1e-9) {
        let gap = (n.gap_k1 * phi).max(dg + n.gap_k2).max(n.gap_min);
        let room = b - 2.0 * (cover_w + phi_w);
        let cnt = ((need / area(1, phi)).ceil() as usize).max(2);
        if cnt as f64 * phi + (cnt as f64 - 1.0) * gap > room + 1e-9 {
            continue;
        }
        let a = area(cnt, phi);
        let better = match best {
            None => true,
            Some((bn, _, ba)) => a < ba - 1e-6 || ((a - ba).abs() < 1e-6 && cnt < bn),
        };
        if better {
            best = Some((cnt, phi, a));
        }
    }
    best.map(|b| (b.0, b.1))
}

/// The tension steel a moment needs in a rectangle b × d (mm, kNm):
/// As mm², ξ; none past ξlim (the section too small).
pub(crate) fn bending(n: &Norm, b: f64, d: f64, m: f64) -> (f64, f64, f64) {
    let (eta, lambda) = n.block();
    let fc = eta * n.fcd;
    let mu = m * 1e6 / (b * d * d * fc);
    if mu >= 0.5 {
        return (f64::INFINITY, f64::INFINITY, mu);
    }
    let y = d * (1.0 - (1.0 - 2.0 * mu).sqrt());
    let xi = y / lambda / d;
    (y * b * fc / n.fyd, xi, mu)
}

/// Checks a monolithic RC lintel of the take-down.
/// A masonry the strength table names: its unit group, fk (MPa), γM
/// and where they come from.
#[derive(Clone, Debug, PartialEq)]
pub struct Masonry {
    pub name: String,
    pub group: u8,
    pub fk: f64,
    pub gamma: f64,
    pub source: String,
}

/// The masonry of material `name` by the strength table: the row whose
/// key (and maker) the name holds, the longest key first. fk is the
/// maker's, else K·fb^α·fm^β (3.6.1.2) from its fb, fm, unit and mortar.
pub fn masonry_of(tables: &[ParamTable], name: &str) -> Result<Masonry, String> {
    let t = tables
        .iter()
        .find(|t| t.id == T_MAS_STRENGTH)
        .ok_or_else(|| format!("tabuľka {T_MAS_STRENGTH} chýba"))?;
    let low = name.to_lowercase();
    let col = |r: &Vec<String>, c: &str| {
        t.column(c)
            .and_then(|i| r.get(i))
            .cloned()
            .unwrap_or_default()
    };
    let row = t
        .rows
        .iter()
        .filter(|r| {
            let maker = col(r, "maker").to_lowercase();
            // "Dryfix": a row for the blocks in mortar is not theirs
            let not = col(r, "exclude").to_lowercase();
            !r[0].is_empty()
                && low.contains(&r[0].to_lowercase())
                && (maker.is_empty() || low.contains(&maker))
                && (not.is_empty() || !low.contains(&not))
        })
        .max_by_key(|r| r[0].len())
        .ok_or_else(|| format!("pevnosť muriva „{name}“ nie je v tabuľke {T_MAS_STRENGTH}"))?;
    let num = |c: &str| creabim_core::fireparams::number(&col(row, c));
    let group = num("group")
        .map(|g| g as u8)
        .filter(|g| (1..=4).contains(g))
        .ok_or_else(|| {
            format!(
                "skupina murovacích prvkov „{}“ chýba ({T_MAS_STRENGTH})",
                row[0]
            )
        })?;
    let fk = match num("fk") {
        Some(fk) => fk,
        None => {
            let unit = col(row, "unit");
            let mortar = col(row, "mortar");
            let (Some(fb), false, false) = (num("fb"), unit.is_empty(), mortar.is_empty()) else {
                return Err(format!(
                    "fk (alebo fb, prvok, malta) „{}“ chýba ({T_MAS_STRENGTH})",
                    row[0]
                ));
            };
            let k =
                value(tables, T_MAS_K, &format!("{unit}_{group}"), &mortar).ok_or_else(|| {
                    format!("K pre {unit}, skupina {group}, malta {mortar} chýba ({T_MAS_K})")
                })?;
            let v = |k: &str| {
                value(tables, T_MAS_FK, k, "value").ok_or_else(|| format!("{k} chýba ({T_MAS_FK})"))
            };
            if mortar == "general" || mortar.starts_with("light") {
                let fm =
                    num("fm").ok_or_else(|| format!("fm „{}“ chýba ({T_MAS_STRENGTH})", row[0]))?;
                let fm = if mortar == "general" {
                    fm.min(v("fm_max")?).min(v("fm_max_fb")? * fb)
                } else {
                    fm.min(v("fm_max_light")?)
                };
                k * fb.min(v("fb_max_general")?).powf(v("alpha_general")?)
                    * fm.powf(v("beta_general")?)
            } else if unit == "clay" && (group == 2 || group == 3) {
                k * fb.min(v("fb_max_thin")?).powf(v("alpha_thin_clay23")?)
            } else {
                k * fb.min(v("fb_max_thin")?).powf(v("alpha_thin")?)
            }
        }
    };
    let gkey = col(row, "gamma");
    let gamma = value(tables, T_MAS_GAMMA, &gkey, "value")
        .ok_or_else(|| format!("γM „{gkey}“ chýba ({T_MAS_GAMMA})"))?;
    Ok(Masonry {
        name: row[0].clone(),
        group,
        fk,
        gamma,
        source: col(row, "text"),
    })
}

/// The masonry under a lintel's end against its reaction `n_edc` (kN):
/// NEdc ≤ NRdc = β·Ab·fd (6.10, 6.11; β only on Group 1 units, 6.1.3(3))
/// and the bearing at least 8.1.6's minimum, with the bearing that would
/// do. None on concrete. Bearing and width m.
pub fn bearing_check(
    tables: &[ParamTable],
    end: &statics::EndBearing,
    n_edc: f64,
    bearing: f64,
    width: f64,
) -> Result<Option<(String, f64)>, String> {
    let low = end.material.to_lowercase();
    if low.contains("betón") || low.contains("beton") {
        return Ok(None);
    }
    let m = masonry_of(tables, &end.material)?;
    let v = |k: &str| {
        value(tables, T_MAS_CONC, k, "value").ok_or_else(|| format!("{k} chýba ({T_MAS_CONC})"))
    };
    let (ba, bb, bc) = (v("beta_a")?, v("beta_b")?, v("beta_c")?);
    let (ratio_max, beta_min) = (v("ab_aef_max")?, v("beta_min")?);
    let (beta_max_a, beta_max) = (v("beta_max_a")?, v("beta_max")?);
    let spread = v("spread_deg")?.to_radians();
    let min_mm = v("bearing_min_mm")?;
    let t = end.thick;
    let hc = end.hc.max(1e-3);
    let fd = m.fk / m.gamma;
    let resist = |l: f64| -> (f64, f64, f64, f64) {
        let (len, wide, sides) = if end.along {
            (l, width.min(t), [(end.room[0] - l).max(0.0), end.room[1]])
        } else {
            (width, l.min(t), end.room)
        };
        let ab = len * wide;
        let ext = hc / 2.0 / spread.tan();
        let lefm = len + ext.min(sides[0]) + ext.min(sides[1]);
        let aef = lefm * t;
        let a1 = sides[0].min(sides[1]);
        let beta = if m.group == 1 {
            ((1.0 + ba * a1 / hc) * (bb - bc * (ab / aef).min(ratio_max)))
                .min((beta_max_a + a1 / (2.0 * hc)).min(beta_max))
                .max(beta_min)
        } else {
            1.0
        };
        (beta * ab * fd * 1000.0, beta, ab, lefm)
    };
    let (n_rdc, beta, ab, lefm) = resist(bearing);
    // the shortest bearing that carries it, 10 mm steps
    let need = (0..=200)
        .map(|i| (min_mm + 10.0 * i as f64) / 1000.0)
        .find(|l| resist(*l).0 >= n_edc - 1e-9);
    let need_text = match need {
        Some(l) => format!("≥ potrebné {:.0} mm", l * 1000.0),
        None => "nestačí ani 2 m: pevnejšie murivo alebo roznášací prvok".into(),
    };
    let util = (n_edc / n_rdc).max(min_mm / 1000.0 / bearing);
    Ok(Some((
        format!(
            "NEdc = {} kN ≤ NRdc = {} kN; uloženie {:.0} mm {need_text} (8.1.6: aspoň {:.0} mm); NRdc = β·Ab·fd = {}·{} m²·{} MPa, murivo {} (fk = {} MPa, skupina {}, γM = {}), hc = {} m, lefm = {} m",
            f2(n_edc),
            f2(n_rdc),
            bearing * 1000.0,
            min_mm,
            f2(beta),
            format!("{:.4}", ab).replace('.', ","),
            f2(fd),
            m.name,
            f2(m.fk),
            m.group,
            f2(m.gamma),
            f2(end.hc),
            f2(lefm),
        ),
        util,
    )))
}

#[allow(clippy::too_many_arguments)]
pub fn check_lintel(
    n: &Norm,
    tables: &[ParamTable],
    s: &Settings,
    row: &statics::LineRow,
    acc: Option<(&Accidental, &statics::LineRow)>,
    b: f64,
    h: f64,
    bearing: f64,
) -> Result<LintelCheck, String> {
    let ll = row
        .lintel
        .as_ref()
        .ok_or_else(|| "zaťaženie prekladu chýba".to_string())?;
    let cat = s.default_use.split('_').next().unwrap_or("A").to_string();
    // the snow's ψ row by the site's altitude (STN EN 1990 + NA1, tab.
    // A1.1); check_all sets it from the take-down
    let altitude = s.altitude.unwrap_or(0.0);
    let snow = statics::snow_psi_key(altitude);
    let ln = row.length;
    let ai = (h / 2.0).min(bearing / 2.0);
    let leff = ln + 2.0 * ai;
    let own = n.gamma_rc * b * h;
    let masonry_h = (ll.over - h).max(0.0);
    let v = 0.866 * leff;
    // the trusses over the span, by their place from the left support
    let points: Vec<(f64, Load, String)> = ll
        .points
        .iter()
        .filter(|p| p.0 > -ai + 1e-6 && p.0 < ln + ai - 1e-6)
        .map(|p| (p.0 + ai, p.1, p.2.clone()))
        .collect();
    let top_in = masonry_h < v - 1e-9;
    let mut notes = vec![];
    let (uniform, tri, pts, mode) = if top_in || !points.is_empty() {
        let why = if top_in {
            format!(
                "plná výška: vrch steny ({} m muriva nad prekladom) je v trojuholníku 60° (v = 0,866·leff = {} m)",
                f2(masonry_h),
                f2(v)
            )
        } else {
            "plná výška: nad prekladom stoja väzníky".to_string()
        };
        let u = ll.rest.plus(Load {
            g: own + ll.wall_g * masonry_h,
            q: Some(0.0),
            s: Some(0.0),
        });
        (
            u,
            0.0,
            points.iter().map(|p| (p.0, p.1)).collect::<Vec<_>>(),
            why,
        )
    } else {
        (
            Load {
                g: own,
                q: Some(0.0),
                s: Some(0.0),
            },
            ll.wall_g * v,
            vec![],
            format!(
                "murivo v trojuholníku 60° nad prekladom (v = 0,866·leff = {} m), zvyšok steny sa prenáša klenbovo",
                f2(v)
            ),
        )
    };
    if !points.is_empty() {
        let names: Vec<String> = points.iter().map(|p| p.2.clone()).collect();
        notes.push(format!("väzníky ako sústredené sily: {}", names.join(", ")));
    }
    let dg = diagram(leff, uniform, tri, &pts);
    let des = |l: &Load| l.design(tables, &cat, snow);
    let mut m_ed: f64 = 0.0;
    let mut m_qp: f64 = 0.0;
    for m in &dg.m {
        m_ed = m_ed.max(des(m).ok_or("γ, ψ (STN EN 1990) chýbajú v tabuľkách")?);
        m_qp = m_qp.max(quasi(m, tables, &cat, altitude).ok_or("ψ2 chýba v tabuľkách")?);
    }
    let v_ed = des(&dg.ra)
        .zip(des(&dg.rb))
        .map(|(a, b)| a.max(b))
        .ok_or("γ, ψ (STN EN 1990) chýbajú v tabuľkách")?;
    let _ = &dg.xs;
    // exceptional snow: its M over what the materials take more in the
    // accidental situation, so that one design covers both; its V whole,
    // on the safe side (vmin has no γc)
    let acc = acc.and_then(|(a, r)| {
        let la = r.lintel.as_ref()?;
        let uniform = if top_in || !points.is_empty() {
            la.rest.plus(Load {
                g: own + ll.wall_g * masonry_h,
                q: Some(0.0),
                s: Some(0.0),
            })
        } else {
            uniform
        };
        let pts: Vec<(f64, Load)> = la
            .points
            .iter()
            .filter(|p| p.0 > -ai + 1e-6 && p.0 < ln + ai - 1e-6)
            .map(|p| (p.0 + ai, p.1))
            .collect();
        let dg = diagram(leff, uniform, tri, &pts);
        dg.ra
            .plus(dg.rb)
            .s
            .is_some_and(|s| s > 1e-9)
            .then_some((a, dg, uniform, pts))
    });
    let gain = n.acc_gain.unwrap_or(1.0);
    let (m_pt, v_pt) = (m_ed, v_ed);
    let mut v_ed = v_ed;
    if let Some((a, dg, ..)) = &acc {
        let des = |l: &Load| a.design(l).unwrap_or(0.0);
        let m = dg.m.iter().map(des).fold(0.0, f64::max);
        let v = des(&dg.ra).max(des(&dg.rb));
        m_ed = m_ed.max(m / gain);
        v_ed = v_ed.max(v);
        let by = m_ed > m_pt + 1e-9 || v_ed > v_pt + 1e-9;
        notes.push(format!(
            "mimoriadna situácia so snehom (Cesl = {}, STN EN 1990, 6.4.3.3): MEd = {} kNm, VEd = {} kN; {} (γc, γs mimoriadnej situácie: únosnosť v ohybe {}×)",
            f2(a.cesl),
            f2(m),
            f2(v),
            if by { "rozhoduje, MEd v posúdení je prepočítaný na γ trvalej situácie, VEd bez zníženia" } else { "nerozhoduje" },
            f2(gain)
        ));
    }
    let length_mm = (ln + 2.0 * bearing) * 1000.0;
    // the section, mm
    let (bm, hm) = (b * 1000.0, h * 1000.0);
    let phi_w = s.stirrup;
    let c_w = phi_w.max(n.cmin_dur).max(10.0) + n.dc_dev;
    // bars and depth, until the bars stay the same
    let mut phi: f64 = 12.0;
    let mut bottom = (2usize, phi);
    let mut d = 0.0;
    let mut as_req = 0.0;
    let mut xi = 0.0;
    let mut as_min = 0.0;
    for _ in 0..6 {
        let c_bar = (c_w + phi_w).max(phi.max(n.cmin_dur).max(10.0) + n.dc_dev);
        d = hm - c_bar - phi / 2.0;
        let (a, x, _) = bending(n, bm, d, m_ed);
        as_req = a;
        xi = x;
        as_min = (n.as_min_a * n.fctm / n.fyk * bm * d).max(n.as_min_b * bm * d);
        let need = if as_req.is_finite() {
            as_req.max(as_min)
        } else {
            as_min
        };
        let Some(p) = pick_bars(n, bm, c_w, phi_w, need, s.aggregate, s.bar_min) else {
            break;
        };
        bottom = p;
        if (p.1 - phi).abs() < 1e-9 {
            break;
        }
        phi = p.1;
    }
    // the shear the concrete alone carries (6.2.2), with As of bars `as_l`
    let vrdc_of = |as_l: f64| {
        let k = (1.0 + (200.0 / d).sqrt()).min(2.0);
        let rho_l = (as_l / (bm * d)).min(n.rho_l_max);
        (n.crd_c * k * (100.0 * rho_l * n.fck).cbrt()).max(n.vmin * k.powf(1.5) * n.fck.sqrt())
            * bm
            * d
            / 1000.0
    };
    // 6.2.1(4): a lintel of minor importance up to its span where the
    // concrete alone carries the shear may go without the minimum shear
    // reinforcement, and so without 9.2.2's legs' spacing: one plain
    // stirrup holding the bars (George 2026-12-10: an inner stirrup only
    // where the check needs it)
    let minor = n.minor_span.is_some_and(|sp| leff <= sp + 1e-9)
        && v_ed <= vrdc_of(area(bottom.0, bottom.1));
    // four legs (9.2.2(8)): the inner stirrup's corners need bars too,
    // so at least 4 bottom and 4 top bars when they fit
    let four = !minor && bm - 2.0 * c_w - phi_w > (n.st_max * d).min(n.st_max_mm) + 1e-9;
    let fits = |cnt: usize, phi: f64| {
        let gap = (n.gap_k1 * phi).max(s.aggregate + n.gap_k2).max(n.gap_min);
        cnt as f64 * phi + (cnt as f64 - 1.0) * gap <= bm - 2.0 * (c_w + phi_w) + 1e-9
    };
    if four && bottom.0 < 4 && fits(4, bottom.1) {
        bottom.0 = 4;
    }
    let as_prov = area(bottom.0, bottom.1);
    let mut items: Vec<(String, String, f64)> = vec![];
    // bending
    if !as_req.is_finite() {
        items.push((
            "Ohyb".into(),
            "prierez nestačí ani s tlačenou zónou na hranici (μ ≥ 0,5): zväčšiť výšku".into(),
            f64::INFINITY,
        ));
    } else {
        let (eta, lambda) = n.block();
        let x = as_prov * n.fyd / (lambda * eta * n.fcd * bm);
        let z = d - lambda * x / 2.0;
        let m_rd = as_prov * n.fyd * z / 1e6;
        items.push((
            "Ohyb (3.1.7)".into(),
            format!(
                "MEd = {} kNm ≤ MRd = {} kNm (As = {} mm², z = {} mm)",
                f2(m_ed),
                f2(m_rd),
                f1(as_prov),
                f1(z)
            ),
            m_ed / m_rd,
        ));
        items.push((
            "Pomerná výška tlačenej zóny".into(),
            format!(
                "ξ = x/d = {} ≤ ξlim = {} (oceľ na medzi klzu)",
                f2(x / d),
                f2(n.xi_lim())
            ),
            (x / d) / n.xi_lim(),
        ));
        let _ = xi;
    }
    items.push((
        "As,min (9.2.1.1(1))".into(),
        format!(
            "As,min = max(0,26·fctm/fyk; 0,0013)·b·d = {} mm² ≤ As = {} mm²",
            f1(as_min),
            f1(as_prov)
        ),
        as_min / as_prov,
    ));
    let as_max = n.as_max * bm * hm;
    items.push((
        "As,max (9.2.1.1(3))".into(),
        format!("As = {} mm² ≤ 0,04·Ac = {} mm²", f1(as_prov), f1(as_max)),
        as_prov / as_max,
    ));
    if bottom.0 < 2 || pick_bars(n, bm, c_w, phi_w, as_prov - 1.0, s.aggregate, 0.0).is_none() {
        notes.push("výstuž sa do šírky prekladu v jednej vrstve nezmestí".into());
    }
    // shear (VEd at the support's axis, on the safe side)
    let z = 0.9 * d;
    let vrdc = vrdc_of(as_prov);
    let nu1 = n.nu1_a * (1.0 - n.fck / n.nu1_fck);
    let vrd_max = |cot: f64| n.alpha_cw * bm * z * nu1 * n.fcd / (cot + 1.0 / cot) / 1000.0;
    // the flattest strut the concrete takes
    let mut cot = n.cot_max;
    while cot > n.cot_min + 1e-9 && vrd_max(cot) < v_ed {
        cot = (cot - 0.05).max(n.cot_min);
    }
    // the outer legs' axes apart against st,max (9.2.2(8))
    let legs = if four { 4 } else { 2 };
    let asw = area(legs, phi_w);
    // no ρw,min where 6.2.1(4) lets the minimum shear reinforcement go
    let s_rho = if minor {
        f64::INFINITY
    } else {
        asw / (n.rho_w_min * n.fck.sqrt() / n.fyk * bm)
    };
    let s_l = (n.sl_max * d).min(n.sl_max_mm);
    let s_v = if v_ed > vrdc {
        asw * z * n.fyd * cot / (v_ed * 1000.0)
    } else {
        f64::INFINITY
    };
    let s_need = s_rho.min(s_l).min(s_v);
    let spacing = ((s_need / 25.0).floor() * 25.0).max(25.0);
    let vrds = asw / spacing * z * n.fyd * cot / 1000.0;
    // the shear along the span: closer stirrups only where it needs them
    // (6.2.3), the rest at ρw,min and sl,max (9.2.2)
    let s_cap = ((s_rho.min(s_l) / 25.0 + 1e-9).floor() * 25.0).max(25.0);
    let req = |v: f64| -> f64 {
        let sv = if v > vrdc {
            asw * z * n.fyd * cot / (v * 1000.0)
        } else {
            f64::INFINITY
        };
        ((s_rho.min(s_l).min(sv) / 25.0 + 1e-9).floor() * 25.0).clamp(25.0, s_cap)
    };
    // V at t m from the left support's axis, from the left and the right
    let tri_up_to = |t: f64| -> f64 {
        let l = leff;
        if t <= l / 2.0 {
            tri * t * t / l
        } else {
            tri * l / 2.0 - tri * (l - t).powi(2) / l
        }
    };
    let shear_of = |dg: &Diagram,
                    uniform: Load,
                    pts: &[(f64, Load)],
                    des: &dyn Fn(&Load) -> Option<f64>,
                    t: f64,
                    from_left: bool|
     -> f64 {
        let t = t.clamp(0.0, leff);
        let r = if from_left { dg.ra } else { dg.rb };
        let mut v = r.plus(uniform.scaled(-t)).plus(Load {
            g: -tri_up_to(t),
            q: Some(0.0),
            s: Some(0.0),
        });
        for (a, p) in pts {
            let a = if from_left { *a } else { leff - a };
            if a < t - 1e-9 {
                v = v.plus(p.scaled(-1.0));
            }
        }
        des(&v).unwrap_or(0.0).max(0.0)
    };
    let shear_at = |t: f64, from_left: bool| -> f64 {
        let v = shear_of(&dg, uniform, &pts, &des, t, from_left);
        acc.as_ref().map_or(v, |(a, dg, u, p)| {
            v.max(shear_of(dg, *u, p, &|l: &Load| a.design(l), t, from_left))
        })
    };
    // the spacing each 10 mm from an end needs, the worse of both ends
    let off = bearing - ai;
    let steps = (length_mm / 2.0 / 10.0).floor() as usize;
    let need: Vec<(f64, f64)> = (0..=steps)
        .map(|i| {
            let e = i as f64 * 10.0;
            let t = e / 1000.0 - off;
            (e, req(shear_at(t, true)).min(req(shear_at(t, false))))
        })
        .collect();
    let (zones, stirrup_mid) = stirrup_zones(spacing, s_cap, c_w, length_mm, &need);
    items.push((
        "Šmyk bez strmeňov (6.2.2)".into(),
        format!(
            "VEd = {} kN; VRd,c = {} kN{}",
            f2(v_ed),
            f2(vrdc),
            if v_ed <= vrdc {
                " – strmene len konštrukčne (ρw,min, sl,max)"
            } else {
                " – strmene navrhnuté na VEd"
            }
        ),
        0.0,
    ));
    items.push((
        "Šmyk so strmeňmi (6.2.3)".into(),
        format!(
            "VEd = {} kN ≤ VRd,s = {} kN (Ø{:.0}, {} strižné, á {:.0} mm, cot θ = {})",
            f2(v_ed),
            f2(vrds),
            phi_w,
            legs,
            spacing,
            f2(cot)
        ),
        // under VRd,c no shear reinforcement is needed (6.2.1(3))
        v_ed / vrds.max(vrdc),
    ));
    items.push((
        "Tlačená diagonála (6.9)".into(),
        format!("VEd = {} kN ≤ VRd,max = {} kN", f2(v_ed), f2(vrd_max(cot))),
        v_ed / vrd_max(cot),
    ));
    let rho_w = asw / (spacing * bm);
    let rho_w_min = n.rho_w_min * n.fck.sqrt() / n.fyk;
    if minor {
        items.push((
            "Minimálna šmyková výstuž (6.2.1(4))".into(),
            format!(
                "preklad s rozpätím leff = {} m ≤ {} m a VEd ≤ VRd,c: minimálnu šmykovú výstuž možno vynechať; strmene Ø{:.0} dvojstrižné len konštrukčne, á {:.0} ≤ sl,max = {:.0} mm",
                f2(leff),
                f1(n.minor_span.unwrap_or(0.0)),
                phi_w,
                spacing,
                s_l
            ),
            spacing / s_l,
        ));
    } else {
        items.push((
            "ρw,min, sl,max (9.2.2)".into(),
            format!(
                "ρw = {} ≥ ρw,min = {}; s = {:.0} ≤ sl,max = {:.0} mm",
                format!("{rho_w:.5}").replace('.', ","),
                format!("{rho_w_min:.5}").replace('.', ","),
                spacing,
                s_l
            ),
            (rho_w_min / rho_w).max(spacing / s_l),
        ));
    }
    if four {
        notes.push(format!(
            "vetvy strmeňa {:.0} mm od seba > st,max = 0,75·d = {:.0} mm (9.2.2(8), SK NA.2.88): vnútorný strmeň",
            bm - 2.0 * c_w - phi_w,
            (n.st_max * d).min(n.st_max_mm)
        ));
    }
    // partial fixity at the supports (β1) on top
    let (as_top_req, _, _) = bending(n, bm, d, n.beta1 * m_ed);
    let top_need = as_top_req.max(as_min);
    let mut top =
        pick_bars(n, bm, c_w, phi_w, top_need, s.aggregate, s.bar_min).unwrap_or((2, BARS[0]));
    if four && top.0 < 4 && fits(4, top.1) {
        top.0 = 4;
        notes.push(
            "4-strižné strmene: v rohoch vnútorného strmeňa 4 prúty dole aj hore (montážne)".into(),
        );
    }
    items.push((
        "Čiastočné votknutie β1 (9.2.1.2(1))".into(),
        format!(
            "horná výstuž na {}·MEd = {} kNm: As,req = {} mm² (aspoň As,min) ≤ {}Ø{:.0} = {} mm²",
            f2(n.beta1),
            f2(n.beta1 * m_ed),
            f1(top_need),
            top.0,
            top.1,
            f1(area(top.0, top.1))
        ),
        top_need / area(top.0, top.1),
    ));
    // anchorage at the end supports (9.2.1.4): FE = VEd·al/z
    let fe = if v_ed > vrdc {
        v_ed * cot / 2.0
    } else {
        v_ed * d / z
    };
    let sigma = (fe * 1000.0 / as_prov).min(n.fyd);
    let lb_rqd = bottom.1 / 4.0 * sigma / n.fbd(bottom.1);
    let lb_min = (n.lb_min * lb_rqd).max(10.0 * bottom.1).max(100.0);
    let room = bearing * 1000.0 - c_w;
    let straight = lb_rqd.max(lb_min);
    // α1 of a hook only where cd > 3φ (tab. 8.2); cd of bent bars and
    // hooks = min(a/2; c1) (Figure 8.3 b): a the clear gap between the
    // bottom bars, c1 their side cover (inside the stirrups)
    let c1 = c_w + phi_w;
    let gap = if bottom.0 > 1 {
        (bm - 2.0 * c1 - bottom.0 as f64 * bottom.1) / (bottom.0 - 1) as f64
    } else {
        f64::INFINITY
    };
    let cd = (gap / 2.0).min(c1);
    let hook_ok = cd > 3.0 * bottom.1 + 1e-9;
    let hook_word = format!(
        "hák, α1 = {} (cd = {:.0} mm > 3φ = {:.0} mm)",
        f2(n.alpha1_hook),
        cd,
        3.0 * bottom.1
    );
    let bottom_hook = straight > room + 1e-9 && hook_ok;
    let (lbd, how) = if straight <= room + 1e-9 {
        (straight, "priamy prút".to_string())
    } else if hook_ok {
        ((n.alpha1_hook * lb_rqd).max(lb_min), hook_word)
    } else {
        (
            straight,
            format!(
                "aj s hákom α1 = 1,0, lebo cd = {:.0} mm ≤ 3φ = {:.0} mm (tab. 8.2)",
                cd,
                3.0 * bottom.1
            ),
        )
    };
    items.push((
        "Kotvenie v podpore (9.2.1.4, 8.4)".into(),
        format!(
            "FE = {} kN, lbd = {:.0} mm ({how}) ≤ uloženie − krytie = {:.0} mm",
            f2(fe),
            lbd,
            room
        ),
        lbd / room,
    ));
    // the masonry under each end (STN EN 1996-1-1, 6.1.3, 8.1.6)
    for (i, (end, r)) in ll.ends.iter().zip([&dg.ra, &dg.rb]).enumerate() {
        let Some(end) = end else { continue };
        let side = if i == 0 { "začiatok" } else { "koniec" };
        let Some(n_edc) = des(r) else { continue };
        // the accidental reaction against the masonry's γM of the
        // persistent situation, on the safe side
        let n_acc = acc
            .as_ref()
            .and_then(|(a, dg, ..)| a.design(if i == 0 { &dg.ra } else { &dg.rb }));
        let n_edc = n_edc.max(n_acc.unwrap_or(0.0));
        match bearing_check(tables, end, n_edc, bearing, b) {
            Ok(Some(item)) => items.push((
                format!("Murivo pod uložením – {side} (EN 1996-1-1, 6.1.3, 8.1.6)"),
                item.0,
                item.1,
            )),
            Ok(None) => {}
            Err(e) => notes.push(format!("murivo pod uložením ({side}): {e}")),
        }
    }
    // slenderness (7.4.2)
    items.push(slender_item(
        n,
        "",
        n.k_simple,
        leff,
        bm,
        d,
        as_req.max(as_min),
        as_prov,
    ));
    // cracks (7.3.2, 7.3.3): σs estimated from the design's steel stress
    let (cracks, sigma_s) = crack_items(
        n,
        "",
        (bm, hm, d),
        bottom,
        as_req,
        c_w + phi_w,
        m_qp / m_ed.max(1e-9),
    );
    items.extend(cracks);
    // skin bars on the side faces of a deep beam (7.3.3(3)): As by 7.3.2(2)
    // with k = 0,5 and σs = fyk, between the tension steel and the neutral
    // axis, spaced as 7.3.4 lets at half the main bars' stress
    let mut skin = (0usize, 0.0);
    if let Some(h_skin) = n.skin_h.filter(|v| hm >= *v - 1e-9) {
        let as_skin = 0.4 * 0.5 * n.fctm * (bm * hm / 2.0) / n.fyk;
        let phi = BARS
            .iter()
            .copied()
            .find(|p| *p >= s.bar_min - 1e-9)
            .unwrap_or(BARS[0]);
        // the zone: from the bottom bars up to the neutral axis
        let (eta, lambda) = n.block();
        let x = as_prov * n.fyd / (lambda * eta * n.fcd * bm);
        let zone = (d - x).max(0.0);
        let by_area = (as_skin / 2.0 / area(1, phi)).ceil() as usize;
        let by_spacing = n
            .crack_limits(sigma_s / 2.0)
            .1
            .map_or(1, |sm| ((zone / sm).ceil() as usize).saturating_sub(1));
        let per_face = by_area.max(by_spacing).max(1);
        skin = (2 * per_face, phi);
        items.push((
            "Povrchová výstuž bočných stien (7.3.3(3))".into(),
            format!(
                "h = {:.0} mm ≥ {:.0} mm: As,skin = 0,4·0,5·fct,eff·Act/fyk = {} mm² → {}Ø{:.0} na každej strane (= {} mm²) medzi ťahanou výstužou a neutrálnou osou",
                hm,
                h_skin,
                f1(as_skin),
                per_face,
                phi,
                f1(area(2 * per_face, phi))
            ),
            as_skin / area(2 * per_face, phi),
        ));
    }
    Ok(LintelCheck {
        id: row.id,
        name: row.name.clone(),
        b,
        h,
        ln,
        bearing,
        leff,
        d: d / 1000.0,
        load_mode: mode,
        m_ed,
        v_ed,
        m_qp,
        as_req,
        as_min,
        as_prov,
        bottom,
        top,
        stirrups: (phi_w, spacing, legs),
        skin,
        zones,
        stirrup_mid,
        bottom_hook,
        cnom: c_w,
        items,
        notes,
        suggest_h: None,
    })
}

/// The stirrups' zones from the spacing each place needs (`need`: mm
/// from an end, spacing mm): the supports' `s1`, the middle's `s_cap`
/// (ρw,min, sl,max) and, between them when they are 50 mm or more apart,
/// one halfway (by 25 mm) – the sample's "á 125, 150, 200 mm". Each zone
/// reaches past the last place that needs a closer spacing than the next
/// zone's, in whole spaces from where the one before ends (the first
/// stirrup at the cover). A zone reaching the middle is the middle's.
pub fn stirrup_zones(
    s1: f64,
    s_cap: f64,
    cover: f64,
    length_mm: f64,
    need: &[(f64, f64)],
) -> (Vec<creabim_core::rebar::Zone>, f64) {
    if s1 >= s_cap - 1e-9 {
        return (vec![], s_cap);
    }
    let mut set = vec![s1];
    let s2 = (((s1 + s_cap) / 2.0) / 25.0 + 1e-9).floor() * 25.0;
    if s2 > s1 + 1e-9 && s2 < s_cap - 1e-9 {
        set.push(s2);
    }
    set.push(s_cap);
    let half = length_mm / 2.0;
    let mut zones = vec![];
    let mut start = cover;
    for w in set.windows(2) {
        let (si, next) = (w[0], w[1]);
        let reach = need
            .iter()
            .filter(|(_, s)| *s < next - 1e-9)
            .map(|(e, _)| *e)
            .fold(f64::NEG_INFINITY, f64::max);
        if reach < start - 1e-9 {
            continue;
        }
        let n = ((reach - start) / si - 1e-9).ceil().max(1.0);
        let len = n * si;
        if start + len >= half - si / 2.0 {
            // it reaches the middle: the middle's spacing
            return (zones, si);
        }
        zones.push(creabim_core::rebar::Zone {
            length: len,
            spacing: si,
            at: Default::default(),
        });
        start += len;
    }
    (zones, s_cap)
}

/// The least depth from `h` up, by 50 mm to 1,2 m, at which the lintel
/// holds; NAN when none does.
#[allow(clippy::too_many_arguments)]
fn deeper(
    n: &Norm,
    tables: &[ParamTable],
    s: &Settings,
    row: &statics::LineRow,
    acc: Option<(&Accidental, &statics::LineRow)>,
    b: f64,
    h: f64,
    bearing: f64,
) -> f64 {
    let mut d = ((h * 1000.0 / 50.0 + 1e-9).floor() + 1.0) * 0.05;
    while d <= 1.2 + 1e-9 {
        if check_lintel(n, tables, s, row, acc, b, d, bearing).is_ok_and(|c| c.ok()) {
            return (d * 1000.0).round() / 1000.0;
        }
        d += 0.05;
    }
    f64::NAN
}

/// The span over the depth `d` against what needs no deflection worked
/// out (7.4.2, 7.16, 7.17): `k` of tab. 7.4N, `span` in m. `as_req` is no
/// less than As,min: under it (7.16.a) grows past all bounds.
#[allow(clippy::too_many_arguments)]
pub(crate) fn slender_item(
    n: &Norm,
    what: &str,
    k: f64,
    span: f64,
    b: f64,
    d: f64,
    as_req: f64,
    as_prov: f64,
) -> (String, String, f64) {
    let rho0 = n.fck.sqrt() * 1e-3;
    let rho = (as_req.max(1e-9) / (b * d)).max(1e-9);
    let base = if rho <= rho0 {
        11.0 + 1.5 * n.fck.sqrt() * rho0 / rho
            + 3.2 * n.fck.sqrt() * (rho0 / rho - 1.0).max(0.0).powf(1.5)
    } else {
        11.0 + 1.5 * n.fck.sqrt() * rho0 / rho
    };
    let mut ld = k * base * (500.0 / (n.fyk * as_req.max(1e-9) / as_prov));
    if span > 7.0 {
        ld *= 7.0 / span;
    }
    let is = span * 1000.0 / d;
    (
        format!("Ohybová štíhlosť{what} (7.4.2, 7.16)"),
        format!("leff/d = {} ≤ {} (K = {})", f1(is), f1(ld), f2(k)),
        is / ld,
    )
}

/// Cracks without working out their width (7.3.2, 7.3.3) of a section
/// `(b, h, d)` with `bars` pulled by bending, their axes `side` + φ/2 from
/// the side faces; `share` is the quasi-permanent moment over the design
/// one. The steel's stress σs with it.
pub(crate) fn crack_items(
    n: &Norm,
    what: &str,
    (b, h, d): (f64, f64, f64),
    bars: (usize, f64),
    as_req: f64,
    side: f64,
    share: f64,
) -> (Vec<(String, String, f64)>, f64) {
    let as_prov = area(bars.0, bars.1);
    let k = if h <= 300.0 {
        1.0
    } else if h >= 800.0 {
        0.65
    } else {
        1.0 - 0.35 * (h - 300.0) / 500.0
    };
    let as_min = 0.4 * k * n.fctm * (b * h / 2.0) / n.fyk;
    let least = (
        format!("As,min proti trhlinám{what} (7.3.2)"),
        format!(
            "kc·k·fct,eff·Act/σs = {} mm² ≤ As = {} mm²",
            f1(as_min),
            f1(as_prov)
        ),
        as_min / as_prov,
    );
    let sigma_s = n.fyd * share * (as_req.min(as_prov) / as_prov);
    let (phi_star, s_max) = n.crack_limits(sigma_s);
    let spacing = if bars.0 > 1 {
        (b - 2.0 * side - bars.1) / (bars.0 as f64 - 1.0)
    } else {
        b
    };
    let phi_s = phi_star.map(|p| p * (n.fctm / 2.9) * 0.4 * (h / 2.0) / (2.0 * (h - d)));
    let ok_phi = phi_s.map(|p| bars.1 / p);
    let ok_s = s_max.map(|m| spacing / m);
    let u = match (ok_phi, ok_s) {
        (Some(a), Some(b)) => a.min(b),
        (Some(a), None) | (None, Some(a)) => a,
        _ => f64::INFINITY,
    };
    let width = (
        format!("Trhliny bez výpočtu{what} (7.3.3)"),
        format!(
            "σs ≈ {:.0} MPa (kvázistála), wmax = {} mm: Ø{:.0} ≤ φs = {} mm alebo s = {:.0} ≤ {} mm",
            sigma_s,
            f1(n.wmax),
            bars.1,
            phi_s.map_or("–".into(), f1),
            spacing,
            s_max.map_or("–".into(), |v| format!("{v:.0}"))
        ),
        u,
    );
    (vec![least, width], sigma_s)
}

/// Checks a ring beam as a peripheral tie: Ftie,per = li·q1, at least Q2
/// (9.15), `li`
/// the tie's bay, m; its bars (4 in the corners) at fyk (9.10.1(4)). `on` is the wall it runs
/// on: what bears on that wall bears on every piece of its ring beam.
#[allow(clippy::too_many_arguments)]
pub fn check_ring(
    n: &Norm,
    id: ElementId,
    name: &str,
    li: f64,
    b: f64,
    h: f64,
    on: Option<ElementId>,
    td: &TakeDown,
    phi_min: f64,
) -> RingCheck {
    let f_tie = (li * n.tie_q1).max(n.tie_q2);
    let as_req = f_tie * 1000.0 / n.fyk;
    let phi = ring_phi(as_req, phi_min);
    // what the trusses put on its wall
    let mut reactions = Load::ZERO;
    let mut uplift: Option<f64> = None;
    let walls: Vec<ElementId> = td
        .walls
        .iter()
        .filter(|w| w.ring == Some(id) || Some(w.id) == on)
        .map(|w| w.id)
        .collect();
    for t in &td.trusses {
        for r in &t.reactions {
            if walls.contains(&r.onto) {
                reactions = reactions.plus(r.down);
                if let Some(u) = r.wind.and_then(|w| w.uplift_ed) {
                    uplift = Some(uplift.map_or(u, |x: f64| x.min(u)));
                }
            }
        }
    }
    let mut notes = vec![];
    if uplift.is_some() {
        notes.push("väzníky na ňom zdvíha vietor: kotvy väzníkov do venca podľa reakcie".into());
    }
    RingCheck {
        id,
        name: name.into(),
        length: li,
        li,
        b,
        h,
        f_tie,
        as_req,
        bars: (4, phi),
        as_prov: area(4, phi),
        reactions,
        uplift,
        notes,
    }
}

/// The least indicative concrete class by exposure (annex E, tab. E.1SK).
const T_EXPOSURE: &str = "stat_concrete_exposure";

/// A warning where `concrete` is under the class the SK NA indicates for
/// `exposure` (tab. E.1SK, informative); none without the table.
pub(crate) fn exposure_note(
    tables: &[ParamTable],
    concrete: &str,
    exposure: &str,
) -> Option<String> {
    let t = tables.iter().find(|t| t.id == T_EXPOSURE)?;
    let col = t.columns.iter().position(|c| c == "class")?;
    let row = t
        .rows
        .iter()
        .find(|r| r.first().is_some_and(|k| k == exposure))?;
    let class = row.get(col)?.trim();
    let fck = |c: &str| -> Option<f64> {
        c.trim()
            .trim_start_matches('C')
            .split('/')
            .next()?
            .parse()
            .ok()
    };
    (fck(concrete)? < fck(class)? - 1e-9).then(|| {
        format!(
            "pozor: betón {concrete} je pod indikatívnou triedou {class} pre prostredie {exposure} (príloha E, tab. E.1SK)"
        )
    })
}

/// The bars, 4 in the corners, no thinner than `phi_min` that give a ring
/// beam `as_req` mm².
fn ring_phi(as_req: f64, phi_min: f64) -> f64 {
    BARS.iter()
        .copied()
        .find(|p| *p >= phi_min - 1e-9 && area(4, *p) >= as_req - 1e-9)
        .unwrap_or(BARS[BARS.len() - 1])
}

/// The peripheral tie is one, continuous round the corners (9.10.2.2(1)):
/// ring beams whose ends meet there, and the pieces of one wall, take the
/// largest force of them all, so the same bars run all round.
fn share_round_corners(model: &Model, n: &Norm, rings: &mut [RingCheck], phi_min: f64) {
    let beams: Vec<_> = rings
        .iter()
        .map(|r| match model.get(r.id).map(|e| &e.kind) {
            Some(ElementKind::Beam(b)) => Some((b, creabim_core::masonry::ring_wall(model, b))),
            _ => None,
        })
        .collect();
    let meet = |i: usize, j: usize| -> bool {
        let (Some((a, wa)), Some((b, wb))) = (&beams[i], &beams[j]) else {
            return false;
        };
        let reach = (a.width + b.width) / 2.0 + 0.1;
        a.level == b.level
            && ((wa.is_some() && wa == wb)
                || [a.start, a.end]
                    .iter()
                    .any(|p| [b.start, b.end].iter().any(|q| p.distance(*q) < reach)))
    };
    for _ in 0..rings.len() {
        let mut changed = false;
        for i in 0..rings.len() {
            for j in 0..rings.len() {
                if i != j && rings[j].f_tie > rings[i].f_tie + 1e-9 && meet(i, j) {
                    rings[i].f_tie = rings[j].f_tie;
                    changed = true;
                }
            }
        }
        if !changed {
            break;
        }
    }
    for r in rings {
        r.as_req = r.f_tie * 1000.0 / n.fyk;
        r.bars = (4, ring_phi(r.as_req, phi_min));
        r.as_prov = area(4, r.bars.1);
    }
}

/// All RC lintels and ring beams of the take-down checked; or why not.
pub struct Checks {
    /// By the take-down row's id (several lintels may share a name).
    pub lintels: Vec<(ElementId, Result<LintelCheck, String>)>,
    pub rings: Vec<RingCheck>,
    pub missing: Vec<String>,
    pub norm: Option<Norm>,
}

pub fn check_all(model: &Model, td: &TakeDown, tables: &[ParamTable], s: &Settings) -> Checks {
    // the site's altitude as the take-down found it: the snow's ψ by it
    let s = &Settings {
        altitude: Some(td.altitude),
        ..s.clone()
    };
    let norm = match Norm::of(tables, &s.concrete, &s.concrete_exposure) {
        Ok(n) => n,
        Err(m) => {
            return Checks {
                lintels: vec![],
                rings: vec![],
                missing: m,
                norm: None,
            }
        }
    };
    let by = statics::Assessment::new(model, tables, s);
    let mut lintels = vec![];
    for l in &td.lintels {
        let Some(e) = model.get(l.id) else { continue };
        let ElementKind::Beam(b) = &e.kind else {
            continue;
        };
        let Some(cast) = b.lintel.as_ref().and_then(|x| x.cast) else {
            continue;
        };
        let acc = td
            .accidental()
            .and_then(|(a, t)| Some((a, t.lintels.iter().find(|x| x.id == l.id)?)));
        let mut c = check_lintel(
            &norm,
            by.tables(l.id),
            s,
            l,
            acc,
            b.width,
            b.depth,
            cast.bearing,
        );
        // a section that fails: the depth that holds (George 2026-12-09:
        // "treba posúdiť aj rozmery prekladov")
        if let Ok(c) = &mut c {
            c.notes.extend(by.note(by.existing(l.id)));
            c.notes
                .extend(exposure_note(tables, &s.concrete, &s.concrete_exposure));
            if !c.ok() {
                c.suggest_h = Some(deeper(
                    &norm,
                    tables,
                    s,
                    l,
                    acc,
                    b.width,
                    b.depth,
                    cast.bearing,
                ));
            }
        }
        lintels.push((l.id, c));
    }
    let mut rings = vec![];
    for e in model
        .iter()
        .filter(|e| creabim_core::structural::is_ring_beam(e))
    {
        let ElementKind::Beam(b) = &e.kind else {
            continue;
        };
        // by its wall: a ring beam cut by the lintels merged with it is
        // several pieces on one wall
        let on = creabim_core::masonry::ring_wall(model, b);
        let name = td
            .walls
            .iter()
            .find(|w| w.ring == Some(e.id) || Some(w.id) == on)
            .map(|w| format!("Veniec na {}", w.name))
            .unwrap_or_else(|| e.name.clone());
        rings.push(check_ring(
            &norm,
            e.id,
            &name,
            creabim_core::masonry::tie_bay(model, b),
            b.width,
            b.depth,
            on,
            td,
            s.bar_min,
        ));
        if let Some(r) = rings.last_mut() {
            r.length = b.length();
        }
    }
    share_round_corners(model, &norm, &mut rings, s.bar_min);
    // a lintel merged with ring beams carries their tie on through its
    // top bars (9.10.2.2): at least the ring beams' As, lapped into them
    for (id, c) in &mut lintels {
        let Ok(c) = c else { continue };
        let Some(ElementKind::Beam(b)) = model.get(*id).map(|e| &e.kind) else {
            continue;
        };
        if !creabim_core::masonry::lintel_in_ring(model, b) {
            continue;
        }
        let need = rings
            .iter()
            .filter(|r| match model.get(r.id).map(|e| &e.kind) {
                Some(ElementKind::Beam(rb)) => [rb.start, rb.end]
                    .iter()
                    .any(|p| [b.start, b.end].iter().any(|q| p.distance(*q) < 0.05)),
                _ => false,
            })
            .map(|r| r.as_req)
            .fold(0.0, f64::max);
        if need <= 0.0 {
            continue;
        }
        let (bm, c_w) = (c.b * 1000.0, c.cnom);
        if area(c.top.0, c.top.1) + 1e-6 < need {
            // never fewer bars than the stirrups' corners hold: the same
            // count thicker, or the fewest that fit
            let count = c.top.0;
            let fits = |phi: f64| {
                let gap = (norm.gap_k1 * phi)
                    .max(s.aggregate + norm.gap_k2)
                    .max(norm.gap_min);
                count as f64 * phi + (count as f64 - 1.0) * gap
                    <= bm - 2.0 * (c_w + s.stirrup) + 1e-9
            };
            let thicker = BARS
                .iter()
                .copied()
                .find(|p| *p >= c.top.1 - 1e-9 && area(count, *p) >= need - 1e-9 && fits(*p));
            let other = pick_bars(&norm, bm, c_w, s.stirrup, need, s.aggregate, c.top.1)
                .map(|p| (p.0.max(count), p.1));
            c.top = match (thicker.map(|p| (count, p)), other) {
                (Some(a), Some(b)) if area(b.0, b.1) < area(a.0, a.1) => b,
                (Some(a), _) => a,
                (None, Some(b)) => b,
                (None, None) => c.top,
            };
        }
        let have = area(c.top.0, c.top.1);
        c.items.push((
            "Obvodové ťahadlo cez preklad (9.10.2.2)".into(),
            format!(
                "veniec je spojený s prekladom: horná výstuž prekladu {}Ø{:.0} = {} mm² ≥ As venca {} mm², presahom do venca",
                c.top.0,
                c.top.1,
                f1(have),
                f1(need)
            ),
            need / have,
        ));
    }
    Checks {
        lintels,
        rings,
        missing: vec![],
        norm: Some(norm),
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// The values of pbs/statika-parametre.tsv the check reads (SK NA),
    /// for the tests only.
    pub fn test_tables() -> Vec<ParamTable> {
        let t = |id: &str, cols: &[&str], rows: &[&[&str]]| ParamTable {
            id: id.into(),
            norm: String::new(),
            edition: String::new(),
            columns: cols.iter().map(|c| c.to_string()).collect(),
            rows: rows
                .iter()
                .map(|r| r.iter().map(|c| c.to_string()).collect())
                .collect(),
            changed: vec![],
        };
        vec![
            t(
                statics::T_CONCRETE,
                &["key", "fck", "fctm"],
                &[&["C20/25", "20", "2,2"], &["C25/30", "25", "2,6"]],
            ),
            t(
                T_STRAIN,
                &["key", "fctk005", "eps_cu3"],
                &[&["C20/25", "1,5", "3,5"], &["C25/30", "1,8", "3,5"]],
            ),
            t(
                statics::T_CONCRETE_GAMMA,
                &["key", "value"],
                &[
                    &["gamma_c", "1,5"],
                    &["gamma_s", "1,15"],
                    &["alpha_cc", "1"],
                    &["alpha_ct", "1"],
                ],
            ),
            t(
                statics::T_REBAR,
                &["key", "fyk", "Es"],
                &[&["B500B", "500", "200"]],
            ),
            t(T_UNIT, &["key", "gamma_max"], &[&["concrete_normal", "24"]]),
            t(T_CLASS_SK, &["key", "fck_min"], &[&["XC1", "25"]]),
            t(T_CLASSES, &["key", "XC1"], &[&["S3", "10"], &["S4", "15"]]),
            t(
                statics::T_CONCRETE_COVER,
                &["key", "delta_c_dev"],
                &[&["XC1", "10"]],
            ),
            t(
                T_DETAIL,
                &["key", "value"],
                &[
                    &["As_min_a", "0,26"],
                    &["As_min_b", "0,0013"],
                    &["CRd_c", "0,18"],
                    &["rho_l_max", "0,02"],
                    &["fbd_coef", "2,25"],
                    &["eta1_good", "1"],
                    &["eta1_other", "0,7"],
                    &["eta2_limit", "32"],
                    &["lb_min_t", "0,3"],
                    &["lintel_minor_span", "2,0"],
                    &["skin_h", "1000"],
                ],
            ),
            t(
                T_NDP,
                &["key", "value"],
                &[
                    &["As_max", "0,04"],
                    &["vmin_coef", "0,035"],
                    &["nu1_coef", "0,6"],
                    &["nu1_fck", "250"],
                    &["alpha_cw", "1"],
                    &["cot_theta_min", "1"],
                    &["cot_theta_max", "2,5"],
                    &["rho_w_min", "0,08"],
                    &["s_l_max", "0,75"],
                    &["s_l_max_mm", "400"],
                    &["s_t_max", "0,75"],
                    &["s_t_max_mm", "600"],
                    &["beta1", "0,25"],
                    &["bar_gap_k1", "1,5"],
                    &["bar_gap_k2", "5"],
                    &["bar_gap_min", "20"],
                    &["tie_q1", "10"],
                    &["tie_q2", "70"],
                ],
            ),
            t(
                T_ANCHOR,
                &["key", "value"],
                &[
                    &["alpha1_hook", "0,7"],
                    &["lap_alpha6_max", "1,5"],
                    &["lap_l0_min_a", "0,3"],
                    &["lap_l0_min_phi", "15"],
                    &["lap_l0_min_mm", "200"],
                    &["link_tail_bend", "10"],
                    &["link_tail_bend_min", "70"],
                ],
            ),
            t(
                T_LD,
                &["key", "K"],
                &[&["simple", "1,0"], &["cantilever", "0,4"]],
            ),
            t(T_WMAX, &["key", "rc_qp"], &[&["X0_XC1", "0,4"]]),
            t(
                T_CRACK,
                &["key", "phi_04", "phi_03", "phi_02", "s_04", "s_03"],
                &[
                    &["160", "40", "32", "25", "300", "300"],
                    &["200", "32", "25", "16", "300", "250"],
                    &["240", "20", "16", "12", "250", "200"],
                    &["280", "16", "12", "8", "200", "150"],
                    &["320", "12", "10", "6", "150", "100"],
                    &["360", "10", "8", "5", "100", "50"],
                ],
            ),
            t(
                statics::T_COMBINATION,
                &["key", "value"],
                &[
                    &["expression", "6.10"],
                    &["gamma_G_sup", "1,35"],
                    &["gamma_Q", "1,5"],
                ],
            ),
            t(
                statics::T_PSI,
                &["key", "psi0", "psi1", "psi2"],
                &[
                    &["A", "0,7", "0,5", "0,3"],
                    &["snow_up_to_1000", "0,5", "0,2", "0"],
                ],
            ),
        ]
    }

    pub(crate) fn row(
        ln: f64,
        over: f64,
        rest: Load,
        points: Vec<(f64, Load, String)>,
    ) -> statics::LineRow {
        statics::LineRow {
            id: ElementId::new(),
            kind: statics::LineKind::Lintel,
            name: "P1".into(),
            storey: String::new(),
            length: ln,
            top: rest,
            own: 0.0,
            base: rest,
            width: 0.3,
            onto: vec![],
            ring: None,
            notes: vec![],
            lintel: Some(statics::LintelLoad {
                wall_g: 3.0,
                over,
                rest,
                points,
                ends: [None, None],
            }),
            ends: [statics::Load::ZERO; 2],
            ends_onto: [None; 2],
            spread: crate::statics::Load::ZERO,
            points: vec![],
        }
    }

    #[test]
    fn the_norm_reads_the_sk_values() {
        let n = Norm::of(&test_tables(), "C20/25", "XC1").unwrap();
        assert!((n.fcd - 20.0 / 1.5).abs() < 1e-9);
        assert!((n.fyd - 500.0 / 1.15).abs() < 1e-9);
        assert!((n.gamma_rc - 25.0).abs() < 1e-9);
        // C20/25 is under the SK XC1 limit C25/30: S4, 15 mm
        assert_eq!(n.class, 4);
        assert!((n.cmin_dur - 15.0).abs() < 1e-9);
        let n = Norm::of(&test_tables(), "C25/30", "XC1").unwrap();
        assert_eq!(n.class, 3);
        assert!((n.cmin_dur - 10.0).abs() < 1e-9);
        // ξlim of B500 with εcu3 3,5 ‰
        assert!((n.xi_lim() - 0.0035 / (0.0035 + 434.78 / 200000.0)).abs() < 1e-4);
    }

    #[test]
    fn a_missing_value_is_named() {
        let mut t = test_tables();
        t.retain(|t| t.id != T_LD);
        let e = Norm::of(&t, "C20/25", "XC1").unwrap_err();
        assert!(e.iter().any(|m| m.contains(T_LD)), "{e:?}");
    }

    /// A hand check: 1,5 m opening, 250 × 300 lintel resting 250 mm, the
    /// top of the wall within the triangle, 10 kN/m permanent + 3 kN/m
    /// imposed: leff = 1,5 + 2·0,125 = 1,75 m.
    #[test]
    fn a_lintel_under_a_slab() {
        let tables = test_tables();
        let n = Norm::of(&tables, "C20/25", "XC1").unwrap();
        let s = Settings::default();
        let rest = Load {
            g: 10.0,
            q: Some(3.0),
            s: Some(0.0),
        };
        let r = row(1.5, 0.3, rest, vec![]);
        let c = check_lintel(&n, &tables, &s, &r, None, 0.25, 0.3, 0.25).unwrap();
        assert!((c.leff - 1.75).abs() < 1e-9);
        let g = 10.0 + 25.0 * 0.25 * 0.3;
        let qd = 1.35 * g + 1.5 * 3.0;
        assert!((c.m_ed - qd * 1.75 * 1.75 / 8.0).abs() < 1e-6, "{}", c.m_ed);
        assert!((c.v_ed - qd * 1.75 / 2.0).abs() < 1e-6);
        // cnom to the stirrup 15 + 10 = 25 mm (S4, XC1, C20/25)
        assert!((c.cnom - 25.0).abs() < 1e-9);
        assert!(c.ok(), "{:#?}", c.items);
        assert!(c.as_prov >= c.as_req && c.as_prov >= c.as_min);
        assert!(c.reinforcement().contains("strmene Ø8"));
    }

    /// A short lintel the concrete alone carries in shear: no minimum
    /// shear reinforcement (6.2.1(4)), so one plain stirrup however wide;
    /// a longer one keeps 9.2.2(8)'s legs' spacing.
    #[test]
    fn a_short_lintel_needs_no_inner_stirrup() {
        let tables = test_tables();
        let n = Norm::of(&tables, "C20/25", "XC1").unwrap();
        let s = Settings::default();
        let rest = Load {
            g: 10.0,
            q: Some(3.0),
            s: Some(0.0),
        };
        let short = check_lintel(
            &n,
            &tables,
            &s,
            &row(1.5, 0.3, rest, vec![]),
            None,
            0.3,
            0.25,
            0.25,
        )
        .unwrap();
        assert_eq!(short.stirrups.2, 2, "{:#?}", short.items);
        assert!(short.items.iter().any(|i| i.0.contains("6.2.1(4)")));
        let long = check_lintel(
            &n,
            &tables,
            &s,
            &row(2.5, 0.3, rest, vec![]),
            None,
            0.3,
            0.25,
            0.25,
        )
        .unwrap();
        assert_eq!(long.stirrups.2, 4, "{:#?}", long.items);
        // the least diameter is the designer's: by the calculation alone Ø8
        // may do, Ø12 asked for gives Ø12
        let big = Settings {
            bar_min: 12.0,
            ..Settings::default()
        };
        let c = check_lintel(
            &n,
            &tables,
            &big,
            &row(1.5, 0.3, rest, vec![]),
            None,
            0.3,
            0.25,
            0.25,
        )
        .unwrap();
        assert!(
            c.bottom.1 >= 12.0 && c.top.1 >= 12.0,
            "{:?} {:?}",
            c.bottom,
            c.top
        );
    }

    /// A beam 1 m deep takes skin bars on its sides (7.3.3(3)).
    #[test]
    fn a_deep_lintel_gets_skin_bars() {
        let tables = test_tables();
        let n = Norm::of(&tables, "C20/25", "XC1").unwrap();
        let s = Settings::default();
        let rest = Load {
            g: 10.0,
            q: Some(3.0),
            s: Some(0.0),
        };
        let r = row(3.0, 1.2, rest, vec![]);
        let shallow = check_lintel(&n, &tables, &s, &r, None, 0.3, 0.5, 0.25).unwrap();
        assert_eq!(shallow.skin.0, 0);
        let deep = check_lintel(&n, &tables, &s, &r, None, 0.3, 1.0, 0.25).unwrap();
        // 0,4·0,5·2,2·(300·1000/2)/500 = 132 mm² → at least one bar a side
        assert!(deep.skin.0 >= 2 && deep.skin.0 % 2 == 0, "{:?}", deep.skin);
        assert!(area(deep.skin.0, deep.skin.1) >= 132.0 - 1e-6);
        let r2 = crate::rcbars::RebarNorm::of(&tables).unwrap();
        let bars = crate::rcbars::lintel_bars(&n, &r2, &deep, 3.5, false);
        assert!(bars
            .iter()
            .any(|b| b.role == creabim_core::rebar::Role::Distribution));
    }

    /// A tall wall over a short opening: only the triangle's masonry.
    #[test]
    fn a_lintel_under_a_tall_wall_carries_the_triangle() {
        let tables = test_tables();
        let n = Norm::of(&tables, "C20/25", "XC1").unwrap();
        let s = Settings::default();
        let rest = Load {
            g: 20.0,
            q: Some(5.0),
            s: Some(0.0),
        };
        let r = row(1.0, 2.0, rest, vec![]);
        let c = check_lintel(&n, &tables, &s, &r, None, 0.25, 0.25, 0.25).unwrap();
        assert!(c.load_mode.starts_with("murivo v trojuholníku"));
        let l = c.leff;
        let own = 25.0 * 0.25 * 0.25;
        let peak = 3.0 * 0.866 * l;
        let m = 1.35 * (own * l * l / 8.0 + peak * l * l / 12.0);
        assert!((c.m_ed - m).abs() < 1e-3, "{} {m}", c.m_ed);
    }

    /// A truss over the opening is a point load.
    #[test]
    fn a_truss_over_the_opening_is_a_point_load() {
        let tables = test_tables();
        let n = Norm::of(&tables, "C20/25", "XC1").unwrap();
        let s = Settings::default();
        let p = Load {
            g: 6.0,
            q: Some(0.0),
            s: Some(4.0),
        };
        let r = row(2.0, 0.3, Load::ZERO, vec![(1.0, p, "V-01".into())]);
        let c = check_lintel(&n, &tables, &s, &r, None, 0.25, 0.3, 0.25).unwrap();
        let l = c.leff;
        let own = 25.0 * 0.25 * 0.3;
        let m = 1.35 * (own * l * l / 8.0 + 6.0 * l / 4.0) + 1.5 * 4.0 * l / 4.0;
        assert!((c.m_ed - m).abs() < 1e-6, "{} {m}", c.m_ed);
        assert!(c.notes.iter().any(|x| x.contains("V-01")));
    }

    #[test]
    fn a_ring_beam_is_a_tie() {
        let n = Norm::of(&test_tables(), "C20/25", "XC1").unwrap();
        let c = check_ring(
            &n,
            ElementId::new(),
            "V1",
            10.0,
            0.25,
            0.25,
            None,
            &TakeDown::default(),
            8.0,
        );
        assert!((c.f_tie - 100.0).abs() < 1e-9);
        assert!((c.as_req - 200.0).abs() < 1e-9);
        assert_eq!(c.bars, (4, 8.0));
        let c = check_ring(
            &n,
            ElementId::new(),
            "V2",
            4.0,
            0.25,
            0.25,
            None,
            &TakeDown::default(),
            8.0,
        );
        assert!((c.f_tie - 70.0).abs() < 1e-9);
    }

    #[test]
    fn a_concrete_under_its_exposures_class_is_told() {
        let t = [ParamTable {
            id: T_EXPOSURE.into(),
            norm: String::new(),
            edition: String::new(),
            columns: vec!["key".into(), "class".into()],
            rows: vec![vec!["XC3".into(), "C25/30".into()]],
            changed: vec![],
        }];
        let note = exposure_note(&t, "C20/25", "XC3").unwrap();
        assert!(note.contains("C25/30"));
        assert!(exposure_note(&t, "C25/30", "XC3").is_none());
        assert!(exposure_note(&t, "C12/15", "XC1").is_none());
    }

    /// Two ring beams meeting in a corner are one tie: the larger force
    /// goes round it; one joined in from the side keeps its own.
    #[test]
    fn a_tie_takes_its_largest_force_round_the_corner() {
        use creabim_core::members::Beam;
        use creabim_core::{Element, Transaction};
        let n = Norm::of(&test_tables(), "C20/25", "XC1").unwrap();
        let mut m = Model::new();
        let floor = Element::new(
            "1. NP",
            ElementKind::Level(creabim_core::Level {
                elevation: 0.0,
                height: 3.0,
            }),
        );
        let level = floor.id;
        Transaction::new("level")
            .insert(floor)
            .apply(&mut m)
            .unwrap();
        let mut put = |a: [f64; 2], b: [f64; 2], li: f64| {
            let mut beam = Beam::new(level, a.into(), b.into());
            (beam.width, beam.depth) = (0.25, 0.25);
            let e = Element::new("ring", ElementKind::Beam(beam));
            let id = e.id;
            Transaction::new("ring").insert(e).apply(&mut m).unwrap();
            check_ring(&n, id, "V", li, 0.25, 0.25, None, &TakeDown::default(), 8.0)
        };
        let mut rings = vec![
            put([0.0, 0.125], [12.0, 0.125], 12.0),
            put([0.125, 0.25], [0.125, 5.0], 5.0),
            put([6.0, 0.25], [6.0, 5.0], 5.0),
        ];
        share_round_corners(&m, &n, &mut rings, 8.0);
        let got: Vec<_> = rings.iter().map(|r| (r.f_tie, r.bars.1)).collect();
        assert_eq!(got, [(120.0, 10.0), (120.0, 10.0), (70.0, 8.0)]);
    }

    /// The bar marks of the hand-checked lintel: 2,0 m long, cover 25.
    #[test]
    fn a_lintels_bar_marks() {
        use creabim_core::rebar::{Role, Shape};
        let tables = test_tables();
        let n = Norm::of(&tables, "C20/25", "XC1").unwrap();
        let r = crate::rcbars::RebarNorm::of(&tables).unwrap();
        let s = Settings::default();
        let rest = Load {
            g: 10.0,
            q: Some(3.0),
            s: Some(0.0),
        };
        let c = check_lintel(
            &n,
            &tables,
            &s,
            &row(1.5, 0.3, rest, vec![]),
            None,
            0.25,
            0.3,
            0.25,
        )
        .unwrap();
        let bars = crate::rcbars::lintel_bars(&n, &r, &c, 2.0, false);
        let bottom = bars.iter().find(|b| b.role == Role::Bottom).unwrap();
        assert_eq!(bottom.length(), 1950.0);
        assert_eq!((bottom.count, bottom.phi), c.bottom);
        let st = bars.iter().find(|b| b.role == Role::Stirrups).unwrap();
        // 200 × 250 outer + 2 × 80 = 1060 → 1100
        assert!(
            matches!(st.shape, Shape::Stirrup { width, height, .. } if width == 200.0 && height == 250.0)
        );
        assert_eq!(st.length(), 1100.0);
        // R12 lapped, good bond: lb,rqd = 12/4 · 434,8/2,25 = 579,7; ×1,5
        assert_eq!(r.lap(&n, 12.0, true), 870.0);
        // merged with a ring beam: the top bars run on a lap each side
        let bars = crate::rcbars::lintel_bars(&n, &r, &c, 2.0, true);
        let top = bars.iter().find(|b| b.role == Role::Top).unwrap();
        let lap = r.lap(&n, top.phi, false);
        assert_eq!(
            top.length(),
            creabim_core::rebar::ceil50(1950.0 + 2.0 * lap)
        );
    }

    #[test]
    fn a_ring_beams_bar_marks() {
        use creabim_core::rebar::Role;
        let tables = test_tables();
        let n = Norm::of(&tables, "C20/25", "XC1").unwrap();
        let r = crate::rcbars::RebarNorm::of(&tables).unwrap();
        let ring = check_ring(
            &n,
            ElementId::new(),
            "V1",
            10.0,
            0.25,
            0.25,
            None,
            &TakeDown::default(),
            8.0,
        );
        let bars = crate::rcbars::ring_bars(&n, &r, &ring, &Settings::default());
        assert_eq!(bars.iter().map(|b| b.count).take(2).sum::<usize>(), 4);
        // 10 m in one 12 m bar: no lap
        assert!((bars[0].metres() - 20.0).abs() < 1e-9);
        let st = bars.iter().find(|b| b.role == Role::Stirrups).unwrap();
        // d = 250 − 25 − 8 − 4 = 213; 0,75·d = 160 → 150 mm
        assert_eq!(st.spacing, Some(150.0));
        // 9950 between the covers: 66 × 150, the odd 50 shared by the two
        // middle spaces, so 68 stirrups
        assert_eq!(st.count, 68);
    }

    const G_HEAVY: f64 = 60.0;
    const Q_HEAVY: f64 = 20.0;

    #[test]
    fn stirrup_zones_follow_the_shear() {
        // 125 needed within 400 mm of an end, 150 to 700, else 200
        let need: Vec<(f64, f64)> = (0..=150)
            .map(|i| {
                let e = i as f64 * 10.0;
                let s = if e <= 400.0 {
                    125.0
                } else if e <= 700.0 {
                    150.0
                } else {
                    200.0
                };
                (e, s)
            })
            .collect();
        let (z, mid) = stirrup_zones(125.0, 200.0, 25.0, 3000.0, &need);
        assert_eq!(mid, 200.0);
        // 125 from the cover past 400 (= 25 + 3 × 125 = 400), then 150
        // past 700 (400 + 2 × 150)
        assert_eq!(z.len(), 2, "{z:?}");
        assert_eq!((z[0].length, z[0].spacing), (375.0, 125.0));
        assert_eq!((z[1].length, z[1].spacing), (300.0, 150.0));
        // no zones when the supports need no closer stirrups
        assert!(stirrup_zones(200.0, 200.0, 25.0, 3000.0, &need)
            .0
            .is_empty());
        // a zone reaching the middle is the middle's
        let all: Vec<(f64, f64)> = need.iter().map(|(e, _)| (*e, 125.0)).collect();
        assert_eq!(
            stirrup_zones(125.0, 200.0, 25.0, 3000.0, &all),
            (vec![], 125.0)
        );
    }

    /// A lintel the shear needs stirrups in: closer at the supports.
    #[test]
    fn a_shear_lintel_gets_closer_stirrups_at_its_ends() {
        let tables = test_tables();
        let n = Norm::of(&tables, "C20/25", "XC1").unwrap();
        let s = Settings::default();
        let rest = Load {
            g: G_HEAVY,
            q: Some(Q_HEAVY),
            s: Some(0.0),
        };
        let c = check_lintel(
            &n,
            &tables,
            &s,
            &row(3.0, 0.4, rest, vec![]),
            None,
            0.25,
            0.4,
            0.25,
        )
        .unwrap();
        assert!(!c.zones.is_empty());
        assert_eq!(c.zones[0].spacing, c.stirrups.1);
        assert!(c.stirrup_mid > c.stirrups.1);
        for w in c.zones.windows(2) {
            assert!(w[1].spacing > w[0].spacing);
        }
    }

    /// A hook shortens the anchorage (α1 = 0,7) only where cd > 3φ
    /// (STN EN 1992-1-1 tab. 8.2, obr. 8.3 b).
    #[test]
    fn a_hook_needs_cd_over_three_bars() {
        let tables = test_tables();
        let n = Norm::of(&tables, "C20/25", "XC1").unwrap();
        let s = Settings::default();
        let rest = Load {
            g: 40.0,
            q: Some(10.0),
            s: Some(0.0),
        };
        let r = row(3.5, 0.25, rest, vec![]);
        let c = check_lintel(&n, &tables, &s, &r, None, 0.25, 0.4, 0.25).unwrap();
        let a = c
            .items
            .iter()
            .find(|i| i.0.starts_with("Kotvenie v podpore"))
            .unwrap();
        assert!(a.1.contains("α1 = 1,0"), "{}", a.1);
        assert!(a.2 > 1.0);
    }

    /// Bottom bars that anchor only with hooks are drawn and weighed with
    /// them; straight ones typed instead are named.
    #[test]
    fn a_lintel_anchored_by_hooks_gets_hooked_bars() {
        use creabim_core::rebar::{Role, Shape};
        let tables = test_tables();
        let n = Norm::of(&tables, "C20/25", "XC1").unwrap();
        let r = crate::rcbars::RebarNorm::of(&tables).unwrap();
        let s = Settings::default();
        let rest = Load {
            g: 10.0,
            q: Some(3.0),
            s: Some(0.0),
        };
        let mut c = check_lintel(
            &n,
            &tables,
            &s,
            &row(1.5, 0.3, rest, vec![]),
            None,
            0.25,
            0.3,
            0.25,
        )
        .unwrap();
        assert!(!c.bottom_hook);
        c.bottom_hook = true;
        c.bottom = (3, 12.0);
        let bars = crate::rcbars::lintel_bars(&n, &r, &c, 2.0, false);
        let bottom = bars.iter().find(|b| b.role == Role::Bottom).unwrap();
        assert_eq!(
            bottom.shape,
            Shape::Hooked {
                length: 1950.0,
                hook: 100.0
            }
        );
        assert_eq!(bottom.length(), 2150.0);
    }

    /// A lintel too shallow for its load: the depth that holds.
    #[test]
    fn a_failing_lintel_gets_a_depth() {
        let tables = test_tables();
        let n = Norm::of(&tables, "C20/25", "XC1").unwrap();
        let s = Settings::default();
        let rest = Load {
            g: 40.0,
            q: Some(10.0),
            s: Some(0.0),
        };
        let r = row(3.5, 0.25, rest, vec![]);
        let c = check_lintel(&n, &tables, &s, &r, None, 0.25, 0.25, 0.45).unwrap();
        assert!(!c.ok());
        let h = deeper(&n, &tables, &s, &r, None, 0.25, 0.25, 0.45);
        assert!(h > 0.25 && h <= 1.2, "{h}");
        assert!(check_lintel(&n, &tables, &s, &r, None, 0.25, h, 0.45)
            .unwrap()
            .ok());
        assert!(
            !check_lintel(&n, &tables, &s, &r, None, 0.25, h - 0.05, 0.45)
                .unwrap()
                .ok()
        );
    }

    /// The masonry tables as George's file holds them (EN 1996-1-1 6.1.3,
    /// 8.1.6, tab. 3.3, 3.6.1.2; PORFIX fk; SK γM).
    fn masonry_tables() -> Vec<ParamTable> {
        creabim_core::fireparams::parse(
            "#table stat_masonry_concentrated\n#columns key\tvalue\n\
             beta_a\t0,3\nbeta_b\t1,5\nbeta_c\t1,1\nab_aef_max\t0,45\nbeta_min\t1,0\n\
             beta_max_a\t1,25\nbeta_max\t1,5\nspread_deg\t60\nbearing_min_mm\t90\n\
             #table stat_masonry_k\n#columns key\tgeneral\tthin\nclay_2\t0,45\t0,70\n\
             #table stat_masonry_fk\n#columns key\tvalue\nalpha_general\t0,7\nbeta_general\t0,3\n\
             fb_max_general\t75\nfm_max\t20\nfm_max_fb\t2\n\
             #table stat_masonry_gamma\n#columns key\tvalue\ncat1_designed\t2,00\ncat2\t2,50\n\
             #table stat_masonry_strength\n#columns key\tmaker\tgroup\tfk\tfb\tfm\tunit\tmortar\tgamma\ttext\n\
             P2-440\tPORFIX\t1\t1,6\t\t\taac\tthin\tcat2\t\n\
             Brick 30\tAcme\t2\t\t10\t5\tclay\tgeneral\tcat1_designed\t\n",
        )
    }

    fn end(material: &str, room: [f64; 2]) -> statics::EndBearing {
        statics::EndBearing {
            wall: ElementId::new(),
            material: material.into(),
            thick: 0.3,
            hc: 2.5,
            along: true,
            room,
        }
    }

    #[test]
    fn the_masonry_under_a_lintel_end_is_checked_by_6_1_3() {
        let t = masonry_tables();
        // by an opening, 1 m of pier: lefm = 0,25 + 1,25/tan 60° = 0,9717,
        // Ab/Aef = 0,075/0,2915, a1 = 0 → β = 1,5 − 1,1·0,2573 = 1,217;
        // fd = 1,6/2,5 → NRdc = 1,217·0,075·0,64 MN = 58,4 kN
        let (text, u) = bearing_check(&t, &end("PORFIX P2-440 300", [1.0, 0.0]), 29.2, 0.25, 0.3)
            .unwrap()
            .unwrap();
        assert!((u - 0.5).abs() < 1e-3, "{u} {text}");
        assert!(text.contains("= 58,4"), "{text}");
        // a light load: the 90 mm minimum (8.1.6) is what counts
        let (_, u) = bearing_check(&t, &end("PORFIX P2-440 300", [1.0, 0.0]), 1.0, 0.25, 0.3)
            .unwrap()
            .unwrap();
        assert!((u - 0.09 / 0.25).abs() < 1e-9);
        // too much: it asks for a longer bearing
        let (text, u) = bearing_check(&t, &end("PORFIX P2-440 300", [1.0, 0.0]), 70.0, 0.25, 0.3)
            .unwrap()
            .unwrap();
        assert!(u > 1.0 && text.contains("≥ potrebné 3"), "{text}");
        // Group 2 units: β = 1 (6.1.3(3)); fk = 0,45·10^0,7·5^0,3 (3.2)
        let m = masonry_of(&t, "Acme Brick 30 P+D").unwrap();
        let fk = 0.45 * 10f64.powf(0.7) * 5f64.powf(0.3);
        assert!((m.fk - fk).abs() < 1e-9 && m.group == 2 && (m.gamma - 2.0).abs() < 1e-9);
        let (_, u) = bearing_check(&t, &end("Acme Brick 30 P+D", [1.0, 0.0]), 100.0, 0.25, 0.3)
            .unwrap()
            .unwrap();
        assert!(
            (u - 100.0 / (0.075 * fk / 2.0 * 1000.0)).abs() < 1e-9,
            "{u}"
        );
        // concrete is not masonry; an unknown masonry is named
        assert!(
            bearing_check(&t, &end("Betón C20/25", [1.0, 0.0]), 10.0, 0.25, 0.3)
                .unwrap()
                .is_none()
        );
        assert!(
            bearing_check(&t, &end("Kameň", [1.0, 0.0]), 10.0, 0.25, 0.3)
                .unwrap_err()
                .contains("Kameň")
        );
    }

    #[test]
    fn a_row_for_blocks_in_mortar_leaves_out_the_dryfix_ones() {
        let t = creabim_core::fireparams::parse(
            "#table stat_masonry_gamma\n#columns key\tvalue\ncat1\t2,2\n\
             #table stat_masonry_strength\n#columns key\tmaker\tgroup\tfk\tgamma\texclude\n\
             30 Profi P12\tPorotherm\t3\t3,14\tcat1\tDryfix\n",
        );
        assert!(
            (masonry_of(&t, "Porotherm 30 Profi P12").unwrap().fk * 100.0 - 314.0).abs() < 1e-6
        );
        assert!(masonry_of(&t, "Porotherm 30 Profi P12 Dryfix").is_err());
    }

    /// The accidental situation (exceptional snow) governs where Cesl·S
    /// outweighs the persistent factors, with its own γM.
    #[test]
    fn exceptional_snow_governs_a_lintel_under_a_light_roof() {
        let tables = test_tables();
        let n = Norm::of(&tables, "C20/25", "XC1").unwrap();
        let s = Settings::default();
        let rest = Load {
            g: 5.0,
            q: Some(0.0),
            s: Some(20.0),
        };
        let r = row(1.5, 0.3, rest, vec![]);
        let acc = |cesl: f64| Accidental {
            region: "1".into(),
            cesl,
            gamma_g: 1.0,
            q: [0.5, 0.3],
            w: [0.0, 0.0],
        };
        let run = |a: Option<&Accidental>| {
            check_lintel(&n, &tables, &s, &r, a.map(|a| (a, &r)), 0.25, 0.3, 0.25).unwrap()
        };
        let plain = run(None);
        let light = run(Some(&acc(1.0)));
        assert!((plain.m_ed - light.m_ed).abs() < 1e-9);
        assert!((plain.as_req - light.as_req).abs() < 1e-9);
        let heavy = run(Some(&acc(3.0)));
        assert!(heavy.as_req > plain.as_req, "{heavy:?}");
        assert!(heavy.v_ed > plain.v_ed);
    }
}
