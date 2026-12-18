//! HERZ valves (www.herz.sk, data sheets 2025) and their presettings, as
//! PilonDesigner's `herzvalves.ts`: the kv of each presetting follows
//! HERZ's own programs "Nastavenie STRÖMAX MS a TS-98-V" and
//! "Nastavovanie RTD". A valve on HERZ pipes with no product chosen is
//! taken as HERZ's default for its kind; its loss is (Q / kv)² · 100 kPa.

/// One size of a valve: kvs 0 where HERZ gives none (the kind's ζ then
/// stands); its own presettings where they differ by size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HerzSize {
    pub dn: u32,
    pub code: &'static str,
    pub kvs: f64,
    pub presets: &'static [(&'static str, f64)],
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HerzValve {
    pub id: &'static str,
    /// The valve kind it is (see `creabim_core::mep::VALVE_KINDS`).
    pub kind: &'static str,
    pub name: &'static str,
    /// HERZ catalogue number.
    pub cat: &'static str,
    /// voda, ukur, chlad.
    pub media: &'static [&'static str],
    /// Presettings and their kv, m³/h, for every size.
    pub presets: &'static [(&'static str, f64)],
    pub sizes: &'static [HerzSize],
    /// Where its data come from: the maker's data sheet.
    pub source: &'static str,
}

/// The source of the built-in HERZ valves.
pub const HERZ_SOURCE: &str = "HERZ technické listy 2025 (www.herz.sk); prednastavenie podľa programov HERZ „Nastavenie STRÖMAX MS a TS-98-V“ a „Nastavovanie RTD“";

pub const HERZ_VALVES: &[HerzValve] = &[
    HerzValve {
        id: "HZ-GK-PV",
        kind: "uzaver",
        name: "HERZ guľový kohút pre pitnú vodu, zelená páka",
        cat: "2100",
        media: &["voda"],
        presets: &[],
        sizes: &[
            HerzSize {
                dn: 15,
                code: "2 2100 01",
                kvs: 0.0,
                presets: &[],
            },
            HerzSize {
                dn: 20,
                code: "2 2100 02",
                kvs: 0.0,
                presets: &[],
            },
            HerzSize {
                dn: 25,
                code: "2 2100 03",
                kvs: 0.0,
                presets: &[],
            },
            HerzSize {
                dn: 32,
                code: "2 2100 04",
                kvs: 0.0,
                presets: &[],
            },
            HerzSize {
                dn: 40,
                code: "2 2100 05",
                kvs: 0.0,
                presets: &[],
            },
            HerzSize {
                dn: 50,
                code: "2 2100 06",
                kvs: 0.0,
                presets: &[],
            },
        ],
        source: HERZ_SOURCE,
    },
    HerzValve {
        id: "HZ-SPV",
        kind: "spatna",
        name: "HERZ pružinový spätný ventil",
        cat: "2622",
        media: &["voda", "ukur", "chlad"],
        presets: &[],
        sizes: &[
            HerzSize {
                dn: 15,
                code: "1 2622 41",
                kvs: 0.0,
                presets: &[],
            },
            HerzSize {
                dn: 20,
                code: "1 2622 42",
                kvs: 0.0,
                presets: &[],
            },
            HerzSize {
                dn: 25,
                code: "1 2622 43",
                kvs: 0.0,
                presets: &[],
            },
            HerzSize {
                dn: 32,
                code: "1 2622 44",
                kvs: 0.0,
                presets: &[],
            },
            HerzSize {
                dn: 40,
                code: "1 2622 45",
                kvs: 0.0,
                presets: &[],
            },
            HerzSize {
                dn: 50,
                code: "1 2622 46",
                kvs: 0.0,
                presets: &[],
            },
        ],
        source: HERZ_SOURCE,
    },
    HerzValve {
        id: "HZ-FILTER",
        kind: "filter",
        name: "HERZ filter závitový",
        cat: "2662",
        media: &["voda", "ukur", "chlad"],
        presets: &[],
        sizes: &[
            HerzSize {
                dn: 15,
                code: "1 2662 01",
                kvs: 3.1,
                presets: &[],
            },
            HerzSize {
                dn: 20,
                code: "1 2662 02",
                kvs: 6.3,
                presets: &[],
            },
            HerzSize {
                dn: 25,
                code: "1 2662 03",
                kvs: 10.4,
                presets: &[],
            },
            HerzSize {
                dn: 32,
                code: "1 2662 04",
                kvs: 16.5,
                presets: &[],
            },
            HerzSize {
                dn: 40,
                code: "1 2662 05",
                kvs: 27.4,
                presets: &[],
            },
            HerzSize {
                dn: 50,
                code: "1 2662 06",
                kvs: 36.7,
                presets: &[],
            },
        ],
        source: HERZ_SOURCE,
    },
    HerzValve {
        id: "HZ-STROMAX-4217GM",
        kind: "vyvazovaci",
        name: "HERZ STRÖMAX 4217 GM vyvažovací ventil s meracími ventilčekmi",
        cat: "4217",
        media: &["ukur", "chlad"],
        presets: &[],
        sizes: &[
            HerzSize {
                dn: 15,
                code: "1 4217 01",
                kvs: 6.05,
                presets: &[
                    ("2", 1.14),
                    ("2,5", 1.8),
                    ("3", 2.45),
                    ("3,5", 3.63),
                    ("4", 4.81),
                    ("4,5", 5.22),
                    ("5", 5.62),
                    ("5,5", 5.84),
                ],
            },
            HerzSize {
                dn: 20,
                code: "1 4217 32",
                kvs: 6.11,
                presets: &[
                    ("2", 1.05),
                    ("2,5", 1.66),
                    ("3", 2.27),
                    ("3,5", 3.23),
                    ("4", 4.19),
                    ("4,5", 4.76),
                    ("5", 5.32),
                    ("5,5", 5.72),
                ],
            },
            HerzSize {
                dn: 25,
                code: "1 4217 33",
                kvs: 9.22,
                presets: &[
                    ("2", 1.7),
                    ("2,5", 2.34),
                    ("3", 2.99),
                    ("3,5", 3.72),
                    ("4", 4.45),
                    ("4,5", 5.27),
                    ("5", 6.1),
                    ("5,5", 6.75),
                    ("6", 7.41),
                    ("6,5", 7.93),
                    ("7", 8.45),
                    ("7,5", 8.84),
                ],
            },
            HerzSize {
                dn: 32,
                code: "1 4217 34",
                kvs: 18.83,
                presets: &[
                    ("2", 2.48),
                    ("2,5", 3.55),
                    ("3", 4.61),
                    ("3,5", 5.92),
                    ("4", 7.22),
                    ("4,5", 8.95),
                    ("5", 10.68),
                    ("5,5", 12.38),
                    ("6", 14.08),
                    ("6,5", 15.34),
                    ("7", 16.61),
                    ("7,5", 17.11),
                    ("8", 17.6),
                    ("8,5", 18.21),
                ],
            },
            HerzSize {
                dn: 40,
                code: "1 4217 35",
                kvs: 23.29,
                presets: &[
                    ("2", 3.11),
                    ("2,5", 4.28),
                    ("3", 5.45),
                    ("3,5", 7.03),
                    ("4", 8.62),
                    ("4,5", 10.55),
                    ("5", 12.49),
                    ("5,5", 14.34),
                    ("6", 16.2),
                    ("6,5", 17.49),
                    ("7", 18.79),
                    ("7,5", 20.13),
                    ("8", 21.47),
                    ("8,5", 22.38),
                ],
            },
            HerzSize {
                dn: 50,
                code: "1 4217 36",
                kvs: 35.26,
                presets: &[
                    ("2", 4.39),
                    ("2,5", 7.1),
                    ("3", 9.81),
                    ("3,5", 13.61),
                    ("4", 17.41),
                    ("4,5", 21.82),
                    ("5", 26.24),
                    ("5,5", 28.85),
                    ("6", 31.46),
                    ("6,5", 33.36),
                ],
            },
            HerzSize {
                dn: 65,
                code: "1 4217 07",
                kvs: 52.11,
                presets: &[
                    ("2", 15.94),
                    ("2,5", 18.64),
                    ("3", 21.35),
                    ("3,5", 25.29),
                    ("4", 29.23),
                    ("4,5", 34.11),
                    ("5", 38.98),
                    ("5,5", 42.95),
                    ("6", 46.93),
                    ("6,5", 49.51),
                    ("7", 52.1),
                    ("7,5", 52.1),
                ],
            },
            HerzSize {
                dn: 80,
                code: "1 4217 08",
                kvs: 76.1,
                presets: &[
                    ("2", 26.27),
                    ("2,5", 29.42),
                    ("3", 32.56),
                    ("3,5", 37.49),
                    ("4", 42.41),
                    ("4,5", 47.43),
                    ("5", 52.45),
                    ("5,5", 56.58),
                    ("6", 60.7),
                    ("6,5", 64.88),
                    ("7", 69.06),
                    ("7,5", 72.58),
                ],
            },
        ],
        source: HERZ_SOURCE,
    },
    HerzValve {
        id: "HZ-STROMAX-4117MW",
        kind: "vyvazovaci",
        name: "HERZ STRÖMAX 4117 MW vyvažovací ventil pre pitnú vodu (cirkulácia)",
        cat: "4117",
        media: &["voda"],
        presets: &[],
        sizes: &[
            HerzSize {
                dn: 15,
                code: "2 4117 51",
                kvs: 3.96,
                presets: &[],
            },
            HerzSize {
                dn: 20,
                code: "2 4117 52",
                kvs: 5.59,
                presets: &[],
            },
            HerzSize {
                dn: 25,
                code: "2 4117 53",
                kvs: 8.68,
                presets: &[],
            },
            HerzSize {
                dn: 32,
                code: "2 4117 54",
                kvs: 15.97,
                presets: &[],
            },
            HerzSize {
                dn: 40,
                code: "2 4117 55",
                kvs: 23.5,
                presets: &[],
            },
            HerzSize {
                dn: 50,
                code: "2 4117 56",
                kvs: 47.89,
                presets: &[],
            },
        ],
        source: HERZ_SOURCE,
    },
    // HERZ 4011 circulation temperature controller (herz-armaturen.at
    // catalogue and Normblatt 4011, 2007): closes above its setpoint,
    // opens again at 70 °C for thermal disinfection; Rp ½ / ¾, kvs 0,45
    // both sizes, 10 bar, 80 °C; about 0,65 l/min passes closed at 10 kPa
    HerzValve {
        id: "HZ-4011-52",
        kind: "vyvazovaci",
        name: "HERZ 4011 termostatický regulátor cirkulácie 52/70 °C",
        cat: "4011",
        media: &["voda"],
        presets: &[],
        sizes: &[
            HerzSize {
                dn: 15,
                code: "2 4011 01",
                kvs: 0.45,
                presets: &[],
            },
            HerzSize {
                dn: 20,
                code: "2 4011 02",
                kvs: 0.45,
                presets: &[],
            },
        ],
        source: HERZ_SOURCE,
    },
    HerzValve {
        id: "HZ-4011-55",
        kind: "vyvazovaci",
        name: "HERZ 4011 termostatický regulátor cirkulácie 55/70 °C",
        cat: "4011",
        media: &["voda"],
        presets: &[],
        sizes: &[
            HerzSize {
                dn: 15,
                code: "2 4011 11",
                kvs: 0.45,
                presets: &[],
            },
            HerzSize {
                dn: 20,
                code: "2 4011 12",
                kvs: 0.45,
                presets: &[],
            },
        ],
        source: HERZ_SOURCE,
    },
    HerzValve {
        id: "HZ-4011-58",
        kind: "vyvazovaci",
        name: "HERZ 4011 termostatický regulátor cirkulácie 58/70 °C",
        cat: "4011",
        media: &["voda"],
        presets: &[],
        sizes: &[
            HerzSize {
                dn: 15,
                code: "2 4011 17",
                kvs: 0.45,
                presets: &[],
            },
            HerzSize {
                dn: 20,
                code: "2 4011 18",
                kvs: 0.45,
                presets: &[],
            },
        ],
        source: HERZ_SOURCE,
    },
    // kv of presettings 1-9 at 2 K P-deviation, HERZ data sheet TS-90-V
    // 7723-7759, issue 0711, p. 4 nomogram table (George 2026-12-04)
    HerzValve {
        id: "HZ-TS90V",
        kind: "termostaticky",
        name: "HERZ TS-90-V termostatický ventil priamy, skryté prednastavenie",
        cat: "7723",
        media: &["ukur"],
        presets: &[
            ("1", 0.03),
            ("2", 0.05),
            ("3", 0.09),
            ("4", 0.15),
            ("5", 0.2),
            ("6", 0.25),
            ("7", 0.32),
            ("8", 0.4),
            ("9", 0.55),
        ],
        sizes: &[
            HerzSize {
                dn: 10,
                code: "1 7723 65",
                kvs: 1.0,
                presets: &[],
            },
            HerzSize {
                dn: 15,
                code: "1 7723 67",
                kvs: 1.1,
                presets: &[],
            },
            HerzSize {
                dn: 20,
                code: "1 7723 69",
                kvs: 1.1,
                presets: &[],
            },
        ],
        source: HERZ_SOURCE,
    },
    // the kv of each presetting, turns open, by HERZ's data sheet
    // 3923/3924, issue 0625, p. 4 "HERZ-RL-5 Table for Pre-Setting, kv-
    // and Zeta Values", the straight model (George 2026-11-28)
    HerzValve {
        id: "HZ-RL5",
        kind: "spiatocka",
        name: "HERZ RL-5 ventil do spiatočky priamy, s prednastavením",
        cat: "3923",
        media: &["ukur"],
        presets: &[],
        sizes: &[
            HerzSize {
                dn: 10,
                code: "1 3923 00",
                kvs: 1.4,
                presets: &[
                    ("0,25", 0.05),
                    ("0,5", 0.12),
                    ("0,75", 0.17),
                    ("1", 0.23),
                    ("2", 0.44),
                    ("3", 0.55),
                    ("4", 0.72),
                    ("5", 0.95),
                    ("6", 1.12),
                    ("7", 1.19),
                    ("8", 1.21),
                    ("9", 1.27),
                    ("10", 1.4),
                ],
            },
            HerzSize {
                dn: 15,
                code: "1 3923 01",
                kvs: 1.5,
                presets: &[
                    ("0,25", 0.05),
                    ("0,5", 0.12),
                    ("0,75", 0.17),
                    ("1", 0.23),
                    ("2", 0.44),
                    ("3", 0.6),
                    ("4", 0.8),
                    ("5", 1.0),
                    ("6", 1.16),
                    ("7", 1.26),
                    ("8", 1.32),
                    ("9", 1.38),
                    ("10", 1.5),
                ],
            },
            HerzSize {
                dn: 20,
                code: "1 3923 02",
                kvs: 1.65,
                presets: &[
                    ("0,25", 0.05),
                    ("0,5", 0.12),
                    ("0,75", 0.17),
                    ("1", 0.23),
                    ("2", 0.44),
                    ("3", 0.6),
                    ("4", 0.8),
                    ("5", 1.0),
                    ("6", 1.3),
                    ("7", 1.34),
                    ("8", 1.47),
                    ("9", 1.55),
                    ("10", 1.65),
                ],
            },
        ],
        source: HERZ_SOURCE,
    },
    // IMI Heimeier, the second maker to choose (George 2026-11-28): the
    // V-exact II thermostatic valve, presettings 1–8 at xp 2 K, the same
    // for DN 10/15/20 (technical sheet 1210-32.483 10.2014, p. 6), Kvs
    // 0,86 (p. 8); the Regulux return valve, Kvs 1,31 (4200-32.483 CS
    // 10.2014, p. 6): its kv by turns is given only in a diagram, so it
    // is taken wide open
    HerzValve {
        id: "HM-VEXACT2",
        kind: "termostaticky",
        name: "IMI Heimeier V-exact II termostatický ventil priamy, s prednastavením",
        cat: "3712",
        media: &["ukur"],
        presets: &[
            ("1", 0.049),
            ("2", 0.09),
            ("3", 0.15),
            ("4", 0.265),
            ("5", 0.33),
            ("6", 0.47),
            ("7", 0.59),
            ("8", 0.67),
        ],
        sizes: &[
            HerzSize {
                dn: 10,
                code: "3712-01.000",
                kvs: 0.86,
                presets: &[],
            },
            HerzSize {
                dn: 15,
                code: "3712-02.000",
                kvs: 0.86,
                presets: &[],
            },
            HerzSize {
                dn: 20,
                code: "3712-03.000",
                kvs: 0.86,
                presets: &[],
            },
        ],
        source: HERZ_SOURCE,
    },
    HerzValve {
        id: "HM-REGULUX",
        kind: "spiatocka",
        name: "IMI Heimeier Regulux ventil do spiatočky priamy",
        cat: "0352",
        media: &["ukur"],
        presets: &[],
        sizes: &[
            HerzSize {
                dn: 10,
                code: "0352-01.000",
                kvs: 1.31,
                presets: &[],
            },
            HerzSize {
                dn: 15,
                code: "0352-02.000",
                kvs: 1.31,
                presets: &[],
            },
            HerzSize {
                dn: 20,
                code: "0352-03.000",
                kvs: 1.31,
                presets: &[],
            },
        ],
        source: HERZ_SOURCE,
    },
    HerzValve {
        id: "HZ-RTD-4002",
        kind: "rtd",
        name: "HERZ 4002 regulátor tlakovej diferencie 5–30 kPa",
        cat: "4002",
        media: &["ukur", "chlad"],
        presets: &[],
        sizes: &[
            HerzSize {
                dn: 15,
                code: "1 4002 41",
                kvs: 2.66,
                presets: &[],
            },
            HerzSize {
                dn: 20,
                code: "1 4002 42",
                kvs: 4.36,
                presets: &[],
            },
            HerzSize {
                dn: 25,
                code: "1 4002 43",
                kvs: 5.38,
                presets: &[],
            },
            HerzSize {
                dn: 32,
                code: "1 4002 44",
                kvs: 9.48,
                presets: &[],
            },
            HerzSize {
                dn: 40,
                code: "1 4002 45",
                kvs: 14.95,
                presets: &[],
            },
            HerzSize {
                dn: 50,
                code: "1 4002 46",
                kvs: 14.95,
                presets: &[],
            },
        ],
        source: HERZ_SOURCE,
    },
    HerzValve {
        id: "HZ-STROMAX-MS",
        kind: "vyvazovaci",
        name: "HERZ STRÖMAX MS vyvažovací ventil",
        cat: "4216",
        media: &["ukur", "chlad"],
        presets: &[
            ("1", 0.4),
            ("1,5", 0.43),
            ("2", 0.48),
            ("2,5", 0.59),
            ("3", 0.74),
            ("3,5", 0.98),
            ("4", 1.28),
            ("4,5", 1.58),
            ("5", 1.88),
            ("5,5", 2.18),
            ("6", 2.48),
            ("6,5", 2.72),
            ("7", 2.92),
            ("7,5", 3.09),
            ("8", 3.24),
            ("8,5", 3.33),
            ("9", 3.38),
        ],
        sizes: &[
            HerzSize {
                dn: 15,
                code: "1 4216 31",
                kvs: 3.4,
                presets: &[],
            },
            HerzSize {
                dn: 20,
                code: "1 4216 32",
                kvs: 3.4,
                presets: &[],
            },
        ],
        source: HERZ_SOURCE,
    },
    HerzValve {
        id: "HZ-TS98V",
        kind: "termostaticky",
        name: "HERZ TS-98-V termostatický ventil priamy, plynulé prednastavenie",
        cat: "7217",
        media: &["ukur"],
        presets: &[
            ("1", 0.21),
            ("1,5", 0.252),
            ("2", 0.322),
            ("2,5", 0.389),
            ("3", 0.454),
            ("3,5", 0.513),
            ("4", 0.568),
            ("4,5", 0.623),
            ("5", 0.678),
            ("5,5", 0.715),
            ("6", 0.74),
        ],
        sizes: &[HerzSize {
            dn: 15,
            code: "1 7217 67",
            kvs: 0.75,
            presets: &[],
        }],
        source: HERZ_SOURCE,
    },
    HerzValve {
        id: "HZ-RTD-4007",
        kind: "rtd",
        name: "HERZ 4007 regulátor tlakovej diferencie 5–30 kPa",
        cat: "4007",
        media: &["ukur", "chlad"],
        presets: &[],
        sizes: &[
            HerzSize {
                dn: 15,
                code: "1 4007 01",
                kvs: 4.8,
                presets: &[],
            },
            HerzSize {
                dn: 20,
                code: "1 4007 02",
                kvs: 5.9,
                presets: &[],
            },
            HerzSize {
                dn: 25,
                code: "1 4007 03",
                kvs: 9.5,
                presets: &[],
            },
            HerzSize {
                dn: 32,
                code: "1 4007 04",
                kvs: 13.2,
                presets: &[],
            },
            HerzSize {
                dn: 40,
                code: "1 4007 05",
                kvs: 15.6,
                presets: &[],
            },
            HerzSize {
                dn: 50,
                code: "1 4007 06",
                kvs: 25.2,
                presets: &[],
            },
            HerzSize {
                dn: 65,
                code: "1 4007 07",
                kvs: 26.0,
                presets: &[],
            },
            HerzSize {
                dn: 80,
                code: "1 4007 08",
                kvs: 27.0,
                presets: &[],
            },
        ],
        source: HERZ_SOURCE,
    },
];

/// Every valve product: HERZ's built in ([`HERZ_VALVES`]) and after them
/// those of the element library (`armatury`), read once.
pub fn all() -> &'static [HerzValve] {
    static ALL: std::sync::OnceLock<&'static [HerzValve]> = std::sync::OnceLock::new();
    ALL.get_or_init(|| crate::extlib::devices(crate::extlib::VALVES, HERZ_VALVES))
}

/// A product by its id.
pub fn by_id(id: &str) -> Option<&'static HerzValve> {
    all().iter().find(|h| h.id == id)
}

/// One size of a valve as the element library holds it.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SizeFile {
    pub dn: u32,
    /// The maker's order code.
    #[serde(default)]
    pub code: String,
    /// kvs, m³/h; 0 where the maker gives none.
    #[serde(default)]
    pub kvs: f64,
    /// Its own presettings and kv where they differ by size.
    #[serde(default)]
    pub presets: Vec<(String, f64)>,
}

/// A valve product as the element library holds it (`armatury/<id>.json`).
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ValveFile {
    pub id: String,
    /// Its valve kind (`creabim_core::mep::VALVE_KINDS`: "termostaticky",
    /// "vyvazovaci", "uzaver"...).
    pub kind: String,
    pub name: String,
    /// The maker's catalogue number.
    #[serde(default)]
    pub cat: String,
    /// voda, ukur, chlad.
    pub media: Vec<String>,
    /// Presettings and their kv, m³/h, for every size.
    #[serde(default)]
    pub presets: Vec<(String, f64)>,
    pub sizes: Vec<SizeFile>,
    pub source: String,
}

fn check_presets(what: &str, p: &[(String, f64)]) -> Result<(), String> {
    if p.len() > 200 {
        return Err(format!("{what}: more than 200 presettings"));
    }
    for (name, kv) in p {
        crate::extlib::check_text(what, name, true, 20)?;
        crate::extlib::check_number(what, *kv, 0.0, 10_000.0)?;
    }
    Ok(())
}

fn keep_presets(p: Vec<(String, f64)>) -> &'static [(&'static str, f64)] {
    crate::extlib::keep_list(
        p.into_iter()
            .map(|(n, kv)| (crate::extlib::keep(n), kv))
            .collect(),
    )
}

fn presets_file(p: &[(&str, f64)]) -> Vec<(String, f64)> {
    p.iter().map(|(n, kv)| (n.to_string(), *kv)).collect()
}

impl crate::extlib::Device for HerzValve {
    type File = ValveFile;

    fn code(&self) -> &str {
        self.id
    }

    fn from_file(f: ValveFile) -> Result<Self, String> {
        use crate::extlib::{check_text as text, keep};
        crate::extlib::check_code(&f.id)?;
        if !creabim_core::mep::VALVE_KINDS
            .iter()
            .any(|k| k.code == f.kind)
        {
            return Err(format!("the valve kind \"{}\" is not known", f.kind));
        }
        text("name", &f.name, true, 200)?;
        text("cat", &f.cat, false, 60)?;
        crate::extlib::check_source(&f.source)?;
        if f.media.is_empty()
            || f.media
                .iter()
                .any(|m| !["voda", "ukur", "chlad"].contains(&m.as_str()))
        {
            return Err("the media must be voda, ukur or chlad (\"media\")".into());
        }
        check_presets("presets", &f.presets)?;
        if f.sizes.is_empty() || f.sizes.len() > 30 {
            return Err("a valve must have 1 to 30 sizes (\"sizes\")".into());
        }
        for (i, z) in f.sizes.iter().enumerate() {
            let at = |w: &str| format!("sizes[{i}].{w}");
            crate::extlib::check_number(&at("dn"), z.dn as f64, 6.0, 1000.0)?;
            if i > 0 && z.dn <= f.sizes[i - 1].dn {
                return Err(format!("sizes[{i}]: the sizes must rise (dn)"));
            }
            text(&at("code"), &z.code, false, 60)?;
            crate::extlib::check_number(&at("kvs"), z.kvs, 0.0, 10_000.0)?;
            check_presets(&at("presets"), &z.presets)?;
        }
        let sizes: Vec<HerzSize> = f
            .sizes
            .into_iter()
            .map(|z| HerzSize {
                dn: z.dn,
                code: keep(z.code),
                kvs: z.kvs,
                presets: keep_presets(z.presets),
            })
            .collect();
        Ok(HerzValve {
            id: keep(f.id),
            kind: keep(f.kind),
            name: keep(f.name),
            cat: keep(f.cat),
            media: crate::extlib::keep_list(f.media.into_iter().map(keep).collect()),
            presets: keep_presets(f.presets),
            sizes: crate::extlib::keep_list(sizes),
            source: keep(f.source),
        })
    }

    fn to_file(&self) -> ValveFile {
        ValveFile {
            id: self.id.into(),
            kind: self.kind.into(),
            name: self.name.into(),
            cat: self.cat.into(),
            media: self.media.iter().map(|m| m.to_string()).collect(),
            presets: presets_file(self.presets),
            sizes: self
                .sizes
                .iter()
                .map(|z| SizeFile {
                    dn: z.dn,
                    code: z.code.into(),
                    kvs: z.kvs,
                    presets: presets_file(z.presets),
                })
                .collect(),
            source: self.source.into(),
        }
    }

    /// A valve in place of a built-in one stays the same kind and keeps
    /// every size and presetting a project may have chosen.
    fn keeps(&self, old: &Self) -> Result<(), String> {
        if self.kind != old.kind {
            return Err("the valve kind differs from the built-in valve".into());
        }
        for z in old.sizes {
            let Some(n) = self.sizes.iter().find(|x| x.dn == z.dn) else {
                return Err(format!(
                    "the size DN {} of the built-in valve is missing: a project may have chosen it",
                    z.dn
                ));
            };
            for (p, _) in old.presets_of(z) {
                if !self.presets_of(n).iter().any(|x| x.0 == *p) {
                    return Err(format!(
                        "the presetting {p} of the built-in valve is missing: a project may have chosen it"
                    ));
                }
            }
        }
        Ok(())
    }

    fn same(&self, old: &Self) -> bool {
        HerzValve {
            source: old.source,
            ..*self
        } == *old
    }
}

/// HERZ's default for a valve kind on a medium: the thermostatic valve
/// with stepless presetting TS-98-V, the STRÖMAX MS balancing valve up
/// to DN 20 (STRÖMAX GM above), else the first of the kind.
pub fn default_for(kind: &str, medium: &str, dn: u32) -> Option<&'static HerzValve> {
    let pick = match (kind, medium) {
        // TS-98-V is in the program in DN 15 only: DN 10 takes TS-90-V
        ("termostaticky", "ukur") if dn <= 10 => Some("HZ-TS90V"),
        ("termostaticky", "ukur") => Some("HZ-TS98V"),
        ("spiatocka", "ukur") => Some("HZ-RL5"),
        ("vyvazovaci", "ukur" | "chlad") if dn <= 20 => Some("HZ-STROMAX-MS"),
        ("vyvazovaci", "ukur" | "chlad") => Some("HZ-STROMAX-4217GM"),
        _ => None,
    };
    pick.and_then(by_id).or_else(|| {
        all()
            .iter()
            .find(|h| h.kind == kind && h.media.contains(&medium))
    })
}

/// The HERZ 4011 circulation controller for water coming back at
/// `return_c`: the lowest setpoint (52, 55, 58 °C) not below it, else 58.
pub fn circulation_valve(return_c: f64) -> &'static HerzValve {
    let id = ["HZ-4011-52", "HZ-4011-55", "HZ-4011-58"]
        .into_iter()
        .find(|id| id[8..].parse::<f64>().is_ok_and(|t| t + 1e-9 >= return_c))
        .unwrap_or("HZ-4011-58");
    by_id(id).expect("HERZ 4011 listed")
}

/// The DN of a valve on a pipe: the nominal size nearest the pipe's
/// inner diameter (George 2026-11-29: the DN written is about the inner
/// diameter, 16 × 2,0 → DN 10; steel ⅜" 12,5 → 10, Cu 15 × 1 → 15).
pub fn dn_for(_outer_mm: f64, inner_mm: f64) -> u32 {
    [10u32, 15, 20, 25, 32, 40, 50, 65, 80, 100]
        .into_iter()
        .min_by(|a, b| {
            (*a as f64 - inner_mm)
                .abs()
                .total_cmp(&(*b as f64 - inner_mm).abs())
        })
        .unwrap_or(10)
}

impl HerzValve {
    /// The size for `dn`: the next larger, else the largest.
    pub fn size_for(&self, dn: u32) -> &'static HerzSize {
        self.sizes
            .iter()
            .find(|s| s.dn >= dn)
            .unwrap_or(&self.sizes[self.sizes.len() - 1])
    }
    /// The presettings of a size.
    pub fn presets_of(&self, s: &HerzSize) -> &'static [(&'static str, f64)] {
        if s.presets.is_empty() {
            self.presets
        } else {
            s.presets
        }
    }
}

/// The loss, kPa, of `q` m³/h through `kv`.
pub fn dp_kpa(q_m3h: f64, kv: f64) -> f64 {
    if kv <= 0.0 {
        0.0
    } else {
        (q_m3h / kv).powi(2) * 100.0
    }
}

/// A presetting chosen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pick {
    pub preset: &'static str,
    pub kv: f64,
    /// The kv the throttling asks for.
    pub kv_req: f64,
    /// The loss at the presetting chosen, kPa.
    pub dp_kpa: f64,
    /// Even the smallest presetting throttles too little.
    pub under: bool,
    /// Wide open: the circuit is the critical one.
    pub open: bool,
}

/// The presetting for `q` m³/h to lose `dp` kPa, as HERZ's programs:
/// kv = Q / √(Δp / 100), the largest kv no more than it (the valve
/// throttles at least what is asked); under the smallest, the smallest.
pub fn pick(presets: &'static [(&'static str, f64)], q_m3h: f64, dp: f64) -> Option<Pick> {
    let kv_req = if dp > 0.0 {
        q_m3h / (dp / 100.0).sqrt()
    } else {
        f64::INFINITY
    };
    let mut sorted: Vec<&(&str, f64)> = presets.iter().collect();
    sorted.sort_by(|a, b| a.1.total_cmp(&b.1));
    let first = **sorted.first()?;
    let last = **sorted.last()?;
    // HERZ's program rounds the kv asked for to hundredths before it
    // looks the presetting up
    let kv_round = (kv_req * 100.0).round() / 100.0;
    let (p, under) = sorted
        .iter()
        .rev()
        .find(|x| x.1 <= kv_round + 1e-9)
        .map_or((first, true), |x| (**x, false));
    Some(Pick {
        preset: p.0,
        kv: p.1,
        kv_req,
        dp_kpa: dp_kpa(q_m3h, p.1),
        under,
        open: kv_req > last.1 * 1.0001,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// HERZ's program "Nastavenie STRÖMAX MS a TS-98-V": 80 kPa and
    /// 660 l/h ask kv 0,74, presetting 3 on the MS and 6 on the TS-98-V.
    #[test]
    fn presettings_come_out_as_herzs_program_gives_them() {
        let ms = by_id("HZ-STROMAX-MS").unwrap();
        let ts = by_id("HZ-TS98V").unwrap();
        assert_eq!(pick(ms.presets, 0.66, 80.0).unwrap().preset, "3");
        assert_eq!(pick(ts.presets, 0.66, 80.0).unwrap().preset, "6");
    }

    /// HERZ data sheet TS-90-V, issue 0711, p. 4: kv at 2 K, presettings 1-9.
    #[test]
    fn ts_90_v_keeps_all_nine_presettings_of_the_data_sheet() {
        let ts = by_id("HZ-TS90V").unwrap();
        let kv: Vec<f64> = ts.presets.iter().map(|p| p.1).collect();
        assert_eq!(kv, [0.03, 0.05, 0.09, 0.15, 0.2, 0.25, 0.32, 0.4, 0.55]);
        assert_eq!(ts.presets.last().unwrap().0, "9");
    }

    #[test]
    fn the_presetting_throttles_at_least_what_is_asked() {
        let ts = by_id("HZ-TS98V").unwrap();
        let s = ts.size_for(15);
        assert_eq!(s.code, "1 7217 67");
        let p = ts.presets_of(s);
        // 100 l/h to lose 10 kPa: kv 0,316, so presetting 1,5 (0,252)
        let k = pick(p, 0.1, 10.0).unwrap();
        assert!((k.kv_req - 0.316).abs() < 0.001);
        assert_eq!(
            (k.preset, k.kv, k.under, k.open),
            ("1,5", 0.252, false, false)
        );
        assert!(k.dp_kpa >= 10.0);
        // nothing to throttle: wide open
        let k = pick(p, 0.1, 0.0).unwrap();
        assert_eq!((k.preset, k.open), ("6", true));
        // too much: the smallest, flagged
        assert!(pick(p, 0.01, 500.0).unwrap().under);
        // a STRÖMAX GM keeps presettings by size
        let gm = by_id("HZ-STROMAX-4217GM").unwrap();
        assert_eq!(gm.presets_of(gm.size_for(25))[0], ("2", 1.7));
        assert_eq!(
            default_for("vyvazovaci", "ukur", 15).unwrap().id,
            "HZ-STROMAX-MS"
        );
        assert_eq!(
            default_for("vyvazovaci", "ukur", 32).unwrap().id,
            "HZ-STROMAX-4217GM"
        );
        assert_eq!(dn_for(16.0, 12.0), 10);
        assert_eq!(dn_for(18.0, 14.0), 15);
        assert_eq!(dn_for(15.0, 13.0), 15);
        assert_eq!(dn_for(26.0, 20.0), 20);
    }
}
