//! Wind on an open shelter by STN EN 1991-1-4 (+ NA): the roof as a
//! free-standing canopy (7.3, tab. 7.6, the resultant at d/4 of fig.
//! 7.16), the walls as plane lattices (7.11, fig. 7.33 for members with
//! flat sides, fig. 7.35 for round wires of a mesh) and friction (7.5,
//! tab. 7.10).
//!
//! The values come from the project's norm tables (private, user
//! licensed): nothing here is a norm value.

use crate::statics::value;
use creabim_core::fireparams::{self, ParamTable};

/// Tab. 7.6: mono-pitch canopies, cf and cp,net by the pitch.
pub const T_CANOPY_MONO: &str = "stat_wind_canopy_mono";
/// Fig. 7.33: cf,0 of a plane lattice of members with flat sides by φ.
pub const T_LATTICE_FLAT: &str = "stat_wind_lattice_flat";
/// Fig. 7.35 (plane): cf,0 of a plane lattice of round members by φ.
pub const T_LATTICE_ROUND: &str = "stat_wind_lattice_round";
/// Tab. 7.10: friction coefficients.
pub const T_FRICTION: &str = "stat_wind_friction";
/// Tab. 7.9: free-standing walls (kept for solid infill, not used yet).
pub const T_FREEWALL: &str = "stat_wind_freewall";

pub const TABLES: [&str; 5] = [
    T_CANOPY_MONO,
    T_LATTICE_FLAT,
    T_LATTICE_ROUND,
    T_FRICTION,
    T_FREEWALL,
];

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
            T_CANOPY_MONO,
            "STN EN 1991-1-4, 7.3, tab. 7.6",
            &[
                "key", "alpha", "cf_max", "A_max", "B_max", "C_max", "cf_min0", "A_min0", "B_min0",
                "C_min0", "cf_min1", "A_min1", "B_min1", "C_min1", "text",
            ],
            &["a0", "a5", "a10", "a15", "a20", "a25", "a30"],
        ),
        mk(
            T_LATTICE_FLAT,
            "STN EN 1991-1-4, 7.11, obr. 7.33",
            &["key", "phi", "cf0", "text"],
            &["p0", "p022", "p090", "p1"],
        ),
        mk(
            T_LATTICE_ROUND,
            "STN EN 1991-1-4, 7.11, obr. 7.35",
            &["key", "phi", "cf0", "text"],
            &["p02", "p03", "p04", "p05", "p06"],
        ),
        mk(
            T_FRICTION,
            "STN EN 1991-1-4, 7.5, tab. 7.10",
            &["key", "value", "text"],
            &["smooth", "rough", "very_rough"],
        ),
        mk(
            T_FREEWALL,
            "STN EN 1991-1-4, 7.4.1, tab. 7.9",
            &["key", "lh", "A", "B", "C", "D", "text"],
            &["l3", "l5", "l10", "corner", "phi08"],
        ),
    ]
}

/// The rows of table `id` as (x, y) of two columns, sorted by x; rows
/// with an empty cell left out.
fn points(tables: &[ParamTable], id: &str, x: &str, y: &str) -> Vec<(f64, f64)> {
    let Some(t) = tables.iter().find(|t| t.id == id) else {
        return vec![];
    };
    let (Some(ix), Some(iy)) = (t.column(x), t.column(y)) else {
        return vec![];
    };
    let mut p: Vec<(f64, f64)> = t
        .rows
        .iter()
        .filter_map(|r| {
            Some((
                fireparams::number(r.get(ix)?)?,
                fireparams::number(r.get(iy)?)?,
            ))
        })
        .collect();
    p.sort_by(|a, b| a.0.total_cmp(&b.0));
    p
}

/// Linear between the points, the end value past either end.
fn interpolate(p: &[(f64, f64)], x: f64) -> Option<f64> {
    let (first, last) = (p.first()?, p.last()?);
    if x <= first.0 {
        return Some(first.1);
    }
    if x >= last.0 {
        return Some(last.1);
    }
    let i = p.windows(2).position(|w| x >= w[0].0 && x <= w[1].0)?;
    let (a, b) = (p[i], p[i + 1]);
    let t = if b.0 > a.0 {
        (x - a.0) / (b.0 - a.0)
    } else {
        0.0
    };
    Some(a.1 + t * (b.1 - a.1))
}

fn missing(id: &str) -> String {
    format!("{id} – doplní sa z normy (STN EN 1991-1-4)")
}

/// A canopy's overall force coefficients: the largest downward, the
/// largest upward at the blockage φ (linear between φ = 0 and φ = 1,
/// 7.3(3)).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CanopyCf {
    pub alpha: f64,
    pub phi: f64,
    pub cf_max: f64,
    pub cf_min: f64,
}

/// Tab. 7.6 at the pitch `alpha`, °, and the blockage `phi` (0–1).
pub fn canopy_cf(tables: &[ParamTable], alpha: f64, phi: f64) -> Result<CanopyCf, String> {
    let a = alpha.abs();
    let col = |c: &str| {
        let p = points(tables, T_CANOPY_MONO, "alpha", c);
        if p.len() < 2 {
            return Err(missing(T_CANOPY_MONO));
        }
        let max = p.last().map_or(0.0, |l| l.0);
        if a > max + 1e-9 {
            return Err(format!(
                "sklon prístrešku {a:.1}° je mimo tab. 7.6 (do {max:.0}°)"
            ));
        }
        interpolate(&p, a).ok_or_else(|| missing(T_CANOPY_MONO))
    };
    let phi = phi.clamp(0.0, 1.0);
    let (max, m0, m1) = (col("cf_max")?, col("cf_min0")?, col("cf_min1")?);
    Ok(CanopyCf {
        alpha: a,
        phi,
        cf_max: max,
        cf_min: m0 + phi * (m1 - m0),
    })
}

/// cf,0 of a plane lattice (fig. 7.33 flat-sided members, fig. 7.35
/// round ones) at the solidity `phi`.
pub fn lattice_cf0(tables: &[ParamTable], round: bool, phi: f64) -> Result<f64, String> {
    let id = if round {
        T_LATTICE_ROUND
    } else {
        T_LATTICE_FLAT
    };
    let p = points(tables, id, "phi", "cf0");
    if p.len() < 2 {
        return Err(missing(id));
    }
    interpolate(&p, phi).ok_or_else(|| missing(id))
}

/// Tab. 7.10's friction coefficient of a surface (`smooth`, `rough`,
/// `very_rough`).
pub fn friction(tables: &[ParamTable], key: &str) -> Result<f64, String> {
    value(tables, T_FRICTION, key, "value").ok_or_else(|| missing(T_FRICTION))
}

/// The solidity of a square mesh, pitch `a` and wire `d` (any unit):
/// the wires' area over the whole, 1 − ((a − d)/a)².
pub fn mesh_solidity(a: f64, d: f64) -> f64 {
    if a <= 0.0 || d <= 0.0 {
        return 0.0;
    }
    let open = ((a - d) / a).clamp(0.0, 1.0);
    1.0 - open * open
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tables() -> Vec<ParamTable> {
        // made-up numbers, only to exercise the interpolation
        let mut t = templates();
        let set = |t: &mut Vec<ParamTable>, id: &str, rows: &[(&str, &[&str])]| {
            let tb = t.iter_mut().find(|x| x.id == id).unwrap();
            for (k, v) in rows {
                let r = tb.rows.iter_mut().find(|r| r[0] == *k).unwrap();
                for (i, s) in v.iter().enumerate() {
                    r[i + 1] = s.to_string();
                }
            }
        };
        set(
            &mut t,
            T_CANOPY_MONO,
            &[
                ("a0", &["0", "1", "", "", "", "-1", "", "", "", "-2"]),
                ("a10", &["10", "2", "", "", "", "-2", "", "", "", "-4"]),
            ],
        );
        set(
            &mut t,
            T_LATTICE_FLAT,
            &[("p0", &["0", "2"]), ("p1", &["1", "1"])],
        );
        t
    }

    #[test]
    fn interpolates_by_pitch_and_blockage() {
        let t = tables();
        let c = canopy_cf(&t, 5.0, 0.5).unwrap();
        assert!((c.cf_max - 1.5).abs() < 1e-9);
        // φ 0: −1,5, φ 1: −3,0 → φ 0,5: −2,25
        assert!((c.cf_min + 2.25).abs() < 1e-9);
        assert!(canopy_cf(&t, 15.0, 0.0).is_err());
        assert!((lattice_cf0(&t, false, 0.25).unwrap() - 1.75).abs() < 1e-9);
        assert!(lattice_cf0(&t, true, 0.25).is_err());
    }

    #[test]
    fn a_30_3_mesh_is_a_fifth_solid() {
        assert!((mesh_solidity(30.0, 3.0) - 0.19).abs() < 1e-9);
    }
}
