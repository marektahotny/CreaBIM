//! Underfloor heating, system A (the pipe in the screed) after STN EN
//! 1264-2, as PilonDesigner's `floorheat.ts`, taken from the floor the
//! room stands on (George 2026-11-27): the build-up under the room gives
//! the system board (its maker's pipes and raster), the screed over it
//! (its λE and the cover su over the pipe), RλB of the layers on the
//! screed and the insulation under the pipes for the loss downwards
//! (STN EN 1264-3: qu = (Ro·q + θi − θu) / Ru); the pipe is a UFH pipe of
//! the catalogue, by default the board maker's 16 × 2. The spacing is
//! chosen for the room's heat loss (STN EN 12831-1) from those the board
//! allows; the limit heat flux qG = 8.92 · (θF,max − θi)^1.1; loops of
//! 100 m at most; the flow, the loops' pressure losses and what to
//! throttle at the manifold.

use crate::heatloss::{self, RoomLoss};
use crate::pipe_types::{self, PipeType};
use creabim_core::assembly::{assembly_of, LayerFunction};
use creabim_core::catalogue::ufhmanifold::{Cabinet, ManifoldConfig, Range};
use creabim_core::fixture;
use creabim_core::underfloor::Underfloor;
use creabim_core::{polygon, ElementId, ElementKind, Model};
use std::sync::OnceLock;

/// What the system is designed with.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Supply temperature, °C, and the drop σ, K.
    pub supply_c: f64,
    pub sigma_k: f64,
    /// The pipe: a type of the catalogue for underfloor heating and its
    /// outside diameter, mm; none takes the system board maker's 16 × 2.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pipe: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pipe_mm: Option<f64>,
    /// The manifolds' range, none for the board maker's
    /// ([`Range::for_pipe`]); its cabinet and whether a mixing set goes in
    /// it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub range: Option<Range>,
    pub cabinet: Cabinet,
    pub mixing: bool,
    /// The storeys whose manifold's supply and return come in on the
    /// right as one faces it; the others' on the left (George 2026-11-30).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub connect_right: Vec<ElementId>,
    /// The radiators fed from the manifold of their storey, through the
    /// floor's insulation layer (George 2026-11-27).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub radiators: Vec<ElementId>,
    /// Those of them on an outlet of their own; the rest of a storey's
    /// share one outlet, a branch running from one to the next (George
    /// 2026-11-28: an outlet more only when added by hand).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub own_outlet: Vec<ElementId>,
    /// The radiators' supply and return, °C.
    pub radiator_supply_c: f64,
    pub radiator_return_c: f64,
    /// The insulation the distribution pipes get.
    pub insulation: crate::pipeinsul::Product,
    /// With the maker's regulation: a thermal actuator on every loop, a
    /// thermostat in every room, the wiring centre.
    pub regulation: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            supply_c: 35.0,
            sigma_k: 5.0,
            pipe: None,
            pipe_mm: None,
            range: None,
            cabinet: Cabinet::Flush,
            mixing: false,
            connect_right: vec![],
            radiators: vec![],
            own_outlet: vec![],
            radiator_supply_c: crate::heating::HeatSettings::default().supply_c,
            radiator_return_c: crate::heating::HeatSettings::default().return_c,
            insulation: crate::pipeinsul::Product::default(),
            regulation: false,
        }
    }
}

/// The spacings pipes are laid at with no board that says otherwise, m.
pub const SPACINGS: [f64; 5] = [0.1, 0.15, 0.2, 0.25, 0.3];
/// The pipe with no board and none picked: PE-Xa 16 × 2.
pub const PIPE_OUTER_MM: f64 = 16.0;
pub const MAX_LOOP_M: f64 = 100.0;
/// With no build-up under the room: the share lost downwards, 45 mm of
/// screed of λ 1.2 over the pipe (as before).
const DOWN_FACTOR: f64 = 1.1;
const SU_DEFAULT: f64 = 0.045;
const LAMBDA_E_DEFAULT: f64 = 1.2;
/// The finish's RλB with neither a build-up nor a finish named.
const FINISH_R_DEFAULT: f64 = 0.1;
/// A loop's local losses (bends, the manifold).
const LOCAL_FACTOR: f64 = 1.3;
/// The manifold's, valves' and source's loss on the pump, kPa.
pub const MANIFOLD_KPA: f64 = 5.0;
/// The floor laid with pipes (edge strips, furniture).
const AREA_FACTOR: f64 = 0.9;
/// The heat transfer coefficient at the floor's surface, W/(m²K)
/// (STN EN 1264-2: 10.8).
const ALPHA: f64 = 10.8;

/// What a system board's maker sheet allows (the `ufh` of
/// `sk-ufh-boards.json`).
#[derive(Clone, Debug, Default, PartialEq, serde::Deserialize)]
#[serde(default)]
pub struct BoardSpec {
    /// The pipes' outside diameters it holds, mm.
    pub pipe_mm: Option<[f64; 2]>,
    /// The raster pipes are laid at multiples of, mm.
    pub raster_mm: Option<f64>,
    /// Or the spacings it is made for, mm.
    pub spacings_mm: Vec<f64>,
    /// "A": the pipe in the screed; "B": a dry system under a dry screed.
    pub system: String,
    /// The pipe's least bending radius its maker gives, in pipe outside
    /// diameters (5 for 5 × Da).
    pub bend_d: Option<f64>,
    /// How far the coil keeps off the walls, mm, as the maker asks.
    pub wall_mm: Option<f64>,
    /// The lines printed on a flat board to lay by, mm apart.
    pub guide_mm: Option<f64>,
}

#[derive(serde::Deserialize)]
struct BoardRow {
    name: String,
    #[serde(default)]
    maker: String,
    #[serde(default)]
    ufh: Option<BoardSpec>,
}

#[derive(serde::Deserialize)]
struct Boards {
    materials: Vec<BoardRow>,
}

fn boards() -> &'static [BoardRow] {
    static ALL: OnceLock<Vec<BoardRow>> = OnceLock::new();
    ALL.get_or_init(|| {
        serde_json::from_str::<Boards>(include_str!("../../creabim-core/data/sk-ufh-boards.json"))
            .map(|b| b.materials)
            .unwrap_or_default()
    })
}

/// The maker and the sheet's data of the system board named so.
pub fn board_spec(name: &str) -> Option<(&'static str, &'static BoardSpec)> {
    boards()
        .iter()
        .find(|b| b.name.trim() == name.trim())
        .and_then(|b| b.ufh.as_ref().map(|u| (b.maker.as_str(), u)))
}

impl BoardSpec {
    /// The spacings it can be laid at, m: those it is made for, or the
    /// multiples of its raster (or its printed lines) within the range STN EN 1264-2's basic
    /// characteristic holds for, 0,050 ≤ T ≤ 0,375 m (George 2026-11-28:
    /// not 130–260 mm alone).
    pub fn spacings(&self) -> Vec<f64> {
        if !self.spacings_mm.is_empty() {
            return self.spacings_mm.iter().map(|v| v / 1000.0).collect();
        }
        // a flat board with clips at any spacing: by the lines printed on
        // it (Wavin ROLLER 50 mm, REFLEX ULTRA 100 mm)
        match self.raster_mm.or(self.guide_mm).filter(|r| *r > 0.0) {
            Some(r) => (1..=20)
                .map(|k| k as f64 * r)
                .filter(|v| (50.0 - 1e-6..=375.0 + 1e-6).contains(v))
                .map(|v| v / 1000.0)
                .collect(),
            None => SPACINGS.to_vec(),
        }
    }
}

/// The floor's build-up a room stands on, as the calculation reads it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FloorBuild {
    pub assembly: String,
    /// The system board's material, its maker and its sheet's data.
    pub board: Option<String>,
    pub maker: String,
    pub spec: BoardSpec,
    /// The screed the pipes lie in: its name, thickness, m, and λE.
    pub screed: String,
    pub screed_t: f64,
    pub lambda_e: f64,
    /// The layers on the screed (the finish) and their RλB, m²K/W.
    pub finish: Vec<String>,
    pub finish_r: f64,
    /// The floor's top layer: its material and thickness, m.
    pub top: Option<(String, f64)>,
    /// The layers under the pipes, the board's first, and their R, m²K/W.
    pub under: Vec<String>,
    pub r_under: f64,
    /// The floor's top over its storey, m; how deep under it the board's
    /// top is (the screed's underside where there is no board), and the
    /// board's thickness, m: where the pipes lie.
    pub top_z: f64,
    pub above_board: f64,
    pub board_t: f64,
}

/// The layer's R, m²K/W, and the material's name; none with no λ.
fn layer_r(model: &Model, l: &creabim_core::assembly::Layer) -> Option<(f64, String)> {
    let Some(m) = l.material else {
        return Some((0.18, String::new()));
    };
    let e = model.get(m)?;
    let ElementKind::Material(mat) = &e.kind else {
        return None;
    };
    let lam = mat.lambda.filter(|x| *x > 0.0)?;
    Some((l.thickness / lam, e.name.clone()))
}

fn material_of(
    model: &Model,
    l: &creabim_core::assembly::Layer,
) -> Option<(String, String, Option<f64>)> {
    let e = model.get(l.material?)?;
    let ElementKind::Material(m) = &e.kind else {
        return None;
    };
    Some((e.name.clone(), m.category.clone(), m.lambda))
}

/// The build-up of the floor slab under the room's point `at` on its
/// level (as the heat loss finds it), read for underfloor heating.
pub fn floor_build(model: &Model, level: ElementId, at: glam::DVec2) -> Option<FloorBuild> {
    let slab = model.iter().find(|e| {
        matches!(&e.kind, ElementKind::Slab(s)
            if s.level == level && s.boundary.len() > 2 && polygon::contains(&s.boundary, at))
    })?;
    let (ae, asm) = assembly_of(model, slab)?;
    let ls = &asm.layers;
    let mut out = FloorBuild {
        assembly: ae.name.clone(),
        lambda_e: LAMBDA_E_DEFAULT,
        top: ls
            .iter()
            .find(|l| l.thickness > 0.0)
            .and_then(|l| Some((material_of(model, l)?.0, l.thickness))),
        ..FloorBuild::default()
    };
    // the system board, from the top
    let b = ls
        .iter()
        .position(|l| material_of(model, l).is_some_and(|(_, c, _)| c == "system-board"));
    // the screed: the substrate over the board, or the top one
    let s = match b {
        Some(b) => (0..b)
            .rev()
            .find(|i| ls[*i].function == LayerFunction::Substrate && ls[*i].thickness >= 0.02),
        None => ls
            .iter()
            .position(|l| l.function == LayerFunction::Substrate && l.thickness >= 0.02),
    };
    if let ElementKind::Slab(sl) = &slab.kind {
        out.top_z = sl.top_offset;
    }
    let depth = |n: usize| ls[..n].iter().map(|l| l.thickness.max(0.0)).sum::<f64>();
    out.above_board = match (b, s) {
        (Some(b), _) => depth(b),
        (None, Some(s)) => depth(s + 1),
        _ => 0.0,
    };
    out.board_t = b.map_or(0.0, |b| ls[b].thickness.max(0.0));
    if let Some(b) = b {
        let (name, _, _) = material_of(model, &ls[b]).unwrap_or_default();
        if let Some((maker, spec)) = board_spec(&name) {
            out.maker = maker.to_string();
            out.spec = spec.clone();
        }
        out.board = Some(name);
    }
    if let Some(s) = s {
        let (name, _, lam) = material_of(model, &ls[s]).unwrap_or_default();
        out.screed = name;
        out.screed_t = ls[s].thickness;
        if let Some(l) = lam.filter(|x| *x > 0.0) {
            out.lambda_e = l;
        }
        for l in &ls[..s] {
            if l.thickness <= 0.0 {
                continue;
            }
            if let Some((r, n)) = layer_r(model, l) {
                out.finish_r += r;
                out.finish.push(n);
            }
        }
    }
    // under the pipes: from the board down, else from under the screed
    let from = b.or(s.map(|s| s + 1));
    if let Some(from) = from {
        for l in &ls[from..] {
            if l.thickness <= 0.0 {
                continue;
            }
            if let Some((r, n)) = layer_r(model, l) {
                out.r_under += r;
                out.under.push(n);
            }
        }
    }
    Some(out)
}

/// RλB of a floor finish, m²K/W, from its description (STN EN 1264-2:
/// usually 0.0 to 0.15): for a room with no build-up under it.
pub fn finish_r(finish: &str) -> f64 {
    let f = finish.to_lowercase();
    let has = |keys: &[&str]| keys.iter().any(|k| f.contains(k));
    if has(&[
        "dlažb", "dlazb", "kame", "keram", "epox", "liaty", "tile", "stone", "ceramic",
    ]) {
        0.02
    } else if has(&["vinyl", "pvc"]) {
        0.05
    } else if has(&["lamin"]) {
        0.08
    } else if has(&["drev", "parket", "wood", "parquet", "timber"]) {
        0.1
    } else if has(&["kober", "carpet"]) {
        0.15
    } else {
        FINISH_R_DEFAULT
    }
}

/// The equivalent coefficient KH, W/(m²K): q = KH · ΔθH (STN EN 1264-2,
/// system A: aB with the screed's λE, aT by RλB, aD^mD by the pipe's
/// outside diameter d, m; the cover's au^mu is left at 1 until its table
/// is in the norm's parameter file).
pub fn k_h(t: f64, r: f64, lambda_e: f64, d: f64) -> f64 {
    let a_b = (1.0 / ALPHA + 0.045 / 1.0) / (1.0 / ALPHA + 0.045 / lambda_e + r);
    let a_t = if r <= 0.0 {
        1.23
    } else if r <= 0.05 {
        1.23 - 0.042 * r / 0.05
    } else if r <= 0.1 {
        1.188 - 0.032 * (r - 0.05) / 0.05
    } else {
        1.156 - 0.022 * (r - 0.1).min(0.05) / 0.05
    };
    let m_t = 1.0 - t / 0.075;
    let (a_d, m_d): (f64, f64) = (1.03, 250.0 * (d - 0.02));
    6.7 * a_b * a_t.powf(m_t) * a_d.powf(m_d)
}

/// The logarithmic temperature difference ΔθH.
pub fn d_theta_h(supply: f64, ret: f64, ti: f64) -> f64 {
    (supply - ret) / ((supply - ti) / (ret - ti)).ln()
}

/// The edge zone's limit with no norm tables loaded (θF,max 35 °C).
fn q_limit_edge(ti: f64) -> f64 {
    8.92 * (35.0 - ti).max(0.0).powf(1.1)
}

/// The floor's mean surface temperature, °C, giving `q` W/m² to a room
/// at `ti` (STN EN 1264-2, the basic characteristic q = 8,92 · (θF,m −
/// θi)^1,1).
pub fn surface_c(ti: f64, q: f64) -> f64 {
    ti + (q.max(0.0) / 8.92).powf(1.0 / 1.1)
}

/// The limit heat flux qG, W/m² (θF,max 29 °C where people stay, 33 °C
/// in a bathroom).
pub fn q_limit(ti: f64, bath: bool) -> f64 {
    8.92 * (if bath { 33.0 } else { 29.0 } - ti).max(0.0).powf(1.1)
}

/// What is not as it should be in a room's floor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Note {
    /// No slab with a build-up under the room: the defaults are used.
    NoBuildUp,
    /// The build-up has no system board.
    NoBoard,
    /// The pipe is not one the board holds.
    PipeNotForBoard,
    /// The room's own spacing is not one the board allows.
    SpacingNotForBoard,
    /// A dry system: system A's characteristic does not hold for it.
    DrySystem,
    /// The cover over the pipe is less than the pipe's diameter.
    ThinCover,
    /// The layers under the pipes resist less than STN EN 1264-4 asks.
    InsulationThin,
    /// A 180° bend between neighbouring pipes (a meander, an edge zone's
    /// serpentine) is tighter than the maker's least bending radius.
    BendTight,
}

impl Note {
    pub fn text(self) -> &'static str {
        match self {
            Note::NoBuildUp => "No floor build-up under the room: 45 mm of screed, RλB of the floor finish and 10 % downwards are assumed",
            Note::NoBoard => "The floor build-up has no underfloor heating system board",
            Note::PipeNotForBoard => "The pipe is not one the system board holds",
            Note::SpacingNotForBoard => "The spacing is not one the system board allows",
            Note::DrySystem => "A dry system: the characteristic of system A does not hold for it",
            Note::ThinCover => "The screed over the pipe is thinner than the pipe",
            Note::InsulationThin => "The layers under the pipes resist less than STN EN 1264-4, table 1 asks (Rλ,ins)",
            Note::BendTight => "The 180° bends between neighbouring pipes are tighter than the least bending radius the maker gives",
        }
    }
}

/// The pipe the system is laid of.
#[derive(Clone, Debug, PartialEq)]
pub struct Pipe {
    pub id: String,
    pub name: String,
    pub segment: String,
    pub code: String,
    pub outer_mm: f64,
    pub inner_mm: f64,
    pub roughness_mm: f64,
}

/// The catalogue's pipes for underfloor heating (STN EN 1264).
pub fn ufh_pipes() -> impl Iterator<Item = &'static PipeType> {
    pipe_types::all()
        .iter()
        .filter(|t| t.standards.contains("1264") && !t.sizes.is_empty())
}

fn pipe_of(t: &PipeType, outer: f64) -> Option<Pipe> {
    let z = t.closest_outer(outer)?;
    Some(Pipe {
        id: t.id.clone(),
        name: t.name.clone(),
        segment: z
            .segment
            .clone()
            .unwrap_or_else(|| format!("{} x {}", z.outer_mm, (z.outer_mm - z.inner_mm) / 2.0)),
        code: z.code.clone().unwrap_or_default(),
        outer_mm: z.outer_mm,
        inner_mm: z.inner_mm,
        roughness_mm: t.roughness_mm,
    })
}

/// The pipe picked, else the board maker's UFH pipe 16 × 2 (HERZ: HERZ
/// plasthliník for UFH, Wavin: PE-RT/EVOH), else PE-Xa 16 × 2.
pub fn pipe(s: &Settings, maker: &str) -> Pipe {
    if let Some(p) = s
        .pipe
        .as_deref()
        .and_then(pipe_types::by_id)
        .and_then(|t| pipe_of(t, s.pipe_mm.unwrap_or(PIPE_OUTER_MM)))
    {
        return p;
    }
    let id = match maker {
        "HERZ" => "HERZFH",
        "Wavin" => "WFHE",
        _ => "PEX",
    };
    pipe_types::by_id(id)
        .and_then(|t| pipe_of(t, PIPE_OUTER_MM))
        .unwrap_or(Pipe {
            id: "PEX".into(),
            name: "PE-Xa".into(),
            segment: "16 x 2".into(),
            code: String::new(),
            outer_mm: 16.0,
            inner_mm: 12.0,
            roughness_mm: 0.007,
        })
}

/// The rooms with underfloor heating open to each other (a room
/// separator on their common edge, no wall) taken as one space: each
/// knows the others, and the space's loss and what its floors give.
fn open_spaces(model: &Model, rooms: &[heatloss::RoomAt<'_>], designs: &mut [RoomDesign]) {
    use creabim_core::ElementKind;
    let seps: Vec<(ElementId, glam::DVec2, glam::DVec2)> = model
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::RoomSeparator(s) => Some((s.level, s.a, s.b)),
            _ => None,
        })
        .collect();
    if seps.is_empty() {
        return;
    }
    let near = |o: &[glam::DVec2], p: glam::DVec2| {
        (0..o.len()).any(|i| {
            let (a, b) = (o[i], o[(i + 1) % o.len()]);
            let d = b - a;
            let t = ((p - a).dot(d) / d.length_squared().max(1e-12)).clamp(0.0, 1.0);
            (a + d * t).distance(p) < 0.05
        })
    };
    let on: Vec<(usize, ElementId, ElementId, Vec<glam::DVec2>)> = designs
        .iter()
        .enumerate()
        .filter(|(_, x)| x.on)
        .filter_map(|(i, x)| {
            let r = rooms.iter().find(|r| r.e.id == x.id)?;
            Some((i, x.id, r.level, r.shape.outline.clone()))
        })
        .collect();
    // which open to which, joined into spaces
    let mut group: Vec<usize> = (0..designs.len()).collect();
    fn root(g: &mut [usize], i: usize) -> usize {
        let mut i = i;
        while g[i] != i {
            g[i] = g[g[i]];
            i = g[i];
        }
        i
    }
    for (k, a) in on.iter().enumerate() {
        for b in &on[k + 1..] {
            if a.2 != b.2 {
                continue;
            }
            let open = seps.iter().any(|(lv, p, q)| {
                *lv == a.2
                    && p.distance(*q) > 0.3
                    && [*p, (*p + *q) / 2.0, *q]
                        .iter()
                        .all(|m| near(&a.3, *m) && near(&b.3, *m))
            });
            if open {
                designs[a.0].open_to.push(b.1);
                designs[b.0].open_to.push(a.1);
                let (ra, rb) = (root(&mut group, a.0), root(&mut group, b.0));
                group[ra] = rb;
            }
        }
    }
    let mut totals: std::collections::HashMap<usize, (f64, f64)> = Default::default();
    for (i, x) in designs.iter().enumerate().filter(|(_, x)| x.on) {
        let r = root(&mut group, i);
        let t = totals.entry(r).or_default();
        t.0 += x.phi;
        t.1 += x.covered + x.radiators_w;
    }
    for (i, x) in designs.iter_mut().enumerate() {
        if !x.on || x.open_to.is_empty() {
            continue;
        }
        let r = root(&mut group, i);
        if let Some((phi, covered)) = totals.get(&r) {
            x.space_phi = *phi;
            x.space_covered = *covered;
        }
    }
}

/// A room's underfloor heating designed.
#[derive(Clone, Debug, PartialEq)]
pub struct RoomDesign {
    pub id: ElementId,
    pub number: String,
    pub name: String,
    /// The room's design temperature, °C.
    pub ti: f64,
    /// The room's heat loss, W.
    pub phi: f64,
    /// The floor laid with pipes, m².
    pub area: f64,
    /// The heat flux needed and given, W/m², and the limit.
    pub q_req: f64,
    pub q: f64,
    pub q_limit: f64,
    /// The spacing, m; `manual` when the room's own was kept; those the
    /// board allows.
    pub spacing: f64,
    pub manual: bool,
    pub spacings: Vec<f64>,
    pub finish_r: f64,
    /// The build-up under the room, none when there is none.
    pub floor: Option<FloorBuild>,
    /// The cover over the pipe su, m, and the screed's λE.
    pub su: f64,
    pub lambda_e: f64,
    /// Upwards Ro and downwards Ru, m²K/W, the temperature under the
    /// floor θu, °C, and the flux lost downwards qu, W/m² (STN EN 1264-3).
    pub r_up: f64,
    pub r_down: Option<f64>,
    pub theta_u: f64,
    pub q_down: f64,
    pub notes: Vec<Note>,
    /// The tightest 180° bend's radius and the least the maker allows, m.
    pub bend: Option<(f64, f64)>,
    /// How far the coil keeps off the walls, m, as the board's maker asks.
    pub wall: Option<f64>,
    /// The room's underfloor heating in the model.
    pub ufh: Option<Underfloor>,
    /// Its edge zones' area, m², spacing, m, and flux, W/m²; the places of
    /// reduced output's area, m², and the output they take off, W.
    pub edge_area: f64,
    pub edge_spacing: Option<f64>,
    pub q_edge: f64,
    /// The floor's mean surface temperature θF,m, °C, where people stay
    /// (or in the bathroom) and in the edge zones (0 with none), and the
    /// most each may be, θF,max (STN EN 1264-2: q = 8,92 · (θF,m −
    /// θi)^1,1; George 2026-11-28: "nekontrolujeme teplotu podlahy").
    pub theta_f: f64,
    pub theta_f_max: f64,
    pub theta_f_edge: f64,
    pub theta_f_edge_max: f64,
    pub reduced_area: f64,
    pub reduced_w: f64,
    /// The holes' area, m²: the board with no pipe in it.
    pub hole_area: f64,
    /// What the floor gives, W.
    pub covered: f64,
    /// What the radiators fed from the manifold give in the room, at
    /// their temperatures, W: with the floor they cover its loss.
    pub radiators_w: f64,
    pub loops: u32,
    /// A loop's length with its way from the manifold and back, m.
    pub loop_len: f64,
    /// The way from the manifold, m (0 with none on the storey).
    pub feed: f64,
    /// A loop's flow, l/s, and loss, kPa.
    pub flow_ls: f64,
    pub dp_kpa: f64,
    /// The floor covers the loss.
    pub ok: bool,
    /// The rooms with underfloor heating it is open to (a room separator
    /// between them, no wall): one space, its loss and what its floors
    /// give together, W (George 2026-11-28: the kitchen open to the
    /// living room). Alone, its own.
    pub open_to: Vec<ElementId>,
    pub space_phi: f64,
    pub space_covered: f64,
    /// The room has it in the model.
    pub on: bool,
    /// Along its walls, m (the edge strip).
    pub perimeter: f64,
    /// Its doorways: the joints in the screed (Wavin handbook p. 42).
    pub doors: Vec<Doorway>,
    /// The doorway its loops leave by to the manifold.
    pub door: Option<ElementId>,
    /// The way from the manifold: the doorways crossed and the rooms
    /// passed through.
    pub route: Option<crate::ufhroute::Route>,
    /// A room with no loop of its own: the loops' pipes passing through
    /// it, their length (supply and return), m, and what they give, W;
    /// more than its loss and they are to be insulated there (George
    /// 2026-11-28: "ak ju prekuruje, treba izolovat potrubia").
    pub transit_len: f64,
    pub transit_w: f64,
    pub insulate: bool,
    /// Insulated there (George 2026-11-28: "turbolit alebo mirelon a
    /// hrúbka sa musí vypočítať"): the tube of the settings' product its
    /// thickness reckoned by vyhláška MH SR č. 14/2016 Z. z. as for any
    /// heating pipe; what the pipes give through it, W; and whether the
    /// tube's outer diameter goes into the screed.
    pub transit_tube: Option<crate::pipeinsul::Tube>,
    pub transit_ins_w: f64,
    pub tube_fits: bool,
    /// The spiral laid off a loop's return to heat it.
    pub spiral: Option<ReturnSpiral>,
    /// Each loop as laid, by its number from 0: its own spacing (George
    /// 2026-11-29), share of the floor, output, length, flow and loss.
    pub parts: Vec<LoopPart>,
}

/// One loop of a room.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LoopPart {
    pub spacing: f64,
    /// Its share of the room's floor, m², and what it gives, W.
    pub area: f64,
    pub covered: f64,
    /// Its flux, W/m², and the floor's mean surface temperature there, °C.
    pub q: f64,
    pub theta_f: f64,
    /// Its length with the way to it and back, m; its flow, l/s; its loss
    /// with the valve wide open, kPa.
    pub length: f64,
    pub flow_ls: f64,
    pub dp_kpa: f64,
}

/// A spiral laid off a loop's return into a room with no loop of its own,
/// to cover its loss (George 2026-11-28: "do ostatnych miestnosti ktore
/// nemaju podlahovy okruh spravi spiralu z niektorej spiatocky").
#[derive(Clone, Debug, PartialEq)]
pub struct ReturnSpiral {
    /// The room whose loop's return it is.
    pub host: ElementId,
    /// Its spacing, m; its length with the two leads to the return, m;
    /// what it gives, W.
    pub spacing: f64,
    pub length: f64,
    pub output_w: f64,
    /// Laid as one loop only: a ring of pipe inside the room this far in
    /// from its walls, m, this long, m, sized to the room's loss: a room
    /// heated off a return is not to be heated over (George 2026-11-30:
    /// "Nemozu byt predsa prekurovane o 611 %. daj roztec omnoho vacsiu,
    /// prejdi iba jednou sluckou"; "nech prekuruje napriklad o 110, 120 %
    /// to nevadi, ale nesmie to byt 200, 300 percent"); none where even a
    /// ring by the walls is short and the room is covered by a spiral.
    pub pass: Option<Pass>,
}

/// One loop off a return sized to the room's loss.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pass {
    /// Its pipe in the room, m.
    pub length: f64,
    /// The ring by the walls kept round where it comes in: this share of
    /// the room's depth and width (0 to 1); none for the whole ring.
    pub cut: Option<f64>,
    /// The ring by the walls with short meanders folded in from its side
    /// across from where it comes in, as long as the loss needs (where
    /// the ring alone is too short; George 2026-11-30: "nejaky kratky
    /// meander, ale zase podla vykonu"), else one ring.
    pub meander: bool,
}

/// The ring `inset` in from the walls of the field `o`, closed, with
/// `extra` m more of pipe folded in as narrow meanders `t` wide from one
/// of its sides, the farthest from `from` (where the pipes come in) that
/// takes them: each a U in and back out, `t` apart, all as deep, kept `t`
/// off every other side of the ring, so that in a room with a notch or a
/// hole cut out of it no meander runs into or across the ring (George
/// 2026-11-30: never a crossing). None when the ring isn't there or no
/// side's meanders can take `extra`.
pub fn meander_ring(
    o: &[glam::DVec2],
    inset: f64,
    from: glam::DVec2,
    extra: f64,
    t: f64,
) -> Option<Vec<glam::DVec2>> {
    use glam::DVec2;
    let ring = creabim_core::underfloor::inset_ring(o, inset)?;
    let n = ring.len();
    if n < 3 {
        return None;
    }
    if extra <= 1e-6 {
        return Some(ring);
    }
    let mid = |i: usize| (ring[i] + ring[(i + 1) % n]) / 2.0;
    // the sides long enough, the farthest from the way in first
    let mut sides: Vec<usize> = (0..n)
        .filter(|&i| ring[i].distance(ring[(i + 1) % n]) >= 3.0 * t)
        .collect();
    sides.sort_by(|&a, &b| mid(b).distance(from).total_cmp(&mid(a).distance(from)));
    for k in sides {
        let (a, b) = (ring[k], ring[(k + 1) % n]);
        let len = a.distance(b);
        let u = (b - a) / len;
        let mut nrm = u.perp();
        if !polygon::contains(&ring, mid(k) + nrm * 0.01) {
            nrm = -nrm;
        }
        // a meander's U keeps a spacing off every side but its own
        let clear = |pts: &[DVec2]| {
            pts.windows(2).all(|w| {
                (0..n).filter(|&j| j != k).all(|j| {
                    let (c, d) = (ring[j], ring[(j + 1) % n]);
                    !polygon::segments_cross(w[0], w[1], c, d)
                        && seg_gap(w[0], w[1], c, d) >= t - 1e-6
                })
            })
        };
        // as few meanders as take it, each a U t wide, t apart along the
        // side, nearest its middle where they fit
        let fit = ((len - t) / (2.0 * t)).floor() as usize;
        for count in 1..=fit {
            let h = extra / (2.0 * count as f64);
            if h <= t {
                break;
            }
            let span = (2 * count - 1) as f64 * t;
            let (lo, hi) = (t, len - t - span);
            if hi < lo - 1e-9 {
                break;
            }
            let hi = hi.max(lo);
            let centre = len / 2.0 - span / 2.0;
            let steps = ((hi - lo) / (t / 2.0)).floor() as usize;
            let mut starts: Vec<f64> = (0..=steps)
                .map(|i| lo + i as f64 * t / 2.0)
                .chain([centre.clamp(lo, hi)])
                .collect();
            starts.sort_by(|x, y| (x - centre).abs().total_cmp(&(y - centre).abs()));
            for start in starts {
                let us: Vec<[DVec2; 4]> = (0..count)
                    .map(|f| {
                        let s0 = start + f as f64 * 2.0 * t;
                        let p0 = a + u * s0;
                        let p1 = a + u * (s0 + t);
                        [p0, p0 + nrm * h, p1 + nrm * h, p1]
                    })
                    .collect();
                if !us.iter().all(|f| clear(f)) {
                    continue;
                }
                let mut pts: Vec<DVec2> = vec![];
                for (i, p) in ring.iter().enumerate() {
                    pts.push(*p);
                    if i == k {
                        for f in &us {
                            pts.extend(f);
                        }
                    }
                }
                if simple_ring(&pts) {
                    return Some(pts);
                }
            }
        }
    }
    None
}

/// The least distance between the segments `a`–`b` and `c`–`d` that
/// don't cross.
fn seg_gap(a: glam::DVec2, b: glam::DVec2, c: glam::DVec2, d: glam::DVec2) -> f64 {
    let to = |p: glam::DVec2, q: glam::DVec2, r: glam::DVec2| {
        let e = r - q;
        let l = e.length_squared();
        let s = if l < 1e-18 {
            0.0
        } else {
            ((p - q).dot(e) / l).clamp(0.0, 1.0)
        };
        p.distance(q + e * s)
    };
    to(a, c, d)
        .min(to(b, c, d))
        .min(to(c, a, b))
        .min(to(d, a, b))
}

/// Does the closed polyline `pts` run without crossing or touching
/// itself (but at its corners)?
pub fn simple_ring(pts: &[glam::DVec2]) -> bool {
    let n = pts.len();
    if n < 3 {
        return false;
    }
    for i in 0..n {
        let (a, b) = (pts[i], pts[(i + 1) % n]);
        if a.distance(b) < 1e-9 {
            continue;
        }
        for j in i + 1..n {
            // neighbours share a corner
            if j == i + 1 || (i == 0 && j == n - 1) {
                continue;
            }
            let (c, d) = (pts[j], pts[(j + 1) % n]);
            if polygon::segments_cross(a, b, c, d) {
                return false;
            }
        }
    }
    true
}

/// How far over its loss a room heated off a return may be heated by its
/// one loop (George 2026-11-30: 110, 120 % is fine, not 200, 300 %): the
/// ring is sized for the middle, 110 %.
pub const PASS_OVER: f64 = 1.2;

/// One loop in the field `o` as long as `need` m × the middle of 1 to
/// `over`: the ring by the walls cut short across the room on the side
/// it comes in from at `from` (George 2026-11-30, his sketch), or where
/// even the whole ring is too short, that ring with meanders `t` wide
/// folded in from its side across from `from`; none when they can't take
/// it.
pub fn ring_for(
    o: &[glam::DVec2],
    from: glam::DVec2,
    need: f64,
    over: f64,
    t: f64,
) -> Option<Pass> {
    use creabim_core::underfloor::{inset_ring, EDGE};
    let ring = inset_ring(o, EDGE)?;
    let outer = perimeter_of(&ring);
    let want = need * (1.0 + over) / 2.0;
    if outer < need {
        meander_ring(o, EDGE, from, want - outer, t)?;
        return Some(Pass {
            length: want,
            cut: None,
            meander: true,
        });
    }
    if outer <= want {
        return Some(Pass {
            length: outer,
            cut: None,
            meander: false,
        });
    }
    // smaller round the way in, shorter: halve the step to the length
    // wanted
    let dir = cut_dir(&ring, from);
    let len = |k: f64| {
        cut_ring(&ring, from, dir, k, t)
            .map(|r| perimeter_of(&r))
            .unwrap_or(0.0)
    };
    let (mut a, mut b) = (0.0, 1.0);
    for _ in 0..50 {
        let m = (a + b) / 2.0;
        if len(m) > want {
            b = m;
        } else {
            a = m;
        }
    }
    let l = len(b);
    (l > 0.0).then_some(Pass {
        length: l,
        cut: Some(b),
        meander: false,
    })
}

/// Into the room from `from`: square to the ring's side nearest it.
fn cut_dir(ring: &[glam::DVec2], from: glam::DVec2) -> glam::DVec2 {
    // square to the side nearest the way in, into the room
    let n = ring.len();
    let seg_d = |a: glam::DVec2, b: glam::DVec2| {
        let e = b - a;
        let k = ((from - a).dot(e) / e.length_squared().max(1e-12)).clamp(0.0, 1.0);
        from.distance(a + e * k)
    };
    let i = (0..n)
        .min_by(|&x, &y| {
            seg_d(ring[x], ring[(x + 1) % n]).total_cmp(&seg_d(ring[y], ring[(y + 1) % n]))
        })
        .unwrap_or(0);
    let (a, b) = (ring[i], ring[(i + 1) % n]);
    let mut dir = (b - a).normalize_or_zero().perp();
    if !polygon::contains(ring, (a + b) / 2.0 + dir * 0.01) {
        dir = -dir;
    }
    dir
}

/// The ring kept within the half-plane `f(p) ≥ 0`.
fn clip(ring: &[glam::DVec2], f: &dyn Fn(glam::DVec2) -> f64) -> Vec<glam::DVec2> {
    let n = ring.len();
    let mut out = vec![];
    for i in 0..n {
        let (p, q) = (ring[i], ring[(i + 1) % n]);
        let (fp, fq) = (f(p), f(q));
        if fp >= 0.0 {
            out.push(p);
        }
        if (fp >= 0.0) != (fq >= 0.0) {
            out.push(p + (q - p) * (fp / (fp - fq)));
        }
    }
    out
}

/// The ring kept near the way in at `from`: the share `k` (0 to 1) of
/// its depth into the room along `dir` and of its width either side,
/// at least a spacing `t` each.
fn cut_ring(
    ring: &[glam::DVec2],
    from: glam::DVec2,
    dir: glam::DVec2,
    k: f64,
    t: f64,
) -> Option<Vec<glam::DVec2>> {
    let along = |p: glam::DVec2| (p - from).dot(dir);
    let side = dir.perp();
    let across = |p: glam::DVec2| (p - from).dot(side);
    let near = ring.iter().map(|p| along(*p)).fold(f64::MAX, f64::min);
    let far = ring.iter().map(|p| along(*p)).fold(f64::MIN, f64::max);
    let left = ring.iter().map(|p| across(*p)).fold(f64::MAX, f64::min);
    let right = ring.iter().map(|p| across(*p)).fold(f64::MIN, f64::max);
    let depth = near + (t + k * (far - near - t)).min(far - near);
    // its width round the way in, as much each side as there is
    let half = |room: f64| (t / 2.0 + k * (room - t / 2.0).max(0.0)).min(room.max(0.0));
    let (l, r) = (half(-left), half(right));
    let mut out = clip(ring, &|p| depth - along(p));
    out = clip(&out, &|p| across(p) + l);
    out = clip(&out, &|p| r - across(p));
    // a ring with a notch clipped leaves spikes back along the cut where
    // its pieces met: those go, and one still crossing itself is none
    // (George 2026-11-30: never a crossing)
    let out = unspiked(out);
    (out.len() >= 3 && simple_ring(&out)).then_some(out)
}

/// The closed polyline `pts` without its repeated corners and spikes
/// (a corner the line turns straight back at) nor straight-through
/// corners.
fn unspiked(mut pts: Vec<glam::DVec2>) -> Vec<glam::DVec2> {
    loop {
        let n = pts.len();
        if n < 3 {
            return pts;
        }
        let bad = (0..n).find(|&i| {
            let (a, p, b) = (pts[(i + n - 1) % n], pts[i], pts[(i + 1) % n]);
            let (u, v) = (p - a, b - p);
            u.length() < 1e-6
                || v.length() < 1e-6
                || u.perp_dot(v).abs() <= 1e-9 * u.length().max(1.0) * v.length().max(1.0)
        });
        match bad {
            Some(i) => {
                pts.remove(i);
            }
            None => return pts,
        }
    }
}

/// The loop `pass` laid in the field `o`, closed, coming in at `from`;
/// meanders `t` wide.
pub fn pass_ring(
    o: &[glam::DVec2],
    from: glam::DVec2,
    pass: &Pass,
    t: f64,
) -> Option<Vec<glam::DVec2>> {
    use creabim_core::underfloor::{inset_ring, EDGE};
    let ring = inset_ring(o, EDGE)?;
    if pass.meander {
        return meander_ring(o, EDGE, from, pass.length - perimeter_of(&ring), t);
    }
    match pass.cut {
        Some(k) => cut_ring(&ring, from, cut_dir(&ring, from), k, t),
        None => Some(ring),
    }
}

/// The holes no coil off a return goes in of a room with no loop of its
/// own.
pub fn ufh_holes(model: &Model, id: ElementId) -> Vec<Vec<glam::DVec2>> {
    match model.get(id).map(|e| &e.kind) {
        Some(ElementKind::Room(r)) => r
            .ufh_holes
            .iter()
            .filter(|z| z.on && z.outline.len() > 2)
            .map(|z| z.outline.clone())
            .collect(),
        _ => vec![],
    }
}

/// The field a coil off a return is laid in: the room `outline` less
/// the `holes` along its walls.
pub fn return_field(outline: &[glam::DVec2], holes: &[Vec<glam::DVec2>]) -> Vec<glam::DVec2> {
    if holes.is_empty() {
        return outline.to_vec();
    }
    let hs: Vec<&[glam::DVec2]> = holes.iter().map(|h| &h[..]).collect();
    creabim_core::underfloor::square_less(outline, &hs)
        .filter(|r| r.len() >= 3)
        .unwrap_or_else(|| outline.to_vec())
}

/// The length of the polyline `pts` inside `outline`, m.
fn inside_len(pts: &[glam::DVec2], outline: &[glam::DVec2]) -> f64 {
    if outline.len() < 3 {
        return 0.0;
    }
    let mut len = 0.0;
    for w in pts.windows(2) {
        let l = w[0].distance(w[1]);
        let n = (l / 0.05).ceil().max(1.0) as usize;
        for k in 0..n {
            let m = w[0].lerp(w[1], (k as f64 + 0.5) / n as f64);
            if polygon::contains(outline, m) {
                len += l / n as f64;
            }
        }
    }
    len
}

/// The heat of a metre of pipe laid in a room's floor among others
/// `t` apart, W/(m·K) of water over the room: KH · T (STN EN 1264-2,
/// q = KH · ΔθH over the spacing T a pipe heats).
fn per_m(norm: Option<&crate::ufhnorm::Norm>, x: &RoomDesign, t: f64, d: f64) -> f64 {
    let kh = match norm {
        Some(n) => n.k_h(t, x.su, x.lambda_e, x.finish_r, d),
        None => k_h(t, x.finish_r, x.lambda_e, d),
    };
    kh * t
}

/// What the loops' pipes give the rooms with no loop they pass through,
/// and the spirals off their returns that heat such rooms where a main
/// route is drawn.
fn transit_and_spirals(
    model: &Model,
    s: &Settings,
    pipe: &Pipe,
    norm: Option<&crate::ufhnorm::Norm>,
    ways: &[Feeds],
    out: &mut [RoomDesign],
) {
    let d = pipe.outer_mm / 1000.0;
    let ret = s.supply_c - s.sigma_k;
    let outline = |id: ElementId| {
        ways.iter()
            .flat_map(|f| &f.rooms)
            .find(|r| r.0 == id)
            .map(|r| r.1.clone())
            .unwrap_or_default()
    };
    // the pipes side by side in the floor (heatplan's PITCH)
    let pitch = 0.05;
    let ons: Vec<(Vec<glam::DVec2>, f64)> = out
        .iter()
        .filter(|x| x.on)
        .filter_map(|x| Some((x.route.as_ref()?.points.clone(), x.loops as f64)))
        .collect();
    for x in out.iter_mut().filter(|x| !x.on) {
        let o = outline(x.id);
        let len: f64 = ons.iter().map(|(p, n)| inside_len(p, &o) * n).sum();
        x.transit_len = 2.0 * len;
        let k = per_m(norm, x, pitch, d);
        x.transit_w = len * k * ((s.supply_c - x.ti).max(0.0) + (ret - x.ti).max(0.0));
        x.insulate = x.transit_w > x.phi + 1e-6 && x.phi > 0.0;
        x.transit_tube = None;
        x.transit_ins_w = 0.0;
        x.tube_fits = true;
        if x.insulate {
            let rule = creabim_core::mep::heat_insulation_mm(pipe.inner_mm);
            if let Some(tube) = s.insulation.tube(pipe.outer_mm, rule, s.supply_c) {
                // through the tube and on through the floor (k a bare
                // pipe's), in series; λ at the tube's mean temperature
                let gives = |water: f64| {
                    let dt = (water - x.ti).max(0.0);
                    let tm = (water + x.ti) / 2.0;
                    let lam = s.insulation.lambda(tm, tube.wall_mm);
                    let dd = (pipe.outer_mm + 2.0 * tube.wall_mm as f64) / pipe.outer_mm;
                    let r = dd.ln() / (2.0 * std::f64::consts::PI * lam) + 1.0 / k.max(1e-9);
                    dt / r
                };
                x.transit_ins_w = len * (gives(s.supply_c) + gives(ret));
                let outer = (tube.inner_mm + 2 * tube.wall_mm) as f64 / 1000.0;
                x.tube_fits = x.floor.as_ref().is_none_or(|f| outer <= f.screed_t + 1e-6);
                x.transit_tube = Some(tube);
            }
        }
    }
    // the spirals: where a main route is drawn, into each room with no
    // loop that the pipes passing (uninsulated) and the radiators leave
    // short, off the return of a loop still running on past its doorway
    // on its side, the outermost there, so that its leads cross none
    for i in 0..out.len() {
        let x = &out[i];
        if x.on || x.area <= 0.0 {
            continue;
        }
        let Some(w) = x.route.as_ref() else { continue };
        let Some(f) = ways
            .iter()
            .find(|f| f.main.len() >= 2 && f.rooms.iter().any(|r| r.0 == x.id))
        else {
            continue;
        };
        // the rooms the main route runs through: the pipes passing are
        // what heats them, no spiral among them
        if w.points.len() < 2 || inside_len(&f.main, &outline(x.id)) > 0.0 {
            continue;
        }
        let have = x.radiators_w + if x.insulate { 0.0 } else { x.transit_w };
        let short = x.phi - have;
        if short <= x.phi * 0.02 {
            continue;
        }
        let (s0, side) = w.peel;
        let host = out
            .iter()
            .enumerate()
            .filter(|(_, h)| h.on && h.route.is_some())
            .filter_map(|(j, h)| {
                let (sh, sd) = h.route.as_ref()?.peel;
                (sh > s0 + 1e-6).then_some((j, sh, sd))
            })
            .min_by(|a, b| {
                let rank = |sd: f64| {
                    if sd == side {
                        0
                    } else if sd == 0.0 {
                        1
                    } else {
                        2
                    }
                };
                rank(a.2).cmp(&rank(b.2)).then(a.1.total_cmp(&b.1))
            })
            .or_else(|| {
                out.iter()
                    .enumerate()
                    .filter(|(_, h)| h.on && h.route.is_some())
                    .map(|(j, h)| (j, h.route.as_ref().map_or(0.0, |r| r.peel.0), 0.0))
                    .max_by(|a, b| a.1.total_cmp(&b.1))
            });
        let Some((j, _, _)) = host else { continue };
        // the leads off the main route to the room and back
        let lead = (w.length - s0).max(0.0);
        // its field: the room less the holes no coil goes in (George
        // 2026-11-30)
        let holes = ufh_holes(model, x.id);
        let o = return_field(&outline(x.id), &holes);
        let area = (x.area
            - holes
                .iter()
                .map(|h| polygon::signed_area2(h).abs() / 2.0)
                .sum::<f64>())
        .max(0.0);
        if area <= 1e-6 {
            continue;
        }
        // the return's water, nearly its own all the way
        let dt = (ret - x.ti).max(0.0);
        let gives = |t: f64| {
            let kh = match norm {
                Some(n) => n.k_h(t, x.su, x.lambda_e, x.finish_r, d),
                None => k_h(t, x.finish_r, x.lambda_e, d),
            };
            let q = kh * dt;
            (if x.q_limit > 0.0 { q.min(x.q_limit) } else { q }) * area
        };
        // one loop at the widest spacing, as long as the loss needs: what
        // a metre of it gives (q = KH · ΔθH over the spacing T it heats,
        // STN EN 1264-2), up to once round the room by its walls
        let widest = x.spacings.last().copied().unwrap_or(0.1);
        let per_metre = gives(widest) / area.max(1e-9) * widest;
        let one = (per_metre > 1e-9)
            .then(|| {
                ring_for(
                    &o,
                    w.points.last().copied().unwrap_or_default(),
                    short / per_metre,
                    PASS_OVER,
                    widest,
                )
            })
            .flatten();
        let (t, output, length, pass) = match one {
            Some(p) => (widest, p.length * per_metre, p.length + 2.0 * lead, Some(p)),
            _ => {
                let t = x
                    .spacings
                    .iter()
                    .rev()
                    .copied()
                    .find(|t| gives(*t) >= short)
                    .unwrap_or(x.spacings.first().copied().unwrap_or(0.1));
                (t, gives(t), area / t + 2.0 * lead, None)
            }
        };
        let host_id = out[j].id;
        out[i].spiral = Some(ReturnSpiral {
            host: host_id,
            spacing: t,
            length,
            output_w: output,
            pass,
        });
        let h = &mut out[j];
        h.loop_len += length;
        for p in h.parts.iter_mut() {
            p.length += length;
            p.dp_kpa = loop_loss(pipe, p.flow_ls, p.length);
        }
        h.dp_kpa = h
            .parts
            .iter()
            .map(|p| p.dp_kpa)
            .fold(loop_loss(pipe, h.flow_ls, h.loop_len), f64::max);
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Doorway {
    pub id: ElementId,
    pub at: glam::DVec2,
    pub width: f64,
}

/// A circuit of a manifold balanced: a loop or a radiator's outlet.
#[derive(Clone, Debug, PartialEq)]
pub struct Circuit {
    /// The room's number (and the loop's ordinal of several).
    pub label: String,
    /// The room or the radiator.
    pub id: ElementId,
    pub radiator: bool,
    pub flow_ls: f64,
    /// The pipe's loss there and back, kPa.
    pub dp_pipe_kpa: f64,
    /// The valve's presetting (turns) and its kv, by the maker's table.
    pub preset: Option<&'static str>,
    pub kv: Option<f64>,
    /// What the valve takes at its presetting, kPa.
    pub dp_valve_kpa: f64,
    /// Above what the flowmeter shows.
    pub over_flowmeter: bool,
    /// The index circuit: wide open.
    pub index: bool,
    /// Even the smallest presetting throttles too little.
    pub under: bool,
}

impl Circuit {
    /// The flow to set on its flowmeter, l/min.
    pub fn flow_lmin(&self) -> f64 {
        self.flow_ls * 60.0
    }
}

impl RoomDesign {
    /// The room's underfloor heating as designed, keeping how it is
    /// laid and its zones.
    /// All its loops' pipe, m.
    pub fn pipe_m(&self) -> f64 {
        match self.parts.len() == self.loops as usize && !self.parts.is_empty() {
            true => self.parts.iter().map(|p| p.length).sum(),
            false => self.loop_len * self.loops as f64,
        }
    }

    pub fn underfloor(&self, own_r: Option<f64>) -> Underfloor {
        Underfloor {
            spacing: self.spacing,
            loops: self.loops,
            finish_r: own_r,
            ..self.ufh.clone().unwrap_or_default()
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Design {
    /// Every room, those with underfloor heating marked `on`.
    pub rooms: Vec<RoomDesign>,
    /// The pipe laid.
    pub pipe: Option<Pipe>,
    /// Of the rooms that have it: the output, kW; the manifold's flow,
    /// l/s; the worst loop's loss and the pump's head, kPa.
    pub output_kw: f64,
    pub flow_ls: f64,
    pub critical_kpa: f64,
    pub head_kpa: f64,
    pub loops: u32,
    /// No manifold stands in the model.
    pub no_manifold: bool,
    /// A manifold for each storey with underfloor heating.
    pub manifolds: Vec<ManifoldDesign>,
    /// With the maker's regulation (actuators, thermostats).
    pub regulation: bool,
    /// Calculated from the tables of STN EN 1264-2 (else approximated).
    pub norm: bool,
}

/// The maker's pipe for distribution (from the source to the manifold,
/// from the manifold to the radiators): HERZ PipeFix, Wavin Tigris K5;
/// PEX-AL-PEX for another maker.
pub fn distribution_type(maker: &str) -> &'static str {
    let m = maker.to_lowercase();
    if m.contains("wavin") {
        "WTIGK"
    } else if m.contains("herz") {
        "HERZ"
    } else {
        "PEXAL"
    }
}

/// A distribution pipe sized for its flow.
#[derive(Clone, Debug, PartialEq)]
pub struct SizedPipe {
    pub pipe: Pipe,
    /// Its flow, l/s, velocity, m/s, and loss by friction, Pa/m.
    pub flow_ls: f64,
    pub velocity: f64,
    pub r_pa_m: f64,
    /// Its heat insulation, mm at λ 0,035 (as a heating pipe of the
    /// services), and the maker's tube that does as well.
    pub insulation_mm: f64,
    pub tube: Option<crate::pipeinsul::Tube>,
}

/// The smallest size of the type `id` that carries `flow_ls` at
/// `vmax` m/s and `rmax` Pa/m at most (the rules of the radiators'
/// heating, [`crate::heating::HeatSettings`]); the biggest when none does.
pub fn size_pipe(id: &str, flow_ls: f64, vmax: f64, rmax: f64, temp_c: f64) -> Option<SizedPipe> {
    let t = pipe_types::by_id(id)?;
    let hs = crate::heating::HeatSettings::default();
    let fluid = crate::fluid::Fluid::water(temp_c);
    let k = t.roughness_mm / 1000.0;
    let fits = |inner: f64| {
        let d = inner / 1000.0;
        crate::hydraulics::velocity(flow_ls, d) <= vmax
            && crate::hydraulics::r(flow_ls, d, k, &fluid) <= rmax
    };
    let z = t
        .sizes
        .iter()
        .filter(|z| z.inner_mm >= hs.min_inner_mm)
        .find(|z| fits(z.inner_mm))
        .or_else(|| t.sizes.last())?;
    let pipe = pipe_of(t, z.outer_mm)?;
    let d = pipe.inner_mm / 1000.0;
    Some(SizedPipe {
        flow_ls,
        velocity: crate::hydraulics::velocity(flow_ls, d),
        r_pa_m: crate::hydraulics::r(flow_ls, d, k, &fluid),
        insulation_mm: creabim_core::mep::heat_insulation_mm(pipe.inner_mm),
        tube: None,
        pipe,
    })
}

/// Its tube of `product` for water at `medium_c`.
fn insulated(
    p: Option<SizedPipe>,
    product: crate::pipeinsul::Product,
    medium_c: f64,
) -> Option<SizedPipe> {
    p.map(|mut p| {
        p.tube = product.tube(p.pipe.outer_mm, p.insulation_mm, medium_c);
        p
    })
}

/// A radiator fed from a manifold.
#[derive(Clone, Debug, PartialEq)]
pub struct RadiatorFeed {
    pub id: ElementId,
    /// The number of the room it stands in.
    pub room: String,
    /// Its output at the radiators' temperatures, W.
    pub output_w: f64,
    /// The way to it and back, m (as the crow flies × 1.2 each way): from
    /// the manifold, or on a shared outlet from the radiator before it.
    pub length: f64,
    /// The pipe of that stretch, sized for it and the radiators after it
    /// on the same outlet.
    pub pipe: Option<SizedPipe>,
    /// It has an outlet of its own; else it is on the storey's shared one.
    pub own: bool,
    /// The stretch starts at the manifold (its outlet's first).
    pub at_manifold: bool,
    /// What it is to give: its room's loss less what the floor and the
    /// other radiators give, W (George 2026-11-28: the floor short, the
    /// radiator larger).
    pub need_w: f64,
    /// It as it stands, and the smallest of its kind and height that
    /// gives what it is to give, when it does not.
    pub heater: Option<creabim_core::catalogue::radiators::Heater>,
    pub suggest: Option<creabim_core::catalogue::radiators::Heater>,
    /// Its thermostatic valve's presetting by HERZ's table for what is
    /// left to throttle after its circuit's valve on the manifold (the
    /// index circuit's loss less its way's and that valve's); none for no
    /// HERZ valve. Its return valve stays wide open.
    pub trv_preset: Option<&'static str>,
}

/// The numbers of the rooms objects stand in.
pub fn room_numbers(model: &Model, objects: &[&creabim_core::Element]) -> Vec<(ElementId, String)> {
    let rooms = heatloss::rooms_of(model);
    objects
        .iter()
        .filter_map(|e| {
            let ElementKind::Object(o) = &e.kind else {
                return None;
            };
            // a little into the room from the wall it hangs on (−y)
            let p = o.to_plan(glam::DVec2::new(0.0, -0.2));
            rooms
                .iter()
                .find(|x| x.level == o.level && polygon::contains(&x.shape.outline, p))
                .and_then(|x| match &x.e.kind {
                    ElementKind::Room(r) => Some((e.id, r.number.clone())),
                    _ => None,
                })
        })
        .collect()
}

/// A storey's manifold: the product its circuits pick, the pipe that
/// feeds it from the source and the radiators on it.
#[derive(Clone, Debug, PartialEq)]
pub struct ManifoldDesign {
    pub level: ElementId,
    /// The manifold standing on the storey, none when none does yet.
    pub element: Option<ElementId>,
    pub config: ManifoldConfig,
    /// The underfloor heating's flow and the radiators', l/s.
    pub flow_ls: f64,
    pub radiators: Vec<RadiatorFeed>,
    pub feed: Option<SizedPipe>,
    /// Its circuits balanced, and the index circuit's loss with its
    /// valve wide open, kPa.
    pub circuits: Vec<Circuit>,
    pub dp_kpa: f64,
    /// When even the smallest presetting throttles too little: the rooms
    /// whose loops to split so the index circuit loses less.
    pub split: Option<SplitHint>,
    /// With a mixing set: the pump group that carries its flow against
    /// its index circuit, the manifold and the reserve (George
    /// 2026-12-04), none when no group of the catalogue does.
    pub mixing_pump: Option<&'static crate::circpump::CircPump>,
    /// What the mixing set's pump must give, m.
    pub mixing_head_m: f64,
    /// A pump group with its own mixing valve stands on the storey's
    /// heating supply: it is the mixing set, so the take-off lists no
    /// other.
    pub mixing_placed: bool,
}

/// What brings the index circuit's loss down so the smallest presetting
/// of every other circuit is enough (George 2026-11-28): the rooms with
/// the longest loops laid in more of them.
#[derive(Clone, Debug, PartialEq)]
pub struct SplitHint {
    /// The rooms, their numbers, their loops now and those proposed.
    pub rooms: Vec<(ElementId, String, u32, u32)>,
    /// The index circuit's loss before and after, kPa.
    pub from_kpa: f64,
    pub to_kpa: f64,
    /// Every circuit then throttles enough (else a radiator's own pipe, or
    /// a loop that cannot be split further, still sets the loss).
    pub solved: bool,
}

impl Design {
    /// The build-ups the rooms with underfloor heating stand on, each
    /// once, with their rooms' numbers.
    pub fn floors(&self) -> Vec<(&FloorBuild, Vec<&str>)> {
        let mut out: Vec<(&FloorBuild, Vec<&str>)> = vec![];
        for x in self.rooms.iter().filter(|x| x.on) {
            let Some(f) = &x.floor else { continue };
            match out.iter_mut().find(|(g, _)| g.assembly == f.assembly) {
                Some((_, n)) => n.push(&x.number),
                None => out.push((f, vec![&x.number])),
            }
        }
        out
    }
}

/// A loop's pressure loss, kPa, at `flow_ls` over `len` metres.
fn loop_loss(p: &Pipe, flow_ls: f64, len: f64) -> f64 {
    let d = p.inner_mm / 1000.0;
    let v = flow_ls / 1000.0 / (std::f64::consts::PI * d * d / 4.0);
    if v <= 0.0 {
        return 0.0;
    }
    let re = v * d / 0.75e-6;
    let mut lam: f64 = 0.03;
    for _ in 0..30 {
        lam = (-2.0 * (2.51 / (re * lam.sqrt()) + p.roughness_mm / 1000.0 / (3.71 * d)).log10())
            .powi(-2);
    }
    if re < 2300.0 {
        lam = 64.0 / re.max(1.0);
    }
    lam / d * 994.0 * v * v / 2.0 * len * LOCAL_FACTOR / 1000.0
}

/// What is under a room: the room's temperature over it, or none on the
/// ground.
fn below_ti(
    rooms: &[heatloss::RoomAt],
    model: &Model,
    level: ElementId,
    at: glam::DVec2,
) -> Option<f64> {
    let elev = |id: ElementId| model.level(id).map_or(0.0, |l| l.elevation);
    rooms
        .iter()
        .filter(|x| elev(x.level) < elev(level) - 1e-6 && polygon::contains(&x.shape.outline, at))
        .max_by(|a, b| elev(a.level).total_cmp(&elev(b.level)))
        .map(|x| x.ti)
}

/// A storey's manifold for the ways to the rooms: its storey, the room
/// it stands in, the point in front of it and the storey's doorways.
pub struct Feeds {
    pub level: ElementId,
    pub start: ElementId,
    pub from: glam::DVec2,
    /// The manifold itself.
    pub at: glam::DVec2,
    pub doors: Vec<crate::ufhroute::Door>,
    /// The main route drawn from the manifold, none when none is, and the
    /// storey's rooms with their outlines.
    pub main: Vec<glam::DVec2>,
    pub rooms: Vec<(ElementId, Vec<glam::DVec2>)>,
    /// The storey's rooms with underfloor heating.
    pub heated: Vec<ElementId>,
}

/// The ways of the radiators' pipes from each storey's manifold (George
/// 2026-11-29): through the doorways to the room each radiator stands
/// in, the rooms' walls not followed (they lie deeper, in the extra
/// insulation, and may pass over the loops); those on the shared outlet
/// teed off one another where their ways part. Each with where its
/// pipes end: its
/// supply and return connections.
pub fn radiator_ways(model: &Model, d: &Design) -> Vec<RadiatorWay> {
    let rooms = heatloss::rooms_of(model);
    let ways = feeds(model, &rooms);
    let mut out = vec![];
    for m in &d.manifolds {
        let Some(f) = ways.iter().find(|f| f.level == m.level) else {
            continue;
        };
        for r in &m.radiators {
            let Some(e) = model.get(r.id) else { continue };
            let ElementKind::Object(ob) = &e.kind else {
                continue;
            };
            let front = ob.to_plan(glam::DVec2::new(0.0, -0.2));
            let Some(room) = f
                .rooms
                .iter()
                .find(|x| x.1.len() > 2 && polygon::contains(&x.1, front))
                .map(|x| x.0)
            else {
                continue;
            };
            let conn = |k: fixture::ConnKind| {
                fixture::connectors(model, e)
                    .into_iter()
                    .find(|c| c.kind == k)
                    .map(|c| c.at.truncate())
            };
            let (Some(sup), Some(ret)) =
                (conn(fixture::ConnKind::UKP), conn(fixture::ConnKind::UKS))
            else {
                continue;
            };
            // a radiator on the shared outlet the same way from the
            // manifold as the others as far as they go together: teed off
            // there
            let way = if f.main.len() >= 2 {
                crate::ufhroute::along(
                    &f.main,
                    f.at,
                    f.from,
                    &f.doors,
                    &f.rooms,
                    f.start,
                    room,
                    None,
                    &[],
                )
            } else {
                crate::ufhroute::route(&f.doors, f.start, f.from, room, None).map(|mut w| {
                    w.points.insert(0, f.at);
                    w
                })
            };
            let Some(way) = way else { continue };
            out.push(RadiatorWay {
                id: r.id,
                way,
                supply: sup,
                ret,
                label: r.pipe.as_ref().map(|p| {
                    let n = |v: f64| {
                        if (v - v.round()).abs() < 0.05 {
                            format!("{v:.0}")
                        } else {
                            format!("{v:.1}").replace('.', ",")
                        }
                    };
                    let wall = format!("{:.1}", (p.pipe.outer_mm - p.pipe.inner_mm) / 2.0)
                        .replace('.', ",");
                    let iz = if p.insulation_mm > 0.0 { "iz" } else { "" };
                    format!("{}x{wall}{iz}", n(p.pipe.outer_mm))
                }),
            });
        }
    }
    out
}

/// A radiator's pipes' way from the manifold (see [`radiator_ways`]).
#[derive(Clone, Debug)]
pub struct RadiatorWay {
    pub id: ElementId,
    pub way: crate::ufhroute::Route,
    pub supply: glam::DVec2,
    pub ret: glam::DVec2,
    /// Its pipe as the plans write it: "16x2,0", "17x2,0iz" insulated.
    pub label: Option<String>,
}

/// The ways from each storey's manifold.
fn feeds(model: &Model, rooms: &[heatloss::RoomAt]) -> Vec<Feeds> {
    let mut out: Vec<Feeds> = vec![];
    for e in model.iter() {
        let ElementKind::Object(ob) = &e.kind else {
            continue;
        };
        if !fixture::family_of(model, e).is_some_and(fixture::is_manifold) {
            continue;
        }
        if out.iter().any(|f| f.level == ob.level) {
            continue;
        }
        let on: Vec<(ElementId, Vec<glam::DVec2>)> = rooms
            .iter()
            .filter(|r| r.level == ob.level)
            .map(|r| (r.e.id, r.shape.outline.clone()))
            .collect();
        // in front of it (−y is the room)
        let from = ob.to_plan(glam::DVec2::new(0.0, -0.3));
        let Some(start) = on
            .iter()
            .find(|r| r.1.len() > 2 && polygon::contains(&r.1, from))
            .map(|r| r.0)
        else {
            continue;
        };
        out.push(Feeds {
            level: ob.level,
            start,
            from,
            at: ob.to_plan(glam::DVec2::ZERO),
            // no pipe through an unheated room (George 2026-11-30: "pri
            // niektorych miestnostiach dalo zadat, ze je nevykurovana
            // (napriklad KOMORA). potom tam nepojde ani prechodove
            // potrubie"): its doorways are not crossed
            doors: crate::ufhroute::doors(model, ob.level, &on)
                .into_iter()
                .filter(|d| {
                    !d.rooms.iter().flatten().any(|id| {
                        rooms.iter().any(|r| {
                            r.e.id == *id && matches!(&r.e.kind, ElementKind::Room(x) if x.unheated)
                        })
                    })
                })
                .collect(),
            main: ob.route.clone(),
            heated: rooms
                .iter()
                .filter(|r| {
                    r.level == ob.level
                        && matches!(&r.e.kind, ElementKind::Room(x) if x.ufh.is_some())
                })
                .map(|r| r.e.id)
                .collect(),
            rooms: on,
        });
    }
    out
}

#[allow(clippy::too_many_arguments)]
fn one(
    model: &Model,
    s: &Settings,
    o: &heatloss::Opts,
    hl: &RoomLoss,
    manifolds: &[(ElementId, glam::DVec2)],
    rooms: &[heatloss::RoomAt],
    pipe: &Pipe,
    max_flow_ls: Option<f64>,
    norm: Option<&crate::ufhnorm::Norm>,
    ways: &[Feeds],
) -> Option<RoomDesign> {
    let e = model.get(hl.id)?;
    let ElementKind::Room(r) = &e.kind else {
        return None;
    };
    let ti = hl.ti;
    let area = hl.area * AREA_FACTOR;
    let bath = hl.kind.needs().wet;
    let ret = s.supply_c - s.sigma_k;
    let own = r.ufh.as_ref();
    let floor = floor_build(model, r.level, r.at);
    let d = pipe.outer_mm / 1000.0;
    let mut notes = vec![];
    let (su, lambda_e, build_r) = match &floor {
        Some(f) if f.screed_t > 0.0 => ((f.screed_t - d).max(0.0), f.lambda_e, Some(f.finish_r)),
        _ => (SU_DEFAULT, LAMBDA_E_DEFAULT, None),
    };
    match &floor {
        None => notes.push(Note::NoBuildUp),
        Some(f) if f.board.is_none() => notes.push(Note::NoBoard),
        Some(f) => {
            if let Some([lo, hi]) = f.spec.pipe_mm {
                if pipe.outer_mm < lo - 1e-6 || pipe.outer_mm > hi + 1e-6 {
                    notes.push(Note::PipeNotForBoard);
                }
            }
            if f.spec.system == "B" {
                notes.push(Note::DrySystem);
            }
        }
    }
    if floor.as_ref().is_some_and(|f| f.screed_t > 0.0) && su < d {
        notes.push(Note::ThinCover);
    }
    let rf = own
        .and_then(|u| u.finish_r)
        .or(build_r)
        .unwrap_or_else(|| finish_r(&r.floor_finish));
    let spacings = floor
        .as_ref()
        .map(|f| f.spec.spacings())
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| SPACINGS.to_vec());
    // picked by itself from 100 mm up: closer only when set by hand or
    // in an edge zone
    let auto: Vec<f64> = match spacings
        .iter()
        .copied()
        .filter(|t| *t >= 0.1 - 1e-9)
        .collect::<Vec<_>>()
    {
        v if v.is_empty() => spacings.clone(),
        v => v,
    };
    let dt = d_theta_h(s.supply_c, ret, ti);
    let zone = if bath {
        crate::ufhnorm::Zone::Bathroom
    } else {
        crate::ufhnorm::Zone::Occupied
    };
    let q_req = if area > 0.0 { hl.phi / area } else { 0.0 };
    // STN EN 1264-2 from the norm's tables: KH · min(ΔθH, ΔθH,G) of the
    // zone; else the old approximation
    let flux_in = |t: f64, z: crate::ufhnorm::Zone| match norm {
        Some(n) => {
            n.k_h(t, su, lambda_e, rf, d) * dt.min(n.dtheta_hg(z, ti, t, su, lambda_e, rf, d))
        }
        None => (k_h(t, rf, lambda_e, d) * dt).min(match z {
            crate::ufhnorm::Zone::Peripheral => q_limit_edge(ti),
            _ => q_limit(ti, bath),
        }),
    };
    let limit = |t: f64| match norm {
        Some(n) => n.q_g(zone, ti, t, su, lambda_e, rf, d),
        None => q_limit(ti, bath),
    };
    let flux = |t: f64| flux_in(t, zone);
    // the edge zones at their spacing; the places of reduced output
    // give less by their share (George 2026-11-27)
    let edges: Vec<(f64, f64)> = own
        .map(|u| u.edges().map(|(z, t)| (z.area(), t)).collect())
        .unwrap_or_default();
    let edge_area = edges.iter().map(|e| e.0).sum::<f64>().min(area);
    let edge_w: f64 = edges
        .iter()
        .map(|(a, t)| a * flux_in(*t, crate::ufhnorm::Zone::Peripheral))
        .sum::<f64>()
        * if edges.iter().map(|e| e.0).sum::<f64>() > area {
            area / edges.iter().map(|e| e.0).sum::<f64>()
        } else {
            1.0
        };
    let reduced: Vec<(f64, f64)> = own
        .map(|u| u.reduced().map(|(z, p)| (z.area(), p / 100.0)).collect())
        .unwrap_or_default();
    // a hole has the board but no pipe: it gives nothing
    let hole_area: f64 = own
        .map(|u| u.holes().map(|z| z.area()).sum::<f64>())
        .unwrap_or(0.0)
        .min((area - edge_area).max(0.0));
    let reduced_area = reduced.iter().map(|r| r.0).sum::<f64>();
    let gives = |t: f64| {
        let q = flux(t);
        let off: f64 = reduced.iter().map(|(a, p)| a * q * p).sum();
        ((area - edge_area - hole_area) * q - off + edge_w, off)
    };
    // the widest spacing that covers the loss; the room's own is kept
    let spacing = own.map(|u| u.spacing).unwrap_or_else(|| {
        auto.iter()
            .rev()
            .copied()
            .find(|t| gives(*t).0 >= hl.phi)
            .unwrap_or(auto[0])
    });
    if own.is_some() && !spacings.iter().any(|v| (v - spacing).abs() < 1e-6) {
        notes.push(Note::SpacingNotForBoard);
    }
    // an edge zone's spacing on a nub board: a multiple of its raster
    if let Some(r) = floor
        .as_ref()
        .and_then(|f| f.spec.raster_mm)
        .filter(|r| *r > 0.0)
    {
        if edges.iter().any(|(_, t)| {
            let k = t * 1000.0 / r;
            (k - k.round()).abs() > 1e-6 || k.round() < 1.0
        }) && !notes.contains(&Note::SpacingNotForBoard)
        {
            notes.push(Note::SpacingNotForBoard);
        }
    }
    // the maker's least bending radius (5 × Da): a 180° bend between
    // neighbouring pipes of a meander has half their spacing for its
    // radius
    let bend = floor.as_ref().and_then(|f| f.spec.bend_d).and_then(|k| {
        let need = k * d;
        let layout = own.map(|u| u.layout).unwrap_or_default();
        // a spiral turns by 90° and goes on into its edge zones closer,
        // turning back once in its middle at a whole spacing; a meander
        // turns back at each row, its edge zones' too
        let meander = matches!(
            layout,
            creabim_core::underfloor::Layout::Meander
                | creabim_core::underfloor::Layout::DoubleMeander
        );
        let mut have: Vec<f64> = if meander {
            edges.iter().map(|(_, t)| t / 2.0).collect()
        } else {
            vec![]
        };
        have.push(if meander { spacing / 2.0 } else { spacing });
        let r = have.into_iter().fold(f64::MAX, f64::min);
        (r + 1e-9 < need).then_some((r, need))
    });
    if bend.is_some() {
        notes.push(Note::BendTight);
    }
    let wall = floor
        .as_ref()
        .and_then(|f| f.spec.wall_mm)
        .map(|w| w / 1000.0);
    let q_main = flux(spacing);
    let (covered, reduced_w) = gives(spacing);
    // the flux over the whole floor, as the loss and the flow take it
    let q = if area > 0.0 { covered / area } else { q_main };
    let q_edge = if edge_area > 0.0 {
        edge_w / edge_area
    } else {
        0.0
    };
    let _ = q_req;
    let theta_max = |z: crate::ufhnorm::Zone| match (norm, z) {
        (Some(n), z) => n.theta_f_max(z),
        (None, crate::ufhnorm::Zone::Peripheral) => 35.0,
        (None, _) => {
            if bath {
                33.0
            } else {
                29.0
            }
        }
    };
    let theta_f = surface_c(ti, q_main);
    let theta_f_edge = if edge_area > 0.0 {
        surface_c(ti, q_edge)
    } else {
        0.0
    };
    // downwards (STN EN 1264-3): to the room under it, or the ground at
    // the year's mean outside temperature (as STN EN 12831-1 takes it)
    let below = below_ti(rooms, model, r.level, r.at);
    let theta_u = below.unwrap_or(o.te_mean.unwrap_or(o.te));
    // STN EN 1264-4, table 1: the layers under the pipes resist enough
    if let (Some(n), Some(f)) = (norm, floor.as_ref()) {
        let need = n.r_ins_min(below.is_some_and(|t| t >= 15.0), None);
        if need.is_some_and(|m| f.r_under + 1e-9 < m) {
            notes.push(Note::InsulationThin);
        }
    }
    let r_up = 1.0 / ALPHA + rf + su / lambda_e;
    let r_down = floor.as_ref().filter(|f| f.r_under > 0.0).map(|f| {
        f.r_under
            + if below.is_some() {
                heatloss::R_FLOOR
            } else {
                0.0
            }
    });
    let q_down = match r_down {
        Some(ru) => ((r_up * q + ti - theta_u) / ru).max(0.0),
        None => q * (DOWN_FACTOR - 1.0),
    };
    // from the storey's manifold to the room, as the crow flies × 1.2
    // the way from the storey's manifold through the doorways, else as
    // the crow flies × 1.2
    let route = ways.iter().find(|f| f.level == r.level).and_then(|f| {
        let by = own.and_then(|u| u.door);
        if f.main.len() >= 2 {
            // along the main route drawn (George 2026-11-28)
            crate::ufhroute::along(
                &f.main, f.at, f.from, &f.doors, &f.rooms, f.start, hl.id, by, &f.heated,
            )
        } else {
            crate::ufhroute::route(&f.doors, f.start, f.from, hl.id, by)
        }
    });
    let feed = match &route {
        Some(w) => w.length,
        None => manifolds
            .iter()
            .find(|m| m.0 == r.level)
            .map_or(0.0, |m| m.1.distance(r.at) * 1.2),
    };
    let coil =
        (area - edge_area - hole_area) / spacing + edges.iter().map(|(a, t)| a / t).sum::<f64>();
    // loops of 100 m at most, each within what its flowmeter shows
    let flow_all = area * (q + q_down) / (4180.0 * s.sigma_k);
    let by_flow = max_flow_ls.map_or(1.0, |m| (flow_all / m - 1e-9).ceil());
    let loops = ((coil + 2.0 * feed) / MAX_LOOP_M)
        .ceil()
        .max(by_flow)
        .max(own.and_then(|u| u.min_loops).unwrap_or(1) as f64)
        .max(1.0) as u32;
    let loop_len = coil / loops as f64 + 2.0 * feed;
    let flow_ls = flow_all / loops as f64;
    // each loop at its own spacing (George 2026-11-29): its share of the
    // floor by the strip it is laid in, the edge zones and holes shared
    // by the same share
    let differ = own.is_some_and(|u| u.loops_differ());
    let n = loops as usize;
    let shares: Vec<f64> = match differ {
        true => {
            let outline = rooms
                .iter()
                .find(|x| x.e.id == hl.id)
                .map(|x| x.shape.outline.clone())
                .unwrap_or_default();
            let a: Vec<f64> = creabim_core::underfloor::split_zones(
                &outline,
                n,
                own.and_then(|u| u.split.as_ref()),
            )
            .iter()
            .map(|z| polygon::signed_area2(z).abs() / 2.0)
            .collect();
            let sum: f64 = a.iter().sum();
            if a.len() == n && sum > 0.0 {
                a.iter().map(|x| x / sum).collect()
            } else {
                vec![1.0 / n as f64; n]
            }
        }
        false => vec![1.0 / n as f64; n],
    };
    let parts: Vec<LoopPart> = (0..n)
        .map(|i| {
            let t = match (differ, own) {
                (true, Some(u)) => u.spacing_at(i),
                _ => spacing,
            };
            let k = shares[i];
            let a = area * k;
            let cov = gives(t).0 * k;
            let qi = if a > 0.0 { cov / a } else { 0.0 };
            let qd = match r_down {
                Some(ru) => ((r_up * qi + ti - theta_u) / ru).max(0.0),
                None => qi * (DOWN_FACTOR - 1.0),
            };
            let flow = a * (qi + qd) / (4180.0 * s.sigma_k);
            let len = k
                * ((area - edge_area - hole_area) / t
                    + edges.iter().map(|(ea, et)| ea / et).sum::<f64>())
                + 2.0 * feed;
            LoopPart {
                spacing: t,
                area: a,
                covered: cov,
                q: qi,
                theta_f: surface_c(ti, flux(t)),
                length: len,
                flow_ls: flow,
                dp_kpa: loop_loss(pipe, flow, len),
            }
        })
        .collect();
    let (covered, q, flow_ls, theta_f) = match differ {
        true => {
            let c: f64 = parts.iter().map(|p| p.covered).sum();
            (
                c,
                if area > 0.0 { c / area } else { q },
                parts.iter().map(|p| p.flow_ls).sum::<f64>() / n as f64,
                parts.iter().map(|p| p.theta_f).fold(0.0, f64::max),
            )
        }
        false => (covered, q, flow_ls, theta_f),
    };
    let dp_kpa = parts.iter().map(|p| p.dp_kpa).fold(0.0, f64::max);
    let outline = rooms
        .iter()
        .find(|x| x.e.id == hl.id)
        .map(|x| x.shape.outline.clone())
        .unwrap_or_default();
    let perimeter = perimeter_of(&outline);
    let doors = doorways(model, r.level, &outline);
    let door = match &route {
        Some(w) => w.doors.last().copied(),
        None => manifolds
            .iter()
            .find(|m| m.0 == r.level)
            .and_then(|m| {
                doors
                    .iter()
                    .min_by(|a, b| a.at.distance(m.1).total_cmp(&b.at.distance(m.1)))
            })
            .map(|d| d.id),
    };
    Some(RoomDesign {
        id: hl.id,
        number: hl.number.clone(),
        name: hl.name.clone(),
        ti,
        phi: hl.phi,
        area,
        q_req: if area > 0.0 { hl.phi / area } else { 0.0 },
        q,
        q_limit: limit(spacing),
        spacing,
        manual: own.is_some(),
        spacings,
        finish_r: rf,
        floor,
        su,
        lambda_e,
        r_up,
        r_down,
        theta_u,
        q_down,
        notes,
        bend,
        wall,
        ufh: own.cloned(),
        edge_area,
        edge_spacing: edges.first().map(|e| e.1),
        q_edge,
        theta_f,
        theta_f_max: theta_max(zone),
        theta_f_edge,
        theta_f_edge_max: theta_max(crate::ufhnorm::Zone::Peripheral),
        reduced_area,
        reduced_w,
        hole_area,
        covered,
        radiators_w: 0.0,
        loops,
        loop_len,
        feed,
        flow_ls,
        dp_kpa,
        ok: covered >= hl.phi * 0.98,
        open_to: vec![],
        space_phi: hl.phi,
        space_covered: covered,
        on: own.is_some(),
        perimeter,
        doors,
        door,
        route,
        transit_len: 0.0,
        transit_w: 0.0,
        insulate: false,
        transit_tube: None,
        transit_ins_w: 0.0,
        tube_fits: true,
        spiral: None,
        parts,
    })
}

/// An outline's length round, m.
fn perimeter_of(outline: &[glam::DVec2]) -> f64 {
    let n = outline.len();
    if n < 2 {
        return 0.0;
    }
    let mut l: f64 = outline.windows(2).map(|w| w[0].distance(w[1])).sum();
    if outline[0].distance(outline[n - 1]) > 1e-9 {
        l += outline[0].distance(outline[n - 1]);
    }
    l
}

/// The doors in the walls round an outline on a storey.
fn doorways(model: &Model, level: ElementId, outline: &[glam::DVec2]) -> Vec<Doorway> {
    let mut out = vec![];
    if outline.len() < 3 {
        return out;
    }
    for e in model.iter() {
        let ElementKind::Opening(o) = &e.kind else {
            continue;
        };
        if o.kind != creabim_core::OpeningKind::Door {
            continue;
        }
        let Some(ElementKind::Wall(w)) = model.get(o.host).map(|h| &h.kind) else {
            continue;
        };
        if w.level != level {
            continue;
        }
        let along = (w.end - w.start).normalize_or_zero();
        let mid = w.start + along * (o.offset + o.width / 2.0);
        let n = glam::DVec2::new(-along.y, along.x) * (w.thickness / 2.0 + 0.15);
        if polygon::contains(outline, mid + n) || polygon::contains(outline, mid - n) {
            out.push(Doorway {
                id: e.id,
                at: mid,
                width: o.width,
            });
        }
    }
    out
}

/// The pipe of the model's underfloor heating: the one picked, else of
/// the maker of the boards most rooms with underfloor heating stand on.
pub fn model_pipe(model: &Model, s: &Settings) -> Pipe {
    pipe(s, &model_maker(model))
}

/// The maker of the boards most rooms with underfloor heating stand on.
pub fn model_maker(model: &Model) -> String {
    let mut makers: Vec<(String, usize)> = vec![];
    for e in model.iter() {
        let ElementKind::Room(r) = &e.kind else {
            continue;
        };
        if r.ufh.is_none() {
            continue;
        }
        if let Some(f) = floor_build(model, r.level, r.at) {
            match makers.iter_mut().find(|m| m.0 == f.maker) {
                Some(m) => m.1 += 1,
                None => makers.push((f.maker, 1)),
            }
        }
    }
    makers
        .iter()
        .max_by_key(|m| m.1)
        .map_or(String::new(), |m| m.0.clone())
}

/// Underfloor heating for every room of the model, from its heat loss.
/// The heat loss options the project's heat loss calculation was last
/// written with (its outside temperature, locality…), else the defaults:
/// what the drawing, the bill and the legend design with, so that they
/// agree with the window (George 2026-11-30: 13 loops drawn, 12 in the
/// window).
pub fn heat_opts(model: &Model) -> heatloss::Opts {
    creabim_core::results::settings_of(model, "heatloss").unwrap_or_default()
}

pub fn design(model: &Model, o: &heatloss::Opts, s: &Settings) -> Design {
    let placed: Vec<(ElementId, ElementId, glam::DVec2)> = model
        .iter()
        .filter_map(|e| {
            let ElementKind::Object(ob) = &e.kind else {
                return None;
            };
            fixture::family_of(model, e)
                .filter(|f| fixture::is_manifold(f))
                .map(|_| (e.id, ob.level, ob.to_plan(glam::DVec2::ZERO)))
        })
        .collect();
    let manifolds: Vec<(ElementId, glam::DVec2)> = placed.iter().map(|m| (m.1, m.2)).collect();
    let losses = heatloss::building(model, o);
    let rooms = heatloss::rooms_of(model);
    let pipe = model_pipe(model, s);
    let max_flow_ls = s
        .range
        .unwrap_or_else(|| Range::for_pipe(&model_maker(model)))
        .flowmeter_lmin()
        .map(|m| m / 60.0);
    let norm = crate::ufhnorm::Norm::of_model(model);
    let ways = feeds(model, &rooms);
    let mut out = Design {
        norm: norm.is_some(),
        no_manifold: manifolds.is_empty(),
        regulation: s.regulation,
        ..Design::default()
    };
    out.rooms = losses
        .rooms
        .iter()
        .filter_map(|hl| {
            one(
                model,
                s,
                o,
                hl,
                &manifolds,
                &rooms,
                &pipe,
                max_flow_ls,
                norm.as_ref(),
                &ways,
            )
        })
        .collect();
    for x in out.rooms.iter().filter(|x| x.on) {
        out.output_kw += x.covered / 1000.0;
        out.flow_ls += x.flow_ls * x.loops as f64;
        out.critical_kpa = out.critical_kpa.max(x.dp_kpa);
        out.loops += x.loops;
    }
    out.pipe = Some(pipe.clone());
    out.manifolds = manifold_designs(model, s, &out, &placed);
    // the radiators on the manifold (a bathroom's ladder) cover the
    // room's loss with its floor (George 2026-11-28)
    for x in out.rooms.iter_mut() {
        x.radiators_w = out
            .manifolds
            .iter()
            .flat_map(|m| &m.radiators)
            .filter(|f| !x.number.is_empty() && f.room == x.number)
            .map(|f| f.output_w)
            .sum::<f64>()
            + 0.0;
        if x.on && x.radiators_w > 0.0 {
            x.ok = x.covered + x.radiators_w >= x.phi * 0.98;
            x.space_covered = x.covered + x.radiators_w;
        }
    }
    transit_and_spirals(model, s, &pipe, norm.as_ref(), &ways, &mut out.rooms);
    for x in out.rooms.iter_mut().filter(|x| !x.on) {
        x.space_covered = x.radiators_w
            + if x.insulate { 0.0 } else { x.transit_w }
            + x.spiral.as_ref().map_or(0.0, |r| r.output_w);
        // the pipes passing give more than its loss: insulated there they
        // give what the tube lets through
        if x.insulate {
            x.space_covered += x.transit_ins_w;
        }
        x.ok = x.space_covered >= x.phi * 0.98;
    }
    if out.rooms.iter().any(|x| x.spiral.is_some()) {
        // the loops the spirals lengthen
        out.critical_kpa = out
            .rooms
            .iter()
            .filter(|x| x.on)
            .map(|x| x.dp_kpa)
            .fold(0.0, f64::max);
        out.manifolds = manifold_designs(model, s, &out, &placed);
    }
    // each radiator on a manifold: what its room still wants of it, and
    // a larger one of its kind when it gives less
    for m in out.manifolds.iter_mut() {
        let all = m.radiators.clone();
        for f in m.radiators.iter_mut() {
            let Some(x) = out
                .rooms
                .iter()
                .find(|x| !f.room.is_empty() && x.number == f.room)
            else {
                continue;
            };
            let floor = if x.on { x.covered } else { 0.0 };
            // what the floor leaves, shared among the room's radiators by
            // what each gives (George 2026-11-28: two where one fell short)
            let all_w: f64 = all
                .iter()
                .filter(|g| g.room == f.room)
                .map(|g| g.output_w)
                .sum();
            let share = if all_w > 0.0 {
                f.output_w / all_w
            } else {
                1.0 / all.iter().filter(|g| g.room == f.room).count().max(1) as f64
            };
            f.need_w = (x.phi - floor).max(0.0) * share;
            // the smallest of its kind that gives it: larger when it falls
            // short, smaller when a smaller one does (George 2026-11-29)
            let dt = crate::radiators::delta_t(s.radiator_supply_c, s.radiator_return_c, x.ti);
            use creabim_core::catalogue::radiators::Heater;
            f.suggest = match f.heater {
                Some(Heater::Towel(_)) => creabim_core::catalogue::towels::TowelRail::all()
                    .into_iter()
                    .find(|t| t.output_w(dt) >= f.need_w)
                    .map(Heater::Towel),
                Some(Heater::Panel(p)) => crate::radiators::pick(
                    f.need_w,
                    dt,
                    &crate::radiators::Settings {
                        height: p.height,
                        // the same maker's range
                        range: p.range().id.clone(),
                        ..Default::default()
                    },
                )
                .map(Heater::Panel),
                None => None,
            }
            .filter(|h| Some(*h) != f.heater);
        }
    }
    open_spaces(model, &rooms, &mut out.rooms);
    // each radiator's thermostatic valve preset for what its circuit's
    // valve on the manifold leaves to throttle (HERZ: kv = Q / √(Δp/100))
    let w = crate::fluid::Fluid::water((s.radiator_supply_c + s.radiator_return_c) / 2.0);
    let dt = (s.radiator_supply_c - s.radiator_return_c).max(0.1);
    for m in out.manifolds.iter_mut() {
        let circuits = m.circuits.clone();
        let index = m.dp_kpa;
        let own: Vec<ElementId> = m.radiators.iter().filter(|f| f.own).map(|f| f.id).collect();
        for f in m.radiators.iter_mut() {
            // its own outlet's circuit, else the shared outlet's
            let c = circuits.iter().filter(|c| c.radiator).find(|c| {
                if f.own {
                    c.id == f.id
                } else {
                    !own.contains(&c.id)
                }
            });
            let Some(c) = c else { continue };
            let Some(p) = &f.pipe else { continue };
            let dn = crate::herzvalves::dn_for(p.pipe.outer_mm, p.pipe.inner_mm);
            let Some(h) = crate::herzvalves::default_for("termostaticky", "ukur", dn) else {
                continue;
            };
            let pre = h.presets_of(h.size_for(dn));
            let q = w.flow_for_power(f.output_w, dt) * 3.6;
            let kv_max = pre.iter().map(|x| x.1).fold(0.0, f64::max);
            let base = crate::herzvalves::dp_kpa(q, kv_max);
            let excess = (index - c.dp_pipe_kpa - c.dp_valve_kpa).max(0.0);
            f.trv_preset = crate::herzvalves::pick(pre, q, base + excess).map(|x| x.preset);
        }
    }
    // the worst manifold's index circuit, its valves wide open, and the
    // rest of the way to the source
    let worst = out
        .manifolds
        .iter()
        .map(|m| m.dp_kpa)
        .fold(out.critical_kpa, f64::max);
    out.head_kpa = (worst + MANIFOLD_KPA) * 1.1;
    // a mixing set's own pump: its manifold's flow against its index
    // circuit and the manifold, with the same reserve
    for m in out.manifolds.iter_mut() {
        m.mixing_placed = model.iter().any(|e| {
            let ElementKind::Valve(v) = &e.kind else {
                return false;
            };
            v.kind == "cerpadlo"
                && v.product
                    .as_deref()
                    .and_then(crate::circpump::by_id)
                    .and_then(|p| p.group)
                    .is_some_and(|g| g.mixing)
                && v.host(model).is_some_and(|p| p.level == m.level)
        });
    }
    for m in out
        .manifolds
        .iter_mut()
        .filter(|m| m.config.mixing && m.flow_ls > 0.0)
    {
        let w = crate::fluid::Fluid::water(s.supply_c - s.sigma_k / 2.0);
        m.mixing_head_m = (m.dp_kpa + MANIFOLD_KPA) * 1.1 * 1000.0 / (w.rho * crate::hydraulics::G);
        m.mixing_pump = crate::circpump::select_for(
            crate::circpump::Duty::Heating,
            Some(true),
            m.flow_ls * 3.6,
            m.mixing_head_m,
        );
    }
    out
}

/// A manifold for each storey with underfloor heating: its loops and the
/// radiators picked on it make its circuits, the range is the board
/// maker's; the pipe from the source carries both flows.
fn manifold_designs(
    model: &Model,
    s: &Settings,
    d: &Design,
    placed: &[(ElementId, ElementId, glam::DVec2)],
) -> Vec<ManifoldDesign> {
    let maker = model_maker(model);
    let dist = distribution_type(&maker);
    let hs = crate::heating::HeatSettings {
        supply_c: s.radiator_supply_c,
        return_c: s.radiator_return_c,
        ..Default::default()
    };
    let rooms = heatloss::rooms_of(model);
    let mut levels: Vec<ElementId> = vec![];
    for x in d.rooms.iter().filter(|x| x.on) {
        let Some(ElementKind::Room(r)) = model.get(x.id).map(|e| &e.kind) else {
            continue;
        };
        if !levels.contains(&r.level) {
            levels.push(r.level);
        }
    }
    let mut out = vec![];
    for level in levels {
        let here = placed.iter().find(|m| m.1 == level);
        let at = here.map(|m| m.2);
        let mut loops = 0;
        let mut flow = 0.0;
        for x in d.rooms.iter().filter(|x| x.on) {
            if matches!(model.get(x.id).map(|e| &e.kind), Some(ElementKind::Room(r)) if r.level == level)
            {
                loops += x.loops;
                flow += x.flow_ls * x.loops as f64;
            }
        }
        let mut radiators = vec![];
        let mut spots: Vec<(glam::DVec2, f64)> = vec![];
        let dt = (s.radiator_supply_c - s.radiator_return_c).max(1.0);
        let fluid = crate::fluid::Fluid::water((s.radiator_supply_c + s.radiator_return_c) / 2.0);
        for &id in &s.radiators {
            let Some(e) = model.get(id) else { continue };
            let ElementKind::Object(ob) = &e.kind else {
                continue;
            };
            if ob.level != level {
                continue;
            }
            let room = rooms
                .iter()
                .find(|x| {
                    x.level == level
                        && polygon::contains(
                            &x.shape.outline,
                            ob.to_plan(glam::DVec2::new(0.0, -0.2)),
                        )
                })
                .and_then(|x| match &x.e.kind {
                    ElementKind::Room(r) => Some(r.number.clone()),
                    _ => None,
                })
                .unwrap_or_default();
            // its output in its room's air (a bathroom's 24 °C)
            let ti = d
                .rooms
                .iter()
                .find(|x| !room.is_empty() && x.number == room)
                .map_or(hs.room_c, |x| x.ti);
            let w = crate::heating::radiator_w(
                model,
                id,
                &crate::heating::HeatSettings { room_c: ti, ..hs },
            )
            .unwrap_or(0.0);
            let q = w / (fluid.rho * 4180.0 * dt) * 1000.0;
            let p = ob.to_plan(glam::DVec2::ZERO);
            let length = at.map_or(0.0, |m| 2.0 * 1.2 * m.distance(p));
            let own = s.own_outlet.contains(&id);
            spots.push((p, q));
            radiators.push(RadiatorFeed {
                id,
                room,
                output_w: w,
                length,
                pipe: insulated(
                    size_pipe(dist, q, hs.vmax_branch, hs.rmax, s.radiator_supply_c),
                    s.insulation,
                    s.radiator_supply_c,
                ),
                own,
                at_manifold: true,
                need_w: 0.0,
                heater: creabim_core::objects::type_of(model, e)
                    .and_then(|t| t.catalogue.as_deref())
                    .and_then(creabim_core::catalogue::radiators::Heater::of_key),
                suggest: None,
                trv_preset: None,
            });
        }
        let rad_flow: f64 = spots.iter().map(|x| x.1).sum();
        // the shared outlet: a branch from the manifold to the nearest
        // radiator, on to the nearest of the rest, and so on; each
        // stretch sized for what flows on past it
        // with no manifold placed yet, from the first of them (the way to
        // the manifold unknown)
        let start = at.or_else(|| radiators.iter().position(|r| !r.own).map(|i| spots[i].0));
        if let Some(mut from) = start {
            let mut left: Vec<usize> = (0..radiators.len())
                .filter(|&i| !radiators[i].own)
                .collect();
            let mut first = true;
            while !left.is_empty() {
                let k = (0..left.len())
                    .min_by(|&a, &b| {
                        from.distance(spots[left[a]].0)
                            .total_cmp(&from.distance(spots[left[b]].0))
                    })
                    .unwrap_or(0);
                let i = left.remove(k);
                let q = spots[i].1 + left.iter().map(|&j| spots[j].1).sum::<f64>();
                let r = &mut radiators[i];
                r.length = 2.0 * 1.2 * from.distance(spots[i].0);
                r.at_manifold = first;
                r.pipe = insulated(
                    size_pipe(dist, q, hs.vmax_branch, hs.rmax, s.radiator_supply_c),
                    s.insulation,
                    s.radiator_supply_c,
                );
                from = spots[i].0;
                first = false;
            }
        }
        let outlets = radiators.iter().filter(|r| r.own).count() as u32
            + u32::from(radiators.iter().any(|r| !r.own));
        let config = ManifoldConfig {
            range: s.range.unwrap_or_else(|| Range::for_pipe(&maker)),
            loops,
            extra: outlets,
            cabinet: s.cabinet,
            mixing: s.mixing,
            right: s.connect_right.contains(&level),
        };
        let total = flow + rad_flow;
        let (circuits, dp_kpa) = balance(model, d, level, &radiators, config.range);
        let split = split_hint(d, &circuits, dp_kpa, config.range);
        let temp = if rad_flow > 0.0 {
            s.radiator_supply_c
        } else {
            s.supply_c
        };
        out.push(ManifoldDesign {
            level,
            element: here.map(|m| m.0),
            config,
            flow_ls: total,
            radiators,
            feed: insulated(
                (total > 0.0)
                    .then(|| size_pipe(dist, total, hs.vmax_main, hs.rmax, temp))
                    .flatten(),
                s.insulation,
                temp,
            ),
            circuits,
            dp_kpa,
            split,
            mixing_pump: None,
            mixing_head_m: 0.0,
            mixing_placed: false,
        });
    }
    out
}

/// The loops to split when a circuit's smallest presetting throttles too
/// little: the index loss each such circuit can take with its valve at the
/// smallest presetting is the target; every room whose loop, its valve wide
/// open, loses more is laid in the fewest more loops (the same flow split
/// among them, each shorter) that lose no more than that.
fn split_hint(d: &Design, c: &[Circuit], dp: f64, range: Range) -> Option<SplitHint> {
    if !c.iter().any(|x| x.under) {
        return None;
    }
    let pipe = d.pipe.as_ref()?;
    let presets = range.presets();
    let min = presets.iter().map(|p| p.1).fold(f64::INFINITY, f64::min);
    let open = presets.iter().map(|p| p.1).fold(0.0, f64::max);
    if !(min.is_finite() && open > 0.0) {
        return None;
    }
    let valve = |q_ls: f64, kv: f64| crate::herzvalves::dp_kpa(q_ls * 3.6, kv);
    let target = c
        .iter()
        .filter(|x| x.under)
        .map(|x| x.dp_pipe_kpa + valve(x.flow_ls, min))
        .fold(f64::INFINITY, f64::min);
    let mut rooms = vec![];
    let mut worst: f64 = 0.0;
    let mut solved = true;
    let mut seen: Vec<ElementId> = vec![];
    for x in c {
        let wide = x.dp_pipe_kpa + valve(x.flow_ls, open);
        if wide <= target + 1e-9 || x.under {
            if !x.under {
                worst = worst.max(wide);
            }
            continue;
        }
        let room = (!x.radiator)
            .then(|| d.rooms.iter().find(|r| r.id == x.id && r.on))
            .flatten();
        let Some(r) = room else {
            solved = false;
            worst = worst.max(wide);
            continue;
        };
        if seen.contains(&r.id) {
            continue;
        }
        seen.push(r.id);
        let flow_all = r.flow_ls * r.loops as f64;
        // a return spiral it hosts stays on the loop whatever the split
        let spiral: f64 = d
            .rooms
            .iter()
            .filter_map(|o| o.spiral.as_ref())
            .filter(|p| p.host == r.id)
            .map(|p| p.length)
            .sum();
        let coil = (r.loop_len - 2.0 * r.feed - spiral).max(0.0) * r.loops as f64;
        let at = |n: u32| {
            let f = flow_all / n as f64;
            loop_loss(pipe, f, coil / n as f64 + 2.0 * r.feed + spiral) + valve(f, open)
        };
        match (r.loops + 1..=r.loops + 8).find(|&n| at(n) <= target + 1e-9) {
            Some(n) => {
                worst = worst.max(at(n));
                rooms.push((r.id, r.number.clone(), r.loops, n));
            }
            None => {
                solved = false;
                worst = worst.max(at(r.loops + 8));
                rooms.push((r.id, r.number.clone(), r.loops, r.loops + 8));
            }
        }
    }
    (!rooms.is_empty()).then_some(SplitHint {
        rooms,
        from_kpa: dp,
        to_kpa: worst,
        solved,
    })
}

/// A manifold's circuits balanced (STN EN 1264-4, the maker's sheet):
/// the index circuit, the worst with its valve wide open, sets the
/// manifold's loss; every other circuit's valve is preset to take what
/// its pipe does not (kv = Q / √(Δp / 100), HERZ's way), else, with no
/// kv from the maker, its flowmeter is set to its flow.
fn balance(
    model: &Model,
    d: &Design,
    level: ElementId,
    radiators: &[RadiatorFeed],
    range: Range,
) -> (Vec<Circuit>, f64) {
    let mut c: Vec<Circuit> = vec![];
    for x in d.rooms.iter().filter(|x| x.on) {
        if !matches!(model.get(x.id).map(|e| &e.kind), Some(ElementKind::Room(r)) if r.level == level)
        {
            continue;
        }
        for i in 0..x.loops {
            c.push(Circuit {
                label: if x.loops > 1 {
                    format!("{}/{}", x.number, i + 1)
                } else {
                    x.number.clone()
                },
                id: x.id,
                radiator: false,
                // each loop its own (George 2026-11-29: own spacing)
                flow_ls: x.parts.get(i as usize).map_or(x.flow_ls, |p| p.flow_ls),
                dp_pipe_kpa: x.parts.get(i as usize).map_or(x.dp_kpa, |p| p.dp_kpa),
                preset: None,
                kv: None,
                dp_valve_kpa: 0.0,
                over_flowmeter: false,
                index: false,
                under: false,
            });
        }
    }
    let radiator = |label: String, id, flow_ls, dp_pipe_kpa| Circuit {
        label,
        id,
        radiator: true,
        flow_ls,
        dp_pipe_kpa,
        preset: None,
        kv: None,
        dp_valve_kpa: 0.0,
        over_flowmeter: false,
        index: false,
        under: false,
    };
    let loss = |r: &RadiatorFeed| {
        r.pipe
            .as_ref()
            .map_or(0.0, |p| p.r_pa_m * r.length * LOCAL_FACTOR / 1000.0)
    };
    for r in radiators.iter().filter(|r| r.own) {
        let Some(p) = &r.pipe else { continue };
        c.push(radiator(r.room.clone(), r.id, p.flow_ls, loss(r)));
    }
    // the shared outlet: its flow the first stretch's, its loss the
    // stretches' to the farthest radiator
    let shared: Vec<&RadiatorFeed> = radiators.iter().filter(|r| !r.own).collect();
    if let Some(first) = shared.iter().find(|r| r.at_manifold) {
        let mut rooms: Vec<String> = vec![];
        for r in &shared {
            if !r.room.is_empty() && !rooms.contains(&r.room) {
                rooms.push(r.room.clone());
            }
        }
        c.push(radiator(
            rooms.join(" + "),
            first.id,
            first.pipe.as_ref().map_or(0.0, |p| p.flow_ls),
            shared.iter().map(|r| loss(r)).sum(),
        ));
    }
    let presets = range.presets();
    let open = presets.iter().map(|p| p.1).fold(0.0, f64::max);
    let wide = |x: &Circuit| {
        x.dp_pipe_kpa
            + if open > 0.0 {
                crate::herzvalves::dp_kpa(x.flow_ls * 3.6, open)
            } else {
                0.0
            }
    };
    let Some((ix, dp)) = c
        .iter()
        .enumerate()
        .map(|(i, x)| (i, wide(x)))
        .max_by(|a, b| a.1.total_cmp(&b.1))
    else {
        return (c, 0.0);
    };
    let fm = range.flowmeter_lmin();
    for (i, x) in c.iter_mut().enumerate() {
        x.index = i == ix;
        x.over_flowmeter = fm.is_some_and(|m| x.flow_lmin() > m + 1e-9);
        if presets.is_empty() {
            continue;
        }
        // the presetting nearest the kv asked for (the flowmeter trims
        // what is left); wide open for the index circuit
        let q = x.flow_ls * 3.6;
        let need = (dp - x.dp_pipe_kpa).max(0.0);
        let kv_req = if need > 0.0 {
            q / (need / 100.0).sqrt()
        } else {
            f64::INFINITY
        };
        let min = presets.iter().map(|p| p.1).fold(f64::INFINITY, f64::min);
        let pick = if x.index || kv_req >= open {
            presets.iter().max_by(|a, b| a.1.total_cmp(&b.1))
        } else {
            presets.iter().min_by(|a, b| {
                (a.1 / kv_req)
                    .ln()
                    .abs()
                    .total_cmp(&(b.1 / kv_req).ln().abs())
            })
        };
        if let Some(&(preset, kv)) = pick {
            x.preset = Some(preset);
            x.kv = Some(kv);
            x.dp_valve_kpa = crate::herzvalves::dp_kpa(q, kv);
            // a radiator's branch is throttled further on the radiator's
            // own valve (its presetting): it never asks the loops to be
            // split (George 2026-11-28)
            x.under = !x.radiator && kv_req < min * 0.95;
        }
    }
    (c, dp)
}

/// A line of the heating's bill of materials.
#[derive(Clone, Debug, PartialEq)]
pub struct BillLine {
    /// The element it is counted on (for picking it in the list).
    pub id: ElementId,
    pub item: String,
    pub code: String,
    pub size: String,
    pub quantity: f64,
    /// "m", "m²", "pcs".
    pub unit: &'static str,
}

/// How many coils of `coil` metres the loops take, none cut across two
/// coils (first fit, the longest loops first).
pub fn coils(loops: &[f64], coil: f64) -> usize {
    let mut v: Vec<f64> = loops.iter().copied().filter(|l| *l > 0.0).collect();
    v.sort_by(|a, b| b.total_cmp(a));
    let mut left: Vec<f64> = vec![];
    for l in v {
        match left.iter_mut().find(|r| **r + 1e-9 >= l) {
            Some(r) => *r -= l,
            None => left.push((coil - l).max(0.0)),
        }
    }
    left.len()
}

/// The underfloor heating's materials as designed: the system boards
/// under the rooms with it, the loops' pipe (and the coils it comes in),
/// the manifolds with their cabinets, the pipes to the radiators on them
/// and their insulation.
pub fn bill(d: &Design) -> Vec<BillLine> {
    let mut out: Vec<BillLine> = vec![];
    let mut add = |l: BillLine| match out
        .iter_mut()
        .find(|x| x.item == l.item && x.code == l.code && x.size == l.size && x.unit == l.unit)
    {
        Some(x) => x.quantity += l.quantity,
        None => out.push(l),
    };
    let on: Vec<&RoomDesign> = d.rooms.iter().filter(|x| x.on).collect();
    for x in &on {
        if let Some(b) = x.floor.as_ref().and_then(|f| f.board.clone()) {
            add(BillLine {
                id: x.id,
                item: b,
                code: String::new(),
                size: String::new(),
                quantity: x.area,
                unit: "m²",
            });
        }
    }
    if let Some(p) = &d.pipe {
        let loops: Vec<f64> = on
            .iter()
            .flat_map(|x| match x.parts.len() == x.loops as usize {
                true => x.parts.iter().map(|p| p.length).collect::<Vec<_>>(),
                false => vec![x.loop_len; x.loops as usize],
            })
            .collect();
        let total: f64 = loops.iter().sum();
        if let Some(x) = on.first() {
            if total > 0.0 {
                add(BillLine {
                    id: x.id,
                    item: p.name.clone(),
                    code: p.code.clone(),
                    size: p.segment.clone(),
                    quantity: total,
                    unit: "m",
                });
                let coil = pipe_types::by_id(&p.id)
                    .and_then(|t| t.closest_outer(p.outer_mm))
                    .and_then(|z| z.coil_m);
                if let Some(c) = coil {
                    add(BillLine {
                        id: x.id,
                        item: format!("{} – kotúč {c} m", p.name),
                        code: p.code.clone(),
                        size: p.segment.clone(),
                        quantity: coils(&loops, c) as f64,
                        unit: "pcs",
                    });
                }
            }
        }
    }
    // every loop's two ends and every radiator outlet's pipe screwed to
    // the manifold's G 3/4 Eurocone outlets by the maker's compression
    // fitting; no joint in the screed (STN EN 1264-4)
    for m in &d.manifolds {
        let id = m.element.unwrap_or(m.level);
        let range = m.config.range;
        let mut ends = |segment: &str, n: f64| {
            if n > 0.0 {
                let (item, code) = range.outlet_fitting(segment);
                add(BillLine {
                    id,
                    item,
                    code: code.into(),
                    size: "G 3/4".into(),
                    quantity: n,
                    unit: "pcs",
                });
            }
        };
        if let Some(p) = &d.pipe {
            ends(&p.segment, 2.0 * m.config.loops as f64);
        }
        for r in m.radiators.iter().filter(|r| r.at_manifold) {
            if let Some(p) = &r.pipe {
                ends(&p.pipe.segment, 2.0);
            }
        }
    }
    for m in &d.manifolds {
        let id = m.element.unwrap_or(m.level);
        if let (Some(_), Some(code)) = (m.config.circuits(), m.config.code()) {
            add(BillLine {
                id,
                item: m.config.name(),
                code,
                size: String::new(),
                quantity: 1.0,
                unit: "pcs",
            });
        }
        if let Some(c) = m.config.cabinet_spec() {
            add(BillLine {
                id,
                item: format!(
                    "Skriňa rozdeľovača {} × {} × {} mm",
                    c.width, c.height, c.depth
                ),
                code: c.code,
                size: String::new(),
                quantity: 1.0,
                unit: "pcs",
            });
        }
        for r in &m.radiators {
            let Some(p) = &r.pipe else { continue };
            add(BillLine {
                id: r.id,
                item: p.pipe.name.clone(),
                code: p.pipe.code.clone(),
                size: p.pipe.segment.clone(),
                quantity: r.length,
                unit: "m",
            });
            if let Some(t) = &p.tube {
                add(BillLine {
                    id: r.id,
                    item: t.name.clone(),
                    code: t.code.clone(),
                    size: String::new(),
                    quantity: r.length,
                    unit: "m",
                });
            }
        }
    }
    accessories(d, &mut add);
    out
}

/// What the loops are laid and joined with, by the manifolds' maker:
/// the edge strip round the rooms, the joints in their doorways and the
/// sleeves over the pipes crossing them ([`Range::sleeve_m`]), the bend guides where the pipes rise to the manifold, its
/// ball valves and mixing set, and the regulation picked.
fn accessories(d: &Design, add: &mut impl FnMut(BillLine)) {
    let Some(m0) = d.manifolds.first() else {
        return;
    };
    let on: Vec<&RoomDesign> = d.rooms.iter().filter(|x| x.on).collect();
    let Some(first) = on.first() else { return };
    let range = m0.config.range;
    let outer = d.pipe.as_ref().map_or(PIPE_OUTER_MM, |p| p.outer_mm);
    let line = |id, item: &str, code: &str, quantity: f64, unit: &'static str| BillLine {
        id,
        item: item.into(),
        code: code.into(),
        size: String::new(),
        quantity,
        unit,
    };
    // the edge strip, m and its rolls
    let edge: f64 = on.iter().map(|x| x.perimeter).sum();
    if edge > 0.0 {
        let (name, code, roll) = range.edge_strip();
        add(line(first.id, name, code, edge, "m"));
        if let Some(r) = roll {
            add(line(
                first.id,
                &format!("{name} – kotúč {} m", r),
                code,
                (edge / r).ceil(),
                "pcs",
            ));
        }
    }
    // the doorways: each once, a profile piece per 2 m of its width
    let mut seen: Vec<ElementId> = vec![];
    let (pname, pcode, piece) = range.joint_profile();
    for x in &on {
        for w in &x.doors {
            if seen.contains(&w.id) {
                continue;
            }
            seen.push(w.id);
            add(line(w.id, pname, pcode, (w.width / piece).ceil(), "pcs"));
        }
    }
    // the sleeves: both pipes of every loop through its doorway
    let sleeve: f64 = on
        .iter()
        .map(|x| {
            let crossed = x
                .route
                .as_ref()
                .map_or(x.door.is_some() as usize, |w| w.doors.len());
            2.0 * x.loops as f64 * range.sleeve_m() * crossed as f64
        })
        .sum();
    if sleeve > 0.0 {
        let (name, code, roll) = range.sleeve(outer);
        add(line(first.id, name, code, sleeve, "m"));
        if let Some(r) = roll {
            add(line(
                first.id,
                &format!("{name} – kotúč {} m", r),
                code,
                (sleeve / r).ceil(),
                "pcs",
            ));
        }
    }
    for m in &d.manifolds {
        let id = m.element.unwrap_or(m.level);
        let r = m.config.range;
        let loops = m.config.loops as f64;
        if loops > 0.0 {
            let (name, code) = r.bend_guide(outer);
            add(line(id, name, code, 2.0 * loops, "pcs"));
        }
        for (name, code, n) in r.ball_valves() {
            add(line(id, name, code, n, "pcs"));
        }
        if m.config.mixing && !m.mixing_placed {
            match r {
                Range::HerzBrass => add(line(
                    id,
                    "HERZ Unimix V20 zmiešavacia zostava s čerpadlom G 1\"",
                    "1732002",
                    1.0,
                    "pcs",
                )),
                Range::HerzPush => {
                    add(line(
                        id,
                        "HERZ Unimix V20 zmiešavacia zostava s čerpadlom G 1\"",
                        "1732002",
                        1.0,
                        "pcs",
                    ));
                    add(line(
                        id,
                        "HERZ distančný kus Unimix – PUSH",
                        "2140812R",
                        1.0,
                        "pcs",
                    ));
                }
                _ => add(line(
                    id,
                    "Wavin zmiešavacia sada s čerpadlom Wilo Yonos RD25/6",
                    "XF159988W",
                    1.0,
                    "pcs",
                )),
            }
        }
        if d.regulation && loops > 0.0 {
            let (name, code) = r.actuator();
            add(line(id, name, code, loops, "pcs"));
            let rooms = on
                .iter()
                .filter(|x| m.circuits.iter().any(|c| !c.radiator && c.id == x.id))
                .count() as f64;
            let (tname, tcode) = r.thermostat();
            add(line(id, tname, tcode, rooms, "pcs"));
            let ((wname, wcode, zones), ext) = r.wiring();
            match ext {
                // one unit for the manifold, extensions for the loops past it
                Some((ename, ecode, more)) => {
                    add(line(id, wname, wcode, 1.0, "pcs"));
                    let past = (loops - zones as f64).max(0.0);
                    if past > 0.0 {
                        add(line(id, ename, ecode, (past / more as f64).ceil(), "pcs"));
                    }
                }
                None => add(line(
                    id,
                    wname,
                    wcode,
                    (rooms / zones as f64).ceil().max(1.0),
                    "pcs",
                )),
            }
        }
    }
}

/// The bill of the model's underfloor heating with the settings and
/// the heat loss options written with its results (defaults otherwise).
pub fn model_bill(model: &Model) -> Vec<BillLine> {
    // once per revision of the model: the list redraws every frame
    static LAST: std::sync::Mutex<Option<(u64, Vec<BillLine>)>> = std::sync::Mutex::new(None);
    let rev = model.revision();
    if rev != 0 {
        if let Some((r, b)) = LAST.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
            if *r == rev {
                return b.clone();
            }
        }
    }
    let b = model_bill_now(model);
    if rev != 0 {
        *LAST.lock().unwrap_or_else(|e| e.into_inner()) = Some((rev, b.clone()));
    }
    b
}

fn model_bill_now(model: &Model) -> Vec<BillLine> {
    let s: Settings = creabim_core::results::settings_of(model, "floorheat").unwrap_or_default();
    let o = heat_opts(model);
    if !model
        .iter()
        .any(|e| matches!(&e.kind, ElementKind::Room(r) if r.ufh.is_some()))
    {
        return vec![];
    }
    let d = design(model, &o, &s);
    bill(&d)
}

/// The underfloor heating's balance, the whole of it and of each
/// manifold (George 2026-11-28, as the balances of another program he
/// sent): areas, lengths, outputs, flows, losses, the water in the loops.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Balance {
    pub all: Part,
    pub manifolds: Vec<ManifoldBalance>,
}

/// A balance of loops: of the whole or of one manifold's.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Part {
    /// The floors' systems (the build-ups' boards).
    pub systems: Vec<String>,
    /// The floors of the rooms with loops, m²; of them laid with pipe
    /// (holes off), m²; of the rooms heated by the pipes passing or a
    /// spiral only, m².
    pub area_rooms: f64,
    pub area_loops: f64,
    pub area_transit: f64,
    /// The loops' pipe, m (with their ways to the manifold and back).
    pub pipe_m: f64,
    /// The loss of the rooms heated so, W; what the loops give, what the
    /// pipes passing and the spirals give, W; the input the floor takes
    /// (upwards and downwards), W.
    pub need_w: f64,
    pub loops_w: f64,
    pub transit_w: f64,
    pub input_w: f64,
    /// The worst loop's loss, kPa, the fastest loop's velocity, m/s, the
    /// loops' flow, l/h and kg/h, the water in them, l.
    pub dp_max_kpa: f64,
    pub w_max: f64,
    pub flow_lh: f64,
    pub flow_kgh: f64,
    pub water_l: f64,
}

/// A manifold's balance.
#[derive(Clone, Debug, PartialEq)]
pub struct ManifoldBalance {
    pub level: ElementId,
    pub name: String,
    /// Its outlets as made and those taken.
    pub outlets: Option<u32>,
    pub taken: u32,
    pub supply_c: f64,
    pub return_c: f64,
    /// All it feeds (loops and radiators), l/h and kg/h; the input, W;
    /// the velocity in its feed, m/s; the pressure it wants, kPa (its
    /// index circuit, the valve wide open).
    pub flow_lh: f64,
    pub flow_kgh: f64,
    pub input_w: f64,
    pub feed_w: Option<f64>,
    pub head_kpa: f64,
    pub loops: Part,
}

/// The balance of the design `d`.
pub fn balance_of(model: &Model, d: &Design, s: &Settings) -> Balance {
    let level_of = |id: ElementId| match model.get(id).map(|e| &e.kind) {
        Some(ElementKind::Room(r)) => Some(r.level),
        _ => None,
    };
    let ret = s.supply_c - s.sigma_k;
    let rho = crate::fluid::Fluid::water((s.supply_c + ret) / 2.0).rho;
    let inner = d.pipe.as_ref().map_or(0.0, |p| p.inner_mm / 1000.0);
    let a = std::f64::consts::PI * inner * inner / 4.0;
    let part = |level: Option<ElementId>| {
        let mut p = Part::default();
        let rooms = d
            .rooms
            .iter()
            .filter(|x| level.is_none_or(|l| level_of(x.id) == Some(l)));
        for x in rooms {
            if x.on {
                p.area_rooms += x.area;
                p.area_loops += (x.area - x.hole_area).max(0.0);
                p.pipe_m += x.pipe_m();
                p.need_w += x.phi;
                p.loops_w += x.covered;
                p.input_w += (x.q + x.q_down) * x.area;
                p.dp_max_kpa = p.dp_max_kpa.max(x.dp_kpa);
                if a > 0.0 {
                    p.w_max = p.w_max.max(x.flow_ls / 1000.0 / a);
                }
                p.flow_lh += x.flow_ls * x.loops as f64 * 3600.0;
                if let Some(f) = &x.floor {
                    let name = f.board.clone().unwrap_or_else(|| f.assembly.clone());
                    if !p.systems.contains(&name) {
                        p.systems.push(name);
                    }
                }
            } else {
                let w = if x.insulate {
                    x.transit_ins_w
                } else {
                    x.transit_w
                } + x.spiral.as_ref().map_or(0.0, |r| r.output_w);
                if w > 0.0 {
                    p.area_transit += x.area;
                    p.need_w += x.phi;
                    p.transit_w += w;
                    p.input_w += w;
                }
            }
        }
        p.flow_kgh = p.flow_lh * rho / 1000.0;
        p.water_l = p.pipe_m * a * 1000.0;
        p
    };
    let manifolds = d
        .manifolds
        .iter()
        .map(|m| {
            let loops = part(Some(m.level));
            let rad_w: f64 = m.radiators.iter().map(|r| r.output_w).sum();
            ManifoldBalance {
                level: m.level,
                name: m.config.name(),
                outlets: m.config.circuits(),
                taken: m.config.needed(),
                supply_c: s.supply_c,
                return_c: ret,
                flow_lh: m.flow_ls * 3600.0,
                flow_kgh: m.flow_ls * 3600.0 * rho / 1000.0,
                input_w: loops.input_w + rad_w,
                feed_w: m.feed.as_ref().map(|f| f.velocity),
                head_kpa: m.dp_kpa,
                loops,
            }
        })
        .collect();
    Balance {
        all: part(None),
        manifolds,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A loop off a return never crosses itself nor leaves its field, in
    /// rooms of many shapes with holes cut out at their corners, along
    /// their walls and inside, come in to from every side, short and
    /// long (George 2026-11-30: a hole in 1.01 made the meanders cross
    /// the ring).
    #[test]
    fn loops_off_a_return_never_cross_round_holes() {
        use glam::DVec2;
        let r = |x0: f64, y0: f64, x1: f64, y1: f64| {
            vec![
                DVec2::new(x0, y0),
                DVec2::new(x1, y0),
                DVec2::new(x1, y1),
                DVec2::new(x0, y1),
            ]
        };
        let rooms: Vec<Vec<DVec2>> = vec![
            r(0.0, 0.0, 3.0, 4.2),
            r(0.0, 0.0, 5.5, 3.2),
            r(0.0, 0.0, 1.8, 6.0),
            // an L
            vec![
                DVec2::new(0.0, 0.0),
                DVec2::new(5.0, 0.0),
                DVec2::new(5.0, 2.0),
                DVec2::new(2.2, 2.0),
                DVec2::new(2.2, 4.5),
                DVec2::new(0.0, 4.5),
            ],
        ];
        let mut cases = 0;
        let mut laid = 0;
        for room in &rooms {
            let (lo, hi) = room
                .iter()
                .fold((DVec2::MAX, DVec2::MIN), |(l, h), p| (l.min(*p), h.max(*p)));
            let (w, d) = (hi.x - lo.x, hi.y - lo.y);
            let holes: Vec<Vec<Vec<DVec2>>> = vec![
                vec![],
                // a corner each
                vec![r(lo.x, hi.y - d * 0.45, lo.x + w * 0.3, hi.y)],
                vec![r(hi.x - w * 0.35, hi.y - d * 0.3, hi.x, hi.y)],
                vec![r(lo.x, lo.y, lo.x + w * 0.4, lo.y + d * 0.25)],
                vec![r(hi.x - w * 0.3, lo.y, hi.x, lo.y + d * 0.5)],
                // along a wall, in its middle
                vec![r(lo.x + w * 0.35, hi.y - d * 0.3, lo.x + w * 0.65, hi.y)],
                vec![r(lo.x, lo.y + d * 0.4, lo.x + w * 0.3, lo.y + d * 0.6)],
                // two corners
                vec![
                    r(lo.x, hi.y - d * 0.3, lo.x + w * 0.3, hi.y),
                    r(hi.x - w * 0.3, lo.y, hi.x, lo.y + d * 0.3),
                ],
                // inside, off the walls
                vec![r(
                    lo.x + w * 0.35,
                    lo.y + d * 0.35,
                    lo.x + w * 0.65,
                    lo.y + d * 0.6,
                )],
            ];
            for hs in &holes {
                let o = return_field(room, hs);
                let n = o.len();
                // in by the middle of every side
                for i in 0..n {
                    let from = (o[i] + o[(i + 1) % n]) / 2.0;
                    let round = perimeter_of(&o);
                    for k in [0.3, 0.7, 1.0, 1.4, 2.0, 3.0] {
                        for t in [0.1, 0.15, 0.2, 0.3] {
                            cases += 1;
                            let Some(pass) = ring_for(&o, from, round * k, PASS_OVER, t) else {
                                continue;
                            };
                            let Some(pts) = pass_ring(&o, from, &pass, t) else {
                                continue;
                            };
                            laid += 1;
                            assert!(
                                simple_ring(&pts),
                                "crossing: room {room:?} holes {hs:?} from {from:?} k {k} t {t}: {pts:?}"
                            );
                            for p in &pts {
                                assert!(
                                    polygon::contains(&o, *p),
                                    "out of its field: {p:?} room {room:?} holes {hs:?}"
                                );
                            }
                        }
                    }
                }
            }
        }
        // most of them are laid
        assert!(laid * 10 >= cases * 6, "{laid} of {cases}");
    }

    #[test]
    fn every_system_board_names_its_bending_radius() {
        // the makers' sheets give each pipe board a least bending radius;
        // where a maker asks a distance off the walls it is read too
        for b in boards().iter().filter(|b| b.ufh.is_some()) {
            let u = b.ufh.as_ref().unwrap();
            assert!(u.bend_d.is_some_and(|k| k > 0.0), "{}", b.name);
            assert!(u.wall_mm.is_none_or(|w| w > 50.0), "{}", b.name);
        }
    }

    #[test]
    fn a_radiator_on_the_manifold_covers_the_room_with_its_floor() {
        use creabim_core::catalogue::radiators::{Panel, PanelKind};
        use creabim_core::{Document, Element, Room, Transaction};
        use glam::DVec2;
        let mut doc = Document::from_model(creabim_core::sample::sample_house());
        let level = doc.model().levels().next().unwrap().0.id;
        let mut r = Room::new(level, DVec2::new(2.5, 3.0));
        r.number = "1.01".into();
        r.ufh = Some(Underfloor {
            spacing: 0.3,
            loops: 1,
            ..Underfloor::default()
        });
        doc.commit(Transaction::new("room").insert(Element::new("Kúpeľňa", ElementKind::Room(r))))
            .unwrap();
        let plain = design(
            doc.model(),
            &heatloss::Opts::default(),
            &Settings::default(),
        );
        let p = Panel {
            kind: PanelKind::ALL[2],
            height: 600,
            length: 1600,
            range: 0,
        };
        let (tx, rad) = creabim_core::objects::place(
            doc.model(),
            &p.object(),
            level,
            DVec2::new(2.5, 3.0),
            0.0,
        );
        doc.commit(tx).unwrap();
        let s = Settings {
            radiators: vec![rad],
            ..Settings::default()
        };
        let d = design(doc.model(), &heatloss::Opts::default(), &s);
        let (a, b) = (&plain.rooms[0], &d.rooms[0]);
        assert_eq!(a.radiators_w, 0.0);
        assert!(b.radiators_w > 0.0, "{b:?}");
        assert!((b.space_covered - (b.covered + b.radiators_w)).abs() < 1e-9);
        assert_eq!(b.ok, b.covered + b.radiators_w >= b.phi * 0.98);
    }

    #[test]
    fn radiators_share_one_outlet_unless_given_their_own() {
        use creabim_core::catalogue::radiators::{Panel, PanelKind};
        use creabim_core::catalogue::ufhmanifold::{manifold, ManifoldConfig, Range};
        use creabim_core::{Document, Element, Room, Transaction};
        use glam::DVec2;
        let mut doc = Document::from_model(creabim_core::sample::sample_house());
        let level = doc.model().levels().next().unwrap().0.id;
        let mut r = Room::new(level, DVec2::new(2.5, 3.0));
        r.number = "1.01".into();
        r.ufh = Some(Underfloor {
            spacing: 0.15,
            loops: 1,
            ..Underfloor::default()
        });
        doc.commit(Transaction::new("room").insert(Element::new("Kúpeľňa", ElementKind::Room(r))))
            .unwrap();
        let unit = manifold(&ManifoldConfig {
            range: Range::for_pipe("HERZ"),
            loops: 1,
            extra: 1,
            cabinet: Default::default(),
            mixing: false,
            right: false,
        });
        let (tx, _) =
            creabim_core::objects::place(doc.model(), &unit, level, DVec2::new(1.0, 1.0), 0.0);
        doc.commit(tx).unwrap();
        let p = Panel {
            kind: PanelKind::ALL[2],
            height: 600,
            length: 800,
            range: 0,
        };
        let mut rads = vec![];
        for x in [3.0, 5.0, 7.0] {
            let (tx, id) = creabim_core::objects::place(
                doc.model(),
                &p.object(),
                level,
                DVec2::new(x, 1.0),
                0.0,
            );
            doc.commit(tx).unwrap();
            rads.push(id);
        }
        let shared = Settings {
            radiators: rads.clone(),
            ..Settings::default()
        };
        let d = design(doc.model(), &heatloss::Opts::default(), &shared);
        let m = &d.manifolds[0];
        assert_eq!(m.config.extra, 1, "one outlet for all three");
        let first: Vec<_> = m.radiators.iter().filter(|r| r.at_manifold).collect();
        assert_eq!(first.len(), 1);
        assert_eq!(first[0].id, rads[0], "the branch starts at the nearest");
        // each stretch 2 m on from the last, both ways × 1.2
        for r in &m.radiators[1..] {
            assert!((r.length - 2.0 * 1.2 * 2.0).abs() < 1e-6, "{}", r.length);
        }
        // the first stretch carries all three radiators' flow
        let flow = |r: &RadiatorFeed| r.pipe.as_ref().unwrap().flow_ls;
        let all: f64 = m.radiators.iter().map(flow).sum::<f64>();
        assert!(flow(first[0]) > flow(&m.radiators[2]) * 2.5 && flow(first[0]) < all);
        assert_eq!(m.circuits.iter().filter(|c| c.radiator).count(), 1);
        // a radiator's branch is throttled on its own valve, never by
        // splitting the loops
        assert!(m.circuits.iter().all(|c| !(c.radiator && c.under)));
        assert!(m.split.is_none() || m.circuits.iter().any(|c| !c.radiator && c.under));
        // one given an outlet of its own: two outlets
        let own = Settings {
            own_outlet: vec![rads[2]],
            ..shared
        };
        let d = design(doc.model(), &heatloss::Opts::default(), &own);
        let m = &d.manifolds[0];
        assert_eq!(m.config.extra, 2);
        assert_eq!(m.circuits.iter().filter(|c| c.radiator).count(), 2);
        let last = m.radiators.iter().find(|r| r.id == rads[2]).unwrap();
        assert!(last.own && last.at_manifold);
        assert!((last.length - 2.0 * 1.2 * 6.0).abs() < 1e-6);
    }

    #[test]
    fn loops_are_cut_from_whole_coils() {
        assert_eq!(coils(&[90.0, 80.0, 60.0, 40.0, 20.0], 200.0), 2);
        assert_eq!(coils(&[110.0, 100.0, 95.0], 200.0), 2);
        assert_eq!(coils(&[], 200.0), 0);
    }

    #[test]
    fn the_characteristic_and_the_limit_flux() {
        let k = k_h(0.15, 0.1, 1.2, 0.016);
        assert!(k > 3.0 && k < 4.0, "{k}");
        assert!(k_h(0.1, 0.02, 1.2, 0.016) > k_h(0.3, 0.02, 1.2, 0.016));
        // a screed that conducts better gives more
        assert!(k_h(0.15, 0.02, 1.4, 0.016) > k_h(0.15, 0.02, 1.2, 0.016));
        assert!((d_theta_h(35.0, 30.0, 20.0) - 12.33).abs() < 0.05);
        assert!((q_limit(20.0, false) - 99.7).abs() < 0.5);
        assert!(q_limit(24.0, true) > 90.0 && q_limit(30.0, false) == 0.0);
        assert_eq!(finish_r("Keramická dlažba"), 0.02);
        assert_eq!(finish_r("Oak parquet"), 0.1);
        assert_eq!(finish_r("Koberec"), 0.15);
    }

    #[test]
    fn rooms_get_a_spacing_loops_and_a_flow() {
        use creabim_core::{Document, Element, Room, Transaction};
        use glam::DVec2;
        let mut doc = Document::from_model(creabim_core::sample::sample_house());
        let level = doc.model().levels().next().unwrap().0.id;
        let mut tx = Transaction::new("rooms");
        for (name, number, at, on) in [
            ("Kúpeľňa", "1.01", DVec2::new(2.5, 3.0), true),
            ("Obývacia izba", "1.02", DVec2::new(8.0, 3.0), false),
        ] {
            let mut r = Room::new(level, at);
            r.number = number.into();
            r.floor_finish = "dlažba".into();
            if on {
                r.ufh = Some(Underfloor {
                    spacing: 0.15,
                    loops: 1,
                    ..Underfloor::default()
                });
            }
            tx = tx.insert(Element::new(name, ElementKind::Room(r)));
        }
        doc.commit(tx).unwrap();
        let d = design(
            doc.model(),
            &heatloss::Opts::default(),
            &Settings::default(),
        );
        assert_eq!(d.rooms.len(), 2);
        assert!(d.no_manifold);
        let (bath, living) = (&d.rooms[0], &d.rooms[1]);
        // the bathroom keeps its own spacing, the living room gets one
        assert!(bath.on && bath.manual && bath.spacing == 0.15);
        assert!(!living.on && SPACINGS.contains(&living.spacing));
        for x in &d.rooms {
            assert!(x.loop_len <= MAX_LOOP_M + 2.0 * x.feed + 1e-9, "{x:?}");
            assert!(x.loops >= 1 && x.flow_ls > 0.0 && x.dp_kpa > 0.0);
            assert!(x.q <= x.q_limit + 1e-9 && x.finish_r == 0.02);
            assert!((x.covered - x.area * x.q).abs() < 1e-9);
        }
        // 33 m² of bathroom at 150 mm: more than one loop of 100 m
        assert!(bath.loops >= 2);
        // only the rooms that have it count for the manifold
        assert_eq!(d.loops, bath.loops);
        assert!((d.flow_ls - bath.flow_ls * bath.loops as f64).abs() < 1e-12);
        // the manifold's circuits: the bathroom's loops, the index one
        // wide open (HERZ 8531 kv 1.5), the others preset to match
        let m = &d.manifolds[0];
        assert_eq!(m.circuits.len(), bath.loops as usize);
        assert_eq!(m.circuits.iter().filter(|c| c.index).count(), 1);
        let open = crate::herzvalves::dp_kpa(bath.flow_ls * 3.6, 1.5);
        assert!((m.dp_kpa - (bath.dp_kpa + open)).abs() < 1e-9);
        assert!(m.circuits.iter().all(|c| c.preset.is_some()));
        assert!((d.head_kpa - (m.dp_kpa + MANIFOLD_KPA) * 1.1).abs() < 1e-9);
        // the bill: the edge strip round the bathroom, ball valves
        let b = bill(&d);
        assert!(b
            .iter()
            .any(|l| l.code == "3F08002A" && (l.quantity - bath.perimeter).abs() < 1e-9));
        assert!(b.iter().any(|l| l.code == "1220513"));
        assert!(b
            .iter()
            .any(|l| l.code == "1609803" && l.quantity == 2.0 * bath.loops as f64));
    }

    #[test]
    fn each_loop_keeps_its_own_spacing() {
        use creabim_core::{Document, Element, Room, Transaction};
        use glam::DVec2;
        let mut doc = Document::from_model(creabim_core::sample::sample_house());
        let level = doc.model().levels().next().unwrap().0.id;
        let mut r = Room::new(level, DVec2::new(2.5, 3.0));
        r.number = "1.01".into();
        r.floor_finish = "dlažba".into();
        r.ufh = Some(Underfloor {
            spacing: 0.15,
            loops: 2,
            loop_spacing: vec![0.15, 0.3],
            ..Underfloor::default()
        });
        doc.commit(Transaction::new("room").insert(Element::new("Kúpeľňa", ElementKind::Room(r))))
            .unwrap();
        let d = design(
            doc.model(),
            &heatloss::Opts::default(),
            &Settings::default(),
        );
        let x = &d.rooms[0];
        assert_eq!(x.parts.len(), 2);
        let (a, b) = (&x.parts[0], &x.parts[1]);
        assert!(a.spacing == 0.15 && b.spacing == 0.3);
        // the denser loop gives more and takes more pipe per square metre
        assert!(a.q > b.q, "{a:?} {b:?}");
        assert!(a.length / a.area > b.length / b.area);
        assert!((x.covered - (a.covered + b.covered)).abs() < 1e-9);
        // the manifold's circuits carry each loop's own flow
        let m = &d.manifolds[0];
        assert_eq!(m.circuits.len(), 2);
        let f: f64 = x.parts.iter().map(|p| p.flow_ls).sum();
        assert!((d.flow_ls - f).abs() < 1e-12);
    }
}
