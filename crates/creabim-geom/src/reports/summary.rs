//! B Súhrnná správa as the office's sample (B_SuhrnnaSprava.docx, the
//! new form of decree 60/2025, and the family house's older .odt for
//! what a house adds): the identification and the design team in
//! tables, then the decree's chapters 2) to 9). Areas, storeys, the
//! enclosed volume and the balances come from the model and its
//! written calculations; the build-ups from the element types; the
//! services' paragraphs are the technical reports' own.

use super::docx::{Block, Doc, Look, Run, TableRow};
use super::tzb;
use super::{fill, n, thousands, Ctx, FILL};
use creabim_core::{ElementKind, LayerFunction, RoofShape};

fn p(t: impl Into<String>) -> Block {
    super::docx::para(t)
}

pub(crate) fn lower_first(s: &str) -> String {
    // an abbreviation stays as it is ("XPS", "PVC")
    if s.chars().nth(1).is_some_and(|c| c.is_uppercase()) {
        return s.to_string();
    }
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_lowercase().chain(c).collect(),
        None => String::new(),
    }
}

/// The kind of building's name without its code ("Jednobytové budovy").
pub(crate) fn kind_name(cx: &Ctx) -> Option<String> {
    let k = cx.info.building_kind.trim();
    if k.is_empty() {
        return None;
    }
    Some(
        k.split_once(['–', '-'])
            .map_or(k, |(_, n)| n.trim())
            .to_string(),
    )
}

/// The types of the walls, outer first: (outer, type name, layers).
pub(crate) fn wall_types(cx: &Ctx) -> Vec<(bool, String, String, f64)> {
    let m = cx.model;
    let mut outer = std::collections::HashSet::new();
    for (id, ..) in creabim_core::levels::sorted(m) {
        outer.extend(crate::sitefoot::outer_walls(m, id));
    }
    let mut out: Vec<(bool, String, String, f64)> = vec![];
    for e in m.iter() {
        let ElementKind::Wall(w) = &e.kind else {
            continue;
        };
        let is_outer = outer.contains(&e.id);
        let (name, layers) = match creabim_core::assembly_of(m, e) {
            Some((t, a)) => (t.name.trim().to_string(), a.summary(m)),
            None => (
                w.material
                    .and_then(|id| m.get(id))
                    .map(|e| e.name.clone())
                    .unwrap_or_default(),
                String::new(),
            ),
        };
        if name.is_empty() {
            continue;
        }
        match out.iter_mut().find(|x| x.1 == name) {
            Some(x) => x.0 |= is_outer,
            None => out.push((is_outer, name, layers, w.thickness)),
        }
    }
    out.sort_by_key(|x| !x.0);
    out
}

/// The build-ups of elements of a kind: "name: layers", each type once.
fn build_ups(cx: &Ctx, pick: impl Fn(&ElementKind) -> bool) -> Vec<String> {
    let m = cx.model;
    let mut seen = vec![];
    let mut out = vec![];
    for e in m.iter() {
        if !pick(&e.kind) {
            continue;
        }
        let Some((t, a)) = creabim_core::assembly_of(m, e) else {
            continue;
        };
        if seen.contains(&t.id) {
            continue;
        }
        seen.push(t.id);
        out.push(format!("{}: {}", t.name.trim(), a.summary(m)));
    }
    out
}

/// The thermal resistance of the ceilings' and roofs' build-ups with the
/// timber in their insulation (STN EN ISO 6946, 6.7.2), and against the
/// R the designer requires (George 2026-12-08).
fn r_checks(cx: &Ctx) -> Vec<String> {
    use creabim_core::framing::Role;
    use creabim_core::thermal;
    let m = cx.model;
    let mut seen = vec![];
    let mut out = vec![];
    for e in m.iter() {
        if !matches!(e.kind, ElementKind::Ceiling(_) | ElementKind::Roof(_)) {
            continue;
        }
        let Some((t, a)) = creabim_core::assembly_of(m, e) else {
            continue;
        };
        if seen.contains(&t.id) {
            continue;
        }
        seen.push(t.id);
        let th = thermal::of_assembly(m, a, None);
        if th.u.is_none() {
            continue;
        }
        let (timbers, _) = thermal::timbers_of_assembly(m, t.id);
        let br = thermal::bridged(&th, &timbers);
        if br.is_none() && a.r_required.is_none() {
            continue;
        }
        let mut s = format!("{}: tepelný odpor R = ", t.name.trim());
        let r = match &br {
            Some(b) => {
                let what: Vec<String> = b
                    .timbers
                    .iter()
                    .map(|x| {
                        let role = match x.role {
                            Role::Truss => "spodné pásy priehradových väzníkov",
                            Role::Rafter => "krokvy",
                            Role::HipRafter => "nárožné krokvy",
                            Role::ValleyRafter => "úžlabné krokvy",
                            Role::Collar => "kliešte",
                            Role::TieBeam => "väzné trámy",
                            Role::Purlin | Role::RidgePurlin => "väznice",
                            _ => "drevené prvky",
                        };
                        format!(
                            "{role} {} ({} % plochy)",
                            x.section,
                            n(x.fraction * 100.0, 2)
                        )
                    })
                    .collect();
                s.push_str(&format!(
                    "{} m²·K/W so započítaním dreva v tepelnej izolácii – {} – kombinovanou \
                     metódou podľa STN EN ISO 6946, U = {} W/(m²·K)",
                    n(b.r, 2),
                    what.join(", "),
                    n(b.u, 3)
                ));
                b.r
            }
            None => {
                s.push_str(&format!(
                    "{} m²·K/W, U = {} W/(m²·K)",
                    n(th.r, 2),
                    n(th.u.unwrap_or_default(), 3)
                ));
                th.r
            }
        };
        if let Some(req) = a.r_required {
            s.push_str(&format!(
                "; požadovaný R ≥ {} m²·K/W – {}",
                n(req, 2),
                if r >= req - 1e-9 {
                    "vyhovuje"
                } else {
                    "nevyhovuje"
                }
            ));
        }
        s.push('.');
        out.push(s);
    }
    out
}

/// The layers of one function in elements of a kind: "material hr. t mm".
pub(crate) fn layers_of(
    cx: &Ctx,
    pick: impl Fn(&ElementKind) -> bool,
    f: LayerFunction,
) -> Vec<String> {
    let m = cx.model;
    let mut out: Vec<String> = vec![];
    for e in m.iter() {
        if !pick(&e.kind) {
            continue;
        }
        let Some((_, a)) = creabim_core::assembly_of(m, e) else {
            continue;
        };
        for l in a.layers.iter().filter(|l| l.function == f) {
            let Some(mat) = l.material.and_then(|id| m.get(id)) else {
                continue;
            };
            let s = format!("{} hr. {} mm", mat.name.trim(), n(l.thickness * 1000.0, 0));
            if !out.contains(&s) {
                out.push(s);
            }
        }
    }
    out
}

pub(crate) fn foundations(cx: &Ctx) -> String {
    use creabim_core::footing::FootingKind;
    let m = cx.model;
    let mut kinds: Vec<String> = vec![];
    for e in m.iter() {
        let ElementKind::Footing(f) = &e.kind else {
            continue;
        };
        let mat = f
            .material
            .and_then(|id| m.get(id))
            .map(|e| format!(" ({})", lower_first(e.name.trim())))
            .unwrap_or_default();
        let s = match f.kind {
            FootingKind::Strip => format!(
                "základové pásy šírky {} mm a výšky {} mm{mat}",
                n(f.width * 1000.0, 0),
                n(f.thickness * 1000.0, 0)
            ),
            FootingKind::Pad => format!(
                "základové pätky {}×{} mm výšky {} mm{mat}",
                n(f.width * 1000.0, 0),
                n(f.length * 1000.0, 0),
                n(f.thickness * 1000.0, 0)
            ),
            FootingKind::Pile => format!(
                "pilóty priemeru {} mm a dĺžky {} mm{mat}",
                n(f.width * 1000.0, 0),
                n(f.thickness * 1000.0, 0)
            ),
        };
        if !kinds.contains(&s) {
            kinds.push(s);
        }
    }
    if kinds.is_empty() {
        return fill("základy – v modeli nie sú základy");
    }
    let mut t = kinds.join("; ");
    if let Some(f) = t.get(..1) {
        t = f.to_uppercase() + &t[1..];
    }
    t + "."
}

fn roof_words(shape: RoofShape) -> &'static str {
    match shape {
        RoofShape::Flat => "plochou",
        RoofShape::Shed => "pultovou",
        RoofShape::Gable => "sedlovou",
        RoofShape::Hip => "valbovou",
    }
}

pub(crate) fn roofs(cx: &Ctx) -> Vec<String> {
    let m = cx.model;
    let mut out = vec![];
    for e in m.iter() {
        let ElementKind::Roof(r) = &e.kind else {
            continue;
        };
        let s = format!(
            "{} strecha so sklonom {}°",
            match r.shape {
                RoofShape::Flat => "plochá",
                RoofShape::Shed => "pultová",
                RoofShape::Gable => "sedlová",
                RoofShape::Hip => "valbová",
            },
            n(r.pitch, 0)
        );
        if !out.contains(&s) {
            out.push(s);
        }
    }
    out
}

/// The outer walls of every storey.
fn outer_wall_ids(cx: &Ctx) -> std::collections::HashSet<creabim_core::ElementId> {
    let m = cx.model;
    let mut outer = std::collections::HashSet::new();
    for (id, ..) in creabim_core::levels::sorted(m) {
        outer.extend(crate::sitefoot::outer_walls(m, id));
    }
    outer
}

/// The load-bearing system the outer walls' structure layers make, by
/// the largest wall area of one kind of material (the masonry of the
/// storeys outweighs the concrete blocks of a plinth wall).
fn bearing_system(cx: &Ctx) -> Option<&'static str> {
    let m = cx.model;
    let outer = outer_wall_ids(cx);
    let mut by: Vec<(&'static str, f64)> = vec![];
    let word = |mat: &creabim_core::Element| -> Option<&'static str> {
        let ElementKind::Material(k) = &mat.kind else {
            return None;
        };
        Some(match k.category.to_lowercase().as_str() {
            "brick" | "block" | "masonry" | "stone" => "murovaným",
            "wood" | "timber" => "dreveným",
            "concrete" if mat.name.to_lowercase().contains("železobet") => "železobetónovým",
            "concrete" => "betónovým",
            "steel" => "oceľovým",
            _ => return None,
        })
    };
    for e in m.iter() {
        let ElementKind::Wall(w) = &e.kind else {
            continue;
        };
        if !outer.contains(&e.id) {
            continue;
        }
        let area = w.start.distance(w.end) * w.height * creabim_core::wallshape::area_factor(w);
        let mats: Vec<creabim_core::ElementId> = match creabim_core::assembly_of(m, e) {
            Some((_, a)) => a
                .layers
                .iter()
                .filter(|l| l.function == LayerFunction::Structure)
                .filter_map(|l| l.material)
                .collect(),
            None => w.material.into_iter().collect(),
        };
        for id in mats {
            let Some(k) = m.get(id).and_then(word) else {
                continue;
            };
            match by.iter_mut().find(|x| x.0 == k) {
                Some(x) => x.1 += area,
                None => by.push((k, area)),
            }
        }
    }
    by.into_iter()
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .map(|x| x.0)
}

/// The paved areas of the site: "name area (surface)".
fn paved_areas(cx: &Ctx) -> Vec<String> {
    let m = cx.model;
    let mut out = vec![];
    for e in m.iter() {
        let ElementKind::Site(s) = &e.kind else {
            continue;
        };
        let creabim_core::site::SiteForm::Area {
            boundary, holes, ..
        } = &s.form
        else {
            continue;
        };
        let a = |p: &[glam::DVec2]| creabim_core::polygon::signed_area2(p).abs() / 2.0;
        let area = a(boundary) - holes.iter().map(|h| a(h)).sum::<f64>();
        let name = creabim_core::words::sk(e.name.trim());
        let surface = s
            .material
            .and_then(|id| m.get(id))
            .map(|x| lower_first(&creabim_core::words::sk(x.name.trim())))
            .filter(|x| !x.is_empty());
        out.push(format!(
            "{} {} m²{}",
            lower_first(&name),
            n(area, 2),
            surface.map(|s| format!(" ({s})")).unwrap_or_default()
        ));
    }
    out
}

/// The building's shape in plan from its roof's wall-plate outline:
/// a rectangle, an L, a rectangle with one part set forward, else
/// articulated. None without one roof to read it from.
fn plan_shape(cx: &Ctx) -> Option<String> {
    let roofs: Vec<&creabim_core::Roof> = cx
        .model
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::Roof(r) => Some(r),
            _ => None,
        })
        .collect();
    let [r] = roofs.as_slice() else {
        return None;
    };
    // the corners, without points in the middle of a straight side
    let p = &r.boundary;
    let k = p.len();
    if k < 3 {
        return None;
    }
    let mut c: Vec<glam::DVec2> = vec![];
    for i in 0..k {
        let a = p[(i + k - 1) % k];
        let b = p[i];
        let d = p[(i + 1) % k];
        let (u, v) = (b - a, d - b);
        if u.length() < 1e-6 || v.length() < 1e-6 {
            continue;
        }
        if u.normalize().perp_dot(v.normalize()).abs() > 1e-3 {
            c.push(b);
        }
    }
    let k = c.len();
    // right angles only
    let square = (0..k).all(|i| {
        let u = c[(i + 1) % k] - c[i];
        let v = c[(i + 2) % k] - c[(i + 1) % k];
        u.normalize().dot(v.normalize()).abs() < 0.02
    });
    if !square {
        return Some("Pôdorys objektu je členitý.".into());
    }
    let ccw = creabim_core::polygon::signed_area2(&c) > 0.0;
    let reflex: Vec<usize> = (0..k)
        .filter(|&i| {
            let u = c[i] - c[(i + k - 1) % k];
            let v = c[(i + 1) % k] - c[i];
            (u.perp_dot(v) > 0.0) != ccw
        })
        .collect();
    Some(match (k, reflex.as_slice()) {
        (4, _) => "Objekt má obdĺžnikový pôdorys.".into(),
        (6, [_]) => "Objekt má pôdorys v tvare písmena L.".into(),
        (8, [a, b]) if b - a == 3 || k + a - b == 3 => {
            "Objekt má obdĺžnikový pôdorys s jednou predsunutou časťou.".into()
        }
        _ => "Pôdorys objektu je členitý.".into(),
    })
}

/// The finishes of the walls: the facade's (outer walls' outermost
/// finish layer), the plinth's, the inner plasters and the rooms'
/// tiling with its heights.
fn finishes(cx: &Ctx) -> Option<String> {
    let m = cx.model;
    let outer = outer_wall_ids(cx);
    let name_of = |id: Option<creabim_core::ElementId>| {
        id.and_then(|id| m.get(id))
            .map(|x| lower_first(&creabim_core::words::sk(x.name.trim())))
            .filter(|s| !s.is_empty())
    };
    let push = |v: &mut Vec<String>, s: String| {
        if !v.contains(&s) {
            v.push(s);
        }
    };
    let (mut facade, mut inner, mut plinth) = (vec![], vec![], vec![]);
    for e in m.iter() {
        let ElementKind::Wall(w) = &e.kind else {
            continue;
        };
        let Some((_, a)) = creabim_core::assembly_of(m, e) else {
            continue;
        };
        let is_outer = outer.contains(&e.id);
        let k = a.layers.len();
        for (i, l) in a.layers.iter().enumerate() {
            if l.function != LayerFunction::Finish {
                continue;
            }
            let Some(name) = name_of(l.material) else {
                continue;
            };
            let s = format!("{name} hr. {} mm", n(l.thickness * 1000.0, 0));
            // an outer wall's first layer faces out (its build-up runs
            // from the outside in)
            if is_outer && i == 0 && k > 1 {
                push(&mut facade, s);
            } else {
                push(&mut inner, s);
            }
        }
        if is_outer {
            if let Some(p) = creabim_core::plinth::of_wall(m, w) {
                let mut s = format!("do výšky {} mm nad upravený terén", n(p.above * 1000.0, 0));
                if let Some(ins) = name_of(p.insulation) {
                    s += &format!(
                        ", tepelná izolácia {ins} hr. {} mm",
                        n(p.thickness * 1000.0, 0)
                    );
                }
                if let Some(mb) = name_of(p.membrane) {
                    s += &format!(", za ňou {mb}");
                }
                if let Some(r) = name_of(p.render) {
                    s += &format!(", povrchová úprava {r}");
                }
                push(&mut plinth, s);
            }
        }
    }
    // tiling, by its name and top, with the rooms it is in
    let mut tiles: Vec<(String, String, Vec<String>)> = vec![];
    for e in m.iter() {
        let ElementKind::Room(r) = &e.kind else {
            continue;
        };
        let room = e.name.trim().to_string();
        for t in r.tilings() {
            let name = if t.name.trim().is_empty() {
                "keramický obklad".to_string()
            } else {
                lower_first(&creabim_core::words::sk(t.name.trim()))
            };
            let top = format!("do výšky {} m", n(t.top(), 2));
            match tiles.iter_mut().find(|x| x.0 == name && x.1 == top) {
                Some(x) => {
                    if !room.is_empty() && !x.2.contains(&room) {
                        x.2.push(room.clone())
                    }
                }
                None => tiles.push((
                    name,
                    top,
                    vec![room.clone()]
                        .into_iter()
                        .filter(|s| !s.is_empty())
                        .collect(),
                )),
            }
        }
    }
    let mut out = vec![];
    if !facade.is_empty() {
        out.push(format!(
            "Povrchová úprava fasády: {}.",
            tzb::and_list(&facade)
        ));
    }
    if !plinth.is_empty() {
        out.push(format!("Sokel: {}.", plinth.join("; ")));
    }
    if !inner.is_empty() {
        out.push(format!("Vnútorné omietky: {}.", tzb::and_list(&inner)));
    }
    if !tiles.is_empty() {
        out.push(format!(
            "Obklady stien: {}.",
            tiles
                .iter()
                .map(|(nm, top, rooms)| if rooms.is_empty() {
                    format!("{nm} {top}")
                } else {
                    format!("{nm} {top} ({})", rooms.join(", "))
                })
                .collect::<Vec<_>>()
                .join("; ")
        ));
    }
    (!out.is_empty()).then(|| out.join(" "))
}

/// The windows' and doors' make and finish, as the window and door list
/// words them (in Slovak whatever the application's language):
/// "okná – plastové okenné profily, plast (PVC) antracit RAL 7016 (8 ks)".
fn joinery_words(cx: &Ctx) -> Option<String> {
    use creabim_core::joinery::DoorMaterial;
    use creabim_core::OpeningKind;
    let m = cx.model;
    let sk = creabim_core::words::sk;
    let mut parts = vec![];
    for (kind, word) in [(OpeningKind::Window, "okná"), (OpeningKind::Door, "dvere")] {
        let mut kinds: Vec<(String, usize)> = vec![];
        for e in m.iter() {
            let ElementKind::Opening(o) = &e.kind else {
                continue;
            };
            if o.kind != kind {
                continue;
            }
            let make = if kind == OpeningKind::Window {
                sk(crate::joinerylist::profiles(m, e.id))
            } else {
                let plastic = creabim_core::material_of(m, e)
                    .is_some_and(|(_, k)| k.category.eq_ignore_ascii_case("plastic"));
                sk(match o.door.as_ref().map(|d| d.leaf) {
                    _ if plastic => "Plastic door",
                    Some(DoorMaterial::Timber) => "Timber door",
                    Some(DoorMaterial::Steel) => "Steel door",
                    Some(DoorMaterial::Aluminium) => "Aluminium door",
                    Some(DoorMaterial::Plastic) => "Plastic door",
                    None => "Door",
                })
            };
            let finish = creabim_core::material_of(m, e)
                .map(|(x, _)| sk(x.name.trim()))
                .unwrap_or_default();
            let s = [make, finish]
                .into_iter()
                .filter(|s| !s.is_empty())
                .map(|s| lower_first(&s))
                .collect::<Vec<_>>()
                .join(", ");
            match kinds.iter_mut().find(|x| x.0 == s) {
                Some(x) => x.1 += 1,
                None => kinds.push((s, 1)),
            }
        }
        if !kinds.is_empty() {
            parts.push(format!(
                "{word} – {}",
                kinds
                    .iter()
                    .map(|(s, c)| format!("{s} ({c} ks)"))
                    .collect::<Vec<_>>()
                    .join("; ")
            ));
        }
    }
    (!parts.is_empty()).then(|| parts.join("; "))
}

/// What the building stands on, as the reports word it ("betónových
/// základových pásoch a pätkách").
fn footing_words(m: &creabim_core::Model) -> Option<&'static str> {
    use creabim_core::footing::FootingKind;
    let ks: Vec<_> = m
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::Footing(f) => Some(f.kind),
            _ => None,
        })
        .collect();
    if ks.contains(&FootingKind::Pile) {
        Some("pilótach")
    } else if ks.contains(&FootingKind::Strip) && ks.contains(&FootingKind::Pad) {
        Some("betónových základových pásoch a pätkách")
    } else if ks.contains(&FootingKind::Strip) {
        Some("betónových základových pásoch")
    } else if ks.contains(&FootingKind::Pad) {
        Some("základových pätkách")
    } else {
        None
    }
}

/// The structure in a few sentences, as the model has it: the bearing
/// system, the footings, the roof and the shape in plan (the fire
/// report's "Konštrukčné a dispozičné riešenie").
pub(crate) fn structure_sentence(cx: &Ctx) -> Option<String> {
    let m = cx.model;
    let mut v = vec![];
    if let Some(b) = bearing_system(cx) {
        v.push(format!("Objekt s {b} nosným systémom"));
    }
    if let Some(f) = footing_words(m) {
        if v.is_empty() {
            v.push(format!("Objekt založený na {f}"));
        } else {
            v.push(format!("založený na {f}"));
        }
    }
    let roof = m.iter().find_map(|e| match &e.kind {
        ElementKind::Roof(r) => Some(roof_words(r.shape)),
        _ => None,
    });
    if v.is_empty() {
        return None;
    }
    let mut s = v.join(", ");
    if let Some(r) = roof {
        s += &format!(", prestrešený {r} strechou");
    }
    s.push('.');
    if let Some(shape) = plan_shape(cx) {
        s += &format!(" {shape}");
    }
    Some(s)
}

/// The roof, the ceilings' build-ups and the windows and doors, for
/// the fire report's description of the constructions.
pub(crate) fn constructions_sentence(cx: &Ctx) -> Option<String> {
    let mut v = vec![];
    let roof = roofs(cx);
    if !roof.is_empty() {
        v.push(format!("Strecha: {}.", roof.join(", ")));
    }
    let ceilings = build_ups(cx, |k| matches!(k, ElementKind::Ceiling(_)));
    if !ceilings.is_empty() {
        v.push(format!("Podhľady: {}.", ceilings.join("; ")));
    }
    if let Some(j) = joinery_words(cx) {
        v.push(format!("Výplne otvorov: {j}."));
    }
    (!v.is_empty()).then(|| v.join(" "))
}

pub fn doc(cx: &Ctx) -> Doc {
    let m = cx.model;
    let i = &cx.info;
    let f = crate::summary::figures(m);
    let mut b = vec![
        cx.office(),
        Block::Title("B. Súhrnná správa".into()),
        Block::Subtitle("Súhrnná správa".into()),
        Block::Heading("Identifikačné údaje".into()),
        Block::KeyValues(cx.identification()),
        Block::Heading("Projektový tím".into()),
    ];
    let team: Vec<TableRow> = if i.team.is_empty() {
        vec![TableRow {
            cells: vec![FILL.into(), FILL.into(), FILL.into(), FILL.into()],
            group: false,
        }]
    } else {
        i.team
            .iter()
            .map(|t| TableRow {
                cells: vec![
                    t.first.trim().to_string(),
                    t.last.trim().to_string(),
                    creabim_core::project::profession_name(&t.profession),
                    super::or_fill(&t.licence),
                ],
                group: false,
            })
            .collect()
    };
    b.push(Block::Table {
        widths: vec![2150, 2150, 2150, 2150],
        header: vec![
            "Meno".into(),
            "Priezvisko".into(),
            "Profesia".into(),
            "Číslo oprávnenia".into(),
        ],
        rows: team,
    });
    b.push(Block::Gap);

    // 2) the construction and its use
    b.push(Block::Chapter(
        "2) Údaje o navrhovanej stavbe alebo súbore stavieb a ich prevádzke".into(),
    ));
    let size = crate::summary::ground_extent(m)
        .map(|(w, d)| {
            format!(
                " Vonkajšie rozmery objektu sú maximálne {} m x {} m.",
                n(w.max(d), 2),
                n(w.min(d), 2)
            )
        })
        .unwrap_or_default();
    let kind = kind_name(cx)
        .map(|k| format!(" ({})", lower_first(&k)))
        .unwrap_or_default();
    let roof = roofs(cx);
    let footing_kind = footing_words(m)
        .map(str::to_string)
        .unwrap_or_else(|| fill("založenie"));
    let roof_shape = m
        .iter()
        .find_map(|e| match &e.kind {
            ElementKind::Roof(r) => Some(format!("{} strechou", roof_words(r.shape))),
            _ => None,
        })
        .unwrap_or_else(|| fill("zastrešenie"));
    let use_ = if i.building_use.trim().is_empty() {
        // the kind of building's code by decree 59/2025 (11xx are the
        // residential buildings: bytové budovy) says what it is for
        if i.building_kind.trim().starts_with("11") {
            "bývanie".to_string()
        } else {
            fill("účel")
        }
    } else {
        lower_first(i.building_use.trim())
    };
    b.extend(cx.blocks(
        "b.2",
        "2) Údaje o navrhovanej stavbe – predmet riešenia",
        format!(
            "Predmetom riešenia je {}{kind}, ďalej už len objekt, ktorý je situovaný na pozemku \
             parc. č. {} v katastrálnom území {}. Objekt je situovaný na pozemok v súlade s \
             územným plánom, t. j. {}.{size}\n\nFunkčne je objekt určený na {use_}.\n\n\
             Konštrukčne sa jedná o objekt s {} nosným systémom, založený na {footing_kind}. \
             Prestrešený je {roof_shape}. {}",
            lower_first(&cx.name()),
            super::or_fill(&i.parcels),
            super::or_fill(&i.cadastre),
            fill("vzdialenosti od hraníc pozemku podľa situácie"),
            bearing_system(cx)
                .map(str::to_string)
                .unwrap_or_else(|| fill("murovaným / dreveným")),
            {
                let paved = paved_areas(cx);
                if paved.is_empty() {
                    String::new()
                } else {
                    format!(
                        "Súčasťou stavby sú spevnené plochy: {}.",
                        tzb::and_list(&paved)
                    )
                }
            },
        ),
    ));

    // 3) the zoning plan
    b.push(Block::Chapter(
        "3) Údaje o súlade so záväznou časťou príslušnej územnoplánovacej dokumentácie a o \
         splnení podmienok vyplývajúcich z rozhodnutia o stavebnom zámere"
            .into(),
    ));
    let town = super::or_fill(&i.town);
    let mut zoning = cx.text(
        "b.3",
        "3) Územný plán – funkčné využitie a regulatívy",
        format!(
            "Z hľadiska aktuálneho územného plánu obce {town} je predmetný pozemok v časti \
             označenej ako {}.",
            fill("funkčné využitie a regulatívy podľa ÚPN")
        ),
    );
    if let Some(mx) = i.max_coverage {
        zoning += &format!(" Maximálny index zastavanosti je {}.", n(mx, 2));
    }
    match (f.coverage(), f.green()) {
        (Some(c), Some(g)) => {
            zoning += &format!(
                " {} má index zastavanosti {} a koeficient zelene na hodnote {}.",
                if f.existing > 0.0 {
                    "Navrhovaná stavba spolu s jestvujúcimi stavbami na pozemku"
                } else {
                    "Navrhovaná stavba"
                },
                n(c, 3),
                n(g, 2)
            );
            let ok = i.max_coverage.is_none_or(|mx| c <= mx + 1e-9);
            zoning += &if ok {
                format!("\n\nNavrhovaná stavba je teda v súlade s územným plánom obce {town}.")
            } else {
                format!(
                    "\n\n{}",
                    fill(&format!(
                        "index zastavanosti {} prekračuje dovolených {}",
                        n(c, 3),
                        n(i.max_coverage.unwrap_or(0.0), 2)
                    ))
                )
            };
        }
        _ => {
            zoning += &format!(
                " {}",
                fill("index zastavanosti – chýba plocha pozemku v údajoch o stavbe")
            )
        }
    }
    b.extend(super::blocks_of(&zoning));

    // 4) sources
    b.push(Block::Chapter(
        "4) Východiskové podklady a prieskumy".into(),
    ));
    b.push(p(
        "Ako východiskové podklady boli použité nasledovné materiály :",
    ));
    let mut sources = vec!["Kópia z katastrálnej mapy".to_string()];
    sources.push(format!(
        "List vlastníctva č. {}",
        super::or_fill(&i.ownership_sheet)
    ));
    let more = cx.text(
        "b.4",
        "4) Ďalšie podklady (riadok = položka)",
        String::new(),
    );
    sources.extend(
        more.lines()
            .map(|l| l.trim().trim_start_matches("- ").to_string())
            .filter(|l| !l.is_empty()),
    );
    b.push(Block::Bullets(
        sources.into_iter().map(|s| vec![Run::plain(s)]).collect(),
    ));

    // 5) parts of the construction
    b.push(Block::Chapter(
        "5) Členenie navrhovanej stavby alebo súboru stavieb".into(),
    ));
    let mut parts = vec![format!(
        "S01 {}{kind} – jedná sa o hlavnú stavbu",
        cx.name()
    )];
    let more = cx.text(
        "b.5",
        "5) Ďalšie stavebné objekty (riadok = položka)",
        String::new(),
    );
    parts.extend(
        more.lines()
            .map(|l| l.trim().trim_start_matches("- ").to_string())
            .filter(|l| !l.is_empty()),
    );
    b.push(Block::Bullets(
        parts.into_iter().map(|s| vec![Run::plain(s)]).collect(),
    ));

    // 6) capacities and balances
    b.push(Block::Chapter(
        "6) Prehľad kapacitných údajov a bilancií stavby alebo súboru stavieb".into(),
    ));
    let m2 = |v: f64| format!("{} m²", n(v, 2));
    let mut rows: Vec<(String, String)> = vec![];
    rows.push((
        "Celková plocha pozemku".into(),
        f.plot.map(m2).unwrap_or_else(|| FILL.into()),
    ));
    if f.existing > 0.0 {
        rows.push(("Zastavaná plocha navrhovanej stavby".into(), m2(f.built_up)));
        rows.push((
            "Zastavaná plocha jestvujúcich stavieb".into(),
            m2(f.existing),
        ));
        rows.push(("Zastavaná plocha spolu".into(), m2(f.built_total())));
    } else {
        rows.push(("Zastavaná plocha".into(), m2(f.built_up)));
    }
    let (_, usable) = crate::summary::living_and_usable(m);
    if usable > 0.0 {
        rows.push(("Úžitková plocha".into(), m2(usable)));
    }
    rows.push((
        "Spevnené plochy".into(),
        if f.paved_under > 0.005 {
            format!("{} (z toho pod stavbou {})", m2(f.paved), m2(f.paved_under))
        } else {
            m2(f.paved)
        },
    ));
    if let Some(plot) = f.plot {
        rows.push((
            "Plocha zelene (dopočítaná)".into(),
            m2((plot - f.covered()).max(0.0)),
        ));
    }
    rows.push((
        "Index zastavanosti".into(),
        f.coverage().map(|c| n(c, 3)).unwrap_or_else(|| FILL.into()),
    ));
    rows.push((
        "Koeficient zelene".into(),
        f.green().map(|g| n(g, 2)).unwrap_or_else(|| FILL.into()),
    ));
    rows.push((
        "Obostavaný priestor (STN 73 4055)".into(),
        format!("{} m³", n(f.volume, 1)),
    ));
    rows.push((
        "Podlažnosť (podzemné + nadzemné)".into(),
        format!("{} + {}", f.below, f.above),
    ));
    let units = match creabim_core::project::kind_code(&i.building_kind) {
        "1111" => "1".to_string(),
        code => {
            let said = match code {
                "1112" => "2".to_string(),
                "1113" => "3".to_string(),
                _ => FILL.into(),
            };
            cx.text("b.6.byty", "6) Počet bytových jednotiek", said)
        }
    };
    rows.push(("Počet bytových jednotiek".into(), units));
    b.push(Block::KeyValues(rows));
    // balances
    let mut bal: Vec<(String, String)> = vec![];
    match tzb::water_demand(m) {
        Some(w) => {
            bal.push((
                "Priemerná denná potreba vody Qp".into(),
                format!("{} l/deň", n(w.qp, 2)),
            ));
            bal.push((
                "Maximálna hodinová potreba vody Qh".into(),
                format!("{} l/s", n(w.qh / 3600.0, 4)),
            ));
            bal.push((
                "Ročná potreba vody Qrok".into(),
                format!("{} m³/rok", n(w.qr, 2)),
            ));
            bal.push((
                "Splaškové odpadové vody Qrok".into(),
                format!("{} m³/rok", n(w.sewage_qr, 2)),
            ));
        }
        None => bal.push(("Potreba vody".into(), fill("výpočet vodovodu – osoby"))),
    }
    if let Some(r) = tzb::roof_runoff(m) {
        bal.push((
            "Dažďové vody zo striech Q".into(),
            format!("{} l/s", n(r.q_ls, 2)),
        ));
    }
    match tzb::heat_loss(m) {
        Some(h) => bal.push((
            "Tepelná strata objektu ΦHL".into(),
            format!("{} W", thousands(h.phi_w)),
        )),
        None => bal.push((
            "Tepelná strata objektu".into(),
            fill("výpočet tepelných strát"),
        )),
    }
    let installed: f64 = tzb::element_values(m, "circuits")
        .iter()
        .filter_map(|(_, v)| tzb::value(v, "power"))
        .sum();
    bal.push((
        "Inštalovaný elektrický výkon Pi".into(),
        if installed > 0.0 {
            format!("{} kW", n(installed / 1000.0, 1))
        } else {
            fill("PD elektroinštalácie")
        },
    ));
    bal.push((
        "Súčasný príkon Ps".into(),
        cx.text(
            "b.6.ps",
            "6) Súčasný príkon Ps a koeficient súčasnosti",
            fill("PD elektroinštalácie"),
        ),
    ));
    b.push(Block::Heading("Bilancie".into()));
    b.push(Block::KeyValues(bal));

    // 7) the construction
    b.push(Block::Chapter(
        "7) Popis stavby alebo súboru stavieb".into(),
    ));
    b.push(Block::Sub("Urbanistická koncepcia".into()));
    let storeys = match f.above {
        1 => "jedným nadzemným podlažím".to_string(),
        k => format!("{k} nadzemnými podlažiami"),
    };
    b.extend(cx.blocks(
        "b.7.urb",
        "7) Urbanistická koncepcia",
        format!(
            "V súlade s existujúcou zástavbou a územným plánom obce je objekt riešený ako {} s \
             {storeys}. Osadenie objektu do daného územia je podriadené dostatočnými \
             odstupovými vzdialenosťami od susedných objektov v danom území, s dodržaním \
             všeobecných regulatívov.\n\nHlavný dopravný vstup na predmetný pozemok je riešený \
             {}.",
            lower_first(&cx.name()),
            fill("odkiaľ, cez akú komunikáciu a bránu")
        ),
    ));
    b.push(Block::Sub("Architektonické riešenie".into()));
    b.extend(cx.blocks(
        "b.7.arch",
        "7) Architektonické riešenie",
        format!(
            "Výškovo je objekt členený do {} nadzemného podlažia{}, ukončeného {roof_shape}{}. \
             {}",
            f.above,
            if f.below > 0 {
                format!(" a {} podzemného", f.below)
            } else {
                String::new()
            },
            if roof.is_empty() {
                String::new()
            } else {
                format!(" ({})", roof.join(", "))
            },
            plan_shape(cx).unwrap_or_else(|| fill("tvar objektu v pôdoryse"))
        ),
    ));
    b.push(Block::Sub("Stavebno-technické riešenie stavby".into()));
    b.push(Block::Minor("Základy".into()));
    b.push(p(foundations(cx)));
    // the soil the statics checked them with (George 2026-12-16: what
    // was assumed is prescribed, to be recalculated if not met)
    let soil = crate::statics::soil_text(cx.model);
    let has_soil = soil.is_some();
    if let Some(soil) = soil {
        b.extend(cx.blocks("b.7.zemina", "7) Základy – základová pôda", soil));
    }
    // the survey (or its absence) is said with the soil when it is given
    let survey = if has_soil {
        ""
    } else {
        "Inžiniersko-geologický a hydrogeologický prieskum nebol k dispozícii, pri zakladaní \
         sme sa riadili osobnou obhliadkou daného územia. "
    };
    b.extend(cx.blocks(
        "b.7.zaklady",
        "7) Základy – geológia a pokyny",
        format!(
            "{survey}Základové konštrukcie sú uspôsobené \
         daným základovým pomerom. Pri vyhĺbení jám pre základové konštrukcie a zistení \
         neúnosnej zeminy je potrebné základové pásy rozšíriť minimálne o 100 mm.\n\nPred \
         samotným zabetónovaním základových pásov je potrebné vynechať prestupy cez ne podľa \
         príslušných výkresov ZTI. Viď PD – časť profesie."
        ),
    ));
    b.push(Block::Minor("Murivá".into()));
    let walls = wall_types(cx);
    if walls.is_empty() {
        b.push(p(fill("steny – v modeli nie sú steny")));
    } else {
        b.push(Block::Bullets(
            walls
                .iter()
                .map(|(outer, name, layers, t)| {
                    vec![Run::plain(format!(
                        "{} {name}, hr. {} mm{}",
                        if *outer {
                            "Obvodové steny:"
                        } else {
                            "Vnútorné steny:"
                        },
                        n(t * 1000.0, 0),
                        if layers.is_empty() {
                            String::new()
                        } else {
                            format!(" ({layers})")
                        }
                    ))]
                })
                .collect(),
        ));
    }
    b.push(Block::Minor("Vodorovné konštrukcie".into()));
    let slabs = build_ups(cx, |k| matches!(k, ElementKind::Slab(_)));
    b.push(if slabs.is_empty() {
        p(fill("stropy a podlahy – v modeli nie sú dosky"))
    } else {
        Block::Bullets(slabs.into_iter().map(|s| vec![Run::plain(s)]).collect())
    });
    b.push(Block::Minor("Zastrešenie".into()));
    let roof_ups = build_ups(cx, |k| matches!(k, ElementKind::Roof(_)));
    if roof.is_empty() {
        b.push(p(fill("strecha – v modeli nie je strecha")));
    } else {
        let mut t = format!("Objekt je prestrešený – {}.", roof.join(", "));
        if !roof_ups.is_empty() {
            t += &format!(" Skladba strechy: {}.", roof_ups.join("; "));
        }
        b.push(p(t));
    }
    b.push(Block::Minor("Omietky a povrchové úpravy".into()));
    b.extend(cx.blocks(
        "b.7.omietky",
        "7) Omietky a povrchové úpravy",
        finishes(cx).unwrap_or_else(|| fill("fasádne omietky, sokel, vnútorné omietky, obklady")),
    ));
    b.push(Block::Sub("Konštrukcie a práce PSV".into()));
    b.push(Block::Minor("Výplne otvorov".into()));
    b.extend(cx.blocks(
        "b.7.vyplne",
        "7) Výplne otvorov",
        format!(
            "V objekte je navrhnutých {} okien a {} dverí: {}. Okná musia spĺňať Uw ≤ 0,60 \
             W/(m²·K), vonkajšie dvere Ud ≤ 0,65 W/(m²·K).\n\nPodrobné riešenie viď PD \
             Architektúry – Výpis okien a dverí.",
            f.windows,
            f.doors,
            joinery_words(cx).unwrap_or_else(|| fill("materiál a farba okien a dverí"))
        ),
    ));
    b.push(Block::Minor("Hydroizolácie".into()));
    let membranes = layers_of(
        cx,
        |k| matches!(k, ElementKind::Slab(_)),
        LayerFunction::Membrane,
    );
    b.extend(cx.blocks("b.7.hydro", "7) Hydroizolácie", {
        // the walls' own membranes and the walls they are in (a
        // plinth wall's foil), else the slab's is turned up the walls
        let mut walls_with: Vec<String> = vec![];
        let mut wall_mem: Vec<String> = vec![];
        for e in m.iter() {
            if !matches!(e.kind, ElementKind::Wall(_)) {
                continue;
            }
            let Some((ty, a)) = creabim_core::assembly_of(m, e) else {
                continue;
            };
            for l in a
                .layers
                .iter()
                .filter(|l| l.function == LayerFunction::Membrane)
            {
                let Some(mat) = l.material.and_then(|id| m.get(id)) else {
                    continue;
                };
                let s = format!("{} hr. {} mm", mat.name.trim(), n(l.thickness * 1000.0, 0));
                if !wall_mem.contains(&s) {
                    wall_mem.push(s);
                }
                let w = lower_first(
                    ty.name
                        .split_once(['–', '-'])
                        .map_or(ty.name.as_str(), |x| x.0)
                        .trim(),
                );
                if !walls_with.contains(&w) {
                    walls_with.push(w);
                }
            }
        }
        match (membranes.is_empty(), wall_mem.is_empty()) {
            (true, true) => fill("izolácia proti zemnej vlhkosti a radónu"),
            (false, true) => format!(
                "Izoláciu objektu proti zemnej vlhkosti a radónu bude tvoriť {}, ktorá \
                     bude vytiahnutá aj na obvodové murivo, a to minimálne 300 mm nad upravený \
                     terén.",
                tzb::and_list(&membranes)
            ),
            (slabs_none, false) => format!(
                "Izoláciu objektu proti zemnej vlhkosti a radónu bude tvoriť {}{} v \
                     skladbe stien ({}).",
                if slabs_none {
                    String::new()
                } else {
                    format!(
                        "{} v podlahe na teréne a ",
                        lower_first(&tzb::and_list(&membranes))
                    )
                },
                lower_first(&tzb::and_list(&wall_mem)),
                walls_with.join(", ")
            ),
        }
    }));
    b.push(Block::Minor("Tepelné a akustické izolácie".into()));
    let mut ins = vec![];
    for (label, list) in [
        (
            "Obvodové steny",
            layers_of(
                cx,
                |k| matches!(k, ElementKind::Wall(_)),
                LayerFunction::Insulation,
            ),
        ),
        (
            "Strecha",
            layers_of(
                cx,
                |k| matches!(k, ElementKind::Roof(_)),
                LayerFunction::Insulation,
            ),
        ),
        (
            "Stropy a podlahy",
            layers_of(
                cx,
                |k| matches!(k, ElementKind::Slab(_)),
                LayerFunction::Insulation,
            ),
        ),
        (
            "Podhľady",
            layers_of(
                cx,
                |k| matches!(k, ElementKind::Ceiling(_)),
                LayerFunction::Insulation,
            ),
        ),
    ] {
        if !list.is_empty() {
            ins.push(vec![Run::plain(format!("{label}: {}", list.join(", ")))]);
        }
    }
    b.push(if ins.is_empty() {
        p(fill("tepelné izolácie – v skladbách nie sú"))
    } else {
        Block::Bullets(ins)
    });
    let checks = r_checks(cx);
    if !checks.is_empty() {
        b.push(Block::Bullets(
            checks.into_iter().map(|c| vec![Run::plain(c)]).collect(),
        ));
    }
    b.push(Block::Minor("Oplotenie objektu".into()));
    b.extend(cx.blocks("b.7.oplotenie", "7) Oplotenie", fill("oplotenie pozemku")));

    // services: the technical reports' own paragraphs
    b.push(Block::Sub("Kanalizácia".into()));
    b.extend(super::zti::sewer(cx, false));
    b.extend(super::zti::rain(cx, false));
    b.push(Block::Sub("Vodovod".into()));
    b.extend(super::zti::water(cx, false));
    b.push(Block::Sub("Vykurovanie".into()));
    b.extend(super::vyk::heat_need(cx));
    b.extend(super::vyk::source(cx));
    b.extend(super::vyk::system(cx));
    b.push(Block::Sub("Elektroinštalácia a bleskozvod".into()));
    b.extend(cx.blocks(
        "b.7.eli",
        "7) Elektroinštalácia a bleskozvod",
        format!(
            "{}\n\nPodrobné riešenie viď PD elektroinštalácia.",
            fill("prípojka, inštalovaný a súčasný príkon, elektromer, stupeň zabezpečenia dodávky, LPS, uzemnenie")
        ),
    ));
    b.push(Block::Sub("Protipožiarna bezpečnosť".into()));
    let mut fire = vec![format!(
        "Protipožiarna bezpečnosť stavby je riešená v samostatnej časti {} Požiarna \
         bezpečnosť stavby (technická správa {} a výkresy).",
        creabim_core::project::annex_mark(&cx.info, "PBS").unwrap_or_else(|| "E".into()),
        crate::firereport::NUMBER
    )];
    if let Some(h) = crate::firezones::fire_height(m) {
        fire.push(format!(
            "Požiarna výška stavby je h = {} m.",
            n(h.height, 2)
        ));
    }
    b.extend(cx.blocks("b.7.pbs", "7) Protipožiarna bezpečnosť", fire.join(" ")));
    let town_in = town.clone();
    let name_lower = lower_first(&cx.name());
    for (title, key, text) in [
        (
            "Ochrana ovzdušia",
            "b.7.ovzdusie",
            "Riadi sa zákonom č. 146/2023 Z. z. o ochrane ovzdušia a o zmene a doplnení niektorých \
             zákonov a príslušných vykonávacích právnych predpisov k tomuto zákonu. Podľa \
             charakteru prevažne sa vyskytujúcich prác na stavbe sa stavenisko zaraďuje do malých \
             zdrojov znečisťovania ovzdušia, nakoľko sa na stavenisku neuvažuje s výrobou \
             čerstvého betónu nad 10 m³/hod. Bude tu však manipulácia so sypkými materiálmi a \
             zeminami, preto sa navrhuje pravidelné čistenie kolies vozidiel vychádzajúcich zo \
             staveniska na verejné komunikácie a čistenie komunikácie v okolí staveniska."
                .to_string(),
        ),
        (
            "Ochrana vôd",
            "b.7.vody",
            format!(
                "Riadi sa zákonom č. 364/2004 Z. z. o vodách (vodný zákon) a príslušnými \
                 vykonávacími predpismi, podľa ktorých zhotoviteľ stavby musí používať zariadenia, \
                 vhodné technologické postupy a zaobchádzať s nebezpečnými látkami takým \
                 spôsobom, aby sa zabránilo nežiaducemu zmiešaniu podzemných vôd s odpadovými \
                 vodami alebo s vodou z povrchového odtoku. Splaškové vody zo staveniska sa budú \
                 odvádzať do projektovanej kanalizácie.\n\n{}",
                match tzb::rain_destination(m) {
                    Some(d) => format!("Dažďové vody zo strešných rovín budú {d}."),
                    None => fill("odvedenie dažďových vôd zo strešných rovín"),
                }
            ),
        ),
        (
            "Ochrana zelene",
            "b.7.zelen",
            format!(
                "Riadi sa zákonom č. 543/2002 Z. z. o ochrane prírody a krajiny a príslušnými \
                 vykonávacími predpismi. Do stavebného pozemku nezasahujú žiadne chránené územia \
                 prírody alebo ich ochranné pásma, ani chránené stromy, vzácne a ohrozené druhy \
                 živočíchov a rastlín a ohrozené biotopy. Z hľadiska ochrany prírody a krajiny sa \
                 na územie dotknuté stavbou vzťahuje 1. stupeň ochrany v zmysle zákona o ochrane \
                 prírody a krajiny, ktorému sa neposkytuje územná ochrana.\n\n{}",
                fill("odstránenie drevín a krovín")
            ),
        ),
        (
            "Ochrana proti hluku",
            "b.7.hluk",
            format!(
                "Riadi sa zákonom č. 355/2007 Z. z. o ochrane, podpore a rozvoji verejného \
                 zdravia a vyhláškou MZ SR č. 549/2007 Z. z., ktorou sa ustanovujú podrobnosti o \
                 prípustných hodnotách hluku, infrazvuku a vibrácií a o požiadavkách na \
                 objektivizáciu hluku, infrazvuku a vibrácií v životnom prostredí.\n\nZdroje hluku: {}.\n\nZariadenia ako aj spôsob ich montáže budú \
                 použité tak, aby nebola v žiadnom prípade prekročená vyhláškou stanovená hladina \
                 hluku pre vnútorné prostredie. Pri kolaudácii sa predloží protokol z merania \
                 hluku zvukovo izolačných vlastností deliacich konštrukcií.",
                {
                    let mut v: Vec<String> = tzb::heat_units(m)
                        .iter()
                        .filter(|(u, ..)| creabim_core::catalogue::heat::is_hp_outdoor(u.kind))
                        .map(|_| "vonkajšia jednotka tepelného čerpadla vzduch–voda".to_string())
                        .collect();
                    v = tzb::counted(v);
                    v.extend(tzb::vent_units(m));
                    if v.is_empty() {
                        fill("zdroje hluku")
                    } else {
                        v.join(", ")
                    }
                }
            ),
        ),
        (
            "Denné osvetlenie",
            "b.7.osvetlenie",
            format!(
                "Kvantitatívnym parametrom hodnotenia denného osvetlenia je činiteľ dennej \
                 osvetlenosti. Je to relatívna veličina určená ako pomer vnútornej a vonkajšej \
                 horizontálnej osvetlenosti vyjadrený percentuálne na porovnávajúcej rovine. {}\n\n\
                 Ďalším hodnoteným parametrom je insolácia. {}",
                fill("výsledok posúdenia činiteľa dennej osvetlenosti"),
                fill("výsledok posúdenia insolácie")
            ),
        ),
        (
            "Vetranie",
            "b.7.vetranie",
            {
                let fans = tzb::vent_units(m);
                let ducts = ["VZP", "VZO", "VZC", "VZE"]
                    .iter()
                    .any(|c| !tzb::pipes(m, c).is_empty());
                let mut t = if ducts {
                    "Priestory budú vetrané nútene vzduchotechnickým zariadením podľa PD \
                     vzduchotechniky."
                        .to_string()
                } else {
                    "Priestory sa budú vetrať prirodzeným spôsobom aeráciou. Využívajú sa \
                     rozdielne hustoty teplého a studeného vzduchu."
                        .to_string()
                };
                if !fans.is_empty() {
                    t += &format!(" Nútené vetranie zabezpečujú: {}.", tzb::and_list(&fans));
                }
                t
            },
        ),
        (
            "Riešenie dopravy a spevnených plôch",
            "b.7.doprava",
            format!(
                "Riešený pozemok je priamo napojený na {}.\n\nPozemok riešeného objektu je \
                 uzatvorená časť, ktorá je dopravne pripojená na prístupovú komunikáciu. Z tejto \
                 obslužnej komunikácie je priamo zabezpečená dopravná obsluha k samotnému \
                 objektu. Spevnené plochy na pozemku majú {}. Počet parkovacích a odstavných \
                 stojísk podľa STN 73 6110:2024: {}.",
                fill("komunikáciu – názov, povrch, funkčná trieda"),
                m2(f.paved),
                fill("počet stojísk a výpočet")
            ),
        ),
        (
            "Starostlivosť o bezpečnosť práce",
            "b.7.bozp",
            "Na stavenisku budú realizované také bezpečnostné opatrenia, ktoré zaistia \
             organizačným alebo technickým spôsobom bezpečný výkon činnosti na stavenisku a jeho \
             okolí, ako aj bezpečnú prevádzku rozličných zariadení a mechanizmov. Návrhy \
             bezpečnostných opatrení sa riadia najmä:\n\n\
             - zákonom č. 124/2006 Z. z. o bezpečnosti a ochrane zdravia pri práci v znení neskorších predpisov,\n\
             - nariadením vlády č. 396/2006 Z. z. o minimálnych bezpečnostných a zdravotných požiadavkách na stavenisko,\n\
             - ustanoveniami vyhlášky č. 508/2009 Z. z. na zaistenie bezpečnosti a ochrany zdravia pri práci a bezpečnosti technických zariadení,\n\
             - nariadením vlády SR č. 387/2006 Z. z. o požiadavkách na zaistenie bezpečnostného a zdravotného označenia pri práci.\n\n\
             Na stavenisku sa okrem bežných rizík vyskytujú aj práce zaradené do skupiny prác s \
             osobitným nebezpečenstvom (najmä zemné práce a práce vo výškach), z čoho vyplýva \
             potreba zriadenia pomocných konštrukcií na ochranu osôb (ochranné lešenia, \
             oplotenie, osvetlenie a pod.). Všetci pracovníci zhotoviteľa stavby a \
             poddodávateľov musia byť pred začatím prác na stavbe náležite vyškolení o \
             bezpečnosti a ochrane zdravia pri práci a musia používať predpísané ochranné \
             prostriedky. Pred začatím zemných prác je potrebné vyznačiť všetky podzemné vedenia \
             inžinierskych sietí s udaním hĺbky ich uloženia a ochranných pásiem. Ak stavebné \
             práce na stavenisku bude vykonávať viac ako jedna právnická resp. fyzická osoba, \
             stavebník v zmysle nariadenia vlády SR č. 396/2006 Z. z. zabezpečí pred zriadením \
             staveniska vypracovanie plánu bezpečnosti a ochrany zdravia pri práci a \
             ustanovenie koordinátora dokumentácie, ako aj koordinátora bezpečnosti práce."
                .to_string(),
        ),
        (
            "Zariadenie civilnej ochrany",
            "b.7.co",
            format!(
                "Nie je potrebné budovanie vlastného úkrytu civilnej ochrany, pre tieto potreby \
                 bude využívaný niektorý z verejných úkrytov v danej lokalite obce {town_in}."
            ),
        ),
    ] {
        b.push(Block::Sub(title.into()));
        b.extend(cx.blocks(key, &format!("7) {title}"), text));
    }
    b.push(Block::Sub("Organizácia výstavby".into()));
    for (title, key, text) in [
        (
            "Koncepcia postupu výstavby",
            "b.7.ov.postup",
            format!(
                "Stavba ({name_lower}) bude realizovaná dodávateľským spôsobom. Stavenisko pre \
                 výstavbu bude odovzdané stavebníkom a prevzaté zhotoviteľom stavby v celom \
                 rozsahu a v jednom termíne. Pri odovzdaní staveniska zabezpečí stavebník \
                 vytýčenie hranice staveniska, výškových a smerových bodov, ako aj všetkých \
                 vyskytujúcich sa podzemných inžinierskych sietí nachádzajúcich sa na stavenisku. \
                 Zároveň sa určia miesta pre odber elektrickej energie a vody pre stavebné účely \
                 a miesto pre zaústenie odpadových vôd.\n\nPo prevzatí staveniska sa vybudujú \
                 rozvody elektrickej energie a vody. Následne sa pristúpi k výkopovým prácam. \
                 Zemné práce sa budú realizovať strojne. Steny výkopov sa zabezpečia proti \
                 zosunutiu. Výkopok bude zo stavebnej jamy vyvážaný na skládku pri objekte. Po \
                 úprave podložia sa kontinuálnou betonážou vyhotovia základové pásy a základová \
                 doska."
            ),
        ),
        (
            "Koncepcia zariadenia staveniska",
            "b.7.ov.zs",
            "Na stavenisku sa nenachádzajú objekty, ktoré by bolo možné využiť pre účely \
             zariadenia staveniska, preto pre kancelárie vedenia stavby, ako aj pre zabezpečenie \
             hygienických a sociálnych potrieb pracovníkov stavby sa navrhuje použiť priestorové \
             bunky. Počas výstavby bude stavenisko zabezpečené pred vstupom nepovolaných osôb \
             oplotením po obvode s výškou min. 1,8 m. Stavenisko bude počas výstavby prístupné z \
             priľahlej ulice. Pri vstupe na stavenisko sa osadí informačná tabuľa s \
             identifikačnými údajmi o stavbe a označením jej legalizácie, tabuľa s označením \
             „Nepovolaným vstup zakázaný“ a oznámenie, v ktorom je uvedený koordinátor \
             dokumentácie a koordinátor bezpečnosti podľa nariadenia vlády č. 396/2006 Z. z."
                .to_string(),
        ),
        (
            "Plochy pre skladovanie stavebných materiálov a zeminy",
            "b.7.ov.sklady",
            "Pre skladovanie stavebných materiálov je v mieste výstavby pomerne málo voľných \
             plôch. Preto sa bude stavebný materiál dovážať na stavbu len v takom množstve, v \
             akom sa materiál bezprostredne po dovoze zabuduje do objektu. Po výstavbe hrubej \
             stavby môže byť stavebný materiál skladovaný v priestore staveniska v prízemných \
             priestoroch objektu, ale len v takom množstve, aby nedošlo k preťaženiu konštrukcie. \
             Výkopok bude skladovaný na stavbe. Humusovitá zemina bude skladovaná na stavenisku a \
             bude použitá pri sadových úpravách."
                .to_string(),
        ),
        (
            "Dopravné riešenie",
            "b.7.ov.doprava",
            "Zásobovanie staveniska a stavby stavebným materiálom sa uvažuje z priľahlej ulice. \
             Odjazd zo staveniska je po tej istej trase. Pešia doprava nebude výstavbou ohrozená."
                .to_string(),
        ),
        (
            "Predpokladaný termín výstavby",
            "b.7.ov.termin",
            format!(
                "Predpokladaný termín začatia : {}\n\nPredpokladaný termín skončenia : {}",
                fill("mm/rrrr"),
                fill("mm/rrrr")
            ),
        ),
    ] {
        b.push(Block::Minor(title.into()));
        b.extend(cx.blocks(key, &format!("7) {title}"), text));
    }
    b.push(Block::Sub(
        "Projektové energetické hodnotenie stavby".into(),
    ));
    b.extend(cx.blocks(
        "b.7.peh",
        "7) Projektové energetické hodnotenie stavby",
        fill("energetická trieda – potreba tepla na vykurovanie, príprava TV, primárna energia"),
    ));

    // 8) environment
    b.push(Block::Chapter(
        "8) Vplyv stavby alebo súboru stavieb na životné prostredie a chránené záujmy v \
         dotknutom území"
            .into(),
    ));
    b.push(p(
        "Predmetná stavba nebude mať negatívny vplyv na životné prostredie.",
    ));
    b.push(p(
        "Počas stavebných prác je z hľadiska nakladania s odpadmi potrebné riadiť sa zákonom č. \
         79/2015 Z. z. o odpadoch v znení neskorších predpisov a príslušnými vykonávacími \
         predpismi (najmä vyhláškou MŽP SR č. 365/2015 Z. z., ktorou sa ustanovuje Katalóg \
         odpadov). Pri stavebných prácach možno očakávať nasledovný odpad, zatriedený do skupiny \
         17 – Stavebné odpady a odpady z demolácií:",
    ));
    let waste = [
        (
            "Betón, tehly, keramika",
            "17 01 07",
            "Zmesi betónu, tehál, škridiel, obkladového materiálu a keramiky iné ako uvedené v 17 01 06",
        ),
        ("Odrezky reziva", "17 02 01", "Drevo"),
        ("Zostatky z oceľových výstuží", "17 04 05", "Železo a oceľ"),
        (
            "Výkopová zemina",
            "17 05 06",
            "Výkopová zemina iná ako uvedená v 17 05 05",
        ),
        (
            "Zmiešaný odpad pri realizácii",
            "17 09 04",
            "Zmiešané odpady zo stavieb a demolácií iné ako uvedené v 17 09 01, 17 09 02 a 17 09 03",
        ),
    ];
    b.push(Block::Table {
        widths: vec![2300, 1100, 4300, 1200],
        header: vec![
            "Názov odpadu".into(),
            "Kód skupiny".into(),
            "Názov skupiny".into(),
            "Množstvo".into(),
        ],
        rows: waste
            .iter()
            .map(|(a, k, g)| TableRow {
                cells: vec![
                    a.to_string(),
                    k.to_string(),
                    g.to_string(),
                    cx.text(
                        &format!("b.8.{}", k.replace(' ', "")),
                        &format!("8) Množstvo odpadu {k}"),
                        FILL.into(),
                    ),
                ],
                group: false,
            })
            .collect(),
    });
    b.push(p(
        "Odpady vzniknuté pri stavebnej činnosti je potrebné na stavenisku dočasne uložiť na \
         vyhradenom mieste, roztriediť podľa druhu a následne odviezť na skládku odpadu, ktorú \
         upresní investor. Všetky odpady vzniknuté pri bežných stavebných prácach spadajú do \
         kategórie O (ostatné odpady); prípadný vznik odpadu kategórie N (nebezpečný) je \
         potrebné bezodkladne hlásiť príslušnému úradu. Evidované typy a množstvá odpadov je \
         potrebné predložiť pri kolaudačnom konaní.",
    ));

    // 9) cost
    b.push(Block::Chapter(
        "9) Predpokladané celkové náklady stavby alebo súboru stavieb".into(),
    ));
    b.push(Block::Bullets(vec![vec![
        Run::plain("Predpokladaný stavebný náklad : "),
        Run::bold(cx.text(
            "b.9",
            "9) Predpokladaný stavebný náklad (eur)",
            fill("suma eur"),
        )),
    ]]));
    b.push(Block::Signature {
        place_date: String::new(),
        name: cx.signer(None),
    });
    Doc {
        look: Look::Modern,
        header: cx.modern_header(),
        blocks: b,
    }
}
