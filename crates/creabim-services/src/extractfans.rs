//! Forced extraction of single rooms by their own fans (a bathroom run
//! now and then, a windowless plant room run all the time): the fans
//! makers sell with their characteristic curves, and the check of every
//! fan drawn on an exhaust duct: the air its room needs, the pressure
//! its ducts, bends, valve and outlet take, the point the fan really
//! runs at, and the undercut of the door the air comes in by.
//!
//! STN 73 4301:2005 čl. 4.2.2.8 recommends forced extraction for rooms
//! with a WC and bathrooms; it gives no flow, so the room's own need is
//! taken (its type's, [`creabim_core::roomtype`], or the flow typed on
//! the valve).

use crate::{airbalance, ductsizing, heatloss};
use creabim_core::mep::{Pipe, SystemKind, Valve};
use creabim_core::{ElementId, ElementKind, Model, OpeningKind};
use glam::{DVec2, DVec3};

const RHO: f64 = 1.2;
/// How near two ends must be to join, m.
const JOIN: f64 = 0.02;

/// One speed of a fan: its maker's data and its curve, static pressure
/// (Pa) against flow (m³/h), flow rising.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Speed {
    pub name: &'static str,
    pub rpm: f64,
    /// Flow blowing free (0 Pa), m³/h.
    pub q_free: f64,
    pub watts: f64,
    pub curve: &'static [(f64, f64)],
}

impl Speed {
    /// The static pressure the fan gives at `q` m³/h, Pa; 0 past its
    /// curve. Below the curve's first point it holds that point's
    /// pressure (the maker draws nothing lower).
    pub fn pressure(&self, q: f64) -> f64 {
        let c = self.curve;
        if q <= c[0].0 {
            return c[0].1;
        }
        for w in c.windows(2) {
            let ((q0, p0), (q1, p1)) = (w[0], w[1]);
            if q <= q1 {
                return p0 + (p1 - p0) * (q - q0) / (q1 - q0);
            }
        }
        0.0
    }
}

/// A fan a maker sells.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fan {
    /// Its id, as a valve keeps it in `product`.
    pub id: &'static str,
    pub maker: &'static str,
    pub name: &'static str,
    /// In the ceiling or a wall of the room (it is the room's grille
    /// too), or in the duct.
    pub in_room: bool,
    pub dn: f64,
    pub speeds: &'static [Speed],
    /// What it is, as the maker says: controls, protection, noise.
    pub about: &'static str,
    /// Price without VAT and its currency, where a shop shows it.
    pub price: Option<(f64, &'static str)>,
    pub source: &'static str,
}

/// The first clause of a maker's description ("Potrubný diagonálny
/// ventilátor Ø100, 230 V, …"), with the diameter if it has none.
fn generic_of(about: &str, dn: f64) -> Option<String> {
    let head = about.split(", ").next()?.split(" (").next()?.trim();
    if head.is_empty() {
        return None;
    }
    Some(if head.contains('Ø') {
        head.to_string()
    } else {
        format!("{head} Ø{dn:.0}")
    })
}

impl Fan {
    /// What it is without its maker, for the bill.
    pub fn generic(&self) -> String {
        let s = &self.speeds[0];
        let base = generic_of(self.about, self.dn)
            .unwrap_or_else(|| format!("Ventilátor Ø{:.0}", self.dn));
        format!(
            "{base}, voľný prietok {:.0} m³/h, príkon {:.0} W",
            s.q_free, s.watts
        )
    }

    pub fn speed(&self, name: Option<&str>) -> &'static Speed {
        name.and_then(|n| self.speeds.iter().find(|s| s.name == n))
            .unwrap_or(&self.speeds[0])
    }
}

/// The fans, Soler & Palau (sold in Slovakia and Czechia). Curves read
/// off the makers' charts, every 4 m³/h.
pub const FANS: &[Fan] = &[
    Fan {
        id: "SP-TD160-100-SILENT",
        maker: "Soler & Palau",
        name: "TD-160/100 N SILENT",
        in_room: false,
        dn: 100.0,
        speeds: &[
            Speed {
                name: "VO",
                rpm: 2400.0,
                q_free: 180.0,
                watts: 29.0,
                curve: &[
                    (4.0, 108.0),
                    (8.0, 103.7),
                    (12.0, 99.0),
                    (16.0, 94.5),
                    (20.0, 89.3),
                    (24.0, 84.2),
                    (32.0, 73.8),
                    (40.0, 66.1),
                    (48.0, 62.4),
                    (56.0, 59.9),
                    (64.0, 58.9),
                    (72.0, 58.9),
                    (80.0, 58.7),
                    (88.0, 57.2),
                    (96.0, 55.2),
                    (104.0, 53.7),
                    (112.0, 52.6),
                    (120.0, 50.6),
                    (128.0, 46.3),
                    (136.0, 39.6),
                    (144.0, 32.5),
                    (152.0, 25.7),
                    (160.0, 18.1),
                    (168.0, 11.3),
                    (176.0, 3.0),
                    (180.0, 0.0),
                ],
            },
            Speed {
                name: "NO",
                rpm: 2220.0,
                q_free: 150.0,
                watts: 18.0,
                curve: &[
                    (4.0, 88.0),
                    (8.0, 84.2),
                    (12.0, 79.7),
                    (16.0, 75.4),
                    (20.0, 70.7),
                    (24.0, 66.4),
                    (32.0, 58.0),
                    (40.0, 52.1),
                    (48.0, 49.2),
                    (56.0, 47.9),
                    (64.0, 47.2),
                    (72.0, 46.1),
                    (80.0, 43.8),
                    (88.0, 41.8),
                    (96.0, 39.6),
                    (104.0, 36.7),
                    (112.0, 32.7),
                    (120.0, 26.3),
                    (128.0, 19.2),
                    (136.0, 11.2),
                    (144.0, 5.3),
                    (152.0, 0.0),
                ],
            },
        ],
        about: "Potrubný diagonálny ventilátor Ø100, 230 V, 2 otáčky (VO 0,17 A, NO 0,11 A), tepelná ochrana, IP44, 1,4 kg, -20 až +40 °C; ovládanie spínačom s dobehom alebo hygrostatom (príslušenstvo)",
        price: Some((70.43, "€")),
        source: "S&P katalóg MIXVENT-TD Silent 160–1000 (elektrodesign.cz), krivka TD-160/100 N SILENT; cena czvzduchotechnika.cz 11/2026, prepočet z CZK kurzom ECB 24,435 CZK/EUR z 25. 11. 2026",
    },
    Fan {
        id: "SP-SILENT100-CHZ",
        maker: "Soler & Palau",
        name: "SILENT-100 CHZ",
        in_room: true,
        dn: 100.0,
        speeds: &[Speed {
            name: "",
            rpm: 2400.0,
            q_free: 95.0,
            watts: 8.0,
            curve: &[
                (20.0, 39.7),
                (24.0, 38.0),
                (28.0, 35.8),
                (32.0, 33.5),
                (36.0, 30.4),
                (38.0, 26.8),
                (40.0, 24.9),
                (48.0, 24.1),
                (56.0, 24.7),
                (60.0, 24.4),
                (64.0, 23.8),
                (68.0, 22.2),
                (72.0, 19.9),
                (76.0, 16.7),
                (80.0, 13.3),
                (84.0, 9.5),
                (88.0, 5.4),
                (92.0, 0.8),
                (93.0, 0.0),
            ],
        }],
        about: "Stropný / stenový axiálny ventilátor Ø100 s hygrostatom a dobehom 1–30 min, spätná klapka, guľôčkové ložiská, 230 V, IP45, 0,57 kg; 26,5 dB(A) v 3 m na strane sania",
        price: Some((197.52, "€")),
        source: "S&P list SILENT 100 (kvelektro.cz), krivka SILENT-100 (czvzduchotechnika.cz); cena czvzduchotechnika.cz 11/2026, prepočet z CZK kurzom ECB 24,435 CZK/EUR z 25. 11. 2026",
    },
    Fan {
        id: "SP-TD250-100-SILENT",
        maker: "Soler & Palau",
        name: "TD-250/100 SILENT",
        in_room: false,
        dn: 100.0,
        speeds: &[
            Speed {
                name: "VO",
                rpm: 2110.0,
                q_free: 250.0,
                watts: 27.0,
                curve: &[
                    (0.0, 136.6),
                    (10.0, 130.5),
                    (20.0, 124.4),
                    (30.0, 118.3),
                    (40.0, 112.4),
                    (50.0, 106.7),
                    (60.0, 101.3),
                    (70.0, 96.5),
                    (80.0, 91.9),
                    (90.0, 87.6),
                    (100.0, 83.3),
                    (110.0, 79.1),
                    (120.0, 74.9),
                    (130.0, 70.6),
                    (140.0, 66.4),
                    (150.0, 62.3),
                    (160.0, 58.0),
                    (170.0, 52.9),
                    (180.0, 46.7),
                    (190.0, 40.4),
                    (200.0, 34.5),
                    (210.0, 29.0),
                    (220.0, 23.0),
                    (230.0, 15.8),
                    (240.0, 7.3),
                    (247.6, 0.0),
                ],
            },
            Speed {
                name: "NO",
                rpm: 1680.0,
                q_free: 200.0,
                watts: 21.0,
                curve: &[
                    (0.0, 101.1),
                    (10.0, 95.0),
                    (20.0, 89.0),
                    (30.0, 83.4),
                    (40.0, 78.5),
                    (50.0, 74.3),
                    (60.0, 70.9),
                    (70.0, 67.2),
                    (80.0, 63.2),
                    (90.0, 58.9),
                    (100.0, 54.2),
                    (110.0, 49.8),
                    (120.0, 45.8),
                    (130.0, 41.7),
                    (140.0, 36.3),
                    (150.0, 29.6),
                    (160.0, 23.1),
                    (170.0, 17.0),
                    (180.0, 11.3),
                    (190.0, 5.7),
                    (200.3, 0.0),
                ],
            },
        ],
        about: "Potrubný diagonálny ventilátor Ø100 s hlukovým absorbérom, 230 V, 2 otáčky (VO 0,12 A, NO 0,10 A), -20 až +40 °C, 5,4 kg; regulátor REB 1 / REV 1,5, prepínač otáčok COM 2 alebo REGUL 2",
        price: Some((212.36, "€")),
        source: "S&P katalóg MIXVENT-TD Silent 160–1000 (elektrodesign.cz, kvelektro.cz), krivka TD-250/100 SILENT (vektor PDF); cena czvzduchotechnika.cz 11/2026, prepočet z CZK kurzom ECB 24,435 CZK/EUR z 25. 11. 2026",
    },
    Fan {
        id: "SP-TD350-125-SILENT",
        maker: "Soler & Palau",
        name: "TD-350/125 SILENT",
        in_room: false,
        dn: 125.0,
        speeds: &[
            Speed {
                name: "VO",
                rpm: 2100.0,
                q_free: 330.0,
                watts: 27.0,
                curve: &[
                    (0.0, 132.4),
                    (15.0, 125.6),
                    (30.0, 118.9),
                    (45.0, 112.5),
                    (60.0, 106.4),
                    (75.0, 100.7),
                    (90.0, 95.6),
                    (105.0, 91.3),
                    (120.0, 88.2),
                    (135.0, 85.8),
                    (150.0, 83.1),
                    (165.0, 79.6),
                    (180.0, 75.7),
                    (195.0, 71.7),
                    (210.0, 67.4),
                    (225.0, 61.7),
                    (240.0, 53.7),
                    (255.0, 44.6),
                    (270.0, 36.2),
                    (285.0, 28.0),
                    (300.0, 19.5),
                    (315.0, 10.3),
                    (330.5, 0.0),
                ],
            },
            Speed {
                name: "NO",
                rpm: 1650.0,
                q_free: 260.0,
                watts: 21.0,
                curve: &[
                    (0.0, 99.3),
                    (15.0, 91.3),
                    (30.0, 84.7),
                    (45.0, 79.3),
                    (60.0, 74.9),
                    (75.0, 71.1),
                    (90.0, 67.4),
                    (105.0, 63.6),
                    (120.0, 59.5),
                    (135.0, 54.9),
                    (150.0, 50.0),
                    (165.0, 45.3),
                    (180.0, 40.4),
                    (195.0, 34.9),
                    (210.0, 27.7),
                    (225.0, 18.8),
                    (240.0, 9.4),
                    (254.5, 0.0),
                ],
            },
        ],
        about: "Potrubný diagonálny ventilátor Ø125 s hlukovým absorbérom, 230 V, 2 otáčky (VO 0,12 A, NO 0,10 A), -20 až +40 °C, 5 kg; regulátor REB 1 / REV 1,5, prepínač otáčok COM 2 alebo REGUL 2",
        price: Some((229.02, "€")),
        source: "S&P katalóg MIXVENT-TD Silent 160–1000 (elektrodesign.cz, kvelektro.cz), krivka TD-350/125 SILENT (vektor PDF); cena czvzduchotechnika.cz 11/2026, prepočet z CZK kurzom ECB 24,435 CZK/EUR z 25. 11. 2026",
    },
];

/// The fan a shared branch of several rooms is designed with.
pub const CENTRAL_FAN: &str = "SP-TD350-125-SILENT";

/// Every fan: the built-in ones ([`FANS`]) and after them those of the
/// element library (`ventilatory`), read once.
pub fn fans() -> &'static [Fan] {
    static ALL: std::sync::OnceLock<&'static [Fan]> = std::sync::OnceLock::new();
    ALL.get_or_init(|| crate::extlib::devices(crate::extlib::FANS, FANS))
}

/// Every extract valve: [`VALVES`] and the library's (`ventily-vzt`).
pub fn valves() -> &'static [Accessory] {
    static ALL: std::sync::OnceLock<&'static [Accessory]> = std::sync::OnceLock::new();
    ALL.get_or_init(|| crate::extlib::devices(crate::extlib::AIR_VALVES, VALVES))
}

/// Every outlet: [`OUTLETS`] and the library's (`vyustenia`).
pub fn outlets() -> &'static [Accessory] {
    static ALL: std::sync::OnceLock<&'static [Accessory]> = std::sync::OnceLock::new();
    ALL.get_or_init(|| crate::extlib::devices(crate::extlib::AIR_OUTLETS, OUTLETS))
}

/// One speed of a fan as the element library holds it.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpeedFile {
    /// Its name ("VO", "NO"); may be left out for a fan of one speed.
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub rpm: f64,
    /// Flow blowing free (0 Pa), m³/h.
    pub q_free: f64,
    #[serde(default)]
    pub watts: f64,
    /// Static pressure (Pa) against flow (m³/h), flow rising.
    pub curve: Vec<(f64, f64)>,
}

/// A fan as the element library holds it (`ventilatory/<id>.json`).
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FanFile {
    pub id: String,
    pub maker: String,
    pub name: String,
    /// In the ceiling or a wall of the room, else in the duct.
    #[serde(default)]
    pub in_room: bool,
    pub dn: f64,
    pub speeds: Vec<SpeedFile>,
    #[serde(default)]
    pub about: String,
    /// Price and its currency (€ only).
    #[serde(default)]
    pub price: Option<(f64, String)>,
    pub source: String,
}

/// An extract valve or an outlet as the element library holds it.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AccessoryFile {
    pub id: String,
    pub maker: String,
    pub name: String,
    pub dn: f64,
    /// Pressure loss (Pa) against flow (m³/h), flow rising.
    #[serde(default)]
    pub loss: Vec<(f64, f64)>,
    #[serde(default)]
    pub about: String,
    /// Sound power LwA dB(A) against flow (m³/h), flow rising.
    #[serde(default)]
    pub noise: Vec<(f64, f64)>,
    #[serde(default)]
    pub price: Option<(f64, String)>,
    pub source: String,
}

fn price_of(p: Option<(f64, String)>) -> Option<(f64, &'static str)> {
    p.map(|(v, c)| (v, crate::extlib::keep(c)))
}

fn price_file(p: Option<(f64, &'static str)>) -> Option<(f64, String)> {
    p.map(|(v, c)| (v, c.to_string()))
}

impl crate::extlib::Device for Fan {
    type File = FanFile;

    fn code(&self) -> &str {
        self.id
    }

    fn from_file(f: FanFile) -> Result<Self, String> {
        use crate::extlib::{check_number as num, check_text as text, keep};
        crate::extlib::check_code(&f.id)?;
        text("maker", &f.maker, true, 200)?;
        text("name", &f.name, true, 200)?;
        text("about", &f.about, false, 1000)?;
        crate::extlib::check_source(&f.source)?;
        crate::extlib::check_price(&f.price)?;
        num("dn", f.dn, 10.0, 2000.0)?;
        if f.speeds.is_empty() || f.speeds.len() > 10 {
            return Err("a fan must have 1 to 10 speeds (\"speeds\")".into());
        }
        let mut speeds = vec![];
        let named = f.speeds.len() > 1;
        for (i, sp) in f.speeds.into_iter().enumerate() {
            let at = |w: &str| format!("speeds[{i}].{w}");
            text(&at("name"), &sp.name, named, 40)?;
            num(&at("rpm"), sp.rpm, 0.0, 100_000.0)?;
            num(&at("qFree"), sp.q_free, 0.1, 100_000.0)?;
            num(&at("watts"), sp.watts, 0.0, 100_000.0)?;
            crate::extlib::check_curve(&at("curve"), &sp.curve, 100_000.0, 100_000.0)?;
            speeds.push(Speed {
                name: keep(sp.name),
                rpm: sp.rpm,
                q_free: sp.q_free,
                watts: sp.watts,
                curve: crate::extlib::keep_list(sp.curve),
            });
        }
        Ok(Fan {
            id: keep(f.id),
            maker: keep(f.maker),
            name: keep(f.name),
            in_room: f.in_room,
            dn: f.dn,
            speeds: crate::extlib::keep_list(speeds),
            about: keep(f.about),
            price: price_of(f.price),
            source: keep(f.source),
        })
    }

    fn to_file(&self) -> FanFile {
        FanFile {
            id: self.id.into(),
            maker: self.maker.into(),
            name: self.name.into(),
            in_room: self.in_room,
            dn: self.dn,
            speeds: self
                .speeds
                .iter()
                .map(|s| SpeedFile {
                    name: s.name.into(),
                    rpm: s.rpm,
                    q_free: s.q_free,
                    watts: s.watts,
                    curve: s.curve.to_vec(),
                })
                .collect(),
            about: self.about.into(),
            price: price_file(self.price),
            source: self.source.into(),
        }
    }

    /// A fan in place of a built-in one stays where it was (in the room
    /// or in the duct), of its size, and keeps every speed a valve may
    /// name.
    fn keeps(&self, old: &Self) -> Result<(), String> {
        if self.in_room != old.in_room || (self.dn - old.dn).abs() > 1e-6 {
            return Err("the size or the place (inRoom) differs from the built-in fan".into());
        }
        for s in old.speeds {
            if !self.speeds.iter().any(|x| x.name == s.name) {
                return Err(format!(
                    "the speed {} of the built-in fan is missing: a project may have chosen it",
                    s.name
                ));
            }
        }
        Ok(())
    }

    fn same(&self, old: &Self) -> bool {
        Fan {
            source: old.source,
            ..*self
        } == *old
    }
}

impl crate::extlib::Device for Accessory {
    type File = AccessoryFile;

    fn code(&self) -> &str {
        self.id
    }

    fn from_file(f: AccessoryFile) -> Result<Self, String> {
        use crate::extlib::{check_number as num, check_text as text, keep};
        crate::extlib::check_code(&f.id)?;
        text("maker", &f.maker, true, 200)?;
        text("name", &f.name, true, 200)?;
        text("about", &f.about, false, 1000)?;
        crate::extlib::check_source(&f.source)?;
        crate::extlib::check_price(&f.price)?;
        num("dn", f.dn, 10.0, 2000.0)?;
        if !f.loss.is_empty() {
            crate::extlib::check_curve("loss", &f.loss, 100_000.0, 100_000.0)?;
        }
        if !f.noise.is_empty() {
            crate::extlib::check_curve("noise", &f.noise, 100_000.0, 200.0)?;
        }
        Ok(Accessory {
            id: keep(f.id),
            maker: keep(f.maker),
            name: keep(f.name),
            dn: f.dn,
            loss: crate::extlib::keep_list(f.loss),
            about: keep(f.about),
            noise: crate::extlib::keep_list(f.noise),
            price: price_of(f.price),
            source: keep(f.source),
        })
    }

    fn to_file(&self) -> AccessoryFile {
        AccessoryFile {
            id: self.id.into(),
            maker: self.maker.into(),
            name: self.name.into(),
            dn: self.dn,
            loss: self.loss.to_vec(),
            about: self.about.into(),
            noise: self.noise.to_vec(),
            price: price_file(self.price),
            source: self.source.into(),
        }
    }

    /// One in place of a built-in one keeps its size: the duct drawn to it.
    fn keeps(&self, old: &Self) -> Result<(), String> {
        if (self.dn - old.dn).abs() > 1e-6 {
            return Err("the size (dn) differs from the built-in one".into());
        }
        Ok(())
    }

    fn same(&self, old: &Self) -> bool {
        Accessory {
            source: old.source,
            ..*self
        } == *old
    }
}

pub fn fan(id: &str) -> Option<&'static Fan> {
    fans().iter().find(|f| f.id == id)
}

/// The fan a valve is: its product, else a fan in the room where it
/// stands at a duct's free end, else one in the duct.
pub fn fan_of(v: &Valve, free_end: bool) -> &'static Fan {
    v.product
        .as_deref()
        .and_then(fan)
        .unwrap_or(if free_end { &fans()[1] } else { &fans()[0] })
}

/// The electric power input of the fan `v` on its duct, W: its maker's
/// fastest speed (what its circuit must carry), the fan the check takes
/// for it ([`fan_of`]: in the room where it ends a duct alone).
pub fn fan_power(model: &Model, v: &Valve) -> Option<f64> {
    let pipe = v.host(model)?;
    let at = v.at(pipe);
    let end = (v.t <= 1e-6 || v.t >= 1.0 - 1e-6)
        && !model.iter().any(|e| match &e.kind {
            ElementKind::Pipe(p) if e.id != v.pipe && p.level == pipe.level => {
                p.start.distance(at) <= JOIN || p.end.distance(at) <= JOIN
            }
            _ => false,
        });
    fan_of(v, end)
        .speeds
        .iter()
        .map(|s| s.watts)
        .reduce(f64::max)
}

/// How the check is made.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Opts {
    /// The loss of one bend, ζ (designer's: the makers' fittings data
    /// for Spiro bends are not in the app yet).
    pub zeta_bend: f64,
    /// The loss of the extract valve, ζ on the duct's velocity.
    pub zeta_valve: f64,
    /// The outlet's loss, ζ on the duct's velocity (1 is the air leaving
    /// at the duct's speed, nothing for the hood).
    pub zeta_outlet: f64,
    /// Air velocity under the door it comes in by, m/s.
    pub transfer_v: f64,
}

impl Default for Opts {
    fn default() -> Self {
        Self {
            zeta_bend: 0.5,
            zeta_valve: 0.0,
            zeta_outlet: 1.0,
            transfer_v: 1.0,
        }
    }
}

/// Where the air of a fan comes in: an extract valve or the fan itself.
#[derive(Clone, Debug, PartialEq)]
pub struct Inlet {
    pub id: ElementId,
    pub room: Option<(ElementId, String, String)>,
    /// What its room needs from it, m³/h.
    pub need: f64,
    /// What it gets at the fan's working point, m³/h.
    pub flow: f64,
    pub length: f64,
    pub bends: u32,
    /// The door undercut its room needs, mm, and the door's width, m.
    pub undercut: Option<(f64, f64)>,
    /// What its valve must throttle beyond its own way's loss so the
    /// fan's air shares as the rooms need, Pa (0 on the worst way).
    pub throttle: f64,
    /// Its valve's sound power at the flow it gets, fully open, LwA
    /// dB(A), where the maker gives it.
    pub lwa: Option<f64>,
}

/// One fan checked.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub id: ElementId,
    pub fan: &'static Fan,
    pub speed: &'static Speed,
    pub inlets: Vec<Inlet>,
    pub need: f64,
    /// The ducts' loss at the need, Pa, and what the fan gives there.
    pub dp_need: f64,
    pub p_need: f64,
    /// Where the fan's curve meets the ducts': flow, m³/h, and pressure, Pa.
    pub q: f64,
    pub p: f64,
    /// An outlet (a hood or a free end) was found.
    pub outlet: bool,
    pub notes: Vec<String>,
}

impl Row {
    pub fn ok(&self) -> bool {
        self.outlet && self.need > 0.0 && self.q + 0.5 >= self.need
    }
}

struct Seg {
    a: usize,
    b: usize,
    d_mm: f64,
    /// The duct's nominal size (what it is sold as), mm.
    dn: f64,
    /// A round duct (Spiro), not a rectangular one.
    round: bool,
    len: f64,
    /// The duct (pipe element) it is a stretch of.
    pipe: ElementId,
}

/// A round duct's diameter for the friction, mm: a rectangular one's
/// equivalent.
fn diameter(p: &Pipe) -> f64 {
    match p.height_mm {
        Some(h) => {
            let w = p.nominal_mm;
            1.3 * (w * h).powf(0.625) / (w + h).powf(0.25)
        }
        None => {
            if p.inner_mm > 1.0 {
                p.inner_mm
            } else {
                p.nominal_mm
            }
        }
    }
}

/// The exhaust ducts as a graph: points, segments, what stands at each
/// point (the valves on them).
struct Graph {
    points: Vec<DVec3>,
    segs: Vec<Seg>,
    adj: Vec<Vec<usize>>,
    /// Valves on exhaust ducts: id, valve, its point, level.
    valves: Vec<(ElementId, Valve, usize, ElementId)>,
}

fn graph(model: &Model) -> Graph {
    graph_of(model, |p| p.kind() == SystemKind::AirExhaust)
}

/// The ducts `take` picks as a graph, with the valves on them.
fn graph_of(model: &Model, take: impl Fn(&Pipe) -> bool) -> Graph {
    let pipes: Vec<(ElementId, &Pipe, DVec3, DVec3)> = model
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::Pipe(p) if take(p) && p.length() > 1e-6 => {
                let z = DVec3::Z * model.level(p.level).map_or(0.0, |l| l.elevation);
                Some((e.id, p, p.start + z, p.end + z))
            }
            _ => None,
        })
        .collect();
    let valves: Vec<(ElementId, Valve, DVec3, ElementId)> = model
        .iter()
        .filter_map(|e| {
            let ElementKind::Valve(v) = &e.kind else {
                return None;
            };
            let (_, p, a, b) = pipes.iter().find(|p| p.0 == v.pipe)?;
            Some((e.id, v.clone(), a.lerp(*b, v.t.clamp(0.0, 1.0)), p.level))
        })
        .collect();
    let mut cuts: Vec<DVec3> = pipes.iter().flat_map(|p| [p.2, p.3]).collect();
    cuts.extend(valves.iter().map(|v| v.2));
    let mut points: Vec<DVec3> = vec![];
    let mut point = |p: DVec3| -> usize {
        if let Some(i) = points.iter().position(|q| q.distance(p) <= JOIN) {
            return i;
        }
        points.push(p);
        points.len() - 1
    };
    let mut segs = vec![];
    for (pid, p, a, b) in &pipes {
        let d = *b - *a;
        let len = d.length();
        let mut ts: Vec<f64> = cuts
            .iter()
            .filter_map(|q| {
                let t = (*q - *a).dot(d) / (len * len);
                (t * len > JOIN && (1.0 - t) * len > JOIN && (*a + d * t).distance(*q) <= JOIN)
                    .then_some(t)
            })
            .collect();
        ts.sort_by(f64::total_cmp);
        let mut at = *a;
        for t in ts.into_iter().chain([1.0]) {
            let to = a.lerp(*b, t);
            if at.distance(to) > JOIN {
                segs.push(Seg {
                    a: point(at),
                    b: point(to),
                    d_mm: diameter(p),
                    dn: if p.height_mm.is_none() && p.nominal_mm > 1.0 {
                        p.nominal_mm
                    } else {
                        diameter(p)
                    },
                    round: p.height_mm.is_none(),
                    len: at.distance(to),
                    pipe: *pid,
                });
            }
            at = to;
        }
    }
    let valves = valves
        .into_iter()
        .map(|(id, v, at, level)| (id, v, point(at), level))
        .collect();
    let mut adj = vec![vec![]; points.len()];
    for (k, s) in segs.iter().enumerate() {
        adj[s.a].push(k);
        adj[s.b].push(k);
    }
    Graph {
        points,
        segs,
        adj,
        valves,
    }
}

impl Graph {
    /// The segments from `from` to `to` in order, by breadth first.
    fn path(&self, from: usize, to: usize) -> Option<Vec<usize>> {
        let mut prev: Vec<Option<usize>> = vec![None; self.points.len()];
        let mut seen = vec![false; self.points.len()];
        let mut queue = std::collections::VecDeque::from([from]);
        seen[from] = true;
        while let Some(i) = queue.pop_front() {
            if i == to {
                let mut out = vec![];
                let mut at = to;
                while let Some(k) = prev[at] {
                    out.push(k);
                    let s = &self.segs[k];
                    at = if s.a == at { s.b } else { s.a };
                }
                out.reverse();
                return Some(out);
            }
            for &k in &self.adj[i] {
                let s = &self.segs[k];
                let j = if s.a == i { s.b } else { s.a };
                if !seen[j] {
                    seen[j] = true;
                    prev[j] = Some(k);
                    queue.push_back(j);
                }
            }
        }
        None
    }

    fn reach(&self, from: usize) -> Vec<bool> {
        let mut seen = vec![false; self.points.len()];
        let mut stack = vec![from];
        seen[from] = true;
        while let Some(i) = stack.pop() {
            for &k in &self.adj[i] {
                let s = &self.segs[k];
                let j = if s.a == i { s.b } else { s.a };
                if !seen[j] {
                    seen[j] = true;
                    stack.push(j);
                }
            }
        }
        seen
    }

    /// The bends along a path: where the way turns more than 30°.
    fn bends(&self, from: usize, path: &[usize]) -> u32 {
        let mut at = from;
        let mut dirs = vec![];
        for &k in path {
            let s = &self.segs[k];
            let to = if s.a == at { s.b } else { s.a };
            dirs.push((self.points[to] - self.points[at]).normalize_or_zero());
            at = to;
        }
        dirs.windows(2)
            .filter(|w| w[0].dot(w[1]) < 30f64.to_radians().cos())
            .count() as u32
    }
}

fn dynamic(q: f64, d_mm: f64) -> f64 {
    let v = ductsizing::velocity(q, d_mm.max(1.0));
    RHO * v * v / 2.0
}

/// The room a point of level `level` stands in.
fn room_at(model: &Model, level: ElementId, at: DVec2) -> Option<(ElementId, String, String)> {
    model.iter().find_map(|e| {
        let ElementKind::Room(r) = &e.kind else {
            return None;
        };
        if r.level != level {
            return None;
        }
        let shape = creabim_core::room::shape_of(model, r)?;
        creabim_core::polygon::contains(&shape.outline, at)
            .then(|| (e.id, r.number.clone(), e.name.clone()))
    })
}

/// The doors of a room: their widths, m.
fn doors_of(model: &Model, room: ElementId) -> Vec<f64> {
    let Some(ElementKind::Room(r)) = model.get(room).map(|e| &e.kind) else {
        return vec![];
    };
    let Some(shape) = creabim_core::room::shape_of(model, r) else {
        return vec![];
    };
    let mut out = vec![];
    for e in model.iter() {
        let ElementKind::Opening(o) = &e.kind else {
            continue;
        };
        if o.kind != OpeningKind::Door {
            continue;
        }
        let Some(ElementKind::Wall(w)) = model.get(o.host).map(|h| &h.kind) else {
            continue;
        };
        if w.level != r.level {
            continue;
        }
        let along = (w.end - w.start).normalize_or_zero();
        let mid = w.start + along * (o.offset + o.width / 2.0);
        let d = w.thickness / 2.0 + 0.15;
        let n = along.perp();
        if creabim_core::polygon::contains(&shape.outline, mid + n * d)
            || creabim_core::polygon::contains(&shape.outline, mid - n * d)
        {
            out.push(o.width);
        }
    }
    out
}

/// What a room needs taken out, m³/h: its type's flow, else its air
/// change (the heat loss's least air).
fn room_need(model: &Model, ho: &heatloss::Opts, room: ElementId) -> f64 {
    heatloss::building(model, ho)
        .rooms
        .iter()
        .find(|r| r.id == room)
        .map_or(0.0, |r| r.v_min.round())
}

/// Every fan on the exhaust ducts, checked.
pub fn check(model: &Model, ho: &heatloss::Opts, o: &Opts) -> Vec<Row> {
    let g = graph(model);
    let mut out = vec![];
    for (fid, fv, fat, flevel) in g.valves.iter().filter(|v| v.1.kind == "ventilator") {
        let free_end = g.adj[*fat].len() == 1;
        let fan = fan_of(fv, free_end);
        let speed = fan.speed(fv.preset.as_deref());
        let reach = g.reach(*fat);
        let mut notes = vec![];
        // the outlet: a hood, else the highest free end with nothing on it
        let hood_v = g
            .valves
            .iter()
            .find(|v| v.1.kind == "vyfukVzt" && reach[v.2]);
        let hood = hood_v.map(|v| v.2);
        let hood_acc = hood_v.and_then(|v| v.1.product.as_deref()).and_then(valve);
        let taken: Vec<usize> = g.valves.iter().map(|v| v.2).collect();
        let outlet = hood.or_else(|| {
            (0..g.points.len())
                .filter(|&i| reach[i] && g.adj[i].len() == 1 && !taken.contains(&i))
                .max_by(|&i, &j| g.points[i].z.total_cmp(&g.points[j].z))
        });
        if let Some(a) = hood_acc.filter(|a| a.loss.is_empty()) {
            notes.push(format!(
                "{}: výrobca nedáva tlakovú stratu v číslach, počítaná ako výtok z potrubia (ζ {}).",
                a.name, o.zeta_outlet
            ));
        }
        if hood.is_none() && outlet.is_some() {
            notes.push("Výfuk: voľný koniec potrubia (bez hlavice).".to_string());
        }
        // the inlets: extract valves, else the fan in the room
        let mut ins: Vec<(ElementId, usize, ElementId, Option<f64>)> = g
            .valves
            .iter()
            .filter(|v| v.1.kind == "vyustO" && reach[v.2])
            .map(|v| (v.0, v.2, v.3, v.1.flow_m3h))
            .collect();
        if ins.is_empty() && fan.in_room {
            ins.push((*fid, *fat, *flevel, fv.flow_m3h));
        }
        if ins.is_empty() {
            notes.push("Na potrubí ventilátora nie je odvodný ventil ani mriežka.".to_string());
        }
        if fan.in_room && !free_end {
            notes.push(format!(
                "{} sa osádza do stropu alebo steny miestnosti: má stáť na konci potrubia.",
                fan.name
            ));
        }
        let mut inlets = vec![];
        let mut paths = vec![];
        for (id, at, level, given) in &ins {
            let p = g.points[*at];
            let room = room_at(model, *level, p.truncate());
            let need = given.unwrap_or_else(|| {
                if *id == *fid {
                    room.as_ref().map_or(0.0, |r| room_need(model, ho, r.0))
                } else {
                    airbalance::terminal_flow(model, ho, *id)
                }
            });
            let path = outlet.and_then(|to| g.path(*at, to)).unwrap_or_default();
            let length: f64 = path.iter().map(|&k| g.segs[k].len).sum();
            let bends = g.bends(*at, &path);
            let undercut = room.as_ref().and_then(|r| {
                let doors = doors_of(model, r.0);
                let w: f64 = doors.iter().sum();
                (w > 0.0 && need > 0.0).then(|| (need / 3600.0 / o.transfer_v / w * 1000.0, w))
            });
            if room.is_none() {
                notes.push("Odvodné miesto nestojí v žiadnej miestnosti.".to_string());
            } else if need <= 0.0 {
                notes.push(format!(
                    "Miestnosť {} nemá potrebu odvodu: nastavte jej typ (napr. Práčovňa) alebo prietok na ventile.",
                    room.as_ref().map_or(String::new(), |r| r.1.clone())
                ));
            }
            if room.is_some() && undercut.is_none() && need > 0.0 {
                notes
                    .push("Miestnosť nemá dvere: náhradný vzduch treba priviesť inak.".to_string());
            }
            inlets.push(Inlet {
                id: *id,
                room,
                need,
                flow: 0.0,
                length,
                bends,
                undercut,
                throttle: 0.0,
                lwa: None,
            });
            paths.push((*at, path));
        }
        let need: f64 = inlets.iter().map(|i| i.need).sum();
        let n = inlets.len().max(1) as f64;
        let share: Vec<f64> = inlets
            .iter()
            .map(|i| if need > 0.0 { i.need / need } else { 1.0 / n })
            .collect();
        // how much of the fan's air each segment carries
        let mut part = vec![0.0; g.segs.len()];
        for (k, (_, path)) in paths.iter().enumerate() {
            for &s in path {
                part[s] += share[k];
            }
        }
        let is_fan: Vec<bool> = inlets.iter().map(|i| i.id == *fid).collect();
        let accs: Vec<Option<&Accessory>> = ins
            .iter()
            .map(|i| {
                g.valves
                    .iter()
                    .find(|v| v.0 == i.0)
                    .and_then(|v| v.1.product.as_deref())
                    .and_then(valve)
            })
            .collect();
        for a in accs.iter().flatten().filter(|a| a.loss.is_empty()) {
            let n = format!(
                "{}: výrobca dáva tlakovú stratu len grafom, počítaná ζ {} (zadajte v okne).",
                a.name, o.zeta_valve
            );
            if !notes.contains(&n) {
                notes.push(n);
            }
        }
        let each = |q: f64| -> Vec<f64> {
            paths
                .iter()
                .enumerate()
                .map(|(k, (from, path))| {
                    let mut dp = 0.0;
                    let mut at = *from;
                    let mut last: Option<DVec3> = None;
                    for &s in path {
                        let seg = &g.segs[s];
                        let qs = q * part[s];
                        dp += ductsizing::friction(qs, seg.d_mm) * seg.len;
                        let to = if seg.a == at { seg.b } else { seg.a };
                        let dir = (g.points[to] - g.points[at]).normalize_or_zero();
                        if last.is_some_and(|l| l.dot(dir) < 30f64.to_radians().cos()) {
                            dp += o.zeta_bend * dynamic(qs, seg.d_mm);
                        }
                        last = Some(dir);
                        at = to;
                    }
                    let first = path.first().map(|&s| (q * part[s], g.segs[s].d_mm));
                    let lastseg = path.last().map(|&s| (q * part[s], g.segs[s].d_mm));
                    if let Some((_, d)) = first {
                        if !is_fan[k] {
                            let qi = q * share[k];
                            dp += match accs[k].filter(|a| !a.loss.is_empty()) {
                                Some(a) => a.dp(qi),
                                None => o.zeta_valve * dynamic(qi, d),
                            };
                        }
                    }
                    if let Some((qs, d)) = lastseg {
                        dp += match hood_acc.filter(|a| !a.loss.is_empty()) {
                            Some(a) => a.dp(qs),
                            None => o.zeta_outlet * dynamic(qs, d),
                        };
                    }
                    dp
                })
                .collect()
        };
        let system = |q: f64| -> f64 { each(q).into_iter().fold(0.0, f64::max) };
        // where the curves meet: the fan falls, the ducts rise
        let (mut lo, mut hi) = (0.0, speed.q_free);
        for _ in 0..60 {
            let mid = (lo + hi) / 2.0;
            if speed.pressure(mid) > system(mid) {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        let q = if outlet.is_some() && !ins.is_empty() {
            lo
        } else {
            0.0
        };
        let (dp_need, p_need) = (system(need), speed.pressure(need));
        // what each valve must take up so the air shares as the rooms
        // need: the worst way's loss less its own, at the need
        let at_need = each(need);
        for (k, i) in inlets.iter_mut().enumerate() {
            i.flow = (q * share[k]).round();
            i.throttle = at_need.get(k).map_or(0.0, |own| dp_need - own);
            i.lwa = accs.get(k).copied().flatten().and_then(|a| a.lwa(i.flow));
        }
        if outlet.is_none() {
            notes.push("Potrubie nemá výfuk von (hlavicu ani voľný koniec).".to_string());
        }
        if need > 0.0 && q > need * 1.3 {
            notes.push(format!(
                "{} {}: dáva {:.0} m³/h pri potrebe {:.0} m³/h; priškrťte tanierovým ventilom (menšie x) alebo zvoľte nižšie otáčky.",
                fan.name, speed.name, q, need
            ));
        }
        out.push(Row {
            id: *fid,
            fan,
            speed,
            dp_need,
            p_need,
            need,
            q,
            p: speed.pressure(q),
            outlet: outlet.is_some(),
            inlets,
            notes,
        });
    }
    out
}

/// One duct of a fan's ducts recalculated as drawn.
#[derive(Clone, Debug, PartialEq)]
pub struct DuctRow {
    pub id: ElementId,
    /// The fan whose ducts it is.
    pub fan: ElementId,
    pub name: String,
    pub system: String,
    pub length: f64,
    /// The most air its stretches carry at the rooms' need, m³/h.
    pub flow: f64,
    /// It carries one room's air only (a branch's velocity applies).
    pub branch: bool,
    /// The diameter drawn and the one the recalculation gives, mm.
    pub drawn_mm: f64,
    pub new_mm: f64,
    /// The velocity, m/s, and the friction, Pa/m, in the new diameter.
    pub v: f64,
    pub r_pa_m: f64,
}

/// A fan's ducts recalculated as drawn (George 2026-12-05: his route
/// stays, only the sizes follow the air): the ducts' diameters, the
/// valves and the roof outlet in those sizes.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Recalc {
    pub ducts: Vec<DuctRow>,
    /// Valves (extract valves, roof outlets) given another size of
    /// product: the valve and the product's id.
    pub products: Vec<(ElementId, String)>,
    pub notes: Vec<String>,
}

impl Recalc {
    /// The ducts whose diameter changes.
    pub fn changed(&self) -> impl Iterator<Item = &DuctRow> {
        self.ducts
            .iter()
            .filter(|d| (d.new_mm - d.drawn_mm).abs() > 0.5)
    }
    /// Nothing to change in the model.
    pub fn is_settled(&self) -> bool {
        self.changed().next().is_none() && self.products.is_empty()
    }
}

/// The extract valve of `dn` mm (at least) for a branch: of the maker of
/// `now` where it makes one, with its loss in numbers where there is one.
fn valve_for(want: f64, now: Option<&Accessory>) -> &'static Accessory {
    let fits = |a: &&Accessory| a.dn >= want - 1.0;
    let best = |maker: Option<&str>| {
        valves()
            .iter()
            .filter(fits)
            .filter(|a| maker.is_none_or(|m| a.maker == m))
            .min_by(|a, b| {
                a.dn.total_cmp(&b.dn)
                    .then(a.loss.is_empty().cmp(&b.loss.is_empty()))
            })
    };
    now.and_then(|n| best(Some(n.maker)))
        .or_else(|| {
            valves()
                .iter()
                .filter(fits)
                .filter(|a| !a.loss.is_empty())
                .min_by(|a, b| a.dn.total_cmp(&b.dn))
        })
        .or_else(|| best(None))
        .unwrap_or(&valves()[0])
}

/// Every fan's ducts recalculated as they are drawn (nothing moved): the
/// air each duct carries at the rooms' need, a branch of one room as
/// wide as its extract valve for the branch velocity, a duct of more
/// rooms by the main velocity and never narrower than a branch it takes,
/// from the fan on at least the fan's size (STN EN 1506 series,
/// [`ductsizing::Limits`]); the extract valves and the roof outlet in
/// the size of their duct.
pub fn recalc(model: &Model, ho: &heatloss::Opts, limits: ductsizing::Limits) -> Recalc {
    let g = graph(model);
    let rows = check(model, ho, &Opts::default());
    let (main_v, branch_v) = limits.of_system("VZO");
    let mut out = Recalc::default();
    let mut seen_pipe: Vec<ElementId> = vec![];
    for r in &rows {
        let Some(&(_, _, fat, _)) = g.valves.iter().find(|v| v.0 == r.id) else {
            continue;
        };
        let reach = g.reach(fat);
        // the outlet as the check found it: the hood, else the highest free end
        let taken: Vec<usize> = g.valves.iter().map(|v| v.2).collect();
        let hood = g
            .valves
            .iter()
            .find(|v| v.1.kind == "vyfukVzt" && reach[v.2]);
        let Some(outlet) = hood.map(|v| v.2).or_else(|| {
            (0..g.points.len())
                .filter(|&i| reach[i] && g.adj[i].len() == 1 && !taken.contains(&i))
                .max_by(|&i, &j| g.points[i].z.total_cmp(&g.points[j].z))
        }) else {
            continue;
        };
        let inlets: Vec<&Inlet> = r.inlets.iter().filter(|i| i.id != r.id).collect();
        if inlets.is_empty() || r.need <= 0.0 {
            continue;
        }
        let many = inlets.len() > 1;
        // each inlet's way to the outlet, the stretches past the fan
        // marked, and its valve's size
        let mut on: Vec<Vec<usize>> = vec![vec![]; g.segs.len()];
        let mut past_fan = vec![false; g.segs.len()];
        let mut branch_mm = vec![0.0; inlets.len()];
        for (k, i) in inlets.iter().enumerate() {
            let Some(&(_, ref v, at, _)) = g.valves.iter().find(|v| v.0 == i.id) else {
                continue;
            };
            let Some(path) = g.path(at, outlet) else {
                continue;
            };
            let now = v.product.as_deref().and_then(valve);
            let want = ductsizing::round_for(i.need, branch_v).max(100.0);
            let acc = valve_for(want, now);
            branch_mm[k] = acc.dn;
            if now.is_none_or(|n| n.id != acc.id) {
                out.products.push((i.id, acc.id.to_string()));
            }
            let mut p = at;
            let mut fan_seen = p == fat;
            for s in path {
                past_fan[s] |= fan_seen;
                on[s].push(k);
                let seg = &g.segs[s];
                p = if seg.a == p { seg.b } else { seg.a };
                fan_seen |= p == fat;
            }
        }
        // each duct: the widest its stretches need
        let mut by_pipe: Vec<DuctRow> = vec![];
        for (s, ks) in on.iter().enumerate() {
            if ks.is_empty() {
                continue;
            }
            let seg = &g.segs[s];
            let q: f64 = ks.iter().map(|&k| inlets[k].need).sum();
            let widest = ks.iter().map(|&k| branch_mm[k]).fold(100.0, f64::max);
            let branch = many && ks.len() == 1;
            let mut d = if branch {
                widest
            } else {
                ductsizing::round_for(q, main_v).max(widest)
            };
            if past_fan[s] {
                d = d.max(r.fan.dn);
            }
            match by_pipe.iter_mut().find(|x| x.id == seg.pipe) {
                Some(x) => {
                    x.flow = x.flow.max(q);
                    x.new_mm = x.new_mm.max(d);
                    x.branch &= branch;
                    x.length += seg.len;
                }
                None => {
                    let Some(e) = model.get(seg.pipe) else {
                        continue;
                    };
                    let ElementKind::Pipe(p) = &e.kind else {
                        continue;
                    };
                    by_pipe.push(DuctRow {
                        id: seg.pipe,
                        fan: r.id,
                        name: e.name.clone(),
                        system: p.system.clone(),
                        length: seg.len,
                        flow: q,
                        branch,
                        drawn_mm: p.nominal_mm,
                        new_mm: d,
                        v: 0.0,
                        r_pa_m: 0.0,
                    });
                }
            }
        }
        for x in by_pipe.iter_mut() {
            if let Some(Pipe {
                height_mm: Some(_), ..
            }) = model.get(x.id).and_then(|e| match &e.kind {
                ElementKind::Pipe(p) => Some(p),
                _ => None,
            }) {
                // a rectangular duct stays as drawn
                x.new_mm = x.drawn_mm;
                out.notes.push(format!(
                    "{}: štvorhranné potrubie sa ponecháva, ako je nakreslené.",
                    x.name
                ));
            }
            x.v = ductsizing::velocity(x.flow, x.new_mm.max(1.0));
            x.r_pa_m = ductsizing::friction(x.flow, x.new_mm.max(1.0));
        }
        // the roof outlet in its duct's size
        if let Some((hid, hv, hat, _)) = hood {
            let d = g.adj[*hat]
                .iter()
                .filter_map(|&s| by_pipe.iter().find(|x| x.id == g.segs[s].pipe))
                .map(|x| x.new_mm)
                .fold(0.0, f64::max);
            let now = hv.product.as_deref().and_then(valve);
            if d > 0.0 {
                let pick = now
                    .and_then(|n| n.sizes().into_iter().find(|a| (a.dn - d).abs() < 1.0))
                    .or_else(|| outlets().iter().find(|o| (o.dn - d).abs() < 1.0));
                match pick {
                    Some(a) if now.is_none_or(|n| n.id != a.id) => {
                        out.products.push((*hid, a.id.to_string()))
                    }
                    Some(_) => {}
                    None => out.notes.push(format!(
                        "Strešný výfuk Ø{d:.0}: v aplikácii nie je výrobok tejto veľkosti, doplňte ho."
                    )),
                }
            }
        }
        for x in by_pipe {
            if !seen_pipe.contains(&x.id) {
                seen_pipe.push(x.id);
                out.ducts.push(x);
            }
        }
    }
    out
}

/// An extract valve or a roof outlet a maker sells, with its pressure
/// loss against flow (Pa, m³/h, flow rising).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Accessory {
    pub id: &'static str,
    pub maker: &'static str,
    pub name: &'static str,
    pub dn: f64,
    pub loss: &'static [(f64, f64)],
    pub about: &'static str,
    /// Its sound power radiated into the room, LwA dB(A), against flow
    /// (m³/h, rising), as the maker's calculator gives it.
    pub noise: &'static [(f64, f64)],
    pub price: Option<(f64, &'static str)>,
    pub source: &'static str,
}

impl Accessory {
    /// Its sound power at `q` m³/h, LwA dB(A), between the maker's points;
    /// none outside them.
    pub fn lwa(&self, q: f64) -> Option<f64> {
        let c = self.noise;
        let (first, last) = (c.first()?, c.last()?);
        if q < first.0 - 1e-9 || q > last.0 + 1e-9 {
            return None;
        }
        c.windows(2)
            .find(|w| q <= w[1].0 + 1e-9)
            .map(|w| {
                let ((q0, l0), (q1, l1)) = (w[0], w[1]);
                l0 + (l1 - l0) * (q - q0) / (q1 - q0)
            })
            .or(Some(first.1))
    }

    /// "Dalap PS protidažďová strieška Ø160": maker, name and, for a
    /// product sold in sizes under one name, its size.
    /// What it is without its maker, for the bill: the plate valve's
    /// general name where its curves are known, else what the maker says
    /// it is.
    pub fn generic(&self) -> String {
        if let Some(v) = crate::airvalves::get(self.id) {
            return v.name.to_string();
        }
        generic_of(self.about, self.dn).unwrap_or_else(|| self.title())
    }

    pub fn title(&self) -> String {
        let dn = format!("{:.0}", self.dn);
        if self.name.contains(&dn) {
            format!("{} {}", self.maker, self.name)
        } else {
            format!("{} {} Ø{dn}", self.maker, self.name)
        }
    }

    /// The sizes the same product comes in (itself among them), smallest
    /// first.
    pub fn sizes(&self) -> Vec<&'static Accessory> {
        let mut v: Vec<_> = valves()
            .iter()
            .chain(outlets())
            .filter(|a| a.maker == self.maker && a.name == self.name)
            .collect();
        v.sort_by(|a, b| a.dn.total_cmp(&b.dn));
        v
    }
    /// Its loss at `q` m³/h, Pa: between its points straight, past them
    /// with the square of the flow.
    pub fn dp(&self, q: f64) -> f64 {
        let c = self.loss;
        if c.is_empty() || q <= 0.0 {
            return 0.0;
        }
        if q <= c[0].0 {
            return c[0].1 * (q / c[0].0).powi(2);
        }
        for w in c.windows(2) {
            let ((q0, p0), (q1, p1)) = (w[0], w[1]);
            if q <= q1 {
                return p0 + (p1 - p0) * (q - q0) / (q1 - q0);
            }
        }
        let (ql, pl) = c[c.len() - 1];
        pl * (q / ql).powi(2)
    }
}

/// Extract valves (ceiling disc valves).
pub const VALVES: &[Accessory] = &[
    Accessory {
        id: "SA-EFF-100-SW",
        maker: "Systemair",
        name: "EFF-100-SW tanierový ventil odvodný",
        dn: 100.0,
        // read off the maker's chart "EFF-100-SW Pressure drop" (vector
        // curve of the PDF), setting +10 mm = fully open
        loss: &[
            (47.1, 10.7),
            (55.0, 14.6),
            (62.5, 18.7),
            (70.3, 23.4),
            (77.9, 28.8),
            (84.6, 33.6),
            (90.4, 38.4),
            (96.2, 43.4),
            (103.9, 50.3),
            (110.1, 56.6),
            (117.4, 63.9),
            (124.0, 71.2),
            (130.5, 78.9),
        ],
        about: "Kovový odvodný tanierový ventil (pozinkovaný plech, RAL 9003), Ø A 100, Ø B 135 mm, 0,2 kg; montážny rámček RF-BOR-C-100; strata pri nastavení +10 mm (úplne otvorený), pri 0 mm napr. 80 m³/h ≈ 76 Pa; LwA 25/30/35 dB pri 52/73/90 m³/h",
        // Systemair DESIGN calculator, gap +10 mm (fully open), read
        // 2026-12-05; its pressure drops match the handbook's curve above
        noise: &[(50.0, 24.0), (70.0, 29.0), (90.0, 35.0), (110.0, 40.0), (130.0, 45.0)],
        price: Some((7.10, "€ bez DPH")),
        source: "Systemair, EFF handbook 2023-08 (A-EFF_DATASHEET_ENG_GLO_HANDBOOK_EFF_202308.pdf), str. 9 graf EFF-100-SW; hluk LwA a cenníková cena: Systemair DESIGN, design.systemair.com katalóg EFF, výpočet pri medzere +10 mm, č. výrobku 161775 (2026-12-05)",
    },
    Accessory {
        id: "SA-EFF-125-SW",
        maker: "Systemair",
        name: "EFF-125-SW tanierový ventil odvodný",
        dn: 125.0,
        // read off the maker's chart "EFF-125-SW Pressure drop" (vector
        // curve of the PDF), setting +10 mm = fully open
        loss: &[
            (62.8, 10.8),
            (67.0, 12.3),
            (71.5, 13.9),
            (74.7, 15.1),
            (79.0, 16.9),
            (84.9, 19.5),
            (88.9, 21.3),
            (93.5, 23.6),
            (97.1, 25.4),
            (100.7, 27.3),
            (105.9, 30.0),
            (110.9, 32.9),
            (114.9, 35.4),
            (119.0, 37.9),
            (122.6, 40.1),
            (126.1, 42.3),
            (131.8, 46.2),
            (136.0, 49.3),
            (140.2, 52.3),
            (146.8, 57.2),
            (153.4, 62.3),
            (159.7, 67.4),
            (165.5, 72.4),
            (171.8, 78.0),
            (178.2, 83.7),
            (184.0, 88.9),
            (189.9, 94.7),
            (196.0, 100.9),
            (199.0, 104.1),
        ],
        about: "Kovový odvodný tanierový ventil (pozinkovaný plech, RAL 9003), Ø 125; montážny rámček RF-BOR-C-125; strata pri nastavení +10 mm (úplne otvorený)",
        // Systemair DESIGN calculator, gap +10 mm (fully open), read
        // 2026-12-05; its pressure drops match the handbook's curve above
        noise: &[(70.0, 24.0), (90.0, 26.0), (110.0, 30.0), (130.0, 34.0), (140.0, 37.0), (170.0, 42.0)],
        price: Some((9.50, "€ bez DPH")),
        source: "Systemair, EFF handbook 2023-08 (A-EFF_DATASHEET_ENG_GLO_HANDBOOK_EFF_202308.pdf), str. 9 graf EFF-125-SW; hluk LwA a cenníková cena: Systemair DESIGN, design.systemair.com katalóg EFF, výpočet pri medzere +10 mm, č. výrobku 161776 (2026-12-05)",
    },
    Accessory {
    id: "ED-IT-PRO-100",
    maker: "Elektrodesign",
    name: "IT-PRO 100 tanierový ventil",
    dn: 100.0,
    // the maker gives the loss only as a chart (settings x = 6–17 mm)
    loss: &[],
    about: "Univerzálny plastový tanierový ventil (biele ABS) pre prívod aj odvod, s montážnym krúžkom do stropu alebo steny; Ø B 96, Ø C 152, Ø D 99, Ø G 146 mm; nastavenie vzdialenosti tanierika x = 6–17 mm",
    noise: &[],
    price: Some((6.02, "€ bez DPH")),
    source: "Elektrodesign katalóg IT-PRO (it-pro-en.pdf), e-shop elektrodesign.cz, kód AS100100010, 11/2026, prepočet z CZK kurzom ECB 24,435 CZK/EUR z 25. 11. 2026",
    },
];

/// Outlets to the outdoors: roof outlets and caps, and louvres through
/// a wall (George 2026-11-25).
pub const OUTLETS: &[Accessory] = &[Accessory {
    id: "KLOBER-ROVIA-KE0520",
    maker: "Klöber",
    name: "Rovia univerzálny strešný prestup DN100 (KE 0520)",
    dn: 100.0,
    // no loss data from the maker
    loss: &[],
    about: "Strešný odvetrávací prestup DN100 s hlavicou pre bežné betónové a pálené škridly, sklon strechy cca 20–50°",
    noise: &[],
    price: None,
    source: "Klöber Rovia, technický list (izomat.cz)",
},
Accessory {
    id: "DALAP-PS-100",
    maker: "Dalap",
    // one product in sizes: the same name, the size picked beside it
    name: "PS protidažďová strieška",
    dn: 100.0,
    // no loss data from the maker
    loss: &[],
    about: "Dalap PS 100: ochranná strieška na zakončenie vzduchotechnického potrubia na streche, pozinkovaný plech, -30 až +100 °C, 0,531 kg; kód 800610, EAN 4250622603592",
    noise: &[],
    price: Some((29.10, "€ s DPH")),
    source: "dalap.sk, Protidažďová strieška na zakončenie vzduchotechnického potrubia Ø 100 mm (Dalap PS 100), 11/2026",
},
Accessory {
    id: "DALAP-PS-125",
    maker: "Dalap",
    // one product in sizes: the same name, the size picked beside it
    name: "PS protidažďová strieška",
    dn: 125.0,
    // no loss data from the maker
    loss: &[],
    about: "Dalap PS 125: ochranná strieška na zakončenie vzduchotechnického potrubia na streche, pozinkovaný plech, -30 až +100 °C, 0,623 kg; kód 80028, EAN 4250622603172",
    noise: &[],
    price: Some((33.65, "€ s DPH")),
    source: "dalap.sk, Protidažďová strieška na zakončenie vzduchotechnického potrubia Ø 125 mm (Dalap PS 125), 11/2026",
},
Accessory {
    id: "DALAP-PS-150",
    maker: "Dalap",
    // one product in sizes: the same name, the size picked beside it
    name: "PS protidažďová strieška",
    dn: 150.0,
    // no loss data from the maker
    loss: &[],
    about: "Dalap PS 150: ochranná strieška na zakončenie vzduchotechnického potrubia na streche, pozinkovaný plech, -30 až +100 °C, 0,799 kg; kód 80029, EAN 4250622603189",
    noise: &[],
    price: Some((40.25, "€ s DPH")),
    source: "dalap.sk, Protidažďová strieška na zakončenie vzduchotechnického potrubia Ø 150 mm (Dalap PS 150), 11/2026",
},
Accessory {
    id: "DALAP-PS-160",
    maker: "Dalap",
    // one product in sizes: the same name, the size picked beside it
    name: "PS protidažďová strieška",
    dn: 160.0,
    // no loss data from the maker
    loss: &[],
    about: "Dalap PS 160: ochranná strieška na zakončenie vzduchotechnického potrubia na streche, pozinkovaný plech, -30 až +100 °C, 0,855 kg; kód 80030, EAN 4250622603196",
    noise: &[],
    price: Some((37.15, "€ s DPH")),
    source: "dalap.sk, Protidažďová strieška na zakončenie vzduchotechnického potrubia Ø 160 mm (Dalap PS 160), 11/2026",
},
Accessory {
    id: "DALAP-PS-200",
    maker: "Dalap",
    // one product in sizes: the same name, the size picked beside it
    name: "PS protidažďová strieška",
    dn: 200.0,
    // no loss data from the maker
    loss: &[],
    about: "Dalap PS 200: ochranná strieška na zakončenie vzduchotechnického potrubia na streche, pozinkovaný plech, -30 až +100 °C, 1,633 kg; kód 80031, EAN 4250622603202",
    noise: &[],
    price: Some((47.90, "€ s DPH")),
    source: "dalap.sk, Protidažďová strieška na zakončenie vzduchotechnického potrubia Ø 200 mm (Dalap PS 200), 11/2026",
},
Accessory {
    id: "DALAP-PS-250",
    maker: "Dalap",
    // one product in sizes: the same name, the size picked beside it
    name: "PS protidažďová strieška",
    dn: 250.0,
    // no loss data from the maker
    loss: &[],
    about: "Dalap PS 250: ochranná strieška na zakončenie vzduchotechnického potrubia na streche, pozinkovaný plech, -30 až +100 °C, 2,121 kg; kód 80034, EAN 4250622603219",
    noise: &[],
    price: Some((57.55, "€ s DPH")),
    source: "dalap.sk, Protidažďová strieška na zakončenie vzduchotechnického potrubia Ø 250 mm (Dalap PS 250), 11/2026",
},
Accessory {
    id: "DALAP-PS-315",
    maker: "Dalap",
    // one product in sizes: the same name, the size picked beside it
    name: "PS protidažďová strieška",
    dn: 315.0,
    // no loss data from the maker
    loss: &[],
    about: "Dalap PS 315: ochranná strieška na zakončenie vzduchotechnického potrubia na streche, pozinkovaný plech, -30 až +100 °C, 3,421 kg; kód 80038, EAN 4250622603226",
    noise: &[],
    price: Some((92.15, "€ s DPH")),
    source: "dalap.sk, Protidažďová strieška na zakončenie vzduchotechnického potrubia Ø 315 mm (Dalap PS 315), 11/2026",
},
Accessory {
    id: "DALAP-GP-102-BKF",
    maker: "Dalap",
    // through a wall: one product in sizes, the size picked beside it
    name: "GP BKF ASA protidažďová žalúzia so spätnou klapkou (fasáda)",
    dn: 100.0,
    // no loss data from the maker
    loss: &[],
    about: "Dalap GP 102 BKF ASA: mriežka so strieškou, prírubou a spätnou klapkou na stenu alebo do potrubia, 150×150 mm / Ø100, ASA plast biela RAL 9016, -40 až +90 °C, 0,225 kg; kód 2039, EAN 4250622873865",
    noise: &[],
    price: Some((6.15, "€ s DPH")),
    source: "dalap.sk, Plastová vetracia mriežka so strieškou a klapkou Dalap GP 102 BKF ASA, 150x150 mm / Ø 100 mm, 11/2026",
},
Accessory {
    id: "DALAP-GP-122-BKF",
    maker: "Dalap",
    // through a wall: one product in sizes, the size picked beside it
    name: "GP BKF ASA protidažďová žalúzia so spätnou klapkou (fasáda)",
    dn: 125.0,
    // no loss data from the maker
    loss: &[],
    about: "Dalap GP 122 BKF ASA: mriežka so strieškou, prírubou a spätnou klapkou na stenu alebo do potrubia, 150×150 mm / Ø125, ASA plast biela RAL 9016, -40 až +90 °C, 0,355 kg; kód 2040, EAN 4250622873872",
    noise: &[],
    price: Some((6.60, "€ s DPH")),
    source: "dalap.sk, Plastová vetracia mriežka so strieškou a klapkou Dalap GP 122 BKF ASA, 150x150 mm / Ø 125 mm, 11/2026",
},
Accessory {
    id: "DALAP-GP-152-BKF",
    maker: "Dalap",
    // through a wall: one product in sizes, the size picked beside it
    name: "GP BKF ASA protidažďová žalúzia so spätnou klapkou (fasáda)",
    dn: 160.0,
    // no loss data from the maker
    loss: &[],
    about: "Dalap GP 152 BKF ASA: mriežka so strieškou, prírubou a spätnou klapkou na stenu alebo do potrubia, 190×190 mm / Ø150–160, ASA plast biela RAL 9016, -40 až +90 °C, 0,385 kg; kód 2041, EAN 4250622652828",
    noise: &[],
    price: Some((10.85, "€ s DPH")),
    source: "dalap.sk, PVC vetracia mriežka so strieškou a klapkou Dalap GP BKF ASA, 190x190 mm / Ø 150-160 mm, 11/2026",
},
Accessory {
    id: "DALAP-GM-102-BKN",
    maker: "Dalap",
    // through a wall: one product in sizes, the size picked beside it
    name: "GM BKN nerezová protidažďová žalúzia so spätnou klapkou (fasáda)",
    dn: 100.0,
    // no loss data from the maker
    loss: &[],
    about: "Dalap GM 102 BKN: nerezová mriežka so strieškou, klapkou a prírubou na stenu, Ø100, -30 až +100 °C, 0,334 kg; kód 99336, EAN 4250622609075",
    noise: &[],
    price: Some((21.45, "€ s DPH")),
    source: "dalap.sk, Nerez vetracia mriežka Dalap GM 102 BKN so strieškou, klapkou a prírubou, Ø 100 mm, 11/2026",
},
Accessory {
    id: "DALAP-GM-122-BKN",
    maker: "Dalap",
    // through a wall: one product in sizes, the size picked beside it
    name: "GM BKN nerezová protidažďová žalúzia so spätnou klapkou (fasáda)",
    dn: 125.0,
    // no loss data from the maker
    loss: &[],
    about: "Dalap GM 122 BKN: nerezová mriežka so strieškou, klapkou a prírubou na stenu, Ø125, -30 až +100 °C, 0,456 kg; kód 99337, EAN 4250622609082",
    noise: &[],
    price: Some((28.85, "€ s DPH")),
    source: "dalap.sk, Nerez vetracia mriežka Dalap GM 122 BKN so strieškou, klapkou a prírubou, Ø 125 mm, 11/2026",
},
Accessory {
    id: "DALAP-GM-152-BKN",
    maker: "Dalap",
    // through a wall: one product in sizes, the size picked beside it
    name: "GM BKN nerezová protidažďová žalúzia so spätnou klapkou (fasáda)",
    dn: 150.0,
    // no loss data from the maker
    loss: &[],
    about: "Dalap GM 152 BKN: nerezová mriežka so strieškou, klapkou a prírubou na stenu, Ø150, -30 až +100 °C, 0,578 kg; kód 99338, EAN 4250622609150",
    noise: &[],
    price: Some((32.50, "€ s DPH")),
    source: "dalap.sk, Nerez vetracia mriežka Dalap GM 152 BKN so strieškou, klapkou a prírubou, Ø 150 mm, 11/2026",
}];

pub fn valve(id: &str) -> Option<&'static Accessory> {
    valves().iter().chain(outlets()).find(|a| a.id == id)
}

/// One line of the bill.
#[derive(Clone, Debug, PartialEq)]
pub struct BillLine {
    /// What its price is kept under in the project's own prices: the
    /// product's id, a duct's "spiro-<Ø>".
    pub key: String,
    pub name: String,
    pub qty: f64,
    pub unit: &'static str,
    /// The price used: the designer's where typed, else the catalogue's.
    pub price: Option<(f64, &'static str)>,
    /// The catalogue's price, as the shop shows it.
    pub catalogue: Option<(f64, &'static str)>,
    /// The price is the designer's own.
    pub own: bool,
    pub source: String,
}

/// The currency the designer's own prices are typed in.
pub const OWN_PRICE: &str = "€ bez DPH";

/// The key a metre of Spiro duct `d` mm is priced under.
pub fn duct_key(d: f64) -> String {
    format!("spiro-{d:.0}")
}

/// Where the Spiro duct prices are from.
pub const SPIRO_SOURCE: &str = "klimatizacia-vetranie.sk, Spiro potrubie 1 m (vzduchotechnické potrubie z pozinkovaného plechu), cena za 1 m rúry bez tvaroviek, 12/2026";

/// Price of 1 m of galvanised Spiro duct by Ø mm, € bez DPH as the shop
/// shows it next to the price with DPH (8,61 / 10,21 / 12,30 / 17,40 /
/// 20,66 / 24,78 € s DPH).
pub const SPIRO_PRICES: &[(f64, f64)] = &[
    (100.0, 7.00),
    (125.0, 8.30),
    (160.0, 10.00),
    (200.0, 14.15),
    (250.0, 16.80),
    (315.0, 20.15),
];

/// The catalogue price of 1 m of Spiro duct `d` mm, if the shop sells it.
pub fn spiro_price(d: f64) -> Option<(f64, &'static str)> {
    SPIRO_PRICES
        .iter()
        .find(|(dn, _)| (dn - d).abs() < 0.5)
        .map(|&(_, p)| (p, "€ bez DPH"))
}

/// Spiro fittings, € s DPH as klimatizacia-vetranie.sk lists them
/// (12/2026); the shop shows the price bez DPH as that / 1,23.
pub const SPIRO_FITTINGS_SOURCE: &str = "klimatizacia-vetranie.sk, Spiro tvarovky z pozinkovaného plechu, cenník 12/2026 (cena s DPH / 1,23 = bez DPH, ako ju ukazuje obchod)";
/// Koleno 90°, by Ø.
const SPIRO_BEND_90: &[(f64, f64)] = &[
    (100.0, 6.58),
    (125.0, 8.86),
    (160.0, 12.05),
    (200.0, 17.90),
    (250.0, 23.55),
    (315.0, 35.36),
];
/// Koleno 45°, by Ø.
const SPIRO_BEND_45: &[(f64, f64)] = &[
    (100.0, 5.41),
    (125.0, 6.27),
    (160.0, 8.61),
    (200.0, 10.76),
    (250.0, 18.39),
    (315.0, 24.48),
];
/// T-kus 90°, by Ø.
const SPIRO_TEE_90: &[(f64, f64)] = &[
    (100.0, 7.44),
    (125.0, 8.79),
    (160.0, 12.79),
    (200.0, 16.17),
    (250.0, 30.20),
    (315.0, 40.59),
];
/// T-kus 45°, by Ø.
const SPIRO_TEE_45: &[(f64, f64)] = &[
    (100.0, 15.87),
    (125.0, 16.61),
    (160.0, 21.40),
    (200.0, 31.30),
    (250.0, 38.68),
    (315.0, 56.58),
];
/// T-kus 90° redukovaný: main Ø, branch Ø.
const SPIRO_TEE_90_REDUCED: &[(f64, f64, f64)] = &[
    (125.0, 100.0, 11.50),
    (160.0, 100.0, 12.92),
    (160.0, 125.0, 14.02),
    (200.0, 125.0, 18.33),
    (200.0, 160.0, 20.05),
    (250.0, 200.0, 23.74),
    (250.0, 160.0, 26.32),
    (315.0, 200.0, 39.48),
    (315.0, 250.0, 42.31),
];
/// Prechod (reducer): larger Ø, smaller Ø.
const SPIRO_REDUCER: &[(f64, f64, f64)] = &[
    (100.0, 80.0, 5.72),
    (125.0, 100.0, 6.89),
    (160.0, 125.0, 7.50),
    (160.0, 100.0, 7.50),
    (150.0, 125.0, 8.24),
    (200.0, 160.0, 9.59),
    (200.0, 125.0, 9.59),
    (160.0, 150.0, 10.46),
    (250.0, 160.0, 11.62),
    (250.0, 200.0, 12.18),
    (315.0, 250.0, 16.91),
    (315.0, 200.0, 17.65),
    (225.0, 200.0, 18.88),
    (180.0, 160.0, 19.19),
    (280.0, 250.0, 19.80),
    (355.0, 315.0, 20.66),
];
/// Spojka na potrubie (pipe to pipe), by Ø.
const SPIRO_PIPE_COUPLING: &[(f64, f64)] = &[
    (100.0, 2.34),
    (125.0, 2.64),
    (160.0, 3.08),
    (200.0, 3.38),
    (250.0, 4.24),
    (315.0, 6.21),
];
/// Spojka na tvarovku (fitting to fitting), by Ø.
const SPIRO_FITTING_COUPLING: &[(f64, f64)] = &[
    (100.0, 2.52),
    (125.0, 2.95),
    (150.0, 3.08),
    (160.0, 3.20),
    (200.0, 3.69),
    (250.0, 5.29),
    (315.0, 5.84),
];
/// The length Spiro duct is sold in at that shop, m: a straight run
/// takes a pipe coupling every piece.
pub const SPIRO_PIECE_M: f64 = 1.0;

fn bez_dph(s_dph: f64) -> (f64, &'static str) {
    ((s_dph / 1.23 * 100.0).round() / 100.0, "€ bez DPH")
}

fn by_d(table: &[(f64, f64)], d: f64) -> Option<(f64, &'static str)> {
    table
        .iter()
        .find(|(dn, _)| (dn - d).abs() < 0.5)
        .map(|&(_, p)| bez_dph(p))
}

/// A Spiro reducer's price, € without VAT, where the shop lists it.
pub fn reducer_price(d: f64, b: f64) -> Option<f64> {
    by_dd(SPIRO_REDUCER, d, b).map(|p| p.0)
}

fn by_dd(table: &[(f64, f64, f64)], d: f64, b: f64) -> Option<(f64, &'static str)> {
    table
        .iter()
        .find(|(dn, bn, _)| (dn - d).abs() < 0.5 && (bn - b).abs() < 0.5)
        .map(|&(_, _, p)| bez_dph(p))
}

/// One kind of Spiro fitting counted from the drawn ducts.
#[derive(Clone, Debug, PartialEq)]
pub struct Fitting {
    pub key: String,
    pub name: String,
    pub qty: f64,
    pub price: Option<(f64, &'static str)>,
}

/// The Spiro fittings the round exhaust ducts `on` the fans take, read
/// from how they are drawn: a bend where the way turns (45° steps), a
/// tee where a duct joins another (90° or 45°, reduced where the shop
/// has it, else a full tee and a reducer), a reducer where Ø changes,
/// a pipe coupling between pieces of a straight run, and a fitting
/// coupling where two fittings meet with no pipe between. Valves, the
/// fan and the hood go straight into the duct. Only what `mine` takes
/// is counted: a fitting by the largest segment at it, a run's
/// couplings by the run.
fn fittings(g: &Graph, on: &[bool], mine: &dyn Fn(usize) -> bool) -> Vec<Fitting> {
    let mut out: Vec<Fitting> = vec![];
    let allow = std::cell::Cell::new(true);
    let mut put = |key: String, name: String, price: Option<(f64, &'static str)>, n: f64| {
        if n <= 0.0 || !allow.get() {
            return;
        }
        match out.iter_mut().find(|f| f.key == key) {
            Some(f) => f.qty += n,
            None => out.push(Fitting {
                key,
                name,
                qty: n,
                price,
            }),
        }
    };
    let bend = |put: &mut dyn FnMut(String, String, Option<(f64, &'static str)>, f64),
                d: f64,
                deg: f64| {
        let steps = (deg / 45.0).round().max(1.0) as u32;
        let (n90, n45) = (steps / 2, steps % 2);
        put(
            format!("spiro-koleno90-{d:.0}"),
            format!("Spiro koleno 90° Ø{d:.0}"),
            by_d(SPIRO_BEND_90, d),
            n90 as f64,
        );
        put(
            format!("spiro-koleno45-{d:.0}"),
            format!("Spiro koleno 45° Ø{d:.0}"),
            by_d(SPIRO_BEND_45, d),
            n45 as f64,
        );
    };
    let reducer =
        |put: &mut dyn FnMut(String, String, Option<(f64, &'static str)>, f64), a: f64, b: f64| {
            let (d, s) = if a >= b { (a, b) } else { (b, a) };
            if d - s < 0.5 {
                return;
            }
            put(
                format!("spiro-prechod-{d:.0}-{s:.0}"),
                format!("Spiro prechod Ø{d:.0}-{s:.0}"),
                by_dd(SPIRO_REDUCER, d, s),
                1.0,
            );
        };
    let valve_at: Vec<bool> = {
        let mut v = vec![false; g.points.len()];
        for (_, _, at, _) in &g.valves {
            v[*at] = true;
        }
        v
    };
    let round = |k: usize| g.segs[k].round && on[g.segs[k].a];
    let away = |i: usize, k: usize| {
        let s = &g.segs[k];
        let j = if s.a == i { s.b } else { s.a };
        (g.points[j] - g.points[i]).normalize_or_zero()
    };
    // what stands at each point: 0 nothing (the run goes on), 1 a
    // fitting, 2 an end, a valve or the fan
    let mut kind = vec![2u8; g.points.len()];
    for i in 0..g.points.len() {
        let ks: Vec<usize> = g.adj[i].iter().copied().filter(|&k| round(k)).collect();
        if ks.is_empty() {
            continue;
        }
        if valve_at[i] || ks.len() == 1 {
            continue;
        }
        let owner = ks.iter().copied().fold(ks[0], |b, k| {
            if g.segs[k].dn > g.segs[b].dn + 0.5 {
                k
            } else {
                b
            }
        });
        allow.set(mine(owner));
        if ks.len() == 2 {
            let (a, b) = (&g.segs[ks[0]], &g.segs[ks[1]]);
            let turn = (-away(i, ks[0]).dot(away(i, ks[1])))
                .clamp(-1.0, 1.0)
                .acos()
                .to_degrees();
            if turn < 10.0 {
                if (a.dn - b.dn).abs() < 0.5 {
                    kind[i] = 0;
                } else {
                    kind[i] = 1;
                    reducer(&mut put, a.dn, b.dn);
                }
            } else {
                kind[i] = 1;
                bend(&mut put, a.dn.max(b.dn), turn);
                reducer(&mut put, a.dn, b.dn);
            }
            continue;
        }
        kind[i] = 1;
        // the straightest pair is the main, the rest branch off it
        let mut best = (0, 1, 2.0);
        for x in 0..ks.len() {
            for y in x + 1..ks.len() {
                let c = away(i, ks[x]).dot(away(i, ks[y]));
                if c < best.2 {
                    best = (x, y, c);
                }
            }
        }
        let (ma, mb) = (&g.segs[ks[best.0]], &g.segs[ks[best.1]]);
        let main = ma.dn.max(mb.dn);
        reducer(&mut put, ma.dn, mb.dn);
        let along = (away(i, ks[best.0]) - away(i, ks[best.1])).normalize_or_zero();
        for (n, &k) in ks.iter().enumerate() {
            if n == best.0 || n == best.1 {
                continue;
            }
            let b = g.segs[k].dn;
            let off = away(i, k)
                .dot(along)
                .abs()
                .clamp(0.0, 1.0)
                .acos()
                .to_degrees();
            if off < 67.5 {
                put(
                    format!("spiro-t45-{main:.0}"),
                    format!("Spiro T-kus 45° Ø{main:.0}"),
                    by_d(SPIRO_TEE_45, main),
                    1.0,
                );
                reducer(&mut put, main, b);
            } else if (main - b).abs() < 0.5 {
                put(
                    format!("spiro-t90-{main:.0}"),
                    format!("Spiro T-kus 90° Ø{main:.0}"),
                    by_d(SPIRO_TEE_90, main),
                    1.0,
                );
            } else if let Some(p) = by_dd(SPIRO_TEE_90_REDUCED, main, b) {
                put(
                    format!("spiro-t90-{main:.0}-{b:.0}"),
                    format!("Spiro T-kus 90° redukovaný Ø{main:.0}-{b:.0}-{main:.0}"),
                    Some(p),
                    1.0,
                );
            } else {
                put(
                    format!("spiro-t90-{main:.0}"),
                    format!("Spiro T-kus 90° Ø{main:.0}"),
                    by_d(SPIRO_TEE_90, main),
                    1.0,
                );
                reducer(&mut put, main, b);
            }
        }
    }
    // straight runs: segments joined where nothing stands
    let mut seen = vec![false; g.segs.len()];
    for k0 in 0..g.segs.len() {
        if seen[k0] || !round(k0) {
            continue;
        }
        seen[k0] = true;
        let mut len = g.segs[k0].len;
        let mut ends = vec![];
        for start in [g.segs[k0].a, g.segs[k0].b] {
            let (mut i, mut k) = (start, k0);
            while kind[i] == 0 {
                let Some(&n) = g.adj[i].iter().find(|&&n| n != k && round(n)) else {
                    break;
                };
                if seen[n] {
                    break;
                }
                seen[n] = true;
                len += g.segs[n].len;
                let s = &g.segs[n];
                i = if s.a == i { s.b } else { s.a };
                k = n;
            }
            ends.push(kind[i]);
        }
        let d = g.segs[k0].dn;
        allow.set(mine(k0));
        if len < 0.15 && ends.iter().all(|&e| e == 1) {
            put(
                format!("spiro-spojka-tv-{d:.0}"),
                format!("Spiro spojka na tvarovku Ø{d:.0}"),
                by_d(SPIRO_FITTING_COUPLING, d),
                1.0,
            );
            continue;
        }
        let pieces = (len / SPIRO_PIECE_M - 0.05).ceil().max(1.0);
        put(
            format!("spiro-spojka-{d:.0}"),
            format!("Spiro spojka na potrubie Ø{d:.0}"),
            by_d(SPIRO_PIPE_COUPLING, d),
            pieces - 1.0,
        );
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

/// The bill of the extracts, read from the model: fans, valves and
/// outlets by their product, and the ducts the fans are on.
pub fn bill(model: &Model) -> Vec<BillLine> {
    let g = graph(model);
    let own = model.project_info().map(|(_, p)| &p.prices);
    let mut lines: Vec<BillLine> = vec![];
    let mut add = |key: &str,
                   name: String,
                   unit: &'static str,
                   qty: f64,
                   catalogue: Option<(f64, &'static str)>,
                   source: &str| {
        if let Some(l) = lines.iter_mut().find(|l| l.name == name) {
            l.qty += qty;
        } else {
            let mine = own.and_then(|m| m.get(key)).copied();
            lines.push(BillLine {
                key: key.to_string(),
                name,
                qty,
                unit,
                price: mine.map(|p| (p, OWN_PRICE)).or(catalogue),
                catalogue,
                own: mine.is_some(),
                source: source.to_string(),
            });
        }
    };
    let mut on = vec![false; g.points.len()];
    for (_, v, at, _) in &g.valves {
        match v.kind.as_str() {
            "ventilator" => {
                let f = fan_of(v, g.adj[*at].len() == 1);
                add(
                    f.id,
                    f.generic(),
                    "ks",
                    1.0,
                    f.price,
                    &crate::recuperation::reference(
                        &format!("{} {}", f.maker, f.name),
                        "",
                        f.source,
                    ),
                );
                for (i, r) in g.reach(*at).into_iter().enumerate() {
                    on[i] |= r;
                }
            }
            "vyustO" | "vyfukVzt" => {
                if let Some(a) = v.product.as_deref().and_then(valve) {
                    add(
                        a.id,
                        a.generic(),
                        "ks",
                        1.0,
                        a.price,
                        &crate::recuperation::reference(&a.title(), "", a.source),
                    );
                }
            }
            _ => {}
        }
    }
    let mut by_dn: Vec<(f64, f64)> = vec![];
    for s in &g.segs {
        if on[s.a] {
            match by_dn.iter_mut().find(|x| (x.0 - s.dn).abs() < 0.5) {
                Some(x) => x.1 += s.len,
                None => by_dn.push((s.dn, s.len)),
            }
        }
    }
    by_dn.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (d, l) in by_dn {
        add(
            &duct_key(d),
            format!("Potrubie Spiro Ø{d:.0} (pozink, STN EN 1506), bez tvaroviek"),
            "m",
            l,
            spiro_price(d),
            &format!("dĺžka z modelu; cena: {SPIRO_SOURCE}"),
        );
    }
    for f in fittings(&g, &on, &|_| true) {
        add(
            &f.key,
            f.name,
            "ks",
            f.qty,
            f.price,
            &format!("počet z nakresleného potrubia; cena: {SPIRO_FITTINGS_SOURCE}"),
        );
    }
    lines
}

/// The Spiro pipe type: round galvanised duct (STN EN 1506).
pub const SPIRO_TYPE: &str = "VZK";

/// The round Spiro ducts of the air system `system` (VZP, VZO, VZC,
/// VZE) as they are drawn, for the take-off (George 2026-12-16, the
/// whole of the ductwork, not only the extracts'): the duct by Ø and
/// the fittings and couplings it is put together from, with the shop's
/// price or the project's own.
pub fn spiro_bill(model: &Model, system: &str) -> Vec<BillLine> {
    // the Spiro of the air going the same way (supply, exhaust), so
    // that a bend where one system's duct goes on as another's (the
    // exhaust air out past the fan) is counted, once
    let kind = creabim_core::mep::system(system).map(|s| s.kind);
    let g = graph_of(model, |p| {
        Some(p.kind()) == kind && p.pipe_type == SPIRO_TYPE && p.height_mm.is_none()
    });
    let ours: Vec<bool> = g
        .segs
        .iter()
        .map(|s| {
            matches!(model.get(s.pipe).map(|e| &e.kind),
                Some(ElementKind::Pipe(p)) if p.system == system)
        })
        .collect();
    let own = model.project_info().map(|(_, p)| &p.prices);
    let mut lines: Vec<BillLine> = vec![];
    let mut add = |key: String,
                   name: String,
                   unit: &'static str,
                   qty: f64,
                   catalogue: Option<(f64, &'static str)>,
                   source: String| {
        let mine = own.and_then(|m| m.get(&key)).copied();
        lines.push(BillLine {
            price: mine.map(|p| (p, OWN_PRICE)).or(catalogue),
            own: mine.is_some(),
            key,
            name,
            qty,
            unit,
            catalogue,
            source,
        });
    };
    let mut by_dn: Vec<(f64, f64)> = vec![];
    for s in g.segs.iter().zip(&ours).filter(|x| *x.1).map(|x| x.0) {
        match by_dn.iter_mut().find(|x| (x.0 - s.dn).abs() < 0.5) {
            Some(x) => x.1 += s.len,
            None => by_dn.push((s.dn, s.len)),
        }
    }
    by_dn.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (d, l) in by_dn {
        add(
            duct_key(d),
            format!("Potrubie Spiro Ø{d:.0} (pozink, STN EN 1506), bez tvaroviek"),
            "m",
            l,
            spiro_price(d),
            format!("dĺžka z modelu; cena: {SPIRO_SOURCE}"),
        );
    }
    let mut on = vec![true; g.points.len()];
    // where fittings were chosen by hand, those
    let mut chosen: Vec<(String, f64)> = vec![];
    for (p, f) in g
        .segs
        .iter()
        .zip(&ours)
        .filter(|x| *x.1)
        .filter_map(|x| match &model.get(x.0.pipe)?.kind {
            ElementKind::Pipe(p) => Some(p),
            _ => None,
        })
        .flat_map(|p| p.fits.iter().map(move |f| (p, f)))
    {
        let (a, b) = crate::fittings::ends(model, p);
        let at = if f.end { b } else { a };
        let Some(i) = g.points.iter().position(|q| q.distance(at) < 0.005) else {
            continue;
        };
        // a duct split along its run is more than one segment
        if !std::mem::replace(&mut on[i], false) {
            continue;
        }
        for x in &f.parts {
            match chosen.iter_mut().find(|c| c.0 == x.label) {
                Some(c) => c.1 += 1.0,
                None => chosen.push((x.label.clone(), 1.0)),
            }
        }
    }
    for (name, n) in chosen {
        add(
            format!("vlastna-{name}"),
            name,
            "ks",
            n,
            None,
            "zvolené ručne".into(),
        );
    }
    for f in fittings(&g, &on, &|k| ours[k]) {
        add(
            f.key,
            f.name,
            "ks",
            f.qty,
            f.price,
            format!("počet z nakresleného potrubia; cena: {SPIRO_FITTINGS_SOURCE}"),
        );
    }
    lines
}

// ---------------------------------------------------------------- design

/// What the design puts in its elements' names, so a new design
/// replaces the old.
pub const DESIGN_TAG: &str = "Odvetranie";

/// The rooms that can have their own extract fan: those air is taken
/// from (bathrooms, WCs, laundries, plant rooms, stores…).
pub fn candidates(model: &Model) -> Vec<(ElementId, String, String)> {
    let mut out: Vec<(ElementId, String, String)> = model
        .iter()
        .filter_map(|e| {
            let ElementKind::Room(r) = &e.kind else {
                return None;
            };
            let t = creabim_core::roomtype::RoomType::of(&r.occupancy, &e.name);
            (t.needs().exhaust && t != creabim_core::roomtype::RoomType::Kitchen)
                .then(|| (e.id, r.number.clone(), e.name.clone()))
        })
        .collect();
    out.sort_by(|a, b| a.1.cmp(&b.1));
    out
}

/// The top of the roof over `p`, absolute, m.
pub(crate) fn roof_top(model: &Model, p: DVec2) -> Option<f64> {
    model
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::Roof(r) => {
                let base = r.base(model);
                r.faces()
                    .into_iter()
                    .filter(|f| creabim_core::polygon::contains(&f.outline, p))
                    .map(|f| base + f.z(p) + r.vertical_thickness())
                    .fold(None, |m: Option<f64>, z| Some(m.map_or(z, |m| m.max(z))))
            }
            _ => None,
        })
        .fold(None, |m: Option<f64>, z| Some(m.map_or(z, |m| m.max(z))))
}

/// Where in a room the valve goes: the middle of its outline, pulled
/// inside where the middle falls out.
fn middle(outline: &[DVec2]) -> DVec2 {
    let n = outline.len().max(1) as f64;
    let c = outline.iter().copied().sum::<DVec2>() / n;
    if creabim_core::polygon::contains(outline, c) {
        return c;
    }
    outline
        .windows(3)
        .map(|w| (w[0] + w[1] + w[2]) / 3.0)
        .find(|p| creabim_core::polygon::contains(outline, *p))
        .unwrap_or(c)
}

/// The elements of an extract for each of `rooms`, straight up through
/// the roof: an extract valve in the ceiling, a Spiro duct Ø100 up into
/// the attic and 1.5 m on a level run towards the ridge (VZO) with the
/// fan `fan_id` on it, the duct on up through the
/// roof (VZE) and the roof outlet on its end. Elements of an earlier
/// design for the same rooms are given back to be removed.
pub fn propose(
    model: &Model,
    rooms: &[ElementId],
    fan_id: &str,
    speed: Option<&str>,
) -> (Vec<creabim_core::Element>, Vec<ElementId>, Vec<String>) {
    use creabim_core::Element;
    let fan = fan(fan_id).unwrap_or(&fans()[0]);
    let mut add = vec![];
    let mut warn = vec![];
    let mut tags = vec![];
    for id in rooms {
        let Some(e) = model.get(*id) else { continue };
        let ElementKind::Room(r) = &e.kind else {
            continue;
        };
        let Some(shape) = creabim_core::room::shape_of(model, r) else {
            warn.push(format!("{} {}: miestnosť nemá obrys.", r.number, e.name));
            continue;
        };
        let elev = model.level(r.level).map_or(0.0, |l| l.elevation);
        let at = middle(&shape.outline);
        let h = creabim_core::room::height(model, r);
        let ceiling_top = creabim_core::room::ceiling_over(model, r.level, at, elev + h + 0.01)
            .and_then(|(cid, z)| match model.get(cid).map(|c| &c.kind) {
                Some(ElementKind::Ceiling(c)) => Some(z + c.thickness - elev),
                _ => None,
            })
            .unwrap_or(h + 0.3);
        let Some(top) = roof_top(model, at).map(|z| z - elev) else {
            warn.push(format!(
                "{} {}: nad miestnosťou nie je strecha.",
                r.number, e.name
            ));
            continue;
        };
        let tag = format!("{DESIGN_TAG} {}", r.number);
        // in the attic towards where the roof rises most, so the fan sits
        // on a level run and the outlet comes out higher up the roof
        let run = 1.5;
        let dir = [DVec2::X, -DVec2::X, DVec2::Y, -DVec2::Y]
            .into_iter()
            .filter_map(|d| roof_top(model, at + d * run).map(|z| (d, z)))
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .map_or(DVec2::X, |x| x.0);
        let m = at + dir * run;
        let top_m = roof_top(model, m).map_or(top, |z| z - elev);
        let z_run = ceiling_top + 0.35;
        let a = DVec3::new(at.x, at.y, h);
        let b = DVec3::new(at.x, at.y, z_run);
        let c = DVec3::new(m.x, m.y, z_run);
        let d = DVec3::new(m.x, m.y, top_m.max(z_run + 0.5));
        let mut duct = |system: &str, from: DVec3, to: DVec3| {
            let p = Pipe {
                level: r.level,
                system: system.into(),
                start: from,
                end: to,
                pipe_type: "VZK".into(),
                nominal_mm: fan.dn,
                outer_mm: fan.dn + 1.0,
                inner_mm: fan.dn,
                height_mm: None,
                // through the cold attic: insulated against condensation
                insulation_mm: 30.0,
                insulation_set: true,
                mark: None,
                marks: Vec::new(),
                turn45: None,
                fits: vec![],
            };
            let el = Element::new(
                format!("{tag} – potrubie Ø{:.0}", fan.dn),
                ElementKind::Pipe(p),
            );
            let pid = el.id;
            add.push(el);
            pid
        };
        let up = duct("VZO", a, b);
        let level_run = duct("VZO", b, c);
        let out = duct("VZE", c, d);
        // a fan in the ceiling is the room's grille too; one in the
        // duct takes the air from an extract valve
        let mut fv = if fan.in_room {
            Valve::new(up, 0.0, "ventilator")
        } else {
            Valve::new(level_run, 0.5, "ventilator")
        };
        fv.product = Some(fan.id.into());
        fv.preset = speed.filter(|s| !s.is_empty()).map(str::to_string);
        if !fan.in_room {
            let mut valve = Valve::new(up, 0.0, "vyustO");
            valve.product = Some(valves()[0].id.into());
            add.push(Element::new(
                format!("{tag} – odvodný ventil"),
                ElementKind::Valve(valve),
            ));
        }
        add.push(Element::new(
            format!("{tag} – ventilátor {}", fan.name),
            ElementKind::Valve(fv),
        ));
        let mut hood = Valve::new(out, 1.0, "vyfukVzt");
        hood.product = Some(outlets()[0].id.into());
        add.push(Element::new(
            format!("{tag} – strešná hlavica"),
            ElementKind::Valve(hood),
        ));
        tags.push(tag);
    }
    let numbers: Vec<String> = tags
        .iter()
        .map(|t| t.trim_start_matches(DESIGN_TAG).trim().to_string())
        .collect();
    let remove = model
        .iter()
        .filter(|e| of_design(&e.name, &numbers))
        .map(|e| e.id)
        .collect();
    (add, remove, warn)
}

/// Whether an element belongs to an earlier design for one of the rooms
/// numbered `numbers`: its name "Odvetranie 1.07 – …" or, of a shared
/// branch, "Odvetranie 1.07+1.08+1.12 – …".
fn of_design(name: &str, numbers: &[String]) -> bool {
    let Some(rest) = name.strip_prefix(&format!("{DESIGN_TAG} ")) else {
        return false;
    };
    let Some((head, _)) = rest.split_once(" – ") else {
        return false;
    };
    head.split('+')
        .any(|n| numbers.iter().any(|m| m == n.trim()))
}

/// A room an extract is designed for: its number, the valve's place,
/// its height, the attic run's height, its need, its level.
struct Point {
    number: String,
    at: DVec2,
    h: f64,
    z_run: f64,
    need: f64,
    level: ElementId,
    elev: f64,
}

/// The rooms of a design: the valve in the middle of each room's ceiling,
/// the run in the attic 0.35 m over the ceiling's top.
fn room_points(
    model: &Model,
    ho: &heatloss::Opts,
    rooms: &[ElementId],
    warn: &mut Vec<String>,
) -> Vec<Point> {
    let mut pts: Vec<Point> = vec![];
    for id in rooms {
        let Some(e) = model.get(*id) else { continue };
        let ElementKind::Room(r) = &e.kind else {
            continue;
        };
        let Some(shape) = creabim_core::room::shape_of(model, r) else {
            warn.push(format!("{} {}: miestnosť nemá obrys.", r.number, e.name));
            continue;
        };
        let elev = model.level(r.level).map_or(0.0, |l| l.elevation);
        let at = middle(&shape.outline);
        let h = creabim_core::room::height(model, r);
        let ceiling_top = creabim_core::room::ceiling_over(model, r.level, at, elev + h + 0.01)
            .and_then(|(cid, z)| match model.get(cid).map(|c| &c.kind) {
                Some(ElementKind::Ceiling(c)) => Some(z + c.thickness - elev),
                _ => None,
            })
            .unwrap_or(h + 0.3);
        pts.push(Point {
            number: r.number.clone(),
            at,
            h,
            z_run: ceiling_top + 0.35,
            need: room_need(model, ho, *id),
            level: r.level,
            elev,
        });
    }
    pts
}

/// The elements of one shared extract for all of `rooms` (George
/// 2026-11-25): an extract valve in the ceiling of each, a Spiro Ø100 up
/// into the attic and square across to one collecting duct, the
/// collecting duct sized by the air it carries (STN EN 1506 sizes, at
/// most [`ductsizing::Limits`]' main velocity), on past the last branch
/// towards where the roof rises most with the fan `fan_id` on it, then up
/// through the roof (VZE) to one roof outlet. The valves are set to share
/// the air by each room's need. Elements of earlier designs for the same
/// rooms are given back to be removed.
pub fn propose_central(
    model: &Model,
    ho: &heatloss::Opts,
    rooms: &[ElementId],
    fan_id: &str,
    speed: Option<&str>,
) -> (Vec<creabim_core::Element>, Vec<ElementId>, Vec<String>) {
    use creabim_core::Element;
    let fan = fan(fan_id).unwrap_or(&fans()[0]);
    let mut warn = vec![];
    let pts = room_points(model, ho, rooms, &mut warn);
    let numbers: Vec<String> = pts.iter().map(|p| p.number.clone()).collect();
    let remove: Vec<ElementId> = model
        .iter()
        .filter(|e| of_design(&e.name, &numbers))
        .map(|e| e.id)
        .collect();
    let Some(first) = pts.first() else {
        return (vec![], remove, warn);
    };
    if pts.iter().any(|p| p.level != first.level) {
        warn.push("Spoločná vetva: miestnosti musia byť na jednom podlaží.".to_string());
        return (vec![], remove, warn);
    }
    let (level, elev) = (first.level, first.elev);
    let z_run = pts.iter().map(|p| p.z_run).fold(f64::MIN, f64::max);
    // the collecting duct along the way the rooms spread most, at their
    // middle across
    let (lo, hi) = pts.iter().fold(
        (DVec2::splat(f64::MAX), DVec2::splat(f64::MIN)),
        |(lo, hi), p| (lo.min(p.at), hi.max(p.at)),
    );
    let along = if hi.x - lo.x >= hi.y - lo.y {
        DVec2::X
    } else {
        DVec2::Y
    };
    let across = along.perp();
    let mid = pts.iter().map(|p| p.at).sum::<DVec2>() / pts.len() as f64;
    let c = mid.dot(across);
    let foot = |p: DVec2| along * p.dot(along) + across * c;
    // the fan's end: the end of the collecting duct where the roof is
    // higher
    let s_lo = pts.iter().map(|p| p.at.dot(along)).fold(f64::MAX, f64::min);
    let s_hi = pts.iter().map(|p| p.at.dot(along)).fold(f64::MIN, f64::max);
    let run = 1.5;
    let end_at = |s: f64, out: f64| along * (s + out * run) + across * c;
    let roof_at = |q: DVec2| roof_top(model, q).unwrap_or(f64::MIN);
    let out = if roof_at(end_at(s_hi, 1.0)) >= roof_at(end_at(s_lo, -1.0)) {
        1.0
    } else {
        -1.0
    };
    let s_fan = if out > 0.0 { s_hi } else { s_lo };
    let m = end_at(s_fan, out);
    let Some(top) = roof_top(model, m).map(|z| z - elev) else {
        warn.push("Nad koncom zberného potrubia nie je strecha.".to_string());
        return (vec![], remove, warn);
    };
    let tag = format!("{DESIGN_TAG} {}", numbers.join("+"));
    let mut add = vec![];
    let duct = |add: &mut Vec<Element>, system: &str, d: f64, from: DVec3, to: DVec3| {
        let p = Pipe {
            level,
            system: system.into(),
            start: from,
            end: to,
            pipe_type: "VZK".into(),
            nominal_mm: d,
            outer_mm: d + 1.0,
            inner_mm: d,
            height_mm: None,
            // through the cold attic: insulated against condensation
            insulation_mm: 30.0,
            insulation_set: true,
            mark: None,
            marks: Vec::new(),
            turn45: None,
            fits: vec![],
        };
        let el = Element::new(format!("{tag} – potrubie Ø{d:.0}"), ElementKind::Pipe(p));
        let id = el.id;
        add.push(el);
        id
    };
    let at3 = |q: DVec2, z: f64| DVec3::new(q.x, q.y, z);
    // the branches: up, then square across to the collecting duct, as
    // wide as a branch's velocity allows, with the valve of that size
    let branch_v = ductsizing::Limits::default().of_system("VZO").1;
    let mut widths: Vec<(f64, f64)> = vec![];
    for p in &pts {
        let want = ductsizing::round_for(p.need, branch_v).max(100.0);
        let valve = valves()
            .iter()
            .filter(|v| v.dn >= want - 1.0 && !v.loss.is_empty())
            .min_by(|a, b| a.dn.total_cmp(&b.dn))
            .unwrap_or(&valves()[0]);
        let d = valve.dn;
        widths.push((p.at.dot(along), d));
        let up = duct(&mut add, "VZO", d, at3(p.at, p.h), at3(p.at, z_run));
        let f = foot(p.at);
        if f.distance(p.at) > JOIN {
            duct(&mut add, "VZO", d, at3(p.at, z_run), at3(f, z_run));
        }
        let mut v = Valve::new(up, 0.0, "vyustO");
        v.product = Some(valve.id.into());
        add.push(Element::new(
            format!("{tag} – odvodný ventil {}", p.number),
            ElementKind::Valve(v),
        ));
    }
    // the collecting duct from the far end to the fan's end, each piece
    // as wide as the air it carries
    let mut stops: Vec<f64> = pts.iter().map(|p| p.at.dot(along)).collect();
    stops.sort_by(|a, b| (a * out).total_cmp(&(b * out)));
    stops.dedup_by(|a, b| (*a - *b).abs() < JOIN);
    let need_upto = |s: f64| -> f64 {
        pts.iter()
            .filter(|p| p.at.dot(along) * out <= s * out + JOIN)
            .map(|p| p.need)
            .sum()
    };
    let main_v = ductsizing::Limits::default().of_system("VZO").0;
    for w in stops.windows(2) {
        let q = need_upto(w[0]);
        // never narrower than a branch it takes
        let widest = widths
            .iter()
            .filter(|(s, _)| *s * out <= w[0] * out + JOIN)
            .map(|x| x.1)
            .fold(100.0, f64::max);
        let d = ductsizing::round_for(q, main_v).max(widest);
        duct(
            &mut add,
            "VZO",
            d,
            at3(along * w[0] + across * c, z_run),
            at3(along * w[1] + across * c, z_run),
        );
    }
    let total: f64 = pts.iter().map(|p| p.need).sum();
    let d_fan = ductsizing::round_for(total, main_v)
        .max(fan.dn)
        .max(widths.iter().map(|x| x.1).fold(100.0, f64::max));
    let to_fan = duct(
        &mut add,
        "VZO",
        d_fan,
        at3(along * s_fan + across * c, z_run),
        at3(m, z_run),
    );
    let outlet = duct(
        &mut add,
        "VZE",
        d_fan,
        at3(m, z_run),
        at3(m, top.max(z_run + 0.5)),
    );
    let mut fv = Valve::new(to_fan, 0.5, "ventilator");
    fv.product = Some(fan.id.into());
    fv.preset = speed.filter(|s| !s.is_empty()).map(str::to_string);
    add.push(Element::new(
        format!("{tag} – ventilátor {}", fan.name),
        ElementKind::Valve(fv),
    ));
    let mut hood = Valve::new(outlet, 1.0, "vyfukVzt");
    hood.product = outlets()
        .iter()
        .find(|o| (o.dn - d_fan).abs() < 1.0)
        .map(|o| o.id.to_string());
    if hood.product.is_none() {
        warn.push(format!(
            "Strešný výfuk Ø{d_fan:.0}: v aplikácii nie je výrobok tejto veľkosti, doplňte ho."
        ));
    }
    add.push(Element::new(
        format!("{tag} – strešná hlavica"),
        ElementKind::Valve(hood),
    ));
    if fan.in_room {
        warn.push(format!(
            "{} sa osádza do stropu miestnosti, na spoločnú vetvu sa nehodí.",
            fan.name
        ));
    }
    (add, remove, warn)
}

/// A Spiro duct of a design, insulated through the cold attic.
fn design_duct(
    level: ElementId,
    tag: &str,
    system: &str,
    d: f64,
    from: DVec3,
    to: DVec3,
) -> creabim_core::Element {
    let p = Pipe {
        level,
        system: system.into(),
        start: from,
        end: to,
        pipe_type: "VZK".into(),
        nominal_mm: d,
        outer_mm: d + 1.0,
        inner_mm: d,
        height_mm: None,
        // through the cold attic: insulated against condensation
        insulation_mm: 30.0,
        insulation_set: true,
        mark: None,
        marks: Vec::new(),
        turn45: None,
        fits: vec![],
    };
    creabim_core::Element::new(format!("{tag} – potrubie Ø{d:.0}"), ElementKind::Pipe(p))
}

/// The point `s` metres along polyline `route` (`cum` its lengths so far).
fn along_route(route: &[DVec2], cum: &[f64], s: f64) -> DVec2 {
    for i in 0..route.len() - 1 {
        if s <= cum[i + 1] + 1e-9 || i + 2 == route.len() {
            let l = cum[i + 1] - cum[i];
            let t = if l > 1e-9 {
                ((s - cum[i]) / l).clamp(0.0, 1.0)
            } else {
                0.0
            };
            return route[i].lerp(route[i + 1], t);
        }
    }
    route[0]
}

/// One shared extract for all of `rooms` along a main route the
/// designer sketched (George 2026-12-05, like the underfloor heating's
/// connecting pipes): the collecting duct in the attic follows `route`
/// from its first point, each room's valve in the middle of its ceiling
/// goes up and straight across to the nearest point of the route, the
/// fan sits on the last stretch after the last branch and the duct goes
/// up through the roof at the route's last point to one roof outlet.
/// Sizes as [`propose_central`]. Elements of earlier designs for the
/// same rooms are given back to be removed.
pub fn propose_route(
    model: &Model,
    ho: &heatloss::Opts,
    rooms: &[ElementId],
    fan_id: &str,
    speed: Option<&str>,
    route: &[DVec2],
) -> (Vec<creabim_core::Element>, Vec<ElementId>, Vec<String>) {
    use creabim_core::Element;
    let fan = fan(fan_id).unwrap_or(&fans()[0]);
    let mut warn = vec![];
    let pts = room_points(model, ho, rooms, &mut warn);
    let numbers: Vec<String> = pts.iter().map(|p| p.number.clone()).collect();
    let remove: Vec<ElementId> = model
        .iter()
        .filter(|e| of_design(&e.name, &numbers))
        .map(|e| e.id)
        .collect();
    let mut route: Vec<DVec2> = route.to_vec();
    route.dedup_by(|a, b| a.distance(*b) < JOIN);
    if route.len() < 2 {
        warn.push("Hlavná trasa potrebuje aspoň dva body.".to_string());
        return (vec![], remove, warn);
    }
    let Some(first) = pts.first() else {
        warn.push("Vyberte v okne miestnosti, ktoré sa odvetrajú.".to_string());
        return (vec![], remove, warn);
    };
    if pts.iter().any(|p| p.level != first.level) {
        warn.push("Spoločná vetva: miestnosti musia byť na jednom podlaží.".to_string());
        return (vec![], remove, warn);
    }
    let (level, elev) = (first.level, first.elev);
    let z_run = pts.iter().map(|p| p.z_run).fold(f64::MIN, f64::max);
    // a room's valve a hair before the route's start: the route starts
    // square to it, not a stub of a few centimetres
    let u0 = (route[1] - route[0]).normalize_or_zero();
    for p in &pts {
        let along = (p.at - route[0]).dot(u0);
        if along < 0.0 && along > -0.1 {
            route[0] += u0 * along;
        }
    }
    let mut cum = vec![0.0];
    for w in route.windows(2) {
        cum.push(cum[cum.len() - 1] + w[0].distance(w[1]));
    }
    let len = cum[cum.len() - 1];
    // each room's foot on the route: how far along it, the point, and
    // the way the route runs there
    let feet: Vec<(f64, DVec2, DVec2)> = pts
        .iter()
        .map(|p| {
            (0..route.len() - 1)
                .map(|i| {
                    let (a, b) = (route[i], route[i + 1]);
                    let d = b - a;
                    let t = if d.length_squared() > 1e-12 {
                        ((p.at - a).dot(d) / d.length_squared()).clamp(0.0, 1.0)
                    } else {
                        0.0
                    };
                    let f = a + d * t;
                    let s = cum[i] + t * (cum[i + 1] - cum[i]);
                    (s, f, d.normalize_or_zero(), f.distance(p.at))
                })
                .min_by(|a, b| a.3.total_cmp(&b.3))
                .map(|(s, f, u, _)| (s, f, u))
                .unwrap_or((0.0, route[0], DVec2::X))
        })
        .collect();
    let s_first = feet.iter().map(|f| f.0).fold(f64::MAX, f64::min);
    let s_last = feet.iter().map(|f| f.0).fold(f64::MIN, f64::max);
    if len - s_last < 0.6 {
        warn.push(
            "Za poslednou odbočkou zostáva na ventilátor menej ako 0,6 m: predĺžte trasu k výfuku."
                .to_string(),
        );
    }
    let end = route[route.len() - 1];
    let Some(top) = roof_top(model, end).map(|z| z - elev) else {
        warn.push(
            "Nad koncom trasy nie je strecha: posledný bod trasy je miesto výfuku cez strechu."
                .to_string(),
        );
        return (vec![], remove, warn);
    };
    let tag = format!("{DESIGN_TAG} {}", numbers.join("+"));
    let mut add: Vec<Element> = vec![];
    let at3 = |q: DVec2, z: f64| DVec3::new(q.x, q.y, z);
    let (main_v, branch_v) = {
        let l = ductsizing::Limits::default();
        l.of_system("VZO")
    };
    let mut widths: Vec<(f64, f64)> = vec![];
    for (p, (s, f, u)) in pts.iter().zip(&feet) {
        let want = ductsizing::round_for(p.need, branch_v).max(100.0);
        let valve = valve_for(want, None);
        let d = valve.dn;
        widths.push((*s, d));
        let up = design_duct(level, &tag, "VZO", d, at3(p.at, p.h), at3(p.at, z_run));
        let up_id = up.id;
        add.push(up);
        // square across to the route; past its end, first along it
        let along = (p.at - *f).dot(*u);
        let corner = p.at - *u * along;
        let mut from = p.at;
        if along.abs() > JOIN && corner.distance(*f) > JOIN {
            add.push(design_duct(
                level,
                &tag,
                "VZO",
                d,
                at3(from, z_run),
                at3(corner, z_run),
            ));
            from = corner;
        }
        if f.distance(from) > JOIN {
            add.push(design_duct(
                level,
                &tag,
                "VZO",
                d,
                at3(from, z_run),
                at3(*f, z_run),
            ));
        }
        let mut v = Valve::new(up_id, 0.0, "vyustO");
        v.product = Some(valve.id.into());
        add.push(Element::new(
            format!("{tag} – odvodný ventil {}", p.number),
            ElementKind::Valve(v),
        ));
    }
    // the collecting duct, cut where a branch joins and where the route
    // turns, each piece as wide as the air it carries
    let mut stops: Vec<f64> = feet.iter().map(|f| f.0).collect();
    stops.extend(cum.iter().copied().filter(|c| *c > s_first + JOIN));
    stops.push(len);
    stops.retain(|s| *s >= s_first - JOIN);
    stops.sort_by(f64::total_cmp);
    stops.dedup_by(|a, b| (*a - *b).abs() < JOIN);
    let total: f64 = pts.iter().map(|p| p.need).sum();
    let widest_all = widths.iter().map(|x| x.1).fold(100.0, f64::max);
    let d_fan = ductsizing::round_for(total, main_v)
        .max(fan.dn)
        .max(widest_all);
    let mut fan_on = None;
    for w in stops.windows(2) {
        let q: f64 = pts
            .iter()
            .zip(&feet)
            .filter(|(_, f)| f.0 <= w[0] + JOIN)
            .map(|(p, _)| p.need)
            .sum();
        let widest = widths
            .iter()
            .filter(|(s, _)| *s <= w[0] + JOIN)
            .map(|x| x.1)
            .fold(100.0, f64::max);
        let past = w[0] >= s_last - JOIN;
        let d = if past {
            d_fan
        } else {
            ductsizing::round_for(q, main_v).max(widest)
        };
        let el = design_duct(
            level,
            &tag,
            "VZO",
            d,
            at3(along_route(&route, &cum, w[0]), z_run),
            at3(along_route(&route, &cum, w[1]), z_run),
        );
        if past {
            // the fan on the last piece, the longest past the last branch
            let l = w[1] - w[0];
            if fan_on.is_none_or(|(_, m)| l >= m) {
                fan_on = Some((el.id, l));
            }
        }
        add.push(el);
    }
    let outlet = design_duct(
        level,
        &tag,
        "VZE",
        d_fan,
        at3(end, z_run),
        at3(end, top.max(z_run + 0.5)),
    );
    let outlet_id = outlet.id;
    add.push(outlet);
    let mut fv = match fan_on {
        Some((id, _)) => Valve::new(id, 0.5, "ventilator"),
        // no room for it on the level run: low on the riser
        None => Valve::new(outlet_id, 0.2, "ventilator"),
    };
    fv.product = Some(fan.id.into());
    fv.preset = speed.filter(|s| !s.is_empty()).map(str::to_string);
    add.push(Element::new(
        format!("{tag} – ventilátor {}", fan.name),
        ElementKind::Valve(fv),
    ));
    let mut hood = Valve::new(outlet_id, 1.0, "vyfukVzt");
    hood.product = outlets()
        .iter()
        .find(|o| (o.dn - d_fan).abs() < 1.0)
        .map(|o| o.id.to_string());
    if hood.product.is_none() {
        warn.push(format!(
            "Strešný výfuk Ø{d_fan:.0}: v aplikácii nie je výrobok tejto veľkosti, doplňte ho."
        ));
    }
    add.push(Element::new(
        format!("{tag} – strešná hlavica"),
        ElementKind::Valve(hood),
    ));
    if fan.in_room {
        warn.push(format!(
            "{} sa osádza do stropu miestnosti, na spoločnú vetvu sa nehodí.",
            fan.name
        ));
    }
    (add, remove, warn)
}

#[cfg(test)]
mod tests {

    #[test]
    fn the_dalap_cap_is_one_product_in_seven_sizes() {
        let cap = valve("DALAP-PS-160").unwrap();
        let sizes: Vec<f64> = cap.sizes().iter().map(|a| a.dn).collect();
        assert_eq!(sizes, vec![100.0, 125.0, 150.0, 160.0, 200.0, 250.0, 315.0]);
        assert_eq!(cap.title(), "Dalap PS protidažďová strieška Ø160");
        // a name that has its size keeps it as it is
        assert_eq!(
            valve("KLOBER-ROVIA-KE0520").unwrap().title(),
            "Klöber Rovia univerzálny strešný prestup DN100 (KE 0520)"
        );
        assert_eq!(cap.price, Some((37.15, "€ s DPH")));
        // the louvres through a wall: plastic Ø100–160, stainless Ø100–150
        let gp: Vec<f64> = valve("DALAP-GP-152-BKF")
            .unwrap()
            .sizes()
            .iter()
            .map(|a| a.dn)
            .collect();
        assert_eq!(gp, vec![100.0, 125.0, 160.0]);
        let gm: Vec<f64> = valve("DALAP-GM-102-BKN")
            .unwrap()
            .sizes()
            .iter()
            .map(|a| a.dn)
            .collect();
        assert_eq!(gm, vec![100.0, 125.0, 150.0]);
        // a roof outlet Ø160 is still the cap, the first of its size
        assert_eq!(
            OUTLETS
                .iter()
                .find(|o| (o.dn - 160.0).abs() < 1.0)
                .unwrap()
                .id,
            "DALAP-PS-160"
        );
    }

    use super::*;
    use creabim_core::{Document, Element, Room, Transaction};

    fn duct(level: ElementId, system: &str, a: DVec3, b: DVec3) -> Pipe {
        Pipe {
            level,
            system: system.into(),
            start: a,
            end: b,
            pipe_type: "VZK".into(),
            nominal_mm: 100.0,
            outer_mm: 100.0,
            inner_mm: 99.0,
            height_mm: None,
            insulation_mm: 0.0,
            insulation_set: false,
            mark: None,
            marks: Vec::new(),
            turn45: None,
            fits: vec![],
        }
    }

    #[test]
    fn a_fan_on_its_duct_is_a_load_on_the_lights_and_in_the_wiring_plans() {
        use creabim_core::electrical as el;
        use creabim_core::viewmodes::Trade;
        let mut doc = Document::from_model(creabim_core::sample::sample_house());
        let level = doc.model().levels().next().unwrap().0.id;
        let a = DVec3::new(2.5, 3.0, 2.2);
        let b = DVec3::new(4.5, 3.0, 2.2);
        let p = Element::new("Duct", ElementKind::Pipe(duct(level, "VZO", a, b)));
        let pid = p.id;
        doc.commit(Transaction::new("duct").insert(p)).unwrap();
        let mut v = Valve::new(pid, 0.0, "ventilator");
        v.product = Some(fans()[0].id.to_string());
        let ve = Element::new("Fan", ElementKind::Valve(v.clone()));
        let vid = ve.id;
        doc.commit(Transaction::new("fan").insert(ve)).unwrap();
        let m = doc.model();
        let devs = el::devices(m);
        let (_, o, kind) = devs.iter().find(|d| d.0.id == vid).expect("fan a device");
        assert_eq!(*kind, el::DeviceKind::Appliance);
        assert!(o.position.distance(a.truncate()) < 1e-9 && (o.level == level));
        let most = fans()[0].speeds.iter().map(|s| s.watts).fold(0.0, f64::max);
        assert_eq!(fan_power(m, &v), Some(most));
        let sup = crate::circuits::device_supply(m, m.get(vid).unwrap()).unwrap();
        assert_eq!(sup.power_w, Some(most));
        assert!(!sup.own_circuit);
        // the electrician sees it, the plumber does not; nor is it in
        // the wiring's own bill
        assert!(Trade::Electrical.shows_element(m, vid));
        assert!(Trade::Ventilation.shows_element(m, vid));
        assert!(!Trade::Plumbing.shows_element(m, vid));
        assert!(el::is_others(m, m.get(vid).unwrap()));
        // the duct itself stays the ventilation's
        assert!(!Trade::Electrical.shows_element(m, pid));
    }

    #[test]
    fn curves_fall_as_the_flow_rises() {
        for f in FANS {
            for s in f.speeds {
                assert!(s.curve.windows(2).all(|w| w[1].0 > w[0].0), "{}", f.name);
                assert_eq!(s.curve.last().unwrap().1, 0.0);
                // the table's free flow, rounded, against the chart's end
                assert!(
                    (s.curve.last().unwrap().0 - s.q_free).abs() <= 0.025 * s.q_free,
                    "{}",
                    f.name
                );
            }
        }
        let td = fan("SP-TD160-100-SILENT").unwrap();
        assert_eq!(td.speed(Some("NO")).q_free, 150.0);
        assert!((td.speeds[0].pressure(100.0) - 54.45).abs() < 0.01);
    }

    #[test]
    fn a_bathroom_fan_runs_where_its_curve_meets_the_ducts() {
        let mut doc = Document::from_model(creabim_core::sample::sample_house());
        let level = doc.model().levels().next().unwrap().0.id;
        doc.commit(Transaction::new("room").insert(Element::new(
            "Kúpeľňa",
            ElementKind::Room(Room::new(level, DVec2::new(2.5, 3.0))),
        )))
        .unwrap();
        // valve in the ceiling, 3 m across the attic, up 2 m to the roof
        let a = DVec3::new(2.5, 3.0, 2.6);
        let b = DVec3::new(2.5, 3.0, 3.0);
        let c = DVec3::new(5.5, 3.0, 3.0);
        let d = DVec3::new(5.5, 3.0, 5.0);
        let mut ids = vec![];
        for (x, y) in [(a, b), (b, c), (c, d)] {
            let e = Element::new("Duct", ElementKind::Pipe(duct(level, "VZO", x, y)));
            ids.push(e.id);
            doc.commit(Transaction::new("duct").insert(e)).unwrap();
        }
        let valve = Element::new(
            "Valve",
            ElementKind::Valve(Valve::new(ids[0], 0.0, "vyustO")),
        );
        let fanv = Element::new(
            "Fan",
            ElementKind::Valve(Valve::new(ids[1], 0.5, "ventilator")),
        );
        let hood = Element::new(
            "Hood",
            ElementKind::Valve(Valve::new(ids[2], 1.0, "vyfukVzt")),
        );
        doc.commit(
            Transaction::new("v")
                .insert(valve)
                .insert(fanv)
                .insert(hood),
        )
        .unwrap();
        let ho = heatloss::Opts::default();
        let rows = check(doc.model(), &ho, &Opts::default());
        assert_eq!(rows.len(), 1);
        let r = &rows[0];
        assert_eq!(r.fan.name, "TD-160/100 N SILENT");
        assert!(r.outlet && r.inlets.len() == 1);
        assert_eq!(r.inlets[0].bends, 2);
        assert!((r.inlets[0].length - 5.4).abs() < 1e-6);
        assert_eq!(r.need, 90.0);
        // the fan gives more than the ducts take at the need
        assert!(r.p_need > r.dp_need && r.ok(), "{r:?}");
        assert!(r.q > 90.0 && r.q < 180.0);
        assert!((r.p - r.fan.speeds[0].pressure(r.q)).abs() < 1e-9);

        // a ceiling fan on the same ducts does not reach 90 m³/h
        let before = doc.model().get(r.id).unwrap().clone();
        let mut after = before.clone();
        if let ElementKind::Valve(v) = &mut after.kind {
            v.product = Some("SP-SILENT100-CHZ".into());
        }
        doc.commit(Transaction::new("fan").replace(before, after))
            .unwrap();
        let m = doc.model();
        let rows = check(m, &ho, &Opts::default());
        assert!(!rows[0].ok() && rows[0].q < 90.0, "{:?}", rows[0]);
    }

    #[test]
    fn ducts_follow_the_route_sketched_and_recalculate_as_drawn() {
        let mut doc = Document::from_model(creabim_core::sample::layered_house());
        let ground = doc
            .model()
            .levels()
            .find(|(e, _)| e.name == "Ground Floor")
            .unwrap()
            .0
            .id;
        let mut rooms = vec![];
        // the two rooms either side of the ground floor's partition
        for at in [DVec2::new(3.0, 3.0), DVec2::new(8.0, 3.0)] {
            let mut r = Room::new(ground, at);
            r.occupancy = "Kúpeľňa".into();
            let e = Element::new("Kúpeľňa", ElementKind::Room(r));
            rooms.push(e.id);
            doc.commit(Transaction::new("room").insert(e)).unwrap();
        }
        let ho = heatloss::Opts::default();
        // from over the first room along y = 4, out at x = 9
        let route = [
            DVec2::new(3.0, 4.0),
            DVec2::new(9.0, 4.0),
            DVec2::new(9.0, 2.0),
        ];
        let (add, remove, warn) =
            propose_route(doc.model(), &ho, &rooms, CENTRAL_FAN, None, &route);
        assert!(remove.is_empty());
        assert!(!add.is_empty(), "{warn:?}");
        let pipes: Vec<&Pipe> = add
            .iter()
            .filter_map(|e| match &e.kind {
                ElementKind::Pipe(p) => Some(p),
                _ => None,
            })
            .collect();
        // the level runs all lie on the route or square to it
        for p in pipes.iter().filter(|p| (p.start.z - p.end.z).abs() < 1e-9) {
            let d = (p.end - p.start).truncate();
            assert!(d.x.abs() < 1e-9 || d.y.abs() < 1e-9, "{p:?}");
        }
        // the outlet goes up at the route's end
        let up = pipes.iter().find(|p| p.system == "VZE").unwrap();
        assert!(up.start.truncate().distance(DVec2::new(9.0, 2.0)) < 1e-9);
        assert!(up.end.z > up.start.z);
        let mut tx = Transaction::new("design");
        for e in add {
            tx = tx.insert(e);
        }
        doc.commit(tx).unwrap();
        let rows = check(doc.model(), &ho, &Opts::default());
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].inlets.len(), 2);
        assert!(rows[0].outlet);
        // as designed, nothing to recalculate
        let limits = ductsizing::Limits::default();
        let rc = recalc(doc.model(), &ho, limits);
        assert!(!rc.ducts.is_empty());
        assert!(rc.is_settled(), "{rc:?}");
        // the collecting duct narrowed by hand: the recalculation widens
        // it back and moves nothing
        let main = rc
            .ducts
            .iter()
            .find(|d| !d.branch && d.system == "VZO")
            .unwrap();
        let before = doc.model().get(main.id).unwrap().clone();
        let mut after = before.clone();
        if let ElementKind::Pipe(p) = &mut after.kind {
            p.nominal_mm = 80.0;
        }
        doc.commit(Transaction::new("narrow").replace(before.clone(), after))
            .unwrap();
        let rc = recalc(doc.model(), &ho, limits);
        let row = rc.ducts.iter().find(|d| d.id == main.id).unwrap();
        assert_eq!(row.drawn_mm, 80.0);
        assert_eq!(row.new_mm, main.new_mm);
        assert_eq!(rc.changed().count(), 1);
        assert!((row.v - ductsizing::velocity(row.flow, row.new_mm)).abs() < 1e-9);
    }

    #[test]
    fn own_prices_replace_the_catalogues() {
        let fan_id = CENTRAL_FAN;
        let mut doc = Document::from_model(creabim_core::sample::layered_house());
        let level = doc.model().levels().next().unwrap().0.id;
        let a = DVec3::new(2.0, 3.0, 2.6);
        let b = DVec3::new(2.0, 3.0, 4.0);
        let e = Element::new("Duct", ElementKind::Pipe(duct(level, "VZO", a, b)));
        let pid = e.id;
        let mut fv = Valve::new(pid, 0.5, "ventilator");
        fv.product = Some(fan_id.into());
        doc.commit(
            Transaction::new("d")
                .insert(e)
                .insert(Element::new("Fan", ElementKind::Valve(fv))),
        )
        .unwrap();
        let line = |m: &Model| bill(m).into_iter().find(|l| l.key == fan_id).unwrap();
        let l = line(doc.model());
        assert!(!l.own && l.price == l.catalogue);
        let mut info = doc
            .model()
            .project_info()
            .map(|(_, p)| p.clone())
            .unwrap_or_default();
        info.prices.insert(fan_id.into(), 199.0);
        info.prices.insert(duct_key(100.0), 12.5);
        let tx = creabim_core::set_project(doc.model(), info);
        doc.commit(tx).unwrap();
        let l = line(doc.model());
        assert!(l.own);
        assert_eq!(l.price, Some((199.0, OWN_PRICE)));
        assert_eq!(l.catalogue, fan(fan_id).unwrap().price);
        let d = bill(doc.model())
            .into_iter()
            .find(|l| l.key == duct_key(100.0))
            .unwrap();
        assert!(d.own && d.price == Some((12.5, OWN_PRICE)));
        assert_eq!(d.catalogue, Some((7.00, "€ bez DPH")));
        // kept with the project
        let text = serde_json::to_string(doc.model().project_info().unwrap().1).unwrap();
        let back: creabim_core::ProjectInfo = serde_json::from_str(&text).unwrap();
        assert_eq!(back.prices.get(fan_id), Some(&199.0));
    }

    #[test]
    fn spiro_fittings_are_counted_from_the_drawn_ducts() {
        let mut doc = Document::from_model(creabim_core::sample::layered_house());
        let level = doc.model().levels().next().unwrap().0.id;
        let p = |x: f64, y: f64, z: f64| DVec3::new(x, y, z);
        let d125 = |a, b| {
            let mut d = duct(level, "VZO", a, b);
            d.nominal_mm = 125.0;
            d.outer_mm = 125.0;
            d.inner_mm = 124.0;
            d
        };
        let main = [
            d125(p(1.0, 3.0, 2.6), p(3.0, 3.0, 2.6)),
            d125(p(3.0, 3.0, 2.6), p(5.0, 3.0, 2.6)),
            d125(p(5.0, 3.0, 2.6), p(5.0, 3.0, 4.0)),
        ];
        let branch = duct(level, "VZO", p(3.0, 1.0, 2.6), p(3.0, 3.0, 2.6));
        let mut tx = Transaction::new("d");
        let mut ids = vec![];
        for d in main.into_iter().chain([branch]) {
            let e = Element::new("Duct", ElementKind::Pipe(d));
            ids.push(e.id);
            tx = tx.insert(e);
        }
        let mut fv = Valve::new(ids[2], 0.5, "ventilator");
        fv.product = Some(CENTRAL_FAN.into());
        let mut v1 = Valve::new(ids[0], 0.0, "vyustO");
        v1.product = Some("SA-EFF-125-SW".into());
        let mut v2 = Valve::new(ids[3], 0.0, "vyustO");
        v2.product = Some("SA-EFF-100-SW".into());
        for v in [fv, v1, v2] {
            tx = tx.insert(Element::new("V", ElementKind::Valve(v)));
        }
        doc.commit(tx).unwrap();
        let b = bill(doc.model());
        let qty = |key: &str| b.iter().find(|l| l.key == key).map(|l| l.qty);
        assert_eq!(qty("spiro-koleno90-125"), Some(1.0));
        assert_eq!(qty("spiro-t90-125-100"), Some(1.0));
        // 2 m runs of 1 m pieces: one coupling each
        assert_eq!(qty("spiro-spojka-125"), Some(2.0));
        assert_eq!(qty("spiro-spojka-100"), Some(1.0));
        assert_eq!(qty("spiro-koleno45-125"), None);
        let tee = b.iter().find(|l| l.key == "spiro-t90-125-100").unwrap();
        // 11,50 € s DPH at the shop
        assert_eq!(tee.catalogue, Some((9.35, "€ bez DPH")));
        let bend = b.iter().find(|l| l.key == "spiro-koleno90-125").unwrap();
        assert_eq!(bend.catalogue, Some((7.20, "€ bez DPH")));
    }

    #[test]
    fn duct_sizing_keeps_the_valves_collar() {
        // 50 m³/h fits Ø80 at the branch velocity, but the valve is an
        // EFF-100: the duct stays Ø100 (George 2026-12-05)
        let mut doc = Document::from_model(creabim_core::sample::sample_house());
        let level = doc.model().levels().next().unwrap().0.id;
        let a = DVec3::new(2.5, 3.0, 2.6);
        let b = DVec3::new(2.5, 3.0, 3.0);
        let c = DVec3::new(5.5, 3.0, 3.0);
        let mut ids = vec![];
        for (x, y) in [(a, b), (b, c)] {
            let e = Element::new("Duct", ElementKind::Pipe(duct(level, "VZO", x, y)));
            ids.push(e.id);
            doc.commit(Transaction::new("duct").insert(e)).unwrap();
        }
        let mut v = Valve::new(ids[0], 0.0, "vyustO");
        v.product = Some("SA-EFF-100-SW".into());
        v.flow_m3h = Some(50.0);
        doc.commit(Transaction::new("v").insert(Element::new("Valve", ElementKind::Valve(v))))
            .unwrap();
        let limits = ductsizing::Limits::default();
        assert!(ductsizing::round_for(50.0, limits.of_system("VZO").1) < 100.0);
        let rows =
            ductsizing::size(doc.model(), "VZO", &heatloss::Opts::default(), limits).unwrap();
        assert!(!rows.is_empty());
        for r in rows {
            assert_eq!(r.proposed_mm, Some(100.0), "{r:?}");
        }
    }

    #[test]
    fn valve_noise_is_the_makers_between_its_points() {
        let v = valve("SA-EFF-100-SW").unwrap();
        assert_eq!(v.lwa(90.0), Some(35.0));
        assert_eq!(v.lwa(80.0), Some(32.0));
        // outside what the maker gives: nothing
        assert_eq!(v.lwa(30.0), None);
        assert_eq!(v.lwa(200.0), None);
        // the calculator's pressure drops are the handbook's curve's
        assert!((v.dp(90.0) - 38.0).abs() < 1.0);
        assert!((valve("SA-EFF-125-SW").unwrap().dp(140.0) - 52.0).abs() < 1.0);
    }

    #[test]
    fn a_new_design_replaces_the_old_one_of_its_rooms() {
        let n = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        assert!(of_design("Odvetranie 1.08 – potrubie Ø100", &n(&["1.08"])));
        assert!(of_design(
            "Odvetranie 1.07+1.08+1.12 – ventilátor TD",
            &n(&["1.12"])
        ));
        assert!(!of_design("Odvetranie 1.08 – potrubie Ø100", &n(&["1.07"])));
        assert!(!of_design("Rekuperácia – VZO 1.08", &n(&["1.08"])));
    }
}
