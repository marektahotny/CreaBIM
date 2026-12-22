//! Pipes and ducts of building services, as PilonDesigner draws them: a
//! straight segment between two points on a level, of a pipe type (a series
//! in the services catalogue: copper, HERZ PipeFix, PP-HT...) and a size in
//! it, in a system (cold water, drainage, gas...). Fittings are where
//! segments meet; the calculations read the segments as a network.

use crate::ElementId;
use glam::DVec3;
use serde::{Deserialize, Serialize};

/// What a system carries, as the calculations tell systems apart.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SystemKind {
    #[default]
    ColdWater,
    HotWater,
    Circulation,
    Sanitary,
    Storm,
    FireWater,
    Gas,
    HeatingSupply,
    HeatingReturn,
    CoolingSupply,
    CoolingReturn,
    MedGas,
    Flue,
    AirSupply,
    AirExhaust,
    /// A split heat pump's refrigerant: its liquid and gas copper pipes
    /// and the communication cable between its units, drawn as one run
    /// (George 2026-11-29).
    Refrigerant,
    Other,
}

impl SystemDef {
    /// The line a services drawing draws its pipes with, as the office's
    /// drawings do: dashes and gaps in paper mm (a dash of 0 is a dot);
    /// none is a solid line. Cold water dash-dot, hot water dash and two
    /// dots, circulation dash and two dots too (in its own orange; George
    /// 2026-11-26), drains solid as the office's sewer plans draw them
    /// (George 2026-12-09, his samples); of the rest the returns dashed.
    pub fn dashes(&self) -> Option<Vec<f64>> {
        match self.kind {
            SystemKind::ColdWater => Some(vec![5.0, 1.2, 0.0, 1.2]),
            SystemKind::HotWater => Some(vec![5.0, 1.2, 0.0, 1.2, 0.0, 1.2]),
            SystemKind::Circulation => Some(vec![5.0, 1.2, 0.0, 1.2, 0.0, 1.2]),
            SystemKind::Sanitary | SystemKind::Storm => None,
            _ if self.dashed => Some(vec![3.0, 1.5]),
            _ => None,
        }
    }
}

impl SystemKind {
    /// IFC's predefined type of a distribution system.
    pub fn ifc_system(self) -> &'static str {
        match self {
            SystemKind::ColdWater => "DOMESTICCOLDWATER",
            SystemKind::HotWater | SystemKind::Circulation => "DOMESTICHOTWATER",
            SystemKind::Sanitary => "SEWAGE",
            SystemKind::Storm => "RAINWATER",
            SystemKind::FireWater => "FIREPROTECTION",
            SystemKind::Gas => "GAS",
            SystemKind::HeatingSupply | SystemKind::HeatingReturn => "HEATING",
            SystemKind::CoolingSupply | SystemKind::CoolingReturn => "CHILLEDWATER",
            SystemKind::MedGas => "OXYGEN",
            SystemKind::Flue => "EXHAUST",
            SystemKind::AirSupply => "SUPPLYAIR",
            SystemKind::AirExhaust => "EXHAUSTAIR",
            SystemKind::Refrigerant => "REFRIGERATION",
            SystemKind::Other => "USERDEFINED",
        }
    }

    /// Ducts rather than pipes.
    pub fn is_air(self) -> bool {
        matches!(self, SystemKind::AirSupply | SystemKind::AirExhaust)
    }

    /// Drains by gravity: drawn on a fall.
    pub fn is_gravity(self) -> bool {
        matches!(self, SystemKind::Sanitary | SystemKind::Storm)
    }
}

/// A system pipes are drawn in, PilonDesigner's: its code is how drawings
/// label it ("SV", "K"), and it sets what a new pipe in it takes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SystemDef {
    pub code: &'static str,
    /// Its name, in English: the app translates it.
    pub name: &'static str,
    pub kind: SystemKind,
    /// Its colour in drawings, 0xRRGGBB.
    pub color: u32,
    /// The pipe type a new pipe takes (an id in the services catalogue).
    pub pipe_type: &'static str,
    pub nominal_mm: f64,
    /// Height of the axis above the floor, m.
    pub height: f64,
    /// Fall, % (drainage).
    pub slope_pct: f64,
    /// Drawn dashed (returns, circulation).
    pub dashed: bool,
    /// Where it comes from (a system of the element library names its
    /// source: a standard, the office's practice).
    pub source: &'static str,
}

/// The source of the built-in systems.
pub const SYSTEMS_SOURCE: &str =
    "CreaBIM: systémy PilonDesigner, farby a čiary podľa výkresov kancelárie (George 2026-11-26)";

const fn sys(
    code: &'static str,
    name: &'static str,
    kind: SystemKind,
    color: u32,
    pipe_type: &'static str,
    nominal_mm: f64,
    height: f64,
) -> SystemDef {
    SystemDef {
        code,
        name,
        kind,
        color,
        pipe_type,
        nominal_mm,
        height,
        slope_pct: 0.0,
        dashed: false,
        source: SYSTEMS_SOURCE,
    }
}

const fn dashed(s: SystemDef) -> SystemDef {
    SystemDef { dashed: true, ..s }
}

const fn fall(s: SystemDef, slope_pct: f64) -> SystemDef {
    SystemDef { slope_pct, ..s }
}

/// The systems, in PilonDesigner's order.
pub const SYSTEMS: &[SystemDef] = &[
    sys(
        "SV",
        "Cold water",
        SystemKind::ColdWater,
        0x2f6fde,
        "HERZ",
        20.0,
        0.3,
    ),
    sys(
        "TV",
        "Hot water",
        SystemKind::HotWater,
        0xd9452b,
        "HERZ",
        20.0,
        0.3,
    ),
    dashed(sys(
        "C",
        "Hot water circulation",
        SystemKind::Circulation,
        0xf97316,
        "HERZ",
        16.0,
        0.3,
    )),
    fall(
        sys(
            "K",
            "Foul drainage",
            SystemKind::Sanitary,
            0x8b5a2b,
            "WSI",
            100.0,
            -0.25,
        ),
        2.0,
    ),
    fall(
        sys(
            "D",
            "Rainwater drainage",
            SystemKind::Storm,
            0x0e7490,
            "WSI",
            100.0,
            -0.25,
        ),
        1.0,
    ),
    sys(
        "PV",
        "Fire water – hydrants",
        SystemKind::FireWater,
        0xe11414,
        "NIROSAN",
        28.0,
        2.6,
    ),
    sys(
        "ZP",
        "Gas – natural gas",
        SystemKind::Gas,
        0x16a34a,
        "HERZG",
        20.0,
        2.4,
    ),
    sys(
        "UKP",
        "Heating – supply",
        SystemKind::HeatingSupply,
        0xc92a2a,
        "HERZ",
        16.0,
        0.15,
    ),
    dashed(sys(
        "UKS",
        "Heating – return",
        SystemKind::HeatingReturn,
        0x4c6ef5,
        "HERZ",
        16.0,
        0.1,
    )),
    sys(
        "CHP",
        "Cooling – supply",
        SystemKind::CoolingSupply,
        0x15aabf,
        "Cu",
        16.0,
        2.6,
    ),
    dashed(sys(
        "CHS",
        "Cooling – return",
        SystemKind::CoolingReturn,
        0x66a6b8,
        "Cu",
        16.0,
        2.55,
    )),
    sys(
        "O2",
        "Oxygen O2",
        SystemKind::MedGas,
        0x0096ff,
        "CUMED",
        15.0,
        2.6,
    ),
    sys(
        "AIR",
        "Medical air AIR",
        SystemKind::MedGas,
        0x00aa5a,
        "CUMED",
        15.0,
        2.6,
    ),
    sys(
        "VAC",
        "Vacuum VAC",
        SystemKind::MedGas,
        0xc89600,
        "CUMED",
        22.0,
        2.6,
    ),
    sys(
        "N2O",
        "Nitrous oxide N2O",
        SystemKind::MedGas,
        0xa046d2,
        "CUMED",
        15.0,
        2.6,
    ),
    sys(
        "CO2",
        "Carbon dioxide CO2",
        SystemKind::MedGas,
        0x8c8c8c,
        "CUMED",
        15.0,
        2.6,
    ),
    sys(
        "DYM",
        "Flue – boiler exhaust",
        SystemKind::Flue,
        0xd27832,
        "DYM",
        100.0,
        2.2,
    ),
    sys(
        "VZP",
        "Ventilation – supply air",
        SystemKind::AirSupply,
        0x2563eb,
        "VZK",
        160.0,
        2.7,
    ),
    dashed(sys(
        "VZO",
        "Ventilation – exhaust air",
        SystemKind::AirExhaust,
        0xca8a04,
        "VZK",
        160.0,
        2.7,
    )),
    sys(
        "VZC",
        "Ventilation – outdoor (fresh) air",
        SystemKind::AirSupply,
        0x16a34a,
        "VZK",
        160.0,
        2.7,
    ),
    // a split heat pump's set between its outdoor and indoor unit: the
    // liquid and gas copper pipes, their insulation and the communication
    // cable, one run (George 2026-11-29)
    sys(
        "CH",
        "Refrigerant – heat pump split set (liquid, gas, communication cable)",
        SystemKind::Refrigerant,
        0xc026d3,
        "CUCH",
        9.52,
        0.3,
    ),
    dashed(sys(
        "VZE",
        "Ventilation – exhaust to outdoors",
        SystemKind::AirExhaust,
        0x7c3aed,
        "VZK",
        160.0,
        2.7,
    )),
];

static LIBRARY: std::sync::OnceLock<fn() -> Option<Vec<SystemDef>>> = std::sync::OnceLock::new();

/// Give the systems of the element library (the program does it as it
/// starts, before a system is first asked for): the built-in systems with
/// the library's laid over them, none when it changes nothing.
pub fn set_library(f: fn() -> Option<Vec<SystemDef>>) {
    let _ = LIBRARY.set(f);
}

/// Every system: the built-in ones ([`SYSTEMS`]) and after them those of
/// the element library (`systemy`), each a template over a kind of
/// calculation the program has (George 2026-12-05).
pub fn systems() -> &'static [SystemDef] {
    static ALL: std::sync::OnceLock<&'static [SystemDef]> = std::sync::OnceLock::new();
    ALL.get_or_init(|| match LIBRARY.get().and_then(|f| f()) {
        Some(v) if !v.is_empty() => Box::leak(v.into_boxed_slice()),
        _ => SYSTEMS,
    })
}

/// The system with this code.
pub fn system(code: &str) -> Option<&'static SystemDef> {
    systems().iter().find(|s| s.code == code)
}

/// The source file of the pipes and valves the underfloor heating's
/// design lays (its loops' feeds and returns between the manifold and
/// the coils, the radiators' pipes from the manifold and their valves):
/// the design keeps them in step with every edit, and the plans draw
/// them from the design, not as pipes (see `creabim_geom::ufhpipes`).
pub const UFH_SOURCE: &str = "creabim:ufh";

/// Laid by the underfloor heating's design ([`UFH_SOURCE`]).
pub fn is_ufh(e: &crate::Element) -> bool {
    e.source.as_ref().is_some_and(|s| s.file == UFH_SOURCE)
}

/// What kind of fitting stands where pipes meet.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FittingKind {
    Elbow,
    Tee,
    /// A tee in drainage, at 45° or 87°.
    Branch,
    Cross,
    Reducer,
    /// From one material to another.
    Transition,
    /// Closing a drain pipe's free upper end (George 2026-12-09).
    Plug,
}

impl FittingKind {
    /// Its name in Slovak, as schedules name it.
    pub fn label(self) -> &'static str {
        match self {
            FittingKind::Elbow => "Koleno",
            FittingKind::Tee => "T-kus",
            FittingKind::Branch => "Odbočka",
            FittingKind::Cross => "Kríž",
            FittingKind::Reducer => "Redukcia",
            FittingKind::Transition => "Prechod",
            FittingKind::Plug => "Zátka",
        }
    }
}

/// A fitting chosen by hand.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct OwnFitting {
    pub kind: FittingKind,
    /// What a schedule calls it.
    pub label: String,
    /// Its maker's code, if it is a maker's.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub code: String,
    /// Its sizes, mm, largest first.
    pub d: Vec<f64>,
    /// An elbow's or a branch's angle, degrees.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub angle: Option<f64>,
}

/// The fittings chosen by hand where a pipe's end meets others, in place
/// of those found from how the pipes run.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct OwnJoint {
    /// At the pipe's end, else at its start.
    pub end: bool,
    pub parts: Vec<OwnFitting>,
}

/// A straight pipe or duct segment.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Pipe {
    pub level: ElementId,
    /// The system's code ("SV", "K"...).
    pub system: String,
    /// Its ends: plan position, and height of the axis above the level, m.
    pub start: DVec3,
    pub end: DVec3,
    /// The pipe type: an id in the services catalogue ("HERZ", "Cu"...).
    pub pipe_type: String,
    /// Its size, as the type names it, mm.
    pub nominal_mm: f64,
    /// The size's diameters, mm, kept with it so drawings need no catalogue.
    pub outer_mm: f64,
    pub inner_mm: f64,
    /// A rectangular duct's height, mm (its width is `nominal_mm`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub height_mm: Option<f64>,
    /// Insulation, mm; 0 for none. Unless [`Pipe::insulation_set`], what
    /// its system wants is taken where this is 0 ([`Pipe::insulation`]).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub insulation_mm: f64,
    /// The insulation was typed (0 too: none wanted), not left to its
    /// system.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub insulation_set: bool,
    /// Where a riser's mark (its stack's circle with the sizes beside
    /// it) was dragged to in plan, from the riser, m; for a run, how far
    /// its size label was dragged from where it falls by itself. None
    /// where the drawing sets it by itself.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mark: Option<glam::DVec2>,
    /// A riser's mark dragged in one drawing, from the riser, m, by the
    /// drawing: a riser shows in every storey it passes, and its mark is
    /// placed in each on its own (George 2026-11-30).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub marks: Vec<(ElementId, glam::DVec2)>,
    /// A drain's changes of direction at its ends made of 45° elbows at
    /// most (two for a square one): none by the rule (a stack's foot, top
    /// and offsets yes, lying corners not), true always, false never
    /// (George 2026-12-10: "2×45° daj na výber ... aj vo zvislom smere").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turn45: Option<bool>,
    /// The fittings chosen by hand at its ends (George 2026-12-21).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fits: Vec<OwnJoint>,
}

fn is_zero(v: &f64) -> bool {
    *v == 0.0
}

impl Pipe {
    pub fn length(&self) -> f64 {
        self.start.distance(self.end)
    }

    /// Is it upright, a riser: start and end one above the other?
    pub fn is_riser(&self) -> bool {
        self.start.truncate().distance(self.end.truncate()) < 1e-6
    }

    /// Where its mark was dragged in the drawing `view`: a riser's own
    /// place in that drawing, else where it was dragged before marks
    /// were kept by drawing.
    pub fn mark_in(&self, view: Option<ElementId>) -> Option<glam::DVec2> {
        view.and_then(|v| self.marks.iter().find(|(w, _)| *w == v).map(|m| m.1))
            .or(self.mark)
    }

    /// Put its mark at `at` in the drawing `view`: a riser's by the
    /// drawing, a run's label everywhere.
    pub fn set_mark_in(&mut self, view: ElementId, at: glam::DVec2) {
        if !self.is_riser() {
            self.mark = Some(at);
            return;
        }
        match self.marks.iter_mut().find(|(w, _)| *w == view) {
            Some(m) => m.1 = at,
            None => self.marks.push((view, at)),
        }
    }

    /// The system it is in, if its code is known.
    pub fn system_def(&self) -> Option<&'static SystemDef> {
        system(&self.system)
    }

    pub fn kind(&self) -> SystemKind {
        self.system_def().map_or(SystemKind::Other, |s| s.kind)
    }

    /// Its insulation, mm: as typed, else what its system wants
    /// ([`default_insulation_mm`]).
    pub fn insulation(&self) -> f64 {
        if self.insulation_set || self.insulation_mm > 0.0 {
            self.insulation_mm
        } else if self.height_mm.is_some() {
            0.0
        } else {
            default_insulation_mm(self.kind(), &self.pipe_type, self.outer_mm, self.inner_mm)
        }
    }

    /// Its insulation is its system's, not typed.
    pub fn insulation_is_auto(&self) -> bool {
        !(self.insulation_set || self.insulation_mm > 0.0)
    }

    /// Rises or falls more than it runs: a riser or a drop.
    pub fn is_vertical(&self) -> bool {
        let d = self.end - self.start;
        d.z.abs() > d.truncate().length() && d.z.abs() > 0.05
    }

    /// Its width and height across, m, insulation aside: a rectangular
    /// duct's sides, else the outside diameter twice.
    pub fn section_m(&self) -> (f64, f64) {
        match self.height_mm {
            Some(h) => (self.nominal_mm / 1000.0, h / 1000.0),
            None => (self.outer_mm / 1000.0, self.outer_mm / 1000.0),
        }
    }

    /// Fall along it, % (positive: the end is lower).
    pub fn fall_pct(&self) -> f64 {
        let run = (self.end - self.start).truncate().length();
        if run < 1e-9 {
            0.0
        } else {
            (self.start.z - self.end.z) / run * 100.0
        }
    }

    pub fn validate(&self) -> Result<(), String> {
        if !self.start.is_finite() || !self.end.is_finite() {
            return Err("a pipe's ends must be finite".into());
        }
        if self.length() < 1e-4 {
            return Err("a pipe needs two different ends".into());
        }
        if !(self.outer_mm > 0.0 && self.inner_mm > 0.0 && self.inner_mm <= self.outer_mm) {
            return Err("a pipe needs an inner diameter within its outer".into());
        }
        if !(self.nominal_mm.is_finite() && self.nominal_mm > 0.0) {
            return Err("a pipe needs a size".into());
        }
        if self.height_mm.is_some_and(|h| !(h.is_finite() && h > 0.0)) {
            return Err("a duct's height must be positive".into());
        }
        if !(self.insulation_mm.is_finite() && self.insulation_mm >= 0.0) {
            return Err("insulation must not be negative".into());
        }
        Ok(())
    }
}

/// The thicknesses insulation comes in, mm.
pub const INSULATION_CHOICES: [f64; 13] = [
    0.0, 6.0, 9.0, 13.0, 19.0, 20.0, 25.0, 30.0, 40.0, 50.0, 60.0, 80.0, 100.0,
];

/// The least heat insulation of a heating or hot water pipe of
/// `inner_mm` inside, mm, at λ = 0,035 W/(m·K) at 0 °C (vyhláška MH SR
/// č. 14/2016 Z. z., príloha č. 1): up to 22 mm 20 mm, to 35 mm 30 mm,
/// to 100 mm as thick as the pipe is inside, above it 100 mm. Other
/// insulation than λ 0,035 is reckoned by its príloha č. 2
/// (`creabim_services::pipeinsul`).
pub fn heat_insulation_mm(inner_mm: f64) -> f64 {
    if inner_mm <= 22.0 {
        20.0
    } else if inner_mm <= 35.0 {
        30.0
    } else if inner_mm <= 100.0 {
        inner_mm
    } else {
        100.0
    }
}

/// The insulation a pipe of `outer_mm` (`inner_mm` inside, 0 when not
/// known) of a system wants, mm (PilonDesigner's `defaultInsulMm`): heat
/// insulation on hot water, circulation and heating
/// ([`heat_insulation_mm`]); against condensation on cold water (9 mm) and cooling (13,
/// from 42 mm 19); none on underfloor heating pipe, drainage, gas, flue
/// and air.
pub fn default_insulation_mm(
    kind: SystemKind,
    pipe_type: &str,
    outer_mm: f64,
    inner_mm: f64,
) -> f64 {
    // a loop's pipe; the water service pipe laid in the ground (its type
    // in the ground, George 2026-12-03: 55 m of PE 100 got insulation)
    if pipe_type == "HERZFH" || pipe_type == "PEX" || pipe_type == "PE100V" {
        return 0.0;
    }
    match kind {
        SystemKind::HotWater
        | SystemKind::Circulation
        | SystemKind::HeatingSupply
        | SystemKind::HeatingReturn => {
            heat_insulation_mm(if inner_mm > 0.0 { inner_mm } else { outer_mm })
        }
        SystemKind::ColdWater => 9.0,
        SystemKind::CoolingSupply | SystemKind::CoolingReturn => {
            if outer_mm >= 42.0 {
                19.0
            } else {
                13.0
            }
        }
        // the split set's gas pipe, the thicker (Midea, [`refrigerant_insulation_mm`])
        SystemKind::Refrigerant => refrigerant_insulation_mm(outer_mm),
        _ => 0.0,
    }
}

/// The least insulation of a split heat pump's copper refrigerant pipe of
/// `outer_mm`, mm, as Midea's "M-thermal Split Outdoor Unit Installation
/// and Owner's Manual" (MHA-V4…10W/D2N8), 7.3, prints it: "When the
/// external diameter of copper pipe ≤ Φ12.7mm, the thickness of the
/// insulating layer at least more than 15mm; when … ≥ Φ15.9mm, … at
/// least more than 20mm", closed cell foamed, fire-retardant B1, heat
/// resistance over 120 °C. Between them the manual says nothing: the
/// thicker.
pub fn refrigerant_insulation_mm(outer_mm: f64) -> f64 {
    if outer_mm <= 12.7 {
        15.0
    } else {
        20.0
    }
}

/// What insulation is for: keeping heat, or condensation off.
pub fn insulation_purpose(kind: SystemKind) -> &'static str {
    match kind {
        SystemKind::ColdWater | SystemKind::CoolingSupply | SystemKind::CoolingReturn => {
            "against condensation"
        }
        _ => "heat",
    }
}

/// Which pipes a valve or accessory goes on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ValveMedium {
    Water,
    Heating,
    Cooling,
    Fire,
    Gas,
    MedGas,
    Drain,
    Air,
}

impl ValveMedium {
    /// The medium of a system's pipes.
    pub fn of(kind: SystemKind) -> Option<ValveMedium> {
        Some(match kind {
            SystemKind::ColdWater | SystemKind::HotWater | SystemKind::Circulation => {
                ValveMedium::Water
            }
            SystemKind::Sanitary | SystemKind::Storm => ValveMedium::Drain,
            SystemKind::FireWater => ValveMedium::Fire,
            SystemKind::Gas => ValveMedium::Gas,
            SystemKind::HeatingSupply | SystemKind::HeatingReturn => ValveMedium::Heating,
            SystemKind::CoolingSupply | SystemKind::CoolingReturn => ValveMedium::Cooling,
            SystemKind::MedGas => ValveMedium::MedGas,
            SystemKind::AirSupply | SystemKind::AirExhaust => ValveMedium::Air,
            SystemKind::Flue | SystemKind::Refrigerant | SystemKind::Other => return None,
        })
    }
}

/// A kind of valve or pipe accessory (PilonDesigner's `VALVE_KINDS`, the
/// accessory roles of the Pilon Hydraulika core).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ValveKind {
    /// Its code, as files keep it ("uzaver", "cistiaci"...).
    pub code: &'static str,
    /// Its name, in Slovak.
    pub name: &'static str,
    /// Local loss coefficient ζ.
    pub zeta: Option<f64>,
    /// A fixed pressure loss, kPa (a water meter, a pressure reducer).
    pub dp_kpa: Option<f64>,
    pub media: &'static [ValveMedium],
    /// IFC 4 entity and predefined type.
    pub ifc: (&'static str, &'static str),
    /// The standards it is designed to.
    pub norm: &'static str,
    /// The end of a run (a gas appliance, a medical gas outlet).
    pub terminal: bool,
    /// Without effect on the hydraulic calculation (a vent cap, a
    /// cleanout).
    pub nocalc: bool,
}

const fn vk(
    code: &'static str,
    name: &'static str,
    zeta: Option<f64>,
    dp_kpa: Option<f64>,
    media: &'static [ValveMedium],
    ifc: (&'static str, &'static str),
    norm: &'static str,
) -> ValveKind {
    ValveKind {
        code,
        name,
        zeta,
        dp_kpa,
        media,
        ifc,
        norm,
        terminal: false,
        nocalc: false,
    }
}

const fn terminal(k: ValveKind) -> ValveKind {
    ValveKind {
        terminal: true,
        ..k
    }
}

const fn nocalc(k: ValveKind) -> ValveKind {
    ValveKind { nocalc: true, ..k }
}

use ValveMedium as M;

/// The valves and accessories, in PilonDesigner's order.
pub const VALVE_KINDS: &[ValveKind] = &[
    vk(
        "uzaver",
        "Guľový uzáver",
        Some(0.3),
        None,
        &[M::Water, M::Heating, M::Cooling, M::Fire, M::MedGas],
        ("IfcValve", "ISOLATING"),
        "STN EN 13828",
    ),
    vk(
        "rohovy",
        "Rohový ventil (pripojenie predmetu)",
        Some(3.0),
        None,
        &[M::Water],
        ("IfcValve", "ISOLATING"),
        "STN EN 806-2, STN EN 200",
    ),
    vk(
        "spatna",
        "Spätná klapka",
        Some(3.0),
        None,
        &[M::Water, M::Heating, M::Cooling, M::Fire],
        ("IfcValve", "CHECK"),
        "STN EN 13959",
    ),
    vk(
        "filter",
        "Filter (lapač nečistôt)",
        Some(3.0),
        None,
        &[M::Water, M::Heating, M::Cooling, M::Gas],
        ("IfcFilter", "STRAINER"),
        "STN EN 13443-1",
    ),
    vk(
        "redukcny",
        "Redukčný ventil tlaku",
        None,
        Some(0.0),
        &[M::Water, M::Fire],
        ("IfcValve", "PRESSUREREDUCING"),
        "STN EN 1567",
    ),
    vk(
        "vyvazovaci",
        "Vyvažovací / cirkulačný ventil",
        Some(2.0),
        None,
        &[M::Water, M::Heating, M::Cooling],
        ("IfcValve", "REGULATING"),
        "",
    ),
    // a circulating pump: the hot water's circulation, heating, a pump
    // group (George 2026-12-04): "Oběhové čerpadlo OČ" of the office's sheet
    // znaceni_armatur.pdf; its head is the calculation's, so it adds no
    // loss to the pipes
    nocalc(vk(
        "cerpadlo",
        "Obehové čerpadlo",
        None,
        None,
        &[M::Water, M::Heating],
        ("IfcPump", "CIRCULATOR"),
        "STN 73 6655, STN EN 806-2",
    )),
    vk(
        "termostaticky",
        "Termostatický ventil (vykurovacie teleso)",
        Some(8.0),
        None,
        &[M::Heating],
        ("IfcValve", "REGULATING"),
        "STN EN 215",
    ),
    vk(
        "spiatocka",
        "Ventil do spiatočky (regulačné šróbenie)",
        Some(2.0),
        None,
        &[M::Heating],
        ("IfcValve", "ISOLATING"),
        "STN EN 215",
    ),
    vk(
        "rtd",
        "Regulátor tlakovej diferencie",
        Some(0.0),
        None,
        &[M::Heating, M::Cooling],
        ("IfcValve", "REGULATING"),
        "",
    ),
    vk(
        "odvzdusnenie",
        "Automatický odvzdušňovací ventil (horný bod trasy)",
        None,
        None,
        &[M::Water, M::Heating, M::Cooling, M::Fire],
        ("IfcValve", "AIRRELEASE"),
        "STN EN 12828, STN EN 806-2",
    ),
    vk(
        "vypustenie",
        "Vypúšťací ventil (dolný bod trasy)",
        None,
        None,
        &[M::Water, M::Heating, M::Cooling, M::Fire],
        ("IfcValve", "DRAWOFFCOCK"),
        "STN EN 12828, STN EN 806-2",
    ),
    vk(
        "vodomer",
        "Vodomer",
        None,
        Some(20.0),
        &[M::Water],
        ("IfcFlowMeter", "WATERMETER"),
        "STN EN ISO 4064",
    ),
    vk(
        "kohut",
        "Plynový guľový kohút",
        Some(0.3),
        None,
        &[M::Gas],
        ("IfcValve", "GASCOCK"),
        "STN EN 331",
    ),
    vk(
        "hup",
        "Skrinka HUP (hlavný uzáver plynu)",
        Some(0.0),
        None,
        &[M::Gas],
        ("IfcValve", "ISOLATING"),
        "TPP 609 01, STN EN 1775",
    ),
    vk(
        "plynomer",
        "Plynomer",
        Some(0.0),
        None,
        &[M::Gas],
        ("IfcFlowMeter", "GASMETER"),
        "STN EN 1359",
    ),
    vk(
        "regulator",
        "Regulátor tlaku plynu",
        Some(0.0),
        None,
        &[M::Gas],
        ("IfcValve", "PRESSUREREDUCING"),
        "STN EN 88-1",
    ),
    vk(
        "tap",
        "Termický uzáver (TAP)",
        Some(1.0),
        None,
        &[M::Gas],
        ("IfcValve", "SAFETYCUTOFF"),
        "TPP 704 01",
    ),
    vk(
        "krabica",
        "Uzáverová (ventilová) skrinka",
        Some(3.0),
        None,
        &[M::MedGas],
        ("IfcValve", "ISOLATING"),
        "STN EN ISO 7396-1",
    ),
    nocalc(vk(
        "chranicka",
        "Chránička / ochranná rúrka prestupu",
        None,
        None,
        &[M::Gas],
        ("IfcPipeFitting", "USERDEFINED"),
        "TPH 03 2012 F.4.1, F.7.4, F.7.5",
    )),
    nocalc(vk(
        "ppUtesnenie",
        "Protipožiarne utesnenie prestupu",
        None,
        None,
        &[M::Gas],
        ("IfcPipeFitting", "USERDEFINED"),
        "TPH 03 2012 F.4.3, F.7.6",
    )),
    terminal(vk(
        "spotrebic",
        "Plynový spotrebič",
        None,
        None,
        &[M::Gas],
        ("IfcBurner", "NOTDEFINED"),
        "TPP 704 01",
    )),
    nocalc(vk(
        "hlavica",
        "Odvetrávacia hlavica",
        None,
        None,
        &[M::Drain],
        ("IfcPipeFitting", "USERDEFINED"),
        "STN EN 12056-2, STN 75 6760",
    )),
    // an air admittance valve at the top of a stack or a branch vented
    // inside (George 2026-12-09)
    nocalc(vk(
        "privzdus",
        "Privzdušňovací ventil",
        None,
        None,
        &[M::Drain],
        ("IfcValve", "AIRRELEASE"),
        "STN EN 12380, STN EN 12056-2",
    )),
    // a condensate trap, siphon or drip funnel of a boiler, an air
    // conditioner or a heat pump (George 2026-12-09: "odvody z
    // kondenzov")
    nocalc(vk(
        "kondenzat",
        "Odvod kondenzátu (sifón, lievik)",
        None,
        None,
        &[M::Drain],
        ("IfcWasteTerminal", "WASTETRAP"),
        "STN EN 12056-1, STN EN 1451",
    )),
    // a rainwater downpipe's debris trap with its basket and water seal
    // at the foot of a downpipe (HL660/2, George's HL catalogue
    // 2026-12-10)
    nocalc(vk(
        "lapac",
        "Lapač strešných splavenín",
        None,
        None,
        &[M::Drain],
        ("IfcWasteTerminal", "GULLYTRAP"),
        "STN EN 1451-1, STN EN 12056-3",
    )),
    nocalc(vk(
        "cistiaci",
        "Čistiaci kus",
        None,
        None,
        &[M::Drain],
        ("IfcPipeFitting", "USERDEFINED"),
        "STN EN 12056-2, STN 75 6760",
    )),
    terminal(vk(
        "vpust",
        "Strešná vpusť / zvod zo žľabu",
        None,
        None,
        &[M::Drain],
        ("IfcWasteTerminal", "ROOFDRAIN"),
        "STN EN 1253, STN EN 12056-3",
    )),
    terminal(vk(
        "hydrant",
        "Hydrant (hadicové zariadenie)",
        None,
        None,
        &[M::Fire],
        ("IfcFireSuppressionTerminal", "FIREHYDRANT"),
        "STN EN 671-1, STN EN 671-2, STN 92 0400",
    )),
    terminal(vk(
        "vyustP",
        "Prívodná vyústka / tanierový ventil",
        None,
        None,
        &[M::Air],
        ("IfcAirTerminal", "DIFFUSER"),
        "STN EN 12238, STN EN 16798-3",
    )),
    terminal(vk(
        "vyustO",
        "Odvodný tanierový ventil / mriežka",
        None,
        None,
        &[M::Air],
        ("IfcAirTerminal", "GRILLE"),
        "STN EN 12238, STN EN 16798-3",
    )),
    vk(
        "klapkaReg",
        "Regulačná klapka",
        None,
        None,
        &[M::Air],
        ("IfcDamper", "CONTROLDAMPER"),
        "STN EN 1751",
    ),
    vk(
        "klapkaPoz",
        "Protipožiarna klapka",
        None,
        None,
        &[M::Air],
        ("IfcDamper", "FIREDAMPER"),
        "STN EN 15650, STN 73 0872",
    ),
    vk(
        "tlmic",
        "Tlmič hluku",
        None,
        None,
        &[M::Air],
        ("IfcDuctSilencer", "NOTDEFINED"),
        "STN EN ISO 7235",
    ),
    vk(
        "filterVzt",
        "Filter vzduchu",
        None,
        None,
        &[M::Air],
        ("IfcFilter", "AIRPARTICLEFILTER"),
        "STN EN ISO 16890",
    ),
    vk(
        "ventilator",
        "Ventilátor (potrubný / stropný)",
        None,
        None,
        &[M::Air],
        ("IfcFan", "NOTDEFINED"),
        "STN EN 13141-4, STN EN ISO 5801",
    ),
    vk(
        "vyfukVzt",
        "Výfuková hlavica (strecha / fasáda)",
        None,
        None,
        &[M::Air],
        ("IfcAirTerminal", "NOTDEFINED"),
        "STN EN 16798-3",
    ),
    terminal(vk(
        "vyvod",
        "Vývod med. plynu (koncová jednotka)",
        None,
        None,
        &[M::MedGas],
        ("IfcMedicalDevice", "NOTDEFINED"),
        "STN EN ISO 9170-1",
    )),
];

/// A valve kind by its code.
pub fn valve_kind(code: &str) -> Option<&'static ValveKind> {
    VALVE_KINDS.iter().find(|k| k.code == code)
}

/// The valves that go on a system's pipes; the first is the usual one.
pub fn valves_for(kind: SystemKind) -> Vec<&'static ValveKind> {
    let Some(m) = ValveMedium::of(kind) else {
        return vec![];
    };
    VALVE_KINDS
        .iter()
        .filter(|k| k.media.contains(&m))
        .collect()
}

/// A valve or accessory on a pipe: it sits at `t` along it (0 its start,
/// 1 its end) and moves with it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Valve {
    pub pipe: ElementId,
    pub t: f64,
    /// Its kind's code (see [`VALVE_KINDS`]).
    pub kind: String,
    /// A roof drain's or a downpipe's catchment, m²; none takes the roof
    /// over it, shared among the drains on it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub area_m2: Option<f64>,
    /// Its runoff coefficient C; none takes it from the roof's pitch.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub coef: Option<f64>,
    /// A hydrant's kind (see [`HYDRANTS`]); none is a D25 hose reel.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hydrant: Option<String>,
    /// A hydrant's flow, l/min, where it is not its kind's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub flow_lmin: Option<f64>,
    /// An air terminal's flow, m³/h; none shares its room's need with
    /// the room's other terminals.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub flow_m3h: Option<f64>,
    /// A gas appliance's heat input, kW; none takes it from its name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub power_kw: Option<f64>,
    /// A gas appliance's group for diversity (TPG 704 01): 1 cooking (k1),
    /// 2 water heaters and local heaters (whole), 3 heating boilers (k3),
    /// 4 industrial (whole); none takes it from its name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gas_cat: Option<u8>,
    /// The maker's product it is (a HERZ id, "HZ-TS98V"); none takes the
    /// maker's default on the maker's pipes, "" a generic valve.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub product: Option<String>,
    /// Its presetting, as the maker numbers it ("3,5").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preset: Option<String>,
    /// Where its position mark was dragged to in a services plan, from
    /// the valve (m); none: up and to the right of it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mark: Option<glam::DVec2>,
    /// An air terminal held under the ceiling (or the suspended ceiling)
    /// over it: its duct rises or drops to the ceiling's underside and
    /// follows it, while the run goes at its own height (George
    /// 2026-11-25); see [`settle_under_ceiling`].
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub under_ceiling: bool,
    /// The water runs through it from its pipe's end to its start (a
    /// pump's arrow).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub flow_back: bool,
    /// A pump's head at its duty point, m (its flow in `flow_m3h`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub head_m: Option<f64>,
}

/// A hose system of a fire main (STN EN 671-1, STN EN 671-2, STN 92 0400).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hydrant {
    pub code: &'static str,
    /// Its name, in Slovak.
    pub name: &'static str,
    /// Its flow, l/s.
    pub q_ls: f64,
    /// The pressure it needs at the nozzle, kPa.
    pub p_kpa: f64,
    /// The smallest pipe it joins, DN.
    pub min_dn: f64,
}

pub const HYDRANTS: [Hydrant; 3] = [
    Hydrant {
        code: "D19",
        name: "Hadicový navijak D19",
        q_ls: 0.3,
        p_kpa: 200.0,
        min_dn: 25.0,
    },
    Hydrant {
        code: "D25",
        name: "Hadicový navijak D25",
        q_ls: 1.0,
        p_kpa: 200.0,
        min_dn: 25.0,
    },
    Hydrant {
        code: "C52",
        name: "Hydrant s plochou hadicou C52",
        q_ls: 3.3,
        p_kpa: 200.0,
        min_dn: 50.0,
    },
];

impl Valve {
    pub fn new(pipe: ElementId, t: f64, kind: &str) -> Self {
        Self {
            pipe,
            t,
            kind: kind.into(),
            area_m2: None,
            coef: None,
            hydrant: None,
            flow_lmin: None,
            flow_m3h: None,
            power_kw: None,
            gas_cat: None,
            product: None,
            preset: None,
            mark: None,
            under_ceiling: false,
            flow_back: false,
            head_m: None,
        }
    }

    /// A supply diffuser or an exhaust grille.
    pub fn is_air_terminal(&self) -> bool {
        matches!(self.kind.as_str(), "vyustP" | "vyustO")
    }

    /// The hose system a hydrant is.
    pub fn hydrant_def(&self) -> &'static Hydrant {
        HYDRANTS
            .iter()
            .find(|h| Some(h.code) == self.hydrant.as_deref())
            .unwrap_or(&HYDRANTS[1])
    }

    pub fn kind_def(&self) -> Option<&'static ValveKind> {
        valve_kind(&self.kind)
    }

    /// Its host pipe.
    pub fn host<'a>(&self, model: &'a crate::Model) -> Option<&'a Pipe> {
        match model.get(self.pipe).map(|e| &e.kind) {
            Some(crate::ElementKind::Pipe(p)) => Some(p),
            _ => None,
        }
    }

    /// Where it is on its pipe, level-relative as the pipe's ends.
    pub fn at(&self, pipe: &Pipe) -> DVec3 {
        pipe.start.lerp(pipe.end, self.t)
    }

    pub fn validate(&self) -> Result<(), String> {
        if !(self.t.is_finite() && (0.0..=1.0).contains(&self.t)) {
            return Err("a valve sits on its pipe, between its ends".into());
        }
        if self.kind.is_empty() {
            return Err("a valve needs a kind".into());
        }
        Ok(())
    }
}

/// The air terminals held under the ceiling put there: the duct a
/// terminal sits on, when it rises or drops to it, has that end at the
/// underside of the ceiling (the suspended ceiling, else the slab) over
/// it; a terminal at the end of a level run gets a riser of its own up
/// or down to the ceiling and moves onto its top. None when all are
/// there already.
pub fn settle_under_ceiling(model: &crate::Model) -> Option<crate::Transaction> {
    use crate::{Element, ElementKind};
    let mut tx = crate::Transaction::new("Terminals under the ceiling");
    for e in model.iter() {
        let ElementKind::Valve(v) = &e.kind else {
            continue;
        };
        if !v.under_ceiling {
            continue;
        }
        let Some(pe) = model.get(v.pipe) else {
            continue;
        };
        let ElementKind::Pipe(p) = &pe.kind else {
            continue;
        };
        let at_end = v.t >= 0.5;
        let end = if at_end { p.end } else { p.start };
        let floor = model.level(p.level).map_or(0.0, |l| l.elevation);
        let z = crate::objects::ceiling_at(model, p.level, end.truncate()) - floor;
        if p.is_vertical() {
            if (end.z - z).abs() < 1e-3 && (v.t - if at_end { 1.0 } else { 0.0 }).abs() < 1e-9 {
                continue;
            }
            let mut after = pe.clone();
            if let ElementKind::Pipe(q) = &mut after.kind {
                if at_end {
                    q.end.z = z;
                } else {
                    q.start.z = z;
                }
            }
            tx = tx.replace(pe.clone(), after);
            if (v.t - if at_end { 1.0 } else { 0.0 }).abs() > 1e-9 {
                let mut moved = e.clone();
                if let ElementKind::Valve(w) = &mut moved.kind {
                    w.t = if at_end { 1.0 } else { 0.0 };
                }
                tx = tx.replace(e.clone(), moved);
            }
        } else {
            if (end.z - z).abs() < 1e-3 {
                continue;
            }
            // the level run stays: a riser of its own to the ceiling
            let mut riser = p.clone();
            riser.start = end;
            riser.end = DVec3::new(end.x, end.y, z);
            riser.mark = None;
            let r = Element::new(pe.name.clone(), ElementKind::Pipe(riser));
            let mut moved = e.clone();
            if let ElementKind::Valve(w) = &mut moved.kind {
                w.pipe = r.id;
                w.t = 1.0;
            }
            tx = tx.insert(r).replace(e.clone(), moved);
        }
    }
    (!tx.ops.is_empty()).then_some(tx)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pipe_takes_its_systems_insulation_unless_one_is_typed() {
        assert_eq!(heat_insulation_mm(16.0), 20.0);
        assert_eq!(heat_insulation_mm(32.0), 30.0);
        assert_eq!(heat_insulation_mm(54.0), 54.0);
        assert_eq!(heat_insulation_mm(160.0), 100.0);
        assert_eq!(
            default_insulation_mm(SystemKind::ColdWater, "Cu", 22.0, 0.0),
            9.0
        );
        assert_eq!(
            default_insulation_mm(SystemKind::CoolingSupply, "Cu", 42.0, 0.0),
            19.0
        );
        assert_eq!(
            default_insulation_mm(SystemKind::Sanitary, "PPHT", 110.0, 0.0),
            0.0
        );
        assert_eq!(
            default_insulation_mm(SystemKind::HeatingSupply, "HERZFH", 16.0, 0.0),
            0.0
        );
    }

    fn pipe(a: DVec3, b: DVec3) -> Pipe {
        Pipe {
            level: ElementId::new(),
            system: "K".into(),
            start: a,
            end: b,
            pipe_type: "PPHT".into(),
            nominal_mm: 100.0,
            outer_mm: 110.0,
            inner_mm: 104.6,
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
    fn a_terminal_under_the_ceiling_gets_its_riser_and_follows_the_ceiling() {
        use crate::{Ceiling, Element, ElementKind, Level, Model, Transaction};
        let mut m = Model::new();
        let lv = Element::new(
            "1. NP",
            ElementKind::Level(Level {
                elevation: 0.0,
                height: 3.0,
            }),
        );
        let l = lv.id;
        let mut p = pipe(DVec3::new(0.0, 0.0, 2.7), DVec3::new(2.0, 0.0, 2.7));
        p.level = l;
        p.system = "VZP".into();
        let duct = Element::new("d", ElementKind::Pipe(p));
        let mut v = Valve::new(duct.id, 1.0, "vyustP");
        v.under_ceiling = true;
        let valve = Element::new("v", ElementKind::Valve(v));
        let vid = valve.id;
        Transaction::new("t")
            .insert(lv)
            .insert(duct)
            .insert(valve)
            .apply(&mut m)
            .unwrap();
        let riser_of = |m: &Model| {
            let Some(ElementKind::Valve(v)) = m.get(vid).map(|e| &e.kind) else {
                panic!()
            };
            let Some(ElementKind::Pipe(r)) = m.get(v.pipe).map(|e| &e.kind) else {
                panic!()
            };
            (r.clone(), v.t)
        };
        // no ceiling drawn: the level's top, 3.0 m
        settle_under_ceiling(&m).unwrap().apply(&mut m).unwrap();
        let (r, t) = riser_of(&m);
        assert_eq!(
            (r.start, r.end, t),
            (DVec3::new(2.0, 0.0, 2.7), DVec3::new(2.0, 0.0, 3.0), 1.0)
        );
        assert!(settle_under_ceiling(&m).is_none());
        // a suspended ceiling at 2.4 m: the terminal drops to it
        Transaction::new("c")
            .insert(Element::new(
                "c",
                ElementKind::Ceiling(Ceiling {
                    level: l,
                    boundary: vec![
                        glam::DVec2::new(-5.0, -5.0),
                        glam::DVec2::new(5.0, -5.0),
                        glam::DVec2::new(5.0, 5.0),
                        glam::DVec2::new(-5.0, 5.0),
                    ],
                    room: None,
                    height: 2.4,
                    thickness: 0.1,
                    material: None,
                    grid: 0.0,
                    assembly: None,
                    roof_space: None,
                }),
            ))
            .apply(&mut m)
            .unwrap();
        settle_under_ceiling(&m).unwrap().apply(&mut m).unwrap();
        let (r, _) = riser_of(&m);
        assert!((r.end.z - 2.4).abs() < 1e-9, "{}", r.end.z);
        assert_eq!(r.start.z, 2.7);
    }

    #[test]
    fn systems_are_pilon_designers() {
        // PilonDesigner's 21 and the split heat pump's refrigerant set
        assert_eq!(SYSTEMS.len(), 22);
        let k = system("K").unwrap();
        assert!(k.kind.is_gravity() && k.slope_pct == 2.0 && k.pipe_type == "WSI");
        assert!(system("UKS").unwrap().dashed);
        assert!(system("VZP").unwrap().kind.is_air());
        let mut codes: Vec<_> = SYSTEMS.iter().map(|s| s.code).collect();
        codes.sort();
        codes.dedup();
        assert_eq!(codes.len(), SYSTEMS.len());
    }

    #[test]
    fn a_drain_falls_along_its_run() {
        let p = pipe(DVec3::new(0.0, 0.0, -0.2), DVec3::new(5.0, 0.0, -0.3));
        assert!((p.fall_pct() - 2.0).abs() < 1e-9);
        assert!(!p.is_vertical());
        assert_eq!(p.kind(), SystemKind::Sanitary);
        assert!(p.validate().is_ok());
        let riser = pipe(DVec3::ZERO, DVec3::new(0.0, 0.0, 3.0));
        assert!(riser.is_vertical());
        assert!(pipe(DVec3::ZERO, DVec3::ZERO).validate().is_err());
    }

    #[test]
    fn a_pipe_round_trips_through_json() {
        let p = pipe(DVec3::ZERO, DVec3::new(1.0, 2.0, 0.3));
        let j = serde_json::to_string(&p).unwrap();
        assert!(!j.contains("insulation_mm") && !j.contains("height_mm"));
        assert_eq!(serde_json::from_str::<Pipe>(&j).unwrap(), p);
    }

    #[test]
    fn valves_are_pilon_designers_and_ours_and_sit_on_their_pipe() {
        assert_eq!(VALVE_KINDS.len(), 38);
        let mut codes: Vec<_> = VALVE_KINDS.iter().map(|k| k.code).collect();
        codes.sort();
        codes.dedup();
        assert_eq!(codes.len(), VALVE_KINDS.len());
        // each medium is offered its own
        let water: Vec<_> = valves_for(SystemKind::ColdWater)
            .iter()
            .map(|k| k.code)
            .collect();
        assert!(water.contains(&"uzaver") && water.contains(&"vodomer"));
        assert!(!water.contains(&"cistiaci"));
        let drain: Vec<_> = valves_for(SystemKind::Sanitary)
            .iter()
            .map(|k| k.code)
            .collect();
        assert!(drain.contains(&"cistiaci") && drain.contains(&"hlavica"));
        let p = pipe(DVec3::new(0.0, 0.0, 0.3), DVec3::new(4.0, 0.0, 0.3));
        let mut v = Valve::new(ElementId::new(), 0.25, "uzaver");
        assert_eq!(v.at(&p), DVec3::new(1.0, 0.0, 0.3));
        assert!(v.validate().is_ok());
        v.t = 1.2;
        assert!(v.validate().is_err());
    }
}
