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
    let footing_kind = {
        use creabim_core::footing::FootingKind;
        let ks: Vec<_> = m
            .iter()
            .filter_map(|e| match &e.kind {
                ElementKind::Footing(f) => Some(f.kind),
                _ => None,
            })
            .collect();
        if ks.contains(&FootingKind::Pile) {
            "pilótach".to_string()
        } else if ks.contains(&FootingKind::Strip) && ks.contains(&FootingKind::Pad) {
            "betónových základových pásoch a pätkách".into()
        } else if ks.contains(&FootingKind::Strip) {
            "betónových základových pásoch".into()
        } else if ks.contains(&FootingKind::Pad) {
            "základových pätkách".into()
        } else {
            fill("založenie")
        }
    };
    let roof_shape = m
        .iter()
        .find_map(|e| match &e.kind {
            ElementKind::Roof(r) => Some(format!("{} strechou", roof_words(r.shape))),
            _ => None,
        })
        .unwrap_or_else(|| fill("zastrešenie"));
    let use_ = if i.building_use.trim().is_empty() {
        fill("účel")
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
            fill("murovaným / dreveným"),
            fill("spevnené plochy a oplotenie"),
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
                " Navrhovaná stavba má index zastavanosti {} a koeficient zelene na hodnote {}.",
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
    rows.push(("Zastavaná plocha".into(), m2(f.built_up)));
    let (_, usable) = crate::summary::living_and_usable(m);
    if usable > 0.0 {
        rows.push(("Úžitková plocha".into(), m2(usable)));
    }
    rows.push(("Spevnené plochy".into(), m2(f.paved)));
    if let Some(plot) = f.plot {
        rows.push((
            "Plocha zelene (dopočítaná)".into(),
            m2((plot - f.built_up - f.paved).max(0.0)),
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
    let units = if i.building_kind.trim().starts_with("1111") {
        "1".to_string()
    } else {
        cx.text("b.6.byty", "6) Počet bytových jednotiek", FILL.into())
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
    if let Some((_, q)) = tzb::roof_runoff(m) {
        bal.push((
            "Dažďové vody zo striech Q".into(),
            format!("{} l/s", n(q, 2)),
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
            fill("tvar objektu v pôdoryse")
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
        fill("fasádne omietky, sokel, vnútorné omietky, obklady, kovania"),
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
            fill("materiál a farba okien a dverí")
        ),
    ));
    b.push(Block::Minor("Hydroizolácie".into()));
    let membranes = layers_of(
        cx,
        |k| matches!(k, ElementKind::Slab(_)),
        LayerFunction::Membrane,
    );
    b.extend(cx.blocks(
        "b.7.hydro",
        "7) Hydroizolácie",
        if membranes.is_empty() {
            fill("izolácia proti zemnej vlhkosti a radónu")
        } else {
            format!(
                "Izoláciu objektu proti zemnej vlhkosti a radónu bude tvoriť {}, ktorá bude \
                 vytiahnutá aj na obvodové murivo, a to minimálne 300 mm nad upravený terén.",
                tzb::and_list(&membranes)
            )
        },
    ));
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
                fill("odvedenie dažďových vôd zo strešných rovín")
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
                        .map(|(_, e, _)| format!("vonkajšia jednotka tepelného čerpadla {}", tzb::object_name(e)))
                        .collect();
                    v.push(fill("ďalšie zdroje hluku"));
                    v.join(", ")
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
                let fans: Vec<String> = tzb::objects(m)
                    .into_iter()
                    .filter(|(_, _, t)| {
                        let k = tzb::catalogue_key(*t);
                        k.contains("fan") || k.contains("ventil") || k.contains("rekuper") || k.contains("atrea") || k.contains("td-")
                    })
                    .map(|(e, ..)| tzb::object_name(e))
                    .collect();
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
                    t += &format!(
                        " Nútené odvetranie zabezpečujú: {}.",
                        tzb::and_list(&tzb::counted(fans))
                    );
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
