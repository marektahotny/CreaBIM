//! Posúdenie dreveného trámového stropu (George 2026-12-20, "a tento
//! prvok drevený na ten rozpon vyhovel na priehyb?"): each floor joist
//! and each beam of a timber floor (framing role Joist, "Stropný trám")
//! checked by STN EN 1995-1-1 + NA as a simply supported beam.
//!
//! The loads are the load take-down's ([`crate::statics`]): what the
//! slab spreads on the member plus its own weight, kN/m, and the
//! reactions of the joists resting on it, at their places. The span runs
//! between its supports: a wall's or column's middle under its end, the
//! end itself where it hangs in a hanger on another member.
//!
//! - bending σm,d ≤ kh·fm,d (6.11); the compressed top edge is held by the
//!   floor laid on it, so no lateral torsional buckling (kcrit = 1, 6.3.3);
//! - shear τd = 1,5·Vd / (kcr·b·h) ≤ fv,d (6.13, 6.1.7(2));
//! - compression square to the grain at each bearing on a wall or column,
//!   σc,90,d = Fd / (b·ℓef) ≤ kc,90·fc,90,d (6.3), ℓef the bearing's
//!   length plus up to 30 mm on each side (6.1.5(1)), kc,90 by 6.1.5(4);
//! - deflections (7.2, 2.2.3): w_inst for the characteristic combination,
//!   w_fin = w_inst,G·(1 + kdef) + w_inst,Q1·(1 + ψ2,1·kdef) +
//!   Σ w_inst,Qi·(ψ0,i + ψ2,i·kdef), w_net,fin = w_fin (no camber),
//!   against SK NA tab. 7.2 "nosníky stropov" with or without plaster.
//!
//! Each design value of a combination of STN EN 1990 (6.10, or 6.10a/b)
//! with the kmod of its shortest load (3.1.3(2)), the permanent load
//! alone with its own. Every value of a norm comes from the project's
//! tables; an empty one leaves its check out and says so.

#![allow(clippy::needless_range_loop)] // the two ends by index

use crate::resize::{self, Proposal};
use crate::roofcheck::T_TIMBER_COEF;
use crate::statics::{self, value, LineRow, Load, TakeDown};
use crate::statics::{T_COMBINATION, T_PSI, T_TIMBER, T_TIMBER_DEFLECTION, T_TIMBER_DURATION};
use crate::statics::{T_TIMBER_GAMMA, T_TIMBER_KDEF, T_TIMBER_KMOD};
use creabim_core::fireparams::ParamTable;
use creabim_core::framing::{self, SectionData};
use creabim_core::results::{CalcValue as V, ResultSet, Unit};
use creabim_core::{ElementId, ElementKind, Model};
use glam::DVec2;

/// The calculation's key among the written results.
pub const CALC: &str = "floorcheck";

/// One criterion: its label, its ratio (none: not computed), the
/// norm's article, a note.
pub type Line = (String, Option<f64>, String, String);

/// One member's check.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Row {
    pub id: ElementId,
    /// "Stropný trám D-02", "Prievlak D-01".
    pub name: String,
    pub storey: String,
    /// "160/240 C24".
    pub sect: String,
    /// The span between its supports, m.
    pub span: f64,
    /// What each end rests on.
    pub ends: [String; 2],
    /// The characteristic loads: spread (kN/m) and points.
    pub spread: Load,
    pub points: Vec<(f64, Load)>,
    /// The governing design values: M kNm, V kN, the combination.
    pub md: f64,
    pub vd: f64,
    pub combo: String,
    pub lines: Vec<Line>,
    pub util: Option<f64>,
    /// How it was computed.
    pub notes: Vec<String>,
    pub waits: Vec<String>,
    /// Along the span, for the diagrams and the deformed shape (George
    /// 2026-12-20): none until the check is computed.
    pub curves: Option<Curves>,
}

/// The beam's design moment and shear (governing combination) and its
/// deflections (characteristic combination, instantaneous and final)
/// at points along the span from its first support.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Curves {
    /// m from the first support, rising, 0 … span.
    pub x: Vec<f64>,
    /// Md kNm (sagging +).
    pub m: Vec<f64>,
    /// Vd kN.
    pub v: Vec<f64>,
    /// w_inst and w_fin, m, down +; empty when not computed.
    pub w_inst: Vec<f64>,
    pub w_fin: Vec<f64>,
    /// The limits l/… of w_inst and w_fin, m.
    pub lim_inst: Option<f64>,
    pub lim_fin: Option<f64>,
    /// Where the joists' points act, m from the first support.
    pub points: Vec<f64>,
}

impl Row {
    pub fn ok(&self) -> Option<bool> {
        self.util.map(|u| u <= 1.0 + 1e-9)
    }

    /// The criterion with the largest ratio.
    pub fn governs(&self) -> Option<&Line> {
        self.lines
            .iter()
            .filter(|l| l.1.is_some())
            .max_by(|a, b| a.1.unwrap().total_cmp(&b.1.unwrap()))
    }
}

fn f2(v: f64) -> String {
    format!("{v:.2}").replace('.', ",")
}

fn f1(v: f64) -> String {
    format!("{v:.1}").replace('.', ",")
}

/// The governing combination so far: its worst ratio, criteria, name,
/// Md, Vd and factors on G, Q, S.
type Best = (f64, Vec<Line>, String, f64, f64, [f64; 3]);

/// The accidental combination's name.
const ACCIDENTAL: &str = "mimoriadna so snehom (6.11)";

/// The durations from the shortest.
const ORDER: [&str; 5] = ["instantaneous", "short", "medium", "long", "permanent"];

fn class_of(tables: &[ParamTable], load: &str) -> Option<String> {
    let c = tables
        .iter()
        .find(|t| t.id == T_TIMBER_DURATION)?
        .cell(load, "class")
        .trim()
        .to_string();
    (!c.is_empty()).then_some(c)
}

/// Where along the beam's axis (m from `a`, direction `d`) it lies inside
/// the convex outline `poly`: none when it misses.
fn inside(a: DVec2, d: DVec2, poly: &[DVec2]) -> Option<(f64, f64)> {
    if poly.len() < 3 {
        return None;
    }
    // Cyrus–Beck over the polygon's edges, either winding
    let area: f64 = (0..poly.len())
        .map(|i| poly[i].perp_dot(poly[(i + 1) % poly.len()]))
        .sum();
    let (mut t0, mut t1) = (f64::NEG_INFINITY, f64::INFINITY);
    for i in 0..poly.len() {
        let p = poly[i];
        let q = poly[(i + 1) % poly.len()];
        let e = q - p;
        // the inward normal
        let n = if area > 0.0 { e.perp() } else { -e.perp() };
        let num = (a - p).dot(n);
        let den = d.dot(n);
        if den.abs() < 1e-12 {
            if num < 0.0 {
                return None;
            }
            continue;
        }
        let t = -num / den;
        if den > 0.0 {
            t0 = t0.max(t);
        } else {
            t1 = t1.min(t);
        }
    }
    (t1 > t0 + 1e-6).then_some((t0, t1))
}

/// A support under one end: where its middle is along the beam (m from
/// the start), the bearing's stretch along it (on a wall or column), its
/// name.
struct Rest {
    at: f64,
    bearing: Option<(f64, f64)>,
    what: String,
    hung: bool,
}

fn rest_of(
    model: &Model,
    a: DVec2,
    d: DVec2,
    len: f64,
    end: usize,
    onto: Option<ElementId>,
    names: &std::collections::HashMap<ElementId, String>,
) -> Option<Rest> {
    let id = onto?;
    let e = model.get(id)?;
    let tip = if end == 0 { 0.0 } else { len };
    let poly = match &e.kind {
        ElementKind::Wall(w) => {
            let n = (w.end - w.start).normalize_or_zero().perp() * (w.thickness / 2.0);
            Some((
                vec![w.start - n, w.end - n, w.end + n, w.start + n],
                "stena".to_string(),
            ))
        }
        ElementKind::Column(c) => Some((
            c.profile.outline(c.position, c.rotation),
            "stĺp".to_string(),
        )),
        _ => None,
    };
    match poly {
        Some((poly, what)) => {
            // the stretch of it under this end
            let (t0, t1) = inside(a, d, &poly)?;
            let (t0, t1) = (t0.max(0.0), t1.min(len));
            if t1 <= t0 {
                return None;
            }
            Some(Rest {
                at: (t0 + t1) / 2.0,
                bearing: Some((t0, t1)),
                what,
                hung: false,
            })
        }
        None => Some(Rest {
            at: tip,
            bearing: None,
            what: format!(
                "visí na {}",
                names.get(&id).cloned().unwrap_or_else(|| "prvku".into())
            ),
            hung: true,
        }),
    }
}

/// A simply supported beam x0…x1 of the span L: its moment and
/// deflection·EI at x from a load spread evenly over the span (w) and
/// points (m from x0, P).
struct Beam {
    l: f64,
}

impl Beam {
    fn reactions(&self, w: f64, pts: &[(f64, f64)]) -> (f64, f64) {
        let mut ra = w * self.l / 2.0;
        let mut rb = ra;
        for &(a, p) in pts {
            ra += p * (self.l - a) / self.l;
            rb += p * a / self.l;
        }
        (ra, rb)
    }
    fn moment(&self, x: f64, w: f64, pts: &[(f64, f64)]) -> f64 {
        let l = self.l;
        let mut m = w * x * (l - x) / 2.0;
        for &(a, p) in pts {
            m += if x <= a {
                p * (l - a) / l * x
            } else {
                p * a / l * (l - x)
            };
        }
        m
    }
    fn shear(&self, x: f64, w: f64, pts: &[(f64, f64)]) -> f64 {
        let (ra, _) = self.reactions(w, pts);
        let mut v = ra - w * x;
        for &(a, p) in pts {
            if a < x {
                v -= p;
            }
        }
        v
    }
    /// The deflection times EI (kN·m³).
    fn deflection_ei(&self, x: f64, w: f64, pts: &[(f64, f64)]) -> f64 {
        let l = self.l;
        let mut v = w * x * (l.powi(3) - 2.0 * l * x * x + x.powi(3)) / 24.0;
        for &(a, p) in pts {
            let b = l - a;
            v += if x <= a {
                p * b * x * (l * l - b * b - x * x) / (6.0 * l)
            } else {
                let y = l - x;
                p * a * y * (l * l - a * a - y * y) / (6.0 * l)
            };
        }
        v
    }
}

/// Every timber floor member of the take-down checked.
pub fn check(
    model: &Model,
    ss: &statics::Settings,
    tables: &[ParamTable],
    take: &TakeDown,
) -> Vec<Row> {
    let by = statics::Assessment::new(model, tables, ss);
    let names: std::collections::HashMap<ElementId, String> =
        take.beams.iter().map(|b| (b.id, b.name.clone())).collect();
    let mut rows: Vec<Row> = take
        .beams
        .iter()
        .filter(|b| {
            model
                .get(b.id)
                .and_then(framing::of)
                .is_some_and(|f| f.role == framing::Role::Joist)
        })
        .map(|b| {
            let mut row = one(
                model,
                ss,
                by.tables(b.id),
                take,
                b,
                &names,
                floor_width(model, take, b),
                None,
            );
            row.notes.extend(by.note(by.existing(b.id)));
            row
        })
        .collect();
    // the worst first: those waiting, then by utilisation (stable: the
    // take-down's order among equals)
    let key = |r: &Row| match (r.waits.is_empty(), r.util) {
        (true, Some(u)) => u,
        _ => f64::INFINITY,
    };
    rows.sort_by(|a, b| key(b).total_cmp(&key(a)));
    rows
}

#[allow(clippy::too_many_arguments)]
fn one(
    model: &Model,
    ss: &statics::Settings,
    tables: &[ParamTable],
    take: &TakeDown,
    b: &LineRow,
    names: &std::collections::HashMap<ElementId, String>,
    width: Option<f64>,
    over: Option<(f64, f64)>,
) -> Row {
    let mut row = Row {
        id: b.id,
        name: b.name.clone(),
        storey: b.storey.clone(),
        spread: b.spread,
        points: b.points.clone(),
        ..Default::default()
    };
    let Some(e) = model.get(b.id) else {
        return row;
    };
    let (ElementKind::Beam(bm), Some(fr)) = (&e.kind, framing::of(e)) else {
        return row;
    };
    let (bw, h) = over.unwrap_or((bm.width, bm.depth));
    let grade = fr.grade.trim().to_string();
    row.sect = format!("{:.0}/{:.0} {}", bw * 1000.0, h * 1000.0, grade);
    let len = bm.start.distance(bm.end);
    let d = (bm.end - bm.start) / len.max(1e-9);
    // its supports
    let rests: [Option<Rest>; 2] =
        [0, 1].map(|k| rest_of(model, bm.start, d, len, k, b.ends_onto[k], names));
    for k in 0..2 {
        row.ends[k] = match &rests[k] {
            Some(r) => r.what.clone(),
            None => "bez podpory".into(),
        };
    }
    let (Some(ra), Some(rb)) = (&rests[0], &rests[1]) else {
        row.waits
            .push("koniec bez podpory – nosník nie je podopretý na oboch koncoch".into());
        return row;
    };
    let (x0, x1) = (ra.at.min(rb.at), ra.at.max(rb.at));
    let l = x1 - x0;
    row.span = l;
    if l < 0.1 {
        row.waits.push("rozpätie medzi podporami je nulové".into());
        return row;
    }
    row.notes.push(format!(
        "rozpätie medzi stredmi podpôr L = {} m (prvok {} m); prostý nosník",
        f2(l),
        f2(len)
    ));
    // the norm's values
    let mat = if grade.to_uppercase().starts_with("GL") {
        "glulam"
    } else {
        "solid"
    };
    let sc = ss.service_class.clamp(1, 3);
    let v = |c: &str| value(tables, T_TIMBER, &grade, c);
    let mut need = |x: Option<f64>, what: String| {
        if x.is_none() {
            row.waits.push(what);
        }
        x
    };
    let fm = need(v("fm_k"), format!("fm,k triedy {grade} (stat_timber)"));
    let fv = need(v("fv_k"), format!("fv,k triedy {grade} (stat_timber)"));
    let fc90 = need(v("fc90_k"), format!("fc,90,k triedy {grade} (stat_timber)"));
    let e0 = need(
        v("E0_mean"),
        format!("E0,mean triedy {grade} (stat_timber)"),
    );
    let gm = need(
        value(tables, T_TIMBER_GAMMA, mat, "value"),
        format!("γM {mat} (stat_timber_gamma)"),
    );
    let kdef = need(
        value(tables, T_TIMBER_KDEF, &format!("{mat}_{sc}"), "value"),
        format!("kdef {mat}_{sc} (stat_timber_kdef)"),
    );
    let gg = need(
        value(tables, T_COMBINATION, "gamma_G_sup", "value"),
        "γG (stat_combination)".into(),
    );
    let gq = need(
        value(tables, T_COMBINATION, "gamma_Q", "value"),
        "γQ (stat_combination)".into(),
    );
    let cat = ss.default_use.split('_').next().unwrap_or("A").to_string();
    let snow_key = statics::snow_psi_key(take.altitude);
    let psi = |k: &str, c: &str| value(tables, T_PSI, k, c);
    let (p0q, p2q) = (psi(&cat, "psi0"), psi(&cat, "psi2"));
    let p0s = psi(snow_key, "psi0");
    let p2s = statics::snow_psi(tables, take.altitude, "psi2");
    let p0q = need(p0q, format!("ψ0 kategórie {cat} (stat_psi)"));
    let p2q = need(p2q, format!("ψ2 kategórie {cat} (stat_psi)"));
    let p0s = need(p0s, format!("ψ0 snehu (stat_psi, {snow_key})"));
    let p2s = need(p2s, format!("ψ2 snehu (stat_psi, {snow_key})"));
    let plaster = if ss.floor_plaster {
        "floor_plaster"
    } else {
        "floor_no_plaster"
    };
    let lim = |c: &str| value(tables, T_TIMBER_DEFLECTION, plaster, c);
    let (li, ln, lf) = (
        need(
            lim("w_inst"),
            format!("medzný priehyb w_inst ({plaster}, stat_timber_deflection)"),
        ),
        need(
            lim("w_net_fin"),
            format!("medzný priehyb w_net,fin ({plaster}, stat_timber_deflection)"),
        ),
        need(
            lim("w_fin"),
            format!("medzný priehyb w_fin ({plaster}, stat_timber_deflection)"),
        ),
    );
    let coef = |k: &str| value(tables, T_TIMBER_COEF, k, "value");
    let kcr = coef("kcr");
    let expr = tables
        .iter()
        .find(|t| t.id == T_COMBINATION)
        .map(|t| t.cell("expression", "value").trim().to_string())
        .unwrap_or_default();
    let (q_ok, s_ok) = (b.spread.q.is_some(), b.spread.s.is_some());
    if !q_ok || b.points.iter().any(|p| p.1.q.is_none()) {
        row.waits
            .push("úžitkové zaťaženie stropu (stat_imposed)".into());
    }
    if !s_ok || b.points.iter().any(|p| p.1.s.is_none()) {
        row.waits
            .push("zaťaženie snehom (sneh na streche nad stropom)".into());
    }
    let (Some(fm), Some(fv), Some(gm), Some(gg), Some(gq), Some(p0q), Some(p0s)) =
        (fm, fv, gm, gg, gq, p0q, p0s)
    else {
        return row;
    };
    if !q_ok || !s_ok {
        return row;
    }
    // the loads within the span: (w, points) of each case
    let cases_of = |b: &LineRow| -> [(f64, Vec<(f64, f64)>); 3] {
        let pts = |f: &dyn Fn(&Load) -> f64| -> Vec<(f64, f64)> {
            b.points
                .iter()
                .map(|(t, ld)| ((t.clamp(x0, x1) - x0), f(ld)))
                .collect()
        };
        [
            (b.spread.g, pts(&|x: &Load| x.g)),
            (
                b.spread.q.unwrap_or(0.0),
                pts(&|x: &Load| x.q.unwrap_or(0.0)),
            ),
            (
                b.spread.s.unwrap_or(0.0),
                pts(&|x: &Load| x.s.unwrap_or(0.0)),
            ),
        ]
    };
    let cases = cases_of(b);
    // exceptional snow: its factors and the loads it is taken with (the
    // joist's own weight as in `b`, a tried section's with it)
    let gm_acc = value(tables, T_TIMBER_GAMMA, "accidental", "value");
    let acc = take.accidental().and_then(|(a, t)| {
        let row = t.beams.iter().find(|r| r.id == b.id)?;
        let mut c = cases_of(row);
        c[0].0 = b.spread.g;
        (c[2].0 > 1e-9 || c[2].1.iter().any(|p| p.1 > 1e-9)).then_some((a, c))
    });
    let present = [
        true,
        cases[1].0 > 1e-9 || cases[1].1.iter().any(|p| p.1 > 1e-9),
        cases[2].0 > 1e-9 || cases[2].1.iter().any(|p| p.1 > 1e-9),
    ];
    row.notes.push(format!(
        "zaťaženie (char.): rovnomerné g = {} kN/m (s vlastnou tiažou {} kN/m), q = {} kN/m, s = {} kN/m",
        f2(b.spread.g),
        f2(b.own),
        f2(b.spread.q.unwrap_or(0.0)),
        f2(b.spread.s.unwrap_or(0.0))
    ));
    // the joists' points, those at one place (from either side) summed
    let mut at: Vec<(f64, Load, usize)> = vec![];
    for (t, ld) in &b.points {
        match at.iter_mut().find(|p| (p.0 - t).abs() < 0.005) {
            Some(p) => {
                p.1 = p.1.plus(*ld);
                p.2 += 1;
            }
            None => at.push((*t, *ld, 1)),
        }
    }
    at.sort_by(|a, b| a.0.total_cmp(&b.0));
    if !at.is_empty() {
        row.notes.push(format!(
            "bremená od trámov (m od podpory: Gk / Qk kN): {}",
            at.iter()
                .map(|(t, ld, n)| format!(
                    "{}{}: {} / {}",
                    f2(t - x0),
                    if *n > 1 {
                        format!(" ({n}×)")
                    } else {
                        String::new()
                    },
                    f2(ld.g),
                    f2(ld.q.unwrap_or(0.0))
                ))
                .collect::<Vec<_>>()
                .join("; ")
        ));
        let s_sum: f64 = at.iter().map(|p| p.1.s.unwrap_or(0.0)).sum();
        if s_sum > 1e-9 {
            row.notes
                .push(format!("z toho sneh spolu Sk = {} kN", f2(s_sum)));
        }
    }
    // the ULS combinations: (factors on G, Q, S, name)
    let mut combos: Vec<([f64; 3], String)> = vec![([gg, 0.0, 0.0], "γG·Gk".into())];
    let lead = |q_lead: bool| -> [f64; 3] {
        if q_lead {
            [gg, gq, gq * p0s]
        } else {
            [gg, gq * p0q, gq]
        }
    };
    match expr.as_str() {
        "6.10ab" => {
            let xi = value(tables, T_COMBINATION, "xi", "value");
            match xi {
                Some(xi) => {
                    combos.push(([gg, gq * p0q, gq * p0s], "6.10a".into()));
                    if present[1] {
                        combos.push(([xi * gg, gq, gq * p0s], "6.10b, Q hlavné".into()));
                    }
                    if present[2] {
                        combos.push(([xi * gg, gq * p0q, gq], "6.10b, S hlavné".into()));
                    }
                }
                None => row.waits.push("ξ (stat_combination)".into()),
            }
        }
        "6.10" => {
            if present[1] {
                combos.push((lead(true), "6.10, Q hlavné".into()));
            }
            if present[2] {
                combos.push((lead(false), "6.10, S hlavné".into()));
            }
        }
        _ => row
            .waits
            .push("výraz kombinácie 6.10 / 6.10ab (stat_combination)".into()),
    }
    let beam = Beam { l };
    let stations: Vec<f64> = {
        let mut x: Vec<f64> = (0..=200).map(|i| l * i as f64 / 200.0).collect();
        x.extend(cases[0].1.iter().map(|p| p.0));
        x
    };
    // the accidental combination, (6.11) of STN EN 1990
    let is_acc = |name: &str| name == ACCIDENTAL;
    if let Some((a, _)) = &acc {
        if gm_acc.is_some() {
            combos.push(([a.gamma_g, a.q[0], a.cesl], ACCIDENTAL.into()));
            row.notes.push(format!(
                "mimoriadna situácia so snehom (STN EN 1991-1-3, 4.3 + NA1): región {}, Cesl = {}; γM = {}, trieda trvania mimoriadna",
                a.region,
                f2(a.cesl),
                f2(gm_acc.unwrap_or(1.0))
            ));
        } else {
            row.waits
                .push("γM mimoriadnej kombinácie (stat_timber_gamma, accidental)".into());
        }
    }
    let combined = |f: [f64; 3], name: &str| -> (f64, Vec<(f64, f64)>) {
        let cases = match &acc {
            Some((_, c)) if is_acc(name) => c,
            _ => &cases,
        };
        let w = (0..3).map(|i| f[i] * cases[i].0).sum();
        let mut p = vec![];
        for i in 0..3 {
            for (a, v) in &cases[i].1 {
                p.push((*a, f[i] * v));
            }
        }
        (w, p)
    };
    let area = bw * h;
    let wy = bw * h * h / 6.0;
    let kh = kh(tables, mat, h);
    // compression square to the grain at each bearing on a wall/column
    let bearing = |k: usize| -> Option<(f64, f64, f64, String)> {
        let r = rests[k].as_ref()?;
        let (t0, t1) = r.bearing?;
        let lb = t1 - t0;
        // the clear distance to the other bearing
        let other = rests[1 - k].as_ref()?;
        let l1 = match other.bearing {
            Some((o0, o1)) => (o0 - t1).max(t0 - o1).max(0.0),
            None => (other.at - r.at).abs() - lb / 2.0,
        };
        let spread = coef("kc90_spread").map(|x| x / 1000.0);
        // the timber beyond the bearing on either side: towards the
        // beam's end (a) and into the span (l1/2)
        let (a_out, a_in) = if r.at < other.at {
            (t0, l1 / 2.0)
        } else {
            (len - t1, l1 / 2.0)
        };
        let ext = |a: f64| spread.map_or(0.0, |s| s.min(a).min(lb).max(0.0));
        let lef = lb + ext(a_out) + ext(a_in);
        let disc = if mat == "glulam" {
            if lb <= 0.4 + 1e-9 {
                coef("kc90_disc_glulam")
            } else {
                None
            }
        } else {
            coef("kc90_disc_solid")
        };
        let (kc90, why) = match (l1 >= 2.0 * h, disc) {
            (true, Some(k)) => (k, "bodové podopretie, ℓ1 ≥ 2h (6.1.5(4))"),
            _ => (coef("kc90")?, "základná hodnota (6.1.5(2))"),
        };
        Some((
            lef,
            kc90,
            lb,
            format!(
                "ℓ = {} mm, ℓef = {} mm, kc,90 = {} – {why}",
                f1(lb * 1000.0),
                f1(lef * 1000.0),
                f2(kc90)
            ),
        ))
    };
    let mut best: Option<Best> = None;
    for (f, name) in &combos {
        // the shortest duration among the loads in it
        let mut classes: Vec<String> = vec![];
        let (keys, gm): (&[&str], f64) = if is_acc(name) {
            (&["accidental"], gm_acc.unwrap_or(gm))
        } else {
            (&["G", "Q", "S"], gm)
        };
        for (i, key) in keys.iter().enumerate() {
            if f[i] > 0.0 && (present[i] || is_acc(name)) {
                match class_of(tables, key) {
                    Some(c) => classes.push(c),
                    None => {
                        let w = format!("trieda trvania zaťaženia {key} (stat_timber_duration)");
                        if !row.waits.contains(&w) {
                            row.waits.push(w);
                        }
                    }
                }
            }
        }
        let Some(class) = ORDER
            .iter()
            .find(|o| classes.iter().any(|c| c == *o))
            .map(|s| s.to_string())
        else {
            continue;
        };
        let Some(kmod) = value(tables, T_TIMBER_KMOD, &format!("{mat}_{sc}"), &class) else {
            let w = format!("kmod {mat}_{sc} {class} (stat_timber_kmod)");
            if !row.waits.contains(&w) {
                row.waits.push(w);
            }
            continue;
        };
        let (w, p) = combined(*f, name);
        let md = stations
            .iter()
            .map(|x| beam.moment(*x, w, &p))
            .fold(0.0, f64::max);
        let (r0, r1) = beam.reactions(w, &p);
        let vd = r0.max(r1);
        let fmd = kmod * kh * fm / gm;
        let fvd = kmod * fv / gm;
        let sig_m = md / wy / 1000.0;
        let tau = 1.5 * vd / (kcr.unwrap_or(1.0) * area) / 1000.0;
        let mut lines: Vec<Line> = vec![
            (
                format!("Ohyb σm,d = {} MPa ≤ fm,d = {} MPa", f2(sig_m), f2(fmd)),
                Some(sig_m / fmd),
                "6.1.6".into(),
                format!(
                    "Md = {} kNm, kmod = {} ({class}), kcrit = 1 – tlačený okraj drží podlaha",
                    f2(md),
                    f2(kmod)
                ),
            ),
            (
                format!("Šmyk τd = {} MPa ≤ fv,d = {} MPa", f2(tau), f2(fvd)),
                Some(tau / fvd),
                "6.1.7".into(),
                match kcr {
                    Some(k) => format!("Vd = {} kN, kcr = {}", f2(vd), f2(k)),
                    None => format!("Vd = {} kN, bez kcr (stat_timber_coef chýba)", f2(vd)),
                },
            ),
        ];
        // the reactions at the start's and end's support
        let at_start = rests[0].as_ref().map(|r| r.at) == Some(x0);
        let r_of = |k: usize| if (k == 0) == at_start { r0 } else { r1 };
        for k in 0..2 {
            let Some(r) = rests[k].as_ref() else { continue };
            if r.hung {
                continue;
            }
            match (bearing(k), fc90) {
                (Some((lef, kc90, _, how)), Some(fc90)) => {
                    let fd = r_of(k);
                    let s90 = fd / (bw * lef) / 1000.0;
                    let f90 = kmod * fc90 / gm;
                    lines.push((
                        format!(
                            "Tlak kolmo na vlákna, koniec {} ({}): σc,90,d = {} MPa ≤ kc,90·fc,90,d = {} MPa",
                            k + 1,
                            r.what,
                            f2(s90),
                            f2(kc90 * f90)
                        ),
                        Some(s90 / (kc90 * f90)),
                        "6.1.5".into(),
                        format!("Fd = {} kN, {how}", f2(fd)),
                    ));
                }
                _ => {
                    let w =
                        "tlak kolmo na vlákna: kc,90 (stat_timber_coef) alebo fc,90,k".to_string();
                    if !row.waits.contains(&w) {
                        row.waits.push(w);
                    }
                }
            }
        }
        let worst = lines.iter().filter_map(|x| x.1).fold(0.0, f64::max);
        if best.as_ref().is_none_or(|b| worst > b.0) {
            best = Some((worst, lines, name.clone(), md, vd, *f));
        }
    }
    for k in 0..2 {
        if rests[k].as_ref().is_some_and(|r| r.hung) {
            row.notes.push(format!(
                "koniec {}: {} v papuči – posúdenie papuče na strane Trámové papuče",
                k + 1,
                row.ends[k]
            ));
        }
    }
    // the points along the span the diagrams are drawn by: a shear's
    // jump at a joist on either side of it
    let xs: Vec<f64> = {
        let mut x: Vec<f64> = (0..=100).map(|i| l * i as f64 / 100.0).collect();
        for p in &cases[0].1 {
            x.push((p.0 - 1e-6).max(0.0));
            x.push((p.0 + 1e-6).min(l));
        }
        x.sort_by(|a, b| a.total_cmp(b));
        x.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
        x
    };
    if let Some((_, lines, name, md, vd, f)) = best {
        row.lines = lines;
        let (w, p) = combined(f, &name);
        row.combo = name;
        row.md = md;
        row.vd = vd;
        row.curves = Some(Curves {
            m: xs.iter().map(|x| beam.moment(*x, w, &p)).collect(),
            v: xs.iter().map(|x| beam.shear(*x, w, &p)).collect(),
            x: xs.clone(),
            points: cases[0].1.iter().map(|p| p.0).collect(),
            ..Default::default()
        });
    }
    // deflections
    if let (Some(e0), Some(kdef), Some(p2q), Some(p2s), Some(li), Some(ln), Some(lf)) =
        (e0, kdef, p2q, p2s, li, ln, lf)
    {
        let ei = e0 * 1000.0 * bw * h.powi(3) / 12.0; // kN·m²
        let wx = |i: usize, x: f64| beam.deflection_ei(x, cases[i].0, &cases[i].1) / ei;
        let mut wi = 0.0f64;
        let mut wf = 0.0f64;
        let mut parts = (0.0, 0.0, 0.0);
        for &x in &stations {
            let (g, q, s) = (wx(0, x), wx(1, x), wx(2, x));
            // the characteristic combination, each variable leading
            let inst = g + (q + p0s * s).max(s + p0q * q);
            let fin = g * (1.0 + kdef)
                + (q * (1.0 + p2q * kdef) + s * (p0s + p2s * kdef))
                    .max(s * (1.0 + p2s * kdef) + q * (p0q + p2q * kdef));
            if inst > wi {
                wi = inst;
                parts = (g, q, s);
            }
            wf = wf.max(fin);
        }
        if let Some(c) = row.curves.as_mut() {
            for &x in &xs {
                let (g, q, s) = (wx(0, x), wx(1, x), wx(2, x));
                c.w_inst.push(g + (q + p0s * s).max(s + p0q * q));
                c.w_fin.push(
                    g * (1.0 + kdef)
                        + (q * (1.0 + p2q * kdef) + s * (p0s + p2s * kdef))
                            .max(s * (1.0 + p2s * kdef) + q * (p0q + p2q * kdef)),
                );
            }
            c.lim_inst = Some(l / li);
            c.lim_fin = Some(l / lf);
        }
        row.notes.push(format!(
                "priehyby okamžité: od G {} mm, od Q {} mm, od S {} mm; E0,mean = {} MPa, kdef = {}, ψ2 = {}",
                f1(parts.0 * 1000.0),
                f1(parts.1 * 1000.0),
                f1(parts.2 * 1000.0),
                f1(e0),
                f2(kdef),
                f2(p2q)
            ));
        let lab = if ss.floor_plaster {
            "strop s omietkou"
        } else {
            "strop bez omietky"
        };
        row.lines.push((
            format!("Priehyb w_inst = {} mm", f1(wi * 1000.0)),
            Some(wi / (l / li)),
            "7.2, SK NA tab. 7.2".into(),
            format!("l / {} = {} mm ({lab})", li, f1(l / li * 1000.0)),
        ));
        row.lines.push((
            format!("Priehyb w_net,fin = {} mm", f1(wf * 1000.0)),
            Some(wf / (l / ln)),
            "7.2, SK NA tab. 7.2".into(),
            format!("l / {} = {} mm, bez nadvýšenia", ln, f1(l / ln * 1000.0)),
        ));
        row.lines.push((
            format!("Priehyb w_fin = {} mm", f1(wf * 1000.0)),
            Some(wf / (l / lf)),
            "2.2.3, SK NA tab. 7.2".into(),
            format!("l / {} = {} mm", lf, f1(l / lf * 1000.0)),
        ));
    }
    // the vibration of the floor (7.3.3), on its joists: those carrying
    // the floor alone (no joists resting on them)
    if b.points.is_empty() {
        let lines = vibration(ss, tables, b, bw, h, l, e0, width);
        row.lines.extend(lines);
    }
    if kh > 1.0 {
        row.notes.push(format!("kh = {} (3.2(3))", f2(kh)));
    }
    let any = row
        .lines
        .iter()
        .filter_map(|x| x.1)
        .fold(None, |a: Option<f64>, x| Some(a.map_or(x, |a| a.max(x))));
    row.util = any;
    row
}

/// The floor's width across a joist: the joists of its storey lying
/// alongside it (parallel, overlapping along it, carrying no joists),
/// from the outermost to the outermost plus one spacing.
/// The smallest timber size of the catalogue ([`framing::timber_sizes`])
/// for each joist or beam that does not pass: each size checked the same
/// way, its own weight in the load by its section (George 2026-12-20).
/// Only offered, the model is not changed; after it is taken the beams
/// under the joists are checked again with their new reactions.
pub fn proposals(
    model: &Model,
    ss: &statics::Settings,
    tables: &[ParamTable],
    take: &TakeDown,
    rows: &[Row],
) -> Vec<Proposal> {
    // a member put in place of one that fails is a new one
    let ss = &ss.for_new();
    let names: std::collections::HashMap<ElementId, String> =
        take.beams.iter().map(|b| (b.id, b.name.clone())).collect();
    let mut out = vec![];
    for row in rows.iter().filter(|r| r.ok() == Some(false)) {
        let Some(b) = take.beams.iter().find(|b| b.id == row.id) else {
            continue;
        };
        let Some(ElementKind::Beam(bm)) = model.get(row.id).map(|e| &e.kind) else {
            continue;
        };
        let a0 = (bm.width * bm.depth).max(1e-9);
        let width = floor_width(model, take, b);
        let mut p = Proposal {
            name: row.name.clone(),
            ids: vec![row.id],
            from: row.sect.clone(),
            to: None,
            util: None,
            note: String::new(),
            after: vec![],
        };
        let grade = model
            .get(row.id)
            .and_then(framing::of)
            .map(|f| f.grade.clone())
            .unwrap_or_default();
        let sizes = framing::timber_sizes_for(&grade);
        // a quick estimate finds the size (the loads as now, its own
        // weight by its section) ...
        let quick = resize::smallest(&sizes, |i| {
            let sec = &sizes[i];
            let mut b2 = b.clone();
            b2.spread.g += b.own * (sec.area / a0 - 1.0);
            let r = one(
                model,
                ss,
                tables,
                take,
                &b2,
                &names,
                width,
                Some((sec.b, sec.h)),
            );
            (r.ok() == Some(true)).then(|| (r.util.unwrap_or(0.0), ()))
        });
        // ... the whole take-down with it decides (the joists resting on it
        // may sit otherwise): from there the smallest that passes
        let full = |i: usize| -> Option<(f64, Vec<creabim_core::Element>)> {
            let after = resize::timber_as(model, &[row.id], &sizes[i]);
            let m = resize::with(model, &after)?;
            let td = statics::take_down(&m, ss, tables);
            let r = check(&m, ss, tables, &td)
                .into_iter()
                .find(|r| r.id == row.id)?;
            (r.ok() == Some(true)).then(|| (r.util.unwrap_or(0.0), after))
        };
        if let Some((q, _, _)) = quick {
            // the sizes about it: those up to a fifth larger or smaller
            let near: Vec<usize> = (0..sizes.len())
                .filter(|&i| {
                    sizes[i].area >= sizes[q].area * 0.8 && sizes[i].area <= sizes[q].area * 1.25
                })
                .collect();
            let sub: Vec<SectionData> = near.iter().map(|&i| sizes[i].clone()).collect();
            let mut got =
                resize::smallest(&sub, |k| full(near[k])).map(|(k, u, a)| (near[k], u, a));
            if got.is_none() {
                got = resize::smallest(&sizes, full);
            }
            if let Some((i, u, after)) = got {
                p.to = Some(sizes[i].name.clone());
                p.util = Some(u);
                p.after = after;
            }
        }
        if p.to.is_none() {
            p.note = "žiadny rozmer z katalógu reziva nevyhovuje – skráťte rozpätie (ďalšia podpora), zhustite trámy alebo zvoľte lepené drevo (trieda GL, BSH na mieru)".into();
        }
        out.push(p);
    }
    // the same members (one mark, one size) take one size, the largest
    // any of them needs: one button for all
    let mut grouped: Vec<Proposal> = vec![];
    for p in out {
        match grouped
            .iter_mut()
            .find(|g| g.name == p.name && g.from == p.from)
        {
            None => grouped.push(p),
            Some(g) => {
                g.ids.extend(p.ids.iter().copied());
                let area =
                    |q: &Proposal| q.to.as_deref().and_then(framing::section).map(|s| s.area);
                match (area(g), area(&p)) {
                    (Some(a), Some(b)) => {
                        if b > a + 1e-12 {
                            g.to = p.to.clone();
                        }
                        g.util = match (g.util, p.util) {
                            (Some(x), Some(y)) => Some(x.max(y)),
                            (x, y) => x.or(y),
                        };
                    }
                    _ => {
                        g.to = None;
                        g.util = None;
                        if g.note.is_empty() {
                            g.note = p.note.clone();
                        }
                    }
                }
            }
        }
    }
    for g in grouped.iter_mut() {
        g.after = match g.to.as_deref().and_then(framing::section) {
            Some(sec) => {
                let grade = model
                    .get(g.ids[0])
                    .and_then(framing::of)
                    .map(|f| f.grade.clone())
                    .unwrap_or_default();
                g.note = resize::glulam_note(&grade, &sec);
                resize::timber_as(model, &g.ids, &sec)
            }
            None => vec![],
        };
        if g.ids.len() > 1 {
            g.name = format!("{} ({} ks)", g.name, g.ids.len());
        }
    }
    grouped
}

fn floor_width(model: &Model, take: &TakeDown, b: &LineRow) -> Option<f64> {
    let axis = |id: ElementId| match model.get(id).map(|e| &e.kind) {
        Some(ElementKind::Beam(bm)) => Some((bm.start, bm.end)),
        _ => None,
    };
    let (a0, a1) = axis(b.id)?;
    let d = (a1 - a0).normalize_or_zero();
    let n = d.perp();
    let len = a0.distance(a1);
    let mut across: Vec<f64> = vec![];
    for o in take
        .beams
        .iter()
        .filter(|o| o.points.is_empty() && o.storey == b.storey)
    {
        let Some((p, q)) = axis(o.id) else { continue };
        if !model
            .get(o.id)
            .and_then(framing::of)
            .is_some_and(|f| f.role == framing::Role::Joist)
        {
            continue;
        }
        let od = (q - p).normalize_or_zero();
        if od.perp_dot(d).abs() > 0.05 {
            continue;
        }
        let (t0, t1) = ((p - a0).dot(d), (q - a0).dot(d));
        if t0.max(t1) < 0.0 || t0.min(t1) > len {
            continue;
        }
        across.push((p - a0).dot(n));
    }
    across.sort_by(f64::total_cmp);
    across.dedup_by(|x, y| (*x - *y).abs() < 0.01);
    if across.len() < 2 {
        return None;
    }
    let span = across[across.len() - 1] - across[0];
    Some(span + span / (across.len() - 1) as f64)
}

/// b of fig. 7.2 for a, along its broken line (the table's points).
fn vib_b(tables: &[ParamTable], a: f64) -> Option<f64> {
    // a project keeping an older copy of the table without the figure's
    // rows takes them from the application's tables
    let c = |k: &str| {
        value(tables, T_TIMBER_COEF, k, "value").or_else(|| {
            value(
                creabim_core::fireparams::app_tables(),
                T_TIMBER_COEF,
                k,
                "value",
            )
        })
    };
    let mut pts = vec![];
    for i in 1..=8 {
        match (c(&format!("vib_a_{i}")), c(&format!("vib_b_{i}"))) {
            (Some(x), Some(y)) => pts.push((x, y)),
            _ => break,
        }
    }
    if pts.len() < 2 || a < pts[0].0 - 1e-9 || a > pts[pts.len() - 1].0 + 1e-9 {
        return None;
    }
    for w in pts.windows(2) {
        let ((x0, y0), (x1, y1)) = (w[0], w[1]);
        if a <= x1 + 1e-9 {
            return Some(y0 + (y1 - y0) * (a - x0) / (x1 - x0));
        }
    }
    None
}

/// The checks of 7.3.3 for a joist of b × h on the span l: its spacing
/// from the imposed load it carries, the floor's mass from its permanent
/// load only (7.3.3(3)).
#[allow(clippy::too_many_arguments)]
fn vibration(
    ss: &statics::Settings,
    tables: &[ParamTable],
    row: &LineRow,
    bw: f64,
    h: f64,
    l: f64,
    e0: Option<f64>,
    width: Option<f64>,
) -> Vec<Line> {
    let c = |k: &str| value(tables, T_TIMBER_COEF, k, "value");
    let label = "Kmitanie stropu".to_string();
    let art = "7.3.3".to_string();
    let waits = |what: String| vec![(label.clone(), None, art.clone(), format!("čaká: {what}"))];
    let (Some(e0), Some(zeta), Some(f_min)) = (e0, c("vib_damping"), c("vib_f1_min")) else {
        return waits("E0,mean, ζ (vib_damping) alebo vib_f1_min (stat_timber_coef)".into());
    };
    let qk = value(tables, statics::T_IMPOSED, &ss.default_use, "qk");
    let q = row.spread.q.unwrap_or(0.0);
    let Some(qk) = qk.filter(|x| *x > 0.0) else {
        return waits(format!("qk {} (stat_imposed)", ss.default_use));
    };
    if q <= 1e-9 {
        return waits("trám nenesie strop (nulové úžitkové zaťaženie)".into());
    }
    // the joists' spacing: the width of floor each carries
    let s = q / qk;
    let ei = e0 * 1e6 * bw * h.powi(3) / 12.0; // N·m²
    let ei_l = ei / s; // N·m²/m
    let m = row.spread.g * 1000.0 / 9.81 / s; // kg/m²
    let f1 = std::f64::consts::PI / (2.0 * l * l) * (ei_l / m).sqrt();
    let mut out: Vec<Line> = vec![(
        format!("Kmitanie: f1 = {} Hz > {} Hz", f1x(f1), f1x(f_min)),
        Some(f_min / f1),
        "7.3.3(1), (7.5)".into(),
        format!(
            "rozostup trámov {} m, m = {} kg/m² (len stále zaťaženie), (EI)ℓ = {} kNm²/m{}",
            f2(s),
            f1x(m),
            f1x(ei_l / 1000.0),
            if f1 <= f_min {
                " – pri f1 ≤ 8 Hz treba osobitné posúdenie"
            } else {
                ""
            }
        ),
    )];
    if f1 <= f_min {
        return out;
    }
    // w/F: 1 kN on the one joist, as a simple beam (on the safe side:
    // no spreading to its neighbours)
    let a = ss.vib_a;
    let w_f = 1000.0 * l.powi(3) / (48.0 * ei) * 1000.0; // mm/kN
    out.push((
        format!("Kmitanie: w/F = {} mm/kN ≤ a = {} mm/kN", f2(w_f), f2(a)),
        Some(w_f / a),
        "(7.3)".into(),
        "F = 1 kN v strede jedného trámu, bez roznesenia na susedné (na strane bezpečnosti)".into(),
    ));
    let Some(b_lim) = vib_b(tables, a) else {
        out.push((
            "Kmitanie: v".into(),
            None,
            "(7.4)".into(),
            format!(
                "čaká: b pre a = {} z obr. 7.2 (vib_a_i, vib_b_i v stat_timber_coef)",
                f2(a)
            ),
        ));
        return out;
    };
    let (ei_b, deck) = deck_stiffness(ss, tables);
    let (Some(width), Some(ei_b)) = (width, ei_b) else {
        out.push((
            "Kmitanie: v".into(),
            None,
            "(7.4), (7.6)".into(),
            match width {
                None => "čaká: šírka stropu b (aspoň dva rovnobežné trámy)".into(),
                Some(_) => format!("čaká: tuhosť záklopu kolmo na trámy (EI)b – {deck}"),
            },
        ));
        return out;
    };
    let ei_b = ei_b * 1000.0;
    let n40 = (((40.0 / f1).powi(2) - 1.0) * (width / l).powi(4) * ei_l / ei_b)
        .max(0.0)
        .powf(0.25)
        // f1 over 40 Hz leaves no mode under it by (7.7); the first
        // mode is still counted (on the safe side)
        .max(1.0);
    let v = 4.0 * (0.4 + 0.6 * n40) / (m * width * l + 200.0);
    let v_lim = b_lim.powf(f1 * zeta - 1.0);
    out.push((
        format!(
            "Kmitanie: v = {} ≤ b^(f1·ζ−1) = {} m/(Ns²)",
            format!("{v:.4}").replace('.', ","),
            format!("{v_lim:.4}").replace('.', ",")
        ),
        Some(v / v_lim),
        "(7.4), (7.6), (7.7)".into(),
        format!(
            "b = {} (obr. 7.2 pre a = {}), ζ = {}, šírka stropu {} m, n40 = {}, (EI)b = {} kNm²/m ({deck})",
            f1x(b_lim),
            f2(a),
            f2(zeta),
            f2(width),
            f2(n40),
            f2(ei_b / 1000.0)
        ),
    ));
    out
}

fn f1x(v: f64) -> String {
    f1(v)
}

/// The deck's plate stiffness across the joists, kNm²/m, and how it was
/// got (or what it waits for): E·t³/12 of a m of boards or panels laid
/// across the joists, or the value typed. The floor's screed or boards
/// over it are left out (on the safe side).
pub fn deck_stiffness(ss: &statics::Settings, tables: &[ParamTable]) -> (Option<f64>, String) {
    let t = ss.deck_t / 1000.0;
    let ei = |e: f64| e * 1000.0 * t.powi(3) / 12.0; // MPa → kN/m², per m
    match ss.deck_kind.as_str() {
        "" => match ss.floor_ei_b.filter(|x| *x > 0.0) {
            Some(v) => (Some(v), "zadaná".into()),
            None => (None, "zvoľte záklop alebo zadajte (EI)b".into()),
        },
        "boards" => {
            let g = ss.deck_grade.trim();
            match value(tables, T_TIMBER, g, "E0_mean") {
                Some(e) if t > 0.0 => (
                    Some(ei(e)),
                    format!(
                        "dosky {g} {:.0} mm, vlákna kolmo na trámy, E0,mean = {:.0} MPa (STN EN 338)",
                        ss.deck_t, e
                    ),
                ),
                _ => (None, format!("E0,mean triedy {g} (stat_timber) a hrúbka dosiek")),
            }
        }
        kind => {
            // the panel's rows: "osb3", or by thickness bands "p4_1",
            // "p4_2"… each over t_min up to t_max; plywood by the
            // stiffness class of its grain across the joists, "ply_e40"
            let ply = kind == "ply";
            let grade = ss.deck_grade.trim().to_lowercase();
            if ply && !grade.starts_with('e') {
                return (
                    None,
                    "zvoľte triedu tuhosti preglejky E (EN 636) v smere kolmo na trámy".into(),
                );
            }
            let key = if ply {
                format!("ply_{grade}")
            } else {
                kind.to_string()
            };
            let k = key.as_str();
            let norm = if ply {
                "STN EN 12369-2"
            } else {
                "STN EN 12369-1"
            };
            let name = if ply {
                format!("preglejka {}", ss.deck_grade.trim())
            } else {
                panel_name(k)
            };
            let tt = format!("{:.1}", ss.deck_t).replace('.', ",");
            let tt = tt.trim_end_matches(",0");
            let Some(tab) = tables.iter().find(|x| x.id == statics::T_WOOD_PANELS) else {
                return (
                    None,
                    format!("tabuľka stat_wood_panels ({norm}) pre {name}"),
                );
            };
            let num = |r: &Vec<String>, c: &str| {
                tab.column(c)
                    .and_then(|i| r.get(i))
                    .and_then(|v| creabim_core::fireparams::number(v))
            };
            let rows: Vec<&Vec<String>> = tab
                .rows
                .iter()
                .filter(|r| {
                    r.first()
                        .is_some_and(|key| key == k || key.starts_with(&format!("{k}_")))
                })
                .collect();
            let fits = rows.iter().find(|r| {
                num(r, "t_min").is_none_or(|x| ss.deck_t > x)
                    && num(r, "t_max").is_none_or(|x| ss.deck_t <= x)
            });
            match fits.map(|r| num(r, "Em_0")) {
                Some(Some(e)) if t > 0.0 => (
                    Some(ei(e)),
                    format!(
                        "{name} {tt} mm, hlavná os kolmo na trámy, Em = {:.0} MPa ({norm})",
                        e
                    ),
                ),
                Some(_) => (
                    None,
                    format!("Em dosky {name} – doplní sa z {norm} (stat_wood_panels)"),
                ),
                None if rows.is_empty() => (
                    None,
                    format!("Em dosky {name} – doplní sa z {norm} (stat_wood_panels)"),
                ),
                None => {
                    let lo = rows
                        .iter()
                        .filter_map(|r| num(r, "t_min"))
                        .fold(f64::INFINITY, f64::min);
                    let hi = rows
                        .iter()
                        .filter_map(|r| num(r, "t_max"))
                        .fold(0.0, f64::max);
                    (
                        None,
                        format!(
                            "hrúbka {tt} mm je mimo rozsahu tabuľky {norm} pre {name} (> {} až {} mm)",
                            lo, hi
                        ),
                    )
                }
            }
        }
    }
}

/// A deck panel's name by its key.
fn panel_name(k: &str) -> String {
    match k {
        "p4" => "trieska P4".into(),
        "p5" => "trieska P5".into(),
        "p6" => "trieska P6".into(),
        "p7" => "trieska P7".into(),
        "hb_hla2" => "HB.HLA2".into(),
        "mbh_la2" => "MBH.LA2".into(),
        "mdf_la" => "MDF.LA".into(),
        "mdf_hls" => "MDF.HLS".into(),
        _ => k.to_uppercase().replace("OSB", "OSB/"),
    }
}

/// kh of a section's height h (m) by the table's coefficients (3.2(3),
/// 3.3(3)); 1 without them.
fn kh(tables: &[ParamTable], mat: &str, h: f64) -> f64 {
    let c = |k: &str| value(tables, T_TIMBER_COEF, k, "value");
    let (r, e, mx) = if mat == "glulam" {
        (c("kh_glulam_ref"), c("kh_glulam_exp"), c("kh_glulam_max"))
    } else {
        (c("kh_ref"), c("kh_exp"), c("kh_max"))
    };
    match (r, e, mx) {
        (Some(r), Some(e), Some(mx)) if h * 1000.0 < r => {
            (r / (h * 1000.0)).powf(e).min(mx).max(1.0)
        }
        _ => 1.0,
    }
}

/// The results to write on the members: the utilisation (read by the
/// timber list), the verdict, what governs.
pub fn results(rows: &[Row], s: &statics::Settings) -> ResultSet {
    let mut set = ResultSet::new(
        CALC,
        "Posúdenie dreveného trámového stropu",
        "STN EN 1995-1-1",
    );
    for r in rows {
        let mut v = vec![V::text("member", "Prvok", format!("{} {}", r.name, r.sect))];
        match r.util {
            Some(u) if r.waits.is_empty() => {
                v.push(V::num(
                    "utilisation",
                    "Využitie (max. jednotkový posudok)",
                    u,
                    Unit::Ratio,
                ));
                v.push(V::text(
                    "verdict",
                    "Posúdenie",
                    if u <= 1.0 + 1e-9 {
                        "vyhovuje"
                    } else {
                        "NEVYHOVUJE"
                    },
                ));
                if let Some(l) = r.governs() {
                    v.push(V::text(
                        "governs",
                        "Rozhoduje",
                        format!("{} ({})", l.0, l.2),
                    ));
                }
                v.push(V::text("combo", "Kombinácia", r.combo.clone()));
            }
            _ => v.push(V::text("verdict", "Posúdenie", "čaká na hodnoty z noriem")),
        }
        set.put(r.id, v);
    }
    set.with_settings(s)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_simple_beam_by_the_textbook() {
        let b = Beam { l: 4.0 };
        // w = 1: M = wL²/8 = 2, δ·EI = 5wL⁴/384
        assert!((b.moment(2.0, 1.0, &[]) - 2.0).abs() < 1e-12);
        assert!((b.deflection_ei(2.0, 1.0, &[]) - 5.0 * 256.0 / 384.0).abs() < 1e-9);
        // P = 1 mid-span: M = PL/4, δ·EI = PL³/48
        let p = [(2.0, 1.0)];
        assert!((b.moment(2.0, 0.0, &p) - 1.0).abs() < 1e-12);
        assert!((b.deflection_ei(2.0, 0.0, &p) - 64.0 / 48.0).abs() < 1e-9);
        // P off the middle: the reactions by lever, the deflection
        // continuous through the load
        let p = [(1.0, 3.0)];
        let (ra, rb) = b.reactions(0.0, &p);
        assert!((ra - 2.25).abs() < 1e-12 && (rb - 0.75).abs() < 1e-12);
        let l = b.deflection_ei(1.0 - 1e-9, 0.0, &p);
        let r = b.deflection_ei(1.0 + 1e-9, 0.0, &p);
        assert!((l - r).abs() < 1e-6, "{l} {r}");
    }

    #[test]
    fn the_axis_crosses_a_wall_between_its_faces() {
        let poly = [
            DVec2::new(-0.15, -1.0),
            DVec2::new(0.15, -1.0),
            DVec2::new(0.15, 1.0),
            DVec2::new(-0.15, 1.0),
        ];
        let (t0, t1) = inside(DVec2::new(-1.0, 0.0), DVec2::X, &poly).unwrap();
        assert!((t0 - 0.85).abs() < 1e-9 && (t1 - 1.15).abs() < 1e-9);
        let mut rev = poly;
        rev.reverse();
        let (u0, u1) = inside(DVec2::new(-1.0, 0.0), DVec2::X, &rev).unwrap();
        assert!((u0 - t0).abs() < 1e-9 && (u1 - t1).abs() < 1e-9);
        assert!(inside(DVec2::new(-1.0, 2.0), DVec2::X, &poly).is_none());
    }

    /// The diagrams along the span agree with the check's own values:
    /// the largest Md and Vd, w_fin as its criterion, nought at the
    /// supports (George 2026-12-20, deformed shape).
    #[test]
    fn the_curves_follow_the_check() {
        let (m, _, _) = statics::tests::timber_floor();
        let t = tables();
        let ss = statics::Settings::default();
        let td = statics::take_down(&m, &ss, &t);
        for r in check(&m, &ss, &t, &td) {
            let c = r.curves.as_ref().expect("curves");
            assert!((c.x[0]).abs() < 1e-9 && (c.x.last().unwrap() - r.span).abs() < 1e-9);
            let mmax = c.m.iter().cloned().fold(0.0, f64::max);
            assert!(
                (mmax - r.md).abs() < 0.01 * r.md.max(1.0),
                "{mmax} {}",
                r.md
            );
            let vmax = c.v.iter().map(|v| v.abs()).fold(0.0, f64::max);
            assert!(
                (vmax - r.vd).abs() < 0.01 * r.vd.max(1.0),
                "{vmax} {}",
                r.vd
            );
            assert!(c.w_fin[0].abs() < 1e-9 && c.w_fin.last().unwrap().abs() < 1e-9);
            let wf = c.w_fin.iter().cloned().fold(0.0, f64::max);
            let line = r
                .lines
                .iter()
                .find(|l| l.0.starts_with("Priehyb w_fin"))
                .unwrap();
            let lim = c.lim_fin.unwrap();
            assert!(
                (wf / lim - line.1.unwrap()).abs() < 0.02,
                "{} {}",
                wf / lim,
                line.1.unwrap()
            );
        }
    }

    /// The floor of the take-down test (walls 0,3, header 120/200 on 4 m,
    /// joists 100/200 hung on it): every member checked, the numbers by
    /// hand.
    #[test]
    fn the_timber_floor_is_checked_member_by_member() {
        let (m, hid, js) = statics::tests::timber_floor();
        let t = tables();
        let ss = statics::Settings::default();
        let td = statics::take_down(&m, &ss, &t);
        let rows = check(&m, &ss, &t, &td);
        assert_eq!(rows.len(), 4, "{rows:?}");
        for r in &rows {
            assert!(r.waits.is_empty(), "{r:?}");
            assert!(r.util.is_some(), "{r:?}");
        }
        // the header ends at the walls' axes: it bears on their inner
        // halves (150 mm), its span between those bearings' middles
        let h = rows.iter().find(|r| r.id == hid).unwrap();
        assert!((h.span - 3.85).abs() < 1e-6, "{h:?}");
        assert_eq!(h.points.len(), 3);
        let row = td.beams.iter().find(|b| b.id == hid).unwrap();
        // Md by hand (6.10, Q leading) at mid-span, x = 1,925 m: the
        // spread load's and each joist's point's
        let l = 3.85;
        let w = 1.35 * row.spread.g + 1.5 * row.spread.q.unwrap();
        let x = l / 2.0;
        let mid: f64 = w * x * (l - x) / 2.0
            + row
                .points
                .iter()
                .map(|(a, p)| {
                    let a = a - 0.075;
                    let pd = 1.35 * p.g + 1.5 * p.q.unwrap();
                    if x <= a {
                        pd * (l - a) / l * x
                    } else {
                        pd * a / l * (l - x)
                    }
                })
                .sum::<f64>();
        assert!(h.md >= mid - 1e-6 && h.md < mid * 1.01, "{} {mid}", h.md);
        // its bearing on the wall: 150 mm + 30 mm into the span
        assert!(
            h.lines
                .iter()
                .any(|l| l.3.contains("ℓ = 150,0 mm, ℓef = 180,0 mm")),
            "{h:?}"
        );
        let sig = h.md / (0.12 * 0.2 * 0.2 / 6.0) / 1000.0;
        let fmd = 0.8 * 24.0 / 1.3;
        let bend = h.lines.iter().find(|l| l.0.starts_with("Ohyb")).unwrap();
        assert!((bend.1.unwrap() - sig / fmd).abs() < 1e-9, "{bend:?}");
        // a joist: its start hung on the header, its end on the wall
        for j in &js {
            let r = rows.iter().find(|r| r.id == *j).unwrap();
            assert!(r.ends[0].starts_with("visí"), "{r:?}");
            assert_eq!(r.ends[1], "stena");
            assert!(
                r.lines.iter().any(|l| l.0.starts_with("Tlak kolmo")),
                "{r:?}"
            );
            assert!(
                r.lines.iter().any(|l| l.0.starts_with("Priehyb w_fin")),
                "{r:?}"
            );
        }
    }

    /// An existing floor is checked by (6.10a) and (6.10b), the worse of
    /// the two; in a renovation only what stands now, the new joists as
    /// before; a proposed size always as a new member.
    #[test]
    fn an_existing_floor_goes_by_6_10a_and_b() {
        use creabim_core::reno::Reno;
        let (m, hid, js) = statics::tests::timber_floor();
        let t = tables();
        let new = statics::Settings::default();
        let old = statics::Settings {
            existing: true,
            ..Default::default()
        };
        let td = statics::take_down(&m, &new, &t);
        let row = |m: &Model, s: &statics::Settings, id: ElementId| {
            check(m, s, &t, &td)
                .into_iter()
                .find(|r| r.id == id)
                .unwrap()
        };
        // a joist: one spread load, so Md by hand
        let j = js[1];
        let b = td.beams.iter().find(|b| b.id == j).unwrap();
        let (g, q) = (b.spread.g, b.spread.q.unwrap());
        let k = |r: &Row| r.span * r.span / 8.0;
        let n = row(&m, &new, j);
        assert!((n.md - (1.35 * g + 1.5 * q) * k(&n)).abs() < 1e-6, "{n:?}");
        let o = row(&m, &old, j);
        let a = 1.35 * g + 1.5 * 0.7 * q;
        let b = 0.85 * 1.35 * g + 1.5 * q;
        assert!((o.md - a.max(b) * k(&o)).abs() < 1e-6, "{o:?}");
        assert!(o.md < n.md);
        assert!(o.notes.iter().any(|x| x.contains("(6.10a) a (6.10b)")));
        assert!(!n.notes.iter().any(|x| x.contains("6.10a")));
        // a renovation: the header stands, the joists are new
        let mut e = m.get(hid).unwrap().clone();
        e.reno = Some(Reno::Existing);
        let m = resize::with(&m, &[e]).unwrap();
        assert_eq!(row(&m, &old, j).md, n.md);
        assert!(row(&m, &old, hid).md < row(&m, &new, hid).md);
        assert_eq!(row(&m, &new, hid).md, row(&m, &old.for_new(), hid).md);
    }

    /// A header too small for the test floor gets the smallest passing
    /// size of the catalogue: taken over it passes, the size before it in
    /// the list does not.
    #[test]
    fn a_failing_beam_gets_the_smallest_passing_size() {
        let (m0, hid, _) = statics::tests::timber_floor();
        let t = tables();
        let ss = statics::Settings::default();
        let sizes = framing::timber_sizes();
        let m = resize::with(&m0, &resize::timber_as(&m0, &[hid], &sizes[0])).unwrap();
        let td = statics::take_down(&m, &ss, &t);
        let rows = check(&m, &ss, &t, &td);
        let h = rows.iter().find(|r| r.id == hid).unwrap();
        assert_eq!(h.ok(), Some(false), "{h:?}");
        let ps = proposals(&m, &ss, &t, &td, &rows);
        let p = ps.iter().find(|p| p.ids == vec![hid]).expect("a proposal");
        let to = p.to.clone().expect("a size passes");
        let m2 = resize::with(&m, &p.after).unwrap();
        let td2 = statics::take_down(&m2, &ss, &t);
        let r2 = check(&m2, &ss, &t, &td2);
        let h2 = r2.iter().find(|r| r.id == hid).unwrap();
        assert_eq!(h2.ok(), Some(true), "{h2:?}");
        assert!(
            (h2.util.unwrap() - p.util.unwrap()).abs() < 0.02,
            "{h2:?} {p:?}"
        );
        let at = sizes.iter().position(|x| x.name == to).unwrap();
        assert!(at > 0);
        let m3 = resize::with(&m, &resize::timber_as(&m, &[hid], &sizes[at - 1])).unwrap();
        let td3 = statics::take_down(&m3, &ss, &t);
        let h3 = check(&m3, &ss, &t, &td3)
            .into_iter()
            .find(|r| r.id == hid)
            .unwrap();
        assert_eq!(h3.ok(), Some(false), "{h3:?}");
    }

    /// The case of George's test floor: a beam 160/240 C24 on 5,85 m,
    /// g 0,8 kN/m, q 2,0 · 2,5 = 5,0 kN/m: w_inst,Q 37,6 mm by hand,
    /// w_fin 54 mm, bending 1,62.
    #[test]
    fn the_test_floors_beam_by_hand() {
        let b = Beam { l: 5.85 };
        let ei = 11_000.0 * 1000.0 * 0.16 * 0.24f64.powi(3) / 12.0;
        let wq = b.deflection_ei(5.85 / 2.0, 5.0, &[]) / ei;
        assert!((wq * 1000.0 - 37.6).abs() < 0.1, "{}", wq * 1000.0);
        let wg = b.deflection_ei(5.85 / 2.0, 0.8, &[]) / ei;
        let fin = wg * 1.6 + wq * (1.0 + 0.3 * 0.6);
        assert!((fin * 1000.0 - 54.0).abs() < 0.3, "{}", fin * 1000.0);
        let md = b.moment(5.85 / 2.0, 1.35 * 0.8 + 1.5 * 5.0, &[]);
        let u = md / (0.16 * 0.24 * 0.24 / 6.0) / 1000.0 / (0.8 * 24.0 / 1.3);
        assert!((u - 1.62).abs() < 0.01, "{u}");
    }

    #[test]
    fn the_curve_of_fig_7_2() {
        let t = tables();
        assert!((vib_b(&t, 1.5).unwrap() - 100.0).abs() < 1e-9);
        assert!((vib_b(&t, 0.5).unwrap() - 150.0).abs() < 1e-9);
        assert!((vib_b(&t, 3.0).unwrap() - 65.0).abs() < 1e-9);
        assert!(vib_b(&t, 4.5).is_none());
    }

    /// A joist 100/200 C24 at 0,5 m on 4 m, g 0,25 kN/m, q 1,0 kN/m:
    /// f1, w/F and v by the formulas of 7.3.3 by hand.
    #[test]
    fn a_joists_vibration_by_hand() {
        let t = tables();
        let ss = statics::Settings {
            floor_ei_b: Some(5.0),
            ..Default::default()
        };
        let row = LineRow {
            id: ElementId::from_u128(1),
            kind: statics::LineKind::Beam,
            name: String::new(),
            storey: String::new(),
            length: 4.0,
            top: Load::ZERO,
            own: 0.0,
            base: Load::ZERO,
            width: 0.1,
            onto: vec![],
            ring: None,
            notes: vec![],
            lintel: None,
            ends: [Load::ZERO; 2],
            ends_onto: [None; 2],
            spread: Load {
                g: 0.25,
                q: Some(1.0),
                s: Some(0.0),
            },
            points: vec![],
        };
        let lines = vibration(&ss, &t, &row, 0.1, 0.2, 4.0, Some(11000.0), Some(5.0));
        let ei: f64 = 11000.0e6 * 0.1 * 0.008 / 12.0;
        let (eil, m): (f64, f64) = (ei / 0.5, 0.25 * 1000.0 / 9.81 / 0.5);
        let f1 = std::f64::consts::PI / 32.0 * (eil / m).sqrt();
        assert!((lines[0].1.unwrap() - 8.0 / f1).abs() < 1e-9, "{lines:?}");
        let wf = 64.0e6 / (48.0 * ei);
        assert!((lines[1].1.unwrap() - wf / 1.5).abs() < 1e-9, "{lines:?}");
        let n40 = (((40.0 / f1).powi(2) - 1.0) * (5.0f64 / 4.0).powi(4) * eil / 5000.0)
            .powf(0.25)
            .max(1.0);
        let v = 4.0 * (0.4 + 0.6 * n40) / (m * 5.0 * 4.0 + 200.0);
        let lim = 100f64.powf(f1 * 0.01 - 1.0);
        assert!((lines[2].1.unwrap() - v / lim).abs() < 1e-9, "{lines:?}");
    }

    #[test]
    fn the_decks_stiffness_by_its_kind() {
        let t = tables();
        let mut ss = statics::Settings {
            deck_kind: "boards".into(),
            deck_t: 24.0,
            ..Default::default()
        };
        // C24 E0,mean 11 000 MPa, 24 mm: 11e6·0,024³/12 = 12,672 kNm²/m
        let (v, _) = deck_stiffness(&ss, &t);
        assert!((v.unwrap() - 12.672).abs() < 1e-9, "{v:?}");
        // OSB without the table's value waits
        ss.deck_kind = "osb3".into();
        let (v, why) = deck_stiffness(&ss, &t);
        assert!(v.is_none() && why.contains("12369"), "{why}");
        // with the table: E·t³/12, and only within its thicknesses
        let mut t2 = t.clone();
        t2.retain(|x| x.id != statics::T_WOOD_PANELS);
        t2.extend(creabim_core::fireparams::parse(
            "#table stat_wood_panels\n#columns key\tEm_0\tEm_90\tt_min\tt_max\ttext\nosb3\t4930\t1980\t6\t25\t\n",
        ));
        ss.deck_t = 22.0;
        let (v, _) = deck_stiffness(&ss, &t2);
        assert!(
            (v.unwrap() - 4930.0 * 0.022f64.powi(3) / 12.0 * 1000.0).abs() < 1e-9,
            "{v:?}"
        );
        ss.deck_t = 30.0;
        assert!(deck_stiffness(&ss, &t2).0.is_none());
        // particleboard by its thickness band
        t2.retain(|x| x.id != statics::T_WOOD_PANELS);
        t2.extend(creabim_core::fireparams::parse(
            "#table stat_wood_panels\n#columns key\tEm_0\tEm_90\tt_min\tt_max\ttext\np4_1\t3200\t3200\t6\t13\t\np4_2\t2900\t2900\t13\t20\t\nply_e40\t4000\t\t\t\t\n",
        ));
        ss.deck_kind = "p4".into();
        ss.deck_t = 18.0;
        let (v, _) = deck_stiffness(&ss, &t2);
        assert!((v.unwrap() - 2900.0 * 0.018f64.powi(3) / 12.0 * 1000.0).abs() < 1e-9);
        ss.deck_t = 13.0;
        let (v, _) = deck_stiffness(&ss, &t2);
        assert!((v.unwrap() - 3200.0 * 0.013f64.powi(3) / 12.0 * 1000.0).abs() < 1e-9);
        // plywood by its stiffness class across the joists
        ss.deck_kind = "ply".into();
        ss.deck_grade = "C24".into();
        assert!(deck_stiffness(&ss, &t2).0.is_none());
        ss.deck_grade = "E40".into();
        ss.deck_t = 21.0;
        let (v, why) = deck_stiffness(&ss, &t2);
        assert!((v.unwrap() - 4000.0 * 0.021f64.powi(3) / 12.0 * 1000.0).abs() < 1e-9);
        assert!(why.contains("12369-2"), "{why}");
        ss.deck_kind = String::new();
        ss.floor_ei_b = Some(3.0);
        assert_eq!(deck_stiffness(&ss, &t).0, Some(3.0));
    }

    fn tables() -> Vec<ParamTable> {
        let mut t = statics::template();
        let add = creabim_core::fireparams::parse(concat!(
            "#table roof_loads\n#columns key\tvalue\tunit\ttext\ntimber_c24\t4,1\tkN/m³\t\n",
            "#table stat_imposed\n#columns key\tqk\tQk\tpsi\ttext\nA_floor\t2,0\t2,0\tA\t\n",
            "#table stat_combination\n#columns key\tvalue\ttext\nexpression\t6.10\t\ngamma_G_sup\t1,35\t\ngamma_G_inf\t1,0\t\ngamma_Q\t1,5\t\nxi\t0,85\t\n",
            "#table stat_psi\n#columns key\tpsi0\tpsi1\tpsi2\ttext\nA\t0,7\t0,5\t0,3\t\nsnow_up_to_1000\t0,5\t0,2\t0\t\n",
            "#table stat_timber\n#columns key\tfm_k\tft0_k\tft90_k\tfc0_k\tfc90_k\tfv_k\tE0_mean\tE0_05\tE90_mean\tG_mean\trho_k\trho_mean\n",
            "C24\t24\t14,5\t0,4\t21\t2,5\t4,0\t11000\t7400\t370\t690\t350\t420\n",
            "#table stat_timber_gamma\n#columns key\tvalue\ttext\nsolid\t1,30\t\nconnections\t1,30\t\n",
            "#table stat_timber_kdef\n#columns key\tvalue\ttext\nsolid_1\t0,6\t\n",
            "#table stat_timber_deflection\n#columns key\tw_inst\tw_net_fin\tw_fin\ttext\nfloor_no_plaster\t300\t250\t200\t\nfloor_plaster\t350\t300\t250\t\n",
            "#table stat_timber_duration\n#columns key\tclass\ttext\nG\tpermanent\t\nQ\tmedium\t\nS\tmedium\t\n",
            "#table stat_timber_kmod\n#columns key\tpermanent\tlong\tmedium\tshort\tinstantaneous\nsolid_1\t0,60\t0,70\t0,80\t0,90\t1,10\n",
            "#table stat_timber_coef\n#columns key\tvalue\ttext\nkcr\t0,67\t\nkc90\t1,0\t\nkc90_disc_solid\t1,5\t\nkc90_spread\t30\t\nkh_ref\t150\t\nkh_exp\t0,2\t\nkh_max\t1,3\t\n",
            "vib_damping\t0,01\t\nvib_f1_min\t8\t\nvib_a_1\t0,5\t\nvib_b_1\t150\t\nvib_a_2\t1,0\t\nvib_b_2\t120\t\nvib_a_3\t2,0\t\nvib_b_3\t80\t\nvib_a_4\t4,0\t\nvib_b_4\t50\t\n",
        ));
        t.retain(|x| !add.iter().any(|a| a.id == x.id));
        t.extend(add);
        t
    }
}
