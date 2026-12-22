//! Ventilation with heat recovery for a family house, designed in one
//! step and then edited by hand: a central unit (ATREA DUPLEX) with a
//! radial system of flexible ducts Ø75 from two distribution boxes to a
//! plate valve in every room, and room units in the outer wall
//! (decentral recuperation) for the rooms marked so.
//!
//! The air each room needs is the heat loss's (`v_min`, from the room
//! types of [`creabim_core::roomtype`]); supply and extract are balanced
//! by raising the smaller side. Every duct is routed from its room
//! through the doors to the unit's room, so no duct is led through a
//! wall, a lintel or a beam (the routes check still looks). Pressure
//! loss of the GP ducts is read from ATREA's graph (element catalogue
//! A2328 26/06), of the Spiro mains from their friction (Darcy–Weisbach,
//! Swamee–Jain), plus their bends; the unit's figures come from its
//! technical sheet.
//!
//! The bill of materials ([`bill`]) is read from the model, so whatever
//! is moved, added or deleted by hand is priced as it is drawn.

use crate::heatloss;
use creabim_core::catalogue::services as cat_objects;
use creabim_core::mep::{Pipe, Valve};
use creabim_core::objects::CatalogueObject;
use creabim_core::roomtype::RoomType;
use creabim_core::{Element, ElementId, ElementKind, Model, OpeningKind, Transaction};
use glam::{DVec2, DVec3};
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;

// ---------------------------------------------------------------- catalogue

/// A central unit.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct Unit {
    #[serde(rename = "kod")]
    pub code: String,
    #[serde(rename = "nazov")]
    pub name: String,
    /// "Pro-V" and "Slim" stand at a wall; "Pro" and "Easy2" hang under the ceiling.
    #[serde(rename = "rada")]
    pub series: String,
    /// Its largest flow, m³/h.
    #[serde(rename = "qMax")]
    pub q_max: f64,
    #[serde(rename = "cena")]
    pub price: Option<f64>,
    /// Sound power into the supply duct, dB(A), where the maker's data
    /// are given.
    #[serde(rename = "lw", default)]
    pub lw: Option<f64>,
    /// Width, depth, height, m (as the catalogue gives them).
    #[serde(rename = "rozmer")]
    pub size: [f64; 3],
    /// Its duct spigots, mm.
    #[serde(rename = "hrdlo", default = "spigot")]
    pub spigot: f64,
    /// Sound power radiated by its casing at Qref, dB(A).
    #[serde(rename = "lwOkolie", default)]
    pub lw_case: Option<f64>,
    #[serde(rename = "zdroj", default)]
    pub source: String,
    /// Its heat recovery efficiency and fans' power input, W, where the
    /// maker's sheet is in the catalogue.
    #[serde(rename = "ucinnost", default)]
    pub efficiency: Option<f64>,
    #[serde(rename = "prikon", default)]
    pub power_w: Option<f64>,
    /// The whole unit's largest power input (both fans and the
    /// controls at Qmax), W: what its electric supply is sized on.
    #[serde(rename = "prikonMax", default, skip_serializing_if = "Option::is_none")]
    pub power_max_w: Option<f64>,
    /// Its condensate drain, DN (mm), where the maker's sheet says it.
    #[serde(rename = "kondenzat", default, skip_serializing_if = "Option::is_none")]
    pub drain_dn: Option<f64>,
    /// Where `power_max_w` and `drain_dn` come from.
    #[serde(
        rename = "zdrojNapojenia",
        default,
        skip_serializing_if = "String::is_empty"
    )]
    pub connections_source: String,
    /// The maker's fan curve: the most external pressure the unit has
    /// left for the ducts (its filters G4 in), Pa, by the flow, m³/h,
    /// the flow rising; empty where no curve is in hand.
    #[serde(rename = "krivka", default, skip_serializing_if = "Vec::is_empty")]
    pub curve: Vec<[f64; 2]>,
    /// Where `curve` comes from.
    #[serde(
        rename = "zdrojKrivky",
        default,
        skip_serializing_if = "String::is_empty"
    )]
    pub curve_source: String,
}

impl Unit {
    /// The external pressure the unit has left for the ducts at `flow`
    /// m³/h by its curve, Pa (linear between the points read off the
    /// maker's graph, 0 past its end); none without a curve.
    pub fn reserve(&self, flow: f64) -> Option<f64> {
        let c = &self.curve;
        let first = c.first()?;
        if flow <= first[0] {
            return Some(first[1]);
        }
        for w in c.windows(2) {
            let (a, b) = (w[0], w[1]);
            if flow <= b[0] {
                let k = if b[0] > a[0] {
                    (flow - a[0]) / (b[0] - a[0])
                } else {
                    1.0
                };
                return Some((a[1] + (b[1] - a[1]) * k).max(0.0));
            }
        }
        Some(0.0)
    }

    /// Where the unit runs at `flow` against the larger of the two
    /// sides' losses `need` Pa: its curve's pressure there.
    pub fn duty(&self, flow: f64, need: f64) -> Option<Duty> {
        Some(Duty {
            flow,
            need,
            reserve: self.reserve(flow)?,
        })
    }

    /// Whether the unit hangs under the ceiling (Pro, Easy2) instead of standing at a wall (Pro-V, Slim).
    pub fn on_ceiling(&self) -> bool {
        !matches!(self.series.as_str(), "Pro-V" | "Slim")
    }
}

/// A central unit's duty point: the flow it runs at, m³/h, the pressure
/// the ducts of the worse side need there and what its fan curve has
/// left at that flow, Pa.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Duty {
    pub flow: f64,
    pub need: f64,
    pub reserve: f64,
}

impl Duty {
    /// The fan covers the flow against the ducts' loss.
    pub fn ok(&self) -> bool {
        self.need <= self.reserve + 1e-9
    }
}

/// A room unit in the outer wall.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct RoomUnit {
    #[serde(rename = "kod")]
    pub code: String,
    #[serde(rename = "nazov")]
    pub name: String,
    /// Its flow airing straight through, and with heat recovery
    /// (reversing), m³/h.
    #[serde(rename = "qVetranie")]
    pub q_vent: f64,
    #[serde(rename = "qRekuperacia")]
    pub q_hr: f64,
    /// The walls its sleeve fits, m.
    #[serde(rename = "stenaMin")]
    pub wall_min: f64,
    #[serde(rename = "stenaMax")]
    pub wall_max: f64,
    /// The core hole, m.
    #[serde(rename = "otvor")]
    pub hole: f64,
    /// Its sound pressure level at the most it is run at, dB(A), as
    /// the maker states it.
    #[serde(rename = "hluk", default)]
    pub noise: Option<f64>,
    #[serde(rename = "cena")]
    pub price: Option<f64>,
    #[serde(rename = "zdroj", default)]
    pub source: String,
    #[serde(rename = "pozn", default)]
    pub note: String,
    /// Its fans' power input at `q_hr`, W, from the maker's sheet.
    #[serde(rename = "prikon", default)]
    pub power_w: Option<f64>,
    /// Its heat recovery efficiency at `q_hr` (a pair in reverse), from
    /// the maker's certified data.
    #[serde(rename = "ucinnost", default)]
    pub efficiency: Option<f64>,
    /// Where `power_w` and `efficiency` come from.
    #[serde(rename = "zdrojEnergia", default)]
    pub energy_source: String,
}

fn spigot() -> f64 {
    160.0
}

/// The external pressure the catalogue gives the units' largest flow
/// at, Pa: a fan that reaches `qMax` there has at least this much at
/// any smaller flow.
pub const UNIT_PRESSURE_PA: f64 = 100.0;

/// Any other item of the bill.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct Item {
    #[serde(rename = "kluc")]
    pub key: String,
    #[serde(rename = "kod")]
    pub code: String,
    #[serde(rename = "nazov")]
    pub name: String,
    #[serde(rename = "mj")]
    pub unit: String,
    #[serde(rename = "cena")]
    pub price: Option<f64>,
    #[serde(rename = "zdroj", default)]
    pub source: String,
    /// What it is without its maker, for the bill (the outputs serve
    /// public procurement too, George 2026-12-16); the maker's product
    /// is then only the reference its price is of.
    #[serde(rename = "vseobecne", default)]
    pub generic: String,
    /// A distribution box's outlets.
    #[serde(rename = "vystupy", default)]
    pub outlets: u32,
}

/// The catalogue and its prices (without VAT).
#[derive(Clone, Debug, Deserialize)]
pub struct Catalogue {
    #[serde(rename = "dph")]
    pub vat: f64,
    #[serde(rename = "poznamka")]
    pub note: String,
    #[serde(rename = "jednotky")]
    pub units: Vec<Unit>,
    #[serde(rename = "decentralne")]
    pub room_units: Vec<RoomUnit>,
    #[serde(rename = "polozky")]
    pub items: Vec<Item>,
}

impl Catalogue {
    pub fn item(&self, key: &str) -> Option<&Item> {
        self.items.iter().find(|i| i.key == key)
    }
}

/// The built-in catalogue (data/vzt-rekuperacia.json).
pub fn built_in_catalogue() -> &'static Catalogue {
    static C: OnceLock<Catalogue> = OnceLock::new();
    C.get_or_init(|| {
        serde_json::from_str(include_str!("../data/vzt-rekuperacia.json"))
            .expect("data/vzt-rekuperacia.json is the recuperation catalogue")
    })
}

/// The catalogue: the built-in one with the element library's units,
/// room units and parts laid over it (`crate::extlib`, folders
/// `rekuperacne-jednotky`, `rekuperacia-izbove`, `rekuperacia-polozky`):
/// a new code after the built-in ones, so a project's unit (kept by its
/// place in the list) stays the same.
pub fn catalogue() -> &'static Catalogue {
    static C: OnceLock<Catalogue> = OnceLock::new();
    C.get_or_init(|| {
        use crate::extlib;
        let b = built_in_catalogue();
        Catalogue {
            vat: b.vat,
            note: b.note.clone(),
            // a unit the library wrote before the curves came keeps the
            // built-in one's curve (same code, flow and spigots)
            units: extlib::devices(extlib::HR_UNITS, &b.units)
                .iter()
                .map(|u| {
                    let mut u = u.clone();
                    if u.curve.is_empty() {
                        if let Some(own) = b.units.iter().find(|x| {
                            x.code == u.code && x.q_max == u.q_max && x.spigot == u.spigot
                        }) {
                            u.curve = own.curve.clone();
                            u.curve_source = own.curve_source.clone();
                        }
                    }
                    u
                })
                .collect(),
            room_units: extlib::devices(extlib::HR_ROOM_UNITS, &b.room_units).to_vec(),
            items: extlib::devices(extlib::HR_PARTS, &b.items).to_vec(),
        }
    })
}

/// The source of an item of the catalogue (`zdroj`): needed.
fn check_zdroj(s: &str) -> Result<(), String> {
    if s.trim().is_empty() {
        return Err(
            "no source of the data: give \"zdroj\" (the maker's catalogue, data sheet or price list)"
                .into(),
        );
    }
    crate::extlib::check_text("zdroj", s, true, 1000)
}

/// A fan curve: flows rising from 0, pressures falling, both in range,
/// and where it comes from.
fn check_curve(c: &[[f64; 2]], source: &str) -> Result<(), String> {
    if c.is_empty() {
        return Ok(());
    }
    if c.len() < 2 {
        return Err("krivka: at least two points [m³/h, Pa]".into());
    }
    for (i, p) in c.iter().enumerate() {
        crate::extlib::check_number("krivka m³/h", p[0], 0.0, 20000.0)?;
        crate::extlib::check_number("krivka Pa", p[1], 0.0, 5000.0)?;
        if i > 0 && (p[0] <= c[i - 1][0] || p[1] > c[i - 1][1]) {
            return Err("krivka: the flow must rise and the pressure must not".into());
        }
    }
    if source.trim().is_empty() {
        return Err("krivka without \"zdrojKrivky\" (the maker's graph it is read from)".into());
    }
    crate::extlib::check_text("zdrojKrivky", source, true, 1000)
}

/// A price in € without VAT, where given.
fn check_eur(p: Option<f64>) -> Result<(), String> {
    match p {
        Some(v) => crate::extlib::check_number("cena", v, 0.0, 1e7),
        None => Ok(()),
    }
}

/// The same item whatever source it names.
fn same_but_source<T: Serialize>(a: &T, b: &T) -> bool {
    let strip = |t: &T| {
        let mut v = serde_json::to_value(t).unwrap_or_default();
        if let Some(m) = v.as_object_mut() {
            m.remove("zdroj");
            m.remove("zdrojEnergia");
            m.remove("zdrojKrivky");
        }
        v
    };
    strip(a) == strip(b)
}

impl crate::extlib::Device for Unit {
    type File = Self;
    fn code(&self) -> &str {
        &self.code
    }
    fn from_file(u: Self) -> Result<Self, String> {
        use crate::extlib::{check_code, check_number, check_text};
        check_code(&u.code)?;
        check_text("nazov", &u.name, true, 120)?;
        check_text("rada", &u.series, true, 40)?;
        check_number("qMax", u.q_max, 10.0, 20000.0)?;
        check_eur(u.price)?;
        for (i, x) in u.size.iter().enumerate() {
            check_number(
                ["rozmer šírka", "rozmer hĺbka", "rozmer výška"][i],
                *x,
                0.05,
                5.0,
            )?;
        }
        check_number("hrdlo", u.spigot, 50.0, 1000.0)?;
        for (what, v, max) in [
            ("lw", u.lw, 120.0),
            ("lwOkolie", u.lw_case, 120.0),
            ("prikon", u.power_w, 20000.0),
            ("prikonMax", u.power_max_w, 20000.0),
            ("kondenzat", u.drain_dn, 200.0),
        ] {
            if let Some(v) = v {
                check_number(what, v, 0.0, max)?;
            }
        }
        if let Some(e) = u.efficiency {
            check_number("ucinnost", e, 0.0, 1.0)?;
        }
        check_curve(&u.curve, &u.curve_source)?;
        crate::extlib::check_text(
            "zdrojNapojenia",
            &u.connections_source,
            u.power_max_w.is_some() || u.drain_dn.is_some(),
            1000,
        )?;
        check_zdroj(&u.source)?;
        Ok(u)
    }
    fn to_file(&self) -> Self {
        self.clone()
    }
    fn keeps(&self, old: &Self) -> Result<(), String> {
        if self.series != old.series {
            return Err(format!(
                "the unit must stay of the series {} (it is placed by it)",
                old.series
            ));
        }
        if self.size != old.size || self.spigot != old.spigot {
            return Err(
                "the unit must keep its size and spigots (drawn projects have them)".into(),
            );
        }
        Ok(())
    }
    fn same(&self, old: &Self) -> bool {
        same_but_source(self, old)
    }
}

impl crate::extlib::Device for RoomUnit {
    type File = Self;
    fn code(&self) -> &str {
        &self.code
    }
    fn from_file(u: Self) -> Result<Self, String> {
        use crate::extlib::{check_code, check_number, check_text};
        check_code(&u.code)?;
        check_text("nazov", &u.name, true, 120)?;
        check_number("qVetranie", u.q_vent, 1.0, 2000.0)?;
        check_number("qRekuperacia", u.q_hr, 1.0, 2000.0)?;
        check_number("stenaMin", u.wall_min, 0.05, 2.0)?;
        check_number("stenaMax", u.wall_max, u.wall_min, 2.0)?;
        check_number("otvor", u.hole, 0.05, 1.0)?;
        if let Some(n) = u.noise {
            check_number("hluk", n, 0.0, 120.0)?;
        }
        check_eur(u.price)?;
        if let Some(w) = u.power_w {
            check_number("prikon", w, 0.0, 2000.0)?;
        }
        if let Some(e) = u.efficiency {
            check_number("ucinnost", e, 0.0, 1.0)?;
        }
        check_text("pozn", &u.note, false, 1000)?;
        check_text("zdrojEnergia", &u.energy_source, false, 1000)?;
        check_zdroj(&u.source)?;
        Ok(u)
    }
    fn to_file(&self) -> Self {
        self.clone()
    }
    fn keeps(&self, old: &Self) -> Result<(), String> {
        if self.hole != old.hole || self.wall_min != old.wall_min || self.wall_max != old.wall_max {
            return Err(
                "the room unit must keep its hole and the walls it fits (drawn projects have them)"
                    .into(),
            );
        }
        Ok(())
    }
    fn same(&self, old: &Self) -> bool {
        same_but_source(self, old)
    }
}

impl crate::extlib::Device for Item {
    type File = Self;
    // a part is known by its key ("gp75"), its maker's code may be empty
    #[allow(clippy::misnamed_getters)]
    fn code(&self) -> &str {
        &self.key
    }
    fn from_file(i: Self) -> Result<Self, String> {
        use crate::extlib::{check_code, check_number, check_text};
        check_code(&i.key)?;
        check_text("kod", &i.code, false, 80)?;
        check_text("nazov", &i.name, true, 200)?;
        check_text("mj", &i.unit, true, 12)?;
        check_eur(i.price)?;
        check_number("vystupy", f64::from(i.outlets), 0.0, 100.0)?;
        check_zdroj(&i.source)?;
        Ok(i)
    }
    fn to_file(&self) -> Self {
        self.clone()
    }
    fn keeps(&self, old: &Self) -> Result<(), String> {
        if self.unit != old.unit || self.outlets != old.outlets {
            return Err(format!(
                "the part must keep its unit of measure ({}) and outlets ({})",
                old.unit, old.outlets
            ));
        }
        Ok(())
    }
    fn same(&self, old: &Self) -> bool {
        same_but_source(self, old)
    }
}

/// The catalogue keys of the objects placed.
pub const UNIT_KEY: &str = "vzt/duplex/";
pub const BOX_KEY: &str = "vzt/box/";
pub const ROOM_UNIT_KEY: &str = creabim_core::viewmodes::ROOM_HRV_KEY;
/// The steam humidifier the design places by the unit.
pub const HUMID_KEY: &str = "vzt/zvlhcovac/";
/// How far apart the GP runs branch off a manifold (OBJ-T Ø100 GP), m.
const MANIFOLD_STEP: f64 = 0.15;
/// The names the design gives what it places, so designing again
/// replaces them and nothing drawn by hand.
pub const TAG: &str = "Rekuperácia";

// ---------------------------------------------------------------- options

/// Where the flexible ducts are laid.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Route {
    /// In the floor's insulation, under the screed.
    Floor,
    /// Above the ceiling (attic insulation, a suspended ceiling, the
    /// slab).
    Ceiling,
    /// Supply in the floor, extract above the ceiling: the two never
    /// cross (George 2026-11-27: "nekrížiť sa v 3D"), and the air is
    /// taken out high in the room.
    Split,
}

/// How ducts over the top storey's ceiling, under the cold attic, are
/// laid.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Attic {
    /// On the ceiling's vapour barrier, under its insulation: in the
    /// warm part of the build-up (George 2026-12-15); the duct sizing
    /// checks the air at the temperature the build-up gives round them.
    InCeiling,
    /// Over the ceiling's insulation, each wrapped in the mineral wool mat
    /// with Al foil like the outdoor air ducts.
    Wrapped,
}

/// The design's settings; kept in the project with what the window
/// wrote (a field missing in what was kept takes its default).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Opts {
    pub route: Route,
    /// Ducts over the top storey's ceiling.
    pub attic: Attic,
    /// The unit's series: "Pro-V" or "Slim" (at a wall), "Pro" or "Easy2" (under the ceiling).
    pub series: String,
    /// The most air one duct Ø75 carries, m³/h (GP: 15–50 recommended
    /// by ATREA; quieter the less).
    pub per_duct: f64,
    /// GP runs into one plate valve: 1 (PKS Ø100/Ø100 GP, valve Ø100) or
    /// 2 (PKS 2×Ø100/Ø125 GP, valve Ø125). George 2026-11-27: one, at
    /// 45 m³/h a run.
    pub runs_per_valve: u32,
    /// The share of the unit's largest flow it is designed to run at.
    pub use_of_unit: f64,
    /// Air velocity through a door's undercut, m/s (the transfer).
    pub transfer_v: f64,
    /// The pressure lost by a bend of a flexible duct, ζ.
    pub zeta_bend: f64,
    /// The room unit's model and how high it sits, m.
    pub room_unit: usize,
    pub room_unit_at: f64,
    /// The persons living in the house (STN 73 4301 čl. 4.2.2.2: at
    /// least 15 m³/h of fresh air a person present).
    pub persons: u32,
    /// A central unit for the rooms not marked for room units; off: room
    /// units only, the other rooms aired by their windows.
    pub central: bool,
    /// The heater after the unit (George 2026-12-17: water or electric,
    /// chosen in the window).
    pub heater: crate::airheater::Opts,
    /// The steam humidifier of the supply air (George 2026-12-17: the
    /// Slovak maker's electrode humidifiers).
    pub humid: crate::humidifier::Opts,
    /// The supply air's temperature the heater brings it to, °C: the
    /// duct sizing's setting, not kept here (none: the warmest supplied
    /// room's θint).
    #[serde(skip)]
    pub t_supply: Option<f64>,
    /// The heat source's flow temperature, °C, for a water heater set to
    /// none: not kept here (none: the heat source's default).
    #[serde(skip)]
    pub t_flow: Option<f64>,
}

/// Whether a new design should have a central unit: yes where one is
/// already placed or no room is marked for room units; rooms marked
/// for room units with no central unit placed mean room units only
/// (George 2026-12-05: he marked the living rooms and got a central
/// unit for the kitchen and bathrooms too).
pub fn wants_central(model: &Model) -> bool {
    let placed = model.iter().any(|e| {
        matches!(e.kind, ElementKind::Object(_))
            && creabim_core::objects::type_of(model, e)
                .and_then(|t| t.catalogue.as_deref())
                .is_some_and(|k| k.starts_with(UNIT_KEY))
    });
    let marked = model
        .iter()
        .any(|e| matches!(&e.kind, ElementKind::Room(r) if r.decentral_hrv));
    placed || !marked
}

/// The storey whose rooms have nothing heated above them: the highest
/// with rooms. Over its ceiling is the attic or the roof, so ducts laid
/// "over the ceiling" there run through unheated space (George
/// 2026-12-15: the extract hoses of a one-storey house ran bare through
/// the cold attic). None without rooms.
pub fn top_storey(model: &Model) -> Option<ElementId> {
    model
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::Room(r) => model.level(r.level).map(|l| (r.level, l.elevation)),
            _ => None,
        })
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(id, _)| id)
}

impl Default for Opts {
    fn default() -> Self {
        Self {
            route: Route::Split,
            attic: Attic::InCeiling,
            series: "Pro-V".into(),
            per_duct: 45.0,
            runs_per_valve: 1,
            use_of_unit: 0.7,
            transfer_v: 1.0,
            zeta_bend: 0.5,
            room_unit: 0,
            room_unit_at: 2.0,
            persons: 4,
            central: true,
            heater: Default::default(),
            humid: Default::default(),
            t_supply: None,
            t_flow: None,
        }
    }
}

// ---------------------------------------------------------------- design

/// What a room gets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Supply,
    Extract,
    /// Air passes through it (a hall): no terminal.
    Transfer,
    /// Its own units in the outer wall.
    Decentral,
    /// Left out (a garage: never on the house's air).
    Out,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RoomAir {
    pub id: ElementId,
    pub number: String,
    pub name: String,
    pub role: Role,
    /// What it needs, and what it gets after the balance, m³/h.
    pub need: f64,
    pub design: f64,
    pub ducts: u32,
    pub terminals: Vec<Terminal>,
    /// Its design inside temperature θint, °C (the heat loss's).
    pub ti: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Terminal {
    pub at: DVec2,
    pub flow: f64,
    pub ducts: u32,
}

/// One flexible duct from a box to a terminal.
#[derive(Clone, Debug, PartialEq)]
pub struct Branch {
    pub room: usize,
    pub terminal: usize,
    pub supply: bool,
    pub path: Vec<DVec2>,
    pub length: f64,
    pub flow: f64,
    pub velocity: f64,
    pub bends: u32,
    /// Friction and bends, and with the terminal and box, Pa.
    pub dp: f64,
    /// What its throttle ring takes up so it matches the worst, Pa.
    pub throttle: f64,
}

/// A door the extract air passes under.
#[derive(Clone, Debug, PartialEq)]
pub struct Transfer {
    pub door: ElementId,
    pub flow: f64,
    /// The undercut it needs, mm.
    pub gap_mm: f64,
}

/// Room units placed in a room's outer wall.
#[derive(Clone, Debug, PartialEq)]
pub struct RoomUnits {
    pub room: usize,
    pub places: Vec<(DVec2, f64)>,
    pub wall: f64,
    pub wall_id: ElementId,
}

/// The noise in a protected room against the decree's limit.
#[derive(Clone, Debug, PartialEq)]
pub struct Noise {
    pub room: usize,
    /// Category of the indoor space (A, B) and its limits LAmax,p for
    /// day, evening and night, dB.
    pub category: char,
    pub limits: [f64; 3],
    /// The level the equipment makes there, where it is known.
    pub level: Option<f64>,
    pub ok: Option<bool>,
    pub note: String,
}

/// Decree 549/2007 Z. z. (as amended by 237/2009 Z. z.), table 3:
/// LAmax,p from inside sources (the building's equipment), day,
/// evening, night. A: hospital wards; B: living rooms of dwellings.
pub const NOISE_A: [f64; 3] = [35.0, 30.0, 25.0];
pub const NOISE_B: [f64; 3] = [40.0, 40.0, 30.0];
pub const NOISE_SOURCE: &str = "vyhláška MZ SR 549/2007 Z. z. v znení 237/2009 Z. z., tab. 3";

/// The rooms the decree protects, and their category.
fn noise_category(k: RoomType) -> Option<char> {
    match k {
        RoomType::Ward => Some('A'),
        RoomType::Living
        | RoomType::Bedroom
        | RoomType::Children
        | RoomType::Dining
        | RoomType::Office
        | RoomType::Other => Some('B'),
        _ => None,
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Design {
    pub level: Option<ElementId>,
    pub rooms: Vec<RoomAir>,
    pub need_supply: f64,
    pub need_extract: f64,
    /// The dwelling's least fresh air by STN 73 4301 čl. 4.2.2.2, m³/h:
    /// the larger of 0.5 air changes an hour of the ventilated rooms'
    /// volume and 15 m³/h a person.
    pub need_norm: f64,
    /// The ventilated rooms' volume, m³ (garage and outdoor rooms left out).
    pub volume: f64,
    /// The balanced flow the unit runs at, m³/h.
    pub flow: f64,
    pub unit: Option<usize>,
    /// The unit's place and turn (back to the wall), and the boxes'.
    pub unit_at: Option<(DVec2, f64)>,
    pub boxes: [(DVec2, f64); 2],
    /// The direction the manifolds' branches line up along (the wall).
    pub box_along: DVec2,
    /// No outer wall at the unit: outdoor air and exhaust go straight up
    /// through the ceiling and roof to this height, m above the floor.
    pub through_roof: Option<f64>,
    /// The points the unit's mains pass on their way to the manifolds
    /// (a door, when the manifolds sit outside the unit's room).
    pub main_via: Vec<DVec2>,
    /// Air velocity in the unit's mains, m/s.
    pub main_velocity: f64,
    /// Length of the mains on the supply and the extract side, m.
    pub main_length: [f64; 2],
    /// The outer wall the outdoor and exhaust ducts reach.
    pub outside: Vec<DVec2>,
    /// The outer wall the unit stands at, its ducts through it.
    pub unit_wall: Option<ElementId>,
    pub branches: Vec<Branch>,
    pub dp_supply: f64,
    pub dp_extract: f64,
    /// The unit's duty point on its fan curve, where the unit has one.
    pub duty: Option<Duty>,
    /// The heater after the unit, sized for the design outside
    /// temperature; its air side loss is in `dp_supply`.
    pub heater: Option<crate::airheater::Sized>,
    /// The steam humidifier, sized for the design outside air.
    pub humid: Option<crate::humidifier::Sized>,
    pub transfers: Vec<Transfer>,
    pub room_units: Vec<RoomUnits>,
    pub warnings: Vec<String>,
    pub noise: Vec<Noise>,
    /// Height of the flexible ducts above the level, m.
    pub z: f64,
    /// The height the extract side runs at, m (`z` unless split).
    pub z_extract: f64,
    /// The ducts over the ceiling run in the cold attic wrapped in the mat
    /// (none for those laid in the ceiling's insulation).
    pub attic_wrap: bool,
}

struct RoomGeo {
    id: ElementId,
    outline: Vec<DVec2>,
    kind: RoomType,
    ti: f64,
    decentral: bool,
    number: String,
    name: String,
    height: f64,
    /// What bounds each edge (corner `i` to `i + 1`).
    bounded_by: Vec<Option<ElementId>>,
}

/// A door: its middle, which way it faces (its wall's normal), its
/// width and thickness, and the rooms each side.
struct Door {
    id: ElementId,
    mid: DVec2,
    n: DVec2,
    width: f64,
    thick: f64,
    a: Option<usize>,
    b: Option<usize>,
    /// An open passage (a room separator, a hole), not a door leaf.
    open: bool,
    /// Under or through a partition, not a door: needs a penetration.
    partition: bool,
}

fn room_at(rooms: &[RoomGeo], p: DVec2) -> Option<usize> {
    rooms
        .iter()
        .position(|r| creabim_core::polygon::contains(&r.outline, p))
}

fn centroid(poly: &[DVec2]) -> DVec2 {
    let (mut a, mut c) = (0.0, DVec2::ZERO);
    for i in 0..poly.len() {
        let (p, q) = (poly[i], poly[(i + 1) % poly.len()]);
        let k = p.perp_dot(q);
        a += k;
        c += (p + q) * k;
    }
    if a.abs() < 1e-9 {
        poly.iter().copied().sum::<DVec2>() / poly.len().max(1) as f64
    } else {
        c / (3.0 * a)
    }
}

fn doors(model: &Model, level: ElementId, rooms: &[RoomGeo]) -> Vec<Door> {
    let mut out = vec![];
    for e in model.iter() {
        let ElementKind::Opening(o) = &e.kind else {
            continue;
        };
        if o.kind == OpeningKind::Window || (o.kind == OpeningKind::Hole && o.sill > 0.1) {
            continue;
        }
        let Some(ElementKind::Wall(w)) = model.get(o.host).map(|h| &h.kind) else {
            continue;
        };
        if w.level != level {
            continue;
        }
        let along = (w.end - w.start).normalize_or_zero();
        let mid = w.start + along * (o.offset + o.width / 2.0);
        let n = along.perp();
        let d = w.thickness / 2.0 + 0.15;
        out.push(Door {
            id: e.id,
            mid,
            n,
            width: o.width,
            thick: w.thickness,
            a: room_at(rooms, mid + n * d),
            b: room_at(rooms, mid - n * d),
            open: o.kind == OpeningKind::Hole,
            partition: false,
        });
    }
    // through a partition (not load-bearing, at most 0.2 m thick) the
    // rooms share: a passage under it, as wide as their common edge less
    // 0.2 m at each corner (needs a penetration in the partition)
    for (i, r) in rooms.iter().enumerate() {
        let n = r.outline.len();
        for k in 0..n {
            let Some(wid) = r.bounded_by.get(k).copied().flatten() else {
                continue;
            };
            let Some(ElementKind::Wall(w)) = model.get(wid).map(|e| &e.kind) else {
                continue;
            };
            if w.bearing == Some(true) || w.thickness > 0.2 + 1e-6 {
                continue;
            }
            let (a, b) = (r.outline[k], r.outline[(k + 1) % n]);
            let out_n = outward(&r.outline, a, b);
            let dir = (b - a).normalize_or_zero();
            // the stretch of this edge the other room also lies along
            let probe = |t: f64| room_at(rooms, a + dir * t + out_n * (w.thickness + 0.15));
            let len = a.distance(b);
            let Some(j) = probe(len / 2.0) else {
                continue;
            };
            if j <= i {
                continue;
            }
            let step = 0.05;
            let ts: Vec<f64> = (0..=((len / step) as usize))
                .map(|q| q as f64 * step)
                .filter(|t| probe(*t) == Some(j))
                .collect();
            let (Some(&t0), Some(&t1)) = (ts.first(), ts.last()) else {
                continue;
            };
            let width = t1 - t0 - 0.4;
            if width < 0.3 {
                continue;
            }
            out.push(Door {
                id: wid,
                mid: a + dir * ((t0 + t1) / 2.0) + out_n * (w.thickness / 2.0),
                n: out_n,
                width,
                thick: w.thickness,
                a: Some(j),
                b: Some(i),
                open: false,
                partition: true,
            });
        }
    }
    // rooms open to each other: an edge with no wall along it
    for (i, r) in rooms.iter().enumerate() {
        let n = r.outline.len();
        for k in 0..n {
            let walled = r.bounded_by.get(k).copied().flatten().is_some_and(|id| {
                matches!(model.get(id).map(|e| &e.kind), Some(ElementKind::Wall(_)))
            });
            let (a, b) = (r.outline[k], r.outline[(k + 1) % n]);
            if walled || a.distance(b) < 0.6 {
                continue;
            }
            let mid = (a + b) / 2.0;
            let out_n = outward(&r.outline, a, b);
            let Some(j) = room_at(rooms, mid + out_n * 0.3) else {
                continue;
            };
            if j <= i {
                continue;
            }
            out.push(Door {
                id: r.id,
                mid,
                n: out_n,
                width: a.distance(b),
                thick: 0.0,
                a: Some(j),
                b: Some(i),
                open: true,
                partition: false,
            });
        }
    }
    out
}

/// The room's edges with no room beyond them (its outer walls), with
/// the wall's thickness.
/// The normal of the edge `a`–`b` of `outline` pointing out of it,
/// whichever way the outline runs.
fn outward(outline: &[DVec2], a: DVec2, b: DVec2) -> DVec2 {
    let n = (b - a).normalize_or_zero().perp();
    let mid = (a + b) / 2.0;
    if creabim_core::polygon::contains(outline, mid + n * 0.05) {
        -n
    } else {
        n
    }
}

fn outer_edges(model: &Model, rooms: &[RoomGeo], i: usize) -> Vec<(DVec2, DVec2, f64, ElementId)> {
    let r = &rooms[i];
    let Some(ElementKind::Room(room)) = model.get(r.id).map(|e| &e.kind) else {
        return vec![];
    };
    let Some(shape) = creabim_core::room::shape_of(model, room) else {
        return vec![];
    };
    let mut out = vec![];
    let n = shape.outline.len();
    for k in 0..n {
        let (a, b) = (shape.outline[k], shape.outline[(k + 1) % n]);
        let Some(Some(wid)) = shape.bounded_by.get(k) else {
            continue;
        };
        let Some(ElementKind::Wall(w)) = model.get(*wid).map(|e| &e.kind) else {
            continue;
        };
        if a.distance(b) < 0.8 {
            continue;
        }
        let out_n = outward(&shape.outline, a, b);
        let probe = (a + b) / 2.0 + out_n * (w.thickness + 0.3);
        if room_at(rooms, probe).is_none() {
            out.push((a, b, w.thickness, *wid));
        }
    }
    out
}

/// The turn that sets an object's back (+y) along `n`.
fn turn_to(n: DVec2) -> f64 {
    (-n.x).atan2(n.y).to_degrees()
}

/// The terminals' places in a room: as far from its doors as it goes,
/// 0.6 m in from its corners.
fn terminal_places(r: &RoomGeo, doors: &[DVec2], count: usize) -> Vec<DVec2> {
    let c = centroid(&r.outline);
    let mut cand: Vec<DVec2> = r
        .outline
        .iter()
        .map(|v| *v + (c - *v).normalize_or_zero() * 0.6)
        .filter(|p| creabim_core::polygon::contains(&r.outline, *p))
        .collect();
    if cand.is_empty() {
        cand.push(c);
    }
    let mut out: Vec<DVec2> = vec![];
    for _ in 0..count {
        let best = cand
            .iter()
            .copied()
            .max_by(|p, q| {
                let s = |x: DVec2| {
                    let d = doors
                        .iter()
                        .map(|d| d.distance(x))
                        .fold(f64::INFINITY, f64::min);
                    let d = if d.is_finite() { d } else { x.distance(c) };
                    let o = out
                        .iter()
                        .map(|o| o.distance(x))
                        .fold(f64::INFINITY, f64::min);
                    d.min(o * 1.5)
                };
                s(*p).total_cmp(&s(*q))
            })
            .unwrap_or(c);
        out.push(best);
    }
    out
}

/// An L between `a` and `b` that stays in the room, else straight.
fn ell(a: DVec2, b: DVec2, outline: Option<&[DVec2]>, vertical_first: bool) -> Option<DVec2> {
    if (a.x - b.x).abs() < 1e-4 || (a.y - b.y).abs() < 1e-4 {
        return None;
    }
    let cs = if vertical_first {
        [DVec2::new(a.x, b.y), DVec2::new(b.x, a.y)]
    } else {
        [DVec2::new(b.x, a.y), DVec2::new(a.x, b.y)]
    };
    for c in cs {
        let inside = outline.is_none_or(|o| {
            creabim_core::polygon::contains(o, c)
                && creabim_core::polygon::contains(o, (a + c) / 2.0)
                && creabim_core::polygon::contains(o, (c + b) / 2.0)
        });
        if inside {
            return Some(c);
        }
    }
    None
}

/// The corner of an L from the path's last point to `b`, going on the
/// way the path last went first (so runs side by side stay apart).
fn ell_from(pts: &[DVec2], b: DVec2, outline: Option<&[DVec2]>) -> Option<DVec2> {
    let a = *pts.last()?;
    let vertical = pts.len() >= 2 && {
        let d = a - pts[pts.len() - 2];
        d.y.abs() > d.x.abs()
    };
    if vertical {
        ell(a, b, outline, true)
    } else {
        ell(a, b, outline, false)
    }
}

/// The path without the points it runs straight through.
/// A jog narrower than a GP (the valve's run stepping over by a few
/// centimetres to its lane) at the valve's end: the first piece shifted
/// onto the lane instead.
fn no_jog(mut pts: Vec<DVec2>) -> Vec<DVec2> {
    if pts.len() >= 4 {
        let (a, b, c, e) = (pts[0], pts[1], pts[2], pts[3]);
        let jog = c - b;
        if jog.length() < 0.1 && (b - a).perp_dot(e - c).abs() < 1e-9 && (b - a).dot(e - c) > 0.0 {
            pts[0] = a + jog;
            pts.remove(1);
        }
    }
    straighten(pts)
}

fn straighten(pts: Vec<DVec2>) -> Vec<DVec2> {
    let mut out: Vec<DVec2> = vec![];
    for p in pts {
        // a point on the line on, or where it turns back on itself (a
        // stub), goes
        while out.len() >= 2 {
            let (a, b) = (out[out.len() - 2], out[out.len() - 1]);
            if (b - a).perp_dot(p - b).abs() < 1e-6 {
                out.pop();
            } else {
                break;
            }
        }
        out.push(p);
    }
    out
}

/// How many pieces of `path` cross or run within a GP's width (0.09 m)
/// of the pieces of `laid`, the last piece into the manifold aside.
fn crossings(path: &[DVec2], laid: &[&Vec<DVec2>]) -> usize {
    let near = |a: DVec2, b: DVec2, c: DVec2, e: DVec2| {
        let d = |p: DVec2, a: DVec2, b: DVec2| {
            let ab = b - a;
            let t = if ab.length_squared() < 1e-12 {
                0.0
            } else {
                ((p - a).dot(ab) / ab.length_squared()).clamp(0.0, 1.0)
            };
            p.distance(a + ab * t)
        };
        let cross = |o: DVec2, p: DVec2, q: DVec2| (p - o).perp_dot(q - o);
        let proper = cross(a, b, c) * cross(a, b, e) < 0.0 && cross(c, e, a) * cross(c, e, b) < 0.0;
        proper || d(a, c, e).min(d(b, c, e)).min(d(c, a, b)).min(d(e, a, b)) < 0.09
    };
    let pieces = |p: &[DVec2]| -> Vec<(DVec2, DVec2)> {
        let n = p.len();
        p.windows(2)
            .enumerate()
            .filter(|(i, _)| i + 2 < n)
            .map(|(_, w)| (w[0], w[1]))
            .collect()
    };
    let mine = pieces(path);
    laid.iter()
        .flat_map(|o| pieces(o))
        .filter(|(c, e)| mine.iter().any(|(a, b)| near(*a, *b, *c, *e)))
        .count()
}

/// How many pieces of `path` cross a piece of `laid` outright (the last
/// pieces, into the manifold, aside).
fn crossings_proper(path: &[DVec2], laid: &[&Branch]) -> usize {
    let cr = |o: DVec2, p: DVec2, q: DVec2| (p - o).perp_dot(q - o);
    let cut = |p: &[DVec2]| p.len().saturating_sub(2);
    let mine = &path.windows(2).collect::<Vec<_>>()[..cut(path)];
    let mut n = 0;
    for o in laid {
        let theirs = o.path.windows(2).collect::<Vec<_>>();
        for w in &theirs[..cut(&o.path)] {
            for m in mine {
                let (a, b, c, e) = (m[0], m[1], w[0], w[1]);
                if cr(a, b, c) * cr(a, b, e) < -1e-9 && cr(c, e, a) * cr(c, e, b) < -1e-9 {
                    n += 1;
                }
            }
        }
    }
    n
}

fn path_length(p: &[DVec2]) -> f64 {
    p.windows(2).map(|w| w[0].distance(w[1])).sum()
}

/// ATREA GP Ø90/75: pressure loss against flow, read from the graph
/// "Green Pipe" of the ATREA element catalogue A2328 26/06, p. 53
/// (m³/h, Pa; taken as per metre of duct, the graph gives no length).
const GP_LOSS: [(f64, f64); 11] = [
    (0.0, 0.0),
    (5.0, 0.20),
    (10.0, 0.42),
    (15.0, 0.68),
    (20.0, 0.99),
    (25.0, 1.42),
    (30.0, 2.02),
    (35.0, 2.74),
    (40.0, 3.57),
    (45.0, 4.41),
    (50.0, 5.17),
];

/// The loss of a radial hose system terminal's box at the terminal's
/// flow `q` m³/h, Pa ([`PKS_LOSS`]).
pub fn box_loss(q: f64) -> f64 {
    curve(&PKS_LOSS, q)
}

/// ATREA PKS (the ceiling / wall box of a plate valve): pressure loss
/// against flow, read from the graph "PMI, KMI, PKS" of the ATREA
/// element catalogue 26/06, p. 52 (m³/h, Pa).
const PKS_LOSS: [(f64, f64); 12] = [
    (0.0, 0.0),
    (25.0, 1.7),
    (50.0, 3.8),
    (73.0, 6.6),
    (100.0, 14.5),
    (140.0, 24.6),
    (150.0, 26.0),
    (175.0, 29.5),
    (200.0, 34.1),
    (250.0, 41.5),
    (300.0, 50.6),
    (350.0, 56.3),
];

/// ATREA PZ (the rain louvre): pressure loss against flow, intake and
/// exhaust, read from the graph "SMD, PZ" of the ATREA element
/// catalogue 26/06, p. 53 (m³/h, Pa).
const PZ_INTAKE: [(f64, f64); 10] = [
    (0.0, 0.0),
    (100.0, 0.55),
    (150.0, 1.15),
    (200.0, 2.0),
    (230.0, 2.55),
    (300.0, 3.35),
    (350.0, 3.85),
    (400.0, 4.4),
    (450.0, 4.85),
    (500.0, 5.05),
];
const PZ_EXHAUST: [(f64, f64); 12] = [
    (0.0, 0.0),
    (50.0, 0.6),
    (100.0, 1.4),
    (130.0, 1.85),
    (150.0, 2.4),
    (175.0, 2.8),
    (200.0, 3.2),
    (250.0, 4.25),
    (300.0, 5.4),
    (350.0, 6.6),
    (400.0, 7.4),
    (500.0, 8.45),
];

/// A maker's curve at `q`: linear between its points, the last step
/// going on beyond them.
fn curve(points: &[(f64, f64)], q: f64) -> f64 {
    let k = points
        .windows(2)
        .position(|w| q <= w[1].0)
        .unwrap_or(points.len() - 2);
    let (p, n) = (points[k], points[k + 1]);
    p.1 + (n.1 - p.1) * (q - p.0) / (n.0 - p.0)
}

/// Velocity and pressure loss per metre of an ATREA GP duct at `q` m³/h,
/// from the maker's graph (linear between its points; beyond 50 m³/h,
/// which ATREA does not allow, the last step goes on).
pub(crate) fn gp_friction(q: f64) -> (f64, f64) {
    let a = std::f64::consts::PI * 0.075 * 0.075 / 4.0;
    let v = q / 3600.0 / a;
    (v, curve(&GP_LOSS, q))
}

/// Pressure lost per metre in a round duct, Pa/m.
fn friction(q_m3h: f64, d: f64, rough: f64) -> (f64, f64) {
    let a = std::f64::consts::PI * d * d / 4.0;
    let v = q_m3h / 3600.0 / a;
    let re = v * d / 1.5e-5;
    if re < 1.0 {
        return (v, 0.0);
    }
    let lambda = if re < 2300.0 {
        64.0 / re
    } else {
        0.25 / ((rough / (3.7 * d) + 5.74 / re.powf(0.9)).log10()).powi(2)
    };
    (v, lambda / d * 1.2 * v * v / 2.0)
}

/// A number with one decimal and a decimal comma, for Slovak text.
fn comma(v: f64) -> String {
    format!("{v:.1}").replace('.', ",")
}

fn ceil_to(v: f64, step: f64) -> f64 {
    (v / step).ceil() * step
}

/// Share `total` among rooms: each room first gets its need rounded up
/// to a whole `step`, then the steps left to reach `total` go to the
/// rooms in proportion to their needs (largest remainders first), so
/// every room gets at least its need and the shares sum to `total`.
fn apportion(needs: &[f64], total: f64, step: f64) -> Vec<f64> {
    let base: Vec<i64> = needs
        .iter()
        .map(|n| (n / step - 1e-9).ceil().max(0.0) as i64)
        .collect();
    let sum: f64 = needs.iter().sum();
    let mut left = (total / step).round() as i64 - base.iter().sum::<i64>();
    let mut got = base.clone();
    if left > 0 && sum > 0.0 {
        let extra = left as f64;
        let exact: Vec<f64> = needs.iter().map(|n| n / sum * extra).collect();
        for (k, e) in exact.iter().enumerate() {
            got[k] += e.floor() as i64;
        }
        left -= exact.iter().map(|e| e.floor() as i64).sum::<i64>();
        let mut order: Vec<usize> = (0..needs.len()).collect();
        order.sort_by(|&a, &b| {
            (exact[b] - exact[b].floor())
                .total_cmp(&(exact[a] - exact[a].floor()))
                .then(needs[b].total_cmp(&needs[a]))
        });
        for &k in order.iter().take(left.max(0) as usize) {
            got[k] += 1;
        }
    }
    got.into_iter().map(|g| g as f64 * step).collect()
}

/// Decree 259/2008 Z. z., annex 2, table 4: the least air changes of
/// short-stay rooms, 1/h (the lower end where it gives a range). Used
/// for buildings other than dwellings; a dwelling's rooms are not in it.
pub fn table4(k: RoomType) -> Option<f64> {
    match k {
        RoomType::Hall | RoomType::Staircase => Some(2.0),
        RoomType::Bathroom => Some(10.0),
        RoomType::Toilet => Some(5.0),
        RoomType::Pantry => Some(10.0),
        RoomType::Wardrobe => Some(10.0),
        _ => None,
    }
}

/// Is the building for dwelling (its use in the project information
/// says so, or says nothing)?
pub fn is_residential(model: &Model) -> bool {
    let u = model
        .project_info()
        .map(|(_, p)| p.building_use.to_lowercase())
        .unwrap_or_default();
    u.trim().is_empty()
        || [
            "dwelling",
            "residential",
            "family house",
            "bytov",
            "byt ",
            "obyt",
            "rodinn",
        ]
        .iter()
        .any(|w| format!("{u} ").contains(w))
}

/// A loggia, a terrace, a balcony: outdoors, not aired.
fn is_outdoor(text: &str) -> bool {
    let t = text.to_lowercase();
    [
        "lodži", "lodzi", "loggia", "teras", "terrace", "balkón", "balkon", "balcony", "zápraž",
        "zapraz", "porch",
    ]
    .iter()
    .any(|w| t.contains(w))
}

/// The level the design is for: the one with the most rooms.
fn level_of(model: &Model) -> Option<ElementId> {
    let mut best: Option<(ElementId, usize)> = None;
    for (e, _) in model.levels() {
        let n = model
            .iter()
            .filter(|x| matches!(&x.kind, ElementKind::Room(r) if r.level == e.id))
            .count();
        if n > 0 && best.is_none_or(|b| n > b.1) {
            best = Some((e.id, n));
        }
    }
    best.map(|b| b.0)
}

/// Design the ventilation of the house's main storey.
/// The calculation the recuperation window's settings and results are
/// kept under in the project.
pub const CALC: &str = "recuperation";

/// What the project keeps of the window: its settings and the heater it
/// sized (by article number), which the bills read.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Kept {
    pub opts: Opts,
    pub heater: Option<String>,
    /// The humidifier sized, by its type.
    pub humid: Option<String>,
}

/// What the window last wrote to the project.
pub fn kept(model: &Model) -> Option<Kept> {
    creabim_core::results::settings_of(model, CALC)
}

/// The design's results as the project keeps them: the unit's flow and
/// pressures and the heater's, on the placed unit and for the building.
pub fn result_set(model: &Model, d: &Design, o: &Opts) -> creabim_core::results::ResultSet {
    use creabim_core::results::{CalcValue as V, ResultSet, Unit};
    let kept = Kept {
        opts: o.clone(),
        heater: d.heater.as_ref().map(|h| h.code.to_string()),
        humid: d.humid.as_ref().map(|h| h.code.to_string()),
    };
    let mut s = ResultSet::new(CALC, "Vetranie s rekuperáciou", "STN 73 4301").with_settings(&kept);
    let mut v = vec![];
    if d.unit.is_some() {
        v.extend([
            V::num("flow", "Prietok jednotky", d.flow, Unit::M3h),
            V::num("dp_supply", "Tlaková strata prívodu", d.dp_supply, Unit::Pa),
            V::num(
                "dp_extract",
                "Tlaková strata odvodu",
                d.dp_extract,
                Unit::Pa,
            ),
        ]);
    }
    if let Some(h) = &d.heater {
        let what = crate::airheater::by_code(h.code).map_or(String::new(), |x| x.generic());
        v.extend([
            V::text("heater", "Ohrievač za jednotkou", what),
            V::num("heater_t_in", "Vzduch pred ohrievačom", h.t_in, Unit::C),
            V::num("heater_t_out", "Privádzaný vzduch", h.t_target, Unit::C),
            V::num("heater_need", "Potrebný výkon ohrievača", h.need, Unit::W),
            V::num("heater_power", "Výkon ohrievača", h.power, Unit::W),
        ]);
        if let Some(p) = h.air_dp {
            v.push(V::num("heater_dp", "Tlaková strata ohrievača", p, Unit::Pa));
        }
        if let Some(w) = h.water_ls {
            v.push(V::num(
                "heater_water",
                "Prietok vody ohrievača",
                w,
                Unit::Ls,
            ));
        }
        if let Some(t) = h.t_water_out {
            v.push(V::text(
                "heater_regime",
                "Teplota vody ohrievača",
                format!("{:.0}/{:.0} °C", h.t_water, t),
            ));
        }
    }
    if let Some(h) = &d.humid {
        let what = crate::humidifier::by_code(h.code).map_or(String::new(), |x| x.generic());
        v.extend([
            V::text("humid", "Zvlhčovač", what),
            V::num("humid_need", "Potrebné množstvo pary", h.need, Unit::None),
            V::num(
                "humid_phi",
                "Relatívna vlhkosť v miestnostiach",
                h.phi,
                Unit::Pct,
            ),
        ]);
    }
    if v.is_empty() {
        v.push(V::text("design", "Návrh", "bez centrálnej jednotky"));
    }
    let unit = model.iter().find(|e| {
        matches!(e.kind, ElementKind::Object(_))
            && creabim_core::objects::type_of(model, e)
                .and_then(|t| t.catalogue.as_deref())
                .is_some_and(|k| k.starts_with(UNIT_KEY))
    });
    if let Some(e) = unit {
        s.put(e.id, v.clone());
    }
    s.put_system("", v);
    s
}

/// The steam humidifier, as `o.humid` asks: the supply air from the
/// outdoor air at θe brought to φi at the supplied rooms' temperature;
/// its steam distributor in the unit's supply main.
fn humidify(d: &mut Design, model: &Model, ho: &heatloss::Opts, o: &Opts) {
    use crate::humidifier;
    if o.humid.kind == humidifier::Kind::None {
        return;
    }
    let Some(u) = d.unit.map(|i| &catalogue().units[i]) else {
        return;
    };
    let tables = crate::thermcheck::tables_of(model);
    let Some(phi) = o.humid.phi.or_else(|| humidifier::phi_default(&tables)) else {
        d.warnings.push("Zvlhčovanie: zadaj relatívnu vlhkosť v miestnostiach (v tabuľkách noriem chýba φi STN 73 0540-2).".into());
        return;
    };
    let warmest = d
        .rooms
        .iter()
        .filter(|r| r.role == Role::Supply)
        .map(|r| r.ti)
        .fold(f64::NAN, f64::max);
    let Some(ti) = o.t_supply.or((!warmest.is_nan()).then_some(warmest)) else {
        return;
    };
    match humidifier::size(&tables, d.flow, ho.te, ti, phi, u.spigot) {
        Ok(h) => d.humid = Some(h),
        Err(e) => d.warnings.push(e),
    }
}

/// The heater after the unit, as `o.heater` asks (George 2026-12-17):
/// the exchanger warms the outdoor air at θe towards the extract air
/// (the extract rooms' θint by their air), the heater brings it to the
/// supply temperature; its air side loss joins the supply's.
fn heat_supply(d: &mut Design, ho: &heatloss::Opts, o: &Opts) {
    use crate::airheater::{self, Kind};
    if o.heater.kind == Kind::None {
        return;
    }
    let Some(u) = d.unit.map(|i| &catalogue().units[i]) else {
        return;
    };
    let air = |role: Role| -> Option<f64> {
        let (q, qt) = d
            .rooms
            .iter()
            .filter(|r| r.role == role && r.design > 0.0)
            .fold((0.0, 0.0), |(q, qt), r| {
                (q + r.design, qt + r.design * r.ti)
            });
        (q > 0.0).then(|| qt / q)
    };
    let warmest = d
        .rooms
        .iter()
        .filter(|r| r.role == Role::Supply)
        .map(|r| r.ti)
        .fold(f64::NAN, f64::max);
    let target = o.t_supply.or((!warmest.is_nan()).then_some(warmest));
    let (Some(t_ex), Some(target)) = (air(Role::Extract), target) else {
        return;
    };
    // the catalogue's efficiency as a share or per cent
    let eta = o
        .heater
        .efficiency
        .or(u.efficiency.map(|e| if e <= 1.0 { e * 100.0 } else { e }));
    let Some(eta) = eta else {
        d.warnings.push(
            "Ohrievač: zadaj teplotnú účinnosť rekuperácie z technického listu jednotky (katalóg ju neuvádza); bez nej sa teplota vzduchu za výmenníkom nedá určiť."
                .into(),
        );
        return;
    };
    let t_in = airheater::inlet(ho.te, t_ex, eta);
    let t_water = o
        .heater
        .t_water
        .or(o.t_flow)
        .unwrap_or(crate::hpsizing::HpInput::default().t_flow);
    let Some(h) = airheater::size(o.heater.kind, u.spigot, d.flow, t_in, target, t_water) else {
        d.warnings.push(format!(
            "Ohrievač: pre hrdlo jednotky Ø{:.0} nie je v podkladoch ohrievač tohto druhu.",
            u.spigot
        ));
        return;
    };
    d.dp_supply += h.air_dp.unwrap_or(0.0);
    d.heater = Some(h);
}

pub fn design(model: &Model, ho: &heatloss::Opts, o: &Opts) -> Design {
    let cat = catalogue();
    let mut d = Design::default();
    let Some(level) = level_of(model) else {
        d.warnings
            .push("V modeli nie sú miestnosti: návrh potrebuje miestnosti s typom.".into());
        return d;
    };
    d.level = Some(level);
    let losses = heatloss::building(model, ho);
    let residential = is_residential(model);
    let mut geo: Vec<RoomGeo> = vec![];
    let mut need: Vec<f64> = vec![];
    let mut volume: Vec<f64> = vec![];
    for hl in &losses.rooms {
        let Some(e) = model.get(hl.id) else { continue };
        let ElementKind::Room(r) = &e.kind else {
            continue;
        };
        if r.level != level {
            continue;
        }
        let Some(shape) = creabim_core::room::shape_of(model, r) else {
            continue;
        };
        if is_outdoor(&e.name) || is_outdoor(&r.occupancy) {
            continue;
        }
        geo.push(RoomGeo {
            id: e.id,
            outline: shape.outline,
            kind: hl.kind,
            ti: hl.ti,
            decentral: r.decentral_hrv,
            number: hl.number.clone(),
            name: hl.name.clone(),
            height: creabim_core::room::height(model, r),
            bounded_by: shape.bounded_by.clone(),
        });
        // a building other than dwellings: the decree's least air
        // changes for the rooms its table lists
        let n4 = if residential { None } else { table4(hl.kind) };
        volume.push(hl.volume);
        need.push(match n4 {
            Some(n) => hl.v_min.max(n * hl.volume).round(),
            None => hl.v_min.round(),
        });
    }
    if geo.is_empty() {
        d.warnings.push("Miestnosti podlažia nemajú obrys.".into());
        return d;
    }
    let ds = doors(model, level, &geo);
    for g in &geo {
        if g.height > 3.0 + 1e-6 && g.kind.needs().ach.unwrap_or(0.0) > 0.0 {
            d.warnings.push(format!(
                "{} {}: svetlá výška {:.2} m je nad 3 m, pre ktoré STN EN 12831-1 tab. B.7 najmenšiu výmenu vzduchu neodporúča: prietok overiť inak.",
                g.number, g.name, g.height
            ));
        }
    }

    // what each room gets
    for (i, g) in geo.iter().enumerate() {
        let n = g.kind.needs();
        let role = if g.kind == RoomType::Garage {
            Role::Out
        } else if g.decentral {
            Role::Decentral
        } else if n.exhaust && need[i] > 0.0 {
            Role::Extract
        } else if !n.exhaust
            && need[i] > 0.0
            && !matches!(g.kind, RoomType::Hall | RoomType::Staircase)
        {
            Role::Supply
        } else {
            Role::Transfer
        };
        d.rooms.push(RoomAir {
            id: g.id,
            number: g.number.clone(),
            name: g.name.clone(),
            role,
            need: need[i],
            design: 0.0,
            ducts: 0,
            terminals: vec![],
            ti: g.ti,
        });
    }
    // room units only (no central unit): the other rooms are aired by
    // their windows and get nothing from the design
    if !o.central {
        for r in d.rooms.iter_mut() {
            if matches!(r.role, Role::Supply | Role::Extract) {
                r.role = Role::Transfer;
            }
        }
        d.warnings.push(
            "Bez centrálnej jednotky: navrhujú sa len decentrálne jednotky v označených miestnostiach, ostatné miestnosti sa vetrajú prirodzene (oknami).".into(),
        );
    }
    if d.rooms.iter().any(|r| r.role == Role::Out) {
        d.warnings.push(
            "Garáž sa na vzduch domu nepripája (iný druh prevádzky): vetrá sa samostatne.".into(),
        );
    }
    d.need_supply = d
        .rooms
        .iter()
        .filter(|r| r.role == Role::Supply)
        .map(|r| r.need)
        .sum::<f64>()
        + 0.0;
    d.need_extract = d
        .rooms
        .iter()
        .filter(|r| r.role == Role::Extract)
        .map(|r| r.need)
        .sum::<f64>()
        + 0.0;

    // the balance: the smaller side raised to the larger, both sides
    // summing to the same flow in steps of 5 m³/h
    let base = |role| -> f64 {
        d.rooms
            .iter()
            .filter(|r| r.role == role)
            .map(|r| ceil_to(r.need - 1e-9, 5.0).max(0.0))
            .sum()
    };
    let mut q = base(Role::Supply).max(base(Role::Extract));
    // STN 73 4301 čl. 4.2.2.2 (budovy na bývanie, rodinné domy too):
    // the dwelling ventilated at an average 0.5 air changes an hour, and
    // at the same time at least 15 m³/h of fresh air a person present
    if residential {
        d.volume = d
            .rooms
            .iter()
            .zip(&volume)
            .filter(|(r, _)| r.role != Role::Out)
            .map(|(_, v)| v)
            .sum();
        d.need_norm = (0.5 * d.volume).max(15.0 * o.persons as f64);
        if q > 0.0 && q + 1e-9 < d.need_norm {
            let raised = ceil_to(d.need_norm - 1e-9, 5.0);
            d.warnings.push(format!(
                "Prietok zvýšený z {q:.0} na {raised:.0} m³/h: STN 73 4301 čl. 4.2.2.2 požaduje 0,5 1/h z objemu {:.0} m³ ({:.0} m³/h) a najmenej 15 m³/h na osobu ({} os. = {} m³/h).",
                d.volume,
                0.5 * d.volume,
                o.persons,
                15 * o.persons
            ));
            q = raised;
        }
    }
    for role in [Role::Supply, Role::Extract] {
        let idx: Vec<usize> = (0..d.rooms.len())
            .filter(|&i| d.rooms[i].role == role)
            .collect();
        let needs: Vec<f64> = idx.iter().map(|&i| d.rooms[i].need).collect();
        for (k, v) in apportion(&needs, q, 5.0).into_iter().enumerate() {
            d.rooms[idx[k]].design = v;
        }
    }
    let sum = |role| -> f64 {
        d.rooms
            .iter()
            .filter(|r| r.role == role)
            .map(|r| r.design)
            .sum::<f64>()
            // an empty sum is −0
            + 0.0
    };
    d.flow = sum(Role::Supply).max(sum(Role::Extract));
    let central = d.flow > 0.0;
    if central && (d.need_supply == 0.0 || d.need_extract == 0.0) {
        d.warnings.push(
            "Chýba prívodná alebo odvodná strana (typy miestností): vyváženie nie je možné.".into(),
        );
    }

    // the unit
    if central {
        let mut fits: Vec<(usize, &Unit)> = cat
            .units
            .iter()
            .enumerate()
            .filter(|(_, u)| u.series == o.series)
            .collect();
        fits.sort_by(|a, b| a.1.q_max.total_cmp(&b.1.q_max));
        d.unit = fits
            .iter()
            .find(|(_, u)| u.q_max * o.use_of_unit >= d.flow)
            .or(fits.last())
            .map(|(i, _)| *i);
        if let Some(u) = d.unit.map(|i| &cat.units[i]) {
            if u.q_max * o.use_of_unit < d.flow {
                d.warnings.push(format!(
                    "Prietok {:.0} m³/h je nad {:.0} % najväčšej jednotky {}.",
                    d.flow,
                    o.use_of_unit * 100.0,
                    u.name
                ));
            }
        }
    }

    // where the unit goes: a technical room, else a laundry, a store,
    // a wardrobe, a hall; on an outer wall for short outdoor ducts
    let order = [
        RoomType::Utility,
        RoomType::Laundry,
        RoomType::Pantry,
        RoomType::Wardrobe,
        RoomType::Hall,
    ];
    let unit_room = order.iter().find_map(|k| {
        geo.iter().enumerate().find_map(|(i, g)| {
            (g.kind == *k && d.rooms[i].role != Role::Decentral && d.rooms[i].role != Role::Out)
                .then_some(i)
        })
    });
    let ceiling = unit_room.map_or(2.6, |i| geo[i].height) + 0.08;
    let z = match o.route {
        Route::Floor | Route::Split => -0.06,
        Route::Ceiling => ceiling,
    };
    d.z = z;
    d.z_extract = if o.route == Route::Split { ceiling } else { z };
    // over the top storey's ceiling is the unheated attic
    if o.route != Route::Floor && central && d.level.is_some() && d.level == top_storey(model) {
        let laid_in = match (o.attic, d.level) {
            (Attic::InCeiling, Some(level)) => {
                ceiling_bed(model, level, unit_room.map(|i| geo[i].outline.clone()))
            }
            _ => None,
        };
        match laid_in {
            Some(bed) => {
                // on the vapour barrier, the GP hose's axis its radius over it
                let axis = bed + GP_OUTER / 2.0;
                if o.route == Route::Ceiling {
                    d.z = axis;
                }
                d.z_extract = axis;
                d.warnings.push(
                    "Potrubie nad stropom najvyššieho podlažia leží na parozábrane stropu pod jeho tepelnou izoláciou: prestupy parozábranou utesniť; teplotu okolo potrubia zo skladby stropu a ochladenie vzduchu ukáže Dimenzovanie potrubí VZT › Izolácia potrubí a kondenzácia.".into(),
                );
            }
            None => {
                d.attic_wrap = true;
                if o.attic == Attic::InCeiling {
                    d.warnings.push(
                        "Strop najvyššieho podlažia nemá skladbu s tepelnou izoláciou: potrubie nad ním nemožno uložiť do izolácie stropu, je obalené rohožou.".into(),
                    );
                }
                d.warnings.push(
                    "Potrubie nad stropom najvyššieho podlažia vedie nevykurovaným podkrovím: hadice, rozdeľovač aj prípojka sú obalené rohožou z minerálnej vlny s Al fóliou hr. 30 mm ako potrubie vonkajšieho vzduchu; tepelnú stratu a ochladenie vzduchu ukáže Dimenzovanie potrubí VZT › Izolácia potrubí a kondenzácia.".into(),
                );
            }
        }
    }
    if central {
        match unit_room {
            None => d.warnings.push(
                "Nenašla sa technická miestnosť, práčovňa, sklad ani chodba pre jednotku: umiestni ju ručne.".into(),
            ),
            Some(ui) => {
                let g = &geo[ui];
                let edges = outer_edges(model, &geo, ui);
                let (a, b, n, th) = match edges
                    .iter()
                    .max_by(|x, y| x.0.distance(x.1).total_cmp(&y.0.distance(y.1)))
                {
                    Some(&(a, b, th, wid)) => {
                        d.unit_wall = Some(wid);
                        (a, b, outward(&g.outline, a, b), th)
                    }
                    None => {
                        d.warnings.push(format!(
                            "Miestnosť {} nemá obvodovú stenu: nasávanie a výfuk idú zvislo cez strop a strechu, doplniť strešné prestupy a hlavice.",
                            g.name
                        ));
                        d.through_roof = Some(g.height + 0.6);
                        let (a, b) = (g.outline[0], g.outline[1 % g.outline.len()]);
                        (a, b, outward(&g.outline, a, b), 0.4)
                    }
                };
                let along = (b - a).normalize();
                let w = d.unit.map_or(0.6, |i| cat.units[i].size[0]);
                let at = a + along * (0.15 + w / 2.0).min(a.distance(b) / 2.0);
                d.unit_at = Some((at, turn_to(n)));
                // through the outer wall to its face and a little out,
                // for the louvre
                d.outside = vec![at + n * (th + 0.08)];
                // the boxes beside it, in the floor or above the ceiling
                let s = at + along * (w / 2.0 + 0.45) - n * 0.35;
                let e = at + along * (w / 2.0 + 1.15) - n * 0.35;
                let e = if creabim_core::polygon::contains(&g.outline, e) {
                    e
                } else {
                    at - n * 1.0
                };
                d.boxes = [(s, turn_to(n)), (e, turn_to(n))];
                d.box_along = along;
            }
        }
    }

    // terminals in every central room
    let door_pts = |i: usize| -> Vec<DVec2> {
        ds.iter()
            .filter(|x| x.a == Some(i) || x.b == Some(i))
            .map(|x| x.mid)
            .collect()
    };
    for (i, r) in d.rooms.iter_mut().enumerate() {
        if !matches!(r.role, Role::Supply | Role::Extract) {
            continue;
        }
        let ducts = (r.design / o.per_duct).ceil().max(1.0) as u32;
        // ATREA: a plate valve takes one GP run (transition chamber PKS
        // Ø100/Ø100 GP, valve Ø100) or two (PKS 2×Ø100/Ø125 GP, valve
        // Ø125), each run by the GP connection set
        let per_valve = o.runs_per_valve.clamp(1, 2);
        let terms = ducts.div_ceil(per_valve) as usize;
        r.ducts = ducts;
        let places = terminal_places(&geo[i], &door_pts(i), terms);
        let mut left = ducts;
        for p in places {
            let k = left.min(per_valve);
            left -= k;
            r.terminals.push(Terminal {
                at: p,
                flow: (r.design * k as f64 / ducts as f64).round(),
                ducts: k,
            });
        }
    }

    // routes: room to room through the doors, to the unit's room
    if let (Some(ui), Some(_)) = (unit_room, d.unit_at) {
        let n = geo.len();
        let mut prev: Vec<Option<(usize, usize)>> = vec![None; n];
        let mut seen = vec![false; n];
        seen[ui] = true;
        let mut queue = std::collections::VecDeque::from([ui]);
        while let Some(i) = queue.pop_front() {
            for (k, dr) in ds.iter().enumerate() {
                let other = if dr.a == Some(i) {
                    dr.b
                } else if dr.b == Some(i) {
                    dr.a
                } else {
                    None
                };
                if let Some(j) = other {
                    if !seen[j] {
                        seen[j] = true;
                        prev[j] = Some((i, k));
                        queue.push_back(j);
                    }
                }
            }
        }
        // every GP run: its room, terminal, and the doors back to the
        // unit's room
        struct Run {
            room: usize,
            terminal: usize,
            /// Which of the terminal's runs (its PKS spigot).
            dn: u32,
            chain: Vec<usize>,
        }
        let mut runs: Vec<Run> = vec![];
        for (ri, r) in d.rooms.iter().enumerate() {
            if !matches!(r.role, Role::Supply | Role::Extract) {
                continue;
            }
            if !seen[ri] {
                d.warnings.push(format!(
                    "{} {}: nevedie k nej žiadne dvere z miestnosti jednotky, potrubie treba viesť ručne.",
                    r.number, r.name
                ));
                continue;
            }
            let mut chain = vec![];
            let mut at = ri;
            while let Some((p, k)) = prev[at] {
                chain.push(k);
                at = p;
            }
            for (ti, t) in r.terminals.iter().enumerate() {
                for dn in 0..t.ducts {
                    runs.push(Run {
                        room: ri,
                        terminal: ti,
                        dn,
                        chain: chain.clone(),
                    });
                }
            }
        }
        // too many runs for the door into the unit's room: the manifolds
        // go just past that door, the unit's Spiro mains through it
        let mut via_door: std::collections::HashMap<usize, usize> = Default::default();
        for r in &runs {
            if let Some(&k) = r.chain.last() {
                *via_door.entry(k).or_default() += 1;
            }
        }
        if let Some((&k0, &n0)) = via_door.iter().max_by_key(|(_, n)| **n) {
            let dr = &ds[k0];
            if !dr.open && n0 as f64 * 0.095 > dr.width - 0.2 {
                let into = if dr.a == Some(ui) { dr.b } else { dr.a };
                if let Some(x) = into {
                    // the side of the door the room past it is on
                    let side = if room_at(&geo, dr.mid + dr.n * (dr.thick / 2.0 + 0.15)) == Some(x)
                    {
                        1.0
                    } else {
                        -1.0
                    };
                    let out = dr.n * side;
                    let along = dr.n.perp();
                    let line = dr.mid + out * (dr.thick / 2.0 + 0.5);
                    let count = |sup: bool| {
                        runs.iter()
                            .filter(|r| (d.rooms[r.room].role == Role::Supply) == sup)
                            .count() as f64
                    };
                    let (ns, ne) = (count(true), count(false));
                    // supply on one side of the door, extract on the other
                    let s = line - along * (0.35 + ns * MANIFOLD_STEP / 2.0);
                    let e = line + along * (0.35 + ne * MANIFOLD_STEP / 2.0);
                    if creabim_core::polygon::contains(&geo[x].outline, s)
                        && creabim_core::polygon::contains(&geo[x].outline, e)
                    {
                        d.boxes = [(s, turn_to(out)), (e, turn_to(out))];
                        d.box_along = along;
                        d.main_via = vec![
                            dr.mid - out * (dr.thick / 2.0 + 0.3),
                            dr.mid + out * (dr.thick / 2.0 + 0.3),
                        ];
                        for r in runs.iter_mut() {
                            // the rest reach the unit's room some other
                            // way (a partition) and leave it by that door
                            if r.chain.last() == Some(&k0) {
                                r.chain.pop();
                            } else {
                                r.chain.push(k0);
                            }
                        }
                        d.warnings.push(format!(
                            "Dverami {:.2} m do miestnosti jednotky by išlo {} potrubí GP: rozdeľovače sú za dverami, k jednotke vedú potrubia Spiro.",
                            dr.width, n0
                        ));
                    }
                }
            }
        }
        // each door's runs side by side, 0.1 m apart (GP is Ø90), packed
        // closer where the door is too narrow, which is warned
        let mut lane: Vec<std::collections::HashMap<usize, f64>> =
            vec![Default::default(); runs.len()];
        for (k, dr) in ds.iter().enumerate() {
            let mut through: Vec<usize> = (0..runs.len())
                .filter(|&j| runs[j].chain.contains(&k))
                .collect();
            // side by side as they fan out on the terminals' side: each
            // by where it comes from (its valve, or the door before),
            // so none crosses another leaving the door
            let from = |j: usize| -> DVec2 {
                let r = &runs[j];
                let at = r.chain.iter().position(|x| *x == k).unwrap_or(0);
                if at == 0 {
                    d.rooms[r.room].terminals[r.terminal].at
                } else {
                    ds[r.chain[at - 1]].mid
                }
            };
            // nested: of those turning off to one side, the one turning
            // first (the nearest the door) runs outermost on that side
            let axis = dr.n.perp();
            let key = |j: usize| {
                let v = from(j) - dr.mid;
                let (across, deep) = (v.dot(axis), v.dot(dr.n).abs());
                if across > 0.15 {
                    1e3 - deep
                } else if across < -0.15 {
                    -1e3 + deep
                } else {
                    across
                }
            };
            through.sort_by(|a, b| key(*a).total_cmp(&key(*b)));
            let n = through.len();
            if n == 0 {
                continue;
            }
            let room = dr.width - 0.2;
            let step = if n > 1 {
                (room / (n - 1) as f64).min(0.1)
            } else {
                0.0
            };
            if dr.partition {
                d.warnings.push(format!(
                    "Prestup cez priečku pre {} potrubí GP Ø90 (šírka zväzku {:.2} m): zakresliť prestup v priečke.",
                    n,
                    (n as f64 * 0.1).min(dr.width + 0.1)
                ));
            }
            if !dr.open && n as f64 * 0.095 > dr.width {
                d.warnings.push(format!(
                    "Dverami {:.2} m ide {} potrubí GP Ø90, vedľa seba sa zmestí {}: viesť časť pod priečkou, alebo zvýšiť prietok na potrubie.",
                    dr.width,
                    n,
                    (dr.width / 0.095).floor()
                ));
            }
            for (pos, &j) in through.iter().enumerate() {
                lane[j].insert(k, (pos as f64 - (n as f64 - 1.0) / 2.0) * step);
            }
        }
        // each run through its doors, up to the room of the manifolds
        // two ways out of its valve: first one way or the other; the one
        // crossing the runs already laid the least is taken below
        let mut heads: Vec<[(Vec<DVec2>, usize); 2]> = vec![];
        for (j, run) in runs.iter().enumerate() {
            let mut both = vec![];
            for vertical_first in [false, true] {
                let t = &d.rooms[run.room].terminals[run.terminal];
                // the PKS's spigots 0.1 m apart
                let spig = (run.dn as f64 - (t.ducts as f64 - 1.0) / 2.0) * 0.1;
                let mut pts = vec![t.at + DVec2::new(spig, spig)];
                let mut room = run.room;
                for &k in &run.chain {
                    let dr = &ds[k];
                    let side =
                        if room_at(&geo, dr.mid + dr.n * (dr.thick / 2.0 + 0.15)) == Some(room) {
                            1.0
                        } else {
                            -1.0
                        };
                    let along = dr.n.perp();
                    let lane = along * lane[j].get(&k).copied().unwrap_or(0.0);
                    let here = dr.mid + lane + dr.n * side * (dr.thick / 2.0 + 0.3);
                    let there = dr.mid + lane - dr.n * side * (dr.thick / 2.0 + 0.3);
                    let c = if pts.len() == 1 {
                        ell(pts[0], here, Some(&geo[room].outline), vertical_first)
                    } else {
                        ell_from(&pts, here, Some(&geo[room].outline))
                    };
                    if let Some(c) = c {
                        pts.push(c);
                    }
                    pts.push(here);
                    pts.push(there);
                    room = room_at(&geo, there).unwrap_or(room);
                }
                both.push((pts, room));
            }
            let second = both.pop().unwrap();
            let first = both.pop().unwrap();
            heads.push([first, second]);
        }
        // the runs on each side branch off the manifold MANIFOLD_STEP
        // apart, square to it, and never along it: the ones heading on
        // towards an end of the manifold take the places nearest that
        // end, nested (the nearest the end the closest to the manifold),
        // so none crosses another (George 2026-11-27: "nekrížiť sa")
        let along = if d.box_along.length() > 0.5 {
            d.box_along
        } else {
            DVec2::X
        };
        let across = along.perp();
        let mut place: Vec<(DVec2, f64)> = vec![(DVec2::ZERO, 0.0); runs.len()];
        for s in 0..2 {
            let box_at = d.boxes[s].0;
            let mine: Vec<usize> = (0..runs.len())
                .filter(|&j| (d.rooms[runs[j].room].role == Role::Supply) == (s == 0))
                .collect();
            let n = mine.len();
            // where each comes from along the manifold
            let mut order = mine.clone();
            let key =
                |j: usize| (heads[j][0].0.last().copied().unwrap_or(box_at) - box_at).dot(along);
            order.sort_by(|a, b| key(*a).total_cmp(&key(*b)));
            for (slot, &j) in order.iter().enumerate() {
                let at = box_at + along * ((slot as f64 - (n as f64 - 1.0) / 2.0) * MANIFOLD_STEP);
                // how many places lie between it and the end it heads to
                let k = key(j) - (at - box_at).dot(along);
                let rank = if k < 0.0 { slot } else { n - 1 - slot };
                place[j] = (at, 0.25 + 0.1 * rank as f64);
            }
        }
        // both ways of every run, finished to its place at the manifold
        let mut ways: Vec<[Vec<DVec2>; 2]> = vec![];
        for j in 0..runs.len() {
            let (target, off) = place[j];
            let finish = |(mut pts, room): (Vec<DVec2>, usize)| -> Vec<DVec2> {
                let last = *pts.last().unwrap();
                // over to its own line beside the manifold, along it, and in
                let side = if (last - target).dot(across) >= 0.0 {
                    1.0
                } else {
                    -1.0
                };
                let lane_at =
                    |p: DVec2| target + across * side * off + along * (p - target).dot(along);
                let near = (last - target).dot(across).abs() <= off + 0.05;
                if !near {
                    let c = lane_at(last);
                    if creabim_core::polygon::contains(&geo[room].outline, c) {
                        pts.push(c);
                    } else if let Some(c) =
                        ell_from(&pts, lane_at(target), Some(&geo[room].outline))
                    {
                        pts.push(c);
                    }
                } else {
                    // beside it already: out to its line first
                    pts.push(lane_at(last));
                }
                pts.push(lane_at(target));
                pts.push(target);
                pts.dedup_by(|a, b| a.distance(*b) < 0.02);
                no_jog(straighten(pts))
            };
            let [a, b] = heads[j].clone();
            ways.push([finish(a), finish(b)]);
        }
        // each takes the way crossing (or running along) the runs of its
        // side the least: first against those laid before it, then once
        // more against all the others' choices, so two runs of one room
        // never share a line where the first laid took the other's
        // natural way (starter house kitchen 2026-12-15)
        let side_of = |j: usize| d.rooms[runs[j].room].role == Role::Supply;
        let mut pick = vec![0usize; runs.len()];
        for j in 0..runs.len() {
            let laid: Vec<&Vec<DVec2>> = (0..j)
                .filter(|&i| side_of(i) == side_of(j))
                .map(|i| &ways[i][pick[i]])
                .collect();
            if crossings(&ways[j][1], &laid) < crossings(&ways[j][0], &laid) {
                pick[j] = 1;
            }
        }
        for _ in 0..3 {
            let mut changed = false;
            for j in 0..runs.len() {
                let others: Vec<&Vec<DVec2>> = (0..runs.len())
                    .filter(|&i| i != j && side_of(i) == side_of(j))
                    .map(|i| &ways[i][pick[i]])
                    .collect();
                let now = crossings(&ways[j][pick[j]], &others);
                if crossings(&ways[j][1 - pick[j]], &others) < now {
                    pick[j] = 1 - pick[j];
                    changed = true;
                }
            }
            if !changed {
                break;
            }
        }
        for (j, run) in runs.iter().enumerate() {
            let ri = run.room;
            let ti = run.terminal;
            let t = d.rooms[ri].terminals[ti].clone();
            let supply = d.rooms[ri].role == Role::Supply;
            let pts = ways[j][pick[j]].clone();
            let length = path_length(&pts) + 2.0 * 0.3;
            let flow = t.flow / t.ducts as f64;
            let (v, rpm) = gp_friction(flow);
            let bends = pts.len().saturating_sub(2) as u32 + 2;
            let dyn_p = 1.2 * v * v / 2.0;
            // the plate valve's box PKS and the valve fully open carry
            // the terminal's whole air
            let neck = if t.ducts >= 2 { 125.0 } else { 100.0 };
            let valve = crate::airvalves::of_neck(supply, neck).map_or(0.0, |a| a.dp_open(t.flow));
            let dp = rpm * length
                + o.zeta_bend * bends as f64 * dyn_p
                + curve(&PKS_LOSS, t.flow)
                + valve;
            d.branches.push(Branch {
                room: ri,
                terminal: ti,
                supply,
                path: pts,
                length,
                flow,
                velocity: v,
                bends,
                dp,
                throttle: 0.0,
            });
        }
        // runs crossing in the floor: GP can't step over another there
        for supply in [true, false] {
            let z_side = if supply { d.z } else { d.z_extract };
            if z_side > 0.5 {
                continue;
            }
            let mut n = 0;
            let bs: Vec<&Branch> = d.branches.iter().filter(|b| b.supply == supply).collect();
            for (i, b) in bs.iter().enumerate() {
                n += crossings_proper(&b.path, &bs[..i]);
            }
            if n > 0 {
                d.warnings.push(format!(
                    "{n} križovaní hadíc GP v podlahe ({}): v podlahe sa hadica nemôže preložiť cez inú, upraviť trasy ručne alebo viesť nad stropom.",
                    if supply { "prívod" } else { "odvod" }
                ));
            }
        }
        for supply in [true, false] {
            let worst = d
                .branches
                .iter()
                .filter(|b| b.supply == supply)
                .map(|b| b.dp)
                .fold(0.0, f64::max);
            for b in d.branches.iter_mut().filter(|b| b.supply == supply) {
                b.throttle = worst - b.dp;
            }
            // the mains as drawn by `apply`: unit to its box (along, then
            // up or down) and through the outer wall, Spiro of the
            // unit's spigot; each fan pushes through both of its side's
            // mains (supply: outdoor air + supply, extract: extract + exhaust)
            let main_q = d.flow;
            let u = d.unit.map(|i| &cat.units[i]);
            let dm = u.map_or(0.16, |u| u.spigot / 1000.0);
            let uh = u.map_or(z, |u| if u.on_ceiling() { z } else { u.size[2] + 0.15 });
            let (vm, rpm) = friction(main_q, dm, 1.5e-4);
            let main_len = match d.unit_at {
                Some((at, _)) => {
                    // square in plan: through the door when past it
                    let mut stops = vec![at];
                    stops.extend(d.main_via.iter().copied());
                    stops.push(d.boxes[if supply { 0 } else { 1 }].0);
                    let to_box = stops
                        .windows(2)
                        .map(|w| (w[1] - w[0]).abs().element_sum())
                        .sum::<f64>()
                        + (uh - if supply { z } else { d.z_extract }).abs();
                    let out = match d.through_roof {
                        Some(top) => top - uh,
                        None => d.outside.first().map_or(0.5, |o| at.distance(*o)),
                    };
                    to_box + out
                }
                None => 3.0,
            };
            // ζ: two bends on the way to the box, one through the wall:
            // Spiro bends of the spigot, as REMAK's calculator gives them
            let zeta_main =
                crate::ductlosses::bend(crate::ductlosses::BendKind::Spiro, dm * 1000.0, 1.0, 90.0);
            let mut main = rpm * main_len + zeta_main * 3.0 * 1.2 * vm * vm / 2.0;
            // through the wall: the rain louvre PZ, intake or exhaust
            if d.through_roof.is_none() {
                main += curve(if supply { &PZ_INTAKE } else { &PZ_EXHAUST }, main_q);
            }
            d.main_velocity = vm;
            d.main_length[if supply { 0 } else { 1 }] = main_len;
            if supply {
                d.dp_supply = worst + main;
            } else {
                d.dp_extract = worst + main;
            }
        }
        heat_supply(&mut d, ho, o);
        humidify(&mut d, model, ho, o);
        if let Some(u) = d.unit.map(|i| &cat.units[i]) {
            let worst = d.dp_supply.max(d.dp_extract);
            d.duty = u.duty(d.flow, worst);
            // no maker named in what the check says (George 2026-12-15:
            // the outputs serve public procurement too)
            match d.duty {
                Some(duty) if duty.ok() => d.warnings.push(format!(
                    "Jednotka podľa krivky ventilátora výrobcu: pri {:.0} m³/h má tlakovú rezervu {:.0} Pa, rozvody potrebujú {:.0} Pa (prívod {:.0}, odvod {:.0}): vyhovuje, zostáva {:.0} Pa na straty vývodov rozdeľovačov a tlmičov.",
                    duty.flow, duty.reserve, duty.need, d.dp_supply, d.dp_extract, duty.reserve - duty.need
                )),
                Some(duty) => d.warnings.push(format!(
                    "Jednotka podľa krivky ventilátora výrobcu: pri {:.0} m³/h má tlakovú rezervu len {:.0} Pa, rozvody potrebujú {:.0} Pa (prívod {:.0}, odvod {:.0}): NEVYHOVUJE, zvoliť väčšiu jednotku alebo znížiť straty.",
                    duty.flow, duty.reserve, duty.need, d.dp_supply, d.dp_extract
                )),
                None if d.flow <= u.q_max && worst <= UNIT_PRESSURE_PA => d.warnings.push(format!(
                    "Jednotka dáva {:.0} m³/h pri {:.0} Pa (technický list): pri {:.0} m³/h má rezervu aspoň {:.0} Pa na straty vývodov rozdeľovačov a tlmičov. Krivku ventilátora tejto jednotky program nemá.",
                    u.q_max, UNIT_PRESSURE_PA, d.flow, UNIT_PRESSURE_PA - worst
                )),
                None => d.warnings.push(format!(
                    "Jednotka: {:.0} m³/h a {:.0} Pa sú mimo bodu technického listu {:.0} m³/h pri {:.0} Pa a krivku ventilátora program nemá: overiť podľa krivky výrobcu.",
                    d.flow, worst, u.q_max, UNIT_PRESSURE_PA
                )),
            }
        }
        d.warnings.push(
            format!("Tlakové straty: ohybné potrubie Ø90/75 podľa grafu výrobcu (dĺžku graf neuvádza, berie sa na 1 m), prechodová komora a protidažďová žalúzia podľa grafov výrobcu, ohyby ohybného potrubia ζ {} na ohyb (predpoklad: výrobca hodnotu neudáva), hlavné rozvody Spiro trením (Darcy-Weisbach, λ podľa Swameeho-Jaina) Ø{:.0} (prívodná strana {} m, odvodná {} m, {} m/s) a tromi oblúkmi R = D, ζ {} podľa výpočtovej pomôcky výrobcu VZT. Straty tanierových ventilov, odbočiek a tlmičov katalóg výrobcu rozvodov neudáva: doplniť od výrobcu.",
                comma(o.zeta_bend),
                d.unit.map_or(160.0, |i| cat.units[i].spigot),
                comma(d.main_length[0]),
                comma(d.main_length[1]),
                comma(d.main_velocity),
                format!("{:.3}", crate::ductlosses::bend(crate::ductlosses::BendKind::Spiro, d.unit.map_or(160.0, |i| cat.units[i].spigot), 1.0, 90.0)).replace('.', ",")),
        );
    }

    // the transfer: under the doors of the rooms air is blown into (it
    // leaves them) and of the rooms it is taken from (it comes in); a
    // door both sides use carries the larger flow
    let mut by_door: Vec<(ElementId, f64, f64)> = vec![];
    for (i, r) in d.rooms.iter().enumerate() {
        if !matches!(r.role, Role::Supply | Role::Extract) {
            continue;
        }
        let mine: Vec<&Door> = ds
            .iter()
            .filter(|x| {
                !x.open
                    && !x.partition
                    && x.a.is_some()
                    && x.b.is_some()
                    && (x.a == Some(i) || x.b == Some(i))
            })
            .collect();
        if mine.is_empty() {
            continue;
        }
        let share = r.design / mine.len() as f64;
        for dr in mine {
            match by_door.iter_mut().find(|x| x.0 == dr.id) {
                Some(x) => x.1 = x.1.max(share),
                None => by_door.push((dr.id, share, dr.width)),
            }
        }
    }
    for (door, flow, width) in by_door {
        let gap = flow / 3600.0 / o.transfer_v / width.max(0.6) * 1000.0;
        d.transfers.push(Transfer {
            door,
            flow: flow.round(),
            gap_mm: gap.ceil(),
        });
    }

    // room units in the outer walls of the rooms marked so
    let mut design_of: Vec<(usize, f64)> = vec![];
    if let Some(ru) = cat.room_units.get(o.room_unit) {
        for (i, r) in d.rooms.iter().enumerate() {
            if r.role != Role::Decentral {
                continue;
            }
            // reversing units work in pairs in counter-cycle (DIBt
            // Z-51.3-399 for VENTO Expert A50-1): an even number, a pair
            // moving 2 × q_hr with heat recovery
            let count = ((r.need / ru.q_hr / 2.0).ceil().max(1.0) * 2.0) as usize;
            let edges = outer_edges(model, &geo, i);
            let Some(&(a, b, thick, wall_id)) = edges
                .iter()
                .max_by(|x, y| x.0.distance(x.1).total_cmp(&y.0.distance(y.1)))
            else {
                d.warnings.push(format!(
                    "{} {}: nemá obvodovú stenu, decentrálnu jednotku nie je kam osadiť.",
                    r.number, r.name
                ));
                continue;
            };
            if thick < ru.wall_min - 1e-6 || thick > ru.wall_max + 1e-6 {
                d.warnings.push(format!(
                    "{} {}: stena {:.0} mm je mimo rozsahu puzdra {} ({:.0}–{:.0} mm): treba predĺženie.",
                    r.number,
                    r.name,
                    thick * 1000.0,
                    ru.name,
                    ru.wall_min * 1000.0,
                    ru.wall_max * 1000.0
                ));
            }
            // Blauberg manual p. 8: the hole's axis 300 mm below the
            // ceiling at least
            let axis = o.room_unit_at + ru.hole / 2.0;
            if geo[i].height - axis < ROOM_UNIT_CLEAR - 1e-6 {
                d.warnings.push(format!(
                    "{} {}: os otvoru jednotky vo výške {:.2} m je bližšie ako 0,30 m pod stropom ({:.2} m): znížiť osadenie (montážny návod výrobcu jednotky).",
                    r.number, r.name, axis, geo[i].height
                ));
            }
            let n = outward(&geo[i].outline, a, b);
            let windows = window_spans(model, level, a, b);
            let len = a.distance(b);
            let places: Vec<(DVec2, f64)> = spread(len, &windows, count)
                .into_iter()
                .map(|t| (a + (b - a) / len * t, turn_to(n)))
                .collect();
            design_of.push((i, count as f64 * ru.q_hr));
            d.room_units.push(RoomUnits {
                room: i,
                places,
                wall: thick,
                wall_id,
            });
        }
    }
    // what the room units give with heat recovery (a pair 2 × q_hr)
    for (i, q) in design_of {
        d.rooms[i].design = q;
    }
    // noise in the protected rooms: the ventilation runs at night too,
    // so the night limit governs
    let ru = cat.room_units.get(o.room_unit);
    let unit = d.unit.map(|i| &cat.units[i]);
    for (i, r) in d.rooms.iter().enumerate() {
        let Some(c) = noise_category(geo[i].kind) else {
            continue;
        };
        let limits = if c == 'A' { NOISE_A } else { NOISE_B };
        let (level, note) = match r.role {
            Role::Decentral => match ru.and_then(|u| u.noise) {
                Some(l) => (
                    Some(l),
                    "údaj výrobcu pri najvyššom výkone".to_string(),
                ),
                None => (None, "chýba hladina hluku jednotky od výrobcu".to_string()),
            },
            Role::Supply | Role::Extract => match unit.and_then(|u| u.lw) {
                Some(_) => (None, "akustický výpočet rozvodu: doplniť útlm tlmiča a ventilu z katalógu".to_string()),
                None => (
                    None,
                    "technický list jednotky udáva len akustický výkon do okolia; Lw do potrubia, útlm tlmiča a ventilu chýba (návrhový program výrobcu)".to_string(),
                ),
            },
            _ => continue,
        };
        d.noise.push(Noise {
            room: i,
            category: c,
            limits,
            level,
            ok: level.map(|l| l <= limits[2] + 1e-9),
            note,
        });
    }
    if d.flow > 0.0 {
        d.warnings.push(
            "Rozvod podľa katalógu prvkov výrobcu: ohybné potrubie Ø90/75 (najviac 50 m³/h na trasu) sa napája spojovacou sadou na tvarovky DN100: na rozdeľovači odbočky 90° z hrdla jednotky na Ø100, v miestnosti tanierový ventil Ø100. Strata ohybného potrubia podľa grafu výrobcu (berie sa na 1 m).".into(),
        );
    }
    d.warnings.push(if residential {
        "Bytová budova: 0,5 1/h podľa STN EN 12831-1 tab. B.7, odvod kuchyňa 100, kúpeľňa 90, WC 50 m³/h (zaužívané hodnoty, vyhláška 259/2008 ich pre byty neuvádza).".into()
    } else {
        "Nebytová budova: najmenšia výmena vzduchu podľa vyhlášky 259/2008 Z. z., príl. 2, tab. 4 (chodby, schodiská 2, kúpeľne 10, WC 5, sklady a šatne 10 1/h; dolná hranica rozsahu).".into()
    });
    d
}

/// Blauberg VENTO Expert A50-1 W V.3 user's manual, p. 8 (figure of
/// the core hole): the hole's axis at least 300 mm from the side wall,
/// from the window opening and from the ceiling.
pub const ROOM_UNIT_CLEAR: f64 = 0.3;

/// `count` points along a wall `len` long, as distances from its start,
/// on the stretches clear of its windows and corners (axis at least
/// [`ROOM_UNIT_CLEAR`] from them), as far apart from each other as those
/// stretches allow: the units of a reversing pair supply and extract by
/// turns, so they stand apart (half a spacing kept to the wall's ends,
/// so a wall without windows has them evenly). No two at one place; a
/// wall with no clear stretch spreads them over its length.
fn spread(len: f64, windows: &[(f64, f64)], count: usize) -> Vec<f64> {
    let free = free_stretches(len, windows);
    let total: f64 = free.iter().map(|(s, e)| e - s).sum();
    if total <= 1e-6 || count == 0 {
        return (0..count)
            .map(|k| len * (k as f64 + 1.0) / (count as f64 + 1.0))
            .collect();
    }
    // the first free point at or past `x`
    let next = |x: f64| -> Option<f64> {
        free.iter()
            .find(|(_, e)| *e >= x - 1e-9)
            .map(|(s, _)| s.max(x))
    };
    // the points `d` apart at least, from the start, if they fit
    let fit = |d: f64| -> Option<Vec<f64>> {
        let mut out = vec![];
        let mut x = d / 2.0;
        for _ in 0..count {
            let at = next(x)?;
            out.push(at);
            x = at + d;
        }
        (len - out.last()? >= d / 2.0 - 1e-9).then_some(out)
    };
    let (mut lo, mut hi) = (0.0, len);
    let mut best = fit(0.0);
    for _ in 0..40 {
        let mid = (lo + hi) / 2.0;
        match fit(mid) {
            Some(p) => {
                best = Some(p);
                lo = mid;
            }
            None => hi = mid,
        }
    }
    best.unwrap_or_default()
}

/// The stretches of a wall `len` long where a room unit's axis may stand,
/// as distances from its start: [`ROOM_UNIT_CLEAR`] from its ends (the
/// side walls) and from each of its windows.
fn free_stretches(len: f64, windows: &[(f64, f64)]) -> Vec<(f64, f64)> {
    let c = ROOM_UNIT_CLEAR;
    let mut free = vec![(c.min(len / 2.0), (len - c).max(len / 2.0))];
    for (p, q) in windows {
        let (p, q) = (p - c, q + c);
        free = free
            .into_iter()
            .flat_map(|(s, e)| {
                if q <= s || p >= e {
                    vec![(s, e)]
                } else {
                    [(s, p.min(e)), (q.max(s), e)]
                        .into_iter()
                        .filter(|(s, e)| e - s > 1e-6)
                        .collect()
                }
            })
            .collect();
    }
    free
}

/// The windows along the edge `a`–`b`, as distances from `a`.
fn window_spans(model: &Model, level: ElementId, a: DVec2, b: DVec2) -> Vec<(f64, f64)> {
    let len = a.distance(b);
    let dir = (b - a) / len.max(1e-9);
    let mut out = vec![];
    for e in model.iter() {
        let ElementKind::Opening(o) = &e.kind else {
            continue;
        };
        // doors and windows: not the holes (the units' own sleeves among
        // them), nor a door high up
        if o.kind == OpeningKind::Hole || o.kind == OpeningKind::Door && o.sill > 0.5 {
            continue;
        }
        let Some(ElementKind::Wall(w)) = model.get(o.host).map(|h| &h.kind) else {
            continue;
        };
        // this storey's only (the walls above stand on the same lines)
        if w.level != level {
            continue;
        }
        let along = (w.end - w.start).normalize_or_zero();
        let p = w.start + along * o.offset;
        let q = w.start + along * (o.offset + o.width);
        // on this edge: near its line
        let off = |x: DVec2| (x - a).perp_dot(dir).abs();
        if off(p) > w.thickness + 0.05 || off(q) > w.thickness + 0.05 {
            continue;
        }
        let (s, t) = ((p - a).dot(dir), (q - a).dot(dir));
        let (s, t) = (s.min(t), s.max(t));
        if t > 0.0 && s < len {
            out.push((s, t));
        }
    }
    out
}

// ---------------------------------------------------------------- model

/// A core hole through `wall` round a duct crossing it at `p`, its
/// middle `z` above the level, `size` square.
fn hole(model: &Model, wall: ElementId, p: DVec2, z: f64, size: f64) -> Option<Element> {
    let Some(ElementKind::Wall(w)) = model.get(wall).map(|e| &e.kind) else {
        return None;
    };
    let along = (w.end - w.start).normalize_or_zero();
    let t = (p - w.start).dot(along);
    let len = w.start.distance(w.end);
    if t < size / 2.0 || t > len - size / 2.0 {
        return None;
    }
    Some(Element::new(
        format!("{TAG} – prestup"),
        ElementKind::Opening(creabim_core::Opening {
            niche_depth: None,
            host: wall,
            kind: OpeningKind::Hole,
            offset: t - size / 2.0,
            sill: (z - size / 2.0 - w.base_offset).max(0.0),
            width: size,
            height: size,
            material: None,
            frame: Default::default(),
            flip_hand: false,
            flip_facing: false,
            no_outer_sill: false,
            no_inner_sill: false,
            threshold: false,
            threshold_material: None,
            penetration: None,
            setback: None,
            reveal: None,
            division: None,
            door: None,
            texts: None,
            performance: None,
        }),
    ))
}

/// The outer diameter of a GP hose, m (Ø90/75).
const GP_OUTER: f64 = 0.09;

/// Where a duct laid on the vapour barrier of the ceiling over storey
/// `level` rests, m above the level: the ceiling's underside and its
/// layers under the lowest insulation layer of its build-up. The ceiling
/// over `over` (a room's outline) when it has one, else any of the
/// storey's; None without a build-up with insulation.
fn ceiling_bed(model: &Model, level: ElementId, over: Option<Vec<DVec2>>) -> Option<f64> {
    use creabim_core::assembly::LayerFunction;
    let beds: Vec<(f64, Option<Vec<DVec2>>)> = model
        .iter()
        .filter_map(|e| {
            let ElementKind::Ceiling(c) = &e.kind else {
                return None;
            };
            if c.level != level {
                return None;
            }
            let ElementKind::Assembly(a) = &model.get(c.assembly?)?.kind else {
                return None;
            };
            // layers from the top: the lowest insulation, and all under it
            let k = a
                .layers
                .iter()
                .rposition(|l| l.function == LayerFunction::Insulation)?;
            let under: f64 = a.layers[k + 1..].iter().map(|l| l.thickness).sum();
            Some((c.height + under, c.outline(model)))
        })
        .collect();
    let centre = over
        .as_ref()
        .map(|o| o.iter().fold(DVec2::ZERO, |s, p| s + *p) / o.len().max(1) as f64);
    beds.iter()
        .find(|(_, o)| match (o, centre) {
            (Some(o), Some(c)) => creabim_core::polygon::contains(o, c),
            _ => false,
        })
        .or(beds.first())
        .map(|b| b.0)
}

/// The collars sealing a duct to a vapour barrier: catalogue key and the
/// outer diameters it takes, mm (the maker's SK technical sheet).
const COLLARS: [(&str, f64, f64); 6] = [
    ("manzeta50", 50.0, 70.0),
    ("manzeta75", 75.0, 90.0),
    ("manzeta100", 100.0, 110.0),
    ("manzeta125", 125.0, 140.0),
    ("manzeta150", 150.0, 165.0),
    ("manzeta200", 200.0, 220.0),
];

/// The underside of the top storey's ceiling over plan point `at`, m
/// above the level, where it is the storey `level` and the ceiling's
/// build-up has a vapour barrier (a membrane layer); None elsewhere.
fn barrier_at(model: &Model, level: ElementId, at: DVec2) -> Option<f64> {
    use creabim_core::assembly::LayerFunction;
    if top_storey(model) != Some(level) {
        return None;
    }
    model.iter().find_map(|e| {
        let ElementKind::Ceiling(c) = &e.kind else {
            return None;
        };
        if c.level != level {
            return None;
        }
        let ElementKind::Assembly(a) = &model.get(c.assembly?)?.kind else {
            return None;
        };
        if !a
            .layers
            .iter()
            .any(|l| l.function == LayerFunction::Membrane)
        {
            return None;
        }
        creabim_core::polygon::contains(&c.outline(model)?, at).then_some(c.height)
    })
}

/// The insulation of the ducts over the ceiling under the cold attic,
/// mm: the catalogue's mineral wool mat with aluminium foil, 30 mm
/// (ATREA R336030, ISOVER ML 3, λD 0,044 W/(m·K) at 50 °C, technical
/// sheet 1. 10. 2026), the same as on the outdoor and exhaust ducts.
pub const ATTIC_INSULATION_MM: f64 = 30.0;

fn gp_duct(level: ElementId, system: &str, a: DVec2, b: DVec2, z: f64) -> Pipe {
    Pipe {
        level,
        system: system.into(),
        start: a.extend(z),
        end: b.extend(z),
        pipe_type: "GP".into(),
        nominal_mm: 75.0,
        outer_mm: 90.0,
        inner_mm: 75.0,
        height_mm: None,
        insulation_mm: 0.0,
        insulation_set: false,
        mark: None,
        marks: Vec::new(),
        turn45: None,
        fits: vec![],
    }
}

fn spiro(level: ElementId, system: &str, a: DVec3, b: DVec3, insulation: f64, dn: f64) -> Pipe {
    Pipe {
        level,
        system: system.into(),
        start: a,
        end: b,
        pipe_type: "VZK".into(),
        nominal_mm: dn,
        outer_mm: dn + 1.0,
        inner_mm: dn,
        height_mm: None,
        insulation_mm: insulation,
        insulation_set: true,
        mark: None,
        marks: Vec::new(),
        turn45: None,
        fits: vec![],
    }
}

/// The objects a design places, for their types to be added first.
pub fn objects(d: &Design, o: &Opts) -> Vec<CatalogueObject> {
    let cat = catalogue();
    let mut out = vec![];
    if let (Some(u), Some(_)) = (d.unit.map(|i| &cat.units[i]), d.unit_at) {
        let [w, dd, h] = u.size;
        let mut c = cat_objects::hrv_unit(
            &format!("{UNIT_KEY}{}", u.code),
            &u.name,
            w,
            dd,
            h,
            u.on_ceiling(),
            u.drain_dn,
        );
        // its fans and controls at 230 V on their own circuit (the
        // maker's sheet: 16 A char. C); its power where the sheet gives it
        c.object.supply = Some(creabim_core::objects::Supply {
            power_w: u.power_max_w,
            three_phase: false,
            own_circuit: true,
            gas_kw: None,
        });
        out.push(c);
        if let Some(h) = d
            .humid
            .as_ref()
            .and_then(|h| crate::humidifier::by_code(h.code))
        {
            let [w, hh, dd] = h.size;
            out.push(cat_objects::steam_humidifier(
                &format!("{HUMID_KEY}{}", h.code),
                &h.generic(),
                (w, hh, dd),
                h.power_w,
                h.phases == 3,
            ));
        }
        let b = box_item(d);
        if let Some(b) = b {
            out.push(cat_objects::duct_box(
                &format!("{BOX_KEY}{}", b.code),
                &b.name,
                0.6,
                0.25,
                0.12,
            ));
        }
    }
    if let Some(ru) = cat.room_units.get(o.room_unit) {
        for r in &d.room_units {
            let mut c = cat_objects::room_hrv(
                &format!("{ROOM_UNIT_KEY}{}", ru.code),
                &ru.name,
                ru.hole,
                r.wall,
                o.room_unit_at,
            );
            // fed at 230 V from a lighting or socket circuit (no own
            // circuit), its power input from the maker's sheet
            if let Some(w) = ru.power_w {
                c.object.supply = Some(creabim_core::objects::Supply::single(w, false));
            }
            out.push(c);
        }
    }
    out.dedup_by(|a, b| a.key == b.key);
    out
}

/// The electric supply a ventilation device of catalogue key `key` takes
/// (George 2026-12-17: every device with several connections, in ELI too):
/// a room unit's power from its sheet on an ordinary circuit; a central
/// unit and a humidifier on their own, with their power where known.
pub fn supply_of_key(key: &str) -> Option<creabim_core::objects::Supply> {
    use creabim_core::objects::Supply;
    let cat = catalogue();
    if let Some(code) = key.strip_prefix(ROOM_UNIT_KEY) {
        let w = cat.room_units.iter().find(|u| u.code == code)?.power_w?;
        return Some(Supply::single(w, false));
    }
    if let Some(code) = key.strip_prefix(UNIT_KEY) {
        let u = cat.units.iter().find(|u| u.code == code)?;
        return Some(Supply {
            power_w: u.power_max_w,
            three_phase: false,
            own_circuit: true,
            gas_kw: None,
        });
    }
    if let Some(code) = key.strip_prefix(HUMID_KEY) {
        let h = crate::humidifier::by_code(code)?;
        return Some(Supply {
            power_w: Some(h.power_w),
            three_phase: h.phases == 3,
            own_circuit: true,
            gas_kw: None,
        });
    }
    None
}

/// Ventilation devices placed before they had an electric supply (a
/// project drawn with an older version): their types get it, as the
/// design places them now. None when there is nothing to mend.
pub fn mend_supplies(model: &Model) -> Option<Transaction> {
    use creabim_core::{ElementType, TypeParams};
    let mut tx = Transaction::new("Napájanie zariadení VZT");
    for e in model.iter() {
        let ElementKind::ElementType(ElementType {
            params: TypeParams::Object(t),
            ..
        }) = &e.kind
        else {
            continue;
        };
        if t.supply.is_some() {
            continue;
        }
        let Some(s) = t.catalogue.as_deref().and_then(supply_of_key) else {
            continue;
        };
        let mut after = e.clone();
        if let ElementKind::ElementType(ElementType {
            params: TypeParams::Object(t),
            ..
        }) = &mut after.kind
        {
            t.supply = Some(s);
        }
        tx = tx.replace(e.clone(), after);
    }
    (!tx.ops.is_empty()).then_some(tx)
}

/// The distribution box the most ducts on one side fit.
fn box_item(d: &Design) -> Option<&'static Item> {
    let cat = catalogue();
    let most = [true, false]
        .iter()
        .map(|s| d.branches.iter().filter(|b| b.supply == *s).count() as u32)
        .max()
        .unwrap_or(0);
    let mut boxes: Vec<&Item> = cat.items.iter().filter(|i| i.outlets > 0).collect();
    boxes.sort_by_key(|i| i.outlets);
    boxes
        .iter()
        .find(|i| i.outlets >= most)
        .or(boxes.last())
        .copied()
}

/// What the design places: the elements it put before (by their name)
/// are removed. The objects' types must be in the model already
/// ([`objects`]).
pub fn apply(model: &Model, d: &Design, o: &Opts) -> Transaction {
    let cat = catalogue();
    let mut tx = Transaction::new("Návrh rekuperácie");
    let old: Vec<ElementId> = model
        .iter()
        .filter(|e| e.name.starts_with(TAG))
        .map(|e| e.id)
        .collect();
    tx = tx.remove_all_cascade(model, &old);
    let Some(level) = d.level else {
        return tx;
    };
    // over the top storey's ceiling is the unheated attic: the ducts laid
    // there are wrapped like the outdoor ones (George 2026-12-15: "tam
    // treba navrhnúť izolované hadice")
    let attic = d.attic_wrap && Some(level) == top_storey(model);
    let attic_insulation = |z: f64| {
        if attic && z > 0.5 {
            ATTIC_INSULATION_MM
        } else {
            0.0
        }
    };
    let type_for = |key: &str| creabim_core::objects::type_for_key(model, key);
    let place = |key: &str, name: &str, at: DVec2, rot: f64| -> Option<Element> {
        let t = type_for(key)?;
        let mut e = creabim_core::objects::instance(t, name, level, at, rot);
        if let (ElementKind::Object(ob), Some(ty)) =
            (&mut e.kind, creabim_core::objects::type_of_id(model, t))
        {
            ob.offset = ty.offset;
        }
        Some(e)
    };
    let z = d.z;
    if let (Some(u), Some((at, rot))) = (d.unit.map(|i| &cat.units[i]), d.unit_at) {
        if let Some(e) = place(
            &format!("{UNIT_KEY}{}", u.code),
            &format!("{TAG} – {}", u.name),
            at,
            rot,
        ) {
            tx = tx.insert(e);
        }
        // the humidifier on the wall beside it, the maker's 280 mm
        // between them (P17-01)
        if let Some(h) = d
            .humid
            .as_ref()
            .and_then(|h| crate::humidifier::by_code(h.code))
        {
            let along = DVec2::from_angle(rot.to_radians());
            let side = u.size[0] / 2.0 + 0.28 + h.size[0] / 2.0;
            if let Some(e) = place(
                &format!("{HUMID_KEY}{}", h.code),
                &format!("{TAG} – {}", h.generic()),
                at + along * side,
                rot,
            ) {
                tx = tx.insert(e);
            }
        }
        // the manifolds: a Spiro of the unit's spigot along the wall, the
        // GP runs branching off it (OBJ-T) where they end, so every run is
        // one joined route from the unit to its valve
        let mut near = [d.boxes[0].0, d.boxes[1].0];
        for (k, sys) in [(0usize, "VZP"), (1, "VZO")] {
            let along = if d.box_along.length() > 0.5 {
                d.box_along
            } else {
                DVec2::X
            };
            let mut ends: Vec<DVec2> = d
                .branches
                .iter()
                .filter(|b| b.supply == (k == 0))
                .filter_map(|b| b.path.last().copied())
                .collect();
            if ends.is_empty() {
                continue;
            }
            ends.sort_by(|p, q| p.dot(along).total_cmp(&q.dot(along)));
            ends.dedup_by(|p, q| p.distance(*q) < 0.02);
            let first = ends[0] - along * 0.15;
            let last = ends[ends.len() - 1] + along * 0.15;
            near[k] = if first.distance(at) <= last.distance(at) {
                first
            } else {
                last
            };
            let mut line = vec![first];
            line.extend(ends.iter().copied());
            line.push(last);
            for w in line.windows(2) {
                tx = tx.insert(Element::new(
                    format!("{TAG} – {sys} rozdeľovač"),
                    ElementKind::Pipe(spiro(
                        level,
                        sys,
                        w[0].extend(if k == 0 { z } else { d.z_extract }),
                        w[1].extend(if k == 0 { z } else { d.z_extract }),
                        attic_insulation(if k == 0 { z } else { d.z_extract }),
                        u.spigot,
                    )),
                ));
            }
        }
        // mains: unit to the manifolds (with a silencer), outdoor air and
        // exhaust
        let uh = if u.on_ceiling() { z } else { u.size[2] + 0.15 };
        let n = DVec2::from_angle((rot + 90.0).to_radians());
        let out = d.outside.first().copied().unwrap_or(at + n * 0.5);
        for (sys, to, sil) in [
            ("VZP", Some(near[0]), true),
            ("VZO", Some(near[1]), true),
            ("VZC", None, false),
            ("VZE", None, false),
        ] {
            let (a, b, ins) = match to {
                Some(p) => (
                    at.extend(uh),
                    p.extend(if sys == "VZP" { z } else { d.z_extract }),
                    0.0,
                ),
                None if d.through_roof.is_some() => {
                    // apart, so the intake doesn't draw in the exhaust
                    let side = if sys == "VZC" { -0.3 } else { 0.3 };
                    let s = at + n.perp() * side;
                    // 0.5 m over the roof where one is modelled over it
                    let elev = model.level(level).map_or(0.0, |l| l.elevation);
                    let top = crate::extractfans::roof_top(model, s)
                        .map(|z| z - elev + 0.5)
                        .or(d.through_roof)
                        .unwrap_or(3.0);
                    (s.extend(uh), s.extend(top), 30.0)
                }
                None => {
                    let side = if sys == "VZC" { -0.2 } else { 0.2 };
                    let s = at + n.perp() * side;
                    // its core hole through the outer wall (Ø160 with
                    // 30 mm of insulation: 250 mm)
                    if let Some(h) = d
                        .unit_wall
                        .and_then(|w| hole(model, w, s, uh, u.spigot / 1000.0 + 0.09))
                    {
                        tx = tx.insert(h);
                    }
                    (s.extend(uh), (out + n.perp() * side).extend(uh), 30.0)
                }
            };
            // at the unit's height, square in plan (through the door when
            // the manifolds are past it), then down to the manifold
            let mut plan = vec![a.truncate()];
            if to.is_some() {
                for &v in &d.main_via {
                    if let Some(c) = ell_from(&plan, v, None) {
                        plan.push(c);
                    }
                    plan.push(v);
                }
            }
            if let Some(c) = ell_from(&plan, b.truncate(), None) {
                plan.push(c);
            }
            plan.push(b.truncate());
            plan.dedup_by(|p, q| p.distance(*q) < 0.01);
            let plan = straighten(plan);
            let mut pid = None;
            let mut last_id = None;
            for w in plan.windows(2) {
                let pe = Element::new(
                    format!("{TAG} – {sys}"),
                    ElementKind::Pipe(spiro(
                        level,
                        sys,
                        w[0].extend(a.z),
                        w[1].extend(a.z),
                        ins,
                        u.spigot,
                    )),
                );
                pid.get_or_insert(pe.id);
                last_id = Some(pe.id);
                tx = tx.insert(pe);
            }
            let end = plan.last().copied().unwrap_or(b.truncate()).extend(a.z);
            if (end.z - b.z).abs() > 0.01 {
                let pe = Element::new(
                    format!("{TAG} – {sys}"),
                    // the drop to a manifold over the ceiling: into the attic
                    ElementKind::Pipe(spiro(
                        level,
                        sys,
                        end,
                        b,
                        ins.max(attic_insulation(b.z)),
                        u.spigot,
                    )),
                );
                pid.get_or_insert(pe.id);
                last_id = Some(pe.id);
                tx = tx.insert(pe);
            }
            let Some(pid) = pid else { continue };
            // through the roof: its head on top (ATREA VHO exhaust head,
            // RH rain cap over the intake) and the roof passage VILPE
            if to.is_none() && d.through_roof.is_some() {
                if let Some(top) = last_id {
                    tx = tx.insert(Element::new(
                        format!("{TAG} – strešná hlavica {sys}"),
                        ElementKind::Valve(Valve::new(top, 1.0, "vyfukVzt")),
                    ));
                }
            }
            if sil {
                tx = tx.insert(Element::new(
                    format!("{TAG} – tlmič {sys}"),
                    ElementKind::Valve(Valve::new(pid, 0.5, "tlmic")),
                ));
            }
        }
    }
    // flexible ducts and their plate valves; above the ceiling one that
    // would cross a run laid before steps over it, 0.1 m higher (GP Ø90),
    // in the floor a crossing is warned of (George 2026-11-27: "aby sa
    // nekrížili v 3D")
    let mut laid: Vec<(DVec2, DVec2, bool)> = vec![];
    let crosses = |a: DVec2, b: DVec2, c: DVec2, e: DVec2| {
        let cr = |o: DVec2, p: DVec2, q: DVec2| (p - o).perp_dot(q - o);
        cr(a, b, c) * cr(a, b, e) < -1e-9 && cr(c, e, a) * cr(c, e, b) < -1e-9
    };
    for (bi, b) in d.branches.iter().enumerate() {
        let r = &d.rooms[b.room];
        let t = &r.terminals[b.terminal];
        let sys = if b.supply { "VZP" } else { "VZO" };
        let base = if b.supply { z } else { d.z_extract };
        let above = base > 0.5;
        let mut first = None;
        let n = b.path.len();
        let mut lifted_before = false;
        for (i, w) in b.path.windows(2).enumerate() {
            // the last piece, into the manifold, meets the others there
            let over = i + 2 < n
                && laid
                    .iter()
                    .any(|(c, e, s)| *s == b.supply && crosses(w[0], w[1], *c, *e));
            let lift = over && above;
            let zz = if lift { base + 0.1 } else { base };
            let mut duct = gp_duct(level, sys, w[1], w[0], zz);
            duct.start.z = zz;
            duct.end.z = zz;
            duct.insulation_mm = attic_insulation(base);
            duct.insulation_set = duct.insulation_mm > 0.0;
            let e = Element::new(
                format!("{TAG} – {sys} {}", r.number),
                ElementKind::Pipe(duct),
            );
            if first.is_none() {
                first = Some(e.id);
            }
            tx = tx.insert(e);
            // up at its start, unless the piece before was up too
            if lift != lifted_before {
                let mut up = gp_duct(level, sys, w[0], w[0], base);
                up.end.z = base + 0.1;
                up.insulation_mm = attic_insulation(base);
                up.insulation_set = up.insulation_mm > 0.0;
                tx = tx.insert(Element::new(
                    format!("{TAG} – {sys} {}", r.number),
                    ElementKind::Pipe(up),
                ));
            }
            lifted_before = lift;
        }
        laid.extend(b.path.windows(2).map(|w| (w[0], w[1], b.supply)));
        // the valve once a terminal, on its first duct's room end
        let lead = d.branches[..bi]
            .iter()
            .all(|x| !(x.room == b.room && x.terminal == b.terminal));
        if let (Some(pid), true) = (first, lead) {
            let mut v = Valve::new(pid, 1.0, if b.supply { "vyustP" } else { "vyustO" });
            v.flow_m3h = Some(t.flow);
            tx = tx.insert(Element::new(
                format!("{TAG} – ventil {}", r.number),
                ElementKind::Valve(v),
            ));
        }
    }
    // room units
    if let Some(ru) = cat.room_units.get(o.room_unit) {
        for r in &d.room_units {
            for (p, rot) in &r.places {
                if let Some(e) = place(
                    &format!("{ROOM_UNIT_KEY}{}", ru.code),
                    &format!("{TAG} – {} {}", ru.name, d.rooms[r.room].number),
                    *p,
                    *rot,
                ) {
                    tx = tx.insert(e);
                }
                // the core hole for its sleeve
                if let Some(h) = hole(
                    model,
                    r.wall_id,
                    *p,
                    o.room_unit_at + ru.hole / 2.0,
                    ru.hole + 0.02,
                ) {
                    tx = tx.insert(h);
                }
            }
        }
    }
    tx
}

/// A room unit's catalogue entry, if `e` is one placed.
fn room_unit_of(model: &Model, e: &Element) -> Option<&'static RoomUnit> {
    if !matches!(e.kind, ElementKind::Object(_)) {
        return None;
    }
    let key = creabim_core::objects::type_of(model, e)?
        .catalogue
        .clone()?;
    let code = key.strip_prefix(ROOM_UNIT_KEY)?;
    catalogue().room_units.iter().find(|u| u.code == code)
}

/// The inner faces of a level's outer walls, room by room: each a
/// stretch `a`–`b` of a room's outline along a wall with no room beyond
/// it, with its normal out of the building. A straight run of one
/// room's outline is one stretch (its ends are the side walls). Each
/// room's outline with its stretches.
#[allow(clippy::type_complexity)]
fn perimeter(model: &Model, level: ElementId) -> Vec<(Vec<DVec2>, Vec<(DVec2, DVec2, DVec2)>)> {
    let walls: Vec<&creabim_core::Wall> = model
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::Wall(w) if w.level == level && w.length() > 1e-6 => Some(w),
            _ => None,
        })
        .collect();
    let outlines: Vec<Vec<DVec2>> = model
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::Room(r) if r.level == level => {
                creabim_core::room::shape_of(model, r).map(|s| s.outline)
            }
            _ => None,
        })
        .filter(|o| o.len() >= 3)
        .collect();
    let mut out = vec![];
    for o in &outlines {
        let n = o.len();
        let mut edges: Vec<(DVec2, DVec2, DVec2)> = vec![];
        for k in 0..n {
            let (a, b) = (o[k], o[(k + 1) % n]);
            let len = a.distance(b);
            if len < 1e-3 {
                continue;
            }
            let nrm = outward(o, a, b);
            let mid = (a + b) / 2.0;
            // the wall whose face this edge is
            let wall = walls.iter().find(|w| {
                let d = w.direction();
                let t = (mid - w.start).dot(d);
                let off = (mid - w.start).perp_dot(d).abs();
                t > -0.01
                    && t < w.length() + 0.01
                    && (off - w.thickness / 2.0).abs() < 0.03
                    && d.perp_dot((b - a) / len).abs() < 0.02
            });
            let Some(w) = wall else {
                continue;
            };
            // no room beyond it: an outer wall
            let beyond = mid + nrm * (w.thickness + 0.3);
            if outlines
                .iter()
                .any(|x| creabim_core::polygon::contains(x, beyond))
            {
                continue;
            }
            match edges.last_mut() {
                Some(last) if last.1.distance(a) < 1e-6 && last.2.dot(nrm) > 0.9999 => last.1 = b,
                _ => edges.push((a, b, nrm)),
            }
        }
        // the outline's last stretch running on into its first
        if edges.len() > 1 {
            let (f, l) = (edges[0], edges[edges.len() - 1]);
            if l.1.distance(f.0) < 1e-6 && l.2.dot(f.2) > 0.9999 {
                edges[0].0 = l.0;
                edges.pop();
            }
        }
        if !edges.is_empty() {
            out.push((o.clone(), edges));
        }
    }
    out
}

/// A room unit where it belongs (George 2026-12-06: "aby sa vždy
/// držali obvodovej steny a boli vždy natočené v správnom smere"): on
/// the inner face of the outer wall nearest to where it was put, its
/// back to that wall, slid along the wall as far as it must to keep
/// its axis [`ROOM_UNIT_CLEAR`] from the side walls and the windows
/// (Blauberg manual p. 8). Dragged round a corner it goes onto the other
/// wall, turned to it. None when `e` is no room unit, its level has no
/// outer wall with a room inside, or it is there already.
pub fn hug(model: &Model, e: &Element) -> Option<Element> {
    room_unit_of(model, e)?;
    let ElementKind::Object(ob) = &e.kind else {
        return None;
    };
    let p = ob.position;
    let rooms = perimeter(model, ob.level);
    // the outer walls of the room it was put in (a little in front of
    // its back, so one on a wall face counts in its room); outside the
    // rooms, of them all
    let front = DVec2::new(
        ob.rotation.to_radians().sin(),
        -ob.rotation.to_radians().cos(),
    );
    let inside = |o: &Vec<DVec2>| {
        creabim_core::polygon::contains(o, p)
            || creabim_core::polygon::contains(o, p + front * 0.05)
    };
    let mine: Vec<_> = rooms.iter().filter(|(o, _)| inside(o)).collect();
    let pick: Vec<_> = if mine.is_empty() {
        rooms.iter().collect()
    } else {
        mine
    };
    let (a, b, n, t) = pick
        .into_iter()
        .flat_map(|(_, edges)| edges.iter().copied())
        .map(|(a, b, n)| {
            let len = a.distance(b);
            let t = ((p - a).dot((b - a) / len)).clamp(0.0, len);
            let at = a + (b - a) / len * t;
            (a, b, n, t, at.distance(p))
        })
        .min_by(|x, y| x.4.total_cmp(&y.4))
        .map(|(a, b, n, t, _)| (a, b, n, t))?;
    let len = a.distance(b);
    let free = free_stretches(len, &window_spans(model, ob.level, a, b));
    let t = free
        .iter()
        .map(|(s, e)| t.clamp(*s, *e))
        .min_by(|x, y| (x - t).abs().total_cmp(&(y - t).abs()))
        .unwrap_or_else(|| {
            t.clamp(
                ROOM_UNIT_CLEAR.min(len / 2.0),
                (len - ROOM_UNIT_CLEAR).max(len / 2.0),
            )
        });
    let at = a + (b - a) / len * t;
    let rot = turn_to(n).rem_euclid(360.0);
    let rot = if rot > 360.0 - 1e-6 { 0.0 } else { rot };
    let turned = (ob.rotation - rot + 180.0).rem_euclid(360.0) - 180.0;
    if at.distance(p) < 1e-4 && turned.abs() < 1e-3 {
        return None;
    }
    let mut out = e.clone();
    if let ElementKind::Object(o) = &mut out.kind {
        o.position = at;
        o.rotation = rot;
    }
    Some(out)
}

/// What an edit brings with it: the core holes of the room units follow
/// them (George 2026-12-05: he moved the units by hand and the holes in
/// the ASR plan stayed where they were). Run once an edit has moved,
/// added or removed a room unit: each unit gets the hole nearest to
/// where its own should be, set through the wall it stands at; a unit
/// without one gets a new one, a hole left without a unit goes.
pub fn settle(model: &Model, tx: &Transaction) -> Transaction {
    use creabim_core::Op;
    let mut out = Transaction::new("Prestupy decentrálnych jednotiek");
    let touched = tx.ops.iter().any(|op| match op {
        Op::Insert(e) | Op::Remove(e) => room_unit_of(model, e).is_some(),
        Op::Replace { before, after } => {
            room_unit_of(model, before).is_some() || room_unit_of(model, after).is_some()
        }
    });
    if !touched {
        return out;
    }
    // the units the edit put or moved go onto their outer wall first
    let mut hugged: std::collections::HashMap<ElementId, Element> = Default::default();
    for op in &tx.ops {
        let after = match op {
            Op::Insert(e) | Op::Replace { after: e, .. } => e,
            Op::Remove(_) => continue,
        };
        let Some(now) = model.get(after.id) else {
            continue;
        };
        if hugged.contains_key(&now.id) {
            continue;
        }
        if let Some(h) = hug(model, now) {
            out = out.replace(now.clone(), h.clone());
            hugged.insert(now.id, h);
        }
    }
    let sizes: Vec<f64> = catalogue()
        .room_units
        .iter()
        .map(|u| u.hole + 0.02)
        .collect();
    // the holes made for room units: by name and size
    let mut holes: Vec<(&Element, ElementId, DVec2, f64, f64)> = model
        .iter()
        .filter(|e| e.name == format!("{TAG} – prestup"))
        .filter_map(|e| {
            let ElementKind::Opening(o) = &e.kind else {
                return None;
            };
            if !sizes.iter().any(|s| (o.width - s).abs() < 0.002) {
                return None;
            }
            let Some(ElementKind::Wall(w)) = model.get(o.host).map(|h| &h.kind) else {
                return None;
            };
            let along = (w.end - w.start).normalize_or_zero();
            let mid = w.start + along * (o.offset + o.width / 2.0);
            Some((
                e,
                w.level,
                mid,
                o.sill + o.height / 2.0 + w.base_offset,
                o.width,
            ))
        })
        .collect();
    // where each unit's hole should be
    let mut wants: Vec<(ElementId, DVec2, f64, f64, Element)> = vec![];
    for e in model.iter() {
        let e = hugged.get(&e.id).unwrap_or(e);
        let Some(ru) = room_unit_of(model, e) else {
            continue;
        };
        let ElementKind::Object(ob) = &e.kind else {
            continue;
        };
        let size = ru.hole + 0.02;
        let z = ob.offset + ru.hole / 2.0;
        // the wall at its back
        let back = DVec2::new(
            -ob.rotation.to_radians().sin(),
            ob.rotation.to_radians().cos(),
        );
        let probe = ob.position + back * 0.05;
        let wall = model
            .iter()
            .filter_map(|w| match &w.kind {
                ElementKind::Wall(wl) if wl.level == ob.level => {
                    let len = wl.start.distance(wl.end);
                    let dir = (wl.end - wl.start) / len.max(1e-9);
                    let t = (probe - wl.start).dot(dir);
                    let off = (probe - wl.start).perp_dot(dir).abs();
                    (t > 0.0 && t < len && off <= wl.thickness + 0.05).then_some((w.id, off))
                }
                _ => None,
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|w| w.0);
        let Some(want) = wall.and_then(|w| hole(model, w, ob.position, z, size)) else {
            continue;
        };
        wants.push((ob.level, ob.position, z, size, want));
    }
    let same = |old: &Element, want: &Element| match (&old.kind, &want.kind) {
        (ElementKind::Opening(a), ElementKind::Opening(b)) => {
            a.host == b.host
                && (a.offset - b.offset).abs() <= 0.002
                && (a.sill - b.sill).abs() <= 0.002
                && (a.width - b.width).abs() <= 0.002
        }
        _ => false,
    };
    // the holes already where they should be stay as they are
    wants.retain(|w| match holes.iter().position(|h| same(h.0, &w.4)) {
        Some(k) => {
            holes.remove(k);
            false
        }
        None => true,
    });
    // the others: each unit's nearest hole goes to it
    for (level, at, z, size, want) in wants {
        let mine = holes
            .iter()
            .enumerate()
            .filter(|(_, h)| h.1 == level && (h.4 - size).abs() < 0.002)
            .min_by(|a, b| {
                let da = a.1 .2.distance(at) + (a.1 .3 - z).abs();
                let db = b.1 .2.distance(at) + (b.1 .3 - z).abs();
                da.total_cmp(&db)
            })
            .map(|(k, _)| k);
        match mine {
            Some(k) => {
                let (old, ..) = holes.remove(k);
                let ElementKind::Opening(b) = &want.kind else {
                    continue;
                };
                let mut after = old.clone();
                if let ElementKind::Opening(o) = &mut after.kind {
                    o.host = b.host;
                    o.offset = b.offset;
                    o.sill = b.sill;
                }
                out = out.replace(old.clone(), after);
            }
            None => out = out.insert(want),
        }
    }
    // holes no unit has any more
    for (old, ..) in holes {
        out = out.remove_cascade(model, old.id);
    }
    out
}

// ---------------------------------------------------------------- energy

/// The heat recovery the units placed in the model give, for the energy
/// assessment (ISOVER Fragment, energy certificate).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Recovery {
    /// Balanced air the units pass through their exchangers, m³/h.
    pub flow: f64,
    /// Flow-weighted heat recovery efficiency, where every unit's is in
    /// the catalogue.
    pub efficiency: Option<f64>,
    /// The fans' power input, W, where every unit's is in the catalogue.
    pub fan_w: Option<f64>,
    /// Room units in outer walls and central units placed.
    pub room_units: usize,
    pub central: usize,
    /// What is missing, and where the numbers come from.
    pub notes: Vec<String>,
}

/// What the model's recuperation gives: each room unit its flow with
/// heat recovery (`qRekuperacia`, a pair in reverse moving twice that),
/// a central unit the supply air of its terminals.
pub fn recovery(model: &Model) -> Recovery {
    let cat = catalogue();
    let mut r = Recovery::default();
    let (mut eta_q, mut eta_ok, mut w, mut w_ok) = (0.0, true, 0.0, true);
    for e in model.iter() {
        if !matches!(e.kind, ElementKind::Object(_)) {
            continue;
        }
        let Some(key) = creabim_core::objects::type_of(model, e).and_then(|t| t.catalogue.clone())
        else {
            continue;
        };
        if let Some(code) = key.strip_prefix(ROOM_UNIT_KEY) {
            let Some(u) = cat.room_units.iter().find(|u| u.code == code) else {
                continue;
            };
            r.room_units += 1;
            r.flow += u.q_hr;
            match u.efficiency {
                Some(eta) => eta_q += eta * u.q_hr,
                None => eta_ok = false,
            }
            match u.power_w {
                Some(p) => w += p,
                None => w_ok = false,
            }
            if !u.energy_source.is_empty() && !r.notes.contains(&u.energy_source) {
                r.notes.push(u.energy_source.clone());
            }
        } else if let Some(code) = key.strip_prefix(UNIT_KEY) {
            r.central += 1;
            let u = cat.units.iter().find(|u| u.code == code);
            // the supply terminals of the house's one central design
            let q: f64 = if r.central > 1 {
                0.0
            } else {
                model
                    .iter()
                    .filter(|v| v.name.starts_with(TAG))
                    .filter_map(|v| match &v.kind {
                        ElementKind::Valve(v) if v.kind == "vyustP" => v.flow_m3h,
                        _ => None,
                    })
                    .sum()
            };
            r.flow += q;
            match u.and_then(|u| u.efficiency) {
                Some(eta) => eta_q += eta * q,
                None => {
                    eta_ok = false;
                    r.notes.push(format!(
                        "{}: účinnosť a príkon nie sú v katalógu – doplň z technického listu výrobcu",
                        u.map(|u| u.name.as_str()).unwrap_or(code)
                    ));
                }
            }
            match u.and_then(|u| u.power_w) {
                Some(p) => w += p,
                None => w_ok = false,
            }
        }
    }
    if r.flow > 0.0 && eta_ok {
        r.efficiency = Some(eta_q / r.flow);
    }
    if r.room_units + r.central > 0 && w_ok {
        r.fan_w = Some(w);
    }
    r
}

// ---------------------------------------------------------------- bill

/// A line of the bill.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub group: &'static str,
    pub code: String,
    pub name: String,
    pub qty: f64,
    pub unit: String,
    pub price: Option<f64>,
    pub source: String,
}

impl Line {
    pub fn total(&self) -> Option<f64> {
        self.price.map(|p| p * self.qty)
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Bill {
    pub lines: Vec<Line>,
    /// Without VAT, the VAT and with it, EUR.
    pub net: f64,
    pub vat: f64,
    pub gross: f64,
    /// Lines without a price.
    pub unpriced: usize,
}

fn line(group: &'static str, it: Option<&Item>, qty: f64) -> Option<Line> {
    let it = it?;
    (qty > 0.0).then(|| {
        if it.generic.is_empty() {
            Line {
                group,
                code: it.code.clone(),
                name: it.name.clone(),
                qty,
                unit: it.unit.clone(),
                price: it.price,
                source: it.source.clone(),
            }
        } else {
            Line {
                group,
                code: String::new(),
                name: it.generic.clone(),
                qty,
                unit: it.unit.clone(),
                price: it.price,
                source: reference(&it.name, &it.code, &it.source),
            }
        }
    })
}

/// A bill line's source naming the maker's product its price and data
/// are of.
pub fn reference(name: &str, code: &str, source: &str) -> String {
    let code = if code.is_empty() {
        String::new()
    } else {
        format!(" (č. {code})")
    };
    format!("referenčný výrobok {name}{code}; {source}")
}

impl Unit {
    /// What it is without its maker, by what it does.
    pub fn generic(&self) -> String {
        let mut s = format!(
            "Centrálna vetracia jednotka so spätným získavaním tepla, {:.0} m³/h pri externom tlaku 100 Pa, hrdlá Ø{:.0}",
            self.q_max, self.spigot
        );
        if let Some(lw) = self.lw_case {
            s.push_str(&format!(
                ", akustický výkon plášťa do okolia {lw:.0} dB(A) pri referenčnom prietoku"
            ));
        }
        s
    }
}

impl RoomUnit {
    /// What it is without its maker, by what it does.
    pub fn generic(&self) -> String {
        let heated = if self.name.to_lowercase().contains("vyhrievan") {
            ", vyhrievaná vonkajšia mriežka"
        } else {
            ""
        };
        format!(
            "Decentrálna reverzná vetracia jednotka do steny so spätným získavaním tepla, {:.0} m³/h v režime rekuperácie, prestup Ø{:.0} mm, stena {:.0}–{:.0} mm{heated}",
            self.q_hr,
            self.hole * 1000.0,
            self.wall_min * 1000.0,
            self.wall_max * 1000.0
        )
    }
}

/// The plan ends of the radial hoses (a step up over another run has no
/// end of its own in plan).
fn gp_ends(model: &Model) -> Vec<DVec2> {
    model
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::Pipe(p)
                if p.pipe_type == "GP"
                    && matches!(p.system.as_str(), "VZP" | "VZO")
                    && p.start.truncate().distance(p.end.truncate()) > 1e-6 =>
            {
                Some([p.start.truncate(), p.end.truncate()])
            }
            _ => None,
        })
        .flatten()
        .collect()
}

/// The neck of a radial hose system's room terminal, mm: its transition
/// box takes one hose to a Ø100 valve, two to a Ø125 one (ATREA Katalóg
/// prvkov A2328 26/06, PKS). None for any other terminal.
pub fn terminal_neck(model: &Model, x: &Valve) -> Option<f64> {
    if !matches!(x.kind.as_str(), "vyustP" | "vyustO") {
        return None;
    }
    let Some(ElementKind::Pipe(p)) = model.get(x.pipe).map(|y| &y.kind) else {
        return None;
    };
    if p.pipe_type != "GP" {
        return None;
    }
    let end = if x.t < 0.5 { p.start } else { p.end }.truncate();
    let n = gp_ends(model)
        .iter()
        .filter(|g| g.distance(end) < 0.08)
        .count();
    Some(if n >= 2 { 125.0 } else { 100.0 })
}

/// The bill of the ventilation with heat recovery, as the model has it.
pub fn bill(model: &Model) -> Bill {
    let k = kept(model).unwrap_or_default();
    bill_with(model, k.heater.as_deref(), k.humid.as_deref())
}

/// The bill, with the heater after the unit by its article number and
/// the humidifier by its type (the window's, before they are written).
pub fn bill_with(model: &Model, heater: Option<&str>, humid: Option<&str>) -> Bill {
    let cat = catalogue();
    let mut lines: Vec<Line> = vec![];
    let mut count = |key: &str| -> Vec<(DVec2, String)> {
        let _ = &mut lines;
        model
            .iter()
            .filter_map(|e| {
                let ElementKind::Object(ob) = &e.kind else {
                    return None;
                };
                let k = creabim_core::objects::type_of(model, e)?
                    .catalogue
                    .clone()?;
                k.strip_prefix(key).map(|c| (ob.position, c.to_string()))
            })
            .collect()
    };
    let units = count(UNIT_KEY);
    let boxes = count(BOX_KEY);
    let rooms = count(ROOM_UNIT_KEY);
    let mut lines: Vec<Line> = vec![];
    let mut tally =
        |group: &'static str, codes: &[(DVec2, String)], find: &dyn Fn(&str) -> Option<Line>| {
            let mut seen: Vec<(String, f64)> = vec![];
            for (_, c) in codes {
                match seen.iter_mut().find(|x| x.0 == *c) {
                    Some(x) => x.1 += 1.0,
                    None => seen.push((c.clone(), 1.0)),
                }
            }
            for (c, n) in seen {
                if let Some(mut l) = find(&c) {
                    l.group = group;
                    l.qty = n;
                    lines.push(l);
                }
            }
        };
    tally("Jednotka", &units, &|c| {
        cat.units.iter().find(|u| u.code == c).map(|u| Line {
            group: "",
            code: String::new(),
            name: u.generic(),
            qty: 0.0,
            unit: "ks".into(),
            price: u.price,
            source: reference(&u.name, &u.code, &u.source),
        })
    });
    tally("Decentrálna rekuperácia", &rooms, &|c| {
        cat.room_units.iter().find(|u| u.code == c).map(|u| Line {
            group: "",
            code: String::new(),
            name: u.generic(),
            qty: 0.0,
            unit: "ks".into(),
            price: u.price,
            source: reference(&u.name, &u.code, &u.source),
        })
    });
    tally("Rozvody", &boxes, &|c| {
        line("", cat.items.iter().find(|i| i.code == c), 1.0)
    });
    if !units.is_empty() {
        lines.extend(line("Jednotka", cat.item("ovladac"), units.len() as f64));
        if let Some(h) = heater.and_then(crate::airheater::by_code) {
            lines.push(Line {
                group: "Jednotka",
                code: String::new(),
                name: h.generic(),
                qty: units.len() as f64,
                unit: "ks".into(),
                price: Some(h.price),
                source: h.source(),
            });
        }
        // the humidifier: placed by the design, else as the window sized it
        let placed = count(HUMID_KEY);
        let humid = match placed.first() {
            Some((_, c)) => Some(c.as_str()),
            None => humid,
        };
        if let Some(h) = humid.and_then(crate::humidifier::by_code) {
            lines.push(Line {
                group: "Jednotka",
                code: String::new(),
                name: h.generic(),
                qty: placed.len().max(1) as f64,
                unit: "ks".into(),
                price: None,
                source: h.source(),
            });
        }
    }

    // ducts
    let (mut gp, mut spiro, mut insul) = (0.0, 0.0, 0.0);
    let mut gp_ends: Vec<DVec2> = vec![];
    let mut outdoor = 0;
    for e in model.iter() {
        let ElementKind::Pipe(p) = &e.kind else {
            continue;
        };
        let air = matches!(p.system.as_str(), "VZP" | "VZO" | "VZC" | "VZE");
        if !air {
            continue;
        }
        let len = p.start.distance(p.end);
        if p.pipe_type == "GP" {
            gp += len;
            // over the ceiling under the cold attic: wrapped
            if p.insulation_mm > 0.0 {
                insul += len * std::f64::consts::PI * (p.outer_mm + 2.0 * p.insulation_mm) / 1000.0;
            }
            // a step up over another run has no end of its own in plan
            if p.start.truncate().distance(p.end.truncate()) > 1e-6 {
                gp_ends.push(p.start.truncate());
                gp_ends.push(p.end.truncate());
            }
        } else if p.pipe_type == "VZK" && (units.len() + boxes.len()) > 0 {
            spiro += len;
            if matches!(p.system.as_str(), "VZC" | "VZE") {
                let ins = p.insulation_mm.max(30.0) / 1000.0;
                insul += len * std::f64::consts::PI * (p.outer_mm / 1000.0 + 2.0 * ins);
            } else if p.insulation_mm > 0.0 {
                let ins = p.insulation_mm / 1000.0;
                insul += len * std::f64::consts::PI * (p.outer_mm / 1000.0 + 2.0 * ins);
            }
        }
    }
    for e in model.iter() {
        if let ElementKind::Pipe(p) = &e.kind {
            if p.pipe_type == "VZK"
                && matches!(p.system.as_str(), "VZC" | "VZE")
                && e.name.starts_with(TAG)
            {
                outdoor += 1;
            }
        }
    }
    let _ = outdoor;
    lines.extend(line("Rozvody", cat.item("gp75"), (gp * 1.05).ceil()));
    // terminals: a plate valve on one GP run (PKS Ø100/Ø100 GP, valve
    // Ø100) or two (PKS 2×Ø100/Ø125 GP, valve Ø125); every run joined at
    // both ends by the GP connection set and leaving the manifold by a
    // branch OBJ-T
    let (mut sil, mut runs) = (0.0, 0.0);
    let mut v = [[0.0; 2]; 2]; // [supply, extract][one run, two]
    let mut valves: std::collections::BTreeMap<&str, f64> = Default::default();
    // the ducts through the vapour barrier of the ceiling under the cold
    // attic, by their diameter (mm): the mains down into the unit's room,
    // the outdoor air and exhaust up to the roof, and the valves' necks
    let mut collars: Vec<f64> = model
        .iter()
        .filter(|e| e.name.starts_with(TAG))
        .filter_map(|e| match &e.kind {
            ElementKind::Pipe(p) if p.pipe_type == "VZK" => {
                let h = barrier_at(model, p.level, p.start.truncate())?;
                let (lo, hi) = (p.start.z.min(p.end.z), p.start.z.max(p.end.z));
                (lo < h && hi > h).then_some(p.nominal_mm)
            }
            _ => None,
        })
        .collect();
    for e in model.iter() {
        let ElementKind::Valve(x) = &e.kind else {
            continue;
        };
        let Some(ElementKind::Pipe(p)) = model.get(x.pipe).map(|y| &y.kind) else {
            continue;
        };
        match x.kind.as_str() {
            "vyustP" | "vyustO" if p.pipe_type == "GP" => {
                let end = if x.t < 0.5 { p.start } else { p.end }.truncate();
                let n = gp_ends.iter().filter(|g| g.distance(end) < 0.08).count();
                let two = usize::from(n >= 2);
                // a valve in the top storey's ceiling, its hose over it:
                // its neck goes through the vapour barrier
                if barrier_at(model, p.level, end).is_some_and(|h| p.start.z.min(p.end.z) > h) {
                    collars.push(if n >= 2 { 125.0 } else { 100.0 });
                }
                let side = usize::from(x.kind == "vyustO");
                v[side][two] += 1.0;
                if let Some(a) = crate::airvalves::of_terminal(model, x) {
                    *valves.entry(a.id).or_insert(0.0) += 1.0;
                }
                runs += if n >= 2 { 2.0 } else { 1.0 };
            }
            "tlmic" => sil += 1.0,
            _ => {}
        }
    }
    let manifolds = model
        .iter()
        .filter(|e| e.name.starts_with(TAG) && e.name.ends_with("rozdeľovač"))
        .filter_map(|e| match &e.kind {
            ElementKind::Pipe(p) => Some(p.system.clone()),
            _ => None,
        })
        .collect::<std::collections::BTreeSet<_>>()
        .len();
    let spigot = units
        .first()
        .and_then(|(_, c)| cat.units.iter().find(|u| u.code == *c))
        .map_or(160.0, |u| u.spigot);
    let branch = match spigot.round() as i64 {
        125 => "odbocka125",
        200 => "odbocka200",
        _ => "odbocka160",
    };
    lines.extend(line("Rozvody", cat.item(branch), runs));
    lines.extend(line("Rozvody", cat.item("kryt"), 2.0 * manifolds as f64));
    // iris dampers where a terminal's valve alone cannot balance it: cut
    // into its hose, on the GP connection sets (DN100 fittings); a Ø80
    // one through two reducers Ø100/80 and two couplings
    let dampers = crate::ductsizing::dampers(model);
    let sets = 2.0 * dampers.len() as f64;
    lines.extend(line("Rozvody", cat.item("sadaGP"), 2.0 * runs + sets));
    lines.extend(line("Koncové prvky", cat.item("pks1"), v[0][0] + v[1][0]));
    lines.extend(line("Koncové prvky", cat.item("pks2"), v[0][1] + v[1][1]));
    // the plate valves: supply ones first, by size
    let mut ids: Vec<&str> = valves.keys().copied().collect();
    ids.sort_by_key(|id| crate::airvalves::get(id).map(|a| (!a.supply, a.dn as i64)));
    for id in ids {
        let Some(a) = crate::airvalves::get(id) else {
            continue;
        };
        lines.push(Line {
            group: "Koncové prvky",
            code: String::new(),
            name: a.name.to_string(),
            qty: valves[id],
            unit: "ks".to_string(),
            price: Some(a.price),
            source: format!(
                "nastavenie a cena podľa referenčného výrobku {} (č. {}): {}",
                a.reference,
                a.code,
                crate::airvalves::source()
            ),
        });
    }
    let mut by_dn: Vec<(&crate::airvalves::Damper, f64)> = vec![];
    for d in dampers {
        match by_dn.iter_mut().find(|x| x.0.id == d.id) {
            Some(x) => x.1 += 1.0,
            None => by_dn.push((d, 1.0)),
        }
    }
    by_dn.sort_by(|a, b| a.0.dn.total_cmp(&b.0.dn));
    for (d, n) in &by_dn {
        lines.push(Line {
            group: "Koncové prvky",
            code: String::new(),
            name: d.name.to_string(),
            qty: *n,
            unit: "ks".to_string(),
            price: Some(d.price),
            source: format!(
                "nastavenie a cena podľa referenčného výrobku {} (č. {}): {}",
                d.reference,
                d.code,
                crate::airvalves::source()
            ),
        });
        if d.dn < 100.0 - 0.5 {
            let dn = d.dn;
            lines.push(Line {
                group: "Koncové prvky",
                code: String::new(),
                name: format!("Prechod Ø100/Ø{dn:.0} k regulačnej klapke"),
                qty: 2.0 * n,
                unit: "ks".to_string(),
                price: crate::extractfans::reducer_price(100.0, dn),
                source: crate::extractfans::SPIRO_FITTINGS_SOURCE.to_string(),
            });
            lines.push(Line {
                group: "Koncové prvky",
                code: String::new(),
                name: format!("Spojka na tvarovku Ø{dn:.0} k regulačnej klapke"),
                qty: 2.0 * n,
                unit: "ks".to_string(),
                price: None,
                source: "cena na dopyt".to_string(),
            });
        }
    }
    lines.extend(line("Rozvody", cat.item("spiro160"), (spiro * 1.05).ceil()));
    lines.extend(line(
        "Rozvody",
        cat.item("izolacia"),
        (insul * 10.0).ceil() / 10.0,
    ));
    lines.extend(line("Rozvody", cat.item("tlmic"), sil));
    // a collar sealing each to the barrier, of the size its Ø falls in
    for (key, lo, hi) in COLLARS {
        let n = collars
            .iter()
            .filter(|d| **d >= lo - 0.5 && **d <= hi + 0.5)
            .count();
        lines.extend(line("Rozvody", cat.item(key), n as f64));
    }
    // outdoor air and exhaust: through the roof (a head on top, the roof
    // passage), else louvres in the outer wall
    let heads: Vec<&str> = model
        .iter()
        .filter(|e| e.name.starts_with(TAG))
        .filter_map(|e| match &e.kind {
            ElementKind::Valve(x) if x.kind == "vyfukVzt" => {
                match model.get(x.pipe).map(|y| &y.kind) {
                    Some(ElementKind::Pipe(p)) => Some(p.system.as_str()),
                    _ => None,
                }
            }
            _ => None,
        })
        .collect();
    let size = match spigot.round() as i64 {
        250 => "250",
        200 => "200",
        _ => "160",
    };
    let vho = heads.iter().filter(|s| **s == "VZE").count() as f64;
    let rh = heads.iter().filter(|s| **s == "VZC").count() as f64;
    lines.extend(line("Rozvody", cat.item(&format!("vho{size}")), vho));
    lines.extend(line("Rozvody", cat.item(&format!("rh{size}")), rh));
    lines.extend(line("Rozvody", cat.item("vilpe"), vho + rh));
    lines.extend(line(
        "Rozvody",
        cat.item("zaluzia"),
        (2.0 * units.len() as f64 - vho - rh).max(0.0),
    ));
    lines.extend(line("Rozvody", cat.item("paska"), units.len() as f64));

    let rank = |g: &str| {
        [
            "Jednotka",
            "Decentrálna rekuperácia",
            "Rozvody",
            "Koncové prvky",
        ]
        .iter()
        .position(|x| *x == g)
        .unwrap_or(9)
    };
    lines.sort_by_key(|l| rank(l.group));
    let net: f64 = lines.iter().filter_map(|l| l.total()).sum();
    let unpriced = lines.iter().filter(|l| l.price.is_none()).count();
    Bill {
        net,
        vat: net * cat.vat,
        gross: net * (1.0 + cat.vat),
        unpriced,
        lines,
    }
}

#[cfg(test)]
mod tests {

    #[test]
    fn a_unit_s_duty_point_is_read_off_its_fan_curve() {
        let cat = catalogue();
        let u = cat
            .units
            .iter()
            .find(|u| u.code == "A160614")
            .expect("360 Pro-V");
        // on the sheet's points, and between them
        assert_eq!(u.reserve(350.0), Some(92.0));
        assert!((u.reserve(362.5).unwrap() - 60.0).abs() < 1e-9);
        assert_eq!(u.reserve(400.0), Some(0.0));
        assert!(u.duty(300.0, 150.0).unwrap().ok());
        assert!(!u.duty(350.0, 150.0).unwrap().ok());
        // every unit with a curve: Qmax of the sheet at 100 Pa within ±10 Pa
        for u in cat.units.iter().filter(|u| !u.curve.is_empty()) {
            let r = u.reserve(u.q_max).unwrap();
            assert!((r - 100.0).abs() <= 10.0, "{} {r}", u.code);
        }
        // the slim unit has none: no duty point
        assert!(cat
            .units
            .iter()
            .any(|u| u.curve.is_empty() && u.duty(100.0, 50.0).is_none()));
    }
    use super::*;

    /// The holes are the ventilation's penetrations by their name: only
    /// the VZT and the architect's drawings show them (George 2026-12-12).
    #[test]
    fn its_holes_are_named_as_the_ventilations() {
        assert_eq!(
            format!("{TAG} – prestup"),
            creabim_core::viewmodes::HRV_HOLE_NAME
        );
    }

    #[test]
    fn shares_meet_every_need_and_sum_to_the_total() {
        // 30, 12, 38 m³/h of supply raised to 150 of extract
        let v = apportion(&[30.0, 12.0, 38.0], 150.0, 5.0);
        assert_eq!(v.iter().sum::<f64>(), 150.0);
        assert!(v[0] >= 30.0 && v[1] >= 12.0 && v[2] >= 38.0);
        assert_eq!(v, vec![55.0, 25.0, 70.0]);
        // the larger side: each need rounded up, nothing more
        assert_eq!(apportion(&[100.0, 50.0], 150.0, 5.0), vec![100.0, 50.0]);
        assert_eq!(apportion(&[52.0, 90.0], 145.0, 5.0), vec![55.0, 90.0]);
    }

    #[test]
    fn the_catalogue_reads() {
        let c = catalogue();
        assert!(c.units.len() >= 3 && !c.room_units.is_empty());
        assert!(c.item("gp75").is_some() && c.item("sadaGP").is_some());
        assert!(crate::pipe_types::by_id("GP").is_some());
    }

    #[test]
    fn friction_of_a_gp_duct_is_small() {
        let (v, r) = friction(25.0, 0.075, 5e-5);
        assert!((v - 1.57).abs() < 0.01, "{v}");
        assert!(r > 0.3 && r < 1.0, "{r}");
    }

    #[test]
    fn gp_loss_follows_the_makers_graph() {
        // ATREA catalogue A2328 26/06, p. 53: 1.42 Pa at 25, 5.17 at 50 m³/h
        let (v, r) = gp_friction(25.0);
        assert!((v - 1.57).abs() < 0.01 && (r - 1.42).abs() < 1e-9);
        assert!((gp_friction(50.0).1 - 5.17).abs() < 1e-9);
        assert!((gp_friction(27.5).1 - 1.72).abs() < 1e-9);
        // the plate valve's box PKS and the rain louvre PZ, p. 52-53
        assert!((curve(&PKS_LOSS, 50.0) - 3.8).abs() < 1e-9);
        assert!((curve(&PKS_LOSS, 37.5) - 2.75).abs() < 1e-9);
        assert!((curve(&PZ_INTAKE, 200.0) - 2.0).abs() < 1e-9);
        assert!((curve(&PZ_EXHAUST, 200.0) - 3.2).abs() < 1e-9);
    }

    #[test]
    fn fresh_air_is_at_least_stn_73_4301s() {
        // čl. 4.2.2.2: 0.5 air changes an hour, and 15 m³/h a person
        let model = creabim_core::starter::starter_house();
        let d = design(&model, &heatloss::Opts::default(), &Opts::default());
        assert!(d.volume > 0.0);
        assert!(d.need_norm >= 0.5 * d.volume - 1e-9 && d.need_norm >= 60.0);
        assert!(d.flow + 1e-9 >= d.need_norm, "{} < {}", d.flow, d.need_norm);
        let many = Opts {
            persons: 30,
            ..Opts::default()
        };
        let d = design(&model, &heatloss::Opts::default(), &many);
        assert!(d.flow >= 450.0, "{}", d.flow);
        let s: f64 = d
            .rooms
            .iter()
            .filter(|r| r.role == Role::Supply)
            .map(|r| r.design)
            .sum();
        assert!((s - d.flow).abs() < 1e-6);
        assert!(d.warnings.iter().any(|w| w.contains("4.2.2.2")));
    }

    #[test]
    fn the_humidifier_is_placed_with_its_water_waste_and_power() {
        use creabim_core::fixture::{connectors, ConnKind};
        let model = creabim_core::starter::starter_house();
        let mut doc = creabim_core::Document::from_model(model);
        // synthetic tables in the norms' form (not the norms' values)
        let text = "#table vzorce\n#columns key\tvzorec\np_sat_plus\t610,5·exp(17,269·θ/(237,3+θ))\np_sat_minus\t610,5·exp(21,875·θ/(265,5+θ))\n\
#table rocna_bilancia_vlhkosti\n#columns theta_e\tphi_e\tp_e_Pa\n-20\t90\t100\n20\t60\t1500\n\
#table kondenzacia_konstanty_sk\n#columns key\tvalue\nphi_i_zakladna\t45\n";
        let mut info = doc
            .model()
            .project_info()
            .map(|(_, p)| p.clone())
            .unwrap_or_default();
        info.fire_params = creabim_core::fireparams::parse(text);
        let tx = creabim_core::set_project(doc.model(), info);
        doc.commit(tx).unwrap();
        let ho = heatloss::Opts::default();
        let mut o = Opts::default();
        o.humid.kind = crate::humidifier::Kind::Steam;
        let d = design(doc.model(), &ho, &o);
        let h = d
            .humid
            .clone()
            .unwrap_or_else(|| panic!("{:?}", d.warnings));
        assert_eq!(h.phi, 45.0);
        assert!(h.need > 0.0 && h.ok);
        for c in &objects(&d, &o) {
            let (tx, _) = creabim_core::objects::add_to_model(doc.model(), c);
            doc.commit(tx).unwrap();
        }
        let tx = apply(doc.model(), &d, &o);
        doc.commit(tx).unwrap();
        let m = doc.model();
        let e = m
            .iter()
            .find(|e| {
                creabim_core::objects::type_of(m, e)
                    .and_then(|t| t.catalogue.as_deref())
                    .is_some_and(|k| k.starts_with(HUMID_KEY))
            })
            .expect("humidifier placed");
        let kinds: Vec<_> = connectors(m, e).iter().map(|c| (c.kind, c.dn)).collect();
        assert!(
            kinds.contains(&(ConnKind::SV, 20.0)) && kinds.contains(&(ConnKind::K, 25.0)),
            "{kinds:?}"
        );
        let t = creabim_core::objects::type_of(m, e).unwrap();
        let sup = creabim_core::objects::Supply::of(t).unwrap();
        assert_eq!(sup.power_w, Some(3_000.0));
        assert!(sup.own_circuit);
        // the unit: its condensate drain and its own circuit, both
        // electrical loads
        let unit = d.unit.map(|i| &catalogue().units[i]).unwrap();
        let ue = m
            .iter()
            .find(|e| {
                creabim_core::objects::type_of(m, e)
                    .and_then(|t| t.catalogue.as_deref())
                    .is_some_and(|k| k.starts_with(UNIT_KEY))
            })
            .expect("unit placed");
        let drains: Vec<_> = connectors(m, ue)
            .iter()
            .filter(|c| c.kind == ConnKind::K)
            .map(|c| c.dn)
            .collect();
        assert_eq!(drains, unit.drain_dn.into_iter().collect::<Vec<_>>());
        let us = creabim_core::objects::Supply::of(creabim_core::objects::type_of(m, ue).unwrap())
            .unwrap();
        assert!(us.own_circuit && us.power_w == unit.power_max_w);
        for e in [e, ue] {
            assert_eq!(
                creabim_core::electrical::device_kind(m, e),
                Some(creabim_core::electrical::DeviceKind::Appliance)
            );
        }
        // the bill counts the placed one
        let b = bill_with(m, None, None);
        assert!(b
            .lines
            .iter()
            .any(|l| l.name.starts_with("Elektródový parný zvlhčovač 4 kg/h")));
    }

    #[test]
    fn units_placed_without_a_supply_get_it_on_opening() {
        use creabim_core::{ElementType, TypeParams};
        let cat = catalogue();
        let ru = &cat.room_units[0];
        let mut c = cat_objects::room_hrv(
            &format!("{ROOM_UNIT_KEY}{}", ru.code),
            &ru.name,
            ru.hole,
            0.4,
            2.0,
        );
        c.object.supply = None;
        let mut doc = creabim_core::Document::from_model(creabim_core::starter::starter_house());
        let (tx, _) = creabim_core::objects::add_to_model(doc.model(), &c);
        doc.commit(tx).unwrap();
        let tx = mend_supplies(doc.model()).expect("a type to mend");
        doc.commit(tx).unwrap();
        let m = doc.model();
        let t = m
            .iter()
            .find_map(|e| match &e.kind {
                ElementKind::ElementType(ElementType {
                    params: TypeParams::Object(t),
                    ..
                }) if t
                    .catalogue
                    .as_deref()
                    .is_some_and(|k| k.starts_with(ROOM_UNIT_KEY)) =>
                {
                    Some(t)
                }
                _ => None,
            })
            .unwrap();
        assert_eq!(t.supply.and_then(|s| s.power_w), ru.power_w);
        assert!(mend_supplies(m).is_none());
    }

    fn kept_opts_of(model: &Model) -> Option<crate::airheater::Opts> {
        kept(model).map(|k| k.opts.heater)
    }

    #[test]
    fn the_heater_after_the_unit_is_sized_and_kept() {
        use crate::airheater::Kind;
        let model = creabim_core::starter::starter_house();
        let ho = heatloss::Opts::default();
        let plain = design(&model, &ho, &Opts::default());
        assert!(plain.heater.is_none());
        let mut o = Opts::default();
        o.heater.kind = Kind::Electric;
        // no efficiency in the catalogue and none entered: nothing sized
        let d = design(&model, &ho, &o);
        assert!(d.heater.is_none());
        assert!(d.warnings.iter().any(|w| w.starts_with("Ohrievač")));
        o.heater.efficiency = Some(75.0);
        o.t_supply = Some(20.0);
        let d = design(&model, &ho, &o);
        let h = d.heater.clone().expect("sized");
        let u = &catalogue().units[d.unit.unwrap()];
        assert_eq!(h.dn, u.spigot);
        assert!(
            (h.t_in - crate::airheater::inlet(ho.te, 20.0, 75.0)).abs() < 2.0,
            "{h:?}"
        );
        assert!(h.ok, "{h:?}");
        // its loss is in the supply's
        assert!(d.dp_supply >= plain.dp_supply + h.air_dp.unwrap_or(0.0) - 1e-9);
        // the settings and the heater go to the project; the bill reads it
        let set = result_set(&model, &d, &o);
        let kept: Kept = serde_json::from_str(&set.settings).unwrap();
        assert_eq!(kept.heater.as_deref(), Some(h.code));
        assert_eq!(kept.opts.heater, o.heater);
        // placed and written: the bill names the heater without its maker
        let mut doc = creabim_core::Document::from_model(model.clone());
        for c in &objects(&d, &o) {
            let (tx, _) = creabim_core::objects::add_to_model(doc.model(), c);
            doc.commit(tx).unwrap();
        }
        let tx = apply(doc.model(), &d, &o);
        doc.commit(tx).unwrap();
        assert!(!bill(doc.model())
            .lines
            .iter()
            .any(|l| l.name.contains("ohrievač")));
        let set = result_set(doc.model(), &d, &o);
        assert!(!set.elements.is_empty(), "on the placed unit");
        let tx = creabim_core::results::write(doc.model(), set, "2026-12-17");
        doc.commit(tx).unwrap();
        let b = bill(doc.model());
        let l = b
            .lines
            .iter()
            .find(|l| {
                l.name
                    .starts_with("Elektrický ohrievač do kruhového potrubia")
            })
            .expect("heater in the bill");
        assert_eq!(l.qty, 1.0);
        assert!(l.price.is_some() && l.source.starts_with("referenčný výrobok"));
        assert!(!l.name.contains("Systemair"));
        assert_eq!(kept_opts_of(doc.model()), Some(o.heater));
    }

    #[test]
    fn the_heater_after_the_unit_with_hot_water() {
        use crate::airheater::Kind;
        let model = creabim_core::starter::starter_house();
        let ho = heatloss::Opts::default();
        let mut o = Opts::default();
        o.heater.efficiency = Some(75.0);
        o.t_supply = Some(20.0);
        // water: the coil of the spigot, water at the heat source's flow
        o.heater.kind = Kind::Water;
        o.t_flow = Some(35.0);
        let w = design(&model, &ho, &o).heater.expect("water");
        assert_eq!(w.t_water, 35.0);
        assert!(w.water_ls.is_some() && w.air_dp.is_some());
    }

    #[test]
    fn the_sample_house_is_designed() {
        let model = creabim_core::starter::starter_house();
        let d = design(&model, &heatloss::Opts::default(), &Opts::default());
        assert!(d.level.is_some());
        for r in &d.rooms {
            eprintln!(
                "{} {} {:?} need {} design {} ducts {} terms {}",
                r.number,
                r.name,
                r.role,
                r.need,
                r.design,
                r.ducts,
                r.terminals.len()
            );
        }
        eprintln!(
            "flow {} unit {:?} at {:?} branches {} dp {:.1}/{:.1}",
            d.flow,
            d.unit.map(|i| &catalogue().units[i].name),
            d.unit_at,
            d.branches.len(),
            d.dp_supply,
            d.dp_extract
        );
        for w in &d.warnings {
            eprintln!("W: {w}");
        }
        for t in &d.transfers {
            eprintln!("T: {:?}", t);
        }
        let objs = objects(&d, &Opts::default());
        let mut doc = creabim_core::Document::from_model(model.clone());
        for c in &objs {
            let (tx, _) = creabim_core::objects::add_to_model(doc.model(), c);
            doc.commit(tx).unwrap();
        }
        let tx = apply(doc.model(), &d, &Opts::default());
        doc.commit(tx).unwrap();
        let b = bill(doc.model());
        for l in &b.lines {
            eprintln!(
                "B: {} | {} | {} | {} {} | {:?}",
                l.group, l.code, l.name, l.qty, l.unit, l.price
            );
        }
        eprintln!(
            "net {:.2} gross {:.2} unpriced {}",
            b.net, b.gross, b.unpriced
        );
        assert!(b.net > 0.0);
        // the design never panics; with rooms it balances
        if d.flow > 0.0 {
            let s: f64 = d
                .rooms
                .iter()
                .filter(|r| r.role == Role::Supply)
                .map(|r| r.design)
                .sum();
            let e: f64 = d
                .rooms
                .iter()
                .filter(|r| r.role == Role::Extract)
                .map(|r| r.design)
                .sum();
            assert!(s >= d.need_supply && e >= d.need_extract);
            // balanced exactly: both sides carry the unit's flow
            assert_eq!(s, e);
            assert_eq!(s, d.flow);
            for r in d
                .rooms
                .iter()
                .filter(|r| matches!(r.role, Role::Supply | Role::Extract))
            {
                assert!(
                    r.design + 1e-9 >= r.need,
                    "{} gets less than it needs",
                    r.name
                );
                assert_eq!(r.design % 5.0, 0.0);
            }
            // every branch within ATREA's 50 m³/h per GP run
            assert!(d.branches.iter().all(|b| b.flow <= 50.0 + 1e-9));
            // the duct sizing reads each hose as its own run, never one
            // hose carrying the next's air (George 2026-12-15)
            for code in ["VZP", "VZO"] {
                let rows = crate::ductsizing::size(
                    doc.model(),
                    code,
                    &heatloss::Opts::default(),
                    crate::ductsizing::Limits::default(),
                )
                .unwrap();
                for r in rows.iter().filter(|r| r.gp) {
                    assert!(
                        r.flow_m3h <= 50.0 + 1e-9,
                        "{code} hose carries {}",
                        r.flow_m3h
                    );
                }
                // every terminal has its plate valve and box counted, and a
                // setting that balances it
                let ways = crate::ductsizing::routes(
                    doc.model(),
                    code,
                    &heatloss::Opts::default(),
                    crate::ductsizing::Limits::default(),
                    &rows,
                );
                assert!(!ways.is_empty());
                let extra = crate::ductsizing::throttle(&ways);
                for (w, x) in ways.iter().zip(&extra) {
                    let v = w.valve.expect("a terminal without its valve");
                    assert_eq!(v.supply, code == "VZP");
                    assert!(w.valve_pa > 0.0 && w.box_pa > 0.0);
                    if let Some((d, set)) = w.damper(*x) {
                        eprintln!(
                            "{code} {} {:.0} m3/h damper Ø{} {:?}",
                            w.name, w.flow, d.dn, set
                        );
                    }
                    match w.setting(*x).unwrap() {
                        Ok(s) => assert!(s >= v.closed() && s <= v.open()),
                        // a plate valve at a small flow throttles little
                        Err(short) => assert!(
                            short > 0.0
                                && (v.dp(w.flow, v.closed()) + short - w.valve_pa - x).abs() < 1e-6
                        ),
                    }
                }
            }
            // the bill lists the valves by the terminals
            for l in b.lines.iter().filter(|l| l.group == "Koncové prvky") {
                eprintln!("K: {} | {} | {:?}", l.name, l.qty, l.price);
                assert!(!l.name.contains("Systemair"), "{}", l.name);
            }
            let valves: f64 = b
                .lines
                .iter()
                .filter(|l| l.name.contains("Tanierový ventil"))
                .map(|l| l.qty)
                .sum();
            let terminals = doc
                .model()
                .iter()
                .filter(|e| matches!(&e.kind, ElementKind::Valve(v) if v.is_air_terminal()))
                .count();
            assert_eq!(valves, terminals as f64);
            // the starter house has a first floor over the ground floor's
            // ceiling: the extract runs there in heated space, bare
            assert!(!d
                .warnings
                .iter()
                .any(|w| w.contains("nevykurovaným podkrovím")));
            assert!(over_ceiling(doc.model())
                .iter()
                .all(|p| p.insulation_mm == 0.0));
        }
    }

    /// The VZO pipes of the design laid over the ceiling.
    fn over_ceiling(model: &Model) -> Vec<creabim_core::mep::Pipe> {
        model
            .iter()
            .filter(|e| e.name.starts_with(TAG))
            .filter_map(|e| match &e.kind {
                ElementKind::Pipe(p) if p.start.z > 2.0 && p.end.z > 2.0 && p.system == "VZO" => {
                    Some(p.clone())
                }
                _ => None,
            })
            .collect()
    }

    #[test]
    fn the_extract_lies_in_the_ceiling_s_insulation_where_it_has_some() {
        use creabim_core::{Assembly, AssemblyUse, Layer, LayerFunction, Material};
        // the starter house without its first floor, its ground floor's
        // ceilings a plasterboard, a foil and 370 mm of wool (as RD Baláž)
        let model = creabim_core::starter::starter_house();
        let first: Vec<ElementId> = model
            .iter()
            .filter(|e| match &e.kind {
                ElementKind::Room(r) => model.level(r.level).is_some_and(|l| l.elevation > 1.0),
                _ => false,
            })
            .map(|e| e.id)
            .collect();
        let mut doc = creabim_core::Document::from_model(model);
        doc.commit(Transaction::new("no first floor").remove_all_cascade(doc.model(), &first))
            .unwrap();
        let mat = |name: &str, lambda: f64| {
            Element::new(
                name,
                ElementKind::Material(Material {
                    lambda: Some(lambda),
                    ..Material::default()
                }),
            )
        };
        let (wool, foil, board) = (mat("vlna", 0.035), mat("PE", 0.35), mat("SDK", 0.25));
        let asm = Element::new(
            "Podhľad",
            ElementKind::Assembly(Assembly {
                usage: AssemblyUse::Ceiling,
                layers: vec![
                    Layer::new(LayerFunction::Insulation, Some(wool.id), 0.37),
                    Layer::new(LayerFunction::Membrane, Some(foil.id), 0.001),
                    Layer::new(LayerFunction::Finish, Some(board.id), 0.015),
                ],
                ..Assembly::default()
            }),
        );
        let asm_id = asm.id;
        let mut tx = Transaction::new("ceiling build-up")
            .insert(wool)
            .insert(foil)
            .insert(board)
            .insert(asm);
        let top = top_storey(doc.model()).unwrap();
        let mut height = None;
        for e in doc.model().iter() {
            if let ElementKind::Ceiling(c) = &e.kind {
                if c.level == top {
                    let mut e2 = e.clone();
                    if let ElementKind::Ceiling(c2) = &mut e2.kind {
                        c2.assembly = Some(asm_id);
                        height = Some(c2.height);
                    }
                    tx = tx.replace(e.clone(), e2);
                }
            }
        }
        doc.commit(tx).unwrap();
        let height = height.expect("a ceiling over the ground floor");
        let ho = heatloss::Opts::default();
        let d = design(doc.model(), &ho, &Opts::default());
        assert!(!d.attic_wrap);
        assert!(d.warnings.iter().any(|w| w.contains("leží na parozábrane")));
        // on the foil: its underside, the board and the foil, the hose's radius
        assert!(
            (d.z_extract - (height + 0.016 + 0.045)).abs() < 1e-9,
            "{}",
            d.z_extract
        );
        for c in &objects(&d, &Opts::default()) {
            let (tx, _) = creabim_core::objects::add_to_model(doc.model(), c);
            doc.commit(tx).unwrap();
        }
        let tx = apply(doc.model(), &d, &Opts::default());
        doc.commit(tx).unwrap();
        let over = over_ceiling(doc.model());
        assert!(over.iter().any(|p| p.pipe_type == "GP"));
        assert!(over.iter().all(|p| p.insulation_mm == 0.0));
        // a collar where a duct goes through the ceiling's vapour barrier
        let b = bill(doc.model());
        let collars: f64 = b
            .lines
            .iter()
            .filter(|l| l.name.starts_with("Manžeta EPDM"))
            .map(|l| l.qty)
            .sum();
        assert!(
            collars >= 1.0,
            "{:?}",
            b.lines.iter().map(|l| &l.name).collect::<Vec<_>>()
        );
        // round them the build-up's warm part: the air stays over its dew point
        let t = creabim_core::fireparams::parse(
            "#table vzorce\n#columns key\tvzorec\n\
             p_sat_plus\t610,5·exp(17,269·θ/(237,3+θ))\n\
             p_sat_minus\t610,5·exp(21,875·θ/(265,5+θ))\n",
        );
        let psat = crate::thermcheck::Psat::of(&t).unwrap();
        // (the starter house has the build-up only over three small rooms:
        // the hoses past them are taken as in the open attic)
        let rows =
            crate::ductinsul::check(doc.model(), &psat, -11.0, 20.0, 50.0, Default::default());
        let r = rows
            .iter()
            .find(|r| {
                r.system == "VZO"
                    && r.room
                        .as_deref()
                        .is_some_and(|x| x.starts_with("v strope nad"))
            })
            .expect("a hose in the ceiling's build-up");
        // θ = θi − (θi − θe)·(Rsi + R under the axis)/RT
        let rb = 0.10 + 0.015 / 0.25 + 0.001 / 0.35 + 0.045 / 0.035;
        let rt = 0.10 + 0.015 / 0.25 + 0.001 / 0.35 + 0.37 / 0.035 + 0.04;
        let ti = (r.t_around * rt + 11.0 * rb) / (rt - rb);
        assert!(
            [15.0, 20.0, 24.0].iter().any(|x| (ti - x).abs() < 1e-6),
            "{} → θi {ti}",
            r.t_around
        );
        assert!(r.t_around > psat.dew_point(20.0, 50.0), "{}", r.t_around);
    }

    #[test]
    fn the_extract_over_the_top_storey_is_wrapped_in_the_attic() {
        // the starter house without its first floor's rooms: over the
        // ground floor's ceiling is the cold attic (George 2026-12-15)
        let mut model = creabim_core::starter::starter_house();
        let first: Vec<ElementId> = model
            .iter()
            .filter(|e| match &e.kind {
                ElementKind::Room(r) => model.level(r.level).is_some_and(|l| l.elevation > 1.0),
                _ => false,
            })
            .map(|e| e.id)
            .collect();
        assert!(!first.is_empty());
        let mut doc = creabim_core::Document::from_model(model.clone());
        doc.commit(Transaction::new("no first floor").remove_all_cascade(doc.model(), &first))
            .unwrap();
        model = doc.model().clone();
        let d = design(&model, &heatloss::Opts::default(), &Opts::default());
        assert!(d
            .warnings
            .iter()
            .any(|w| w.contains("nevykurovaným podkrovím")));
        for c in &objects(&d, &Opts::default()) {
            let (tx, _) = creabim_core::objects::add_to_model(doc.model(), c);
            doc.commit(tx).unwrap();
        }
        let tx = apply(doc.model(), &d, &Opts::default());
        doc.commit(tx).unwrap();
        let over = over_ceiling(doc.model());
        assert!(over.iter().any(|p| p.pipe_type == "GP"));
        assert!(over
            .iter()
            .all(|p| p.insulation_mm == ATTIC_INSULATION_MM && p.insulation_set));
        // and the mat is in the bill for them too
        let b = bill(doc.model());
        let mat = b
            .lines
            .iter()
            .find(|l| l.source.contains("(č. R336030)"))
            .map_or(0.0, |l| l.qty);
        let gp_over: f64 = over
            .iter()
            .filter(|p| p.pipe_type == "GP")
            .map(|p| p.start.distance(p.end) * std::f64::consts::PI * 0.15)
            .sum();
        assert!(mat >= gp_over - 0.1, "{mat} < {gp_over}");
    }

    #[test]
    fn room_units_spread_clear_of_windows_never_at_one_place() {
        // RD Baláž living room: 4 units on a 10,3 m wall with windows
        let t = spread(10.3, &[(1.0, 2.5), (4.0, 7.0), (8.0, 9.6)], 4);
        assert_eq!(t.len(), 4);
        // as far apart as the clear stretches allow (evenly over the
        // clear length gave 0,45 m)
        for w in t.windows(2) {
            assert!(w[1] - w[0] > 0.85, "{t:?}");
        }
        for x in &t {
            assert!(*x >= 0.3 && *x <= 10.0, "{t:?}");
            assert!(
                ![(1.0, 2.5), (4.0, 7.0), (8.0, 9.6)]
                    .iter()
                    .any(|(p, q)| *x > p - 0.3 + 1e-9 && *x < q + 0.3 - 1e-9),
                "{t:?}"
            );
        }
        // no window: evenly over the wall
        let t = spread(4.6, &[], 2);
        assert!(
            (t[0] - 1.15).abs() < 1e-6 && (t[1] - 3.45).abs() < 1e-6,
            "{t:?}"
        );
    }

    #[test]
    fn room_units_keep_to_the_outer_wall_round_its_corners() {
        let model = creabim_core::starter::starter_house();
        let study = model
            .iter()
            .find(|e| matches!(&e.kind, ElementKind::Room(_)) && e.name.contains("Study"))
            .map(|e| e.id)
            .unwrap();
        let mut doc = creabim_core::Document::from_model(model);
        let before = doc.model().get(study).cloned().unwrap();
        let mut after = before.clone();
        if let ElementKind::Room(r) = &mut after.kind {
            r.decentral_hrv = true;
        }
        doc.commit(Transaction::new("dec").replace(before, after))
            .unwrap();
        let o = Opts {
            central: false,
            ..Opts::default()
        };
        let d = design(doc.model(), &heatloss::Opts::default(), &o);
        for c in &objects(&d, &o) {
            let (tx, _) = creabim_core::objects::add_to_model(doc.model(), c);
            doc.commit(tx).unwrap();
        }
        doc.commit(apply(doc.model(), &d, &o)).unwrap();
        let unit = doc
            .model()
            .iter()
            .find(|e| room_unit_of(doc.model(), e).is_some())
            .cloned()
            .unwrap();
        // as designed, it is where it belongs
        assert!(hug(doc.model(), &unit).is_none());
        let ElementKind::Object(ob) = &unit.kind else {
            unreachable!()
        };
        let edges: Vec<(DVec2, DVec2, DVec2)> = perimeter(doc.model(), ob.level)
            .into_iter()
            .filter(|(o, _)| {
                creabim_core::polygon::contains(
                    o,
                    ob.position
                        - DVec2::new(
                            -ob.rotation.to_radians().sin(),
                            ob.rotation.to_radians().cos(),
                        ) * 0.05,
                )
            })
            .flat_map(|(_, e)| e)
            .collect();
        let back = DVec2::new(
            -ob.rotation.to_radians().sin(),
            ob.rotation.to_radians().cos(),
        );
        // dragged into the room, off its wall and turned: back on it
        let mut off = unit.clone();
        if let ElementKind::Object(m) = &mut off.kind {
            m.position = ob.position - back * 0.5;
            m.rotation = ob.rotation + 37.0;
        }
        let h = hug(doc.model(), &off).unwrap();
        let ElementKind::Object(hb) = &h.kind else {
            unreachable!()
        };
        assert!(hb.position.distance(ob.position) < 1e-6, "{hb:?}");
        assert!((hb.rotation - ob.rotation.rem_euclid(360.0)).abs() < 1e-6);
        // to a wall square to its own: onto that one, turned to it, its
        // axis clear of the corners and windows
        let (a, b, n) = edges
            .iter()
            .copied()
            .filter(|(a, b, n)| n.dot(back).abs() < 1e-6 && a.distance(*b) > 1.2)
            .min_by(|x, y| {
                let m = |e: &(DVec2, DVec2, DVec2)| ((e.0 + e.1) / 2.0).distance(ob.position);
                m(x).total_cmp(&m(y))
            })
            .expect("a wall square to it");
        let mut moved = unit.clone();
        if let ElementKind::Object(m) = &mut moved.kind {
            m.position = (a + b) / 2.0 - n * 0.2;
        }
        let tx = Transaction::new("move").replace(unit.clone(), moved.clone());
        doc.commit(tx.clone()).unwrap();
        let follow = settle(doc.model(), &tx);
        doc.commit(follow).unwrap();
        let now = doc.model().get(unit.id).unwrap();
        let ElementKind::Object(nb) = &now.kind else {
            unreachable!()
        };
        let len = a.distance(b);
        let t = (nb.position - a).dot((b - a) / len);
        assert!((nb.position - a).perp_dot((b - a) / len).abs() < 1e-6);
        assert!(t >= ROOM_UNIT_CLEAR - 1e-6 && t <= len - ROOM_UNIT_CLEAR + 1e-6);
        let ws = window_spans(doc.model(), ob.level, a, b);
        for (s, e) in &ws {
            assert!(
                t <= s - ROOM_UNIT_CLEAR + 1e-6 || t >= e + ROOM_UNIT_CLEAR - 1e-6,
                "t {t} len {len} windows {ws:?}"
            );
        }
        assert!((nb.rotation - turn_to(n).rem_euclid(360.0)).abs() < 1e-6);
        let turned = (nb.rotation - ob.rotation).rem_euclid(180.0);
        assert!((turned - 90.0).abs() < 1e-6, "{turned}");
        // its hole went with it, through that wall
        let hole_at = doc.model().iter().any(|e| match &e.kind {
            ElementKind::Opening(op) if e.name == format!("{TAG} – prestup") => {
                match doc.model().get(op.host).map(|h| &h.kind) {
                    Some(ElementKind::Wall(w)) => {
                        let along = (w.end - w.start).normalize_or_zero();
                        let mid = w.start + along * (op.offset + op.width / 2.0);
                        (mid - nb.position).perp_dot(n).abs() < 0.01
                    }
                    _ => false,
                }
            }
            _ => false,
        });
        assert!(hole_at);
    }

    #[test]
    fn room_units_alone_go_in_pairs_without_a_central_unit() {
        let model = creabim_core::starter::starter_house();
        assert!(wants_central(&model));
        let study = model
            .iter()
            .find(|e| matches!(&e.kind, ElementKind::Room(_)) && e.name.contains("Study"))
            .map(|e| e.id)
            .unwrap();
        let mut doc = creabim_core::Document::from_model(model);
        let before = doc.model().get(study).cloned().unwrap();
        let mut after = before.clone();
        if let ElementKind::Room(r) = &mut after.kind {
            r.decentral_hrv = true;
        }
        doc.commit(Transaction::new("dec").replace(before, after))
            .unwrap();
        // rooms marked, no central unit placed: room units only
        assert!(!wants_central(doc.model()));
        let o = Opts {
            central: false,
            ..Opts::default()
        };
        let d = design(doc.model(), &heatloss::Opts::default(), &o);
        assert_eq!(d.unit, None);
        assert_eq!(d.flow, 0.0);
        assert!(d.branches.is_empty() && d.transfers.is_empty());
        assert_eq!(d.room_units.len(), 1);
        // a reversing pair, however small the need
        assert_eq!(d.room_units[0].places.len() % 2, 0);
        assert!(d.room_units[0].places.len() >= 2);
        for c in &objects(&d, &o) {
            let (tx, _) = creabim_core::objects::add_to_model(doc.model(), c);
            doc.commit(tx).unwrap();
        }
        doc.commit(apply(doc.model(), &d, &o)).unwrap();
        let r = recovery(doc.model());
        assert_eq!(r.central, 0);
        assert_eq!(r.room_units, d.room_units[0].places.len());
        assert_eq!(r.efficiency, Some(0.72));
    }

    #[test]
    fn room_unit_holes_follow_their_units() {
        let model = creabim_core::starter::starter_house();
        let study = model
            .iter()
            .find(|e| matches!(&e.kind, ElementKind::Room(_)) && e.name.contains("Study"))
            .map(|e| e.id)
            .unwrap();
        let mut doc = creabim_core::Document::from_model(model);
        let before = doc.model().get(study).cloned().unwrap();
        let mut after = before.clone();
        if let ElementKind::Room(r) = &mut after.kind {
            r.decentral_hrv = true;
        }
        doc.commit(Transaction::new("dec").replace(before, after))
            .unwrap();
        let o = Opts {
            central: false,
            ..Opts::default()
        };
        let d = design(doc.model(), &heatloss::Opts::default(), &o);
        for c in &objects(&d, &o) {
            let (tx, _) = creabim_core::objects::add_to_model(doc.model(), c);
            doc.commit(tx).unwrap();
        }
        doc.commit(apply(doc.model(), &d, &o)).unwrap();
        let holes = |m: &Model| -> Vec<(DVec2, f64)> {
            m.iter()
                .filter(|e| e.name == format!("{TAG} – prestup"))
                .filter_map(|e| match &e.kind {
                    ElementKind::Opening(op) => match m.get(op.host).map(|h| &h.kind) {
                        Some(ElementKind::Wall(w)) => {
                            let along = (w.end - w.start).normalize_or_zero();
                            Some((w.start + along * (op.offset + op.width / 2.0), op.sill))
                        }
                        _ => None,
                    },
                    _ => None,
                })
                .collect()
        };
        let n = holes(doc.model()).len();
        assert!(n >= 2);
        // as designed: nothing to change
        let none = settle(doc.model(), &Transaction::new("x"));
        assert!(none.ops.is_empty());
        // a unit moved 0,4 m along its wall: its hole goes with it
        let unit = doc
            .model()
            .iter()
            .find(|e| room_unit_of(doc.model(), e).is_some())
            .cloned()
            .unwrap();
        let ElementKind::Object(ob) = &unit.kind else {
            unreachable!()
        };
        let along = DVec2::new(
            ob.rotation.to_radians().cos(),
            ob.rotation.to_radians().sin(),
        );
        let to = ob.position + along * 0.4;
        let mut moved = unit.clone();
        if let ElementKind::Object(m) = &mut moved.kind {
            m.position = to;
        }
        let tx = Transaction::new("move").replace(unit.clone(), moved.clone());
        doc.commit(tx.clone()).unwrap();
        let follow = settle(doc.model(), &tx);
        assert_eq!(follow.ops.len(), 1);
        doc.commit(follow).unwrap();
        let hs = holes(doc.model());
        assert_eq!(hs.len(), n);
        assert!(
            hs.iter().any(|(p, _)| p.distance(to) < 0.3),
            "{hs:?} {to:?}"
        );
        assert!(!hs.iter().any(|(p, _)| p.distance(ob.position) < 0.05));
        // the unit taken away: so is its hole
        let tx = Transaction::new("del").remove_cascade(doc.model(), moved.id);
        doc.commit(tx.clone()).unwrap();
        doc.commit(settle(doc.model(), &tx)).unwrap();
        assert_eq!(holes(doc.model()).len(), n - 1);
    }

    #[test]
    fn room_units_and_outdoor_ducts_get_core_holes() {
        let mut model = creabim_core::starter::starter_house();
        let study = model
            .iter()
            .find(|e| matches!(&e.kind, ElementKind::Room(_)) && e.name.contains("Study"))
            .map(|e| e.id)
            .unwrap();
        let mut doc = creabim_core::Document::from_model(model.clone());
        let before = doc.model().get(study).cloned().unwrap();
        let mut after = before.clone();
        if let ElementKind::Room(r) = &mut after.kind {
            r.decentral_hrv = true;
        }
        doc.commit(Transaction::new("dec").replace(before, after))
            .unwrap();
        model = doc.model().clone();
        let o = Opts::default();
        let d = design(&model, &heatloss::Opts::default(), &o);
        assert_eq!(d.room_units.len(), 1);
        let n = d
            .noise
            .iter()
            .find(|n| d.rooms[n.room].name.contains("Study"))
            .unwrap();
        assert_eq!(n.limits, NOISE_B);
        assert_eq!(n.ok, Some(true));
        assert!(d.unit_wall.is_some());
        for c in &objects(&d, &o) {
            let (tx, _) = creabim_core::objects::add_to_model(doc.model(), c);
            doc.commit(tx).unwrap();
        }
        doc.commit(apply(doc.model(), &d, &o)).unwrap();
        let holes = doc
            .model()
            .iter()
            .filter(|e| e.name == format!("{TAG} – prestup"))
            .count();
        assert!(holes >= 3, "{holes}");
        // designing again replaces, not doubles
        let d2 = design(doc.model(), &heatloss::Opts::default(), &o);
        doc.commit(apply(doc.model(), &d2, &o)).unwrap();
        let again = doc
            .model()
            .iter()
            .filter(|e| e.name == format!("{TAG} – prestup"))
            .count();
        assert_eq!(holes, again);
        let b = bill(doc.model());
        assert!(b.lines.iter().any(|l| l.group == "Decentrálna rekuperácia"));
        // the energy assessment: the room units' recovered air, and the
        // central unit's supply terminals; ATREA's efficiency is not in
        // the catalogue, so no mixed efficiency is made up
        let r = recovery(doc.model());
        let units = d.room_units.iter().map(|u| u.places.len()).sum::<usize>();
        assert_eq!(r.room_units, units);
        assert_eq!(r.central, 1);
        let supply: f64 = d.branches.iter().filter(|b| b.supply).map(|b| b.flow).sum();
        assert!(r.flow > units as f64 * 25.0, "{r:?} {supply}");
        assert_eq!(r.efficiency, None);
        assert!(
            r.notes.iter().any(|n| n.contains("nie sú v katalógu")),
            "{r:?}"
        );
        // the room units alone: VENTO A50-1 W V.3, 25 m³/h, 8,5 W, η 0,72
        let ids: Vec<ElementId> = doc
            .model()
            .iter()
            .filter(|e| {
                creabim_core::objects::type_of(doc.model(), e)
                    .and_then(|t| t.catalogue.clone())
                    .is_some_and(|k| k.starts_with(UNIT_KEY))
            })
            .map(|e| e.id)
            .collect();
        let only = doc.model().clone();
        let mut only_doc = creabim_core::Document::from_model(only);
        only_doc
            .commit(Transaction::new("x").remove_all_cascade(only_doc.model(), &ids))
            .unwrap();
        let r = recovery(only_doc.model());
        assert_eq!(r.central, 0);
        assert_eq!(r.flow, units as f64 * 25.0);
        assert_eq!(r.efficiency, Some(0.72));
        assert_eq!(r.fan_w, Some(units as f64 * 8.5));
    }

    #[test]
    fn other_buildings_take_the_decrees_table_4() {
        assert_eq!(table4(RoomType::Bathroom), Some(10.0));
        assert_eq!(table4(RoomType::Living), None);
        let mut model = creabim_core::starter::starter_house();
        assert!(is_residential(&model));
        let o = Opts::default();
        let ho = heatloss::Opts::default();
        let home = design(&model, &ho, &o);
        let (id, mut p) = model
            .project_info()
            .map(|(e, p)| (e, p.clone()))
            .unwrap_or_default();
        p.building_use = "Office".into();
        let mut doc = creabim_core::Document::from_model(model.clone());
        if let Some(before) = doc.model().get(id).cloned() {
            let mut after = before.clone();
            if let ElementKind::Project(x) = &mut after.kind {
                *x = p;
            }
            doc.commit(Transaction::new("use").replace(before, after))
                .unwrap();
            model = doc.model().clone();
            assert!(!is_residential(&model));
            let office = design(&model, &ho, &o);
            let hall = |d: &Design| {
                d.rooms
                    .iter()
                    .find(|r| r.name.contains("Hall"))
                    .unwrap()
                    .need
            };
            assert!(hall(&office) > hall(&home));
        }
    }
}
