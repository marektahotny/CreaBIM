//! Layered assemblies: named build-ups of material layers that walls,
//! slabs and roofs are made of, like Revit's compound structures or
//! ArchiCAD's composites.
//!
//! An assembly is an element of its own, so it saves with the project, has
//! a name, and many elements share it: editing it changes all of them. Its
//! layers run from the exterior face of a wall inwards, and from the top of
//! a slab or roof down. Each has a material from the project's materials
//! (none for an air gap), a thickness and a function. The structure layers,
//! and whatever lies between them, are the core: where walls meet at a T,
//! the core of the wall that ends runs on to the other wall's core.
//!
//! An element with an assembly keeps its own `thickness`, always equal to
//! the assembly's total: every edit here sets both, so code that only knows
//! thicknesses keeps working, and an element whose assembly goes missing
//! is simply a single-material element again.

use crate::{Element, ElementId, ElementKind, Model, Transaction, Wall};
use serde::{Deserialize, Serialize};

/// What a layer does, as Revit and IFC name layer functions.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
pub enum LayerFunction {
    /// Load-bearing: the core.
    #[default]
    Structure,
    /// A backing for a finish, such as a screed or sheathing.
    Substrate,
    /// Thermal insulation.
    Insulation,
    /// A ventilated cavity, usually with no material.
    AirGap,
    /// A thin membrane: damp proofing, vapour control, roofing felt.
    Membrane,
    /// A surface layer: plaster, cladding, floor finish, tiles.
    Finish,
}

impl LayerFunction {
    pub const ALL: [LayerFunction; 6] = [
        LayerFunction::Structure,
        LayerFunction::Substrate,
        LayerFunction::Insulation,
        LayerFunction::AirGap,
        LayerFunction::Membrane,
        LayerFunction::Finish,
    ];

    pub fn label(self) -> &'static str {
        match self {
            LayerFunction::Structure => "Structure",
            LayerFunction::Substrate => "Substrate",
            LayerFunction::Insulation => "Insulation",
            LayerFunction::AirGap => "Air gap",
            LayerFunction::Membrane => "Membrane",
            LayerFunction::Finish => "Finish",
        }
    }

    /// `IfcMaterialLayer.Category`, using IFC4's recommended values where
    /// there is one.
    pub fn ifc_category(self) -> &'static str {
        match self {
            LayerFunction::Structure => "LoadBearing",
            LayerFunction::Substrate => "Substrate",
            LayerFunction::Insulation => "Insulation",
            LayerFunction::AirGap => "AirGap",
            LayerFunction::Membrane => "Membrane",
            LayerFunction::Finish => "Finish",
        }
    }

    /// The function an IFC layer had, from its category and whether it is
    /// ventilated (an air layer).
    pub fn from_ifc(category: &str, ventilated: bool) -> LayerFunction {
        if ventilated {
            return LayerFunction::AirGap;
        }
        let c = category.trim().to_ascii_lowercase();
        LayerFunction::ALL
            .into_iter()
            .find(|f| {
                f.ifc_category().eq_ignore_ascii_case(&c) || f.label().eq_ignore_ascii_case(&c)
            })
            .unwrap_or(if c.contains("insul") {
                LayerFunction::Insulation
            } else if c.contains("finish") || c.contains("cladding") {
                LayerFunction::Finish
            } else if c.contains("air") {
                LayerFunction::AirGap
            } else if c.contains("membrane") {
                LayerFunction::Membrane
            } else {
                LayerFunction::Structure
            })
    }
}

/// One layer of an assembly.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Layer {
    #[serde(default)]
    pub function: LayerFunction,
    /// What it is made of; `None` for an air gap, or "by element".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub material: Option<ElementId>,
    /// In metres.
    pub thickness: f64,
    /// Where elements meet, which layers run through which: lower runs
    /// through higher. `None` takes its function's
    /// ([`crate::joins::layer_priority`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub priority: Option<u8>,
}

impl Layer {
    pub fn new(function: LayerFunction, material: Option<ElementId>, thickness: f64) -> Self {
        Self {
            function,
            material,
            thickness,
            priority: None,
        }
    }

    /// Its join priority: its own, or its function's.
    pub fn join_priority(&self) -> u8 {
        crate::joins::layer_priority(self.function, self.priority)
    }
}

/// What kind of element an assembly is for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AssemblyUse {
    #[default]
    Wall,
    Floor,
    Roof,
    /// A ceiling (podhľad) hung under a floor or a roof.
    Ceiling,
}

impl AssemblyUse {
    pub const ALL: [AssemblyUse; 4] = [
        AssemblyUse::Wall,
        AssemblyUse::Floor,
        AssemblyUse::Roof,
        AssemblyUse::Ceiling,
    ];

    pub fn label(self) -> &'static str {
        match self {
            AssemblyUse::Wall => "Walls",
            AssemblyUse::Floor => "Floors and slabs",
            AssemblyUse::Roof => "Roofs",
            AssemblyUse::Ceiling => "Ceilings",
        }
    }

    /// The use that fits an element: walls, slabs, roofs.
    pub fn of(kind: &ElementKind) -> Option<AssemblyUse> {
        match kind {
            ElementKind::Wall(_) => Some(AssemblyUse::Wall),
            ElementKind::Slab(_) => Some(AssemblyUse::Floor),
            ElementKind::Roof(_) => Some(AssemblyUse::Roof),
            ElementKind::Ceiling(_) | ElementKind::Soffit(_) => Some(AssemblyUse::Ceiling),
            _ => None,
        }
    }

    /// Which face the first layer is on, for the editor.
    pub fn first_face(self) -> &'static str {
        match self {
            AssemblyUse::Wall => "Exterior",
            AssemblyUse::Floor | AssemblyUse::Roof | AssemblyUse::Ceiling => "Top",
        }
    }

    pub fn last_face(self) -> &'static str {
        match self {
            AssemblyUse::Wall => "Interior",
            AssemblyUse::Floor | AssemblyUse::Roof | AssemblyUse::Ceiling => "Underside",
        }
    }
}

/// A layered build-up. The element's name is the assembly's name.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Assembly {
    #[serde(default)]
    pub usage: AssemblyUse,
    /// From the exterior face (walls) or the top (slabs, roofs).
    pub layers: Vec<Layer>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub description: String,
    /// Its fire resistance as the designer states it ("REW 90/D1",
    /// "REI 30"): what the fire checks (STN 92 0201-2 table 5, the
    /// separation distances) compare; empty is not stated.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub fire_resistance: String,
    /// Which of a wall's layers turn into its windows' reveals.
    #[serde(default, skip_serializing_if = "RevealWrap::is_default")]
    pub wrap: RevealWrap,
    /// What its U is counted for ([`crate::thermal`]); none takes its
    /// use's usual: an outside wall, a floor over outside air, a roof.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thermal: Option<crate::thermal::Boundary>,
    /// A wall's plinth (sokel): XPS on a membrane below a line over the
    /// finished ground ([`crate::plinth`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plinth: Option<crate::plinth::Plinth>,
    /// The least thermal resistance R it must have, m²K/W, as the
    /// designer requires it (George 2026-12-08: a ceiling under a truss
    /// roof R ≥ 10); checked with the timber in its insulation
    /// ([`crate::thermal::bridged`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub r_required: Option<f64>,
    /// A ceiling's metal substructure, a maker's system by its key
    /// ([`crate::ceilinggrid::SYSTEMS`]): its weight and its parts (CD/UD
    /// profiles, hangers, connectors, screws) go to the loads and the
    /// take-off (George 2026-12-08).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grid: Option<String>,
    /// A drywall partition or lining wall of a maker's system catalogue
    /// by its id ([`crate::drywall::systems`], George 2026-12-09): the
    /// parts it takes per m² go to the take-off, its values show.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub drywall: Option<String>,
}

/// Which layers of a wall turn round the core's edge into the reveal of
/// a window and run to its frame: those outside the core, those inside
/// it, both or none.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum RevealWrap {
    #[default]
    Both,
    Exterior,
    Interior,
    None,
}

impl RevealWrap {
    pub const ALL: [RevealWrap; 4] = [
        RevealWrap::Both,
        RevealWrap::Exterior,
        RevealWrap::Interior,
        RevealWrap::None,
    ];

    pub fn is_default(&self) -> bool {
        *self == RevealWrap::Both
    }

    pub fn label(self) -> &'static str {
        match self {
            RevealWrap::Both => "Exterior and interior layers",
            RevealWrap::Exterior => "Exterior layers",
            RevealWrap::Interior => "Interior layers",
            RevealWrap::None => "None",
        }
    }
}

/// How thick insulation is where it turns into a reveal, m: it laps the
/// frame, usually 20 to 30 mm.
pub const REVEAL_INSULATION: f64 = 0.03;

/// The thickest layer, other than insulation, that turns into a reveal,
/// m: renders, plasters, boards and membranes do, a leaf of masonry not.
pub const REVEAL_MAX: f64 = 0.05;

/// A layer turned into a window's reveal: an L, its leg in the wall's
/// face lengthened into the opening and its foot along the jamb to the
/// frame.
#[derive(Clone, Debug, PartialEq)]
pub struct WrapLayer {
    /// The layer, as [`Band::index`].
    pub index: usize,
    /// The wall's face on its side, across the wall, and the way from
    /// there to the core (1 or −1).
    pub face: f64,
    pub inward: f64,
    /// Its depths from that face: where it starts and ends, and the
    /// frame's.
    pub d: f64,
    pub d_in: f64,
    pub frame: f64,
    /// How wide the layers under it are in the reveal, and it itself.
    pub under: f64,
    pub width: f64,
}

impl WrapLayer {
    /// The line across the wall it ends on at the frame.
    pub fn at_frame(&self) -> f64 {
        self.face + self.inward * self.frame
    }

    /// Its outline: `x` from the opening's edge into the opening, and
    /// the place across the wall.
    pub fn shape(&self) -> Vec<(f64, f64)> {
        let s = |depth: f64| self.face + self.inward * depth;
        let out = self.under + self.width;
        let mut pts = vec![(0.0, s(self.d)), (out, s(self.d))];
        if self.frame > self.d_in + 1e-6 {
            pts.extend([
                (out, s(self.frame)),
                (self.under, s(self.frame)),
                (self.under, s(self.d_in)),
            ]);
        } else {
            pts.push((out, s(self.d_in)));
        }
        pts.push((0.0, s(self.d_in)));
        pts
    }
}

/// The layers of `a` that turn into the reveals of a window of `wall`
/// whose frame stands from `frame.0` to `frame.1` across the wall
/// (PilonDesigner's `wrapStack`): on each side those before the frame,
/// insulation thinned to `lap`, what it laps over the frame
/// ([`REVEAL_INSULATION`] unless the window says).
pub fn reveal_wraps(a: &Assembly, wall: &Wall, frame: (f64, f64), lap: f64) -> Vec<WrapLayer> {
    if a.wrap == RevealWrap::None || a.layers.len() < 2 {
        return vec![];
    }
    let bands = wall_bands(a, wall);
    let (first, last) = a.core();
    let span = frame;
    let mut sides: Vec<Vec<&Band>> = vec![];
    if matches!(a.wrap, RevealWrap::Both | RevealWrap::Exterior) {
        sides.push(bands[..first].iter().collect());
    }
    if matches!(a.wrap, RevealWrap::Both | RevealWrap::Interior) {
        sides.push(bands[last + 1..].iter().rev().collect());
    }
    let mut out = vec![];
    for ls in sides {
        let Some(b0) = ls.first() else { continue };
        // the face is the first band's edge farther from the middle
        let (face, inward) = if b0.s0.abs() > b0.s1.abs() {
            (b0.s0, 1.0)
        } else {
            (b0.s1, -1.0)
        };
        let frame = if inward > 0.0 {
            span.0 - face
        } else {
            face - span.1
        }
        .max(0.0);
        let thick = |b: &Band| b.s1 - b.s0;
        // only those before the frame: with a frame set in the
        // insulation the layers behind it don't turn in
        let mut act = vec![];
        let mut acc = 0.0;
        for b in ls {
            if acc < frame - 1e-6 && b.function != LayerFunction::AirGap {
                act.push((b, acc));
            }
            acc += thick(b);
        }
        // and of those only the thin ones next to the core: a brick
        // leaf or a cladding on battens stops at the opening as it is,
        // and nothing outside it can turn in round it
        let turns =
            |b: &Band| b.function == LayerFunction::Insulation || thick(b) <= REVEAL_MAX + 1e-9;
        let keep = act.iter().rev().take_while(|(b, _)| turns(b)).count();
        let act = act.split_off(act.len() - keep);
        let widths: Vec<f64> = act
            .iter()
            .map(|(b, _)| {
                if b.function == LayerFunction::Insulation {
                    thick(b).min(lap.max(0.0))
                } else {
                    thick(b)
                }
            })
            .collect();
        for (k, (b, d)) in act.iter().enumerate() {
            out.push(WrapLayer {
                index: b.index,
                face,
                inward,
                d: *d,
                d_in: (d + thick(b)).min(frame),
                frame,
                under: widths[k + 1..].iter().sum(),
                width: widths[k],
            });
        }
    }
    out
}

/// The thinnest layer the editor and validation accept: 1 mm.
pub const MIN_LAYER: f64 = 0.001;

impl Assembly {
    pub fn new(usage: AssemblyUse, layers: Vec<Layer>) -> Self {
        Self {
            usage,
            layers,
            description: String::new(),
            fire_resistance: String::new(),
            wrap: RevealWrap::default(),
            thermal: None,
            plinth: None,
            r_required: None,
            grid: None,
            drywall: None,
        }
    }

    /// Total thickness: the sum of the layers.
    pub fn total(&self) -> f64 {
        self.layers.iter().map(|l| l.thickness).sum()
    }

    /// The core's layers, `first..=last`: from the first structure layer
    /// to the last; every layer when none is structure.
    pub fn core(&self) -> (usize, usize) {
        let s = |l: &Layer| l.function == LayerFunction::Structure;
        match (
            self.layers.iter().position(s),
            self.layers.iter().rposition(s),
        ) {
            (Some(a), Some(b)) => (a, b),
            _ => (0, self.layers.len().saturating_sub(1)),
        }
    }

    pub fn is_core(&self, i: usize) -> bool {
        let (a, b) = self.core();
        (a..=b).contains(&i)
    }

    /// Each layer's span from the first face, scaled to fill `thickness`
    /// (the element's own, normally the total already).
    pub fn spans(&self, thickness: f64) -> Vec<(f64, f64)> {
        let total = self.total();
        let k = if total > 1e-9 { thickness / total } else { 0.0 };
        let mut at = 0.0;
        self.layers
            .iter()
            .map(|l| {
                let a = at;
                at += l.thickness * k;
                (a, at)
            })
            .collect()
    }

    /// A short summary: "Brick 102 / Air gap 50 / …", thicknesses in mm.
    pub fn summary(&self, model: &Model) -> String {
        self.layers
            .iter()
            .map(|l| {
                let name = l
                    .material
                    .and_then(|m| model.get(m))
                    .filter(|e| matches!(e.kind, ElementKind::Material(_)))
                    .map_or(l.function.label(), |e| e.name.as_str());
                format!("{name} {}", trim_mm(l.thickness))
            })
            .collect::<Vec<_>>()
            .join(" / ")
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.layers.is_empty() {
            return Err("an assembly needs at least one layer".into());
        }
        if self
            .layers
            .iter()
            .any(|l| !l.thickness.is_finite() || l.thickness < MIN_LAYER - 1e-12)
        {
            return Err("every layer needs a thickness of at least 1 mm".into());
        }
        Ok(())
    }
}

/// A length in whole millimetres, or tenths where it has them ("12.5").
fn trim_mm(m: f64) -> String {
    let mm = m * 1000.0;
    if (mm - mm.round()).abs() < 1e-6 {
        format!("{}", mm.round() as i64)
    } else {
        format!("{:.1}", mm)
    }
}

/// One layer of a wall, placed across it: `s0..s1` is its span across the
/// wall (left of start → end positive, centreline 0).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Band {
    pub index: usize,
    pub s0: f64,
    pub s1: f64,
    pub material: Option<ElementId>,
    pub function: LayerFunction,
    pub core: bool,
    /// Its join priority ([`Layer::join_priority`]).
    pub priority: u8,
    /// How far it runs past the wall's start and end, edited by hand
    /// (see [`crate::Wall::layer_ends`]); zero for slabs and roofs.
    pub ext: [f64; 2],
    /// How far it runs below the wall's base and above its top, edited by
    /// hand; zero for slabs and roofs.
    pub vext: [f64; 2],
}

/// A wall's layers across it, exterior first. The exterior is on the
/// wall's right (the outside of walls drawn anticlockwise round a
/// building), or its left when flipped.
pub fn wall_bands(a: &Assembly, wall: &Wall) -> Vec<Band> {
    let t = wall.thickness / 2.0;
    a.spans(wall.thickness)
        .into_iter()
        .zip(&a.layers)
        .enumerate()
        .map(|(i, ((d0, d1), l))| {
            let (s0, s1) = if wall.flip {
                (t - d1, t - d0)
            } else {
                (-t + d0, -t + d1)
            };
            Band {
                index: i,
                s0,
                s1,
                material: l.material,
                function: l.function,
                core: a.is_core(i),
                priority: l.join_priority(),
                ext: wall.layer_ext(i),
                vext: wall.layer_vext(i),
            }
        })
        .collect()
}

/// The span of a wall's core across it, `(low, high)`.
pub fn wall_core(a: &Assembly, wall: &Wall) -> (f64, f64) {
    let bands = wall_bands(a, wall);
    let (i, j) = a.core();
    let (lo, hi) = (bands[i], bands[j]);
    (lo.s0.min(hi.s0), lo.s1.max(hi.s1))
}

/// A slab's or roof's layers, top first: each layer's depth below the top,
/// `(from, to)`, scaled to `thickness`.
pub fn depth_bands(a: &Assembly, thickness: f64) -> Vec<Band> {
    a.spans(thickness)
        .into_iter()
        .zip(&a.layers)
        .enumerate()
        .map(|(i, ((d0, d1), l))| Band {
            index: i,
            s0: d0,
            s1: d1,
            material: l.material,
            function: l.function,
            core: a.is_core(i),
            priority: l.join_priority(),
            ext: [0.0; 2],
            vext: [0.0; 2],
        })
        .collect()
}

/// An element's assembly slot: `Some(None)` for a wall, slab or roof with
/// none, `None` for kinds that can't have one.
pub fn assembly_slot(e: &Element) -> Option<Option<ElementId>> {
    match &e.kind {
        ElementKind::Wall(w) => Some(w.assembly),
        ElementKind::Slab(s) => Some(s.assembly),
        ElementKind::Roof(r) => Some(r.assembly),
        ElementKind::Ceiling(c) => Some(c.assembly),
        ElementKind::Soffit(s) => Some(s.assembly),
        _ => None,
    }
}

/// The assembly an element is built of, if it has one that still exists
/// and has layers.
pub fn assembly_of<'a>(model: &'a Model, e: &Element) -> Option<(&'a Element, &'a Assembly)> {
    let id = assembly_slot(e)??;
    let a = model.get(id)?;
    match &a.kind {
        ElementKind::Assembly(asm) if !asm.layers.is_empty() && asm.total() > 1e-9 => {
            Some((a, asm))
        }
        _ => None,
    }
}

/// The element's thickness set to `t` the way each kind keeps it: a slab
/// keeps its top where it is.
fn set_thickness(e: &mut Element, t: f64) {
    match &mut e.kind {
        ElementKind::Wall(w) => w.thickness = t,
        ElementKind::Slab(s) => s.set_thickness(t, false),
        ElementKind::Roof(r) => r.thickness = t,
        ElementKind::Ceiling(c) => c.thickness = t,
        ElementKind::Soffit(s) => s.thickness = t,
        _ => {}
    }
}

fn thickness(e: &Element) -> Option<f64> {
    match &e.kind {
        ElementKind::Wall(w) => Some(w.thickness),
        ElementKind::Slab(s) => Some(s.thickness),
        ElementKind::Roof(r) => Some(r.thickness),
        ElementKind::Ceiling(c) => Some(c.thickness),
        ElementKind::Soffit(s) => Some(s.thickness),
        _ => None,
    }
}

/// Build `e` of `assembly` (`None`: back to a single material, keeping its
/// thickness). False for kinds that can't have one.
pub fn set_assembly(model: &Model, e: &mut Element, assembly: Option<ElementId>) -> bool {
    match &mut e.kind {
        ElementKind::Wall(w) => w.assembly = assembly,
        ElementKind::Slab(s) => s.assembly = assembly,
        ElementKind::Roof(r) => r.assembly = assembly,
        ElementKind::Ceiling(c) => c.assembly = assembly,
        ElementKind::Soffit(s) => s.assembly = assembly,
        _ => return false,
    }
    let layers = assembly_of(model, e).map(|(_, a)| {
        set_thickness(e, a.total());
        a.layers.len()
    });
    // a layer the new type doesn't have drops its edited ends and edges
    let keep = layers.unwrap_or(0);
    match &mut e.kind {
        ElementKind::Wall(w) => w.layer_ends.retain(|l| l.layer < keep),
        ElementKind::Slab(s) => s.layer_edges.retain(|l| l.layer < keep),
        ElementKind::Roof(r) => r.layer_edges.retain(|l| l.layer < keep),
        _ => {}
    }
    true
}

/// Every assembly of the model: (id, name, assembly), in model order.
pub fn assemblies(model: &Model) -> Vec<(ElementId, &str, &Assembly)> {
    model
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::Assembly(a) => Some((e.id, e.name.as_str(), a)),
            _ => None,
        })
        .collect()
}

/// The elements built of an assembly.
pub fn users(model: &Model, assembly: ElementId) -> Vec<ElementId> {
    model
        .iter()
        .filter(|e| assembly_slot(e) == Some(Some(assembly)))
        .map(|e| e.id)
        .collect()
}

/// Make `assembly` what each of `elements` is built of (those it fits).
/// Returns the transaction and how many elements it changes.
pub fn assign(
    model: &Model,
    elements: &[ElementId],
    assembly: Option<ElementId>,
) -> (Transaction, usize) {
    let fits = |e: &Element| match assembly.and_then(|a| model.get(a)).map(|a| &a.kind) {
        Some(ElementKind::Assembly(a)) => AssemblyUse::of(&e.kind) == Some(a.usage),
        _ => assembly.is_none(),
    };
    let mut tx = Transaction::new("Assign assembly");
    let mut n = 0;
    for id in elements {
        let Some(e) = model.get(*id) else { continue };
        if assembly_slot(e).is_none() || !fits(e) {
            continue;
        }
        let mut after = e.clone();
        set_assembly(model, &mut after, assembly);
        if after != *e {
            tx = tx.replace(e.clone(), after);
            n += 1;
        }
    }
    (tx, n)
}

/// Change an assembly, and the thickness of everything built of it to
/// its new total. One undo step.
pub fn edit(model: &Model, id: ElementId, new: Assembly, label: &str) -> Option<Transaction> {
    let e = model.get(id)?;
    let ElementKind::Assembly(_) = &e.kind else {
        return None;
    };
    let mut after = e.clone();
    let total = new.total();
    after.kind = ElementKind::Assembly(new);
    let mut tx = Transaction::new(label).replace(e.clone(), after);
    if total > 1e-9 {
        for u in users(model, id) {
            let Some(ue) = model.get(u) else { continue };
            if thickness(ue).is_some_and(|t| (t - total).abs() > 1e-9) {
                let mut ua = ue.clone();
                set_thickness(&mut ua, total);
                tx = tx.replace(ue.clone(), ua);
            }
        }
    }
    Some(tx)
}

/// Delete an assembly; what was built of it keeps its thickness, as a
/// single-material element. One undo step.
pub fn delete(model: &Model, id: ElementId) -> Transaction {
    let (mut tx, _) = assign(model, &users(model, id), None);
    tx.label = "Delete assembly".into();
    tx.remove_cascade(model, id)
}

/// A name no other assembly of the model has: `base`, else `base 2`...
pub fn unique_name(model: &Model, base: &str) -> String {
    let taken: Vec<&str> = assemblies(model).into_iter().map(|(_, n, _)| n).collect();
    if !taken.contains(&base) {
        return base.to_string();
    }
    (2..)
        .map(|i| format!("{base} {i}"))
        .find(|n| !taken.contains(&n.as_str()))
        .expect("an unused name exists")
}

/// A copy of an assembly under an unused name, not yet in the model.
pub fn duplicate(model: &Model, id: ElementId) -> Option<Element> {
    let e = model.get(id)?;
    let ElementKind::Assembly(a) = &e.kind else {
        return None;
    };
    let name = unique_name(model, &format!("{} copy", e.name));
    Some(Element::new(name, ElementKind::Assembly(a.clone())))
}

/// A layer of a starter assembly: function, library material, millimetres.
type Starter = (LayerFunction, Option<&'static str>, f64);

/// The starter assemblies: (name, use, description, layers).
pub const STARTERS: &[(&str, AssemblyUse, &str, &[Starter])] = &[
    (
        "Exterior wall 365, brick cavity",
        AssemblyUse::Wall,
        "Brick outer leaf, ventilated cavity, insulation, block inner leaf, plaster",
        &[
            (LayerFunction::Finish, Some("Brick, common red"), 102.0),
            (LayerFunction::AirGap, None, 50.0),
            (
                LayerFunction::Insulation,
                Some("Insulation, mineral wool"),
                100.0,
            ),
            (LayerFunction::Structure, Some("Block, concrete"), 100.0),
            (LayerFunction::Finish, Some("Plaster, gypsum"), 13.0),
        ],
    ),
    (
        "Interior wall 126, block",
        AssemblyUse::Wall,
        "Plastered blockwork partition",
        &[
            (LayerFunction::Finish, Some("Plaster, gypsum"), 13.0),
            (LayerFunction::Structure, Some("Block, concrete"), 100.0),
            (LayerFunction::Finish, Some("Plaster, gypsum"), 13.0),
        ],
    ),
    (
        "Floor 300, concrete",
        AssemblyUse::Floor,
        "Tiles on screed on insulation on a concrete slab",
        &[
            (LayerFunction::Finish, Some("Ceramic tile"), 8.0),
            (LayerFunction::Substrate, Some("Lepidlo na dlažbu"), 2.0),
            (LayerFunction::Substrate, Some("Screed, cement"), 65.0),
            (LayerFunction::Insulation, Some("Insulation, EPS"), 25.0),
            (
                LayerFunction::Structure,
                Some("Concrete, cast in place"),
                200.0,
            ),
        ],
    ),
    (
        "Pitched roof 288, tiled",
        AssemblyUse::Roof,
        "Clay tiles on battens, membrane, insulation, rafters, plasterboard ceiling",
        &[
            (LayerFunction::Finish, Some("Roof tile, clay"), 25.0),
            (LayerFunction::AirGap, None, 38.0),
            (LayerFunction::Membrane, Some("Membrane, bitumen"), 2.0),
            (
                LayerFunction::Insulation,
                Some("Insulation, wood fibre"),
                60.0,
            ),
            (LayerFunction::Structure, Some("Timber, softwood"), 150.0),
            (LayerFunction::Finish, Some("Plasterboard"), 13.0),
        ],
    ),
];

/// Add the starter assemblies the model doesn't have yet (by name), with
/// the library materials they use that it doesn't have. Returns the
/// transaction and the ids of the starters (new or already there).
pub fn add_starters(model: &Model) -> (Transaction, Vec<ElementId>) {
    let mut tx = Transaction::new("Add starter assemblies");
    let mut materials: Vec<(String, ElementId)> = crate::library::materials(model)
        .into_iter()
        .map(|(id, n, _)| (n.to_string(), id))
        .collect();
    let mut ids = vec![];
    for (name, usage, description, layers) in STARTERS {
        if let Some((id, _, _)) = assemblies(model).into_iter().find(|(_, n, _)| n == name) {
            ids.push(id);
            continue;
        }
        let mut out = vec![];
        for (function, material, mm) in layers.iter() {
            let mut m = None;
            if let Some(name) = material {
                // the Slovak base's material where it has the same one
                let same = crate::samemat::canonical(name);
                if let Some((_, id)) = materials.iter().find(|(n, _)| n == same) {
                    m = Some(*id);
                } else if let Some(e) = crate::skbase::base_material(same) {
                    m = Some(e.id);
                    materials.push((same.to_string(), e.id));
                    tx = tx.insert(e);
                } else if let Some(entry) = crate::library::LIBRARY.iter().find(|e| e.name == *name)
                {
                    let e = entry.element();
                    m = Some(e.id);
                    materials.push((name.to_string(), e.id));
                    tx = tx.insert(e);
                }
            }
            out.push(Layer::new(*function, m, mm / 1000.0));
        }
        let mut a = Assembly::new(*usage, out);
        a.description = description.to_string();
        let e = Element::new(*name, ElementKind::Assembly(a));
        ids.push(e.id);
        tx = tx.insert(e);
    }
    (tx, ids)
}

/// When a material is deleted, the layers made of it take `replacement`.
pub fn replace_material(
    model: &Model,
    material: ElementId,
    replacement: Option<ElementId>,
) -> Vec<(Element, Element)> {
    model
        .iter()
        .filter_map(|e| {
            let ElementKind::Assembly(a) = &e.kind else {
                return None;
            };
            if !a.layers.iter().any(|l| l.material == Some(material)) {
                return None;
            }
            let mut a = a.clone();
            for l in &mut a.layers {
                if l.material == Some(material) {
                    l.material = replacement;
                }
            }
            let mut after = e.clone();
            after.kind = ElementKind::Assembly(a);
            Some((e.clone(), after))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Document;

    fn house_with_starters() -> (Document, Vec<ElementId>) {
        let mut doc = Document::from_model(crate::sample::sample_house());
        let (tx, ids) = add_starters(doc.model());
        doc.commit(tx).unwrap();
        (doc, ids)
    }

    #[test]
    fn starters_add_once_with_their_materials() {
        let (doc, ids) = house_with_starters();
        assert_eq!(ids.len(), STARTERS.len());
        let wall = match &doc.model().get(ids[0]).unwrap().kind {
            ElementKind::Assembly(a) => a.clone(),
            _ => unreachable!(),
        };
        assert!((wall.total() - 0.365).abs() < 1e-9);
        assert_eq!(wall.core(), (3, 3));
        assert!(wall.layers[1].material.is_none());
        assert!(wall.layers.iter().enumerate().all(|(i, l)| {
            l.material.is_none() || doc.model().get(l.material.unwrap()).is_some() || i == 1
        }));
        // a second time adds nothing
        let (tx, again) = add_starters(doc.model());
        assert!(tx.ops.is_empty());
        assert_eq!(again, ids);
    }

    #[test]
    fn assigning_and_editing_keep_thicknesses_in_step() {
        let (mut doc, ids) = house_with_starters();
        let walls: Vec<ElementId> = doc
            .model()
            .iter()
            .filter(|e| matches!(e.kind, ElementKind::Wall(_)))
            .map(|e| e.id)
            .collect();
        let slab = doc
            .model()
            .iter()
            .find(|e| matches!(e.kind, ElementKind::Slab(_)))
            .unwrap()
            .clone();
        let mut all = walls.clone();
        all.push(slab.id);
        // a wall assembly only goes on walls
        let (tx, n) = assign(doc.model(), &all, Some(ids[0]));
        assert_eq!(n, walls.len());
        doc.commit(tx).unwrap();
        for w in &walls {
            let ElementKind::Wall(w) = &doc.model().get(*w).unwrap().kind else {
                unreachable!()
            };
            assert!((w.thickness - 0.365).abs() < 1e-9);
        }
        // a thicker layer thickens every wall built of it, in one step
        let ElementKind::Assembly(mut a) = doc.model().get(ids[0]).unwrap().kind.clone() else {
            unreachable!()
        };
        a.layers[2].thickness = 0.150;
        let tx = edit(doc.model(), ids[0], a, "Layer thickness").unwrap();
        doc.commit(tx).unwrap();
        let ElementKind::Wall(w) = &doc.model().get(walls[0]).unwrap().kind else {
            unreachable!()
        };
        assert!((w.thickness - 0.415).abs() < 1e-9);
        // the slab keeps its top when it takes the floor
        let (tx, n) = assign(doc.model(), &[slab.id], Some(ids[2]));
        assert_eq!(n, 1);
        doc.commit(tx).unwrap();
        let (ElementKind::Slab(before), ElementKind::Slab(after)) =
            (&slab.kind, &doc.model().get(slab.id).unwrap().kind)
        else {
            unreachable!()
        };
        assert!((after.thickness - 0.3).abs() < 1e-9);
        assert!((after.top_offset - before.top_offset).abs() < 1e-9);
        // deleting the assembly leaves single-material walls as thick as they were
        let model = doc.model().clone();
        doc.commit(delete(&model, ids[0])).unwrap();
        let ElementKind::Wall(w) = &doc.model().get(walls[0]).unwrap().kind else {
            unreachable!()
        };
        assert_eq!(w.assembly, None);
        assert!((w.thickness - 0.415).abs() < 1e-9);
        doc.undo();
        assert_eq!(users(doc.model(), ids[0]).len(), walls.len());
    }

    #[test]
    fn bands_run_from_the_exterior_on_the_right() {
        let (doc, ids) = house_with_starters();
        let ElementKind::Assembly(a) = &doc.model().get(ids[0]).unwrap().kind else {
            unreachable!()
        };
        let mut w = Wall {
            level: ElementId::new(),
            start: glam::DVec2::ZERO,
            end: glam::DVec2::new(4.0, 0.0),
            thickness: 0.365,
            height: 3.0,
            base_offset: 0.0,
            material: None,
            assembly: Some(ids[0]),
            flip: false,
            location: Default::default(),
            top: Default::default(),
            disallow_join: [false; 2],
            attach_top: vec![],
            attach_base: vec![],
            curtain: None,
            layer_ends: vec![],
            bulge: 0.0,
            bearing: None,
            fire_partial: false,
            fire_partial_off: false,
            no_fire_barriers: false,
            shape: None,
            plinth_steps: Vec::new(),
        };
        let b = wall_bands(a, &w);
        assert!((b[0].s0 + 0.1825).abs() < 1e-9 && (b[0].s1 + 0.0805).abs() < 1e-9);
        assert!((b[4].s1 - 0.1825).abs() < 1e-9);
        assert!(b[3].core && !b[2].core);
        let (c0, c1) = wall_core(a, &w);
        assert!((c1 - c0 - 0.1).abs() < 1e-9);
        w.flip = true;
        let b = wall_bands(a, &w);
        assert!((b[0].s1 - 0.1825).abs() < 1e-9);
        assert_eq!(a.summary(doc.model()).split(" / ").count(), 5);
    }

    #[test]
    fn functions_read_back_from_ifc_categories() {
        for f in LayerFunction::ALL {
            assert_eq!(LayerFunction::from_ifc(f.ifc_category(), false), f);
        }
        assert_eq!(
            LayerFunction::from_ifc("anything", true),
            LayerFunction::AirGap
        );
        assert_eq!(
            LayerFunction::from_ifc("Thermal insulation", false),
            LayerFunction::Insulation
        );
    }

    #[test]
    fn single_material_elements_from_older_files_still_read() {
        let level = "00000000-0000-0000-0000-000000000001";
        let wall = format!(
            r#"{{"level":"{level}","start":[0.0,0.0],"end":[4.0,0.0],"thickness":0.2,"height":3.0,"base_offset":0.0,"material":null}}"#
        );
        let w: Wall = serde_json::from_str(&wall).unwrap();
        assert_eq!((w.assembly, w.flip), (None, false));
        let slab = format!(
            r#"{{"level":"{level}","boundary":[[0.0,0.0],[4.0,0.0],[4.0,3.0]],"thickness":0.2}}"#
        );
        let s: crate::Slab = serde_json::from_str(&slab).unwrap();
        assert_eq!(s.assembly, None);
        let roof = format!(
            r#"{{"level":"{level}","boundary":[[0.0,0.0],[4.0,0.0],[4.0,3.0]],"shape":"Hip","pitch":30.0,"overhang":0.5,"thickness":0.25}}"#
        );
        let r: crate::Roof = serde_json::from_str(&roof).unwrap();
        assert_eq!(r.assembly, None);
        // and without one, nothing new is written: older CreaBIMs read them
        let out = serde_json::to_string(&w).unwrap();
        assert!(!out.contains("assembly") && !out.contains("flip"), "{out}");
        assert!(!serde_json::to_string(&s).unwrap().contains("assembly"));
        // a whole saved project, assemblies and all, reads back the same
        let (mut doc, ids) = house_with_starters();
        let walls: Vec<ElementId> = doc
            .model()
            .iter()
            .filter(|e| matches!(e.kind, ElementKind::Wall(_)))
            .map(|e| e.id)
            .collect();
        let (tx, _) = assign(doc.model(), &walls, Some(ids[0]));
        doc.commit(tx).unwrap();
        let back = Model::from_json(&doc.model().to_json()).unwrap();
        assert_eq!(&back, doc.model());
    }

    #[test]
    fn layers_turn_into_a_windows_reveal_and_insulation_thins() {
        use glam::DVec2;
        // render 10, insulation 150, brick 250, plaster 15: 425 thick
        let a = Assembly::new(
            AssemblyUse::Wall,
            vec![
                Layer::new(LayerFunction::Finish, None, 0.01),
                Layer::new(LayerFunction::Insulation, None, 0.15),
                Layer::new(LayerFunction::Structure, None, 0.25),
                Layer::new(LayerFunction::Finish, None, 0.015),
            ],
        );
        let wall = Wall::new(
            ElementId::new(),
            DVec2::ZERO,
            DVec2::new(5.0, 0.0),
            0.425,
            3.0,
        );
        let w = reveal_wraps(&a, &wall, (-0.04, 0.04), REVEAL_INSULATION);
        assert_eq!(w.iter().map(|l| l.index).collect::<Vec<_>>(), vec![0, 1, 3]);
        // the frame 172.5 mm in from either face
        assert!(w.iter().all(|l| (l.frame - 0.1725).abs() < 1e-9));
        // render outside the thinned insulation: 30 under it, 10 wide
        let render = &w[0];
        assert!((render.under - 0.03).abs() < 1e-9 && (render.width - 0.01).abs() < 1e-9);
        assert_eq!(render.shape().len(), 6);
        // insulation against the jamb, 30 mm, and on to the frame
        let ins = &w[1];
        assert!(ins.under.abs() < 1e-9 && (ins.width - 0.03).abs() < 1e-9);
        assert!((ins.d_in - 0.16).abs() < 1e-9);
        // plaster from the other face
        let plaster = &w[2];
        assert_eq!(plaster.inward, -render.inward);
        assert!((plaster.width - 0.015).abs() < 1e-9);
        // every outline stays between its face and the frame
        for l in &w {
            for (x, s) in l.shape() {
                assert!((0.0..=0.05).contains(&x));
                assert!(s.abs() <= 0.2125 + 1e-9 && s.abs() >= 0.04 - 1e-9, "{s}");
            }
        }
        // a brick leaf outside a cavity doesn't turn in, nor what is outside it
        let cavity = Assembly::new(
            AssemblyUse::Wall,
            vec![
                Layer::new(LayerFunction::Finish, None, 0.1),
                Layer::new(LayerFunction::AirGap, None, 0.04),
                Layer::new(LayerFunction::Insulation, None, 0.1),
                Layer::new(LayerFunction::Structure, None, 0.17),
                Layer::new(LayerFunction::Finish, None, 0.015),
            ],
        );
        let cw = reveal_wraps(&cavity, &wall, (-0.04, 0.04), REVEAL_INSULATION);
        assert_eq!(cw.iter().map(|l| l.index).collect::<Vec<_>>(), vec![2, 4]);
        let mut none = a.clone();
        none.wrap = RevealWrap::None;
        assert!(reveal_wraps(&none, &wall, (-0.04, 0.04), REVEAL_INSULATION).is_empty());
        let mut ext = a.clone();
        ext.wrap = RevealWrap::Exterior;
        assert_eq!(
            reveal_wraps(&ext, &wall, (-0.04, 0.04), REVEAL_INSULATION).len(),
            2
        );
    }
}
