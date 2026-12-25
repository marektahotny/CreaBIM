//! Wall joins: how wall ends are trimmed or extended where walls meet, and
//! how joined walls follow when one of them moves.
//!
//! Two walls whose ends meet (an L) are mitred, so their faces meet cleanly
//! at the corner; walls built of the same assembly then meet layer by layer
//! along the mitre. A wall that ends on the middle of another (a T) is
//! trimmed back to that wall's face; when both are layered, its core runs
//! on through the other's finishes to the other's core.
//!
//! Where three or more wall ends meet at one point (two walls of a run
//! ending on a partition's end, or four ends in a cross) the two that run
//! on most nearly straight, the thicker pair first, join each other as if
//! the rest were not there, and every other wall is trimmed back to their
//! faces as at a T, its core running on to theirs.
//!
//! Two walls that cross (an X) clean up too: the thicker one (or, as thick,
//! the one drawn first) runs through and the other stops at its faces on
//! either side, its core running on to the other's core when both are
//! layered. That leaves a [`Gap`] in the second wall.
//!
//! Ends don't have to coincide exactly: an end within a wall's thickness
//! of where the centrelines cross still joins, so a wall nudged a little
//! keeps clean corners. Moving a wall also takes the walls joined to it
//! along ([`follow`]), as in Revit: their ends stretch to stay joined.
//!
//! An end whose join is disallowed ([`Wall::disallow_join`]) joins nothing:
//! it stays square, butting into what it meets, and the walls it met no
//! longer follow it (nor it them).

use crate::{assembly, Element, ElementId, ElementKind, LayerFunction, Model, Wall};
use glam::DVec2;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

// ---------------------------------------------------------------- join rules

/// Which element wins where two elements' cuts overlap in a drawing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum JoinWinner {
    /// Layer by layer, by each layer's priority ([`layer_priority`]):
    /// cores join cores and finishes stop at the structure. Where two
    /// layers are as strong, columns win over walls and walls over slabs,
    /// then the element drawn first.
    #[default]
    Auto,
    /// The rule's first element cuts through every layer of the second.
    First,
    /// The second cuts through every layer of the first.
    Second,
}

impl JoinWinner {
    pub const ALL: [JoinWinner; 3] = [JoinWinner::Auto, JoinWinner::First, JoinWinner::Second];
}

/// How two elements join where they meet in drawings, set by hand for one
/// junction: Revit's *Switch Join Order* and *Unjoin*, ArchiCAD's
/// priorities overridden. Without one, every junction joins
/// automatically. Deleting either element deletes the rule.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct JoinRule {
    pub a: ElementId,
    pub b: ElementId,
    #[serde(default)]
    pub winner: JoinWinner,
    /// Off leaves the two overlapping as they are, each drawn whole.
    #[serde(default = "yes", skip_serializing_if = "is_true")]
    pub cleanup: bool,
    /// How the layers meet where two wall ends make a corner, when
    /// neither runs through.
    #[serde(default, skip_serializing_if = "CornerJoin::is_auto")]
    pub corner: CornerJoin,
}

/// How two layered walls' layers meet at a corner when neither wall runs
/// through the other.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum CornerJoin {
    /// As the walls join by themselves: every layer meets on the mitre.
    #[default]
    Auto,
    /// The finishes meet on the mitre, the cores lap: the stronger wall's
    /// core runs on to the far face of the other's, whose core stops at
    /// it.
    Lap,
    /// Every layer meets its partner on the mitre.
    Mitre,
}

impl CornerJoin {
    fn is_auto(&self) -> bool {
        *self == CornerJoin::Auto
    }
}

/// The corner join presets (3.7), as a wall's end offers them for the
/// one wall it meets there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CornerPreset {
    Auto,
    CoresLap,
    ThisRunsThrough,
    OtherRunsThrough,
    MitreEveryLayer,
    NotJoined,
}

impl CornerPreset {
    pub const ALL: [CornerPreset; 6] = [
        CornerPreset::Auto,
        CornerPreset::CoresLap,
        CornerPreset::ThisRunsThrough,
        CornerPreset::OtherRunsThrough,
        CornerPreset::MitreEveryLayer,
        CornerPreset::NotJoined,
    ];

    pub fn label(self) -> &'static str {
        match self {
            CornerPreset::Auto => "Auto",
            CornerPreset::CoresLap => "Cores lap, finishes stop",
            CornerPreset::ThisRunsThrough => "This wall runs through",
            CornerPreset::OtherRunsThrough => "The other wall runs through",
            CornerPreset::MitreEveryLayer => "Mitre every layer",
            CornerPreset::NotJoined => "Not joined",
        }
    }

    /// The preset rule `r` (none: automatic) makes for wall `me`.
    pub fn of(r: Option<&JoinRule>, me: ElementId) -> CornerPreset {
        let Some(r) = r else {
            return CornerPreset::Auto;
        };
        if !r.cleanup {
            return CornerPreset::NotJoined;
        }
        match r.winner {
            JoinWinner::First if r.a == me => return CornerPreset::ThisRunsThrough,
            JoinWinner::Second if r.b == me => return CornerPreset::ThisRunsThrough,
            JoinWinner::First | JoinWinner::Second => return CornerPreset::OtherRunsThrough,
            JoinWinner::Auto => {}
        }
        match r.corner {
            CornerJoin::Auto => CornerPreset::Auto,
            CornerJoin::Lap => CornerPreset::CoresLap,
            CornerJoin::Mitre => CornerPreset::MitreEveryLayer,
        }
    }

    /// Make rule `r` this preset, seen from wall `me`.
    pub fn apply(self, r: &mut JoinRule, me: ElementId) {
        r.cleanup = self != CornerPreset::NotJoined;
        let me_first = r.a == me;
        r.winner = match self {
            CornerPreset::ThisRunsThrough if me_first => JoinWinner::First,
            CornerPreset::ThisRunsThrough => JoinWinner::Second,
            CornerPreset::OtherRunsThrough if me_first => JoinWinner::Second,
            CornerPreset::OtherRunsThrough => JoinWinner::First,
            _ => JoinWinner::Auto,
        };
        r.corner = match self {
            CornerPreset::CoresLap => CornerJoin::Lap,
            CornerPreset::MitreEveryLayer => CornerJoin::Mitre,
            _ => CornerJoin::Auto,
        };
    }
}

/// The one wall whose end meets the start (`at_end` false) or end of
/// wall `id` at a corner, if exactly one does.
pub fn corner_partner(model: &Model, id: ElementId, at_end: bool) -> Option<ElementId> {
    let walls = joinables(model);
    let me = walls.iter().find(|j| j.id == id)?;
    let w = me.wall;
    let (p, other) = if at_end {
        (w.end, w.start)
    } else {
        (w.start, w.end)
    };
    let d_in = (p - other).normalize_or_zero();
    match meeting(&walls, me, p, d_in).as_slice() {
        [(o, _)] => Some(o.id),
        _ => None,
    }
}

fn yes() -> bool {
    true
}

fn is_true(v: &bool) -> bool {
    *v
}

impl JoinRule {
    pub fn new(a: ElementId, b: ElementId) -> Self {
        Self {
            a,
            b,
            winner: JoinWinner::Auto,
            cleanup: true,
            corner: CornerJoin::Auto,
        }
    }

    /// Is this the rule for the junction of `x` and `y`, either way round?
    pub fn joins(&self, x: ElementId, y: ElementId) -> bool {
        (self.a == x && self.b == y) || (self.a == y && self.b == x)
    }

    /// Does `x` cut through `y` outright under this rule? `None` when it
    /// leaves that to the layers' priorities.
    pub fn wins(&self, x: ElementId, y: ElementId) -> Option<bool> {
        match self.winner {
            JoinWinner::Auto => None,
            JoinWinner::First => Some(self.a == x && self.b == y),
            JoinWinner::Second => Some(self.b == x && self.a == y),
        }
    }

    /// The same rule as an automatic join: nothing left to keep.
    pub fn is_default(&self) -> bool {
        self.winner == JoinWinner::Auto && self.cleanup && self.corner == CornerJoin::Auto
    }
}

/// The rule set by hand for the junction of `x` and `y`, with its id.
pub fn rule_for(model: &Model, x: ElementId, y: ElementId) -> Option<(ElementId, JoinRule)> {
    model.iter().find_map(|e| match &e.kind {
        ElementKind::Join(r) if r.joins(x, y) => Some((e.id, *r)),
        _ => None,
    })
}

/// Every junction rule in the model.
pub fn rules(model: &Model) -> Vec<JoinRule> {
    model
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::Join(r) => Some(*r),
            _ => None,
        })
        .collect()
}

/// Which kind of element runs through which where two are as strong:
/// columns through beams and lintels, those through walls, walls through
/// slabs, slabs through footings and roofs, everything through a
/// suspended ceiling. Plans, sections, the 3D view and the material
/// take-off all go by it, so each overlap is counted once, in the winner.
pub fn category_rank(kind: &ElementKind) -> u8 {
    match kind {
        ElementKind::Column(_) => 7,
        // a lintel (or any beam) runs through the wall it lies in
        ElementKind::Beam(_) => 6,
        ElementKind::Wall(_) => 5,
        ElementKind::Slab(_) => 4,
        ElementKind::Footing(_) => 3,
        ElementKind::Roof(_) => 2,
        ElementKind::Ceiling(_) => 1,
        _ => 0,
    }
}

/// Can `kind` take part in a junction rule: is it cut and filled in
/// drawings?
pub fn joinable(kind: &ElementKind) -> bool {
    matches!(
        kind,
        ElementKind::Wall(_)
            | ElementKind::Slab(_)
            | ElementKind::Roof(_)
            | ElementKind::Column(_)
            | ElementKind::Beam(_)
            | ElementKind::Footing(_)
            | ElementKind::Ceiling(_)
    )
}

/// Where a column's or beam's wrap (its insulation or render board, see
/// [`crate::wrap`]) meets a load-bearing beam (a lintel) or slab, the
/// bearing part runs through and the wrap stops at it (George 2026-11-29:
/// a column's insulation ran up through its RC lintel). `a_layer` and
/// `b_layer` are the join priorities of the layers met (None: the whole
/// element). Some(true) when `a` cuts `b`, Some(false) when `b` cuts `a`,
/// None when this rule says nothing.
pub fn bearing_over_wrap(
    model: &Model,
    a: ElementId,
    a_layer: Option<u8>,
    b: ElementId,
    b_layer: Option<u8>,
) -> Option<bool> {
    let wrap = |id: ElementId| model.get(id).and_then(crate::wrap::piece_of).is_some();
    let bearing = |id: ElementId, layer: Option<u8>| {
        layer.is_none_or(|p| p <= 1)
            && model.get(id).is_some_and(|e| {
                crate::wrap::piece_of(e).is_none()
                    && matches!(e.kind, ElementKind::Beam(_) | ElementKind::Slab(_))
            })
    };
    if wrap(b) && bearing(a, a_layer) {
        Some(true)
    } else if wrap(a) && bearing(b, b_layer) {
        Some(false)
    } else {
        None
    }
}

/// Of `a` and `b`, the one that runs through where their layers are as
/// strong and no rule says otherwise: the higher kind, then the one drawn
/// first.
pub fn default_winner(model: &Model, a: ElementId, b: ElementId) -> ElementId {
    let rank = |id: ElementId| model.get(id).map_or(0, |e| category_rank(&e.kind));
    if rank(a) != rank(b) {
        return if rank(a) > rank(b) { a } else { b };
    }
    let first = model.iter().find(|e| e.id == a || e.id == b);
    first.map_or(a, |e| e.id)
}

/// The edit that sets the junction of `a` and `b` to what `f` makes of its
/// rule (an automatic one when it has none): the rule is added, changed,
/// or taken away when it is back to automatic.
pub fn set_rule(
    model: &Model,
    a: ElementId,
    b: ElementId,
    label: &str,
    f: impl FnOnce(&mut JoinRule),
) -> crate::Transaction {
    let tx = crate::Transaction::new(label);
    let old = rule_for(model, a, b);
    let mut rule = old.map_or(JoinRule::new(a, b), |(_, r)| r);
    f(&mut rule);
    match (old, rule.is_default()) {
        (None, true) => tx,
        (None, false) => tx.insert(Element::new("Junction", ElementKind::Join(rule))),
        (Some((id, _)), true) => tx.remove_cascade(model, id),
        (Some((id, _)), false) => {
            let before = model.get(id).cloned().expect("a rule");
            let mut after = before.clone();
            after.kind = ElementKind::Join(rule);
            tx.replace(before, after)
        }
    }
}

/// Switch which of `a` and `b` cuts through the other (Revit's *Switch
/// Join Order*): from automatic, the one that would lose wins outright;
/// after that, the two swap.
pub fn switch_order(model: &Model, a: ElementId, b: ElementId) -> crate::Transaction {
    let loser = if default_winner(model, a, b) == a {
        b
    } else {
        a
    };
    set_rule(model, a, b, "Switch join order", |r| {
        let wins_now = match r.winner {
            JoinWinner::Auto => None,
            JoinWinner::First => Some(r.a),
            JoinWinner::Second => Some(r.b),
        };
        let next = match wins_now {
            None => loser,
            Some(w) if w == r.a => r.b,
            Some(_) => r.a,
        };
        r.winner = if next == r.a {
            JoinWinner::First
        } else {
            JoinWinner::Second
        };
        r.cleanup = true;
    })
}

/// How strongly a layer holds its place where elements meet: lower runs
/// through higher, as Revit's layer priorities. Structure 1, substrate 2,
/// insulation, air gaps and membranes 3, finishes 4; a layer's own
/// `priority` overrides its function's.
pub fn layer_priority(function: LayerFunction, own: Option<u8>) -> u8 {
    own.unwrap_or(match function {
        LayerFunction::Structure => 1,
        LayerFunction::Substrate => 2,
        LayerFunction::Insulation | LayerFunction::AirGap | LayerFunction::Membrane => 3,
        LayerFunction::Finish => 4,
    })
}

/// How far each face of a wall runs past its nominal end, in metres along the
/// wall. Index 0 is the face on the wall's left (start → end), index 1 the
/// face on its right. Negative values trim the wall.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct WallEnds {
    pub start: [f64; 2],
    pub end: [f64; 2],
    /// How much further a layered wall's core runs than its faces, at the
    /// start and at the end: where it meets another layered wall's core
    /// through that wall's finishes.
    pub core: [f64; 2],
    /// Where the core ends instead, at the start and at the end, when its
    /// cores lap with the wall it meets: the line `u = a + b·s` along the
    /// wall (`s` across it, left positive), on the face of the other's
    /// core.
    pub core_line: [Option<(f64, f64)>; 2],
    /// Where walls crossing this one run through it, along it in order.
    pub gaps: Vec<Gap>,
    /// A curved wall: how far from its start and its end, round the arc,
    /// the join lies whose tangent `start` and `end` were worked out on.
    pub arc: [f64; 2],
}

/// Where another wall runs through a wall: the wall stops at `lo` and
/// starts again at `hi`, measured along it at its left face (index 0) and
/// its right face (index 1), so the cut is slanted when the walls cross
/// at an angle. A layered wall's core runs `core` further into the gap
/// from each side, to the core of the wall crossing it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Gap {
    pub lo: [f64; 2],
    pub hi: [f64; 2],
    pub core: [f64; 2],
    /// In a curved wall: where along it the two cross. `lo`, `hi` and
    /// `core` are measured along the tangent there.
    pub at: f64,
}

impl Gap {
    /// Where the gap starts on the line `s` across the wall.
    pub fn lo_at(&self, wall: &Wall, s: f64) -> f64 {
        let k = across(wall, s);
        self.lo[1] + (self.lo[0] - self.lo[1]) * k
    }

    /// Where the wall starts again on the line `s` across it.
    pub fn hi_at(&self, wall: &Wall, s: f64) -> f64 {
        let k = across(wall, s);
        self.hi[1] + (self.hi[0] - self.hi[1]) * k
    }

    /// Where the gap starts on the centreline: the `u` that stands for its
    /// start in drawings and meshes built along the wall.
    pub fn lo_mid(&self) -> f64 {
        (self.lo[0] + self.lo[1]) / 2.0
    }

    pub fn hi_mid(&self) -> f64 {
        (self.hi[0] + self.hi[1]) / 2.0
    }
}

/// One end of a piece of wall: the wall's own start or end, or one side
/// of a gap.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Bound {
    Start,
    End,
    /// The piece stops where gap `i` starts.
    GapLo(usize),
    /// The piece starts where gap `i` ends.
    GapHi(usize),
}

impl WallEnds {
    /// Where a mesh or drawing laid out along the wall's centreline puts
    /// the point `u` along it, on the line `s` across it: the wall's ends
    /// and the sides of its gaps (given by their centreline `u`) follow
    /// the joins; anything else stays at `u`. `core` for a layer that runs
    /// on past the faces.
    pub fn place(&self, wall: &Wall, u: f64, s: f64, core: bool) -> f64 {
        self.place_layer(wall, u, s, core, [0.0; 2])
    }

    /// As [`WallEnds::place`], for a layer whose ends were moved by hand
    /// `ext` past where the joins put them (start, end).
    pub fn place_layer(&self, wall: &Wall, u: f64, s: f64, core: bool, ext: [f64; 2]) -> f64 {
        if u <= 0.0 {
            return self.layer_start(wall, s, core) - ext[0];
        }
        if u >= wall.length() {
            return self.layer_end(wall, s, core) + ext[1];
        }
        for g in &self.gaps {
            if (u - g.lo_mid()).abs() < 1e-9 {
                return g.lo_at(wall, s) + if core { g.core[0] } else { 0.0 };
            }
            if (u - g.hi_mid()).abs() < 1e-9 {
                return g.hi_at(wall, s) - if core { g.core[1] } else { 0.0 };
            }
        }
        u
    }

    /// The point `u` along and `s` across `wall` in the plan, where its
    /// joins put it, straight or curved; at an edge of one of `cuts` (the
    /// openings in it, `u0`–`u1`) on the opening's reveal, which on a
    /// curved wall is parallel to the reveal opposite.
    #[allow(clippy::too_many_arguments)]
    pub fn lay(
        &self,
        wall: &Wall,
        u: f64,
        s: f64,
        core: bool,
        ext: [f64; 2],
        cuts: &[(f64, f64)],
    ) -> DVec2 {
        let to = self.place_layer(wall, u, s, core, ext);
        if !wall.is_arc() {
            let d = wall.direction();
            return wall.start + d * to + d.perp() * s;
        }
        let len = wall.length();
        for (end, at) in [
            (u <= 1e-9, self.arc[0]),
            (u >= len - 1e-9, len - self.arc[1]),
        ] {
            if end {
                return wall.place(at, s) + wall.tangent_at(at) * (to - at);
            }
        }
        for &(u0, u1) in cuts {
            let half = (u1 - u0) / 2.0;
            if (u - u0).abs() < 1e-9 {
                return wall.beside_opening(u0, u1, -half, s);
            }
            if (u - u1).abs() < 1e-9 {
                return wall.beside_opening(u0, u1, half, s);
            }
        }
        for g in &self.gaps {
            if (u - g.lo_mid()).abs() < 1e-9 || (u - g.hi_mid()).abs() < 1e-9 {
                return wall.beside_opening(g.at, g.at, to - g.at, s);
            }
        }
        wall.place(to, s)
    }

    /// Where a curved wall bends ([`Wall::bends`]), less the bends its
    /// joins, its gaps and the reveals of `cuts` leave no room for.
    pub fn bends(&self, wall: &Wall, cuts: &[(f64, f64)]) -> Vec<f64> {
        let crate::sketch::Curve::Arc { radius, .. } = wall.curve() else {
            return vec![];
        };
        const CLEAR: f64 = 0.005;
        let t = wall.thickness / 2.0;
        let lo = self.start_u(1.0).max(self.start_u(-1.0)) + CLEAR;
        let hi = self.end_u(wall, 1.0).min(self.end_u(wall, -1.0)) - CLEAR;
        // how far off its edge a reveal reaches at either face
        let slant = |u0: f64, u1: f64| {
            let half = (u1 - u0) / 2.0;
            [radius - t, radius + t]
                .into_iter()
                .map(|r| {
                    let k = if r > 1e-6 { half / r } else { 1.0 };
                    (k.min(1.0).asin() * radius - half).abs()
                })
                .fold(0.0, f64::max)
                + CLEAR
        };
        let mut out = wall.bends();
        out.retain(|u| {
            *u > lo
                && *u < hi
                && !self
                    .gaps
                    .iter()
                    .any(|g| *u > g.lo[0].min(g.lo[1]) - CLEAR && *u < g.hi[0].max(g.hi[1]) + CLEAR)
                && !cuts.iter().any(|&(u0, u1)| {
                    let e = slant(u0, u1);
                    (*u - u0).abs() < e || (*u - u1).abs() < e
                })
        });
        out
    }

    /// The stretches of the wall between its gaps, as centreline `u`
    /// spans (see [`WallEnds::place`]): the whole wall when nothing crosses it.
    pub fn solid_spans(&self, wall: &Wall) -> Vec<(f64, f64)> {
        let mut out = vec![];
        let mut u = 0.0;
        for g in &self.gaps {
            out.push((u, g.lo_mid()));
            u = g.hi_mid();
        }
        out.push((u, wall.length()));
        out
    }

    /// Is centreline `u` inside a gap?
    pub fn in_gap(&self, u: f64) -> bool {
        self.gaps.iter().any(|g| u > g.lo_mid() && u < g.hi_mid())
    }

    fn bound_u(&self, wall: &Wall, b: Bound, s: f64) -> f64 {
        match b {
            Bound::Start => self.start_at(wall, s),
            Bound::End => self.end_at(wall, s),
            Bound::GapLo(i) => self.gaps[i].lo_at(wall, s),
            Bound::GapHi(i) => self.gaps[i].hi_at(wall, s),
        }
    }

    /// How much further the core runs past a piece's bound.
    fn bound_core(&self, b: Bound) -> f64 {
        match b {
            Bound::Start => self.core[0],
            Bound::End => self.core[1],
            Bound::GapLo(i) => self.gaps[i].core[0],
            Bound::GapHi(i) => self.gaps[i].core[1],
        }
    }

    /// Wall-local `u` where the face on `side` (+1 left, -1 right) ends at the start.
    pub fn start_u(&self, side: f64) -> f64 {
        -self.start[if side > 0.0 { 0 } else { 1 }]
    }

    /// Wall-local `u` where the face on `side` ends at the far end.
    pub fn end_u(&self, wall: &Wall, side: f64) -> f64 {
        wall.length() + self.end[if side > 0.0 { 0 } else { 1 }]
    }

    /// Where the start's end line crosses the line `s` across the wall
    /// (left positive): the end is straight from one face to the other.
    pub fn start_at(&self, wall: &Wall, s: f64) -> f64 {
        let k = across(wall, s);
        self.start_u(-1.0) + (self.start_u(1.0) - self.start_u(-1.0)) * k
    }

    /// Where the far end's line crosses the line `s` across the wall.
    pub fn end_at(&self, wall: &Wall, s: f64) -> f64 {
        let k = across(wall, s);
        self.end_u(wall, -1.0) + (self.end_u(wall, 1.0) - self.end_u(wall, -1.0)) * k
    }

    /// The start of a layer at `s`: the end line, or past it for the core.
    pub fn layer_start(&self, wall: &Wall, s: f64, core: bool) -> f64 {
        match self.core_line[0] {
            Some((a, b)) if core => a + b * s,
            _ => self.start_at(wall, s) - if core { self.core[0] } else { 0.0 },
        }
    }

    /// The far end of a layer at `s`.
    pub fn layer_end(&self, wall: &Wall, s: f64, core: bool) -> f64 {
        match self.core_line[1] {
            Some((a, b)) if core => a + b * s,
            _ => self.end_at(wall, s) + if core { self.core[1] } else { 0.0 },
        }
    }

    /// The wall's footprint as a polygon (left start, left end, right end, right start).
    pub fn footprint(&self, wall: &Wall) -> [DVec2; 4] {
        let d = wall.direction();
        let n = d.perp();
        let t = wall.thickness / 2.0;
        let at = |u: f64, s: f64| wall.start + d * u + n * s;
        [
            at(self.start_u(1.0), t),
            at(self.end_u(wall, 1.0), t),
            at(self.end_u(wall, -1.0), -t),
            at(self.start_u(-1.0), -t),
        ]
    }

    /// The footprint in wall-local `(u, s)`, counter-clockwise, with the
    /// steps where the core (`core`, its span across the wall) runs on.
    /// Crossing walls' gaps are left out of it; see [`WallEnds::local_outlines`].
    pub fn local_outline(&self, wall: &Wall, core: (f64, f64)) -> Vec<DVec2> {
        self.piece_outline(wall, core, Bound::Start, Bound::End)
    }

    /// The footprint in wall-local `(u, s)` as one outline per piece
    /// between the gaps crossing walls leave, each like
    /// [`WallEnds::local_outline`].
    pub fn local_outlines(&self, wall: &Wall, core: (f64, f64)) -> Vec<Vec<DVec2>> {
        let mut bounds = vec![Bound::Start];
        for i in 0..self.gaps.len() {
            bounds.push(Bound::GapLo(i));
            bounds.push(Bound::GapHi(i));
        }
        bounds.push(Bound::End);
        bounds
            .chunks(2)
            .map(|b| self.piece_outline(wall, core, b[0], b[1]))
            .collect()
    }

    fn piece_outline(&self, wall: &Wall, core: (f64, f64), from: Bound, to: Bound) -> Vec<DVec2> {
        let t = wall.thickness / 2.0;
        let p = DVec2::new;
        let (c0, c1) = core;
        let (f, e) = (self.bound_core(from), self.bound_core(to));
        let at = |b: Bound, s: f64| self.bound_u(wall, b, s);
        // along the right face, up the far end, back along the left face
        // and down the start
        let mut out = vec![p(at(from, -t), -t), p(at(to, -t), -t)];
        if e > 1e-9 {
            out.extend([
                p(at(to, c0), c0),
                p(at(to, c0) + e, c0),
                p(at(to, c1) + e, c1),
                p(at(to, c1), c1),
            ]);
        }
        out.extend([p(at(to, t), t), p(at(from, t), t)]);
        if f > 1e-9 {
            out.extend([
                p(at(from, c1), c1),
                p(at(from, c1) - f, c1),
                p(at(from, c0) - f, c0),
                p(at(from, c0), c0),
            ]);
        }
        out.dedup_by(|a, b| a.distance(*b) < 1e-9);
        if out.len() > 1 && out[0].distance(out[out.len() - 1]) < 1e-9 {
            out.pop();
        }
        out
    }
}

/// `s` across a wall as a fraction from its right face (0) to its left (1).
fn across(wall: &Wall, s: f64) -> f64 {
    if wall.thickness > 1e-12 {
        (s + wall.thickness / 2.0) / wall.thickness
    } else {
        0.5
    }
}

const TOL: f64 = 1e-3;

/// A wall with what its joins need to know: its core's span across it,
/// when it is layered.
struct Joinable<'a> {
    id: ElementId,
    wall: &'a Wall,
    core: Option<(f64, f64)>,
}

/// Where the centrelines through `p` along `a` and through `q` along `b` cross.
fn crossing(p: DVec2, a: DVec2, q: DVec2, b: DVec2) -> Option<DVec2> {
    meet(p, a, q, b).map(|s| p + a * s)
}

/// Do the ends `p` (of a wall arriving along `d_in`, half as thick as
/// `t`, `len` long) and `q` (of a wall leaving along `d_out`, half as
/// thick as `t_other`, `len_other` long) meet in an L? They do when they coincide, or when both lie
/// within `reach` of where the centrelines cross and neither runs on past
/// the other's far face there: a wall starting on the face of another
/// wall near its end and running away from it (George 2026-12-08, a short
/// wall drawn down off the outer face by the building's corner) meets
/// that wall at a T, not in an L that turned it round into the wall.
fn ends_meet(
    p: DVec2,
    d_in: DVec2,
    (t, len): (f64, f64),
    q: DVec2,
    d_out: DVec2,
    (t_other, len_other): (f64, f64),
    reach: f64,
) -> bool {
    if p.distance(q) < TOL {
        return true;
    }
    let sin = d_in.perp_dot(d_out).abs();
    if sin < 0.05 {
        return false; // (nearly) parallel: no corner to meet at
    }
    crossing(p, d_in, q, d_out).is_some_and(|x| {
        // how far each end runs on past the crossing (negative: short of it)
        let (mine, other) = ((p - x).dot(d_in), (x - q).dot(d_out));
        let (to_mine, to_other) = (t / sin, t_other / sin);
        // one wall runs on past the far face of the other, which ends on
        // or outside its face: the other starts off its side, a T
        let side_on = |past: f64, to_far: f64, short: f64, to_face: f64| {
            past > to_far + TOL && -short >= to_face - TOL
        };
        x.distance(p) <= reach
            && x.distance(q) <= reach
            // the corner lies along each wall or ahead of its end, never
            // behind the wall's other end
            && mine < len
            && other < len_other
            && !side_on(other, to_mine, mine, to_other)
            && !side_on(mine, to_other, other, to_mine)
    })
}

/// The other wall ends that meet `p`, the end of a wall arriving along
/// `d_in`: (wall, its direction leaving the joint). Ends that coincide
/// win over ends that are only near.
fn meeting<'a>(
    walls: &'a [Joinable<'a>],
    me: &Joinable,
    p: DVec2,
    d_in: DVec2,
) -> Vec<(&'a Joinable<'a>, DVec2)> {
    let w = me.wall;
    let mut exact = vec![];
    let mut near = vec![];
    for o in walls
        .iter()
        .filter(|o| o.id != me.id && o.wall.level == w.level)
    {
        for (q, d_out, disallowed) in [
            (o.wall.start, o.wall.direction(), o.wall.disallow_join[0]),
            (o.wall.end, -o.wall.direction(), o.wall.disallow_join[1]),
        ] {
            if disallowed {
                continue;
            }
            let reach = w.thickness.max(o.wall.thickness);
            if q.distance(p) < TOL {
                exact.push((o, d_out));
            } else if ends_meet(
                p,
                d_in,
                (w.thickness / 2.0, w.length()),
                q,
                d_out,
                (o.wall.thickness / 2.0, o.wall.length()),
                reach,
            ) {
                near.push((o, d_out));
            }
        }
    }
    if exact.is_empty() {
        near
    } else {
        exact
    }
}

/// Whether a wall in line with `o` (parallel, on the same line) has an end
/// near `p` on the far side of `me`'s line from `o`: `o` and it are one
/// run that `me` meets at a T.
fn continues_past(walls: &[Joinable], me: &Joinable, o: &Joinable, p: DVec2, d_in: DVec2) -> bool {
    let dir = o.wall.direction();
    let n = d_in.perp();
    let reach = me.wall.thickness.max(o.wall.thickness) * 1.5;
    // the side of this wall's line `o` lies on: by its far end, as its
    // near end may lie on the line itself (a zero's sign is no side)
    let far = |w: &Wall| {
        if w.start.distance(p) <= w.end.distance(p) {
            (w.start, w.end)
        } else {
            (w.end, w.start)
        }
    };
    let o_side = (far(o.wall).1 - p).dot(n).signum();
    walls.iter().any(|o2| {
        if o2.id == me.id || o2.id == o.id || o2.wall.level != me.wall.level {
            return false;
        }
        // on the same line, or a thinner or thicker wall flush with it on
        // one side (a thin wall carrying on a thick one)
        let off = (o2.wall.start - o.wall.start).dot(dir.perp()).abs();
        let in_line = dir.perp_dot(o2.wall.direction()).abs() < 0.02
            && (off < 0.05 || flush(off, o.wall.thickness, o2.wall.thickness));
        let (q2, f2) = far(o2.wall);
        in_line && q2.distance(p) < reach && (f2 - p).dot(n).signum() != o_side
    })
}

/// Are two parallel walls `t1` and `t2` thick, their centrelines `off`
/// apart, flush on one side: one face of each on one line?
fn flush(off: f64, t1: f64, t2: f64) -> bool {
    (off - (t1 - t2).abs() / 2.0).abs() < 0.005
}

/// A wall parallel to `me` that carries its run on from its end `p`
/// (arriving along `d_in`), stepped across off its line by less than
/// their widths, while `o` meets the two at the step: Some(true) when
/// `me` is the thicker (it runs through `o`), Some(false) when the other
/// is (`me` stops at `o`'s face). As thick: the one drawn first runs
/// through.
fn steps_on(
    walls: &[Joinable],
    me: &Joinable,
    o: &Joinable,
    p: DVec2,
    d_in: DVec2,
) -> Option<bool> {
    let n = d_in.perp();
    // `o` crosses the run, it doesn't carry it on
    if d_in.perp_dot(o.wall.direction()).abs() < 0.3 {
        return None;
    }
    let t = me.wall.thickness;
    let mine = walls.iter().position(|w| w.id == me.id)?;
    walls.iter().enumerate().find_map(|(j, o2)| {
        if o2.id == me.id || o2.id == o.id || o2.wall.level != me.wall.level {
            return None;
        }
        let d2 = o2.wall.direction();
        if d_in.perp_dot(d2).abs() > 0.02 {
            return None;
        }
        let t2 = o2.wall.thickness;
        // its end near this one's, leading on the way this one went
        let (q2, other) = if o2.wall.start.distance(p) <= o2.wall.end.distance(p) {
            (o2.wall.start, o2.wall.end)
        } else {
            (o2.wall.end, o2.wall.start)
        };
        let across = (q2 - p).dot(n).abs();
        let along = (q2 - p).dot(d_in);
        let reach = t.max(t2).max(o.wall.thickness);
        let leads_on = (other - q2).dot(d_in) > 0.0;
        // stepped off its line, the two still overlapping across: flush on
        // one side, or (George 2026-12-14, odskoky in old thick masonry)
        // shifted with both faces stepping the same way; not one lying
        // within the other's width (a pilaster on a facade wall's end)
        // and carrying the run on past the wall met, not a stub on it
        let shifted = across > (t - t2).abs() / 2.0 + TOL
            && across < (t + t2) / 2.0 - 0.05
            && o2.wall.length() > o.wall.thickness;
        let stepped = across > 0.05 && (flush(across, t, t2) || shifted);
        if !(leads_on && stepped && along.abs() <= reach) {
            return None;
        }
        Some(if (t - t2).abs() > 1e-9 {
            t > t2
        } else {
            mine < j
        })
    })
}

/// The walls of the model that can join, with their cores.
fn joinables(model: &Model) -> Vec<Joinable<'_>> {
    model
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::Wall(w) if w.length() > TOL => Some(Joinable {
                id: e.id,
                wall: w,
                core: assembly::assembly_of(model, e).map(|(_, a)| assembly::wall_core(a, w)),
            }),
            _ => None,
        })
        .collect()
}

/// Join every wall in the model with its neighbours on the same level.
pub fn wall_joins(model: &Model) -> HashMap<ElementId, WallEnds> {
    let mut out = joins_among(&joinables(model), &rules(model));
    // a wall butting into a niche runs on to the niche's back
    crate::niche::run_into_niches(model, &mut out);
    out
}

/// Join walls that are not in a model (all without layers), as walls of
/// the model would join: what strip footings use to meet each other the
/// way the walls over them do.
pub fn plain_joins(walls: &[(ElementId, Wall)]) -> HashMap<ElementId, WallEnds> {
    let walls: Vec<Joinable> = walls
        .iter()
        .filter(|(_, w)| w.length() > TOL)
        .map(|(id, w)| Joinable {
            id: *id,
            wall: w,
            core: None,
        })
        .collect();
    joins_among(&walls, &[])
}

/// Joins among `walls`, curved ones too: each end of a curved wall stands
/// in as a short straight wall along its tangent there, the stand-ins join
/// as straight walls do (mitres, butts, laps), and the curved wall takes
/// its start from one and its end from the other, applied along those
/// tangents (see [`WallEnds::lay`]). Where the join lies back along the
/// arc from its end, the stand-in is moved to it, so the faces meet as
/// the arc runs there and not as it ran at its end.
fn joins_among(walls: &[Joinable], rules: &[JoinRule]) -> HashMap<ElementId, WallEnds> {
    let round: Vec<Joinable> = walls
        .iter()
        .filter(|j| j.wall.is_arc())
        .map(|j| Joinable {
            id: j.id,
            wall: j.wall,
            core: j.core,
        })
        .collect();
    if round.is_empty() {
        return joins_straight(walls, rules, &[]);
    }
    // an end drawn onto another wall's end joins it right there
    let drawn_together = |j: &Joinable, p: DVec2| {
        walls.iter().any(|o| {
            o.id != j.id
                && o.wall.level == j.wall.level
                && (o.wall.start.distance(p) < TOL || o.wall.end.distance(p) < TOL)
        })
    };
    let ids: Vec<(ElementId, ElementId)> = round
        .iter()
        .map(|_| (ElementId::new(), ElementId::new()))
        .collect();
    // how far back from the arc's start and end its joins lie
    let mut back = vec![[0.0f64; 2]; round.len()];
    let mut out = HashMap::new();
    for pass in 0..4 {
        let mut owned: Vec<StandIn> = vec![];
        let mut lens = vec![];
        for ((j, (s, e)), m) in round.iter().zip(&ids).zip(&back) {
            let w = j.wall;
            let len = w.length();
            // long enough to read a corner by, short enough not to cross
            // walls the arc itself doesn't
            let l = (len / 3.0).min(w.thickness * 2.0 + 0.3).max(1e-3);
            let (u0, u1) = (m[0], len - m[1]);
            let mut a = w.clone();
            a.bulge = 0.0;
            a.start = w.place(u0, 0.0);
            a.end = a.start + w.tangent_at(u0) * l;
            a.disallow_join = [w.disallow_join[0], true];
            let mut b = w.clone();
            b.bulge = 0.0;
            b.end = w.place(u1, 0.0);
            b.start = b.end - w.tangent_at(u1) * l;
            b.disallow_join = [true, w.disallow_join[1]];
            owned.push((*s, a, j.core));
            owned.push((*e, b, j.core));
            lens.push((len, l));
        }
        let mut all: Vec<Joinable> = walls
            .iter()
            .filter(|j| !j.wall.is_arc())
            .map(|j| Joinable {
                id: j.id,
                wall: j.wall,
                core: j.core,
            })
            .collect();
        all.extend(owned.iter().map(|(id, w, core)| Joinable {
            id: *id,
            wall: w,
            core: *core,
        }));
        // a rule set for an arc holds for its stand-ins
        let mut rules2: Vec<JoinRule> = rules.to_vec();
        for r in rules {
            for (arc, (s, e)) in round.iter().zip(&ids) {
                for proxy in [*s, *e] {
                    let mut r2 = *r;
                    if r2.a == arc.id {
                        r2.a = proxy;
                    } else if r2.b == arc.id {
                        r2.b = proxy;
                    } else {
                        continue;
                    }
                    rules2.push(r2);
                }
            }
        }
        out = joins_straight(&all, &rules2, &round);
        let mut moved = false;
        let mut next = back.clone();
        for (i, (j, (s, e))) in round.iter().zip(&ids).enumerate() {
            let a = out.remove(s).unwrap_or_default();
            let b = out.remove(e).unwrap_or_default();
            let (len, l) = lens[i];
            let m = back[i];
            for (k, (ext, p)) in [(a.start, j.wall.start), (b.end, j.wall.end)]
                .into_iter()
                .enumerate()
            {
                let to = (m[k] - (ext[0] + ext[1]) / 2.0).clamp(0.0, len / 3.0);
                if (to - m[k]).abs() > 1e-4 && !drawn_together(j, p) {
                    next[i][k] = to;
                    moved = true;
                }
            }
            out.insert(
                j.id,
                WallEnds {
                    start: a.start.map(|x| x - m[0]),
                    end: b.end.map(|x| x - m[1]),
                    core: [a.core[0], b.core[1]],
                    // each stand-in measures along itself: the first from
                    // the join, the second from `l` before it
                    core_line: [
                        a.core_line[0].map(|(u, k)| (u + m[0], k)),
                        b.core_line[1].map(|(u, k)| (u - l + len - m[1], k)),
                    ],
                    gaps: vec![],
                    arc: m,
                },
            );
        }
        if !moved || pass == 3 {
            break;
        }
        back = next;
    }
    for (id, g) in round_gaps(walls) {
        if let Some(ends) = out.get_mut(&id) {
            ends.gaps.push(g);
        }
    }
    for j in walls {
        if let Some(ends) = out.get_mut(&j.id) {
            merge_gaps(&mut ends.gaps);
        }
    }
    out
}

/// Where curved wall `a` and wall `o` cross, both running on past the
/// other: along each of them.
fn round_crossings(a: &Wall, o: &Wall) -> Vec<(f64, f64)> {
    let (len, olen) = (a.length(), o.length());
    let reach = (a.thickness + o.thickness) / 2.0 + a.thickness.max(o.thickness) / 2.0;
    let off = |u: f64| o.local(a.place(u, 0.0)).1;
    let mut us = vec![0.0];
    us.extend(a.bends());
    us.push(len);
    let mut out = vec![];
    for k in us.windows(2) {
        let (mut lo, mut hi) = (k[0], k[1]);
        let from = off(lo);
        if from * off(hi) > 0.0 || from == 0.0 {
            continue;
        }
        for _ in 0..50 {
            let mid = (lo + hi) / 2.0;
            if off(mid) * from > 0.0 {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        let u = (lo + hi) / 2.0;
        let v = o.local(a.place(u, 0.0)).0;
        if u > reach && u < len - reach && v > reach && v < olen - reach {
            out.push((u, v));
        }
    }
    out
}

/// The gaps walls crossing a curved one leave, in whichever of the two
/// gives way (the thinner, or as thick the one drawn later).
fn round_gaps(walls: &[Joinable]) -> Vec<(ElementId, Gap)> {
    let mut out = vec![];
    for (i, a) in walls.iter().enumerate().filter(|(_, a)| a.wall.is_arc()) {
        for (k, o) in walls.iter().enumerate() {
            // two curved walls once only
            if i == k || o.wall.level != a.wall.level || (o.wall.is_arc() && k < i) {
                continue;
            }
            if o.wall.curtain.is_some() || a.wall.curtain.is_some() {
                continue;
            }
            let arc_yields = o.wall.thickness > a.wall.thickness + 1e-9
                || ((o.wall.thickness - a.wall.thickness).abs() <= 1e-9 && k < i);
            for (u, v) in round_crossings(a.wall, o.wall) {
                let ((me, at), (by, by_at)) = if arc_yields {
                    ((a, u), (o, v))
                } else {
                    ((o, v), (a, u))
                };
                let l = 20.0 * (me.wall.thickness + by.wall.thickness);
                // both straight along their tangents at the crossing
                let flat = |j: &Joinable, u: f64| {
                    let mut w = j.wall.clone();
                    let (c, t) = (w.place(u, 0.0), w.tangent_at(u));
                    w.bulge = 0.0;
                    w.start = c - t * l;
                    w.end = c + t * l;
                    w
                };
                let (mw, bw) = (flat(me, at), flat(by, by_at));
                let one = Joinable {
                    id: me.id,
                    wall: &mw,
                    core: me.core,
                };
                let two = Joinable {
                    id: by.id,
                    wall: &bw,
                    core: by.core,
                };
                let Some(mut g) = crossing_gap(&one, &two) else {
                    continue;
                };
                g.lo = g.lo.map(|x| at + x - l);
                g.hi = g.hi.map(|x| at + x - l);
                g.at = at;
                out.push((me.id, g));
            }
        }
    }
    out
}

/// [`tee`] onto a curved wall: `o` stands in as a straight wall along its
/// face where `me` runs into it. From outside, along the chord between
/// where the faces of `me` meet the arc, from inside along its tangent, so
/// `me` never falls short of the round face.
fn tee_round(p: DVec2, d_in: DVec2, me: &Joinable, o: &Joinable) -> Option<((f64, f64, f64), f64)> {
    let ow = o.wall;
    let (u, _) = ow.local(p);
    if u <= TOL || u >= ow.length() - TOL || d_in.perp_dot(ow.tangent_at(u)).abs() < 0.05 {
        return None;
    }
    let crate::sketch::Curve::Arc { center, radius, .. } = ow.curve() else {
        return None;
    };
    let (t, to) = (me.wall.thickness / 2.0, ow.thickness / 2.0);
    // from outside the arc, or from within it
    let convex = (-d_in).dot(p - center) > 0.0;
    let r = if convex { radius + to } else { radius - to };
    // where the line `s` across this wall meets that face, nearest `p`
    let hit = |s: f64| {
        let q = p + d_in.perp() * s;
        let b = (q - center).dot(d_in);
        let c = (q - center).length_squared() - r * r;
        let root = (b * b - c).max(0.0).sqrt();
        (b * b >= c).then(|| q + d_in * if convex { -b - root } else { -b + root })
    };
    let mid = hit(0.0)?;
    let along = ow.tangent_at(ow.local(mid).0);
    let (on, dir) = if convex {
        let (a, b) = (hit(t)?, hit(-t)?);
        let d = (b - a).normalize_or_zero();
        ((a + b) / 2.0, if d.dot(along) < 0.0 { -d } else { d })
    } else {
        (mid, along)
    };
    let n = dir.perp();
    let out = if (-d_in).dot(n) > 0.0 { n } else { -n };
    // a little into the face, whose flats lie just inside the true arc
    let c = on - out * (to + 0.002);
    let l = 4.0 * (me.wall.thickness + ow.thickness);
    let mut w = ow.clone();
    w.bulge = 0.0;
    w.start = c - dir * l;
    w.end = c + dir * l;
    tee(
        p,
        d_in,
        me,
        &Joinable {
            id: o.id,
            wall: &w,
            core: o.core,
        },
    )
}

/// A curved wall's end standing in as a straight wall: id, wall, core.
type StandIn = (ElementId, Wall, Option<(f64, f64)>);

/// Put `gaps` in order along their wall; those that overlap (walls
/// crossing side by side) become one.
fn merge_gaps(gaps: &mut Vec<Gap>) {
    gaps.sort_by(|a, b| a.lo_mid().total_cmp(&b.lo_mid()));
    gaps.dedup_by(|b, a| {
        if b.lo_mid() <= a.hi_mid() {
            a.hi = [a.hi[0].max(b.hi[0]), a.hi[1].max(b.hi[1])];
            a.core[1] = b.core[1];
            true
        } else {
            false
        }
    });
}

/// The join of straight walls. `round` are the curved walls: a wall
/// ending on the middle of one stops at its face as at a straight wall's.
fn joins_straight(
    walls: &[Joinable],
    rules: &[JoinRule],
    round: &[Joinable],
) -> HashMap<ElementId, WallEnds> {
    let mut out = HashMap::new();
    for (i, me) in walls.iter().enumerate() {
        let w = me.wall;
        let mut ends = WallEnds::default();
        // walls running through this one, the thicker (or first drawn) winning
        for (j, o) in walls.iter().enumerate() {
            if o.id == me.id || o.wall.level != w.level {
                continue;
            }
            let wins = o.wall.thickness > w.thickness + 1e-9
                || ((o.wall.thickness - w.thickness).abs() <= 1e-9 && j < i);
            if wins {
                ends.gaps.extend(crossing_gap(me, o));
            }
        }
        merge_gaps(&mut ends.gaps);
        let mut lapped = [None; 2];
        for at_end in [false, true] {
            if w.disallow_join[usize::from(at_end)] {
                continue; // a square end, butting into what it meets
            }
            let (p, other) = if at_end {
                (w.end, w.start)
            } else {
                (w.start, w.end)
            };
            // direction arriving at the joint, and the wall's own left side
            // expressed relative to that direction
            let d_in = (p - other).normalize();
            let local_left = if at_end { 1.0 } else { -1.0 };
            let t = w.thickness / 2.0;

            let neighbours = meeting(walls, me, p, d_in);
            // extensions of the faces left and right of d_in, and of the core
            let ext = match neighbours.as_slice() {
                [(o, d_out)] => {
                    let q = if o.wall.start.distance(p) <= o.wall.end.distance(p) {
                        o.wall.start
                    } else {
                        o.wall.end
                    };
                    let t_o = o.wall.thickness / 2.0;
                    let rule = rules.iter().find(|r| r.joins(me.id, o.id));
                    // a wall in line with `o` carrying on past this end on
                    // the other side: the two are one run this wall meets
                    // at a T, so it stops at their face rather than mitre
                    // against one of them (MU23: a slanted end, artifacts)
                    let tee_run = rule.is_none() && continues_past(walls, me, o, p, d_in);
                    // this wall carrying on as a thinner or thicker one
                    // stepped off its line (George 2026-12-03: a thin wall
                    // on a thick one, flush one side, a wall meeting at the
                    // step): the thicker runs through the one met, the
                    // thinner stops at its face, so no mitre slants across
                    // the step
                    let stepped = if rule.is_none() && !tee_run {
                        steps_on(walls, me, o, p, d_in)
                    } else {
                        None
                    };
                    if tee_run || stepped.is_some() {
                        let through = stepped.unwrap_or(false);
                        let ext =
                            butt(p, d_in, t, q, *d_out, t_o, through).map(|(l, r)| (l, r, 0.0));
                        if let Some((left, right, core)) = ext {
                            let (l, r) = if local_left > 0.0 {
                                (left, right)
                            } else {
                                (right, left)
                            };
                            if at_end {
                                ends.end = [l, r];
                                ends.core[1] = core;
                            } else {
                                ends.start = [l, r];
                                ends.core[0] = core;
                            }
                        }
                        continue;
                    }
                    match rule.map(|r| (r.cleanup, r.wins(me.id, o.id), r.corner)) {
                        // not joined: a square end, the two overlapping
                        Some((false, _, _)) => None,
                        // one runs through, every layer of the other stops at it
                        Some((_, Some(through), _)) => {
                            butt(p, d_in, t, q, *d_out, t_o, through).map(|(l, r)| (l, r, 0.0))
                        }
                        // the cores lap, the finishes meet on the mitre
                        Some((_, None, CornerJoin::Lap)) => {
                            let j = walls
                                .iter()
                                .position(|w| w.id == o.id)
                                .unwrap_or(usize::MAX);
                            let stronger = o.wall.thickness < w.thickness - 1e-9
                                || ((o.wall.thickness - w.thickness).abs() <= 1e-9 && i < j);
                            lapped[usize::from(at_end)] = lap(me, o, p, d_in, at_end, stronger);
                            miter(p, d_in, t, q, *d_out, t_o).map(|(l, r)| (l, r, 0.0))
                        }
                        // mitre about where the centrelines cross
                        _ => miter(p, d_in, t, q, *d_out, t_o).map(|(l, r)| (l, r, 0.0)),
                    }
                }
                [] => walls
                    .iter()
                    .filter(|o| o.id != me.id && o.wall.level == w.level)
                    .filter_map(|o| tee(p, d_in, me, o))
                    .chain(
                        round
                            .iter()
                            .filter(|o| o.wall.level == w.level)
                            .filter_map(|o| tee_round(p, d_in, me, o)),
                    )
                    .min_by(|a, b| a.1.total_cmp(&b.1))
                    .map(|(e, _)| e),
                // three or more ends drawn to one point; ends only near
                // each other are left as they are
                _ if neighbours
                    .iter()
                    .all(|(o, _)| o.wall.start.distance(p).min(o.wall.end.distance(p)) < TOL) =>
                {
                    node(walls, me, p, d_in, &neighbours)
                }
                _ => None,
            };
            let Some((left, right, core)) = ext else {
                continue;
            };
            let (l, r) = if local_left > 0.0 {
                (left, right)
            } else {
                (right, left)
            };
            if at_end {
                ends.end = [l, r];
                ends.core[1] = core;
            } else {
                ends.start = [l, r];
                ends.core[0] = core;
            }
        }
        ends.core_line = lapped;
        out.insert(me.id, ends);
    }
    out
}

/// The end of a wall at a joint where three or more wall ends meet (see
/// the module notes): the face extensions and core run of the end of `me`
/// at `p`, arriving along `d_in`, given the other ends there.
fn node(
    walls: &[Joinable],
    me: &Joinable,
    p: DVec2,
    d_in: DVec2,
    neighbours: &[(&Joinable, DVec2)],
) -> Option<(f64, f64, f64)> {
    // every end at the joint, with its direction leaving it
    let mut ends: Vec<(&Joinable, DVec2)> = vec![(me, -d_in)];
    ends.extend(neighbours.iter().copied());
    let index = |j: &Joinable| {
        walls
            .iter()
            .position(|w| w.id == j.id)
            .unwrap_or(usize::MAX)
    };
    // the pair running on: most nearly straight, then thickest, then first
    // drawn, so every wall at the joint picks the same two
    let key = |i: usize, k: usize| {
        let (a, b) = (ends[i], ends[k]);
        let straight = -a.1.dot(b.1);
        let thick = a.0.wall.thickness + b.0.wall.thickness;
        let (x, y) = (index(a.0), index(b.0));
        (straight, thick, x.min(y), x.max(y))
    };
    let better = |a: (f64, f64, usize, usize), b: (f64, f64, usize, usize)| {
        if (a.0 - b.0).abs() > 1e-6 {
            return a.0 > b.0;
        }
        if (a.1 - b.1).abs() > 1e-9 {
            return a.1 > b.1;
        }
        (a.2, a.3) < (b.2, b.3)
    };
    let mut pair = (0, 1);
    for i in 0..ends.len() {
        for k in i + 1..ends.len() {
            if better(key(i, k), key(pair.0, pair.1)) {
                pair = (i, k);
            }
        }
    }
    // where a wall's end at the joint is: the one of its ends nearest `p`
    let end_at = |j: &Joinable| {
        if j.wall.start.distance(p) <= j.wall.end.distance(p) {
            j.wall.start
        } else {
            j.wall.end
        }
    };
    let t = me.wall.thickness / 2.0;
    if pair.0 == 0 {
        // one of the two running on: join the other as at an L
        let (o, d_out) = ends[pair.1];
        let q = end_at(o);
        return Some(
            miter(p, d_in, t, q, d_out, o.wall.thickness / 2.0)
                .map_or((0.0, 0.0, 0.0), |(l, r)| (l, r, 0.0)),
        );
    }
    let run = [ends[pair.0], ends[pair.1]];
    let n_in = d_in.perp();
    // the face of a wall running on that faces this one, across it from
    // its end at the joint, and that end
    let face_of = |k: &Joinable, dk: DVec2| {
        let c = end_at(k);
        let nk = dk.perp();
        let side = if (-d_in).dot(nk) > 0.0 { 1.0 } else { -1.0 };
        (c, nk, side, c + nk * (k.wall.thickness / 2.0 * side))
    };
    // how far the line `s` across this wall runs before it meets the
    // faces of the walls running on: the face it meets on that wall's own
    // side of the joint, else the nearer
    let reach = |s: f64| -> Option<(f64, usize)> {
        let mut hits = vec![];
        for (i, (k, dk)) in run.iter().enumerate() {
            let (c, _, _, face) = face_of(k, *dk);
            let Some(x) = meet(p + n_in * s, d_in, face, *dk) else {
                continue;
            };
            let at = p + n_in * s + d_in * x;
            hits.push((x, i, (at - c).dot(*dk) >= -TOL));
        }
        let on: Vec<_> = hits.iter().filter(|h| h.2).collect();
        let pick = if on.is_empty() {
            hits.iter().min_by(|a, b| a.0.total_cmp(&b.0))
        } else {
            on.into_iter().min_by(|a, b| a.0.total_cmp(&b.0))
        };
        pick.map(|h| (h.0, h.1))
    };
    let (left, _) = reach(t)?;
    let (right, _) = reach(-t)?;
    let limit = 4.0
        * run
            .iter()
            .map(|r| r.0.wall.thickness)
            .fold(t * 2.0, f64::max);
    if left.abs() > limit || right.abs() > limit {
        return None;
    }
    // layered into layered: the core runs on to the core of the wall its
    // centreline meets
    let core = match (me.core, reach(0.0)) {
        (Some(_), Some((f, i))) => {
            let (k, dk) = run[i];
            k.core.map_or(0.0, |(c0, c1)| {
                let (c, nk, side, _) = face_of(k, dk);
                // the core's span in the frame leaving the joint
                let (lo, hi) = if dk.dot(k.wall.direction()) > 0.0 {
                    (c0, c1)
                } else {
                    (-c1, -c0)
                };
                let s = if side > 0.0 { hi } else { lo };
                meet(p, d_in, c + nk * s, dk).map_or(0.0, |x| (x - f).max(0.0))
            })
        }
        _ => 0.0,
    };
    Some((left, right, core))
}

/// Distance along `a` from `p` to where the line `p + a s` meets `q + b r`.
fn meet(p: DVec2, a: DVec2, q: DVec2, b: DVec2) -> Option<f64> {
    let den = a.perp_dot(b);
    (den.abs() > 1e-9).then(|| (q - p).perp_dot(b) / den)
}

/// Mitre a wall arriving at `p` along `d_in` with one leaving `q` along
/// `d_out`: how far each face of the arriving wall runs past `p`.
fn miter(
    p: DVec2,
    d_in: DVec2,
    t: f64,
    q: DVec2,
    d_out: DVec2,
    t_other: f64,
) -> Option<(f64, f64)> {
    if d_in.perp_dot(d_out).abs() < 1e-6 {
        return None; // straight run: square ends already meet
    }
    let (n_in, n_out) = (d_in.perp(), d_out.perp());
    let left = meet(p + n_in * t, d_in, q + n_out * t_other, d_out)?;
    let right = meet(p - n_in * t, d_in, q - n_out * t_other, d_out)?;
    let limit = 4.0 * t.max(t_other) + p.distance(q);
    (left.abs() < limit && right.abs() < limit).then_some((left, right))
}

/// Butt a wall arriving at `p` along `d_in` against one leaving `q` along
/// `d_out`: how far each face runs past `p`, to the other's far face when
/// it runs `through`, else to its near face.
fn butt(
    p: DVec2,
    d_in: DVec2,
    t: f64,
    q: DVec2,
    d_out: DVec2,
    t_other: f64,
    through: bool,
) -> Option<(f64, f64)> {
    if d_in.perp_dot(d_out).abs() < 1e-6 {
        return None;
    }
    let (n_in, n_out) = (d_in.perp(), d_out.perp());
    // the side of the other wall this one comes from
    let side = if (-d_in).dot(n_out) > 0.0 { 1.0 } else { -1.0 };
    let face = q + n_out * (t_other * if through { -side } else { side });
    let left = meet(p + n_in * t, d_in, face, d_out)?;
    let right = meet(p - n_in * t, d_in, face, d_out)?;
    let limit = 4.0 * t.max(t_other) + p.distance(q);
    (left.abs() < limit && right.abs() < limit).then_some((left, right))
}

/// Where the core of `me` ends at its start or end (`at_end`) where its
/// core laps with `o`'s: the stronger on the far face of the other's core,
/// the other on its near face, as a line `u = a + b·s` along `me`. `None`
/// unless both are layered.
fn lap(
    me: &Joinable,
    o: &Joinable,
    p: DVec2,
    d_in: DVec2,
    at_end: bool,
    stronger: bool,
) -> Option<(f64, f64)> {
    let (Some((m0, m1)), Some((c0, c1))) = (me.core, o.core) else {
        return None;
    };
    let w = me.wall;
    let n = w.direction().perp();
    let (od, on) = (o.wall.direction(), o.wall.direction().perp());
    // how far along d_in from p the line `s` across me meets the face of
    // o's core at offset `c`
    let reach = |s: f64, c: f64| meet(p + n * s, d_in, o.wall.start + on * c, od);
    let mid = (m0 + m1) / 2.0;
    let (x0, x1) = (reach(mid, c0)?, reach(mid, c1)?);
    let face = if (x0 > x1) == stronger { c0 } else { c1 };
    let u = |s: f64| reach(s, face).map(|x| if at_end { w.length() + x } else { -x });
    let (u0, u1) = (u(m0)?, u(m1)?);
    if (m1 - m0).abs() < 1e-9 {
        return None;
    }
    let b = (u1 - u0) / (m1 - m0);
    Some((u0 - b * m0, b))
}

/// Trim a wall that ends at `p` on the body of wall `o` back to `o`'s
/// near face: the face extensions and the core's further run, and how far
/// `p` is from `o`'s centreline (the nearest host wins).
fn tee(p: DVec2, d_in: DVec2, me: &Joinable, o: &Joinable) -> Option<((f64, f64, f64), f64)> {
    let (w, ow) = (me.wall, o.wall);
    let t = w.thickness / 2.0;
    let d = ow.direction();
    let u = (p - ow.start).dot(d);
    let off = (p - ow.start).perp_dot(d).abs();
    // an end short of the face, or through it, by up to its own thickness still joins
    if u <= TOL || u >= ow.length() - TOL || off > ow.thickness / 2.0 + w.thickness + TOL {
        return None;
    }
    if d_in.perp_dot(d).abs() < 1e-6 {
        return None;
    }
    let n = d.perp();
    // the face on the side the joining wall comes from
    let side = if (-d_in).dot(n) > 0.0 { 1.0 } else { -1.0 };
    // the wall must come from beyond that face: one starting on or in `o`
    // and running away from it does not join it again at its far end (a
    // short thick wall drawn off a wall's end was cut back to a triangle)
    let other = if w.start.distance(p) <= w.end.distance(p) {
        w.end
    } else {
        w.start
    };
    if (other - ow.start).dot(n) * side <= ow.thickness / 2.0 + TOL {
        return None;
    }
    let face = ow.start + n * (ow.thickness / 2.0 * side);
    let n_in = d_in.perp();
    let left = meet(p + n_in * t, d_in, face, d)?;
    let right = meet(p - n_in * t, d_in, face, d)?;
    // layered into layered: the core runs on to the other's core
    let core = match (me.core, o.core) {
        (Some(_), Some((c0, c1))) => {
            let s = if side > 0.0 { c1 } else { c0 };
            let core_face = ow.start + n * s;
            meet(p, d_in, core_face, d)
                .zip(meet(p, d_in, face, d))
                .map_or(0.0, |(c, f)| (c - f).max(0.0))
        }
        _ => 0.0,
    };
    Some(((left, right, core), off))
}

/// The gap wall `o` leaves running through `me`, when the two cross: each
/// passes right through the other, both its ends well clear of the other
/// (an end closer than that makes a T or an L instead).
fn crossing_gap(me: &Joinable, o: &Joinable) -> Option<Gap> {
    let (w, ow) = (me.wall, o.wall);
    let (d, od) = (w.direction(), ow.direction());
    if d.perp_dot(od).abs() < 0.05 {
        return None;
    }
    // both ends of `a` on either side of `b`, further off than a T reaches
    let clear = |a: &Wall, b: &Wall| {
        let off = |p: DVec2| (p - b.start).perp_dot(b.direction());
        let (s0, s1) = (off(a.start), off(a.end));
        let reach = b.thickness / 2.0 + a.thickness + TOL;
        s0 * s1 < 0.0 && s0.abs() > reach && s1.abs() > reach
    };
    if !clear(w, ow) || !clear(ow, w) {
        return None;
    }
    let (n, on) = (d.perp(), od.perp());
    let (t, ot) = (w.thickness / 2.0, ow.thickness / 2.0);
    // where a line `s` across this wall meets one `so` across the other
    let u = |s: f64, so: f64| meet(w.start + n * s, d, ow.start + on * so, od);
    let mut lo = [0.0; 2];
    let mut hi = [0.0; 2];
    for (k, s) in [t, -t].into_iter().enumerate() {
        let (a, b) = (u(s, ot)?, u(s, -ot)?);
        lo[k] = a.min(b);
        hi[k] = a.max(b);
    }
    let len = w.length();
    if lo.iter().chain(&hi).any(|v| *v <= TOL || *v >= len - TOL) {
        return None;
    }
    // layered through layered: the core runs on to the other's core
    let core = match (me.core, o.core) {
        (Some(_), Some((c0, c1))) => {
            let (f0, f1) = (u(0.0, ot)?, u(0.0, -ot)?);
            let (k0, k1) = (u(0.0, c0)?, u(0.0, c1)?);
            [
                (k0.min(k1) - f0.min(f1)).max(0.0),
                (f0.max(f1) - k0.max(k1)).max(0.0),
            ]
        }
        _ => [0.0; 2],
    };
    Some(Gap {
        lo,
        hi,
        core,
        at: 0.0,
    })
}

// ---------------------------------------------------------------- following

/// Pipes stay joined: the end of another pipe that met a moved pipe's
/// end goes with it, stretching that pipe; a riser standing there moves
/// with it whole, and takes along what is joined to its other end.
fn follow_pipes(
    before: &Model,
    changed: &[Element],
    moving: &HashSet<ElementId>,
    out: &mut HashMap<ElementId, Element>,
    order: &mut Vec<ElementId>,
    dropped: &mut Vec<ElementId>,
) {
    use glam::DVec3;
    const NEAR: f64 = 0.002;
    let z = |level| before.level(level).map_or(0.0, |l| l.elevation);
    let world = |p: &crate::mep::Pipe| {
        let up = DVec3::Z * z(p.level);
        [p.start + up, p.end + up]
    };
    let pipes: Vec<(ElementId, &crate::mep::Pipe)> = before
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::Pipe(p) => Some((e.id, p)),
            _ => None,
        })
        .collect();
    // the ends that moved: where one was, and by how much it went
    let mut queue: Vec<(DVec3, DVec3)> = vec![];
    let mut done: HashSet<ElementId> = moving.clone();
    for c in changed {
        let (Some(old), ElementKind::Pipe(new)) = (before.get(c.id), &c.kind) else {
            continue;
        };
        let ElementKind::Pipe(old) = &old.kind else {
            continue;
        };
        for (was, now) in world(old).into_iter().zip(world(new)) {
            if was.distance(now) > 1e-9 {
                queue.push((was, now - was));
            }
        }
    }
    while let Some((was, delta)) = queue.pop() {
        for (id, p) in &pipes {
            if done.contains(id) {
                continue;
            }
            let ends = world(p);
            let Some(i) = ends.iter().position(|q| q.distance(was) < NEAR) else {
                continue;
            };
            let mut now = (*p).clone();
            let upright = p.start.truncate().distance(p.end.truncate()) < 1e-6;
            let across = delta.truncate().extend(0.0);
            if upright && across.length() > 1e-9 {
                // a riser stays upright: it goes along, its joined end
                // rising or dropping with what it is joined to
                now.start += across;
                now.end += across;
                queue.push((ends[1 - i], across));
                done.insert(*id);
                if i == 0 {
                    now.start.z += delta.z;
                } else {
                    now.end.z += delta.z;
                }
            } else if i == 0 {
                now.start += delta;
            } else {
                now.end += delta;
            }
            // its ends brought onto one another: it is no longer wanted
            if now.length() < 0.005 && p.length() >= 0.005 && !dropped.contains(id) {
                dropped.push(*id);
                done.insert(*id);
                continue;
            }
            if now.validate().is_err() || now.length() < 0.005 {
                continue;
            }
            let Some(e) = before.get(*id) else { continue };
            let e = out.entry(*id).or_insert_with(|| e.clone());
            if let ElementKind::Pipe(x) = &mut e.kind {
                // one stretched from both ends keeps both
                if done.contains(id) {
                    *x = now;
                } else if i == 0 {
                    x.start = now.start;
                } else {
                    x.end = now.end;
                }
            }
            if !order.contains(id) {
                order.push(*id);
            }
        }
    }
}

/// Drains keep their fall where their pipes are moved in plan (George
/// 2026-12-10: "keď posúvam jednu vetvu, nedrží mi to spád"): a lying
/// sloped drain pipe stretched or shortened by a move keeps its slope.
/// Where a pipe's end moves on its own (a grip), the pipe the water
/// leaves by sets the point's height from its own lower end; the pipes
/// the water comes from keep theirs by rising or dropping whole up to
/// the stacks, whose upright pipes take up the difference. Where a moved
/// pipe brings the point along, its height stays and the pipes upstream
/// follow the same way.
fn keep_falls(
    before: &Model,
    changed: &mut [Element],
    out: &mut HashMap<ElementId, Element>,
    order: &mut Vec<ElementId>,
) {
    use crate::mep::{Pipe, SystemKind};
    use glam::DVec3;
    const NEAR: f64 = 0.002;
    let drain = |p: &Pipe| matches!(p.kind(), SystemKind::Sanitary | SystemKind::Storm);
    let lift = |level| DVec3::Z * before.level(level).map_or(0.0, |l| l.elevation);
    // every drain pipe now: (id, before, now)
    let mut now: Vec<(ElementId, Pipe, Pipe)> = vec![];
    for e in before.iter() {
        let ElementKind::Pipe(old) = &e.kind else {
            continue;
        };
        if !drain(old) {
            continue;
        }
        let cur = changed
            .iter()
            .find(|c| c.id == e.id)
            .or_else(|| out.get(&e.id))
            .and_then(|c| match &c.kind {
                ElementKind::Pipe(p) => Some(p.clone()),
                _ => None,
            })
            .unwrap_or_else(|| old.clone());
        now.push((e.id, old.clone(), cur));
    }
    let world = |p: &Pipe| {
        let up = lift(p.level);
        [p.start + up, p.end + up]
    };
    let plan = |p: &Pipe| p.start.truncate().distance(p.end.truncate());
    let upright = |p: &Pipe| plan(p) < 1e-6;
    // a lying sloped pipe's fall per metre of plan, before
    let fall = |p: &Pipe| {
        let l = plan(p);
        (l > 1e-6).then(|| (p.start.z - p.end.z).abs() / l)
    };
    // a pipe whose ends both went the same way in plan: moved whole
    let rigid = |old: &Pipe, cur: &Pipe| {
        let (a, b) = (world(old), world(cur));
        let (da, db) = (b[0] - a[0], b[1] - a[1]);
        da.truncate().length() > 1e-9 && da.truncate().distance(db.truncate()) < 1e-6
    };
    // the points that went somewhere else in plan: where each was, where it is
    let mut moved: Vec<(DVec3, DVec3)> = vec![];
    for (_, old, cur) in &now {
        for (a, b) in world(old).into_iter().zip(world(cur)) {
            if a.truncate().distance(b.truncate()) > 1e-6
                && !moved.iter().any(|m| m.1.distance(b) < NEAR)
            {
                moved.push((a, b));
            }
        }
    }
    let mut touched: HashSet<usize> = HashSet::new();
    // raise or drop the end of pipe `k` at `at` by `dz`
    fn shift(now: &mut [(ElementId, Pipe, Pipe)], k: usize, start: bool, dz: f64) {
        let p = &mut now[k].2;
        if start {
            p.start.z += dz;
        } else {
            p.end.z += dz;
        }
    }
    // the pipes the water comes from at `at` (all but `from`), shifted
    // up or down by `dz` whole, on up to the stacks
    fn upstream(
        now: &mut [(ElementId, Pipe, Pipe)],
        lift: &dyn Fn(ElementId) -> DVec3,
        at: DVec3,
        dz: f64,
        seen: &mut HashSet<usize>,
        touched: &mut HashSet<usize>,
    ) {
        let world = |k: usize, now: &[(ElementId, Pipe, Pipe)]| {
            let up = lift(now[k].2.level);
            [now[k].2.start + up, now[k].2.end + up]
        };
        for k in 0..now.len() {
            if seen.contains(&k) {
                continue;
            }
            let w = world(k, now);
            let Some(i) = w.iter().position(|q| q.distance(at) < 0.002) else {
                continue;
            };
            seen.insert(k);
            touched.insert(k);
            let p = &now[k].2;
            if p.start.truncate().distance(p.end.truncate()) < 1e-6 {
                // a stack's upright pipe takes it up
                shift(now, k, i == 0, dz);
                continue;
            }
            // a pipe going on up: whole, and on from its upper end
            let other = w[1 - i];
            if other.z > at.z - 1e-9 {
                shift(now, k, true, dz);
                shift(now, k, false, dz);
                upstream(now, lift, other, dz, seen, touched);
            } else {
                shift(now, k, i == 0, dz);
            }
        }
    }
    let levels: HashMap<ElementId, f64> =
        before.levels().map(|(e, l)| (e.id, l.elevation)).collect();
    let lift_id = |level: ElementId| DVec3::Z * levels.get(&level).copied().unwrap_or(0.0);
    // a route moved up or down whole (George 2026-12-12: "posunúť
    // výškovo ... aby zostalo všetko napojené"): the lying pipes draining
    // into it keep their fall, rising or dropping whole on up to the
    // stacks, whose upright pipes take it up; the pipe it drains into
    // stretches, as before
    let selected: HashSet<ElementId> = changed.iter().map(|c| c.id).collect();
    let mut lifted: Vec<(DVec3, f64)> = vec![];
    for (id, old, cur) in &now {
        if !selected.contains(id) {
            continue;
        }
        let (a, b) = (world(old), world(cur));
        let (da, db) = (b[0] - a[0], b[1] - a[1]);
        if da.truncate().length() > 1e-6 || da.distance(db) > 1e-6 || da.z.abs() < 1e-9 {
            continue;
        }
        for q in b {
            if !lifted.iter().any(|l| l.0.distance(q) < NEAR) {
                lifted.push((q, da.z));
            }
        }
    }
    for (here, dz) in lifted {
        let was = here - DVec3::Z * dz;
        let mut seen: HashSet<usize> = (0..now.len())
            .filter(|&k| selected.contains(&now[k].0))
            .collect();
        for k in 0..now.len() {
            if seen.contains(&k) || upright(&now[k].1) || fall(&now[k].1).is_none() {
                continue;
            }
            let w = world(&now[k].2);
            let Some(i) = w.iter().position(|q| q.distance(here) < NEAR) else {
                continue;
            };
            let far = w[1 - i];
            // the water comes from it: its other end higher
            if far.z < was.z - 1e-9 {
                continue;
            }
            seen.insert(k);
            touched.insert(k);
            shift(&mut now, k, i == 1, dz);
            upstream(&mut now, &lift_id, far, dz, &mut seen, &mut touched);
        }
    }
    for (was, here) in moved {
        // the pipes at the point now: (index, which end, its far end now)
        let at: Vec<(usize, bool, DVec3)> = (0..now.len())
            .filter_map(|k| {
                let w = world(&now[k].2);
                let i = w.iter().position(|q| q.distance(here) < NEAR)?;
                Some((k, i == 0, w[1 - i]))
            })
            .collect();
        let stretched: Vec<bool> = now
            .iter()
            .map(|(_, old, cur)| {
                !upright(old) && !rigid(old, cur) && (plan(old) - plan(cur)).abs() > 1e-6
            })
            .collect();
        let stretched = |k: usize| stretched[k];
        let whole = at.iter().any(|(k, _, _)| rigid(&now[*k].1, &now[*k].2));
        // a pipe's free lower end drawn out or in by its grip: the end
        // itself takes the height that keeps the fall, its upper end and
        // what drains into it staying (George 2026-12-11: "pri ťahaní za
        // bod by sa mal držať spád")
        if let [(k, start, far)] = at.as_slice() {
            if !whole && stretched(*k) && far.z > was.z - 1e-9 {
                if let Some(s) = fall(&now[*k].1) {
                    let dz = far.z - s * plan(&now[*k].2) - here.z;
                    if dz.abs() > 1e-9 {
                        shift(&mut now, *k, *start, dz);
                        touched.insert(*k);
                    }
                    continue;
                }
            }
        }
        let mut seen: HashSet<usize> = at.iter().map(|x| x.0).collect();
        let mut z = here.z;
        if !whole {
            // the pipe the water leaves by: its other end lower, as it was
            let down = at.iter().find(|(k, _, far)| {
                stretched(*k) && far.z < was.z - 1e-9 && fall(&now[*k].1).is_some()
            });
            if let Some(&(k, _, far)) = down {
                let s = fall(&now[k].1).unwrap_or(0.0);
                z = far.z + s * plan(&now[k].2);
                let dz = z - here.z;
                if dz.abs() > 1e-9 {
                    for &(j, start, _) in &at {
                        shift(&mut now, j, start, dz);
                        touched.insert(j);
                    }
                }
            }
        }
        // the pipes the water comes from keep their fall: their upper end
        // and what comes into it rise or drop
        for &(k, start, far) in &at {
            if !stretched(k) || far.z < was.z - 1e-9 {
                continue;
            }
            let Some(s) = fall(&now[k].1) else { continue };
            let want = z + s * plan(&now[k].2);
            let dz = want - far.z;
            if dz.abs() < 1e-9 {
                continue;
            }
            shift(&mut now, k, !start, dz);
            touched.insert(k);
            upstream(&mut now, &lift_id, far, dz, &mut seen, &mut touched);
        }
    }
    for k in touched {
        let (id, old, cur) = &now[k];
        if cur == old || cur.validate().is_err() {
            continue;
        }
        if let Some(c) = changed.iter_mut().find(|c| c.id == *id) {
            if let ElementKind::Pipe(p) = &mut c.kind {
                *p = cur.clone();
            }
            continue;
        }
        let Some(e) = before.get(*id) else { continue };
        let e = out.entry(*id).or_insert_with(|| e.clone());
        if let ElementKind::Pipe(p) = &mut e.kind {
            *p = cur.clone();
        }
        if !order.contains(id) {
            order.push(*id);
        }
    }
}

/// The other walls that follow when `changed` replace their originals in
/// `before` (moved, turned, stretched): ends that met a moved wall's end
/// go with it, ends on a moved wall's body slide along their own wall to
/// stay on it, and a wall moved bodily keeps its ends on the walls they
/// sat on. Doors and windows in a wall whose start moves stay where they
/// were. Changes `changed` in place and returns the other elements that
/// change, as (before, after).
pub fn follow(before: &Model, changed: &mut [Element]) -> Vec<(Element, Element)> {
    follow_dropping(before, changed).0
}

/// [`follow`], and the pipes that would be left with no length by
/// following (a vertical piece whose ends a height moved onto one
/// another: George 2026-12-10, a 2 cm stub left standing on a drain's
/// tee "akoby stupacka"): they are to be deleted.
pub fn follow_dropping(
    before: &Model,
    changed: &mut [Element],
) -> (Vec<(Element, Element)>, Vec<ElementId>) {
    let moving: HashSet<ElementId> = changed.iter().map(|e| e.id).collect();
    let walls = joinables(before);
    let mut out: HashMap<ElementId, Element> = HashMap::new();
    let mut order: Vec<ElementId> = vec![];
    for c in changed.iter_mut() {
        let (Some(old), ElementKind::Wall(nw)) = (before.get(c.id), &mut c.kind) else {
            continue;
        };
        let ElementKind::Wall(ow) = &old.kind else {
            continue;
        };
        let Some(me) = walls.iter().find(|j| j.id == old.id) else {
            continue;
        };
        let rigid = (nw.start - ow.start).distance(nw.end - ow.end) < 1e-9;
        for at_end in [false, true] {
            let (p_old, other_old) = if at_end {
                (ow.end, ow.start)
            } else {
                (ow.start, ow.end)
            };
            let p_new = if at_end { nw.end } else { nw.start };
            let d_in = (p_old - other_old).normalize_or_zero();
            // an end whose join is disallowed takes nothing along
            if ow.disallow_join[usize::from(at_end)] {
                continue;
            }
            // what this end was joined to, before
            let corner = meeting(&walls, me, p_old, d_in);
            if p_old.distance(p_new) > 1e-9 {
                for (o, d_out) in &corner {
                    // which of its ends met this one
                    let (wall, oe) = (o.id, *d_out == -o.wall.direction());
                    if moving.contains(&wall) {
                        continue;
                    }
                    // a wall lying exactly on this one (its copy, or a
                    // copy left behind) is not joined to it (MU25)
                    let on_me = (o.wall.start.distance(ow.start) < 1e-6
                        && o.wall.end.distance(ow.end) < 1e-6)
                        || (o.wall.start.distance(ow.end) < 1e-6
                            && o.wall.end.distance(ow.start) < 1e-6);
                    if on_me {
                        continue;
                    }
                    let delta = p_new - p_old;
                    let e = out
                        .entry(wall)
                        .or_insert_with(|| before.get(wall).cloned().expect("a joined wall"));
                    if !order.contains(&wall) {
                        order.push(wall);
                    }
                    if let ElementKind::Wall(o) = &mut e.kind {
                        if oe {
                            o.end += delta;
                        } else {
                            o.start += delta;
                        }
                    }
                }
            }
            // a wall moved bodily keeps a T end on the wall it sat on
            if rigid && corner.is_empty() && p_old.distance(p_new) > 1e-9 {
                let host = walls
                    .iter()
                    .filter(|o| o.id != me.id && o.wall.level == ow.level)
                    .filter_map(|o| tee(p_old, d_in, me, o).map(|(_, off)| (o, off)))
                    .min_by(|a, b| a.1.total_cmp(&b.1))
                    .map(|(o, _)| o);
                if let Some(host) = host.filter(|h| !moving.contains(&h.id)) {
                    let d_new =
                        (p_new - if at_end { nw.start } else { nw.end }).normalize_or_zero();
                    if let Some(q) = slide_onto(p_old, p_new, d_new, host.wall, host.wall) {
                        if at_end {
                            nw.end = q;
                        } else {
                            nw.start = q;
                        }
                    }
                }
            }
        }
        // ends of other walls on this one's body slide along to stay on it
        for o in walls
            .iter()
            .filter(|o| o.id != me.id && o.wall.level == ow.level)
        {
            if moving.contains(&o.id) {
                continue;
            }
            for oe in [false, true] {
                if o.wall.disallow_join[usize::from(oe)] {
                    continue;
                }
                let (q, q_other) = if oe {
                    (o.wall.end, o.wall.start)
                } else {
                    (o.wall.start, o.wall.end)
                };
                let d_q = (q - q_other).normalize_or_zero();
                if !meeting(&walls, o, q, d_q).is_empty() || tee(q, d_q, o, me).is_none() {
                    continue;
                }
                // the nearest host must be this wall
                let nearest = walls
                    .iter()
                    .filter(|h| h.id != o.id && h.wall.level == o.wall.level)
                    .filter_map(|h| tee(q, d_q, o, h).map(|(_, off)| (h.id, off)))
                    .min_by(|a, b| a.1.total_cmp(&b.1))
                    .map(|(h, _)| h);
                if nearest != Some(me.id) {
                    continue;
                }
                let current = out
                    .get(&o.id)
                    .and_then(|e| match &e.kind {
                        ElementKind::Wall(w) => Some(if oe { w.end } else { w.start }),
                        _ => None,
                    })
                    .unwrap_or(q);
                let Some(nq) = slide_onto(q, current, d_q, ow, nw) else {
                    continue;
                };
                let e = out
                    .entry(o.id)
                    .or_insert_with(|| before.get(o.id).cloned().expect("a joined wall"));
                if !order.contains(&o.id) {
                    order.push(o.id);
                }
                if let ElementKind::Wall(w) = &mut e.kind {
                    if oe {
                        w.end = nq;
                    } else {
                        w.start = nq;
                    }
                }
            }
        }
    }
    let mut dropped = vec![];
    follow_pipes(before, changed, &moving, &mut out, &mut order, &mut dropped);
    keep_falls(before, changed, &mut out, &mut order);
    for id in &dropped {
        out.remove(id);
    }
    let mut result = vec![];
    for id in order {
        let (Some(b), Some(mut a)) = (before.get(id), out.remove(&id)) else {
            continue;
        };
        if let ElementKind::Wall(w) = &a.kind {
            if w.length() < 0.05 || a == *b {
                continue;
            }
        }
        // its doors and windows stay where they were along it
        if let (ElementKind::Wall(ob), ElementKind::Wall(oa)) = (&b.kind, &mut a.kind) {
            let shift = (oa.start - ob.start).dot(oa.direction());
            if shift.abs() > 1e-9 {
                for d in before.dependents(id) {
                    let Some(de) = before.get(d) else { continue };
                    let ElementKind::Opening(op) = &de.kind else {
                        continue;
                    };
                    let mut na = de.clone();
                    if let ElementKind::Opening(nop) = &mut na.kind {
                        let max = (oa.length() - op.width).max(0.0);
                        nop.offset = (op.offset - shift).clamp(0.0, max);
                    }
                    if na != *de {
                        result.push((de.clone(), na));
                    }
                }
            }
        }
        result.insert(0, (b.clone(), a));
    }
    (result, dropped)
}

/// An end that sat at `p_old`, `off` across `host_old`, slid along its own
/// line (through `p_now` along `dir`) to sit as far across `host_new`.
/// `None` when the line runs along the host or leaves its body.
fn slide_onto(
    p_old: DVec2,
    p_now: DVec2,
    dir: DVec2,
    host_old: &Wall,
    host_new: &Wall,
) -> Option<DVec2> {
    let off = (p_old - host_old.start).perp_dot(host_old.direction());
    let d = host_new.direction();
    // the line along the new host, `off` across it
    let line = host_new.start + d.perp() * -off;
    let s = meet(p_now, dir, line, d)?;
    let q = p_now + dir * s;
    let u = (q - host_new.start).dot(d);
    (u > TOL && u < host_new.length() - TOL && s.abs() < 50.0).then_some(q)
}

/// Where each joined wall end should sit (George 2026-12-12: a wall's end
/// point sometimes lay a few millimetres off the wall it joins, the join
/// hiding it, and the length, temporary dimensions and grips read wrong):
/// at an L corner, where the two walls' location lines cross; at a T, on
/// the line of the wall met that is nearest (a face, a core face, a layer
/// boundary or the centreline), moved along the wall's own direction. The
/// walls keep their direction and what the joins draw does not change; the
/// doors, windows and dimension points on a wall whose start or end moved
/// stay where they were. With `only`, just the walls named and the walls
/// joined to them are looked at.
pub fn ends_onto_joins(model: &Model, only: Option<&HashSet<ElementId>>) -> crate::Transaction {
    let mut tx = crate::Transaction::new("Wall ends onto the walls they join");
    let walls = joinables(model);
    let rules = rules(model);
    let wanted = |a: ElementId, b: ElementId| only.is_none_or(|o| o.contains(&a) || o.contains(&b));
    let loc = |w: &Wall| crate::walls::location_line(model, w);
    // the new location-line end points, (start, end)
    let mut moved: Vec<(ElementId, [Option<DVec2>; 2])> = vec![];
    for me in &walls {
        let w = me.wall;
        if w.is_arc() {
            continue;
        }
        let d = w.direction();
        let (la, lb) = loc(w);
        let mut ends = [None, None];
        for at_end in [false, true] {
            if w.disallow_join[usize::from(at_end)] {
                continue;
            }
            let (p, other) = if at_end {
                (w.end, w.start)
            } else {
                (w.start, w.end)
            };
            let d_in = (p - other).normalize();
            let here = if at_end { lb } else { la };
            let target = match meeting(&walls, me, p, d_in).as_slice() {
                [(o, _)] => {
                    if o.wall.is_arc() || !wanted(me.id, o.id) {
                        continue;
                    }
                    let rule = rules.iter().find(|r| r.joins(me.id, o.id));
                    if rule.is_some_and(|r| !r.cleanup) {
                        continue;
                    }
                    if rule.is_none()
                        && (continues_past(&walls, me, o, p, d_in)
                            || steps_on(&walls, me, o, p, d_in).is_some())
                    {
                        continue;
                    }
                    // where the two location lines cross
                    let (oa, ob) = loc(o.wall);
                    let Some(t) = meet(here, d, oa, ob - oa) else {
                        continue;
                    };
                    let x = here + d * t;
                    let reach = w.thickness.max(o.wall.thickness);
                    if x.distance(here) > reach {
                        continue;
                    }
                    x
                }
                [] => {
                    let Some(o) = walls
                        .iter()
                        .filter(|o| o.id != me.id && o.wall.level == w.level && !o.wall.is_arc())
                        .filter_map(|o| tee(p, d_in, me, o).map(|(_, off)| (o, off)))
                        .min_by(|a, b| a.1.total_cmp(&b.1))
                        .map(|(o, _)| o)
                    else {
                        continue;
                    };
                    if !wanted(me.id, o.id) {
                        continue;
                    }
                    let n = o.wall.direction().perp();
                    let k = d.dot(n);
                    if k.abs() < 1e-6 {
                        continue;
                    }
                    // across the wall met, from its centreline
                    let s = (here - o.wall.start).dot(n);
                    let Some(line) = crate::walls::dimension_lines(model, o.wall)
                        .into_iter()
                        .map(|(_, off)| off)
                        .min_by(|a, b| (a - s).abs().total_cmp(&(b - s).abs()))
                    else {
                        continue;
                    };
                    here + d * ((line - s) / k)
                }
                _ => continue,
            };
            if target.distance(here) > 1e-9 {
                ends[usize::from(at_end)] = Some(target);
            }
        }
        if ends.iter().any(Option::is_some) {
            moved.push((me.id, ends));
        }
    }
    // (id, how far its start and its end moved along it)
    let mut shifts: Vec<(ElementId, f64, f64)> = vec![];
    for (id, [s, e]) in moved {
        let Some(el) = model.get(id) else { continue };
        let ElementKind::Wall(w) = &el.kind else {
            continue;
        };
        // a locked wall stays as it is (crate::lock)
        if el.locked {
            continue;
        }
        let (la, lb) = loc(w);
        let (a, b) = (s.unwrap_or(la), e.unwrap_or(lb));
        let d = w.direction();
        // never turned round nor left without length
        if (b - a).dot(d) < 0.05 {
            continue;
        }
        let mut now = el.clone();
        if let ElementKind::Wall(nw) = &mut now.kind {
            crate::walls::set_location_line(model, nw, a, b);
            shifts.push((id, (a - la).dot(d), (b - lb).dot(d)));
        }
        tx = tx.replace(el.clone(), now);
    }
    if shifts.is_empty() {
        return tx;
    }
    // what is placed along a wall from its start (or end) stays put
    let shift_of = |h: Option<ElementId>| h.and_then(|h| shifts.iter().find(|x| x.0 == h));
    for e in model.iter() {
        let mut now = e.clone();
        match &mut now.kind {
            ElementKind::Opening(o) => {
                if let Some(&(_, ds, _)) = shift_of(Some(o.host)) {
                    o.offset -= ds;
                }
            }
            ElementKind::Dimension(dim) => {
                for p in dim.points_mut() {
                    let Some(&(_, ds, de)) = shift_of(p.host) else {
                        continue;
                    };
                    if let Some(b) = &mut p.body {
                        b.x -= ds;
                    } else {
                        p.local.x -= if p.from_end { de } else { ds };
                    }
                }
                if let Some(p) = dim.center.as_mut() {
                    if let Some(&(_, ds, de)) = shift_of(p.host) {
                        if let Some(b) = &mut p.body {
                            b.x -= ds;
                        } else {
                            p.local.x -= if p.from_end { de } else { ds };
                        }
                    }
                }
            }
            _ => continue,
        }
        if now != *e {
            tx = tx.replace(e.clone(), now);
        }
    }
    tx
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Element, Level, Transaction};

    #[test]
    fn pipes_joined_to_a_moved_pipe_stay_joined() {
        use glam::DVec3;
        let mut m = Model::new();
        let level = Element::new(
            "L",
            ElementKind::Level(Level {
                elevation: 0.0,
                height: 3.0,
            }),
        );
        let l = level.id;
        let pipe = |a: DVec3, b: DVec3| {
            Element::new(
                "Pipe",
                ElementKind::Pipe(crate::mep::Pipe {
                    level: l,
                    system: "SV".into(),
                    start: a,
                    end: b,
                    pipe_type: "HERZ".into(),
                    nominal_mm: 16.0,
                    outer_mm: 16.0,
                    inner_mm: 12.0,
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
        // a run, the run it turns into, a drop at its far end and the
        // pipe that leads on from the drop's foot
        let run = pipe(DVec3::new(0.0, 0.0, 1.0), DVec3::new(2.0, 0.0, 1.0));
        let side = pipe(DVec3::new(0.0, 0.0, 1.0), DVec3::new(0.0, 3.0, 1.0));
        let drop = pipe(DVec3::new(2.0, 0.0, 1.0), DVec3::new(2.0, 0.0, 0.0));
        let on = pipe(DVec3::new(2.0, 0.0, 0.0), DVec3::new(5.0, 0.0, 0.0));
        Transaction::new("t")
            .insert(level)
            .insert(run.clone())
            .insert(side.clone())
            .insert(drop.clone())
            .insert(on.clone())
            .apply(&mut m)
            .unwrap();
        let mut moved = run.clone();
        if let ElementKind::Pipe(p) = &mut moved.kind {
            p.start.y += 0.5;
            p.end.y += 0.5;
        }
        let mut changed = [moved];
        let after = follow(&m, &mut changed);
        let end = |id| {
            after
                .iter()
                .find_map(|(_, a)| match &a.kind {
                    ElementKind::Pipe(p) if a.id == id => Some((p.start, p.end)),
                    _ => None,
                })
                .unwrap()
        };
        // the side run stretches to it
        assert_eq!(
            end(side.id),
            (DVec3::new(0.0, 0.5, 1.0), DVec3::new(0.0, 3.0, 1.0))
        );
        // the drop goes along upright, and the pipe at its foot after it
        assert_eq!(
            end(drop.id),
            (DVec3::new(2.0, 0.5, 1.0), DVec3::new(2.0, 0.5, 0.0))
        );
        assert_eq!(
            end(on.id),
            (DVec3::new(2.0, 0.5, 0.0), DVec3::new(5.0, 0.0, 0.0))
        );
    }

    #[test]
    fn a_vertical_piece_whose_ends_a_height_brings_together_goes() {
        // George 2026-12-10: a branch joined 2 cm under a collector by a
        // piece up; the collector's point then lowered onto the branch
        use glam::DVec3;
        let mut m = Model::new();
        let level = Element::new(
            "L",
            ElementKind::Level(Level {
                elevation: 0.0,
                height: 3.0,
            }),
        );
        let l = level.id;
        let pipe = |a: DVec3, b: DVec3| {
            Element::new(
                "Pipe",
                ElementKind::Pipe(crate::mep::Pipe {
                    level: l,
                    system: "K".into(),
                    start: a,
                    end: b,
                    pipe_type: "KG".into(),
                    nominal_mm: 100.0,
                    outer_mm: 110.0,
                    inner_mm: 103.6,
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
        let node = DVec3::new(0.0, 0.0, -0.639);
        let low = DVec3::new(0.0, 0.0, -0.661);
        let upper = pipe(DVec3::new(-1.0, 1.0, -0.6), node);
        let lower = pipe(node, DVec3::new(1.0, -1.0, -0.7));
        let stub = pipe(low, node);
        let branch = pipe(DVec3::new(3.0, 0.0, -0.6), low);
        Transaction::new("t")
            .insert(level)
            .insert(upper.clone())
            .insert(lower.clone())
            .insert(stub.clone())
            .insert(branch.clone())
            .apply(&mut m)
            .unwrap();
        let mut moved = upper.clone();
        if let ElementKind::Pipe(p) = &mut moved.kind {
            p.end = low;
        }
        let mut changed = [moved];
        let (after, dropped) = follow_dropping(&m, &mut changed);
        assert_eq!(dropped, vec![stub.id]);
        assert!(after.iter().all(|(b, _)| b.id != stub.id));
        // the collector's lower part comes down with it
        assert!(after
            .iter()
            .any(|(_, a)| a.id == lower.id
                && matches!(&a.kind, ElementKind::Pipe(p) if p.start == low)));
    }

    #[test]
    fn a_drains_free_lower_end_dragged_keeps_its_fall() {
        // George 2026-12-11: "pri ťahaní za bod by sa mal držať spád";
        // its upper end, and what drains into it, stay
        use glam::DVec3;
        let mut m = Model::new();
        let level = Element::new(
            "L",
            ElementKind::Level(Level {
                elevation: 0.0,
                height: 3.0,
            }),
        );
        let l = level.id;
        let pipe = |a: [f64; 3], b: [f64; 3]| {
            Element::new(
                "Pipe",
                ElementKind::Pipe(crate::mep::Pipe {
                    level: l,
                    system: "K".into(),
                    start: DVec3::from_array(a),
                    end: DVec3::from_array(b),
                    pipe_type: "WAS".into(),
                    nominal_mm: 50.0,
                    outer_mm: 50.0,
                    inner_mm: 44.0,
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
        // a branch 1 m at 2 % into a run 2 m at 3 %, its lower end free
        let up = pipe([0.0, 0.0, 0.52], [1.0, 0.0, 0.5]);
        let run = pipe([1.0, 0.0, 0.5], [3.0, 0.0, 0.44]);
        Transaction::new("t")
            .insert(level)
            .insert(up.clone())
            .insert(run.clone())
            .apply(&mut m)
            .unwrap();
        // its free end drawn out 1 m, at its height as the grip leaves it
        let mut moved = run.clone();
        if let ElementKind::Pipe(p) = &mut moved.kind {
            p.end.x = 4.0;
        }
        let mut changed = [moved];
        let after = follow(&m, &mut changed);
        let ElementKind::Pipe(p) = &changed[0].kind else {
            panic!()
        };
        assert!((p.start.z - 0.5).abs() < 1e-9, "{p:?}");
        assert!((p.end.z - 0.41).abs() < 1e-9, "{p:?}");
        assert!(after.iter().all(|(b, _)| b.id != up.id), "{after:?}");
        // the branch's free upper end drawn out 1 m: it rises by its fall,
        // its lower end and the run stay
        let mut moved = up.clone();
        if let ElementKind::Pipe(p) = &mut moved.kind {
            p.start.x = -1.0;
        }
        let mut changed = [moved];
        let after = follow(&m, &mut changed);
        let ElementKind::Pipe(p) = &changed[0].kind else {
            panic!()
        };
        assert!((p.start.z - 0.54).abs() < 1e-9, "{p:?}");
        assert!((p.end.z - 0.5).abs() < 1e-9, "{p:?}");
        assert!(after.iter().all(|(b, _)| b.id != run.id), "{after:?}");
    }

    #[test]
    fn a_drain_moved_in_plan_keeps_its_fall() {
        // George 2026-12-10: the bend after a stack's foot moved, its
        // pipes kept 2 % and 1 % no more
        use glam::DVec3;
        let mut m = Model::new();
        let level = Element::new(
            "L",
            ElementKind::Level(Level {
                elevation: -1.3,
                height: 1.3,
            }),
        );
        let l = level.id;
        let pipe = |a: [f64; 3], b: [f64; 3]| {
            Element::new(
                "Pipe",
                ElementKind::Pipe(crate::mep::Pipe {
                    level: l,
                    system: "K".into(),
                    start: DVec3::from_array(a),
                    end: DVec3::from_array(b),
                    pipe_type: "KG".into(),
                    nominal_mm: 100.0,
                    outer_mm: 110.0,
                    inner_mm: 103.6,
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
        // a stack down to its foot, 0,5 m at 2 % to a bend, 4 m at 1 %
        let stack = pipe([0.0, 0.0, 1.5], [0.0, 0.0, 0.7]);
        let a = pipe([0.0, 0.0, 0.7], [0.5, 0.0, 0.69]);
        let b = pipe([0.5, 0.0, 0.69], [4.5, 0.0, 0.65]);
        let tail = pipe([4.5, 0.0, 0.65], [4.5, 5.0, 0.55]);
        Transaction::new("t")
            .insert(level)
            .insert(stack.clone())
            .insert(a.clone())
            .insert(b.clone())
            .insert(tail.clone())
            .apply(&mut m)
            .unwrap();
        let get = |after: &[(Element, Element)], changed: &[Element], id| {
            changed
                .iter()
                .chain(after.iter().map(|(_, a)| a))
                .find_map(|e| match &e.kind {
                    ElementKind::Pipe(p) if e.id == id => Some(p.clone()),
                    _ => None,
                })
        };
        let slope = |p: &crate::mep::Pipe| {
            (p.start.z - p.end.z).abs() / p.start.truncate().distance(p.end.truncate())
        };
        // the bend's grip on the first pipe dragged 0,7 m on
        let mut moved = a.clone();
        if let ElementKind::Pipe(p) = &mut moved.kind {
            p.end.x = 1.2;
        }
        let mut changed = [moved];
        let after = follow(&m, &mut changed);
        let (pa, pb) = (
            get(&after, &changed, a.id).unwrap(),
            get(&after, &changed, b.id).unwrap(),
        );
        assert!((slope(&pa) - 0.02).abs() < 1e-9, "{pa:?}");
        assert!((slope(&pb) - 0.01).abs() < 1e-9, "{pb:?}");
        assert!(pa.end.distance(pb.start) < 1e-9);
        // the far end of the run stays; the stack's foot takes it up
        assert!((pb.end.z - 0.65).abs() < 1e-9);
        let ps = get(&after, &changed, stack.id).unwrap();
        assert!((ps.end.z - pa.start.z).abs() < 1e-9 && (ps.start.z - 1.5).abs() < 1e-9);
        assert!((pa.start.z - (0.683 + 0.024)).abs() < 1e-9, "{pa:?}");
        // the 4 m run moved 0,5 m aside whole: the pipe into it and the
        // one out of it keep theirs
        let mut moved = b.clone();
        if let ElementKind::Pipe(p) = &mut moved.kind {
            p.start.y += 0.5;
            p.end.y += 0.5;
        }
        let mut changed = [moved];
        let after = follow(&m, &mut changed);
        let pa = get(&after, &changed, a.id).unwrap();
        assert!((slope(&pa) - 0.02).abs() < 1e-9, "{pa:?}");
        assert!((pa.end.z - 0.69).abs() < 1e-9, "{pa:?}");
        // the 4 m run moved up and down whole (George 2026-12-12): the
        // pipe into it goes along whole, keeping 2 %, the stack's foot
        // takes it up; the pipe out of it stretches
        for dz in [0.1, -0.1] {
            let mut moved = b.clone();
            if let ElementKind::Pipe(p) = &mut moved.kind {
                p.start.z += dz;
                p.end.z += dz;
            }
            let mut changed = [moved];
            let after = follow(&m, &mut changed);
            let pa = get(&after, &changed, a.id).unwrap();
            assert!((slope(&pa) - 0.02).abs() < 1e-9, "{dz} {pa:?}");
            assert!((pa.end.z - (0.69 + dz)).abs() < 1e-9, "{dz} {pa:?}");
            let ps = get(&after, &changed, stack.id).unwrap();
            assert!((ps.end.z - (0.7 + dz)).abs() < 1e-9 && (ps.start.z - 1.5).abs() < 1e-9);
            let pt = get(&after, &changed, tail.id).unwrap();
            assert!((pt.start.z - (0.65 + dz)).abs() < 1e-9 && (pt.end.z - 0.55).abs() < 1e-9);
        }
        // water pipes keep their heights
        let mut w = m.clone();
        let mut t = Transaction::new("w");
        for e in [&stack, &a, &b, &tail] {
            let mut x = (*e).clone();
            if let ElementKind::Pipe(p) = &mut x.kind {
                p.system = "SV".into();
            }
            t = t.replace((*e).clone(), x);
        }
        t.apply(&mut w).unwrap();
        let mut moved = w.get(a.id).unwrap().clone();
        if let ElementKind::Pipe(p) = &mut moved.kind {
            p.end.x = 1.2;
        }
        let mut changed = [moved];
        let after = follow(&w, &mut changed);
        let pb = get(&after, &changed, b.id).unwrap();
        assert!((pb.start.z - 0.69).abs() < 1e-9, "{pb:?}");
    }

    fn model(walls: &[(DVec2, DVec2)]) -> (Model, Vec<ElementId>) {
        let mut doc = crate::Document::new();
        let level = Element::new(
            "L0",
            ElementKind::Level(Level {
                elevation: 0.0,
                height: 3.0,
            }),
        );
        let lid = level.id;
        let mut tx = Transaction::new("setup").insert(level);
        let mut ids = vec![];
        for (a, b) in walls {
            let e = Element::new("W", ElementKind::Wall(Wall::new(lid, *a, *b, 0.2, 3.0)));
            ids.push(e.id);
            tx = tx.insert(e);
        }
        doc.commit(tx).unwrap();
        (doc.model().clone(), ids)
    }

    #[test]
    fn a_curved_wall_mitres_with_the_straight_wall_at_its_corner() {
        // straight (0,0)-(5,0), then a quarter arc on to (8,3)
        let (mut m, ids) = model(&[
            (DVec2::ZERO, DVec2::new(5.0, 0.0)),
            (DVec2::new(5.0, 0.0), DVec2::new(8.0, 3.0)),
        ]);
        let mut doc = crate::Document::from_model(m.clone());
        doc.edit(ids[1], "bend", |e| {
            if let ElementKind::Wall(w) = &mut e.kind {
                // tangent at its start turned off the straight wall's line
                w.bulge = 0.25;
            }
        })
        .unwrap();
        m = doc.model().clone();
        let joins = wall_joins(&m);
        let (s, a) = (wall(&m, ids[0]), wall(&m, ids[1]));
        assert!(a.is_arc());
        let (js, ja) = (joins[&ids[0]].clone(), joins[&ids[1]].clone());
        // each face of the two meets at one corner point
        for side in [1.0, -1.0] {
            let t = 0.1 * side;
            let straight_end = s.place(js.end_u(&s, side), t);
            let arc_start = ja.lay(&a, 0.0, t, false, [0.0; 2], &[]);
            assert!(
                straight_end.distance(arc_start) < 1e-6,
                "side {side}: {straight_end} vs {arc_start}"
            );
        }
    }

    fn wall(m: &Model, id: ElementId) -> Wall {
        match &m.get(id).unwrap().kind {
            ElementKind::Wall(w) => w.clone(),
            _ => unreachable!(),
        }
    }

    /// Add a rule for the junction of `a` and `b`, preset `p` from `a`.
    fn with_preset(m: &Model, a: ElementId, b: ElementId, p: CornerPreset) -> Model {
        let mut doc = crate::Document::from_model(m.clone());
        doc.commit(set_rule(doc.model(), a, b, "preset", |r| p.apply(r, a)))
            .unwrap();
        doc.model().clone()
    }

    #[test]
    fn corner_presets_butt_or_free_the_corner() {
        let (m, ids) = model(&[
            (DVec2::ZERO, DVec2::new(4.0, 0.0)),
            (DVec2::new(4.0, 0.0), DVec2::new(4.0, 3.0)),
        ]);
        assert_eq!(corner_partner(&m, ids[0], true), Some(ids[1]));
        assert_eq!(corner_partner(&m, ids[0], false), None);
        // the first runs through: both its faces reach the other's far face
        let through = with_preset(&m, ids[0], ids[1], CornerPreset::ThisRunsThrough);
        let j = wall_joins(&through);
        assert!((j[&ids[0]].end[0] - 0.1).abs() < 1e-9 && (j[&ids[0]].end[1] - 0.1).abs() < 1e-9);
        // and the other stops at its near face
        assert!(
            (j[&ids[1]].start[0] + 0.1).abs() < 1e-9 && (j[&ids[1]].start[1] + 0.1).abs() < 1e-9
        );
        let rule = rule_for(&through, ids[0], ids[1]).unwrap().1;
        assert_eq!(
            CornerPreset::of(Some(&rule), ids[0]),
            CornerPreset::ThisRunsThrough
        );
        assert_eq!(
            CornerPreset::of(Some(&rule), ids[1]),
            CornerPreset::OtherRunsThrough
        );
        // seen from the other, the other way round
        let other = with_preset(&m, ids[1], ids[0], CornerPreset::OtherRunsThrough);
        assert_eq!(wall_joins(&other), j);
        // not joined: square ends at the corner point
        let free = with_preset(&m, ids[0], ids[1], CornerPreset::NotJoined);
        let j = wall_joins(&free);
        assert_eq!(j[&ids[0]].end, [0.0; 2]);
        assert_eq!(j[&ids[1]].start, [0.0; 2]);
        // and back to Auto leaves no rule
        let back = with_preset(&free, ids[0], ids[1], CornerPreset::Auto);
        assert!(rule_for(&back, ids[0], ids[1]).is_none());
        assert_eq!(wall_joins(&back), wall_joins(&m));
    }

    #[test]
    fn lapped_cores_run_one_on_and_stop_the_other() {
        let (mut m, ids) = model(&[
            (DVec2::ZERO, DVec2::new(4.0, 0.0)),
            (DVec2::new(4.0, 0.0), DVec2::new(4.0, 3.0)),
        ]);
        // 50 finish, 100 core, 50 finish: the core from -0.05 to 0.05
        let a = Element::new(
            "A",
            ElementKind::Assembly(crate::Assembly {
                usage: Default::default(),
                layers: vec![
                    crate::Layer::new(LayerFunction::Finish, None, 0.05),
                    crate::Layer::new(LayerFunction::Structure, None, 0.1),
                    crate::Layer::new(LayerFunction::Finish, None, 0.05),
                ],
                description: String::new(),
                fire_resistance: String::new(),
                wrap: Default::default(),
                thermal: None,
                plinth: None,
                r_required: None,
                grid: None,
                drywall: None,
            }),
        );
        let aid = a.id;
        let mut doc = crate::Document::from_model(m.clone());
        let mut tx = Transaction::new("layers").insert(a);
        for id in &ids {
            let before = doc.model().get(*id).unwrap().clone();
            let mut after = before.clone();
            if let ElementKind::Wall(w) = &mut after.kind {
                w.assembly = Some(aid);
            }
            tx = tx.replace(before, after);
        }
        doc.commit(tx).unwrap();
        m = doc.model().clone();
        let lap = with_preset(&m, ids[0], ids[1], CornerPreset::CoresLap);
        let (plain, j) = (wall_joins(&m), wall_joins(&lap));
        // the faces stay on the mitre
        assert_eq!(plain[&ids[0]].end, j[&ids[0]].end);
        // the first drawn runs its core to the far face of the other's
        // core (0.05 past the corner), the other stops at its near face
        let w0 = wall(&lap, ids[0]);
        let core0 = j[&ids[0]].layer_end(&w0, 0.0, true) - w0.length();
        assert!((core0 - 0.05).abs() < 1e-9, "{core0}");
        let w1 = wall(&lap, ids[1]);
        let core1 = j[&ids[1]].layer_start(&w1, 0.0, true);
        assert!((core1 - 0.05).abs() < 1e-9, "{core1}");
    }

    #[test]
    fn l_corner_is_mitred() {
        // counter-clockwise corner at (4, 0): left faces are inside
        let (m, ids) = model(&[
            (DVec2::ZERO, DVec2::new(4.0, 0.0)),
            (DVec2::new(4.0, 0.0), DVec2::new(4.0, 3.0)),
        ]);
        let j = wall_joins(&m);
        let a = j[&ids[0]].clone();
        assert!((a.end[0] + 0.1).abs() < 1e-9, "inner face shortened");
        assert!((a.end[1] - 0.1).abs() < 1e-9, "outer face extended");
        // both walls' outer faces end at the same corner point
        let fa = a.footprint(&wall(&m, ids[0]));
        let fb = j[&ids[1]].footprint(&wall(&m, ids[1]));
        assert!(fa[2].distance(DVec2::new(4.1, -0.1)) < 1e-9);
        assert!(fb[3].distance(DVec2::new(4.1, -0.1)) < 1e-9);
    }

    #[test]
    fn tee_is_trimmed_to_the_face() {
        let (m, ids) = model(&[
            (DVec2::ZERO, DVec2::new(6.0, 0.0)),
            (DVec2::new(3.0, 4.0), DVec2::new(3.0, 0.0)),
        ]);
        let j = wall_joins(&m);
        let b = j[&ids[1]].clone();
        assert!((b.end[0] + 0.1).abs() < 1e-9 && (b.end[1] + 0.1).abs() < 1e-9);
        assert_eq!(j[&ids[0]], WallEnds::default());
    }

    #[test]
    fn a_short_wall_off_a_face_by_the_corner_is_not_turned_round() {
        // George 2026-12-08: a short wall drawn down off the outer face of
        // a wall, close to that wall's end: its corner reach took it for an
        // L and turned it up into the wall (a twisted outline)
        let (m, ids) = model(&[
            (DVec2::ZERO, DVec2::new(6.0, 0.0)),
            (DVec2::new(0.15, -0.1), DVec2::new(0.15, -0.2)),
        ]);
        let j = wall_joins(&m);
        let fp = j[&ids[1]].footprint(&wall(&m, ids[1]));
        for p in fp {
            assert!(p.y <= -0.1 + 1e-9 && p.y >= -0.2 - 1e-9, "{fp:?}");
        }
        assert_eq!(j[&ids[0]], WallEnds::default());
    }

    #[test]
    fn straight_runs_and_free_ends_are_untouched() {
        let (m, ids) = model(&[
            (DVec2::ZERO, DVec2::new(3.0, 0.0)),
            (DVec2::new(3.0, 0.0), DVec2::new(6.0, 0.0)),
        ]);
        let j = wall_joins(&m);
        assert_eq!(j[&ids[0]], WallEnds::default());
        assert_eq!(j[&ids[1]], WallEnds::default());
    }

    /// The outer corner both walls' footprints reach.
    fn corners_close(m: &Model, a: ElementId, b: ElementId) -> bool {
        let j = wall_joins(m);
        let fa = j[&a].footprint(&wall(m, a));
        let fb = j[&b].footprint(&wall(m, b));
        fa.iter()
            .filter(|p| fb.iter().any(|q| p.distance(*q) < 1e-6))
            .count()
            == 2
    }

    #[test]
    fn a_corner_a_notch_apart_still_mitres() {
        // the second wall moved 60 mm in: its end no longer meets the first's
        let (m, ids) = model(&[
            (DVec2::ZERO, DVec2::new(4.0, 0.0)),
            (DVec2::new(3.94, 0.0), DVec2::new(3.94, 3.0)),
        ]);
        assert!(corners_close(&m, ids[0], ids[1]));
        // far apart, they don't
        let (m, ids) = model(&[
            (DVec2::ZERO, DVec2::new(4.0, 0.0)),
            (DVec2::new(3.0, 0.5), DVec2::new(3.0, 3.0)),
        ]);
        assert!(!corners_close(&m, ids[0], ids[1]));
    }

    #[test]
    fn moving_a_wall_takes_its_corners_along() {
        // a U: the right wall moves 0.3 m left, the top and bottom follow
        let (m, ids) = model(&[
            (DVec2::new(0.0, 0.0), DVec2::new(5.0, 0.0)),
            (DVec2::new(5.0, 0.0), DVec2::new(5.0, 4.0)),
            (DVec2::new(5.0, 4.0), DVec2::new(0.0, 4.0)),
        ]);
        let right = m.get(ids[1]).unwrap();
        let mut moved = vec![crate::transform::transformed(
            &m,
            right,
            &crate::transform::Xform::Move(glam::DVec3::new(-0.3, 0.0, 0.0)),
        )
        .unwrap()];
        let others = follow(&m, &mut moved);
        assert_eq!(others.len(), 2);
        let mut doc = crate::Document::from_model(m.clone());
        let mut tx = Transaction::new("Move").replace(right.clone(), moved[0].clone());
        for (b, a) in others {
            tx = tx.replace(b, a);
        }
        doc.commit(tx).unwrap();
        let m2 = doc.model();
        assert!(wall(m2, ids[0]).end.distance(DVec2::new(4.7, 0.0)) < 1e-9);
        assert!(wall(m2, ids[2]).start.distance(DVec2::new(4.7, 4.0)) < 1e-9);
        assert!(corners_close(m2, ids[0], ids[1]) && corners_close(m2, ids[1], ids[2]));
    }

    #[test]
    fn walls_on_a_moved_wall_slide_to_stay_on_it() {
        // a partition tees into a wall that moves up 0.5 m
        let (m, ids) = model(&[
            (DVec2::new(0.0, 0.0), DVec2::new(6.0, 0.0)),
            (DVec2::new(3.0, -4.0), DVec2::new(3.0, 0.0)),
        ]);
        let host = m.get(ids[0]).unwrap();
        let mut moved = vec![crate::transform::transformed(
            &m,
            host,
            &crate::transform::Xform::Move(glam::DVec3::new(0.0, 0.5, 0.0)),
        )
        .unwrap()];
        let others = follow(&m, &mut moved);
        assert_eq!(others.len(), 1);
        let ElementKind::Wall(p) = &others[0].1.kind else {
            unreachable!()
        };
        assert!(p.end.distance(DVec2::new(3.0, 0.5)) < 1e-9);
        // and a partition moved along its length keeps both ends on its walls
        let (m, ids) = model(&[
            (DVec2::new(0.0, 0.0), DVec2::new(6.0, 0.0)),
            (DVec2::new(0.0, 4.0), DVec2::new(6.0, 4.0)),
            (DVec2::new(3.0, 0.0), DVec2::new(3.0, 4.0)),
        ]);
        let part = m.get(ids[2]).unwrap();
        let mut moved = vec![crate::transform::transformed(
            &m,
            part,
            &crate::transform::Xform::Move(glam::DVec3::new(1.0, 0.3, 0.0)),
        )
        .unwrap()];
        assert!(follow(&m, &mut moved).is_empty());
        let ElementKind::Wall(p) = &moved[0].kind else {
            unreachable!()
        };
        assert!(
            p.start.distance(DVec2::new(4.0, 0.0)) < 1e-9,
            "{:?}",
            p.start
        );
        assert!(p.end.distance(DVec2::new(4.0, 4.0)) < 1e-9, "{:?}", p.end);
    }

    fn set_wall(m: &Model, id: ElementId, f: impl FnOnce(&mut Wall)) -> Model {
        let mut doc = crate::Document::from_model(m.clone());
        doc.edit(id, "edit", |e| {
            if let ElementKind::Wall(w) = &mut e.kind {
                f(w)
            }
        })
        .unwrap();
        doc.model().clone()
    }

    #[test]
    fn crossing_walls_make_a_cross() {
        // the first wall runs through; the second stops at its faces
        let (m, ids) = model(&[
            (DVec2::new(0.0, 0.0), DVec2::new(6.0, 0.0)),
            (DVec2::new(3.0, -2.0), DVec2::new(3.0, 2.0)),
        ]);
        let j = wall_joins(&m);
        assert!(j[&ids[0]].gaps.is_empty());
        let g = j[&ids[1]].gaps.clone();
        assert_eq!(g.len(), 1);
        // the second wall runs up from y = -2: the first's faces are at ±0.1
        assert!((g[0].lo_mid() - 1.9).abs() < 1e-9 && (g[0].hi_mid() - 2.1).abs() < 1e-9);
        let pieces = j[&ids[1]].local_outlines(&wall(&m, ids[1]), (-0.1, 0.1));
        assert_eq!(pieces.len(), 2);
        // the thicker wall wins whatever the order
        let m = set_wall(&m, ids[1], |w| w.thickness = 0.3);
        let j = wall_joins(&m);
        assert_eq!((j[&ids[0]].gaps.len(), j[&ids[1]].gaps.len()), (1, 0));
        // at an angle the gap is slanted, from face to face
        let (m, ids) = model(&[
            (DVec2::new(0.0, 0.0), DVec2::new(6.0, 0.0)),
            (DVec2::new(1.0, -2.0), DVec2::new(5.0, 2.0)),
        ]);
        let j = wall_joins(&m);
        let g = j[&ids[1]].gaps[0];
        let w = wall(&m, ids[1]);
        let face = |u: f64, s: f64| w.start + w.direction() * u + w.direction().perp() * s;
        for (k, s) in [(0, 0.1), (1, -0.1)] {
            assert!((face(g.lo[k], s).y + 0.1).abs() < 1e-9);
            assert!((face(g.hi[k], s).y - 0.1).abs() < 1e-9);
        }
    }

    #[test]
    fn a_wall_ending_on_another_is_a_tee_not_a_cross() {
        // it stops just past the far face: still trimmed to the near face
        let (m, ids) = model(&[
            (DVec2::new(0.0, 0.0), DVec2::new(6.0, 0.0)),
            (DVec2::new(3.0, -3.0), DVec2::new(3.0, 0.15)),
        ]);
        let j = wall_joins(&m);
        assert!(j[&ids[1]].gaps.is_empty() && j[&ids[0]].gaps.is_empty());
        // trimmed to the near face, y = -0.1, wherever its end point sits
        // (put on the far face since George 2026-12-12)
        let w = wall(&m, ids[1]);
        assert!((w.end.y + j[&ids[1]].end[0] + 0.1).abs() < 1e-9);
    }

    #[test]
    fn three_walls_at_a_point_join_as_a_tee() {
        // a run of two walls ending on a partition's end: the run butts
        // square, the partition stops at its face
        let (m, ids) = model(&[
            (DVec2::new(0.0, 0.0), DVec2::new(3.0, 0.0)),
            (DVec2::new(3.0, 0.0), DVec2::new(6.0, 0.0)),
            (DVec2::new(3.0, 4.0), DVec2::new(3.0, 0.0)),
        ]);
        let j = wall_joins(&m);
        assert_eq!(j[&ids[0]], WallEnds::default());
        assert_eq!(j[&ids[1]], WallEnds::default());
        let b = &j[&ids[2]];
        assert!((b.end[0] + 0.1).abs() < 1e-9 && (b.end[1] + 0.1).abs() < 1e-9);
        // the same whichever was drawn first, and with the partition first
        let (m, ids) = model(&[
            (DVec2::new(3.0, 0.0), DVec2::new(3.0, 4.0)),
            (DVec2::new(6.0, 0.0), DVec2::new(3.0, 0.0)),
            (DVec2::new(3.0, 0.0), DVec2::new(0.0, 0.0)),
        ]);
        let j = wall_joins(&m);
        let b = &j[&ids[0]];
        assert!((b.start[0] + 0.1).abs() < 1e-9 && (b.start[1] + 0.1).abs() < 1e-9);
        assert_eq!(j[&ids[1]], WallEnds::default());
        // no two footprints overlap
        let fp: Vec<[DVec2; 4]> = ids
            .iter()
            .map(|id| j[id].footprint(&wall(&m, *id)))
            .collect();
        assert!(fp[0].iter().all(|p| p.y >= 0.1 - 1e-9));
    }

    #[test]
    fn four_walls_at_a_point_make_a_cross() {
        let (m, ids) = model(&[
            (DVec2::new(0.0, 0.0), DVec2::new(3.0, 0.0)),
            (DVec2::new(3.0, 0.0), DVec2::new(6.0, 0.0)),
            (DVec2::new(3.0, 3.0), DVec2::new(3.0, 0.0)),
            (DVec2::new(3.0, 0.0), DVec2::new(3.0, -3.0)),
        ]);
        let m = set_wall(&m, ids[0], |w| w.thickness = 0.3);
        let m = set_wall(&m, ids[1], |w| w.thickness = 0.3);
        let j = wall_joins(&m);
        // the thicker run goes through; the thinner ones stop at its faces
        assert_eq!(j[&ids[0]], WallEnds::default());
        assert!((j[&ids[2]].end[0] + 0.15).abs() < 1e-9);
        assert!((j[&ids[3]].start[1] + 0.15).abs() < 1e-9);
    }

    #[test]
    fn a_disallowed_join_leaves_the_end_square_and_free() {
        let (m, ids) = model(&[
            (DVec2::ZERO, DVec2::new(4.0, 0.0)),
            (DVec2::new(4.0, 0.0), DVec2::new(4.0, 3.0)),
        ]);
        let m = set_wall(&m, ids[0], |w| w.disallow_join = [false, true]);
        let j = wall_joins(&m);
        assert_eq!(j[&ids[0]], WallEnds::default());
        // the other wall no longer mitres with it either
        assert_eq!(j[&ids[1]].start, [0.0, 0.0]);
        // moving the first wall leaves the second where it is
        let first = m.get(ids[0]).unwrap();
        let mut moved = vec![crate::transform::transformed(
            &m,
            first,
            &crate::transform::Xform::Move(glam::DVec3::new(-0.5, 0.0, 0.0)),
        )
        .unwrap()];
        assert!(follow(&m, &mut moved).is_empty());
        // nor does moving the second take the first along
        let second = m.get(ids[1]).unwrap();
        let mut moved = vec![crate::transform::transformed(
            &m,
            second,
            &crate::transform::Xform::Move(glam::DVec3::new(0.5, 0.0, 0.0)),
        )
        .unwrap()];
        assert!(follow(&m, &mut moved).is_empty());
    }
}

#[cfg(test)]
mod short_thick_wall {
    use super::*;
    use crate::element::Wall;

    /// George 2026-12-02 (KVL): a short thick wall drawn up off the end of
    /// a wall mitres with it at its foot and is not cut back to that
    /// wall's face at its head, which left only a triangle in the plan.
    #[test]
    fn a_short_thick_wall_off_a_wall_end_keeps_its_length() {
        let lvl = ElementId::new();
        let v = DVec2::new;
        let hor = Wall::new(lvl, v(-3.0, 0.24), v(0.65, 0.24), 0.48, 2.8);
        let up = Wall::new(lvl, v(0.325, 0.0), v(0.325, 1.085), 0.65, 2.8);
        let (h, u) = (ElementId::new(), ElementId::new());
        let j = plain_joins(&[(h, hor), (u, up)]);
        // its head stays where it was drawn
        assert_eq!(j[&u].end, [0.0, 0.0]);
        // its foot mitres with the wall it stands on
        assert!(j[&u].start[0].abs() > 0.4 || j[&u].start[1].abs() > 0.4);
    }
}
#[cfg(test)]
mod stepped {
    use super::*;
    use crate::{Element, Level, Transaction};

    /// Each wall's footprint, its corners rounded to a millimetre.
    fn footprints(walls: &[(DVec2, DVec2, f64)]) -> Vec<Vec<(i64, i64)>> {
        let mut doc = crate::Document::new();
        let level = Element::new(
            "L0",
            ElementKind::Level(Level {
                elevation: 0.0,
                height: 3.0,
            }),
        );
        let lid = level.id;
        let mut tx = Transaction::new("s").insert(level);
        let mut ids = vec![];
        for (a, b, t) in walls {
            let e = Element::new("W", ElementKind::Wall(Wall::new(lid, *a, *b, *t, 3.0)));
            ids.push(e.id);
            tx = tx.insert(e);
        }
        doc.commit(tx).unwrap();
        let m = doc.model();
        let j = wall_joins(m);
        ids.iter()
            .map(|id| {
                let ElementKind::Wall(w) = &m.get(*id).unwrap().kind else {
                    unreachable!()
                };
                let mut f: Vec<(i64, i64)> = j[id]
                    .footprint(w)
                    .iter()
                    .map(|p| ((p.x * 1000.0).round() as i64, (p.y * 1000.0).round() as i64))
                    .collect();
                f.sort();
                f
            })
            .collect()
    }

    #[test]
    fn a_thin_wall_on_a_thick_one_meets_the_wall_at_the_step_square() {
        // George 2026-12-03: a 500 wall, a 150 wall carrying it on flush
        // on its left, a 450 wall meeting both at the step: the thick one
        // runs through to the far face, the thin one starts there, the
        // third butts the thick one; nothing slants
        let v = DVec2::new;
        for thin_from in [v(0.075, 0.0), v(0.075, 0.225)] {
            let f = footprints(&[
                (v(0.25, -3.0), v(0.25, 0.0), 0.5),
                (v(0.25, 0.0), v(3.0, 0.0), 0.45),
                (thin_from, v(0.075, 3.0), 0.15),
            ]);
            assert_eq!(
                f[0],
                vec![(0, -3000), (0, 225), (500, -3000), (500, 225)],
                "{f:?}"
            );
            assert_eq!(
                f[1],
                vec![(500, -225), (500, 225), (3000, -225), (3000, 225)],
                "{f:?}"
            );
            assert_eq!(
                f[2],
                vec![(0, 225), (0, 3000), (150, 225), (150, 3000)],
                "{f:?}"
            );
        }
    }

    #[test]
    fn a_short_wall_at_a_stepped_run_is_the_step() {
        // George 2026-12-14 (KVL): two 600 walls, the second carrying the
        // first on shifted 160 across (an odskok), a 160 long piece of
        // 600 wall drawn across the step: it is the step, 600 thick. The
        // first runs to its far face, the second starts there, the piece
        // stays square; no mitre, no notch
        let v = DVec2::new;
        let f = footprints(&[
            (v(0.0, 0.16), v(5.0, 0.16), 0.6),
            (v(5.0, 0.0), v(7.0, 0.0), 0.6),
            (v(5.3, -0.3), v(5.3, -0.14), 0.6),
        ]);
        assert_eq!(
            f[0],
            vec![(0, -140), (0, 460), (5600, -140), (5600, 460)],
            "{f:?}"
        );
        assert_eq!(
            f[1],
            vec![(5600, -300), (5600, 300), (7000, -300), (7000, 300)],
            "{f:?}"
        );
        assert_eq!(
            f[2],
            vec![(5000, -300), (5000, -140), (5600, -300), (5600, -140)],
            "{f:?}"
        );
    }

    #[test]
    fn a_wall_meeting_a_shifted_step_leaves_it_square() {
        // a 600 run stepping 160 across (both faces step), a 450 wall
        // coming up to the step: the first drawn runs through it, the
        // other starts at its far face, nothing slants across the step
        let v = DVec2::new;
        let f = footprints(&[
            (v(0.0, 0.16), v(5.0, 0.16), 0.6),
            (v(5.0, 0.0), v(7.0, 0.0), 0.6),
            (v(5.0, -3.0), v(5.0, -0.1), 0.45),
        ]);
        assert_eq!(
            f[0],
            vec![(0, -140), (0, 460), (5225, -140), (5225, 460)],
            "{f:?}"
        );
        assert_eq!(
            f[1],
            vec![(5225, -300), (5225, 300), (7000, -300), (7000, 300)],
            "{f:?}"
        );
        assert_eq!(
            f[2],
            vec![(4775, -3000), (4775, -100), (5225, -3000), (5225, -100)],
            "{f:?}"
        );
    }

    /// A quarter round (0, 0) at 3 m, 0.4 thick, and the straight walls.
    fn round_and(walls: &[(DVec2, DVec2)]) -> (Wall, Vec<Wall>, HashMap<ElementId, WallEnds>) {
        let level = ElementId::new();
        let mut arc = Wall::new(level, DVec2::new(3.0, 0.0), DVec2::new(0.0, 3.0), 0.4, 3.0);
        arc.bulge = (std::f64::consts::FRAC_PI_8).tan();
        let mut all = vec![(ElementId::new(), arc.clone())];
        let straight: Vec<Wall> = walls
            .iter()
            .map(|(a, b)| Wall::new(level, *a, *b, 0.4, 3.0))
            .collect();
        all.extend(straight.iter().map(|w| (ElementId::new(), w.clone())));
        let joins = plain_joins(&all);
        // by place in the list, the arc first
        let ids: HashMap<ElementId, WallEnds> = joins;
        let named = all
            .iter()
            .enumerate()
            .map(|(i, (id, _))| (ElementId::from_u128(i as u128), ids[id].clone()))
            .collect();
        (arc, straight, named)
    }

    fn corner(e: &WallEnds, w: &Wall, u: f64, side: f64) -> DVec2 {
        e.lay(w, u, side * w.thickness / 2.0, false, [0.0; 2], &[])
    }

    #[test]
    fn a_wall_nearly_in_line_with_an_arc_meets_it_face_to_face() {
        // drawn a little past the arc's end and beside its line, 10° off it
        let d = DVec2::from_angle(-100f64.to_radians());
        let end = DVec2::new(3.04, 0.15);
        let (arc, w, j) = round_and(&[(end + d * 3.0, end)]);
        let (ja, jw) = (&j[&ElementId::from_u128(0)], &j[&ElementId::from_u128(1)]);
        for side in [1.0, -1.0] {
            let (a, b) = (
                corner(ja, &arc, 0.0, side),
                corner(jw, &w[0], w[0].length(), side),
            );
            assert!(a.distance(b) < 1e-3, "{a} {b}");
        }
        // the bends the join cut off are gone
        let first = ja.bends(&arc, &[])[0];
        assert!(first > ja.start_u(1.0).max(ja.start_u(-1.0)));
    }

    #[test]
    fn a_wall_ending_on_an_arc_stops_at_its_round_face() {
        let d = DVec2::from_angle(0.8);
        let (_, w, j) = round_and(&[(d * 6.0, d * 3.05), (d * 0.5, d * 2.95)]);
        for (i, r) in [(1, 3.2), (2, 2.8)] {
            let e = &j[&ElementId::from_u128(i)];
            let wall = &w[i as usize - 1];
            for side in [1.0, -1.0] {
                let far = corner(e, wall, wall.length(), side).length();
                // at the face or a hair (the round's rise over it) inside
                assert!((far - r).abs() < 0.012, "{i}: {far}");
                let inside = if i == 1 { r - far } else { far - r };
                assert!(inside > 0.0, "{i}: {far}");
            }
        }
    }

    #[test]
    fn a_wall_crossed_by_an_arc_leaves_a_gap_in_one_of_them() {
        let d = DVec2::from_angle(0.8);
        let (arc, _, j) = round_and(&[(d * 1.0, d * 5.0)]);
        let (ja, jw) = (&j[&ElementId::from_u128(0)], &j[&ElementId::from_u128(1)]);
        // the arc was drawn first: it runs through
        assert!(ja.gaps.is_empty());
        let [g] = jw.gaps.as_slice() else {
            panic!("{jw:?}")
        };
        assert!((g.lo_mid() - 1.8).abs() < 1e-3 && (g.hi_mid() - 2.2).abs() < 1e-3);
        assert!((arc.length() - 3.0 * std::f64::consts::FRAC_PI_2).abs() < 1e-9);
    }

    #[test]
    fn an_opening_in_an_arc_has_parallel_reveals_as_far_apart_as_it_is_wide() {
        let (arc, _, j) = round_and(&[]);
        let e = &j[&ElementId::from_u128(0)];
        let cut = (1.5, 2.7);
        let at = |u: f64, s: f64| e.lay(&arc, u, s, false, [0.0; 2], &[cut]);
        let (a, b) = (
            at(cut.0, 0.2) - at(cut.0, -0.2),
            at(cut.1, 0.2) - at(cut.1, -0.2),
        );
        assert!(a.normalize().perp_dot(b.normalize()).abs() < 1e-9);
        for s in [0.2, 0.0, -0.2] {
            assert!((at(cut.0, s).distance(at(cut.1, s)) - 1.2).abs() < 1e-9);
        }
        // the window stands between them
        let (o, d) = arc.opening_frame(cut.0, cut.1);
        assert!((o + d * cut.0).distance(at(cut.0, 0.0)) < 1e-9);
        let (u, s) = arc.local(arc.place(2.0, 0.13));
        assert!((u - 2.0).abs() < 1e-9 && (s - 0.13).abs() < 1e-9);
    }
}
