//! The fire safety grade (stupeň protipožiarnej bezpečnosti, SPB) of a
//! fire zone by STN 92 0201-2, and what it asks of a roof: the least
//! fire resistance of the roof covering (table 5, item 3), short of
//! which the roof is a fire-open area (its note 4)).
//!
//! - Non-production buildings: table 2, by the structural system, the
//!   zone's design fire load pv and the building's fire height h (3.3);
//!   the values in brackets for a mixed system by 2.6.4 b).
//! - Dwellings and lodging of group B: table 3, by the system and the
//!   number of storeys above ground (3.4); group A is grade I.
//!
//! Every value is read from the designer's parameter tables; with none,
//! nothing is worked out.

use creabim_core::fireparams::{self, ParamTable};
use creabim_core::{ElementId, ElementKind, Model};

/// Single values: `rule` (2: table 2; 3: table 3, dwellings of group B;
/// 1: grade I, dwellings of group A), `grade` (a grade given by the
/// designer, 1 to 5, over the rule).
pub const FIRE_GRADE: &str = "fire_grade";
/// Table 2: system (N, Z, H), pv up to, then the greatest fire height
/// for grades I to V ("bez" no limit, "0" single storey, "0a" single
/// storey with a ≤ 1,1, "N1"/"N2" not allowed, "18(12)" the bracketed
/// value for a mixed system by 2.6.4 b)).
pub const FIRE_GRADE_NONPROD: &str = "fire_grade_nonprod";
/// Table 3: system, storeys above ground up to, grade.
pub const FIRE_GRADE_DWELLING: &str = "fire_grade_dwelling";
/// Table 5 item 3: grade, the roof covering's least fire resistance,
/// minutes.
pub const FIRE_ROOF: &str = "fire_roof";
/// Table 5 items 2 and 14: grade, then an outer wall's least fire
/// resistance, minutes: `above` load-bearing in a storey above ground
/// (2a2), `last` load-bearing in the last storey above ground (2a3),
/// `nonbearing` (2b), `single` in a single-storey building (14).
pub const FIRE_OUTER_WALL: &str = "fire_outer_wall";

fn value(t: Option<&ParamTable>, key: &str) -> Option<f64> {
    fireparams::number(t?.cell(key, "value"))
}

/// The building's structural system as the tables name it, and whether
/// it is the mixed one by 2.6.4 b).
fn system(model: &Model) -> (char, bool) {
    let s = model
        .project_info()
        .map(|p| p.1.fire_system.trim().to_lowercase())
        .unwrap_or_default();
    match s.as_str() {
        "za" => ('Z', false),
        "zb" => ('Z', true),
        "ha" | "hb" => ('H', false),
        _ => ('N', false),
    }
}

/// How the project's grades are found when the kind of building is not
/// chosen: a grade the designer gave (1 to 5), else the old rule of
/// [`FIRE_GRADE`] (1 grade I, 2 table 2, 3 table 3). None without the
/// table.
pub fn grade_rule(model: &Model) -> Option<(Option<u32>, u32)> {
    let t = crate::firerisk::table(model, FIRE_GRADE)?;
    let given = value(Some(t), "grade")
        .filter(|g| (1.0..=7.0).contains(g))
        .map(|g| g.round() as u32);
    let rule = value(Some(t), "rule").map_or(2, |v| v.round() as u32);
    Some((given, rule))
}

/// Table 4 (garages): group, above or under ground, standing free or
/// attached or built in, storeys, fire height up to, then the grade for
/// a non-combustible, mixed and combustible structural system ("-" not
/// allowed; "2;ps0=1" grade 1 where ps = 0 (its note 1); "4;bezNP=2"
/// grade 2 where no storey above ground stands over it (note 3)).
pub const FIRE_GRADE_GARAGE: &str = "fire_grade_garage";

/// How a zone's grade is found (STN 92 0201-2, 3.2 to 3.6).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Basis {
    /// Given by the designer in the parameter tables.
    Given,
    /// 3.4: housing and lodging of group A, grade I.
    GroupA,
    /// 3.6: a zone without fire risk, grade I.
    NoRisk,
    /// 3.4, table 3: a zone with a dwelling unit or household amenities
    /// in housing or lodging of group B.
    Dwelling,
    /// 3.3, table 2: non-production buildings.
    NonProd,
    /// 3.5: a single garage of group 1, grade I.
    GarageSingle,
    /// 3.5, table 4: row and mass garages.
    Garage,
    /// 3.2, table 1: production, by τe·k8.
    Production,
    /// 3.6 with STN 92 0201-1 5.2.3: a production zone without fire
    /// risk, grade I.
    NoRiskProd,
    /// STN 73 0802, 6.2.1, table 9: every zone of a change by that norm.
    Table9,
    /// STN 73 0802, 6.2.3: a zone without fire risk, grade I.
    NoRisk0802,
}

impl Basis {
    pub fn label(self) -> &'static str {
        match self {
            Basis::Given => "given by the designer in the parameter tables",
            Basis::GroupA => "housing and lodging of group A: grade I (3.4)",
            Basis::NoRisk => "zone without fire risk: grade I (3.6)",
            Basis::Dwelling => "dwelling unit or household amenities in housing or lodging of group B: table 3 (3.4)",
            Basis::NonProd => "non-production building: table 2 (3.3)",
            Basis::GarageSingle => "single garage of group 1: grade I (3.5)",
            Basis::Garage => "row or mass garage: table 4 (3.5)",
            Basis::Production => "production building: table 1 (3.2)",
            Basis::NoRiskProd => "production zone without fire risk (STN 92 0201-1, 5.2.3): grade I (3.6)",
            Basis::Table9 => "STN 73 0802: table 9 by pv, the structures and the height of the building (6.2.1)",
            Basis::NoRisk0802 => "zone without fire risk: grade I (STN 73 0802, 6.2.3)",
        }
    }
}

/// A zone's grade and how it was found.
#[derive(Clone, Debug, PartialEq)]
pub struct ZoneGrade {
    pub grade: Option<u32>,
    pub basis: Basis,
    /// The grade by the rules for a new building where STN 73 0834 eased
    /// it (3.2.2).
    pub before_easing: Option<u32>,
    /// Where none is found: what to fill in and where, in words (English,
    /// translated by the caller).
    pub missing: Option<&'static str>,
}

/// What the grade of a zone hangs on.
struct Facts {
    pv: f64,
    a: Option<f64>,
    an: f64,
    ps: f64,
    no_risk: bool,
    /// It has a dwelling unit or household amenities (3.4).
    dwelling: bool,
    /// All its rooms are garages.
    garage: bool,
    /// Under ground: 0 above, 1 the first storey under ground, 2 the
    /// second or deeper (3.3.1, table 3).
    under: u32,
    /// Its storeys.
    storeys: usize,
}

/// The grade, 1 to 5, of a zone with design fire load `pv` and factor
/// `a` of the speed of burning where the zone itself is not known: by
/// the kind of building, the zone taken as a dwelling one in housing or
/// lodging of group B.
pub fn grade(model: &Model, pv: f64, a: Option<f64>) -> Option<u32> {
    use creabim_core::firesetup::Kind;
    let kind = crate::firecheck::setup(model).kind;
    let facts = Facts {
        pv,
        a,
        an: a.unwrap_or(1.0),
        ps: f64::NAN,
        no_risk: false,
        dwelling: matches!(kind, Kind::HousingB | Kind::Hotel | Kind::Lodging),
        garage: false,
        under: 0,
        storeys: 1,
    };
    find(model, &facts).grade
}

/// The grade of a zone (STN 92 0201-2, 3.2 to 3.6, eased for a change
/// of group II by STN 73 0834 3.2.2).
pub fn zone_grade(model: &Model, z: &crate::firerisk::ZoneRisk) -> ZoneGrade {
    if let Some(p) = crate::fireprod::zone(model, z) {
        return production(model, z, &p);
    }
    let pv = if z.no_risk {
        0.0
    } else {
        z.pv_known().unwrap_or(f64::NAN)
    };
    let facts = Facts {
        pv,
        a: Some(z.a),
        an: z.an,
        ps: z.ps,
        no_risk: z.no_risk,
        dwelling: dwelling_zone(model, &z.items),
        garage: garage_zone(model, &z.rooms),
        under: under(model, &z.rooms),
        storeys: z.storeys,
    };
    find(model, &facts)
}

/// The fire load items of a dwelling unit or household amenities: the
/// key `dwelling_items` of [`FIRE_GRADE`], else the items the distance
/// tables call housing and lodging.
fn dwelling_items(model: &Model) -> Vec<String> {
    let split = |s: &str| -> Vec<String> {
        s.split([';', ','])
            .map(|i| i.trim().to_string())
            .filter(|i| !i.is_empty())
            .collect()
    };
    if let Some(t) = crate::firerisk::table(model, FIRE_GRADE) {
        let v = t.cell("dwelling_items", "value");
        if !v.trim().is_empty() {
            return split(v);
        }
    }
    let Some(t) = crate::firerisk::table(model, "fire_distance") else {
        return vec![];
    };
    let mut out = split(t.cell("dwelling_loads", "value"));
    out.extend(split(t.cell("lodging_loads", "value")));
    out
}

fn dwelling_zone(model: &Model, items: &[String]) -> bool {
    let list = dwelling_items(model);
    items.iter().any(|i| list.iter().any(|l| l == i.trim()))
}

fn garage_zone(model: &Model, rooms: &[ElementId]) -> bool {
    use creabim_core::roomtype::RoomType;
    !rooms.is_empty()
        && rooms.iter().all(|&id| {
            model.get(id).is_some_and(|e| match &e.kind {
                ElementKind::Room(r) => RoomType::of(&r.occupancy, &e.name) == RoomType::Garage,
                _ => false,
            })
        })
}

/// How deep under ground a zone reaches: 0 where any room stands above
/// ground, else 1 for the first storey under ground, 2 deeper.
fn under(model: &Model, rooms: &[ElementId]) -> u32 {
    let ranks: std::collections::HashMap<ElementId, i64> =
        crate::firezones::storey_ranks(model).into_iter().collect();
    let mut deepest = 0i64;
    for &id in rooms {
        let Some(ElementKind::Room(r)) = model.get(id).map(|e| &e.kind) else {
            continue;
        };
        let Some(&k) = ranks.get(&r.level) else {
            continue;
        };
        if k >= 0 {
            return 0;
        }
        deepest = deepest.min(k);
    }
    match deepest {
        0 => 0,
        -1 => 1,
        _ => 2,
    }
}

fn none(basis: Basis, missing: &'static str) -> ZoneGrade {
    ZoneGrade {
        grade: None,
        basis,
        before_easing: None,
        missing: Some(missing),
    }
}

fn find(model: &Model, f: &Facts) -> ZoneGrade {
    use creabim_core::firesetup::{GarageType, GarageVehicles, Kind};
    let Some(t) = crate::firerisk::table(model, FIRE_GRADE) else {
        return none(
            Basis::NonProd,
            "the table fire_grade (STN 92 0201-2) is not in the project: load the norm tables (pbs-tabulky) in Fire calculation parameters",
        );
    };
    let done = |g: Option<u32>, basis: Basis, missing: Option<&'static str>| {
        let eased = g.map(|g| crate::firechange::eased(model, g, f.an));
        ZoneGrade {
            grade: eased,
            basis,
            before_easing: g.filter(|g| eased != Some(*g)),
            missing: if g.is_none() { missing } else { None },
        }
    };
    if let Some(g) = value(Some(t), "grade").filter(|g| (1.0..=7.0).contains(g)) {
        return ZoneGrade {
            grade: Some(g.round() as u32),
            basis: Basis::Given,
            before_easing: None,
            missing: None,
        };
    }
    let by0802 = crate::firerisk::by_0802(model);
    if f.no_risk {
        return done(
            Some(1),
            if by0802 {
                Basis::NoRisk0802
            } else {
                Basis::NoRisk
            },
            None,
        );
    }
    let s = crate::firecheck::setup(model);
    let (sys, b) = system(model);
    let Some(fh) = crate::firezones::fire_height(model) else {
        return none(
            Basis::NonProd,
            "the storeys of the building: the model needs levels with rooms to find the fire height",
        );
    };
    let pv_missing = "the zone's design fire load pv: fill in the fire load item of each of its rooms (Room properties, Fire safety)";
    let basis2 = if by0802 {
        Basis::Table9
    } else {
        Basis::NonProd
    };
    let tab2 = |f: &Facts| -> ZoneGrade {
        if f.pv.is_nan() {
            return none(basis2, pv_missing);
        }
        let Some(tab) = crate::firerisk::table(model, FIRE_GRADE_NONPROD) else {
            return none(
                basis2,
                if by0802 {
                    "the table fire_grade_nonprod_0802 (STN 73 0802, table 9) is not in the project: load the norm tables (pbs-tabulky) of version 1.0-2 or later"
                } else {
                    "the table fire_grade_nonprod (STN 92 0201-2, table 2) is not in the project: load the norm tables (pbs-tabulky)"
                },
            );
        };
        let h = match f.under {
            0 => Some(fh.height),
            k => under_height(t, fh.height, k),
        };
        let Some(h) = h else {
            return none(
                basis2,
                "the keys under_* of the table fire_grade (STN 92 0201-2, 3.3.1) are missing: load the norm tables (pbs-tabulky) of version 1.0-1 or later",
            );
        };
        let single = fh.above <= 1 && fh.below == 0;
        let low_a = f.a.is_some_and(|a| a <= NONPROD_LOW_A + 1e-9);
        let g = nonprod(tab, sys, b, f.pv, h, single, low_a);
        done(
            g,
            basis2,
            Some(if by0802 {
                "no grade of table 9 allows this fire load and height of the building with these structures: change the zone or the structures"
            } else {
                "no grade of table 2 allows this fire load and fire height with this structural system: change the zone or the structural system"
            }),
        )
    };
    // STN 73 0802 has one table for every zone (6.2.1)
    if by0802 {
        return tab2(f);
    }
    let garage = s.kind == Kind::Garage || f.garage;
    match s.kind {
        Kind::Unset => {
            // the old rule of the table, until the kind is chosen
            match value(Some(t), "rule").map_or(2, |v| v.round() as u32) {
                1 => done(Some(1), Basis::GroupA, None),
                3 => dwelling(model, f, sys, fh.above),
                _ => tab2(f),
            }
        }
        Kind::HousingA => done(Some(1), Basis::GroupA, None),
        _ if garage => match (s.garage_type, s.garage_vehicles) {
            (GarageType::Single, GarageVehicles::Group1) => done(Some(1), Basis::GarageSingle, None),
            (GarageType::Unset, _) | (_, GarageVehicles::Unset) => none(
                Basis::Garage,
                "the kind of garage and its vehicles: choose them in Project information, Fire safety",
            ),
            (_, v) => {
                let built_in = s.kind != Kind::Garage || s.garage_built_in;
                // note 4: built-in garages of groups 2 and 3 as zones of
                // non-production buildings
                if built_in && v == GarageVehicles::Group23 {
                    return tab2(f);
                }
                garage_table(model, f, sys, &fh, built_in, v == GarageVehicles::Group1)
            }
        },
        Kind::HousingB | Kind::Hotel | Kind::Lodging if f.dwelling => {
            dwelling(model, f, sys, fh.above)
        }
        Kind::Industrial | Kind::Agricultural => none(
            Basis::Production,
            "the zone's equivalent fire duration: the fire zone and its rooms are needed",
        ),
        Kind::StoreOneStorey => none(
            Basis::Production,
            "stores in a one-storey building: the risk by the index of stored materials (STN 92 0201-1, 5.1.3) is not worked out by the program yet; give the grade in Fire calculation parameters, table Fire safety grade, settings, key grade",
        ),
        _ => tab2(f),
    }
}

/// A production zone's grade: given, without fire risk (5.2.3) or by
/// table 1 from τe·k8 (3.2), eased for a change of group II.
fn production(
    model: &Model,
    z: &crate::firerisk::ZoneRisk,
    p: &crate::fireprod::ProdRisk,
) -> ZoneGrade {
    let t = crate::firerisk::table(model, FIRE_GRADE);
    if let Some(g) = value(t, "grade").filter(|g| (1.0..=7.0).contains(g)) {
        return ZoneGrade {
            grade: Some(g.round() as u32),
            basis: Basis::Given,
            before_easing: None,
            missing: None,
        };
    }
    let done = |g: u32, basis: Basis| {
        let eased = crate::firechange::eased(model, g, z.an);
        ZoneGrade {
            grade: Some(eased),
            basis,
            before_easing: (eased != g).then_some(g),
            missing: None,
        }
    };
    if !p.missing.is_empty() {
        return none(
            Basis::Production,
            "the production tables (fire_production, fire_equiv_time, fire_gamma, fire_groups, fire_grade_prod) are not in the project: load the norm tables (pbs-tabulky) of version 1.0-2 or later",
        );
    }
    if p.concentrated {
        return none(
            Basis::Production,
            "a concentrated fire load in the zone: its equivalent fire duration τem (STN 92 0201-1, 5.6.6) is not worked out by the program; give the grade in Fire calculation parameters, table Fire safety grade, key grade",
        );
    }
    if p.no_risk {
        return done(1, Basis::NoRiskProd);
    }
    if z.pv_known().is_none() || p.te.is_none() {
        return none(
            Basis::Production,
            "the zone's equivalent fire duration: fill in the fire load item of each of its rooms (Room properties, Fire safety)",
        );
    }
    match crate::fireprod::grade(model, z, p).and_then(|g| g.grade) {
        Some(g) => done(g, Basis::Production),
        None => none(
            Basis::Production,
            "no grade of table 1 (STN 92 0201-2) is found for τe·k8: check the table fire_grade_prod",
        ),
    }
}

/// A cell of table 4: "2", "2;ps0=1" (1 where ps = 0, note 1),
/// "4;bezNP=2" (2 where no storey above ground stands over it, note 3),
/// "-" not allowed.
fn garage_cell(cell: &str, ps0: bool, no_storey_above: bool) -> Option<u32> {
    let n = |s: &str| fireparams::number(s);
    let mut parts = cell.split(';');
    let mut g = n(parts.next()?.trim())?;
    for alt in parts {
        let (cond, v) = alt.split_once('=')?;
        let ok = match cond.trim().to_lowercase().as_str() {
            "ps0" => ps0,
            "beznp" => no_storey_above,
            _ => false,
        };
        if ok {
            g = n(v.trim())?;
        }
    }
    Some(g.round() as u32)
}

/// 3.3.1: the fire height a zone under ground is taken at, from the
/// keys of [`FIRE_GRADE`]: `under_split` (the building's fire height
/// telling a) from b)), `under_1_low`, `under_2_low` (a) 1., 2.),
/// `under_1_high`, `under_2_high` (b) 1., 2.).
fn under_height(t: &ParamTable, h: f64, under: u32) -> Option<f64> {
    let v = |k: &str| value(Some(t), k);
    let split = v("under_split")?;
    let low = h <= split + 1e-9;
    match (low, under >= 2) {
        (true, false) => v("under_1_low"),
        (true, true) => v("under_2_low"),
        (false, false) => v("under_1_high"),
        (false, true) => v("under_2_high"),
    }
}

/// Table 3: by the system and the storeys above ground; a zone in the
/// second or a deeper storey under ground by the column `grade_pp2`.
fn dwelling(model: &Model, f: &Facts, sys: char, above: usize) -> ZoneGrade {
    let done = |g: Option<u32>, missing: Option<&'static str>| {
        let eased = g.map(|g| crate::firechange::eased(model, g, f.an));
        ZoneGrade {
            grade: eased,
            basis: Basis::Dwelling,
            before_easing: g.filter(|g| eased != Some(*g)),
            missing: if g.is_none() { missing } else { None },
        }
    };
    let Some(tab) = crate::firerisk::table(model, FIRE_GRADE_DWELLING) else {
        return none(
            Basis::Dwelling,
            "the table fire_grade_dwelling (STN 92 0201-2, table 3) is not in the project: load the norm tables (pbs-tabulky)",
        );
    };
    let column = if f.under >= 2 { "grade_pp2" } else { "grade" };
    let Some(i) = tab.column(column) else {
        return none(
            Basis::Dwelling,
            "the column grade_pp2 of the table fire_grade_dwelling is missing: load the norm tables (pbs-tabulky) of version 1.0-1 or later",
        );
    };
    let n = |s: &str| fireparams::number(s);
    let g = tab
        .rows
        .iter()
        .filter(|r| r.first().is_some_and(|s| s.trim().starts_with(sys)))
        .filter_map(|r| Some((n(r.get(1)?)?, r.get(i).and_then(|c| n(c)))))
        .filter(|(up_to, _)| above as f64 <= *up_to + 1e-9)
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .and_then(|(_, g)| g)
        .map(|g| g.round() as u32);
    done(
        g,
        Some("table 3 allows no grade for this number of storeys or storey under ground with this structural system: change the structural system or the storeys"),
    )
}

/// Table 4 for a row or mass garage.
fn garage_table(
    model: &Model,
    f: &Facts,
    sys: char,
    fh: &crate::firezones::FireHeight,
    built_in: bool,
    group1: bool,
) -> ZoneGrade {
    use creabim_core::firesetup::Kind;
    let Some(tab) = crate::firerisk::table(model, FIRE_GRADE_GARAGE) else {
        return none(
            Basis::Garage,
            "the table fire_grade_garage (STN 92 0201-2, table 4) is not in the project: load the norm tables (pbs-tabulky) of version 1.0-1 or later",
        );
    };
    let whole = crate::firecheck::setup(model).kind == Kind::Garage;
    // note 2): one storey under ground with only the garage's storeys
    // over it counts as the first above ground
    let (place, storeys) = if whole {
        if fh.above == 0 {
            ("pod", fh.below)
        } else if fh.below == 1 {
            ("nad", fh.above + 1)
        } else {
            ("nad", fh.above)
        }
    } else if f.under > 0 {
        ("pod", f.storeys)
    } else {
        ("nad", f.storeys)
    };
    let col = |c: &str| tab.column(c);
    let (Some(cg), Some(cp), Some(cb), Some(cs), Some(ch)) = (
        col("group"),
        col("place"),
        col("build"),
        col("storeys"),
        col("h_do"),
    ) else {
        return none(
            Basis::Garage,
            "the table fire_grade_garage lacks its columns: load the norm tables (pbs-tabulky)",
        );
    };
    let Some(csys) = col(&sys.to_string()) else {
        return none(
            Basis::Garage,
            "the table fire_grade_garage lacks its columns: load the norm tables (pbs-tabulky)",
        );
    };
    let get = |r: &Vec<String>, i: usize| {
        r.get(i)
            .map(|s| s.trim().to_lowercase())
            .unwrap_or_default()
    };
    let storeys_key = match storeys {
        0 | 1 => "1",
        2 => "2",
        _ => "viac",
    };
    let n = |s: &str| fireparams::number(s);
    let pick = |key: &str| {
        tab.rows
            .iter()
            .filter(|r| get(r, cg) == if group1 { "1" } else { "23" })
            .filter(|r| get(r, cp) == place)
            .filter(|r| get(r, cb) == if built_in { "vstav" } else { "volna" })
            .filter(|r| {
                let s = get(r, cs);
                s == "*" || s == key
            })
            .filter_map(|r| {
                let h = get(r, ch);
                let up_to = if h == "-" || h.is_empty() {
                    f64::INFINITY
                } else {
                    n(&h)?
                };
                (fh.height <= up_to + 1e-9).then_some((up_to, r))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, r)| r)
    };
    // where the table has no row for two storeys, they are "viac"
    let row = pick(storeys_key).or_else(|| (storeys_key == "2").then(|| pick("viac")).flatten());
    let g = row.and_then(|r| garage_cell(&get(r, csys), f.ps.abs() < 1e-9, fh.above == 0));
    let eased = g.map(|g| crate::firechange::eased(model, g, f.an));
    ZoneGrade {
        grade: eased,
        basis: Basis::Garage,
        before_easing: g.filter(|g| eased != Some(*g)),
        missing: g.is_none().then_some(
            "table 4 does not allow this garage with this structural system, storeys or fire height: change the structural system or the garage",
        ),
    }
}

/// Table 2's "0a": a single-storey building whose zone has a ≤ 1,1
/// (the table's own legend, as the parameter file states it).
const NONPROD_LOW_A: f64 = 1.1;

/// Table 2: the lowest grade whose greatest fire height takes `h`;
/// "0a" only for a single storey with `low_a` (a ≤ 1,1).
fn nonprod(
    t: &ParamTable,
    sys: char,
    b: bool,
    pv: f64,
    h: f64,
    single: bool,
    low_a: bool,
) -> Option<u32> {
    let n = |s: &str| fireparams::number(s);
    let row = t
        .rows
        .iter()
        .filter(|r| r.first().is_some_and(|s| s.trim().starts_with(sys)))
        .filter_map(|r| Some((n(r.get(1)?)?, r)))
        .filter(|(up_to, _)| pv <= *up_to + 1e-9)
        .min_by(|a, b| a.0.total_cmp(&b.0))?
        .1;
    (0..row.len().saturating_sub(2)).find_map(|g| {
        let cell = row.get(2 + g)?.trim().to_lowercase();
        // "18(12)": the bracketed value for a mixed system by 2.6.4 b)
        let cell = match (cell.split_once('('), b) {
            (Some((_, inner)), true) => inner.trim_end_matches(')').to_string(),
            (Some((outer, _)), false) => outer.to_string(),
            (None, _) => cell,
        };
        let ok = if cell.starts_with("bez") {
            true
        } else if cell.starts_with('n') {
            false
        } else if cell == "0" {
            single
        } else if cell == "0a" {
            single && low_a
        } else {
            n(&cell).is_some_and(|max| h <= max + 1e-9)
        };
        ok.then_some(g as u32 + 1)
    })
}

/// Table 5 item 3: the roof covering's least fire resistance for
/// `grade`, minutes; none where none is asked (a single-storey building:
/// items 12 to 14 ask nothing of its roof).
pub fn roof_required(model: &Model, grade: u32) -> Option<f64> {
    let fh = crate::firezones::fire_height(model)?;
    // STN 73 0802 asks of every roof covering (table 13 item 11, 7.1.1)
    if fh.above <= 1 && fh.below == 0 && !crate::firerisk::by_0802(model) {
        return None;
    }
    let t = crate::firerisk::table(model, FIRE_ROOF)?;
    let n = |s: &str| fireparams::number(s);
    t.rows
        .iter()
        .find(|r| {
            r.first()
                .and_then(|s| n(s))
                .is_some_and(|g| g.round() as u32 == grade)
        })
        .and_then(|r| n(r.get(1)?))
}

/// Table 5 items 2 and 14: an outer wall's least fire resistance for
/// `grade`, minutes, short of which it is a wholly fire-open area (its
/// note 3), 5.4.4); none where the table or the figures are missing, or
/// for a wall under ground.
pub fn wall_required(model: &Model, grade: u32, wall: &creabim_core::Wall) -> Option<f64> {
    wall_need(model, grade, wall).map(|n| n.minutes)
}

/// What table 5 asks of the outer wall (see [`WallNeed`]).
pub fn wall_need(model: &Model, grade: u32, wall: &creabim_core::Wall) -> Option<WallNeed> {
    let fh = crate::firezones::fire_height(model)?;
    let t = crate::firerisk::table(model, FIRE_OUTER_WALL)?;
    let bearing =
        creabim_core::masonry::is_bearing(model, wall, &creabim_core::masonry::rules(model));
    let column = if fh.above <= 1 && fh.below == 0 {
        "single"
    } else {
        let elev = |id: ElementId| model.level(id).map(|l| l.elevation);
        let (here, first) = (elev(wall.level)?, elev(fh.first)?);
        if here < first - 1e-6 {
            return None;
        }
        if !bearing {
            "nonbearing"
        } else if wall.level == fh.last {
            "last"
        } else {
            "above"
        }
    };
    let i = t.columns.iter().position(|c| c == column)?;
    let n = |s: &str| fireparams::number(s);
    let cell = t
        .rows
        .iter()
        .find(|r| {
            r.first()
                .and_then(|s| n(s))
                .is_some_and(|g| g.round() as u32 == grade)
        })
        .and_then(|r| r.get(i))?;
    Some(WallNeed {
        minutes: n(cell.split('/').next()?)?,
        bearing,
        d1: cell.to_uppercase().contains("D1"),
    })
}

/// Table 5 item 2a (a storey above ground) or 14 (a single-storey
/// building): what a zone of `grade` asks of its load-bearing outer
/// walls, minutes; the R of figure 10 (5.4.10).
pub fn outer_wall_minutes(model: &Model, grade: u32) -> Option<f64> {
    let fh = crate::firezones::fire_height(model)?;
    let t = crate::firerisk::table(model, FIRE_OUTER_WALL)?;
    let column = if fh.above <= 1 && fh.below == 0 {
        "single"
    } else {
        "above"
    };
    let i = t.columns.iter().position(|c| c == column)?;
    let n = |s: &str| fireparams::number(s);
    t.rows
        .iter()
        .find(|r| {
            r.first()
                .and_then(|s| n(s))
                .is_some_and(|g| g.round() as u32 == grade)
        })
        .and_then(|r| n(r.get(i)?.split('/').next()?))
}

/// The rating a wall's assembly states: its own field first, else its
/// description (a maker's test or the designer's value); where neither
/// states one, its masonry's by the tables of STN EN 1996-1-2 annex B
/// ([`wall_assessment`]).
pub fn wall_rating(model: &Model, wall: &creabim_core::Wall) -> Option<Rating> {
    let ElementKind::Assembly(a) = &model.get(wall.assembly?)?.kind else {
        return None;
    };
    let mut r = rating(&a.fire_resistance)
        .or_else(|| rating(&a.description))
        .or_else(|| {
            let s = wall_assessment(model, wall)?;
            let row = s
                .rows
                .iter()
                .filter(|r| r.minutes == s.minutes)
                .map(|r| r.row.as_str())
                .next()
                .unwrap_or("");
            Some(Rating {
                class: s.class.to_string(),
                minutes: s.minutes? as f64,
                kind: None,
                source: Some(format!(
                    "výpočtom podľa STN EN 1996-1-2 + AC + NA, tab. {} riadok {row}",
                    s.table
                )),
            })
        })?;
    if r.kind.is_none() {
        r.kind = layers_kind(model, a);
    }
    Some(r)
}

/// A wall's masonry fire resistance by STN EN 1996-1-2 annex B: by its
/// bearing the table, its height for h/t (see
/// [`creabim_core::masonryfire::assess`]); none for a wall without
/// masonry.
pub fn wall_assessment(
    model: &Model,
    wall: &creabim_core::Wall,
) -> Option<creabim_core::masonryfire::Assessment> {
    let ElementKind::Assembly(a) = &model.get(wall.assembly?)?.kind else {
        return None;
    };
    let bearing =
        creabim_core::masonry::is_bearing(model, wall, &creabim_core::masonry::rules(model));
    let h = creabim_core::walls::constrained_height(model, wall).unwrap_or(wall.height);
    creabim_core::masonryfire::assess(model, a, bearing, Some(h))
}

/// Whether a wall's assembly states its fire resistance itself (a
/// maker's test, the designer's value), so no calculation stands in.
pub fn wall_stated(model: &Model, wall: &creabim_core::Wall) -> bool {
    wall.assembly
        .and_then(|id| match &model.get(id)?.kind {
            ElementKind::Assembly(a) => Some(stated(a).is_some()),
            _ => None,
        })
        .unwrap_or(false)
}

/// The kind an assembly's layers tell where its rating names none
/// (STN 92 0201-2, 2.5): D1 when every layer but the surface finish
/// (2.5.2) and air is of a material with reaction to fire A1 or A2
/// (2.5.4 a)); none otherwise, D2 and D3 asking what the layers alone
/// do not tell (whether an enclosed combustible ignites, 2.5.5).
pub fn layers_kind(model: &Model, a: &creabim_core::Assembly) -> Option<u8> {
    use creabim_core::assembly::LayerFunction;
    let mut any = false;
    for l in &a.layers {
        if matches!(l.function, LayerFunction::Finish | LayerFunction::AirGap) {
            continue;
        }
        let Some(id) = l.material else {
            continue;
        };
        let ElementKind::Material(m) = &model.get(id)?.kind else {
            return None;
        };
        let class = m.fire.trim().to_uppercase();
        if !(class.starts_with("A1") || class.starts_with("A2")) {
            return None;
        }
        any = true;
    }
    any.then_some(1)
}

/// The fire resistance a wall's assembly states (its description, as
/// "REW 60" or "EW 30"), minutes; none where it states none.
pub fn wall_declared(model: &Model, wall: &creabim_core::Wall) -> Option<f64> {
    let ElementKind::Assembly(a) = &model.get(wall.assembly?)?.kind else {
        return None;
    };
    stated(a)
}

/// The fire resistance a roof's assembly states (its description, as
/// "REI 30" or "EI 15"), minutes; none where it states none.
pub fn roof_declared(model: &Model, roof: ElementId) -> Option<f64> {
    let ElementKind::Roof(r) = &model.get(roof)?.kind else {
        return None;
    };
    let ElementKind::Assembly(a) = &model.get(r.assembly?)?.kind else {
        return None;
    };
    stated(a)
}

/// An assembly's stated fire resistance, minutes: its own field first,
/// else its description.
pub fn stated(a: &creabim_core::Assembly) -> Option<f64> {
    declared(&a.fire_resistance).or_else(|| declared(&a.description))
}

/// A fire resistance as written: its class letters, minutes and the
/// kind of the construction (D1 to D3) where given.
#[derive(Clone, Debug, PartialEq)]
pub struct Rating {
    /// The class without "-M" and the like: "REI", "REW", "EI", "EW".
    pub class: String,
    pub minutes: f64,
    pub kind: Option<u8>,
    /// Where it comes from when not stated: the calculation's table and
    /// row.
    pub source: Option<String>,
}

impl Rating {
    /// Whether the class has the letter `c`; I stands for W too (a
    /// rating with insulation keeps the radiation down, as 5.7.2 lets EI
    /// stand in for EW).
    pub fn has(&self, c: char) -> bool {
        self.class.contains(c) || (c == 'W' && self.class.contains('I'))
    }
}

/// The fire resistance in a text: a class (R, RE, REI, EI, E, EW…) and
/// its minutes, with or without a space or an "-M" ("REI-M 240", "REI
/// 240", "REI240", "REI-M240", "REW 90/D1"), and the kind D1 to D3
/// anywhere in it.
pub fn rating(text: &str) -> Option<Rating> {
    let is_class = |class: &str| {
        !class.is_empty()
            && class.chars().all(|c| "REIWM-".contains(c))
            && class.contains(['R', 'E', 'I'])
    };
    let minutes = |w: &str| -> Option<f64> {
        let digits: String = w.chars().take_while(|c| c.is_ascii_digit()).collect();
        digits.parse::<f64>().ok()
    };
    let words: Vec<&str> = text
        .split(|c: char| c.is_whitespace() || c == ',' || c == ';' || c == '/')
        .filter(|w| !w.is_empty())
        .map(|w| w.trim_matches(|c: char| !c.is_alphanumeric()))
        .filter(|w| !w.is_empty())
        .collect();
    let letters = |c: &str| -> String {
        c.split('-')
            .next()
            .unwrap_or("")
            .chars()
            .filter(|c| "REIW".contains(*c))
            .collect()
    };
    let (class, minutes) = words.iter().enumerate().find_map(|(i, w)| {
        // the class and its minutes in one word
        let at = w.find(|c: char| c.is_ascii_digit());
        if let Some(at) = at.filter(|&a| a > 0) {
            let c = w[..at].trim_end_matches('-');
            if is_class(c) {
                return Some((letters(c), minutes(&w[at..])?));
            }
        }
        // or the minutes the next word
        (is_class(w) && at.is_none())
            .then(|| Some((letters(w), minutes(words.get(i + 1)?)?)))
            .flatten()
    })?;
    let kind = words.iter().find_map(|w| match *w {
        "D1" => Some(1),
        "D2" => Some(2),
        "D3" => Some(3),
        _ => None,
    });
    Some(Rating {
        class,
        minutes,
        kind,
        source: None,
    })
}

/// The minutes of the fire resistance in a text (see [`rating`]).
pub fn declared(text: &str) -> Option<f64> {
    rating(text).map(|r| r.minutes)
}

/// What table 5 asks of an outer wall from its inner side (5.4.3): its
/// minutes, R where it bears (REW, else EW), and the kind D1 where the
/// table's cell says so ("15/D1").
#[derive(Clone, Debug, PartialEq)]
pub struct WallNeed {
    pub minutes: f64,
    pub bearing: bool,
    pub d1: bool,
}

impl WallNeed {
    /// As the norm writes it: "REW 30", "EW 15", "REW 15/D1".
    pub fn text(&self) -> String {
        format!(
            "{} {}{}",
            if self.bearing { "REW" } else { "EW" },
            self.minutes.round(),
            if self.d1 { "/D1" } else { "" }
        )
    }
}

/// How a wall's stated rating stands against what is asked.
#[derive(Clone, Debug, PartialEq)]
pub enum WallVerdict {
    Meets,
    /// None stated.
    Unstated,
    /// The minutes or the class fall short.
    Short(String),
    /// D1 asked, no kind stated.
    KindUnstated,
}

/// An outer wall's need against its assembly's rating; none where
/// nothing is asked.
pub fn wall_check(
    model: &Model,
    grade: u32,
    wall: &creabim_core::Wall,
) -> Option<(WallNeed, WallVerdict)> {
    let need = wall_need(model, grade, wall)?;
    let verdict = match wall_rating(model, wall) {
        None => WallVerdict::Unstated,
        Some(r) => {
            let mut short = vec![];
            if r.minutes + 1e-6 < need.minutes {
                short.push(format!("{} < {}", r.minutes.round(), need.minutes.round()));
            }
            for c in if need.bearing { "REW" } else { "EW" }.chars() {
                if !r.has(c) {
                    short.push(format!("{}: {c}", missing_word()));
                }
            }
            if need.d1 && r.kind.is_some_and(|k| k > 1) {
                short.push(format!("D{} ≠ D1", r.kind.unwrap_or(0)));
            }
            if !short.is_empty() {
                WallVerdict::Short(short.join(", "))
            } else if need.d1 && r.kind.is_none() {
                WallVerdict::KindUnstated
            } else {
                WallVerdict::Meets
            }
        }
    };
    Some((need, verdict))
}

fn missing_word() -> String {
    creabim_core::words::tr("missing")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A made-up table in the norm's layout (not its values).
    const TABLE: &str = "#table t\n#columns system\tpv\tI\tII\tIII\tIV\tV\n\
        N\t15\t20\tbez\tbez\tbez\tbez\nN\t999\tN1\t0a\t0\t10\t30\n\
        Z\t10\t10\t10\t15(10)\t20(10)\tN2\n";

    #[test]
    fn a_rating_gives_its_class_and_kind() {
        let r = rating("REI-M 240").unwrap();
        assert_eq!((r.class.as_str(), r.minutes, r.kind), ("REI", 240.0, None));
        assert!(r.has('R') && r.has('E') && r.has('W'));
        let r = rating("REW 90/D1").unwrap();
        assert_eq!((r.class.as_str(), r.kind), ("REW", Some(1)));
        let r = rating("EI 30 D3").unwrap();
        assert!(!r.has('R') && r.has('W'));
        assert_eq!(r.kind, Some(3));
        assert!(!rating("EW 60").unwrap().has('I'));
    }

    #[test]
    fn a_rating_with_m_is_read() {
        assert_eq!(declared("REI-M 240"), Some(240.0));
        assert_eq!(declared("požiarna odolnosť EI 180 (príručka)"), Some(180.0));
        assert_eq!(declared("REI-M240"), Some(240.0));
        assert_eq!(declared("REI240"), Some(240.0));
        assert_eq!(declared("REW 90/D1"), Some(90.0));
        assert_eq!(declared("EW 30 DP1"), Some(30.0));
        assert_eq!(declared("trieda reakcie A1"), None);
        assert_eq!(declared("PORFIX P2-440 300"), None);
    }

    #[test]
    fn table_2_gives_the_lowest_grade_that_takes_the_height() {
        let t = &fireparams::parse(TABLE)[0];
        assert_eq!(nonprod(t, 'N', false, 10.0, 15.0, false, true), Some(1));
        assert_eq!(nonprod(t, 'N', false, 10.0, 25.0, false, true), Some(2));
        assert_eq!(nonprod(t, 'N', false, 200.0, 0.0, true, true), Some(2));
        assert_eq!(nonprod(t, 'N', false, 200.0, 5.0, false, true), Some(4));
        assert_eq!(nonprod(t, 'Z', false, 5.0, 12.0, false, true), Some(3));
        assert_eq!(nonprod(t, 'Z', true, 5.0, 12.0, false, true), None);
    }

    /// Audit 2026-12-04: "0a" (a single storey with a ≤ 1,1) was taken
    /// for any single storey, whatever a; a zone with a over 1,1 got a
    /// grade too low.
    #[test]
    fn table_2_s_0a_asks_a_low_a() {
        let t = &fireparams::parse(TABLE)[0];
        // single storey, a ≤ 1,1: "0a" in column II takes it
        assert_eq!(nonprod(t, 'N', false, 200.0, 0.0, true, true), Some(2));
        // a over 1,1: "0a" does not, "0" in column III does
        assert_eq!(nonprod(t, 'N', false, 200.0, 0.0, true, false), Some(3));
    }

    #[test]
    fn a_garage_cell_takes_its_notes() {
        assert_eq!(garage_cell("2;ps0=1", false, false), Some(2));
        assert_eq!(garage_cell("2;ps0=1", true, false), Some(1));
        assert_eq!(garage_cell("4;bezNP=2", false, true), Some(2));
        assert_eq!(garage_cell("4;bezNP=2", true, false), Some(4));
        assert_eq!(garage_cell("-", true, true), None);
    }

    /// 3.3.1 in a made-up table: a zone under ground is taken at the
    /// fire height its key gives.
    #[test]
    fn a_zone_under_ground_takes_the_height_of_3_3_1() {
        let t = &fireparams::parse(
            "#table fire_grade\n#columns key\tvalue\tnote\nunder_split\t5\t\n\
             under_1_low\t7\t\nunder_2_low\t11\t\nunder_1_high\t20\t\nunder_2_high\t28\t\n",
        )[0];
        assert_eq!(under_height(t, 4.0, 1), Some(7.0));
        assert_eq!(under_height(t, 4.0, 2), Some(11.0));
        assert_eq!(under_height(t, 9.0, 1), Some(20.0));
        assert_eq!(under_height(t, 9.0, 3), Some(28.0));
        let empty = &fireparams::parse("#table fire_grade\n#columns key\tvalue\tnote\n")[0];
        assert_eq!(under_height(empty, 4.0, 1), None);
    }

    #[test]
    fn a_stated_fire_resistance_is_read() {
        assert_eq!(
            declared("vonkajšia konštrukcia; požiarna odolnosť REI 30"),
            Some(30.0)
        );
        assert_eq!(declared("EI 15/D1"), Some(15.0));
        assert_eq!(declared("Rw 52 dB"), None);
    }

    /// 2.5.4 a): every layer but the finish A1 or A2 is D1; an EPS
    /// layer leaves the kind to the designer.
    #[test]
    fn layers_of_a1_or_a2_make_d1() {
        let mut m = creabim_core::starter::starter_house();
        creabim_core::skbase::add_base(&m).apply(&mut m).unwrap();
        let kind = |name: &str| {
            let (_, _, a) = creabim_core::assembly::assemblies(&m)
                .into_iter()
                .find(|(_, n, _)| *n == name)
                .unwrap();
            layers_kind(&m, a)
        };
        assert_eq!(kind("Obvodová – PORFIX P2-440 300 + EPS šedý 150"), None);
        assert_eq!(kind("Obvodová – tehla 250 + minerálna vlna 200"), Some(1));
    }
}
