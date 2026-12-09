//! Drywall partitions and lining walls of a maker's system catalogue
//! (sadrokartónové priečky a predsadené steny), George 2026-12-09: "aby
//! sa mi aspoň trochu ľahšie skladala takáto sendvičová konštrukcia",
//! linked to the Rigips Selektor, and a partition with X-ray protection.
//!
//! The systems are the Rigips SK Selektor's (app.bimproject.cloud/rigips/
//! sk/selektor/), as it loads them without signing in from
//! api.bimcloud.cz, turned into `data/rigips-steny.json` by
//! `tools/rigips_selektor.py`: each system's layers, fire resistance,
//! sound insulation, greatest heights, weight and the parts a m² takes.
//! The maker's data has slips (a variant carrying another's values, a
//! thickness unlike its layers): they are shown as they are, with the
//! layers' own sum beside, never mended here.
//!
//! The boards' and wools' design values are from the makers' sheets
//! ([`MATERIALS`]); a wool the Selektor names no product of has none.

use crate::{
    assembly::{Assembly, AssemblyUse, Layer, LayerFunction},
    Element, ElementId, ElementKind, Hatch, Material, Model, Transaction,
};
use serde::{Deserialize, Serialize};

/// Where the systems are from.
pub const SOURCE: &str = "Rigips SK Selektor (app.bimproject.cloud/rigips/sk/selektor/, \
dáta api.bimcloud.cz, stiahnuté 2026-12-09)";

/// A layer of a system: its thickness (mm), its material
/// ([`MATERIALS`], empty for a cavity in the studs) and what it is:
/// `board`, `wool`, `air` or `steel`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SysLayer(pub f64, pub String, pub String);

/// A part of the system and how much of it a m² of wall takes, as the
/// maker's calculator gives it (waste not counted): its group (`profiles_rcw`,
/// `screws`...), the amount, the product and the unit the Rigips
/// calculator measures it in (`bm`, `ks`, `kg`, `l`, `ml`, `m2`, `g`;
/// `?` for a cartridge whose amount the Selektor gives now in ml, now in
/// cartridges, now as metres of joint).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Part(pub String, pub f64, pub String, pub String);

/// One system of the catalogue.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct System {
    /// The library's code: the maker's code and a part of its id, so
    /// variants of one code stay apart ("3.40.03 XR 5768645").
    pub id: String,
    /// The maker's code ("3.40.03 XR") and variant letter ("a").
    pub code: String,
    #[serde(default)]
    pub variant: String,
    /// `partition`, `prewall`, `shaftwall`, `divwall`,
    /// `innernonbearing`...
    pub kind: String,
    /// The maker's description.
    #[serde(default)]
    pub about: String,
    /// "EI 30"; empty when the maker gives none.
    #[serde(default)]
    pub fire: String,
    pub layers: Vec<SysLayer>,
    /// The maker's name of each layer.
    #[serde(default)]
    pub layer_text: Vec<String>,
    #[serde(default)]
    pub parts: Vec<Part>,
    /// The thickness the maker states, mm.
    #[serde(default)]
    pub mm: Option<f64>,
    /// Airborne sound insulation Rw, dB (a partition).
    #[serde(default)]
    pub rw: Option<f64>,
    /// What a lining wall adds to the wall's Rw, dB.
    #[serde(default)]
    pub rw_plus: Option<f64>,
    /// The greatest height in areas of category A and of B, C1–C4, D, mm.
    #[serde(default, rename = "hA")]
    pub h_a: Option<f64>,
    #[serde(default, rename = "hBCD")]
    pub h_bcd: Option<f64>,
    #[serde(default)]
    pub h_max: Option<f64>,
    /// Weight, kg/m².
    #[serde(default)]
    pub kg: Option<f64>,
    /// `dry`, `damp`, `wet`.
    #[serde(default)]
    pub humidity: Option<String>,
    /// The board the maker files it under.
    #[serde(default)]
    pub board: Option<String>,
    /// Burglar resistance class ("rc2").
    #[serde(default)]
    pub safety: Option<String>,
    /// Higher resistance to impact.
    #[serde(default)]
    pub impact: Option<bool>,
    /// The maker's data sheet of the system.
    #[serde(default)]
    pub sheet: Option<String>,
    #[serde(default)]
    pub updated: Option<String>,
    /// What is wrong with the maker's data of it (a variant's values
    /// that belong to another, left out).
    #[serde(default)]
    pub warn: Option<String>,
}

#[derive(Deserialize)]
struct File {
    systems: Vec<System>,
}

impl System {
    /// "3.40.03 XR (a)".
    pub fn label(&self) -> String {
        if self.variant.is_empty() {
            self.code.clone()
        } else {
            format!("{} ({})", self.code, self.variant)
        }
    }

    /// Its layers' sum, mm.
    pub fn layers_mm(&self) -> f64 {
        self.layers.iter().map(|l| l.0).sum()
    }

    /// The maker's thickness when it differs from the layers' sum.
    pub fn thickness_slip(&self) -> Option<f64> {
        self.mm.filter(|mm| (mm - self.layers_mm()).abs() > 0.6)
    }

    /// The fire resistance in minutes, 0 when none.
    pub fn fire_minutes(&self) -> u32 {
        self.fire
            .rsplit(' ')
            .next()
            .and_then(|m| m.parse().ok())
            .unwrap_or(0)
    }

    /// How many X-Ray Protection boards it has, both faces.
    pub fn xray_boards(&self) -> u8 {
        self.layers.iter().filter(|l| l.1 == XRAY).count() as u8
    }

    /// The boards on its faces, as "2× RF 12,5": the first face's.
    pub fn boards(&self) -> String {
        let mut out: Vec<(String, usize)> = vec![];
        for l in self.layers.iter().take_while(|l| l.2 == "board") {
            let name = material(&l.1).map_or(l.1.as_str(), |m| m.short);
            let s = format!("{name} {}", num(l.0));
            match out.last_mut() {
                Some((n, c)) if *n == s => *c += 1,
                _ => out.push((s, 1)),
            }
        }
        out.into_iter()
            .map(|(n, c)| format!("{c}× {n}"))
            .collect::<Vec<_>>()
            .join(" + ")
    }

    /// The kind as the Selektor's category names it.
    pub fn kind_label(&self) -> &'static str {
        kind_label(&self.kind)
    }

    /// A check of the system against the build-up rules: every layer
    /// thick, its material known.
    pub fn check(&self) -> Result<(), String> {
        if self.id.trim().is_empty() || self.code.trim().is_empty() {
            return Err("a system needs its code".into());
        }
        if self.layers.is_empty() {
            return Err(format!("{}: no layers", self.code));
        }
        for l in &self.layers {
            if !(0.5..=500.0).contains(&l.0) {
                return Err(format!("{}: a layer {} mm thick", self.code, l.0));
            }
            if !l.1.is_empty() && material(&l.1).is_none() {
                return Err(format!("{}: unknown material {}", self.code, l.1));
            }
            if !matches!(l.2.as_str(), "board" | "wool" | "air" | "steel") {
                return Err(format!("{}: unknown layer kind {}", self.code, l.2));
            }
        }
        Ok(())
    }
}

/// A number as a Slovak drawing writes it: "12,5", "100".
pub fn num(v: f64) -> String {
    let r = (v * 100.0).round() / 100.0;
    let t = format!("{r}");
    t.replace('.', ",")
}

/// The kinds of system, as the Selektor's categories name them.
pub fn kind_label(kind: &str) -> &'static str {
    match kind {
        "partition" => "Partition",
        "prewall" => "Lining wall",
        "shaftwall" => "Shaft wall",
        "divwall" => "Separating wall",
        "innernonbearing" => "Inner non-load-bearing wall",
        "innerbearing" => "Inner load-bearing wall",
        "outerbearing" => "Outer load-bearing wall",
        _ => "Other",
    }
}

static LIBRARY: crate::libtable::LibTable<System> = crate::libtable::LibTable::new();
static BUILT_IN: std::sync::OnceLock<Vec<System>> = std::sync::OnceLock::new();

/// The catalogue as the program has it built in (read once, when first
/// asked for: a drawing that uses none never reads it).
pub fn built_in() -> &'static [System] {
    BUILT_IN.get_or_init(|| {
        let f: File = serde_json::from_str(include_str!("../data/rigips-steny.json"))
            .expect("rigips-steny.json");
        f.systems
            .into_iter()
            .filter(|s| s.kind != "divceiling" && s.kind != "standalonefloor")
            .collect()
    })
}

/// Give the systems of the element library (as the program starts).
pub fn set_library(f: fn() -> Option<Vec<System>>) {
    LIBRARY.set_library(f);
}

/// The systems in use: the built-in ones or the library's in their place.
pub fn systems() -> &'static [System] {
    LIBRARY.get(built_in)
}

/// The system `id`.
pub fn system(id: &str) -> Option<&'static System> {
    systems().iter().find(|s| s.id == id)
}

// ------------------------------------------------------------ materials

/// A board or wool of the systems, with its maker's design values.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DryMaterial {
    pub id: &'static str,
    /// The material's name in a project.
    pub name: &'static str,
    /// As a system's boards are listed: "RF".
    pub short: &'static str,
    /// λ, W/(m·K); none when the maker gives none.
    pub lambda: Option<f64>,
    /// kg/m³.
    pub density: Option<f64>,
    pub mu: Option<f64>,
    /// Reaction to fire (STN EN 13501-1).
    pub fire: &'static str,
    pub wool: bool,
    pub source: &'static str,
}

/// The id of the X-Ray Protection board.
pub const XRAY: &str = "rigips-xray";

/// The boards and wools the systems are built of. A board's density is
/// its sheet's weight per m² of the 12,5 mm board over its thickness.
pub const MATERIALS: &[DryMaterial] = &[
    DryMaterial {
        id: "rigips-rb",
        name: "Rigips stavebná doska RB (A)",
        short: "RB",
        lambda: Some(0.25),
        density: Some(720.0),
        mu: Some(10.0),
        fire: "A2-s1,d0",
        wool: false,
        source: "Sadrokartónová doska RB (A), typ A (STN EN 520): λ 0,25, 9,0 kg/m² (12,5 mm), μ 10, A2-s1,d0 – technický list Rigips SK 01-06, vydanie platné od 1. 7. 2021",
    },
    DryMaterial {
        id: "rigips-rbi",
        name: "Rigips impregnovaná doska RBI (H2)",
        short: "RBI",
        lambda: Some(0.25),
        density: Some(744.0),
        mu: Some(10.0),
        fire: "A2-s1,d0",
        wool: false,
        source: "Impregnovaná doska RBI (H2), typ H2 (STN EN 520): λ 0,25, 9,3 kg/m² (12,5 mm), μ 10, A2-s1,d0 – technický list Rigips SK 01-08, vydanie platné od 1. 7. 2021",
    },
    DryMaterial {
        id: "rigips-rf",
        name: "Rigips protipožiarna doska RF (DF)",
        short: "RF",
        lambda: Some(0.25),
        density: Some(840.0),
        mu: Some(10.0),
        fire: "A2-s1,d0",
        wool: false,
        source: "Protipožiarna doska RF (DF), typ DF (STN EN 520): λ 0,25, 10,5 kg/m² (12,5 mm), 13,5 (15), 15,0 (18), hustota ≥ 800, μ 10, A2-s1,d0 – technický list Rigips SK 01-07, vydanie platné od 1. 7. 2021",
    },
    DryMaterial {
        id: "rigips-rfi",
        name: "Rigips protipožiarna impregnovaná doska RFI (DFH2)",
        short: "RFI",
        lambda: Some(0.25),
        density: Some(840.0),
        mu: Some(10.0),
        fire: "A2-s1,d0",
        wool: false,
        source: "Protipožiarna impregnovaná doska RFI (DFH2), typ DFH2 (STN EN 520): λ 0,25, 10,5 kg/m² (12,5 mm), hustota ≥ 800, μ 10, A2-s1,d0 – technický list Rigips SK 01-09, vydanie platné od 1. 7. 2021",
    },
    DryMaterial {
        id: "rigips-ma",
        name: "Rigips Modrá akustická doska MA AA (DF)",
        short: "MA",
        lambda: Some(0.25),
        density: Some(960.0),
        mu: Some(10.0),
        fire: "A2-s1,d0",
        wool: false,
        source: "Modrá akustická doska Activ'Air MA AA (DF), typ DF (STN EN 520): λ 0,25, 12 kg/m² (12,5 mm), hustota ≥ 800, μ 10, A2-s1,d0 – technický list Rigips SK 01-02, vydanie platné od 1. 7. 2021",
    },
    DryMaterial {
        id: "rigips-mai",
        name: "Rigips Modrá akustická impregnovaná doska MAI AA (DFH2)",
        short: "MAI",
        lambda: Some(0.25),
        density: Some(960.0),
        mu: Some(10.0),
        fire: "A2-s1,d0",
        wool: false,
        source: "Modrá akustická impregnovaná doska Activ'Air MAI AA (DFH2), typ DFH2 (STN EN 520): λ 0,25, 12 kg/m² (12,5 mm), μ 10, A2-s1,d0 – technický list Rigips SK 01-03, vydanie platné od 1. 7. 2021",
    },
    DryMaterial {
        id: "rigips-habito",
        name: "Rigips Habito (DFRIH1)",
        short: "Habito",
        lambda: Some(0.25),
        density: Some(960.0),
        mu: Some(10.0),
        fire: "A2-s1,d0",
        wool: false,
        source: "Habito (DFRIH1), typ DFRIH1 (STN EN 520): λ 0,25, 12 kg/m² (12,5 mm), hustota ≥ 800, μ 10, A2-s1,d0 – technický list Rigips SK 01-01, vydanie platné od 1. 7. 2021",
    },
    DryMaterial {
        id: "rigips-rigistabil",
        name: "Rigips RigiStabil (DFRIEH2)",
        short: "RigiStabil",
        lambda: Some(0.142),
        density: Some(920.0),
        mu: Some(12.7),
        fire: "A2-s1,d0",
        wool: false,
        source: "Univerzálna sadrokartónová doska RigiStabil (DFRIEH2): λ 0,142, 11,5 kg/m² (12,5 mm), 13,8 (15), hustota ≥ 840, μ 12,7, A2-s1,d0 – technický list Rigips SK 01-10 (rigips.sk)",
    },
    DryMaterial {
        id: "rigips-rigidur",
        name: "Rigips Rigidur H (sadrovláknitá doska)",
        short: "Rigidur",
        lambda: Some(0.35),
        density: Some(1200.0),
        mu: Some(19.0),
        fire: "A2-s1,d0",
        wool: false,
        source: "Rigidur H, typ GF-C1-I-W2 (EN 15283-2): λR 0,35 (λ10,such 0,202), hustota 1200, 15 kg/m² (12,5 mm), μ 19, A2-s1,d0 – technický list Rigips SK 01-17-18-19, vydanie platné od 1. 7. 2021",
    },
    DryMaterial {
        id: "rigips-glasroc-x",
        name: "Rigips Glasroc X",
        short: "Glasroc X",
        lambda: Some(0.19),
        density: Some(840.0),
        mu: Some(18.2),
        fire: "A1",
        wool: false,
        source: "Glasroc X, typ GM-FH1 (EN 15283-1): λ 0,19, > 10,5 kg/m² (12,5 mm), hustota > 800, μ 18,2, A1 – technický list Rigips SK 01-25, vydanie platné od 1. 7. 2021",
    },
    DryMaterial {
        id: "rigips-ridurit",
        name: "Rigips Glasroc F Ridurit",
        short: "Ridurit",
        lambda: Some(0.30),
        density: Some(850.0),
        mu: Some(20.0),
        fire: "A1",
        wool: false,
        source: "Glasroc F Ridurit, typ GM-FH1 (EN 15283-1): λ 0,30, hustota 850, μ 20, A1 – technický list Rigips SK 01-15, vydanie platné od 1. 7. 2021",
    },
    DryMaterial {
        id: "rigips-d25",
        name: "Rigips masívna protipožiarna doska D25 (DFR)",
        short: "D25",
        lambda: Some(0.25),
        density: Some(860.0),
        mu: Some(10.0),
        fire: "A2-s1,d0",
        wool: false,
        source: "Masívna protipožiarna doska D25, typ DFR (STN EN 520): λ 0,25, 21,5 kg/m² (25 mm), hustota ≥ 800, μ 10, A2-s1,d0 – technický list Rigips SK 01-13-b, vydanie platné od 1. 7. 2021",
    },
    DryMaterial {
        id: "rigips-w20",
        name: "Rigips masívna protipožiarna doska W20 (DFR)",
        short: "W20",
        lambda: Some(0.25),
        density: Some(870.0),
        mu: Some(10.0),
        fire: "A2-s1,d0",
        wool: false,
        source: "Masívna protipožiarna doska W20, typ DFR (STN EN 520): λ 0,25, 17,4 kg/m² (20 mm), hustota ≥ 800, μ 10, A2-s1,d0 – technický list Rigips SK 01-13-a, vydanie platné od 1. 7. 2021",
    },
    DryMaterial {
        id: XRAY,
        name: "Rigips X-Ray Protection (DFI)",
        short: "X-Ray",
        lambda: Some(0.25),
        density: Some(1333.0),
        mu: Some(10.0),
        fire: "A2-s1,d0",
        wool: false,
        source: "X-Ray Protection (bezolovnatá, síran bárnatý), typ DFI (EN 520): 12,5 mm, doska 600 × 1800 mm 18 kg (16,7 kg/m²), λ 0,25, μ 10, A2-s1,d0 – technický list Rigips SK 01-16, vydanie platné od 1. 7. 2021",
    },
    DryMaterial {
        id: "isover-akuplat",
        name: "Isover Akuplat+ (min. 15 kg/m³)",
        short: "Akuplat+",
        lambda: Some(0.037),
        density: Some(15.0),
        mu: Some(1.0),
        fire: "A1",
        wool: true,
        source: "Isover Akuplat+: λD 0,037 (STN EN 12667), μ 1, A1 – technický list Isover SK (isover.sk, 10. 1. 2018); objemová hmotnosť min. 15 kg/m³ podľa systému Rigips",
    },
    DryMaterial {
        id: "isover-orsik",
        name: "Isover Orsik (min. 30 kg/m³)",
        short: "Orsik",
        lambda: Some(0.037),
        density: Some(30.0),
        mu: None,
        fire: "A1",
        wool: true,
        source: "Isover Orsik: λD 0,037 (isover.sk/produkty/isover-orsik), A1 (katalóg Isover SK platný od 1. 9. 2026); 30 kg/m³ podľa systému Rigips",
    },
    DryMaterial {
        id: "isover-woodsil",
        name: "Isover Woodsil (min. 38 kg/m³)",
        short: "Woodsil",
        lambda: Some(0.035),
        density: Some(38.0),
        mu: None,
        fire: "A1",
        wool: true,
        source: "Isover Woodsil: λD 0,035 (isover.sk/produkty/isover-woodsil), A1 (katalóg Isover SK platný od 1. 9. 2026); 38 kg/m³ podľa systému Rigips",
    },
    DryMaterial {
        id: "isover-uni",
        name: "Isover UNI (min. 40 kg/m³)",
        short: "UNI",
        lambda: Some(0.035),
        density: Some(40.0),
        mu: None,
        fire: "A1",
        wool: true,
        source: "Isover UNI: λD 0,035, ≥ 40 kg/m³ (isover.sk/produkty/isover-uni), A1 (katalóg Isover SK platný od 1. 9. 2026)",
    },
    DryMaterial {
        id: "isover-fassil",
        name: "Isover Fassil (min. 50 kg/m³)",
        short: "Fassil",
        lambda: Some(0.034),
        density: Some(50.0),
        mu: None,
        fire: "A1",
        wool: true,
        source: "Isover Fassil: λD 0,034, ≥ 50 kg/m³ (isover.sk/produkty/isover-fassil), A1 (katalóg Isover SK platný od 1. 9. 2026)",
    },
    DryMaterial {
        id: "isover-topsil",
        name: "Isover Topsil (min. 60 kg/m³)",
        short: "Topsil",
        lambda: Some(0.033),
        density: Some(60.0),
        mu: None,
        fire: "A1",
        wool: true,
        source: "Isover Topsil: λD 0,033, ≥ 60 kg/m³ (isover.sk/produkty/isover-topsil), A1 (katalóg Isover SK platný od 1. 9. 2026)",
    },
    DryMaterial {
        id: "isover-n",
        name: "Isover N (100 kg/m³)",
        short: "N",
        lambda: Some(0.035),
        density: Some(100.0),
        mu: Some(1.0),
        fire: "A1",
        wool: true,
        source: "Isover N: λD 0,035, 100–110 kg/m³, μ 1, A1 – technický list Isover SK (isover.sk, VoP CZ0001-009, 1. 8. 2025)",
    },
    DryMaterial {
        id: "mw",
        name: "Minerálna izolácia (výrobok podľa technického listu systému Rigips)",
        short: "MW",
        lambda: None,
        density: None,
        mu: None,
        fire: "",
        wool: true,
        source: "Rigips Selektor neuvádza výrobok ani objemovú hmotnosť: λ a trieda reakcie na oheň podľa technického listu systému",
    },
    DryMaterial {
        id: "mw-155",
        name: "Minerálna izolácia 155 kg/m³ (výrobok podľa technického listu systému Rigips)",
        short: "MW 155",
        lambda: None,
        density: Some(155.0),
        mu: None,
        fire: "",
        wool: true,
        source: "Rigips Selektor: minerálna izolácia 155 kg/m³, výrobok neuvádza: λ a trieda reakcie na oheň podľa technického listu systému",
    },
    DryMaterial {
        id: "mw-23",
        name: "Minerálna izolácia 23 kg/m³ (výrobok podľa technického listu systému Rigips)",
        short: "MW 23",
        lambda: None,
        density: Some(23.0),
        mu: None,
        fire: "",
        wool: true,
        source: "Rigips Selektor: minerálna izolácia 23 kg/m³, výrobok neuvádza: λ a trieda reakcie na oheň podľa technického listu systému",
    },
    DryMaterial {
        id: "plech-pozink",
        name: "Oceľový pozinkovaný plech",
        short: "plech",
        lambda: Some(50.0),
        density: Some(7800.0),
        mu: None,
        fire: "A1",
        wool: false,
        source: "oceľ: λ 50, ρ 7800 – STN EN ISO 10456, tab. 3; A1 bez skúšania – rozhodnutie Komisie 96/603/ES",
    },
];

/// The material `id` of [`MATERIALS`].
pub fn material(id: &str) -> Option<&'static DryMaterial> {
    MATERIALS.iter().find(|m| m.id == id)
}

impl DryMaterial {
    /// The project material it is.
    pub fn to_material(&self) -> Material {
        let (category, hatch, color) = if self.wool {
            ("insulation", Hatch::Insulation, [0.918, 0.851, 0.627])
        } else if self.id == "plech-pozink" {
            ("steel", Hatch::Solid, [0.55, 0.57, 0.6])
        } else if self.id == XRAY {
            // the yellow core of the board
            ("gypsum", Hatch::Solid, [0.98, 0.93, 0.62])
        } else {
            ("gypsum", Hatch::Solid, [0.949, 0.949, 0.949])
        };
        Material {
            hatch,
            color,
            category: category.into(),
            description: self.source.to_string(),
            metallic: if category == "steel" { 1.0 } else { 0.0 },
            lambda: self.lambda,
            density: self.density,
            mu: self.mu,
            fire: self.fire.to_string(),
            ..Material::default()
        }
    }
}

// ------------------------------------------------------------ X-ray

/// The tube voltages of the maker's table, kV.
pub const XRAY_KV: [u16; 11] = [30, 40, 60, 70, 80, 90, 100, 125, 130, 140, 150];
/// The lead thicknesses of its rows, mm Pb.
pub const XRAY_PB: [f64; 9] = [0.25, 0.5, 1.0, 1.5, 2.0, 2.5, 3.0, 3.5, 4.0];

/// The total number of X-Ray Protection boards a partition needs (both
/// faces, symmetric or not), by lead thickness and tube voltage; 0 where
/// the table gives none. Rigips SK brochure "X-RAY – bezolovnatý systém
/// na ochranu proti RTG žiareniu" (edition valid from 1. 1. 2022), table
/// "Kódy olova a minimálna hrúbka olova podľa EN12588": values tested and
/// computed by IEC 61331-1:2014.
pub const XRAY_BOARDS: [[u8; 11]; 9] = [
    [2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2],
    [2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2],
    [2, 2, 2, 2, 2, 2, 2, 3, 3, 3, 3],
    [2, 3, 3, 3, 2, 3, 3, 4, 4, 4, 5],
    [2, 3, 4, 3, 3, 3, 3, 5, 5, 6, 6],
    [2, 3, 5, 4, 3, 3, 4, 6, 6, 0, 0],
    [2, 3, 6, 4, 4, 4, 4, 0, 0, 0, 0],
    [2, 3, 6, 5, 4, 4, 5, 0, 0, 0, 0],
    [0, 0, 0, 5, 5, 5, 6, 0, 0, 0, 0],
];

pub const XRAY_SOURCE: &str = "Rigips SK, brožúra X-RAY – bezolovnatý systém na ochranu proti RTG \
žiareniu (vydanie platné od 1. 1. 2022), tabuľka Kódy olova a minimálna hrúbka olova podľa \
EN12588 (hodnoty podľa IEC 61331-1:2014)";

/// The table's columns for `kv`: the column itself, or the two around
/// it (a voltage between them takes the worse of both).
fn kv_columns(kv: f64) -> Option<Vec<usize>> {
    let first = *XRAY_KV.first()? as f64;
    let last = *XRAY_KV.last()? as f64;
    if !(first - 1e-9..=last + 1e-9).contains(&kv) {
        return None;
    }
    if let Some(i) = XRAY_KV.iter().position(|v| (*v as f64 - kv).abs() < 1e-9) {
        return Some(vec![i]);
    }
    let j = XRAY_KV.iter().position(|v| *v as f64 > kv)?;
    Some(vec![j - 1, j])
}

/// The number of X-Ray boards that shield `pb` mm of lead at `kv`, by
/// the maker's table: its first row of at least `pb`; none when the
/// table gives none.
pub fn xray_needed(pb: f64, kv: f64) -> Option<u8> {
    let row = XRAY_PB.iter().position(|p| *p + 1e-9 >= pb)?;
    let mut need = 0;
    for c in kv_columns(kv)? {
        let n = XRAY_BOARDS[row][c];
        if n == 0 {
            return None;
        }
        need = need.max(n);
    }
    Some(need)
}

/// The lead thickness `boards` X-Ray boards stand for at `kv`, mm Pb:
/// the greatest row the table shows them enough for (none below it
/// asking more); none when even the first row asks more.
pub fn xray_reach(boards: u8, kv: f64) -> Option<f64> {
    let cols = kv_columns(kv)?;
    let mut best = None;
    for (r, pb) in XRAY_PB.iter().enumerate() {
        let ok = cols.iter().all(|c| {
            let n = XRAY_BOARDS[r][*c];
            n != 0 && n <= boards
        });
        if !ok {
            break;
        }
        best = Some(*pb);
    }
    best
}

// ------------------------------------------------------------ in a project

/// The name a system's build-up takes in a project.
pub fn assembly_name(s: &System) -> String {
    format!("Rigips {} – {}", s.label(), s.boards_summary())
}

impl System {
    /// "2× RF 12,5 / 75 / 2× RF 12,5" with the stud cavity in mm.
    pub fn boards_summary(&self) -> String {
        let mut out: Vec<String> = vec![];
        let mut run: Option<(String, usize)> = None;
        let flush = |run: &mut Option<(String, usize)>, out: &mut Vec<String>| {
            if let Some((n, c)) = run.take() {
                out.push(if c > 1 { format!("{c}× {n}") } else { n });
            }
        };
        let mut cavity = 0.0;
        for l in &self.layers {
            if l.2 == "board" {
                if cavity > 0.0 {
                    out.push(num(cavity));
                    cavity = 0.0;
                }
                let name = material(&l.1).map_or(l.1.as_str(), |m| m.short);
                let s = format!("{name} {}", num(l.0));
                match &mut run {
                    Some((n, c)) if *n == s => *c += 1,
                    _ => {
                        flush(&mut run, &mut out);
                        run = Some((s, 1));
                    }
                }
            } else {
                flush(&mut run, &mut out);
                cavity += l.0;
            }
        }
        flush(&mut run, &mut out);
        if cavity > 0.0 {
            out.push(num(cavity));
        }
        out.join(" / ")
    }

    /// What the build-up's description says: the maker's values.
    pub fn description(&self) -> String {
        let mut d = vec![format!("Rigips {}", self.label())];
        if !self.about.is_empty() {
            d.push(self.about.clone());
        }
        if let Some(rw) = self.rw {
            d.push(format!("Rw {} dB", num(rw)));
        }
        if let Some(rw) = self.rw_plus {
            d.push(format!("zlepšenie Rw +{} dB", num(rw)));
        }
        if let Some(h) = self.h_a {
            d.push(format!("max. výška A {} mm", num(h)));
        }
        if let Some(h) = self.h_bcd {
            d.push(format!("B, C1–C4, D {} mm", num(h)));
        }
        if let Some(kg) = self.kg {
            d.push(format!("{} kg/m²", num(kg)));
        }
        if let Some(mm) = self.thickness_slip() {
            d.push(format!(
                "hrúbka podľa výrobcu {} mm, súčet vrstiev {} mm",
                num(mm),
                num(self.layers_mm())
            ));
        }
        if let Some(w) = &self.warn {
            d.push(w.clone());
        }
        if let Some(sheet) = &self.sheet {
            d.push(format!("technický list {sheet}"));
        }
        d.push(SOURCE.to_string());
        d.join("; ")
    }
}

/// The project's build-up of system `s`, already there or added, with the
/// materials it needs and a wall type of the same name: the transaction
/// (empty when all is there) and the build-up.
pub fn add_to_project(model: &Model, s: &System) -> (Transaction, ElementId) {
    let name = assembly_name(s);
    let mut tx = Transaction::new("Rigips system");
    if let Some((id, _, _)) = crate::assembly::assemblies(model)
        .into_iter()
        .find(|(_, _, a)| a.drywall.as_deref() == Some(s.id.as_str()))
    {
        return (tx, id);
    }
    let have: Vec<(String, ElementId)> = crate::library::materials(model)
        .into_iter()
        .map(|(id, n, _)| (n.to_string(), id))
        .collect();
    let mut made: Vec<(&str, ElementId)> = vec![];
    let mut layers = vec![];
    for l in &s.layers {
        let material = material(&l.1).map(|m| {
            let found = have
                .iter()
                .find(|(n, _)| n == m.name)
                .map(|x| x.1)
                .or_else(|| made.iter().find(|x| x.0 == m.id).map(|x| x.1));
            match found {
                Some(id) => id,
                None => {
                    let e = Element::new(m.name, ElementKind::Material(m.to_material()));
                    let id = e.id;
                    tx = std::mem::replace(&mut tx, Transaction::new("")).insert(e);
                    made.push((m.id, id));
                    id
                }
            }
        });
        let function = match l.2.as_str() {
            "board" => LayerFunction::Finish,
            "wool" => LayerFunction::Insulation,
            _ => LayerFunction::Structure,
        };
        layers.push(Layer::new(function, material, l.0 / 1000.0));
    }
    let mut a = Assembly::new(AssemblyUse::Wall, layers);
    a.fire_resistance = s.fire.clone();
    a.description = s.description();
    a.drywall = Some(s.id.clone());
    let total = a.total();
    let name = crate::assembly::unique_name(model, &name);
    let e = Element::new(name.as_str(), ElementKind::Assembly(a));
    let id = e.id;
    tx = tx.insert(e);
    if !crate::types::types(model)
        .iter()
        .any(|(_, n, _)| *n == name)
    {
        tx = tx.insert(Element::new(
            name.as_str(),
            ElementKind::ElementType(crate::types::ElementType::new(
                crate::types::TypeParams::Wall(crate::types::WallType {
                    thickness: total,
                    assembly: Some(id),
                    material: None,
                    location: Default::default(),
                    height: None,
                    curtain: None,
                    screen: None,
                }),
            )),
        ));
    }
    (tx, id)
}

/// The filters of the system picker, as the Selektor has them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Filter {
    /// Words in the code or the description.
    pub text: String,
    /// The kind (empty: any).
    pub kind: String,
    /// The least fire resistance, minutes (0: any).
    pub fire: u32,
    /// The least Rw, dB.
    pub rw: Option<f64>,
    /// The greatest thickness, mm.
    pub thickness: Option<f64>,
    /// A board the faces must be of (material id; empty: any).
    pub board: String,
    /// The least greatest height in category A, mm.
    pub height: Option<f64>,
    /// Damp rooms.
    pub damp: bool,
    /// X-ray shielding: mm Pb and kV.
    pub xray: Option<(f64, f64)>,
}

impl Filter {
    pub fn matches(&self, s: &System) -> bool {
        if !self.kind.is_empty() && s.kind != self.kind {
            return false;
        }
        if self.fire > 0 && s.fire_minutes() < self.fire {
            return false;
        }
        if let Some(rw) = self.rw {
            if s.rw.is_none_or(|x| x < rw) {
                return false;
            }
        }
        if let Some(t) = self.thickness {
            if s.layers_mm() > t + 1e-6 {
                return false;
            }
        }
        if !self.board.is_empty() && !s.layers.iter().any(|l| l.1 == self.board) {
            return false;
        }
        if let Some(h) = self.height {
            if s.h_a.or(s.h_max).is_none_or(|x| x < h) {
                return false;
            }
        }
        if self.damp && !matches!(s.humidity.as_deref(), Some("damp" | "wet" | "extremelywet")) {
            return false;
        }
        if let Some((pb, kv)) = self.xray {
            match xray_needed(pb, kv) {
                Some(n) if s.xray_boards() >= n => {}
                _ => return false,
            }
        }
        let t = self.text.trim().to_lowercase();
        if !t.is_empty() {
            let hay = format!("{} {} {}", s.label(), s.about, s.boards_summary()).to_lowercase();
            if !t.split_whitespace().all(|w| hay.contains(w)) {
                return false;
            }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_system_is_whole_and_known() {
        let all = built_in();
        assert!(all.len() > 800, "{}", all.len());
        for s in all {
            s.check().unwrap();
        }
        let mut ids: Vec<&str> = all.iter().map(|s| s.id.as_str()).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), all.len());
    }

    /// The maker's 3.40.03 XR: R-CW 100, 1× X-Ray 12,5 each face, 100 mm
    /// of wool of at least 15 kg/m³, EI 30.
    #[test]
    fn the_xray_partition_is_the_makers() {
        let s = built_in().iter().find(|s| s.code == "3.40.03 XR").unwrap();
        assert_eq!(s.fire, "EI 30");
        assert_eq!(s.xray_boards(), 2);
        let mm: Vec<f64> = s.layers.iter().map(|l| l.0).collect();
        assert_eq!(mm, [12.5, 100.0, 12.5]);
        assert_eq!(s.layers[1].1, "isover-akuplat");
        assert_eq!(s.boards_summary(), "X-Ray 12,5 / 100 / X-Ray 12,5");
    }

    /// The brochure's example: 1,5 mm Pb at 80 kV takes 2 boards; its
    /// table's 2 mm at 125 kV 5 boards; 4 mm at 60 kV it gives none.
    #[test]
    fn xray_boards_follow_the_makers_table() {
        assert_eq!(xray_needed(1.5, 80.0), Some(2));
        assert_eq!(xray_needed(2.0, 125.0), Some(5));
        assert_eq!(xray_needed(1.2, 100.0), Some(3));
        assert_eq!(xray_needed(4.0, 60.0), None);
        assert_eq!(xray_needed(1.0, 20.0), None);
        // between columns the worse of the two: 1,5 mm at 75 kV
        assert_eq!(xray_needed(1.5, 75.0), Some(3));
        assert_eq!(xray_reach(2, 80.0), Some(1.5));
        assert_eq!(xray_reach(4, 125.0), Some(1.5));
        assert_eq!(xray_reach(6, 60.0), Some(3.5));
        assert_eq!(xray_reach(1, 80.0), None);
    }

    #[test]
    fn a_system_goes_into_a_project_once() {
        let mut doc = crate::Document::new();
        let s = built_in().iter().find(|s| s.code == "3.40.06 XR").unwrap();
        let (tx, id) = add_to_project(doc.model(), s);
        doc.commit(tx).unwrap();
        let m = doc.model();
        let ElementKind::Assembly(a) = &m.get(id).unwrap().kind else {
            panic!()
        };
        assert_eq!(a.fire_resistance, "EI 120");
        assert_eq!(a.layers.len(), 5);
        assert!((a.total() - 0.15).abs() < 1e-9);
        // one material for the four boards, one for the wool
        assert_eq!(crate::library::materials(m).len(), 2);
        assert_eq!(crate::types::types(m).len(), 1);
        let (again, same) = add_to_project(m, s);
        assert!(again.ops.is_empty());
        assert_eq!(same, id);
    }

    #[test]
    fn the_filter_finds_xray_partitions_for_a_requirement() {
        let f = Filter {
            kind: "partition".into(),
            xray: Some((2.0, 125.0)),
            ..Default::default()
        };
        let found: Vec<String> = built_in()
            .iter()
            .filter(|s| f.matches(s))
            .map(|s| s.code.clone())
            .collect();
        assert!(found.iter().all(|c| c.contains("XR")), "{found:?}");
        assert!(found.iter().any(|c| c.starts_with("3.40.10")), "{found:?}");
    }
}
