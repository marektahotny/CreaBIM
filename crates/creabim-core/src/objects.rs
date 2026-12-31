//! Objects: furniture and fixtures (a washbasin, a kitchen unit, a sofa, a
//! bed) placed in the model from a catalogue.
//!
//! An object type ([`ObjectType`], one of the [`crate::types`] element
//! types) holds the shape, as parts each with its own material, the plan
//! symbol, what it is (its catalogue category and IFC class) and how it is
//! placed. Each placed [`Object`] is an instance of it with its own level,
//! position, height and turn, so editing the type changes every copy.
//!
//! An object's own axes: `x` across its width, `y` from its back (at
//! `y = 0`) towards its front (at `y < 0`), `z` up from the floor. The
//! origin is the middle of the back edge on the floor, so an object goes
//! against a wall by putting its origin on the wall's face.
//!
//! The catalogue lives outside projects as [`CatalogueObject`]s: an object
//! type with its materials by name, so it can be saved to a file and added
//! to any project ([`add_to_model`]), and made from any object type of a
//! project again ([`from_type`]). The starter catalogue is in
//! [`crate::catalogue`].

use crate::types::{ElementType, TypeParams};
use crate::{EditMesh, Element, ElementId, ElementKind, Material, Model, Transaction};
use glam::{DVec2, DVec3};
use serde::{Deserialize, Serialize};

/// Where an object belongs, for browsing the catalogue.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ObjectCategory {
    Bathroom,
    Kitchen,
    Living,
    Dining,
    Bedroom,
    Office,
    /// WC pans, urinals, their flush valves and small hand basins.
    Toilet,
    /// Halls, corridors and entrances: wardrobes, shoe cabinets.
    Hall,
    /// Boiler, heat pump and other technical rooms.
    Utility,
    Laundry,
    /// Storerooms and pantries.
    Storage,
    Garage,
    Children,
    /// Sockets, switches, distribution boards and detectors.
    Electrical,
    /// Ceiling, wall and recessed lights.
    Lighting,
    /// Drains, water heaters and taps (sanitary ware is in Bathroom).
    Plumbing,
    /// Heating, ventilation and air conditioning: radiators, diffusers,
    /// split units and fans.
    Hvac,
    /// Medical supply units: wall rails and ceiling bridges with their
    /// gas outlets.
    Medical,
    /// Hospital equipment: beds, stretchers, imaging, theatre and
    /// sterilisation devices. Not a trade's: every drawing shows it as
    /// furniture, its connections belong to the trades they join.
    Hospital,
    /// Cars, people and other figures that give a drawing its scale.
    Entourage,
    /// What stands on the plot where the networks come in: the water
    /// meter shaft, inspection chambers, the meter pillars, soakaways.
    Site,
    /// Fire protection: portable fire extinguishers, hose reels and wall
    /// hydrants (their fire data in [`ObjectType::fire`]).
    Fire,
    #[default]
    Other,
}

impl ObjectCategory {
    pub const ALL: [ObjectCategory; 23] = [
        ObjectCategory::Bathroom,
        ObjectCategory::Kitchen,
        ObjectCategory::Living,
        ObjectCategory::Dining,
        ObjectCategory::Bedroom,
        ObjectCategory::Office,
        ObjectCategory::Toilet,
        ObjectCategory::Hall,
        ObjectCategory::Utility,
        ObjectCategory::Laundry,
        ObjectCategory::Storage,
        ObjectCategory::Garage,
        ObjectCategory::Children,
        ObjectCategory::Electrical,
        ObjectCategory::Lighting,
        ObjectCategory::Plumbing,
        ObjectCategory::Hvac,
        ObjectCategory::Medical,
        ObjectCategory::Hospital,
        ObjectCategory::Entourage,
        ObjectCategory::Site,
        ObjectCategory::Fire,
        ObjectCategory::Other,
    ];

    pub fn label(self) -> &'static str {
        match self {
            ObjectCategory::Bathroom => "Bathroom",
            ObjectCategory::Kitchen => "Kitchen",
            ObjectCategory::Living => "Living",
            ObjectCategory::Dining => "Dining",
            ObjectCategory::Bedroom => "Bedroom",
            ObjectCategory::Office => "Office",
            ObjectCategory::Toilet => "WC",
            ObjectCategory::Hall => "Hall and corridor",
            ObjectCategory::Utility => "Technical room",
            ObjectCategory::Laundry => "Laundry",
            ObjectCategory::Storage => "Storeroom",
            ObjectCategory::Garage => "Garage",
            ObjectCategory::Children => "Children's room",
            ObjectCategory::Electrical => "Electrical",
            ObjectCategory::Lighting => "Lighting",
            ObjectCategory::Plumbing => "Plumbing",
            ObjectCategory::Hvac => "Heating and ventilation",
            ObjectCategory::Medical => "Medical gases",
            ObjectCategory::Hospital => "Hospital equipment",
            ObjectCategory::Entourage => "Entourage",
            ObjectCategory::Site => "Site and connections",
            ObjectCategory::Fire => "Fire protection",
            ObjectCategory::Other => "Other",
        }
    }

    /// Building services (electrical, lighting, plumbing, heating and
    /// ventilation): drawn as their plan symbols whatever their height.
    pub fn is_services(self) -> bool {
        matches!(
            self,
            ObjectCategory::Electrical
                | ObjectCategory::Lighting
                | ObjectCategory::Plumbing
                | ObjectCategory::Hvac
                | ObjectCategory::Medical
                | ObjectCategory::Site
                | ObjectCategory::Fire
        )
    }

    /// The letter its types' marks start with: E01 for a socket, L01 for
    /// a light, F01 for a sofa (see [`crate::marks::object_marks`]).
    pub fn mark_prefix(self) -> &'static str {
        match self {
            ObjectCategory::Bathroom | ObjectCategory::Toilet => "S",
            ObjectCategory::Kitchen => "K",
            ObjectCategory::Electrical => "E",
            ObjectCategory::Lighting => "L",
            ObjectCategory::Plumbing => "P",
            ObjectCategory::Hvac => "M",
            ObjectCategory::Medical => "G",
            ObjectCategory::Hospital => "N",
            ObjectCategory::Site => "X",
            ObjectCategory::Fire => "PO",
            _ => "F",
        }
    }

    /// Whether the catalogue opened at this category lists `other` too:
    /// a bathroom has its WC as well, so Bathroom (the sanitary fixtures)
    /// shows the WC category's pans and urinals.
    pub fn includes(self, other: ObjectCategory) -> bool {
        self == other || (self == ObjectCategory::Bathroom && other == ObjectCategory::Toilet)
    }

    pub fn from_label(s: &str) -> ObjectCategory {
        ObjectCategory::ALL
            .into_iter()
            .find(|c| c.label().eq_ignore_ascii_case(s.trim()))
            .unwrap_or_default()
    }
}

/// The IFC classes an object can be, each with its predefined types:
/// (occurrence class, type class, predefined types). `USERDEFINED` takes
/// its name from the object type.
pub const IFC_CLASSES: &[(&str, &str, &[&str])] = &[
    (
        "IfcFurniture",
        "IfcFurnitureType",
        &[
            "CHAIR",
            "TABLE",
            "DESK",
            "BED",
            "FILECABINET",
            "SHELF",
            "SOFA",
            "TECHNICALCABINET",
            "USERDEFINED",
            "NOTDEFINED",
        ],
    ),
    (
        "IfcSanitaryTerminal",
        "IfcSanitaryTerminalType",
        &[
            "BATH",
            "BIDET",
            "CISTERN",
            "SHOWER",
            "SINK",
            "SANITARYFOUNTAIN",
            "TOILETPAN",
            "URINAL",
            "WASHHANDBASIN",
            "WCSEAT",
            "USERDEFINED",
            "NOTDEFINED",
        ],
    ),
    (
        "IfcElectricAppliance",
        "IfcElectricApplianceType",
        &[
            "DISHWASHER",
            "ELECTRICCOOKER",
            "FREESTANDINGELECTRICHEATER",
            "FREESTANDINGFAN",
            "FREESTANDINGWATERHEATER",
            "FREESTANDINGWATERCOOLER",
            "FREEZER",
            "FRIDGE_FREEZER",
            "HANDDRYER",
            "KITCHENMACHINE",
            "MICROWAVE",
            "PHOTOCOPIER",
            "REFRIGERATOR",
            "TUMBLEDRYER",
            "VENDINGMACHINE",
            "WASHINGMACHINE",
            "USERDEFINED",
            "NOTDEFINED",
        ],
    ),
    (
        "IfcAudioVisualAppliance",
        "IfcAudioVisualApplianceType",
        &[
            "AMPLIFIER",
            "CAMERA",
            "DISPLAY",
            "MICROPHONE",
            "PLAYER",
            "PROJECTOR",
            "RECEIVER",
            "SPEAKER",
            "SWITCHER",
            "TELEPHONE",
            "TUNER",
            "USERDEFINED",
            "NOTDEFINED",
        ],
    ),
    (
        "IfcSystemFurnitureElement",
        "IfcSystemFurnitureElementType",
        &[
            "PANEL",
            "WORKSURFACE",
            "SUBRACK",
            "USERDEFINED",
            "NOTDEFINED",
        ],
    ),
    (
        "IfcOutlet",
        "IfcOutletType",
        &[
            "AUDIOVISUALOUTLET",
            "COMMUNICATIONSOUTLET",
            "POWEROUTLET",
            "DATAOUTLET",
            "TELEPHONEOUTLET",
            "USERDEFINED",
            "NOTDEFINED",
        ],
    ),
    (
        "IfcSwitchingDevice",
        "IfcSwitchingDeviceType",
        &[
            "CONTACTOR",
            "DIMMERSWITCH",
            "EMERGENCYSTOP",
            "KEYPAD",
            "MOMENTARYSWITCH",
            "SELECTORSWITCH",
            "STARTER",
            "SWITCHDISCONNECTOR",
            "TOGGLESWITCH",
            "USERDEFINED",
            "NOTDEFINED",
        ],
    ),
    (
        "IfcLightFixture",
        "IfcLightFixtureType",
        &[
            "POINTSOURCE",
            "DIRECTIONSOURCE",
            "SECURITYLIGHTING",
            "USERDEFINED",
            "NOTDEFINED",
        ],
    ),
    (
        "IfcDistributionChamberElement",
        "IfcDistributionChamberElementType",
        &[
            "FORMEDDUCT",
            "INSPECTIONCHAMBER",
            "INSPECTIONPIT",
            "MANHOLE",
            "METERCHAMBER",
            "SUMP",
            "TRENCH",
            "VALVECHAMBER",
            "USERDEFINED",
            "NOTDEFINED",
        ],
    ),
    (
        "IfcColumn",
        "IfcColumnType",
        &["COLUMN", "PILASTER", "USERDEFINED", "NOTDEFINED"],
    ),
    (
        "IfcFlowMeter",
        "IfcFlowMeterType",
        &[
            "ENERGYMETER",
            "GASMETER",
            "OILMETER",
            "WATERMETER",
            "USERDEFINED",
            "NOTDEFINED",
        ],
    ),
    (
        "IfcElectricDistributionBoard",
        "IfcElectricDistributionBoardType",
        &[
            "CONSUMERUNIT",
            "DISTRIBUTIONBOARD",
            "MOTORCONTROLCENTRE",
            "SWITCHBOARD",
            "USERDEFINED",
            "NOTDEFINED",
        ],
    ),
    // the main earthing terminal's bonding bar
    (
        "IfcCableFitting",
        "IfcCableFittingType",
        &[
            "CONNECTOR",
            "ENTRY",
            "EXIT",
            "JUNCTION",
            "TRANSITION",
            "USERDEFINED",
            "NOTDEFINED",
        ],
    ),
    (
        "IfcSensor",
        "IfcSensorType",
        &[
            "CO2SENSOR",
            "CONDUCTANCESENSOR",
            "CONTACTSENSOR",
            "FIRESENSOR",
            "FLOWSENSOR",
            "FROSTSENSOR",
            "GASSENSOR",
            "HEATSENSOR",
            "HUMIDITYSENSOR",
            "IDENTIFIERSENSOR",
            "IONCONCENTRATIONSENSOR",
            "LEVELSENSOR",
            "LIGHTSENSOR",
            "MOISTURESENSOR",
            "MOVEMENTSENSOR",
            "PHSENSOR",
            "PRESSURESENSOR",
            "RADIATIONSENSOR",
            "RADIOACTIVITYSENSOR",
            "SMOKESENSOR",
            "SOUNDSENSOR",
            "TEMPERATURESENSOR",
            "WINDSENSOR",
            "USERDEFINED",
            "NOTDEFINED",
        ],
    ),
    (
        "IfcAlarm",
        "IfcAlarmType",
        &[
            "BELL",
            "BREAKGLASSBUTTON",
            "LIGHT",
            "MANUALPULLBOX",
            "SIREN",
            "WHISTLE",
            "USERDEFINED",
            "NOTDEFINED",
        ],
    ),
    (
        "IfcWasteTerminal",
        "IfcWasteTerminalType",
        &[
            "FLOORTRAP",
            "FLOORWASTE",
            "GULLYSUMP",
            "GULLYTRAP",
            "ROOFDRAIN",
            "WASTEDISPOSALUNIT",
            "WASTETRAP",
            "USERDEFINED",
            "NOTDEFINED",
        ],
    ),
    (
        "IfcFireSuppressionTerminal",
        "IfcFireSuppressionTerminalType",
        &[
            "BREECHINGINLET",
            "FIREHYDRANT",
            "HOSEREEL",
            "SPRINKLER",
            "SPRINKLERDEFLECTOR",
            "USERDEFINED",
            "NOTDEFINED",
        ],
    ),
    (
        "IfcValve",
        "IfcValveType",
        &[
            "AIRRELEASE",
            "ANTIVACUUM",
            "CHANGEOVER",
            "CHECK",
            "COMMISSIONING",
            "DIVERTING",
            "DRAWOFFCOCK",
            "DOUBLECHECK",
            "DOUBLEREGULATING",
            "FAUCET",
            "FLUSHING",
            "GASCOCK",
            "GASTAP",
            "ISOLATING",
            "MIXING",
            "PRESSUREREDUCING",
            "PRESSURERELIEF",
            "REGULATING",
            "SAFETYCUTOFF",
            "STEAMTRAP",
            "STOPCOCK",
            "USERDEFINED",
            "NOTDEFINED",
        ],
    ),
    (
        "IfcBoiler",
        "IfcBoilerType",
        &["WATER", "STEAM", "USERDEFINED", "NOTDEFINED"],
    ),
    (
        "IfcSpaceHeater",
        "IfcSpaceHeaterType",
        &["CONVECTOR", "RADIATOR", "USERDEFINED", "NOTDEFINED"],
    ),
    (
        "IfcMedicalDevice",
        "IfcMedicalDeviceType",
        &[
            "AIRSTATION",
            "FEEDAIRUNIT",
            "OXYGENGENERATOR",
            "OXYGENPLANT",
            "VACUUMSTATION",
            "USERDEFINED",
            "NOTDEFINED",
        ],
    ),
    (
        "IfcAirTerminal",
        "IfcAirTerminalType",
        &[
            "DIFFUSER",
            "GRILLE",
            "LOUVRE",
            "REGISTER",
            "USERDEFINED",
            "NOTDEFINED",
        ],
    ),
    (
        "IfcTank",
        "IfcTankType",
        &[
            "BASIN",
            "BREAKPRESSURE",
            "EXPANSION",
            "FEEDANDEXPANSION",
            "PRESSUREVESSEL",
            "STORAGE",
            "VESSEL",
            "USERDEFINED",
            "NOTDEFINED",
        ],
    ),
    (
        "IfcUnitaryEquipment",
        "IfcUnitaryEquipmentType",
        &[
            "AIRHANDLER",
            "AIRCONDITIONINGUNIT",
            "DEHUMIDIFIER",
            "SPLITSYSTEM",
            "ROOFTOPUNIT",
            "USERDEFINED",
            "NOTDEFINED",
        ],
    ),
    (
        "IfcFan",
        "IfcFanType",
        &[
            "CENTRIFUGALFORWARDCURVED",
            "CENTRIFUGALRADIAL",
            "CENTRIFUGALBACKWARDINCLINEDCURVED",
            "CENTRIFUGALAIRFOIL",
            "TUBEAXIAL",
            "VANEAXIAL",
            "PROPELLORAXIAL",
            "USERDEFINED",
            "NOTDEFINED",
        ],
    ),
];

/// The predefined types of an occurrence class, or none for classes not in
/// [`IFC_CLASSES`].
pub fn predefined_types(class: &str) -> &'static [&'static str] {
    IFC_CLASSES
        .iter()
        .find(|c| c.0.eq_ignore_ascii_case(class))
        .map_or(&[], |c| c.2)
}

/// The occurrence class of an IFC type class (`IfcFurnitureType` →
/// `IfcFurniture`), as spelled in [`IFC_CLASSES`].
pub fn class_of_type(type_class: &str) -> Option<&'static str> {
    IFC_CLASSES
        .iter()
        .find(|c| c.1.eq_ignore_ascii_case(type_class))
        .map(|c| c.0)
}

/// What an object is in IFC: its class and predefined type.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct IfcKind {
    pub class: String,
    pub predefined: String,
}

impl IfcKind {
    pub fn new(class: &str, predefined: &str) -> Self {
        Self {
            class: class.into(),
            predefined: predefined.into(),
        }
    }

    /// The type class it exports as (`IfcFurnitureType`...).
    pub fn type_class(&self) -> &'static str {
        IFC_CLASSES
            .iter()
            .find(|c| c.0.eq_ignore_ascii_case(&self.class))
            .map_or("IfcFurnitureType", |c| c.1)
    }

    /// The class as one of [`IFC_CLASSES`] (furniture when it isn't), and
    /// the predefined type as one of its own (`USERDEFINED` when it isn't).
    pub fn normalized(&self) -> IfcKind {
        let Some(c) = IFC_CLASSES
            .iter()
            .find(|c| c.0.eq_ignore_ascii_case(&self.class))
        else {
            return IfcKind::new("IfcFurniture", "USERDEFINED");
        };
        let p = self.predefined.trim().to_ascii_uppercase();
        let p = if c.2.contains(&p.as_str()) {
            p
        } else {
            "USERDEFINED".into()
        };
        IfcKind::new(c.0, &p)
    }
}

impl Default for IfcKind {
    fn default() -> Self {
        IfcKind::new("IfcFurniture", "NOTDEFINED")
    }
}

/// How an object is usually placed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Mount {
    /// With its back against a wall: placing it near one turns it to face
    /// the room and slides it along the wall.
    #[default]
    Wall,
    /// Free-standing, wherever it is clicked.
    Floor,
    /// Hung from the ceiling (a light, a diffuser, a smoke detector):
    /// placed centred where clicked, its height measured down from the
    /// ceiling over it to its top (see [`ceiling_at`]).
    Ceiling,
}

impl Mount {
    pub const ALL: [Mount; 3] = [Mount::Wall, Mount::Floor, Mount::Ceiling];

    /// As written in IFC property sets.
    pub fn label(self) -> &'static str {
        match self {
            Mount::Wall => "Wall",
            Mount::Floor => "Floor",
            Mount::Ceiling => "Ceiling",
        }
    }

    pub fn from_label(s: &str) -> Mount {
        Mount::ALL
            .into_iter()
            .find(|m| m.label().eq_ignore_ascii_case(s.trim()))
            .unwrap_or_default()
    }
}

/// One line of a plan symbol, in the object's own axes.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum SymbolItem {
    /// A closed outline.
    Loop(Vec<DVec2>),
    Line(DVec2, DVec2),
    /// A closed outline thin in the colour of a utility network (its
    /// code, "V" for water: [`crate::utility::NetKind::code`]), dashed
    /// or solid: what lies in the ground, as a site plan draws it.
    Net {
        points: Vec<DVec2>,
        code: String,
        dashed: bool,
    },
    /// A short name by the symbol ("PS PRŠ").
    Text {
        at: DVec2,
        text: String,
    },
    /// A closed outline filled solid in the pen's colour (the agent's
    /// mark in a fire extinguisher's symbol).
    Fill(Vec<DVec2>),
}

impl SymbolItem {
    /// Its lines as segments, whatever it is (a text has none).
    pub fn segments(&self) -> Vec<(DVec2, DVec2)> {
        let closed = |p: &[DVec2]| {
            (0..p.len())
                .map(|i| (p[i], p[(i + 1) % p.len()]))
                .collect::<Vec<_>>()
        };
        match self {
            SymbolItem::Loop(p) | SymbolItem::Net { points: p, .. } | SymbolItem::Fill(p) => {
                closed(p)
            }
            SymbolItem::Line(a, b) => vec![(*a, *b)],
            SymbolItem::Text { .. } => vec![],
        }
    }
}

/// One piece of an object, of one material.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ObjectPart {
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    pub mesh: EditMesh,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub material: Option<ElementId>,
}

/// What objects of a type share: their shape, symbol and meaning.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ObjectType {
    #[serde(default)]
    pub category: ObjectCategory,
    #[serde(default)]
    pub ifc: IfcKind,
    #[serde(default)]
    pub mount: Mount,
    /// The height new objects of it are placed at: above their level to
    /// their underside (a socket at 300 mm, a switch at 1100 mm), or for
    /// those hung from the ceiling, from the ceiling down to their top.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub offset: f64,
    pub parts: Vec<ObjectPart>,
    /// The plan symbol; empty draws each part's outline seen from above.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub symbol: Vec<SymbolItem>,
    /// The catalogue object it came from, so placing that object again
    /// reuses this type.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub catalogue: Option<String>,
    /// What it takes from the electrical and gas installations, where
    /// it differs from the usual for its kind ([`Supply::usual`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub supply: Option<Supply>,
    /// A piece of fire equipment: what it is and its figures from the
    /// maker's data sheet (an extinguisher's rating, a hose reel's hose).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fire: Option<FireEquipment>,
}

/// What a piece of fire equipment is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum FireKind {
    /// A portable fire extinguisher (STN EN 3-7).
    #[default]
    Extinguisher,
    /// A hose reel with a semi-rigid hose (STN EN 671-1).
    HoseReel,
    /// A wall hydrant with a lay-flat hose (STN EN 671-2).
    WallHydrant,
}

/// What puts the fire out, as the plan symbols of fire protection tell
/// extinguishers apart.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum FireAgent {
    #[default]
    Powder,
    Water,
    Co2,
    Foam,
}

/// A piece of fire equipment's figures, as its maker's data sheet gives
/// them.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct FireEquipment {
    pub kind: FireKind,
    /// An extinguisher's agent.
    #[serde(default)]
    pub agent: FireAgent,
    /// An extinguisher's rating as the data sheet prints it ("21A 113B
    /// C"): its classes A and B decide its fire units (table 1 of STN 92
    /// 0202).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub rating: String,
    /// The extinguisher's agent, kg (litres for water and foam).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub amount: f64,
    /// A hose's inner diameter, mm (19, 25, 33; 52 a wall hydrant's).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub hose_mm: f64,
    /// A hose's length, m.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub hose_m: f64,
}

impl FireEquipment {
    /// The rating of class `class` (`'A'`, `'B'`) as printed: "21A".
    pub fn class_rating(&self, class: char) -> Option<String> {
        self.rating
            .split(|c: char| c.is_whitespace() || c == ',' || c == '/')
            .map(str::trim)
            .find(|w| {
                w.len() > 1
                    && w.ends_with(class)
                    && w[..w.len() - 1].chars().all(|c| c.is_ascii_digit())
            })
            .map(str::to_string)
    }

    /// A hose system, not an extinguisher.
    pub fn is_hose(&self) -> bool {
        matches!(self.kind, FireKind::HoseReel | FireKind::WallHydrant)
    }
}

/// An appliance's connection to the electrical and gas installations:
/// its rated power and voltage, and the heat input of its gas burners.
/// The usual figures are the rated inputs of common appliances of the
/// kind on the market (their makers' data plates), to be set to the
/// chosen appliance's.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Supply {
    /// Rated electrical power input, W; none takes no electricity.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub power_w: Option<f64>,
    /// Fed at 400 V three-phase (3N), else 230 V single-phase.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub three_phase: bool,
    /// Its own circuit from the board, not a socket circuit.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub own_circuit: bool,
    /// Rated heat input of its gas burners, kW; none burns no gas.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gas_kw: Option<f64>,
}

/// The electric supply of a heat source of `kind` in `size` (kW) other
/// than Midea's: a Panasonic Aquarea J kit's, as its planning and
/// installation manual's technical data give it (power to the indoor
/// unit: supply 1, the compressor, on a 16 A fuse for 3 and 5 kW and
/// 25 A for 7 and 9 kW, taken at 230 V as the power its circuit carries,
/// here on the outdoor unit it feeds; supply 2, the 3 kW backup heater
/// with the indoor unit's pump, 120 W at most, on the indoor unit); a
/// gas boiler's fans and pump, as its data sheet says (on its own
/// circuit).
fn heat_supply(kind: crate::catalogue::heat::HeatKind, size: u32) -> Option<Supply> {
    use crate::catalogue::heat::HeatKind;
    let own = |w: f64| Supply {
        power_w: Some(w),
        three_phase: false,
        own_circuit: true,
        gas_kw: None,
    };
    match kind {
        HeatKind::HpOutdoor => {
            let size = kind.size(size);
            Some(own(if size <= 5 { 16.0 } else { 25.0 } * 230.0))
        }
        HeatKind::HpIndoor | HeatKind::HpIndoorCylinder => Some(own(3_000.0 + 120.0)),
        HeatKind::Boiler | HeatKind::BoilerCombi => {
            let size = kind.size(size) as f64;
            Some(own((60.0 + size * 2.0).round()))
        }
        _ => None,
    }
}

impl Supply {
    /// Electric at 230 V, `w` watts.
    pub const fn single(w: f64, own_circuit: bool) -> Self {
        Self {
            power_w: Some(w),
            three_phase: false,
            own_circuit,
            gas_kw: None,
        }
    }

    /// The electric cooker: oven and four-zone ceramic hob at 400 V 3N.
    pub const ELECTRIC_COOKER: Supply = Supply {
        power_w: Some(10_000.0),
        three_phase: true,
        own_circuit: true,
        gas_kw: None,
    };

    /// The gas cooker: a four-burner gas hob (the 8 kW the gas
    /// installation takes for a cooker) over an electric oven at 230 V.
    pub const GAS_COOKER: Supply = Supply {
        power_w: Some(3_500.0),
        three_phase: false,
        own_circuit: true,
        gas_kw: Some(8.0),
    };

    /// The usual supply of an appliance of `t`'s kind (by its IFC type),
    /// none for what is not an appliance.
    pub fn usual(t: &ObjectType) -> Option<Supply> {
        // a Midea heat pump's units: fed on their own circuits as the
        // maker's manuals ask (MCA at 230 V taken as the power the circuit
        // carries), whenever they were placed (George 2026-12-17)
        if let Some(s) = t
            .catalogue
            .as_deref()
            .and_then(crate::catalogue::heat::of_key)
            .and_then(|(kind, size)| {
                use crate::catalogue::{heat::HeatKind, midea};
                match kind {
                    HeatKind::HpOutdoorMidea => Some(midea::outdoor_supply(size)),
                    HeatKind::HpIndoorMidea => Some(midea::indoor_supply(false)),
                    HeatKind::HpIndoorMideaTank190 | HeatKind::HpIndoorMideaTank240 => {
                        Some(midea::indoor_supply(true))
                    }
                    _ => None,
                }
            })
        {
            return Some(Supply {
                power_w: Some(s.mca * 230.0),
                three_phase: false,
                own_circuit: true,
                gas_kw: None,
            });
        }
        if let Some(s) = t
            .catalogue
            .as_deref()
            .and_then(crate::catalogue::heat::of_key)
            .and_then(|(kind, size)| heat_supply(kind, size))
        {
            return Some(s);
        }
        let class = t.ifc.class.to_ascii_lowercase();
        let kind = t.ifc.predefined.to_ascii_uppercase();
        Some(match (class.as_str(), kind.as_str()) {
            ("ifcelectricappliance", "FRIDGE_FREEZER" | "REFRIGERATOR" | "FREEZER") => {
                Supply::single(150.0, false)
            }
            ("ifcelectricappliance", "ELECTRICCOOKER") => Supply::ELECTRIC_COOKER,
            ("ifcelectricappliance", "WASHINGMACHINE") => Supply::single(2_200.0, true),
            ("ifcelectricappliance", "DISHWASHER") => Supply::single(2_000.0, true),
            ("ifcelectricappliance", "TUMBLEDRYER") => Supply::single(1_000.0, true),
            ("ifcelectricappliance", "MICROWAVE") => Supply::single(1_200.0, false),
            ("ifcelectricappliance", "KITCHENMACHINE") => Supply::single(300.0, false),
            ("ifcaudiovisualappliance", "DISPLAY") => Supply::single(150.0, false),
            _ => return None,
        })
    }

    /// What `t` takes: its own figures, else the usual for its kind.
    pub fn of(t: &ObjectType) -> Option<Supply> {
        t.supply.or_else(|| Supply::usual(t))
    }

    /// Electric power as written: `2,2 kW / 230 V`, `10 kW / 400 V 3N`.
    pub fn electric_text(&self) -> Option<String> {
        let w = self.power_w?;
        let kw = format!("{}", (w / 100.0).round() / 10.0).replace('.', ",");
        let v = if self.three_phase {
            "400 V 3N"
        } else {
            "230 V"
        };
        Some(format!("{kw} kW / {v}"))
    }
}

impl ObjectType {
    pub fn validate(&self) -> Result<(), String> {
        if self.parts.is_empty() {
            return Err("an object type needs at least one part".into());
        }
        for p in &self.parts {
            p.mesh.validate()?;
        }
        Ok(())
    }

    /// The box round every part, in the object's own axes.
    pub fn bounds(&self) -> (DVec3, DVec3) {
        let mut it = self.parts.iter().flat_map(|p| p.mesh.vertices.iter());
        let Some(first) = it.next() else {
            return (DVec3::ZERO, DVec3::ZERO);
        };
        it.fold((*first, *first), |(lo, hi), v| (lo.min(*v), hi.max(*v)))
    }

    /// Width, depth and height.
    pub fn size(&self) -> DVec3 {
        let (lo, hi) = self.bounds();
        hi - lo
    }

    /// The plan symbol: the type's own, else the outline of each part.
    pub fn plan_symbol(&self) -> Vec<SymbolItem> {
        if !self.symbol.is_empty() {
            return self.symbol.clone();
        }
        self.parts
            .iter()
            .filter_map(|p| {
                let pts: Vec<DVec2> = p.mesh.vertices.iter().map(|v| v.truncate()).collect();
                let h = hull(&pts);
                (h.len() >= 3).then_some(SymbolItem::Loop(h))
            })
            .collect()
    }

    /// The materials of its parts, each once.
    pub fn materials(&self) -> Vec<ElementId> {
        let mut out = vec![];
        for m in self.parts.iter().filter_map(|p| p.material) {
            if !out.contains(&m) {
                out.push(m);
            }
        }
        out
    }

    /// "1800 × 900 × 750, furniture (TABLE)".
    pub fn summary(&self, model: &Model) -> String {
        let u = model.units();
        let s = self.size();
        format!(
            "{} × {} × {}",
            u.dimension(s.x),
            u.dimension(s.y),
            u.dimension(s.z)
        )
    }
}

/// A placed object: furniture or a fixture, an instance of an object type.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Object {
    pub level: ElementId,
    /// Where its origin (the middle of its back edge) is in plan.
    pub position: DVec2,
    /// How far its floor is above its level; for an object of a type hung
    /// from the ceiling ([`Mount::Ceiling`]), how far its top is below the
    /// ceiling over it.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub offset: f64,
    /// Turn about its origin, degrees anticlockwise. At 0 its back is
    /// towards +y.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub rotation: f64,
    /// How far its mark in a trade's plan (WC, U, a device's circuit) was
    /// dragged from where the drawing puts it, m.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mark: Option<DVec2>,
    /// Its own shape, where it was drawn out to a length of its own (a
    /// built-in wardrobe, a kitchen island: see [`stretch`]); its type's
    /// otherwise.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub own: Option<Box<ObjectType>>,
    /// A wall-hung WC's pre-wall, where not of the usual size: its shape
    /// is then its own (see [`crate::prewall`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prewall: Option<crate::prewall::PreWall>,
    /// A manifold's main route of the underfloor heating's connecting
    /// pipes, drawn by hand along the corridor, in plan (George
    /// 2026-11-28): the loops' supplies and returns run along it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub route: Vec<DVec2>,
    /// The plans a site object (a water meter shaft, a chamber, a meter
    /// pillar, a soakaway…) is drawn in, chosen in its properties
    /// (George 2026-11-29); none: the site plans and the plumbing
    /// foundation plans.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub drawings: Option<Vec<ElementId>>,
    /// A site object's network, where not its type's (a chamber on the
    /// storm sewer): its colour (George 2026-11-29).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub net: Option<crate::utility::NetKind>,
    /// A site object already there: drawn thin, a proposed one heavy
    /// (George 2026-11-29).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub existing: bool,
    /// A site object whose abbreviation (VŠ, RŠ) was tagged in the site
    /// plans once; a tag taken off stays off.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub site_tagged: bool,
}

fn is_zero(v: &f64) -> bool {
    *v == 0.0
}

impl Object {
    pub fn new(level: ElementId, position: DVec2, rotation: f64) -> Self {
        Self {
            level,
            position,
            offset: 0.0,
            rotation,
            mark: None,
            own: None,
            prewall: None,
            route: vec![],
            drawings: None,
            net: None,
            existing: false,
            site_tagged: false,
        }
    }

    /// From the object's own axes to plan.
    pub fn to_plan(&self, p: DVec2) -> DVec2 {
        let (s, c) = self.rotation.to_radians().sin_cos();
        self.position + DVec2::new(p.x * c - p.y * s, p.x * s + p.y * c)
    }

    /// From the object's own axes to the model's, its own floor (`z = 0`)
    /// at `base_z` (see [`base_z`]).
    pub fn to_model(&self, p: DVec3, base_z: f64) -> DVec3 {
        self.to_plan(p.truncate()).extend(p.z + base_z)
    }

    /// The way it faces in plan (its front).
    pub fn facing(&self) -> DVec2 {
        self.to_plan(-DVec2::Y) - self.position
    }

    pub fn validate(&self) -> Result<(), String> {
        if !self.position.is_finite() || !self.offset.is_finite() || !self.rotation.is_finite() {
            return Err("an object's position must be finite".into());
        }
        Ok(())
    }
}

/// The object type with id `id`, if that is one.
pub fn type_of_id(model: &Model, id: ElementId) -> Option<&ObjectType> {
    match &model.get(id)?.kind {
        ElementKind::ElementType(ElementType {
            params: TypeParams::Object(t),
            ..
        }) => Some(t),
        _ => None,
    }
}

/// Is `t` a heat pump's indoor unit (from the catalogue's heat units).
pub fn is_heat_pump_indoor(t: &ObjectType) -> bool {
    t.catalogue
        .as_deref()
        .is_some_and(|c| c.contains("heat-tcvnut"))
}

/// The indoor heat pump units' types from before their symbol lost its
/// cross and its name (George 2026-11-23), mended: their outline and
/// connections only; and the room heat recovery units' types from before
/// they lost their "RD" bubble (George 2026-12-08). None when there is
/// none to mend.
pub fn mend_heat_pump_symbols(model: &Model) -> Option<crate::Transaction> {
    let mut tx = crate::Transaction::new("Heat pump symbol");
    let mut any = false;
    let strip = |t: &mut ObjectType| -> bool {
        // a room heat recovery unit's automatic "RD" bubble, which sat on
        // its hole's label "P 180×180 sp. …" (George 2026-12-08: he marks
        // the units himself)
        if crate::viewmodes::is_room_hrv(t) {
            let n = t.symbol.len();
            t.symbol
                .retain(|s| !matches!(s, SymbolItem::Text { text, .. } if text == "RD"));
            return t.symbol.len() != n;
        }
        if !is_heat_pump_indoor(t) {
            return false;
        }
        let n = t.symbol.len();
        t.symbol.retain(|s| match s {
            SymbolItem::Text { text, .. } => text != "T.Č. vnútorná",
            // the cross: a line corner to corner
            SymbolItem::Line(a, b) => (a.x - b.x).abs() < 1e-9 || (a.y - b.y).abs() < 1e-9,
            _ => true,
        });
        t.symbol.len() != n
    };
    for e in model.iter() {
        let mut after = e.clone();
        let changed = match &mut after.kind {
            ElementKind::ElementType(ElementType {
                params: TypeParams::Object(t),
                ..
            }) => strip(t),
            ElementKind::Object(Object { own: Some(t), .. }) => strip(t),
            _ => false,
        };
        if changed {
            tx = tx.replace(e.clone(), after);
            any = true;
        }
    }
    any.then_some(tx)
}

/// Heat pump units placed before they had their refrigerant outlet
/// (George 2026-11-29: both units need one for the split set): the
/// catalogue's stubs for the liquid and gas pipe added to their types.
/// None when there is none to mend.
pub fn mend_refrigerant_outlets(model: &Model) -> Option<crate::Transaction> {
    let mut tx = crate::Transaction::new("Refrigerant outlet");
    let mut any = false;
    let mend = |t: &mut ObjectType| -> bool {
        let Some((kind, size)) = t
            .catalogue
            .as_deref()
            .and_then(crate::catalogue::heat::from_key)
        else {
            return false;
        };
        if !kind.is_heat_pump() || t.parts.iter().any(|p| p.name.starts_with("Connection CH ")) {
            return false;
        }
        let stubs: Vec<ObjectPart> = crate::catalogue::heat::unit(kind, size)
            .object
            .parts
            .into_iter()
            .filter(|p| p.name.starts_with("Connection CH "))
            .collect();
        if stubs.is_empty() {
            return false;
        }
        t.parts.extend(stubs);
        true
    };
    for e in model.iter() {
        let mut after = e.clone();
        let changed = match &mut after.kind {
            ElementKind::ElementType(ElementType {
                params: TypeParams::Object(t),
                ..
            }) => mend(t),
            ElementKind::Object(Object { own: Some(t), .. }) => mend(t),
            _ => false,
        };
        if changed {
            tx = tx.replace(e.clone(), after);
            any = true;
        }
    }
    any.then_some(tx)
}

/// The object type of a placed object: its own shape where it was drawn
/// out to a length of its own.
pub fn type_of<'a>(model: &'a Model, e: &'a Element) -> Option<&'a ObjectType> {
    if let ElementKind::Object(Object { own: Some(t), .. }) = &e.kind {
        return Some(t);
    }
    base_type_of(model, e)
}

/// The object type a placed object is of, never its own shape.
pub fn base_type_of<'a>(model: &'a Model, e: &Element) -> Option<&'a ObjectType> {
    match crate::types::type_of(model, e)? {
        (
            _,
            ElementType {
                params: TypeParams::Object(t),
                ..
            },
        ) => Some(t),
        _ => None,
    }
}

/// The parts of a placed object in model coordinates, with their materials.
pub fn model_parts(model: &Model, e: &Element) -> Vec<(EditMesh, Option<ElementId>)> {
    let ElementKind::Object(o) = &e.kind else {
        return vec![];
    };
    let Some(t) = type_of(model, e) else {
        return vec![];
    };
    let z = base_z_of(model, o, t);
    t.parts
        .iter()
        .map(|p| {
            let mut m = p.mesh.clone();
            for v in &mut m.vertices {
                *v = o.to_model(*v, z);
            }
            (m, p.material)
        })
        .collect()
}

/// Is a placed object hung from the ceiling, its offset measured down
/// from there?
pub fn hung(model: &Model, e: &Element) -> bool {
    type_of(model, e).is_some_and(|t| t.mount == Mount::Ceiling)
}

/// The height of the ceiling over `p` on `level`: the underside of the
/// lowest ceiling of the level over `p`, else of the lowest slab above
/// head height on the level that covers `p` and is no higher than the
/// level's top, else the level's top (its elevation and floor-to-floor
/// height).
pub fn ceiling_at(model: &Model, level: ElementId, p: DVec2) -> f64 {
    let Some(l) = model.level(level) else {
        return 0.0;
    };
    let top = l.elevation + l.height;
    let mut best = top;
    for e in model.iter() {
        let s = match &e.kind {
            ElementKind::Slab(s) => s,
            _ => continue,
        };
        let z = model.level(s.level).map_or(0.0, |l| l.elevation);
        let under = z + s.top_offset - s.thickness;
        if under <= l.elevation + 1.0 || under > top + 1e-6 || under >= best {
            continue;
        }
        if crate::polygon::contains(&s.boundary, p)
            && !s.holes.iter().any(|h| crate::polygon::contains(h, p))
        {
            best = under;
        }
    }
    // a ceiling hung under the slab or roof wins
    match crate::room::ceiling_over(model, level, p, best) {
        Some((_, z)) if z > l.elevation + 1.0 => z,
        _ => best,
    }
}

/// Where the own floor (`z = 0`) of an object of type `t` stands in the
/// model: its offset above its level, or when hung from the ceiling, its
/// top that far below the ceiling over its middle.
pub fn base_z_of(model: &Model, o: &Object, t: &ObjectType) -> f64 {
    let floor = model.level(o.level).map_or(0.0, |l| l.elevation);
    if t.mount != Mount::Ceiling {
        return floor + o.offset;
    }
    let (lo, hi) = t.bounds();
    let middle = o.to_plan((lo.truncate() + hi.truncate()) / 2.0);
    ceiling_at(model, o.level, middle) - o.offset - hi.z
}

/// Where a placed object's own floor stands in the model (see
/// [`base_z_of`]); for an object without a type, its offset above its level.
pub fn base_z(model: &Model, e: &Element) -> Option<f64> {
    let ElementKind::Object(o) = &e.kind else {
        return None;
    };
    Some(match type_of(model, e) {
        Some(t) => base_z_of(model, o, t),
        None => model.level(o.level).map_or(0.0, |l| l.elevation) + o.offset,
    })
}

/// The offset that puts the own floor of an object of type `t` at `z` in
/// the model: the inverse of [`base_z_of`].
pub fn offset_for(model: &Model, o: &Object, t: &ObjectType, z: f64) -> f64 {
    let mut probe = o.clone();
    probe.offset = 0.0;
    let at_zero = base_z_of(model, &probe, t);
    if t.mount == Mount::Ceiling {
        at_zero - z
    } else {
        z - at_zero
    }
}

/// Convex hull, anticlockwise (Andrew's monotone chain).
pub fn hull(points: &[DVec2]) -> Vec<DVec2> {
    let mut p: Vec<DVec2> = points.iter().copied().filter(|v| v.is_finite()).collect();
    p.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
    p.dedup_by(|a, b| a.distance(*b) < 1e-9);
    if p.len() < 3 {
        return p;
    }
    let cross = |o: DVec2, a: DVec2, b: DVec2| (a - o).perp_dot(b - o);
    let mut lower: Vec<DVec2> = vec![];
    for &q in &p {
        while lower.len() >= 2 && cross(lower[lower.len() - 2], lower[lower.len() - 1], q) <= 0.0 {
            lower.pop();
        }
        lower.push(q);
    }
    let mut upper: Vec<DVec2> = vec![];
    for &q in p.iter().rev() {
        while upper.len() >= 2 && cross(upper[upper.len() - 2], upper[upper.len() - 1], q) <= 0.0 {
            upper.pop();
        }
        upper.push(q);
    }
    lower.pop();
    upper.pop();
    lower.extend(upper);
    lower
}

/// Move parts so the middle of their back edge, on their floor, is the
/// origin: the object's own axes, for shapes modelled anywhere.
pub fn recentre(parts: &mut [ObjectPart]) {
    let mut it = parts.iter().flat_map(|p| p.mesh.vertices.iter());
    let Some(first) = it.next().copied() else {
        return;
    };
    let (lo, hi) = it.fold((first, first), |(lo, hi), v| (lo.min(*v), hi.max(*v)));
    let shift = DVec3::new(-(lo.x + hi.x) / 2.0, -hi.y, -lo.z);
    for p in parts {
        for v in &mut p.mesh.vertices {
            *v += shift;
        }
    }
}

/// An object of the catalogue, outside any project: an object type whose
/// parts' materials are given by name and look rather than by id.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CatalogueObject {
    /// Unique in the catalogue: `starter/sofa-3` for the starters, the file
    /// name for the user's own.
    pub key: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub description: String,
    /// The type, its parts' `material` left empty.
    pub object: ObjectType,
    /// Each part's material, by name, in part order.
    #[serde(default)]
    pub materials: Vec<Option<(String, Material)>>,
    /// Where its shape and data come from (the maker's catalogue or data
    /// sheet): an object of the element library must name it.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub source: String,
}

/// The most parts, vertices and the farthest point (m from its origin)
/// an object read from the element library may have.
pub const LIBRARY_MAX_PARTS: usize = 2_000;
pub const LIBRARY_MAX_VERTICES: usize = 1_000_000;
pub const LIBRARY_MAX_REACH: f64 = 100.0;

impl CatalogueObject {
    /// Whether an object read from the element library is whole and
    /// sound: a key, a name, the source of its data, sound parts within
    /// reach, real numbers throughout.
    pub fn check_library(&self) -> Result<(), String> {
        if self.key.trim().is_empty() {
            return Err("the object has no key (\"key\")".into());
        }
        if self.name.trim().is_empty() {
            return Err("the item has no name".into());
        }
        if self.source.trim().is_empty() {
            return Err(
                "no source of the data: give \"source\" (the maker's catalogue or data sheet)"
                    .into(),
            );
        }
        let t = &self.object;
        if t.parts.len() > LIBRARY_MAX_PARTS {
            return Err(format!(
                "the object has more than {LIBRARY_MAX_PARTS} parts"
            ));
        }
        let n: usize = t.parts.iter().map(|p| p.mesh.vertices.len()).sum();
        if n > LIBRARY_MAX_VERTICES {
            return Err(format!(
                "the object has more than {LIBRARY_MAX_VERTICES} vertices"
            ));
        }
        t.validate()?;
        let far = t
            .parts
            .iter()
            .flat_map(|p| p.mesh.vertices.iter())
            .any(|v| v.abs().max_element() > LIBRARY_MAX_REACH);
        if far {
            return Err(format!(
                "a point of the object lies more than {LIBRARY_MAX_REACH} m from its origin"
            ));
        }
        if !t.offset.is_finite() || t.offset.abs() > LIBRARY_MAX_REACH {
            return Err(format!(
                "the value offset = {} is outside the range",
                t.offset
            ));
        }
        if let Some(s) = t.supply {
            for v in [s.power_w, s.gas_kw].into_iter().flatten() {
                if !v.is_finite() || !(0.0..=1e7).contains(&v) {
                    return Err(format!("the supply value {v} is outside the range"));
                }
            }
        }
        if self.materials.len() > t.parts.len() {
            return Err("more materials than parts".into());
        }
        Ok(())
    }

    /// The names of its connection parts (`Connection <code> DN<n>`), by
    /// which the calculations join it to pipes.
    pub fn connection_names(&self) -> Vec<&str> {
        let mut v: Vec<&str> = self
            .object
            .parts
            .iter()
            .map(|p| p.name.as_str())
            .filter(|n| n.starts_with("Connection"))
            .collect();
        v.sort_unstable();
        v
    }

    /// Whether this object may stand in place of the built-in `b`: what
    /// it is (category, IFC class and type, mount) and its connections
    /// stay, so the calculations take it as they took `b`.
    pub fn keeps(&self, b: &CatalogueObject) -> Result<(), String> {
        let t = &self.object;
        if t.category != b.object.category || t.ifc != b.object.ifc || t.mount != b.object.mount {
            return Err("the category, IFC class or mount differs from the built-in object".into());
        }
        if self.connection_names() != b.connection_names() {
            return Err("the connections differ from the built-in object".into());
        }
        Ok(())
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).expect("catalogue objects serialize")
    }

    pub fn from_json(text: &str) -> Result<Self, String> {
        let c: CatalogueObject = serde_json::from_str(text).map_err(|e| e.to_string())?;
        c.object.validate()?;
        Ok(c)
    }
}

/// The object type of the model made from catalogue object `key`.
pub fn type_for_key(model: &Model, key: &str) -> Option<ElementId> {
    model.iter().find_map(|e| match &e.kind {
        ElementKind::ElementType(ElementType {
            params: TypeParams::Object(t),
            ..
        }) if t.catalogue.as_deref() == Some(key) => Some(e.id),
        _ => None,
    })
}

/// Bring a catalogue object into a model as an object type, with the
/// materials it is made of: those the model has by name are used as they
/// are, others are added. A type already made from it is reused. Returns
/// the transaction (empty when nothing needs adding) and the type's id.
pub fn add_to_model(model: &Model, c: &CatalogueObject) -> (Transaction, ElementId) {
    let mut tx = Transaction::new(format!("Add {}", c.name));
    if let Some(id) = type_for_key(model, &c.key) {
        return (tx, id);
    }
    let mut by_name: Vec<(String, ElementId)> = crate::library::materials(model)
        .into_iter()
        .map(|(id, n, _)| (n.to_string(), id))
        .collect();
    let mut t = c.object.clone();
    t.catalogue = Some(c.key.clone());
    for (i, p) in t.parts.iter_mut().enumerate() {
        p.material = None;
        let Some(Some((name, m))) = c.materials.get(i) else {
            continue;
        };
        let id = match by_name.iter().find(|(n, _)| n == name) {
            Some((_, id)) => *id,
            None => {
                let e = Element::new(name.clone(), ElementKind::Material(m.clone().clamped()));
                by_name.push((name.clone(), e.id));
                let id = e.id;
                tx = tx.insert(e);
                id
            }
        };
        p.material = Some(id);
    }
    let mut ty = ElementType::new(TypeParams::Object(t));
    ty.description = c.description.clone();
    let e = Element::new(
        crate::types::unique_name(model, &c.name),
        ElementKind::ElementType(ty),
    );
    let id = e.id;
    (tx.insert(e), id)
}

/// A catalogue object made from an object type of a model, under `key`.
pub fn from_type(model: &Model, type_id: ElementId, key: &str) -> Option<CatalogueObject> {
    let e = model.get(type_id)?;
    let ElementKind::ElementType(ElementType {
        params: TypeParams::Object(t),
        description,
    }) = &e.kind
    else {
        return None;
    };
    let materials = t
        .parts
        .iter()
        .map(|p| {
            let m = model.get(p.material?)?;
            match &m.kind {
                ElementKind::Material(mat) => Some((m.name.clone(), mat.clone())),
                _ => None,
            }
        })
        .collect();
    let mut object = t.clone();
    object.catalogue = Some(key.to_string());
    for p in &mut object.parts {
        p.material = None;
    }
    Some(CatalogueObject {
        source: String::new(),
        key: key.to_string(),
        name: e.name.clone(),
        description: description.clone(),
        object,
        materials,
    })
}

/// A catalogue object made from free meshes of a model (shapes modelled
/// here or linked from Blender or FreeCAD), one part each, as they stand
/// in the model; the first one's IFC class says what it is.
pub fn from_meshes(
    model: &Model,
    ids: &[ElementId],
    name: &str,
    key: &str,
) -> Option<CatalogueObject> {
    let mut parts = vec![];
    let mut materials = vec![];
    let mut class = None;
    for id in ids {
        let Some(e) = model.get(*id) else { continue };
        let ElementKind::FreeMesh(f) = &e.kind else {
            continue;
        };
        let z = f
            .level
            .and_then(|l| model.level(l))
            .map_or(0.0, |l| l.elevation);
        let mut mesh = f.evaluated().mesh;
        for v in &mut mesh.vertices {
            *v += f.origin + DVec3::Z * z;
        }
        class.get_or_insert(f.ifc_class.clone());
        parts.push(ObjectPart {
            name: e.name.clone(),
            mesh,
            material: None,
        });
        materials.push(f.material.and_then(|m| {
            let me = model.get(m)?;
            match &me.kind {
                ElementKind::Material(mat) => Some((me.name.clone(), mat.clone())),
                _ => None,
            }
        }));
    }
    if parts.is_empty() {
        return None;
    }
    recentre(&mut parts);
    let ifc = class
        .map(|c| IfcKind::new(&c, "NOTDEFINED").normalized())
        .unwrap_or_default();
    Some(CatalogueObject {
        source: String::new(),
        key: key.to_string(),
        name: name.to_string(),
        description: String::new(),
        object: ObjectType {
            category: ObjectCategory::Other,
            ifc,
            mount: Mount::Floor,
            offset: 0.0,
            parts,
            symbol: vec![],
            catalogue: Some(key.to_string()),
            supply: None,
            fire: None,
        },
        materials,
    })
}

/// Point every part made of `from` at `to` instead, across the model's
/// object types: (before, after) for each type that changes.
pub fn replace_material(
    model: &Model,
    from: ElementId,
    to: Option<ElementId>,
) -> Vec<(Element, Element)> {
    let mut out = vec![];
    for e in model.iter() {
        let ElementKind::ElementType(ElementType {
            params: TypeParams::Object(t),
            ..
        }) = &e.kind
        else {
            continue;
        };
        if !t.parts.iter().any(|p| p.material == Some(from)) {
            continue;
        }
        let mut after = e.clone();
        if let ElementKind::ElementType(ElementType {
            params: TypeParams::Object(t),
            ..
        }) = &mut after.kind
        {
            for p in &mut t.parts {
                if p.material == Some(from) {
                    p.material = to;
                }
            }
        }
        out.push((e.clone(), after));
    }
    out
}

/// Where an object of type `t` turned by `rotation` goes so the middle
/// of its plan box is at `middle`: how lights and diffusers are placed.
pub fn centred(t: &ObjectType, middle: DVec2, rotation: f64) -> DVec2 {
    let (lo, hi) = t.bounds();
    let o = Object::new(ElementId::NIL, DVec2::ZERO, rotation);
    middle - o.to_plan((lo.truncate() + hi.truncate()) / 2.0)
}

/// Where an object goes against a wall near `p` on `level`: the point on
/// the nearer face of the nearest wall within `reach`, and the turn that
/// puts its back to that face. None when no wall is that near. It takes
/// no account of doors and windows; [`against_wall_clear`] does.
pub fn against_wall(model: &Model, level: ElementId, p: DVec2, reach: f64) -> Option<(DVec2, f64)> {
    nearest_face(model, level, p, reach).map(|f| (f.at, f.rotation))
}

/// The nearest wall face to a point, as [`against_wall`] finds it.
struct Face {
    wall: ElementId,
    at: DVec2,
    rotation: f64,
    /// Distance along the wall from its start.
    u: f64,
}

/// Where an object of type `t` at height `offset` goes against a wall.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WallSpot {
    pub at: DVec2,
    pub rotation: f64,
    /// How far it was slid along the wall to keep clear of a door or
    /// window.
    pub slid: f64,
    /// It fits nowhere on that wall clear of its doors and windows, so it
    /// stays in the way where it was put.
    pub blocked: bool,
}

/// [`against_wall`] for an object of type `t` at height `offset`, kept
/// clear of the doors and windows of the wall it goes against: one that
/// would stand in a doorway, in a door's swing or across a window slides
/// along the wall to the nearest stretch clear of them (or, when there is
/// none, stays where it is, marked `blocked`).
pub fn against_wall_clear(
    model: &Model,
    level: ElementId,
    p: DVec2,
    reach: f64,
    t: &ObjectType,
    offset: f64,
) -> Option<WallSpot> {
    let f = nearest_face(model, level, p, reach)?;
    let ElementKind::Wall(w) = &model.get(f.wall)?.kind else {
        return None;
    };
    let mut o = Object::new(level, f.at, f.rotation);
    o.offset = offset;
    let z0 = base_z_of(model, &o, t);
    let (lo, hi) = t.bounds();
    // the object's own x runs along the wall one way or the other
    let along = (o.to_plan(DVec2::X) - o.position).dot(w.direction());
    let span = if along >= 0.0 {
        (lo.x, hi.x)
    } else {
        (-hi.x, -lo.x)
    };
    let blocked = crate::checks::blocked_spans(model, f.wall, (z0 + lo.z, z0 + hi.z));
    let spot = |u: f64| f.at + w.direction() * (u - f.u);
    Some(
        match crate::checks::clear_spot(f.u, span, &blocked, w.length()) {
            Some(u) => WallSpot {
                at: spot(u),
                rotation: f.rotation,
                slid: (u - f.u).abs(),
                blocked: false,
            },
            None => WallSpot {
                at: f.at,
                rotation: f.rotation,
                slid: 0.0,
                blocked: true,
            },
        },
    )
}

fn nearest_face(model: &Model, level: ElementId, p: DVec2, reach: f64) -> Option<Face> {
    let mut best: Option<(f64, Face)> = None;
    for e in model.iter() {
        let ElementKind::Wall(w) = &e.kind else {
            continue;
        };
        if w.level != level {
            continue;
        }
        let d = w.direction();
        let len = w.length();
        if len < 1e-6 {
            continue;
        }
        let u = (p - w.start).dot(d);
        if u < -0.05 || u > len + 0.05 {
            continue;
        }
        let n = d.perp();
        let s = (p - w.start).dot(n);
        let side = if s >= 0.0 { 1.0 } else { -1.0 };
        let gap = s.abs() - w.thickness / 2.0;
        if !(-1e-6..=reach).contains(&gap) {
            continue;
        }
        if best.as_ref().is_some_and(|b| b.0 <= gap) {
            continue;
        }
        let u = u.clamp(0.0, len);
        let face = w.start + d * u + n * side * w.thickness / 2.0;
        // the back (+y at no turn) towards the wall: the front along the face's normal
        let front = n * side;
        let rotation = (front.to_angle().to_degrees() + 90.0).rem_euclid(360.0);
        best = Some((
            gap,
            Face {
                wall: e.id,
                at: face,
                rotation,
                u,
            },
        ));
    }
    best.map(|b| b.1)
}

/// The edits placing `c` at `position` on `level`, turned by `rotation`:
/// its type (and materials) when the model doesn't have them yet, and the
/// object. Returns the transaction and the new object's id.
pub fn place(
    model: &Model,
    c: &CatalogueObject,
    level: ElementId,
    position: DVec2,
    rotation: f64,
) -> (Transaction, ElementId) {
    let (tx, type_id) = add_to_model(model, c);
    let mut tx = tx;
    tx.label = format!("Place {}", c.name);
    let mut e = instance(type_id, &c.name, level, position, rotation);
    if let ElementKind::Object(o) = &mut e.kind {
        o.offset = c.object.offset;
    }
    let id = e.id;
    (tx.insert(e), id)
}

/// The lengths a placed object can be drawn out to, m, when it is one
/// that stretches (see [`crate::catalogue::stretch`]).
pub fn stretch_range(model: &Model, e: &Element) -> Option<(f64, f64)> {
    let key = base_type_of(model, e)?.catalogue.as_deref()?;
    let s = crate::catalogue::stretch::stretch_of(key)?;
    Some((s.min, s.max))
}

/// The object `e` drawn out to `len` (within its range), its parts in its
/// type's materials; the end on the left (its −x, `keep_left`) or the
/// right stays where it is. None for one that doesn't stretch.
pub fn stretch(model: &Model, e: &Element, len: f64, keep_left: bool) -> Option<Element> {
    let base = base_type_of(model, e)?;
    let s = crate::catalogue::stretch::stretch_of(base.catalogue.as_deref()?)?;
    let len = len.clamp(s.min, s.max);
    let now = type_of(model, e)?.size().x;
    let mut t = (s.make)(len).object;
    for p in &mut t.parts {
        p.material = base
            .parts
            .iter()
            .find(|b| b.name == p.name)
            .and_then(|b| b.material);
    }
    t.catalogue = base.catalogue.clone();
    t.supply = base.supply;
    let mut out = e.clone();
    let ElementKind::Object(o) = &mut out.kind else {
        return None;
    };
    let along = o.to_plan(DVec2::X) - o.to_plan(DVec2::ZERO);
    let half = (len - now) / 2.0;
    o.position += along * if keep_left { half } else { -half };
    let same = (base.size().x - len).abs() < 1e-6;
    o.own = (!same).then(|| Box::new(t));
    Some(out)
}

/// The bath or shower a placed object is, when it is one of the
/// catalogue's: its size and hand can be changed.
pub fn sanitary_of(model: &Model, e: &Element) -> Option<crate::catalogue::Sanitary> {
    crate::catalogue::Sanitary::of_key(base_type_of(model, e)?.catalogue.as_deref()?)
}

/// The changes that make the placed bath or shower `id` the one `to`
/// says: its type of that size and hand added when the model lacks it.
/// Its back stays on the wall, and so does the end the screen leaves
/// closed (the left; the right of a mirrored one). None for another
/// object or when nothing changes.
pub fn set_sanitary(
    model: &Model,
    id: ElementId,
    mut to: crate::catalogue::Sanitary,
) -> Option<Transaction> {
    let before = model.get(id)?.clone();
    let was = sanitary_of(model, &before)?;
    to.shower = was.shower;
    if to.shower {
        let (min, max) = (to.shape.min_size(), crate::catalogue::SHOWER_MAX);
        to.width = to.width.clamp(min, max);
        to.depth = to.depth.clamp(min, max);
    } else {
        to.shape = Default::default();
    }
    if to == was {
        return None;
    }
    let c = to.object();
    let (mut tx, type_id) = add_to_model(model, &c);
    tx.label = if to.mirrored != was.mirrored {
        "Mirror object".into()
    } else if to.shape != was.shape {
        "Object shape".into()
    } else {
        "Object size".into()
    };
    let mut after = before.clone();
    // a name of its own stays
    if after.name == was.object().name {
        after.name = c.name.clone();
    }
    after.of_type = Some(crate::TypeRef::new(type_id));
    if let ElementKind::Object(o) = &mut after.kind {
        o.own = None;
        let along = o.to_plan(DVec2::X) - o.to_plan(DVec2::ZERO);
        let half = (to.width as f64 - was.width as f64) / 2000.0;
        o.position += along * if to.mirrored { -half } else { half };
    }
    Some(tx.replace(before, after))
}

/// A new object of type `type_id`, at no height (the caller sets the
/// type's own [`ObjectType::offset`]).
pub fn instance(
    type_id: ElementId,
    name: &str,
    level: ElementId,
    position: DVec2,
    rotation: f64,
) -> Element {
    let mut e = Element::new(
        name,
        ElementKind::Object(Object::new(level, position, rotation)),
    );
    e.of_type = Some(crate::TypeRef::new(type_id));
    e
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Document;

    fn level(m: &Model) -> ElementId {
        m.levels().next().unwrap().0.id
    }

    #[test]
    fn placing_a_catalogue_object_adds_its_type_once_and_its_materials_by_name() {
        let mut doc = Document::from_model(crate::sample::sample_house());
        let sofa = crate::catalogue::starter("starter/sofa-3").unwrap();
        let l = level(doc.model());
        let before = crate::library::materials(doc.model()).len();
        let (tx, a) = place(doc.model(), &sofa, l, DVec2::new(1.0, 1.0), 0.0);
        doc.commit(tx).unwrap();
        let added = crate::library::materials(doc.model()).len() - before;
        assert!(added >= 2, "{added}");
        let (tx, b) = place(doc.model(), &sofa, l, DVec2::new(3.0, 1.0), 90.0);
        assert_eq!(tx.ops.len(), 1, "the second sofa reuses the type");
        doc.commit(tx).unwrap();
        let m = doc.model();
        let ta = m.get(a).unwrap().of_type.as_ref().unwrap().id;
        let tb = m.get(b).unwrap().of_type.as_ref().unwrap().id;
        assert_eq!(ta, tb);
        assert_eq!(crate::types::instances(m, ta).len(), 2);
        // the parts stand in the model where the sofa is, turned
        let parts = model_parts(m, m.get(b).unwrap());
        assert!(parts.iter().all(|(_, mat)| mat.is_some()));
        let size = type_of(m, m.get(b).unwrap()).unwrap().size();
        for (mesh, _) in &parts {
            for v in &mesh.vertices {
                assert!(v.x <= 3.0 + size.y + 1e-6 && v.x >= 3.0 - 1e-6, "{v}");
            }
        }
        // and back out to the catalogue, materials and all
        let back = from_type(m, ta, "mine/sofa").unwrap();
        assert_eq!(back.object.parts.len(), sofa.object.parts.len());
        assert_eq!(back.materials, sofa.materials);
        let text = back.to_json();
        // (floats read back to within a hair: compare what matters)
        let read = CatalogueObject::from_json(&text).unwrap();
        assert_eq!(
            (&read.key, &read.name, &read.materials),
            (&back.key, &back.name, &back.materials)
        );
        assert!((read.object.size() - back.object.size()).length() < 1e-9);
        // deleting the type deletes its objects with it, in one step
        let model = doc.model().clone();
        doc.commit(crate::types::delete(&model, ta)).unwrap();
        assert!(doc.model().get(a).is_none() && doc.model().get(b).is_none());
        doc.undo();
        assert!(doc.model().get(a).is_some());
    }

    #[test]
    fn heat_pump_units_placed_before_get_their_refrigerant_outlet() {
        use crate::catalogue::heat::{unit, HeatKind};
        use crate::fixture::{connectors, ConnKind};
        let mut doc = Document::from_model(crate::sample::sample_house());
        let l = level(doc.model());
        // an outdoor unit as older versions placed it: no refrigerant stub
        let mut old = unit(HeatKind::HpOutdoorMidea, 6);
        old.object
            .parts
            .retain(|p| !p.name.starts_with("Connection CH "));
        let (tx, id) = place(doc.model(), &old, l, DVec2::new(1.0, 1.0), 0.0);
        doc.commit(tx).unwrap();
        let has = |m: &Model| {
            connectors(m, m.get(id).unwrap())
                .iter()
                .any(|c| c.kind == ConnKind::CH)
        };
        assert!(!has(doc.model()));
        let tx = mend_refrigerant_outlets(doc.model()).unwrap();
        doc.commit(tx).unwrap();
        assert!(has(doc.model()));
        let c = connectors(doc.model(), doc.model().get(id).unwrap());
        assert_eq!(c.iter().find(|c| c.kind == ConnKind::CH).unwrap().dn, 6.0);
        // once
        assert!(mend_refrigerant_outlets(doc.model()).is_none());
    }

    #[test]
    fn room_hrv_units_placed_before_lose_their_rd_bubble() {
        let mut doc = Document::from_model(crate::sample::sample_house());
        let l = level(doc.model());
        let new = crate::catalogue::services::room_hrv("vzt/dec/A50-1", "VENTO", 0.16, 0.45, 2.0);
        assert!(!new
            .object
            .symbol
            .iter()
            .any(|s| matches!(s, SymbolItem::Text { .. })));
        // a unit as 0.9.x placed it: with "RD" by its symbol
        let mut old = new.clone();
        old.object.symbol.push(SymbolItem::Text {
            at: DVec2::new(0.0, -0.25),
            text: "RD".into(),
        });
        let (tx, id) = place(doc.model(), &old, l, DVec2::new(1.0, 1.0), 0.0);
        doc.commit(tx).unwrap();
        let texts = |m: &Model| {
            type_of(m, m.get(id).unwrap())
                .unwrap()
                .symbol
                .iter()
                .filter(|s| matches!(s, SymbolItem::Text { .. }))
                .count()
        };
        assert_eq!(texts(doc.model()), 1);
        let lines = type_of(doc.model(), doc.model().get(id).unwrap())
            .unwrap()
            .symbol
            .len();
        let tx = mend_heat_pump_symbols(doc.model()).unwrap();
        doc.commit(tx).unwrap();
        assert_eq!(texts(doc.model()), 0);
        // its outline and cross stay
        let after = type_of(doc.model(), doc.model().get(id).unwrap())
            .unwrap()
            .symbol
            .len();
        assert_eq!(after, lines - 1);
        // once
        assert!(mend_heat_pump_symbols(doc.model()).is_none());
    }

    #[test]
    fn an_object_near_a_wall_turns_its_back_to_it() {
        let m = crate::sample::sample_house();
        let l = level(&m);
        // the sample's south wall runs along y = 0
        let (at, rot) = against_wall(&m, l, DVec2::new(3.0, 0.4), 0.6).unwrap();
        let o = Object::new(l, at, rot);
        // facing into the house, away from the wall
        assert!(o.facing().y > 0.99, "{:?} {rot}", o.facing());
        assert!(against_wall(&m, l, DVec2::new(3.0, 3.0), 0.6).is_none());
    }

    #[test]
    fn hull_and_recentre() {
        let h = hull(&[
            DVec2::ZERO,
            DVec2::X,
            DVec2::ONE,
            DVec2::Y,
            DVec2::splat(0.5),
        ]);
        assert_eq!(h.len(), 4);
        let mut parts = vec![ObjectPart {
            name: String::new(),
            mesh: EditMesh::cuboid(DVec3::new(2.0, 1.0, 0.5)),
            material: None,
        }];
        for v in &mut parts[0].mesh.vertices {
            *v += DVec3::new(5.0, 5.0, 1.0);
        }
        recentre(&mut parts);
        let t = ObjectType {
            category: ObjectCategory::Other,
            ifc: IfcKind::default(),
            mount: Mount::Floor,
            offset: 0.0,
            parts,
            symbol: vec![],
            catalogue: None,
            supply: None,
            fire: None,
        };
        let (lo, hi) = t.bounds();
        assert!((lo - DVec3::new(-1.0, -1.0, 0.0)).length() < 1e-9, "{lo}");
        assert!((hi - DVec3::new(1.0, 0.0, 0.5)).length() < 1e-9, "{hi}");
        assert_eq!(
            IfcKind::new("IfcSanitaryTerminal", "wc").normalized(),
            IfcKind::new("IfcSanitaryTerminal", "USERDEFINED")
        );
        assert_eq!(class_of_type("IFCFURNITURETYPE"), Some("IfcFurniture"));
        assert_eq!(
            class_of_type("IfcLightFixtureType"),
            Some("IfcLightFixture")
        );
        assert!(predefined_types("IfcOutlet").contains(&"POWEROUTLET"));
    }

    #[test]
    fn fixtures_go_in_at_their_height_and_lights_hang_from_the_ceiling() {
        let mut doc = Document::from_model(crate::sample::sample_house());
        let l = level(doc.model());
        // a socket 300 mm up its wall
        let socket = crate::catalogue::starter("starter/socket-double").unwrap();
        let (tx, s) = place(doc.model(), &socket, l, DVec2::new(3.0, 0.15), 0.0);
        doc.commit(tx).unwrap();
        let e = doc.model().get(s).unwrap();
        assert!((base_z(doc.model(), e).unwrap() - 0.3).abs() < 1e-9);
        assert!(!hung(doc.model(), e));
        // a pendant under the first floor's slab (top 3.0, 250 thick)
        let light = crate::catalogue::starter("starter/ceiling-light").unwrap();
        assert_eq!(light.object.mount, Mount::Ceiling);
        let at = centred(&light.object, DVec2::new(3.0, 2.0), 0.0);
        let (tx, p) = place(doc.model(), &light, l, at, 0.0);
        doc.commit(tx).unwrap();
        let m = doc.model();
        let e = m.get(p).unwrap();
        assert!((ceiling_at(m, l, DVec2::new(3.0, 2.0)) - 2.75).abs() < 1e-9);
        let top = model_parts(m, e)
            .iter()
            .flat_map(|(mesh, _)| mesh.vertices.iter().map(|v| v.z))
            .fold(f64::MIN, f64::max);
        assert!((top - 2.75).abs() < 1e-9, "{top}");
        // centred where asked
        let (lo, hi) = type_of(m, e).unwrap().bounds();
        let ElementKind::Object(o) = &e.kind else {
            unreachable!()
        };
        let middle = o.to_plan((lo.truncate() + hi.truncate()) / 2.0);
        assert!((middle - DVec2::new(3.0, 2.0)).length() < 1e-9, "{middle}");
        // moving it down 200 lowers it from the ceiling
        let moved = crate::transform::transformed(
            m,
            e,
            &crate::transform::Xform::Move(DVec3::new(0.0, 0.0, -0.2)),
        )
        .unwrap();
        let ElementKind::Object(o) = &moved.kind else {
            unreachable!()
        };
        assert!((o.offset - 0.2).abs() < 1e-9);
        let z = base_z(m, &moved).unwrap();
        assert!((z - (base_z(m, e).unwrap() - 0.2)).abs() < 1e-9);
        // and the offset that puts it somewhere is the inverse
        let t = type_of(m, e).unwrap();
        assert!((offset_for(m, o, t, z) - 0.2).abs() < 1e-9);
        // with no slab over it, the level's top is its ceiling
        let first = m
            .levels()
            .max_by(|a, b| a.1.elevation.total_cmp(&b.1.elevation))
            .unwrap()
            .0
            .id;
        assert!((ceiling_at(m, first, DVec2::new(3.0, 2.0)) - 6.0).abs() < 1e-9);
    }

    #[test]
    fn object_types_from_older_files_still_read() {
        // a type written before mounting heights and ceilings existed
        let old = r#"{"category":"Kitchen","ifc":{"class":"IfcFurniture","predefined":"USERDEFINED"},"mount":"Wall","parts":[]}"#;
        let t: ObjectType = serde_json::from_str(old).unwrap();
        assert_eq!((t.mount, t.offset), (Mount::Wall, 0.0));
        let new = ObjectType {
            mount: Mount::Ceiling,
            offset: 0.1,
            category: ObjectCategory::Lighting,
            ..t
        };
        let text = serde_json::to_string(&new).unwrap();
        assert!(text.contains(r#""mount":"Ceiling""#) && text.contains(r#""offset":0.1"#));
        assert_eq!(serde_json::from_str::<ObjectType>(&text).unwrap(), new);
        // a zero height is left out, so unchanged types write as before
        let plain = serde_json::to_string(&ObjectType { offset: 0.0, ..new }).unwrap();
        assert!(!plain.contains("offset"));
        assert_eq!(Mount::from_label("ceiling"), Mount::Ceiling);
        assert_eq!(
            ObjectCategory::from_label("Heating and ventilation"),
            ObjectCategory::Hvac
        );
    }

    /// The kitchen's and laundry's appliances carry their electricity,
    /// the cooker its gas when it is a gas one; a type's own figures win.
    #[test]
    fn appliances_take_their_power_and_a_gas_cooker_its_gas() {
        let t = |k: &str| {
            crate::catalogue::starter(&format!("starter/{k}"))
                .unwrap()
                .object
        };
        let fridge = Supply::of(&t("fridge-freezer")).unwrap();
        assert_eq!(fridge.power_w, Some(150.0));
        assert!(!fridge.three_phase && !fridge.own_circuit);
        let mut cooker = t("cooker-600");
        assert_eq!(Supply::of(&cooker), Some(Supply::ELECTRIC_COOKER));
        assert_eq!(
            Supply::ELECTRIC_COOKER.electric_text().unwrap(),
            "10 kW / 400 V 3N"
        );
        for k in ["pd-pracka", "dishwasher-600", "dryer-600"] {
            let s = Supply::of(&t(k)).unwrap();
            assert!(s.own_circuit && s.power_w.is_some(), "{k}");
        }
        assert!(Supply::of(&t("sofa-3")).is_none());
        // the tall cabinet's built-in Bosch BFL524MS0 (1270 W) on a socket circuit; the
        // pantry takes nothing
        // a Midea heat pump's units by their catalogue keys, as placed
        let mut out = t("sofa-3");
        out.catalogue = Some("starter/heat-tcvonkmidea-10".into());
        let s = Supply::of(&out).unwrap();
        assert_eq!(s.power_w, Some(17.0 * 230.0));
        assert!(s.own_circuit && !s.three_phase);
        out.catalogue = Some("starter/heat-tcvnutzasmidea240-10".into());
        assert_eq!(Supply::of(&out).unwrap().power_w, Some(14.3 * 230.0));
        // a Panasonic J kit: supply 1 (25 A at 9 kW) on the outdoor unit,
        // the 3 kW backup heater and pump on the indoor one; a boiler's own
        out.catalogue = Some("starter/heat-tcvonk-9".into());
        assert_eq!(Supply::of(&out).unwrap().power_w, Some(25.0 * 230.0));
        out.catalogue = Some("starter/heat-tcvnut-9".into());
        assert_eq!(Supply::of(&out).unwrap().power_w, Some(3_120.0));
        out.catalogue = Some("starter/heat-kotol-20".into());
        assert_eq!(Supply::of(&out).unwrap().power_w, Some(100.0));
        let mw = Supply::of(&t("tall-cabinet-microwave-600")).unwrap();
        assert_eq!(mw.power_w, Some(1_270.0));
        assert!(!mw.own_circuit && !mw.three_phase);
        assert!(Supply::of(&t("tall-pantry-600")).is_none());
        let size = t("tall-pantry-600").size();
        assert!((size.x - 0.6).abs() < 1e-9 && (size.z - 2.08).abs() < 1e-9);
        assert!((size.y - 0.621).abs() < 1e-9);
        // a gas cooker: its gas tap behind it
        let mut m = crate::starter::starter_house();
        let level = m.levels().next().unwrap().0.id;
        cooker.supply = None;
        let c = crate::catalogue::starter("starter/cooker-600").unwrap();
        let (tx, id) = place(&m, &c, level, DVec2::new(1.0, 1.0), 0.0);
        tx.apply(&mut m).unwrap();
        let (ty, _) = crate::types::type_of(&m, m.get(id).unwrap()).unwrap();
        let before = ty.clone();
        let mut after = before.clone();
        if let ElementKind::ElementType(t) = &mut after.kind {
            if let crate::TypeParams::Object(o) = &mut t.params {
                o.supply = Some(Supply::GAS_COOKER);
            }
        }
        crate::Transaction::new("gas")
            .replace(before, after)
            .apply(&mut m)
            .unwrap();
        let conns = crate::fixture::connectors(&m, m.get(id).unwrap());
        assert_eq!(conns.len(), 1);
        assert_eq!(conns[0].kind, crate::fixture::ConnKind::P);
        // the dishwasher in its cabinet: water and waste
        let kinds: Vec<_> = crate::fixture::local_connectors(
            crate::fixture::family_of_type(&t("dishwasher-600")).unwrap(),
            None,
        )
        .into_iter()
        .map(|c| c.kind)
        .collect();
        assert!(kinds.contains(&crate::fixture::ConnKind::SV));
        assert!(kinds.contains(&crate::fixture::ConnKind::K));
    }
}
