//! The ways of drawing walls and outlines, one click at a time: what each
//! way asks for, what the pointer would make now, and the floating palette
//! of icons they are picked from (George 2026-12-22: "otvori sa vzdy
//! paletka s ikonkami, sposobmi kreslenia"). The shapes themselves are
//! worked out in `creabim_core::drawpath`.
//!
//! The set of ways, their order and what each click does, and the shapes
//! of the method icons, follow Lapin BIM (chainTool.tsx, wallShapes.tsx,
//! MethodPalette.tsx, icons.json), used under the MIT License: Copyright
//! (c) 2026 Ciuntuc BIM Studio S.R.L.

use crate::planview::{PlanState, Tool};
use crate::selection::Selection;
use crate::slabtool::SlabMode;
use creabim_core::drawpath::{self, DrawnPath};
use creabim_core::sketch::{bulge_through, Curve};
use creabim_core::{
    DetailKind, Document, Element, ElementId, ElementKind, Model, ModelError, SegmentKind,
    Transaction, Wall,
};
use eframe::egui::{self, Pos2, Stroke, Vec2};
use glam::DVec2;

/// Two points nearer than this are one, metres.
const SAME: f64 = 1e-6;

/// How near a click must come to a drafted line to pick it, metres.
const REACH: f64 = 0.3;

/// How far the second of two lines may lie from the click: the click may
/// snap to the first line beside it.
const REACH_ACROSS: f64 = 1.0;

/// A way of drawing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Way {
    /// Straight pieces, each from the end of the last.
    #[default]
    Line,
    /// An arc: its end, then a point it passes through.
    Arc,
    /// An arc about a centre.
    ArcCentre,
    /// An arc going on from the last piece.
    ArcTangent,
    /// An arc touching two lines and passing through a point.
    ArcTwoTangents,
    Rectangle,
    /// A rectangle turned to its first side.
    Turned,
    Circle,
    Ellipse,
    /// A smooth curve through points.
    Curve,
    /// Along one drafted line.
    PickLine,
    /// Along all of a drafted shape.
    PickShape,
    /// Half way between two drafted lines.
    Between,
}

impl Way {
    /// The ways the Wall tool draws, as its palette lists them.
    pub const WALLS: [Way; 13] = [
        Way::Line,
        Way::Arc,
        Way::ArcCentre,
        Way::ArcTangent,
        Way::ArcTwoTangents,
        Way::Rectangle,
        Way::Turned,
        Way::Circle,
        Way::Ellipse,
        Way::Curve,
        Way::PickLine,
        Way::PickShape,
        Way::Between,
    ];

    /// The ways one side of an outline is drawn.
    pub const SIDES: [Way; 4] = [Way::Line, Way::Arc, Way::ArcCentre, Way::ArcTangent];

    pub fn label(self) -> &'static str {
        match self {
            Way::Line => "Straight",
            Way::Arc => "Arc by three points",
            Way::ArcCentre => "Arc about a centre",
            Way::ArcTangent => "Tangent arc",
            Way::ArcTwoTangents => "Arc touching two lines",
            Way::Rectangle => "Rectangle",
            Way::Turned => "Turned rectangle",
            Way::Circle => "Circle",
            Way::Ellipse => "Ellipse",
            Way::Curve => "Smooth curve",
            Way::PickLine => "Along a line",
            Way::PickShape => "Along a whole shape",
            Way::Between => "Between two lines",
        }
    }

    pub fn hint(self) -> &'static str {
        match self {
            Way::Line => "Click to start, click for each corner",
            Way::Arc => "Its start, its end, then a point it passes through",
            Way::ArcCentre => "Its centre, its start, then its end; the start again makes a whole circle",
            Way::ArcTangent => "Goes on smoothly from the piece before, or from the end of a wall or a drafted line: click its end",
            Way::ArcTwoTangents => "Click two straight walls or lines it touches, then a point it passes through",
            Way::Rectangle => "Two opposite corners",
            Way::Turned => "Its start, the end of its first side, then how wide it is",
            Way::Circle => "Its centre, then a point on it",
            Way::Ellipse => "Its centre, the end of one semi-axis, then the other",
            Way::Curve => "The points it passes through, then Enter; the first point again closes it",
            Way::PickLine => "Click a drafted line, arc or circle, one side of a polyline, or a line of an underlay",
            Way::PickShape => "Click a drafted shape or a sketch: walls go along all of it",
            Way::Between => "Click two parallel lines, of an underlay too: the wall goes half way between them",
        }
    }

    pub fn icon(self) -> &'static str {
        match self {
            Way::Line => "way-line",
            Way::Arc => "way-arc",
            Way::ArcCentre => "way-arc-centre",
            Way::ArcTangent => "way-arc-tangent",
            Way::ArcTwoTangents => "way-arc-two-tangents",
            Way::Rectangle => "way-rectangle",
            Way::Turned => "way-turned",
            Way::Circle => "way-circle",
            Way::Ellipse => "way-ellipse",
            Way::Curve => "way-curve",
            Way::PickLine => "way-pick-line",
            Way::PickShape => "way-pick-shape",
            Way::Between => "way-between",
        }
    }

    /// Drawn piece by piece, each from the end of the last.
    pub fn chains(self) -> bool {
        Way::SIDES.contains(&self)
    }

    /// Made from lines picked, not from points clicked.
    pub fn picks(self) -> bool {
        matches!(self, Way::PickLine | Way::PickShape | Way::Between)
    }

    /// How many clicks a whole shape takes; none for one that takes as
    /// many as are clicked.
    pub fn clicks(self) -> Option<usize> {
        match self {
            Way::Rectangle | Way::Circle => Some(2),
            Way::Turned | Way::Ellipse => Some(3),
            _ => None,
        }
    }

    /// The whole shape its clicks make, an ellipse or a curve within
    /// `tolerance`.
    pub fn shape(self, c: &[DVec2], tolerance: f64) -> Option<DrawnPath> {
        match (self, c) {
            (Way::Rectangle, [a, b]) => drawpath::rectangle(*a, *b),
            (Way::Turned, [a, b, p]) => drawpath::turned_rectangle(*a, *b, *p),
            // four arcs: a wall is never bent through more than a quarter
            (Way::Circle, [c, p]) => drawpath::circle(*c, *p, 4),
            (Way::Ellipse, [c, a, p]) => drawpath::ellipse(*c, *a, *p, tolerance),
            (Way::Curve, pts) => drawpath::spline(pts, tolerance),
            _ => None,
        }
    }

    /// What its next click is, with `n` clicked: for the status bar.
    fn next(self, n: usize) -> &'static str {
        match (self, n) {
            (Way::Rectangle, 0) => "Rectangle: click a corner.",
            (Way::Rectangle, _) => "Rectangle: click the opposite corner, or type its width, Tab, its depth and Enter.",
            (Way::Turned, 0) => "Turned rectangle: click where its first side starts.",
            (Way::Turned, 1) => "Turned rectangle: click the end of its first side, or type its length.",
            (Way::Turned, _) => "Turned rectangle: click how wide it is, or type it.",
            (Way::Circle, 0) => "Circle: click its centre.",
            (Way::Circle, _) => "Circle: click a point on it, or type its radius.",
            (Way::Ellipse, 0) => "Ellipse: click its centre.",
            (Way::Ellipse, 1) => "Ellipse: click the end of one semi-axis, or type its length.",
            (Way::Ellipse, _) => "Ellipse: click how long the other semi-axis is, or type it.",
            (Way::Curve, 0) => "Smooth curve: click the points it passes through.",
            (Way::Curve, 1) => "Smooth curve: click the next point.",
            (Way::Curve, _) => "Smooth curve: click the next point; Enter ends it, the first point closes it, Backspace takes one back.",
            (Way::ArcTwoTangents, 0) => "Arc touching two lines: click the first wall or line.",
            (Way::ArcTwoTangents, 1) => "Arc touching two lines: click the second wall or line.",
            (Way::ArcTwoTangents, _) => "Arc touching two lines: click a point it passes through.",
            (Way::PickLine, _) => "Click a drafted line, an arc, a circle or a line of an underlay: walls go along it.",
            (Way::PickShape, _) => "Click a drafted shape or a sketch: walls go along all of it.",
            (Way::Between, 0) => "Between two lines: click the first line.",
            (Way::Between, _) => "Between two lines: click the second one, across from the first.",
            _ => "Click to start.",
        }
    }
}

/// The next straight piece held parallel or square to an edge.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Hold {
    /// The next click picks the edge; `true` for square to it.
    Asking(bool),
    /// The next piece runs along this.
    Along(DVec2, bool),
}

/// A piece of a chain of walls, for Backspace to take back.
#[derive(Clone, Copy, Debug)]
struct Laid {
    from: DVec2,
    dir: Option<DVec2>,
    /// The document's revision once it was in.
    revision: u64,
}

/// How the palette stands: hidden, folded, and where it was dragged to.
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct PaletteLook {
    pub hidden: bool,
    pub folded: bool,
    pub at: Option<[f32; 2]>,
}

/// What is being drawn, and how the palette stands.
#[derive(Clone, Debug, Default)]
pub struct Ways {
    /// How the Wall tool draws.
    pub wall: Way,
    /// How the next side of an outline is drawn.
    pub side: Way,
    /// The points of a whole shape clicked so far.
    pub clicks: Vec<DVec2>,
    /// The first click of an arc's end: where it ends, or its centre.
    pub held: Option<DVec2>,
    /// The lines picked so far (two tangents, between two lines).
    lines: Vec<(DVec2, DVec2)>,
    /// Which way the last piece left its end.
    pub(crate) dir: Option<DVec2>,
    /// Where the chain of walls began.
    pub(crate) first: Option<DVec2>,
    laid: Vec<Laid>,
    /// How far an arc about a centre has been turned, radians.
    pub(crate) turn: f64,
    pub hold: Option<Hold>,
    /// A drafted line picked goes once its walls stand.
    pub drop_line: bool,
    /// The palette hidden, folded to the way in use, and where it was
    /// dragged to, from the view's corner.
    pub hidden: bool,
    pub folded: bool,
    pub at: Option<[f32; 2]>,
}

impl Ways {
    /// Forget what was clicked; the ways picked and the palette stay.
    pub fn reset(&mut self) {
        self.clicks.clear();
        self.held = None;
        self.lines.clear();
        self.dir = None;
        self.first = None;
        self.laid.clear();
        self.turn = 0.0;
        self.hold = None;
    }

    /// Is a chain of walls between two pieces, for another way of drawing
    /// to go on from?
    pub fn chain_goes_on(&self) -> bool {
        self.first.is_some() && self.held.is_none()
    }

    pub fn has_input(&self) -> bool {
        !self.clicks.is_empty()
            || self.held.is_some()
            || !self.lines.is_empty()
            || self.hold.is_some()
    }

    /// How the palette stands, as the settings keep it.
    pub fn look(&self) -> PaletteLook {
        PaletteLook {
            hidden: self.hidden,
            folded: self.folded,
            at: self.at,
        }
    }

    /// The palette as the settings kept it.
    pub fn set_look(&mut self, l: PaletteLook) {
        (self.hidden, self.folded, self.at) = (l.hidden, l.folded, l.at);
    }

    /// Follow the pointer round a centre.
    pub fn track(&mut self, start: Option<DVec2>, p: DVec2) {
        if let (true, Some(c), Some(s)) = (
            self.wall == Way::ArcCentre || self.side == Way::ArcCentre,
            self.held,
            start,
        ) {
            self.turn = turned(self.turn, c, s, p);
        }
    }
}

/// How far `p` has turned from `start` about `centre`, having turned `was`
/// a moment ago: past half a turn it goes on the same way round.
pub fn turned(was: f64, centre: DVec2, start: DVec2, p: DVec2) -> f64 {
    use std::f64::consts::{PI, TAU};
    if p.distance(centre) < SAME || start.distance(centre) < SAME {
        return was;
    }
    let to = (p - centre).to_angle() - (start - centre).to_angle();
    let step = (to - was + PI).rem_euclid(TAU) - PI;
    let now = was + step;
    if now.abs() > TAU {
        now - TAU * now.signum()
    } else {
        now
    }
}

/// The Wall tool draws `way` from now on. A chain of walls goes on in it
/// from where it is (`going`), when it draws piece by piece.
pub fn pick_wall(state: &mut PlanState, way: Way, going: bool) {
    if state.ways.wall == way {
        return;
    }
    let on = way.chains() && going && state.ways.chain_goes_on();
    state.ways.wall = way;
    state.ways.held = None;
    state.ways.turn = 0.0;
    state.ways.hold = None;
    if !on {
        state.pending = None;
        state.ways.reset();
    }
}

/// What a click does to a side being drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Side {
    /// Kept for the next click: the arc's end, or its centre.
    Held(DVec2),
    /// The side's end and its bulge.
    Done(DVec2, f64),
    /// Nothing can be drawn from it.
    Nothing,
}

/// A click at `p` while drawing a side `way` from `start`: `dir` is the
/// way the side before it left, `held` what was clicked of this one, and
/// `turn` how far round its centre the pointer has gone.
pub fn side(
    way: Way,
    start: DVec2,
    dir: Option<DVec2>,
    held: Option<DVec2>,
    turn: f64,
    p: DVec2,
) -> Side {
    let far = p.distance(start) > SAME;
    match (way, held) {
        (Way::Arc, None) if far => Side::Held(p),
        (Way::Arc, Some(end)) => {
            let k = bulge_through(start, end, p);
            if k.abs() > 50.0 {
                // too near an end to say which way the arc runs
                Side::Nothing
            } else {
                Side::Done(end, if k.abs() < 1e-6 { 0.0 } else { k })
            }
        }
        (Way::ArcCentre, None) if far => Side::Held(p),
        (Way::ArcCentre, Some(c)) => {
            let turn = turned(turn, c, start, p);
            drawpath::centre_arc(c, start, p, turn >= 0.0)
                .map_or(Side::Nothing, |(end, k)| Side::Done(end, k))
        }
        (Way::ArcTangent, _) if far => match dir {
            Some(d) => {
                drawpath::tangent_bulge(start, d, p).map_or(Side::Nothing, |k| Side::Done(p, k))
            }
            // nothing to go on from: a straight side first
            None => Side::Done(p, 0.0),
        },
        (Way::Arc | Way::ArcCentre | Way::ArcTangent, _) => Side::Nothing,
        _ if far => Side::Done(p, 0.0),
        _ => Side::Nothing,
    }
}

/// What the pointer at `p` would add to a side: its path, the size to
/// write by it, and a thin line to show with it (a radius).
pub struct Ghost {
    pub paths: Vec<DrawnPath>,
    pub text: String,
    pub thin: Option<(DVec2, DVec2)>,
}

/// The side `way` as it would be with a click at `p` (see [`side`]).
pub fn side_ghost(
    way: Way,
    start: DVec2,
    dir: Option<DVec2>,
    held: Option<DVec2>,
    turn: f64,
    p: DVec2,
) -> Ghost {
    let mut thin = None;
    let path = match side(way, start, dir, held, turn, p) {
        Side::Done(end, k) => {
            if way == Way::ArcCentre {
                thin = held.map(|c| (c, end));
            }
            Some(DrawnPath::piece(start, end, k))
        }
        // the arc's end not clicked yet: already an arc (a quarter turn),
        // so it never reads as a straight piece
        Side::Held(_) if way == Way::Arc => Some(DrawnPath::piece(
            start,
            p,
            -(std::f64::consts::PI / 8.0).tan(),
        )),
        Side::Held(_) => {
            thin = Some((start, p));
            None
        }
        Side::Nothing => match held {
            Some(end) if way == Way::Arc => Some(DrawnPath::piece(start, end, 0.0)),
            _ => None,
        },
    };
    let text = match (&path, thin) {
        (Some(path), _) => {
            let (a, b, k) = path.pieces()[0];
            let settled = held.is_some() || way == Way::ArcTangent;
            match Curve::arc(a, b, k) {
                Curve::Arc { radius, sweep, .. } if settled => format!(
                    "R {} · {}",
                    crate::units::len(radius),
                    crate::units::len(radius * sweep.abs())
                ),
                _ => crate::units::len(a.distance(b)),
            }
        }
        (None, Some((a, b))) => format!("R {}", crate::units::len(a.distance(b))),
        _ => String::new(),
    };
    Ghost {
        paths: path.into_iter().collect(),
        text,
        thin,
    }
}

/// The whole shape `way` with `clicks` made and the pointer at `p`.
pub fn shape_ghost(way: Way, clicks: &[DVec2], p: DVec2) -> Ghost {
    let mut pts = clicks.to_vec();
    pts.push(p);
    let last = clicks.last().copied().unwrap_or(p);
    let len = |d: f64| crate::units::len(d);
    let shape = way.shape(&pts, drawpath::TOLERANCE);
    let (text, thin) = match (way, clicks) {
        (Way::Rectangle, [a]) => {
            let d = (p - *a).abs();
            (format!("{} × {}", len(d.x), len(d.y)), None)
        }
        (Way::Turned, [a, b]) => {
            let n = (*b - *a).normalize_or_zero().perp();
            let wide = (p - *a).dot(n).abs();
            (format!("{} × {}", len(a.distance(*b)), len(wide)), None)
        }
        (Way::Circle | Way::Ellipse, [c]) => (format!("R {}", len(c.distance(p))), Some((*c, p))),
        (Way::Ellipse, [c, a]) => {
            let n = (*a - *c).normalize_or_zero().perp();
            let v = n * (p - *c).dot(n);
            (
                format!("{} × {}", len(2.0 * a.distance(*c)), len(2.0 * v.length())),
                Some((*c, *c + v)),
            )
        }
        _ => (len(last.distance(p)), None),
    };
    let paths = match shape {
        Some(s) => vec![s],
        None if thin.is_some() || last.distance(p) < SAME => vec![],
        None => vec![DrawnPath::piece(last, p, 0.0)],
    };
    Ghost { paths, text, thin }
}

/// The whole shape an outline tool's mode draws.
pub fn way_of(mode: SlabMode) -> Option<Way> {
    match mode {
        SlabMode::Rectangle => Some(Way::Rectangle),
        SlabMode::Turned => Some(Way::Turned),
        SlabMode::Circle => Some(Way::Circle),
        SlabMode::Ellipse => Some(Way::Ellipse),
        SlabMode::Curve => Some(Way::Curve),
        SlabMode::Polygon | SlabMode::FillRoom | SlabMode::FromSketch => None,
    }
}

/// The way in use of a tool that draws walls or outlines point by point;
/// for an outline, the one of its whole shapes.
fn shape_way(state: &PlanState) -> Option<Way> {
    if state.tool == Tool::Wall {
        Some(state.ways.wall)
    } else if state.tool.draws_path() {
        Some(state.ways.side)
    } else if state.tool.draws_outline() {
        way_of(state.slab_mode)
    } else {
        None
    }
}

/// What the pointer at `p` would make now, walls or an outline's whole
/// shape, `from` the point the tool goes on from. None for a straight
/// wall, which draws its own ghost.
pub fn ghost(state: &PlanState, from: Option<DVec2>, p: DVec2) -> Option<Ghost> {
    let w = &state.ways;
    let way = shape_way(state)?;
    if way == Way::ArcTwoTangents {
        let [l1, l2] = w.lines[..] else { return None };
        let path = drawpath::two_tangents(l1, l2, p)?;
        let (a, b, k) = path.pieces()[0];
        let text = match Curve::arc(a, b, k) {
            Curve::Arc { radius, .. } => format!("R {}", crate::units::len(radius)),
            Curve::Line(..) => String::new(),
        };
        return Some(Ghost {
            paths: vec![path],
            text,
            thin: None,
        });
    }
    let from = from?;
    if way.chains() {
        if way == Way::Line {
            return None;
        }
        // a centre clicked first, its arc's start not yet
        if way == Way::ArcCentre && w.first.is_none() {
            return Some(Ghost {
                paths: drawpath::circle(from, p, 2).into_iter().collect(),
                text: format!("R {}", crate::units::len(from.distance(p))),
                thin: Some((from, p)),
            });
        }
        return Some(side_ghost(way, from, w.dir, w.held, w.turn, p));
    }
    if way.picks() {
        return None;
    }
    Some(shape_ghost(way, &w.clicks, p))
}

/// What typed values and the pointer set: a line's length and angle, a
/// rectangle's two sides, a radius, or how far across.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Aim {
    Line(DVec2),
    Box(DVec2),
    /// The radius of the arc between two points.
    Radius(DVec2, DVec2),
    /// Across from a point, along this direction only.
    Across(DVec2, DVec2),
    /// A line kept to a direction: its length alone.
    Along(DVec2, DVec2),
}

impl Aim {
    /// What the tool in hand sets now, going on from `from`.
    pub fn of(state: &PlanState, from: Option<DVec2>) -> Option<Aim> {
        let w = &state.ways;
        if let Some(o) = &state.outline {
            let last = *o.points.last()?;
            return Some(match (o.side_now(w.side), o.arc_end) {
                (Way::Arc, Some(end)) => Aim::Radius(last, end),
                (Way::ArcCentre, Some(c)) => Aim::Line(c),
                (Way::Line, _) => Aim::straight(w, last),
                _ => Aim::Line(last),
            });
        }
        let from = from?;
        let across = |a: DVec2, b: DVec2| (b - a).normalize_or_zero().perp();
        Some(match (shape_way(state), &w.clicks[..]) {
            (Some(Way::Rectangle), _) => Aim::Box(from),
            (Some(Way::Turned), [a, b]) => Aim::Across(*b, across(*a, *b)),
            (Some(Way::Ellipse), [c, a]) => Aim::Across(*c, across(*c, *a)),
            (Some(Way::Arc), _) => match w.held {
                Some(end) => Aim::Radius(from, end),
                None => Aim::Line(from),
            },
            (Some(Way::ArcCentre), _) => Aim::Line(w.held.unwrap_or(from)),
            (Some(Way::Line), _) => Aim::straight(w, from),
            _ => Aim::Line(from),
        })
    }

    fn straight(w: &Ways, from: DVec2) -> Aim {
        match w.hold {
            Some(Hold::Along(d, _)) => Aim::Along(from, d),
            _ => Aim::Line(from),
        }
    }

    /// The point meant by the pointer at `b` and what has been typed.
    pub fn point(&self, t: &crate::tracker::Tracker, b: DVec2) -> DVec2 {
        let typed = |i: usize| t.size(i);
        let sign = |v: f64| if v < 0.0 { -1.0 } else { 1.0 };
        match *self {
            Aim::Line(a) => t.end(a, b),
            Aim::Box(a) => {
                let d = b - a;
                a + DVec2::new(
                    typed(0).map_or(d.x, |w| w * sign(d.x)),
                    typed(1).map_or(d.y, |h| h * sign(d.y)),
                )
            }
            Aim::Radius(a, e) => typed(0)
                .and_then(|r| drawpath::radius_bulge(a, e, r, b))
                .map_or(b, |k| Curve::arc(a, e, k).at(0.5)),
            Aim::Across(a, n) | Aim::Along(a, n) => {
                let along = (b - a).dot(n);
                a + n * typed(0).map_or(along, |l| l * sign(along))
            }
        }
    }

    /// The names and values of what is set, with the point meant at `b`;
    /// the second is empty where only one thing is.
    pub fn fields(&self, b: DVec2) -> [(&'static str, String); 2] {
        let len = crate::tracker::bare;
        let none = ("", String::new());
        match *self {
            Aim::Line(a) => [
                ("Length", len(a.distance(b))),
                ("Angle", format!("{:.1}°", crate::tracker::angle_of(a, b))),
            ],
            Aim::Box(a) => [
                ("Width", len((b.x - a.x).abs())),
                ("Depth", len((b.y - a.y).abs())),
            ],
            Aim::Radius(a, e) => {
                let r = match Curve::arc(a, e, bulge_through(a, e, b)) {
                    Curve::Arc { radius, .. } => len(radius),
                    Curve::Line(..) => "∞".into(),
                };
                [("Radius", r), none]
            }
            Aim::Across(a, n) => [("Width", len((b - a).dot(n).abs())), none],
            Aim::Along(a, _) => [("Length", len(a.distance(b))), none],
        }
    }
}

// ---- walls ---------------------------------------------------------------

/// The walls along `path`, their location line on it, as the Wall tool's
/// settings make them. A closed path runs so that its outside is the
/// walls' exterior. Refused where a wall is too thick for how it bends.
pub fn walls_along(
    model: &Model,
    level: ElementId,
    state: &PlanState,
    path: DrawnPath,
) -> Result<Vec<Wall>, &'static str> {
    let path = match (path.closed, state.wall_flip) {
        (true, true) => path.anticlockwise().reversed(),
        (true, false) => path.anticlockwise(),
        _ => path,
    };
    path.pieces()
        .into_iter()
        .map(|(a, b, k)| {
            let mut w = crate::planview::new_wall(model, level, state, a, b);
            if k.abs() > 1e-9 {
                w.bulge = k;
                creabim_core::walls::set_location_line(model, &mut w, a, b);
                let (before, after) = (Curve::arc(a, b, k), w.curve());
                if let (Curve::Arc { center: c0, .. }, Curve::Arc { center, radius, .. }) =
                    (before, after)
                {
                    if radius < w.thickness / 2.0 + 0.005 || c0.distance(center) > 1e-3 {
                        return Err("The curve is too tight for a wall this thick: draw it wider, or pick a thinner wall.");
                    }
                }
            }
            Ok(w)
        })
        .collect()
}

/// Commit walls along `path`; the drafted line `source` goes with them
/// when the tool says so. The last of them is selected.
fn build(
    doc: &mut Document,
    level: ElementId,
    path: DrawnPath,
    label: &str,
    source: Option<ElementId>,
    state: &mut PlanState,
    selection: &mut Selection,
) -> Result<usize, ModelError> {
    let walls = match walls_along(doc.model(), level, state, path) {
        Ok(w) => w,
        Err(why) => {
            state.status = Some(why.into());
            return Ok(0);
        }
    };
    let mut tx = Transaction::new(label);
    if let Some(id) = source.filter(|_| state.ways.drop_line) {
        tx = tx.remove_cascade(doc.model(), id);
    }
    let n = walls.len();
    let mut last = None;
    for w in walls {
        let e = state.typed(doc.model(), Element::new("Wall", ElementKind::Wall(w)));
        last = Some(e.id);
        tx = tx.insert(e);
    }
    doc.commit(tx)?;
    if let Some(id) = last {
        selection.only(id);
    }
    Ok(n)
}

/// A click of the Wall tool at `p`.
pub fn wall_click(
    doc: &mut Document,
    level: ElementId,
    p: DVec2,
    state: &mut PlanState,
    selection: &mut Selection,
) -> Result<(), ModelError> {
    if let Some(Hold::Asking(square)) = state.ways.hold {
        ask_hold(doc.model(), level, p, square, state);
        return Ok(());
    }
    let way = state.ways.wall;
    if way.picks() || way == Way::ArcTwoTangents {
        return pick_click(doc, level, p, state, selection);
    }
    if !way.chains() {
        return shape_click(doc, level, way, p, state, selection);
    }
    let Some(start) = state.pending else {
        // an edge to run along may have been picked first
        let hold = state.ways.hold;
        state.ways.reset();
        state.ways.hold = hold;
        state.pending = Some(p);
        if way == Way::ArcCentre {
            state.ways.held = Some(p);
            state.status =
                Some("Arc about a centre: click where it starts, or type its radius.".into());
            return Ok(());
        }
        state.ways.first = Some(p);
        state.ways.dir = leaving(doc.model(), level, state.in_view, p);
        state.status = Some(chain_hint(state).into());
        return Ok(());
    };
    // the centre clicked first: this is where its arc starts
    if way == Way::ArcCentre && state.ways.first.is_none() {
        if p.distance(start) > SAME {
            state.ways.first = Some(p);
            state.ways.turn = 0.0;
            state.pending = Some(p);
            state.status = Some(chain_hint(state).into());
        }
        return Ok(());
    }
    // the start again: all the way round
    if let (Way::ArcCentre, Some(c)) = (way, state.ways.held) {
        if p.distance(start) < 1e-4 {
            if let Some(path) = drawpath::circle(c, start, 2) {
                build(doc, level, path, "Draw circle wall", None, state, selection)?;
            }
            state.pending = None;
            state.ways.reset();
            return Ok(());
        }
    }
    let w = &state.ways;
    match side(way, start, w.dir, w.held, w.turn, p) {
        Side::Held(q) => {
            state.ways.held = Some(q);
            state.ways.turn = 0.0;
            state.status = Some(chain_hint(state).into());
            Ok(())
        }
        Side::Done(end, k) => {
            // a slip of the hand is no wall
            if start.distance(end) < 0.05 {
                return Ok(());
            }
            lay(doc, level, start, end, k, state, selection)
        }
        Side::Nothing => {
            if way != Way::Line && p.distance(start) > SAME {
                state.status = Some("No arc goes there: click another point.".into());
            }
            Ok(())
        }
    }
}

/// One piece of a chain of walls, from `a` to `b`; the chain goes on from
/// its end, or ends where it began.
fn lay(
    doc: &mut Document,
    level: ElementId,
    a: DVec2,
    b: DVec2,
    bulge: f64,
    state: &mut PlanState,
    selection: &mut Selection,
) -> Result<(), ModelError> {
    let label = if bulge == 0.0 {
        "Draw wall"
    } else {
        "Draw arc wall"
    };
    let path = DrawnPath::piece(a, b, bulge);
    if build(doc, level, path, label, None, state, selection)? == 0 {
        return Ok(());
    }
    let first = state.ways.first;
    let w = &mut state.ways;
    w.laid.push(Laid {
        from: a,
        dir: w.dir,
        revision: doc.model().revision(),
    });
    w.held = None;
    w.turn = 0.0;
    w.hold = None;
    w.dir = Some(drawpath::end_direction(a, b, bulge));
    if w.laid.len() >= 2 && first.is_some_and(|f| f.distance(b) < 1e-4) {
        state.pending = None;
        state.ways.reset();
        state.status = Some("The walls close up. Click to start others.".into());
    } else {
        state.pending = Some(b);
        state.status = Some(chain_hint(state).into());
    }
    Ok(())
}

/// What the next click of a chain of walls is.
fn chain_hint(state: &PlanState) -> &'static str {
    let w = &state.ways;
    match (w.wall, w.held.is_some()) {
        (Way::Arc, false) => "Arc wall: click its end.",
        (Way::Arc, true) => "Arc wall: click a point it passes through, or type its radius.",
        (Way::ArcCentre, false) => "Arc about a centre: click its centre.",
        (Way::ArcCentre, true) => {
            "Arc about a centre: click its end; its start again makes a whole circle."
        }
        (Way::ArcTangent, _) if w.dir.is_none() => {
            "Nothing to go on from here: the first piece is straight, the next ones bend on from it."
        }
        (Way::ArcTangent, _) => "Tangent arc: click its end.",
        _ if w.laid.len() >= 2 => {
            "Click the next corner, or type a length. C closes the walls, Enter or right-click ends them, Backspace takes one back."
        }
        _ => "Click the next corner, or type a length, Tab, an angle and Enter. Enter or right-click ends the walls, Backspace takes one back.",
    }
}

/// A click of a whole shape of walls.
fn shape_click(
    doc: &mut Document,
    level: ElementId,
    way: Way,
    p: DVec2,
    state: &mut PlanState,
    selection: &mut Selection,
) -> Result<(), ModelError> {
    if let Some(path) = shape_step(way, p, state) {
        let label = match way {
            Way::Rectangle | Way::Turned => "Draw rectangle of walls",
            Way::Circle => "Draw circle wall",
            _ => "Draw curved walls",
        };
        let n = build(doc, level, path, label, None, state, selection)?;
        if n > 0 {
            state.status = Some(format!(
                "{n} walls, joined to each other. Click for another."
            ));
        }
    }
    Ok(())
}

/// How closely what the tool in hand makes follows an ellipse or a curve.
fn tolerance(state: &PlanState) -> f64 {
    match state.tool {
        Tool::Wall => drawpath::WALL_TOLERANCE,
        _ => drawpath::TOLERANCE,
    }
}

/// Take a click of a whole shape; the shape once it has all it needs.
pub fn shape_step(way: Way, p: DVec2, state: &mut PlanState) -> Option<DrawnPath> {
    let tolerance = tolerance(state);
    if state.pending.is_none() {
        state.ways.reset();
    }
    let w = &mut state.ways;
    let closes = way == Way::Curve && w.clicks.len() >= 3 && w.clicks[0].distance(p) < 1e-4;
    if !closes && w.clicks.last().is_some_and(|q| q.distance(p) < 0.005) {
        return None;
    }
    w.clicks.push(if closes { w.clicks[0] } else { p });
    let n = w.clicks.len();
    if closes || way.clicks() == Some(n) {
        let path = way.shape(&w.clicks, tolerance);
        if path.is_none() {
            // flat: that click does not count
            w.clicks.pop();
            return None;
        }
        state.ways.reset();
        state.pending = None;
        return path;
    }
    // typed lengths run from the centre, or from the last point
    state.pending = Some(match way {
        Way::Ellipse => w.clicks[0],
        _ => p,
    });
    state.status = Some(way.next(n).into());
    None
}

/// Enter, or a double-click: a smooth curve of the points clicked.
pub fn curve_done(way: Way, state: &mut PlanState) -> Option<DrawnPath> {
    if way != Way::Curve || state.ways.clicks.len() < 2 {
        return None;
    }
    let path = way.shape(&state.ways.clicks, tolerance(state));
    state.ways.reset();
    state.pending = None;
    path
}

/// Enter: a smooth curve is made, a chain of walls ends.
pub fn wall_enter(
    doc: &mut Document,
    level: ElementId,
    state: &mut PlanState,
    selection: &mut Selection,
) -> Result<bool, ModelError> {
    if let Some(path) = curve_done(state.ways.wall, state) {
        let n = build(
            doc,
            level,
            path,
            "Draw curved walls",
            None,
            state,
            selection,
        )?;
        if n > 0 {
            state.status = Some(format!(
                "{n} walls, joined to each other. Click for another."
            ));
        }
        return Ok(true);
    }
    if state.pending.is_none() && !state.ways.has_input() {
        return Ok(false);
    }
    state.pending = None;
    state.ways.reset();
    state.status = Some("The walls end here. Click to start others.".into());
    Ok(true)
}

/// C: a straight wall back to where the chain began.
pub fn wall_close(
    doc: &mut Document,
    level: ElementId,
    state: &mut PlanState,
    selection: &mut Selection,
) -> Result<bool, ModelError> {
    if state.ways.wall == Way::Curve && state.ways.clicks.len() >= 3 {
        let first = state.ways.clicks[0];
        shape_click(doc, level, Way::Curve, first, state, selection)?;
        return Ok(true);
    }
    let (Some(from), Some(first)) = (state.pending, state.ways.first) else {
        return Ok(false);
    };
    if state.ways.laid.len() < 2 || from.distance(first) < SAME {
        return Ok(false);
    }
    lay(doc, level, from, first, 0.0, state, selection)?;
    Ok(true)
}

/// Take back the last point of a whole shape.
pub fn click_back(way: Way, state: &mut PlanState) {
    let w = &mut state.ways;
    w.clicks.pop();
    state.pending = match way {
        Way::Ellipse => w.clicks.first().copied(),
        _ => w.clicks.last().copied(),
    };
    state.status = Some(way.next(w.clicks.len()).into());
}

/// Backspace: the last click, or the last wall of the chain, taken back.
pub fn wall_back(doc: &mut Document, state: &mut PlanState, selection: &mut Selection) -> bool {
    let w = &mut state.ways;
    if w.hold.take().is_some() || w.lines.pop().is_some() {
        return true;
    }
    if !w.clicks.is_empty() {
        let way = w.wall;
        click_back(way, state);
        return true;
    }
    if w.held.is_some() && w.first.is_some() {
        w.held = None;
        w.turn = 0.0;
        state.status = Some(chain_hint(state).into());
        return true;
    }
    if let Some(l) = w.laid.last().copied() {
        // only a wall just drawn: not an edit made since
        if l.revision != doc.model().revision() || !doc.undo() {
            return false;
        }
        w.laid.pop();
        w.dir = l.dir;
        state.pending = Some(l.from);
        if let Some(before) = w.laid.last_mut() {
            // undoing is an edit too
            before.revision = doc.model().revision();
        }
        if selection
            .active
            .is_some_and(|id| doc.model().get(id).is_none())
        {
            selection.clear();
        }
        state.status = Some("Took back a wall. Click the next corner.".into());
        return true;
    }
    if state.pending.take().is_some() {
        state.ways.reset();
        return true;
    }
    false
}

/// The keys of a wall being drawn: Enter, C, Backspace. Taken from the
/// frame's input, so no shortcut sees them. The error to show, if any.
pub fn wall_keys(
    ctx: &egui::Context,
    doc: &mut Document,
    level: ElementId,
    state: &mut PlanState,
    selection: &mut Selection,
) -> Option<ModelError> {
    if state.tool == Tool::RetainingWall {
        return crate::retainingui::keys(ctx, doc, level, state, selection);
    }
    if state.tool == Tool::Fence {
        return crate::fenceui::keys(ctx, doc, level, state, selection);
    }
    if state.tool != Tool::Wall
        || (state.pending.is_none() && !state.ways.has_input())
        || ctx.egui_wants_keyboard_input()
    {
        return None;
    }
    let (enter, close, back) = ctx.input_mut(|i| {
        let none = egui::Modifiers::NONE;
        (
            i.consume_key(none, egui::Key::Enter),
            i.consume_key(none, egui::Key::C),
            i.consume_key(none, egui::Key::Backspace),
        )
    });
    let r = if enter {
        wall_enter(doc, level, state, selection)
    } else if close {
        wall_close(doc, level, state, selection)
    } else if back {
        Ok(wall_back(doc, state, selection))
    } else {
        return None;
    };
    ctx.request_repaint();
    r.err()
}

/// Which way a wall or a drafted line leaves its end at `p`: what a
/// tangent arc goes on from.
fn leaving(model: &Model, level: ElementId, view: Option<ElementId>, p: DVec2) -> Option<DVec2> {
    let mut best: Option<(f64, DVec2)> = None;
    let mut try_path = |path: &DrawnPath, reach: f64| {
        let pieces = path.pieces();
        let (Some(a), Some(b), false) = (pieces.first(), pieces.last(), path.closed) else {
            return;
        };
        let ends = [
            (a.0, drawpath::end_direction(a.1, a.0, -a.2)),
            (b.1, drawpath::end_direction(b.0, b.1, b.2)),
        ];
        for (q, dir) in ends {
            let d = q.distance(p);
            if d <= reach && best.is_none_or(|(e, _)| d < e) {
                best = Some((d, dir));
            }
        }
    };
    for e in model.iter() {
        match &e.kind {
            ElementKind::Wall(w) if w.level == level => {
                // a snap may have taken the corner of its face
                try_path(
                    &DrawnPath::piece(w.start, w.end, w.bulge),
                    w.thickness / 2.0 + 0.002,
                );
            }
            ElementKind::Detail(d) if Some(d.view) == view => {
                if let Some(path) = drafted_path(d, drawpath::TOLERANCE) {
                    try_path(&path, 0.002);
                }
            }
            _ => {}
        }
    }
    best.map(|(_, d)| d)
}

// ---- lines picked ---------------------------------------------------------

/// A drafted line, polyline, arc, curve (within `tolerance`), circle or
/// fill as a path; none for the other drafted things.
pub fn drafted_path(d: &creabim_core::DetailItem, tolerance: f64) -> Option<DrawnPath> {
    let p = &d.points;
    match d.kind {
        DetailKind::Line(_) | DetailKind::Fill(_) | DetailKind::Region { .. } => {
            let mut pts = p.clone();
            pts.dedup_by(|a, b| a.distance(*b) < SAME);
            let ends = pts.len() > 3 && pts[0].distance(pts[pts.len() - 1]) < SAME;
            if ends {
                pts.pop();
            }
            let closed = ends || !matches!(d.kind, DetailKind::Line(_)) && pts.len() >= 3;
            (pts.len() >= 2).then(|| DrawnPath {
                bulges: vec![0.0; pts.len()],
                points: pts,
                closed,
            })
        }
        DetailKind::Arc(_) => match p[..] {
            [a, b, m, ..] => Some(DrawnPath::piece(a, b, bulge_through(a, b, m))),
            [a, b] => Some(DrawnPath::piece(a, b, 0.0)),
            _ => None,
        },
        DetailKind::Curve(_) => drawpath::spline(p, tolerance),
        DetailKind::Circle(_) => {
            let (c, r, start, sweep) = d.circle()?;
            let from = c + DVec2::from_angle(start) * r;
            if d.is_whole_circle() {
                return drawpath::circle(c, from, 4);
            }
            // no piece past half a turn
            let n = (sweep.abs() / std::f64::consts::PI).ceil().max(1.0);
            let step = sweep / n;
            Some(DrawnPath::open(
                (0..=n as usize)
                    .map(|i| c + DVec2::from_angle(start + step * i as f64) * r)
                    .collect(),
                vec![(step / 4.0).tan(); n as usize],
            ))
        }
        _ => None,
    }
}

/// A sketch lying flat as a path in plan.
fn sketch_path(sk: &creabim_core::Sketch) -> Option<DrawnPath> {
    if sk.plane.normal().z.abs() < 0.999 {
        return None;
    }
    let flat = |p: DVec2| sk.plane.to_model(p).truncate();
    if let Some(c) = sk.circle {
        return drawpath::circle(flat(c.center), flat(c.center + DVec2::X * c.radius), 4);
    }
    // seen from above, a plane facing down turns its arcs round
    let turn = sk.plane.normal().z.signum();
    (sk.points.len() >= 2).then(|| DrawnPath {
        points: sk.points.iter().map(|p| flat(*p)).collect(),
        bulges: (0..sk.segment_count())
            .map(|i| match sk.kind(i) {
                SegmentKind::Arc { bulge } => bulge * turn,
                SegmentKind::Line => 0.0,
            })
            .collect(),
        closed: sk.closed,
    })
}

/// A line found under a click.
struct Found {
    /// The element it is, when it is one that can go once walls stand
    /// along all of it.
    id: Option<ElementId>,
    path: DrawnPath,
    /// The piece of it nearest the click.
    piece: usize,
}

/// How far `p` lies from a line or an arc between `a` and `b`.
fn off_piece(a: DVec2, b: DVec2, bulge: f64, p: DVec2) -> f64 {
    Curve::arc(a, b, bulge)
        .points()
        .windows(2)
        .map(|w| off_segment(w[0], w[1], p))
        .fold(f64::INFINITY, f64::min)
}

fn off_segment(a: DVec2, b: DVec2, p: DVec2) -> f64 {
    let d = b - a;
    let t = if d.length_squared() > 0.0 {
        ((p - a).dot(d) / d.length_squared()).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (a + d * t).distance(p)
}

/// The lines drafted in `view` or lying in an underlay of it, and the
/// sketches on `level`, as paths.
fn drafted(
    model: &Model,
    level: ElementId,
    view: Option<ElementId>,
    tolerance: f64,
) -> Vec<(Option<ElementId>, DrawnPath)> {
    let mut out: Vec<(Option<ElementId>, DrawnPath)> = model
        .iter()
        .filter_map(|e| {
            let path = match &e.kind {
                ElementKind::Detail(d) if Some(d.view) == view => drafted_path(d, tolerance)?,
                ElementKind::Sketch(s) if s.level == Some(level) => sketch_path(s)?,
                _ => return None,
            };
            Some((Some(e.id), path))
        })
        .collect();
    if let Some(v) = view {
        use creabim_geom::plan::PlanItem;
        for over in [false, true] {
            for item in creabim_geom::refs::items(model, v, over) {
                match item {
                    PlanItem::Line { a, b, .. } => out.push((None, DrawnPath::piece(a, b, 0.0))),
                    PlanItem::Arc {
                        center,
                        radius,
                        start,
                        end,
                        ..
                    } => {
                        let at = |t: f64| center + DVec2::from_angle(t) * radius;
                        let sweep = end - start;
                        if sweep.abs() >= std::f64::consts::TAU - 1e-6 {
                            if let Some(c) = drawpath::circle(center, at(start), 4) {
                                out.push((None, c));
                            }
                        } else {
                            let k = (sweep / 4.0).tan();
                            out.push((None, DrawnPath::piece(at(start), at(end), k)));
                        }
                    }
                    _ => {}
                }
            }
        }
    }
    out
}

/// The line nearest `p` within `reach`, `except` a straight one already
/// picked.
fn found(
    model: &Model,
    level: ElementId,
    view: Option<ElementId>,
    p: DVec2,
    reach: f64,
    except: Option<(DVec2, DVec2)>,
) -> Option<Found> {
    let mut best: Option<(f64, Found)> = None;
    for (id, path) in drafted(model, level, view, drawpath::WALL_TOLERANCE) {
        for (i, (a, b, k)) in path.pieces().into_iter().enumerate() {
            let d = off_piece(a, b, k, p);
            if d > reach || best.as_ref().is_some_and(|(e, _)| d >= *e) {
                continue;
            }
            if except.is_some_and(|(q, r)| off_line(q, r, a) < 1e-4 && off_line(q, r, b) < 1e-4) {
                continue;
            }
            best = Some((
                d,
                Found {
                    id,
                    path: path.clone(),
                    piece: i,
                },
            ));
        }
    }
    best.map(|(_, f)| f)
}

fn off_line(a: DVec2, b: DVec2, p: DVec2) -> f64 {
    (p - a).perp_dot((b - a).normalize_or_zero()).abs()
}

/// The straight edge nearest `p`: a wall's (its centreline), a slab's or a
/// drafted line's; what a tangent arc touches and a piece runs parallel to.
fn edge_near(
    model: &Model,
    level: ElementId,
    view: Option<ElementId>,
    p: DVec2,
    except: Option<(DVec2, DVec2)>,
) -> Option<(DVec2, DVec2)> {
    let mut best: Option<(f64, (DVec2, DVec2))> = None;
    let mut take = |a: DVec2, b: DVec2, d: f64, reach: f64| {
        let same =
            except.is_some_and(|(q, r)| off_line(q, r, a) < 1e-4 && off_line(q, r, b) < 1e-4);
        if !same && a.distance(b) > SAME && d <= reach && best.is_none_or(|(e, _)| d < e) {
            best = Some((d, (a, b)));
        }
    };
    for e in model.iter() {
        match &e.kind {
            ElementKind::Wall(w) if w.level == level && !w.is_arc() => {
                let d = (off_segment(w.start, w.end, p) - w.thickness / 2.0).max(0.0);
                take(w.start, w.end, d, 0.1);
            }
            ElementKind::Slab(s) if s.level == level => {
                let n = s.boundary.len();
                for i in (0..n).filter(|i| s.bulge(*i).abs() < 1e-9) {
                    let (a, b) = (s.boundary[i], s.boundary[(i + 1) % n]);
                    take(a, b, off_segment(a, b, p), REACH);
                }
            }
            _ => {}
        }
    }
    for (_, path) in drafted(model, level, view, drawpath::TOLERANCE) {
        for (a, b, k) in path.pieces() {
            if k.abs() < 1e-9 {
                take(a, b, off_segment(a, b, p), REACH);
            }
        }
    }
    best.map(|(_, l)| l)
}

/// The edge clicked for the next piece to run parallel or square to.
fn ask_hold(model: &Model, level: ElementId, p: DVec2, square: bool, state: &mut PlanState) {
    let Some((a, b)) = edge_near(model, level, state.in_view, p, None) else {
        state.status = Some("Click a straight wall, an edge of a slab or a drafted line.".into());
        return;
    };
    let d = (b - a).normalize_or_zero();
    state.ways.hold = Some(Hold::Along(if square { d.perp() } else { d }, square));
    state.status = Some(
        if square {
            "The next straight piece is drawn square to that edge."
        } else {
            "The next straight piece is drawn parallel to that edge."
        }
        .into(),
    );
}

/// How close to a point clicked before a click takes it.
const NEAR: f64 = 0.05;

/// What a click of a path drawn corner by corner did (a retaining wall, a
/// fence).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PathClick {
    Nothing,
    /// It goes on: the next click is another.
    On,
    /// The last point again, or the first one closing it.
    Finish,
}

/// Which way a path leaves its last point.
fn path_dir(path: &DrawnPath) -> Option<DVec2> {
    path.pieces()
        .last()
        .map(|(a, b, k)| drawpath::end_direction(*a, *b, *k))
}

/// A click at `p` of a path drawn corner by corner, its pieces straight or
/// in arcs by [`Ways::side`].
pub fn path_click(
    path: &mut DrawnPath,
    ways: &mut Ways,
    pending: &mut Option<DVec2>,
    p: DVec2,
) -> PathClick {
    let Some(last) = path.points.last().copied() else {
        let hold = ways.hold;
        ways.reset();
        ways.hold = hold;
        ways.first = Some(p);
        *path = DrawnPath::open(vec![p], vec![]);
        *pending = Some(p);
        return PathClick::On;
    };
    let (first, n) = (path.points[0], path.points.len());
    if ways.held.is_none() {
        if n >= 2 && last.distance(p) < NEAR {
            return PathClick::Finish;
        }
        if ways.side == Way::Line && n >= 3 && first.distance(p) < 2.0 * NEAR {
            path_close(path);
            return PathClick::Finish;
        }
    }
    match side(ways.side, last, path_dir(path), ways.held, ways.turn, p) {
        Side::Held(q) => {
            ways.held = Some(q);
            ways.turn = 0.0;
        }
        Side::Done(end, k) if last.distance(end) >= NEAR => {
            ways.held = None;
            ways.turn = 0.0;
            ways.hold = None;
            path.bulges.push(k);
            // an arc that ends where the path began closes it
            if n >= 2 && end.distance(first) < 2.0 * NEAR {
                path.closed = true;
                return PathClick::Finish;
            }
            path.points.push(end);
            ways.dir = path_dir(path);
            *pending = Some(end);
        }
        _ => return PathClick::Nothing,
    }
    PathClick::On
}

/// Back to where a path began with a straight piece.
pub fn path_close(path: &mut DrawnPath) {
    path.bulges.push(0.0);
    path.closed = true;
}

/// Take back a path's last click.
pub fn path_back(path: &mut DrawnPath, ways: &mut Ways, pending: &mut Option<DVec2>) {
    if ways.hold.take().is_some() || ways.held.take().is_some() {
        return;
    }
    path.points.pop();
    path.bulges.pop();
    *pending = path.points.last().copied();
    ways.dir = path_dir(path);
    if pending.is_none() {
        ways.reset();
    }
}

/// `path` with the piece a click at `p` would add; none before its first
/// point.
pub fn path_to(path: &DrawnPath, ways: &Ways, p: DVec2) -> Option<DrawnPath> {
    let last = path.points.last().copied()?;
    let g = side_ghost(ways.side, last, path_dir(path), ways.held, ways.turn, p);
    let mut path = path.clone();
    if let Some((_, b, k)) = g.paths.first().and_then(|g| g.pieces().first().copied()) {
        if last.distance(b) > 0.02 {
            path.points.push(b);
            path.bulges.push(k);
        }
    }
    Some(path)
}

/// What the next click of a path in arcs is; none for a straight piece.
pub fn path_hint(ways: &Ways) -> Option<&'static str> {
    Some(match (ways.side, ways.held.is_some()) {
        (Way::Arc, false) => "Arc: click its end, then a point it passes through.",
        (Way::Arc, true) => "Arc: click a point it passes through, or type its radius.",
        (Way::ArcCentre, false) => "Arc about a centre: click its centre, then its end.",
        (Way::ArcCentre, true) => "Arc about a centre: click its end.",
        (Way::ArcTangent, _) => "Tangent arc: click its end.",
        _ => return None,
    })
}

/// A key pressed while a path is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PathStep {
    Finish,
    Close,
    Back,
}

pub fn path_key(ctx: &egui::Context) -> Option<PathStep> {
    ctx.input_mut(|i| {
        [
            (egui::Key::Enter, PathStep::Finish),
            (egui::Key::C, PathStep::Close),
            (egui::Key::Backspace, PathStep::Back),
        ]
        .into_iter()
        .find(|(k, _)| i.consume_key(egui::Modifiers::NONE, *k))
        .map(|k| k.1)
    })
}

/// The palette of ways of a path, their actions under `head`; `line` says
/// what a straight one asks for.
pub fn path_choices(state: &PlanState, head: &str, line: &'static str) -> Vec<Choice> {
    Way::SIDES
        .iter()
        .enumerate()
        .map(|(i, w)| Choice {
            id: format!("{head}:{i}"),
            label: w.label(),
            hint: match w {
                Way::Line => line,
                Way::Arc => "The next piece is an arc: click its end, then a point on it",
                Way::ArcCentre => "The next piece is an arc: click its centre, then its end",
                _ => "The next piece goes on smoothly from the one before: click its end",
            },
            icon: w.icon(),
            on: state.ways.side == *w,
        })
        .collect()
}

/// Pick way number `arg` of [`Way::SIDES`]; false when there is none.
pub fn path_way(ways: &mut Ways, arg: &str) -> bool {
    let Some(w) = arg.parse::<usize>().ok().and_then(|i| Way::SIDES.get(i)) else {
        return false;
    };
    ways.side = *w;
    ways.held = None;
    ways.turn = 0.0;
    ways.hold = None;
    true
}

/// The same, for a click of an outline tool or its outline. True when the
/// click was for that.
pub fn hold_click(model: &Model, level: ElementId, p: DVec2, state: &mut PlanState) -> bool {
    match state.ways.hold {
        Some(Hold::Asking(square)) => {
            ask_hold(model, level, p, square, state);
            true
        }
        _ => false,
    }
}

/// A click of a way that picks lines.
fn pick_click(
    doc: &mut Document,
    level: ElementId,
    p: DVec2,
    state: &mut PlanState,
    selection: &mut Selection,
) -> Result<(), ModelError> {
    let way = state.ways.wall;
    let view = state.in_view;
    state.pending = None;
    match way {
        Way::PickLine | Way::PickShape => {
            let Some(f) = found(doc.model(), level, view, p, REACH, None) else {
                state.status = Some(
                    "No drafted line there: click a line, an arc, a circle, a curve or a polyline drawn in this plan, or a line of its underlay."
                        .into(),
                );
                return Ok(());
            };
            let whole = way == Way::PickShape || f.path.pieces().len() == 1;
            // a circle, an ellipse or a curve has no one side to pick
            let smooth = f.path.bulges.iter().all(|k| k.abs() > 1e-9);
            let (path, source) = if whole || smooth {
                (f.path, f.id)
            } else {
                let (a, b, k) = f.path.pieces()[f.piece];
                (DrawnPath::piece(a, b, k), None)
            };
            let n = build(
                doc,
                level,
                path,
                "Walls along a line",
                source,
                state,
                selection,
            )?;
            if n > 0 {
                state.status = Some(format!("Walls along the line: {n}. Click another line."));
            }
            Ok(())
        }
        Way::Between => {
            let first = state.ways.lines.first().copied();
            let reach = if first.is_some() { REACH_ACROSS } else { REACH };
            let line = found(doc.model(), level, view, p, reach, first)
                .map(|f| f.path.pieces()[f.piece])
                .filter(|(_, _, k)| k.abs() < 1e-9);
            let Some((a, b, _)) = line else {
                state.status = Some(
                    "Click a straight drafted line, a side of a polyline, or a line of an underlay."
                        .into(),
                );
                return Ok(());
            };
            let Some(l1) = first else {
                state.ways.lines.push((a, b));
                state.status = Some(way.next(1).into());
                return Ok(());
            };
            state.ways.lines.clear();
            match drawpath::between(l1, (a, b)) {
                Err(why) => {
                    use creabim_core::drawpath::NotBetween as N;
                    state.status = Some(
                        match why {
                            N::NotParallel => "The two lines are not parallel: click two that run side by side.",
                            N::OnOneAnother => "The two lines lie on one another: click the second one across from the first.",
                            N::NotSideBySide => "The two lines do not run side by side: the wall goes where both are.",
                        }
                        .into(),
                    );
                    Ok(())
                }
                Ok(((a, b), gap)) => between_wall(doc, level, a, b, gap, state, selection),
            }
        }
        _ => {
            // an arc touching two lines
            if state.ways.lines.len() < 2 {
                let first = state.ways.lines.first().copied();
                let Some(l) = edge_near(doc.model(), level, view, p, first) else {
                    state.status =
                        Some("Click a straight wall, an edge of a slab or a drafted line.".into());
                    return Ok(());
                };
                state.ways.lines.push(l);
                state.status = Some(way.next(state.ways.lines.len()).into());
                return Ok(());
            }
            let (l1, l2) = (state.ways.lines[0], state.ways.lines[1]);
            let Some(path) = drawpath::two_tangents(l1, l2, p) else {
                state.status = Some(
                    "No arc touches both lines and passes there: click a point between them."
                        .into(),
                );
                return Ok(());
            };
            if build(doc, level, path, "Draw arc wall", None, state, selection)? > 0 {
                state.ways.lines.clear();
                state.status = Some("Arc wall placed. Click two lines for another.".into());
            }
            Ok(())
        }
    }
}

/// The wall half way between two lines `gap` apart, whatever line the tool
/// draws on.
fn between_wall(
    doc: &mut Document,
    level: ElementId,
    a: DVec2,
    b: DVec2,
    gap: f64,
    state: &mut PlanState,
    selection: &mut Selection,
) -> Result<(), ModelError> {
    let mut w = crate::planview::new_wall(doc.model(), level, state, a, b);
    (w.start, w.end) = (a, b);
    let thick = w.thickness;
    let e = state.typed(doc.model(), Element::new("Wall", ElementKind::Wall(w)));
    let id = e.id;
    doc.commit(Transaction::new("Wall between two lines").insert(e))?;
    selection.only(id);
    state.status = Some(if (thick - gap).abs() > 0.001 {
        format!(
            "The wall is half way between the lines, but it is {} thick and they are {} apart: pick a type that thick to fill the gap.",
            crate::units::len(thick),
            crate::units::len(gap)
        )
    } else {
        "The wall fills the gap between the lines. Click two others.".into()
    });
    Ok(())
}

/// The smallest closed drafted shape round `p`, for a slab or another
/// outline along it.
pub fn shape_round(
    model: &Model,
    level: ElementId,
    view: Option<ElementId>,
    p: DVec2,
) -> Option<(Option<ElementId>, DrawnPath)> {
    drafted(model, level, view, drawpath::TOLERANCE)
        .into_iter()
        .filter(|(_, path)| path.closed)
        .map(|(id, path)| {
            let line = path.line();
            (id, path, line)
        })
        .filter(|(_, _, line)| creabim_core::polygon::contains(line, p))
        .map(|(id, path, line)| {
            let area = creabim_core::polygon::signed_area2(&line).abs();
            (id, path, area)
        })
        .min_by(|a, b| a.2.total_cmp(&b.2))
        .map(|(id, path, _)| (id, path))
}

// ---- drawing the ghost ----------------------------------------------------

/// Draw a ghost: its paths, both faces of the walls it would make when
/// `walls` gives them, its thin line and its size by the pointer.
pub fn draw_ghost(
    painter: &egui::Painter,
    project: &dyn Fn(DVec2) -> Option<Pos2>,
    g: &Ghost,
    walls: Option<&[Wall]>,
    p: DVec2,
) {
    let accent = crate::theme::interaction();
    let line = |pts: &[DVec2], w: f32| {
        let scr: Option<Vec<Pos2>> = pts.iter().map(|q| project(*q)).collect();
        if let Some(scr) = scr {
            painter.add(egui::Shape::line(scr, Stroke::new(w, accent)));
        }
    };
    for path in &g.paths {
        line(&path.line(), 2.0);
    }
    for w in walls.unwrap_or_default() {
        let pts = w.curve().points();
        for side in [-0.5, 0.5] {
            line(&crate::planview::offset_line(&pts, side * w.thickness), 1.0);
        }
    }
    if let Some((Some(a), Some(b))) = g.thin.map(|(a, b)| (project(a), project(b))) {
        painter.extend(egui::Shape::dashed_line(
            &[a, b],
            Stroke::new(1.0, accent.gamma_multiply(0.6)),
            6.0,
            4.0,
        ));
        painter.circle_stroke(a, 4.0, Stroke::new(1.5, accent));
    }
    if let (Some(s), false) = (project(p), g.text.is_empty()) {
        painter.text(
            s + egui::vec2(12.0, -12.0),
            egui::Align2::LEFT_BOTTOM,
            &g.text,
            egui::FontId::proportional(13.0),
            accent,
        );
    }
}

/// The lines picked so far, and where the chain of walls would close.
pub fn draw_marks(
    painter: &egui::Painter,
    project: &dyn Fn(DVec2) -> Option<Pos2>,
    state: &PlanState,
    p: Option<DVec2>,
) {
    let accent = crate::theme::interaction();
    for (a, b) in &state.ways.lines {
        if let (Some(a), Some(b)) = (project(*a), project(*b)) {
            painter.line_segment([a, b], Stroke::new(3.0, accent.gamma_multiply(0.7)));
        }
    }
    let w = &state.ways;
    let first = match state.tool {
        Tool::RetainingWall if state.members.retaining.path.points.len() >= 3 => w.first,
        Tool::Fence if state.members.fence.path.points.len() >= 3 => w.first,
        Tool::Wall if w.laid.len() >= 2 && w.held.is_none() => w.first,
        _ if shape_way(state) == Some(Way::Curve) && w.clicks.len() >= 3 => {
            w.clicks.first().copied()
        }
        _ => None,
    };
    if let Some((f, s)) = first.and_then(|f| Some((f, project(f)?))) {
        let on = p.is_some_and(|p| p.distance(f) < 1e-4);
        painter.circle_stroke(
            s,
            if on { 10.0 } else { 6.0 },
            Stroke::new(if on { 2.5 } else { 1.5 }, accent),
        );
        if on {
            painter.text(
                s + egui::vec2(14.0, -14.0),
                egui::Align2::LEFT_BOTTOM,
                crate::i18n::tr("outline\u{4}Close"),
                egui::FontId::proportional(13.0),
                accent,
            );
        }
    }
}

// ---- the palette ----------------------------------------------------------

/// A button of the palette.
pub struct Choice {
    /// The action it runs (as the top bar's menu does).
    pub id: String,
    pub label: &'static str,
    pub hint: &'static str,
    pub icon: &'static str,
    pub on: bool,
}

/// The ways of the tool in hand; none for a tool that has no choice of
/// them.
pub fn choices(state: &PlanState) -> Vec<Choice> {
    if state.tool == Tool::Wall {
        return Way::WALLS
            .iter()
            .enumerate()
            .map(|(i, w)| Choice {
                id: format!("wall.way:{i}"),
                label: w.label(),
                hint: w.hint(),
                icon: w.icon(),
                on: state.ways.wall == *w,
            })
            .collect();
    }
    if state.tool == Tool::RetainingWall {
        return crate::retainingui::choices(state);
    }
    if state.tool == Tool::Fence {
        return crate::fenceui::choices(state);
    }
    let redrawing = state.outline.as_ref().is_some_and(|o| !o.is_wall());
    if !state.tool.draws_outline() && !redrawing {
        return vec![];
    }
    let modes = state.tool.draws_outline();
    let polygon = !modes || state.slab_mode == SlabMode::Polygon;
    let mut out: Vec<Choice> = Way::SIDES
        .iter()
        .enumerate()
        .map(|(i, w)| Choice {
            id: format!("slab.side:{i}"),
            label: match w {
                Way::Line => "Straight sides",
                w => w.label(),
            },
            hint: match w {
                Way::Line => "Click the outline's corners",
                Way::Arc => "The next side is an arc: click its end, then a point on it",
                Way::ArcCentre => "The next side is an arc: click its centre, then its end",
                _ => "The next side goes on smoothly from the one before: click its end",
            },
            icon: w.icon(),
            on: polygon && state.ways.side == *w,
        })
        .collect();
    if modes && !crate::roomtool::draws_line(state) {
        out.extend(
            SlabMode::ALL
                .iter()
                .enumerate()
                .filter(|(_, m)| **m != SlabMode::Polygon)
                .map(|(i, m)| Choice {
                    id: format!("slab.mode:{i}"),
                    label: m.label(),
                    hint: m.hint_for(state.tool),
                    icon: match way_of(*m) {
                        Some(w) => w.icon(),
                        None if *m == SlabMode::FillRoom => "way-inside",
                        None => "way-pick-shape",
                    },
                    on: state.slab_mode == *m,
                }),
        );
    }
    out
}

/// Does the tool in hand draw straight pieces now, which can be held
/// parallel or square to an edge?
fn straight_now(state: &PlanState) -> bool {
    match state.tool {
        Tool::Wall => state.ways.wall == Way::Line,
        t if t.draws_path() => state.ways.side == Way::Line,
        _ => state.ways.side == Way::Line && state.slab_mode == SlabMode::Polygon,
    }
}

const BUTTON: f32 = 28.0;

/// The palette over the view `rect`, while a tool with ways to choose is
/// in hand. The action picked, for the app to run.
pub fn palette(ctx: &egui::Context, rect: egui::Rect, state: &mut PlanState) -> Option<String> {
    let items = choices(state);
    if items.is_empty() || state.ways.hidden {
        return None;
    }
    let at = state.ways.at.unwrap_or([10.0, 10.0]);
    let mut asked = None;
    let straight = straight_now(state);
    let area = egui::Area::new(egui::Id::new("draw ways"))
        .order(egui::Order::Foreground)
        .constrain_to(rect.shrink(4.0))
        .fixed_pos(rect.left_top() + Vec2::new(at[0], at[1]))
        .show(ctx, |ui| {
            let mut moved = Vec2::ZERO;
            egui::Frame::menu(ui.style())
                .inner_margin(egui::Margin::same(3))
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing = Vec2::splat(2.0);
                    // in a narrow view on two rows, clear of its buttons
                    ui.set_max_width((rect.width() - at[0] - 56.0).max(180.0));
                    ui.horizontal_wrapped(|ui| {
                        moved = grip(ui);
                        if state.ways.folded {
                            if let Some(c) = items.iter().find(|c| c.on).or(items.first()) {
                                let tip = format!(
                                    "{} · {}",
                                    crate::i18n::tr(c.label),
                                    crate::i18n::tr("Show all the ways of drawing")
                                );
                                if button(ui, c.icon, true, &tip) {
                                    state.ways.folded = false;
                                }
                            }
                            return;
                        }
                        for c in &items {
                            let tip = format!(
                                "{}: {}",
                                crate::i18n::tr(c.label),
                                crate::i18n::tr(c.hint)
                            );
                            if button(ui, c.icon, c.on, &tip) {
                                asked = Some(c.id.clone());
                            }
                        }
                        if straight {
                            ui.separator();
                            for (square, icon, tip) in [
                                (false, "way-parallel", "Parallel: click an edge, the next straight piece runs along it"),
                                (true, "way-square", "Perpendicular: click an edge, the next straight piece runs square to it"),
                            ] {
                                let on = match state.ways.hold {
                                    Some(Hold::Asking(s) | Hold::Along(_, s)) => s == square,
                                    None => false,
                                };
                                if button(ui, icon, on, &crate::i18n::tr(tip)) {
                                    state.ways.hold = (!on).then_some(Hold::Asking(square));
                                    if !on {
                                        state.status = Some("Click the edge the next piece follows.".into());
                                    }
                                }
                            }
                        }
                        if state.tool == Tool::Wall
                            && matches!(state.ways.wall, Way::PickLine | Way::PickShape)
                        {
                            ui.separator();
                            if button(ui, "trash-2", state.ways.drop_line, &crate::i18n::tr("Delete the drafted line once walls stand along all of it")) {
                                state.ways.drop_line = !state.ways.drop_line;
                            }
                        }
                        ui.separator();
                        if button(ui, "chevron-left", false, &crate::i18n::tr("Fold the palette to the way in use")) {
                            state.ways.folded = true;
                        }
                        if button(ui, "x", false, &crate::i18n::tr("Hide the palette; Ways palette in the bar above shows it again")) {
                            state.ways.hidden = true;
                        }
                    });
                });
            moved
        });
    if area.inner != Vec2::ZERO {
        // kept from the view's corner, inside it
        let p = area.response.rect.min + area.inner - rect.left_top();
        state.ways.at = Some([p.x.max(0.0), p.y.max(0.0)]);
    }
    asked
}

/// The dots the palette is dragged by; how far it was dragged this frame.
fn grip(ui: &mut egui::Ui) -> Vec2 {
    let (r, resp) = ui.allocate_exact_size(Vec2::new(12.0, BUTTON), egui::Sense::drag());
    let c = ui.visuals().weak_text_color();
    for x in [-2.5, 2.5] {
        for y in [-5.0, 0.0, 5.0] {
            ui.painter()
                .circle_filled(r.center() + Vec2::new(x, y), 1.2, c);
        }
    }
    resp.on_hover_cursor(egui::CursorIcon::Grab)
        .on_hover_text(crate::i18n::tr("Drag to move the palette"))
        .drag_delta()
}

fn button(ui: &mut egui::Ui, icon: &str, on: bool, tip: &str) -> bool {
    let (r, resp) = ui.allocate_exact_size(Vec2::splat(BUTTON), egui::Sense::click());
    let v = ui.visuals();
    let fill = if on {
        v.selection.bg_fill.gamma_multiply(0.45)
    } else if resp.hovered() {
        v.widgets.hovered.weak_bg_fill
    } else {
        egui::Color32::TRANSPARENT
    };
    ui.painter().rect_filled(r, 5.0, fill);
    if on {
        ui.painter().rect_stroke(
            r,
            5.0,
            Stroke::new(1.0, v.selection.bg_fill),
            egui::StrokeKind::Inside,
        );
    }
    crate::svgicon::paint(ui.painter(), r.shrink(4.0), icon, v.text_color());
    resp.on_hover_text(tip).clicked()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(x: f64, y: f64) -> DVec2 {
        DVec2::new(x, y)
    }

    struct Bench {
        doc: Document,
        level: ElementId,
        state: PlanState,
        sel: Selection,
        old: std::collections::HashSet<ElementId>,
    }

    impl Bench {
        fn new(tool: Tool) -> Bench {
            let doc = Document::from_model(creabim_core::starter::starter_house());
            let (level, view) = doc
                .model()
                .iter()
                .find_map(|e| match &e.kind {
                    ElementKind::View(v) => match v.kind {
                        creabim_core::ViewKind::Plan { level, .. } => Some((level, e.id)),
                        _ => None,
                    },
                    _ => None,
                })
                .unwrap();
            let mut state = PlanState::default();
            state.tool = tool;
            state.in_view = Some(view);
            Bench {
                old: doc.model().iter().map(|e| e.id).collect(),
                doc,
                level,
                state,
                sel: Selection::default(),
            }
        }

        fn wall(&mut self, way: Way, clicks: &[(f64, f64)]) -> &mut Bench {
            pick_wall(&mut self.state, way, true);
            for &(x, y) in clicks {
                // the plan follows the pointer before it takes the click
                let from = self.state.pending;
                self.state.ways.track(from, v(x, y));
                wall_click(
                    &mut self.doc,
                    self.level,
                    v(x, y),
                    &mut self.state,
                    &mut self.sel,
                )
                .unwrap();
            }
            self
        }

        fn slab(&mut self, mode: SlabMode, clicks: &[(f64, f64)]) -> &mut Bench {
            self.state.slab_mode = mode;
            for &(x, y) in clicks {
                crate::slabtool::click(
                    &mut self.doc,
                    self.level,
                    v(x, y),
                    &mut self.state,
                    &mut self.sel,
                )
                .unwrap();
            }
            self
        }

        fn draft(&mut self, kind: DetailKind, pts: &[(f64, f64)]) -> ElementId {
            let d = creabim_core::DetailItem {
                view: self.state.in_view.unwrap(),
                kind,
                points: pts.iter().map(|p| v(p.0, p.1)).collect(),
                width: 0.0,
                flip: false,
                of: None,
            };
            let e = Element::new("Line", ElementKind::Detail(d));
            let id = e.id;
            self.old.insert(id);
            self.doc.commit(Transaction::new("Draw").insert(e)).unwrap();
            id
        }

        fn walls(&self) -> Vec<Wall> {
            let m = self.doc.model();
            m.iter()
                .filter(|e| !self.old.contains(&e.id))
                .filter_map(|e| match &e.kind {
                    ElementKind::Wall(w) => Some(w.clone()),
                    _ => None,
                })
                .collect()
        }

        /// The area of the one slab drawn.
        fn area(&self) -> f64 {
            let m = self.doc.model();
            let slabs: Vec<_> = m
                .iter()
                .filter(|e| !self.old.contains(&e.id))
                .filter_map(|e| match &e.kind {
                    ElementKind::Slab(s) => Some(s),
                    _ => None,
                })
                .collect();
            assert_eq!(slabs.len(), 1);
            let path = DrawnPath {
                points: slabs[0].boundary.clone(),
                bulges: slabs[0].bulges.clone(),
                closed: true,
            };
            creabim_core::polygon::signed_area2(&path.line()).abs() / 2.0
        }
    }

    /// Every wall starts where another ends.
    fn ring(walls: &[Wall]) {
        for w in walls {
            assert!(walls.iter().any(|o| o.start.distance(w.end) < 1e-6));
        }
    }

    #[test]
    fn whole_shapes_become_walls_that_close() {
        let r2 = 2.0_f64.sqrt();
        for (way, clicks, n) in [
            (Way::Rectangle, vec![(50.0, 0.0), (54.0, 3.0)], 4),
            (
                Way::Turned,
                vec![(50.0, 0.0), (53.0, 3.0), (50.0 - r2, r2)],
                4,
            ),
            (Way::Circle, vec![(50.0, 0.0), (53.0, 0.0)], 4),
        ] {
            let mut b = Bench::new(Tool::Wall);
            let w = b.wall(way, &clicks).walls();
            assert_eq!(w.len(), n, "{way:?}");
            ring(&w);
            assert!(b.state.pending.is_none() && !b.state.ways.has_input());
            // one step to undo
            assert!(b.doc.undo());
            assert!(b.walls().is_empty());
        }
        let mut b = Bench::new(Tool::Wall);
        let w = b
            .wall(Way::Ellipse, &[(50.0, 0.0), (54.0, 0.0), (50.0, 2.0)])
            .walls();
        assert!(w.len() >= 8 && w.len() <= 24, "{}", w.len());
        ring(&w);
        let mut b = Bench::new(Tool::Wall);
        let round = [
            (50.0, 0.0),
            (56.0, 0.0),
            (56.0, 5.0),
            (50.0, 5.0),
            (50.0, 0.0),
        ];
        let w = b.wall(Way::Curve, &round).walls();
        assert!(w.len() >= 4);
        ring(&w);
    }

    #[test]
    fn a_run_mixes_straight_walls_and_arcs_and_closes() {
        let mut b = Bench::new(Tool::Wall);
        b.wall(Way::Line, &[(50.0, 0.0), (54.0, 0.0)]);
        // on smoothly: half a turn up
        b.wall(Way::ArcTangent, &[(54.0, 4.0)]);
        // about a centre: a quarter back down
        b.wall(Way::ArcCentre, &[(54.0, 2.0), (52.0, 2.0)]);
        let w = b.walls();
        assert_eq!(w.len(), 3);
        let half = w.iter().find(|w| w.end.distance(v(54.0, 4.0)) < 1e-6);
        assert!((half.unwrap().bulge.abs() - 1.0).abs() < 1e-6);
        let quarter = w.iter().find(|w| w.end.distance(v(52.0, 2.0)) < 1e-6);
        let k = quarter.unwrap().bulge.abs();
        assert!((k - (std::f64::consts::PI / 8.0).tan()).abs() < 1e-6, "{k}");
        // the last one back, and closed
        assert!(wall_back(&mut b.doc, &mut b.state, &mut b.sel));
        assert_eq!(b.walls().len(), 2);
        assert!(b.state.pending.unwrap().distance(v(54.0, 4.0)) < 1e-6);
        assert!(wall_close(&mut b.doc, b.level, &mut b.state, &mut b.sel).unwrap());
        let w = b.walls();
        assert_eq!(w.len(), 3);
        ring(&w);
        assert!(b.state.pending.is_none());
    }

    #[test]
    fn a_centre_arc_back_to_its_start_is_a_circle() {
        let mut b = Bench::new(Tool::Wall);
        let w = b
            .wall(Way::ArcCentre, &[(50.0, 0.0), (52.0, 0.0), (52.0, 0.0)])
            .walls();
        assert!(w.len() >= 2, "{}", w.len());
        ring(&w);
    }

    #[test]
    fn walls_go_along_what_is_drafted() {
        let line = || DetailKind::Line(Default::default());
        let mut b = Bench::new(Tool::Wall);
        let id = b.draft(line(), &[(50.0, 0.0), (54.0, 0.0), (54.0, 3.0)]);
        b.wall(Way::PickLine, &[(52.0, 0.01)]);
        assert_eq!(b.walls().len(), 1);
        b.state.ways.drop_line = true;
        b.wall(Way::PickShape, &[(54.0, 1.0)]);
        assert_eq!(b.walls().len(), 3);
        assert!(b.doc.model().get(id).is_none(), "the line goes");
        // half way between two lines
        let mut b = Bench::new(Tool::Wall);
        b.draft(line(), &[(50.0, 0.0), (54.0, 0.0)]);
        b.draft(line(), &[(50.0, 0.3), (54.0, 0.3)]);
        b.wall(Way::Between, &[(52.0, 0.0), (52.0, 0.3)]);
        let w = b.walls();
        assert_eq!(w.len(), 1);
        assert!((w[0].start.y - 0.15).abs() < 1e-6, "{}", w[0].start);
        // rounding a corner of two lines off
        let mut b = Bench::new(Tool::Wall);
        b.draft(line(), &[(50.0, 0.0), (54.0, 0.0)]);
        b.draft(line(), &[(50.0, 0.0), (50.0, 4.0)]);
        let k = 1.0 - 0.5_f64.sqrt();
        b.wall(
            Way::ArcTwoTangents,
            &[(52.0, 0.0), (50.0, 2.0), (50.0 + k, k)],
        );
        let w = b.walls();
        assert_eq!(w.len(), 1);
        assert!(w[0].is_arc() && (w[0].start.distance(w[0].end) - 2.0_f64.sqrt()).abs() < 1e-6);
    }

    #[test]
    fn a_piece_runs_square_to_the_edge_picked() {
        let mut b = Bench::new(Tool::Wall);
        b.draft(
            DetailKind::Line(Default::default()),
            &[(50.0, 0.0), (53.0, 3.0)],
        );
        b.wall(Way::Line, &[(60.0, 0.0)]);
        b.state.ways.hold = Some(Hold::Asking(true));
        b.wall(Way::Line, &[(51.0, 1.0)]);
        assert_eq!(b.walls().len(), 0, "that click picks the edge");
        let Some(Hold::Along(d, true)) = b.state.ways.hold else {
            panic!("held");
        };
        assert!(d.dot(v(1.0, 1.0)).abs() < 1e-9);
    }

    #[test]
    fn slabs_are_drawn_in_the_same_shapes() {
        let pi = std::f64::consts::PI;
        for (mode, clicks, area) in [
            (SlabMode::Rectangle, vec![(50.0, 0.0), (54.0, 3.0)], 12.0),
            (
                SlabMode::Turned,
                vec![(50.0, 0.0), (53.0, 3.0), (49.0, 1.0)],
                6.0,
            ),
            (SlabMode::Circle, vec![(50.0, 0.0), (52.0, 0.0)], 4.0 * pi),
            (
                SlabMode::Ellipse,
                vec![(50.0, 0.0), (54.0, 0.0), (50.0, 2.0)],
                8.0 * pi,
            ),
        ] {
            let got = Bench::new(Tool::Slab).slab(mode, &clicks).area();
            assert!(
                (got / area - 1.0).abs() < 0.01,
                "{mode:?}: {got} for {area}"
            );
        }
    }
}
