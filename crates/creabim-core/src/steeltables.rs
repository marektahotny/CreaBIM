//! Rolled steel sections with their properties, from the makers' tables
//! (see [`crate::framing`]): STAD technical data of sections (stad.fr,
//! "stad-technical-data-of-sections-ipe / -he / -upn.pdf", last updated
//! 25. 11. 2026), checked against British Steel's IPE and HE datasheets
//! (21. 07. 2026). IPE 80–300, HE A (HEA) and HE B (HEB) 100–300, UPN
//! 80–300; and Ferona's hollow sections and angles (below). UPN 80's plastic moduli are printed 0.01 in STAD's table, an
//! error, so they are left out.

use crate::framing::{SectionData, Shape};

/// (name, shape, G kg/m, [h, b, tw, tf, r] mm, A cm², [Iy cm⁴, Wel,y cm³,
/// Wpl,y cm³], [Iz cm⁴, Wel,z cm³, Wpl,z cm³]) as STAD prints them.
#[rustfmt::skip]
/// A table row: name, shape, kg/m, [h, b, tw, tf, r] mm, A cm²,
/// [Iy, Wy], Wpl,y, [Iz, Wz], Wpl,z (cm⁴, cm³).
type Row = (&'static str, Shape, f64, [f64; 5], f64, [f64; 2], Option<f64>, [f64; 2], Option<f64>);

const STAD: &[Row] = &[
    (
        "IPE 80",
        Shape::I,
        6.0,
        [80.0, 46.0, 3.8, 5.2, 5.0],
        7.64,
        [80.0, 20.03],
        Some(23.21),
        [8.49, 3.69],
        Some(5.82),
    ),
    (
        "IPE 100",
        Shape::I,
        8.1,
        [100.0, 55.0, 4.1, 5.7, 7.0],
        10.32,
        [171.0, 34.2],
        Some(39.4),
        [15.92, 5.79],
        Some(9.15),
    ),
    (
        "IPE 120",
        Shape::I,
        10.4,
        [120.0, 64.0, 4.4, 6.3, 7.0],
        13.21,
        [318.0, 52.97],
        Some(60.72),
        [27.67, 8.65],
        Some(13.58),
    ),
    (
        "IPE 140",
        Shape::I,
        12.9,
        [140.0, 73.0, 4.7, 6.9, 7.0],
        16.43,
        [541.0, 77.31],
        Some(88.34),
        [44.92, 12.31],
        Some(19.25),
    ),
    (
        "IPE 160",
        Shape::I,
        15.8,
        [160.0, 82.0, 5.0, 7.4, 9.0],
        20.09,
        [869.0, 108.66],
        Some(123.86),
        [68.32, 16.66],
        Some(26.1),
    ),
    (
        "IPE 180",
        Shape::I,
        18.8,
        [180.0, 91.0, 5.3, 8.0, 9.0],
        23.95,
        [1317.0, 146.33],
        Some(166.41),
        [100.85, 22.16],
        Some(34.6),
    ),
    (
        "IPE 200",
        Shape::I,
        22.4,
        [200.0, 100.0, 5.6, 8.5, 12.0],
        28.48,
        [1943.0, 194.3],
        Some(220.64),
        [142.37, 28.47],
        Some(44.61),
    ),
    (
        "IPE 220",
        Shape::I,
        26.2,
        [220.0, 110.0, 5.9, 9.2, 12.0],
        33.37,
        [2772.0, 252.0],
        Some(285.41),
        [204.89, 37.25],
        Some(58.11),
    ),
    (
        "IPE 240",
        Shape::I,
        30.7,
        [240.0, 120.0, 6.2, 9.8, 15.0],
        39.12,
        [3892.0, 324.33],
        Some(366.65),
        [283.63, 47.27],
        Some(73.93),
    ),
    (
        "IPE 270",
        Shape::I,
        36.1,
        [270.0, 135.0, 6.6, 10.2, 15.0],
        45.95,
        [5790.0, 428.89],
        Some(484.0),
        [419.87, 62.2],
        Some(96.95),
    ),
    (
        "IPE 300",
        Shape::I,
        42.2,
        [300.0, 150.0, 7.1, 10.7, 15.0],
        53.81,
        [8356.0, 557.07],
        Some(628.36),
        [603.78, 80.5],
        Some(125.22),
    ),
    (
        "HEA 100",
        Shape::I,
        16.7,
        [96.0, 100.0, 5.0, 8.0, 12.0],
        21.24,
        [349.0, 72.75],
        Some(83.01),
        [133.81, 26.76],
        Some(41.14),
    ),
    (
        "HEA 120",
        Shape::I,
        19.9,
        [114.0, 120.0, 5.0, 8.0, 12.0],
        25.34,
        [606.0, 106.35],
        Some(119.49),
        [230.9, 38.48],
        Some(58.85),
    ),
    (
        "HEA 140",
        Shape::I,
        24.7,
        [133.0, 140.0, 5.5, 8.5, 12.0],
        31.42,
        [1033.0, 155.34],
        Some(173.49),
        [389.32, 55.62],
        Some(84.85),
    ),
    (
        "HEA 160",
        Shape::I,
        30.4,
        [152.0, 160.0, 6.0, 9.0, 15.0],
        38.77,
        [1673.0, 220.13],
        Some(245.15),
        [615.57, 76.95],
        Some(117.63),
    ),
    (
        "HEA 180",
        Shape::I,
        35.5,
        [171.0, 180.0, 6.0, 9.5, 15.0],
        45.25,
        [2510.0, 293.57],
        Some(324.85),
        [924.61, 102.73],
        Some(156.5),
    ),
    (
        "HEA 200",
        Shape::I,
        42.3,
        [190.0, 200.0, 6.5, 10.0, 18.0],
        53.83,
        [3692.0, 388.63],
        Some(429.49),
        [1335.51, 133.55],
        Some(203.82),
    ),
    (
        "HEA 220",
        Shape::I,
        50.5,
        [210.0, 220.0, 7.0, 11.0, 18.0],
        64.34,
        [5410.0, 515.24],
        Some(568.46),
        [1954.56, 177.69],
        Some(270.6),
    ),
    (
        "HEA 240",
        Shape::I,
        60.3,
        [230.0, 240.0, 7.5, 12.0, 21.0],
        76.84,
        [7763.0, 675.04],
        Some(744.63),
        [2768.81, 230.73],
        Some(351.7),
    ),
    (
        "HEA 260",
        Shape::I,
        68.2,
        [250.0, 260.0, 7.5, 12.5, 24.0],
        86.82,
        [10455.0, 836.4],
        Some(919.79),
        [3667.56, 282.12],
        Some(430.18),
    ),
    (
        "HEA 280",
        Shape::I,
        76.4,
        [270.0, 280.0, 8.0, 13.0, 24.0],
        97.27,
        [13673.0, 1012.81],
        Some(1112.24),
        [4762.64, 340.19],
        Some(518.14),
    ),
    (
        "HEA 300",
        Shape::I,
        88.3,
        [290.0, 300.0, 8.5, 14.0, 27.0],
        112.53,
        [18264.0, 1259.59],
        Some(1383.3),
        [6309.55, 420.64],
        Some(641.18),
    ),
    (
        "HEB 100",
        Shape::I,
        20.4,
        [100.0, 100.0, 6.0, 10.0, 12.0],
        26.04,
        [450.0, 89.9],
        Some(104.21),
        [167.27, 33.45],
        Some(51.42),
    ),
    (
        "HEB 120",
        Shape::I,
        26.7,
        [120.0, 120.0, 6.5, 11.0, 12.0],
        34.01,
        [864.0, 144.07],
        Some(165.21),
        [317.52, 52.92],
        Some(80.97),
    ),
    (
        "HEB 140",
        Shape::I,
        33.7,
        [140.0, 140.0, 7.0, 12.0, 12.0],
        42.96,
        [1509.0, 215.57],
        Some(245.42),
        [549.67, 78.52],
        Some(119.79),
    ),
    (
        "HEB 160",
        Shape::I,
        42.6,
        [160.0, 160.0, 8.0, 13.0, 15.0],
        54.25,
        [2492.0, 311.5],
        Some(353.97),
        [889.24, 111.16],
        Some(169.97),
    ),
    (
        "HEB 180",
        Shape::I,
        51.2,
        [180.0, 180.0, 8.5, 14.0, 15.0],
        65.25,
        [3831.0, 425.67],
        Some(481.45),
        [1362.85, 151.43],
        Some(231.02),
    ),
    (
        "HEB 200",
        Shape::I,
        61.3,
        [200.0, 200.0, 9.0, 15.0, 18.0],
        78.08,
        [5696.0, 569.6],
        Some(642.55),
        [2003.37, 200.34],
        Some(305.82),
    ),
    (
        "HEB 220",
        Shape::I,
        71.5,
        [220.0, 220.0, 9.5, 16.0, 18.0],
        91.04,
        [8091.0, 735.55],
        Some(827.05),
        [2843.27, 258.48],
        Some(393.88),
    ),
    (
        "HEB 240",
        Shape::I,
        83.2,
        [240.0, 240.0, 10.0, 17.0, 21.0],
        105.99,
        [11259.0, 938.25],
        Some(1053.16),
        [3922.66, 326.89],
        Some(498.42),
    ),
    (
        "HEB 260",
        Shape::I,
        93.0,
        [260.0, 260.0, 10.0, 17.5, 24.0],
        118.45,
        [14919.0, 1147.62],
        Some(1282.93),
        [5134.51, 394.96],
        Some(602.26),
    ),
    (
        "HEB 280",
        Shape::I,
        103.1,
        [280.0, 280.0, 10.5, 18.0, 24.0],
        131.37,
        [19270.0, 1376.43],
        Some(1534.45),
        [6594.52, 471.04],
        Some(717.58),
    ),
    (
        "HEB 300",
        Shape::I,
        117.0,
        [300.0, 300.0, 11.0, 19.0, 27.0],
        149.08,
        [25166.0, 1677.73],
        Some(1868.7),
        [8562.82, 570.85],
        Some(870.15),
    ),
    (
        "UPN 80",
        Shape::U,
        8.6,
        [80.0, 45.0, 6.0, 8.0, 8.0],
        11.0,
        [106.0, 26.5],
        None,
        [19.4, 6.36],
        None,
    ),
    (
        "UPN 100",
        Shape::U,
        10.6,
        [100.0, 50.0, 6.0, 8.5, 9.0],
        13.5,
        [206.0, 41.2],
        Some(49.0),
        [29.3, 8.49],
        Some(16.2),
    ),
    (
        "UPN 120",
        Shape::U,
        13.3,
        [120.0, 55.0, 7.0, 9.0, 9.0],
        17.0,
        [364.0, 60.7],
        Some(72.6),
        [43.2, 11.1],
        Some(21.2),
    ),
    (
        "UPN 140",
        Shape::U,
        16.0,
        [140.0, 60.0, 7.0, 10.0, 10.0],
        20.4,
        [605.0, 86.4],
        Some(103.0),
        [62.7, 14.8],
        Some(28.3),
    ),
    (
        "UPN 160",
        Shape::U,
        18.8,
        [160.0, 65.0, 7.5, 10.5, 11.0],
        24.0,
        [925.0, 116.0],
        Some(138.0),
        [85.3, 18.3],
        Some(35.2),
    ),
    (
        "UPN 180",
        Shape::U,
        22.0,
        [180.0, 70.0, 8.0, 11.0, 11.0],
        28.0,
        [1350.0, 150.0],
        Some(179.0),
        [114.0, 22.4],
        Some(42.9),
    ),
    (
        "UPN 200",
        Shape::U,
        25.3,
        [200.0, 75.0, 8.5, 11.5, 12.0],
        32.2,
        [1910.0, 191.0],
        Some(228.0),
        [148.0, 27.0],
        Some(51.8),
    ),
    (
        "UPN 220",
        Shape::U,
        29.4,
        [220.0, 80.0, 9.0, 12.5, 13.0],
        37.4,
        [2690.0, 245.0],
        Some(292.0),
        [197.0, 33.6],
        Some(64.1),
    ),
    (
        "UPN 240",
        Shape::U,
        33.2,
        [240.0, 85.0, 9.5, 13.0, 13.0],
        42.3,
        [3600.0, 300.0],
        Some(358.0),
        [248.0, 39.6],
        Some(75.7),
    ),
    (
        "UPN 260",
        Shape::U,
        37.9,
        [260.0, 90.0, 10.0, 14.0, 14.0],
        48.3,
        [4820.0, 371.0],
        Some(442.0),
        [317.0, 47.7],
        Some(91.6),
    ),
    (
        "UPN 280",
        Shape::U,
        41.8,
        [280.0, 95.0, 10.0, 15.0, 15.0],
        53.3,
        [6280.0, 448.0],
        Some(532.0),
        [399.0, 57.2],
        Some(109.0),
    ),
    (
        "UPN 300",
        Shape::U,
        46.2,
        [300.0, 100.0, 10.0, 16.0, 16.0],
        58.8,
        [8030.0, 535.0],
        Some(632.0),
        [495.0, 67.8],
        Some(130.0),
    ),
];

/// Ferona's closed hollow sections (ČSN EN 10219-2, S235JRH) and equal
/// angles (EN 10056, S235JR) as its online catalogue prints them
/// (online.ferona.cz/detail/<n>, read 26. 11. 2026; George 2026-11-26:
/// "skús pozrieť na stránkach Ferona"). Mass M is Ferona's: where the
/// page gives it only by variant (60×60×4, 100×60×4, 120×60×4, 120×80×4)
/// the S235JRH variant's. An angle's y and z are its legs' axes.
/// SHS 80×80×4 is left out: its page gives two different I.
#[rustfmt::skip]
const FERONA: &[Row] = &[
    ("SHS 40×40×3", Shape::Hollow, 3.404, [40.0, 40.0, 3.0, 3.0, 0.0], 4.21, [9.32, 4.66], Some(5.72), [9.32, 4.66], Some(5.72)), // detail/27638
    ("SHS 50×50×3", Shape::Hollow, 4.383, [50.0, 50.0, 3.0, 3.0, 0.0], 5.41, [19.47, 7.79], Some(9.39), [19.47, 7.79], Some(9.39)), // detail/28694
    ("SHS 60×60×3", Shape::Hollow, 5.343, [60.0, 60.0, 3.0, 3.0, 0.0], 6.61, [35.13, 11.71], Some(13.95), [35.13, 11.71], Some(13.95)), // detail/30980
    ("SHS 60×60×4", Shape::Hollow, 6.908, [60.0, 60.0, 4.0, 4.0, 0.0], 8.55, [43.55, 14.52], Some(17.64), [43.55, 14.52], Some(17.64)), // detail/29659
    ("SHS 80×80×3", Shape::Hollow, 7.282, [80.0, 80.0, 3.0, 3.0, 0.0], 9.01, [87.84, 21.96], Some(25.78), [87.84, 21.96], Some(25.78)), // detail/26779
    ("RHS 50×30×3", Shape::Hollow, 3.404, [50.0, 30.0, 3.0, 3.0, 0.0], 4.21, [12.83, 5.13], Some(6.57), [5.71, 3.81], Some(4.58)), // detail/22760
    ("RHS 60×40×3", Shape::Hollow, 4.383, [60.0, 40.0, 3.0, 3.0, 0.0], 5.41, [25.38, 8.46], Some(10.53), [13.45, 6.73], Some(7.95)), // detail/28154
    ("RHS 80×40×3", Shape::Hollow, 5.343, [80.0, 40.0, 3.0, 3.0, 0.0], 6.61, [52.25, 13.06], Some(16.54), [17.57, 8.78], Some(10.17)), // detail/32225
    ("RHS 80×50×3", Shape::Hollow, 5.495, [80.0, 50.0, 3.0, 3.0, 0.0], 7.21, [61.15, 15.29], Some(18.85), [29.44, 11.77], Some(13.62)), // detail/32431
    // Ferona prints 6,313 kg/m, yet its own minimum order 6 m = 36,771 kg
    // and A·ρ give 6,13 (the steel shelter sample's Nexis list too, 6,131)
    ("RHS 80×60×3", Shape::Hollow, 6.313, [80.0, 60.0, 3.0, 3.0, 0.0], 7.81, [70.05, 17.51], Some(21.16), [44.91, 14.97], Some(17.38)), // detail/34125
    ("RHS 100×50×4", Shape::Hollow, 8.336, [100.0, 50.0, 4.0, 4.0, 0.0], 10.948, [134.138, 26.83], Some(34.1), [44.949, 17.98], Some(20.93)), // detail/44141
    ("RHS 100×60×4", Shape::Hollow, 9.49, [100.0, 60.0, 4.0, 4.0, 0.0], 11.75, [152.58, 30.52], Some(37.94), [68.68, 22.89], Some(26.6)), // detail/32974
    ("RHS 120×60×3", Shape::Hollow, 7.772, [120.0, 60.0, 3.0, 3.0, 0.0], 10.20, [189.12, 31.52], Some(39.18), [64.40, 21.47], Some(24.21)), // detail/28632
    ("RHS 120×60×4", Shape::Hollow, 10.187, [120.0, 60.0, 4.0, 4.0, 0.0], 13.35, [240.74, 40.12], Some(50.49), [81.25, 27.08], Some(31.08)), // detail/32931
    ("RHS 120×80×4", Shape::Hollow, 11.355, [120.0, 80.0, 4.0, 4.0, 0.0], 14.95, [294.59, 49.1], Some(59.77), [157.29, 39.32], Some(45.23)), // detail/40418
    ("RHS 140×80×3", Shape::Hollow, 9.603, [140.0, 80.0, 3.0, 3.0, 0.0], 12.61, [334.4, 47.77], Some(58.2), [141.26, 35.31], Some(39.64)), // detail/34662
    ("RHS 140×80×4", Shape::Hollow, 12.613, [140.0, 80.0, 4.0, 4.0, 0.0], 16.55, [429.6, 61.37], Some(75.51), [180.42, 45.1], Some(51.31)), // detail/33481
    ("L 30×30×3", Shape::L, 1.36, [30.0, 30.0, 3.0, 3.0, 5.0], 1.74, [1.4, 0.649], None, [1.4, 0.649], None), // detail/27696
    ("L 30×30×4", Shape::L, 1.78, [30.0, 30.0, 4.0, 4.0, 5.0], 2.27, [1.8, 0.85], None, [1.8, 0.85], None), // detail/33764
    ("L 40×40×4", Shape::L, 2.42, [40.0, 40.0, 4.0, 4.0, 6.0], 3.08, [4.47, 1.55], None, [4.47, 1.55], None), // detail/23238
    ("L 50×50×4", Shape::L, 3.06, [50.0, 50.0, 4.0, 4.0, 7.0], 3.89, [8.97, 2.46], None, [8.97, 2.46], None), // detail/22304
    ("L 50×50×5", Shape::L, 3.77, [50.0, 50.0, 5.0, 5.0, 7.0], 4.8, [11.0, 3.05], None, [11.0, 3.05], None), // detail/31091
    ("L 60×60×6", Shape::L, 5.42, [60.0, 60.0, 6.0, 6.0, 8.0], 6.91, [22.8, 5.29], None, [22.8, 5.29], None), // detail/31939
    ("L 80×80×8", Shape::L, 9.63, [80.0, 80.0, 8.0, 8.0, 10.0], 12.3, [72.2, 12.6], None, [72.2, 12.6], None), // detail/32991
];

/// The torsion constant It, cm⁴, where Ferona prints it ("Polární moment
/// It", read 7. 12. 2026 for the steel shelter calc).
const FERONA_IT: &[(&str, f64)] = &[
    ("RHS 80×60×3", 88.35),   // detail/34125
    ("RHS 120×60×3", 156.34), // detail/28632
    ("RHS 120×60×4", 201.12), // detail/32931
];

/// A section's torsion constant It, m⁴, as its maker prints it.
pub fn torsion_constant(name: &str) -> Option<f64> {
    FERONA_IT
        .iter()
        .find(|(n, _)| *n == name)
        .map(|(_, v)| v * 1e-8)
}

static LIBRARY: crate::libtable::LibTable<SectionData> = crate::libtable::LibTable::new();

/// Give the steel sections of the element library (as the program starts).
pub fn set_library(f: fn() -> Option<Vec<SectionData>>) {
    LIBRARY.set_library(f);
}

/// The rolled sections offered, in SI units: the makers' tables (or the
/// library's sections in their place), then the library's own.
pub fn rolled() -> Vec<SectionData> {
    LIBRARY.get(built_in_rolled).to_vec()
}

/// The makers' tables alone, read once.
pub fn built_in_rolled() -> &'static [SectionData] {
    static BUILT_IN: std::sync::OnceLock<Vec<SectionData>> = std::sync::OnceLock::new();
    BUILT_IN.get_or_init(rows)
}

fn rows() -> Vec<SectionData> {
    STAD.iter()
        .chain(FERONA.iter())
        .map(
            |&(name, shape, g, [h, b, tw, tf, r], a, [iy, wy], wply, [iz, wz], wplz)| SectionData {
                name: name.into(),
                shape,
                h: h / 1000.0,
                b: b / 1000.0,
                tw: tw / 1000.0,
                tf: tf / 1000.0,
                r: r / 1000.0,
                area: a * 1e-4,
                iy: iy * 1e-8,
                iz: iz * 1e-8,
                wy: wy * 1e-6,
                wz: wz * 1e-6,
                wply: wply.map(|v| v * 1e-6),
                wplz: wplz.map(|v| v * 1e-6),
                mass: Some(g),
                source: if FERONA.iter().any(|r| r.0 == name) {
                    "Ferona"
                } else {
                    "STAD"
                },
            },
        )
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hea_160_is_as_stad_prints_it() {
        let s = rolled().into_iter().find(|s| s.name == "HEA 160").unwrap();
        assert_eq!(s.mass, Some(30.4));
        assert!((s.h - 0.152).abs() < 1e-12 && (s.b - 0.16).abs() < 1e-12);
        assert!((s.iy - 1673e-8).abs() < 1e-14);
        assert_eq!(rolled().len(), 45 + 24);
        // the carport's report: K80/50/3, Ferona 5,495 kg/m
        let r = rolled()
            .into_iter()
            .find(|s| s.name == "RHS 80×50×3")
            .unwrap();
        assert_eq!((r.mass, r.source), (Some(5.495), "Ferona"));
    }
}
