//! How a view shows the building to one trade: the architect's drawing
//! as it is, a "blind" drawing (outlines only: no dimensions, tags, notes,
//! section marks or wall fills) to hand to the other professions, and a services
//! drawing, where the building is that blind drawing in halftone and the
//! pipes, ducts and fixtures stand out over it. Pipes, ducts and wiring
//! show in the services drawing only.
//!
//! A mode is a set of a view's own settings (its drawing style, hidden
//! categories and category overrides), so everything it sets can still
//! be changed by hand afterwards.

use crate::graphics::DrawingStyle;
use crate::styles::Target;
use crate::visibility::Category;
use crate::View;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DisplayMode {
    /// The architect's drawing: hatches, dimensions, tags.
    Architecture,
    /// Outlines only, nothing written on it.
    Blind,
    /// The blind drawing in halftone under the services.
    Services,
}

/// What is written on a drawing rather than built.
pub const ANNOTATION: [Category; 4] = [
    Category::Dimensions,
    Category::Tags,
    Category::Notes,
    Category::SectionMarks,
];

/// The building itself: what a services drawing puts in halftone.
pub const BUILDING: [Category; 15] = [
    Category::Walls,
    Category::Slabs,
    Category::Doors,
    Category::Windows,
    Category::Columns,
    Category::Beams,
    Category::Roofs,
    Category::Stairs,
    Category::Railings,
    Category::Footings,
    Category::Ceilings,
    Category::Parts,
    Category::FreeMeshes,
    Category::Site,
    Category::Planting,
];

/// The line a blind drawing draws the building with, mm: the very thin
/// pen (George 2026-11-22: in a trade's drawing walls, windows and
/// fixtures very thin, in their architecture line types).
pub const THIN: f64 = 0.10;

/// The line a trade's drawing draws its own equipment with, mm: the
/// medium pen (LinePen::Thick).
pub const OWN_EQUIPMENT: f64 = 0.20;

impl DisplayMode {
    pub const ALL: [DisplayMode; 3] = [
        DisplayMode::Architecture,
        DisplayMode::Blind,
        DisplayMode::Services,
    ];

    pub fn label(self) -> &'static str {
        match self {
            DisplayMode::Architecture => "Architecture",
            DisplayMode::Blind => "Blind drawing",
            DisplayMode::Services => "Services over a blind drawing",
        }
    }

    pub fn hint(self) -> &'static str {
        match self {
            DisplayMode::Architecture => {
                "Hatches, dimensions, tags and notes, as the architect draws it"
            }
            DisplayMode::Blind => {
                "Outlines only: no dimensions, tags, notes, room names or wall fills"
            }
            DisplayMode::Services => {
                "The building in halftone outlines, pipes, ducts and fixtures in full over it"
            }
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            DisplayMode::Architecture => "architecture",
            DisplayMode::Blind => "blind",
            DisplayMode::Services => "services",
        }
    }

    pub fn from_id(s: &str) -> Option<DisplayMode> {
        DisplayMode::ALL.into_iter().find(|m| m.id() == s)
    }

    /// The mode `view` is in, by what it shows.
    pub fn of(view: &View) -> DisplayMode {
        if view.graphics.drawing_style != DrawingStyle::Clean {
            return DisplayMode::Architecture;
        }
        let halftone = view
            .look
            .overrides
            .iter()
            .any(|o| o.target == Target::Category(Category::Walls) && o.halftone);
        if halftone {
            DisplayMode::Services
        } else if ANNOTATION.iter().all(|c| view.hidden.hides_category(*c))
            // a blind plan that writes its own dimensions, tags and notes:
            // another profession's of annex 24 (BLZ, EPS…, George
            // 2026-12-09), the building under it as in any blind plan
            || (view.hidden.hides_category(Category::SectionMarks)
                && view.hidden.hides_category(Category::Pipes)
                && view.room_tags == Some(false))
        {
            DisplayMode::Blind
        } else {
            DisplayMode::Architecture
        }
    }

    /// A services drawing kept its dimensions, tags and notes hidden
    /// before the trades dimensioned their own drawings: shows them
    /// again. True when `view` changed.
    pub fn show_own_annotation(view: &mut View) -> bool {
        let own = [Category::Dimensions, Category::Tags, Category::Notes];
        if DisplayMode::of(view) != DisplayMode::Services
            || !own.iter().all(|c| view.hidden.hides_category(*c))
        {
            return false;
        }
        for c in own {
            view.hidden.set_category(c, false);
        }
        true
    }

    /// A services drawing named for a trade ("Pôdorys 1. NP ZTI") from
    /// before its trade was set: that trade's. True when `view` changed.
    pub fn trade_by_name(view: &mut View, name: &str) -> bool {
        if view.trade.is_some()
            || view.coordination
            || DisplayMode::of(view) != DisplayMode::Services
        {
            return false;
        }
        let t = match name.rsplit(' ').next() {
            Some("ZTI") => Trade::Plumbing,
            Some("VYK") => Trade::Heating,
            Some("VZT") => Trade::Ventilation,
            Some("ELI") => Trade::Electrical,
            Some("MED" | "MPL") => Trade::MedGas,
            _ => return false,
        };
        view.trade = Some(t);
        true
    }

    /// A blind or services drawing from before its building was drawn in
    /// the very thin pen (cut and seen, George 2026-11-22): brought to it.
    /// True when `view` changed.
    pub fn thin_building(view: &mut View) -> bool {
        if DisplayMode::of(view) == DisplayMode::Architecture {
            return false;
        }
        let thin = Some(crate::styles::Weight::Mm(THIN));
        let mut changed = false;
        for c in BUILDING {
            let o = view.look.override_mut(Target::Category(c));
            if o.cut_weight != thin || o.weight != thin {
                o.cut_weight = thin;
                o.weight = thin;
                changed = true;
            }
        }
        view.look.tidy();
        // a trade's drawing numbers its rooms
        if DisplayMode::of(view) == DisplayMode::Services && view.room_tags == Some(false) {
            view.room_tags = None;
            changed = true;
        }
        changed
    }

    /// Put `view` in this mode.
    pub fn apply(self, view: &mut View) {
        let blind = self != DisplayMode::Architecture;
        view.coordination = false;
        view.graphics.drawing_style = if blind {
            DrawingStyle::Clean
        } else {
            DrawingStyle::Technical
        };
        view.graphics.below_fill = !blind;
        // what is written on a drawing belongs to its view: the trade's
        // drawing shows its own dimensions, tags and notes, never the
        // architect's
        for c in ANNOTATION {
            let hide = match self {
                DisplayMode::Architecture => false,
                DisplayMode::Blind => true,
                DisplayMode::Services => c == Category::SectionMarks,
            };
            view.hidden.set_category(c, hide);
        }
        // pipes, ducts and wiring are the trades' to draw
        view.hidden
            .set_category(Category::Pipes, self != DisplayMode::Services);
        // rooms stay to be picked; their names go (a trade's drawing
        // keeps their numbers, George 2026-11-22)
        view.room_tags = (self == DisplayMode::Blind).then_some(false);
        if blind {
            view.room_colours = false;
        }
        // the building in one very thin line, cut or seen; under services
        // lighter
        for c in BUILDING {
            let o = view.look.override_mut(Target::Category(c));
            o.cut_weight = blind.then_some(crate::styles::Weight::Mm(THIN));
            o.weight = blind.then_some(crate::styles::Weight::Mm(THIN));
            o.halftone = self == DisplayMode::Services;
        }
        view.look.tidy();
    }
}

/// What a drawing is for, as its view's settings pick it: the
/// architect's, a blind one, one trade's, all the trades', or the
/// coordination of them all.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Purpose {
    Architecture,
    Blind,
    Trade(Trade),
    /// Every trade's pipes, each system in its own colour.
    Services,
    /// Everything, each trade in one colour of its own.
    Coordination,
    /// The structural engineer's (Statika): only what carries, its
    /// lintels and ring beams marked by position.
    Structural,
    /// The fire safety design's (PBS): the architect's drawing with the
    /// fire zones' boundaries and codes, the fire resistance asked of
    /// the walls and the escape routes (George 2026-12-04).
    FireSafety,
}

impl Purpose {
    pub fn all() -> Vec<Purpose> {
        let mut v = vec![Purpose::Architecture, Purpose::Blind];
        v.extend(Trade::ALL.map(Purpose::Trade));
        v.extend([
            Purpose::Services,
            Purpose::Coordination,
            Purpose::Structural,
            Purpose::FireSafety,
        ]);
        v
    }

    pub fn label(self) -> &'static str {
        match self {
            Purpose::Architecture => "Architecture",
            Purpose::Blind => "Blind drawing",
            Purpose::Trade(t) => t.label(),
            Purpose::Services => "All trades",
            Purpose::Coordination => "Coordination",
            Purpose::Structural => "Structural (STA)",
            Purpose::FireSafety => "Fire safety (PBS)",
        }
    }

    pub fn of(view: &View) -> Purpose {
        if view.structural {
            return Purpose::Structural;
        }
        match (DisplayMode::of(view), view.trade) {
            (DisplayMode::Architecture, _) if view.fire_zones => Purpose::FireSafety,
            // a trade's site plan: the architect's drawing of the plot with
            // the trade's own dimensions (George 2026-12-30)
            (DisplayMode::Architecture, Some(t)) if view.graphics.range.is_site() => {
                Purpose::Trade(t)
            }
            (DisplayMode::Architecture, _) => Purpose::Architecture,
            (DisplayMode::Blind, _) => Purpose::Blind,
            (DisplayMode::Services, _) if view.coordination => Purpose::Coordination,
            (DisplayMode::Services, Some(t)) => Purpose::Trade(t),
            (DisplayMode::Services, None) => Purpose::Services,
        }
    }

    pub fn apply(self, view: &mut View) {
        match self {
            Purpose::Architecture | Purpose::Structural | Purpose::FireSafety => {
                DisplayMode::Architecture.apply(view)
            }
            Purpose::Blind => DisplayMode::Blind.apply(view),
            _ => DisplayMode::Services.apply(view),
        }
        view.structural = self == Purpose::Structural;
        // the fire drawing is the one with the fire zones
        view.fire_zones = self == Purpose::FireSafety;
        // the structural drawing: no rooms, furniture, doors' and
        // windows' symbols (their openings stay as gaps)
        if view.structural {
            view.room_tags = Some(false);
            view.room_colours = false;
        } else if view.room_tags == Some(false)
            && DisplayMode::of(view) == DisplayMode::Architecture
        {
            view.room_tags = None;
        }
        view.trade = match self {
            Purpose::Trade(t) => Some(t),
            _ => None,
        };
        view.coordination = self == Purpose::Coordination;
    }
}

/// The room tags a trade's floor plans lack: each room tagged in the
/// architecture plan of its storey is tagged in every trade's plan of
/// that storey as there, at the same place and with the same fields
/// (George 2026-11-23: a trade's drawing keeps the rooms and their
/// tags as the architecture shows them). A room the architecture plan
/// leaves untagged stays so.
pub fn trade_room_tags(model: &crate::Model) -> Vec<crate::Element> {
    use crate::{ElementKind, ViewKind};
    let plan_of = |v: &View| match v.kind {
        ViewKind::Plan { level, .. } if v.callout.is_none() && v.graphics.range.is_storey() => {
            Some(level)
        }
        _ => None,
    };
    let room =
        |id: crate::ElementId| matches!(model.get(id).map(|e| &e.kind), Some(ElementKind::Room(_)));
    // the tags of rooms by view
    let mut tags: std::collections::HashMap<crate::ElementId, Vec<&crate::Tag>> =
        std::collections::HashMap::new();
    for e in model.iter() {
        if let ElementKind::Tag(t) = &e.kind {
            if room(t.host) {
                tags.entry(t.view).or_default().push(t);
            }
        }
    }
    let mut out = vec![];
    for e in model.iter() {
        let ElementKind::View(v) = &e.kind else {
            continue;
        };
        // a trade's plan, or the fire safety plan (PBS)
        let Some(level) = plan_of(v).filter(|_| {
            DisplayMode::of(v) == DisplayMode::Services || Purpose::of(v) == Purpose::FireSafety
        }) else {
            continue;
        };
        // the storey's architecture plan with the most rooms tagged
        let source = model
            .iter()
            .filter(|a| match &a.kind {
                ElementKind::View(av) => {
                    plan_of(av) == Some(level) && Purpose::of(av) == Purpose::Architecture
                }
                _ => false,
            })
            .max_by_key(|a| tags.get(&a.id).map_or(0, Vec::len));
        let Some(source) = source.and_then(|a| tags.get(&a.id)) else {
            continue;
        };
        let have: std::collections::HashSet<crate::ElementId> = tags
            .get(&e.id)
            .map(|ts| ts.iter().map(|t| t.host).collect())
            .unwrap_or_default();
        let mut done = std::collections::HashSet::new();
        for t in source {
            if have.contains(&t.host) || !done.insert(t.host) {
                continue;
            }
            let mut copy = (*t).clone();
            copy.view = e.id;
            out.push(crate::Element::new("Room tag", ElementKind::Tag(copy)));
        }
    }
    out
}

/// The trade a services drawing is for: it shows that trade's pipes and
/// equipment only (ZTI and VYK plans of one storey differ by it).
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Trade {
    /// Water, drainage, fire water and gas (ZTI, PLY).
    Plumbing,
    /// Heating and cooling (VYK).
    Heating,
    /// Ventilation (VZT).
    Ventilation,
    /// Medical gases.
    MedGas,
    /// Wiring: sockets, lights, boards (ELI).
    Electrical,
}

impl Trade {
    pub const ALL: [Trade; 5] = [
        Trade::Plumbing,
        Trade::Heating,
        Trade::Ventilation,
        Trade::MedGas,
        Trade::Electrical,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Trade::Plumbing => "Plumbing and gas (ZTI)",
            Trade::Heating => "Heating and cooling (VYK)",
            Trade::Ventilation => "Ventilation (VZT)",
            Trade::MedGas => "Medical gases",
            Trade::Electrical => "Electrical (ELI)",
        }
    }

    /// The trade's colour in a coordination drawing.
    pub fn colour(self) -> [f32; 3] {
        match self {
            Trade::Plumbing => [0.10, 0.40, 0.90],
            Trade::Heating => [0.85, 0.15, 0.10],
            Trade::Ventilation => [0.10, 0.60, 0.25],
            Trade::MedGas => [0.60, 0.20, 0.75],
            Trade::Electrical => [0.95, 0.55, 0.0],
        }
    }

    /// The trade that draws pipes of the system `kind`.
    pub fn of_system(kind: crate::mep::SystemKind) -> Trade {
        Trade::ALL
            .into_iter()
            .find(|t| t.shows(kind))
            .unwrap_or(Trade::Plumbing)
    }

    /// Does its drawing show pipes of the system `kind`?
    pub fn shows(self, kind: crate::mep::SystemKind) -> bool {
        use crate::mep::SystemKind as K;
        match kind {
            K::ColdWater
            | K::HotWater
            | K::Circulation
            | K::Sanitary
            | K::Storm
            | K::FireWater
            | K::Gas => self == Trade::Plumbing,
            K::HeatingSupply
            | K::HeatingReturn
            | K::CoolingSupply
            | K::CoolingReturn
            | K::Flue
            | K::Refrigerant => self == Trade::Heating,
            K::AirSupply | K::AirExhaust => self == Trade::Ventilation,
            K::MedGas => self == Trade::MedGas,
            K::Other => true,
        }
    }

    /// Is the object `e` this trade's equipment, drawn in its drawing in
    /// the medium pen: sanitary ware and drains for plumbing, heaters and
    /// heat sources for heating, air terminals and units for ventilation,
    /// devices and lights for electrical, supply units for medical gases.
    pub fn owns(self, model: &crate::Model, e: &crate::Element) -> bool {
        use crate::objects::ObjectCategory as C;
        let Some(t) = crate::objects::type_of(model, e) else {
            return false;
        };
        // a room heat recovery unit is the ventilation's alone, whatever
        // its IFC class
        if is_room_hrv(t) {
            return self == Trade::Ventilation;
        }
        // so is the central unit and its duct box, though IFC calls the
        // unit unitary equipment as it does a heat pump (its bill and
        // colour: George 2026-12-16)
        if t.catalogue
            .as_deref()
            .is_some_and(|k| k.starts_with(VZT_KEY))
        {
            return self == Trade::Ventilation;
        }
        let class = t.ifc.class.to_ascii_lowercase();
        let family = crate::fixture::family_of_type(t);
        let heat = family.is_some_and(|f| {
            crate::fixture::is_heating(f)
                || crate::fixture::is_cooling(f)
                || crate::fixture::is_manifold(f)
        }) || matches!(
            class.as_str(),
            "ifcspaceheater" | "ifcboiler" | "ifcunitaryequipment" | "ifccoil" | "ifcpump"
        );
        let air = matches!(
            class.as_str(),
            "ifcairterminal" | "ifcfan" | "ifcairtoairheatrecovery" | "ifcductsilencer"
        );
        match self {
            Trade::Plumbing => {
                (family.is_some() && !heat)
                    || t.fire.as_ref().is_some_and(|f| f.is_hose())
                    || matches!(t.category, C::Plumbing | C::Toilet)
                    || matches!(class.as_str(), "ifcsanitaryterminal" | "ifcwasteterminal")
            }
            Trade::Heating => heat,
            Trade::Ventilation => air,
            Trade::Electrical => matches!(t.category, C::Electrical | C::Lighting),
            Trade::MedGas => t.category == C::Medical,
        }
    }

    /// Does its drawing show the element `id`: what belongs to this trade,
    /// the building all trades draw over and the plant every trade shows
    /// ([`belongs`]); not another trade's pipes, devices and marks.
    pub fn shows_element(self, model: &crate::Model, id: crate::ElementId) -> bool {
        match belongs_id(model, id) {
            // another trade's device fed with electricity (a fan, a room
            // unit, a humidifier): the electrician's drawings show it too,
            // where its supply goes (George 2026-12-17)
            Belongs::Trade(t) | Belongs::Device(t) if t != self && self == Trade::Electrical => {
                model.get(id).is_some_and(|e| {
                    crate::electrical::device_kind(model, e).is_some_and(|k| k.is_load())
                })
            }
            Belongs::Trade(t) | Belongs::Device(t) => t == self,
            Belongs::Building | Belongs::Plant => true,
            Belongs::Architect => false,
            // a hose system: its fire main is the plumber's
            Belongs::Fire { hose } => hose && self == Trade::Plumbing,
        }
    }
}

/// The pipes' outlets to the open air, as anyone sees them on the building
/// from outside: an exhaust hood on the roof or a wall, a sewer stack's
/// vent head, each with the pipe it ends. The architect's elevations and
/// every roof plan show them, whoever's they are (George 2026-12-05: the
/// exhaust hood in the elevations and in the ASR and ZTI roofs).
pub fn outside_outlets(model: &crate::Model) -> std::collections::HashSet<crate::ElementId> {
    let mut out = std::collections::HashSet::new();
    for e in model.iter() {
        if let crate::ElementKind::Valve(v) = &e.kind {
            if is_outside_outlet(&v.kind) {
                out.insert(e.id);
                out.insert(v.pipe);
            }
        }
    }
    out
}

/// Is a valve of this kind an outlet to the open air ([`outside_outlets`])?
pub fn is_outside_outlet(kind: &str) -> bool {
    matches!(kind, "vyfukVzt" | "hlavica")
}

/// Whose drawings an element is drawn in (George 2026-11-27: "väčšina
/// nakresleného patrí iba pre tú profesiu, v ktorej je to kreslené; iba
/// koordinačný výkres zobrazí všetky profesie pokope; technologické
/// zariadenia s viacerými vstupmi a výstupmi musia byť zobrazené aj v iných
/// profesiách").
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Belongs {
    /// The building, its furniture and its sanitary ware: every drawing.
    Building,
    /// One trade's alone: its pipes, ducts, what is on them, its terminals
    /// and devices (radiators, vents, sockets, drains, medical rails…).
    /// Only that trade's drawings and the coordination show it.
    Trade(Trade),
    /// A piece of plant with several inputs and outputs (a heat pump's
    /// units, a boiler, a cylinder or tank, a water heater, a heat
    /// recovery unit, a manifold, a pump, the electrical distribution
    /// board): every drawing, the architect's too.
    Plant,
    /// One trade's device the architect's drawings show as well, but no
    /// other trade's: a decentral (room) heat recovery unit is the
    /// ventilation's and the architect's, not the plumber's (George
    /// 2026-12-06: "prvky decentralnej rekuperácie sa majú zobrazovať iba
    /// vo VZT a v ASR, ZTI nepotrebuje vidieť prvky decentralnej
    /// rekuperácie").
    Device(Trade),
    /// The architect's alone, which no trade's drawing shows: a
    /// penetration drawn in the architect's drawings (George 2026-12-12:
    /// "v ZTI nechcem vidieť prestup z VZT a ASR"). The architect's and
    /// the structural engineer's drawings and the coordination show it.
    Architect,
    /// Fire equipment (an extinguisher, a hose reel, a wall hydrant): the
    /// fire safety plans (PBS) and the coordination show it, a hose
    /// system the plumber's drawings too (its fire main); no other
    /// drawing (George 2026-12-15).
    Fire { hose: bool },
}

impl Belongs {
    /// Is it left out of an architect's or structural drawing that is no
    /// fire safety plan: a trade's, or fire equipment.
    pub fn off_building_drawing(self, fire_plan: bool) -> bool {
        match self {
            Belongs::Trade(_) => true,
            Belongs::Fire { .. } => !fire_plan,
            _ => false,
        }
    }
}

/// The name the heat recovery design gives the holes it makes for its
/// ducts and room units (`recuperation::hole`): the ventilation's
/// penetrations.
pub const HRV_HOLE_NAME: &str = "Rekuperácia – prestup";

/// Whose a penetration is, `p` the way it is set up, `name` the
/// element's: the trade it was drawn in, else the heat recovery's
/// holes the ventilation's, else the architect's. Each trade's drawing
/// shows its own penetrations alone, the architect's shows them all.
fn penetration_belongs(p: Option<&crate::Penetration>, name: &str) -> Belongs {
    match penetration_trade(p, name) {
        Some(t) => Belongs::Device(t),
        None => Belongs::Architect,
    }
}

/// The trade a penetration is, `p` the way it is set up, `name` the
/// element's; none, the architect's ([`penetration_belongs`]).
pub fn penetration_trade(p: Option<&crate::Penetration>, name: &str) -> Option<Trade> {
    p.and_then(|p| p.trade)
        .or_else(|| (name == HRV_HOLE_NAME).then_some(Trade::Ventilation))
}

/// The catalogue key every decentral (room) heat recovery unit's type
/// starts with, `vzt/dec/<code>`.
pub const ROOM_HRV_KEY: &str = "vzt/dec/";

/// What the catalogue keys of the ventilation's own units begin with
/// (central unit, duct box, room unit).
pub const VZT_KEY: &str = "vzt/";

/// Is the object type `t` a decentral (room) heat recovery unit, one
/// through the outer wall of its room ([`Belongs::Device`])?
pub fn is_room_hrv(t: &crate::objects::ObjectType) -> bool {
    t.catalogue
        .as_deref()
        .is_some_and(|k| k.starts_with(ROOM_HRV_KEY))
}

/// Is the object type `t` a piece of plant ([`Belongs::Plant`])?
pub fn is_plant(t: &crate::objects::ObjectType) -> bool {
    // a room unit is no central plant, though IFC calls it unitary
    // equipment as it does a heat pump
    if is_room_hrv(t) {
        return false;
    }
    let class = t.ifc.class.to_ascii_lowercase();
    let family = crate::fixture::family_of_type(t);
    if family.is_some_and(crate::fixture::is_manifold) {
        return true;
    }
    // a fan-coil is a terminal on the chilled water, as a radiator is
    if family.is_some_and(crate::fixture::is_cooling) {
        return false;
    }
    matches!(
        class.as_str(),
        "ifcboiler"
            | "ifctank"
            | "ifcunitaryequipment"
            | "ifcairtoairheatrecovery"
            | "ifcpump"
            | "ifcchiller"
            | "ifcheatexchanger"
            | "ifcelectricwaterheater"
    )
}

/// Whose drawings the element `id` is drawn in; a tag goes with what it
/// marks.
pub fn belongs_id(model: &crate::Model, id: crate::ElementId) -> Belongs {
    match model.get(id) {
        Some(e) => match &e.kind {
            crate::ElementKind::Tag(t) if t.host != id => match model.get(t.host) {
                Some(h) if !matches!(h.kind, crate::ElementKind::Tag(_)) => belongs(model, h),
                _ => Belongs::Building,
            },
            _ => belongs(model, e),
        },
        None => Belongs::Building,
    }
}

/// Whose drawings the element `e` is drawn in.
pub fn belongs(model: &crate::Model, e: &crate::Element) -> Belongs {
    use crate::objects::ObjectCategory as C;
    use crate::ElementKind;
    let of_pipe = |id: crate::ElementId| match model.get(id).map(|e| &e.kind) {
        Some(ElementKind::Pipe(p)) => Some(Belongs::Trade(Trade::of_system(p.kind()))),
        _ => None,
    };
    match &e.kind {
        ElementKind::Pipe(p) => Belongs::Trade(Trade::of_system(p.kind())),
        ElementKind::Valve(v) => of_pipe(v.pipe).unwrap_or(Belongs::Building),
        ElementKind::Circuit(_) => Belongs::Trade(Trade::Electrical),
        ElementKind::Object(_) => {
            let Some(t) = crate::objects::type_of(model, e) else {
                return Belongs::Building;
            };
            if let Some(f) = &t.fire {
                return Belongs::Fire { hose: f.is_hose() };
            }
            if is_room_hrv(t) {
                return Belongs::Device(Trade::Ventilation);
            }
            if is_plant(t) {
                return Belongs::Plant;
            }
            // a bathroom's towel radiator: the architect's drawings show it
            // too, no other radiator (George 2026-11-29)
            if matches!(
                t.catalogue
                    .as_deref()
                    .and_then(crate::catalogue::radiators::Heater::of_key),
                Some(crate::catalogue::radiators::Heater::Towel(_))
            ) {
                return Belongs::Plant;
            }
            let class = t.ifc.class.to_ascii_lowercase();
            let family = crate::fixture::family_of_type(t);
            // sanitary ware and appliances are the architect's fixtures;
            // a floor drain and an outside tap are the plumber's
            if let Some(f) = family {
                if crate::fixture::is_sanitary(f) {
                    return if matches!(f, "Podlahová vpusť" | "Výtokový ventil") {
                        Belongs::Trade(Trade::Plumbing)
                    } else {
                        Belongs::Building
                    };
                }
            }
            if class == "ifcsanitaryterminal" || matches!(t.category, C::Toilet) {
                return Belongs::Building;
            }
            // the distribution board: in the architect's drawings too
            // (George 2026-11-27)
            let device = crate::electrical::device_kind(model, e);
            if device == Some(crate::electrical::DeviceKind::Board) {
                return Belongs::Plant;
            }
            // sockets, switches, lights, low current; not the appliances
            // (a fridge, a cooker), which are furniture
            if device.is_some_and(|k| k != crate::electrical::DeviceKind::Appliance) {
                return Belongs::Trade(Trade::Electrical);
            }
            for trade in [Trade::Heating, Trade::Ventilation, Trade::MedGas] {
                if trade.owns(model, e) {
                    return Belongs::Trade(trade);
                }
            }
            if class == "ifcwasteterminal" || class == "ifcvalve" || t.category == C::Plumbing {
                return Belongs::Trade(Trade::Plumbing);
            }
            Belongs::Building
        }
        // a penetration (prestup) through a wall or a slab: its trade's
        // and the architect's
        ElementKind::Opening(o) if o.is_penetration() => {
            penetration_belongs(o.penetration.as_ref(), &e.name)
        }
        ElementKind::Shaft(s) if s.penetration.as_ref().is_some_and(|p| !p.hole_only) => {
            penetration_belongs(s.penetration.as_ref(), &e.name)
        }
        _ => Belongs::Building,
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_towel_radiator_shows_in_the_architects_drawings_a_panel_does_not() {
        use crate::catalogue::radiators::{Panel, PanelKind};
        use crate::catalogue::towels::TowelRail;
        let mut doc = crate::Document::from_model(crate::sample::sample_house());
        let level = doc.model().levels().next().unwrap().0.id;
        let mut put = |c: &crate::objects::CatalogueObject| {
            let (tx, t) = crate::objects::add_to_model(doc.model(), c);
            doc.commit(tx).unwrap();
            let e = crate::objects::instance(t, "R", level, glam::DVec2::new(1.0, 1.0), 0.0);
            let id = e.id;
            doc.commit(crate::Transaction::new("r").insert(e)).unwrap();
            id
        };
        let towel = put(&TowelRail {
            height: 1220,
            length: 500,
            range: 0,
        }
        .object());
        let panel = put(&Panel {
            kind: PanelKind::ALL[2],
            height: 600,
            length: 1000,
            range: 0,
        }
        .object());
        let m = doc.model();
        assert_eq!(super::belongs_id(m, towel), super::Belongs::Plant);
        assert_eq!(
            super::belongs_id(m, panel),
            super::Belongs::Trade(super::Trade::Heating)
        );
    }

    #[test]
    fn a_room_heat_recovery_unit_shows_in_vzt_and_asr_not_in_zti() {
        let mut doc = crate::Document::from_model(crate::sample::sample_house());
        let level = doc.model().levels().next().unwrap().0.id;
        let mut put = |c: &crate::objects::CatalogueObject| {
            let (tx, t) = crate::objects::add_to_model(doc.model(), c);
            doc.commit(tx).unwrap();
            let e = crate::objects::instance(t, "U", level, glam::DVec2::new(1.0, 1.0), 0.0);
            let id = e.id;
            doc.commit(crate::Transaction::new("u").insert(e)).unwrap();
            id
        };
        let room = put(&crate::catalogue::services::room_hrv(
            "vzt/dec/A50-1",
            "Blauberg VENTO Expert A50-1 W V.3",
            0.16,
            0.45,
            2.0,
        ));
        let central = put(&crate::catalogue::services::hrv_unit(
            "vzt/rek/duplex",
            "ATREA DUPLEX",
            0.6,
            0.4,
            0.7,
            false,
            None,
        ));
        let m = doc.model();
        assert_eq!(
            super::belongs_id(m, room),
            super::Belongs::Device(super::Trade::Ventilation)
        );
        assert!(super::Trade::Ventilation.shows_element(m, room));
        for t in [
            super::Trade::Plumbing,
            super::Trade::Heating,
            super::Trade::Electrical,
        ] {
            assert!(!t.shows_element(m, room));
        }
        let e = m.get(room).unwrap();
        assert!(super::Trade::Ventilation.owns(m, e));
        assert!(!super::Trade::Heating.owns(m, e));
        // the central unit stays plant, every drawing shows it
        assert_eq!(super::belongs_id(m, central), super::Belongs::Plant);
    }

    /// Each trade's drawings show its own penetrations alone: the heat
    /// recovery's holes the ventilation's, one drawn in ZTI the
    /// plumbing's, one drawn in the architect's drawings no trade's
    /// (George 2026-12-12: "v ZTI nechcem vidieť prestup z VZT a ASR").
    #[test]
    fn each_trade_shows_its_own_penetrations() {
        let mut m = crate::sample::sample_house();
        let wall = m
            .iter()
            .find(|e| matches!(e.kind, crate::ElementKind::Wall(_)))
            .unwrap()
            .id;
        let hole = |name: &str, trade: Option<super::Trade>, sill: f64| {
            crate::Element::new(
                name,
                crate::ElementKind::Opening(crate::Opening {
                    host: wall,
                    kind: crate::OpeningKind::Hole,
                    offset: 0.5,
                    sill,
                    width: 0.18,
                    height: 0.18,
                    penetration: trade.map(|t| crate::Penetration {
                        trade: Some(t),
                        ..Default::default()
                    }),
                    niche_depth: None,
                    head: None,
                    garage: None,
                    material: None,
                    frame: Default::default(),
                    flip_hand: false,
                    flip_facing: false,
                    no_outer_sill: false,
                    no_inner_sill: false,
                    threshold: false,
                    threshold_material: None,
                    setback: None,
                    reveal: None,
                    division: None,
                    door: None,
                    texts: None,
                    performance: None,
                }),
            )
        };
        let vzt = hole(super::HRV_HOLE_NAME, None, 2.0);
        let zti = hole("Penetration", Some(super::Trade::Plumbing), 1.0);
        let asr = hole("Penetration", None, 1.0);
        // a passage to the floor is no penetration: every drawing
        let mut gap = hole("Opening", None, 0.0);
        if let crate::ElementKind::Opening(o) = &mut gap.kind {
            o.height = 2.0;
            o.width = 0.9;
        }
        let ids = [vzt.id, zti.id, asr.id, gap.id];
        for e in [vzt, zti, asr, gap] {
            m.insert(e).unwrap();
        }
        use super::{Belongs, Trade};
        assert_eq!(belongs_id(&m, ids[0]), Belongs::Device(Trade::Ventilation));
        assert_eq!(belongs_id(&m, ids[1]), Belongs::Device(Trade::Plumbing));
        assert_eq!(belongs_id(&m, ids[2]), Belongs::Architect);
        assert_eq!(belongs_id(&m, ids[3]), Belongs::Building);
        assert!(Trade::Ventilation.shows_element(&m, ids[0]));
        assert!(!Trade::Plumbing.shows_element(&m, ids[0]));
        assert!(Trade::Plumbing.shows_element(&m, ids[1]));
        assert!(!Trade::Heating.shows_element(&m, ids[1]));
        for t in Trade::ALL {
            assert!(!t.shows_element(&m, ids[2]));
            assert!(t.shows_element(&m, ids[3]));
        }
    }

    use super::*;
    use crate::{ElementKind, ViewKind};

    fn plan() -> View {
        let m = crate::sample::sample_house();
        let v = m
            .iter()
            .find_map(|e| match &e.kind {
                ElementKind::View(v) if matches!(v.kind, ViewKind::Plan { .. }) => Some(v.clone()),
                _ => None,
            })
            .unwrap();
        v
    }

    #[test]
    fn a_blind_drawing_is_outlines_with_nothing_written_on_it() {
        let mut v = plan();
        assert_eq!(DisplayMode::of(&v), DisplayMode::Architecture);
        DisplayMode::Blind.apply(&mut v);
        assert_eq!(DisplayMode::of(&v), DisplayMode::Blind);
        assert_eq!(v.graphics.drawing_style, DrawingStyle::Clean);
        assert!(v.hidden.hides_category(Category::Dimensions));
        assert!(v.hidden.hides_category(Category::Pipes));
        // walls in one thin line, not halftone
        let walls = v
            .look
            .overrides
            .iter()
            .find(|o| o.target == Target::Category(Category::Walls))
            .unwrap();
        assert!(walls.cut_weight.is_some() && !walls.halftone);
        assert_eq!(v.room_tags, Some(false));
    }

    #[test]
    fn services_stand_out_over_the_building_in_halftone_and_it_comes_back() {
        let mut v = plan();
        // the architect's drawing leaves the trades' pipes out
        DisplayMode::Architecture.apply(&mut v);
        assert!(v.hidden.hides_category(Category::Pipes));
        let was = v.clone();
        DisplayMode::Services.apply(&mut v);
        assert_eq!(DisplayMode::of(&v), DisplayMode::Services);
        assert!(!v.hidden.hides_category(Category::Pipes));
        // the trade dimensions its own drawing
        assert!(!v.hidden.hides_category(Category::Dimensions));
        assert!(v.hidden.hides_category(Category::SectionMarks));
        // one from before, with all of it hidden, shows it again once
        let mut old = v.clone();
        for c in ANNOTATION {
            old.hidden.set_category(c, true);
        }
        assert!(DisplayMode::show_own_annotation(&mut old));
        assert!(!DisplayMode::show_own_annotation(&mut old));
        assert_eq!(old, v);
        let half = |c: Category| {
            v.look
                .overrides
                .iter()
                .any(|o| o.target == Target::Category(c) && o.halftone)
        };
        assert!(half(Category::Walls) && half(Category::Stairs));
        assert!(!half(Category::Pipes) && !half(Category::Objects));
        DisplayMode::Architecture.apply(&mut v);
        assert_eq!(v, was);
    }

    #[test]
    fn a_drawing_is_for_the_architect_a_trade_or_the_coordination() {
        let mut v = plan();
        for p in Purpose::all() {
            p.apply(&mut v);
            assert_eq!(Purpose::of(&v), p);
        }
        // coordination: every trade, none left out
        Purpose::Coordination.apply(&mut v);
        assert!(v.coordination && v.trade.is_none());
        assert_eq!(DisplayMode::of(&v), DisplayMode::Services);
        Purpose::Architecture.apply(&mut v);
        assert!(!v.coordination);
    }
}
