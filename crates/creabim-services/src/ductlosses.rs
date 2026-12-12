//! Local losses of ventilation ducts: Δp = ζ · ρ · v² / 2, ζ as REMAK's
//! calculator "Tlaková ztráta místními odpory" gives it (www.qpro.cz
//! ServiceRM, linked from remak.eu; George 2026-12-04: "držal by som sa
//! REMAK"). The calculator is worked on REMAK's server and publishes no
//! formula, so its ζ were read off it for every size and angle, which
//! showed a bend's ζ to be a product of a part for its size at R = D,
//! one for R/D and one for its angle (checked at Ø100, 400 and 630).
//! A Spiro bend is a pressed one with R ≈ 1·D up to Ø250 (Lindab BU,
//! datasheet 2020-06-16), a segment bend beyond (Lindab BFU).
//! Tees and reducers are left out: REMAK's ζ for them hang on the ratios
//! of flows, areas and the angle, and no table of them is in hand.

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
}
