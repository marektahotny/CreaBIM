//! Steam humidification of the supply air (George 2026-12-17: electrode
//! steam humidifiers, the reference product ELAPP EA, a Slovak maker).
//!
//! What the air needs: the outdoor air in winter carries the vapour
//! pressure p_e of STN 73 0540-3 table 4 at the design outside
//! temperature θe (between its rows linearly); a counterflow plate
//! exchanger passes no moisture, so the supply air keeps it. Brought to
//! the rooms' relative humidity φi at θi (saturation pressure by STN 73
//! 0540-3 formulas 8, 9), the steam needed is
//! m = V·ρ·(x_i − x_e), x = 0,622·p/(p_atm − p), ρ 1,2 kg/m³, p_atm
//! 101 325 Pa. The moisture people and cooking give off is not counted
//! (on the side of safety).
//!
//! The humidifiers: the maker's catalogue sheet and its recommendations
//! for designers P17-02 (elapp.sk, read 2026-12-17): steam output, its
//! range, electrical input, voltage, phases, current, size, weight,
//! steam hoses, water ¾" and waste DN 25, the steam distributors'
//! lengths. No prices are published (on request). The outputs name
//! the kind and output, never the maker (George 2026-12-16).

use crate::thermcheck::{self, Psat};
use creabim_core::fireparams::ParamTable;
use serde::{Deserialize, Serialize};

/// The air's density, kg/m³ (as the duct heat transfer).
const RHO: f64 = 1.2;
/// The standard atmosphere, Pa.
pub const P_ATM: f64 = 101_325.0;

/// Where the humidifiers' data come from.
pub const SOURCE: &str = "katalógový list parných zvlhčovačov a P17-02 Doporučenia pre projektovanie a montáž (elapp.sk, 17. 12. 2026); cena na dopyt";

/// How the supply air is humidified.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Kind {
    #[default]
    None,
    /// An electrode steam humidifier, its steam into the supply duct.
    Steam,
}

/// The settings in the recuperation window.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Opts {
    pub kind: Kind,
    /// The rooms' relative humidity to keep, %; none: φi of STN 73
    /// 0540-2 čl. 6.1.3 (the project's tables).
    pub phi: Option<f64>,
}

/// One humidifier of the maker's range.
#[derive(Debug, PartialEq)]
pub struct Humidifier {
    /// The type, as the maker names it.
    pub code: &'static str,
    /// Steam, kg/h: the most, and the least it holds.
    pub kg_h: f64,
    pub kg_h_min: f64,
    /// Electrical input, W, and how it is fed.
    pub power_w: f64,
    pub volts: u32,
    pub phases: u32,
    pub amps: f64,
    /// Width, height, depth, m (on a wall).
    pub size: [f64; 3],
    /// Weight in service, kg.
    pub kg: f64,
    /// Steam hoses: their DN and how many.
    pub hose_dn: f64,
    pub hoses: u32,
}

impl Humidifier {
    /// What it is, without its maker.
    pub fn generic(&self) -> String {
        let kw = format!("{}", self.power_w / 1000.0).replace('.', ",");
        let v = if self.phases == 3 {
            "400 V 3N".to_string()
        } else {
            format!("{} V", self.volts)
        };
        format!(
            "Elektródový parný zvlhčovač {} kg/h, {kw} kW / {v}, s rozdeľovačom pary do potrubia",
            self.kg_h
        )
    }

    pub fn source(&self) -> String {
        format!("referenčný výrobok ELAPP {}.0x; {SOURCE}", self.code)
    }

    /// The water inlet (¾") and the waste (DN 25) of the catalogue.
    pub const WATER_DN: f64 = 20.0;
    pub const WASTE_DN: f64 = 25.0;
}

#[allow(clippy::too_many_arguments)]
const fn h(
    code: &'static str,
    kg_h: f64,
    kg_h_min: f64,
    power_w: f64,
    volts: u32,
    phases: u32,
    amps: f64,
    size: [f64; 3],
    kg: f64,
    hose_dn: f64,
    hoses: u32,
) -> Humidifier {
    Humidifier {
        code,
        kg_h,
        kg_h_min,
        power_w,
        volts,
        phases,
        amps,
        size,
        kg,
        hose_dn,
        hoses,
    }
}

/// The maker's range (catalogue sheet, the innovated series EA…A: its
/// output ranges); EA 104 at 230 V
/// single-phase (it is made for 400 V 3N too), the weight of the
/// version with the steam into the duct (.0x). EA 160 and EA 190 are two
/// boilers: twice the input.
pub const RANGE: &[Humidifier] = &[
    h(
        "EA 104",
        4.0,
        0.0,
        3_000.0,
        230,
        1,
        13.0,
        [0.45, 0.70, 0.30],
        18.0,
        25.0,
        1,
    ),
    h(
        "EA 109",
        9.0,
        0.0,
        6_900.0,
        400,
        3,
        10.0,
        [0.45, 0.70, 0.30],
        19.0,
        25.0,
        1,
    ),
    h(
        "EA 118",
        18.0,
        0.0,
        13_700.0,
        400,
        3,
        19.8,
        [0.45, 0.70, 0.30],
        34.0,
        25.0,
        2,
    ),
    h(
        "EA 130",
        30.0,
        3.0,
        22_500.0,
        400,
        3,
        32.5,
        [0.60, 0.766, 0.38],
        60.0,
        40.0,
        1,
    ),
    h(
        "EA 145",
        45.0,
        4.5,
        33_800.0,
        400,
        3,
        48.8,
        [0.60, 0.766, 0.38],
        86.0,
        40.0,
        2,
    ),
    h(
        "EA 160",
        60.0,
        6.0,
        45_000.0,
        400,
        3,
        65.0,
        [1.09, 0.766, 0.38],
        102.0,
        40.0,
        2,
    ),
    h(
        "EA 190",
        90.0,
        9.0,
        67_600.0,
        400,
        3,
        97.6,
        [1.09, 0.766, 0.38],
        160.0,
        40.0,
        4,
    ),
];

/// The steam distributors' lengths the maker supplies, mm.
pub const DISTRIBUTOR_25: &[f64] = &[
    200.0, 250.0, 300.0, 350.0, 400.0, 450.0, 500.0, 550.0, 600.0, 800.0, 900.0,
];
pub const DISTRIBUTOR_40: &[f64] = &[
    300.0, 350.0, 400.0, 450.0, 500.0, 550.0, 600.0, 650.0, 700.0, 800.0, 900.0, 1000.0, 1200.0,
];

/// The type kept under `code`.
pub fn by_code(code: &str) -> Option<&'static Humidifier> {
    RANGE.iter().find(|h| h.code == code)
}

/// Moisture content, kg/kg dry air, at vapour pressure `p` Pa.
pub fn x_of(p: f64) -> f64 {
    0.622 * p / (P_ATM - p)
}

/// The outdoor vapour pressure at `te` by STN 73 0540-3 table 4, Pa
/// (between its rows linearly; at its ends its end rows).
pub fn p_outdoor(tables: &[ParamTable], te: f64) -> Option<f64> {
    let t = tables.iter().find(|t| t.id == crate::glaser::SK_ANNUAL)?;
    let cp = t.column("p_e_Pa")?;
    let num = |s: &str| s.trim().replace(',', ".").parse::<f64>().ok();
    let mut rows: Vec<(f64, f64)> = t
        .rows
        .iter()
        .filter_map(|r| Some((num(r.first()?)?, num(r.get(cp)?)?)))
        .collect();
    rows.sort_by(|a, b| a.0.total_cmp(&b.0));
    let (first, last) = (*rows.first()?, *rows.last()?);
    if te <= first.0 {
        return Some(first.1);
    }
    if te >= last.0 {
        return Some(last.1);
    }
    let i = rows.windows(2).position(|w| te <= w[1].0)?;
    let (a, b) = (rows[i], rows[i + 1]);
    Some(a.1 + (te - a.0) / (b.0 - a.0) * (b.1 - a.1))
}

/// What the humidifier does at the design point.
#[derive(Clone, Debug, PartialEq)]
pub struct Sized {
    pub code: &'static str,
    pub flow: f64,
    /// Outdoor: θe, p_e, x_e (g/kg); inside: θi, φi, x_i (g/kg).
    pub te: f64,
    pub p_e: f64,
    pub x_e: f64,
    pub ti: f64,
    pub phi: f64,
    pub x_i: f64,
    /// Steam needed, kg/h.
    pub need: f64,
    pub ok: bool,
    /// The steam distributor: its DN and the longest length that fits
    /// the duct, mm (none: the shortest does not fit).
    pub distributor: Option<(f64, f64)>,
    pub notes: Vec<String>,
}

fn c(v: f64, d: usize) -> String {
    format!("{v:.d$}").replace('.', ",")
}

/// The humidifier for `flow` m³/h of outdoor air at `te` brought to
/// `phi` % at `ti`, its steam into a duct of `duct_mm` (inner width or
/// Ø); none without the norm tables.
pub fn size(
    tables: &[ParamTable],
    flow: f64,
    te: f64,
    ti: f64,
    phi: f64,
    duct_mm: f64,
) -> Result<Sized, String> {
    let psat = Psat::of(tables)
        .ok_or("Zvlhčovanie: v tabuľkách noriem chýbajú vzorce STN 73 0540-3 (8), (9).")?;
    let p_e = p_outdoor(tables, te)
        .ok_or("Zvlhčovanie: v tabuľkách noriem chýba STN 73 0540-3 tab. 4.")?;
    Ok(size_with(&psat, p_e, flow, te, ti, phi, duct_mm))
}

/// [`size`] with the saturation pressure and the outdoor vapour pressure given.
pub fn size_with(
    psat: &Psat,
    p_e: f64,
    flow: f64,
    te: f64,
    ti: f64,
    phi: f64,
    duct_mm: f64,
) -> Sized {
    let x_e = x_of(p_e);
    let x_i = x_of(phi / 100.0 * psat.p(ti));
    let need = (flow * RHO * (x_i - x_e)).max(0.0);
    let h = RANGE
        .iter()
        .find(|h| h.kg_h >= need)
        .unwrap_or(&RANGE[RANGE.len() - 1]);
    let lengths = if h.hose_dn > 30.0 {
        DISTRIBUTOR_40
    } else {
        DISTRIBUTOR_25
    };
    let distributor = lengths
        .iter()
        .copied()
        .rfind(|l| *l <= duct_mm)
        .map(|l| (h.hose_dn, l));
    let mut s = Sized {
        code: h.code,
        flow,
        te,
        p_e,
        x_e: x_e * 1000.0,
        ti,
        phi,
        x_i: x_i * 1000.0,
        need,
        ok: h.kg_h >= need,
        distributor,
        notes: vec![],
    };
    if !s.ok {
        s.notes.push(format!(
            "Zvlhčovanie potrebuje {} kg/h, najväčší typ dá {} kg/h: rozdeliť na viac zvlhčovačov.",
            c(need, 1),
            c(h.kg_h, 0)
        ));
    }
    if need > 0.0 && need < h.kg_h_min {
        s.notes.push(format!(
            "Potreba {} kg/h je pod najmenším výkonom zvlhčovača {} kg/h: bude pracovať prerušovane (dvojpolohovo).",
            c(need, 2),
            c(h.kg_h_min, 1)
        ));
    }
    match distributor {
        Some(_) => {}
        None => s.notes.push(format!(
            "Najkratší rozdeľovač pary DN {:.0} má {:.0} mm a do potrubia {:.0} mm sa nezmestí: para do vlhčiaceho úseku väčšieho prierezu (vodotesný, s odtokom kondenzátu a revíznym otvorom, ako odporúča výrobca).",
            h.hose_dn,
            lengths[0],
            duct_mm
        )),
    }
    s.notes.push(
        "Vzdialenosť rozdeľovača od kolien, odbočiek, filtra a ventilátora má byť väčšia ako dovlhčovacia dráha; výrobca uvádza 0,5 až 8 m podľa rozdielu relatívnej vlhkosti 5 až 90 % pred a za rozdeľovačom, výpočet dráhy nedáva. Zvlhčovač blokovať pri poruche VZT (kontakt ventilátora, snímač prúdenia, obmedzovací hygrostat)."
            .into(),
    );
    s
}

/// The rooms' φi to humidify to when none is set: STN 73 0540-2 čl. 6.1.3.
pub fn phi_default(tables: &[ParamTable]) -> Option<f64> {
    thermcheck::phi_i_condensation(tables)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The Magnus formula in the form STN 73 0540-3 (8) and (9) take.
    fn psat() -> Psat {
        let text = "#table vzorce\n#columns key\tvzorec\np_sat_plus\t610,5·exp(17,269·θ/(237,3+θ))\np_sat_minus\t610,5·exp(21,875·θ/(265,5+θ))\n";
        Psat::of(&creabim_core::fireparams::parse(text)).unwrap()
    }

    #[test]
    fn the_steam_needed_and_the_humidifier() {
        // 150 m³/h, outdoor 200 Pa, inside 20 °C 50 %
        let s = size_with(&psat(), 200.0, 150.0, -11.0, 20.0, 50.0, 160.0);
        assert!((s.x_e - 1.23).abs() < 0.01, "{s:?}");
        assert!((s.x_i - 7.27).abs() < 0.05, "{s:?}");
        assert!((s.need - 1.09).abs() < 0.02, "{s:?}");
        assert_eq!(s.code, "EA 104");
        assert!(s.ok);
        // Ø160 takes no distributor (the shortest is 200 mm)
        assert!(s.distributor.is_none());
        let s = size_with(&psat(), 200.0, 150.0, -11.0, 20.0, 50.0, 400.0);
        assert_eq!(s.distributor, Some((25.0, 400.0)));
        // 2 000 m³/h need EA 118
        let s = size_with(&psat(), 200.0, 2000.0, -11.0, 20.0, 50.0, 800.0);
        assert_eq!(s.code, "EA 118");
        assert!(RANGE.iter().all(|h| !h.generic().contains("ELAPP")));
    }
}
