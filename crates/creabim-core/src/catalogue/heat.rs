//! Heat sources and hot water heating, as PilonDesigner's `equiplib.ts`:
//! an indirectly heated hot water cylinder, a wall-hung condensing gas
//! boiler (system or combination) and a split air-to-water heat pump:
//! its outdoor unit and its indoor one, a wall hydromodule or one with a
//! hot water cylinder built in. The heat pump is Panasonic's Aquarea
//! (bi-bloc J and H, all-in-one J) with its catalogue's sizes and
//! outputs; the cylinder is Dražice's OKC with one coil (its manual's
//! dimensions, connections and data); the boilers keep the ranges usual
//! on the Slovak and Czech market, to be replaced by a maker's own.
//!
//! Each connection is a small `Connection <code> DN<n>` part where its
//! pipe joins ([`crate::fixture::part_connectors`]).

use super::{appliance_white, cuboid, cylinder, look, metal, v2, v3, Build, Look};
use crate::objects::{CatalogueObject, Mount, ObjectCategory};
use crate::Hatch;

/// Which piece of plant.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HeatKind {
    /// Indirectly heated hot water cylinder, standing.
    Cylinder,
    /// Condensing gas boiler heating a cylinder.
    Boiler,
    /// Condensing gas boiler with instantaneous hot water.
    BoilerCombi,
    /// Air-to-water heat pump, outdoor unit.
    HpOutdoor,
    /// Air-to-water heat pump, outdoor unit: Midea M thermal Arctic
    /// split ([`super::midea`]).
    HpOutdoorMidea,
    /// Heat pump indoor unit: a wall hydromodule.
    HpIndoor,
    /// Heat pump indoor unit with a hot water cylinder built in.
    HpIndoorCylinder,
    /// Midea M thermal Arctic split indoor unit: the wall-hung hydronic
    /// box HB-A60/A100/A160 ([`super::midea::Hydrobox`]).
    HpIndoorMidea,
    /// Midea M thermal Arctic split indoor unit with a 190 l tank built
    /// in (HBT-A100/190, 4–10 kW).
    HpIndoorMideaTank190,
    /// Midea M thermal Arctic split indoor unit with a 240 l tank built
    /// in (HBT-A100/240 for 4–10 kW, HBT-A160/240 for 12–16 kW).
    HpIndoorMideaTank240,
}

impl HeatKind {
    pub const ALL: [HeatKind; 10] = [
        HeatKind::Cylinder,
        HeatKind::Boiler,
        HeatKind::BoilerCombi,
        HeatKind::HpOutdoor,
        HeatKind::HpOutdoorMidea,
        HeatKind::HpIndoor,
        HeatKind::HpIndoorCylinder,
        HeatKind::HpIndoorMidea,
        HeatKind::HpIndoorMideaTank190,
        HeatKind::HpIndoorMideaTank240,
    ];

    /// Midea's M thermal Arctic split: its outdoor and indoor units.
    pub fn is_midea(self) -> bool {
        matches!(
            self,
            HeatKind::HpOutdoorMidea
                | HeatKind::HpIndoorMidea
                | HeatKind::HpIndoorMideaTank190
                | HeatKind::HpIndoorMideaTank240
        )
    }

    /// A heat pump's outdoor or indoor unit.
    pub fn is_heat_pump(self) -> bool {
        !matches!(
            self,
            HeatKind::Cylinder | HeatKind::Boiler | HeatKind::BoilerCombi
        )
    }

    /// PilonDesigner's name of the kind.
    pub fn id(self) -> &'static str {
        match self {
            HeatKind::Cylinder => "zasobnik",
            HeatKind::Boiler => "kotol",
            HeatKind::BoilerCombi => "kotolKombi",
            HeatKind::HpOutdoor => "tcVonk",
            HeatKind::HpOutdoorMidea => "tcVonkMidea",
            HeatKind::HpIndoor => "tcVnut",
            HeatKind::HpIndoorCylinder => "tcVnutZas",
            HeatKind::HpIndoorMidea => "tcVnutMidea",
            HeatKind::HpIndoorMideaTank190 => "tcVnutZasMidea190",
            HeatKind::HpIndoorMideaTank240 => "tcVnutZasMidea240",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            HeatKind::Cylinder => "Zásobník TV nepriamo ohrievaný Dražice OKC (stojatý)",
            HeatKind::Boiler => "Plynový kondenzačný kotol – systémový (s ohrevom zásobníka)",
            HeatKind::BoilerCombi => {
                "Plynový kondenzačný kotol – kombinovaný (prietokový ohrev TV)"
            }
            HeatKind::HpOutdoor => "Tepelné čerpadlo vzduch–voda split – vonkajšia jednotka",
            HeatKind::HpOutdoorMidea => {
                "Tepelné čerpadlo vzduch–voda split Midea – vonkajšia jednotka"
            }
            HeatKind::HpIndoor => "Tepelné čerpadlo – vnútorná jednotka (hydromodul nástenný)",
            HeatKind::HpIndoorCylinder => {
                "Tepelné čerpadlo – vnútorná jednotka s integrovaným zásobníkom TV"
            }
            HeatKind::HpIndoorMidea => {
                "Tepelné čerpadlo Midea – vnútorná jednotka (hydrobox nástenný)"
            }
            HeatKind::HpIndoorMideaTank190 => {
                "Tepelné čerpadlo Midea – vnútorná jednotka so zásobníkom TV 190 l"
            }
            HeatKind::HpIndoorMideaTank240 => {
                "Tepelné čerpadlo Midea – vnútorná jednotka so zásobníkom TV 240 l"
            }
        }
    }

    /// What it is, without its maker, as the technical reports name it
    /// (George 2026-12-16: no maker named, the kind and its parameters).
    pub fn neutral(self) -> &'static str {
        match self {
            HeatKind::Cylinder => "nepriamo ohrievaný zásobník TV (stojatý)",
            HeatKind::Boiler => "plynový kondenzačný kotol – systémový (s ohrevom zásobníka)",
            HeatKind::BoilerCombi => {
                "plynový kondenzačný kotol – kombinovaný (prietokový ohrev TV)"
            }
            HeatKind::HpOutdoor | HeatKind::HpOutdoorMidea => {
                "tepelné čerpadlo vzduch–voda split – vonkajšia jednotka"
            }
            HeatKind::HpIndoor | HeatKind::HpIndoorMidea => {
                "vnútorná jednotka tepelného čerpadla (nástenný hydromodul)"
            }
            HeatKind::HpIndoorCylinder => {
                "vnútorná jednotka tepelného čerpadla s integrovaným zásobníkom TV"
            }
            HeatKind::HpIndoorMideaTank190 => {
                "vnútorná jednotka tepelného čerpadla s integrovaným zásobníkom TV 190 l"
            }
            HeatKind::HpIndoorMideaTank240 => {
                "vnútorná jednotka tepelného čerpadla s integrovaným zásobníkom TV 240 l"
            }
        }
    }

    /// The sizes of its range: litres for a cylinder, else rated kW.
    pub fn sizes(self) -> &'static [u32] {
        match self {
            // Dražice OKC with one coil (NTR/BP, R/BP/S)
            HeatKind::Cylinder => &[160, 200, 300, 500],
            HeatKind::Boiler => &[12, 16, 20, 25, 30, 35],
            HeatKind::BoilerCombi => &[25, 30, 35],
            // Panasonic Aquarea all-in-one J: the 185 l unit with the J
            // outdoor units only
            HeatKind::HpIndoorCylinder => &[3, 5, 7, 9],
            // Midea M thermal Arctic split; the 190 l tank unit goes
            // with 4–10 kW only
            HeatKind::HpOutdoorMidea | HeatKind::HpIndoorMidea | HeatKind::HpIndoorMideaTank240 => {
                &[4, 6, 8, 10, 12, 14, 16]
            }
            HeatKind::HpIndoorMideaTank190 => &[4, 6, 8, 10],
            // Panasonic Aquarea bi-bloc J (R32) and H (R410A) kits
            _ => &[3, 5, 7, 9, 12, 16],
        }
    }

    /// The unit its sizes are in.
    pub fn unit(self) -> &'static str {
        if self == HeatKind::Cylinder {
            "l"
        } else {
            "kW"
        }
    }

    /// The smallest of the range that covers `need` (the largest when
    /// none does).
    pub fn pick(self, need: f64) -> u32 {
        let s = self.sizes();
        s.iter()
            .copied()
            .find(|x| *x as f64 >= need - 1e-9)
            .unwrap_or(s[s.len() - 1])
    }

    /// `size` if the range has it, else the nearest that covers it.
    pub fn size(self, size: u32) -> u32 {
        if self.sizes().contains(&size) {
            size
        } else {
            self.pick(size as f64)
        }
    }
}

/// A connection: where a pipe joins, in PilonDesigner's axes (x to the
/// right, y to the back, z up; metres from the middle of the footprint).
#[derive(Clone, Debug, PartialEq)]
pub struct HeatPort {
    pub name: &'static str,
    /// The system's code: SV, TV, C, K, UKP, UKS, P (gas); CH
    /// (refrigerant), E (power) and INE (flue) have no pipe to join yet.
    pub code: &'static str,
    pub at: [f64; 3],
    pub dn: u32,
}

/// The kind and size of a heat unit from its catalogue key
/// ("heat-tcvonkmidea-8", as placed "starter/heat-tcvonkmidea-8").
pub fn from_key(key: &str) -> Option<(HeatKind, u32)> {
    let key = key.rsplit('/').next().unwrap_or(key);
    let rest = key.strip_prefix("heat-")?;
    let (id, size) = rest.rsplit_once('-')?;
    let size = size.parse().ok()?;
    HeatKind::ALL
        .into_iter()
        .find(|k| k.id().eq_ignore_ascii_case(id))
        .map(|k| (k, size))
}

/// One piece of plant worked out: its size, connections and data.
#[derive(Clone, Debug, PartialEq)]
pub struct HeatUnit {
    pub kind: HeatKind,
    pub size: u32,
    pub name: String,
    pub ifc: &'static str,
    /// Width, depth and height, m.
    pub dims: [f64; 3],
    pub ports: Vec<HeatPort>,
    /// Its data sheet: name and value with its unit.
    pub params: Vec<(String, String)>,
}

/// One Dražice OKC cylinder with one coil, as the maker's manual prints
/// it (Dražice's operating and installation manual for OKC NTR/BP and
/// OKC R/BP/S, English edition of 25. 8. 2026, ch. 1.2.2–1.2.3 and 1.3.2–1.3.3, figures 1,
/// 3, 4, 5 and tables 1, 3, 5, 6, 10; read from George's screenshots
/// 2026-11-29). Heights are from the floor under the feet (feet 5–15 mm
/// more), m.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Okc {
    pub size: u32,
    pub model: &'static str,
    /// Real capacity, l.
    pub litres: u32,
    pub kg: u32,
    /// Jacket diameter D, height A, depth to the end of the connections B.
    pub d: f64,
    pub a: f64,
    pub b: f64,
    /// Cold water in E, hot water out F, circulation G.
    pub cold: f64,
    pub hot: f64,
    pub circ: f64,
    /// Coil: heating water in M, out L.
    pub coil_in: f64,
    pub coil_out: f64,
    /// Sensor sleeve P (1/2" female).
    pub sensor: f64,
    /// 6/4" female socket for an electric heating unit, I; none on the
    /// 160 l.
    pub heater: Option<f64>,
    /// Inspection flange J.
    pub flange: f64,
    /// Water connections (male), coil connections (male).
    pub water_thread: &'static str,
    pub coil_thread: &'static str,
    /// Coil area m², coil output kW (heating water 80 °C, 720 l/h).
    pub coil_m2: f64,
    pub coil_kw: f64,
    /// Continuous hot water output (45 °C) with the coil, l/h; none
    /// where the manual prints none.
    pub continuous: Option<u32>,
    /// Heating time 10 → 60 °C with the coil, min.
    pub heat_up_min: u32,
    /// Static loss, W; energy efficiency class.
    pub loss_w: f64,
    pub class: &'static str,
    /// Highest operating pressure in the tank and the coil, bar.
    pub tank_bar: u32,
    pub coil_bar: u32,
    /// Safety valve opening pressure, MPa (table 10 and the one after
    /// it); none where the read pages print none.
    pub safety_mpa: Option<&'static str>,
}

pub const OKC: [Okc; 4] = [
    Okc {
        size: 160,
        model: "OKC 160 NTR/BP",
        litres: 148,
        kg: 76,
        d: 0.584,
        a: 1.045,
        b: 0.660,
        cold: 0.075,
        hot: 0.962,
        circ: 0.645,
        coil_in: 0.775,
        coil_out: 0.205,
        sensor: 0.350,
        heater: None,
        flange: 0.255,
        water_thread: "3/4\"",
        coil_thread: "1\"",
        coil_m2: 1.19,
        coil_kw: 27.0,
        continuous: Some(990),
        heat_up_min: 19,
        loss_w: 75.0,
        class: "C",
        tank_bar: 6,
        coil_bar: 10,
        safety_mpa: Some("0,6"),
    },
    Okc {
        size: 200,
        model: "OKC 200 NTR/BP",
        litres: 208,
        kg: 92,
        d: 0.584,
        a: 1.355,
        b: 0.660,
        cold: 0.075,
        hot: 1.275,
        circ: 0.945,
        coil_in: 0.775,
        coil_out: 0.205,
        sensor: 0.350,
        heater: Some(0.810),
        flange: 0.255,
        water_thread: "3/4\"",
        coil_thread: "1\"",
        coil_m2: 1.19,
        coil_kw: 27.0,
        continuous: Some(990),
        heat_up_min: 27,
        loss_w: 82.0,
        class: "C",
        tank_bar: 6,
        coil_bar: 10,
        safety_mpa: Some("0,6"),
    },
    Okc {
        size: 300,
        model: "OKC 300 R/BP/S",
        litres: 296,
        kg: 112,
        d: 0.690,
        a: 1.560,
        b: 0.752,
        cold: 0.079,
        hot: 1.451,
        circ: 0.759,
        coil_in: 0.859,
        coil_out: 0.331,
        sensor: 0.439,
        heater: Some(0.897),
        flange: 0.325,
        water_thread: "1\"",
        coil_thread: "1\"",
        coil_m2: 1.5,
        coil_kw: 35.0,
        continuous: None,
        heat_up_min: 30,
        loss_w: 62.0,
        class: "B",
        tank_bar: 10,
        coil_bar: 10,
        safety_mpa: Some("1"),
    },
    Okc {
        size: 500,
        model: "OKC 500 R/BP/S",
        litres: 447,
        kg: 149,
        d: 0.740,
        a: 1.872,
        b: 0.805,
        cold: 0.055,
        hot: 1.791,
        circ: 1.253,
        coil_in: 0.973,
        coil_out: 0.228,
        sensor: 0.380,
        heater: Some(1.041),
        flange: 0.288,
        water_thread: "1\"",
        coil_thread: "3/4\"",
        coil_m2: 2.0,
        coil_kw: 58.0,
        continuous: None,
        heat_up_min: 26,
        loss_w: 79.5,
        class: "B",
        tank_bar: 10,
        coil_bar: 10,
        safety_mpa: None,
    },
];

/// The OKC of `size` l (the largest when the range has none).
pub fn okc(size: u32) -> &'static Okc {
    OKC.iter().find(|o| o.size == size).unwrap_or(&OKC[3])
}

/// DN of a pipe thread.
fn thread_dn(t: &str) -> u32 {
    match t {
        "1/2\"" => 15,
        "3/4\"" => 20,
        "1\"" => 25,
        _ => 32,
    }
}

/// The seasonal performance factor of a heat pump for space heating: the
/// maker's SCOP (EN 14825, average climate) at flow water 35 °C up to a
/// flow of 35 °C, above that at 55 °C (the makers print no other, and the
/// lower number is the safe one). None where the catalogue prints none.
pub fn seasonal(kind: HeatKind, size: u32, t_flow: f64) -> Option<f64> {
    if !kind.is_heat_pump() {
        return None;
    }
    let (w35, w55) = if kind.is_midea() {
        super::midea::arctic(size).scop
    } else {
        AQUAREA.iter().find(|a| a.size == size)?.scop
    };
    let v = if t_flow <= 35.0 { w35 } else { w55 };
    (v > 0.0).then_some(v)
}

/// COP of water heating (EN 16147, average climate) of a heat pump's
/// indoor unit with its own tank; none where the maker prints none.
pub fn seasonal_dhw(kind: HeatKind, size: u32) -> Option<f64> {
    (kind.is_midea() && kind.is_heat_pump())
        .then(|| tank_litres(kind))
        .flatten()
        .map(|l| super::midea::dhw_cop(size, l as u32))
}

/// One Panasonic Aquarea bi-bloc kit, as its catalogue prints it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Aquarea {
    /// Rated kW (A7/W35).
    pub size: u32,
    pub kit: &'static str,
    pub outdoor: &'static str,
    pub indoor: &'static str,
    /// Outdoor unit width, height, depth, m.
    pub out_whd: [f64; 3],
    pub out_kg: f64,
    pub in_kg: f64,
    /// Heating kW and COP at A7, A2, A-7 (W35, then W55); none where
    /// the catalogue read prints only A7 (the H kits).
    pub w35: [(f64, f64); 3],
    pub w55: [(f64, f64); 3],
    pub full_curve: bool,
    /// SCOP, average climate, W35 / W55; 0 where not read.
    pub scop: (f64, f64),
    /// Outdoor sound power at full load, heating, dB; 0 where not read.
    pub lw: u32,
    /// Integrated electric backup heater, kW.
    pub backup: f64,
    /// Refrigerant pipes, liquid and gas, inch (mm).
    pub pipes: (&'static str, &'static str),
    /// Refrigerant pipe length range, m, and height difference, m.
    pub length: (&'static str, u32),
    /// R32 charge, kg; 0 for the R410A kits (not read).
    pub charge: f64,
}

/// The Panasonic Aquarea bi-bloc kits (catalogue "Aquarea Bi-bloc J
/// R32", panasonicproclub.com, and Panasonic Aquarea 2023–2024, p. 17
/// and 18; read 2026-11-22). The H kits' A7 values and sizes are from
/// the 2023–2024 catalogue's p. 18 as read; their A2/A-7 points are not
/// printed in what could be read, so their curve holds A7 only and the
/// sizing does not take them.
pub const AQUAREA: [Aquarea; 6] = [
    Aquarea {
        size: 3,
        kit: "KIT-WC03J3E5",
        outdoor: "WH-UD03JE5",
        indoor: "WH-SDC0305J3E5",
        out_whd: [0.824, 0.622, 0.298],
        out_kg: 37.0,
        in_kg: 42.0,
        w35: [(3.20, 5.33), (3.20, 3.64), (3.30, 2.80)],
        w55: [(3.20, 2.81), (3.20, 2.19), (3.20, 1.79)],
        full_curve: true,
        scop: (5.07, 3.47),
        lw: 60,
        backup: 3.0,
        pipes: ("1/4\" (6,35)", "1/2\" (12,70)"),
        length: ("3–25", 20),
        charge: 0.9,
    },
    Aquarea {
        size: 5,
        kit: "KIT-WC05J3E5",
        outdoor: "WH-UD05JE5",
        indoor: "WH-SDC0305J3E5",
        out_whd: [0.824, 0.622, 0.298],
        out_kg: 37.0,
        in_kg: 42.0,
        w35: [(5.00, 5.00), (4.20, 3.18), (4.20, 2.59)],
        w55: [(5.00, 2.72), (4.10, 1.99), (3.55, 1.71)],
        full_curve: true,
        scop: (5.07, 3.47),
        lw: 64,
        backup: 3.0,
        pipes: ("1/4\" (6,35)", "1/2\" (12,70)"),
        length: ("3–25", 20),
        charge: 0.9,
    },
    Aquarea {
        size: 7,
        kit: "KIT-WC07J3E5",
        outdoor: "WH-UD07JE5",
        indoor: "WH-SDC0709J3E5",
        out_whd: [0.875, 0.795, 0.320],
        out_kg: 61.0,
        in_kg: 42.0,
        w35: [(7.00, 4.76), (6.85, 3.41), (5.60, 2.87)],
        w55: [(7.00, 2.82), (6.20, 2.21), (5.25, 1.94)],
        full_curve: true,
        scop: (4.90, 3.32),
        lw: 68,
        backup: 3.0,
        pipes: ("1/4\" (6,35)", "5/8\" (15,88)"),
        length: ("3–50", 30),
        charge: 1.27,
    },
    Aquarea {
        size: 9,
        kit: "KIT-WC09J3E5",
        outdoor: "WH-UD09JE5-1",
        indoor: "WH-SDC0709J3E5",
        out_whd: [0.875, 0.795, 0.320],
        out_kg: 61.0,
        in_kg: 42.0,
        w35: [(9.00, 4.48), (7.00, 3.40), (6.12, 2.78)],
        w55: [(8.95, 2.78), (6.30, 2.16), (5.90, 1.93)],
        full_curve: true,
        scop: (4.90, 3.32),
        lw: 69,
        backup: 3.0,
        pipes: ("1/4\" (6,35)", "5/8\" (15,88)"),
        length: ("3–50", 30),
        charge: 1.27,
    },
    Aquarea {
        size: 12,
        kit: "KIT-WC12H6E5",
        outdoor: "WH-UD12HE5",
        indoor: "WH-SDC12H6E5",
        out_whd: [0.900, 1.340, 0.320],
        out_kg: 101.0,
        in_kg: 43.0,
        w35: [(12.00, 4.74), (0.0, 0.0), (0.0, 0.0)],
        w55: [(12.00, 0.0), (0.0, 0.0), (0.0, 0.0)],
        full_curve: false,
        scop: (0.0, 0.0),
        lw: 0,
        backup: 6.0,
        pipes: ("", ""),
        length: ("", 0),
        charge: 0.0,
    },
    Aquarea {
        size: 16,
        kit: "KIT-WC16H6E5",
        outdoor: "WH-UD16HE5",
        indoor: "WH-SDC16H6E5",
        out_whd: [0.900, 1.340, 0.320],
        out_kg: 101.0,
        in_kg: 44.0,
        w35: [(16.00, 4.28), (0.0, 0.0), (0.0, 0.0)],
        w55: [(14.50, 0.0), (0.0, 0.0), (0.0, 0.0)],
        full_curve: false,
        scop: (0.0, 0.0),
        lw: 0,
        backup: 6.0,
        pipes: ("", ""),
        length: ("", 0),
        charge: 0.0,
    },
];

/// The kit of `size` kW (the nearest of the range).
pub fn aquarea(size: u32) -> &'static Aquarea {
    let size = HeatKind::HpOutdoor.size(size);
    AQUAREA
        .iter()
        .find(|a| a.size == size)
        .unwrap_or(&AQUAREA[3])
}

/// The Panasonic Aquarea all-in-one J indoor unit with its 185 l
/// stainless tank: width, height, depth, m (catalogue 2023–2024, p. 16).
pub const ALL_IN_ONE_WHD: [f64; 3] = [0.599, 1.642, 0.602];

/// Outdoor unit: width, height, depth and its fans. The catalogue does
/// not say how many fans a unit has: the 1340 mm tall H units are drawn
/// with two, the lower ones with one.
fn outdoor_row(size: u32) -> [f64; 4] {
    let a = aquarea(size);
    let [w, h, d] = a.out_whd;
    [w, h, d, if h > 1.0 { 2.0 } else { 1.0 }]
}

/// A number as Slovak drawings write it: a decimal comma, no trailing
/// zeros.
fn n(v: f64, decimals: usize) -> String {
    let s = format!("{v:.decimals$}");
    let s = if s.contains('.') {
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    } else {
        s
    };
    s.replace('.', ",")
}

fn r1(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}
fn r2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}
fn mm(v: f64) -> String {
    format!("{:.0}", v * 1000.0)
}

/// The electric backup heater of the indoor unit, kW (Panasonic: 3 kW
/// in the J kits, 6 kW in the H kits).
/// The hot water tank a heat pump's indoor unit holds, l: Panasonic's
/// all-in-one 185 l, Midea's 190 or 240 l; none for the others.
pub fn tank_litres(kind: HeatKind) -> Option<f64> {
    match kind {
        HeatKind::HpIndoorCylinder => Some(185.0),
        HeatKind::HpIndoorMideaTank190 => Some(190.0),
        HeatKind::HpIndoorMideaTank240 => Some(240.0),
        _ => None,
    }
}

pub fn backup_kw(size: u32) -> f64 {
    aquarea(size).backup
}

/// The outdoor units sized by their output curve.
pub fn is_hp_outdoor(kind: HeatKind) -> bool {
    matches!(kind, HeatKind::HpOutdoor | HeatKind::HpOutdoorMidea)
}

/// The electric backup heater of `kind`'s indoor unit, kW: none where
/// the catalogue gives it no output (Midea: optional, made to order).
pub fn backup_of(kind: HeatKind, size: u32) -> Option<f64> {
    match kind {
        // the units with a tank: 3 kW mounted as standard (data book,
        // integrated tank); the hydronic box: optional, no output given
        HeatKind::HpIndoorMideaTank190 | HeatKind::HpIndoorMideaTank240 => Some(3.0),
        k if k.is_midea() => None,
        _ => Some(backup_kw(size)),
    }
}

/// Whether `kind`'s kit of `size` has a catalogue curve down to A-7.
pub fn has_curve_of(kind: HeatKind, size: u32) -> bool {
    match kind {
        k if k.is_midea() => true,
        _ => has_curve(size),
    }
}

/// `kind`'s output curve at flow temperature `t_flow`: Panasonic by
/// [`hp_curve`], Midea by its catalogue's table of maximum output from
/// −25 to +15 °C ([`super::midea::curve`]).
pub fn curve_of(kind: HeatKind, size: u32, t_flow: f64) -> Vec<(f64, f64)> {
    match kind {
        k if k.is_midea() => super::midea::curve(size, t_flow),
        _ => hp_curve(size, t_flow),
    }
}

/// The heat pump's output, kW, by outside temperature (°C) at a flow
/// temperature of 35 or 55 °C, as the catalogue prints it: A-7, A2 and
/// A7. The H kits have their A7 point only.
pub fn hp_points(size: u32, w55: bool) -> Vec<(f64, f64)> {
    let a = aquarea(size);
    let row = if w55 { a.w55 } else { a.w35 };
    if !a.full_curve {
        return vec![(7.0, row[0].0)];
    }
    vec![(-7.0, row[2].0), (2.0, row[1].0), (7.0, row[0].0)]
}

/// Whether the kit has the catalogue's whole curve (A-7 to A7), so it
/// can be sized by its bivalence point.
pub fn has_curve(size: u32) -> bool {
    aquarea(size).full_curve
}

/// The curve at flow temperature `t_flow`: between the catalogue's W35
/// and W55 points in a line (held at W35 under 35 °C, at W55 over 55 °C).
/// Under A-7 the catalogue prints nothing: the output is held at its
/// A-7 value there, down to the unit's −20 °C limit.
pub fn hp_curve(size: u32, t_flow: f64) -> Vec<(f64, f64)> {
    let (a, b) = (hp_points(size, false), hp_points(size, true));
    let k = ((t_flow - 35.0) / 20.0).clamp(0.0, 1.0);
    let mut pts: Vec<(f64, f64)> = a
        .iter()
        .zip(&b)
        .map(|((t, qa), (_, qb))| (*t, r2(qa + (qb - qa) * k)))
        .collect();
    if pts.len() > 1 {
        pts.insert(0, (-20.0, pts[0].1));
    }
    pts
}

/// The unit of `kind` in `size` (the nearest of its range).
/// The heat source or cylinder a catalogue key names
/// (`heat-tcvonkmidea-8`, as [`unit`] keys them): its kind and size.
pub fn of_key(key: &str) -> Option<(HeatKind, u32)> {
    let key = key.rsplit('/').next().unwrap_or(key);
    let (id, size) = key.strip_prefix("heat-")?.rsplit_once('-')?;
    let kind = HeatKind::ALL
        .into_iter()
        .find(|k| k.id().to_lowercase() == id)?;
    Some((kind, size.parse().ok()?))
}

/// What a legend says of a heat source or cylinder (George 2026-11-29:
/// its output and basic data): its data sheet less the sizes,
/// connections, weights and sources, and of a heat pump's outputs those
/// at A7/W35, A-7/W35 and A7/W55 only.
pub fn legend_params(u: &HeatUnit) -> Vec<(String, String)> {
    // a Midea indoor unit: its name and only the DHW cylinder volume,
    // the electric backup heater and the expansion vessel (George
    // 2026-11-29: lines 1, 3, 8 and 13 of its sheet)
    if matches!(
        u.kind,
        HeatKind::HpIndoorMidea | HeatKind::HpIndoorMideaTank190 | HeatKind::HpIndoorMideaTank240
    ) {
        const KEPT: [&str; 3] = ["Objem zásobníka TV", "Elektrický dohrev", "Expanzná nádoba"];
        return u
            .params
            .iter()
            .filter(|(k, _)| KEPT.iter().any(|x| k.starts_with(x)))
            .cloned()
            .collect();
    }
    // a Midea outdoor unit: its name, the output at A-7/W35 and the
    // refrigerant (George 2026-11-29: lines 1, 5 and 10 of its sheet)
    if u.kind == HeatKind::HpOutdoorMidea {
        return u
            .params
            .iter()
            .filter(|(k, _)| k == "Tepelný výkon A-7/W35" || k.starts_with("Chladivo"))
            .cloned()
            .collect();
    }
    const LEFT_OUT: [&str; 15] = [
        "Rozmer",
        "Hmotnosť",
        "Prípojk",
        "Výšky",
        "Puzdro",
        "Nátrubok",
        "Hĺbka",
        "Zdroj údajov",
        "Pozn.",
        "Rúrky chladiva",
        "Dĺžka potrubia",
        "Objem vody v jednotke",
        "Výrobca a typ",
        "Zásobník TV (dodávka stavby)",
        "Akumulačná",
    ];
    u.params
        .iter()
        .filter(|(k, _)| !LEFT_OUT.iter().any(|x| k.starts_with(x)))
        .filter(|(k, _)| {
            !k.starts_with("Tepelný výkon A")
                || ["A7/W35", "A-7/W35", "A7/W55"]
                    .iter()
                    .any(|w| k.ends_with(w))
        })
        .cloned()
        .collect()
}

pub fn describe(kind: HeatKind, size: u32) -> HeatUnit {
    let size = kind.size(size);
    // Midea's indoor units serve several outdoor sizes: one size each
    // (the largest they go with), so each is one type in the catalogue
    let size = match kind {
        HeatKind::HpIndoorMidea => *super::midea::hydrobox(size).sizes.last().unwrap_or(&size),
        HeatKind::HpIndoorMideaTank190 | HeatKind::HpIndoorMideaTank240 => {
            if size > 10 {
                16
            } else {
                10
            }
        }
        _ => size,
    };
    let s = size as f64;
    let mut ports: Vec<HeatPort> = vec![];
    let mut params: Vec<(String, String)> = vec![];
    let mut port = |name: &'static str, code: &'static str, at: [f64; 3], dn: u32| {
        ports.push(HeatPort { name, code, at, dn })
    };
    let mut p = |k: &str, v: String| params.push((k.to_string(), v));
    let (name, ifc, dims);
    match kind {
        HeatKind::Cylinder => {
            let o = okc(size);
            let (d, h) = (o.d, o.a);
            dims = [d, d, h];
            name = format!("Zásobník TV Dražice {}", o.model);
            ifc = "IfcTank";
            // the connections stand in one vertical line at the back and
            // end at the depth B from the front of the jacket
            let y = o.b - d / 2.0;
            let (w, c) = (thread_dn(o.water_thread), thread_dn(o.coil_thread));
            port("Studená voda – vstup", "SV", [0.0, y, o.cold], w);
            port("Teplá voda – výstup", "TV", [0.0, y, o.hot], w);
            port("Cirkulácia TV", "C", [0.0, y, o.circ], 20);
            port(
                "Výmenník – vstup vykurovacej vody",
                "UKP",
                [0.0, y, o.coil_in],
                c,
            );
            port(
                "Výmenník – výstup vykurovacej vody",
                "UKS",
                [0.0, y, o.coil_out],
                c,
            );
            // the safety valve with its check valve sits on the cold
            // water inlet (the maker's connection schemes, P1)
            port(
                "Poistný ventil na prívode SV – odtok do kanalizácie",
                "K",
                [0.16, y, o.cold],
                20,
            );
            p("Výrobca a typ", format!("Dražice {}", o.model));
            p("Objem", format!("{} l", o.litres));
            p("Hmotnosť bez vody", format!("{} kg", o.kg));
            p("Plocha výmenníka", format!("{} m²", n(o.coil_m2, 2)));
            p(
                "Výkon výmenníka (vykurovacia voda 80 °C, 720 l/h)",
                format!("{} kW", n(o.coil_kw, 1)),
            );
            if let Some(l) = o.continuous {
                p("Trvalý výkon TV (45 °C)", format!("{l} l/h"));
            }
            p(
                "Doba ohrevu výmenníkom 10 → 60 °C",
                format!("{} min", o.heat_up_min),
            );
            p(
                "Statická strata",
                format!(
                    "{} W ({} kWh/24 h)",
                    n(o.loss_w, 1),
                    n(r2(o.loss_w * 24.0 / 1000.0), 2)
                ),
            );
            p("Trieda energetickej účinnosti", o.class.into());
            p(
                "Najvyšší prevádzkový tlak zásobník / výmenník",
                format!("{} / {} bar", o.tank_bar, o.coil_bar),
            );
            if let Some(v) = o.safety_mpa {
                p("Otvárací tlak poistného ventilu", format!("{v} MPa"));
            }
            p(
                "Najvyššia teplota vykurovacej vody / TV",
                "110 / 80 °C".into(),
            );
            p(
                "Prípojky SV / TV (vonkajší závit)",
                format!("G {}", o.water_thread),
            );
            p("Prípojka cirkulácie (vnútorný závit)", "G 3/4\"".into());
            p(
                "Prípojky výmenníka (vonkajší závit)",
                format!("G {}", o.coil_thread),
            );
            p(
                "Výšky prípojok SV / C / TV",
                format!("{} / {} / {} mm", mm(o.cold), mm(o.circ), mm(o.hot)),
            );
            p(
                "Výšky prípojok výmenníka vstup / výstup",
                format!("{} / {} mm", mm(o.coil_in), mm(o.coil_out)),
            );
            p(
                "Puzdro snímača G 1/2\" (vnútorný)",
                format!("{} mm", mm(o.sensor)),
            );
            if let Some(i) = o.heater {
                p(
                    "Nátrubok G 6/4\" pre el. vykurovaciu jednotku",
                    format!("{} mm", mm(i)),
                );
            }
            p("Rozmer Ø × výška", format!("{} × {} mm", mm(d), mm(h)));
            p("Hĺbka s prípojkami", format!("{} mm", mm(o.b)));
        }
        HeatKind::Boiler | HeatKind::BoilerCombi => {
            let big = size > 30;
            let combi = kind == HeatKind::BoilerCombi;
            let (w, d, h) = (0.44, if big { 0.372 } else { 0.338 }, 0.72);
            dims = [w, d, h];
            name = format!(
                "Kondenzačný kotol {}{size} kW",
                if combi { "kombinovaný " } else { "" }
            );
            ifc = "IfcBoiler";
            let y = 0.02;
            if combi {
                port("Vykurovanie – prívod", "UKP", [-0.16, y, 0.0], 20);
                port("Teplá voda – výstup", "TV", [-0.08, y, 0.0], 15);
                port("Plyn", "P", [0.0, y, 0.0], 15);
                port("Studená voda – vstup", "SV", [0.08, y, 0.0], 15);
                port("Vykurovanie – spiatočka", "UKS", [0.16, y, 0.0], 20);
            } else {
                port("Vykurovanie – prívod", "UKP", [-0.15, y, 0.0], 20);
                port("Plyn", "P", [-0.05, y, 0.0], 15);
                port("Vykurovanie – spiatočka", "UKS", [0.05, y, 0.0], 20);
                port("Ohrev zásobníka – prívod", "UKP", [0.15, y, 0.0], 20);
                port("Ohrev zásobníka – spiatočka", "UKS", [0.21, y, 0.0], 20);
            }
            port("Odvod kondenzátu", "K", [0.19, 0.05, 0.0], 20);
            port(
                "Odvod spalín / prívod vzduchu 60/100",
                "INE",
                [0.0, 0.02, h + 0.12],
                100,
            );
            let dhw = s + 4.0;
            p("Menovitý tepelný výkon (80/60 °C)", format!("{size} kW"));
            p(
                "Tepelný výkon (50/30 °C)",
                format!("{} kW", n(r1(s * 1.08), 1)),
            );
            p(
                "Najmenší výkon",
                format!("{} kW", n(r1(s * 0.15).max(2.5), 1)),
            );
            if combi {
                p("Výkon ohrevu TV", format!("{} kW", n(dhw, 1)));
                p(
                    "Prietok TV (ΔT 30 K)",
                    format!("{} l/min", n(r1(dhw * 60.0 / (4.186 * 30.0)), 1)),
                );
            }
            p(
                "Spotreba zemného plynu G20",
                format!(
                    "{} m³/h",
                    n(r2(if combi { dhw } else { s } / (9.45 * 0.98)), 2)
                ),
            );
            p("Sezónna účinnosť vykurovania ηs", "93 %".into());
            p("Trieda NOx", "6".into());
            p(
                "Elektrický príkon",
                format!("{:.0} W", (60.0 + s * 2.0).round()),
            );
            p(
                "Odvod spalín",
                "koaxiálny 60/100 (80/125), typ C13/C33/C43".into(),
            );
            p(
                "Prípojky",
                format!(
                    "ÚK G 3/4\", plyn G 1/2\"{}, kondenzát hadica Ø 21",
                    if combi { ", SV/TV G 1/2\"" } else { "" }
                ),
            );
            p(
                "Rozmer š × v × h",
                format!("{} × {} × {} mm", mm(w), mm(h), mm(d)),
            );
            p("Expanzná nádoba", format!("{} l", if big { 10 } else { 8 }));
        }
        HeatKind::HpOutdoorMidea => {
            let a = super::midea::arctic(size);
            let [w, h, d] = a.whd;
            dims = [w, d, h];
            name = format!("Midea M thermal Arctic {} – vonkajšia jednotka", a.outdoor);
            ifc = "IfcUnitaryEquipment";
            let x = w / 2.0 - 0.04;
            // the liquid pipe as the specification prints it: Φ6,35 on
            // 4 and 6 kW, Φ9,52 on the rest
            let liquid = if a.pipes.0 < 7.0 { 6 } else { 10 };
            port("Chladivo – kvapalina", "CH", [x, 0.05, 0.25], liquid);
            port("Chladivo – plyn", "CH", [x, 0.12, 0.25], 16);
            port("Napájanie", "E", [x, -0.05, 0.4], 0);
            port("Odvod kondenzátu", "K", [0.0, 0.0, 0.06], 32);
            p("Hydrobox", a.hydrobox.to_string());
            if let Some(t) = a.outdoor_3ph {
                p("Trojfázové vyhotovenie", t.to_string());
            }
            for (label, (q, cop)) in ["A7/W35", "A7/W45", "A7/W55", "A-7/W35", "A-7/W55"]
                .iter()
                .zip(a.rated)
            {
                p(
                    &format!("Tepelný výkon {label}"),
                    format!("{} kW, COP {}", n(q, 2), n(cop, 2)),
                );
            }
            p(
                "SCOP priemerná klíma W35 / W55",
                format!("{} / {}", n(a.scop.0, 2), n(a.scop.1, 2)),
            );
            p(
                "ηs W35 / W55",
                format!("{} % / {} %", n(a.eta_s.0, 1), n(a.eta_s.1, 1)),
            );
            p("Akustický výkon", format!("{} dB", a.lw));
            p("Prevádzková teplota (vykurovanie)", "−25 až +35 °C".into());
            p("Chladivo", format!("R32, {} kg", n(a.charge, 2)));
            p(
                "Rúrky chladiva kvapalina / plyn",
                format!("Φ{} / Φ{} mm", n(a.pipes.0, 2), n(a.pipes.1, 1)),
            );
            p(
                "Dĺžka potrubia chladiva / prevýšenie",
                "2 – 30 m / 20 m".into(),
            );
            p(
                "Napájanie",
                if a.outdoor_3ph.is_some() {
                    "1 × 230 V / 50 Hz alebo 3 × 400 V / 50 Hz".into()
                } else {
                    "1 × 230 V / 50 Hz".into()
                },
            );
            p("Hmotnosť", format!("{:.0} kg", a.kg));
            p(
                "Rozmer v × š × h",
                format!("{} × {} × {} mm", mm(h), mm(w), mm(d)),
            );
            p(
                "Záložný elektrický ohrev",
                "voliteľný, výkon podľa objednávky (katalóg ho neuvádza)".into(),
            );
            p(
                "Zdroj údajov",
                "Midea M thermal Arctic Split Engineering Data Book, 2026-01 (V13), s. 20–25, 31–51"
                    .into(),
            );
        }
        HeatKind::HpOutdoor => {
            let a = aquarea(size);
            let [w, h, d, _] = outdoor_row(size);
            dims = [w, d, h];
            name = format!(
                "Panasonic Aquarea {} – vonkajšia jednotka {}",
                a.outdoor, a.kit
            );
            ifc = "IfcUnitaryEquipment";
            let x = w / 2.0 - 0.04;
            port("Chladivo – kvapalina", "CH", [x, 0.05, 0.25], 10);
            port("Chladivo – plyn", "CH", [x, 0.12, 0.25], 16);
            port("Napájanie", "E", [x, -0.05, 0.4], 0);
            port("Odvod kondenzátu", "K", [0.0, 0.0, 0.06], 32);
            p(
                "Zostava",
                format!("{} ({} + {})", a.kit, a.indoor, a.outdoor),
            );
            for (label, row) in [("W35", a.w35), ("W55", a.w55)] {
                for (t, (q, cop)) in [7, 2, -7].iter().zip(row) {
                    if q <= 0.0 {
                        continue;
                    }
                    let cop = if cop > 0.0 {
                        format!(", COP {}", n(cop, 2))
                    } else {
                        String::new()
                    };
                    p(
                        &format!("Tepelný výkon A{t}/{label}"),
                        format!("{} kW{cop}", n(q, 2)),
                    );
                }
            }
            if a.scop.0 > 0.0 {
                p(
                    "SCOP priemerná klíma W35 / W55",
                    format!("{} / {}", n(a.scop.0, 2), n(a.scop.1, 2)),
                );
            }
            if a.lw > 0 {
                p(
                    "Akustický výkon (plný výkon, vykurovanie)",
                    format!("{} dB", a.lw),
                );
            }
            p("Prevádzková teplota (vykurovanie)", "−20 až +35 °C".into());
            p(
                "Chladivo",
                if a.charge > 0.0 {
                    format!("R32, {} kg", n(a.charge, 2))
                } else {
                    "R410A".into()
                },
            );
            if !a.pipes.0.is_empty() {
                p(
                    "Rúrky chladiva kvapalina / plyn",
                    format!("{} / {} mm", a.pipes.0, a.pipes.1),
                );
                p(
                    "Dĺžka potrubia chladiva / prevýšenie",
                    format!("{} m / {} m", a.length.0, a.length.1),
                );
            }
            p(
                "Napájanie",
                "1 × 230 V / 50 Hz (cez vnútornú jednotku)".into(),
            );
            p("Hmotnosť", format!("{:.0} kg", a.out_kg));
            p(
                "Rozmer v × š × h",
                format!("{} × {} × {} mm", mm(h), mm(w), mm(d)),
            );
            if !a.full_curve {
                p(
                    "Pozn.",
                    "výkony pri A2 a A-7 neboli z katalógu načítané".into(),
                );
            }
        }
        HeatKind::HpIndoor | HeatKind::HpIndoorCylinder => {
            let tank = kind == HeatKind::HpIndoorCylinder;
            let a = aquarea(size);
            // Panasonic: bi-bloc hydromodule 892 × 500 × 340 (v × š × h);
            // all-in-one 1642 × 599 × 602 with its 185 l tank
            let (w, d, h) = if tank {
                (ALL_IN_ONE_WHD[0], ALL_IN_ONE_WHD[2], ALL_IN_ONE_WHD[1])
            } else {
                (0.5, 0.34, 0.892)
            };
            dims = [w, d, h];
            name = if tank {
                format!(
                    "Panasonic Aquarea All-in-One WH-ADC0309J3E5 so zásobníkom TV 185 l – vnútorná jednotka k {}",
                    a.outdoor
                )
            } else {
                format!(
                    "Panasonic Aquarea {} – vnútorná jednotka (hydromodul) {}",
                    a.indoor, a.kit
                )
            };
            ifc = "IfcUnitaryEquipment";
            let (z, y) = (if tank { h } else { 0.0 }, 0.05);
            port("Vykurovanie – prívod", "UKP", [-0.15, y, z], 32);
            port("Vykurovanie – spiatočka", "UKS", [-0.07, y, z], 32);
            port("Chladivo – kvapalina", "CH", [0.05, y, z], 10);
            port("Chladivo – plyn", "CH", [0.11, y, z], 16);
            port(
                "Poistný ventil – odtok",
                "K",
                [0.17, y, if tank { 0.1 } else { 0.0 }],
                20,
            );
            port("Napájanie a ovládanie", "E", [0.17, y + 0.08, z], 0);
            if tank {
                port("Studená voda – vstup", "SV", [-0.15, y + 0.12, z], 20);
                port("Teplá voda – výstup", "TV", [-0.07, y + 0.12, z], 20);
                port("Cirkulácia TV", "C", [0.02, y + 0.12, z], 20);
            } else {
                port(
                    "Ohrev zásobníka TV – prívod (3-cestný ventil)",
                    "UKP",
                    [-0.15, y + 0.08, z],
                    32,
                );
                port(
                    "Ohrev zásobníka TV – spiatočka",
                    "UKS",
                    [-0.07, y + 0.08, z],
                    32,
                );
            }
            p(
                "Vonkajšia jednotka",
                format!("{} ({size} kW pri A7/W35)", a.outdoor),
            );
            p(
                "Elektrický dohrev (vykurovacia tyč)",
                format!("{} kW", n(a.backup, 0)),
            );
            p("Výstupná voda (vykurovanie)", "20 až 60 °C".into());
            if tank {
                p("Objem zásobníka TV", "185 l (nerez)".into());
            } else {
                p("Hmotnosť", format!("{:.0} kg", a.in_kg));
                p(
                    "Prípojka zásobníka TV",
                    "externý zásobník cez 3-cestný ventil".into(),
                );
            }
            p("Prípojky vody", "R 1¼\"".into());
            p(
                "Rozmer v × š × h",
                format!("{} × {} × {} mm", mm(h), mm(w), mm(d)),
            );
        }
        HeatKind::HpIndoorMidea => {
            let hb = super::midea::hydrobox(size);
            let [w, h, d] = super::midea::HYDROBOX_WHD;
            dims = [w, d, h];
            let kw: Vec<String> = hb.sizes.iter().map(|k| k.to_string()).collect();
            name = format!(
                "Midea M thermal Arctic {} – vnútorná jednotka (hydrobox) k {} kW",
                hb.model,
                kw.join("/")
            );
            ifc = "IfcUnitaryEquipment";
            // the drawing (Fig. 4-2): all under the unit, x from its left
            // side seen from the front, y from its back
            let at = |x: f64, from_back: f64| [x - w / 2.0, d / 2.0 - from_back, 0.0];
            port(
                "Vykurovanie – výstup vody (prívod) R1\"",
                "UKP",
                at(0.068, 0.060),
                25,
            );
            port("Chladivo – plyn 5/8\"", "CH", at(0.219, 0.060), 16);
            port(
                "Chladivo – kvapalina",
                "CH",
                at(0.268, 0.060),
                if hb.liquid < 7.0 { 6 } else { 10 },
            );
            port(
                "Vykurovanie – vstup vody (spiatočka) R1\"",
                "UKS",
                at(0.350, 0.053),
                25,
            );
            port(
                "Odvod kondenzátu a poistného ventilu Ø25",
                "K",
                at(0.268, 0.149),
                25,
            );
            p("Vonkajšie jednotky", hb.outdoors.to_string());
            p("Napájanie", "1 × 230 V / 50 Hz".into());
            p(
                "Výstupná voda vykurovanie / chladenie",
                "25 – 65 / 5 – 25 °C".into(),
            );
            p("Teplá voda (zásobník)", "20 – 60 °C".into());
            p(
                "Prietok vody",
                format!("{} – {} m³/h", n(hb.flow.0, 2), n(hb.flow.1, 2)),
            );
            p("Výtlačná výška čerpadla", "9 m".into());
            p(
                "Objem vody v jednotke",
                format!("{} – {} l", n(hb.water.0, 1), n(hb.water.1, 1)),
            );
            p(
                "Expanzná nádoba",
                match hb.expansion {
                    Some(v) => format!("{} l, 0,3 MPa, predtlak 0,1 MPa", n(v, 0)),
                    None => "v dátovej knihe neuvedená".into(),
                },
            );
            p("Poistný ventil", "0,3 MPa".into());
            p(
                "Elektrický dohrev",
                "voliteľný (výkon v dátovej knihe neuvedený)".into(),
            );
            p(
                "Akustický výkon / tlak (1 m)",
                format!("{} / {} dB", hb.lw, hb.lp),
            );
            p(
                "Zásobník TV (dodávka stavby)",
                format!(
                    "{} – {} l, výmenník min. {} m² nerez / {} m² smalt",
                    hb.tank.0,
                    hb.tank.1,
                    n(hb.coil.0, 1),
                    n(hb.coil.1, 1)
                ),
            );
            p(
                "Akumulačná (vyrovnávacia) nádrž",
                format!(
                    "{} l, ak ju zapojenie vyžaduje; voda v sústave min. 40 l",
                    hb.balance
                ),
            );
            p("Prípojky vody", "R1\", odvod Ø25 mm".into());
            p(
                "Rúrky chladiva kvapalina / plyn",
                format!("Φ{} / Φ15,9 mm", n(hb.liquid, 2)),
            );
            p("Hmotnosť", format!("{:.0} kg", hb.kg));
            p(
                "Rozmer v × š × h",
                format!("{} × {} × {} mm", mm(h), mm(w), mm(d)),
            );
        }
        HeatKind::HpIndoorMideaTank190 | HeatKind::HpIndoorMideaTank240 => {
            let litres = if kind == HeatKind::HpIndoorMideaTank190 {
                190
            } else {
                240
            };
            let t = super::midea::with_tank(size, litres);
            let [w, d] = super::midea::WITH_TANK_WD;
            let h = t.h;
            dims = [w, d, h];
            name = format!(
                "Midea M thermal Arctic {} so zásobníkom TV {} l – vnútorná jednotka",
                t.model, t.litres
            );
            ifc = "IfcUnitaryEquipment";
            // the drawing (Fig. 4-1): all on the top, x from its left
            // side seen from the front, y from its back
            let at = |x: f64, from_back: f64| [x - w / 2.0, d / 2.0 - from_back, h];
            port("Teplá voda – výstup R3/4\"", "TV", at(0.173, 0.061), 20);
            port(
                "Cirkulácia TV R3/4\" (zaslepená)",
                "C",
                at(0.252, 0.061),
                20,
            );
            port("Studená voda – vstup R3/4\"", "SV", at(0.316, 0.061), 20);
            port(
                "Vykurovanie – vstup vody (spiatočka) R1\"",
                "UKS",
                at(0.405, 0.061),
                25,
            );
            port(
                "Vykurovanie – výstup vody (prívod) R1\"",
                "UKP",
                at(0.512, 0.061),
                25,
            );
            port("Chladivo – plyn 5/8\"", "CH", at(0.063, 0.104), 16);
            port("Chladivo – kvapalina 3/8\"", "CH", at(0.063, 0.047), 10);
            // on the right side, near the floor (the drawing's item 8)
            port(
                "Odvod kondenzátu a poistného ventilu Ø25",
                "K",
                [w / 2.0, d / 2.0 - 0.07, 0.12],
                25,
            );
            p("Vonkajšie jednotky", t.outdoors.to_string());
            p(
                "Objem zásobníka TV",
                format!("{} l, nerez SUS 316L", t.litres),
            );
            p("Profil odberu (EN 16147)", t.profile.to_string());
            p("Izolácia zásobníka", "PUR 45 mm".into());
            p("Max. teplota TV (dezinfekcia)", "70 °C".into());
            p("Max. tlak vody v zásobníku", "10 bar".into());
            p("Elektrický dohrev", "3 kW (1 stupeň), štandardne".into());
            p("Napájanie", "1 × 230 V / 50 Hz, 3095 W, 13,5 A".into());
            p(
                "Výstupná voda vykurovanie / chladenie",
                "25 – 65 / 5 – 25 °C".into(),
            );
            p("Teplá voda", "30 – 60 °C".into());
            p("Čerpadlo", "DC invertor, 9 m".into());
            p("Expanzná nádoba", "8 l".into());
            p("Akustický výkon", format!("{} dB", t.lw));
            p(
                "Prípojky",
                "vykurovanie R1\", SV / TV / cirkulácia R3/4\"".into(),
            );
            p(
                "Rúrky chladiva kvapalina / plyn",
                format!("Φ{} / Φ15,9 mm", n(t.liquid, 2)),
            );
            p("Hmotnosť", format!("{:.0} kg", t.kg));
            p(
                "Rozmer v × š × h",
                format!("{} × {} × {} mm", mm(h), mm(w), mm(d)),
            );
            p(
                "Pozn.",
                "dátová kniha ju páruje s vonkajšími jednotkami D2N8-B (generácia pred -B2)".into(),
            );
        }
    }
    HeatUnit {
        kind,
        size,
        name,
        ifc,
        dims,
        ports,
        params,
    }
}

fn dark() -> Look {
    look(
        "Plastic, charcoal",
        "plastic",
        Hatch::Empty,
        [55, 65, 81],
        0.5,
    )
}
fn grey() -> Look {
    metal("Steel, painted grey", [107, 114, 128], 0.5)
}
fn casing() -> Look {
    metal("Steel, painted light grey", [229, 231, 235], 0.4)
}

/// The height a wall-hung unit's underside is above the floor.
const WALL_HUNG: f64 = 1.1;

/// The unit as a catalogue object, its back on y = 0 and its front
/// towards −y, with a `Connection` part at every pipe it takes.
pub fn unit(kind: HeatKind, size: u32) -> CatalogueObject {
    let u = describe(kind, size);
    let [w, d, h] = u.dims;
    // PilonDesigner's y runs to the back from the middle of the depth
    let back = |y: f64| y - d / 2.0;
    let mut b = Build::new();
    let mount = match kind {
        HeatKind::Boiler | HeatKind::BoilerCombi | HeatKind::HpIndoor | HeatKind::HpIndoorMidea => {
            b.at(WALL_HUNG);
            Mount::Wall
        }
        _ => Mount::Floor,
    };
    match kind {
        HeatKind::Cylinder => {
            let c = v2(0.0, back(0.0));
            b.add(
                "Cylinder",
                appliance_white(),
                cylinder(c, w / 2.0 - 0.003, 0.05, h - 0.02),
                true,
            );
            b.add("Lid", grey(), cylinder(c, w / 2.0, h - 0.02, h), false);
            for a in [0.0_f64, 2.1, 4.2] {
                let at = c + v2(a.cos(), a.sin()) * w * 0.35;
                b.add("Foot", dark(), cylinder(at, 0.02, 0.0, 0.05), false);
            }
            // the inspection flange on the front
            b.add(
                "Flange",
                dark(),
                {
                    // J; it stands out C − B = 50 mm on the 160/200 l,
                    // about 30 mm as scaled off figures 4 and 5
                    let j = okc(u.size).flange;
                    let out = if u.size <= 200 { 0.05 } else { 0.03 };
                    cuboid(v3(-0.08, -d - out, j - 0.08), v3(0.08, -d, j + 0.08))
                },
                false,
            );
        }
        HeatKind::Boiler | HeatKind::BoilerCombi => {
            b.add(
                "Casing",
                appliance_white(),
                cuboid(v3(-w / 2.0, -d, 0.0), v3(w / 2.0, 0.0, h)),
                true,
            );
            b.add(
                "Display",
                dark(),
                cuboid(v3(-0.09, -d - 0.004, 0.09), v3(0.09, -d, 0.15)),
                false,
            );
            b.add(
                "Flue",
                appliance_white(),
                cylinder(v2(0.0, back(0.02)), 0.05, h, h + 0.12),
                false,
            );
            b.outline(super::squircle(v2(0.0, back(0.02)), 0.05, 0.05, 2.0, 24));
            b.line(v2(-w / 2.0, -d), v2(w / 2.0, 0.0));
        }
        HeatKind::HpOutdoor | HeatKind::HpOutdoorMidea => {
            // Midea: one fan in every size (specification, "Number of fans")
            let fans = if kind == HeatKind::HpOutdoorMidea {
                1.0
            } else {
                outdoor_row(u.size)[3]
            };
            // the grille drawn over most of the unit's height or half of
            // it (its size is not in the catalogue)
            let fan_d = ((h - 0.06) / fans - 0.1).min(w * 0.6);
            b.add(
                "Casing",
                casing(),
                cuboid(v3(-w / 2.0, -d + 0.03, 0.06), v3(w / 2.0, 0.0, h)),
                true,
            );
            for x in [-w / 2.0 + 0.06, w / 2.0 - 0.06] {
                b.add(
                    "Foot",
                    dark(),
                    cuboid(v3(x - 0.03, -d, 0.0), v3(x + 0.03, 0.0, 0.06)),
                    false,
                );
            }
            let fans = fans as usize;
            for i in 0..fans {
                let zc = if fans == 1 {
                    h / 2.0 + 0.03
                } else {
                    0.06 + (h - 0.06) / 4.0 * (1.0 + 2.0 * i as f64)
                };
                let r = fan_d / 2.0;
                let x = -w * 0.12;
                b.add(
                    "Fan grille",
                    grey(),
                    cuboid(v3(x - r, -d + 0.01, zc - r), v3(x + r, -d + 0.03, zc + r)),
                    false,
                );
            }
            // the fan's side in plan: the air blows out of the front
            b.line(v2(-w / 2.0, -d + 0.03), v2(0.0, -d - 0.12));
            b.line(v2(0.0, -d - 0.12), v2(w / 2.0, -d + 0.03));
            // in front of the unit: it is too shallow to hold its name
            b.text(v2(0.0, -d - 0.3), "T.Č. vonkajšia");
        }
        HeatKind::HpIndoor
        | HeatKind::HpIndoorCylinder
        | HeatKind::HpIndoorMidea
        | HeatKind::HpIndoorMideaTank190
        | HeatKind::HpIndoorMideaTank240 => {
            // Midea's units with a tank stand on levelling feet (17,5 mm
            // in the installation manual's Fig. 4-1)
            let feet = if matches!(
                kind,
                HeatKind::HpIndoorMideaTank190 | HeatKind::HpIndoorMideaTank240
            ) {
                0.0175
            } else {
                0.0
            };
            b.add(
                "Casing",
                appliance_white(),
                cuboid(v3(-w / 2.0, -d, feet), v3(w / 2.0, 0.0, h)),
                true,
            );
            if feet > 0.0 {
                for x in [-w / 2.0 + 0.06, w / 2.0 - 0.06] {
                    for y in [-d + 0.06, -0.06] {
                        b.add("Foot", dark(), cylinder(v2(x, y), 0.02, 0.0, feet), false);
                    }
                }
            }
            // the user interface: Midea's hydronic box has it on the
            // front's lower third (Fig. 4-2)
            let (z0, z1) = if kind == HeatKind::HpIndoorMidea {
                (0.17, 0.27)
            } else {
                (h - 0.3, h - 0.2)
            };
            let half = if kind.is_midea() { 0.065 } else { 0.08 };
            b.add(
                "Display",
                dark(),
                cuboid(v3(-half, -d - 0.004, z0), v3(half, -d, z1)),
                false,
            );
            // its outline and its connections only, no cross: the
            // trades' drawings mark it "T.Č." in green (George 2026-11-23)
        }
    }
    // a stub where each pipe joins: inside the back face and the floor,
    // so the unit still stands against its wall
    for p in &u.ports {
        if !matches!(p.code, "SV" | "TV" | "C" | "K" | "UKP" | "UKS" | "P" | "CH") {
            continue;
        }
        let r = 0.012;
        let y = back(p.at[1]).min(-r);
        let z = p.at[2];
        // connections under a unit hang below it, others end at their axis
        let (z0, z1) = if z < 1e-9 { (0.0, 0.02) } else { (z - 0.02, z) };
        b.add(
            &format!("Connection {} DN{}", p.code, p.dn),
            metal("Brass", [196, 160, 92], 0.3),
            cuboid(v3(p.at[0] - r, y - r, z0), v3(p.at[0] + r, y + r, z1)),
            false,
        );
    }
    let description = format!(
        "{}: {}",
        kind.name(),
        u.params
            .iter()
            .take(4)
            .map(|(k, v)| format!("{k} {v}"))
            .collect::<Vec<_>>()
            .join(", ")
    );
    b.finish(
        &format!("heat-{}-{}", kind.id().to_lowercase(), u.size),
        &u.name,
        &description,
        ObjectCategory::Hvac,
        (
            u.ifc,
            match kind {
                HeatKind::Cylinder => "STORAGE",
                HeatKind::Boiler | HeatKind::BoilerCombi => "WATER",
                HeatKind::HpOutdoor => "SPLITSYSTEM",
                _ => "SPLITSYSTEM",
            },
        ),
        mount,
    )
}

/// Midea M thermal Arctic split, every version the heat loss sizes
/// with (4–16 kW): the outdoor units, the hydronic boxes and the indoor
/// units with a tank, shown together as the catalogue's "Midea" block.
pub fn midea_block() -> Vec<CatalogueObject> {
    let mut v: Vec<CatalogueObject> = HeatKind::HpOutdoorMidea
        .sizes()
        .iter()
        .map(|s| unit(HeatKind::HpOutdoorMidea, *s))
        .collect();
    // one hydronic box per model (4/6, 8/10, 12/14/16 kW)
    for s in [6, 10, 16] {
        v.push(unit(HeatKind::HpIndoorMidea, s));
    }
    v.push(unit(HeatKind::HpIndoorMideaTank190, 10));
    v.push(unit(HeatKind::HpIndoorMideaTank240, 10));
    v.push(unit(HeatKind::HpIndoorMideaTank240, 16));
    v
}

/// One of each kind in its usual size for a house.
pub fn starters() -> Vec<CatalogueObject> {
    vec![
        unit(HeatKind::Cylinder, 200),
        unit(HeatKind::Boiler, 20),
        unit(HeatKind::BoilerCombi, 25),
        unit(HeatKind::HpOutdoor, 9),
        unit(HeatKind::HpIndoor, 9),
        unit(HeatKind::HpIndoorCylinder, 9),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixture::{part_connectors, ConnKind};

    #[test]
    fn a_heat_unit_reads_back_from_its_key_and_its_legend_gives_its_output() {
        for k in HeatKind::ALL {
            for &size in k.sizes() {
                let o = unit(k, size);
                let (kk, ss) = of_key(&o.key).unwrap_or_else(|| panic!("{}", o.key));
                assert_eq!(describe(kk, ss), describe(k, size), "{}", o.key);
            }
        }
        // a Midea outdoor unit: only lines 5 and 10
        let l = legend_params(&describe(HeatKind::HpOutdoorMidea, 10));
        let keys: Vec<&str> = l.iter().map(|(k, _)| k.as_str()).collect();
        assert_eq!(keys, ["Tepelný výkon A-7/W35", "Chladivo"], "{l:?}");
        let l = legend_params(&describe(HeatKind::HpOutdoor, 9));
        assert!(!l
            .iter()
            .any(|(k, _)| k.starts_with("Rozmer") || k == "Tepelný výkon A2/W35"));
        // a Midea indoor unit with its cylinder: only lines 3, 8 and 13
        let l = legend_params(&describe(HeatKind::HpIndoorMideaTank190, 10));
        let keys: Vec<&str> = l.iter().map(|(k, _)| k.as_str()).collect();
        assert_eq!(
            keys,
            ["Objem zásobníka TV", "Elektrický dohrev", "Expanzná nádoba"]
        );
        let l = legend_params(&describe(HeatKind::Boiler, 25));
        assert!(l
            .iter()
            .any(|(k, _)| k.starts_with("Menovitý tepelný výkon")));
    }

    #[test]
    fn the_ranges_are_pilon_designers() {
        assert_eq!(HeatKind::Cylinder.pick(180.0), 200);
        assert_eq!(HeatKind::Boiler.pick(17.2), 20);
        assert_eq!(HeatKind::Boiler.pick(80.0), 35);
        assert_eq!(HeatKind::HpOutdoor.size(8), 9);
        let c = describe(HeatKind::Cylinder, 300);
        assert_eq!(c.dims, [0.69, 0.69, 1.56]);
        assert_eq!(c.name, "Zásobník TV Dražice OKC 300 R/BP/S");
        let c = describe(HeatKind::Cylinder, 200);
        assert!(c
            .params
            .contains(&("Trvalý výkon TV (45 °C)".into(), "990 l/h".into())));
        assert!(c
            .params
            .contains(&("Statická strata".into(), "82 W (1,97 kWh/24 h)".into())));
        let k = describe(HeatKind::BoilerCombi, 25);
        assert!(k
            .params
            .contains(&("Prietok TV (ΔT 30 K)".into(), "13,9 l/min".into())));
        assert!(k
            .params
            .contains(&("Spotreba zemného plynu G20".into(), "3,13 m³/h".into())));
        let hp = describe(HeatKind::HpOutdoor, 9);
        assert!(hp
            .params
            .contains(&("Tepelný výkon A-7/W35".into(), "6,12 kW, COP 2,78".into())));
        assert_eq!(hp.dims, [0.875, 0.32, 0.795]);
        assert!(hp.name.contains("WH-UD09JE5-1"));
    }

    #[test]
    fn midea_indoor_units_are_the_makers() {
        // data book p. 26: 420 × 790 × 270, 37 / 39 kg, R1"
        let hb = describe(HeatKind::HpIndoorMidea, 8);
        assert_eq!(hb.size, 10);
        assert!(hb.name.contains("HB-A100/CGN8-B2"));
        assert_eq!(hb.dims, [0.42, 0.27, 0.79]);
        assert!(hb.params.contains(&("Hmotnosť".into(), "37 kg".into())));
        let big = describe(HeatKind::HpIndoorMidea, 14);
        assert!(
            big.name.contains("HB-A160")
                && big.params.contains(&("Hmotnosť".into(), "39 kg".into()))
        );
        // all under the unit; supply on the left, return on the right
        let ukp = hb.ports.iter().find(|p| p.code == "UKP").unwrap();
        let uks = hb.ports.iter().find(|p| p.code == "UKS").unwrap();
        assert!(ukp.at[0] < uks.at[0] && ukp.at[2] == 0.0 && ukp.dn == 25);
        // with a tank: 600 × 602 × 1683 / 1943, connections on the top
        let t = describe(HeatKind::HpIndoorMideaTank190, 6);
        assert_eq!(t.dims, [0.6, 0.602, 1.683]);
        assert!(t.name.contains("HBT-A100/190CD30GN8-B"));
        assert!(t.ports.iter().all(|p| p.code == "K" || p.at[2] == 1.683));
        for code in ["SV", "TV", "C", "UKP", "UKS"] {
            assert!(t.ports.iter().any(|p| p.code == code), "{code}");
        }
        let t = describe(HeatKind::HpIndoorMideaTank240, 12);
        assert!(t.name.contains("HBT-A160/240CD30GN8-B"));
        assert!(t.params.contains(&("Hmotnosť".into(), "159 kg".into())));
        assert_eq!(backup_of(HeatKind::HpIndoorMideaTank240, 12), Some(3.0));
        assert_eq!(backup_of(HeatKind::HpIndoorMidea, 12), None);
        // the 190 l unit goes with 4–10 kW only
        assert_eq!(HeatKind::HpIndoorMideaTank190.size(16), 10);
        // the catalogue's block: 7 outdoor units, 3 boxes, 3 with a tank;
        // indoor units are the trades' "T.Č." (heat-tcvnut…)
        let block = midea_block();
        assert_eq!(block.len(), 13);
        let keys: std::collections::BTreeSet<_> = block.iter().map(|c| c.key.clone()).collect();
        assert_eq!(keys.len(), 13);
        assert_eq!(
            block
                .iter()
                .filter(|c| c.key.contains("heat-tcvnut"))
                .count(),
            6
        );
        let hb = unit(HeatKind::HpIndoorMidea, 6);
        assert_eq!(hb.object.mount, Mount::Wall);
        assert_eq!(
            part_connectors(&hb.object)
                .iter()
                .filter(|c| matches!(c.kind, ConnKind::UKP | ConnKind::UKS))
                .count(),
            2
        );
    }

    #[test]
    fn the_curve_is_panasonics() {
        // KIT-WC07J3E5 at W35: A-7 5,60, A2 6,85, A7 7,00 kW
        assert_eq!(
            hp_curve(7, 35.0),
            vec![(-20.0, 5.6), (-7.0, 5.6), (2.0, 6.85), (7.0, 7.0)]
        );
        // 45 °C: halfway to W55 (A-7 5,25)
        assert!((hp_curve(7, 45.0)[1].1 - 5.43).abs() < 1e-9);
        // the H kits: A7 only, not sized by their curve
        assert_eq!(hp_curve(12, 35.0), vec![(7.0, 12.0)]);
        assert!(!has_curve(16) && has_curve(3));
        assert_eq!(backup_kw(9), 3.0);
        assert_eq!(backup_kw(16), 6.0);
    }

    #[test]
    fn pipes_join_where_the_connections_are() {
        let boiler = unit(HeatKind::Boiler, 20);
        let c = part_connectors(&boiler.object);
        let kinds: Vec<_> = c.iter().map(|c| c.kind).collect();
        assert_eq!(
            kinds,
            vec![
                ConnKind::UKP,
                ConnKind::P,
                ConnKind::UKS,
                ConnKind::UKP,
                ConnKind::UKS,
                ConnKind::K
            ]
        );
        // heating supply: 150 mm left of the middle, DN 20, under the boiler
        assert!((c[0].at.x + 0.15).abs() < 1e-9 && c[0].dn == 20.0);
        assert!((c[1].dn - 15.0).abs() < 1e-9);
        let tank = unit(HeatKind::Cylinder, 200);
        let c = part_connectors(&tank.object);
        assert_eq!(c.len(), 6);
        // OKC 200 NTR/BP: hot water out at F = 1 275 mm, cold in at
        // E = 75 mm, both G 3/4" ending B = 660 mm from the front
        let tv = c.iter().find(|c| c.kind == ConnKind::TV).unwrap();
        assert!((tv.at.z - 1.275).abs() < 1e-9 && tv.at.y > -0.03);
        let sv = c.iter().find(|c| c.kind == ConnKind::SV).unwrap();
        assert!((sv.at.z - 0.075).abs() < 1e-9 && sv.dn == 20.0);
        assert!(c.iter().any(|c| c.kind == ConnKind::C));
    }

    #[test]
    fn both_heat_pump_units_have_one_refrigerant_outlet() {
        // the set runs to the liquid and gas pipe as one (George
        // 2026-11-29), sized by the liquid pipe
        for (kind, size, dn) in [
            (HeatKind::HpOutdoorMidea, 6, 6.0),
            (HeatKind::HpOutdoorMidea, 8, 10.0),
            (HeatKind::HpIndoorMidea, 6, 6.0),
            (HeatKind::HpIndoorMidea, 10, 10.0),
            (HeatKind::HpIndoorMideaTank240, 16, 10.0),
        ] {
            let c = part_connectors(&unit(kind, size).object);
            let ch: Vec<_> = c.iter().filter(|c| c.kind == ConnKind::CH).collect();
            assert_eq!(ch.len(), 1, "{kind:?} {size}");
            assert_eq!(ch[0].dn, dn, "{kind:?} {size}");
        }
        assert_eq!(
            from_key("heat-tcvonkmidea-8"),
            Some((HeatKind::HpOutdoorMidea, 8))
        );
        assert_eq!(
            from_key("heat-tcvnutmidea-10"),
            Some((HeatKind::HpIndoorMidea, 10))
        );
        assert_eq!(
            from_key("starter/heat-tcvnutzasmidea240-16"),
            Some((HeatKind::HpIndoorMideaTank240, 16))
        );
        assert_eq!(from_key("heat-xyz-1"), None);
    }

    /// George 2026-12-30: the energy rating takes the designed heat
    /// pump's own seasonal factor.
    #[test]
    fn the_seasonal_factor_is_the_makers() {
        assert_eq!(seasonal(HeatKind::HpOutdoorMidea, 8, 35.0), Some(5.14));
        assert_eq!(seasonal(HeatKind::HpIndoorMidea, 8, 45.0), Some(3.29));
        assert_eq!(seasonal(HeatKind::HpOutdoor, 3, 35.0), Some(5.07));
        assert_eq!(seasonal(HeatKind::Boiler, 8, 35.0), None);
        assert_eq!(seasonal_dhw(HeatKind::HpIndoorMideaTank190, 8), Some(3.02));
        assert_eq!(seasonal_dhw(HeatKind::HpIndoorMideaTank240, 6), Some(3.34));
        assert_eq!(seasonal_dhw(HeatKind::HpIndoorMideaTank240, 14), Some(3.0));
        assert_eq!(seasonal_dhw(HeatKind::HpIndoorMidea, 8), None);
    }
}
