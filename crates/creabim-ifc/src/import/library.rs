//! A maker's IFC file read into objects of the element library (George
//! 2026-12-05, stage 6 of the library): each object type of the file with
//! a body (IfcSanitaryTerminalType, IfcSpaceHeaterType... with
//! representation maps) becomes one object; a file whose products carry
//! their shapes themselves (no such type) becomes one object of all of
//! them. The objects keep the maker's shape and materials, take their
//! name from the file, and name where they come from: the maker and model
//! the file gives (Pset_ManufacturerTypeInformation) and the file itself.
//! The IFC file is read once, here; the library keeps the objects as its
//! own compact files, never the IFC file.

use super::{parse, ImportError, Importer};
use creabim_core::objects::{self, CatalogueObject, IfcKind, Mount, ObjectCategory, ObjectPart};
use creabim_core::{ElementKind, Model};
use std::collections::BTreeSet;

/// Prefix of the codes of objects read from IFC files, so none is ever
/// taken for a built-in object's file.
pub const IFC_CODE_PREFIX: &str = "ifc-";

/// The objects of a maker's file, and what could not be made of it.
#[derive(Debug, Default)]
pub struct LibraryObjects {
    pub objects: Vec<CatalogueObject>,
    /// Why something of the file is not among them (no body, too big...).
    pub notes: Vec<String>,
    /// The schema the file names (IFC2X3, IFC4...).
    pub schema: String,
}

/// The maker's data the file gives for a type or product.
const MAKER_PSET: &str = "Pset_ManufacturerTypeInformation";

/// Read a maker's IFC file (`text`, its name `file_name` for the source)
/// into objects of the element library, keyed `kniznica/ifc-<name>`.
pub fn import_library_objects(text: &str, file_name: &str) -> Result<LibraryObjects, ImportError> {
    let file = parse(text)?;
    let schema = file.schemas.first().cloned().unwrap_or_default();
    let by_class = file.by_class();
    if !by_class.contains_key("IFCPROJECT") && !schema.to_ascii_uppercase().starts_with("IFC") {
        return Err(ImportError::NotIfc(schema));
    }
    let mut imp = Importer::new(&file, &by_class);
    imp.run();
    // the makers' data of each object type: its own, else its products'
    let mut makers: Vec<(creabim_core::ElementId, String, bool)> = vec![];
    let mut type_ids: Vec<u64> = imp.object_types.iter().copied().collect();
    type_ids.sort_unstable();
    for t in type_ids {
        let Some(&eid) = imp.types.get(&t) else {
            continue;
        };
        let own = !imp.props(t, crate::params::TYPE_PSET).is_empty();
        let mut maker = maker_of(&imp, t);
        if maker.is_empty() {
            let mut products: Vec<u64> = imp
                .type_of
                .iter()
                .filter(|(_, ty)| **ty == t)
                .map(|(p, _)| *p)
                .collect();
            products.sort_unstable();
            maker = products
                .into_iter()
                .map(|p| maker_of(&imp, p))
                .find(|m| !m.is_empty())
                .unwrap_or_default();
        }
        makers.push((eid, maker, own));
    }
    // the whole file's, for products with no type
    let file_maker = {
        let mut all: BTreeSet<String> = BTreeSet::new();
        for (&id, e) in &file.entities {
            if e.class.starts_with("IFC") && !e.arg(0).is_null() && imp.psets.contains_key(&id) {
                let m = maker_of(&imp, id);
                if !m.is_empty() {
                    all.insert(m);
                }
            }
        }
        if all.len() == 1 {
            all.into_iter().next().unwrap_or_default()
        } else {
            String::new()
        }
    };
    let mut elements = std::mem::take(&mut imp.out);
    super::read_tags(&file, &mut elements);
    let mut warnings = std::mem::take(&mut imp.g.warnings);
    let model = super::build_model(elements, &mut warnings)?;
    // what the importer skipped of a building (walls, levels...) is no
    // matter here: only what became of the objects is told
    drop(warnings);
    let mut notes: Vec<String> = vec![];
    let stem = file_stem(file_name);
    let mut out = LibraryObjects {
        schema,
        ..Default::default()
    };
    let mut used: BTreeSet<String> = BTreeSet::new();
    for (eid, maker, own) in makers {
        let Some(e) = model.get(eid) else { continue };
        let name = e.name.trim().to_string();
        let code = free_code(&mut used, &maker, &name, &stem);
        let key = format!("{}{code}", creabim_services::extlib::OBJECT_PREFIX);
        let Some(mut c) = objects::from_type(&model, eid, &key) else {
            continue;
        };
        if !own {
            settle(&mut c.object);
        }
        c.name = if name.is_empty() { stem.clone() } else { name };
        let m = if maker.is_empty() {
            &file_maker
        } else {
            &maker
        };
        c.source = source(m, file_name);
        out.objects.push(c);
    }
    if out.objects.is_empty() {
        match whole_file(&model, &stem, &file_maker, file_name, &mut used, &mut notes) {
            Some(c) => out.objects.push(c),
            None => notes.push("the file holds no shape CreaBIM can read".into()),
        }
    }
    // only what the library takes: whole, sound, within its limits
    out.objects.retain(|c| match c.check_library() {
        Ok(()) => true,
        Err(why) => {
            notes.push(format!("{}: {why}", c.name));
            false
        }
    });
    out.notes = notes;
    Ok(out)
}

/// The maker, model and article the file gives for `id`, as one line.
fn maker_of(imp: &Importer, id: u64) -> String {
    let p = imp.props(id, MAKER_PSET);
    let text = |k: &str| {
        p.get(k)
            .and_then(|v| v.1.clone())
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
    };
    let mut parts: Vec<String> = vec![];
    for k in [
        "Manufacturer",
        "ModelLabel",
        "ModelReference",
        "ArticleNumber",
    ] {
        if let Some(v) = text(k) {
            if !parts.iter().any(|x| x == &v) {
                parts.push(v);
            }
        }
    }
    parts.join(" ")
}

/// Where an object of the file comes from: the maker's data it gives and
/// the file itself.
fn source(maker: &str, file_name: &str) -> String {
    if maker.is_empty() {
        format!("IFC súbor výrobcu {file_name}")
    } else {
        format!("{maker}; IFC súbor výrobcu {file_name}")
    }
}

fn file_stem(file_name: &str) -> String {
    let name = file_name.rsplit(['/', '\\']).next().unwrap_or(file_name);
    let stem = match name.rfind('.') {
        Some(i) if i > 0 => &name[..i],
        _ => name,
    };
    stem.trim().to_string()
}

/// A code of its own for an object: `ifc-` and the maker's or the file's
/// name and the object's, ASCII, at most 80 characters.
fn free_code(used: &mut BTreeSet<String>, maker: &str, name: &str, stem: &str) -> String {
    free_code_with(IFC_CODE_PREFIX, used, maker, name, stem)
}

/// [`free_code`] with another prefix (`rfa-` for Revit families).
pub(super) fn free_code_with(
    prefix: &str,
    used: &mut BTreeSet<String>,
    maker: &str,
    name: &str,
    stem: &str,
) -> String {
    let words = if name.is_empty() {
        stem.to_string()
    } else if maker.is_empty() {
        format!("{stem} {name}")
    } else {
        format!("{maker} {name}")
    };
    let mut slug = creabim_core::fixture::slug(&words);
    if slug.is_empty() {
        slug = "objekt".into();
    }
    let room = 80 - prefix.len() - 4;
    if slug.len() > room {
        slug.truncate(room);
        slug = slug.trim_end_matches('-').to_string();
    }
    let base = format!("{prefix}{slug}");
    let mut code = base.clone();
    let mut n = 2;
    while used.contains(&code) {
        code = format!("{base}-{n}");
        n += 1;
    }
    used.insert(code.clone());
    code
}

/// An object from another program: its back edge's middle, on its floor,
/// the origin (as every object of the catalogue), and what it is in
/// CreaBIM from its IFC class.
fn settle(t: &mut objects::ObjectType) {
    objects::recentre(&mut t.parts);
    let (category, mount) = kind_of(&t.ifc);
    t.category = category;
    t.mount = mount;
}

/// The catalogue group and the usual placing of an object of IFC kind `k`.
pub(super) fn kind_of(k: &IfcKind) -> (ObjectCategory, Mount) {
    use ObjectCategory as C;
    match (k.class.as_str(), k.predefined.as_str()) {
        ("IfcSanitaryTerminal", "TOILETPAN" | "URINAL" | "WCSEAT" | "CISTERN") => {
            (C::Toilet, Mount::Wall)
        }
        ("IfcSanitaryTerminal", "SINK") => (C::Kitchen, Mount::Wall),
        ("IfcSanitaryTerminal", _) => (C::Bathroom, Mount::Wall),
        ("IfcSpaceHeater", _) => (C::Hvac, Mount::Wall),
        ("IfcAirTerminal", _) => (C::Hvac, Mount::Ceiling),
        ("IfcFan" | "IfcUnitaryEquipment" | "IfcBoiler", _) => (C::Hvac, Mount::Floor),
        ("IfcValve" | "IfcFlowMeter" | "IfcTank" | "IfcWasteTerminal", _) => {
            (C::Plumbing, Mount::Floor)
        }
        ("IfcOutlet" | "IfcSwitchingDevice" | "IfcElectricDistributionBoard", _) => {
            (C::Electrical, Mount::Wall)
        }
        ("IfcSensor" | "IfcAlarm", _) => (C::Electrical, Mount::Ceiling),
        ("IfcLightFixture", _) => (C::Lighting, Mount::Ceiling),
        // what makes or feeds medical gases, else a hospital device
        (
            "IfcMedicalDevice",
            "AIRSTATION" | "FEEDAIRUNIT" | "OXYGENGENERATOR" | "OXYGENPLANT" | "VACUUMSTATION",
        ) => (C::Medical, Mount::Wall),
        ("IfcMedicalDevice", _) => (C::Hospital, Mount::Floor),
        ("IfcElectricAppliance", _) => (C::Kitchen, Mount::Floor),
        _ => (C::Other, Mount::Floor),
    }
}

/// One object of every shape of a file without object types (a maker's
/// pump or valve as products with their own bodies): each a part, in its
/// material, where the file has it.
fn whole_file(
    model: &Model,
    stem: &str,
    maker: &str,
    file_name: &str,
    used: &mut BTreeSet<String>,
    notes: &mut Vec<String>,
) -> Option<CatalogueObject> {
    let mut parts = vec![];
    let mut materials = vec![];
    let mut classes: Vec<String> = vec![];
    for e in model.iter() {
        let ElementKind::FreeMesh(m) = &e.kind else {
            continue;
        };
        if m.mesh.faces.is_empty() {
            continue;
        }
        let mut mesh = m.mesh.clone();
        for v in &mut mesh.vertices {
            *v += m.origin;
        }
        parts.push(ObjectPart {
            name: e.name.clone(),
            mesh,
            material: None,
        });
        materials.push(m.material.and_then(|id| {
            let mat = model.get(id)?;
            match &mat.kind {
                ElementKind::Material(x) => Some((mat.name.clone(), x.clone())),
                _ => None,
            }
        }));
        classes.push(m.ifc_class.clone());
    }
    if parts.is_empty() {
        return None;
    }
    // a class CreaBIM knows objects by, the first such of the file
    let ifc = classes
        .iter()
        .find(|c| !objects::predefined_types(c).is_empty())
        .map(|c| IfcKind::new(c, "USERDEFINED").normalized())
        .unwrap_or_else(|| {
            notes.push(format!(
                "{class} is not a class CreaBIM places as an object: the object is kept as IfcFurniture (its library file can name another)",
                class = classes[0]
            ));
            IfcKind::new("IfcFurniture", "USERDEFINED")
        });
    // the maker's model where the file gives it, else the file's name
    let code = free_code(used, "", "", if maker.is_empty() { stem } else { maker });
    let key = format!("{}{code}", creabim_services::extlib::OBJECT_PREFIX);
    let mut object = objects::ObjectType {
        category: ObjectCategory::Other,
        ifc,
        mount: Mount::Floor,
        offset: 0.0,
        parts,
        symbol: vec![],
        catalogue: Some(key.clone()),
        supply: None,
        fire: None,
    };
    settle(&mut object);
    // one product: its own name; several: the file's
    let name = match object.parts.as_slice() {
        [p] if !p.name.trim().is_empty() => p.name.trim().to_string(),
        _ => stem.to_string(),
    };
    Some(CatalogueObject {
        key,
        name,
        description: String::new(),
        object,
        materials,
        source: source(maker, file_name),
    })
}
