//! "Popis budovy" of ISOVER Fragment's Projektové hodnotenie (field
//! `txt_popis_budovy` in `tepelno_technicke / hodnotenie`): the short
//! description its placeholder asks for – purpose, basic shape,
//! location, storeys, foundations, roof, structural system, envelope
//! and its insulation, windows, heat source and hot water, ventilation,
//! cooling and lighting – written from the model only. A part the model
//! does not hold is left out and named in the export's warnings.

use crate::fragment::{rating, Envelope, SurfaceKind, VentRating};
use crate::reports::summary::{foundations, kind_name, layers_of, lower_first, roofs, wall_types};
use crate::reports::{n, tzb, Ctx};
use creabim_core::catalogue::heat;
use creabim_core::{ElementKind, LayerFunction, Model};
use creabim_services::recuperation;

/// The description and what it could not say.
pub fn building_description(model: &Model, env: &Envelope, kind: i64) -> (String, Vec<String>) {
    let cx = Ctx::new(model);
    let i = &cx.info;
    let f = crate::summary::figures(model);
    let mut parts: Vec<String> = vec![];
    let mut missing: Vec<&str> = vec![];

    // purpose
    let use_ = i.building_use.trim();
    let kind_of = kind_name(&cx).map(|k| lower_first(&k));
    let mut s = match (use_.is_empty(), &kind_of) {
        (false, Some(k)) => format!("Novostavba – {} ({k})", lower_first(use_)),
        (false, None) => format!("Novostavba – {}", lower_first(use_)),
        (true, Some(k)) => format!("Novostavba – {k}"),
        (true, None) => {
            missing.push("účel (Údaje o stavbe – Využitie budovy)");
            "Novostavba".to_string()
        }
    };
    s.push('.');
    // location
    let mut at = vec![];
    if !i.town.trim().is_empty() {
        at.push(format!("obec {}", i.town.trim()));
    }
    if !i.cadastre.trim().is_empty() {
        at.push(format!("k. ú. {}", i.cadastre.trim()));
    }
    if !i.parcels.trim().is_empty() {
        at.push(format!("parc. č. {}", i.parcels.trim()));
    }
    if at.is_empty() {
        missing.push("umiestnenie (Údaje o stavbe – obec, k. ú., parcela)");
    } else {
        s += &format!(" Umiestnenie: {}.", at.join(", "));
    }
    parts.push(s);

    // shape and storeys
    let mut s = String::new();
    if let Some((w, d)) = crate::summary::ground_extent(model) {
        let rect = f.built_up - f.porches >= 0.97 * w * d;
        s += &format!(
            "{} s vonkajšími rozmermi {} × {} m",
            if rect {
                "Objekt obdĺžnikového pôdorysu"
            } else {
                "Objekt"
            },
            n(w.max(d), 2),
            n(w.min(d), 2)
        );
        if f.built_up > 0.0 {
            s += &format!(", zastavaná plocha {} m²", n(f.built_up, 2));
        }
        s += ". ";
    }
    s += &format!(
        "Podlažnosť: {} nadzemn{}{}",
        f.above,
        match f.above {
            1 => "é podlažie",
            2..=4 => "é podlažia",
            _ => "ých podlaží",
        },
        match f.below {
            0 => ", nepodpivničený".to_string(),
            b => format!(" a {b} podzemn{}", if b == 1 { "é" } else { "é podlažia" }),
        }
    );
    let area: f64 = env.storeys.iter().map(|s| s.area).sum();
    let volume: f64 = env.storeys.iter().map(|s| s.volume).sum();
    if area > 0.0 {
        s += &format!(
            "; vykurovaná podlahová plocha {} m², vykurovaný objem {} m³",
            n(area, 2),
            n(volume, 1)
        );
    }
    s.push('.');
    parts.push(s);

    // foundations
    let fo = foundations(&cx);
    if fo.contains("[doplniť") {
        missing.push("založenie (v modeli nie sú základy)");
    } else {
        parts.push(format!("Založenie: {}", lower_first(&fo)));
    }

    // structural system: the outer walls
    let outer: Vec<String> = wall_types(&cx)
        .into_iter()
        .filter(|w| w.0)
        .map(|(_, name, _, t)| format!("{name} hr. {} mm", n(t * 1000.0, 0)))
        .collect();
    if outer.is_empty() {
        missing.push("konštrukčný systém (v modeli nie sú obvodové steny)");
    } else {
        parts.push(format!(
            "Konštrukčný systém: stenový, obvodové steny {}.",
            tzb::and_list(&outer)
        ));
    }

    // roof
    let roof = roofs(&cx);
    if roof.is_empty() {
        missing.push("strecha (v modeli nie je strecha)");
    } else {
        let mut s = format!("Strecha: {}", roof.join(", "));
        let ins = layers_of(
            &cx,
            |k| matches!(k, ElementKind::Roof(_)),
            LayerFunction::Insulation,
        );
        if !ins.is_empty() {
            s += &format!(", tepelná izolácia {}", tzb::and_list(&ins));
        }
        s.push('.');
        parts.push(s);
    }

    // the envelope as it goes to Fragment, by kind (both floors on the
    // ground together): area-weighted U and the build-ups
    let group = |k: SurfaceKind| match k {
        SurfaceKind::FloorEdge | SurfaceKind::FloorOther => SurfaceKind::FloorOther,
        k => k,
    };
    let mut kinds: Vec<SurfaceKind> = vec![];
    for s in &env.surfaces {
        if !kinds.contains(&group(s.kind)) {
            kinds.push(group(s.kind));
        }
    }
    let mut env_parts = vec![];
    for k in kinds {
        let (mut ua, mut a) = (0.0, 0.0);
        let mut names: Vec<String> = vec![];
        for s in env.surfaces.iter().filter(|s| group(s.kind) == k) {
            if let Some(u) = s.u {
                ua += u * s.gross;
                a += s.gross;
            }
            for nm in assembly_names(&s.assembly) {
                if !names.contains(&nm) {
                    names.push(nm);
                }
            }
        }
        let mut t = match k {
            SurfaceKind::FloorOther => "podlaha na teréne".to_string(),
            k => k.name().to_string(),
        };
        if a > 0.0 {
            t += &format!(" U = {}", n(ua / a, 3));
        }
        if !names.is_empty() {
            t += &format!(" ({})", names.join(", "));
        }
        env_parts.push(t);
    }
    if !env_parts.is_empty() {
        parts.push(format!(
            "Obalové konštrukcie (U vo W/(m²·K), vážené plochou): {}.",
            env_parts.join("; ")
        ));
    }
    let mut ins = vec![];
    for (label, list) in [
        (
            "steny",
            layers_of(
                &cx,
                |k| matches!(k, ElementKind::Wall(_)),
                LayerFunction::Insulation,
            ),
        ),
        (
            "stropy a podlahy",
            layers_of(
                &cx,
                |k| matches!(k, ElementKind::Slab(_) | ElementKind::Ceiling(_)),
                LayerFunction::Insulation,
            ),
        ),
    ] {
        if !list.is_empty() {
            ins.push(format!("{label} – {}", list.join(", ")));
        }
    }
    if !ins.is_empty() {
        parts.push(format!("Tepelné izolácie: {}.", ins.join("; ")));
    }

    // windows and doors
    let aps: Vec<_> = env
        .surfaces
        .iter()
        .flat_map(|s| s.openings.iter())
        .collect();
    if !aps.is_empty() {
        use crate::fragment::ApertureKind;
        let windows = aps
            .iter()
            .filter(|a| a.kind == ApertureKind::Window)
            .count();
        let doors = aps.len() - windows;
        let area: f64 = aps.iter().map(|a| a.area()).sum();
        let mut s = format!(
            "Výplne otvorov: {}{}, spolu {} m²",
            count(windows, ["okno", "okná", "okien"]),
            if doors > 0 {
                format!(" a {}", count(doors, ["dvere", "dvere", "dverí"]))
            } else {
                String::new()
            },
            n(area, 2)
        );
        let range = |want: bool, label: &str| {
            let us: Vec<f64> = aps
                .iter()
                .filter(|a| (a.kind == ApertureKind::Window) == want)
                .filter_map(|a| a.uw)
                .collect();
            if us.is_empty() {
                return String::new();
            }
            let lo = us.iter().cloned().fold(f64::MAX, f64::min);
            let hi = us.iter().cloned().fold(f64::MIN, f64::max);
            if (hi - lo).abs() < 0.005 {
                format!(", {label} = {} W/(m²·K)", n(lo, 2))
            } else {
                format!(", {label} = {} – {} W/(m²·K)", n(lo, 2), n(hi, 2))
            }
        };
        s += &range(true, "okná Uw");
        s += &range(false, "dvere Ud");
        let us: Vec<f64> = aps.iter().filter_map(|a| a.uw).collect();
        if us.len() < aps.len() {
            missing.push("Uw niektorých okien a dverí");
        }
        s.push('.');
        parts.push(s);
    }

    // heat source, hot water, emitters
    let units = tzb::heat_units(model);
    let param = |u: &heat::HeatUnit, key: &str| {
        u.params
            .iter()
            .find(|(k, _)| k.starts_with(key))
            .map(|(_, v)| v.clone())
    };
    let outdoor = units.iter().find(|u| heat::is_hp_outdoor(u.0.kind));
    let indoor = units.iter().find(|u| !heat::is_hp_outdoor(u.0.kind));
    let mut s = String::new();
    if let Some((u, e, _)) = outdoor {
        s += &format!("Zdroj tepla: tepelné čerpadlo vzduch-voda {}", unit_name(e));
        if let Some(v) = param(u, "Tepelný výkon A-7/W35") {
            s += &format!(" ({v} pri A-7/W35)");
        }
        if let Some((_, ie, _)) = indoor {
            s += &format!(", vnútorná jednotka {}", unit_name(ie));
        }
        s.push('.');
    } else if let Some((_, e, _)) = indoor {
        s += &format!("Zdroj tepla: {}.", unit_name(e));
    } else {
        missing.push("zdroj tepla (v modeli nie je umiestnený)");
    }
    let fh = tzb::floor_heat(model);
    let rads = tzb::radiators(model);
    let way = match (fh.is_some(), rads.is_empty()) {
        (true, false) => "podlahové vykurovanie a vykurovacie telesá",
        (true, true) => "podlahové vykurovanie",
        (false, false) => "vykurovacie telesá",
        (false, true) => "",
    };
    if !way.is_empty() {
        s += &format!(" Spôsob vykurovania: teplovodné, {way}.");
    }
    if let Some((u, _, _)) = indoor {
        if let Some(l) = heat::tank_litres(u.kind) {
            s += &format!(
                " Príprava teplej vody: zo zdroja tepla, integrovaný zásobník {} l.",
                n(l, 0)
            );
        }
    }
    let s = s.trim().to_string();
    if !s.is_empty() {
        parts.push(s);
    }

    // ventilation, cooling, lighting
    let rec = recuperation::recovery(model);
    let mut s = String::new();
    if rec.room_units + rec.central > 0 {
        s += "Vetranie: nútené s rekuperáciou tepla";
        if rec.room_units > 0 {
            s += &format!(", {} decentrálnych jednotiek", rec.room_units);
        }
        if rec.central > 0 {
            s += &format!(", {} centrálna jednotka", rec.central);
        }
        if rec.flow > 0.0 {
            s += &format!(", {} m³/h", n(rec.flow, 0));
        }
        if let Some(eta) = rec.efficiency {
            s += &format!(
                ", účinnosť spätného získavania tepla {} %",
                n(eta * 100.0, 0)
            );
        }
        s += ". ";
    } else {
        s += "Vetranie: prirodzené. ";
    }
    let r = rating(kind);
    match r.ventilation {
        VentRating::NotRated => {
            s += &format!(
                "Chladenie, nútené vetranie a osvetlenie sa pri budove druhu {} podľa vyhl. \
             č. 364/2012 Z. z. v znení 385/2026 Z. z., príl. 3 nehodnotia.",
                lower_first(r.name)
            )
        }
        _ if !r.lighting => s += "Osvetlenie sa pri tomto druhu budovy nehodnotí.",
        _ => {}
    }
    parts.push(s.trim().to_string());

    let warnings = if missing.is_empty() {
        vec![]
    } else {
        vec![format!(
            "Popis budovy: v modeli chýba {} – v PEHA doplň ručne.",
            missing.join(", ")
        )]
    };
    (parts.join("\n"), warnings)
}

/// "1 okno", "3 okná", "9 okien".
fn count(k: usize, forms: [&str; 3]) -> String {
    let w = match k {
        1 => forms[0],
        2..=4 => forms[1],
        _ => forms[2],
    };
    format!("{k} {w}")
}

/// A heat unit's name without the catalogue's "– vonkajšia/vnútorná
/// jednotka" the sentence says itself.
fn unit_name(e: &creabim_core::Element) -> String {
    let t = tzb::object_name(e);
    for tail in [" – vonkajšia jednotka", " – vnútorná jednotka"] {
        if let Some(h) = t.strip_suffix(tail) {
            return h.to_string();
        }
    }
    t
}

/// The build-up names in a surface's assembly text: its own, or the
/// parts of an area-weighted merge ("Vážený priemer: name 33,51 m² U
/// 0,246; name …").
fn assembly_names(a: &str) -> Vec<String> {
    let a = a.trim();
    let Some(rest) = a.strip_prefix("Vážený priemer:") else {
        return if a.is_empty() {
            vec![]
        } else {
            vec![a.to_string()]
        };
    };
    rest.split("; ")
        .filter_map(|p| {
            let p = p.trim();
            let head = p.rsplit_once(" U ").map_or(p, |(h, _)| h);
            let head = head
                .strip_suffix(" m²")
                .map_or(head, |h| h.rsplit_once(' ').map_or(h, |(h, _)| h));
            let head = head.trim();
            (!head.is_empty()).then(|| head.to_string())
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn merged_build_ups_are_named_once_each() {
        assert_eq!(
            assembly_names("Vážený priemer: Podlaha – dlažba 33,51 m² U 0,246; Podlaha – laminát 67,18 m² U 0,244"),
            vec!["Podlaha – dlažba".to_string(), "Podlaha – laminát".to_string()]
        );
        assert_eq!(
            assembly_names("Obvodová – PORFIX 300"),
            vec!["Obvodová – PORFIX 300".to_string()]
        );
        assert!(assembly_names(" ").is_empty());
    }

    #[test]
    fn counts_are_slovak() {
        assert_eq!(count(1, ["okno", "okná", "okien"]), "1 okno");
        assert_eq!(count(3, ["okno", "okná", "okien"]), "3 okná");
        assert_eq!(count(9, ["okno", "okná", "okien"]), "9 okien");
    }
}
