//! Sizing an air-to-water heat pump after STN EN 15450 (May 2008, = EN
//! 15450:2007) and STN EN 12831-1: a heat pump's output falls with the
//! outside temperature, so its curve is set against the building's need
//! as the outside temperature goes. The need is equation (1) of 4.2,
//! Φ = f_HL · Φ_HL + f_DHW · Φ_DHW, with f_HL by the building's mass
//! (table 4, a private parameter table) and Φ_DHW the output that heats
//! the hot water cylinder in the hours it may (4.4.3, equations 2, 3 and
//! 6). Where the curve and the need cross is the bivalence point; below
//! it the electric heater makes up the rest. A boiler is sized straight
//! on the design heat load: its output does not depend on the weather.
//!
//! The hours a day the supply is blocked raise the heating part by
//! 24 / (24 − h) (VDI 4645, PilonDesigner): STN EN 15450 4.1.3 only says
//! to take the interruption into account. They do not raise the hot
//! water part, whose own heating hours already stand for when there is
//! power (4.4.3.4: t_Energy,hp).

use creabim_core::catalogue::heat::{backup_of, curve_of, has_curve_of, HeatKind};
use creabim_core::fireparams::{number, ParamTable};

/// Heating stops at this outside temperature, °C.
pub const T_HEAT_LIMIT: f64 = 15.0;
/// The heat pump runs down to this outside temperature, °C (Panasonic
/// Aquarea J: −20 to +35 °C), for a curve of a single point; a curve of
/// more starts where the unit's range does.
pub const T_HP_MIN: f64 = -20.0;
/// Hot water a person a day at 60 °C, l, where no national value is
/// given (STN EN 15450 4.4.1: 1,45 kWh = 25 l at 60 °C).
pub const L_PER_PERSON_60: f64 = 25.0;
/// Water's heat, kWh per litre and kelvin (STN EN 15450 eq. 3 and 5).
const KWH_PER_L_K: f64 = 0.00116;

/// STN EN 15450 table 4, f_HL by the building's mass: the private
/// parameter table (`mass`: light, medium, heavy; `f_hl`).
pub const HP_DESIGN_FACTORS: &str = "hp_design_factors";
/// STN EN 15450 table 5, the highest heat loss of a hot water cylinder,
/// kWh/24 h by its nominal volume: the private parameter table
/// (`volume`, `loss`).
pub const DHW_CYLINDER_LOSS: &str = "dhw_cylinder_loss";

/// The building's mass, for f_HL (STN EN 15450 table 4).
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Mass {
    /// Suspended ceilings, raised floors, light walls; C_th ≤ 20 Wh/m³K.
    Light,
    /// Concrete floors and ceilings, light walls; 20 < C_th < 40 Wh/m³K.
    Medium,
    /// Concrete floors and ceilings with brick or concrete walls;
    /// C_th ≥ 40 Wh/m³K.
    Heavy,
}

impl Mass {
    pub const ALL: [Mass; 3] = [Mass::Light, Mass::Medium, Mass::Heavy];

    pub fn key(self) -> &'static str {
        match self {
            Mass::Light => "light",
            Mass::Medium => "medium",
            Mass::Heavy => "heavy",
        }
    }
}

/// f_HL of `mass` from the private table 4; none without it.
pub fn f_hl_of(tables: &[ParamTable], mass: Mass) -> Option<f64> {
    let t = tables.iter().find(|t| t.id == HP_DESIGN_FACTORS)?;
    let (m, f) = (t.column("mass")?, t.column("f_hl")?);
    t.rows
        .iter()
        .find(|r| r.get(m).is_some_and(|x| x.trim() == mass.key()))
        .and_then(|r| number(r.get(f)?))
}

/// A cylinder's highest heat loss, kWh/24 h, from the private table 5:
/// the row of the nearest nominal volume at or over `litres` (the
/// largest over the table); none without it.
pub fn cylinder_loss_of(tables: &[ParamTable], litres: f64) -> Option<f64> {
    let t = tables.iter().find(|t| t.id == DHW_CYLINDER_LOSS)?;
    let (v, l) = (t.column("volume")?, t.column("loss")?);
    let mut rows: Vec<(f64, f64)> = t
        .rows
        .iter()
        .filter_map(|r| Some((number(r.get(v)?)?, number(r.get(l)?)?)))
        .collect();
    rows.sort_by(|a, b| a.0.total_cmp(&b.0));
    rows.iter()
        .find(|r| r.0 >= litres - 1e-9)
        .or(rows.last())
        .map(|r| r.1)
}

/// What the heat pump is sized for; kept in the project with the heat
/// source window's results (a field missing in what was kept takes its
/// default).
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct HpInput {
    /// Design heat load Φ_HL, kW (STN EN 12831-1).
    pub heat_load: f64,
    /// Design outside temperature θe, °C.
    pub te: f64,
    /// Flow temperature, °C: underfloor 35, low-temperature radiators
    /// 45, radiators 55.
    pub t_flow: f64,
    /// The building's mass picked; none until it is.
    pub mass: Option<Mass>,
    /// f_HL (STN EN 15450 table 4), from `mass`; 1 until it is known.
    pub f_hl: f64,
    /// People, for hot water.
    pub persons: f64,
    /// The hot water cylinder's volume V_S, l: the indoor unit's own
    /// tank, or the one asked for; none takes the volume needed.
    pub cyl_l: Option<f64>,
    /// The cylinder's set temperature θ_set, °C.
    pub t_set: f64,
    /// Cold water θ_cw, °C (STN EN 15450 E.1: 10 °C).
    pub t_cw: f64,
    /// Hours a day the heat pump heats the cylinder, t_Energy,hp.
    pub heat_h: f64,
    /// Semi-storage (STN EN 15450 4.4.3, solution 2) instead of storage
    /// (solution 1).
    pub semi: bool,
    /// Semi-storage: the critical period's hot water energy Q_DP, kWh at
    /// 60 °C, and its length t_DP, h (annex E).
    pub q_dp: f64,
    pub t_dp: f64,
    /// A second reference period (annex E gives two a profile; the more
    /// demanding one counts, 4.4.3.1); none at t_DP 0.
    pub q_dp2: f64,
    pub t_dp2: f64,
    /// The annex E profile the periods were taken from (2, 3 or 4 for
    /// table E.2 to E.4); 0 when typed.
    pub profile: u8,
    /// The cylinder's heat loss Q_l,s, kWh/24 h.
    pub loss_kwh: f64,
    /// Hours a day the supply is blocked.
    pub block_h: f64,
    /// The bivalence point aimed at, °C.
    pub t_biv: f64,
}

impl Default for HpInput {
    fn default() -> Self {
        Self {
            heat_load: 8.0,
            te: -13.0,
            t_flow: 35.0,
            mass: None,
            f_hl: 1.0,
            persons: 4.0,
            cyl_l: None,
            t_set: 50.0,
            t_cw: 10.0,
            heat_h: 8.0,
            semi: false,
            q_dp: 0.0,
            t_dp: 1.0,
            q_dp2: 0.0,
            t_dp2: 0.0,
            profile: 0,
            loss_kwh: 0.0,
            block_h: 2.0,
            t_biv: -7.0,
        }
    }
}

/// STN EN 15450 annex E, tables E.2 to E.4: the private table of the
/// draw-off profiles' reference periods for semi-storage (`profile`,
/// `name`, `daily_l`, `q1`, `t1`, `q2`, `t2`).
pub const DHW_PROFILES: &str = "dhw_profiles";

/// An annex E profile: its table number, name, day's water at 60 °C, l,
/// and its two reference periods (Q_DP kWh, t_DP h).
#[derive(Clone, Debug, PartialEq)]
pub struct DhwProfile {
    pub table: u8,
    pub name: String,
    pub daily_l: f64,
    pub periods: [(f64, f64); 2],
}

/// The profiles from the private table; none without it.
pub fn dhw_profiles(tables: &[ParamTable]) -> Vec<DhwProfile> {
    let Some(t) = tables.iter().find(|t| t.id == DHW_PROFILES) else {
        return vec![];
    };
    let col = |n: &str| t.column(n);
    let (Some(p), Some(n), Some(d), Some(q1), Some(t1), Some(q2), Some(t2)) = (
        col("profile"),
        col("name"),
        col("daily_l"),
        col("q1"),
        col("t1"),
        col("q2"),
        col("t2"),
    ) else {
        return vec![];
    };
    let f = |r: &Vec<String>, c: usize| r.get(c).and_then(|x| number(x));
    t.rows
        .iter()
        .filter_map(|r| {
            Some(DhwProfile {
                table: r
                    .get(p)?
                    .trim()
                    .trim_start_matches(['E', 'e'])
                    .parse()
                    .ok()?,
                name: r.get(n)?.trim().to_string(),
                daily_l: f(r, d)?,
                periods: [(f(r, q1)?, f(r, t1)?), (f(r, q2)?, f(r, t2)?)],
            })
        })
        .collect()
}

/// Takes `p`'s periods into `i`.
pub fn take_profile(i: &mut HpInput, p: &DhwProfile) {
    i.profile = p.table;
    (i.q_dp, i.t_dp) = p.periods[0];
    (i.q_dp2, i.t_dp2) = p.periods[1];
}

/// The semi-storage periods set: (Q_DP, t_DP) with t_DP over 0.
fn periods(i: &HpInput) -> impl Iterator<Item = (f64, f64)> {
    [(i.q_dp, i.t_dp), (i.q_dp2, i.t_dp2)]
        .into_iter()
        .filter(|p| p.1 > 0.0)
}

/// The cylinder's loss over `hours`, kWh.
fn loss_in(i: &HpInput, hours: f64) -> f64 {
    i.loss_kwh * hours.clamp(0.0, 24.0) / 24.0
}

/// The cylinder's loss over the period it is reckoned for, kWh: the day
/// for storage, the longest t_DP for semi-storage.
fn loss_over(i: &HpInput) -> f64 {
    if i.semi {
        loss_in(i, periods(i).map(|p| p.1).fold(0.0, f64::max))
    } else {
        i.loss_kwh
    }
}

/// The cylinder volume the hot water asks, l (STN EN 15450 4.4.3.2:
/// storage twice the day's need, 2 × 25 l at 60 °C a person,
/// semi-storage the day's need once; the cylinder's loss as added volume,
/// then eq. 2 to θ_set).
pub fn cylinder_needed(i: &HpInput) -> f64 {
    let d60 = 60.0 - i.t_cw;
    let dset = i.t_set - i.t_cw;
    if d60 <= 0.0 || dset <= 0.0 {
        return 0.0;
    }
    let days = if i.semi { 1.0 } else { 2.0 };
    let v60 = days * L_PER_PERSON_60 * i.persons + loss_over(i) / (KWH_PER_L_K * d60);
    v60 * d60 / dset
}

/// The cylinder's volume taken, l.
pub fn cylinder(i: &HpInput) -> f64 {
    i.cyl_l.unwrap_or_else(|| cylinder_needed(i))
}

/// The energy the cylinder holds with a loss `loss` added, kWh (eq. 3,
/// the loss as in example E.2).
fn stored_with(i: &HpInput, loss: f64) -> f64 {
    KWH_PER_L_K * (i.t_set - i.t_cw).max(0.0) * cylinder(i) + loss
}

/// The energy the cylinder holds, Q_S, kWh (eq. 3, with the loss added
/// as in example E.2).
pub fn stored_kwh(i: &HpInput) -> f64 {
    stored_with(i, loss_over(i))
}

fn eff(i: &HpInput, q_s: f64) -> f64 {
    let dset = i.t_set - i.t_cw;
    if dset <= 0.0 {
        return 0.0;
    }
    q_s * (i.t_set - 40.0).max(0.0) / dset
}

/// Of it what can be drawn above 40 °C, Q_s,eff, kWh (eq. 4).
pub fn stored_eff_kwh(i: &HpInput) -> f64 {
    eff(i, stored_kwh(i))
}

/// The output that heats the hot water, Φ_DHW, kW: storage heats the
/// cylinder in its hours (eq. 6), semi-storage covers each reference
/// period beyond what the cylinder holds over 40 °C, with its loss over
/// it (eq. 9), the more demanding period counting (4.4.3.1).
pub fn dhw_kw(i: &HpInput) -> f64 {
    if i.persons <= 0.0 {
        return 0.0;
    }
    if i.semi {
        periods(i)
            .map(|(q, t)| {
                let loss = loss_in(i, t);
                ((q - eff(i, stored_with(i, loss))).max(0.0) + loss) / t
            })
            .fold(0.0, f64::max)
    } else if i.heat_h <= 0.0 {
        0.0
    } else {
        stored_kwh(i) / i.heat_h
    }
}

/// The output needed at outside temperature `t`, kW: heating falling in
/// a line to the heating limit, by f_HL, over the hours the supply is
/// on, plus hot water.
pub fn need(i: &HpInput, t: f64) -> f64 {
    let heat = if t >= T_HEAT_LIMIT {
        0.0
    } else {
        i.heat_load * (T_HEAT_LIMIT - t) / (T_HEAT_LIMIT - i.te)
    };
    i.f_hl * heat * (24.0 / (24.0 - i.block_h.clamp(0.0, 8.0))) + dhw_kw(i)
}

/// The heat pump's output at outside temperature `t`, kW: between the
/// curve's points in a line, beyond them along the end ones, constant
/// over the last.
pub fn capacity(pts: &[(f64, f64)], t: f64) -> f64 {
    if pts.is_empty() || t < T_HP_MIN.min(pts[0].0) - 1e-9 {
        return 0.0;
    }
    if pts.len() > 1 && t < pts[0].0 - 1e-9 {
        return 0.0;
    }
    let last = pts[pts.len() - 1];
    if pts.len() == 1 || t >= last.0 {
        return last.1;
    }
    let mut i = 0;
    while i < pts.len() - 2 && t > pts[i + 1].0 {
        i += 1;
    }
    let (a, b) = (pts[i], pts[i + 1]);
    (a.1 + (b.1 - a.1) * (t - a.0) / (b.0 - a.0)).max(0.0)
}

/// How a heat pump fares against the need.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HpResult {
    /// Its output at θe, kW.
    pub q_te: f64,
    /// The need at θe with hot water and blocking, kW.
    pub need_te: f64,
    /// The bivalence point, °C; none when it covers the need down to
    /// θe on its own.
    pub t_biv: Option<f64>,
    /// The electric heating needed at θe, kW.
    pub backup: f64,
}

pub fn size(i: &HpInput, pts: &[(f64, f64)]) -> HpResult {
    let (q_te, need_te) = (capacity(pts, i.te), need(i, i.te));
    let mut t_biv = None;
    if q_te < need_te {
        let (mut lo, mut hi) = (i.te, T_HEAT_LIMIT);
        if capacity(pts, hi) < need(i, hi) {
            t_biv = Some(hi);
        } else {
            for _ in 0..40 {
                let m = (lo + hi) / 2.0;
                if capacity(pts, m) >= need(i, m) {
                    hi = m;
                } else {
                    lo = m;
                }
            }
            t_biv = Some((hi * 10.0).round() / 10.0);
        }
    }
    HpResult {
        q_te,
        need_te,
        t_biv,
        backup: (need_te - q_te).max(0.0),
    }
}

/// The size to take from `kind`'s range: the smallest whose bivalence
/// point is at or under the one aimed at and whose electric heater (where
/// the catalogue gives it) covers the rest at θe; the largest when none
/// does. Only kits whose catalogue curve down to A-7 is known are taken.
pub fn recommend_of(kind: HeatKind, i: &HpInput) -> u32 {
    let sizes: Vec<u32> = kind
        .sizes()
        .iter()
        .copied()
        .filter(|s| has_curve_of(kind, *s))
        .collect();
    for s in &sizes {
        let r = size(i, &curve_of(kind, *s, i.t_flow));
        if r.t_biv.is_none_or(|t| t <= i.t_biv)
            && backup_of(kind, *s).is_none_or(|b| r.backup <= b + 1e-9)
        {
            return *s;
        }
    }
    sizes[sizes.len() - 1]
}

/// [`recommend_of`] the Panasonic kits.
pub fn recommend(i: &HpInput) -> u32 {
    recommend_of(HeatKind::HpOutdoor, i)
}

#[cfg(test)]
mod tests {

    #[test]
    fn the_input_kept_in_a_project_reads_back_and_missing_fields_take_defaults() {
        let i = HpInput {
            mass: Some(Mass::Heavy),
            f_hl: 0.9,
            loss_kwh: 3.1,
            ..HpInput::default()
        };
        let text = serde_json::to_string(&i).unwrap();
        assert_eq!(serde_json::from_str::<HpInput>(&text).unwrap(), i);
        let part: HpInput = serde_json::from_str(r#"{"persons": 6.0}"#).unwrap();
        assert_eq!(part.persons, 6.0);
        assert_eq!(part.t_set, HpInput::default().t_set);
    }
    use super::*;
    use creabim_core::catalogue::heat::{backup_kw, hp_curve};

    /// STN EN 15450 annex E.2, storage: 3 people, 50 °C, loss 2,2 kWh/d:
    /// 235 l asked, the 250 l cylinder holds 13,8 kWh, over 8 h > 1,7 kW.
    #[test]
    fn hot_water_is_the_cylinder_over_its_hours_as_example_e2() {
        let mut i = HpInput {
            persons: 3.0,
            t_set: 50.0,
            t_cw: 10.0,
            loss_kwh: 2.2,
            heat_h: 8.0,
            ..HpInput::default()
        };
        assert!(
            (cylinder_needed(&i) - 234.9).abs() < 0.1,
            "{}",
            cylinder_needed(&i)
        );
        i.cyl_l = Some(250.0);
        assert!((dhw_kw(&i) * 8.0 - 13.8).abs() < 1e-9);
        assert!((dhw_kw(&i) - 1.725).abs() < 1e-9);
    }

    /// STN EN 15450 annex E.2, semi-storage: 3 people, 50 °C, Q_DP
    /// 4,445 kWh in 1 h, loss 0,3 kWh in that hour, 120 l: Q_S 5,9 kWh,
    /// Q_s,eff 1,5 kWh, (4,445 − 1,5) + 0,3 = 3,25 kW (the norm rounds
    /// Q_S and Q_s,eff first).
    #[test]
    fn semi_storage_covers_the_critical_period_as_example_e2() {
        let mut i = HpInput {
            persons: 3.0,
            semi: true,
            q_dp: 4.445,
            t_dp: 1.0,
            loss_kwh: 0.3 * 24.0,
            ..HpInput::default()
        };
        // 75 l + the hour's loss as volume, to 50 °C: about 100 l
        assert!((cylinder_needed(&i) - (75.0 + 0.3 / (0.00116 * 50.0)) * 1.25).abs() < 1e-9);
        i.cyl_l = Some(120.0);
        assert!((stored_kwh(&i) - 5.868).abs() < 1e-9);
        assert!((stored_eff_kwh(&i) - 1.467).abs() < 1e-9);
        assert!((dhw_kw(&i) - 3.25).abs() < 0.05, "{}", dhw_kw(&i));
        // table E.4's other period, 11,445 kWh over 13:55, asks less
        i.q_dp2 = 11.445;
        i.t_dp2 = 13.0 + 55.0 / 60.0;
        assert!((dhw_kw(&i) - 3.25).abs() < 0.05, "{}", dhw_kw(&i));
    }

    #[test]
    fn the_profiles_come_from_the_private_table() {
        let t = creabim_core::fireparams::parse(
            "#table dhw_profiles\n#norm STN EN 15450\n#edition 2008\n#columns profile\tname\tdaily_l\tq1\tt1\tq2\tt2\n\
             E4\ttrojčlenná rodina\t199,8\t11,445\t13,9167\t4,445\t1\n",
        );
        let p = dhw_profiles(&t);
        assert_eq!(p.len(), 1);
        assert_eq!((p[0].table, p[0].periods[1]), (4, (4.445, 1.0)));
        let mut i = HpInput::default();
        take_profile(&mut i, &p[0]);
        assert_eq!((i.profile, i.q_dp, i.t_dp2), (4, 11.445, 1.0));
    }

    #[test]
    fn the_need_takes_f_hl_blocking_and_hot_water() {
        let i = HpInput {
            f_hl: 0.9,
            cyl_l: Some(200.0),
            ..HpInput::default()
        };
        let w = 0.00116 * 40.0 * 200.0 / 8.0;
        assert!((dhw_kw(&i) - w).abs() < 1e-12);
        // 0,9 × 8 kW over 22 of 24 hours, hot water not blocked
        assert!((need(&i, -13.0) - (0.9 * 8.0 * 24.0 / 22.0 + w)).abs() < 1e-12);
        assert!((need(&i, 15.0) - w).abs() < 1e-12);
        assert!((need(&i, 1.0) - (0.9 * 4.0 * 24.0 / 22.0 + w)).abs() < 1e-12);
    }

    #[test]
    fn the_factors_come_from_the_private_tables() {
        let t = creabim_core::fireparams::parse(
            "#table hp_design_factors\n#norm STN EN 15450\n#edition 2008\n#columns mass\tf_hl\nlight\t1,00\nmedium\t0,95\nheavy\t0,90\n\
             #table dhw_cylinder_loss\n#norm STN EN 15450\n#edition 2008\n#columns volume\tloss\n200\t2,1\n300\t2,6\n",
        );
        assert_eq!(f_hl_of(&t, Mass::Heavy), Some(0.9));
        assert_eq!(f_hl_of(&[], Mass::Heavy), None);
        assert_eq!(cylinder_loss_of(&t, 190.0), Some(2.1));
        assert_eq!(cylinder_loss_of(&t, 240.0), Some(2.6));
        assert_eq!(cylinder_loss_of(&t, 900.0), Some(2.6));
    }

    #[test]
    fn the_curve_is_read_between_and_beyond_its_points() {
        // KIT-WC09J3E5 W35: A-7 6,12, A2 7,00, A7 9,00 kW
        let pts = hp_curve(9, 35.0);
        assert_eq!(capacity(&pts, 7.0), 9.0);
        assert_eq!(capacity(&pts, 20.0), 9.0);
        assert!((capacity(&pts, -2.5) - (6.12 + 0.88 * 0.5)).abs() < 1e-12);
        // under A-7 held, under −20 °C off
        assert!((capacity(&pts, -15.0) - 6.12).abs() < 1e-12);
        assert_eq!(capacity(&pts, -21.0), 0.0);
    }

    #[test]
    fn the_smallest_with_its_bivalence_point_low_enough_is_taken() {
        let i = HpInput {
            heat_load: 5.0,
            ..HpInput::default()
        };
        let s = recommend(&i);
        let r = size(&i, &hp_curve(s, i.t_flow));
        assert!(r.t_biv.is_none_or(|t| t <= -7.0), "{r:?}");
        assert!(r.backup <= backup_kw(s));
        // the one under it crosses the need above −7 °C
        let sizes = HeatKind::HpOutdoor.sizes();
        let k = sizes.iter().position(|x| *x == s).unwrap();
        assert!(k > 0);
        let under = size(&i, &hp_curve(sizes[k - 1], i.t_flow));
        assert!(under.t_biv.unwrap() > -7.0, "{under:?}");
        if let Some(t) = r.t_biv {
            let pts = hp_curve(s, i.t_flow);
            assert!((capacity(&pts, t) - need(&i, t)).abs() < 0.05);
        }
        // 5 kW over 22 h + 250 l at 50 °C heated in 8 h (1,45 kW): the
        // 7 kW kit crosses above −7 °C, the 9 kW one does not
        assert_eq!(s, 9);
    }

    #[test]
    fn midea_is_sized_on_its_table_down_to_minus_25() {
        // Midea M thermal Arctic 8 kW, Maximum, LWT 35: −10 °C 7,08 kW,
        // −7 °C 7,27 kW (Engineering Data Book p. 37)
        let pts = curve_of(HeatKind::HpOutdoorMidea, 8, 35.0);
        assert!((capacity(&pts, -10.0) - 7.08).abs() < 1e-12);
        assert!((capacity(&pts, -8.5) - (7.08 + 0.19 * 0.5)).abs() < 1e-12);
        assert!(capacity(&pts, -24.0) > 0.0);
        assert_eq!(capacity(&pts, -26.0), 0.0);
        let i = HpInput {
            heat_load: 6.665,
            te: -11.0,
            ..HpInput::default()
        };
        let s = recommend_of(HeatKind::HpOutdoorMidea, &i);
        let r = size(&i, &curve_of(HeatKind::HpOutdoorMidea, s, 35.0));
        assert!(r.t_biv.is_none_or(|t| t <= -7.0), "{s} {r:?}");
    }

    #[test]
    fn a_big_house_gets_the_largest_with_a_known_curve() {
        let i = HpInput {
            heat_load: 40.0,
            ..HpInput::default()
        };
        assert_eq!(recommend(&i), 9);
    }
}
