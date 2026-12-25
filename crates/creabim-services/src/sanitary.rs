//! Foul drainage, as PilonDesigner's `SanitaryAnalyzer` (STN EN 12056-2,
//! system I, STN 73 6760): the waste flow Qww = K·√ΣDU, no less than the
//! largest fixture's DU; a horizontal pipe carries it half full on its
//! fall, a connecting pipe is its fixture's DN, a stack is sized by the
//! capacity of its DN; nothing downstream of a WC under DN 100, and no
//! pipe smaller than one draining into it.

use crate::model::{self, ModelNetwork};
use crate::network::{NodeKind, PipeSize};
use crate::settings::Settings;
use crate::storm::{fill_for, partial_flow};
use creabim_core::{ElementId, Model};

/// The design of a drainage system.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct DrainSettings {
    /// The frequency factor K of STN EN 12056-2 table 3, as Techcon
    /// offers it (George 2026-12-04): 0.5 homes, 0.7 schools and hospitals,
    /// 1.0 public toilets, 1.2 laboratories.
    pub k: f64,
    /// The filling of a horizontal pipe, h/d.
    pub fill: f64,
    pub min_slope: f64,
    pub min_slope_branch: f64,
    /// The fall taken where none is drawn.
    pub slope_if_none: f64,
    pub kb_mm: f64,
    /// Below it, solids may settle, m/s.
    pub min_velocity: f64,
    /// The least DN downstream of a WC.
    pub min_dn_wc: f64,
    /// Branches swept into the stack (its greater capacity); files
    /// before the fitting was chosen.
    pub swept: bool,
    /// The fitting the branches join the stacks with.
    pub fitting: StackFitting,
    /// A trap's water seal, mm (STN 73 6760: 50 to a foul pipe), and
    /// what evaporates from it while unused, mm (0,5 mm a day for two
    /// weeks: Sokol, Peráčková 2023).
    pub trap_mm: f64,
    pub evaporated_mm: f64,
    /// The filling f a stack's air demand is reckoned at (Wyly-Eaton:
    /// the water no more than a quarter to a third of the stack's
    /// section; IAPMO/ASPE White Paper 2-2024, 2.1).
    pub stack_fill: f64,
}

/// The fitting a branch joins a stack with. STN EN 12056-2 table 11
/// knows square and swept entries; which is which, and the warnings, are
/// after Sokol and Peráčková (STU Bratislava: Optimalizácia
/// hydraulických pomerov v kanalizačných systémoch budov, 2025; ASB
/// "Použitie kanalizačných tvaroviek a ich vplyv na hydraulické pomery v
/// odpadovom potrubí", 2025; George 2026-12-04): a DN 100 stack of nine
/// storeys simulated with six fittings at 2, 4 and 6 l/s.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum StackFitting {
    /// 88,5° branch without a swept entry: a square entry.
    #[default]
    Square88,
    /// 88,5° branch with a swept entry.
    Swept88,
    /// 45° branch.
    Y45,
    /// 67° branch.
    Y67,
    /// Ball (spherical) branch.
    Ball,
    /// A Sovent aerator.
    Sovent,
}

impl StackFitting {
    pub const ALL: [StackFitting; 6] = [
        Self::Square88,
        Self::Swept88,
        Self::Y45,
        Self::Y67,
        Self::Ball,
        Self::Sovent,
    ];
    pub fn name(self) -> &'static str {
        match self {
            Self::Square88 => "88.5° branches without a swept entry",
            Self::Swept88 => "88.5° branches with a swept entry",
            Self::Y45 => "45° branches",
            Self::Y67 => "67° branches",
            Self::Ball => "ball branches",
            Self::Sovent => "Sovent aerators",
        }
    }
    /// It counts as a swept entry of STN EN 12056-2 table 11: the two
    /// that closed the stack's air core least (30 %) and kept the seals
    /// to 4 l/s. The others, and a Sovent (its maker's capacity), are
    /// taken as square entries.
    pub fn swept(self) -> bool {
        matches!(self, Self::Swept88 | Self::Y45)
    }
    /// The angle α the branch joins at, for Dobromyslov's negative
    /// pressure; none for a Sovent (its stack needs no assessment).
    pub fn angle(self) -> Option<f64> {
        match self {
            Self::Y45 => Some(45.0),
            Self::Y67 => Some(67.0),
            Self::Sovent => None,
            _ => Some(88.5),
        }
    }
}

impl DrainSettings {
    /// The fitting, a file before it was chosen by its "swept".
    pub fn fitting(&self) -> StackFitting {
        if self.swept && self.fitting == StackFitting::Square88 {
            StackFitting::Swept88
        } else {
            self.fitting
        }
    }
}

/// What the simulations warn of for a stack: its fitting, its flow, a WC
/// on it and the storeys of the building.
pub fn fitting_warning(f: StackFitting, flow_ls: f64, branch_dn: f64) -> Option<&'static str> {
    match f {
        StackFitting::Square88 if branch_dn >= 90.0 => Some(
            "88.5° branches without a swept entry for branches of DN 90 and more (a WC) draw the trap seals (Sokol, Peráčková, STU): use 88.5° with a swept entry.",
        ),
        StackFitting::Y45 => Some(
            "45° branches: the branch pipe may fill and draw its traps (Sokol, Peráčková 2023): not recommended on stacks.",
        ),
        StackFitting::Y67 if flow_ls > 2.0 => Some(
            "67° branches draw the trap seals above 2 l/s in the stack (Sokol, Peráčková, STU): only for low buildings.",
        ),
        StackFitting::Ball if flow_ls > 2.0 => Some(
            "Ball branches draw the trap seals at 4 l/s and fill the idle branches below (Sokol, Peráčková, STU): as few as possible.",
        ),
        StackFitting::Sovent => Some(
            "Sovent: the stack's capacity is its maker's; taken here as square entries.",
        ),
        _ => None,
    }
}

/// The negative pressure a stack's flow draws, Pa (Dobromyslov, as
/// Sokol and Peráčková 2023 eq. 1 give it): `q_ls` the stack's flow,
/// `d_stack`, `d_branch` the inner diameters, m, `alpha` the angle the
/// branches join at.
pub fn negative_pressure(q_ls: f64, d_stack: f64, d_branch: f64, alpha: f64) -> f64 {
    if q_ls <= 0.0 || d_stack <= 0.0 || d_branch <= 0.0 {
        return 0.0;
    }
    let q = q_ls / 1000.0;
    let a = (1.0 + alpha.to_radians().cos()) * d_stack * d_stack;
    3590.0 * (q / a).powf(1.667) / (d_stack / d_branch).powf(0.71)
}

/// What a trap resists, Pa (Sokol, Peráčková 2023 eq. 4):
/// 1,1·ρ·g·(h − h0).
pub fn trap_resistance(trap_mm: f64, evaporated_mm: f64) -> f64 {
    1.1 * 999.0 * 9.81 * ((trap_mm - evaporated_mm).max(0.0) / 1000.0)
}

/// From this height a stack with a direct vent must be assessed for its
/// negative pressure, m (Sokol, Peráčková 2023, 2.2).
pub const STACK_ASSESS_M: f64 = 70.0;
/// From this height Δpmax and Δpop together must stay within what the
/// traps resist, m (Sokol, Peráčková 2023, 2.2).
pub const STACK_SUM_M: f64 = 100.0;
/// The most the air drawn into a stack may lose, Pa (STN EN 12056-1, as
/// Sokol and Peráčková 2023, 2.2 give it).
pub const AIR_LOSS_MAX: f64 = 250.0;
/// The atmosphere's pressure, Pa (standard).
pub const ATMOSPHERE_PA: f64 = 101_325.0;

/// The air a stack's flow draws in, m³/s (Wyly-Eaton, as Sokol and
/// Peráčková 2023 eq. 2 give it): 1,5·Q·(1 − f)/f.
pub fn air_demand(q_ls: f64, f: f64) -> f64 {
    let f = f.clamp(0.01, 1.0);
    1.5 * q_ls.max(0.0) / 1000.0 * (1.0 - f) / f
}

/// What that air loses on its way down from the vent, Pa (Sokol,
/// Peráčková 2023 eq. 3): 2240·Qa^1,85·L/(d⁵·pa), `l_m` the stack and its
/// vent, `d` the stack's inner diameter, m.
pub fn air_loss(q_ls: f64, f: f64, l_m: f64, d: f64) -> f64 {
    if d <= 0.0 {
        return 0.0;
    }
    2240.0 * air_demand(q_ls, f).powf(1.85) * l_m / (d.powi(5) * ATMOSPHERE_PA)
}

/// A stack's pressures: what its flow draws and what its air loses.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct StackPressure {
    /// Δpmax, Pa.
    pub negative: f64,
    /// Δpop, Pa.
    pub air: f64,
    /// The height of the stack it is part of, m.
    pub height: f64,
}

impl StackPressure {
    /// What is held against the traps: Δpmax, above 100 m with Δpop.
    pub fn against_traps(&self) -> f64 {
        if self.height > STACK_SUM_M {
            self.negative + self.air
        } else {
            self.negative
        }
    }
}

impl Default for DrainSettings {
    fn default() -> Self {
        DrainSettings {
            k: 0.5,
            fill: 0.5,
            min_slope: 0.01,
            min_slope_branch: 0.02,
            slope_if_none: 0.02,
            kb_mm: 1.0,
            min_velocity: 0.7,
            min_dn_wc: 100.0,
            swept: false,
            fitting: StackFitting::Square88,
            trap_mm: 50.0,
            evaporated_mm: 7.0,
            stack_fill: 0.25,
        }
    }
}

/// A stack's offset more than this from the upright is a bend that
/// widens it (STN 73 6760, after Peráčková, TZB-info 2018), degrees.
pub const OFFSET_MAX_DEG: f64 = 45.0;
/// The least fall of a bent stack's lying part (the same).
pub const OFFSET_SLOPE: f64 = 0.02;
/// The stacks' DN by STN EN 12056-2 table 11 (Peráčková 2018 tab. 2),
/// the next of which a bent stack takes.
const STACK_DN: [f64; 6] = [70.0, 90.0, 100.0, 125.0, 150.0, 200.0];

/// A pipe's DN from its inner diameter (STN EN 12056-2, table 2 after
/// PilonDesigner's).
pub fn dn_of_inner(inner_mm: f64) -> f64 {
    const T: [(f64, f64); 15] = [
        (30.0, 26.0),
        (40.0, 34.0),
        (50.0, 44.0),
        (56.0, 49.0),
        (60.0, 56.0),
        (70.0, 68.0),
        (80.0, 75.0),
        (90.0, 79.0),
        (100.0, 96.0),
        (125.0, 113.0),
        (150.0, 146.0),
        (200.0, 184.0),
        (225.0, 207.0),
        (250.0, 230.0),
        (300.0, 290.0),
    ];
    T.iter()
        .filter(|t| inner_mm + 0.5 >= t.1)
        .map(|t| t.0)
        .fold(0.0, f64::max)
}

/// A stack's capacity, l/s, by its DN (STN EN 12056-2, table 11): with
/// branches entering squarely or swept.
pub fn stack_capacity(dn: f64, swept: bool) -> f64 {
    const T: [(f64, f64, f64); 8] = [
        (60.0, 0.5, 0.7),
        (70.0, 1.5, 2.0),
        (80.0, 2.0, 2.6),
        (90.0, 2.7, 3.5),
        (100.0, 4.0, 5.2),
        (125.0, 5.8, 7.6),
        (150.0, 9.5, 12.4),
        (200.0, 16.0, 21.0),
    ];
    T.iter()
        .filter(|t| dn >= t.0)
        .map(|t| if swept { t.2 } else { t.1 })
        .fold(0.0, f64::max)
}

#[derive(Clone, Debug, PartialEq)]
pub struct PipeResult {
    pub id: ElementId,
    /// The flow it is sized for: Qww, no less than the largest DU of a
    /// fixture draining through it (STN EN 12056-2 čl. 6.3.4 b), l/s.
    pub flow_ls: f64,
    /// Qww = K·√ΣDU alone (čl. 6.3.1), l/s.
    pub qww_ls: f64,
    /// The largest DU of a fixture draining through it, l/s.
    pub max_du: f64,
    pub sum_du: f64,
    pub fixtures: usize,
    pub stack: bool,
    pub size: String,
    pub proposed: String,
    pub proposed_mm: f64,
    /// The DN its fixtures or a WC ask for.
    pub required_dn: f64,
    /// Its fall, as drawn or as taken.
    pub slope: f64,
    pub no_slope: bool,
    pub too_flat: bool,
    /// A lying pipe climbing the way the water goes (George 2026-12-10:
    /// a D50 rising 1 cm into the stack): its upstream end lower.
    pub uphill: bool,
    /// h/d it runs at, and its velocity.
    pub fill: f64,
    pub velocity_ms: f64,
    /// What it carries: half full, or a stack's capacity, l/s.
    pub capacity_ls: f64,
    /// Too slow: solids may settle.
    pub slow: bool,
    /// Even the largest size is too small.
    pub over: bool,
    /// A stack: what its branch fitting warns of.
    pub fitting_warn: Option<&'static str>,
    /// A stack: the pressures of its flow and air.
    pub negative_pa: Option<StackPressure>,
    /// A Wavin AS+ or SiTech+ stack's installation noise at its flow,
    /// dB(A), with the sound-insulating clip and with the double one
    /// (Wavin's tests at 2 and 4 l/s, P-BA 62 to 64/2019, 9/2020).
    pub noise_db: Option<(f64, f64)>,
    /// A stack's piece: which stack it belongs to (the same number for
    /// every piece of one stack, the pieces upright one on the other), so
    /// a stack cut by its branches into several pipes is told once.
    pub stack_of: Option<usize>,
    /// In a stack under a bend more than 45° from the upright: one DN
    /// wider than its flow asks (STN 73 6760, Peráčková 2018).
    pub offset_wider: bool,
    /// The stack's main vent (hlavné vetracie potrubie): an upright piece
    /// of a stack over its highest branch, carrying no waste, up to where
    /// it takes in air. It keeps the stack's DN (STN EN 12056-2 table 11
    /// gives one DN for "odpadní potrubí a hlavní větrací potrubí", after
    /// Ondroušek, VVI 4/2002).
    pub vent: bool,
    /// An upright piece of a fixture's connecting pipe, its fall H (STN
    /// 73 6760 tab. 6), no stack ([`crate::drainnorm::drops`]).
    pub drop: bool,
    /// A collector (zvodové potrubie): from the stacks' feet on, or in
    /// the ground; sized by STN 73 6760 tab. 13 where its table is there.
    pub collector: bool,
    /// Faster than the norm allows a collector (čl. 6.5.1.3).
    pub fast: bool,
    /// The WCs it takes.
    pub wcs: usize,
    /// The proposed size's inner diameter, mm.
    pub proposed_inner_mm: f64,
    /// It carries only a condensate (from an HL21 drip funnel): no DU,
    /// checked by STN 73 6760 čl. 9.4 (George 2026-12-11: its rows read
    /// all zeros).
    pub condensate: bool,
}

/// A fixture's connecting pipe (pripájacie potrubie) from its trap to the
/// stack or the collector it joins: what STN 73 6760 tab. 6 limits.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BranchRun {
    /// The farthest fixture on it.
    pub fixture: Option<ElementId>,
    /// Its pipes, the last the one joining the stack or collector.
    pub pipes: Vec<ElementId>,
    pub last: ElementId,
    /// Its developed length, its fall down upright pieces (H) and its
    /// bends of more than 67°, m and count.
    pub length: f64,
    pub drop: f64,
    pub bends: usize,
    /// The fixtures it takes, the traps among them (a dishwasher by the
    /// sink drains by its hose into the sink's), and it joins a
    /// collector, not a stack.
    pub fixtures: usize,
    pub traps: usize,
    pub into_collector: bool,
}

/// A piece of a collector, for the spacing of its cleanouts.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CollectorPiece {
    pub pipe: ElementId,
    pub down: [f64; 3],
    pub up: [f64; 3],
    pub length: f64,
    pub dn: f64,
}

/// The installation noise of a Wavin stack at a flow, dB(A): with the
/// sound-insulating clip and with the double clip; between Wavin's
/// figures at 2 and 4 l/s along a line, held at 2 l/s below.
pub fn stack_noise(pipe_type: &str, flow_ls: f64) -> Option<(f64, f64)> {
    let ((a2, a4), (b2, b4)) = match pipe_type {
        "WAS" => ((14.0, 19.0), (10.0, 13.0)),
        "WSI" => ((21.0, 25.0), (13.0, 16.0)),
        _ => return None,
    };
    let f = ((flow_ls - 2.0) / 2.0).max(0.0);
    Some((a2 + (a4 - a2) * f, b2 + (b4 - b2) * f))
}

/// The limit Wavin's figures are held against: DIN 4109, 30 dB(A).
pub const NOISE_LIMIT_DB: f64 = 30.0;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct DrainResult {
    pub pipes: Vec<PipeResult>,
    pub sum_du: f64,
    pub fixtures: usize,
    /// The flow at the outlet the pipes are sized for: Qww, no less than
    /// the largest DU (STN EN 12056-2 čl. 6.3.4 b), l/s.
    pub flow_ls: f64,
    /// Qww = K·√ΣDU at the outlet (čl. 6.3.1; George's PDF of the norm
    /// 2026-12-13: Qww is the formula alone), and the largest DU, l/s.
    pub qww_ls: f64,
    pub max_du: f64,
    /// The frequency factor K it was calculated with.
    pub k_used: f64,
    /// The outlet pipe (the network's last piece, where the drain leaves
    /// into its outlet) at the DN the calculation proposes: DN, filling
    /// h/d and velocity at Qww.
    pub outlet_dn: f64,
    pub outlet_fill: f64,
    pub outlet_velocity: f64,
    /// The same pipe as drawn (George 2026-12-13: the window wrote the
    /// proposed DN 100 of a drawn DN 150 and said not which pipe): its
    /// element, DN, fall, filling and velocity at Qww and its capacity
    /// Qmax at 70 % (STN 73 6760 tab. 13; none off the table).
    pub outlet_pipe: Option<ElementId>,
    pub outlet_drawn_dn: f64,
    pub outlet_slope: f64,
    pub outlet_drawn_fill: f64,
    pub outlet_drawn_velocity: f64,
    pub outlet_capacity: Option<f64>,
    /// What it leaves into: the object whose connection is at its end
    /// (a cesspit, a manhole), if any.
    pub outlet_into: Option<ElementId>,
    pub stacks: usize,
    pub unmatched: Vec<String>,
    pub unreached: usize,
    pub open_ends: usize,
    /// What the traps resist, Pa.
    pub trap_pa: f64,
    /// The connecting pipes (STN 73 6760 tab. 6).
    pub branches: Vec<BranchRun>,
    /// Each stack (by [`PipeResult::stack_of`]) and how far its foot is
    /// from the outlet along the pipes, m (čl. 6.4.2.1).
    pub stack_distance: Vec<(usize, f64)>,
    /// The collectors' pieces: pipe, downstream and upstream end (m in
    /// the model), length, DN (tab. 14).
    pub collector_pieces: Vec<CollectorPiece>,
    /// The stacks standing on the collectors: their pipes and their
    /// foot (a cleanout on the stack opens the collector, čl. 6.3.1.2.2).
    pub collector_feet: Vec<(Vec<ElementId>, [f64; 3])>,
    /// Where the drain leaves into its outlet (a cesspit, a manhole, the
    /// sewer): the network's root, m.
    pub outlet_at: Option<[f64; 3]>,
    /// Where a collector turns in an elbow: the pipe after it and the
    /// angle, degrees (čl. 6.5.2.3).
    pub collector_bends: Vec<(ElementId, f64)>,
    /// The norm's tables were there: collectors and connecting pipes as
    /// STN 73 6760 has them.
    pub norm: bool,
}

/// Foul drainage `code` of the model, calculated.
pub fn run(model: &Model, code: &str, fx: &Settings, s: &DrainSettings) -> Option<DrainResult> {
    let m = model::build(model, code, fx)?;
    let ctx = Context {
        drops: crate::drainnorm::drops(model),
        ground: crate::drainnorm::in_ground(model),
        condensate: crate::drainnorm::condensate_pipes(model),
        norm: crate::drainnorm::DrainNorm::of(model),
        branch: m
            .fixtures
            .iter()
            .flatten()
            .filter_map(|&id| Some((id, crate::drainnorm::branch_key(model, model.get(id)?))))
            .collect(),
    };
    let mut out = calc(&m, s, &ctx);
    // what the drain leaves into: an object with a connection at the
    // outlet's end, in plan
    if let Some(at) = out.outlet_at {
        out.outlet_into = model
            .iter()
            .find(|e| {
                creabim_core::fixture::connectors(model, e)
                    .iter()
                    .any(|c| (c.at.x - at[0]).hypot(c.at.y - at[1]) <= OUTLET_REACH)
            })
            .map(|e| e.id);
    }
    Some(out)
}

/// How near in plan an object's connection must be to the outlet's end
/// to be what the drain leaves into, m.
const OUTLET_REACH: f64 = 0.3;

/// What the calculation takes from the model besides its network.
#[derive(Default)]
struct Context {
    /// The fixtures' drops ([`crate::drainnorm::drops`]).
    drops: Vec<ElementId>,
    /// The pipes in the ground ([`crate::drainnorm::in_ground`]).
    ground: Vec<ElementId>,
    /// The pipes condensate drains into ([`crate::drainnorm::condensate_pipes`]).
    condensate: Vec<ElementId>,
    norm: crate::drainnorm::DrainNorm,
    /// Each fixture's row of tab. 5 and whether it is a urinal
    /// ([`crate::drainnorm::branch_key`]).
    branch: Vec<(ElementId, (Option<&'static str>, bool))>,
}

fn slope_of(p1: [f64; 3], p2: [f64; 3]) -> f64 {
    let run = ((p2[0] - p1[0]).powi(2) + (p2[1] - p1[1]).powi(2)).sqrt();
    if run < 1e-6 {
        0.0
    } else {
        (p2[2] - p1[2]).abs() / run
    }
}

fn calc(m: &ModelNetwork, s: &DrainSettings, ctx: &Context) -> DrainResult {
    let swept = s.fitting().swept();
    let net = &m.net;
    let n = net.nodes.len();
    let mut out = DrainResult {
        unreached: m.unreached.len(),
        open_ends: m.open_ends.len(),
        trap_pa: trap_resistance(s.trap_mm, s.evaporated_mm),
        ..DrainResult::default()
    };
    // what each node drains: ΣDU, the largest DU, the largest fixture
    // DN, a WC, fixtures
    let mut du = vec![0.0; n];
    let mut max_du = vec![0.0f64; n];
    let mut max_dn = vec![0.0f64; n];
    let mut wc = vec![false; n];
    let mut count = vec![0usize; n];
    let mut wcs = vec![0usize; n];
    // STN 73 6760 tab. 5: the least DN of the connecting pipes, by the
    // fixtures themselves and by how many (and how many urinals) a pipe
    // takes
    let mut tab5 = vec![0.0f64; n];
    let mut urinals = vec![0usize; n];
    for i in net.post_order() {
        let node = &net.nodes[i];
        if let Some(f) = &node.fixture {
            du[i] = f.du;
            max_du[i] = f.du;
            max_dn[i] = f.drain_dn.max(f.connector_nominal_mm);
            let (key, urinal) = m
                .fixtures
                .get(i)
                .copied()
                .flatten()
                .and_then(|id| ctx.branch.iter().find(|b| b.0 == id))
                .map_or((None, false), |b| b.1);
            let key = key.or(f.wc_flusher.then_some("wc_flush_over_6l_or_pressure"));
            tab5[i] = key.and_then(|k| ctx.norm.branch_dn(k)).unwrap_or(0.0);
            urinals[i] = usize::from(urinal);
            wc[i] = f.is_wc;
            wcs[i] = usize::from(f.is_wc);
            count[i] = 1;
            if !f.matched {
                out.unmatched.push(node.name.clone());
            }
        }
        for &c in &node.children {
            du[i] += du[c];
            max_du[i] = max_du[i].max(max_du[c]);
            max_dn[i] = max_dn[i].max(max_dn[c]);
            wc[i] |= wc[c];
            count[i] += count[c];
            wcs[i] += wcs[c];
            tab5[i] = tab5[i].max(tab5[c]);
            urinals[i] += urinals[c];
        }
        tab5[i] = tab5[i].max(ctx.norm.branch_min_for(count[i], urinals[i]));
    }
    // the stacks, the fixtures' drops (STN 73 6760: part of the
    // connecting pipe, its fall H) and the collectors: from the stacks'
    // feet on, or in the ground
    let norm = &ctx.norm;
    let elem = |i: usize| m.pipes.get(i).copied().flatten();
    let dropv: Vec<bool> = (0..n)
        .map(|i| net.nodes[i].is_vertical() && elem(i).is_some_and(|id| ctx.drops.contains(&id)))
        .collect();
    let stackv: Vec<bool> = (0..n)
        .map(|i| net.nodes[i].is_vertical() && !dropv[i])
        .collect();
    let mut stack_up = vec![false; n];
    for i in net.post_order() {
        for &c in &net.nodes[i].children {
            stack_up[i] |= stack_up[c] || stackv[c];
        }
    }
    let mut stack_down = vec![false; n];
    for i in net.pre_order() {
        if let Some(p) = net.nodes[i].parent {
            stack_down[i] = stack_down[p] || stackv[p];
        }
    }
    let ground = |i: usize| elem(i).is_some_and(|id| ctx.ground.contains(&id));
    let collector: Vec<bool> = (0..n)
        .map(|i| {
            let node = &net.nodes[i];
            node.kind == NodeKind::Pipe
                && !node.is_vertical()
                && !stack_down[i]
                && (stack_up[i] || ground(i))
        })
        .collect();
    // a connecting pipe: neither a collector nor carrying a stack
    let branch = |i: usize| !collector[i] && !stack_up[i] && !net.nodes[i].is_vertical();
    let v_min = norm.collector_v.map_or(s.min_velocity, |v| v.0);
    // the pipes carrying only a condensate
    let mut cond = vec![false; n];
    for i in net.post_order() {
        cond[i] = elem(i).is_some_and(|id| ctx.condensate.contains(&id));
        for &c in &net.nodes[i].children {
            cond[i] |= cond[c];
        }
    }
    let condensate: Vec<bool> = (0..n).map(|i| cond[i] && count[i] == 0).collect();
    // Qww = K·√ΣDU (čl. 6.3.1); a pipe carries at least the largest
    // fixture's DU (čl. 6.3.4 b)
    let qww: Vec<f64> = (0..n)
        .map(|i| if du[i] > 0.0 { s.k * du[i].sqrt() } else { 0.0 })
        .collect();
    let q: Vec<f64> = (0..n).map(|i| qww[i].max(max_du[i])).collect();
    // sizes, upstream first
    let mut pick: Vec<Option<PipeSize>> = vec![None; n];
    let mut over = vec![false; n];
    let mut slope = vec![0.0; n];
    let mut no_slope = vec![false; n];
    let mut too_flat = vec![false; n];
    let mut uphill = vec![false; n];
    let mut need = vec![0.0; n];
    for i in 0..n {
        let node = &net.nodes[i];
        if node.kind != NodeKind::Pipe {
            continue;
        }
        let mut sizes: Vec<PipeSize> = node
            .sizes
            .iter()
            .copied()
            .filter(|z| z.inner_mm > 0.0)
            .collect();
        sizes.sort_by(|a, b| a.inner_mm.total_cmp(&b.inner_mm));
        let rule = max_dn[i]
            .max(if wc[i] { s.min_dn_wc } else { 0.0 })
            .max(tab5[i]);
        let fits_rule = |z: &PipeSize| dn_of_inner(z.inner_mm) + 1e-6 >= rule;
        if node.is_vertical() {
            slope[i] = 1.0;
            if dropv[i] {
                // a fixture's drop: its connecting pipe's DN
                need[i] = rule;
                pick[i] = sizes
                    .iter()
                    .copied()
                    .find(fits_rule)
                    .or(sizes.last().copied());
                continue;
            }
            let cap_dn = if count[i] <= 1 {
                0.0
            } else {
                [60.0, 70.0, 80.0, 90.0, 100.0, 125.0, 150.0, 200.0]
                    .into_iter()
                    .find(|&d| stack_capacity(d, swept) >= q[i])
                    .unwrap_or_else(|| {
                        over[i] = true;
                        200.0
                    })
            };
            // tab. 7: a stack taking fixtures no narrower than the norm's
            let least = if count[i] > 0 {
                norm.stack_min_dn.unwrap_or(0.0)
            } else {
                0.0
            };
            need[i] = rule.max(cap_dn).max(least);
            pick[i] = sizes
                .iter()
                .copied()
                .find(|z| dn_of_inner(z.inner_mm) + 1e-6 >= need[i])
                .or(sizes.last().copied());
            continue;
        }
        let col = collector[i];
        let connecting = !col && count[i] <= 1;
        // the network's pipes run from the outlet up: `p1` the end the
        // water leaves by
        uphill[i] = node.p2[2] + 0.001 < node.p1[2];
        let mut sl = slope_of(node.p1, node.p2);
        // STN 73 6760: a collector's least fall (čl. 6.5.2.2), a
        // connecting pipe's (tab. 6, the least; under the recommended
        // one checked by its velocity below)
        let least = match (col, norm.branch_slope) {
            _ if condensate[i] => norm.condensate_min_slope.unwrap_or(s.min_slope_branch),
            (true, _) => norm.collector_min_slope.unwrap_or(s.min_slope),
            (false, Some((_, min))) if branch(i) => min,
            _ if connecting => s.min_slope_branch,
            _ => s.min_slope,
        };
        if sl < 1e-4 {
            no_slope[i] = true;
            sl = s.slope_if_none;
        } else if sl + 1e-6 < least {
            too_flat[i] = true;
        }
        slope[i] = sl;
        need[i] = rule;
        if col {
            // čl. 6.5.1.3: a collector DN 70 at least, in the ground
            // DN 100, carrying its flow filled 70 % (tab. 13)
            let floor = if ground(i) {
                norm.collector_min_dn_ground.or(norm.collector_min_dn)
            } else {
                norm.collector_min_dn
            };
            need[i] = rule.max(floor.unwrap_or(0.0));
            if let Some(flattest) = norm.capacity.first().map(|c| c.0) {
                let at = sl.max(flattest);
                pick[i] = sizes
                    .iter()
                    .copied()
                    .find(|z| {
                        let dn = dn_of_inner(z.inner_mm);
                        dn + 1e-6 >= need[i]
                            && norm
                                .collector_capacity(dn, at)
                                .is_some_and(|c| c.0 + 1e-9 >= q[i])
                    })
                    .or_else(|| {
                        over[i] = !sizes.is_empty();
                        sizes.last().copied()
                    });
                continue;
            }
        }
        let floor = need[i];
        pick[i] = sizes
            .iter()
            .copied()
            .find(|z| {
                fits_rule(z)
                    && dn_of_inner(z.inner_mm) + 1e-6 >= floor
                    && (connecting || partial_flow(z.inner_mm, s.fill, sl, s.kb_mm).0 >= q[i])
            })
            .or_else(|| {
                over[i] = !sizes.is_empty();
                sizes.last().copied()
            });
    }
    // a stack bent more than 45° from the upright (at most 88,5°): from
    // just above its highest bend down, the DN next above the one its
    // flow asks for, and its lying part at 2 % at least (Peráčková,
    // Dimenzovanie splaškových odpadových potrubí, TZB-info 2018, after
    // STN 73 6760)
    let down = |i: usize| -> Option<usize> {
        let mut u = net.nodes[i].parent;
        while let Some(x) = u {
            if net.nodes[x].kind == NodeKind::Pipe {
                return Some(x);
            }
            u = net.nodes[x].parent;
        }
        None
    };
    let from_upright = |i: usize| -> f64 {
        let (a, b) = (net.nodes[i].p1, net.nodes[i].p2);
        let run = ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt();
        run.atan2((b[2] - a[2]).abs()).to_degrees()
    };
    // how high the upright pipes run up from one, m: a fixture's short
    // drop is no stack (1,5 m, as the automatic valves take a stack)
    fn upright_above(net: &crate::network::Network, i: usize) -> f64 {
        let node = &net.nodes[i];
        let own = (node.p2[2] - node.p1[2]).abs();
        let mut best = 0.0f64;
        let mut todo: Vec<usize> = node.children.clone();
        while let Some(c) = todo.pop() {
            let x = &net.nodes[c];
            if x.kind != NodeKind::Pipe {
                todo.extend(x.children.iter().copied());
            } else if x.is_vertical() {
                best = best.max(upright_above(net, c));
            }
        }
        own + best
    }
    let mut bent = vec![false; n];
    for v in 0..n {
        if !net.nodes[v].is_vertical() || upright_above(net, v) < 1.5 {
            continue;
        }
        // down the lying or leaning pipes under it to the next upright one
        let mut lying = vec![];
        let mut u = down(v);
        while let Some(x) = u.filter(|&x| !net.nodes[x].is_vertical()) {
            lying.push(x);
            u = down(x);
        }
        let Some(w) = u else {
            continue;
        };
        // a bend the waste runs through (a dry vent's is none)
        if lying.is_empty()
            || !lying
                .iter()
                .any(|&x| from_upright(x) > OFFSET_MAX_DEG + 0.5 && count[x] > 0)
        {
            continue;
        }
        // the offset and the stack under it to its foot, bends below
        // included (only the highest bend widens it)
        for &x in &lying {
            bent[x] = true;
            if slope[x] + 1e-6 < OFFSET_SLOPE {
                too_flat[x] = true;
            }
        }
        let mut x = Some(w);
        while let Some(y) = x {
            if !net.nodes[y].is_vertical() {
                // a lying pipe stays in the stack only if it drops to
                // another upright one
                let mut z = Some(y);
                while let Some(t) = z.filter(|&t| !net.nodes[t].is_vertical()) {
                    z = down(t);
                }
                if z.is_none() {
                    break;
                }
            }
            bent[y] = true;
            x = down(y);
        }
    }
    for i in 0..n {
        if !bent[i] {
            continue;
        }
        let node = &net.nodes[i];
        let rule = max_dn[i]
            .max(if wc[i] { s.min_dn_wc } else { 0.0 })
            .max(tab5[i]);
        let cap_dn = STACK_DN
            .into_iter()
            .find(|&d| stack_capacity(d, swept) >= q[i])
            .unwrap_or(200.0);
        let base = rule.max(cap_dn);
        let wider = STACK_DN
            .into_iter()
            .find(|&d| d > base + 1e-6)
            .unwrap_or(base);
        if wider <= need[i] {
            continue;
        }
        need[i] = wider;
        let mut sizes: Vec<PipeSize> = node
            .sizes
            .iter()
            .copied()
            .filter(|z| z.inner_mm > 0.0)
            .collect();
        sizes.sort_by(|a, b| a.inner_mm.total_cmp(&b.inner_mm));
        pick[i] = sizes
            .iter()
            .copied()
            .find(|z| {
                dn_of_inner(z.inner_mm) + 1e-6 >= wider
                    && pick[i].is_none_or(|p| z.inner_mm + 1e-6 >= p.inner_mm)
            })
            .or_else(|| {
                over[i] = true;
                sizes.last().copied()
            });
    }
    // no pipe smaller than one draining into it
    for i in net.post_order() {
        if net.nodes[i].kind != NodeKind::Pipe {
            continue;
        }
        // the nearest pipes upstream of it
        let mut stack: Vec<usize> = net.nodes[i].children.clone();
        let mut biggest: Option<PipeSize> = None;
        while let Some(c) = stack.pop() {
            if net.nodes[c].kind == NodeKind::Pipe {
                if let Some(z) = pick[c] {
                    if biggest.is_none_or(|b| z.inner_mm > b.inner_mm) {
                        biggest = Some(z);
                    }
                }
            } else {
                stack.extend(net.nodes[c].children.iter().copied());
            }
        }
        if let (Some(b), Some(me)) = (biggest, pick[i]) {
            if me.inner_mm + 1e-6 < b.inner_mm {
                let up = net.nodes[i]
                    .sizes
                    .iter()
                    .copied()
                    .filter(|z| z.inner_mm + 1e-6 >= b.inner_mm)
                    .min_by(|x, y| x.inner_mm.total_cmp(&y.inner_mm));
                pick[i] = up.or(Some(b));
            }
        }
    }
    // a stack's main vent: the upright pieces over its highest branch,
    // carrying nothing, keep the stack's DN, never narrower ("Odpadní
    // potrubí a hlavní větrací potrubí" share their DN in STN EN 12056-2
    // table 11; the main vent goes on open to the air: Ondroušek, VVI
    // 4/2002); root first, so a vent of several pieces takes it up
    let mut vent = vec![false; n];
    for i in net.pre_order() {
        let node = &net.nodes[i];
        if node.kind != NodeKind::Pipe || !node.is_vertical() || count[i] > 0 {
            continue;
        }
        let Some(d) = down(i) else {
            continue;
        };
        let below = &net.nodes[d];
        if !below.is_vertical() || (count[d] == 0 && !vent[d]) {
            continue;
        }
        vent[i] = true;
        need[i] = need[i].max(need[d]);
        if let Some(z) = pick[d] {
            if pick[i].is_none_or(|me| me.inner_mm + 1e-6 < z.inner_mm) {
                let mut sizes: Vec<PipeSize> = node
                    .sizes
                    .iter()
                    .copied()
                    .filter(|x| x.inner_mm + 1e-6 >= z.inner_mm)
                    .collect();
                sizes.sort_by(|a, b| a.inner_mm.total_cmp(&b.inner_mm));
                pick[i] = sizes.first().copied().or(Some(z));
            }
        }
    }
    // how each runs
    let mut res: Vec<Option<(f64, f64, f64)>> = vec![None; n];
    for i in 0..n {
        let node = &net.nodes[i];
        if node.kind != NodeKind::Pipe {
            continue;
        }
        let di = pick[i].map_or(node.inner_diameter_m * 1000.0, |z| z.inner_mm);
        if node.is_vertical() {
            let cap = stack_capacity(dn_of_inner(di), swept);
            let v = crate::hydraulics::velocity(q[i], di / 1000.0);
            res[i] = Some((cap, 0.0, v));
        } else {
            let table = norm
                .capacity
                .first()
                .filter(|_| collector[i])
                .and_then(|c| norm.collector_capacity(dn_of_inner(di), slope[i].max(c.0)));
            let cap = table.map_or_else(|| partial_flow(di, s.fill, slope[i], s.kb_mm).0, |t| t.0);
            let f = fill_for(q[i], di, slope[i], s.kb_mm);
            let v = if q[i] > 0.0 {
                partial_flow(di, f.min(0.94), slope[i], s.kb_mm).1
            } else {
                0.0
            };
            res[i] = Some((cap, f, v));
        }
    }
    // tab. 6 f): a connecting pipe under the recommended fall only where
    // its velocity is 0,7 m/s at least, the least fall only for a WC's
    // DN 90
    if let Some((rec, _)) = norm.branch_slope {
        for i in 0..n {
            if net.nodes[i].kind != NodeKind::Pipe || !branch(i) || slope[i] + 1e-6 >= rec {
                continue;
            }
            let dn = pick[i].map_or(0.0, |z| dn_of_inner(z.inner_mm));
            let wc90 = wc[i] && (dn - 90.0).abs() < 1e-6;
            let v = res[i].map_or(0.0, |r| r.2);
            if !wc90 && q[i] > 0.0 && v + 1e-9 < v_min {
                too_flat[i] = true;
            }
        }
    }
    // stacks: each vertical run with the vertical runs it hangs on or
    // carries, its height and the widest branch joining it
    let mut chain: Vec<usize> = (0..n).collect();
    fn root(c: &mut [usize], i: usize) -> usize {
        let mut r = i;
        while c[r] != r {
            r = c[r];
        }
        c[i] = r;
        r
    }
    for i in 0..n {
        if !stackv[i] {
            continue;
        }
        // through fittings to the next pipe up the tree
        let mut up = net.nodes[i].parent;
        while let Some(u) = up {
            if net.nodes[u].kind == NodeKind::Pipe {
                break;
            }
            up = net.nodes[u].parent;
        }
        if let Some(u) = up.filter(|&u| stackv[u]) {
            let (a, b) = (root(&mut chain, i), root(&mut chain, u));
            chain[a] = b;
        }
    }
    let mut height = vec![0.0; n];
    let mut branch_d = vec![0.0f64; n];
    for (i, _) in stackv.iter().enumerate().filter(|(_, &v)| v) {
        let r = root(&mut chain, i);
        height[r] += (net.nodes[i].p2[2] - net.nodes[i].p1[2]).abs();
        let mut below: Vec<usize> = net.nodes[i].children.clone();
        while let Some(c) = below.pop() {
            let node = &net.nodes[c];
            if node.kind != NodeKind::Pipe {
                below.extend(node.children.iter().copied());
            } else if !node.is_vertical() {
                let d = pick[c].map_or(node.inner_diameter_m * 1000.0, |z| z.inner_mm);
                branch_d[r] = branch_d[r].max(d / 1000.0);
            }
        }
    }
    let negative = |i: usize, chain: &mut [usize]| -> Option<StackPressure> {
        let alpha = s.fitting().angle()?;
        let r = root(chain, i);
        let d = pick[i].map_or(net.nodes[i].inner_diameter_m * 1000.0, |z| z.inner_mm) / 1000.0;
        let db = if branch_d[r] > 0.0 { branch_d[r] } else { d };
        Some(StackPressure {
            negative: negative_pressure(q[i], d, db, alpha),
            air: air_loss(q[i], s.stack_fill, height[r], d),
            height: height[r],
        })
    };
    // by pipe element: its stretch carrying the most
    let mut by: Vec<(ElementId, Vec<usize>)> = vec![];
    for (i, p) in m.pipes.iter().enumerate() {
        if let Some(id) = p {
            match by.iter_mut().find(|(x, _)| x == id) {
                Some((_, v)) => v.push(i),
                None => by.push((*id, vec![i])),
            }
        }
    }
    for (id, parts) in by {
        let big = parts
            .iter()
            .copied()
            .max_by(|&a, &b| q[a].total_cmp(&q[b]))
            .unwrap_or(parts[0]);
        let node = &net.nodes[big];
        let ty = crate::pipe_types::by_id(&node.material);
        let label = |nom: f64| ty.map_or_else(|| format!("DN {nom}"), |t| t.size_label(nom, None));
        let size = label(node.nominal_mm);
        let (proposed, proposed_mm) = pick[big].map_or((size.clone(), node.nominal_mm), |z| {
            (label(z.nominal_mm), z.nominal_mm)
        });
        let (cap, fill, v) = res[big].unwrap_or_default();
        let stack = stackv[big];
        let col = parts.iter().any(|&p| collector[p]);
        let v_max = norm.collector_v.map(|v| v.1);
        out.pipes.push(PipeResult {
            id,
            flow_ls: q[big],
            qww_ls: qww[big],
            max_du: max_du[big],
            sum_du: du[big],
            fixtures: count[big],
            stack,
            size,
            proposed,
            proposed_mm,
            required_dn: need[big],
            slope: slope[big],
            no_slope: parts.iter().any(|&p| no_slope[p]),
            too_flat: parts.iter().any(|&p| too_flat[p]),
            uphill: parts.iter().any(|&p| uphill[p]),
            fill,
            velocity_ms: v,
            capacity_ls: cap,
            slow: !node.is_vertical()
                && count[big] > 1
                && q[big] > 0.0
                && v < if col { v_min } else { s.min_velocity },
            over: parts.iter().any(|&p| over[p]),
            fitting_warn: (stack && count[big] > 1)
                .then(|| fitting_warning(s.fitting(), q[big], max_dn[big]))
                .flatten(),
            // a fixture's own drop is no stack
            negative_pa: (stack && count[big] > 1 && q[big] > 0.0)
                .then(|| negative(big, &mut chain))
                .flatten(),
            noise_db: (stack && !vent[big])
                .then(|| stack_noise(&node.material, q[big]))
                .flatten(),
            stack_of: stack.then(|| root(&mut chain, big)),
            offset_wider: parts.iter().any(|&p| bent[p]),
            vent: parts.iter().all(|&p| vent[p]),
            drop: dropv[big],
            collector: col,
            fast: col && v_max.is_some_and(|m| v > m + 1e-9),
            wcs: wcs[big],
            proposed_inner_mm: pick[big].map_or(node.inner_diameter_m * 1000.0, |z| z.inner_mm),
            condensate: parts.iter().all(|&p| condensate[p]),
        });
    }
    out.norm = norm.known();
    // the connecting pipes, each from its farthest fixture to the stack
    // or collector it joins (tab. 6): its length, its fall down upright
    // pieces, its bends over 67° (the connecting bend not counted)
    let flow_dir = |i: usize| {
        let (a, b) = (net.nodes[i].p1, net.nodes[i].p2);
        glam::DVec3::new(a[0] - b[0], a[1] - b[1], a[2] - b[2]).normalize_or_zero()
    };
    let turn = |a: glam::DVec3, b: glam::DVec3| a.dot(b).clamp(-1.0, 1.0).acos().to_degrees();
    let mut trap_at: Vec<(ElementId, [f64; 3])> = vec![];
    for f in 0..n {
        if net.nodes[f].fixture.is_none() {
            continue;
        }
        let mut run: Vec<usize> = vec![];
        let (mut length, mut fall, mut bends) = (0.0, 0.0, 0usize);
        let mut prev: Option<glam::DVec3> = None;
        let mut connecting = false;
        let mut into = false;
        let mut x = down(f);
        while let Some(i) = x {
            if stackv[i] || collector[i] || stack_up[i] {
                into = collector[i];
                break;
            }
            run.push(i);
            let node = &net.nodes[i];
            length += node.length_m;
            if node.is_vertical() {
                fall += (node.p2[2] - node.p1[2]).abs();
            }
            let d = flow_dir(i);
            if prev.is_some_and(|p| turn(p, d) > 67.0) {
                // the first is the connecting bend (pripájacie koleno),
                // where the trap's arm meets the pipe: tab. 6 counts
                // it not
                if connecting {
                    bends += 1;
                }
                connecting = true;
            }
            prev = Some(d);
            x = down(i);
        }
        let Some(&last) = run.last() else {
            continue;
        };
        let Some(last_id) = elem(last) else {
            continue;
        };
        let mut pipes: Vec<ElementId> = run.iter().filter_map(|&i| elem(i)).collect();
        pipes.dedup();
        let fixture = m.fixtures.get(f).copied().flatten();
        let here = net.nodes[f].p1;
        let new_trap = !trap_at.iter().any(|(l, q): &(ElementId, [f64; 3])| {
            *l == last_id
                && (q[0] - here[0]).hypot(q[1] - here[1]) < 0.03
                && (q[2] - here[2]).abs() < 0.5
        });
        if new_trap {
            trap_at.push((last_id, here));
        }
        match out.branches.iter_mut().find(|b| b.last == last_id) {
            Some(b) => {
                b.traps += usize::from(new_trap);
                if length > b.length {
                    b.length = length;
                    b.fixture = fixture;
                }
                b.drop = b.drop.max(fall);
                b.bends = b.bends.max(bends);
                for p in pipes {
                    if !b.pipes.contains(&p) {
                        b.pipes.push(p);
                    }
                }
            }
            None => out.branches.push(BranchRun {
                fixture,
                pipes,
                last: last_id,
                length,
                drop: fall,
                bends,
                fixtures: count[last],
                traps: 1,
                into_collector: into,
            }),
        }
    }
    // how far each stack's foot is from the outlet along the pipes
    let mut dist = vec![0.0; n];
    for i in net.pre_order() {
        let up = net.nodes[i].parent.map_or(0.0, |p| dist[p]);
        dist[i] = up
            + if net.nodes[i].kind == NodeKind::Pipe {
                net.nodes[i].length_m
            } else {
                0.0
            };
    }
    for i in 0..n {
        if !stackv[i] || count[i] == 0 {
            continue;
        }
        let r = root(&mut chain, i);
        let foot = dist[i] - net.nodes[i].length_m;
        match out.stack_distance.iter_mut().find(|x| x.0 == r) {
            Some(x) => x.1 = x.1.min(foot),
            None => out.stack_distance.push((r, foot)),
        }
    }
    // the collectors from the outlet up to each of their ends, with the
    // stacks standing on them (tab. 14), and their elbows (čl. 6.5.2.3)
    let pipes_up = |i: usize| -> Vec<usize> {
        let mut out = vec![];
        let mut todo: Vec<usize> = net.nodes[i].children.clone();
        while let Some(c) = todo.pop() {
            if net.nodes[c].kind == NodeKind::Pipe {
                out.push(c);
            } else {
                todo.extend(net.nodes[c].children.iter().copied());
            }
        }
        out
    };
    for i in (0..n).filter(|&i| collector[i]) {
        let Some(id) = elem(i) else {
            continue;
        };
        let node = &net.nodes[i];
        out.collector_pieces.push(CollectorPiece {
            pipe: id,
            down: node.p1,
            up: node.p2,
            length: node.length_m,
            // as drawn: its cleanouts are where it lies
            dn: dn_of_inner(node.inner_diameter_m * 1000.0),
        });
        for c in pipes_up(i) {
            if !stackv[c] {
                continue;
            }
            let r = root(&mut chain, c);
            let ids: Vec<ElementId> = (0..n)
                .filter(|&j| stackv[j] && root(&mut chain, j) == r)
                .filter_map(elem)
                .collect();
            out.collector_feet.push((ids, net.nodes[c].p1));
        }
    }
    out.outlet_at = net.nodes.first().map(|r| r.p1);
    for i in (0..n).filter(|&i| collector[i]) {
        let ups = pipes_up(i);
        if ups.len() != 1 || !collector[ups[0]] {
            continue;
        }
        let a = turn(flow_dir(ups[0]), flow_dir(i));
        if a > 1.0 {
            if let Some(id) = elem(ups[0]) {
                out.collector_bends.push((id, a));
            }
        }
    }
    // the stacks: upright runs one on the other, each counted once
    let mut roots: Vec<usize> = (0..n)
        .filter(|&i| net.nodes[i].kind == NodeKind::Pipe && stackv[i])
        .map(|i| root(&mut chain, i))
        .collect();
    roots.sort_unstable();
    roots.dedup();
    out.stacks = roots.len();
    let root = 0;
    out.sum_du = du[root];
    out.fixtures = count[root];
    out.flow_ls = q[root];
    out.qww_ls = qww[root];
    out.k_used = s.k;
    out.max_du = max_du[root];
    let outlet = if net.nodes.first().is_some_and(|r| r.kind == NodeKind::Pipe) {
        Some(root)
    } else {
        None
    };
    if let Some(o) = outlet {
        let di = pick[o].map_or(net.nodes[o].inner_diameter_m * 1000.0, |z| z.inner_mm);
        out.outlet_dn = dn_of_inner(di);
        if let Some((_, f, v)) = res[o] {
            out.outlet_fill = f;
            out.outlet_velocity = v;
        }
        // as drawn
        let drawn = net.nodes[o].inner_diameter_m * 1000.0;
        out.outlet_pipe = elem(o);
        out.outlet_drawn_dn = dn_of_inner(drawn);
        out.outlet_slope = slope[o];
        if !net.nodes[o].is_vertical() && drawn > 0.0 {
            let f = fill_for(q[o], drawn, slope[o], s.kb_mm);
            out.outlet_drawn_fill = f;
            out.outlet_drawn_velocity = if q[o] > 0.0 {
                partial_flow(drawn, f.min(0.94), slope[o], s.kb_mm).1
            } else {
                0.0
            };
            out.outlet_capacity = norm
                .collector_capacity(out.outlet_drawn_dn, slope[o])
                .map(|c| c.0);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wavin_stacks_are_as_quiet_as_wavin_measured_them() {
        assert_eq!(stack_noise("WAS", 2.0), Some((14.0, 10.0)));
        assert_eq!(stack_noise("WAS", 4.0), Some((19.0, 13.0)));
        assert_eq!(stack_noise("WSI", 3.0), Some((23.0, 14.5)));
        assert_eq!(stack_noise("WSI", 1.0), Some((21.0, 13.0)));
        assert_eq!(stack_noise("PPHT", 3.0), None);
    }
    use creabim_core::mep::Pipe;
    use creabim_core::{Document, Element, ElementKind, Transaction};
    use glam::{DVec2, DVec3};

    #[test]
    fn stacks_and_dns_follow_the_tables() {
        assert_eq!(dn_of_inner(96.8), 100.0);
        assert_eq!(dn_of_inner(44.0), 50.0);
        assert_eq!(stack_capacity(100.0, false), 4.0);
        assert_eq!(stack_capacity(100.0, true), 5.2);
        assert_eq!(stack_capacity(50.0, false), 0.0);
    }

    #[test]
    fn the_branch_fittings_warn_as_simulated() {
        use StackFitting::*;
        assert!(Swept88.swept() && Y45.swept());
        assert!(!Square88.swept() && !Y67.swept() && !Ball.swept() && !Sovent.swept());
        // a branch under DN 90 may join squarely; a WC's not
        assert_eq!(fitting_warning(Square88, 3.0, 70.0), None);
        assert!(fitting_warning(Square88, 3.0, 100.0).is_some());
        assert_eq!(fitting_warning(Swept88, 6.0, 100.0), None);
        assert!(fitting_warning(Y45, 1.0, 50.0).is_some());
        assert_eq!(fitting_warning(Y67, 2.0, 100.0), None);
        assert!(fitting_warning(Y67, 2.5, 100.0).is_some());
        assert!(fitting_warning(Ball, 4.0, 100.0).is_some());
        // Sokol, Peráčková 2023: a 50 mm seal less 7 mm resists ~464 Pa
        assert!((trap_resistance(50.0, 7.0) - 463.5).abs() < 0.5);
        // Wyly-Eaton's air demand and its loss (eq. 2, 3), by hand:
        // 2 l/s at f 0,25 draws 1,5·0,002·3 = 0,009 m³/s; 10 m of DN 100
        // lose 2240·0,009^1,85·10/(0,1⁵·101 325) = 3,63 Pa
        assert!((air_demand(2.0, 0.25) - 0.009).abs() < 1e-9);
        assert!((air_loss(2.0, 0.25, 10.0, 0.1) - 3.63).abs() < 0.01);
        let tall = StackPressure {
            negative: 300.0,
            air: 200.0,
            height: 120.0,
        };
        assert_eq!(tall.against_traps(), 500.0);
        assert!((trap_resistance(50.0, 8.0) - 452.8).abs() < 0.5);
        // Dobromyslov: 4 l/s down a DN 100 stack from DN 100 branches
        let p88 = negative_pressure(4.0, 0.0968, 0.0968, 88.5);
        let p45 = negative_pressure(4.0, 0.0968, 0.0968, 45.0);
        assert!(p88 > p45 && p45 > 0.0, "{p88} {p45}");
        let a: f64 = (1.0 + 88.5f64.to_radians().cos()) * 0.0968 * 0.0968;
        assert!((p88 - 3590.0 * (0.004 / a).powf(1.667)).abs() < 1e-6);
        assert_eq!(Sovent.angle(), None);
        // a file of before: swept → 88,5° with a swept entry
        let old = DrainSettings {
            swept: true,
            ..DrainSettings::default()
        };
        assert_eq!(old.fitting(), Swept88);
    }

    #[test]
    fn a_wc_and_a_basin_drain_through_a_dn_100_at_qww() {
        let mut doc = Document::from_model(creabim_core::sample::sample_house());
        let level = doc.model().levels().next().unwrap().0.id;
        let mut ids = vec![];
        for (key, x) in [("starter/washbasin", 1.0), ("starter/wc", 3.0)] {
            let o = creabim_core::catalogue::starter(key).unwrap();
            let (tx, id) =
                creabim_core::objects::place(doc.model(), &o, level, DVec2::new(x, 3.0), 0.0);
            doc.commit(tx).unwrap();
            ids.push(id);
        }
        let conn = |id| {
            let e = doc.model().get(id).unwrap();
            creabim_core::fixture::connectors(doc.model(), e)
                .into_iter()
                .find(|c| c.kind == creabim_core::fixture::ConnKind::K)
                .unwrap()
                .at
        };
        let (b, w) = (conn(ids[0]), conn(ids[1]));
        let ty = crate::pipe_types::by_id("PPHT").unwrap();
        let z = ty.sizes[0].clone();
        let pipe = |a: DVec3, b: DVec3| {
            Element::new(
                "pipe",
                ElementKind::Pipe(Pipe {
                    level,
                    system: "K".into(),
                    start: a,
                    end: b,
                    pipe_type: ty.id.clone(),
                    nominal_mm: z.nominal_mm,
                    outer_mm: z.outer_mm,
                    inner_mm: z.inner_mm,
                    height_mm: None,
                    insulation_mm: 0.0,
                    insulation_set: false,
                    mark: None,
                    marks: Vec::new(),
                    turn45: None,
                    fits: vec![],
                }),
            )
        };
        // a collector at 2 % from the basin past the WC to an outlet
        let y = 3.6;
        let z0 = -0.3;
        let at = |x: f64| DVec3::new(x, y, z0 - 0.02 * (x - b.x));
        let mut tx = Transaction::new("waste")
            .insert(pipe(b, DVec3::new(b.x, y, b.z)))
            .insert(pipe(DVec3::new(b.x, y, b.z), at(b.x)))
            .insert(pipe(at(b.x), at(w.x)))
            .insert(pipe(w, DVec3::new(w.x, y, w.z)))
            .insert(pipe(DVec3::new(w.x, y, w.z), at(w.x)));
        let outlet = pipe(at(w.x), at(w.x + 3.0));
        let out_id = outlet.id;
        // and down a stack of 3 m
        let down = at(w.x + 3.0) - DVec3::Z * 3.0;
        let stack = pipe(at(w.x + 3.0), down);
        let stack_id = stack.id;
        tx = tx.insert(outlet).insert(stack);
        doc.commit(tx).unwrap();
        let r = run(
            doc.model(),
            "K",
            &Settings::default(),
            &DrainSettings::default(),
        )
        .expect("waste");
        assert_eq!(r.fixtures, 2, "{r:?}");
        assert!(r.unmatched.is_empty(), "{:?}", r.unmatched);
        // Qww = 0,5·√ΣDU = 0,79 l/s, no less than the WC's DU 2,0
        assert!((r.sum_du - 2.5).abs() < 1e-9, "{r:#?}");
        assert!((r.flow_ls - 2.0).abs() < 1e-9, "{r:#?}");
        let o = r.pipes.iter().find(|p| p.id == out_id).unwrap();
        assert!(o.proposed_mm >= 100.0, "{o:?}");
        assert!(!o.no_slope && !o.too_flat && o.fill <= 0.5 + 1e-6, "{o:?}");
        assert_eq!(r.outlet_dn, 100.0);
        // the stack: its negative pressure by Dobromyslov at 2 l/s, a
        // DN 100 branch, 88,5°
        let st = r.pipes.iter().find(|p| p.id == stack_id).unwrap();
        assert!(st.stack, "{st:?}");
        let sp = st.negative_pa.expect("assessed");
        let (dp, h) = (sp.negative, sp.height);
        assert!((h - 3.0).abs() < 0.05, "{h}");
        assert!(dp > 100.0 && dp < r.trap_pa, "{dp}");
        // the vent air of a 3 m stack loses next to nothing
        assert!(sp.air > 0.0 && sp.air < 5.0, "{}", sp.air);
        assert_eq!(sp.against_traps(), dp);
        assert!(st.fitting_warn.is_some(), "a WC on a square 88,5°");
    }

    #[test]
    fn a_fixtures_drop_through_the_floor_is_no_stack() {
        // George 2026-12-11: two washbasins' D50 dropping 1 m through the
        // floor into the collector got a stack's DN 75 and a stack mark
        let mut doc = Document::from_model(creabim_core::sample::sample_house());
        let level = doc.model().levels().next().unwrap().0.id;
        let mut ids = vec![];
        for (key, x) in [("starter/washbasin", 1.0), ("starter/washbasin", 2.0)] {
            let o = creabim_core::catalogue::starter(key).unwrap();
            let (tx, id) =
                creabim_core::objects::place(doc.model(), &o, level, DVec2::new(x, 3.0), 0.0);
            doc.commit(tx).unwrap();
            ids.push(id);
        }
        let conn = |id| {
            let e = doc.model().get(id).unwrap();
            creabim_core::fixture::connectors(doc.model(), e)
                .into_iter()
                .find(|c| c.kind == creabim_core::fixture::ConnKind::K)
                .unwrap()
                .at
        };
        let (b1, b2) = (conn(ids[0]), conn(ids[1]));
        let ty = crate::pipe_types::by_id("PPHT").unwrap();
        let z = ty.sizes[0].clone();
        let pipe = |a: DVec3, b: DVec3| {
            Element::new(
                "pipe",
                ElementKind::Pipe(Pipe {
                    level,
                    system: "K".into(),
                    start: a,
                    end: b,
                    pipe_type: ty.id.clone(),
                    nominal_mm: z.nominal_mm,
                    outer_mm: z.outer_mm,
                    inner_mm: z.inner_mm,
                    height_mm: None,
                    insulation_mm: 0.0,
                    insulation_set: false,
                    mark: None,
                    marks: Vec::new(),
                    turn45: None,
                    fits: vec![],
                }),
            )
        };
        let y = 3.6;
        let at = |x: f64| DVec3::new(x, y, 0.3 - 0.03 * (x - 1.0));
        let j = at(3.0);
        let foot = j - DVec3::Z * 1.0;
        let drop = pipe(j, foot);
        let drop_id = drop.id;
        let tx = Transaction::new("waste")
            .insert(pipe(b1, DVec3::new(b1.x, y, b1.z)))
            .insert(pipe(DVec3::new(b1.x, y, b1.z), at(b1.x)))
            .insert(pipe(at(b1.x), at(b2.x)))
            .insert(pipe(b2, DVec3::new(b2.x, y, b2.z)))
            .insert(pipe(DVec3::new(b2.x, y, b2.z), at(b2.x)))
            .insert(pipe(at(b2.x), j))
            .insert(drop)
            .insert(pipe(foot, foot + DVec3::new(3.0, 0.0, -0.06)));
        doc.commit(tx).unwrap();
        let m = doc.model();
        assert!(crate::drainnorm::drops(m).contains(&drop_id));
        let r = run(m, "K", &Settings::default(), &DrainSettings::default()).expect("waste");
        assert_eq!(r.fixtures, 2, "{r:#?}");
        let d = r.pipes.iter().find(|p| p.id == drop_id).unwrap();
        assert!(d.drop && !d.stack && d.negative_pa.is_none(), "{d:?}");
        // the connecting pipe's DN, not a stack's by its capacity
        assert!(d.proposed_mm < 70.0, "{d:?}");
        assert_eq!(r.stacks, 0);
        // the connecting pipe from both basins, its fall H the drop and
        // the basins' own
        let b = r.branches.iter().find(|b| b.last == drop_id).unwrap();
        assert!(
            b.drop >= 1.0 - 1e-6 && b.traps == 2 && b.into_collector,
            "{b:?}"
        );
        // to the wall (the connecting bend, not counted), down, along the
        // wall, down the drop: two bends
        assert_eq!(b.bends, 2, "{b:?}");
        // STN 73 6760 tab. 5 (made-up value, not the norm's): a pipe
        // taking more than one fixture no less than DN 70; each basin's
        // own pipe as before
        let mut info = m.project_info().map(|(_, p)| p.clone()).unwrap_or_default();
        info.fire_params = creabim_core::fireparams::parse(
            "#table drain_min_dn_unvented_branch\n#norm X\n#edition t\n#columns key\tdn\nmore_than_one_fixture\t70\n",
        );
        let tx = creabim_core::set_project(m, info);
        doc.commit(tx).unwrap();
        let r = run(
            doc.model(),
            "K",
            &Settings::default(),
            &DrainSettings::default(),
        )
        .unwrap();
        let d = r.pipes.iter().find(|p| p.id == drop_id).unwrap();
        assert!(d.proposed_mm >= 70.0, "{d:?}");
        let own = r.pipes.iter().filter(|p| p.proposed_mm < 70.0).count();
        assert!(own >= 2, "{:#?}", r.pipes);
    }

    #[test]
    fn a_dishwasher_by_the_sink_drains_through_its_trap() {
        let mut doc = Document::from_model(creabim_core::sample::sample_house());
        let level = doc.model().levels().next().unwrap().0.id;
        let mut ids = vec![];
        for (key, x) in [
            ("starter/sink-unit-1000", 1.0),
            ("starter/pd-umyvacka-riadu", 2.0),
        ] {
            let o = creabim_core::catalogue::starter(key).unwrap();
            let (tx, id) =
                creabim_core::objects::place(doc.model(), &o, level, DVec2::new(x, 3.0), 0.0);
            doc.commit(tx).unwrap();
            ids.push(id);
        }
        let e = doc.model().get(ids[0]).unwrap();
        let s = creabim_core::fixture::connectors(doc.model(), e)
            .into_iter()
            .find(|c| c.kind == creabim_core::fixture::ConnKind::K)
            .unwrap()
            .at;
        let ty = crate::pipe_types::by_id("PPHT").unwrap();
        let z = ty.sizes.iter().find(|z| z.outer_mm > 49.0).unwrap().clone();
        let pipe = |a: DVec3, b: DVec3| {
            Element::new(
                "pipe",
                ElementKind::Pipe(Pipe {
                    level,
                    system: "K".into(),
                    start: a,
                    end: b,
                    pipe_type: ty.id.clone(),
                    nominal_mm: z.nominal_mm,
                    outer_mm: z.outer_mm,
                    inner_mm: z.inner_mm,
                    height_mm: None,
                    insulation_mm: 0.0,
                    insulation_set: false,
                    mark: None,
                    marks: Vec::new(),
                    turn45: None,
                    fits: vec![],
                }),
            )
        };
        let tx = Transaction::new("waste")
            .insert(pipe(s, s + DVec3::new(0.0, 0.0, -0.8)))
            .insert(pipe(
                s + DVec3::new(0.0, 0.0, -0.8),
                s + DVec3::new(-2.0, 0.0, -0.84),
            ));
        doc.commit(tx).unwrap();
        let r = run(
            doc.model(),
            "K",
            &Settings::default(),
            &DrainSettings::default(),
        )
        .expect("waste");
        // both counted on the sink's pipe: ΣDU 0,8 + 0,8, no more than one
        // fixture's DU as its largest
        assert_eq!(r.fixtures, 2, "{r:?}");
        assert!((r.sum_du - 1.6).abs() < 1e-9, "{r:#?}");
    }

    /// George 2026-12-11: a stack's upper part, its vent out over the
    /// roof, drawn 39 mm over the lower part's top, was left out of the
    /// calculation. The pieces are one stack; the vent over the highest
    /// branch keeps the stack's DN and counts in its height.
    #[test]
    fn a_stack_vent_a_little_apart_is_the_stacks_main_vent() {
        let mut doc = Document::from_model(creabim_core::sample::sample_house());
        let level = doc.model().levels().next().unwrap().0.id;
        let o = creabim_core::catalogue::starter("starter/wc").unwrap();
        let (tx, id) =
            creabim_core::objects::place(doc.model(), &o, level, DVec2::new(3.0, 3.0), 0.0);
        doc.commit(tx).unwrap();
        let e = doc.model().get(id).unwrap();
        let w = creabim_core::fixture::connectors(doc.model(), e)
            .into_iter()
            .find(|c| c.kind == creabim_core::fixture::ConnKind::K)
            .unwrap()
            .at;
        let ty = crate::pipe_types::by_id("PPHT").unwrap();
        let size = |d: f64| ty.sizes.iter().find(|z| z.outer_mm > d).unwrap().clone();
        let pipe = |a: DVec3, b: DVec3, d: f64| {
            let z = size(d);
            Element::new(
                "pipe",
                ElementKind::Pipe(Pipe {
                    level,
                    system: "K".into(),
                    start: a,
                    end: b,
                    pipe_type: ty.id.clone(),
                    nominal_mm: z.nominal_mm,
                    outer_mm: z.outer_mm,
                    inner_mm: z.inner_mm,
                    height_mm: None,
                    insulation_mm: 0.0,
                    insulation_set: false,
                    mark: None,
                    marks: Vec::new(),
                    turn45: None,
                    fits: vec![],
                }),
            )
        };
        // the WC into the stack, down 3 m and out
        let tee = DVec3::new(w.x + 1.0, w.y, w.z - 0.02);
        let foot = tee - DVec3::Z * 3.0;
        let stack = pipe(foot, tee, 109.0);
        // the vent: from 39 mm over the tee up 3 m, drawn narrower
        let vent = pipe(tee + DVec3::Z * 0.039, tee + DVec3::Z * 3.0, 49.0);
        let (stack_id, vent_id) = (stack.id, vent.id);
        let tx = Transaction::new("stack")
            .insert(pipe(w, tee, 109.0))
            .insert(stack)
            .insert(vent)
            .insert(pipe(foot, foot + DVec3::new(-3.0, 0.0, -0.06), 109.0));
        doc.commit(tx).unwrap();
        let gaps = crate::model::stack_gaps(doc.model(), "K");
        assert_eq!(gaps.len(), 1, "{gaps:?}");
        assert_eq!(gaps[0].pipe, vent_id);
        assert!((gaps[0].len() - 0.039).abs() < 1e-6);
        let r = run(
            doc.model(),
            "K",
            &Settings::default(),
            &DrainSettings::default(),
        )
        .expect("waste");
        assert_eq!(r.unreached, 0, "{r:#?}");
        assert_eq!(r.stacks, 1, "{r:#?}");
        let st = r.pipes.iter().find(|p| p.id == stack_id).unwrap();
        let v = r.pipes.iter().find(|p| p.id == vent_id).unwrap();
        assert!(st.stack && !st.vent, "{st:?}");
        assert!(v.stack && v.vent && v.flow_ls == 0.0, "{v:?}");
        // never narrower than the stack: DN 100 for the WC's
        assert!(v.proposed_mm + 1e-6 >= st.proposed_mm, "{v:?} {st:?}");
        assert!(v.required_dn >= 100.0, "{v:?}");
        // the drain checks tell of the gap, which "Join" closes
        let checks = crate::fittings::drain_checks(doc.model());
        assert!(checks.iter().any(
            |c| matches!(c, crate::fittings::DrainCheck::Gap { pipe, .. } if *pipe == vent_id)
        ));
    }

    #[test]
    fn a_stacks_upper_piece_with_a_branch_on_its_foot_is_still_joined() {
        // George 2026-12-11: his condensate D50 drawn onto the foot of
        // K2's upper piece, 53 mm over the lower piece's top (the WC's
        // branch): the gap is still told and closed
        let mut doc = Document::from_model(creabim_core::sample::sample_house());
        let level = doc.model().levels().next().unwrap().0.id;
        let ty = crate::pipe_types::by_id("PPHT").unwrap();
        let size = |d: f64| ty.sizes.iter().find(|z| z.outer_mm > d).unwrap().clone();
        let pipe = |a: DVec3, b: DVec3, d: f64| {
            let z = size(d);
            Element::new(
                "pipe",
                ElementKind::Pipe(Pipe {
                    level,
                    system: "K".into(),
                    start: a,
                    end: b,
                    pipe_type: ty.id.clone(),
                    nominal_mm: z.nominal_mm,
                    outer_mm: z.outer_mm,
                    inner_mm: z.inner_mm,
                    height_mm: None,
                    insulation_mm: 0.0,
                    insulation_set: false,
                    mark: None,
                    marks: Vec::new(),
                    turn45: None,
                    fits: vec![],
                }),
            )
        };
        let top = DVec3::new(5.0, 5.0, 0.047);
        let foot = top + DVec3::Z * 0.053;
        let lower = pipe(top, top - DVec3::Z * 0.65, 109.0);
        let upper = pipe(top + DVec3::Z * 2.25, foot, 109.0);
        let upper_id = upper.id;
        let tx = Transaction::new("stack")
            .insert(lower)
            .insert(upper)
            // the WC branch onto the lower piece's top, the D50 onto the
            // upper piece's foot
            .insert(pipe(top + DVec3::new(0.45, 0.0, 0.013), top, 109.0))
            .insert(pipe(foot + DVec3::new(-0.6, 0.0, 0.03), foot, 49.0));
        doc.commit(tx).unwrap();
        let gaps = crate::model::stack_gaps(doc.model(), "K");
        assert_eq!(gaps.len(), 1, "{gaps:?}");
        assert_eq!(gaps[0].pipe, upper_id);
        assert!((gaps[0].to.z - 0.047).abs() < 1e-9, "{gaps:?}");
    }

    #[test]
    fn a_stack_cut_by_a_branch_is_one_stack() {
        // George 2026-12-11: K2 cut in two by his D50's tee was listed
        // twice in the noise table; both pieces belong to one stack
        let mut doc = Document::from_model(creabim_core::sample::sample_house());
        let level = doc.model().levels().next().unwrap().0.id;
        let o = creabim_core::catalogue::starter("starter/wc").unwrap();
        let (tx, id) =
            creabim_core::objects::place(doc.model(), &o, level, DVec2::new(3.0, 3.0), 0.0);
        doc.commit(tx).unwrap();
        let e = doc.model().get(id).unwrap();
        let w = creabim_core::fixture::connectors(doc.model(), e)
            .into_iter()
            .find(|c| c.kind == creabim_core::fixture::ConnKind::K)
            .unwrap()
            .at;
        let ty = crate::pipe_types::by_id("WAS").unwrap();
        let z = ty
            .sizes
            .iter()
            .find(|z| z.outer_mm > 109.0)
            .unwrap()
            .clone();
        let pipe = |a: DVec3, b: DVec3| {
            Element::new(
                "pipe",
                ElementKind::Pipe(Pipe {
                    level,
                    system: "K".into(),
                    start: a,
                    end: b,
                    pipe_type: ty.id.clone(),
                    nominal_mm: z.nominal_mm,
                    outer_mm: z.outer_mm,
                    inner_mm: z.inner_mm,
                    height_mm: None,
                    insulation_mm: 0.0,
                    insulation_set: false,
                    mark: None,
                    marks: Vec::new(),
                    turn45: None,
                    fits: vec![],
                }),
            )
        };
        let top = DVec3::new(w.x, w.y + 0.3, w.z - 0.01);
        let mid = top - DVec3::Z * 0.4;
        let foot = top - DVec3::Z * 3.0;
        let (upper, lower) = (pipe(top, mid), pipe(mid, foot));
        let ids = (upper.id, lower.id);
        let tx = Transaction::new("waste")
            .insert(pipe(w, top))
            .insert(upper)
            .insert(lower)
            // a lying branch onto the cut, carrying nothing
            .insert(pipe(mid + DVec3::new(0.0, 1.0, 0.03), mid))
            .insert(pipe(foot, foot + DVec3::new(3.0, 0.0, -0.06)));
        doc.commit(tx).unwrap();
        let r = run(
            doc.model(),
            "K",
            &Settings::default(),
            &DrainSettings::default(),
        )
        .unwrap();
        let of = |id| r.pipes.iter().find(|p| p.id == id).unwrap().clone();
        let (u, l) = (of(ids.0), of(ids.1));
        assert!(u.stack_of.is_some(), "{u:?}");
        assert_eq!(u.stack_of, l.stack_of);
        assert_eq!(r.stacks, 1);
    }

    /// A WC on the sample house draining into a stack that is offset
    /// half way down by a lying pipe (or one leaning `lean` from the
    /// upright), then to a collector: the upper stack's, the offset's and
    /// the lower stack's results.
    fn offset_stack(lean: Option<f64>) -> (PipeResult, PipeResult, PipeResult) {
        offset_by(lean, -0.02)
    }

    /// The same, a lying offset `dz` over its 1 m.
    fn offset_by(lean: Option<f64>, dz: f64) -> (PipeResult, PipeResult, PipeResult) {
        let mut doc = Document::from_model(creabim_core::sample::sample_house());
        let level = doc.model().levels().next().unwrap().0.id;
        let o = creabim_core::catalogue::starter("starter/wc").unwrap();
        let (tx, id) =
            creabim_core::objects::place(doc.model(), &o, level, DVec2::new(3.0, 3.0), 0.0);
        doc.commit(tx).unwrap();
        let e = doc.model().get(id).unwrap();
        let w = creabim_core::fixture::connectors(doc.model(), e)
            .into_iter()
            .find(|c| c.kind == creabim_core::fixture::ConnKind::K)
            .unwrap()
            .at;
        let ty = crate::pipe_types::by_id("PPHT").unwrap();
        let z = ty
            .sizes
            .iter()
            .find(|z| z.outer_mm > 109.0)
            .unwrap()
            .clone();
        let pipe = |a: DVec3, b: DVec3| {
            Element::new(
                "pipe",
                ElementKind::Pipe(Pipe {
                    level,
                    system: "K".into(),
                    start: a,
                    end: b,
                    pipe_type: ty.id.clone(),
                    nominal_mm: z.nominal_mm,
                    outer_mm: z.outer_mm,
                    inner_mm: z.inner_mm,
                    height_mm: None,
                    insulation_mm: 0.0,
                    insulation_set: false,
                    mark: None,
                    marks: Vec::new(),
                    turn45: None,
                    fits: vec![],
                }),
            )
        };
        let top = DVec3::new(w.x, w.y + 0.3, w.z - 0.01);
        let bend = top - DVec3::Z * 2.0;
        // the offset: 1 m along at 2 %, or leaning
        let off = match lean {
            None => bend + DVec3::new(1.0, 0.0, dz),
            Some(deg) => bend + DVec3::new(1.0, 0.0, -1.0 / deg.to_radians().tan()),
        };
        let foot = off - DVec3::Z * 2.0;
        let out = foot + DVec3::new(3.0, 0.0, -0.06);
        let upper = pipe(top, bend);
        let offset = pipe(bend, off);
        let lower = pipe(off, foot);
        let ids = (upper.id, offset.id, lower.id);
        let tx = Transaction::new("waste")
            .insert(pipe(w, top))
            .insert(upper)
            .insert(offset)
            .insert(lower)
            .insert(pipe(foot, out));
        doc.commit(tx).unwrap();
        let r = run(
            doc.model(),
            "K",
            &Settings::default(),
            &DrainSettings::default(),
        )
        .unwrap();
        let of = |id| r.pipes.iter().find(|p| p.id == id).unwrap().clone();
        (of(ids.0), of(ids.1), of(ids.2))
    }

    #[test]
    fn a_stack_bent_over_45_degrees_widens_under_the_bend() {
        // a lying offset: the WC's DN 100, one wider under it (STN 73 6760)
        let (up, off, low) = offset_stack(None);
        assert_eq!(up.required_dn, 100.0, "{up:?}");
        assert!(!up.offset_wider);
        assert!(off.offset_wider && low.offset_wider, "{off:?} {low:?}");
        assert_eq!(off.required_dn, 125.0, "{off:?}");
        assert_eq!(low.required_dn, 125.0, "{low:?}");
        assert!(low.proposed_mm >= 125.0, "{low:?}");
        assert!(!off.too_flat, "2 % is enough: {off:?}");
        assert!(!off.uphill && !low.uphill && !up.uphill);
        // the offset drawn rising 2 cm the way the water goes (George
        // 2026-12-10, a D50 into K2): told
        let (_, off, _) = offset_by(None, 0.02);
        assert!(off.uphill, "{off:?}");
        // leaning 45° from the upright: no bend, no widening
        let (_, off, low) = offset_stack(Some(45.0));
        assert!(!off.offset_wider && !low.offset_wider, "{off:?} {low:?}");
        assert_eq!(low.required_dn, 100.0, "{low:?}");
    }
}
