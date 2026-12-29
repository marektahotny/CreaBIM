//! Revit families read into objects of the element library (George
//! 2026-12-06: "most makers' BIM objects are .rfa"). A family file (.rfa)
//! is Autodesk's own closed format and only Revit works out each type's
//! shape from it, so CreaBIM's add-in for Revit (tools/revit-addin)
//! places one instance of every type of a family in a scratch project and
//! writes what Revit made of it: the triangles of each material, the type's
//! parameters, its pipe connectors, and the maker and model it names
//! (format `creabim-revit-family`, version 1). This reads that file: every
//! type becomes one object, keyed `kniznica/rfa-…`, whose source is the
//! maker and model the family gives and the family file itself.
//!
//! The add-in writes the shape in CreaBIM's object axes already (x to the
//! right seen from the front, the front towards −y, z up from the level,
//! metres; a family on a wall with its back on the wall's room face). Here
//! its back edge's middle becomes the object's origin, its heights above
//! the floor kept as the built-in objects keep theirs (or, hung, its
//! distance below the ceiling as the placing height), and its pipe
//! connectors become the object's
//! `Connection <system> DN<n>` parts, which the water, sewer and heating
//! calculations join pipes to.

use super::library::{free_code_with, kind_of, LibraryObjects};
use creabim_core::objects::{self, CatalogueObject, IfcKind, Mount, ObjectCategory, ObjectPart};
use creabim_core::{EditMesh, Material};
use glam::DVec3;
use serde::Deserialize;
use std::collections::BTreeSet;

/// Prefix of the codes of objects read from Revit families.
pub const RFA_CODE_PREFIX: &str = "rfa-";
/// What the add-in names its files' format, and the version read.
pub const FORMAT: &str = "creabim-revit-family";
pub const VERSION: u32 = 1;
/// The ending of the add-in's files.
pub const FILE_ENDING: &str = ".creabim-revit.json";

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct FamilyFile {
    pub(super) format: String,
    pub(super) version: u32,
    pub(super) revit: String,
    pub(super) file: String,
    pub(super) family: String,
    pub(super) category: String,
    pub(super) category_name: String,
    pub(super) placed_on: String,
    pub(super) ceiling_height: f64,
    pub(super) types: Vec<TypeFile>,
    pub(super) notes: Vec<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct TypeFile {
    pub(super) name: String,
    pub(super) manufacturer: String,
    pub(super) model: String,
    pub(super) url: String,
    pub(super) description: String,
    pub(super) type_comments: String,
    pub(super) ifc_export_as: String,
    pub(super) ifc_export_type: String,
    pub(super) parts: Vec<PartFile>,
    pub(super) connectors: Vec<ConnectorFile>,
    pub(super) notes: Vec<String>,
}

#[derive(Debug, Default, Clone, Deserialize)]
#[serde(default)]
pub(super) struct PartFile {
    pub(super) material: String,
    pub(super) color: Option<[u8; 3]>,
    pub(super) transparency: f64,
    pub(super) vertices: Vec<f64>,
    pub(super) triangles: Vec<u32>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct ConnectorFile {
    pub(super) domain: String,
    pub(super) system: String,
    pub(super) diameter: Option<f64>,
    pub(super) width: Option<f64>,
    pub(super) height: Option<f64>,
    pub(super) description: String,
    pub(super) origin: [f64; 3],
    pub(super) voltage: Option<f64>,
    pub(super) apparent_load: Option<f64>,
    pub(super) poles: Option<f64>,
}

/// Nominal sizes a connector's diameter is read as.
const DNS: [u32; 15] = [
    8, 10, 15, 20, 25, 32, 40, 50, 65, 80, 100, 110, 125, 150, 200,
];

/// Read one file the add-in wrote (`text`) into objects of the library.
pub fn import_revit_family(text: &str) -> Result<LibraryObjects, String> {
    let f: FamilyFile = serde_json::from_str(text)
        .map_err(|e| format!("not a file of CreaBIM's Revit add-in: {e}"))?;
    if f.format != FORMAT {
        return Err("not a file of CreaBIM's Revit add-in".into());
    }
    if f.version > VERSION {
        return Err(format!(
            "the file is of a newer version ({}) of the Revit add-in than this CreaBIM reads ({VERSION})",
            f.version
        ));
    }
    Ok(objects_of(&f))
}

/// The objects of a family, one per type (also of a family read without
/// Revit, see [`super::rfa`]).
pub(super) fn objects_of(f: &FamilyFile) -> LibraryObjects {
    let mut out = LibraryObjects {
        schema: format!("Revit {}", f.revit),
        ..Default::default()
    };
    for n in &f.notes {
        out.notes.push(format!("{}: {n}", f.file));
    }
    let mut used: BTreeSet<String> = BTreeSet::new();
    let family = f.family.trim().replace('_', " ");
    for t in &f.types {
        match object_of(f, t, &family, &mut used, &mut out.notes) {
            Ok(c) => out.objects.push(c),
            Err(why) => out.notes.push(format!("{} {}: {why}", f.file, t.name)),
        }
        for n in &t.notes {
            out.notes.push(format!("{} {}: {n}", f.file, t.name));
        }
    }
    if f.types.is_empty() {
        out.notes
            .push(format!("{}: the family has no type", f.file));
    }
    out.objects.retain(|c| match c.check_library() {
        Ok(()) => true,
        Err(why) => {
            out.notes.push(format!("{}: {why}", c.name));
            false
        }
    });
    out
}

fn object_of(
    f: &FamilyFile,
    t: &TypeFile,
    family: &str,
    used: &mut BTreeSet<String>,
    notes: &mut Vec<String>,
) -> Result<CatalogueObject, String> {
    let mut parts = vec![];
    let mut materials = vec![];
    for p in &t.parts {
        let Some(mesh) = mesh_of(p)? else { continue };
        parts.push(ObjectPart {
            name: if p.material.trim().is_empty() {
                "Revit".into()
            } else {
                p.material.trim().to_string()
            },
            mesh,
            material: None,
        });
        materials.push(Some(material_of(p)));
    }
    if parts.is_empty() {
        return Err("the type has no 3D shape".into());
    }
    let (ifc, mut category, mut mount) = kind_for(f, t);
    let placed = f.placed_on.as_str();
    match placed {
        "Wall" | "WallFace" => mount = Mount::Wall,
        "Ceiling" | "CeilingFace" => mount = Mount::Ceiling,
        _ => {}
    }
    if category == ObjectCategory::Other {
        category = kind_of(&ifc).0;
    }
    // its heights: as the built-in objects, one standing on the floor or
    // on a wall keeps its parts' heights above the floor (a wall-hung
    // basin's bowl 850 mm up, its connections below it); one hung from
    // the ceiling hangs its top the family's distance below it
    let (lo, hi) = bounds(&parts);
    let (lift, offset) = match (mount, placed) {
        (Mount::Ceiling, "Ceiling" | "CeilingFace") => (-lo.z, (f.ceiling_height - hi.z).max(0.0)),
        // on a wall's face, or under no ceiling, the height is the user's
        // choice in Revit: set on the floor
        (Mount::Ceiling, _) | (_, "WallFace") => (-lo.z, 0.0),
        _ => (0.0, 0.0),
    };
    // the object's origin: its body's back edge's middle
    let shift = DVec3::new(-(lo.x + hi.x) / 2.0, -hi.y, lift);
    for p in &mut parts {
        for v in &mut p.mesh.vertices {
            *v += shift;
        }
    }
    // its pipe connectors, as the parts the calculations join pipes to
    let mut electric: Vec<String> = vec![];
    for c in &t.connectors {
        match c.domain.as_str() {
            "DomainPiping" => match pipe_code(&c.system) {
                Some(code) => {
                    let (dn, d) = dn_of(c.diameter);
                    if let Some(d) = d {
                        if (d - f64::from(dn)).abs() > 0.5 {
                            notes.push(format!(
                                "{} {}: connector {} Ø {d:.1} mm is taken as DN{dn}",
                                f.file, t.name, c.system
                            ));
                        }
                    }
                    let at = DVec3::from_array(c.origin) + shift;
                    parts.push(stub(&format!("Connection {code} DN{dn}"), at));
                    materials.push(Some(brass()));
                }
                None => notes.push(format!(
                    "{} {}: a pipe connector of the system {} is not one CreaBIM joins pipes to",
                    f.file,
                    t.name,
                    if c.system.is_empty() { "?" } else { &c.system }
                )),
            },
            "DomainElectrical" => {
                let mut e = vec![];
                if let Some(v) = c.voltage.filter(|v| *v > 0.0) {
                    e.push(format!("{v:.0} V"));
                }
                if let Some(p) = c.poles.filter(|p| *p > 0.0) {
                    e.push(format!("{p:.0} p."));
                }
                if let Some(s) = c.apparent_load.filter(|s| *s > 0.0) {
                    e.push(format!("{s:.0} VA"));
                }
                if !e.is_empty() {
                    electric.push(e.join(", "));
                }
            }
            "DomainHvac" => {
                let size = match (c.diameter, c.width, c.height) {
                    (Some(d), _, _) => format!("Ø {:.0} mm", d * 1000.0),
                    (_, Some(w), Some(h)) => format!("{:.0} × {:.0} mm", w * 1000.0, h * 1000.0),
                    _ => String::new(),
                };
                notes.push(format!(
                    "{} {}: the air connector {} {size} is kept in the description, CreaBIM does not join ducts to objects yet",
                    f.file, t.name, c.system
                ));
                electric.push(format!("VZT {} {size}", c.system).trim().to_string());
            }
            _ => {}
        }
    }
    let maker = [t.manufacturer.trim(), t.model.trim()]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    let type_name = t.name.trim();
    let name = if type_name.is_empty() || type_name == family {
        family.to_string()
    } else if family.is_empty() {
        type_name.to_string()
    } else {
        format!("{family} {type_name}")
    };
    let code = free_code_with(RFA_CODE_PREFIX, used, &maker, type_name, &f.family);
    let key = format!("{}{code}", creabim_services::extlib::OBJECT_PREFIX);
    let mut description: Vec<String> = vec![];
    for s in [&t.description, &t.type_comments] {
        let s = s.trim();
        if !s.is_empty() && !description.iter().any(|d| d == s) {
            description.push(s.to_string());
        }
    }
    description.extend(electric);
    if !t.url.trim().is_empty() {
        description.push(t.url.trim().to_string());
    }
    Ok(CatalogueObject {
        key: key.clone(),
        name,
        description: description.join("; "),
        object: objects::ObjectType {
            category,
            ifc,
            mount,
            offset,
            parts,
            symbol: vec![],
            catalogue: Some(key),
            supply: None,
            fire: None,
        },
        materials,
        source: source(&maker, &f.file, type_name),
    })
}

/// Where an object of a family comes from: the maker and model the family
/// names, and the family file and type.
/// The kinds of pipe an object's connection may be of, as the parts name
/// them (cold and hot water, circulation, sewer, heating supply and return,
/// gas, cooling).
pub const CONNECTION_SYSTEMS: [&str; 8] = ["SV", "TV", "C", "K", "UKP", "UKS", "P", "CH"];
/// The sizes a connection may be of (DN).
pub const CONNECTION_DNS: [u32; 15] = DNS;

/// A pipe connection of an object: its kind of pipe, size and place (the
/// pipe's end, in the object's axes, metres).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Connection {
    pub system: &'static str,
    pub dn: u32,
    pub at: DVec3,
}

/// The pipe connections of `c` (its `Connection <system> DN<n>` parts),
/// each at its part's top centre, where the calculations join pipes.
pub fn connections_of(c: &CatalogueObject) -> Vec<Connection> {
    c.object
        .parts
        .iter()
        .filter_map(|p| {
            let mut w = p.name.strip_prefix("Connection ")?.split(' ');
            let system = w.next()?;
            let system = *CONNECTION_SYSTEMS.iter().find(|s| **s == system)?;
            let dn = w.next()?.strip_prefix("DN")?.parse().ok()?;
            let first = *p.mesh.vertices.first()?;
            let (lo, hi) = p
                .mesh
                .vertices
                .iter()
                .fold((first, first), |(lo, hi), v| (lo.min(*v), hi.max(*v)));
            Some(Connection {
                system,
                dn,
                at: ((lo + hi) / 2.0).truncate().extend(hi.z),
            })
        })
        .collect()
}

/// Give `c` the pipe connections `list` in place of those it has.
pub fn set_connections(c: &mut CatalogueObject, list: &[Connection]) {
    let mut keep = vec![];
    let mut materials = vec![];
    for (i, p) in c.object.parts.drain(..).enumerate() {
        if p.name.starts_with("Connection ") {
            continue;
        }
        materials.push(c.materials.get(i).cloned().flatten());
        keep.push(p);
    }
    for k in list {
        keep.push(stub(&format!("Connection {} DN{}", k.system, k.dn), k.at));
        materials.push(Some(brass()));
    }
    c.object.parts = keep;
    c.materials = materials;
}

fn source(maker: &str, file: &str, type_name: &str) -> String {
    let fam = if type_name.is_empty() {
        format!("Revit rodina {file}")
    } else {
        format!("Revit rodina {file}, typ {type_name}")
    };
    if maker.is_empty() {
        fam
    } else {
        format!("{maker}; {fam}")
    }
}

/// A part's triangles as a mesh: every index within its points, every
/// number real, within the library's reach.
fn mesh_of(p: &PartFile) -> Result<Option<EditMesh>, String> {
    if p.vertices.len() % 3 != 0 || p.triangles.len() % 3 != 0 {
        return Err("a part's points or triangles are cut short".into());
    }
    if p.triangles.is_empty() {
        return Ok(None);
    }
    if p.vertices.iter().any(|v| !v.is_finite()) {
        return Err("a part has a point that is not a number".into());
    }
    let n = (p.vertices.len() / 3) as u32;
    if p.triangles.iter().any(|&i| i >= n) {
        return Err("a triangle names a point the part does not have".into());
    }
    let vertices = p
        .vertices
        .chunks_exact(3)
        .map(|v| DVec3::new(v[0], v[1], v[2]))
        .collect();
    let faces = p.triangles.chunks_exact(3).map(|t| t.to_vec()).collect();
    Ok(Some(EditMesh { vertices, faces }))
}

/// A material of the family by its name and look (Revit's shading colour
/// and transparency).
fn material_of(p: &PartFile) -> (String, Material) {
    let name = if p.material.trim().is_empty() {
        "Revit".to_string()
    } else {
        p.material.trim().to_string()
    };
    let c = p.color.unwrap_or([200, 200, 200]);
    let m = Material {
        color: [
            f32::from(c[0]) / 255.0,
            f32::from(c[1]) / 255.0,
            f32::from(c[2]) / 255.0,
        ],
        opacity: (1.0 - (p.transparency / 100.0).clamp(0.0, 0.9)) as f32,
        ..Material::default()
    };
    (name, m)
}

fn brass() -> (String, Material) {
    (
        "Pripojenie".into(),
        Material {
            color: [196.0 / 255.0, 160.0 / 255.0, 92.0 / 255.0],
            metallic: 1.0,
            roughness: 0.3,
            ..Material::default()
        },
    )
}

fn bounds(parts: &[ObjectPart]) -> (DVec3, DVec3) {
    let mut it = parts.iter().flat_map(|p| p.mesh.vertices.iter());
    let first = it.next().copied().unwrap_or_default();
    it.fold((first, first), |(lo, hi), v| (lo.min(*v), hi.max(*v)))
}

/// The connection stub of a pipe connector at `at`: a small upright
/// cylinder whose top's middle is the connector (as the built-in objects'
/// `Connection` parts, see `creabim_core::fixture::part_connectors`).
fn stub(name: &str, c: DVec3) -> ObjectPart {
    let (r, h, n) = (0.011, 0.02, 8);
    let mut vertices = vec![];
    for z in [c.z - h, c.z] {
        for i in 0..n {
            let a = std::f64::consts::TAU * f64::from(i) / f64::from(n);
            vertices.push(DVec3::new(c.x + r * a.cos(), c.y + r * a.sin(), z));
        }
    }
    let n = n as u32;
    let mut faces = vec![(0..n).rev().collect::<Vec<u32>>(), (n..2 * n).collect()];
    for i in 0..n {
        let j = (i + 1) % n;
        faces.push(vec![i, j, n + j, n + i]);
    }
    ObjectPart {
        name: name.into(),
        mesh: EditMesh { vertices, faces },
        material: None,
    }
}

/// The CreaBIM system of a Revit pipe system type.
fn pipe_code(system: &str) -> Option<&'static str> {
    Some(match system {
        "DomesticColdWater" => "SV",
        "DomesticHotWater" => "TV",
        "Sanitary" => "K",
        "SupplyHydronic" => "UKP",
        "ReturnHydronic" => "UKS",
        _ => return None,
    })
}

/// The nominal size of a connector `diameter` (m) across: the nearest of
/// [`DNS`]; DN15 where the family gives none. With the diameter in mm.
fn dn_of(diameter: Option<f64>) -> (u32, Option<f64>) {
    let Some(d) = diameter.filter(|d| d.is_finite() && *d > 0.0) else {
        return (15, None);
    };
    let mm = d * 1000.0;
    let dn = DNS
        .into_iter()
        .min_by(|a, b| {
            (f64::from(*a) - mm)
                .abs()
                .total_cmp(&(f64::from(*b) - mm).abs())
        })
        .unwrap_or(15);
    (dn, Some(mm))
}

/// What a type is in IFC and in CreaBIM's catalogue, and how it is
/// placed: the IFC class the family names for export (IfcExportAs), else
/// from its Revit category and, within it, its name.
fn kind_for(f: &FamilyFile, t: &TypeFile) -> (IfcKind, ObjectCategory, Mount) {
    use ObjectCategory as C;
    let words = format!("{} {} {}", f.family, t.name, t.description).to_lowercase();
    let has = |keys: &[&str]| keys.iter().any(|k| words.contains(k));
    if !t.ifc_export_as.trim().is_empty() {
        let (class, pre) = match t.ifc_export_as.trim().split_once('.') {
            Some((c, p)) => (c.to_string(), p.to_string()),
            None => (
                t.ifc_export_as.trim().to_string(),
                t.ifc_export_type.trim().to_string(),
            ),
        };
        let class = objects::class_of_type(&class)
            .map(str::to_string)
            .unwrap_or(class);
        let pre = if pre.is_empty() {
            "USERDEFINED".to_string()
        } else {
            pre
        };
        let ifc = IfcKind::new(&class, &pre).normalized();
        let (c, m) = kind_of(&ifc);
        return (ifc, c, m);
    }
    let k = |c: &str, p: &str| IfcKind::new(c, p).normalized();
    match f.category.as_str() {
        "OST_PlumbingFixtures" => {
            let p = if has(&["wc", "záchod", "zachod", "toilet", "klozet"]) {
                "TOILETPAN"
            } else if has(&["pisoár", "pisoar", "urinal"]) {
                "URINAL"
            } else if has(&["bidet"]) {
                "BIDET"
            } else if has(&["vaňa", "vana", "bath"]) {
                "BATH"
            } else if has(&["sprch", "shower"]) {
                "SHOWER"
            } else if has(&["drez", "dřez", "sink"]) {
                "SINK"
            } else if has(&["umývad", "umyvad", "basin", "lavabo"]) {
                "WASHHANDBASIN"
            } else {
                "USERDEFINED"
            };
            let ifc = k("IfcSanitaryTerminal", p);
            let (c, m) = kind_of(&ifc);
            (ifc, c, m)
        }
        "OST_PlumbingEquipment" => {
            let ifc = if has(&[
                "ohrievač",
                "ohrievac",
                "ohřívač",
                "zásobník",
                "zasobnik",
                "bojler",
                "heater",
                "tank",
            ]) {
                k("IfcTank", "STORAGE")
            } else {
                k("IfcFurniture", "USERDEFINED")
            };
            (ifc, C::Plumbing, Mount::Floor)
        }
        "OST_MechanicalEquipment" => {
            if has(&[
                "radiátor",
                "radiator",
                "vykurovacie teleso",
                "otopné těleso",
            ]) {
                (k("IfcSpaceHeater", "RADIATOR"), C::Hvac, Mount::Wall)
            } else if has(&["konvektor", "convector"]) {
                (k("IfcSpaceHeater", "CONVECTOR"), C::Hvac, Mount::Wall)
            } else if has(&["kotol", "kotel", "boiler"]) {
                (k("IfcBoiler", "WATER"), C::Utility, Mount::Wall)
            } else if has(&["ventilátor", "ventilator", "fan"]) {
                (k("IfcFan", "USERDEFINED"), C::Hvac, Mount::Floor)
            } else if has(&["expanzn", "expansion"]) {
                (k("IfcTank", "EXPANSION"), C::Utility, Mount::Floor)
            } else if has(&["zásobník", "zasobnik", "nádrž", "nadrz", "tank"]) {
                (k("IfcTank", "STORAGE"), C::Utility, Mount::Floor)
            } else {
                (
                    k("IfcUnitaryEquipment", "USERDEFINED"),
                    C::Hvac,
                    Mount::Floor,
                )
            }
        }
        "OST_DuctTerminal" => (k("IfcAirTerminal", "USERDEFINED"), C::Hvac, Mount::Ceiling),
        "OST_PipeAccessory" => (k("IfcValve", "USERDEFINED"), C::Plumbing, Mount::Floor),
        "OST_LightingFixtures" => (
            k("IfcLightFixture", "USERDEFINED"),
            C::Lighting,
            Mount::Ceiling,
        ),
        "OST_LightingDevices" => (
            k("IfcSwitchingDevice", "USERDEFINED"),
            C::Electrical,
            Mount::Wall,
        ),
        "OST_ElectricalFixtures"
        | "OST_CommunicationDevices"
        | "OST_DataDevices"
        | "OST_TelephoneDevices"
        | "OST_SecurityDevices"
        | "OST_NurseCallDevices" => (k("IfcOutlet", "USERDEFINED"), C::Electrical, Mount::Wall),
        "OST_ElectricalEquipment" => (
            k("IfcElectricDistributionBoard", "USERDEFINED"),
            C::Electrical,
            Mount::Wall,
        ),
        "OST_FireAlarmDevices" => (k("IfcAlarm", "USERDEFINED"), C::Electrical, Mount::Ceiling),
        "OST_MedicalEquipment" => (
            k("IfcMedicalDevice", "USERDEFINED"),
            C::Hospital,
            Mount::Floor,
        ),
        "OST_FoodServiceEquipment" => (
            k("IfcElectricAppliance", "USERDEFINED"),
            C::Kitchen,
            Mount::Floor,
        ),
        "OST_Casework" => (k("IfcFurniture", "USERDEFINED"), C::Kitchen, Mount::Wall),
        "OST_Entourage" | "OST_Planting" => {
            (k("IfcFurniture", "USERDEFINED"), C::Entourage, Mount::Floor)
        }
        _ => (k("IfcFurniture", "USERDEFINED"), C::Other, Mount::Floor),
    }
}
