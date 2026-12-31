//! The Fill tool's top bar (Výplň, George 2026-12-18): the material the
//! next fill is hatched as (the project's materials by kind, or the
//! library's, added when picked), its hatch, background and outline on or
//! off, the outline's line type and pen, and the area and perimeter it
//! writes. A fill drawn is edited the same way in its Properties.

use super::*;
use crate::ui_model::Item;
use creabim_core::{FillBack, LinePen, LineType};
use serde_json::{json, Value};

impl CreaBimApp {
    /// The Fill tool's controls in the top bar.
    pub(super) fn fill_options(&self) -> Vec<Value> {
        let f = &self.plan.details.fill;
        let seg = |items: Vec<Value>| json!({"kind": "seg", "items": items});
        let opt = |id: String, label: &str, on: bool, hint: &str| json!({"id": id, "label": label, "on": on, "hint": hint});
        let toggle = |id: &str, label: &str, on: bool, icon: &str, hint: &str| json!({"kind": "toggle", "id": id, "label": label, "on": on, "icon": icon, "hint": hint});
        let name = f
            .material
            .and_then(|m| self.doc.model().get(m))
            .map_or("None (solid)".to_string(), |e| e.name.clone());
        let mut out = vec![
            json!({
                "kind": "menu", "key": "fill.material", "label": "Material",
                "value": crate::i18n::tr(&name),
                "hint": "The material the fill is hatched as: its hatch and its colour, from the project's materials or the library's",
            }),
            toggle(
                "fill.hatch",
                "Hatch",
                f.hatch,
                "fill-hatch",
                "The material's hatch drawn in the fill (off: only its background, outline and texts)",
            ),
            seg(FillBack::ALL
                .iter()
                .enumerate()
                .map(|(i, b)| {
                    opt(
                        format!("fill.back:{i}"),
                        b.label(),
                        f.back.same(*b),
                        "What is under the hatch: nothing (what is drawn under the fill shows through), white paper, or the material's colour",
                    )
                })
                .collect()),
            toggle(
                "fill.outline",
                "Outline",
                f.outline,
                "square-dashed",
                "The fill's edge drawn as a line, in the line type and pen beside",
            ),
        ];
        if f.outline {
            out.push(seg(LineType::ALL
                .iter()
                .enumerate()
                .map(|(i, k)| {
                    opt(
                        format!("fill.type:{i}"),
                        k.label(),
                        f.line.kind == *k,
                        "The outline's line type",
                    )
                })
                .collect()));
            out.push(seg(LinePen::ALL
                .iter()
                .enumerate()
                .map(|(i, p)| {
                    opt(
                        format!("fill.pen:{i}"),
                        &format!("{:.2}", p.mm()).replace('.', ","),
                        f.line.pen == *p,
                        "The outline's pen: its width on paper, mm",
                    )
                })
                .collect()));
        }
        out.push(toggle(
            "fill.area",
            "Area",
            f.area.show,
            "scan",
            "Write the fill's area in it (P = … m²), kept up to date; drag it by its grip",
        ));
        out.push(toggle(
            "fill.perim",
            "Perimeter",
            f.perimeter.show,
            "ruler",
            "Write the fill's perimeter in it (O = … m), kept up to date; drag it by its grip",
        ));
        if f.area.show || f.perimeter.show {
            out.push(toggle(
                "fill.textback",
                "Text background",
                f.area.back && f.perimeter.back,
                "text-tool",
                "The area and perimeter on a patch of paper, covering the hatch under them",
            ));
        }
        out
    }

    /// The Fill tool's material menu: none, the project's materials by
    /// kind, then the library's it has not got yet.
    pub(super) fn fill_material_items(&self) -> Vec<Item> {
        let current = self.plan.details.fill.material;
        let mut materials: Vec<(ElementId, String, String)> =
            creabim_core::library::materials(self.doc.model())
                .into_iter()
                .map(|(id, n, m)| (id, n.to_string(), m.category.clone()))
                .collect();
        materials.sort_by(|a, b| (&a.2, &a.1).cmp(&(&b.2, &b.1)));
        let mut out = vec![Item::new("fill.mat:none", "None (solid)").checked(current.is_none())];
        let mut groups: Vec<(String, Vec<Item>)> = vec![];
        for (id, n, cat) in &materials {
            let item = Item::new(format!("fill.mat:{}", id.ifc_guid()), n.as_str())
                .checked(current == Some(*id));
            match groups.last_mut() {
                Some((c, items)) if c == cat => items.push(item),
                _ => groups.push((cat.clone(), vec![item])),
            }
        }
        for (cat, items) in groups {
            let title = if cat.is_empty() {
                "Other".to_string()
            } else {
                cat
            };
            out.push(Item::sub(title, items));
        }
        let shelf: Vec<Item> = creabim_core::library::LIBRARY
            .iter()
            .enumerate()
            .filter(|(_, e)| !materials.iter().any(|m| m.1 == e.name))
            .map(|(i, e)| Item::new(format!("fill.lib:{i}"), e.name))
            .collect();
        if !shelf.is_empty() {
            out.push(Item::Separator);
            out.push(Item::sub("From the library", shelf));
        }
        out
    }

    /// The Fill tool's top bar actions; false for any other.
    pub(super) fn fill_action(&mut self, head: &str, arg: &str) -> bool {
        let index: Option<usize> = arg.parse().ok();
        let f = &mut self.plan.details.fill;
        match head {
            "fill.mat" => {
                f.material = if arg == "none" {
                    None
                } else {
                    ElementId::from_ifc_guid(arg)
                };
            }
            "fill.lib" => {
                if let Some(entry) = index.and_then(|i| creabim_core::library::LIBRARY.get(i)) {
                    let e = entry.element();
                    let id = e.id;
                    let r = self
                        .doc
                        .commit(Transaction::new("Material from the library").insert(e));
                    if r.is_ok() {
                        self.plan.details.fill.material = Some(id);
                    }
                    self.report(r, format!("{} added from the library.", entry.name));
                }
            }
            "fill.hatch" => f.hatch = !f.hatch,
            "fill.back" => {
                if let Some(b) = index.and_then(|i| FillBack::ALL.get(i)) {
                    f.back = *b;
                }
            }
            "fill.outline" => f.outline = !f.outline,
            "fill.type" => {
                if let Some(k) = index.and_then(|i| LineType::ALL.get(i)) {
                    f.line.kind = *k;
                }
            }
            "fill.pen" => {
                if let Some(p) = index.and_then(|i| LinePen::ALL.get(i)) {
                    f.line.pen = *p;
                }
            }
            "fill.area" => f.area.show = !f.area.show,
            "fill.perim" => f.perimeter.show = !f.perimeter.show,
            "fill.textback" => {
                let on = !(f.area.back && f.perimeter.back);
                f.area.back = on;
                f.perimeter.back = on;
            }
            _ => return false,
        }
        true
    }
}
