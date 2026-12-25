//! Statics prepared ahead of the Eurocodes (George 2026-12-03: "zatiaľ
//! nemám kúpené normy, takže nejakú prípravu by som potreboval na
//! jednotlivé nástroje spraviť, ktoré sa potom doplnia presnými výpočtami
//! z noriem").
//!
//! What is here needs no norm: the self-weight of each build-up from its
//! layers' densities, the snow on the ground from the roofers' rules (CSS
//! Pokrývačské pravidlá 01/2026, taken by George 2026-11-27), and the way
//! the loads run down the building: each point of a floor slab or a roof
//! to its nearest support (the 45° envelope of the textbooks for a
//! rectangle), each wall's load onto the wall or footing under it, the
//! load over each opening onto its lintel. The values are characteristic,
//! by load case.
//!
//! What the norms give is read from the project's norm tables
//! ([`TABLES`]), whose values George types from the standards when he has
//! them: γ and ψ (STN EN 1990), the imposed loads by category (STN EN
//! 1991-1-1), μ, Ce and Ct for snow on a roof (STN EN 1991-1-3), the
//! materials' strengths (STN EN 338, STN EN 1992-1-1)… An empty cell is
//! "doplní sa z normy": whatever needs it is left out and says so, never
//! guessed.

use creabim_core::assembly;
use creabim_core::fireparams::{self, ParamTable};
use creabim_core::framing;
use creabim_core::masonry;
use creabim_core::members::RoofShape;
use creabim_core::polygon;
use creabim_core::reno;
use creabim_core::results::{CalcValue as V, ResultSet, Unit};
use creabim_core::truss;
use creabim_core::{ElementId, ElementKind, Model};
use glam::DVec2;

use crate::wind;
use serde::{Deserialize, Serialize};

/// Standard gravity, m/s²: kg/m³ to N/m³.
pub const GRAVITY: f64 = 9.81;

// ----------------------------------------------------------- norm tables

/// STN EN 1990 (NA) partial factors and the combination expression.
pub const T_COMBINATION: &str = "stat_combination";
/// STN EN 1990 tab. A1.1 (NA): ψ0, ψ1, ψ2 by action.
pub const T_PSI: &str = "stat_psi";
/// STN EN 1991-1-1 tab. 6.1/6.2 (NA): imposed loads by category.
pub const T_IMPOSED: &str = "stat_imposed";
/// STN EN 1991-1-1 6.3.1.2(8): movable partitions as an imposed load.
pub const T_PARTITIONS: &str = "stat_partitions";
/// STN EN 1991-1-3 tab. 5.2: μ1 by the roof's pitch.
pub const T_SNOW_SHAPE: &str = "stat_snow_shape";
/// STN EN 1991-1-3 tab. 5.1, 5.2(8): Ce and Ct.
pub const T_SNOW_EXPOSURE: &str = "stat_snow_exposure";
/// STN EN 1991-1-4 tab. 4.1 (NA): terrain categories.
pub const T_WIND_TERRAIN: &str = "stat_wind_terrain";
/// STN EN 1991-1-4 4.2 (NA): cdir, cseason, air density.
pub const T_WIND_BASIC: &str = "stat_wind_basic";
/// STN EN 338 tab. 1: softwood strength classes.
pub const T_TIMBER: &str = "stat_timber";
/// STN EN 1995-1-1 tab. 3.1: kmod.
pub const T_TIMBER_KMOD: &str = "stat_timber_kmod";
/// STN EN 1995-1-1 tab. 2.3 (NA): γM.
pub const T_TIMBER_GAMMA: &str = "stat_timber_gamma";
/// STN EN 1995-1-1 tab. 3.2: kdef.
pub const T_TIMBER_KDEF: &str = "stat_timber_kdef";
/// STN EN 1995-1-1 tab. 7.2 (NA): deflection limits as span divisors.
pub const T_TIMBER_DEFLECTION: &str = "stat_timber_deflection";
/// STN EN 1995-1-1 tab. 2.2 (NA): load-duration class of each action.
pub const T_TIMBER_DURATION: &str = "stat_timber_duration";
/// Wood-based panels of a floor deck (OSB): their bending moduli
/// (STN EN 12369-1, tab. 1), for a timber floor's stiffness across its
/// joists (vibration, STN EN 1995-1-1, 7.3.3).
pub const T_WOOD_PANELS: &str = "stat_wood_panels";
/// STN EN 1992-1-1 tab. 3.1: concrete classes.
pub const T_CONCRETE: &str = "stat_concrete";
/// STN EN 1992-1-1 2.4.2.4, 3.1.6 (NA): γc, γs, αcc, αct.
pub const T_CONCRETE_GAMMA: &str = "stat_concrete_gamma";
/// STN EN 1992-1-1 3.2, annex C: reinforcing steel.
pub const T_REBAR: &str = "stat_rebar";
/// STN EN 1992-1-1 4.4.1 (NA): concrete cover by exposure class.
pub const T_CONCRETE_COVER: &str = "stat_concrete_cover";

/// The roofers' rules George took for snow and wind (CSS 01/2026).
pub const T_SNOW_ZONES: &str = "snow_zones";
pub const T_WIND_ZONES: &str = "wind_zones";
/// Cesl of the regions of exceptional snow, STN EN 1991-1-3/NA1, tab.
/// NA.3 (map C.15-NA): sAd = Cesl·sk.
pub const T_SNOW_EXCEPTIONAL: &str = "snow_exceptional";
/// ψ1 and ψ2 of the snow by the altitude, STN EN 1991-1-3/NA1, NA.2.10.
pub const T_SNOW_PSI: &str = "stat_snow_psi";
/// The snow and wind on frames of single-storey halls with light roofs,
/// STN EN 1991-1-3/NA1, NA.2.10.
pub const T_SNOW_LIGHT: &str = "stat_snow_light_roof";
/// The accidental combination of STN EN 1990 (6.4.3.3, tab. A1.3 + NA).
pub const T_ACCIDENTAL: &str = "stat_accidental";
pub const T_ROOF_LOADS: &str = "roof_loads";

/// Every table the statics reads.
pub const TABLES: [&str; 36] = [
    T_COMBINATION,
    T_PSI,
    T_IMPOSED,
    T_PARTITIONS,
    T_SNOW_SHAPE,
    T_SNOW_EXPOSURE,
    T_WIND_TERRAIN,
    T_WIND_BASIC,
    T_TIMBER,
    T_TIMBER_KMOD,
    T_TIMBER_GAMMA,
    T_TIMBER_KDEF,
    T_TIMBER_DEFLECTION,
    T_TIMBER_DURATION,
    T_WOOD_PANELS,
    T_CONCRETE,
    T_CONCRETE_GAMMA,
    T_REBAR,
    T_CONCRETE_COVER,
    T_SNOW_ZONES,
    T_SNOW_EXCEPTIONAL,
    T_SNOW_PSI,
    T_SNOW_LIGHT,
    T_ACCIDENTAL,
    T_WIND_ZONES,
    T_ROOF_LOADS,
    crate::roofcheck::T_TIMBER_COEF,
    crate::steelframe::T_STEEL,
    wind::T_CPE_WALLS,
    wind::T_CPE_FLAT,
    wind::T_CPE_MONO0,
    wind::T_CPE_MONO180,
    wind::T_CPE_MONO90,
    wind::T_CPE_DUO0,
    wind::T_CPE_DUO90,
    wind::T_CPE_HIP,
];

/// The tables to fill from the norms, with their rows' keys and every
/// value empty: the file George fills in (pbs/statika-parametre.tsv).
/// The keys name the norm's symbols and categories; nothing here is a
/// value of a norm.
pub fn template() -> Vec<ParamTable> {
    fn t(id: &str, norm: &str, columns: &[&str], keys: &[(&str, &str)]) -> ParamTable {
        let rows = keys
            .iter()
            .map(|(k, text)| {
                let mut r = vec![String::new(); columns.len()];
                r[0] = k.to_string();
                if let Some(i) = columns.iter().position(|c| *c == "text") {
                    r[i] = text.to_string();
                }
                r
            })
            .collect();
        ParamTable {
            id: id.into(),
            norm: norm.into(),
            edition: String::new(),
            columns: columns.iter().map(|c| c.to_string()).collect(),
            rows,
            changed: vec![],
        }
    }
    let classes: Vec<(&str, &str)> = [
        "C14", "C16", "C18", "C20", "C22", "C24", "C27", "C30", "C35", "C40", "C45", "C50",
    ]
    .iter()
    .map(|c| (*c, ""))
    .collect();
    let concrete: Vec<(&str, &str)> = [
        "C12/15", "C16/20", "C20/25", "C25/30", "C30/37", "C35/45", "C40/50", "C45/55", "C50/60",
    ]
    .iter()
    .map(|c| (*c, ""))
    .collect();
    let mut out = vec![
        t(
            T_COMBINATION,
            "STN EN 1990 + NA, tab. A1.2(B)",
            &["key", "value", "text"],
            &[
                ("gamma_G_sup", "γG,sup stále zaťaženie nepriaznivé"),
                ("gamma_G_inf", "γG,inf stále zaťaženie priaznivé"),
                ("gamma_Q", "γQ premenné zaťaženie"),
                ("xi", "ξ redukčný súčiniteľ pre 6.10b"),
                ("expression", "výraz kombinácie: 6.10 alebo 6.10ab"),
            ],
        ),
        t(
            T_PSI,
            "STN EN 1990 + NA, tab. A1.1",
            &["key", "psi0", "psi1", "psi2", "text"],
            &[
                ("A", "kategória A obytné plochy"),
                ("B", "kategória B kancelárske plochy"),
                ("C", "kategória C zhromažďovacie plochy"),
                ("D", "kategória D obchodné plochy"),
                ("E", "kategória E skladovacie plochy"),
                ("F", "kategória F dopravné plochy, vozidlo ≤ 30 kN"),
                ("G", "kategória G dopravné plochy, 30–160 kN"),
                ("H", "kategória H strechy"),
                ("snow_up_to_1000", "sneh, nadmorská výška ≤ 1000 m"),
                ("snow_above_1000", "sneh, nadmorská výška > 1000 m"),
                ("wind", "vietor"),
                ("temperature", "teplota (nie pri požiari)"),
            ],
        ),
        t(
            T_IMPOSED,
            "STN EN 1991-1-1 + NA, tab. 6.1, 6.2",
            &["key", "qk", "Qk", "psi", "text"],
            &[
                ("A_floor", "A stropy obytných budov"),
                ("A_stairs", "A schodiská"),
                ("A_balcony", "A balkóny"),
                ("B", "B kancelárske plochy"),
                ("C1", "C1 plochy so stolmi"),
                ("C2", "C2 plochy s pevnými sedadlami"),
                ("C3", "C3 plochy bez prekážok pohybu osôb"),
                ("C4", "C4 plochy pre telesné cvičenie"),
                ("C5", "C5 plochy pre veľké zhromaždenia"),
                ("D1", "D1 maloobchod"),
                ("D2", "D2 obchodné domy"),
                ("E1", "E1 sklady"),
            ],
        ),
        t(
            T_PARTITIONS,
            "STN EN 1991-1-1 + NA, 6.3.1.2(8)",
            &["key", "up_to", "qk", "text"],
            &[
                ("1", "do vlastnej tiaže priečky [kN/m] → qk [kN/m²]"),
                ("2", ""),
                ("3", ""),
            ],
        ),
        t(
            T_SNOW_SHAPE,
            "STN EN 1991-1-3 + NA, tab. 5.2",
            &[
                "key",
                "alpha_from",
                "alpha_to",
                "mu1_from",
                "mu1_to",
                "text",
            ],
            &[
                (
                    "1",
                    "sklon od – do [°], μ1 na začiatku a na konci intervalu",
                ),
                ("2", ""),
                ("3", ""),
            ],
        ),
        t(
            T_SNOW_EXPOSURE,
            "STN EN 1991-1-3 + NA, tab. 5.1, 5.2(8)",
            &["key", "value", "text"],
            &[
                ("Ce_normal", "Ce normálna krajina"),
                ("Ce_windswept", "Ce krajina vystavená vetru"),
                ("Ce_sheltered", "Ce chránená krajina"),
                ("Ct", "Ct tepelný súčiniteľ"),
            ],
        ),
        t(
            T_SNOW_PSI,
            "STN EN 1991-1-3/NA1, NA.2.10",
            &["key", "value", "text"],
            &[
                ("psi1_coef", "ψ1 = coef·√(1 − (A0 − A)²/A0²): coef"),
                ("psi1_alt", "ψ1: A0 [m n. m.]"),
                ("psi1_max", "ψ1 najviac"),
                ("psi2_coef", "ψ2 = coef·√(A/A1 − 1): coef"),
                ("psi2_alt", "ψ2: A1 [m]"),
                ("psi2_max", "ψ2 najviac"),
                ("alt_max", "platí do nadmorskej výšky [m n. m.]"),
            ],
        ),
        t(
            T_SNOW_LIGHT,
            "STN EN 1991-1-3/NA1, NA.2.10",
            &["key", "value", "text"],
            &[
                ("gamma_S", "γS sneh"),
                ("psi0_S", "ψ0 sneh"),
                ("gamma_W", "γW vietor"),
                ("psi0_W", "ψ0 vietor"),
                ("ratio", "podiel premenných zaťažení, nad ktorým platí"),
            ],
        ),
        t(
            T_ACCIDENTAL,
            "STN EN 1990 + NA, 6.4.3.3, tab. A1.3",
            &["key", "value", "text"],
            &[
                ("gamma_G", "súčiniteľ stáleho zaťaženia"),
                (
                    "lead",
                    "hlavné premenné zaťaženie so súčiniteľom: psi1 alebo psi2",
                ),
            ],
        ),
        t(
            T_WIND_TERRAIN,
            "STN EN 1991-1-4 + NA, tab. 4.1",
            &["key", "z0", "zmin", "text"],
            &[
                ("0", "kategória terénu 0"),
                ("I", "kategória terénu I"),
                ("II", "kategória terénu II"),
                ("III", "kategória terénu III"),
                ("IV", "kategória terénu IV"),
            ],
        ),
        t(
            T_WIND_BASIC,
            "STN EN 1991-1-4 + NA, 4.2, 4.5",
            &["key", "value", "text"],
            &[
                ("cdir", "súčiniteľ smeru vetra"),
                ("cseason", "súčiniteľ ročného obdobia"),
                ("rho_air", "hustota vzduchu [kg/m³]"),
                ("co", "súčiniteľ orografie"),
            ],
        ),
        t(
            T_TIMBER,
            "STN EN 338, tab. 1",
            &[
                "key", "fm_k", "ft0_k", "ft90_k", "fc0_k", "fc90_k", "fv_k", "E0_mean", "E0_05",
                "E90_mean", "G_mean", "rho_k", "rho_mean",
            ],
            &classes,
        ),
        t(
            T_TIMBER_KMOD,
            "STN EN 1995-1-1, tab. 3.1",
            &[
                "key",
                "permanent",
                "long",
                "medium",
                "short",
                "instantaneous",
                "text",
            ],
            &[
                ("solid_1", "rastlé drevo, trieda prostredia 1"),
                ("solid_2", "rastlé drevo, trieda prostredia 2"),
                ("solid_3", "rastlé drevo, trieda prostredia 3"),
                ("glulam_1", "lepené lamelové drevo, trieda prostredia 1"),
                ("glulam_2", "lepené lamelové drevo, trieda prostredia 2"),
                ("glulam_3", "lepené lamelové drevo, trieda prostredia 3"),
            ],
        ),
        t(
            T_TIMBER_GAMMA,
            "STN EN 1995-1-1 + NA, tab. 2.3",
            &["key", "value", "text"],
            &[
                ("solid", "γM rastlé drevo"),
                ("glulam", "γM lepené lamelové drevo"),
                ("connections", "γM spoje"),
                ("accidental", "γM mimoriadna kombinácia"),
                ("fire", "γM,fi požiar (STN EN 1995-1-2 + NA)"),
            ],
        ),
        t(
            T_TIMBER_KDEF,
            "STN EN 1995-1-1, tab. 3.2",
            &["key", "value", "text"],
            &[
                ("solid_1", "kdef rastlé drevo, trieda prostredia 1"),
                ("solid_2", "kdef rastlé drevo, trieda prostredia 2"),
                ("solid_3", "kdef rastlé drevo, trieda prostredia 3"),
            ],
        ),
        t(
            T_TIMBER_DEFLECTION,
            "STN EN 1995-1-1 + NA, tab. 7.2",
            &["key", "w_inst", "w_net_fin", "w_fin", "text"],
            &[
                ("beam", "nosník na dvoch podperách: l / hodnota"),
                ("roof_member", "prvky krovov – väznice, krokvy: l / hodnota"),
                ("cantilever", "konzola: l / hodnota"),
            ],
        ),
        t(
            T_TIMBER_DURATION,
            "STN EN 1995-1-1 + NA, tab. 2.2",
            &["key", "class", "text"],
            &[
                (
                    "G",
                    "stále zaťaženie: permanent / long / medium / short / instantaneous",
                ),
                ("Q", "úžitkové zaťaženie"),
                ("S", "sneh"),
                ("W", "vietor"),
            ],
        ),
        t(
            T_WOOD_PANELS,
            "STN EN 12369-1, tab. 2, 3",
            &["key", "Em_0", "Em_90", "t_min", "t_max", "text"],
            &[
                (
                    "osb2",
                    "OSB/2: Em,0 / Em,90 [MPa] (ohyb, hlavná os / kolmo)",
                ),
                ("osb3", "OSB/3: Em,0 / Em,90 [MPa]"),
                ("osb4", "OSB/4: Em,0 / Em,90 [MPa]"),
            ],
        ),
        t(
            T_CONCRETE,
            "STN EN 1992-1-1, tab. 3.1",
            &["key", "fck", "fck_cube", "fcm", "fctm", "Ecm", "text"],
            &concrete,
        ),
        t(
            T_CONCRETE_GAMMA,
            "STN EN 1992-1-1 + NA, 2.4.2.4, 3.1.6",
            &["key", "value", "text"],
            &[
                ("gamma_c", "γc betón"),
                ("gamma_s", "γs betonárska výstuž"),
                ("alpha_cc", "αcc"),
                ("alpha_ct", "αct"),
            ],
        ),
        t(
            T_REBAR,
            "STN EN 1992-1-1, 3.2, príloha C",
            &["key", "fyk", "Es", "text"],
            &[("B500B", "")],
        ),
        t(
            T_CONCRETE_COVER,
            "STN EN 1992-1-1 + NA, tab. 4.4N",
            &["key", "cmin_dur", "delta_c_dev", "text"],
            &[("XC1", ""), ("XC2", ""), ("XC3", ""), ("XC4", "")],
        ),
        crate::roofcheck::coef_template(),
        crate::steelframe::steel_template(),
    ];
    out.extend(wind_template());
    out.extend(crate::openwind::templates());
    out.extend(crate::steelcheck::templates());
    out.push(crate::jointcheck::bolt_size_template());
    out
}

/// The wind's cpe tables to fill (STN EN 1991-1-4/NA): their zones'
/// cpe,10 and cpe,1, each with the second case of the norm's cell.
fn wind_template() -> Vec<ParamTable> {
    let cols = |zones: &[&str]| -> Vec<String> {
        let mut c = vec!["key".to_string(), "alpha".to_string()];
        for z in zones {
            for s in ["10", "1", "10b", "1b"] {
                c.push(format!("{z}{s}"));
            }
        }
        c.push("text".into());
        c
    };
    let mk = |id: &str, norm: &str, zones: &[&str], keys: &[&str]| {
        let columns = cols(zones);
        ParamTable {
            id: id.into(),
            norm: norm.into(),
            edition: String::new(),
            rows: keys
                .iter()
                .map(|k| {
                    let mut r = vec![String::new(); columns.len()];
                    r[0] = k.to_string();
                    r
                })
                .collect(),
            columns,
            changed: vec![],
        }
    };
    let pos = ["a5", "a15", "a30", "a45", "a60", "a75"];
    let both = [
        "a-45", "a-30", "a-15", "a-5", "a5", "a15", "a30", "a45", "a60", "a75",
    ];
    vec![
        mk(
            wind::T_CPE_WALLS,
            "STN EN 1991-1-4, tab. 7.1 (NA.2.26), key h/d",
            &["A", "B", "C", "D", "E"],
            &["a5", "a1", "a0.25"],
        ),
        mk(
            wind::T_CPE_FLAT,
            "STN EN 1991-1-4/NA, tab. 7.2/NA",
            &["F", "G", "H", "I"],
            &["sharp"],
        ),
        mk(
            wind::T_CPE_MONO0,
            "STN EN 1991-1-4/NA, tab. 7.3a/NA, θ = 0°",
            &["F", "G", "H"],
            &pos,
        ),
        mk(
            wind::T_CPE_MONO180,
            "STN EN 1991-1-4/NA, tab. 7.3a/NA, θ = 180°",
            &["F", "G", "H"],
            &pos,
        ),
        mk(
            wind::T_CPE_MONO90,
            "STN EN 1991-1-4/NA, tab. 7.3b/NA, θ = 90°",
            &["Fup", "Flow", "G", "H", "I"],
            &pos,
        ),
        mk(
            wind::T_CPE_DUO0,
            "STN EN 1991-1-4/NA, tab. 7.4a/NA, θ = 0°",
            &["F", "G", "H", "I", "J"],
            &both,
        ),
        mk(
            wind::T_CPE_DUO90,
            "STN EN 1991-1-4/NA, tab. 7.4b/NA, θ = 90°",
            &["F", "G", "H", "I"],
            &both,
        ),
        mk(
            wind::T_CPE_HIP,
            "STN EN 1991-1-4/NA, tab. 7.5/NA",
            &["F", "G", "H", "I", "J", "K", "L", "M", "N"],
            &both,
        ),
    ]
}

/// A project's tables for the statics: the application's with the
/// project's own over them, but where a statics table of the project's
/// has a cell empty (a copy of the empty template, saved before the
/// values came from the norms) the application's value of that row and
/// column stays.
pub fn project_tables(own: &[ParamTable]) -> Vec<ParamTable> {
    let mut all = fireparams::effective(own);
    let app = fireparams::app_tables();
    for t in all.iter_mut().filter(|t| t.id.starts_with("stat_")) {
        let Some(a) = app.iter().find(|a| a.id == t.id) else {
            continue;
        };
        let cols = t.columns.clone();
        for r in t.rows.iter_mut() {
            let Some(key) = r.first().cloned() else {
                continue;
            };
            for (i, c) in cols.iter().enumerate().skip(1) {
                if r.get(i).is_some_and(|v| v.trim().is_empty()) {
                    let v = a.cell(&key, c);
                    if !v.trim().is_empty() {
                        r[i] = v.to_string();
                    }
                }
            }
        }
        // rows the application's table has and the project's lacks
        for ar in &a.rows {
            if !t.rows.iter().any(|r| r.first() == ar.first()) {
                let row = cols
                    .iter()
                    .map(|c| {
                        a.column(c)
                            .and_then(|i| ar.get(i))
                            .cloned()
                            .unwrap_or_default()
                    })
                    .collect();
                t.rows.push(row);
            }
        }
    }
    all
}

/// A number of table `id`, row `key`, column `col`; none while the cell
/// is empty (doplní sa z normy).
pub fn value(tables: &[ParamTable], id: &str, key: &str, col: &str) -> Option<f64> {
    let found = tables
        .iter()
        .find(|t| t.id == id)
        .and_then(|t| fireparams::number(t.cell(key, col)));
    // glued laminated timber (GL24h…) has its own table of the same
    // columns: a timber class not among the solid ones is looked up there
    // (George 2026-12-20)
    if found.is_none() && id == T_TIMBER {
        let t = tables.iter().find(|t| t.id == T_GLULAM)?;
        return fireparams::number(t.cell(key, col));
    }
    found
}

/// The strength classes of glued laminated timber (EN 1194 / EN 14080),
/// columns as [`T_TIMBER`]'s.
pub const T_GLULAM: &str = "stat_glulam";

/// The rows of table `id` as (key, text) for a choice.
pub fn keys(tables: &[ParamTable], id: &str) -> Vec<(String, String)> {
    let Some(t) = tables.iter().find(|t| t.id == id) else {
        return vec![];
    };
    let text = t.column("text");
    t.rows
        .iter()
        .map(|r| {
            (
                r[0].clone(),
                text.and_then(|i| r.get(i)).cloned().unwrap_or_default(),
            )
        })
        .collect()
}

/// Which of the statics' norm tables still have an empty value, by the
/// table's norm: what the window lists as "doplní sa z normy".
pub fn missing(tables: &[ParamTable]) -> Vec<(String, String, usize)> {
    let mut out = vec![];
    for id in TABLES {
        let Some(t) = tables.iter().find(|t| t.id == id) else {
            if id.starts_with("stat_") {
                out.push((id.to_string(), String::new(), usize::MAX));
            }
            continue;
        };
        let text = t.column("text");
        let empty = t
            .rows
            .iter()
            .map(|r| {
                r.iter()
                    .enumerate()
                    .skip(1)
                    .filter(|(i, c)| Some(*i) != text && c.trim().is_empty())
                    // the wind's second cases are empty where the norm
                    // gives one value
                    .filter(|(i, _)| {
                        !(t.id.starts_with("stat_wind_cpe")
                            && t.columns.get(*i).is_some_and(|c| c.ends_with('b')))
                    })
                    .count()
            })
            .sum::<usize>();
        if empty > 0 {
            out.push((t.id.clone(), t.norm.clone(), empty));
        }
    }
    out
}

// -------------------------------------------------------------- settings

/// What the designer sets for the statics of the project, kept with its
/// written results.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// The snow zone (snehová oblasť) from the map, a key of
    /// [`T_SNOW_ZONES`]; empty none.
    pub snow_zone: String,
    /// The region of exceptional snow from the map C.15-NA, a key of
    /// [`T_SNOW_EXCEPTIONAL`]; [`NO_REGION`] where the map has none,
    /// empty not set yet.
    pub snow_region: String,
    /// The wind zone, a key of [`T_WIND_ZONES`]; empty none.
    pub wind_zone: String,
    /// Height above sea level of the site, m; none takes the project's.
    pub altitude: Option<f64>,
    /// The site for Ce: a key of [`T_SNOW_EXPOSURE`].
    pub exposure: String,
    /// The terrain category, a key of [`T_WIND_TERRAIN`].
    pub terrain: String,
    /// Snow guards (or parapets) keep the snow on the roofs: μ1 as on a
    /// flat roof whatever the pitch (George 2026-12-06, after FINE).
    pub snow_guards: bool,
    /// The roofing when the roof's build-up has no layer of it: a key of
    /// [`T_ROOF_LOADS`] (kN/m² of the slope); empty none.
    pub roofing: String,
    /// The imposed load of rooms with none set, a key of [`T_IMPOSED`].
    pub default_use: String,
    /// The service class of timber (trieda prostredia) 1–3.
    pub service_class: u8,
    /// The exposure class of concrete (XC1…), for its cover.
    pub concrete_exposure: String,
    /// Concrete class of RC lintels and footings, a key of [`T_CONCRETE`].
    pub concrete: String,
    /// The ground's design bearing resistance from the geological survey,
    /// kPa (kN/m²): given, it stands in for the one STN 73 1001 computes
    /// from the soil's parameters.
    pub ground_rd: Option<f64>,
    /// The ground under the footings, from the geological survey (STN 73
    /// 1001, George 2026-12-12).
    pub soil: crate::foundation::Soil,
    /// The stirrups' diameter of RC lintels, mm (George 2026-12-08: most
    /// often Ø8).
    pub stirrup: f64,
    /// The least diameter of the longitudinal bars of RC lintels and ring
    /// beams, mm: STN EN 1992-1-1 and its SK NA set none for beams, so by
    /// default the calculation alone picks them (George 2026-12-10: "len
    /// podľa výpočtu"); a designer may set more.
    pub bar_min: f64,
    /// The concrete's largest aggregate dg, mm: the bars' clear spacing
    /// dg + k2 (8.2(2)).
    pub aggregate: f64,
    /// A walkable and storage strip on the trusses' bottom chords, in
    /// the middle of each common and girder truss (George 2026-12-10:
    /// "ak bude v strede väzníka pochôdzna časť a úložný priestor na
    /// šírku 1,85 m"): its width, m (0: none).
    pub attic_width: f64,
    /// Its imposed load: a key of [`T_IMPOSED`], or a value typed, kN/m².
    pub attic_use: String,
    pub attic_qk: Option<f64>,
    /// Its floor's own weight (boards on the chords), kN/m².
    pub attic_g: f64,
    /// RC columns (George 2026-12-10): the exposure class of a column
    /// standing outside the walls (a porch's: XC3, sheltered from rain),
    /// the relative humidity round columns in walls and outside, %, the
    /// concrete's age when loaded, days, and the cement's class (S, N, R)
    /// for creep (STN EN 1992-1-1, annex B); a column's foot fixed in its
    /// pad (else hinged).
    pub col_exposure_out: String,
    pub col_rh_in: f64,
    pub col_rh_out: f64,
    pub col_t0: f64,
    pub col_cement: String,
    pub col_base_fixed: bool,
    /// A timber floor's ceiling under its joists is plastered: the
    /// deflection limits of SK NA tab. 7.2 "stropy s omietkou"
    /// (floor_plaster), else "bez omietky" (floor_no_plaster).
    pub floor_plaster: bool,
    /// The vibration of a residential timber floor (STN EN 1995-1-1,
    /// 7.3.3): the limit a, mm/kN, chosen by the designer in the
    /// recommended range of fig. 7.2 (b follows from its curve), and the
    /// floor's plate stiffness across the joists (EI)b, kNm²/m (the deck),
    /// none until typed.
    pub vib_a: f64,
    pub floor_ei_b: Option<f64>,
    /// The deck the stiffness (EI)b comes from: "" typed (floor_ei_b),
    /// "boards" (solid timber boards of deck_grade), "osb2"/"osb3"/
    /// "osb4" (a key of [`T_WOOD_PANELS`]); its thickness, mm. Laid with
    /// the boards' grain / the panels' major axis across the joists.
    pub deck_kind: String,
    pub deck_grade: String,
    pub deck_t: f64,
    /// The structure stands already and is assessed, not designed: its
    /// elements by the equations (6.10a) and (6.10b) of STN EN 1990 (STN
    /// EN 1990/NA1/Z1:2024, NA.2.4; George 2026-12-23), see [`Assessment`].
    pub existing: bool,
    /// Grid step the slabs are sampled at, m.
    pub step: f64,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            snow_zone: String::new(),
            snow_region: String::new(),
            wind_zone: String::new(),
            altitude: None,
            exposure: "Ce_normal".into(),
            terrain: String::new(),
            snow_guards: false,
            roofing: String::new(),
            default_use: "A_floor".into(),
            service_class: 1,
            concrete_exposure: "XC1".into(),
            concrete: "C20/25".into(),
            ground_rd: None,
            soil: crate::foundation::Soil::default(),
            stirrup: 8.0,
            bar_min: 8.0,
            aggregate: 16.0,
            attic_width: 0.0,
            attic_use: "A_floor".into(),
            attic_qk: None,
            attic_g: 0.0,
            col_exposure_out: "XC3".into(),
            col_rh_in: 50.0,
            col_rh_out: 80.0,
            col_t0: 28.0,
            col_cement: "N".into(),
            col_base_fixed: false,
            floor_plaster: false,
            vib_a: 1.5,
            floor_ei_b: None,
            deck_kind: String::new(),
            deck_grade: "C24".into(),
            deck_t: 22.0,
            existing: false,
            step: 0.1,
        }
    }
}

impl Settings {
    /// The settings for a member still to be made (a proposed size): a new
    /// one, by the equation of new structures.
    pub fn for_new(&self) -> Settings {
        Settings {
            existing: false,
            ..self.clone()
        }
    }
}

/// Which equation of STN EN 1990, 6.4.3.2 each element is checked by. The
/// SK annex (NA1/Z1:2024, NA.2.4) takes (6.10), and (6.10a) with (6.10b)
/// where an existing structure is assessed: with [`Settings::existing`]
/// that is every element, or in a renovation ([`reno::in_use`]) only those
/// that stand now – what is built new stays by (6.10).
pub struct Assessment<'a> {
    model: &'a Model,
    tables: &'a [ParamTable],
    /// The tables with the equations of existing structures; none when
    /// nothing is assessed as existing.
    old: Option<Vec<ParamTable>>,
    /// Only the elements marked as standing now.
    staged: bool,
}

impl<'a> Assessment<'a> {
    pub fn new(model: &'a Model, tables: &'a [ParamTable], s: &Settings) -> Self {
        let old = s.existing.then(|| {
            let mut out = tables.to_vec();
            if let Some(t) = out.iter_mut().find(|t| t.id == T_COMBINATION) {
                if let Some(i) = t.column("value") {
                    for r in t.rows.iter_mut().filter(|r| r[0] == "expression") {
                        if let Some(c) = r.get_mut(i) {
                            *c = "6.10ab".into();
                        }
                    }
                }
            }
            out
        });
        Self {
            model,
            tables,
            old,
            staged: s.existing && reno::in_use(model),
        }
    }

    /// Is the element assessed as an existing one?
    pub fn existing(&self, id: ElementId) -> bool {
        self.old.is_some()
            && (!self.staged || self.model.get(id).is_some_and(|e| !reno::state(e).is_new()))
    }

    /// Are they all existing? A frame with one new member is a new one, on
    /// the safe side: (6.10) never gives less than (6.10a) and (6.10b).
    pub fn all_existing(&self, ids: impl IntoIterator<Item = ElementId>) -> bool {
        self.old.is_some() && ids.into_iter().all(|id| self.existing(id))
    }

    /// The tables an existing (or new) element is checked with.
    pub fn pick(&self, existing: bool) -> &[ParamTable] {
        match &self.old {
            Some(t) if existing => t,
            _ => self.tables,
        }
    }

    /// The tables this element is checked with.
    pub fn tables(&self, id: ElementId) -> &[ParamTable] {
        self.pick(self.existing(id))
    }

    /// What to say of an element (or frame) checked so; none while the
    /// project assesses nothing as existing.
    pub fn note(&self, existing: bool) -> Option<String> {
        self.old.as_ref()?;
        Some(
            if existing {
                "existujúca konštrukcia: kombinácie podľa rovníc (6.10a) a (6.10b) – STN EN 1990/NA1/Z1:2024, NA.2.4"
            } else {
                "nová konštrukcia (alebo jej časť je nová): kombinácie podľa rovnice, ktorá platí pre nové konštrukcie – STN EN 1990/NA1/Z1:2024, NA.2.4"
            }
            .into(),
        )
    }
}

/// The equation of the ultimate combinations set in the tables, as it is
/// written: "6.10", "6.10a/b".
pub fn equation(tables: &[ParamTable]) -> &'static str {
    let ab = tables
        .iter()
        .find(|t| t.id == T_COMBINATION)
        .is_some_and(|t| t.cell("expression", "value").trim() == "6.10ab");
    if ab {
        "6.10a/b"
    } else {
        "6.10"
    }
}

// ----------------------------------------------------------------- loads

/// Characteristic loads by case. None is a value a norm table has not
/// given yet.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Load {
    /// Permanent (stále): self-weight of everything built.
    pub g: f64,
    /// Imposed (úžitkové), with movable partitions.
    pub q: Option<f64>,
    /// Snow.
    pub s: Option<f64>,
}

impl Load {
    pub const ZERO: Load = Load {
        g: 0.0,
        q: Some(0.0),
        s: Some(0.0),
    };

    pub fn scaled(self, k: f64) -> Load {
        Load {
            g: self.g * k,
            q: self.q.map(|v| v * k),
            s: self.s.map(|v| v * k),
        }
    }

    pub fn plus(self, o: Load) -> Load {
        Load {
            g: self.g + o.g,
            q: self.q.zip(o.q).map(|(a, b)| a + b),
            s: self.s.zip(o.s).map(|(a, b)| a + b),
        }
    }

    /// The design value (ULT) by STN EN 1990 with γ and ψ from the
    /// tables: none while any is empty. `cat` is the imposed load's
    /// category for its ψ0 ("A"), `snow` the snow's ψ row.
    pub fn design(&self, tables: &[ParamTable], cat: &str, snow: &str) -> Option<f64> {
        let c = |k: &str| value(tables, T_COMBINATION, k, "value");
        let t = tables.iter().find(|t| t.id == T_COMBINATION)?;
        let expr = t.cell("expression", "value").trim().to_string();
        let (gg, gq) = (c("gamma_G_sup")?, c("gamma_Q")?);
        let (q, s) = (self.q?, self.s?);
        let p0q = value(tables, T_PSI, cat, "psi0")?;
        let p0s = value(tables, T_PSI, snow, "psi0")?;
        // each variable leading in turn, the larger governs
        let lead_q = gq * q + gq * p0s * s;
        let lead_s = gq * s + gq * p0q * q;
        match expr.as_str() {
            "6.10" => Some(gg * self.g + lead_q.max(lead_s)),
            "6.10ab" => {
                let xi = c("xi")?;
                let a = gg * self.g + gq * p0q * q + gq * p0s * s;
                let b = xi * gg * self.g + lead_q.max(lead_s);
                Some(a.max(b))
            }
            _ => None,
        }
    }
}

/// [`Settings::snow_region`] of a site where the map C.15-NA has no
/// exceptional snow.
pub const NO_REGION: &str = "0";

/// The accidental design situation of exceptional snow (STN EN 1991-1-3,
/// 4.3 + NA1; STN EN 1990, 6.4.3.3): γG·G + Cesl·S + ψ·(the others). The
/// snow on the roof is the persistent situation's times Cesl, even and
/// drifted alike.
#[derive(Clone, Debug, PartialEq)]
pub struct Accidental {
    pub region: String,
    pub cesl: f64,
    pub gamma_g: f64,
    /// ψ of the rooms' imposed load, of the wind: as the leading of the
    /// variable loads, and with another leading (ψ2).
    pub q: [f64; 2],
    pub w: [f64; 2],
}

impl Accidental {
    /// The combinations as factors of G, Q, S and the wind W: each
    /// variable load leading in turn.
    pub fn sets(&self) -> Vec<[f64; 4]> {
        let mut out = vec![[self.gamma_g, self.q[0], self.cesl, self.w[1]]];
        let wind = [self.gamma_g, self.q[1], self.cesl, self.w[0]];
        if self.w[0] > 0.0 && wind != out[0] {
            out.push(wind);
        }
        out
    }

    /// The design value of loads without wind, none while one is.
    pub fn design(&self, l: &Load) -> Option<f64> {
        Some(self.gamma_g * l.g + self.q[0] * l.q? + self.cesl * l.s?)
    }
}

/// The accidental situation of the site: `Ok(None)` where the map has no
/// exceptional snow or no snow zone is set at all, `Err` names what is
/// missing. `cat` is the imposed load's category.
pub fn accidental(
    tables: &[ParamTable],
    s: &Settings,
    cat: &str,
) -> Result<Option<Accidental>, String> {
    let region = s.snow_region.trim();
    if region == NO_REGION {
        return Ok(None);
    }
    if region.is_empty() {
        if s.snow_zone.trim().is_empty() {
            return Ok(None);
        }
        return Err(
            "región mimoriadneho snehu (mapa C.15-NA) nie je zadaný v Statika › Vstupy".into(),
        );
    }
    let need = |id: &str, k: &str, c: &str| {
        value(tables, id, k, c).ok_or_else(|| format!("{id}: {k} – doplní sa z normy"))
    };
    let lead = tables
        .iter()
        .find(|t| t.id == T_ACCIDENTAL)
        .map(|t| t.cell("lead", "value").trim().to_string())
        .filter(|l| l == "psi1" || l == "psi2")
        .ok_or_else(|| {
            format!("{T_ACCIDENTAL}: ψ hlavného premenného zaťaženia – doplní sa z normy")
        })?;
    Ok(Some(Accidental {
        region: region.into(),
        cesl: need(T_SNOW_EXCEPTIONAL, region, "Cesl")?,
        gamma_g: need(T_ACCIDENTAL, "gamma_G", "value")?,
        q: [need(T_PSI, cat, &lead)?, need(T_PSI, cat, "psi2")?],
        w: [need(T_PSI, "wind", &lead)?, need(T_PSI, "wind", "psi2")?],
    }))
}

/// The tables with some values of table `id` replaced: (row, column,
/// value).
pub fn with_values(tables: &[ParamTable], id: &str, set: &[(&str, &str, f64)]) -> Vec<ParamTable> {
    let mut out = tables.to_vec();
    if let Some(t) = out.iter_mut().find(|t| t.id == id) {
        for (key, col, v) in set {
            let Some(i) = t.column(col) else { continue };
            for r in t.rows.iter_mut().filter(|r| r[0] == *key) {
                if let Some(c) = r.get_mut(i) {
                    *c = v.to_string();
                }
            }
        }
    }
    out
}

/// One layer's or member's share of a self-weight, kN/m² (or kN/m).
#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    pub name: String,
    /// m (layers), or m² of section (members).
    pub size: f64,
    /// kN/m³.
    pub unit_weight: Option<f64>,
    pub load: f64,
}

/// The self-weight of an element's build-up per m² of its face: its
/// layers (or its one material) by their densities. Layers whose
/// material has no density are listed with none and count 0.
pub fn build_up(model: &Model, id: ElementId) -> (f64, Vec<Part>) {
    let Some(e) = model.get(id) else {
        return (0.0, vec![]);
    };
    let unit = |m: Option<ElementId>| -> (String, Option<f64>) {
        match m.and_then(|m| model.get(m)) {
            Some(me) => match &me.kind {
                ElementKind::Material(mat) => {
                    (me.name.clone(), mat.density.map(|d| d * GRAVITY / 1000.0))
                }
                _ => (me.name.clone(), None),
            },
            None => ("—".into(), None),
        }
    };
    let own = match &e.kind {
        ElementKind::Wall(w) => (w.material, w.thickness),
        ElementKind::Slab(s) => (s.material, s.thickness),
        ElementKind::Roof(r) => (r.material, r.thickness),
        ElementKind::Footing(f) => (f.material, f.thickness),
        ElementKind::Beam(b) => (b.material, b.depth),
        // a ceiling (podhľad) with only its material and thickness
        ElementKind::Ceiling(c) => (c.material, c.thickness),
        _ => (None, 0.0),
    };
    let mut parts = vec![];
    match assembly::assembly_of(model, e) {
        Some((_, asm)) => {
            for l in &asm.layers {
                if l.thickness <= 1e-9 {
                    continue;
                }
                let (name, w) = unit(l.material.or(own.0));
                if l.material.is_none() && own.0.is_none() {
                    // an air gap
                    continue;
                }
                parts.push(Part {
                    name,
                    size: l.thickness,
                    unit_weight: w,
                    load: w.unwrap_or(0.0) * l.thickness,
                });
            }
            // a ceiling's metal substructure (CD/UD, hangers...): the
            // maker's system weight less its board's (George 2026-12-08)
            if let Some(g) = asm
                .grid
                .as_deref()
                .and_then(creabim_core::ceilinggrid::system)
            {
                let kg = g.substructure_weight();
                parts.push(Part {
                    name: format!(
                        "{} – nosná konštrukcia ({} − {} kg/m²)",
                        g.name,
                        f2(g.weight),
                        f2(g.board_weight)
                    ),
                    size: 0.0,
                    unit_weight: None,
                    load: kg * GRAVITY / 1000.0,
                });
            }
        }
        None => {
            let (name, w) = unit(own.0);
            parts.push(Part {
                name,
                size: own.1,
                unit_weight: w,
                load: w.unwrap_or(0.0) * own.1,
            });
        }
    }
    // a free form: its weight as typed (over its own area), else by how
    // much more or less of it there is than its sizes give
    if let Some(f) = &e.free {
        let sum: f64 = parts.iter().map(|p| p.load).sum();
        let mut add = |name: &str, load: f64| {
            parts.push(Part {
                name: name.into(),
                size: 0.0,
                unit_weight: None,
                load,
            });
        };
        match f.data.weight {
            Some(g) => {
                let total = g * creabim_core::freeform::factors(model, e).0;
                add("Voľný tvar – tiaž zadaná ručne", total - sum);
            }
            None => {
                let k = creabim_core::freeform::weight_factor(model, e);
                if (k - 1.0).abs() > 1e-6 {
                    add("Voľný tvar – podľa objemu telesa", sum * (k - 1.0));
                }
            }
        }
    } else if matches!(&e.kind, ElementKind::Wall(w) if w.shape.is_some()) {
        // its own outline and lean, spread over its length times height
        let k = creabim_core::freeform::weight_factor(model, e);
        let sum: f64 = parts.iter().map(|p| p.load).sum();
        if (k - 1.0).abs() > 1e-6 {
            parts.push(Part {
                name: "Vlastný tvar steny – podľa objemu".into(),
                size: 0.0,
                unit_weight: None,
                load: sum * (k - 1.0),
            });
        }
    }
    (parts.iter().map(|p| p.load).sum(), parts)
}

/// What the calculation of loads has to say about the free forms in the
/// model: which data it took from the original element.
fn free_form_warnings(model: &Model) -> Vec<String> {
    use creabim_core::freeform::{missing, reshaped, Datum};
    let mut out = vec![];
    for e in model.iter().filter(|e| e.free.is_some()) {
        if matches!(e.kind, ElementKind::Stair(_)) {
            continue;
        }
        let name = e.mark.as_ref().unwrap_or(&e.name);
        let missing = missing(e);
        if missing.contains(&Datum::Weight) {
            out.push(format!(
                "{name}: voľný tvar nemá všade rovnakú hrúbku, tiaž sa počíta podľa objemu telesa. Presnú tiaž zadajte vo Vlastnostiach."
            ));
        }
        if missing.contains(&Datum::Section) {
            out.push(format!(
                "{name}: voľný tvar má iný prierez ako pôvodný prvok, počíta sa s pôvodným prierezom. Prierez zadajte vo Vlastnostiach."
            ));
        }
        if reshaped(e) {
            out.push(format!(
                "{name}: voľný tvar má iné rozmery ako pôvodný prvok, rozpätie, uloženie a zaťažovacia plocha sa berú z pôvodného."
            ));
        }
    }
    out
}

// ------------------------------------------------------------ take-down

/// What an area (a slab or a roof) carries per m² of plan.
#[derive(Clone, Debug, PartialEq)]
pub struct AreaRow {
    pub id: ElementId,
    pub name: String,
    pub storey: String,
    pub roof: bool,
    /// Plan area, m².
    pub area: f64,
    /// Pitch, °.
    pub pitch: f64,
    /// Self-weight of the build-up per m² plan, kN/m²; and its layers.
    pub gk: f64,
    pub parts: Vec<Part>,
    /// The timber or steel of the roof spread over it, kN/m².
    pub members: f64,
    /// Roofing from the roofers' table, kN/m² plan.
    pub roofing: f64,
    /// Imposed load, kN/m², area-weighted over the rooms on it; with the
    /// partitions.
    pub qk: Option<f64>,
    /// Movable partitions as imposed load, kN/m², when the table gives it.
    pub partitions: Option<f64>,
    /// Snow on the ground and on the roof, kN/m².
    pub sk: Option<f64>,
    pub s: Option<f64>,
    /// Each support's share: the element and its m².
    pub supports: Vec<(ElementId, f64)>,
    /// Area no support was found for, m².
    pub unsupported: f64,
    /// The middle of each support's share, as `supports`.
    pub centres: Vec<DVec2>,
    /// Where the shares meet: lines in plan.
    pub bounds: Vec<Vec<DVec2>>,
}

/// What a wall, beam, lintel or footing carries, per m of its length.
#[derive(Clone, Debug, PartialEq)]
pub struct LineRow {
    pub id: ElementId,
    pub kind: LineKind,
    pub name: String,
    pub storey: String,
    /// m.
    pub length: f64,
    /// On its top: from slabs, roofs and what stands on it, kN/m.
    pub top: Load,
    /// Its own weight per m, kN/m.
    pub own: f64,
    /// At its base (walls, beams) or under it (footings), kN/m.
    pub base: Load,
    /// A footing's width, m: its pressure on the ground is base / width.
    pub width: f64,
    /// Where its load goes: the elements under it.
    pub onto: Vec<ElementId>,
    /// The ring beam on it, if any.
    pub ring: Option<ElementId>,
    pub notes: Vec<String>,
    /// A lintel's loads as they stand over its opening, for its check
    /// (STN EN 1992-1-1): none for the other rows.
    pub lintel: Option<LintelLoad>,
    /// A beam's reactions at its start and end, kN, characteristic by
    /// case, and what each end rests on (a wall, a column, another beam);
    /// zero for the other rows.
    pub ends: [Load; 2],
    pub ends_onto: [Option<ElementId>; 2],
    /// A beam's loads as they lie on it, for the check of a timber
    /// floor's beam (STN EN 1995-1-1): spread evenly along it (with its
    /// own weight), kN/m, and the points of the beams resting on it, m
    /// from its start, kN; empty for the other rows.
    pub spread: Load,
    pub points: Vec<(f64, Load)>,
}

/// What stands over an opening, for the check of its lintel.
#[derive(Clone, Debug, PartialEq)]
pub struct LintelLoad {
    /// The wall's self-weight per m² of its face, kN/m².
    pub wall_g: f64,
    /// The wall's height over the opening, m (the lintel within it).
    pub over: f64,
    /// What the wall's top carries per m besides the trusses' points
    /// (slabs, roofs, ring beam's load), kN/m.
    pub rest: Load,
    /// The trusses standing on the wall: m from the opening's start (its
    /// side at the wall's start), their reactions, their marks.
    pub points: Vec<(f64, Load, String)>,
    /// Where each end rests on masonry (the start's, the end's), for the
    /// check of the masonry under it (STN EN 1996-1-1, 6.1.3): none on a
    /// column or on nothing.
    pub ends: [Option<EndBearing>; 2],
}

/// A lintel's end on a masonry wall.
#[derive(Clone, Debug, PartialEq)]
pub struct EndBearing {
    pub wall: ElementId,
    /// The wall's load-bearing layer (its thickest): its material, its
    /// thickness, m.
    pub material: String,
    pub thick: f64,
    /// The wall's height from its foot up to the bearing (hc), m.
    pub hc: f64,
    /// The lintel lies along the wall (over its opening, on its end);
    /// else it comes in across it, from its side.
    pub along: bool,
    /// The masonry next to the bearing along the wall, m: along it, from
    /// the support's face away from the span and on the span's side (0
    /// by an opening); across it, on either side of the lintel.
    pub room: [f64; 2],
}

/// The masonry free along a wall's axis to the left of `lo` and to the
/// right of `hi` (m from its start): up to its ends or its openings.
fn room_on(model: &Model, wall: ElementId, len: f64, lo: f64, hi: f64) -> [f64; 2] {
    let mut left: f64 = 0.0;
    let mut right = len;
    for e in model.iter() {
        let ElementKind::Opening(o) = &e.kind else {
            continue;
        };
        if o.host != wall {
            continue;
        }
        let (a, b) = (o.offset, o.offset + o.width);
        if b <= lo + 1e-6 {
            left = left.max(b);
        }
        if a >= hi - 1e-6 {
            right = right.min(a);
        }
    }
    [(lo - left).max(0.0), (right - hi).max(0.0)]
}

/// An element's load-bearing layer: the thickest of its build-up, its
/// name and thickness.
pub fn core_layer(model: &Model, id: ElementId) -> Option<(String, f64)> {
    let (_, parts) = build_up(model, id);
    parts
        .into_iter()
        .max_by(|a, b| a.size.total_cmp(&b.size))
        .map(|p| (p.name, p.size))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineKind {
    Wall,
    Beam,
    Lintel,
    Footing,
}

impl LineKind {
    pub fn label(self) -> &'static str {
        match self {
            LineKind::Wall => "Nosná stena",
            LineKind::Beam => "Prievlak",
            LineKind::Lintel => "Preklad",
            LineKind::Footing => "Základový pás",
        }
    }
}

/// The name the walkable strip on the trusses goes by in their notes.
pub const ATTIC: &str = "pochôdzna/úložná časť";

/// What a column or a pad footing carries, kN.
#[derive(Clone, Debug, PartialEq)]
pub struct PointRow {
    pub id: ElementId,
    pub kind: PointKind,
    /// `Stĺp S1`, `Základová pätka 01` (or its mark).
    pub name: String,
    pub storey: String,
    /// Its section and height, or a pad's width × length × depth.
    pub size: String,
    /// What comes onto it from above, kN.
    pub top: Load,
    /// Its own weight, kN.
    pub own: f64,
    /// At its foot (a column) or under it (a pad), kN.
    pub base: Load,
    /// Its section (a column) or underside (a pad), m²: a pad's pressure
    /// on the ground is base / area.
    pub area: f64,
    /// What it stands on.
    pub onto: Vec<ElementId>,
    pub notes: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PointKind {
    Column,
    Pad,
}

impl PointRow {
    /// A pad's contact pressure, characteristic (gk + qk + sk) / A, kPa.
    pub fn sigma(&self) -> Option<f64> {
        (self.kind == PointKind::Pad && self.area > 0.0).then(|| {
            (self.base.g + self.base.q.unwrap_or(0.0) + self.base.s.unwrap_or(0.0)) / self.area
        })
    }
}

/// The imposed load of a roof not accessible (category H) at `pitch`°,
/// kN/m² of the roof's plan (STN EN 1991-1-1, 6.3.4.2(1)): SK NA tab.
/// 6.10, under 20° and over 40° as given, between them straight between
/// the two (pozn. 2).
/// The point load Qk of a roof not accessible (category H) at `pitch`°,
/// kN (SK NA tab. 6.10; between 20° and 40° the larger of the two): it
/// is checked on its own, never with qk (STN EN 1991-1-1, 6.3.4.2(3)P),
/// the snow or the wind (3.3.2(1)).
pub fn roof_h_point(tables: &[ParamTable], pitch: f64) -> Option<f64> {
    let flat = value(tables, T_IMPOSED, "H_flat", "Qk");
    let steep = value(tables, T_IMPOSED, "H_steep", "Qk");
    if pitch <= 20.0 {
        flat
    } else if pitch >= 40.0 {
        steep
    } else {
        Some(flat?.max(steep?))
    }
}

pub fn roof_h(tables: &[ParamTable], pitch: f64) -> Option<f64> {
    let flat = value(tables, T_IMPOSED, "H_flat", "qk")?;
    let steep = value(tables, T_IMPOSED, "H_steep", "qk")?;
    Some(if pitch <= 20.0 {
        flat
    } else if pitch >= 40.0 {
        steep
    } else {
        flat + (steep - flat) * (pitch - 20.0) / 20.0
    })
}

/// Is `p` inside polygon `poly` (even-odd)?
fn point_in(p: DVec2, poly: &[DVec2]) -> bool {
    let mut inside = false;
    let n = poly.len();
    for i in 0..n {
        let (a, b) = (poly[i], poly[(i + 1) % n]);
        if (a.y > p.y) != (b.y > p.y) && p.x < a.x + (p.y - a.y) / (b.y - a.y) * (b.x - a.x) {
            inside = !inside;
        }
    }
    inside
}

/// A name sorted by its text, then by the number it ends with (S2 before
/// S10).
pub(crate) fn natural(name: &str) -> (String, u64) {
    let digits = name
        .chars()
        .rev()
        .take_while(|c| c.is_ascii_digit())
        .count();
    let (head, tail) = name.split_at(name.len() - digits);
    (head.to_string(), tail.parse().unwrap_or(0))
}

/// A support reaction of a roof truss, kN by load case.
#[derive(Clone, Debug, PartialEq)]
pub struct Reaction {
    /// What carries it: a wall, beam, column or girder truss.
    pub onto: ElementId,
    pub onto_name: String,
    pub kind: truss::SupportKind,
    /// m along the truss from its start, and where in plan.
    pub t: f64,
    pub at: DVec2,
    pub r: Load,
    /// What goes down into the support: with inner supports the larger
    /// of the continuous beam's and the simple spans' reaction, never
    /// below zero; else `r`.
    pub down: Load,
    /// The wind's share (STN EN 1991-1-4), none while it can't be had.
    pub wind: Option<WindReaction>,
}

/// A support's reaction from the wind, characteristic, kN.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WindReaction {
    /// The most it presses down (≥ 0) and lifts (≤ 0), of all cases.
    pub push: f64,
    pub lift: f64,
    /// Lifting by design, γG,inf·G + γQ·W (STN EN 1990 tab. A1.2(B)),
    /// when it lifts: what the anchor takes, kN (< 0).
    pub uplift_ed: Option<f64>,
}

/// The wind on one roof as computed.
#[derive(Clone, Debug, PartialEq)]
pub struct WindRow {
    pub roof: String,
    pub form: String,
    /// Reference height ze above ±0,000, m; qp(ze), kN/m²; the least e.
    pub ze: f64,
    pub qp: f64,
    pub e: f64,
    pub cases: Vec<String>,
}

/// A prefabricated roof truss (George 2026-12-06): what it carries and
/// its support reactions.
#[derive(Clone, Debug, PartialEq)]
pub struct TrussRow {
    pub id: ElementId,
    /// Its mark, V-01…
    pub name: String,
    pub kind: truss::TrussKind,
    pub plies: u8,
    pub storey: String,
    /// Bottom chord length, m.
    pub length: f64,
    /// Its height, bottom chord's underside to the top, m.
    pub height: f64,
    /// Roof (plan) it carries, m², and the mean width of it, m.
    pub area: f64,
    pub width: f64,
    /// Its own weight, kN, and whence.
    pub own: Option<f64>,
    pub own_source: String,
    /// Everything on it, kN by case (own weight, roof, ceiling, the jack
    /// trusses hung on it).
    pub total: Load,
    /// What its permanent load Gk is made of, kN: the roof's build-up
    /// (with the roofing and the battens), the ceilings hung under it
    /// (podhľad with its insulation) and the trusses hung on it; its own
    /// weight is [`TrussRow::own`].
    pub g_roof: f64,
    pub g_ceiling: f64,
    pub g_hung: f64,
    /// The ceilings it carries, by mark or name.
    pub ceilings: Vec<String>,
    pub reactions: Vec<Reaction>,
    pub notes: Vec<String>,
    /// Its roof's imposed load H is larger than the snow on it, so H goes
    /// down in Qk and the snow not with it: Sk 0 (STN EN 1991-1-1,
    /// 3.3.2(1); George 2026-12-13 "prečo je Sk všade nulové?").
    pub h_not_snow: bool,
}

/// The building's loads as they run down.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TakeDown {
    pub areas: Vec<AreaRow>,
    /// The roof trusses with their reactions, as positions are numbered.
    pub trusses: Vec<TrussRow>,
    pub walls: Vec<LineRow>,
    pub lintels: Vec<LineRow>,
    pub beams: Vec<LineRow>,
    pub footings: Vec<LineRow>,
    /// The columns and the pad footings under them (George 2026-12-10).
    pub columns: Vec<PointRow>,
    pub pads: Vec<PointRow>,
    /// The stairs, what they weigh and their reactions (George
    /// 2026-12-25).
    pub stairs: Vec<crate::rcstair::StairRow>,
    /// Snow on the ground, kN/m², when the zone is set.
    pub sk: Option<f64>,
    pub altitude: f64,
    /// The accidental situation of exceptional snow, when the site has
    /// one, and the loads it is taken with where they are not these: the
    /// roofs whose load H went down here carry their snow there.
    pub accidental: Option<(Accidental, Option<Box<TakeDown>>)>,
    /// The roofs' wind, and why there is none where it is missing.
    pub wind: Vec<WindRow>,
    pub wind_missing: Vec<String>,
    pub warnings: Vec<String>,
}

impl TakeDown {
    /// The accidental situation and the loads to take it with.
    pub fn accidental(&self) -> Option<(&Accidental, &TakeDown)> {
        self.accidental
            .as_ref()
            .map(|(a, own)| (a, own.as_deref().unwrap_or(self)))
    }

    /// The exceptional snow on the ground sAd = Cesl·sk, kN/m²; none
    /// where the region is not set or the map has none. It needs no
    /// factor of STN EN 1990.
    pub fn s_ad(&self, tables: &[ParamTable], s: &Settings) -> Option<f64> {
        Some(value(tables, T_SNOW_EXCEPTIONAL, s.snow_region.trim(), "Cesl")? * self.sk?)
    }

    pub fn rows(&self) -> impl Iterator<Item = &LineRow> {
        self.walls
            .iter()
            .chain(&self.beams)
            .chain(&self.lintels)
            .chain(&self.footings)
    }
}

/// A support in plan: a segment at a height.
#[derive(Clone, Debug)]
pub(crate) struct Support {
    pub(crate) id: ElementId,
    pub(crate) a: DVec2,
    pub(crate) b: DVec2,
    pub(crate) top: f64,
    pub(crate) base: f64,
    pub(crate) thick: f64,
    /// A timber floor's joist (framing role Joist): it lies right under
    /// the slab it carries.
    pub(crate) joist: bool,
}

pub(crate) fn seg_dist(p: DVec2, a: DVec2, b: DVec2) -> f64 {
    let d = b - a;
    let l2 = d.length_squared();
    if l2 < 1e-12 {
        return p.distance(a);
    }
    let t = ((p - a).dot(d) / l2).clamp(0.0, 1.0);
    p.distance(a + d * t)
}

fn level_name(model: &Model, id: ElementId) -> String {
    model.get(id).map(|e| e.name.clone()).unwrap_or_default()
}

fn elevation(model: &Model, id: ElementId) -> f64 {
    model.level(id).map_or(0.0, |l| l.elevation)
}

/// The wind's parameters of the statics' settings: qb (with cdir,
/// cseason), (z0, zmin) of the terrain, z0,II, co, kl.
type WindParams = (f64, (f64, f64), f64, f64, f64);

fn wind_params(tables: &[ParamTable], s: &Settings) -> Result<WindParams, String> {
    if s.wind_zone.trim().is_empty() {
        return Err("veterná oblasť nie je zadaná".into());
    }
    if s.terrain.trim().is_empty() {
        return Err("kategória terénu nie je zadaná".into());
    }
    let need = |id: &str, k: &str, c: &str| {
        value(tables, id, k, c).ok_or_else(|| format!("{id}: {k} – doplní sa z normy"))
    };
    let qb = need(T_WIND_ZONES, &s.wind_zone, "qb")?;
    let z0 = need(T_WIND_TERRAIN, &s.terrain, "z0")?;
    let zmin = need(T_WIND_TERRAIN, &s.terrain, "zmin")?;
    let z0_ii = need(T_WIND_BASIC, "z0_II", "value")?;
    let co = need(T_WIND_BASIC, "co", "value")?;
    let kl = need(T_WIND_BASIC, "kl", "value")?;
    let cdir = need(T_WIND_BASIC, "cdir", "value")?;
    let cseason = need(T_WIND_BASIC, "cseason", "value")?;
    // qb = ½·ρ·vb², vb = cdir·cseason·vb,0
    Ok((qb * (cdir * cseason).powi(2), (z0, zmin), z0_ii, co, kl))
}

/// The peak velocity pressure qp(z), kN/m², z m above the ground
/// (STN EN 1991-1-4, 4.5).
pub fn wind_qp(tables: &[ParamTable], s: &Settings, z: f64) -> Result<f64, String> {
    let (qb, (z0, zmin), z0_ii, co, kl) = wind_params(tables, s)?;
    Ok(wind::qp(qb, z, z0, zmin, z0_ii, co, kl))
}

/// The wind on roof `r` with its base at `base`: the zone's qb (CSS
/// 01/2026), the terrain category's z0 and zmin, and the factors of
/// STN EN 1991-1-4/NA. Err names what is missing.
pub fn roof_wind(
    r: &creabim_core::members::Roof,
    base: f64,
    tables: &[ParamTable],
    s: &Settings,
) -> Result<wind::RoofWind, String> {
    let (qb, (z0, zmin), z0_ii, co, kl) = wind_params(tables, s)?;
    wind::RoofWind::new(r, base, tables, qb, (z0, zmin), z0_ii, co, kl).map_err(|t| {
        match t.starts_with("stat_wind") {
            true => format!("{t} – doplní sa z normy (STN EN 1991-1-4/NA)"),
            false => t,
        }
    })
}

/// The site's altitude for the snow, m n. m.: the one typed in the
/// statics, else the project's ±0,000.
pub fn site_altitude(model: &Model, s: &Settings) -> f64 {
    s.altitude.unwrap_or_else(|| {
        model
            .project_info()
            .map(|(_, p)| p.elevation)
            .unwrap_or(0.0)
    })
}

/// The row of ψ for the snow by the site's altitude (STN EN 1990 + NA1,
/// tab. A1.1: H ≤ 1000 m n. m. or above).
pub fn snow_psi_key(altitude: f64) -> &'static str {
    if altitude > 1000.0 {
        "snow_above_1000"
    } else {
        "snow_up_to_1000"
    }
}

/// ψ1 ("psi1") or ψ2 ("psi2") of the snow at the site's altitude A by STN
/// EN 1991-1-3/NA1, NA.2.10: ψ1 = 0,5·√(1 − (1500 − A)²/1500²), ψ2 =
/// 0,012·√(A/15 − 1), the coefficients from the tables; ψ0, and tables
/// from before without them, by STN EN 1990 tab. A1.1.
pub fn snow_psi(tables: &[ParamTable], altitude: f64, col: &str) -> Option<f64> {
    let v = |k: &str| value(tables, T_SNOW_PSI, k, "value");
    let of_na = || {
        let a = altitude.clamp(0.0, v("alt_max")?);
        let (root, coef, max) = match col {
            "psi1" => {
                let a0 = v("psi1_alt")?;
                let x = 1.0 - ((a0 - a) / a0).powi(2);
                (x, v("psi1_coef")?, v("psi1_max")?)
            }
            "psi2" => (a / v("psi2_alt")? - 1.0, v("psi2_coef")?, v("psi2_max")?),
            _ => return None,
        };
        Some((coef * root.max(0.0).sqrt()).min(max))
    };
    of_na().or_else(|| value(tables, T_PSI, snow_psi_key(altitude), col))
}

/// Snow on the ground, kN/m²: sk = a + A / b (STN EN 1991-1-3/NA1, NA.2.8; CSS 01/2026 tab. 5.1).
pub fn ground_snow(tables: &[ParamTable], zone: &str, altitude: f64) -> Option<f64> {
    if zone.trim().is_empty() {
        return None;
    }
    let a = value(tables, T_SNOW_ZONES, zone, "a")?;
    let b = value(tables, T_SNOW_ZONES, zone, "b")?;
    (b > 0.0).then_some(a + altitude / b)
}

/// μ1 for a pitch from the table's intervals, linear inside each.
pub fn mu1(tables: &[ParamTable], pitch: f64) -> Option<f64> {
    let t = tables.iter().find(|t| t.id == T_SNOW_SHAPE)?;
    for r in &t.rows {
        let get = |c: &str| {
            t.column(c)
                .and_then(|i| r.get(i))
                .and_then(|v| fireparams::number(v))
        };
        let (Some(a0), Some(m0)) = (get("alpha_from"), get("mu1_from")) else {
            continue;
        };
        let a1 = get("alpha_to").unwrap_or(f64::INFINITY);
        let m1 = get("mu1_to").unwrap_or(m0);
        if pitch >= a0 - 1e-9 && pitch <= a1 + 1e-9 {
            if !a1.is_finite() || (a1 - a0).abs() < 1e-9 {
                return Some(m0);
            }
            return Some(m0 + (m1 - m0) * (pitch - a0) / (a1 - a0));
        }
    }
    None
}

/// The bearing walls and beams of the model as supports.
pub(crate) fn supports(model: &Model) -> (Vec<Support>, Vec<Support>) {
    let rules = model
        .project_info()
        .map(|(_, p)| (*p.masonry).clone())
        .unwrap_or_default();
    let mut walls = vec![];
    let mut beams = vec![];
    for e in model.iter() {
        match &e.kind {
            ElementKind::Wall(w) if w.curtain.is_none() => {
                if !masonry::is_bearing(model, w, &rules) || w.start.distance(w.end) < 0.05 {
                    continue;
                }
                let base = creabim_core::walls::base_z(model, w);
                walls.push(Support {
                    id: e.id,
                    a: w.start,
                    b: w.end,
                    top: base + w.height,
                    base,
                    thick: w.thickness,
                    joist: false,
                });
            }
            ElementKind::Beam(b) => {
                // the timber and steel of a roof are not under slabs (a
                // floor's joists are); lintels and ring beams go with
                // their wall
                let joist = b
                    .framing
                    .as_ref()
                    .is_some_and(|f| f.role == framing::Role::Joist);
                if (b.framing.is_some() && !joist)
                    || b.lintel.as_ref().is_some_and(|l| !is_free_lintel(l))
                    || b.piece.is_some()
                    || creabim_core::structural::is_ring_beam(e)
                    || b.start.distance(b.end) < 0.05
                {
                    continue;
                }
                // its top hangs top_offset under the storey's top
                let z = elevation(model, b.level)
                    + creabim_core::members::storey_height(model, b.level)
                    - b.top_offset;
                beams.push(Support {
                    id: e.id,
                    a: b.start,
                    b: b.end,
                    top: z.max(z + b.rise[0].max(b.rise[1])),
                    base: z - b.depth,
                    thick: b.width,
                    joist,
                });
            }
            _ => {}
        }
    }
    // a beam inside a wall's thickness, along it, is part of the wall
    // (a lintel drawn as a beam): its load is its opening's lintel row
    let in_wall = |b: &Support| {
        walls.iter().any(|w| {
            let d = (w.b - w.a).normalize_or_zero();
            let bd = (b.b - b.a).normalize_or_zero();
            d.perp_dot(bd).abs() < 0.05
                && seg_dist(b.a, w.a, w.b) <= w.thick / 2.0 + 0.01
                && seg_dist(b.b, w.a, w.b) <= w.thick / 2.0 + 0.01
                && b.base >= w.base - 0.01
                && b.top <= w.top + 0.01
        })
    };
    let free = free_lintels(model);
    let beams = beams
        .into_iter()
        .filter(|b| free.contains(&b.id) || !in_wall(b))
        .collect();
    (walls, beams)
}

/// A monolithic RC lintel over no opening: one placed between two
/// supports (a column and a wall, two walls, two columns – George
/// 2026-12-09), carrying what stands and lies on it as a beam does.
pub fn is_free_lintel(l: &creabim_core::masonry::Lintel) -> bool {
    l.opening.is_none() && l.cast.is_some()
}

/// The model's lintels placed between supports, by their id.
fn free_lintels(model: &Model) -> Vec<ElementId> {
    model
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::Beam(b) if b.lintel.as_ref().is_some_and(is_free_lintel) => Some(e.id),
            _ => None,
        })
        .collect()
}

/// The beams (lintels drawn as beams, RC lintels) lying in a wall over
/// an opening: by the opening, the beam.
fn beams_over(
    model: &Model,
    wall: ElementId,
    w: &Support,
    from: f64,
    to: f64,
) -> Option<ElementId> {
    let len = w.a.distance(w.b);
    if len < 1e-6 {
        return None;
    }
    let d = (w.b - w.a) / len;
    model.iter().find_map(|e| {
        let ElementKind::Beam(b) = &e.kind else {
            return None;
        };
        if b.framing.is_some() || b.piece.is_some() || creabim_core::structural::is_ring_beam(e) {
            return None;
        }
        if let Some(l) = &b.lintel {
            if let Some(o) = l.opening {
                return model.get(o).and_then(|oe| match &oe.kind {
                    ElementKind::Opening(op) if op.host == wall => {
                        let a = op.offset;
                        (a < to - 1e-3 && a + op.width > from + 1e-3).then_some(e.id)
                    }
                    _ => None,
                });
            }
        }
        if seg_dist(b.start, w.a, w.b) > w.thick / 2.0 + 0.01
            || seg_dist(b.end, w.a, w.b) > w.thick / 2.0 + 0.01
        {
            return None;
        }
        let t0 = (b.start - w.a).dot(d);
        let t1 = (b.end - w.a).dot(d);
        (t0.min(t1) <= from + 0.01 && t0.max(t1) >= to - 0.01).then_some(e.id)
    })
}

/// The boundary edges of a roof that carry it: the eaves (and the high
/// edge of a mono-pitch roof); every edge of a hip or flat roof.
fn bearing_edges(shape: RoofShape, edge: usize, n: usize) -> Vec<usize> {
    match shape {
        RoofShape::Hip | RoofShape::Flat => (0..n).collect(),
        RoofShape::Shed => vec![edge % n, (edge + n / 2) % n],
        RoofShape::Gable => vec![edge % n, (edge + n / 2) % n],
    }
}

/// Which edge of a roof each support carries, for picking a support: a
/// point goes to the nearest bearing edge (its roof face), then to the
/// nearest support along that edge. A slab has none: the nearest support.
#[derive(Clone, Debug, Default)]
struct Groups {
    edges: Vec<(DVec2, DVec2)>,
    /// The edges each support runs along; none for a slab.
    of: Vec<Vec<usize>>,
}

impl Groups {
    /// The support for distances `d` to the supports and `ed` to the edges.
    fn pick(&self, d: &[f64], ed: &[f64]) -> Option<usize> {
        let carried = |e: usize| self.of.iter().any(|o| o.contains(&e));
        let edge = ed
            .iter()
            .enumerate()
            .filter(|(e, _)| carried(*e))
            .min_by(|a, b| a.1.total_cmp(b.1))
            .map(|x| x.0);
        d.iter()
            .enumerate()
            .filter(|(k, _)| match edge {
                None => true,
                Some(e) => self.of.get(*k).is_some_and(|o| o.contains(&e)),
            })
            .min_by(|a, b| a.1.total_cmp(b.1))
            .map(|x| x.0)
    }

    /// Negative nearer `a`, positive nearer `b`.
    fn between(&self, a: usize, b: usize, d: &[f64], ed: &[f64]) -> f64 {
        let (Some(oa), Some(ob)) = (self.of.get(a), self.of.get(b)) else {
            return d[a] - d[b];
        };
        if oa.is_empty() || ob.is_empty() || oa.iter().any(|e| ob.contains(e)) {
            return d[a] - d[b];
        }
        let near = |o: &Vec<usize>| o.iter().map(|&e| ed[e]).fold(f64::MAX, f64::min);
        near(oa) - near(ob)
    }
}

/// A grid point's area `da` at `p` to support `id`.
fn share(row: &mut AreaRow, id: ElementId, p: DVec2, da: f64) {
    match row.supports.iter().position(|x| x.0 == id) {
        Some(i) => {
            row.supports[i].1 += da;
            row.centres[i] += p * da;
        }
        None => {
            row.supports.push((id, da));
            row.centres.push(p * da);
        }
    }
}

/// The centres summed by area turned into points.
fn finish(row: &mut AreaRow) {
    for (c, s) in row.centres.iter_mut().zip(&row.supports) {
        *c /= s.1.max(1e-9);
    }
}

/// Where the supports' shares of an area meet: the lines equally near
/// two supports, by marching squares over the grid (exact for straight
/// bisectors), inside the outline, joined into polylines.
fn bisectors(
    outline: &[DVec2],
    holes: &[Vec<DVec2>],
    cands: &[&Support],
    groups: &Groups,
    min: DVec2,
    max: DVec2,
    step: f64,
) -> Vec<Vec<DVec2>> {
    if cands.len() < 2 {
        return vec![];
    }
    let nx = ((max.x - min.x) / step).ceil() as usize + 1;
    let ny = ((max.y - min.y) / step).ceil() as usize + 1;
    if nx * ny > 400_000 {
        return vec![];
    }
    let at = |i: usize, j: usize| min + DVec2::new(i as f64 * step, j as f64 * step);
    let dist: Vec<Vec<f64>> = (0..nx * ny)
        .map(|k| {
            let p = at(k % nx, k / nx);
            cands.iter().map(|c| seg_dist(p, c.a, c.b)).collect()
        })
        .collect();
    let edist: Vec<Vec<f64>> = (0..nx * ny)
        .map(|k| {
            let p = at(k % nx, k / nx);
            groups.edges.iter().map(|e| seg_dist(p, e.0, e.1)).collect()
        })
        .collect();
    let inside: Vec<bool> = (0..nx * ny)
        .map(|k| {
            let p = at(k % nx, k / nx);
            polygon::contains(outline, p) && !holes.iter().any(|h| polygon::contains(h, p))
        })
        .collect();
    let nearest = |k: usize| groups.pick(&dist[k], &edist[k]).unwrap_or(0);
    let mut segs: Vec<(DVec2, DVec2)> = vec![];
    for j in 0..ny - 1 {
        for i in 0..nx - 1 {
            let c = [
                i + j * nx,
                i + 1 + j * nx,
                i + 1 + (j + 1) * nx,
                i + (j + 1) * nx,
            ];
            if !c.iter().all(|&k| inside[k]) {
                continue;
            }
            let mut labels: Vec<usize> = c.iter().map(|&k| nearest(k)).collect();
            labels.sort();
            labels.dedup();
            if labels.len() < 2 {
                continue;
            }
            let p = [at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)];
            for x in 0..labels.len() {
                for y in x + 1..labels.len() {
                    let (a, b) = (labels[x], labels[y]);
                    let f: Vec<f64> = c
                        .iter()
                        .map(|&k| groups.between(a, b, &dist[k], &edist[k]))
                        .collect();
                    let mut cross = vec![];
                    for e in 0..4 {
                        let (f0, f1) = (f[e], f[(e + 1) % 4]);
                        if (f0 < 0.0) != (f1 < 0.0) {
                            let t = f0 / (f0 - f1);
                            cross.push(p[e] + (p[(e + 1) % 4] - p[e]) * t);
                        }
                    }
                    // only where a and b are the nearest two
                    let keep = |q: DVec2| {
                        let d: Vec<f64> = cands.iter().map(|c| seg_dist(q, c.a, c.b)).collect();
                        let ed: Vec<f64> =
                            groups.edges.iter().map(|e| seg_dist(q, e.0, e.1)).collect();
                        // nudged a little to each side, a and b
                        let n = groups.pick(&d, &ed);
                        n == Some(a) || n == Some(b)
                    };
                    for pair in cross.chunks(2) {
                        if pair.len() == 2 && keep((pair[0] + pair[1]) / 2.0) {
                            segs.push((pair[0], pair[1]));
                        }
                    }
                }
            }
        }
    }
    // join into polylines
    let key = |p: DVec2| ((p.x * 1e4).round() as i64, (p.y * 1e4).round() as i64);
    let mut used = vec![false; segs.len()];
    let mut lines = vec![];
    for s in 0..segs.len() {
        if used[s] {
            continue;
        }
        used[s] = true;
        let mut line = std::collections::VecDeque::from(vec![segs[s].0, segs[s].1]);
        loop {
            let mut grew = false;
            for (t, seg) in segs.iter().enumerate() {
                if used[t] {
                    continue;
                }
                let (back, front) = (*line.back().unwrap(), *line.front().unwrap());
                if key(seg.0) == key(back) {
                    line.push_back(seg.1);
                } else if key(seg.1) == key(back) {
                    line.push_back(seg.0);
                } else if key(seg.0) == key(front) {
                    line.push_front(seg.1);
                } else if key(seg.1) == key(front) {
                    line.push_front(seg.0);
                } else {
                    continue;
                }
                used[t] = true;
                grew = true;
            }
            if !grew {
                break;
            }
        }
        // drop the points on a straight run
        let pts: Vec<DVec2> = line.into_iter().collect();
        let mut out = vec![pts[0]];
        for k in 1..pts.len() {
            if k + 1 < pts.len() {
                let (a, b, c) = (*out.last().unwrap(), pts[k], pts[k + 1]);
                if (b - a).perp_dot(c - a).abs() < 1e-6 * (c - a).length().max(1e-9) * 10.0 {
                    continue;
                }
            }
            out.push(pts[k]);
        }
        lines.push(out);
    }
    lines
}

/// Nail plates' weight as a share of a truss's timber: 103,20 kg of
/// plates to 1 453,96 kg of timber in the maker's summary of George's
/// trusses (L.A.D. plus, TRUSS4, zákazka 44/10/857/2023, "Souhrnné
/// informace"), used while the maker's weight of a truss is not typed.
pub const NAIL_PLATES: f64 = 103.20 / 1453.96;

/// How far across from a truss the roof or ceiling it carries reaches,
/// at most, m: past it the walls carry it as without trusses.
pub const TRUSS_REACH: f64 = 1.5;

/// A truss as the take-down collects its loads.
#[derive(Clone, Debug)]
struct TrussIn {
    id: ElementId,
    a: DVec2,
    dir: DVec2,
    len: f64,
    under: f64,
    roof: Option<ElementId>,
    kind: truss::TrussKind,
    plies: u8,
    level: ElementId,
    supports: Vec<truss::Support>,
    loads: Vec<(f64, Load)>,
    /// The wind's upright loads, kN, per case (STN EN 1991-1-4).
    wind: Vec<(f64, [f64; wind::CASES])>,
    area: f64,
    hung: Load,
    /// The roof's and the ceilings' permanent load on it, kN.
    g_roof: f64,
    g_ceiling: f64,
    ceilings: Vec<String>,
}

/// The truss nearest `p` square to it, and how far along it: of roof
/// `roof`'s trusses, or those a ceiling with its underside at `ceiling`
/// hangs from.
fn nearest_truss(
    trusses: &[TrussIn],
    roof: Option<ElementId>,
    ceiling: Option<f64>,
    p: DVec2,
) -> Option<(usize, f64)> {
    let mut best: Option<(usize, f64, f64)> = None;
    for (i, tr) in trusses.iter().enumerate() {
        if let Some(r) = roof {
            if tr.roof != Some(r) {
                continue;
            }
        }
        if let Some(z) = ceiling {
            if z > tr.under + 0.05 || z < tr.under - 0.8 {
                continue;
            }
        }
        let v = p - tr.a;
        let t = v.dot(tr.dir);
        if t < -0.05 || t > tr.len + 0.05 {
            continue;
        }
        let d = v.perp_dot(tr.dir).abs();
        if d <= TRUSS_REACH && best.is_none_or(|b| d < b.2) {
            best = Some((i, t.clamp(0.0, tr.len), d));
        }
    }
    best.map(|b| (b.0, b.1))
}

/// The loads of the model, run down from the roof to the footings, with
/// the accidental situation of exceptional snow.
pub fn take_down(model: &Model, s: &Settings, tables: &[ParamTable]) -> TakeDown {
    let (mut out, swapped) = run_down(model, s, tables, false);
    let cat = s.default_use.split('_').next().unwrap_or("A");
    match accidental(tables, s, cat) {
        // H is never taken with the snow and has ψ = 0: the accidental
        // snow comes on those roofs too (STN EN 1991-1-1, 3.3.2(1))
        Ok(Some(a)) => {
            let own = swapped.then(|| Box::new(run_down(model, s, tables, true).0));
            out.accidental = Some((a, own));
        }
        Ok(None) => {}
        Err(e) if out.areas.iter().any(|a| a.roof) => out
            .warnings
            .push(format!("Mimoriadny sneh sa neposudzuje: {e}.")),
        Err(_) => {}
    }
    out
}

/// [`take_down`]'s loads; `snow`: the roofs carry their snow even where
/// their load H is larger. True with them when H went down somewhere.
fn run_down(model: &Model, s: &Settings, tables: &[ParamTable], snow: bool) -> (TakeDown, bool) {
    let mut out = TakeDown {
        warnings: free_form_warnings(model),
        ..TakeDown::default()
    };
    let altitude = site_altitude(model, s);
    out.altitude = altitude;
    out.sk = ground_snow(tables, &s.snow_zone, altitude);
    let (walls, beams) = supports(model);
    // the walls named for the lists: their mark, else "Stena 01" in
    // order by storey, then from the top left of the plan
    let mut named: Vec<&Support> = walls.iter().collect();
    named.sort_by(|a, b| {
        let (ma, mb) = ((a.a + a.b) / 2.0, (b.a + b.b) / 2.0);
        a.base
            .total_cmp(&b.base)
            .then(mb.y.total_cmp(&ma.y))
            .then(ma.x.total_cmp(&mb.x))
    });
    let labels: Vec<(ElementId, String)> = named
        .iter()
        .enumerate()
        .map(|(i, w)| {
            let e = model.get(w.id);
            let label = match e.and_then(|e| e.mark.clone()) {
                Some(m) if !m.trim().is_empty() => m,
                _ => format!("Stena {:02}", i + 1),
            };
            (w.id, label)
        })
        .collect();
    let label_of = |id: ElementId| {
        labels
            .iter()
            .find(|l| l.0 == id)
            .map(|l| l.1.clone())
            .unwrap_or_default()
    };
    let all: Vec<Support> = walls.iter().chain(&beams).cloned().collect();
    let step = s.step.clamp(0.05, 0.5);
    let da = step * step;

    // rooms by level for the imposed load
    let rooms: Vec<(f64, Vec<DVec2>, String)> = model
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::Room(r) => {
                let o = creabim_core::room::outline(model, e.id)
                    .or_else(|| (!r.boundary.is_empty()).then(|| r.boundary.clone()))?;
                let u = if r.load_use.trim().is_empty() {
                    s.default_use.clone()
                } else {
                    r.load_use.trim().to_string()
                };
                Some((elevation(model, r.level), o, u))
            }
            _ => None,
        })
        .collect();
    let qk_of = |u: &str| value(tables, T_IMPOSED, u, "qk");

    // the partitions (non-bearing walls) on each slab: their weight per m
    let rules = model
        .project_info()
        .map(|(_, p)| (*p.masonry).clone())
        .unwrap_or_default();
    let partitions: Vec<(f64, DVec2, f64)> = model
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::Wall(w)
                if w.curtain.is_none() && !masonry::is_bearing(model, w, &rules) =>
            {
                let (g, _) = build_up(model, e.id);
                Some((
                    creabim_core::walls::base_z(model, w),
                    (w.start + w.end) / 2.0,
                    g * w.height,
                ))
            }
            _ => None,
        })
        .collect();
    let partition_q = |kn_m: f64| -> Option<f64> {
        let t = tables.iter().find(|t| t.id == T_PARTITIONS)?;
        let mut rows: Vec<(f64, f64)> = t
            .rows
            .iter()
            .filter_map(|r| {
                let up = fireparams::number(r.get(t.column("up_to")?)?)?;
                let q = fireparams::number(r.get(t.column("qk")?)?)?;
                Some((up, q))
            })
            .collect();
        rows.sort_by(|a, b| a.0.total_cmp(&b.0));
        rows.iter().find(|(up, _)| kn_m <= *up + 1e-9).map(|r| r.1)
    };

    // the roof's members (krov) by roof: their weight
    let mut member_weight: Vec<(DVec2, f64)> = vec![];
    let c24 = value(tables, T_ROOF_LOADS, "timber_c24", "value");
    for p in framing::positions(model, true)
        .into_iter()
        .chain(framing::positions(model, false))
    {
        // a truss is a load of its own (below)
        if p.role == framing::Role::Truss {
            continue;
        }
        let w = match p.mass() {
            Some(kg) => kg * GRAVITY / 1000.0,
            None => match c24 {
                Some(g) => p.volume() * g,
                None => {
                    out.warnings.push(format!(
                        "Tiaž prvkov krovu {}: chýba objemová tiaž dreva (tabuľka roof_loads, timber_c24).",
                        p.mark
                    ));
                    0.0
                }
            },
        };
        let n = p.members.len().max(1) as f64;
        for id in &p.members {
            if let Some(e) = model.get(*id) {
                if let Some((a, b)) = framing::axis(model, e) {
                    member_weight.push((((a + b) / 2.0).truncate(), w / n));
                }
            }
        }
    }

    // the roof trusses: their supports and what lands on them, kN at m
    // along each
    let mut trusses: Vec<TrussIn> = model
        .iter()
        .filter_map(|e| {
            let ElementKind::Beam(b) = &e.kind else {
                return None;
            };
            let tr = truss::of(e)?;
            let len = b.start.distance(b.end);
            if len < 0.1 {
                return None;
            }
            Some(TrussIn {
                id: e.id,
                a: b.start,
                dir: (b.end - b.start) / len,
                len,
                under: truss::bearing(model, b),
                roof: truss::roof_of(model, e),
                kind: tr.kind,
                plies: tr.plies.max(1),
                level: b.level,
                supports: truss::supports(model, e),
                loads: vec![],
                wind: vec![],
                area: 0.0,
                hung: Load::ZERO,
                g_roof: 0.0,
                g_ceiling: 0.0,
                ceilings: vec![],
            })
        })
        .collect();

    // loads arriving at the top of each support, kN in all
    let mut arriving: Vec<(ElementId, Load)> = vec![];
    // the trusses' reactions on walls and beams: where, how much, whose
    let mut truss_points: Vec<(ElementId, DVec2, Load, String)> = vec![];
    fn add_to(arriving: &mut Vec<(ElementId, Load)>, id: ElementId, l: Load) {
        match arriving.iter_mut().find(|x| x.0 == id) {
            Some(x) => x.1 = x.1.plus(l),
            None => arriving.push((id, l)),
        }
    }

    // slabs
    for e in model.iter() {
        let ElementKind::Slab(sl) = &e.kind else {
            continue;
        };
        // a column's steel base plate carries no floor
        if creabim_core::baseplate::is_base_plate(model, sl) {
            continue;
        }
        if matches!(
            sl.kind,
            Some(creabim_core::SlabKind::Foundation | creabim_core::SlabKind::Base)
        ) || matches!(
            creabim_core::slab::kind_of(model, sl),
            creabim_core::SlabKind::Foundation | creabim_core::SlabKind::Base
        ) {
            continue;
        }
        let top = sl.top(elevation(model, sl.level));
        let bottom = top - sl.thickness;
        let outline = sl.outline();
        if outline.len() < 3 {
            continue;
        }
        let holes = creabim_core::slab::holes_of(model, e);
        let grown = creabim_core::walls::grown(&outline, 0.5);
        let cands: Vec<&Support> = all
            .iter()
            .filter(|w| {
                w.top <= top + 0.01
                    && w.top >= bottom - 0.6
                    && (w.base < bottom - 0.3 || w.joist)
                    && (polygon::contains(&grown, w.a)
                        || polygon::contains(&grown, w.b)
                        || polygon::contains(&grown, (w.a + w.b) / 2.0))
            })
            .collect();
        let (gk, parts) = build_up(model, e.id);
        // partitions standing on it
        let heaviest = partitions
            .iter()
            .filter(|(z, p, _)| (z - top).abs() < 0.3 && polygon::contains(&outline, *p))
            .map(|p| p.2)
            .fold(0.0, f64::max);
        let part_q = if heaviest > 0.0 {
            let q = partition_q(heaviest);
            if q.is_none() {
                out.warnings.push(format!(
                    "{}: priečky {:.2} kN/m – náhradné rovnomerné zaťaženie doplní sa z normy (STN EN 1991-1-1, 6.3.1.2(8)).",
                    e.name, heaviest
                ));
            }
            q
        } else {
            Some(0.0)
        };
        let room_on = |p: DVec2| -> Option<&String> {
            rooms
                .iter()
                .filter(|(z, o, _)| (z - top).abs() < 0.3 && polygon::contains(o, p))
                .map(|r| &r.2)
                .next()
        };
        let (min, max) = outline.iter().fold(
            (DVec2::splat(f64::MAX), DVec2::splat(f64::MIN)),
            |(a, b), p| (a.min(*p), b.max(*p)),
        );
        let mut row = AreaRow {
            id: e.id,
            name: e.name.clone(),
            storey: level_name(model, sl.level),
            roof: false,
            area: 0.0,
            pitch: 0.0,
            gk,
            parts,
            members: 0.0,
            roofing: 0.0,
            qk: Some(0.0),
            partitions: part_q,
            sk: None,
            s: None,
            supports: vec![],
            unsupported: 0.0,
            centres: vec![],
            bounds: vec![],
        };
        let mut q_sum = Some(0.0);
        let mut x = min.x + step / 2.0;
        while x < max.x {
            let mut y = min.y + step / 2.0;
            while y < max.y {
                let p = DVec2::new(x, y);
                y += step;
                if !polygon::contains(&outline, p) || holes.iter().any(|h| polygon::contains(h, p))
                {
                    continue;
                }
                row.area += da;
                let q = match room_on(p) {
                    Some(u) => qk_of(u),
                    None => qk_of(&s.default_use),
                };
                let q = q.zip(part_q).map(|(a, b)| a + b);
                q_sum = q_sum.zip(q).map(|(a, b)| a + b * da);
                let l = Load {
                    g: gk * da,
                    q: q.map(|v| v * da),
                    s: Some(0.0),
                };
                match cands
                    .iter()
                    .min_by(|a, b| seg_dist(p, a.a, a.b).total_cmp(&seg_dist(p, b.a, b.b)))
                {
                    Some(w) => {
                        add_to(&mut arriving, w.id, l);
                        share(&mut row, w.id, p, da);
                    }
                    None => row.unsupported += da,
                }
            }
            x += step;
        }
        row.qk = q_sum.map(|v| v / row.area.max(1e-9));
        finish(&mut row);
        row.bounds = bisectors(&outline, &holes, &cands, &Groups::default(), min, max, step);
        if row.unsupported > 0.01 {
            out.warnings.push(format!(
                "{}: {:.2} m² bez podpory (žiadna nosná stena ani prievlak pod ňou).",
                e.name, row.unsupported
            ));
        }
        if row.area > 0.0 {
            out.areas.push(row);
        }
    }

    // the stairs, on the walls behind their landings and at the floors
    // they climb to (George 2026-12-25: they were in no load)
    {
        let (rows, to, warn) = crate::rcstair::take_down(model, &all, tables, s);
        out.stairs = rows;
        out.warnings.extend(warn);
        for (id, l) in to {
            add_to(&mut arriving, id, l);
        }
    }

    // roofs
    // the walkable strip on the trusses, its imposed load
    let attic_q: Option<f64> = if s.attic_width > 0.0 {
        let q = s
            .attic_qk
            .or_else(|| value(tables, T_IMPOSED, &s.attic_use, "qk"));
        if q.is_none() {
            out.warnings.push(format!(
                "Pochôdzna časť na väzníkoch: úžitkové zaťaženie {} nie je v tabuľke {T_IMPOSED} – nezapočítané.",
                s.attic_use
            ));
        }
        q
    } else {
        None
    };
    // the roofs whose imposed load H goes down instead of the snow: H
    // and the snow on them, kN/m² of plan
    let mut h_over_snow: Vec<(ElementId, f64, f64)> = vec![];
    for e in model.iter() {
        let ElementKind::Roof(r) = &e.kind else {
            continue;
        };
        let n = r.boundary.len();
        if n < 3 {
            continue;
        }
        let base = elevation(model, r.level) + r.base_offset;
        let pitch = if r.shape == RoofShape::Flat {
            0.0
        } else {
            r.pitch
        };
        let cos = pitch.to_radians().cos().max(0.05);
        let (g_slope, parts) = build_up(model, e.id);
        let roofing = if s.roofing.trim().is_empty() {
            0.0
        } else {
            value(tables, T_ROOF_LOADS, s.roofing.trim(), "value").unwrap_or(0.0) / cos
        };
        let outline = creabim_core::walls::grown(&r.boundary, r.overhang);
        let edges = bearing_edges(r.shape, r.edge, n);
        // the walls and beams along a bearing edge, under the roof's base
        let cands: Vec<&Support> = all
            .iter()
            .filter(|w| {
                if w.top > base + 0.3 || w.top < base - 1.5 {
                    return false;
                }
                let d = (w.b - w.a).normalize_or_zero();
                edges.iter().any(|&i| {
                    let (p, q) = (r.boundary[i], r.boundary[(i + 1) % n]);
                    let el = p.distance(q);
                    if el < 1e-6 {
                        return false;
                    }
                    let ed = (q - p) / el;
                    // parallel, near the edge's line, and alongside it
                    let off = (w.a - p)
                        .perp_dot(ed)
                        .abs()
                        .min((w.b - p).perp_dot(ed).abs());
                    let (t0, t1) = ((w.a - p).dot(ed), (w.b - p).dot(ed));
                    let overlap = t0.max(t1).min(el) - t0.min(t1).max(0.0);
                    d.perp_dot(ed).abs() < 0.17 && off < w.thick / 2.0 + 0.6 && overlap > 0.1
                })
            })
            .collect();
        // each support's edge: the bearing edge it runs along, nearest
        let edge_lines: Vec<(DVec2, DVec2)> = (0..n)
            .map(|i| (r.boundary[i], r.boundary[(i + 1) % n]))
            .collect();
        let groups = Groups {
            of: cands
                .iter()
                .map(|w| {
                    let d = (w.b - w.a).normalize_or_zero();
                    edges
                        .iter()
                        .copied()
                        .filter(|&i| {
                            let (p, q) = edge_lines[i];
                            let el = p.distance(q);
                            if el < 1e-6 {
                                return false;
                            }
                            let ed = (q - p) / el;
                            let off = (w.a - p)
                                .perp_dot(ed)
                                .abs()
                                .min((w.b - p).perp_dot(ed).abs());
                            let (t0, t1) = ((w.a - p).dot(ed), (w.b - p).dot(ed));
                            let overlap = t0.max(t1).min(el) - t0.min(t1).max(0.0);
                            d.perp_dot(ed).abs() < 0.17
                                && off < w.thick / 2.0 + 0.6
                                && overlap > 0.1
                        })
                        .collect()
                })
                .collect(),
            edges: edge_lines
                .iter()
                .enumerate()
                .map(|(i, e)| {
                    if edges.contains(&i) {
                        *e
                    } else {
                        (DVec2::splat(1e9), DVec2::splat(1e9))
                    }
                })
                .collect(),
        };
        // snow guards hold it: μ1 not below that of a flat roof
        let mu = mu1(tables, if s.snow_guards { 0.0 } else { pitch });
        let ce = value(tables, T_SNOW_EXPOSURE, &s.exposure, "value");
        let ct = value(tables, T_SNOW_EXPOSURE, "Ct", "value");
        let roof_s = out
            .sk
            .zip(mu)
            .zip(ce.zip(ct))
            .map(|((sk, m), (ce, ct))| m * ce * ct * sk);
        let (min, max) = outline.iter().fold(
            (DVec2::splat(f64::MAX), DVec2::splat(f64::MIN)),
            |(a, b), p| (a.min(*p), b.max(*p)),
        );
        let mut row = AreaRow {
            id: e.id,
            name: e.name.clone(),
            storey: level_name(model, r.level),
            roof: true,
            area: 0.0,
            pitch,
            gk: g_slope / cos,
            parts,
            members: 0.0,
            roofing,
            qk: None,
            partitions: None,
            sk: out.sk,
            s: roof_s,
            supports: vec![],
            unsupported: 0.0,
            centres: vec![],
            bounds: vec![],
        };
        let mut pts = vec![];
        let mut x = min.x + step / 2.0;
        while x < max.x {
            let mut y = min.y + step / 2.0;
            while y < max.y {
                let p = DVec2::new(x, y);
                y += step;
                if polygon::contains(&outline, p)
                    && !r.holes.iter().any(|h| polygon::contains(h, p))
                {
                    pts.push(p);
                }
            }
            x += step;
        }
        row.area = pts.len() as f64 * da;
        row.bounds = bisectors(&outline, &r.holes, &cands, &groups, min, max, step);
        if row.area <= 0.0 {
            continue;
        }
        let members: f64 = member_weight
            .iter()
            .filter(|(p, _)| polygon::contains(&outline, *p))
            .map(|m| m.1)
            .sum();
        row.members = (members / row.area).max(0.0) + 0.0; // never -0,00
                                                           // the roof's imposed load H (not accessible, maintenance only) is
                                                           // never taken with the snow (STN EN 1991-1-1, 3.3.2(1)): the
                                                           // larger of the two goes down (George 2026-12-10: "prečo je qk
                                                           // všade nulové?")
                                                           // per m² of the roof's plan, as the snow (STN EN 1991-1-1,
                                                           // 6.3.4.2(1): "related to the projected area of the roof")
        let roof_q = roof_h(tables, pitch);
        let (q_roof, s_roof) = match (roof_q, roof_s) {
            (Some(h), Some(sn)) if h > sn + 1e-9 && !snow => {
                row.qk = Some(h);
                h_over_snow.push((e.id, h, sn));
                out.warnings.push(format!(
                    "{}: zaťaženie strechy kategórie H qk = {} kN/m² pôdorysu je väčšie ako sneh s = {} kN/m² – rozhoduje H, sneh sa s ním nekombinuje (STN EN 1991-1-1, 3.3.2(1)).",
                    e.name,
                    f2(h),
                    f2(sn)
                ));
                (Some(h), Some(0.0))
            }
            (_, sn) => (Some(0.0), sn),
        };
        let per_m2 = Load {
            g: row.gk + row.members + row.roofing,
            q: q_roof,
            s: s_roof,
        };
        if roof_s.is_none() {
            out.warnings.push(format!(
                "{}: sneh na streche s = μ1·Ce·Ct·sk – {} doplní sa z normy (STN EN 1991-1-3).",
                e.name,
                if out.sk.is_none() {
                    "snehová oblasť nie je zadaná; μ1, Ce, Ct"
                } else {
                    "μ1, Ce, Ct"
                }
            ));
        }
        let mut claimed = false;
        // the wind on it, when its trusses carry it
        let rw = if trusses.iter().any(|t| t.roof == Some(e.id)) {
            match roof_wind(r, r.base(model), tables, s) {
                Ok(w) => {
                    out.wind.push(WindRow {
                        roof: e.name.clone(),
                        form: w.form.label().into(),
                        ze: w.ze,
                        qp: w.qp,
                        e: w.e_min,
                        cases: w.names.clone(),
                    });
                    Some(w)
                }
                Err(why) => {
                    if !out.wind_missing.contains(&why) {
                        out.wind_missing.push(why);
                    }
                    None
                }
            }
        } else {
            None
        };
        for p in pts {
            if let Some((k, t)) = nearest_truss(&trusses, Some(e.id), None, p) {
                let tr = &mut trusses[k];
                // the walkable strip on its bottom chord, in its middle
                if let Some(q) = attic_q.filter(|_| {
                    matches!(tr.kind, truss::TrussKind::Common | truss::TrussKind::Girder)
                        && (t - tr.len / 2.0).abs() <= s.attic_width / 2.0
                }) {
                    tr.loads.push((
                        t,
                        Load {
                            g: s.attic_g.max(0.0) * da,
                            q: Some(q * da),
                            s: Some(0.0),
                        },
                    ));
                    tr.g_ceiling += s.attic_g.max(0.0) * da;
                    if !tr.ceilings.iter().any(|c| c == ATTIC) {
                        tr.ceilings.push(ATTIC.into());
                    }
                }
                if let Some(w) = &rw {
                    let mut v = w.at(p);
                    for x in v.iter_mut() {
                        *x *= da;
                    }
                    tr.wind.push((t, v));
                }
                tr.loads.push((t, per_m2.scaled(da)));
                tr.g_roof += per_m2.g * da;
                tr.area += da;
                share(&mut row, tr.id, p, da);
                claimed = true;
                continue;
            }
            let d: Vec<f64> = cands.iter().map(|c| seg_dist(p, c.a, c.b)).collect();
            let ed: Vec<f64> = groups.edges.iter().map(|e| seg_dist(p, e.0, e.1)).collect();
            match groups.pick(&d, &ed).map(|k| cands[k]) {
                Some(w) => {
                    add_to(&mut arriving, w.id, per_m2.scaled(da));
                    share(&mut row, w.id, p, da);
                }
                None => row.unsupported += da,
            }
        }
        finish(&mut row);
        if claimed {
            // the trusses carry it: no shares between walls to draw
            row.bounds.clear();
        }
        if row.unsupported > 0.01 {
            out.warnings.push(format!(
                "{}: {:.2} m² bez podpory (pod odkvapom nie je nosná stena).",
                e.name, row.unsupported
            ));
        }
        out.areas.push(row);
    }

    // the ceilings hung under the trusses (podhľad, its insulation)
    if !trusses.is_empty() {
        for e in model.iter() {
            let ElementKind::Ceiling(c) = &e.kind else {
                continue;
            };
            let Some(outline) = c.outline(model) else {
                continue;
            };
            let (z0, _) = c.span(model);
            let (g, _) = build_up(model, e.id);
            if outline.len() < 3 {
                continue;
            }
            if g <= 0.0 {
                out.warnings.push(format!(
                    "Podhľad {}: jeho materiály nemajú objemovú hmotnosť – do väzníkov nie je započítaný.",
                    e.mark.clone().unwrap_or_else(|| e.name.clone())
                ));
                continue;
            }
            let (min, max) = outline.iter().fold(
                (DVec2::splat(f64::MAX), DVec2::splat(f64::MIN)),
                |(a, b), p| (a.min(*p), b.max(*p)),
            );
            let mut x = min.x + step / 2.0;
            while x < max.x {
                let mut y = min.y + step / 2.0;
                while y < max.y {
                    let p = DVec2::new(x, y);
                    y += step;
                    if !polygon::contains(&outline, p) {
                        continue;
                    }
                    if let Some((k, t)) = nearest_truss(&trusses, None, Some(z0), p) {
                        let name = e.mark.clone().unwrap_or_else(|| e.name.clone());
                        if !trusses[k].ceilings.contains(&name) {
                            trusses[k].ceilings.push(name);
                        }
                        trusses[k].g_ceiling += g * da;
                        trusses[k].loads.push((
                            t,
                            Load {
                                g: g * da,
                                q: Some(0.0),
                                s: Some(0.0),
                            },
                        ));
                    }
                }
                x += step;
            }
        }
    }
    let timber_w = value(tables, T_ROOF_LOADS, "timber_c24", "value");
    // the drifted snow's share on the lee side (FINE / EN 1991-1-3 5.3.3)
    let snow_drift = value(tables, "stat_timber_coef", "snow_drift", "value");
    let names = framing::positions(model, true);
    let mark = |id: ElementId| -> String {
        names
            .iter()
            .find(|p| p.members.contains(&id))
            .map(|p| p.mark.clone())
            .or_else(|| model.get(id).and_then(|e| e.mark.clone()))
            .unwrap_or_else(|| model.get(id).map(|e| e.name.clone()).unwrap_or_default())
    };
    // the jack trusses first, then the girders they hang on
    let mut done = vec![false; trusses.len()];
    loop {
        let ready = (0..trusses.len()).find(|&i| {
            !done[i]
                && !trusses.iter().enumerate().any(|(j, o)| {
                    !done[j] && j != i && o.supports.iter().any(|s| s.id == trusses[i].id)
                })
        });
        let Some(i) = ready.or_else(|| (0..trusses.len()).find(|&i| !done[i])) else {
            break;
        };
        done[i] = true;
        let tin = trusses[i].clone();
        let Some(e) = model.get(tin.id) else { continue };
        let mut row = TrussRow {
            id: tin.id,
            name: mark(tin.id),
            kind: tin.kind,
            plies: tin.plies,
            storey: level_name(model, tin.level),
            length: tin.len,
            height: truss::geometry(model, e).map_or(0.0, |g| g.height),
            area: tin.area,
            width: tin.area / tin.len,
            own: None,
            own_source: String::new(),
            total: Load::ZERO,
            g_roof: tin.g_roof,
            g_ceiling: tin.g_ceiling,
            g_hung: tin.hung.g,
            ceilings: tin.ceilings.clone(),
            reactions: vec![],
            notes: vec![],
            h_not_snow: false,
        };
        // its roof's H instead of the snow: why Sk is nought
        if let Some((_, h, sn)) = h_over_snow.iter().find(|x| Some(x.0) == tin.roof) {
            row.h_not_snow = true;
            row.notes.push(format!(
                "sneh na streche s = {} kN/m² < zaťaženie strechy kategórie H qk = {} kN/m² pôdorysu: rozhoduje H (je v Qk), sneh sa s ním nekombinuje, preto Sk = 0 (STN EN 1991-1-1, 3.3.2(1))",
                f2(*sn),
                f2(*h)
            ));
        }
        // its own weight: the maker's, else its timber and nail plates
        let tr = truss::of(e).cloned().unwrap_or_default();
        let own = match tr.mass.filter(|m| *m > 0.0) {
            Some(kg) => {
                row.own_source = format!("výrobca {} kg", f2(kg).replace(",00", ""));
                Some(kg * GRAVITY / 1000.0)
            }
            None => match (truss::geometry(model, e), timber_w) {
                (Some(g), Some(w)) => {
                    let v = g.volume();
                    row.own_source = format!(
                        "drevo {} m³ × {} kN/m³ + styčníkové dosky {} %",
                        format!("{v:.4}").replace('.', ","),
                        f2(w),
                        f2(NAIL_PLATES * 100.0)
                    );
                    Some(v * w * (1.0 + NAIL_PLATES))
                }
                _ => {
                    row.notes.push(
                        "vlastná tiaž: chýba hmotnosť od výrobcu aj objemová tiaž dreva (roof_loads, timber_c24)"
                            .into(),
                    );
                    None
                }
            },
        };
        row.own = own;
        // what its permanent load is made of (George 2026-12-08: "či
        // započítavame aj podhľad")
        {
            let mut gk = vec![];
            if let Some(w) = own {
                gk.push(format!("vl. tiaž {}", f2(w)));
            }
            gk.push(format!("strecha {}", f2(tin.g_roof)));
            if tin.g_ceiling > 0.0 {
                gk.push(format!(
                    "podhľad s izoláciou {} ({})",
                    f2(tin.g_ceiling),
                    tin.ceilings.join(", ")
                ));
            } else {
                gk.push("podhľad 0 (žiadny pod ním)".into());
            }
            if tin.hung.g.abs() > 1e-6 {
                gk.push(format!("zavesené väzníky {}", f2(tin.hung.g)));
            }
            row.notes.insert(0, format!("Gk = {} kN", gk.join(" + ")));
            if let Some(q) = attic_q.filter(|_| tin.ceilings.iter().any(|c| c == ATTIC)) {
                row.notes.insert(
                    1,
                    format!(
                        "{ATTIC} v strede š. {} m: qk {} kN/m², podlaha {} kN/m²",
                        f2(s.attic_width),
                        f2(q),
                        f2(s.attic_g)
                    ),
                );
            }
        }
        let mut loads: Vec<(f64, Load)> = tin.loads.clone();
        if let Some(w) = own {
            let n = (tin.len / 0.1).ceil().max(1.0) as usize;
            for k in 0..n {
                loads.push((
                    (k as f64 + 0.5) * tin.len / n as f64,
                    Load {
                        g: w / n as f64,
                        q: Some(0.0),
                        s: Some(0.0),
                    },
                ));
            }
        }
        // binned at 5 cm
        let mut binned: Vec<(f64, Load)> = vec![];
        for (t, l) in loads {
            let t = ((t / 0.05).round() * 0.05).clamp(0.0, tin.len);
            match binned.iter_mut().find(|b| (b.0 - t).abs() < 1e-9) {
                Some(b) => b.1 = b.1.plus(l),
                None => binned.push((t, l)),
            }
        }
        row.total = binned.iter().fold(Load::ZERO, |a, b| a.plus(b.1));
        let s_ok = row.total.s.is_some();
        let q_ok = row.total.q.is_some();
        // the snow on either side of the ridge as its own case too: the
        // drifted arrangements μ1|μ1, k·μ1|μ1 and μ1|k·μ1 (STN EN 1991-1-3,
        // 5.3.3; k = snow_drift), each support taking the worst
        let apex = truss::geometry(model, e).and_then(|g| {
            let own = truss::of(e).is_some_and(|t| t.own.is_some());
            let tops: Vec<DVec2> = g
                .members
                .iter()
                .skip(usize::from(!own))
                .filter(|m| m.chord)
                .flat_map(|m| [m.a, m.b])
                .collect();
            let high = tops.iter().map(|p| p.y).fold(f64::MIN, f64::max);
            let xs: Vec<f64> = tops
                .iter()
                .filter(|p| p.y > high - 0.001)
                .map(|p| p.x)
                .collect();
            let (a, b) = xs
                .iter()
                .fold((f64::MAX, f64::MIN), |(a, b), x| (a.min(*x), b.max(*x)));
            (a <= b).then_some((a + b) / 2.0)
        });
        let drift = snow_drift.filter(|_| apex.is_some() && s_ok);
        let as4: Vec<(f64, [f64; 4])> = binned
            .iter()
            .map(|(t, l)| {
                let sn = l.s.unwrap_or(0.0);
                let left = match apex {
                    Some(x) if *t < x => sn,
                    _ => 0.0,
                };
                (*t, [l.g, l.q.unwrap_or(0.0), sn, left])
            })
            .collect();
        let snow = |r: &[f64; 4]| -> f64 {
            match drift {
                Some(k) => {
                    let (l, rr) = (r[3], r[2] - r[3]);
                    r[2].max(k * l + rr).max(l + k * rr)
                }
                None => r[2],
            }
        };
        let at: Vec<f64> = tin.supports.iter().map(|s| s.t).collect();
        // the wind's cases, each on its own (binned at 5 cm like the rest)
        let mut wl: Vec<(f64, [f64; wind::CASES])> = vec![];
        for (t, v) in &tin.wind {
            let t = ((t / 0.05).round() * 0.05).clamp(0.0, tin.len);
            match wl.iter_mut().find(|b| (b.0 - t).abs() < 1e-9) {
                Some(b) => {
                    for (a, x) in b.1.iter_mut().zip(v) {
                        *a += x;
                    }
                }
                None => wl.push((t, *v)),
            }
        }
        let wind_cont = (!wl.is_empty())
            .then(|| crate::beamcalc::reactions(0.0, tin.len, &at, &wl))
            .flatten();
        let wind_simple = match at.len() {
            0..=2 => None,
            _ => (!wl.is_empty())
                .then(|| crate::beamcalc::hinged(0.0, tin.len, &at, &wl))
                .flatten(),
        };
        let g_inf = value(tables, T_COMBINATION, "gamma_G_inf", "value");
        let g_q = value(tables, T_COMBINATION, "gamma_Q", "value");
        let solved = crate::beamcalc::reactions(0.0, tin.len, &at, &as4)
            .map(|rs| rs.iter().map(|r| [r[0], r[1], snow(r)]).collect::<Vec<_>>());
        // with inner supports, each also as over simple spans: what goes
        // down into the structure is the larger of the two (a truss isn't
        // as stiff all along as the continuous beam takes it)
        let simple = match at.len() {
            0..=2 => None,
            _ => crate::beamcalc::hinged(0.0, tin.len, &at, &as4)
                .map(|rs| rs.iter().map(|r| [r[0], r[1], snow(r)]).collect::<Vec<_>>()),
        };
        if let Some(k) = drift.filter(|_| !row.h_not_snow) {
            row.notes.push(format!(
                "sneh: najnepriaznivejšie z rozložení μ1|μ1, {k}·μ1|μ1, μ1|{k}·μ1 (STN EN 1991-1-3, 5.3.3)",
                k = f2(k)
            ));
        }
        match solved {
            None => {
                let msg = match tin.supports.len() {
                    0 => "väzník nemá podporu (pod ním nie je nosná stena, prievlak, stĺp ani nosný väzník)".to_string(),
                    _ => "väzník má len jednu podporu".to_string(),
                };
                out.warnings.push(format!("{}: {msg}.", row.name));
                row.notes.push(msg);
            }
            Some(rs) => {
                for (k, (sup, r)) in tin.supports.iter().zip(rs).enumerate() {
                    let l = Load {
                        g: r[0],
                        q: q_ok.then_some(r[1]),
                        s: s_ok.then_some(r[2]),
                    };
                    let down = match simple.as_ref().and_then(|x| x.get(k)) {
                        Some(h) => Load {
                            g: r[0].max(h[0]).max(0.0),
                            q: q_ok.then_some(r[1].max(h[1]).max(0.0)),
                            s: s_ok.then_some(r[2].max(h[2]).max(0.0)),
                        },
                        None => l,
                    };
                    if r[0] + r[1] + r[2] < -1e-6 || r[0] < -1e-6 {
                        row.notes.push(format!(
                            "ťah (nadvihnutie) v podpore {}: kotviť",
                            mark(sup.id)
                        ));
                    }
                    let name = match sup.kind {
                        truss::SupportKind::Wall => label_of(sup.id),
                        _ => mark(sup.id),
                    };
                    // the wind: the most down and up of all its cases,
                    // the continuous beam's and the simple spans'
                    let wind = wind_cont.as_ref().and_then(|c| c.get(k)).map(|c| {
                        let h = wind_simple.as_ref().and_then(|x| x.get(k));
                        let most = |v: &[f64; wind::CASES]| {
                            v.iter()
                                .fold((0.0_f64, 0.0_f64), |(p, l), x| (p.max(*x), l.min(*x)))
                        };
                        let (pc, lc) = most(c);
                        let (ph, lh) = h.map_or((pc, lc), most);
                        let (push, lift) = (pc.max(ph), lc.min(lh));
                        // lifting by design, each model with its own G (in
                        // its favour, γG,inf), the worse of the two
                        let gh = simple
                            .as_ref()
                            .and_then(|x| x.get(k))
                            .map_or(r[0], |h| h[0]);
                        let uplift_ed = g_inf
                            .zip(g_q)
                            .map(|(gi, gq)| (gi * r[0] + gq * lc).min(gi * gh + gq * lh))
                            .filter(|v| *v < -1e-6 && lift < 0.0);
                        WindReaction {
                            push,
                            lift,
                            uplift_ed,
                        }
                    });
                    if let Some(u) = wind.and_then(|w| w.uplift_ed) {
                        row.notes.push(format!(
                            "vietor nadvihuje v podpore {name}: Fd = {} kN (γG,inf·G + γQ·W) – kotviť",
                            f2(u)
                        ));
                    }
                    // the girder carries the jack's wind, case by case
                    if sup.kind == truss::SupportKind::Truss {
                        if let Some(c) = wind_cont.as_ref().and_then(|c| c.get(k)) {
                            if let Some(g) = trusses.iter_mut().find(|x| x.id == sup.id) {
                                let t = (sup.at - g.a).dot(g.dir).clamp(0.0, g.len);
                                g.wind.push((t, *c));
                            }
                        }
                    }
                    match sup.kind {
                        truss::SupportKind::Wall | truss::SupportKind::Beam => {
                            add_to(&mut arriving, sup.id, down);
                            truss_points.push((sup.id, sup.at, down, row.name.clone()));
                        }
                        truss::SupportKind::Truss => {
                            if let Some(g) = trusses.iter_mut().find(|x| x.id == sup.id) {
                                let t = (sup.at - g.a).dot(g.dir).clamp(0.0, g.len);
                                g.loads.push((t, down));
                                g.hung = g.hung.plus(down);
                            }
                        }
                        truss::SupportKind::Column => add_to(&mut arriving, sup.id, down),
                    }
                    if (down.g - l.g).abs() > 0.005
                        || (down.s.unwrap_or(0.0) - l.s.unwrap_or(0.0)).abs() > 0.005
                    {
                        row.notes.push(format!(
                            "do podpory {name}: G {} / Q {} / S {} kN (prosté polia)",
                            f2(down.g),
                            down.q.map_or("—".into(), f2),
                            down.s.map_or("—".into(), f2)
                        ));
                    }
                    row.reactions.push(Reaction {
                        onto: sup.id,
                        onto_name: name,
                        kind: sup.kind,
                        t: sup.t,
                        at: sup.at,
                        r: l,
                        down,
                        wind,
                    });
                }
                if tin.supports.len() > 2 {
                    row.notes.push(
                        "vnútorné podpery: spojitý nosník s konštantnou tuhosťou EI (metóda tuhostí); do stien a prievlakov ide väčšia z reakcií spojitého nosníka a prostých polí"
                            .into(),
                    );
                }
            }
        }
        out.trusses.push(row);
    }
    out.trusses
        .sort_by(|a, b| a.name.cmp(&b.name).then(a.id.cmp(&b.id)));
    if !out.trusses.is_empty() {
        for why in &out.wind_missing {
            out.warnings
                .push(format!("Väzníky: vietor nie je spočítaný – {why}."));
        }
        if !out.wind.is_empty() {
            out.warnings.push(
                "Väzníky: vietor zvislou zložkou qp(ze)·cpe,10 (STN EN 1991-1-4/NA, tab. 7.2/NA–7.5/NA; pod presahom tlak steny tab. 7.1); vnútorný tlak cpi sa neuvažuje (uzavretý podstrešný priestor), vodorovná zložka ide do stuženia. Kotvenie väzníkov posúdi výrobca."
                    .into(),
            );
        }
    }

    // the columns' heads: where beams may rest
    let columns: Vec<(ElementId, DVec2, f64)> = model
        .iter()
        .filter_map(|e| match &e.kind {
            // the column itself, not the boards round it nor the XPS beside
            // one in a wall (they stand next to it, nearer a beam's end)
            ElementKind::Column(c)
                if c.framing.is_none()
                    && creabim_core::wrap::piece_of(e).is_none()
                    && !c.in_wall.as_ref().is_some_and(|w| w.of.is_some()) =>
            {
                let base = elevation(model, c.level) + c.base_offset;
                let h = match c.top {
                    creabim_core::WallTop::UpToLevel { level, offset } => {
                        elevation(model, level) + offset - base
                    }
                    _ => c
                        .height
                        .unwrap_or_else(|| model.level(c.level).map_or(0.0, |l| l.height)),
                };
                Some((e.id, c.position, base + h))
            }
            _ => None,
        })
        .collect();
    // beams: line load, half to each end's wall; the lintels between
    // supports go with the walls, under the ones standing on them
    let free = free_lintels(model);
    // an RC beam between supports goes by its P position, as the
    // drawings mark it (George 2026-12-11)
    let p_marks: std::collections::HashMap<ElementId, String> =
        creabim_core::structural::lintel_positions(model)
            .into_iter()
            .flat_map(|p| {
                let m = p.mark;
                p.groups
                    .into_iter()
                    .flatten()
                    .map(move |id| (id, m.clone()))
            })
            .collect();
    // the timber floors' joists by their positions' marks (D-01…)
    let joist_marks: std::collections::HashMap<ElementId, String> = framing::positions(model, true)
        .into_iter()
        .filter(|p| p.role == framing::Role::Joist)
        .flat_map(|p| {
            let m = p.mark;
            p.members.into_iter().map(move |id| (id, m.clone()))
        })
        .collect();
    let timber_g = value(tables, T_ROOF_LOADS, "timber_c24", "value");
    // what each end of a beam rests on: a column, a wall or – a floor's
    // joist (George 2026-12-19) – the beam it butts into, at m along it
    #[derive(Clone, Copy, PartialEq)]
    enum Rest {
        Column(ElementId),
        Wall(ElementId),
        Beam(ElementId, f64),
        Nothing,
    }
    let todo: Vec<&Support> = beams.iter().filter(|b| !free.contains(&b.id)).collect();
    let rest_of = |b: &Support, end: DVec2| -> Rest {
        if let Some(c) = columns
            .iter()
            .filter(|c| c.1.distance(end) < 0.3 && (c.2 - b.base).abs() < 0.6)
            .min_by(|x, y| x.1.distance(end).total_cmp(&y.1.distance(end)))
        {
            return Rest::Column(c.0);
        }
        if b.joist {
            let d = (b.b - b.a).normalize_or_zero();
            if let Some(o) = todo
                .iter()
                .filter(|o| o.id != b.id)
                .filter(|o| (o.b - o.a).normalize_or_zero().perp_dot(d).abs() > 0.5)
                .filter(|o| seg_dist(end, o.a, o.b) <= o.thick / 2.0 + 0.03)
                .filter(|o| b.base >= o.base - 0.01 && b.top <= o.top + 0.05)
                .min_by(|x, y| seg_dist(end, x.a, x.b).total_cmp(&seg_dist(end, y.a, y.b)))
            {
                let len = o.a.distance(o.b).max(1e-9);
                let t = (end - o.a).dot((o.b - o.a) / len).clamp(0.0, len);
                return Rest::Beam(o.id, t);
            }
        }
        match walls
            .iter()
            .filter(|w| (w.top - b.base).abs() < 0.6 || (w.top - b.top).abs() < 0.6)
            .min_by(|x, y| seg_dist(end, x.a, x.b).total_cmp(&seg_dist(end, y.a, y.b)))
            .filter(|w| seg_dist(end, w.a, w.b) < w.thick / 2.0 + 0.3)
        {
            Some(w) => Rest::Wall(w.id),
            None => Rest::Nothing,
        }
    };
    let rests: Vec<[Rest; 2]> = todo
        .iter()
        .map(|b| [rest_of(b, b.a), rest_of(b, b.b)])
        .collect();
    // a beam before the beams it rests on: their loads take its reactions
    let mut order: Vec<usize> = vec![];
    let mut done = vec![false; todo.len()];
    while order.len() < todo.len() {
        let before = order.len();
        for i in 0..todo.len() {
            if done[i] {
                continue;
            }
            let waits = (0..todo.len()).any(|j| {
                !done[j]
                    && j != i
                    && rests[j]
                        .iter()
                        .any(|r| matches!(r, Rest::Beam(id, _) if *id == todo[i].id))
            });
            if !waits {
                done[i] = true;
                order.push(i);
            }
        }
        if order.len() == before {
            // beams resting on each other in a ring: the rest as they come
            for (i, d) in done.iter_mut().enumerate() {
                if !*d {
                    *d = true;
                    order.push(i);
                }
            }
        }
    }
    // point loads from the beams resting on a beam: on it, m along it
    let mut points: Vec<(ElementId, f64, Load)> = vec![];
    for &i in &order {
        let b = todo[i];
        let len = b.a.distance(b.b);
        let got = arriving
            .iter()
            .find(|x| x.0 == b.id)
            .map(|x| x.1)
            .unwrap_or(Load::ZERO);
        let (own_g, _) = build_up(model, b.id);
        let mut own = own_g * b.thick;
        if b.joist && own <= 0.0 {
            match timber_g {
                Some(g) => own = g * b.thick * (b.top - b.base),
                None => out.warnings.push(format!(
                    "Tiaž stropného trámu {}: chýba objemová tiaž dreva (tabuľka roof_loads, timber_c24).",
                    joist_marks.get(&b.id).cloned().unwrap_or_default()
                )),
            }
        }
        let spread = got.plus(Load {
            g: own * len,
            q: Some(0.0),
            s: Some(0.0),
        });
        let mine: Vec<(f64, Load)> = points
            .iter()
            .filter(|p| p.0 == b.id)
            .map(|p| (p.1, p.2))
            .collect();
        let pointed = mine.iter().fold(Load::ZERO, |a, p| a.plus(p.1));
        let total = spread.plus(pointed);
        // each end's share: half the spread load, the points by lever
        let mut ends = [spread.scaled(0.5), spread.scaled(0.5)];
        for (t, l) in &mine {
            let k = if len > 1e-9 {
                (t / len).clamp(0.0, 1.0)
            } else {
                0.5
            };
            ends[0] = ends[0].plus(l.scaled(1.0 - k));
            ends[1] = ends[1].plus(l.scaled(k));
        }
        let mut row = LineRow {
            id: b.id,
            kind: LineKind::Beam,
            name: match model.get(b.id).and_then(|e| e.mark.clone()) {
                Some(m) if !m.trim().is_empty() => m,
                _ => match (p_marks.get(&b.id), joist_marks.get(&b.id)) {
                    (Some(m), _) => format!("Prievlak {m}"),
                    (None, Some(m)) => format!("Stropný trám {m}"),
                    (None, None) => format!("Prievlak {:02}", out.beams.len() + 1),
                },
            },
            storey: String::new(),
            length: len,
            top: got.plus(pointed).scaled(1.0 / len.max(1e-9)),
            own,
            base: total.scaled(1.0 / len.max(1e-9)),
            width: b.thick,
            onto: vec![],
            ring: None,
            notes: vec![],
            lintel: None,
            ends,
            ends_onto: [None; 2],
            spread: spread.scaled(1.0 / len.max(1e-9)),
            points: mine.clone(),
        };
        let sum = |l: &Load| l.g + l.q.unwrap_or(0.0) + l.s.unwrap_or(0.0);
        for k in 0..2 {
            let r = ends[k];
            match rests[i][k] {
                Rest::Column(c) => {
                    add_to(&mut arriving, c, r);
                    row.notes
                        .push(format!("reakcia {:.2} kN (G {:.2}) do stĺpa", sum(&r), r.g));
                    row.onto.push(c);
                    row.ends_onto[k] = Some(c);
                }
                Rest::Wall(w) => {
                    add_to(&mut arriving, w, r);
                    row.onto.push(w);
                    row.ends_onto[k] = Some(w);
                    row.notes
                        .push(format!("reakcia {:.2} kN (G {:.2}) do steny", sum(&r), r.g));
                }
                Rest::Beam(o, t) => {
                    points.push((o, t, r));
                    row.onto.push(o);
                    row.ends_onto[k] = Some(o);
                    row.notes.push(format!(
                        "reakcia {:.2} kN (G {:.2}) do trámu {}",
                        sum(&r),
                        r.g,
                        joist_marks.get(&o).cloned().unwrap_or_default()
                    ));
                }
                Rest::Nothing => row.notes.push("koniec bez podpory".into()),
            }
        }
        if let Some(e) = model.get(b.id) {
            if let ElementKind::Beam(bm) = &e.kind {
                row.storey = level_name(model, bm.level);
            }
        }
        out.beams.push(row);
    }

    // walls from the top down: each one's load onto what is under it
    let mut order: Vec<&Support> = walls
        .iter()
        .chain(beams.iter().filter(|b| free.contains(&b.id)))
        .collect();
    order.sort_by(|a, b| b.base.total_cmp(&a.base));
    // the walls standing on a lintel between supports: the lintel, the
    // wall, its weight a m², its height, what its top carries a m besides
    // the trusses, the trusses on it, how long it stands on the lintel,
    // its load a m at its base
    #[allow(clippy::type_complexity)]
    let mut standing: Vec<(
        ElementId,
        ElementId,
        f64,
        f64,
        Load,
        Vec<(DVec2, Load, String)>,
        f64,
        Load,
    )> = vec![];
    let mut free_n = 0;
    let footings: Vec<(ElementId, DVec2, DVec2, f64, f64)> = model
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::Footing(f)
                if f.kind == creabim_core::FootingKind::Strip && f.start.distance(f.end) > 0.05 =>
            {
                let (a, b) = match f.host.and_then(|h| model.get(h)).map(|h| &h.kind) {
                    Some(ElementKind::Wall(w)) => (w.start, w.end),
                    _ => (f.start, f.end),
                };
                Some((e.id, a, b, f.width, f.thickness))
            }
            _ => None,
        })
        .collect();
    let openings: Vec<(ElementId, ElementId, f64, f64, f64, f64)> = model
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::Opening(o) => Some((e.id, o.host, o.offset, o.width, o.sill, o.height)),
            _ => None,
        })
        .collect();
    let rings: Vec<(ElementId, DVec2, DVec2, f64)> = model
        .iter()
        .filter(|e| creabim_core::structural::is_ring_beam(e))
        .filter_map(|e| match &e.kind {
            ElementKind::Beam(b) => Some((
                e.id,
                b.start,
                b.end,
                elevation(model, b.level) + creabim_core::members::storey_height(model, b.level)
                    - b.top_offset,
            )),
            _ => None,
        })
        .collect();
    let lintels: Vec<(ElementId, ElementId)> = model
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::Beam(b) => Some((e.id, b.lintel.as_ref()?.opening?)),
            _ => None,
        })
        .collect();
    let marks = creabim_core::marks::marks(model);
    // the lintels' positions, K1… system, P1… reinforced concrete, by
    // their pieces (George 2026-12-10: the list names them so)
    let lintel_marks: std::collections::HashMap<ElementId, String> =
        creabim_core::structural::lintel_positions(model)
            .into_iter()
            .flat_map(|p| {
                let m = p.mark;
                p.groups
                    .into_iter()
                    .flatten()
                    .map(move |id| (id, m.clone()))
            })
            .collect();
    let mut on_footing: Vec<(ElementId, Load, Vec<ElementId>)> = vec![];
    for w in order {
        let Some(we) = model.get(w.id) else { continue };
        // a lintel between supports: what stands and lies on it, half to
        // each end's column or wall
        if let ElementKind::Beam(bm) = &we.kind {
            let Some(cast) = bm.lintel.as_ref().and_then(|l| l.cast) else {
                continue;
            };
            free_n += 1;
            let len = w.a.distance(w.b);
            if len < 0.05 {
                continue;
            }
            let dir = (w.b - w.a) / len;
            let bearing = cast.bearing.max(0.0);
            let clear = (len - 2.0 * bearing).max(0.05);
            let got = arriving
                .iter()
                .find(|x| x.0 == w.id)
                .map(|x| x.1)
                .unwrap_or(Load::ZERO);
            let (own_g, _) = build_up(model, w.id);
            let own = own_g * w.thick;
            let total = got.plus(Load {
                g: own * len,
                q: Some(0.0),
                s: Some(0.0),
            });
            let on: Vec<_> = standing.iter().filter(|x| x.0 == w.id).collect();
            // the longest wall on it is the masonry over it; the others'
            // loads and what lies on it straight (slabs, roofs) on its top
            let main = on.iter().max_by(|a, b| a.6.total_cmp(&b.6));
            let walls_on = on.iter().fold(Load::ZERO, |a, x| a.plus(x.7.scaled(x.6)));
            let direct = Load {
                g: got.g - walls_on.g,
                q: got.q.zip(walls_on.q).map(|(a, b)| a - b),
                s: got.s.zip(walls_on.s).map(|(a, b)| a - b),
            };
            let others = on
                .iter()
                .filter(|x| main.is_none_or(|m| m.1 != x.1))
                .fold(Load::ZERO, |a, x| a.plus(x.7.scaled(x.6)));
            let extra = direct.plus(others).scaled(1.0 / len);
            let mut notes: Vec<String> = vec!["medzi podperami".into()];
            let lintel = match main {
                Some(m) => {
                    notes.push(format!("na ňom stojí {}", label_of(m.1)));
                    LintelLoad {
                        wall_g: m.2,
                        // from its underside, as over an opening
                        over: m.3 + bm.depth,
                        rest: m.4.plus(extra),
                        points: m
                            .5
                            .iter()
                            .map(|(p, l, n)| ((*p - w.a).dot(dir) - bearing, *l, n.clone()))
                            .collect(),
                        ends: [None, None],
                    }
                }
                None => LintelLoad {
                    wall_g: 0.0,
                    over: 0.0,
                    rest: extra,
                    points: vec![],
                    ends: [None, None],
                },
            };
            let name = match lintel_marks.get(&w.id).cloned().or(we.mark.clone()) {
                Some(m) if !m.trim().is_empty() => m,
                _ => format!("ŽB preklad {:02}", free_n),
            };
            let mut row = LineRow {
                id: w.id,
                kind: LineKind::Lintel,
                name,
                storey: level_name(model, bm.level),
                length: clear,
                top: got.scaled(1.0 / len),
                own,
                base: total.scaled(1.0 / len),
                width: w.thick,
                onto: vec![],
                ring: None,
                notes,
                lintel: Some(lintel),
                ends: [Load::ZERO; 2],
                ends_onto: [None; 2],
                spread: Load::ZERO,
                points: vec![],
            };
            let reach = bearing + 0.3;
            for (i, end) in [w.a, w.b].into_iter().enumerate() {
                // the support's face, the span's side of its bearing
                let inward = if i == 0 { dir } else { -dir };
                let face = end + inward * bearing;
                if let Some(c) = columns
                    .iter()
                    .filter(|c| c.1.distance(end) < reach && c.2 > w.base - 0.05)
                    .min_by(|x, y| x.1.distance(end).total_cmp(&y.1.distance(end)))
                {
                    add_to(&mut arriving, c.0, total.scaled(0.5));
                    row.notes.push(format!(
                        "reakcia {:.2} kN (G {:.2}) do stĺpa",
                        total.g / 2.0 + total.q.unwrap_or(0.0) / 2.0 + total.s.unwrap_or(0.0) / 2.0,
                        total.g / 2.0
                    ));
                    row.onto.push(c.0);
                    continue;
                }
                let under = walls
                    .iter()
                    .filter(|u| {
                        // under the lintel's underside, reaching up to
                        // it at least (a wall running on holds it too)
                        u.base < w.base - 0.3 && u.top > w.base - 0.05
                    })
                    .min_by(|x, y| seg_dist(end, x.a, x.b).total_cmp(&seg_dist(end, y.a, y.b)))
                    .filter(|u| seg_dist(end, u.a, u.b) < u.thick / 2.0 + reach);
                match under {
                    Some(u) => {
                        add_to(&mut arriving, u.id, total.scaled(0.5));
                        row.onto.push(u.id);
                        let ul = u.a.distance(u.b);
                        if let (Some((material, thick)), true) =
                            (core_layer(model, u.id), ul > 0.05)
                        {
                            let ud = (u.b - u.a) / ul;
                            let along = ud.dot(dir).abs() > 0.9;
                            let at = |p: DVec2| (p - u.a).dot(ud).clamp(0.0, ul);
                            let room = if along {
                                // from the face away from the span, and
                                // on the span's side
                                let (f, e) = (at(face), at(end));
                                let r = room_on(model, u.id, ul, f.min(e), f.max(e));
                                let away = if e >= f {
                                    r[1] + (e - f)
                                } else {
                                    r[0] + (f - e)
                                };
                                let span = if e >= f { r[0] } else { r[1] };
                                [away, span]
                            } else {
                                let c = at(end);
                                room_on(model, u.id, ul, c - w.thick / 2.0, c + w.thick / 2.0)
                            };
                            if let Some(ll) = row.lintel.as_mut() {
                                ll.ends[i] = Some(EndBearing {
                                    wall: u.id,
                                    material,
                                    thick,
                                    hc: (w.base - u.base).max(0.0),
                                    along,
                                    room,
                                });
                            }
                        }
                        row.notes.push(format!(
                            "reakcia {:.2} kN (G {:.2}) do steny",
                            total.g / 2.0
                                + total.q.unwrap_or(0.0) / 2.0
                                + total.s.unwrap_or(0.0) / 2.0,
                            total.g / 2.0
                        ));
                    }
                    None => {
                        row.notes.push("koniec bez podpory".into());
                        out.warnings.push(format!(
                            "{}: koniec prekladu nie je na stĺpe ani na nosnej stene.",
                            row.name
                        ));
                    }
                }
            }
            out.lintels.push(row);
            continue;
        }
        let ElementKind::Wall(wall) = &we.kind else {
            continue;
        };
        let len = w.a.distance(w.b);
        let got = arriving
            .iter()
            .find(|x| x.0 == w.id)
            .map(|x| x.1)
            .unwrap_or(Load::ZERO);
        let (g_m2, _) = build_up(model, w.id);
        let holes: f64 = openings
            .iter()
            .filter(|o| o.1 == w.id)
            .map(|o| o.3 * o.5)
            .sum();
        let own_total = g_m2 * (len * wall.height - holes).max(0.0);
        let own = own_total / len;
        let top = got.scaled(1.0 / len);
        let base = top.plus(Load {
            g: own,
            q: Some(0.0),
            s: Some(0.0),
        });
        let mut row = LineRow {
            id: w.id,
            kind: LineKind::Wall,
            name: label_of(w.id),
            storey: level_name(model, wall.level),
            length: len,
            top,
            own,
            base,
            width: w.thick,
            onto: vec![],
            ring: None,
            notes: vec![],
            lintel: None,
            ends: [Load::ZERO; 2],
            ends_onto: [None; 2],
            spread: Load::ZERO,
            points: vec![],
        };
        let dir = (w.b - w.a) / len;
        row.ring = rings
            .iter()
            .find(|(_, a, b, top)| {
                seg_dist(*a, w.a, w.b) < w.thick / 2.0 + 0.05
                    && seg_dist(*b, w.a, w.b) < w.thick / 2.0 + 0.05
                    && (top - w.top).abs() < 0.6
            })
            .map(|r| r.0);
        // lintels over its openings: what reaches the top, and the wall over
        let on_me: Vec<&(ElementId, DVec2, Load, String)> =
            truss_points.iter().filter(|x| x.0 == w.id).collect();
        let from_trusses = on_me.iter().fold(Load::ZERO, |a, x| a.plus(x.2));
        let rest = Load {
            g: top.g - from_trusses.g / len,
            q: top.q.zip(from_trusses.q).map(|(a, b)| a - b / len),
            s: top.s.zip(from_trusses.s).map(|(a, b)| a - b / len),
        };
        for o in openings.iter().filter(|o| o.1 == w.id) {
            let over = (wall.height - (o.4 + o.5)).max(0.0);
            let lintel = lintels
                .iter()
                .find(|x| x.1 == o.0)
                .map(|x| x.0)
                .or_else(|| beams_over(model, w.id, w, o.2, o.2 + o.3));
            // its effective span reaches past the opening by a1 = min(h/2,
            // bearing/2) each side (STN EN 1992-1-1, 5.3.2.2): the trusses
            // standing there load it too (George 2026-12-10: a truss 22 mm
            // by the opening's edge was left out of the note)
            let ai = match lintel.and_then(|l| model.get(l)).map(|e| &e.kind) {
                Some(ElementKind::Beam(b)) => {
                    (b.depth / 2.0).min(((b.length() - o.3) / 2.0).max(0.0) / 2.0)
                }
                _ => 0.0,
            };
            // the trusses standing over it, their reactions spread over
            // its span; never less than the wall's mean load
            let hits: Vec<&&(ElementId, DVec2, Load, String)> = on_me
                .iter()
                .filter(|x| {
                    let t = (x.1 - w.a).dot(dir);
                    t >= o.2 - ai - 1e-3 && t <= o.2 + o.3 + ai + 1e-3
                })
                .collect();
            let top = if hits.is_empty() || o.3 < 0.05 {
                top
            } else {
                let sum = hits.iter().fold(Load::ZERO, |a, x| a.plus(x.2));
                let conc = rest.plus(sum.scaled(1.0 / (o.3 + 2.0 * ai)));
                Load {
                    g: conc.g.max(top.g),
                    q: conc.q.zip(top.q).map(|(a, b)| a.max(b)),
                    s: conc.s.zip(top.s).map(|(a, b)| a.max(b)),
                }
            };
            let mut lnotes: Vec<String> = vec![];
            if !hits.is_empty() {
                let names: Vec<String> = hits.iter().map(|x| x.3.clone()).collect();
                lnotes.push(format!("nad ním väzníky {}", names.join(", ")));
            }
            let l = top.plus(Load {
                g: g_m2 * over,
                q: Some(0.0),
                s: Some(0.0),
            });
            let name = marks
                .get(&o.0)
                .cloned()
                .unwrap_or_else(|| model.get(o.0).map(|e| e.name.clone()).unwrap_or_default());
            // where it lies, after its mark
            lnotes.insert(0, format!("nad {name} ({})", label_of(w.id)));
            out.lintels.push(LineRow {
                id: lintel.unwrap_or(o.0),
                kind: LineKind::Lintel,
                name: lintel
                    .and_then(|l| lintel_marks.get(&l).cloned())
                    .unwrap_or_else(|| format!("bez prekladu – {name}")),
                storey: row.storey.clone(),
                length: o.3,
                top,
                own: g_m2 * over,
                base: l,
                width: w.thick,
                onto: vec![w.id],
                ring: None,
                lintel: Some(LintelLoad {
                    wall_g: g_m2,
                    over,
                    rest,
                    points: on_me
                        .iter()
                        .map(|x| ((x.1 - w.a).dot(dir) - o.2, x.2, x.3.clone()))
                        .collect(),
                    // its ends on the piers beside the opening
                    ends: core_layer(model, w.id).map_or([None, None], |(material, thick)| {
                        let piers = room_on(model, w.id, len, o.2, o.2 + o.3);
                        let end = |pier: f64| EndBearing {
                            wall: w.id,
                            material: material.clone(),
                            thick,
                            hc: o.4 + o.5,
                            along: true,
                            room: [pier, 0.0],
                        };
                        [Some(end(piers[0])), Some(end(piers[1]))]
                    }),
                }),
                ends: [Load::ZERO; 2],
                ends_onto: [None; 2],
                spread: Load::ZERO,
                points: vec![],
                notes: if lintel.is_none() {
                    let mut n = vec!["preklad nie je v modeli".to_string()];
                    n.extend(lnotes);
                    n
                } else {
                    lnotes
                },
            });
        }
        // what stands under it: lintels between supports, walls on its
        // line, else a strip footing
        let mut covered = 0.0;
        for l in beams
            .iter()
            .filter(|b| free.contains(&b.id) && (b.top - w.base).abs() < 0.1 && b.base < w.base)
        {
            let ld = (l.b - l.a).normalize_or_zero();
            if dir.perp_dot(ld).abs() > 0.05
                || seg_dist(l.a, w.a - dir * 1e3, w.b + dir * 1e3) > (w.thick + l.thick) / 2.0
            {
                continue;
            }
            let t0 = (l.a - w.a).dot(dir);
            let t1 = (l.b - w.a).dot(dir);
            let o = (t0.max(t1).min(len) - t0.min(t1).max(0.0)).max(0.0);
            if o < 0.05 {
                continue;
            }
            covered += o;
            add_to(&mut arriving, l.id, base.scaled(o));
            row.onto.push(l.id);
            standing.push((
                l.id,
                w.id,
                g_m2,
                wall.height,
                rest,
                on_me.iter().map(|x| (x.1, x.2, x.3.clone())).collect(),
                o,
                base,
            ));
        }
        for u in walls
            .iter()
            .filter(|u| u.id != w.id && (u.top - w.base).abs() < 0.6 && u.base < w.base - 0.3)
        {
            let ud = (u.b - u.a).normalize_or_zero();
            if dir.perp_dot(ud).abs() > 0.05 {
                continue;
            }
            if seg_dist(u.a, w.a - dir * 1e3, w.b + dir * 1e3) > (w.thick + u.thick) / 2.0 {
                continue;
            }
            let t0 = (u.a - w.a).dot(dir);
            let t1 = (u.b - w.a).dot(dir);
            let o = (t0.max(t1).min(len) - t0.min(t1).max(0.0)).max(0.0);
            if o < 0.05 {
                continue;
            }
            covered += o;
            add_to(&mut arriving, u.id, base.scaled(o));
            row.onto.push(u.id);
        }
        if covered < len * 0.5 {
            for f in &footings {
                let fd = (f.2 - f.1).normalize_or_zero();
                if dir.perp_dot(fd).abs() > 0.05
                    || seg_dist(f.1, w.a - dir * 1e3, w.b + dir * 1e3) > f.3 / 2.0 + 0.05
                {
                    continue;
                }
                let t0 = (f.1 - w.a).dot(dir);
                let t1 = (f.2 - w.a).dot(dir);
                let o = (t0.max(t1).min(len) - t0.min(t1).max(0.0)).max(0.0);
                if o < 0.05 {
                    continue;
                }
                covered += o;
                row.onto.push(f.0);
                match on_footing.iter_mut().find(|x| x.0 == f.0) {
                    Some(x) => {
                        x.1 = x.1.plus(base.scaled(o));
                        x.2.push(w.id);
                    }
                    None => on_footing.push((f.0, base.scaled(o), vec![w.id])),
                }
            }
        }
        if covered < len - (w.thick + 0.1).max(0.5) {
            let msg = format!(
                "nepodopretá dĺžka {:.2} m z {:.2} m (pod ňou nie je nosná stena ani základový pás)",
                (len - covered).max(0.0),
                len
            );
            out.warnings.push(format!("{}: {msg}.", label_of(w.id)));
            row.notes.push(msg);
        }
        out.walls.push(row);
    }
    out.walls.sort_by(|a, b| {
        let i = |r: &LineRow| {
            labels
                .iter()
                .position(|l| l.0 == r.id)
                .unwrap_or(usize::MAX)
        };
        i(a).cmp(&i(b))
    });
    out.lintels.sort_by_key(|a| natural(&a.name));
    // the trusses' beams by the names the take-down gave them
    for t in out.trusses.iter_mut() {
        for i in 0..t.reactions.len() {
            if t.reactions[i].kind != truss::SupportKind::Beam {
                continue;
            }
            let Some(b) = out.beams.iter().find(|b| b.id == t.reactions[i].onto) else {
                continue;
            };
            let was = std::mem::replace(&mut t.reactions[i].onto_name, b.name.clone());
            let old = format!(" {was}:");
            let new = format!(" {}:", b.name);
            for n in t.notes.iter_mut() {
                *n = n.replace(&old, &new);
            }
        }
    }

    // columns from the top down: what their beams, lintels and trusses
    // bring, their own weight, onto the column, pad or strip under them
    // (George 2026-12-10: "statika nepočíta základové pätky?")
    let unit_weight = |m: Option<ElementId>| -> Option<f64> {
        match &model.get(m?)?.kind {
            ElementKind::Material(mat) => mat.density.map(|d| d * GRAVITY / 1000.0),
            _ => None,
        }
    };
    let pads: Vec<(ElementId, Vec<DVec2>, f64, &creabim_core::Footing)> = model
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::Footing(f) if f.kind == creabim_core::FootingKind::Pad => {
                Some((e.id, f.pad_outline(model), f.top(model), f))
            }
            _ => None,
        })
        .collect();
    let mut cols: Vec<(String, f64, f64, ElementId)> =
        creabim_core::structural::column_positions(model)
            .into_iter()
            .flat_map(|p| {
                let (mark, bottom, top) = (p.mark, p.bottom, p.top);
                p.columns
                    .into_iter()
                    .map(move |id| (mark.clone(), bottom, top, id))
            })
            .collect();
    cols.sort_by(|a, b| b.1.total_cmp(&a.1));
    let mut on_pad: Vec<(ElementId, Load, Vec<String>)> = vec![];
    for (mark, bottom, top, id) in &cols {
        let Some(ElementKind::Column(c)) = model.get(*id).map(|e| &e.kind) else {
            continue;
        };
        let h = (top - bottom).max(0.0);
        // its section, and the boards and render round it, by density
        let mut own = 0.0;
        let mut notes: Vec<String> = vec![];
        match unit_weight(c.material) {
            Some(g) => {
                let k = model
                    .get(*id)
                    .map_or(1.0, |e| creabim_core::freeform::weight_factor(model, e));
                own += g * c.profile.area() * h * k;
            }
            None => notes.push("chýba objemová hmotnosť materiálu stĺpa".into()),
        }
        for e in model.iter() {
            let ElementKind::Column(p) = &e.kind else {
                continue;
            };
            if creabim_core::wrap::piece_of(e).is_some_and(|w| w.host == *id) {
                let (b0, b1) = p.span(model);
                own +=
                    unit_weight(p.material).unwrap_or(0.0) * p.profile.area() * (b1 - b0).max(0.0);
            }
        }
        let got = arriving
            .iter()
            .find(|x| x.0 == *id)
            .map(|x| x.1)
            .unwrap_or(Load::ZERO);
        let base = got.plus(Load {
            g: own,
            q: Some(0.0),
            s: Some(0.0),
        });
        let name = format!("Stĺp {mark}");
        let mut onto = vec![];
        // another column under it, a pad, else a strip it stands in
        let under_col = cols.iter().find(|u| {
            u.3 != *id
                && (u.2 - bottom).abs() < 0.3
                && match model.get(u.3).map(|e| &e.kind) {
                    Some(ElementKind::Column(uc)) => uc.position.distance(c.position) < 0.3,
                    _ => false,
                }
        });
        let pad = pads
            .iter()
            .filter(|p| {
                p.3.host == Some(*id)
                    || (point_in(c.position, &p.1) && p.2 <= bottom + 0.05 && p.2 > bottom - 3.0)
            })
            .max_by(|a, b| a.2.total_cmp(&b.2));
        let strip = footings.iter().find(|f| {
            let fd = (f.2 - f.1).normalize_or_zero();
            let t = (c.position - f.1).dot(fd);
            t >= -0.05
                && t <= f.1.distance(f.2) + 0.05
                && seg_dist(c.position, f.1, f.2) < f.3 / 2.0
        });
        if let Some(u) = under_col {
            add_to(&mut arriving, u.3, base);
            onto.push(u.3);
            notes.push(format!("na stĺpe {}", u.0));
        } else if let Some(p) = pad {
            onto.push(p.0);
            match on_pad.iter_mut().find(|x| x.0 == p.0) {
                Some(x) => {
                    x.1 = x.1.plus(base);
                    x.2.push(name.clone());
                }
                None => on_pad.push((p.0, base, vec![name.clone()])),
            }
        } else if let Some(f) = strip {
            // a column in a wall on its strip: its load onto the strip
            onto.push(f.0);
            notes.push("stojí na základovom páse".into());
            match on_footing.iter_mut().find(|x| x.0 == f.0) {
                Some(x) => {
                    x.1 = x.1.plus(base);
                    x.2.push(*id);
                }
                None => on_footing.push((f.0, base, vec![*id])),
            }
        } else {
            notes.push("pod stĺpom nie je stĺp, pätka ani základový pás".into());
            out.warnings.push(format!(
                "{name}: pod ním nie je stĺp, základová pätka ani základový pás – jeho zaťaženie ďalej nejde."
            ));
        }
        out.columns.push(PointRow {
            id: *id,
            kind: PointKind::Column,
            name,
            storey: level_name(model, c.level),
            size: format!("{} mm, h = {} m", c.profile.label(), f2(h)),
            top: got,
            own,
            base,
            area: c.profile.area(),
            onto,
            notes,
        });
    }
    out.columns.sort_by_key(|a| natural(&a.name));
    // the pads: what the columns bring and their own weight, spread over
    // their underside
    for (n, (pid, _, _, f)) in pads.iter().enumerate() {
        let e = model.get(*pid);
        let area = f.width * f.length;
        let (g_m2, _) = build_up(model, *pid);
        // its build-up is its depth: weight per m² of plan × its area
        let own = g_m2 * area;
        let got = on_pad
            .iter()
            .find(|x| x.0 == *pid)
            .map(|x| (x.1, x.2.clone()))
            .unwrap_or((Load::ZERO, vec![]));
        let mut notes = vec![];
        if got.1.is_empty() {
            notes.push("nestojí na nej žiadny stĺp".to_string());
        } else {
            notes.push(format!("nesie {}", got.1.join(", ")));
        }
        if own <= 0.0 {
            notes.push("chýba objemová hmotnosť materiálu pätky".into());
        }
        out.pads.push(PointRow {
            id: *pid,
            kind: PointKind::Pad,
            name: match e.and_then(|e| e.mark.clone()) {
                Some(m) if !m.trim().is_empty() => m,
                _ => format!("Základová pätka {:02}", n + 1),
            },
            storey: level_name(model, f.level),
            size: format!("{} × {} × {} m", f2(f.width), f2(f.length), f2(f.thickness)),
            top: got.0,
            own,
            base: got.0.plus(Load {
                g: own,
                q: Some(0.0),
                s: Some(0.0),
            }),
            area,
            onto: vec![],
            notes,
        });
    }

    for f in &footings {
        let len = f.1.distance(f.2);
        let got = on_footing
            .iter()
            .find(|x| x.0 == f.0)
            .map(|x| (x.1, x.2.clone()))
            .unwrap_or((Load::ZERO, vec![]));
        let (g_m2, _) = build_up(model, f.0);
        // a strip's build-up is its section: weight per m² of plan × width
        let own = g_m2 * f.3;
        let top = got.0.scaled(1.0 / len);
        let e = model.get(f.0);
        let mut row = LineRow {
            id: f.0,
            kind: LineKind::Footing,
            name: match e.and_then(|e| e.mark.clone()) {
                Some(m) if !m.trim().is_empty() => m,
                _ => format!("Základový pás {:02}", out.footings.len() + 1),
            },
            storey: match e.map(|e| &e.kind) {
                Some(ElementKind::Footing(ft)) => level_name(model, ft.level),
                _ => String::new(),
            },
            length: len,
            top,
            own,
            base: top.plus(Load {
                g: own,
                q: Some(0.0),
                s: Some(0.0),
            }),
            width: f.3,
            onto: vec![],
            ring: None,
            notes: vec![],
            lintel: None,
            ends: [Load::ZERO; 2],
            ends_onto: [None; 2],
            spread: Load::ZERO,
            points: vec![],
        };
        if own <= 0.0 {
            row.notes
                .push("chýba objemová hmotnosť materiálu pásu".into());
        }
        let on_it: Vec<String> = out
            .columns
            .iter()
            .filter(|c| got.1.contains(&c.id))
            .map(|c| {
                format!(
                    "{} {} kN",
                    c.name,
                    f2(c.base.g + c.base.q.unwrap_or(0.0) + c.base.s.unwrap_or(0.0))
                )
            })
            .collect();
        if !on_it.is_empty() {
            row.notes.push(format!(
                "stojí na ňom {} (rozpočítané po dĺžke pásu)",
                on_it.join(", ")
            ));
        }
        out.footings.push(row);
    }

    // densities missing anywhere
    let mut no_density: Vec<String> = out
        .areas
        .iter()
        .flat_map(|a| a.parts.iter())
        .filter(|p| p.unit_weight.is_none())
        .map(|p| p.name.clone())
        .collect();
    no_density.sort();
    no_density.dedup();
    if !no_density.is_empty() {
        out.warnings.push(format!(
            "Materiály bez objemovej hmotnosti (počítané 0): {}.",
            no_density.join(", ")
        ));
    }
    let h_governs = !h_over_snow.is_empty();
    (out, h_governs)
}

/// The take-down as results, on each element: what it carries.
pub fn results(model: &Model, t: &TakeDown, tables: &[ParamTable], s: &Settings) -> ResultSet {
    let by = Assessment::new(model, tables, s);
    let mut set = ResultSet::new(
        "statics",
        "Roznos zaťaženia",
        "STN EN 1990, STN EN 1991 (hodnoty z noriem doplní projektant)",
    );
    let cat = s.default_use.split('_').next().unwrap_or("A").to_string();
    let snow = snow_psi_key(t.altitude);
    for a in &t.areas {
        let mut v = vec![
            V::num("area", "Plocha (pôdorys)", a.area, Unit::M2),
            V::num("gk", "Stále gk", a.gk + a.members + a.roofing, Unit::KNm2),
        ];
        if let Some(q) = a.qk {
            v.push(V::num("qk", "Úžitkové qk", q, Unit::KNm2));
        }
        if let Some(sn) = a.s {
            v.push(V::num("s", "Sneh s", sn, Unit::KNm2));
        }
        set.put(a.id, v);
    }
    for r in t.rows() {
        let mut v = vec![
            V::num("length", "Dĺžka / rozpätie", r.length, Unit::M),
            V::num("gk", "Stále gk", r.base.g, Unit::KNm),
        ];
        if let Some(q) = r.base.q {
            v.push(V::num("qk", "Úžitkové qk", q, Unit::KNm));
        }
        if let Some(sn) = r.base.s {
            v.push(V::num("sk", "Sneh sk", sn, Unit::KNm));
        }
        match r.base.design(by.tables(r.id), &cat, snow) {
            Some(d) => v.push(V::num("ed", "Návrhové Ed", d, Unit::KNm)),
            None => v.push(V::text("ed", "Návrhové Ed", "doplní sa z normy")),
        }
        if r.kind == LineKind::Footing && r.width > 0.0 {
            v.push(V::num(
                "sigma",
                "Kontaktné napätie (charakt.)",
                (r.base.g + r.base.q.unwrap_or(0.0) + r.base.s.unwrap_or(0.0)) / r.width,
                Unit::KNm2,
            ));
        }
        set.put(r.id, v);
    }
    for r in t.columns.iter().chain(&t.pads) {
        let mut v = vec![
            V::text("size", "Rozmer", r.size.clone()),
            V::num("gk", "Stále Gk", r.base.g, Unit::KN),
        ];
        if let Some(q) = r.base.q {
            v.push(V::num("qk", "Úžitkové Qk", q, Unit::KN));
        }
        if let Some(sn) = r.base.s {
            v.push(V::num("sk", "Sneh Sk", sn, Unit::KN));
        }
        match r.base.design(by.tables(r.id), &cat, snow) {
            Some(d) => v.push(V::num("ed", "Návrhové Ed", d, Unit::KN)),
            None => v.push(V::text("ed", "Návrhové Ed", "doplní sa z normy")),
        }
        if let Some(sigma) = r.sigma() {
            v.push(V::num(
                "sigma",
                "Kontaktné napätie (charakt.)",
                sigma,
                Unit::KNm2,
            ));
        }
        set.put(r.id, v);
    }
    for tr in &t.trusses {
        let mut v = vec![
            V::num("length", "Dĺžka spodnej pásnice", tr.length, Unit::M),
            V::num("area", "Zaťažovacia plocha", tr.area, Unit::M2),
        ];
        for (i, r) in tr.reactions.iter().enumerate() {
            let k = i + 1;
            v.push(V::text(
                &format!("r{k}"),
                &format!("Reakcia {k} ({})", r.onto_name),
                format!(
                    "Gk {} | Qk {} | Sk {} | Wk {} kN",
                    f2(r.r.g),
                    r.r.q.map_or("—".into(), f2),
                    // the roof's H went down in Qk instead of the snow
                    if tr.h_not_snow {
                        "— (rozhoduje H)".into()
                    } else {
                        r.r.s.map_or("doplní sa z normy".into(), f2)
                    },
                    r.wind.map_or("doplní sa z normy".into(), |w| format!(
                        "+{} / {}",
                        f2(w.push),
                        f2(w.lift)
                    ))
                ),
            ));
        }
        set.put(tr.id, v);
    }
    set
}

// ---------------------------------------------------------------- checks

/// One check the norms will finish: what the model gives it now and
/// what it still waits for.
#[derive(Clone, Debug, PartialEq)]
pub struct CheckPrep {
    pub title: String,
    pub norm: String,
    /// Each element checked, with its inputs as (label, value) pairs.
    pub items: Vec<(String, Vec<(String, String)>)>,
    /// The tables whose values are still empty.
    pub waiting: Vec<String>,
    /// The result columns that come once the norm is in.
    pub results: Vec<String>,
    /// The check is computed: its items carry the results.
    pub done: bool,
    /// What the check assumes, shown under it.
    pub notes: Vec<String>,
    /// Each item's element, where it is one (by the items' order).
    pub ids: Vec<Option<ElementId>>,
}

impl CheckPrep {
    /// The elements whose verdict does not satisfy.
    pub fn failing(&self) -> Vec<(ElementId, String)> {
        self.items
            .iter()
            .zip(&self.ids)
            .filter_map(|((name, vals), id)| {
                let id = (*id)?;
                let bad = vals.iter().any(|v| {
                    v.1.starts_with("NEVYHOVUJE")
                        || (v.0 == "Posudok" && v.1.contains("NEVYHOVUJE"))
                });
                bad.then(|| (id, format!("{}: {name}", self.title)))
            })
            .collect()
    }
}

fn table_waits(tables: &[ParamTable], ids: &[&str]) -> Vec<String> {
    let miss = missing(tables);
    ids.iter()
        .filter_map(|id| {
            miss.iter().find(|m| m.0 == *id).map(|m| {
                if m.2 == usize::MAX {
                    format!("{id}: tabuľka chýba v projekte")
                } else {
                    format!("{id} ({}): {} prázdnych hodnôt", m.1, m.2)
                }
            })
        })
        .collect()
}

fn f2(v: f64) -> String {
    format!("{v:.2}").replace('.', ",")
}

fn load_text(l: &Load) -> String {
    let o = |v: Option<f64>| v.map_or("—".to_string(), f2);
    format!("g {} | q {} | s {} kN/m", f2(l.g), o(l.q), o(l.s))
}

/// The checks prepared: timber roof (STN EN 1995-1-1), RC lintels (STN EN
/// 1992-1-1), strip footings (the survey's Rd; STN EN 1997-1).
pub fn checks(model: &Model, t: &TakeDown, tables: &[ParamTable], s: &Settings) -> Vec<CheckPrep> {
    let mut out = vec![];
    // timber
    let mut items = vec![];
    let mut ids = vec![];
    for p in framing::positions(model, true) {
        // a truss is the maker's to check
        if p.role == framing::Role::Truss {
            continue;
        }
        let strength = value(tables, T_TIMBER, p.grade.trim(), "fm_k");
        ids.push(None);
        items.push((
            format!("{} {}", p.mark, p.role.label()),
            vec![
                ("Prierez".into(), framing::section_label(&p.section)),
                ("Trieda".into(), p.grade.clone()),
                ("Dĺžka".into(), format!("{} m", f2(p.length))),
                ("Kusov".into(), p.count().to_string()),
                ("A".into(), format!("{} cm²", f2(p.section.area * 1e4))),
                ("Iy".into(), format!("{} cm⁴", f2(p.section.iy * 1e8))),
                ("Wy".into(), format!("{} cm³", f2(p.section.wy * 1e6))),
                (
                    "fm,k".into(),
                    strength.map_or("doplní sa z normy".into(), |v| format!("{} MPa", f2(v))),
                ),
            ],
        ));
    }
    let roofs: Vec<&AreaRow> = t.areas.iter().filter(|a| a.roof).collect();
    for r in &roofs {
        ids.push(None);
        items.push((
            format!("Zaťaženie strechy {}", r.name),
            vec![
                ("Sklon".into(), format!("{}°", f2(r.pitch))),
                (
                    "Stále (pôdorys)".into(),
                    format!("{} kN/m²", f2(r.gk + r.members + r.roofing)),
                ),
                (
                    "Sneh s".into(),
                    r.s.map_or("doplní sa z normy".into(), |v| format!("{} kN/m²", f2(v))),
                ),
                ("Trieda prostredia".into(), s.service_class.to_string()),
            ],
        ));
    }
    out.push(CheckPrep {
        ids: std::mem::take(&mut ids),
        title: "Posudok dreveného krovu".into(),
        norm: "STN EN 1995-1-1 + NA, STN EN 338".into(),
        items,
        waiting: table_waits(
            tables,
            &[
                T_TIMBER,
                T_TIMBER_KMOD,
                T_TIMBER_GAMMA,
                T_TIMBER_KDEF,
                T_TIMBER_DEFLECTION,
                T_TIMBER_DURATION,
                T_COMBINATION,
                T_PSI,
                T_SNOW_SHAPE,
                T_SNOW_EXPOSURE,
                T_WIND_TERRAIN,
                T_WIND_BASIC,
            ],
        ),
        results: vec![
            "σm,d / fm,d (ohyb)".into(),
            "σc,0,d / fc,0,d (tlak, vzper kc)".into(),
            "τd / fv,d (šmyk)".into(),
            "σc,90,d (otlačenie v osedlaní)".into(),
            "w_inst, w_fin ≤ l / limit (priehyb)".into(),
            "reakcie na pomúrnice, väznice a vence".into(),
        ],
        done: false,
        notes: vec![],
    });
    // RC lintels (STN EN 1992-1-1, crate::rclintel) and system lintels
    let rc = crate::rclintel::check_all(model, t, tables, s);
    // their bar marks (George 2026-12-09: the reinforcement drawing's
    // first stage), designed or typed by hand
    let marks = crate::rcbars::element_bars(model, &rc, tables, s);
    let marks_of = |id: ElementId| -> Vec<(String, String)> {
        match &marks {
            Err(m) if rc.norm.is_some() => vec![(
                "Pozície výstuže".into(),
                format!("chýba v tabuľkách: {}", m.join(", ")),
            )],
            Err(_) => vec![],
            Ok(all) => all
                .iter()
                .find(|b| b.id == id)
                .map(|b| {
                    let word = if model.get(id).is_some_and(
                        |e| matches!(&e.kind, ElementKind::Beam(x) if x.lintel.is_some()),
                    ) {
                        "PREKLADU"
                    } else {
                        "VENCA"
                    };
                    let mut v: Vec<(String, String)> = b
                        .bars
                        .iter()
                        .map(|bar| {
                            (
                                if b.manual {
                                    "Pozícia (zadaná ručne)".into()
                                } else {
                                    "Pozícia".into()
                                },
                                format!(
                                    "{} – {}",
                                    crate::rcbars::mark_text(bar, word),
                                    crate::rcbars::shape_text(bar)
                                ),
                            )
                        })
                        .collect();
                    for sh in &b.short {
                        v.push(("Ručne zadaná výstuž".into(), format!("NEVYHOVUJE – {sh}")));
                    }
                    v
                })
                .unwrap_or_default(),
        }
    };
    let short_of = |id: ElementId| -> bool {
        marks
            .as_ref()
            .is_ok_and(|all| all.iter().any(|b| b.id == id && !b.ok()))
    };
    let mut items = vec![];
    let mut ids = vec![];
    for l in &t.lintels {
        let cast = model.get(l.id).and_then(|e| match &e.kind {
            ElementKind::Beam(b) => b
                .lintel
                .as_ref()
                .map(|x| (b.width, b.depth, x.product.clone(), x.cast.is_some())),
            _ => None,
        });
        let Some((bw, h, product, cast)) = cast else {
            ids.push(Some(l.id));
            items.push((
                l.name.clone(),
                vec![
                    ("Posudok".into(), "preklad nie je v modeli".into()),
                    ("Rozpätie".into(), format!("{} m", f2(l.length))),
                    ("Zaťaženie".into(), load_text(&l.base)),
                ],
            ));
            continue;
        };
        if !cast {
            ids.push(Some(l.id));
            items.push((
                l.name.clone(),
                vec![
                    (
                        "Posudok".into(),
                        format!("systémový preklad {product} – únosnosť podľa tabuliek výrobcu"),
                    ),
                    ("Rozpätie (svetlé)".into(), format!("{} m", f2(l.length))),
                    ("Zaťaženie (charakt.)".into(), load_text(&l.base)),
                    (
                        "b × h".into(),
                        format!("{:.0} × {:.0} mm", bw * 1000.0, h * 1000.0),
                    ),
                ],
            ));
            continue;
        }
        let found = rc
            .lintels
            .iter()
            .find(|r| r.0 == l.id)
            .map(|r| r.1.as_ref());
        match found {
            Some(Ok(c)) => {
                let u = c.utilisation();
                let ok = c.ok() && !short_of(l.id);
                let mut v: Vec<(String, String)> = vec![
                    (
                        "Posudok".into(),
                        format!(
                            "{} – využitie {:.0} %",
                            if ok { "VYHOVUJE" } else { "NEVYHOVUJE" },
                            u * 100.0
                        ),
                    ),
                    ("Výstuž".into(), c.reinforcement()),
                    (
                        "Prierez".into(),
                        format!(
                            "{:.0} × {:.0} mm, {}, B500B, {} (krytie strmeňa {:.0} mm, d = {:.0} mm)",
                            c.b * 1000.0,
                            c.h * 1000.0,
                            s.concrete,
                            s.concrete_exposure,
                            c.cnom,
                            c.d * 1000.0
                        ),
                    ),
                    (
                        "Rozpätie".into(),
                        format!(
                            "ln = {} m, uloženie {} m, leff = {} m",
                            f2(c.ln),
                            f2(c.bearing),
                            f2(c.leff)
                        ),
                    ),
                    ("Zaťaženie".into(), c.load_mode.clone()),
                    (
                        "MEd / VEd".into(),
                        format!("{} kNm / {} kN", f2(c.m_ed), f2(c.v_ed)),
                    ),
                ];
                for (name, text, u) in &c.items {
                    let pct = if u.is_finite() {
                        format!(" – využitie {:.0} %", u * 100.0)
                    } else {
                        " – NEVYHOVUJE".into()
                    };
                    v.push((
                        name.clone(),
                        format!("{text}{}", if *u > 0.0 { pct } else { String::new() }),
                    ));
                }
                for n in &c.notes {
                    v.push(("Poznámka".into(), n.clone()));
                }
                // its sizes (George 2026-12-09: "treba posúdiť aj rozmery
                // prekladov ... väčšinou sú so zateplením")
                if let Some(t) = formwork_insulation(model, l.id) {
                    v.insert(3, ("Zateplenie v debnení".into(), t));
                }
                let usual = creabim_core::masonry::CastLintel::usual(c.ln).depth;
                match c.suggest_h {
                    Some(h) if h.is_finite() => v.push((
                        "Návrh rozmerov".into(),
                        format!(
                            "pri šírke {:.0} mm vyhovuje výška h = {:.0} mm (teraz {:.0} mm): zväčšiť výšku v Properties prekladu",
                            c.b * 1000.0,
                            h * 1000.0,
                            c.h * 1000.0
                        ),
                    )),
                    Some(_) => v.push((
                        "Návrh rozmerov".into(),
                        format!(
                            "ani výška 1200 mm pri šírke {:.0} mm nevyhovuje: zmeniť šírku, rozpätie alebo konštrukciu",
                            c.b * 1000.0
                        ),
                    )),
                    None if c.h + 1e-9 < usual => v.push((
                        "Rozmery".into(),
                        format!(
                            "výška {:.0} mm je pod predbežnou L/12 = {:.0} mm (VUT Brno, rozhodnutie 2026-11-25); posudok vyhovuje",
                            c.h * 1000.0,
                            usual * 1000.0
                        ),
                    )),
                    None => {}
                }
                v.extend(marks_of(l.id));
                ids.push(Some(l.id));
                items.push((l.name.clone(), v));
            }
            Some(Err(e)) => {
                ids.push(Some(l.id));
                items.push((
                    l.name.clone(),
                    vec![("Posudok".into(), format!("nedá sa: {e}"))],
                ));
            }
            None => {
                ids.push(Some(l.id));
                items.push((
                    l.name.clone(),
                    vec![
                        ("Rozpätie (svetlé)".into(), format!("{} m", f2(l.length))),
                        ("Zaťaženie".into(), load_text(&l.base)),
                        ("Betón".into(), s.concrete.clone()),
                        ("Prostredie".into(), s.concrete_exposure.clone()),
                    ],
                ));
            }
        }
    }
    for r in &rc.rings {
        let mut v: Vec<(String, String)> = vec![
            (
                "Posudok".into(),
                format!(
                    "{} – obvodové viazanie, využitie {:.0} %",
                    if short_of(r.id) {
                        "NEVYHOVUJE"
                    } else {
                        "VYHOVUJE"
                    },
                    r.as_req / r.as_prov * 100.0
                ),
            ),
            (
                "Výstuž".into(),
                format!("{}Ø{:.0} (v rohoch)", r.bars.0, r.bars.1),
            ),
            (
                "Prierez".into(),
                format!(
                    "{:.0} × {:.0} mm, dĺžka {} m",
                    r.b * 1000.0,
                    r.h * 1000.0,
                    f2(r.length)
                ),
            ),
            (
                "Obvodové viazanie (9.10.2.2)".into(),
                format!(
                    "li = {} m; Ftie,per = max(li·q1; Q2) = {} kN (najväčšia po obvode); As,req = Ftie/fyk = {} mm² ≤ {} mm²",
                    f2(r.li),
                    f2(r.f_tie),
                    format!("{:.1}", r.as_req).replace('.', ","),
                    format!("{:.1}", r.as_prov).replace('.', ",")
                ),
            ),
        ];
        if r.reactions.g > 0.0 {
            v.push((
                "Reakcie väzníkov na stene (charakt.)".into(),
                format!("spolu {}", load_text(&r.reactions).replace(" kN/m", " kN")),
            ));
        }
        if let Some(u) = r.uplift {
            v.push((
                "Zdvíhanie vetrom (návrhové)".into(),
                format!("najviac {} kN na väzník", f2(u)),
            ));
        }
        for n in &r.notes {
            v.push(("Poznámka".into(), n.clone()));
        }
        if let Some(t) = formwork_insulation(model, r.id) {
            v.insert(3, ("Zateplenie v debnení".into(), t));
        }
        v.extend(marks_of(r.id));
        ids.push(Some(r.id));
        items.push((r.name.clone(), v));
    }
    let mut waiting = rc.missing.clone();
    if rc.norm.is_none() && waiting.is_empty() {
        waiting = table_waits(
            tables,
            &[T_CONCRETE, T_CONCRETE_GAMMA, T_REBAR, T_CONCRETE_COVER],
        );
    }
    out.push(CheckPrep {
        ids: std::mem::take(&mut ids),
        title: "Posudok prekladov a vencov".into(),
        norm: "STN EN 1992-1-1 + NA:2015 (ŽB), tabuľky výrobcov (systémové)".into(),
        items,
        done: rc.norm.is_some(),
        waiting,
        results: if rc.norm.is_some() {
            vec![]
        } else {
            vec![
                "MEd, VEd".into(),
                "As,req → navrhnutá výstuž".into(),
                "VRd,c / VEd (šmyk)".into(),
                "l/d (priehyb)".into(),
            ]
        },
        notes: vec![],
    });
    // RC columns and the frame of the RC beams on them (George
    // 2026-12-10, crate::rccolumn)
    let cc = crate::rccolumn::check_columns(model, t, tables, s);
    let verdict = |ok: bool, u: f64| {
        format!(
            "{} – využitie {:.0} %",
            if ok { "VYHOVUJE" } else { "NEVYHOVUJE" },
            u * 100.0
        )
    };
    let mut items = vec![];
    let mut ids = vec![];
    for b in &cc.beams {
        let mut v: Vec<(String, String)> = vec![(
            "Spojenie koncov".into(),
            format!("{} / {}", b.ends[0], b.ends[1]),
        )];
        for (m, mp, mn, vv) in &b.cases {
            v.push((
                format!("Rám ({m})"),
                format!(
                    "MEd,pole = {} kNm, MEd,podpora = {} kNm, VEd = {} kN",
                    f2(*mp),
                    f2(*mn),
                    f2(*vv)
                ),
            ));
        }
        match &b.check {
            Some(Ok(c)) => {
                v.insert(0, ("Posudok".into(), verdict(c.ok(), c.utilisation())));
                v.insert(1, ("Výstuž".into(), c.reinforcement()));
                v.insert(
                    2,
                    (
                        "Prierez".into(),
                        format!(
                            "{:.0} × {:.0} mm, krytie {:.0} mm",
                            c.b * 1000.0,
                            c.h * 1000.0,
                            c.cnom
                        ),
                    ),
                );
                for i in &c.items {
                    v.push((i.0.clone(), i.1.clone()));
                }
                for n in &c.notes {
                    v.push(("Poznámka".into(), n.clone()));
                }
            }
            Some(Err(e)) => v.push(("Posudok".into(), format!("chýba v tabuľkách: {e}"))),
            None => {}
        }
        ids.push(Some(b.id));
        items.push((b.name.clone(), v));
    }
    for (id, c) in &cc.columns {
        let name = t
            .columns
            .iter()
            .find(|r| r.id == *id)
            .map(|r| r.name.clone())
            .unwrap_or_default();
        let v = match c {
            Err(e) => vec![("Posudok".into(), e.clone())],
            Ok(c) => {
                let mut v: Vec<(String, String)> = vec![
                    ("Posudok".into(), verdict(c.ok(), c.utilisation())),
                    ("Výstuž".into(), c.reinforcement()),
                    (
                        "Prierez".into(),
                        format!(
                            "{}, l = {} m, l0 = {} m ({}{}), krytie {:.0} mm ({})",
                            c.shape.label(),
                            f2(c.l),
                            f2(c.l0),
                            if c.braced { "stužený" } else { "nestužený" },
                            if c.in_frame {
                                ", v ráme s prievlakmi"
                            } else {
                                ""
                            },
                            c.cnom,
                            c.exposure
                        ),
                    ),
                ];
                for i in &c.items {
                    v.push((i.0.clone(), i.1.clone()));
                }
                for n in &c.notes {
                    v.push(("Poznámka".into(), n.clone()));
                }
                v
            }
        };
        ids.push(Some(*id));
        items.push((name, v));
    }
    let done = cc.missing.is_empty();
    if !items.is_empty() || !done {
        let mut waiting = cc.missing.clone();
        waiting.extend(
            cc.notes
                .iter()
                .filter(|n| n.contains("nie je stabilný"))
                .cloned(),
        );
        out.push(CheckPrep {
            ids: std::mem::take(&mut ids),
            title: "Posudok ŽB stĺpov a prievlakov (rám)".into(),
            norm: "STN EN 1992-1-1 + NA:2015 (5.2, 5.4, 5.8, 6.1, 6.2, 9.2, 9.5), príloha B".into(),
            items,
            done,
            waiting,
            results: if done {
                vec![]
            } else {
                vec![
                    "NEd, MEd (rám, imperfekcie, 2. rád)".into(),
                    "N–M únosnosť, dvojosový ohyb".into(),
                    "výstuž stĺpov a prievlakov".into(),
                ]
            },
            notes: vec![],
        });
    }
    // the concrete stairs (George 2026-12-25)
    out.extend(crate::rcstair::prep(model, t, tables, s));
    // footings (STN 73 1001, STN EN 1997-1/NA)
    let fc = crate::foundation::check(model, t, tables, s);
    let mut ids: Vec<Option<ElementId>> = fc.rows.iter().map(|r| Some(r.id)).collect();
    let mut items: Vec<(String, Vec<(String, String)>)> = fc
        .rows
        .iter()
        .map(|r| {
            let mut v = vec![("Posudok".to_string(), r.verdict.clone())];
            v.extend(r.lines.iter().cloned());
            (r.name.clone(), v)
        })
        .collect();
    if !fc.summary.is_empty() {
        let mut v = fc.summary.clone();
        let bad = v.iter().any(|x| x.1.contains("NEVYHOVUJE"));
        v.insert(
            0,
            (
                "Posudok".into(),
                if fc.category == 1 {
                    "informatívne – 1. geotechnická kategória".into()
                } else if bad {
                    "NEVYHOVUJE".into()
                } else {
                    "VYHOVUJE".into()
                },
            ),
        );
        ids.push(None);
        items.push(("Sadanie stavby (STN 73 1001, tab. 2)".into(), v));
    }
    let mut waiting = table_waits(tables, &[T_COMBINATION, T_PSI]);
    waiting.extend(fc.missing.iter().cloned());
    let done = !items.is_empty() && waiting.is_empty();
    out.push(CheckPrep {
        ids: std::mem::take(&mut ids),
        title: "Posudok základových pásov a pätiek".into(),
        norm: format!(
            "STN 73 1001 (4.2.1, 4.2.2) + STN EN 1997-1/NA (návrhový prístup 2), {}. geotechnická kategória",
            fc.category
        ),
        items,
        waiting,
        results: vec![],
        done,
        notes: fc.notes.clone(),
    });
    out
}

/// The insulation laid into a cast lintel's or ring beam's formwork: the
/// concrete is the wall's core less it (George 2026-11-25).
fn formwork_insulation(model: &Model, id: ElementId) -> Option<String> {
    let e = model.get(id)?;
    let ElementKind::Beam(b) = &e.kind else {
        return None;
    };
    let w = b.wrap.as_ref()?;
    let name = w
        .insulation
        .and_then(|m| model.get(m))
        .map_or("izolácia".to_string(), |m| m.name.clone());
    let ext = creabim_core::wrap::exterior_side(model, e).unwrap_or(0);
    let mut parts = vec![];
    if w.sides[ext] > 1e-6 {
        parts.push(format!("{:.0} mm zvonka", w.sides[ext] * 1000.0));
    }
    if b.lintel.is_some() && w.sides[2] > 1e-6 {
        parts.push(format!("{:.0} mm zospodu", w.sides[2] * 1000.0));
    }
    if let Some(f) = &w.formwork {
        parts.push(format!("debnenie VELOX {}", f.product().name));
    }
    (!parts.is_empty()).then(|| format!("{name} {}", parts.join(", ")))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A house like the maker's truss V05 of George's 2023 trusses
    /// (L.A.D. plus, TRUSS4 44/2/164/2023): bearing walls 8,5 m apart on
    /// their axes, the bottom chord 872 mm past each, a 25° gable roof.
    fn v05_house(inner: bool) -> Model {
        use creabim_core::{Element, Level, Roof, Transaction, Wall};
        let mut m = Model::new();
        let lv = Element::new(
            "1. NP",
            ElementKind::Level(Level {
                elevation: 0.0,
                height: 6.0,
            }),
        );
        let l = lv.id;
        let mut tx = Transaction::new("t").insert(lv);
        let (x0, x1, y0, y1) = (0.0, 12.0, 0.0, 8.5);
        let wall = |a: DVec2, b: DVec2| {
            let mut w = Wall::new(l, a, b, 0.3, 2.8);
            w.bearing = Some(true);
            Element::new("Stena", ElementKind::Wall(w))
        };
        for (a, b) in [
            (DVec2::new(x0, y0), DVec2::new(x1, y0)),
            (DVec2::new(x1, y0), DVec2::new(x1, y1)),
            (DVec2::new(x1, y1), DVec2::new(x0, y1)),
            (DVec2::new(x0, y1), DVec2::new(x0, y0)),
        ] {
            tx = tx.insert(wall(a, b));
        }
        if inner {
            tx = tx.insert(wall(DVec2::new(x0, 4.0), DVec2::new(x1, 4.0)));
        }
        // the roof's outline at the walls' outer faces
        let o = 0.15;
        let mut r = Roof::new(
            l,
            vec![
                DVec2::new(x0 - o, y0 - o),
                DVec2::new(x1 + o, y0 - o),
                DVec2::new(x1 + o, y1 + o),
                DVec2::new(x0 - o, y1 + o),
            ],
            creabim_core::members::RoofShape::Gable,
        );
        r.pitch = 25.0;
        r.overhang = 0.872 - o;
        r.thickness = 0.05;
        // high enough for the bottom chord to reach the edge
        r.base_offset = 2.8 + 0.12 + 0.2 + r.overhang * 25f64.to_radians().tan();
        tx = tx.insert(Element::new("Strecha", ElementKind::Roof(r)));
        tx.apply(&mut m).unwrap();
        m
    }

    /// The norm tables with the roofers' roofing and timber weights (CSS
    /// 01/2026 values George took, 2026-11-27).
    fn roof_tables() -> (Vec<ParamTable>, Settings) {
        let mut t = template();
        t.extend(fireparams::parse(
            "#table roof_loads\n#columns key\tvalue\tunit\ttext\ntimber_c24\t4,1\tkN/m³\t\nconcrete_tile\t0,55\tkN/m²\t\n",
        ));
        let s = Settings {
            roofing: "concrete_tile".into(),
            ..Default::default()
        };
        (t, s)
    }

    fn with_trusses(mut m: Model) -> Model {
        let roof = m
            .iter()
            .find(|e| matches!(e.kind, ElementKind::Roof(_)))
            .unwrap()
            .id;
        let (tx, p) = truss::place(&m, roof, &truss::LayoutSettings::default()).unwrap();
        assert!(p.common >= 6, "{p:?}");
        assert_eq!(p.girders + p.jacks, 0, "a gable roof has no hip end");
        assert!((p.bearing - 2.8).abs() < 1e-9);
        tx.apply(&mut m).unwrap();
        m
    }

    /// George 2026-12-09: an RC lintel between a wall and a column, with
    /// masonry standing on it, carries that masonry down to both.
    #[test]
    fn a_lintel_between_a_wall_and_a_column_carries_the_wall_on_it() {
        use creabim_core::members::{Column, Profile};
        use creabim_core::{Element, Level, Transaction, Wall};
        let mut m = Model::new();
        let lv = Element::new(
            "1. NP",
            ElementKind::Level(Level {
                elevation: 0.0,
                height: 3.0,
            }),
        );
        let l = lv.id;
        let mut w1 = Wall::new(l, DVec2::new(0.0, 0.0), DVec2::new(3.0, 0.0), 0.3, 3.0);
        w1.bearing = Some(true);
        let w1 = Element::new("Stena", ElementKind::Wall(w1));
        let mut c = Column::new(
            l,
            DVec2::new(5.15, 0.0),
            Profile::Rectangle {
                width: 0.3,
                depth: 0.3,
            },
        );
        c.height = Some(3.0);
        let c = Element::new("Stĺp", ElementKind::Column(c));
        let (w1_id, c_id) = (w1.id, c.id);
        Transaction::new("t")
            .insert(lv)
            .insert(w1)
            .insert(c)
            .apply(&mut m)
            .unwrap();
        // between the wall's end and the column's face, top at 2,5 m
        let mut e = creabim_core::masonry::free_cast_lintel(
            &m,
            l,
            DVec2::new(3.0, 0.0),
            DVec2::new(5.0, 0.0),
            0.2,
        )
        .unwrap();
        if let ElementKind::Beam(b) = &mut e.kind {
            assert!((b.start.distance(b.end) - 2.5).abs() < 1e-9);
            assert!((b.depth - 0.25).abs() < 1e-9);
            assert!((b.width - 0.3).abs() < 1e-9);
            b.top_offset = 0.5;
        }
        let lid = e.id;
        // masonry over the gap up to the storey's top
        let mut w2 = Wall::new(l, DVec2::new(3.0, 0.0), DVec2::new(5.0, 0.0), 0.3, 0.5);
        w2.bearing = Some(true);
        w2.base_offset = 2.5;
        let w2 = Element::new("Stena", ElementKind::Wall(w2));
        let w2_id = w2.id;
        Transaction::new("t")
            .insert(e)
            .insert(w2)
            .apply(&mut m)
            .unwrap();
        let td = take_down(&m, &Settings::default(), &template());
        let row = td.lintels.iter().find(|r| r.id == lid).expect("its row");
        assert!((row.length - 2.0).abs() < 1e-9, "{row:?}");
        let ll = row.lintel.as_ref().unwrap();
        // masonry 0,5 m + its own 0,25 m, from its underside
        assert!((ll.over - 0.75).abs() < 1e-9, "{ll:?}");
        assert!(
            row.onto.contains(&w1_id) && row.onto.contains(&c_id),
            "{row:?}"
        );
        // the wall on it stands on it, not on nothing
        let w2_row = td.walls.iter().find(|r| r.id == w2_id).unwrap();
        assert!(w2_row.onto.contains(&lid), "{w2_row:?}");
        assert!(
            !w2_row.notes.iter().any(|n| n.contains("nepodopretá")),
            "{w2_row:?}"
        );
    }

    /// George 2026-12-10: "statika nepočíta základové pätky?" A column
    /// carrying a lintel's end stands on a pad: the pad gets the column's
    /// load, its own weight and its pressure.
    #[test]
    fn a_pad_under_a_column_carries_what_the_column_brings() {
        use creabim_core::members::{Column, Profile};
        use creabim_core::{Element, Footing, Level, Material, Transaction, Wall};
        let mut m = Model::new();
        let lv = Element::new(
            "1. NP",
            ElementKind::Level(Level {
                elevation: 0.0,
                height: 3.0,
            }),
        );
        let l = lv.id;
        let concrete = Material {
            density: Some(2500.0),
            ..Default::default()
        };
        let mat = Element::new("Betón", ElementKind::Material(concrete));
        let mat_id = mat.id;
        let mut w1 = Wall::new(l, DVec2::new(0.0, 0.0), DVec2::new(3.0, 0.0), 0.3, 3.0);
        w1.bearing = Some(true);
        let w1 = Element::new("Stena", ElementKind::Wall(w1));
        let mut c = Column::new(
            l,
            DVec2::new(5.15, 0.0),
            Profile::Rectangle {
                width: 0.3,
                depth: 0.3,
            },
        );
        c.height = Some(3.0);
        c.material = Some(mat_id);
        let c = Element::new("Stĺp", ElementKind::Column(c));
        let c_id = c.id;
        let col = match &c.kind {
            ElementKind::Column(x) => x.clone(),
            _ => unreachable!(),
        };
        let mut pad = Footing::under_column(c_id, &col);
        pad.width = 0.8;
        pad.length = 0.8;
        pad.thickness = 0.5;
        pad.material = Some(mat_id);
        let pad = Element::new(
            creabim_core::FootingKind::Pad.element_name(),
            ElementKind::Footing(pad),
        );
        let pad_id = pad.id;
        Transaction::new("t")
            .insert(lv)
            .insert(mat)
            .insert(w1)
            .insert(c)
            .insert(pad)
            .apply(&mut m)
            .unwrap();
        let mut e = creabim_core::masonry::free_cast_lintel(
            &m,
            l,
            DVec2::new(3.0, 0.0),
            DVec2::new(5.0, 0.0),
            0.2,
        )
        .unwrap();
        if let ElementKind::Beam(b) = &mut e.kind {
            b.top_offset = 0.5;
            b.material = Some(mat_id);
        }
        let lid = e.id;
        Transaction::new("t").insert(e).apply(&mut m).unwrap();
        let td = take_down(&m, &Settings::default(), &template());
        let lintel = td.lintels.iter().find(|r| r.id == lid).unwrap();
        let half = lintel.base.g * (lintel.length + 0.5) / 2.0;
        let column = td
            .columns
            .iter()
            .find(|r| r.id == c_id)
            .expect("the column's row");
        // the lintel's half, then its own 0,3² × 3 × 24,525 kN/m³
        let own = 0.09 * 3.0 * 2500.0 * GRAVITY / 1000.0;
        assert!((column.own - own).abs() < 1e-6, "{column:?}");
        assert!(
            column.top.g > 0.0 && column.onto == vec![pad_id],
            "{column:?} {half}"
        );
        let p = td
            .pads
            .iter()
            .find(|r| r.id == pad_id)
            .expect("the pad's row");
        let pad_own = 0.8 * 0.8 * 0.5 * 2500.0 * GRAVITY / 1000.0;
        assert!((p.own - pad_own).abs() < 1e-6, "{p:?}");
        assert!((p.base.g - column.base.g - pad_own).abs() < 1e-6, "{p:?}");
        let sigma = p.sigma().unwrap();
        assert!((sigma - p.base.g / 0.64).abs() < 1e-6);
        assert_eq!(p.name, "Základová pätka 01");
        assert!(column.name.starts_with("Stĺp S"));
    }

    #[test]
    fn a_truss_bears_on_the_walls_with_its_bottom_chord_out_to_the_edge() {
        let m = with_trusses(v05_house(false));
        // one in the middle
        let e = m
            .iter()
            .filter(|e| truss::is_truss(e))
            .min_by(|a, b| {
                let x = |e: &creabim_core::Element| match &e.kind {
                    ElementKind::Beam(b) => (b.start.x - 6.0).abs(),
                    _ => f64::MAX,
                };
                x(a).total_cmp(&x(b))
            })
            .unwrap();
        let sup = truss::supports(&m, e);
        assert_eq!(sup.len(), 2, "{sup:?}");
        // the bottom chord 10,244 m, the walls 872 mm in from its ends
        let g = truss::geometry(&m, e).unwrap();
        assert!((g.length - 10.244).abs() < 0.01, "{}", g.length);
        assert!((sup[0].t - 0.872).abs() < 0.01 && (sup[1].t - 9.372).abs() < 0.01);
        assert!(g.warnings.is_empty(), "{:?}", g.warnings);
        // chords and webs, the webs inside
        assert!(g.members.iter().filter(|m| !m.chord).count() >= 4);
        assert!(g.height > 2.0 && g.height < 3.0, "{}", g.height);
    }

    /// A truss whose members are set by hand (George 2026-12-21): the same
    /// at first, then its own, kept when the roof changes and when the
    /// roof's trusses are laid out again; laid out again on asking.
    #[test]
    fn a_trusss_members_set_by_hand_stay_and_follow_the_roof_again() {
        use creabim_core::{detach, Transaction};
        let mut m = with_trusses(v05_house(false));
        let id = m.iter().find(|e| truss::is_truss(e)).unwrap().id;
        let laid = |m: &Model| truss::geometry(m, m.get(id).unwrap()).unwrap();
        let weight = |m: &Model| truss::weight(m, m.get(id).unwrap(), Some(4.2)).unwrap();
        let key = |m: &Model| truss::shape_key(m, m.get(id).unwrap());
        let (before, w0, k0) = (laid(&m), weight(&m), key(&m));
        detach::detach(&m, &[id]).unwrap().apply(&mut m).unwrap();
        let own = laid(&m);
        assert_eq!(own.members.len(), before.members.len());
        for (a, b) in own.members.iter().zip(&before.members) {
            assert!(a.a.distance(b.a) < 1e-9 && a.b.distance(b.b) < 1e-9);
            assert!((a.width - b.width).abs() < 1e-9 && a.height == b.height);
        }
        assert!((weight(&m) - w0).abs() < 1e-9);
        assert_eq!(creabim_core::checks::hand_edited(&m).len(), 1);

        let edit = |m: &mut Model, f: &dyn Fn(&mut truss::Truss)| {
            let was = m.get(id).unwrap().clone();
            let mut e = was.clone();
            if let ElementKind::Beam(b) = &mut e.kind {
                f(b.framing.as_mut().unwrap().truss.as_mut().unwrap());
            }
            Transaction::new("t").replace(was, e).apply(m).unwrap();
        };
        // the same truss still, by its height and mark
        assert!((own.height - before.height).abs() < 1e-6);
        assert_eq!(key(&m), k0);
        // a web added, its foot moved, another taken away
        edit(&mut m, &|t| t.add_member());
        assert_eq!(laid(&m).members.len(), before.members.len() + 1);
        assert!(weight(&m) > w0);
        assert!(key(&m) != k0);
        edit(&mut m, &|t| {
            let foot = t.own.as_ref().unwrap().last().unwrap().a;
            let i = t.nodes().iter().position(|p| *p == foot).unwrap();
            // a little off the chord's face: onto it
            t.move_node(i, foot + DVec2::new(0.2, 0.02));
            let now = t.own.as_ref().unwrap().last().unwrap().a;
            assert!(now.distance(foot + DVec2::X * 0.2) < 1e-9, "{now}");
            t.own.as_mut().unwrap().remove(4);
        });
        let set = laid(&m);

        // the roof goes up: its members stay, the others' follow
        let roof = m
            .iter()
            .find(|e| matches!(e.kind, ElementKind::Roof(_)))
            .unwrap()
            .clone();
        let mut up = roof.clone();
        if let ElementKind::Roof(r) = &mut up.kind {
            r.base_offset += 0.2;
        }
        let (rid, n) = (roof.id, m.iter().filter(|e| truss::is_truss(e)).count());
        Transaction::new("up")
            .replace(roof, up)
            .apply(&mut m)
            .unwrap();
        assert_eq!(laid(&m), set);
        let (tx, _) = truss::place(&m, rid, &truss::LayoutSettings::default()).unwrap();
        tx.apply(&mut m).unwrap();
        assert_eq!(laid(&m), set);
        assert_eq!(m.iter().filter(|e| truss::is_truss(e)).count(), n);

        detach::rejoin(&m, &[id]).unwrap().apply(&mut m).unwrap();
        let again = laid(&m);
        assert_eq!(again.members.len(), before.members.len());
        assert!((again.height - before.height - 0.2).abs() < 1e-6);
    }

    /// The V05 house with its roof lowered by `by`, trusses laid out.
    fn v05_lowered(by: f64) -> Model {
        let mut m = v05_house(false);
        let roof = m
            .iter()
            .find(|e| matches!(e.kind, ElementKind::Roof(_)))
            .unwrap()
            .clone();
        let mut low = roof.clone();
        if let ElementKind::Roof(r) = &mut low.kind {
            r.base_offset -= by;
        }
        creabim_core::Transaction::new("low")
            .replace(roof, low)
            .apply(&mut m)
            .unwrap();
        with_trusses(m)
    }

    /// Where the bottom chord runs on under the roof past the heel, the
    /// top chord runs on with it, lying on it, to its end (George
    /// 2026-12-09 "plynulo napojiť"), not stopping where it meets it.
    #[test]
    fn a_top_chord_runs_on_to_the_bottom_chords_end() {
        let m = v05_lowered(0.15);
        let e = m.iter().find(|e| truss::is_truss(e)).unwrap();
        let g = truss::geometry(&m, e).unwrap();
        let tops: Vec<_> = g.members.iter().filter(|mb| mb.chord).skip(1).collect();
        let lo = tops
            .iter()
            .map(|mb| mb.a.x.min(mb.b.x))
            .fold(f64::MAX, f64::min);
        let hi = tops.iter().map(|mb| mb.a.x.max(mb.b.x)).fold(0.0, f64::max);
        assert!(lo.abs() < 1e-9 && (hi - g.length).abs() < 1e-9, "{lo} {hi}");
        // its top meets the roof's underside there, over the bottom chord
        let first = tops.iter().find(|mb| mb.a.x.abs() < 1e-9).unwrap();
        assert!(first.a.y + 0.06 > 2.92 + 0.005, "{first:?}");
        assert!(g.warnings.is_empty(), "{:?}", g.warnings);
    }

    /// A soffit along the eaves (George 2026-12-09, S3): the trusses end
    /// its thickness short of the eave, and run back out when it goes.
    #[test]
    fn a_soffit_shortens_the_trusses_by_its_thickness() {
        use creabim_core::soffit::{s3_assembly, Soffit};
        use creabim_core::{Document, Element, Transaction};
        let m = v05_lowered(0.15);
        let ends = |m: &Model| -> Vec<(DVec2, DVec2)> {
            m.iter()
                .filter(|e| truss::is_truss(e))
                .filter_map(|e| match &e.kind {
                    ElementKind::Beam(b) => Some((b.start, b.end)),
                    _ => None,
                })
                .collect()
        };
        let before = ends(&m);
        let (rid, r, l) = m
            .iter()
            .find_map(|e| match &e.kind {
                ElementKind::Roof(r) => Some((e.id, r.clone(), r.level)),
                _ => None,
            })
            .unwrap();
        let mut doc = Document::from_model(m);
        let mut o = r.eave_outline();
        o.push(o[0]);
        let mut s = Soffit::new(l, rid, o);
        let (asm, new) = s3_assembly(doc.model(), [25.0, 30.0, 5.0]);
        assert_eq!(new.len(), 4, "three materials and the assembly");
        s.assembly = Some(asm);
        let e = Element::new("Podhľad", ElementKind::Soffit(s.clone()));
        let sid = e.id;
        let mut tx = Transaction::new("soffit");
        for n in new {
            tx = tx.insert(n);
        }
        doc.commit(tx.insert(e)).unwrap();
        assert!((s.total(doc.model()) - 0.06).abs() < 1e-9);
        for ((a0, b0), (a1, b1)) in before.iter().zip(ends(doc.model())) {
            assert!((a0.distance(a1) - 0.06).abs() < 1e-6, "{a0} {a1}");
            assert!((b0.distance(b1) - 0.06).abs() < 1e-6, "{b0} {b1}");
        }
        // it hangs under the bottom chords, its depth to the walls' face
        let p = s.place(doc.model()).unwrap();
        assert!((p.bottom - 2.8).abs() < 1e-9, "{p:?}");
        // walls of masonry alone: its load-bearing board ends at their face
        assert!(
            p.core_depth
                .iter()
                .zip(&p.depth)
                .all(|(c, d)| (c - d).abs() < 1e-9),
            "{p:?}"
        );
        // with 50 mm of insulation on them it runs on through it to their
        // core (George 2026-12-10)
        {
            use creabim_core::{Assembly, AssemblyUse, Layer, LayerFunction as F};
            let a = Element::new(
                "ETICS",
                ElementKind::Assembly(Assembly::new(
                    AssemblyUse::Wall,
                    vec![
                        Layer::new(F::Insulation, None, 0.05),
                        Layer::new(F::Structure, None, 0.2),
                        Layer::new(F::Insulation, None, 0.05),
                    ],
                )),
            );
            let aid = a.id;
            let mut m2 = doc.model().clone();
            let mut tx = Transaction::new("etics").insert(a);
            for e in m2.iter() {
                if let ElementKind::Wall(w) = &e.kind {
                    let mut w = w.clone();
                    w.assembly = Some(aid);
                    let mut ne = e.clone();
                    ne.kind = ElementKind::Wall(w);
                    tx = tx.replace(e.clone(), ne);
                }
            }
            tx.apply(&mut m2).unwrap();
            let p2 = s.place(&m2).unwrap();
            assert!(
                p2.core_depth
                    .iter()
                    .zip(&p2.depth)
                    .all(|(c, d)| (c - d - 0.05).abs() < 1e-6),
                "{p2:?}"
            );
        }
        let size = creabim_core::soffit::takeoff(doc.model(), &s);
        assert!(
            size.length > 2.0 * (12.0 + 8.5) && size.area > 0.0,
            "{size:?}"
        );
        // detached it stays as it is, and so do the trusses; an edit of it
        // leaves them too (George 2026-12-21)
        {
            let mut own = Document::from_model(doc.model().clone());
            let kept = ends(own.model());
            let tx = creabim_core::detach::detach(own.model(), &[sid]).unwrap();
            own.commit(tx).unwrap();
            let of = |d: &Document| {
                let e = d.model().get(sid).unwrap();
                creabim_core::soffit::of(e).unwrap().clone()
            };
            let mut free = of(&own);
            let now = creabim_core::soffit::takeoff(own.model(), &free);
            assert!((now.area - size.area).abs() < 1e-9 && now.length == size.length);
            let q = free.place(own.model()).unwrap();
            assert!((q.bottom - p.bottom).abs() < 1e-9 && q.closed);
            assert_eq!(q.outward, p.outward);
            let points = free.points();
            let first = free.trace[0];
            free.drag(0, glam::DVec3::new(-0.1, 0.0, 0.0));
            assert_eq!(free.trace[0], first - DVec2::X * 0.1);
            assert!(free.is_closed());
            free.insert_point(0, (free.trace[0] + free.trace[1]) / 2.0);
            assert_eq!(free.points(), points + 1);
            free.remove_point(1);
            free.remove_point(0);
            assert!(free.is_closed() && free.points() == points - 1);
            free.validate().unwrap();
            let before = own.model().get(sid).unwrap().clone();
            let mut after = before.clone();
            after.kind = ElementKind::Soffit(free);
            own.commit(Transaction::new("edit").replace(before, after))
                .unwrap();
            assert_eq!(ends(own.model()), kept);
            let tx = creabim_core::detach::rejoin(own.model(), &[sid]).unwrap();
            own.commit(tx).unwrap();
            assert!(of(&own).own.is_none());
        }
        // the same build-up again is the same assembly
        let (again, new) = s3_assembly(doc.model(), [25.0, 30.0, 5.0]);
        assert_eq!(again, asm);
        assert!(new.is_empty());
        let tx = Transaction::new("rm").remove_cascade(doc.model(), sid);
        doc.commit(tx).unwrap();
        for ((a0, b0), (a1, b1)) in before.iter().zip(ends(doc.model())) {
            assert!(a0.distance(a1) < 1e-6 && b0.distance(b1) < 1e-6);
        }
    }

    /// A roof too low for the trusses' bottom chords out to its edge is
    /// raised just enough when they are laid out (George 2026-12-07), and
    /// their top chords then stay under it.
    #[test]
    fn a_roof_too_low_is_raised_for_the_trusses() {
        let mut m = v05_house(false);
        let roof = m
            .iter()
            .find(|e| matches!(e.kind, ElementKind::Roof(_)))
            .unwrap()
            .clone();
        let mut low = roof.clone();
        if let ElementKind::Roof(r) = &mut low.kind {
            r.base_offset -= 0.3;
        }
        creabim_core::Transaction::new("low")
            .replace(roof.clone(), low)
            .apply(&mut m)
            .unwrap();
        let (tx, p) = truss::place(&m, roof.id, &truss::LayoutSettings::default()).unwrap();
        assert!(p.raised > 0.05 && p.raised < 0.3, "{p:?}");
        tx.apply(&mut m).unwrap();
        for e in m.iter().filter(|e| truss::is_truss(e)) {
            let g = truss::geometry(&m, e).unwrap();
            assert!(
                g.warnings.iter().all(|w| !w.contains("okraji")),
                "{:?}",
                g.warnings
            );
        }
        // done again, nothing more to raise
        let (_, again) = truss::place(&m, roof.id, &truss::LayoutSettings::default()).unwrap();
        assert_eq!(again.raised, 0.0);
    }

    /// A hip roof laid out as the makers do (Sobrino – Zeleneč 2021,
    /// George 2026-12-07): a hip truss on each hip, jack trusses square to
    /// the eaves, none crossing another, each on two supports.
    #[test]
    fn a_hip_roof_gets_hip_trusses_and_jacks_that_never_cross() {
        let mut m = v05_house(false);
        let roof = m
            .iter()
            .find(|e| matches!(e.kind, ElementKind::Roof(_)))
            .unwrap()
            .clone();
        let mut hip = roof.clone();
        if let ElementKind::Roof(r) = &mut hip.kind {
            r.shape = creabim_core::members::RoofShape::Hip;
        }
        creabim_core::Transaction::new("hip")
            .replace(roof.clone(), hip)
            .apply(&mut m)
            .unwrap();
        let (tx, p) = truss::place(&m, roof.id, &truss::LayoutSettings::default()).unwrap();
        assert_eq!(p.hips, 4, "{p:?}");
        assert_eq!(p.girders, 2, "{p:?}");
        assert!(p.jacks >= 10, "{p:?}");
        tx.apply(&mut m).unwrap();
        let chords: Vec<(creabim_core::ElementId, DVec2, DVec2)> = m
            .iter()
            .filter(|e| truss::is_truss(e))
            .filter_map(|e| match &e.kind {
                ElementKind::Beam(b) => Some((e.id, b.start, b.end)),
                _ => None,
            })
            .collect();
        for (i, a) in chords.iter().enumerate() {
            let e = m.get(a.0).unwrap();
            assert!(truss::supports(&m, e).len() >= 2, "{:?} on one support", a);
            for b in &chords[i + 1..] {
                // crossing inside both (meeting at an end is how they hang)
                let (d, f) = (a.2 - a.1, b.2 - b.1);
                let den = d.perp_dot(f);
                if den.abs() < 1e-9 {
                    continue;
                }
                let t = (b.1 - a.1).perp_dot(f) / den;
                let u = (b.1 - a.1).perp_dot(d) / den;
                let inside = |x: f64, len: f64| x * len > 0.05 && (1.0 - x) * len > 0.05;
                assert!(
                    !(inside(t, d.length()) && inside(u, f.length())),
                    "{a:?} crosses {b:?}"
                );
            }
        }
    }

    /// How far a truss sits from the middle of the 12 m house.
    fn middle(m: &Model, id: creabim_core::ElementId) -> f64 {
        match m.get(id).map(|e| &e.kind) {
            Some(ElementKind::Beam(b)) => (b.start.x - 6.0).abs(),
            _ => f64::MAX,
        }
    }

    #[test]
    fn two_supports_share_a_symmetric_truss_equally_and_carry_all_of_it() {
        let m = with_trusses(v05_house(false));
        let (t, st) = roof_tables();
        let td = take_down(&m, &st, &t);
        assert!(!td.trusses.is_empty());
        let mid = td
            .trusses
            .iter()
            .min_by(|a, b| middle(&m, a.id).total_cmp(&middle(&m, b.id)))
            .unwrap();
        assert_eq!(mid.reactions.len(), 2);
        let (r0, r1) = (mid.reactions[0].r.g, mid.reactions[1].r.g);
        assert!(
            (r0 + r1 - mid.total.g).abs() < 1e-6,
            "{r0} {r1} {}",
            mid.total.g
        );
        assert!((r0 - r1).abs() < 0.02 * mid.total.g, "{r0} {r1}");
        // about a metre's width of roof, eaves to eaves
        assert!(mid.width > 0.85 && mid.width < 1.05, "{}", mid.width);
        // the roof goes to the trusses, not to the walls directly
        let wall_g: f64 = td.walls.iter().map(|w| w.top.g * w.length).sum();
        let truss_r: f64 = td
            .trusses
            .iter()
            .flat_map(|t| t.reactions.iter())
            .map(|r| r.r.g)
            .sum();
        let roof = td.areas.iter().find(|a| a.roof).unwrap();
        let roof_g = (roof.gk + roof.roofing) * roof.area;
        assert!(truss_r > 0.95 * roof_g, "{truss_r} {roof_g}");
        assert!(
            (wall_g - truss_r).abs() < 0.05 * roof_g + 1e-6,
            "{wall_g} {truss_r}"
        );
    }

    /// A timber floor (George 2026-12-19): joists under the boards carry
    /// the slab; three short joists hang on a trámový výmen (header)
    /// spanning the walls; the header takes their reactions as points.
    pub(crate) fn timber_floor() -> (Model, ElementId, Vec<ElementId>) {
        use creabim_core::framing::{Framing, Role};
        use creabim_core::members::Beam;
        use creabim_core::{Element, Level, Slab, Transaction, Wall};
        let mut m = Model::new();
        let l1 = Element::new(
            "1. NP",
            ElementKind::Level(Level {
                elevation: 0.0,
                height: 3.0,
            }),
        );
        let l2 = Element::new(
            "Podkrovie",
            ElementKind::Level(Level {
                elevation: 3.0,
                height: 3.0,
            }),
        );
        let (a, b) = (l1.id, l2.id);
        let mut tx = Transaction::new("t").insert(l1).insert(l2);
        for (p, q) in [
            (DVec2::new(0.0, 0.0), DVec2::new(0.0, 5.0)),
            (DVec2::new(4.0, 0.0), DVec2::new(4.0, 5.0)),
            (DVec2::new(0.0, 5.0), DVec2::new(4.0, 5.0)),
        ] {
            let mut w = Wall::new(a, p, q, 0.3, 2.77);
            w.bearing = Some(true);
            tx = tx.insert(Element::new("Stena", ElementKind::Wall(w)));
        }
        let joist = |p: DVec2, q: DVec2, w: f64| {
            let mut bm = Beam::new(a, p, q);
            bm.width = w;
            bm.depth = 0.2;
            bm.top_offset = 0.03;
            bm.framing = Some(Framing::new(Role::Joist));
            Element::new("Trám", ElementKind::Beam(bm))
        };
        let header = joist(DVec2::new(0.0, 2.5), DVec2::new(4.0, 2.5), 0.12);
        let hid = header.id;
        tx = tx.insert(header);
        let mut js = vec![];
        for x in [1.0, 2.0, 3.0] {
            let j = joist(DVec2::new(x, 2.56), DVec2::new(x, 5.0), 0.1);
            js.push(j.id);
            tx = tx.insert(j);
        }
        let mut sl = Slab::new(
            b,
            vec![
                DVec2::new(0.0, 2.5),
                DVec2::new(4.0, 2.5),
                DVec2::new(4.0, 5.0),
                DVec2::new(0.0, 5.0),
            ],
            0.03,
        );
        sl.kind = Some(creabim_core::SlabKind::Floor);
        tx = tx.insert(Element::new("Podlaha", ElementKind::Slab(sl)));
        tx.apply(&mut m).unwrap();
        (m, hid, js)
    }

    #[test]
    fn joists_carry_the_floor_and_hang_their_reactions_on_the_header() {
        let (m, hid, js) = timber_floor();
        let (mut t, st) = roof_tables();
        t.retain(|x| x.id != T_IMPOSED);
        t.extend(fireparams::parse(
            "#table stat_imposed\n#columns key\tqk\tQk\tpsi\ttext\nA_floor\t2,0\t2,0\tA\t\n",
        ));
        let td = take_down(&m, &st, &t);
        let q_all = 2.0 * 4.0 * 2.5;
        let floor = td.areas.iter().find(|a| !a.roof).expect("the floor");
        assert!(floor.unsupported < 0.05, "{floor:?}");
        // each joist's end at the header rests on it
        for j in &js {
            let r = td.beams.iter().find(|r| r.id == *j).expect("a joist's row");
            assert!(r.name.starts_with("Stropný trám D-"), "{}", r.name);
            assert_eq!(r.ends_onto[0], Some(hid), "{r:?}");
            assert!(r.ends[0].q.unwrap() > 0.5, "{r:?}");
        }
        let h = td.beams.iter().find(|r| r.id == hid).unwrap();
        // the header's reactions take the joists' points, all of the
        // imposed load comes down somewhere
        let joists_q: f64 = js
            .iter()
            .map(|j| {
                td.beams.iter().find(|r| r.id == *j).unwrap().ends[0]
                    .q
                    .unwrap()
            })
            .sum();
        let hq = h.ends[0].q.unwrap() + h.ends[1].q.unwrap();
        assert!(hq > joists_q - 1e-9, "{hq} {joists_q}");
        let to_walls: f64 = td
            .walls
            .iter()
            .map(|w| w.top.q.unwrap_or(0.0) * w.length)
            .sum();
        assert!((to_walls - q_all).abs() < 0.2, "{to_walls} vs {q_all}");
        // the points are symmetric: half to each wall
        assert!(
            (h.ends[0].q.unwrap() - h.ends[1].q.unwrap()).abs() < 0.2,
            "{h:?}"
        );
    }

    /// George 2026-12-10: a walkable and storage strip 1,85 m wide in the
    /// middle of the trusses, category A, goes into their reactions.
    #[test]
    fn a_walkable_strip_on_the_trusses_loads_them_in_their_middle() {
        let m = with_trusses(v05_house(false));
        let (mut t, st) = roof_tables();
        t.retain(|x| x.id != T_IMPOSED);
        t.extend(fireparams::parse(
            "#table stat_imposed\n#columns key\tqk\tQk\tpsi\ttext\nA_floor\t2,0\t2,0\tA\t\n",
        ));
        let before = take_down(&m, &st, &t);
        let s = Settings {
            attic_width: 1.85,
            attic_g: 0.2,
            ..st
        };
        let after = take_down(&m, &s, &t);
        let q =
            |td: &TakeDown| -> f64 { td.trusses.iter().map(|r| r.total.q.unwrap_or(0.0)).sum() };
        let g = |td: &TakeDown| -> f64 { td.trusses.iter().map(|r| r.total.g).sum() };
        let common: Vec<&TrussRow> = after
            .trusses
            .iter()
            .filter(|r| matches!(r.kind, truss::TrussKind::Common | truss::TrussKind::Girder))
            .collect();
        assert!(!common.is_empty());
        // about 1,85 m × the trusses' spacing × 2,0 kN/m² on each
        let added = q(&after) - q(&before);
        let strip: f64 = common.iter().map(|r| r.width * 1.85 * 2.0).sum();
        assert!(
            added > 0.0 && (added - strip).abs() < 0.15 * strip,
            "{added} {strip}"
        );
        let added_g = g(&after) - g(&before);
        assert!(
            (added_g - strip / 2.0 * 0.2).abs() < 0.15 * strip / 2.0 * 0.2,
            "{added_g}"
        );
        assert!(
            common[0].notes.iter().any(|n| n.contains(ATTIC)),
            "{:?}",
            common[0].notes
        );
    }

    /// George 2026-12-10: the roof's H load (maintenance) is never taken
    /// with the snow; the larger of the two goes down.
    #[test]
    fn the_roofs_maintenance_load_governs_only_over_less_snow() {
        let h = "#table stat_imposed\n#columns key\tqk\tQk\tpsi\ttext\nH_flat\t0,75\t1,0\tH\t\nH_steep\t0,40\t1,0\tH\t\n";
        assert!((roof_h(&fireparams::parse(h), 25.0).unwrap() - 0.6625).abs() < 1e-9);
        let m = with_trusses(v05_house(false));
        let run = |zone_a: &str| {
            let (mut t, mut st) = roof_tables();
            t.retain(|x| x.id != T_IMPOSED);
            t.extend(fireparams::parse(h));
            t.extend(fireparams::parse(&format!(
                "#table snow_zones\n#columns zone\ta\tb\n2\t{zone_a}\t505"
            )));
            for tb in t.iter_mut() {
                if tb.id == T_SNOW_SHAPE {
                    *tb = fireparams::parse("#table stat_snow_shape\n#columns key\talpha_from\talpha_to\tmu1_from\tmu1_to\ttext\n1\t0\t30\t0,8\t0,8\t\n").remove(0);
                }
                if tb.id == T_SNOW_EXPOSURE {
                    *tb = fireparams::parse("#table stat_snow_exposure\n#columns key\tvalue\ttext\nCe_normal\t1,0\t\nCt\t1,0\t\n").remove(0);
                }
            }
            st.snow_zone = "2".into();
            st.altitude = Some(0.0);
            take_down(&m, &st, &t)
        };
        let q =
            |td: &TakeDown| -> f64 { td.trusses.iter().map(|r| r.total.q.unwrap_or(0.0)).sum() };
        let sn =
            |td: &TakeDown| -> f64 { td.trusses.iter().map(|r| r.total.s.unwrap_or(0.0)).sum() };
        // little snow (sk 0,30 → s 0,24): H governs, no snow with it
        let low = run("0,3");
        assert!(q(&low) > 0.0 && sn(&low) < 1e-9, "{} {}", q(&low), sn(&low));
        assert!(low.areas.iter().any(|a| a.roof && a.qk.is_some()));
        // much snow (sk 2,0 → s 1,6): snow governs, no H
        let high = run("2,0");
        assert!(
            q(&high) < 1e-9 && sn(&high) > 0.0,
            "{} {}",
            q(&high),
            sn(&high)
        );
    }

    #[test]
    fn a_ceiling_hung_under_the_trusses_goes_into_their_reactions() {
        use creabim_core::{Ceiling, Element, Hatch, Material, Transaction};
        let m0 = with_trusses(v05_house(false));
        let (t, st) = roof_tables();
        let before = take_down(&m0, &st, &t);
        // a plasterboard ceiling of only a material (no build-up), its
        // top at the bottom chord, over the walls' inside (12 × 8,5 less
        // the 0,15 of the walls' halves)
        let mut m = m0.clone();
        let mut mat = Material::new(Hatch::Diagonal, [0.8, 0.8, 0.8]);
        mat.density = Some(933.0);
        let me = Element::new("SDK", ElementKind::Material(mat));
        let level = m
            .iter()
            .find(|e| matches!(e.kind, ElementKind::Level(_)))
            .unwrap()
            .id;
        let (x0, x1, y0, y1) = (0.15, 11.85, 0.15, 8.35);
        let c = Ceiling {
            level,
            boundary: vec![
                DVec2::new(x0, y0),
                DVec2::new(x1, y0),
                DVec2::new(x1, y1),
                DVec2::new(x0, y1),
            ],
            room: None,
            height: 2.8 - 0.015,
            thickness: 0.015,
            material: Some(me.id),
            grid: 0.0,
            assembly: None,
            roof_space: None,
        };
        let mut ce = Element::new("Podhľad", ElementKind::Ceiling(c));
        ce.mark = Some("S-1".into());
        Transaction::new("t")
            .insert(me)
            .insert(ce)
            .apply(&mut m)
            .unwrap();
        let after = take_down(&m, &st, &t);
        let g = 0.015 * 933.0 * GRAVITY / 1000.0;
        let want = g * (x1 - x0) * (y1 - y0);
        let ceiling: f64 = after.trusses.iter().map(|r| r.g_ceiling).sum();
        assert!((ceiling - want).abs() < 0.03 * want, "{ceiling} {want}");
        let sum = |td: &TakeDown| -> f64 {
            td.trusses
                .iter()
                .flat_map(|t| t.reactions.iter())
                .map(|r| r.r.g)
                .sum()
        };
        let more = sum(&after) - sum(&before);
        assert!((more - ceiling).abs() < 1e-6, "{more} {ceiling}");
        // each truss tells what its Gk is made of
        let mid = after.trusses.iter().find(|r| r.g_ceiling > 0.0).unwrap();
        assert!(
            mid.notes[0].starts_with("Gk = vl. tiaž")
                && mid.notes[0].contains("podhľad s izoláciou"),
            "{:?}",
            mid.notes
        );
        let parts = mid.own.unwrap() + mid.g_roof + mid.g_ceiling + mid.g_hung;
        assert!(
            (parts - mid.total.g).abs() < 1e-6,
            "{parts} {}",
            mid.total.g
        );
    }

    #[test]
    fn an_inner_wall_takes_its_continuous_beam_share() {
        let m = with_trusses(v05_house(true));
        let (t, st) = roof_tables();
        let td = take_down(&m, &st, &t);
        let mid = td
            .trusses
            .iter()
            .min_by(|a, b| middle(&m, a.id).total_cmp(&middle(&m, b.id)))
            .unwrap();
        assert_eq!(mid.reactions.len(), 3, "{:?}", mid.reactions);
        let sum: f64 = mid.reactions.iter().map(|r| r.r.g).sum();
        assert!((sum - mid.total.g).abs() < 1e-6);
        // a continuous beam over two near-equal spans: the inner support
        // carries the most
        assert!(mid.reactions[1].r.g > mid.reactions[0].r.g);
        assert!(mid.reactions[1].r.g > mid.reactions[2].r.g);
    }

    #[test]
    fn drifted_snow_loads_each_support_with_its_worst_side() {
        let m = with_trusses(v05_house(false));
        let (mut t, mut st) = roof_tables();
        t.extend(fireparams::parse(
            "#table snow_zones\n#columns zone\ta\tb\n2\t0,425\t505",
        ));
        for tb in t.iter_mut() {
            if tb.id == T_SNOW_SHAPE {
                *tb = fireparams::parse("#table stat_snow_shape\n#columns key\talpha_from\talpha_to\tmu1_from\tmu1_to\ttext\n1\t0\t30\t0,8\t0,8\t\n").remove(0);
            }
            if tb.id == T_SNOW_EXPOSURE {
                *tb = fireparams::parse("#table stat_snow_exposure\n#columns key\tvalue\ttext\nCe_normal\t1,0\t\nCt\t1,0\t\n").remove(0);
            }
        }
        st.snow_zone = "2".into();
        st.altitude = Some(300.0);
        let mid = |td: &TakeDown| {
            td.trusses
                .iter()
                .min_by(|a, b| middle(&m, a.id).total_cmp(&middle(&m, b.id)))
                .unwrap()
                .clone()
        };
        let even = mid(&take_down(&m, &st, &t));
        let (s0, s1) = (
            even.reactions[0].r.s.unwrap(),
            even.reactions[1].r.s.unwrap(),
        );
        assert!(s0 > 0.1 && (s0 - s1).abs() < 0.02 * s0, "{s0} {s1}");
        // the template already holds an empty stat_timber_coef: fill it in
        t.retain(|tb| tb.id != crate::roofcheck::T_TIMBER_COEF);
        t.extend(fireparams::parse(
            "#table stat_timber_coef\n#columns key\tvalue\ttext\nsnow_drift\t0,5\t\n",
        ));
        let drifted = mid(&take_down(&m, &st, &t));
        let d0 = drifted.reactions[0].r.s.unwrap();
        // a symmetric truss: half the snow off one side unloads the far
        // support less than the near one, so neither case beats the even
        // snow at a support by much; the worst is never below it
        assert!(d0 >= s0 - 1e-9, "{d0} {s0}");
        assert!(drifted.notes.iter().any(|n| n.contains("5.3.3")));
    }

    /// Made-up wind tables (not the norm's): every roof zone sucks
    /// `roof` or, as its second case, presses `second`; the walls `wall`.
    fn wind_tables(
        t: &mut Vec<ParamTable>,
        st: &mut Settings,
        roof: &str,
        second: &str,
        wall: &str,
    ) {
        let alpha = |k: &str| k.trim_start_matches('a').replace('.', ",");
        for tb in t.iter_mut() {
            if !tb.id.starts_with("stat_wind_cpe") {
                continue;
            }
            let walls = tb.id == wind::T_CPE_WALLS;
            let cols = tb.columns.clone();
            for r in tb.rows.iter_mut() {
                let a = alpha(&r[0]);
                for (i, c) in cols.iter().enumerate().skip(1) {
                    r[i] = match c.as_str() {
                        "alpha" => a.clone(),
                        "text" => String::new(),
                        _ if walls => wall.into(),
                        c if c.ends_with('b') => second.into(),
                        _ => roof.into(),
                    };
                }
            }
        }
        t.extend(fireparams::parse(
            "#table wind_zones\n#columns zone\tqb\tnote\nX\t0,5\t\n",
        ));
        for tb in t.iter_mut() {
            if tb.id == T_WIND_TERRAIN {
                *tb = fireparams::parse(
                    "#table stat_wind_terrain\n#columns key\tz0\tzmin\ttext\nII\t0,05\t2\t\n",
                )
                .remove(0);
            }
            if tb.id == T_WIND_BASIC {
                *tb = fireparams::parse("#table stat_wind_basic\n#columns key\tvalue\ttext\ncdir\t1\t\ncseason\t1\t\nrho_air\t1,25\t\nco\t1\t\nz0_II\t0,05\t\nkl\t1\t\n").remove(0);
            }
            if tb.id == T_COMBINATION {
                *tb = fireparams::parse("#table stat_combination\n#columns key\tvalue\ttext\ngamma_G_inf\t1\t\ngamma_Q\t1,5\t\n").remove(0);
            }
        }
        st.wind_zone = "X".into();
        st.terrain = "II".into();
    }

    #[test]
    fn wind_lifts_and_presses_each_truss_support() {
        let m = with_trusses(v05_house(false));
        let (mut t, mut st) = roof_tables();
        // without the zone: no wind, and the take-down says why
        let td = take_down(&m, &st, &t);
        assert!(td
            .trusses
            .iter()
            .all(|tr| tr.reactions.iter().all(|r| r.wind.is_none())));
        assert!(td.warnings.iter().any(|w| w.contains("veterná oblasť")));
        wind_tables(&mut t, &mut st, "-1,0", "0,5", "0");
        let td = take_down(&m, &st, &t);
        assert_eq!(td.wind.len(), 1, "{:?}", td.warnings);
        let w = &td.wind[0];
        // ze = the ridge above ±0: qp by (4.8)
        let top = w.ze;
        assert!(top > 4.0 && top < 7.0, "{top}");
        let expect = wind::qp(0.5, top, 0.05, 2.0, 0.05, 1.0, 1.0);
        assert!((w.qp - expect).abs() < 1e-9);
        let mid = td
            .trusses
            .iter()
            .min_by(|a, b| middle(&m, a.id).total_cmp(&middle(&m, b.id)))
            .unwrap();
        // all the roof sucking at −1,0 lifts each support by about half
        // of qp × the truss's plan area; pressing at 0,5 half of that
        let half = w.qp * mid.area / 2.0;
        for r in &mid.reactions {
            let wr = r.wind.unwrap();
            assert!((wr.lift + half).abs() < 0.05 * half, "{wr:?} {half}");
            assert!((wr.push - 0.5 * half).abs() < 0.05 * half, "{wr:?} {half}");
        }
        // the light truss lifts off: anchor it
        let g = mid.reactions[0].r.g;
        if g < 1.5 * half {
            assert!(mid.reactions[0].wind.unwrap().uplift_ed.is_some());
            assert!(mid.notes.iter().any(|n| n.contains("kotviť")));
        }
        // the walls' pressure under the overhang lifts it more
        let (mut t2, mut st2) = roof_tables();
        wind_tables(&mut t2, &mut st2, "-1,0", "0,5", "0,8");
        let td2 = take_down(&m, &st2, &t2);
        let mid2 = td2.trusses.iter().find(|x| x.id == mid.id).unwrap();
        assert!(mid2.reactions[0].wind.unwrap().lift < mid.reactions[0].wind.unwrap().lift - 0.01);
    }

    #[test]
    fn the_template_has_no_values() {
        for t in template() {
            let text = t.column("text");
            for r in &t.rows {
                for (i, c) in r.iter().enumerate().skip(1) {
                    if Some(i) != text {
                        assert!(c.is_empty(), "{} {}: {c}", t.id, r[0]);
                    }
                }
            }
        }
        // the file round-trips
        let back = fireparams::parse(&fireparams::write(&template()));
        assert_eq!(back.len(), template().len());
    }

    #[test]
    fn design_values_wait_for_the_norm() {
        let l = Load {
            g: 10.0,
            q: Some(2.0),
            s: Some(1.0),
        };
        assert_eq!(l.design(&template(), "A", "snow_up_to_1000"), None);
        // filled by hand (test numbers, not the norm's)
        let mut t = template();
        let set = |t: &mut Vec<ParamTable>, id: &str, key: &str, col: &str, v: &str| {
            let tb = t.iter_mut().find(|x| x.id == id).unwrap();
            let c = tb.column(col).unwrap();
            let r = tb.rows.iter().position(|r| r[0] == key).unwrap();
            tb.rows[r][c] = v.into();
        };
        set(&mut t, T_COMBINATION, "gamma_G_sup", "value", "2");
        set(&mut t, T_COMBINATION, "gamma_Q", "value", "3");
        set(&mut t, T_COMBINATION, "expression", "value", "6.10");
        set(&mut t, T_PSI, "A", "psi0", "0,5");
        set(&mut t, T_PSI, "snow_up_to_1000", "psi0", "0,5");
        // 2·10 + max(3·2 + 3·0,5·1, 3·1 + 3·0,5·2) = 20 + 7,5
        assert_eq!(l.design(&t, "A", "snow_up_to_1000"), Some(27.5));
    }

    #[test]
    fn ground_snow_follows_the_roofers_rule() {
        let t = fireparams::parse("#table snow_zones\n#columns zone\ta\tb\n1\t0,454\t970\n");
        let s = ground_snow(&t, "1", 150.0).unwrap();
        assert!((s - 0.6086).abs() < 1e-3);
        assert_eq!(ground_snow(&t, "", 150.0), None);
    }

    #[test]
    fn mu1_reads_the_intervals() {
        let t = fireparams::parse(
            "#table stat_snow_shape\n#columns key\talpha_from\talpha_to\tmu1_from\tmu1_to\ttext\n1\t0\t10\t1\t1\t\n2\t10\t20\t1\t0\t\n",
        );
        assert_eq!(mu1(&t, 5.0), Some(1.0));
        assert_eq!(mu1(&t, 15.0), Some(0.5));
        assert_eq!(mu1(&t, 25.0), None);
    }

    /// Made-up numbers in the norm's places (the method only).
    fn accidental_tables() -> Vec<ParamTable> {
        fireparams::parse(
            "#table snow_exceptional\n#columns zone\tCesl\n1\t2\n\
             #table stat_accidental\n#columns key\tvalue\ngamma_G\t1\nlead\tpsi1\n\
             #table stat_psi\n#columns key\tpsi0\tpsi1\tpsi2\nA\t0,7\t0,6\t0,4\nwind\t0,6\t0,25\t0\nsnow_up_to_1000\t0,5\t0,1\t0\n",
        )
    }

    #[test]
    fn the_snows_psi_1_and_2_follow_the_altitude() {
        let mut t = accidental_tables();
        // a table of before: the row of STN EN 1990
        assert_eq!(snow_psi(&t, 100.0, "psi1"), Some(0.1));
        t.extend(fireparams::parse(
            "#table stat_snow_psi\n#columns key\tvalue\npsi1_coef\t0,8\npsi1_alt\t1000\npsi1_max\t0,7\npsi2_coef\t0,1\npsi2_alt\t10\npsi2_max\t0,3\nalt_max\t1000\n",
        ));
        // 0,8·√(1 − 0,8²) = 0,48; 0,1·√(50/10 − 1) = 0,2
        assert!((snow_psi(&t, 200.0, "psi1").unwrap() - 0.48).abs() < 1e-9);
        assert!((snow_psi(&t, 50.0, "psi2").unwrap() - 0.2).abs() < 1e-9);
        // the limits, and nothing under the root below 0
        assert_eq!(snow_psi(&t, 990.0, "psi1"), Some(0.7));
        assert_eq!(snow_psi(&t, 990.0, "psi2"), Some(0.3));
        assert_eq!(snow_psi(&t, 5.0, "psi2"), Some(0.0));
        assert_eq!(snow_psi(&t, 200.0, "psi0"), Some(0.5));
    }

    #[test]
    fn the_accidental_situation_needs_a_region_and_the_norm() {
        let t = accidental_tables();
        let mut s = Settings::default();
        // no snow zone at all: nothing to say
        assert_eq!(accidental(&t, &s, "A").map(|a| a.is_some()), Ok(false));
        s.snow_zone = "2".into();
        assert!(accidental(&t, &s, "A").unwrap_err().contains("región"));
        s.snow_region = NO_REGION.into();
        assert_eq!(accidental(&t, &s, "A").map(|a| a.is_some()), Ok(false));
        s.snow_region = "1".into();
        assert!(accidental(&template(), &s, "A").is_err());
        let a = accidental(&t, &s, "A").unwrap().unwrap();
        assert_eq!(a.sets(), vec![[1.0, 0.6, 2.0, 0.0], [1.0, 0.4, 2.0, 0.25]]);
        let l = Load {
            g: 10.0,
            q: Some(5.0),
            s: Some(3.0),
        };
        // 10 + 0,6·5 + 2·3
        assert_eq!(a.design(&l), Some(19.0));
    }

    #[test]
    fn exceptional_snow_is_carried_where_the_maintenance_load_governs() {
        let m = with_trusses(v05_house(false));
        let (mut t, mut st) = roof_tables();
        let own = fireparams::parse(
            "#table stat_imposed\n#columns key\tqk\tQk\tpsi\ttext\nH_flat\t0,75\t1,0\tH\t\nH_steep\t0,40\t1,0\tH\t\n\
             #table snow_zones\n#columns zone\ta\tb\n2\t0,3\t505\n\
             #table stat_snow_shape\n#columns key\talpha_from\talpha_to\tmu1_from\tmu1_to\n1\t0\t30\t0,8\t0,8\n\
             #table stat_snow_exposure\n#columns key\tvalue\nCe_normal\t1,0\nCt\t1,0\n",
        )
        .into_iter()
        .chain(accidental_tables())
        .collect::<Vec<_>>();
        t.retain(|x| !own.iter().any(|o| o.id == x.id));
        t.extend(own);
        st.snow_zone = "2".into();
        st.altitude = Some(0.0);
        let td = take_down(&m, &st, &t);
        assert!(td.accidental().is_none());
        assert!(
            td.warnings.iter().any(|w| w.contains("Mimoriadny sneh")),
            "{:?}",
            td.warnings
        );
        st.snow_region = "1".into();
        let td = take_down(&m, &st, &t);
        assert!((td.s_ad(&t, &st).unwrap() - 0.6).abs() < 1e-9);
        let sum =
            |td: &TakeDown| -> f64 { td.trusses.iter().map(|r| r.total.s.unwrap_or(0.0)).sum() };
        // H 0,55 over s 0,24: no snow in the persistent take-down, the
        // whole of it in the accidental one
        assert!(sum(&td) < 1e-9);
        let (a, at) = td.accidental().unwrap();
        assert_eq!(a.cesl, 2.0);
        assert!(sum(at) > 0.0);
    }
}
