//! The fire risk of the fire zones (požiarne riziko) and the greatest
//! area and number of storeys they may have, the way STN 92 0201-1
//! works them out for buildings other than production ones:
//!
//! - the mean fire load p of the zone, from each room's random load pn
//!   (by the item of the fire load table it is given) and its fixed
//!   load ps, weighed by the rooms' areas;
//! - the factor a of the speed of burning, weighed the same way by the
//!   loads;
//! - the factor b of the zone's openings: the windows and the doors
//!   with no fire rating in its outer walls, their area and height
//!   against the zone's area and clear height, through the factor k of
//!   the openings' geometry;
//! - the design fire load pv = p·a·b, whether the zone is without fire
//!   risk, its greatest area Smax and its greatest number of fire
//!   storeys.
//!
//! Every value of the norm is read from the designer's parameter file
//! (`creabim_core::fireparams`); the program has the procedure only.
//! Where a table or a value is missing the zone says so and gives no
//! figure. Concentrated loads, sprinklers and fire alarms (cn) are not
//! taken into account.

use crate::schedule::{Column, Row, Schedule};
use creabim_core::fireparams::{
    self, ParamTable, FIRE_FIXED_LOAD, FIRE_LOAD, FIRE_OPENING_K, FIRE_OPENING_K_LARGE, FIRE_RISK,
    ROOM_TYPE_USES,
};
use creabim_core::room;
use creabim_core::roomtype::RoomType;
use creabim_core::{ElementId, ElementKind, Model, OpeningKind, ScheduleCategory};
use glam::DVec2;

/// A fire zone's risk and limits.
#[derive(Clone, Debug, PartialEq)]
pub struct ZoneRisk {
    pub code: String,
    pub first: ElementId,
    /// Its area S, m², and the largest room's Sm.
    pub area: f64,
    pub largest: f64,
    /// The mean loads, kg/m²: random pn, fixed ps and p = pn + ps.
    pub pn: f64,
    pub ps: f64,
    pub p: f64,
    pub a: f64,
    /// The mean factor an of the random load, weighted by pn (STN 73
    /// 0834, 3.2.2 asks it).
    pub an: f64,
    /// Its rooms, and the fire load item each is counted by.
    pub rooms: Vec<ElementId>,
    pub items: Vec<String>,
    /// The openings: their area So, m², mean height ho and the zone's
    /// mean clear height hs, m.
    pub openings: f64,
    pub ho: f64,
    pub hs: f64,
    /// Σ So·√ho of the openings, m^5/2 (STN 92 0201-1 (25)).
    pub openings_root: f64,
    /// All its rooms stand under ground.
    pub underground: bool,
    pub n: f64,
    pub k: f64,
    pub b: f64,
    pub pv: f64,
    /// Without fire risk (5.2.1, with a non-combustible structure).
    pub no_risk: bool,
    /// The greatest area of a fire storey, m², where it is worked out.
    pub smax: Option<f64>,
    /// The greatest number of fire storeys.
    pub storeys_max: Option<u32>,
    /// The fire storeys it has.
    pub storeys: usize,
    /// The area of its largest fire storey, m², the figure Smax limits
    /// (6.1.1 a): the greatest area of a fire storey).
    pub storey_area: f64,
    /// The structural system was not given and is taken as
    /// non-combustible (N): every figure that hangs on it says so.
    pub system_assumed: bool,
    /// Rooms whose windows, doors or floor table 1 took as combustible
    /// for want of a material's reaction to fire class.
    pub ps_assumed: Vec<(ElementId, Vec<&'static str>)>,
    /// Rooms whose item gives no pn, counted as remaining corridor.
    pub unlisted: Vec<ElementId>,
    /// What could not be worked out: a missing table or value.
    pub missing: Vec<String>,
    /// STN 73 0802: the greatest length and width of the zone, m, by
    /// tables 10 to 12 (6.3.2 a)), and the factor c of (1) taken.
    pub size_0802: Option<(f64, f64)>,
    pub c: f64,
    /// A room has no item of the fire load table where the norm counts
    /// no remaining area (STN 73 0802): pv is not worked out.
    pub incomplete: bool,
}

impl ZoneRisk {
    /// Is its area over the greatest a fire storey may have?
    pub fn too_large(&self) -> bool {
        self.smax.is_some_and(|s| self.storey_area > s)
    }

    /// Has it more fire storeys than it may?
    pub fn too_tall(&self) -> bool {
        self.storeys_max
            .is_some_and(|z| self.storeys > z as usize && !self.no_risk)
    }

    /// The design fire load where it is worked out: none where a table
    /// or a room's item is missing.
    pub fn pv_known(&self) -> Option<f64> {
        (self.missing.is_empty() && !self.incomplete).then_some(self.pv)
    }
}

/// The tables STN 73 0802 has its own of: a change of a building by it
/// (vyhl. 94/2004 § 98 (2)) reads `<id>_0802` in their place, never the
/// tables of the norms for a new building.
pub const TWINS_0802: [&str; 13] = [
    FIRE_LOAD,
    FIRE_FIXED_LOAD,
    FIRE_OPENING_K,
    FIRE_OPENING_K_LARGE,
    FIRE_RISK,
    crate::firegrade::FIRE_GRADE,
    crate::firegrade::FIRE_GRADE_NONPROD,
    crate::firegrade::FIRE_ROOF,
    crate::firegrade::FIRE_OUTER_WALL,
    crate::fireexposure::FIRE_CLOSURE,
    crate::firepen::FIRE_WALL,
    crate::firedistance::FIRE_DISTANCE_D,
    crate::firedistance::FIRE_DISTANCE,
];

/// STN 73 0802's own tables only it has: the auxiliary value n (annex C)
/// and the greatest length and width of a zone (tables 10 to 12).
pub const FIRE_N_0802: &str = "fire_n_0802";
pub const FIRE_SIZE_0802: &str = "fire_size_0802";

/// Is the project a change of a building by STN 73 0802?
pub fn by_0802(model: &Model) -> bool {
    crate::firecheck::setup(model).regime() == creabim_core::firesetup::Regime::Change0802
}

/// The id a table is read by: its STN 73 0802 twin in a change by that
/// norm.
pub fn table_id(model: &Model, id: &str) -> String {
    if TWINS_0802.contains(&id) && by_0802(model) {
        format!("{id}_0802")
    } else {
        id.to_string()
    }
}

/// One of the fire tables: the project's own, else the application's; in
/// a change by STN 73 0802 its twin of that norm ([`TWINS_0802`]).
pub fn table<'a>(model: &'a Model, id: &str) -> Option<&'a ParamTable> {
    fireparams::find(&model.project_info()?.1.fire_params, &table_id(model, id))
}

/// The occupancy and fire load items rooms take from their type where
/// the designer has given none (the table [`ROOM_TYPE_USES`] of the
/// designer's parameters): a row marked "byt" only in a building that
/// has a room of a row without the mark (a bedroom tells a dwelling).
pub struct AutoUses {
    rows: Vec<(RoomType, String, String, bool)>,
    dwelling: bool,
}

impl AutoUses {
    pub fn new(model: &Model) -> Self {
        // a change by STN 73 0802 takes the items of its own annex A
        let load_col = table_id(model, FIRE_LOAD);
        let rows: Vec<(RoomType, String, String, bool)> = table(model, ROOM_TYPE_USES)
            .map(|t| {
                let col = |r: &Vec<String>, c: &str| {
                    t.column(c)
                        .and_then(|i| r.get(i))
                        .map_or(String::new(), |v| v.trim().to_string())
                };
                t.rows
                    .iter()
                    .filter_map(|r| {
                        let ty = RoomType::find(&col(r, "type"))?;
                        Some((
                            ty,
                            col(r, "occupancy"),
                            col(r, &load_col),
                            !col(r, "when").is_empty(),
                        ))
                    })
                    .collect()
            })
            .unwrap_or_default();
        let dwelling = model.iter().any(|e| match &e.kind {
            ElementKind::Room(r) => {
                let ty = RoomType::of(&r.occupancy, &e.name);
                rows.iter().any(|row| row.0 == ty && !row.3)
            }
            _ => false,
        });
        Self { rows, dwelling }
    }

    fn row(&self, r: &creabim_core::Room, name: &str) -> Option<&(RoomType, String, String, bool)> {
        let ty = RoomType::of(&r.occupancy, name);
        self.rows
            .iter()
            .find(|row| row.0 == ty && (!row.3 || self.dwelling))
    }

    /// The occupancy item of the room named `name`: its own, else its
    /// type's; empty with neither.
    pub fn occupancy(&self, r: &creabim_core::Room, name: &str) -> String {
        let own = r.fire_use.trim();
        if !own.is_empty() {
            return own.to_string();
        }
        self.row(r, name).map_or(String::new(), |row| row.1.clone())
    }

    /// The room's fire load item: its own, else its type's.
    pub fn fire_load(&self, r: &creabim_core::Room, name: &str) -> String {
        let own = r.fire_load.trim();
        if !own.is_empty() {
            return own.to_string();
        }
        self.row(r, name).map_or(String::new(), |row| row.2.clone())
    }
}

/// The fire risk's single value by its key.
fn value(t: Option<&ParamTable>, key: &str) -> Option<f64> {
    fireparams::number(t?.cell(key, "value"))
}

/// A value read off a grid by linear interpolation in both ways, held
/// at the edges: rows by their first cell, columns by their headers'
/// numbers (a header with no number is endless).
fn grid(t: &ParamTable, row: f64, col: f64, cols: &[usize]) -> Option<f64> {
    let rows: Vec<(f64, Vec<f64>)> = t
        .rows
        .iter()
        .filter_map(|r| {
            let key = fireparams::number(r.first()?)?;
            let vals: Option<Vec<f64>> = cols
                .iter()
                .map(|&c| r.get(c).and_then(|v| fireparams::number(v)))
                .collect();
            Some((key, vals?))
        })
        .collect();
    if rows.is_empty() || cols.is_empty() {
        return None;
    }
    let heads: Vec<f64> = cols
        .iter()
        .map(|&c| fireparams::number(&t.columns[c]).unwrap_or(f64::INFINITY))
        .collect();
    let along = |keys: &[f64], x: f64| -> (usize, usize, f64) {
        let last = keys.len() - 1;
        if x <= keys[0] {
            return (0, 0, 0.0);
        }
        for i in 0..last {
            if x <= keys[i + 1] {
                let span = keys[i + 1] - keys[i];
                let f = if span.is_finite() && span > 0.0 {
                    (x - keys[i]) / span
                } else {
                    0.0
                };
                return (i, i + 1, f);
            }
        }
        (last, last, 0.0)
    };
    let row_keys: Vec<f64> = rows.iter().map(|r| r.0).collect();
    let (r0, r1, fr) = along(&row_keys, row);
    let (c0, c1, fc) = along(&heads, col);
    let at = |r: usize| rows[r].1[c0] + (rows[r].1[c1] - rows[r].1[c0]) * fc;
    Some(at(r0) + (at(r1) - at(r0)) * fr)
}

/// The factor k of the openings' geometry by n, the largest room's area
/// and the clear height.
fn opening_k(model: &Model, area: f64, n: f64, sm: f64, hs: f64, missing: &mut Vec<String>) -> f64 {
    let risk = table(model, FIRE_RISK);
    let limit = value(risk, "k_small_area").unwrap_or(f64::INFINITY);
    if area <= limit {
        let Some(t) = table(model, FIRE_OPENING_K) else {
            missing.push(table_id(model, FIRE_OPENING_K));
            return 0.0;
        };
        let cols: Vec<usize> = (1..t.columns.len()).collect();
        return grid(t, n, sm, &cols).unwrap_or(0.0);
    }
    let Some(t) = table(model, FIRE_OPENING_K_LARGE) else {
        missing.push(table_id(model, FIRE_OPENING_K_LARGE));
        return 0.0;
    };
    // the columns come in pairs of a room area and a low and high
    // clear height ("750/3,6", "750/10,8")
    let (low, high) = (
        value(risk, "hs_low").unwrap_or(0.0),
        value(risk, "hs_high").unwrap_or(0.0),
    );
    let mut lows = vec![];
    let mut highs = vec![];
    for (i, c) in t.columns.iter().enumerate().skip(1) {
        let h = c.split('/').nth(1).and_then(fireparams::number);
        match h {
            Some(h) if (h - low).abs() < 1e-6 => lows.push(i),
            Some(h) if (h - high).abs() < 1e-6 => highs.push(i),
            _ => {}
        }
    }
    let area_of =
        |c: &str| fireparams::number(c.split('/').next().unwrap_or("")).unwrap_or(f64::INFINITY);
    // the column of the room area: the first whose limit holds it
    let pick = |cols: &[usize]| -> Option<f64> {
        let c = cols
            .iter()
            .copied()
            .find(|&c| sm <= area_of(&t.columns[c]))
            .or(cols.last().copied())?;
        grid(t, n, 0.0, &[c])
    };
    let (Some(kl), Some(kh)) = (pick(&lows), pick(&highs)) else {
        missing.push(table_id(model, FIRE_OPENING_K_LARGE));
        return 0.0;
    };
    let f = if high > low {
        ((hs - low) / (high - low)).clamp(0.0, 1.0)
    } else {
        0.0
    };
    kl + (kh - kl) * f
}

/// Which columns of table 1 a room takes (STN 92 0201-1, 4.3.1: "the
/// fixed fire load of the combustibles in the constructions of windows,
/// doors and floors may be found by table 1"): only where its own
/// windows, doors and floor hold combustibles. What the model does not
/// tell is taken as combustible and listed in `assumed`, never silently
/// (George 2026-12-04: strictly by the norm, no silent defaults).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FixedParts {
    pub windows: bool,
    pub doors: bool,
    pub floor: bool,
    /// The parts taken as combustible for want of data: "windows",
    /// "doors", "floor".
    pub assumed: Vec<&'static str>,
}

/// Whether a material holds combustibles by its reaction to fire class
/// (STN EN 13501-1): A1 and A2 do not. Without a class, a frame's
/// material tells by its kind (George 2026-12-04: a PVC window must be
/// enough): plastic and wood are combustible (PVC-U profiles are of
/// class B to E, wood D), metals and glass are A1 without testing
/// (Commission Decision 96/603/EC); none where neither tells.
fn combustible_material(model: &Model, id: Option<ElementId>) -> Option<bool> {
    let e = model.get(id?)?;
    let ElementKind::Material(m) = &e.kind else {
        return None;
    };
    let class = m.fire.trim().to_uppercase();
    if !class.is_empty() {
        return Some(!(class.starts_with("A1") || class.starts_with("A2")));
    }
    combustible_by_kind(&m.category, &e.name)
}

/// A material's combustibility by its category, or, uncategorised, by
/// its name.
fn combustible_by_kind(category: &str, name: &str) -> Option<bool> {
    match category.trim().to_lowercase().as_str() {
        "plastic" | "wood" | "timber" => return Some(true),
        "aluminium" | "steel" | "metal" | "glass" => return Some(false),
        _ => {}
    }
    let n = name.to_lowercase();
    let any = |words: &[&str]| words.iter().any(|w| n.contains(w));
    if any(&[
        "pvc", "plast", "drev", "wood", "timber", "smrek", "dub", "borovic",
    ]) {
        Some(true)
    } else if any(&["hliník", "hlinik", "alumin", "oceľ", "ocel", "steel"]) {
        Some(false)
    } else {
        None
    }
}

/// The parts of table 1 the room `r` with the outline `outline` has.
pub fn fixed_parts(model: &Model, r: &creabim_core::Room, outline: &[DVec2]) -> FixedParts {
    use creabim_core::joinery::{DoorFrame, DoorMaterial};
    let mut parts = FixedParts::default();
    let (mut windows_unknown, mut doors_unknown) = (false, false);
    for e in model.iter() {
        let ElementKind::Opening(o) = &e.kind else {
            continue;
        };
        if !matches!(o.kind, OpeningKind::Window | OpeningKind::Door) {
            continue;
        }
        let Some(ElementKind::Wall(w)) = model.get(o.host).map(|h| &h.kind) else {
            continue;
        };
        if w.level != r.level {
            continue;
        }
        let along = (w.end - w.start).normalize_or_zero();
        let mid = w.start + along * (o.offset + o.width / 2.0);
        let n = DVec2::new(-along.y, along.x) * (w.thickness / 2.0 + 0.15);
        if !creabim_core::polygon::contains(outline, mid + n)
            && !creabim_core::polygon::contains(outline, mid - n)
        {
            continue;
        }
        if o.kind == OpeningKind::Window {
            match combustible_material(model, o.material) {
                Some(c) => parts.windows |= c,
                None => windows_unknown = true,
            }
        } else {
            let c = match &o.door {
                // the leaf and the frame as the door is specified
                Some(d) => Some(
                    matches!(d.leaf, DoorMaterial::Timber | DoorMaterial::Plastic)
                        || matches!(
                            d.frame,
                            DoorFrame::Timber | DoorFrame::Lining | DoorFrame::Plastic
                        ),
                ),
                None => combustible_material(model, o.material),
            };
            match c {
                Some(c) => parts.doors |= c,
                None => doors_unknown = true,
            }
        }
    }
    if windows_unknown && !parts.windows {
        parts.windows = true;
        parts.assumed.push("windows");
    }
    if doors_unknown && !parts.doors {
        parts.doors = true;
        parts.assumed.push("doors");
    }
    // the floor: the wear layer (nášľapná vrstva, table 1 note a)) of
    // the slab the room stands on
    let top = model.iter().find_map(|e| match &e.kind {
        ElementKind::Slab(s)
            if s.level == r.level
                && s.boundary.len() > 2
                && creabim_core::polygon::contains(&s.boundary, r.at) =>
        {
            match creabim_core::assembly::assembly_of(model, e) {
                Some((_, a)) => Some(
                    a.layers
                        .iter()
                        .find(|l| l.thickness > 0.0)
                        .and_then(|l| l.material),
                ),
                None => Some(s.material),
            }
        }
        _ => None,
    });
    match top.and_then(|m| combustible_material(model, m)) {
        Some(c) => parts.floor = c,
        None => {
            parts.floor = true;
            parts.assumed.push("floor");
        }
    }
    parts
}

/// The fixed fire load of a room by its area, table 1: the columns of
/// the parts it has.
fn fixed_load(model: &Model, area: f64, parts: &FixedParts) -> Option<f64> {
    let t = table(model, FIRE_FIXED_LOAD)?;
    let row = t.rows.iter().find(|r| {
        fireparams::number(r.first().map_or("", |s| s.as_str())).is_none_or(|a| area <= a)
    })?;
    let mut sum = 0.0;
    for (name, on) in [
        ("windows", parts.windows),
        ("doors", parts.doors),
        ("floors", parts.floor),
    ] {
        if on {
            sum += fireparams::number(row.get(t.column(name)?)?)?;
        }
    }
    Some(sum)
}

/// STN 73 0802 annex C, table C.1: the auxiliary value n by So/S (rows)
/// and ho/hs (columns), read between its values (5.5.5 a)).
fn n_0802(model: &Model, so_s: f64, ho_hs: f64, missing: &mut Vec<String>) -> f64 {
    let Some(t) = table(model, FIRE_N_0802) else {
        missing.push(FIRE_N_0802.into());
        return 0.0;
    };
    let cols: Vec<usize> = (1..t.columns.len()).collect();
    grid(t, so_s, ho_hs, &cols).unwrap_or(0.0)
}

/// STN 73 0802 annex D: the factor k by n and the prevailing room area
/// Sm; over 500 m² (table D.2) also by the clear height hs, read between
/// the columns of Sm and of hs linearly (5.5.6).
fn k_0802(model: &Model, area: f64, n: f64, sm: f64, hs: f64, missing: &mut Vec<String>) -> f64 {
    let risk = table(model, FIRE_RISK);
    if area <= value(risk, "k_small_area").unwrap_or(f64::INFINITY) {
        return opening_k(model, area, n, sm, hs, missing);
    }
    let Some(t) = table(model, FIRE_OPENING_K_LARGE) else {
        missing.push(table_id(model, FIRE_OPENING_K_LARGE));
        return 0.0;
    };
    let (low, high) = (
        value(risk, "hs_low").unwrap_or(0.0),
        value(risk, "hs_high").unwrap_or(0.0),
    );
    // the columns: (Sm, hs, index)
    let cols: Vec<(f64, f64, usize)> = t
        .columns
        .iter()
        .enumerate()
        .skip(1)
        .filter_map(|(i, c)| {
            let (a, h) = c.split_once('/')?;
            Some((fireparams::number(a)?, fireparams::number(h)?, i))
        })
        .collect();
    // k at n for one hs, read between the columns of Sm
    let at = |h: f64| -> Option<f64> {
        let mut line: Vec<(f64, f64)> = cols
            .iter()
            .filter(|c| (c.1 - h).abs() < 1e-6)
            .filter_map(|c| Some((c.0, grid(t, n, 0.0, &[c.2])?)))
            .collect();
        line.sort_by(|a, b| a.0.total_cmp(&b.0));
        let first = line.first()?;
        if sm <= first.0 {
            return Some(first.1);
        }
        for w in line.windows(2) {
            if sm <= w[1].0 {
                let f = (sm - w[0].0) / (w[1].0 - w[0].0);
                return Some(w[0].1 + (w[1].1 - w[0].1) * f);
            }
        }
        line.last().map(|l| l.1)
    };
    let (Some(kl), Some(kh)) = (at(low), at(high)) else {
        missing.push(table_id(model, FIRE_OPENING_K_LARGE));
        return 0.0;
    };
    let f = if high > low {
        ((hs - low) / (high - low)).clamp(0.0, 1.0)
    } else {
        0.0
    };
    kl + (kh - kl) * f
}

/// STN 73 0802, 5.7.1 b) as the norm words it: ba) lo <= pv < hi with
/// any a, bb) pv < lo with a over `na` (its numbers from the table).
fn no_risk_0802(pv: f64, a: f64, lo: Option<f64>, hi: Option<f64>, na: Option<f64>) -> bool {
    match (lo, hi, na) {
        (Some(lo), Some(hi), Some(na)) => (pv >= lo - 1e-9 && pv < hi) || (pv < lo && a > na),
        _ => false,
    }
}

/// STN 73 0802 tables 10 to 12: the greatest length and width of a zone
/// by its structural system, its factor a, the building's storeys above
/// ground, the zone's height position hp and whether it is under ground;
/// none where the table gives none (a combustible zone under ground).
fn size_0802(
    model: &Model,
    system: char,
    a: f64,
    single: bool,
    hp: f64,
    underground: bool,
    missing: &mut Vec<String>,
) -> Option<(f64, f64)> {
    let Some(t) = table(model, FIRE_SIZE_0802) else {
        missing.push(FIRE_SIZE_0802.into());
        return None;
    };
    let group = if underground {
        match system {
            'N' => "high",
            _ => "under",
        }
    } else if single {
        "single"
    } else if system == 'N' && hp > 22.5 + 1e-9 {
        "high"
    } else {
        "multi"
    };
    let (cl, cw) = (
        t.column(&format!("{group}_l"))?,
        t.column(&format!("{group}_w"))?,
    );
    let mut rows: Vec<(f64, f64, f64)> = t
        .rows
        .iter()
        .filter(|r| r.first().is_some_and(|s| s.trim().starts_with(system)))
        .filter_map(|r| {
            Some((
                fireparams::number(r.get(1)?)?,
                fireparams::number(r.get(cl)?)?,
                fireparams::number(r.get(cw)?)?,
            ))
        })
        .collect();
    rows.sort_by(|x, y| x.0.total_cmp(&y.0));
    let first = rows.first()?;
    if a <= first.0 {
        return Some((first.1, first.2));
    }
    for w in rows.windows(2) {
        if a <= w[1].0 {
            let f = (a - w[0].0) / (w[1].0 - w[0].0);
            return Some((
                w[0].1 + (w[1].1 - w[0].1) * f,
                w[0].2 + (w[1].2 - w[0].2) * f,
            ));
        }
    }
    rows.last().map(|r| (r.1, r.2))
}

/// The building's storeys above and under ground and the elevation of
/// its first storey above ground, as the fire height counts them
/// ([`crate::firezones::fire_height`]: a storey is above ground when its
/// floor is no more than 1,5 m under the highest ground at the building),
/// so that npn and npp of (39) and (40) and the codes of the zones agree.
pub(crate) fn storeys(model: &Model) -> (usize, usize, Option<f64>) {
    match crate::firezones::fire_height(model) {
        Some(h) => (h.above, h.below, model.level(h.first).map(|l| l.elevation)),
        None => (0, 0, None),
    }
}

/// The fire risk of every zone of the model.
pub fn zones(model: &Model) -> Vec<ZoneRisk> {
    let risk = table(model, FIRE_RISK);
    let loads = table(model, FIRE_LOAD);
    let auto = AutoUses::new(model);
    let system = model
        .project_info()
        .map(|p| p.1.fire_system.trim().to_string())
        .unwrap_or_default();
    let system_assumed = system.is_empty();
    let system = if system_assumed { "N".into() } else { system };
    let (above, below, first_elevation) = storeys(model);
    let walls = crate::firezones::outer_walls(model);
    let by0802 = by_0802(model);
    let mut out = vec![];
    for z in crate::firezones::zones(model) {
        let mut missing: Vec<String> = vec![];
        for (id, t) in [(FIRE_LOAD, loads), (FIRE_RISK, risk)] {
            if t.is_none() {
                missing.push(table_id(model, id));
            }
        }
        // STN 73 0802 counts no remaining corridor area: a room with no
        // item leaves the zone's pv unknown
        let comm = value(risk, "comm_pn");
        let incomplete_unlisted = comm.is_none();
        let comm = comm.unwrap_or(0.0);
        let an_default = value(risk, "an_default").unwrap_or(1.0);
        let a_fixed = value(risk, "as").unwrap_or(1.0);
        let (mut s, mut sm, mut pn_s, mut ps_s, mut pa_s, mut hs_s) =
            (0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
        let (mut so, mut so_h, mut so_root) = (0.0, 0.0, 0.0);
        let mut unlisted = vec![];
        let mut underground = true;
        let mut by_level: Vec<(ElementId, f64)> = vec![];
        let mut ps_assumed: Vec<(ElementId, Vec<&'static str>)> = vec![];
        let (mut pan_s, mut items) = (0.0, vec![]);
        for &id in &z.rooms {
            let Some(ElementKind::Room(r)) = model.get(id).map(|e| &e.kind) else {
                continue;
            };
            let Some(shape) = room::shape(model, id) else {
                continue;
            };
            let area = room::net_area(model, r, &shape);
            let level_z = model.level(r.level).map(|l| l.elevation);
            if first_elevation.is_none_or(|f| level_z.is_none_or(|z| z >= f - 1e-6)) {
                underground = false;
            }
            match by_level.iter_mut().find(|l| l.0 == r.level) {
                Some(l) => l.1 += area,
                None => by_level.push((r.level, area)),
            }
            let item = auto.fire_load(r, &model.get(id).map_or(String::new(), |e| e.name.clone()));
            items.push(item.clone());
            let row = loads.and_then(|t| t.row(&item));
            let cell = |c: &str| row.and_then(|_| fireparams::number(loads?.cell(&item, c)));
            let (pn, an) = match cell("pn") {
                Some(pn) => (pn, cell("an").unwrap_or(an_default)),
                None => {
                    unlisted.push(id);
                    (comm, an_default)
                }
            };
            let ps = match r.fire_ps {
                Some(ps) => ps,
                None => {
                    let parts = fixed_parts(model, r, &shape.outline);
                    if !parts.assumed.is_empty() {
                        ps_assumed.push((id, parts.assumed.clone()));
                    }
                    fixed_load(model, area, &parts).unwrap_or_else(|| {
                        let id = table_id(model, FIRE_FIXED_LOAD);
                        if !missing.contains(&id) {
                            missing.push(id);
                        }
                        0.0
                    })
                }
            };
            s += area;
            sm = f64::max(sm, area);
            pn_s += pn * area;
            ps_s += ps * area;
            pa_s += (pn * an + ps * a_fixed) * area;
            pan_s += pn * an * area;
            hs_s += room::height(model, r) * area;
            // the room's openings in outer walls
            for w in walls.iter().filter(|w| w.wall.level == r.level) {
                let along = (w.wall.end - w.wall.start).normalize_or_zero();
                for e in model.iter() {
                    let ElementKind::Opening(o) = &e.kind else {
                        continue;
                    };
                    if o.host != w.id {
                        continue;
                    }
                    let counted = match o.kind {
                        OpeningKind::Window => true,
                        OpeningKind::Door => o.door.as_ref().is_none_or(|d| d.fire.is_none()),
                        OpeningKind::Hole | OpeningKind::Niche => false,
                    };
                    if !counted {
                        continue;
                    }
                    let mid: DVec2 = w.wall.start + along * (o.offset + o.width / 2.0)
                        - w.outward * (w.wall.thickness / 2.0 + 0.15);
                    if !creabim_core::polygon::contains(&shape.outline, mid) {
                        continue;
                    }
                    let a = o.width * o.height;
                    so += a;
                    so_h += a * o.height;
                    so_root += a * o.height.sqrt();
                }
            }
        }
        let first = z.rooms.first().copied().unwrap_or_default();
        if s <= 0.0 {
            continue;
        }
        let p = (pn_s + ps_s) / s;
        let a = if pn_s + ps_s > 0.0 {
            pa_s / (pn_s + ps_s)
        } else {
            an_default
        };
        let hs = hs_s / s;
        let ho = if so > 0.0 { so_h / so } else { 0.0 };
        let n_min = value(risk, "n_min").unwrap_or(0.0);
        let n = if so > 0.0 && hs > 0.0 {
            if by0802 {
                // annex C, table C.1
                n_0802(model, so / s, ho / hs, &mut missing).max(n_min)
            } else {
                (so / s * (ho / hs).sqrt()).max(n_min)
            }
        } else {
            n_min
        };
        let k = if by0802 {
            k_0802(model, s, n, sm, hs, &mut missing)
        } else {
            opening_k(model, s, n, sm, hs, &mut missing)
        };
        let b_raw = if so_root > 0.0 {
            s * k / so_root
        } else if n_min > 0.0 && hs > 0.0 {
            k / (n_min * hs.sqrt())
        } else {
            0.0
        };
        let b = b_raw.clamp(
            value(risk, "b_min").unwrap_or(0.0),
            value(risk, "b_max").unwrap_or(f64::INFINITY),
        );
        // STN 73 0802 (1): pv = p·a·b·c; c of 5.6 only where its
        // conditions are shown, the table gives 1
        let c = if by0802 {
            value(risk, "c").unwrap_or(1.0)
        } else {
            1.0
        };
        let pv = p * a * b * c;
        let incomplete = incomplete_unlisted && !unlisted.is_empty();
        let no_risk = if by0802 {
            // 5.7.1 as the norm words it: ba) 3,5 <= pv < 7,5 with any
            // a, bb) pv < 3,5 with a > 1,1
            let (lo, hi, na) = (
                value(risk, "none_pv_low"),
                value(risk, "none_pv_high"),
                value(risk, "none_a"),
            );
            system.starts_with('N') && !incomplete && no_risk_0802(pv, a, lo, hi, na)
        } else {
            system == "N"
                && (value(risk, "none_pv").is_some_and(|v| pv <= v)
                    || (value(risk, "none_pv_low_a").is_some_and(|v| pv <= v)
                        && value(risk, "none_a").is_some_and(|v| a <= v)))
        };
        let storeys_here = z.levels.len();
        let sys = system.chars().next().unwrap_or('N');
        let size_0802 = if by0802 && !no_risk && !incomplete {
            // hp: the zone's highest floor over the first storey's
            let hp = by_level
                .iter()
                .filter_map(|l| model.level(l.0).map(|l| l.elevation))
                .fold(f64::NEG_INFINITY, f64::max)
                - first_elevation.unwrap_or(0.0);
            size_0802(
                model,
                sys,
                a.clamp(0.3, 1.3),
                above <= 1,
                hp.max(0.0),
                underground,
                &mut missing,
            )
            .map(|(l, w)| {
                // 6.3.9 b): one storey with a <= 1,1 and a
                // non-combustible structure
                let grow = if sys == 'N' && storeys_here == 1 {
                    let v = |k: &str| value(risk, k);
                    match (
                        v("grow_a"),
                        v("grow_pv_from"),
                        v("grow_pv_1"),
                        v("grow_pv_2"),
                    ) {
                        (Some(ga), Some(from), Some(p1), Some(p2)) if a <= ga + 1e-9 => {
                            if pv >= from - 1e-9 && pv <= p1 + 1e-9 {
                                v("grow_1").unwrap_or(1.0)
                            } else if pv > p1 && pv <= p2 + 1e-9 {
                                v("grow_2").unwrap_or(1.0)
                            } else {
                                1.0
                            }
                        }
                        _ => 1.0,
                    }
                } else {
                    1.0
                };
                (l * grow, w * grow)
            })
        } else {
            None
        };
        // production buildings have their own Smax (STN 92 0201-1, 6.3,
        // (49)): not worked out here, the check says so
        let production = crate::fireprod::applies(model);
        let smax = if production {
            None
        } else if by0802 {
            // 6.3.7: the greatest area of a storey, length times width
            size_0802.map(|(l, w)| l * w)
        } else if no_risk || value(risk, "no_smax_area").is_none_or(|v| s <= v) {
            None
        } else {
            let a_c = a.clamp(
                value(risk, "a_min").unwrap_or(0.0),
                value(risk, "a_max").unwrap_or(f64::INFINITY),
            );
            let c = if underground {
                value(risk, "c_N")
                    .zip(value(risk, "c_under"))
                    .map(|(c, u)| c * (u + below as f64).sqrt())
            } else {
                value(risk, &format!("c_{system}"))
            };
            let npn = above.max(1) as f64;
            match (value(risk, "smax_1"), value(risk, "smax_2"), c) {
                (Some(s1), Some(s2), Some(c)) if c > 0.0 => {
                    Some((s1 - s2 * a_c.ln()) / (c * npn.sqrt()))
                }
                _ => None,
            }
        };
        let z_key = format!("z_{sys}");
        let storeys_max = value(risk, &z_key)
            .filter(|_| pv > 0.0 && !incomplete && !production)
            .map(|v| {
                if by0802 {
                    // 6.3.2 b), 6.3.3: rounded, at least 1 (6.3.4)
                    (v / pv).round().max(1.0) as u32
                } else {
                    (v / pv).floor().max(1.0) as u32
                }
            });
        out.push(ZoneRisk {
            code: z.code,
            first,
            area: s,
            largest: sm,
            pn: pn_s / s,
            ps: ps_s / s,
            p,
            a,
            an: if pn_s > 0.0 { pan_s / pn_s } else { an_default },
            rooms: z.rooms.clone(),
            items,
            openings: so,
            ho,
            hs,
            openings_root: so_root,
            underground,
            n,
            k,
            b,
            pv,
            no_risk,
            smax,
            storeys_max,
            storeys: storeys_here,
            storey_area: by_level.iter().map(|l| l.1).fold(0.0, f64::max),
            system_assumed,
            ps_assumed,
            unlisted,
            missing,
            size_0802,
            c,
            incomplete,
        });
    }
    out
}

fn num(v: f64, places: usize) -> String {
    format!("{v:.places$}").replace('.', ",")
}

/// The fire risk of the zones as a table.
pub fn schedule(model: &Model) -> Schedule {
    let col = |title: &'static str, width: f64, numeric: bool| Column {
        title,
        field: None,
        width,
        numeric,
        align: None,
    };
    let columns = vec![
        col("Fire zone", 22.0, false),
        col("Area", 20.0, true),
        col("p [kg/m²]", 16.0, true),
        col("a", 12.0, true),
        col("b", 12.0, true),
        col("pv [kg/m²]", 18.0, true),
        col("Smax [m²]", 18.0, true),
        col("Max. fire storeys", 18.0, true),
        col("Note", 60.0, false),
    ];
    let units = model.units();
    let rows = zones(model)
        .into_iter()
        .map(|z| {
            let mut notes: Vec<String> = vec![];
            if z.system_assumed {
                notes.push(creabim_core::words::tr(
                    "structural system not given, taken as non-combustible",
                ));
            }
            if z.no_risk {
                notes.push(creabim_core::words::tr("without fire risk"));
            }
            if z.too_large() {
                notes.push(creabim_core::words::tr("AREA OVER Smax"));
            }
            if z.too_tall() {
                notes.push(creabim_core::words::tr("MORE FIRE STOREYS THAN ALLOWED"));
            }
            if !z.unlisted.is_empty() {
                notes.push(format!(
                    "{}: {}",
                    creabim_core::words::tr("rooms without a fire load item, taken as corridor"),
                    z.unlisted.len()
                ));
            }
            if !z.missing.is_empty() {
                notes.push(format!(
                    "{}: {}",
                    creabim_core::words::tr("missing parameters"),
                    z.missing.join(", ")
                ));
            }
            Row {
                id: z.first,
                group: false,
                cells: vec![
                    z.code.clone(),
                    units.area(z.area),
                    num(z.p, 1),
                    num(z.a, 2),
                    num(z.b, 2),
                    num(z.pv, 1),
                    z.smax.map(|s| num(s, 0)).unwrap_or_else(|| "-".into()),
                    z.storeys_max
                        .map(|s| s.to_string())
                        .unwrap_or_else(|| "-".into()),
                    notes.join("; "),
                ],
            }
        })
        .collect::<Vec<_>>();
    let listed = rows.len();
    Schedule {
        category: ScheduleCategory::FireRisk,
        columns,
        rows,
        totals: vec![],
        listed,
        above_totals: vec![],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use creabim_core::{Element, Transaction};

    /// Made-up parameters in the file's shape: the norm's values are
    /// not in the repository.
    const PARAMS: &str = "#table fire_load\n#columns item\tname\tan\tpn\tnote\n\
        T1\tTest room\t1,0\t40\t\n\
        #table fire_fixed_load\n#columns area\twindows\tdoors\tfloors\n\
        1000\t2,0\t1,0\t4,0\n\t1,0\t0,5\t4,0\n\
        #table fire_opening_k\n#columns n\t10\t100\n\
        0,005\t0,01\t0,02\n0,1\t0,1\t0,2\n\
        #table fire_risk\n#columns key\tvalue\tnote\n\
        comm_pn\t5\t\nas\t0,9\t\nan_default\t1,2\t\nb_min\t0,5\t\nb_max\t2,0\t\n\
        n_min\t0,005\t\nk_small_area\t500\t\nnone_pv\t3\t\nsmax_1\t1000\t\n\
        smax_2\t2000\t\na_min\t0,3\t\na_max\t1,3\t\nc_N\t0,2\t\nz_N\t200\t\nno_smax_area\t10\t\n";

    #[test]
    fn a_zone_gets_its_design_fire_load_and_limits() {
        let mut m = creabim_core::starter::starter_house();
        let rooms: Vec<Element> = m
            .iter()
            .filter(|e| matches!(e.kind, ElementKind::Room(_)))
            .cloned()
            .collect();
        let mut tx = Transaction::new("zones");
        for (i, e) in rooms.iter().enumerate() {
            let mut n = e.clone();
            if let ElementKind::Room(r) = &mut n.kind {
                r.fire_zone = "N1.01".into();
                if i > 0 {
                    r.fire_load = "T1".into();
                }
            }
            tx = tx.replace(e.clone(), n);
        }
        tx.apply(&mut m).unwrap();
        // without the parameters it says what is missing
        let z = zones(&m);
        assert_eq!(z.len(), 1);
        assert!(z[0].missing.iter().any(|t| t == FIRE_LOAD));
        let mut info = m.project_info().map(|p| p.1.clone()).unwrap_or_default();
        info.fire_params = fireparams::parse(PARAMS);
        creabim_core::set_project(&m, info).apply(&mut m).unwrap();
        let z = &zones(&m)[0];
        assert!(z.missing.is_empty(), "{:?}", z.missing);
        assert_eq!(z.unlisted.len(), 1);
        assert!(z.p > 5.0 && z.p < 47.0, "{z:?}");
        assert!(z.a > 0.9 && z.a < 1.2);
        assert!(z.openings > 0.0 && z.b >= 0.5 && z.b <= 2.0);
        assert!((z.pv - z.p * z.a * z.b).abs() < 1e-9);
        let smax = z.smax.expect("Smax worked out");
        assert!(smax > 0.0);
        assert!(z.storeys_max.unwrap() >= 1);
        let s = schedule(&m);
        assert_eq!(s.rows.len(), 1);
        assert_eq!(s.rows[0].cells[0], "N1.01");
    }

    /// Audit 2026-12-04: Smax limits a fire storey, and a zone over two
    /// storeys was held against it by its mean storey (all its area
    /// over the number of storeys), not by its largest one.
    #[test]
    fn smax_is_held_against_the_largest_storey() {
        let z = ZoneRisk {
            code: "N01.01".into(),
            first: ElementId::default(),
            area: 500.0,
            largest: 50.0,
            pn: 40.0,
            ps: 10.0,
            p: 50.0,
            a: 1.0,
            an: 1.0,
            rooms: vec![],
            items: vec![],
            openings: 0.0,
            ho: 0.0,
            hs: 2.7,
            openings_root: 0.0,
            underground: false,
            n: 0.005,
            k: 0.01,
            b: 1.0,
            pv: 50.0,
            no_risk: false,
            smax: Some(350.0),
            storeys_max: Some(3),
            storeys: 2,
            storey_area: 400.0,
            system_assumed: false,
            ps_assumed: vec![],
            unlisted: vec![],
            missing: vec![],
            size_0802: None,
            c: 1.0,
            incomplete: false,
        };
        assert!(z.too_large(), "400 m² on one storey is over 350");
        let z = ZoneRisk {
            storey_area: 250.0,
            ..z
        };
        assert!(!z.too_large());
    }

    /// Audit 2026-12-04: a structural system not given is taken as
    /// non-combustible, and the zone says so.
    #[test]
    fn a_system_not_given_is_marked_as_assumed() {
        let mut m = creabim_core::starter::starter_house();
        let rooms: Vec<Element> = m
            .iter()
            .filter(|e| matches!(e.kind, ElementKind::Room(_)))
            .cloned()
            .collect();
        let mut tx = Transaction::new("zones");
        for e in &rooms {
            let mut n = e.clone();
            if let ElementKind::Room(r) = &mut n.kind {
                r.fire_zone = "N01.01".into();
                r.fire_load = "T1".into();
            }
            tx = tx.replace(e.clone(), n);
        }
        tx.apply(&mut m).unwrap();
        let mut info = m.project_info().map(|p| p.1.clone()).unwrap_or_default();
        info.fire_params = fireparams::parse(PARAMS);
        creabim_core::set_project(&m, info.clone())
            .apply(&mut m)
            .unwrap();
        let z = &zones(&m)[0];
        assert!(z.system_assumed);
        assert!(
            schedule(&m).rows[0].cells[8].contains(&creabim_core::words::tr(
                "structural system not given, taken as non-combustible"
            ))
        );
        info.fire_system = "N".into();
        creabim_core::set_project(&m, info).apply(&mut m).unwrap();
        let z2 = &zones(&m)[0];
        assert!(!z2.system_assumed);
        assert_eq!(z2.storeys_max, z.storeys_max);
        // the starter house's storeys: both its rooms' storeys counted
        assert!(z2.storey_area > 0.0 && z2.storey_area <= z2.area);
    }

    /// Audit 2026-12-04 (STN 92 0201-1, 4.3.1, George's screenshot):
    /// table 1 counts only the windows, doors and floor that hold
    /// combustibles; it was added whole to every room, one with tiles,
    /// steel doors and no window too.
    #[test]
    fn table_1_counts_only_the_combustible_parts() {
        let m = creabim_core::starter::starter_house();
        let mut info = m.project_info().map(|p| p.1.clone()).unwrap_or_default();
        info.fire_params = fireparams::parse(PARAMS);
        let mut m = m;
        creabim_core::set_project(&m, info).apply(&mut m).unwrap();
        let all = FixedParts {
            windows: true,
            doors: true,
            floor: true,
            assumed: vec![],
        };
        // the made-up table: 2 + 1 + 4 up to 1000 m²
        assert_eq!(fixed_load(&m, 20.0, &all), Some(7.0));
        let floor_only = FixedParts {
            windows: false,
            doors: false,
            ..all.clone()
        };
        assert_eq!(fixed_load(&m, 20.0, &floor_only), Some(4.0));
        let none = FixedParts::default();
        assert_eq!(fixed_load(&m, 20.0, &none), Some(0.0));
    }

    /// A material's class tells: A1 and A2 hold no combustibles, any
    /// other class does, none given is not known.
    #[test]
    fn a_material_s_class_tells_whether_it_is_combustible() {
        let mut m = Model::default();
        let mat = |name: &str, fire: &str| {
            Element::new(
                name,
                ElementKind::Material(creabim_core::Material {
                    fire: fire.into(),
                    ..Default::default()
                }),
            )
        };
        let (a, b, c, d) = (
            mat("tile", "A1"),
            mat("screed", "A2fl-s1"),
            mat("laminate", "D-s2,d0"),
            mat("unknown", ""),
        );
        let ids = [a.id, b.id, c.id, d.id];
        Transaction::new("m")
            .insert(a)
            .insert(b)
            .insert(c)
            .insert(d)
            .apply(&mut m)
            .unwrap();
        assert_eq!(combustible_material(&m, Some(ids[0])), Some(false));
        assert_eq!(combustible_material(&m, Some(ids[1])), Some(false));
        assert_eq!(combustible_material(&m, Some(ids[2])), Some(true));
        assert_eq!(combustible_material(&m, Some(ids[3])), None);
        assert_eq!(combustible_material(&m, None), None);
    }

    /// Windows with no material are taken as combustible and said so;
    /// a PVC frame tells by its kind (George 2026-12-04).
    #[test]
    fn parts_the_model_does_not_tell_are_listed() {
        let listed = |m: &Model| {
            m.iter().any(|e| match &e.kind {
                ElementKind::Room(r) => room::shape(m, e.id)
                    .map(|s| fixed_parts(m, r, &s.outline))
                    .is_some_and(|p| p.windows && p.assumed.contains(&"windows")),
                _ => false,
            })
        };
        let m = creabim_core::starter::starter_house();
        let mut bare = m.clone();
        let mut tx = Transaction::new("no materials");
        for e in m.iter() {
            if let ElementKind::Opening(o) = &e.kind {
                if o.kind == OpeningKind::Window {
                    let mut after = e.clone();
                    if let ElementKind::Opening(o) = &mut after.kind {
                        o.material = None;
                    }
                    tx = tx.replace(e.clone(), after);
                }
            }
        }
        tx.apply(&mut bare).unwrap();
        assert!(listed(&bare));
        // the starter's windows are PVC: known as combustible
        let has_pvc = m.iter().any(|e| {
            matches!(&e.kind, ElementKind::Opening(o) if o.kind == OpeningKind::Window
                && combustible_material(&m, o.material) == Some(true))
        });
        if has_pvc {
            assert!(!listed(&m));
        }
    }

    #[test]
    fn the_grid_reads_between_its_rows_and_columns() {
        let t = &fireparams::parse(PARAMS)
            .into_iter()
            .find(|t| t.id == FIRE_OPENING_K)
            .unwrap();
        let v = grid(t, 0.0525, 55.0, &[1, 2]).unwrap();
        assert!((v - 0.0825).abs() < 1e-9, "{v}");
        assert_eq!(grid(t, 0.0, 0.0, &[1, 2]), Some(0.01));
        assert_eq!(grid(t, 1.0, 1000.0, &[1, 2]), Some(0.2));
    }

    /// A room with no item takes its type's; a row marked "byt" only
    /// where the building has a room of an unmarked row; a given item
    /// wins.
    #[test]
    fn a_room_type_gives_the_items_the_designer_left_out() {
        let tables = "#table room_type_uses\n#columns type\toccupancy\tfire_load\twhen\n\
            Spálňa\tU1\tT1\t\nKuchyňa\tU1\tT1\tbyt\n";
        let mut m = Model::default();
        let level = Element::new(
            "1.NP",
            ElementKind::Level(creabim_core::Level {
                elevation: 0.0,
                height: 3.0,
            }),
        );
        let lid = level.id;
        Transaction::new("l").insert(level).apply(&mut m).unwrap();
        let room = |name: &str, own: &str| -> (Element, creabim_core::Room) {
            let r = creabim_core::Room {
                level: lid,
                fire_load: own.into(),
                ..Default::default()
            };
            (Element::new(name, ElementKind::Room(r.clone())), r)
        };
        let info = creabim_core::ProjectInfo {
            fire_params: fireparams::parse(tables),
            ..Default::default()
        };
        creabim_core::set_project(&m, info).apply(&mut m).unwrap();
        let (k, kitchen) = room("Kuchyňa", "");
        Transaction::new("k").insert(k).apply(&mut m).unwrap();
        // a kitchen alone tells no dwelling
        let auto = AutoUses::new(&m);
        assert_eq!(auto.fire_load(&kitchen, "Kuchyňa"), "");
        let (b, bed) = room("Spálňa 1", "");
        Transaction::new("b").insert(b).apply(&mut m).unwrap();
        let auto = AutoUses::new(&m);
        assert_eq!(auto.fire_load(&kitchen, "Kuchyňa"), "T1");
        assert_eq!(auto.occupancy(&bed, "Spálňa 1"), "U1");
        let (_, own) = room("Spálňa 2", "X9");
        assert_eq!(auto.fire_load(&own, "Spálňa 2"), "X9");
        assert_eq!(auto.fire_load(&kitchen, "Garáž"), "");
    }

    #[test]
    fn a_frame_material_tells_its_combustibility_by_its_kind() {
        assert_eq!(
            combustible_by_kind("plastic", "PVC, RAL 9016 white"),
            Some(true)
        );
        assert_eq!(combustible_by_kind("", "plast PVC"), Some(true));
        assert_eq!(combustible_by_kind("", "Drevo smrek"), Some(true));
        assert_eq!(
            combustible_by_kind("aluminium", "Hliník RAL 7016"),
            Some(false)
        );
        assert_eq!(combustible_by_kind("", "Hliníkový profil"), Some(false));
        assert_eq!(combustible_by_kind("", "Iné"), None);
    }

    /// A change by STN 73 0802 reads that norm's twin of a table and the
    /// room types' column of its annex A; any other project the tables
    /// for a new building (made-up values).
    #[test]
    fn a_change_by_0802_reads_its_own_tables() {
        use creabim_core::firesetup::{FireSetup, Work};
        let tables = "#table fire_load\n#columns item\tname\tan\tpn\tnote\nT1\tNew\t1,0\t40\t\n\
            #table fire_load_0802\n#columns item\tname\tan\tpn\tnote\nT1\tOld\t1,0\t30\t\n\
            #table room_type_uses\n#columns type\toccupancy\tfire_load\twhen\tfire_load_0802\n\
            Spálňa\tU1\tT1\t\tT2\n";
        let mut m = Model::default();
        let mut info = creabim_core::ProjectInfo {
            fire_params: fireparams::parse(tables),
            ..Default::default()
        };
        creabim_core::set_project(&m, info.clone())
            .apply(&mut m)
            .unwrap();
        assert!(!by_0802(&m));
        assert_eq!(table_id(&m, FIRE_LOAD), "fire_load");
        assert_eq!(table(&m, FIRE_LOAD).unwrap().rows[0][1], "New");
        info.fire_setup = FireSetup {
            work: Work::Change,
            pbs_by_2000: true,
            ..Default::default()
        };
        creabim_core::set_project(&m, info).apply(&mut m).unwrap();
        assert!(by_0802(&m));
        assert_eq!(table_id(&m, FIRE_LOAD), "fire_load_0802");
        assert_eq!(table(&m, FIRE_LOAD).unwrap().rows[0][1], "Old");
        // a table with no twin stays itself
        assert_eq!(table_id(&m, ROOM_TYPE_USES), ROOM_TYPE_USES);
        let bed = creabim_core::Room::default();
        let level = Element::new(
            "1.NP",
            ElementKind::Level(creabim_core::Level {
                elevation: 0.0,
                height: 3.0,
            }),
        );
        let r = creabim_core::Room {
            level: level.id,
            ..Default::default()
        };
        Transaction::new("r")
            .insert(level)
            .insert(Element::new("Spálňa", ElementKind::Room(r)))
            .apply(&mut m)
            .unwrap();
        assert_eq!(AutoUses::new(&m).fire_load(&bed, "Spálňa"), "T2");
    }

    /// 5.7.1 b) of STN 73 0802 as it is worded (made-up limits 3,5 / 7,5
    /// / 1,1 in the shape of its table).
    #[test]
    fn no_risk_by_0802_is_read_as_worded() {
        let t = |pv, a| no_risk_0802(pv, a, Some(3.5), Some(7.5), Some(1.1));
        assert!(t(5.0, 1.3));
        assert!(t(3.5, 0.8));
        assert!(!t(7.5, 0.8));
        assert!(t(2.0, 1.2));
        // pv under 3,5 with a up to 1,1 is not named by the article
        assert!(!t(2.0, 1.0));
        assert!(!no_risk_0802(5.0, 1.0, None, Some(7.5), Some(1.1)));
    }

    /// Tables 10 to 12 of STN 73 0802 in their shape (made-up sizes):
    /// read between the rows of a, the group by the storeys, hp and the
    /// ground.
    #[test]
    fn the_greatest_sizes_by_0802_take_their_group() {
        let tables = "#table fire_size_0802\n#columns system\ta\tsingle_l\tsingle_w\tmulti_l\tmulti_w\thigh_l\thigh_w\tunder_l\tunder_w\n\
            N\t0,5\t100\t50\t80\t40\t60\t30\t60\t30\n\
            N\t1,0\t60\t30\t40\t20\t30\t15\t30\t15\n\
            H\t0,5\t30\t20\t20\t10\t20\t10\t-\t-\n";
        let mut m = Model::default();
        let info = creabim_core::ProjectInfo {
            fire_params: fireparams::parse(tables),
            ..Default::default()
        };
        creabim_core::set_project(&m, info).apply(&mut m).unwrap();
        let mut miss = vec![];
        let mut s = |sys, a, single, hp, under| size_0802(&m, sys, a, single, hp, under, &mut miss);
        assert_eq!(s('N', 0.5, true, 0.0, false), Some((100.0, 50.0)));
        assert_eq!(s('N', 0.75, true, 0.0, false), Some((80.0, 40.0)));
        assert_eq!(s('N', 0.3, false, 6.0, false), Some((80.0, 40.0)));
        assert_eq!(s('N', 1.3, false, 6.0, false), Some((40.0, 20.0)));
        assert_eq!(s('N', 1.0, false, 30.0, false), Some((30.0, 15.0)));
        assert_eq!(s('N', 1.0, false, 0.0, true), Some((30.0, 15.0)));
        // no combustible zone under ground
        assert_eq!(s('H', 0.5, false, 0.0, true), None);
        assert!(miss.is_empty());
    }
}
