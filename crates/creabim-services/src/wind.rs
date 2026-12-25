//! Wind on roofs by STN EN 1991-1-4 and its Slovak national annex
//! STN EN 1991-1-4/NA (2008): the peak velocity pressure at the roof's
//! reference height and the external pressure coefficients cpe,10 of the
//! roof's zones, as an upright load on the plan for the trusses'
//! reactions (George 2026-12-06).
//!
//! The coefficients come from the private parameter tables (pbs/), read
//! from the norm: the Slovak annex's own tables 7.2/NA–7.5/NA and the
//! walls' 7.1 (NA.2.26 takes the recommended values). Nothing here is a
//! value of the norm.

use creabim_core::fireparams::{self, ParamTable};
use creabim_core::members::{Roof, RoofFace, RoofShape};
use creabim_core::polygon;
use glam::DVec2;

/// Walls (tab. 7.1, NA.2.26), key h/d: under the roof's overhangs.
pub const T_CPE_WALLS: &str = "stat_wind_cpe_walls";
/// Flat roofs, tab. 7.2/NA.
pub const T_CPE_FLAT: &str = "stat_wind_cpe_flat";
/// Mono-pitch roofs, tab. 7.3a/NA (θ = 0°, 180°) and 7.3b/NA (θ = 90°).
pub const T_CPE_MONO0: &str = "stat_wind_cpe_mono0";
pub const T_CPE_MONO180: &str = "stat_wind_cpe_mono180";
pub const T_CPE_MONO90: &str = "stat_wind_cpe_mono90";
/// Duo-pitch roofs, tab. 7.4a/NA (θ = 0°) and 7.4b/NA (θ = 90°).
pub const T_CPE_DUO0: &str = "stat_wind_cpe_duo0";
pub const T_CPE_DUO90: &str = "stat_wind_cpe_duo90";
/// Hipped roofs, tab. 7.5/NA.
pub const T_CPE_HIP: &str = "stat_wind_cpe_hip";

pub const TABLES: [&str; 8] = [
    T_CPE_WALLS,
    T_CPE_FLAT,
    T_CPE_MONO0,
    T_CPE_MONO180,
    T_CPE_MONO90,
    T_CPE_DUO0,
    T_CPE_DUO90,
    T_CPE_HIP,
];

/// The most cases a roof gives: four wind directions, each with up to
/// four combinations of its zones' pressure and suction.
pub const CASES: usize = 16;

fn table<'a>(tables: &'a [ParamTable], id: &str) -> Option<&'a ParamTable> {
    tables.iter().find(|t| t.id == id)
}

fn num(t: &ParamTable, row: &[String], col: &str) -> Option<f64> {
    let i = t.column(col)?;
    row.get(i).and_then(|c| fireparams::number(c))
}

/// The peak velocity pressure qp(z), kN/m² (STN EN 1991-1-4, 4.5, (4.8)):
/// qp = [1 + 7·Iv(z)]·½·ρ·vm² = ce(z)·qb, with the basic velocity
/// pressure qb of the wind zone (CSS 01/2026; qb = ½·ρ·vb²), the terrain
/// factor kr = 0,19·(z0/z0,II)^0,07, cr = kr·ln(z/z0), Iv = kl/(co·ln(z/z0))
/// and z not below zmin (4.3.2, 4.4).
pub fn qp(qb: f64, z: f64, z0: f64, zmin: f64, z0_ii: f64, co: f64, kl: f64) -> f64 {
    let z = z.max(zmin);
    let ln = (z / z0).ln();
    let kr = 0.19 * (z0 / z0_ii).powf(0.07);
    let cr = kr * ln;
    let iv = kl / (co * ln);
    (1.0 + 7.0 * iv) * (cr * co).powi(2) * qb
}

/// One zone's cpe,10 at a pitch: the smaller and the larger of the two
/// cases the norm gives (one value: both the same).
#[derive(Clone, Copy, Debug, PartialEq)]
struct Pair {
    lo: f64,
    hi: f64,
}

/// A table's row for `alpha`: each zone's pair, interpolated linearly
/// between the rows round it, only between values of the same sign
/// (pozn. 2: a value of the other sign counts as 0); past the first or
/// last row, that row. Rows of the other sign of α are left out.
fn at_pitch(t: &ParamTable, zones: &[&str], alpha: f64) -> Option<Vec<Pair>> {
    at_pitch_of(t, zones, alpha, "10")
}

/// [`at_pitch`] of cpe,10 (`size` "10") or cpe,1 ("1").
fn at_pitch_of(t: &ParamTable, zones: &[&str], alpha: f64, size: &str) -> Option<Vec<Pair>> {
    let mut rows: Vec<(f64, Vec<Pair>)> = vec![];
    for r in &t.rows {
        let Some(a) = num(t, r, "alpha") else {
            continue;
        };
        if (a < 0.0) != (alpha < 0.0) {
            continue;
        }
        let mut z = vec![];
        for name in zones {
            let first = num(t, r, &format!("{name}{size}"))?;
            let second = num(t, r, &format!("{name}{size}b")).unwrap_or(first);
            z.push(Pair {
                lo: first.min(second),
                hi: first.max(second),
            });
        }
        rows.push((a, z));
    }
    rows.sort_by(|a, b| a.0.total_cmp(&b.0));
    let first = rows.first()?;
    if alpha <= first.0 {
        return Some(first.1.clone());
    }
    let last = rows.last()?;
    if alpha >= last.0 {
        return Some(last.1.clone());
    }
    let k = rows
        .windows(2)
        .position(|w| alpha >= w[0].0 && alpha <= w[1].0)?;
    let (a0, r0) = &rows[k];
    let (a1, r1) = &rows[k + 1];
    let f = (alpha - a0) / (a1 - a0);
    let lerp = |a: f64, b: f64, low: bool| {
        let (a, b) = if a * b < 0.0 {
            if low {
                (a.min(0.0), b.min(0.0))
            } else {
                (a.max(0.0), b.max(0.0))
            }
        } else {
            (a, b)
        };
        a + (b - a) * f
    };
    Some(
        r0.iter()
            .zip(r1)
            .map(|(p, q)| Pair {
                lo: lerp(p.lo, q.lo, true),
                hi: lerp(p.hi, q.hi, false),
            })
            .collect(),
    )
}

/// The walls' cpe,10 of zones A–E for h/d (tab. 7.1, NA.2.26: linear
/// between the rows, h/d ≤ 0,25 as 0,25 and ≥ 5 as 5).
fn walls(t: &ParamTable, h_d: f64) -> Option<[f64; 5]> {
    let zones = ["A", "B", "C", "D", "E"];
    let p = at_pitch(t, &zones, h_d.clamp(0.0, 1e6))?;
    let mut out = [0.0; 5];
    for (o, z) in out.iter_mut().zip(p) {
        *o = z.lo;
    }
    Some(out)
}

/// The internal pressure coefficients (7.2.9).
pub const T_CPI: &str = "stat_wind_cpi";
/// A rectangular member's force coefficient cf,0 by d/b (fig. 7.23).
pub const T_CF_RECT: &str = "stat_wind_cf_rect";
/// A round member's force coefficient cf,0 (7.9.2).
pub const T_CF_ROUND: &str = "stat_wind_cf_round";

/// The net pressure coefficients on a piece of an exterior wall of `area`
/// m², the wind pressing it in and sucking it out: cpe with the internal
/// pressure of the other sign (no dominant face, 7.2.9(6)). A piece
/// between 1 and 10 m² takes cpe = cpe,1 − (cpe,1 − cpe,10)·log10 A
/// (7.2.1, fig. 7.2). `h_d`: h/d with the wind across the wall and along
/// it; `edge`: the piece reaches into zone A (e/5 from a corner, fig. 7.5).
pub fn wall_net(
    tables: &[ParamTable],
    area: f64,
    h_d: (f64, f64),
    edge: bool,
) -> Result<(f64, f64), String> {
    let missing = |id: &str| format!("{id} – doplní sa z normy (STN EN 1991-1-4)");
    let t = table(tables, T_CPE_WALLS).ok_or_else(|| missing(T_CPE_WALLS))?;
    let at = |zone: &str, h_d: f64, size: &str| {
        at_pitch_of(t, &[zone], h_d.max(0.0), size)
            .map(|p| p[0].lo)
            .ok_or_else(|| missing(T_CPE_WALLS))
    };
    let share = area.clamp(1.0, 10.0).log10();
    let cpe = |zone: &str, h_d: f64| -> Result<f64, String> {
        let ten = at(zone, h_d, "10")?;
        if share >= 1.0 {
            return Ok(ten);
        }
        let one = at(zone, h_d, "1")?;
        Ok(one - (one - ten) * share)
    };
    let ti = table(tables, T_CPI).ok_or_else(|| missing(T_CPI))?;
    let cpi = |key: &str| fireparams::number(ti.cell(key, "value")).ok_or_else(|| missing(T_CPI));
    let (plus, minus) = (cpi("no_dominant_plus")?, cpi("no_dominant_minus")?);
    let press = cpe("D", h_d.0)? - minus;
    // sucked out as a side wall or as the leeward one
    let side = cpe(if edge { "A" } else { "B" }, h_d.1)?;
    let lee = cpe("E", h_d.0)?;
    Ok((press, plus - side.min(lee)))
}

/// cf,0 of a rectangular member `b` m wide across the wind and `d` m deep
/// along it (7.6, fig. 7.23): straight lines between the table's points on
/// the figure's logarithmic axis of d/b.
pub fn member_cf(tables: &[ParamTable], b: f64, d: f64) -> Option<f64> {
    let t = table(tables, T_CF_RECT)?;
    let mut p: Vec<(f64, f64)> = t
        .rows
        .iter()
        .filter_map(|r| Some((num(t, r, "d_b")?, num(t, r, "cf0")?)))
        .collect();
    p.sort_by(|a, b| a.0.total_cmp(&b.0));
    let x = d / b.max(1e-6);
    let (first, last) = (p.first()?, p.last()?);
    if x < first.0 - 1e-9 || x > last.0 + 1e-9 {
        return None;
    }
    Some(
        p.windows(2)
            .find(|w| x <= w[1].0 + 1e-9)
            .map_or(first.1, |w| {
                w[0].1 + (w[1].1 - w[0].1) * (x / w[0].0).ln() / (w[1].0 / w[0].0).ln().max(1e-9)
            }),
    )
}

/// What a roof is to the wind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Form {
    Flat,
    Mono,
    Duo,
    Hip,
}

impl Form {
    pub fn of(r: &Roof) -> Form {
        match r.effective_shape() {
            RoofShape::Flat => Form::Flat,
            RoofShape::Shed => Form::Mono,
            RoofShape::Gable => Form::Duo,
            RoofShape::Hip => {
                if r.sloped_edges().len() == r.boundary.len() {
                    Form::Hip
                } else {
                    Form::Duo
                }
            }
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Form::Flat => "plochá strecha, tab. 7.2/NA",
            Form::Mono => "pultová strecha, tab. 7.3a/NA, 7.3b/NA",
            Form::Duo => "sedlová strecha, tab. 7.4a/NA, 7.4b/NA",
            Form::Hip => "valbová strecha, tab. 7.5/NA",
        }
    }
}

/// One wind direction on the roof: its frame and zone coefficients.
#[derive(Clone, Debug)]
struct Direction {
    /// Where the wind blows to, in plan.
    w: DVec2,
    /// Upwind edge of the roof (eaves) along `w`, and its extent across.
    x0: f64,
    y0: f64,
    y1: f64,
    /// Upwind edge of the walls along `w`.
    bx0: f64,
    /// e = min(b, 2h), m; the building's depth d along the wind.
    e: f64,
    d: f64,
    /// The table's zones, each one's pair, and the case group it is in.
    zones: Vec<&'static str>,
    pairs: Vec<Pair>,
    group: Vec<usize>,
    /// The walls' zones A–E.
    walls: [f64; 5],
    /// Index of the first case of this direction, and how many.
    first: usize,
    cases: usize,
    /// θ = 90° (duo, mono), or for a mono-pitch roof θ = 180°.
    theta: u16,
    /// Taken as a flat roof (tab. 7.2/NA): flat, or pitched under 5°.
    flat: bool,
}

/// The wind on one roof: per case an upright load on its plan.
#[derive(Clone, Debug)]
pub struct RoofWind {
    pub form: Form,
    /// Reference height ze, m above ±0,000, and qp(ze), kN/m².
    pub ze: f64,
    pub qp: f64,
    pub e_min: f64,
    /// The cases' names: "θ 0° → +x, FGH sanie / IJ tlak"…
    pub names: Vec<String>,
    dirs: Vec<Direction>,
    faces: Vec<RoofFace>,
    base: f64,
    boundary: Vec<DVec2>,
}

/// The highest point of a face's outline, relative to the roof's base.
fn face_top(f: &RoofFace) -> f64 {
    f.outline.iter().map(|p| f.z(*p)).fold(f64::MIN, f64::max)
}

fn face_low(f: &RoofFace) -> f64 {
    f.outline.iter().map(|p| f.z(*p)).fold(f64::MAX, f64::min)
}

fn seg_dist(p: DVec2, a: DVec2, b: DVec2) -> f64 {
    let d = b - a;
    let l2 = d.length_squared();
    if l2 < 1e-12 {
        return p.distance(a);
    }
    let t = ((p - a).dot(d) / l2).clamp(0.0, 1.0);
    p.distance(a + d * t)
}

impl RoofWind {
    /// The roof's wind: `qb` the basic velocity pressure (kN/m²), the
    /// terrain's z0, zmin and the factors; `base` its absolute base
    /// height. Err says which table is missing.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        r: &Roof,
        base: f64,
        tables: &[ParamTable],
        qb: f64,
        terrain: (f64, f64),
        z0_ii: f64,
        co: f64,
        kl: f64,
    ) -> Result<RoofWind, String> {
        let form = Form::of(r);
        let faces = r.faces();
        let eave = r.eave_outline();
        let n = r.boundary.len();
        if n < 3 || faces.is_empty() {
            return Err("strecha bez plôch".into());
        }
        let top = faces.iter().map(face_top).fold(f64::MIN, f64::max).max(0.0);
        // ze = h, the top of the roof above the ground (±0,000)
        let ze = (base + top).max(0.1);
        let qp = qp(qb, ze, terrain.0, terrain.1, z0_ii, co, kl);
        let u = (r.boundary[(r.edge + 1) % n] - r.boundary[r.edge % n]).normalize_or_zero();
        if u.length_squared() < 0.5 {
            return Err("strecha bez hrany".into());
        }
        let tw = table(tables, T_CPE_WALLS).ok_or(T_CPE_WALLS)?;
        let pitch_of = |f: &RoofFace| f.g.length().atan().to_degrees();
        let mut dirs = vec![];
        let mut names = vec![];
        let mut e_min = f64::MAX;
        for k in 0..4 {
            let w = match k {
                0 => u,
                1 => u.perp(),
                2 => -u,
                _ => -u.perp(),
            };
            let v = w.perp();
            let ext = |pts: &[DVec2], a: DVec2| {
                pts.iter()
                    .map(|p| p.dot(a))
                    .fold((f64::MAX, f64::MIN), |(lo, hi), x| (lo.min(x), hi.max(x)))
            };
            let (x0, _) = ext(&eave, w);
            let (y0, y1) = ext(&eave, v);
            let (bx0, bx1) = ext(&r.boundary, w);
            let (by0, by1) = ext(&r.boundary, v);
            let (d, b) = (bx1 - bx0, by1 - by0);
            let e = b.min(2.0 * ze);
            e_min = e_min.min(e);
            let walls = walls(tw, ze / d.max(0.1)).ok_or(T_CPE_WALLS)?;
            // the windward faces' pitch (tab. 7.5 pozn. 3)
            let windward = faces
                .iter()
                .filter(|f| f.g.length() > 1e-6 && (-f.g.normalize()).dot(w) < -0.7)
                .map(pitch_of)
                .fold(None, |a: Option<f64>, x| Some(a.map_or(x, |a| a.max(x))));
            let main = faces.iter().map(pitch_of).fold(0.0_f64, f64::max);
            let across = w.dot(u).abs() < 0.5; // wind square to the ridge
            let (id, zones, group, alpha, theta): (&str, Vec<&'static str>, Vec<usize>, f64, u16) =
                match form {
                    _ if main < 5.0 => (T_CPE_FLAT, vec!["F", "G", "H", "I"], vec![0; 4], 0.0, 0),
                    Form::Flat => (T_CPE_FLAT, vec!["F", "G", "H", "I"], vec![0; 4], 0.0, 0),
                    Form::Duo if across => (
                        T_CPE_DUO0,
                        vec!["F", "G", "H", "I", "J"],
                        vec![0, 0, 0, 1, 1],
                        windward.unwrap_or(main),
                        0,
                    ),
                    Form::Duo => (T_CPE_DUO90, vec!["F", "G", "H", "I"], vec![0; 4], main, 90),
                    Form::Mono => {
                        let c = faces
                            .iter()
                            .filter(|f| f.g.length() > 1e-6)
                            .map(|f| (-f.g.normalize()).dot(w))
                            .next()
                            .unwrap_or(0.0);
                        if c < -0.5 {
                            (T_CPE_MONO0, vec!["F", "G", "H"], vec![0; 3], main, 0)
                        } else if c > 0.5 {
                            (T_CPE_MONO180, vec!["F", "G", "H"], vec![0; 3], main, 180)
                        } else {
                            (
                                T_CPE_MONO90,
                                vec!["Fup", "Flow", "G", "H", "I"],
                                vec![0; 5],
                                main,
                                90,
                            )
                        }
                    }
                    Form::Hip => (
                        T_CPE_HIP,
                        vec!["F", "G", "H", "I", "J", "K", "L", "M", "N"],
                        vec![0; 9],
                        windward.unwrap_or(main),
                        if across { 0 } else { 90 },
                    ),
                };
            let t = table(tables, id).ok_or(id)?;
            let key = if id == T_CPE_FLAT { -1.0 } else { alpha };
            let pairs = if id == T_CPE_FLAT {
                // sharp eaves (ostré odkvapy)
                let row = t.rows.iter().find(|r| r[0] == "sharp").ok_or(id)?;
                zones
                    .iter()
                    .map(|z| {
                        let a = num(t, row, &format!("{z}10"))?;
                        let b = num(t, row, &format!("{z}10b")).unwrap_or(a);
                        Some(Pair {
                            lo: a.min(b),
                            hi: a.max(b),
                        })
                    })
                    .collect::<Option<Vec<_>>>()
                    .ok_or(id)?
            } else {
                at_pitch(t, &zones, key).ok_or(id)?
            };
            // the cases: each group of zones suction or pressure in turn,
            // only where some zone of the group has two values
            let groups = group.iter().max().map_or(1, |m| m + 1);
            let two: Vec<bool> = (0..groups)
                .map(|g| {
                    pairs
                        .iter()
                        .zip(&group)
                        .any(|(p, &gi)| gi == g && (p.hi - p.lo).abs() > 1e-9)
                })
                .collect();
            let count: usize = two.iter().map(|&t| if t { 2 } else { 1 }).product();
            let first = names.len();
            let arrow = ["+u", "+v", "−u", "−v"][k];
            for c in 0..count {
                let mut bits = c;
                let mut parts = vec![];
                for (g, &both) in two.iter().enumerate() {
                    if both {
                        let hi = bits % 2 == 1;
                        bits /= 2;
                        let zs: String = zones
                            .iter()
                            .zip(&group)
                            .filter(|(_, &gi)| gi == g)
                            .map(|(z, _)| *z)
                            .collect::<Vec<_>>()
                            .join("");
                        parts.push(format!("{zs} {}", if hi { "tlak" } else { "sanie" }));
                    }
                }
                names.push(format!(
                    "vietor {arrow} (θ = {theta}°){}{}",
                    if parts.is_empty() { "" } else { ", " },
                    parts.join(" / ")
                ));
            }
            dirs.push(Direction {
                w,
                x0,
                y0,
                y1,
                bx0,
                e,
                d,
                zones,
                pairs,
                group,
                walls,
                first,
                cases: count,
                theta,
                flat: id == T_CPE_FLAT,
            });
        }
        if names.len() > CASES {
            return Err("priveľa prípadov vetra".into());
        }
        Ok(RoofWind {
            form,
            ze,
            qp,
            e_min,
            names,
            dirs,
            faces,
            base,
            boundary: r.boundary.clone(),
        })
    }

    /// The zone of plan point `p` on face `f` for direction `d`.
    fn zone(&self, d: &Direction, f: &RoofFace, p: DVec2) -> &'static str {
        let x = p.dot(d.w) - d.x0;
        let y = p.dot(d.w.perp());
        let yb = (y - d.y0).min(d.y1 - y);
        let e = d.e;
        let slope = f.g.length();
        let c = if slope > 1e-6 {
            (-f.g / slope).dot(d.w)
        } else {
            0.0
        };
        let eave_strip = |far: &'static str| {
            if x < e / 10.0 {
                if yb < e / 4.0 {
                    "F"
                } else {
                    "G"
                }
            } else {
                far
            }
        };
        // plan distance down the face from its top
        let from_top = || {
            if slope > 1e-6 {
                (face_top(f) - f.z(p)) / slope
            } else {
                f64::MAX
            }
        };
        match (self.form, d.theta) {
            _ if d.flat => {
                if x < e / 10.0 {
                    eave_strip("H")
                } else if x < e / 2.0 {
                    "H"
                } else {
                    "I"
                }
            }
            (Form::Duo, 0) => {
                if c < 0.0 {
                    eave_strip("H")
                } else if from_top() < e / 10.0 {
                    "J"
                } else {
                    "I"
                }
            }
            (Form::Duo, _) => {
                if x < e / 10.0 {
                    eave_strip("H")
                } else if x < e / 2.0 {
                    "H"
                } else {
                    "I"
                }
            }
            (Form::Mono, 90) => {
                if x < e / 10.0 {
                    if yb < e / 4.0 {
                        let mid = (face_top(f) + face_low(f)) / 2.0;
                        if f.z(p) > mid {
                            "Fup"
                        } else {
                            "Flow"
                        }
                    } else {
                        "G"
                    }
                } else if x < e / 2.0 {
                    "H"
                } else {
                    "I"
                }
            }
            (Form::Mono, _) => eave_strip("H"),
            (Form::Hip, _) => {
                // its outline's edges: eaves at the bottom, the ridge at the
                // top, the hips between
                let low = face_low(f);
                let top = face_top(f);
                let n = f.outline.len();
                let mut hips = vec![];
                let mut ridge = vec![];
                for i in 0..n {
                    let (a, b) = (f.outline[i], f.outline[(i + 1) % n]);
                    let (za, zb) = (f.z(a), f.z(b));
                    if (za - low).abs() < 0.02 && (zb - low).abs() < 0.02 {
                        continue;
                    }
                    if (za - top).abs() < 0.02 && (zb - top).abs() < 0.02 {
                        ridge.push((a, b));
                    } else {
                        hips.push((a, b));
                    }
                }
                let near = |edges: &[(DVec2, DVec2)]| {
                    edges
                        .iter()
                        .map(|(a, b)| seg_dist(p, *a, *b))
                        .fold(f64::MAX, f64::min)
                };
                if c < -0.7 {
                    eave_strip("H")
                } else if c > 0.7 {
                    if near(&hips) < e / 10.0 {
                        "J"
                    } else if near(&ridge) < e / 10.0 {
                        "K"
                    } else {
                        "I"
                    }
                } else {
                    // a side face: the hip on the wind's side
                    let windward = hips.iter().min_by(|a, b| {
                        ((a.0 + a.1) / 2.0)
                            .dot(d.w)
                            .total_cmp(&((b.0 + b.1) / 2.0).dot(d.w))
                    });
                    if windward.is_some_and(|h| seg_dist(p, h.0, h.1) < e / 10.0) {
                        "L"
                    } else if x < e / 2.0 {
                        "M"
                    } else {
                        "N"
                    }
                }
            }
            (Form::Flat, _) => "I",
        }
    }

    /// The wall under an overhang at `p` (outside the wall plate): its
    /// cpe,10 by zone A–E.
    fn wall_under(&self, d: &Direction, p: DVec2) -> f64 {
        let n = self.boundary.len();
        let (i, _) = (0..n)
            .map(|i| (i, seg_dist(p, self.boundary[i], self.boundary[(i + 1) % n])))
            .fold((0, f64::MAX), |a, b| if b.1 < a.1 { b } else { a });
        let (a, b) = (self.boundary[i], self.boundary[(i + 1) % n]);
        // counter-clockwise boundary: the outward normal is to the right
        let out = -(b - a).normalize_or_zero().perp();
        let c = out.dot(d.w);
        if c < -0.7 {
            d.walls[3] // D, windward
        } else if c > 0.7 {
            d.walls[4] // E, leeward
        } else {
            let x = p.dot(d.w) - d.bx0;
            if x < d.e / 5.0 {
                d.walls[0]
            } else if x < d.e || d.e >= d.d {
                d.walls[1]
            } else {
                d.walls[2]
            }
        }
    }

    /// The upright wind load at plan point `p` per case, kN/m² of plan,
    /// downward positive: qp·(cpe on top − cpe under an overhang). The
    /// roof's slope cancels: the pressure square to the slope over the
    /// slope's area has the same upright part as over the plan.
    pub fn at(&self, p: DVec2) -> [f64; CASES] {
        let mut out = [0.0; CASES];
        let Some(f) = self
            .faces
            .iter()
            .find(|f| polygon::contains(&f.outline, p))
            .or_else(|| {
                self.faces.iter().min_by(|a, b| {
                    let c = |f: &RoofFace| {
                        f.outline
                            .iter()
                            .map(|q| q.distance(p))
                            .fold(f64::MAX, f64::min)
                    };
                    c(a).total_cmp(&c(b))
                })
            })
        else {
            return out;
        };
        let overhang = !polygon::contains(&self.boundary, p);
        for d in &self.dirs {
            let z = self.zone(d, f, p);
            let Some(k) = d.zones.iter().position(|q| *q == z) else {
                continue;
            };
            let under = if overhang { self.wall_under(d, p) } else { 0.0 };
            let pair = d.pairs[k];
            let g = d.group[k];
            for c in 0..d.cases {
                // which way this case takes the zone's group
                let mut bits = c;
                let mut hi = false;
                let groups = d.group.iter().max().map_or(1, |m| m + 1);
                for gi in 0..groups {
                    let two = d
                        .pairs
                        .iter()
                        .zip(&d.group)
                        .any(|(p, &x)| x == gi && (p.hi - p.lo).abs() > 1e-9);
                    if two {
                        if gi == g {
                            hi = bits % 2 == 1;
                        }
                        bits /= 2;
                    }
                }
                let cpe = if hi { pair.hi } else { pair.lo };
                out[d.first + c] = self.qp * (cpe - under);
            }
        }
        out
    }

    /// The roof's base, absolute m.
    pub fn base(&self) -> f64 {
        self.base
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn qp_follows_4_8() {
        // by hand: z0 0,05, z 10 m: ln 200 = 5,2983, kr 0,19, cr 1,00668,
        // Iv 0,18874 → ce = 2,32118 · 1,01341 = 2,35231
        let q = qp(0.5, 10.0, 0.05, 2.0, 0.05, 1.0, 1.0);
        assert!((q - 0.5 * 2.35231).abs() < 1e-4, "{q}");
        // below zmin as at zmin
        assert_eq!(
            qp(0.5, 1.0, 0.05, 2.0, 0.05, 1.0, 1.0),
            qp(0.5, 2.0, 0.05, 2.0, 0.05, 1.0, 1.0)
        );
    }

    /// Made-up coefficients (not the norm's): the rules only.
    #[test]
    fn a_walls_net_pressure_and_a_members_force_coefficient() {
        let mut t = fireparams::parse(
            "#table stat_wind_cpe_walls\n#columns key\talpha\tA10\tA1\tB10\tB1\tD10\tD1\tE10\tE1\n\
a1\t1\t-3,0\t-4,0\t-2,0\t-2,5\t1,0\t1,5\t-1,0\t-1,0\n\
a2\t2\t-3,0\t-4,0\t-2,0\t-2,5\t2,0\t2,5\t-1,0\t-1,0\n",
        );
        // the internal pressure is missing: named, not guessed
        assert!(wall_net(&t, 12.0, (1.5, 1.5), true)
            .unwrap_err()
            .contains(T_CPI));
        t.extend(fireparams::parse(
            "#table stat_wind_cpi\n#columns key\tvalue\nno_dominant_plus\t0,4\nno_dominant_minus\t-0,6\n",
        ));
        let near = |a: (f64, f64), b: (f64, f64)| {
            assert!(
                (a.0 - b.0).abs() < 1e-9 && (a.1 - b.1).abs() < 1e-9,
                "{a:?}"
            )
        };
        near(wall_net(&t, 12.0, (1.5, 1.5), true).unwrap(), (2.1, 3.4));
        near(wall_net(&t, 12.0, (1.5, 1.5), false).unwrap(), (2.1, 2.4));
        // up to 1 m²: cpe,1; between, by the logarithm of the area
        near(wall_net(&t, 0.8, (1.0, 1.0), true).unwrap(), (2.1, 4.4));
        let half = 10f64.sqrt();
        near(wall_net(&t, half, (1.0, 1.0), true).unwrap(), (1.85, 3.9));
        assert_eq!(member_cf(&t, 0.4, 0.4), None);
        t.extend(fireparams::parse(
            "#table stat_wind_cf_rect\n#columns key\td_b\tcf0\na\t0,5\t3,0\nb\t2,0\t2,0\n",
        ));
        assert!((member_cf(&t, 0.4, 0.4).unwrap() - 2.5).abs() < 1e-9);
        assert_eq!(member_cf(&t, 0.1, 0.4), None);
    }

    /// Made-up coefficients (not the norm's): the rules only.
    fn rows() -> ParamTable {
        let text = "#table t\n#columns key\talpha\tF10\tF1\tF10b\tF1b\tG10\tG1\tG10b\tG1b\tI10\tI1\tI10b\tI1b\ttext\n\
a10\t10\t-2,0\t\t0,4\t\t-0,5\t\t\t\t-1,0\t\t0,0\t\t\n\
a20\t20\t-1,0\t\t0,8\t\t-0,5\t\t\t\t-0,6\t\t0,0\t\t\n\
a30\t30\t-0,0\t\t1,0\t\t-0,5\t\t\t\t-0,2\t\t0,0\t\t\n\
a40\t40\t1,2\t\t\t\t0,5\t\t\t\t-0,8\t\t\t\t\n";
        fireparams::parse(text).remove(0)
    }

    #[test]
    fn pitch_rows_interpolate_each_case_on_its_own() {
        let t = rows();
        let z = ["F", "G", "I"];
        let p = at_pitch(&t, &z, 15.0).unwrap();
        assert!((p[0].lo - -1.5).abs() < 1e-9, "{:?}", p[0]);
        assert!((p[0].hi - 0.6).abs() < 1e-9, "{:?}", p[0]);
        let p = at_pitch(&t, &z, 35.0).unwrap();
        // zeros take part in the interpolation
        assert!((p[0].lo - 0.6).abs() < 1e-9, "{:?}", p[0]);
        assert!((p[0].hi - 1.1).abs() < 1e-9, "{:?}", p[0]);
        assert!((p[2].hi - -0.4).abs() < 1e-9, "{:?}", p[2]);
        assert!((p[2].lo - -0.5).abs() < 1e-9, "{:?}", p[2]);
        // a value of the other sign counts as 0
        assert!((p[1].lo - -0.25).abs() < 1e-9, "{:?}", p[1]);
        assert!((p[1].hi - 0.25).abs() < 1e-9, "{:?}", p[1]);
        // past the last row: the last; under the first: the first
        assert_eq!(at_pitch(&t, &z, 80.0).unwrap()[0].lo, 1.2);
        assert_eq!(at_pitch(&t, &z, 5.0).unwrap()[0].lo, -2.0);
    }
}
