//! The design heat loss of the rooms, simplified after STN EN 12831-1,
//! as PilonDesigner's `heatloss.ts`: by transmission through outside
//! walls, windows and doors, the floor on the ground and the roof
//! (U with a surcharge ΔU for thermal bridges), into colder rooms next
//! door, and by ventilation 0.34 · V̇ · Δθ, where V̇ is the larger of the
//! infiltration and the least air change: V̇inf = 2 · V · n50 · e · ε
//! (n50 by the envelope's airtightness, e by the façades with openings,
//! ε by the height above the ground: STN EN 12831 tables D.5, D.8, D.9).
//!
//! A wall is an outside one where no room lies on its other side. U of
//! a build-up comes from its layers' thermal conductivities; where one
//! is missing the loss is left out and the room says what it lacks.

use creabim_core::assembly::assembly_of;
use creabim_core::room::{self, RoomShape};
use creabim_core::roomtype::RoomType;
use creabim_core::{polygon, Element, ElementId, ElementKind, Model, OpeningKind};
use glam::DVec2;

/// How sheltered the building stands (STN EN 12831 table D.8).
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Shielding {
    /// In the wind; tall buildings in towns.
    None,
    /// In the country with trees, suburbs.
    Moderate,
    /// In a town centre, in a forest.
    Heavy,
}

impl Shielding {
    pub const ALL: [Shielding; 3] = [Shielding::None, Shielding::Moderate, Shielding::Heavy];
    pub fn name(self) -> &'static str {
        match self {
            Shielding::None => "No shielding (in the wind, tall buildings in towns)",
            Shielding::Moderate => "Moderate shielding (country with trees, suburbs)",
            Shielding::Heavy => "Heavy shielding (town centre, forest)",
        }
    }
}

/// The shielding coefficient e for the façades with openings a room has.
pub fn shield_e(facades: usize, s: Shielding) -> f64 {
    let k = match s {
        Shielding::None => 0,
        Shielding::Moderate => 1,
        Shielding::Heavy => 2,
    };
    match facades {
        0 => 0.0,
        1 => [0.03, 0.02, 0.01][k],
        _ => [0.05, 0.03, 0.02][k],
    }
}

/// The height correction ε for the middle of a room `z` m above ground.
pub fn height_eps(z: f64) -> f64 {
    if z <= 10.0 {
        1.0
    } else if z <= 30.0 {
        1.2
    } else {
        1.5
    }
}

/// What the calculation is given.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Opts {
    /// The detailed method's row of table B.1 (ΔU_TB by the kind of
    /// building), counted from 0; the values are read from the norm's
    /// parameter file, never built in.
    pub tb_row: usize,
    /// Ground water within 1 m under the floor slab (f_GW, B.2.3).
    pub gw_near: bool,
    /// The detailed method's thermal bridges as Σ l·Ψ (STN EN 12831-1
    /// annex C, Ψ of STN EN ISO 14683 table C.2, [`crate::psi`]) instead of
    /// ΔU_TB of table B.1; and the detail picked for each kind of junction
    /// ([`crate::psi::slot`]), an index into the table's rows (none: by
    /// the build-up).
    pub psi: bool,
    pub psi_pick: [Option<u16>; 7],
    /// Design outside temperature θe, °C.
    pub te: f64,
    /// Mean annual outside temperature θm,e, °C; none takes f_g2 = 1.
    pub te_mean: Option<f64>,
    /// Mean outside temperature of the heating season, °C, and its
    /// days: the locality's, for the season's degree days.
    pub te_heating: Option<f64>,
    pub heating_days: Option<f64>,
    pub u_window: f64,
    pub u_door: f64,
    /// Air changes at 50 Pa, 1/h.
    pub n50: f64,
    pub shielding: Shielding,
    /// The rooms whose type takes air out (bathroom, WC, kitchen…) have
    /// fans running at their extract flow (q_v,exh of STN EN 12831-1
    /// 6.3.3.3); without them the house airs naturally and only the
    /// infiltration and the least air change count (formula 14).
    pub exhaust_fans: bool,
}

impl Default for Opts {
    fn default() -> Self {
        Self {
            tb_row: 1,
            gw_near: false,
            psi: false,
            psi_pick: [None; 7],
            te: -11.0,
            te_mean: None,
            te_heating: None,
            heating_days: None,
            u_window: 0.6,
            u_door: 0.65,
            n50: 2.0,
            exhaust_fans: false,
            shielding: Shielding::Moderate,
        }
    }
}

impl Opts {
    /// The heating season's degree days for an inside 20 °C, where the
    /// locality gives them.
    pub fn degree_days(&self) -> Option<f64> {
        Some(self.heating_days? * (20.0 - self.te_heating?))
    }

    /// A rough yearly heat need, kWh, of a design load `phi` W: the load
    /// scaled by the degree days (no night setback, no gains).
    pub fn yearly_kwh(&self, phi: f64) -> Option<f64> {
        let dt = 20.0 - self.te;
        (dt > 0.0).then_some(phi * 24.0 * self.degree_days()? / dt / 1000.0)
    }
}

/// What a room is heated to and aired by, from what it is used for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RoomUse {
    /// θint, °C.
    pub temp: f64,
    /// Least air changes, 1/h.
    pub ach: Option<f64>,
    /// Least air flow, m³/h.
    pub flow: Option<f64>,
}

/// The use of a room by a text naming it (its occupancy, its name):
/// the values [`RoomType`]'s table gives its type.
pub fn room_use(text: &str) -> RoomUse {
    RoomType::find(text).unwrap_or(RoomType::Other).into()
}

impl From<RoomType> for RoomUse {
    fn from(t: RoomType) -> Self {
        let n = t.needs();
        RoomUse {
            temp: n.temp,
            ach: n.ach,
            flow: n.flow,
        }
    }
}

/// One way heat leaves a room.
#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    /// What it is, in English: the app translates it.
    pub kind: &'static str,
    /// The build-up's name, or the room next door.
    pub detail: String,
    pub area: f64,
    pub u: f64,
    /// The temperature factor (1 to the outside).
    pub f: f64,
    /// W.
    pub phi: f64,
    /// Where an outside wall, window or door faces: degrees clockwise
    /// from true north.
    pub azimuth: Option<f64>,
}

/// What a room lacks for a full answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Missing {
    WallBuildUp,
    InnerWallBuildUp,
    FloorBuildUp,
    RoofBuildUp,
    NoRoofOrCeiling,
    /// The detailed method lacks a table of STN EN 12831-1 (its
    /// parameter file is not read): that part is left out.
    NormTable,
    /// The detailed method needs the mean annual outside temperature
    /// θe,m for the ground: the floor on the ground is left out.
    MeanTemperature,
    /// A floor or ceiling to a colder room with no build-up.
    InnerSlabBuildUp,
    /// An unheated room next to it with no outside wall and no
    /// temperature set: table B.2 has no row for it (annex D needs its
    /// temperature), its wall is left out.
    UnheatedTemperature,
    /// A free form whose body no longer has its build-up's thickness and
    /// no U typed: the build-up's U is used.
    FreeForm,
}

impl Missing {
    pub fn text(self) -> &'static str {
        match self {
            Missing::WallBuildUp => {
                "an outside wall with no build-up or a layer with no λ: its loss is left out"
            }
            Missing::InnerWallBuildUp => {
                "a wall to a colder room with no build-up: its loss is left out"
            }
            Missing::FloorBuildUp => {
                "the floor on the ground with no slab build-up: its loss is left out"
            }
            Missing::RoofBuildUp => "the roof with no build-up: its loss is left out",
            Missing::NoRoofOrCeiling => {
                "nothing over the room (no room, no roof): the loss upwards is left out"
            }
            Missing::NormTable => {
                "a table of STN EN 12831-1 is not read (Read the table…): that part is left out"
            }
            Missing::MeanTemperature => {
                "no mean annual outside temperature θe,m: the floor on the ground is left out"
            }
            Missing::InnerSlabBuildUp => {
                "a floor or ceiling to a colder room with no build-up: its loss is left out"
            }
            Missing::FreeForm => {
                "a free form of uneven thickness with no U typed: the U of its build-up is used"
            }
            Missing::UnheatedTemperature => {
                "an unheated room next to it with no outside wall: set its temperature (STN EN 12831-1, annex D); the wall to it is left out"
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct RoomLoss {
    pub id: ElementId,
    /// What it is used for, from its occupancy and name: the cooling
    /// load and underfloor heating take it from here.
    pub kind: RoomType,
    pub number: String,
    pub name: String,
    pub level: String,
    pub ti: f64,
    pub area: f64,
    pub volume: f64,
    pub items: Vec<Item>,
    /// Transmission, ventilation and total, W.
    pub phi_t: f64,
    pub phi_v: f64,
    pub phi: f64,
    /// Least air change and infiltration, m³/h.
    pub v_min: f64,
    pub v_inf: f64,
    /// Of the air taken out (a bathroom's 90 m³/h), what comes in through
    /// the door from the rooms next to it, m³/h, and their temperature,
    /// °C: heated by `ti − θ` only (STN EN 12831-1, (15), q_v,transfer).
    pub v_transfer: f64,
    pub t_transfer: Option<f64>,
    /// Outside walls with openings, by direction.
    pub facades: usize,
    pub missing: Vec<Missing>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct BuildingLoss {
    pub rooms: Vec<RoomLoss>,
    /// W.
    pub phi: f64,
    pub area: f64,
    /// The thermal bridges' ΔU_TB each outside area's U carries, W/(m²K)
    /// (table B.1; 0 with Σ l·Ψ): the cooling load takes it off again.
    pub d_u: f64,
}

/// Surface resistances, m²K/W (STN EN ISO 6946).
pub(crate) const R_WALL: f64 = 0.13 + 0.04;
pub(crate) const R_ROOF: f64 = 0.10 + 0.04;
pub(crate) const R_FLOOR: f64 = 0.17;
pub(crate) const R_INNER: f64 = 0.13 + 0.13;
/// A floor or ceiling between rooms, heat flowing up and down.
pub(crate) const R_CEILING_UP: f64 = 0.10 + 0.10;
pub(crate) const R_FLOOR_DOWN: f64 = 0.17 + 0.17;

/// U of ceiling `e` with the roof space over it, W/(m²K), and what it is:
/// its build-up between Rsi and Rse, and the roof space's Ru (STN EN ISO
/// 6946 6.10.2, table 9) added when one is picked and the table is read.
pub(crate) fn ceiling_u(
    model: &Model,
    e: &Element,
    tables: &[creabim_core::fireparams::ParamTable],
) -> Option<(f64, String)> {
    let ElementKind::Ceiling(c) = &e.kind else {
        return None;
    };
    let (u, name) = u_of(model, e, R_ROOF)?;
    match creabim_core::room::roof_space_ru(tables, c) {
        Some(ru) => Some((
            1.0 / (1.0 / u + ru),
            format!("{name} + Ru {}", format!("{ru}").replace('.', ",")),
        )),
        None => Some((u, name)),
    }
}

/// U of the build-up (or the one material) element `e` is made of,
/// W/(m²K), and its name: none where it has neither or a layer has no λ.
pub(crate) fn u_of(model: &Model, e: &Element, r_surfaces: f64) -> Option<(f64, String)> {
    // a free form's U typed by hand, its surfaces included
    if let Some(u) = creabim_core::freeform::typed_u(e) {
        let name = assembly_of(model, e).map_or(&e.name, |(a, _)| &a.name);
        return Some((u, name.clone()));
    }
    let Some((ae, asm)) = assembly_of(model, e) else {
        // of one material through and through
        let (material, d) = match &e.kind {
            ElementKind::Wall(w) => (w.material, w.thickness),
            ElementKind::Slab(s) => (s.material, s.thickness),
            ElementKind::Roof(r) => (r.material, r.thickness),
            _ => return None,
        };
        let me = model.get(material?)?;
        let ElementKind::Material(mat) = &me.kind else {
            return None;
        };
        let r = r_surfaces + d / mat.lambda.filter(|x| *x > 0.0)?;
        return Some((1.0 / r, me.name.clone()));
    };
    Some((1.0 / layers_r(model, asm, r_surfaces)?, ae.name.clone()))
}

/// The U of build-up `asm` with surface resistances `r_surfaces` (an
/// unventilated gap with no material 0,18), none while a layer has no λ.
pub(crate) fn u_of_assembly(
    model: &Model,
    asm: &creabim_core::assembly::Assembly,
    r_surfaces: f64,
) -> Option<f64> {
    Some(1.0 / layers_r(model, asm, r_surfaces)?)
}

/// Rsi + Σ d/λ + Rse of build-up `asm` with surface resistances
/// `r_surfaces` (Rsi + Rse), the way the assembly editor shows its U
/// (`creabim_core::thermal`, STN EN ISO 6946 6.9.4): a ventilated air
/// layer (function AirGap) and every layer beyond it towards the
/// outside are left out and the outer surface resistance becomes the
/// inner one; a layer with no material and not ventilated is an
/// unventilated air gap, 0,18. None while a counted layer has no λ.
/// (Audit 2026-12-04: the heat loss counted the ventilated gap and the
/// cladding beyond it with Rse 0,04, so its U differed from the one the
/// assembly editor and the DSS show.)
fn layers_r(model: &Model, asm: &creabim_core::assembly::Assembly, r_surfaces: f64) -> Option<f64> {
    let t = creabim_core::thermal::of_assembly(model, asm, None);
    let mut r = r_surfaces;
    for lr in &t.layers {
        if lr.skipped {
            continue;
        }
        match lr.r {
            Some(x) => r += x,
            None if asm.layers[lr.index].material.is_none() => r += 0.18,
            None => return None,
        }
    }
    // past a ventilated gap the outer face is sheltered: Rse = Rsi
    let cut = t.layers.iter().any(|l| l.skipped && l.thickness > 0.0);
    if cut {
        r += t.boundary.flow.rsi() - t.boundary.rse();
    }
    Some(r)
}

/// The face of outside wall `we` between `s` along it (from its start)
/// and heights `z` that concrete members in its core take: ring beams,
/// RC lintels, RC columns, with the insulation or VELOX boards in their
/// formwork (George 2026-11-27): each one's detail, area and U (none
/// when a layer has no λ). Where two overlap, the first keeps it.
pub(crate) fn insert_parts(
    model: &Model,
    we: &Element,
    wall_name: &str,
    s: (f64, f64),
    z: (f64, f64),
    r_surfaces: f64,
) -> Vec<(String, f64, Option<f64>)> {
    type Rect = ((f64, f64), (f64, f64));
    let clip = |a: (f64, f64), b: (f64, f64)| (a.0.max(b.0), a.1.min(b.1));
    let area = |r: Rect| (r.0 .1 - r.0 .0).max(0.0) * (r.1 .1 - r.1 .0).max(0.0);
    let mut taken: Vec<Rect> = vec![];
    let mut out = vec![];
    for ins in creabim_core::thermal::inserts(model, we.id) {
        let r = (clip(ins.along, s), clip(ins.z, z));
        let mut a = area(r);
        if a < 1e-6 {
            continue;
        }
        for t in &taken {
            a -= area((clip(r.0, t.0), clip(r.1, t.1)));
        }
        taken.push(r);
        if a < 1e-6 {
            continue;
        }
        let u = u_of_assembly(model, &ins.assembly, r_surfaces);
        out.push((format!("{wall_name} – {}", ins.name), a, u));
    }
    out
}

pub(crate) struct RoomAt<'a> {
    pub e: &'a Element,
    pub level: ElementId,
    pub shape: RoomShape,
    pub ti: f64,
    pub kind: RoomType,
    pub usage: RoomUse,
    /// Not heated by design: no loss of its own; its temperature, where
    /// known, is `ti` ([`known`](Self::known)).
    pub unheated: bool,
    pub known: bool,
}

/// Table B.2 of STN EN 12831-1: f1 through an adjacent unheated space.
/// Columns `key`, `value`, `text`; the rows for a room are `room_1_wall`,
/// `room_2_walls`, `room_2_walls_door`, `room_3_walls`.
pub const F1_UNHEATED: &str = "heat_f1_unheated";

/// f of a wall from a room heated to `ti` to the unheated room `j`
/// (STN EN 12831-1, 6.3.2.3 (3), table 7): by its temperature where it is
/// set, else f1 of table B.2 by its outside walls and doors.
pub(crate) fn unheated_f(
    model: &Model,
    rooms: &[RoomAt],
    j: usize,
    ti: f64,
    te: f64,
) -> Result<f64, Missing> {
    let r = &rooms[j];
    let dt = ti - te;
    if r.known {
        return Ok(if dt.abs() > 1e-9 {
            (ti - r.ti) / dt
        } else {
            0.0
        });
    }
    // its outside walls (no room beyond them) and their outside doors
    let mut walls: Vec<ElementId> = vec![];
    let mut door = false;
    let n = r.shape.outline.len();
    for i in 0..n {
        let (a, b) = (r.shape.outline[i], r.shape.outline[(i + 1) % n]);
        let Some((we, wall)) = wall_of(model, r.shape.bounded_by.get(i).copied().flatten()) else {
            continue;
        };
        let p = beyond(a, b, wall.thickness);
        let next = rooms.iter().any(|x| {
            x.level == r.level && x.e.id != r.e.id && polygon::contains(&x.shape.outline, p)
        });
        if next {
            continue;
        }
        if !walls.contains(&we.id) {
            walls.push(we.id);
        }
        let u = (wall.end - wall.start).normalize_or_zero();
        let (x, y) = ((a - wall.start).dot(u), (b - wall.start).dot(u));
        let (s0, s1) = (x.min(y), x.max(y));
        door |= model.iter().any(|e| {
            matches!(&e.kind, ElementKind::Opening(o)
                if o.host == we.id
                    && o.kind == OpeningKind::Door
                    && (s0 - 1e-3..=s1 + 1e-3).contains(&(o.offset + o.width / 2.0)))
        });
    }
    let key = match (walls.len(), door) {
        (0, _) => return Err(Missing::UnheatedTemperature),
        (1, _) => "room_1_wall",
        (2, false) => "room_2_walls",
        (2, true) => "room_2_walls_door",
        _ => "room_3_walls",
    };
    let tables = creabim_core::room::project_tables(model);
    tables
        .iter()
        .find(|t| t.id == F1_UNHEATED)
        .and_then(|t| creabim_core::fireparams::number(t.cell(key, "value")))
        .ok_or(Missing::NormTable)
}

/// The model's rooms with a shape, what they are used for and heated to.
pub(crate) fn rooms_of(model: &Model) -> Vec<RoomAt<'_>> {
    model
        .iter()
        .filter_map(|e| {
            let ElementKind::Room(r) = &e.kind else {
                return None;
            };
            let shape = room::shape_of(model, r).filter(|s| s.outline.len() > 2)?;
            let kind = RoomType::of(&r.occupancy, &e.name);
            let mut usage = RoomUse::from(kind);
            if let Some(t) = r.heated_to {
                usage.temp = t;
            }
            Some(RoomAt {
                e,
                level: r.level,
                shape,
                ti: usage.temp,
                kind,
                usage,
                unheated: r.unheated,
                known: r.unheated && r.heated_to.is_some(),
            })
        })
        .collect()
}

/// The heat loss of every room of the model.
pub fn building(model: &Model, o: &Opts) -> BuildingLoss {
    // STN EN 12831-1:2019 chapter 6 only: the old simplified way of annex D
    // of the 2003 edition is gone (George 2026-12-04: "je zbytočné, aby sme
    // to počítali inak")
    crate::heatdetail::building(model, o)
}

/// The conductance between every two rooms that touch, W/K: through
/// the inner walls between them (each room's own edges, the two sides
/// averaged) and through the floor between a room and the one right
/// over it (the shared area by the upper room's floor build-up). Pairs
/// `(a, b, H)` with `a < b`; for the summer, where rooms of one
/// temperature still pass heat to each other.
pub(crate) fn partitions(model: &Model) -> Vec<(ElementId, ElementId, f64)> {
    let rooms = rooms_of(model);
    let elev = |id: ElementId| model.level(id).map_or(0.0, |l| l.elevation);
    let mut out: Vec<(ElementId, ElementId, f64)> = vec![];
    let mut put = |x: ElementId, y: ElementId, h: f64| {
        if x == y || h <= 0.0 {
            return;
        }
        let (a, b) = if x < y { (x, y) } else { (y, x) };
        match out.iter_mut().find(|p| p.0 == a && p.1 == b) {
            Some(p) => p.2 += h,
            None => out.push((a, b, h)),
        }
    };
    for r in &rooms {
        let ElementKind::Room(room) = &r.e.kind else {
            continue;
        };
        let h = room::height(model, room);
        let n = r.shape.outline.len();
        for i in 0..n {
            let (a, b) = (r.shape.outline[i], r.shape.outline[(i + 1) % n]);
            let Some((we, wall)) = wall_of(model, r.shape.bounded_by.get(i).copied().flatten())
            else {
                continue;
            };
            let p = beyond(a, b, wall.thickness);
            let Some(j) = rooms.iter().find(|x| {
                x.level == r.level && x.e.id != r.e.id && polygon::contains(&x.shape.outline, p)
            }) else {
                continue;
            };
            if let Some((u, _)) = u_of(model, we, R_INNER) {
                // each side counts its own edges: half of it from each
                put(r.e.id, j.e.id, 0.5 * a.distance(b) * h * u);
            }
        }
        // the room right over it, through that room's floor
        let up = rooms
            .iter()
            .filter(|x| elev(x.level) > elev(r.level) + 1e-6)
            .map(|x| elev(x.level))
            .fold(f64::MAX, f64::min);
        for x in rooms.iter().filter(|x| (elev(x.level) - up).abs() < 1e-6) {
            let shared = overlap_area(&r.shape.outline, &x.shape.outline);
            if shared < 0.01 {
                continue;
            }
            let ElementKind::Room(xr) = &x.e.kind else {
                continue;
            };
            let c = xr.at;
            let slab = model.iter().find(|e| {
                matches!(&e.kind, ElementKind::Slab(s)
                    if s.level == x.level && s.boundary.len() > 2 && polygon::contains(&s.boundary, c))
            });
            if let Some((u, _)) = slab.and_then(|s| u_of(model, s, R_FLOOR_DOWN)) {
                put(r.e.id, x.e.id, shared * u);
            }
        }
    }
    out
}

/// The area two outlines share, m², by their triangles.
pub fn overlap_area(a: &[DVec2], b: &[DVec2]) -> f64 {
    let tri = |p: &[DVec2]| -> Vec<[DVec2; 3]> {
        polygon::triangulate(p)
            .into_iter()
            .map(|t| [p[t[0]], p[t[1]], p[t[2]]])
            .collect()
    };
    let (ta, tb) = (tri(a), tri(b));
    let mut sum = 0.0;
    for x in &ta {
        for y in &tb {
            let mut poly = x.to_vec();
            for i in 0..3 {
                let (p, q) = (y[i], y[(i + 1) % 3]);
                // keep the left of p → q (the triangles run anticlockwise)
                let n = DVec2::new((q - p).y, -(q - p).x);
                poly = creabim_core::members::clip_half_plane(&poly, n, n.dot(p));
                if poly.len() < 3 {
                    break;
                }
            }
            if poly.len() > 2 {
                sum += polygon::signed_area2(&poly).abs() / 2.0;
            }
        }
    }
    sum
}

pub(crate) fn round3(v: f64) -> f64 {
    (v * 1000.0).round() / 1000.0
}

pub(crate) fn room_number(e: &Element) -> &str {
    match &e.kind {
        ElementKind::Room(r) => &r.number,
        _ => "",
    }
}

pub(crate) fn wall_of(
    model: &Model,
    id: Option<ElementId>,
) -> Option<(&Element, &creabim_core::Wall)> {
    let e = model.get(id?)?;
    match &e.kind {
        ElementKind::Wall(w) => Some((e, w)),
        _ => None,
    }
}

/// q_v,exh,i of a room, m³/h: the extract flow of a room its type takes
/// air out of (bathroom, WC, kitchen, laundry), when the house has fans.
pub(crate) fn q_exh_of(r: &RoomAt, fans: bool) -> f64 {
    if fans && r.kind.needs().exhaust {
        r.usage.flow.unwrap_or(0.0)
    } else {
        0.0
    }
}

/// The air of room `k`, m³/h, by STN EN 12831-1 6.3.3.3: what it needs
/// (the larger of its least air change and its extract flow, for the air
/// balance), what is heated from outside, what comes through its door
/// from the heated rooms next to it and their (lowest) temperature.
/// `q_env` is the room's share of the air coming in through the envelope
/// (q_v,env,i, formula 18). With `fans` a room with an extract flow has
/// q_v,techn,i = q_v,exh,i (23) and its air is made up by transfer air
/// q_v,transfer,ij = q_v,exh,i (15), heated from the neighbours'
/// temperature; from outside only max(q_v,env,i; q_v,min,i − q_v,techn,i).
/// Without fans max(q_v,env,i; q_v,min,i) (14). With no door to a heated
/// room the transfer air is taken as outside air.
pub(crate) fn air_of(
    model: &Model,
    rooms: &[RoomAt],
    k: usize,
    volume: f64,
    q_env: f64,
    fans: bool,
) -> (f64, f64, f64, Option<f64>) {
    let r = &rooms[k];
    // q_v,min,i = n_min,i·V_i (6.3.3.5)
    let q_min = r
        .usage
        .ach
        .unwrap_or(if r.usage.flow.is_some() { 0.0 } else { 0.5 })
        * volume;
    let need = q_min.max(r.usage.flow.unwrap_or(0.0));
    let q_exh = q_exh_of(r, fans);
    if q_exh <= 1e-9 {
        // no fan: max(q_v,env,i; q_v,min,i) from outside (formula 14/15)
        return (need, q_env.max(q_min), 0.0, None);
    }
    // a fan: q_v,techn,i = q_v,exh,i (23), the air it takes out comes in
    // through the door as q_v,transfer,ij = q_v,exh,i; from outside only
    // max(q_v,env,i; q_v,min,i − q_v,techn,i) (15)
    let outside = q_env.max(q_min - q_exh);
    match door_temp(model, rooms, k) {
        Some(t) => (need, outside, q_exh, Some(t.min(r.ti))),
        // no door to a heated room: the air is taken as outside air
        None => (need, outside + q_exh, 0.0, None),
    }
}

/// The lowest temperature of the heated rooms room `k`'s doors open to,
/// or it lies open to (an edge with no wall).
fn door_temp(model: &Model, rooms: &[RoomAt], k: usize) -> Option<f64> {
    let r = &rooms[k];
    let n = r.shape.outline.len();
    let mut best: Option<f64> = None;
    let room_past = |p: DVec2| {
        rooms
            .iter()
            .enumerate()
            .find(|(j, x)| *j != k && x.level == r.level && polygon::contains(&x.shape.outline, p))
            .map(|(_, x)| x.ti)
    };
    for i in 0..n {
        let (a, b) = (r.shape.outline[i], r.shape.outline[(i + 1) % n]);
        let len = a.distance(b);
        if len < 1e-6 {
            continue;
        }
        let d = (b - a) / len;
        let Some((we, w)) = wall_of(model, r.shape.bounded_by.get(i).copied().flatten()) else {
            // no wall: open to the room past it (a kitchen to the living
            // room, by a room separator)
            if let Some(t) = room_past((a + b) / 2.0 + DVec2::new(d.y, -d.x) * 0.05) {
                best = Some(best.map_or(t, |m: f64| m.min(t)));
            }
            continue;
        };
        if w.length() < 1e-6 {
            continue;
        }
        for e in model.dependents(we.id) {
            let Some(ElementKind::Opening(o)) = model.get(e).map(|x| &x.kind) else {
                continue;
            };
            if o.kind != creabim_core::OpeningKind::Door {
                continue;
            }
            let c = w.start + w.direction() * (o.offset + o.width / 2.0);
            let t = (c - a).dot(d);
            if t < -1e-6 || t > len + 1e-6 || (c - a).perp_dot(d).abs() > w.thickness + 0.05 {
                continue;
            }
            let p = a + d * t + DVec2::new(d.y, -d.x) * (w.thickness + 0.05);
            if let Some(t) = room_past(p) {
                best = Some(best.map_or(t, |m: f64| m.min(t)));
            }
        }
    }
    best
}

/// A point past the wall an edge `a`–`b` of a room runs along (the
/// outline is counter-clockwise, so out is to the right).
/// Where the direction `n` of the drawing points: degrees clockwise
/// from true north, which is `true_north` degrees anticlockwise of the
/// drawing's up; to the whole degree.
pub fn azimuth(n: DVec2, true_north: f64) -> f64 {
    let t = true_north.to_radians();
    let (north, east) = (DVec2::new(-t.sin(), t.cos()), DVec2::new(t.cos(), t.sin()));
    let a = n.dot(east).atan2(n.dot(north)).to_degrees().round();
    (a + 360.0) % 360.0
}

pub(crate) fn beyond(a: DVec2, b: DVec2, thickness: f64) -> DVec2 {
    let d = (b - a).normalize_or_zero();
    (a + b) / 2.0 + DVec2::new(d.y, -d.x) * (thickness + 0.05)
}

/// The sample house with a bathroom and a living room in it, every
/// material given λ = 0.5 W/(m·K).
#[cfg(test)]
pub(crate) fn test_house() -> Model {
    use creabim_core::{Document, Room, Transaction};
    let mut doc = Document::from_model(creabim_core::sample::sample_house());
    let level = doc
        .model()
        .levels()
        .min_by(|a, b| a.1.elevation.total_cmp(&b.1.elevation))
        .unwrap()
        .0
        .id;
    let mut tx = Transaction::new("rooms");
    for (name, number, at) in [
        ("Kúpeľňa", "1.01", DVec2::new(2.5, 3.0)),
        ("Obývacia izba", "1.02", DVec2::new(8.0, 3.0)),
    ] {
        let mut r = Room::new(level, at);
        r.number = number.into();
        tx = tx.insert(Element::new(name, ElementKind::Room(r)));
    }
    let mats: Vec<Element> = doc
        .model()
        .iter()
        .filter(|e| matches!(e.kind, ElementKind::Material(_)))
        .cloned()
        .collect();
    for before in mats {
        let mut after = before.clone();
        if let ElementKind::Material(m) = &mut after.kind {
            m.lambda = Some(0.5);
        }
        tx = tx.replace(before, after);
    }
    doc.commit(tx).unwrap();
    doc.model().clone()
}

/// Tables of STN EN 12831-1 for the tests: made-up values (ρ·c_p 0,3),
/// not the norm's.
#[cfg(test)]
pub(crate) fn test_tables() -> Vec<creabim_core::fireparams::ParamTable> {
    creabim_core::fireparams::parse(
        "#table heat_tb\n#columns key\tcriteria\tdu\nA\tfirst\t0,01\nB\tsecond\t0,02\n\
         #table heat_factors\n#columns key\tvalue\ttext\nf_theta_ann\t1,1\t\nf_gw_far\t1\t\nf_gw_near\t1,2\t\nrho_cp\t0,3\t\nf_dir\t3\t\nf_fac_1\t10\t\nf_fac_more\t6\t\n\
         #table heat_ground\n#columns key\ta\tb\tc1\tc2\tc3\tn1\tn2\tn3\td\nfloor\t1\t0\t0\t0\t0\t1\t0\t-1\t0\n\
         #table heat_f_qv\n#columns key\tfacades\th_from\th_to\tshielding\tdh5\tdh10\tdh20\tdh_more\n\
         one\t1\t\t\t\t0,1\t0,2\t0,3\t0,4\nmore\t2+\t0\t50\tmoderate\t0,5\t0,6\t0,7\t0,8\nhigh\t2+\t50\t\t\t0,9\t0,9\t0,9\t0,9\n",
    )
}

/// Model `m` with the test tables of [`test_tables`] in its project.
#[cfg(test)]
pub(crate) fn with_test_tables(mut m: Model) -> Model {
    let mut info = m.project_info().map(|(_, p)| p.clone()).unwrap_or_default();
    info.fire_params = test_tables();
    creabim_core::project::set_project(&m, info)
        .apply(&mut m)
        .unwrap();
    m
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Audit 2026-12-04: the heat loss counted a ventilated gap and the
    /// cladding outside it (tiles with no λ even left the roof out), so
    /// its U was not the one the assembly editor shows.
    #[test]
    fn a_ventilated_gap_cuts_off_the_cladding_as_in_the_editor() {
        use creabim_core::assembly::{Assembly, AssemblyUse, Layer, LayerFunction};
        let mut m = Model::default();
        let mat = |name: &str, lambda: Option<f64>| {
            Element::new(
                name,
                ElementKind::Material(creabim_core::Material {
                    lambda,
                    ..Default::default()
                }),
            )
        };
        let (tiles, wool, board) = (
            mat("Tiles", None),
            mat("Wool", Some(0.04)),
            mat("Board", Some(0.2)),
        );
        let ids = (tiles.id, wool.id, board.id);
        creabim_core::Transaction::new("m")
            .insert(tiles)
            .insert(wool)
            .insert(board)
            .apply(&mut m)
            .unwrap();
        let a = Assembly::new(
            AssemblyUse::Roof,
            vec![
                Layer::new(LayerFunction::Finish, Some(ids.0), 0.02),
                Layer::new(LayerFunction::AirGap, None, 0.04),
                Layer::new(LayerFunction::Insulation, Some(ids.1), 0.2),
                Layer::new(LayerFunction::Finish, Some(ids.2), 0.02),
            ],
        );
        let editor = creabim_core::thermal::of_assembly(&m, &a, None).u.unwrap();
        let loss = u_of_assembly(&m, &a, R_ROOF).expect("U though the tiles have no λ");
        assert!((loss - editor).abs() < 1e-12, "{loss} vs {editor}");
        // without a ventilated gap all layers count, Rse 0,04 outside
        let b = Assembly::new(
            AssemblyUse::Roof,
            vec![
                Layer::new(LayerFunction::Insulation, Some(ids.1), 0.2),
                Layer::new(LayerFunction::Finish, Some(ids.2), 0.02),
            ],
        );
        let u = u_of_assembly(&m, &b, R_ROOF).unwrap();
        assert!((1.0 / u - (R_ROOF + 5.0 + 0.1)).abs() < 1e-12);
    }

    #[test]
    fn the_tables_of_the_standard() {
        assert_eq!(shield_e(0, Shielding::Moderate), 0.0);
        assert_eq!(shield_e(1, Shielding::Moderate), 0.02);
        assert_eq!(shield_e(3, Shielding::None), 0.05);
        assert_eq!(
            (height_eps(5.0), height_eps(20.0), height_eps(40.0)),
            (1.0, 1.2, 1.5)
        );
        assert_eq!(room_use("Kúpeľňa").temp, 24.0);
        assert_eq!(room_use("Bathroom").flow, Some(90.0));
        assert_eq!(room_use("Chodba").temp, 15.0);
        assert_eq!(room_use("Garage").temp, 5.0);
        assert_eq!(room_use("Obývacia izba"), room_use("Bedroom"));
        assert_eq!(room_use("").ach, Some(0.5));
    }

    fn house() -> Model {
        with_test_tables(test_house())
    }

    #[test]
    fn the_fans_air_comes_in_through_the_envelope() {
        let m = house();
        let off = building(
            &m,
            &Opts {
                exhaust_fans: false,
                ..Opts::default()
            },
        );
        let on = building(
            &m,
            &Opts {
                exhaust_fans: true,
                ..Opts::default()
            },
        );
        // without fans the bathroom has max(q_v,env,i; q_v,min,i) (14)
        let bath = |b: &BuildingLoss| b.rooms.iter().find(|r| r.number == "1.01").unwrap().clone();
        let (b0, b1) = (bath(&off), bath(&on));
        let q_min = 0.5 * b0.volume;
        assert!((b0.phi_v - 0.3 * b0.v_inf.max(q_min) * (24.0 + 11.0)).abs() < 1e-9);
        // with them their 90 m³/h comes in through the envelope (24, 19)
        // besides the infiltration q_v,inf-add,z, lowered by f_e,z < 1 (29)
        let sum = |b: &BuildingLoss| b.rooms.iter().map(|r| r.v_inf).sum::<f64>();
        assert!(sum(&on) >= 90.0 - 1e-9, "{}", sum(&on));
        assert!(sum(&on) != sum(&off));
        // its door opens to the living room (20 °C): 90 m³/h transfer air
        // (15), from outside only max(q_v,env,i; q_v,min,i − q_v,exh,i)
        assert_eq!((b1.v_transfer, b1.t_transfer), (90.0, Some(20.0)));
        let out = b1.v_inf.max(q_min - 90.0);
        let phi = 0.3 * (out * (24.0 + 11.0) + 90.0 * (24.0 - 20.0));
        assert!((b1.phi_v - phi).abs() < 1e-9);
    }

    #[test]
    fn an_unheated_room_has_no_loss_and_its_neighbour_loses_to_it() {
        let mut doc = creabim_core::Document::from_model(house());
        let bath = doc
            .model()
            .iter()
            .find(|e| matches!(&e.kind, ElementKind::Room(r) if r.number == "1.01"))
            .unwrap()
            .clone();
        let mut after = bath.clone();
        if let ElementKind::Room(r) = &mut after.kind {
            r.unheated = true;
            // its temperature known (annex D): f by table 7
            r.heated_to = Some(10.0);
        }
        doc.commit(creabim_core::Transaction::new("unheated").replace(bath, after))
            .unwrap();
        let m = doc.model().clone();
        let o = Opts::default();
        let b = building(&m, &o);
        assert!(b.rooms.iter().all(|r| r.number != "1.01"), "{b:#?}");
        let living = b.rooms.iter().find(|r| r.number == "1.02").unwrap();
        let to: Vec<&Item> = living
            .items
            .iter()
            .filter(|i| i.detail.contains("nevykurovaná"))
            .collect();
        assert!(!to.is_empty(), "{living:#?}");
        let f = (20.0 - 10.0) / (20.0 - o.te);
        for i in to {
            assert!((i.f - round3(f)).abs() < 1e-9, "{i:?}");
        }
    }

    #[test]
    fn the_sample_house_loses_heat_through_what_it_is_built_of() {
        let model = house();
        let o = Opts::default();
        let b = building(&model, &o);
        assert_eq!(b.rooms.len(), 2, "{b:#?}");
        for r in &b.rooms {
            assert!(r.area > 1.0 && r.volume > r.area, "{r:?}");
            assert!(r.phi_v > 0.0 && r.phi >= r.phi_v);
            // what is counted adds up
            let sum: f64 = r.items.iter().map(|i| i.phi).sum();
            assert!((sum - r.phi_t).abs() < 1e-6);
            for i in &r.items {
                let dt = r.ti - o.te;
                assert!((i.phi - i.area * i.u * i.f * dt).abs() < 1e-6, "{i:?}");
            }
        }
        assert!((b.phi - b.rooms.iter().map(|r| r.phi).sum::<f64>()).abs() < 1e-6);
        let (bath, living) = (&b.rooms[0], &b.rooms[1]);
        assert_eq!((bath.ti, living.ti), (24.0, 20.0));
        // the bathroom loses to the colder living room: f = 4 / 35
        let to = bath
            .items
            .iter()
            .find(|i| i.kind == "To the room")
            .expect("a colder room next door");
        assert!((to.f - 0.114).abs() < 1e-9 && to.detail.starts_with("1.02 Obývacia izba"));
        assert!(living.items.iter().all(|i| i.kind != "To the room"));
        assert!(bath.items.iter().any(|i| i.kind == "Outside wall"));
        assert!(living.items.iter().any(|i| i.kind == "Window"));
        // a bathroom is aired by 90 m³/h at least
        assert!(bath.v_min >= 90.0);
        // a colder design day loses more
        let colder = building(&model, &Opts { te: -15.0, ..o });
        assert!(colder.phi > b.phi);
    }

    /// A ceiling with a build-up (podhľad) over a room takes the roof's
    /// place, with the roof space's Ru of STN EN ISO 6946 table 9 added
    /// when one is picked and the table read (the value here is a test's,
    /// not the norm's).
    #[test]
    fn a_ceiling_with_a_build_up_counts_with_its_roof_space() {
        use creabim_core::{Assembly, AssemblyUse, Layer, LayerFunction, Transaction};
        let mut model = house();
        let mat = model
            .iter()
            .find(|e| matches!(e.kind, ElementKind::Material(_)))
            .unwrap()
            .id;
        let asm = Element::new(
            "Podhľad",
            ElementKind::Assembly(Assembly::new(
                AssemblyUse::Ceiling,
                vec![Layer::new(LayerFunction::Insulation, Some(mat), 0.2)],
            )),
        );
        let aid = asm.id;
        let mut tx = Transaction::new("t").insert(asm);
        let rooms: Vec<(ElementId, ElementId)> = model
            .iter()
            .filter_map(|e| match &e.kind {
                ElementKind::Room(r) => Some((e.id, r.level)),
                _ => None,
            })
            .collect();
        for (id, level) in rooms {
            let mut c = creabim_core::room::Ceiling::in_room(level, id, 2.5);
            c.assembly = Some(aid);
            c.thickness = 0.2;
            c.roof_space = Some("2".into());
            tx = tx.insert(Element::new("Ceiling", ElementKind::Ceiling(c)));
        }
        tx.apply(&mut model).unwrap();
        let o = Opts::default();
        let u0 = 1.0 / (R_ROOF + 0.2 / 0.5);
        let ceiling = |m: &Model| {
            building(m, &o).rooms[1]
                .items
                .iter()
                .find(|i| i.kind == "Ceiling")
                .cloned()
                .expect("the ceiling counted")
        };
        let c = ceiling(&model);
        let d_u = building(&model, &o).d_u;
        assert!((c.u - d_u - u0).abs() < 1e-9, "{c:?}");
        assert!(building(&model, &o).rooms[1]
            .items
            .iter()
            .all(|i| i.kind != "Roof"));
        // table 9 read: Ru added
        let mut info = model
            .project_info()
            .map(|(_, p)| p.clone())
            .unwrap_or_default();
        info.fire_params.extend(creabim_core::fireparams::parse(
            "#table roof_space\n#columns key\tru\ttext\n2\t0,5\ttest\n",
        ));
        creabim_core::project::set_project(&model, info)
            .apply(&mut model)
            .unwrap();
        let c = ceiling(&model);
        let d_u = building(&model, &o).d_u;
        assert!((c.u - d_u - 1.0 / (1.0 / u0 + 0.5)).abs() < 1e-9, "{c:?}");
        assert!(c.detail.ends_with("+ Ru 0,5"), "{c:?}");
    }

    #[test]
    fn shared_area_of_two_outlines() {
        let sq =
            |x: f64, y: f64, s: f64| polygon::rectangle(DVec2::new(x, y), DVec2::new(x + s, y + s));
        assert!((overlap_area(&sq(0.0, 0.0, 4.0), &sq(2.0, 2.0, 4.0)) - 4.0).abs() < 1e-9);
        assert!(overlap_area(&sq(0.0, 0.0, 1.0), &sq(5.0, 5.0, 1.0)) < 1e-12);
        let l = vec![
            DVec2::new(0.0, 0.0),
            DVec2::new(4.0, 0.0),
            DVec2::new(4.0, 2.0),
            DVec2::new(2.0, 2.0),
            DVec2::new(2.0, 4.0),
            DVec2::new(0.0, 4.0),
        ];
        assert!((overlap_area(&l, &sq(0.0, 0.0, 4.0)) - 12.0).abs() < 1e-9);
    }
}
