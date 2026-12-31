//! The element library's building products (stage 7, George 2026-12-06):
//! KARI meshes, VELOX ring-beam boards, system lintels, rolled steel
//! sections and Schiedel chimney types, each a file of its own in its
//! category folder, read as the program starts like the other items
//! ([`crate::extlib`]). The calculations and the drawing stay in the
//! program; a file corrects a built-in item's data or adds an item.
//!
//! What a drawn project relies on stays: a corrected item keeps its
//! sizes (a mesh its wires, pitch and sheet; a board its build-up and
//! size; a lintel its family and size; a section its shape and size; a
//! chimney its outside and shaft), so drawings come out the same; its
//! other data (weights, spans, properties) may be corrected.

use crate::extlib::{
    check_code_len, check_number, dirs, load_devices, merge_devices, record, Device,
};
use creabim_core::chimney::{Outer, Shaft, System, Type};
use creabim_core::framing::{SectionData, Shape};
use creabim_core::kari::MeshType;
use creabim_core::masonry::{Family, LintelProduct};
use creabim_core::velox::Board;
use serde::{Deserialize, Serialize};

/// KARI meshes (`creabim_core::kari::MeshType`).
pub const KARI: &str = "kari-siete";
/// VELOX ring-beam boards (`creabim_core::velox::Board`).
pub const VELOX: &str = "vencove-dosky";
/// System lintels (`creabim_core::masonry::LintelProduct`).
pub const LINTELS: &str = "preklady";
/// Rolled steel sections and hollow sections
/// (`creabim_core::framing::SectionData`).
pub const STEEL: &str = "ocelove-profily";
/// Schiedel chimney types (`creabim_core::chimney::Type`).
pub const CHIMNEYS: &str = "kominy";
/// Drywall systems from the Rigips SK Selektor
/// (`creabim_core::drywall::System`).
pub const DRYWALL: &str = "sdk-steny";

fn leak(s: String) -> &'static str {
    Box::leak(s.into_boxed_str())
}

fn need_source(s: &str) -> Result<(), String> {
    if s.trim().is_empty() {
        return Err(
            "no source of the data: give \"source\" (the maker's catalogue or data sheet)".into(),
        );
    }
    Ok(())
}

fn need_name(s: &str) -> Result<(), String> {
    if s.trim().is_empty() {
        return Err("the item has no name".into());
    }
    Ok(())
}

/// A code that is also a file's name: letters, digits, spaces, `-`, `_`,
/// `,`, `.` and `×`, 1 to `max` characters.
fn check_name_code(code: &str, max: usize) -> Result<(), String> {
    let ok = |c: char| c.is_alphanumeric() || " -_,.×".contains(c);
    if code.trim().is_empty() || code.chars().count() > max || !code.chars().all(ok) {
        return Err(format!(
            "the code \"{code}\" may hold only letters, digits, spaces, - _ , . ×"
        ));
    }
    if code.trim() != code || code.starts_with('.') {
        return Err(format!("the code \"{code}\" starts or ends badly"));
    }
    Ok(())
}

/// Equal to a billionth of the larger.
fn near(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-9 * a.abs().max(b.abs()).max(1e-12)
}

/// The built-in items with the library's laid over them, none when
/// nothing changes; the notes go with the library's.
fn provide<T: Device>(category: &str, built_in: &[T]) -> Option<Vec<T>> {
    let dirs = dirs();
    if dirs.is_empty() {
        return None;
    }
    let (found, mut notes) = load_devices::<T>(category, dirs);
    let merged = if found.is_empty() {
        None
    } else {
        let (merged, more) = merge_devices(category, built_in, found);
        notes.extend(more);
        merged
    };
    record(notes);
    merged
}

// ---------------------------------------------------------------- KARI

/// A KARI mesh as its file holds it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MeshFile {
    /// The maker's type: "KY 50".
    pub code: String,
    /// Wire Ø, mm.
    pub wire: f64,
    /// Mesh, mm (square).
    pub pitch: f64,
    /// Sheet width and length, m.
    pub sheet: [f64; 2],
    pub kg_m2: f64,
    pub kg_sheet: f64,
    pub source: String,
}

impl Device for MeshType {
    type File = MeshFile;

    fn code(&self) -> &str {
        self.code
    }

    fn from_file(f: MeshFile) -> Result<Self, String> {
        check_name_code(&f.code, 20)?;
        check_number("wire", f.wire, 2.0, 40.0)?;
        check_number("pitch", f.pitch, 20.0, 500.0)?;
        check_number("sheet width", f.sheet[0], 0.5, 6.0)?;
        check_number("sheet length", f.sheet[1], 0.5, 15.0)?;
        check_number("kg/m²", f.kg_m2, 0.1, 100.0)?;
        check_number("kg a sheet", f.kg_sheet, 0.1, 2000.0)?;
        need_source(&f.source)?;
        Ok(MeshType {
            code: leak(f.code),
            wire: f.wire,
            pitch: f.pitch,
            sheet: (f.sheet[0], f.sheet[1]),
            kg_m2: f.kg_m2,
            kg_sheet: f.kg_sheet,
        })
    }

    fn to_file(&self) -> MeshFile {
        MeshFile {
            code: self.code.into(),
            wire: self.wire,
            pitch: self.pitch,
            sheet: [self.sheet.0, self.sheet.1],
            kg_m2: self.kg_m2,
            kg_sheet: self.kg_sheet,
            source: creabim_core::kari::SOURCE.into(),
        }
    }

    /// Its wires, pitch and sheet, by which slabs were laid.
    fn keeps(&self, old: &Self) -> Result<(), String> {
        if self.wire != old.wire || self.pitch != old.pitch || self.sheet != old.sheet {
            return Err("the wires, pitch or sheet differ from the built-in mesh".into());
        }
        Ok(())
    }

    fn same(&self, old: &Self) -> bool {
        self == old
    }
}

/// The KARI meshes in use.
pub fn library_kari() -> Option<Vec<MeshType>> {
    provide(KARI, &creabim_core::kari::CATALOGUE)
}

// ---------------------------------------------------------------- VELOX

/// A VELOX board as its file holds it, m.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BoardFile {
    pub id: String,
    pub name: String,
    /// The wood-cement board, m.
    pub board: f64,
    /// The EPS on it, m (0: none).
    pub eps: f64,
    pub height: f64,
    pub length: f64,
    /// The widths of wall it is recommended for, m.
    pub wall: [f64; 2],
    /// R, m²K/W.
    pub r: f64,
    pub source: String,
}

impl Device for Board {
    type File = BoardFile;

    fn code(&self) -> &str {
        self.id
    }

    fn from_file(f: BoardFile) -> Result<Self, String> {
        check_code_len(&f.id, 60)?;
        need_name(&f.name)?;
        check_number("board", f.board, 0.005, 0.2)?;
        check_number("EPS", f.eps, 0.0, 0.4)?;
        check_number("height", f.height, 0.05, 1.0)?;
        check_number("length", f.length, 0.2, 6.0)?;
        check_number("least wall", f.wall[0], 0.05, 1.0)?;
        check_number("widest wall", f.wall[1], f.wall[0], 1.0)?;
        check_number("R", f.r, 0.01, 20.0)?;
        need_source(&f.source)?;
        Ok(Board {
            id: leak(f.id),
            name: leak(f.name),
            board: f.board,
            eps: f.eps,
            height: f.height,
            length: f.length,
            wall: (f.wall[0], f.wall[1]),
            r: f.r,
        })
    }

    fn to_file(&self) -> BoardFile {
        BoardFile {
            id: self.id.into(),
            name: self.name.into(),
            board: self.board,
            eps: self.eps,
            height: self.height,
            length: self.length,
            wall: [self.wall.0, self.wall.1],
            r: self.r,
            source: creabim_core::velox::SOURCE.into(),
        }
    }

    /// Its board, EPS and size, as ring beams were drawn.
    fn keeps(&self, old: &Self) -> Result<(), String> {
        if self.board != old.board
            || self.eps != old.eps
            || self.height != old.height
            || self.length != old.length
        {
            return Err("the build-up or size differs from the built-in board".into());
        }
        Ok(())
    }

    fn same(&self, old: &Self) -> bool {
        self == old
    }
}

/// The VELOX boards in use.
pub fn library_velox() -> Option<Vec<Board>> {
    provide(VELOX, &creabim_core::velox::BOARDS)
}

// ---------------------------------------------------------------- lintels

/// A system lintel as its file holds it, m and kg.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LintelFile {
    pub id: String,
    /// One of the families the program knows (`porfix_np`, `kp7`...).
    pub family: Family,
    pub name: String,
    pub length: f64,
    pub width: f64,
    pub height: f64,
    /// The least bearing at each end.
    pub bearing: f64,
    /// The widest clear opening it spans.
    pub max_span: f64,
    /// kg a piece; 0 where the maker states none.
    pub mass: f64,
    pub source: String,
}

impl Device for LintelProduct {
    type File = LintelFile;

    fn code(&self) -> &str {
        self.id
    }

    fn from_file(f: LintelFile) -> Result<Self, String> {
        check_code_len(&f.id, 60)?;
        need_name(&f.name)?;
        check_number("length", f.length, 0.3, 12.0)?;
        check_number("width", f.width, 0.03, 1.0)?;
        check_number("height", f.height, 0.03, 1.0)?;
        check_number("bearing", f.bearing, 0.05, 1.0)?;
        check_number("clear opening", f.max_span, 0.1, f.length)?;
        if f.mass != 0.0 {
            check_number("mass", f.mass, 0.1, 5000.0)?;
        }
        need_source(&f.source)?;
        Ok(LintelProduct {
            id: leak(f.id),
            family: f.family,
            name: leak(f.name),
            length: f.length,
            width: f.width,
            height: f.height,
            bearing: f.bearing,
            max_span: f.max_span,
            mass: f.mass,
        })
    }

    fn to_file(&self) -> LintelFile {
        LintelFile {
            id: self.id.into(),
            family: self.family,
            name: self.name.into(),
            length: self.length,
            width: self.width,
            height: self.height,
            bearing: self.bearing,
            max_span: self.max_span,
            mass: self.mass,
            source: self.family.source().into(),
        }
    }

    /// Its family, size and bearing, as lintels were drawn.
    fn keeps(&self, old: &Self) -> Result<(), String> {
        if self.family != old.family
            || self.length != old.length
            || self.width != old.width
            || self.height != old.height
            || self.bearing != old.bearing
        {
            return Err("the family, size or bearing differs from the built-in lintel".into());
        }
        Ok(())
    }

    fn same(&self, old: &Self) -> bool {
        self == old
    }
}

/// The system lintels in use.
pub fn library_lintels() -> Option<Vec<LintelProduct>> {
    provide(LINTELS, creabim_core::masonry::PRODUCTS)
}

// ---------------------------------------------------------------- steel

/// A steel section as its file holds it, in the makers' units.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SectionFile {
    /// As the maker writes it: "HEA 160", "RHS 80×50×3".
    pub name: String,
    /// `I` (IPE, HEA, HEB), `U` (UPN), `L` (angle) or `Hollow` (SHS, RHS).
    pub shape: String,
    pub kg_m: f64,
    /// h, b, tw, tf, r, mm.
    pub h_mm: f64,
    pub b_mm: f64,
    pub tw_mm: f64,
    pub tf_mm: f64,
    pub r_mm: f64,
    pub area_cm2: f64,
    pub iy_cm4: f64,
    pub wy_cm3: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wply_cm3: Option<f64>,
    pub iz_cm4: f64,
    pub wz_cm3: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wplz_cm3: Option<f64>,
    /// A hollow section hot finished (EN 10210); off: cold formed (EN 10219).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub hot_finished: bool,
    pub source: String,
}

fn shape_name(s: Shape) -> &'static str {
    match s {
        Shape::I => "I",
        Shape::U => "U",
        Shape::L => "L",
        Shape::Hollow => "Hollow",
        Shape::Timber => "Timber",
        Shape::Bar => "Bar",
    }
}

/// A figure in the makers' units, without float noise.
fn tidy(v: f64) -> f64 {
    if v == 0.0 {
        return 0.0;
    }
    let digits = 10 - v.abs().log10().ceil() as i32;
    let f = 10f64.powi(digits.clamp(0, 15));
    (v * f).round() / f
}

impl Device for SectionData {
    type File = SectionFile;

    fn code(&self) -> &str {
        &self.name
    }

    fn from_file(f: SectionFile) -> Result<Self, String> {
        check_name_code(&f.name, 40)?;
        let shape = match f.shape.as_str() {
            "I" => Shape::I,
            "U" => Shape::U,
            "L" => Shape::L,
            "Hollow" => Shape::Hollow,
            s => return Err(format!("the shape {s} is not I, U, L or Hollow")),
        };
        check_number("kg/m", f.kg_m, 0.1, 2000.0)?;
        for (w, v) in [
            ("h", f.h_mm),
            ("b", f.b_mm),
            ("tw", f.tw_mm),
            ("tf", f.tf_mm),
        ] {
            check_number(w, v, 0.5, 2000.0)?;
        }
        check_number("r", f.r_mm, 0.0, 200.0)?;
        for (w, v) in [
            ("A", f.area_cm2),
            ("Iy", f.iy_cm4),
            ("Wy", f.wy_cm3),
            ("Iz", f.iz_cm4),
            ("Wz", f.wz_cm3),
        ] {
            check_number(w, v, 1e-4, 1e8)?;
        }
        for (w, v) in [("Wpl,y", f.wply_cm3), ("Wpl,z", f.wplz_cm3)] {
            if let Some(v) = v {
                check_number(w, v, 1e-4, 1e8)?;
            }
        }
        need_source(&f.source)?;
        Ok(SectionData {
            name: f.name,
            shape,
            h: f.h_mm / 1000.0,
            b: f.b_mm / 1000.0,
            tw: f.tw_mm / 1000.0,
            tf: f.tf_mm / 1000.0,
            r: f.r_mm / 1000.0,
            area: f.area_cm2 * 1e-4,
            iy: f.iy_cm4 * 1e-8,
            iz: f.iz_cm4 * 1e-8,
            wy: f.wy_cm3 * 1e-6,
            wz: f.wz_cm3 * 1e-6,
            wply: f.wply_cm3.map(|v| v * 1e-6),
            wplz: f.wplz_cm3.map(|v| v * 1e-6),
            mass: Some(f.kg_m),
            source: leak(f.source),
            hot_finished: shape == Shape::Hollow && f.hot_finished,
        })
    }

    fn to_file(&self) -> SectionFile {
        let source = match self.source {
            "STAD" => "STAD, Technical data of sections IPE, HE, UPN (stad.fr, 25. 11. 2026)",
            "Ferona" => "Ferona, a.s., katalóg hutného materiálu (ferona.cz)",
            "Ferona EN 10219" => {
                "Ferona, a.s., rozmery z katalógu (ferona.cz), hodnoty z geometrie EN 10219-2"
            }
            "EN 10210" => "EN 10210-2, rozmery bvk-pro.com Statikportal, hodnoty z geometrie normy",
            s => s,
        };
        SectionFile {
            name: self.name.clone(),
            shape: shape_name(self.shape).into(),
            kg_m: self.mass.unwrap_or(0.0),
            h_mm: tidy(self.h * 1000.0),
            b_mm: tidy(self.b * 1000.0),
            tw_mm: tidy(self.tw * 1000.0),
            tf_mm: tidy(self.tf * 1000.0),
            r_mm: tidy(self.r * 1000.0),
            area_cm2: tidy(self.area * 1e4),
            iy_cm4: tidy(self.iy * 1e8),
            wy_cm3: tidy(self.wy * 1e6),
            wply_cm3: self.wply.map(|v| tidy(v * 1e6)),
            iz_cm4: tidy(self.iz * 1e8),
            wz_cm3: tidy(self.wz * 1e6),
            wplz_cm3: self.wplz.map(|v| tidy(v * 1e6)),
            hot_finished: self.hot_finished,
            source: source.into(),
        }
    }

    /// Its shape and size, as members were drawn.
    fn keeps(&self, old: &Self) -> Result<(), String> {
        let size = |s: &SectionData| [s.h, s.b, s.tw, s.tf, s.r];
        if self.shape != old.shape
            || self.hot_finished != old.hot_finished
            || size(self).iter().zip(size(old)).any(|(a, b)| !near(*a, b))
        {
            return Err("the shape or size differs from the built-in section".into());
        }
        Ok(())
    }

    /// The same figures, to a billionth, whatever source it names.
    fn same(&self, old: &Self) -> bool {
        let v = |s: &SectionData| {
            [
                s.h,
                s.b,
                s.tw,
                s.tf,
                s.r,
                s.area,
                s.iy,
                s.iz,
                s.wy,
                s.wz,
                s.wply.unwrap_or(-1.0),
                s.wplz.unwrap_or(-1.0),
                s.mass.unwrap_or(-1.0),
            ]
        };
        self.name == old.name
            && self.shape == old.shape
            && v(self).iter().zip(v(old)).all(|(a, b)| near(*a, b))
    }
}

/// The steel sections in use.
pub fn library_steel() -> Option<Vec<SectionData>> {
    provide(STEEL, creabim_core::steeltables::built_in_rolled())
}

// ---------------------------------------------------------------- chimneys

/// A chimney type with its system and code.
#[derive(Clone, Debug, PartialEq)]
pub struct ChimneyType {
    pub code: String,
    pub system: System,
    pub t: Type,
}

/// A chimney type as its file holds it, mm and kg/m.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ChimneyFile {
    /// One of the systems the program knows (`Kerastar`, `Absolut`...).
    pub system: System,
    /// Flue, inner Ø, mm.
    pub flue: u16,
    /// The second flue of a two-flue block, mm.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub flue2: u16,
    /// A round chimney's outer Ø, mm.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub round_mm: Option<f64>,
    /// A block's sides, along and across, mm.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub block_mm: Option<[f64; 2]>,
    /// The block's ventilation shaft: across, along (mm), how many.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shaft: Option<ShaftFile>,
    /// The liner's wall, mm (0 when not printed).
    #[serde(default)]
    pub liner: f64,
    /// The insulation, mm (0 when not printed).
    #[serde(default)]
    pub insulation: f64,
    pub kg_m: f64,
    pub source: String,
}

fn is_zero(v: &u16) -> bool {
    *v == 0
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ShaftFile {
    pub across: f64,
    pub along: f64,
    pub count: u8,
}

impl Device for ChimneyType {
    type File = ChimneyFile;

    fn code(&self) -> &str {
        &self.code
    }

    fn from_file(f: ChimneyFile) -> Result<Self, String> {
        check_number("flue", f.flue as f64, 80.0, 1000.0)?;
        if f.flue2 > 0 {
            check_number("second flue", f.flue2 as f64, 80.0, 1000.0)?;
        }
        let outer = match (f.round_mm, f.block_mm) {
            (Some(d), None) => {
                check_number("outer Ø", d, f.flue as f64 + 10.0, 2000.0)?;
                Outer::Round(d)
            }
            (None, Some([a, b])) => {
                check_number("block", a, f.flue as f64 + 20.0, 3000.0)?;
                check_number("block", b, f.flue as f64 + 20.0, a)?;
                Outer::Block(a, b)
            }
            _ => return Err("give either round_mm or block_mm".into()),
        };
        let shaft = match f.shaft {
            None => None,
            Some(s) => {
                if !matches!(outer, Outer::Block(..)) {
                    return Err("only a block has a shaft".into());
                }
                check_number("shaft", s.across, 20.0, 1000.0)?;
                check_number("shaft", s.along, s.across, 1000.0)?;
                check_number("shafts", s.count as f64, 1.0, 4.0)?;
                Some(Shaft {
                    across: s.across,
                    along: s.along,
                    count: s.count,
                })
            }
        };
        check_number("liner", f.liner, 0.0, 100.0)?;
        check_number("insulation", f.insulation, 0.0, 300.0)?;
        check_number("kg/m", f.kg_m, 1.0, 3000.0)?;
        need_source(&f.source)?;
        let t = Type {
            flue: f.flue,
            flue2: f.flue2,
            outer,
            shaft,
            liner: f.liner,
            insulation: f.insulation,
            kg_m: f.kg_m,
        };
        Ok(ChimneyType {
            code: f.system.code(&t),
            system: f.system,
            t,
        })
    }

    fn to_file(&self) -> ChimneyFile {
        let t = &self.t;
        let (round_mm, block_mm) = match t.outer {
            Outer::Round(d) => (Some(d), None),
            Outer::Block(a, b) => (None, Some([a, b])),
        };
        ChimneyFile {
            system: self.system,
            flue: t.flue,
            flue2: t.flue2,
            round_mm,
            block_mm,
            shaft: t.shaft.map(|s| ShaftFile {
                across: s.across,
                along: s.along,
                count: s.count,
            }),
            liner: t.liner,
            insulation: t.insulation,
            kg_m: t.kg_m,
            source: self.system.source().into(),
        }
    }

    /// Its outside and shaft, as chimneys were drawn.
    fn keeps(&self, old: &Self) -> Result<(), String> {
        if self.t.outer != old.t.outer || self.t.shaft != old.t.shaft {
            return Err("the outside or shaft differs from the built-in chimney type".into());
        }
        Ok(())
    }

    fn same(&self, old: &Self) -> bool {
        self == old
    }
}

/// The program's own chimney types, every system's in its order.
pub fn built_in_chimneys() -> &'static [ChimneyType] {
    static ALL: std::sync::OnceLock<Vec<ChimneyType>> = std::sync::OnceLock::new();
    ALL.get_or_init(|| {
        System::ALL
            .iter()
            .flat_map(|s| {
                s.built_in_types().iter().map(|t| ChimneyType {
                    code: s.code(t),
                    system: *s,
                    t: *t,
                })
            })
            .collect()
    })
}

/// The chimney types in use.
pub fn library_chimneys() -> Option<Vec<(System, Type)>> {
    provide(CHIMNEYS, built_in_chimneys()).map(|v| v.into_iter().map(|c| (c.system, c.t)).collect())
}

// ---------------------------------------------------------------- drywall

/// A drywall system as its file holds it: the system and where its
/// data come from.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DrywallFile {
    #[serde(flatten)]
    pub system: creabim_core::drywall::System,
    pub source: String,
}

impl Device for creabim_core::drywall::System {
    type File = DrywallFile;

    /// The library's code is the system's id (its maker's code with a
    /// part of the Selektor's id: variants of one code stay apart).
    #[allow(clippy::misnamed_getters)]
    fn code(&self) -> &str {
        &self.id
    }

    fn from_file(f: DrywallFile) -> Result<Self, String> {
        let s = f.system;
        check_name_code(&s.id, 80)?;
        need_name(&s.code)?;
        need_source(&f.source)?;
        if s.layers.is_empty() {
            return Err("the system has no layers".into());
        }
        for l in &s.layers {
            check_number("layer", l.0, 0.1, 500.0)?;
            let known = match l.2.as_str() {
                "air" => l.1.is_empty() || creabim_core::drywall::material(&l.1).is_some(),
                "board" | "wool" | "steel" => creabim_core::drywall::material(&l.1).is_some(),
                _ => false,
            };
            if !known {
                return Err(format!(
                    "the layer {} ({}) names no material the program knows",
                    l.1, l.2
                ));
            }
        }
        for p in &s.parts {
            check_number("amount", p.1, 0.0, 10_000.0)?;
            need_name(&p.2)?;
            if !["bm", "ks", "kg", "g", "l", "ml", "m2", "?"].contains(&p.3.as_str()) {
                return Err(format!(
                    "the unit \"{}\" is not one of bm, ks, kg, g, l, ml, m2, ?",
                    p.3
                ));
            }
        }
        Ok(s)
    }

    fn to_file(&self) -> DrywallFile {
        DrywallFile {
            system: self.clone(),
            source: creabim_core::drywall::SOURCE.into(),
        }
    }

    /// Its layers, as walls were given them.
    fn keeps(&self, old: &Self) -> Result<(), String> {
        if self.layers != old.layers {
            return Err("the layers differ from the built-in system".into());
        }
        Ok(())
    }

    /// Equal but for what a file leaves unset (no impact resistance).
    fn same(&self, old: &Self) -> bool {
        let plain = |s: &Self| {
            let mut s = s.clone();
            s.impact = s.impact.filter(|b| *b);
            s
        };
        plain(self) == plain(old)
    }
}

/// The drywall systems in use.
pub fn library_drywall() -> Option<Vec<creabim_core::drywall::System>> {
    provide(DRYWALL, creabim_core::drywall::built_in())
}

/// Every built-in item of these tables as the library holds it.
pub fn pattern_files() -> std::io::Result<Vec<(String, String)>> {
    use crate::extlib::device_pattern_files as files;
    let mut out = files(KARI, &creabim_core::kari::CATALOGUE)?;
    out.extend(files(VELOX, &creabim_core::velox::BOARDS)?);
    out.extend(files(LINTELS, creabim_core::masonry::PRODUCTS)?);
    out.extend(files(STEEL, creabim_core::steeltables::built_in_rolled())?);
    out.extend(files(CHIMNEYS, built_in_chimneys())?);
    out.extend(files(DRYWALL, creabim_core::drywall::built_in())?);
    Ok(out)
}

/// What each of these categories has built in and in use.
pub fn counts() -> Vec<(&'static str, &'static str, usize, usize)> {
    vec![
        (
            CHIMNEYS,
            "Chimney types (Schiedel)",
            built_in_chimneys().len(),
            System::ALL.iter().map(|s| s.types().len()).sum(),
        ),
        (
            LINTELS,
            "System lintels",
            creabim_core::masonry::PRODUCTS.len(),
            creabim_core::masonry::products().len(),
        ),
        (
            VELOX,
            "VELOX ring-beam boards",
            creabim_core::velox::BOARDS.len(),
            creabim_core::velox::boards().len(),
        ),
        (
            KARI,
            "KARI meshes",
            creabim_core::kari::CATALOGUE.len(),
            creabim_core::kari::catalogue().len(),
        ),
        (
            STEEL,
            "Steel sections",
            creabim_core::steeltables::built_in_rolled().len(),
            creabim_core::steeltables::rolled().len(),
        ),
        (
            DRYWALL,
            "Drywall systems (Rigips)",
            creabim_core::drywall::built_in().len(),
            creabim_core::drywall::systems().len(),
        ),
    ]
}

/// Set the core's tables to read the library (as the program starts).
pub fn set_providers() {
    creabim_core::kari::set_library(library_kari);
    creabim_core::velox::set_library(library_velox);
    creabim_core::masonry::set_library(library_lintels);
    creabim_core::steeltables::set_library(library_steel);
    creabim_core::chimney::set_library(library_chimneys);
    creabim_core::drywall::set_library(library_drywall);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::extlib::{write_files, Outcome};

    fn temp(name: &str) -> std::path::PathBuf {
        let d =
            std::env::temp_dir().join(format!("creabim-libtables-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    /// Every built-in item written as the library holds it reads back
    /// the same.
    fn round_trip<T: Device + std::fmt::Debug>(category: &str, built_in: &[T]) {
        let d = temp(category);
        let files = crate::extlib::device_pattern_files(category, built_in).unwrap();
        assert_eq!(files.len(), built_in.len(), "{category}: codes not unique?");
        let mut names: Vec<&String> = files.iter().map(|f| &f.0).collect();
        names.sort();
        names.dedup();
        assert_eq!(
            names.len(),
            built_in.len(),
            "{category}: two items share a file"
        );
        write_files(&d, &files).unwrap();
        let (found, notes) = load_devices::<T>(category, std::slice::from_ref(&d));
        assert!(notes.is_empty(), "{category}: {notes:?}");
        assert_eq!(found.len(), built_in.len());
        let (merged, notes) = merge_devices(category, built_in, found);
        assert!(merged.is_none(), "{category}");
        let odd: Vec<_> = notes
            .iter()
            .filter(|n| n.outcome != Outcome::Same)
            .collect();
        assert!(odd.is_empty(), "{category}: {odd:?}");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn every_built_in_product_reads_back_the_same() {
        round_trip(KARI, &creabim_core::kari::CATALOGUE);
        round_trip(VELOX, &creabim_core::velox::BOARDS);
        round_trip(LINTELS, creabim_core::masonry::PRODUCTS);
        round_trip(STEEL, creabim_core::steeltables::built_in_rolled());
        round_trip(CHIMNEYS, built_in_chimneys());
        round_trip(DRYWALL, creabim_core::drywall::built_in());
    }

    /// A corrected weight replaces; a changed size is left out; a new
    /// item is added after the built-in ones.
    #[test]
    fn a_product_corrected_keeps_its_size() {
        let built = creabim_core::masonry::PRODUCTS;
        let mut heavier = built[0].to_file();
        heavier.mass = 60.0;
        let mut longer = built[1].to_file();
        longer.length += 0.1;
        let mut new = built[0].to_file();
        new.id = "porfix-np-skuska".into();
        let d = temp("lintels");
        let put = |rel: String, f: &LintelFile| {
            write_files(&d, &[(rel, serde_json::to_string(f).unwrap())]).unwrap()
        };
        put(format!("{LINTELS}/a.json"), &heavier);
        put(format!("{LINTELS}/b.json"), &longer);
        put(format!("{LINTELS}/c.json"), &new);
        let (found, notes) = load_devices::<LintelProduct>(LINTELS, std::slice::from_ref(&d));
        assert!(notes.is_empty(), "{notes:?}");
        let (merged, notes) = merge_devices(LINTELS, built, found);
        let m = merged.unwrap();
        assert_eq!(m.len(), built.len() + 1);
        assert_eq!(m[0].mass, 60.0);
        assert_eq!(m[1], built[1]);
        assert_eq!(m.last().unwrap().id, "porfix-np-skuska");
        let rejected = notes
            .iter()
            .filter(|n| matches!(n.outcome, Outcome::Rejected(_)))
            .count();
        assert_eq!(rejected, 1, "{notes:?}");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn unsound_files_are_left_out() {
        let mut f = creabim_core::kari::CATALOGUE[0].to_file();
        f.source.clear();
        assert!(MeshType::from_file(f).is_err());
        let mut f = creabim_core::steeltables::built_in_rolled()[0].to_file();
        f.shape = "Timber".into();
        assert!(SectionData::from_file(f).is_err());
        let mut f = built_in_chimneys()[0].to_file();
        f.block_mm = Some([400.0, 400.0]);
        assert!(ChimneyType::from_file(f).is_err());
        let mut f = creabim_core::velox::BOARDS[0].to_file();
        f.wall = [0.5, 0.2];
        assert!(Board::from_file(f).is_err());
        let mut f = creabim_core::kari::CATALOGUE[0].to_file();
        f.code = "../KY".into();
        assert!(MeshType::from_file(f).is_err());
        let built = creabim_core::drywall::built_in();
        let mut f = built[0].to_file();
        f.system.layers[0].1 = "olovo".into();
        assert!(creabim_core::drywall::System::from_file(f).is_err());
        let mut f = built[0].to_file();
        f.system.parts[0].3 = "bal".into();
        assert!(creabim_core::drywall::System::from_file(f).is_err());
        let mut f = built[0].to_file();
        f.system.id = "3.40.03 (XR)".into();
        assert!(creabim_core::drywall::System::from_file(f).is_err());
    }

    /// A corrected Rw replaces; changed layers are left out.
    #[test]
    fn a_drywall_system_corrected_keeps_its_layers() {
        let built = creabim_core::drywall::built_in();
        let mut louder = built[0].to_file();
        louder.system.rw = Some(40.0);
        let mut thicker = built[1].to_file();
        thicker.system.layers[0].0 += 2.5;
        let d = temp("drywall");
        let put = |rel: String, f: &DrywallFile| {
            write_files(&d, &[(rel, serde_json::to_string(f).unwrap())]).unwrap()
        };
        put(format!("{DRYWALL}/a.json"), &louder);
        put(format!("{DRYWALL}/b.json"), &thicker);
        let (found, notes) =
            load_devices::<creabim_core::drywall::System>(DRYWALL, std::slice::from_ref(&d));
        assert!(notes.is_empty(), "{notes:?}");
        let (merged, notes) = merge_devices(DRYWALL, built, found);
        let m = merged.unwrap();
        assert_eq!(m.len(), built.len());
        assert_eq!(m[0].rw, Some(40.0));
        assert_eq!(m[1], built[1]);
        assert!(notes
            .iter()
            .any(|n| matches!(n.outcome, Outcome::Rejected(_))));
        let _ = std::fs::remove_dir_all(&d);
    }
}
