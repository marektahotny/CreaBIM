//! Furniture and fixtures in the app: the Catalogue window (the starter
//! objects and the user's own by category, with pictures; click one to
//! place it; import one from Blender, FreeCAD or glTF; save the selection
//! as one; the project's own object types), the user's catalogue kept as
//! one JSON file per object in `<settings>/CreaBIM/catalogue`, and the
//! Properties of objects and of their types.

use super::*;
use creabim_core::catalogue::heat::{self, HeatKind};
use creabim_core::catalogue::{Sanitary, ShowerShape, SHOWER_MAX, SHOWER_STEP};
use creabim_core::objects::{
    self, CatalogueObject, IfcKind, Mount, ObjectCategory, ObjectType, IFC_CLASSES,
};
use std::path::{Path, PathBuf};

/// Side of a catalogue picture, in points.
const THUMB: usize = 76;

/// The Catalogue window's state, for the session.
#[derive(Default)]
pub(super) struct CatalogueUi {
    pub open: bool,
    /// The category shown; none shows them all.
    category: Option<ObjectCategory>,
    filter: String,
    /// The user's own objects, read from their folder when first needed.
    user: Option<Vec<CatalogueObject>>,
    /// The program's, the library's and the user's own objects as the
    /// window lists them; empty: to be listed again.
    shown: std::rc::Rc<Vec<Shown>>,
    /// Pictures by catalogue key (the project's types' has their looks).
    thumbs: HashMap<String, egui::TextureHandle>,
    /// The name the selection is saved under.
    save_name: String,
    /// Objects added to the element library since the program started
    /// (from a maker's IFC file): shown with the library's own till the
    /// next start reads them from their files.
    pub added: Vec<CatalogueObject>,
}

/// An object listed: with its type in the project, or the user's own.
/// Last, the key its picture is kept under.
type Shown = (CatalogueObject, Option<ElementId>, bool, String);

/// An object with no type in the project, its picture under its own key.
fn listed(c: CatalogueObject, own: Option<ElementId>, user: bool) -> Shown {
    let key = c.key.clone();
    (c, own, user, key)
}

/// How long a frame may draw pictures not drawn yet, ms.
const THUMBS_MS: u128 = 12;

/// A number that changes when what an object looks like does.
fn looks_of(c: &CatalogueObject) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    serde_json::to_string(&c.object)
        .unwrap_or_default()
        .hash(&mut h);
    h.finish()
}

/// What a click in the window asks for.
enum CatAsk {
    Place(Box<CatalogueObject>, Option<ElementId>),
    Import,
    SaveSelection,
    Delete(String),
    Reveal,
}

/// The folder of the user's own catalogue.
pub(super) fn user_dir() -> Option<PathBuf> {
    crate::files::settings_dir().map(|d| d.join("catalogue"))
}

/// Every catalogue object in `dir`, by name.
pub(super) fn load_dir(dir: &Path) -> Vec<CatalogueObject> {
    let mut out: Vec<CatalogueObject> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "json"))
        .filter_map(|e| {
            let text = std::fs::read_to_string(e.path()).ok()?;
            let mut c = CatalogueObject::from_json(&text).ok()?;
            // the file is the object: its name is its key
            let stem = e.path().file_stem()?.to_str()?.to_string();
            c.key = format!("user/{stem}");
            c.object.catalogue = Some(c.key.clone());
            Some(c)
        })
        .collect();
    out.sort_by_key(|c| c.name.to_lowercase());
    out
}

/// A file name for an object called `name` in `dir`, not yet taken.
pub(super) fn free_key(dir: &Path, name: &str) -> String {
    let mut slug: String = name
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    while slug.contains("--") {
        slug = slug.replace("--", "-");
    }
    let slug = slug.trim_matches('-');
    let slug = if slug.is_empty() { "object" } else { slug };
    let mut n = 1;
    loop {
        let stem = if n == 1 {
            slug.to_string()
        } else {
            format!("{slug}-{n}")
        };
        if !dir.join(format!("{stem}.json")).exists() {
            return format!("user/{stem}");
        }
        n += 1;
    }
}

/// Write `c` into `dir` under its key.
pub(super) fn save_to(dir: &Path, c: &CatalogueObject) -> std::io::Result<PathBuf> {
    std::fs::create_dir_all(dir)?;
    let stem = c.key.strip_prefix("user/").unwrap_or(&c.key);
    let path = dir.join(format!("{stem}.json"));
    std::fs::write(&path, c.to_json())?;
    Ok(path)
}

/// Remove the object keyed `key` from `dir`.
pub(super) fn delete_from(dir: &Path, key: &str) -> std::io::Result<()> {
    let stem = key.strip_prefix("user/").unwrap_or(key);
    std::fs::remove_file(dir.join(format!("{stem}.json")))
}

/// A picture of `c`: its parts in their colours, seen from the front,
/// a little to the right and above, drawn in software.
pub(super) fn thumbnail(c: &CatalogueObject, size: usize) -> egui::ColorImage {
    let ss = 2;
    let n = size * ss;
    let d = DVec3::new(-0.55, 1.0, -0.75).normalize();
    let r = d.cross(DVec3::Z).normalize();
    let u = r.cross(d);
    let light = DVec3::new(0.35, -0.65, 0.85).normalize();
    let tris: Vec<([DVec3; 3], [f32; 3])> = c
        .object
        .parts
        .iter()
        .enumerate()
        .flat_map(|(i, p)| {
            let color = c
                .materials
                .get(i)
                .and_then(|m| m.as_ref())
                .map_or([0.8, 0.78, 0.74], |m| m.1.color);
            let v = &p.mesh.vertices;
            p.mesh.faces.iter().flat_map(move |f| {
                (1..f.len().saturating_sub(1)).filter_map(move |k| {
                    let t = [
                        *v.get(f[0] as usize)?,
                        *v.get(f[k] as usize)?,
                        *v.get(f[k + 1] as usize)?,
                    ];
                    Some((t, color))
                })
            })
        })
        .collect();
    let mut img = vec![[0u8; 4]; n * n];
    if tris.is_empty() {
        return egui::ColorImage::new([size, size], vec![egui::Color32::TRANSPARENT; size * size]);
    }
    let proj = |p: DVec3| DVec3::new(p.dot(r), p.dot(u), p.dot(d));
    let (mut lo, mut hi) = (DVec3::splat(f64::MAX), DVec3::splat(f64::MIN));
    for (t, _) in &tris {
        for p in t {
            let q = proj(*p);
            lo = lo.min(q);
            hi = hi.max(q);
        }
    }
    let span = (hi.x - lo.x).max(hi.y - lo.y).max(1e-6);
    let scale = (n as f64 * 0.9) / span;
    let mid = (lo + hi) / 2.0;
    let to_px = |q: DVec3| {
        DVec3::new(
            (q.x - mid.x) * scale + n as f64 / 2.0,
            n as f64 / 2.0 - (q.y - mid.y) * scale,
            q.z,
        )
    };
    let mut depth = vec![f64::MAX; n * n];
    for (t, color) in &tris {
        let mut normal = (t[1] - t[0]).cross(t[2] - t[0]);
        if normal.length_squared() < 1e-18 {
            continue;
        }
        normal = normal.normalize();
        if normal.dot(d) > 0.0 {
            normal = -normal;
        }
        let shade = 0.5 + 0.5 * normal.dot(light).max(0.0) as f32;
        let rgb = color.map(|c| ((c * shade).clamp(0.0, 1.0) * 255.0) as u8);
        let s = t.map(|p| to_px(proj(p)));
        let x0 = s
            .iter()
            .map(|p| p.x)
            .fold(f64::MAX, f64::min)
            .floor()
            .max(0.0) as usize;
        let x1 = (s.iter().map(|p| p.x).fold(f64::MIN, f64::max).ceil() as usize).min(n - 1);
        let y0 = s
            .iter()
            .map(|p| p.y)
            .fold(f64::MAX, f64::min)
            .floor()
            .max(0.0) as usize;
        let y1 = (s.iter().map(|p| p.y).fold(f64::MIN, f64::max).ceil() as usize).min(n - 1);
        let area = (s[1].x - s[0].x) * (s[2].y - s[0].y) - (s[2].x - s[0].x) * (s[1].y - s[0].y);
        if area.abs() < 1e-12 || x0 > x1 || y0 > y1 {
            continue;
        }
        for y in y0..=y1 {
            for x in x0..=x1 {
                let (px, py) = (x as f64 + 0.5, y as f64 + 0.5);
                let w0 = ((s[1].x - px) * (s[2].y - py) - (s[2].x - px) * (s[1].y - py)) / area;
                let w1 = ((s[2].x - px) * (s[0].y - py) - (s[0].x - px) * (s[2].y - py)) / area;
                let w2 = 1.0 - w0 - w1;
                if w0 < 0.0 || w1 < 0.0 || w2 < 0.0 {
                    continue;
                }
                let z = w0 * s[0].z + w1 * s[1].z + w2 * s[2].z;
                let i = y * n + x;
                if z < depth[i] {
                    depth[i] = z;
                    img[i] = [rgb[0], rgb[1], rgb[2], 255];
                }
            }
        }
    }
    // down to size, averaging each block
    let mut px = Vec::with_capacity(size * size);
    for y in 0..size {
        for x in 0..size {
            let mut acc = [0u32; 4];
            for dy in 0..ss {
                for dx in 0..ss {
                    let p = img[(y * ss + dy) * n + x * ss + dx];
                    let a = p[3] as u32;
                    for k in 0..3 {
                        acc[k] += p[k] as u32 * a / 255;
                    }
                    acc[3] += a;
                }
            }
            let k = (ss * ss) as u32;
            px.push(egui::Color32::from_rgba_premultiplied(
                (acc[0] / k) as u8,
                (acc[1] / k) as u8,
                (acc[2] / k) as u8,
                (acc[3] / k) as u8,
            ));
        }
    }
    egui::ColorImage::new([size, size], px)
}

/// The selection as a catalogue object called `name`: an object's type,
/// free meshes as they are, or any other elements as their 3D shapes.
pub(super) fn from_selection(
    model: &Model,
    ids: &[ElementId],
    name: &str,
    key: &str,
) -> Option<CatalogueObject> {
    if let [id] = ids {
        if let Some(e) = model.get(*id) {
            if let ElementKind::Object(_) = &e.kind {
                let (t, _) = creabim_core::types::type_of(model, e)?;
                let mut c = objects::from_type(model, t.id, key)?;
                c.name = name.to_string();
                return Some(c);
            }
            if let ElementKind::ElementType(_) = &e.kind {
                let mut c = objects::from_type(model, *id, key)?;
                c.name = name.to_string();
                return Some(c);
            }
        }
    }
    let meshes: Vec<ElementId> = ids
        .iter()
        .copied()
        .filter(|id| {
            model
                .get(*id)
                .is_some_and(|e| matches!(e.kind, ElementKind::FreeMesh(_)))
        })
        .collect();
    if meshes.len() == ids.len() {
        return objects::from_meshes(model, &meshes, name, key);
    }
    // anything else: its shape in 3D, each piece in its colour
    let items: Vec<_> = creabim_geom::scene::build_scene(model)
        .into_iter()
        .filter(|i| ids.contains(&i.id) && !i.ghost)
        .collect();
    let mut parts = vec![];
    let mut materials = vec![];
    for item in items {
        let mesh = creabim_core::EditMesh {
            vertices: item
                .mesh
                .positions
                .iter()
                .map(|p| DVec3::new(p[0] as f64, p[1] as f64, p[2] as f64))
                .collect(),
            faces: item.mesh.indices.chunks(3).map(|t| t.to_vec()).collect(),
        };
        let [r, g, b] = item.color.map(|c| (c * 255.0) as u8);
        let look = item
            .finish
            .map(str::to_string)
            .unwrap_or_else(|| format!("Colour #{r:02x}{g:02x}{b:02x}"));
        let mut m = creabim_core::Material::new(creabim_core::Hatch::Empty, item.color);
        m.roughness = item.surface[0];
        m.metallic = item.surface[1];
        m.opacity = item.surface[2];
        parts.push(objects::ObjectPart {
            name: model.get(item.id).map_or(String::new(), |e| e.name.clone()),
            mesh,
            material: None,
        });
        materials.push(Some((look, m)));
    }
    if parts.is_empty() {
        return None;
    }
    objects::recentre(&mut parts);
    let (category, ifc, mount) = creabim_exchange::catalogue::guess(name);
    Some(CatalogueObject {
        source: String::new(),
        key: key.to_string(),
        name: name.to_string(),
        description: String::new(),
        object: ObjectType {
            category,
            ifc,
            mount,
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

fn mount_label(m: Mount) -> &'static str {
    match m {
        Mount::Wall => "Against a wall",
        Mount::Floor => "Free-standing",
        Mount::Ceiling => "From the ceiling",
    }
}

/// A part's material: one of the project's, or none.
fn part_material(
    ui: &mut egui::Ui,
    model: &Model,
    salt: usize,
    current: &mut Option<ElementId>,
) -> bool {
    let shown = current
        .and_then(|c| model.get(c))
        .map_or("None".to_string(), |e| e.name.clone());
    let mut changed = false;
    egui::ComboBox::from_id_salt(("part_material", salt))
        .icon(crate::props::combo_icon)
        .selected_text(crate::i18n::tw(shown))
        .width(ui.available_width().min(170.0))
        .truncate()
        .show_ui(ui, |ui| {
            changed |= ui
                .selectable_value(current, None, crate::i18n::tw("None"))
                .changed();
            for e in model
                .iter()
                .filter(|e| matches!(e.kind, ElementKind::Material(_)))
            {
                changed |= ui
                    .selectable_value(current, Some(e.id), crate::i18n::tw(&e.name))
                    .changed();
            }
        });
    changed
}

/// An object type's fields. Returns the undo label of what changed, or "".
pub(super) fn type_fields(ui: &mut egui::Ui, model: &Model, o: &mut ObjectType) -> &'static str {
    let mut label = "";
    let s = o.size();
    ui.label(crate::i18n::tr(&format!(
        "{} wide, {} deep, {} high",
        crate::units::len(s.x),
        crate::units::len(s.y),
        crate::units::len(s.z)
    )));
    // one setting a row, as the rest of Properties (MU23)
    crate::props::row(ui, "Category", |ui| {
        ui.spacing_mut().combo_width = ui.available_width();
        egui::ComboBox::from_id_salt("object_category")
            .icon(crate::props::combo_icon)
            .selected_text(crate::i18n::tw(o.category.label()))
            .show_ui(ui, |ui| {
                for c in ObjectCategory::ALL {
                    if ui
                        .selectable_value(&mut o.category, c, crate::i18n::tw(c.label()))
                        .changed()
                    {
                        label = "Object category";
                    }
                }
            });
    });
    crate::props::row(ui, "Placed", |ui| {
        ui.spacing_mut().combo_width = ui.available_width();
        egui::ComboBox::from_id_salt("object_mount")
            .icon(crate::props::combo_icon)
            .selected_text(crate::i18n::tw(mount_label(o.mount)))
            .show_ui(ui, |ui| {
                for m in Mount::ALL {
                    if ui
                        .selectable_value(&mut o.mount, m, crate::i18n::tw(mount_label(m)))
                        .changed()
                    {
                        label = "Object placement";
                    }
                }
            })
            .response
            .on_hover_text(crate::i18n::t(
                "Against a wall: the Object tool backs it onto the nearest wall face. \
                 From the ceiling: it hangs below the ceiling over it, centred where clicked",
            ));
    });
    let new_at = if o.mount == Mount::Ceiling {
        "New ones below the ceiling"
    } else {
        "New ones above the floor"
    };
    crate::props::row(ui, new_at, |ui| {
        if crate::props::fill(ui, crate::units::drag(&mut o.offset).range(-10.0..=100.0))
            .on_hover_text(crate::i18n::t(
                "The height the Object tool places new ones at: to their underside, \
                 or from the ceiling down to their top",
            ))
            .changed()
        {
            label = "Object mounting height";
        }
    });
    crate::props::row(ui, "IFC class", |ui| {
        ui.spacing_mut().combo_width = ui.available_width();
        let mut class = o.ifc.class.clone();
        egui::ComboBox::from_id_salt("object_class")
            .icon(crate::props::combo_icon)
            .selected_text(crate::i18n::tw(&class))
            .show_ui(ui, |ui| {
                for (c, _, _) in IFC_CLASSES {
                    ui.selectable_value(&mut class, c.to_string(), crate::i18n::tw(*c));
                }
            });
        if class != o.ifc.class {
            o.ifc = IfcKind::new(&class, "NOTDEFINED").normalized();
            label = "Object IFC class";
        }
    });
    crate::props::row(ui, "IFC type", |ui| {
        ui.spacing_mut().combo_width = ui.available_width();
        let mut pre = o.ifc.predefined.clone();
        egui::ComboBox::from_id_salt("object_predefined")
            .icon(crate::props::combo_icon)
            .selected_text(crate::i18n::tw(&pre))
            .show_ui(ui, |ui| {
                for p in objects::predefined_types(&o.ifc.class) {
                    ui.selectable_value(&mut pre, p.to_string(), crate::i18n::tw(*p));
                }
            });
        if pre != o.ifc.predefined {
            o.ifc.predefined = pre;
            label = "Object IFC type";
        }
    });
    if let Some(k) = &o.catalogue {
        ui.label(egui::RichText::new(crate::i18n::tr(&format!("From the catalogue: {k}"))).weak());
    }
    let trades = trade_fields(ui, o);
    if !trades.is_empty() {
        label = trades;
    }
    if !o.parts.is_empty() {
        crate::props::subsection(ui, "object.parts", "Parts", true).then(|| {
            for (i, p) in o.parts.iter_mut().enumerate() {
                let name = if p.name.is_empty() {
                    format!("Part {}", i + 1)
                } else {
                    p.name.clone()
                };
                crate::props::row(ui, &name, |ui| {
                    ui.spacing_mut().combo_width = ui.available_width();
                    if part_material(ui, model, i, &mut p.material) {
                        label = "Part material";
                    }
                });
            }
        });
    }
    label
}

/// What an appliance or fixture takes from the trades: its water and
/// waste (from its family, as the plumbing calculation takes them), its
/// electricity and gas. Returns the undo label, or "".
fn trade_fields(ui: &mut egui::Ui, o: &mut ObjectType) -> &'static str {
    use creabim_core::fixture::{self, ConnKind};
    use creabim_core::objects::Supply;
    let mut label = "";
    let family = fixture::family_of_type(o).filter(|f| fixture::is_sanitary(f));
    let supply = Supply::of(o);
    // a device of a trade without a supply yet: one can be given to it
    // (George 2026-12-17: every device with several connections)
    let device = {
        use creabim_core::objects::ObjectCategory as C;
        matches!(
            o.category,
            C::Hvac | C::Plumbing | C::Medical | C::Hospital | C::Utility | C::Kitchen | C::Laundry
        ) && !o.ifc.class.eq_ignore_ascii_case("IfcFurniture")
    };
    if family.is_none() && supply.is_none() && !device {
        return label;
    }
    if crate::props::subsection(ui, "object.trades", "Trades", true) {
        if let Some(f) = family {
            let conns = fixture::local_connectors(f, None);
            let dn = |k: ConnKind| conns.iter().find(|c| c.kind == k).map(|c| c.dn);
            let rules = creabim_services::fixtures::default_rules();
            let unknown = creabim_services::fixtures::unknown_rule();
            let r = creabim_services::fixtures::match_fixture(&rules, &unknown, f, "");
            let num = crate::i18n::num;
            if let Some(d) = dn(ConnKind::SV) {
                crate::props::row(ui, "Cold water", |ui| {
                    ui.label(format!("DN {d:.0}, {} l/s", num(r.qa_stn, 2)));
                });
            }
            if let Some(d) = dn(ConnKind::TV) {
                crate::props::row(ui, "Hot water", |ui| {
                    ui.label(format!("DN {d:.0}"));
                });
            }
            if dn(ConnKind::K).is_some() {
                crate::props::row(ui, "Waste", |ui| {
                    ui.label(format!("DN {:.0}, DU {} l/s", r.drain_dn, num(r.du, 1)));
                });
            }
        }
        let mut fed = supply.is_some_and(|s| s.power_w.is_some() || s.own_circuit);
        if device || fed {
            crate::props::row(ui, "Electric supply", |ui| {
                if ui.checkbox(&mut fed, "").changed() {
                    o.supply = if fed {
                        Some(Supply::single(0.0, true))
                    } else {
                        Some(Supply {
                            power_w: None,
                            three_phase: false,
                            own_circuit: false,
                            gas_kw: supply.and_then(|s| s.gas_kw),
                        })
                    };
                    label = "Object supply";
                }
            });
        }
        if !label.is_empty() {
            return label;
        }
        let Some(mut s) = supply else {
            return label;
        };
        let before = s;
        if o.ifc.predefined.eq_ignore_ascii_case("ELECTRICCOOKER") {
            crate::props::row(ui, "Cooker", |ui| {
                ui.spacing_mut().combo_width = ui.available_width();
                let gas = s.gas_kw.is_some();
                let name = |g: bool| {
                    crate::i18n::t(if g {
                        "Gas hob, electric oven 230 V"
                    } else {
                        "Electric, 400 V"
                    })
                };
                egui::ComboBox::from_id_salt("object_cooker")
                    .icon(crate::props::combo_icon)
                    .selected_text(name(gas))
                    .show_ui(ui, |ui| {
                        for g in [false, true] {
                            if ui.selectable_label(gas == g, name(g)).clicked() && gas != g {
                                s = if g {
                                    Supply::GAS_COOKER
                                } else {
                                    Supply::ELECTRIC_COOKER
                                };
                            }
                        }
                    });
            });
        }
        if s.power_w.is_some() || s.own_circuit {
            let mut kw = s.power_w.unwrap_or(0.0) / 1000.0;
            crate::props::row(ui, "Rated power", |ui| {
                if crate::props::fill(
                    ui,
                    egui::DragValue::new(&mut kw)
                        .speed(0.05)
                        .max_decimals(2)
                        .suffix(" kW")
                        .range(0.0..=100.0),
                )
                .changed()
                {
                    s.power_w = Some(kw * 1000.0);
                }
            });
            crate::props::row(ui, "Voltage", |ui| {
                ui.spacing_mut().combo_width = ui.available_width();
                let name = |t: bool| if t { "400 V 3N" } else { "230 V" };
                egui::ComboBox::from_id_salt("object_voltage")
                    .icon(crate::props::combo_icon)
                    .selected_text(name(s.three_phase))
                    .show_ui(ui, |ui| {
                        for t in [false, true] {
                            ui.selectable_value(&mut s.three_phase, t, name(t));
                        }
                    });
            });
            crate::props::row(ui, "Own circuit", |ui| {
                ui.checkbox(&mut s.own_circuit, "");
            });
        }
        if let Some(mut kw) = s.gas_kw {
            crate::props::row(ui, "Gas heat input", |ui| {
                if crate::props::fill(
                    ui,
                    egui::DragValue::new(&mut kw)
                        .speed(0.1)
                        .max_decimals(1)
                        .suffix(" kW")
                        .range(0.0..=100.0),
                )
                .changed()
                {
                    s.gas_kw = Some(kw);
                }
            });
        }
        if s != before {
            o.supply = (Some(s) != Supply::usual(o)).then_some(s);
            label = "Object supply";
        }
    }
    label
}

/// The length of an object that is drawn out (a built-in wardrobe, a
/// kitchen island); a new length stretches it, its left end staying.
/// Returns the undo label when it changed.
pub(super) fn length_field(
    ui: &mut egui::Ui,
    model: &Model,
    e: &creabim_core::Element,
    o: &mut objects::Object,
) -> Option<&'static str> {
    let (min, max) = objects::stretch_range(model, e)?;
    let mut now = objects::type_of(model, e)?.size().x;
    let mut changed = false;
    // a kitchen cabinet is drawn out to its width (George 2026-11-23)
    let cabinet = objects::base_type_of(model, e)
        .and_then(|t| t.catalogue.as_deref())
        .is_some_and(|k| k.ends_with("-cabinet"));
    let label = if cabinet { "Width" } else { "Length" };
    crate::props::row(ui, label, |ui| {
        changed = crate::props::fill(ui, crate::units::drag(&mut now).range(min..=max)).changed();
    });
    if !changed {
        return None;
    }
    let ElementKind::Object(s) = objects::stretch(model, e, now, true)?.kind else {
        return None;
    };
    *o = s;
    Some("Object length")
}

/// A catalogue bath or shower (George 2026-12-29): a shower's shape,
/// width and depth, each by 100 mm, and either one's mirror image, its
/// connections on the other side. Returns what it is to become.
pub(super) fn sanitary_fields(
    ui: &mut egui::Ui,
    model: &Model,
    e: &creabim_core::Element,
) -> Option<Sanitary> {
    let was = objects::sanitary_of(model, e)?;
    let mut to = was;
    if was.shower {
        crate::props::row(ui, "Shape", |ui| {
            egui::ComboBox::from_id_salt("sanitary.shape")
                .selected_text(crate::i18n::t(to.shape.label()))
                .icon(crate::props::combo_icon)
                .show_ui(ui, |ui| {
                    for s in ShowerShape::ALL {
                        ui.selectable_value(&mut to.shape, s, crate::i18n::t(s.label()));
                    }
                });
        });
        for (label, id, v) in [
            ("Width", "sanitary.width", &mut to.width),
            ("Depth", "sanitary.depth", &mut to.depth),
        ] {
            crate::props::row(ui, label, |ui| {
                egui::ComboBox::from_id_salt(id)
                    .selected_text(format!("{v} mm"))
                    .icon(crate::props::combo_icon)
                    .show_ui(ui, |ui| {
                        let sizes = was.shape.min_size()..=SHOWER_MAX;
                        for s in sizes.step_by(SHOWER_STEP as usize) {
                            ui.selectable_value(v, s, format!("{s} mm"));
                        }
                    });
            });
        }
    }
    crate::props::row(ui, "Mirrored", |ui| {
        crate::props::switch(ui, &mut to.mirrored, "").on_hover_text(crate::i18n::t(
            "The mirror image: its water and waste connections on the other side",
        ));
    });
    (to != was).then_some(to)
}

/// A wall-hung WC's pre-wall (George 2026-12-29): whether it has one, and
/// its width to each side of the pan, depth and height. Returns what it is
/// to become; the inner none: no pre-wall.
pub(super) fn prewall_fields(
    ui: &mut egui::Ui,
    model: &Model,
    e: &creabim_core::Element,
) -> Option<Option<creabim_core::prewall::PreWall>> {
    use crate::i18n::t;
    use creabim_core::prewall::{self, PreWall, MAX_DEPTH, MAX_HEIGHT, MAX_SIDE, MIN_HEIGHT};
    let (pan, was) = prewall::of(model, e)?;
    if !crate::props::subsection(ui, "object.prewall", "Pre-wall", true) {
        return None;
    }
    let mut on = was.is_some();
    crate::props::row(ui, "Draw it", |ui| {
        crate::props::switch(ui, &mut on, "").on_hover_text(t(
            "Drawn with the WC; switch it off for a WC on a wall drawn by hand",
        ));
    });
    if on != was.is_some() {
        return Some(on.then(PreWall::default));
    }
    let mut p = was?;
    let side = pan.min_side();
    let mut width = p.width();
    let mut fields = |label: &str, tip: &str, v: &mut f64, min: f64, max: f64| {
        crate::props::row(ui, label, |ui| {
            crate::props::fill(ui, crate::units::drag(v).range(min..=max)).on_hover_text(t(tip))
        });
    };
    fields("Width", "", &mut width, 2.0 * side, 2.0 * MAX_SIDE);
    fields(
        "To the left",
        "Left of the pan's axis",
        &mut p.left,
        side,
        MAX_SIDE,
    );
    fields(
        "To the right",
        "Right of the pan's axis",
        &mut p.right,
        side,
        MAX_SIDE,
    );
    fields("Depth", "", &mut p.depth, pan.min_depth(), MAX_DEPTH);
    fields("Height", "", &mut p.height, MIN_HEIGHT, MAX_HEIGHT);
    // a new width grows both ways alike, neither side under the frame's
    let by = width - was?.width();
    if by.abs() > 1e-9 {
        p.left = (p.left + by / 2.0).max(side);
        p.right = (width - p.left).max(side);
        p.left = width - p.right;
    }
    for (label, tip, open) in [
        ("Left end", "Left end boarded", &mut p.open_left),
        ("Right end", "Right end boarded", &mut p.open_right),
        ("Top side", "Top boarded", &mut p.open_top),
    ] {
        crate::props::row(ui, label, |ui| {
            let mut closed = !*open;
            crate::props::switch(ui, &mut closed, "").on_hover_text(format!(
                "{}. {}",
                t(tip),
                t("Off where it ends on another wall or on the ceiling: no boards there")
            ));
            *open = !closed;
        });
    }
    let fit = ui
        .button(t("From wall to wall"))
        .on_hover_text(t("Run the pre-wall to the nearest walls on both sides"));
    if fit.clicked() {
        if let Some(x) = crate::handles::prewall_to_wall(model, e, false) {
            (p.left, p.open_left) = (x, true);
        }
        if let Some(x) = crate::handles::prewall_to_wall(model, e, true) {
            (p.right, p.open_right) = (x, true);
        }
    }
    (Some(p) != was).then_some(Some(p))
}

/// A distribution board's enclosure (George 2026-12-17): the modules its
/// circuits' gear takes, how it is set in the wall, the enclosure it has
/// and the one that takes the gear, given by one click. Returns the undo
/// label when it changed.
pub(super) fn board_fields(
    ui: &mut egui::Ui,
    model: &Model,
    e: &creabim_core::Element,
    o: &mut objects::Object,
) -> Option<&'static str> {
    use crate::i18n::t;
    use creabim_core::boardbox::{self, Mounting};
    if !boardbox::is_board(model, e) {
        return None;
    }
    let fit = boardbox::fit(model, e);
    let mut changed = None;
    if !crate::props::subsection(ui, "object.board", "Board enclosure", true) {
        return None;
    }
    // full width and wrapped: the side panel is narrow, nothing cut
    let wrap = |ui: &mut egui::Ui, s: String| {
        ui.add(egui::Label::new(s).wrap());
    };
    ui.label(egui::RichText::new(t("Gear")).strong());
    for l in &fit.gear {
        wrap(
            ui,
            format!(
                "{}× {} {} ({} mod.)",
                l.count,
                t(l.gear.label()),
                l.rating,
                l.gear.modules() * l.count
            ),
        );
    }
    wrap(ui, format!("{}: {}", t("Modules in all"), fit.modules));
    let mut mounting = fit.mounting;
    crate::props::row(ui, "Mounting", |ui| {
        egui::ComboBox::from_id_salt("board.mounting")
            .width(ui.available_width())
            .selected_text(t(mounting.label()))
            .show_ui(ui, |ui| {
                for m in Mounting::ALL {
                    ui.selectable_value(&mut mounting, m, t(m.label()));
                }
            });
    });
    let describe = |x: &boardbox::Enclosure| {
        let mm = |v: f64| {
            let v = v * 1000.0;
            if (v - v.round()).abs() < 1e-6 {
                format!("{v:.0}")
            } else {
                crate::i18n::num(v, 1)
            }
        };
        let mut s = format!(
            "{} × 12 = {} mod., {} × {} mm",
            x.rows,
            x.modules,
            mm(x.height),
            mm(x.width)
        );
        if let Some((h, w, d)) = x.niche {
            s += &format!(", {} {} × {} × {} mm", t("niche"), mm(h), mm(w), mm(d));
        }
        s
    };
    let red = egui::Color32::from_rgb(200, 60, 40);
    ui.label(egui::RichText::new(t("Enclosure of the board")).strong());
    match fit.fitted {
        Some(x) => {
            wrap(ui, describe(x));
            ui.add(
                egui::Label::new(
                    egui::RichText::new(format!(
                        "{}: Hager volta {}",
                        t("Reference product"),
                        x.code
                    ))
                    .weak(),
                )
                .wrap(),
            );
            if fit.too_small() {
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(format!(
                            "{}: {}",
                            t("Too small, the gear takes modules"),
                            fit.modules
                        ))
                        .color(red),
                    )
                    .wrap(),
                );
            }
        }
        None => {
            ui.add(
                egui::Label::new(
                    egui::RichText::new(t("Not chosen yet: the symbol's general size")).weak(),
                )
                .wrap(),
            );
        }
    }
    let want = boardbox::propose(mounting, fit.modules);
    let new_mounting = mounting != fit.mounting;
    match want {
        Some(x) => {
            let same = fit.fitted.is_some_and(|f| f.code == x.code);
            if !same {
                wrap(ui, format!("{}: {}", t("Proposed"), describe(x)));
            }
            let go = new_mounting
                || (!same
                    && ui
                        .button(t("Use the proposed enclosure"))
                        .on_hover_text(t("The board takes the size of the smallest enclosure that holds its circuits' gear: in plan, in 3D and in the take-off"))
                        .clicked());
            if go {
                if let Some(n) = boardbox::with_enclosure(model, e, x) {
                    *o = n;
                    changed = Some("Board enclosure");
                }
            }
        }
        None => {
            ui.add(
                egui::Label::new(
                    egui::RichText::new(format!(
                        "{} ({} mod.)",
                        t("No enclosure of this kind takes the gear: split the board"),
                        fit.modules
                    ))
                    .color(red),
                )
                .wrap(),
            );
        }
    }
    changed
}

/// A site object's plans (the water meter shaft, a chamber, a meter
/// pillar, a soakaway…): a tick for each plan it is drawn in; by default
/// the site plans and the plumbing foundation plans. Returns the undo
/// label when it changed.
pub(super) fn drawings_field(
    ui: &mut egui::Ui,
    model: &Model,
    e: &creabim_core::Element,
    o: &mut objects::Object,
) -> Option<&'static str> {
    use creabim_geom::siteobjects;
    if !siteobjects::is_site_object(model, e) {
        return None;
    }
    // proposed (heavy) or there already (thin), in its network's colour
    // (George 2026-11-29)
    let mut changed = None;
    crate::props::row(ui, "State", |ui| {
        let name = |x: bool| {
            crate::i18n::t(if x {
                "Existing (thin line)"
            } else {
                "Proposed (heavy line)"
            })
        };
        ui.spacing_mut().combo_width = ui.available_width();
        egui::ComboBox::from_id_salt("site_object_state")
            .icon(crate::props::combo_icon)
            .selected_text(name(o.existing))
            .show_ui(ui, |ui| {
                for x in [false, true] {
                    if ui.selectable_label(o.existing == x, name(x)).clicked() && o.existing != x {
                        o.existing = x;
                        changed = Some("Object state");
                    }
                }
            });
    });
    let now_net = siteobjects::network(model, e);
    crate::props::row(ui, "Network", |ui| {
        ui.spacing_mut().combo_width = ui.available_width();
        egui::ComboBox::from_id_salt("site_object_net")
            .icon(crate::props::combo_icon)
            .selected_text(now_net.map_or(String::new(), |k| crate::i18n::t(k.label()).to_string()))
            .show_ui(ui, |ui| {
                for k in creabim_core::utility::NetKind::ALL {
                    if ui
                        .selectable_label(now_net == Some(k), crate::i18n::t(k.label()))
                        .clicked()
                        && now_net != Some(k)
                    {
                        o.net = Some(k);
                        changed = Some("Object network");
                    }
                }
            });
    });
    let views = siteobjects::plan_views(model);
    let now = siteobjects::drawings_of(model, e);
    ui.add_space(4.0);
    ui.label(egui::RichText::new(crate::i18n::t("Shown in drawings")).strong())
        .on_hover_text(crate::i18n::t(
            "The plans this object is drawn in. By default the site plans and the plumbing foundation plans.",
        ));
    for (id, name) in &views {
        let mut on = now.contains(id);
        if ui.checkbox(&mut on, name.as_str()).changed() {
            let mut list = now.clone();
            if on {
                list.push(*id);
            } else {
                list.retain(|v| v != id);
            }
            o.drawings = Some(list);
            changed = Some("Object drawings");
        }
    }
    if o.drawings.is_some()
        && ui
            .small_button(crate::i18n::t("As by default"))
            .on_hover_text(crate::i18n::t(
                "The site plans and the plumbing foundation plans, also those added later",
            ))
            .clicked()
    {
        o.drawings = None;
        changed = Some("Object drawings");
    }
    changed
}

/// A placed object's own fields; `hung` when its type hangs from the
/// ceiling. Returns the undo label, or "".
pub(super) fn object_fields(
    ui: &mut egui::Ui,
    o: &mut objects::Object,
    hung: bool,
) -> &'static str {
    let mut label = "";
    let height = if hung {
        "Below the ceiling"
    } else {
        "Above its level"
    };
    crate::props::row(ui, height, |ui| {
        if crate::props::fill(ui, crate::units::drag(&mut o.offset).range(-10.0..=100.0)).changed()
        {
            label = "Object height";
        }
    });
    crate::props::row(ui, "Rotation", |ui| {
        if ui
            .add(
                egui::DragValue::new(&mut o.rotation)
                    .speed(1.0)
                    .suffix("°")
                    .range(-360.0..=720.0),
            )
            .changed()
        {
            o.rotation = o.rotation.rem_euclid(360.0);
            label = "Turn object";
        }
        if ui
            .small_button("↺ 90°")
            .on_hover_text(crate::i18n::t(
                "A quarter turn anticlockwise about its back edge",
            ))
            .clicked()
        {
            o.rotation = (o.rotation + 90.0).rem_euclid(360.0);
            label = "Turn object";
        }
    });
    label
}

impl CreaBimApp {
    /// The user's own catalogue, read when first wanted.
    fn user_catalogue(&mut self) -> &[CatalogueObject] {
        if self.catalogue.user.is_none() {
            self.catalogue.user = Some(user_dir().map(|d| load_dir(&d)).unwrap_or_default());
        }
        self.catalogue.user.as_deref().unwrap_or(&[])
    }

    /// Show object `c`, just added to the element library, in the
    /// catalogue (with the library's own) till the next start reads it.
    pub(super) fn library_object_added(&mut self, c: CatalogueObject) {
        self.catalogue.thumbs.remove(&c.key);
        self.catalogue.shown = Default::default();
        match self.catalogue.added.iter_mut().find(|a| a.key == c.key) {
            Some(a) => *a = c,
            None => self.catalogue.added.push(c),
        }
    }

    /// Open the catalogue at `category` (all of it with none).
    pub(super) fn open_catalogue_at(&mut self, category: Option<ObjectCategory>) {
        self.catalogue.open = true;
        self.catalogue.category = category;
    }

    /// Run a catalogue action. False when the action isn't one.
    pub(super) fn objects_action(&mut self, head: &str, _arg: &str) -> bool {
        match head {
            "catalogue" => self.catalogue.open = true,
            "catalogue.entourage" => {
                self.catalogue.open = true;
                self.catalogue.category = Some(ObjectCategory::Entourage);
            }
            "catalogue.import" => self.run_catalogue(CatAsk::Import),
            "catalogue.save" => self.run_catalogue(CatAsk::SaveSelection),
            _ => return false,
        }
        true
    }

    /// Properties of an object's type, under the object's own.
    pub(super) fn object_type_section(&mut self, ui: &mut egui::Ui, id: ElementId) {
        let model = self.doc.model();
        let Some((t, _)) = model
            .get(id)
            .and_then(|e| creabim_core::types::type_of(model, e))
        else {
            return;
        };
        let ElementKind::ElementType(ty) = &t.kind else {
            return;
        };
        let (tid, tname) = (t.id, t.name.clone());
        let mut ty = ty.clone();
        let creabim_core::TypeParams::Object(o) = &mut ty.params else {
            return;
        };
        ui.separator();
        ui.label(egui::RichText::new(crate::i18n::tr(&format!("Its type, {tname}"))).strong());
        let label = type_fields(ui, model, o);
        if ui
            .small_button(crate::i18n::t("Save to catalogue"))
            .on_hover_text(crate::i18n::t(
                "Keep this object in your own catalogue, for every project",
            ))
            .clicked()
        {
            self.catalogue.save_name = tname.clone();
            self.run_catalogue(CatAsk::SaveSelection);
        }
        if !label.is_empty() {
            self.run_types(typesui::TypeAsk::Edit(tid, label, ty));
        }
    }

    /// The Catalogue window, when open.
    pub(super) fn catalogue_window(&mut self, ctx: &egui::Context) {
        if !self.catalogue.open {
            return;
        }
        // pictures of the starters, the user's own and the project's types,
        // listed again only when they change: with the window open every
        // move of the mouse copied them all (George 2026-12-30)
        self.user_catalogue();
        if self.catalogue.shown.is_empty() {
            let mut shown: Vec<Shown> = creabim_core::catalogue::starters()
                .into_iter()
                .map(|c| listed(c, None, false))
                .collect();
            for a in &self.catalogue.added {
                match shown.iter_mut().find(|s| s.0.key == a.key) {
                    Some(s) => s.0 = a.clone(),
                    None => shown.push(listed(a.clone(), None, false)),
                }
            }
            let user = self.catalogue.user.iter().flatten().cloned();
            shown.extend(user.map(|c| listed(c, None, true)));
            self.catalogue.shown = std::rc::Rc::new(shown);
        }
        let shown = self.catalogue.shown.clone();
        let model = self.doc.model();
        let project = self.memo.get("catalogue_project", model, (), || {
            creabim_core::types::types(model)
                .into_iter()
                .filter(|(_, _, t)| matches!(t.params, creabim_core::TypeParams::Object(_)))
                .filter_map(|(id, name, _)| {
                    // its picture goes by what it looks like, so an edit
                    // elsewhere draws none again
                    let mut c = objects::from_type(model, id, &format!("project/{}", id.0))?;
                    let picture = format!("{}@{:x}", c.key, looks_of(&c));
                    c.name = name.to_string();
                    Some((c, Some(id), false, picture))
                })
                .collect::<Vec<Shown>>()
        });
        // Midea M thermal Arctic split as one block (George 2026-11-25):
        // two tiles whose type follows the heat loss (or the heat source
        // window), each with the range to pick another from
        // (the heat loss it goes by worked out once a change)
        let by = format!(
            "{:?} {:?} {:?}",
            self.midea_out,
            self.heat_source.as_ref().map(|c| (c.kind, c.size, c.input)),
            self.heat_opts(),
        );
        let (midea_kw, midea_auto) = match self.midea_out {
            Some(_) => self.midea_size(),
            None => {
                let mut memo = std::mem::take(&mut self.memo);
                let size = memo.get("catalogue_midea", self.doc.model(), by, || {
                    self.midea_size()
                });
                self.memo = memo;
                *size
            }
        };
        let midea_kind = self.midea_indoor(midea_kw);
        let (mut pick_out, mut pick_in) = (self.midea_out, self.midea_in);
        let midea: Vec<Shown> = [
            heat::unit(HeatKind::HpOutdoorMidea, midea_kw),
            heat::unit(midea_kind, midea_kw),
        ]
        .into_iter()
        .map(|c| listed(c, None, false))
        .collect();
        // the pictures not drawn yet, a few a frame: the window opens at
        // once and fills
        let from = std::time::Instant::now();
        for (c, _, _, picture) in shown.iter().chain(project.iter()).chain(&midea) {
            if self.catalogue.thumbs.contains_key(picture) {
                continue;
            }
            if from.elapsed().as_millis() > THUMBS_MS {
                ctx.request_repaint();
                break;
            }
            let t = ctx.load_texture(
                picture.clone(),
                thumbnail(c, THUMB),
                egui::TextureOptions::LINEAR,
            );
            self.catalogue.thumbs.insert(picture.clone(), t);
        }
        // those of types gone or changed are let go
        self.catalogue
            .thumbs
            .retain(|k, _| !k.starts_with("project/") || project.iter().any(|p| p.3 == *k));
        let selected = self.selection.all();
        let mut open = true;
        let mut asks = vec![];
        let area = self.mat.area.unwrap_or_else(|| ctx.content_rect());
        let current = self.plan.objects.current.as_ref().map(|c| c.key.clone());
        // over the other pane than the one things are placed in, so the
        // plan (or the 3D view) stays clear to click in; with one view
        // shown, against its right edge
        let other = if self.last_in_2d {
            self.rect_3d
        } else {
            self.rect_2d
        };
        let thumb = THUMB as f32 + 26.0;
        let (width, pos) = match other {
            Some(r) if r.width() > 3.0 * thumb => {
                let w = (r.width() - 24.0).min(5.0 * thumb);
                (w, egui::pos2(r.max.x - w - 12.0, r.min.y + 12.0))
            }
            _ => {
                let w = 3.0 * thumb + 24.0;
                (w, egui::pos2(area.max.x - w - 16.0, area.min.y + 64.0))
            }
        };
        crate::app::shell::window(crate::i18n::tr("Catalogue"))
            .open(&mut open)
            .default_pos(pos)
            .constrain_to(area)
            .default_size(crate::app::shell::at_least([width, (area.height() - 90.0).clamp(360.0, 640.0)]))
            .collapsible(false)
            .show(ctx, |ui| {
                let cat = &mut self.catalogue;
                ui.horizontal_wrapped(|ui| {
                    ui.selectable_value(&mut cat.category, None, crate::i18n::tw("All"));
                    for c in ObjectCategory::ALL {
                        ui.selectable_value(&mut cat.category, Some(c), crate::i18n::tw(c.label()));
                    }
                });
                ui.add(
                    egui::TextEdit::singleline(&mut cat.filter).vertical_align(egui::Align::Center)
                        .hint_text(crate::i18n::t("Search"))
                        .desired_width(220.0),
                );
                ui.separator();
                let filter = cat.filter.to_lowercase();
                let wanted = |c: &CatalogueObject| {
                    cat.category.is_none_or(|k| k.includes(c.object.category))
                        && (filter.is_empty()
                            || c.name.to_lowercase().contains(&filter)
                            || crate::i18n::tr(&c.name).to_lowercase().contains(&filter)
                            || c.description.to_lowercase().contains(&filter))
                };
                let tile = |ui: &mut egui::Ui,
                            (c, own, user, picture): &Shown,
                            asks: &mut Vec<CatAsk>| {
                    let (own, user) = (*own, *user);
                    let tex = cat.thumbs.get(picture);
                    let picked = current.as_deref() == Some(c.key.as_str());
                    ui.vertical(|ui| {
                        ui.set_width(THUMB as f32 + 16.0);
                        let r = match tex {
                            Some(t) => ui.add(
                                egui::Button::image(
                                    egui::Image::new(t)
                                        .fit_to_exact_size(Vec2::splat(THUMB as f32)),
                                )
                                .selected(picked),
                            ),
                            None => ui.add(egui::Button::new(crate::i18n::tr(&c.name)).selected(picked)),
                        };
                        // its words are put together only when shown
                        let r = r.on_hover_ui(|ui| {
                            let s = c.object.size();
                            ui.label(crate::i18n::tr(&format!(
                                "{}\n{} × {} × {}\n{} {}\n{}",
                                crate::i18n::tr(&c.name),
                                crate::units::len(s.x),
                                crate::units::len(s.y),
                                crate::units::len(s.z),
                                c.object.ifc.class,
                                c.object.ifc.predefined,
                                if c.description.is_empty() {
                                    crate::i18n::tr("Click to place it")
                                } else {
                                    crate::i18n::tr(&c.description)
                                }
                            )));
                        });
                        if r.clicked() {
                            asks.push(CatAsk::Place(Box::new(c.clone()), own));
                        }
                        if user {
                            r.context_menu(|ui| {
                                if ui.button(crate::i18n::t("Delete from the catalogue")).clicked() {
                                    asks.push(CatAsk::Delete(c.key.clone()));
                                    ui.close();
                                }
                            });
                        }
                        ui.add(egui::Label::new(egui::RichText::new(crate::i18n::tr(&c.name)).size(11.5)).wrap());
                    });
                };
                let bottom = 118.0;
                egui::ScrollArea::vertical()
                    .id_salt("catalogue_items")
                    .max_height((ui.available_height() - bottom).max(160.0))
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        // the element library's own objects apart from the built-in ones
                        let lib = |r: &&Shown| {
                            r.0.key.starts_with(creabim_services::extlib::OBJECT_PREFIX)
                        };
                        for (heading, rows) in [
                            (
                                "Starters",
                                shown.iter().filter(|r| !r.2 && !lib(r)).collect::<Vec<_>>(),
                            ),
                            ("From the library", shown.iter().filter(|r| !r.2 && lib(r)).collect()),
                            ("Yours", shown.iter().filter(|r| r.2).collect()),
                            ("In this project", project.iter().collect()),
                        ] {
                            let rows: Vec<_> = rows.into_iter().filter(|r| wanted(&r.0)).collect();
                            if rows.is_empty() {
                                if heading == "Yours" && cat.category.is_none() && filter.is_empty()
                                {
                                    ui.label(
                                        egui::RichText::new(
                                            crate::i18n::t("YOURS: nothing yet. Import one from Blender, FreeCAD or glTF, or save a selection."),
                                        )
                                        .size(10.5)
                                        .color(ui.visuals().weak_text_color()),
                                    );
                                }
                                continue;
                            }
                            ui.label(
                                egui::RichText::new(crate::i18n::tr(heading).to_uppercase())
                                    .size(10.5)
                                    .strong()
                                    .color(ui.visuals().weak_text_color()),
                            );
                            // rows of as many pictures as fit across
                            let per = ((ui.available_width() / (THUMB as f32 + 26.0)) as usize).max(1);
                            for chunk in rows.chunks(per) {
                                ui.horizontal_top(|ui| {
                                    for one in chunk {
                                        tile(ui, one, &mut asks);
                                    }
                                });
                            }
                            ui.add_space(6.0);
                        }
                        if midea.iter().any(|r| wanted(&r.0)) {
                            ui.label(
                                egui::RichText::new("MIDEA M THERMAL ARCTIC SPLIT 4–16 KW")
                                    .size(10.5)
                                    .strong()
                                    .color(ui.visuals().weak_text_color()),
                            );
                            let t = crate::i18n::t;
                            ui.horizontal_top(|ui| {
                                ui.vertical(|ui| {
                                    ui.weak(t("1. Outdoor unit"));
                                    tile(ui, &midea[0], &mut asks);
                                    let auto = format!(
                                        "{} ({midea_kw} kW)",
                                        t(if midea_auto { "By the heat loss" } else { "Not sized yet" })
                                    );
                                    egui::ComboBox::from_id_salt("catalogue.midea.out")
                                        .width(THUMB as f32 + 10.0)
                                        .selected_text(match pick_out {
                                            Some(k) => format!("{k} kW"),
                                            None => auto.clone(),
                                        })
                                        .show_ui(ui, |ui| {
                                            ui.selectable_value(&mut pick_out, None, auto);
                                            for k in HeatKind::HpOutdoorMidea.sizes() {
                                                let a = creabim_core::catalogue::midea::arctic(*k);
                                                ui.selectable_value(
                                                    &mut pick_out,
                                                    Some(*k),
                                                    format!("{k} kW · {}", a.outdoor),
                                                );
                                            }
                                        });
                                });
                                ui.add_space(12.0);
                                ui.vertical(|ui| {
                                    ui.weak(t("2. Indoor unit"));
                                    tile(ui, &midea[1], &mut asks);
                                    let label = |k: HeatKind| match k {
                                        HeatKind::HpIndoorMideaTank190 => t("with a 190 l DHW tank"),
                                        HeatKind::HpIndoorMideaTank240 => t("with a 240 l DHW tank"),
                                        _ => t("hydronic box, no tank"),
                                    };
                                    egui::ComboBox::from_id_salt("catalogue.midea.in")
                                        .width(THUMB as f32 + 10.0)
                                        .selected_text(label(midea_kind))
                                        .show_ui(ui, |ui| {
                                            for k in [
                                                HeatKind::HpIndoorMidea,
                                                HeatKind::HpIndoorMideaTank190,
                                                HeatKind::HpIndoorMideaTank240,
                                            ] {
                                                let fits = k != HeatKind::HpIndoorMideaTank190
                                                    || midea_kw <= 10;
                                                if ui
                                                    .add_enabled(
                                                        fits,
                                                        egui::Button::selectable(
                                                            midea_kind == k,
                                                            label(k),
                                                        ),
                                                    )
                                                    .on_disabled_hover_text(t("Goes with 4–10 kW only"))
                                                    .clicked()
                                                {
                                                    pick_in = Some(k);
                                                }
                                            }
                                        });
                                });
                            });
                            ui.add_space(6.0);
                        }
                    });
                ui.separator();
                crate::props::flow(ui, |ui| {
                    if ui
                        .button(crate::i18n::t("Import from Blender, FreeCAD or glTF…"))
                        .on_hover_text(crate::i18n::t("A .blend, .FCStd, .gltf or .glb file becomes one object of your catalogue, each mesh a part in its material"))
                        .clicked()
                    {
                        asks.push(CatAsk::Import);
                    }
                    if ui
                        .small_button(crate::i18n::t("Open folder"))
                        .on_hover_text(crate::i18n::t("Where your catalogue is kept: one .json file per object"))
                        .clicked()
                    {
                        asks.push(CatAsk::Reveal);
                    }
                });
                crate::props::flow(ui, |ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut cat.save_name).vertical_align(egui::Align::Center)
                            .hint_text(crate::i18n::t("Name"))
                            .desired_width(200.0),
                    );
                    let r = ui.add_enabled(
                        !selected.is_empty(),
                        egui::Button::new(crate::i18n::t("Save selection to catalogue")),
                    );
                    if r.on_hover_text(crate::i18n::t("An object's type, or masses and other elements as one new object, kept for every project"))
                        .on_disabled_hover_text(crate::i18n::t("Select an object, masses or other elements first"))
                        .clicked()
                    {
                        asks.push(CatAsk::SaveSelection);
                    }
                });
                ui.label(
                    egui::RichText::new(
                        crate::i18n::t("Click an object, then click in a plan or the 3D view to place it. Space turns it."),
                    )
                    .weak(),
                );
            });
        self.catalogue.open = open;
        self.midea_out = pick_out;
        self.midea_in = pick_in;
        for a in asks {
            self.run_catalogue(a);
        }
    }

    fn run_catalogue(&mut self, ask: CatAsk) {
        match ask {
            CatAsk::Place(c, own) => {
                // a heat pump takes the size the heat loss asks for
                let c = Box::new(self.sized_heat_unit(*c));
                self.status = format!(
                    "{}: click in a plan or the 3D view to place it. Space turns it; Esc ends.",
                    c.name
                );
                self.plan.objects.current = Some(*c);
                self.plan.objects.offset = None;
                self.plan.objects.project_type = own;
                self.plan.cancel();
                self.plan.tool = Tool::Object;
            }
            CatAsk::Import => {
                let Some(path) = crate::files::file_dialog()
                    .set_title(crate::i18n::tr("Import an object"))
                    .add_filter(
                        "Objects (Blender, FreeCAD, glTF)",
                        &["blend", "FCStd", "fcstd", "gltf", "glb"],
                    )
                    .pick_file()
                else {
                    return;
                };
                self.import_object(&path);
            }
            CatAsk::SaveSelection => {
                let Some(dir) = user_dir() else {
                    self.status = "There is no settings folder to keep the catalogue in.".into();
                    return;
                };
                let ids = self.selection.all();
                let model = self.doc.model();
                let name = match self.catalogue.save_name.trim() {
                    "" => ids
                        .first()
                        .and_then(|i| model.get(*i))
                        .and_then(|e| match &e.kind {
                            ElementKind::Object(_) => {
                                creabim_core::types::type_of(model, e).map(|t| t.0.name.clone())
                            }
                            _ => Some(e.name.clone()),
                        })
                        .unwrap_or_else(|| "Object".into()),
                    n => n.to_string(),
                };
                let key = free_key(&dir, &name);
                let Some(c) = from_selection(model, &ids, &name, &key) else {
                    self.status = "Nothing in the selection has a shape to keep.".into();
                    return;
                };
                match save_to(&dir, &c) {
                    Ok(_) => {
                        self.status = format!("Saved {} to your catalogue.", c.name);
                        self.catalogue.user = None;
                        self.catalogue.shown = Default::default();
                        self.catalogue.open = true;
                        self.catalogue.save_name.clear();
                    }
                    Err(e) => self.status = format!("Couldn't save it: {e}"),
                }
            }
            CatAsk::Delete(key) => {
                if let Some(dir) = user_dir() {
                    match delete_from(&dir, &key) {
                        Ok(()) => {
                            self.status =
                                "Deleted from your catalogue. Objects placed from it stay.".into()
                        }
                        Err(e) => self.status = format!("Couldn't delete it: {e}"),
                    }
                }
                self.catalogue.user = None;
                self.catalogue.shown = Default::default();
                self.catalogue.thumbs.remove(&key);
            }
            CatAsk::Reveal => {
                if let Some(dir) = user_dir() {
                    let _ = std::fs::create_dir_all(&dir);
                    self.status = format!("Your catalogue is in {}", dir.display());
                }
            }
        }
    }

    /// Read a file as a new object of the user's catalogue.
    pub(super) fn import_object(&mut self, path: &Path) {
        let Some(dir) = user_dir() else {
            self.status = "There is no settings folder to keep the catalogue in.".into();
            return;
        };
        let stem = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("object")
            .to_string();
        let key = free_key(&dir, &stem);
        match creabim_exchange::catalogue::read_file(path, &key) {
            Ok(c) => match save_to(&dir, &c) {
                Ok(_) => {
                    let s = c.object.size();
                    self.status = format!(
                        "Added {} to your catalogue: {} parts, {} × {} × {}, as {}. Click it to place it; set its category and IFC class in Properties once placed.",
                        c.name,
                        c.object.parts.len(),
                        crate::units::len(s.x),
                        crate::units::len(s.y),
                        crate::units::len(s.z),
                        c.object.ifc.class
                    );
                    self.catalogue.user = None;
                    self.catalogue.shown = Default::default();
                    self.catalogue.open = true;
                    self.catalogue.category = None;
                }
                Err(e) => self.status = format!("Couldn't save it: {e}"),
            },
            Err(e) => self.status = format!("Couldn't read it: {e}"),
        }
    }
}

/// A fixture's connectors, read only: the systems that join it, their
/// sizes and heights, so pipes can be drawn to them.
pub(super) fn connector_rows(
    ui: &mut egui::Ui,
    model: &creabim_core::Model,
    e: &creabim_core::Element,
) {
    let conns = creabim_core::fixture::connectors(model, e);
    if conns.is_empty() {
        return;
    }
    crate::props::section(ui, "Connectors");
    for c in conns {
        let what = format!("{} – {}", c.kind.code(), crate::i18n::tr(c.kind.name()));
        crate::props::row(ui, &what, |ui| {
            ui.label(crate::i18n::tr(&format!(
                "DN {:.0}, {} {}",
                c.dn,
                crate::i18n::tr("Height").to_lowercase(),
                crate::units::len(c.at.z)
            )));
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("creabim-cat-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn the_users_catalogue_keeps_objects_as_files() {
        let dir = scratch("keep");
        let sofa = creabim_core::catalogue::starter("starter/sofa-3").unwrap();
        let key = free_key(&dir, "My sofa!");
        assert_eq!(key, "user/my-sofa");
        let mut mine = sofa.clone();
        mine.key = key.clone();
        mine.name = "My sofa".into();
        save_to(&dir, &mine).unwrap();
        assert_eq!(free_key(&dir, "my sofa"), "user/my-sofa-2");
        let back = load_dir(&dir);
        assert_eq!(back.len(), 1);
        assert_eq!(back[0].key, key);
        assert_eq!(back[0].object.catalogue.as_deref(), Some(key.as_str()));
        assert_eq!(back[0].object.parts.len(), sofa.object.parts.len());
        delete_from(&dir, &key).unwrap();
        assert!(load_dir(&dir).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn thumbnails_show_the_object() {
        let c = creabim_core::catalogue::starter("starter/bathtub").unwrap();
        let img = thumbnail(&c, 48);
        assert_eq!(img.size, [48, 48]);
        let solid = img.pixels.iter().filter(|p| p.a() > 200).count();
        assert!(solid > 48 * 48 / 8, "{solid}");
        // and leaves the background clear
        assert_eq!(img.pixels[0].a(), 0);
    }

    #[test]
    fn a_selection_becomes_a_catalogue_object() {
        let model = creabim_core::sample::furnished_house();
        let obj = model
            .iter()
            .find(|e| matches!(e.kind, ElementKind::Object(_)))
            .unwrap();
        let c = from_selection(&model, &[obj.id], "Mine", "user/mine").unwrap();
        assert_eq!(c.name, "Mine");
        assert_eq!(c.object.catalogue.as_deref(), Some("user/mine"));
        assert!(!c.object.parts.is_empty());
        // a wall, as its shape
        let wall = model
            .iter()
            .find(|e| matches!(e.kind, ElementKind::Wall(_)))
            .unwrap();
        let w = from_selection(&model, &[wall.id], "Partition", "user/p").unwrap();
        let (lo, hi) = w.object.bounds();
        assert!(lo.z.abs() < 1e-6 && hi.y.abs() < 1e-6, "{lo} {hi}");
        assert!(w.materials.iter().all(|m| m.is_some()));
    }
}
