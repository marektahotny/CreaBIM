//! What a new project starts with in Slovak practice: the usual building
//! materials with their design values (λ by STN 73 0540-3 and common data
//! sheets, reaction to fire by STN EN 13501-1), and the usual build-ups of
//! walls, floors and roofs made of them, each with a type to draw with.
//! Ported from PilonDesigner (`materials.ts`, `types.ts`; the data in
//! `data/sk-base.json` is written by `tools/sk-base/export.sh`). The
//! values are for a first design and can be edited in the project.

use crate::assembly::{self, Assembly, AssemblyUse, Layer, LayerFunction, MIN_LAYER};
use crate::types::{self, ElementType, SlabType, TypeParams, WallType};
use crate::{Element, ElementId, ElementKind, Hatch, Material, Model, Transaction};
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
struct Base {
    #[serde(default)]
    materials: Vec<BaseMaterial>,
    #[serde(default)]
    walls: Vec<BuildUp>,
    #[serde(default)]
    floors: Vec<BuildUp>,
    #[serde(default)]
    roofs: Vec<BuildUp>,
    /// Ceilings (podhľady), hung under a floor or a roof.
    #[serde(default)]
    ceilings: Vec<BuildUp>,
}

/// A material of the base, as the element library's file holds it too
/// (`materialy/<id>.json`): its design values and where they are from.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BaseMaterial {
    pub id: String,
    pub name: String,
    pub category: String,
    /// λ, W/(m·K).
    pub lambda: f64,
    /// kg/m³; none when the maker's sheet doesn't print it (the system
    /// boards of underfloor heating).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub density: Option<f64>,
    /// Reaction to fire (STN EN 13501-1).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub fire: String,
    /// `#RRGGBB`.
    pub color: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub maker: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub block: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rw: Option<f64>,
    #[serde(default, rename = "fireRes", skip_serializing_if = "String::is_empty")]
    pub fire_res: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub kind: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub note: String,
    /// Where its values are from: an item of the element library must
    /// name it.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub source: String,
    /// A masonry unit's data for STN EN 1996-1-2 annex B, as its maker's
    /// documents give them (`data/sk-masonry.json`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub masonry: Option<crate::masonryfire::MasonryUnit>,
    /// A suitable finish by STN EN 1996-1-2 4.2(1).
    #[serde(
        default,
        rename = "fireFinish",
        skip_serializing_if = "std::ops::Not::not"
    )]
    pub fire_finish: bool,
}

/// A build-up of the base, as the element library's file holds it too
/// (`skladby/<id>.json`): its layers by material id, outside first.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BuildUp {
    /// Its code; the base's partitions have none and take one made of
    /// their name.
    #[serde(default)]
    pub id: String,
    /// Projects know it by its name.
    pub name: String,
    /// What it is for; the base's files give it by the list it is in.
    #[serde(default)]
    pub usage: AssemblyUse,
    /// `exterier`, `interier` or `teren`.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub boundary: String,
    /// PilonDesigner's fire resistance: not used, the makers' documents
    /// in `data/sk-fire.json` stand in for it.
    #[serde(default, skip_serializing)]
    fire: String,
    /// Its fire resistance as a maker's document gives it.
    #[serde(
        default,
        rename = "fireResistance",
        skip_serializing_if = "Option::is_none"
    )]
    pub fire_doc: Option<FireAssembly>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rw: Option<f64>,
    /// A curtain wall: CreaBIM has its own, so it is left out.
    #[serde(default, skip_serializing)]
    curtain: Option<serde_json::Value>,
    pub layers: Vec<BaseLayer>,
    /// Where it is from: an item of the element library must name it.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub source: String,
}

/// A layer of a build-up: its material (by id) and thickness, mm.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BaseLayer {
    pub material: String,
    pub mm: f64,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub core: bool,
    /// Above a ventilated gap (roofing, battens).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub vent: bool,
}

/// Fire data checked against the makers' documents (`data/sk-fire.json`,
/// George 2026-11-20): the fire resistance of a build-up and of a block,
/// the reaction to fire of an insulation, each with where it is printed.
/// A build-up not listed there gets no fire resistance, so a fire check
/// counts it as stated by nobody (fire-open) until the designer fills it
/// in; the values PilonDesigner's export carries are not used.
#[derive(Deserialize)]
struct FireData {
    assemblies: std::collections::HashMap<String, FireAssembly>,
    materials: std::collections::HashMap<String, FireMaterial>,
}

/// A build-up's fire resistance and the maker's document giving it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FireAssembly {
    pub fire: String,
    pub source: String,
    #[serde(default, rename = "maxHeight", skip_serializing_if = "Option::is_none")]
    pub max_height: Option<u32>,
}

#[derive(Deserialize)]
struct FireMaterial {
    /// The block's fire resistance; absent keeps what the base gives
    /// (a sheet already quoted there).
    #[serde(default, rename = "fireRes")]
    fire_res: Option<String>,
    /// Reaction to fire (STN EN 13501-1).
    #[serde(default)]
    reaction: Option<String>,
    source: String,
}

/// Masonry units' data for the tables of STN EN 1996-1-2 and the
/// suitable finishes, by material id, each with its maker's document
/// (George 2026-12-12: "vyplň všetky materiály, ktoré máme").
#[derive(Deserialize)]
struct MasonryData {
    materials: std::collections::HashMap<String, MasonryMaterial>,
}

#[derive(Deserialize)]
struct MasonryMaterial {
    #[serde(default)]
    masonry: Option<crate::masonryfire::MasonryUnit>,
    #[serde(default, rename = "fireFinish")]
    fire_finish: bool,
    #[serde(default)]
    source: String,
}

fn masonry_data() -> MasonryData {
    serde_json::from_str(include_str!("../data/sk-masonry.json")).expect("sk-masonry.json")
}

fn fire_data() -> FireData {
    serde_json::from_str(include_str!("../data/sk-fire.json")).expect("sk-fire.json")
}

/// A build-up's fire resistance by the makers' documents, with its
/// source for the description; none when no document gives it.
fn fire_text(f: &FireAssembly) -> (String, String) {
    let mut d = format!("požiarna odolnosť {} ({}", f.fire, f.source);
    if let Some(h) = f.max_height {
        d.push_str(&format!("; najväčšia výška steny {} mm", group(h)));
    }
    d.push(')');
    (f.fire.clone(), d)
}

/// 3000 as "3 000".
fn group(n: u32) -> String {
    if n >= 1000 {
        format!("{} {:03}", n / 1000, n % 1000)
    } else {
        n.to_string()
    }
}

/// PilonDesigner's base, with CreaBIM's own additions over it
/// (`data/sk-partitions.json`: partitions of the PORFIX and Porotherm
/// catalogues, 10 mm plaster both sides). An addition's material takes
/// the place of the base's of the same id, so a value checked against the
/// maker's sheet wins; its build-ups come after the base's.
fn base() -> Base {
    let mut b: Base =
        serde_json::from_str(include_str!("../data/sk-base.json")).expect("sk-base.json");
    // CreaBIM's own, past what PilonDesigner exports
    let extra: Base = serde_json::from_str(EXTRA).expect("skbase EXTRA");
    b.materials.extend(extra.materials);
    b.walls.extend(extra.walls);
    b.floors.extend(extra.floors);
    b.roofs.extend(extra.roofs);
    let more: Base = serde_json::from_str(include_str!("../data/sk-partitions.json"))
        .expect("sk-partitions.json");
    for m in more.materials {
        match b.materials.iter_mut().find(|x| x.id == m.id) {
            Some(x) => *x = m,
            None => b.materials.push(m),
        }
    }
    b.walls.extend(more.walls);
    b.floors.extend(more.floors);
    b.roofs.extend(more.roofs);
    // the system boards of underfloor heating by HERZ and Wavin, with a
    // floor on the ground for each (George 2026-11-21)
    let ufh: Base = serde_json::from_str(include_str!("../data/sk-ufh-boards.json"))
        .expect("sk-ufh-boards.json");
    b.materials.extend(ufh.materials);
    b.floors.extend(ufh.floors);
    // the base lists the ceilings under trusses with the floors; they are
    // ceilings (George 2026-11-23)
    let (ceilings, floors): (Vec<BuildUp>, Vec<BuildUp>) = std::mem::take(&mut b.floors)
        .into_iter()
        .partition(|t| t.name.starts_with("Podhľad"));
    b.floors = floors;
    b.ceilings.extend(ceilings);
    // a block's fire resistance and an insulation's reaction to fire only
    // as a maker's document gives them
    let fire = fire_data();
    for m in &mut b.materials {
        match fire.materials.get(&m.id) {
            Some(f) => {
                if let Some(r) = &f.fire_res {
                    m.fire_res = r.clone();
                }
                if let Some(r) = &f.reaction {
                    m.fire = r.clone();
                }
                if !m.note.contains(&f.source) {
                    let what = if f.reaction.is_some() {
                        "reakcia na oheň"
                    } else {
                        "požiarna odolnosť"
                    };
                    m.note = [m.note.as_str(), &format!("{what} podľa: {}", f.source)]
                        .iter()
                        .filter(|x| !x.is_empty())
                        .cloned()
                        .collect::<Vec<_>>()
                        .join("; ");
                }
            }
            None => m.fire_res.clear(),
        }
    }
    let masonry = masonry_data();
    for m in &mut b.materials {
        if let Some(x) = masonry.materials.get(&m.id) {
            m.masonry = x.masonry.clone();
            m.fire_finish = x.fire_finish;
            if x.masonry.is_none() && !x.source.is_empty() && !m.note.contains(&x.source) {
                m.note = [m.note.as_str(), x.source.as_str()]
                    .iter()
                    .filter(|t| !t.is_empty())
                    .cloned()
                    .collect::<Vec<_>>()
                    .join("; ");
            }
        }
    }
    b
}

/// The source a built-in material names in the element library.
pub const MATERIAL_SOURCE: &str =
    "CreaBIM, vstavaný materiál (λ podľa STN 73 0540-3 a kariet výrobcov, reakcia na oheň podľa STN EN 13501-1)";
/// The source a built-in build-up names in the element library.
pub const BUILD_UP_SOURCE: &str = "CreaBIM, vstavaná skladba";

/// The program's own materials, read once.
pub fn built_in_materials() -> &'static [BaseMaterial] {
    &built_in().0
}

/// The program's own build-ups (walls, floors, roofs, ceilings, in that
/// order, curtain walls left out), each with its use, its code and its
/// fire resistance by the makers' documents; read once.
pub fn built_in_build_ups() -> &'static [BuildUp] {
    &built_in().1
}

type Lists = (Vec<BaseMaterial>, Vec<BuildUp>);

fn built_in() -> &'static Lists {
    static BUILT_IN: std::sync::OnceLock<Lists> = std::sync::OnceLock::new();
    BUILT_IN.get_or_init(|| {
        let b = base();
        let fire = fire_data();
        let mut ups = vec![];
        for (usage, list) in [
            (AssemblyUse::Wall, b.walls),
            (AssemblyUse::Floor, b.floors),
            (AssemblyUse::Roof, b.roofs),
            (AssemblyUse::Ceiling, b.ceilings),
        ] {
            for mut t in list.into_iter().filter(|t| t.curtain.is_none()) {
                t.usage = usage;
                if t.id.is_empty() {
                    t.id = code_of(&t.name);
                }
                t.fire_doc = fire.assemblies.get(&t.name).cloned();
                t.source = BUILD_UP_SOURCE.into();
                // PilonDesigner's value, never used: not in the library
                t.fire.clear();
                ups.push(t);
            }
        }
        let mut materials = b.materials;
        for m in &mut materials {
            m.source = MATERIAL_SOURCE.into();
        }
        (materials, ups)
    })
}

/// A code made of a build-up's name: ASCII, lower case, hyphens.
fn code_of(name: &str) -> String {
    crate::fixture::slug(name)
}

static LIBRARY: std::sync::OnceLock<fn() -> Option<Lists>> = std::sync::OnceLock::new();

/// Where the element library's materials and build-ups come from (set as
/// the program starts): the built-in ones with the library's laid over
/// them, none when the library changes nothing. False when already set.
pub fn set_library(f: fn() -> Option<Lists>) -> bool {
    LIBRARY.set(f).is_ok()
}

/// The materials and build-ups in use: the element library's, else the
/// program's own. Read once.
fn in_use() -> &'static Lists {
    static ALL: std::sync::OnceLock<Option<Lists>> = std::sync::OnceLock::new();
    ALL.get_or_init(|| LIBRARY.get().and_then(|f| f()))
        .as_ref()
        .unwrap_or_else(|| built_in())
}

/// The materials in use (the element library's, else the built-in ones).
pub fn materials() -> &'static [BaseMaterial] {
    &in_use().0
}

/// The build-ups in use (the element library's, else the built-in ones).
pub fn build_ups() -> &'static [BuildUp] {
    &in_use().1
}

/// What CreaBIM adds to the exported base (sk-base.json is rewritten by
/// `tools/sk-base/export.sh`, so these live here). The masonry on the
/// footings (George 2026-11-20): concrete formwork blocks DT 300 filled
/// with concrete as its load-bearing part, a 5 mm membrane and 140 mm of
/// XPS on its outer face; its layers as George set them by hand (XPS,
/// PVC membrane, the blocks), so its U is worked out; a foundation plan
/// draws the blocks' outline above as a thin dash and two dots. The
/// blocks are a material of their own, "DT tvarovky", with every property
/// and the hatch of reinforced concrete, so the take-off lists them apart
/// (George 2026-11-20).
const EXTRA: &str = r##"{
 "materials": [
  {"id": "dt-300", "category": "Betón", "name": "DT tvarovky",
   "lambda": 1.58, "density": 2500, "fire": "A1", "color": "#9aa3ad",
   "block": "DT 300", "note": "debniace tvarovky (DT) vyplnené betónom s výstužou; vlastnosti ako železobetón"}
 ],
 "walls": [
  {"id": "NADZ-DT300-XPS140", "name": "Nadzákladová stena – DT 300 + hydroizolácia 5 + XPS 140",
   "boundary": "teren",
   "layers": [
    {"material": "xps", "mm": 140},
    {"material": "hydroizolacia-pvc", "mm": 5},
    {"material": "dt-300", "mm": 300, "core": true}
   ]}
 ],
 "floors": [],
 "roofs": []
}"##;

/// The IFC category and the cut hatch of a material of PilonDesigner's
/// group `category`, the hatch as the office's ASR legend of materials
/// draws it (George's sample section ASR_006, 2026-11-20): outer
/// load-bearing blocks, inner load-bearing blocks and partitions each
/// their own, reinforced and plain concrete, undisturbed ground, fills of
/// earth and of gravel, and every thermal insulation in batt loops.
fn kind_of(m: &BaseMaterial) -> (&'static str, Hatch) {
    let (category, _) = kind_of_before(m);
    let c = m.category.as_str();
    let n = m.name.to_lowercase();
    // the thickness a block's name gives, mm
    let mm = n
        .rsplit(|c: char| !c.is_ascii_digit())
        .filter_map(|w| w.parse::<u32>().ok())
        .find(|v| (50..=500).contains(v));
    let masonry = |m: &BaseMaterial| {
        if n.contains("priečkov")
            || n.contains("nenosn")
            // Porotherm's partition bricks 8 to 14 cm
            || (m.id.starts_with("porotherm-") && !m.id.starts_with("porotherm-17"))
        {
            Hatch::Diagonal
        } else if n.contains("nosná vnútorná")
            || m.category.contains("AKU")
            || m.id == "vapennopiesk"
            || m.id.starts_with("porotherm-")
        {
            Hatch::MasonryInner
        } else if m.id.starts_with("porobeton-") {
            // the light ones build outer walls, the dense ones inner
            if m.id.ends_with("350") || m.id.ends_with("400") {
                Hatch::MasonryOuter
            } else {
                Hatch::MasonryInner
            }
        } else {
            match mm {
                Some(t) if t >= 300 => Hatch::MasonryOuter,
                _ => Hatch::MasonryInner,
            }
        }
    };
    let hatch = if m.id == "tehla-plna" {
        Hatch::Brick
    } else if c.starts_with("Tehly") || c.contains("AKU") || c.contains("órobetón") {
        masonry(m)
    } else if m.id == "dt-300" {
        Hatch::FormBlock
    } else if m.id == "zelezobeton" {
        Hatch::Reinforced
    } else if m.id == "xps" {
        // extruded polystyrene in triangles (George 2026-11-23)
        Hatch::Xps
    } else if c == "Minerálna vlna" || c == "Polystyrén" {
        Hatch::Insulation
    } else if m.id == "zemina" {
        Hatch::Ground
    } else if m.id == "nasyp-zemina" {
        Hatch::EarthFill
    } else if m.id == "strk" {
        Hatch::Gravel
    } else if m.id.starts_with("hydroizolacia") {
        Hatch::Membrane
    } else {
        kind_of_before(m).1
    };
    (category, hatch)
}

/// The category and hatch the base gave its materials before the hatches
/// of the ASR legend: a project's material still in its old hatch takes
/// the new one ([`refresh_hatches`]).
fn kind_of_before(m: &BaseMaterial) -> (&'static str, Hatch) {
    let c = m.category.as_str();
    if m.id == "tehla-plna" {
        ("brick", Hatch::Brick)
    } else if c.starts_with("Tehly") || c.contains("AKU") {
        ("block", Hatch::Brick)
    } else if c.contains("órobetón") {
        ("block", Hatch::Diagonal)
    } else if c == "Betón" {
        ("concrete", Hatch::Concrete)
    } else if c == "Minerálna vlna" || c == "Polystyrén" {
        ("insulation", Hatch::Cross)
    } else if c.starts_with("Omietky") {
        ("plaster", Hatch::Solid)
    } else if c.starts_with("Systémové dosky") {
        ("system-board", Hatch::Insulation)
    } else if c.starts_with("Sadrokartón") {
        if m.id.starts_with("sdk") || m.id.starts_with("fermacell") {
            ("gypsum", Hatch::Solid)
        } else {
            ("wood", Hatch::Timber)
        }
    } else if c == "Podlahy" {
        if m.id == "laminat" {
            ("wood", Hatch::Timber)
        } else {
            ("finish", Hatch::Solid)
        }
    } else if c == "Obklady" {
        if m.id == "obklad-kamen" {
            ("stone", Hatch::Solid)
        } else {
            ("finish", Hatch::Solid)
        }
    } else if c.starts_with("Izolácie") {
        ("membrane", Hatch::Solid)
    } else if c.starts_with("Strešné") {
        ("roofing", Hatch::Solid)
    } else if c == "Kameň" {
        ("stone", Hatch::Brick)
    } else if c.starts_with("Zeminy") {
        ("earth", Hatch::Diagonal)
    } else if c == "Kovy" {
        if m.id == "hlinik" {
            ("aluminium", Hatch::Solid)
        } else {
            ("steel", Hatch::Solid)
        }
    } else if c.starts_with("Sklo") {
        ("glass", Hatch::Empty)
    } else {
        ("", Hatch::Solid)
    }
}

/// The base's materials of a project still in the hatch the base gave
/// them before the ASR legend's hatches, in the new hatch; none when
/// there is nothing to change. A hatch picked by hand stays.
pub fn refresh_hatches(model: &Model) -> Option<Transaction> {
    // the program's own: what projects were made with, whatever the library
    let materials = built_in_materials();
    let mut tx = Transaction::new("Hatches of the legend of materials");
    let mut any = false;
    for e in model.iter() {
        let ElementKind::Material(mat) = &e.kind else {
            continue;
        };
        let Some(m) = materials.iter().find(|m| m.name == e.name) else {
            continue;
        };
        let (old, new) = (kind_of_before(m).1, kind_of(m).1);
        // XPS was in the insulation loops before its triangles
        let was_loops = new == Hatch::Xps && mat.hatch == Hatch::Insulation;
        if (mat.hatch == old || was_loops) && mat.hatch != new && mat.pattern.is_none() {
            let mut after = e.clone();
            after.kind = ElementKind::Material(Material {
                hatch: new,
                ..mat.clone()
            });
            tx = tx.replace(e.clone(), after);
            any = true;
        }
    }
    any.then_some(tx)
}

/// The masonry on the footings of a project made before the material
/// "DT tvarovky" (George 2026-11-20): its load-bearing layer of
/// reinforced concrete, or of the old "Debniaca tvárnica DT 300", made of
/// DT blocks, the material added when the project has none. Only the
/// build-ups of that masonry: the base's "Nadzákladová stena…" and any
/// whose name has DT in it. None when there is nothing to change.
pub fn dt_blocks(model: &Model) -> Option<Transaction> {
    let m = built_in_materials().iter().find(|m| m.id == "dt-300")?;
    let mut swaps: Vec<(Element, Element)> = vec![];
    let dt = model
        .iter()
        .find(|e| e.name == m.name && matches!(e.kind, ElementKind::Material(_)))
        .map(|e| e.id);
    let (dt, new) = match dt {
        Some(id) => (id, None),
        None => {
            let e = Element::new(m.name.as_str(), ElementKind::Material(material(m)));
            (e.id, Some(e))
        }
    };
    let named = |id: Option<ElementId>, n: &str| {
        id.and_then(|i| model.get(i))
            .is_some_and(|e| e.name == n || e.name.starts_with("Debniaca tvárnica DT 300"))
    };
    for e in model.iter() {
        let ElementKind::Assembly(a) = &e.kind else {
            continue;
        };
        let words: Vec<&str> = e.name.split(|c: char| !c.is_alphanumeric()).collect();
        let dt_wall = e.name.starts_with("Nadzákladová stena")
            || words
                .iter()
                .any(|w| w.eq_ignore_ascii_case("dt") || w.starts_with("DT"));
        if !dt_wall || a.usage != AssemblyUse::Wall {
            continue;
        }
        let mut after = a.clone();
        let mut changed = false;
        for (i, l) in after.layers.iter_mut().enumerate() {
            if a.is_core(i) && l.material != Some(dt) && named(l.material, "Železobetón") {
                l.material = Some(dt);
                changed = true;
            }
        }
        if changed {
            let mut ae = e.clone();
            ae.kind = ElementKind::Assembly(after);
            swaps.push((e.clone(), ae));
        }
    }
    if swaps.is_empty() {
        return None;
    }
    let mut tx = Transaction::new("DT blocks in the masonry on the footings");
    if let Some(n) = new {
        tx = tx.insert(n);
    }
    for (before, after) in swaps {
        tx = tx.replace(before, after);
    }
    Some(tx)
}

fn colour(hex: &str) -> [f32; 3] {
    let v = u32::from_str_radix(hex.trim_start_matches('#'), 16).unwrap_or(0xcccccc);
    [(v >> 16) & 255, (v >> 8) & 255, v & 255].map(|c| c as f32 / 255.0)
}

fn material(m: &BaseMaterial) -> Material {
    let (category, hatch) = kind_of(m);
    // a product's data, as its sheet gives them
    let mut d: Vec<String> = vec![];
    if !m.maker.is_empty() {
        d.push(m.maker.clone());
    }
    if !m.kind.is_empty() {
        d.push(m.kind.clone());
    }
    if !m.block.is_empty() {
        d.push(format!("tvárnica {}", m.block));
    }
    if let Some(rw) = m.rw {
        d.push(format!("Rw {rw} dB"));
    }
    if !m.fire_res.is_empty() {
        d.push(m.fire_res.clone());
    }
    if !m.note.is_empty() {
        d.push(m.note.clone());
    }
    Material {
        hatch,
        color: colour(&m.color),
        category: category.into(),
        description: d.join("; "),
        metallic: if category == "steel" || category == "aluminium" {
            1.0
        } else {
            0.0
        },
        roughness: if category == "glass" { 0.1 } else { 0.8 },
        opacity: if category == "glass" { 0.35 } else { 1.0 },
        lambda: Some(m.lambda),
        density: m.density,
        fire: m.fire.clone(),
        masonry: m.masonry.clone(),
        fire_finish: m.fire_finish,
        ..Material::default()
    }
}

/// What a layer does in its build-up: the core carries; over a
/// ventilated gap the outermost is the finish and the rest (battens) the
/// gap; else by its material.
fn function(l: &BaseLayer, first: bool, category: &str, screed: bool) -> LayerFunction {
    if l.core {
        LayerFunction::Structure
    } else if l.vent {
        if first {
            LayerFunction::Finish
        } else {
            LayerFunction::AirGap
        }
    } else if screed {
        LayerFunction::Substrate
    } else {
        match category {
            "insulation" | "system-board" => LayerFunction::Insulation,
            "membrane" => LayerFunction::Membrane,
            _ => LayerFunction::Finish,
        }
    }
}

/// The names of the base's materials.
pub fn base_material_names() -> Vec<String> {
    materials().iter().map(|m| m.name.clone()).collect()
}

/// The base material named `name` as a new element, not yet in a model.
pub fn base_material(name: &str) -> Option<Element> {
    let m = materials().iter().find(|m| m.name == name)?;
    Some(Element::new(
        m.name.as_str(),
        ElementKind::Material(material(m)),
    ))
}

/// What the base holds: (materials, wall, floor, roof build-ups).
pub fn counts() -> (usize, usize, usize, usize) {
    let n = |u: AssemblyUse| build_ups().iter().filter(|t| t.usage == u).count();
    (
        materials().len(),
        n(AssemblyUse::Wall),
        n(AssemblyUse::Floor),
        n(AssemblyUse::Roof),
    )
}

/// Add the Slovak base the model doesn't have yet (by name): materials,
/// build-ups of walls, floors and roofs, and a type of each build-up.
pub fn add_base(model: &Model) -> Transaction {
    let (materials, ups) = (materials(), build_ups());
    let mut tx = Transaction::new("Slovak materials and build-ups");
    let have: Vec<(String, ElementId)> = crate::library::materials(model)
        .into_iter()
        .map(|(id, n, _)| (n.to_string(), id))
        .collect();
    // each base material's element, new or already there, with what its
    // layers are
    let mut by_id: std::collections::HashMap<&str, (ElementId, &'static str, bool)> =
        Default::default();
    for m in materials {
        let (category, _) = kind_of(m);
        let screed = m.id.starts_with("poter");
        let id = match have.iter().find(|(n, _)| *n == m.name) {
            Some((_, id)) => {
                // one made before takes the masonry unit's data and the
                // finish from the makers' documents, unless the designer
                // has given their own
                if let Some(before) = model.get(*id) {
                    if let ElementKind::Material(x) = &before.kind {
                        let unit = x.masonry.is_none() && m.masonry.is_some();
                        let finish = !x.fire_finish && m.fire_finish;
                        if unit || finish {
                            let mut after = before.clone();
                            if let ElementKind::Material(y) = &mut after.kind {
                                if unit {
                                    y.masonry = m.masonry.clone();
                                }
                                if finish {
                                    y.fire_finish = true;
                                }
                            }
                            tx = tx.replace(before.clone(), after);
                        }
                    }
                }
                *id
            }
            None => {
                let e = Element::new(m.name.as_str(), ElementKind::Material(material(m)));
                let id = e.id;
                tx = tx.insert(e);
                id
            }
        };
        by_id.insert(m.id.as_str(), (id, category, screed));
    }
    let assemblies = assembly::assemblies(model);
    let kinds = types::types(model);
    for usage in [
        AssemblyUse::Wall,
        AssemblyUse::Floor,
        AssemblyUse::Roof,
        AssemblyUse::Ceiling,
    ] {
        for t in ups.iter().filter(|t| t.usage == usage) {
            let found = assemblies.iter().find(|(_, n, _)| *n == t.name);
            let (id, total) = match found {
                Some((id, _, a)) => {
                    // a ceiling's build-up made before ceilings had their
                    // own (a slab's, George 2026-11-23) is a ceiling's
                    if usage == AssemblyUse::Ceiling && a.usage != usage {
                        if let Some(before) = model.get(*id) {
                            let mut after = before.clone();
                            if let ElementKind::Assembly(x) = &mut after.kind {
                                x.usage = usage;
                            }
                            tx = tx.replace(before.clone(), after);
                        }
                    }
                    // one made before the makers' fire data takes it in,
                    // unless the designer has stated their own
                    if a.fire_resistance.is_empty() {
                        if let (Some((f, _)), Some(before)) =
                            (t.fire_doc.as_ref().map(fire_text), model.get(*id))
                        {
                            let mut after = before.clone();
                            if let ElementKind::Assembly(x) = &mut after.kind {
                                x.fire_resistance = f;
                            }
                            tx = tx.replace(before.clone(), after);
                        }
                    }
                    (*id, a.total())
                }
                None => {
                    let layers: Vec<Layer> = t
                        .layers
                        .iter()
                        .enumerate()
                        .map(|(i, l)| {
                            let (m, category, screed) = match by_id.get(l.material.as_str()) {
                                Some((id, c, s)) => (Some(*id), *c, *s),
                                None => (None, "", false),
                            };
                            // foils thinner than a layer can be are drawn at 1 mm
                            Layer::new(
                                function(l, i == 0, category, screed),
                                m,
                                (l.mm / 1000.0).max(MIN_LAYER),
                            )
                        })
                        .collect();
                    let mut a = Assembly::new(usage, layers);
                    let mut d: Vec<String> = vec![];
                    match t.boundary.as_str() {
                        "exterier" => d.push("vonkajšia konštrukcia".into()),
                        "interier" => d.push("vnútorná konštrukcia".into()),
                        "teren" => d.push("konštrukcia pri teréne".into()),
                        _ => {}
                    }
                    if let Some((f, text)) = t.fire_doc.as_ref().map(fire_text) {
                        a.fire_resistance = f;
                        d.push(text);
                    }
                    if let Some(rw) = t.rw {
                        d.push(format!("Rw {rw} dB"));
                    }
                    a.description = d.join("; ");
                    let mut b = crate::thermal::Boundary::of(&a);
                    // a ceiling under a cold attic gives its heat upwards
                    if usage == AssemblyUse::Floor
                        && (t.name.contains("podkrov") || t.name.starts_with("Podhľad"))
                    {
                        b.flow = crate::thermal::HeatFlow::Up;
                    }
                    a.thermal = Some(b);
                    let total = a.total();
                    let e = Element::new(t.name.as_str(), ElementKind::Assembly(a));
                    let id = e.id;
                    tx = tx.insert(e);
                    (id, total)
                }
            };
            // a ceiling is given its build-up, it has no type
            if usage == AssemblyUse::Ceiling || kinds.iter().any(|(_, n, _)| *n == t.name) {
                continue;
            }
            let params = match usage {
                AssemblyUse::Wall => TypeParams::Wall(WallType {
                    thickness: total,
                    assembly: Some(id),
                    material: None,
                    location: Default::default(),
                    height: None,
                    curtain: None,
                    screen: None,
                }),
                AssemblyUse::Floor => TypeParams::Slab(SlabType {
                    thickness: total,
                    assembly: Some(id),
                    material: None,
                }),
                AssemblyUse::Roof | AssemblyUse::Ceiling => TypeParams::Roof(SlabType {
                    thickness: total,
                    assembly: Some(id),
                    material: None,
                }),
            };
            tx = tx.insert(Element::new(
                t.name.as_str(),
                ElementKind::ElementType(ElementType::new(params)),
            ));
        }
    }
    tx
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Document;

    #[test]
    fn a_new_project_takes_the_base_once() {
        let mut doc = Document::new();
        doc.commit(add_base(doc.model())).unwrap();
        let m = doc.model();
        let (materials, walls, floors, roofs) = counts();
        assert_eq!((materials, walls, floors, roofs), (94, 34, 13, 3));
        assert_eq!(crate::library::materials(m).len(), materials);
        // the two ceilings under trusses have no type
        assert_eq!(assembly::assemblies(m).len(), walls + floors + roofs + 2);
        assert_eq!(types::types(m).len(), walls + floors + roofs);
        // again adds nothing
        assert!(add_base(m).ops.is_empty());
    }

    /// George 2026-11-22: the ceiling under a truss roof, from below: a
    /// fire-rated board on hangers, the vapour barrier on it, 50 mm of
    /// mineral wool between the hangers, 100 mm between the trusses'
    /// bottom chords and 120 mm over them; with a plain fire-rated board
    /// (DF) or an impregnated one (DFH2).
    #[test]
    fn the_ceilings_under_trusses_come_with_both_boards() {
        let mut doc = Document::new();
        doc.commit(add_base(doc.model())).unwrap();
        let m = doc.model();
        let all = assembly::assemblies(m);
        for (board, name) in [
            ("DF", "Sadrokartónová doska protipožiarna typ DF (EN 520)"),
            (
                "DFH2",
                "Sadrokartónová doska impregnovaná protipožiarna typ DFH2 (EN 520)",
            ),
        ] {
            let (_, _, a) = all
                .iter()
                .find(|(_, n, _)| {
                    *n == format!(
                        "Podhľad pod väzníkovou strechou – SDK {board} 15, MW 50 + 100 + 120"
                    )
                })
                .unwrap_or_else(|| panic!("{board}"));
            a.validate().unwrap();
            let names: Vec<String> = a
                .layers
                .iter()
                .map(|l| m.get(l.material.unwrap()).unwrap().name.clone())
                .collect();
            assert_eq!(names[4], name);
            assert_eq!(names[3], "PE fólia");
            let mm: Vec<f64> = a
                .layers
                .iter()
                .map(|l| (l.thickness * 1000.0).round())
                .collect();
            assert_eq!(mm, [120.0, 100.0, 50.0, 1.0, 15.0]);
            // heat up into the cold roof space; U from 270 mm of wool
            let b = a.thermal.unwrap();
            assert_eq!(b.flow, crate::thermal::HeatFlow::Up);
            let u = crate::thermal::of_assembly(m, a, None).u.unwrap();
            assert!((0.12..0.13).contains(&u), "{u}");
        }
    }

    #[test]
    fn the_masonry_on_the_footings_is_dt_blocks_with_membrane_and_xps_outside() {
        let mut doc = Document::new();
        doc.commit(add_base(doc.model())).unwrap();
        let m = doc.model();
        let all = assembly::assemblies(m);
        let (_, _, a) = all
            .iter()
            .find(|(_, n, _)| n.starts_with("Nadzákladová stena – DT 300"))
            .unwrap();
        a.validate().unwrap();
        assert!((a.total() - 0.445).abs() < 1e-9);
        let f: Vec<LayerFunction> = a.layers.iter().map(|l| l.function).collect();
        assert_eq!(
            f,
            [
                LayerFunction::Insulation,
                LayerFunction::Membrane,
                LayerFunction::Structure
            ]
        );
        let core = m.get(a.layers[2].material.unwrap()).unwrap();
        assert_eq!(core.name, "DT tvarovky");
        // and a wall type to draw it with
        assert!(types::types(m)
            .iter()
            .any(|(_, n, _)| n.starts_with("Nadzákladová stena – DT 300")));
    }

    #[test]
    fn an_older_masonry_on_the_footings_takes_the_dt_blocks() {
        let mut doc = Document::new();
        doc.commit(add_base(doc.model())).unwrap();
        // as George had it: his own build-up, its core reinforced concrete
        let m = doc.model();
        let rc = m.iter().find(|e| e.name == "Železobetón").unwrap().id;
        let (id, _, a) = assembly::assemblies(m)
            .into_iter()
            .find(|(_, n, _)| n.starts_with("Nadzákladová stena"))
            .unwrap();
        let mut a = a.clone();
        a.layers[2].material = Some(rc);
        let before = m.get(id).unwrap().clone();
        let mut mine = before.clone();
        mine.name = "DT 30, Hydroizolacia, XPS".into();
        mine.kind = ElementKind::Assembly(a);
        doc.commit(Transaction::new("t").replace(before, mine))
            .unwrap();
        let tx = dt_blocks(doc.model()).unwrap();
        doc.commit(tx).unwrap();
        let m = doc.model();
        let ElementKind::Assembly(a) = &m.get(id).unwrap().kind else {
            unreachable!()
        };
        let core = m.get(a.layers[2].material.unwrap()).unwrap();
        assert_eq!(core.name, "DT tvarovky");
        let ElementKind::Material(dt) = &core.kind else {
            unreachable!()
        };
        let ElementKind::Material(r) = &m.get(rc).unwrap().kind else {
            unreachable!()
        };
        assert_eq!((dt.lambda, dt.density), (r.lambda, r.density));
        assert_eq!((dt.hatch, r.hatch), (Hatch::FormBlock, Hatch::Reinforced));
        // once is enough
        assert!(dt_blocks(m).is_none());
    }

    #[test]
    fn a_build_up_is_made_of_its_layers() {
        let mut doc = Document::new();
        doc.commit(add_base(doc.model())).unwrap();
        let m = doc.model();
        let all = assembly::assemblies(m);
        let (_, _, a) = all
            .iter()
            .find(|(_, n, _)| *n == "Obvodová – tehla 300 + EPS 150")
            .unwrap();
        a.validate().unwrap();
        assert!((a.total() - 0.47).abs() < 1e-9);
        let f: Vec<LayerFunction> = a.layers.iter().map(|l| l.function).collect();
        assert_eq!(
            f,
            [
                LayerFunction::Finish,
                LayerFunction::Insulation,
                LayerFunction::Structure,
                LayerFunction::Finish
            ]
        );
        // the insulation is EPS with its λ and reaction to fire
        let eps = m.get(a.layers[1].material.unwrap()).unwrap();
        let ElementKind::Material(mat) = &eps.kind else {
            panic!()
        };
        assert_eq!(eps.name, "EPS 70F – fasádny");
        assert_eq!((mat.lambda, mat.fire.as_str()), (Some(0.039), "E"));
        // every build-up is sound, foils at the thinnest a layer can be
        for (_, n, a) in &all {
            a.validate().unwrap_or_else(|e| panic!("{n}: {e}"));
        }
        // and its type is as thick
        let kinds = types::types(m);
        let (_, _, t) = kinds
            .iter()
            .find(|(_, n, _)| *n == "Obvodová – tehla 300 + EPS 150")
            .unwrap();
        let TypeParams::Wall(w) = &t.params else {
            panic!()
        };
        assert!((w.thickness - 0.47).abs() < 1e-9 && w.assembly.is_some());
    }

    #[test]
    fn partitions_of_porfix_and_porotherm_are_plastered_10_mm() {
        let mut doc = Document::new();
        doc.commit(add_base(doc.model())).unwrap();
        let m = doc.model();
        let all = assembly::assemblies(m);
        let parts: Vec<_> = all
            .iter()
            .filter(|(_, n, _)| {
                n.starts_with("Priečka – PORFIX") || n.starts_with("Priečka – Porotherm")
            })
            .collect();
        assert!(parts.len() >= 15, "{}", parts.len());
        for (_, n, a) in &parts {
            let l = &a.layers;
            assert_eq!(l.len(), 3, "{n}");
            assert!((l[0].thickness - 0.01).abs() < 1e-9, "{n}");
            assert!((l[2].thickness - 0.01).abs() < 1e-9, "{n}");
            assert_eq!(l[1].function, LayerFunction::Structure, "{n}");
            // every block has its λ, so the U is counted
            let u = crate::thermal::of_assembly(m, a, None);
            assert!(u.u.is_some(), "{n}");
        }
        let (_, _, a) = all
            .iter()
            .find(|(_, n, _)| *n == "Priečka – Porotherm 11,5 AKU")
            .unwrap();
        assert!((a.total() - 0.135).abs() < 1e-9);
        let brick = m.get(a.layers[1].material.unwrap()).unwrap();
        let ElementKind::Material(mat) = &brick.kind else {
            panic!()
        };
        assert_eq!((mat.lambda, mat.hatch), (Some(0.34), Hatch::Diagonal));
        // the PORFIX partition block takes λ10,dry from porfix.sk
        let (_, _, a) = all
            .iter()
            .find(|(_, n, _)| *n == "Priečka – PORFIX priečkovka P2-500 125")
            .unwrap();
        let ElementKind::Material(mat) = &m.get(a.layers[1].material.unwrap()).unwrap().kind else {
            panic!()
        };
        assert_eq!((mat.lambda, mat.hatch), (Some(0.12), Hatch::Diagonal));
    }
}

#[cfg(test)]
mod fire_tests {
    use super::*;
    use crate::Document;

    fn fire_of_named(m: &Model, name: &str) -> String {
        let all = assembly::assemblies(m);
        let (_, _, a) = all.iter().find(|(_, n, _)| *n == name).unwrap();
        a.fire_resistance.clone()
    }

    #[test]
    fn build_ups_take_fire_resistance_only_from_makers_documents() {
        let mut doc = Document::new();
        doc.commit(add_base(doc.model())).unwrap();
        let m = doc.model();
        // PORFIX handbook, PDF p. 15 and 16
        assert_eq!(
            fire_of_named(m, "Obvodová – PORFIX P2-440 300 + EPS šedý 150"),
            "REI-M 240"
        );
        assert_eq!(
            fire_of_named(m, "Priečka – PORFIX priečkovka P2-500 125"),
            "EI 180"
        );
        // the handbook gives "-" for P2-400 and P6-650: left empty
        assert_eq!(
            fire_of_named(m, "Obvodová – PORFIX Premium P2-400 500 bez zateplenia"),
            ""
        );
        assert_eq!(fire_of_named(m, "Priečka – PORFIX P6-650 200"), "");
        // a generic brick has no maker's document
        assert_eq!(fire_of_named(m, "Obvodová – tehla 300 + EPS 150"), "");
        let all = assembly::assemblies(m);
        let (_, _, a) = all
            .iter()
            .find(|(_, n, _)| *n == "Obvodová – tehla 300 + EPS 150")
            .unwrap();
        assert!(!a.description.contains("požiarna"));
    }

    #[test]
    fn each_system_board_has_its_floor_on_the_ground() {
        let mut doc = Document::new();
        doc.commit(add_base(doc.model())).unwrap();
        let m = doc.model();
        let boards: Vec<_> = crate::library::materials(m)
            .into_iter()
            .filter(|(_, _, x)| x.category == "system-board")
            .collect();
        assert_eq!(boards.len(), 9);
        let all = assembly::assemblies(m);
        for (id, name, x) in &boards {
            // as the maker's sheet gives it
            assert!(
                x.lambda.is_some() && x.description.contains("podľa"),
                "{name}"
            );
            let (_, n, a) = all
                .iter()
                .find(|(_, _, a)| a.layers.iter().any(|l| l.material == Some(*id)))
                .unwrap_or_else(|| panic!("{name} in no floor"));
            assert!(
                n.starts_with("Podlaha na teréne – podlahové kúrenie"),
                "{n}"
            );
            a.validate().unwrap();
            let l = a.layers.iter().find(|l| l.material == Some(*id)).unwrap();
            assert_eq!(l.function, LayerFunction::Insulation);
            let u = crate::thermal::of_assembly(m, a, a.thermal).u.unwrap();
            assert!(u > 0.1 && u < 0.35, "{n}: U {u}");
        }
    }

    #[test]
    fn every_build_up_is_either_sourced_or_listed_as_missing() {
        let fire: serde_json::Value =
            serde_json::from_str(include_str!("../data/sk-fire.json")).unwrap();
        let b = base();
        for t in b.walls.iter().chain(&b.floors).chain(&b.roofs) {
            if t.curtain.is_some() {
                continue;
            }
            assert!(
                fire["assemblies"].get(&t.name).is_some() || fire["missing"].get(&t.name).is_some(),
                "{} neither sourced nor listed",
                t.name
            );
        }
    }

    #[test]
    fn a_project_made_before_gets_the_fire_resistance_once() {
        let mut doc = Document::new();
        doc.commit(add_base(doc.model())).unwrap();
        // as it was before: no fire resistance in the field
        let name = "Nosná vnútorná – PORFIX P4-600 250";
        let all = assembly::assemblies(doc.model());
        let (id, _, _) = all.iter().find(|(_, n, _)| *n == name).unwrap();
        let before = doc.model().get(*id).unwrap().clone();
        let mut after = before.clone();
        if let ElementKind::Assembly(x) = &mut after.kind {
            x.fire_resistance.clear();
        }
        doc.commit(Transaction::new("old").replace(before, after))
            .unwrap();
        assert_eq!(fire_of_named(doc.model(), name), "");
        doc.commit(add_base(doc.model())).unwrap();
        assert_eq!(fire_of_named(doc.model(), name), "REI-M 240");
        assert!(add_base(doc.model()).ops.is_empty());
    }

    #[test]
    fn insulation_reaction_to_fire_comes_with_its_sheet() {
        let b = base();
        let eps = b.materials.iter().find(|m| m.id == "eps-70f").unwrap();
        assert_eq!(eps.fire, "E");
        assert!(eps.note.contains("Isover EPS 70F"));
        let mw = b.materials.iter().find(|m| m.id == "mw-fasada").unwrap();
        assert_eq!(mw.fire, "A1");
        // PORFIX AKU is not in the handbook: no fire resistance
        let aku = b
            .materials
            .iter()
            .find(|m| m.id == "porfix-aku-248")
            .unwrap();
        assert!(aku.fire_res.is_empty());
    }
    /// George 2026-12-12: the masonry units' data from the makers'
    /// documents in the base, and taken by a project made before.
    #[test]
    fn porfix_blocks_carry_their_masonry_data() {
        let base = base();
        let get = |id: &str| base.materials.iter().find(|m| m.id == id).unwrap();
        let u = get("porfix-p2-440-300").masonry.clone().unwrap();
        assert_eq!(u.kind, crate::masonryfire::UnitKind::Aac);
        assert_eq!(u.fb, Some(2.6));
        assert_eq!(u.mortar, crate::masonryfire::Mortar::ThinLayer);
        assert!(get("porfix-p2-500-125")
            .masonry
            .as_ref()
            .unwrap()
            .fb
            .is_none());
        assert!(get("omietka-sadra").fire_finish);
        assert!(!get("omietka-vc").fire_finish);
        // no maker, no data
        assert!(get("tvarnica-300").masonry.is_none());

        let mut m = crate::starter::starter_house();
        add_base(&m).apply(&mut m).unwrap();
        let find = |m: &Model| {
            m.iter()
                .find_map(|e| match &e.kind {
                    ElementKind::Material(x) if e.name == "PORFIX P2-440 300" => {
                        Some((e.clone(), x.clone()))
                    }
                    _ => None,
                })
                .unwrap()
        };
        let (before, x) = find(&m);
        assert!(x.masonry.is_some());
        let mut after = before.clone();
        if let ElementKind::Material(y) = &mut after.kind {
            y.masonry = None;
        }
        Transaction::new("old")
            .replace(before, after)
            .apply(&mut m)
            .unwrap();
        add_base(&m).apply(&mut m).unwrap();
        assert_eq!(find(&m).1.masonry.and_then(|u| u.fb), Some(2.6));
    }
}
