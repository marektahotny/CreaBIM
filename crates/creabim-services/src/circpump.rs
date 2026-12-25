//! Circulating pumps of real makers (George 2026-12-04): for the hot
//! water's circulation, chosen for the duty point the circulation
//! calculation finds (Qc, and the head of its critical loop) and put on
//! the circulation (C) where it comes back to the heater; for heating,
//! chosen for the heating calculation's flow and head and put on the
//! supply (UKP) by the heat source; and the makers' pump groups for an
//! underfloor heating manifold with its own mixed water.
//!
//! The data are the makers' own, as printed:
//! - Grundfos COMFORT PM: data booklet 98553150 05.2020 (type key, the
//!   product numbers, L1/H3/B1/B2, weights), Grundfos Product Center
//!   sheets 99164484 and 99164488 (7 W, 10 bar, 2–95 °C), and the
//!   brochure „COMFORT PM“ (pumpa.eu 03_CS_MAS00468: Qmax 0,7 m³/h,
//!   Hmax 1,2 m; the sheets print 14 dm, the lower is taken).
//! - Wilo Star-Z NOVA A and T: Wilo data sheet 18. 7. 2025 (pumpa.eu
//!   03_CS_tech-list_1) and wilo.com 4132761: Qmax 0,4 m³/h, H 1,0 m,
//!   L0 138 mm, G 1, 3–5 W (T 5–7 W), 10 bar.
//! - Wilo Yonos PICO: Wilo data sheet 24. 7. 2018 (product list: Qmax,
//!   Hmax, connection, L0, weight, article), wilo.com 4215513 (25/1-4:
//!   P1 4–20 W, 180 × 102 × 131 mm; it prints 4,3 m, the list 4 m, the
//!   lower is taken) and 4215504 (PICO plus 25/1-6: 6,0 m, 3,6 m³/h,
//!   4–40 W, 180 × 115 × 153 mm).
//! - HERZ PUMPFIX: data sheet 1 45XX XX, issue 0216 (the groups' order
//!   numbers and kvs; their pump Wilo Yonos PARA RS: 6,2 m, 3,3 m³/h).
//!   A group's own valves take (Q / kvs)² · 100 kPa off its pump's head.
//!
//! The makers print their Q-H curves only as pictures, so a pump's curve
//! here is the straight line from its highest head to its largest flow,
//! which a circulator's curve stays over (it is convex up): the head
//! read off it is never more than the pump gives.

/// What a pump is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Duty {
    /// Drinking hot water's circulation: a bronze or brass body.
    HotWater,
    /// Heating water.
    Heating,
}

/// A pump group: the pump between its maker's ball valves, thermometers
/// and check valve, with a mixing valve when `mixing`.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Group {
    /// DN of its connections.
    pub dn: u32,
    /// The group's kvs, m³/h.
    pub kvs: f64,
    #[serde(default)]
    pub mixing: bool,
}

/// A circulating pump, or a pump group.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CircPump {
    /// Its id in files ("GF-COMFORT-15-14-BXPM").
    pub id: &'static str,
    pub maker: &'static str,
    pub name: &'static str,
    /// The maker's product number.
    pub article: &'static str,
    /// The highest head, m, at no flow.
    pub h_max_m: f64,
    /// The largest flow, m³/h, at no head.
    pub q_max_m3h: f64,
    /// Power input, W: least and most (none: not printed).
    pub p1_w: Option<(f64, f64)>,
    /// Its connection ("Rp 1/2", "G 1").
    pub connection: &'static str,
    /// From port to port, mm.
    pub port_mm: f64,
    /// Its motor: how far it stands off the pipe, its width and its
    /// depth, mm.
    pub motor_mm: (f64, f64, f64),
    pub weight_kg: f64,
    /// A shut-off ball valve and a check valve in its body.
    pub valves: bool,
    /// What else it has: AUTOADAPT, a timer, a thermostat.
    pub about: &'static str,
    pub duty: Duty,
    /// A pump group's valves.
    pub group: Option<Group>,
    /// Where its data come from: the maker's data sheet or catalogue.
    pub source: &'static str,
}

impl CircPump {
    /// Its name as drawings and take-offs give it.
    pub fn full_name(&self) -> String {
        format!("{} {}", self.maker, self.name)
    }

    /// The head it gives at `q_m3h`, m: on the straight line under its
    /// curve; none past its largest flow.
    pub fn head_at(&self, q_m3h: f64) -> Option<f64> {
        let h =
            (q_m3h <= self.q_max_m3h).then_some(self.h_max_m * (1.0 - q_m3h / self.q_max_m3h))?;
        // a group's valves: Δp = (Q / kvs)² · 100 kPa, 1 m ≈ 9,81 kPa
        let valves = self
            .group
            .map_or(0.0, |g| (q_m3h / g.kvs).powi(2) * 100.0 / 9.81);
        Some((h - valves).max(0.0))
    }

    /// It carries `q_m3h` against `h_m`.
    pub fn fits(&self, q_m3h: f64, h_m: f64) -> bool {
        self.head_at(q_m3h).is_some_and(|h| h + 1e-9 >= h_m)
    }
}

#[allow(clippy::too_many_arguments)]
const fn gf(
    id: &'static str,
    name: &'static str,
    article: &'static str,
    connection: &'static str,
    port_mm: f64,
    h3: f64,
    weight_kg: f64,
    valves: bool,
    about: &'static str,
) -> CircPump {
    CircPump {
        id,
        maker: "Grundfos",
        name,
        article,
        h_max_m: 1.2,
        q_max_m3h: 0.7,
        p1_w: Some((7.0, 7.0)),
        connection,
        port_mm,
        motor_mm: (h3, 84.0, 79.5),
        weight_kg,
        valves,
        about,
        duty: Duty::HotWater,
        group: None,
        source: "Grundfos: COMFORT PM data booklet 98553150 05.2020; Grundfos Product Center 99164484, 99164488; brožúra COMFORT PM (pumpa.eu 03_CS_MAS00468)",
    }
}

/// The pumps, the one first that the calculation takes when it fits:
/// those with their own shut-off and check valve, the least power first.
pub const PUMPS: &[CircPump] = &[
    CircPump {
        id: "WILO-STARZ-NOVA-A",
        maker: "Wilo",
        name: "Star-Z NOVA A",
        article: "4132761",
        h_max_m: 1.0,
        q_max_m3h: 0.4,
        p1_w: Some((3.0, 5.0)),
        connection: "G 1",
        port_mm: 138.0,
        motor_mm: (119.0, 83.0, 84.0),
        weight_kg: 1.0,
        valves: true,
        about: "guľový uzáver a spätná klapka v telese",
        duty: Duty::HotWater,
        group: None,
        source: "Wilo Star-Z NOVA: technický list Wilo 18. 7. 2025 (pumpa.eu 03_CS_tech-list_1), wilo.com 4132761",
    },
    gf(
        "GF-COMFORT-15-14-BXPM",
        "COMFORT 15-14 BX PM",
        "97916772",
        "G 1",
        140.0,
        119.0,
        1.35,
        true,
        "uzatvárací ventil a spätná klapka v telese",
    ),
    gf(
        "GF-COMFORT-15-14-BXAPM",
        "COMFORT 15-14 BXA PM",
        "97916749",
        "G 1",
        140.0,
        129.0,
        1.35,
        true,
        "AUTOADAPT (snímač na výstupe TV); nie s termostatickými cirkulačnými ventilmi",
    ),
    gf(
        "GF-COMFORT-15-14-BXDTPM",
        "COMFORT 15-14 BXDT PM",
        "99831281",
        "G 1",
        140.0,
        124.0,
        1.2,
        true,
        "digitálne časové spínanie",
    ),
    CircPump {
        id: "WILO-STARZ-NOVA-T",
        maker: "Wilo",
        name: "Star-Z NOVA T",
        article: "4222650",
        h_max_m: 1.0,
        q_max_m3h: 0.4,
        p1_w: Some((5.0, 7.0)),
        connection: "G 1",
        port_mm: 138.0,
        motor_mm: (119.0, 83.0, 84.0),
        weight_kg: 1.2,
        valves: true,
        about: "časový spínač, regulácia teploty, termická dezinfekcia",
        duty: Duty::HotWater,
        group: None,
        source: "Wilo Star-Z NOVA: technický list Wilo 18. 7. 2025 (pumpa.eu 03_CS_tech-list_1), wilo.com 4132761",
    },
    gf(
        "GF-COMFORT-15-14-BPM",
        "COMFORT 15-14 B PM",
        "97916771",
        "Rp 1/2",
        80.0,
        119.0,
        1.0,
        false,
        "bez ventilov: uzáver a spätná klapka zvlášť",
    ),
    gf(
        "GF-COMFORT-15-14-BAPM",
        "COMFORT 15-14 BA PM",
        "97916757",
        "Rp 1/2",
        80.0,
        129.0,
        1.0,
        false,
        "AUTOADAPT; bez ventilov",
    ),
    gf(
        "GF-COMFORT-15-14-BDTPM",
        "COMFORT 15-14 BDT PM",
        "99812350",
        "Rp 1/2",
        80.0,
        124.0,
        1.0,
        false,
        "digitálne časové spínanie; bez ventilov",
    ),
    // heating: the smallest first; constant and variable Δp, three speeds
    yonos(
        "WILO-YONOS-PICO-15-1-6",
        "Yonos PICO 15/1-6",
        "4215512",
        6.0,
        3.5,
        None,
        "G 1",
        130.0,
        1.6,
    ),
    yonos(
        "WILO-YONOS-PICO-25-1-4",
        "Yonos PICO 25/1-4",
        "4215513",
        4.0,
        2.7,
        Some((4.0, 20.0)),
        "G 1 1/2",
        180.0,
        1.8,
    ),
    yonos(
        "WILO-YONOS-PICO-25-1-6",
        "Yonos PICO 25/1-6",
        "4215515",
        6.0,
        3.5,
        None,
        "G 1 1/2",
        180.0,
        1.8,
    ),
    yonos(
        "WILO-YONOS-PICO-PLUS-25-1-6",
        "Yonos PICO plus 25/1-6",
        "4215504",
        6.0,
        3.6,
        Some((4.0, 40.0)),
        "G 1 1/2",
        180.0,
        1.8,
    ),
    yonos(
        "WILO-YONOS-PICO-25-1-8",
        "Yonos PICO 25/1-8",
        "4215517",
        8.0,
        4.8,
        None,
        "G 1 1/2",
        180.0,
        1.9,
    ),
    // HERZ PUMPFIX groups with Wilo Yonos PARA RS
    herz(
        "HERZ-PUMPFIX-DIRECT-DN20",
        "PUMPFIX DIRECT DN 20 (Wilo Yonos PARA RS 15/6)",
        "1 4510 12",
        20,
        4.3,
        false,
    ),
    herz(
        "HERZ-PUMPFIX-DIRECT-DN25",
        "PUMPFIX DIRECT DN 25 (Wilo Yonos PARA RS 25/6)",
        "1 4510 13",
        25,
        5.8,
        false,
    ),
    herz(
        "HERZ-PUMPFIX-DIRECT-DN32",
        "PUMPFIX DIRECT DN 32 (Wilo Yonos PARA RS 30/6)",
        "1 4510 14",
        32,
        8.7,
        false,
    ),
    herz(
        "HERZ-PUMPFIX-MIX-DN20-4",
        "PUMPFIX MIX DN 20 kvs 4 (Wilo Yonos PARA RS 15/6)",
        "1 4511 31",
        20,
        4.0,
        true,
    ),
    herz(
        "HERZ-PUMPFIX-MIX-DN20-6",
        "PUMPFIX MIX DN 20 kvs 6,3 (Wilo Yonos PARA RS 15/6)",
        "1 4511 22",
        20,
        6.3,
        true,
    ),
    herz(
        "HERZ-PUMPFIX-MIX-DN25-4",
        "PUMPFIX MIX DN 25 kvs 4 (Wilo Yonos PARA RS 25/6)",
        "1 4511 17",
        25,
        4.0,
        true,
    ),
    herz(
        "HERZ-PUMPFIX-MIX-DN25-6",
        "PUMPFIX MIX DN 25 kvs 6,3 (Wilo Yonos PARA RS 25/6)",
        "1 4511 13",
        25,
        6.3,
        true,
    ),
    herz(
        "HERZ-PUMPFIX-MIX-DN25-10",
        "PUMPFIX MIX DN 25 kvs 10 (Wilo Yonos PARA RS 25/6)",
        "1 4511 18",
        25,
        10.0,
        true,
    ),
    herz(
        "HERZ-PUMPFIX-MIX-DN32-10",
        "PUMPFIX MIX DN 32 kvs 10 (Wilo Yonos PARA RS 30/6)",
        "1 4511 14",
        32,
        10.0,
        true,
    ),
    herz(
        "HERZ-PUMPFIX-MIX-DN32-16",
        "PUMPFIX MIX DN 32 kvs 16 (Wilo Yonos PARA RS 30/6)",
        "1 4511 15",
        32,
        16.0,
        true,
    ),
];

#[allow(clippy::too_many_arguments)]
const fn yonos(
    id: &'static str,
    name: &'static str,
    article: &'static str,
    h_max_m: f64,
    q_max_m3h: f64,
    p1_w: Option<(f64, f64)>,
    connection: &'static str,
    port_mm: f64,
    weight_kg: f64,
) -> CircPump {
    CircPump {
        id,
        maker: "Wilo",
        name,
        article,
        h_max_m,
        q_max_m3h,
        p1_w,
        connection,
        port_mm,
        // 25/1-4 as wilo.com gives it: 102 high, 131 wide
        motor_mm: (102.0, 131.0, 131.0),
        weight_kg,
        valves: false,
        about: "Δp-c, Δp-v, 3 otáčky; uzávery a spätná klapka zvlášť",
        duty: Duty::Heating,
        group: None,
        source: "Wilo Yonos PICO: technický list Wilo 24. 7. 2018, wilo.com 4215513 a 4215504",
    }
}

const fn herz(
    id: &'static str,
    name: &'static str,
    article: &'static str,
    dn: u32,
    kvs: f64,
    mixing: bool,
) -> CircPump {
    CircPump {
        id,
        maker: "HERZ",
        name,
        article,
        h_max_m: 6.2,
        q_max_m3h: 3.3,
        p1_w: None,
        connection: if dn == 20 {
            "G 1"
        } else if dn == 25 {
            "G 1 1/2"
        } else {
            "G 2"
        },
        port_mm: if dn == 20 { 130.0 } else { 180.0 },
        motor_mm: (102.0, 131.0, 131.0),
        weight_kg: 0.0,
        valves: true,
        about: if mixing {
            "čerpadlová skupina so zmiešavacím ventilom, guľové uzávery, teplomery, spätná klapka"
        } else {
            "čerpadlová skupina bez zmiešavania, guľové uzávery, teplomery, spätná klapka"
        },
        duty: Duty::Heating,
        group: Some(Group { dn, kvs, mixing }),
        source:
            "HERZ PUMPFIX: technický list 1 45XX XX, vydanie 0216 (čerpadlo Wilo Yonos PARA RS)",
    }
}

/// Every pump: the built-in ones ([`PUMPS`]) and after them those of the
/// element library (`cerpadla`), read once.
pub fn all() -> &'static [CircPump] {
    static ALL: std::sync::OnceLock<&'static [CircPump]> = std::sync::OnceLock::new();
    ALL.get_or_init(|| crate::extlib::devices(crate::extlib::PUMPS, PUMPS))
}

pub fn by_id(id: &str) -> Option<&'static CircPump> {
    all().iter().find(|p| p.id == id)
}

/// A pump as the element library holds it (`cerpadla/<id>.json`).
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PumpFile {
    pub id: String,
    pub maker: String,
    pub name: String,
    #[serde(default)]
    pub article: String,
    /// The highest head, m, at no flow.
    pub h_max_m: f64,
    /// The largest flow, m³/h, at no head.
    pub q_max_m3h: f64,
    /// Power input, W: least and most.
    #[serde(default)]
    pub p1_w: Option<(f64, f64)>,
    #[serde(default)]
    pub connection: String,
    pub port_mm: f64,
    /// Its motor: how far it stands off the pipe, width, depth, mm.
    pub motor_mm: (f64, f64, f64),
    #[serde(default)]
    pub weight_kg: f64,
    #[serde(default)]
    pub valves: bool,
    #[serde(default)]
    pub about: String,
    pub duty: Duty,
    #[serde(default)]
    pub group: Option<Group>,
    pub source: String,
}

impl crate::extlib::Device for CircPump {
    type File = PumpFile;

    fn code(&self) -> &str {
        self.id
    }

    fn from_file(f: PumpFile) -> Result<Self, String> {
        use crate::extlib::{check_number as num, check_text as text};
        crate::extlib::check_code(&f.id)?;
        text("maker", &f.maker, true, 200)?;
        text("name", &f.name, true, 200)?;
        text("article", &f.article, false, 100)?;
        text("connection", &f.connection, false, 100)?;
        text("about", &f.about, false, 1000)?;
        crate::extlib::check_source(&f.source)?;
        num("hMaxM", f.h_max_m, 0.01, 200.0)?;
        num("qMaxM3h", f.q_max_m3h, 0.001, 1000.0)?;
        if let Some((a, b)) = f.p1_w {
            num("p1W", a, 0.0, 100_000.0)?;
            num("p1W", b, a, 100_000.0)?;
        }
        num("portMm", f.port_mm, 1.0, 5000.0)?;
        num("motorMm", f.motor_mm.0, 0.0, 5000.0)?;
        num("motorMm", f.motor_mm.1, 0.0, 5000.0)?;
        num("motorMm", f.motor_mm.2, 0.0, 5000.0)?;
        num("weightKg", f.weight_kg, 0.0, 10_000.0)?;
        if let Some(g) = f.group {
            num("group.dn", g.dn as f64, 6.0, 1000.0)?;
            num("group.kvs", g.kvs, 0.01, 10_000.0)?;
        }
        Ok(CircPump {
            id: crate::extlib::keep(f.id),
            maker: crate::extlib::keep(f.maker),
            name: crate::extlib::keep(f.name),
            article: crate::extlib::keep(f.article),
            h_max_m: f.h_max_m,
            q_max_m3h: f.q_max_m3h,
            p1_w: f.p1_w,
            connection: crate::extlib::keep(f.connection),
            port_mm: f.port_mm,
            motor_mm: f.motor_mm,
            weight_kg: f.weight_kg,
            valves: f.valves,
            about: crate::extlib::keep(f.about),
            duty: f.duty,
            group: f.group,
            source: crate::extlib::keep(f.source),
        })
    }

    fn to_file(&self) -> PumpFile {
        PumpFile {
            id: self.id.into(),
            maker: self.maker.into(),
            name: self.name.into(),
            article: self.article.into(),
            h_max_m: self.h_max_m,
            q_max_m3h: self.q_max_m3h,
            p1_w: self.p1_w,
            connection: self.connection.into(),
            port_mm: self.port_mm,
            motor_mm: self.motor_mm,
            weight_kg: self.weight_kg,
            valves: self.valves,
            about: self.about.into(),
            duty: self.duty,
            group: self.group,
            source: self.source.into(),
        }
    }

    /// A pump in place of a built-in one keeps its duty and, for a pump
    /// group, its kind and size: a project's calculation chose it for them.
    fn keeps(&self, old: &Self) -> Result<(), String> {
        if self.duty != old.duty {
            return Err("the duty differs from the built-in pump".into());
        }
        let kind = |g: Option<Group>| g.map(|g| (g.dn, g.mixing));
        if kind(self.group) != kind(old.group) {
            return Err("the pump group's kind or size differs from the built-in one".into());
        }
        Ok(())
    }

    fn same(&self, old: &Self) -> bool {
        CircPump {
            source: old.source,
            ..*self
        } == *old
    }
}

/// The first hot water circulation pump that carries `q_m3h` against
/// `h_m`.
pub fn select(q_m3h: f64, h_m: f64) -> Option<&'static CircPump> {
    of(Duty::HotWater, None).find(|p| p.fits(q_m3h, h_m))
}

/// The pumps for `duty`: with `group` only the groups (`Some(true)`
/// mixing ones, `Some(false)` straight ones), else only the bare pumps.
pub fn of(duty: Duty, group: Option<bool>) -> impl Iterator<Item = &'static CircPump> {
    all().iter().filter(move |p| {
        p.duty == duty
            && match group {
                None => p.group.is_none(),
                Some(m) => p.group.is_some_and(|g| g.mixing == m),
            }
    })
}

/// The first pump (or group) for `duty` that carries `q_m3h` against
/// `h_m`.
pub fn select_for(
    duty: Duty,
    group: Option<bool>,
    q_m3h: f64,
    h_m: f64,
) -> Option<&'static CircPump> {
    of(duty, group).find(|p| p.fits(q_m3h, h_m))
}

/// Where the hot water circulation's pump goes: on the circulation's
/// first flat stretch from the heater (the tree's root). Its pipe, the
/// place along it (0 its start, 1 its end) and whether the water runs
/// from the pipe's end to its start.
pub fn place(model: &creabim_core::Model) -> Option<(creabim_core::ElementId, f64, bool)> {
    place_on(model, "C", creabim_core::fixture::ConnKind::C, None, true)
}

/// Where a pump goes on system `code`: on its first flat stretch from
/// the source (the tree's root), or with `before` on the stretch that
/// reaches that terminal (a manifold), near its end. The water runs
/// towards the root when `to_root` (a circulation), else away from it.
pub fn place_on(
    model: &creabim_core::Model,
    code: &str,
    conn: creabim_core::fixture::ConnKind,
    before: Option<creabim_core::ElementId>,
    to_root: bool,
) -> Option<(creabim_core::ElementId, f64, bool)> {
    let tree = crate::tree::build_objects(model, code, conn, true)?;
    let s = match before {
        Some(id) => {
            let k = tree.terminals.iter().position(|t| t.id == id)?;
            // the last flat stretch on the way to it
            let mut i = tree
                .stretches
                .iter()
                .position(|s| s.terminals.contains(&k))?;
            for _ in 0..8 {
                let s = &tree.stretches[i];
                if !s.is_vertical() && s.length() > 0.12 {
                    break;
                }
                match s.parent {
                    Some(p) => i = p,
                    None => break,
                }
            }
            &tree.stretches[i]
        }
        None => {
            let kids = tree.children();
            let mut i = 0;
            // past risers, to the first flat piece the pump fits on (a
            // riser is a point in plan): by the heater, before the pipe
            // drops into the floor
            for _ in 0..8 {
                let s = tree.stretches.get(i)?;
                if !s.is_vertical() && s.length() > 0.12 {
                    break;
                }
                match kids[i].first() {
                    Some(&k) => i = k,
                    None => break,
                }
            }
            tree.stretches.get(i)?
        }
    };
    let len = s.length();
    let d = 0.3_f64.min(len * 0.5);
    let dir = (s.b - s.a).normalize_or_zero();
    let at = if before.is_some() {
        s.b - dir * d
    } else {
        s.a + dir * d
    };
    let p = &s.pipe;
    let z = glam::DVec3::Z * model.level(p.level).map_or(0.0, |l| l.elevation);
    let (a, b) = (p.start + z, p.end + z);
    let ab = b - a;
    let t = ((at - a).dot(ab) / ab.length_squared().max(1e-12)).clamp(0.0, 1.0);
    let flow = if to_root { s.a - s.b } else { s.b - s.a };
    Some((s.id, t, flow.dot(ab) < 0.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picks_the_first_that_fits() {
        // George's house: 29,5 l/h against 10,5 kPa ≈ 1,07 m
        let p = select(0.0295, 1.07).unwrap();
        assert_eq!(p.id, "GF-COMFORT-15-14-BXPM");
        // Wilo's line gives 0,93 m there
        assert!(!by_id("WILO-STARZ-NOVA-A").unwrap().fits(0.0295, 1.07));
        assert_eq!(select(0.03, 0.5).unwrap().id, "WILO-STARZ-NOVA-A");
        assert!(select(0.03, 2.0).is_none());
        assert!(by_id("GF-COMFORT-15-14-BPM")
            .unwrap()
            .head_at(0.8)
            .is_none());
    }
}
