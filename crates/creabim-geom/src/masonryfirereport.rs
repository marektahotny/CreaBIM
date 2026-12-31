//! The protocol of the masonry walls' fire resistance worked out by the
//! tables of STN EN 1996-1-2 annex B (Slovak tables N.B of the
//! corrigendum AC, made the Slovak values by the national annex NA.2.8),
//! as a PDF for the fire inspector (George 2026-12-12): what the
//! calculation rests on, each wall build-up with its masonry unit's data,
//! its faces, the table rows it falls in and the result.

use crate::roofreport::Doc;
use creabim_core::masonryfire::{self, Assessment};
use creabim_core::{ElementId, ElementKind, Model};

/// A wall build-up as the walls of the model use it, bearing or not.
pub struct Item {
    pub assembly: ElementId,
    pub name: String,
    /// What the build-up states itself (a maker's test, the designer's
    /// value): it counts over the calculation.
    pub stated: String,
    pub walls: usize,
    /// The tallest of its walls, m.
    pub height: f64,
    pub result: Assessment,
}

/// Every masonry wall build-up of the model, once for its load-bearing
/// walls and once for the rest; worked out for the tallest wall.
pub fn items(model: &Model) -> Vec<Item> {
    let rules = creabim_core::masonry::rules(model);
    let mut groups: Vec<(ElementId, bool, usize, f64)> = vec![];
    for e in model.iter() {
        let ElementKind::Wall(w) = &e.kind else {
            continue;
        };
        let Some(a) = w.assembly else { continue };
        let bearing = creabim_core::masonry::is_bearing(model, w, &rules);
        let h = creabim_core::walls::constrained_height(model, w).unwrap_or(w.height);
        match groups.iter_mut().find(|g| g.0 == a && g.1 == bearing) {
            Some(g) => {
                g.2 += 1;
                g.3 = g.3.max(h);
            }
            None => groups.push((a, bearing, 1, h)),
        }
    }
    let mut out = vec![];
    for (id, bearing, walls, height) in groups {
        let Some(e) = model.get(id) else { continue };
        let ElementKind::Assembly(a) = &e.kind else {
            continue;
        };
        let Some(result) = masonryfire::assess(model, a, bearing, Some(height)) else {
            continue;
        };
        let stated = if crate::firegrade::stated(a).is_some() {
            if a.fire_resistance.trim().is_empty() {
                a.description.clone()
            } else {
                a.fire_resistance.clone()
            }
        } else {
            String::new()
        };
        out.push(Item {
            assembly: id,
            name: e.name.clone(),
            stated,
            walls,
            height,
            result,
        });
    }
    out.sort_by(|a, b| {
        a.name
            .cmp(&b.name)
            .then(b.result.bearing.cmp(&a.result.bearing))
    });
    out
}

/// A label and its value; a long value as a wrapped paragraph.
fn pair(d: &mut Doc, label: &str, value: &str) {
    if value.chars().count() > 60 {
        d.para(&format!("{label} {value}"), 2.6);
    } else {
        d.pair(label, value);
    }
}

fn dec(v: f64, places: usize) -> String {
    format!("{v:.places$}").replace('.', ",")
}

pub fn pdf(model: &Model, project: &str) -> Vec<u8> {
    pdf_with(model, project, crate::font::setup())
}

pub fn pdf_with(model: &Model, project: &str, setup: crate::font::TextSetup) -> Vec<u8> {
    let head = if project.trim().is_empty() {
        "Požiarna odolnosť murovaných stien – výpočet podľa STN EN 1996-1-2".to_string()
    } else {
        format!(
            "Požiarna odolnosť murovaných stien – výpočet podľa STN EN 1996-1-2  ·  {}",
            project.trim()
        )
    };
    let mut d = Doc::new(head, setup);
    d.heading("1. Podklady");
    for line in [
        "• Vyhláška MV SR č. 94/2004 Z. z. § 8 ods. 1 písm. b): požiarna odolnosť stavebnej konštrukcie sa určuje výpočtom podľa technickej normy (pozn. 8: STN EN 1996-1-2 pre murované konštrukcie); § 12 ods. 7: pridané výrobky sú povrchovou úpravou a pri zatriedení druhu konštrukcie sa neposudzujú.",
        "• STN 92 0201-2:2017 čl. 2.4.2: požiarna odolnosť sa určuje na základe skúšky alebo výpočtom; čl. 2.5.2: povrchová úprava sa pri zatriedení druhu konštrukčného prvku neuvažuje.",
        "• STN EN 1996-1-2:2007 v znení opravy STN EN 1996-1-2/AC (tabuľky N.B.1 až N.B.5) a národnej prílohy STN EN 1996-1-2/NA: NA.2.8 – na Slovensku platia hodnoty tF z tabuliek N.B.1.1 až N.B.5.2.",
    ] {
        d.para(line, 2.6);
    }
    d.heading("2. Postup");
    for line in [
        "• Hrúbka tF je hrúbka samotného muriva bez povrchových úprav (príloha B(3)).",
        "• Nosná stena: tabuľka N.B.x.2 (deliaca nosná jednovrstvová stena, kritériá REI), riadok α ≤ 1,0 – platí pre plné návrhové zaťaženie steny (čl. 4.5(3)), stena musí vyhovieť statickému posúdeniu podľa STN EN 1996-1-1. Nenosná stena: tabuľka N.B.x.1 (deliaca nenosná stena, kritériá EI), len pri h/t < 40 (príloha B, pozn. 3).",
        "• Riadok v zátvorkách (s povrchovou úpravou) len ak sú oba povrchy steny upravené vhodnou povrchovou úpravou hrúbky aspoň 10 mm podľa čl. 4.2(1) (sadrová omietka EN 13279-1, ľahká omietka LW alebo tepelnoizolačná omietka T podľa EN 998-1) alebo nehorľavou tepelnou izoláciou zatepľovacieho systému (minerálna vlna, penové sklo) podľa čl. 4.3(4). Cementová omietka hodnotu v zátvorkách nedáva (príloha B, pozn. 1). Horľavá izolácia (EPS) požiarnu odolnosť nezvyšuje (čl. 4.3(4)).",
        "• Hodnota „a/b“ v tabuľke: použije sa vyššia hodnota b. Nižšia hodnota a len podľa NA.2.8 pozn. 1 (pre 15 a 20 min hodnota pre 30 min) a pozn. 2 (pre 45 min v tabuľkách N.B.4.5, N.B.5.1 a N.B.5.2 hodnota pre 60 min).",
        "• Ak murovací prvok spadá do viacerých riadkov, platí nižší výsledok. Požiarna odolnosť zo skúšky výrobcu (klasifikačný protokol) má prednosť pred výpočtom (čl. 4.4).",
        "• Predpoklady: murivo podľa STN EN 1996-1-1, -2, -3; zvislé škáry podľa prílohy B(4) a B(5).",
    ] {
        d.para(line, 2.6);
    }
    let list = items(model);
    if list.is_empty() {
        d.heading("3. Steny");
        d.para("V modeli nie je stena s murovanou nosnou vrstvou.", 2.7);
        return d.write();
    }
    for (i, it) in list.iter().enumerate() {
        let r = &it.result;
        d.heading(&format!(
            "{}. {} – {}",
            i + 3,
            it.name,
            if r.bearing { "nosná" } else { "nenosná" }
        ));
        pair(
            &mut d,
            "Steny v modeli:",
            &format!("{} ks, najväčšia výška {} m", it.walls, dec(it.height, 2)),
        );
        if let Some(ElementKind::Assembly(a)) = model.get(it.assembly).map(|e| &e.kind) {
            let rows: Vec<Vec<String>> = a
                .layers
                .iter()
                .map(|l| {
                    let (name, fire) = match l.material.and_then(|id| model.get(id)) {
                        Some(e) => match &e.kind {
                            ElementKind::Material(m) => (e.name.clone(), m.fire.clone()),
                            _ => (e.name.clone(), String::new()),
                        },
                        None => ("–".into(), String::new()),
                    };
                    vec![
                        name,
                        creabim_core::words::sk(l.function.label()),
                        dec(l.thickness * 1000.0, 0),
                        fire,
                    ]
                })
                .collect();
            d.subheading("Skladba (od exteriéru)");
            d.table(
                &[
                    ("Materiál", 85.0, false),
                    ("Funkcia", 30.0, false),
                    ("mm", 15.0, true),
                    ("Reakcia na oheň", 40.0, false),
                ],
                &rows,
            );
        }
        d.subheading("Murovací prvok");
        pair(&mut d, "Materiál:", &r.unit_name);
        match &r.unit {
            Some(u) => {
                pair(&mut d, "Druh:", u.kind.slovak());
                pair(
                    &mut d,
                    "Skupina:",
                    &if u.filled {
                        format!("{} s otvormi vyplnenými maltou/betónom", u.group)
                    } else {
                        u.group.clone()
                    },
                );
                pair(
                    &mut d,
                    "Normalizovaná pevnosť fb:",
                    &u.fb.map_or("neuvedená".into(), |v| {
                        format!(
                            "{} N/mm²",
                            dec(v, 2).trim_end_matches('0').trim_end_matches(',')
                        )
                    }),
                );
                pair(
                    &mut d,
                    "Objemová hmotnosť ρ:",
                    &r.density
                        .map_or("neuvedená".into(), |v| format!("{} kg/m³", dec(v, 0))),
                );
                pair(&mut d, "Malta:", u.mortar.slovak());
                if let Some(ct) = u.ct {
                    pair(&mut d, "Súčtová hrúbka ct:", &format!("{} %", dec(ct, 0)));
                }
                pair(
                    &mut d,
                    "Zdroj údajov:",
                    if u.source.trim().is_empty() {
                        "neuvedený"
                    } else {
                        u.source.trim()
                    },
                );
            }
            None => pair(&mut d, "Údaje:", "neuvedené"),
        }
        pair(
            &mut d,
            "Hrúbka muriva tF:",
            &format!("{} mm", dec(r.thickness, 0)),
        );
        pair(
            &mut d,
            "Vonkajší povrch:",
            r.faces[0]
                .as_deref()
                .unwrap_or("bez vhodnej povrchovej úpravy"),
        );
        pair(
            &mut d,
            "Vnútorný povrch:",
            r.faces[1]
                .as_deref()
                .unwrap_or("bez vhodnej povrchovej úpravy"),
        );
        for n in &r.notes {
            d.para(&format!("• {n}"), 2.5);
        }
        if !r.table.is_empty() {
            d.subheading(&format!(
                "Tabuľka {} ({}, {})",
                r.table,
                if r.bearing {
                    "deliaca nosná stena, REI, α ≤ 1,0"
                } else {
                    "deliaca nenosná stena, EI"
                },
                if r.finished() {
                    "riadok s povrchovou úpravou"
                } else {
                    "riadok bez povrchovej úpravy"
                }
            ));
            for row in &r.rows {
                d.para(&format!("• riadok {}: {}", row.row, row.how), 2.6);
                if !row.note.trim().is_empty() {
                    d.para(&format!("   poznámka: {}", row.note.trim()), 2.4);
                }
            }
        }
        for p in &r.problems {
            d.para(&format!("• Nedá sa určiť: {p}"), 2.6);
        }
        d.subheading("Výsledok");
        let kind = model
            .get(it.assembly)
            .and_then(|e| match &e.kind {
                ElementKind::Assembly(a) => crate::firegrade::layers_kind(model, a),
                _ => None,
            })
            .map_or(String::new(), |k| format!("/D{k}"));
        pair(
            &mut d,
            "Výpočtom:",
            &r.rating()
                .map_or("neurčená".to_string(), |s| format!("{s}{kind}")),
        );
        if !it.stated.is_empty() {
            d.para(
                &format!(
                    "Skladba uvádza požiarnu odolnosť z dokladu: {} – má prednosť pred výpočtom.",
                    it.stated.trim()
                ),
                2.6,
            );
        }
    }
    d.write()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_model_without_tables_still_writes_its_protocol() {
        let mut m = creabim_core::starter::starter_house();
        creabim_core::skbase::add_base(&m).apply(&mut m).unwrap();
        let bytes = pdf_with(&m, "Test", crate::font::TextSetup::default());
        assert!(bytes.starts_with(b"%PDF"));
    }
}
