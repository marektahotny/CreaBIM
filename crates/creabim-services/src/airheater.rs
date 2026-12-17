//! The heater after the heat recovery unit: the supply air leaves the
//! unit's exchanger colder than the rooms and is heated in the supply
//! duct, by hot water from the heat source or electrically (George
//! 2026-12-17: both, chosen in the recuperation window).
//!
//! What the air needs: the unit's exchanger warms the outdoor air at the
//! design outside temperature θe by its temperature efficiency η towards
//! the extract air, θ1 = θe + η·(θex − θe); the heater brings it to the
//! supply temperature θ2: Φ = V·ρ·cp·(θ2 − θ1), ρ 1,2 kg/m³, cp
//! 1 010 J/(kg·K), as the duct heat transfer of the supply air
//! ([`crate::ductinsul`]).
//!
//! The heaters, round duct heaters the size of the unit's spigots, are
//! sized on a reference product's data; what the outputs name is the kind
//! and size, never the maker (George 2026-12-16: the outputs serve public
//! procurement too):
//! - water: the maker's calculator (systemair.com, product page,
//!   Performance, version 2026-12-14), inlet air 10 °C, inlet water
//!   40 °C, the heat output at three water flows for three or five air
//!   flows. The output is taken proportional to the difference of the
//!   inlet water and inlet air temperatures (a check at 15 °C air and
//!   35 °C water gave the maker's 0,33 kW against 0,51 kW at 10/40 °C,
//!   the rule 0,34 kW: 3 % over); between the points linearly in the air flow and in
//!   the logarithm of the water flow, the losses on the log-log line.
//!   Ø100 has the coil of Ø125 and Ø200 the coil of Ø160 (same casing,
//!   the same results in the calculator).
//! - electric: the maker's list of powers (SK e-shop, 17. 12. 2026); the
//!   least air flow is 1,5 m/s in the duct and the air leaving it 50 °C
//!   at most, as the maker writes; the pressure loss where the
//!   calculator gave it, by the square law.

use serde::{Deserialize, Serialize};

/// ρ·cp of the air, W·h/(m³·K): 1,2 kg/m³ × 1 010 J/(kg·K) / 3 600.
pub const RHO_CP: f64 = 1.2 * 1010.0 / 3600.0;

/// The water's specific heat, kJ/(kg·K), a litre a kilogram.
const CW: f64 = 4.18;

/// The least air velocity in an electric heater, m/s (the maker's text).
pub const ELECTRIC_MIN_V: f64 = 1.5;

/// The warmest air an electric heater may let out, °C (the maker's text).
pub const ELECTRIC_MAX_OUT: f64 = 50.0;

/// Where the heaters' data come from.
pub const SOURCE: &str = "výpočtový program výrobcu (systemair.com, verzia 2026-12-14) a SK e-shop výrobcu (shop.systemair.com/sk-SK, ceny bez DPH, 17. 12. 2026)";

/// What heats the supply air after the unit.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Kind {
    /// Nothing: the air goes in as the exchanger leaves it.
    #[default]
    None,
    /// Hot water from the heat source.
    Water,
    /// Electric.
    Electric,
}

/// The heater's settings in the recuperation window.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Opts {
    pub kind: Kind,
    /// The unit's temperature efficiency on the supply side, % (from the
    /// unit's sheet); none: the catalogue's, if it has one.
    pub efficiency: Option<f64>,
    /// The heating water's flow temperature at the heater, °C; none:
    /// the heat source's flow temperature.
    pub t_water: Option<f64>,
}

/// A water coil, by the maker's calculator at 10 °C air and 40 °C water.
#[derive(Debug, PartialEq)]
pub struct Coil {
    /// The water flows of the calculator's runs, l/s.
    pub water: [f64; 3],
    /// By air flow (m³/h, rising): the heat output, kW, at each water flow.
    pub output: &'static [(f64, [f64; 3])],
    /// The air side's loss, Pa, by air flow, m³/h.
    pub air_dp: &'static [(f64, f64)],
    /// The water side's loss, kPa, at each water flow.
    pub water_dp: [f64; 3],
}

/// The inlet temperatures the coils' outputs are given at, °C.
const COIL_AIR: f64 = 10.0;
const COIL_WATER: f64 = 40.0;

/// The coil of the heaters Ø100 and Ø125.
pub const COIL_SMALL: Coil = Coil {
    water: [0.010, 0.030, 0.080],
    output: &[
        (75.0, [0.33, 0.43, 0.47]),
        (150.0, [0.43, 0.62, 0.72]),
        (225.0, [0.49, 0.75, 0.90]),
    ],
    air_dp: &[(75.0, 9.0), (150.0, 28.0), (225.0, 59.0)],
    water_dp: [0.3, 2.3, 15.2],
};

/// The coil of the heaters Ø160 and Ø200.
pub const COIL_LARGE: Coil = Coil {
    water: [0.010, 0.030, 0.080],
    output: &[
        (100.0, [0.51, 0.68, 0.74]),
        (200.0, [0.66, 1.01, 1.17]),
        (250.0, [0.71, 1.13, 1.34]),
        (400.0, [0.79, 1.39, 1.74]),
        (600.0, [0.84, 1.60, 2.13]),
    ],
    air_dp: &[
        (100.0, 4.0),
        (200.0, 10.0),
        (250.0, 15.0),
        (400.0, 33.0),
        (600.0, 71.0),
    ],
    water_dp: [0.5, 3.9, 24.6],
};

/// A heater one can buy.
#[derive(Debug, PartialEq)]
pub struct Heater {
    /// The maker's article number: what the project keeps.
    pub code: &'static str,
    /// The reference product.
    pub reference: &'static str,
    pub kind: Kind,
    /// The duct it fits, mm.
    pub dn: f64,
    /// Electric: its power, kW, and voltage, V.
    pub kw: f64,
    pub volts: u32,
    /// € without VAT.
    pub price: f64,
    /// Electric: the loss the maker's calculator gave, Pa at m³/h.
    pub dp: Option<(f64, f64)>,
    /// Water: its coil.
    pub coil: Option<&'static Coil>,
}

impl Heater {
    /// What it is, without its maker.
    pub fn generic(&self) -> String {
        let n = |v: f64| format!("{v}").replace('.', ",");
        match self.kind {
            Kind::Water => format!("Teplovodný ohrievač do kruhového potrubia Ø{}", self.dn),
            _ => format!(
                "Elektrický ohrievač do kruhového potrubia Ø{}, {} kW, {} V",
                self.dn,
                n(self.kw),
                self.volts
            ),
        }
    }

    /// The reference product and the source, as the bills give them.
    pub fn source(&self) -> String {
        format!(
            "referenčný výrobok {} (č. {}); {SOURCE}",
            self.reference, self.code
        )
    }

    /// Electric: the least air flow, m³/h (1,5 m/s in its duct).
    pub fn min_flow(&self) -> f64 {
        let r = self.dn / 2000.0;
        std::f64::consts::PI * r * r * ELECTRIC_MIN_V * 3600.0
    }
}

const fn water(
    code: &'static str,
    reference: &'static str,
    dn: f64,
    price: f64,
    coil: &'static Coil,
) -> Heater {
    Heater {
        code,
        reference,
        kind: Kind::Water,
        dn,
        kw: 0.0,
        volts: 0,
        price,
        dp: None,
        coil: Some(coil),
    }
}

const fn electric(
    code: &'static str,
    reference: &'static str,
    dn: f64,
    kw: f64,
    volts: u32,
    price: f64,
    dp: Option<(f64, f64)>,
) -> Heater {
    Heater {
        code,
        reference,
        kind: Kind::Electric,
        dn,
        kw,
        volts,
        price,
        dp,
        coil: None,
    }
}

/// Every heater, the electric ones of a size by power rising (230 V
/// before 400 V at the same power).
pub const HEATERS: &[Heater] = &[
    water("5456", "Systemair VBC 100-2", 100.0, 372.0, &COIL_SMALL),
    water("5457", "Systemair VBC 125-2", 125.0, 390.0, &COIL_SMALL),
    water("5458", "Systemair VBC 160-2", 160.0, 419.0, &COIL_LARGE),
    water("5459", "Systemair VBC 200-2", 200.0, 456.0, &COIL_LARGE),
    electric(
        "5288",
        "Systemair CB 100-0,4 230V/1",
        100.0,
        0.4,
        230,
        200.0,
        Some((1.0, 100.0)),
    ),
    electric(
        "5376",
        "Systemair CB 100-0,6 230V/1",
        100.0,
        0.6,
        230,
        220.0,
        None,
    ),
    electric(
        "5289",
        "Systemair CB 125-0,6 230V/1",
        125.0,
        0.6,
        230,
        242.0,
        None,
    ),
    electric(
        "5290",
        "Systemair CB 125-1,2 230V/1",
        125.0,
        1.2,
        230,
        282.0,
        Some((4.0, 100.0)),
    ),
    electric(
        "5377",
        "Systemair CB 125-1,8 230V/1",
        125.0,
        1.8,
        230,
        350.0,
        Some((7.0, 100.0)),
    ),
    electric(
        "5291",
        "Systemair CB 160-1,2 230V/1",
        160.0,
        1.2,
        230,
        293.0,
        None,
    ),
    electric(
        "5292",
        "Systemair CB 160-2,1 230V/1",
        160.0,
        2.1,
        230,
        317.0,
        None,
    ),
    electric(
        "5382",
        "Systemair CB 160-2,7 230V/1",
        160.0,
        2.7,
        230,
        372.0,
        None,
    ),
    electric(
        "5383",
        "Systemair CB 160-5,0 400V/2",
        160.0,
        5.0,
        400,
        508.0,
        None,
    ),
    electric(
        "5384",
        "Systemair CB 200-2,1 230V/1",
        200.0,
        2.1,
        230,
        346.0,
        None,
    ),
    electric(
        "5370",
        "Systemair CB 200-3,0 230V/1",
        200.0,
        3.0,
        230,
        403.0,
        None,
    ),
    electric(
        "5294",
        "Systemair CB 200-3,0 400V/2",
        200.0,
        3.0,
        400,
        403.0,
        None,
    ),
    electric(
        "5371",
        "Systemair CB 200-5,0 400V/2",
        200.0,
        5.0,
        400,
        495.0,
        None,
    ),
];

/// The heater kept under `code`.
pub fn by_code(code: &str) -> Option<&'static Heater> {
    HEATERS.iter().find(|h| h.code == code)
}

/// What the supply air needs: the temperature the exchanger leaves it
/// at, °C, and the heat to the supply temperature, W.
pub fn inlet(te: f64, t_extract: f64, efficiency_pct: f64) -> f64 {
    te + efficiency_pct / 100.0 * (t_extract - te)
}

/// The heat that brings `flow` m³/h from `t_in` to `t_out`, W.
pub fn need(flow: f64, t_in: f64, t_out: f64) -> f64 {
    (flow * RHO_CP * (t_out - t_in)).max(0.0)
}

/// What the heater does at the design point.
#[derive(Clone, Debug, PartialEq)]
pub struct Sized {
    pub code: &'static str,
    pub kind: Kind,
    pub dn: f64,
    pub flow: f64,
    /// The air into and the air wanted out of it, °C.
    pub t_in: f64,
    pub t_target: f64,
    /// The heat needed, W.
    pub need: f64,
    /// The heat it gives, W (electric: its power), and the air it lets
    /// out, °C (electric: at full power).
    pub power: f64,
    pub t_out: f64,
    /// The air side's loss, Pa (none: the maker gives none).
    pub air_dp: Option<f64>,
    /// Water: its flow, l/s (below the maker's data: their least), the
    /// water in and out, °C, and the water side's loss, kPa.
    pub water_ls: Option<f64>,
    pub t_water: f64,
    pub t_water_out: Option<f64>,
    pub water_dp: Option<f64>,
    /// It covers the need.
    pub ok: bool,
    /// What to watch, in the outputs' words.
    pub notes: Vec<String>,
}

/// `v` to `d` places with a decimal comma.
fn c(v: f64, d: usize) -> String {
    format!("{v:.d$}").replace('.', ",")
}

/// Linear between the two points round `x` (clamped at the ends).
fn lerp(xs: &[f64], ys: &[f64], x: f64) -> f64 {
    let n = xs.len();
    if x <= xs[0] {
        return ys[0];
    }
    if x >= xs[n - 1] {
        return ys[n - 1];
    }
    let i = xs.windows(2).position(|w| x <= w[1]).unwrap_or(n - 2);
    let f = (x - xs[i]) / (xs[i + 1] - xs[i]);
    ys[i] + f * (ys[i + 1] - ys[i])
}

/// On the log-log line through the two points round `x` (the end pair's
/// line beyond them).
fn loglog(pts: &[(f64, f64)], x: f64) -> f64 {
    let i = pts
        .windows(2)
        .position(|w| x <= w[1].0)
        .unwrap_or(pts.len() - 2);
    let (a, b) = (pts[i], pts[i + 1]);
    let k = (b.1 / a.1).ln() / (b.0 / a.0).ln();
    a.1 * (x / a.0).powf(k)
}

impl Coil {
    /// The output, kW, at the calculator's temperatures, for `air` m³/h
    /// and `water` l/s: in the air flow linearly (below the data at the
    /// first point's efficiency, above them its last output: both on the
    /// safe side), in the water flow along its logarithm (clamped).
    fn output_at(&self, air: f64, water: f64) -> f64 {
        let lw: Vec<f64> = self.water.iter().map(|w| w.ln()).collect();
        let at = |row: &[f64; 3]| lerp(&lw, row, water.ln());
        let first = self.output[0];
        if air < first.0 {
            return at(&first.1) * air / first.0;
        }
        let xs: Vec<f64> = self.output.iter().map(|r| r.0).collect();
        let ys: Vec<f64> = self.output.iter().map(|r| at(&r.1)).collect();
        lerp(&xs, &ys, air)
    }

    /// The output, W, from `t_in` air and `t_water` water.
    pub fn output(&self, air: f64, water: f64, t_in: f64, t_water: f64) -> f64 {
        self.output_at(air, water) * 1000.0 * (t_water - t_in).max(0.0) / (COIL_WATER - COIL_AIR)
    }

    pub fn air_loss(&self, air: f64) -> f64 {
        loglog(self.air_dp, air)
    }

    pub fn water_loss(&self, water: f64) -> f64 {
        let pts: Vec<(f64, f64)> = self.water.iter().copied().zip(self.water_dp).collect();
        loglog(&pts, water)
    }
}

/// The heater of `kind` for the spigot `dn`, `flow` m³/h from `t_in` to
/// `t_target` (water: from `t_water`); none of that kind for `dn`.
pub fn size(
    kind: Kind,
    dn: f64,
    flow: f64,
    t_in: f64,
    t_target: f64,
    t_water: f64,
) -> Option<Sized> {
    let need = need(flow, t_in, t_target);
    let fits: Vec<&Heater> = HEATERS
        .iter()
        .filter(|h| h.kind == kind && (h.dn - dn).abs() < 1.0)
        .collect();
    let base = |h: &'static Heater| Sized {
        code: h.code,
        kind,
        dn: h.dn,
        flow,
        t_in,
        t_target,
        need,
        power: 0.0,
        t_out: t_in,
        air_dp: None,
        water_ls: None,
        t_water,
        t_water_out: None,
        water_dp: None,
        ok: false,
        notes: vec![],
    };
    let mut sized = match kind {
        Kind::None => None,
        Kind::Water => {
            let h = *fits.first()?;
            let coil = h.coil?;
            let mut s = base(h);
            let (lo, hi) = (coil.water[0], coil.water[2]);
            let q = |w: f64| coil.output(flow, w, t_in, t_water);
            let first = coil.output[0].0;
            let last = coil.output[coil.output.len() - 1].0;
            if flow < first || flow > last {
                s.notes.push(format!(
                    "Prietok vzduchu {flow:.0} m³/h je mimo údajov výrobcu ohrievača ({first:.0}–{last:.0} m³/h): výkon odhadnutý na bezpečnú stranu."
                ));
            }
            let w = if q(lo) >= need {
                s.notes.push(format!(
                    "Potrebný výkon pokryje už najmenší prietok vody z údajov výrobcu ({} l/s); regulačný ventil ho priškrtí.",
                    c(lo, 3)
                ));
                lo
            } else if q(hi) < need {
                hi
            } else {
                // the output rises with the water flow: halve on its logarithm
                let (mut a, mut b) = (lo.ln(), hi.ln());
                for _ in 0..60 {
                    let m = 0.5 * (a + b);
                    if q(m.exp()) < need {
                        a = m;
                    } else {
                        b = m;
                    }
                }
                b.exp()
            };
            // the valve throttles what the least flow gives over the need
            let power = if w == lo { q(w).min(need) } else { q(w) };
            s.power = power;
            s.t_out = t_in + power / (flow * RHO_CP).max(1e-9);
            s.ok = q(w) + 0.5 >= need;
            s.air_dp = Some(coil.air_loss(flow));
            s.water_ls = Some(w);
            s.t_water_out = Some(t_water - power / 1000.0 / (w * CW));
            s.water_dp = Some(coil.water_loss(w));
            if !s.ok {
                s.notes.push(format!(
                    "Teplovodný ohrievač ani pri najväčšom prietoku vody z údajov výrobcu ({} l/s) nedá potrebných {need:.0} W (dá {power:.0} W, vzduch za ním {} °C): voda {} °C je na to málo teplá, zvoliť vyššiu teplotu vody alebo elektrický ohrievač.",
                    c(hi, 2), c(s.t_out, 1), c(t_water, 0)
                ));
            }
            Some(s)
        }
        Kind::Electric => {
            let h = fits
                .iter()
                .copied()
                .find(|h| h.kw * 1000.0 >= need)
                .or_else(|| fits.last().copied())?;
            let mut s = base(h);
            s.power = h.kw * 1000.0;
            s.t_out = t_in + s.power / (flow * RHO_CP).max(1e-9);
            s.ok = s.power >= need;
            s.air_dp = h.dp.map(|(p, q0)| p * (flow / q0).powi(2));
            if !s.ok {
                s.notes.push(format!(
                    "Najväčší elektrický ohrievač Ø{:.0} má {} kW, potrebné je {need:.0} W: zvoliť jednotku s väčším hrdlom alebo dva ohrievače za sebou.",
                    h.dn, c(h.kw, 1)
                ));
            }
            let min = h.min_flow();
            if flow < min {
                s.notes.push(format!(
                    "Elektrický ohrievač potrebuje aspoň {} m/s v potrubí, t. j. {min:.0} m³/h; jednotka dáva {flow:.0} m³/h: NEVYHOVUJE (prehriatie), zvoliť teplovodný ohrievač.",
                    c(ELECTRIC_MIN_V, 1)
                ));
            }
            if s.t_out > ELECTRIC_MAX_OUT {
                s.notes.push(format!(
                    "Pri plnom výkone by vzduch za ohrievačom mal {:.0} °C, výrobca dovoľuje najviac {ELECTRIC_MAX_OUT:.0} °C: výkon riadiť regulátorom podľa teploty privádzaného vzduchu.",
                    s.t_out
                ));
            }
            if s.air_dp.is_none() {
                s.notes.push(
                    "Tlakovú stratu tohto elektrického ohrievača výrobca neudáva v podkladoch programu; v strate prívodu nie je.".into(),
                );
            }
            Some(s)
        }
    };
    if let Some(s) = &mut sized {
        if need <= 0.0 {
            s.notes.insert(
                0,
                format!(
                    "Vzduch za rekuperáciou má {} °C, privádzaný má mať {} °C: ohrievač pri návrhovej vonkajšej teplote netreba.",
                    c(t_in, 1),
                    c(t_target, 1)
                ),
            );
        }
    }
    sized
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_coil_gives_the_makers_outputs_at_its_points() {
        // 150 m³/h, 0,03 l/s at 10/40 °C: 0,62 kW
        let p = COIL_SMALL.output(150.0, 0.03, 10.0, 40.0);
        assert!((p - 620.0).abs() < 1.0, "{p}");
        // between the water flows: the maker's run at 0,016 l/s gave 0,51 kW
        let p = COIL_SMALL.output(150.0, 0.016, 10.0, 40.0);
        assert!((p - 510.0).abs() < 10.0, "{p}");
        // the maker's check at 15 °C air, 35 °C water: 0,33 kW (the
        // proportional rule gives 0,34: 3 % over)
        let p = COIL_SMALL.output(150.0, 0.016, 15.0, 35.0);
        assert!((p - 330.0).abs() < 12.0, "{p}");
        // the losses at the points
        assert!((COIL_LARGE.air_loss(400.0) - 33.0).abs() < 1e-9);
        assert!((COIL_LARGE.water_loss(0.03) - 3.9).abs() < 1e-9);
    }

    #[test]
    fn the_water_heater_finds_its_water_flow() {
        // 150 m³/h from 15 to 20 °C: 252 W, water 35 °C
        let s = size(Kind::Water, 125.0, 150.0, 15.0, 20.0, 35.0).unwrap();
        assert!(s.ok);
        assert!((s.power - s.need).abs() < 2.0, "{s:?}");
        assert!((s.t_out - 20.0).abs() < 0.05);
        let w = s.water_ls.unwrap();
        assert!((0.01..0.03).contains(&w), "{w}");
        assert!(s.t_water_out.unwrap() < 35.0);
        assert_eq!(s.air_dp.map(|p| p.round()), Some(28.0));
        // from 5 °C to 22 °C with 35 °C water the coil falls short
        let s = size(Kind::Water, 125.0, 150.0, 5.0, 35.0, 35.0).unwrap();
        assert!(!s.ok && !s.notes.is_empty());
    }

    #[test]
    fn the_electric_heater_is_the_least_power_that_does() {
        // 150 m³/h from 14 to 20 °C: 303 W → Ø125 0,6 kW
        let s = size(Kind::Electric, 125.0, 150.0, 14.0, 20.0, 0.0).unwrap();
        assert_eq!(s.code, "5289");
        assert!(s.ok);
        // 1,2 kW at 100 m³/h loses 4 Pa: at 150 m³/h 9 Pa
        let s = size(Kind::Electric, 125.0, 150.0, 5.0, 20.0, 0.0).unwrap();
        assert_eq!(s.code, "5290");
        assert_eq!(s.air_dp.map(|p| p.round()), Some(9.0));
        // the least flow: Ø125 needs 66 m³/h
        let s = size(Kind::Electric, 125.0, 50.0, 14.0, 20.0, 0.0).unwrap();
        assert!(s.notes.iter().any(|n| n.contains("NEVYHOVUJE")));
        assert!((by_code("5290").unwrap().min_flow() - 66.3).abs() < 0.1);
        // the names carry no maker
        assert!(HEATERS.iter().all(|h| !h.generic().contains("Systemair")));
    }
}
