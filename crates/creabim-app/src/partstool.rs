//! The Extrusion, Sweep and Void tools, and the site tools (Terrain, Hard
//! landscape, Planting): their settings for new elements, what a click or
//! a drawn outline makes, and the Properties panel for every element they
//! make (see `creabim_core::parts` and `creabim_core::site`).
//!
//! The outline tools draw with the Slab tool's modes (polygon, rectangle,
//! fill room, from sketch). Sizes, patterns and profiles are only starting
//! values: every one is the element's own afterwards.

use crate::planview::{PlanState, Tool};
use crate::selection::Selection;
use creabim_core::parts::{self, Form, Part, Path, WallEdge};
use creabim_core::site::{Existing, OnPlot, Pattern, PlantForm, Site, SiteForm};
use creabim_core::{Document, Element, ElementId, ElementKind, Model, ModelError, Transaction};
use creabim_geom::plotshare::Plot;
use eframe::egui;
use glam::{DVec2, DVec3};

/// A profile the Sweep tool starts from. The sizes are the tool bar's two
/// numbers: what they mean depends on the profile.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SweepProfile {
    /// Over a wall's top, proud of both faces.
    Coping,
    /// Along a wall's base, proud of its exterior face.
    Plinth,
    /// A plain rectangle: a kerb, a bar, a rail.
    Bar,
    /// A flight of steps, climbing to the path's left.
    Steps,
}

impl SweepProfile {
    pub const ALL: [SweepProfile; 4] = [
        SweepProfile::Coping,
        SweepProfile::Plinth,
        SweepProfile::Bar,
        SweepProfile::Steps,
    ];

    pub fn label(self) -> &'static str {
        match self {
            SweepProfile::Coping => "Coping",
            SweepProfile::Plinth => "Plinth",
            SweepProfile::Bar => "Bar",
            SweepProfile::Steps => "Steps",
        }
    }

    /// The labels of the tool bar's two sizes.
    fn sizes(self) -> (&'static str, &'static str) {
        match self {
            SweepProfile::Coping => ("Overhang", "Depth"),
            SweepProfile::Plinth => ("Proud", "Height"),
            SweepProfile::Bar => ("Width", "Height"),
            SweepProfile::Steps => ("Going", "Rise"),
        }
    }

    /// Its usual sizes.
    fn defaults(self) -> (f64, f64) {
        match self {
            SweepProfile::Coping => (0.04, 0.06),
            SweepProfile::Plinth => (0.03, 0.3),
            SweepProfile::Bar => (0.15, 0.15),
            SweepProfile::Steps => (0.3, 0.17),
        }
    }

    /// The wall edge it follows when placed on a wall.
    fn edge(self) -> WallEdge {
        match self {
            SweepProfile::Plinth | SweepProfile::Steps => WallEdge::Base,
            SweepProfile::Coping | SweepProfile::Bar => WallEdge::Top,
        }
    }

    /// The profile, for a wall `wall` thick.
    fn profile(self, wall: f64, a: f64, b: f64, steps: u32) -> Vec<DVec2> {
        match self {
            SweepProfile::Coping => parts::coping(wall, a, b),
            SweepProfile::Plinth => parts::plinth(wall, a, b, false),
            SweepProfile::Bar => parts::rectangle(a, b),
            SweepProfile::Steps => parts::steps(steps, b, a),
        }
    }
}

/// A hard landscape area the tool starts from: its pattern, depth and
/// material from the library.
pub struct AreaPreset {
    pub label: &'static str,
    pub pattern: Pattern,
    pub thickness: f64,
    pub material: &'static str,
    /// A maker's build-up its layers come from ([`creabim_core::paving`]).
    pub buildup: Option<&'static str>,
}

const BLOCKS: Pattern = Pattern::Units {
    size: DVec2::new(0.2, 0.1),
    stagger: true,
    angle: 90.0,
};

/// A preset of PREMAC's build-up `i`.
const fn premac(label: &'static str, i: usize, thickness: f64) -> AreaPreset {
    AreaPreset {
        label,
        pattern: BLOCKS,
        thickness,
        material: "Block paving",
        buildup: Some(creabim_core::paving::BUILDUPS[i].name),
    }
}

pub const AREAS: &[AreaPreset] = &[
    AreaPreset {
        label: "Paving",
        pattern: Pattern::Units {
            size: DVec2::new(0.6, 0.4),
            stagger: true,
            angle: 0.0,
        },
        thickness: 0.1,
        material: "Paving, concrete flags",
        buildup: None,
    },
    AreaPreset {
        label: "Driveway",
        pattern: Pattern::Units {
            size: DVec2::new(0.2, 0.1),
            stagger: true,
            angle: 90.0,
        },
        thickness: 0.15,
        material: "Block paving",
        buildup: None,
    },
    AreaPreset {
        label: "Gravel",
        pattern: Pattern::Stipple { spacing: 0.12 },
        thickness: 0.1,
        material: "Gravel",
        buildup: None,
    },
    AreaPreset {
        label: "Decking",
        pattern: Pattern::Lines {
            spacing: 0.145,
            angle: 0.0,
        },
        thickness: 0.05,
        material: "Timber decking",
        buildup: None,
    },
    AreaPreset {
        label: "Asphalt",
        pattern: Pattern::None,
        thickness: 0.1,
        material: "Asphalt",
        buildup: None,
    },
    premac("Footpath, PREMAC", 0, 0.30),
    premac("Service road, PREMAC", 1, 0.47),
    premac("Parking, cars up to 3,5 t, PREMAC", 2, 0.52),
    premac("Road over 3,5 t, PREMAC", 3, 0.54),
];

/// The IFC classes offered for an extrusion or a sweep.
pub const IFC_CLASSES: &[&str] = &[
    parts::PROXY,
    "IfcChimney",
    "IfcCovering",
    "IfcMember",
    "IfcPlate",
    "IfcSlab",
    "IfcStair",
    "IfcRamp",
    "IfcColumn",
    "IfcBeam",
    "IfcWall",
    "IfcFooting",
    "IfcShadingDevice",
    "IfcFurniture",
    "IfcCivilElement",
    "IfcBuildingElementPart",
];

/// Sizes for new parts and site elements, set in the tool bar.
#[derive(Clone, Debug)]
pub struct PartSettings {
    pub extrusion_base: f64,
    pub extrusion_height: f64,
    pub void_base: f64,
    pub void_height: f64,
    pub profile: SweepProfile,
    /// The profile's two sizes (see [`SweepProfile::sizes`]).
    pub size: (f64, f64),
    pub steps: u32,
    /// The sweep path clicked so far.
    pub path: Vec<DVec2>,
    pub terrain_thickness: f64,
    /// What the Terrain tool draws: 0 terrain, 1 a building pit, 2 a place
    /// levelled.
    pub terrain_kind: usize,
    /// A new pit's bottom (a levelled place's height) above the level.
    pub earth_bottom: f64,
    /// New earthworks' slopes, 1:n.
    pub earth_slope: f64,
    pub area: usize,
    /// The Existing building tool outlines a neighbour's, not one on the
    /// plot.
    pub existing_neighbour: bool,
    /// How deep a void drawn on a face in 3D cuts into it.
    pub face_depth: f64,
    pub plant: PlantForm,
    pub canopy: f64,
    pub plant_height: f64,
    /// A profile from the library (a preset or the project's own) new
    /// sweeps take instead of `profile` (MU27 block 5).
    pub library: Option<String>,
    /// A library profile the Extrusion tool places, pulled up (MU36).
    pub extrusion_library: Option<String>,
    /// The Schiedel system and flue new chimneys take.
    pub chimney: creabim_core::chimney::Chimney,
    /// New chimneys' undersides above the level, their height, and the
    /// turn of their blocks, degrees.
    pub chimney_base: f64,
    pub chimney_height: f64,
    pub chimney_rotation: f64,
    /// The buildings the Mass tool draws.
    pub mass: crate::massui::MassSettings,
}

impl PartSettings {
    /// The profile new sweeps take, for a wall `wall` thick, and its name.
    pub fn sweep_profile(&self, model: &Model, wall: f64) -> (Vec<DVec2>, String) {
        if let Some(p) = self
            .library
            .as_deref()
            .and_then(|n| creabim_core::profiles::find(model, n))
        {
            return (p, self.library.clone().unwrap_or_default());
        }
        let (a, b) = self.size;
        (
            self.profile.profile(wall, a, b, self.steps),
            self.profile.label().to_string(),
        )
    }

    /// The wall edge new sweeps follow: a library profile the top.
    fn sweep_edge(&self) -> WallEdge {
        if self.library.is_some() {
            WallEdge::Top
        } else {
            self.profile.edge()
        }
    }
}

impl Default for PartSettings {
    fn default() -> Self {
        Self {
            extrusion_base: 0.0,
            extrusion_height: 1.0,
            void_base: 0.3,
            void_height: 0.6,
            face_depth: 0.5,
            profile: SweepProfile::Coping,
            size: SweepProfile::Coping.defaults(),
            steps: 3,
            path: vec![],
            terrain_thickness: 0.5,
            terrain_kind: 0,
            earth_bottom: -1.5,
            earth_slope: 1.0,
            area: 0,
            existing_neighbour: false,
            plant: PlantForm::Tree,
            canopy: 4.0,
            plant_height: 6.0,
            library: None,
            extrusion_library: None,
            chimney: Default::default(),
            chimney_base: 0.0,
            chimney_height: 7.0,
            chimney_rotation: 0.0,
            mass: Default::default(),
        }
    }
}

/// What an outline drawn with one of the outline tools makes.
#[derive(Clone, Debug)]
pub enum Make {
    Extrusion {
        base: f64,
        height: f64,
        void: bool,
    },
    Terrain {
        thickness: f64,
    },
    Earthwork {
        bottom: f64,
        slope: f64,
        pit: bool,
    },
    Area(usize),
    /// An existing building, a neighbour's or on the plot.
    Existing {
        neighbour: bool,
    },
    Mass(Box<crate::massui::MassSettings>),
}

/// What an outline drawn now with `state`'s tool makes.
pub fn make_for(state: &PlanState) -> Option<Make> {
    let s = &state.parts;
    Some(match state.tool {
        Tool::Extrusion => Make::Extrusion {
            base: s.extrusion_base,
            height: s.extrusion_height,
            void: false,
        },
        Tool::Void => Make::Extrusion {
            base: s.void_base,
            height: s.void_height,
            void: true,
        },
        Tool::Terrain if s.terrain_kind > 0 => Make::Earthwork {
            bottom: s.earth_bottom,
            slope: s.earth_slope,
            pit: s.terrain_kind == 1,
        },
        Tool::Terrain => Make::Terrain {
            thickness: s.terrain_thickness,
        },
        Tool::Paving => Make::Area(s.area),
        Tool::Existing => Make::Existing {
            neighbour: s.existing_neighbour,
        },
        Tool::Mass => Make::Mass(Box::new(s.mass.clone())),
        _ => return None,
    })
}

/// Where a part drawn on a face in 3D starts off the face and how far it
/// runs, along the face's outward normal: an extrusion stands out of the
/// face, a void cuts into it (and pokes 10 mm out, for a clean cut).
pub fn on_face(state: &PlanState) -> Option<(f64, f64, bool)> {
    let s = &state.parts;
    match state.tool {
        Tool::Extrusion => Some((0.0, s.extrusion_height, false)),
        Tool::Void => Some((-s.face_depth, s.face_depth + 0.01, true)),
        _ => None,
    }
}

/// The profile and name of a sweep drawn now on a face in the 3D view.
pub fn face_sweep(state: &PlanState, model: &Model) -> Option<(Vec<DVec2>, String)> {
    (state.tool == Tool::Sweep).then(|| state.parts.sweep_profile(model, 0.2))
}

/// The new element (and any library material it needs, first) for an
/// outline on `level`, with the undo label and a message.
pub fn from_outline(
    model: &Model,
    level: ElementId,
    outline: Vec<DVec2>,
    make: &Make,
) -> (Vec<Element>, &'static str, String) {
    if let Make::Mass(s) = make {
        return match s.element(model, level, &outline) {
            Some(e) => (
                vec![e],
                "Draw mass",
                if s.context {
                    "Building added: it shades and shows in 3D and in site plans. Drag its handles, or set its walls, ridge and roof in Properties. Ctrl+Z to undo."
                } else {
                    "Mass added. Drag its handles, or set its walls, ridge and roof in Properties; Enter edits it freely. Ctrl+Z to undo."
                }
                .to_string(),
            ),
            None => (
                vec![],
                "Draw mass",
                "Nothing added: the outline crosses itself or has no area.".into(),
            ),
        };
    }
    let mut out = vec![];
    let mut material = |name: &str| {
        let (id, new) = creabim_core::library::find_or_new(model, name)?;
        out.extend(new);
        Some(id)
    };
    let (e, label, msg) = match *make {
        Make::Mass(_) => return (out, "", String::new()),
        Make::Extrusion { base, height, void } => {
            let p = Part::extrusion(level, outline, base, height);
            if void {
                (
                    Element::new("Void", ElementKind::Part(p.as_void())),
                    "Draw void",
                    "Void added: it cuts every wall, slab, roof and solid part it meets. Set its base and height in Properties. Ctrl+Z to undo.".to_string(),
                )
            } else {
                (
                    Element::new("Extrusion", ElementKind::Part(p)),
                    "Draw extrusion",
                    "Extrusion added. Set its base, height, material and IFC class in Properties; draw a Void to cut into it. Ctrl+Z to undo.".to_string(),
                )
            }
        }
        Make::Terrain { thickness } => {
            let mut s = Site::terrain(level, outline, 0.0, thickness);
            s.material = material("Grass");
            (
                Element::new("Terrain", ElementKind::Site(s)),
                "Draw terrain",
                "Terrain added, flat at the level. Add spot heights in Properties to shape it. Ctrl+Z to undo.".to_string(),
            )
        }
        Make::Earthwork { bottom, slope, pit } => {
            // on the storey at ±0,000, whatever plan it is drawn in (the
            // excavation plan is the footings'): its bottom or height is
            // read from there
            let ground = model
                .levels()
                .min_by(|a, b| a.1.elevation.abs().total_cmp(&b.1.elevation.abs()))
                .map_or(level, |(e, _)| e.id);
            let mut s = Site::earthwork(ground, outline, bottom, slope, pit);
            if let (false, creabim_core::SiteForm::Earthwork { fill, .. }) = (pit, &mut s.form) {
                *fill = vec![creabim_core::site::FillLayer {
                    material: material("Zhutnený násyp zeminou 0,3 MPa"),
                    thickness: 0.0,
                }];
            }
            let (name, label, msg) = if pit {
                ("Building pit", "Draw building pit", "Building pit added: it only digs, its sides sloping up to the ground. Set its bottom and slopes in Properties; fill it again with Ground levelling.")
            } else {
                ("Ground levelling", "Draw ground levelling", "Ground levelled at its height, pits under it filled. Set the layers of the fill round the house and under its floor in Properties.")
            };
            (
                Element::new(name, ElementKind::Site(s)),
                label,
                msg.to_string(),
            )
        }
        Make::Existing { neighbour } => {
            let s = Site::building(level, outline, neighbour);
            let name = s.label();
            (
                Element::new(name, ElementKind::Site(s)),
                "Draw existing building",
                if neighbour {
                    "Neighbour's building added: it shows in the site plan and its legend and counts nowhere. Its line and hatch are in Properties. Ctrl+Z to undo."
                } else {
                    "Existing building added: it counts in the plot's built-up area and shows in the site plan and its legend. Its line is in Properties. Ctrl+Z to undo."
                }
                .to_string(),
            )
        }
        Make::Area(i) => {
            let p = AREAS.get(i).unwrap_or(&AREAS[0]);
            let mut s = Site::area(level, outline, p.thickness, p.pattern);
            s.material = material(p.material);
            if let Some(b) = p.buildup.and_then(creabim_core::paving::buildup) {
                if let creabim_core::site::SiteForm::Area {
                    layers,
                    buildup,
                    thickness,
                    ..
                } = &mut s.form
                {
                    *layers = b.layers();
                    *buildup = b.name.into();
                    *thickness = b.thickness();
                }
            }
            (
                Element::new(p.label, ElementKind::Site(s)),
                "Draw hard landscape",
                format!(
                    "{} added. Change its pattern and depth in Properties. Ctrl+Z to undo.",
                    p.label
                ),
            )
        }
    };
    out.push(e);
    (out, label, msg)
}

/// Commit an outline drawn with an outline tool. Returns a message and the
/// new element.
pub fn finish_outline(
    doc: &mut Document,
    level: ElementId,
    outline: Vec<DVec2>,
    make: &Make,
) -> Result<(String, Option<ElementId>), ModelError> {
    let (elements, label, msg) = from_outline(doc.model(), level, outline, make);
    if elements.is_empty() {
        return Ok((msg, None));
    }
    let id = elements.last().map(|e| e.id);
    let mut tx = Transaction::new(label);
    for e in elements {
        tx = tx.insert(e);
    }
    doc.commit(tx)?;
    Ok((msg, id))
}

/// A click with the Sweep or Planting tool on `level`.
pub fn click(
    doc: &mut Document,
    level: ElementId,
    tool: Tool,
    p: DVec2,
    state: &mut PlanState,
    selection: &mut Selection,
) -> Result<(), ModelError> {
    let s = state.parts.clone();
    let add = |doc: &mut Document, selection: &mut Selection, e: Element, label: &str| {
        selection.only(e.id);
        doc.commit(Transaction::new(label).insert(e))
    };
    match tool {
        Tool::Chimney => {
            let a = s.chimney_rotation.to_radians();
            let part = Part::chimney(
                level,
                s.chimney,
                p,
                DVec2::new(a.cos(), a.sin()),
                s.chimney_base,
                s.chimney_height,
            );
            state.status = Some(format!(
                "{} {} {}. {}",
                s.chimney.name(),
                s.chimney.size(),
                crate::i18n::t("placed"),
                crate::i18n::t("Click on for the next chimney.")
            ));
            add(
                doc,
                selection,
                Element::new("Chimney", ElementKind::Part(part)),
                "Place chimney",
            )
        }
        Tool::Planting => {
            let plant = Site::plant(level, p, s.plant, s.canopy, s.plant_height);
            state.status = Some(format!(
                "{} placed, {} across. Click on to plant more.",
                s.plant.label(),
                crate::units::len(s.canopy)
            ));
            add(
                doc,
                selection,
                Element::new(s.plant.label(), ElementKind::Site(plant)),
                "Place plant",
            )
        }
        Tool::Sweep => {
            let (a, b) = s.size;
            let _ = (a, b);
            if s.path.is_empty() && (s.library.is_some() || s.profile != SweepProfile::Steps) {
                if let Some(wall) = crate::memberstool::wall_at(doc.model(), level, p) {
                    let Some(ElementKind::Wall(w)) = doc.model().get(wall).map(|e| &e.kind) else {
                        return Ok(());
                    };
                    let (profile, name) = s.sweep_profile(doc.model(), w.thickness);
                    let mut part = Part::sweep(
                        level,
                        profile,
                        Path::Wall {
                            wall,
                            edge: s.sweep_edge(),
                            offset: 0.0,
                            extend: [0.0, 0.0],
                        },
                    );
                    part.profile = s.library.clone();
                    state.status = Some(format!(
                        "A sweep of {name} added along the wall's {}: it follows the wall. Click another wall for the next one.",
                        s.sweep_edge().label().to_lowercase()
                    ));
                    return add(
                        doc,
                        selection,
                        Element::new("Sweep", ElementKind::Part(part)),
                        "Sweep along wall",
                    );
                }
            }
            let path = &mut state.parts.path;
            if path.last().is_some_and(|q| q.distance(p) < 0.05) {
                // clicking the last point again finishes
                let pts = std::mem::take(path);
                state.pending = None;
                if pts.len() < 2 {
                    return Ok(());
                }
                let (profile, name) = s.sweep_profile(doc.model(), 0.2);
                let mut part = Part::sweep(
                    level,
                    profile,
                    Path::Points {
                        points: pts.iter().map(|q| q.extend(0.0)).collect(),
                        closed: false,
                        normal: None,
                    },
                );
                part.profile = s.library.clone();
                state.status = Some(format!("A sweep of {name} added."));
                return add(
                    doc,
                    selection,
                    Element::new("Sweep", ElementKind::Part(part)),
                    "Draw sweep",
                );
            }
            path.push(p);
            state.pending = Some(p);
            state.status = Some(
                "Click the path's next point; click the last one again to finish. Esc cancels."
                    .into(),
            );
            Ok(())
        }
        _ => Ok(()),
    }
}

/// The tool bar options of these tools.
pub fn tool_options(state: &PlanState) -> Vec<serde_json::Value> {
    use serde_json::json;
    let s = &state.parts;
    let num = |key: &str, label: &str, value: f64, hint: &str| {
        json!({
            "kind": "number", "key": format!("part.{key}"), "label": label, "value": value,
            "unit": "m", "step": 0.01, "min": -100.0, "max": 1000.0, "hint": hint,
        })
    };
    let seg = |items: Vec<serde_json::Value>| json!({"kind": "seg", "items": items});
    let opt = |id: String, label: &str, on: bool, hint: &str| json!({"id": id, "label": label, "on": on, "hint": hint});
    let mut out = match state.tool {
        Tool::Extrusion => vec![
            json!({
                "kind": "menu", "key": "extrusion.library", "label": "Profile",
                "value": s.extrusion_library.clone().unwrap_or_else(|| "Draw".into()), "icon": "profile",
                "hint": "Draw the outline, or place a profile from the library at a click, pulled up by the Height",
            }),
            num(
                "extrusion_base",
                "Base",
                s.extrusion_base,
                "Height of new extrusions' undersides above the level",
            ),
            num(
                "extrusion_height",
                "Height",
                s.extrusion_height,
                "Height of new extrusions",
            ),
        ],
        Tool::Void => vec![
            num(
                "void_base",
                "Base",
                s.void_base,
                "Height of new voids' undersides above the level",
            ),
            num(
                "void_height",
                "Height",
                s.void_height,
                "Height of new voids",
            ),
            num(
                "face_depth",
                "Depth on a face",
                s.face_depth,
                "How deep a void drawn on a face in the 3D view cuts into it, square to the face",
            ),
        ],
        Tool::Sweep => {
            let (la, lb) = s.profile.sizes();
            let mut v = vec![seg(SweepProfile::ALL
                .iter()
                .map(|p| {
                    opt(
                        format!("part:profile.{}", p.label()),
                        p.label(),
                        s.library.is_none() && s.profile == *p,
                        "The profile new sweeps start from",
                    )
                })
                .collect())];
            // the profile library: presets, the project's own, and ways to
            // make one (MU27 block 5)
            v.push(json!({
                "kind": "menu", "key": "sweep.library", "label": "Profile",
                "value": s.library.clone().unwrap_or_else(|| "Library".into()), "icon": "profile",
                "hint": "Pick a profile from the library: presets and the project's own; or make one from a shape",
            }));
            if s.library.is_none() {
                v.push(num("size_a", la, s.size.0, "A size of the profile"));
                v.push(num("size_b", lb, s.size.1, "A size of the profile"));
            }
            if s.library.is_none() && s.profile == SweepProfile::Steps {
                v.push(json!({
                    "kind": "number", "key": "part.steps", "label": "Steps", "value": s.steps,
                    "unit": "", "step": 1, "min": 1, "max": 40, "hint": "Number of steps",
                }));
            }
            v
        }
        Tool::Terrain => {
            let mut v = vec![seg(["Terrain", "Building pit", "Ground levelling"]
                .iter()
                .enumerate()
                .map(|(i, l)| {
                    opt(
                        format!("part:earth.{i}"),
                        l,
                        s.terrain_kind == i,
                        [
                            "The ground itself, flat or through spot heights",
                            "Digs a pit down to its bottom; it never fills",
                            "Sets the ground at a height: cuts what is higher, fills what is lower and the pits under it, in layers",
                        ][i],
                    )
                })
                .collect())];
            if s.terrain_kind == 0 {
                v.push(num(
                    "terrain_thickness",
                    "Depth",
                    s.terrain_thickness,
                    "How deep new terrain is below its surface",
                ));
            } else {
                v.push(num(
                    "earth_bottom",
                    if s.terrain_kind == 1 {
                        "Bottom"
                    } else {
                        "Height"
                    },
                    s.earth_bottom,
                    "Above the level: a pit's bottom, the levelled ground's top",
                ));
                v.push(json!({
                    "kind": "number", "key": "part.earth_slope", "label": "Slopes 1:", "value": s.earth_slope,
                    "unit": "", "step": 0.25, "min": 0, "max": 10, "hint": "The slopes' run per unit of height (1:1 is 45°)",
                }));
            }
            v
        }
        Tool::Paving => vec![seg(AREAS
            .iter()
            .enumerate()
            .map(|(i, a)| {
                opt(
                    format!("part:area.{i}"),
                    a.label,
                    s.area == i,
                    "The pattern, depth and material new areas start with",
                )
            })
            .collect())],
        Tool::Existing => vec![seg([false, true]
            .map(|n| {
                opt(
                    format!("part:existing.{}", if n { "next" } else { "plot" }),
                    Existing::new(n).label(),
                    s.existing_neighbour == n,
                    if n {
                        "A neighbour's building: a thin outline with a light hatch, in the legend, counted nowhere"
                    } else {
                        "A building that stands on the plot already: a heavy outline, in the legend, counted in the built-up area"
                    },
                )
            })
            .to_vec())],
        Tool::Mass => crate::massui::tool_options(state),
        Tool::Chimney => {
            use creabim_core::chimney::System;
            let mut v = vec![seg(System::ALL
                .iter()
                .map(|x| {
                    opt(
                        format!("part:chimney.system.{x:?}"),
                        x.name().trim_start_matches("Schiedel "),
                        s.chimney.system == *x,
                        "The Schiedel system of new chimneys",
                    )
                })
                .collect())];
            v.push(json!({
                "kind": "menu", "key": "chimney.type", "label": "Type",
                "value": s.chimney.kind().short(),
                "hint": "The flues of new chimneys, inner Ø in cm, and their ventilation shaft",
            }));
            v.push(num(
                "chimney_base",
                "Base",
                s.chimney_base,
                "Height of new chimneys' undersides above the level",
            ));
            v.push(num(
                "chimney_height",
                "Height",
                s.chimney_height,
                "Height of new chimneys, from their underside to their top",
            ));
            v.push(json!({
                "kind": "number", "key": "part.chimney_rotation", "label": "Rotation", "value": s.chimney_rotation,
                "unit": "°", "step": 15.0, "min": -360.0, "max": 360.0,
                "hint": "The turn of new chimneys' blocks in plan",
            }));
            v
        }
        Tool::Planting => {
            let mut v = vec![seg(PlantForm::ALL
                .iter()
                .map(|f| {
                    opt(
                        format!("part:plant.{}", f.label()),
                        f.label(),
                        s.plant == *f,
                        "The form of new plants",
                    )
                })
                .collect())];
            v.push(num(
                "canopy",
                "Canopy",
                s.canopy,
                "Spread of new plants' crowns",
            ));
            v.push(num(
                "plant_height",
                "Height",
                s.plant_height,
                "Height of new plants",
            ));
            v
        }
        _ => vec![],
    };
    if !out.is_empty() {
        out.push(json!({"kind": "sep"}));
    }
    out
}

/// A number typed in the tool bar.
pub fn set_option(state: &mut PlanState, key: &str, v: f64) {
    let s = &mut state.parts;
    match key.trim_start_matches("part.") {
        k if k.starts_with("mass_") => crate::massui::set_option(&mut s.mass, &k[5..], v),
        "extrusion_base" => s.extrusion_base = v.clamp(-100.0, 1000.0),
        "extrusion_height" => s.extrusion_height = v.clamp(0.01, 1000.0),
        "void_base" => s.void_base = v.clamp(-100.0, 1000.0),
        "void_height" => s.void_height = v.clamp(0.01, 1000.0),
        "face_depth" => s.face_depth = v.clamp(0.01, 100.0),
        "size_a" => s.size.0 = v.clamp(0.0, 20.0),
        "size_b" => s.size.1 = v.clamp(0.005, 20.0),
        "steps" => s.steps = v.round().clamp(1.0, 40.0) as u32,
        "terrain_thickness" => s.terrain_thickness = v.clamp(0.05, 100.0),
        "earth_bottom" => s.earth_bottom = v.clamp(-50.0, 50.0),
        "earth_slope" => s.earth_slope = v.clamp(0.0, 10.0),
        "canopy" => s.canopy = v.clamp(0.2, 50.0),
        "plant_height" => s.plant_height = v.clamp(0.2, 100.0),
        "chimney_base" => s.chimney_base = v.clamp(-100.0, 1000.0),
        "chimney_height" => s.chimney_height = v.clamp(0.1, 1000.0),
        "chimney_rotation" => s.chimney_rotation = v.clamp(-360.0, 360.0),
        _ => {}
    }
}

/// A choice clicked in the tool bar.
pub fn toggle_option(state: &mut PlanState, what: &str) {
    let s = &mut state.parts;
    if let Some(p) = what.strip_prefix("profile.") {
        if let Some(p) = SweepProfile::ALL.into_iter().find(|x| x.label() == p) {
            s.library = None;
            if p != s.profile {
                s.profile = p;
                s.size = p.defaults();
            }
        }
    } else if let Some(w) = what.strip_prefix("mass.") {
        crate::massui::toggle_option(&mut s.mass, w);
    } else if let Some(i) = what.strip_prefix("earth.") {
        s.terrain_kind = i.parse().unwrap_or(0).min(2);
        if s.terrain_kind == 2 && s.earth_bottom < -0.5 {
            s.earth_bottom = 0.0;
        } else if s.terrain_kind == 1 && s.earth_bottom >= 0.0 {
            s.earth_bottom = -1.5;
        }
    } else if let Some(i) = what.strip_prefix("area.") {
        s.area = i.parse().unwrap_or(0).min(AREAS.len() - 1);
    } else if let Some(x) = what.strip_prefix("existing.") {
        s.existing_neighbour = x == "next";
    } else if let Some(x) = what.strip_prefix("chimney.system.") {
        use creabim_core::chimney::System;
        if let Some(sys) = System::ALL.into_iter().find(|y| format!("{y:?}") == x) {
            s.chimney = s.chimney.in_system(sys);
        }
    } else if let Some(i) = what.strip_prefix("chimney.type.") {
        if let Some(t) = i
            .parse::<usize>()
            .ok()
            .and_then(|i| s.chimney.system.types().get(i))
        {
            s.chimney = s.chimney.with(t);
        }
    } else if let Some(f) = what.strip_prefix("plant.") {
        if let Some(f) = PlantForm::ALL.into_iter().find(|x| x.label() == f) {
            s.plant = f;
            (s.canopy, s.plant_height) = match f {
                PlantForm::Tree => (4.0, 6.0),
                PlantForm::Conifer => (2.5, 7.0),
                PlantForm::Palm => (4.0, 7.0),
                PlantForm::Shrub => (1.2, 1.0),
            };
        }
    }
}

// ---- Properties ----

/// A number with a decimal comma, as the maker prints it: 8,5.
fn dec(v: f64) -> String {
    format!("{v}").replace('.', ",")
}

/// The group a chimney type is listed under.
pub fn type_group(t: &creabim_core::chimney::Type) -> &'static str {
    match (t.flue2 > 0, t.shaft.is_some()) {
        (false, false) => "One flue",
        (false, true) => "One flue with a shaft",
        (true, false) => "Two flues",
        (true, true) => "Two flues with a shaft",
    }
}

/// The Chimney tool's Type menu: the system's types in their groups.
pub fn chimney_type_items(state: &PlanState) -> Vec<crate::ui_model::Item> {
    let c = state.parts.chimney;
    let now = c.kind();
    let mut out = vec![];
    let mut group = "";
    for (i, t) in c.system.types().iter().enumerate() {
        let g = type_group(t);
        if g != group {
            group = g;
            out.push(crate::ui_model::Item::Header(crate::i18n::t(g).to_string()));
        }
        out.push(
            crate::ui_model::Item::new(format!("part:chimney.type.{i}"), t.short())
                .checked(t == now),
        );
    }
    out
}

/// A Schiedel chimney's system and flue, and the maker's sizes of it.
/// True when the type changed (its outline and flue are redrawn).
fn chimney_fields(ui: &mut egui::Ui, p: &mut Part) -> bool {
    use creabim_core::chimney::{Outer, System};
    let Some(c) = p.chimney.as_mut() else {
        return false;
    };
    let mut changed = false;
    crate::props::row(ui, "System", |ui| {
        egui::ComboBox::from_id_salt("chimney_system")
            .icon(crate::props::combo_icon)
            .selected_text(c.system.name())
            .width(ui.available_width())
            .show_ui(ui, |ui| {
                for x in System::ALL {
                    if ui.selectable_label(c.system == x, x.name()).clicked() && c.system != x {
                        *c = c.in_system(x);
                        changed = true;
                    }
                }
            });
    });
    crate::props::row(ui, "Type", |ui| {
        egui::ComboBox::from_id_salt("chimney_type")
            .icon(crate::props::combo_icon)
            .selected_text(c.kind().short())
            .width(ui.available_width())
            .height(400.0)
            .show_ui(ui, |ui| {
                let now = c.kind();
                let mut group = "";
                for t in c.system.types() {
                    let g = type_group(t);
                    if g != group {
                        group = g;
                        ui.label(egui::RichText::new(crate::i18n::t(g)).weak());
                    }
                    if ui.selectable_label(t == now, t.short()).clicked() && t != now {
                        *c = c.with(t);
                        changed = true;
                    }
                }
            });
    });
    let t = c.kind();
    let mut info = vec![format!(
        "{}: {}",
        crate::i18n::t(match t.outer {
            Outer::Round(_) => "Outer diameter",
            Outer::Block(..) => "Block",
        }),
        c.size()
    )];
    if let Some(sh) = t.shaft {
        info.push(format!(
            "{}: {}{} × {} mm",
            crate::i18n::t("Shaft"),
            if sh.count > 1 {
                format!("{} × ", sh.count)
            } else {
                String::new()
            },
            dec(sh.across),
            dec(sh.along)
        ));
    }
    let (liner, insulation) = c.layers_of(t, t.flue);
    if liner > 0.0 {
        info.push(format!(
            "{}: {} mm",
            crate::i18n::t("Liner wall"),
            dec(liner)
        ));
    }
    if insulation > 0.0 {
        info.push(format!(
            "{}: {} mm",
            crate::i18n::t("Insulation"),
            dec(insulation)
        ));
    }
    if t.kg_m > 0.0 {
        info.push(format!(
            "{}: {} kg/m",
            crate::i18n::t("Chimney weight"),
            dec(t.kg_m)
        ));
    }
    weak(ui, info.join(" · "));
    weak(
        ui,
        format!("{}: {}", crate::i18n::t("Source"), c.system.source()),
    );
    if changed {
        p.reshape_chimney();
    }
    changed
}

/// A chimney's foot with its doors, its flue connection and its head
/// above the roof (George 2026-12-20, the maker's detail sheets).
fn chimney_parts_fields(ui: &mut egui::Ui, p: &mut Part) -> Option<&'static str> {
    let c = p.chimney.as_mut()?;
    let mut label = None;
    let foot = c.system.foot();
    if foot.is_some() {
        if crate::props::switch(ui, &mut c.foot, "Chimney foot with doors")
            .on_hover_text(crate::i18n::t(
                "The maker's prefabricated foot: cleaning door 270 × 380 mm, cover of the condensate drain 220 × 220 mm; ABSOLUT on a 100 mm insulating base",
            ))
            .changed()
        {
            label = Some("Chimney foot");
        }
        let mm = |v: f64| format!("{} mm", v.round() as i64);
        let name = |i: u8| match (i, foot) {
            (0, _) => crate::i18n::t("None").to_string(),
            (i, Some(f)) => mm(f.base + f.connections[(i - 1) as usize]),
            _ => String::new(),
        };
        crate::props::row(ui, "Flue connection", |ui| {
            egui::ComboBox::from_id_salt("chimney_connection")
                .icon(crate::props::combo_icon)
                .selected_text(name(c.connection.min(4)))
                .width(ui.available_width())
                .show_ui(ui, |ui| {
                    for i in 0..=4u8 {
                        if ui.selectable_label(c.connection == i, name(i)).clicked()
                            && c.connection != i
                        {
                            c.connection = i;
                            label = Some("Flue connection");
                        }
                    }
                })
                .response
                .on_hover_text(crate::i18n::t(
                    "The height of the flue pipe's centre above the chimney's underside, as the maker's connection heights",
                ));
        });
    }
    let faces = [
        "Left of the block",
        "Block's end",
        "Right of the block",
        "Block's start",
    ];
    crate::props::row(ui, "Doors and connection on", |ui| {
        egui::ComboBox::from_id_salt("chimney_face")
            .icon(crate::props::combo_icon)
            .selected_text(crate::i18n::t(faces[(c.face % 4) as usize]))
            .width(ui.available_width())
            .show_ui(ui, |ui| {
                for (i, f) in faces.iter().enumerate() {
                    let i = i as u8;
                    if ui
                        .selectable_label(c.face % 4 == i, crate::i18n::t(f))
                        .clicked()
                        && c.face % 4 != i
                    {
                        c.face = i;
                        label = Some("Chimney doors face");
                    }
                }
            });
    });
    if matches!(c.kind().outer, creabim_core::chimney::Outer::Block(..))
        && crate::props::switch(ui, &mut c.head, "Chimney head")
            .on_hover_text(crate::i18n::t(
                "Cover plate, cone and cap on top, and the prefabricated casing down to 150 mm above the roof; sizes measured off the maker's detail drawings",
            ))
            .changed()
    {
        label = Some("Chimney head");
    }
    label
}

/// What burns in a chimney's appliances and their rated heat input: the
/// heights its outlet must reach depend on them (vyhl. 248/2023 príl. 9).
fn chimney_use_fields(ui: &mut egui::Ui, p: &mut Part) -> Option<&'static str> {
    use creabim_core::chimney::Fuel;
    let c = p.chimney.as_mut()?;
    let mut label = None;
    crate::props::row(ui, "Fuel", |ui| {
        egui::ComboBox::from_id_salt("chimney_fuel")
            .icon(crate::props::combo_icon)
            .selected_text(crate::i18n::t(c.fuel.label()))
            .width(ui.available_width())
            .show_ui(ui, |ui| {
                for f in Fuel::ALL {
                    if ui
                        .selectable_label(c.fuel == f, crate::i18n::t(f.label()))
                        .clicked()
                        && c.fuel != f
                    {
                        c.fuel = f;
                        label = Some("Chimney fuel");
                    }
                }
            })
            .response
            .on_hover_text(crate::i18n::t(
                "The fuel of the appliances connected: the outlet at least 4 m above the terrain for gas, 6 m for solid and liquid fuels (vyhl. 248/2023 príl. 9 bod 4)",
            ));
    });
    let mut kw = c.input_kw as f64;
    let changed = crate::props::row(ui, "Heat input, kW", |ui| {
        crate::props::fill(ui, egui::DragValue::new(&mut kw).range(0.0..=100_000.0).speed(1.0).max_decimals(0))
            .on_hover_text(crate::i18n::t(
                "Menovitý tepelný príkon (MTP) of the appliances connected, kW; 0 when not known (judged as under 0,3 MW). Under 0,3 MW the outlet must be 0,6 m above where it leaves a roof steeper than 20°, from 0,3 MW higher (vyhl. 248/2023 príl. 9 bod 5.2)",
            ))
            .changed()
    });
    if changed {
        c.input_kw = kw.round().clamp(0.0, 100_000.0) as u32;
        label = Some("Chimney heat input");
    }
    label
}

/// The last chimney judged in Properties: the model's revision, the
/// application's tables, the chimney, and what was found.
type HeightMemo = Option<(
    u64,
    usize,
    Part,
    std::rc::Rc<Option<creabim_core::chimneycheck::Finding>>,
)>;

thread_local! {
    /// The last chimney judged in Properties: worked out again only when
    /// the model, the tables or the chimney changed, not every frame.
    static HEIGHT_MEMO: std::cell::RefCell<HeightMemo> = const { std::cell::RefCell::new(None) };
}

/// How high the chimney's outlet stands against what it must reach, under
/// its fields; the whole list in Architecture › Check chimney heights.
fn chimney_height_result(ui: &mut egui::Ui, model: &Model, p: &Part) {
    use creabim_core::chimneycheck;
    if p.chimney.is_none() || p.void {
        return;
    }
    let rev = model.revision();
    let tables = creabim_core::fireparams::app_tables().as_ptr() as usize;
    let found = HEIGHT_MEMO.with(|m| {
        let mut m = m.borrow_mut();
        if let Some((r, t, q, f)) = m.as_ref() {
            if *r == rev && *t == tables && q == p {
                return f.clone();
            }
        }
        let rules = chimneycheck::Rules::read(&creabim_core::room::project_tables(model));
        let f = std::rc::Rc::new(chimneycheck::check_part(
            model,
            creabim_core::ElementId::NIL,
            p,
            &rules,
        ));
        *m = Some((rev, tables, p.clone(), f.clone()));
        f
    });
    let Some(f) = found.as_ref() else {
        return;
    };
    let t = crate::i18n::tr;
    ui.label(egui::RichText::new(t("Outlet height")).strong());
    for r in &f.reqs {
        let text = format!(
            "{}: {} {} m ≥ {} m",
            crate::app::chimneycheckui::reference_text(model, r),
            t("above it"),
            crate::app::chimneycheckui::m2(r.have),
            crate::app::chimneycheckui::m2(r.need)
        );
        if r.ok() {
            ui.label(format!("{text}: {}", t("complies")));
        } else {
            ui.colored_label(
                ui.visuals().error_fg_color,
                format!("{text}: {}", t("does not comply")),
            );
        }
        weak(ui, format!("vyhl. 248/2023 {}", r.rule.clause()));
    }
    let notes = crate::app::chimneycheckui::notes_text(f);
    if !notes.is_empty() {
        weak(ui, notes);
    }
}

/// A road's or footpath's own fields (creabim_core::road): what it is,
/// its cross-section, speed, the radius at each bend, kerbs, and how it
/// checks against the sources. Whether anything changed.
fn road_fields(ui: &mut egui::Ui, r: &mut creabim_core::road::Road) -> bool {
    use creabim_core::road::{self, RoadKind, Vehicle};
    let mut changed = false;
    crate::props::section(ui, "Road or footpath");
    crate::props::Combo::new("Kind")
        .id_salt("road-kind")
        .selected_text(crate::i18n::tw(r.kind.label()))
        .show_ui(ui, |ui| {
            for k in RoadKind::ALL {
                if ui
                    .selectable_label(r.kind == k, crate::i18n::tw(k.label()))
                    .clicked()
                    && r.kind != k
                {
                    r.kind = k;
                    if !k.is_road() {
                        r.width = if k == RoadKind::SharedPath {
                            road::SHARED_MIN
                        } else {
                            road::FOOTPATH_MIN
                        };
                    }
                    changed = true;
                }
            }
        });
    // the line it was clicked along: its axis, or an edge laid on a
    // parcel's line (George 2026-12-18); the next one drawn starts so
    crate::props::Combo::new("Drawn along")
        .id_salt("road-along")
        .selected_text(crate::i18n::tw(r.along.label()))
        .show_ui(ui, |ui| {
            for a in road::Along::ALL {
                if ui
                    .selectable_label(r.along == a, crate::i18n::tw(a.label()))
                    .clicked()
                    && r.along != a
                {
                    r.along = a;
                    crate::sketch::set_road_along(a);
                    changed = true;
                }
            }
        });
    if r.kind.is_road() {
        crate::props::Combo::new("Lanes")
            .id_salt("road-lanes")
            .selected_text(r.lanes.to_string())
            .show_ui(ui, |ui| {
                for n in [1u8, 2] {
                    if ui.selectable_label(r.lanes == n, n.to_string()).clicked() && r.lanes != n {
                        r.lanes = n;
                        changed = true;
                    }
                }
            });
        changed |= num(ui, "Lane width a", &mut r.lane, 2.0, 5.0);
        changed |= num(ui, "Edge strip e", &mut r.edge, 0.0, 2.0);
        weak(
            ui,
            format!(
                "{} {}",
                crate::i18n::tr("Whole width:"),
                crate::units::len(r.total_width())
            ),
        );
        crate::props::Combo::new("Design speed")
            .id_salt("road-speed")
            .selected_text(format!("{} km/h", r.speed))
            .show_ui(ui, |ui| {
                for v in road::SPEEDS {
                    if ui
                        .selectable_label(r.speed == v, format!("{v} km/h"))
                        .clicked()
                        && r.speed != v
                    {
                        r.speed = v;
                        changed = true;
                    }
                }
            });
        crate::props::Combo::new("Vehicles in the curves")
            .id_salt("road-vehicle")
            .selected_text(crate::i18n::tw(r.vehicle.label()))
            .show_ui(ui, |ui| {
                for v in Vehicle::ALL {
                    if ui
                        .selectable_label(r.vehicle == v, crate::i18n::tw(v.label()))
                        .clicked()
                        && r.vehicle != v
                    {
                        r.vehicle = v;
                        changed = true;
                    }
                }
            });
        changed |= crate::props::switch(ui, &mut r.widening, "Widen in the curves").changed();
        // where it is: whether it needs footpaths (11.2.4)
        crate::props::Combo::new("Road's place")
            .id_salt("road-place")
            .selected_text(match r.place {
                Some(p) => crate::i18n::tw(p.label()),
                None => crate::i18n::tw("Not told"),
            })
            .show_ui(ui, |ui| {
                for p in road::Place::ALL {
                    if ui
                        .selectable_label(r.place == Some(p), crate::i18n::tw(p.label()))
                        .clicked()
                        && r.place != Some(p)
                    {
                        r.place = Some(p);
                        changed = true;
                    }
                }
            });
    } else {
        changed |= num(ui, "Width", &mut r.width, 0.5, 10.0);
    }
    // a footpath beside a road: which side, the green strip between
    if let Some(b) = r.beside.as_mut() {
        crate::props::section(ui, "Beside the road");
        let mut left = b.left;
        crate::props::Combo::new("Side of the road")
            .id_salt("road-beside-side")
            .selected_text(crate::i18n::tw(if left { "Left" } else { "Right" }))
            .show_ui(ui, |ui| {
                for (v, t) in [(true, "Left"), (false, "Right")] {
                    if ui.selectable_label(left == v, crate::i18n::tw(t)).clicked() {
                        left = v;
                    }
                }
            });
        if left != b.left {
            b.left = left;
            // its start and end are found again on the new side
            b.from = 0.0;
            b.to = None;
            b.line.clear();
            r.kerbs.swap(0, 1);
            changed = true;
        }
        changed |= num(ui, "Green strip", &mut b.gap, 0.0, 20.0);
        weak(
            ui,
            crate::i18n::tr("0: the footpath at the road's edge (its 0,50 m safety clearance in its width); a side strip at least 1,00 m (draft STN 73 6110, 8.14.1). Its ends are grips on the footpath; the road's changes move it."),
        );
        if ui
            .button(crate::i18n::t("Free it from the road"))
            .on_hover_text(crate::i18n::t(
                "It keeps its shape and is edited by its own points",
            ))
            .clicked()
        {
            r.axis = b.line.clone();
            r.radii = vec![0.0; r.axis.len()];
            r.beside = None;
            changed = true;
        }
    }
    let mut fire = r.is_fire_access();
    if crate::props::switch(ui, &mut fire, "Fire access road (§ 82)").changed() {
        r.fire_access = Some(fire);
        changed = true;
    }
    // the radius at each bend
    let n = r.axis.len();
    if n > 2 {
        r.radii.resize(n, 0.0);
        let laid = r.curves();
        for (i, rad) in r.radii.iter_mut().enumerate().take(n - 1).skip(1) {
            let text = format!("{} {}", crate::i18n::tr("Radius at point"), i + 1);
            if num(ui, &text, rad, 0.0, 1000.0) {
                changed = true;
            }
            if let Some(c) = laid.iter().find(|c| c.vertex == i) {
                if c.radius + 1e-6 < c.set {
                    let mut t = format!(
                        "{} {}",
                        crate::i18n::tr("Laid:"),
                        crate::units::len(c.radius)
                    );
                    if let Some(room) = c.room {
                        t.push_str(&format!(
                            " ({} {}–{}: {} {}, {} {})",
                            crate::i18n::tr("points"),
                            room.a + 1,
                            room.b + 1,
                            crate::i18n::tr("have"),
                            crate::units::len(room.have),
                            crate::i18n::tr("need"),
                            crate::units::len(room.need)
                        ));
                    }
                    weak(ui, t);
                }
            }
        }
    }
    // two bends too close for their radii: laid as one arc
    if r.beside.is_none() {
        let mut merge = None;
        let mut seen = vec![];
        for c in r.curves() {
            let Some(room) = c.room.filter(|m| m.shared) else {
                continue;
            };
            if seen.contains(&room.a) {
                continue;
            }
            seen.push(room.a);
            let text = format!(
                "{} {} {} {} {}",
                crate::i18n::tr("Lay the bends at points"),
                room.a + 1,
                crate::i18n::tr("and"),
                room.b + 1,
                crate::i18n::tr("as one arc")
            );
            if ui
                .button(text)
                .on_hover_text(crate::i18n::t("The two points become one where the straights before and after them meet; it takes the larger of their radii"))
                .clicked()
            {
                merge = Some(room.a);
            }
        }
        if let Some(v) = merge {
            changed |= r.merge_bends(v);
        }
    }
    // kerbs each side
    for (k, side) in ["Kerb on the left", "Kerb on the right"].iter().enumerate() {
        let mut on = r.kerbs[k].is_some();
        if crate::props::switch(ui, &mut on, *side).changed() {
            r.kerbs[k] = on.then_some(if r.kind.is_road() { 0.03 } else { 0.12 });
            changed = true;
        }
        if let Some(h) = &mut r.kerbs[k] {
            changed |= num(ui, "Kerb height above the surface", h, 0.0, 0.3);
        }
    }
    // its texts in the plan: dragged by their grips
    crate::props::section(ui, "Texts in the plan");
    let mut back = r.texts.back();
    if crate::props::switch(ui, &mut back, "Text background").changed() {
        r.texts.back = Some(back);
        changed = true;
    }
    if !r.texts.moved.is_empty()
        && ui
            .button(crate::i18n::t("Put the texts back"))
            .on_hover_text(crate::i18n::t("Every text dragged off its place goes back"))
            .clicked()
    {
        r.texts.moved.clear();
        changed = true;
    }
    // how it checks
    crate::props::section(ui, "Check by the draft STN 73 6110");
    show_checks(ui, road::checks(r));
    changed
}

/// Checks of a road, one by one: verdict, what, what it needs and has,
/// and the source.
fn show_checks(ui: &mut egui::Ui, checks: Vec<creabim_core::road::Check>) {
    use creabim_core::road::Verdict;
    for c in checks {
        let (mark, colour) = match c.verdict {
            Verdict::Complies => ("✔", Some(egui::Color32::from_rgb(40, 150, 70))),
            Verdict::Fails => ("✖", Some(ui.visuals().error_fg_color)),
            Verdict::Info => ("ℹ", None),
        };
        let mut head = egui::RichText::new(format!("{mark} {}", c.what)).strong();
        if let Some(col) = colour {
            head = head.color(col);
        }
        ui.add(egui::Label::new(head).wrap());
        let mut body = format!("{} {}", crate::i18n::tr("Needs:"), c.need);
        if !c.have.is_empty() {
            body.push_str(&format!("\n{} {}", crate::i18n::tr("Has:"), c.have));
        }
        body.push_str(&format!("\n{}", c.source));
        weak(ui, body);
    }
}

/// What a road needs beside it, under its other fields: its footpaths
/// checked (návrh STN 73 6110, 11.2.4), buttons laying a footpath on
/// either side along it, and for a footpath of its own a road to lay it
/// along (George 2026-12-18). Returns what to do.
pub fn road_side_fields(
    ui: &mut egui::Ui,
    model: &Model,
    e: &creabim_core::Element,
) -> Option<RoadSide> {
    use creabim_core::road::{self, RoadKind};
    let r = road::road_of(model, e.id)?;
    let mut out = None;
    if r.kind == RoadKind::Road {
        crate::props::section(ui, "Footpaths and green strip");
        let sides = road::footpaths_beside(model, e.id);
        show_checks(ui, road::side_checks(r, sides));
        let mut gap = side_gap();
        if crate::props::row(ui, "Green strip", |ui| {
            crate::props::fill(ui, crate::units::drag(&mut gap).range(0.0..=20.0)).changed()
        }) {
            set_side_gap(gap);
        }
        weak(
            ui,
            crate::i18n::tr("A new footpath: 1,50 m wide beside a green strip of at least 1,00 m, else 2,00 m (1,50 m + 0,50 m safety clearance) at the road's edge (draft STN 73 6110, 8.14.1, 8.14.2). It follows the road's curves and widening."),
        );
        ui.horizontal_wrapped(|ui| {
            for (left, t) in [
                (true, "Footpath on the left"),
                (false, "Footpath on the right"),
            ] {
                if ui.button(crate::i18n::t(t)).clicked() {
                    out = Some(RoadSide::Add { left, gap });
                }
            }
        });
    } else if r.beside.is_none() {
        // a footpath drawn on its own: laid along a road from now on
        let roads: Vec<(creabim_core::ElementId, String)> = model
            .iter()
            .filter(|x| road::road_of(model, x.id).is_some_and(|q| q.kind == RoadKind::Road))
            .map(|x| (x.id, x.name.clone()))
            .collect();
        if !roads.is_empty() {
            crate::props::section(ui, "Beside the road");
            crate::props::Combo::new("Lay along the road")
                .id_salt("road-attach")
                .selected_text(crate::i18n::tw("Choose"))
                .show_ui(ui, |ui| {
                    for (id, name) in &roads {
                        if ui.selectable_label(false, name).clicked() {
                            out = Some(RoadSide::Attach { road: *id });
                        }
                    }
                });
        }
    }
    out
}

/// What [`road_side_fields`] asks for.
#[derive(Clone, Copy, Debug)]
pub enum RoadSide {
    /// A footpath along the road on its left or right, `gap` off it.
    Add { left: bool, gap: f64 },
    /// The footpath selected laid along `road`.
    Attach { road: creabim_core::ElementId },
}

static SIDE_GAP: std::sync::Mutex<f64> = std::sync::Mutex::new(0.0);

fn side_gap() -> f64 {
    SIDE_GAP.lock().map(|g| *g).unwrap_or(0.0)
}

fn set_side_gap(v: f64) {
    if let Ok(mut g) = SIDE_GAP.lock() {
        *g = v;
    }
}

/// Do what [`road_side_fields`] asked for road (or footpath) `id`.
pub fn road_side_apply(
    doc: &mut creabim_core::Document,
    id: creabim_core::ElementId,
    what: RoadSide,
) -> Result<String, String> {
    use creabim_core::road::{self, RoadKind};
    match what {
        RoadSide::Add { left, gap } => {
            let width = if gap + 1e-9 >= road::SIDE_STRIP_MIN {
                road::FOOTPATH_MIN
            } else {
                road::FOOTPATH_MIN + road::SAFETY
            };
            let site = road::footpath_beside(doc.model(), id, left, gap, width)
                .ok_or_else(|| crate::i18n::tr("The road is too short for a footpath"))?;
            let e = creabim_core::Element::new(
                crate::i18n::t(RoadKind::Footpath.label()).to_string(),
                creabim_core::ElementKind::Site(site),
            );
            doc.commit(creabim_core::Transaction::new("Footpath beside the road").insert(e))
                .map_err(|e| e.to_string())?;
            Ok(crate::i18n::tr(if left {
                "Footpath laid along the road's left edge."
            } else {
                "Footpath laid along the road's right edge."
            }))
        }
        RoadSide::Attach { road: host } => {
            let model = doc.model();
            let (Some(h), Some(before)) = (road::road_of(model, host), model.get(id)) else {
                return Err(crate::i18n::tr("The road is gone"));
            };
            let mut after = before.clone();
            let creabim_core::ElementKind::Site(s) = &mut after.kind else {
                return Err(String::new());
            };
            let creabim_core::site::SiteForm::Area { road: Some(r), .. } = &mut s.form else {
                return Err(String::new());
            };
            // its side: where the middle of its line is off the road's axis
            let pts = r.line().to_vec();
            let mid = pts[pts.len() / 2];
            let s_mid = h.station(true, 0.0, mid);
            let left = h.at(s_mid).is_some_and(|(p, n)| (mid - p).dot(n) > 0.0);
            // the strip between: how far its nearer edge is off the road's
            let edge = h.edge_line(left, 0.0, 0.0, None);
            let near = |q: DVec2| {
                edge.windows(2)
                    .map(|w| {
                        let ab = w[1] - w[0];
                        let t = if ab.length_squared() > 1e-12 {
                            ((q - w[0]).dot(ab) / ab.length_squared()).clamp(0.0, 1.0)
                        } else {
                            0.0
                        };
                        q.distance(w[0] + ab * t)
                    })
                    .fold(f64::MAX, f64::min)
            };
            let [le, re] = r.edges();
            let gap = le
                .iter()
                .chain(re.iter())
                .map(|q| near(*q))
                .fold(f64::MAX, f64::min);
            let gap = if gap < 0.05 {
                0.0
            } else {
                (gap * 100.0).round() / 100.0
            };
            let ends = [pts[0], pts[pts.len() - 1]];
            r.axis = ends.to_vec();
            r.beside = Some(Box::new(road::Beside {
                road: host,
                left,
                gap,
                from: 0.0,
                to: None,
                // none yet: its ends are taken as dragged
                line: vec![],
            }));
            doc.commit(
                creabim_core::Transaction::new("Footpath along the road")
                    .replace(before.clone(), after),
            )
            .map_err(|e| e.to_string())?;
            Ok(crate::i18n::tr("The footpath follows the road now."))
        }
    }
}

fn num(ui: &mut egui::Ui, text: &str, v: &mut f64, lo: f64, hi: f64) -> bool {
    crate::props::row(ui, text, |ui| {
        crate::props::fill(ui, crate::units::drag(v).range(lo..=hi)).changed()
    })
}

fn weak(ui: &mut egui::Ui, t: impl Into<String>) {
    crate::props::note(ui, t);
}

/// The Properties fields of a part or a site element. Returns the undo
/// label of a change, or "".
pub fn properties(ui: &mut egui::Ui, model: &Model, kind: &mut ElementKind) -> &'static str {
    match kind {
        ElementKind::Part(p) => part_fields(ui, model, p),
        ElementKind::Site(s) => site_fields(ui, model, s),
        _ => "",
    }
}

fn part_fields(ui: &mut egui::Ui, model: &Model, p: &mut Part) -> &'static str {
    let mut label = "";
    if chimney_fields(ui, p) {
        label = "Chimney type";
    }
    if let Some(l) = chimney_use_fields(ui, p) {
        label = l;
    }
    if let Some(l) = chimney_parts_fields(ui, p) {
        label = l;
    }
    chimney_height_result(ui, model, p);
    if crate::props::switch(ui, &mut p.void, "Void: cuts what it meets")
        .on_hover_text(crate::i18n::t("A void cuts every wall, slab, roof, site surface and solid part it meets, and is drawn only as a see-through outline in 3D"))
        .changed()
    {
        label = "Void";
    }
    match &mut p.form {
        Form::Extrusion {
            outline,
            holes,
            base,
            height,
            plane,
        } => {
            let (b, h) = if plane.is_some() {
                ("Offset from the face", "Depth")
            } else {
                ("Base", "Height")
            };
            if num(ui, b, base, -100.0, 1000.0) {
                label = "Extrusion base";
            }
            if num(ui, h, height, 0.001, 1000.0) {
                label = "Extrusion height";
            }
            let holes_text = if holes.is_empty() {
                String::new()
            } else {
                format!(" with {} holes", holes.len())
            };
            if plane.is_some() {
                weak(
                    ui,
                    format!(
                        "Drawn on a face: an outline of {} corners{}, running square to the face from its offset, as deep as its depth.",
                        outline.len(),
                        holes_text
                    ),
                );
            } else {
                weak(
                    ui,
                    format!(
                        "An outline of {} corners{}, pulled up from {} above its level.",
                        outline.len(),
                        if holes.is_empty() {
                            String::new()
                        } else {
                            format!(" with {} holes", holes.len())
                        },
                        crate::units::len(*base)
                    ),
                );
            }
        }
        Form::Sweep { profile, path } => {
            // the profile's width and height, rescaling it
            let (lo, hi) = profile.iter().fold(
                (DVec2::splat(f64::INFINITY), DVec2::splat(f64::NEG_INFINITY)),
                |(a, b), q| (a.min(*q), b.max(*q)),
            );
            let size = hi - lo;
            let (mut w, mut h) = (size.x, size.y);
            if num(ui, "Profile width", &mut w, 0.005, 50.0) && size.x > 1e-9 {
                let k = w / size.x;
                for q in profile.iter_mut() {
                    q.x *= k;
                }
                label = "Profile width";
            }
            if num(ui, "Profile height", &mut h, 0.005, 50.0) && size.y > 1e-9 {
                let k = h / size.y;
                for q in profile.iter_mut() {
                    q.y = lo.y + (q.y - lo.y) * k;
                }
                label = "Profile height";
            }
            if ui
                .button(crate::i18n::t("Mirror profile"))
                .on_hover_text(crate::i18n::t("Swap the profile to the path's other side"))
                .clicked()
            {
                for q in profile.iter_mut() {
                    q.x = -q.x;
                }
                profile.reverse();
                label = "Mirror profile";
            }
            match path {
                Path::Wall {
                    edge,
                    offset,
                    extend,
                    ..
                } => {
                    crate::props::flow(ui, |ui| {
                        ui.label(crate::i18n::t("Along its"));
                        for e in [WallEdge::Top, WallEdge::Base] {
                            if ui
                                .selectable_value(edge, e, crate::i18n::tw(e.label()))
                                .changed()
                            {
                                label = "Sweep edge";
                            }
                        }
                    });
                    if num(ui, "Lift", offset, -100.0, 100.0) {
                        label = "Sweep offset";
                    }
                    if num(ui, "Run past start", &mut extend[0], -50.0, 50.0)
                        | num(ui, "Run past end", &mut extend[1], -50.0, 50.0)
                    {
                        label = "Sweep ends";
                    }
                }
                Path::Points { points, closed, .. } => {
                    if crate::props::switch(ui, closed, "Closed path").changed() {
                        label = "Sweep path";
                    }
                    let mut z = points.first().map_or(0.0, |q| q.z);
                    if num(ui, "Height above level", &mut z, -100.0, 1000.0) {
                        for q in points.iter_mut() {
                            q.z = z;
                        }
                        label = "Sweep height";
                    }
                    weak(ui, format!("A path through {} points.", points.len()));
                }
            }
        }
    }
    if !p.void {
        // a row in the field column, cut to the panel (MU36: it ran past)
        crate::props::row(ui, "Exports as", |ui| {
            let w = ui.available_width();
            egui::ComboBox::from_id_salt("part_ifc_class")
                .icon(crate::props::combo_icon)
                .selected_text(crate::i18n::tw(p.ifc_class.clone()))
                .width(w)
                .truncate()
                .show_ui(ui, |ui| {
                    for c in IFC_CLASSES {
                        if ui
                            .selectable_label(p.ifc_class == *c, crate::i18n::tw(*c))
                            .clicked()
                        {
                            p.ifc_class = c.to_string();
                            label = "IFC class";
                        }
                    }
                })
                .response
                .on_hover_text(crate::i18n::tr(&format!(
                    "The IFC class it is exported as: {}",
                    p.ifc_class
                )));
        });
    }
    if let Some((lo, hi)) = p.bounds(model) {
        weak(
            ui,
            format!(
                "From {} to {}.",
                crate::units::elevation(lo.z),
                crate::units::elevation(hi.z)
            ),
        );
    }
    label
}

/// A pit's back-fill layers, from the bottom up: each its material from
/// the project's library and its thickness, the last up to the ground
/// (George 2026-12-03). True when changed.
fn fill_rows(
    ui: &mut egui::Ui,
    model: &Model,
    title: &str,
    salt: &str,
    down: bool,
    layers: &mut Vec<creabim_core::site::FillLayer>,
) -> bool {
    let materials: Vec<(ElementId, String)> = model
        .iter()
        .filter(|e| matches!(e.kind, ElementKind::Material(_)))
        .map(|e| (e.id, crate::i18n::tr(&e.name)))
        .collect();
    let mut changed = false;
    crate::props::section(ui, title);
    if down && !layers.is_empty() {
        weak(
            ui,
            crate::i18n::tr(if salt == "fill_under" {
                "From the underside of the slab down:"
            } else {
                "From the top down:"
            }),
        );
    }
    let mut remove = None;
    let n = layers.len();
    for (i, l) in layers.iter_mut().enumerate() {
        let last = i + 1 == n;
        crate::props::row(ui, &format!("{}.", i + 1), |ui| {
            crate::props::flow(ui, |ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                let shown = l
                    .material
                    .and_then(|c| materials.iter().find(|m| m.0 == c))
                    .map_or_else(|| crate::i18n::tr("Back-fill"), |m| m.1.clone());
                egui::ComboBox::from_id_salt((salt, i))
                    .icon(crate::props::combo_icon)
                    .selected_text(shown)
                    .width((ui.available_width() - 96.0).max(60.0))
                    .truncate()
                    .show_ui(ui, |ui| {
                        changed |= ui
                            .selectable_value(&mut l.material, None, crate::i18n::tr("Back-fill"))
                            .changed();
                        for (id, n) in &materials {
                            changed |= ui
                                .selectable_value(&mut l.material, Some(*id), n.as_str())
                                .changed();
                        }
                    });
                if last {
                    ui.label(crate::i18n::tr(if down {
                        "down to the ground"
                    } else {
                        "up to the ground"
                    }));
                } else if ui
                    .add_sized(
                        [64.0, ui.spacing().interact_size.y],
                        crate::units::drag(&mut l.thickness),
                    )
                    .on_hover_text(crate::i18n::t("Thickness"))
                    .changed()
                {
                    l.thickness = l.thickness.clamp(0.01, 20.0);
                    changed = true;
                }
                if crate::props::icon_button(ui, "x", "Remove this layer").clicked() {
                    remove = Some(i);
                }
            })
        });
    }
    if let Some(i) = remove {
        layers.remove(i);
        changed = true;
    }
    if crate::props::action(
        ui,
        "Back-fill layers",
        "Add",
        if down {
            "A new layer below; the lowest one runs down to the ground or the pit's bottom"
        } else {
            "A new layer on top; the top layer runs up to the ground"
        },
        true,
    )
    .clicked()
    {
        // the one below the new top keeps a thickness
        if let Some(l) = layers.last_mut() {
            if l.thickness <= 0.0 {
                l.thickness = 0.3;
            }
        }
        let material = layers.last().and_then(|l| l.material);
        layers.push(creabim_core::site::FillLayer {
            material,
            thickness: 0.0,
        });
        changed = true;
    }
    if layers.is_empty() {
        weak(
            ui,
            crate::i18n::tr(match (down, salt) {
                (true, "fill_under") => "The same layers as round the house.",
                (true, _) => "Filled with what the ground is of; add a layer for another material.",
                _ => "No back-fill drawn: add a layer.",
            }),
        );
    }
    changed
}

/// A surface pattern's rows; the edit's name when something changed.
fn pattern_fields(ui: &mut egui::Ui, pattern: &mut Pattern) -> &'static str {
    let mut label = "";
    {
        let choices = [
            Pattern::None,
            Pattern::Units {
                size: DVec2::new(0.6, 0.4),
                stagger: true,
                angle: 0.0,
            },
            Pattern::Lines {
                spacing: 0.15,
                angle: 0.0,
            },
            Pattern::Stipple { spacing: 0.12 },
        ];
        // four choices: a drop-down
        crate::props::Combo::new("Pattern")
            .selected_text(crate::i18n::tw(pattern.label()))
            .show_ui(ui, |ui| {
                for c in choices {
                    let on = pattern.label() == c.label();
                    if ui
                        .selectable_label(on, crate::i18n::tw(c.label()))
                        .clicked()
                        && !on
                    {
                        *pattern = c;
                        label = "Area pattern";
                    }
                }
            });
    }
    let deg = |ui: &mut egui::Ui, v: &mut f64| {
        crate::props::row(ui, "Angle", |ui| {
            crate::props::fill(ui, egui::DragValue::new(v).speed(1.0).suffix("°")).changed()
        })
    };
    match pattern {
        Pattern::None => {}
        Pattern::Units {
            size,
            stagger,
            angle,
        } => {
            if num(ui, "Unit length", &mut size.x, 0.01, 10.0)
                | num(ui, "Unit width", &mut size.y, 0.01, 10.0)
            {
                label = "Pattern size";
            }
            if crate::props::switch(ui, stagger, "Staggered").changed() {
                label = "Pattern bond";
            }
            if deg(ui, angle) {
                label = "Pattern angle";
            }
        }
        Pattern::Lines { spacing, angle } => {
            if num(ui, "Spacing", spacing, 0.01, 10.0) {
                label = "Pattern spacing";
            }
            if deg(ui, angle) {
                label = "Pattern angle";
            }
        }
        Pattern::Stipple { spacing } => {
            if num(ui, "Spacing", spacing, 0.01, 10.0) {
                label = "Pattern spacing";
            }
        }
    }
    label
}

/// How an existing building is drawn in the site plan: its outline's line
/// and its hatch.
pub fn existing_fields(ui: &mut egui::Ui, x: &mut Existing) -> &'static str {
    let mut label = "";
    if crate::detailtool::line_look_ui(ui, &mut x.look) {
        label = "Existing building's line";
    }
    let l = pattern_fields(ui, &mut x.pattern);
    if !l.is_empty() {
        label = l;
    }
    label
}

fn m2(v: f64) -> String {
    format!("{} m²", crate::i18n::num(v, 2))
}

/// The parcels of the map something lies on: "225/1 (140,20 m²), 226/1
/// (2,10 m²)"; none without a map.
fn parcels_text(plot: &Plot, parts: &[creabim_geom::existing::Part]) -> Option<String> {
    let mut on: Vec<(String, bool, f64)> = vec![];
    for (b, holes) in parts {
        for p in plot.parcels_of(b, holes) {
            match on.iter_mut().find(|q| q.0 == p.0) {
                Some(q) => q.2 += p.2,
                None => on.push(p),
            }
        }
    }
    let text: Vec<String> = on
        .iter()
        .map(|p| format!("{} ({})", p.0, m2(p.2)))
        .collect();
    (!text.is_empty()).then(|| text.join(", "))
}

/// Whether a paved area counts in the plot, and what of it does.
fn plot_fields(
    ui: &mut egui::Ui,
    model: &Model,
    boundary: &[DVec2],
    holes: &[Vec<DVec2>],
    how: &mut OnPlot,
) -> bool {
    let was = *how;
    crate::app::helpui::combo(ui, "Counts in the plot")
        .selected_text(crate::i18n::tw(how.label()))
        .show_ui(ui, |ui| {
            for x in OnPlot::ALL {
                ui.selectable_value(how, x, crate::i18n::tw(x.label()));
            }
        });
    let t = crate::i18n::tr;
    let plot = Plot::of(model);
    let share = plot.share(boundary, holes, *how);
    weak(
        ui,
        format!(
            "{}: {}, {}: {}",
            t("Counted in the plot's paved areas"),
            m2(share.counted),
            t("not counted"),
            m2(share.elsewhere)
        ),
    );
    match parcels_text(&plot, &[(boundary.to_vec(), holes.to_vec())]) {
        Some(on) => weak(ui, format!("{} {on}", t("Lies on plot no."))),
        None if *how == OnPlot::Auto && !plot.known() => weak(
            ui,
            t("The map with the plot's parcels is not in the project: the whole area counts."),
        ),
        None => {}
    }
    *how != was
}

/// What an existing building adds to the plot's built-up area, and the
/// parcels it stands on.
pub fn standing_note(
    ui: &mut egui::Ui,
    model: &Model,
    parts: &[creabim_geom::existing::Part],
    x: &Existing,
) {
    let t = crate::i18n::tr;
    let of = |p: &[DVec2]| creabim_core::polygon::signed_area2(p).abs() / 2.0;
    let plot = Plot::of(model);
    let area: f64 = parts
        .iter()
        .map(|(b, h)| {
            if x.neighbour {
                of(b) - h.iter().map(|h| of(h)).sum::<f64>()
            } else {
                // only what stands on the plot's own parcels
                plot.share(b, h, creabim_core::site::OnPlot::Auto).counted
            }
        })
        .sum();
    weak(
        ui,
        format!(
            "{}: {}",
            if x.neighbour {
                t("Area, counted nowhere")
            } else {
                t("Counted in the plot's built-up area")
            },
            m2(area)
        ),
    );
    if let Some(on) = parcels_text(&plot, parts) {
        weak(ui, format!("{} {on}", t("Lies on plot no.")));
    }
}

fn site_fields(ui: &mut egui::Ui, model: &Model, s: &mut Site) -> &'static str {
    let mut label = "";
    let base = creabim_core::members::elevation(model, s.level);
    match &mut s.form {
        SiteForm::Terrain {
            boundary,
            top,
            thickness,
            points,
            contour,
        } => {
            if num(ui, "Top", top, -100.0, 1000.0) {
                label = "Terrain top";
            }
            if num(ui, "Depth", thickness, 0.05, 100.0) {
                label = "Terrain depth";
            }
            if num(ui, "Contours every", contour, 0.0, 50.0) {
                label = "Contour interval";
            }
            // Blender's rows (MU31): each spot a labelled row of X, Y, Z
            // filling the field column, the operator under them
            let mut remove = None;
            // a surveyed terrain has hundreds: the first are listed
            const LISTED: usize = 40;
            let more = points.len().saturating_sub(LISTED);
            for (i, q) in points.iter_mut().enumerate().take(LISTED) {
                crate::props::row(ui, &format!("Spot {}", i + 1), |ui| {
                    crate::props::flow(ui, |ui| {
                        ui.spacing_mut().item_spacing.x = 2.0;
                        let h = ui.spacing().interact_size.y;
                        let w = ((ui.available_width() - 26.0) / 3.0).max(30.0);
                        let mut changed = ui
                            .add_sized([w, h], crate::units::drag(&mut q.x))
                            .on_hover_text("X")
                            .changed();
                        changed |= ui
                            .add_sized([w, h], crate::units::drag(&mut q.y))
                            .on_hover_text("Y")
                            .changed();
                        changed |= ui
                            .add_sized([w, h], crate::units::drag(&mut q.z))
                            .on_hover_text(crate::i18n::t("Height above the level"))
                            .changed();
                        if changed {
                            label = "Spot height";
                        }
                        if crate::props::icon_button(ui, "x", "Remove this spot height").clicked() {
                            remove = Some(i);
                        }
                    })
                });
            }
            if more > 0 {
                weak(
                    ui,
                    format!("{} {more}", crate::i18n::tr("Spot heights not listed:")),
                );
            }
            if let Some(i) = remove {
                points.remove(i);
                label = "Remove spot height";
            }
            if crate::props::action(
                ui,
                "Spot heights",
                "Add",
                "A new spot height in the middle; type where it is and how high",
                true,
            )
            .clicked()
            {
                let n = boundary.len().max(1) as f64;
                let c = boundary.iter().copied().sum::<DVec2>() / n;
                points.push(DVec3::new(c.x, c.y, *top + 0.5));
                label = "Add spot height";
            }
            weak(
                ui,
                if points.is_empty() {
                    format!("Flat, at {}.", crate::units::elevation(base + *top))
                } else {
                    "Its surface runs through the spot heights.".to_string()
                },
            );
        }
        SiteForm::Area {
            top,
            thickness,
            pattern,
            layers,
            buildup,
            road,
            boundary,
            holes,
            on_plot,
        } => {
            if let Some(r) = road {
                if road_fields(ui, r) {
                    label = "Road";
                }
            }
            if num(ui, "Top", top, -100.0, 1000.0) {
                label = "Area top";
            }
            // a maker's build-up: its layers, each in the maker's range
            // (George 2026-12-03)
            {
                use creabim_core::paving::{self, BUILDUPS};
                let shown = if buildup.is_empty() {
                    crate::i18n::tw("One layer")
                } else {
                    crate::i18n::tw(buildup.clone())
                };
                crate::props::Combo::new("Build-up")
                    .selected_text(shown)
                    .show_ui(ui, |ui| {
                        if ui
                            .selectable_label(buildup.is_empty(), crate::i18n::tw("One layer"))
                            .clicked()
                            && !buildup.is_empty()
                        {
                            buildup.clear();
                            layers.clear();
                            label = "Area build-up";
                        }
                        for b in &BUILDUPS {
                            let on = buildup == b.name;
                            if ui.selectable_label(on, crate::i18n::tw(b.name)).clicked() && !on {
                                *buildup = b.name.into();
                                *layers = b.layers();
                                *thickness = b.thickness();
                                label = "Area build-up";
                            }
                        }
                    });
                let maker = paving::buildup(buildup);
                for (i, l) in layers.iter_mut().enumerate() {
                    let range = maker
                        .and_then(|b| b.layers.get(i))
                        .filter(|x| x.name == l.name)
                        .map(|x| x.range);
                    let (lo, hi) = range.unwrap_or((0.005, 2.0));
                    let name = l.name.clone();
                    let r = crate::props::row(ui, &name, |ui| {
                        crate::props::fill(ui, crate::units::drag(&mut l.thickness)).changed()
                    });
                    if r {
                        l.thickness = l.thickness.clamp(lo, hi);
                        label = "Layer thickness";
                    }
                    // the material a section fills it with (George
                    // 2026-12-04)
                    {
                        let materials: Vec<(ElementId, String)> = model
                            .iter()
                            .filter(|e| matches!(e.kind, ElementKind::Material(_)))
                            .map(|e| (e.id, crate::i18n::tr(&e.name)))
                            .collect();
                        let now = paving::layer_material(model, l);
                        let shown = now
                            .and_then(|c| materials.iter().find(|m| m.0 == c))
                            .map_or_else(|| crate::i18n::tr("None"), |m| m.1.clone());
                        let mut pick = now;
                        crate::props::Combo::new("Material")
                            .id_salt(("area-layer-material", i))
                            .selected_text(shown)
                            .show_ui(ui, |ui| {
                                for (id, n) in &materials {
                                    ui.selectable_value(&mut pick, Some(*id), n.as_str());
                                }
                            });
                        if pick != now {
                            l.material = pick;
                            label = "Layer material";
                        }
                    }
                    if let Some((lo, hi)) = range.filter(|(lo, hi)| hi > lo) {
                        // a technical regulation's "at least" has no top
                        weak(
                            ui,
                            if hi >= 1.0 {
                                format!("{} {:.0} mm", crate::i18n::tr("At least"), lo * 1000.0)
                            } else {
                                format!(
                                    "{} {:.0}–{:.0} mm",
                                    crate::i18n::tr("The maker's range:"),
                                    lo * 1000.0,
                                    hi * 1000.0
                                )
                            },
                        );
                    }
                }
                if !layers.is_empty() {
                    *thickness = layers.iter().map(|l| l.thickness).sum();
                    weak(
                        ui,
                        format!(
                            "{} {} · {}",
                            crate::i18n::tr("In all"),
                            crate::units::len(*thickness),
                            crate::i18n::tr(maker.map_or(paving::SOURCE, |b| b.source))
                        ),
                    );
                }
            }
            if layers.is_empty() && num(ui, "Depth", thickness, 0.005, 10.0) {
                label = "Area depth";
            }
            let l = pattern_fields(ui, pattern);
            if !l.is_empty() {
                label = l;
            }
            if plot_fields(ui, model, boundary, holes, on_plot) {
                label = "Area counted in the plot";
            }
        }
        SiteForm::Building {
            boundary,
            holes,
            existing,
        } => {
            crate::app::helpui::combo(ui, "Kind")
                .selected_text(crate::i18n::tw(existing.label()))
                .show_ui(ui, |ui| {
                    for n in [false, true] {
                        let x = Existing::new(n);
                        let on = existing.neighbour == n;
                        if ui
                            .selectable_label(on, crate::i18n::tw(x.label()))
                            .clicked()
                            && !on
                        {
                            *existing = x;
                            label = "Existing building's kind";
                        }
                    }
                });
            let l = existing_fields(ui, existing);
            if !l.is_empty() {
                label = l;
            }
            standing_note(ui, model, &[(boundary.clone(), holes.clone())], existing);
        }
        SiteForm::Earthwork {
            boundary,
            bottom,
            slope,
            pit,
            topsoil,
            to_ground,
            fill,
            fill_under,
        } => {
            crate::props::row(ui, "Kind", |ui| {
                crate::props::flow(ui, |ui| {
                    if ui
                        .selectable_label(*pit, crate::i18n::t("Building pit"))
                        .clicked()
                        && !*pit
                    {
                        *pit = true;
                        // a pit only digs
                        fill.clear();
                        fill_under.clear();
                        label = "Earthwork kind";
                    }
                    if ui
                        .selectable_label(!*pit, crate::i18n::t("Ground levelling"))
                        .clicked()
                        && *pit
                    {
                        *pit = false;
                        // its layers now run from the top down
                        for l in [&mut *fill, &mut *fill_under] {
                            l.reverse();
                            // the lowest fills what is left, the top one
                            // needs a thickness
                            if let [first, .., last] = l.as_mut_slice() {
                                first.thickness = last.thickness;
                                last.thickness = 0.0;
                            }
                        }
                        label = "Earthwork kind";
                    }
                })
            });
            if !*pit {
                crate::props::row(ui, "Fill up to", |ui| {
                    crate::props::flow(ui, |ui| {
                        for (g, l) in [(false, "A height"), (true, "The original ground")] {
                            if ui
                                .selectable_label(*to_ground == g, crate::i18n::t(l))
                                .clicked()
                                && *to_ground != g
                            {
                                *to_ground = g;
                                label = "Earthwork height";
                            }
                        }
                    })
                });
            }
            let what = if *pit { "Bottom" } else { "Height" };
            if (*pit || !*to_ground) && num(ui, what, bottom, -50.0, 50.0) {
                label = "Earthwork height";
            }
            if crate::props::row(ui, "Slopes", |ui| {
                crate::props::fill(
                    ui,
                    egui::DragValue::new(slope)
                        .range(0.0..=10.0)
                        .speed(0.05)
                        .max_decimals(2)
                        .prefix("1:"),
                )
                .changed()
            }) {
                label = "Earthwork slopes";
            }
            if num(ui, "Topsoil", topsoil, 0.0, 2.0) {
                label = "Topsoil depth";
            }
            weak(
                ui,
                crate::i18n::tr(if *pit {
                    "Only digs: down to its bottom, its sides sloping up to the ground. To fill it again and to raise the ground draw Ground levelling over it."
                } else if *to_ground {
                    "Fills the pits under it up to the ground as it was; the ground stays."
                } else {
                    "The ground levelled at its height, sloping to the ground round it: cut where it was higher, filled where lower, the pits under it too. The terrain follows it."
                }),
            );
            if *pit {
                let low = creabim_core::earthworks::lowest_ground(model, boundary);
                let z = base + *bottom;
                if low.is_some_and(|l| l < z - 0.005) {
                    weak(
                        ui,
                        format!(
                            "{} {} m",
                            crate::i18n::tr("Part of the pit's bottom is above the ground and digs nothing there. The lowest ground under it:"),
                            crate::i18n::num(low.unwrap_or(z), 3)
                        ),
                    );
                }
            }
            // a pit has a fill of its own only in projects from before
            if !*pit || !fill.is_empty() || !fill_under.is_empty() {
                let down = !*pit;
                let (out, under) = if down {
                    ("Fill round the house", "Fill under the floor")
                } else {
                    ("Back-fill outside the house", "Back-fill under the floor")
                };
                if fill_rows(ui, model, out, "fill_out", down, fill) {
                    label = "Back-fill";
                }
                if fill_rows(ui, model, under, "fill_under", down, fill_under) {
                    label = "Back-fill";
                }
            }
        }
        SiteForm::Plant {
            position,
            base: b,
            form,
            canopy,
            height,
        } => {
            crate::props::Combo::new("Form")
                .selected_text(crate::i18n::tw(form.label()))
                .show_ui(ui, |ui| {
                    for f in PlantForm::ALL {
                        if ui
                            .selectable_value(form, f, crate::i18n::tw(f.label()))
                            .changed()
                        {
                            label = "Plant form";
                        }
                    }
                });
            if num(ui, "Canopy", canopy, 0.1, 50.0) {
                label = "Canopy";
            }
            if num(ui, "Height", height, 0.1, 100.0) {
                label = "Plant height";
            }
            if num(ui, "Base", b, -100.0, 1000.0) {
                label = "Plant base";
            }
            if num(ui, "X", &mut position.x, -1e4, 1e4) | num(ui, "Y", &mut position.y, -1e4, 1e4) {
                label = "Move plant";
            }
        }
    }
    label
}

#[cfg(test)]
mod tests {
    use super::*;
    use creabim_core::sample::sample_house;

    fn setup() -> (Document, ElementId, PlanState, Selection) {
        let doc = Document::from_model(sample_house());
        let level = doc
            .model()
            .levels()
            .min_by(|a, b| a.1.elevation.total_cmp(&b.1.elevation))
            .unwrap()
            .0
            .id;
        (doc, level, PlanState::default(), Selection::default())
    }

    #[test]
    fn a_coping_follows_the_wall_clicked() {
        let (mut doc, level, mut st, mut sel) = setup();
        let (wid, mid) = doc
            .model()
            .iter()
            .find_map(|e| match &e.kind {
                ElementKind::Wall(w) if w.level == level && w.curtain.is_none() => {
                    Some((e.id, (w.start + w.end) / 2.0))
                }
                _ => None,
            })
            .unwrap();
        click(&mut doc, level, Tool::Sweep, mid, &mut st, &mut sel).unwrap();
        let id = sel.all()[0];
        let e = doc.model().get(id).unwrap();
        let ElementKind::Part(p) = &e.kind else {
            panic!("not a part")
        };
        assert_eq!(p.host(), Some(wid));
        // undo takes it away again
        doc.undo();
        assert!(doc.model().get(id).is_none());
    }

    #[test]
    fn a_free_sweep_is_clicked_point_by_point() {
        let (mut doc, level, mut st, mut sel) = setup();
        st.parts.profile = SweepProfile::Steps;
        st.parts.size = SweepProfile::Steps.defaults();
        let far = DVec2::new(-40.0, -40.0);
        for p in [far, far + DVec2::X * 1.5, far + DVec2::X * 1.5] {
            click(&mut doc, level, Tool::Sweep, p, &mut st, &mut sel).unwrap();
        }
        let ElementKind::Part(p) = &doc.model().get(sel.all()[0]).unwrap().kind else {
            panic!("not a part")
        };
        assert!(
            matches!(&p.form, Form::Sweep { path: Path::Points { points, .. }, .. } if points.len() == 2)
        );
        assert!(st.parts.path.is_empty());
    }

    #[test]
    fn outlines_make_parts_and_site_with_their_materials() {
        let (mut doc, level, _, _) = setup();
        let sq = creabim_core::polygon::rectangle(DVec2::new(30.0, 30.0), DVec2::new(34.0, 36.0));
        for make in [
            Make::Extrusion {
                base: 0.0,
                height: 1.0,
                void: false,
            },
            Make::Terrain { thickness: 0.5 },
            Make::Area(1),
        ] {
            let (_, id) = finish_outline(&mut doc, level, sq.clone(), &make).unwrap();
            let e = doc.model().get(id.unwrap()).unwrap();
            match make {
                Make::Extrusion { .. } => assert!(matches!(e.kind, ElementKind::Part(_))),
                _ => assert!(creabim_core::material_of(doc.model(), e).is_some()),
            }
        }
        // the driveway's material came from the library, once
        let (_, id) = finish_outline(&mut doc, level, sq, &Make::Area(1)).unwrap();
        assert!(id.is_some());
        let n = doc
            .model()
            .iter()
            .filter(|e| e.name == "Block paving" && matches!(e.kind, ElementKind::Material(_)))
            .count();
        assert_eq!(n, 1);
    }

    #[test]
    fn a_premac_area_has_premacs_layers_and_they_are_taken_off() {
        let (mut doc, level, _, _) = setup();
        // a parking space 2,5 × 5 m
        let sq = creabim_core::polygon::rectangle(DVec2::new(30.0, 30.0), DVec2::new(32.5, 35.0));
        let i = AREAS
            .iter()
            .position(|a| a.label == "Parking, cars up to 3,5 t, PREMAC")
            .unwrap();
        for a in AREAS {
            if let Some(b) = a.buildup.and_then(creabim_core::paving::buildup) {
                assert!((a.thickness - b.thickness()).abs() < 1e-9, "{}", a.label);
            }
        }
        let (_, id) = finish_outline(&mut doc, level, sq, &Make::Area(i)).unwrap();
        let e = doc.model().get(id.unwrap()).unwrap();
        let ElementKind::Site(s) = &e.kind else {
            panic!()
        };
        let SiteForm::Area {
            layers, thickness, ..
        } = &s.form
        else {
            panic!()
        };
        assert_eq!(layers.len(), 4);
        assert!((thickness - 0.52).abs() < 1e-9);
        let lines: Vec<_> = creabim_core::takeoff::paving_lines(doc.model())
            .into_iter()
            .filter(|l| l.element == e.id)
            .collect();
        // four layers, the joints' sand and the compacted ground
        assert_eq!(lines.len(), 6);
        assert!(lines.iter().all(|l| (l.quantity.area - 12.5).abs() < 1e-9));
        assert!((lines[0].quantity.volume - 1.0).abs() < 1e-9);
        assert!(lines[0].label.as_deref().unwrap().ends_with("80 mm"));
    }

    #[test]
    fn planting_places_a_plant() {
        let (mut doc, level, mut st, mut sel) = setup();
        st.parts.plant = PlantForm::Palm;
        click(
            &mut doc,
            level,
            Tool::Planting,
            DVec2::new(20.0, 0.0),
            &mut st,
            &mut sel,
        )
        .unwrap();
        let e = doc.model().get(sel.all()[0]).unwrap();
        assert!(matches!(&e.kind, ElementKind::Site(s) if s.is_plant()));
        assert_eq!(e.name, "Palm");
    }
}
