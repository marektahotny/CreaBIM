//! Insulation of ventilation ducts against condensation on their
//! outside (George 2026-12-15): a duct carrying outdoor air (VZC) or the
//! air blown out of the unit to outdoors (VZE) is cold in winter; where it
//! runs through a room, its insulation's surface has to stay at or above
//! the dew point of the room's air. The ducts carrying the warm supply
//! and extract air (VZP, VZO) lose heat where they run outside the heated
//! rooms: that is reckoned too.
//!
//! The method of the web calculation aids (tzb-info.cz "Výpočet tloušťky
//! izolace potrubí proti kondenzaci vodních par", Ing. Z. Reinberk; the
//! duct maker's "Izolace potrubí" of the REMAK aid) and of STN EN ISO
//! 12241 (4.4, 4.5): the least thickness at which the surface is as warm
//! as the dew point. The heat flows through the insulation (a round duct:
//! a cylinder, ln(De/Di)/(2πλ); a rectangular one: 2s/(λ·(Pi + Pe)),
//! Pe = Pi + 8s, ISO 12241:2008 eq. 14 to 16) and leaves its surface by
//! αe. The duct's own wall and the air inside are not counted: the inner
//! face is taken at the air's temperature, which keeps the outer face the
//! coldest it can be (on the side of safety). λ at the mean of the air's
//! and the surface's temperature, as the maker gives it.
//!
//! αe is the designer's (default 10 W/(m²·K) as both aids and vyhláška MH
//! SR č. 14/2016 Z. z. príloha 2 take it) until STN EN ISO 12241:2023 kap.
//! 4.1 is read: then it follows from the surface's emissivity.
//!
//! The dew point is STN 73 0540-3's (the saturation pressure formulas of
//! the user's table, [`crate::thermcheck::Psat`]); a room's air is at its
//! type's θint and the φi of STN 73 0540-2 čl. 6.1.3.
//! The air of VZC and VZE is taken at the outdoor design temperature θe:
//! the air leaving the unit is never colder than the air coming in.
//!
//! Products (the maker is kept here only; what the program shows names the
//! kind, George 2026-12-15: outputs serve public procurement too):
//! - synthetic rubber (elastomer) duct sheet: K-FLEX ST (DUCT, technical
//!   sheet, kflex.com): λ 0 °C 0,033 and 40 °C 0,037 W/(m·K) for at most
//!   25 mm, 0,036 and 0,040 over; μ ≥ 10 000 (≤ 25 mm), ≥ 7 000; class E;
//!   −40 to +85 °C; sheets 6, 8, 10, 12, 15, 20, 30, 40, 50 mm.
//! - mineral wool with reinforced aluminium foil: ROCKWOOL KLIMAFIX
//!   (technical sheet 12/2024, ROCKWOOL Slovensko): MW-EN
//!   14303-T4-ST(+)50-WS1-MV2, λ10 0,039, λ50 0,050 W/(m·K), A2-s1,d0,
//!   sd ≥ 200 m, at most 50 °C on the foil; rolls 20, 30, 40, 50 mm.
//! - glass wool lamella mat with reinforced aluminium foil: ISOVER ML-3
//!   (technical sheet 1. 10. 2026, isover.cz; the ventilation maker's
//!   catalogue R336030): λD 50 °C 0,044, 100 °C 0,056 W/(m·K) (its 0 °C
//!   value is "not for design"; held at 0,044 below 50 °C), A2-s1,d0;
//!   20, 30, 40, 50, 60, 80, 100 mm. The recuperation design wraps the
//!   outdoor ducts and those over the ceiling under the cold attic in it.

use crate::thermcheck::Psat;
use creabim_core::{ElementId, ElementKind, Model};
use glam::{DVec2, DVec3};
use std::f64::consts::PI;

/// The kinds of duct insulation the program knows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Product {
    #[default]
    Elastomer,
    MineralWoolFoil,
    GlassWoolLamella,
}

impl Product {
    pub const ALL: [Product; 3] = [
        Product::Elastomer,
        Product::MineralWoolFoil,
        Product::GlassWoolLamella,
    ];

    /// What it is, in English: the app translates it.
    pub fn name(self) -> &'static str {
        match self {
            Product::Elastomer => "Synthetic rubber (elastomer), closed cells",
            Product::MineralWoolFoil => "Mineral wool with aluminium foil",
            Product::GlassWoolLamella => "Glass wool lamella mat with aluminium foil",
        }
    }

    /// The thicknesses it is made in, mm.
    pub fn thicknesses(self) -> &'static [f64] {
        match self {
            Product::Elastomer => &[6.0, 8.0, 10.0, 12.0, 15.0, 20.0, 30.0, 40.0, 50.0],
            Product::MineralWoolFoil => &[20.0, 30.0, 40.0, 50.0],
            Product::GlassWoolLamella => &[20.0, 30.0, 40.0, 50.0, 60.0, 80.0, 100.0],
        }
    }

    /// λ at mean temperature `tm` °C, of a layer `s` mm thick, W/(m·K):
    /// straight between the maker's two values.
    pub fn lambda(self, tm: f64, s: f64) -> f64 {
        let ((t0, l0), (t1, l1)) = match self {
            Product::Elastomer if s <= 25.0 => ((0.0, 0.033), (40.0, 0.037)),
            Product::Elastomer => ((0.0, 0.036), (40.0, 0.040)),
            Product::MineralWoolFoil => ((10.0, 0.039), (50.0, 0.050)),
            // its lowest design value is at 50 °C: held below
            Product::GlassWoolLamella => {
                return if tm <= 50.0 {
                    0.044
                } else {
                    0.044 + (0.056 - 0.044) * (tm - 50.0) / 50.0
                };
            }
        };
        l0 + (l1 - l0) * (tm - t0) / (t1 - t0)
    }
}

/// The duct's outside across: round (its outer diameter) or rectangular
/// (its sides), m.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Section {
    Round(f64),
    Rect(f64, f64),
}

/// The heat through `s` mm of `product` per metre of duct, W/m, and its
/// surface's temperature, °C, with the air inside at `ti`, the room at
/// `ta` and `alpha_e` on the surface.
pub fn through(
    section: Section,
    product: Product,
    s: f64,
    ti: f64,
    ta: f64,
    alpha_e: f64,
) -> (f64, f64) {
    let t = s / 1000.0;
    // the resistance per metre at λ, and the surface's perimeter
    let r = |lambda: f64| -> (f64, f64) {
        match section {
            Section::Round(d) => {
                let de = d + 2.0 * t;
                let layer = if t > 0.0 {
                    (de / d).ln() / (2.0 * PI * lambda)
                } else {
                    0.0
                };
                (layer + 1.0 / (alpha_e * PI * de), PI * de)
            }
            Section::Rect(a, b) => {
                let pi = 2.0 * (a + b);
                let pe = pi + 8.0 * t;
                let layer = if t > 0.0 {
                    2.0 * t / (lambda * (pi + pe))
                } else {
                    0.0
                };
                (layer + 1.0 / (alpha_e * pe), pe)
            }
        }
    };
    // λ at the mean temperature: a few rounds settle it
    let mut tse = ta;
    let mut q = 0.0;
    for _ in 0..20 {
        let lambda = product.lambda((ti + tse) / 2.0, s);
        let (rr, pe) = r(lambda);
        q = (ti - ta) / rr;
        tse = ta + q / (alpha_e * pe);
    }
    (q, tse)
}

/// The least thickness, mm (to 0,1 mm), at which the surface stays at or
/// above `dew` °C; None if no thickness up to 200 mm does.
pub fn least(
    section: Section,
    product: Product,
    ti: f64,
    ta: f64,
    dew: f64,
    alpha_e: f64,
) -> Option<f64> {
    let ok = |s: f64| through(section, product, s, ti, ta, alpha_e).1 >= dew - 1e-9;
    if ok(0.0) {
        return Some(0.0);
    }
    if !ok(200.0) {
        return None;
    }
    let (mut lo, mut hi) = (0.0, 200.0);
    while hi - lo > 0.05 {
        let mid = (lo + hi) / 2.0;
        if ok(mid) {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    Some((hi * 10.0).ceil() / 10.0)
}

/// What a duct is checked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Check {
    /// Cold air through a room: no condensation on the surface.
    Condensation,
    /// Warm air outside the heated rooms: the heat it loses.
    HeatLoss,
}

/// One duct checked.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub id: ElementId,
    pub system: String,
    /// "Ø160" or "300×200".
    pub size: String,
    pub length: f64,
    pub check: Check,
    /// The room it runs through ("1.07 Technická miestnosť"), none where
    /// it is outside every room (outdoor air taken).
    pub room: Option<String>,
    /// The air in it and around it, °C, and the room's air's φ, %.
    pub t_air: f64,
    pub t_around: f64,
    pub phi_around: f64,
    pub dew: f64,
    /// The least thickness (condensation), mm; None if none will do.
    pub least_mm: Option<f64>,
    /// The thickness proposed (the product's next) and the one on it, mm.
    pub proposed_mm: Option<f64>,
    pub drawn_mm: f64,
    /// With what is on it: the surface's temperature, °C, and the heat
    /// through, W.
    pub t_surface: f64,
    pub heat_w: f64,
}

impl Row {
    /// What is on it keeps the surface dry.
    pub fn ok(&self) -> bool {
        match self.check {
            Check::Condensation => self.t_surface >= self.dew - 1e-9,
            Check::HeatLoss => true,
        }
    }
}

/// The settings of the check.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Opts {
    pub product: Product,
    /// αe, W/(m²·K).
    pub alpha_e: f64,
    /// The air the unit blows into the supply ducts, °C; None: the rooms'
    /// θint (after-heated to it).
    pub t_supply: Option<f64>,
}

impl Default for Opts {
    fn default() -> Self {
        Opts {
            product: Product::Elastomer,
            alpha_e: 10.0,
            t_supply: None,
        }
    }
}

/// The room a point (plan, height above ±0) stands in: its id, label and
/// θint; None outside every room.
fn room_at(model: &Model, at: DVec3) -> Option<(ElementId, String, f64)> {
    // the storey the height falls in: the highest whose floor is under it,
    // and the point under its top
    let mut levels: Vec<(ElementId, f64, f64)> = model
        .levels()
        .map(|(e, l)| (e.id, l.elevation, l.height))
        .collect();
    levels.sort_by(|a, b| a.1.total_cmp(&b.1));
    let in_storey =
        |level: ElementId| -> Option<(ElementId, String, f64)> { room_on(model, level, at) };
    let found = levels
        .iter()
        .rev()
        .find(|l| l.1 <= at.z + 1e-6)
        .copied()
        .and_then(|(level, floor, height)| {
            let top = levels
                .iter()
                .find(|l| l.1 > floor + 1e-6)
                .map_or(floor + height, |l| l.1);
            (at.z <= top + 1e-6).then(|| in_storey(level)).flatten()
        });
    // a duct laid in the floor's layers, under a storey's ±0: in the room
    // over it
    found.or_else(|| {
        levels
            .iter()
            .find(|l| l.1 > at.z && l.1 - at.z <= FLOOR_LAYERS)
            .and_then(|l| in_storey(l.0))
    })
}

/// How deep a floor's layers reach under its level, m: a duct in them is
/// in the room over it.
const FLOOR_LAYERS: f64 = 0.3;

/// The room of storey `level` over plan point `at`.
fn room_on(model: &Model, level: ElementId, at: DVec3) -> Option<(ElementId, String, f64)> {
    model.iter().find_map(|e| {
        let ElementKind::Room(r) = &e.kind else {
            return None;
        };
        if r.level != level {
            return None;
        }
        let shape = creabim_core::room::shape_of(model, r)?;
        if !creabim_core::polygon::contains(&shape.outline, DVec2::new(at.x, at.y)) {
            return None;
        }
        let t = creabim_core::roomtype::RoomType::of(&r.occupancy, &e.name)
            .needs()
            .temp;
        let label = if r.number.is_empty() {
            e.name.clone()
        } else {
            format!("{} {}", r.number, e.name)
        };
        Some((e.id, label, t))
    })
}

/// A duct laid in the build-up of the top storey's ceiling, under the
/// cold attic (on its vapour barrier, the ceiling's insulation over it):
/// the temperature round its axis from the steady 1-D profile through the
/// build-up, θ = θi − (θi − θe)·(Rsi + R under it)/RT (STN EN ISO 6946
/// resistances, the build-up's own layers and λ), and the room under it.
/// None where the point is in no such build-up, or a layer's λ is unknown.
/// The attic's own resistance is left out (on the safe side).
fn in_ceiling(model: &Model, at: DVec3, te: f64) -> Option<(String, f64)> {
    let top = crate::recuperation::top_storey(model)?;
    model.iter().find_map(|e| {
        let ElementKind::Ceiling(c) = &e.kind else {
            return None;
        };
        if c.level != top {
            return None;
        }
        let asm = match model.get(c.assembly?).map(|x| &x.kind) {
            Some(ElementKind::Assembly(a)) => a,
            _ => return None,
        };
        let base = model.level(c.level)?.elevation + c.height;
        let total: f64 = asm.layers.iter().map(|l| l.thickness).sum();
        let depth = at.z - base;
        if depth <= 0.0 || depth >= total {
            return None;
        }
        if !creabim_core::polygon::contains(&c.outline(model)?, DVec2::new(at.x, at.y)) {
            return None;
        }
        let th = creabim_core::thermal::of_assembly(model, asm, None);
        th.u?;
        // the room under it; over a wall between rooms, the one beside
        let (_, label, ti) = [DVec3::ZERO, DVec3::X, -DVec3::X, DVec3::Y, -DVec3::Y]
            .iter()
            .find_map(|d| room_on(model, c.level, at + *d * 0.3))?;
        // up from its underside (the layers are listed from the top)
        let mut left = depth;
        let mut r = th.rsi;
        for l in th.layers.iter().rev() {
            if left <= 0.0 {
                break;
            }
            let d = left.min(l.thickness);
            if !l.skipped {
                r += d / l.lambda?;
            }
            left -= d;
        }
        let theta = ti - (ti - te) * r / th.r_total;
        Some((format!("v strope nad {label}"), theta))
    })
}

/// Check the ducts of the model: those of VZC and VZE through rooms for
/// condensation, those of VZP and VZO outside the heated rooms for the heat
/// they lose. `te` is the outdoor design temperature, `ti` the air the
/// unit supplies and takes (the rooms' θint), `phi_i` the rooms' φ, %.
pub fn check(model: &Model, psat: &Psat, te: f64, ti: f64, phi_i: f64, o: Opts) -> Vec<Row> {
    let mut out = vec![];
    for e in model.iter() {
        let ElementKind::Pipe(p) = &e.kind else {
            continue;
        };
        let cold = matches!(p.system.as_str(), "VZC" | "VZE");
        let warm = matches!(p.system.as_str(), "VZP" | "VZO");
        if !cold && !warm {
            continue;
        }
        let floor = model.level(p.level).map_or(0.0, |l| l.elevation);
        let (a, b) = (p.start + DVec3::Z * floor, p.end + DVec3::Z * floor);
        let length = a.distance(b);
        if length < 1e-6 {
            continue;
        }
        let section = match p.height_mm {
            Some(h) => Section::Rect(p.nominal_mm / 1000.0, h / 1000.0),
            None => Section::Round(p.outer_mm.max(p.nominal_mm) / 1000.0),
        };
        let size = match p.height_mm {
            Some(h) => format!("{:.0}×{:.0}", p.nominal_mm, h),
            None => format!("Ø{:.0}", p.nominal_mm),
        };
        // along it every half metre: the rooms it passes
        let n = (length / 0.5).ceil().max(1.0) as usize;
        let mut places: Vec<(Option<String>, f64, bool)> = vec![];
        for k in 0..=n {
            let at = a + (b - a) * (k as f64 / n as f64);
            let place = match in_ceiling(model, at, te) {
                Some((label, t)) => (Some(label), t, true),
                None => match room_at(model, at) {
                    Some((_, label, t)) => (Some(label), t, false),
                    None => (None, te, false),
                },
            };
            if !places.contains(&place) {
                places.push(place);
            }
        }
        let drawn = if p.insulation_set || p.insulation_mm > 0.0 {
            p.insulation_mm
        } else {
            0.0
        };
        if cold {
            // the warmest room it passes: its dew point is the highest
            let Some((room, t_around, _)) = places
                .iter()
                .filter(|p| p.0.is_some())
                .max_by(|x, y| {
                    psat.dew_point(x.1, phi_i)
                        .total_cmp(&psat.dew_point(y.1, phi_i))
                })
                .cloned()
            else {
                continue;
            };
            let dew = psat.dew_point(t_around, phi_i);
            let least_mm = least(section, o.product, te, t_around, dew, o.alpha_e);
            let proposed_mm = least_mm.and_then(|m| {
                if m <= 0.0 {
                    Some(0.0)
                } else {
                    o.product.thicknesses().iter().copied().find(|s| *s >= m)
                }
            });
            let (q, tse) = through(section, o.product, drawn, te, t_around, o.alpha_e);
            out.push(Row {
                id: e.id,
                system: p.system.clone(),
                size,
                length,
                check: Check::Condensation,
                room,
                t_air: te,
                t_around,
                phi_around: phi_i,
                dew,
                least_mm,
                proposed_mm,
                drawn_mm: drawn,
                t_surface: tse,
                heat_w: -q * length,
            });
        } else {
            // outside the heated rooms: the coldest place it passes
            let Some((room, t_around, _)) = places
                .iter()
                .filter(|p| p.2 || p.1 < ti - 5.0)
                .min_by(|x, y| x.1.total_cmp(&y.1))
                .cloned()
            else {
                continue;
            };
            let (q, tse) = through(section, o.product, drawn, ti, t_around, o.alpha_e);
            out.push(Row {
                id: e.id,
                system: p.system.clone(),
                size,
                length,
                check: Check::HeatLoss,
                room,
                t_air: ti,
                t_around,
                phi_around: phi_i,
                dew: psat.dew_point(t_around, phi_i),
                least_mm: None,
                proposed_mm: None,
                drawn_mm: drawn,
                t_surface: tse,
                heat_w: q * length,
            });
        }
    }
    // the heat lost: one row a system, size, place and insulation (a
    // radial system's hoses come in many short pieces)
    let mut merged: Vec<Row> = vec![];
    for r in out {
        let same = merged.iter_mut().find(|m| {
            r.check == Check::HeatLoss
                && m.check == Check::HeatLoss
                && m.system == r.system
                && m.size == r.size
                && m.room == r.room
                && (m.drawn_mm - r.drawn_mm).abs() < 1e-9
        });
        match same {
            Some(m) => {
                m.length += r.length;
                m.heat_w += r.heat_w;
            }
            None => merged.push(r),
        }
    }
    let mut out = merged;
    // the condensation first, the worst on top; then the heat, the most
    out.sort_by(|a, b| {
        let key = |r: &Row| match r.check {
            Check::Condensation => (0, -(r.dew - r.t_surface)),
            Check::HeatLoss => (1, -r.heat_w),
        };
        let (ka, kb) = (key(a), key(b));
        ka.0.cmp(&kb.0).then(ka.1.total_cmp(&kb.1))
    });
    out
}

/// The extract air on its way to the unit through unheated space: it
/// cools, and where it cools below its own dew point water condenses in
/// the duct (George 2026-12-15: hoses over the ceiling under the cold
/// attic). One row a terminal.
#[derive(Clone, Debug, PartialEq)]
pub struct Cooling {
    pub terminal: ElementId,
    pub name: String,
    pub flow: f64,
    /// How long its way runs outside the heated rooms, m.
    pub cold_length: f64,
    /// The air at the terminal and where it leaves the cold space, °C,
    /// and its dew point.
    pub t_start: f64,
    pub t_end: f64,
    pub dew: f64,
    /// The thickness on its cold ducts (the least of them), mm, the least
    /// that keeps the air over its dew point and the product's next; None
    /// where none up to 200 mm will.
    pub drawn_mm: f64,
    pub least_mm: Option<f64>,
    pub proposed_mm: Option<f64>,
    /// Its ducts outside the heated rooms.
    pub cold: Vec<ElementId>,
}

impl Cooling {
    pub fn ok(&self) -> bool {
        self.t_end >= self.dew - 1e-9
    }
}

/// Each stretch of tree `t`: its flow, the space round it (None: in a
/// heated room, Some(θ) the unheated space's), its section and the
/// insulation on it, mm.
fn stretch_info(
    model: &Model,
    t: &crate::tree::Tree,
    below: &[Vec<usize>],
    flow_of: &[f64],
    te: f64,
    ti: f64,
) -> Vec<(f64, Option<f64>, Section, f64)> {
    t.stretches
        .iter()
        .enumerate()
        .map(|(i, st)| {
            let flow: f64 = below[i].iter().map(|&k| flow_of[k]).sum();
            let mid = (st.a + st.b) / 2.0;
            let around = match (in_ceiling(model, mid, te), room_at(model, mid)) {
                (Some((_, t)), _) => Some(t),
                (None, Some((_, _, tr))) if tr >= ti - 5.0 => None,
                (None, Some((_, _, tr))) => Some(tr),
                (None, None) => Some(te),
            };
            let p = &st.pipe;
            let section = match p.height_mm {
                Some(h) => Section::Rect(p.nominal_mm / 1000.0, h / 1000.0),
                None => Section::Round(p.outer_mm.max(p.nominal_mm) / 1000.0),
            };
            (flow, around, section, p.insulation_mm)
        })
        .collect()
}

/// The air at `theta` after `len` m of a stretch (its `info`) with `s` mm
/// of insulation (None: as drawn): STN EN ISO 12241 kap. 5.2, θ = θa +
/// (θ0 − θa)·e^(−L/(R′·ṁ·cp)), ρ 1,2 kg/m³, cp 1 010 J/(kg·K). In a
/// heated room it stays as it is.
fn along(
    theta: f64,
    info: (f64, Option<f64>, Section, f64),
    len: f64,
    s: Option<f64>,
    o: Opts,
) -> f64 {
    let (flow, around, section, drawn) = info;
    let Some(ta) = around else { return theta };
    let mcp = flow / 3600.0 * 1.2 * 1010.0;
    if mcp <= 0.0 {
        return theta;
    }
    let (q, _) = through(section, o.product, s.unwrap_or(drawn), theta, ta, o.alpha_e);
    // R′ = Δθ / q
    if q.abs() < 1e-12 {
        return theta;
    }
    let r = (theta - ta) / q;
    ta + (theta - ta) * (-len / (r * mcp)).exp()
}

/// The supply air on its way from the unit to a terminal through
/// unheated space (George 2026-12-16, the heat the ducts lose or gain):
/// the air at the unit and at the terminal, and the heat it lost on the
/// way. One row a terminal whose way leaves the heated rooms.
#[derive(Clone, Debug, PartialEq)]
pub struct Supply {
    pub terminal: ElementId,
    pub name: String,
    pub flow: f64,
    /// How long its way runs outside the heated rooms, m.
    pub cold_length: f64,
    pub t_start: f64,
    pub t_end: f64,
    /// The heat the air lost on its way, W (negative: gained).
    pub heat_w: f64,
    /// Its ducts outside the heated rooms.
    pub cold: Vec<ElementId>,
}

/// The air of each supply terminal from the unit to the terminal, at the
/// unit at `o.t_supply` (else `ti`), each stretch outside the heated rooms
/// as [`along`] at its own flow, the air of each way as if alone.
pub fn supply(model: &Model, ho: &crate::heatloss::Opts, te: f64, ti: f64, o: Opts) -> Vec<Supply> {
    let Some(t) = crate::tree::build_air(model, "VZP") else {
        return vec![];
    };
    let below = t.terminals_below();
    let flow_of: Vec<f64> = t
        .terminals
        .iter()
        .map(|x| crate::airbalance::terminal_flow(model, ho, x.id))
        .collect();
    let info = stretch_info(model, &t, &below, &flow_of, te, ti);
    let t0 = o.t_supply.unwrap_or(ti);
    let mut out = vec![];
    for (k, term) in t.terminals.iter().enumerate() {
        // from the terminal up to the unit, then the air's way down
        let mut path = vec![];
        let mut at = t.stretches.iter().position(|x| x.terminals.contains(&k));
        while let Some(i) = at {
            path.push(i);
            at = t.stretches[i].parent;
        }
        path.reverse();
        let cold: Vec<usize> = path
            .iter()
            .copied()
            .filter(|&i| info[i].1.is_some())
            .collect();
        if cold.is_empty() {
            continue;
        }
        let mut theta = t0;
        for &i in &path {
            theta = along(theta, info[i], t.stretches[i].length(), None, o);
        }
        let mut ids: Vec<ElementId> = cold.iter().map(|&i| t.stretches[i].id).collect();
        ids.dedup();
        out.push(Supply {
            terminal: term.id,
            name: term.name.clone(),
            flow: flow_of[k],
            cold_length: cold.iter().map(|&i| t.stretches[i].length()).sum(),
            t_start: t0,
            t_end: theta,
            heat_w: flow_of[k] / 3600.0 * 1.2 * 1010.0 * (t0 - theta),
            cold: ids,
        });
    }
    out.sort_by(|a, b| a.t_end.total_cmp(&b.t_end));
    out
}

/// The air of each extract terminal from the terminal to the unit: on
/// every stretch outside the heated rooms it cools by STN EN ISO 12241
/// kap. 5.2 (θ = θa + (θ0 − θa)·e^(−L/(R′·ṁ·cp)), ρ 1,2 kg/m³, cp 1 010
/// J/(kg·K)) at the stretch's own flow; the air of the other branches it
/// meets is not mixed in (each way as if alone). The air leaves the room
/// at `ti` and φi; its dew point is the check.
pub fn cooling(
    model: &Model,
    ho: &crate::heatloss::Opts,
    psat: &Psat,
    te: f64,
    ti: f64,
    phi_i: f64,
    o: Opts,
) -> Vec<Cooling> {
    let Some(t) = crate::tree::build_air(model, "VZO") else {
        return vec![];
    };
    let below = t.terminals_below();
    let flow_of: Vec<f64> = t
        .terminals
        .iter()
        .map(|x| crate::airbalance::terminal_flow(model, ho, x.id))
        .collect();
    let info = stretch_info(model, &t, &below, &flow_of, te, ti);
    let dew = psat.dew_point(ti, phi_i);
    // the air at the end of the way with `s` mm on every cold stretch
    // (None: as drawn)
    let end_of = |k: usize, s: Option<f64>| -> f64 {
        let mut path = vec![];
        let mut at = t.stretches.iter().position(|x| x.terminals.contains(&k));
        while let Some(i) = at {
            path.push(i);
            at = t.stretches[i].parent;
        }
        let mut theta = ti;
        for i in path {
            theta = along(theta, info[i], t.stretches[i].length(), s, o);
        }
        theta
    };
    let mut out = vec![];
    for (k, term) in t.terminals.iter().enumerate() {
        let mut path = vec![];
        let mut at = t.stretches.iter().position(|x| x.terminals.contains(&k));
        while let Some(i) = at {
            path.push(i);
            at = t.stretches[i].parent;
        }
        let cold: Vec<usize> = path
            .iter()
            .copied()
            .filter(|&i| info[i].1.is_some())
            .collect();
        if cold.is_empty() {
            continue;
        }
        let cold_length: f64 = cold.iter().map(|&i| t.stretches[i].length()).sum();
        let drawn = cold
            .iter()
            .map(|&i| info[i].3)
            .fold(f64::INFINITY, f64::min);
        let ok = |s: f64| end_of(k, Some(s)) >= dew - 1e-9;
        let least_mm = if ok(0.0) {
            Some(0.0)
        } else if !ok(200.0) {
            None
        } else {
            let (mut lo, mut hi) = (0.0, 200.0);
            while hi - lo > 0.05 {
                let mid = (lo + hi) / 2.0;
                if ok(mid) {
                    hi = mid;
                } else {
                    lo = mid;
                }
            }
            Some((hi * 10.0).ceil() / 10.0)
        };
        let proposed_mm = least_mm.and_then(|m| {
            if m <= 0.0 {
                Some(0.0)
            } else {
                o.product.thicknesses().iter().copied().find(|s| *s >= m)
            }
        });
        let mut ids: Vec<ElementId> = cold.iter().map(|&i| t.stretches[i].id).collect();
        ids.dedup();
        out.push(Cooling {
            terminal: term.id,
            name: term.name.clone(),
            flow: flow_of[k],
            cold_length,
            t_start: ti,
            t_end: end_of(k, None),
            dew,
            drawn_mm: drawn,
            least_mm,
            proposed_mm,
            cold: ids,
        });
    }
    out.sort_by(|a, b| (a.t_end - a.dew).total_cmp(&(b.t_end - b.dew)));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn psat() -> Psat {
        let t = creabim_core::fireparams::parse(
            "#table vzorce\n#columns key\tvzorec\n\
             p_sat_plus\t610,5·exp(17,269·θ/(237,3+θ))\n\
             p_sat_minus\t610,5·exp(21,875·θ/(265,5+θ))\n",
        );
        Psat::of(&t).expect("formulas")
    }

    #[test]
    fn the_least_thickness_is_tzb_infos() {
        // tzb-info's aid with its own values (2026-12-15): a 15 mm tube,
        // 10 °C inside, 20 °C and 60 % round it, λ 0,04, αe 10: dew point
        // 12,4 °C, the least insulation 1,2 mm, the surface 12,4 °C
        let p = psat();
        let dew = p.dew_point(20.0, 60.0);
        assert!((dew - 12.0).abs() < 0.5, "{dew}");
        // the same at a constant λ: a plain layer of λ 0,04
        let s = Section::Round(0.015);
        let q = |t: f64| {
            let de = 0.015 + 2.0 * t / 1000.0;
            let r = (de / 0.015).ln() / (2.0 * PI * 0.04) + 1.0 / (10.0 * PI * de);
            20.0 - (20.0 - 10.0) / r / (10.0 * PI * de)
        };
        // 1,2 mm keeps the surface at the dew point tzb-info shows
        assert!((q(1.2) - 12.4).abs() < 0.15, "{}", q(1.2));
        // ours with the elastomer (λ about 0,034 there) needs about as much
        let m = least(s, Product::Elastomer, 10.0, 20.0, 12.4, 10.0).unwrap();
        assert!(m > 0.6 && m < 1.4, "{m}");
    }

    #[test]
    fn remaks_sample_surface_is_met() {
        // the duct maker's aid (2026-12-15): Ø200, air −12 °C, room 20 °C
        // 50 %, synthetic rubber 20 mm (λ 0,038): dew point 9,27 °C, the
        // surface 16,08 °C at the inlet. Its αe is about 10,5 and it counts
        // the air inside too (the inner face 4 K warmer than the air):
        // ours, without it, is a little colder, on the side of safety.
        let p = psat();
        assert!((p.dew_point(20.0, 50.0) - 9.27).abs() < 0.05);
        let (_, tse) = through(
            Section::Round(0.2),
            Product::Elastomer,
            20.0,
            -12.0,
            20.0,
            10.5,
        );
        assert!(tse < 16.08 && tse > 14.5, "{tse}");
    }

    #[test]
    fn a_rectangular_duct_is_isos() {
        // a bare duct: the surface at the air (no inside resistance)
        let (q, tse) = through(
            Section::Rect(0.3, 0.2),
            Product::Elastomer,
            0.0,
            0.0,
            20.0,
            10.0,
        );
        assert!((tse - 0.0).abs() < 1e-9);
        assert!((q + 20.0 * 10.0 * 1.0).abs() < 1e-9);
        // thicker is warmer on the outside
        let t10 = through(
            Section::Rect(0.3, 0.2),
            Product::Elastomer,
            10.0,
            0.0,
            20.0,
            10.0,
        )
        .1;
        let t30 = through(
            Section::Rect(0.3, 0.2),
            Product::Elastomer,
            30.0,
            0.0,
            20.0,
            10.0,
        )
        .1;
        assert!(t30 > t10 && t10 > 0.0);
    }

    #[test]
    fn an_outdoor_air_duct_through_a_room_is_checked_and_a_warm_one_outside_too() {
        use creabim_core::mep::Pipe;
        use creabim_core::{Document, Element, Room, Transaction};
        let mut doc = Document::from_model(creabim_core::sample::sample_house());
        let level = doc.model().levels().next().unwrap().0.id;
        doc.commit(Transaction::new("room").insert(Element::new(
            "Obývacia izba",
            ElementKind::Room(Room::new(level, DVec2::new(8.0, 3.0))),
        )))
        .unwrap();
        let duct = |system: &str, a: DVec3, b: DVec3, ins: f64| Pipe {
            level,
            system: system.into(),
            start: a,
            end: b,
            pipe_type: "VZK".into(),
            nominal_mm: 200.0,
            outer_mm: 201.0,
            inner_mm: 200.0,
            height_mm: None,
            insulation_mm: ins,
            insulation_set: true,
            mark: None,
            marks: Vec::new(),
            turn45: None,
            fits: vec![],
        };
        // fresh air in the room, bare; extract air far outside the house
        doc.commit(
            Transaction::new("ducts")
                .insert(Element::new(
                    "Duct",
                    ElementKind::Pipe(duct(
                        "VZC",
                        DVec3::new(8.0, 2.5, 2.5),
                        DVec3::new(8.0, 3.5, 2.5),
                        0.0,
                    )),
                ))
                .insert(Element::new(
                    "Duct",
                    ElementKind::Pipe(duct(
                        "VZO",
                        DVec3::new(80.0, 2.5, 2.5),
                        DVec3::new(80.0, 4.5, 2.5),
                        30.0,
                    )),
                )),
        )
        .unwrap();
        let rows = check(doc.model(), &psat(), -11.0, 20.0, 50.0, Opts::default());
        let c = rows
            .iter()
            .find(|r| r.system == "VZC")
            .expect("fresh air row");
        assert_eq!(c.check, Check::Condensation);
        assert!(
            c.room.as_deref().is_some_and(|r| r.contains("Obývacia")),
            "{:?}",
            c.room
        );
        assert!(!c.ok(), "a bare cold duct sweats");
        let least = c.least_mm.unwrap();
        assert!(least > 3.0 && least < 10.0, "{least}");
        // the next sheet the maker makes
        assert_eq!(
            c.proposed_mm,
            Product::Elastomer
                .thicknesses()
                .iter()
                .copied()
                .find(|s| *s >= least)
        );
        let w = rows
            .iter()
            .find(|r| r.system == "VZO")
            .expect("extract row");
        assert_eq!((w.check, w.room.clone()), (Check::HeatLoss, None));
        assert!((w.length - 2.0).abs() < 1e-9);
        let (q, _) = through(
            Section::Round(0.201),
            Product::Elastomer,
            30.0,
            20.0,
            -11.0,
            10.0,
        );
        assert!((w.heat_w - 2.0 * q).abs() < 1e-6);
    }

    #[test]
    fn extract_air_cools_along_its_way_through_the_attic() {
        use crate::recuperation as rec;
        // the starter house without its first floor's rooms: the extract
        // hoses over the ground floor's ceiling run in the cold attic
        let model = creabim_core::starter::starter_house();
        let first: Vec<ElementId> = model
            .iter()
            .filter(|e| match &e.kind {
                ElementKind::Room(r) => model.level(r.level).is_some_and(|l| l.elevation > 1.0),
                _ => false,
            })
            .map(|e| e.id)
            .collect();
        let mut doc = creabim_core::Document::from_model(model);
        doc.commit(
            creabim_core::Transaction::new("no first floor")
                .remove_all_cascade(doc.model(), &first),
        )
        .unwrap();
        let ho = crate::heatloss::Opts::default();
        let d = rec::design(doc.model(), &ho, &rec::Opts::default());
        for c in &rec::objects(&d, &rec::Opts::default()) {
            let (tx, _) = creabim_core::objects::add_to_model(doc.model(), c);
            doc.commit(tx).unwrap();
        }
        let tx = rec::apply(doc.model(), &d, &rec::Opts::default());
        doc.commit(tx).unwrap();
        let o = Opts {
            product: Product::GlassWoolLamella,
            ..Opts::default()
        };
        let ways = cooling(doc.model(), &ho, &psat(), -11.0, 20.0, 50.0, o);
        assert!(!ways.is_empty());
        let dew = psat().dew_point(20.0, 50.0);
        for w in &ways {
            assert!(w.cold_length > 0.0 && !w.cold.is_empty(), "{}", w.name);
            // the air cools on its way, never below the attic
            assert!(
                w.t_end < w.t_start && w.t_end > -11.0,
                "{} {}",
                w.name,
                w.t_end
            );
            assert!((w.dew - dew).abs() < 1e-9);
            assert_eq!(w.drawn_mm, rec::ATTIC_INSULATION_MM);
            // as drawn it holds exactly when the drawn mat is at least
            // the least thickness the way needs
            if let Some(least) = w.least_mm {
                assert_eq!(w.ok(), w.drawn_mm + 0.1 >= least, "{} {least}", w.name);
                let p = w.proposed_mm.unwrap();
                assert!(
                    p >= least && Product::GlassWoolLamella.thicknesses().contains(&p) || p == 0.0
                );
            }
        }
        // the worst way first
        assert!(ways
            .windows(2)
            .all(|p| p[0].t_end - p[0].dew <= p[1].t_end - p[1].dew));
        // the supply air: from the unit at θint, cooler at the terminal
        // by the heat it lost; warmer air from the unit loses more
        let sup = supply(doc.model(), &ho, -11.0, 20.0, o);
        assert!(!sup.is_empty());
        for w in &sup {
            assert!(w.cold_length > 0.0 && !w.cold.is_empty(), "{}", w.name);
            assert_eq!(w.t_start, 20.0);
            assert!(w.t_end < 20.0 && w.t_end > -11.0, "{} {}", w.name, w.t_end);
            let heat = w.flow / 3600.0 * 1.2 * 1010.0 * (w.t_start - w.t_end);
            assert!((w.heat_w - heat).abs() < 1e-9 && w.heat_w > 0.0);
        }
        let warm = supply(
            doc.model(),
            &ho,
            -11.0,
            20.0,
            Opts {
                t_supply: Some(35.0),
                ..o
            },
        );
        assert_eq!(warm.len(), sup.len());
        let lost = |v: &[Supply]| v.iter().map(|w| w.heat_w).sum::<f64>();
        assert!(lost(&warm) > lost(&sup));
    }
}
