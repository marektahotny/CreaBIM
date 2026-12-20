//! Schiedel chimney systems for family houses (George 2026-11-27): one
//! element, a chimney, with its system and type picked from the maker's
//! range: one or two flues, with or without a ventilation (multipurpose)
//! shaft. The chimney stays a part pulled up from a plan outline, so the
//! flashing round it and the gap timber keeps from it work as they did;
//! the outline, the flues and the shafts come from the catalogue.
//!
//! Every size here is the maker's, as printed:
//! - Blocks (ABSOLUT, UNI SMART, UNI ADVANCED PLUS, STABIL): Schiedel
//!   Slovensko, *Typy tvárnic v keramických systémoch Schiedel* 10/2024
//!   (sent by George 2026-11-28): flue, outer size, shaft, kg/bm, for the
//!   block without and with the shaft.
//! - ABSOLUT 25, 30, 40 and the ABSOLUT liner and insulation: *Informačný
//!   dátový list Schiedel ABSOLUT* 10/2024, p. 1 and 3.
//! - KERASTAR: *Informačný dátový list Schiedel KERASTAR* 10/2024: inner
//!   Ø, outer Ø, liner wall, kg/m; mineral wool 60 mm.
//!
//! Where the flues and shafts lie in a block is not dimensioned in these
//! sheets, only drawn: each flue sits in the middle of a square cell as
//! wide as the block at its end (the single-flue block), and the shaft
//! sits in the middle of what is left (between the two cells of a
//! two-flue block); two shafts stand side by side with equal walls.

use glam::DVec2;
use serde::{Deserialize, Serialize};

/// A Schiedel system.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum System {
    /// Ceramic liner, mineral wool and a stainless jacket: round.
    Kerastar,
    /// Lightweight concrete block with foam-concrete insulation.
    Absolut,
    UniSmart,
    /// Block, insulating mat and ceramic liner.
    UniAdvancedPlus,
    Stabil,
}

/// What reads the library's chimney types: each with its system.
pub type Provider = fn() -> Option<Vec<(System, Type)>>;

static LIBRARY: std::sync::OnceLock<Provider> = std::sync::OnceLock::new();

/// Give the chimney types of the element library (as the program
/// starts): every system's, the built-in ones with the library's laid
/// over them, in their order; none when the library changes nothing.
pub fn set_library(f: Provider) {
    let _ = LIBRARY.set(f);
}

/// The block sheet George sent.
const BLOCKS: &str = "Schiedel SK, Typy tvárnic v keramických systémoch Schiedel 10/2024";

impl System {
    pub const ALL: [System; 5] = [
        System::Kerastar,
        System::Absolut,
        System::UniSmart,
        System::UniAdvancedPlus,
        System::Stabil,
    ];

    /// The maker's name.
    pub fn name(self) -> &'static str {
        match self {
            System::Kerastar => "Schiedel KERASTAR",
            System::Absolut => "Schiedel ABSOLUT",
            System::UniSmart => "Schiedel UNI SMART",
            System::UniAdvancedPlus => "Schiedel UNI ADVANCED PLUS",
            System::Stabil => "Schiedel STABIL",
        }
    }

    /// Where its sizes are printed.
    pub fn source(self) -> &'static str {
        match self {
            System::Kerastar => "Schiedel SK, Informačný dátový list KERASTAR 10/2024",
            System::Absolut => {
                "Schiedel SK, Typy tvárnic v keramických systémoch Schiedel 10/2024; ABSOLUT 25–40, vložka a izolácia: Informačný dátový list ABSOLUT 10/2024"
            }
            _ => BLOCKS,
        }
    }

    /// Its types: single flues smallest first, then two flues; each
    /// without and with its shaft where the maker makes one.
    pub fn types(self) -> &'static [Type] {
        static ALL: std::sync::OnceLock<Vec<Vec<Type>>> = std::sync::OnceLock::new();
        let all = ALL.get_or_init(|| match LIBRARY.get().and_then(|f| f()) {
            // the library's, each system's in their order
            Some(v) if !v.is_empty() => System::ALL
                .iter()
                .map(|s| v.iter().filter(|(x, _)| x == s).map(|(_, t)| *t).collect())
                .collect(),
            _ => System::ALL
                .iter()
                .map(|s| s.built_in_types().to_vec())
                .collect(),
        });
        let i = System::ALL.iter().position(|s| *s == self).unwrap_or(0);
        &all[i]
    }

    /// The types the program has itself, as [`System::types`] lists them.
    pub fn built_in_types(self) -> &'static [Type] {
        static ALL: std::sync::LazyLock<Vec<Vec<Type>>> = std::sync::LazyLock::new(|| {
            System::ALL
                .iter()
                .map(|s| match s {
                    System::Kerastar => KERASTAR.to_vec(),
                    System::Absolut => {
                        let mut v = expand(ABSOLUT);
                        // the larger single flues of the data sheet, no shaft
                        let at = v.iter().position(|t| t.flue2 > 0).unwrap_or(v.len());
                        v.splice(at..at, ABSOLUT_LARGE.iter().copied());
                        v
                    }
                    System::UniSmart => expand(UNI_SMART),
                    System::UniAdvancedPlus => expand(UNI_ADVANCED),
                    System::Stabil => expand(STABIL),
                })
                .collect()
        });
        let i = System::ALL.iter().position(|s| *s == self).unwrap_or(0);
        &ALL[i]
    }

    /// The code of type `t` in the element library:
    /// `absolut-14-16-sachta`, `kerastar-200`.
    pub fn code(self, t: &Type) -> String {
        let s = match self {
            System::Kerastar => "kerastar",
            System::Absolut => "absolut",
            System::UniSmart => "uni-smart",
            System::UniAdvancedPlus => "uni-advanced-plus",
            System::Stabil => "stabil",
        };
        let mut c = format!("{s}-{}", t.flue);
        if t.flue2 > 0 {
            c += &format!("-{}", t.flue2);
        }
        if t.shaft.is_some() {
            c += "-sachta";
        }
        c
    }

    /// The type of flues `flue` (and `flue2`, 0 for none), with or without
    /// a shaft, or the nearest the system makes.
    pub fn of(self, flue: u16, flue2: u16, shaft: bool) -> &'static Type {
        let t = self.types();
        let cost = |x: &Type| {
            let mut c = x.flue.abs_diff(flue) as u32 + x.flue2.abs_diff(flue2) as u32;
            if (x.flue2 > 0) != (flue2 > 0) {
                c += 10_000;
            }
            if x.shaft.is_some() != shaft {
                c += 1_000;
            }
            c
        };
        t.iter().min_by_key(|x| cost(x)).unwrap()
    }

    /// Whether it makes blocks with a shaft.
    pub fn has_shafts(self) -> bool {
        self.types().iter().any(|t| t.shaft.is_some())
    }

    /// Whether it makes two-flue blocks.
    pub fn has_two_flues(self) -> bool {
        self.types().iter().any(|t| t.flue2 > 0)
    }
}

/// The outside of a chimney in plan, mm.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Outer {
    Round(f64),
    /// Along the block (its long side), then across, mm.
    Block(f64, f64),
}

/// A ventilation shaft in a block, mm: across the block's length, along
/// it, and how many stand side by side.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shaft {
    pub across: f64,
    pub along: f64,
    pub count: u8,
}

/// One type of a system.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Type {
    /// Flue, inner Ø, mm.
    pub flue: u16,
    /// The second flue of a two-flue block, mm (0 for one flue).
    pub flue2: u16,
    pub outer: Outer,
    pub shaft: Option<Shaft>,
    /// The liner's wall, mm (0 when not printed).
    pub liner: f64,
    /// The insulation's thickness, mm (0 when not printed).
    pub insulation: f64,
    /// Weight per running metre, kg/m.
    pub kg_m: f64,
}

const fn kera(flue: u16, d: f64, liner: f64, kg_m: f64) -> Type {
    Type {
        flue,
        flue2: 0,
        outer: Outer::Round(d),
        shaft: None,
        liner,
        insulation: 60.0,
        kg_m,
    }
}

/// KERASTAR, IDL 10/2024: inner Ø / outer Ø / liner wall / kg/m.
const KERASTAR: &[Type] = &[
    kera(140, 276.0, 6.5, 20.0),
    kera(160, 298.0, 7.0, 22.0),
    kera(180, 318.0, 7.0, 24.0),
    kera(200, 342.0, 8.5, 28.0),
    kera(250, 395.0, 10.0, 30.0),
    kera(300, 451.0, 11.0, 41.0),
    kera(400, 551.0, 12.0, 55.0),
];

/// ABSOLUT 25, 30 and 40 (IDL 10/2024 p. 1 and 3; not in the block
/// sheet): block, liner, insulation, kg/m.
const ABSOLUT_LARGE: &[Type] = &[
    abs_large(250, 480.0, 10.0, 47.5, 130.0),
    abs_large(300, 550.0, 11.0, 45.0, 169.0),
    abs_large(400, 670.0, 12.0, 45.0, 222.0),
];

const fn abs_large(flue: u16, a: f64, liner: f64, insulation: f64, kg_m: f64) -> Type {
    Type {
        flue,
        flue2: 0,
        outer: Outer::Block(a, a),
        shaft: None,
        liner,
        insulation,
        kg_m,
    }
}

/// KERASTAR's liner wall for flue `d`, mm (IDL 10/2024); a Ø between two
/// it makes takes the thicker wall.
fn kerastar_liner(d: u16) -> f64 {
    KERASTAR
        .iter()
        .find(|k| k.flue >= d)
        .or(KERASTAR.last())
        .map_or(0.0, |k| k.liner)
}

/// The ABSOLUT liner and insulation of a flue, mm (IDL 10/2024 p. 1).
fn absolut_layers(flue: u16) -> (f64, f64) {
    match flue {
        120 | 140 => (6.5, 38.0),
        160 | 180 => (7.0, 38.0),
        200 => (8.5, 35.5),
        _ => (0.0, 0.0),
    }
}

/// A row of the block sheet, cm and kg/bm as printed: the flues; the
/// block without a shaft (its two sides, kg/bm); the shaft (across ×
/// along, how many; 0 when there is none) and the block with it.
type Row = (u16, u16, f64, f64, f64, f64, f64, u8, f64, f64, f64);

/// The block's sides as printed ("36/50"): the shorter first.
fn block(x: f64, y: f64) -> Outer {
    Outer::Block(x.max(y) * 10.0, x.min(y) * 10.0)
}

/// Every type of a sheet's rows: without the shaft, then with it.
fn expand(rows: &[Row]) -> Vec<Type> {
    let mut out = Vec::new();
    for with in [false, true] {
        for &(f1, f2, a, b, kg, sa, sb, n, sa_, sb_, kg_s) in rows {
            let (liner, insulation) = if rows == ABSOLUT && f2 == 0 {
                absolut_layers(f1 * 10)
            } else {
                (0.0, 0.0)
            };
            let t = Type {
                flue: f1 * 10,
                flue2: f2 * 10,
                outer: block(a, b),
                shaft: None,
                liner,
                insulation,
                kg_m: kg,
            };
            if !with {
                out.push(t);
            } else if n > 0 {
                out.push(Type {
                    outer: block(sa_, sb_),
                    shaft: Some(Shaft {
                        across: sa.min(sb) * 10.0,
                        along: sa.max(sb) * 10.0,
                        count: n,
                    }),
                    kg_m: kg_s,
                    ..t
                });
            }
        }
    }
    // single flues first, then two, each without the shaft first
    out.sort_by_key(|t| (t.flue2 > 0, t.shaft.is_some(), t.flue, t.flue2));
    out
}

/// ABSOLUT, block sheet 10/2024.
const ABSOLUT: &[Row] = &[
    (12, 0, 36.0, 36.0, 86.9, 10.0, 23.0, 1, 36.0, 50.0, 124.4),
    (14, 0, 36.0, 36.0, 87.1, 10.0, 23.0, 1, 36.0, 50.0, 124.6),
    (16, 0, 36.0, 36.0, 89.3, 10.0, 23.0, 1, 36.0, 50.0, 126.8),
    (18, 0, 36.0, 36.0, 90.0, 10.0, 23.0, 1, 36.0, 50.0, 127.5),
    (20, 0, 38.0, 38.0, 87.1, 12.0, 25.0, 1, 38.0, 54.0, 124.6),
    (12, 12, 36.0, 65.0, 152.8, 13.0, 20.0, 1, 36.0, 83.0, 196.0),
    (12, 16, 36.0, 65.0, 155.2, 13.0, 20.0, 1, 36.0, 83.0, 198.4),
    (12, 18, 36.0, 65.0, 155.9, 13.0, 20.0, 1, 36.0, 83.0, 199.1),
    (12, 20, 38.0, 71.0, 157.5, 14.0, 22.0, 1, 38.0, 88.0, 193.5),
    (14, 14, 36.0, 65.0, 153.2, 13.0, 20.0, 1, 36.0, 83.0, 196.4),
    (14, 16, 36.0, 65.0, 155.4, 13.0, 20.0, 1, 36.0, 83.0, 198.6),
    (14, 18, 36.0, 65.0, 155.9, 13.0, 20.0, 1, 36.0, 83.0, 199.1),
    (14, 20, 38.0, 71.0, 157.7, 14.0, 22.0, 1, 38.0, 88.0, 193.7),
    (16, 16, 36.0, 65.0, 157.6, 13.0, 20.0, 1, 36.0, 83.0, 200.8),
    (16, 20, 38.0, 71.0, 159.9, 14.0, 22.0, 1, 38.0, 88.0, 201.3),
    (18, 18, 36.0, 65.0, 159.0, 13.0, 20.0, 1, 36.0, 83.0, 202.2),
    (18, 20, 38.0, 71.0, 160.6, 14.0, 22.0, 1, 38.0, 88.0, 202.0),
];

/// UNI SMART, block sheet 10/2024. The two-flue 16 18 and 18 18 with a
/// shaft are printed 32/72, narrower than the same blocks without one
/// (36/67): left out until George confirms them.
const UNI_SMART: &[Row] = &[
    (16, 0, 36.0, 36.0, 91.0, 10.0, 26.0, 1, 36.0, 50.0, 112.3),
    (18, 0, 36.0, 36.0, 92.0, 10.0, 26.0, 1, 36.0, 50.0, 114.4),
    (16, 16, 36.0, 67.0, 118.8, 10.0, 22.0, 1, 36.0, 83.0, 143.4),
    (16, 18, 36.0, 67.0, 118.8, 0.0, 0.0, 0, 0.0, 0.0, 0.0),
    (18, 18, 36.0, 67.0, 118.8, 0.0, 0.0, 0, 0.0, 0.0, 0.0),
];

/// UNI ADVANCED PLUS, block sheet 10/2024.
const UNI_ADVANCED: &[Row] = &[
    (14, 0, 32.0, 32.0, 68.7, 10.0, 22.0, 1, 32.0, 46.0, 99.0),
    (16, 0, 32.0, 32.0, 69.9, 10.0, 22.0, 1, 32.0, 46.0, 100.2),
    (18, 0, 36.0, 36.0, 87.7, 10.0, 26.0, 1, 36.0, 50.0, 112.3),
    (20, 0, 36.0, 36.0, 89.8, 10.0, 26.0, 1, 36.0, 50.0, 114.4),
    (14, 14, 32.0, 59.0, 116.7, 10.0, 22.0, 1, 32.0, 72.0, 142.2),
    (14, 16, 32.0, 59.0, 117.9, 10.0, 22.0, 1, 32.0, 72.0, 143.4),
    (14, 18, 36.0, 64.0, 138.7, 14.0, 26.0, 1, 36.0, 81.0, 168.4),
    (14, 20, 36.0, 64.0, 141.4, 14.0, 26.0, 1, 36.0, 81.0, 171.1),
    (16, 16, 32.0, 59.0, 119.1, 10.0, 22.0, 1, 32.0, 72.0, 144.6),
    (16, 18, 36.0, 64.0, 139.9, 14.0, 26.0, 1, 36.0, 81.0, 169.6),
    (16, 20, 36.0, 64.0, 142.6, 14.0, 26.0, 1, 36.0, 81.0, 172.3),
    (18, 18, 36.0, 67.0, 135.2, 13.0, 26.0, 1, 36.0, 83.0, 166.4),
    (20, 20, 36.0, 67.0, 140.6, 13.0, 26.0, 1, 36.0, 83.0, 171.8),
];

/// STABIL, block sheet 10/2024.
const STABIL: &[Row] = &[
    (14, 0, 32.0, 32.0, 76.2, 10.0, 22.0, 1, 32.0, 46.0, 106.5),
    (16, 0, 32.0, 32.0, 77.7, 10.0, 22.0, 1, 32.0, 46.0, 108.0),
    (18, 0, 36.0, 36.0, 96.9, 10.0, 26.0, 1, 36.0, 50.0, 121.5),
    (20, 0, 36.0, 36.0, 98.7, 10.0, 26.0, 1, 36.0, 50.0, 123.3),
    (25, 0, 48.0, 48.0, 179.1, 10.5, 17.0, 2, 48.0, 62.0, 226.8),
    (30, 0, 55.0, 55.0, 216.9, 12.0, 20.0, 2, 55.0, 71.0, 279.0),
    (35, 0, 60.0, 60.0, 375.0, 14.0, 22.5, 2, 60.0, 78.0, 423.0),
    (40, 0, 67.0, 67.0, 456.0, 15.5, 26.0, 2, 67.0, 86.0, 543.0),
    (14, 14, 32.0, 59.0, 135.3, 10.0, 22.0, 1, 32.0, 72.0, 160.8),
    (14, 16, 32.0, 59.0, 136.8, 10.0, 22.0, 1, 32.0, 72.0, 162.3),
    (14, 18, 36.0, 64.0, 159.6, 14.0, 26.0, 1, 36.0, 81.0, 189.3),
    (14, 20, 36.0, 64.0, 161.4, 14.0, 26.0, 1, 36.0, 81.0, 191.1),
    (16, 16, 32.0, 59.0, 138.3, 10.0, 22.0, 1, 32.0, 72.0, 163.8),
    (16, 18, 36.0, 64.0, 161.1, 14.0, 26.0, 1, 36.0, 81.0, 190.8),
    (16, 20, 36.0, 64.0, 162.9, 14.0, 26.0, 1, 36.0, 81.0, 192.6),
    (18, 18, 36.0, 67.0, 158.4, 13.0, 26.0, 1, 36.0, 83.0, 189.6),
    (20, 20, 36.0, 67.0, 162.0, 13.0, 26.0, 1, 36.0, 83.0, 193.2),
];

impl Type {
    /// "Ø200", "14 16", "14 16 + šachta 13/20".
    pub fn short(&self) -> String {
        let mm = |v: f64| {
            let s = format!("{}", v / 10.0);
            s.replace('.', ",")
        };
        let mut s = if self.flue2 > 0 {
            format!("{} {}", self.flue / 10, self.flue2 / 10)
        } else if matches!(self.outer, Outer::Round(_)) {
            format!("Ø{}", self.flue)
        } else {
            format!("{}", self.flue / 10)
        };
        if let Some(sh) = self.shaft {
            let n = if sh.count > 1 {
                format!("{} × ", sh.count)
            } else {
                String::new()
            };
            s += &format!(
                " + {} {n}{}/{}",
                crate::words::tr("shaft"),
                mm(sh.across),
                mm(sh.along)
            );
        }
        s
    }
}

/// A chimney's system and type.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Chimney {
    pub system: System,
    /// Flue, inner Ø, mm.
    pub flue: u16,
    /// The second flue of a two-flue block, mm; 0 for one flue.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub flue2: u16,
    /// With the block's ventilation shaft.
    #[serde(default, skip_serializing_if = "is_false")]
    pub shaft: bool,
    /// The fuel burnt by what is connected (vyhl. 248/2023 príl. 9 bod 4:
    /// the least height above the terrain depends on it).
    #[serde(default, skip_serializing_if = "is_solid")]
    pub fuel: Fuel,
    /// The rated heat input (menovitý tepelný príkon, MTP) of what is
    /// connected, kW; 0 when not given (příl. 9 bod 5.2: the outlet's
    /// height above the roof depends on it).
    #[serde(default, skip_serializing_if = "is_zero32")]
    pub input_kw: u32,
    /// With the maker's prefabricated foot: the cleaning door, the cover
    /// of the condensate drain and, for ABSOLUT, the insulating base
    /// (George 2026-12-20).
    #[serde(default = "yes", skip_serializing_if = "is_true")]
    pub foot: bool,
    /// Where the flue pipe joins: 1–4, the maker's connection heights
    /// counted from the lowest ([`Foot::connections`]); 0 for none.
    #[serde(default, skip_serializing_if = "is_zero8")]
    pub connection: u8,
    /// With the maker's head above the roof: cover plate, cone, cap and
    /// the prefabricated casing.
    #[serde(default = "yes", skip_serializing_if = "is_true")]
    pub head: bool,
    /// Which face the doors and the connection are on: quarter turns
    /// from the face to the left of the block's length.
    #[serde(default, skip_serializing_if = "is_zero8")]
    pub face: u8,
}

fn yes() -> bool {
    true
}
fn is_true(v: &bool) -> bool {
    *v
}
fn is_zero8(v: &u8) -> bool {
    *v == 0
}

/// A prefabricated foot, mm (Schiedel detail sheets George sent
/// 2026-12-20: "Prefabrikovaná komínová päta", "Napojovacie výšky",
/// ABSOLUT and UNI SMART), every height from the foot's underside.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Foot {
    /// The insulating base under it (termoizolačný deliaci prvok).
    pub base: f64,
    /// Its height above the base.
    pub height: f64,
    /// The cleaning door: width, height, its underside.
    pub door: (f64, f64, f64),
    /// The cover of the condensate drain: width, height, its underside.
    pub cover: (f64, f64, f64),
    /// The centres of the flue connections the blocks above it allow.
    pub connections: [f64; 4],
}

/// ABSOLUT: base 100, foot 1 070; door 270 × 380 from 620, cover
/// 220 × 220 from 260; connections 1 270, 1 600, 1 940, 2 270 (from the
/// top of the base, as dimensioned).
const ABSOLUT_FOOT: Foot = Foot {
    base: 100.0,
    height: 1070.0,
    door: (270.0, 380.0, 620.0),
    cover: (220.0, 220.0, 260.0),
    connections: [1270.0, 1600.0, 1940.0, 2270.0],
};

/// UNI SMART: foot 1 330 on the structural floor; door 270 × 380 from
/// 650, cover 220 × 220 from 390; connections 1 170, 1 500, 1 830, 2 160.
const UNI_FOOT: Foot = Foot {
    base: 0.0,
    height: 1330.0,
    door: (270.0, 380.0, 650.0),
    cover: (220.0, 220.0, 390.0),
    connections: [1170.0, 1500.0, 1830.0, 2160.0],
};

/// The head above the roof, mm, measured off the Schiedel sheets' details
/// of a flat and a pitched roof by their dimensions (200, 50, min. 150;
/// George 2026-12-20: "skús to podľa výkresov odmerať"), the flue
/// Ø180–200 drawn: the cover plate 100 past the block each side and 80
/// thick; the cone 145 tall from Ø flue + 150 to Ø flue + 20; the cap
/// Ø flue + 20, 150 tall, its top Ø flue + 80, 10 thick; the casing
/// 15 thick, 65 out from the block, ending at least 150 above the roof.
pub struct Head;

impl Head {
    pub const PLATE_OVER: f64 = 100.0;
    pub const PLATE: f64 = 80.0;
    pub const CONE: f64 = 145.0;
    pub const CONE_BASE: f64 = 150.0;
    pub const CAP_OVER: f64 = 20.0;
    pub const CAP: f64 = 150.0;
    pub const TOP_OVER: f64 = 80.0;
    pub const TOP: f64 = 10.0;
    pub const CASING_OUT: f64 = 65.0;
    pub const CASING: f64 = 15.0;
    pub const CASING_ABOVE_ROOF: f64 = 150.0;
}

impl System {
    /// Its prefabricated foot: ABSOLUT's, or UNI SMART's for the UNI and
    /// STABIL blocks (the same foot); none for KERASTAR.
    pub fn foot(self) -> Option<Foot> {
        match self {
            System::Kerastar => None,
            System::Absolut => Some(ABSOLUT_FOOT),
            _ => Some(UNI_FOOT),
        }
    }
}

/// The fuel a chimney's appliances burn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Fuel {
    /// Wood, pellets, coal.
    #[default]
    Solid,
    /// Oil.
    Liquid,
    /// Natural gas, LPG.
    Gas,
}

impl Fuel {
    pub const ALL: [Fuel; 3] = [Fuel::Solid, Fuel::Liquid, Fuel::Gas];

    pub fn label(self) -> &'static str {
        match self {
            Fuel::Solid => "Solid fuel",
            Fuel::Liquid => "Liquid fuel",
            Fuel::Gas => "Gaseous fuel",
        }
    }
}

fn is_solid(f: &Fuel) -> bool {
    *f == Fuel::Solid
}
fn is_zero32(v: &u32) -> bool {
    *v == 0
}

fn is_zero(v: &u16) -> bool {
    *v == 0
}
fn is_false(v: &bool) -> bool {
    !*v
}

impl Default for Chimney {
    fn default() -> Self {
        Self {
            system: System::Kerastar,
            flue: 200,
            flue2: 0,
            shaft: false,
            fuel: Fuel::Solid,
            input_kw: 0,
            foot: true,
            connection: 0,
            head: true,
            face: 0,
        }
    }
}

/// Where a chimney's flues and shafts lie in plan.
struct Cells {
    outline: Vec<DVec2>,
    /// Each flue's centre and inner Ø, mm.
    flues: Vec<(DVec2, u16)>,
    shafts: Vec<Vec<DVec2>>,
}

/// A material of a chimney, as drawn in plans and sections.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Layer {
    /// The block: lightweight concrete.
    Block,
    /// A KERASTAR's stainless jacket.
    Jacket,
    /// The insulation round a flue: ABSOLUT's foam concrete, KERASTAR's
    /// mineral wool.
    Insulation,
    /// The ceramic liner.
    Liner,
    /// The insulating base under the foot.
    Base,
    /// The concrete cover plate of the head.
    Plate,
    /// The prefabricated casing above the roof.
    Casing,
    /// Steel: doors, cone, cap, the flue connection.
    Steel,
}

impl Layer {
    pub const ALL: [Layer; 8] = [
        Layer::Block,
        Layer::Jacket,
        Layer::Insulation,
        Layer::Liner,
        Layer::Base,
        Layer::Plate,
        Layer::Casing,
        Layer::Steel,
    ];

    /// Its number among [`Layer::ALL`].
    pub fn index(self) -> usize {
        Layer::ALL.iter().position(|l| *l == self).unwrap_or(0)
    }

    /// The layer of number `i`.
    pub fn of_index(i: usize) -> Layer {
        Layer::ALL.get(i).copied().unwrap_or(Layer::Block)
    }

    /// Its name in the drawings (the maker's words, no maker named).
    pub fn label(self) -> &'static str {
        match self {
            Layer::Block => "Komínová tvárnica – ľahčený betón",
            Layer::Jacket => "Plášť komína – nerezová oceľ",
            Layer::Insulation => "Tepelná izolácia komína",
            Layer::Liner => "Keramická komínová vložka",
            Layer::Base => "Termoizolačný deliaci prvok",
            Layer::Plate => "Krycia doska komína – betón",
            Layer::Casing => "Prefabrikovaný komínový plášť",
            Layer::Steel => "Oceľ – dvierka, kónus, krycia hlava, dymovod",
        }
    }

    /// How a cut through it is filled.
    pub fn hatch(self) -> crate::Hatch {
        match self {
            Layer::Block | Layer::Plate | Layer::Casing => crate::Hatch::Concrete,
            Layer::Jacket | Layer::Liner | Layer::Steel => crate::Hatch::Solid,
            Layer::Insulation | Layer::Base => crate::Hatch::Insulation,
        }
    }

    /// Its colour in 3D and the colour drawing styles.
    pub fn colour(self) -> [f32; 3] {
        match self {
            Layer::Block => [0.78, 0.76, 0.72],
            Layer::Jacket => [0.77, 0.78, 0.79],
            Layer::Insulation => [0.93, 0.86, 0.45],
            Layer::Liner => [0.72, 0.42, 0.30],
            Layer::Base => [0.55, 0.55, 0.55],
            Layer::Plate => [0.70, 0.70, 0.68],
            Layer::Casing => [0.62, 0.40, 0.33],
            Layer::Steel => [0.35, 0.36, 0.38],
        }
    }

    /// What it does in the chimney.
    pub fn function(self) -> crate::LayerFunction {
        match self {
            Layer::Insulation | Layer::Base => crate::LayerFunction::Insulation,
            Layer::Jacket | Layer::Casing | Layer::Steel => crate::LayerFunction::Finish,
            _ => crate::LayerFunction::Structure,
        }
    }
}

/// One material of a chimney in plan: its outline and holes, m.
#[derive(Clone, Debug, PartialEq)]
pub struct Piece {
    pub layer: Layer,
    pub outline: Vec<DVec2>,
    pub holes: Vec<Vec<DVec2>>,
}

/// Points on a circle, counter-clockwise.
fn circle(c: DVec2, r: f64, n: usize) -> Vec<DVec2> {
    (0..n)
        .map(|i| {
            let a = std::f64::consts::TAU * i as f64 / n as f64;
            c + DVec2::new(a.cos(), a.sin()) * r
        })
        .collect()
}

/// Sides of a round chimney or flue drawn as a polygon.
const SIDES: usize = 48;

impl Chimney {
    pub fn kind(&self) -> &'static Type {
        self.system.of(self.flue, self.flue2, self.shaft)
    }

    /// Has a head with its sheet casing above the roof (block systems;
    /// KERASTAR's head has no maker sheet yet).
    pub fn has_casing(&self) -> bool {
        self.head && matches!(self.kind().outer, Outer::Block(..))
    }

    /// The same chimney set to type `t`.
    pub fn with(self, t: &Type) -> Self {
        Self {
            flue: t.flue,
            flue2: t.flue2,
            shaft: t.shaft.is_some(),
            ..self
        }
    }

    /// The nearest type of system `s`.
    pub fn in_system(self, s: System) -> Self {
        let t = s.of(self.flue, self.flue2, self.shaft);
        Self { system: s, ..self }.with(t)
    }

    /// "Schiedel KERASTAR Ø200", "Schiedel ABSOLUT 14 16 + šachta 13/20".
    pub fn name(&self) -> String {
        format!("{} {}", self.system.name(), self.kind().short())
    }

    /// Outer size in words: "Ø342 mm", "380 × 380 mm".
    pub fn size(&self) -> String {
        match self.kind().outer {
            Outer::Round(d) => format!("Ø{d:.0} mm"),
            Outer::Block(a, b) => format!("{b:.0} × {a:.0} mm"),
        }
    }

    /// Where its flues and shafts lie in plan, centred on `c`, the block's
    /// length along `dir`, m: the outline, each flue's centre and inner Ø
    /// (mm), and each shaft's rectangle.
    fn cells(&self, c: DVec2, dir: DVec2) -> Cells {
        let t = self.kind();
        let u = dir.try_normalize().unwrap_or(DVec2::X);
        let v = u.perp();
        let at = |x: f64, y: f64| c + u * (x / 1000.0) + v * (y / 1000.0);
        let rect = |x: f64, y: f64, w: f64, h: f64| {
            vec![
                at(x - w / 2.0, y - h / 2.0),
                at(x + w / 2.0, y - h / 2.0),
                at(x + w / 2.0, y + h / 2.0),
                at(x - w / 2.0, y + h / 2.0),
            ]
        };
        match t.outer {
            Outer::Round(d) => Cells {
                outline: circle(c, d / 2000.0, SIDES),
                flues: vec![(c, t.flue)],
                shafts: vec![],
            },
            Outer::Block(a, b) => {
                let outline = rect(0.0, 0.0, a, b);
                // flue cells as wide as the block, at its ends
                let end = (a - b) / 2.0;
                let (shaft_x, flues) = if t.flue2 > 0 {
                    (0.0, vec![(-end, t.flue), (end, t.flue2)])
                } else if t.shaft.is_some() {
                    // the cell at one end, the shaft in the strip past it
                    (b / 2.0, vec![(-end, t.flue)])
                } else {
                    (0.0, vec![(0.0, t.flue)])
                };
                let mut shafts = vec![];
                if let Some(s) = t.shaft {
                    let n = s.count.max(1) as f64;
                    let gap = (b - n * s.along) / (n + 1.0);
                    for i in 0..s.count.max(1) {
                        let y = -b / 2.0 + gap * (i as f64 + 1.0) + s.along * (i as f64 + 0.5);
                        shafts.push(rect(shaft_x, y, s.across, s.along));
                    }
                }
                Cells {
                    outline,
                    flues: flues.into_iter().map(|(x, d)| (at(x, 0.0), d)).collect(),
                    shafts,
                }
            }
        }
    }

    /// Its outline and holes (flues, shafts) in plan, centred on `c`, the
    /// block's length along `dir`, m.
    pub fn shape(&self, c: DVec2, dir: DVec2) -> (Vec<DVec2>, Vec<Vec<DVec2>>) {
        let cells = self.cells(c, dir);
        let mut holes: Vec<Vec<DVec2>> = cells
            .flues
            .iter()
            .map(|(p, d)| circle(*p, *d as f64 / 2000.0, SIDES))
            .collect();
        holes.extend(cells.shafts);
        (cells.outline, holes)
    }

    /// The liner's wall and the insulation round flue `d` of type `t`, mm:
    /// the type's own where its sheet prints them (KERASTAR, ABSOLUT); an
    /// ABSOLUT two-flue block's each as the single flue's; UNI SMART, UNI
    /// ADVANCED PLUS and STABIL, whose sheets print neither, as KERASTAR's
    /// of that Ø with its 60 mm of mineral wool (George 2026-12-20: "sprav
    /// to ako pri KERASTAR"), the Ø350 KERASTAR doesn't make with the
    /// thicker wall of its neighbours.
    pub fn layers_of(&self, t: &Type, d: u16) -> (f64, f64) {
        if t.liner > 0.0 && (d == t.flue || t.flue2 == 0) {
            return (t.liner, t.insulation);
        }
        match self.system {
            System::Absolut => absolut_layers(d),
            System::Kerastar => (t.liner, t.insulation),
            _ => (kerastar_liner(d), 60.0),
        }
    }

    /// Its materials in plan, centred on `c`, the block's length along
    /// `dir`, m (George 2026-12-20: each drawn in its own material): the
    /// block (or a KERASTAR's stainless jacket) with its cells and shafts
    /// left open, and round each flue its insulation and its ceramic
    /// liner, as thick as the maker prints them. Where the maker
    /// prints no thickness, KERASTAR's (see [`Self::layers_of`]); where its
    /// wool would not fit the block, the liner alone.
    pub fn pieces(&self, c: DVec2, dir: DVec2) -> Vec<Piece> {
        let t = self.kind();
        let cells = self.cells(c, dir);
        let mut out = vec![];
        // each flue's radii, mm: the flue, the liner's outside, the
        // insulation's outside
        // the insulation where it fits the block: in a two-flue block
        // sized for thinner layers than KERASTAR's, only the liner
        let mut wool = true;
        let (radii, holes) = loop {
            let radii = |d: u16| {
                let (liner, insulation) = self.layers_of(t, d);
                let r0 = d as f64 / 2.0;
                let r1 = r0 + liner;
                (r0, r1, r1 + if wool { insulation } else { 0.0 })
            };
            let mut holes: Vec<Vec<DVec2>> = cells
                .flues
                .iter()
                .map(|(p, d)| circle(*p, radii(*d).2 / 1000.0, SIDES))
                .collect();
            holes.extend(cells.shafts.iter().cloned());
            let fits = holes.iter().enumerate().all(|(i, h)| {
                crate::polygon::inside(h, &cells.outline)
                    && holes[..i].iter().all(|g| !crate::polygon::overlap(h, g))
            });
            if fits || !wool {
                let r: Vec<(f64, f64, f64)> = cells.flues.iter().map(|(_, d)| radii(*d)).collect();
                break (r, holes);
            }
            wool = false;
        };
        let ring = |p: DVec2, outer: f64, inner: f64| {
            (
                circle(p, outer / 1000.0, SIDES),
                vec![circle(p, inner / 1000.0, SIDES)],
            )
        };
        let shell = match t.outer {
            Outer::Round(_) => Layer::Jacket,
            Outer::Block(..) => Layer::Block,
        };
        out.push(Piece {
            layer: shell,
            outline: cells.outline.clone(),
            holes,
        });
        for ((p, _), &(r0, r1, r2)) in cells.flues.iter().zip(&radii) {
            if r2 > r1 + 1e-9 {
                let (outline, holes) = ring(*p, r2, r1);
                out.push(Piece {
                    layer: Layer::Insulation,
                    outline,
                    holes,
                });
            }
            if r1 > r0 + 1e-9 {
                let (outline, holes) = ring(*p, r1, r0);
                out.push(Piece {
                    layer: Layer::Liner,
                    outline,
                    holes,
                });
            }
        }
        out
    }

    /// The face the doors and the connection are on, for a chimney
    /// centred on `c` with its block's length along `dir`, m: a point on
    /// it in front of the (first) flue, its outward normal, and how far
    /// the face lies from the flue's centre.
    pub fn door_face(&self, c: DVec2, dir: DVec2) -> (DVec2, DVec2, f64) {
        let u = dir.try_normalize().unwrap_or(DVec2::X);
        let n = match self.face % 4 {
            0 => u.perp(),
            1 => u,
            2 => -u.perp(),
            _ => -u,
        };
        let cells = self.cells(c, dir);
        let flue = cells.flues.first().map_or(c, |f| f.0);
        // the outline's farthest reach along n from the flue
        let reach = cells
            .outline
            .iter()
            .map(|p| (*p - flue).dot(n))
            .fold(0.0, f64::max);
        (flue + n * reach, n, reach)
    }

    /// Each flue's centre and inner Ø (mm), for a chimney centred on `c`
    /// with its block's length along `dir`, m.
    pub fn flues(&self, c: DVec2, dir: DVec2) -> Vec<(DVec2, u16)> {
        self.cells(c, dir).flues
    }

    /// The flue connection's centre above the chimney's underside, mm.
    pub fn connection_height(&self) -> Option<f64> {
        let f = self.system.foot()?;
        let i = self.connection.checked_sub(1)? as usize;
        Some(f.base + f.connections.get(i)?)
    }

    /// Where an outline made by [`Self::shape`] sits: its centre and the
    /// direction of its first side.
    pub fn placement(outline: &[DVec2]) -> (DVec2, DVec2) {
        let n = outline.len().max(1) as f64;
        let c = outline.iter().copied().sum::<DVec2>() / n;
        let dir = if outline.len() == 4 {
            (outline[1] - outline[0])
                .try_normalize()
                .unwrap_or(DVec2::X)
        } else {
            DVec2::X
        };
        (c, dir)
    }

    /// The take-off's line: name, size and weight.
    pub fn label(&self) -> String {
        format!(
            "{} – {} ({} kg/m)",
            self.name(),
            self.size(),
            fmt_dec(self.kind().kg_m)
        )
    }
}

fn fmt_dec(v: f64) -> String {
    let s = format!("{v:.1}");
    s.trim_end_matches(".0").replace('.', ",")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kerastar_sizes_are_the_makers() {
        let c = Chimney::default();
        assert_eq!(c.kind().outer, Outer::Round(342.0));
        assert_eq!(c.name(), "Schiedel KERASTAR Ø200");
        assert_eq!(c.size(), "Ø342 mm");
        let (o, h) = c.shape(DVec2::ZERO, DVec2::X);
        assert_eq!(o.len(), SIDES);
        assert!((o[0].length() - 0.171).abs() < 1e-9);
        assert!((h[0][0].length() - 0.1).abs() < 1e-9);
    }

    #[test]
    fn absolut_block_keeps_its_place_and_turn() {
        let c = Chimney {
            system: System::Absolut,
            flue: 200,
            ..Default::default()
        };
        assert_eq!(c.name(), "Schiedel ABSOLUT 20");
        let dir = DVec2::new(1.0, 1.0).normalize();
        let (o, _) = c.shape(DVec2::new(5.0, 2.0), dir);
        assert!((o[0].distance(o[1]) - 0.38).abs() < 1e-9);
        let (p, d) = Chimney::placement(&o);
        assert!(p.distance(DVec2::new(5.0, 2.0)) < 1e-9);
        assert!(d.distance(dir) < 1e-9);
        assert_eq!(c.label(), "Schiedel ABSOLUT 20 – 380 × 380 mm (87,1 kg/m)");
        assert_eq!(c.kind().liner, 8.5);
    }

    #[test]
    fn a_shaft_block_has_its_flue_cell_and_shaft() {
        let c = Chimney {
            system: System::Absolut,
            flue: 180,
            flue2: 0,
            shaft: true,
            ..Default::default()
        };
        assert_eq!(c.size(), "360 × 500 mm");
        assert_eq!(
            c.label(),
            "Schiedel ABSOLUT 18 + shaft 10/23 – 360 × 500 mm (127,5 kg/m)"
        );
        let (o, h) = c.shape(DVec2::ZERO, DVec2::X);
        assert!((o[1].x - 0.25).abs() < 1e-9);
        assert_eq!(h.len(), 2);
        // the flue in the 360 cell at the block's end
        let fc = h[0].iter().copied().sum::<DVec2>() / h[0].len() as f64;
        assert!((fc.x + 0.07).abs() < 1e-9);
        // the shaft 100 × 230 in the 140 strip, 20 mm each side
        let xs: Vec<f64> = h[1].iter().map(|p| p.x).collect();
        assert!((xs[0] - 0.13).abs() < 1e-9 && (xs[1] - 0.23).abs() < 1e-9);
        assert!((h[1][2].y - 0.115).abs() < 1e-9);
    }

    #[test]
    fn a_two_flue_block_with_its_shaft_between() {
        let c = Chimney {
            system: System::UniAdvancedPlus,
            flue: 140,
            flue2: 180,
            shaft: true,
            ..Default::default()
        };
        assert_eq!(c.size(), "360 × 810 mm");
        assert_eq!(c.kind().kg_m, 168.4);
        let (_, h) = c.shape(DVec2::ZERO, DVec2::X);
        assert_eq!(h.len(), 3);
        let centre = |p: &Vec<DVec2>| p.iter().copied().sum::<DVec2>() / p.len() as f64;
        assert!((centre(&h[0]).x + 0.225).abs() < 1e-9);
        assert!((centre(&h[1]).x - 0.225).abs() < 1e-9);
        assert!(centre(&h[2]).length() < 1e-9);
        // nothing overlaps: the shaft clear of both flues
        let r2 = 0.09;
        assert!(0.225 - r2 > 0.07);
    }

    #[test]
    fn stabil_large_has_two_shafts_side_by_side() {
        let c = Chimney {
            system: System::Stabil,
            flue: 250,
            flue2: 0,
            shaft: true,
            ..Default::default()
        };
        assert_eq!(c.size(), "480 × 620 mm");
        let (_, h) = c.shape(DVec2::ZERO, DVec2::X);
        assert_eq!(h.len(), 3);
        let gap = (480.0 - 2.0 * 170.0) / 3.0 / 1000.0;
        assert!((h[1][0].y - (-0.24 + gap)).abs() < 1e-9);
        assert!((h[2][3].y - (0.24 - gap)).abs() < 1e-9);
    }

    #[test]
    fn every_type_fits_its_block() {
        for s in System::ALL {
            for t in s.types() {
                let c = Chimney {
                    system: s,
                    ..Default::default()
                }
                .with(t);
                assert_eq!(c.kind(), t, "{s:?} {t:?} is found again");
                let (o, holes) = c.shape(DVec2::ZERO, DVec2::X);
                for h in &holes {
                    assert!(crate::polygon::inside(h, &o), "{s:?} {t:?}");
                    for g in &holes {
                        if !std::ptr::eq(h, g) {
                            assert!(!crate::polygon::overlap(h, g), "{s:?} {t:?}");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn each_material_is_as_thick_as_the_maker_prints() {
        let r = |p: &[DVec2]| {
            let c = p.iter().copied().sum::<DVec2>() / p.len() as f64;
            p[0].distance(c) * 1000.0
        };
        // ABSOLUT 20: liner 8,5, insulation 35,5 (IDL 10/2024)
        let c = Chimney {
            system: System::Absolut,
            flue: 200,
            ..Default::default()
        };
        let p = c.pieces(DVec2::ZERO, DVec2::X);
        let kinds: Vec<Layer> = p.iter().map(|x| x.layer).collect();
        assert_eq!(kinds, vec![Layer::Block, Layer::Insulation, Layer::Liner]);
        assert!((r(&p[0].holes[0]) - 144.0).abs() < 1e-6);
        assert!((r(&p[1].outline) - 144.0).abs() < 1e-6);
        assert!((r(&p[1].holes[0]) - 108.5).abs() < 1e-6);
        assert!((r(&p[2].holes[0]) - 100.0).abs() < 1e-6);
        // KERASTAR 200: jacket to Ø342, mineral wool 60
        let k = Chimney::default().pieces(DVec2::ZERO, DVec2::X);
        assert_eq!(k[0].layer, Layer::Jacket);
        assert!((r(&k[0].outline) - 171.0).abs() < 1e-6);
        assert!((r(&k[1].outline) - 168.5).abs() < 1e-6);
        // UNI SMART: as KERASTAR's, liner 7 and 60 mm of wool round Ø160
        let u = Chimney {
            system: System::UniSmart,
            flue: 160,
            flue2: 160,
            shaft: true,
            ..Default::default()
        }
        .pieces(DVec2::ZERO, DVec2::X);
        assert_eq!(u.len(), 5);
        assert_eq!(u[0].holes.len(), 3);
        assert!((r(&u[0].holes[0]) - 147.0).abs() < 1e-6);
        assert!((r(&u[2].holes[0]) - 80.0).abs() < 1e-6);
        // 18 18 in 360 × 670: two rings of wool would overlap, the liner only
        let u = Chimney {
            system: System::UniSmart,
            flue: 180,
            flue2: 180,
            ..Default::default()
        }
        .pieces(DVec2::ZERO, DVec2::X);
        let kinds: Vec<Layer> = u.iter().map(|x| x.layer).collect();
        assert_eq!(kinds, vec![Layer::Block, Layer::Liner, Layer::Liner]);
        assert_eq!(kerastar_liner(350), 12.0);
        assert_eq!(kerastar_liner(120), 6.5);
        // every material inside the block, none overlapping
        for s in System::ALL {
            for t in s.types() {
                let c = Chimney {
                    system: s,
                    ..Default::default()
                }
                .with(t);
                let (o, _) = c.shape(DVec2::ZERO, DVec2::X);
                let holes = &c.pieces(DVec2::ZERO, DVec2::X)[0].holes;
                for h in holes {
                    assert!(crate::polygon::inside(h, &o), "{s:?} {t:?}");
                    for g in holes {
                        if !std::ptr::eq(h, g) {
                            assert!(!crate::polygon::overlap(h, g), "{s:?} {t:?}");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn a_missing_type_takes_the_nearest() {
        assert_eq!(System::UniAdvancedPlus.of(250, 0, false).flue, 200);
        // UNI SMART 18 18 has no shaft block: the nearest two-flue with one
        let t = System::UniSmart.of(180, 180, true);
        assert_eq!((t.flue, t.flue2), (160, 160));
    }
}
