//! Fire penetrations (požiarne prestupy): where a trade's pipe passes a
//! fire-separating construction, the wall or the ceiling slab between
//! two fire zones, and how its hole is to be sealed.
//!
//! - Decree 94/2004 Z. z. § 40 (3): a penetration through a
//!   fire-separating construction is sealed to the construction's fire
//!   resistance, at most EI 90; (4) and (5): the seal of a hole over
//!   0,04 m² gets a label.
//! - The construction's fire resistance: STN 92 0201-2 table 5 item 1
//!   (fire walls and fire ceilings by the storey) and item 12 (fire
//!   walls of a single-storey building), by the grade of the stricter
//!   of the two zones (5.2.1).
//! - The seal: the first row of the designer's product table (Hilti
//!   Firestop catalogue CZ/SK) that takes the pipe's material, use,
//!   outer diameter, insulation and the construction, whose rating
//!   reaches the minutes and whose tested pipe end configuration covers
//!   the one the pipe's use asks (STN EN 1366-3).
//!
//! - A duct: STN 73 0872:2025 5.2.4 a), a fire damper in the
//!   penetration; its fire resistance by STN 92 0201-2 (73 0872 4.3.6),
//!   a fire closure of an opening, table 5 item 4 (item 13 in a
//!   single-storey building), "EI tt (ve|ho i↔o) S" (STN EN 13501-3).
//!   STN 92 0201-2 5.1.2 lets a duct of at most 0,04 m² pass without a
//!   closure, such ducts 0,5 m apart: used only where the designer's
//!   table `fire_damper` gives `small_area`.
//!
//! Every value is read from the designer's parameter tables; with none,
//! nothing is worked out and the penetration says what is missing.

use creabim_core::fireparams::{self, ParamTable};
use creabim_core::mep::SystemKind;
use creabim_core::{ElementId, ElementKind, Model};

use crate::tradepen::{Crossing, Through};

/// Table 5 items 1, 6a3 and 12: grade, then the least fire resistance
/// of a fire wall or ceiling, minutes ("/D1" kind D1): `under`, `above`,
/// `last`, `between` (buildings), `single` (a single-storey building),
/// `shaft` (an installation shaft's walls).
pub const FIRE_WALL: &str = "fire_wall";
/// Single values: `max_minutes` (§ 40 (3): at most EI 90), `label_area`
/// (§ 40 (4): a label over 0,04 m²).
pub const FIRE_SEAL: &str = "fire_seal";
/// The seal products, in the order they are chosen.
pub const FIRE_SEAL_PRODUCT: &str = "fire_seal_product";
/// Product, outer diameter from, to, name, article number.
pub const FIRE_SEAL_SIZE: &str = "fire_seal_size";
/// Pipe type id, material group.
pub const FIRE_SEAL_PIPE: &str = "fire_seal_pipe";
/// Group, use, the pipe end configuration asked.
pub const FIRE_SEAL_CONFIG: &str = "fire_seal_config";
/// Tested configuration, the ones it covers.
pub const FIRE_SEAL_COVER: &str = "fire_seal_cover";

/// Single values for ducts: `small_area` (STN 92 0201-2 5.1.2: a duct
/// of at most this cross-section, m², passes without a fire closure; 0
/// = not used, every duct takes a damper as STN 73 0872 5.2.4 a) asks),
/// `small_spacing` (5.1.2: such ducts this far apart at least, m),
/// `reach` (how far from the construction's face a damper on the duct
/// still counts as in its penetration, m: the program's tolerance).
pub const FIRE_DAMPER: &str = "fire_damper";

/// The valve kind of a fire damper.
pub const DAMPER_KIND: &str = "klapkaPoz";

/// The tables, in the order the parameter window lists them.
pub const TABLES: [&str; 8] = [
    FIRE_WALL,
    FIRE_SEAL,
    FIRE_SEAL_PRODUCT,
    FIRE_SEAL_SIZE,
    FIRE_SEAL_PIPE,
    FIRE_SEAL_CONFIG,
    FIRE_SEAL_COVER,
    FIRE_DAMPER,
];

/// What a duct's penetration asks.
#[derive(Clone, Debug, PartialEq)]
pub struct Damper {
    /// STN 92 0201-2 table 5 item 4 (13), minutes, and kind D1.
    pub minutes: Option<f64>,
    pub d1: bool,
    /// In a wall ("ve") or a ceiling ("ho").
    pub wall: bool,
    /// A small duct that needs none (5.1.2).
    pub exempt: bool,
    /// The fire damper on the duct at the penetration.
    pub placed: Option<ElementId>,
    /// Where along the duct the penetration is (0 its start, 1 its end).
    pub t: f64,
}

impl Damper {
    /// "EI 45 (ve i↔o) S" (STN EN 13501-3), "/D1" where table 5 asks
    /// kind D1; empty where the minutes are not known.
    pub fn rating(&self) -> String {
        self.minutes.map_or(String::new(), |m| {
            format!(
                "EI {} ({} i↔o) S{}",
                m.round() as i64,
                if self.wall { "ve" } else { "ho" },
                if self.d1 { " – D1" } else { "" }
            )
        })
    }

    /// Whether a damper must still be put in.
    pub fn wanted(&self) -> bool {
        !self.exempt && self.placed.is_none()
    }
}

/// The seal chosen for a penetration.
#[derive(Clone, Debug, PartialEq)]
pub struct Seal {
    pub product: String,
    pub eta: String,
    /// Its rating: "EI 120 U/U".
    pub rating: String,
    /// The size to order and its article number, where the table gives
    /// one.
    pub size: String,
    pub article: String,
    pub note: String,
}

/// A pipe through a fire-separating construction.
#[derive(Clone, Debug)]
pub struct FirePen {
    /// Its mark: "PP1", "PP2"…, storey by storey from the lowest.
    pub mark: String,
    pub crossing: Crossing,
    /// The zones on its two sides.
    pub zones: [String; 2],
    /// The level whose storey row of table 5 counts.
    pub level: ElementId,
    /// The stricter zone's grade.
    pub grade: Option<u32>,
    /// What table 5 asks of the construction, minutes, and of the seal
    /// (at most the decree's EI 90).
    pub construction: Option<f64>,
    pub minutes: Option<f64>,
    /// The hole's area, m², and whether its seal needs a label.
    pub area: f64,
    pub label: bool,
    /// The pipe's material group and use, and the end configuration its
    /// use asks.
    pub group: String,
    pub usage: &'static str,
    pub config: String,
    /// The seal, where a product fits.
    pub seal: Option<Seal>,
    /// A duct: through a fire-separating construction it takes a fire
    /// damper (STN 73 0872), which no table here chooses.
    pub duct: bool,
    /// The duct's damper.
    pub damper: Option<Damper>,
    /// What could not be worked out.
    pub missing: Vec<String>,
}

impl FirePen {
    /// "EI 45" asked of the seal, a duct's damper rating; empty where
    /// it is not known.
    pub fn required(&self) -> String {
        if let Some(d) = &self.damper {
            return d.rating();
        }
        self.minutes
            .map_or(String::new(), |m| format!("EI {}", m.round() as i64))
    }
}

fn table<'a>(model: &'a Model, id: &str) -> Option<&'a ParamTable> {
    crate::firerisk::table(model, id)
}

/// The use the product table names a pipe's system by.
pub fn usage(kind: SystemKind) -> &'static str {
    match kind {
        SystemKind::Sanitary => "odpad",
        SystemKind::Storm => "dazd",
        SystemKind::ColdWater
        | SystemKind::HotWater
        | SystemKind::Circulation
        | SystemKind::FireWater => "voda",
        SystemKind::HeatingSupply | SystemKind::HeatingReturn => "kurenie",
        SystemKind::CoolingSupply | SystemKind::CoolingReturn | SystemKind::Refrigerant => {
            "chladenie"
        }
        SystemKind::Gas => "plyn",
        SystemKind::MedGas => "medplyn",
        SystemKind::Flue => "dym",
        SystemKind::AirSupply | SystemKind::AirExhaust => "vzt",
        SystemKind::Other => "",
    }
}

/// Does a cell listing values ("odpad;dazd", "*") take `v`?
fn takes(cell: &str, v: &str) -> bool {
    let cell = cell.trim();
    cell == "*" || cell.split(';').any(|c| c.trim() == v)
}

/// The construction a pipe passes, as the product table tells them
/// apart, its thickness, mm, and the least density of its load-bearing
/// layers, kg/m³ (0 where none is given).
fn construction(model: &Model, c: &Crossing) -> (&'static str, f64, f64) {
    let density = |id: Option<ElementId>| -> Option<(f64, bool)> {
        let e = model.get(id?)?;
        let ElementKind::Material(m) = &e.kind else {
            return None;
        };
        let text = format!("{} {} {}", e.name, m.category, m.description).to_lowercase();
        let flex = m.category.eq_ignore_ascii_case("gypsum")
            || [
                "sádrokart",
                "sadrokart",
                "sdk",
                "plasterboard",
                "drywall",
                "stud",
            ]
            .iter()
            .any(|k| text.contains(k));
        Some((m.density.unwrap_or(0.0), flex))
    };
    match model.get(c.host).map(|e| &e.kind) {
        Some(ElementKind::Wall(w)) => {
            let mut layers: Vec<(f64, bool)> = vec![];
            if let Some(ElementKind::Assembly(a)) =
                w.assembly.and_then(|a| model.get(a)).map(|e| &e.kind)
            {
                for l in &a.layers {
                    if l.function == creabim_core::assembly::LayerFunction::Structure {
                        layers.extend(density(l.material));
                    }
                }
            }
            if layers.is_empty() {
                layers.extend(density(w.material));
            }
            let flex = layers.iter().any(|l| l.1);
            let rho = layers
                .iter()
                .map(|l| l.0)
                .filter(|d| *d > 0.0)
                .reduce(f64::min)
                .unwrap_or(0.0);
            (
                if flex { "wall_flex" } else { "wall_rigid" },
                w.thickness * 1000.0,
                rho,
            )
        }
        Some(ElementKind::Slab(s)) => (
            "slab",
            s.thickness * 1000.0,
            density(s.material).map_or(0.0, |d| d.0),
        ),
        _ => ("", 0.0, 0.0),
    }
}

/// The level right under `level`.
fn level_below(model: &Model, level: ElementId) -> Option<ElementId> {
    let sorted = creabim_core::levels::sorted(model);
    let i = sorted.iter().position(|l| l.0 == level)?;
    i.checked_sub(1).map(|j| sorted[j].0)
}

/// Table 5 item 1 (or 12) for a construction on `level`, wall or not.
fn construction_need(
    model: &Model,
    level: ElementId,
    grade: u32,
    wall: bool,
) -> Result<f64, String> {
    let cell = construction_cell(model, level, grade, wall)?;
    cell.split('/')
        .next()
        .and_then(fireparams::number)
        .ok_or_else(|| format!("{FIRE_WALL}: {cell}"))
}

/// What table 5 item 1 (or 12) asks of a fire wall on `level` between
/// zones of `grade`: its minutes and whether it must be of kind D1 (the
/// cell's "/D1"); none where the tables or figures are missing.
pub fn fire_wall_need(model: &Model, level: ElementId, grade: u32) -> Option<(f64, bool)> {
    let cell = construction_cell(model, level, grade, true).ok()?;
    let minutes = fireparams::number(cell.split('/').next()?)?;
    Some((minutes, cell.to_uppercase().contains("D1")))
}

/// What table 5 item 1 (or 12) asks of a fire wall (`wall`) or fire
/// ceiling on `level` for `grade`, as its cell writes it ("30",
/// "45/D1"); none where it asks nothing or a figure is missing.
pub fn fire_construction(
    model: &Model,
    level: ElementId,
    grade: u32,
    wall: bool,
) -> Option<String> {
    construction_cell(model, level, grade, wall).ok()
}

/// The cell of table 5 item 1 (or 12) for a construction on `level`.
fn construction_cell(
    model: &Model,
    level: ElementId,
    grade: u32,
    wall: bool,
) -> Result<String, String> {
    let t = table(model, FIRE_WALL).ok_or_else(|| FIRE_WALL.to_string())?;
    let fh = crate::firezones::fire_height(model).ok_or_else(|| "fire height".to_string())?;
    let column = if fh.above <= 1 && fh.below == 0 {
        if !wall {
            // STN 73 0802 7.1.1: a single-storey building by the last
            // storey above ground
            if crate::firerisk::by_0802(model) {
                "last"
            } else {
                // items 12 to 14 name no fire ceiling
                return Err("fire ceiling of a single-storey building".into());
            }
        } else {
            "single"
        }
    } else {
        let elev = |id: ElementId| model.level(id).map(|l| l.elevation);
        match (elev(level), elev(fh.first)) {
            (Some(here), Some(first)) if here < first - 1e-6 => "under",
            _ if level == fh.last => "last",
            _ => "above",
        }
    };
    let i = t
        .column(column)
        .ok_or_else(|| format!("{FIRE_WALL}: {column}"))?;
    t.rows
        .iter()
        .find(|r| {
            r.first()
                .and_then(|s| fireparams::number(s))
                .is_some_and(|g| g.round() as u32 == grade)
        })
        .and_then(|r| r.get(i))
        .map(|c| c.trim().to_string())
        .filter(|c| !c.is_empty())
        .ok_or_else(|| format!("{FIRE_WALL}: {column}"))
}

/// Does a seal tested with `tested` cover the configuration `asked`?
fn covers(model: &Model, tested: &str, asked: &str) -> bool {
    let norm = |s: &str| s.replace(' ', "").to_uppercase();
    let (tested, asked) = (norm(tested), norm(asked));
    if asked.is_empty() || tested == asked {
        return true;
    }
    table(model, FIRE_SEAL_COVER).is_some_and(|t| {
        t.rows.iter().any(|r| {
            r.first().is_some_and(|c| norm(c) == tested)
                && r.get(1)
                    .is_some_and(|c| c.split(';').any(|v| norm(v) == asked))
        })
    })
}

/// The size of `product` for a pipe of outer diameter `d`, mm, and its
/// article number.
fn size_of(model: &Model, product: &str, d: f64) -> (String, String) {
    let Some(t) = table(model, FIRE_SEAL_SIZE) else {
        return (String::new(), String::new());
    };
    let col = |r: &Vec<String>, c: &str| {
        t.column(c)
            .and_then(|i| r.get(i))
            .map_or(String::new(), |v| v.trim().to_string())
    };
    t.rows
        .iter()
        .filter(|r| col(r, "product") == product)
        .find(|r| {
            let n = |c: &str| fireparams::number(&col(r, c));
            n("d_from").is_some_and(|a| d >= a - 0.5) && n("d_to").is_some_and(|b| d <= b + 0.5)
        })
        .map_or((String::new(), String::new()), |r| {
            (col(r, "name"), col(r, "article"))
        })
}

/// The pipe's material group by its type.
fn group_of(model: &Model, pipe_type: &str) -> String {
    table(model, FIRE_SEAL_PIPE)
        .and_then(|t| t.row(pipe_type))
        .and_then(|r| r.get(1))
        .map_or(String::new(), |g| g.trim().to_string())
}

/// The end configuration a pipe of `group` used for `usage` asks.
fn config_of(model: &Model, group: &str, usage: &str) -> String {
    table(model, FIRE_SEAL_CONFIG)
        .and_then(|t| {
            t.rows.iter().find(|r| {
                r.first().is_some_and(|g| g.trim() == group)
                    && r.get(1).is_some_and(|u| takes(u, usage))
            })
        })
        .and_then(|r| r.get(2))
        .map_or(String::new(), |c| c.trim().to_string())
}

/// The insulation the product table names: none, or combustible (the
/// program keeps no insulation material; a pipe's insulation is taken
/// as elastomer or PE foam).
fn insulation_kind(ins_mm: f64) -> &'static str {
    if ins_mm > 0.0 {
        "comb"
    } else {
        "none"
    }
}

struct Pick<'a> {
    group: &'a str,
    usage: &'a str,
    d: f64,
    ins: f64,
    construction: &'a str,
    thick: f64,
    rho: f64,
    minutes: f64,
    config: &'a str,
}

/// The first product row that takes the pipe; with `strict` false the
/// rating and the configuration are not checked (the nearest product,
/// to say why it does not do).
fn pick(model: &Model, p: &Pick, strict: bool) -> Option<Seal> {
    let t = table(model, FIRE_SEAL_PRODUCT)?;
    let col = |r: &Vec<String>, c: &str| {
        t.column(c)
            .and_then(|i| r.get(i))
            .map_or(String::new(), |v| v.trim().to_string())
    };
    let num = |r: &Vec<String>, c: &str| fireparams::number(&col(r, c)).unwrap_or(0.0);
    let kind = insulation_kind(p.ins);
    let row = t.rows.iter().find(|r| {
        let ins_ok = match col(r, "ins").as_str() {
            "none" => kind == "none",
            "comb" => {
                kind == "comb"
                    && p.ins >= num(r, "ins_from") - 1e-6
                    && (num(r, "ins_to") <= 0.0 || p.ins <= num(r, "ins_to") + 1e-6)
            }
            "any" | "*" => true,
            _ => false,
        };
        takes(&col(r, "group"), p.group)
            && takes(&col(r, "use"), p.usage)
            && p.d >= num(r, "d_from") - 0.5
            && p.d <= num(r, "d_to") + 0.5
            && ins_ok
            && col(r, "construction") == p.construction
            && p.thick >= num(r, "t_min") - 1e-6
            && (num(r, "rho_min") <= 0.0 || p.rho <= 0.0 || p.rho >= num(r, "rho_min") - 1e-6)
            && (!strict
                || (num(r, "ei") >= p.minutes - 1e-6 && covers(model, &col(r, "config"), p.config)))
    })?;
    let product = col(row, "product");
    let (size, article) = size_of(model, &product, p.d);
    Some(Seal {
        rating: format!("EI {} {}", col(row, "ei"), col(row, "config")),
        eta: col(row, "eta"),
        size,
        article,
        note: col(row, "note"),
        product,
    })
}

/// A duct's cross-section, m² (its own, not its hole's).
fn duct_area(p: &creabim_core::mep::Pipe) -> f64 {
    let w = p.nominal_mm / 1000.0;
    match p.height_mm {
        Some(h) => w * h / 1000.0,
        None => std::f64::consts::PI * w * w / 4.0,
    }
}

/// What the penetration of duct `p` asks: a damper by table 5 item 4
/// (13), or none for a small duct; and whether one is on the duct there.
#[allow(clippy::too_many_arguments)]
fn damper_of(
    model: &Model,
    p: &creabim_core::mep::Pipe,
    c: &Crossing,
    level: ElementId,
    wall: bool,
    grade: Option<u32>,
    thick: f64,
    missing: &mut Vec<String>,
) -> Damper {
    let single = |key: &str| {
        table(model, FIRE_DAMPER).and_then(|t| fireparams::number(t.cell(key, "value")))
    };
    let z0 = model.level(p.level).map_or(0.0, |l| l.elevation);
    let a = p.start + glam::DVec3::Z * z0;
    let ab = p.end - p.start;
    let len = ab.length();
    let t = if len > 1e-9 {
        ((c.at - a).dot(ab) / (len * len)).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let reach = thick / 2.0 + single("reach").unwrap_or(0.0);
    let placed = model.iter().find_map(|e| match &e.kind {
        ElementKind::Valve(v)
            if v.pipe == c.pipe
                && v.kind == DAMPER_KIND
                && (v.t - t).abs() * len <= reach + 1e-6 =>
        {
            Some(e.id)
        }
        _ => None,
    });
    let exempt = single("small_area").is_some_and(|s| s > 0.0 && duct_area(p) <= s + 1e-9);
    let single_storey =
        crate::firezones::fire_height(model).is_some_and(|f| f.above <= 1 && f.below == 0);
    let need = if !wall && single_storey {
        // items 12 to 14 name no fire ceiling
        missing.push("fire ceiling of a single-storey building".into());
        None
    } else {
        let n = crate::fireexposure::border_need(model, level, [grade, None]);
        if n.is_none() && grade.is_some() {
            missing.push(crate::fireexposure::FIRE_CLOSURE.into());
        }
        n
    };
    if !exempt && placed.is_none() {
        missing.insert(0, "fire damper".into());
    }
    Damper {
        minutes: need.as_ref().map(|n| n.minutes),
        d1: need.is_some_and(|n| n.d1),
        wall,
        exempt,
        placed,
        t,
    }
}

/// STN 92 0201-2 5.1.2: small ducts passing without a closure stand
/// `small_spacing` apart at least; closer ones are told.
fn small_spacing(model: &Model, pens: &mut [FirePen]) {
    let Some(gap) = table(model, FIRE_DAMPER)
        .and_then(|t| fireparams::number(t.cell("small_spacing", "value")))
        .filter(|g| *g > 0.0)
    else {
        return;
    };
    let small: Vec<(usize, ElementId, glam::DVec3, f64)> = pens
        .iter()
        .enumerate()
        .filter(|(_, f)| f.damper.as_ref().is_some_and(|d| d.exempt))
        .map(|(i, f)| {
            let c = &f.crossing;
            (i, c.host, c.at, c.size[0].max(c.size[1]) / 2.0)
        })
        .collect();
    for (k, a) in small.iter().enumerate() {
        for b in &small[k + 1..] {
            // edge to edge
            if a.1 == b.1 && (a.2 - b.2).length() - a.3 - b.3 < gap - 1e-6 {
                for i in [a.0, b.0] {
                    let m = format!("5.1.2: < {} m", gap);
                    if !pens[i].missing.contains(&m) {
                        pens[i].missing.push(m);
                    }
                }
            }
        }
    }
}

/// Every penetration of a pipe through a construction between two fire
/// zones, whatever its size.
pub fn penetrations(model: &Model) -> Vec<FirePen> {
    let risks = crate::firerisk::zones(model);
    let seal = table(model, FIRE_SEAL);
    let single = |key: &str| seal.and_then(|t| fireparams::number(t.cell(key, "value")));
    let mut out = vec![];
    for c in crate::tradepen::all_crossings(model) {
        let (zones, level, wall) = match (c.through, model.get(c.host).map(|e| &e.kind)) {
            (Through::Wall, Some(ElementKind::Wall(w))) => {
                let n = glam::DVec2::new(-c.dir.y, c.dir.x) * (w.thickness / 2.0 + 0.15);
                let q = c.at.truncate();
                (
                    [
                        crate::firezones::zone_at(model, w.level, q + n),
                        crate::firezones::zone_at(model, w.level, q - n),
                    ],
                    w.level,
                    true,
                )
            }
            (Through::Slab, Some(ElementKind::Slab(s))) => {
                let q = c.at.truncate();
                let Some(below) = level_below(model, s.level) else {
                    continue;
                };
                (
                    [
                        crate::firezones::zone_at(model, below, q),
                        crate::firezones::zone_at(model, s.level, q),
                    ],
                    below,
                    false,
                )
            }
            _ => continue,
        };
        // a fire-separating construction: a zone on each side, two zones
        if zones[0].is_empty() || zones[1].is_empty() || zones[0] == zones[1] {
            continue;
        }
        let Some(ElementKind::Pipe(p)) = model.get(c.pipe).map(|e| &e.kind) else {
            continue;
        };
        let mut missing: Vec<String> = vec![];
        let grade = [&zones[0], &zones[1]]
            .into_iter()
            .map(|z| crate::fireexposure::zone_grade(model, &risks, z))
            .collect::<Option<Vec<u32>>>()
            .and_then(|g| g.into_iter().max());
        if grade.is_none() {
            missing.push("SPB".into());
        }
        let need = grade.map(|g| construction_need(model, level, g, wall));
        let construction_min = match need {
            Some(Ok(m)) => Some(m),
            Some(Err(e)) => {
                missing.push(e);
                None
            }
            None => None,
        };
        let cap = single("max_minutes");
        if cap.is_none() {
            missing.push(format!("{FIRE_SEAL}: max_minutes"));
        }
        let minutes = construction_min.map(|m| cap.map_or(m, |c| m.min(c)));
        let area = if c.round {
            std::f64::consts::PI * c.size[0] * c.size[0] / 4.0
        } else {
            c.size[0] * c.size[1]
        };
        let label = single("label_area").is_some_and(|a| area > a + 1e-9);
        let duct = p.kind().is_air();
        let usage = usage(p.kind());
        let group = group_of(model, &p.pipe_type);
        let config = config_of(model, &group, usage);
        let seal = if duct || group.is_empty() {
            None
        } else {
            let (kind, thick, rho) = construction(model, &c);
            let d = crate::tradepen::pipe_dimension_mm(p);
            let pk = Pick {
                group: &group,
                usage,
                d,
                ins: p.insulation(),
                construction: kind,
                thick,
                rho,
                minutes: minutes.unwrap_or(0.0),
                config: &config,
            };
            match pick(model, &pk, true) {
                Some(s) => Some(s),
                None => {
                    if let Some(near) = pick(model, &pk, false) {
                        missing.push(format!("{} {}", near.product, near.rating));
                    } else {
                        missing.push(format!("{FIRE_SEAL_PRODUCT}: {group}"));
                    }
                    None
                }
            }
        };
        if !duct && group.is_empty() {
            missing.push(format!("{FIRE_SEAL_PIPE}: {}", p.pipe_type));
        }
        let damper = duct.then(|| {
            let (_, thick, _) = construction(model, &c);
            damper_of(
                model,
                p,
                &c,
                level,
                wall,
                grade,
                thick / 1000.0,
                &mut missing,
            )
        });
        out.push(FirePen {
            mark: String::new(),
            crossing: c,
            zones,
            level,
            grade,
            construction: construction_min,
            minutes,
            area,
            label,
            group,
            usage,
            config,
            seal,
            duct,
            damper,
            missing,
        });
    }
    small_spacing(model, &mut out);
    let elev = |id: ElementId| model.level(id).map_or(0.0, |l| l.elevation);
    out.sort_by(|a, b| {
        elev(a.level)
            .total_cmp(&elev(b.level))
            .then(a.crossing.at.y.total_cmp(&b.crossing.at.y).reverse())
            .then(a.crossing.at.x.total_cmp(&b.crossing.at.x))
    });
    for (i, f) in out.iter_mut().enumerate() {
        f.mark = format!("PP{}", i + 1);
    }
    out
}

/// The fire penetrations in a fire drawing's plan of `level`, at the
/// paper size of a drawing of `mm` metres per paper millimetre: a red
/// ring round each hole and its mark with the seal's rating ("PP3 EI 30");
/// one through the ceiling over the storey marked "(strop)".
pub fn plan_items(model: &Model, level: ElementId, mm: f64) -> Vec<crate::plan::PlanItem> {
    use crate::plan::PlanItem;
    let red = crate::firezones::DANGER;
    let mut out = vec![];
    // where labels already stand: one close by goes a line lower
    let mut taken: Vec<glam::DVec2> = vec![];
    for f in penetrations(model) {
        if f.level != level {
            continue;
        }
        let c = &f.crossing;
        let at = c.at.truncate();
        let r = (c.size[0].max(c.size[1]) / 2.0).max(1.5 * mm);
        let ring: Vec<glam::DVec2> = (0..=24)
            .map(|i| {
                let a = i as f64 / 24.0 * std::f64::consts::TAU;
                at + glam::DVec2::new(a.cos(), a.sin()) * r
            })
            .collect();
        out.push(PlanItem::Curve {
            id: c.host,
            points: ring,
            rgb: red,
            dashed: c.through == Through::Slab,
            width: 0.0,
        });
        let mut text = format!("{} {}", f.mark, f.required());
        if c.through == Through::Slab {
            text.push_str(" (strop)");
        }
        // a duct: its fire damper (PK) or, for a small one, none
        match &f.damper {
            Some(d) if d.exempt => text.push_str(" bez PK (5.1.2)"),
            Some(d) if d.placed.is_none() => text.push_str(" – chýba PK"),
            Some(_) => {
                text = format!("{} PK {}", f.mark, f.required())
                    + if c.through == Through::Slab {
                        " (strop)"
                    } else {
                        ""
                    }
            }
            None => {}
        }
        let mut place = at + glam::DVec2::new(r + 1.0 * mm, r + 1.0 * mm);
        while taken
            .iter()
            .any(|t| (t.y - place.y).abs() < 2.8 * mm && (t.x - place.x).abs() < 25.0 * mm)
        {
            place.y -= 2.8 * mm;
        }
        taken.push(place);
        out.push(PlanItem::Text {
            id: c.host,
            at: place,
            text: text.trim().to_string(),
            size: 2.0,
            align: crate::paper::Anchor::Start,
            mm,
            rgb: Some(red),
            bold: false,
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn damper_rating_and_duct_area() {
        let d = Damper {
            minutes: Some(45.0),
            d1: true,
            wall: true,
            exempt: false,
            placed: None,
            t: 0.5,
        };
        assert_eq!(d.rating(), "EI 45 (ve i↔o) S – D1");
        assert!(d.wanted());
        let slab = Damper {
            wall: false,
            d1: false,
            ..d.clone()
        };
        assert_eq!(slab.rating(), "EI 45 (ho i↔o) S");
        let none = Damper { minutes: None, ..d };
        assert_eq!(none.rating(), "");
        let mut p = creabim_core::mep::Pipe {
            level: ElementId::new(),
            system: "VZP".into(),
            start: glam::DVec3::ZERO,
            end: glam::DVec3::X,
            pipe_type: "VZK".into(),
            nominal_mm: 400.0,
            outer_mm: 400.0,
            inner_mm: 400.0,
            height_mm: Some(200.0),
            insulation_mm: 0.0,
            insulation_set: true,
            mark: None,
            marks: vec![],
            turn45: None,
            fits: vec![],
        };
        assert!((duct_area(&p) - 0.08).abs() < 1e-9);
        p.height_mm = None;
        p.nominal_mm = 200.0;
        // Ø200: 0,0314 m², within STN 92 0201-2 5.1.2's 0,04 m²
        assert!((duct_area(&p) - 0.031_415_926).abs() < 1e-6);
    }
}
