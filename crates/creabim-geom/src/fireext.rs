//! Portable fire extinguishers (George 2026-12-06, STN 92 0202:2026
//! bought and read on his computer): how many a fire zone needs on each
//! storey and of what kind.
//!
//! ΣHJ = kHJ · S (STN 92 0202, 5.1.5, equations (3), (4)) with kHJ by
//! the level of fire danger the building's kind and figures give
//! (tables 5 to 16, the least favourable figure deciding, 5.1.1), and
//! the count of extinguishers n · HJ ≥ ΣHJ (annex C, (C.1)), at least
//! one (4.13); the buildings and spaces the norm counts by area or by
//! entrance instead (garages, dwelling houses' stairs). The bounds of
//! the levels, kHJ, the extinguishers' units (table 4) and the single
//! rules are read from the designer's parameter tables
//! (`extinguisher`, `extinguisher_k`, `extinguisher_rule`), never
//! written here.

use creabim_core::fireparams::{self, ParamTable};
use creabim_core::firesetup::{FireSetup, Kind};
use creabim_core::{ElementId, ElementKind, Model};

/// Table 4 of STN 92 0202: rows by extinguisher (`powder_6`...);
/// columns `name`, `a_rating`, `a_hj`, `b_rating`, `b_hj`.
pub const EXTINGUISHER: &str = "extinguisher";
/// Tables 5 to 16 of STN 92 0202: rows `t5.height`, `t5.area`... with
/// the upper bound of each level, and `t5.k`... with kHJ; columns `low`,
/// `lower_mid`, `upper_mid`, `high`, `very_high`.
pub const EXTINGUISHER_K: &str = "extinguisher_k";
/// Single values of STN 92 0202 (key, value) and the extinguisher the
/// designer counts with (`chosen`).
pub const EXTINGUISHER_RULE: &str = "extinguisher_rule";

/// The tables, in the order the parameter window lists them.
pub const TABLES: [&str; 3] = [EXTINGUISHER, EXTINGUISHER_K, EXTINGUISHER_RULE];

/// The levels of fire danger (3.1.1), the columns of `extinguisher_k`.
pub const LEVELS: [&str; 5] = ["low", "lower_mid", "upper_mid", "high", "very_high"];

/// The level's name.
pub fn level_label(i: usize) -> &'static str {
    match i {
        0 => "danger low",
        1 => "danger lower medium",
        2 => "danger upper medium",
        3 => "danger high",
        _ => "danger very high",
    }
}

/// A figure that decided a level: its name, value and the level.
#[derive(Clone, Debug, PartialEq)]
pub struct Rated {
    pub name: &'static str,
    pub value: f64,
    pub level: usize,
}

/// The extinguisher the count is made with.
#[derive(Clone, Debug, PartialEq)]
pub struct Unit {
    pub key: String,
    pub name: String,
    pub a_rating: String,
    pub b_rating: String,
    /// The fire units it counts for.
    pub hj: f64,
}

/// How a place's count was made.
#[derive(Clone, Debug, PartialEq)]
pub enum Basis {
    /// ΣHJ = kHJ · S by a table of levels.
    Units {
        table: &'static str,
        rated: Vec<Rated>,
        level: usize,
        k: f64,
        sum: f64,
    },
    /// One extinguisher on every area begun (garages 6.11.1, small shops
    /// 6.6.3): the area a piece is for.
    PerArea { per: f64 },
    /// The stairs of a dwelling house (6.9.4, 6.9.5): one for the
    /// storeys given and one for the dwellings given.
    Stairs {
        level: usize,
        storeys: usize,
        per_storeys: f64,
        per_flats: Option<f64>,
    },
}

/// A fire zone on a storey and the extinguishers it needs.
#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    pub zone: String,
    pub level: ElementId,
    /// A room of it, to show.
    pub room: ElementId,
    /// Its floor area on the storey, m².
    pub area: f64,
    pub basis: Basis,
    pub count: u32,
    pub article: &'static str,
}

/// What the norm says of the whole building, beside the counts.
#[derive(Clone, Debug, PartialEq)]
pub struct Note {
    pub text: String,
    pub article: &'static str,
}

/// The plan of the building's extinguishers.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Plan {
    pub unit: Option<Unit>,
    pub places: Vec<Place>,
    /// Places the norm leaves without extinguishers, and why (4.9).
    pub exempt: Vec<(String, ElementId, &'static str)>,
    pub notes: Vec<Note>,
    /// What the plan could not be made without: a table, a value.
    pub missing: Vec<String>,
    /// The building's kind asks none (4.9 i): dwellings).
    pub none: Option<Note>,
}

fn cell<'a>(t: Option<&'a ParamTable>, key: &str, col: &str) -> &'a str {
    t.map_or("", |t| t.cell(key, col).trim())
}

/// A single value of `extinguisher_rule`.
pub fn rule(model: &Model, key: &str) -> Option<f64> {
    fireparams::number(cell(
        crate::firerisk::table(model, EXTINGUISHER_RULE),
        key,
        "value",
    ))
}

/// The level a figure falls in by a row of bounds: the first whose
/// upper bound it does not pass ("do x" holds x itself); "∞" has no
/// bound and "–" no level.
pub fn level_of(t: &ParamTable, key: &str, value: f64) -> Option<usize> {
    t.row(key)?;
    for (i, c) in LEVELS.iter().enumerate() {
        let s = t.cell(key, c).trim();
        if s == "∞" {
            return Some(i);
        }
        if let Some(b) = fireparams::number(s) {
            if value <= b + 1e-9 {
                return Some(i);
            }
        }
    }
    None
}

/// The extinguisher the designer counts with.
pub fn unit(model: &Model) -> Option<Unit> {
    let t = crate::firerisk::table(model, EXTINGUISHER)?;
    let key = cell(
        crate::firerisk::table(model, EXTINGUISHER_RULE),
        "chosen",
        "value",
    );
    t.row(key)?;
    let hj = fireparams::number(t.cell(key, "a_hj"))?;
    Some(Unit {
        key: key.to_string(),
        name: t.cell(key, "name").to_string(),
        a_rating: t.cell(key, "a_rating").to_string(),
        b_rating: t.cell(key, "b_rating").to_string(),
        hj,
    })
}

/// A zone's rooms on each storey: the storey, a room, the floor area.
fn zone_storeys(model: &Model, rooms: &[ElementId]) -> Vec<(ElementId, ElementId, f64)> {
    let mut out: Vec<(ElementId, ElementId, f64)> = vec![];
    for &id in rooms {
        let Some(ElementKind::Room(r)) = model.get(id).map(|e| &e.kind) else {
            continue;
        };
        let area = creabim_core::room::shape(model, id)
            .map_or(0.0, |s| creabim_core::room::net_area(model, r, &s));
        match out.iter_mut().find(|l| l.0 == r.level) {
            Some(l) => l.2 += area,
            None => out.push((r.level, id, area)),
        }
    }
    out
}

fn begun(value: f64, per: f64) -> u32 {
    if per <= 0.0 {
        return 0;
    }
    ((value / per) - 1e-9).ceil().max(0.0) as u32
}

/// The plan for the model's fire zones.
pub fn plan(model: &Model, s: &FireSetup) -> Plan {
    let mut plan = Plan::default();
    if s.kind == Kind::Unset {
        return plan;
    }
    if s.kind == Kind::HousingA {
        plan.none = Some(Note {
            text: "not designed in dwellings and family houses; recommended".into(),
            article: "STN 92 0202, 4.9 písm. i), 6.9.6",
        });
        return plan;
    }
    let k_table = crate::firerisk::table(model, EXTINGUISHER_K);
    for (id, t) in [
        (EXTINGUISHER, crate::firerisk::table(model, EXTINGUISHER)),
        (EXTINGUISHER_K, k_table),
        (
            EXTINGUISHER_RULE,
            crate::firerisk::table(model, EXTINGUISHER_RULE),
        ),
    ] {
        if t.is_none() {
            plan.missing.push(id.into());
        }
    }
    plan.unit = unit(model);
    if plan.unit.is_none() && plan.missing.is_empty() {
        plan.missing.push(format!("{EXTINGUISHER_RULE}: chosen"));
    }
    let (Some(kt), Some(unit)) = (k_table, plan.unit.clone()) else {
        return plan;
    };
    let height = crate::firezones::fire_height(model);
    let h = height.as_ref().map_or(0.0, |h| h.height);
    let persons = crate::firecheck::persons(model);
    let min_count = rule(model, "min_count").unwrap_or(1.0) as u32;
    let small_storey = rule(model, "small_storey");
    let no_risk_area = rule(model, "no_risk_area");

    // the kinds the norm counts otherwise
    match s.kind {
        Kind::Industrial | Kind::Agricultural => {
            plan.missing.push(
                "the probability p1 of a fire zone (STN 92 0201-1) for table 14: not worked out by the program yet".into(),
            );
            return plan;
        }
        Kind::StoreOneStorey => {
            plan.missing.push(
                "the coefficient of danger As (STN 92 0201-1) for table 15: not worked out by the program yet".into(),
            );
            return plan;
        }
        Kind::School if s.school.key().is_none() => {
            plan.missing
                .push("the kind of school (Project information, Fire safety)".into());
            return plan;
        }
        _ => {}
    }
    let needs_persons = matches!(
        s.kind,
        Kind::School
            | Kind::Assembly
            | Kind::Exhibition
            | Kind::Health
            | Kind::HealthBeds
            | Kind::Childcare
            | Kind::Social
            | Kind::Hotel
            | Kind::Lodging
            | Kind::HousingB
    );
    if needs_persons && !persons.table {
        plan.missing
            .push("the number of persons: the occupancy table of STN 92 0241".into());
        return plan;
    }
    let e = persons.total as f64;

    if s.kind == Kind::HousingB {
        let mut rated = vec![];
        for (key, name, v) in [("t13.height", "h", h), ("t13.persons", "E", e)] {
            if let Some(l) = level_of(kt, key, v) {
                rated.push(Rated {
                    name,
                    value: v,
                    level: l,
                });
            }
        }
        let level = rated.iter().map(|r| r.level).max().unwrap_or(0);
        let storeys = height.as_ref().map_or(1, |h| h.above + h.below);
        let per_storeys = if level >= 3 {
            rule(model, "stairs_high")
        } else {
            rule(model, "stairs_mid")
        }
        .unwrap_or(0.0);
        let per_flats = fireparams::number(kt.cell("t13.flats", LEVELS[level]));
        let first = model.iter().find_map(|e| match &e.kind {
            ElementKind::Room(r) => Some((e.id, r.level)),
            _ => None,
        });
        if let Some((room, room_level)) = first {
            plan.places.push(Place {
                zone: String::new(),
                level: height.as_ref().map_or(room_level, |h| h.first),
                room,
                area: 0.0,
                basis: Basis::Stairs {
                    level,
                    storeys,
                    per_storeys,
                    per_flats,
                },
                count: begun(storeys as f64, per_storeys).max(min_count),
                article: "STN 92 0202, 6.9.4, 6.9.5, tab. 13",
            });
        }
        plan.notes.push(Note {
            text: format!(
                "in the dwellings' common corridors longer than {} m one extinguisher on every {} m begun; cellars one of at least 21A on every {} boxes begun; common closed rooms (prams, boards) one on every {} m² begun; in the dwelling part at least 21A and fit for devices under voltage",
                num(rule(model, "corridor").unwrap_or(0.0)),
                num(rule(model, "corridor").unwrap_or(0.0)),
                num(rule(model, "cellar_boxes").unwrap_or(0.0)),
                num(rule(model, "common_room").unwrap_or(0.0)),
            ),
            article: "STN 92 0202, 6.9.2, 6.9.3, 6.9.10, 6.9.11",
        });
        return plan;
    }

    let risks = crate::firerisk::zones(model);
    for z in crate::firezones::zones(model) {
        let risk = risks.iter().find(|r| r.code == z.code);
        if risk.is_some_and(|r| r.no_risk) && no_risk_area.is_some_and(|a| z.area <= a + 1e-9) {
            if let Some(&room) = z.rooms.first() {
                plan.exempt
                    .push((z.code.clone(), room, "STN 92 0202, 4.9 písm. b)"));
            }
            continue;
        }
        for (level, room, area) in zone_storeys(model, &z.rooms) {
            if s.kind == Kind::Garage {
                let per = rule(model, "garage_area").unwrap_or(0.0);
                plan.places.push(Place {
                    zone: z.code.clone(),
                    level,
                    room,
                    area,
                    basis: Basis::PerArea { per },
                    count: begun(area, per).max(min_count),
                    article: "STN 92 0202, 6.11.1",
                });
                continue;
            }
            let (table, rows): (&'static str, Vec<(&str, &'static str, f64)>) = match s.kind {
                Kind::Office | Kind::Other => (
                    "tab. 5",
                    vec![
                        ("t5.height", "h", h),
                        ("t5.area", "Su", area),
                        ("t5.a", "a", risk.map_or(0.0, |r| r.a)),
                    ],
                ),
                Kind::School => ("tab. 6", vec![(s.school.key().unwrap_or(""), "E", e)]),
                Kind::Assembly | Kind::Exhibition => (
                    "tab. 7",
                    vec![("t7.persons", "E", e), ("t7.area", "Su", area)],
                ),
                Kind::Health => ("tab. 8", vec![("t8.ambulant", "E", e)]),
                Kind::HealthBeds => ("tab. 8", vec![("t8.inpatient", "E", e)]),
                Kind::Childcare => ("tab. 8", vec![("t8.children", "E", e)]),
                Kind::Social => ("tab. 8", vec![("t8.social", "E", e)]),
                Kind::Shop => (
                    "tab. 9",
                    vec![
                        ("t9.area", "Su", area),
                        ("t9.pv", "pv", risk.map_or(0.0, |r| r.pv)),
                    ],
                ),
                Kind::Hotel | Kind::Lodging => (
                    "tab. 12",
                    vec![("t12.height", "h", h), ("t12.persons", "E", e)],
                ),
                _ => continue,
            };
            let mut rated = vec![];
            for (key, name, v) in &rows {
                match level_of(kt, key, *v) {
                    Some(l) => rated.push(Rated {
                        name,
                        value: *v,
                        level: l,
                    }),
                    None => {
                        let m = format!("{EXTINGUISHER_K}: {key}");
                        if !plan.missing.contains(&m) {
                            plan.missing.push(m);
                        }
                    }
                }
            }
            let Some(level_i) = rated.iter().map(|r| r.level).max() else {
                continue;
            };
            let k_key = format!("{}.k", rows[0].0.split('.').next().unwrap_or(""));
            let Some(k) = fireparams::number(kt.cell(&k_key, LEVELS[level_i])) else {
                let m = format!("{EXTINGUISHER_K}: {k_key}");
                if !plan.missing.contains(&m) {
                    plan.missing.push(m);
                }
                continue;
            };
            if level_i == 0 && small_storey.is_some_and(|a| area <= a + 1e-9) {
                plan.exempt
                    .push((z.code.clone(), room, "STN 92 0202, 4.9 písm. a)"));
                continue;
            }
            let sum = k * area;
            let mut count = begun(sum, unit.hj).max(min_count);
            let mut article = "STN 92 0202, 5.1.5, príl. C";
            // 6.6.3: a small shop, 21A = 6 HJ on every 200 m² begun
            let small = rule(model, "small_shop_area");
            if s.kind == Kind::Shop && small.is_some_and(|a| area <= a + 1e-9) {
                if let Some(per) = rule(model, "small_shop") {
                    let by_area = begun(area, per);
                    if by_area > count {
                        count = by_area;
                        article = "STN 92 0202, 6.6.3";
                    }
                }
            }
            plan.places.push(Place {
                zone: z.code.clone(),
                level,
                room,
                area,
                basis: Basis::Units {
                    table,
                    rated,
                    level: level_i,
                    k,
                    sum,
                },
                count,
                article,
            });
        }
    }
    match s.kind {
        Kind::School => plan.notes.push(Note {
            text: "in classrooms of practical teaching, laboratories and test rooms with open fire, flammable liquids or gases, explosive atmosphere or electric devices at least one extinguisher of 21A and/or 113B = 6 HJ fit for the class of fire; gyms by 6.5, dining rooms and kitchens by 6.7, boarding by 6.8".into(),
            article: "STN 92 0202, 6.2.2, tab. 6",
        }),
        Kind::Assembly => plan.notes.push(Note {
            text: "in auditoriums near their exits, at every stand two extinguishers of at least 21A = 6 HJ each; stands outside the auditorium and stage at most 30 m apart; cloakrooms one of 21A on every 15 m of length".into(),
            article: "STN 92 0202, 6.3.3 až 6.3.6",
        }),
        Kind::Exhibition => plan.notes.push(Note {
            text: format!(
                "exhibition halls: extinguishers at most {} m apart",
                num(rule(model, "exhibition_spacing").unwrap_or(0.0))
            ),
            article: "STN 92 0202, 4.20",
        }),
        Kind::Shop => plan.notes.push(Note {
            text: format!(
                "shopping centres: in the passages with stalls at most {} m apart",
                num(rule(model, "mall_spacing").unwrap_or(0.0))
            ),
            article: "STN 92 0202, 6.6.4",
        }),
        Kind::Garage => plan.notes.push(Note {
            text: format!(
                "on every {} charging stations of electric cars begun one extinguisher of at least 21A fit for devices under voltage up to 1 000 V",
                num(rule(model, "garage_chargers").unwrap_or(0.0))
            ),
            article: "STN 92 0202, 6.11.5",
        }),
        _ => {}
    }
    plan.notes.push(Note {
        text: "not in dead ends of corridors; outside protected from the weather; a stand on an escape route keeps its least width".into(),
        article: "STN 92 0202, 4.14, 4.15, 4.21",
    });
    plan
}

fn num(v: f64) -> String {
    let s = format!("{v:.2}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    s.replace('.', ",")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn k_table() -> ParamTable {
        fireparams::parse(
            "#table extinguisher_k\n#columns key\tlow\tlower_mid\tupper_mid\thigh\tvery_high\nt5.height\t12,0\t22,5\t45,0\t60,0\t∞\nt6.kindergarten\t–\t–\t5\t∞\t–\n",
        )
        .into_iter()
        .next()
        .unwrap()
    }

    #[test]
    fn a_bound_holds_its_own_value_and_a_dash_has_no_level() {
        let t = k_table();
        assert_eq!(level_of(&t, "t5.height", 12.0), Some(0));
        assert_eq!(level_of(&t, "t5.height", 12.01), Some(1));
        assert_eq!(level_of(&t, "t5.height", 80.0), Some(4));
        assert_eq!(level_of(&t, "t6.kindergarten", 3.0), Some(2));
        assert_eq!(level_of(&t, "t6.kindergarten", 40.0), Some(3));
        assert_eq!(level_of(&t, "nothing", 1.0), None);
    }

    #[test]
    fn every_area_begun_counts() {
        assert_eq!(begun(250.0, 250.0), 1);
        assert_eq!(begun(251.0, 250.0), 2);
        assert_eq!(begun(24.0, 6.0), 4);
        assert_eq!(begun(25.0, 6.0), 5);
    }
}
