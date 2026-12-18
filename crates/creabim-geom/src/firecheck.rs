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
    access_roads(model, &s, &mut out);
    access(model, &s, &mut out);
    water(model, &s, &mut out);
    if s.regime() == Regime::Change0802 {
        for f in &mut out {
            if let Some(a) = art_0802(&f.article) {
                f.article = a.into();
            }
        }
    }
    out.sort_by_key(|f| f.step);
    out
}

/// In a change by STN 73 0802 the fire load, the grades, the zones' sizes
/// and the structures' fire resistance come from that norm: the articles
/// of the norms for a new building those rows name are its articles.
fn art_0802(article: &str) -> Option<&'static str> {
    Some(match article {
        "STN 92 0201-1" => "STN 73 0802, 5 a 6",
        "STN 92 0201-1, 4.2.3" => "STN 73 0802, 5.3.3, príloha A",
        "STN 92 0201-1, 4.3.1, tab. 1" => "STN 73 0802, 5.3.8, tab. 2",
        "STN 92 0201-2, tab. 5" => "STN 73 0802, tab. 13",
        "STN 92 0201-2, 3" | "STN 92 0201-2, 3.2 až 3.6" => "STN 73 0802, 6.2",
        "STN 92 0201-4, 4.1.3 (Z3, Z3/Oa); ČSN 73 0824, tab. 1" => {
            "STN 73 0802, 7.2.4.11 b), 7.2.4.13; ČSN 73 0824, tab. 1"
        }
        _ => return None,
    })
}

/// An unprotected escape route of a change by STN 73 0802: its length
/// (tab. 18), its lanes (19) with K of tab. 19 and s of tab. 21, a
/// single route (tab. 17 item 3 a), 8.2.1.3) and the height it may join
/// storeys over (8.1.8.1 b)).
fn routes_0802(
    model: &Model,
    s: &FireSetup,
    e: &crate::fireescape::Evacuation,
    what: &str,
    first: Option<f64>,
    out: &mut Vec<Finding>,
) {
    use crate::fireescape as fe;
    use creabim_core::firesetup::Mobility;
    let here = level_elevation(model, e.level);
    let under = match (here, first) {
        (Some(l), Some(f)) => l < f - 1e-9,
        _ => false,
    };
    let at = e.narrowest.map_or(e.level, |n| n.0);
    let route = if e.single {
        tr("one escape route")
    } else {
        tr("more escape routes")
    };
    let n = match fe::nuc_0802(model, s, e, under) {
        Ok(n) => n,
        Err(missing) => {
            let (verdict, need) = match missing.as_str() {
                "a" => (
                    Verdict::NeedsInput,
                    tr("the fire zones of its rooms with their data (a)"),
                ),
                "u" => (
                    Verdict::NeedsInput,
                    tr("the doors on the route with their widths"),
                ),
                t => (Verdict::NeedsNorm, format!("{} {t}", tr("table"))),
            };
            out.push(
                Finding::new(Step::Routes, verdict, what.to_string())
                    .need(need)
                    .article("STN 73 0802, 8.2"),
            );
            return;
        }
    };
    let ok = |b: bool| if b { Verdict::Complies } else { Verdict::Fails };
    // the length, tab. 18
    let long = e.length > n.length_max + 1e-9;
    out.push(
        Finding::new(
            Step::Routes,
            ok(!long),
            format!("{what}: {}", tr("length of the unprotected escape route")),
        )
        .at(at)
        .need(format!(
            "{} {} m (a = {}, {route}{})",
            tr("at most"),
            num(n.length_max, 1),
            num(n.a, 2),
            if under {
                format!(", {}", tr("storey under ground"))
            } else {
                String::new()
            }
        ))
        .have(format!("lu = {} m", num(e.length, 1)))
        .article("STN 73 0802, 8.2.2, tab. 18"),
    );
    if long {
        out.push(
            Finding::new(
                Step::Routes,
                Verdict::Info,
                format!("{what}: {}", tr("length of the unprotected escape route")),
            )
            .need(tr("the limit may be raised by 8.2.2.6 (fire alarm, ground level with substitute escape, a second route through a neighbouring zone, at most 10 persons) up to the values of 8.2.2.7: the program does not count them"))
            .article("STN 73 0802, 8.2.2.6, 8.2.2.7"),
        );
    }
    // the lanes, (19)
    out.push(
        Finding::new(
            Step::Routes,
            ok(n.u_have + 1e-9 >= n.u_need),
            format!("{what}: {}", tr("escape lanes")),
        )
        .at(at)
        .need(match n.k {
            Some(k) => format!(
                "u = E·s/K = {} · {} / {} = {} ({}, a = {})",
                e.persons,
                num(n.s, 1),
                num(k, 0),
                num(n.u_need, 2),
                route,
                num(n.a, 2)
            ),
            None => format!(
                "{} {} (tab. 19 {})",
                tr("at least"),
                num(n.u_need, 1),
                tr("note a)")
            ),
        })
        .have(format!(
            "u = {} ({} {} m)",
            num(n.u_have, 1),
            tr("narrowest place"),
            num(e.narrowest.map_or(0.0, |x| x.1), 2)
        ))
        .article("STN 73 0802, 8.2.3.5, tab. 19, tab. 21"),
    );
    // one route, tab. 17 item 3 a), 8.2.1.3
    if let Some(max) = n.single_max {
        let few = fe::value_0802(model, "single_few").unwrap_or(0.0);
        let fine = (e.persons as f64) <= max + 1e-9 && n.single_a_ok;
        out.push(
            Finding::new(Step::Routes, ok(fine), what.to_string())
                .at(e.level)
                .need(format!(
                    "{} E ≤ {}, a ≤ 1,1 {} E ≤ {}",
                    tr("one escape route only where"),
                    num(max, 0),
                    tr("or"),
                    num(few, 0)
                ))
                .have(format!(
                    "{}: E = {}, a = {}",
                    tr("one escape route"),
                    e.persons,
                    num(n.a, 2)
                ))
                .article("STN 73 0802, 8.2.1.2, tab. 17 pol. 3 a)"),
        );
        let by_chance = matches!(
            s.kind,
            Kind::HousingA
                | Kind::HousingB
                | Kind::Hotel
                | Kind::Lodging
                | Kind::Assembly
                | Kind::Shop
        );
        if s.mobility != Mobility::Able && !by_chance {
            out.push(
                Finding::new(Step::Routes, Verdict::Fails, what.to_string())
                    .at(e.level)
                    .need(tr("not one escape route from zones and buildings for persons unable to move on their own or with a limited ability to move, unless they are there only by chance or at least 90 % of the persons can move on their own"))
                    .have(tr("one escape route"))
                    .article("STN 73 0802, 8.2.1.3"),
            );
        }
    }
    // 8.1.8.1 b): an unprotected route joins storeys above ground only
    // over at most 9 m
    if !under {
        if let (Some(h), Some(x), Some(limit)) = (
            here,
            level_elevation(model, e.exit_level),
            fe::value_0802(model, "nuc_height"),
        ) {
            let d = (h - x).abs();
            if d > 1e-6 {
                out.push(
                    Finding::new(
                        Step::Routes,
                        ok(d <= limit + 1e-9),
                        format!("{what}: {}", tr("unprotected route between storeys")),
                    )
                    .at(e.level)
                    .need(format!(
                        "{} {} m, {}",
                        tr("height difference at most"),
                        num(limit, 1),
                        tr("else a protected escape route (table 16)")
                    ))
                    .have(format!("{} m", num(d, 2)))
                    .article("STN 73 0802, 8.1.8.1 b), 8.1.8.2, tab. 16"),
                );
            }
        }
    }
}

/// What a change by STN 73 0802 takes from that norm and what not yet.
fn rows_0802(out: &mut Vec<Finding>) {
    let row = |what: &str, have: &str, article: &str| {
        Finding::new(Step::Setup, Verdict::Info, tr(what))
            .have(tr(have))
            .article(article)
    };
    out.push(row(
        "The change is designed by STN 73 0802 in its whole extent",
        "fire load by annex A, pv = p·a·b·c (5), grades by table 9 (6.2), greatest sizes of the zones by tables 10 to 12 (6.3), fire resistance of the structures by table 13 (7)",
        "vyhl. 94/2004 § 98 ods. 2; STN 73 0802",
    ));
    out.push(row(
        "Factor c of the fire safety measures",
        "c = 1: the measures of 5.6 lowering it are not counted",
        "STN 73 0802, 5.6",
    ));
    out.push(row(
        "Greatest sizes of the zones: lowering by 6.3.8",
        "a zone reached by the fire brigade from one side only may have at most 0,85 of the sizes of tables 10 to 12: check it",
        "STN 73 0802, 6.3.8",
    ));
    out.push(row(
        "Escape routes of the change",
        "unprotected routes by chapter 8 (tables 17 to 19 and 21) instead of the evacuation time; protected routes are not drawn in the model: their type by table 16 and their lanes by table 20",
        "STN 73 0802, 8",
    ));
    out.push(row(
        "Separation distances of the change",
        "by chapter 9 and annex E: the zone's whole wall in the plane, partly fire-open areas a quarter, at least 0,37·hc; no dwelling tables, no single openings of STN 92 0201-4",
        "STN 73 0802, 9",
    ));
}

fn setup_rows(model: &Model, s: &FireSetup, out: &mut Vec<Finding>) {
    let regime = s.regime();
    out.push(
        Finding::new(Step::Setup, Verdict::Info, tr("Rules the project follows"))
            .have(tr(regime.label()))
            .article("vyhl. 94/2004 § 98 ods. 2"),
    );
    if regime == Regime::Change0802 {
        rows_0802(out);
    }
    if regime == Regime::Change0834 {
        change_rows(model, s, out);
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

/// A change by STN 73 0834 (George 2026-12-15): its group worked out
/// from the model (2.1, 2.2), and what the group asks or eases, every
/// number from the private table `change_0834`.
fn change_rows(model: &Model, s: &FireSetup, out: &mut Vec<Finding>) {
    use crate::firechange::{self, Group};
    let Some(c) = firechange::change(model) else {
        return;
    };
    const NORM: &str = "STN 73 0834";
    let row = |v: Verdict, what: String| Finding::new(Step::Setup, v, what);
    if c.no_table {
        out.push(
            row(Verdict::NeedsNorm, tr("Change of a building by STN 73 0834"))
                .need(tr("the table change_0834 (STN 73 0834) is not in the project: load the norm tables (pbs-tabulky) of version 1.0-1 or later in Fire calculation parameters"))
                .article(NORM),
        );
        return;
    }
    let v = |k: &str| firechange::value(model, k);
    let n1 = |x: f64| num(x, 1);
    let n0 = |x: f64| num(x, 0);
    if !c.reno {
        out.push(
            row(Verdict::NeedsInput, tr("Renovation states of the elements"))
                .need(tr("mark what stands and stays, what is taken down and what is new (element properties, Renovation): the program then works out the share of changed ceilings and of extensions (2.2.5)"))
                .have(tr("none: taken as no ceilings changed and no extension"))
                .article(NORM),
        );
    }
    let Some(group) = c.group else {
        return;
    };
    let mut have = format!("{} {}", tr("group"), group.roman());
    if let Some(ce) = &c.ceilings {
        have = format!(
            "{have} · {} {} / {} m² = {} % ({} {}, {} {} %)",
            tr("ceilings changed"),
            n1(ce.changed),
            n1(ce.original),
            n1(ce.percent()),
            tr("original storeys"),
            ce.storeys,
            tr("limit"),
            n0(ce.limit)
        );
    }
    out.push(
        row(Verdict::Info, tr("Group of the change"))
            .need(c.reasons.join("; "))
            .have(have)
            .article("STN 73 0834, 2.1, 2.2"),
    );
    match group {
        Group::I => {
            let keep = v("keep_resistance").map(n0).unwrap_or_default();
            let grow = v("opening_grow")
                .map(|g| n0(g * 1000.0))
                .unwrap_or_default();
            let conds: [(String, &str); 9] = [
                (format!("{} {keep} min", tr("a) the fire resistance of the changed elements is not lowered below the original; without proof it may be lowered to")), "2.2.2 a)"),
                (tr("b) the combustibility of the materials in the changed constructions is not raised and no materials C3 are newly used"), "2.2.2 b)"),
                (format!("{} {grow} mm, {}", tr("c) the fire-open areas in the outer walls do not grow in width or height by more than"), tr("or the separation distance complies with the rules in force")), "2.2.2 c)"),
                (tr("d) new penetrations through walls (except ventilation and technology) are sealed"), "2.2.2 d)"),
                (tr("e) new penetrations through all ceilings (ventilation and technology too) are sealed"), "2.2.2 e)"),
                (tr("f) a new ventilation duct through unchanged parts: every whole ceiling is fire-separating, grade III for the protected duct and the fire dampers (STN 73 0872)"), "2.2.2 f)"),
                (tr("g) the original escape and fire-fighting routes are neither narrowed nor lengthened, or comply with the rules in force"), "2.2.2 g)"),
                (tr("h) a fire zone is made of the spaces that the norms require for a change of technical equipment; its fire-separating constructions may be in grade III"), "2.2.2 h)"),
                (tr("i) a complete exchange of cables: cables and accessories as STN 92 0203 chapter 5 asks"), "2.2.2 i) (Z1)"),
            ];
            for (text, art) in conds {
                out.push(
                    row(Verdict::Info, tr("Group I needs no further measures if:"))
                        .need(text)
                        .article(&format!("{NORM}, {art}")),
                );
            }
            if !c.new_openings.is_empty() {
                out.push(
                    row(Verdict::Info, tr("New openings in outer walls that stand"))
                        .at(c.new_openings[0])
                        .need(tr("2.2.2 c): the separation distances (rows Outer walls) must comply, else the change is group II"))
                        .have(c.new_openings.len().to_string())
                        .article(&format!("{NORM}, 2.2.2 c)")),
                );
            }
            if let Some(limit) = v("room_area") {
                for (id, a) in &c.large_rooms {
                    let name = match model.get(*id).map(|e| (&e.kind, &e.name)) {
                        Some((ElementKind::Room(r), n)) => room_name(r, n),
                        _ => String::new(),
                    };
                    out.push(
                        row(Verdict::Info, format!("{} {name}", tr("Room")))
                            .at(*id)
                            .need(format!(
                                "{} {} m² {}",
                                tr("group I: the change of the inner layout makes no room larger than"),
                                n0(limit),
                                tr("(a larger one may arise by dividing an originally larger space), else group II")
                            ))
                            .have(format!("{} m²", n1(*a)))
                            .article(&format!("{NORM}, 2.2.1 d)")),
                    );
                }
            }
            out.push(
                row(Verdict::Info, tr("The rows below are by the rules for a new building"))
                    .need(tr("for group I they show the state of the changed parts only for information; what is required are the conditions of 2.2.2 above"))
                    .article(NORM),
            );
        }
        Group::II => {
            let steps = [
                (tr("a) the inner space touched by the change is assessed for its division into fire zones"), "2.2.4 a)"),
                (tr("b) the combustibility and fire resistance of the constructions of these zones are assessed (fire-separating, load-bearing, of protected escape routes, new or changed, outer walls by 3.6.1)"), "2.2.4 b)"),
                (tr("c) the escape routes of the changed parts are assessed, also where they pass the unchanged part"), "2.2.4 c)"),
                (tr("d) the separation distances are assessed in the cases of 3.6.1"), "2.2.4 d)"),
                (tr("e) the fire-fighting equipment is assessed where the usable area grows or the use changes; fire water may be solved individually with the fire brigade"), "2.2.4 e)"),
                (tr("f) the unchanged parts are assessed by 2.2.2 f)"), "2.2.4 f)"),
            ];
            for (text, art) in steps {
                out.push(
                    row(Verdict::Info, tr("Group II: the procedure"))
                        .need(text)
                        .article(&format!("{NORM}, {art}")),
                );
            }
            // 3.2.2: applied to every zone's grade
            if let (Some(iv), Some(hi), Some(lo), Some(lim)) = (
                v("reduce_iv"),
                v("reduce_v_high_an"),
                v("reduce_v_low_an"),
                v("an_limit"),
            ) {
                out.push(
                    row(Verdict::Info, tr("Fire safety grade eased"))
                        .need(format!(
                            "{} IV −{}; V {} an > {} −{}, an ≤ {} −{}",
                            tr("the program lowers the grades of the zones (rows Fire zones):"),
                            n0(iv),
                            tr("at"),
                            num(lim, 1),
                            n0(hi),
                            num(lim, 1),
                            n0(lo)
                        ))
                        .article(&format!("{NORM}, 3.2.2")),
                );
            }
            if let Some(p) = v("occupancy_plus") {
                out.push(
                    row(Verdict::Info, tr("Occupancy"))
                        .need(format!(
                            "{} {} % {}",
                            tr("where STN 92 0241 gives an area per person, the designed number of persons raised by"),
                            n0(p),
                            tr("may be used, if the operator keeps to it")
                        ))
                        .article(&format!("{NORM}, 3.5.1")),
                );
            }
            if let (Some(f), Some(pn), Some(lim)) =
                (v("escape_factor"), v("escape_pn"), v("escape_an"))
            {
                out.push(
                    row(Verdict::Info, tr("Unprotected escape routes"))
                        .need(format!(
                            "{} {} {} {} kg/m², an ≤ {}, {}",
                            tr("the allowed length or evacuation time may be multiplied by"),
                            num(f, 1),
                            tr("if at least 2/3 of the route runs through a communication space with pn ≤"),
                            n0(pn),
                            num(lim, 1),
                            tr("parted from the next spaces by constructions of at least 15 min and closures EW 15 D3; the part that does not meet it lies at its start")
                        ))
                        .article(&format!("{NORM}, 3.5.2")),
                );
            }
            out.push(
                row(Verdict::Info, tr("Stairs on escape routes"))
                    .need(tr("may keep their original pitch; their real width is multiplied by the factor of table 1 by the riser height and the pitch"))
                    .article(&format!("{NORM}, 3.5.10")),
            );
            // 3.6.1: when the distances are assessed at all
            let mut why: Vec<String> = vec![];
            if c.grows {
                why.push(tr("the built volume grows (an extension)"));
            }
            if !c.new_openings.is_empty() {
                why.push(tr("new or larger openings in outer walls"));
            }
            if let Some(lim) = v("distance_pn") {
                let max = crate::firerisk::zones(model)
                    .iter()
                    .map(|z| z.pn)
                    .fold(0.0, f64::max);
                if max > lim + 1e-9 {
                    why.push(format!("pn {} > {} kg/m²", n1(max), n0(lim)));
                }
            }
            out.push(
                row(Verdict::Info, tr("Separation distances"))
                    .need(if why.is_empty() {
                        tr("not assessed: no extension, no larger openings in outer walls and pn not over the limit; the rows Outer walls are only informative")
                    } else {
                        format!("{}: {}", tr("assessed"), why.join(", "))
                    })
                    .article(&format!("{NORM}, 3.6.1")),
            );
        }
        Group::III => out.push(
            row(
                Verdict::Info,
                tr("Group III: the rules in force apply in full"),
            )
            .need(tr("the rows below are binding, as for a new building"))
            .article(&format!("{NORM}, 2.1.1, 2.2.5")),
        ),
    }
    if s.monument {
        out.push(
            row(Verdict::Info, tr("Immovable cultural monument"))
                .need(tr("chapter 4 applies too (spaces not allowed, fire alarm in zones with unique spaces or constructions, doors); only 2.2.5 b) decides group III"))
                .article(&format!("{NORM}, 4")),
        );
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

/// How the grades (SPB) are found: by the kind of building, never asked
/// of the designer (George 2026-12-15: the program finds them itself;
/// STN 92 0201-2, 3.2 to 3.6). With the kind not chosen, the old rule of
/// the parameter tables still stands, and says so.
fn grade_rows(model: &Model, s: &FireSetup, out: &mut Vec<Finding>) {
    use crate::firegrade::Basis;
    let Some((given, rule)) = crate::firegrade::grade_rule(model) else {
        out.push(
            Finding::new(
                Step::Setup,
                Verdict::NeedsNorm,
                tr("How the fire safety grades are found"),
            )
            .need(tr(if s.regime() == Regime::Change0802 {
                "the table fire_grade_0802 (STN 73 0802) is not in the project: load the norm tables (pbs-tabulky) of version 1.0-2 or later in Fire calculation parameters"
            } else {
                "the table fire_grade (STN 92 0201-2) is not in the project: load the norm tables (pbs-tabulky) in Fire calculation parameters"
            }))
            .article("STN 92 0201-2, 3"),
        );
        return;
    };
    let by0802 = s.regime() == Regime::Change0802;
    let how: String = match (given, s.kind) {
        (None, _) if by0802 => format!(
            "{}; {}",
            tr(Basis::Table9.label()),
            tr(Basis::NoRisk0802.label())
        ),
        (Some(g), _) => format!(
            "{} {}",
            tr("given by the designer in the parameter tables:"),
            creabim_core::firecode::roman(g)
        ),
        (None, Kind::Unset) => format!(
            "{} {}",
            tr(match rule {
                1 => Basis::GroupA.label(),
                3 => Basis::Dwelling.label(),
                _ => Basis::NonProd.label(),
            }),
            tr("(the rule of the parameter tables until the kind of building is chosen)")
        ),
        (None, Kind::HousingA) => tr(Basis::GroupA.label()),
        (None, Kind::HousingB | Kind::Hotel | Kind::Lodging) => format!(
            "{}; {}",
            tr(Basis::Dwelling.label()),
            tr("the other zones by table 2 (3.3) or table 4 (garages, 3.5)")
        ),
        (None, Kind::Garage) => {
            tr("garage: single garage of group 1 grade I, row and mass garages table 4 (3.5)")
        }
        (None, Kind::Industrial | Kind::StoreOneStorey | Kind::Agricultural) => {
            tr(Basis::Production.label())
        }
        (None, _) => tr(Basis::NonProd.label()),
    };
    let mut how = how;
    if given.is_none() && !by0802 {
        how = format!("{how}; {}", tr(Basis::NoRisk.label()));
    }
    out.push(
        Finding::new(
            Step::Setup,
            Verdict::Info,
            tr("How the fire safety grades are found"),
        )
        .have(how)
        .article("STN 92 0201-2, 3.2 až 3.6"),
    );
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
    extinguisher_heights(model, out);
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
    extinguishers_placed(model, &plan, out);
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

/// The extinguishers drawn against what each fire zone needs on each
/// storey (STN 92 0202:2026, 5.1.2, (1): ΣHJsk ≥ ΣHJ, at least one,
/// 4.13; where the norm counts pieces of at least 21A, those).
fn extinguishers_placed(model: &Model, plan: &crate::fireext::Plan, out: &mut Vec<Finding>) {
    use crate::fireequip::{self, rating_number, units_a};
    use crate::fireext::Basis;
    if plan.places.is_empty() {
        return;
    }
    let placed: Vec<fireequip::Placed> = fireequip::placed(model)
        .into_iter()
        .filter(|p| !p.fire.is_hose())
        .collect();
    if placed.is_empty() {
        out.push(
            Finding::new(
                Step::Extinguishers,
                Verdict::NeedsInput,
                tr("Portable fire extinguishers placed"),
            )
            .need(tr(
                "place them in the fire safety plans from the catalogue (Fire protection)",
            ))
            .article("STN 92 0202, 5.1.2"),
        );
        return;
    }
    let table = crate::firerisk::table(model, fireequip::EXTINGUISHER_HJ).is_some();
    let units_needed = plan
        .places
        .iter()
        .any(|p| matches!(p.basis, Basis::Units { .. }));
    if units_needed && !table {
        out.push(
            Finding::new(
                Step::Extinguishers,
                Verdict::NeedsNorm,
                tr("Portable fire extinguishers placed"),
            )
            .need(tr("the table extinguisher_hj (STN 92 0202, table 1: the fire units of a rating) in the designer's tables (pbs-tabulky 1.0-2 or newer)"))
            .article("STN 92 0202, tab. 1"),
        );
    }
    for p in &plan.places {
        let here: Vec<&fireequip::Placed> = placed
            .iter()
            .filter(|x| {
                x.level == p.level
                    && if p.zone.is_empty() {
                        x.room == Some(p.room)
                    } else {
                        x.zone == p.zone
                    }
            })
            .collect();
        let what = if p.zone.is_empty() {
            tr("Portable fire extinguishers placed on the stairs")
        } else {
            format!(
                "{} {}, {}",
                tr("Portable fire extinguishers placed"),
                p.zone,
                level_name(model, p.level)
            )
        };
        let list = |hj: &dyn Fn(&fireequip::Placed) -> String| -> String {
            if here.is_empty() {
                return tr("none");
            }
            here.iter()
                .map(|x| {
                    // the rating once: the catalogue's names carry it
                    let mut parts = vec![];
                    if !x.fire.rating.is_empty() && !x.name.contains(x.fire.rating.trim()) {
                        parts.push(x.fire.rating.clone());
                    }
                    let units = hj(x);
                    let units = units.trim_start_matches(", ");
                    if !units.is_empty() {
                        parts.push(units.to_string());
                    }
                    if parts.is_empty() {
                        x.name.clone()
                    } else {
                        format!("{} ({})", x.name, parts.join(", "))
                    }
                })
                .collect::<Vec<_>>()
                .join("; ")
        };
        let row = match &p.basis {
            Basis::Units { sum, .. } => {
                if !table {
                    continue;
                }
                let have: f64 = here.iter().filter_map(|x| units_a(model, &x.fire)).sum();
                let ok = !here.is_empty() && have + 1e-9 >= *sum;
                Finding::new(
                    Step::Extinguishers,
                    if ok {
                        Verdict::Complies
                    } else {
                        Verdict::Fails
                    },
                    what,
                )
                .need(format!(
                    "ΣHJsk ≥ ΣHJ = {} HJ, {}",
                    num(*sum, 2),
                    tr("at least one")
                ))
                .have(format!(
                    "ΣHJsk = {} HJ: {}",
                    num(have, 0),
                    list(&|x| match units_a(model, &x.fire) {
                        Some(h) => format!(", {} HJ", num(h, 0)),
                        None => format!(", {}", tr("no class A units")),
                    })
                ))
                .article("STN 92 0202, 5.1.2, (1), tab. 1")
            }
            _ => {
                let good = here
                    .iter()
                    .filter(|x| {
                        x.fire
                            .class_rating('A')
                            .and_then(|r| rating_number(&r))
                            .is_some_and(|n| n >= 21.0)
                    })
                    .count() as u32;
                Finding::new(
                    Step::Extinguishers,
                    if good >= p.count {
                        Verdict::Complies
                    } else {
                        Verdict::Fails
                    },
                    what,
                )
                .need(format!("{} × {}", p.count, tr("at least 21A")))
                .have(format!(
                    "{} × {}: {}",
                    good,
                    tr("at least 21A"),
                    list(&|_| String::new())
                ))
                .article(p.article)
            }
        };
        out.push(row.at(p.room));
    }
    let lost: Vec<&fireequip::Placed> = placed.iter().filter(|x| x.room.is_none()).collect();
    for x in lost {
        out.push(
            Finding::new(
                Step::Extinguishers,
                Verdict::NeedsInput,
                format!("{} {}", tr("Portable fire extinguisher"), x.name),
            )
            .at(x.id)
            .need(tr("inside a room of a fire zone"))
            .have(tr("outside every room: not counted")),
        );
    }
}

/// vyhl. 347/2022 § 6 ods. 9: an extinguisher's handle at most 1.5 m
/// above the floor; its top is where its handle is.
fn extinguisher_heights(model: &Model, out: &mut Vec<Finding>) {
    use crate::fireequip::{self, HANDLE_MAX};
    let placed: Vec<fireequip::Placed> = fireequip::placed(model)
        .into_iter()
        .filter(|p| !p.fire.is_hose())
        .collect();
    if placed.is_empty() {
        return;
    }
    let need = format!(
        "{} {} m {}",
        tr("handle at most"),
        num(HANDLE_MAX, 1),
        tr("above the floor")
    );
    let mut highest = 0.0f64;
    let mut bad = 0;
    for x in &placed {
        highest = highest.max(x.top);
        if x.top > HANDLE_MAX + 1e-6 {
            bad += 1;
            out.push(
                Finding::new(
                    Step::Extinguishers,
                    Verdict::Fails,
                    format!("{} {}", tr("Height of the extinguisher"), x.name),
                )
                .at(x.id)
                .need(need.clone())
                .have(format!("{} {} m", tr("top with the handle"), num(x.top, 2)))
                .article("vyhl. 347/2022 § 6 ods. 9"),
            );
        }
    }
    if bad == 0 {
        out.push(
            Finding::new(
                Step::Extinguishers,
                Verdict::Complies,
                tr("Height of the extinguishers"),
            )
            .need(need)
            .have(format!(
                "{} {}, {} {} m",
                placed.len(),
                tr("placed"),
                tr("highest top with the handle"),
                num(highest, 2)
            ))
            .article("vyhl. 347/2022 § 6 ods. 9"),
        );
    }
}

/// The hose systems drawn (vyhl. 699/2004 § 12 ods. 3, 4, STN 92 0400,
/// 5.3, 5.3.2, 5.5, 5.7): on every storey of each zone that needs them,
/// every place of it within reach of one of the zone's along the hose's
/// way, and of the kind the zone asks.
fn hose_placement(
    model: &Model,
    wanted: &[&crate::firerisk::ZoneRisk],
    required: Option<(Option<f64>, bool, &'static str)>,
    out: &mut Vec<Finding>,
) {
    use crate::fireequip::{self, HYDRANT_REACH, REEL_REACH};
    use creabim_core::objects::FireKind;
    let devices: Vec<fireequip::Placed> = fireequip::placed(model)
        .into_iter()
        .filter(|p| p.fire.is_hose())
        .collect();
    if devices.is_empty() {
        out.push(
            Finding::new(Step::Water, Verdict::NeedsInput, tr("Hose devices placed"))
                .need(tr("place hose reels or wall hydrants in the fire safety plans (catalogue Fire protection) or hydrants on the fire main"))
                .article("vyhl. 699/2004 § 12 ods. 3, 4"),
        );
        return;
    }
    let need = format!(
        "{} {} m {} {} m {}",
        tr("the farthest place of the zone at most"),
        num(REEL_REACH, 0),
        tr("from a hose reel or"),
        num(HYDRANT_REACH, 0),
        tr("from a wall hydrant along the hose, through the doors (no farther than the hose is long)")
    );
    for z in wanted {
        let mut levels: Vec<ElementId> = vec![];
        for id in &z.rooms {
            if let Some(ElementKind::Room(r)) = model.get(*id).map(|e| &e.kind) {
                if !levels.contains(&r.level) {
                    levels.push(r.level);
                }
            }
        }
        for level in levels {
            let rooms: Vec<ElementId> = z
                .rooms
                .iter()
                .copied()
                .filter(|id| {
                    // a balcony, loggia or terrace is the open air, in no
                    // zone
                    model.get(*id).is_some_and(|e| {
                        matches!(&e.kind, ElementKind::Room(r) if r.level == level
                            && !creabim_core::room::is_open_air(&e.name, r))
                    })
                })
                .collect();
            let own: Vec<&fireequip::Placed> = devices
                .iter()
                .filter(|d| d.level == level && d.zone == z.code)
                .collect();
            let sources: Vec<(glam::DVec2, f64)> = own.iter().map(|d| (d.at, d.reach())).collect();
            let reach = crate::fireplan::hose_reach(model, level, &sources, &rooms);
            let over = |r: &crate::fireplan::Reach| {
                if r.distance.is_finite() {
                    r.distance - r.limit
                } else {
                    f64::INFINITY
                }
            };
            let worst = reach.iter().max_by(|a, b| over(a).total_cmp(&over(b)));
            let what = format!(
                "{} {}, {}",
                tr("Reach of the hose devices"),
                z.code,
                level_name(model, level)
            );
            let Some(w) = worst else {
                continue;
            };
            let ok = over(w) <= 1e-6;
            let have = if own.is_empty() {
                tr("no hose device of the zone on this storey")
            } else if !w.distance.is_finite() {
                format!(
                    "{} {}",
                    model
                        .get(w.room)
                        .map(|e| e.name.clone())
                        .unwrap_or_default(),
                    tr("cannot be reached through the doors")
                )
            } else {
                format!(
                    "{} {} m {} {} m ({}: {}; {}: {})",
                    tr("farthest place"),
                    num(w.distance, 1),
                    tr("from the nearest, which reaches"),
                    num(w.limit, 0),
                    model
                        .get(w.room)
                        .map(|e| e.name.clone())
                        .unwrap_or_default(),
                    tr("worst served"),
                    tr("hose devices of the zone on the storey"),
                    own.len()
                )
            };
            out.push(
                Finding::new(
                    Step::Water,
                    if ok {
                        Verdict::Complies
                    } else {
                        Verdict::Fails
                    },
                    what,
                )
                .at(w.room)
                .need(need.clone())
                .have(have)
                .article("vyhl. 699/2004 § 12 ods. 4; STN 92 0400, 5.3.2, 5.7"),
            );
            // the kind the zone asks (5.5.1 to 5.5.3)
            if let Some((reel, hydrant_ok, article)) = required {
                for d in &own {
                    let fits = match d.fire.kind {
                        FireKind::WallHydrant => hydrant_ok,
                        _ => reel.is_none_or(|mm| d.fire.hose_mm + 1e-9 >= mm),
                    };
                    if !fits {
                        out.push(
                            Finding::new(
                                Step::Water,
                                Verdict::Fails,
                                format!("{} {}", tr("Kind of hose device"), d.name),
                            )
                            .at(d.id)
                            .need(match reel {
                                Some(mm) => format!(
                                    "{} {} mm{}",
                                    tr("hose reel with a hose of inner diameter"),
                                    num(mm, 0),
                                    if hydrant_ok {
                                        format!(" {}", tr("or a wall hydrant"))
                                    } else {
                                        String::new()
                                    }
                                ),
                                None => tr("hose reel"),
                            })
                            .have(if d.fire.kind == FireKind::WallHydrant {
                                tr("wall hydrant")
                            } else {
                                format!("{} {} mm", tr("hose"), num(d.fire.hose_mm, 0))
                            })
                            .article(article),
                        );
                    }
                }
            }
        }
    }
}

/// vyhl. 699/2004 § 12 ods. 6 (STN 92 0400, 5.3): a hose system's valve
/// at most 1.3 m above the floor. A hydrant on the fire main: its valve's
/// height; a cabinet of the catalogue: its valve is inside it, so a
/// cabinet whose top is not higher meets it, one whose underside is
/// higher does not, and in between the maker's drawing tells.
fn hose_heights(model: &Model, out: &mut Vec<Finding>) {
    use crate::fireequip::{self, VALVE_MAX};
    let devices: Vec<fireequip::Placed> = fireequip::placed(model)
        .into_iter()
        .filter(|p| p.fire.is_hose())
        .collect();
    if devices.is_empty() {
        return;
    }
    let need = format!(
        "{} {} m {}",
        tr("valve at most"),
        num(VALVE_MAX, 1),
        tr("above the floor")
    );
    let mut all_ok = true;
    for d in &devices {
        let (verdict, have) = if d.on_pipe {
            (
                if d.top <= VALVE_MAX + 1e-6 {
                    Verdict::Complies
                } else {
                    Verdict::Fails
                },
                format!("{} {} m", tr("valve"), num(d.top, 2)),
            )
        } else if d.top <= VALVE_MAX + 1e-6 {
            (
                Verdict::Complies,
                format!("{} {} m", tr("top of the cabinet"), num(d.top, 2)),
            )
        } else if d.bottom > VALVE_MAX + 1e-6 {
            (
                Verdict::Fails,
                format!("{} {} m", tr("underside of the cabinet"), num(d.bottom, 2)),
            )
        } else {
            (
                Verdict::NeedsInput,
                format!(
                    "{} {}–{} m: {}",
                    tr("cabinet"),
                    num(d.bottom, 2),
                    num(d.top, 2),
                    tr("check the valve's height in the maker's drawing, or set the cabinet lower")
                ),
            )
        };
        if verdict != Verdict::Complies {
            all_ok = false;
            out.push(
                Finding::new(
                    Step::Water,
                    verdict,
                    format!("{} {}", tr("Height of the hose device"), d.name),
                )
                .at(d.id)
                .need(need.clone())
                .have(have)
                .article("vyhl. 699/2004 § 12 ods. 6; STN 92 0400, 5.3"),
            );
        }
    }
    if all_ok {
        let highest = devices.iter().map(|d| d.top).fold(0.0, f64::max);
        out.push(
            Finding::new(
                Step::Water,
                Verdict::Complies,
                tr("Height of the hose devices"),
            )
            .need(need)
            .have(format!(
                "{} {}, {} {} m",
                devices.len(),
                tr("placed"),
                tr("highest valve or cabinet top"),
                num(highest, 2)
            ))
            .article("vyhl. 699/2004 § 12 ods. 6; STN 92 0400, 5.3"),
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
        production_rows(model, &z, out);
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
                .have(tr(if z.incomplete {
                    "none: the zone's pv is not worked out"
                } else {
                    "none: taken as the remaining corridor area (4.2.5)"
                }))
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
                .need(match z.size_0802 {
                    Some((l, w)) => format!(
                        "{} {} m² ({} {} × {} m, 6.3.7)",
                        tr("fire storey at most"),
                        num(z.smax.unwrap_or(0.0), 0),
                        tr("length × width"),
                        num(l, 1),
                        num(w, 1)
                    ),
                    None => format!(
                        "{} {} m²",
                        tr("fire storey at most"),
                        num(z.smax.unwrap_or(0.0), 0)
                    ),
                })
                .have(format!("{} m²", num(z.storey_area, 1)))
                .article(if z.size_0802.is_some() {
                    "STN 73 0802, 6.3.2 a), 6.3.7, tab. 10 až 12"
                } else {
                    "STN 92 0201-1"
                }),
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

/// A production zone's equivalent fire duration and its grade by
/// table 1 of STN 92 0201-2, row by row as the norms work them out.
fn production_rows(model: &Model, z: &crate::firerisk::ZoneRisk, out: &mut Vec<Finding>) {
    let Some(p) = crate::fireprod::zone(model, z) else {
        return;
    };
    let what = format!("{} {}", tr("Fire zone"), z.code);
    if !p.missing.is_empty() {
        out.push(
            Finding::new(Step::Zones, Verdict::NeedsNorm, what)
                .at(z.first)
                .need(format!(
                    "{} {} ({})",
                    tr("table"),
                    p.missing.join(", "),
                    tr("pbs-tabulky of version 1.0-2 or later")
                ))
                .article("STN 92 0201-1, 5.6 až 5.10; STN 92 0201-2, 3.2"),
        );
        return;
    }
    for &room in &p.no_group {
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
            .need(tr("its group of establishments (annex I)"))
            .have(tr(
                "none: Ki = 1,6 taken (5.9.10); the zone is not taken as without fire risk",
            ))
            .article("STN 92 0201-1, 5.9.9, 5.9.10, príl. I"),
        );
    }
    if p.concentrated {
        out.push(
            Finding::new(Step::Zones, Verdict::NeedsInput, what.clone())
                .at(z.first)
                .need(tr("the equivalent fire duration τem of its concentrated fire load: not worked out by the program; give the grade in Fire calculation parameters"))
                .article("STN 92 0201-1, 5.6.6, 5.7.3; STN 92 0201-2, 3.2"),
        );
        return;
    }
    let n = |v: f64, d: usize| if v.is_finite() { num(v, d) } else { "?".into() };
    let mut have = format!(
        "p = {} kg/m², k1 = {}, Sk = {} m², k3 = {}, F0 = {} m½, γ = {}, vv = {} kg/(m²·min), τ = {} min, K = {}{}, F1 = {} m½",
        n(z.p, 2),
        n(p.k1, 3),
        n(p.sk, 1),
        n(p.k3, 2),
        n(p.fo, 4),
        n(p.gamma, 2),
        n(p.vv, 3),
        n(p.tau, 1),
        n(p.k, 2),
        if p.k_assumed {
            format!(" ({})", tr("1,6 where no group"))
        } else {
            String::new()
        },
        n(p.f1, 4),
    );
    match p.te {
        Some(te) => have = format!("{have}; τe = {} min", n(te, 1)),
        None => have = format!("{have}; τe = ?"),
    }
    out.push(
        Finding::new(
            Step::Zones,
            Verdict::Info,
            format!("{}: {}", what, tr("equivalent fire duration")),
        )
        .at(z.first)
        .have(have)
        .article("STN 92 0201-1, 4.4, 5.6.5, 5.7.1, 5.8, 5.9, 5.10.1, tab. 3, príl. F, G"),
    );
    if p.no_risk {
        out.push(
            Finding::new(
                Step::Zones,
                Verdict::Info,
                format!("{}: {}", what, tr("without fire risk")),
            )
            .at(z.first)
            .have(tr("non-combustible structural system, no concentrated fire load, τe ≤ 7,5 min, no establishments of groups 6 and 7"))
            .article("STN 92 0201-1, 5.2.3"),
        );
        return;
    }
    if let Some(g) = p.te.and_then(|_| crate::fireprod::grade(model, z, &p)) {
        out.push(
            Finding::new(
                Step::Zones,
                Verdict::Info,
                format!("{}: {}", what, tr("fire safety grade by table 1")),
            )
            .at(z.first)
            .have(format!(
                "k5 = {}, k6 = {}, k8 = k5·k6/2,4 = {}{}; τe·k8 = {} min, {} {}; SPB {}",
                n(g.k5, 2),
                n(g.k6, 2),
                n(g.k8, 3),
                if g.k8_cut {
                    format!(
                        " ({})",
                        tr("at most 1,55 for a mixed or combustible system")
                    )
                } else {
                    String::new()
                },
                n(g.product, 1),
                tr("storeys of the building"),
                g.storeys,
                g.grade
                    .map(creabim_core::firecode::roman)
                    .unwrap_or_else(|| "?".into())
            ))
            .article("STN 92 0201-2, 3.2, 3.2.1, tab. 1; STN 92 0201-1, 6.5, 6.6"),
        );
    }
    out.push(
        Finding::new(
            Step::Zones,
            Verdict::Info,
            format!("{}: {}", what, tr("greatest area of a production zone")),
        )
        .at(z.first)
        .have(tr(
            "not worked out by the program yet (equation (49) with p2, k5, k6, k7)",
        ))
        .article("STN 92 0201-1, 6.3"),
    );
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
        let zg = risks
            .iter()
            .find(|z| z.code == *code)
            .map(|z| crate::firegrade::zone_grade(model, z));
        let worked = zg.as_ref().and_then(|g| g.grade);
        // how it was found, and STN 73 0834's easing
        let basis = zg.as_ref().map_or(String::new(), |g| {
            let mut b = tr(g.basis.label());
            if let Some(before) = g.before_easing {
                b = format!(
                    "{b}; {} {} → {} (STN 73 0834, 3.2.2)",
                    tr("eased for a change of group II:"),
                    roman(before),
                    worked.map(roman).unwrap_or_default()
                );
            }
            b
        });
        match (c.grade, worked) {
            // worked out: the drawings write it after the code (George
            // 2026-12-04: "veď my to počítame")
            (None, Some(w)) => out.push(
                Finding::new(Step::Zones, Verdict::Complies, what.clone())
                    .at(*first)
                    .need(format!(
                        "{} {} ({basis})",
                        tr("fire safety grade"),
                        roman(w)
                    ))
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
            (_, None) => out.push(
                Finding::new(Step::Zones, Verdict::NeedsInput, what.clone())
                    .at(*first)
                    .need(match zg.as_ref().and_then(|g| g.missing) {
                        Some(m) => tr(m),
                        None => tr(
                            "its fire safety grade: worked out from pv once the zone's data are in",
                        ),
                    })
                    .have(match c.grade {
                        Some(g) => format!("{} {}", tr("in the code"), roman(g)),
                        None => tr("no grade"),
                    })
                    .article(if c.grade.is_none() {
                        CODE_GRADE
                    } else {
                        "STN 92 0201-2, 3"
                    }),
            ),
            (Some(g), Some(w)) if g == w => out.push(
                Finding::new(Step::Zones, Verdict::Complies, what.clone())
                    .at(*first)
                    .need(format!(
                        "{} {} ({basis})",
                        tr("fire safety grade"),
                        roman(w)
                    ))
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
                .need(format!(
                    "{} {} ({basis})",
                    tr("fire safety grade"),
                    roman(w)
                ))
                .have(format!("{} {}", tr("in the code"), roman(g)))
                .article("STN 92 0201-1"),
            ),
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
    if crate::firerisk::by_0802(model) {
        distances_0802(model, out);
        return;
    }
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

/// A change by STN 73 0802: each plane's separation distance as annex
/// E gives it for the zone's whole wall (9.4.7), and what 9.4 asks
/// beyond it.
fn distances_0802(model: &Model, out: &mut Vec<Finding>) {
    let mut seen: Vec<(String, i64, i64)> = vec![];
    for p in crate::firedistance::spaces(model, None, None) {
        let key = (
            p.zone.clone(),
            (p.d * 100.0).round() as i64,
            (p.lu * 100.0).round() as i64,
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
            .need(tr("annex E by the zone's whole wall in the plane: l, hu and po = Spo/Sp; partly fire-open areas a quarter; at least 0,37·hc"))
            .have(format!(
                "l = {} m, hu = {} m, po = {} %, pv = {}; d = {} m",
                num(p.lu, 2),
                num(p.hu, 2),
                num(p.po, 1),
                p.pv.map_or("–".into(), |v| num(v, 1)),
                num(p.d, 2)
            ))
            .article("STN 73 0802, 9.4.3, 9.4.5, 9.4.7, príloha E"),
        );
    }
    if let Some((f, hc)) = crate::firedistance::falling_0802(model) {
        out.push(
            Finding::new(Step::Walls, Verdict::Info, tr("Falling parts of the building"))
                .need(tr("the separation distance at least 0,37·hc, hc from the first storey's floor to the eave (pitch under 30°) or the ridge"))
                .have(format!(
                    "{} · {} = {} m",
                    num(f, 2),
                    num(hc, 2),
                    num(f * hc, 2)
                ))
                .article("STN 73 0802, 9.4.5, 9.4.8"),
        );
    }
    out.push(
        Finding::new(
            Step::Walls,
            Verdict::Info,
            tr("Separation distances of the change"),
        )
        .need(tr("in one plane with fire-open areas far apart, d also for each area on its own, the greater holds (9.4.1); areas over 30 m above the first storey's floor are not counted (9.4.2); 0,37·hc not with non-combustible walls and roofs (9.4.6 a)): check them"))
        .article("STN 73 0802, 9.4.1, 9.4.2, 9.4.6"),
    );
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
    let by0802 = s.regime() == Regime::Change0802;
    let first = crate::firezones::fire_height(model).and_then(|h| level_elevation(model, h.first));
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
        if by0802 {
            if p.table {
                routes_0802(model, s, e, &what, first, out);
            }
        } else {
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
    // the building as a whole, by each way out (STN 73 0802: tab. 17 in
    // routes_0802)
    for e in evs.iter().filter(|e| e.single && p.table && !by0802) {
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

/// How far the fire brigade's vehicles get (decree 94/2004 Z. z. § 82):
/// the access roads are the outlines of ground surface fire vehicles
/// drive ([`creabim_core::utility::GroundSurface::is_fire_access`]).
#[derive(Clone, Debug, PartialEq)]
pub struct AccessRoad {
    /// The access road nearest the building and straight from it to the
    /// nearest outer wall's face, m.
    pub to_building: Option<(ElementId, f64)>,
    /// The entrance marks of the site plan (Vstup do objektu), each with
    /// the access road nearest it and the straight distance, m.
    pub entrances: Vec<(ElementId, ElementId, f64)>,
    /// The access roads on the plot (not a road by kind): each its
    /// length, the greatest distance across it, m.
    pub drives: Vec<(ElementId, f64)>,
    /// The turning areas laid from a figure of the draft STN 73 6110
    /// (14.1): each its outline and figure.
    pub turnings: Vec<(
        ElementId,
        Vec<glam::DVec2>,
        creabim_core::turning::TurningFigure,
    )>,
}

impl AccessRoad {
    /// The entrance the brigade comes in by: the nearest the roads.
    pub fn entrance(&self) -> Option<(ElementId, ElementId, f64)> {
        self.entrances
            .iter()
            .copied()
            .min_by(|a, b| a.2.total_cmp(&b.2))
    }

    /// Whether any access road is drawn.
    pub fn any(&self) -> bool {
        self.to_building.is_some() || !self.entrances.is_empty() || !self.drives.is_empty()
    }
}

/// § 82 (1): 30 m, a family house 50 m.
pub fn access_limit(kind: Kind) -> f64 {
    if kind == Kind::HousingA {
        50.0
    } else {
        30.0
    }
}

fn seg_point(a: glam::DVec2, b: glam::DVec2, p: glam::DVec2) -> f64 {
    let ab = b - a;
    let t = if ab.length_squared() > 1e-12 {
        ((p - a).dot(ab) / ab.length_squared()).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (a + ab * t).distance(p)
}

fn seg_seg(a: glam::DVec2, b: glam::DVec2, c: glam::DVec2, d: glam::DVec2) -> f64 {
    let cross = |u: glam::DVec2, v: glam::DVec2| u.x * v.y - u.y * v.x;
    let (r, q) = (b - a, d - c);
    let den = cross(r, q);
    if den.abs() > 1e-12 {
        let t = cross(c - a, q) / den;
        let u = cross(c - a, r) / den;
        if (0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u) {
            return 0.0;
        }
    }
    seg_point(a, b, c)
        .min(seg_point(a, b, d))
        .min(seg_point(c, d, a))
        .min(seg_point(c, d, b))
}

fn inside(poly: &[glam::DVec2], p: glam::DVec2) -> bool {
    let mut odd = false;
    let n = poly.len();
    for i in 0..n {
        let (a, b) = (poly[i], poly[(i + 1) % n]);
        if (a.y > p.y) != (b.y > p.y) && p.x < a.x + (p.y - a.y) / (b.y - a.y) * (b.x - a.x) {
            odd = !odd;
        }
    }
    odd
}

/// Straight from the outline `poly` to the segment `a`–`b`, m: none
/// inside it.
fn poly_seg(poly: &[glam::DVec2], a: glam::DVec2, b: glam::DVec2) -> f64 {
    if inside(poly, a) || inside(poly, b) {
        return 0.0;
    }
    let n = poly.len();
    (0..n)
        .map(|i| seg_seg(poly[i], poly[(i + 1) % n], a, b))
        .fold(f64::INFINITY, f64::min)
}

/// The access roads of the site plan and how far they are from the
/// building and its entrances, straight in plan.
pub fn access_road(model: &Model) -> AccessRoad {
    let mut roads: Vec<(ElementId, Vec<glam::DVec2>, bool)> = vec![];
    let mut turnings = vec![];
    let mut entries: Vec<(ElementId, glam::DVec2)> = vec![];
    for e in model.iter() {
        // a road or footpath laid along its axis (crate::roadplan) that
        // fire vehicles drive: a drive on the plot
        if let Some((r, _)) = crate::roadplan::road_of(model, e.id) {
            if r.is_fire_access() {
                if let ElementKind::Site(s) = &e.kind {
                    if let creabim_core::site::SiteForm::Area { boundary, .. } = &s.form {
                        if boundary.len() >= 3 {
                            roads.push((e.id, boundary.clone(), false));
                        }
                    }
                }
            }
            continue;
        }
        let ElementKind::Sketch(sk) = &e.kind else {
            continue;
        };
        if sk.mark == Some(creabim_core::utility::SiteMark::EntryBuilding) {
            if let Some(p) = sk.points.first() {
                entries.push((e.id, sk.plane.to_model(*p).truncate()));
            }
            continue;
        }
        let Some(g) = &sk.surface else {
            continue;
        };
        if !sk.closed || sk.net.is_some() || sk.mark.is_some() || !g.is_fire_access() {
            continue;
        }
        let poly: Vec<glam::DVec2> = sk
            .points
            .iter()
            .map(|p| sk.plane.to_model(*p).truncate())
            .collect();
        if poly.len() >= 3 {
            // a turning area is no drive of its own
            if let Some(t) = g.turning {
                turnings.push((e.id, poly.clone(), t.figure));
            }
            roads.push((e.id, poly, g.kind.is_road() || g.turning.is_some()));
        }
    }
    let mut out = AccessRoad {
        to_building: None,
        entrances: vec![],
        drives: vec![],
        turnings,
    };
    let walls = crate::firezones::outer_walls(model);
    for (id, poly, road) in &roads {
        if !road {
            let mut len: f64 = 0.0;
            for a in poly {
                for b in poly {
                    len = len.max(a.distance(*b));
                }
            }
            out.drives.push((*id, len));
        }
        let d = walls
            .iter()
            .map(|w| (poly_seg(poly, w.wall.start, w.wall.end) - w.wall.thickness / 2.0).max(0.0))
            .fold(f64::INFINITY, f64::min);
        if d.is_finite() && out.to_building.is_none_or(|x| d < x.1) {
            out.to_building = Some((*id, d));
        }
    }
    for (eid, p) in entries {
        let best = roads
            .iter()
            .map(|(id, poly, _)| (*id, poly_seg(poly, p, p)))
            .min_by(|a, b| a.1.total_cmp(&b.1));
        if let Some((rid, d)) = best {
            out.entrances.push((eid, rid, d));
        }
    }
    out
}

/// The access road for fire vehicles (§ 82): how far it leads to the
/// building and the entrance, its width and bearing, gates, turning.
fn access_roads(model: &Model, s: &FireSetup, out: &mut Vec<Finding>) {
    const WHAT: &str = "Access road for fire vehicles";
    if s.access_exempt {
        out.push(
            Finding::new(Step::Access, Verdict::Info, tr(WHAT))
                .need(tr("not built to a free-standing building where its cost would be out of proportion, or in a hard-to-reach or remote place; the fire brigade's authority must accept the reason"))
                .have(if s.access_exempt_reason.trim().is_empty() {
                    tr("reason not given")
                } else {
                    s.access_exempt_reason.trim().to_string()
                })
                .article("vyhl. 94/2004 § 82 ods. 2"),
        );
        if s.access_exempt_reason.trim().is_empty() {
            out.push(
                Finding::new(Step::Access, Verdict::NeedsInput, tr(WHAT))
                    .need(tr("the reason in Project information → Fire safety"))
                    .article("vyhl. 94/2004 § 82 ods. 2"),
            );
        }
        return;
    }
    let a = access_road(model);
    let limit = access_limit(s.kind);
    let need = format!(
        "{} {} m{}",
        tr("leads to within"),
        num(limit, 0),
        if s.kind == Kind::HousingA {
            format!(" ({})", tr("family house"))
        } else {
            String::new()
        }
    );
    if !a.any() {
        out.push(
            Finding::new(Step::Access, Verdict::NeedsInput, tr(WHAT))
                .need(format!(
                    "{}: {}",
                    need,
                    tr("draw the road in the site plan as a Kind of surface (asphalt or concrete road), or switch a drive on as an access road")
                ))
                .article("vyhl. 94/2004 § 82 ods. 1"),
        );
        return;
    }
    let straight = tr("straight in plan; along the way the brigade walks it is longer");
    if let Some((id, d)) = a.to_building {
        out.push(
            Finding::new(
                Step::Access,
                if d <= limit + 1e-6 {
                    Verdict::Complies
                } else {
                    Verdict::Fails
                },
                format!("{} – {}", tr(WHAT), tr("to the building")),
            )
            .at(id)
            .need(need.clone())
            .have(format!("{} m, {}", num(d, 1), straight))
            .article("vyhl. 94/2004 § 82 ods. 1"),
        );
    }
    match a.entrance() {
        Some((eid, _, d)) => out.push(
            Finding::new(
                Step::Access,
                if d <= limit + 1e-6 {
                    Verdict::Complies
                } else {
                    Verdict::Fails
                },
                format!(
                    "{} – {}",
                    tr(WHAT),
                    tr("to the entrance for the intervention")
                ),
            )
            .at(eid)
            .need(need.clone())
            .have(format!("{} m, {}", num(d, 1), straight))
            .article("vyhl. 94/2004 § 82 ods. 1"),
        ),
        None => out.push(
            Finding::new(
                Step::Access,
                Verdict::NeedsInput,
                format!(
                    "{} – {}",
                    tr(WHAT),
                    tr("to the entrance for the intervention")
                ),
            )
            .need(format!(
                "{}: {}",
                need,
                tr("set the mark Entrance to the building in the site plan")
            ))
            .article("vyhl. 94/2004 § 82 ods. 1"),
        ),
    }
    let failed = a.to_building.is_some_and(|x| x.1 > limit + 1e-6)
        || a.entrance().is_some_and(|x| x.2 > limit + 1e-6);
    if failed {
        out.push(
            Finding::new(Step::Access, Verdict::Info, tr(WHAT))
                .need(tr("lead a drive on the plot (at least 3 m wide, 80 kN on one axle) nearer and switch it on as an access road, or for a free-standing building give the reason why none is built"))
                .article("vyhl. 94/2004 § 82 ods. 1, 2"),
        );
    }
    for (id, len) in &a.drives {
        // a turning area laid at it (touching, or within a metre)
        let poly = match model.get(*id).map(|e| &e.kind) {
            Some(ElementKind::Sketch(sk)) => sk
                .points
                .iter()
                .map(|p| sk.plane.to_model(*p).truncate())
                .collect(),
            Some(ElementKind::Site(s)) => match &s.form {
                creabim_core::site::SiteForm::Area { boundary, .. } => boundary.clone(),
                _ => vec![],
            },
            _ => vec![],
        };
        let turning = a.turnings.iter().find(|(_, t, _)| {
            poly.len() >= 3
                && (0..t.len()).any(|i| poly_seg(&poly, t[i], t[(i + 1) % t.len()]) < 1.0)
        });
        // a road laid along its axis knows its width and build-up
        let road = crate::roadplan::road_of(model, *id);
        let mut width = Finding::new(
            Step::Access,
            match road {
                Some((r, _)) if r.total_width() + 1e-9 >= creabim_core::road::FIRE_WIDTH => {
                    Verdict::Complies
                }
                Some(_) => Verdict::Fails,
                None => Verdict::Info,
            },
            tr("Access road on the plot"),
        )
        .at(*id)
        .need(tr(
            "a free width of at least 3 m, without a parking lane; at least 80 kN on one axle",
        ))
        .article("vyhl. 94/2004 § 82 ods. 3");
        if let Some((r, b)) = road {
            width = width.have(format!(
                "{} {} m{}",
                tr("width"),
                num(r.total_width(), 2),
                creabim_core::paving::buildup(b)
                    .map(|b| format!(", {} {}", tr("build-up"), crate::roadplan::short(b.name)))
                    .unwrap_or_default()
            ));
        }
        out.push(width);
        out.push(
            Finding::new(Step::Access, Verdict::Info, tr("Access road on the plot"))
                .at(*id)
                .need(tr(
                    "gateways onto it and passages on it at least 3,5 m wide and 4,5 m high",
                ))
                .article("vyhl. 94/2004 § 82 ods. 4"),
        );
        out.push(
            Finding::new(
                Step::Access,
                if *len <= 50.0 + 1e-6 || turning.is_some() {
                    Verdict::Complies
                } else {
                    Verdict::NeedsInput
                },
                tr("Turning at the end of the access road"),
            )
            .at(*id)
            .need(tr("a dead-end one-lane access road longer than 50 m: a loop or an area to turn the vehicle at its end"))
            .have(match turning {
                Some((_, _, f)) => format!(
                    "{} {} m, {} {}",
                    tr("length"),
                    num(*len, 1),
                    tr("turning area of the draft STN 73 6110, fig."),
                    f.number()
                ),
                None => format!("{} {} m", tr("length"), num(*len, 1)),
            })
            .article("vyhl. 94/2004 § 82 ods. 5"),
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

/// Annex 1's item, DN and tank, with the zone's code and area.
type WorstZone = ((u8, u32, u32), String, f64);

/// Annex 1, § 6 (2) of decree 699/2004: the zone that needs most water
/// (its item, DN and tank, code and area), and whether a zone has no row.
fn worst_water_zone(
    model: &Model,
    s: &FireSetup,
    risks: &[crate::firerisk::ZoneRisk],
) -> (Option<WorstZone>, bool) {
    let p = persons(model);
    let many = |limit: u32| {
        matches!(
            s.kind,
            Kind::HousingB | Kind::Health | Kind::HealthBeds | Kind::Social
        ) && p.total > limit
    };
    let one_storey = crate::firezones::fire_height(model).is_none_or(|h| h.above <= 1);
    let mut worst: Option<WorstZone> = None;
    let mut no_row = false;
    for z in risks {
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
    (worst, no_row)
}

/// What the fire report says of the water for fire fighting: the item
/// of annex 1 of decree 699/2004, the least DN and tank, Q at 0,8 and
/// 1,5 m/s of STN 92 0400 tab. 2 where the tables are loaded, and the
/// zone that sets it.
#[derive(Clone, Debug, PartialEq)]
pub struct WaterNeed {
    pub item: u8,
    pub dn: u32,
    pub tank: u32,
    pub q: Option<(String, String)>,
    pub zone: String,
    pub area: f64,
}

/// The water for fire fighting the zones need; none where the kind of
/// building is not set, there are no zones, or annex 1 has no row.
pub fn water_need(model: &Model) -> Option<WaterNeed> {
    let s = setup(model);
    if s.kind == Kind::Unset {
        return None;
    }
    let risks = crate::firerisk::zones(model);
    let (worst, no_row) = worst_water_zone(model, &s, &risks);
    if no_row {
        return None;
    }
    let ((item, dn, tank), zone, area) = worst?;
    let q = crate::firerisk::table(model, "fire_water_q").and_then(|t| {
        let key = item.to_string();
        t.row(&key)?;
        Some((
            t.cell(&key, "q08").to_string(),
            t.cell(&key, "q15").to_string(),
        ))
    });
    Some(WaterNeed {
        item,
        dn,
        tank,
        q,
        zone,
        area,
    })
}

/// The hydrants drawn in the site plan, with their straight distance to
/// the nearest outer wall's face, m.
pub fn hydrant_distances(model: &Model) -> Vec<(ElementId, f64)> {
    let walls = crate::firezones::outer_walls(model);
    model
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
        .filter_map(|(id, at)| {
            let d = walls
                .iter()
                .map(|w| {
                    let (a, b) = (w.wall.start, w.wall.end);
                    let ab = b - a;
                    let t = if ab.length_squared() > 1e-12 {
                        ((at - a).dot(ab) / ab.length_squared()).clamp(0.0, 1.0)
                    } else {
                        0.0
                    };
                    (a + ab * t).distance(at) - w.wall.thickness / 2.0
                })
                .fold(f64::INFINITY, f64::min);
            d.is_finite().then_some((id, d))
        })
        .collect()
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
    let (worst, no_row) = worst_water_zone(model, s, &risks);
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
        // a hose device placed in the plans is a designed one too
        let designed = s.hose_device
            || crate::fireequip::placed(model)
                .iter()
                .any(|d| d.fire.is_hose());
        out.push(
            Finding::new(
                Step::Water,
                if designed {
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
            .have(tr(if designed { "designed" } else { "not designed" }))
            .article("vyhl. 699/2004 § 10 ods. 2 písm. c)"),
        );
        let mut required: Option<(Option<f64>, bool, &'static str)> = None;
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
            required = Some((
                fireparams::number(&c("reel_hose")),
                fireparams::number(&c("hydrant_q")).is_some(),
                article,
            ));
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
        if designed {
            out.push(
                Finding::new(Step::Water, Verdict::Info, tr("Hose devices"))
                    .need(tr("the farthest place of the zone at most 20 m from a wall hydrant or 30 m from a hose reel along the hose; valve at most 1,3 m above the floor; at least 0,2 MPa at the least favourable outlet; protected from frost"))
                    .article("vyhl. 699/2004 § 10 ods. 4, § 12 ods. 4, 6, 7"),
            );
        }
        hose_placement(model, &wanted, required, out);
    }
    hose_heights(model, out);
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
    for (id, d) in hydrant_distances(model) {
        let id = &id;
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
    /// school. George 2026-12-15: the program finds the rule itself by
    /// the kind of building, never asking it.
    #[test]
    fn the_grade_rule_follows_the_kind_of_building() {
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
        let how = |m: &Model| {
            rows(m, Step::Setup)
                .into_iter()
                .find(|f| f.verdict == Verdict::Info && f.article.starts_with("STN 92 0201-2, 3.2"))
                .map(|f| f.have)
                .unwrap_or_default()
        };
        assert!(how(&m).contains("table 2 (3.3)"), "{}", how(&m));
        assert!(
            !rows(&m, Step::Setup)
                .iter()
                .any(|f| f.verdict == Verdict::NeedsInput
                    && f.article.starts_with("STN 92 0201-2, 3"))
        );
        info.fire_setup.kind = Kind::HousingA;
        creabim_core::set_project(&m, info.clone())
            .apply(&mut m)
            .unwrap();
        assert!(how(&m).contains("group A"), "{}", how(&m));
        // a building kind not chosen keeps the table's rule, and says so
        info.fire_setup.kind = Kind::Unset;
        creabim_core::set_project(&m, info).apply(&mut m).unwrap();
        assert!(
            how(&m).contains("until the kind of building is chosen"),
            "{}",
            how(&m)
        );
    }

    #[test]
    fn a_change_by_stn_73_0802_says_what_it_takes_from_the_norm() {
        let m = with_setup(FireSetup {
            work: Work::Change,
            pbs_by_2000: true,
            pd_by_1981: false,
            kind: Kind::HealthBeds,
            ..Default::default()
        });
        let r = rows(&m, Step::Setup);
        assert!(!r
            .iter()
            .any(|f| f.verdict == Verdict::NeedsNorm && f.article == "STN 73 0802"));
        assert!(r
            .iter()
            .any(|f| f.verdict == Verdict::Info
                && f.article == "vyhl. 94/2004 § 98 ods. 2; STN 73 0802"));
        assert!(r.iter().any(|f| f.article == "STN 73 0802, 8"));
        assert!(r.iter().any(|f| f.article == "vyhl. 94/2004 § 98 ods. 1"));
        // the grades come from the norm's own table
        assert!(r
            .iter()
            .any(|f| f.need.contains("fire_grade_0802") && f.article == "STN 73 0802, 6.2"));
    }

    /// A made-up table in the layout of `change_0834` (not the norm's
    /// values).
    const CHANGE: &str = "#table change_0834\n#columns key\tvalue\tnote\n\
        ceilings_two\t40\t\nceilings_other\t20\t\nextension\t40\t\nroom_area\t90\t\n\
        opening_grow\t0,2\t\nkeep_resistance\t40\t\nreduce_iv\t1\t\nan_limit\t1,2\t\n\
        reduce_v_high_an\t1\t\nreduce_v_low_an\t2\t\noccupancy_plus\t20\t\n\
        escape_factor\t1,5\t\nescape_pn\t25\t\nescape_an\t1,2\t\ndistance_pn\t40\t\n";

    /// George 2026-12-15: STN 73 0834 is in the program, its group found
    /// from the model; a change of use is group II, the designer's
    /// choice group III.
    #[test]
    fn a_change_by_stn_73_0834_gets_its_group() {
        let mut m = with_setup(FireSetup {
            work: Work::Change,
            pbs_by_2000: true,
            pd_by_1981: true,
            kind: Kind::HealthBeds,
            ..Default::default()
        });
        let group = |m: &Model| {
            rows(m, Step::Setup)
                .into_iter()
                .find(|f| f.article == "STN 73 0834, 2.1, 2.2")
                .map(|f| f.have)
        };
        // without its table: said so, nothing worked out
        assert!(rows(&m, Step::Setup)
            .iter()
            .any(|f| f.verdict == Verdict::NeedsNorm && f.article == "STN 73 0834"));
        assert_eq!(group(&m), None);
        let mut info = m.project_info().map(|p| p.1.clone()).unwrap();
        info.fire_params = creabim_core::fireparams::parse(CHANGE);
        creabim_core::set_project(&m, info.clone())
            .apply(&mut m)
            .unwrap();
        assert!(!rows(&m, Step::Setup)
            .iter()
            .any(|f| f.verdict == Verdict::NeedsNorm && f.article.starts_with("STN 73 08")));
        assert!(group(&m).is_some_and(|g| g.starts_with("group I ") || g == "group I"));
        // the starter house has no renovation states: asked for
        assert!(rows(&m, Step::Setup)
            .iter()
            .any(|f| f.verdict == Verdict::NeedsInput && f.article == "STN 73 0834"));
        info.fire_setup.change_use = true;
        creabim_core::set_project(&m, info.clone())
            .apply(&mut m)
            .unwrap();
        assert!(
            group(&m).is_some_and(|g| g.starts_with("group II")),
            "{:?}",
            group(&m)
        );
        assert!(rows(&m, Step::Setup)
            .iter()
            .any(|f| f.article == "STN 73 0834, 3.2.2" && f.need.contains("an > 1,2")));
        info.fire_setup.as_group3 = true;
        creabim_core::set_project(&m, info).apply(&mut m).unwrap();
        assert!(
            group(&m).is_some_and(|g| g.starts_with("group III")),
            "{:?}",
            group(&m)
        );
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
    pub(super) fn crowded(setup: FireSetup) -> Model {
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

    /// A road outline `gap` m west of the house's walls, an entrance mark
    /// on the house's west face, and the access rows.
    fn road_rows(
        gap: f64,
        kind: creabim_core::utility::SurfaceKind,
        flag: Option<bool>,
    ) -> Vec<Finding> {
        road_rows_turning(gap, kind, flag, false)
    }

    /// As [`road_rows`], a turning area of figure 38 laid at the road's
    /// north end if `turn`.
    fn road_rows_turning(
        gap: f64,
        kind: creabim_core::utility::SurfaceKind,
        flag: Option<bool>,
        turn: bool,
    ) -> Vec<Finding> {
        let mut m = house(FireSetup {
            kind: Kind::HousingA,
            ..Default::default()
        });
        let walls = crate::firezones::outer_walls(&m);
        let west = walls
            .iter()
            .map(|w| w.wall.start.x.min(w.wall.end.x) - w.wall.thickness / 2.0)
            .fold(f64::INFINITY, f64::min);
        let y = walls
            .iter()
            .map(|w| w.wall.start.y)
            .fold(f64::INFINITY, f64::min)
            + 1.0;
        let x = west - gap;
        let mut road = creabim_core::Sketch::polyline(
            None,
            creabim_core::Workplane::ground(0.0),
            vec![
                glam::DVec2::new(x - 6.0, y - 40.0),
                glam::DVec2::new(x, y - 40.0),
                glam::DVec2::new(x, y + 40.0),
                glam::DVec2::new(x - 6.0, y + 40.0),
            ],
            true,
        );
        road.surface = Some(creabim_core::utility::GroundSurface {
            kind,
            note: String::new(),
            fire_access: flag,
            turning: None,
        });
        let mut entry = creabim_core::Sketch::polyline(
            None,
            creabim_core::Workplane::ground(0.0),
            vec![
                glam::DVec2::new(west - 1.0, y),
                glam::DVec2::new(west - 1.0, y + 1.0),
            ],
            false,
        );
        entry.mark = Some(creabim_core::utility::SiteMark::EntryBuilding);
        if turn {
            let area = creabim_core::turning::TurningArea::default();
            let s = creabim_core::turning::shape(area);
            let o = glam::DVec2::new(x - 3.0, y + 40.0);
            let mut t = creabim_core::Sketch::polyline(
                None,
                creabim_core::Workplane::ground(0.0),
                s.points
                    .iter()
                    .map(|p| o + glam::DVec2::Y.rotate(*p))
                    .collect(),
                true,
            );
            t.kinds = s.kinds;
            t.surface = Some(creabim_core::utility::GroundSurface {
                turning: Some(area),
                ..Default::default()
            });
            creabim_core::Transaction::new("t")
                .insert(creabim_core::Element::new("T", ElementKind::Sketch(t)))
                .apply(&mut m)
                .unwrap();
        }
        creabim_core::Transaction::new("r")
            .insert(creabim_core::Element::new("R", ElementKind::Sketch(road)))
            .insert(creabim_core::Element::new("E", ElementKind::Sketch(entry)))
            .apply(&mut m)
            .unwrap();
        rows(&m, Step::Access)
            .into_iter()
            .filter(|f| f.article.starts_with("vyhl. 94/2004 § 82"))
            .collect()
    }

    #[test]
    fn a_family_house_too_far_from_the_road_fails() {
        use creabim_core::utility::SurfaceKind;
        let to_building = tr("to the building");
        let far = road_rows(54.0, SurfaceKind::AsphaltRoad, None);
        let row = far.iter().find(|f| f.what.ends_with(&to_building)).unwrap();
        assert_eq!(row.verdict, Verdict::Fails);
        assert!(row.have.starts_with("54,0 m"), "{}", row.have);
        let entry = far
            .iter()
            .find(|f| {
                f.what
                    .ends_with(&tr("to the entrance for the intervention"))
            })
            .unwrap();
        assert_eq!(entry.verdict, Verdict::Fails);
        assert!(entry.have.starts_with("53,0 m"), "{}", entry.have);
        let near = road_rows(40.0, SurfaceKind::AsphaltRoad, None);
        assert!(near
            .iter()
            .filter(|f| f.what.starts_with(&tr("Access road for fire vehicles"))
                && f.verdict != Verdict::Info)
            .all(|f| f.verdict == Verdict::Complies));
        // a paved area is no access road until switched on
        let paved = road_rows(10.0, SurfaceKind::PavedArea, None);
        assert!(paved.iter().any(|f| f.verdict == Verdict::NeedsInput));
        let drive = road_rows(10.0, SurfaceKind::PavedArea, Some(true));
        let turn = drive
            .iter()
            .find(|f| f.article == "vyhl. 94/2004 § 82 ods. 5")
            .unwrap();
        assert_eq!(turn.verdict, Verdict::NeedsInput, "80 m long drive");
        // a turning area of the draft STN 73 6110 at its end
        let drive = road_rows_turning(10.0, SurfaceKind::PavedArea, Some(true), true);
        let turn = drive
            .iter()
            .find(|f| f.article == "vyhl. 94/2004 § 82 ods. 5")
            .unwrap();
        assert_eq!(turn.verdict, Verdict::Complies);
        assert!(turn.have.ends_with(" 38"), "{}", turn.have);
        assert_eq!(
            drive
                .iter()
                .filter(|f| f.article == "vyhl. 94/2004 § 82 ods. 5")
                .count(),
            1,
            "the turning area is no drive of its own"
        );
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

#[cfg(test)]
mod equipment_tests {
    use super::*;

    fn rows(m: &Model, step: Step) -> Vec<Finding> {
        check(m).into_iter().filter(|f| f.step == step).collect()
    }

    /// The starter house as a dwelling house of group B with the catalogue
    /// item `key` placed in a room of its ground floor, its underside at
    /// `offset` above the floor.
    fn with(key: &str, offset: f64) -> Model {
        let mut m = super::escape_tests::crowded(FireSetup {
            kind: Kind::HousingB,
            hose_device: true,
            ..Default::default()
        });
        // the largest room of the lowest storey with rooms
        let rooms: Vec<(ElementId, f64, glam::DVec2)> = m
            .iter()
            .filter_map(|e| match &e.kind {
                ElementKind::Room(r) => {
                    let s = creabim_core::room::shape(&m, e.id)?;
                    Some((
                        r.level,
                        creabim_core::polygon::signed_area2(&s.outline).abs(),
                        r.at,
                    ))
                }
                _ => None,
            })
            .collect();
        let level = creabim_core::levels::sorted(&m)
            .into_iter()
            .map(|l| l.0)
            .find(|l| rooms.iter().any(|r| r.0 == *l))
            .unwrap();
        let at = rooms
            .iter()
            .filter(|r| r.0 == level)
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .unwrap()
            .2;
        let c = creabim_core::catalogue::starter(key).unwrap();
        let (tx, t) = creabim_core::objects::add_to_model(&m, &c);
        tx.apply(&mut m).unwrap();
        let mut e = creabim_core::objects::instance(t, &c.name, level, at, 0.0);
        if let ElementKind::Object(o) = &mut e.kind {
            o.offset = offset;
        }
        creabim_core::Transaction::new("p")
            .insert(e)
            .apply(&mut m)
            .unwrap();
        m
    }

    #[test]
    fn an_extinguisher_hung_too_high_fails() {
        let low = rows(&with("starter/po/php-p6-ce-2", 0.87), Step::Extinguishers);
        assert!(
            low.iter().any(|f| f.verdict == Verdict::Complies
                && f.article == "vyhl. 347/2022 § 6 ods. 9"),
            "{low:#?}"
        );
        let high = rows(&with("starter/po/php-p6-ce-2", 1.2), Step::Extinguishers);
        assert!(high
            .iter()
            .any(|f| f.verdict == Verdict::Fails && f.article == "vyhl. 347/2022 § 6 ods. 9"));
    }

    #[test]
    fn a_hose_reach_is_checked_on_every_storey_of_the_zone() {
        let m = with("starter/po/navijak-d25-cervinka", 0.65);
        let r = rows(&m, Step::Water);
        let reach: Vec<&Finding> = r
            .iter()
            .filter(|f| f.what.starts_with(&tr("Reach of the hose devices")))
            .collect();
        // the ground floor within 30 m of the reel, the upper floor with
        // none of its own
        assert!(
            reach.iter().any(|f| f.verdict == Verdict::Complies),
            "{reach:#?}"
        );
        assert!(
            reach.iter().any(|f| f.verdict == Verdict::Fails
                && f.have == tr("no hose device of the zone on this storey")),
            "{reach:#?}"
        );
        // its cabinet's top at 1,3 m: the valve inside is no higher
        assert!(r
            .iter()
            .any(|f| f.what == tr("Height of the hose devices") && f.verdict == Verdict::Complies));
        let m = with("starter/po/navijak-d25-cervinka", 1.0);
        assert!(rows(&m, Step::Water)
            .iter()
            .any(|f| f.verdict == Verdict::NeedsInput
                && f.article == "vyhl. 699/2004 § 12 ods. 6; STN 92 0400, 5.3"));
    }
}
