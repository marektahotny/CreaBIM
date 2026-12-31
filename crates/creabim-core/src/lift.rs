//! Lifts (George 2026-12-22: "ako kniznicny prvok nam chyba vytah, ale je
//! tam vela moznosti co vytah moze a ako moze mat nadstavene. napriklad
//! dvere na podestach, medzipodestach"): one element with its car, its doors
//! at every stop, its shaft, pit, headroom and machine room. It stops on the
//! storeys it passes and on half-landings between them, and its doors open
//! on any side of the car. The floors it passes through open for it.
//!
//! After Lapin BIM's ElevatorSpec.cs, ElevatorBuilder.cs and VacuumLift.cs,
//! used under the MIT License: Copyright (c) 2026 Ciuntuc BIM Studio S.R.L.
//! The clearances round the car, the pit and the headroom are indicative, as
//! there; the maker's own are typed over them.

use crate::{ElementId, ElementKind, Model};
use glam::DVec2;
use serde::{Deserialize, Serialize};

fn off(b: &bool) -> bool {
    !*b
}

fn zero(v: &f64) -> bool {
    *v == 0.0
}

/// What moves it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LiftDrive {
    /// Ropes and a counterweight, the machine in a room of its own.
    Traction,
    /// The same with the machine in the shaft's headroom.
    #[default]
    RoomLess,
    /// A jack from the pit, its power unit in a room beside the shaft.
    Hydraulic,
    /// A slow lift for a house, with a shallow pit.
    Home,
    /// A cabin in a clear round tube, lifted by air.
    Vacuum,
}

impl LiftDrive {
    pub const ALL: [LiftDrive; 5] = [
        LiftDrive::Traction,
        LiftDrive::RoomLess,
        LiftDrive::Hydraulic,
        LiftDrive::Home,
        LiftDrive::Vacuum,
    ];

    pub fn label(self) -> &'static str {
        match self {
            LiftDrive::Traction => "Traction, with a machine room",
            LiftDrive::RoomLess => "Traction, no machine room",
            LiftDrive::Hydraulic => "Hydraulic",
            LiftDrive::Home => "Home lift",
            LiftDrive::Vacuum => "Vacuum, in a round tube",
        }
    }

    /// The clear widths round the car in the shaft: at a plain side, in the
    /// counterweight's (or the jack's) zone, by doors, behind the car.
    fn clearances(self) -> [f64; 4] {
        match self {
            LiftDrive::Traction => [0.15, 0.35, 0.40, 0.30],
            LiftDrive::RoomLess => [0.15, 0.40, 0.40, 0.30],
            LiftDrive::Hydraulic => [0.15, 0.30, 0.40, 0.30],
            LiftDrive::Home | LiftDrive::Vacuum => [0.07, 0.12, 0.15, 0.08],
        }
    }
}

/// A side of the lift, as the plan shows it before it is turned: the front
/// is down the plan.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LiftSide {
    #[default]
    Front,
    Right,
    Back,
    Left,
}

impl LiftSide {
    pub const ALL: [LiftSide; 4] = [
        LiftSide::Front,
        LiftSide::Right,
        LiftSide::Back,
        LiftSide::Left,
    ];

    pub fn label(self) -> &'static str {
        match self {
            LiftSide::Front => "In front",
            LiftSide::Right => "On the right",
            LiftSide::Back => "Behind",
            LiftSide::Left => "On the left",
        }
    }

    /// The point `along` this side and `out` from the lift's middle, in the
    /// lift's own frame.
    pub fn at(self, along: f64, out: f64) -> DVec2 {
        match self {
            LiftSide::Front => DVec2::new(along, -out),
            LiftSide::Right => DVec2::new(out, along),
            LiftSide::Back => DVec2::new(-along, out),
            LiftSide::Left => DVec2::new(-out, -along),
        }
    }

    /// How far this side of a rectangle of half size `half` runs along, and
    /// how far out it is.
    pub fn reach(self, half: DVec2) -> (f64, f64) {
        match self {
            LiftSide::Front | LiftSide::Back => (half.x, half.y),
            _ => (half.y, half.x),
        }
    }

    fn mirrored(self) -> LiftSide {
        match self {
            LiftSide::Right => LiftSide::Left,
            LiftSide::Left => LiftSide::Right,
            s => s,
        }
    }
}

/// Where the machine stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MachineRoom {
    None,
    /// On the shaft.
    Top,
    /// Beside the shaft at the lowest stop.
    Beside,
}

impl MachineRoom {
    pub const ALL: [MachineRoom; 3] = [MachineRoom::None, MachineRoom::Top, MachineRoom::Beside];

    pub fn label(self) -> &'static str {
        match self {
            MachineRoom::None => "No machine room",
            MachineRoom::Top => "On the shaft",
            MachineRoom::Beside => "Beside the shaft, at the lowest stop",
        }
    }
}

/// What its shaft is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LiftShaft {
    /// Walls of its own, of its material.
    #[default]
    Walls,
    Glass,
    /// None of its own: it stands between walls drawn for it.
    Drawn,
}

impl LiftShaft {
    pub const ALL: [LiftShaft; 3] = [LiftShaft::Walls, LiftShaft::Glass, LiftShaft::Drawn];

    pub fn label(self) -> &'static str {
        match self {
            LiftShaft::Walls => "Walls of its own",
            LiftShaft::Glass => "Glass shaft",
            LiftShaft::Drawn => "Between drawn walls",
        }
    }
}

/// A stop: on a level, or on a half-landing `offset` above it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LiftStop {
    pub level: ElementId,
    #[serde(default, skip_serializing_if = "zero")]
    pub offset: f64,
    /// The sides its doors are on; none: it goes past without stopping.
    #[serde(default)]
    pub doors: Vec<LiftSide>,
}

/// A vacuum lift's tube.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct LiftTube {
    /// Outside.
    pub diameter: f64,
    /// The cabin's, outside; none: 120 mm less.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cabin: Option<f64>,
    /// The posts of its frame.
    pub posts: u32,
    /// Its doors swing; else they slide round the tube.
    #[serde(default, skip_serializing_if = "off")]
    pub swing: bool,
}

impl Default for LiftTube {
    fn default() -> Self {
        LiftTube {
            diameter: 0.933,
            cabin: None,
            posts: 4,
            swing: false,
        }
    }
}

impl LiftTube {
    pub fn cabin_in(&self) -> f64 {
        self.cabin
            .unwrap_or(self.diameter - 0.12)
            .clamp(0.4, self.diameter - 0.08)
    }
}

/// A lift.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Lift {
    /// Its lowest stop.
    pub level: ElementId,
    /// Its highest; none: the level above its lowest.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub top_level: Option<ElementId>,
    /// The middle of the shaft's clear plan.
    pub at: DVec2,
    /// Degrees anticlockwise; at 0 its front is down the plan.
    #[serde(default, skip_serializing_if = "zero")]
    pub rotation: f64,
    /// Above its lowest level.
    #[serde(default, skip_serializing_if = "zero")]
    pub base_offset: f64,
    #[serde(default)]
    pub drive: LiftDrive,
    /// Rated load, kg.
    pub load: f64,
    /// Its passengers; none: one for each 75 kg.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub persons: Option<u32>,
    /// m/s.
    pub speed: f64,
    /// The car's clear width, depth and height.
    pub car: [f64; 3],
    #[serde(default, skip_serializing_if = "off")]
    pub glass_car: bool,
    /// Its doors' clear width and height, in the car and at every stop.
    pub door: [f64; 2],
    /// The panels part in the middle; else they slide to one side.
    #[serde(default, skip_serializing_if = "off")]
    pub centre_opening: bool,
    pub panels: u32,
    /// The sides its doors are on at a storey with nothing set of its own.
    #[serde(default)]
    pub doors: Vec<LiftSide>,
    /// The stops set by hand: storeys with other doors than the rest or
    /// none, and half-landings.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub stops: Vec<LiftStop>,
    /// The counterweight's side (a hydraulic lift's jack's).
    #[serde(default)]
    pub counterweight: LiftSide,
    /// The shaft's clear width and depth; none: what the car and the doors
    /// need.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub clear: Option<[f64; 2]>,
    /// Under the lowest stop; none: by the drive and the speed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pit: Option<f64>,
    /// From the highest stop to the shaft's cap; likewise.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub headroom: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub machine_room: Option<MachineRoom>,
    #[serde(default)]
    pub shaft: LiftShaft,
    /// The shaft's walls'.
    pub thickness: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub material: Option<ElementId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tube: Option<LiftTube>,
    /// For firefighters.
    #[serde(default, skip_serializing_if = "off")]
    pub fire: bool,
    /// For goods, with people along.
    #[serde(default, skip_serializing_if = "off")]
    pub goods: bool,
    /// For evacuation.
    #[serde(default, skip_serializing_if = "off")]
    pub evacuation: bool,
}

/// A kind of lift to start from.
#[derive(Clone, Copy, Debug)]
pub struct LiftKind {
    pub label: &'static str,
    pub drive: LiftDrive,
    pub load: f64,
    pub persons: u32,
    pub speed: f64,
    pub car: [f64; 3],
    pub door: [f64; 2],
    pub centre: bool,
    pub panels: u32,
    pub glass: bool,
    pub through: bool,
    pub goods: bool,
    /// A vacuum lift's tube, whether its doors swing.
    pub tube: Option<(f64, bool)>,
}

#[allow(clippy::too_many_arguments)]
const fn kind(
    label: &'static str,
    drive: LiftDrive,
    (load, persons, speed): (f64, u32, f64),
    car: [f64; 3],
    door: [f64; 2],
    (centre, panels): (bool, u32),
) -> LiftKind {
    LiftKind {
        label,
        drive,
        load,
        persons,
        speed,
        car,
        door,
        centre,
        panels,
        glass: false,
        through: false,
        goods: false,
        tube: None,
    }
}

const fn vacuum(
    label: &'static str,
    (load, persons): (f64, u32),
    door: f64,
    d: f64,
    swing: bool,
) -> LiftKind {
    LiftKind {
        tube: Some((d, swing)),
        ..kind(
            label,
            LiftDrive::Vacuum,
            (load, persons, 0.15),
            [d - 0.12, d - 0.12, 2.05],
            [door, 1.95],
            (false, 1),
        )
    }
}

/// The kinds the tool offers.
pub const KINDS: [LiftKind; 15] = {
    use LiftDrive::*;
    [
        kind(
            "Small residential, 320 kg",
            RoomLess,
            (320.0, 4, 1.0),
            [0.9, 1.0, 2.1],
            [0.7, 2.0],
            (false, 2),
        ),
        kind(
            "Passenger, 450 kg",
            RoomLess,
            (450.0, 6, 1.0),
            [1.0, 1.25, 2.2],
            [0.8, 2.0],
            (false, 2),
        ),
        kind(
            "Passenger, 630 kg",
            RoomLess,
            (630.0, 8, 1.0),
            [1.1, 1.4, 2.2],
            [0.9, 2.0],
            (false, 2),
        ),
        kind(
            "Passenger with a machine room, 630 kg",
            Traction,
            (630.0, 8, 1.0),
            [1.1, 1.4, 2.2],
            [0.8, 2.0],
            (false, 2),
        ),
        kind(
            "Passenger, 800 kg",
            Traction,
            (800.0, 10, 1.0),
            [1.35, 1.4, 2.3],
            [0.9, 2.1],
            (true, 2),
        ),
        kind(
            "Passenger, 1000 kg",
            Traction,
            (1000.0, 13, 1.6),
            [1.6, 1.4, 2.3],
            [1.1, 2.1],
            (true, 2),
        ),
        kind(
            "Passenger for a stretcher, 1000 kg",
            RoomLess,
            (1000.0, 13, 1.0),
            [1.1, 2.1, 2.2],
            [0.9, 2.1],
            (false, 2),
        ),
        LiftKind {
            through: true,
            ..kind(
                "Hospital bed lift, 1275 kg",
                Traction,
                (1275.0, 17, 1.0),
                [1.2, 2.3, 2.3],
                [1.1, 2.1],
                (false, 3),
            )
        },
        LiftKind {
            goods: true,
            ..kind(
                "Goods lift, 2000 kg",
                Traction,
                (2000.0, 26, 0.5),
                [1.5, 2.7, 2.3],
                [1.5, 2.3],
                (false, 2),
            )
        },
        kind(
            "Hydraulic, 630 kg",
            Hydraulic,
            (630.0, 8, 0.63),
            [1.1, 1.4, 2.2],
            [0.8, 2.0],
            (false, 2),
        ),
        LiftKind {
            glass: true,
            ..kind(
                "Glass car in a glass shaft, 630 kg",
                RoomLess,
                (630.0, 8, 1.0),
                [1.1, 1.4, 2.2],
                [0.8, 2.0],
                (true, 2),
            )
        },
        kind(
            "Home lift, 250 kg",
            Home,
            (250.0, 3, 0.15),
            [0.8, 0.95, 2.0],
            [0.7, 2.0],
            (false, 2),
        ),
        vacuum("Vacuum lift, one person", (160.0, 1), 0.52, 0.75, false),
        vacuum("Vacuum lift, two persons", (205.0, 2), 0.6, 0.933, false),
        vacuum("Vacuum lift, wheelchair", (240.0, 2), 0.8, 1.3, true),
    ]
};

/// Rounded to 50 mm.
fn by_50(v: f64) -> f64 {
    (v * 20.0).round() / 20.0
}

/// The shaft's own floor and cap.
pub const SLAB: f64 = 0.2;
/// A machine room's clear height.
pub const ROOM_HEIGHT: f64 = 2.4;
/// The walls of one on a glass shaft at least; of one beside the shaft, its
/// clear size, and the door of either.
pub const TOP_WALL: f64 = 0.1;
pub const ROOM_WALL: f64 = 0.15;
pub const ROOM: [f64; 2] = [1.6, 2.0];
pub const ROOM_DOOR: [f64; 2] = [0.9, 2.0];
/// The wall of the car.
pub const CAR_WALL: f64 = 0.04;
/// A vacuum lift: its head on the tube, the ring it stands on, its posts.
pub const TUBE_HEAD: f64 = 0.55;
pub const TUBE_RING: f64 = 0.08;
pub const TUBE_POST: f64 = 0.05;

/// A stop as laid out.
#[derive(Clone, Debug, PartialEq)]
pub struct StopAt {
    pub level: ElementId,
    pub offset: f64,
    pub z: f64,
    pub doors: Vec<LiftSide>,
}

/// A lift laid out, in its own frame about the middle of the clear shaft.
#[derive(Clone, Debug, PartialEq)]
pub struct LiftLayout {
    /// The shaft's clear width and depth.
    pub clear: [f64; 2],
    /// Its walls'; 0 between drawn ones.
    pub wall: f64,
    /// The car's clear rectangle.
    pub car: [DVec2; 2],
    /// Lowest first.
    pub stops: Vec<StopAt>,
    /// The pit's floor, the cap's underside.
    pub z: (f64, f64),
    pub room: MachineRoom,
}

impl Lift {
    /// A lift of `k` with the middle of its shaft at `at`.
    pub fn new(level: ElementId, at: DVec2, k: &LiftKind) -> Lift {
        let mut l = Lift {
            level,
            top_level: None,
            at,
            rotation: 0.0,
            base_offset: 0.0,
            drive: k.drive,
            load: k.load,
            persons: None,
            speed: k.speed,
            car: k.car,
            glass_car: false,
            door: k.door,
            centre_opening: k.centre,
            panels: k.panels,
            doors: vec![LiftSide::Front],
            stops: vec![],
            counterweight: LiftSide::Left,
            clear: None,
            pit: None,
            headroom: None,
            machine_room: None,
            shaft: LiftShaft::Walls,
            thickness: 0.2,
            material: None,
            tube: None,
            fire: false,
            goods: false,
            evacuation: false,
        };
        l.become_kind(k);
        l
    }

    /// Takes the drive, the load, the car and the doors of `k`; it keeps
    /// its place and its stops.
    pub fn become_kind(&mut self, k: &LiftKind) {
        self.drive = k.drive;
        self.load = k.load;
        self.persons = Some(k.persons);
        self.speed = k.speed;
        self.car = k.car;
        self.door = k.door;
        self.centre_opening = k.centre;
        self.panels = k.panels;
        self.glass_car = k.glass;
        self.goods = k.goods;
        (self.clear, self.pit, self.headroom, self.machine_room) = (None, None, None, None);
        if self.shaft != LiftShaft::Drawn {
            self.shaft = if k.glass {
                LiftShaft::Glass
            } else {
                LiftShaft::Walls
            };
        }
        self.thickness = match k.drive {
            _ if k.glass => 0.05,
            LiftDrive::Home => 0.15,
            _ => 0.2,
        };
        self.tube = k.tube.map(|(diameter, swing)| LiftTube {
            diameter,
            swing,
            ..Default::default()
        });
        if k.through && !self.doors.contains(&LiftSide::Back) {
            self.doors.push(LiftSide::Back);
        }
    }

    pub fn is_vacuum(&self) -> bool {
        self.drive == LiftDrive::Vacuum
    }

    pub fn tube_in(&self) -> LiftTube {
        self.tube.unwrap_or_default()
    }

    pub fn persons_in(&self) -> u32 {
        self.persons
            .unwrap_or((self.load / 75.0 + 1e-9).floor().max(1.0) as u32)
    }

    /// Its panels: an even number of those that part in the middle.
    pub fn panels_in(&self) -> u32 {
        match (self.centre_opening, self.panels) {
            (true, 0..=2) => 2,
            (true, _) => 4,
            (false, n) => n.clamp(1, 3),
        }
    }

    pub fn pit_in(&self) -> f64 {
        let v = match self.drive {
            LiftDrive::Vacuum => return 0.0,
            LiftDrive::Traction => 1.2 + 0.25 * self.speed,
            LiftDrive::RoomLess => 1.1 + 0.15 * self.speed,
            LiftDrive::Hydraulic => 1.2,
            LiftDrive::Home => 0.15,
        };
        self.pit.unwrap_or(by_50(v))
    }

    pub fn headroom_in(&self) -> f64 {
        let v = match self.drive {
            LiftDrive::Vacuum => return self.car[2] + 0.25,
            LiftDrive::Traction => 3.4 + 0.3 * self.speed,
            LiftDrive::RoomLess => 3.4 + 0.2 * self.speed,
            LiftDrive::Hydraulic => 3.5,
            LiftDrive::Home => 2.5,
        };
        self.headroom.unwrap_or(by_50(v))
    }

    pub fn room_in(&self) -> MachineRoom {
        if self.is_vacuum() {
            return MachineRoom::None;
        }
        self.machine_room.unwrap_or(match self.drive {
            LiftDrive::Traction => MachineRoom::Top,
            LiftDrive::Hydraulic => MachineRoom::Beside,
            _ => MachineRoom::None,
        })
    }

    /// The level of its highest stop.
    pub fn top(&self, model: &Model) -> ElementId {
        self.top_level
            .filter(|t| model.level(*t).is_some())
            .or_else(|| crate::members::level_above(model, self.level))
            .unwrap_or(self.level)
    }

    /// Its stops, lowest first: every storey from its lowest to its highest
    /// one, with the doors set for it or the lift's own, and the
    /// half-landings. A storey it goes past has no doors.
    pub fn stops_in(&self, model: &Model) -> Vec<StopAt> {
        let elev = |l: ElementId| model.level(l).map_or(0.0, |l| l.elevation);
        let (a, b) = (elev(self.level), elev(self.top(model)));
        let (lo, hi) = (a.min(b), a.max(b));
        let mut out: Vec<StopAt> = model
            .levels()
            .filter(|(e, l)| {
                e.id == self.level || (l.elevation >= lo - 1e-6 && l.elevation <= hi + 1e-6)
            })
            .map(|(e, l)| {
                let own = self
                    .stops
                    .iter()
                    .find(|s| s.level == e.id && s.offset == 0.0);
                StopAt {
                    level: e.id,
                    offset: 0.0,
                    z: l.elevation + self.base_offset,
                    doors: own.map_or_else(|| self.doors.clone(), |s| s.doors.clone()),
                }
            })
            .collect();
        for s in self.stops.iter().filter(|s| s.offset != 0.0) {
            if model.level(s.level).is_some() {
                out.push(StopAt {
                    level: s.level,
                    offset: s.offset,
                    z: elev(s.level) + s.offset + self.base_offset,
                    doors: s.doors.clone(),
                });
            }
        }
        out.sort_by(|a, b| a.z.total_cmp(&b.z));
        out
    }

    /// The doors of the stop on `level`, `offset` above it, are `doors`.
    pub fn set_stop(&mut self, level: ElementId, offset: f64, doors: Vec<LiftSide>) {
        let same = |s: &LiftStop| s.level == level && (s.offset - offset).abs() < 1e-9;
        if offset == 0.0 && doors == self.doors {
            self.stops.retain(|s| !same(s));
        } else if let Some(s) = self.stops.iter_mut().find(|s| same(s)) {
            s.doors = doors;
        } else {
            self.stops.push(LiftStop {
                level,
                offset,
                doors,
            });
        }
    }

    /// The sides the car has doors on.
    pub fn door_sides(&self, stops: &[StopAt]) -> Vec<LiftSide> {
        LiftSide::ALL
            .into_iter()
            .filter(|s| stops.iter().any(|x| x.doors.contains(s)))
            .collect()
    }

    /// The width of shaft wall its landing doors need to slide along.
    fn door_wall(&self) -> f64 {
        let (w, n) = (self.door[0], self.panels_in());
        if self.centre_opening {
            w * if n >= 4 { 1.5 } else { 2.0 }
        } else {
            w * (1.0 + 1.0 / f64::from(n))
        }
    }

    /// The clear widths round the car: in front, right, behind, left.
    fn round_car(&self, doors: &[LiftSide]) -> [f64; 4] {
        let [plain, zone, door, back] = self.drive.clearances();
        LiftSide::ALL.map(|s| {
            let mut v = match s {
                LiftSide::Back => back,
                _ => plain,
            };
            if s == self.counterweight {
                v = zone;
            }
            if doors.contains(&s) {
                v = v.max(door);
            }
            v
        })
    }

    /// The least clear shaft its car, its counterweight and its doors need.
    pub fn clear_needed(&self, doors: &[LiftSide]) -> [f64; 2] {
        if self.is_vacuum() {
            return [self.tube_in().diameter; 2];
        }
        let [f, r, b, l] = self.round_car(doors);
        let wall = |a, b| {
            if doors.contains(&a) || doors.contains(&b) {
                self.door_wall() + 0.1
            } else {
                0.0
            }
        };
        [
            (self.car[0] + l + r).max(wall(LiftSide::Front, LiftSide::Back)),
            (self.car[1] + f + b).max(wall(LiftSide::Left, LiftSide::Right)),
        ]
    }

    pub fn layout(&self, model: &Model) -> LiftLayout {
        let stops = self.stops_in(model);
        let doors = self.door_sides(&stops);
        let [f, r, b, l] = self.round_car(&doors);
        let clear = match self.clear {
            Some(c) if !self.is_vacuum() => c,
            _ => self.clear_needed(&doors),
        };
        let (z0, z1) = (
            stops.first().map_or(0.0, |s| s.z),
            stops.last().map_or(0.0, |s| s.z),
        );
        // the car between its clearances, in the middle of any room left
        let c = DVec2::new(l - r, f - b) / 2.0;
        let half = DVec2::new(self.car[0], self.car[1]) / 2.0;
        LiftLayout {
            clear,
            wall: match self.shaft {
                _ if self.is_vacuum() => 0.0,
                LiftShaft::Drawn => 0.0,
                _ => self.thickness,
            },
            car: [c - half, c + half],
            stops,
            z: (z0 - self.pit_in(), z1 + self.headroom_in()),
            // between drawn walls it is drawn too
            room: if self.shaft == LiftShaft::Drawn {
                MachineRoom::None
            } else {
                self.room_in()
            },
        }
    }

    /// A point of the lift's own frame in the plan.
    pub fn to_plan(&self, p: DVec2) -> DVec2 {
        self.at + DVec2::from_angle(self.rotation.to_radians()).rotate(p)
    }

    /// Its outline in plan, its walls included, anticlockwise.
    pub fn outline(&self, model: &Model) -> Vec<DVec2> {
        let l = self.layout(model);
        let grow = if self.is_vacuum() { TUBE_POST } else { l.wall };
        let h = DVec2::from(l.clear) / 2.0 + DVec2::splat(grow);
        if self.is_vacuum() {
            return circle(h.x).into_iter().map(|p| self.to_plan(p)).collect();
        }
        rect(-h, h).map(|p| self.to_plan(p)).to_vec()
    }

    /// From the underside of its pit's floor to the top of its cap or its
    /// machine room.
    pub fn span(&self, model: &Model) -> (f64, f64) {
        let l = self.layout(model);
        if self.is_vacuum() {
            return (l.z.0, l.z.1 + TUBE_HEAD);
        }
        // between drawn walls the pit and the cap are drawn too
        let slab = if l.wall > 0.0 { SLAB } else { 0.0 };
        let room = match l.room {
            MachineRoom::Top => ROOM_HEIGHT + SLAB,
            _ => 0.0,
        };
        (l.z.0 - slab, l.z.1 + slab + room)
    }

    /// The outline and the heights of the hole it makes in the floors and
    /// roofs it passes through.
    pub fn hole(&self, model: &Model) -> (Vec<DVec2>, f64, f64) {
        let (z0, z1) = self.span(model);
        let l = self.layout(model);
        // a vacuum lift stands on its lowest floor
        let from = if self.is_vacuum() { l.z.0 + 0.01 } else { z0 };
        (self.outline(model), from, z1)
    }

    /// From its lowest to its highest stop.
    pub fn travel(&self, model: &Model) -> f64 {
        let served: Vec<f64> = self
            .stops_in(model)
            .iter()
            .filter(|s| !s.doors.is_empty())
            .map(|s| s.z)
            .collect();
        match (served.first(), served.last()) {
            (Some(a), Some(b)) => b - a,
            _ => 0.0,
        }
    }

    /// The machine room beside the shaft: its side, its middle, half its
    /// clear size.
    pub fn beside(&self, lay: &LiftLayout) -> Option<(LiftSide, DVec2, DVec2)> {
        if lay.room != MachineRoom::Beside {
            return None;
        }
        let sides = self.door_sides(&lay.stops);
        let s = std::iter::once(self.counterweight)
            .chain([LiftSide::Left, LiftSide::Right, LiftSide::Back])
            .find(|s| !sides.contains(s))?;
        let (_, out) = s.reach(DVec2::from(lay.clear) / 2.0);
        let c = s.at(0.0, out + lay.wall + ROOM_WALL + ROOM[0] / 2.0);
        let half = match s {
            LiftSide::Left | LiftSide::Right => DVec2::new(ROOM[0], ROOM[1]),
            _ => DVec2::new(ROOM[1], ROOM[0]),
        } / 2.0;
        Some((s, c, half))
    }

    /// What it takes of the floor at height `z`: its shaft's outline, and
    /// its machine room's beside it.
    pub fn taken(&self, model: &Model, z: f64) -> Vec<Vec<DVec2>> {
        let (z0, z1) = self.span(model);
        if z < z0 - 1e-6 || z > z1 - 1e-6 {
            return vec![];
        }
        let mut out = vec![self.outline(model)];
        let lay = self.layout(model);
        let low = lay.stops.first().map_or(0.0, |s| s.z);
        if (low - z).abs() < 0.5 {
            if let Some((_, c, half)) = self.beside(&lay) {
                let half = half + DVec2::splat(ROOM_WALL);
                out.push(rect(c - half, c + half).map(|p| self.to_plan(p)).to_vec());
            }
        }
        out
    }

    /// The volume of its own shaft and its machine room: the walls less
    /// their openings, the floors and the caps. A glass shaft: its pit.
    pub fn shaft_volume(&self, model: &Model) -> f64 {
        if self.is_vacuum() || self.shaft == LiftShaft::Drawn {
            return 0.0;
        }
        let l = self.layout(model);
        let [x, y] = l.clear;
        let ring = |x: f64, y: f64, t: f64| (x + 2.0 * t) * (y + 2.0 * t) - x * y;
        let whole = |t: f64| (x + 2.0 * t) * (y + 2.0 * t);
        let t = l.wall;
        let low = l.stops.first().map_or(0.0, |s| s.z);
        let shaft = if self.shaft == LiftShaft::Glass {
            whole(t) * SLAB + ring(x, y, t) * (low - l.z.0)
        } else {
            let doors: usize = l.stops.iter().map(|s| s.doors.len()).sum();
            whole(t) * 2.0 * SLAB + ring(x, y, t) * (l.z.1 - l.z.0)
                - doors as f64 * self.door[0] * self.door[1] * t
        };
        let room = match l.room {
            MachineRoom::None => 0.0,
            MachineRoom::Top => {
                let t = t.max(TOP_WALL);
                ring(x, y, t) * ROOM_HEIGHT + whole(t) * SLAB - ROOM_DOOR[0] * ROOM_DOOR[1] * t
            }
            MachineRoom::Beside => {
                let ([a, b], t) = (ROOM, ROOM_WALL);
                ring(a, b, t) * ROOM_HEIGHT + (a + 2.0 * t) * (b + 2.0 * t) * t
                    - ROOM_DOOR[0] * ROOM_DOOR[1] * t
            }
        };
        shaft + room
    }

    /// What does not fit in it, in words.
    pub fn problems(&self, model: &Model) -> Vec<&'static str> {
        let mut out = vec![];
        let stops = self.stops_in(model);
        let doors = self.door_sides(&stops);
        if stops.iter().filter(|s| !s.doors.is_empty()).count() < 2 {
            out.push("It stops at one place only: set its highest level or add a stop.");
        }
        if self.is_vacuum() {
            if self.door[0] > self.tube_in().diameter * 0.9 {
                out.push("The door is wider than the tube allows.");
            }
            return out;
        }
        let side = |s: &LiftSide| match s {
            LiftSide::Front | LiftSide::Back => self.car[0],
            _ => self.car[1],
        };
        if doors.iter().any(|s| self.door[0] > side(s) + 1e-6) {
            out.push("The door is wider than the car.");
        }
        if self.door[1] > self.car[2] + 1e-6 {
            out.push("The door is higher than the car.");
        }
        if doors.contains(&self.counterweight) {
            out.push("The counterweight is on a side with doors: move it to another one.");
        }
        let need = self.clear_needed(&doors);
        if self
            .clear
            .is_some_and(|c| c[0] < need[0] - 1e-6 || c[1] < need[1] - 1e-6)
        {
            out.push("The typed shaft is smaller than the car, its clearances and doors need.");
        }
        if self.headroom_in() < self.car[2] + 0.1 {
            out.push("The headroom is lower than the car.");
        }
        // two doors on one side need a wall between them
        let close = stops.iter().enumerate().any(|(i, a)| {
            stops[i + 1..].iter().any(|b| {
                b.z - a.z < self.door[1] + 0.2 && a.doors.iter().any(|d| b.doors.contains(d))
            })
        });
        if close {
            out.push("Two stops are too close for doors on one side: use another side.");
        }
        out
    }

    pub fn validate(&self) -> Result<(), String> {
        let good = |v: f64| v.is_finite() && v > 0.0;
        if !(self.at.is_finite() && self.rotation.is_finite() && self.base_offset.is_finite()) {
            return Err("a lift's place must be finite".into());
        }
        if !self.car.iter().chain(&self.door).all(|v| good(*v)) {
            return Err("a lift's car and doors must have a size".into());
        }
        if !(good(self.load) && good(self.speed) && good(self.thickness)) {
            return Err("a lift's load, speed and walls must be above zero".into());
        }
        if self.clear.is_some_and(|c| !c.iter().all(|v| good(*v))) {
            return Err("a lift's shaft must have a size".into());
        }
        if self.pit.is_some_and(|v| !v.is_finite() || v < 0.0)
            || self.headroom.is_some_and(|v| !good(v))
        {
            return Err("a lift's pit and headroom must be sizes".into());
        }
        if self
            .tube
            .is_some_and(|t| !(0.5..=3.0).contains(&t.diameter))
        {
            return Err("a vacuum lift's tube must be 0.5 to 3 m across".into());
        }
        if self.stops.iter().any(|s| !s.offset.is_finite()) {
            return Err("a lift's stops must be finite".into());
        }
        Ok(())
    }

    /// Mirrored in plan: left and right change places.
    pub fn mirror(&mut self) {
        self.counterweight = self.counterweight.mirrored();
        let lists =
            std::iter::once(&mut self.doors).chain(self.stops.iter_mut().map(|s| &mut s.doors));
        for d in lists.flatten() {
            *d = d.mirrored();
        }
    }
}

/// The corners of a rectangle, anticlockwise.
pub fn rect(lo: DVec2, hi: DVec2) -> [DVec2; 4] {
    [lo, DVec2::new(hi.x, lo.y), hi, DVec2::new(lo.x, hi.y)]
}

/// A circle about the middle, as a polygon.
pub fn circle(r: f64) -> Vec<DVec2> {
    (0..48)
        .map(|i| DVec2::from_angle(f64::from(i) * std::f64::consts::TAU / 48.0) * r)
        .collect()
}

/// The lifts' outlines through the heights `z0..z1`.
pub fn holes_through(model: &Model, z0: f64, z1: f64) -> Vec<Vec<DVec2>> {
    model
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::Lift(l) => Some(l.hole(model)),
            _ => None,
        })
        .filter(|(_, b, t)| *b < z1 - 1e-6 && *t > z0 + 1e-6)
        .map(|(o, ..)| o)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Element, Level};

    fn house(n: usize) -> (Model, Vec<ElementId>) {
        let mut m = Model::new();
        let mut ids = vec![];
        for i in 0..n {
            let e = Element::new(
                format!("L{i}"),
                ElementKind::Level(Level {
                    elevation: 3.0 * i as f64,
                    height: 3.0,
                }),
            );
            ids.push(e.id);
            crate::Transaction::new("l")
                .insert(e)
                .apply(&mut m)
                .unwrap();
        }
        (m, ids)
    }

    #[test]
    fn it_stops_on_every_storey_and_on_half_landings_with_doors_behind() {
        let (m, l) = house(4);
        let mut lift = Lift::new(l[0], DVec2::ZERO, &KINDS[2]);
        lift.top_level = Some(l[3]);
        assert_eq!(lift.stops_in(&m).len(), 4);
        lift.set_stop(l[1], 0.0, vec![]);
        lift.set_stop(l[1], 1.5, vec![LiftSide::Back]);
        let s = lift.stops_in(&m);
        assert_eq!(s.len(), 5);
        assert_eq!((s[2].z, s[2].doors.clone()), (4.5, vec![LiftSide::Back]));
        assert!(s[1].doors.is_empty());
        assert_eq!(lift.door_sides(&s), [LiftSide::Front, LiftSide::Back]);
        assert!(lift.problems(&m).is_empty(), "{:?}", lift.problems(&m));
        // the lift's own doors again: nothing of its own to keep
        lift.set_stop(l[1], 0.0, vec![LiftSide::Front]);
        assert_eq!(lift.stops.len(), 1);
    }

    #[test]
    fn every_kind_fits_its_shaft() {
        let (m, l) = house(3);
        for k in &KINDS {
            let mut lift = Lift::new(l[0], DVec2::new(3.0, 2.0), k);
            lift.top_level = Some(l[2]);
            lift.validate().unwrap();
            assert!(lift.problems(&m).is_empty(), "{}", k.label);
            let lay = lift.layout(&m);
            if !lift.is_vacuum() {
                let h = DVec2::from(lay.clear) / 2.0;
                assert!(lay.car[0].cmpge(-h).all() && lay.car[1].cmple(h).all());
            }
            let (z0, z1) = lift.span(&m);
            assert!(z0 <= 0.0 && z1 > 6.0 + lift.car[2], "{}", k.label);
        }
    }

    #[test]
    fn a_typed_shaft_too_small_is_told() {
        let (m, l) = house(2);
        let mut lift = Lift::new(l[0], DVec2::ZERO, &KINDS[2]);
        lift.clear = Some([1.2, 1.5]);
        assert_eq!(lift.problems(&m).len(), 1);
        lift.clear = Some([1.8, 2.2]);
        assert!(lift.problems(&m).is_empty());
        lift.counterweight = LiftSide::Front;
        assert!(!lift.problems(&m).is_empty());
    }

    #[test]
    fn it_takes_its_shaft_and_its_machine_room_off_a_floor() {
        let (m, l) = house(3);
        let hydraulic = KINDS
            .iter()
            .find(|k| k.drive == LiftDrive::Hydraulic)
            .unwrap();
        let mut lift = Lift::new(l[0], DVec2::ZERO, hydraulic);
        lift.top_level = Some(l[1]);
        let area = |z: f64| -> f64 {
            lift.taken(&m, z)
                .iter()
                .map(|o| crate::polygon::signed_area2(o).abs() / 2.0)
                .sum()
        };
        let shaft = area(3.0);
        assert!(shaft > 4.0);
        assert!((area(0.0) - shaft - 1.9 * 2.3).abs() < 1e-9);
        assert_eq!(area(9.0), 0.0);
    }

    #[test]
    fn a_mirror_swaps_left_and_right() {
        let mut lift = Lift::new(ElementId::new(), DVec2::ZERO, &KINDS[0]);
        lift.doors = vec![LiftSide::Right];
        lift.mirror();
        assert_eq!(lift.doors, [LiftSide::Left]);
        assert_eq!(lift.counterweight, LiftSide::Right);
    }
}
