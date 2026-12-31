//! The fire resistance of a masonry wall by the tables of STN EN 1996-1-2
//! annex B in their Slovak wording (corrigendum STN EN 1996-1-2/AC,
//! tables N.B.1 to N.B.5), which the national annex STN EN 1996-1-2/NA
//! NA.2.8 makes the values for Slovakia (George 2026-12-12: "obhájiteľný
//! výpočet pred požiarnikmi"). Decree 94/2004 Z. z. § 8(1)b) lets a fire
//! resistance be worked out by a technical norm instead of a test.
//!
//! - The thickness is the masonry's alone, without its finishes (B(3)).
//! - A load-bearing wall takes the separating load-bearing table (N.B.x.2,
//!   REI), a non-load-bearing one the separating table (N.B.x.1, EI); a
//!   load-bearing wall always its row α ≤ 1,0, which holds for the full
//!   design load (4.5(3)) and so asks nothing of EN 1996-1-1.
//! - The bracketed row (with a finish) only where both faces carry at
//!   least 10 mm of a suitable finish by 4.2(1) (gypsum, LW or T
//!   plaster) or a non-combustible insulation of a thermal insulation
//!   system (mineral wool, foam glass) by 4.3(4); combustible insulation
//!   (EPS) adds nothing (4.3(4)).
//! - "a/b" in a cell is a range: the upper value is taken, the lower only
//!   where the notes 1 and 2 of NA.2.8 allow it (George 2026-12-12): for
//!   15 and 20 minutes from the 30-minute field, for 45 minutes from the
//!   60-minute field of N.B.4.5, N.B.5.1 and N.B.5.2.
//! - Where several rows take the unit, the lowest result counts.
//! - Two load-bearing layers (a cavity wall, 4.1 and N.B.x.6) are not
//!   worked out yet.
//!
//! The tables are the designer's private parameter file (table
//! [`MASONRY_FIRE`]); the program carries none of their values.

use crate::assembly::{Assembly, LayerFunction};
use crate::fireparams::{self, ParamTable};
use crate::{ElementKind, Model};
use serde::{Deserialize, Serialize};

/// The tables N.B.1 to N.B.5, one row a table row: key, tab, row, kind,
/// group, mortar, fb, rho, ct, alpha, finish, thick, note, then the least
/// thickness tF, mm, for t30 t45 t60 t90 t120 t180 t240.
pub const MASONRY_FIRE: &str = "masonry_fire";

/// The table columns' minutes.
pub const TIMES: [u32; 7] = [30, 45, 60, 90, 120, 180, 240];

/// What a masonry unit is made of: the part of EN 771 and the section of
/// annex B.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum UnitKind {
    /// Clay (EN 771-1), N.B.1.
    #[default]
    Clay,
    /// Calcium silicate (EN 771-2), N.B.2.
    CalciumSilicate,
    /// Dense aggregate concrete (EN 771-3), N.B.3.
    DenseAggregate,
    /// Lightweight aggregate concrete (EN 771-3), N.B.3.
    LightweightAggregate,
    /// Autoclaved aerated concrete (EN 771-4), N.B.4.
    Aac,
    /// Manufactured stone (EN 771-5), N.B.5.
    Manufactured,
}

impl UnitKind {
    pub const ALL: [UnitKind; 6] = [
        UnitKind::Clay,
        UnitKind::CalciumSilicate,
        UnitKind::DenseAggregate,
        UnitKind::LightweightAggregate,
        UnitKind::Aac,
        UnitKind::Manufactured,
    ];

    /// Its code in the table's `kind` column.
    pub fn code(self) -> &'static str {
        match self {
            UnitKind::Clay => "palene",
            UnitKind::CalciumSilicate => "vapenopieskove",
            UnitKind::DenseAggregate => "betonove-hutne",
            UnitKind::LightweightAggregate => "betonove-porovite",
            UnitKind::Aac => "porobeton",
            UnitKind::Manufactured => "umely-kamen",
        }
    }

    /// Its section of annex B.
    pub fn section(self) -> &'static str {
        match self {
            UnitKind::Clay => "N.B.1",
            UnitKind::CalciumSilicate => "N.B.2",
            UnitKind::DenseAggregate | UnitKind::LightweightAggregate => "N.B.3",
            UnitKind::Aac => "N.B.4",
            UnitKind::Manufactured => "N.B.5",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            UnitKind::Clay => "Clay (EN 771-1)",
            UnitKind::CalciumSilicate => "Calcium silicate (EN 771-2)",
            UnitKind::DenseAggregate => "Dense aggregate concrete (EN 771-3)",
            UnitKind::LightweightAggregate => "Lightweight aggregate concrete (EN 771-3)",
            UnitKind::Aac => "Autoclaved aerated concrete (EN 771-4)",
            UnitKind::Manufactured => "Manufactured stone (EN 771-5)",
        }
    }

    /// In Slovak, for the protocol.
    pub fn slovak(self) -> &'static str {
        match self {
            UnitKind::Clay => "pálené murovacie prvky (EN 771-1)",
            UnitKind::CalciumSilicate => "vápenno-pieskové murovacie prvky (EN 771-2)",
            UnitKind::DenseAggregate => "betónové murovacie prvky z hutného kameniva (EN 771-3)",
            UnitKind::LightweightAggregate => {
                "betónové murovacie prvky z pórovitého kameniva (EN 771-3)"
            }
            UnitKind::Aac => "pórobetónové murovacie prvky (EN 771-4)",
            UnitKind::Manufactured => "murovacie prvky z umelého kameňa (EN 771-5)",
        }
    }
}

/// The mortar the units are laid in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Mortar {
    /// General purpose mortar (obyčajná).
    #[default]
    General,
    /// Thin layer mortar (na tenké škáry), glue.
    ThinLayer,
    /// Lightweight mortar (ľahká).
    Lightweight,
}

impl Mortar {
    pub const ALL: [Mortar; 3] = [Mortar::General, Mortar::ThinLayer, Mortar::Lightweight];

    /// Its letter in the table's `mortar` column.
    pub fn code(self) -> &'static str {
        match self {
            Mortar::General => "G",
            Mortar::ThinLayer => "T",
            Mortar::Lightweight => "L",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Mortar::General => "General purpose mortar",
            Mortar::ThinLayer => "Thin layer mortar",
            Mortar::Lightweight => "Lightweight mortar",
        }
    }

    pub fn slovak(self) -> &'static str {
        match self {
            Mortar::General => "obyčajná malta",
            Mortar::ThinLayer => "malta na tenké škáry",
            Mortar::Lightweight => "ľahká malta",
        }
    }
}

/// The groups of masonry units (EN 1996-1-1 3.1.1) the tables name.
pub const GROUPS: [&str; 5] = ["1S", "1", "2", "3", "4"];

/// A masonry unit's data for the tables, as its maker's declaration of
/// performance gives them.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct MasonryUnit {
    pub kind: UnitKind,
    /// Its group: "1S", "1", "2", "3" or "4".
    #[serde(default)]
    pub group: String,
    /// Its holes filled with mortar or concrete (the tables' rows for
    /// walls with filled units).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub filled: bool,
    /// Normalised compressive strength fb, N/mm².
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fb: Option<f64>,
    #[serde(default)]
    pub mortar: Mortar,
    /// The combined thickness of its webs and shells, % of its width
    /// (the tables' ct, groups 2 and 3); none when not declared.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ct: Option<f64>,
    /// Where the data are from: the maker's declaration of performance.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub source: String,
}

/// One table row the unit falls in, and what it gives.
#[derive(Clone, Debug, PartialEq)]
pub struct RowResult {
    /// "N.B.4.2", "1.1.2".
    pub tab: String,
    pub row: String,
    /// The minutes the wall's thickness reaches; none where it reaches
    /// no time of the row.
    pub minutes: Option<u32>,
    /// How: "240 min: tF = 150/300, hrúbka 300 mm ≥ 300 mm".
    pub how: String,
    /// The row's remark in the file (a misprint, a condition).
    pub note: String,
}

/// The fire resistance of a masonry wall build-up by annex B.
#[derive(Clone, Debug, PartialEq)]
pub struct Assessment {
    pub bearing: bool,
    /// "REI" or "EI".
    pub class: &'static str,
    /// "N.B.4.2".
    pub table: String,
    /// The masonry layer's material.
    pub unit_name: String,
    pub unit: Option<MasonryUnit>,
    pub density: Option<f64>,
    /// The masonry's thickness, mm.
    pub thickness: f64,
    /// Each face (outside, inside): what counts as its suitable finish;
    /// none where nothing does.
    pub faces: [Option<String>; 2],
    pub rows: Vec<RowResult>,
    /// The result: the lowest of the rows; none where it cannot be
    /// worked out.
    pub minutes: Option<u32>,
    /// Why it cannot be worked out, in Slovak.
    pub problems: Vec<String>,
    /// The protocol's remarks, in Slovak.
    pub notes: Vec<String>,
}

impl Assessment {
    /// Whether the bracketed row (with a finish) is used.
    pub fn finished(&self) -> bool {
        self.faces.iter().all(|f| f.is_some())
    }

    /// "REI 120", none without a result.
    pub fn rating(&self) -> Option<String> {
        Some(format!("{} {}", self.class, self.minutes?))
    }
}

/// The table of the project, else the application's.
pub fn table(model: &Model) -> Option<&ParamTable> {
    let own = model
        .project_info()
        .map(|p| p.1.fire_params.as_slice())
        .unwrap_or(&[]);
    fireparams::find(own, MASONRY_FIRE)
}

/// Whether a range of the table ("2..4", "4<..8", "16..<25", "25..",
/// empty for any) takes `v`: none where it asks a value not given.
fn in_range(spec: &str, v: Option<f64>) -> Option<bool> {
    let spec = spec.trim();
    if spec.is_empty() {
        return Some(true);
    }
    let v = v?;
    let (lo, hi) = spec.split_once("..").unwrap_or((spec, spec));
    let (lo_open, lo) = match lo.strip_suffix('<') {
        Some(l) => (true, l),
        None => (false, lo),
    };
    let (hi_open, hi) = match hi.strip_prefix('<') {
        Some(h) => (true, h),
        None => (false, hi),
    };
    let n = |s: &str| fireparams::number(s.trim());
    let ok_lo = match n(lo) {
        Some(l) if lo_open => v > l + 1e-9,
        Some(l) => v >= l - 1e-9,
        None => true,
    };
    let ok_hi = match n(hi) {
        Some(h) if hi_open => v < h - 1e-9,
        Some(h) => v <= h + 1e-9,
        None => true,
    };
    Some(ok_lo && ok_hi)
}

/// A cell's least thickness as (lower, upper), mm: "90/115" (90, 115),
/// "(170)" (170, 170); none for "nvg", an empty cell or a misprint (the
/// lower over the upper, "100/10").
pub fn cell(text: &str) -> Option<(f64, f64)> {
    let t = text.trim().trim_start_matches('(').trim_end_matches(')');
    let n = |s: &str| fireparams::number(s.trim());
    let (a, b) = match t.split_once('/') {
        Some((a, b)) => (n(a)?, n(b)?),
        None => {
            let v = n(t)?;
            (v, v)
        }
    };
    (a <= b).then_some((a, b))
}

/// What a row gives a wall `t` mm thick: the most minutes reached and
/// how; the notes 1 and 2 of NA.2.8 for 15/20 and 45 minutes.
fn row_minutes(tab: &str, cells: &[&str], t: f64) -> (Option<u32>, String) {
    let reach = |need: f64| t + 1e-6 >= need;
    let mut best: Option<(u32, String)> = None;
    for (i, m) in TIMES.iter().enumerate() {
        let Some((_, hi)) = cells.get(i).and_then(|c| cell(c)) else {
            continue;
        };
        if reach(hi) {
            best = Some((
                *m,
                format!(
                    "{m} min: tF = {}, hrúbka {} mm ≥ {} mm",
                    cells[i].trim(),
                    t.round(),
                    hi.round()
                ),
            ));
        }
    }
    // note 2: 45 minutes from the 60-minute field's lower value where the
    // table has no 45-minute column
    let note2 = matches!(tab, "N.B.4.5" | "N.B.5.1" | "N.B.5.2");
    if note2 && best.as_ref().is_none_or(|b| b.0 < 45) {
        if let Some((lo, _)) = cells.get(2).and_then(|c| cell(c)) {
            if reach(lo) {
                best = Some((
                    45,
                    format!(
                        "45 min podľa NA.2.8 pozn. 2: pole 60 min tF = {}, nižšia hodnota, hrúbka {} mm ≥ {} mm",
                        cells[2].trim(),
                        t.round(),
                        lo.round()
                    ),
                ));
            }
        }
    }
    // note 1: 15 and 20 minutes from the 30-minute field's lower value
    if best.is_none() {
        if let Some((lo, _)) = cells.first().and_then(|c| cell(c)) {
            if reach(lo) {
                best = Some((
                    20,
                    format!(
                        "15 a 20 min podľa NA.2.8 pozn. 1: pole 30 min tF = {}, nižšia hodnota, hrúbka {} mm ≥ {} mm",
                        cells[0].trim(),
                        t.round(),
                        lo.round()
                    ),
                ));
            }
        }
    }
    match best {
        Some((m, how)) => (Some(m), how),
        None => {
            let least = cells
                .iter()
                .filter_map(|c| cell(c))
                .map(|(lo, _)| lo)
                .fold(f64::INFINITY, f64::min);
            let how = if least.is_finite() {
                format!(
                    "hrúbka {} mm nedosahuje ani najmenšiu hodnotu riadku ({} mm)",
                    t.round(),
                    least.round()
                )
            } else {
                "riadok neuvádza hodnoty (nvg)".to_string()
            };
            (None, how)
        }
    }
}

/// Is `material` a masonry unit: it carries the unit's data, or its
/// category is one of blocks and bricks.
fn masonry_like(m: &crate::Material) -> bool {
    m.masonry.is_some() || matches!(m.category.as_str(), "block" | "brick" | "masonry" | "stone")
}

/// Is the reaction to fire A1 or A2 (non-combustible)?
fn non_combustible(class: &str) -> bool {
    let c = class.trim().to_uppercase();
    c.starts_with("A1") || c.starts_with("A2")
}

/// A build-up's fire resistance by annex B: none where it holds no
/// masonry layer. `bearing` picks the table, `height` (m) checks h/t <
/// 40 for the EI table (annex B note 3).
pub fn assess(
    model: &Model,
    a: &Assembly,
    bearing: bool,
    height: Option<f64>,
) -> Option<Assessment> {
    let material = |id: Option<crate::ElementId>| match id.and_then(|i| model.get(i)) {
        Some(e) => match &e.kind {
            ElementKind::Material(m) => Some((e.name.clone(), m)),
            _ => None,
        },
        None => None,
    };
    let cores: Vec<usize> = a
        .layers
        .iter()
        .enumerate()
        .filter(|(_, l)| {
            l.function == LayerFunction::Structure
                && material(l.material).is_some_and(|(_, m)| masonry_like(m))
        })
        .map(|(i, _)| i)
        .collect();
    let &core = cores.first()?;
    let (unit_name, m) = material(a.layers[core].material)?;
    let thickness = a.layers[core].thickness * 1000.0;
    let class = if bearing { "REI" } else { "EI" };
    let mut out = Assessment {
        bearing,
        class,
        table: String::new(),
        unit_name,
        unit: m.masonry.clone(),
        density: m.density,
        thickness,
        faces: [None, None],
        rows: vec![],
        minutes: None,
        problems: vec![],
        notes: vec![],
    };
    if cores.len() > 1 {
        out.problems.push(
            "dve murované vrstvy (stena s dutinou, čl. 4.1, tab. N.B.x.6): výpočet zatiaľ nie je – \
             uveďte požiarnu odolnosť zo skúšky (klasifikačný protokol)"
                .into(),
        );
        return Some(out);
    }
    // the faces: suitable finishes (4.2(1)) or non-combustible insulation
    // of a thermal insulation system (4.3(4)); combustible insulation
    // counted for nothing
    for (side, range) in [(0usize, 0..core), (1, core + 1..a.layers.len())] {
        let mut plaster = 0.0;
        let mut names: Vec<String> = vec![];
        let mut wool: Option<String> = None;
        for l in &a.layers[range] {
            let Some((name, lm)) = material(l.material) else {
                continue;
            };
            match l.function {
                LayerFunction::Finish if lm.fire_finish => {
                    plaster += l.thickness * 1000.0;
                    names.push(format!("{name} {} mm", (l.thickness * 1000.0).round()));
                }
                LayerFunction::Insulation if non_combustible(&lm.fire) => {
                    wool = Some(format!(
                        "{name} {} mm, reakcia na oheň {} (čl. 4.3(4))",
                        (l.thickness * 1000.0).round(),
                        lm.fire.trim()
                    ));
                }
                LayerFunction::Insulation => {
                    let note = format!(
                        "{name}: horľavá izolácia (reakcia na oheň {}) požiarnu odolnosť nezvyšuje (čl. 4.3(4))",
                        if lm.fire.trim().is_empty() { "neuvedená" } else { lm.fire.trim() }
                    );
                    if !out.notes.contains(&note) {
                        out.notes.push(note);
                    }
                }
                _ => {}
            }
        }
        out.faces[side] = if plaster + 1e-6 >= 10.0 {
            Some(format!(
                "{} (vhodná povrchová úprava, čl. 4.2(1))",
                names.join(" + ")
            ))
        } else {
            wool
        };
    }
    let Some(unit) = m.masonry.as_ref() else {
        out.problems.push(format!(
            "materiál „{}“ nemá údaje murovacieho prvku (druh, skupina, fb, malta) z vyhlásenia o parametroch výrobcu",
            out.unit_name
        ));
        return Some(out);
    };
    out.table = format!("{}.{}", unit.kind.section(), if bearing { 2 } else { 1 });
    if !bearing {
        if let Some(h) = height.filter(|h| *h > 0.0) {
            if h * 1000.0 / thickness.max(1.0) >= 40.0 - 1e-9 {
                out.problems.push(format!(
                    "pomer výšky a hrúbky h/t = {} ≥ 40: tabuľky EI neplatia (príloha B, pozn. 3)",
                    format!("{:.1}", h * 1000.0 / thickness).replace('.', ",")
                ));
                return Some(out);
            }
        }
    }
    let Some(t) = table(model) else {
        out.problems.push(
            "tabuľky STN EN 1996-1-2 (N.B.1 až N.B.5) nie sú načítané v Tabuľkách noriem".into(),
        );
        return Some(out);
    };
    let col = |name: &str| t.column(name);
    let (Some(ct_tab), Some(ct_row), Some(ct_kind), Some(ct_group), Some(ct_mortar)) = (
        col("tab"),
        col("row"),
        col("kind"),
        col("group"),
        col("mortar"),
    ) else {
        out.problems
            .push("tabuľka masonry_fire nemá stĺpce tab, row, kind, group, mortar".into());
        return Some(out);
    };
    let get = |r: &Vec<String>, c: Option<usize>| -> String {
        c.and_then(|c| r.get(c)).cloned().unwrap_or_default()
    };
    let times: Vec<Option<usize>> = TIMES.iter().map(|m| col(&format!("t{m}"))).collect();
    let group = if unit.filled {
        "vypln".to_string()
    } else {
        unit.group.trim().to_string()
    };
    let finished = out.finished();
    let mut wants: Vec<&str> = vec![];
    for r in &t.rows {
        if get(r, Some(ct_tab)) != out.table || get(r, Some(ct_kind)) != unit.kind.code() {
            continue;
        }
        if bearing && get(r, col("alpha")).trim() != "1.0" {
            continue;
        }
        if (get(r, col("finish")).trim() == "1") != finished {
            continue;
        }
        let groups = get(r, Some(ct_group));
        if !groups
            .split(',')
            .any(|g| g.trim().eq_ignore_ascii_case(&group))
        {
            continue;
        }
        let mortars = get(r, Some(ct_mortar));
        if !mortars.trim().is_empty() && !mortars.split(',').any(|x| x.trim() == unit.mortar.code())
        {
            continue;
        }
        let mut ok = true;
        for (name, v) in [("fb", unit.fb), ("rho", m.density), ("ct", unit.ct)] {
            match in_range(&get(r, col(name)), v) {
                Some(true) => {}
                Some(false) => ok = false,
                None => {
                    ok = false;
                    if !wants.contains(&name) {
                        wants.push(name);
                    }
                }
            }
        }
        if !ok {
            continue;
        }
        let cells: Vec<String> = times.iter().map(|c| get(r, *c)).collect();
        let cells: Vec<&str> = cells.iter().map(|s| s.as_str()).collect();
        let (minutes, how) = row_minutes(&out.table, &cells, thickness);
        out.rows.push(RowResult {
            tab: out.table.clone(),
            row: get(r, Some(ct_row)),
            minutes,
            how,
            note: get(r, col("note")),
        });
    }
    if out.rows.is_empty() {
        if !wants.is_empty() {
            let words: Vec<&str> = wants
                .iter()
                .map(|w| match *w {
                    "fb" => "normalizovaná pevnosť fb",
                    "rho" => "objemová hmotnosť v suchom stave ρ",
                    _ => "súčtová hrúbka ct",
                })
                .collect();
            out.problems.push(format!(
                "chýba {} murovacieho prvku (vyhlásenie o parametroch)",
                words.join(", ")
            ));
        } else {
            out.problems.push(format!(
                "v tabuľke {} nie je riadok pre {}, skupina {}, {}, fb {}, ρ {}",
                out.table,
                unit.kind.slovak(),
                if unit.filled {
                    "s vyplnenými otvormi".to_string()
                } else {
                    group.clone()
                },
                unit.mortar.slovak(),
                unit.fb
                    .map_or("–".into(), |v| format!("{v}").replace('.', ",")),
                m.density.map_or("–".into(), |v| format!("{v:.0}"))
            ));
        }
        return Some(out);
    }
    out.minutes = out.rows.iter().map(|r| r.minutes).min().flatten();
    if out.minutes.is_none() {
        out.problems.push(format!(
            "hrúbka muriva {} mm nedosahuje hodnoty tabuľky {}",
            thickness.round(),
            out.table
        ));
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A made-up table in the file's layout (not the norm's values).
    const TABLE: &str = "#table masonry_fire\n#columns key\ttab\trow\tkind\tgroup\tmortar\tfb\trho\tct\talpha\tfinish\tthick\tnote\tt30\tt45\tt60\tt90\tt120\tt180\tt240\n\
        a\tN.B.4.2\t1.1.1\tporobeton\t1,1S\tG,T\t2..4\t350..500\t\t1.0\t0\t\t\t100/150\t100/150\t100/200\t150/250\t200/300\t250/350\tnvg\n\
        b\tN.B.4.2\t1.1.2\tporobeton\t1,1S\tG,T\t2..4\t350..500\t\t1.0\t1\t\t\t100\t100\t100/150\t150/200\t150/250\t250/300\tnvg\n\
        c\tN.B.4.2\t1.1.3\tporobeton\t1,1S\tG,T\t2..4\t350..500\t\t0.6\t0\t\t\t50\t50\t50\t50\t50\t50\t50\n";

    fn outer_wall(m: &mut Model, unit: Option<MasonryUnit>, gypsum_inside: bool) -> Assembly {
        crate::skbase::add_base(m).apply(m).unwrap();
        let mut info = m.project_info().map(|p| p.1.clone()).unwrap_or_default();
        fireparams::merge(&mut info.fire_params, fireparams::parse(TABLE));
        crate::set_project(m, info).apply(m).unwrap();
        let (_, _, a) = crate::assembly::assemblies(m)
            .into_iter()
            .find(|(_, n, _)| *n == "Obvodová – PORFIX P2-440 300 + EPS šedý 150")
            .unwrap();
        let mut a = a.clone();
        let core = a
            .layers
            .iter()
            .position(|l| l.function == LayerFunction::Structure)
            .unwrap();
        let id = a.layers[core].material.unwrap();
        let before = m.get(id).unwrap().clone();
        let mut e = before.clone();
        if let ElementKind::Material(mat) = &mut e.kind {
            mat.masonry = unit;
            mat.density = Some(440.0);
        }
        crate::Transaction::new("t")
            .replace(before, e)
            .apply(m)
            .unwrap();
        if gypsum_inside {
            for l in &mut a.layers[core + 1..] {
                if l.function == LayerFunction::Finish {
                    let before = m.get(l.material.unwrap()).unwrap().clone();
                    let mut e = before.clone();
                    if let ElementKind::Material(mat) = &mut e.kind {
                        mat.fire_finish = true;
                    }
                    crate::Transaction::new("t")
                        .replace(before, e)
                        .apply(m)
                        .unwrap();
                    l.thickness = l.thickness.max(0.010);
                }
            }
        }
        a
    }

    fn porfix() -> MasonryUnit {
        MasonryUnit {
            kind: UnitKind::Aac,
            group: "1".into(),
            fb: Some(2.5),
            mortar: Mortar::ThinLayer,
            ..Default::default()
        }
    }

    #[test]
    fn a_load_bearing_aac_wall_takes_its_row_at_alpha_one() {
        let mut m = crate::starter::starter_house();
        let a = outer_wall(&mut m, Some(porfix()), false);
        let r = assess(&m, &a, true, Some(2.8)).unwrap();
        assert_eq!(r.table, "N.B.4.2");
        assert_eq!(r.thickness.round(), 300.0);
        // EPS outside: no finish on that face, the row without one
        assert!(!r.finished());
        assert!(r.notes.iter().any(|n| n.contains("4.3(4)")));
        assert_eq!(r.rows.len(), 1);
        assert_eq!(r.rows[0].row, "1.1.1");
        // 300 reaches 200/300 (120) but not 250/350 (180)
        assert_eq!(r.minutes, Some(120));
        assert_eq!(r.rating().as_deref(), Some("REI 120"));
    }

    /// B(3): the bracketed row needs a suitable finish on both faces; a
    /// gypsum plaster inside with EPS outside is one face only.
    #[test]
    fn one_finished_face_is_not_enough() {
        let mut m = crate::starter::starter_house();
        let a = outer_wall(&mut m, Some(porfix()), true);
        let r = assess(&m, &a, true, None).unwrap();
        assert!(
            r.faces[1].is_some() && r.faces[0].is_none(),
            "{:?}",
            r.faces
        );
        assert!(!r.finished());
        assert_eq!(r.rows[0].row, "1.1.1");
    }

    #[test]
    fn a_unit_without_data_asks_for_them() {
        let mut m = crate::starter::starter_house();
        let a = outer_wall(&mut m, None, false);
        let r = assess(&m, &a, true, None).unwrap();
        assert_eq!(r.minutes, None);
        assert!(r.problems[0].contains("vyhlásenia o parametroch"));
        let mut u = porfix();
        u.fb = None;
        let a = outer_wall(&mut m, Some(u), false);
        let r = assess(&m, &a, true, None).unwrap();
        assert!(r.problems[0].contains("fb"), "{:?}", r.problems);
    }

    #[test]
    fn a_non_bearing_wall_takes_the_ei_table_and_its_slenderness() {
        let mut m = crate::starter::starter_house();
        let a = outer_wall(&mut m, Some(porfix()), false);
        let r = assess(&m, &a, false, Some(12.5)).unwrap();
        assert_eq!(r.table, "N.B.4.1");
        assert!(r.problems[0].contains("h/t"), "{:?}", r.problems);
    }

    #[test]
    fn ranges_read_as_the_file_writes_them() {
        assert_eq!(in_range("2..4", Some(2.0)), Some(true));
        assert_eq!(in_range("2..4", Some(4.0)), Some(true));
        assert_eq!(in_range("4<..8", Some(4.0)), Some(false));
        assert_eq!(in_range("4<..8", Some(4.1)), Some(true));
        assert_eq!(in_range("16..<25", Some(25.0)), Some(false));
        assert_eq!(in_range("25..", Some(60.0)), Some(true));
        assert_eq!(in_range("", None), Some(true));
        assert_eq!(in_range("2..4", None), None);
    }

    #[test]
    fn cells_give_their_range() {
        assert_eq!(cell("90/115"), Some((90.0, 115.0)));
        assert_eq!(cell("(170)"), Some((170.0, 170.0)));
        assert_eq!(cell("nvg"), None);
        assert_eq!(cell(""), None);
        // a misprint is not used
        assert_eq!(cell("100/10"), None);
    }

    /// The upper value counts; the lower one only by the notes of NA.2.8.
    #[test]
    fn the_upper_value_counts_but_the_notes_allow_the_lower() {
        // made-up cells in the tables' layout, not the norm's values
        let cells = ["100/150", "110/160", "120/170", "200", "nvg", "nvg", "nvg"];
        assert_eq!(row_minutes("N.B.9.2", &cells, 170.0).0, Some(60));
        assert_eq!(row_minutes("N.B.9.2", &cells, 165.0).0, Some(45));
        assert_eq!(row_minutes("N.B.9.2", &cells, 150.0).0, Some(30));
        // under the 30-minute field's upper value, over its lower: 20 min
        assert_eq!(row_minutes("N.B.9.2", &cells, 120.0).0, Some(20));
        assert_eq!(row_minutes("N.B.9.2", &cells, 90.0).0, None);
        // note 2: no 45-minute column, the 60-minute field's lower value
        let cells = ["100/150", "", "120/170", "200", "nvg", "nvg", "nvg"];
        assert_eq!(row_minutes("N.B.5.2", &cells, 130.0).0, Some(45));
        assert_eq!(row_minutes("N.B.9.2", &cells, 130.0).0, Some(20));
    }
}
