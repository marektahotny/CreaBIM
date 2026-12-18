//! Pipe and duct types as PilonDesigner catalogues them: each a series of
//! sizes in one material (copper STN EN 1057, HERZ PipeFix, PPR, steel
//! STN EN 10255, PP-HT drainage, Spiro ducts...), with the media it is for,
//! its roughness, joints, standards and, for manufacturers' series, their
//! fittings. The data is `data/pipe-types.json`, exported from
//! PilonDesigner's catalogue by `tools/pipe-types/export.sh`.

use crate::{extlib, network};
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;

/// What a type of pipe carries; a system offers the types for its medium.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Medium {
    /// Water supply, cold and hot.
    Voda,
    /// Drainage.
    Kanal,
    /// Fuel gas.
    Plyn,
    /// Heating.
    Ukur,
    /// Cooling.
    Chlad,
    /// Medical gases.
    Medplyn,
    /// Fire water.
    Poziar,
    /// Flue.
    Dym,
    /// Ventilation ducts.
    Vzt,
    /// A split heat pump's refrigerant set.
    Chladivo,
}

/// One size in a series, mm.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Size {
    /// The size it is chosen and labelled by: the outside diameter of
    /// plastic and stainless pipe, the inner of copper, the DN of steel and
    /// drainage pipe, a duct's diameter or side.
    pub nominal_mm: f64,
    pub inner_mm: f64,
    pub outer_mm: f64,
    /// Weight, kg/m.
    pub kgm: Option<f64>,
    /// The manufacturer's segment ("SDR 11 PN16", "16 x 2").
    pub segment: Option<String>,
    /// The manufacturer's product code.
    pub code: Option<String>,
    /// Its DN, for steel and drainage pipe.
    pub dn: Option<f64>,
    /// The aluminium layer of a multilayer pipe.
    pub al_mm: Option<f64>,
    /// Water it holds, l/m.
    pub water_lm: Option<f64>,
    /// Supplied in coils of so many metres.
    pub coil_m: Option<f64>,
    /// Supplied in bars of so many metres.
    pub bar_m: Option<f64>,
    pub code_bar: Option<String>,
    /// Spacing of its fixings, m.
    pub fix_m: Option<f64>,
    /// Its permissible operating pressure in application class 5 of EN
    /// ISO 21003 (radiator heating, 90 °C), bar, where lower than the
    /// type's: HERZ PipeFix 40 × 3,5, 8 bar (technical sheet 08 2025, p. 2).
    pub max_bar_class5: Option<f64>,
    /// A drain fitting's socket: how deep a spigot goes in, and its
    /// outside diameter, mm, as the maker's catalogue gives them (Wavin
    /// KG: socket depth t of the fittings, Du of the pipe's socket; AS+
    /// and SiTech+: the insertion length, the outside the bore plus two
    /// walls of the pipe, their catalogues print no other).
    pub socket_mm: Option<f64>,
    pub socket_outer_mm: Option<f64>,
}

/// A fitting or adaptor from a manufacturer's catalogue: `d1` the size it
/// joins, `d2` the other (a tee's branch, a reducer's small end).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Fitting {
    /// Elbow, Tee, Reducer, Coupling, PeCu, PeSteelBend, Flue...
    pub kind: String,
    pub name: String,
    pub code: String,
    pub d1: f64,
    pub d2: Option<f64>,
    pub angle: Option<f64>,
    pub thread: Option<String>,
    #[serde(rename = "D")]
    pub outer_d: Option<f64>,
    #[serde(rename = "L")]
    pub length: Option<f64>,
    pub kg: Option<f64>,
    /// Its laying lengths, mm, from the axes' crossing to where the next
    /// piece's end stops (a spigot's tip, a socket's stop), as the maker
    /// prints them: an elbow's spigot then socket (Z1, Z2), a branch's
    /// spigot, branch socket and run socket (Z1, Z2, Z3), a reducer's
    /// spigot tip to its socket's stop (L − P2). Two pieces plugged into
    /// each other stand `z` + `z` apart; a pipe between them shorter than
    /// that does not fit. Empty where not published.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub z: Vec<f64>,
}

/// How a pipe that bends is bent: an arc rather than an elbow up to this
/// outside diameter, of radius `r_tool`·d with a bender, `r_hand`·d by hand.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Bend {
    pub max_outer_mm: f64,
    pub r_tool: f64,
    pub r_hand: f64,
}

/// How a size is labelled on drawings.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LabelBy {
    /// Outside diameter × wall, "16x2".
    #[default]
    Ds,
    /// "DN 15 (21,3)".
    Dn,
    /// The segment's name ("PP/AL koax 60/100").
    Segment,
}

/// A duct's section.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DuctShape {
    Round,
    Rect,
}

/// A type of pipe or duct: one series of sizes.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PipeType {
    pub id: String,
    /// Its name, in Slovak: "Meď STN EN 1057".
    pub name: String,
    /// Its material, as a calculation tells materials apart.
    pub material: String,
    /// Its material, short, for a drawing's labels.
    pub short: Option<String>,
    pub manufacturer: Option<String>,
    pub roughness_mm: f64,
    pub sizes: Vec<Size>,
    pub media: Vec<Medium>,
    pub density_kg_dm3: Option<f64>,
    pub joint: String,
    pub standards: String,
    pub note: Option<String>,
    pub label: Option<LabelBy>,
    pub fittings: Vec<Fitting>,
    pub shape: Option<DuctShape>,
    pub flex: bool,
    pub bend: Option<Bend>,
    /// Supplied in bars of so many metres, joined by couplings.
    pub bar_m: Option<f64>,
    pub max_temp_c: Option<f64>,
    pub max_bar: Option<f64>,
    /// Its pressure stage as the maker states it ("PN 16", "pD 10 bar
    /// (EN ISO 21003, ...)"), for the data standard.
    pub pressure_stage: Option<String>,
    /// Laid in the ground (a water service pipe): checked for its depth
    /// and fall, sleeved through foundations.
    pub in_ground: bool,
    /// Its fittings' laying lengths `z` of a spigot end stop where the
    /// next piece's socket begins, not at the spigot's tip (Wavin KG: the
    /// 45° branch's z1 is negative): the tip is a socket's depth further.
    pub z_spigot_out_of_socket: bool,
}

/// Every type, in PilonDesigner's order: the first for a medium is its
/// default. The built-in types with the external library's
/// ([`crate::extlib`], folder `potrubia`) laid over them: one with a
/// built-in code in its place, a new one after them.
pub fn all() -> &'static [PipeType] {
    static ALL: OnceLock<&'static [PipeType]> = OnceLock::new();
    ALL.get_or_init(|| {
        let dirs = extlib::dirs();
        if dirs.is_empty() {
            return built_in();
        }
        let (found, mut notes) =
            extlib::load(extlib::PIPE_TYPES, dirs, PipeType::check, |t: &PipeType| {
                &t.id
            });
        if found.is_empty() {
            extlib::record(notes);
            return built_in();
        }
        let (merged, more) = merge(built_in(), found);
        notes.extend(more);
        extlib::record(notes);
        match merged {
            Some(m) => Box::leak(m.into_boxed_slice()),
            None => built_in(),
        }
    })
}

/// The types the program carries itself (`data/pipe-types.json`).
pub fn built_in() -> &'static [PipeType] {
    static BUILT_IN: OnceLock<Vec<PipeType>> = OnceLock::new();
    BUILT_IN.get_or_init(|| {
        serde_json::from_str(include_str!("../data/pipe-types.json"))
            .expect("data/pipe-types.json is a list of pipe types")
    })
}

/// Write the built-in types into `dir` as the library holds them
/// (`potrubia/<code>.json`, one type a file), as a pattern to copy and
/// change; what a type does not give (null, empty, false) left out, so
/// the file is smaller and reads back the same. Returns how many.
pub fn write_pattern(dir: &std::path::Path) -> std::io::Result<usize> {
    extlib::write_files(dir, &pattern_files()?)
}

/// The built-in types as the library holds them: each its file
/// (`potrubia/<code>.json`) and its text.
pub fn pattern_files() -> std::io::Result<Vec<(String, String)>> {
    built_in()
        .iter()
        .map(|t| {
            let mut v = serde_json::to_value(t).map_err(std::io::Error::other)?;
            extlib::strip_unset(&mut v);
            let text = serde_json::to_string_pretty(&v).map_err(std::io::Error::other)?;
            Ok((format!("{}/{}.json", extlib::PIPE_TYPES, t.id), text))
        })
        .collect()
}

/// The built-in types with the library's laid over them, and a note for
/// each library type; none when nothing changes. A type replacing a
/// built-in one must keep every size and medium of it, as a project may
/// have drawn them.
pub fn merge(
    built_in: &[PipeType],
    found: Vec<(PipeType, String)>,
) -> (Option<Vec<PipeType>>, Vec<extlib::Note>) {
    let mut out = built_in.to_vec();
    let mut notes = vec![];
    let mut changed = false;
    for (t, from) in found {
        let note = |outcome| extlib::Note {
            category: extlib::PIPE_TYPES.to_string(),
            id: t.id.clone(),
            from: from.clone(),
            outcome,
        };
        let outcome = match built_in.iter().position(|b| b.id == t.id) {
            None => {
                out.push(t.clone());
                changed = true;
                extlib::Outcome::Added
            }
            Some(i) if built_in[i] == t => extlib::Outcome::Same,
            Some(i) => match t.keeps(&built_in[i]) {
                Err(why) => extlib::Outcome::Rejected(why),
                Ok(()) => {
                    out[i] = t.clone();
                    changed = true;
                    extlib::Outcome::Replaced
                }
            },
        };
        notes.push(note(outcome));
    }
    (changed.then_some(out), notes)
}

/// The type with this id ("Cu", "HERZ", "PPHT"...).
pub fn by_id(id: &str) -> Option<&'static PipeType> {
    all().iter().find(|t| t.id == id)
}

/// A pipe's permissible operating pressure, bar, and its stage, for the
/// data standard: the type's maker data, the lower class-5 pressure of a
/// size where it carries heating water.
pub fn pressure(
    type_id: &str,
    nominal_mm: f64,
    system: creabim_core::mep::SystemKind,
) -> Option<(f64, Option<String>)> {
    use creabim_core::mep::SystemKind as K;
    let t = by_id(type_id)?;
    let bar = t.max_bar?;
    let heating = matches!(system, K::HeatingSupply | K::HeatingReturn);
    let class5 = t
        .size(nominal_mm)
        .filter(|s| (s.nominal_mm - nominal_mm).abs() < 0.5)
        .and_then(|s| s.max_bar_class5);
    match class5 {
        Some(b) if heating && b < bar => Some((
            b,
            Some(format!(
                "pD {} bar (EN ISO 21003, trieda použitia 5)",
                sk(b)
            )),
        )),
        _ => Some((bar, t.pressure_stage.clone())),
    }
}

/// Give the data standard's check the pipes' pressures.
pub fn register_dss() {
    creabim_core::dss::set_pipe_pressure(pressure);
}

/// The types for a medium, the default first.
pub fn for_medium(m: Medium) -> impl Iterator<Item = &'static PipeType> {
    all().iter().filter(move |t| t.media.contains(&m))
}

/// A number as Slovak writes it: "21,3".
fn sk(v: f64) -> String {
    let r = (v * 10.0).round() / 10.0;
    let s = if r.fract() == 0.0 {
        format!("{r:.0}")
    } else {
        format!("{r:.1}")
    };
    s.replace('.', ",")
}

impl PipeType {
    /// What it is by its material, without its maker or product line, as
    /// the technical reports prescribe it (George 2026-12-15/16: no maker
    /// named, public procurement; "stačí typ podľa materiálu"): the
    /// built-in types by their material, size series and norm; a type of
    /// the element library by its own name where it names no maker, else
    /// by its material.
    pub fn neutral_name(&self) -> String {
        // worded to follow "z rúr": the material first
        let s = match self.id.as_str() {
            "HERZ" => "PE-RT/Al/PE-HD (viacvrstvové plasthliníkové, STN EN ISO 21003)",
            "HERZT" => "PE-RT/Al/PE-HD v tyčiach (viacvrstvové plasthliníkové, STN EN ISO 21003)",
            "HERZFH" => "plasthliník pre podlahové vykurovanie (viacvrstvové, STN EN ISO 21003)",
            "WFHE" => {
                "PE-RT/EVOH/PE-RT s kyslíkovou bariérou pre podlahové vykurovanie (STN EN ISO 22391)"
            }
            "HERZG" | "HERZGT" => "plasthliník pre plyn (viacvrstvové, žlté, STN EN 1775)",
            "CUCH" => {
                "meď – rúry chladiva (kvapalina + plyn, STN EN 12735-1) s izoláciou a \
                 komunikačným káblom"
            }
            "WPPR" => "PP-R S 3,2 / PN 16 / SDR 7,4 (zvárané, STN EN ISO 15874)",
            "WPPRCT" => "PP-RCT S 4 / SDR 9, od 160 S 5 / SDR 11 (zvárané, STN EN ISO 15874)",
            "WPPRB" => "PP-RCT vystužené čadičovým vláknom S 3,2 / S 4 (STN EN ISO 15874)",
            "WTIGK" => {
                "PE-RT/Al/PE-RT (viacvrstvové, STN EN ISO 21003) s mosadznými lisovanými tvarovkami"
            }
            "WTIGM" => "PE-RT/Al/PE-RT (viacvrstvové, STN EN ISO 21003) s tvarovkami z PPSU",
            "KG" => "PVC-U SN 4 (SDR 41, STN EN 1401-1)",
            "WAS" => "PP s minerálnym plnivom, odhlučnená vnútorná kanalizácia (STN EN 14366)",
            "WSI" => "trojvrstvové PP, odhlučnená vnútorná kanalizácia (STN EN 1451-1)",
            "WHDPE" => "PE-HD vnútorná kanalizácia (zváraná, SDR 26, STN EN 1519-1)",
            "PE100" => "PE 100 – plyn, s elektrotvarovkami (STN EN 1555-2)",
            "CUMED" => {
                "meď – medicinálne plyny (STN EN 13348), kapilárne tvarovky na tvrdé spájkovanie"
            }
            "NIROSAN" => "nerez 1.4404 – požiarna voda, lisovací systém (STN EN 10312)",
            "DYM" => "PP/Al koaxiálny dymovod 60/100 a 80/125 pre kondenzačné kotly (STN EN 14471)",
            "GP" => "PE-HD, flexibilné VZT potrubie s hladkým vnútorným povrchom (radiálny rozvod)",
            _ if self.manufacturer.is_none() => return self.name.clone(),
            _ => return self.material.clone(),
        };
        s.to_string()
    }

    pub fn is_duct(&self) -> bool {
        self.shape.is_some()
    }

    /// The size nearest a nominal size.
    pub fn size(&self, nominal_mm: f64) -> Option<&Size> {
        self.sizes.iter().min_by(|a, b| {
            (a.nominal_mm - nominal_mm)
                .abs()
                .total_cmp(&(b.nominal_mm - nominal_mm).abs())
        })
    }

    /// The size nearest an outside diameter: where a run changes material.
    pub fn closest_outer(&self, outer_mm: f64) -> Option<&Size> {
        self.sizes.iter().min_by(|a, b| {
            (a.outer_mm - outer_mm)
                .abs()
                .total_cmp(&(b.outer_mm - outer_mm).abs())
        })
    }

    /// A size as a drawing labels it: "16x2", "DN 15 (21,3)", "Ø160",
    /// "400×200" (a rectangular duct's `height_mm`, else square).
    pub fn size_label(&self, nominal_mm: f64, height_mm: Option<f64>) -> String {
        let Some(s) = self.size(nominal_mm) else {
            return sk(nominal_mm);
        };
        match self.shape {
            Some(DuctShape::Rect) => {
                return format!(
                    "{}×{}",
                    sk(s.nominal_mm),
                    sk(height_mm.unwrap_or(s.nominal_mm))
                )
            }
            Some(DuctShape::Round) => return format!("Ø{}", sk(s.nominal_mm)),
            None => {}
        }
        match (self.label.unwrap_or_default(), s.dn, &s.segment) {
            (LabelBy::Dn, Some(dn), _) => format!("DN {} ({})", sk(dn), sk(s.outer_mm)),
            (LabelBy::Segment, _, Some(seg)) => match seg.find(" (") {
                Some(i) if seg.ends_with(')') => seg[..i].trim_end().to_string(),
                _ => seg.clone(),
            },
            _ => format!(
                "{}x{}",
                sk(s.outer_mm),
                sk(((s.outer_mm - s.inner_mm) / 2.0 * 10.0).round() / 10.0)
            ),
        }
    }

    /// Weight of a size, kg/m: the catalogue's, else from the density.
    pub fn kg_per_m(&self, nominal_mm: f64) -> Option<f64> {
        let s = self.size(nominal_mm)?;
        s.kgm.or_else(|| {
            let rho = self.density_kg_dm3?;
            Some(
                std::f64::consts::PI * (s.outer_mm * s.outer_mm - s.inner_mm * s.inner_mm) / 4.0
                    * rho
                    / 1000.0,
            )
        })
    }

    /// Its sizes as a calculation chooses among them.
    pub fn calc_sizes(&self) -> Vec<network::PipeSize> {
        self.sizes
            .iter()
            .map(|s| network::PipeSize {
                nominal_mm: s.nominal_mm,
                inner_mm: s.inner_mm,
            })
            .collect()
    }

    /// Its roughness, m.
    pub fn roughness_m(&self) -> f64 {
        self.roughness_mm / 1000.0
    }

    /// Whether a type read from the library is whole and sound: a code,
    /// a name, the source of its data (the maker's or a standard), a
    /// medium, sizes rising with real diameters, real numbers throughout.
    pub fn check(&self) -> Result<(), String> {
        use extlib::check_number as num;
        extlib::check_code(&self.id)?;
        if self.name.trim().is_empty() {
            return Err("the item has no name".into());
        }
        let source = |s: &Option<String>| s.as_deref().is_some_and(|s| !s.trim().is_empty());
        if !source(&self.manufacturer) && self.standards.trim().is_empty() {
            return Err(
                "no source of the data: give \"manufacturer\" (the maker's catalogue) or \"standards\""
                    .into(),
            );
        }
        if self.media.is_empty() {
            return Err("the item has no medium (\"media\")".into());
        }
        if self.sizes.is_empty() {
            return Err("the item has no size (\"sizes\")".into());
        }
        num("roughnessMm", self.roughness_mm, 1e-6, 10.0)?;
        let opt = |what: &str, v: Option<f64>, max: f64| match v {
            Some(v) => num(what, v, 0.0, max),
            None => Ok(()),
        };
        opt("densityKgDm3", self.density_kg_dm3, 100.0)?;
        opt("barM", self.bar_m, 100.0)?;
        opt("maxTempC", self.max_temp_c, 1000.0)?;
        opt("maxBar", self.max_bar, 1000.0)?;
        if let Some(b) = self.bend {
            num("bend.maxOuterMm", b.max_outer_mm, 0.0, 10_000.0)?;
            num("bend.rTool", b.r_tool, 0.0, 100.0)?;
            num("bend.rHand", b.r_hand, 0.0, 100.0)?;
        }
        for (i, s) in self.sizes.iter().enumerate() {
            let at = |w: &str| format!("sizes[{i}].{w}");
            num(&at("nominalMm"), s.nominal_mm, 0.1, 10_000.0)?;
            num(&at("innerMm"), s.inner_mm, 0.1, 10_000.0)?;
            num(&at("outerMm"), s.outer_mm, s.inner_mm, 10_000.0)?;
            opt(&at("kgm"), s.kgm, 10_000.0)?;
            opt(&at("dn"), s.dn, 10_000.0)?;
            opt(&at("alMm"), s.al_mm, 100.0)?;
            opt(&at("waterLm"), s.water_lm, 10_000.0)?;
            opt(&at("coilM"), s.coil_m, 10_000.0)?;
            opt(&at("barM"), s.bar_m, 100.0)?;
            opt(&at("fixM"), s.fix_m, 100.0)?;
            opt(&at("maxBarClass5"), s.max_bar_class5, 1000.0)?;
            opt(&at("socketMm"), s.socket_mm, 10_000.0)?;
            opt(&at("socketOuterMm"), s.socket_outer_mm, 10_000.0)?;
            if i > 0 && s.nominal_mm <= self.sizes[i - 1].nominal_mm {
                return Err(format!("sizes[{i}]: the sizes must rise (nominalMm)"));
            }
        }
        for (i, f) in self.fittings.iter().enumerate() {
            let at = |w: &str| format!("fittings[{i}].{w}");
            num(&at("d1"), f.d1, 0.1, 10_000.0)?;
            opt(&at("d2"), f.d2, 10_000.0)?;
            opt(&at("angle"), f.angle, 10_000.0)?;
            opt(&at("D"), f.outer_d, 10_000.0)?;
            opt(&at("L"), f.length, 100_000.0)?;
            opt(&at("kg"), f.kg, 100_000.0)?;
        }
        Ok(())
    }

    /// Whether this type may stand in place of `built_in`: it keeps every
    /// size and medium of it, so nothing a project drew with it goes.
    pub fn keeps(&self, built_in: &PipeType) -> Result<(), String> {
        for s in &built_in.sizes {
            if !self
                .sizes
                .iter()
                .any(|x| (x.nominal_mm - s.nominal_mm).abs() < 1e-6)
            {
                return Err(format!(
                    "the size {} of the built-in type is missing: a project may have drawn it",
                    sk(s.nominal_mm)
                ));
            }
        }
        for m in &built_in.media {
            if !self.media.contains(m) {
                return Err(format!("the medium {m:?} of the built-in type is missing"));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_built_in_type_passes_the_library_check() {
        for t in built_in() {
            t.check().unwrap_or_else(|e| panic!("{}: {e}", t.id));
            t.keeps(t).unwrap();
        }
    }

    /// The library lays its types over the built-in ones: the same type
    /// changes nothing, a new one comes last (the default for a medium
    /// stays), a changed one takes its place only keeping every size.
    #[test]
    fn library_types_add_and_replace_but_never_take_away() {
        let b = built_in();
        let same = vec![(b[0].clone(), "a".to_string())];
        let (m, notes) = merge(b, same);
        assert!(m.is_none());
        assert_eq!(notes[0].outcome, extlib::Outcome::Same);

        let mut new = b.iter().find(|t| t.id == "PPR").unwrap().clone();
        new.id = "PPR-X".into();
        new.name = "PP-R X".into();
        let mut fixed = b.iter().find(|t| t.id == "HERZ").unwrap().clone();
        fixed.sizes[0].kgm = Some(0.112);
        let mut short = b.iter().find(|t| t.id == "Cu").unwrap().clone();
        short.sizes.pop();
        let (m, notes) = merge(
            b,
            vec![(new, "n".into()), (fixed, "f".into()), (short, "s".into())],
        );
        let m = m.unwrap();
        assert_eq!(m.len(), b.len() + 1);
        assert_eq!(m.last().unwrap().id, "PPR-X");
        let herz = m.iter().position(|t| t.id == "HERZ").unwrap();
        assert_eq!(herz, b.iter().position(|t| t.id == "HERZ").unwrap());
        assert_eq!(m[herz].sizes[0].kgm, Some(0.112));
        let cu = m.iter().find(|t| t.id == "Cu").unwrap();
        assert_eq!(
            cu,
            b.iter().find(|t| t.id == "Cu").unwrap(),
            "Cu kept whole"
        );
        let outcomes: Vec<_> = notes.iter().map(|n| n.outcome.clone()).collect();
        assert_eq!(outcomes[0], extlib::Outcome::Added);
        assert_eq!(outcomes[1], extlib::Outcome::Replaced);
        assert!(matches!(outcomes[2], extlib::Outcome::Rejected(_)));
    }

    /// The pattern written out reads back as the built-in types exactly,
    /// so a library made from it changes nothing.
    #[test]
    fn the_pattern_reads_back_the_same() {
        let d = std::env::temp_dir().join(format!("creabim-pattern-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        assert_eq!(write_pattern(&d).unwrap(), built_in().len());
        let (found, notes) = extlib::load(
            extlib::PIPE_TYPES,
            std::slice::from_ref(&d),
            PipeType::check,
            |t: &PipeType| &t.id,
        );
        assert!(notes.is_empty(), "{notes:?}");
        assert_eq!(found.len(), built_in().len());
        let (merged, notes) = merge(built_in(), found);
        assert!(merged.is_none());
        assert!(notes.iter().all(|n| n.outcome == extlib::Outcome::Same));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn unsound_library_types_are_refused() {
        let good = built_in()[0].clone();
        let mut t = good.clone();
        t.manufacturer = None;
        t.standards = " ".into();
        assert!(t.check().unwrap_err().contains("source"));
        let mut t = good.clone();
        t.sizes[1].inner_mm = t.sizes[1].outer_mm + 1.0;
        assert!(t.check().is_err());
        let mut t = good.clone();
        t.sizes.swap(0, 1);
        assert!(t.check().is_err());
        let mut t = good.clone();
        t.id = "a/b".into();
        assert!(t.check().is_err());
        let mut t = good;
        t.media.clear();
        assert!(t.check().is_err());
        // a number JSON cannot hold, or text where a number goes
        assert!(extlib::parse::<PipeType>(r#"{"id":"X","roughnessMm":1e999}"#).is_err());
        assert!(extlib::parse::<PipeType>(r#"{"id":"X","roughnessMm":"a"}"#).is_err());
    }

    #[test]
    fn the_catalogue_reads_whole() {
        let all = all();
        assert_eq!(all.len(), 32);
        let mut ids: Vec<_> = all.iter().map(|t| t.id.as_str()).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), 32, "ids are unique");
        for t in all {
            assert!(!t.sizes.is_empty() && !t.media.is_empty(), "{}", t.id);
            assert!(t.roughness_mm > 0.0, "{}", t.id);
            for w in t.sizes.windows(2) {
                assert!(w[0].nominal_mm < w[1].nominal_mm, "{} sizes rise", t.id);
            }
            for s in &t.sizes {
                assert!(
                    s.inner_mm > 0.0 && s.inner_mm <= s.outer_mm,
                    "{} {s:?}",
                    t.id
                );
            }
        }
        // manufacturers' fittings come with them
        assert!(by_id("HERZ").unwrap().fittings.len() > 50);
        // Wavin's water and heating: PP-R welded, Tigris multilayer pressed
        for id in ["WPPR", "WPPRCT", "WPPRB", "WTIGK", "WTIGM"] {
            let t = by_id(id).unwrap();
            assert!(t.sizes.len() >= 8, "{id}");
            for k in ["Elbow", "Tee", "Reducer", "Coupling"] {
                assert!(t.fittings.iter().any(|f| f.kind == k), "{id} {k}");
            }
        }
        // Wavin's drainage: pipes and the fittings it is built from
        for id in ["WAS", "WSI", "WHDPE"] {
            let t = by_id(id).unwrap();
            assert!(t.media.contains(&Medium::Kanal), "{id}");
            for k in ["Elbow", "Tee", "Reducer", "Coupling"] {
                assert!(t.fittings.iter().any(|f| f.kind == k), "{id} {k}");
            }
            assert!(t
                .sizes
                .iter()
                .all(|s| s.inner_mm < s.outer_mm && s.dn.is_some()));
        }
        assert!(by_id("CUMED")
            .unwrap()
            .fittings
            .iter()
            .any(|f| f.kind == "Tee"));
    }

    #[test]
    fn types_are_offered_by_medium() {
        let gas: Vec<_> = for_medium(Medium::Plyn).map(|t| t.id.as_str()).collect();
        assert!(gas.contains(&"HERZG") && gas.contains(&"PE100") && gas.contains(&"Cu"));
        assert!(!gas.contains(&"PPR"));
        assert_eq!(for_medium(Medium::Kanal).next().unwrap().id, "PPHT");
        assert!(for_medium(Medium::Vzt).all(|t| t.is_duct()));
    }

    #[test]
    fn sizes_are_labelled_as_drawings_write_them() {
        // PEX-AL-PEX, like copper, is chosen by its inner diameter
        assert_eq!(by_id("PEXAL").unwrap().size_label(12.0, None), "16x2");
        assert_eq!(
            by_id("OCEL").unwrap().size_label(15.0, None),
            "DN 15 (21,3)"
        );
        assert_eq!(by_id("VZK").unwrap().size_label(160.0, None), "Ø160");
        assert_eq!(
            by_id("VZH").unwrap().size_label(400.0, Some(200.0)),
            "400×200"
        );
        let cu = by_id("Cu").unwrap();
        // copper is chosen by its inner diameter
        assert_eq!(cu.size(13.0).unwrap().outer_mm, 15.0);
        assert_eq!(cu.size_label(13.0, None), "15x1");
        assert!(by_id("DYM")
            .unwrap()
            .size_label(100.0, None)
            .contains("60/100"));
    }

    #[test]
    fn sizes_feed_the_calculation() {
        let t = by_id("PPR").unwrap();
        let s = t.calc_sizes();
        assert_eq!(s.len(), t.sizes.len());
        assert_eq!(s[1].inner_mm, 13.2);
        assert!((t.roughness_m() - 7e-6).abs() < 1e-12);
        assert!(t.kg_per_m(20.0).unwrap() > 0.0);
    }
}

#[cfg(test)]
mod pressure_tests {
    use super::*;
    use creabim_core::mep::SystemKind;

    #[test]
    fn herz_pipefix_pressures_follow_the_technical_sheet() {
        // technical sheet HERZ PipeFix PE-RT 08 2025, p. 2
        let (bar, stage) = pressure("HERZ", 16.0, SystemKind::ColdWater).unwrap();
        assert_eq!(bar, 10.0);
        assert!(stage.unwrap().starts_with("pD 10 bar"));
        assert_eq!(
            pressure("HERZ", 40.0, SystemKind::HotWater).unwrap().0,
            10.0
        );
        let (bar, stage) = pressure("HERZT", 40.0, SystemKind::HeatingSupply).unwrap();
        assert_eq!(bar, 8.0);
        assert_eq!(stage.unwrap(), "pD 8 bar (EN ISO 21003, trieda použitia 5)");
        assert_eq!(
            pressure("HERZ", 32.0, SystemKind::HeatingReturn).unwrap().0,
            10.0
        );
        assert_eq!(
            pressure("HERZFH", 16.0, SystemKind::HeatingSupply)
                .unwrap()
                .0,
            10.0
        );
        assert_eq!(
            pressure("PE100V", 32.0, SystemKind::ColdWater)
                .unwrap()
                .1
                .as_deref(),
            Some("PN 16")
        );
        // no maker's pressure, none given
        assert!(pressure("KG", 110.0, SystemKind::Sanitary).is_none());
    }
}
