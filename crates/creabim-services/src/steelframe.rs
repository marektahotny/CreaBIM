//! The steel frame of a shelter as a space frame (Statika › Oceľová
//! konštrukcia, George 2026-12-07), in the way of his sample (container
//! shelter, Ing. Kostolanský 10/2023: Nexis 3D model, "Posouzení EC3",
//! anchorage in Hilti PROFIS by STN EN 1992-4):
//!
//! 1. the drawn steel members (columns, beams, bracing rods) become a
//!    space frame ([`crate::frame3d`]): joined where their axes meet, a
//!    beam on a beam where their sections touch; each member's ends as
//!    its Properties set them (pinned, fixed); the rods axial only and,
//!    as set, only pulling; each column's foot a support;
//! 2. the loads: self-weight of the sections (the makers' kg/m), the
//!    roof's build-up and roofing, the snow and the wind on the roof
//!    over it (the statics' snow zone, altitude, wind zone, terrain),
//!    each square metre of the roof handed to the nearest beam that
//!    carries the roofing;
//! 3. the combinations of STN EN 1990 (6.10) with γ and ψ0 from the
//!    project's tables, each combination solved on its own (rods that
//!    only pull make it non-linear);
//! 4. the members' forces (N, Vy, Vz, Mt, My, Mz) and deflections, and
//!    each foot's forces on its foundation per combination: what Hilti
//!    PROFIS takes for the anchors.
//!
//! No check of the members (STN EN 1993-1-1) nor of the anchors (STN EN
//! 1992-4) yet: those wait for the norms (George's choice 2026-12-07,
//! "Začať 3D rámom a reakciami"). Every value of a norm comes from the
//! project's tables; nothing here is one.

#![allow(clippy::needless_range_loop)]

use crate::frame3d::{self, Case, Forces, LineLoad, Member, Node, NodeLoad, PointLoad, Solution};
use crate::statics::{self, value, T_COMBINATION, T_PSI};
use crate::wind::{self, RoofWind};
use creabim_core::fireparams::ParamTable;
use creabim_core::framing::{self, EndFix, Role, SectionData, Shape};
use creabim_core::members::{Roof, RoofFace};
use creabim_core::results::{CalcValue as V, ResultSet, Unit};
use creabim_core::{polygon, ElementId, ElementKind, Model};
use glam::{DVec2, DVec3};
use serde::{Deserialize, Serialize};

/// The calculation's key among the written results.
pub const CALC: &str = "steelframe";

/// The steel's elastic constants (E, G, ν), from the project's tables.
pub const T_STEEL: &str = "stat_steel_material";

/// The rows of [`T_STEEL`], every value empty (doplní sa).
pub fn steel_template() -> ParamTable {
    ParamTable {
        id: T_STEEL.into(),
        norm: "STN EN 1993-1-1, 3.2.6".into(),
        edition: String::new(),
        columns: vec!["key".into(), "value".into(), "text".into()],
        rows: [
            ("E", "modul pružnosti E [MPa]"),
            ("G", "modul pružnosti v šmyku G [MPa]"),
            ("nu", "Poissonov súčiniteľ ν"),
        ]
        .iter()
        .map(|(k, t)| vec![k.to_string(), String::new(), t.to_string()])
        .collect(),
        changed: vec![],
    }
}

// -------------------------------------------------------------- settings

/// Which beams carry the roofing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Carry {
    /// The beams running down the slope (rafters) when there are two or
    /// more, else those across it; a flat roof: the largest family.
    #[default]
    Auto,
    /// The beams down the slope.
    Along,
    /// The beams across the slope (purlins).
    Across,
    /// Every beam under the roof.
    All,
}

impl Carry {
    pub const ALL: [Carry; 4] = [Carry::Auto, Carry::Along, Carry::Across, Carry::All];
    pub fn label(self) -> &'static str {
        match self {
            Carry::Auto => "automaticky",
            Carry::Along => "nosníky v smere spádu (krokvy)",
            Carry::Across => "nosníky naprieč spádu (väznice)",
            Carry::All => "všetky nosníky pod strechou",
        }
    }
}

/// What the designer sets, kept with the written results.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// The roof's build-up and roofing, kN/m² of the slope, typed; none
    /// takes the roof's layers and the statics' roofing.
    pub roof_g: Option<f64>,
    /// The snow on the roof s, kN/m² of plan, typed; none takes
    /// μ1·Ce·Ct·sk from the tables.
    pub snow: Option<f64>,
    /// A frame of a single-storey hall with a light roof: the snow and the
    /// wind with their own γ and ψ0 (STN EN 1991-1-3/NA1, NA.2.10).
    pub light_hall: bool,
    /// The wind on the roof by STN EN 1991-1-4/NA (the tables' cpe).
    pub wind: bool,
    /// The wind as on an open shelter: the roof a free-standing canopy
    /// (7.3), the walls plane lattices (7.11); off: a closed building's
    /// cpe on the roof only.
    pub canopy: bool,
    /// The blockage under the canopy φ (7.3(3)), 0 empty – 1 full.
    pub blocking: f64,
    /// The walls' mesh infill: its pitch and wire Ø, mm; none: the
    /// walls are the frame's members only.
    pub mesh: Option<(f64, f64)>,
    pub carry: Carry,
    /// Bracing rods carry tension only.
    pub tension_only: bool,
    /// The thinnest wall of a hollow section the check may propose in
    /// place of a member's, mm (the designer's choice, not the norm's).
    pub min_wall: f64,
    /// The deflection limit agreed for the project, L/x of beams (STN EN
    /// 1993-1-1:2024 9.2 gives none); none: only shown.
    pub defl_limit: Option<f64>,
    /// The beams' compressed flanges are held sideways all along (purlins,
    /// a deck: 8.3.2.1(2)): no lateral–torsional buckling of I, H, U.
    pub flange_held: bool,
    /// The throat a of the fillet welds all round the members' ends, mm
    /// (STN EN 1993-1-8 4.5.2; the norm's least 3 mm by default).
    pub weld_a: f64,
    /// The bolted joint typed in the window (STN EN 1993-1-8, 3).
    pub bolt: crate::jointcheck::BoltJoint,
    /// The fillet weld typed in the window (STN EN 1993-1-8, 4.5.3).
    pub weld: crate::jointcheck::WeldJoint,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            roof_g: None,
            snow: None,
            light_hall: false,
            wind: true,
            canopy: true,
            blocking: 1.0,
            mesh: None,
            carry: Carry::Auto,
            tension_only: true,
            defl_limit: None,
            flange_held: false,
            min_wall: 3.0,
            weld_a: 3.0,
            bolt: crate::jointcheck::BoltJoint::default(),
            weld: crate::jointcheck::WeldJoint::default(),
        }
    }
}

// --------------------------------------------------------------- results

/// A drawn member.
#[derive(Clone, Debug, PartialEq)]
pub struct Bar {
    pub id: ElementId,
    pub mark: String,
    pub role: Role,
    pub section: SectionData,
    pub grade: String,
    /// Its axis, m.
    pub a: DVec3,
    pub b: DVec3,
    pub ends: [EndFix; 2],
    /// A tie rod's couplers.
    pub couplers: u8,
    /// Its finite members in order from `a`, and where each starts along
    /// it, m.
    pub elems: Vec<usize>,
    pub at: Vec<f64>,
    /// Carries the roofing.
    pub carries: bool,
    /// A column's base plate and anchors (its foot).
    pub base: Option<creabim_core::baseplate::BasePlate>,
    /// What to know of a plate drawn under it (Slovak).
    pub base_notes: Vec<String>,
}

impl Bar {
    pub fn length(&self) -> f64 {
        self.a.distance(self.b)
    }
    pub fn mass(&self) -> f64 {
        self.section
            .mass
            .unwrap_or(self.section.area * framing::STEEL_DENSITY)
            * self.length()
    }
}

/// A column's foot held by its foundation.
#[derive(Clone, Debug, PartialEq)]
pub struct Support {
    /// "P1"…
    pub name: String,
    pub node: usize,
    pub bar: usize,
    pub fixed: bool,
}

/// What a load case is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    SelfWeight,
    Permanent,
    Snow,
    /// The roof's imposed load of category H: never with the snow or the
    /// wind (STN EN 1991-1-1, 3.3.2(1)).
    Imposed,
    Wind,
}

#[derive(Clone, Debug, PartialEq)]
pub struct LoadCase {
    pub name: String,
    /// G1, G2, S, Sľ, Sp, W1…
    pub mark: String,
    pub kind: Kind,
    pub case: Case,
    /// The loads' resultant, kN.
    pub total: DVec3,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Combo {
    pub name: String,
    pub factors: Vec<f64>,
    /// Ultimate (únosnosť) or characteristic serviceability.
    pub uls: bool,
    /// Of the accidental situation (exceptional snow).
    pub accidental: bool,
    pub sol: Option<Solution>,
    /// The sway imperfection added (7.3.2), its direction's name.
    pub imperf: Option<String>,
    /// Its φ0 (7.3.2(2)): true 1/200 for a plastic check, false 1/400
    /// for an elastic one, with the 1/200 combination of the same
    /// direction (which decides the member's class).
    pub imperf_pl: Option<(bool, usize)>,
    /// The elastic critical load factor αcr (7.2.1).
    pub alpha_cr: Option<f64>,
}

/// One extreme of a member's force: the value, the combination and
/// where along the member, m.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Peak {
    pub v: f64,
    pub combo: usize,
    pub at: f64,
}

/// A member's forces over the ULS combinations and its deflection over
/// the characteristic ones.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Envelope {
    /// N, Vy, Vz, Mt, My, Mz: the largest and the least.
    pub max: [Peak; 6],
    pub min: [Peak; 6],
    /// The largest deflection between its nodes, m, the span it is
    /// measured on, m, and the combination.
    pub w: f64,
    pub span: f64,
    pub w_combo: usize,
}

/// The force of a column's foot on its foundation in one ULS
/// combination, global axes: N up (tension +), Vx, Vy, Mx, My, Mz.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FootForce {
    pub combo: usize,
    pub n: f64,
    pub vx: f64,
    pub vy: f64,
    pub mx: f64,
    pub my: f64,
    pub mz: f64,
}

impl FootForce {
    pub fn v(&self) -> f64 {
        self.vx.hypot(self.vy)
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct FootResult {
    /// Per ULS combination (its index among the combos).
    pub all: Vec<FootForce>,
    /// What decides the anchors: the most tension, the most
    /// compression, the most shear (resultant).
    pub tension: Option<FootForce>,
    pub compression: Option<FootForce>,
    pub shear: Option<FootForce>,
    /// Characteristic, per load case: Rz on the foundation (down +).
    pub per_case: Vec<f64>,
}

/// One row of the roof's load table.
#[derive(Clone, Debug, PartialEq)]
pub struct LoadRow {
    pub name: String,
    pub thick: Option<f64>,
    pub unit: Option<f64>,
    pub gk: f64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct RoofLoads {
    /// The roof element, its form and pitch, °.
    pub roof: Option<ElementId>,
    pub form: String,
    pub pitch: f64,
    /// Plan area loaded, m².
    pub area: f64,
    pub rows: Vec<LoadRow>,
    /// Permanent kN/m² of slope; snow kN/m² of plan.
    pub g: f64,
    pub s: Option<f64>,
    pub s_note: String,
    /// The wind: its reference height, qp and the cases' names, or why
    /// none.
    pub wind_note: String,
    pub qp: Option<f64>,
}

/// The shear under a base plate against its friction (STN EN 1993-1-8,
/// 6.2.2(6)): the combination where V/Ff,Rd is largest.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct BaseFriction {
    pub support: usize,
    pub cf: f64,
    /// V and Ff,Rd = Cf,d·Nc,Ed, kN; N tension +.
    pub v: f64,
    pub n: f64,
    pub ff: f64,
    pub util: f64,
    pub combo: usize,
}

/// The whole calculation.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SteelFrame {
    pub bars: Vec<Bar>,
    pub fe: frame3d::Frame,
    /// The finite members' owner (an index of `bars`).
    pub owner: Vec<usize>,
    pub supports: Vec<Support>,
    pub roof: RoofLoads,
    pub cases: Vec<LoadCase>,
    pub combos: Vec<Combo>,
    pub env: Vec<Envelope>,
    pub feet: Vec<FootResult>,
    /// The members' check by STN EN 1993-1-1 (per bar; none where the
    /// norm's tables are missing).
    pub checks: Vec<Option<BarCheck>>,
    /// The fillet welds all round the members' ends (STN EN 1993-1-8).
    pub welds: Vec<crate::jointcheck::WeldCheck>,
    /// The friction under each base plate (6.2.2(6)), per support.
    pub base: Vec<BaseFriction>,
    /// The base plates with anchors (STN EN 1993-1-8, 6.2.8, 6.3.4): the
    /// bar of each, its check.
    pub bases: Vec<(usize, crate::basecheck::BaseCheck)>,
    /// The rotational stiffness each base had in the frame, per bar, in
    /// the column's y and z, kNm/rad; none: fixed.
    pub base_springs: Vec<(usize, [Option<f64>; 2])>,
    /// How many times the frame was solved for the bases' stiffness.
    pub base_passes: usize,
    /// The global analysis (7.2): least αcr, its combination, the sway
    /// imperfection φ.
    pub analysis: Option<Analysis>,
    /// E, G used, MPa.
    pub e: Option<f64>,
    pub g: Option<f64>,
    pub notes: Vec<String>,
    pub waits: Vec<String>,
    pub sources: Vec<String>,
    /// Why the frame could not be solved.
    pub error: Option<String>,
    /// The equation of the ultimate combinations ("6.10", "6.10a/b").
    pub equation: String,
}

impl SteelFrame {
    pub fn mass(&self) -> f64 {
        self.bars.iter().map(|b| b.mass()).sum()
    }
    pub fn paint_area(&self) -> f64 {
        self.bars
            .iter()
            .map(|b| b.section.paint_perimeter() * b.length())
            .sum()
    }
}

/// The force names, in [`Forces`]' order.
pub const FORCES: [&str; 6] = ["N", "Vy", "Vz", "Mt", "My", "Mz"];

fn force(f: &Forces, k: usize) -> f64 {
    [f.n, f.vy, f.vz, f.mt, f.my, f.mz][k]
}

// -------------------------------------------------------------- geometry

fn size(s: &SectionData) -> f64 {
    s.h.max(s.b)
}

/// The torsion constant: the maker's, else worked out from the walls
/// (a closed hollow section by Bredt, thin open walls Σ b·t³/3, a round
/// bar π·d⁴/32).
fn torsion(s: &SectionData) -> (f64, bool) {
    if let Some(it) = creabim_core::steeltables::torsion_constant(&s.name) {
        return (it, true);
    }
    let it = match s.shape {
        Shape::Hollow => {
            let t = s.tw;
            let am = (s.h - t) * (s.b - t);
            let p = 2.0 * ((s.h - t) + (s.b - t));
            4.0 * am * am * t / p
        }
        Shape::I | Shape::U => (2.0 * s.b * s.tf.powi(3) + (s.h - 2.0 * s.tf) * s.tw.powi(3)) / 3.0,
        Shape::L => (s.h + s.b - s.tw) * s.tw.powi(3) / 3.0,
        Shape::Bar => std::f64::consts::PI * s.b.powi(4) / 32.0,
        Shape::Timber => {
            let (a, b) = (s.h.max(s.b), s.h.min(s.b));
            a * b.powi(3) / 3.0 * (1.0 - 0.63 * b / a)
        }
    };
    (it, false)
}

/// Closest points of segments p0–p1 and q0–q1: (s, t) along each.
fn closest(p0: DVec3, p1: DVec3, q0: DVec3, q1: DVec3) -> (f64, f64) {
    let d1 = p1 - p0;
    let d2 = q1 - q0;
    let r = p0 - q0;
    let a = d1.dot(d1);
    let e = d2.dot(d2);
    let f = d2.dot(r);
    if a < 1e-12 || e < 1e-12 {
        return (0.0, 0.0);
    }
    let c = d1.dot(r);
    let b = d1.dot(d2);
    let den = a * e - b * b;
    let mut s = if den > 1e-12 {
        ((b * f - c * e) / den).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let mut t = (b * s + f) / e;
    if t < 0.0 {
        t = 0.0;
        s = (-c / a).clamp(0.0, 1.0);
    } else if t > 1.0 {
        t = 1.0;
        s = ((b - c) / a).clamp(0.0, 1.0);
    }
    (s, t)
}

fn param_on(p: DVec3, a: DVec3, b: DVec3) -> f64 {
    let d = b - a;
    let l2 = d.length_squared();
    if l2 < 1e-12 {
        0.0
    } else {
        ((p - a).dot(d) / l2).clamp(0.0, 1.0)
    }
}

/// Plan distance from `p` to the plan of segment a–b and the parameter.
fn plan_dist(p: DVec2, a: DVec2, b: DVec2) -> (f64, f64) {
    let d = b - a;
    let l2 = d.length_squared();
    let t = if l2 < 1e-12 {
        0.0
    } else {
        ((p - a).dot(d) / l2).clamp(0.0, 1.0)
    };
    (p.distance(a + d * t), t)
}

struct Nodes {
    p: Vec<DVec3>,
    parent: Vec<usize>,
}

impl Nodes {
    fn add(&mut self, p: DVec3) -> usize {
        self.p.push(p);
        self.parent.push(self.p.len() - 1);
        self.p.len() - 1
    }
    fn find(&mut self, i: usize) -> usize {
        let mut i = i;
        while self.parent[i] != i {
            self.parent[i] = self.parent[self.parent[i]];
            i = self.parent[i];
        }
        i
    }
    /// Join `b` into `a` (a's place stays).
    fn join(&mut self, a: usize, b: usize) {
        let (ra, rb) = (self.find(a), self.find(b));
        if ra != rb {
            self.parent[rb] = ra;
        }
    }
}

/// The drawn steel members.
fn drawn(model: &Model, out: &mut SteelFrame) {
    let marks: Vec<(ElementId, String)> = framing::positions(model, false)
        .into_iter()
        .flat_map(|p| {
            p.members
                .iter()
                .map(|id| (*id, p.mark.clone()))
                .collect::<Vec<_>>()
        })
        .collect();
    for e in model.iter() {
        let Some(f) = framing::of(e) else { continue };
        if !Role::STEEL.contains(&f.role) {
            continue;
        }
        let Some(sec) = framing::section(&f.section) else {
            out.notes.push(format!(
                "{}: prierez „{}“ nie je v katalógu – prvok vynechaný.",
                e.name, f.section
            ));
            continue;
        };
        let Some((mut a, mut b)) = framing::axis(model, e) else {
            continue;
        };
        if f.role == Role::SteelColumn && a.z > b.z {
            std::mem::swap(&mut a, &mut b);
        }
        if a.distance(b) < 0.01 {
            continue;
        }
        let mark = marks
            .iter()
            .find(|(id, _)| *id == e.id)
            .map(|m| m.1.clone())
            .unwrap_or_else(|| e.name.clone());
        let mark = {
            let n = out
                .bars
                .iter()
                .filter(|b| b.mark == mark || b.mark.starts_with(&format!("{mark}/")))
                .count();
            if n == 0 {
                mark
            } else {
                format!("{mark}/{}", n + 1)
            }
        };
        // its base plate, set or drawn under it as a steel slab
        let foot = match &e.kind {
            ElementKind::Column(c) => creabim_core::baseplate::foot(model, c),
            _ => Default::default(),
        };
        let base_notes = crate::basecheck::foot_notes(&foot);
        if foot.plate.is_none() {
            out.notes
                .extend(base_notes.iter().map(|n| format!("Stĺp {mark}: {n}")));
        }
        out.bars.push(Bar {
            id: e.id,
            mark,
            role: f.role,
            section: sec,
            grade: f.grade.clone(),
            a,
            b,
            ends: f.ends,
            couplers: f.couplers,
            elems: vec![],
            at: vec![],
            carries: false,
            base: foot.plate,
            base_notes,
        });
    }
}

/// The section's height h direction of a drawn member (its local z).
fn up_of(model: &Model, bar: &Bar) -> DVec3 {
    match model.get(bar.id).map(|e| &e.kind) {
        Some(ElementKind::Beam(b)) => b.up.unwrap_or(DVec3::Z),
        Some(ElementKind::Column(c)) => {
            let r = c.rotation.to_radians();
            DVec3::new(-r.sin(), r.cos(), 0.0)
        }
        _ => DVec3::Z,
    }
}

/// Build the finite frame from the bars.
fn assemble(model: &Model, out: &mut SteelFrame, s: &Settings, e: f64, g: f64) {
    let n = out.bars.len();
    let mut nodes = Nodes {
        p: vec![],
        parent: vec![],
    };
    // each bar's points along it: (t, node)
    let mut pts: Vec<Vec<(f64, usize)>> = vec![vec![]; n];
    let mut ends = vec![[0usize; 2]; n];
    for (i, b) in out.bars.iter().enumerate() {
        let na = nodes.add(b.a);
        let nb = nodes.add(b.b);
        ends[i] = [na, nb];
        pts[i].push((0.0, na));
        pts[i].push((1.0, nb));
    }
    let rod = |b: &Bar| b.role.is_rod();
    // an end on another member: at its end, or on its axis between
    for i in 0..n {
        for k in 0..2 {
            let p = if k == 0 { out.bars[i].a } else { out.bars[i].b };
            // every member it touches: a ring's corner lies on the other
            // ring beam's end and on the post's axis at once
            let mut near: Vec<(f64, usize, f64)> = vec![];
            for j in 0..n {
                if j == i || rod(&out.bars[j]) {
                    continue;
                }
                let bj = &out.bars[j];
                let t = param_on(p, bj.a, bj.b);
                let q = bj.a + (bj.b - bj.a) * t;
                let d = p.distance(q);
                let tol = 0.5 * (size(&out.bars[i].section) + size(&bj.section)) + 0.03;
                if d <= tol {
                    near.push((d, j, t));
                }
            }
            near.sort_by(|x, y| x.0.total_cmp(&y.0));
            // ends meeting ends (a column's head and a beam's end)
            for j in 0..n {
                if j == i {
                    continue;
                }
                for kk in 0..2 {
                    let q = if kk == 0 {
                        out.bars[j].a
                    } else {
                        out.bars[j].b
                    };
                    let tol =
                        0.5 * (size(&out.bars[i].section) + size(&out.bars[j].section)) + 0.03;
                    if p.distance(q) <= tol.min(0.05) {
                        nodes.join(ends[j][kk], ends[i][k]);
                    }
                }
            }
            let mut moved = false;
            for (_, j, t) in near {
                let lj = out.bars[j].length();
                let tol = 0.5 * (size(&out.bars[i].section) + size(&out.bars[j].section)) + 0.03;
                if t * lj <= tol {
                    nodes.join(ends[j][0], ends[i][k]);
                } else if (1.0 - t) * lj <= tol {
                    nodes.join(ends[j][1], ends[i][k]);
                } else {
                    // on the axis: the member's end moves onto it (onto
                    // the nearest only)
                    if !moved {
                        let q = out.bars[j].a + (out.bars[j].b - out.bars[j].a) * t;
                        let r = nodes.find(ends[i][k]);
                        nodes.p[r] = q;
                        moved = true;
                    }
                    pts[j].push((t, ends[i][k]));
                }
            }
        }
    }
    // members crossing each other (a rafter on a purlin): one node
    for i in 0..n {
        if rod(&out.bars[i]) {
            continue;
        }
        for j in i + 1..n {
            if rod(&out.bars[j]) {
                continue;
            }
            let (bi, bj) = (&out.bars[i], &out.bars[j]);
            let (si, tj) = closest(bi.a, bi.b, bj.a, bj.b);
            let pi = bi.a + (bi.b - bi.a) * si;
            let pj = bj.a + (bj.b - bj.a) * tj;
            let tol = 0.5 * (size(&bi.section) + size(&bj.section)) + 0.03;
            if pi.distance(pj) > tol {
                continue;
            }
            let (li, lj) = (bi.length(), bj.length());
            let inner_i = si * li > tol && (1.0 - si) * li > tol;
            let inner_j = tj * lj > tol && (1.0 - tj) * lj > tol;
            if !(inner_i && inner_j) {
                continue; // an end: joined above
            }
            if (bi.b - bi.a)
                .normalize()
                .cross((bj.b - bj.a).normalize())
                .length()
                < 0.05
            {
                continue; // side by side
            }
            let nd = nodes.add((pi + pj) / 2.0);
            pts[i].push((si, nd));
            pts[j].push((tj, nd));
        }
    }
    // points that came to lie on one another (a rod's end and a crossing
    // on the same post): one node, else a member of no length
    let count = nodes.p.len();
    for a in 0..count {
        for b in a + 1..count {
            let (ra, rb) = (nodes.find(a), nodes.find(b));
            if ra != rb && nodes.p[ra].distance(nodes.p[rb]) < 1e-3 {
                nodes.join(ra, rb);
            }
        }
    }
    // the finite members
    let mut index = vec![usize::MAX; nodes.p.len()];
    let mut fe = frame3d::Frame::default();
    for i in 0..nodes.p.len() {
        let r = nodes.find(i);
        if index[r] == usize::MAX {
            index[r] = fe.nodes.len();
            fe.nodes.push(Node::free(nodes.p[r]));
        }
        index[i] = index[r];
    }
    let steel_g = g;
    for (bi, b) in out.bars.iter_mut().enumerate() {
        let mut p = pts[bi].clone();
        p.sort_by(|x, y| x.0.total_cmp(&y.0));
        let mut seq: Vec<(f64, usize)> = vec![];
        for (t, nd) in p {
            let id = index[nd];
            if seq.last().is_some_and(|l| l.1 == id) {
                continue;
            }
            seq.push((t, id));
        }
        let l = b.length();
        let (it, _) = torsion(&b.section);
        let up = up_of(model, b);
        let is_rod = b.role.is_rod();
        let col = b.role == Role::SteelColumn;
        b.elems.clear();
        b.at.clear();
        for w in seq.windows(2) {
            let (t0, n0) = w[0];
            let (t1, n1) = w[1];
            if n0 == n1 {
                continue;
            }
            let first = b.elems.is_empty();
            let last = (t1 - 1.0).abs() < 1e-9;
            // a column's foot is the support's: no hinge in the member
            let hinge = [
                first && b.ends[0] == EndFix::Pinned && !col,
                last && b.ends[1] == EndFix::Pinned,
            ];
            b.elems.push(fe.members.len());
            b.at.push(t0 * l);
            fe.members.push(Member {
                a: n0,
                b: n1,
                ea: e * b.section.area,
                eiy: e * b.section.iy,
                eiz: e * b.section.iz,
                gj: steel_g * it,
                up,
                hinge,
                rod: is_rod,
                tension_only: is_rod && s.tension_only,
            });
            out.owner.push(bi);
        }
    }
    // the supports: a column's foot nothing else meets
    let mut k = 0;
    for (bi, b) in out.bars.iter().enumerate() {
        if b.role != Role::SteelColumn || b.elems.is_empty() || b.ends[0] == EndFix::Free {
            continue;
        }
        let foot = fe.members[b.elems[0]].a;
        // nothing but rods meets the foot
        let held = fe
            .members
            .iter()
            .enumerate()
            .any(|(mi, m)| (m.a == foot || m.b == foot) && out.owner[mi] != bi && !m.rod);
        if held {
            continue;
        }
        k += 1;
        let mut fixed = b.ends[0] == EndFix::Fixed;
        fe.nodes[foot].fix = if fixed {
            [true; 6]
        } else {
            [true, true, true, false, false, false]
        };
        // by the base plate: rigid (fixed) or a spring per plane (George
        // 2026-12-21); a foot "by base plate" with none drawn stays hinged
        if b.ends[0] == EndFix::Base {
            if let Some((_, sp)) = out.base_springs.iter().find(|(i, _)| *i == bi) {
                if sp[0].is_none() && sp[1].is_none() {
                    fixed = true;
                    fe.nodes[foot].fix = [true; 6];
                } else {
                    let [_, ey, ez] = fe.axes(b.elems[0]);
                    let ex = (b.b - b.a).normalize_or_zero();
                    // a rigid plane next to a sprung one: its own Sj,ini
                    let pick = |v: Option<f64>, k: usize| {
                        v.unwrap_or_else(|| {
                            out.bases
                                .iter()
                                .find(|(i, _)| *i == bi)
                                .map_or(0.0, |(_, c)| c.axes[k].sj_pure)
                        })
                    };
                    let (sy, sz) = (pick(sp[0], 0), pick(sp[1], 1));
                    let mut m = [[0.0; 3]; 3];
                    for r in 0..3 {
                        for c in 0..3 {
                            m[r][c] = sy * ey[r] * ey[c] + sz * ez[r] * ez[c];
                        }
                    }
                    fe.nodes[foot].spring = m;
                    // the plate's anchors hold it from turning about the
                    // upright column's axis
                    if ex.z.abs() > 0.99 {
                        fe.nodes[foot].fix[5] = true;
                    }
                }
            }
        }
        out.supports.push(Support {
            name: format!("P{k}"),
            node: foot,
            bar: bi,
            fixed,
        });
    }
    out.fe = fe;
}

// ----------------------------------------------------------------- loads

/// The roof the frame carries: the roof whose eaves hold most of the
/// beams' midpoints.
fn roof_over(model: &Model, bars: &[Bar]) -> Option<(ElementId, Roof)> {
    let mut best: Option<(usize, ElementId, Roof)> = None;
    for e in model.iter() {
        let ElementKind::Roof(r) = &e.kind else {
            continue;
        };
        if r.boundary.len() < 3 {
            continue;
        }
        let eaves = creabim_core::walls::grown(&r.eave_outline(), 0.3);
        let n = bars
            .iter()
            .filter(|b| b.role == Role::SteelBeam)
            .filter(|b| polygon::contains(&eaves, ((b.a + b.b) / 2.0).truncate()))
            .count();
        if n > 0 && best.as_ref().is_none_or(|b| n > b.0) {
            best = Some((n, e.id, r.clone()));
        }
    }
    best.map(|b| (b.1, b.2))
}

/// The convex hull of points (monotone chain), counter-clockwise.
fn hull(mut p: Vec<DVec2>) -> Vec<DVec2> {
    p.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
    p.dedup_by(|a, b| a.distance(*b) < 1e-6);
    if p.len() < 3 {
        return p;
    }
    let cross = |o: DVec2, a: DVec2, b: DVec2| (a - o).perp_dot(b - o);
    let mut h: Vec<DVec2> = vec![];
    for pass in 0..2 {
        let start = h.len();
        let it: Box<dyn Iterator<Item = &DVec2>> = if pass == 0 {
            Box::new(p.iter())
        } else {
            Box::new(p.iter().rev())
        };
        for &q in it {
            while h.len() >= start + 2 && cross(h[h.len() - 2], h[h.len() - 1], q) <= 0.0 {
                h.pop();
            }
            h.push(q);
        }
        h.pop();
    }
    h
}

fn face_at(faces: &[RoofFace], p: DVec2) -> Option<&RoofFace> {
    faces
        .iter()
        .find(|f| polygon::contains(&f.outline, p))
        .or_else(|| {
            faces.iter().min_by(|a, b| {
                let c = |f: &RoofFace| {
                    f.outline
                        .iter()
                        .map(|q| q.distance(p))
                        .fold(f64::MAX, f64::min)
                };
                c(a).total_cmp(&c(b))
            })
        })
}

fn plan_dir(b: &Bar) -> Option<DVec2> {
    let d = (b.b - b.a).truncate();
    (d.length() > 0.05).then(|| d.normalize())
}

/// Pick the beams that carry the roofing.
fn carriers(
    bars: &mut [Bar],
    s: &Settings,
    slope: Option<DVec2>,
    inside: &dyn Fn(&Bar) -> bool,
) -> String {
    let beams: Vec<usize> = (0..bars.len())
        .filter(|&i| bars[i].role == Role::SteelBeam && inside(&bars[i]))
        .collect();
    let along = |i: usize, d: DVec2| plan_dir(&bars[i]).is_some_and(|p| p.dot(d).abs() > 0.9);
    let across = |i: usize, d: DVec2| plan_dir(&bars[i]).is_some_and(|p| p.dot(d).abs() < 0.2);
    let pick: Vec<usize> = match (s.carry, slope) {
        (Carry::All, _) => beams.clone(),
        (Carry::Along, Some(d)) => beams.iter().copied().filter(|&i| along(i, d)).collect(),
        (Carry::Across, Some(d)) => beams.iter().copied().filter(|&i| across(i, d)).collect(),
        (Carry::Auto, Some(d)) => {
            let a: Vec<usize> = beams.iter().copied().filter(|&i| along(i, d)).collect();
            if a.len() >= 2 {
                a
            } else {
                beams.iter().copied().filter(|&i| across(i, d)).collect()
            }
        }
        (_, None) => {
            // flat: the family of directions with most beams
            let mut fam: Vec<(DVec2, Vec<usize>)> = vec![];
            for &i in &beams {
                let Some(d) = plan_dir(&bars[i]) else {
                    continue;
                };
                match fam.iter_mut().find(|f| f.0.dot(d).abs() > 0.9) {
                    Some(f) => f.1.push(i),
                    None => fam.push((d, vec![i])),
                }
            }
            fam.into_iter()
                .max_by_key(|f| f.1.len())
                .map(|f| f.1)
                .unwrap_or_default()
        }
    };
    // a beam right under another in plan (a ring under the end rafter)
    // carries nothing: the roof lies on the upper one
    let mid_z = |b: &Bar| (b.a.z + b.b.z) / 2.0;
    let under = |i: usize, j: usize| {
        let (bi, bj) = (&bars[i], &bars[j]);
        let (Some(di), Some(dj)) = (plan_dir(bi), plan_dir(bj)) else {
            return false;
        };
        di.dot(dj).abs() > 0.99
            && plan_dist(bi.a.truncate(), bj.a.truncate(), bj.b.truncate()).0 < 0.1
            && plan_dist(bi.b.truncate(), bj.a.truncate(), bj.b.truncate()).0 < 0.1
            && mid_z(bj) > mid_z(bi) + 0.05
    };
    let pick: Vec<usize> = pick
        .iter()
        .copied()
        .filter(|&i| !pick.iter().any(|&j| j != i && under(i, j)))
        .collect();
    for &i in &pick {
        bars[i].carries = true;
    }
    match (s.carry, pick.is_empty()) {
        (_, true) => "žiadny nosník nenesie krytinu".into(),
        (Carry::Auto, _) => format!("krytinu nesie nosníkov: {} (automaticky)", pick.len()),
        (c, _) => format!("krytinu nesie nosníkov: {} – {}", pick.len(), c.label()),
    }
}

/// The roof's load table: typed, or its layers and the roofing.
fn roof_rows(
    model: &Model,
    roof: Option<ElementId>,
    ss: &statics::Settings,
    s: &Settings,
    tables: &[ParamTable],
) -> (Vec<LoadRow>, f64) {
    if let Some(g) = s.roof_g {
        return (
            vec![LoadRow {
                name: "skladba strechy a krytina (zadané)".into(),
                thick: None,
                unit: None,
                gk: g,
            }],
            g,
        );
    }
    let mut rows = vec![];
    if let Some(r) = roof {
        let (_, parts) = statics::build_up(model, r);
        for p in parts {
            rows.push(LoadRow {
                name: p.name,
                thick: Some(p.size),
                unit: p.unit_weight,
                gk: p.load,
            });
        }
    }
    if !ss.roofing.trim().is_empty() {
        if let Some(v) = value(tables, statics::T_ROOF_LOADS, ss.roofing.trim(), "value") {
            rows.push(LoadRow {
                name: format!("krytina ({})", ss.roofing.trim()),
                thick: None,
                unit: None,
                gk: v,
            });
        }
    }
    let g = rows.iter().map(|r| r.gk).sum();
    (rows, g)
}

/// The snow per m² of plan at a pitch, or why none.
fn snow_at(
    model: &Model,
    ss: &statics::Settings,
    s: &Settings,
    tables: &[ParamTable],
    pitch: f64,
) -> (Option<f64>, String) {
    if let Some(v) = s.snow {
        return (Some(v), "zadané".into());
    }
    let altitude = statics::site_altitude(model, ss);
    let sk = statics::ground_snow(tables, &ss.snow_zone, altitude);
    let mu = statics::mu1(tables, if ss.snow_guards { 0.0 } else { pitch });
    let ce = value(tables, statics::T_SNOW_EXPOSURE, &ss.exposure, "value");
    let ct = value(tables, statics::T_SNOW_EXPOSURE, "Ct", "value");
    match (sk, mu, ce, ct) {
        (Some(sk), Some(mu), Some(ce), Some(ct)) => (
            Some(mu * ce * ct * sk),
            format!("s = μ1·Ce·Ct·sk = {:.2}·{:.2}·{:.2}·{:.2}", mu, ce, ct, sk).replace('.', ","),
        ),
        _ => (
            None,
            format!(
                "sneh: {} – doplní sa (Statika › Zaťaženia: snehová oblasť, nadmorská výška; tabuľky noriem), alebo zadaj s",
                [
                    sk.is_none().then_some("sk"),
                    mu.is_none().then_some("μ1"),
                    ce.is_none().then_some("Ce"),
                    ct.is_none().then_some("Ct"),
                ]
                .into_iter()
                .flatten()
                .collect::<Vec<_>>()
                .join(", ")
            ),
        ),
    }
}

/// The load cases: self-weight, then the roof's permanent load, snow and
/// wind handed to the carrying beams.
fn loads(
    model: &Model,
    out: &mut SteelFrame,
    ss: &statics::Settings,
    s: &Settings,
    tables: &[ParamTable],
) {
    let fe = &out.fe;
    let nm = fe.members.len();
    // self-weight
    let mut g1 = Case::default();
    for (mi, &bi) in out.owner.iter().enumerate() {
        let b = &out.bars[bi];
        let kg = b
            .section
            .mass
            .unwrap_or(b.section.area * framing::STEEL_DENSITY);
        g1.lines.push(LineLoad {
            member: mi,
            q: DVec3::new(0.0, 0.0, -kg * statics::GRAVITY / 1000.0),
        });
    }
    let mut cases = vec![LoadCase {
        name: "Vlastná tiaž".into(),
        mark: "G1".into(),
        kind: Kind::SelfWeight,
        total: g1.total(fe),
        case: g1,
    }];
    // the roof
    let roof = roof_over(model, &out.bars);
    let (roof_id, faces, eaves, base) = match &roof {
        Some((id, r)) => (Some(*id), r.faces(), r.eave_outline(), r.base(model)),
        None => (None, vec![], vec![], 0.0),
    };
    let (rows, g_roof) = roof_rows(model, roof_id, ss, s, tables);
    out.roof.roof = roof_id;
    out.roof.rows = rows;
    out.roof.g = g_roof;
    // the main slope
    let main = faces.iter().max_by(|a, b| {
        polygon::signed_area2(&a.outline)
            .abs()
            .total_cmp(&polygon::signed_area2(&b.outline).abs())
    });
    let slope = main.and_then(|f| (f.g.length() > 1e-3).then(|| f.g.normalize()));
    out.roof.pitch = main.map_or(0.0, |f| f.g.length().atan().to_degrees());
    out.roof.form = roof
        .as_ref()
        .map(|(_, r)| wind::Form::of(r).label().to_string())
        .unwrap_or_default();
    // the beams under it carry it
    let area_poly: Vec<DVec2> = if eaves.len() >= 3 {
        eaves.clone()
    } else if s.roof_g.is_some() || s.snow.is_some() {
        // no roof drawn: the beams' outline in plan
        let pts: Vec<DVec2> = out
            .bars
            .iter()
            .filter(|b| b.role == Role::SteelBeam)
            .flat_map(|b| [b.a.truncate(), b.b.truncate()])
            .collect();
        hull(pts)
    } else {
        vec![]
    };
    if area_poly.len() < 3 {
        out.notes.push(
            "Nad oceľovými nosníkmi nie je nakreslená strecha: zaťaženie strechy, sneh a vietor sa nepočítajú (nakresli strechu alebo zadaj gk a s).".into(),
        );
        out.cases = cases;
        return;
    }
    let roof_top = |p: DVec2| face_at(&faces, p).map(|f| base + f.z(p));
    let grown = creabim_core::walls::grown(&area_poly, 0.3);
    let near_roof = |b: &Bar| {
        let m = (b.a + b.b) / 2.0;
        if !polygon::contains(&grown, m.truncate()) {
            return false;
        }
        match roof_top(m.truncate()) {
            Some(z) => m.z + b.section.h / 2.0 >= z - 0.6 && m.z <= z + 0.6,
            None => true,
        }
    };
    let mut note = carriers(&mut out.bars, s, slope, &near_roof);
    if !out.bars.iter().any(|b| b.carries) {
        // heights not matching the roof: by plan only
        let in_plan = |b: &Bar| polygon::contains(&grown, ((b.a + b.b) / 2.0).truncate());
        note = carriers(&mut out.bars, s, slope, &in_plan);
        if out.bars.iter().any(|b| b.carries) {
            note += " (výška strechy nesedí s nosníkmi – podľa pôdorysu)";
        }
    }
    out.notes.push(format!("Strecha: {note}."));
    let carry: Vec<usize> = (0..out.bars.len())
        .filter(|&i| out.bars[i].carries)
        .collect();
    if carry.is_empty() {
        out.cases = cases;
        return;
    }
    // snow and wind
    let (s0, s_note) = snow_at(model, ss, s, tables, out.roof.pitch);
    out.roof.s = s0;
    out.roof.s_note = s_note.clone();
    if s0.is_none() {
        out.waits.push(s_note);
    }
    let rw: Option<RoofWind> = match (&roof, s.wind && !s.canopy) {
        (Some((_, r)), true) => match statics::roof_wind(r, base, tables, ss) {
            Ok(w) => {
                out.roof.qp = Some(w.qp);
                out.roof.wind_note = format!(
                    "{}; ze = {:.2} m, qp(ze) = {:.3} kN/m² (zvislá zložka tlaku na strechu)",
                    w.form.label(),
                    w.ze,
                    w.qp
                )
                .replace('.', ",");
                Some(w)
            }
            Err(e) => {
                out.roof.wind_note = format!("vietor: {e}");
                out.waits.push(format!("vietor na strechu: {e}"));
                None
            }
        },
        (None, true) => {
            out.roof.wind_note = "vietor: strecha nie je nakreslená".into();
            None
        }
        _ => {
            out.roof.wind_note = "vietor vypnutý v nastavení".into();
            None
        }
    };
    // an open shelter: the roof a canopy, the walls lattices
    let open: Option<Open> = if s.wind && s.canopy {
        let form = roof.as_ref().map(|(_, r)| wind::Form::of(r));
        match open_wind(out, form, &faces, &area_poly, base, ss, s, tables) {
            Ok(o) => {
                match form {
                    Some(wind::Form::Mono) => {
                        out.roof.form =
                            "pultový prístrešok (voľne stojaca strecha), tab. 7.6".into()
                    }
                    Some(wind::Form::Flat) => {
                        out.roof.form = "plochý prístrešok (voľne stojaca strecha), tab. 7.6".into()
                    }
                    _ => {}
                }
                out.roof.qp = Some(o.qp_roof);
                out.roof.wind_note = o.note.clone();
                out.notes.extend(o.notes.iter().cloned());
                Some(o)
            }
            Err(e) => {
                out.roof.wind_note = format!("vietor: {e}");
                out.waits.push(format!("vietor na prístrešok: {e}"));
                None
            }
        }
    } else {
        None
    };
    let drift = value(
        tables,
        crate::roofcheck::T_TIMBER_COEF,
        "snow_drift",
        "value",
    );
    let duo = matches!(
        roof.as_ref().map(|(_, r)| wind::Form::of(r)),
        Some(wind::Form::Duo)
    );
    let n_snow = if s0.is_some() {
        if duo && drift.is_some() && s.snow.is_none() {
            3
        } else {
            1
        }
    } else {
        0
    };
    let n_wind = rw.as_ref().map_or(0, |w| w.names.len().min(wind::CASES))
        + open.as_ref().map_or(0, |o| o.cases.len());
    // the force on each finite member per case: [G2, S…, W…]
    let nc = 1 + n_snow + n_wind;
    // a slot per finite member (its line load), then per node (the roof
    // past a carrier's end: on that end's node)
    let mut acc = vec![vec![DVec3::ZERO; nm + fe.nodes.len()]; nc];
    // the roof's imposed load of category H (SK NA tab. 6.10, per m² of
    // the slope by its pitch), a case of its own
    let mut acc_h = vec![DVec3::ZERO; nm + fe.nodes.len()];
    let mut has_h = false;
    let (lo, hi) = area_poly.iter().fold(
        (DVec2::splat(f64::MAX), DVec2::splat(f64::MIN)),
        |(lo, hi), p| (lo.min(*p), hi.max(*p)),
    );
    let ext = hi - lo;
    let step = (ext.x.max(ext.y) / 200.0).clamp(0.02, 0.10);
    // cells that fit the extent exactly
    let (nx, ny) = (
        (ext.x / step).ceil().max(1.0) as usize,
        (ext.y / step).ceil().max(1.0) as usize,
    );
    let (sx, sy) = (ext.x / nx as f64, ext.y / ny as f64);
    let da = sx * sy;
    let mut area = 0.0;
    for iy in 0..ny {
        for ix in 0..nx {
            let p = lo + DVec2::new((ix as f64 + 0.5) * sx, (iy as f64 + 0.5) * sy);
            if !polygon::contains(&area_poly, p) {
                continue;
            }
            area += da;
            // the nearest carrying beam
            let Some((bi, t)) = carry
                .iter()
                .map(|&i| {
                    let (d, t) = plan_dist(p, out.bars[i].a.truncate(), out.bars[i].b.truncate());
                    (d, i, t)
                })
                .min_by(|a, b| a.0.total_cmp(&b.0))
                .map(|(_, i, t)| (i, t))
            else {
                continue;
            };
            let b = &out.bars[bi];
            let (Some(&first), Some(&last)) = (b.elems.first(), b.elems.last()) else {
                continue;
            };
            // past the beam's end (an overhang): onto the end's node
            let (pa, pb) = (b.a.truncate(), b.b.truncate());
            let raw = (p - pa).dot(pb - pa) / (pb - pa).length_squared().max(1e-12);
            let mi = if raw < 0.0 {
                nm + fe.members[first].a
            } else if raw > 1.0 {
                nm + fe.members[last].b
            } else {
                let along = t * b.length();
                let k = b.at.iter().rposition(|a| *a <= along + 1e-9).unwrap_or(0);
                let Some(&mi) = b.elems.get(k) else { continue };
                mi
            };
            let f = face_at(&faces, p);
            let pitch = f.map_or(out.roof.pitch, |f| f.g.length().atan().to_degrees());
            let cos = pitch.to_radians().cos().max(0.05);
            acc[0][mi].z -= g_roof / cos * da;
            if let Some(h) = statics::roof_h(tables, pitch).filter(|h| *h > 0.0) {
                // per m² of plan, as the snow (STN EN 1991-1-1, 6.3.4.2(1))
                acc_h[mi].z -= h * da;
                has_h = true;
            }
            if let Some(s0) = s0 {
                let sp = if s.snow.is_some() {
                    s0
                } else {
                    snow_at(model, ss, s, tables, pitch).0.unwrap_or(s0)
                };
                acc[1][mi].z -= sp * da;
                if n_snow == 3 {
                    let k = drift.unwrap_or(1.0);
                    let side = match (f, slope) {
                        (Some(f), Some(d)) => f.g.dot(d) >= 0.0,
                        _ => true,
                    };
                    acc[2][mi].z -= sp * da * if side { k } else { 1.0 };
                    acc[3][mi].z -= sp * da * if side { 1.0 } else { k };
                }
            }
            if let Some(w) = &rw {
                let v = w.at(p);
                for c in 0..n_wind {
                    acc[1 + n_snow + c][mi].z -= v[c] * da;
                }
            }
            if let Some(o) = &open {
                // the normal of the roof, up
                let up = f.map_or(DVec3::Z, |f| DVec3::new(-f.g.x, -f.g.y, 1.0).normalize());
                for (c, oc) in o.cases.iter().enumerate() {
                    acc[1 + n_snow + c][mi] += o.on_roof(oc, p, up, da / cos);
                }
            }
        }
    }
    out.roof.area = area;
    // the walls' wind onto their posts, along each post
    if let Some(o) = &open {
        for (c, oc) in o.cases.iter().enumerate() {
            for w in &o.walls {
                let nd = w.n.dot(oc.dir);
                if nd.abs() < 0.7 {
                    continue;
                }
                let along = (w.n * nd.signum()).extend(0.0);
                for &(bi, share) in &w.posts {
                    let b = &out.bars[bi];
                    let len = b.length().max(1e-9);
                    for (k, &mi) in b.elems.iter().enumerate() {
                        let l0 = b.at.get(k).copied().unwrap_or(0.0);
                        let l1 = b.at.get(k + 1).copied().unwrap_or(len);
                        acc[1 + n_snow + c][mi] += along * (w.force * share * (l1 - l0) / len);
                    }
                }
            }
        }
    }
    let to_case = |a: &[DVec3]| -> Case {
        Case {
            lines: a[..nm]
                .iter()
                .enumerate()
                .filter(|(_, f)| f.length() > 0.0)
                .map(|(mi, f)| LineLoad {
                    member: mi,
                    q: *f / fe.length(&fe.members[mi]).max(1e-9),
                })
                .collect(),
            nodes: a[nm..]
                .iter()
                .enumerate()
                .filter(|(_, f)| f.length() > 0.0)
                .map(|(node, f)| NodeLoad {
                    node,
                    f: *f,
                    m: DVec3::ZERO,
                })
                .collect(),
            points: vec![],
        }
    };
    let mk = |name: &str, mark: &str, kind: Kind, a: &[DVec3]| {
        let c = to_case(a);
        LoadCase {
            name: name.into(),
            mark: mark.into(),
            kind,
            total: c.total(fe),
            case: c,
        }
    };
    cases.push(mk(
        "Stále – skladba strechy",
        "G2",
        Kind::Permanent,
        &acc[0],
    ));
    if n_snow >= 1 {
        cases.push(mk("Sneh", "S", Kind::Snow, &acc[1]));
    }
    if n_snow == 3 {
        cases.push(mk(
            "Sneh – jedna strana odľahčená",
            "Sľ",
            Kind::Snow,
            &acc[2],
        ));
        cases.push(mk(
            "Sneh – druhá strana odľahčená",
            "Sp",
            Kind::Snow,
            &acc[3],
        ));
    }
    if has_h {
        cases.push(mk(
            "Úžitkové – strecha kategórie H",
            "H",
            Kind::Imposed,
            &acc_h,
        ));
    }
    if let Some(w) = &rw {
        for c in 0..n_wind {
            cases.push(mk(
                &format!("Vietor – {}", w.names[c]),
                &format!("W{}", c + 1),
                Kind::Wind,
                &acc[1 + n_snow + c],
            ));
        }
    }
    if let Some(o) = &open {
        for (c, oc) in o.cases.iter().enumerate() {
            cases.push(mk(
                &format!("Vietor – {}", oc.name),
                &format!("W{}", c + 1),
                Kind::Wind,
                &acc[1 + n_snow + c],
            ));
        }
    }
    out.cases = cases;
}

// ------------------------------------------------------- open shelter

/// A wind case on an open shelter.
struct OpenCase {
    name: String,
    /// The wind's direction in plan (where it blows to).
    dir: DVec2,
    /// The canopy's overall force coefficient (+ down), none: the roof
    /// takes only friction (the wind along the eaves).
    roof_cf: Option<f64>,
    /// The roof's extent along `dir`: its windward and leeward edge.
    span: (f64, f64),
    /// Friction from this far past the windward edge, m (7.5(3)).
    fr_from: f64,
}

/// A wall of the shelter (a side of the posts' outline).
struct WallFace {
    /// Its outward normal in plan.
    n: DVec2,
    /// The posts in it with their share of its force.
    posts: Vec<(usize, f64)>,
    /// The force on it, kN (normal to it).
    force: f64,
}

/// The wind on an open shelter.
struct Open {
    qp_roof: f64,
    /// The roof's friction coefficient (tab. 7.10).
    cfr: f64,
    cases: Vec<OpenCase>,
    walls: Vec<WallFace>,
    note: String,
    notes: Vec<String>,
}

impl Open {
    /// The force on a roof cell at `p` of slope area `a`, normal `up`:
    /// the canopy's resultant at d/4 from the windward edge (fig. 7.16)
    /// as an even pressure 2·cf·qp on the windward half, and the
    /// friction on both faces past `fr_from`.
    fn on_roof(&self, oc: &OpenCase, p: DVec2, up: DVec3, a: f64) -> DVec3 {
        let u = p.dot(oc.dir);
        let (u0, u1) = oc.span;
        let mut f = DVec3::ZERO;
        if let Some(cf) = oc.roof_cf {
            if u < (u0 + u1) / 2.0 {
                f -= up * (2.0 * cf * self.qp_roof * a);
            }
        }
        if self.cfr > 0.0 && u - u0 > oc.fr_from {
            f += oc.dir.extend(0.0) * (2.0 * self.cfr * self.qp_roof * a);
        }
        f
    }
}

/// The wind on an open shelter by STN EN 1991-1-4: the roof (`form`,
/// `faces` over `area` in plan, from `base`) a canopy (7.3), the sides
/// of the posts' outline plane lattices (7.11) of the members in them
/// and the mesh, friction on the roof (7.5).
#[allow(clippy::too_many_arguments)]
fn open_wind(
    out: &SteelFrame,
    form: Option<wind::Form>,
    faces: &[RoofFace],
    area: &[DVec2],
    base: f64,
    ss: &statics::Settings,
    s: &Settings,
    tables: &[ParamTable],
) -> Result<Open, String> {
    use crate::openwind as ow;
    let cols: Vec<usize> = (0..out.bars.len())
        .filter(|&i| out.bars[i].role == Role::SteelColumn)
        .collect();
    if cols.is_empty() {
        return Err("konštrukcia nemá stĺpy".into());
    }
    let ground = cols
        .iter()
        .map(|&i| out.bars[i].a.z.min(out.bars[i].b.z))
        .fold(f64::MAX, f64::min);
    let mut notes = vec![];
    let f2 = |v: f64| format!("{v:.2}").replace('.', ",");
    // the roof
    let roof_top = area
        .iter()
        .filter_map(|p| face_at(faces, *p).map(|f| base + f.z(*p)))
        .fold(f64::MIN, f64::max);
    let top = if roof_top > f64::MIN {
        roof_top
    } else {
        cols.iter()
            .map(|&i| out.bars[i].a.z.max(out.bars[i].b.z))
            .fold(f64::MIN, f64::max)
    };
    let ze_roof = (top - ground).max(0.0);
    let qp_roof = statics::wind_qp(tables, ss, ze_roof)?;
    let main = faces.iter().max_by(|a, b| {
        polygon::signed_area2(&a.outline)
            .abs()
            .total_cmp(&polygon::signed_area2(&b.outline).abs())
    });
    let slope = main.and_then(|f| (f.g.length() > 1e-3).then(|| f.g.normalize()));
    let alpha = main.map_or(0.0, |f| f.g.length().atan().to_degrees());
    let canopy = match form {
        Some(wind::Form::Flat) | Some(wind::Form::Mono) if area.len() >= 3 => {
            Some(ow::canopy_cf(tables, alpha, s.blocking)?)
        }
        Some(_) => {
            notes.push("Vietor: dvojspádový a valbový prístrešok (tab. 7.7, 7.8) zatiaľ nie je – strecha nesie len trenie.".into());
            None
        }
        None => None,
    };
    let cfr = if area.len() >= 3 {
        ow::friction(tables, "very_rough")?
    } else {
        0.0
    };
    // the walls: the sides of the posts' outline
    let bases: Vec<DVec2> = cols.iter().map(|&i| out.bars[i].a.truncate()).collect();
    let outline = hull(bases);
    let phi_mesh = s.mesh.map(|(a, d)| ow::mesh_solidity(a, d));
    let mut walls = vec![];
    let mut wall_rows = vec![];
    let tol = 0.15;
    for k in 0..outline.len() {
        let (pa, pb) = (outline[k], outline[(k + 1) % outline.len()]);
        let e = pb - pa;
        if e.length() < 0.3 {
            continue;
        }
        let dir = e.normalize();
        // counter-clockwise outline: outward to the right
        let n = DVec2::new(dir.y, -dir.x);
        let on = |q: DVec2| {
            let (d, t) = plan_dist(q, pa, pb);
            d < tol && (-0.05..=1.05).contains(&t)
        };
        let mut posts: Vec<(usize, f64, f64)> = cols
            .iter()
            .filter(|&&i| on(out.bars[i].a.truncate()))
            .map(|&i| {
                let b = &out.bars[i];
                (i, (b.a.truncate() - pa).dot(dir), (b.b.z - b.a.z).abs())
            })
            .collect();
        if posts.len() < 2 {
            continue;
        }
        posts.sort_by(|a, b| a.1.total_cmp(&b.1));
        // each post's part of the wall: half of each bay next to it
        let mut trib = vec![0.0; posts.len()];
        for j in 0..posts.len() - 1 {
            let (x0, h0) = (posts[j].1, posts[j].2);
            let (x1, h1) = (posts[j + 1].1, posts[j + 1].2);
            let half = (x1 - x0) / 2.0;
            trib[j] += half * (3.0 * h0 + h1) / 4.0;
            trib[j + 1] += half * (3.0 * h1 + h0) / 4.0;
        }
        let ac: f64 = trib.iter().sum();
        if ac <= 1e-6 {
            continue;
        }
        // the members in its plane
        let frame: f64 = out
            .bars
            .iter()
            .filter(|b| on(b.a.truncate()) && on(b.b.truncate()))
            .map(|b| {
                let w = if b.section.shape == Shape::Bar {
                    b.section.b
                } else {
                    size(&b.section)
                };
                w * b.length()
            })
            .sum::<f64>()
            .min(ac);
        let mesh = phi_mesh.map_or(0.0, |p| p * (ac - frame).max(0.0));
        let phi = ((frame + mesh) / ac).min(1.0);
        let cf_flat = ow::lattice_cf0(tables, false, phi)?;
        let cf_round = if mesh > 0.0 {
            ow::lattice_cf0(tables, true, phi)?
        } else {
            0.0
        };
        let ze = posts
            .iter()
            .map(|p| out.bars[p.0].a.z.max(out.bars[p.0].b.z))
            .fold(f64::MIN, f64::max)
            - ground;
        let qp = statics::wind_qp(tables, ss, ze.max(0.0))?;
        // ψλ ≤ 1 (fig. 7.36): 1,0 on the safe side
        let force = qp * (cf_flat * frame + cf_round * mesh);
        wall_rows.push(format!(
            "stena {} ({} m): Ac {} m², prúty {} m², pletivo {} m², φ {}, cf,0 {}{}, ze {} m, qp {} kN/m², F {} kN",
            walls.len() + 1,
            f2(e.length()),
            f2(ac),
            f2(frame),
            f2(mesh),
            f2(phi),
            f2(cf_flat),
            if mesh > 0.0 {
                format!(" / drôty {}", f2(cf_round))
            } else {
                String::new()
            },
            f2(ze),
            f2(qp),
            f2(force)
        ));
        walls.push(WallFace {
            n,
            posts: posts
                .iter()
                .zip(&trib)
                .map(|(p, t)| (p.0, t / ac))
                .collect(),
            force,
        });
    }
    // the wind's directions: onto each wall
    let mut dirs: Vec<DVec2> = vec![];
    for w in &walls {
        let d = -w.n;
        if !dirs.iter().any(|o| o.dot(d) > 0.99) {
            dirs.push(d);
        }
    }
    if dirs.is_empty() {
        return Err("stĺpy netvoria obrys stien".into());
    }
    let mut cases = vec![];
    for d in dirs {
        let us: Vec<f64> = area.iter().map(|p| p.dot(d)).collect();
        let vs: Vec<f64> = area.iter().map(|p| p.perp_dot(d)).collect();
        let span = (
            us.iter().copied().fold(f64::MAX, f64::min),
            us.iter().copied().fold(f64::MIN, f64::max),
        );
        let width = vs.iter().copied().fold(f64::MIN, f64::max)
            - vs.iter().copied().fold(f64::MAX, f64::min);
        let fr_from = (2.0 * width).min(4.0 * ze_roof);
        let (side, across) = match slope {
            Some(sd) if d.dot(sd).abs() > 0.9 => (
                if d.dot(sd) > 0.0 {
                    "na dolný odkvap (θ = 0°)"
                } else {
                    "na horný odkvap (θ = 180°)"
                },
                true,
            ),
            Some(sd) => (
                if sd.perp_dot(d) > 0.0 {
                    "na bok (θ = 90°)"
                } else {
                    "na bok (θ = 270°)"
                },
                false,
            ),
            None => ("na stenu", true),
        };
        let side = if slope.is_none() {
            let az = d.y.atan2(d.x).to_degrees().rem_euclid(360.0);
            format!("{side} (smer {az:.0}°)")
        } else {
            side.to_string()
        };
        match (canopy, across) {
            (Some(c), true) => {
                for (what, cf) in [("tlak", c.cf_max), ("sanie", c.cf_min)] {
                    cases.push(OpenCase {
                        name: format!("{side}, strecha {what} cf = {}", f2(cf).replace('-', "−")),
                        dir: d,
                        roof_cf: Some(cf),
                        span,
                        fr_from,
                    });
                }
            }
            _ => cases.push(OpenCase {
                name: format!("{side}, steny a trenie"),
                dir: d,
                roof_cf: None,
                span,
                fr_from,
            }),
        }
    }
    let note = match canopy {
        Some(c) => format!(
            "otvorený prístrešok (STN EN 1991-1-4, 7.3, tab. 7.6): α = {}°, φ pod strechou = {}, cf = +{} / {}, výslednica v d/4 od náveterného okraja (obr. 7.16) = rovnomerne 2·cf·qp na náveternej polovici; ze = {} m, qp(ze) = {} kN/m²; trenie cfr = {} (tab. 7.10, veľmi drsný povrch) na oboch plochách strechy za min(2b; 4h) od náveterného okraja (7.5(3))",
            format!("{:.1}", c.alpha).replace('.', ","),
            f2(c.phi),
            f2(c.cf_max),
            f2(c.cf_min).replace('-', "−"),
            f2(ze_roof),
            f2(qp_roof),
            f2(cfr)
        ),
        None => format!(
            "otvorený prístrešok: ze = {} m, qp(ze) = {} kN/m²",
            f2(ze_roof),
            f2(qp_roof)
        ),
    };
    notes.push(format!(
        "Vietor na steny ako rovinné priehradové konštrukcie (7.11): cf = cf,0·ψλ, ψλ = 1,0 (≤ 1 podľa obr. 7.36, na strane bezpečnosti); prúty obr. 7.33, {}; záveterná stena bez tienenia (celá sila). {}.",
        match (s.mesh, phi_mesh) {
            (Some((a, d)), Some(p)) => format!(
                "pletivo {}/{}/{} mm φ = {} obr. 7.35 (drôty kruhového prierezu)",
                f2(a).trim_end_matches(",00"),
                f2(a).trim_end_matches(",00"),
                f2(d).trim_end_matches(",00"),
                f2(p)
            ),
            _ => "bez výplne".into(),
        },
        wall_rows.join("; ")
    ));
    Ok(Open {
        qp_roof,
        cfr,
        cases,
        walls,
        note,
        notes,
    })
}

// ---------------------------------------------------------- combinations

/// A combination's name, its factor of each load case and whether it is
/// an ultimate one, and of the accidental situation.
type ComboRow = (String, Vec<f64>, bool, bool);

/// The γ and ψ0 of the snow and the wind on a light hall's frame, where
/// they stand in for those of STN EN 1990 (STN EN 1991-1-3/NA1, NA.2.10):
/// [γS, ψ0S, γW, ψ0W].
type LightHall = [f64; 4];

/// The share of the snow and the wind in the characteristic loads, the
/// largest of the frame's cases: (ΣQS "+" QW)/(ΣG "+" QS "+" QW) of
/// NA.2.10 by the loads' resultants. None without snow and wind.
fn variable_share(out: &SteelFrame) -> Option<f64> {
    let most = |k: Kind| {
        let of = out.cases.iter().filter(|c| c.kind == k);
        of.map(|c| c.total.length()).fold(0.0, f64::max)
    };
    let q = most(Kind::Snow) + most(Kind::Wind);
    let g: f64 = out
        .cases
        .iter()
        .filter(|c| matches!(c.kind, Kind::SelfWeight | Kind::Permanent))
        .map(|c| c.total.length())
        .sum();
    (q > 1e-9).then_some(q / (g + q))
}

/// NA.2.10's rule for the frame, what to say of it and what it waits for.
fn light_hall(
    out: &SteelFrame,
    s: &Settings,
    tables: &[ParamTable],
) -> (Option<LightHall>, Option<String>, Option<String>) {
    let v = |k: &str| value(tables, statics::T_SNOW_LIGHT, k, "value");
    let (Some(share), Some(limit)) = (variable_share(out), v("ratio")) else {
        return match s.light_hall {
            true if v("ratio").is_none() => (
                None,
                None,
                Some(format!("{} – NA.2.10", statics::T_SNOW_LIGHT)),
            ),
            _ => (None, None, None),
        };
    };
    if share <= limit {
        return (None, None, None);
    }
    let what = format!(
        "Podiel snehu a vetra na zaťažení je {} > {}",
        num(share, 2),
        num(limit, 1)
    );
    if !s.light_hall {
        return (
            None,
            Some(format!(
                "{what}: ak je to rám jednopodlažnej haly s ľahkou strechou, zapnite voľbu „Ľahká jednopodlažná hala“ (STN EN 1991-1-3/NA1, NA.2.10)."
            )),
            None,
        );
    }
    let rule = (|| Some([v("gamma_S")?, v("psi0_S")?, v("gamma_W")?, v("psi0_W")?]))();
    match rule {
        Some(r) => (
            Some(r),
            Some(format!(
                "{what}: jednopodlažná hala s ľahkou strechou, γS = {}, ψ0S = {}, γW = {}, ψ0W = {} (STN EN 1991-1-3/NA1, NA.2.10).",
                num(r[0], 1),
                num(r[1], 1),
                num(r[2], 1),
                num(r[3], 1)
            )),
            None,
        ),
        None => (
            None,
            None,
            Some(format!("{} – NA.2.10", statics::T_SNOW_LIGHT)),
        ),
    }
}

/// The combinations of STN EN 1990 (6.10, or 6.10a/b) and the
/// characteristic ones.
fn combos(
    out: &SteelFrame,
    tables: &[ParamTable],
    altitude: f64,
    hall: Option<LightHall>,
    acc: Option<&statics::Accidental>,
) -> (Vec<ComboRow>, Vec<String>) {
    let mut waits = vec![];
    let nc = out.cases.len();
    let c = |k: &str| value(tables, T_COMBINATION, k, "value");
    let expr = tables
        .iter()
        .find(|t| t.id == T_COMBINATION)
        .map(|t| t.cell("expression", "value").trim().to_string())
        .unwrap_or_default();
    let (gs, gi, gq) = (c("gamma_G_sup"), c("gamma_G_inf"), c("gamma_Q"));
    let g_idx: Vec<usize> = (0..nc)
        .filter(|&i| matches!(out.cases[i].kind, Kind::SelfWeight | Kind::Permanent))
        .collect();
    let snows: Vec<usize> = (0..nc)
        .filter(|&i| out.cases[i].kind == Kind::Snow)
        .collect();
    let winds: Vec<usize> = (0..nc)
        .filter(|&i| out.cases[i].kind == Kind::Wind)
        .collect();
    let imposed: Vec<usize> = (0..nc)
        .filter(|&i| out.cases[i].kind == Kind::Imposed)
        .collect();
    let snow_key = statics::snow_psi_key(altitude);
    let psi0 = |k: &str| value(tables, T_PSI, k, "psi0");
    let (p0s, p0w) = (psi0(snow_key), psi0("wind"));
    if !snows.is_empty() && !winds.is_empty() && (p0s.is_none() || p0w.is_none()) {
        waits.push(format!(
            "ψ0 snehu a vetra ({})",
            crate::roofcheck::source(tables, T_PSI)
        ));
    }
    let name = |f: &[f64]| -> String {
        let mut parts = vec![];
        for (i, k) in f.iter().enumerate() {
            if *k != 0.0 {
                parts.push(format!("{:.2}·{}", k, out.cases[i].mark).replace('.', ","));
            }
        }
        parts.join(" + ")
    };
    let g = |k: f64| -> Vec<f64> {
        let mut f = vec![0.0; nc];
        for &i in &g_idx {
            f[i] = k;
        }
        f
    };
    // (lead, its ψ0, the others with their ψ0)
    type Lead = (usize, Option<f64>, Vec<(usize, f64)>);
    let mut leads: Vec<Lead> = vec![];
    for &k in &snows {
        leads.push((k, p0s, vec![]));
        if let Some(p) = p0w {
            for &w in &winds {
                leads.push((k, p0s, vec![(w, p)]));
            }
        }
    }
    for &w in &winds {
        leads.push((w, p0w, vec![]));
        if let Some(p) = p0s {
            for &k in &snows {
                leads.push((w, p0w, vec![(k, p)]));
            }
        }
    }
    // H leads alone, nothing with it (STN EN 1991-1-1, 3.3.2(1))
    for &h in &imposed {
        leads.push((h, psi0("H"), vec![]));
    }
    let mut out_c: Vec<ComboRow> = vec![];
    let mut push = |f: Vec<f64>, uls: bool| {
        if !out_c.iter().any(|o| o.1 == f && o.2 == uls) {
            out_c.push((name(&f), f, uls, false));
        }
    };
    // γ of a variable load, and its ψ0 beside another leading: a light
    // hall's own for the snow and the wind (ultimate only)
    let gamma_of = |i: usize, gq: f64| match (hall, out.cases[i].kind) {
        (Some(h), Kind::Snow) => h[0],
        (Some(h), Kind::Wind) => h[2],
        _ => gq,
    };
    let psi_of = |i: usize, p: f64| match (hall, out.cases[i].kind) {
        (Some(h), Kind::Snow) => h[1],
        (Some(h), Kind::Wind) => h[3],
        _ => p,
    };
    match (gs, gq) {
        (Some(gs), Some(gq)) => {
            push(g(gs), true);
            for (lead, p0, acc) in &leads {
                if expr == "6.10ab" {
                    if let (Some(p0), Some(xi)) = (p0, c("xi")) {
                        let mut a = g(gs);
                        a[*lead] = gamma_of(*lead, gq) * psi_of(*lead, *p0);
                        let mut b = g(xi * gs);
                        b[*lead] = gamma_of(*lead, gq);
                        for (i, p) in acc {
                            a[*i] = gamma_of(*i, gq) * psi_of(*i, *p);
                            b[*i] = gamma_of(*i, gq) * psi_of(*i, *p);
                        }
                        push(a, true);
                        push(b, true);
                    } else {
                        // never less combinations without a word
                        let w = format!(
                            "ξ a ψ0 pre rovnice 6.10a a 6.10b ({}, {})",
                            crate::roofcheck::source(tables, T_COMBINATION),
                            crate::roofcheck::source(tables, T_PSI)
                        );
                        if !waits.contains(&w) {
                            waits.push(w);
                        }
                    }
                } else {
                    let mut f = g(gs);
                    f[*lead] = gamma_of(*lead, gq);
                    for (i, p) in acc {
                        f[*i] = gamma_of(*i, gq) * psi_of(*i, *p);
                    }
                    push(f, true);
                }
                // the permanent load favourable (a lifting wind)
                if let (Some(gi), true) = (gi, acc.is_empty() && !imposed.contains(lead)) {
                    let mut f = g(gi);
                    f[*lead] = gamma_of(*lead, gq);
                    push(f, true);
                }
            }
        }
        _ => waits.push(format!(
            "súčinitele zaťaženia γG, γQ ({})",
            crate::roofcheck::source(tables, T_COMBINATION)
        )),
    }
    if expr.is_empty() && gs.is_some() {
        waits.push("výraz kombinácie 6.10 / 6.10ab (STN EN 1990 + NA)".into());
    }
    // characteristic: G, G + each lead with the others by ψ0
    push(g(1.0), false);
    for (lead, _, acc) in &leads {
        let mut f = g(1.0);
        f[*lead] = 1.0;
        for (i, p) in acc {
            f[*i] = *p;
        }
        push(f, false);
    }
    // exceptional snow (STN EN 1991-1-3, 4.3; STN EN 1990, 6.4.3.3): each
    // arrangement of the snow times Cesl, with the wind by its ψ
    if let Some(a) = acc {
        for &k in &snows {
            let mut with = vec![None];
            if a.w[0] > 0.0 {
                with.extend(winds.iter().map(|w| Some(*w)));
            }
            for w in with {
                let mut f = g(a.gamma_g);
                f[k] = a.cesl;
                if let Some(w) = w {
                    f[w] = a.w[0];
                }
                out_c.push((format!("{} (mimoriadna)", name(&f)), f, true, true));
            }
        }
    }
    (out_c, waits)
}

/// The roof's point load Qk of category H (SK NA tab. 6.10), each a case
/// of its own leading alone like H (never with qk, the snow or the wind:
/// STN EN 1991-1-1, 6.3.4.2(3)P, 3.3.2(1)): down in the middle of each
/// member carrying the roofing and at a free end; only the places worst
/// for some member (its largest |M|) are kept.
fn point_cases(
    out: &SteelFrame,
    tables: &[ParamTable],
    solver: &mut frame3d::Solver,
) -> Vec<LoadCase> {
    if !out.cases.iter().any(|c| c.kind == Kind::Imposed) {
        return vec![];
    }
    let Some(qk) = statics::roof_h_point(tables, out.roof.pitch).filter(|q| *q > 0.0) else {
        return vec![];
    };
    let fe = &out.fe;
    let degree = |n: usize| fe.members.iter().filter(|m| m.a == n || m.b == n).count();
    let held = |n: usize| out.supports.iter().any(|s| s.node == n);
    let down = DVec3::new(0.0, 0.0, -qk);
    let mut places: Vec<(Case, String)> = vec![];
    for b in out.bars.iter().filter(|b| b.carries) {
        let len = b.length();
        // the middle of the member (a quarter or three quarters govern
        // no bending more)
        {
            let x = 0.5 * len;
            let k = b.at.iter().rposition(|a| *a <= x + 1e-9).unwrap_or(0);
            let Some(&mi) = b.elems.get(k) else { continue };
            // on a tenth of its member: where the checks look
            let le = fe.length(&fe.members[mi]).max(1e-9);
            let at = ((x - b.at[k]) / le * 10.0).round().clamp(0.0, 10.0) * le / 10.0;
            let x = b.at[k] + at;
            places.push((
                Case {
                    points: vec![PointLoad {
                        member: mi,
                        at,
                        f: down,
                    }],
                    ..Default::default()
                },
                format!("{} {} m", b.mark, num(x, 2)),
            ));
        }
        // a free end (an overhang's tip)
        let ends = [
            b.elems.first().map(|&e| (fe.members[e].a, 0.0)),
            b.elems.last().map(|&e| (fe.members[e].b, len)),
        ];
        for (n, x) in ends.into_iter().flatten() {
            if degree(n) == 1 && !held(n) {
                places.push((
                    Case {
                        nodes: vec![NodeLoad {
                            node: n,
                            f: down,
                            m: DVec3::ZERO,
                        }],
                        ..Default::default()
                    },
                    format!("{} {} m", b.mark, num(x, 2)),
                ));
            }
        }
    }
    let solved: Vec<(usize, Solution)> = places
        .iter()
        .enumerate()
        .filter_map(|(i, p)| Some((i, solver.solve(&p.0).ok()?)))
        .collect();
    let mut keep = vec![false; places.len()];
    let peak = |sol: &Solution, m: usize| -> f64 {
        let l = fe.length(&fe.members[m]);
        (0..=10)
            .map(|st| {
                let f = sol.forces(m, l * st as f64 / 10.0);
                f.my.abs().max(f.mz.abs())
            })
            .fold(0.0, f64::max)
    };
    for m in 0..fe.members.len() {
        {
            let best = solved
                .iter()
                .map(|(i, sol)| (*i, peak(sol, m)))
                .filter(|x| x.1 > 1e-9)
                .max_by(|a, b| a.1.total_cmp(&b.1));
            if let Some((i, _)) = best {
                keep[i] = true;
            }
        }
    }
    places
        .iter()
        .zip(keep)
        .filter(|x| x.1)
        .enumerate()
        .map(|(k, ((case, at), _))| {
            let case = case.clone();
            LoadCase {
                name: format!(
                    "Úžitkové – bodové Qk = {} kN strechy kategórie H ({at})",
                    num(qk, 2)
                ),
                mark: format!("Qk{}", k + 1),
                kind: Kind::Imposed,
                total: case.total(fe),
                case,
            }
        })
        .collect()
}

// ------------------------------------------------------------------ main

/// The calculation.
pub fn calc(
    model: &Model,
    ss: &statics::Settings,
    s: &Settings,
    tables: &[ParamTable],
) -> SteelFrame {
    // the bases' stiffness hangs on the forces at the feet: solve, set
    // each base's spring from the forces (5.1.2), again until it settles
    let mut out = calc_pass(model, ss, s, tables, None);
    let mut passes = 1;
    while passes < 5 && out.error.is_none() && !out.bases.is_empty() {
        let next = base_springs(&out, tables);
        let same = next.iter().all(|(bi, sp)| {
            out.base_springs
                .iter()
                .find(|(i, _)| i == bi)
                .is_some_and(|(_, old)| {
                    (0..2).all(|k| match (sp[k], old[k]) {
                        (None, None) => true,
                        (Some(a), Some(b)) => {
                            (a - b).abs() <= 0.02 * a.abs().max(b.abs()).max(1e-9)
                        }
                        _ => false,
                    })
                })
        });
        if same {
            break;
        }
        out = calc_pass(model, ss, s, tables, Some(next));
        passes += 1;
    }
    out.base_passes = passes;
    check_bases(&mut out, tables);
    out
}

/// The bases' springs for the next pass (5.1.2(3)/(4)) from the feet's
/// forces of the ULS combinations of this one.
fn base_springs(out: &SteelFrame, tables: &[ParamTable]) -> Vec<(usize, [Option<f64>; 2])> {
    let e = out.e.unwrap_or(0.0);
    out.bases
        .iter()
        .map(|(bi, c)| {
            let b = &out.bars[*bi];
            let feet = base_feet(out, *bi);
            let sp = match crate::basecheck::Norm::of(
                tables,
                &c.plate,
                &b.grade,
                b.section.tf.max(b.section.tw),
                e,
            ) {
                Ok(n) => crate::basecheck::springs(c, &feet, &n),
                Err(_) => [Some(0.0), Some(0.0)],
            };
            (*bi, sp)
        })
        .collect()
}

/// A column's foot forces in its own axes over the ULS combinations.
fn base_feet(out: &SteelFrame, bi: usize) -> Vec<crate::basecheck::Foot> {
    out.combos
        .iter()
        .enumerate()
        .filter(|(_, c)| c.uls)
        .filter_map(|(ci, c)| {
            let f = end_forces(out, bi, 0, c.sol.as_ref()?);
            Some(crate::basecheck::Foot {
                combo: ci,
                n: f.n,
                vy: f.vy,
                vz: f.vz,
                my: f.my,
                mz: f.mz,
            })
        })
        .collect()
}

/// Check every base plate for its column's foot forces.
fn check_bases(out: &mut SteelFrame, tables: &[ParamTable]) {
    let e = out.e.unwrap_or(0.0);
    let names: Vec<String> = out.combos.iter().map(|c| c.name.clone()).collect();
    let mut bases = std::mem::take(&mut out.bases);
    for (bi, c) in bases.iter_mut() {
        let feet = base_feet(out, *bi);
        let b = &out.bars[*bi];
        crate::basecheck::check(c, &feet, tables, &b.section, &b.grade, e, &names);
        let sp = out.base_springs.iter().find(|(i, _)| i == bi).map(|x| x.1);
        let used = match b.ends[0] {
            EndFix::Base => match sp {
                Some([None, None]) => "votknutie (tuhá pätka)".to_string(),
                Some(s) => {
                    let one = |v: Option<f64>| match v {
                        None => "votknutie".to_string(),
                        Some(v) if v <= 0.0 => "kĺb".to_string(),
                        Some(v) => format!("pružina {} kNm/rad", num(v, 0)),
                    };
                    format!("rovina y: {}, rovina z: {}", one(s[0]), one(s[1]))
                }
                None => "kĺb".into(),
            },
            EndFix::Fixed => "votknutie (zvolené vo vlastnostiach stĺpa)".into(),
            _ => "kĺb (zvolené vo vlastnostiach stĺpa)".into(),
        };
        c.info.push(format!("Vo výpočte rámu: {used}."));
        let classes: Vec<crate::basecheck::Class> = c.axes.iter().map(|a| a.class).collect();
        let fixed_ok = classes.iter().all(|k| *k == crate::basecheck::Class::Rigid);
        match b.ends[0] {
            EndFix::Fixed if !fixed_ok => c.notes.push(
                "Vo vlastnostiach je votknutie, ale pätka podľa 5.2.2.5 nie je tuhá: zvoľ uloženie „Podľa pätky“.".into(),
            ),
            EndFix::Pinned if classes.iter().any(|k| *k != crate::basecheck::Class::Pinned) => c.notes.push(
                "Vo vlastnostiach je kĺb, pätka však prenáša moment: rám je počítaný na strane bezpečnosti pre stĺpy, moment v pätke sa nekontroluje – zvoľ „Podľa pätky“.".into(),
            ),
            _ => {}
        }
    }
    out.bases = bases;
}

fn calc_pass(
    model: &Model,
    ss: &statics::Settings,
    s: &Settings,
    tables: &[ParamTable],
    springs: Option<Vec<(usize, [Option<f64>; 2])>>,
) -> SteelFrame {
    let mut out = SteelFrame::default();
    drawn(model, &mut out);
    if out.bars.is_empty() {
        out.notes.push(
            "V modeli nie sú oceľové prvky (Statika › Oceľ: stĺp, nosník, zavetrovacia tyč)."
                .into(),
        );
        return out;
    }
    // one frame, one equation: an existing one when all of it stands now
    let by = statics::Assessment::new(model, tables, ss);
    let existing = by.all_existing(out.bars.iter().map(|b| b.id));
    out.notes.extend(by.note(existing));
    out.equation = statics::equation(by.pick(existing)).into();
    for id in [
        T_STEEL,
        T_COMBINATION,
        T_PSI,
        statics::T_SNOW_ZONES,
        statics::T_SNOW_EXCEPTIONAL,
        statics::T_ACCIDENTAL,
        statics::T_SNOW_SHAPE,
        statics::T_SNOW_EXPOSURE,
        statics::T_WIND_ZONES,
        statics::T_WIND_TERRAIN,
        statics::T_WIND_BASIC,
        statics::T_ROOF_LOADS,
    ]
    .into_iter()
    .chain(wind::TABLES)
    .chain(crate::openwind::TABLES)
    .chain(crate::steelcheck::TABLES)
    .chain(crate::jointcheck::TABLES)
    .chain(if out.bars.iter().any(|b| b.base.is_some()) {
        vec![
            crate::basecheck::T_CLASS,
            statics::T_CONCRETE,
            statics::T_CONCRETE_GAMMA,
        ]
    } else {
        vec![]
    }) {
        if let Some(t) = tables.iter().find(|t| t.id == id) {
            if !t.edition.trim().is_empty() {
                out.sources
                    .push(format!("{} ({}): {}", t.norm, t.id, t.edition.trim()));
            }
        }
    }
    let e = value(tables, T_STEEL, "E", "value");
    let g = value(tables, T_STEEL, "G", "value").or_else(|| {
        let nu = value(tables, T_STEEL, "nu", "value")?;
        Some(e? / (2.0 * (1.0 + nu)))
    });
    out.e = e;
    out.g = g;
    let (Some(e), Some(g)) = (e, g) else {
        out.waits.push(format!(
            "modul pružnosti ocele E a G ({})",
            crate::roofcheck::source(tables, T_STEEL)
        ));
        out.error = Some(
            "Chýba modul pružnosti ocele E, G (Hodnoty noriem statiky › stat_steel_material)."
                .into(),
        );
        return out;
    };
    // the base plates: their T-stubs and class, the first springs
    for bi in 0..out.bars.len() {
        let b = &out.bars[bi];
        let Some(p) = &b.base else { continue };
        let mut c = crate::basecheck::prepare(p, &b.section, &b.grade, b.length(), tables, e);
        c.notes.splice(0..0, b.base_notes.iter().cloned());
        if !c.missing.is_empty() {
            out.waits.push(format!(
                "pätka {} podľa STN EN 1993-1-8 – v tabuľkách chýba: {}",
                b.mark,
                c.missing.join(", ")
            ));
        }
        out.bases.push((bi, c));
    }
    out.base_springs = springs.unwrap_or_else(|| {
        out.bases
            .iter()
            .map(|(bi, c)| {
                let sp = [0, 1].map(|k| match c.axes[k].class {
                    crate::basecheck::Class::Rigid => None,
                    _ => Some(c.axes[k].sj_pure),
                });
                (*bi, sp)
            })
            .collect()
    });
    // MPa → kN/m²
    assemble(model, &mut out, s, e * 1000.0, g * 1000.0);
    let made: Vec<String> = out
        .bars
        .iter()
        .filter(|b| !torsion(&b.section).1)
        .map(|b| b.section.name.clone())
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .collect();
    if !made.is_empty() {
        out.notes.push(format!(
            "It (krútenie) vypočítané z rozmerov prierezu, výrobca ho neuvádza: {}.",
            made.join(", ")
        ));
    }
    if out.supports.is_empty() {
        out.error = Some("Žiadny oceľový stĺp nemá voľnú pätu: konštrukcia nemá podpery.".into());
        return out;
    }
    loads(model, &mut out, ss, s, tables);
    let mut solver = out.fe.solver();
    // the roof's point load Qk on its own (STN EN 1991-1-1, 6.3.4.2(3)P)
    let more = point_cases(&out, tables, &mut solver);
    out.cases.extend(more);
    let altitude = statics::site_altitude(model, ss);
    let (hall, said, wait) = light_hall(&out, s, tables);
    out.notes.extend(said);
    out.waits.extend(wait);
    let acc = match statics::accidental(tables, ss, "H") {
        Ok(a) => a,
        Err(e) => {
            out.notes
                .push(format!("Mimoriadny sneh sa neposudzuje: {e}."));
            None
        }
    };
    if let Some(a) = &acc {
        out.notes
            .push(crate::roofcheck::accidental_note(tables, a, false));
    }
    let (list, waits) = combos(&out, by.pick(existing), altitude, hall, acc.as_ref());
    out.waits.extend(waits);
    // each case alone (characteristic reactions)
    let mut per_case: Vec<Option<Solution>> = vec![];
    for c in &out.cases {
        match solver.solve(&c.case) {
            Ok(sol) => per_case.push(Some(sol)),
            Err(err) => {
                out.error = Some(describe(&out, &err));
                per_case.push(None);
            }
        }
    }
    if out.error.is_some() {
        return out;
    }
    for (name, f, uls, accidental) in list {
        let mut case = Case::default();
        for (i, k) in f.iter().enumerate() {
            case.add_scaled(&out.cases[i].case, *k);
        }
        let sol = match solver.solve(&case) {
            Ok(s) => Some(s),
            Err(err) => {
                out.error = Some(describe(&out, &err));
                None
            }
        };
        out.combos.push(Combo {
            name,
            factors: f,
            uls,
            accidental,
            sol,
            imperf: None,
            imperf_pl: None,
            alpha_cr: None,
        });
    }
    // 7.2.1, 7.3.2: αcr of each ULS combination, the sway imperfection
    let norm = crate::steelcheck::Norm::of(tables);
    if out.error.is_none() {
        if let Ok(n) = &norm {
            out.analysis = Some(global(
                &out.fe,
                &out.bars,
                &out.cases,
                &mut out.combos,
                &mut solver,
                n,
            ));
        }
    }
    drop(solver);
    let unsettled = out
        .combos
        .iter()
        .filter(|c| c.sol.as_ref().is_some_and(|s| s.unsettled))
        .count();
    if unsettled > 0 {
        out.notes.push(format!(
            "V {unsettled} kombináciách sa tyče len na ťah neustálili úplne (tyč na hranici ťah/tlak): použitý posledný stav."
        ));
    }
    if let Some(sol) = out.combos.iter().find_map(|c| c.sol.as_ref()) {
        if !sol.loose.is_empty() {
            out.notes.push(format!(
                "Uzly, ktorých všetky prvky sú pripojené kĺbovo (natočenie nedrží nič, bez vplyvu na sily): {}.",
                sol.loose.iter().map(|l| l.0).collect::<std::collections::BTreeSet<_>>().len()
            ));
        }
    }
    envelopes(&mut out);
    feet(&mut out, &per_case);
    match &norm {
        Ok(n) => {
            out.checks = check_members(&out, s, n, e);
            if let Some(a) = &out.analysis {
                if a.alpha_min.is_some_and(|v| v < n.ksw_min) {
                    out.notes.push(format!(
                        "αcr = {} < {} (STN EN 1993-1-1:2024, 7.2.1(12)B): konštrukcia je veľmi citlivá na naklonenie, potrebná presnejšia analýza 2. rádu (metóda M3/M4) – CreaBIM ju nerobí, posúdenie prvkov neplatí. Doplň stuženie (napr. tiahla v rovine strechy).",
                        num(a.alpha_min.unwrap_or(0.0), 1),
                        num(n.ksw_min, 0)
                    ));
                } else if a.ksw > 1.0 {
                    out.notes.push(format!(
                        "αcr = {} < {} (7.2.1(5)): účinky 2. rádu podľa 7.2.1(12)B – vodorovné zaťaženia (vietor, imperfekcia) zväčšené súčiniteľom ksw = 1/(1 − 1/αcr), najviac {}. Predpoklad: osové sily v priečliach nie sú významné (7.5).",
                        num(a.alpha_min.unwrap_or(0.0), 1),
                        num(n.alpha_sw, 0),
                        num(a.ksw, 2)
                    ));
                }
            }
        }
        Err(miss) => out.waits.push(format!(
            "posúdenie prvkov podľa STN EN 1993-1-1 – v tabuľkách chýba: {}",
            miss.join(", ")
        )),
    }
    joints(&mut out, s, tables);
    out
}

/// The welds at the members' ends and the base plates' friction by STN
/// EN 1993-1-8.
fn joints(out: &mut SteelFrame, s: &Settings, tables: &[ParamTable]) {
    use crate::jointcheck as jc;
    match jc::WeldNorm::of(tables) {
        Ok(n) => out.welds = check_welds(out, s, &n, tables),
        Err(miss) => out.waits.push(format!(
            "posúdenie zvarov podľa STN EN 1993-1-8 – v tabuľkách chýba: {}",
            miss.join(", ")
        )),
    }
    match value(tables, jc::T_BASE, "Cf_d", "value") {
        Some(cf) => {
            for (k, f) in out.feet.iter().enumerate() {
                let mut best: Option<BaseFriction> = None;
                for ff in &f.all {
                    let v = ff.v();
                    let fr = jc::friction(cf, ff.n);
                    let util = if v < 1e-9 {
                        0.0
                    } else if fr <= 0.0 {
                        f64::INFINITY
                    } else {
                        v / fr
                    };
                    if best.is_none_or(|b| util > b.util) {
                        best = Some(BaseFriction {
                            support: k,
                            cf,
                            v,
                            n: ff.n,
                            ff: fr,
                            util,
                            combo: ff.combo,
                        });
                    }
                }
                out.base.extend(best);
            }
        }
        None => out.waits.push(format!(
            "trenie pod pätkou (STN EN 1993-1-8, 6.2.2(6)) – v tabuľkách chýba {}: Cf_d",
            jc::T_BASE
        )),
    }
}

/// The forces at one end of a bar (0 its start `a`, 1 its end `b`) in
/// a solution, in the bar's own axes.
fn end_forces(out: &SteelFrame, bi: usize, end: usize, sol: &Solution) -> Forces {
    let b = &out.bars[bi];
    let Some(&mi) = (if end == 0 {
        b.elems.first()
    } else {
        b.elems.last()
    }) else {
        return Forces::default();
    };
    if !sol.active.get(mi).copied().unwrap_or(true) {
        return Forces::default();
    }
    let m = &out.fe.members[mi];
    let p = if end == 0 { b.a } else { b.b };
    let l = out.fe.length(m);
    let s = if out.fe.nodes[m.a].p.distance(p) <= out.fe.nodes[m.b].p.distance(p) {
        0.0
    } else {
        l
    };
    sol.forces(mi, s)
}

fn half(s: &SectionData) -> f64 {
    s.h.max(s.b) / 2.0
}

/// What a bar's end meets: the other members through the point, the
/// support under it; none: a free end.
fn end_joint(out: &SteelFrame, bi: usize, p: DVec3) -> Option<(String, Vec<usize>)> {
    const TOL: f64 = 0.002;
    let mut names = vec![];
    let mut others = vec![];
    for (k, o) in out.bars.iter().enumerate() {
        if k == bi {
            continue;
        }
        let d = o.b - o.a;
        let l2 = d.length_squared();
        let t = if l2 > 0.0 {
            ((p - o.a).dot(d) / l2).clamp(0.0, 1.0)
        } else {
            0.0
        };
        // through the point, or touching it (a beam on a beam)
        let reach = (half(&out.bars[bi].section) + half(&o.section)).max(0.0) + TOL;
        if (o.a + d * t).distance(p) <= reach {
            names.push(o.mark.clone());
            others.push(k);
        }
    }
    for sp in &out.supports {
        if sp.bar == bi && out.fe.nodes[sp.node].p.distance(p) <= TOL {
            names.push(format!("pätka {}", sp.name));
        }
    }
    (!names.is_empty()).then(|| (names.join(", "), others))
}

fn check_welds(
    out: &SteelFrame,
    s: &Settings,
    n: &crate::jointcheck::WeldNorm,
    tables: &[ParamTable],
) -> Vec<crate::jointcheck::WeldCheck> {
    use crate::jointcheck as jc;
    let mut res = vec![];
    for (bi, b) in out.bars.iter().enumerate() {
        if b.section.shape != Shape::Hollow {
            continue;
        }
        for end in 0..2 {
            let p = if end == 0 { b.a } else { b.b };
            let Some((joint, others)) = end_joint(out, bi, p) else {
                continue;
            };
            // fu and βw of the weaker part joined (4.5.3.2(6), (7))
            let t = crate::steelcheck::thickness(&b.section);
            let Some((fy, mut fu)) = jc::strength(tables, &b.grade, t) else {
                continue;
            };
            let mut grade = b.grade.clone();
            for &k in &others {
                let o = &out.bars[k];
                if let Some((_, fo)) =
                    jc::strength(tables, &o.grade, crate::steelcheck::thickness(&o.section))
                {
                    if fo < fu {
                        fu = fo;
                        grade = o.grade.clone();
                    }
                }
            }
            let Some(bw) = jc::beta_w(tables, &grade) else {
                continue;
            };
            let forces: Vec<(usize, Forces)> = out
                .combos
                .iter()
                .enumerate()
                .filter(|(_, c)| c.uls)
                .filter_map(|(ci, c)| Some((ci, end_forces(out, bi, end, c.sol.as_ref()?))))
                .collect();
            if let Some(mut w) = jc::weld_end(n, &b.section, fy, fu, bw, s.weld_a, &forces) {
                w.bar = bi;
                w.end = end;
                w.joint = joint;
                res.push(w);
            }
        }
    }
    res
}

fn num(v: f64, d: usize) -> String {
    format!("{v:.d$}").replace('.', ",")
}

// ------------------------------------------------------------- diagrams

/// What a diagram along the members shows (George 2026-12-08: the 3D
/// pictures of the sample's Nexis report).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Quantity {
    #[default]
    N,
    Vy,
    Vz,
    /// The torque Mt (Nexis' Mx).
    Mt,
    My,
    Mz,
    Ux,
    Uy,
    Uz,
}

impl Quantity {
    pub const ALL: [Quantity; 9] = [
        Quantity::N,
        Quantity::Vy,
        Quantity::Vz,
        Quantity::Mt,
        Quantity::My,
        Quantity::Mz,
        Quantity::Ux,
        Quantity::Uy,
        Quantity::Uz,
    ];
    pub fn symbol(self) -> &'static str {
        match self {
            Quantity::N => "N",
            Quantity::Vy => "Vy",
            Quantity::Vz => "Vz",
            Quantity::Mt => "Mt",
            Quantity::My => "My",
            Quantity::Mz => "Mz",
            Quantity::Ux => "ux",
            Quantity::Uy => "uy",
            Quantity::Uz => "uz",
        }
    }
    pub fn unit(self) -> &'static str {
        match self {
            Quantity::N | Quantity::Vy | Quantity::Vz => "kN",
            Quantity::Mt | Quantity::My | Quantity::Mz => "kNm",
            _ => "mm",
        }
    }
    /// A displacement (from the serviceability combinations).
    pub fn is_move(self) -> bool {
        matches!(self, Quantity::Ux | Quantity::Uy | Quantity::Uz)
    }
}

/// One finite member's diagram: points along its axis, the value at
/// each and the way it is drawn off the axis (a unit vector).
#[derive(Clone, Debug, PartialEq)]
pub struct MemberDiagram {
    pub member: usize,
    pub pts: Vec<DVec3>,
    pub vals: Vec<f64>,
    pub dir: DVec3,
}

/// A diagram of the whole frame: its members and the largest |value|.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Diagram {
    pub members: Vec<MemberDiagram>,
    pub peak: f64,
}

/// The diagram of `q` in combination `combo`, or (none) the envelope:
/// at each point the value of the largest size over the ultimate
/// combinations (forces) or the serviceability ones (displacements).
pub fn diagram(r: &SteelFrame, q: Quantity, combo: Option<usize>) -> Diagram {
    const STEPS: usize = 10;
    let pick: Vec<&Solution> = match combo {
        Some(c) => r
            .combos
            .get(c)
            .and_then(|c| c.sol.as_ref())
            .into_iter()
            .collect(),
        None => r
            .combos
            .iter()
            .filter(|c| c.uls != q.is_move())
            .filter_map(|c| c.sol.as_ref())
            .collect(),
    };
    let mut out = Diagram::default();
    for (mi, m) in r.fe.members.iter().enumerate() {
        let (a, b) = (r.fe.nodes[m.a].p, r.fe.nodes[m.b].p);
        let l = a.distance(b);
        let ax = r.fe.axes(mi);
        // forces off the axis in the member's own plane of them (a
        // sagging My below, on its pulled side); moves along their own
        // axis, across a member lying along it
        let dir = match q {
            Quantity::Vy | Quantity::Mz => ax[1],
            Quantity::My => -ax[2],
            Quantity::N | Quantity::Vz | Quantity::Mt => ax[2],
            Quantity::Ux | Quantity::Uy | Quantity::Uz => {
                let g = match q {
                    Quantity::Ux => DVec3::X,
                    Quantity::Uy => DVec3::Y,
                    _ => DVec3::Z,
                };
                if ax[0].dot(g).abs() > 0.9 {
                    if ax[2].dot(g).abs() < 0.9 {
                        ax[2]
                    } else {
                        ax[1]
                    }
                } else {
                    (g - ax[0] * ax[0].dot(g)).normalize()
                }
            }
        };
        let mut vals = vec![0.0f64; STEPS + 1];
        let mut any = false;
        for s in &pick {
            if !s.active.get(mi).copied().unwrap_or(true) {
                continue;
            }
            any = true;
            let (da, db) = (s.disp[m.a], s.disp[m.b]);
            for (k, v) in vals.iter_mut().enumerate() {
                let x = k as f64 / STEPS as f64;
                let val = if q.is_move() {
                    let (dv, dw) = s.deflection(&r.fe, mi, x * l);
                    let u = DVec3::new(da[0], da[1], da[2])
                        .lerp(DVec3::new(db[0], db[1], db[2]), x)
                        + ax[1] * dv
                        + ax[2] * dw;
                    1000.0
                        * match q {
                            Quantity::Ux => u.x,
                            Quantity::Uy => u.y,
                            _ => u.z,
                        }
                } else {
                    let f = s.forces(mi, x * l);
                    match q {
                        Quantity::N => f.n,
                        Quantity::Vy => f.vy,
                        Quantity::Vz => f.vz,
                        Quantity::Mt => f.mt,
                        Quantity::My => f.my,
                        _ => f.mz,
                    }
                };
                if val.abs() > v.abs() {
                    *v = val;
                }
            }
        }
        if !any {
            continue;
        }
        out.peak = vals.iter().fold(out.peak, |p, v| p.max(v.abs()));
        out.members.push(MemberDiagram {
            member: mi,
            pts: (0..=STEPS)
                .map(|k| a.lerp(b, k as f64 / STEPS as f64))
                .collect(),
            vals,
            dir,
        });
    }
    out
}

// ------------------------------------------------- STN EN 1993-1-1 check

/// The global analysis by STN EN 1993-1-1:2024, 7.2–7.3.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Analysis {
    /// The least αcr over the ULS combinations and that combination.
    pub alpha_min: Option<f64>,
    pub alpha_combo: usize,
    /// The sway imperfection: the height H, αh, the columns counted m,
    /// αm and φ (the largest used).
    pub h: f64,
    pub alpha_h: f64,
    pub m: usize,
    pub alpha_m: f64,
    pub phi: f64,
    /// φ with φ0 for an elastic check (1/400).
    pub phi_el: f64,
    /// The combinations given the imperfection (7.8 not met).
    pub with_imperf: usize,
    /// αcr ≥ k0 too (7.2.1(4)): method M1, else M2.
    pub ns_ok: bool,
    /// The largest ksw used (7.2.1(12)B), 0 none.
    pub ksw: f64,
}

/// αcr of every ULS combination; the sway imperfection (7.3.2) as
/// equivalent horizontal forces φ·NEd at each column's head and foot
/// (fig. 7.5) where FH,d < 0,15·FV,d (7.8): new combinations, each
/// direction alone.
fn global(
    fe: &frame3d::Frame,
    bars: &[Bar],
    cases: &[LoadCase],
    combos: &mut Vec<Combo>,
    solver: &mut frame3d::Solver,
    n: &crate::steelcheck::Norm,
) -> Analysis {
    // the columns: head element and end, head node, foot node
    let mut cols = vec![];
    let mut h = 0.0f64;
    for b in bars {
        if b.role != Role::SteelColumn || b.elems.is_empty() {
            continue;
        }
        let up = b.b.z >= b.a.z;
        let (eh, ef) = if up {
            (*b.elems.last().unwrap(), b.elems[0])
        } else {
            (b.elems[0], *b.elems.last().unwrap())
        };
        let mh = &fe.members[eh];
        let mf = &fe.members[ef];
        // the head: the element's end nearer the bar's top
        let top = if up { b.b } else { b.a };
        let (head, at_b) = if fe.nodes[mh.b].p.distance(top) <= fe.nodes[mh.a].p.distance(top) {
            (mh.b, true)
        } else {
            (mh.a, false)
        };
        let bottom = if up { b.a } else { b.b };
        let foot = if fe.nodes[mf.a].p.distance(bottom) <= fe.nodes[mf.b].p.distance(bottom) {
            mf.a
        } else {
            mf.b
        };
        h = h.max((b.b.z - b.a.z).abs());
        cols.push((eh, at_b, head, foot));
    }
    let mut a = Analysis {
        h,
        alpha_h: if h > 0.0 {
            (2.0 / h.sqrt()).min(1.0)
        } else {
            1.0
        },
        ..Default::default()
    };
    let base = combos.len();
    for ci in 0..base {
        if !combos[ci].uls {
            continue;
        }
        let Some(sol) = combos[ci].sol.clone() else {
            continue;
        };
        let alpha = solver.alpha_cr(&sol);
        combos[ci].alpha_cr = alpha;
        if let Some(v) = alpha {
            if a.alpha_min.is_none_or(|m| v < m) {
                a.alpha_min = Some(v);
                a.alpha_combo = ci;
            }
        }
        let mut case = Case::default();
        for (i, k) in combos[ci].factors.iter().enumerate() {
            case.add_scaled(&cases[i].case, *k);
        }
        let t = case.total(fe);
        // 7.2.1(12)B: a single-storey frame with 3 ≤ αcr < 10, the
        // horizontal loads (and the imperfection's forces) times ksw
        let ksw = match alpha {
            Some(v) if v < n.alpha_sw && v >= n.ksw_min => 1.0 / (1.0 - 1.0 / v),
            _ => 1.0,
        };
        let sol = if ksw > 1.0 {
            a.ksw = a.ksw.max(ksw);
            for l in case.lines.iter_mut() {
                l.q.x *= ksw;
                l.q.y *= ksw;
            }
            for nl in case.nodes.iter_mut() {
                nl.f.x *= ksw;
                nl.f.y *= ksw;
            }
            if t.x.hypot(t.y) > 1e-9 {
                if let Ok(s2) = solver.solve(&case) {
                    combos[ci].sol = Some(s2);
                    combos[ci].name = format!("{} (ksw {})", combos[ci].name, num(ksw, 2));
                }
            }
            combos[ci].sol.clone().unwrap_or(sol)
        } else {
            sol
        };
        if cols.is_empty() {
            continue;
        }
        let fv = -t.z;
        let fh = t.x.hypot(t.y);
        if fv <= 0.0 || fh >= n.fh_ratio * fv {
            continue;
        }
        // NEd of each column at its head (compression)
        let ns: Vec<f64> = cols
            .iter()
            .map(|&(e, at_b, _, _)| {
                let l = fe.length(&fe.members[e]);
                (-sol.forces(e, if at_b { l } else { 0.0 }).n).max(0.0)
            })
            .collect();
        let mean = ns.iter().sum::<f64>() / ns.len() as f64;
        if mean <= 0.0 {
            continue;
        }
        let m = ns.iter().filter(|v| **v >= 0.5 * mean).count().max(1);
        let am = (0.5 * (1.0 + 1.0 / m as f64)).sqrt();
        let phi = n.phi0_pl * a.alpha_h * am;
        if phi > a.phi {
            a.phi = phi;
            a.phi_el = n.phi0_el * a.alpha_h * am;
            a.m = m;
            a.alpha_m = am;
        }
        // 7.3.2(3): in every relevant horizontal direction, one at a time
        let dirs: [(DVec3, &str); 4] = [
            (DVec3::X, "+x"),
            (-DVec3::X, "−x"),
            (DVec3::Y, "+y"),
            (-DVec3::Y, "−y"),
        ];
        a.with_imperf += 1;
        // 7.3.2(2): φ0 1/200 for the plastic checks, 1/400 the elastic
        let kinds = [(true, n.phi0_pl), (false, n.phi0_el)];
        for (d, dn) in dirs {
            let mut partner = combos.len();
            for (pl, phi0) in kinds {
                if !pl && (phi0 <= 0.0 || (phi0 - n.phi0_pl).abs() < 1e-12) {
                    continue;
                }
                let phi = phi0 * a.alpha_h * am;
                let mut c2 = case.clone();
                for (&(_, _, head, foot), &ned) in cols.iter().zip(&ns) {
                    if ned <= 0.0 {
                        continue;
                    }
                    c2.nodes.push(NodeLoad {
                        node: head,
                        f: d * (ksw * phi * ned),
                        m: DVec3::ZERO,
                    });
                    c2.nodes.push(NodeLoad {
                        node: foot,
                        f: -d * (ksw * phi * ned),
                        m: DVec3::ZERO,
                    });
                }
                let sol2 = solver.solve(&c2).ok();
                if pl {
                    partner = combos.len();
                }
                combos.push(Combo {
                    name: format!(
                        "{} + imperfekcia {dn} (φ0 1/{})",
                        combos[ci].name,
                        (1.0 / phi0).round()
                    ),
                    factors: combos[ci].factors.clone(),
                    uls: true,
                    accidental: combos[ci].accidental,
                    sol: sol2,
                    imperf: Some(dn.into()),
                    imperf_pl: Some((pl, partner)),
                    alpha_cr: alpha,
                });
            }
        }
    }
    a.ns_ok = a.alpha_min.is_none_or(|v| v >= n.k0);
    a
}

/// What the check says of a member.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Verdict {
    /// Passes, and no lighter section of the catalogue would.
    #[default]
    Passes,
    /// Passes; a lighter one would too.
    Lighter,
    /// Fails; a heavier one passes.
    Heavier,
    /// Fails, and no section of the catalogue passes.
    NoneFits,
    /// Not checked (its kind of section).
    NotChecked,
}

impl Verdict {
    pub fn label(self) -> &'static str {
        match self {
            Verdict::Passes => "vyhovuje",
            Verdict::Lighter => "vyhovuje – môže byť menší",
            Verdict::Heavier => "nevyhovuje – musí byť väčší",
            Verdict::NoneFits => "nevyhovuje – žiadny z ponuky",
            Verdict::NotChecked => "neposúdené",
        }
    }
    /// For a narrow table column.
    pub fn short(self) -> &'static str {
        match self {
            Verdict::Passes => "vyhovuje",
            Verdict::Lighter => "môže byť menší",
            Verdict::Heavier => "musí byť väčší",
            Verdict::NoneFits => "nič z ponuky",
            Verdict::NotChecked => "neposúdené",
        }
    }
}

/// One member's check.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BarCheck {
    /// fy, MPa, and the section's worst class.
    pub fy: f64,
    pub class: u8,
    /// The deciding utilisation, its clause and combination.
    pub util: f64,
    pub what: String,
    pub combo: usize,
    /// The section's (8.2), the member's buckling (8.3), the deflection.
    pub section: f64,
    pub member: Option<f64>,
    pub w: Option<f64>,
    /// The buckling lengths used, m.
    pub lcr: Vec<f64>,
    pub curve: String,
    pub verdict: Verdict,
    /// The lightest section of the catalogue that passes, its
    /// utilisation.
    pub proposal: Option<(String, f64)>,
    pub note: String,
}

/// A member's forces at 11 points of each element of each buckling
/// segment, per ULS combination.
type Data = Vec<(usize, Vec<Vec<Forces>>)>;

#[derive(Clone, Debug, Default)]
struct Eval {
    util: f64,
    what: String,
    combo: usize,
    class: u8,
    section: f64,
    member: Option<f64>,
    w: Option<f64>,
    fy: f64,
}

#[allow(clippy::too_many_arguments)]
fn evaluate(
    n: &crate::steelcheck::Norm,
    sec: &SectionData,
    grade: &str,
    e: f64,
    data: &Data,
    lcr: &[f64],
    key: &str,
    w: Option<f64>,
    buckle: bool,
    held: bool,
    combos: &[Combo],
) -> Result<Eval, String> {
    use crate::steelcheck as sc;
    let (fy, _) = n
        .strength(grade, sc::thickness(sec))
        .ok_or_else(|| format!("fy pre {grade} (tab. 5.1)"))?;
    let st = sc::Steel::new(fy, e);
    if sc::shear_buckles(n, sec, &st) {
        return Err("stena náchylná na vydúvanie šmykom (EN 1993-1-5)".into());
    }
    let mut ev = Eval {
        fy,
        class: 1,
        ..Default::default()
    };
    let take = |ev: &mut Eval, u: &sc::Util, ci: usize| {
        if u.u > ev.util || ev.what.is_empty() {
            ev.util = u.u;
            ev.what = u.what.clone();
            ev.combo = ci;
        }
    };
    let class_of = |pts: &[Forces]| {
        pts.iter()
            .map(|f| sc::section(n, sec, &st, f).1)
            .max()
            .unwrap_or(1)
    };
    for (ci, segs) in data {
        for (si, pts) in segs.iter().enumerate() {
            // 7.3.2(2): the 1/200 imperfection for a plastic check, the
            // 1/400 one for an elastic (class 3) check; the class under
            // the 1/200 combination of that direction decides
            if let Some((pl, partner)) = combos.get(*ci).and_then(|c| c.imperf_pl) {
                let elastic = data
                    .iter()
                    .find(|(c, _)| *c == partner)
                    .and_then(|(_, sg)| sg.get(si))
                    .is_some_and(|p| class_of(p) >= 3);
                // no 1/400 set (the same φ0): the 1/200 one serves both
                let has_el = combos
                    .iter()
                    .any(|c| c.imperf_pl.is_some_and(|(p, q)| !p && q == partner));
                if (pl && elastic && has_el) || (!pl && !elastic) {
                    continue;
                }
            }
            let mut cl = 1;
            for f in pts {
                let (u, c) = sc::section(n, sec, &st, f);
                cl = cl.max(c);
                ev.section = ev.section.max(u.u);
                take(&mut ev, &u, *ci);
            }
            ev.class = ev.class.max(cl);
            // an I or H not held sideways: lateral–torsional buckling
            // between the segment's ends (8.3.2.4)
            let lt = (sec.shape == Shape::I && !held).then_some(lcr[si]);
            let mem = if buckle {
                sc::member(n, sec, &st, pts, lcr[si], key, cl, lt)
            } else {
                None
            };
            if let Some(u) = mem {
                ev.member = Some(ev.member.unwrap_or(0.0).max(u.u));
                take(&mut ev, &u, *ci);
            }
        }
    }
    if let Some(w) = w {
        ev.w = Some(w);
        if w > ev.util {
            ev.util = w;
            ev.what = "priehyb (9.2)".into();
        }
    }
    Ok(ev)
}

/// The buckling segments of a bar: its elements split where a column
/// meets a beam (a column itself: its whole length), each segment's
/// length.
fn segments(out: &SteelFrame, bi: usize) -> Vec<(Vec<usize>, f64)> {
    let b = &out.bars[bi];
    let mut segs: Vec<(Vec<usize>, f64)> = vec![];
    let mut cur: Vec<usize> = vec![];
    for (k, &e) in b.elems.iter().enumerate() {
        cur.push(e);
        if k + 1 == b.elems.len() {
            break;
        }
        if b.role == Role::SteelBeam {
            let m = &out.fe.members[e];
            let next = &out.fe.members[b.elems[k + 1]];
            let node = if m.b == next.a || m.b == next.b {
                m.b
            } else {
                m.a
            };
            let col = out.fe.members.iter().enumerate().any(|(mi, mm)| {
                (mm.a == node || mm.b == node)
                    && out.owner[mi] != bi
                    && out.bars[out.owner[mi]].role == Role::SteelColumn
            });
            if col {
                segs.push((std::mem::take(&mut cur), 0.0));
            }
        }
    }
    if !cur.is_empty() {
        segs.push((cur, 0.0));
    }
    for s in segs.iter_mut() {
        s.1 = s.0.iter().map(|&e| out.fe.length(&out.fe.members[e])).sum();
    }
    segs
}

/// Every member's check, and the lightest section of the catalogue
/// passing with the same forces.
fn check_members(
    out: &SteelFrame,
    s: &Settings,
    n: &crate::steelcheck::Norm,
    e: f64,
) -> Vec<Option<BarCheck>> {
    use crate::steelcheck as sc;
    let catalogue = framing::steel_sections();
    let mut res = vec![];
    for (bi, b) in out.bars.iter().enumerate() {
        if b.role == Role::TieRod {
            res.push(Some(tie_check(out, s, bi)));
            continue;
        }
        if !sc::checkable(&b.section) {
            res.push(Some(BarCheck {
                verdict: Verdict::NotChecked,
                note: "prierez sa neposudzuje".into(),
                ..Default::default()
            }));
            continue;
        }
        let segs = segments(out, bi);
        let lcr: Vec<f64> = segs.iter().map(|x| x.1).collect();
        let mut data: Data = vec![];
        for (ci, c) in out.combos.iter().enumerate() {
            if !c.uls {
                continue;
            }
            let Some(sol) = &c.sol else { continue };
            let per: Vec<Vec<Forces>> = segs
                .iter()
                .map(|(els, _)| {
                    let mut pts = vec![];
                    for &mi in els {
                        let l = out.fe.length(&out.fe.members[mi]);
                        let on = sol.active.get(mi).copied().unwrap_or(true);
                        for st in 0..=10 {
                            pts.push(if on {
                                sol.forces(mi, l * st as f64 / 10.0)
                            } else {
                                Forces::default()
                            });
                        }
                    }
                    pts
                })
                .collect();
            data.push((ci, per));
        }
        let key = sc::curve_key(&b.section);
        let curve = n
            .alpha(key, false, 235.0)
            .zip(n.alpha(key, true, 235.0))
            .map(|(y, z)| {
                if y.0 == z.0 {
                    y.0
                } else {
                    format!("{}/{}", y.0, z.0)
                }
            })
            .unwrap_or_default();
        // the deflection over its limit, scaled for another section
        let env = out.env.get(bi);
        let w_of = |sec: &SectionData| -> Option<f64> {
            let lim = s.defl_limit?;
            let env = env?;
            if b.role != Role::SteelBeam || env.span <= 0.0 || lim <= 0.0 {
                return None;
            }
            let k = (b.section.iy / sec.iy).max(b.section.iz / sec.iz);
            Some(env.w * k / (env.span / lim))
        };
        // a rod only pulling drops out when pressed: no buckling
        let buckle = !(b.role == Role::BracingRod && s.tension_only);
        // what the norm in hand doesn't cover (George 2026-12-20: "sprav
        // to s tým čo máme"): a pressed or bent angle, a pressed channel
        // (torsional buckling 8.3.1.4), a bent channel not held (no Mcr),
        // an I's cantilever bent (8.3.2.4 wants forks at both ends)
        let tiny = 1e-6;
        let any = |f: &dyn Fn(&Forces) -> bool| {
            data.iter()
                .any(|(_, segs)| segs.iter().any(|p| p.iter().any(f)))
        };
        let pressed = any(&|f: &Forces| f.n < -tiny);
        let bent = any(&|f: &Forces| f.my.abs() > tiny || f.mz.abs() > tiny);
        let bent_y = any(&|f: &Forces| f.my.abs() > tiny);
        let free_end = {
            let ends = [
                out.fe.members[b.elems[0]].a,
                out.fe.members[*b.elems.last().unwrap_or(&b.elems[0])].b,
            ];
            ends.iter().any(|&nd| {
                !out.fe.nodes[nd].fix.iter().any(|x| *x)
                    && out
                        .fe
                        .members
                        .iter()
                        .enumerate()
                        .filter(|(_, m)| m.a == nd || m.b == nd)
                        .all(|(mi, _)| out.owner[mi] == bi)
            })
        };
        let skip = match b.section.shape {
            Shape::L if pressed && buckle || bent => Some("uholník len na ťah (vzper k osi v)"),
            Shape::U if pressed && buckle => Some("U v tlaku: vzper skrútením 8.3.1.4"),
            Shape::U if bent_y && !s.flange_held => Some("U v ohybe: klopenie (podoprieť pásnicu)"),
            Shape::I if bent_y && free_end && !s.flange_held => {
                Some("konzola I/H: klopenie 8.3.2.4 nie")
            }
            _ => None,
        };
        if let Some(why) = skip {
            res.push(Some(BarCheck {
                verdict: Verdict::NotChecked,
                note: why.into(),
                lcr: lcr.clone(),
                ..Default::default()
            }));
            continue;
        }
        let cur = evaluate(
            n,
            &b.section,
            &b.grade,
            e,
            &data,
            &lcr,
            key,
            w_of(&b.section),
            buckle,
            s.flange_held,
            &out.combos,
        );
        let mut check = match &cur {
            Ok(ev) => BarCheck {
                fy: ev.fy,
                class: ev.class,
                util: ev.util,
                what: ev.what.clone(),
                combo: ev.combo,
                section: ev.section,
                member: ev.member,
                w: ev.w,
                lcr: lcr.clone(),
                curve,
                ..Default::default()
            },
            Err(why) => {
                res.push(Some(BarCheck {
                    verdict: Verdict::NotChecked,
                    note: why.clone(),
                    ..Default::default()
                }));
                continue;
            }
        };
        let mass = |x: &SectionData| x.mass.unwrap_or(x.area * framing::STEEL_DENSITY);
        let mut cands: Vec<&SectionData> = catalogue
            .iter()
            .filter(|x| {
                x.shape == b.section.shape
                    && x.hot_finished == b.section.hot_finished
                    && (x.shape != Shape::Hollow || x.tw * 1000.0 >= s.min_wall - 1e-9)
                    && sc::checkable(x)
            })
            .collect();
        cands.sort_by(|p, q| mass(p).total_cmp(&mass(q)));
        let best = cands.into_iter().find_map(|x| {
            let ev = evaluate(
                n,
                x,
                &b.grade,
                e,
                &data,
                &lcr,
                sc::curve_key(x),
                w_of(x),
                buckle,
                s.flange_held,
                &out.combos,
            )
            .ok()?;
            (ev.util <= 1.0).then(|| (x.name.clone(), ev.util, mass(x)))
        });
        let passes = check.util <= 1.0;
        check.verdict = match (&best, passes) {
            (Some(bst), true) if bst.2 < mass(&b.section) - 1e-9 && bst.0 != b.section.name => {
                Verdict::Lighter
            }
            (_, true) => Verdict::Passes,
            (Some(_), false) => Verdict::Heavier,
            (None, false) => Verdict::NoneFits,
        };
        check.proposal = best
            .filter(|bst| bst.0 != b.section.name)
            .map(|bst| (bst.0, bst.1));
        if check.verdict == Verdict::Passes {
            check.proposal = None;
        }
        res.push(Some(check));
    }
    res
}

/// fy of a tie rod's grade, MPa (ETA-05/0207 Annex B2: Rp0,2).
fn tie_fy(grade: &str) -> f64 {
    match grade.trim().get(..4).unwrap_or("") {
        "S520" => 520.0,
        "S470" => 470.0,
        "S460" => 460.0,
        _ => 355.0,
    }
}

/// A tie rod's check (George 2026-12-19): its greatest pull of the
/// ultimate combinations against the design tension resistance of the
/// whole system Ft,Rd its ETA gives (rod, fork ends, pins, couplers,
/// gusset plates: Annex A.1 and B11, by STN EN 1993-1-1 and 1993-1-8,
/// γM0 1,00, γM2 1,25); no pressing (it only pulls: Annex A.1, the
/// system not bent); its length not under the shortest the system makes.
/// The smallest size of the same grade that takes the pull proposed.
fn tie_check(out: &SteelFrame, s: &Settings, bi: usize) -> BarCheck {
    let b = &out.bars[bi];
    let num = |v: f64, p: usize| format!("{v:.p$}").replace('.', ",");
    let Some(size) = framing::tie_rod(&b.section.name) else {
        return BarCheck {
            verdict: Verdict::NotChecked,
            note: format!("tiahlo „{}“ nie je v ponuke systému", b.section.name),
            ..Default::default()
        };
    };
    let Some(ft) = size.resistance(&b.grade) else {
        return BarCheck {
            verdict: Verdict::NotChecked,
            note: format!(
                "systém nemá tiahlo {} v triede {} (len {})",
                size.name(),
                b.grade,
                size.grades().join(", ")
            ),
            ..Default::default()
        };
    };
    // the greatest pull and push of the ultimate combinations
    let (mut nt, mut nt_combo, mut nc) = (0.0_f64, 0usize, 0.0_f64);
    for (ci, c) in out.combos.iter().enumerate() {
        if !c.uls {
            continue;
        }
        let Some(sol) = &c.sol else { continue };
        for &mi in &b.elems {
            if !sol.active.get(mi).copied().unwrap_or(true) {
                continue;
            }
            let l = out.fe.length(&out.fe.members[mi]);
            for x in [0.0, l] {
                let n = sol.forces(mi, x).n;
                if n > nt {
                    nt = n;
                    nt_combo = ci;
                }
                nc = nc.min(n);
            }
        }
    }
    let util = nt / ft;
    let len = b.length();
    let lmin = size.min_length(b.couplers);
    let pressed = !s.tension_only && nc < -0.01;
    let short = len + 1e-6 < lmin;
    let plate = format!(
        "styčníkový plech S355 hr. ≥ {} mm, šírka okolo čapu ≥ {} mm{}, okraj za stredom čapu ≥ {} mm; čap Ø {} mm",
        num(size.plate_t, 0),
        num(size.q355, 1),
        size.q235
            .map(|q| format!(" (plech S235: ≥ {} mm)", num(q, 1)))
            .unwrap_or_default(),
        num(size.r, 1),
        num(size.pin, 0),
    );
    let mut notes = vec![];
    if pressed {
        notes.push(format!(
            "tlak {} kN: tiahlo prenáša len ťah – počítaj tyče len na ťah alebo použi prút",
            num(-nc, 2)
        ));
    }
    if short {
        notes.push(format!(
            "dĺžka {} m je kratšia ako najmenšia dĺžka systému {} m",
            num(len, 3),
            num(lmin, 3)
        ));
    }
    notes.push(plate);
    // the smallest of the same grade taking the pull
    let best = framing::TIE_RODS
        .iter()
        .filter_map(|t| t.resistance(&b.grade).map(|r| (t, r)))
        .find(|(t, r)| nt <= *r && len + 1e-6 >= t.min_length(b.couplers))
        .map(|(t, r)| (t.name(), nt / r));
    let passes = util <= 1.0 && !pressed && !short;
    let verdict = match (&best, passes) {
        _ if pressed => Verdict::NoneFits,
        (Some(bst), true) if bst.0 != size.name() => Verdict::Lighter,
        (_, true) => Verdict::Passes,
        (Some(_), false) => Verdict::Heavier,
        (None, false) => Verdict::NoneFits,
    };
    BarCheck {
        fy: tie_fy(&b.grade),
        class: 1,
        util,
        what: format!("tiahlo N,Ed ≤ Ft,Rd = {} kN (ETA)", num(ft, 2)),
        combo: nt_combo,
        section: util,
        member: None,
        w: None,
        lcr: vec![],
        curve: String::new(),
        proposal: if matches!(verdict, Verdict::Lighter | Verdict::Heavier) {
            best
        } else {
            None
        },
        verdict,
        note: notes.join("; "),
    }
}

fn describe(out: &SteelFrame, e: &frame3d::Error) -> String {
    match e {
        frame3d::Error::Mechanism { node, dof } => {
            let p = out.fe.nodes.get(*node).map_or(DVec3::ZERO, |n| n.p);
            let what: Vec<String> = out
                .fe
                .members
                .iter()
                .enumerate()
                .filter(|(_, m)| m.a == *node || m.b == *node)
                .map(|(mi, _)| out.bars[out.owner[mi]].mark.clone())
                .collect::<std::collections::BTreeSet<_>>()
                .into_iter()
                .collect();
            let n = |v: f64| format!("{v:.2}").replace('.', ",");
            format!(
                "Konštrukcia je pohyblivá v smere {} v uzle [{}; {}; {}] m ({}): doplň stuženie alebo nastav votknutie konca prvku / päty stĺpa (Vlastnosti › Konce).",
                ["x", "y", "z"][*dof],
                n(p.x),
                n(p.y),
                n(p.z),
                what.join(", ")
            )
        }
        frame3d::Error::NoSettle => {
            "Tyče len na ťah sa neustálili (striedavo vypadávajú): skús ich počítať aj na tlak."
                .into()
        }
    }
}

fn envelopes(out: &mut SteelFrame) {
    let mut env = vec![Envelope::default(); out.bars.len()];
    let mut seen = vec![false; out.bars.len()];
    for (ci, c) in out.combos.iter().enumerate() {
        let Some(sol) = &c.sol else { continue };
        for (bi, b) in out.bars.iter().enumerate() {
            for (k, &mi) in b.elems.iter().enumerate() {
                let l = out.fe.length(&out.fe.members[mi]);
                if c.uls {
                    for st in 0..=10 {
                        let s = l * st as f64 / 10.0;
                        let f = if sol.active.get(mi).copied().unwrap_or(true) {
                            sol.forces(mi, s)
                        } else {
                            Forces::default()
                        };
                        for q in 0..6 {
                            let v = force(&f, q);
                            let at = b.at[k] + s;
                            let e = &mut env[bi];
                            if !seen[bi] || v > e.max[q].v {
                                e.max[q] = Peak { v, combo: ci, at };
                            }
                            if !seen[bi] || v < e.min[q].v {
                                e.min[q] = Peak { v, combo: ci, at };
                            }
                        }
                        seen[bi] = true;
                    }
                } else if !b.role.is_rod() {
                    for st in 1..10 {
                        let s = l * st as f64 / 10.0;
                        let (v, w) = sol.deflection(&out.fe, mi, s);
                        let d = v.hypot(w);
                        if d > env[bi].w {
                            env[bi].w = d;
                            env[bi].span = l;
                            env[bi].w_combo = ci;
                        }
                    }
                }
            }
        }
    }
    out.env = env;
}

fn feet(out: &mut SteelFrame, per_case: &[Option<Solution>]) {
    let mut res = vec![];
    for sp in &out.supports {
        let mut r = FootResult::default();
        for (ci, c) in out.combos.iter().enumerate() {
            if !c.uls {
                continue;
            }
            let Some(sol) = &c.sol else { continue };
            let x = sol.reactions[sp.node];
            // the foot's force on its foundation: the reaction's opposite
            let f = FootForce {
                combo: ci,
                n: x[2],
                vx: -x[0],
                vy: -x[1],
                mx: -x[3],
                my: -x[4],
                mz: -x[5],
            };
            // N tension +: the foot pulls up when the support pulls down
            let f = FootForce { n: -f.n, ..f };
            r.all.push(f);
        }
        r.tension = r.all.iter().copied().max_by(|a, b| a.n.total_cmp(&b.n));
        r.compression = r.all.iter().copied().min_by(|a, b| a.n.total_cmp(&b.n));
        r.shear = r.all.iter().copied().max_by(|a, b| a.v().total_cmp(&b.v()));
        r.per_case = per_case
            .iter()
            .map(|s| s.as_ref().map_or(0.0, |s| s.reactions[sp.node][2]))
            .collect();
        res.push(r);
    }
    out.feet = res;
}

/// The written results: each member's force extremes, each foot's forces
/// on its foundation.
pub fn results(r: &SteelFrame, s: &Settings) -> ResultSet {
    let mut set = ResultSet::new(
        CALC,
        "Oceľová konštrukcia – 3D výpočet",
        "STN EN 1990, STN EN 1991, STN EN 1993-1-1:2024",
    );
    for (bi, b) in r.bars.iter().enumerate() {
        let Some(e) = r.env.get(bi) else { continue };
        let mut v = vec![
            V::num("n_max", "N max (ťah +)", e.max[0].v, Unit::None),
            V::num("n_min", "N min (tlak −)", e.min[0].v, Unit::None),
        ];
        if !b.role.is_rod() {
            let my = if e.max[4].v.abs() >= e.min[4].v.abs() {
                e.max[4].v
            } else {
                e.min[4].v
            };
            let mz = if e.max[5].v.abs() >= e.min[5].v.abs() {
                e.max[5].v
            } else {
                e.min[5].v
            };
            v.push(V::num("my", "My max [kNm]", my, Unit::None));
            v.push(V::num("mz", "Mz max [kNm]", mz, Unit::None));
            v.push(V::num("w", "Priehyb [mm]", e.w * 1000.0, Unit::None));
        }
        if let Some(Some(c)) = r.checks.get(bi) {
            if c.verdict != Verdict::NotChecked {
                v.push(V::num(
                    "util",
                    "Využitie (STN EN 1993-1-1)",
                    c.util,
                    Unit::Ratio,
                ));
                let mut text = c.verdict.label().to_string();
                if let Some((n, _)) = &c.proposal {
                    text.push_str(&format!(": {n}"));
                }
                v.push(V::text("verdict", "Posúdenie", text));
            }
        }
        set.put(b.id, v);
    }
    for (k, sp) in r.supports.iter().enumerate() {
        let Some(f) = r.feet.get(k) else { continue };
        let mut v = vec![V::text("support", "Podpera", sp.name.clone())];
        if let Some(t) = f.tension {
            v.push(V::num(
                "n_tension",
                "Ťah do základu N [kN]",
                t.n,
                Unit::None,
            ));
        }
        if let Some(c) = f.compression {
            v.push(V::num(
                "n_compression",
                "Tlak na základ N [kN]",
                -c.n,
                Unit::None,
            ));
        }
        if let Some(h) = f.shear {
            v.push(V::num("v", "Šmyk V [kN]", h.v(), Unit::None));
        }
        set.put(r.bars[sp.bar].id, v);
    }
    set.with_settings(s)
}

/// A steel shelter to build: two rows of posts (front low, back high) at
/// the bays' lines, rafters over each pair of posts from front to back,
/// a perimeter ring, crossed rods and a mono-pitch roof over it all.
#[derive(Clone, Debug, PartialEq)]
pub struct Shelter {
    pub bays: usize,
    /// The bays' width along the rows, m.
    pub spacing: f64,
    /// Front row to back row (the rafters' span in plan), m.
    pub depth: f64,
    /// The rafters' axis over the back and the front row, m.
    pub h_back: f64,
    pub h_front: f64,
    /// A level ring of perimeter beams at this height round all four
    /// sides; none: beams along both rows at the posts' heads.
    pub ring: Option<f64>,
    /// Posts between the rows in each gable (x = 0, x = length): their
    /// distance from the front row, m.
    pub gable_posts: [Vec<f64>; 2],
    /// Bays of the front and the back row (by index) with crossed rods.
    pub row_rods: [Vec<usize>; 2],
    /// Stretches of each gable with crossed rods, from the front, m.
    pub gable_rods: [Vec<(f64, f64)>; 2],
    /// The roof past the front and back rows (along the slope) and past
    /// the gables, in plan, m.
    pub overhang: [f64; 2],
    pub overhang_gable: f64,
    /// Roof over the rafters' axis at the eave line: half the rafter and
    /// what lies between it and the roof's underside, m.
    pub roof_above_axis: f64,
}

/// A shelter like the sample's (container shelter, Kostolanský
/// 10/2023: posts K80/60/3, rafters K120/60/3 at the gables and between,
/// perimeter beams K80/60/3, crossed rods R10): `bays` × `spacing` long,
/// `depth` deep, the posts `h_back` and `h_front` high, a mono-pitch roof
/// over it. Not the sample's own dimensions: see [`bosaniho_shelter`].
pub fn sample_shelter(bays: usize, spacing: f64, depth: f64, h_back: f64, h_front: f64) -> Model {
    shelter(&Shelter {
        bays,
        spacing,
        depth,
        h_back,
        h_front,
        ring: None,
        gable_posts: [vec![], vec![]],
        row_rods: [vec![0], vec![0, bays - 1]],
        gable_rods: [vec![(0.0, depth)], vec![(0.0, depth)]],
        overhang: [0.0, 0.0],
        overhang_gable: 0.0,
        roof_above_axis: 0.09,
    })
}

/// The container shelter of the sample calculation (Kostolanský
/// 10/2023) as drawn by George: Kontajnerové stojisko, Bošániho ulica
/// 7-13, Bratislava, PD 11/2023, drawings A-3 (ground plan), A-4 (roof
/// plan), A-5 (sections). Posts every 1 375 mm along the two long walls
/// (5 500 mm), rafters spanning 4 160 mm between them at 6°, two more
/// posts in each end wall (1 385 / 2 775 and 1 195 / 2 775 mm from the
/// high wall), the ring at +2,190, rods (item 5) in the long walls'
/// bay at the A-3 top and in the end walls' bay by the low wall, roof
/// 4 960 × 5 700 mm (400 mm past both long walls, 100 mm past the end
/// walls). The rafters' axis: roof top +2,874 at the high edge less the
/// fall over 400 mm and the 146 mm of roof over the rafter's top (A-5,
/// B-B), less half the rafter. Here the rows run along x (the long
/// walls), the front row is the low wall.
pub fn bosaniho_shelter() -> Model {
    let tan = 6f64.to_radians().tan();
    let depth = 4.16;
    // the rafter's top under the roof's top: 146 mm (A-5, B-B)
    let above = 0.146 + 0.06;
    let h_back = 2.874 - 0.4 * tan - above;
    let h_front = h_back - depth * tan;
    // from the high wall (A-3) to from the low one
    let from_front = |d: f64| depth - d;
    shelter(&Shelter {
        bays: 4,
        spacing: 1.375,
        depth,
        h_back,
        h_front,
        ring: Some(2.19),
        // A-3: the bottom wall's posts at 1 385 and 2 775 from the high
        // wall, the top wall's at 1 195 and 2 775
        gable_posts: [
            vec![from_front(2.775), from_front(1.385)],
            vec![from_front(2.775), from_front(1.195)],
        ],
        // item 5 (A-3, A-5): the long walls' last bay, the end walls'
        // bay by the low wall (2 775 – 4 160 from the high one)
        row_rods: [vec![3], vec![3]],
        gable_rods: [
            vec![(0.0, from_front(2.775))],
            vec![(0.0, from_front(2.775))],
        ],
        overhang: [0.4, 0.4],
        overhang_gable: 0.1,
        roof_above_axis: above,
    })
}

/// The shelter `s` as a model.
pub fn shelter(s: &Shelter) -> Model {
    use creabim_core::framing::Framing;
    use creabim_core::members::{Profile, RoofShape};
    use creabim_core::{Beam, Column, Element, Level, Transaction};
    let lv = Element::new(
        "Stojisko",
        ElementKind::Level(Level {
            elevation: 0.0,
            height: 10.0,
        }),
    );
    let l = lv.id;
    let mut m = Model::from_elements([lv]).expect("a level");
    let (bays, spacing, depth) = (s.bays, s.spacing, s.depth);
    let len = bays as f64 * spacing;
    let beam = |name: &str, role: Role, sec: &str, a: DVec3, b: DVec3| -> Element {
        let mut f = Framing::new(role);
        f.section = sec.into();
        let h = framing::section(sec).map_or(0.1, |s| s.h);
        let mut bm = Beam::new(l, a.truncate(), b.truncate());
        bm.top_offset = 10.0 - (a.z + h / 2.0);
        bm.rise = [0.0, b.z - a.z];
        let mut e = Element::new(name, ElementKind::Beam(bm));
        framing::apply(&mut e, f);
        e
    };
    let post = |name: &str, x: f64, y: f64, h: f64| -> Element {
        let mut f = Framing::new(Role::SteelColumn);
        f.section = "RHS 80×60×3".into();
        let mut c = Column::new(
            l,
            DVec2::new(x, y),
            Profile::Rectangle {
                width: 0.06,
                depth: 0.08,
            },
        );
        c.height = Some(h);
        let mut e = Element::new(name, ElementKind::Column(c));
        framing::apply(&mut e, f);
        e
    };
    let mut tx = Transaction::new("Vzorové stojisko");
    // the posts: back row (y = depth) high, front row (y = 0) low; their
    // heads at the rafters' axes
    let (zb, zf) = (s.h_back, s.h_front);
    let z_at = |y: f64| zf + (zb - zf) * y / depth;
    for i in 0..=bays {
        let x = i as f64 * spacing;
        tx = tx.insert(post("Stĺp zadný", x, depth, zb));
        tx = tx.insert(post("Stĺp predný", x, 0.0, zf));
    }
    for (k, ys) in s.gable_posts.iter().enumerate() {
        let x = if k == 0 { 0.0 } else { len };
        for &y in ys {
            tx = tx.insert(post("Stĺp v štíte", x, y, z_at(y)));
        }
    }
    // the perimeter beams: a level ring, or along both rows at the heads
    match s.ring {
        Some(z) => {
            let c = [
                DVec3::new(0.0, 0.0, z),
                DVec3::new(len, 0.0, z),
                DVec3::new(len, depth, z),
                DVec3::new(0.0, depth, z),
            ];
            for i in 0..4 {
                tx = tx.insert(beam(
                    "Obvodový nosník",
                    Role::SteelBeam,
                    "RHS 80×60×3",
                    c[i],
                    c[(i + 1) % 4],
                ));
            }
        }
        None => {
            for (name, y, z) in [("Väznica zadná", depth, zb), ("Väznica predná", 0.0, zf)] {
                tx = tx.insert(beam(
                    name,
                    Role::SteelBeam,
                    "RHS 80×60×3",
                    DVec3::new(0.0, y, z),
                    DVec3::new(len, y, z),
                ));
            }
        }
    }
    // rafters from front to back over each pair of posts
    for i in 0..=bays {
        let x = i as f64 * spacing;
        tx = tx.insert(beam(
            "Nosník strechy",
            Role::SteelBeam,
            "RHS 120×60×3",
            DVec3::new(x, 0.0, zf),
            DVec3::new(x, depth, zb),
        ));
    }
    let rod = |a: DVec3, b: DVec3| {
        let mut f = Framing::new(Role::BracingRod);
        f.section = "Ø 10".into();
        f.turnbuckle = false;
        let mut bm = Beam::new(l, a.truncate(), b.truncate());
        bm.top_offset = 10.0 - (a.z + 0.005);
        bm.rise = [0.0, b.z - a.z];
        let mut e = Element::new("Tyč", ElementKind::Beam(bm));
        framing::apply(&mut e, f);
        e
    };
    // the rods reach the ring, else the heads
    let top = |y: f64| s.ring.unwrap_or_else(|| z_at(y));
    for (k, bays_with) in s.row_rods.iter().enumerate() {
        let y = if k == 0 { 0.0 } else { depth };
        for &b in bays_with {
            let (x0, x1) = (b as f64 * spacing, (b + 1) as f64 * spacing);
            tx = tx.insert(rod(DVec3::new(x0, y, 0.0), DVec3::new(x1, y, top(y))));
            tx = tx.insert(rod(DVec3::new(x1, y, 0.0), DVec3::new(x0, y, top(y))));
        }
    }
    for (k, spans) in s.gable_rods.iter().enumerate() {
        let x = if k == 0 { 0.0 } else { len };
        for &(y0, y1) in spans {
            tx = tx.insert(rod(DVec3::new(x, y0, 0.0), DVec3::new(x, y1, top(y1))));
            tx = tx.insert(rod(DVec3::new(x, y1, 0.0), DVec3::new(x, y0, top(y0))));
        }
    }
    // the roof: mono-pitch, rising to the back, over the overhangs
    let tan = (zb - zf) / depth;
    let pitch = tan.atan().to_degrees();
    let (of, ob, og) = (s.overhang[0], s.overhang[1], s.overhang_gable);
    let mut r = Roof::new(
        l,
        vec![
            DVec2::new(-og, -of),
            DVec2::new(len + og, -of),
            DVec2::new(len + og, depth + ob),
            DVec2::new(-og, depth + ob),
        ],
        RoofShape::Shed,
    );
    r.edge = 0;
    r.pitch = pitch;
    r.overhang = 0.0;
    r.thickness = 0.04;
    r.base_offset = zf + s.roof_above_axis - of * tan;
    tx = tx.insert(Element::new("Strecha", ElementKind::Roof(r)));
    tx.apply(&mut m).expect("the shelter");
    m
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tables() -> Vec<ParamTable> {
        // made-up values (not the norms'): the method only
        let text = "#table stat_steel_material\n#columns key\tvalue\ttext\nE\t210000\t\nG\t81000\t\n\
#table stat_combination\n#columns key\tvalue\ttext\ngamma_G_sup\t1,35\t\ngamma_G_inf\t1,0\t\ngamma_Q\t1,5\t\nexpression\t6.10\t\n";
        creabim_core::fireparams::parse(text)
    }

    /// The shelter's posts on base plates with anchors (made-up values in
    /// the norms' places): each base gets its class and a spring, the
    /// frame is solved again with the springs until they settle, and the
    /// posts' feet then carry moments a hinge would not.
    #[test]
    fn posts_on_base_plates_are_springs() {
        use creabim_core::baseplate::BasePlate;
        // no bracing rods: on hinged feet a mechanism
        let m = shelter(&Shelter {
            bays: 3,
            spacing: 1.5,
            depth: 4.0,
            h_back: 2.6,
            h_front: 2.2,
            ring: None,
            gable_posts: [vec![], vec![]],
            row_rods: [vec![], vec![]],
            gable_rods: [vec![], vec![]],
            overhang: [0.0, 0.0],
            overhang_gable: 0.0,
            roof_above_axis: 0.09,
        });
        let on_plates = |plate: BasePlate| {
            let els: Vec<creabim_core::Element> = m
                .iter()
                .cloned()
                .map(|mut e| {
                    if let ElementKind::Column(c) = &mut e.kind {
                        if let Some(f) = c.framing.as_mut() {
                            f.ends[0] = EndFix::Base;
                            f.base = Some(plate.clone());
                        }
                    }
                    e
                })
                .collect();
            Model::from_elements(els).unwrap()
        };
        let s = Settings {
            roof_g: Some(0.20),
            snow: Some(0.6),
            wind: false,
            ..Default::default()
        };
        let mut t = tables();
        t.extend(crate::basecheck::tests::tables());
        t.extend(creabim_core::fireparams::parse(
            "#table stat_psi\n#columns key\tpsi0\tpsi1\tpsi2\ttext\nsnow_up_to_1000\t0,5\t0,2\t0\t\n",
        ));
        let ss = statics::Settings::default();
        let hinged = calc(&m, &ss, &s, &t);
        assert!(hinged.error.is_some());
        // RHS 80×60: bolts past the 80 mm walls in y; across, the plate
        // 200 mm wide puts them past the 60 mm walls too
        let plate = BasePlate {
            b: 200.0,
            e: 40.0,
            ..BasePlate::for_section(80.0, 60.0)
        };
        let r = calc(&on_plates(plate.clone()), &ss, &s, &t);
        assert!(r.error.is_none(), "{:?}", r.error);
        let posts = r
            .bars
            .iter()
            .filter(|b| b.role == Role::SteelColumn)
            .count();
        assert_eq!(r.bases.len(), posts);
        assert!(
            r.waits.iter().all(|w| !w.contains("pätka")),
            "{:?}",
            r.waits
        );
        for (_, c) in &r.bases {
            assert!(c.axes.iter().all(|a| a.side.is_some()), "{:?}", c.axes);
            assert!(!c.lines.is_empty());
        }
        // a thin plate: semi-rigid, a spring in the frame
        let thin = BasePlate {
            t: 6.0,
            ..plate.clone()
        };
        let r2 = calc(&on_plates(thin), &ss, &s, &t);
        assert!(r2.error.is_none(), "{:?}", r2.error);
        assert!(r2
            .bases
            .iter()
            .all(|(_, c)| c.axes[0].class == crate::basecheck::Class::SemiRigid));
        assert!(r2
            .base_springs
            .iter()
            .all(|(_, sp)| sp[0].is_some_and(|v| v > 0.0)));
        // softer feet: the roof's tops sway more under the same loads
        assert!(r2.base_passes >= 1);
        // the same plates drawn as slabs of steel (George 2026-12-22): the
        // same check, saying whence the plate is
        let steel = creabim_core::Element::new(
            "Oceľ S235",
            ElementKind::Material(creabim_core::Material {
                category: "steel".into(),
                ..Default::default()
            }),
        );
        let mut els: Vec<creabim_core::Element> = m.iter().cloned().collect();
        let mut slabs = vec![];
        for e in els.iter_mut() {
            let ElementKind::Column(c) = &mut e.kind else {
                continue;
            };
            if let Some(f) = c.framing.as_mut() {
                f.ends[0] = EndFix::Base;
            }
            let v = DVec2::from_angle(c.rotation.to_radians());
            let (b, l) = (v * plate.b / 2000.0, v.perp() * plate.l / 2000.0);
            let p = c.position;
            let mut s = creabim_core::Slab::new(
                c.level,
                vec![p - b - l, p + b - l, p + b + l, p - b + l],
                plate.t / 1000.0,
            );
            s.top_offset = c.base_offset;
            s.material = Some(steel.id);
            slabs.push(creabim_core::Element::new("Plech", ElementKind::Slab(s)));
        }
        els.push(steel);
        els.extend(slabs);
        let d = calc(&Model::from_elements(els).unwrap(), &ss, &s, &t);
        assert!(d.error.is_none(), "{:?}", d.error);
        assert_eq!(d.bases.len(), r.bases.len());
        for (a, b) in d.bases.iter().zip(&r.bases) {
            assert_eq!((&a.1.lines, a.1.util), (&b.1.lines, b.1.util));
            assert!(a.1.notes[0].contains("z nakresleného plechu „Plech“"));
        }
    }

    /// The roof's imposed load of category H (made-up qk, not the
    /// norm's): its own case per m² of the slope, leading alone, never
    /// with the snow (STN EN 1991-1-1, 3.3.2(1)).
    #[test]
    fn the_roofs_imposed_load_is_a_case_never_with_the_snow() {
        let m = sample_shelter(4, 1.5, 4.0, 2.6, 2.2);
        let s = Settings {
            roof_g: Some(0.20),
            snow: Some(0.3),
            wind: false,
            ..Default::default()
        };
        let mut t = tables();
        t.extend(creabim_core::fireparams::parse(
            "#table stat_imposed\n#columns key\tqk\tQk\tpsi\ttext\nH_flat\t0,6\t1\tH\t\nH_steep\t0,2\t1\tH\t\n\
#table stat_psi\n#columns key\tpsi0\tpsi1\tpsi2\ttext\nH\t0\t0\t0\t\nsnow_up_to_1000\t0,5\t0,2\t0\t\nwind\t0,6\t0,2\t0\t\n",
        ));
        let r = calc(&m, &statics::Settings::default(), &s, &t);
        assert!(r.error.is_none(), "{:?}", r.error);
        let h = r
            .cases
            .iter()
            .position(|c| c.kind == Kind::Imposed)
            .expect("H");
        let sn = r.cases.iter().position(|c| c.kind == Kind::Snow).unwrap();
        // 6 × 4 m of plan at under 20°: 0,6 per m² of plan (STN EN
        // 1991-1-1, 6.3.4.2(1))
        assert!(r.roof.pitch < 20.0);
        assert!(
            (r.cases[h].total.z + 0.6 * 24.0).abs() < 0.05,
            "{:?}",
            r.cases[h].total
        );
        assert!(r.combos.iter().any(|c| c.uls && c.factors[h] == 1.5));
        assert!(r
            .combos
            .iter()
            .all(|c| c.factors[h] == 0.0 || c.factors[sn] == 0.0));
        // the point load Qk 1 kN, each place a case leading alone
        let qk: Vec<usize> = (0..r.cases.len())
            .filter(|&i| r.cases[i].mark.starts_with("Qk"))
            .collect();
        assert!(!qk.is_empty());
        for &i in &qk {
            assert!((r.cases[i].total.z + 1.0).abs() < 1e-9);
            for c in r.combos.iter().filter(|c| c.factors[i] != 0.0) {
                let others = (0..r.cases.len())
                    .filter(|&j| j != i && c.factors[j] != 0.0)
                    .all(|j| matches!(r.cases[j].kind, Kind::SelfWeight | Kind::Permanent));
                assert!(others, "{}", c.name);
            }
        }
    }

    #[test]
    fn the_sample_shelter_stands_and_carries_its_roof() {
        let m = sample_shelter(4, 1.5, 4.0, 2.6, 2.2);
        let s = Settings {
            roof_g: Some(0.20),
            snow: Some(1.0),
            wind: false,
            ..Default::default()
        };
        let r = calc(&m, &statics::Settings::default(), &s, &tables());
        assert!(r.error.is_none(), "{:?} {:?}", r.error, r.notes);
        assert_eq!(r.supports.len(), 10);
        // the roof's plan 6 × 4 m: the permanent and the snow add up
        let g2 = r.cases.iter().find(|c| c.mark == "G2").unwrap();
        let sn = r.cases.iter().find(|c| c.mark == "S").unwrap();
        let cos = r.roof.pitch.to_radians().cos();
        assert!(
            (g2.total.z + 0.2 * 24.0 / cos).abs() < 0.05,
            "{:?}",
            g2.total
        );
        assert!((sn.total.z + 24.0).abs() < 0.05, "{:?}", sn.total);
        // the supports take it all (characteristic, snow alone)
        let rz: f64 = r.feet.iter().map(|f| f.per_case[2]).sum();
        assert!((rz - 24.0).abs() < 1e-6, "{rz}");
        // the rafters carry, not the perimeter beams
        assert_eq!(r.bars.iter().filter(|b| b.carries).count(), 5);
        // a middle rafter under 1,35·G + 1,5·S: about q·L²/8 on its
        // span (simply supported on the posts' heads)
        let raf = r
            .bars
            .iter()
            .position(|b| b.carries && b.a.x > 2.9 && b.a.x < 3.1)
            .unwrap();
        let span = 4.0f64.hypot(0.4);
        let q = (1.35 * 0.2 * 1.5 / cos + 1.5 * 1.0 * 1.5) * (4.0 / span);
        let want = q * span * span / 8.0;
        let my = r.env[raf].max[4].v;
        assert!((my - want).abs() / want < 0.15, "{my} {want}");
    }

    /// George's shelter (Bošániho, PD 11/2023) with the structural
    /// engineer's loads (Kostolanský 10/2023, Nexis): 0,3 kN/m permanent
    /// and 1,4 kN/m snow on the rafters at 1,375 m, combined without
    /// wind (1,35·G + 1,5·S). Nexis: a middle rafter My 5,66 kNm, about
    /// 17 mm down.
    #[test]
    fn the_open_shelter_takes_the_canopy_and_wall_wind() {
        // made-up coefficients and wind (not the norms'): the method only
        let mut t = tables();
        t.extend(creabim_core::fireparams::parse(
            "#table wind_zones\n#columns zone\tqb\tnote\n2\t0,5\t\n\
#table stat_wind_terrain\n#columns key\tz0\tzmin\ttext\nIII\t0,3\t5\t\n\
#table stat_wind_basic\n#columns key\tvalue\ttext\nz0_II\t0,05\t\nco\t1\t\nkl\t1\t\ncdir\t1\t\ncseason\t1\t\n\
#table stat_wind_canopy_mono\n#columns key\talpha\tcf_max\tcf_min0\tcf_min1\ttext\na0\t0\t0,5\t-1\t-2\t\na10\t10\t0,5\t-1\t-2\t\n\
#table stat_wind_lattice_flat\n#columns key\tphi\tcf0\ttext\np0\t0\t2\t\np1\t1\t2\t\n\
#table stat_wind_lattice_round\n#columns key\tphi\tcf0\ttext\np0\t0\t1\t\np1\t1\t1\t\n\
#table stat_wind_friction\n#columns key\tvalue\ttext\nvery_rough\t0,04\t\n",
        ));
        let ss = statics::Settings {
            wind_zone: "2".into(),
            terrain: "III".into(),
            ..Default::default()
        };
        let s = Settings {
            roof_g: Some(0.2),
            snow: Some(0.5),
            mesh: Some((30.0, 3.0)),
            ..Default::default()
        };
        let r = calc(&bosaniho_shelter(), &ss, &s, &t);
        assert!(r.error.is_none(), "{:?}", r.error);
        let winds: Vec<&LoadCase> = r.cases.iter().filter(|c| c.kind == Kind::Wind).collect();
        // two directions across the eaves × (down, up) + two along them
        assert_eq!(winds.len(), 6, "{:?}", r.waits);
        // the lifting case: up by about cf·qp·roof area, the walls push it
        let up = winds.iter().map(|c| c.total.z).fold(f64::MIN, f64::max);
        let qp = r.roof.qp.unwrap();
        assert!((up - 2.0 * qp * r.roof.area).abs() / up < 0.1, "{up} {qp}");
        // along the eaves only the walls (+ no friction on so short a roof)
        assert!(winds
            .iter()
            .any(|c| c.total.z.abs() < 1e-9 && c.total.x.abs() > 1.0));
        // anchors pulled
        assert!(r
            .feet
            .iter()
            .any(|f| f.tension.as_ref().is_some_and(|t| t.n > 1.0)));
    }

    #[test]
    fn the_bosaniho_shelter_matches_the_engineers_rafter() {
        let m = bosaniho_shelter();
        let s = Settings {
            roof_g: Some(0.3 / 1.375),
            snow: Some(1.4 / 1.375),
            wind: false,
            ..Default::default()
        };
        let r = calc(&m, &statics::Settings::default(), &s, &tables());
        assert!(r.error.is_none(), "{:?}", r.error);
        assert_eq!(r.supports.len(), 14);
        // the rafters carry, not the ring under the end ones
        assert_eq!(r.bars.iter().filter(|b| b.carries).count(), 5);
        let raf = r
            .bars
            .iter()
            .position(|b| b.carries && b.a.x > 2.7 && b.a.x < 2.8)
            .unwrap();
        let my = r.env[raf].max[4].v;
        assert!((my - 5.66).abs() / 5.66 < 0.03, "{my}");
        // the 3D diagram's envelope reaches the same moment, sagging
        // drawn below the rafter
        let dg = diagram(&r, Quantity::My, None);
        assert!(
            (dg.peak - my).abs() < 1e-6 * my.max(1.0),
            "{} {my}",
            dg.peak
        );
        let md = dg
            .members
            .iter()
            .filter(|d| r.owner[d.member] == raf)
            .max_by(|a, b| a.vals[5].abs().total_cmp(&b.vals[5].abs()))
            .unwrap();
        assert!(md.dir.z < 0.0, "{:?}", md.dir);
        // the rafter's deflection, the serviceability envelope (mm)
        let uz = diagram(&r, Quantity::Uz, None);
        assert!((uz.peak - 17.6).abs() < 1.0, "{}", uz.peak);
    }

    #[test]
    fn the_members_are_checked_and_a_section_proposed() {
        let m = bosaniho_shelter();
        let s = Settings {
            roof_g: Some(0.3 / 1.375),
            snow: Some(1.4 / 1.375),
            wind: false,
            ..Default::default()
        };
        let mut t = tables();
        t.extend(crate::steelcheck::test_tables());
        let r = calc(&m, &statics::Settings::default(), &s, &t);
        assert!(r.error.is_none(), "{:?}", r.error);
        let a = r.analysis.as_ref().unwrap();
        assert!(a.alpha_min.unwrap() > 1.0, "{a:?}");
        // gravity alone: the sway imperfection in four directions
        assert!(r.combos.iter().filter(|c| c.imperf.is_some()).count() >= 4);
        // 7.3.2(2), (3): ±x, ±y, each with φ0 1/200 and 1/400 (here the
        // test tables' 0,004 and 0,002), the 1/400 one tied to its pair
        let im: Vec<&Combo> = r.combos.iter().filter(|c| c.imperf.is_some()).collect();
        assert_eq!(im.len() % 8, 0, "{}", im.len());
        for d in ["+x", "−x", "+y", "−y"] {
            assert!(im.iter().any(|c| c.imperf.as_deref() == Some(d)));
        }
        for c in &im {
            let (pl, partner) = c.imperf_pl.unwrap();
            let p = &r.combos[partner];
            assert_eq!(p.imperf_pl.map(|x| x.0), Some(true));
            assert_eq!(p.imperf, c.imperf);
            assert_eq!(c.name.contains("1/250"), pl, "{}", c.name);
        }
        assert!((a.phi_el * 2.0 - a.phi).abs() < 1e-12, "{a:?}");
        // class 1 members take the 1/200 combinations only
        for ch in r.checks.iter().flatten() {
            if ch.class <= 2 && ch.verdict != Verdict::NotChecked {
                assert!(r.combos[ch.combo].imperf_pl.is_none_or(|x| x.0), "{ch:?}");
            }
        }
        let raf = r
            .bars
            .iter()
            .position(|b| b.carries && b.a.x > 2.7 && b.a.x < 2.8)
            .unwrap();
        let c = r.checks[raf].as_ref().unwrap();
        assert!(c.util > 0.1 && c.util < 2.0, "{c:?}");
        assert_ne!(c.verdict, Verdict::NotChecked);
        // a proposal passes with what it is given
        if let Some((_, u)) = &c.proposal {
            assert!(*u <= 1.0);
        }
        // without the steel tables: none, and it says what is missing
        let r = calc(&m, &statics::Settings::default(), &s, &tables());
        assert!(r.checks.is_empty());
        assert!(
            r.waits.iter().any(|w| w.contains("1993-1-1")),
            "{:?}",
            r.waits
        );
    }
    /// Tie rods (George 2026-12-19): the greatest pull against the ETA's
    /// Ft,Rd, the smallest size of the grade taking it proposed, a size
    /// not made in the grade not checked.
    #[test]
    fn tie_rods_are_checked_against_the_systems_resistance() {
        let mut m = bosaniho_shelter();
        let rods: Vec<creabim_core::Element> = m
            .iter()
            .filter(|e| framing::of(e).is_some_and(|f| f.role == Role::BracingRod))
            .cloned()
            .collect();
        assert!(!rods.is_empty());
        let mut tx = creabim_core::Transaction::new("tiahla");
        for (k, e) in rods.iter().enumerate() {
            let mut f = framing::of(e).unwrap().clone();
            f.role = Role::TieRod;
            f.turnbuckle = false;
            // one of them in a grade the size is not made in
            (f.section, f.grade) = if k == 0 {
                ("M20".into(), "S355".into())
            } else {
                ("M30".into(), "S460".into())
            };
            let mut after = e.clone();
            framing::apply(&mut after, f);
            tx = tx.replace(e.clone(), after);
        }
        tx.apply(&mut m).unwrap();
        let s = Settings {
            roof_g: Some(0.3 / 1.375),
            snow: Some(1.4 / 1.375),
            wind: false,
            ..Default::default()
        };
        let mut t = tables();
        t.extend(crate::steelcheck::test_tables());
        let r = calc(&m, &statics::Settings::default(), &s, &t);
        assert!(r.error.is_none(), "{:?}", r.error);
        let ties: Vec<usize> = (0..r.bars.len())
            .filter(|&i| r.bars[i].role == Role::TieRod)
            .collect();
        assert_eq!(ties.len(), rods.len());
        let mut checked = 0;
        for &i in &ties {
            let c = r.checks[i].as_ref().unwrap();
            if r.bars[i].section.name == "M20" {
                assert_eq!(c.verdict, Verdict::NotChecked, "{c:?}");
                assert!(c.note.contains("S355"), "{}", c.note);
                continue;
            }
            checked += 1;
            let n = r.env[i].max[0].v.max(0.0);
            assert!((c.util - n / 252.3).abs() < 1e-6, "{} {n}", c.util);
            assert!(
                c.note.contains("styčníkový plech S355 hr. ≥ 25 mm"),
                "{}",
                c.note
            );
            // M30 is far more than a shelter's bracing needs: a smaller
            // one of S460 is proposed, and it takes the pull
            assert_eq!(c.verdict, Verdict::Lighter, "{c:?}");
            let (name, u) = c.proposal.clone().unwrap();
            let p = framing::tie_rod(&name).unwrap();
            assert!(p.thread < 30 && u <= 1.0);
            assert!((u - n / p.resistance("S460").unwrap()).abs() < 1e-6);
        }
        assert!(checked > 0);
    }

    /// Exceptional snow as its own combinations, and the light hall's γ
    /// and ψ0 (made-up numbers in the norm's places).
    #[test]
    fn exceptional_snow_and_the_light_halls_factors() {
        let m = sample_shelter(4, 1.5, 4.0, 2.6, 2.2);
        let mut s = Settings {
            roof_g: Some(0.20),
            snow: Some(1.0),
            wind: false,
            ..Default::default()
        };
        let mut t = tables();
        t.extend(creabim_core::fireparams::parse(
            "#table stat_psi\n#columns key\tpsi0\tpsi1\tpsi2\nH\t0\t0\t0\nwind\t0,6\t0,2\t0\nsnow_up_to_1000\t0,5\t0,2\t0\n\
             #table snow_exceptional\n#columns zone\tCesl\n1\t2,6\n\
             #table stat_accidental\n#columns key\tvalue\ngamma_G\t1\nlead\tpsi1\n\
             #table stat_snow_light_roof\n#columns key\tvalue\ngamma_S\t2,5\npsi0_S\t0,4\ngamma_W\t1,9\npsi0_W\t0,3\nratio\t0,5\n",
        ));
        let mut ss = statics::Settings {
            snow_zone: "2".into(),
            snow_region: "1".into(),
            ..Default::default()
        };
        let r = calc(&m, &ss, &s, &t);
        let sn = r.cases.iter().position(|c| c.kind == Kind::Snow).unwrap();
        let acc: Vec<_> = r.combos.iter().filter(|c| c.accidental).collect();
        assert!(acc
            .iter()
            .any(|c| c.uls && (c.factors[sn] - 2.6).abs() < 1e-9));
        assert!(r
            .combos
            .iter()
            .any(|c| !c.accidental && c.factors[sn] == 1.5));
        // an existing frame: G by ξ·γG with the snow leading, G by γG with
        // the snow by ψ0; without ξ nothing is made up
        let gi = r.cases.iter().position(|c| c.kind == Kind::Permanent);
        let gi = gi.unwrap_or(0);
        let mut t2 = t.clone();
        t2[1]
            .rows
            .push(vec!["xi".into(), "0,8".into(), String::new()]);
        let old = statics::Settings {
            existing: true,
            ..ss.clone()
        };
        let e = calc(&m, &old, &s, &t2);
        assert_eq!(
            (r.equation.as_str(), e.equation.as_str()),
            ("6.10", "6.10a/b")
        );
        let has = |g: f64, q: f64| {
            e.combos.iter().any(|c| {
                !c.accidental
                    && (c.factors[gi] - g).abs() < 1e-9
                    && (c.factors[sn] - q).abs() < 1e-9
            })
        };
        assert!(has(1.35, 0.75) && has(1.08, 1.5) && !has(1.35, 1.5));
        let e = calc(&m, &old, &s, &t);
        assert!(e.waits.iter().any(|w| w.contains('ξ')), "{:?}", e.waits);
        // the map without a value: no accidental combination
        ss.snow_region = statics::NO_REGION.into();
        s.light_hall = true;
        let r = calc(&m, &ss, &s, &t);
        assert!(r.combos.iter().all(|c| !c.accidental));
        // the snow is over half of the loads: γS of the light hall
        let top = r.combos.iter().map(|c| c.factors[sn]).fold(0.0, f64::max);
        assert_eq!(top, 2.5, "{:?}", r.notes);
    }
}
