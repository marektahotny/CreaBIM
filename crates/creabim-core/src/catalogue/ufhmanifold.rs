//! An underfloor heating manifold made to order from a maker's range: the
//! number of circuits (the loops and any extra outlets, for radiators fed
//! through the floor's insulation layer) picks the size, the range its
//! length, the bars' distance and the cabinet that takes it.
//!
//! Sources (read on the makers' sites, 27. 11. 2026, copied in the
//! project files under vyrobcovia/rozdelovace):
//! - HERZ 1 8532 xx brass manifold set DN 25 (technical sheet 853X,
//!   CZ 0909): 3 to 16 circuits, L = 221 + 50·(n − 3) mm, bars 200 mm
//!   apart, brackets 313 mm high, inlet 1" female, outlets G 3/4
//!   Eurocone; flowmeters on the supply, thermostatic valves M28×1.5 on
//!   the return; 120 °C, 10 bar. Cabinet table 18532xx and sheet
//!   1 85XX XX-000 (flush cabinets 1 8572 10…30, 534…1134 mm wide).
//! - HERZ PUSH 2010/16 composite manifold QF2327xx: 2 to 12 circuits,
//!   lengths from its sheet, bars 220 mm apart, 365 mm high with the
//!   hand wheels, 96 mm deep; for 16 mm plastic pipe without aluminium
//!   only (PE-RT, PB, PEX, PP); 70 °C, 6 bar test.
//! - Wavin stainless (XF1565xxW) and composite (XF1570xxW) manifolds:
//!   2 to 12 circuits, lengths from the Wavin technical handbook for
//!   surface heating (p. 48), 50 mm outlet pitch, bars 200 / 210 mm
//!   apart, flowmeter 0 to 6 l/min; cabinets XF1580xxW on the wall and
//!   XF1582xxW flush (price list of 1. 7. 2026, handbook p. 63).

use super::{cuboid, cylinder, metal, v2, v3, Build};
use crate::objects::{CatalogueObject, Mount, ObjectCategory};
use serde::{Deserialize, Serialize};

/// A maker's part: its name, code and how many it takes.
pub type Part = (&'static str, &'static str, u32);

/// A maker's range of manifolds: its place in [`ranges`] (0 HERZ 1 8532,
/// 1 HERZ PUSH, 2 Wavin stainless, 3 Wavin composite built in, then the
/// element library's). A project keeps it by name ("HerzBrass",
/// "HerzPush", "WavinSteel", "WavinComposite", else the library's code);
/// a name not known reads as the first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Range(pub u16);

#[allow(non_upper_case_globals)]
impl Range {
    /// HERZ 1 8532 xx, brass, with flowmeters.
    pub const HerzBrass: Range = Range(0);
    /// HERZ PUSH 2010/16, composite, PE-RT 16 only.
    pub const HerzPush: Range = Range(1);
    /// Wavin stainless steel.
    pub const WavinSteel: Range = Range(2);
    /// Wavin composite.
    pub const WavinComposite: Range = Range(3);
}

/// The names the built-in ranges are kept by in projects.
const BUILT_IN_NAMES: [&str; 4] = ["HerzBrass", "HerzPush", "WavinSteel", "WavinComposite"];

impl Serialize for Range {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        match BUILT_IN_NAMES.get(self.0 as usize) {
            Some(name) => s.serialize_str(name),
            None => s.serialize_str(&self.of().id),
        }
    }
}

impl<'de> Deserialize<'de> for Range {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let name = String::deserialize(d)?;
        Ok(match BUILT_IN_NAMES.iter().position(|n| *n == name) {
            Some(i) => Range(i as u16),
            None => ranges()
                .iter()
                .position(|r| r.id == name)
                .map_or(Range(0), |i| Range(i as u16)),
        })
    }
}

/// A part of a range: its name and order code (empty where the maker
/// lists none).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RangePart {
    pub name: String,
    #[serde(default)]
    pub code: String,
}

/// A part taken by the piece or a roll: how many pieces, or the length
/// of a roll or piece, m.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CountedPart {
    pub name: String,
    #[serde(default)]
    pub code: String,
    #[serde(default)]
    pub pieces: Option<f64>,
    #[serde(default)]
    pub roll_m: Option<f64>,
}

/// A part chosen by the pipe's outside diameter: the first whose
/// `upToMm` the pipe does not pass (the last for any).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SizedPart {
    #[serde(default)]
    pub up_to_mm: Option<f64>,
    pub name: String,
    #[serde(default)]
    pub code: String,
    #[serde(default)]
    pub roll_m: Option<f64>,
}

/// The wiring centre: zones it takes.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WiringPart {
    pub name: String,
    #[serde(default)]
    pub code: String,
    pub zones: u32,
}

/// A cabinet of a range's table: it takes up to `upTo` circuits.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CabinetRow {
    pub up_to: u32,
    pub code: String,
    pub width: f64,
    pub height: f64,
    pub depth: f64,
    #[serde(default)]
    pub note: String,
}

/// A range of manifolds as the program and the element library
/// (`rozdelovace-ufh`) hold it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ManifoldRange {
    pub id: String,
    pub maker: String,
    /// Its name in the catalogue and the legend.
    pub label: String,
    /// The part of its objects' keys (`herz-8532`).
    pub slug: String,
    /// The fewest circuits it is made with; `lengthsMm` and `codes` give
    /// one for each size from it up.
    pub min_circuits: u32,
    /// Its length with each number of circuits, mm.
    pub lengths_mm: Vec<f64>,
    /// Its order code with each number of circuits.
    pub codes: Vec<String>,
    /// The supply and return bars' axes apart, mm.
    pub bars_mm: f64,
    /// The outlets' pitch along a bar, mm.
    pub pitch_mm: f64,
    /// What its bars are drawn as: "brass", "steel" or "composite".
    pub bar: String,
    /// The fitting joining a pipe to an outlet: `{k}` stands for the
    /// pipe's size ("16x2"); its code by that size, where listed.
    pub outlet_fitting: String,
    #[serde(default)]
    pub outlet_codes: Vec<(String, String)>,
    /// Presetting of its circuits' valves: (turns, kv); none where the
    /// circuit is set by its flowmeter.
    #[serde(default)]
    pub presets: Vec<(String, f64)>,
    #[serde(default)]
    pub flowmeter_lmin: Option<f64>,
    /// The ball valves on supply and return (`pieces`).
    pub ball_valves: Vec<CountedPart>,
    /// The mixing set where one is asked for (`pieces`).
    #[serde(default)]
    pub mixing_set: Vec<CountedPart>,
    /// The bend guides by the pipe's outside diameter.
    pub bend_guides: Vec<SizedPart>,
    /// The edge strip (`rollM` a roll, where sold in rolls).
    pub edge_strip: CountedPart,
    /// The joint profile in doorways (`rollM` a piece).
    pub joint_profile: CountedPart,
    /// The sleeves over pipes crossing a joint, by outside diameter.
    pub sleeves: Vec<SizedPart>,
    /// A sleeve's length where a pipe crosses a joint, m.
    pub sleeve_m: f64,
    pub actuator: RangePart,
    pub thermostat: RangePart,
    pub wiring: WiringPart,
    #[serde(default)]
    pub wiring_extension: Option<WiringPart>,
    /// It takes pipe of this outside diameter only, mm (± 0.5).
    #[serde(default)]
    pub pipe_mm: Option<f64>,
    /// It takes no pipe with an aluminium layer.
    #[serde(default)]
    pub no_aluminium: bool,
    /// Cabinets under the plaster, on the wall, and under the plaster
    /// with a mixing set (else as without); none where not made.
    #[serde(default)]
    pub cabinets_flush: Vec<CabinetRow>,
    #[serde(default)]
    pub cabinets_wall: Vec<CabinetRow>,
    #[serde(default)]
    pub cabinets_mixing: Vec<CabinetRow>,
    #[serde(default)]
    pub about: String,
    pub source: String,
}

fn part(name: &str, code: &str) -> RangePart {
    RangePart {
        name: name.into(),
        code: code.into(),
    }
}

fn counted(name: &str, code: &str, pieces: Option<f64>, roll_m: Option<f64>) -> CountedPart {
    CountedPart {
        name: name.into(),
        code: code.into(),
        pieces,
        roll_m,
    }
}

fn sized(up_to_mm: Option<f64>, name: &str, code: &str, roll_m: Option<f64>) -> SizedPart {
    SizedPart {
        up_to_mm,
        name: name.into(),
        code: code.into(),
        roll_m,
    }
}

const SOURCE_HERZ_BRASS: &str = "HERZ 1 8532 xx, technical sheet 853X (CZ 0909), cabinet table 18532xx and sheet 1 85XX XX-000; herz.cz e-shop (vyrobcovia/rozdelovace)";
const SOURCE_HERZ_PUSH: &str =
    "HERZ PUSH 2010/16 QF2327xx, technical sheet (vyrobcovia/rozdelovace)";
const SOURCE_WAVIN: &str = "Wavin technical handbook for surface heating (p. 42, 48, 63, 64) and price list of 1. 7. 2026 (vyrobcovia/rozdelovace)";

/// The ranges built in.
pub fn built_in_ranges() -> &'static [ManifoldRange] {
    static B: std::sync::OnceLock<Vec<ManifoldRange>> = std::sync::OnceLock::new();
    B.get_or_init(|| {
        let herz_parts = |r: &mut ManifoldRange| {
            r.bend_guides = vec![
                sized(Some(18.0), "HERZ fixačný oblúk pre rúru 14–18 mm", "3F11008", None),
                sized(None, "HERZ fixačný oblúk pre rúru 20–23 mm", "3F11009", None),
            ];
            r.edge_strip = counted("HERZ dilatačný pás PE 10 × 150 mm", "3F08002A", None, Some(25.0));
            r.joint_profile = counted("HERZ dilatačný T-profil samolepiaci 80 mm", "3F08002SA", None, Some(2.0));
            r.sleeves = vec![
                sized(Some(17.0), "HERZ ochranná rúrka 15–17 mm (červená)", "3F09099", Some(50.0)),
                sized(None, "HERZ ochranná rúrka 18–21 mm (červená)", "HEIN1247C", Some(50.0)),
            ];
            r.sleeve_m = 0.3;
            r.actuator = part("HERZ termopohon M28×1,5 NC 24 V", "1770852");
            r.thermostat = part("HERZ priestorový termostat manuálny 24 V", "3F79912");
            r.wiring = WiringPart {
                name: "HERZ centrálna svorkovnica 6 zón 230 V / 24 V".into(),
                code: "3F79802".into(),
                zones: 6,
            };
            r.wiring_extension = None;
            // table 18532xx: column A manifold + shut-off valves, column
            // B with the mixing set as well; sheet 1 85XX XX-000: widths
            // C by size; flush 8569 80–110 deep, the frame 8572 110–150;
            // 705–885 high on its feet
            let row = |up_to: u32, size: u32, width: f64| CabinetRow {
                up_to,
                code: format!("1 8572 {size:02}"),
                width,
                height: 885.0,
                depth: 110.0,
                note: "705–885 × 80–110 mm".into(),
            };
            r.cabinets_flush = vec![
                row(5, 10, 534.0),
                row(8, 15, 684.0),
                row(10, 20, 834.0),
                row(14, 25, 984.0),
                row(16, 30, 1134.0),
            ];
            r.cabinets_mixing = vec![
                row(4, 15, 684.0),
                row(6, 20, 834.0),
                row(9, 25, 984.0),
                row(14, 30, 1134.0),
            ];
            r.cabinets_wall = vec![];
        };
        let wavin_parts = |r: &mut ManifoldRange| {
            r.outlet_fitting = "Wavin napojovacia spojka Eurokonus {k} × 3/4\"".into();
            r.outlet_codes = vec![
                ("16x2".into(), "XF135790W".into()),
                ("17x2".into(), "XF135030W".into()),
                ("20x2,25".into(), "XF135050W".into()),
            ];
            r.ball_valves = vec![counted("Wavin guľový kohút nerezový 1\" (pár)", "TF359600W", Some(1.0), None)];
            r.mixing_set = vec![counted(
                "Wavin zmiešavacia sada s čerpadlom Wilo Yonos RD25/6",
                "XF159988W",
                Some(1.0),
                None,
            )];
            r.bend_guides = vec![
                sized(Some(18.0), "Wavin vodiaci oblúk rúry 16–18 mm", "TF450001W", None),
                sized(None, "Wavin vodiaci oblúk rúry 20–23 mm", "TF450002W", None),
            ];
            r.edge_strip = counted("Wavin okrajový dilatačný pás 8/150", "TF359100W", None, None);
            r.joint_profile = counted("Wavin dilatačný profil 8 × 100 mm", "TF359110W", None, Some(2.0));
            // MIRELON PROTEKT, 3 mm LDPE, rolls of 10 m (Mirel)
            r.sleeves = vec![
                sized(Some(17.0), "MIRELON PROTEKT chránička Ø 18", "", Some(10.0)),
                sized(None, "MIRELON PROTEKT chránička Ø 22", "", Some(10.0)),
            ];
            r.sleeve_m = 0.5;
            r.actuator = part("Wavin Sentio pohon 24 V NC VA50", "TF000450W");
            r.thermostat = part("Wavin Sentio RT-210 drôtový termostat", "TF000100W");
            r.wiring = WiringPart {
                name: "Wavin Sentio CCU-208 riadiaca jednotka".into(),
                code: "TF000401W".into(),
                zones: 8,
            };
            r.wiring_extension = Some(WiringPart {
                name: "Wavin Sentio EU-208-A rozšírenie +8 okruhov".into(),
                code: "TF000404W".into(),
                zones: 8,
            });
            // circuits by the price list of 1. 7. 2026, sizes by the
            // technical handbook p. 63
            let wall = |up_to: u32, k: u32, width: f64| CabinetRow {
                up_to,
                code: format!("XF15800{k}W"),
                width,
                height: 580.0,
                depth: 125.0,
                note: String::new(),
            };
            let flush = |up_to: u32, k: u32, width: f64| CabinetRow {
                up_to,
                code: format!("XF15820{k}W"),
                width,
                height: 665.0,
                depth: 115.0,
                note: "575–665 mm".into(),
            };
            r.cabinets_wall = vec![
                wall(3, 1, 385.0),
                wall(5, 2, 485.0),
                wall(6, 3, 615.0),
                wall(9, 4, 760.0),
                wall(12, 5, 845.0),
                wall(u32::MAX, 6, 1015.0),
            ];
            r.cabinets_flush = vec![
                flush(5, 2, 480.0),
                flush(6, 3, 610.0),
                flush(9, 4, 760.0),
                flush(12, 5, 840.0),
                flush(u32::MAX, 6, 1010.0),
            ];
            r.cabinets_mixing = vec![];
        };
        let blank = |id: &str, maker: &str, label: &str, slug: &str, source: &str| ManifoldRange {
            id: id.into(),
            maker: maker.into(),
            label: label.into(),
            slug: slug.into(),
            min_circuits: 2,
            lengths_mm: vec![],
            codes: vec![],
            bars_mm: 200.0,
            pitch_mm: 50.0,
            bar: "composite".into(),
            outlet_fitting: String::new(),
            outlet_codes: vec![],
            presets: vec![],
            flowmeter_lmin: None,
            ball_valves: vec![],
            mixing_set: vec![],
            bend_guides: vec![],
            edge_strip: counted("", "", None, None),
            joint_profile: counted("", "", None, None),
            sleeves: vec![],
            sleeve_m: 0.3,
            actuator: part("", ""),
            thermostat: part("", ""),
            wiring: WiringPart {
                name: String::new(),
                code: String::new(),
                zones: 1,
            },
            wiring_extension: None,
            pipe_mm: None,
            no_aluminium: false,
            cabinets_flush: vec![],
            cabinets_wall: vec![],
            cabinets_mixing: vec![],
            about: String::new(),
            source: source.into(),
        };
        let unimix = counted(
            "HERZ Unimix V20 zmiešavacia zostava s čerpadlom G 1\"",
            "1732002",
            Some(1.0),
            None,
        );
        let mut brass = blank("HerzBrass", "HERZ", "HERZ 1 8532 (mosadz, DN 25)", "herz-8532", SOURCE_HERZ_BRASS);
        herz_parts(&mut brass);
        brass.min_circuits = 3;
        brass.lengths_mm = (3..=16).map(|n| 221.0 + 50.0 * (n as f64 - 3.0)).collect();
        brass.codes = (3..=16).map(|n| format!("1 8532 {n:02}")).collect();
        brass.bars_mm = 200.0;
        brass.pitch_mm = 50.0;
        brass.bar = "brass".into();
        brass.outlet_fitting = "HERZ prechodka na plastovú rúru G 3/4 Eurokonus {k}".into();
        brass.outlet_codes = vec![
            ("10x1,3".into(), "1609818".into()),
            ("15x1,5".into(), "1066152V".into()),
            ("16x2".into(), "1609803".into()),
            ("18x2".into(), "1609807".into()),
        ];
        // insert 8531, TL 853X
        brass.presets = [
            ("0,25", 0.107),
            ("0,5", 0.198),
            ("0,75", 0.247),
            ("1", 0.342),
            ("1,25", 0.476),
            ("1,5", 0.627),
            ("1,75", 0.775),
            ("2", 0.94),
            ("2,25", 1.057),
            ("2,5", 1.196),
            ("2,75", 1.335),
            ("3", 1.449),
            ("otv.", 1.5),
        ]
        .iter()
        .map(|(t, kv)| (t.to_string(), *kv))
        .collect();
        brass.flowmeter_lmin = Some(2.4);
        brass.ball_valves = vec![
            counted("HERZ guľový kohút HERZCULES priamy DN 25, červený", "1220513", Some(1.0), None),
            counted("HERZ guľový kohút HERZCULES priamy DN 25, modrý", "1220523", Some(1.0), None),
        ];
        brass.mixing_set = vec![unimix.clone()];
        brass.about = "3 to 16 circuits, inlet 1\" female, outlets G 3/4 Eurocone; flowmeters on the supply, thermostatic valves M28×1.5 on the return; 120 °C, 10 bar".into();
        let mut push = blank("HerzPush", "HERZ", "HERZ PUSH 2010/16 (kompozit)", "herz-push", SOURCE_HERZ_PUSH);
        herz_parts(&mut push);
        push.lengths_mm = vec![193.0, 248.0, 303.0, 359.0, 415.0, 470.0, 525.0, 580.0, 636.0, 692.0, 747.0];
        push.codes = (2..=12).map(|n| format!("QF2327{:02}", 30 + n)).collect();
        push.bars_mm = 220.0;
        // its length step
        push.pitch_mm = (747.0 - 193.0) / 10.0;
        push.outlet_fitting = "HERZ PUSH výstužné puzdro {k}".into();
        push.outlet_codes = vec![("16x2".into(), "231700".into())];
        push.flowmeter_lmin = Some(2.4);
        push.ball_valves = vec![counted(
            "HERZ guľový kohút s prevlečnou maticou 6/4\" pre PUSH",
            "1226903",
            Some(2.0),
            None,
        )];
        push.mixing_set = vec![
            unimix,
            counted("HERZ distančný kus Unimix – PUSH", "2140812R", Some(1.0), None),
        ];
        push.pipe_mm = Some(16.0);
        push.no_aluminium = true;
        push.about = "2 to 12 circuits, 365 mm high with the hand wheels, 96 mm deep; for 16 mm plastic pipe without aluminium only (PE-RT, PB, PEX, PP); 70 °C, 6 bar test".into();
        let mut steel = blank("WavinSteel", "Wavin", "Wavin nerez", "wavin-nerez", SOURCE_WAVIN);
        wavin_parts(&mut steel);
        steel.lengths_mm = (2..=12).map(|n| 175.0 + 50.0 * (n as f64 - 2.0)).collect();
        steel.codes = (2..=12).map(|n| format!("XF1565{n:02}W")).collect();
        steel.bars_mm = 200.0;
        steel.bar = "steel".into();
        steel.flowmeter_lmin = Some(6.0);
        let mut composite = blank("WavinComposite", "Wavin", "Wavin kompozit", "wavin-kompozit", SOURCE_WAVIN);
        wavin_parts(&mut composite);
        composite.lengths_mm = (2..=12).map(|n| 245.0 + 50.0 * (n as f64 - 2.0)).collect();
        composite.codes = (2..=12).map(|n| format!("XF1570{n:02}W")).collect();
        composite.bars_mm = 210.0;
        vec![brass, push, steel, composite]
    })
}

static LIBRARY: std::sync::OnceLock<fn() -> Option<Vec<ManifoldRange>>> =
    std::sync::OnceLock::new();

/// Give the ranges of the element library (the program does it as it
/// starts): the built-in ranges with the library's laid over them, none
/// when it changes nothing.
pub fn set_library(f: fn() -> Option<Vec<ManifoldRange>>) {
    let _ = LIBRARY.set(f);
}

/// Every range: the built-in ones (the library's in their place where it
/// replaces one), then the library's own.
pub fn ranges() -> &'static [ManifoldRange] {
    static ALL: std::sync::OnceLock<&'static [ManifoldRange]> = std::sync::OnceLock::new();
    ALL.get_or_init(|| match LIBRARY.get().and_then(|f| f()) {
        Some(v) if !v.is_empty() => Box::leak(v.into_boxed_slice()),
        _ => built_in_ranges(),
    })
}

impl ManifoldRange {
    /// The fewest and most circuits it is made with.
    pub fn circuits(&self) -> (u32, u32) {
        (
            self.min_circuits,
            self.min_circuits + self.lengths_mm.len() as u32 - 1,
        )
    }

    /// Its length with `n` circuits, mm.
    pub fn length_mm(&self, n: u32) -> f64 {
        let (lo, hi) = self.circuits();
        self.lengths_mm[(n.clamp(lo, hi) - lo) as usize]
    }

    /// Its order code with `n` circuits.
    pub fn code(&self, n: u32) -> String {
        let (lo, hi) = self.circuits();
        self.codes[(n.clamp(lo, hi) - lo) as usize].clone()
    }

    /// Whether it is whole and sound, as read from the element library.
    pub fn check_library(&self) -> Result<(), String> {
        let code_ok = !self.id.is_empty()
            && self.id.chars().count() <= 32
            && self
                .id
                .chars()
                .all(|c| c.is_alphanumeric() || c == '-' || c == '_');
        if !code_ok {
            return Err(format!(
                "the code \"{}\" must have 1 to 32 letters, digits, - or _",
                self.id
            ));
        }
        let slug_ok = !self.slug.is_empty()
            && self.slug.len() <= 40
            && self
                .slug
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
        if !slug_ok {
            return Err("\"slug\" must be 1 to 40 small letters, digits or -".into());
        }
        if self.maker.trim().is_empty() || self.label.trim().is_empty() {
            return Err("the item has no name".into());
        }
        if self.source.trim().is_empty() {
            return Err(
                "no source of the data: give \"source\" (the maker's catalogue or data sheet)"
                    .into(),
            );
        }
        let n = self.lengths_mm.len();
        if !(1..=10).contains(&self.min_circuits) || n == 0 || n > 30 || self.codes.len() != n {
            return Err(
                "minCircuits 1 to 10; lengthsMm and codes one for each size (1 to 30 sizes)".into(),
            );
        }
        let within = |v: f64, lo: f64, hi: f64| v.is_finite() && (lo..=hi).contains(&v);
        if self.lengths_mm.iter().any(|l| !within(*l, 50.0, 3000.0))
            || self.lengths_mm.windows(2).any(|w| w[1] <= w[0])
        {
            return Err("the lengths must be rising, 50 to 3000 mm".into());
        }
        if !within(self.bars_mm, 50.0, 600.0)
            || !within(self.pitch_mm, 20.0, 200.0)
            || !within(self.sleeve_m, 0.0, 5.0)
        {
            return Err("bars 50 to 600 mm apart, pitch 20 to 200 mm, sleeve up to 5 m".into());
        }
        if !matches!(self.bar.as_str(), "brass" | "steel" | "composite") {
            return Err("\"bar\" must be brass, steel or composite".into());
        }
        if self.presets.iter().any(|(_, kv)| !within(*kv, 0.0, 100.0)) || self.presets.len() > 50 {
            return Err("presets: up to 50, kv 0 to 100".into());
        }
        if self.flowmeter_lmin.is_some_and(|f| !within(f, 0.1, 100.0)) {
            return Err("the flowmeter must show 0.1 to 100 l/min".into());
        }
        if self.wiring.zones == 0 || self.wiring_extension.as_ref().is_some_and(|w| w.zones == 0) {
            return Err("the wiring centre must take a zone at least".into());
        }
        if self.bend_guides.is_empty() || self.sleeves.is_empty() {
            return Err("a range needs its bend guides and sleeves".into());
        }
        for c in self
            .cabinets_flush
            .iter()
            .chain(&self.cabinets_wall)
            .chain(&self.cabinets_mixing)
        {
            if !within(c.width, 100.0, 3000.0)
                || !within(c.height, 100.0, 3000.0)
                || !within(c.depth, 20.0, 1000.0)
            {
                return Err(format!("the cabinet {}: size out of range", c.code));
            }
        }
        Ok(())
    }

    /// Whether it may stand in place of the built-in `old`: every size
    /// `old` makes it still makes, with the same length and bars, as a
    /// project may have drawn them.
    pub fn keeps(&self, old: &ManifoldRange) -> Result<(), String> {
        if self.min_circuits != old.min_circuits
            || self.lengths_mm.len() < old.lengths_mm.len()
            || self.lengths_mm[..old.lengths_mm.len()] != old.lengths_mm[..]
            || self.bars_mm != old.bars_mm
            || self.pitch_mm != old.pitch_mm
            || self.slug != old.slug
        {
            return Err(
                "the range must keep its sizes, lengths, bars, pitch and slug (drawn projects have them)"
                    .into(),
            );
        }
        Ok(())
    }
}

impl Range {
    /// Every range: the built-in ones, then the element library's.
    pub fn all() -> Vec<Range> {
        (0..ranges().len() as u16).map(Range).collect()
    }

    /// Its data (the first range's where the place is not known).
    pub fn of(self) -> &'static ManifoldRange {
        let all = ranges();
        all.get(self.0 as usize).unwrap_or(&all[0])
    }

    pub fn maker(self) -> &'static str {
        &self.of().maker
    }

    /// Its name in the catalogue and the legend.
    pub fn label(self) -> &'static str {
        &self.of().label
    }

    /// The fewest and most circuits it is made with.
    pub fn circuits(self) -> (u32, u32) {
        let r = self.of();
        (
            r.min_circuits,
            r.min_circuits + r.lengths_mm.len() as u32 - 1,
        )
    }

    /// Its length with `n` circuits, mm.
    pub fn length_mm(self, n: u32) -> f64 {
        let n = n.clamp(self.circuits().0, self.circuits().1);
        self.of().lengths_mm[(n - self.circuits().0) as usize]
    }

    /// The supply and return bars' axes apart, mm.
    pub fn bars_mm(self) -> f64 {
        self.of().bars_mm
    }

    /// The outlets' pitch along a bar, mm (HERZ PUSH: its length step).
    pub fn pitch_mm(self) -> f64 {
        self.of().pitch_mm
    }

    /// The fitting that joins a pipe of `segment` ("16 x 2") to its
    /// outlet, by the maker's code: HERZ "Přechodka na plastovou trubku
    /// G3/4" (herz.cz e-shop), Wavin "Napojovací spojka D × 3/4""
    /// (technical handbook p. 64); HERZ PUSH takes the pipe in its
    /// push-fit outlet with a reinforcing sleeve 231700 (16 × 2.0). The
    /// name always, the code when the maker lists the size.
    pub fn outlet_fitting(self, segment: &str) -> (String, &'static str) {
        let k: String = segment
            .chars()
            .filter(|c| !c.is_whitespace())
            .collect::<String>()
            .replace(",0", "")
            .replace(['×', 'X'], "x");
        let r = self.of();
        let code = r
            .outlet_codes
            .iter()
            .find(|(size, _)| *size == k)
            .map_or("", |(_, c)| c.as_str());
        (r.outlet_fitting.replace("{k}", &k), code)
    }

    /// The valves its circuits are preset by: turns and kv (supply and
    /// return together), from the maker's sheet; none when the maker
    /// gives no kv (the circuit is then set by its flowmeter in l/min).
    pub fn presets(self) -> Vec<(&'static str, f64)> {
        self.of()
            .presets
            .iter()
            .map(|(t, kv)| (t.as_str(), *kv))
            .collect()
    }

    /// The most its flowmeters show, l/min.
    pub fn flowmeter_lmin(self) -> Option<f64> {
        self.of().flowmeter_lmin
    }

    /// Its ball valves on the supply and return: (name, code, pieces).
    pub fn ball_valves(self) -> Vec<(&'static str, &'static str, f64)> {
        self.of()
            .ball_valves
            .iter()
            .map(|p| (p.name.as_str(), p.code.as_str(), p.pieces.unwrap_or(1.0)))
            .collect()
    }

    /// Its mixing set: (name, code, pieces).
    pub fn mixing_set(self) -> Vec<(&'static str, &'static str, f64)> {
        self.of()
            .mixing_set
            .iter()
            .map(|p| (p.name.as_str(), p.code.as_str(), p.pieces.unwrap_or(1.0)))
            .collect()
    }

    fn by_size(parts: &'static [SizedPart], outer_mm: f64) -> &'static SizedPart {
        parts
            .iter()
            .find(|p| p.up_to_mm.is_none_or(|m| outer_mm <= m + 1e-6))
            .unwrap_or(&parts[parts.len() - 1])
    }

    /// A pipe's bend guide where it rises to the manifold, for its
    /// outside diameter.
    pub fn bend_guide(self, outer_mm: f64) -> (&'static str, &'static str) {
        let p = Self::by_size(&self.of().bend_guides, outer_mm);
        (&p.name, &p.code)
    }

    /// The edge strip along the walls: (name, code, metres a roll).
    pub fn edge_strip(self) -> (&'static str, &'static str, Option<f64>) {
        let p = &self.of().edge_strip;
        (&p.name, &p.code, p.roll_m)
    }

    /// The expansion joint profile in doorways: (name, code, piece m).
    pub fn joint_profile(self) -> (&'static str, &'static str, f64) {
        let p = &self.of().joint_profile;
        (&p.name, &p.code, p.roll_m.unwrap_or(2.0))
    }

    /// The sleeve over pipes crossing an expansion joint: (name, code,
    /// roll m), by the pipe's outside diameter.
    pub fn sleeve(self, outer_mm: f64) -> (&'static str, &'static str, Option<f64>) {
        let p = Self::by_size(&self.of().sleeves, outer_mm);
        (&p.name, &p.code, p.roll_m)
    }

    /// A sleeve's length where a pipe crosses a joint, m: Wavin's 0.5
    /// (handbook p. 42), else STN EN 1264-4, 4.2.2.9.4: 0.3.
    pub fn sleeve_m(self) -> f64 {
        self.of().sleeve_m
    }

    /// The thermal actuator on a circuit's valve and the room thermostat,
    /// 24 V: (name, code) each.
    pub fn actuator(self) -> (&'static str, &'static str) {
        let p = &self.of().actuator;
        (&p.name, &p.code)
    }

    pub fn thermostat(self) -> (&'static str, &'static str) {
        let p = &self.of().thermostat;
        (&p.name, &p.code)
    }

    /// The wiring centre: (name, code, zones it takes) and its extension
    /// (Wavin EU-208-A, 8 more).
    pub fn wiring(self) -> (Part, Option<Part>) {
        let r = self.of();
        let w = &r.wiring;
        (
            (&w.name, &w.code, w.zones),
            r.wiring_extension
                .as_ref()
                .map(|e| (e.name.as_str(), e.code.as_str(), e.zones)),
        )
    }

    /// Its order code with `n` circuits.
    pub fn code(self, n: u32) -> String {
        self.of().code(n)
    }

    /// Whether it takes pipe of `outer_mm` with (`aluminium`) or without
    /// an aluminium layer.
    pub fn takes(self, outer_mm: f64, aluminium: bool) -> bool {
        let r = self.of();
        r.pipe_mm.is_none_or(|d| (outer_mm - d).abs() < 0.5) && !(aluminium && r.no_aluminium)
    }

    /// The range for a maker's pipe: Wavin's stainless one for Wavin,
    /// else HERZ's brass one, which takes every pipe (HERZ PUSH only
    /// 16 mm plastic pipe without aluminium, so it is picked by hand).
    pub fn for_pipe(maker: &str) -> Range {
        if maker.to_lowercase().contains("wavin") {
            Range::WavinSteel
        } else {
            Range::HerzBrass
        }
    }
}

/// How a manifold stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Cabinet {
    /// Flush in the wall.
    #[default]
    Flush,
    /// On the wall.
    Wall,
    /// On its brackets, without a cabinet.
    None,
}

/// A cabinet from the maker's range: its code, width, height and depth,
/// mm (a range of heights or depths as printed: the larger figure).
#[derive(Clone, Debug, PartialEq)]
pub struct CabinetSpec {
    pub code: String,
    pub width: f64,
    pub height: f64,
    pub depth: f64,
    /// As the maker prints it ("705–885 × 80–110").
    pub note: String,
}

/// What a manifold is made with.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ManifoldConfig {
    pub range: Range,
    /// Underfloor loops.
    pub loops: u32,
    /// Extra outlets: radiators fed through the floor's insulation layer.
    pub extra: u32,
    pub cabinet: Cabinet,
    /// With the maker's mixing set (a larger HERZ cabinet).
    pub mixing: bool,
    /// Its heating supply and return come in on the right as one faces
    /// it, else on the left (George 2026-11-30).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub right: bool,
}

impl Default for ManifoldConfig {
    fn default() -> Self {
        Self {
            range: Range::HerzBrass,
            loops: 4,
            extra: 0,
            cabinet: Cabinet::Flush,
            mixing: false,
            right: false,
        }
    }
}

impl ManifoldConfig {
    /// The circuits it needs: its loops and extra outlets.
    pub fn needed(&self) -> u32 {
        self.loops + self.extra
    }

    /// The size made: the circuits needed, at least the range's smallest;
    /// none past its largest (a second manifold is needed).
    pub fn circuits(&self) -> Option<u32> {
        self.circuits_of(self.range.of())
    }

    fn circuits_of(&self, r: &ManifoldRange) -> Option<u32> {
        let (lo, hi) = r.circuits();
        let n = self.needed().max(lo);
        (n <= hi).then_some(n)
    }

    /// Its code, by the circuits made.
    pub fn code(&self) -> Option<String> {
        self.circuits().map(|n| self.range.code(n))
    }

    /// The cabinet that takes it, from the maker's table.
    pub fn cabinet_spec(&self) -> Option<CabinetSpec> {
        self.cabinet_spec_of(self.range.of())
    }

    fn cabinet_spec_of(&self, r: &ManifoldRange) -> Option<CabinetSpec> {
        let n = self.circuits_of(r)?;
        let table = match self.cabinet {
            Cabinet::None => return None,
            Cabinet::Wall => &r.cabinets_wall,
            Cabinet::Flush if self.mixing && !r.cabinets_mixing.is_empty() => &r.cabinets_mixing,
            Cabinet::Flush => &r.cabinets_flush,
        };
        let row = table.iter().find(|c| n <= c.up_to)?;
        Some(CabinetSpec {
            code: row.code.clone(),
            width: row.width,
            height: row.height,
            depth: row.depth,
            note: row.note.clone(),
        })
    }

    /// The catalogue name: maker, code, circuits.
    pub fn name(&self) -> String {
        self.name_of(self.range.of())
    }

    fn name_of(&self, r: &ManifoldRange) -> String {
        match self.circuits_of(r) {
            Some(n) => format!("Rozdeľovač {} {} – {n} okr.", r.maker, r.code(n)),
            None => format!("Rozdeľovač {}", r.label),
        }
    }
}

/// The family the fixtures know it by.
pub const FAMILY: &str = "Rozdeľovač podlahového vykurovania";

/// The manifold made to `c`: its bars with an outlet for every circuit,
/// in its cabinet; its heating supply and return on the left or the
/// right as one faces it, 1".
pub fn manifold(c: &ManifoldConfig) -> CatalogueObject {
    manifold_of(c, c.range.of())
}

/// [`manifold`] of the range `r` (the built-in one for the catalogue's
/// starter: made while the library is being prepared).
pub fn manifold_of(c: &ManifoldConfig, r: &ManifoldRange) -> CatalogueObject {
    let n = c.circuits_of(r).unwrap_or(r.circuits().1);
    let len = r.length_mm(n) / 1000.0;
    let bars = r.bars_mm / 1000.0;
    let cab = c.cabinet_spec_of(r);
    let mut b = Build::new();
    let brass = metal("Brass", [181, 148, 82], 0.3);
    let steel = metal("Stainless steel", [196, 199, 202], 0.25);
    let composite = super::look(
        "Plastic, black",
        "plastic",
        crate::Hatch::Empty,
        [40, 40, 42],
        0.5,
    );
    let bar_look = match r.bar.as_str() {
        "brass" => brass.clone(),
        "steel" => steel.clone(),
        _ => composite.clone(),
    };
    // its width: the cabinet's, else its own length
    let w = cab.as_ref().map_or(len + 0.06, |s| s.width / 1000.0);
    let depth = cab.as_ref().map_or(0.08, |s| s.depth / 1000.0);
    let flush = c.cabinet == Cabinet::Flush && cab.is_some();
    // the room is −y; a flush cabinet goes into the wall (+y) save its frame
    let (y_front, y_back) = if flush {
        (-0.015, depth - 0.015)
    } else {
        (-depth, 0.0)
    };
    let y_bar = y_front + 0.045;
    // bars in the cabinet's middle, the return one low
    let z_mid = cab.as_ref().map_or(0.3, |s| s.height / 2000.0 + 0.1);
    let (z_ret, z_sup) = (z_mid - bars / 2.0, z_mid + bars / 2.0);
    if let Some(s) = &cab {
        let white = super::appliance_white();
        b.add(
            "Cabinet",
            white,
            cuboid(
                v3(-w / 2.0, y_front, 0.0),
                v3(w / 2.0, y_back, s.height / 1000.0),
            ),
            false,
        );
    }
    let x0 = -len / 2.0;
    for (i, z) in [z_ret, z_sup].into_iter().enumerate() {
        b.add(
            if i == 0 { "Return bar" } else { "Supply bar" },
            bar_look.clone(),
            cuboid(
                v3(x0, y_bar - 0.015, z - 0.015),
                v3(x0 + len, y_bar + 0.015, z + 0.015),
            ),
            false,
        );
        // an outlet for every circuit, the return's set off by half a pitch
        let p = r.pitch_mm / 1000.0;
        let first = x0 + 0.06 + if i == 0 { p / 2.0 } else { 0.0 };
        for k in 0..n {
            let x = first + k as f64 * p;
            if x > x0 + len - 0.02 {
                break;
            }
            b.add(
                "Outlet",
                brass.clone(),
                cylinder(v2(x, y_bar), 0.0105, z - 0.075, z - 0.015),
                false,
            );
        }
    }
    // brackets at its ends
    for x in [x0 + 0.025, x0 + len - 0.025] {
        b.add(
            "Bracket",
            steel.clone(),
            cuboid(
                v3(x - 0.012, y_bar + 0.015, z_ret - 0.06),
                v3(x + 0.012, y_bar + 0.02, z_sup + 0.06),
            ),
            false,
        );
    }
    // the heating supply and return in on the left or the right as one
    // faces it (from the room, −y: its left is −x), 1"
    let x_in = if c.right { x0 + len + 0.03 } else { x0 - 0.03 };
    for (name, z) in [
        ("Connection UKP DN25", z_sup),
        ("Connection UKS DN25", z_ret),
    ] {
        b.add(
            name,
            brass.clone(),
            cylinder(v2(x_in, y_bar), 0.0165, z - 0.02, z),
            false,
        );
    }
    // plan: its outline with a diagonal and "RZ"
    b.outline(vec![
        v2(-w / 2.0, y_front),
        v2(w / 2.0, y_front),
        v2(w / 2.0, y_back),
        v2(-w / 2.0, y_back),
    ]);
    b.line(v2(-w / 2.0, y_front), v2(w / 2.0, y_back));
    b.text(v2(0.0, y_front - 0.12), "RZ");
    let key = format!(
        "ufh-manifold-{}-{n}{}",
        r.slug,
        match c.cabinet {
            Cabinet::Flush => "",
            Cabinet::Wall => "-wall",
            Cabinet::None => "-bare",
        }
    ) + if c.right { "-right" } else { "" };
    let mut desc = format!("{}, {n} okruhov", r.label);
    if c.extra > 0 {
        desc += &format!(" (z toho {} vývod. pre radiátory)", c.extra);
    }
    if let Some(s) = &cab {
        desc += &format!(", skriňa {} {:.0} mm", s.code, s.width);
    }
    desc += if c.right {
        ", prívod a spiatočka sprava"
    } else {
        ", prívod a spiatočka zľava"
    };
    let mut o = b.finish(
        &key,
        &c.name_of(r),
        &desc,
        ObjectCategory::Hvac,
        ("IfcSpaceHeater", "USERDEFINED"),
        Mount::Wall,
    );
    o.object.offset = 0.0;
    o
}

/// The catalogue's: HERZ brass without a cabinet (one under the
/// plaster stands in the wall, made to order in its window).
pub fn starters() -> Vec<CatalogueObject> {
    vec![manifold_of(
        &ManifoldConfig {
            cabinet: Cabinet::None,
            ..Default::default()
        },
        &built_in_ranges()[0],
    )]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixture::{family_of_type, part_connectors, ConnKind};

    #[test]
    fn sizes_and_codes_follow_the_makers_tables() {
        assert_eq!(Range::HerzBrass.length_mm(3), 221.0);
        assert_eq!(Range::HerzBrass.length_mm(16), 871.0);
        assert_eq!(Range::HerzPush.length_mm(12), 747.0);
        assert_eq!(Range::WavinSteel.length_mm(12), 675.0);
        assert_eq!(Range::WavinComposite.length_mm(5), 395.0);
        assert_eq!(Range::HerzBrass.code(8), "1 8532 08");
        assert_eq!(Range::HerzPush.code(2), "QF232732");
        assert_eq!(Range::WavinComposite.code(10), "XF157010W");
        // loops and radiator outlets together pick the size
        let c = ManifoldConfig {
            loops: 7,
            extra: 2,
            ..Default::default()
        };
        assert_eq!(c.circuits(), Some(9));
        assert_eq!(c.cabinet_spec().unwrap().code, "1 8572 20");
        // too many for one Wavin manifold
        let w = ManifoldConfig {
            range: Range::WavinSteel,
            loops: 13,
            ..Default::default()
        };
        assert_eq!(w.circuits(), None);
        // two loops on HERZ brass: its smallest, 3
        let s = ManifoldConfig {
            loops: 2,
            ..Default::default()
        };
        assert_eq!(s.code().as_deref(), Some("1 8532 03"));
    }

    #[test]
    fn it_is_a_manifold_with_its_heating_connections() {
        let o = manifold(&ManifoldConfig::default());
        o.object.validate().unwrap();
        assert_eq!(family_of_type(&o.object), Some(FAMILY));
        let k: Vec<_> = part_connectors(&o.object).iter().map(|c| c.kind).collect();
        assert_eq!(k, vec![ConnKind::UKP, ConnKind::UKS]);
        assert!(o.name.contains("1 8532 04"), "{}", o.name);
    }
}
