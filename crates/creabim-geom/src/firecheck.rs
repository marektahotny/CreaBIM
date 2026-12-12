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

use creabim_core::fireparams;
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
    Extinguishers,
    Zones,
    Routes,
    Walls,
    Doors,
    Penetrations,
    Access,
    Water,
}

impl Step {
    pub fn label(self) -> &'static str {
        match self {
            Step::Setup => "Project",
            Step::Equipment => "Fire equipment",
            Step::Extinguishers => "Portable fire extinguishers",
            Step::Zones => "Fire zones",
            Step::Routes => "Escape routes",
            Step::Walls => "Outer walls",
            Step::Doors => "Doors",
            Step::Penetrations => "Penetrations",
            Step::Access => "Fire brigade access",
            Step::Water => "Water for fire fighting",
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
    extinguishers(model, &s, &mut out);
    zones(model, &mut out);
    walls(model, &mut out);
    faces(model, &mut out);
    distances(model, &mut out);
    doors(model, &mut out);
    penetrations(model, &mut out);
    routes(model, &s, &mut out);
    access(model, &s, &mut out);
    water(model, &s, &mut out);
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
            liquids(model, k, out);
        }
    }
}

/// What decree 38/2026 Z. z. (flammable liquids, in force from 1. 4.
/// 2026, replacing 96/2004 Z. z.) allows to be kept in a dwelling or a
/// garage (§ 58 (5), § 60, § 61): stated for the report, not checked
/// against the model, which holds no liquids.
fn liquids(model: &Model, k: Kind, out: &mut Vec<Finding>) {
    let row = |what: &str, article: &str| {
        Finding::new(Step::Setup, Verdict::Info, tr(what)).article(article)
    };
    match k {
        Kind::HousingA => out.push(row(
            "Flammable liquids: at most 200 l in a group A housing building, at most 20 l in one room of a dwelling's accessories",
            "vyhl. 38/2026 § 61",
        )),
        Kind::HousingB | Kind::Hotel | Kind::Lodging | Kind::Office | Kind::HealthBeds | Kind::Health | Kind::Social | Kind::Assembly => out.push(row(
            "Flammable liquids must not be kept in common parts of blocks of flats, in lodging units, in zones with an assembly space, on the roof or in the attic of housing, health care, social and office buildings, nor on enclosed escape routes",
            "vyhl. 38/2026 § 58 ods. 5",
        )),
        _ => {}
    }
    let garage = model.iter().any(|e| {
        matches!(&e.kind, ElementKind::Room(r)
            if creabim_core::roomtype::RoomType::of(&r.occupancy, &e.name)
                == creabim_core::roomtype::RoomType::Garage)
    });
    if garage || k == Kind::Garage {
        out.push(row(
            "Flammable liquids in a single or row garage: at most 20 l a parking place, in unbreakable containers",
            "vyhl. 38/2026 § 60",
        ));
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

/// Portable fire extinguishers (STN 92 0202:2026): the count each fire
/// zone needs on each storey, made with the designer's extinguisher.
fn extinguishers(model: &Model, s: &FireSetup, out: &mut Vec<Finding>) {
    use crate::fireext::{level_label, Basis};
    if s.kind == Kind::Unset {
        return;
    }
    let plan = crate::fireext::plan(model, s);
    if let Some(n) = &plan.none {
        out.push(
            Finding::new(
                Step::Extinguishers,
                Verdict::Complies,
                tr("Portable fire extinguishers"),
            )
            .need(tr(&n.text))
            .article(n.article),
        );
        return;
    }
    for m in &plan.missing {
        out.push(
            Finding::new(
                Step::Extinguishers,
                Verdict::NeedsNorm,
                tr("Portable fire extinguishers"),
            )
            .need(tr(m))
            .article("STN 92 0202"),
        );
    }
    let unit = plan.unit.as_ref();
    for p in &plan.places {
        let what = if p.zone.is_empty() {
            tr("Portable fire extinguishers on the stairs")
        } else {
            format!(
                "{} {}, {}",
                tr("Portable fire extinguishers"),
                p.zone,
                level_name(model, p.level)
            )
        };
        let need = match &p.basis {
            Basis::Units {
                table,
                rated,
                level,
                k,
                sum,
            } => {
                let by: Vec<String> = rated
                    .iter()
                    .map(|r| {
                        let unit = match r.name {
                            "h" => " m",
                            "Su" => " m²",
                            "pv" => " kg/m²",
                            _ => "",
                        };
                        format!(
                            "{} = {}{unit} {}",
                            r.name,
                            num(r.value, 2),
                            tr(level_label(r.level))
                        )
                    })
                    .collect();
                format!(
                    "ΣHJ = kHJ · S = {} · {} = {} HJ ({table}, {}: {})",
                    num(*k, 3),
                    num(p.area, 1),
                    num(*sum, 2),
                    tr(level_label(*level)),
                    by.join(", ")
                )
            }
            Basis::PerArea { per } => format!(
                "{} {} m² {} (S = {} m²)",
                tr("one of at least 21A on every"),
                num(*per, 0),
                tr("begun"),
                num(p.area, 1)
            ),
            Basis::Stairs {
                level,
                storeys,
                per_storeys,
                per_flats,
            } => format!(
                "{} {} {} ({}: {} {}); {} {} {}",
                tr("one on the stairs for every"),
                num(*per_storeys, 0),
                tr("storeys"),
                tr(level_label(*level)),
                storeys,
                tr("storeys"),
                tr("and one for every"),
                per_flats.map_or("–".into(), |f| num(f, 0)),
                tr("dwellings on the stairs; the greater count holds")
            ),
        };
        let have = match (&p.basis, unit) {
            (Basis::Units { .. }, Some(u)) => format!(
                "{} × {} ({}/{}, {} HJ)",
                p.count,
                u.name,
                u.a_rating,
                u.b_rating,
                num(u.hj, 0)
            ),
            _ => format!("{} × 21A", p.count),
        };
        out.push(
            Finding::new(Step::Extinguishers, Verdict::Info, what)
                .at(p.room)
                .need(need)
                .have(have)
                .article(p.article),
        );
    }
    for (zone, room, article) in &plan.exempt {
        out.push(
            Finding::new(
                Step::Extinguishers,
                Verdict::Complies,
                format!("{} {zone}", tr("Portable fire extinguishers")),
            )
            .at(*room)
            .need(if article.ends_with("a)") {
                format!(
                    "{} {} m² {}",
                    tr("not designed: a storey of at most"),
                    num(
                        crate::fireext::rule(model, "small_storey").unwrap_or(0.0),
                        0
                    ),
                    tr("with a low level of fire danger")
                )
            } else {
                format!(
                    "{} {} m²",
                    tr("not designed: a zone without fire risk up to"),
                    num(
                        crate::fireext::rule(model, "no_risk_area").unwrap_or(0.0),
                        0
                    )
                )
            })
            .article(article),
        );
    }
    for n in &plan.notes {
        out.push(
            Finding::new(
                Step::Extinguishers,
                Verdict::Info,
                tr("Portable fire extinguishers"),
            )
            .need(tr(&n.text))
            .article(n.article),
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

/// The outer walls whose fire resistance the program worked out of
/// their masonry (STN EN 1996-1-2 annex B), one row a build-up: what
/// the calculation rests on, for the fire inspector.
fn masonry_rows(model: &Model, out: &mut Vec<Finding>) {
    let mut seen: Vec<ElementId> = vec![];
    for w in crate::firezones::outer_walls(model) {
        let Some(id) = w.wall.assembly else { continue };
        if seen.contains(&id) || crate::firegrade::wall_stated(model, w.wall) {
            continue;
        }
        let Some(a) = crate::firegrade::wall_assessment(model, w.wall) else {
            continue;
        };
        seen.push(id);
        let Some(rating) = a.rating() else { continue };
        let rows: Vec<String> = a
            .rows
            .iter()
            .map(|r| format!("{} {}: {}", r.tab, r.row, r.how))
            .collect();
        out.push(
            Finding::new(
                Step::Walls,
                Verdict::Info,
                tr("Fire resistance by calculation"),
            )
            .at(w.id)
            .have(format!(
                "{}: {rating}; {} {} mm; {}",
                model.get(id).map_or(String::new(), |e| e.name.clone()),
                a.unit_name,
                a.thickness.round(),
                rows.join("; ")
            ))
            .article(
                "vyhl. 94/2004 § 8 ods. 1 písm. b); STN EN 1996-1-2 + AC + NA (NA.2.8), príloha B",
            ),
        );
    }
}

fn walls(model: &Model, out: &mut Vec<Finding>) {
    masonry_rows(model, out);
    use crate::firegrade::WallVerdict as V;
    for w in crate::fireexposure::failing_walls(model) {
        let (verdict, have) = match &w.verdict {
            V::Meets => continue,
            V::Unstated => (
                Verdict::NeedsInput,
                match crate::firegrade::wall_assessment(model, w.wall) {
                    // a masonry wall: why its calculation gives nothing
                    Some(a) if !a.problems.is_empty() => format!(
                        "{}; {}: {}",
                        tr("no fire resistance stated in its assembly"),
                        tr("calculation by STN EN 1996-1-2"),
                        a.problems.join("; ")
                    ),
                    _ => tr("no fire resistance stated in its assembly"),
                },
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

/// The storeys with rooms, from the lowest.
fn room_storeys(model: &Model) -> Vec<ElementId> {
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

fn level_name(model: &Model, id: ElementId) -> String {
    model.get(id).map(|e| tr(&e.name)).unwrap_or_default()
}

/// The escape routes the model draws (fireplan::routes): rooms with
/// none, the narrowest place, the evacuation time against the allowed
/// one and what the persons on them ask (vyhl. 94/2004 § 63 to § 74,
/// STN 92 0201-3).
fn routes(model: &Model, s: &FireSetup, out: &mut Vec<Finding>) {
    use crate::fireescape as fe;
    use creabim_core::firesetup::Mobility;
    let storeys = room_storeys(model);
    for &l in &storeys {
        for room in crate::fireplan::routes(model, l).cut_off {
            let name = match model.get(room).map(|e| (&e.kind, &e.name)) {
                Some((ElementKind::Room(r), n)) => room_name(r, n),
                _ => String::new(),
            };
            out.push(
                Finding::new(
                    Step::Routes,
                    Verdict::Fails,
                    format!("{} {}", tr("Room"), name),
                )
                .at(room)
                .need(tr("an escape route out of it"))
                .have(tr("none in the model: no door leads out of it"))
                .article("vyhl. 94/2004 § 63 ods. 1"),
            );
        }
    }
    let evs = fe::evacuations(model);
    if evs.is_empty() {
        return;
    }
    let p = persons(model);
    if !p.table {
        out.push(
            Finding::new(
                Step::Routes,
                Verdict::NeedsNorm,
                tr("Number of persons: the occupancy table of STN 92 0241 is not in the project"),
            )
            .article("vyhl. 94/2004 § 67 ods. 2"),
        );
    }
    let one_zone = crate::firezones::zones(model).len() == 1;
    let m = |v: f64| num(v, 2);
    for e in &evs {
        let what = format!("{} {}", tr("Escape route from"), level_name(model, e.level));
        if let Some((id, w)) = e.narrowest {
            let narrow = |out: &mut Vec<Finding>, verdict: Verdict, need: String, article: &str| {
                out.push(
                    Finding::new(Step::Routes, verdict, what.clone())
                        .at(id)
                        .need(need)
                        .have(format!("{} {} m", tr("narrowest place"), m(w)))
                        .article(article),
                );
            };
            if w < 0.55 - 1e-6 {
                narrow(
                    out,
                    Verdict::Fails,
                    tr("at least one escape lane, 0,55 m"),
                    "vyhl. 94/2004 § 68 ods. 2",
                );
            }
            if s.kind == Kind::HousingA && one_zone {
                narrow(
                    out,
                    if w < 0.8 - 1e-6 {
                        Verdict::Fails
                    } else {
                        Verdict::Complies
                    },
                    tr("doors at least 0,8 m wide in a group A building of one fire zone"),
                    "vyhl. 94/2004 § 94 ods. 7",
                );
            }
            match s.mobility {
                Mobility::Unable => narrow(
                    out,
                    if w < 1.65 - 1e-6 { Verdict::Fails } else { Verdict::Complies },
                    tr("at least three escape lanes (1,65 m) for persons unable to move on their own"),
                    "vyhl. 94/2004 § 69 ods. 7",
                ),
                Mobility::Limited => match fe::value(model, "limited_width") {
                    Some(lw) if w < lw - 1e-6 => narrow(
                        out,
                        Verdict::Info,
                        format!(
                            "{} {} m",
                            tr("recommended for persons with a limited ability to move at least"),
                            m(lw)
                        ),
                        "STN 92 0201-3, 11.6",
                    ),
                    _ => {}
                },
                Mobility::Able => {}
            }
        }
        // the time
        let route = if e.single {
            tr("one escape route")
        } else {
            tr("more escape routes")
        };
        match fe::time(model, s, e) {
            // with no persons counted the time says nothing
            _ if !p.table => {}
            Ok(t) => out.push(
                Finding::new(
                    Step::Routes,
                    if t.tu <= t.tud + 1e-9 {
                        Verdict::Complies
                    } else {
                        Verdict::Fails
                    },
                    format!("{what}: {}", tr("evacuation time")),
                )
                .at(e.narrowest.map_or(e.level, |n| n.0))
                .need(format!(
                    "tud = {} min (a = {}, {route})",
                    num(t.tud, 2),
                    num(e.a.unwrap_or(0.0), 2)
                ))
                .have(format!(
                    "tu = {}·lu/vu + E·s/(Ku·u) = {} · {} / {} + {} / ({} · {}) = {} min ({}: E = {}, s = {}{})",
                    num(t.k, 2),
                    num(t.k, 2),
                    num(e.length, 1),
                    num(t.vu, 0),
                    num(t.es, 1),
                    num(t.ku, 1),
                    num(t.u, 1),
                    num(t.tu, 2),
                    tr("unprotected route to the open air"),
                    e.persons,
                    num(t.s, 1),
                    if t.reduced {
                        format!("; {}", tr("lower speeds of table 6"))
                    } else {
                        String::new()
                    }
                ))
                .article("STN 92 0201-3, 9.1; vyhl. 94/2004 príl. 8, príl. 12"),
            ),
            Err(missing) => {
                let (verdict, need) = match missing.as_str() {
                    "a" => (Verdict::NeedsInput, tr("the fire zones of its rooms with their data (a)")),
                    "u" => (Verdict::NeedsInput, tr("the doors on the route with their widths")),
                    "tud" => (Verdict::NeedsInput, tr("the allowed time of evacuation")),
                    t => (Verdict::NeedsNorm, format!("{} {t}", tr("table"))),
                };
                out.push(
                    Finding::new(Step::Routes, verdict, format!("{what}: {}", tr("evacuation time")))
                        .need(need)
                        .article("STN 92 0201-3, 9.1"),
                );
            }
        }
        // § 72 (1): stairs for more than 50 persons
        if e.persons > 50 {
            for st in &e.stairs {
                let ok = st.slope > 25.0 && st.slope < 35.0;
                out.push(
                    Finding::new(
                        Step::Routes,
                        if ok {
                            Verdict::Complies
                        } else {
                            Verdict::Fails
                        },
                        format!("{what}: {}", tr("stair slope")),
                    )
                    .at(st.stair)
                    .need(format!(
                        "{} 25° {} 35° ({} > 50)",
                        tr("more than"),
                        tr("and less than"),
                        tr("persons")
                    ))
                    .have(format!("{}°", num(st.slope, 1)))
                    .article("vyhl. 94/2004 § 72 ods. 1"),
                );
            }
        }
    }
    // the building as a whole, by each way out
    let first = crate::firezones::fire_height(model).and_then(|h| level_elevation(model, h.first));
    for e in evs.iter().filter(|e| e.single && p.table) {
        let what = format!("{} {}", tr("Escape route from"), level_name(model, e.level));
        let es_s = fe::time(model, s, e).ok().map(|t| (t.es, t.s));
        {
            let above = match (level_elevation(model, e.level), first) {
                (Some(l), Some(f)) => l >= f - 1e-9,
                _ => true,
            };
            if s.mobility != Mobility::Able && e.persons > 10 {
                out.push(
                    Finding::new(Step::Routes, Verdict::Fails, what.clone())
                        .at(e.level)
                        .need(tr("not one escape route for more than ten persons with a limited ability to move or unable to move"))
                        .have(format!("{}, E = {}", tr("one escape route"), e.persons))
                        .article("vyhl. 94/2004 § 63 ods. 3"),
                );
            }
            let limit = fe::value(
                model,
                if above {
                    "single_above"
                } else {
                    "single_below"
                },
            );
            let few = fe::value(model, "single_few");
            match (es_s, limit, few) {
                (Some((es, _)), Some(limit), Some(few)) => {
                    let a_high = e.a.is_some_and(|a| a > 1.1) && (e.persons as f64) > few;
                    let ok = es <= limit + 1e-9 && !a_high;
                    out.push(
                        Finding::new(
                            Step::Routes,
                            if ok {
                                Verdict::Complies
                            } else {
                                Verdict::Fails
                            },
                            what.clone(),
                        )
                        .at(e.level)
                        .need(format!(
                            "{} E·s ≤ {}{}",
                            tr("one escape route only where"),
                            num(limit, 0),
                            if a_high {
                                format!(", a ≤ 1,1 {} E ≤ {}", tr("or"), num(few, 0))
                            } else {
                                String::new()
                            }
                        ))
                        .have(format!(
                            "{}: E·s = {}, a = {}",
                            tr("one escape route"),
                            num(es, 1),
                            e.a.map_or("–".into(), |a| num(a, 2))
                        ))
                        .article("vyhl. 94/2004 § 63 ods. 1; STN 92 0201-3, 8.2.1, tab. 3"),
                    );
                }
                (None, _, _) => {}
                _ => out.push(
                    Finding::new(Step::Routes, Verdict::NeedsNorm, what.clone())
                        .need(format!("{} {}", tr("table"), fe::ESCAPE))
                        .article("STN 92 0201-3, 8.2.1, tab. 3"),
                ),
            }
        }
    }
    let mut seen = vec![];
    for e in &evs {
        if seen.contains(&e.exit_level) {
            continue;
        }
        seen.push(e.exit_level);
        let what = format!("{} {}", tr("Way out of"), level_name(model, e.exit_level));
        // § 73 (2): emergency lighting
        if e.persons > 50 {
            out.push(
                Finding::new(
                    Step::Routes,
                    if s.emergency_light {
                        Verdict::Complies
                    } else {
                        Verdict::Fails
                    },
                    format!("{what}: {}", tr("emergency lighting")),
                )
                .need(format!(
                    "{} E = {} > 50",
                    tr("escape routes for"),
                    e.persons
                ))
                .have(tr(if s.emergency_light {
                    "designed"
                } else {
                    "not designed"
                }))
                .article("vyhl. 94/2004 § 73 ods. 2"),
            );
        }
        // § 71 (5): panic hardware
        if e.persons > 300 || s.kind == Kind::Assembly {
            out.push(
                Finding::new(
                    Step::Routes,
                    Verdict::Info,
                    format!("{what}: {}", tr("doors")),
                )
                .need(tr(
                    "panic exit devices with a horizontal bar on the side the route goes",
                ))
                .have(format!("E = {}", e.persons))
                .article("vyhl. 94/2004 § 71 ods. 5"),
            );
        }
    }
    if s.mobility == Mobility::Unable {
        out.push(
            Finding::new(
                Step::Routes,
                Verdict::Info,
                tr("Escape routes from a fire zone with persons unable to move on their own: artificial light up to the way out to the open air"),
            )
            .article("vyhl. 94/2004 § 73 ods. 4"),
        );
    }
    if s.kind.lodges() || matches!(s.kind, Kind::Assembly | Kind::HealthBeds) {
        out.push(
            Finding::new(
                Step::Routes,
                Verdict::Info,
                tr("The direction of escape marked by signs with their own light source (up to 25 persons in lodging: luminous signs)"),
            )
            .article("vyhl. 94/2004 § 74 ods. 2, 3"),
        );
    }
}

/// The fire brigade's access: the area for its vehicles (§ 83), the
/// internal intervention route (§ 84), the fire lift (§ 85) and fire
/// ladders (§ 86 (3)).
fn access(model: &Model, s: &FireSetup, out: &mut Vec<Finding>) {
    let Some(fh) = crate::firezones::fire_height(model) else {
        return;
    };
    let h = fh.height;
    let hm = format!("h = {} m", num(h, 2));
    if h <= 9.0 + 1e-9 {
        out.push(
            Finding::new(
                Step::Access,
                Verdict::Complies,
                tr("Area for fire vehicles"),
            )
            .need(tr("not needed with a fire height of at most 9 m"))
            .have(hm.clone())
            .article("vyhl. 94/2004 § 83 ods. 1 písm. a)"),
        );
    } else {
        out.push(
            Finding::new(Step::Access, Verdict::NeedsInput, tr("Area for fire vehicles"))
                .need(tr("at least 4 m wide, slope at most 2 %, along or square to the front, every place within 40 m of an opening of at least 0,8 × 1,2 m"))
                .have(hm.clone())
                .article("vyhl. 94/2004 § 83 ods. 2, 3"),
        );
    }
    // the building's plan: the outer walls' extent
    let walls = crate::firezones::outer_walls(model);
    let mut lo = glam::DVec2::splat(f64::INFINITY);
    let mut hi = glam::DVec2::splat(f64::NEG_INFINITY);
    for w in &walls {
        for p in [w.wall.start, w.wall.end] {
            lo = lo.min(p);
            hi = hi.max(p);
        }
    }
    if lo.x.is_finite() {
        let size = hi - lo;
        let depth = size.x.min(size.y);
        let d = format!("{} {} m", tr("depth of the building"), num(depth, 1));
        if h > 22.5 {
            out.push(
                Finding::new(
                    Step::Access,
                    Verdict::NeedsInput,
                    tr("Internal intervention route"),
                )
                .need(tr(
                    "needed with a fire height over 22,5 m: a protected escape route",
                ))
                .have(hm.clone())
                .article("vyhl. 94/2004 § 84 ods. 2, 3"),
            );
        } else if depth > 30.0 && !s.shz {
            out.push(
                Finding::new(
                    Step::Access,
                    if depth > 60.0 { Verdict::NeedsInput } else { Verdict::Info },
                    tr("Internal intervention route"),
                )
                .need(tr("needed in a building deeper than 60 m, or than 30 m where the brigade can attack from one side only"))
                .have(d)
                .article("vyhl. 94/2004 § 84 ods. 1"),
            );
        }
    }
    if h > 60.0 {
        out.push(
            Finding::new(Step::Access, Verdict::NeedsInput, tr("Fire lift"))
                .need(tr("needed with a fire height over 60 m"))
                .have(hm.clone())
                .article("vyhl. 94/2004 § 85 ods. 2 písm. b)"),
        );
    }
    // § 86 (3): the largest storey's rooms as the least plan area
    if h < 9.0 {
        let mut by_level: Vec<(ElementId, f64)> = vec![];
        for r in crate::firezones::zones(model) {
            for room in &r.rooms {
                let Some(ElementKind::Room(rm)) = model.get(*room).map(|e| &e.kind) else {
                    continue;
                };
                let a = creabim_core::room::shape(model, *room)
                    .map_or(0.0, |sh| creabim_core::room::net_area(model, rm, &sh));
                match by_level.iter_mut().find(|x| x.0 == rm.level) {
                    Some(x) => x.1 += a,
                    None => by_level.push((rm.level, a)),
                }
            }
        }
        let plan = by_level.iter().map(|x| x.1).fold(0.0, f64::max);
        if plan > 200.0 {
            out.push(
                Finding::new(Step::Access, Verdict::NeedsInput, tr("Fire ladders or fire stairs"))
                    .need(tr("needed where the roof cannot be reached from inside and its fire resistance is at least 15 min"))
                    .have(format!("{hm}, {} > {} m²", tr("plan area"), num(plan, 0)))
                    .article("vyhl. 94/2004 § 86 ods. 3"),
            );
        }
    }
}

/// Annex 1 of decree 699/2004 Z. z.: the item, the least DN of the
/// water main and the least tank, m³, for a zone of `area` m² and mean
/// fire load `p`; none where the annex has no row (a production
/// building of more storeys).
pub fn water_item(kind: Kind, area: f64, p: f64, one_storey: bool) -> Option<(u8, u32, u32)> {
    const ROWS: [(u8, u32, u32); 5] = [
        (1, 80, 14),
        (2, 100, 22),
        (3, 125, 35),
        (4, 150, 45),
        (5, 200, 72),
    ];
    if p > 120.0 && area > 2500.0 {
        return Some(ROWS[4]);
    }
    let production = matches!(
        kind,
        Kind::Industrial | Kind::StoreOneStorey | Kind::Agricultural
    );
    let i = if production {
        if !one_storey {
            return None;
        }
        match area {
            a if a <= 500.0 => 1,
            a if a <= 1000.0 => 2,
            _ => 3,
        }
    } else {
        let small = if kind == Kind::HousingA { 200.0 } else { 120.0 };
        match area {
            a if a <= small => 0,
            a if a <= 1000.0 => 1,
            a if a <= 2000.0 => 2,
            _ => 3,
        }
    };
    Some(ROWS[i])
}

/// Water for fire fighting (decree 699/2004 Z. z.): the main and tank
/// the zones ask (annex 1), hose devices (§ 10 (2)), the hydrants
/// drawn in the site plan (§ 8 (9)).
fn water(model: &Model, s: &FireSetup, out: &mut Vec<Finding>) {
    if s.kind == Kind::Unset {
        return;
    }
    let risks = crate::firerisk::zones(model);
    if risks.is_empty() {
        return;
    }
    let p = persons(model);
    let many = |limit: u32| {
        matches!(
            s.kind,
            Kind::HousingB | Kind::Health | Kind::HealthBeds | Kind::Social
        ) && p.total > limit
    };
    let one_storey = crate::firezones::fire_height(model).is_none_or(|h| h.above <= 1);
    // annex 1, § 6 (2): the zone that needs most
    let mut worst: Option<((u8, u32, u32), String, f64)> = None;
    let mut no_row = false;
    for z in &risks {
        if z.no_risk || (z.area < 30.0 && !many(10)) {
            continue;
        }
        match water_item(s.kind, z.area, z.p, one_storey) {
            Some(item) => {
                if worst.as_ref().is_none_or(|w| item.0 > w.0 .0) {
                    worst = Some((item, z.code.clone(), z.area));
                }
            }
            None => no_row = true,
        }
    }
    if no_row {
        out.push(
            Finding::new(
                Step::Water,
                Verdict::NeedsNorm,
                tr("Water main and tank for fire fighting"),
            )
            .need(tr(
                "annex 1 lists production buildings and stores in one-storey buildings only",
            ))
            .article("vyhl. 699/2004 príl. 1"),
        );
    }
    match worst {
        Some(((item, dn, tank), code, area)) => out.push(
            Finding::new(
                Step::Water,
                Verdict::Info,
                tr("Water main and tank for fire fighting"),
            )
            .need({
                let q = crate::firerisk::table(model, "fire_water_q").and_then(|t| {
                    let key = item.to_string();
                    t.row(&key)?;
                    Some((
                        t.cell(&key, "q08").to_string(),
                        t.cell(&key, "q15").to_string(),
                    ))
                });
                let mut text = format!(
                    "{} DN {dn}, {} {tank} m³ ({} {item})",
                    tr("pipe at least"),
                    tr("tank at least"),
                    tr("annex 1 item")
                );
                if let Some((q08, q15)) = q {
                    text += &format!(
                        "; Q = {q08} l/s {} 0,8 m/s, {q15} l/s {} 1,5 m/s (STN 92 0400 tab. 2)",
                        tr("at the velocity"),
                        tr("at the velocity")
                    );
                }
                text
            })
            .have(format!(
                "{} {code}: S = {} m²",
                tr("fire zone with the greatest need"),
                num(area, 1)
            ))
            .article("vyhl. 699/2004 § 6 ods. 2, § 7 ods. 6, § 8 ods. 11, príl. 1"),
        ),
        None if !no_row => out.push(
            Finding::new(
                Step::Water,
                Verdict::Complies,
                tr("Water main and tank for fire fighting"),
            )
            .need(tr(
                "not determined for zones without fire risk or under 30 m²",
            ))
            .article("vyhl. 699/2004 § 6 ods. 4"),
        ),
        None => {}
    }
    // § 10 (2): hose devices
    let wanted: Vec<&crate::firerisk::ZoneRisk> = if s.kind == Kind::HousingA {
        vec![]
    } else {
        risks
            .iter()
            .filter(|z| !z.no_risk && (z.p * z.area > 10_000.0 || many(15)))
            .collect()
    };
    if wanted.is_empty() {
        let most = risks.iter().map(|z| z.p * z.area).fold(0.0, f64::max);
        out.push(
            Finding::new(Step::Water, Verdict::Complies, tr("Hose devices"))
                .need(if s.kind == Kind::HousingA {
                    tr("not designed in a group A housing building")
                } else {
                    tr("not designed where p × S ≤ 10 000")
                })
                .have(if s.kind == Kind::HousingA {
                    String::new()
                } else {
                    format!("{} p × S = {}", tr("greatest"), num(most, 0))
                })
                .article("vyhl. 699/2004 § 10 ods. 2"),
        );
    } else {
        let why: Vec<String> = wanted
            .iter()
            .map(|z| format!("{} p × S = {}", z.code, num(z.p * z.area, 0)))
            .collect();
        out.push(
            Finding::new(
                Step::Water,
                if s.hose_device {
                    Verdict::Complies
                } else {
                    Verdict::Fails
                },
                tr("Hose devices"),
            )
            .need(if many(15) {
                format!("{} ({} {})", tr("needed"), tr("persons"), p.total)
            } else {
                format!("{} p × S > 10 000: {}", tr("needed where"), why.join(", "))
            })
            .have(tr(if s.hose_device {
                "designed"
            } else {
                "not designed"
            }))
            .article("vyhl. 699/2004 § 10 ods. 2 písm. c)"),
        );
        if let Some(t) = crate::firerisk::table(model, "hose_device") {
            // STN 92 0400 (Z1) 5.5.1 to 5.5.3: the size by the zones'
            // coefficient a and load p, and by the kind of building
            let gt = |key: &str, col: &str, v: f64| {
                fireparams::number(t.cell(key, col)).is_some_and(|b| v > b + 1e-9)
            };
            let large = wanted
                .iter()
                .any(|z| gt("large", "a_from", z.a) || gt("large", "p_from", z.p));
            let medium = wanted
                .iter()
                .any(|z| gt("medium", "a_from", z.a) || gt("medium", "p_from", z.p))
                || matches!(
                    s.kind,
                    Kind::HousingB
                        | Kind::Hotel
                        | Kind::Lodging
                        | Kind::Health
                        | Kind::HealthBeds
                        | Kind::Social
                        | Kind::Shop
                        | Kind::Assembly
                        | Kind::Garage
                )
                || p.total > 200;
            let (key, article) = if large {
                ("large", "STN 92 0400, 5.5.1")
            } else if medium {
                ("medium", "STN 92 0400, 5.5.2")
            } else {
                ("small", "STN 92 0400, 5.5.3")
            };
            let c = |col: &str| t.cell(key, col).trim().to_string();
            let mut text = format!(
                "{} {} mm, {} {} mm, Q = {} l/min {}",
                tr("hose reel with a hose of inner diameter"),
                c("reel_hose"),
                tr("nozzle"),
                c("reel_nozzle"),
                c("reel_q"),
                tr("at 0,2 MPa")
            );
            if fireparams::number(&c("hydrant_q")).is_some() {
                text += &format!(
                    "; {} {} mm, Q = {} l/min",
                    tr("or a wall hydrant with a nozzle"),
                    c("hydrant_nozzle"),
                    c("hydrant_q")
                );
            }
            out.push(
                Finding::new(Step::Water, Verdict::Info, tr("Kind of hose device"))
                    .need(text)
                    .article(article),
            );
        }
        if s.hose_device {
            out.push(
                Finding::new(Step::Water, Verdict::Info, tr("Hose devices"))
                    .need(tr("the farthest place of the zone at most 20 m from a wall hydrant or 30 m from a hose reel along the hose; valve at most 1,3 m above the floor; at least 0,2 MPa at the least favourable outlet; protected from frost"))
                    .article("vyhl. 699/2004 § 10 ods. 4, § 12 ods. 4, 6, 7"),
            );
        }
    }
    // § 8 (9): the hydrants of the site plan
    let hydrants: Vec<(ElementId, glam::DVec2)> = model
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::Sketch(sk) => match sk.mark {
                Some(
                    creabim_core::utility::SiteMark::HydrantAbove
                    | creabim_core::utility::SiteMark::HydrantBelow,
                ) => sk
                    .points
                    .first()
                    .map(|p| (e.id, sk.plane.to_model(*p).truncate())),
                _ => None,
            },
            _ => None,
        })
        .collect();
    let (near, far, mutual) = if s.kind == Kind::HousingA {
        (5.0, 200.0, 400.0)
    } else {
        (5.0, 80.0, 160.0)
    };
    if hydrants.is_empty() {
        out.push(
            Finding::new(Step::Water, Verdict::NeedsInput, tr("Hydrants"))
                .need(format!(
                    "{} {}–{} m {}, {} {} m",
                    tr("draw them in the site plan:"),
                    num(near, 0),
                    num(far, 0),
                    tr("from the building"),
                    tr("from each other at most"),
                    num(mutual, 0)
                ))
                .article("vyhl. 699/2004 § 8 ods. 9"),
        );
        return;
    }
    let walls = crate::firezones::outer_walls(model);
    for (id, at) in &hydrants {
        let d = walls
            .iter()
            .map(|w| {
                let (a, b) = (w.wall.start, w.wall.end);
                let ab = b - a;
                let t = if ab.length_squared() > 1e-12 {
                    ((*at - a).dot(ab) / ab.length_squared()).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                (a + ab * t).distance(*at) - w.wall.thickness / 2.0
            })
            .fold(f64::INFINITY, f64::min);
        if !d.is_finite() {
            continue;
        }
        let ok = d >= near - 1e-6 && d <= far + 1e-6;
        out.push(
            Finding::new(
                Step::Water,
                if ok {
                    Verdict::Complies
                } else {
                    Verdict::Fails
                },
                tr("Hydrant"),
            )
            .at(*id)
            .need(format!(
                "{} {}–{} m {}",
                tr("outside the fire-dangerous space,"),
                num(near, 0),
                num(far, 0),
                tr("from the building along the hose or driving route")
            ))
            .have(format!(
                "{} {} m",
                tr("straight to the building"),
                num(d, 1)
            ))
            .article("vyhl. 699/2004 § 8 ods. 9"),
        );
    }
    for (i, (a, pa)) in hydrants.iter().enumerate() {
        for (_, pb) in hydrants.iter().skip(i + 1) {
            let d = pa.distance(*pb);
            if d > mutual + 1e-6 {
                out.push(
                    Finding::new(Step::Water, Verdict::Fails, tr("Hydrants"))
                        .at(*a)
                        .need(format!(
                            "{} {} m",
                            tr("from each other at most"),
                            num(mutual, 0)
                        ))
                        .have(format!("{} m", num(d, 1)))
                        .article("vyhl. 699/2004 § 8 ods. 9, príl. 4"),
                );
            }
        }
    }
    out.push(
        Finding::new(Step::Water, Verdict::Info, tr("Hydrants"))
            .need(tr("hydrostatic pressure at least 0,25 MPa"))
            .article("vyhl. 699/2004 § 9 ods. 2"),
    );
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

#[cfg(test)]
mod escape_tests {
    use super::*;
    use creabim_core::firesetup::Mobility;

    /// STN 92 0201-3 tables as a designer would give them (test values
    /// standing in for the private parameter file).
    const TABLES: &str = "#table escape_speed\n#columns key\tvu\tku\tvu_reduced\tku_reduced\nflat\t30\t40\t25\t35\ndown\t25\t30\t20\t25\nup\t20\t25\t15\t20\n\n#table escape_s\n#columns key\tnuc\nable\t1,0\nlimited\t3,0\nunable\t4,0\n\n#table escape\n#columns key\tvalue\tnote\ncrowded\t2\t\nmin_es\t10\t\nsingle_above\t120\t\nsingle_below\t30\t\nsingle_few\t10\t\nlimited_width\t1,1\t\n";

    pub(super) fn house(setup: FireSetup) -> Model {
        let mut m = creabim_core::starter::starter_house();
        let rooms: Vec<_> = m
            .iter()
            .filter(|e| matches!(e.kind, ElementKind::Room(_)))
            .cloned()
            .collect();
        let mut tx = creabim_core::Transaction::new("z");
        for old in rooms {
            let mut e = old.clone();
            if let ElementKind::Room(r) = &mut e.kind {
                r.fire_zone = "N01.01/N02-I".into();
            }
            tx = tx.replace(old, e);
        }
        tx.apply(&mut m).unwrap();
        let mut info = m.project_info().map(|p| p.1.clone()).unwrap_or_default();
        info.fire_setup = setup;
        info.fire_system = "N".into();
        let mut own = creabim_core::fireparams::parse(TABLES);
        creabim_core::fireparams::merge(&mut info.fire_params, std::mem::take(&mut own));
        creabim_core::set_project(&m, info).apply(&mut m).unwrap();
        m
    }

    fn rows(m: &Model, step: Step) -> Vec<Finding> {
        check(m).into_iter().filter(|f| f.step == step).collect()
    }

    /// Every room taken at one person a square metre (a test item of
    /// the occupancy table): a crowded building.
    fn crowded(setup: FireSetup) -> Model {
        let mut m = house(setup);
        let mut info = m.project_info().map(|p| p.1.clone()).unwrap();
        creabim_core::fireparams::merge(
            &mut info.fire_params,
            creabim_core::fireparams::parse(
                "#table occupancy\n#columns item\tname\tarea\tfactor\tnote\nT\ttest\t1,0\t\t\n",
            ),
        );
        creabim_core::set_project(&m, info).apply(&mut m).unwrap();
        let rooms: Vec<_> = m
            .iter()
            .filter(|e| matches!(e.kind, ElementKind::Room(_)))
            .cloned()
            .collect();
        let mut tx = creabim_core::Transaction::new("u");
        for old in rooms {
            let mut e = old.clone();
            if let ElementKind::Room(r) = &mut e.kind {
                r.fire_use = "T".into();
            }
            tx = tx.replace(old, e);
        }
        tx.apply(&mut m).unwrap();
        m
    }

    #[test]
    fn an_upper_storey_leaves_by_its_stairs_not_by_a_balcony() {
        let m = house(FireSetup::default());
        let ev = crate::fireescape::evacuations(&m);
        let upper: Vec<_> = ev.iter().filter(|e| e.level != e.exit_level).collect();
        assert!(!upper.is_empty(), "{ev:#?}");
        for e in upper {
            assert!(!e.stairs.is_empty());
            assert_eq!(e.way, crate::fireescape::Way::Down);
            assert!(e.single, "one stair: one escape route");
        }
    }

    #[test]
    fn a_crowded_building_with_one_stair_fails_and_needs_emergency_light() {
        let mut setup = FireSetup {
            kind: Kind::School,
            ..Default::default()
        };
        let m = crowded(setup.clone());
        let r = rows(&m, Step::Routes);
        assert!(
            r.iter()
                .any(|f| f.verdict == Verdict::Fails && f.article.contains("tab. 3")),
            "{r:#?}"
        );
        assert!(r
            .iter()
            .any(|f| f.verdict == Verdict::Fails && f.article == "vyhl. 94/2004 § 73 ods. 2"));
        assert!(r
            .iter()
            .any(|f| f.what.contains(&tr("evacuation time")) && f.have.starts_with("tu = ")));
        setup.emergency_light = true;
        let r = rows(&crowded(setup), Step::Routes);
        assert!(r
            .iter()
            .any(|f| f.verdict == Verdict::Complies && f.article == "vyhl. 94/2004 § 73 ods. 2"));
    }

    #[test]
    fn persons_unable_to_move_need_three_lanes_and_two_routes() {
        let m = crowded(FireSetup {
            kind: Kind::Social,
            mobility: Mobility::Unable,
            ..Default::default()
        });
        let r = rows(&m, Step::Routes);
        assert!(r
            .iter()
            .any(|f| f.verdict == Verdict::Fails && f.article == "vyhl. 94/2004 § 69 ods. 7"));
        assert!(r
            .iter()
            .any(|f| f.verdict == Verdict::Fails && f.article == "vyhl. 94/2004 § 63 ods. 3"));
        // the lower speeds of table 6
        assert!(
            r.iter()
                .any(|f| f.have.contains(&tr("lower speeds of table 6"))),
            "{r:#?}"
        );
    }

    #[test]
    fn annex_1_of_the_water_decree() {
        assert_eq!(
            water_item(Kind::HousingA, 150.0, 40.0, false),
            Some((1, 80, 14))
        );
        assert_eq!(
            water_item(Kind::HousingA, 250.0, 40.0, false),
            Some((2, 100, 22))
        );
        assert_eq!(
            water_item(Kind::School, 150.0, 40.0, false),
            Some((2, 100, 22))
        );
        assert_eq!(
            water_item(Kind::School, 1500.0, 40.0, false),
            Some((3, 125, 35))
        );
        assert_eq!(
            water_item(Kind::Office, 2600.0, 130.0, false),
            Some((5, 200, 72))
        );
        assert_eq!(
            water_item(Kind::Industrial, 600.0, 40.0, true),
            Some((3, 125, 35))
        );
        assert_eq!(water_item(Kind::Industrial, 600.0, 40.0, false), None);
    }

    #[test]
    fn hose_devices_where_many_persons_live() {
        let m = crowded(FireSetup {
            kind: Kind::HousingB,
            ..Default::default()
        });
        assert!(rows(&m, Step::Water)
            .iter()
            .any(|f| f.verdict == Verdict::Fails
                && f.article == "vyhl. 699/2004 § 10 ods. 2 písm. c)"));
        let m = crowded(FireSetup {
            kind: Kind::HousingB,
            hose_device: true,
            ..Default::default()
        });
        assert!(rows(&m, Step::Water)
            .iter()
            .any(|f| f.verdict == Verdict::Complies
                && f.article == "vyhl. 699/2004 § 10 ods. 2 písm. c)"));
    }

    #[test]
    fn a_hydrant_too_far_from_the_building_fails() {
        let place = |x: f64| {
            let mut m = house(FireSetup {
                kind: Kind::School,
                ..Default::default()
            });
            let mut sk = creabim_core::Sketch::polyline(
                None,
                creabim_core::Workplane::ground(0.0),
                vec![glam::DVec2::new(x, 0.0), glam::DVec2::new(x + 1.0, 0.0)],
                false,
            );
            sk.mark = Some(creabim_core::utility::SiteMark::HydrantAbove);
            creabim_core::Transaction::new("h")
                .insert(creabim_core::Element::new("H", ElementKind::Sketch(sk)))
                .apply(&mut m)
                .unwrap();
            rows(&m, Step::Water)
                .into_iter()
                .find(|f| f.what == tr("Hydrant"))
                .unwrap()
        };
        assert_eq!(place(-120.0).verdict, Verdict::Fails);
        assert_eq!(place(-30.0).verdict, Verdict::Complies);
    }

    #[test]
    fn a_family_house_states_its_flammable_liquids_limit() {
        let m = house(FireSetup {
            kind: Kind::HousingA,
            ..Default::default()
        });
        assert!(rows(&m, Step::Setup)
            .iter()
            .any(|f| f.article == "vyhl. 38/2026 § 61"));
    }

    #[test]
    fn a_family_house_needs_no_area_for_fire_vehicles() {
        let m = house(FireSetup {
            kind: Kind::HousingA,
            ..Default::default()
        });
        assert!(rows(&m, Step::Access)
            .iter()
            .any(|f| f.verdict == Verdict::Complies
                && f.article == "vyhl. 94/2004 § 83 ods. 1 písm. a)"));
    }

    /// Extinguisher tables with test values (standing in for the
    /// private parameter file of STN 92 0202).
    const EXT: &str = "#table extinguisher\n#columns key\tname\ta_rating\ta_hj\tb_rating\tb_hj\ntest_unit\ttest\t1A\t2\t1B\t2\n\n#table extinguisher_k\n#columns key\tlow\tlower_mid\tupper_mid\thigh\tvery_high\nt5.height\t100\t200\t300\t400\t∞\nt5.area\t1\t2\t3\t4\t∞\nt5.a\t5\t6\t7\t8\t∞\nt5.k\t0,1\t0,2\t0,3\t0,4\t0,5\n\n#table extinguisher_rule\n#columns key\tvalue\tnote\nchosen\ttest_unit\t\nmin_count\t1\t\ngarage_area\t10\t\n";

    fn with_ext(setup: FireSetup) -> Model {
        let mut m = house(setup);
        let mut info = m.project_info().map(|p| p.1.clone()).unwrap();
        creabim_core::fireparams::merge(
            &mut info.fire_params,
            creabim_core::fireparams::parse(EXT),
        );
        creabim_core::set_project(&m, info).apply(&mut m).unwrap();
        m
    }

    #[test]
    fn extinguishers_are_counted_per_zone_and_storey_by_the_tables() {
        let m = with_ext(FireSetup {
            kind: Kind::Office,
            ..Default::default()
        });
        let plan = crate::fireext::plan(&m, &setup(&m));
        assert!(plan.missing.is_empty(), "{:?}", plan.missing);
        assert!(plan.places.len() >= 2, "one row a storey: {plan:#?}");
        for p in &plan.places {
            // every storey of the test house is over 4 m²: the very high
            // level of the test table, k = 0,5, a unit of 2 HJ
            let crate::fireext::Basis::Units { level, k, sum, .. } = &p.basis else {
                panic!("{p:?}");
            };
            assert_eq!(*level, 4);
            assert!((*k - 0.5).abs() < 1e-9);
            assert!((sum - 0.5 * p.area).abs() < 1e-9);
            assert_eq!(p.count, (sum / 2.0).ceil() as u32);
        }
        let rows = rows(&m, Step::Extinguishers);
        assert!(rows.iter().any(|f| f.have.contains("× test")), "{rows:#?}");
    }

    #[test]
    fn a_family_house_needs_no_extinguisher_and_a_garage_counts_by_area() {
        let m = with_ext(FireSetup {
            kind: Kind::HousingA,
            ..Default::default()
        });
        let rows = rows(&m, Step::Extinguishers);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].verdict, Verdict::Complies);
        let m = with_ext(FireSetup {
            kind: Kind::Garage,
            ..Default::default()
        });
        let plan = crate::fireext::plan(&m, &setup(&m));
        assert!(!plan.places.is_empty());
        for p in &plan.places {
            assert_eq!(p.count, ((p.area - 1e-9) / 10.0).ceil() as u32);
        }
    }

    #[test]
    fn without_the_tables_the_extinguishers_ask_for_the_norm() {
        let m = house(FireSetup {
            kind: Kind::Office,
            ..Default::default()
        });
        let found = rows(&m, Step::Extinguishers);
        assert!(
            found.iter().any(|f| f.verdict == Verdict::NeedsNorm),
            "{found:#?}"
        );
        let m = with_ext(FireSetup {
            kind: Kind::School,
            ..Default::default()
        });
        let found = rows(&m, Step::Extinguishers);
        assert!(
            found
                .iter()
                .any(|f| f.verdict == Verdict::NeedsNorm && f.need.contains("school")),
            "{found:#?}"
        );
    }
}
