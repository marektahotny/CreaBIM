//! Revit families (.rfa) read WITHOUT Revit (George 2026-12-07: his Revit
//! licence ended; "in future I need it without Revit"). CreaBIM carries a
//! small helper, `creabim-rfa` (tools/rfa-reader), that reads the family
//! file through RvtIO (MIT, reads Revit 2020–2027 files without Revit)
//! and writes, as format `creabim-rfa-read` 1:
//!
//! - the scene of the family at the type it was saved at (triangles in
//!   metres, x right, the front towards −y, z up), as RvtIO decodes it;
//! - every type with its parameters, and for the other types the shapes
//!   RvtIO computes or the reason it does not (`Refusal`);
//! - the family's PartAtom, the XML Revit itself writes into every family:
//!   its category and each type's parameters with their units.
//!
//! Each type becomes one object (as from the Revit add-in, see
//! [`super::revit`]). A type RvtIO does not compute takes the saved
//! type's shape only when every length and angle of it (PartAtom) is the
//! saved type's; otherwise it is left out, and the notes say why. The file
//! keeps no pipe connector RvtIO reads (system, size, place): those are
//! given in the import window, before the objects are added.

use super::library::LibraryObjects;
use super::revit::{self, ConnectorFile, FamilyFile, PartFile, TypeFile};
use serde::Deserialize;
use serde_json::Value;
use std::collections::BTreeMap;

/// What the helper names its output's format, and the version read.
pub const FORMAT: &str = "creabim-rfa-read";
pub const VERSION: u32 = 1;

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct ReadFile {
    format: String,
    version: u32,
    reader: String,
    file: String,
    part_atom: Option<String>,
    scene: Scene,
    family_types: Option<FamilyTypes>,
    diagnostics: Value,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "PascalCase")]
struct Scene {
    geometries: Vec<Geometry>,
    instances: Vec<Instance>,
    materials: Vec<SceneMaterial>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "PascalCase")]
struct Geometry {
    id: i64,
    vertices: Vec<f64>,
    indices: Vec<u32>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "PascalCase")]
struct Instance {
    geometry_id: i64,
    transform: Vec<f64>,
    material_id: Option<i64>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "PascalCase")]
struct SceneMaterial {
    id: i64,
    name: String,
    /// sRGB 0..1 (IOScene) or 0..255.
    color: Option<Vec<f64>>,
    opacity: Option<f64>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "PascalCase")]
struct FamilyTypes {
    saved_index: usize,
    types: Vec<FamilyType>,
    geometries: Vec<Geometry>,
    materials: Vec<SceneMaterial>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "PascalCase")]
struct FamilyType {
    name: String,
    parameters: Vec<Param>,
    instances: Option<Vec<Instance>>,
    refusal: Option<Value>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "PascalCase")]
struct Param {
    name: String,
    text: Option<String>,
}

/// One type of PartAtom: its parameters by name, with value and unit.
#[derive(Debug, Default, Clone)]
struct AtomType {
    name: String,
    /// (name, value as Revit shows it, unit)
    params: Vec<(String, String, String)>,
}

#[derive(Debug, Default)]
struct Atom {
    title: String,
    category: String,
    product_version: String,
    types: Vec<AtomType>,
}

/// Read the helper's output (`text`) into objects of the library.
pub fn import_rfa_read(text: &str) -> Result<LibraryObjects, String> {
    let r: ReadFile = serde_json::from_str(text)
        .map_err(|e| format!("not a file of CreaBIM's .rfa reader: {e}"))?;
    if r.format != FORMAT {
        return Err("not a file of CreaBIM's .rfa reader".into());
    }
    if r.version > VERSION {
        return Err(format!(
            "the file is of a newer version ({}) of the .rfa reader than this CreaBIM reads ({VERSION})",
            r.version
        ));
    }
    let atom = r.part_atom.as_deref().map(part_atom).unwrap_or_default();
    let mut notes: Vec<String> = vec![];
    if let Some(list) = r.diagnostics.as_array() {
        for d in list.iter().take(20) {
            let msg = d
                .get("Message")
                .and_then(Value::as_str)
                .map(str::to_string)
                .unwrap_or_else(|| d.to_string());
            notes.push(format!("{} – {msg}", r.reader));
        }
    }
    let ft = r.family_types.unwrap_or_default();
    let mut geometries: BTreeMap<i64, &Geometry> = BTreeMap::new();
    for g in r.scene.geometries.iter().chain(&ft.geometries) {
        geometries.insert(g.id, g);
    }
    let mut materials: BTreeMap<i64, &SceneMaterial> = BTreeMap::new();
    for m in r.scene.materials.iter().chain(&ft.materials) {
        materials.insert(m.id, m);
    }
    let saved_parts = parts_of(&r.scene.instances, &geometries, &materials)?;
    let saved_atom = ft
        .types
        .get(ft.saved_index)
        .and_then(|t| atom.types.iter().find(|a| a.name == t.name));
    let mut types = vec![];
    // a family without named types: the one shape it has
    let listed: Vec<FamilyType> = if ft.types.is_empty() {
        vec![FamilyType {
            name: String::new(),
            ..Default::default()
        }]
    } else {
        ft.types
    };
    for (i, t) in listed.iter().enumerate() {
        let parts = if i == ft.saved_index || listed.len() == 1 {
            saved_parts.clone()
        } else if let Some(inst) = &t.instances {
            parts_of(inst, &geometries, &materials)?
        } else {
            let a = atom.types.iter().find(|a| a.name == t.name);
            match (saved_atom, a) {
                (Some(s), Some(a)) if same_sizes(s, a) => {
                    notes.push(format!(
                        "{}: the shape is the saved type's {}: its lengths and angles are the same",
                        t.name, s.name
                    ));
                    saved_parts.clone()
                }
                _ => {
                    let why = t
                        .refusal
                        .as_ref()
                        .and_then(|v| v.get("Code"))
                        .and_then(Value::as_str)
                        .unwrap_or("not computed");
                    notes.push(format!(
                        "{}: the shape of this type could not be read without Revit ({why}); its sizes differ from the saved type's",
                        t.name
                    ));
                    continue;
                }
            }
        };
        let get = |bip: &str, names: &[&str]| -> String {
            t.parameters
                .iter()
                .find(|p| p.name == bip)
                .and_then(|p| p.text.clone())
                .or_else(|| {
                    atom.types.iter().find(|a| a.name == t.name).and_then(|a| {
                        a.params
                            .iter()
                            .find(|p| names.iter().any(|n| p.0.eq_ignore_ascii_case(n)))
                            .map(|p| p.1.clone())
                    })
                })
                .unwrap_or_default()
                .trim()
                .to_string()
        };
        types.push(TypeFile {
            name: t.name.clone(),
            manufacturer: get(
                "ALL_MODEL_MANUFACTURER",
                &["Výrobce", "Výrobca", "Manufacturer", "Hersteller"],
            ),
            model: get("ALL_MODEL_MODEL", &["Model", "Modell"]),
            url: get("ALL_MODEL_URL", &["URL"]),
            description: get(
                "ALL_MODEL_DESCRIPTION",
                &["Popis", "Description", "Beschreibung"],
            ),
            type_comments: get(
                "ALL_MODEL_TYPE_COMMENTS",
                &[
                    "Komentáře k typu",
                    "Komentáre k typu",
                    "Type Comments",
                    "Typenkommentare",
                ],
            ),
            ifc_export_as: get("IFC_EXPORT_ELEMENT_TYPE_AS", &["IfcExportAs"]),
            ifc_export_type: get("IFC_EXPORT_PREDEFINEDTYPE_TYPE", &["IfcExportType"]),
            parts,
            connectors: Vec::<ConnectorFile>::new(),
            notes: vec![],
        });
    }
    let family = if atom.title.is_empty() {
        r.file.trim_end_matches(".rfa").to_string()
    } else {
        atom.title.clone()
    };
    let f = FamilyFile {
        format: revit::FORMAT.into(),
        version: revit::VERSION,
        revit: atom.product_version.clone(),
        file: r.file.clone(),
        family,
        category: category_of(&atom.category).into(),
        category_name: atom.category.clone(),
        placed_on: "Level".into(),
        ceiling_height: 0.0,
        types,
        notes,
    };
    let mut out = revit::objects_of(&f);
    out.schema = if f.revit.is_empty() {
        r.reader.clone()
    } else {
        format!("Revit {}, {}", f.revit, r.reader)
    };
    if !out.objects.is_empty() {
        out.notes.push(format!(
            "{}: the pipe connections are not readable without Revit: give them before adding",
            r.file
        ));
    }
    Ok(out)
}

/// The triangles of `instances`, one part per material.
fn parts_of(
    instances: &[Instance],
    geometries: &BTreeMap<i64, &Geometry>,
    materials: &BTreeMap<i64, &SceneMaterial>,
) -> Result<Vec<PartFile>, String> {
    let mut by: BTreeMap<Option<i64>, PartFile> = BTreeMap::new();
    for i in instances {
        let Some(g) = geometries.get(&i.geometry_id) else {
            continue;
        };
        if g.vertices.len() % 3 != 0 || g.indices.len() % 3 != 0 {
            return Err("a part's points or triangles are cut short".into());
        }
        let n = (g.vertices.len() / 3) as u32;
        if g.indices.iter().any(|&k| k >= n) {
            return Err("a triangle names a point the part does not have".into());
        }
        let t = &i.transform;
        let m = if t.len() == 12 {
            [
                t[0], t[1], t[2], t[3], t[4], t[5], t[6], t[7], t[8], t[9], t[10], t[11],
            ]
        } else {
            [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0]
        };
        let part = by.entry(i.material_id).or_insert_with(|| {
            let mat = i.material_id.and_then(|id| materials.get(&id));
            PartFile {
                material: mat.map(|m| m.name.clone()).unwrap_or_default(),
                color: mat.and_then(|m| colour(m.color.as_deref())),
                transparency: mat
                    .and_then(|m| m.opacity)
                    .map_or(0.0, |o| (1.0 - o) * 100.0),
                vertices: vec![],
                triangles: vec![],
            }
        });
        let base = (part.vertices.len() / 3) as u32;
        for v in g.vertices.chunks_exact(3) {
            // the basis vectors (x, y, z axes) one after another, then the move
            let (x, y, z) = (v[0], v[1], v[2]);
            part.vertices.push(m[0] * x + m[3] * y + m[6] * z + m[9]);
            part.vertices.push(m[1] * x + m[4] * y + m[7] * z + m[10]);
            part.vertices.push(m[2] * x + m[5] * y + m[8] * z + m[11]);
        }
        part.triangles.extend(g.indices.iter().map(|k| k + base));
    }
    Ok(by.into_values().collect())
}

fn colour(c: Option<&[f64]>) -> Option<[u8; 3]> {
    let c = c?;
    if c.len() < 3 {
        return None;
    }
    let scale = if c.iter().take(3).all(|v| *v <= 1.0) {
        255.0
    } else {
        1.0
    };
    Some([
        (c[0] * scale).round().clamp(0.0, 255.0) as u8,
        (c[1] * scale).round().clamp(0.0, 255.0) as u8,
        (c[2] * scale).round().clamp(0.0, 255.0) as u8,
    ])
}

/// Whether type `b` has every length and angle of the saved type `a`.
fn same_sizes(a: &AtomType, b: &AtomType) -> bool {
    let sizes = |t: &AtomType| -> BTreeMap<String, String> {
        t.params
            .iter()
            .filter(|p| matches!(p.2.as_str(), "mm" | "cm" | "m" | "ft" | "in" | "°"))
            .map(|p| (p.0.clone(), p.1.clone()))
            .collect()
    };
    let (sa, sb) = (sizes(a), sizes(b));
    sa == sb
}

/// The PartAtom of a family: its title, category, Revit version and types.
fn part_atom(xml: &str) -> Atom {
    let mut a = Atom::default();
    let Ok(doc) = roxmltree::Document::parse(xml) else {
        return a;
    };
    let root = doc.root_element();
    for n in root.children().filter(|n| n.is_element()) {
        match n.tag_name().name() {
            "title" => a.title = n.text().unwrap_or_default().trim().to_string(),
            "category" => {
                let scheme = n
                    .children()
                    .find(|c| c.tag_name().name() == "scheme")
                    .and_then(|c| c.text())
                    .unwrap_or_default();
                if scheme == "adsk:revit:grouping" {
                    a.category = n
                        .children()
                        .find(|c| c.tag_name().name() == "term")
                        .and_then(|c| c.text())
                        .unwrap_or_default()
                        .trim()
                        .to_string();
                }
            }
            _ => {}
        }
    }
    for n in root.descendants() {
        match n.tag_name().name() {
            "product-version" if a.product_version.is_empty() => {
                a.product_version = n.text().unwrap_or_default().trim().to_string();
            }
            "part" => {
                let mut t = AtomType::default();
                for c in n.children().filter(|c| c.is_element()) {
                    let tag = c.tag_name().name();
                    if tag == "title" {
                        t.name = c.text().unwrap_or_default().trim().to_string();
                        continue;
                    }
                    let name = c
                        .attribute("displayName")
                        .map(str::to_string)
                        .unwrap_or_else(|| tag.replace('_', " "));
                    let unit = c.attribute("units").unwrap_or_default().to_string();
                    t.params
                        .push((name, c.text().unwrap_or_default().trim().to_string(), unit));
                }
                a.types.push(t);
            }
            _ => {}
        }
    }
    a
}

/// The Revit category of a family by the name PartAtom gives it (in the
/// language of the Revit that saved it: English, Czech, Slovak, German).
fn category_of(name: &str) -> &'static str {
    let n = name.to_lowercase();
    let has = |keys: &[&str]| keys.iter().any(|k| n.contains(k));
    if has(&[
        "mechanical equipment",
        "mechanická zař",
        "mechanické zariad",
        "mechanisch",
    ]) {
        "OST_MechanicalEquipment"
    } else if has(&[
        "plumbing fixture",
        "zařizovací",
        "zariaďovacie",
        "sanitär",
        "sanitarinstallation",
    ]) {
        "OST_PlumbingFixtures"
    } else if has(&["plumbing equipment"]) {
        "OST_PlumbingEquipment"
    } else if has(&["air terminal", "vyústě", "vyúste", "luftdurchlass"]) {
        "OST_DuctTerminal"
    } else if has(&[
        "pipe accessor",
        "potrubní příslušenství",
        "príslušenstvo potrubia",
        "rohrzubehör",
    ]) {
        "OST_PipeAccessory"
    } else if has(&["lighting fixture", "svítidl", "svietidl", "leuchte"]) {
        "OST_LightingFixtures"
    } else if has(&["lighting device", "spínač", "spínač"]) {
        "OST_LightingDevices"
    } else if has(&[
        "electrical fixture",
        "elektrická zařízení",
        "elektrické zariad",
    ]) {
        "OST_ElectricalFixtures"
    } else if has(&[
        "electrical equipment",
        "elektrické vybavení",
        "elektrické vybavenie",
        "elektrische ausstattung",
    ]) {
        "OST_ElectricalEquipment"
    } else if has(&["fire alarm", "požární", "požiarn", "brandmelde"]) {
        "OST_FireAlarmDevices"
    } else if has(&["medical", "zdravotn", "medizin"]) {
        "OST_MedicalEquipment"
    } else if has(&["food service", "gastro"]) {
        "OST_FoodServiceEquipment"
    } else if has(&[
        "casework",
        "vestavěný nábytek",
        "vstavaný nábytok",
        "einbau",
    ]) {
        "OST_Casework"
    } else if has(&["furniture", "nábyt", "möbel"]) {
        "OST_Furniture"
    } else if has(&["entourage", "planting", "doplňk", "vegetac", "pflanz"]) {
        "OST_Entourage"
    } else {
        "OST_GenericModel"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn part_atom_gives_category_types_and_units() {
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<entry xmlns="http://www.w3.org/2005/Atom" xmlns:A="urn:schemas-autodesk-com:partatom"><title>Fam</title>
<category><term>Mechanická zařízení</term><scheme>adsk:revit:grouping</scheme></category>
<link rel="design-2d"><A:design-file><A:product-version>2027</A:product-version></A:design-file></link>
<A:family type="user"><A:part type="user"><title>T1</title><Šírka type="custom" typeOfParameter="Délka" units="mm">450</Šírka><Výrobce type="system">X</Výrobce></A:part>
<A:part type="user"><title>T2</title><Šírka type="custom" units="mm">450</Šírka><Výrobce type="system">Y</Výrobce></A:part>
<A:part type="user"><title>T3</title><Šírka type="custom" units="mm">600</Šírka></A:part></A:family></entry>"#;
        let a = part_atom(xml);
        assert_eq!(a.title, "Fam");
        assert_eq!(category_of(&a.category), "OST_MechanicalEquipment");
        assert_eq!(a.product_version, "2027");
        assert_eq!(a.types.len(), 3);
        assert!(same_sizes(&a.types[0], &a.types[1]));
        assert!(!same_sizes(&a.types[0], &a.types[2]));
    }
}
