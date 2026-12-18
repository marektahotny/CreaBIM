//! The technical report of the fire safety design (požiarna bezpečnosť
//! stavby, PBS: an annex E00 of the documentation, decree 60/2025 annex
//! 24), in the seven chapters of George's sample of a family house
//! (creabim/pbs-vzory-rd/Sprava.pdf), filled with what the project
//! knows and the program works out: the zones, their fire risk and
//! grade, what table 5 of STN 92 0201-2 asks of the constructions, the
//! escape routes, the separation distances, the services and the
//! access. Every value comes from the designer's tables and the model;
//! what neither knows stands as `[doplniť]`, and a rule is quoted only
//! where the decree's text is in the project's notes (pbs/vyhlaska-94-
//! 2004). The decree is Slovak, so is the report.

use crate::summary::{Chapter, FILL};
use creabim_core::firesetup::{Kind, Regime};
use creabim_core::{ElementId, ElementKind, Model};
use glam::DVec2;

/// The report's number in the documentation (annex 24: E00 annexes,
/// PBS, 000 a text, TXT).
pub const NUMBER: &str = "E00_PBS_000_TXT";

/// A number as the report writes it: `places` decimals, a comma.
fn num(v: f64, places: usize) -> String {
    format!("{v:.places$}").replace('.', ",")
}

fn or_fill(s: &str) -> String {
    if s.trim().is_empty() {
        FILL.to_string()
    } else {
        s.trim().to_string()
    }
}

/// Where an outer face looks: north, north-east… in Slovak.
fn facing(model: &Model, outward: DVec2) -> &'static str {
    const NAMES: [&str; 8] = [
        "severná",
        "severovýchodná",
        "východná",
        "juhovýchodná",
        "južná",
        "juhozápadná",
        "západná",
        "severozápadná",
    ];
    let north = model
        .project_info()
        .map_or(0.0, |p| p.1.true_north)
        .to_radians();
    let up = DVec2::from_angle(north).rotate(DVec2::Y);
    let angle = up.angle_to(outward);
    NAMES[((-angle.to_degrees()).rem_euclid(360.0) / 45.0).round() as usize % 8]
}

fn level_name(model: &Model, id: ElementId) -> String {
    model.get(id).map(|e| e.name.clone()).unwrap_or_default()
}

fn names(model: &Model, ids: &[ElementId]) -> String {
    ids.iter()
        .filter_map(|id| model.get(*id))
        .map(|e| e.name.clone())
        .collect::<Vec<_>>()
        .join(", ")
}

/// "Stavba má jedno nadzemné podlažie, bez podzemného podlažia."
fn storeys_sentence(above: usize, below: usize) -> String {
    let count = |n: usize, one: &str, few: &str, many: &str| match n {
        1 => format!("jedno {one}"),
        2..=4 => format!("{n} {few}"),
        _ => format!("{n} {many}"),
    };
    let up = count(
        above,
        "nadzemné podlažie",
        "nadzemné podlažia",
        "nadzemných podlaží",
    );
    if below == 0 {
        format!("Stavba má {up}, bez podzemného podlažia.")
    } else {
        format!(
            "Stavba má {up} a {}.",
            count(
                below,
                "podzemné podlažie",
                "podzemné podlažia",
                "podzemných podlaží"
            )
        )
    }
}

/// The storeys with rooms, from the lowest up.
fn storeys(model: &Model) -> Vec<ElementId> {
    creabim_core::levels::sorted(model)
        .into_iter()
        .map(|l| l.0)
        .filter(|l| {
            model
                .iter()
                .any(|e| matches!(&e.kind, ElementKind::Room(r) if r.level == *l))
        })
        .collect()
}

/// The access road's paragraphs (vyhl. 94/2004 § 82) from the site
/// plan: how far it leads, its width and turning.
fn access_paragraphs(model: &Model, setup: &creabim_core::firesetup::FireSetup) -> Vec<String> {
    if setup.access_exempt {
        let why = setup.access_exempt_reason.trim();
        return vec![format!(
            "Prístupová komunikácia sa k samostatne stojacej stavbe nebuduje (vyhl. 94/2004 § 82 ods. 2), pretože {}.",
            if why.is_empty() { FILL.to_string() } else { why.trim_end_matches('.').to_string() }
        )];
    }
    let a = crate::firecheck::access_road(model);
    let limit = crate::firecheck::access_limit(setup.kind);
    let name = |id: ElementId| -> String {
        match model.get(id).map(|e| &e.kind) {
            Some(ElementKind::Sketch(sk)) => sk.surface.as_ref().map_or(String::new(), |g| {
                if g.note.trim().is_empty() {
                    creabim_core::words::tr(g.kind.label()).to_lowercase()
                } else {
                    g.note.trim().to_string()
                }
            }),
            _ => String::new(),
        }
    };
    let verdict = |d: f64| {
        if d <= limit + 1e-6 {
            "vyhovuje"
        } else {
            "nevyhovuje"
        }
    };
    let mut first = format!(
        "Prístupová komunikácia musí viesť aspoň do vzdialenosti {} m od stavby a od vchodu, cez ktorý sa predpokladá zásah{} (vyhl. 94/2004 § 82 ods. 1). ",
        num(limit, 0),
        if setup.kind == Kind::HousingA { " (rodinný dom)" } else { "" }
    );
    match (a.to_building, a.entrance()) {
        (None, None) => first.push_str(&format!("Skutočnosť: {FILL}")),
        (b, e) => {
            let mut parts = vec![];
            if let Some((id, d)) = b {
                parts.push(format!(
                    "{} je od stavby vzdialená {} m – {}",
                    or_fill(&name(id)),
                    num(d, 1),
                    verdict(d)
                ));
            }
            match e {
                Some((_, rid, d)) => parts.push(format!(
                    "od vchodu pre zásah ({}) {} m – {}",
                    or_fill(&name(rid)),
                    num(d, 1),
                    verdict(d)
                )),
                None => parts.push(format!("od vchodu pre zásah {FILL}")),
            }
            first.push_str(&format!(
                "Skutočnosť: {} (vzdušnou čiarou v pôdoryse).",
                parts.join(", ")
            ));
        }
    }
    let mut out = vec![
        first,
        format!(
            "Prístupová komunikácia musí mať trvale voľnú šírku najmenej 3 m a únosnosť na zaťaženie jednou nápravou vozidla najmenej 80 kN; do šírky sa nezapočítava parkovací pruh (§ 82 ods. 3). Vjazdy a prejazdy majú šírku najmenej 3,5 m a výšku najmenej 4,5 m (§ 82 ods. 4). Skutočnosť: {FILL}"
        ),
    ];
    if a.drives.is_empty() {
        out.push(format!(
            "Neprejazdná jednopruhová prístupová komunikácia dlhšia ako 50 m musí mať na konci slučkový objazd alebo plochu na otáčanie vozidla (§ 82 ods. 5). Skutočnosť: {FILL}"
        ));
    }
    for (id, len) in &a.drives {
        out.push(if *len > 50.0 + 1e-6 {
            format!(
                "Prístupová komunikácia na pozemku ({}) je dlhá {} m, viac ako 50 m: ak je neprejazdná a jednopruhová, musí mať na konci slučkový objazd alebo plochu umožňujúcu otáčanie vozidla (§ 82 ods. 5): {FILL}",
                or_fill(&name(*id)),
                num(*len, 1)
            )
        } else {
            format!(
                "Prístupová komunikácia na pozemku ({}) je dlhá {} m, najviac 50 m: slučkový objazd ani plocha na otáčanie vozidla sa nevyžaduje (§ 82 ods. 5).",
                or_fill(&name(*id)),
                num(*len, 1)
            )
        });
    }
    // the turning areas drawn (George 2026-12-17)
    for (_, _, f) in &a.turnings {
        out.push(format!(
            "Na konci prístupovej komunikácie je navrhnuté obratisko podľa návrhu STN 73 6110, čl. 14.1, obr. {} ({}), s voľnou zónou {} m po obvode.",
            f.number(),
            f.vehicle_sk(),
            num(creabim_core::turning::FREE_ZONE, 2)
        ));
    }
    out
}

/// The report of `model`, chapter by chapter.
pub fn report(model: &Model) -> Vec<Chapter> {
    let info = model
        .project_info()
        .map(|p| p.1.clone())
        .unwrap_or_default();
    let setup = info.fire_setup.clone();
    let group_a = setup.kind == Kind::HousingA;
    let zones = crate::firezones::zones(model);
    let risks = crate::firerisk::zones(model);
    let grade = |code: &str| crate::fireexposure::zone_grade(model, &risks, code);
    let grades: Vec<u32> = {
        let mut g: Vec<u32> = zones.iter().filter_map(|z| grade(&z.code)).collect();
        g.sort_unstable();
        g.dedup();
        g
    };
    let marks = creabim_core::marks(model);
    let mark = |id: ElementId| marks.get(&id).cloned().unwrap_or_default();
    let chapter = |heading: &str, paragraphs: Vec<String>| Chapter {
        heading: heading.to_string(),
        paragraphs,
    };
    let fh = crate::firezones::fire_height(model);
    let single = fh.as_ref().is_some_and(|f| f.above <= 1 && f.below == 0);
    let mut out = vec![];

    // 1. Úvod
    let name = if info.name.trim().is_empty() {
        &info.building_name
    } else {
        &info.name
    };
    let f = crate::summary::figures(model);
    let mut p = vec![
        "## Údaje o stavbe".to_string(),
        format!("Stavba: {}", or_fill(name)),
        format!("Miesto stavby: {}", or_fill(&info.address)),
        format!("Parcely: {}", or_fill(&info.parcels)),
        format!("Katastrálne územie: {}", or_fill(&info.cadastre)),
        format!("Stavebník: {}", or_fill(&info.client)),
        format!(
            "Projektant časti PBS: {}",
            info.team
                .iter()
                .find(|m| m.profession.trim().eq_ignore_ascii_case("PBS"))
                .map(|m| {
                    let mut s = format!("{} {}", m.first.trim(), m.last.trim());
                    if !m.licence.trim().is_empty() {
                        s += &format!(", č. oprávnenia {}", m.licence.trim());
                    }
                    s.trim().to_string()
                })
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| FILL.to_string())
        ),
        "## Opis stavby".to_string(),
        storeys_sentence(
            fh.as_ref().map_or(f.above, |h| h.above),
            fh.as_ref().map_or(f.below, |h| h.below),
        ),
    ];
    for l in storeys(model) {
        let rooms: Vec<String> = model
            .iter()
            .filter_map(|e| match &e.kind {
                ElementKind::Room(r) if r.level == l => Some(e.name.clone()),
                _ => None,
            })
            .collect();
        p.push(format!("{}: {}.", level_name(model, l), rooms.join(", ")));
    }
    let cx = crate::reports::Ctx::new(model);
    p.push(format!(
        "Konštrukčné a dispozičné riešenie: {}",
        crate::reports::summary::structure_sentence(&cx).unwrap_or_else(|| FILL.to_string())
    ));
    p.push("## Predpisy".to_string());
    p.push(
        match setup.regime() {
            Regime::New => "Novostavba – vyhláška MV SR č. 94/2004 Z. z. a STN 92 0201-1 až 4.",
            Regime::ChangeCurrent => {
                "Zmena stavby – podľa vyhlášky MV SR č. 94/2004 Z. z. ako novostavba (§ 98 ods. 2)."
            }
            Regime::Change0834 => "Zmena stavby – STN 73 0834 (vyhl. 94/2004 § 98 ods. 2).",
            Regime::Change0802 => "Zmena stavby – STN 73 0802 (vyhl. 94/2004 § 98 ods. 2).",
        }
        .to_string(),
    );
    p.push(match setup.kind {
        Kind::HousingA => "Stavba na bývanie skupiny A – najviac dve obytné bunky, rodinný dom (vyhl. 94/2004 § 94 ods. 3).".to_string(),
        Kind::HousingB => "Stavba na bývanie skupiny B – viac ako dve obytné bunky (vyhl. 94/2004 § 94 ods. 5).".to_string(),
        Kind::Unset => format!("Druh stavby: {FILL} (zvoľte ho v Informáciách o projekte, Požiarna bezpečnosť)."),
        k => format!("Druh stavby: {}.", creabim_core::words::tr(k.label())),
    });
    out.push(chapter("1. Úvod", p));

    // 2. Požiarne riziko
    let mut p = vec![];
    if zones.is_empty() {
        p.push(format!(
            "Požiarne úseky: {FILL} (miestnostiam nie je zadaný požiarny úsek)."
        ));
    } else {
        p.push(format!(
            "Stavba tvorí {} {}.",
            zones.len(),
            if zones.len() == 1 {
                "požiarny úsek"
            } else {
                "požiarne úseky"
            }
        ));
        if group_a && zones.len() == 1 {
            p.push("Stavba na bývanie skupiny A môže tvoriť jeden požiarny úsek; to neplatí na priestory uvedené v prílohe č. 1 vyhlášky (vyhl. 94/2004 § 94 ods. 4).".into());
        }
    }
    for z in &zones {
        p.push(format!(
            "## Požiarny úsek {}",
            crate::fireplan::shown_code(&z.code, grade(&z.code))
        ));
        p.push(format!("Miestnosti: {}.", names(model, &z.rooms)));
        let Some(r) = risks.iter().find(|r| r.code == z.code) else {
            continue;
        };
        p.push(format!(
            "Plocha požiarneho úseku S = {} m².",
            num(r.area, 2)
        ));
        if r.no_risk {
            p.push("Požiarny úsek bez požiarneho rizika (STN 92 0201-1).".into());
        } else if r.missing.is_empty() {
            p.push(format!(
                "Požiarne zaťaženie (STN 92 0201-1): pn = {} kg/m², ps = {} kg/m², p = {} kg/m², a = {}, n = {}, k = {}, b = {}; výpočtové požiarne zaťaženie pv = {} kg/m².",
                num(r.pn, 2),
                num(r.ps, 2),
                num(r.p, 2),
                num(r.a, 2),
                num(r.n, 3),
                num(r.k, 3),
                num(r.b, 3),
                num(r.pv, 2)
            ));
        } else {
            p.push(format!(
                "Výpočtové požiarne zaťaženie pv: {FILL} – chýba {}.",
                r.missing.join(", ")
            ));
        }
        if r.too_large() {
            p.push(format!(
                "Plocha úseku na podlažie presahuje najväčšiu dovolenú {} m² – úsek treba rozdeliť.",
                num(r.smax.unwrap_or(0.0), 0)
            ));
        }
        if r.too_tall() {
            p.push(format!(
                "Úsek má viac požiarnych podlaží, ako dovoľuje STN 92 0201-1 ({}).",
                r.storeys_max.unwrap_or(0)
            ));
        }
        p.push(match grade(&z.code) {
            Some(g) => format!(
                "Stupeň protipožiarnej bezpečnosti: {}. SPB (STN 92 0201-2).",
                creabim_core::firecode::roman(g)
            ),
            None => format!("Stupeň protipožiarnej bezpečnosti: {FILL}."),
        });
    }
    out.push(chapter("2. Požiarne riziko", p));

    // 3. Stavebné konštrukcie
    let mut p = vec!["## Navrhnuté konštrukcie".to_string()];
    let ups = crate::summary::build_ups(model);
    if ups.is_empty() {
        p.push(FILL.into());
    }
    p.extend(ups);
    p.push(format!(
        "Opis konštrukcií (krov, podhľady, výplne otvorov): {}",
        crate::reports::summary::constructions_sentence(&crate::reports::Ctx::new(model))
            .unwrap_or_else(|| FILL.to_string())
    ));
    let borders = crate::firezones::border_doors(model);
    for g in &grades {
        p.push(format!(
            "## Požiadavky na konštrukcie pre {}. SPB (STN 92 0201-2 tab. 5)",
            creabim_core::firecode::roman(*g)
        ));
        for l in storeys(model) {
            if storeys(model).len() > 1 {
                p.push(format!("{}:", level_name(model, l)));
            }
            let wall = crate::firepen::fire_construction(model, l, *g, true);
            let ceiling = (!single)
                .then(|| crate::firepen::fire_construction(model, l, *g, false))
                .flatten();
            let one = zones.len() <= 1;
            let what = if single {
                "Požiarne steny"
            } else {
                "Požiarne steny a stropy"
            };
            p.push(match (wall, ceiling) {
                (None, _) if one => format!(
                    "{what}: nevyskytujú sa – stavba tvorí jeden požiarny úsek."
                ),
                (w, c) => format!(
                    "{what}: {}{}",
                    match (w, c) {
                        (Some(w), Some(c)) if w == c => format!("REI {w}"),
                        (Some(w), Some(c)) => format!("steny REI {w}, stropy REI {c}"),
                        (Some(w), None) => format!("REI {w}"),
                        _ => FILL.to_string(),
                    },
                    if one {
                        " – stavba tvorí jeden požiarny úsek, požiarne deliace konštrukcie sa nevyskytujú"
                    } else {
                        ""
                    }
                ),
            });
            let closure = crate::fireexposure::border_need(model, l, [Some(*g), None]);
            p.push(format!(
                "Požiarne uzávery otvorov: {}{}",
                closure.map_or(FILL.to_string(), |c| c.rating()),
                if borders.is_empty() {
                    " – požiarne uzávery sa nevyskytujú"
                } else {
                    ""
                }
            ));
            let mut outer: Vec<String> = crate::firezones::outer_walls(model)
                .into_iter()
                .filter(|o| o.wall.level == l)
                .filter_map(|o| crate::firegrade::wall_need(model, *g, o.wall).map(|n| n.text()))
                .collect();
            outer.sort();
            outer.dedup();
            p.push(format!(
                "Obvodové steny: {}",
                if outer.is_empty() {
                    FILL.to_string()
                } else {
                    outer.join(", ")
                }
            ));
        }
        p.push(match crate::firegrade::roof_required(model, *g) {
            Some(m) => format!("Strešný plášť: {} min (tab. 5 pol. 3).", num(m, 0)),
            None if single => {
                "Strecha: jednopodlažná stavba, tab. 5 pol. 12 až 14 požiadavku na strechu neuvádzajú.".into()
            }
            None => format!("Strešný plášť: {FILL}"),
        });
    }
    // the outer walls' build-ups against what is asked
    let mut checked: Vec<ElementId> = vec![];
    let mut rows = vec![];
    for o in crate::firezones::outer_walls(model) {
        let Some(a) = o.wall.assembly else { continue };
        if checked.contains(&a) {
            continue;
        }
        let inside =
            (o.wall.start + o.wall.end) / 2.0 - o.outward * (o.wall.thickness / 2.0 + 0.15);
        let z = crate::firezones::zone_at(model, o.wall.level, inside);
        let Some(g) = grade(&z) else { continue };
        let Some((need, verdict)) = crate::firegrade::wall_check(model, g, o.wall) else {
            continue;
        };
        checked.push(a);
        let stated =
            crate::firegrade::wall_rating(model, o.wall).map_or("neuvedená".to_string(), |r| {
                format!(
                    "{} {}{}{}",
                    r.class,
                    num(r.minutes, 0),
                    r.kind.map_or(String::new(), |k| format!("/D{k}")),
                    r.source.map_or(String::new(), |s| format!(" ({s})"))
                )
            });
        use crate::firegrade::WallVerdict as V;
        rows.push(format!(
            "{}: požaduje sa {}, skladba {} – {}",
            names(model, &[a]),
            need.text(),
            stated,
            match verdict {
                V::Meets => "vyhovuje".to_string(),
                V::Unstated => format!("požiarnu odolnosť skladby {FILL}"),
                V::Short(why) => format!("nevyhovuje ({why})"),
                V::KindUnstated => format!("druh konštrukčného prvku D1 {FILL}"),
            }
        ));
    }
    if !rows.is_empty() {
        p.push("## Posúdenie obvodových stien".into());
        p.extend(rows);
    }
    let etics = crate::etics::checks(model);
    if !etics.is_empty() {
        p.push("## Kontaktný zatepľovací systém (ETICS)".into());
        for c in etics {
            p.push(format!(
                "{} ({}), hr. {} mm: požiarna výška {} m, požadovaná trieda reakcie na oheň izolantu najmenej {} – {}{}.",
                c.insulation,
                or_fill(&c.class),
                num(c.thickness * 1000.0, 0),
                num(c.height, 2),
                c.required,
                if c.ok { "vyhovuje" } else { "nevyhovuje" },
                if c.barriers.is_empty() {
                    String::new()
                } else {
                    format!("; požiarne zábrany: {}", c.barriers)
                }
            ));
        }
        // as the office's sample report for a family house words it
        p.push("Kontaktný zatepľovací systém musí mať certifikát zhody podľa zákona NR SR č. 133/2013 Z. z. Použitá izolácia v zatepľovacom systéme musí zodpovedať požiadavkám STN EN 13501-1+A1.".into());
    }
    out.push(chapter("3. Stavebné konštrukcie", p));

    // 4. Únikové cesty
    let mut p = vec![];
    for l in storeys(model) {
        let r = crate::fireplan::routes(model, l);
        p.push(format!("## {}", level_name(model, l)));
        if r.to_stairs {
            p.push(
                "Podlažie nemá východ na voľné priestranstvo; únikové cesty vedú k schodisku."
                    .into(),
            );
        } else {
            let exits: Vec<String> = r.exits.iter().map(|d| mark(*d)).collect();
            p.push(format!(
                "Nechránené únikové cesty vedú priamo na voľné priestranstvo: {} {} ({}).",
                r.exits.len(),
                if r.exits.len() == 1 {
                    "východ"
                } else {
                    "východy"
                },
                exits.join(", ")
            ));
        }
        if let Some(len) = r.longest {
            p.push(format!(
                "Najdlhšia nechránená úniková cesta: {} m – od jej začiatku (os východu z miestnosti s plochou menšou ako 40 m², inak najvzdialenejšie miesto miestnosti; vyhl. 94/2004 § 65 ods. 5) po východ, cez stredy dverí, priamo cez miestnosti.",
                num(len, 1)
            ));
        }
        if let Some(w) = r.doors.iter().map(|d| d.1).reduce(f64::min) {
            p.push(format!(
                "Najužšie dvere na únikovej ceste (od jej začiatku po východ): {} mm.",
                num(w * 1000.0, 0)
            ));
        }
        if group_a && zones.len() == 1 {
            let narrow: Vec<String> = r
                .doors
                .iter()
                .filter(|d| d.1 < 0.8 - 1e-6)
                .map(|d| format!("{} {} mm", mark(d.0), num(d.1 * 1000.0, 0)))
                .collect();
            p.push("Úniková cesta v stavbe skupiny A tvoriacej jeden požiarny úsek musí byť široká najmenej 0,9 m a šírka dverí na nej nesmie byť menšia ako 0,8 m (vyhl. 94/2004 § 94 ods. 7).".into());
            p.push(if narrow.is_empty() {
                format!("Dvere na únikových cestách majú šírku najmenej 0,8 m – vyhovuje. Šírka únikovej cesty 0,9 m: {FILL}")
            } else {
                format!(
                    "Užšie dvere ako 0,8 m: {} – nevyhovuje, okrem priestorov podľa prílohy č. 1 bodu 4 písm. b) a c).",
                    narrow.join(", ")
                )
            });
        } else {
            p.push(format!("Posúdenie únikových ciest (STN 92 0201-3): {FILL}"));
        }
        if !r.cut_off.is_empty() {
            p.push(format!(
                "Miestnosti bez únikovej cesty v modeli (chýbajú dvere): {}.",
                names(model, &r.cut_off)
            ));
        }
    }
    out.push(chapter("4. Únikové cesty", p));

    // 5. Odstupové vzdialenosti
    let mut p = vec![];
    // 4.1.3: the combustible outer side of each build-up, as the sample
    // report weighs its ETICS
    let mut builds: Vec<(Option<ElementId>, bool, bool)> = vec![];
    for w in crate::firezones::outer_walls(model) {
        use crate::fireface::Face;
        let face = crate::fireface::face(model, w.wall, Some(w.outward));
        // a face marked by hand with nothing combustible to reckon shows
        // in the distances below
        let Some(load) = face.load() else {
            continue;
        };
        let marked = matches!(face, Face::Marked(..));
        let key = (w.wall.assembly, marked, face.partial());
        if builds.contains(&key) {
            continue;
        }
        builds.push(key);
        let build = w
            .wall
            .assembly
            .and_then(|a| model.get(a))
            .map_or(String::new(), |e| e.name.clone());
        let limit = load.limit.map_or(FILL.to_string(), |l| num(l, 0));
        let verdict = if marked {
            format!(
                "projektant ju určil ako {}",
                if face.partial() {
                    "čiastočne požiarne otvorenú plochu"
                } else {
                    "plochu, ktorá nie je požiarne otvorená"
                }
            )
        } else if !load.complete() && !load.exceeds() {
            format!(
                "chýba výhrevnosť alebo objemová hmotnosť ({}): {FILL}",
                load.missing().join(", ")
            )
        } else if load.exceeds() {
            format!("Q > {limit} MJ·m⁻², plocha steny bez otvorov je čiastočne požiarne otvorená plocha")
        } else {
            format!("Q ≤ {limit} MJ·m⁻², stena nie je požiarne otvorená plocha")
        };
        p.push(format!(
            "Posúdenie obvodovej steny „{build}“ na čiastočne požiarne otvorenú plochu podľa STN 92 0201-4, čl. 4.1.3 – vonkajšia strana obvodovej steny má horľavý povrch, množstvo tepla uvoľnené pri požiari z 1 m² (Q = M·H, výhrevnosť podľa ČSN 73 0824): {}; {verdict}.",
            load.formula()
        ));
    }
    let pnps = crate::firedistance::spaces(model, None, None);
    if pnps.is_empty() {
        p.push(format!("Odstupové vzdialenosti: {FILL} (v modeli nie sú požiarne otvorené plochy s požiarnymi úsekmi)."));
    } else {
        p.push("Odstupové vzdialenosti od požiarne otvorených plôch podľa STN 92 0201-4:".into());
        for s in &pnps {
            p.push(format!(
                "{}{} – {} fasáda ({}): požiarne otvorená plocha {} × {} m, po = {} %{}, d = {} m.",
                if s.zone.is_empty() { "" } else { "PÚ " },
                crate::fireplan::shown_code(&s.zone, grade(&s.zone)),
                facing(model, s.outward),
                level_name(model, s.level),
                num(s.lu, 2),
                num(s.hu, 2),
                num(s.po, 1),
                s.pv.map_or(String::new(), |v| format!(", pv = {} kg/m²", num(v, 1))),
                num(s.d, 2)
            ));
        }
    }
    {
        const SIDES: [&str; 8] = ["S", "SV", "V", "JV", "J", "JZ", "Z", "SZ"];
        let d = crate::firezones::side_distances(model);
        let given: Vec<String> = d
            .iter()
            .enumerate()
            .filter_map(|(i, v)| {
                v.filter(|v| *v > 0.0)
                    .map(|v| format!("{} {} m", SIDES[i], num(v, 2)))
            })
            .collect();
        if given.is_empty() {
            p.push(format!(
                "Požiarne nebezpečný priestor voči susedným pozemkom a stavbám: {FILL}"
            ));
        } else {
            p.push(format!(
                "Požiarne nebezpečný priestor siaha od fasád do vzdialenosti: {}. Požiarne \
                 nebezpečný priestor nesmie zasahovať na susedné pozemky ani stavby; \
                 vzdialenosť fasád od hraníc pozemku a od susedných stavieb: {FILL}",
                given.join(", ")
            ));
        }
    }
    out.push(chapter("5. Odstupové vzdialenosti", p));

    // 6. Technické zariadenia
    let mut p = vec![];
    // where a thing stands: the room round it, none outdoors
    let room_at = |level: ElementId, at: DVec2| {
        model.iter().find_map(|e| match &e.kind {
            ElementKind::Room(r) if r.level == level => {
                let s = creabim_core::room::shape_of(model, r)?;
                creabim_core::polygon::contains(&s.outline, at).then(|| e.name.clone())
            }
            _ => None,
        })
    };
    // the heat sources and hot water cylinders, by the maker's data
    let mut sources: Vec<String> = vec![];
    for e in model.iter() {
        let ElementKind::Object(o) = &e.kind else {
            continue;
        };
        let Some(r) = &e.of_type else { continue };
        let Some(t) = creabim_core::objects::type_of_id(model, r.id) else {
            continue;
        };
        if t.catalogue
            .as_deref()
            .and_then(creabim_core::catalogue::heat::of_key)
            .is_none()
        {
            continue;
        }
        // the kind, not the maker (George 2026-12-16)
        let name = t
            .catalogue
            .as_deref()
            .and_then(creabim_core::catalogue::heat::of_key)
            .map(|k| k.0.neutral().to_string())
            .unwrap_or_default();
        let line = match room_at(o.level, o.position) {
            Some(room) => format!("{name} – {room}"),
            None => format!("{name} – v exteriéri"),
        };
        if !sources.contains(&line) {
            sources.push(line);
        }
    }
    p.push(if sources.is_empty() {
        format!("Vykurovanie: {FILL}")
    } else {
        format!(
            "Vykurovanie – zdroj tepla a príprava teplej vody (podľa modelu): {}.",
            sources.join("; ")
        )
    });
    let ducts = model
        .iter()
        .any(|e| matches!(&e.kind, ElementKind::Pipe(p) if p.kind().is_air()));
    p.push(if ducts {
        "Vetranie: nútené, vzduchotechnické rozvody podľa výkresov VZT; ich prestupy cez požiarne deliace konštrukcie sú uvedené nižšie.".to_string()
    } else {
        format!("Vetranie: v modeli nie sú vzduchotechnické rozvody; spôsob vetrania: {FILL}")
    });
    p.push(format!("Elektroinštalácia: {FILL}"));
    let yes_no = |on: bool| if on { "navrhnutá" } else { "nenavrhuje sa" };
    p.push(format!(
        "Elektrická požiarna signalizácia: {}.",
        yes_no(setup.eps)
    ));
    p.push(format!(
        "Stabilné hasiace zariadenie: {}.",
        if setup.shz {
            "navrhnuté"
        } else {
            "nenavrhuje sa"
        }
    ));
    let pens = crate::firepen::penetrations(model);
    if pens.is_empty() {
        p.push("Prestupy rozvodov cez požiarne deliace konštrukcie: v modeli nie sú.".into());
    } else {
        let sealed = pens.iter().filter(|x| x.seal.is_some()).count();
        p.push(format!(
            "Prestupy rozvodov cez požiarne deliace konštrukcie: {} ({}), utesnené podľa výkresov PBS; s navrhnutou upchávkou {}.",
            pens.len(),
            pens.iter().map(|x| x.mark.clone()).collect::<Vec<_>>().join(", "),
            sealed
        ));
    }
    out.push(chapter("6. Technické zariadenia", p));

    // 7. Prístupy a protipožiarne vybavenie
    let mut p = access_paragraphs(model, &setup);
    p.push(match fh.as_ref() {
        Some(f) if f.height <= 9.0 + 1e-9 => format!(
            "Požiarna výška stavby h = {} m ≤ 9 m: nástupná plocha nemusí byť vybudovaná (vyhl. 94/2004 § 83 ods. 1 písm. a)).",
            num(f.height, 2)
        ),
        Some(f) => format!(
            "Požiarna výška stavby h = {} m > 9 m: nástupná plocha podľa § 83 ods. 2 a 3: {FILL}",
            num(f.height, 2)
        ),
        None => format!("Nástupná plocha (vyhl. 94/2004 § 83): {FILL}"),
    });
    let (mut above, mut below) = (0, 0);
    for e in model.iter() {
        if let ElementKind::Sketch(s) = &e.kind {
            match s.mark {
                Some(creabim_core::utility::SiteMark::HydrantAbove) => above += 1,
                Some(creabim_core::utility::SiteMark::HydrantBelow) => below += 1,
                _ => {}
            }
        }
    }
    p.push(match crate::firecheck::water_need(model) {
        Some(w) => format!(
            "Zásobovanie vodou na hasenie požiarov: pre požiarny úsek s najväčšou potrebou {} \
             (S = {} m²) sa vyžaduje vodovodné potrubie najmenej DN {} (vyhl. 699/2004 Z. z., \
             § 8 ods. 11), pri zásobovaní z nádrže jej objem najmenej {} m³ (§ 7 ods. 6); \
             príloha 1, položka {}{}.",
            w.zone,
            num(w.area, 1),
            w.dn,
            w.tank,
            w.item,
            w.q.map_or(String::new(), |(q08, q15)| format!(
                "; potrebný prietok Q = {q08} l/s pri rýchlosti 0,8 m/s, resp. {q15} l/s pri \
                 1,5 m/s (STN 92 0400, tab. 2)"
            ))
        ),
        None => format!("Zásobovanie vodou na hasenie požiarov (STN 92 0400): {FILL}"),
    });
    p.push(if above + below > 0 {
        let d = crate::firecheck::hydrant_distances(model);
        let far = if crate::firecheck::setup(model).kind == creabim_core::firesetup::Kind::HousingA {
            200.0
        } else {
            80.0
        };
        let ds: Vec<String> = d.iter().map(|(_, v)| format!("{} m", num(*v, 1))).collect();
        let ok = d.iter().all(|(_, v)| *v >= 5.0 - 1e-6 && *v <= far + 1e-6);
        if ds.is_empty() {
            format!(
                "V situácii sú zakreslené vonkajšie hydranty: nadzemné {above}, podzemné {below}. Ich vzdialenosť od stavby: {FILL}"
            )
        } else {
            format!(
                "V situácii sú zakreslené vonkajšie hydranty: nadzemné {above}, podzemné {below}. \
                 Ich priama vzdialenosť od stavby je {}; požiadavka je 5 až {} m od stavby po \
                 trase hadíc alebo príjazdu (vyhl. 699/2004 Z. z., § 8 ods. 9){}",
                ds.join(", "),
                num(far, 0),
                if ok {
                    ".".to_string()
                } else {
                    format!(" – nevyhovuje: {FILL}")
                }
            )
        }
    } else {
        format!("Vonkajšie hydranty: {FILL}")
    });
    p.extend(extinguisher_lines(model));
    out.push(chapter("7. Prístupy a protipožiarne vybavenie", p));
    out
}

/// The extinguishers of the plan of STN 92 0202:2026, as the sample
/// reports word them.
fn extinguisher_lines(model: &Model) -> Vec<String> {
    use crate::fireext::Basis;
    let s = crate::firecheck::setup(model);
    if s.kind == Kind::Unset {
        return vec![format!("Prenosné hasiace prístroje: {FILL}")];
    }
    let plan = crate::fireext::plan(model, &s);
    if plan.none.is_some() {
        return vec![
            "Prenosné hasiace prístroje: v bytoch a rodinných domoch sa nenavrhujú (STN 92 0202, čl. 4.9 písm. i)); vybavenie prenosným hasiacim prístrojom sa odporúča (čl. 6.9.6).".into(),
        ];
    }
    if plan.places.is_empty() {
        return vec![format!("Prenosné hasiace prístroje (STN 92 0202): {FILL}")];
    }
    let level_of = |id: ElementId| {
        model
            .get(id)
            .map(|e| creabim_core::words::tr(&e.name))
            .unwrap_or_default()
    };
    let mut out = vec!["Prenosné hasiace prístroje sú navrhnuté podľa STN 92 0202:2026 (ΣHJ = kHJ · S, n · HJ ≥ ΣHJ, čl. 5.1.5 a príloha C):".to_string()];
    let mut total = 0;
    for pl in &plan.places {
        total += pl.count;
        let kind = match (&pl.basis, plan.unit.as_ref()) {
            (Basis::Units { .. }, Some(u)) => format!(
                "{} ks {} ({}/{}, {} HJ)",
                pl.count,
                u.name,
                u.a_rating,
                u.b_rating,
                num(u.hj, 0)
            ),
            _ => format!("{} ks s účinnosťou najmenej 21A", pl.count),
        };
        out.push(match &pl.basis {
            Basis::Units { table, level, k, sum, .. } => format!(
                "– {}, {}: S = {} m², úroveň požiarneho nebezpečenstva {} ({}), kHJ = {}, ΣHJ = {} HJ → {}.",
                pl.zone,
                level_of(pl.level),
                num(pl.area, 2),
                ["nízka", "nižšia stredná", "vyššia stredná", "vysoká", "veľmi vysoká"][(*level).min(4)],
                table,
                num(*k, 3),
                num(*sum, 2),
                kind
            ),
            Basis::PerArea { per } => format!(
                "– {}, {}: S = {} m², 1 ks na každých aj začatých {} m² ({}) → {}.",
                pl.zone,
                level_of(pl.level),
                num(pl.area, 2),
                num(*per, 0),
                pl.article,
                kind
            ),
            Basis::Stairs { storeys, per_storeys, per_flats, .. } => format!(
                "– schodisko: {} podlaží, 1 ks na {} podlažia a 1 ks na {} bytov na schodisku, platí väčší počet (čl. 6.9.4, 6.9.5) → najmenej {}.",
                storeys,
                num(*per_storeys, 0),
                per_flats.map_or(FILL.to_string(), |f| num(f, 0)),
                kind
            ),
        });
    }
    out.push(format!(
        "Spolu {total} ks. Hasiace prístroje sa neumiestňujú v slepých koncoch chodieb (čl. 4.15) a ich stanovište nesmie zúžiť únikovú cestu (čl. 4.21)."
    ));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use creabim_core::{Element, Transaction};

    #[test]
    fn the_report_has_the_samples_seven_chapters() {
        let mut m = creabim_core::starter::starter_house();
        let rooms: Vec<Element> = m
            .iter()
            .filter(|e| matches!(e.kind, ElementKind::Room(_)))
            .cloned()
            .collect();
        let mut tx = Transaction::new("zones");
        for old in rooms {
            let mut now = old.clone();
            if let ElementKind::Room(r) = &mut now.kind {
                r.fire_zone = "N01.01-I".into();
            }
            tx = tx.replace(old, now);
        }
        tx.apply(&mut m).unwrap();
        let r = report(&m);
        assert_eq!(r.len(), 7);
        let headings: Vec<&str> = r.iter().map(|c| c.heading.as_str()).collect();
        assert_eq!(headings[0], "1. Úvod");
        assert_eq!(headings[6], "7. Prístupy a protipožiarne vybavenie");
        // the zone is named, the routes are counted
        assert!(r[1]
            .paragraphs
            .iter()
            .any(|p| p == "## Požiarny úsek N01.01-I"));
        assert!(r[3].paragraphs.iter().any(|p| p.contains("východ")));
        // what the model cannot know is left to fill
        assert!(r[6].paragraphs.iter().any(|p| p.contains(FILL)));
        let files = crate::summary::docx_files("E Protipožiarna bezpečnosť stavby", &r);
        assert!(files.iter().any(|f| f.0 == "word/document.xml"));
    }

    /// The storeys are counted the Slovak way.
    #[test]
    fn the_storeys_are_counted_in_words() {
        assert_eq!(
            storeys_sentence(1, 0),
            "Stavba má jedno nadzemné podlažie, bez podzemného podlažia."
        );
        assert_eq!(
            storeys_sentence(2, 1),
            "Stavba má 2 nadzemné podlažia a jedno podzemné podlažie."
        );
        assert!(storeys_sentence(5, 0).contains("5 nadzemných podlaží"));
    }
}
