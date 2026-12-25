//! RC columns by STN EN 1992-1-1 + NA (George 2026-12-10: "nevidel som,
//! že by bola riešená výstuž stĺpov železobetónových"), and the RC frame
//! the monolithic beams and columns make ("prečo nepočítame spojitosť
//! rámu?": the porch beams joined in concrete to each other, to the
//! columns and into the ring beam).
//!
//! The frame: the RC beams of the take-down and the RC columns under them
//! as a space frame (crate::frame3d, linear elastic, uncracked sections
//! with Ecm – 5.4), rigid joints between them. A beam's end in a wall's
//! ring beam is taken twice – hinged and fixed – and every result is the
//! worse of the two (the ring beam on masonry holds the end somewhere in
//! between). A column's foot on its pad is hinged unless set fixed. Load
//! cases G, Q, S from the take-down's beam rows (their own weight in G),
//! combined by STN EN 1990 (6.10 / 6.10a,b) with each variable leading.
//!
//! A column: imperfection ei = θi·l0/2 (5.2(7)), slenderness λ = l0/i
//! against λlim = 20·A·B·C/√n ≤ 75 (5.8.3.1, SK NA.2.31), the second
//! order by the nominal curvature (5.8.8, SK NA.2.34 allows it), creep
//! φef = φ(∞,t0)·M0Eqp/M0Ed (5.8.4) with φ(∞,t0) from annex B, minimum
//! eccentricity e0 (6.1(4)), the section's N–M resistance by strain
//! compatibility with the rectangular stress block (6.1, 3.1.7(3)),
//! biaxial bending (5.8.9, 5.39); bars and links by 9.5 and the SK NA
//! (φmin 10 mm, scl,tmax = min(15φ; b; 300 mm)), cover 4.4.1.
//!
//! Every value of the norm comes from the project's tables (private,
//! user licensed, pbs/statika-parametre.tsv): one missing stops the check
//! and is named, never guessed.

use crate::frame3d::{Case, Frame, LineLoad, Member, Node, Solution};
use crate::rclintel::{Norm, BARS, T_DETAIL, T_NDP, T_STRAIN};
use crate::statics::{self, value, Load, Settings, TakeDown};
use creabim_core::fireparams::ParamTable;
use creabim_core::{ElementId, ElementKind, Model, Profile};
use glam::{DVec2, DVec3};

pub const T_COLUMN: &str = "stat_concrete_column";
pub const T_CREEP: &str = "stat_concrete_creep";

/// The diameters links are made of, mm.
const LINKS: [f64; 4] = [6.0, 8.0, 10.0, 12.0];

/// The rules for columns, from the tables.
#[derive(Clone, Debug, PartialEq)]
pub struct ColNorm {
    pub theta0: f64,
    pub ah_coef: f64,
    pub ah_min: f64,
    pub am_coef: f64,
    pub ei_ratio: f64,
    pub e0_ratio: f64,
    pub e0_min: f64,
    pub lim_coef: f64,
    pub a_coef: f64,
    pub c_unknown: f64,
    pub m0e_a: f64,
    pub m0e_b: f64,
    pub r0: f64,
    pub bphi_a: f64,
    pub bphi_fck: f64,
    pub bphi_l: f64,
    pub creep_phi_max: f64,
    pub creep_l_max: f64,
    /// (NEd/NRd, a) of 5.39.
    pub biax: [(f64, f64); 3],
    pub link_phi_min: f64,
    pub link_ratio: f64,
    pub link_reduce: f64,
    pub lap_phi: f64,
    pub restrained: f64,
    pub round_min: f64,
    pub nu: f64,
    pub lambda_max: f64,
    pub phi_min: f64,
    pub link_s_phi: f64,
    pub link_s_mm: f64,
    pub as_min_n: f64,
    pub as_min_ac: f64,
    pub as_max: f64,
    pub c_sin: f64,
    pub c_const: f64,
    pub n_bal: f64,
    pub eps_c3: f64,
    /// MPa.
    pub ecm: f64,
    pub fcm: f64,
    creep: [f64; 14],
    /// s of the cement classes S, N, R (3.1.2(6)), for concrete loaded
    /// before 28 days; none in tables from before.
    cement_s: [Option<f64>; 3],
}

impl ColNorm {
    pub fn of(tables: &[ParamTable], concrete: &str) -> Result<ColNorm, Vec<String>> {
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
        let mut c = |k: &str| v(T_COLUMN, k, "value");
        let theta0 = c("theta0");
        let ah_coef = c("alpha_h_coef");
        let ah_min = c("alpha_h_min");
        let am_coef = c("alpha_m_coef");
        let ei_ratio = c("ei_ratio");
        let e0_ratio = c("e0_ratio");
        let e0_min = c("e0_min");
        let lim_coef = c("lambda_lim_coef");
        let a_coef = c("A_coef");
        let c_unknown = c("C_unknown");
        let m0e_a = c("m0e_a");
        let m0e_b = c("m0e_b");
        let r0 = c("r0_coef");
        let bphi_a = c("beta_phi_a");
        let bphi_fck = c("beta_phi_fck");
        let bphi_l = c("beta_phi_lambda");
        let creep_phi_max = c("creep_phi_max");
        let creep_l_max = c("creep_lambda_max");
        let biax = [
            (0.1, c("biax_n_01")),
            (0.7, c("biax_n_07")),
            (1.0, c("biax_n_10")),
        ];
        let link_phi_min = c("link_phi_min");
        let link_ratio = c("link_phi_ratio");
        let link_reduce = c("link_reduce");
        let lap_phi = c("lap_phi");
        let restrained = c("restrained_max");
        let round_min = c("round_bars_min");
        let nu = c("nu");
        let mut n = |k: &str| v(T_NDP, k, "value");
        let lambda_max = n("lambda_lim_max");
        let phi_min = n("col_phi_min");
        let link_s_phi = n("col_link_s_phi");
        let link_s_mm = n("col_link_s_mm");
        let as_max = n("As_max");
        let mut d = |k: &str| v(T_DETAIL, k, "value");
        let as_min_n = d("As_min_col_N");
        let as_min_ac = d("As_min_col");
        let c_sin = d("c_curv_sin");
        let c_const = d("c_curv_const");
        let n_bal = d("n_bal");
        let eps_c3 = v(T_STRAIN, concrete, "eps_c3") / 1000.0;
        let ecm = v(statics::T_CONCRETE, concrete, "Ecm") * 1000.0;
        let fcm = v(statics::T_CONCRETE, concrete, "fcm");
        let mut k = |k: &str| v(T_CREEP, k, "value");
        let creep = [
            k("rh_coef"),
            k("fcm_limit"),
            k("beta_fcm"),
            k("beta_t0_a"),
            k("beta_t0_exp"),
            k("alpha1_exp"),
            k("alpha2_exp"),
            k("t0_a"),
            k("t0_b"),
            k("t0_exp"),
            k("t0_min"),
            k("cement_S"),
            k("cement_N"),
            k("cement_R"),
        ];
        let cement_s = ["s_S", "s_N", "s_R"].map(|k| value(tables, T_CREEP, k, "value"));
        if !miss.is_empty() {
            return Err(miss);
        }
        Ok(ColNorm {
            theta0,
            ah_coef,
            ah_min,
            am_coef,
            ei_ratio,
            e0_ratio,
            e0_min,
            lim_coef,
            a_coef,
            c_unknown,
            m0e_a,
            m0e_b,
            r0,
            bphi_a,
            bphi_fck,
            bphi_l,
            creep_phi_max,
            creep_l_max,
            biax,
            link_phi_min,
            link_ratio,
            link_reduce,
            lap_phi,
            restrained,
            round_min,
            nu,
            lambda_max,
            phi_min,
            link_s_phi,
            link_s_mm,
            as_min_n,
            as_min_ac,
            as_max,
            c_sin,
            c_const,
            n_bal,
            eps_c3,
            ecm,
            fcm,
            creep,
            cement_s,
        })
    }

    /// fck(t0) of concrete loaded at `t0` days, MPa (3.1.2(5), 3.1, 3.2);
    /// none before 28 days without the cement's s in the tables.
    fn fck_at(&self, fck: f64, t0: f64, cement: &str) -> Option<f64> {
        if t0 >= 28.0 {
            return Some(fck);
        }
        let s = match cement {
            "S" => self.cement_s[0],
            "R" => self.cement_s[2],
            _ => self.cement_s[1],
        }?;
        let beta = (s * (1.0 - (28.0 / t0).sqrt())).exp();
        Some((beta * self.fcm - 8.0).clamp(1.0, fck))
    }

    /// φ(∞,t0) by annex B (B.1–B.9, βc(∞,t0) = 1): h0 mm, RH %, t0 days,
    /// cement class S, N or R.
    pub fn phi_inf(&self, h0: f64, rh: f64, t0: f64, cement: &str) -> f64 {
        let [rh_c, fcm_lim, b_fcm, bt_a, bt_e, a1_e, a2_e, t_a, t_b, t_e, t_min, cs, cn, cr] =
            self.creep;
        let fcm = self.fcm;
        let a1 = (fcm_lim / fcm).powf(a1_e);
        let a2 = (fcm_lim / fcm).powf(a2_e);
        let core = (1.0 - rh / 100.0) / (rh_c * h0.cbrt());
        let phi_rh = if fcm <= fcm_lim {
            1.0 + core
        } else {
            (1.0 + core * a1) * a2
        };
        let beta_fcm = b_fcm / fcm.sqrt();
        let alpha = match cement {
            "S" => cs,
            "R" => cr,
            _ => cn,
        };
        let t0 = (t0 * (t_a / (t_b + t0.powf(t_e)) + 1.0).powf(alpha)).max(t_min);
        let beta_t0 = 1.0 / (bt_a + t0.powf(bt_e));
        phi_rh * beta_fcm * beta_t0
    }

    /// The exponent a of 5.39 for a rectangle at NEd/NRd.
    fn biax_a(&self, ratio: f64) -> f64 {
        let p = self.biax;
        if ratio <= p[0].0 {
            return p[0].1;
        }
        for w in p.windows(2) {
            if ratio <= w[1].0 {
                let t = (ratio - w[0].0) / (w[1].0 - w[0].0);
                return w[0].1 + t * (w[1].1 - w[0].1);
            }
        }
        p[2].1
    }
}

/// A column's section, mm: a rectangle `b` (along the column's own x)
/// by `h` (along its y), or a circle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shape {
    Rect { b: f64, h: f64 },
    Round { d: f64 },
}

impl Shape {
    fn of(p: &Profile) -> Shape {
        match *p {
            Profile::Rectangle { width, depth } => Shape::Rect {
                b: width * 1000.0,
                h: depth * 1000.0,
            },
            Profile::Round { diameter } => Shape::Round {
                d: diameter * 1000.0,
            },
        }
    }

    pub fn area(&self) -> f64 {
        match *self {
            Shape::Rect { b, h } => b * h,
            Shape::Round { d } => std::f64::consts::PI * d * d / 4.0,
        }
    }

    pub fn perimeter(&self) -> f64 {
        match *self {
            Shape::Rect { b, h } => 2.0 * (b + h),
            Shape::Round { d } => std::f64::consts::PI * d,
        }
    }

    /// The depth in direction `k` (0: along h, bent by My; 1: along b).
    fn depth(&self, k: usize) -> f64 {
        match *self {
            Shape::Rect { b, h } => {
                if k == 0 {
                    h
                } else {
                    b
                }
            }
            Shape::Round { d } => d,
        }
    }

    fn least(&self) -> f64 {
        match *self {
            Shape::Rect { b, h } => b.min(h),
            Shape::Round { d } => d,
        }
    }

    fn largest(&self) -> f64 {
        match *self {
            Shape::Rect { b, h } => b.max(h),
            Shape::Round { d } => d,
        }
    }

    /// The width at `y` mm from the compressed face in direction `k`.
    fn width_at(&self, k: usize, y: f64) -> f64 {
        match *self {
            Shape::Rect { b, h } => {
                if k == 0 {
                    b
                } else {
                    h
                }
            }
            Shape::Round { d } => {
                let r = d / 2.0;
                let t = y - r;
                2.0 * (r * r - t * t).max(0.0).sqrt()
            }
        }
    }

    /// The radius of gyration in direction `k`, mm.
    fn radius(&self, k: usize) -> f64 {
        match *self {
            Shape::Round { d } => d / 4.0,
            _ => self.depth(k) / 12f64.sqrt(),
        }
    }

    pub fn label(&self) -> String {
        match *self {
            Shape::Rect { b, h } => format!("{b:.0} × {h:.0} mm"),
            Shape::Round { d } => format!("Ø {d:.0} mm"),
        }
    }
}

/// The longitudinal bars: n × φ, and for a rectangle the bars on each
/// face along b and along h (corners counted on both).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layout {
    pub n: usize,
    pub phi: f64,
    pub along: (usize, usize),
}

impl Layout {
    pub fn area(&self) -> f64 {
        self.n as f64 * std::f64::consts::PI * self.phi * self.phi / 4.0
    }

    /// The bars' centres, mm from the section's centre (x along b, y
    /// along h), `a` from the faces.
    fn bars(&self, shape: &Shape, a: f64) -> Vec<DVec2> {
        match *shape {
            Shape::Rect { b, h } => {
                let (nx, ny) = self.along;
                let (x0, y0) = (b / 2.0 - a, h / 2.0 - a);
                let mut out = vec![];
                for i in 0..nx {
                    let x = -x0 + 2.0 * x0 * i as f64 / (nx - 1) as f64;
                    out.push(DVec2::new(x, -y0));
                    out.push(DVec2::new(x, y0));
                }
                for j in 1..ny - 1 {
                    let y = -y0 + 2.0 * y0 * j as f64 / (ny - 1) as f64;
                    out.push(DVec2::new(-x0, y));
                    out.push(DVec2::new(x0, y));
                }
                out
            }
            Shape::Round { d } => {
                let r = d / 2.0 - a;
                (0..self.n)
                    .map(|i| {
                        let t = std::f64::consts::TAU * i as f64 / self.n as f64;
                        DVec2::new(r * t.cos(), r * t.sin())
                    })
                    .collect()
            }
        }
    }
}

/// The layout of a column's upright bars typed by hand: one in each
/// corner, the others shared by the faces, the longer ones first; bars of
/// several diameters count as the thinnest. None without upright bars.
pub fn typed_layout(bars: &[creabim_core::rebar::Bar], shape: &Shape) -> Option<Layout> {
    let up = || {
        bars.iter()
            .filter(|b| b.role == creabim_core::rebar::Role::Vertical && b.count > 0)
    };
    let n: usize = up().map(|b| b.count).sum();
    let phi = up().map(|b| b.phi).reduce(f64::min)?;
    match *shape {
        Shape::Round { .. } => Some(Layout {
            n,
            phi,
            along: (n, 0),
        }),
        Shape::Rect { b, h } => {
            let pairs = n.saturating_sub(4) / 2;
            let (more, less) = (pairs.div_ceil(2), pairs / 2);
            let along = if b > h {
                (2 + more, 2 + less)
            } else {
                (2 + less, 2 + more)
            };
            Some(Layout {
                n: 4 + 2 * pairs,
                phi,
                along,
            })
        }
    }
}

/// The section's resistance: concrete, steel and its strains.
struct Section<'a> {
    n: &'a Norm,
    c: &'a ColNorm,
    shape: Shape,
    /// The bars: their places (mm from the centre) and the area of one.
    bars: Vec<DVec2>,
    bar_area: f64,
}

impl Section<'_> {
    /// N (compression +, N) and M about the centre (N·mm) with the
    /// neutral axis `x` mm under the compressed face in direction `k`.
    fn forces(&self, k: usize, x: f64) -> (f64, f64) {
        let (eta, lam) = self.n.block();
        // a zone narrowing towards the compressed face: 10 % less
        // (3.1.7(3), the note)
        let narrows = match self.shape {
            Shape::Rect { .. } => 1.0,
            Shape::Round { .. } => 0.9,
        };
        let fc = narrows * eta * self.n.fcd;
        let dd = self.shape.depth(k);
        let s = (lam * x).min(dd);
        let (mut nn, mut mm) = (0.0, 0.0);
        match self.shape {
            Shape::Rect { .. } => {
                let f = fc * self.shape.width_at(k, 0.0) * s;
                nn += f;
                mm += f * (dd / 2.0 - s / 2.0);
            }
            Shape::Round { .. } => {
                let steps = 120;
                let dy = s / steps as f64;
                for i in 0..steps {
                    let y = (i as f64 + 0.5) * dy;
                    let f = fc * self.shape.width_at(k, y) * dy;
                    nn += f;
                    mm += f * (dd / 2.0 - y);
                }
            }
        }
        let (ecu, ec3) = (self.n.eps_cu3, self.c.eps_c3);
        let yc = (1.0 - ec3 / ecu) * dd;
        for p in &self.bars {
            // the bar's depth under the compressed face
            let z = if k == 0 { p.y } else { p.x };
            let y = dd / 2.0 - z;
            let eps = if x <= dd {
                ecu * (x - y) / x
            } else {
                ec3 * (x - y) / (x - yc)
            };
            let mut sig = (self.n.es * eps).clamp(-self.n.fyd, self.n.fyd);
            // the bar takes the place of concrete in the block
            if y < s && sig > 0.0 {
                sig -= fc;
            }
            let f = sig * self.bar_area;
            nn += f;
            mm += f * (dd / 2.0 - y);
        }
        (nn, mm)
    }

    /// MRd (N·mm) at NEd (N) in direction `k`: none when NEd is more than
    /// the section carries.
    fn m_rd(&self, k: usize, ned: f64) -> Option<f64> {
        let dd = self.shape.depth(k);
        let (mut lo, mut hi) = ((1e-6 * dd).ln(), (1e4 * dd).ln());
        if self.forces(k, hi.exp()).0 < ned {
            return None;
        }
        if self.forces(k, lo.exp()).0 > ned {
            return Some(0.0);
        }
        for _ in 0..90 {
            let mid = 0.5 * (lo + hi);
            if self.forces(k, mid.exp()).0 < ned {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        Some(self.forces(k, hi.exp()).1.max(0.0))
    }

    /// The concrete's largest stress (MPa) under a service N (N,
    /// compression +) and M (N·mm) in direction `k`: elastic, the
    /// concrete taking no tension.
    fn service_stress(&self, k: usize, nn: f64, mm: f64) -> f64 {
        if nn <= 0.0 {
            return 0.0;
        }
        let dd = self.shape.depth(k);
        let ae = self.n.es / self.c.ecm;
        // N and M for a stress growing by 1 MPa each mm from the axis
        let unit = |x: f64| {
            let s = x.min(dd);
            let steps = 100;
            let dy = s / steps as f64;
            let (mut n1, mut m1) = (0.0, 0.0);
            for i in 0..steps {
                let y = (i as f64 + 0.5) * dy;
                let f = self.shape.width_at(k, y) * (x - y) * dy;
                n1 += f;
                m1 += f * (dd / 2.0 - y);
            }
            for p in &self.bars {
                let y = dd / 2.0 - if k == 0 { p.y } else { p.x };
                // a pressed bar takes the place of concrete
                let a = if y < x { ae - 1.0 } else { ae };
                let f = a * self.bar_area * (x - y);
                n1 += f;
                m1 += f * (dd / 2.0 - y);
            }
            (n1, m1)
        };
        let e = mm.abs() / nn;
        let (mut lo, mut hi) = ((1e-3 * dd).ln(), (1e4 * dd).ln());
        for _ in 0..50 {
            let mid = 0.5 * (lo + hi);
            let (n1, m1) = unit(mid.exp());
            if m1 > e * n1 {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        let x = hi.exp();
        nn / unit(x).0 * x
    }

    fn as_total(&self) -> f64 {
        self.bar_area * self.bars.len() as f64
    }

    /// The reinforcement's radius of gyration in direction `k`, mm.
    fn is(&self, k: usize) -> f64 {
        let n = self.bars.len().max(1) as f64;
        let s: f64 = self
            .bars
            .iter()
            .map(|p| if k == 0 { p.y * p.y } else { p.x * p.x })
            .sum();
        (s / n).sqrt()
    }
}

/// The column's forces of one unit case (G, Q or S): N (compression +)
/// at its foot, and the end moments in direction k at the foot and the
/// head, kN and kNm.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EndForces {
    pub n: f64,
    pub m: [[f64; 2]; 2],
}

/// One RC column checked.
#[derive(Clone, Debug, PartialEq)]
pub struct ColumnCheck {
    pub id: ElementId,
    pub name: String,
    pub shape: Shape,
    /// The clear height and the effective length, m.
    pub l: f64,
    pub l0: f64,
    pub braced: bool,
    pub in_frame: bool,
    pub exposure: String,
    pub cnom: f64,
    /// The governing design forces: kN, kNm (direction 0 along h, 1
    /// along b).
    pub ned: f64,
    pub med: [f64; 2],
    pub lambda: [f64; 2],
    pub lambda_lim: f64,
    pub phi_inf: f64,
    pub phi_ef: f64,
    pub layout: Layout,
    pub as_min: f64,
    pub as_max: f64,
    /// Links: φ, spacing in the middle and at the ends, mm, and how far
    /// from each end the closer spacing runs, m.
    pub links: (f64, f64, f64),
    pub end_zone: f64,
    /// Ties holding middle bars (9.5.3(6)) in each set of links.
    pub ties: usize,
    /// Each check: its name, what it compares, the utilisation (≤ 1 ok).
    pub items: Vec<(String, String, f64)>,
    pub notes: Vec<String>,
}

impl ColumnCheck {
    pub fn utilisation(&self) -> f64 {
        self.items.iter().map(|i| i.2).fold(0.0, f64::max)
    }

    pub fn ok(&self) -> bool {
        self.utilisation() <= 1.0 + 1e-9
    }

    /// "4Ø10, strmene Ø8 á 150 (pri koncoch á 90)".
    pub fn reinforcement(&self) -> String {
        let (phw, s, se) = self.links;
        let ends = if se < s - 1e-6 {
            format!(" (pri koncoch á {se:.0} na {})", f2(self.end_zone))
        } else {
            String::new()
        };
        let ties = if self.ties > 0 {
            format!(", + {} spony v každom strmeni", self.ties)
        } else {
            String::new()
        };
        format!(
            "{}Ø{:.0}, strmene Ø{phw:.0} á {s:.0}{ends}{ties}",
            self.layout.n, self.layout.phi
        )
    }
}

/// One beam of the frame: the worst moments and shear by design, kNm and
/// kN, of each model of its ends.
#[derive(Clone, Debug, PartialEq)]
pub struct FrameBeam {
    pub id: ElementId,
    pub name: String,
    pub length: f64,
    /// (the model, M+ in the span, M− at a support, |V| max).
    pub cases: Vec<(String, f64, f64, f64)>,
    /// What each end is joined to.
    pub ends: [String; 2],
    /// Its section designed for the worst of the models.
    pub check: Option<Result<BeamCheck, String>>,
}

/// An RC beam of the frame designed: bars at the bottom (span) and the
/// top (supports), stirrups.
#[derive(Clone, Debug, PartialEq)]
pub struct BeamCheck {
    pub b: f64,
    pub h: f64,
    pub bottom: (usize, f64),
    pub top: (usize, f64),
    /// φ, spacing, mm.
    pub stirrups: (f64, f64),
    pub cnom: f64,
    pub items: Vec<(String, String, f64)>,
    pub notes: Vec<String>,
}

impl BeamCheck {
    pub fn utilisation(&self) -> f64 {
        self.items.iter().map(|i| i.2).fold(0.0, f64::max)
    }

    pub fn ok(&self) -> bool {
        self.utilisation() <= 1.0 + 1e-9
    }

    pub fn reinforcement(&self) -> String {
        format!(
            "{}Ø{:.0} dole, {}Ø{:.0} hore, strmene Ø{:.0} á {:.0}",
            self.bottom.0, self.bottom.1, self.top.0, self.top.1, self.stirrups.0, self.stirrups.1
        )
    }
}

/// What a frame beam's serviceability takes: the quasi-permanent moments
/// in the span and over the supports (≤ 0), kNm, its longest span between
/// supports and its longest free end, m.
#[derive(Clone, Copy, Debug, Default)]
pub struct Service {
    pub m_pos: f64,
    pub m_neg: f64,
    pub span: f64,
    pub free: f64,
}

/// Designs a frame beam b × h (m) for M+ (span), M− (supports, ≤ 0) and
/// V by design, kNm and kN: bending (3.1.7), As,min/As,max (9.2.1.1),
/// the top at least β1 of the span's moment (9.2.1.2(1)), shear (6.2.2,
/// 6.2.3) with ρw,min and sl,max (9.2.2), the span over the depth (7.4.2,
/// each span as a simple one, on the safe side) and cracks (7.3.3).
#[allow(clippy::too_many_arguments)]
pub fn check_beam(
    n: &Norm,
    s: &Settings,
    b: f64,
    h: f64,
    m_pos: f64,
    m_neg: f64,
    v_ed: f64,
    serv: &Service,
) -> BeamCheck {
    use crate::rclintel::{area, bending, crack_items, pick_bars, slender_item};
    let (bm, hm) = (b * 1000.0, h * 1000.0);
    let phi_w = s.stirrup;
    let c_w = phi_w.max(n.cmin_dur).max(10.0) + n.dc_dev;
    let mut items: Vec<(String, String, f64)> = vec![];
    let mut notes = vec![];
    let layer = |m: f64| -> ((usize, f64), f64, f64, f64) {
        let mut phi: f64 = 12.0;
        let mut bars = (2usize, phi);
        let (mut d, mut req, mut amin) = (0.0, 0.0, 0.0);
        for _ in 0..6 {
            let c_bar = (c_w + phi_w).max(phi.max(n.cmin_dur).max(10.0) + n.dc_dev);
            d = hm - c_bar - phi / 2.0;
            req = bending(n, bm, d, m.abs()).0;
            amin = (n.as_min_a * n.fctm / n.fyk * bm * d).max(n.as_min_b * bm * d);
            let need = if req.is_finite() { req.max(amin) } else { amin };
            let Some(p) = pick_bars(n, bm, c_w, phi_w, need, s.aggregate, s.bar_min) else {
                break;
            };
            bars = p;
            if (p.1 - phi).abs() < 1e-9 {
                break;
            }
            phi = p.1;
        }
        (bars, d, req, amin)
    };
    let m_top = (-m_neg).max(n.beta1 * m_pos);
    let (bottom, d, req_b, amin) = layer(m_pos);
    let (top, d_t, req_t, amin_t) = layer(m_top);
    let (eta, lambda) = n.block();
    let m_rd = |bars: (usize, f64), d: f64| {
        let a = area(bars.0, bars.1);
        let x = a * n.fyd / (lambda * eta * n.fcd * bm);
        a * n.fyd * (d - lambda * x / 2.0) / 1e6
    };
    for (what, m, bars, dd, req) in [
        ("Ohyb v poli (dolná výstuž)", m_pos, bottom, d, req_b),
        ("Ohyb nad podporou (horná výstuž)", m_top, top, d_t, req_t),
    ] {
        if !req.is_finite() {
            items.push((
                what.into(),
                "prierez nestačí: zväčšiť výšku".into(),
                f64::INFINITY,
            ));
            continue;
        }
        let mr = m_rd(bars, dd);
        items.push((
            format!("{what} (3.1.7)"),
            format!(
                "MEd = {} kNm ≤ MRd = {} kNm ({}Ø{:.0})",
                f2(m),
                f2(mr),
                bars.0,
                bars.1
            ),
            if mr > 0.0 { m / mr } else { f64::INFINITY },
        ));
    }
    if -m_neg < n.beta1 * m_pos {
        notes.push(format!(
            "horná výstuž aspoň na β1·MEd,pole = {} kNm (9.2.1.2(1), SK β1 = {})",
            f2(n.beta1 * m_pos),
            f2(n.beta1)
        ));
    }
    let as_b = area(bottom.0, bottom.1);
    let as_t = area(top.0, top.1);
    if serv.span > 1e-6 && req_b.is_finite() {
        items.push(slender_item(
            n,
            " v poli",
            n.k_simple,
            serv.span,
            bm,
            d,
            req_b.max(amin),
            as_b,
        ));
    }
    if serv.free > 1e-6 && req_t.is_finite() {
        items.push(slender_item(
            n,
            " konzoly",
            n.k_cantilever,
            serv.free,
            bm,
            d_t,
            req_t.max(amin_t),
            as_t,
        ));
    }
    let side = c_w + phi_w;
    if m_pos > 1e-6 && req_b.is_finite() {
        let share = serv.m_pos / m_pos;
        items.extend(crack_items(n, " v poli", (bm, hm, d), bottom, req_b, side, share).0);
    }
    if m_neg < -1e-6 && req_t.is_finite() {
        // the top bars may be there for β1 alone: their stress by M−
        let own = bending(n, bm, d_t, -m_neg).0;
        let share = serv.m_neg / m_neg;
        items.extend(crack_items(n, " nad podporou", (bm, hm, d_t), top, own, side, share).0);
    }
    items.push((
        "As,min (9.2.1.1(1))".into(),
        format!("As,min = {} mm² ≤ As = {} mm²", f1(amin), f1(as_b)),
        amin / as_b,
    ));
    // shear; by a support bent the other way the top bars are the pulled
    // ones (Asl, fig. 6.3): the weaker of the two layers
    let (as_v, d) = if -m_neg > 1e-9 {
        (as_b.min(as_t), d.min(d_t))
    } else {
        (as_b, d)
    };
    let vrdc = concrete_shear(n, bm, d, as_v);
    let z = 0.9 * d;
    let nu1 = n.nu1_a * (1.0 - n.fck / n.nu1_fck);
    let vrd_max = |cot: f64| n.alpha_cw * bm * z * nu1 * n.fcd / (cot + 1.0 / cot) / 1000.0;
    let mut cot = n.cot_max;
    while cot > n.cot_min + 1e-9 && vrd_max(cot) < v_ed {
        cot = (cot - 0.05).max(n.cot_min);
    }
    let asw = area(2, phi_w);
    let s_rho = asw / (n.rho_w_min * n.fck.sqrt() / n.fyk * bm);
    let s_l = (n.sl_max * d).min(n.sl_max_mm);
    let s_v = if v_ed > vrdc {
        asw * z * n.fyd * cot / (v_ed * 1000.0)
    } else {
        f64::INFINITY
    };
    let sp = ((s_rho.min(s_l).min(s_v) / 25.0).floor() * 25.0).max(25.0);
    let vrds = asw / sp * z * n.fyd * cot / 1000.0;
    items.push((
        "Šmyk (6.2.2, 6.2.3)".into(),
        format!(
            "VEd = {} kN; VRd,c = {} kN; strmene Ø{:.0} á {sp:.0}: VRd,s = {} kN, VRd,max = {} kN (ρw,min, sl,max 9.2.2)",
            f2(v_ed),
            f2(vrdc),
            phi_w,
            f2(vrds),
            f2(vrd_max(cot))
        ),
        (v_ed / vrds.max(vrdc)).max(v_ed / vrd_max(cot)),
    ));
    BeamCheck {
        b,
        h,
        bottom,
        top,
        stirrups: (phi_w, sp),
        cnom: c_w,
        items,
        notes,
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Columns {
    pub columns: Vec<(ElementId, Result<ColumnCheck, String>)>,
    pub beams: Vec<FrameBeam>,
    pub notes: Vec<String>,
    pub missing: Vec<String>,
}

fn f1(v: f64) -> String {
    format!("{v:.1}").replace('.', ",")
}

fn f2(v: f64) -> String {
    format!("{v:.2}").replace('.', ",")
}

/// Reinforced concrete by its material's name (not aerated concrete).
pub fn is_rc(model: &Model, material: Option<ElementId>) -> bool {
    creabim_core::structural::is_rc_material(model, material)
}

/// The STN EN 1990 factors (γ·ψ) of G, Q, S in each combination to
/// check: each variable leading in turn; the quasi-permanent factors.
pub fn combos(
    tables: &[ParamTable],
    cat: &str,
    altitude: f64,
) -> Option<(Vec<[f64; 3]>, [f64; 3])> {
    let snow = statics::snow_psi_key(altitude);
    let c = |k: &str| value(tables, statics::T_COMBINATION, k, "value");
    let t = tables.iter().find(|t| t.id == statics::T_COMBINATION)?;
    let expr = t.cell("expression", "value").trim().to_string();
    let (gg, gq) = (c("gamma_G_sup")?, c("gamma_Q")?);
    let p0q = value(tables, statics::T_PSI, cat, "psi0")?;
    let p0s = value(tables, statics::T_PSI, snow, "psi0")?;
    let p2q = value(tables, statics::T_PSI, cat, "psi2")?;
    let p2s = statics::snow_psi(tables, altitude, "psi2")?;
    let sets = match expr.as_str() {
        "6.10" => vec![[gg, gq, gq * p0s], [gg, gq * p0q, gq]],
        "6.10ab" => {
            let xi = c("xi")?;
            vec![
                [gg, gq * p0q, gq * p0s],
                [xi * gg, gq, gq * p0s],
                [xi * gg, gq * p0q, gq],
            ]
        }
        _ => return None,
    };
    Some((sets, [1.0, p2q, p2s]))
}

/// The STN EN 1990 factors (γ·ψ) of G, Q, S and the wind W: those of
/// `sets` with W accompanying, W leading, and W leading over G where it
/// helps (γG,inf). None without the wind's ψ0 or γG,inf.
pub fn wind_combos(
    tables: &[ParamTable],
    sets: &[[f64; 3]],
    cat: &str,
    snow: &str,
) -> Option<Vec<[f64; 4]>> {
    let p0 = |k: &str| value(tables, statics::T_PSI, k, "psi0");
    let gq = value(tables, statics::T_COMBINATION, "gamma_Q", "value")?;
    let gi = value(tables, statics::T_COMBINATION, "gamma_G_inf", "value")?;
    let (pq, ps, pw) = (p0(cat)?, p0(snow)?, p0("wind")?);
    let mut out: Vec<[f64; 4]> = sets.iter().map(|x| [x[0], x[1], x[2], gq * pw]).collect();
    // the permanent load as with any other leading variable
    let gg = sets.last()?[0];
    out.push([gg, gq * pq, gq * ps, gq]);
    out.push([gi, 0.0, 0.0, gq]);
    Some(out)
}

/// The wind on one column, characteristic: the moment it adds in each
/// direction (0 along h, 1 along b), either way, kNm, and how it came.
#[derive(Clone, Debug, Default, PartialEq)]
struct Wind {
    m: [f64; 2],
    text: String,
    notes: Vec<String>,
}

/// The wind on column `col`, `l` m high. In an exterior wall: the wall's
/// strip up to half way to the next cross walls or columns, on the column
/// held at its foot and by the ring beam (w·l²/8). Free-standing: the
/// wind on its own faces, w·l²/8 when its head is held (no larger at the
/// ends of a continuous one either), w·l²/2 at the foot of a cantilever.
fn column_wind(
    model: &Model,
    tables: &[ParamTable],
    s: &Settings,
    col: &FCol,
    l: f64,
    braced: bool,
    ze: Result<f64, String>,
) -> Result<Option<Wind>, String> {
    let turn = DVec2::from_angle(col.rotation.to_radians());
    let (ux, uy) = (turn, turn.perp());
    if col.in_wall {
        let Some(st) = creabim_core::masonry::wind_strip(model, col.id) else {
            return Ok(Some(Wind {
                notes: vec!["stĺp vo vnútornej stene: vietor naň nepôsobí".into()],
                ..Default::default()
            }));
        };
        let ze = ze?;
        let qp = statics::wind_qp(tables, s, ze)?;
        let b = st.width();
        // e = min(b; 2h) with the wind along the wall
        let e5 = st.across.min(2.0 * ze) / 5.0;
        let edge = st.to_start - st.before < e5 || st.to_end - st.after < e5;
        let (press, suck) = crate::wind::wall_net(
            tables,
            b * l,
            (ze / st.across.max(0.1), ze / st.length().max(0.1)),
            edge,
        )?;
        let c = press.max(suck);
        let m = qp * c * b * l * l / 8.0;
        let k = usize::from(st.out.dot(uy).abs() < st.out.dot(ux).abs());
        let mut out = Wind::default();
        out.m[k] = m;
        out.text = format!(
            "vietor na stenu: qp({} m) = {} kN/m², tlak cpe − cpi = {}, sanie {}, pás steny {} m → w = {} kN/m, Mw = w·l²/8 = {} kNm",
            f1(ze),
            f2(qp),
            f2(press),
            f2(suck),
            f2(b),
            f2(qp * c * b),
            f2(m)
        );
        out.notes.push(
            "vietor na stenu: stĺp nesie pás steny do polovice vzdialenosti k susedným priečnym stenám alebo stĺpom, dole aj hore (veniec) kĺbovo podopretý; vodorovná reakcia do venca sa tu neposudzuje"
                .into(),
        );
        return Ok(Some(out));
    }
    let ze = ze?.max(col.top);
    let qp = statics::wind_qp(tables, s, ze)?;
    let waits = || {
        "vietor na voľný stĺp nie je započítaný: chýba súčiniteľ sily cf,0 (STN EN 1991-1-4, obr. 7.23, tabuľka stat_wind_cf_rect)".to_string()
    };
    // its faces as built, the insulation and render with it
    let wrap = match model.get(col.id).map(|e| &e.kind) {
        Some(ElementKind::Column(c)) => c.wrap.clone(),
        _ => None,
    };
    let side = |i: usize| wrap.as_ref().map_or(0.0, |w| w.side(i) + w.plaster_on(i));
    let arm = if braced { 8.0 } else { 2.0 };
    let mut out = Wind::default();
    let mut texts = vec![];
    match col.shape {
        Shape::Rect { b, h } => {
            let bx = b / 1000.0 + side(1) + side(3);
            let hy = h / 1000.0 + side(0) + side(2);
            for (k, (w, d)) in [(bx, hy), (hy, bx)].into_iter().enumerate() {
                let cf = crate::wind::member_cf(tables, w, d).ok_or_else(waits)?;
                let q = qp * cf * w;
                out.m[k] = q * l * l / arm;
                texts.push(format!(
                    "cf = {}, šírka {} m → w = {} kN/m, Mw = {} kNm",
                    f2(cf),
                    f2(w),
                    f2(q),
                    f2(out.m[k])
                ));
            }
        }
        Shape::Round { d } => {
            let cf = value(tables, crate::wind::T_CF_ROUND, "cf0", "value").ok_or(
                "vietor na voľný stĺp nie je započítaný: chýba súčiniteľ sily cf,0 kruhového prierezu (STN EN 1991-1-4, 7.9.2, tabuľka stat_wind_cf_round)",
            )?;
            let w = d / 1000.0 + 2.0 * (0..4).map(side).fold(0.0, f64::max);
            let q = qp * cf * w;
            out.m[0] = q * l * l / arm;
            texts.push(format!(
                "cf = {}, šírka {} m → w = {} kN/m, Mw = {} kNm",
                f2(cf),
                f2(w),
                f2(q),
                f2(out.m[0])
            ));
        }
    }
    texts.dedup();
    out.text = format!(
        "vietor na stĺp: qp({} m) = {} kN/m², {} (w·l²/{arm:.0})",
        f1(ze),
        f2(qp),
        texts.join("; ")
    );
    out.notes
        .push("vietor na voľný stĺp: ψr = ψλ = 1,0 (na strane bezpečnej)".into());
    if !braced {
        out.notes.push(
            "nestužený stĺp: vodorovný vietor na strechu a prievlaky nad ním sa tu nepočíta".into(),
        );
    }
    Ok(Some(out))
}

/// The building's height for the wind, m above ±0,000: the top of its
/// highest roof, wall or column.
fn wind_height(model: &Model, tables: &[ParamTable], s: &Settings) -> Result<f64, String> {
    let mut z = 0.0f64;
    for e in model.iter() {
        match &e.kind {
            ElementKind::Roof(r) => {
                z = z.max(statics::roof_wind(r, r.base(model), tables, s)?.ze);
            }
            ElementKind::Column(c) if c.piece.is_none() => z = z.max(c.span(model).1),
            _ => {}
        }
    }
    Ok(z)
}

/// A frame node at `p`: the one already there (within 8 cm in plan and
/// 30 cm in height) or a new one.
fn node_at(f: &mut Frame, p: DVec3) -> usize {
    if let Some(i) = f
        .nodes
        .iter()
        .position(|n| n.p.truncate().distance(p.truncate()) < 0.08 && (n.p.z - p.z).abs() < 0.3)
    {
        return i;
    }
    f.nodes.push(Node::free(p));
    f.nodes.len() - 1
}

/// An RC beam of the frame.
struct FBeam {
    id: ElementId,
    name: String,
    a: DVec2,
    b: DVec2,
    /// Its axis's height, its top's and underside's, m.
    z: f64,
    top: f64,
    base: f64,
    width: f64,
    depth: f64,
    load: Load,
}

/// An RC column.
struct FCol {
    id: ElementId,
    name: String,
    pos: DVec2,
    rotation: f64,
    shape: Shape,
    bottom: f64,
    top: f64,
    in_wall: bool,
    own: f64,
    /// Its bars typed by hand, checked instead of designing them.
    typed: Option<Layout>,
    /// How deep its starter bars may stand in the footing under it, mm:
    /// the footing alone, to the cover on its underside.
    embed: Option<f64>,
}

/// VRd,c, kN, of a section `b` wide with the pulled bars `as_l` at depth
/// `d` (6.2.a, 6.2.b), without the good of a pressing force.
fn concrete_shear(n: &Norm, b: f64, d: f64, as_l: f64) -> f64 {
    let k = (1.0 + (200.0 / d).sqrt()).min(2.0);
    let rho = (as_l / (b * d)).min(n.rho_l_max);
    (n.crd_c * k * (100.0 * rho * n.fck).cbrt()).max(n.vmin * k.powf(1.5) * n.fck.sqrt()) * b * d
        / 1000.0
}

/// The column's shear `v` in each direction, kN (6.2.2, 6.2.3): by the
/// concrete alone or by its links `(φ, s)`, two legs; the bars' axes `a`
/// under the faces. A round one by the square drawn in it.
fn column_shear(
    n: &Norm,
    shape: &Shape,
    lay: &Layout,
    a: f64,
    (phw, s): (f64, f64),
    v: [f64; 2],
) -> (String, String, f64) {
    let one = crate::rclintel::area(1, lay.phi);
    let check = |k: usize| -> (f64, f64, f64) {
        let (b, d, pulled) = match shape {
            Shape::Rect { .. } => (
                shape.depth(1 - k),
                shape.depth(k) - a,
                lay.along.0.min(lay.along.1),
            ),
            Shape::Round { d } => {
                let side = d / std::f64::consts::SQRT_2;
                (side, (d + side) / 2.0 - a, (lay.n / 4).max(1))
            }
        };
        let d = d.max(1.0);
        let alone = concrete_shear(n, b, d, pulled as f64 * one);
        if v[k] <= alone {
            return (v[k], alone, v[k] / alone);
        }
        let z = 0.9 * d;
        let nu1 = n.nu1_a * (1.0 - n.fck / n.nu1_fck);
        let strut = |cot: f64| n.alpha_cw * b * z * nu1 * n.fcd / (cot + 1.0 / cot) / 1000.0;
        let mut cot = n.cot_max;
        while cot > n.cot_min + 1e-9 && strut(cot) < v[k] {
            cot = (cot - 0.05).max(n.cot_min);
        }
        let links = crate::rclintel::area(2, phw) / s * z * n.fyd * cot / 1000.0;
        let rd = links.min(strut(cot));
        (v[k], rd, v[k] / rd)
    };
    let (y, z) = (check(0), check(1));
    (
        "Šmyk (6.2.2, 6.2.3)".into(),
        format!(
            "VEd = {} kN ≤ VRd = {} kN; VEd = {} kN ≤ VRd = {} kN v druhom smere",
            f2(y.0),
            f2(y.1),
            f2(z.0),
            f2(z.1)
        ),
        y.2.max(z.2),
    )
}

/// The least relative flexibility of a fixed end (5.8.3.2(3), the note).
const FOOT_K: f64 = 0.1;

/// Under this mechanical reinforcement ratio ω creep is not left out
/// (5.8.4(4), the note).
const CREEP_OMEGA: f64 = 0.25;

/// Creep grows faster than the stress above 0,45·fck(t0) (3.1.4(4)):
/// φnl = φ·exp(1,5·(kσ − 0,45)) (3.7), kσ = σc/fck(t0).
const CREEP_LINEAR: f64 = 0.45;

fn creep_growth(k_sigma: f64) -> f64 {
    (1.5 * (k_sigma - CREEP_LINEAR).max(0.0)).exp()
}

/// A column's longer side is at most this many times the shorter (9.5.1).
const SLIM_SIDES: f64 = 4.0;

/// The check of the starter bars' anchorage: not the section's.
const STARTERS_ITEM: &str = "Zakotvenie čakačiek v základe (8.4.4)";

/// The frame of the RC beams and columns: built once, each model of the
/// beams' ends in walls solved for G, Q and S.
struct Built {
    frame: Frame,
    /// Members: (beam index, segment start t, end t) or a column.
    beam_members: Vec<(usize, usize)>,
    col_members: Vec<(usize, usize)>,
    /// The members ending in a wall (member, which end).
    wall_ends: Vec<(usize, usize)>,
    /// Each column's top beam underside, when a beam sits on it.
    col_head: Vec<Option<f64>>,
    /// Columns tied to a wall through the frame (braced).
    braced: Vec<bool>,
    ends: Vec<[String; 2]>,
}

/// Beam `b`'s longest span between supports and its longest free end, m:
/// `ends` name what each end is joined to (nothing: free), the columns
/// under it hold it on the way.
fn spans(b: &FBeam, ends: &[String; 2], cols: &[FCol]) -> (f64, f64) {
    let len = b.a.distance(b.b);
    let d = (b.b - b.a).normalize_or_zero();
    let mut at: Vec<f64> = cols
        .iter()
        .filter(|c| (c.top - b.base).abs() < 0.6)
        .filter_map(|c| {
            let t = (c.pos - b.a).dot(d);
            let off = (c.pos - b.a).perp_dot(d).abs();
            (t > -0.05 && t < len + 0.05 && off <= b.width / 2.0 + 0.15)
                .then_some(t.clamp(0.0, len))
        })
        .collect();
    if !ends[0].is_empty() {
        at.push(0.0);
    }
    if !ends[1].is_empty() {
        at.push(len);
    }
    at.sort_by(f64::total_cmp);
    let (Some(first), Some(last)) = (at.first(), at.last()) else {
        return (0.0, 0.0);
    };
    let span = at.windows(2).map(|w| w[1] - w[0]).fold(0.0, f64::max);
    let free = first.max(len - last);
    // a hand's width over a column is no cantilever
    (span, if free > 0.3 { free } else { 0.0 })
}

fn build(
    model: &Model,
    beams: &[FBeam],
    cols: &[FCol],
    s: &Settings,
    cn: &ColNorm,
    wall_names: &[(ElementId, String)],
) -> Built {
    let (walls, _) = statics::supports(model);
    let e = cn.ecm * 1000.0; // kN/m²
    let g = e / (2.0 * (1.0 + cn.nu));
    let mut f = Frame::default();
    let mut ends: Vec<[String; 2]> = vec![[String::new(), String::new()]; beams.len()];
    // a beam's end: on a column, on another beam's body, on a wall
    let on_body = |p: DVec2, z0: f64, z1: f64, skip: usize| -> Option<usize> {
        beams.iter().enumerate().position(|(j, o)| {
            j != skip
                && statics::seg_dist(p, o.a, o.b) <= o.width / 2.0 + 0.3
                && z1 > o.base - 0.05
                && z0 < o.top + 0.05
                && p.distance(o.a) > 0.05
                && p.distance(o.b) > 0.05
        })
    };
    let col_under = |p: DVec2, base: f64, reach: f64| -> Option<usize> {
        cols.iter()
            .enumerate()
            .filter(|(_, c)| c.pos.distance(p) < reach && (c.top - base).abs() < 0.6)
            .min_by(|x, y| x.1.pos.distance(p).total_cmp(&y.1.pos.distance(p)))
            .map(|x| x.0)
    };
    // the points where each beam's ends really are
    let mut canon: Vec<[DVec2; 2]> = vec![];
    for (i, bm) in beams.iter().enumerate() {
        let mut pts = [bm.a, bm.b];
        for (k, p) in pts.iter_mut().enumerate() {
            if let Some(c) = col_under(*p, bm.base, 0.3) {
                *p = cols[c].pos;
                ends[i][k] = cols[c].name.clone();
            } else if let Some(j) = on_body(*p, bm.base, bm.top, i) {
                let o = &beams[j];
                let d = (o.b - o.a).normalize_or_zero();
                let t = (*p - o.a).dot(d).clamp(0.0, o.a.distance(o.b));
                *p = o.a + d * t;
                ends[i][k] = o.name.clone();
            }
        }
        canon.push(pts);
    }
    // the points along each beam: its ends, columns under it, the ends of
    // beams joined into its side
    let mut beam_members = vec![];
    let mut wall_ends = vec![];
    let mut col_head: Vec<Option<f64>> = vec![None; cols.len()];
    for (i, bm) in beams.iter().enumerate() {
        let [a, b] = canon[i];
        let len = a.distance(b);
        if len < 0.05 {
            continue;
        }
        let d = (b - a) / len;
        let mut ts = vec![0.0, len];
        for (c, col) in cols.iter().enumerate() {
            let t = (col.pos - a).dot(d);
            let off = (col.pos - (a + d * t.clamp(0.0, len))).length();
            if t > -0.05
                && t < len + 0.05
                && off <= bm.width / 2.0 + 0.15
                && (col.top - bm.base).abs() < 0.6
            {
                ts.push(t.clamp(0.0, len));
                col_head[c] = Some(col_head[c].map_or(bm.base, |h: f64| h.min(bm.base)));
            }
        }
        for (j, pp) in canon.iter().enumerate() {
            if j == i {
                continue;
            }
            for p in pp {
                let t = (*p - a).dot(d);
                if t > 0.05 && t < len - 0.05 && (*p - (a + d * t)).length() < 0.02 {
                    ts.push(t);
                }
            }
        }
        ts.sort_by(f64::total_cmp);
        ts.dedup_by(|x, y| (*x - *y).abs() < 0.05);
        let ea = e * bm.width * bm.depth;
        let eiy = e * bm.width * bm.depth.powi(3) / 12.0;
        let eiz = e * bm.depth * bm.width.powi(3) / 12.0;
        let (bb, hh) = (bm.width.min(bm.depth), bm.width.max(bm.depth));
        let it = bb.powi(3)
            * hh
            * (1.0 / 3.0 - 0.21 * bb / hh * (1.0 - bb.powi(4) / (12.0 * hh.powi(4))));
        for w in ts.windows(2) {
            let pa = a + d * w[0];
            let pb = a + d * w[1];
            let na = node_at(&mut f, pa.extend(bm.z));
            let nb = node_at(&mut f, pb.extend(bm.z));
            f.members.push(Member {
                a: na,
                b: nb,
                ea,
                eiy,
                eiz,
                gj: g * it,
                up: DVec3::Z,
                hinge: [false, false],
                rod: false,
                tension_only: false,
            });
            beam_members.push((i, f.members.len() - 1));
        }
        // the ends on walls: held there
        for (k, p) in [a, b].iter().enumerate() {
            if !ends[i][k].is_empty() {
                continue;
            }
            let wall = walls.iter().find(|w| {
                statics::seg_dist(*p, w.a, w.b) <= w.thick / 2.0 + 0.05 && w.top >= bm.base - 0.1
            });
            if let Some(w) = wall {
                let ni = node_at(&mut f, p.extend(bm.z));
                f.nodes[ni].fix = [true; 6];
                let m = beam_members
                    .iter()
                    .rev()
                    .find(|x| x.0 == i && (f.members[x.1].a == ni || f.members[x.1].b == ni))
                    .map(|x| x.1);
                if let Some(m) = m {
                    wall_ends.push((m, usize::from(f.members[m].b == ni)));
                }
                ends[i][k] = wall_names
                    .iter()
                    .find(|x| x.0 == w.id)
                    .map(|x| format!("veniec na {}", x.1))
                    .unwrap_or_else(|| "veniec na stene".into());
            }
        }
    }
    // the columns under the beams
    let mut col_members = vec![];
    for (c, col) in cols.iter().enumerate() {
        let Some(head) = col_head[c] else { continue };
        let z = beams
            .iter()
            .filter(|b| (b.base - head).abs() < 1e-6)
            .map(|b| b.z)
            .next()
            .unwrap_or(head);
        let nb = node_at(&mut f, col.pos.extend(z));
        let na = node_at(&mut f, col.pos.extend(col.bottom));
        f.nodes[na].fix = [true; 6];
        let turn = DVec2::from_angle(col.rotation.to_radians());
        let up = turn.rotate(DVec2::Y).extend(0.0);
        let (ea, eiy, eiz, it) = match col.shape {
            Shape::Rect { b, h } => {
                let (b, h) = (b / 1000.0, h / 1000.0);
                let (bb, hh) = (b.min(h), b.max(h));
                (
                    e * b * h,
                    e * b * h.powi(3) / 12.0,
                    e * h * b.powi(3) / 12.0,
                    bb.powi(3)
                        * hh
                        * (1.0 / 3.0 - 0.21 * bb / hh * (1.0 - bb.powi(4) / (12.0 * hh.powi(4)))),
                )
            }
            Shape::Round { d } => {
                let d = d / 1000.0;
                let i = std::f64::consts::PI * d.powi(4) / 64.0;
                (
                    e * std::f64::consts::PI * d * d / 4.0,
                    e * i,
                    e * i,
                    2.0 * i,
                )
            }
        };
        f.members.push(Member {
            a: na,
            b: nb,
            ea,
            eiy,
            eiz,
            gj: g * it,
            up,
            hinge: [!s.col_base_fixed, false],
            rod: false,
            tension_only: false,
        });
        col_members.push((c, f.members.len() - 1));
    }
    // braced: a column whose frame reaches a wall
    let mut reach = vec![false; f.nodes.len()];
    for (m, _) in &wall_ends {
        reach[f.members[*m].a] = true;
        reach[f.members[*m].b] = true;
    }
    let beam_ids: std::collections::HashSet<usize> = beam_members.iter().map(|x| x.1).collect();
    loop {
        let mut grew = false;
        for (mi, m) in f.members.iter().enumerate() {
            if !beam_ids.contains(&mi) {
                continue;
            }
            if reach[m.a] != reach[m.b] {
                reach[m.a] = true;
                reach[m.b] = true;
                grew = true;
            }
        }
        if !grew {
            break;
        }
    }
    let mut braced = vec![false; cols.len()];
    for (c, m) in &col_members {
        braced[*c] = reach[f.members[*m].b];
    }
    for (c, col) in cols.iter().enumerate() {
        if col.in_wall {
            braced[c] = true;
        }
    }
    Built {
        frame: f,
        beam_members,
        col_members,
        wall_ends,
        col_head,
        braced,
        ends,
    }
}

/// The three unit cases (G, Q, S) of the frame.
fn cases(b: &Built, beams: &[FBeam], cols: &[FCol]) -> [Case; 3] {
    let mut out = [Case::default(), Case::default(), Case::default()];
    for (bi, m) in &b.beam_members {
        let l = beams[*bi].load;
        let w = [l.g, l.q.unwrap_or(0.0), l.s.unwrap_or(0.0)];
        for k in 0..3 {
            out[k].lines.push(LineLoad {
                member: *m,
                q: DVec3::new(0.0, 0.0, -w[k]),
            });
        }
    }
    for (c, m) in &b.col_members {
        let len = b.frame.length(&b.frame.members[*m]).max(1e-6);
        out[0].lines.push(LineLoad {
            member: *m,
            q: DVec3::new(0.0, 0.0, -cols[*c].own / len),
        });
    }
    out
}

/// The models of the beams' ends in walls: hinged, fixed.
const MODELS: [&str; 2] = ["kĺb vo venci", "votknutie do venca"];

/// The frame solved in each model: [model][case].
fn solve(b: &Built, cs: &[Case; 3]) -> Result<Vec<Vec<Solution>>, String> {
    let mut out = vec![];
    for fixed in [false, true] {
        let mut fr = b.frame.clone();
        for (m, end) in &b.wall_ends {
            fr.members[*m].hinge[*end] = !fixed;
        }
        let mut solver = fr.solver();
        let mut sols = vec![];
        for c in cs {
            sols.push(solver.solve(c).map_err(|e| match e {
                crate::frame3d::Error::Mechanism { node, .. } => format!(
                    "rám nie je stabilný (uzol {node} sa môže voľne pohybovať) – stĺp s kĺbovou pätou bez opory v stene; nastavte votknutie päty stĺpa"
                ),
                crate::frame3d::Error::NoSettle => "rám sa nepodarilo vyriešiť".into(),
            })?);
        }
        out.push(sols);
    }
    Ok(out)
}

/// What one pass over the columns and beams is told besides the model.
#[derive(Default)]
struct Pass<'a> {
    /// The accidental situation in place of the persistent one.
    accidental: Option<&'a statics::Accidental>,
    /// The bars of columns to check instead of designing them.
    bars: Vec<(ElementId, Layout)>,
    /// M+, M− and V the beams are to carry too, kNm and kN.
    beams: Vec<(ElementId, [f64; 3])>,
}

/// Checks the RC columns and solves the frame of the RC beams on them:
/// the persistent situation and, where the site has exceptional snow,
/// the accidental one with its γc and γs (2.4.2.4, tab. 2.1N).
pub fn check_columns(model: &Model, td: &TakeDown, tables: &[ParamTable], s: &Settings) -> Columns {
    let own = || pass(model, td, tables, s, &Pass::default());
    let Some((a, ta)) = td.accidental() else {
        return own();
    };
    let snow = |l: &statics::Load| l.s.is_some_and(|s| s > 1e-9);
    if !ta.columns.iter().any(|r| snow(&r.base)) && !ta.beams.iter().any(|r| snow(&r.base)) {
        return own();
    }
    let g = |k: &str| value(tables, statics::T_CONCRETE_GAMMA, k, "value");
    let (Some(gc), Some(gs), Some(gs0), Some(gc0)) = (
        g("gamma_c_acc"),
        g("gamma_s_acc"),
        g("gamma_s"),
        g("gamma_c"),
    ) else {
        let mut out = own();
        out.missing
            .push("γc, γs mimoriadnej situácie (stat_concrete_gamma)".into());
        return out;
    };
    let t2 = statics::with_values(
        tables,
        statics::T_CONCRETE_GAMMA,
        &[("gamma_c", "value", gc), ("gamma_s", "value", gs)],
    );
    let acc = |bars: Vec<(ElementId, Layout)>| {
        let p = Pass {
            accidental: Some(a),
            bars,
            ..Default::default()
        };
        pass(model, ta, &t2, s, &p)
    };
    // the beams by the envelope of both: the accidental M over what the
    // materials take more, V whole (on the safe side)
    let free = acc(vec![]);
    let gain = (gs0 / gs).min(gc0 / gc).max(1.0);
    let beams: Vec<(ElementId, [f64; 3])> = free
        .beams
        .iter()
        .map(|b| {
            let of = |f: fn(&(String, f64, f64, f64)) -> f64| b.cases.iter().map(f);
            let mp = of(|c| c.1).fold(0.0, f64::max) / gain;
            let mn = of(|c| c.2).fold(0.0, f64::min) / gain;
            (b.id, [mp, mn, of(|c| c.3).fold(0.0, f64::max)])
        })
        .collect();
    let mut out = pass(
        model,
        td,
        tables,
        s,
        &Pass {
            beams: beams.clone(),
            ..Default::default()
        },
    );
    let bars_of = |c: &Columns| -> Vec<(ElementId, Layout)> {
        let one =
            |x: &(ElementId, Result<ColumnCheck, String>)| Some((x.0, x.1.as_ref().ok()?.layout));
        c.columns.iter().filter_map(one).collect()
    };
    // the columns: the persistent design's bars in the accidental
    // situation, else the accidental design's bars in both
    let found = |c: &Columns, id: ElementId| {
        c.columns
            .iter()
            .find(|x| x.0 == id)
            .and_then(|x| x.1.clone().ok())
    };
    let kept = acc(bars_of(&out));
    let fails = |c: &Columns| {
        c.columns
            .iter()
            .any(|x| x.1.as_ref().is_ok_and(|c| !c.ok()))
    };
    let mut retried = None;
    if fails(&kept) {
        let p = Pass {
            bars: bars_of(&free),
            ..Default::default()
        };
        retried = Some(pass(model, td, tables, s, &p));
    }
    for (id, c) in out.columns.iter_mut() {
        let Ok(c) = c else { continue };
        let Some(mut worst) = found(&kept, *id) else {
            continue;
        };
        if !worst.ok() {
            if let (Some(p), Some(q)) = (
                retried.as_ref().and_then(|r| found(r, *id)),
                found(&free, *id),
            ) {
                if p.ok() && q.ok() {
                    *c = p;
                    worst = q;
                    c.notes
                        .push("výstuž určila mimoriadna situácia so snehom".into());
                }
            }
        }
        let by = worst
            .items
            .iter()
            .max_by(|x, y| x.2.total_cmp(&y.2))
            .map_or(String::new(), |i| format!("; najviac {}: {}", i.0, i.1));
        c.items.push((
            "Mimoriadna situácia so snehom (STN EN 1990, 6.4.3.3)".into(),
            format!(
                "Cesl = {}, γc = {}, γs = {}: NEd = {} kN{by}",
                f2(a.cesl),
                f2(gc),
                f2(gs),
                f1(worst.ned)
            ),
            worst.utilisation(),
        ));
    }
    for b in out.beams.iter_mut() {
        let Some((_, m)) = beams.iter().find(|x| x.0 == b.id) else {
            continue;
        };
        if let Some(Ok(c)) = &mut b.check {
            c.notes.push(format!(
                "mimoriadna situácia so snehom (Cesl = {}) je v návrhu: M+ {} kNm, M− {} kNm, VEd {} kN (momenty prepočítané na γ trvalej situácie)",
                f2(a.cesl),
                f2(m[0]),
                f2(m[1]),
                f2(m[2])
            ));
        }
    }
    out
}

/// One situation's pass of [`check_columns`].
fn pass(model: &Model, td: &TakeDown, tables: &[ParamTable], s: &Settings, p: &Pass) -> Columns {
    let mut out = Columns::default();
    let cn = match ColNorm::of(tables, &s.concrete) {
        Ok(c) => c,
        Err(m) => {
            out.missing = m;
            return out;
        }
    };
    let cat = s.default_use.split('_').next().unwrap_or("A").to_string();
    let snow = crate::statics::snow_psi_key(td.altitude);
    // each member by its own equation: a new one's, an existing one's
    let by = statics::Assessment::new(model, tables, s);
    type Sets = (Vec<[f64; 3]>, Option<Vec<[f64; 4]>>);
    let sets_of = |existing: bool| -> Option<(Sets, [f64; 3])> {
        let t = by.pick(existing);
        let (sets, qp) = combos(t, &cat, td.altitude)?;
        let both = match p.accidental {
            None => {
                let wind = wind_combos(t, &sets, &cat, snow);
                (sets, wind)
            }
            Some(a) => {
                let x = a.sets()[0];
                (
                    vec![[x[0], x[1], x[2]]],
                    Some(a.sets().into_iter().filter(|x| x[3] > 0.0).collect()),
                )
            }
        };
        Some((both, qp))
    };
    let (Some((new_sets, qp)), Some((old_sets, _))) = (sets_of(false), sets_of(true)) else {
        out.missing
            .push("γ, ψ (STN EN 1990) chýbajú v tabuľkách".into());
        return out;
    };
    let sets_for = |id: ElementId| {
        if by.existing(id) {
            &old_sets
        } else {
            &new_sets
        }
    };
    // the RC columns
    let mut cols = vec![];
    for r in &td.columns {
        let Some(e) = model.get(r.id) else { continue };
        let ElementKind::Column(c) = &e.kind else {
            continue;
        };
        if !is_rc(model, c.material) {
            continue;
        }
        let (bottom, top) = c.span(model);
        cols.push(FCol {
            id: r.id,
            name: r.name.clone(),
            pos: c.position,
            rotation: c.rotation,
            shape: Shape::of(&c.profile),
            bottom,
            top,
            in_wall: c.in_wall.is_some(),
            own: r.own,
            typed: c
                .rebar
                .as_ref()
                .and_then(|x| typed_layout(&x.bars, &Shape::of(&c.profile)))
                .or_else(|| p.bars.iter().find(|x| x.0 == r.id).map(|x| x.1)),
            embed: crate::rcbars::footing_under(model, c)
                .zip(crate::statics::value(
                    tables,
                    T_COLUMN,
                    "ground_cover",
                    "value",
                ))
                .map(|(f, cover)| f.depth * 1000.0 - cover),
        });
    }
    // the RC beams
    let mut beams = vec![];
    for r in &td.beams {
        let Some(e) = model.get(r.id) else { continue };
        let ElementKind::Beam(b) = &e.kind else {
            continue;
        };
        if !is_rc(model, b.material) {
            continue;
        }
        let top = model.level(b.level).map_or(0.0, |l| l.elevation)
            + creabim_core::members::storey_height(model, b.level)
            - b.top_offset;
        beams.push(FBeam {
            id: r.id,
            name: r.name.clone(),
            a: b.start,
            b: b.end,
            z: top - b.depth / 2.0,
            top,
            base: top - b.depth,
            width: b.width,
            depth: b.depth,
            load: r.base,
        });
    }
    let wall_names: Vec<(ElementId, String)> =
        td.walls.iter().map(|w| (w.id, w.name.clone())).collect();
    let built = build(model, &beams, &cols, s, &cn, &wall_names);
    let has_frame = !built.col_members.is_empty() || !built.beam_members.is_empty();
    let solved = if has_frame {
        let cs = cases(&built, &beams, &cols);
        match solve(&built, &cs) {
            Ok(x) => Some(x),
            Err(m) => {
                out.notes.push(m);
                None
            }
        }
    } else {
        None
    };
    // the beams' moments, each model
    if let Some(sol) = &solved {
        for (bi, bm) in beams.iter().enumerate() {
            let members: Vec<usize> = built
                .beam_members
                .iter()
                .filter(|x| x.0 == bi)
                .map(|x| x.1)
                .collect();
            if members.is_empty() {
                continue;
            }
            let mut cases_out = vec![];
            let mut serv = Service::default();
            (serv.span, serv.free) = spans(bm, &built.ends[bi], &cols);
            for (mi, model_sols) in sol.iter().enumerate() {
                if built.wall_ends.is_empty() && mi == 1 {
                    break;
                }
                let (mut mp, mut mn, mut vmax): (f64, f64, f64) = (0.0, 0.0, 0.0);
                for set in &sets_for(bm.id).0 {
                    for &m in &members {
                        let l = built.frame.length(&built.frame.members[m]);
                        for i in 0..=20 {
                            let x = l * i as f64 / 20.0;
                            let mut my = 0.0;
                            let mut vz = 0.0;
                            let mut quasi = 0.0;
                            for k in 0..3 {
                                let fo = model_sols[k].forces(m, x);
                                quasi += qp[k] * fo.my;
                                my += set[k] * fo.my;
                                vz += set[k] * fo.vz;
                            }
                            mp = mp.max(my);
                            mn = mn.min(my);
                            vmax = vmax.max(vz.abs());
                            serv.m_pos = serv.m_pos.max(quasi);
                            serv.m_neg = serv.m_neg.min(quasi);
                        }
                    }
                }
                cases_out.push((MODELS[mi].to_string(), mp, mn, vmax));
            }
            let more = p.beams.iter().find(|x| x.0 == bm.id);
            let more = more.map_or([0.0; 3], |x| x.1);
            let mp = cases_out.iter().map(|c| c.1).fold(more[0], f64::max);
            let mn = cases_out.iter().map(|c| c.2).fold(more[1], f64::min);
            let v = cases_out.iter().map(|c| c.3).fold(more[2], f64::max);
            let check = Some(
                Norm::of(tables, &s.concrete, &s.col_exposure_out)
                    .map(|n| {
                        let mut c = check_beam(&n, s, bm.width, bm.depth, mp, mn, v, &serv);
                        c.notes.extend(crate::rclintel::exposure_note(
                            tables,
                            &s.concrete,
                            &s.col_exposure_out,
                        ));
                        c.notes.extend(by.note(by.existing(bm.id)));
                        c
                    })
                    .map_err(|m| m.join(", ")),
            );
            out.beams.push(FrameBeam {
                id: bm.id,
                name: bm.name.clone(),
                length: bm.a.distance(bm.b),
                cases: cases_out,
                ends: built.ends[bi].clone(),
                check,
            });
        }
        if !built.wall_ends.is_empty() {
            out.notes.push(
                "Rám ŽB prievlakov a stĺpov: tuhé styčníky, lineárny výpočet s nevyrušenými prierezmi a Ecm (STN EN 1992-1-1, 5.4); koniec prievlaku vo venci na stene raz ako kĺb, raz ako votknutie – berie sa horší z oboch."
                    .into(),
            );
        }
    }
    let ze = if cols.is_empty() {
        Ok(0.0)
    } else {
        wind_height(model, tables, s)
    };
    for (c, col) in cols.iter().enumerate() {
        let row = td.columns.iter().find(|r| r.id == col.id);
        // its forces by unit case, each model
        let mut unit: Vec<[EndForces; 3]> = vec![];
        let in_frame = built.col_members.iter().any(|x| x.0 == c) && solved.is_some();
        if let (true, Some(sol)) = (in_frame, &solved) {
            let m = built.col_members.iter().find(|x| x.0 == c).unwrap().1;
            let l = built.frame.length(&built.frame.members[m]);
            for model_sols in sol {
                let mut u = [EndForces::default(); 3];
                for k in 0..3 {
                    let f0 = model_sols[k].forces(m, 0.0);
                    let f1 = model_sols[k].forces(m, l);
                    u[k] = EndForces {
                        n: -f0.n,
                        m: [[f0.my, f1.my], [f0.mz, f1.mz]],
                    };
                }
                unit.push(u);
            }
        } else if let Some(r) = row {
            let b = r.base;
            unit.push([
                EndForces {
                    n: b.g,
                    ..Default::default()
                },
                EndForces {
                    n: b.q.unwrap_or(0.0),
                    ..Default::default()
                },
                EndForces {
                    n: b.s.unwrap_or(0.0),
                    ..Default::default()
                },
            ]);
        } else {
            continue;
        }
        let head = built.col_head[c].unwrap_or(col.top);
        let l = (head - col.bottom).max(0.1);
        let braced = built.braced[c];
        let (sets, wind_sets) = sets_for(col.id);
        let wind = match wind_sets {
            None => Err("chýba ψ0 vetra alebo γG,inf (STN EN 1990)".to_string()),
            Some(_) => column_wind(model, tables, s, col, l, braced, ze.clone()),
        };
        let (wind, all) = match (wind, wind_sets) {
            (Ok(Some(w)), Some(ws)) => {
                let on = w.m.iter().any(|m| *m > 0.0);
                let mut all: Vec<[f64; 4]> = sets.iter().map(|x| [x[0], x[1], x[2], 0.0]).collect();
                if on {
                    all.extend(ws);
                }
                (w, all)
            }
            (r, _) => {
                let why = r.err().unwrap_or_default();
                let note = if why.starts_with("vietor") {
                    why
                } else {
                    format!("vietor na stĺp nie je započítaný: {why}")
                };
                (
                    Wind {
                        notes: vec![note],
                        ..Default::default()
                    },
                    sets.iter().map(|x| [x[0], x[1], x[2], 0.0]).collect(),
                )
            }
        };
        let mut res = check_column(
            tables, s, &cn, col, l, braced, in_frame, &unit, &all, qp, &wind,
        );
        if let Ok(c) = &mut res {
            c.notes.extend(by.note(by.existing(col.id)));
        }
        out.columns.push((col.id, res));
    }
    out
}

/// The least section, by 50 mm, of each RC column that no reinforcement
/// tried makes pass: the sections at least as large as now each way (a
/// round one's diameter) from the smallest area, each checked again in
/// the frame (its stiffness, its own weight), the first that passes with
/// its least reinforcement is proposed (George 2026-12-20). Only offered,
/// the model is not changed.
pub fn proposals(
    model: &Model,
    td: &TakeDown,
    tables: &[ParamTable],
    s: &Settings,
    cc: &Columns,
) -> Vec<crate::resize::Proposal> {
    // a column put in place of one that fails is a new one
    let s = &s.for_new();
    use crate::resize::{self, Proposal};
    const STEP: f64 = 0.05;
    const STEPS: usize = 10;
    let mut out = vec![];
    for (id, c) in &cc.columns {
        let Ok(c) = c else { continue };
        if c.ok() {
            continue;
        }
        let Some(e) = model.get(*id) else { continue };
        let ElementKind::Column(col) = &e.kind else {
            continue;
        };
        // its bars typed by hand are to be changed first
        if col.rebar.is_some() {
            continue;
        }
        // only its starter bars fail: the footing's matter
        if c.items
            .iter()
            .all(|i| i.2 <= 1.0 + 1e-9 || i.0 == STARTERS_ITEM)
        {
            continue;
        }
        let mm = |v: f64| format!("{:.0}", v * 1000.0);
        let label = |p: &Profile| match p {
            Profile::Rectangle { width, depth } => format!("{} × {} mm", mm(*width), mm(*depth)),
            Profile::Round { diameter } => format!("Ø {} mm", mm(*diameter)),
        };
        // the sections to try, the smallest area first (the squarer of equal)
        let mut tries: Vec<Profile> = vec![];
        match col.profile {
            Profile::Rectangle { width, depth } => {
                let (w0, d0) = (resize::step_up(width, STEP), resize::step_up(depth, STEP));
                for i in 0..=STEPS {
                    for j in 0..=STEPS {
                        let (w, d) = (w0 + i as f64 * STEP, d0 + j as f64 * STEP);
                        if w <= width + 1e-6 && d <= depth + 1e-6 {
                            continue;
                        }
                        tries.push(Profile::Rectangle { width: w, depth: d });
                    }
                }
                tries.sort_by(|a, b| {
                    let key = |p: &Profile| match p {
                        Profile::Rectangle { width, depth } => {
                            (width * depth, (width - depth).abs())
                        }
                        _ => (0.0, 0.0),
                    };
                    let (x, y) = (key(a), key(b));
                    x.0.total_cmp(&y.0).then(x.1.total_cmp(&y.1))
                });
            }
            Profile::Round { diameter } => {
                let d0 = resize::step_up(diameter + 1e-4, STEP);
                for i in 0..=STEPS {
                    tries.push(Profile::Round {
                        diameter: d0 + i as f64 * STEP,
                    });
                }
            }
        }
        let a0 = col.profile.area().max(1e-9);
        let mut p = Proposal {
            name: c.name.clone(),
            ids: vec![*id],
            from: label(&col.profile),
            to: None,
            util: None,
            note: String::new(),
            after: vec![],
        };
        for prof in tries {
            let mut e2 = e.clone();
            if let ElementKind::Column(c2) = &mut e2.kind {
                c2.profile = prof;
            }
            let Some(m) = resize::with(model, std::slice::from_ref(&e2)) else {
                break;
            };
            let k = prof.area() / a0;
            let mut td2 = td.clone();
            let grow = |t: &mut TakeDown| {
                if let Some(r) = t.columns.iter_mut().find(|r| r.id == *id) {
                    r.base.g += r.own * (k - 1.0);
                    r.own *= k;
                    r.area *= k;
                }
            };
            if let Some((_, Some(t))) = &mut td2.accidental {
                grow(t);
            }
            grow(&mut td2);
            let cc2 = check_columns(&m, &td2, tables, s);
            if let Some((_, Ok(c2))) = cc2.columns.iter().find(|x| x.0 == *id) {
                if c2.ok() {
                    p.to = Some(format!("{}, výstuž {}", label(&prof), c2.reinforcement()));
                    p.util = Some(c2.utilisation());
                    p.after = vec![e2];
                    if col.in_wall.is_some() {
                        p.note =
                            "stĺp je v stene – overte, či sa väčší prierez do nej zmestí".into();
                    }
                    break;
                }
            }
        }
        if p.to.is_none() {
            p.note = format!(
                "ani o {:.0} mm väčší prierez nevyhovuje – zmeňte statickú schému (stuženie, výška, zaťaženie) alebo triedu betónu",
                STEP * STEPS as f64 * 1000.0
            );
        }
        out.push(p);
    }
    out
}

/// The worst case of a layout: utilisation, NEd, MEd, MRd, λ, λlim, φef,
/// the frame's model.
type Worst = (f64, f64, [f64; 2], [f64; 2], [f64; 2], f64, f64, String);

/// The design of one column: the least reinforcement that holds.
#[allow(clippy::too_many_arguments)]
fn check_column(
    tables: &[ParamTable],
    s: &Settings,
    cn: &ColNorm,
    col: &FCol,
    l: f64,
    braced: bool,
    in_frame: bool,
    unit: &[[EndForces; 3]],
    sets: &[[f64; 4]],
    qp: [f64; 3],
    wind: &Wind,
) -> Result<ColumnCheck, String> {
    let exposure = if col.in_wall {
        s.concrete_exposure.clone()
    } else {
        s.col_exposure_out.clone()
    };
    let rh = if col.in_wall {
        s.col_rh_in
    } else {
        s.col_rh_out
    };
    let n = Norm::of(tables, &s.concrete, &exposure).map_err(|m| m.join(", "))?;
    let shape = col.shape;
    let ac = shape.area();
    let mut notes = vec![];
    notes.extend(crate::rclintel::exposure_note(
        tables,
        &s.concrete,
        &exposure,
    ));
    // effective length: braced l0 ≤ l (5.15 with any restraint), taken l;
    // a free cantilever by (5.16) with k2 = ∞ at its top and the least
    // k1 = 0,1 at its foot, full fixity being rare (5.8.3.2(3), the note)
    let l0 = if braced {
        l
    } else {
        l * (1.0 + FOOT_K / (1.0 + FOOT_K)) * 2.0
    };
    notes.extend(wind.notes.iter().cloned());
    if braced {
        notes.push(format!(
            "stužený stĺp: l0 = l = {} m (5.8.3.2, obr. 5.7 a; s votknutím koncov by bolo l0 menšie – na strane bezpečnej)",
            f2(l)
        ));
    } else {
        notes.push(format!(
            "nestužený stĺp: l0 = {}·l = {} m (5.16, k1 = {} vo votknutej päte, voľný koniec hore)",
            f2(l0 / l),
            f2(l0),
            f1(FOOT_K)
        ));
        if !s.col_base_fixed {
            notes.push(
                "pozor: voľný stĺp bez opory v stene potrebuje votknutú pätu (nastavenie „Päta stĺpov votknutá“)".into(),
            );
        }
    }
    // imperfection (5.1, 5.2)
    let ah = (cn.ah_coef / l.sqrt()).clamp(cn.ah_min, 1.0);
    let am = (cn.am_coef * (1.0 + 1.0)).sqrt();
    let theta = cn.theta0 * ah * am;
    let ei = theta * l0 / cn.ei_ratio * 1000.0; // mm
                                                // creep (annex B), h0 = 2·Ac/u
    let h0 = 2.0 * ac / shape.perimeter();
    let phi_inf = cn.phi_inf(h0, rh, s.col_t0, &s.col_cement);
    let fck_t0 = cn.fck_at(n.fck, s.col_t0, &s.col_cement);
    if fck_t0.is_none() {
        notes.push(
            "pozor: pre betón zaťažený pred 28. dňom chýba v tabuľke stat_concrete_creep súčiniteľ s cementu (3.1.2(6)) – nelineárne dotvarovanie (3.1.4(4)) je s fck po 28 dňoch".into(),
        );
    }
    let fck_t0 = fck_t0.unwrap_or(n.fck);
    // kσ of the layout tried last
    let mut k_sigma = 0.0f64;
    // the layouts to try, the least steel first
    let phw0 = s.stirrup.max(cn.link_phi_min);
    let gap_need = |phi: f64| (n.gap_k1 * phi).max(s.aggregate + n.gap_k2).max(n.gap_min);
    let mut layouts = vec![];
    for &phi in BARS.iter().filter(|p| **p >= cn.phi_min && **p <= 32.0) {
        match shape {
            Shape::Rect { .. } => {
                for nx in 2..=6usize {
                    for ny in 2..=6usize {
                        layouts.push(Layout {
                            n: 2 * nx + 2 * ny - 4,
                            phi,
                            along: (nx, ny),
                        });
                    }
                }
            }
            Shape::Round { .. } => {
                for k in (cn.round_min as usize)..=16 {
                    layouts.push(Layout {
                        n: k,
                        phi,
                        along: (k, 0),
                    });
                }
            }
        }
    }
    if let Some(own) = col.typed {
        layouts = vec![own];
    }
    layouts.sort_by(|a, b| a.area().total_cmp(&b.area()).then(a.n.cmp(&b.n)));
    let mut best: Option<ColumnCheck> = None;
    let mut last: Option<ColumnCheck> = None;
    for lay in layouts {
        let phi = lay.phi;
        let phw = LINKS
            .iter()
            .copied()
            .find(|p| *p >= phw0.max(cn.link_ratio * phi) - 1e-9)
            .unwrap_or(12.0);
        let c_w = phw.max(n.cmin_dur).max(10.0) + n.dc_dev;
        let a = (c_w + phw).max(phi.max(n.cmin_dur).max(10.0) + n.dc_dev) + phi / 2.0;
        // the bars fit with their clear spacing
        let gap = match shape {
            Shape::Rect { b, h } => {
                let (nx, ny) = lay.along;
                let sx = (b - 2.0 * a) / (nx - 1) as f64 - phi;
                let sy = (h - 2.0 * a) / (ny - 1) as f64 - phi;
                sx.min(sy)
            }
            Shape::Round { d } => std::f64::consts::TAU * (d / 2.0 - a) / lay.n.max(1) as f64 - phi,
        };
        let fits = gap >= gap_need(phi);
        // the bars typed by hand are checked as they are
        if !fits && col.typed.is_none() {
            continue;
        }
        let sec = Section {
            n: &n,
            c: cn,
            shape,
            bars: lay.bars(&shape, a),
            bar_area: std::f64::consts::PI * phi * phi / 4.0,
        };
        let as_ = sec.as_total();
        let omega = as_ * n.fyd / (ac * n.fcd);
        let nrd = ac * n.fcd + as_ * n.fyd; // N (5.39)
        let mut worst: Option<Worst> = None;
        // the least steel (9.5.2) goes with the largest force
        let mut n_max = 0.0f64;
        let mut v_max = [0.0f64; 2];
        // the wind blows in one direction at a time
        let blows: Vec<(&[f64; 4], usize)> = sets
            .iter()
            .flat_map(|x| {
                let dirs = (0..2).filter(move |k| x[3] > 0.0 && wind.m[*k] > 0.0);
                let still = (x[3] <= 0.0).then_some(0);
                still.into_iter().chain(dirs).map(move |k| (x, k))
            })
            .collect();
        k_sigma = 0.0;
        for (mi, u) in unit.iter().enumerate() {
            // the concrete's stress under the quasi-permanent loads, the
            // leaning in one direction at a time
            let nqp = (0..3).map(|j| qp[j] * u[j].n).sum::<f64>().max(0.0) * 1000.0;
            let mqp = |k: usize| {
                let end = |i: usize| (0..3).map(|j| qp[j] * u[j].m[k][i]).sum::<f64>().abs();
                end(0).max(end(1)) * 1e6
            };
            let even = sec.service_stress(0, nqp, 0.0);
            let sigma = (0..2)
                .map(|imp| {
                    let of = |k: usize| {
                        let lean = if k == imp { nqp * ei } else { 0.0 };
                        sec.service_stress(k, nqp, mqp(k) + lean)
                    };
                    of(0) + of(1) - even
                })
                .fold(0.0, f64::max);
            let ks = sigma / fck_t0;
            k_sigma = k_sigma.max(ks);
            let phi_inf = phi_inf * creep_growth(ks);
            for (set, dir) in &blows {
                let ned = (0..3).map(|k| set[k] * u[k].n).sum::<f64>(); // kN
                let nqp = (0..3).map(|k| qp[k] * u[k].n).sum::<f64>();
                if ned <= 0.0 {
                    continue;
                }
                n_max = n_max.max(ned);
                let nn = ned * 1000.0 / (ac * n.fcd);
                let mut lam = [0.0; 2];
                let mut m2 = [0.0; 2];
                let mut m0e = [0.0; 2];
                let mut m02 = [0.0; 2];
                let mut c_curv = [cn.c_sin; 2];
                let mut lim = f64::INFINITY;
                let mut phi_ef = 0.0;
                // the shear, kN: the frame's from the ends' moments, the
                // wind's w·l/2 = 4·Mw/l (w·l = 2·Mw/l of a cantilever)
                let mut v = [0.0; 2];
                for k in 0..2 {
                    let mb = (0..3).map(|j| set[j] * u[j].m[k][0]).sum::<f64>();
                    let mt = (0..3).map(|j| set[j] * u[j].m[k][1]).sum::<f64>();
                    let (big, small) = if mt.abs() >= mb.abs() {
                        (mt, mb)
                    } else {
                        (mb, mt)
                    };
                    let m2a = big.abs();
                    let m1a = if big.abs() > 1e-12 {
                        small * big.signum()
                    } else {
                        0.0
                    };
                    // both ends bent to the same side: nearer a constant
                    // moment, the lower c (5.8.8.2(4))
                    if m1a > 1e-9 {
                        c_curv[k] = cn.c_const;
                    }
                    // the wind's own moment, whichever way it blows: at
                    // the ends as in the middle, on the safe side
                    let mw = if k == *dir { set[3] * wind.m[k] } else { 0.0 };
                    m02[k] = m2a + mw;
                    v[k] = (mt - mb).abs() / l + if braced { 4.0 } else { 2.0 } * mw / l;
                    m0e[k] = (cn.m0e_a * m2a + cn.m0e_b * m1a).max(cn.m0e_b * m2a) + mw;
                    let dd = shape.depth(k);
                    lam[k] = l0 * 1000.0 / shape.radius(k);
                    // φef (5.19): the moments grow with the loads, so
                    // M0Eqp/M0Ed is taken as Nqp/NEd
                    let mut pe = phi_inf * nqp / ned;
                    let m0 = m0e[k] + ned * ei / 1000.0;
                    // nor with little steel, where creep and the second
                    // order would both be left out (5.8.4(4), the note)
                    if omega >= CREEP_OMEGA
                        && phi_inf <= cn.creep_phi_max
                        && lam[k] <= cn.creep_l_max
                        && m0 / ned * 1000.0 >= dd
                    {
                        pe = 0.0;
                    }
                    phi_ef = f64::max(phi_ef, pe);
                    let aa = 1.0 / (1.0 + cn.a_coef * pe);
                    let bb = (1.0 + 2.0 * omega).sqrt();
                    let lim_k =
                        (cn.lim_coef * aa * bb * cn.c_unknown / nn.sqrt()).min(cn.lambda_max);
                    lim = lim.min(lim_k);
                    if lam[k] > lim_k {
                        // nominal curvature (5.8.8)
                        let d = dd / 2.0 + sec.is(k);
                        let r0 = (n.fyd / n.es) / (cn.r0 * d);
                        let nu = 1.0 + omega;
                        let kr = ((nu - nn) / (nu - cn.n_bal)).min(1.0);
                        let beta = cn.bphi_a + n.fck / cn.bphi_fck - lam[k] / cn.bphi_l;
                        let kphi = (1.0 + beta * pe).max(1.0);
                        let e2 = kr * kphi * r0 * (l0 * 1000.0).powi(2) / c_curv[k]; // mm
                        m2[k] = ned * e2 / 1000.0;
                    }
                }
                // the leaning and the second order on top, no less than
                // π·M2/l of a sine's curvature
                for k in 0..2 {
                    v_max[k] = v_max[k].max(v[k] + ned * theta + 4.0 * m2[k] / l);
                }
                // imperfection in one direction at a time (5.8.9(2)),
                // the least eccentricity e0 with it (6.1(4))
                for imp in 0..2 {
                    let mut med = [0.0; 2];
                    for k in 0..2 {
                        let mi_k = if k == imp { ned * ei / 1000.0 } else { 0.0 };
                        let e0 = (shape.depth(k) / cn.e0_ratio).max(cn.e0_min);
                        let mid = if braced {
                            m02[k].max(m0e[k] + mi_k + m2[k])
                        } else {
                            m02[k] + mi_k + m2[k]
                        };
                        med[k] = if k == imp {
                            mid.max(ned * e0 / 1000.0)
                        } else {
                            mid
                        };
                    }
                    let mut mrd = [0.0; 2];
                    let mut over = false;
                    for (k, r) in mrd.iter_mut().enumerate() {
                        match sec.m_rd(k, ned * 1000.0) {
                            Some(m) => *r = m / 1e6,
                            None => over = true,
                        }
                    }
                    let util = if over {
                        f64::INFINITY
                    } else {
                        let ex = match shape {
                            Shape::Round { .. } => 2.0,
                            _ => cn.biax_a(ned * 1000.0 / nrd),
                        };
                        let r = |k: usize| {
                            if med[k] <= 1e-9 {
                                0.0
                            } else if mrd[k] <= 1e-9 {
                                f64::INFINITY
                            } else {
                                (med[k] / mrd[k]).powf(ex)
                            }
                        };
                        let sum = match shape {
                            // a circle: one resistance all round
                            Shape::Round { .. } => {
                                let m = (med[0] * med[0] + med[1] * med[1]).sqrt();
                                if m <= 1e-9 {
                                    0.0
                                } else {
                                    (m / mrd[0]).powf(2.0)
                                }
                            }
                            _ => r(0) + r(1),
                        };
                        sum.powf(1.0 / ex)
                    };
                    let model_name = if unit.len() > 1 {
                        MODELS[mi].to_string()
                    } else {
                        String::new()
                    };
                    if worst.as_ref().is_none_or(|w| util > w.0) {
                        worst = Some((util, ned, med, mrd, lam, lim, phi_ef, model_name));
                    }
                }
            }
        }
        let Some((util, ned, med, mrd, lam, lim, phi_ef, model_name)) = worst else {
            return Err("stĺp nie je tlačený".into());
        };
        // As,min, As,max (9.5.2)
        let as_min = (cn.as_min_n * n_max * 1000.0 / n.fyd).max(cn.as_min_ac * ac);
        let as_max = cn.as_max * ac;
        // links (9.5.3)
        let s_max = (cn.link_s_phi * phi).min(shape.least()).min(cn.link_s_mm);
        let s_mid = (s_max / 25.0).floor() * 25.0;
        let s_end = ((s_max * cn.link_reduce) / 25.0).floor() * 25.0;
        let end_zone = shape.largest() / 1000.0;
        // middle bars further than 150 mm from a held one: ties
        let ties = match shape {
            Shape::Rect { b, h } => {
                let (nx, ny) = lay.along;
                let count = |nb: usize, side: f64| -> usize {
                    if nb <= 2 {
                        return 0;
                    }
                    let step = side / (nb - 1) as f64;
                    let mut held = vec![false; nb];
                    held[0] = true;
                    held[nb - 1] = true;
                    let mut t = 0;
                    for i in 1..nb - 1 {
                        let near = (0..nb)
                            .filter(|j| held[*j])
                            .map(|j| (j as f64 - i as f64).abs() * step)
                            .fold(f64::INFINITY, f64::min);
                        if near > cn.restrained {
                            held[i] = true;
                            t += 1;
                        }
                    }
                    t
                };
                // a tie across holds the two opposite middle bars
                count(nx, b - 2.0 * a) + count(ny, h - 2.0 * a)
            }
            Shape::Round { .. } => 0,
        };
        let mut items = vec![(
            "Únosnosť N–M (6.1, 5.8.9)".to_string(),
            format!(
                "NEd = {} kN; MEd,y = {} / MRd,y = {} kNm, MEd,z = {} / MRd,z = {} kNm{}",
                f1(ned),
                f2(med[0]),
                f2(mrd[0]),
                f2(med[1]),
                f2(mrd[1]),
                if model_name.is_empty() {
                    String::new()
                } else {
                    format!(" (rám: {model_name})")
                }
            ),
            util,
        )];
        items.push((
            "Štíhlosť (5.8.3)".into(),
            format!(
                "λy = {}, λz = {}, λlim = {} (≤ {}); {}",
                f1(lam[0]),
                f1(lam[1]),
                f1(lim),
                f1(cn.lambda_max),
                if lam[0] > lim || lam[1] > lim {
                    "účinky 2. rádu menovitou krivosťou (5.8.8)"
                } else {
                    "účinky 2. rádu sa zanedbávajú"
                }
            ),
            0.0,
        ));
        items.push((
            "Výstuž As,min ≤ As ≤ As,max (9.5.2)".into(),
            format!(
                "As = {} mm², As,min = {} mm², As,max = {} mm²",
                f1(as_),
                f1(as_min),
                f1(as_max)
            ),
            if as_ >= as_min - 1e-6 && as_ <= as_max + 1e-6 {
                as_min / as_
            } else {
                f64::INFINITY
            },
        ));
        items.push((
            "Strmene (9.5.3)".into(),
            format!(
                "Ø{phw:.0} ≥ max({:.0}; φ/4 = {}) mm; scl,tmax = min({:.0}·φ; {:.0}; {:.0}) = {:.0} mm → á {s_mid:.0}, pri koncoch × {} → á {s_end:.0} na {} m{}",
                cn.link_phi_min,
                f1(phi / 4.0),
                cn.link_s_phi,
                shape.least(),
                cn.link_s_mm,
                s_max,
                f2(cn.link_reduce),
                f2(end_zone),
                if phi > cn.lap_phi {
                    format!("; pri presahoch (φ > {:.0} mm) tiež á {s_end:.0}", cn.lap_phi)
                } else {
                    String::new()
                }
            ),
            0.0,
        ));
        items.push(column_shear(&n, &shape, &lay, a, (phw, s_mid), v_max));
        if col.typed.is_some() {
            items.push((
                "Svetlá medzera prútov (8.2(2))".into(),
                format!("{:.0} mm ≥ {:.0} mm", gap.max(0.0), gap_need(phi)),
                if gap > 0.0 {
                    gap_need(phi) / gap
                } else {
                    f64::INFINITY
                },
            ));
        }
        if !wind.text.is_empty() {
            items.push((
                "Vietor (STN EN 1991-1-4)".into(),
                format!(
                    "{}; v kombináciách aj ako hlavné zaťaženie, aj s priaznivým stálym zaťažením",
                    wind.text
                ),
                0.0,
            ));
        }
        let chk = ColumnCheck {
            id: col.id,
            name: col.name.clone(),
            shape,
            l,
            l0,
            braced,
            in_frame,
            exposure: exposure.clone(),
            cnom: c_w,
            ned,
            med,
            lambda: lam,
            lambda_lim: lim,
            phi_inf,
            phi_ef,
            layout: lay,
            as_min,
            as_max,
            links: (phw, s_mid, s_end),
            end_zone,
            ties,
            items,
            notes: notes.clone(),
        };
        let ok = chk.ok();
        last = Some(chk.clone());
        if ok {
            best = Some(chk);
            break;
        }
    }
    let mut c = match (best, last) {
        (Some(b), _) => b,
        (None, Some(l)) => {
            let mut l = l;
            l.notes.push(
                if col.typed.is_some() {
                    "ručne zadaná výstuž nevyhovuje – pridajte prúty alebo sa vráťte k návrhu z posudku"
                } else {
                    "ani najväčšia skúšaná výstuž nevyhovuje – zväčšite prierez"
                }
                .into(),
            );
            l
        }
        (None, None) => return Err("do prierezu sa nevojde žiadna výstuž".into()),
    };
    c.notes.push(format!(
        "imperfekcia ei = θi·l0/2 = {} mm (θi = θ0·αh·αm = {:.5}); φ(∞,t0) = {} (h0 = {:.0} mm, RH {:.0} %, t0 {:.0} dní, cement {}), φef = {}",
        f1(ei),
        theta,
        f2(phi_inf),
        h0,
        rh,
        s.col_t0,
        s.col_cement,
        f2(c.phi_ef)
    ));
    if k_sigma > CREEP_LINEAR {
        c.notes.push(format!(
            "napätie betónu pri kvázistálom zaťažení {} MPa > 0,45·fck(t0) = {} MPa: nelineárne dotvarovanie (3.1.4(4)), φnl = {}",
            f1(k_sigma * fck_t0),
            f1(CREEP_LINEAR * fck_t0),
            f2(phi_inf * creep_growth(k_sigma))
        ));
    }
    // the starter bars in the footing: pressed, so without their bend
    // (8.4.1(3)), their stress by the column's use
    if let Some(low) = col.embed {
        let (phi, phw) = (c.layout.phi, c.links.0);
        let used = c.items.first().map_or(1.0, |i| i.2) + c.ned * 1000.0 / (ac * n.fcd);
        let sigma = n.fyd * used.min(1.0);
        let lb_rqd = phi / 4.0 * sigma / n.bond(phi, n.eta1);
        let lbd = lb_rqd.max(10.0 * phi).max(100.0);
        let room = low - phw;
        c.items.push((
            STARTERS_ITEM.into(),
            format!(
                "σsd = {:.0} MPa, lbd = {:.0} mm ≤ {:.0} mm v základe",
                sigma,
                lbd,
                room.max(0.0)
            ),
            if room > 0.0 {
                lbd / room
            } else {
                f64::INFINITY
            },
        ));
        if lbd > room + 1e-9 {
            c.notes.push(
                "čakačky sa do hĺbky základu nezakotvia – prehĺbte základ alebo zadajte tenšie prúty"
                    .into(),
            );
        }
    }
    if shape.largest() > SLIM_SIDES * shape.least() + 1e-6 {
        c.notes.push(format!(
            "pozor: dlhšia strana je viac ako {SLIM_SIDES:.0}-násobok kratšej, pravidlá pre stĺpy (9.5.1) neplatia – posúďte ho ako stenu (9.6)"
        ));
    }
    c.notes.push(format!(
        "krytie cnom = {:.0} mm ({}, S{})",
        c.cnom, exposure, n.class
    ));
    Ok(c)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tables() -> Vec<ParamTable> {
        let mut t = crate::rclintel::tests::test_tables();
        for x in t.iter_mut() {
            let push = |x: &mut ParamTable, rows: &[(&str, &str)]| {
                for (k, v) in rows {
                    x.rows.push(vec![k.to_string(), v.to_string()]);
                }
            };
            if x.id == statics::T_CONCRETE {
                x.columns = ["key", "fck", "fctm", "fcm", "Ecm"]
                    .map(String::from)
                    .to_vec();
                x.rows = vec![
                    ["C20/25", "20", "2,2", "28", "30"]
                        .map(String::from)
                        .to_vec(),
                    ["C25/30", "25", "2,6", "33", "31"]
                        .map(String::from)
                        .to_vec(),
                ];
            } else if x.id == T_STRAIN {
                x.columns = ["key", "fctk005", "eps_cu3", "eps_c3"]
                    .map(String::from)
                    .to_vec();
                x.rows = vec![
                    ["C20/25", "1,5", "3,5", "1,75"].map(String::from).to_vec(),
                    ["C25/30", "1,8", "3,5", "1,75"].map(String::from).to_vec(),
                ];
            } else if x.id == T_DETAIL {
                push(
                    x,
                    &[
                        ("As_min_col_N", "0,10"),
                        ("As_min_col", "0,002"),
                        ("c_curv_sin", "10"),
                        ("c_curv_const", "8"),
                        ("n_bal", "0,4"),
                    ],
                );
            } else if x.id == T_NDP {
                push(
                    x,
                    &[
                        ("lambda_lim_max", "75"),
                        ("col_phi_min", "10"),
                        ("col_link_s_phi", "15"),
                        ("col_link_s_mm", "300"),
                    ],
                );
            }
        }
        let row = |id: &str, rows: &[(&str, &str)]| ParamTable {
            id: id.into(),
            norm: String::new(),
            edition: String::new(),
            columns: vec!["key".into(), "value".into()],
            rows: rows
                .iter()
                .map(|(k, v)| vec![k.to_string(), v.to_string()])
                .collect(),
            changed: vec![],
        };
        t.push(row(
            T_COLUMN,
            &[
                ("theta0", "0,005"),
                ("alpha_h_coef", "2"),
                ("alpha_h_min", "0,6667"),
                ("alpha_m_coef", "0,5"),
                ("ei_ratio", "2"),
                ("e0_ratio", "30"),
                ("e0_min", "20"),
                ("lambda_lim_coef", "20"),
                ("A_coef", "0,2"),
                ("C_unknown", "0,7"),
                ("m0e_a", "0,6"),
                ("m0e_b", "0,4"),
                ("r0_coef", "0,45"),
                ("beta_phi_a", "0,35"),
                ("beta_phi_fck", "200"),
                ("beta_phi_lambda", "150"),
                ("creep_phi_max", "2"),
                ("creep_lambda_max", "75"),
                ("biax_n_01", "1"),
                ("biax_n_07", "1,5"),
                ("biax_n_10", "2"),
                ("link_phi_min", "6"),
                ("link_phi_ratio", "0,25"),
                ("link_reduce", "0,6"),
                ("lap_phi", "14"),
                ("restrained_max", "150"),
                ("round_bars_min", "4"),
                ("nu", "0,2"),
            ],
        ));
        t.push(row(
            T_CREEP,
            &[
                ("rh_coef", "0,1"),
                ("fcm_limit", "35"),
                ("beta_fcm", "16,8"),
                ("beta_t0_a", "0,1"),
                ("beta_t0_exp", "0,2"),
                ("alpha1_exp", "0,7"),
                ("alpha2_exp", "0,2"),
                ("t0_a", "9"),
                ("t0_b", "2"),
                ("t0_exp", "1,2"),
                ("t0_min", "0,5"),
                ("cement_S", "-1"),
                ("cement_N", "0"),
                ("cement_R", "1"),
            ],
        ));
        t
    }

    fn combination_tables() -> Vec<ParamTable> {
        let mut t = tables();
        let tab = |id: &str, cols: &[&str], rows: &[&[&str]]| ParamTable {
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
        t.retain(|x| x.id != statics::T_COMBINATION && x.id != statics::T_PSI);
        t.push(tab(
            statics::T_COMBINATION,
            &["key", "value"],
            &[
                &["gamma_G_sup", "1,35"],
                &["gamma_Q", "1,5"],
                &["expression", "6.10"],
            ],
        ));
        t.push(tab(
            statics::T_PSI,
            &["key", "psi0", "psi1", "psi2"],
            &[
                &["A", "0,7", "0,5", "0,3"],
                &["snow_up_to_1000", "0,5", "0,2", "0"],
            ],
        ));
        t
    }

    #[test]
    fn a_slender_column_takes_the_second_order_and_more_steel() {
        let t = combination_tables();
        let s = Settings {
            concrete: "C25/30".into(),
            concrete_exposure: "XC1".into(),
            col_exposure_out: "XC1".into(),
            ..Default::default()
        };
        let cn = ColNorm::of(&t, "C25/30").unwrap();
        let (sets, qp) = combos(&t, "A", 300.0).unwrap();
        let sets: Vec<[f64; 4]> = sets.iter().map(|x| [x[0], x[1], x[2], 0.0]).collect();
        let col = |l: f64| FCol {
            id: ElementId::new(),
            name: "Stĺp S1".into(),
            pos: DVec2::ZERO,
            rotation: 0.0,
            shape: Shape::Rect { b: 250.0, h: 250.0 },
            bottom: 0.0,
            top: l,
            in_wall: false,
            own: 0.0,
            typed: None,
            embed: None,
        };
        let unit = [[
            EndForces {
                n: 100.0,
                ..Default::default()
            },
            EndForces {
                n: 30.0,
                ..Default::default()
            },
            EndForces::default(),
        ]];
        let short = check_column(
            &t,
            &s,
            &cn,
            &col(1.5),
            1.5,
            true,
            false,
            &unit,
            &sets,
            qp,
            &Wind::default(),
        )
        .unwrap();
        let tall = check_column(
            &t,
            &s,
            &cn,
            &col(6.0),
            6.0,
            true,
            false,
            &unit,
            &sets,
            qp,
            &Wind::default(),
        )
        .unwrap();
        assert!(short.ok() && tall.ok(), "{short:?} {tall:?}");
        // λ = 6000/72,2 = 83 > λlim (NEd 180 kN: n = 0,17, λlim ≈ 25): the
        // nominal curvature; 1,5 m: λ = 21 under it
        assert!(tall.lambda[0] > tall.lambda_lim);
        assert!(tall.items[1].1.contains("menovitou krivosťou"));
        assert!(short.lambda[0] < short.lambda_lim);
        assert!(tall.layout.area() > short.layout.area() - 1e-9);
        assert!(tall.med[0] > short.med[0]);
        // SK NA: φ ≥ 10 mm, links ≤ 15φ
        assert!(short.layout.phi >= 10.0);
        assert!(short.links.1 <= 15.0 * short.layout.phi + 1e-9);
    }

    /// The wind's moment comes on top, in its own direction; bars typed
    /// by hand are checked as they are.
    #[test]
    fn the_wind_bends_a_column_and_typed_bars_are_checked() {
        let t = combination_tables();
        let s = Settings {
            concrete: "C25/30".into(),
            concrete_exposure: "XC1".into(),
            col_exposure_out: "XC1".into(),
            ..Default::default()
        };
        let cn = ColNorm::of(&t, "C25/30").unwrap();
        let (_, qp) = combos(&t, "A", 300.0).unwrap();
        let mut col = FCol {
            id: ElementId::new(),
            name: "Stĺp S2".into(),
            pos: DVec2::ZERO,
            rotation: 0.0,
            shape: Shape::Rect { b: 250.0, h: 250.0 },
            bottom: 0.0,
            top: 3.0,
            in_wall: true,
            own: 0.0,
            typed: None,
            embed: None,
        };
        let unit = [[
            EndForces {
                n: 5.0,
                ..Default::default()
            },
            EndForces::default(),
            EndForces::default(),
        ]];
        let sets = [[1.35, 0.0, 0.0, 0.0], [1.0, 0.0, 0.0, 1.5]];
        let run = |col: &FCol, m: f64| {
            let wind = Wind {
                m: [m, 0.0],
                text: "vietor".into(),
                notes: vec![],
            };
            check_column(&t, &s, &cn, col, 3.0, true, false, &unit, &sets, qp, &wind).unwrap()
        };
        let calm = run(&col, 0.0);
        let windy = run(&col, 20.0);
        assert!(calm.ok() && windy.ok());
        assert!(windy.med[0] >= 30.0 && windy.med[1] < 1.0, "{windy:?}");
        assert!(windy.layout.area() > calm.layout.area());
        // the designed bars typed by hand give the same; too few fail
        col.typed = Some(windy.layout);
        assert_eq!(run(&col, 20.0).items[0], windy.items[0]);
        // the wind's shear 1,5·4·20/3 = 40 kN and the leaning of 5 kN:
        // more than the concrete's, the links carry it
        let shear = windy
            .items
            .iter()
            .find(|i| i.0.starts_with("Šmyk"))
            .unwrap();
        assert!(shear.1.contains("VEd = 40,0"), "{shear:?}");
        assert!(shear.2 > 0.2 && shear.2 < 1.0, "{shear:?}");
        col.typed = Some(calm.layout);
        assert!(!run(&col, 20.0).ok());
        // more bars than the section holds side by side
        let gap = |c: &ColumnCheck| c.items.iter().find(|i| i.0.contains("8.2(2)")).unwrap().2;
        assert!(gap(&run(&col, 0.0)) < 1.0);
        col.typed = Some(Layout {
            phi: 25.0,
            n: 20,
            along: (6, 6),
        });
        assert!(gap(&run(&col, 0.0)) > 1.0);
        // the starter bars need their anchorage in the footing
        col.typed = None;
        col.embed = Some(660.0);
        let deep = run(&col, 20.0);
        assert!(deep.ok(), "{deep:?}");
        assert_eq!(deep.layout, windy.layout);
        col.embed = Some(90.0);
        let thin = run(&col, 20.0);
        let item = thin.items.last().unwrap();
        assert!(item.0 == STARTERS_ITEM && item.2 > 1.0, "{item:?}");
    }

    /// A free top: l0 = 2·(1 + 0,1/1,1)·l = 2,18·l; a wall-like section is
    /// told of.
    #[test]
    fn a_free_columns_length_counts_a_foot_not_quite_fixed() {
        let t = combination_tables();
        let s = Settings {
            concrete: "C25/30".into(),
            concrete_exposure: "XC1".into(),
            col_exposure_out: "XC1".into(),
            ..Default::default()
        };
        let cn = ColNorm::of(&t, "C25/30").unwrap();
        let (_, qp) = combos(&t, "A", 300.0).unwrap();
        let col = FCol {
            id: ElementId::new(),
            name: "Stĺp S3".into(),
            pos: DVec2::ZERO,
            rotation: 0.0,
            shape: Shape::Rect {
                b: 200.0,
                h: 1000.0,
            },
            bottom: 0.0,
            top: 3.0,
            in_wall: false,
            own: 0.0,
            typed: None,
            embed: None,
        };
        let push = EndForces {
            n: 20.0,
            ..Default::default()
        };
        let unit = [[push, EndForces::default(), EndForces::default()]];
        let c = check_column(
            &t,
            &s,
            &cn,
            &col,
            3.0,
            false,
            false,
            &unit,
            &[[1.35, 0.0, 0.0, 0.0]],
            qp,
            &Wind::default(),
        )
        .unwrap();
        // λ = 3000·2,1818/(1000/√12)
        assert!((c.lambda[0].min(c.lambda[1]) - 22.67).abs() < 0.05, "{c:?}");
        assert!(c.notes.iter().any(|n| n.contains("9.5.1")));
    }

    /// A frame beam's spans and free ends, and its deflection and cracks.
    #[test]
    fn a_frame_beam_is_checked_for_deflection_and_cracks() {
        let col = |x: f64| FCol {
            id: ElementId::new(),
            name: "S".into(),
            pos: DVec2::new(x, 0.0),
            rotation: 0.0,
            shape: Shape::Rect { b: 250.0, h: 250.0 },
            bottom: 0.0,
            top: 2.75,
            in_wall: false,
            own: 0.0,
            typed: None,
            embed: None,
        };
        let beam = FBeam {
            id: ElementId::new(),
            name: "P".into(),
            a: DVec2::ZERO,
            b: DVec2::new(6.0, 0.0),
            z: 2.875,
            top: 3.0,
            base: 2.75,
            width: 0.25,
            depth: 0.25,
            load: Default::default(),
        };
        let ends = ["veniec".to_string(), String::new()];
        let (span, free) = spans(&beam, &ends, &[col(4.5)]);
        assert!((span - 4.5).abs() < 1e-9 && (free - 1.5).abs() < 1e-9);
        let n = Norm::of(&combination_tables(), "C25/30", "XC1").unwrap();
        let run = |span: f64, free: f64| {
            let serv = Service {
                m_pos: 10.0,
                m_neg: -6.0,
                span,
                free,
            };
            check_beam(
                &n,
                &Settings::default(),
                0.25,
                0.25,
                20.0,
                -12.0,
                20.0,
                &serv,
            )
        };
        let of = |c: &BeamCheck, what: &str| {
            c.items
                .iter()
                .find(|i| i.0.starts_with(what))
                .map(|i| i.2)
                .unwrap()
        };
        let ok = run(3.0, 0.5);
        assert!(ok.ok(), "{ok:?}");
        assert!(of(&ok, "Trhliny bez výpočtu nad podporou") > 0.0);
        // three times the span, and 7/leff over 7 m
        let long = run(9.0, 0.5);
        let k = of(&long, "Ohybová štíhlosť v poli") / of(&ok, "Ohybová štíhlosť v poli");
        assert!((k - 3.0 * 9.0 / 7.0).abs() < 1e-6 && !long.ok());
        let arm = run(3.0, 5.0);
        assert!(of(&arm, "Ohybová štíhlosť konzoly") > 1.0, "{arm:?}");
    }

    /// The compressed zone of a circle narrows to its edge: 0,9·η·fcd.
    #[test]
    fn a_round_columns_concrete_is_taken_down_by_a_tenth() {
        let t = combination_tables();
        let cn = ColNorm::of(&t, "C25/30").unwrap();
        let n = Norm::of(&t, "C25/30", "XC1").unwrap();
        let force = |shape: Shape, area: f64| {
            let s = Section {
                n: &n,
                c: &cn,
                shape,
                bars: vec![],
                bar_area: 113.0,
            };
            s.forces(0, 1e6).0 / (area * n.fcd)
        };
        let round = force(
            Shape::Round { d: 300.0 },
            std::f64::consts::PI * 150.0 * 150.0,
        );
        let rect = force(Shape::Rect { b: 300.0, h: 300.0 }, 9e4);
        assert!((round / rect - 0.9).abs() < 2e-3, "{round} {rect}");
    }

    #[test]
    fn typed_bars_stand_in_the_corners_first() {
        use creabim_core::rebar::{Bar, Role, Shape as Bent};
        let bar = |phi: f64, count: usize| Bar {
            role: Role::Vertical,
            phi,
            shape: Bent::Straight { length: 3000.0 },
            count,
            spacing: None,
            zones: vec![],
            at: None,
        };
        let sq = Shape::Rect { b: 250.0, h: 300.0 };
        let l = typed_layout(&[bar(18.0, 6)], &sq).unwrap();
        assert_eq!((l.n, l.phi, l.along), (6, 18.0, (2, 3)));
        let l = typed_layout(&[bar(18.0, 4), bar(12.0, 4)], &sq).unwrap();
        assert_eq!((l.n, l.phi, l.along), (8, 12.0, (3, 3)));
        assert!(typed_layout(&[], &sq).is_none());
    }

    /// A column no reinforcement makes hold gets the least section by
    /// 50 mm that does; 50 mm less each way does not.
    #[test]
    fn a_column_too_small_gets_the_least_section_by_50_mm() {
        use creabim_core::{Column, Element, Level, Material, Transaction};
        let t = combination_tables();
        let s = Settings {
            concrete: "C25/30".into(),
            concrete_exposure: "XC1".into(),
            col_exposure_out: "XC1".into(),
            ..Default::default()
        };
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
                width: 0.2,
                depth: 0.2,
            },
        );
        c.height = Some(3.0);
        c.material = Some(mat_id);
        let c = Element::new("Stĺp", ElementKind::Column(c));
        let id = c.id;
        Transaction::new("t")
            .insert(lv)
            .insert(mat)
            .insert(c)
            .apply(&mut m)
            .unwrap();
        assert!(is_rc(&m, Some(mat_id)), "the material must read as RC");
        let mut td = statics::take_down(&m, &s, &t);
        let r = td.columns.iter_mut().find(|r| r.id == id).expect("its row");
        r.base.g += 1500.0;
        let cc = check_columns(&m, &td, &t, &s);
        let c0 = cc.columns.iter().find(|x| x.0 == id).unwrap();
        assert!(matches!(&c0.1, Ok(c) if !c.ok()), "{c0:?} {:?}", cc.missing);
        let ps = proposals(&m, &td, &t, &s, &cc);
        let p = ps.iter().find(|p| p.ids == vec![id]).expect("a proposal");
        assert!(p.to.is_some(), "{p:?}");
        let ElementKind::Column(c2) = &p.after[0].kind else {
            unreachable!()
        };
        let Profile::Rectangle { width, depth } = c2.profile else {
            unreachable!()
        };
        let on50 = |v: f64| ((v * 20.0).round() - v * 20.0).abs() < 1e-9;
        assert!(on50(width) && on50(depth), "{width} {depth}");
        // one step smaller each way fails
        let passes = |w: f64, d: f64| {
            let mut e = m.get(id).unwrap().clone();
            if let ElementKind::Column(c) = &mut e.kind {
                c.profile = Profile::Rectangle { width: w, depth: d };
            }
            let m3 = crate::resize::with(&m, &[e]).unwrap();
            let mut td3 = td.clone();
            let k = w * d / 0.04;
            let r = td3.columns.iter_mut().find(|r| r.id == id).unwrap();
            r.base.g += r.own * (k - 1.0);
            r.own *= k;
            matches!(check_columns(&m3, &td3, &t, &s).columns.iter().find(|x| x.0 == id), Some((_, Ok(c))) if c.ok())
        };
        assert!(passes(width, depth));
        if width > 0.2 + 1e-9 && depth > 0.2 + 1e-9 {
            assert!(!passes(width - 0.05, depth - 0.05));
        }
    }

    #[test]
    fn creep_by_annex_b() {
        let c = ColNorm::of(&tables(), "C25/30").unwrap();
        // C25/30 (fcm 33), h0 = 100 mm, RH 50 %, t0 28, N:
        // φRH = 1 + 0,5/(0,1·4,642) = 2,077; β(fcm) = 16,8/√33 = 2,924;
        // β(28) = 1/(0,1 + 28^0,2) = 0,488 → 2,966
        let p = c.phi_inf(100.0, 50.0, 28.0, "N");
        assert!((p - 2.966).abs() < 0.01, "{p}");
    }

    #[test]
    fn creep_grows_over_the_linear_stress() {
        assert_eq!(creep_growth(0.45), 1.0);
        // exp(1,5·0,15) = 1,252
        assert!((creep_growth(0.6) - 1.2523).abs() < 1e-3);
        let mut c = ColNorm::of(&tables(), "C25/30").unwrap();
        assert_eq!(c.fck_at(25.0, 28.0, "N"), Some(25.0));
        assert_eq!(c.fck_at(25.0, 7.0, "N"), None);
        c.cement_s = [Some(0.38), Some(0.25), Some(0.2)];
        // βcc(7) = exp(0,25·(1 − 2)) = 0,7788 → 0,7788·33 − 8 = 17,70
        assert!((c.fck_at(25.0, 7.0, "N").unwrap() - 17.70).abs() < 0.01);
    }

    #[test]
    fn the_service_stress_is_elastic() {
        let t = tables();
        let n = Norm::of(&t, "C25/30", "XC1").unwrap();
        let c = ColNorm::of(&t, "C25/30").unwrap();
        let shape = Shape::Rect { b: 300.0, h: 300.0 };
        let sec = |bar_area: f64| Section {
            n: &n,
            c: &c,
            shape,
            bars: Layout {
                n: 4,
                phi: 16.0,
                along: (2, 2),
            }
            .bars(&shape, 41.0),
            bar_area,
        };
        let plain = sec(0.0);
        // centric: N/A = 900 000/90 000 = 10
        let s = plain.service_stress(0, 9e5, 0.0);
        assert!((s - 10.0).abs() < 0.02, "{s}");
        // in the kern, e = 25: 10·(1 + 6·25/300) = 15
        let s = plain.service_stress(1, 9e5, 9e5 * 25.0);
        assert!((s - 15.0).abs() < 0.02, "{s}");
        // cracked, e = 100: 2·N/(3·b·(h/2 − e)) = 40
        let s = plain.service_stress(0, 9e5, 9e5 * 100.0);
        assert!((s - 40.0).abs() < 0.1, "{s}");
        // steel takes its share: N/(Ac + (αe − 1)·As)
        let ae = n.es / c.ecm;
        let s = sec(201.06).service_stress(0, 9e5, 0.0);
        let hand = 9e5 / (9e4 + (ae - 1.0) * 804.24);
        assert!((s - hand).abs() < 0.02, "{s} {hand}");
    }

    #[test]
    fn a_centric_section_carries_ac_fcd_plus_as_sigma() {
        let t = tables();
        let n = Norm::of(&t, "C25/30", "XC1").unwrap();
        let c = ColNorm::of(&t, "C25/30").unwrap();
        let shape = Shape::Rect { b: 300.0, h: 300.0 };
        let lay = Layout {
            n: 4,
            phi: 16.0,
            along: (2, 2),
        };
        let sec = Section {
            n: &n,
            c: &c,
            shape,
            bars: lay.bars(&shape, 50.0),
            bar_area: std::f64::consts::PI * 64.0,
        };
        // pure bending: about As·fyd·z of the tension bars, z ≈ d − a
        // little (d = 250 mm, the block a few mm deep)
        let m = sec.m_rd(0, 0.0).unwrap() / 1e6;
        let as2 = 2.0 * std::f64::consts::PI * 64.0;
        let approx = as2 * n.fyd * 235.0 / 1e6;
        assert!(m > 0.9 * approx && m < 1.1 * approx, "{m} vs {approx}");
        // above the squash load: none
        assert!(sec.m_rd(0, 3.0e6).is_none());
    }
}
