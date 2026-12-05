//! The fire safety check of a project (PBS concept step 1, George
//! 2026-12-03): one list of what the model fails, what data it lacks and
//! which norm the program has not got, gathered from the fire
//! calculations, with the fire equipment the decree 94/2004 Z. z. asks of
//! the kind of building (§ 87 SHZ, § 88 EPS, § 90 voice alarm) checked
//! against the project's setup.
//!
//! Every requirement cited here is the decree's own wording as supplied
//! by George (pbs/vyhlaska-94-2004); what needs a table or a procedure the
//! program does not have is listed as such, never guessed.

use creabim_core::firesetup::{FireSetup, Kind, Regime};
use creabim_core::words::tr;
use creabim_core::{ElementId, ElementKind, Model};

/// How a finding stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Verdict {
    /// The model does not meet the requirement.
    Fails,
    /// A value the check needs is not given.
    NeedsInput,
    /// The norm or its table is not in the program or the project.
    NeedsNorm,
    Complies,
    /// Not a check: what the project goes by.
    Info,
}

impl Verdict {
    pub fn label(self) -> &'static str {
        match self {
            Verdict::Fails => "fails",
            Verdict::NeedsInput => "data missing",
            Verdict::NeedsNorm => "norm missing",
            Verdict::Complies => "complies",
            Verdict::Info => "information",
        }
    }
}

/// The part of the check a finding comes from, in the order they run.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Step {
    Setup,
    Equipment,
    Zones,
    Walls,
    Doors,
    Penetrations,
}

impl Step {
    pub fn label(self) -> &'static str {
        match self {
            Step::Setup => "Project",
            Step::Equipment => "Fire equipment",
            Step::Zones => "Fire zones",
            Step::Walls => "Outer walls",
            Step::Doors => "Doors",
            Step::Penetrations => "Penetrations",
        }
    }
}

/// One row of the check.
#[derive(Clone, Debug, PartialEq)]
pub struct Finding {
    pub step: Step,
    pub verdict: Verdict,
    /// The element to show; none for the project as a whole.
    pub element: Option<ElementId>,
    /// What is checked, what is asked, what the model has.
    pub what: String,
    pub need: String,
    pub have: String,
    /// The article it rests on: "vyhl. 94/2004 § 88 ods. 1 písm. c)".
    pub article: String,
}

impl Finding {
    fn new(step: Step, verdict: Verdict, what: String) -> Finding {
        Finding {
            step,
            verdict,
            element: None,
            what,
            need: String::new(),
            have: String::new(),
            article: String::new(),
        }
    }

    fn at(mut self, id: ElementId) -> Finding {
        self.element = Some(id);
        self
    }

    fn need(mut self, s: impl Into<String>) -> Finding {
        self.need = s.into();
        self
    }

    fn have(mut self, s: impl Into<String>) -> Finding {
        self.have = s.into();
        self
    }

    fn article(mut self, s: &str) -> Finding {
        self.article = s.into();
        self
    }
}

/// The project's setup; the default where it has none.
pub fn setup(model: &Model) -> FireSetup {
    model
        .project_info()
        .map(|p| p.1.fire_setup.clone())
        .unwrap_or_default()
}

/// The persons the check counts with (STN 92 0241 through the project's
/// occupancy table): the building's, those in storeys under ground, and
/// whether the table is there at all.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Persons {
    pub total: u32,
    pub below: u32,
    pub table: bool,
}

pub fn persons(model: &Model) -> Persons {
    let rooms = crate::occupancy::rooms(model);
    let first = crate::firezones::fire_height(model).and_then(|h| level_elevation(model, h.first));
    let mut p = Persons {
        table: crate::occupancy::table(model).is_some(),
        ..Default::default()
    };
    for r in &rooms {
        let n = r.persons.unwrap_or(0);
        p.total += n;
        let level = match model.get(r.room).map(|e| &e.kind) {
            Some(ElementKind::Room(room)) => level_elevation(model, room.level),
            _ => None,
        };
        if let (Some(l), Some(f)) = (level, first) {
            if l < f - 1e-9 {
                p.below += n;
            }
        }
    }
    p
}

fn level_elevation(model: &Model, id: ElementId) -> Option<f64> {
    match model.get(id).map(|e| &e.kind) {
        Some(ElementKind::Level(l)) => Some(l.elevation),
        _ => None,
    }
}

/// A requirement of fire equipment found to apply, and why.
#[derive(Clone, Debug, PartialEq)]
struct Need {
    why: String,
    article: &'static str,
}

/// The whole check.
pub fn check(model: &Model) -> Vec<Finding> {
    let s = setup(model);
    let mut out = vec![];
    setup_rows(model, &s, &mut out);
    equipment(model, &s, &mut out);
    zones(model, &mut out);
    walls(model, &mut out);
    faces(model, &mut out);
    distances(model, &mut out);
    doors(model, &mut out);
    penetrations(model, &mut out);
    out.sort_by_key(|f| f.step);
    out
}

fn setup_rows(model: &Model, s: &FireSetup, out: &mut Vec<Finding>) {
    let regime = s.regime();
    out.push(
        Finding::new(Step::Setup, Verdict::Info, tr("Rules the project follows"))
            .have(tr(regime.label()))
            .article("vyhl. 94/2004 § 98 ods. 2"),
    );
    if regime.by_old_norm() {
        out.push(
            Finding::new(
                Step::Setup,
                Verdict::NeedsNorm,
                tr("The change's own procedure (groups I to III, eased requirements) is not in the program yet: the rows below are by the rules for a new building and only informative"),
            )
            .article(if regime == Regime::Change0834 {
                "STN 73 0834"
            } else {
                "STN 73 0802"
            }),
        );
    }
    if s.work == creabim_core::firesetup::Work::Change {
        out.push(
            Finding::new(
                Step::Setup,
                Verdict::Info,
                tr("A change must not lower the fire safety of the building or of its part, the safety of persons, nor hinder the fire brigade"),
            )
            .article("vyhl. 94/2004 § 98 ods. 1"),
        );
    }
    let system = model
        .project_info()
        .map(|p| p.1.fire_system.trim().to_string())
        .unwrap_or_default();
    if system.is_empty() {
        out.push(
            Finding::new(
                Step::Setup,
                Verdict::NeedsInput,
                tr("Structural system for fire"),
            )
            .need(tr("choose it in Project information, Fire safety"))
            .have(tr(
                "not chosen: the calculations take it as non-combustible",
            ))
            .article("STN 92 0201-2, 2.6"),
        );
    }
    grade_rows(model, s, out);
    match s.kind {
        Kind::Unset => out.push(
            Finding::new(Step::Setup, Verdict::NeedsInput, tr("Kind of building"))
                .need(tr("choose it in Project information, Fire safety")),
        ),
        k => {
            out.push(
                Finding::new(Step::Setup, Verdict::Info, tr("Kind of building"))
                    .have(tr(k.label())),
            );
            if k == Kind::HousingA {
                out.push(
                    Finding::new(
                        Step::Setup,
                        Verdict::Info,
                        tr("A group A building may be one fire zone, except the spaces of annex 1 in it"),
                    )
                    .article("vyhl. 94/2004 § 94 ods. 4"),
                );
            }
        }
    }
}

/// How the grades (SPB) are found, shown, and a rule of the parameter
/// tables that does not fit the kind of building asked about: the rule
/// is kept in the application's tables, so a family house's "grade I"
/// would otherwise carry over to the next project unseen (audit
/// 2026-12-04).
fn grade_rows(model: &Model, s: &FireSetup, out: &mut Vec<Finding>) {
    let Some((given, rule)) = crate::firegrade::grade_rule(model) else {
        return;
    };
    let how = match (given, rule) {
        (Some(g), _) => format!(
            "{} {}",
            tr("given by the designer in the parameter tables:"),
            creabim_core::firecode::roman(g)
        ),
        (None, 1) => tr(
            "grade I for every zone (dwellings and lodging of group A, single garages of group 1)",
        ),
        (None, 3) => tr("table 3 (dwellings and lodging of group B)"),
        (None, _) => tr("table 2 (non-production buildings)"),
    };
    out.push(
        Finding::new(
            Step::Setup,
            Verdict::Info,
            tr("How the fire safety grades are found"),
        )
        .have(how.clone())
        .article("STN 92 0201-2, 3.3 až 3.5"),
    );
    let fits = match (given, rule) {
        (Some(_), _) => true,
        (None, 1) => matches!(s.kind, Kind::Unset | Kind::HousingA | Kind::Garage),
        (None, 3) => matches!(
            s.kind,
            Kind::Unset | Kind::HousingB | Kind::Lodging | Kind::Hotel
        ),
        (None, _) => !matches!(s.kind, Kind::HousingA),
    };
    if !fits {
        out.push(
            Finding::new(
                Step::Setup,
                Verdict::NeedsInput,
                tr("The rule for the fire safety grades does not fit the kind of building"),
            )
            .need(tr("set fire_grade rule in Fire calculation parameters"))
            .have(format!("{} / {}", how, tr(s.kind.label())))
            .article("STN 92 0201-2, 3.3 až 3.5"),
        );
    }
}

/// § 87, § 88 and § 90 against what the setup says the building has.
fn equipment(model: &Model, s: &FireSetup, out: &mut Vec<Finding>) {
    if s.kind == Kind::Unset {
        return;
    }
    let p = persons(model);
    let height = crate::firezones::fire_height(model);
    let h = height.as_ref().map_or(0.0, |h| h.height);
    let above = height.as_ref().map_or(0, |h| h.above);
    let largest_zone = crate::firezones::zones(model)
        .iter()
        .map(|z| z.area)
        .fold(0.0, f64::max);
    let system = model
        .project_info()
        .map(|i| i.1.fire_system.trim().to_string())
        .unwrap_or_default();
    let combustible = !system.is_empty() && system != "N";
    let persons_known = p.table;
    let unknown_persons = |out: &mut Vec<Finding>, article: &'static str| {
        out.push(
            Finding::new(
                Step::Equipment,
                Verdict::NeedsNorm,
                tr("Number of persons: the occupancy table of STN 92 0241 is not in the project"),
            )
            .article(article),
        );
    };
    let n = |v: f64| num(v, 1);

    // § 87 (4), (5): fixed extinguishing
    let mut shz: Vec<Need> = vec![];
    match s.kind {
        Kind::Hotel | Kind::Lodging | Kind::HealthBeds if !persons_known => {
            unknown_persons(out, "vyhl. 94/2004 § 87 ods. 4")
        }
        Kind::Hotel if p.total > 300 => shz.push(Need {
            why: format!("{} {} > 300", tr("lodging part of a hotel, persons"), p.total),
            article: "vyhl. 94/2004 § 87 ods. 4 písm. a)",
        }),
        Kind::Lodging if p.total > 500 => shz.push(Need {
            why: format!("{} {} > 500", tr("lodging part, persons"), p.total),
            article: "vyhl. 94/2004 § 87 ods. 4 písm. b)",
        }),
        Kind::HealthBeds if p.total > 800 => shz.push(Need {
            why: format!("{} {} > 800", tr("bed part of a health care building, persons"), p.total),
            article: "vyhl. 94/2004 § 87 ods. 4 písm. c)",
        }),
        Kind::Exhibition if largest_zone > 5000.0 => shz.push(Need {
            why: format!("{} {} m² > 5 000 m²", tr("fire zone of an exhibition hall"), n(largest_zone)),
            article: "vyhl. 94/2004 § 87 ods. 4 písm. d)",
        }),
        Kind::Shop if largest_zone > 1000.0 => {
            if above == 1 && largest_zone <= 2000.0 {
                out.push(
                    Finding::new(
                        Step::Equipment,
                        Verdict::NeedsNorm,
                        format!(
                            "{} ({} m²)",
                            tr("Fixed extinguishing of shop spaces over 1 000 m² is not needed in a one-storey building up to 2 000 m² if the evacuation takes at most 90 % of the allowed time: the evacuation time is not in the program yet"),
                            n(largest_zone)
                        ),
                    )
                    .article("vyhl. 94/2004 § 87 ods. 4 písm. e)"),
                );
            } else {
                shz.push(Need {
                    why: format!("{} {} m² > 1 000 m²", tr("fire zone of shop spaces"), n(largest_zone)),
                    article: "vyhl. 94/2004 § 87 ods. 4 písm. e)",
                });
            }
        }
        Kind::StoreOneStorey => out.push(
            Finding::new(
                Step::Equipment,
                Verdict::NeedsNorm,
                tr("EPS, fixed extinguishing and smoke and heat exhaust of a store by the index of stored materials and of economic risk (annex 13): not in the program yet"),
            )
            .article("vyhl. 94/2004 § 87 ods. 1 a 2, príl. 13"),
        ),
        _ => {}
    }
    if s.kind.non_production() && h > 60.0 {
        shz.push(Need {
            why: format!(
                "{} {} m > 60 m",
                tr("non-production building, fire height"),
                n(h)
            ),
            article: "vyhl. 94/2004 § 87 ods. 5",
        });
    }

    // § 88: electric fire alarm
    let mut eps: Vec<Need> = vec![];
    if s.kind.lodges() {
        if !persons_known {
            unknown_persons(out, "vyhl. 94/2004 § 88 ods. 1 písm. a), b)");
        } else if combustible && p.total > 20 {
            eps.push(Need {
                why: format!(
                    "{} {} > 20, {}",
                    tr("lodging, persons"),
                    p.total,
                    tr("structure mixed or combustible")
                ),
                article: "vyhl. 94/2004 § 88 ods. 1 písm. a)",
            });
        } else if !combustible && p.total > 50 {
            eps.push(Need {
                why: format!(
                    "{} {} > 50, {}",
                    tr("lodging, persons"),
                    p.total,
                    tr("structure non-combustible")
                ),
                article: "vyhl. 94/2004 § 88 ods. 1 písm. b)",
            });
        }
    }
    if s.kind == Kind::HealthBeds {
        eps.push(Need {
            why: tr("health care building with beds"),
            article: "vyhl. 94/2004 § 88 ods. 1 písm. c)",
        });
    }
    if s.kind == Kind::Assembly {
        eps.push(Need {
            why: tr("indoor assembly space"),
            article: "vyhl. 94/2004 § 88 ods. 1 písm. d)",
        });
    }
    if p.below > 20 {
        eps.push(Need {
            why: format!(
                "{} {} > 20",
                tr("persons staying in underground storeys"),
                p.below
            ),
            article: "vyhl. 94/2004 § 88 ods. 2",
        });
    }
    if s.kind.non_production() && h > 45.0 {
        eps.push(Need {
            why: format!(
                "{} {} m > 45 m",
                tr("non-production building, fire height"),
                n(h)
            ),
            article: "vyhl. 94/2004 § 88 ods. 3",
        });
    }
    if s.kind == Kind::Garage {
        match s.garage_places {
            None => out.push(
                Finding::new(
                    Step::Equipment,
                    Verdict::NeedsInput,
                    tr("Places for vehicles in the garage"),
                )
                .need(tr("give them in Project information, Fire safety"))
                .article("vyhl. 94/2004 § 88 ods. 4"),
            ),
            Some(v) if v > 50 => eps.push(Need {
                why: format!("{} {} > 50", tr("collective garage, vehicles"), v),
                article: "vyhl. 94/2004 § 88 ods. 4",
            }),
            _ => {}
        }
    }

    // § 90 (1): voice alarm
    let mut voice: Vec<Need> = vec![];
    if s.kind == Kind::Assembly {
        voice.push(Need {
            why: tr("assembly spaces"),
            article: "vyhl. 94/2004 § 90 ods. 1 písm. a)",
        });
    }
    if eps
        .iter()
        .any(|e| e.article.contains("§ 88 ods. 1") || e.article.contains("§ 88 ods. 2"))
    {
        voice.push(Need {
            why: tr("a building of § 88 (1) or (2)"),
            article: "vyhl. 94/2004 § 90 ods. 1 písm. b)",
        });
    }
    if !matches!(s.kind, Kind::HousingA | Kind::HousingB) && persons_known && p.total > 200 {
        voice.push(Need {
            why: format!("{} {} > 200", tr("persons"), p.total),
            article: "vyhl. 94/2004 § 90 ods. 1 písm. d)",
        });
    }

    let shz_needed = !shz.is_empty();
    let row = |what: &str, needs: &[Need], has: bool, replaced: bool, out: &mut Vec<Finding>| {
        for need in needs {
            let verdict = if has || replaced {
                Verdict::Complies
            } else {
                Verdict::Fails
            };
            let have = if has {
                tr("designed")
            } else if replaced {
                tr("replaced by fixed extinguishing (§ 88 (5))")
            } else {
                tr("not designed")
            };
            out.push(
                Finding::new(Step::Equipment, verdict, tr(what))
                    .need(need.why.clone())
                    .have(have)
                    .article(need.article),
            );
        }
    };
    row("Fixed extinguishing (SHZ)", &shz, s.shz, false, out);
    // § 88 (5): SHZ may stand for EPS only where it is not asked as well
    row(
        "Electric fire alarm (EPS)",
        &eps,
        s.eps,
        s.shz && !shz_needed,
        out,
    );
    row("Voice fire alarm", &voice, s.voice, false, out);
    if shz.is_empty() && eps.is_empty() && voice.is_empty() {
        out.push(
            Finding::new(
                Step::Equipment,
                Verdict::Complies,
                tr("EPS, fixed extinguishing and voice alarm: the decree asks none of this building"),
            )
            .need(format!(
                "{} {}, {} {} m",
                tr("persons"),
                if persons_known { p.total.to_string() } else { "–".into() },
                tr("fire height"),
                n(h)
            ))
            .article("vyhl. 94/2004 § 87, § 88, § 90"),
        );
    }
}

fn zones(model: &Model, out: &mut Vec<Finding>) {
    let mut unzoned = 0;
    for e in model.iter() {
        if let ElementKind::Room(r) = &e.kind {
            if r.fire_zone.trim().is_empty() {
                unzoned += 1;
                out.push(
                    Finding::new(
                        Step::Zones,
                        Verdict::NeedsInput,
                        format!("{} {}", tr("Room"), room_name(r, &e.name)),
                    )
                    .at(e.id)
                    .need(tr("the code of its fire zone")),
                );
            }
        }
    }
    let _ = unzoned;
    let risks = crate::firerisk::zones(model);
    codes(model, &risks, out);
    for z in risks {
        for &room in &z.unlisted {
            let name = match model.get(room).map(|e| (&e.kind, &e.name)) {
                Some((ElementKind::Room(r), n)) => room_name(r, n),
                _ => String::new(),
            };
            out.push(
                Finding::new(
                    Step::Zones,
                    Verdict::NeedsInput,
                    format!("{} {}", tr("Room"), name),
                )
                .at(room)
                .need(tr("its item of the fire load table (annex A)"))
                .have(tr("none: taken as the remaining corridor area (4.2.5)"))
                .article("STN 92 0201-1, 4.2.3"),
            );
        }
        for (room, parts) in &z.ps_assumed {
            let name = match model.get(*room).map(|e| (&e.kind, &e.name)) {
                Some((ElementKind::Room(r), n)) => room_name(r, n),
                _ => String::new(),
            };
            let parts: Vec<String> = parts
                .iter()
                .map(|p| match *p {
                    "windows" => tr("windows"),
                    "doors" => tr("doors"),
                    _ => tr("floor"),
                })
                .collect();
            out.push(
                Finding::new(
                    Step::Zones,
                    Verdict::NeedsInput,
                    format!("{} {}: {}", tr("Room"), name, tr("fixed fire load ps")),
                )
                .at(*room)
                .need(format!(
                    "{}: {}",
                    tr("the reaction to fire class of the material of its"),
                    parts.join(", ")
                ))
                .have(tr("none: taken as combustible, table 1 counted"))
                .article("STN 92 0201-1, 4.3.1, tab. 1"),
            );
        }
        for m in &z.missing {
            out.push(
                Finding::new(
                    Step::Zones,
                    Verdict::NeedsNorm,
                    format!("{} {}", tr("Fire zone"), z.code),
                )
                .at(z.first)
                .need(format!("{} {m}", tr("table")))
                .article("STN 92 0201-1"),
            );
        }
        if z.too_large() {
            out.push(
                Finding::new(
                    Step::Zones,
                    Verdict::Fails,
                    format!("{} {}", tr("Fire zone"), z.code),
                )
                .at(z.first)
                .need(format!(
                    "{} {} m²",
                    tr("fire storey at most"),
                    num(z.smax.unwrap_or(0.0), 0)
                ))
                .have(format!("{} m²", num(z.storey_area, 1)))
                .article("STN 92 0201-1"),
            );
        }
        if z.too_tall() {
            out.push(
                Finding::new(
                    Step::Zones,
                    Verdict::Fails,
                    format!("{} {}", tr("Fire zone"), z.code),
                )
                .at(z.first)
                .need(format!(
                    "{} {}",
                    tr("fire storeys at most"),
                    z.storeys_max.unwrap_or(0)
                ))
                .have(z.storeys.to_string())
                .article("STN 92 0201-1"),
            );
        }
    }
}

/// Where the zone codes' form comes from (George 2026-12-04: the
/// marking of ČSN 01 3495 as tzb-info.cz describes it).
const CODE_FORM: &str = "ČSN 01 3495 (tzb-info.cz, Požární úseky 6.3)";
/// Where the drawings are asked for the zone's marking with its grade.
const CODE_GRADE: &str = "vyhl. 251/2025 príl. 2 časť II písm. b) bod 1";

/// The zones' codes: read as `N01.01-II`, the grade in the code the one
/// worked out, the storeys in the code those its rooms stand on, and no
/// number given to two zones.
fn codes(model: &Model, risks: &[crate::firerisk::ZoneRisk], out: &mut Vec<Finding>) {
    use creabim_core::firecode::{self, roman, Storey};
    use std::collections::BTreeMap;
    let ranks: std::collections::HashMap<ElementId, i64> =
        crate::firezones::storey_ranks(model).into_iter().collect();
    // each code: its first room and the storeys of its rooms
    let mut zones: BTreeMap<String, (ElementId, Vec<i64>)> = BTreeMap::new();
    for e in model.iter() {
        if let ElementKind::Room(r) = &e.kind {
            let code = r.fire_zone.trim();
            if code.is_empty() || code == "-" {
                continue;
            }
            let z = zones.entry(code.to_string()).or_insert((e.id, vec![]));
            if let Some(&k) = ranks.get(&r.level) {
                z.1.push(k);
            }
        }
    }
    let mut places: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (code, (first, storeys)) in &zones {
        let what = format!("{} {code}", tr("Fire zone"));
        let Some(c) = firecode::parse(code) else {
            out.push(
                Finding::new(Step::Zones, Verdict::Fails, what)
                    .at(*first)
                    .need(tr("a code like N01.01-II: N above or P under ground, storey, dot, number, dash, grade"))
                    .have(code.clone())
                    .article(CODE_FORM),
            );
            continue;
        };
        places.entry(c.place()).or_default().push(code.clone());
        // the storeys its rooms stand on
        if let (Some(lo), Some(hi)) = (storeys.iter().min(), storeys.iter().max()) {
            let (a, b) = c.span();
            if (a.rank(), b.rank()) != (*lo, *hi) {
                let span = |a: Storey, b: Storey| {
                    if a == b {
                        a.to_string()
                    } else {
                        format!("{a}/{b}")
                    }
                };
                out.push(
                    Finding::new(Step::Zones, Verdict::Fails, what.clone())
                        .at(*first)
                        .need(format!(
                            "{} {}",
                            tr("storeys of its rooms"),
                            span(Storey::of_rank(*lo), Storey::of_rank(*hi))
                        ))
                        .have(format!("{} {}", tr("in the code"), span(a, b)))
                        .article(CODE_FORM),
                );
            }
        }
        // its grade
        let worked = crate::fireexposure::zone_grade(model, risks, code);
        match (c.grade, worked) {
            // worked out: the drawings write it after the code (George
            // 2026-12-04: "veď my to počítame")
            (None, Some(w)) => out.push(
                Finding::new(Step::Zones, Verdict::Complies, what.clone())
                    .at(*first)
                    .need(format!("{} {}", tr("fire safety grade"), roman(w)))
                    .have(format!(
                        "{}: {}",
                        tr("worked out, the drawings add it to the code"),
                        {
                            let mut c = c.clone();
                            c.grade = Some(w);
                            c
                        }
                    ))
                    .article(CODE_GRADE),
            ),
            (None, None) => out.push(
                Finding::new(Step::Zones, Verdict::NeedsInput, what.clone())
                    .at(*first)
                    .need(tr(
                        "its fire safety grade: worked out from pv once the zone's data are in",
                    ))
                    .have(tr("no grade"))
                    .article(CODE_GRADE),
            ),
            (Some(g), Some(w)) if g == w => out.push(
                Finding::new(Step::Zones, Verdict::Complies, what.clone())
                    .at(*first)
                    .need(format!("{} {}", tr("fire safety grade"), roman(w)))
                    .have(format!("{} {}", tr("in the code"), roman(g)))
                    .article("STN 92 0201-1"),
            ),
            // a higher grade than worked out is the designer's, on the
            // safe side; a lower one fails
            (Some(g), Some(w)) => out.push(
                Finding::new(
                    Step::Zones,
                    if g > w { Verdict::Info } else { Verdict::Fails },
                    what.clone(),
                )
                .at(*first)
                .need(format!("{} {}", tr("fire safety grade"), roman(w)))
                .have(format!("{} {}", tr("in the code"), roman(g)))
                .article("STN 92 0201-1"),
            ),
            _ => {}
        }
    }
    // one number on a storey for one zone
    for (place, codes) in places {
        if codes.len() > 1 {
            out.push(
                Finding::new(
                    Step::Zones,
                    Verdict::Fails,
                    format!("{} {place}", tr("Fire zone")),
                )
                .at(zones[&codes[0]].0)
                .need(tr("one number for one zone"))
                .have(codes.join(", "))
                .article(CODE_FORM),
            );
        }
    }
}

/// A number the Slovak way with `d` decimals: "1 234,5".
fn num(v: f64, d: usize) -> String {
    let s = format!("{v:.d$}");
    let (int, frac) = match s.split_once('.') {
        Some((i, f)) => (i.to_string(), Some(f.to_string())),
        None => (s.clone(), None),
    };
    let neg = int.starts_with('-');
    let digits: Vec<char> = int.trim_start_matches('-').chars().collect();
    let mut grouped = String::new();
    for (i, c) in digits.iter().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            grouped.push(' ');
        }
        grouped.push(*c);
    }
    let mut out = if neg { format!("-{grouped}") } else { grouped };
    if let Some(f) = frac {
        out += ",";
        out += &f;
    }
    out
}

fn room_name(r: &creabim_core::Room, name: &str) -> String {
    let n = r.number.trim();
    if n.is_empty() {
        name.to_string()
    } else {
        format!("{n} {name}")
    }
}

fn walls(model: &Model, out: &mut Vec<Finding>) {
    use crate::firegrade::WallVerdict as V;
    for w in crate::fireexposure::failing_walls(model) {
        let (verdict, have) = match &w.verdict {
            V::Meets => continue,
            V::Unstated => (
                Verdict::NeedsInput,
                tr("no fire resistance stated in its assembly"),
            ),
            V::KindUnstated => (
                Verdict::NeedsInput,
                format!("{} ({})", w.stated, tr("kind D1 not stated")),
            ),
            V::Short(why) => (Verdict::Fails, format!("{} ({why})", w.stated)),
        };
        out.push(
            Finding::new(Step::Walls, verdict, tr("Outer wall"))
                .at(w.id)
                .need(w.need.text())
                .have(have)
                .article("STN 92 0201-2, tab. 5"),
        );
    }
}

/// 4.1.3 of STN 92 0201-4 (Z3, Z3/Oa): the heat the combustible outer
/// side of each outer wall build-up gives off, and whether that makes it
/// a partly fire-open area; one row per build-up (and mark).
fn faces(model: &Model, out: &mut Vec<Finding>) {
    use crate::fireface::{Face, FIRE_FACE, FIRE_HEAT_VALUE};
    let mut seen: Vec<(Option<ElementId>, u8)> = vec![];
    for w in crate::firezones::outer_walls(model) {
        let face = crate::fireface::face(model, w.wall, Some(w.outward));
        let mark = match &face {
            Face::NotCombustible => continue,
            Face::Marked(true, _) => 1,
            Face::Marked(false, _) => 2,
            Face::Reckoned(_) => 0,
        };
        let key = (w.wall.assembly, mark);
        if seen.contains(&key) {
            continue;
        }
        seen.push(key);
        let build = w
            .wall
            .assembly
            .and_then(|a| model.get(a))
            .map_or(String::new(), |e| e.name.clone());
        let load = face.load();
        let formula = load.map_or(String::new(), |l| l.formula());
        let open = |yes: bool| {
            tr(if yes {
                "a partly fire-open area"
            } else {
                "not a fire-open area"
            })
        };
        let (verdict, have) = match &face {
            Face::Marked(on, _) => (
                Verdict::Info,
                format!(
                    "{}: {}{}",
                    tr("marked by the designer"),
                    open(*on),
                    if formula.is_empty() {
                        String::new()
                    } else {
                        format!(" ({} {formula})", tr("reckoned"))
                    }
                ),
            ),
            Face::Reckoned(l) if l.limit.is_none() => (
                Verdict::NeedsNorm,
                format!("{} {FIRE_FACE}", tr("the program's table is missing:")),
            ),
            Face::Reckoned(l) if !l.complete() && !l.exceeds() => (
                Verdict::NeedsInput,
                format!(
                    "{formula}; {} {} ({FIRE_HEAT_VALUE})",
                    tr("no heat value or density for:"),
                    l.missing().join(", ")
                ),
            ),
            Face::Reckoned(l) => (Verdict::Info, format!("{formula} → {}", open(l.exceeds()))),
            Face::NotCombustible => continue,
        };
        out.push(
            Finding::new(
                Step::Walls,
                verdict,
                format!("{} {build}", tr("Combustible outer face of")),
            )
            .at(w.id)
            .need(tr(
                "more than 100 MJ/m² from its outer side: a partly fire-open area (Q = thickness × density × heat value)",
            ))
            .have(have)
            .article("STN 92 0201-4, 4.1.3 (Z3, Z3/Oa); ČSN 73 0824, tab. 1"),
        );
    }
}

/// 5.6.1, 5.6.2 of STN 92 0201-4: a dwelling's separation distance by
/// table 6 (7) or by 5.3.1; both are shown and which one is used.
fn distances(model: &Model, out: &mut Vec<Finding>) {
    let name = |t: u32| match t {
        3 | 4 => "5.3.1 (tab. 3, 4)".to_string(),
        t => format!("tab. {t}"),
    };
    let mut seen: Vec<(String, u32, i64)> = vec![];
    for p in crate::firedistance::spaces(model, None, None) {
        let Some((t, d)) = p.other else {
            continue;
        };
        // the plane's farthest space speaks for it
        let key = (
            p.zone.clone(),
            p.members.len() as u32,
            (p.d * 100.0).round() as i64,
        );
        if seen.contains(&key) {
            continue;
        }
        seen.push(key);
        out.push(
            Finding::new(
                Step::Walls,
                Verdict::Info,
                format!("{} {}", tr("Separation distance of fire zone"), p.zone),
            )
            .at(p.opening)
            .need(tr("table 6 (7) or 5.3.1: the nearer is used"))
            .have(format!(
                "{}: {} m · {}: {} m",
                name(p.table),
                num(p.d, 2),
                name(t),
                num(d, 2)
            ))
            .article("STN 92 0201-4, 5.6.1, 5.6.2"),
        );
    }
}

fn doors(model: &Model, out: &mut Vec<Finding>) {
    for d in crate::firezones::border_doors(model) {
        if d.rating.is_some() {
            continue;
        }
        out.push(
            Finding::new(
                Step::Doors,
                Verdict::Fails,
                format!(
                    "{} {} ({} / {})",
                    tr("Door"),
                    d.mark,
                    d.zones[0],
                    d.zones[1]
                ),
            )
            .at(d.door)
            .need(tr("a fire closure between fire zones"))
            .have(tr("none"))
            .article("STN 92 0201-2, tab. 5"),
        );
    }
}

fn penetrations(model: &Model, out: &mut Vec<Finding>) {
    for p in crate::firepen::penetrations(model) {
        let what = format!(
            "{} {} ({} / {})",
            tr("Penetration"),
            p.mark,
            p.zones[0],
            p.zones[1]
        );
        for m in &p.missing {
            out.push(
                Finding::new(Step::Penetrations, Verdict::NeedsNorm, what.clone())
                    .at(p.crossing.pipe)
                    .need(m.clone()),
            );
        }
        if let Some(d) = &p.damper {
            if d.wanted() {
                out.push(
                    Finding::new(Step::Penetrations, Verdict::Fails, what.clone())
                        .at(p.crossing.pipe)
                        .need(format!("{} {}", tr("fire damper"), d.rating()))
                        .have(tr("none"))
                        .article("STN 73 0872, 5.2.4 a)"),
                );
            }
        } else if !p.duct && p.seal.is_none() && p.minutes.is_some() {
            out.push(
                Finding::new(Step::Penetrations, Verdict::NeedsInput, what)
                    .at(p.crossing.pipe)
                    .need(format!("{} {}", tr("seal"), p.required()))
                    .have(tr("no product fits"))
                    .article("vyhl. 94/2004 § 40"),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use creabim_core::firesetup::Work;

    fn with_setup(s: FireSetup) -> Model {
        let mut m = creabim_core::sample::sample_house();
        let mut p = m.project_info().map(|x| x.1.clone()).unwrap_or_default();
        p.fire_setup = s;
        let tx = match m.project_info().map(|x| x.0) {
            Some(id) => {
                let old = m.get(id).unwrap().clone();
                let mut e = old.clone();
                e.kind = ElementKind::Project(p);
                creabim_core::Transaction::new("i").replace(old, e)
            }
            None => creabim_core::Transaction::new("i").insert(creabim_core::Element::new(
                "Project",
                ElementKind::Project(p),
            )),
        };
        tx.apply(&mut m).unwrap();
        m
    }

    fn rows(m: &Model, step: Step) -> Vec<Finding> {
        check(m).into_iter().filter(|f| f.step == step).collect()
    }

    #[test]
    fn an_unset_kind_asks_for_it() {
        let m = with_setup(FireSetup::default());
        let r = rows(&m, Step::Setup);
        assert!(r.iter().any(|f| f.verdict == Verdict::NeedsInput));
        assert!(rows(&m, Step::Equipment).is_empty());
    }

    #[test]
    fn a_health_care_building_with_beds_needs_eps_and_a_voice_alarm() {
        let mut s = FireSetup {
            kind: Kind::HealthBeds,
            ..Default::default()
        };
        let m = with_setup(s.clone());
        let eq = rows(&m, Step::Equipment);
        let eps = eq
            .iter()
            .find(|f| f.article == "vyhl. 94/2004 § 88 ods. 1 písm. c)")
            .expect("EPS row");
        assert_eq!(eps.verdict, Verdict::Fails);
        assert!(eq
            .iter()
            .any(|f| f.article == "vyhl. 94/2004 § 90 ods. 1 písm. b)"
                && f.verdict == Verdict::Fails));
        s.eps = true;
        s.voice = true;
        let m = with_setup(s);
        let eq = rows(&m, Step::Equipment);
        assert!(eq
            .iter()
            .filter(|f| f.article.starts_with("vyhl. 94/2004 § 88")
                || f.article.starts_with("vyhl. 94/2004 § 90"))
            .all(|f| f.verdict == Verdict::Complies));
    }

    #[test]
    fn shz_stands_for_eps_only_where_it_is_not_asked_itself() {
        let m = with_setup(FireSetup {
            kind: Kind::Assembly,
            shz: true,
            ..Default::default()
        });
        let eps = rows(&m, Step::Equipment)
            .into_iter()
            .find(|f| f.article == "vyhl. 94/2004 § 88 ods. 1 písm. d)")
            .unwrap();
        assert_eq!(eps.verdict, Verdict::Complies);
    }

    #[test]
    fn a_family_house_needs_no_equipment() {
        let m = with_setup(FireSetup {
            kind: Kind::HousingA,
            ..Default::default()
        });
        let eq = rows(&m, Step::Equipment);
        assert!(eq.iter().all(|f| f.verdict != Verdict::Fails), "{eq:?}");
    }

    #[test]
    fn a_garage_without_its_places_asks_for_them() {
        let m = with_setup(FireSetup {
            kind: Kind::Garage,
            ..Default::default()
        });
        assert!(rows(&m, Step::Equipment)
            .iter()
            .any(|f| f.verdict == Verdict::NeedsInput && f.article == "vyhl. 94/2004 § 88 ods. 4"));
        let m = with_setup(FireSetup {
            kind: Kind::Garage,
            garage_places: Some(60),
            ..Default::default()
        });
        assert!(rows(&m, Step::Equipment)
            .iter()
            .any(|f| f.verdict == Verdict::Fails && f.article == "vyhl. 94/2004 § 88 ods. 4"));
    }

    /// Audit 2026-12-04 (George: no silent defaults): with no structural
    /// system chosen the check asks for it; once chosen, it does not.
    #[test]
    fn a_structural_system_not_chosen_is_asked_for() {
        let mut m = with_setup(FireSetup {
            kind: Kind::HousingA,
            ..Default::default()
        });
        let asks = |m: &Model| {
            rows(m, Step::Setup)
                .iter()
                .any(|f| f.verdict == Verdict::NeedsInput && f.article == "STN 92 0201-2, 2.6")
        };
        assert!(asks(&m));
        let mut info = m.project_info().map(|p| p.1.clone()).unwrap();
        info.fire_system = "N".into();
        creabim_core::set_project(&m, info).apply(&mut m).unwrap();
        assert!(!asks(&m));
    }

    /// Audit 2026-12-04: the grade rule lives in the application's
    /// tables; "grade I" of a family house must not pass unseen into a
    /// school.
    #[test]
    fn a_grade_rule_that_does_not_fit_the_kind_is_asked_about() {
        let mut m = with_setup(FireSetup {
            kind: Kind::School,
            ..Default::default()
        });
        let mut info = m.project_info().map(|p| p.1.clone()).unwrap();
        info.fire_params = creabim_core::fireparams::parse(
            "#table fire_grade\n#columns key\tvalue\tnote\nrule\t1\t\ngrade\t0\t\n",
        );
        creabim_core::set_project(&m, info.clone())
            .apply(&mut m)
            .unwrap();
        let mismatch = |m: &Model| {
            rows(m, Step::Setup).iter().any(|f| {
                f.verdict == Verdict::NeedsInput && f.article.starts_with("STN 92 0201-2, 3.3")
            })
        };
        assert!(mismatch(&m));
        assert!(rows(&m, Step::Setup)
            .iter()
            .any(|f| f.verdict == Verdict::Info && f.article.starts_with("STN 92 0201-2, 3.3")));
        info.fire_setup.kind = Kind::HousingA;
        creabim_core::set_project(&m, info).apply(&mut m).unwrap();
        assert!(!mismatch(&m));
    }

    #[test]
    fn a_change_by_an_old_norm_says_its_procedure_is_missing() {
        let m = with_setup(FireSetup {
            work: Work::Change,
            pbs_by_2000: true,
            pd_by_1981: true,
            kind: Kind::HealthBeds,
            ..Default::default()
        });
        let r = rows(&m, Step::Setup);
        assert!(r
            .iter()
            .any(|f| f.verdict == Verdict::NeedsNorm && f.article == "STN 73 0834"));
        assert!(r.iter().any(|f| f.article == "vyhl. 94/2004 § 98 ods. 1"));
    }

    /// The sample house with its rooms in zones: `code(i)` for the i-th.
    fn zoned(code: impl Fn(usize) -> &'static str) -> Model {
        let mut m = creabim_core::starter::starter_house();
        let rooms: Vec<_> = m
            .iter()
            .filter(|e| matches!(e.kind, ElementKind::Room(_)))
            .cloned()
            .collect();
        let mut tx = creabim_core::Transaction::new("z");
        for (i, old) in rooms.into_iter().enumerate() {
            let mut e = old.clone();
            if let ElementKind::Room(r) = &mut e.kind {
                r.fire_zone = code(i).into();
            }
            tx = tx.replace(old, e);
        }
        tx.apply(&mut m).unwrap();
        m
    }

    fn code_rows(m: &Model) -> Vec<Finding> {
        rows(m, Step::Zones)
            .into_iter()
            .filter(|f| f.article == CODE_FORM || f.article == CODE_GRADE || f.need.contains("N01"))
            .collect()
    }

    #[test]
    fn a_zone_code_not_in_the_form_fails() {
        let r = code_rows(&zoned(|_| "Z1"));
        assert!(
            r.iter()
                .any(|f| f.verdict == Verdict::Fails && f.article == CODE_FORM && f.have == "Z1"),
            "{r:#?}"
        );
    }

    #[test]
    fn a_zone_code_with_no_grade_asks_for_it() {
        // the starter house's rooms stand on two storeys: N01 and N02
        let r = code_rows(&zoned(|_| "N 1.01/N2"));
        assert!(r.iter().any(|f| f.article == CODE_GRADE), "{r:#?}");
        assert!(
            !r.iter().any(|f| f.have.starts_with(&tr("in the code"))),
            "{r:#?}"
        );
    }

    #[test]
    fn a_zone_code_on_the_wrong_storey_fails() {
        let r = code_rows(&zoned(|_| "N02.01-II"));
        assert!(
            r.iter()
                .any(|f| f.need.ends_with("N01/N02") && f.have.ends_with("N02")),
            "{r:#?}"
        );
    }

    #[test]
    fn one_number_for_two_zones_fails() {
        let r = code_rows(&zoned(|i| if i == 0 { "N01.01-II" } else { "N01.01-III" }));
        assert!(
            r.iter()
                .any(|f| f.what.ends_with("N01.01") && f.have.contains(", ")),
            "{r:#?}"
        );
    }
}
