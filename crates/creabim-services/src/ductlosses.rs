//! Local losses of ventilation ducts: Δp = ζ · ρ · v² / 2, ζ as REMAK's
//! calculator "Tlaková ztráta místními odpory" gives it (www.qpro.cz
//! ServiceRM, linked from remak.eu; George 2026-12-04: "držal by som sa
//! REMAK"). The calculator is worked on REMAK's server and publishes no
//! formula, so its ζ were read off it for every size and angle, which
//! showed a bend's ζ to be a product of a part for its size at R = D,
//! one for R/D and one for its angle (checked at Ø100, 400 and 630).
//! A Spiro bend is a pressed one with R ≈ 1·D up to Ø250 (Lindab BU,
//! datasheet 2020-06-16), a segment bend beyond (Lindab BFU).
//! Tees and reducers: REMAK's ζ hang on the ratios of flows and areas
//! and the angle and its calculator publishes no formula, so they were
//! read off it over a grid (George 2026-12-15, data/vzt-zeta-odbocky.tsv
//! and data/vzt-zeta-prechody.tsv, also in the project files) and are
//! interpolated in it; the grid's ζ do not hang on the size or the
//! velocity (checked at Ø200 and Ø400, and at twice the flow).

/// Air density REMAK's local losses go with, kg/m³.
pub const RHO: f64 = 1.2;

/// How a round bend is made.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum BendKind {
    /// Pressed up to Ø250 (Lindab BU), segment beyond (Lindab BFU).
    #[default]
    Spiro,
    /// REMAK "Oblouk kruhový hladký".
    Smooth,
    /// REMAK "Oblouk kruhový segmentový".
    Segment,
    /// REMAK "Koleno kruhové": a sharp elbow, R does not count.
    Elbow,
}

impl BendKind {
    pub const ALL: [BendKind; 4] = [Self::Spiro, Self::Smooth, Self::Segment, Self::Elbow];
    pub fn name(self) -> &'static str {
        match self {
            Self::Spiro => "Spiro bends (pressed up to Ø250, segment beyond)",
            Self::Smooth => "smooth bends",
            Self::Segment => "segment bends",
            Self::Elbow => "sharp elbows",
        }
    }
}

/// ζ of a 90° bend with R = D by its diameter, mm: smooth, segment.
const BY_SIZE: [(f64, f64, f64); 10] = [
    (80.0, 0.219, 0.334),
    (100.0, 0.214, 0.320),
    (125.0, 0.210, 0.308),
    (160.0, 0.205, 0.296),
    (200.0, 0.202, 0.286),
    (250.0, 0.199, 0.277),
    (315.0, 0.196, 0.269),
    (400.0, 0.193, 0.262),
    (500.0, 0.191, 0.256),
    (630.0, 0.189, 0.250),
];

/// ζ of a 90° bend Ø160 by R/D: smooth, segment.
const BY_RADIUS: [(f64, f64, f64); 6] = [
    (0.5, 1.28, 1.84),
    (0.75, 0.268, 0.386),
    (1.0, 0.205, 0.296),
    (1.5, 0.174, 0.250),
    (2.0, 0.163, 0.236),
    (3.0, 0.155, 0.224),
];

/// A bend's ζ against a 90° one's, by its angle in degrees.
const BY_ANGLE: [(f64, f64); 9] = [
    (0.0, 0.0),
    (15.0, 0.295),
    (30.0, 0.492),
    (45.0, 0.648),
    (60.0, 0.779),
    (75.0, 0.897),
    (90.0, 1.0),
    (120.0, 1.184),
    (180.0, 1.486),
];

/// A sharp round elbow's ζ at 90°, whatever its size.
const ELBOW_90: f64 = 1.18;

/// Linear between the points, held at the ends.
fn between(points: &[(f64, f64)], x: f64) -> f64 {
    if x <= points[0].0 {
        return points[0].1;
    }
    for w in points.windows(2) {
        if x <= w[1].0 {
            let (a, b) = (w[0], w[1]);
            return a.1 + (b.1 - a.1) * (x - a.0) / (b.0 - a.0);
        }
    }
    points[points.len() - 1].1
}

/// ζ of a round bend `d_mm` across, its radius `r_d` diameters, turning
/// `angle` degrees.
pub fn bend(kind: BendKind, d_mm: f64, r_d: f64, angle: f64) -> f64 {
    let a = between(&BY_ANGLE, angle.abs());
    let kind = match kind {
        BendKind::Spiro if d_mm <= 250.0 => BendKind::Smooth,
        BendKind::Spiro => BendKind::Segment,
        k => k,
    };
    let pick = |rows: &[(f64, f64, f64)], seg: bool| -> Vec<(f64, f64)> {
        rows.iter()
            .map(|r| (r.0, if seg { r.2 } else { r.1 }))
            .collect()
    };
    match kind {
        BendKind::Elbow => ELBOW_90 * a,
        k => {
            let seg = k == BendKind::Segment;
            let size = between(&pick(&BY_SIZE, seg), d_mm);
            let radius = pick(&BY_RADIUS, seg);
            size * between(&radius, r_d) / between(&radius, 1.0) * a
        }
    }
}

/// ζ of a damper or other part on a duct by its kind's code, `d_mm` its
/// (equivalent) diameter; none when REMAK gives none for it.
pub fn part(code: &str, d_mm: f64) -> Option<f64> {
    match code {
        // "Regulační klapka v potrubí - otevřená"
        "klapkaReg" => Some(0.25),
        // "Protipožární klapka", by its size
        "klapkaPoz" => Some(between(
            &[
                (100.0, 2.43),
                (125.0, 1.96),
                (160.0, 1.55),
                (200.0, 1.25),
                (250.0, 1.01),
                (315.0, 0.817),
                (400.0, 0.657),
                (500.0, 0.539),
                (630.0, 0.441),
            ],
            d_mm,
        )),
        // "Výfuková hlavice kruhová"
        "vyfukVzt" => Some(2.4),
        _ => None,
    }
}

/// A tee's kind, as REMAK's calculator has them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TeeKind {
    /// "Odbočka": the main runs straight on, the branch leaves at an angle.
    Branch,
    /// "Rozbočka": the flow splits, neither way runs straight on.
    Split,
}

/// One row of the tee grid: kind, supply (dividing) or not (combining),
/// angle, x = Q2/Q0, a = D2/D0, b = D1/D0, ζ1 (straight) and ζ2 (branch),
/// each to its own velocity.
type TeeRow = (TeeKind, bool, f64, f64, f64, f64, f64, f64);

fn tee_grid() -> &'static [TeeRow] {
    static G: std::sync::OnceLock<Vec<TeeRow>> = std::sync::OnceLock::new();
    G.get_or_init(|| {
        include_str!("../data/vzt-zeta-odbocky.tsv")
            .lines()
            .filter(|l| !l.starts_with('#') && !l.starts_with("typ"))
            .filter_map(|l| {
                let c: Vec<&str> = l.split('\t').collect();
                let n = |i: usize| c.get(i)?.trim().parse::<f64>().ok();
                Some((
                    if c.first()? == &"R" {
                        TeeKind::Split
                    } else {
                        TeeKind::Branch
                    },
                    c.get(1)? == &"P",
                    n(2)?,
                    n(3)?,
                    n(4)?,
                    n(5)?,
                    n(6)?,
                    n(7)?,
                ))
            })
            .collect()
    })
}

/// The grid's steps.
const TEE_X: [f64; 9] = [0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8, 0.9];
const TEE_A: [f64; 5] = [0.4, 0.5, 0.63, 0.8, 1.0];
const TEE_B: [f64; 4] = [0.5, 0.63, 0.8, 1.0];

/// Where `v` falls between the steps: the lower step's index and the
/// weight of the upper one (held at the ends).
fn bracket(steps: &[f64], v: f64) -> (usize, f64) {
    if v <= steps[0] {
        return (0, 0.0);
    }
    for i in 0..steps.len() - 1 {
        if v <= steps[i + 1] {
            return (i, (v - steps[i]) / (steps[i + 1] - steps[i]));
        }
    }
    (steps.len() - 2, 1.0)
}

/// A tee's ζ, both to the velocity of the combined flow (in the main
/// before a dividing tee, after a combining one): (the straight way, the
/// branch). `x` is the branch's share of the flow, `a` and `b` the
/// branch's and the straight way's diameter over the main's, `angle` the
/// branch's in degrees (45 to 90; a split is read at 90°). The grid's ζ
/// are each to its own way's velocity: they are turned to the main's
/// and interpolated so, which keeps a tiny flow's ζ finite; outside the
/// grid they are held at its edge.
pub fn tee(kind: TeeKind, supply: bool, angle: f64, x: f64, a: f64, b: f64) -> (f64, f64) {
    let g = tee_grid();
    let angles: &[f64] = match kind {
        TeeKind::Branch => &[45.0, 90.0],
        TeeKind::Split => &[90.0],
    };
    let at = |al: f64, xi: usize, ai: usize, bi: usize| -> (f64, f64) {
        let (x, a, b) = (TEE_X[xi], TEE_A[ai], TEE_B[bi]);
        g.iter()
            .find(|r| {
                r.0 == kind
                    && r.1 == supply
                    && r.2 == al
                    && (r.3 - x).abs() < 1e-9
                    && (r.4 - a).abs() < 1e-9
                    && (r.5 - b).abs() < 1e-9
            })
            // to the main's velocity: v1/v0 = (1 − x)/b², v2/v0 = x/a²
            .map_or((0.0, 0.0), |r| {
                let k1 = (1.0 - x) / (b * b);
                let k2 = x / (a * a);
                (r.6 * k1 * k1, r.7 * k2 * k2)
            })
    };
    let (xi, xw) = bracket(&TEE_X, x);
    let (ai, aw) = bracket(&TEE_A, a);
    let (bi, bw) = bracket(&TEE_B, b);
    let one = |al: f64| -> (f64, f64) {
        let mut out = (0.0, 0.0);
        for (dx, wx) in [(0, 1.0 - xw), (1, xw)] {
            for (da, wa) in [(0, 1.0 - aw), (1, aw)] {
                for (db, wb) in [(0, 1.0 - bw), (1, bw)] {
                    let w = wx * wa * wb;
                    if w == 0.0 {
                        continue;
                    }
                    let z = at(al, xi + dx, ai + da, bi + db);
                    out.0 += w * z.0;
                    out.1 += w * z.1;
                }
            }
        }
        out
    };
    if angles.len() == 1 {
        return one(angles[0]);
    }
    let w = ((angle.abs() - 45.0) / 45.0).clamp(0.0, 1.0);
    let (lo, hi) = (one(45.0), one(90.0));
    (lo.0 + (hi.0 - lo.0) * w, lo.1 + (hi.1 - lo.1) * w)
}

/// A reducer's ζ, to the velocity in its smaller end: from `d_from` to
/// `d_to` mm along the flow, `length_mm` long (0: as a sudden change, the
/// grid's shortest, which loses the most). REMAK's "přechod", symmetric.
pub fn reducer(d_from: f64, d_to: f64, length_mm: f64) -> f64 {
    static G: std::sync::OnceLock<Vec<(f64, f64, f64, f64)>> = std::sync::OnceLock::new();
    let g = G.get_or_init(|| {
        include_str!("../data/vzt-zeta-prechody.tsv")
            .lines()
            .filter(|l| !l.starts_with('#') && !l.starts_with('r'))
            .filter_map(|l| {
                let c: Vec<f64> = l
                    .split('\t')
                    .filter_map(|v| v.trim().parse().ok())
                    .collect();
                (c.len() == 4).then(|| (c[0], c[1], c[2], c[3]))
            })
            .collect()
    });
    let (small, big) = (d_from.min(d_to), d_from.max(d_to));
    if big <= 0.0 || (big - small).abs() < 0.5 {
        return 0.0;
    }
    let widen = d_to > d_from;
    let r = small / big;
    let l = (length_mm / big).max(0.005);
    const R: [f64; 8] = [0.3, 0.4, 0.5, 0.6, 0.7, 0.8, 0.9, 1.0];
    const L: [f64; 8] = [0.005, 0.25, 0.5, 0.75, 1.0, 1.5, 2.0, 3.0];
    let z = |ri: usize, li: usize| -> f64 {
        if R[ri] >= 1.0 {
            return 0.0;
        }
        g.iter()
            .find(|e| (e.0 - R[ri]).abs() < 1e-9 && (e.1 - L[li]).abs() < 1e-9)
            .map_or(0.0, |e| if widen { e.2 } else { e.3 })
    };
    let (ri, rw) = bracket(&R, r);
    let (li, lw) = bracket(&L, l);
    let lo = z(ri, li) + (z(ri, li + 1) - z(ri, li)) * lw;
    let hi = z(ri + 1, li) + (z(ri + 1, li + 1) - z(ri + 1, li)) * lw;
    lo + (hi - lo) * rw
}

/// The dynamic pressure of air at `v` m/s, Pa.
pub fn dynamic(v: f64) -> f64 {
    RHO * v * v / 2.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bends_are_remaks() {
        // values REMAK gave, 2026-12-04
        let near = |a: f64, b: f64| (a - b).abs() < 0.002;
        assert!(near(bend(BendKind::Smooth, 160.0, 1.0, 90.0), 0.205));
        assert!(near(bend(BendKind::Smooth, 400.0, 2.0, 90.0), 0.154));
        assert!(near(bend(BendKind::Smooth, 100.0, 0.75, 90.0), 0.279));
        assert!(near(bend(BendKind::Smooth, 100.0, 2.0, 45.0), 0.11));
        assert!(near(bend(BendKind::Segment, 400.0, 2.0, 90.0), 0.209));
        assert!(near(bend(BendKind::Segment, 160.0, 1.0, 120.0), 0.35));
        assert!((bend(BendKind::Smooth, 630.0, 0.5, 90.0) - 1.18).abs() < 0.01);
        assert!(near(bend(BendKind::Elbow, 250.0, 3.0, 60.0), 0.919));
        // Spiro: pressed to Ø250, segment beyond
        assert_eq!(
            bend(BendKind::Spiro, 160.0, 1.0, 90.0),
            bend(BendKind::Smooth, 160.0, 1.0, 90.0)
        );
        assert_eq!(
            bend(BendKind::Spiro, 315.0, 1.0, 90.0),
            bend(BendKind::Segment, 315.0, 1.0, 90.0)
        );
        assert!(near(part("klapkaPoz", 160.0).unwrap(), 1.55));
        assert_eq!(part("tlmic", 160.0), None);
    }

    #[test]
    fn tees_are_remaks() {
        // REMAK 2026-12-15: Ø200 600 m³/h → straight Ø200 400, branch
        // Ø160 200, 90°, dividing: ζ 0,555 / 2,55 to their own velocities
        let (z1, z2) = tee(TeeKind::Branch, true, 90.0, 1.0 / 3.0, 0.8, 1.0);
        let v0 = 600.0 / 3600.0 / (std::f64::consts::PI * 0.01);
        let v1 = 400.0 / 3600.0 / (std::f64::consts::PI * 0.01);
        let v2 = 200.0 / 3600.0 / (std::f64::consts::PI * 0.0064);
        let own = |z: f64, v: f64| z * v0 * v0 / (v * v);
        // between the grid's x 0,3 and 0,4: within a few per cent
        assert!((own(z1, v1) - 0.555).abs() < 0.04, "{}", own(z1, v1));
        assert!((own(z2, v2) - 2.55).abs() < 0.15, "{}", own(z2, v2));
        // on the grid: x 0,5, a 0,8, b 1 dividing 90° = 1,66/1,56 (sic
        // row "O P 90 0.5 0.8 1.0")
        let row = tee_grid()
            .iter()
            .find(|r| {
                r.0 == TeeKind::Branch
                    && r.1
                    && r.2 == 90.0
                    && r.3 == 0.5
                    && r.4 == 0.8
                    && r.5 == 1.0
            })
            .unwrap();
        let (g1, g2) = tee(TeeKind::Branch, true, 90.0, 0.5, 0.8, 1.0);
        assert!((g1 - row.6 * 0.25).abs() < 1e-9);
        assert!((g2 - row.7 * (0.5 / 0.64f64).powi(2)).abs() < 1e-9);
        // 45° loses less than 90° on the branch
        assert!(tee(TeeKind::Branch, true, 45.0, 0.3, 0.8, 1.0).1 < z2);
        assert_eq!(tee_grid().len(), 1080);
    }

    #[test]
    fn reducers_are_remaks() {
        // REMAK 2026-12-15: Ø160 → Ø200 100 mm long 0,0966, Ø200 → Ø160 0,0167
        assert!((reducer(160.0, 200.0, 100.0) - 0.0966).abs() < 1e-6);
        assert!((reducer(200.0, 160.0, 100.0) - 0.0167).abs() < 1e-6);
        // as a sudden change when no length is given: Ø100 → Ø200 0,585
        assert!((reducer(100.0, 200.0, 0.0) - 0.585).abs() < 1e-6);
        assert_eq!(reducer(160.0, 160.0, 0.0), 0.0);
    }
}
