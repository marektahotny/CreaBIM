//! Joist hangers (trámové papuče, George 2026-12-19): a steel shoe that
//! hangs the end of a level timber member (a floor joist, a trimmer) on
//! the side of the member it butts into.
//!
//! The catalogue (`data/joist-hangers.json`) holds only what the maker's
//! European Technical Assessment ETA-06/0270 (version 6, 2024-05-07)
//! states: the dimensions, the nails in the header and the joist and the
//! form factors kH,1 and kH,2 of its annex D. The characteristic
//! capacities are computed here by its annex C4 (Eq. 1, 5) from the
//! capacities of the nails by ETA-04/0013, table B1 (2,0 mm steel), for
//! the timber's own density. Only the 2 mm series are in it, the ones
//! table B1 covers. The maker's name stays in the data (the source), never
//! in what is printed (public procurement, George 2026-12-15).

use crate::framing::{self, Role};
use crate::{Element, ElementId, ElementKind, Model};
use glam::{DVec2, DVec3};
use serde::{Deserialize, Serialize};

/// How the hanger is nailed (ETA-06/0270, annex B).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Nailing {
    /// A nail in every hole.
    #[default]
    Full,
    /// The partial pattern of annex B.
    Partial,
}

impl Nailing {
    pub const ALL: [Nailing; 2] = [Nailing::Full, Nailing::Partial];
    pub fn label(self) -> &'static str {
        match self {
            Nailing::Full => "Full nailing",
            Nailing::Partial => "Partial nailing",
        }
    }
}

/// A hanger at one end of a member: which one, how nailed and with
/// which nails.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct HangerSpec {
    /// The product's key in the catalogue.
    pub product: String,
    #[serde(default)]
    pub nailing: Nailing,
    /// The nail's key in the catalogue: "CNA4.0x50".
    pub nail: String,
}

/// Where the hanger's flanges are: outside the joist's width on the
/// header's face, or folded in behind the joist (hidden).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Flanges {
    Outer,
    Inner,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Pattern {
    /// Nails in the header and in the joist (both sides together).
    pub nh: u32,
    pub nj: u32,
    pub kh1: f64,
    pub kh2: f64,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Product {
    pub name: String,
    /// Width A (the joist's), height B, seat depth C, flange width D,
    /// whole depth F, steel t, mm; mass, kg.
    pub a: f64,
    pub b: f64,
    pub c: f64,
    pub d: f64,
    pub f: f64,
    pub t: f64,
    pub mass: f64,
    #[serde(default)]
    pub full: Option<Pattern>,
    #[serde(default)]
    pub partial: Option<Pattern>,
}

impl Product {
    pub fn pattern(&self, n: Nailing) -> Option<&Pattern> {
        match n {
            Nailing::Full => self.full.as_ref(),
            Nailing::Partial => self.partial.as_ref(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Series {
    pub code: String,
    pub flanges: Flanges,
    pub c1: f64,
    pub c2: f64,
    /// The equation of the F2 capacity: 5, or 6 (with the joist's
    /// splitting, which needs where its nails sit: not computed).
    pub f2_eq: u8,
    /// Where in the ETA its tables are.
    pub page: String,
    pub products: Vec<Product>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Nail {
    /// Length, mm.
    pub l: f64,
    /// Fax,Rk and Flat,Rk, N, at the densities of `B1_density`.
    pub fax: Vec<f64>,
    pub flat: Vec<f64>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Catalogue {
    pub source: String,
    pub mass_source: String,
    pub nails: std::collections::BTreeMap<String, serde_json::Value>,
    pub series: Vec<Series>,
}

/// The nail diameter of the catalogue's nails, mm.
pub const NAIL_D: f64 = 4.0;

pub fn catalogue() -> &'static Catalogue {
    static C: std::sync::OnceLock<Catalogue> = std::sync::OnceLock::new();
    C.get_or_init(|| {
        serde_json::from_str(include_str!("../data/joist-hangers.json"))
            .expect("joist-hangers.json")
    })
}

/// The densities table B1 gives the nails' capacities at, kg/m³.
pub fn nail_densities() -> Vec<f64> {
    catalogue()
        .nails
        .get("B1_density")
        .and_then(|v| serde_json::from_value(v.clone()).ok())
        .unwrap_or_default()
}

/// The nails in the catalogue, shortest first.
pub fn nails() -> Vec<(String, Nail)> {
    let mut v: Vec<(String, Nail)> = catalogue()
        .nails
        .iter()
        .filter(|(k, _)| k.as_str() != "B1_density")
        .filter_map(|(k, v)| Some((k.clone(), serde_json::from_value(v.clone()).ok()?)))
        .collect();
    v.sort_by(|a, b| a.1.l.total_cmp(&b.1.l));
    v
}

pub fn nail(key: &str) -> Option<Nail> {
    nails().into_iter().find(|n| n.0 == key).map(|n| n.1)
}

/// A nail's Rlat,k and Rax,k, kN, in timber of characteristic density
/// `rho`: table B1 read between its columns. None below its first
/// density; above its last, the last (the formulas stop at 460 kg/m³).
pub fn nail_capacity(key: &str, rho: f64) -> Option<(f64, f64)> {
    let n = nail(key)?;
    let ds = nail_densities();
    if ds.len() < 2 || n.fax.len() != ds.len() || n.flat.len() != ds.len() {
        return None;
    }
    if rho < ds[0] - 1e-9 {
        return None;
    }
    let rho = rho.min(*ds.last()?);
    let i = ds.windows(2).position(|w| rho <= w[1] + 1e-9)?;
    let k = (rho - ds[i]) / (ds[i + 1] - ds[i]);
    let at = |v: &[f64]| (v[i] + (v[i + 1] - v[i]) * k) / 1000.0;
    Some((at(&n.flat), at(&n.fax)))
}

/// The product and its series by the product's key.
pub fn product(key: &str) -> Option<(&'static Series, &'static Product)> {
    catalogue()
        .series
        .iter()
        .find_map(|s| s.products.iter().find(|p| p.name == key).map(|p| (s, p)))
}

/// What a drawing or list calls it, with no maker's name: "trámová
/// papuča 100/190, t = 2 mm, vonkajšie krídla".
pub fn generic_name(key: &str) -> String {
    match product(key) {
        Some((s, p)) => format!(
            "trámová papuča {:.0}/{:.0}, t = {} mm, {}",
            p.a,
            p.b,
            comma(p.t),
            match s.flanges {
                Flanges::Outer => "vonkajšie krídla",
                Flanges::Inner => "skryté krídla",
            }
        ),
        None => format!("trámová papuča {key} (nie je v katalógu)"),
    }
}

/// A nail as printed: "klinec 4,0 × 50 s vrúbkovaným driekom".
pub fn nail_name(key: &str) -> String {
    match nail(key) {
        Some(n) => format!(
            "klinec {} × {:.0} s vrúbkovaným driekom",
            comma(NAIL_D),
            n.l
        ),
        None => key.to_string(),
    }
}

fn comma(v: f64) -> String {
    let s = if (v - v.round()).abs() < 1e-9 {
        format!("{v:.1}")
    } else {
        format!("{v}")
    };
    s.replace('.', ",")
}

/// The characteristic capacities of a hanger's connection, kN.
#[derive(Clone, Debug, PartialEq)]
pub struct Capacity {
    /// Downwards (F1) and upwards (F2); F2 none where its equation needs
    /// what is not known.
    pub r1: f64,
    pub r2: Option<f64>,
    /// Nails used: in the header, in the joist.
    pub nh: u32,
    pub nj: u32,
    /// How each was had (equation, values), for the protocol.
    pub notes: Vec<String>,
}

/// The characteristic capacities of `spec` with the header's and the
/// joist's characteristic densities (ETA-06/0270, C4.1.1, Eq. 1 and 5).
pub fn capacity(spec: &HangerSpec, rho_header: f64, rho_joist: f64) -> Result<Capacity, String> {
    let (s, p) = product(&spec.product)
        .ok_or_else(|| format!("papuča {} nie je v katalógu", spec.product))?;
    let pat = p
        .pattern(spec.nailing)
        .ok_or_else(|| "pre túto papuču ETA neuvádza zvolené pribitie".to_string())?;
    let (rl_h, ra_h) = nail_capacity(&spec.nail, rho_header).ok_or_else(|| {
        format!(
            "hustota hlavného prvku {rho_header:.0} kg/m³ je mimo ETA-04/0013 tab. B1 (320–460 kg/m³)"
        )
    })?;
    let (rl_j, _) = nail_capacity(&spec.nail, rho_joist).ok_or_else(|| {
        format!("hustota zaveseného prvku {rho_joist:.0} kg/m³ je mimo ETA-04/0013 tab. B1 (320–460 kg/m³)")
    })?;
    let (nh, nj) = (pat.nh as f64, pat.nj as f64);
    let head = |kh: f64| 1.0 / ((1.0 / (nh * rl_h)).powi(2) + (1.0 / (kh * ra_h)).powi(2)).sqrt();
    let r1 = ((nj + 2.0) * s.c1 * rl_j).min(s.c1 * head(pat.kh1));
    let r2 = (s.f2_eq == 5).then(|| (s.c2 * nj * rl_j).min(s.c2 * head(pat.kh2)));
    let mut notes = vec![format!(
        "klince: Rlat,k = {} kN, Rax,k = {} kN (hlavný prvok ρk {rho_header:.0}), Rlat,k = {} kN (zavesený ρk {rho_joist:.0}); ETA-04/0013 tab. B1",
        f3(rl_h),
        f3(ra_h),
        f3(rl_j)
    )];
    notes.push(format!(
        "R1,k = min((nJ + 2)·c1·Rlat,J ; c1/√((1/(nH·Rlat,H))² + (1/(kH,1·Rax,H))²)) = {} kN; nH = {}, nJ = {}, kH,1 = {}, c1 = {} (ETA-06/0270 rov. 1; tabuľka série: {})",
        f3(r1),
        pat.nh,
        pat.nj,
        f3(pat.kh1),
        f3(s.c1),
        s.page
    ));
    match r2 {
        Some(r) => notes.push(format!(
            "R2,k = min(c2·nJ·Rlat,J ; c2/√((1/(nH·Rlat,H))² + (1/(kH,2·Rax,H))²)) = {} kN; kH,2 = {} (rov. 5)",
            f3(r),
            f3(pat.kh2)
        )),
        None => notes.push(
            "R2,k (nadvihnutie): rov. 6 potrebuje polohu klincov v zavesenom prvku – nepočíta sa; pri nadvihnutí zvoľte papuču inej série".into(),
        ),
    }
    Ok(Capacity {
        r1,
        r2,
        nh: pat.nh,
        nj: pat.nj,
        notes,
    })
}

fn f3(v: f64) -> String {
    let s = format!("{v:.3}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    s.replace('.', ",")
}

/// Do the nails fit the members (ETA-04/0013, 3.9 and 3.10.2)? The header
/// at least as thick as the nail is long; in the joist, nailed from both
/// sides, the nails either clear each other or overlap with (b − t2) ≥
/// 2,9·d. Widths in m. The reasons it does not.
pub fn nail_fit(spec: &HangerSpec, header_b: f64, joist_b: f64) -> Vec<String> {
    let mut out = vec![];
    let (Some(n), Some((_, p))) = (nail(&spec.nail), product(&spec.product)) else {
        return out;
    };
    let (hb, jb) = (header_b * 1000.0, joist_b * 1000.0);
    if hb + 1e-6 < n.l {
        out.push(format!(
            "hlavný prvok je užší ({hb:.0} mm) ako dĺžka klinca {:.0} mm (ETA-04/0013, tab. B1: drevo aspoň také hrubé ako klinec)",
            n.l
        ));
    }
    let t2 = n.l - p.t;
    if 2.0 * t2 > jb + 1e-6 && jb - t2 < 2.9 * NAIL_D - 1e-6 {
        out.push(format!(
            "klince z oboch strán zaveseného prvku ({jb:.0} mm) sa prekrývajú: b − t2 = {:.1} mm < 2,9·d = {:.1} mm (ETA-04/0013, 3.10.2) – kratší klinec",
            jb - t2,
            2.9 * NAIL_D
        ));
    }
    out
}

/// The products that fit a joist b × h (m): width A within 2 mm of b and
/// the height B no more than h; the tallest first.
pub fn fitting(b: f64, h: f64) -> Vec<(&'static Series, &'static Product)> {
    let (b, h) = (b * 1000.0, h * 1000.0);
    let mut v: Vec<_> = catalogue()
        .series
        .iter()
        .flat_map(|s| s.products.iter().map(move |p| (s, p)))
        .filter(|(_, p)| (p.a - b).abs() <= 2.0 + 1e-6 && p.b <= h + 1e-6)
        .collect();
    v.sort_by(|x, y| y.1.b.total_cmp(&x.1.b).then(x.1.mass.total_cmp(&y.1.mass)));
    v
}

/// A hanger for a joist b × h (m): the tallest that fits, fully nailed,
/// with the longest nail that fits a joist of width b (both sides).
pub fn suggest(b: f64, h: f64) -> Option<HangerSpec> {
    let (_, p) = fitting(b, h).into_iter().next()?;
    let nail = nails()
        .into_iter()
        .rev()
        .find(|(k, _)| {
            nail_fit(
                &HangerSpec {
                    product: p.name.clone(),
                    nailing: Nailing::Full,
                    nail: k.clone(),
                },
                1.0,
                b,
            )
            .is_empty()
        })
        .map(|n| n.0)
        .or_else(|| nails().first().map(|n| n.0.clone()))?;
    Some(HangerSpec {
        product: p.name.clone(),
        nailing: if p.full.is_some() {
            Nailing::Full
        } else {
            Nailing::Partial
        },
        nail,
    })
}

/// May a member carry hangers: a level timber beam (not a truss).
pub fn can_hang(e: &Element) -> bool {
    let Some(f) = framing::of(e) else {
        return false;
    };
    let ElementKind::Beam(b) = &e.kind else {
        return false;
    };
    f.role.is_timber()
        && f.role != Role::Truss
        && (b.rise[0] - b.rise[1]).abs() < 1e-3
        && b.up.is_none_or(|u| u.normalize_or(DVec3::Z).z > 0.999)
}

/// A member's end in plan and height: its point, the way out of it, the
/// underside's height, m.
fn end_of(model: &Model, e: &Element, end: usize) -> Option<(DVec2, DVec2, f64, f64)> {
    let ElementKind::Beam(b) = &e.kind else {
        return None;
    };
    let (a, z) = b.axis(model);
    let run = (z - a).truncate();
    let len = run.length();
    if len < 1e-6 {
        return None;
    }
    let d = run / len;
    let (p, out, top) = if end == 0 {
        (a.truncate(), -d, a.z)
    } else {
        (z.truncate(), d, z.z)
    };
    Some((p, out, top - b.depth, top))
}

/// The member `e`'s end `end` butts into: a timber beam (level, or a
/// rafter on its slope) whose side the end touches in plan (within 3 cm
/// of its face) and whose height there spans the end's underside.
pub fn header_of(model: &Model, e: &Element, end: usize) -> Option<ElementId> {
    let (p, out, bottom, top) = end_of(model, e, end)?;
    model
        .iter()
        .filter(|o| o.id != e.id)
        .filter(|o| framing::of(o).is_some_and(|f| f.role.is_timber() && f.role != Role::Truss))
        .filter_map(|o| {
            let ElementKind::Beam(hb) = &o.kind else {
                return None;
            };
            let (ha, hz) = hb.axis(model);
            let (a2, z2) = (ha.truncate(), hz.truncate());
            let len = a2.distance(z2);
            if len < 1e-6 {
                return None;
            }
            let hd = (z2 - a2) / len;
            // square-ish to it
            if hd.perp_dot(out).abs() < 0.5 {
                return None;
            }
            let t = (p - a2).dot(hd);
            if t < -0.01 || t > len + 0.01 {
                return None;
            }
            let off = (p - (a2 + hd * t)).length();
            if (off - hb.width / 2.0).abs() > 0.03 {
                return None;
            }
            // facing it
            if (a2 + hd * t - p).dot(out) <= 0.0 {
                return None;
            }
            // its top there, and its depth upright on a slope
            let slope = (hz.z - ha.z) / len;
            let htop = ha.z + slope * t;
            let hbot = htop - hb.depth * (1.0 + slope * slope).sqrt();
            (bottom >= hbot - 0.01 && top <= htop + 0.05)
                .then_some((o.id, (off - hb.width / 2.0).abs()))
        })
        .min_by(|x, y| x.1.total_cmp(&y.1))
        .map(|x| x.0)
}

/// A hanger in the model.
#[derive(Clone, Debug, PartialEq)]
pub struct Hanger {
    /// The member it carries, which end, and the member it hangs on.
    pub member: ElementId,
    pub end: usize,
    pub header: Option<ElementId>,
    pub spec: HangerSpec,
    /// The joist's end at its underside, m; the way out of the joist
    /// (towards the header), unit.
    pub at: DVec3,
    pub out: DVec2,
    /// The joist's width and depth, the header's width, m.
    pub joist_b: f64,
    pub joist_h: f64,
    pub header_b: Option<f64>,
}

/// Every hanger the members carry.
pub fn hangers(model: &Model) -> Vec<Hanger> {
    let mut v = vec![];
    for e in model.iter() {
        let Some(f) = framing::of(e) else { continue };
        if !f.hangers.iter().any(|h| h.is_some()) || !can_hang(e) {
            continue;
        }
        let ElementKind::Beam(b) = &e.kind else {
            continue;
        };
        for (end, spec) in f.hangers.iter().enumerate() {
            let Some(spec) = spec else { continue };
            let Some((p, out, bottom, _)) = end_of(model, e, end) else {
                continue;
            };
            let header = header_of(model, e, end);
            let header_b = header.and_then(|h| match &model.get(h)?.kind {
                ElementKind::Beam(hb) => Some(hb.width),
                _ => None,
            });
            v.push(Hanger {
                member: e.id,
                end,
                header,
                spec: spec.clone(),
                at: p.extend(bottom),
                out,
                joist_b: b.width,
                joist_h: b.depth,
                header_b,
            });
        }
    }
    v
}

/// The steel plates of a hanger as boxes in its own frame, m: x along the
/// joist towards the header (0 at the header's face), y across, z up
/// from the joist's underside. The seat, the two sides, the two flanges.
pub fn plates(h: &Hanger) -> Vec<([f64; 3], [f64; 3])> {
    let Some((s, p)) = product(&h.spec.product) else {
        return vec![];
    };
    let (a, b, c, d, t) = (
        p.a / 1000.0,
        p.b / 1000.0,
        p.c / 1000.0,
        p.d / 1000.0,
        p.t / 1000.0,
    );
    let hw = a / 2.0;
    let mut v = vec![
        // the seat under the joist
        ([-c, -hw - t, -t], [0.0, hw + t, 0.0]),
        // the sides
        ([-c, -hw - t, 0.0], [0.0, -hw, b]),
        ([-c, hw, 0.0], [0.0, hw + t, b]),
    ];
    match s.flanges {
        Flanges::Outer => {
            v.push(([-t, -hw - t - d, -t], [0.0, -hw - t, b]));
            v.push(([-t, hw + t, -t], [0.0, hw + t + d, b]));
        }
        Flanges::Inner => {
            let d = d.min(hw);
            v.push(([-t, -hw, 0.0], [0.0, -hw + d, b]));
            v.push(([-t, hw - d, 0.0], [0.0, hw, b]));
        }
    }
    v
}

/// A point of a hanger's frame in the model.
pub fn to_model(h: &Hanger, q: [f64; 3]) -> DVec3 {
    let x = h.out;
    let y = x.perp();
    let p = h.at.truncate() + x * q[0] + y * q[1];
    p.extend(h.at.z + q[2])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalogue_loads() {
        let c = catalogue();
        assert!(c.series.iter().map(|s| s.products.len()).sum::<usize>() >= 50);
        assert_eq!(nail_densities(), vec![320.0, 350.0, 380.0, 420.0, 460.0]);
        assert_eq!(nails().len(), 4);
    }

    #[test]
    fn nail_values_of_table_b1() {
        // CNA 4,0 × 40 at 350 kg/m³: Fax 740 N, Flat 1850 N
        let (l, a) = nail_capacity("CNA4.0x40", 350.0).unwrap();
        assert!((l - 1.85).abs() < 1e-9 && (a - 0.74).abs() < 1e-9);
        // between 350 and 380
        let (l, _) = nail_capacity("CNA4.0x40", 365.0).unwrap();
        assert!((l - 1.92).abs() < 1e-9);
        assert!(nail_capacity("CNA4.0x40", 310.0).is_none());
    }

    #[test]
    fn capacities_by_eta_equations() {
        // BSNN 40/95 fully nailed with CNA 4,0 × 40 in C24 (ρk 350):
        // nH 8, nJ 6, kH,1 15,1 (ETA-06/0270 D7) → R1,k = 8,92 kN; the
        // maker's catalogue (via Dlubal) gives 8,9 kN
        let spec = HangerSpec {
            product: "BSNN40/95".into(),
            nailing: Nailing::Full,
            nail: "CNA4.0x40".into(),
        };
        let c = capacity(&spec, 350.0, 350.0).unwrap();
        assert!((c.r1 - 8.917).abs() < 0.01, "{}", c.r1);
        assert!(c.r2.is_none(), "BSNN's F2 needs Eq. 6");
        // BSS 80/110 with CNA 4,0 × 50: blank 300, nH 20, nJ 10, kH,1
        // 18,7 → 16,94 kN (catalogue 16,9); F2 kH,2 18,2 → 16,6
        let spec = HangerSpec {
            product: "BSS80/110".into(),
            nailing: Nailing::Full,
            nail: "CNA4.0x50".into(),
        };
        let c = capacity(&spec, 350.0, 350.0).unwrap();
        assert!((c.r1 - 16.94).abs() < 0.01, "{}", c.r1);
        assert!((c.r2.unwrap() - 16.6).abs() < 0.06, "{:?}", c.r2);
    }

    #[test]
    fn suggestion_fits_the_joist() {
        let s = suggest(0.10, 0.20).unwrap();
        let (_, p) = product(&s.product).unwrap();
        assert!((p.a - 100.0).abs() <= 2.0 && p.b <= 200.0);
        assert!(nail_fit(&s, 0.14, 0.10).is_empty());
        assert!(generic_name(&s.product).starts_with("trámová papuča 100/"));
    }
}
