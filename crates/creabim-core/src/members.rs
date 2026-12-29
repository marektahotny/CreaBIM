//! Building elements with a parametric shape: columns, beams, roofs, stairs
//! and railings. Each one hangs off a level, like walls and slabs, and is
//! described by a few numbers; their meshes are built in `creabim-geom`.
//!
//! This module holds the data and the plain geometry (stair risers and
//! flights, roof planes, railing paths) so it can be tested without meshes.

use crate::{Element, ElementId, ElementKind, Model, Xform};
use glam::{DVec2, DVec3};
use serde::{Deserialize, Serialize};

/// The cross-section of a column.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Profile {
    /// `width` along the column's own x axis, `depth` along its y.
    Rectangle {
        width: f64,
        depth: f64,
    },
    Round {
        diameter: f64,
    },
}

impl Profile {
    /// The outline in plan, counter-clockwise, about `center` and turned
    /// `rotation` degrees. Round profiles come back as 24 sides.
    pub fn outline(&self, center: DVec2, rotation: f64) -> Vec<DVec2> {
        let turn = DVec2::from_angle(rotation.to_radians());
        match *self {
            Profile::Rectangle { width, depth } => {
                let (x, y) = (width / 2.0, depth / 2.0);
                [(-x, -y), (x, -y), (x, y), (-x, y)]
                    .iter()
                    .map(|&(a, b)| center + turn.rotate(DVec2::new(a, b)))
                    .collect()
            }
            Profile::Round { diameter } => (0..ROUND_SIDES)
                .map(|i| {
                    let a = std::f64::consts::TAU * i as f64 / ROUND_SIDES as f64;
                    center + DVec2::from_angle(a) * diameter / 2.0
                })
                .collect(),
        }
    }

    /// Cross-section area, exact for round profiles.
    pub fn area(&self) -> f64 {
        match *self {
            Profile::Rectangle { width, depth } => width * depth,
            Profile::Round { diameter } => std::f64::consts::PI * diameter * diameter / 4.0,
        }
    }

    /// "300 × 300" or "Ø 300", in millimetres.
    pub fn label(&self) -> String {
        self.label_in(&crate::Units::metric())
    }

    /// The label in a project's units: "300 × 300", "1'-0\" × 1'-0\"".
    pub fn label_in(&self, units: &crate::Units) -> String {
        match *self {
            Profile::Rectangle { width, depth } => {
                format!("{} × {}", units.dimension(width), units.dimension(depth))
            }
            Profile::Round { diameter } => format!("Ø {}", units.dimension(diameter)),
        }
    }

    fn check(&self) -> Result<(), String> {
        match *self {
            Profile::Rectangle { width, depth } => {
                positive(width, "column width")?;
                positive(depth, "column depth")
            }
            Profile::Round { diameter } => positive(diameter, "column diameter"),
        }
    }
}

/// Sides of the polygon a round column is drawn and meshed with.
pub const ROUND_SIDES: usize = 24;

/// A vertical column standing on a level.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Column {
    pub level: ElementId,
    /// Centre of the profile in plan.
    pub position: DVec2,
    pub profile: Profile,
    /// Turn of the profile, degrees counter-clockwise.
    #[serde(default)]
    pub rotation: f64,
    /// Height of the base above the level.
    #[serde(default)]
    pub base_offset: f64,
    /// A fixed height; `None` runs up to the next level (or the level's own
    /// height when there is none above).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub height: Option<f64>,
    #[serde(default)]
    pub material: Option<ElementId>,
    /// The top constraint: tied to a level (`offset` above it), the top
    /// follows that level, so a column can run from its base level up
    /// through several storeys and stretch when either level moves. A top
    /// level that is gone leaves the column as `height` says.
    #[serde(default, skip_serializing_if = "crate::WallTop::is_unconnected")]
    pub top: crate::WallTop,
    /// A section from the profile library, over `profile` (MU37): its
    /// insertion point on the column's position.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub section: Option<Section>,
    /// An RC column built into a masonry wall (stenový stĺp): it sits in
    /// the wall's load-bearing core, as deep as the core, and slides only
    /// along the wall (see [`crate::masonry::settle`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub in_wall: Option<crate::masonry::InWall>,
    /// Thermal insulation and exterior render round it, side by side
    /// (see [`crate::wrap`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wrap: Option<crate::wrap::Wrap>,
    /// A board of another column's wrap, kept by [`crate::wrap::settle`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub piece: Option<crate::wrap::WrapPiece>,
    /// How far its position mark in a structural plan (S1, HH, SH) was
    /// dragged from where the drawing puts it, m (George 2026-11-24: it
    /// moves as the doors' and fixtures' marks do).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mark_at: Option<DVec2>,
    /// A post of a timber roof or a steel column: what it is, its section
    /// and grade (see [`crate::framing`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub framing: Option<crate::framing::Framing>,
    /// An RC column's reinforcement typed by hand; none takes the one its
    /// check designs (see [`crate::rebar`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rebar: Option<crate::rebar::Reinforcement>,
}

/// A library profile a member is made with: its name, and its outline as
/// it was when last updated from the library (so editing the profile
/// changes nothing until approved, MU37).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Section {
    pub name: String,
    pub points: Vec<DVec2>,
}

impl Column {
    pub fn new(level: ElementId, position: DVec2, profile: Profile) -> Self {
        Self {
            level,
            position,
            profile,
            rotation: 0.0,
            base_offset: 0.0,
            height: None,
            material: None,
            top: crate::WallTop::Unconnected,
            section: None,
            in_wall: None,
            wrap: None,
            piece: None,
            mark_at: None,
            framing: None,
            rebar: None,
        }
    }

    /// The height as built: up to its top level, the fixed one, or up to
    /// the level above.
    pub fn height_in(&self, model: &Model) -> f64 {
        if let Some(top) = self.constrained_top(model) {
            return (top - elevation(model, self.level) - self.base_offset).max(0.01);
        }
        self.height
            .unwrap_or_else(|| storey_height(model, self.level) - self.base_offset)
            .max(0.01)
    }

    /// The absolute height of the top its top level gives it, when it is
    /// tied to a level that exists.
    pub fn constrained_top(&self, model: &Model) -> Option<f64> {
        match self.top {
            crate::WallTop::UpToLevel { level, offset } => {
                Some(model.level(level)?.elevation + offset)
            }
            crate::WallTop::Unconnected => None,
        }
    }

    /// The level its top is tied to, if any.
    pub fn top_level(&self) -> Option<ElementId> {
        match self.top {
            crate::WallTop::UpToLevel { level, .. } => Some(level),
            crate::WallTop::Unconnected => None,
        }
    }

    /// Absolute heights of the base and the top.
    pub fn span(&self, model: &Model) -> (f64, f64) {
        let z0 = elevation(model, self.level) + self.base_offset;
        (z0, z0 + self.height_in(model))
    }

    /// Stand it on `level`, its top staying where it is: a top that ran up
    /// to the next level is tied to that level, a fixed height grows or
    /// shrinks. So a column drawn on one level can be stood on a lower one
    /// and still reach as high as before.
    pub fn set_base_level(&mut self, model: &Model, level: ElementId) {
        if level == self.level || model.level(level).is_none() {
            return;
        }
        let (_, z1) = self.span(model);
        if self.top.is_unconnected() && self.height.is_none() {
            if let Some(next) = level_above(model, self.level) {
                self.top = crate::WallTop::UpToLevel {
                    level: next,
                    offset: 0.0,
                };
            }
        }
        if self.top.is_unconnected() {
            let z0 = elevation(model, level) + self.base_offset;
            self.height = Some((z1 - z0).max(0.1));
        }
        self.level = level;
    }

    /// Tie its top to `level`, `offset` above it, or (with `None`) let it
    /// go, keeping the height it has.
    pub fn set_top_level(&mut self, model: &Model, level: Option<ElementId>, offset: f64) {
        match level {
            Some(l) => self.top = crate::WallTop::UpToLevel { level: l, offset },
            None => {
                if !self.top.is_unconnected() {
                    self.height = Some(self.height_in(model));
                }
                self.top = crate::WallTop::Unconnected;
            }
        }
    }

    /// Does it pass through the plan of `level` cut `cut` above it? A
    /// column standing on another level shows there when it runs up
    /// through the cut.
    pub fn crosses(&self, model: &Model, level: ElementId, cut: f64) -> bool {
        let Some(l) = model.level(level) else {
            return false;
        };
        let (z0, z1) = self.span(model);
        let z = l.elevation + cut;
        z0 < z && z < z1
    }

    pub fn outline(&self) -> Vec<DVec2> {
        match &self.section {
            Some(s) if s.points.len() >= 3 => {
                let turn = DVec2::from_angle(self.rotation.to_radians());
                let mut pts: Vec<DVec2> = s
                    .points
                    .iter()
                    .map(|p| self.position + turn.rotate(*p))
                    .collect();
                if crate::polygon::signed_area2(&pts) < 0.0 {
                    pts.reverse();
                }
                pts
            }
            _ => self.profile.outline(self.position, self.rotation),
        }
    }
}

/// A horizontal beam between two points, hung from the top of its storey.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Beam {
    pub level: ElementId,
    pub start: DVec2,
    pub end: DVec2,
    pub width: f64,
    /// Height of the section.
    pub depth: f64,
    /// How far the top sits below the top of the storey (the next level,
    /// or the level's height).
    #[serde(default)]
    pub top_offset: f64,
    #[serde(default)]
    pub material: Option<ElementId>,
    /// A section from the profile library (MU37), hung from its insertion
    /// point on the beam's top line; `width` and `depth` follow it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub section: Option<Section>,
    /// How far each end's top sits above the beam's top (MU40): a sloped
    /// rafter, a purlin up a roof face, a brace in a wall.
    #[serde(default, skip_serializing_if = "is_zero2")]
    pub rise: [f64; 2],
    /// The section's up, square to the face it was drawn on (MU40: a beam
    /// on a roof slope lies in the slope); none, plumb.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub up: Option<DVec3>,
    /// How far each end runs past its point (negative: pulled back, where
    /// a column or wall runs through).
    #[serde(default, skip_serializing_if = "is_zero2")]
    pub extend: [f64; 2],
    /// How each end is cut: square, or along a plane (a mitre with the
    /// next beam of its chain), by that plane's normal.
    #[serde(default, skip_serializing_if = "no_cuts")]
    pub cuts: [Option<DVec3>; 2],
    /// A system lintel (a Porfix or Porotherm piece) over a door or
    /// window, placed by hand: it follows its opening (see
    /// [`crate::masonry`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lintel: Option<crate::masonry::Lintel>,
    /// Thermal insulation and exterior render round it: left, right,
    /// under and over (see [`crate::wrap`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wrap: Option<crate::wrap::Wrap>,
    /// A board of another beam's wrap, kept by [`crate::wrap::settle`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub piece: Option<crate::wrap::WrapPiece>,
    /// A member of a timber roof or a steel frame: what it is, its
    /// section and grade (see [`crate::framing`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub framing: Option<crate::framing::Framing>,
    /// A cast lintel's or ring beam's reinforcement typed by hand; none
    /// takes the one its check designs (see [`crate::rebar`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rebar: Option<crate::rebar::Reinforcement>,
    /// Where an RC beam's position mark (P3) was dragged to in the
    /// structural plan, from where it stands of itself (a lintel keeps
    /// its own in its [`crate::masonry::Lintel`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mark_at: Option<DVec2>,
}

fn is_zero2(v: &[f64; 2]) -> bool {
    v[0] == 0.0 && v[1] == 0.0
}

fn no_cuts(v: &[Option<DVec3>; 2]) -> bool {
    v[0].is_none() && v[1].is_none()
}

/// How the beams of a chain meet at its corners (MU40).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum BeamCorner {
    /// Each runs to the corner point, as concrete pieces poured apart.
    #[default]
    Separate,
    /// Cut along the line halfway between them, as welded steel.
    Mitred,
    /// The first runs through, the second stops against it.
    Butt,
}

impl BeamCorner {
    pub const ALL: [BeamCorner; 3] = [BeamCorner::Separate, BeamCorner::Mitred, BeamCorner::Butt];

    pub fn label(self) -> &'static str {
        match self {
            BeamCorner::Separate => "Separate",
            BeamCorner::Mitred => "Mitred",
            BeamCorner::Butt => "Butt",
        }
    }

    /// Its icon in the beam tool's bar and menu.
    pub fn icon(self) -> &'static str {
        match self {
            BeamCorner::Separate => "corner-apart",
            BeamCorner::Mitred => "corner-mitre",
            BeamCorner::Butt => "corner-butt",
        }
    }

    pub fn hint(self) -> &'static str {
        match self {
            BeamCorner::Separate => "Each runs to the corner point, as concrete pieces",
            BeamCorner::Mitred => "Both cut on the line halfway between them, as welded steel",
            BeamCorner::Butt => "The first runs through, the next stops against it",
        }
    }
}

/// Meet beams `a` (ending at the corner) and `b` (starting there) as
/// `how` says: their end cuts and extensions.
pub fn join_beams(a: &mut Beam, b: &mut Beam, how: BeamCorner) {
    let da = (a.end - a.start).normalize_or_zero();
    match how {
        BeamCorner::Separate => {
            a.cuts[1] = None;
            b.cuts[0] = None;
            a.extend[1] = 0.0;
            b.extend[0] = 0.0;
        }
        BeamCorner::Mitred => {
            // the plane halfway between the two runs in 3D, through the
            // corner: on a roof slope it leans with the slope (MU40)
            let run = |x: &Beam| {
                (x.end - x.start)
                    .extend(x.rise[1] - x.rise[0])
                    .normalize_or(DVec3::X)
            };
            let n = (run(a) + run(b)).normalize_or(da.extend(0.0));
            // each end slid onto the cut, inside and outside of the turn
            a.cuts[1] = Some(n);
            b.cuts[0] = Some(n);
            a.extend[1] = 0.0;
            b.extend[0] = 0.0;
        }
        BeamCorner::Butt => {
            // the first runs through to the second's far face, the second
            // stops at the first's near face
            a.cuts[1] = None;
            b.cuts[0] = None;
            a.extend[1] = b.width / 2.0;
            b.extend[0] = -a.width / 2.0;
        }
    }
}

impl Beam {
    pub fn new(level: ElementId, start: DVec2, end: DVec2) -> Self {
        Self {
            level,
            start,
            end,
            width: 0.2,
            depth: 0.4,
            top_offset: 0.0,
            material: None,
            section: None,
            rise: [0.0, 0.0],
            up: None,
            extend: [0.0, 0.0],
            cuts: [None, None],
            lintel: None,
            wrap: None,
            piece: None,
            framing: None,
            rebar: None,
            mark_at: None,
        }
    }

    /// Its top line's ends in 3D, with its rise and extensions.
    pub fn axis(&self, model: &Model) -> (DVec3, DVec3) {
        let top = self.top(model);
        let a = self.start.extend(top + self.rise[0]);
        let b = self.end.extend(top + self.rise[1]);
        let d = (b - a).normalize_or_zero();
        (a - d * self.extend[0], b + d * self.extend[1])
    }

    pub fn length(&self) -> f64 {
        self.start.distance(self.end)
    }

    /// Absolute height of the top face.
    pub fn top(&self, model: &Model) -> f64 {
        elevation(model, self.level) + storey_height(model, self.level) - self.top_offset
    }

    /// The footprint in plan, counter-clockwise, with its extensions.
    pub fn outline(&self) -> Vec<DVec2> {
        let d = (self.end - self.start).normalize_or_zero();
        let (start, end) = (
            self.start - d * self.extend[0],
            self.end + d * self.extend[1],
        );
        // a library section: as wide as it reaches either side
        let (l, r) = match &self.section {
            Some(s) if !s.points.is_empty() => {
                let lo = s.points.iter().map(|p| p.x).fold(f64::MAX, f64::min);
                let hi = s.points.iter().map(|p| p.x).fold(f64::MIN, f64::max);
                (hi.max(0.0), (-lo).max(0.0))
            }
            _ => (self.width / 2.0, self.width / 2.0),
        };
        let (nl, nr) = (d.perp() * l, d.perp() * r);
        vec![start - nr, end - nr, end + nl, start + nl]
    }
}

/// How a roof slopes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum RoofShape {
    Flat,
    /// One slope, rising from the eave edge.
    Shed,
    /// Two slopes meeting at a ridge, with upright gable ends.
    Gable,
    /// A slope from every edge.
    #[default]
    Hip,
}

impl RoofShape {
    pub const ALL: [RoofShape; 4] = [
        RoofShape::Flat,
        RoofShape::Shed,
        RoofShape::Gable,
        RoofShape::Hip,
    ];

    pub fn label(self) -> &'static str {
        match self {
            RoofShape::Flat => "Flat",
            RoofShape::Shed => "Mono-pitch",
            RoofShape::Gable => "Gable",
            RoofShape::Hip => "Hip",
        }
    }
}

/// How one edge of a roof's outline rises.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum RoofSlope {
    /// As the roof's shape has it: a hip roof slopes from every edge at
    /// its pitch, a gable roof from the edges along its ridge.
    #[default]
    Auto,
    /// A slope at this pitch, degrees.
    Pitch(f64),
    /// An upright gable end (štít): no slope rises from it.
    Gable,
    /// A mansard slope (podkrovná, manzardová strecha, PREFA's chart of
    /// roof shapes): `lower` degrees from the edge until it is `at` m
    /// above the wall plate, then `upper` degrees.
    Mansard { lower: f64, upper: f64, at: f64 },
    /// A half-hip (polvalba): an upright gable end up to `at` m above
    /// the wall plate, a hip at `pitch` degrees over it.
    HalfHip { pitch: f64, at: f64 },
    /// Half of an arch (valená strecha, an arched or eyebrow dormer): a
    /// circular segment `rise` m high over `span` m, from this edge to
    /// the arch's crown, drawn as plane strips.
    Arch { rise: f64, span: f64 },
}

impl RoofSlope {
    pub const KINDS: [&'static str; 6] = [
        "As the shape",
        "Own pitch",
        "Gable end",
        "Mansard (two pitches)",
        "Half-hip",
        "Arch",
    ];

    pub fn kind(self) -> usize {
        match self {
            RoofSlope::Auto => 0,
            RoofSlope::Pitch(_) => 1,
            RoofSlope::Gable => 2,
            RoofSlope::Mansard { .. } => 3,
            RoofSlope::HalfHip { .. } => 4,
            RoofSlope::Arch { .. } => 5,
        }
    }

    /// An arch's strips from its springing to its crown: (distance in
    /// from the edge where the strip starts, height there over the wall
    /// plate, its slope run per rise). A circular segment through the
    /// edge, the crown `rise` up at `span / 2` and the far edge; its
    /// chords, each under ~0,25 m wide, 4 to 16 a half.
    pub fn arch_strips(rise: f64, span: f64) -> Vec<(f64, f64, f64)> {
        let half = (span / 2.0).max(0.05);
        let h = rise.clamp(0.01, half);
        let r = (half * half + h * h) / (2.0 * h);
        let n = ((half / 0.25).ceil() as usize).clamp(4, 16);
        let z = |x: f64| (r * r - (half - x).powi(2)).max(0.0).sqrt() - (r - h);
        (0..n)
            .map(|j| {
                let (x0, x1) = (half * j as f64 / n as f64, half * (j + 1) as f64 / n as f64);
                (x0, z(x0), (z(x1) - z(x0)) / (x1 - x0))
            })
            .collect()
    }
}

/// A roof over an outline in plan. Its underside meets the outline at
/// `base_offset` above the level, and runs on past it by the overhang.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Roof {
    pub level: ElementId,
    /// The wall-plate outline (where the slopes start), counter-clockwise.
    pub boundary: Vec<DVec2>,
    pub shape: RoofShape,
    /// Slope in degrees from horizontal.
    pub pitch: f64,
    /// How far the roof reaches past the outline, in plan.
    pub overhang: f64,
    /// Thickness measured square to the slope.
    pub thickness: f64,
    #[serde(default)]
    pub base_offset: f64,
    /// The eave a mono-pitch roof rises from, and the edge a gable roof's
    /// slopes run along (the ridge is parallel to it).
    #[serde(default)]
    pub edge: usize,
    #[serde(default)]
    pub material: Option<ElementId>,
    /// The layered assembly the roof is built of, layers listed from the
    /// top down, each measured square to the slope. With one, the roof's
    /// thickness is the assembly's total.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub assembly: Option<ElementId>,
    /// Holes cut upright through it (a roof light, a chimney), each a
    /// polygon in plan.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub holes: Vec<Vec<DVec2>>,
    /// Layer edges moved by hand at the eaves and verges (see
    /// [`crate::LayerEdge`]); edge `i` is the eave past boundary edge `i`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub layer_edges: Vec<crate::LayerEdge>,
    /// Each edge's own slope (edge `i` from corner `i` to `i + 1`): any
    /// missing are [`RoofSlope::Auto`]. Hip and gable roofs only.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub slopes: Vec<RoofSlope>,
    /// The laths the roofing hangs on and the counter-laths along the
    /// rafters under them (latovanie), for the list of timber; none when
    /// not counted.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub battens: Option<Battens>,
    /// Edges that run into another roof (where a dormer's roof meets the
    /// main roof, see [`crate::dormer`]): no overhang past them, no eave
    /// or verge along them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub butts: Vec<usize>,
    /// Its slopes as planes of their own, set by hand
    /// ([`crate::roofplanes`]), instead of from its outline and pitch;
    /// none for most roofs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub planes: Option<Vec<RoofFace>>,
}

/// A roof's laths and counter-laths (latovanie, kontralaty), as George's
/// list of timber gives them: "Latovanie pod strešnú krytinu 50 x 40 vo
/// vzdialenosti 33,53 cm", "Latovanie pozdĺž krokiev 50 x 50".
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Battens {
    /// From lath to lath up the slope, m: the roofing's covering length,
    /// from its maker.
    pub spacing: f64,
    /// A lath's width and height, m.
    pub lath: [f64; 2],
    /// A counter-lath's width and height, m; none without them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub counter: Option<[f64; 2]>,
}

impl Default for Battens {
    /// George's sample list of timber (RD with a hipped roof): laths
    /// 50 × 40 at 33,53 cm, counter-laths 50 × 50.
    fn default() -> Self {
        Self {
            spacing: 0.3353,
            lath: [0.05, 0.04],
            counter: Some([0.05, 0.05]),
        }
    }
}

/// The least laths and counter-laths (Pokrývačské pravidlá CSS 01/2026):
/// a lath at least 50 × 24 mm (časť III, 7.1 (2), s. 94), a counter-lath
/// at least 40 mm high (časť II, s. 26; časť VII, 4.1 (8), s. 306).
pub const LATH_MIN: [f64; 2] = [0.05, 0.024];
pub const COUNTER_LATH_MIN_H: f64 = 0.04;

/// How far `p` is from the closed outline `o`'s edges.
fn distance_to_outline(o: &[DVec2], p: DVec2) -> f64 {
    let n = o.len();
    (0..n)
        .map(|i| {
            let (a, b) = (o[i], o[(i + 1) % n]);
            let ab = b - a;
            let t = ((p - a).dot(ab) / ab.length_squared().max(1e-12)).clamp(0.0, 1.0);
            p.distance(a + ab * t)
        })
        .fold(f64::INFINITY, f64::min)
}

/// One flat piece of a roof's underside: its outline in plan and the plane
/// `z = c + g · p` (relative to the roof's base).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RoofFace {
    pub outline: Vec<DVec2>,
    pub g: DVec2,
    pub c: f64,
}

impl RoofFace {
    pub fn z(&self, p: DVec2) -> f64 {
        self.c + self.g.dot(p)
    }

    /// Whether `o` lies in the same plane: one slope cut into two pieces
    /// (a wing's valleys meeting it split the main slope under the wing).
    pub fn same_plane(&self, o: &RoofFace) -> bool {
        self.g.distance(o.g) < 1e-6 && (self.c - o.c).abs() < 1e-4
    }
}

/// One edge of a roof's faces in plan, with the heights at its ends.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RoofEdge {
    pub a: DVec2,
    pub b: DVec2,
    /// How many faces share it: 1 an eave or verge, 2 a fold.
    pub faces: usize,
    pub za: f64,
    pub zb: f64,
}

impl RoofEdge {
    /// An eave: the edge of one face, level.
    pub fn is_eave(&self) -> bool {
        self.faces == 1 && (self.za - self.zb).abs() < 1e-3
    }
}

impl Roof {
    /// A roof of `shape` over `boundary`, made counter-clockwise, sloping
    /// along its longest edge.
    pub fn new(level: ElementId, boundary: Vec<DVec2>, shape: RoofShape) -> Self {
        let mut boundary = boundary;
        if crate::polygon::signed_area2(&boundary) < 0.0 {
            boundary.reverse();
        }
        let n = boundary.len();
        let edge = (0..n)
            .max_by(|&a, &b| {
                let len = |i: usize| boundary[i].distance(boundary[(i + 1) % n]);
                len(a).total_cmp(&len(b))
            })
            .unwrap_or(0);
        Self {
            layer_edges: vec![],
            level,
            boundary,
            shape,
            pitch: 30.0,
            overhang: 0.5,
            thickness: 0.25,
            base_offset: 0.0,
            edge,
            material: None,
            assembly: None,
            holes: vec![],
            slopes: vec![],
            battens: None,
            butts: vec![],
            planes: None,
        }
    }

    /// The shape actually built: any outline takes any shape (the slopes
    /// meet as a straight skeleton), so the shape asked for.
    pub fn effective_shape(&self) -> RoofShape {
        self.shape
    }

    /// Edge `i`'s own slope setting.
    pub fn slope(&self, i: usize) -> RoofSlope {
        self.slopes.get(i).copied().unwrap_or_default()
    }

    /// Sets edge `i`'s own slope.
    pub fn set_slope(&mut self, i: usize, s: RoofSlope) {
        let n = self.boundary.len();
        if i >= n {
            return;
        }
        if self.slopes.len() < n {
            self.slopes.resize(n, RoofSlope::Auto);
        }
        self.slopes[i] = s;
        if self.slopes.iter().all(|s| *s == RoofSlope::Auto) {
            self.slopes.clear();
        }
    }

    /// The pitch edge `i` rises at, degrees; `None` where nothing rises
    /// from it (a gable end, a flat roof, a mono-pitch roof's other edges).
    pub fn edge_pitch(&self, i: usize) -> Option<f64> {
        let n = self.boundary.len();
        if n < 3 || i >= n {
            return None;
        }
        let dir = |i: usize| (self.boundary[(i + 1) % n] - self.boundary[i]).normalize_or_zero();
        let own = |auto: bool| match self.slope(i) {
            RoofSlope::Auto => auto.then_some(self.pitch),
            RoofSlope::Pitch(p) => Some(p.clamp(1.0, 85.0)),
            RoofSlope::Mansard { lower, .. } => Some(lower.clamp(1.0, 89.0)),
            RoofSlope::Arch { rise, span } => {
                let first = RoofSlope::arch_strips(rise, span)[0].2;
                Some(first.atan().to_degrees().clamp(1.0, 89.0))
            }
            RoofSlope::Gable | RoofSlope::HalfHip { .. } => None,
        };
        match self.shape {
            RoofShape::Flat => None,
            RoofShape::Shed => (i == self.edge % n).then_some(self.pitch),
            RoofShape::Hip => own(true),
            RoofShape::Gable => {
                let r = dir(self.edge % n);
                let cos = 20f64.to_radians().cos();
                own(dir(i).dot(r).abs() > cos)
            }
        }
    }

    /// Absolute height where the underside meets the outline.
    pub fn base(&self, model: &Model) -> f64 {
        elevation(model, self.level) + self.base_offset
    }

    /// Thickness measured upright.
    pub fn vertical_thickness(&self) -> f64 {
        match self.effective_shape() {
            RoofShape::Flat => self.thickness,
            _ => self.thickness / self.pitch.to_radians().cos().max(0.05),
        }
    }

    /// The outline grown by the overhang: where the roof ends in plan.
    pub fn eave_outline(&self) -> Vec<DVec2> {
        let n = self.boundary.len();
        if (0..n).all(|i| self.edge_overhang(i) == self.overhang) {
            return offset_polygon(&self.boundary, self.overhang);
        }
        let by: Vec<f64> = (0..n).map(|i| self.edge_overhang(i)).collect();
        offset_edges(&self.boundary, &by)
    }

    /// How far the roof runs past edge `i`, m: none where it butts into
    /// another roof, nor past an arch springing steeper than 60° (a
    /// half-round ends flush with the wall under it).
    pub fn edge_overhang(&self, i: usize) -> f64 {
        if self.butts.contains(&i) {
            return 0.0;
        }
        if let RoofSlope::Arch { rise, span } = self.slope(i) {
            if RoofSlope::arch_strips(rise, span)[0].2 > 60f64.to_radians().tan() {
                return 0.0;
            }
        }
        self.overhang
    }

    /// The edges a slope rises from.
    pub fn sloped_edges(&self) -> Vec<usize> {
        (0..self.boundary.len())
            .filter(|&i| self.edge_pitch(i).is_some())
            .collect()
    }

    /// The underside as flat pieces, together covering the eave outline.
    /// Layer `layer`'s eaves: the roof's, with any of its edges moved by
    /// hand pushed out or pulled in.
    pub fn layer_eaves(&self, layer: usize) -> Vec<DVec2> {
        let eaves = self.eave_outline();
        if self.planes.is_some() {
            return eaves;
        }
        let by = crate::layer_edge_offsets(&self.layer_edges, layer, eaves.len());
        offset_edges(&eaves, &by)
    }

    /// The pieces of layer `layer`'s underside: the roof's planes, over
    /// its own eaves.
    pub fn layer_faces(&self, layer: usize) -> Vec<RoofFace> {
        self.faces_over(self.layer_eaves(layer))
    }

    pub fn faces(&self) -> Vec<RoofFace> {
        self.faces_over(self.eave_outline())
    }

    /// Every edge of the roof's faces once, with how many faces share it:
    /// the eaves and verges, ridges, hips and valleys. A seam between two
    /// pieces of one slope is no edge (George 2026-12-07: a wing's ridge
    /// was drawn on up to the main ridge, where the main slope's two
    /// pieces either side of the wing meet).
    pub fn edges(&self) -> Vec<RoofEdge> {
        let faces = self.faces();
        let mut seen: Vec<(RoofEdge, Vec<usize>)> = vec![];
        for (k, f) in faces.iter().enumerate() {
            let n = f.outline.len();
            for i in 0..n {
                let (a, b) = (f.outline[i], f.outline[(i + 1) % n]);
                if a.distance(b) <= 1e-6 {
                    continue;
                }
                // planes set by hand may pass at different heights: an edge
                // of each then, not one fold
                let own = self.planes.is_some();
                let level = |z: f64, w: f64| !own || (z - w).abs() < 1e-3;
                match seen.iter_mut().find(|(s, _)| {
                    (s.a.distance(a) < 1e-6
                        && s.b.distance(b) < 1e-6
                        && level(s.za, f.z(a))
                        && level(s.zb, f.z(b)))
                        || (s.a.distance(b) < 1e-6
                            && s.b.distance(a) < 1e-6
                            && level(s.za, f.z(b))
                            && level(s.zb, f.z(a)))
                }) {
                    Some((s, by)) => {
                        s.faces += 1;
                        by.push(k);
                    }
                    None => seen.push((
                        RoofEdge {
                            a,
                            b,
                            faces: 1,
                            za: f.z(a),
                            zb: f.z(b),
                        },
                        vec![k],
                    )),
                }
            }
        }
        let mut out: Vec<RoofEdge> = seen
            .into_iter()
            .filter(|(s, by)| !(s.faces == 2 && faces[by[0]].same_plane(&faces[by[1]])))
            .map(|(s, _)| s)
            .collect();
        // where the seam left a ridge in two pieces in line, one again
        loop {
            let ends = |p: DVec2, out: &[RoofEdge]| {
                out.iter()
                    .filter(|e| e.a.distance(p) < 1e-6 || e.b.distance(p) < 1e-6)
                    .count()
            };
            let mut joined = None;
            'find: for i in 0..out.len() {
                for j in i + 1..out.len() {
                    let (x, y) = (out[i], out[j]);
                    if x.faces != y.faces {
                        continue;
                    }
                    for (p, far_x, zx) in [(x.a, x.b, x.zb), (x.b, x.a, x.za)] {
                        for (q, far_y, zy) in [(y.a, y.b, y.zb), (y.b, y.a, y.za)] {
                            let line = (p - far_x)
                                .normalize_or_zero()
                                .perp_dot((far_y - q).normalize_or_zero());
                            if p.distance(q) < 1e-6 && line.abs() < 1e-9 && ends(p, &out) == 2 {
                                joined = Some((
                                    i,
                                    j,
                                    RoofEdge {
                                        a: far_x,
                                        b: far_y,
                                        faces: x.faces,
                                        za: zx,
                                        zb: zy,
                                    },
                                ));
                                break 'find;
                            }
                        }
                    }
                }
            }
            let Some((i, j, e)) = joined else { break };
            out[i] = e;
            out.remove(j);
        }
        out
    }

    /// The pieces of the underside over outline `eaves`.
    fn faces_over(&self, eaves: Vec<DVec2>) -> Vec<RoofFace> {
        if let Some(own) = &self.planes {
            return own.clone();
        }
        let n = self.boundary.len();
        if n < 3 {
            return vec![];
        }
        let main = self.pitch.to_radians().tan();
        let tan = |i: usize| self.edge_pitch(i).unwrap_or(self.pitch).to_radians().tan();
        // the plane rising from edge i: height = slope × distance inside
        // it, the eaves all level (a steeper slope meets the wall plate
        // a little higher)
        let plane = |i: usize| {
            let slope = tan(i);
            let a = self.boundary[i];
            let d = (self.boundary[(i + 1) % n] - a).normalize_or_zero();
            let inward = d.perp();
            (
                inward * slope,
                -inward.dot(a) * slope + (slope - main) * self.edge_overhang(i),
            )
        };
        let edges = self.sloped_edges();
        // the planes past an edge's first: a mansard's upper slope, a
        // half-hip's hip over its gable
        let extra: Vec<(DVec2, f64)> = (0..n)
            .flat_map(|i| -> Vec<(DVec2, f64)> {
                let a = self.boundary[i];
                let inward = (self.boundary[(i + 1) % n] - a).normalize_or_zero().perp();
                match self.slope(i) {
                    RoofSlope::Mansard { upper, at, .. } if self.edge_pitch(i).is_some() => {
                        let (g, c) = plane(i);
                        let tl = tan(i);
                        let tu = upper.clamp(1.0, 85.0).to_radians().tan();
                        // the break: where the lower slope is `at` over
                        // the wall plate
                        let plate = c + g.dot(a);
                        let d_b = at.max(0.0) / tl.max(1e-6);
                        let z_b = plate + at.max(0.0);
                        vec![(inward * tu, z_b - tu * inward.dot(a) - tu * d_b)]
                    }
                    RoofSlope::Arch { rise, span } if self.edge_pitch(i).is_some() => {
                        // the strips past the first, each from where the
                        // last ends, over the same wall plate
                        let (g, c) = plane(i);
                        let plate = c + g.dot(a);
                        RoofSlope::arch_strips(rise, span)
                            .into_iter()
                            .skip(1)
                            .map(|(x, z, t)| (inward * t, plate + z - t * inward.dot(a) - t * x))
                            .collect()
                    }
                    RoofSlope::HalfHip { pitch, at }
                        if matches!(self.shape, RoofShape::Hip | RoofShape::Gable) =>
                    {
                        let tp = pitch.clamp(1.0, 85.0).to_radians().tan();
                        vec![(inward * tp, at.max(0.0) - tp * inward.dot(a))]
                    }
                    _ => vec![],
                }
            })
            .collect();
        if edges.is_empty() && extra.is_empty() {
            return vec![RoofFace {
                outline: eaves,
                g: DVec2::ZERO,
                c: 0.0,
            }];
        }
        if edges.len() == 1 && extra.is_empty() {
            let (g, c) = plane(edges[0]);
            return vec![RoofFace {
                outline: eaves,
                g,
                c,
            }];
        }
        // any other outline: the slopes meet as the straight skeleton of
        // the eaves, each edge moving in at its own run per rise
        if !is_convex(&self.boundary) || !is_convex(&eaves) {
            if eaves.len() != n {
                return vec![];
            }
            let ccw = crate::polygon::signed_area2(&eaves) > 0.0;
            let mut poly = eaves.clone();
            let mut speed: Vec<f64> = (0..n)
                .map(|i| match self.edge_pitch(i) {
                    Some(_) => 1.0 / tan(i).max(1e-6),
                    None => 0.0,
                })
                .collect();
            if !ccw {
                poly.reverse();
                speed.reverse();
                speed.rotate_left(1);
            }
            return crate::skeleton::faces(&poly, &speed)
                .into_iter()
                .map(|f| {
                    let i = if ccw {
                        f.edge
                    } else {
                        (2 * n - 2 - f.edge) % n
                    };
                    let (g, c) = plane(i);
                    RoofFace {
                        outline: f.outline,
                        g,
                        c,
                    }
                })
                .collect();
        }
        // a convex one: the underside is the lowest of the planes, each
        // one where it is lowest (a mansard's upper slopes and a
        // half-hip's hips among them)
        let planes: Vec<(DVec2, f64)> = edges
            .iter()
            .map(|&i| plane(i))
            .chain(extra.iter().copied())
            .collect();
        let mut out = Vec::new();
        for (k, &(gi, ci)) in planes.iter().enumerate() {
            let mut poly = eaves.clone();
            for (m, &(gj, cj)) in planes.iter().enumerate() {
                if k == m {
                    continue;
                }
                // gi·p + ci <= gj·p + cj, ties to the earlier edge
                let tie = if m < k { -1e-9 } else { 1e-9 };
                poly = clip_half_plane(&poly, gi - gj, cj - ci + tie);
                if poly.len() < 3 {
                    break;
                }
            }
            if poly.len() >= 3 && crate::polygon::signed_area2(&poly).abs() > 1e-9 {
                out.push(RoofFace {
                    outline: poly,
                    g: gi,
                    c: ci,
                });
            }
        }
        out
    }

    /// Height of the underside above the base at `p` (inside the eaves):
    /// the plane of the face `p` lies in, the lowest where faces meet;
    /// outside the eaves, the nearest face's plane carried on.
    ///
    /// Not the lowest of all the planes: that holds for a convex roof
    /// only. An L or a T is laid out as the straight skeleton, and a
    /// wing's plane carried on past its own eaves dives far below the
    /// main roof's (George 2026-12-09: a gutter round a hip roof with a
    /// front bay hung at ±0,000, not at the eaves).
    pub fn underside_at(&self, p: DVec2) -> f64 {
        let faces = self.faces();
        if faces.is_empty() {
            return 0.0;
        }
        let mut best = (f64::INFINITY, f64::INFINITY);
        for f in &faces {
            let d = if crate::polygon::contains(&f.outline, p) {
                0.0
            } else {
                distance_to_outline(&f.outline, p)
            };
            let z = f.z(p);
            if d < best.0 - 1e-6 || (d <= best.0 + 1e-6 && z < best.1) {
                best = (d.min(best.0), z);
            }
        }
        best.1
    }

    /// Height of the top of the roof above its base.
    pub fn peak(&self) -> f64 {
        self.faces()
            .iter()
            .flat_map(|f| f.outline.iter().map(|p| f.z(*p)).collect::<Vec<_>>())
            .fold(0.0, f64::max)
            + self.vertical_thickness()
    }

    /// Plan area covered, overhang included.
    pub fn plan_area(&self) -> f64 {
        crate::polygon::signed_area2(&self.eave_outline()).abs() / 2.0
    }

    /// The area of its slopes, overhang included, holes left out: each
    /// flat piece's plan area over the cosine of its slope.
    pub fn slope_area(&self) -> f64 {
        let faces = self.faces();
        let factor = |f: &RoofFace| (1.0 + f.g.length_squared()).sqrt();
        let mut a: f64 = faces
            .iter()
            .map(|f| crate::polygon::signed_area2(&f.outline).abs() / 2.0 * factor(f))
            .sum();
        for h in &self.holes {
            if h.len() < 3 {
                continue;
            }
            let c = h.iter().copied().sum::<DVec2>() / h.len() as f64;
            if let Some(f) = faces
                .iter()
                .find(|f| crate::polygon::contains(&f.outline, c))
            {
                a -= crate::polygon::signed_area2(h).abs() / 2.0 * factor(f);
            }
        }
        a.max(0.0)
    }
}

/// A turn in an L-shaped stair: a square landing after `after` risers.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Landing {
    pub after: u32,
    /// The second flight turns to the left of the first (else right).
    pub left: bool,
}

/// A stair climbing from its level to the next.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Stair {
    pub level: ElementId,
    /// Middle of the first riser, in plan.
    pub start: DVec2,
    /// Which way the first flight climbs, degrees counter-clockwise from x.
    pub direction: f64,
    pub width: f64,
    /// Tallest riser allowed; the risers share the height equally.
    pub max_riser: f64,
    /// Going: the depth of each tread.
    pub tread: f64,
    /// A fixed rise; `None` climbs to the next level (or the level's height).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub height: Option<f64>,
    #[serde(default)]
    pub base_offset: f64,
    /// Thickness of the sloping slab under the steps.
    #[serde(default = "default_waist")]
    pub waist: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub landing: Option<Landing>,
    #[serde(default)]
    pub material: Option<ElementId>,
    /// A ramp, not steps: its slope as rise over run (George 2026-11-24:
    /// a ramp under the Stair tool, railings fixed to it). It climbs the
    /// same rise in one sloping flight; risers and treads don't apply.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ramp: Option<f64>,
    /// How a ramp lies in plan, its flights and landings; none: one
    /// straight flight, as older ramps are.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ramp_plan: Option<crate::ramp::RampPlan>,
    /// What carries the steps: a cast concrete flight, or stringers
    /// with boards on them (George 2026-11-24).
    #[serde(default, skip_serializing_if = "StairCarrier::is_concrete")]
    pub carrier: StairCarrier,
    /// The stringers' profile and place, for a stair on stringers.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stringer: Option<Stringer>,
    /// What the treads are finished with (on concrete), or the boards
    /// they are (on stringers).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tread_finish: Option<StepFinish>,
    /// What the risers are faced with (on concrete), or the riser boards
    /// (on stringers).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub riser_finish: Option<StepFinish>,
    /// The risers are closed: faced (concrete) or boarded (stringers).
    /// Off, an open stair, or a concrete one with bare risers.
    #[serde(default = "yes", skip_serializing_if = "is_true")]
    pub risers_closed: bool,
    /// The plan form: straight, L, U or spiral (George 2026-11-24). An
    /// older straight stair with a `landing` is an L with a landing.
    #[serde(default, skip_serializing_if = "StairShape::is_straight")]
    pub shape: StairShape,
    /// An L or U turns on winders (kosé stupne) instead of a landing.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub winders: bool,
    /// A U stair's well (zrkadlo) between its flights; a spiral's eye
    /// radius.
    #[serde(default = "default_well")]
    pub well: f64,
    /// The walking line's distance from the outer edge; `None` keeps it
    /// on the stair's axis.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub walk: Option<f64>,
    /// The narrowest a winder may be at its inner end, when a rule sets
    /// it; the winders are spread until they are this wide.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub narrow: Option<f64>,
    /// The main stair of a block of flats (else a family house, or inside
    /// a flat with `in_flat`), for the norms' widths, slopes and headroom.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub flats: bool,
    /// Inside a flat of a block of flats, not its main stair.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub in_flat: bool,
    /// The block of flats has a lift (STN 73 4301 lets its stair be
    /// steeper).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub lift: bool,
    /// Kept to the norm (George 2026-11-24): with the norms' tables in the
    /// project, every change of its rise, risers, going or length is
    /// followed by the riser height, going and count the norm wants.
    #[serde(default = "yes", skip_serializing_if = "is_true")]
    pub to_norm: bool,
    /// Its steps drawn by hand ([`crate::stairdraw`]) instead of laid out
    /// from its sizes and form; none for most stairs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub drawn: Option<Box<crate::stairdraw::DrawnSteps>>,
    /// How far a concrete stair's landing goes into the wall that carries
    /// it, m; none: as in the office's sample (150 mm, no more than the
    /// wall).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bearing: Option<f64>,
    /// A concrete stair's reinforcement typed by hand; none takes the one
    /// its check designs (see [`crate::rebar`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rebar: Option<crate::rebar::Reinforcement>,
}

fn default_well() -> f64 {
    0.2
}

/// A stair's plan form.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum StairShape {
    #[default]
    Straight,
    L,
    U,
    Spiral,
}

impl StairShape {
    pub const ALL: [StairShape; 4] = [
        StairShape::Straight,
        StairShape::L,
        StairShape::U,
        StairShape::Spiral,
    ];

    pub fn is_straight(&self) -> bool {
        *self == StairShape::Straight
    }

    pub fn label(&self) -> &'static str {
        match self {
            StairShape::Straight => "Straight flight",
            StairShape::L => "L-shaped",
            StairShape::U => "U-shaped",
            StairShape::Spiral => "Spiral",
        }
    }
}

fn yes() -> bool {
    true
}

fn is_true(b: &bool) -> bool {
    *b
}

/// What carries a stair's steps.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum StairCarrier {
    /// A reinforced concrete flight: waist slab and steps cast as one.
    #[default]
    Concrete,
    /// One stringer under the middle of the flight, the treads on it.
    CentreStringer,
    /// Two stringers, set in from the stair's edges, the treads on them.
    TwoStringers,
}

impl StairCarrier {
    pub const ALL: [StairCarrier; 3] = [
        StairCarrier::Concrete,
        StairCarrier::CentreStringer,
        StairCarrier::TwoStringers,
    ];

    pub fn is_concrete(&self) -> bool {
        *self == StairCarrier::Concrete
    }

    pub fn label(self) -> &'static str {
        match self {
            StairCarrier::Concrete => "Reinforced concrete",
            StairCarrier::CentreStringer => "Centre stringer",
            StairCarrier::TwoStringers => "Two stringers",
        }
    }
}

/// The section of a stringer.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum StringerKind {
    /// A sawn or glued timber beam, `width` × `depth`.
    #[default]
    Timber,
    /// A rolled steel I (IPE).
    I,
    /// A rolled steel channel (UPN), its back to the stair's edge.
    U,
    /// A rolled steel angle, its upright leg to the stair's edge.
    L,
}

/// A stringer's profile, as its catalogue gives it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Stringer {
    /// The catalogue name, as listed ("IPE 160", "KVH 60 × 120").
    pub name: String,
    pub kind: StringerKind,
    /// Height of the section (h).
    pub depth: f64,
    /// Width of the section (b).
    pub width: f64,
    /// Web (tw) and flange (tf) thickness of a steel section; an angle's
    /// legs are `web` thick. 0 for timber.
    #[serde(default)]
    pub web: f64,
    #[serde(default)]
    pub flange: f64,
    /// Two stringers: how far their outer faces are set in from the
    /// stair's edges.
    #[serde(default)]
    pub edge_offset: f64,
}

impl Stringer {
    /// The section's outline across the stringer, in (across, up) with
    /// its top at 0 and its middle at 0 across; `out` is the side the
    /// stair's edge is on (+1 or -1), which a channel's back and an
    /// angle's upright leg face.
    pub fn section(&self, out: f64) -> Vec<DVec2> {
        let (h, b) = (self.depth, self.width);
        let (tw, tf) = (self.web.max(0.002), self.flange.max(0.002));
        let p = |v: &[(f64, f64)]| -> Vec<DVec2> {
            v.iter().map(|(x, y)| DVec2::new(*x * out, *y)).collect()
        };
        let x = b / 2.0;
        let mut pts = match self.kind {
            StringerKind::Timber => p(&[(-x, -h), (x, -h), (x, 0.0), (-x, 0.0)]),
            StringerKind::I => {
                let w = tw / 2.0;
                p(&[
                    (-x, -h),
                    (x, -h),
                    (x, -h + tf),
                    (w, -h + tf),
                    (w, -tf),
                    (x, -tf),
                    (x, 0.0),
                    (-x, 0.0),
                    (-x, -tf),
                    (-w, -tf),
                    (-w, -h + tf),
                    (-x, -h + tf),
                ])
            }
            // the back (web) on the outer side, the flanges reaching in
            StringerKind::U => p(&[
                (x, -h),
                (x, 0.0),
                (-x, 0.0),
                (-x, -tf),
                (x - tw, -tf),
                (x - tw, -h + tf),
                (-x, -h + tf),
                (-x, -h),
            ]),
            // the upright leg on the outer side, the other leg at its foot
            StringerKind::L => p(&[
                (x, -h),
                (x, 0.0),
                (x - tw, 0.0),
                (x - tw, -h + tw),
                (-x, -h + tw),
                (-x, -h),
            ]),
        };
        if crate::polygon::signed_area2(&pts) < 0.0 {
            pts.reverse();
        }
        pts
    }
}

/// Stringer sections from makers' tables (George 2026-11-24: timber e.g.
/// 60 × 120, or steel I, U, L). Steel: ArcelorMittal sections catalogue
/// (orangebook.arcelormittal.com: IPE, UPN, UPE, equal angles), h, b, tw,
/// tf in mm. Timber: KVH sections sold by DEKWOOD (dekwood.cz/produkty/kvh),
/// width × height in mm.
pub fn stringer_catalogue() -> Vec<Stringer> {
    let steel = |name: &str, kind: StringerKind, h: f64, b: f64, tw: f64, tf: f64| Stringer {
        name: name.to_string(),
        kind,
        depth: h / 1000.0,
        width: b / 1000.0,
        web: tw / 1000.0,
        flange: tf / 1000.0,
        edge_offset: 0.0,
    };
    let mut v = Vec::new();
    for (w, h) in [
        (60.0, 120.0),
        (60.0, 140.0),
        (60.0, 160.0),
        (60.0, 200.0),
        (60.0, 240.0),
        (80.0, 160.0),
        (80.0, 200.0),
        (80.0, 240.0),
        (100.0, 200.0),
        (100.0, 240.0),
    ] {
        v.push(steel(
            &format!("KVH {w:.0} × {h:.0}"),
            StringerKind::Timber,
            h,
            w,
            0.0,
            0.0,
        ));
    }
    for (n, h, b, tw, tf) in [
        (120, 120.0, 64.0, 4.4, 6.3),
        (140, 140.0, 73.0, 4.7, 6.9),
        (160, 160.0, 82.0, 5.0, 7.4),
        (180, 180.0, 91.0, 5.3, 8.0),
        (200, 200.0, 100.0, 5.6, 8.5),
        (220, 220.0, 110.0, 5.9, 9.2),
        (240, 240.0, 120.0, 6.2, 9.8),
    ] {
        v.push(steel(&format!("IPE {n}"), StringerKind::I, h, b, tw, tf));
    }
    for (n, h, b, tw, tf) in [
        (120, 120.0, 55.0, 7.0, 9.0),
        (140, 140.0, 60.0, 7.0, 10.0),
        (160, 160.0, 65.0, 7.5, 10.5),
        (180, 180.0, 70.0, 8.0, 11.0),
        (200, 200.0, 75.0, 8.5, 11.5),
        (220, 220.0, 80.0, 9.0, 12.5),
        (240, 240.0, 85.0, 9.5, 13.0),
    ] {
        v.push(steel(&format!("UPN {n}"), StringerKind::U, h, b, tw, tf));
    }
    for (n, h, b, tw, tf) in [
        (120, 120.0, 60.0, 5.0, 8.0),
        (140, 140.0, 65.0, 5.0, 9.0),
        (160, 160.0, 70.0, 5.5, 9.5),
        (180, 180.0, 75.0, 5.5, 10.5),
        (200, 200.0, 80.0, 6.0, 11.0),
        (220, 220.0, 85.0, 6.5, 12.0),
        (240, 240.0, 90.0, 7.0, 12.5),
    ] {
        v.push(steel(&format!("UPE {n}"), StringerKind::U, h, b, tw, tf));
    }
    for (a, t) in [
        (60.0, 6.0),
        (70.0, 7.0),
        (80.0, 8.0),
        (90.0, 9.0),
        (100.0, 10.0),
    ] {
        v.push(steel(
            &format!("L {a:.0}×{t:.0}"),
            StringerKind::L,
            a,
            a,
            t,
            t,
        ));
    }
    v
}

/// Finish and board thicknesses from makers (George 2026-11-24):
/// solid oak stair boards by DREVAX (drevax.sk, dubové schodiskové
/// stupne): a self-supporting tread 40 mm, a tread cladding a concrete
/// stair 27 mm, a riser 18 mm on concrete, a riser board 20 mm; RAKO stair
/// tiles (DCPSR588, DCPSR805, 30 × 60) 9 mm.
pub const OAK_TREAD_BOARD: f64 = 0.040;
pub const OAK_TREAD_CLADDING: f64 = 0.027;
pub const OAK_RISER_CLADDING: f64 = 0.018;
pub const OAK_RISER_BOARD: f64 = 0.020;
pub const STAIR_TILE: f64 = 0.009;

/// A finish layer on the treads or risers, or the boards a stair on
/// stringers has.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct StepFinish {
    #[serde(default)]
    pub material: Option<ElementId>,
    pub thickness: f64,
}

/// A new ramp's slope: 1 : 12 (8,33 %), the steepest a ramp for people
/// of limited mobility may be (vyhláška MŽP SR 532/2002 Z. z.).
pub const RAMP_SLOPE: f64 = 1.0 / 12.0;

fn default_waist() -> f64 {
    0.15
}

/// One straight run of steps.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Flight {
    /// Middle of the first riser, in plan.
    pub start: DVec2,
    /// Unit direction of travel.
    pub dir: DVec2,
    pub risers: u32,
    /// Height of the bottom of the flight above the stair's base.
    pub z0: f64,
    /// A ramp's flight: its plan length (it has no treads).
    pub length: Option<f64>,
}

impl Flight {
    /// Plan length from the first riser to the last (a ramp's whole
    /// length).
    pub fn run(&self, tread: f64) -> f64 {
        if let Some(l) = self.length {
            return l;
        }
        self.risers.saturating_sub(1) as f64 * tread
    }

    pub fn end(&self, tread: f64) -> DVec2 {
        self.start + self.dir * self.run(tread)
    }
}

/// The parts of a stair, laid out.
#[derive(Clone, Debug, PartialEq)]
pub struct StairLayout {
    pub risers: u32,
    pub riser: f64,
    pub flights: Vec<Flight>,
    /// The landings' outlines in plan and their heights above the base.
    pub landings: Vec<(Vec<DVec2>, f64)>,
}

impl Stair {
    pub fn new(level: ElementId, start: DVec2, direction: f64) -> Self {
        Self {
            level,
            start,
            direction,
            width: 1.0,
            max_riser: 0.18,
            tread: 0.28,
            height: None,
            base_offset: 0.0,
            waist: default_waist(),
            landing: None,
            material: None,
            ramp: None,
            ramp_plan: None,
            carrier: StairCarrier::Concrete,
            stringer: None,
            tread_finish: None,
            riser_finish: None,
            risers_closed: true,
            shape: StairShape::Straight,
            winders: false,
            well: default_well(),
            walk: None,
            narrow: None,
            flats: false,
            in_flat: false,
            lift: false,
            to_norm: true,
            drawn: None,
            bearing: None,
            rebar: None,
        }
    }

    /// The plan form as built: an older straight stair with a landing
    /// is an L.
    pub fn form(&self) -> StairShape {
        if self.shape.is_straight() && self.landing.is_some() && self.ramp.is_none() {
            StairShape::L
        } else if self.ramp.is_some() {
            StairShape::Straight
        } else {
            self.shape
        }
    }

    /// Laid out tread by tread (winders, spirals) rather than in
    /// straight flights.
    pub fn by_steps(&self) -> bool {
        if self.drawn.is_some() {
            return true;
        }
        match self.form() {
            StairShape::Spiral => true,
            StairShape::L | StairShape::U => self.winders,
            StairShape::Straight => false,
        }
    }

    /// The turn: risers before it and its side, for `n` risers in all.
    pub fn turn(&self, n: u32) -> (u32, bool) {
        let l = self.landing.unwrap_or(Landing {
            after: n / 2,
            left: true,
        });
        (l.after.clamp(1, n.saturating_sub(1).max(1)), l.left)
    }

    /// The walking line's distance from the inner edge.
    pub fn walk_from_inner(&self) -> f64 {
        let w = self.width.max(0.1);
        match self.walk {
            Some(o) => (w - o).clamp(0.0, w),
            None => w / 2.0,
        }
    }

    /// The tread finish's thickness (the tread board's, on stringers).
    pub fn tread_t(&self) -> f64 {
        self.tread_finish.map_or(0.0, |f| f.thickness.max(0.0))
    }

    /// The riser finish's thickness, when the risers are closed.
    pub fn riser_t(&self) -> f64 {
        if !self.risers_closed {
            return 0.0;
        }
        self.riser_finish.map_or(0.0, |f| f.thickness.max(0.0))
    }

    /// The across-positions of the stringers' middles, from the stair's
    /// axis (left positive, looking up).
    pub fn stringer_offsets(&self) -> Vec<f64> {
        let Some(st) = &self.stringer else {
            return vec![];
        };
        match self.carrier {
            StairCarrier::Concrete => vec![],
            StairCarrier::CentreStringer => vec![0.0],
            StairCarrier::TwoStringers => {
                let o = (self.width / 2.0 - st.edge_offset - st.width / 2.0).max(0.0);
                vec![o, -o]
            }
        }
    }

    /// A ramp of slope [`RAMP_SLOPE`], 1,2 m wide.
    pub fn new_ramp(level: ElementId, start: DVec2, direction: f64) -> Self {
        Self {
            width: 1.2,
            ramp: Some(RAMP_SLOPE),
            ramp_plan: Some(Default::default()),
            ..Self::new(level, start, direction)
        }
    }

    pub fn dir(&self) -> DVec2 {
        DVec2::from_angle(self.direction.to_radians())
    }

    /// The total rise as built.
    pub fn rise(&self, model: &Model) -> f64 {
        self.height
            .unwrap_or_else(|| storey_height(model, self.level) - self.base_offset)
            .max(0.05)
    }

    /// Absolute height of the bottom.
    pub fn base(&self, model: &Model) -> f64 {
        elevation(model, self.level) + self.base_offset
    }

    /// The flights and landing for a rise of `rise`.
    pub fn layout(&self, rise: f64) -> StairLayout {
        if let Some(slope) = self.ramp_slope() {
            return self.ramp_layout(rise, slope);
        }
        if self.by_steps() {
            return self.step_layout(rise);
        }
        let n = riser_count(rise, self.max_riser);
        let r = rise / n as f64;
        let d = self.dir();
        let first = Flight {
            start: self.start,
            dir: d,
            risers: n,
            z0: 0.0,
            length: None,
        };
        let turned = match self.form() {
            StairShape::L | StairShape::U if n >= 2 => {
                let (after, left) = self.turn(n);
                Some(Landing { after, left })
            }
            _ => None,
        };
        let Some(l) = turned.filter(|l| l.after >= 1 && l.after < n) else {
            return StairLayout {
                risers: n,
                riser: r,
                flights: vec![first],
                landings: vec![],
            };
        };
        let f1 = Flight {
            risers: l.after,
            ..first
        };
        let w = self.width;
        let edge = f1.end(self.tread);
        let side = if l.left { d.perp() } else { -d.perp() };
        let center = edge + d * (w / 2.0);
        let (landing, f2) = if self.form() == StairShape::U {
            // a landing right across both flights and the well between,
            // as deep as a flight is wide; the second flight comes back
            let g = self.well.max(0.0);
            let far = side * (w / 2.0 + g + w);
            let mut landing = vec![
                edge - side * w / 2.0,
                edge + d * w - side * w / 2.0,
                edge + d * w + far,
                edge + far,
            ];
            if !l.left {
                landing.reverse();
            }
            let f2 = Flight {
                start: edge + side * (w + g),
                dir: -d,
                risers: n - l.after,
                z0: l.after as f64 * r,
                length: None,
            };
            (landing, f2)
        } else {
            let landing = vec![
                edge - d.perp() * w / 2.0,
                edge + d * w - d.perp() * w / 2.0,
                edge + d * w + d.perp() * w / 2.0,
                edge + d.perp() * w / 2.0,
            ];
            let f2 = Flight {
                start: center + side * (w / 2.0),
                dir: side,
                risers: n - l.after,
                z0: l.after as f64 * r,
                length: None,
            };
            (landing, f2)
        };
        StairLayout {
            risers: n,
            riser: r,
            flights: vec![f1, f2],
            landings: vec![(landing, l.after as f64 * r)],
        }
    }

    /// The path a handrail follows along one side, over the nosings
    /// (heights above the stair's base), set `inset` in from the edge.
    pub fn side_path(&self, rise: f64, left: bool, inset: f64) -> Vec<DVec3> {
        if self.by_steps() {
            return self.step_side_path(rise, left, inset);
        }
        let lay = self.layout(rise);
        let r = lay.riser;
        let off = self.width / 2.0 - inset;
        let mut out: Vec<DVec3> = Vec::new();
        for (k, f) in lay.flights.iter().enumerate() {
            let s = if left { f.dir.perp() } else { -f.dir.perp() } * off;
            // a ramp's starts on its foot, a stair's over the first nosing
            let a0 = if self.ramp.is_some() { 0.0 } else { r };
            let a = (f.start + s).extend(f.z0 + a0);
            let b = (f.end(self.tread) + s).extend(f.z0 + f.risers as f64 * r);
            let n = lay.risers;
            if self.ramp.is_some() && k > 0 {
                let f0 = lay.flights[k - 1];
                let to = (f.start - f0.end(0.0)).dot(f0.dir.perp());
                let turned = f0.dir.dot(f.dir) < 0.5;
                if let (true, Some(&last)) = (turned && (to > 0.0) != left, out.last()) {
                    // round the far corners of the landing
                    let ahead = f0.dir * (self.ramp_turn_depth() - inset);
                    out.push(last + ahead.extend(0.0));
                    if f0.dir.dot(f.dir) < -0.5 {
                        out.push(a.truncate().extend(f.z0) + ahead.extend(0.0));
                    }
                }
                out.push(a);
                out.push(b);
                continue;
            }
            let turned = matches!(self.form(), StairShape::L | StairShape::U);
            let outer = turned && self.turn(n).1 != left;
            if let (1, true, Some(&last)) = (k, outer, out.last()) {
                // round the far corners of the landing, outside the turn
                let d1 = lay.flights[0].dir;
                let ahead = d1 * (self.width - inset);
                out.push(last + ahead.extend(0.0));
                if self.form() == StairShape::U {
                    out.push((a.truncate() + ahead).extend(f.z0));
                }
                out.push(a.truncate().extend(f.z0));
            }
            out.push(a);
            out.push(b);
        }
        out.dedup_by(|a, b| a.distance(*b) < 1e-6);
        out
    }

    /// Plan footprint of each flight, counter-clockwise.
    pub fn flight_outlines(&self, rise: f64) -> Vec<Vec<DVec2>> {
        if self.by_steps() {
            return self.step_plan(rise).treads;
        }
        self.layout(rise)
            .flights
            .iter()
            .map(|f| {
                let n = f.dir.perp() * self.width / 2.0;
                let e = f.end(self.tread);
                vec![f.start - n, e - n, e + n, f.start + n]
            })
            .collect()
    }

    /// Every riser's nosing line in plan, first to last, each from one
    /// side of the flight to the other: what dimensions to the steps stand
    /// on (George 2026-11-24). A ramp has none.
    pub fn nosing_lines(&self, rise: f64) -> Vec<[DVec2; 2]> {
        if self.ramp.is_some() {
            return vec![];
        }
        if self.by_steps() {
            return self.step_plan(rise).nosings;
        }
        let mut out = vec![];
        for f in &self.layout(rise).flights {
            let n = f.dir.perp() * self.width / 2.0;
            for k in 0..f.risers {
                let c = f.start + f.dir * (k as f64 * self.tread);
                out.push([c - n, c + n]);
            }
        }
        out
    }
}

/// How many equal risers climb `rise` with none taller than `max_riser`.
pub fn riser_count(rise: f64, max_riser: f64) -> u32 {
    if !(rise > 0.0 && max_riser > 0.0) {
        return 1;
    }
    ((rise / max_riser) - 1e-9).ceil().clamp(1.0, 500.0) as u32
}

/// Which side of a stair a railing runs along.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct StairSide {
    pub stair: ElementId,
    pub left: bool,
}

/// A railing: posts and a top rail along a path, or along a stair's side.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Railing {
    pub level: ElementId,
    /// Points of the path, heights above the level. Ignored while the
    /// railing follows a stair.
    pub path: Vec<DVec3>,
    pub height: f64,
    pub post_spacing: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stair: Option<StairSide>,
    #[serde(default)]
    pub material: Option<ElementId>,
    /// The top rail's profile from the library (MU36); none: a square bar.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rail_profile: Option<String>,
    /// What fills it between the posts and under the top rail; none:
    /// only a bottom rail 100 mm over the floor.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub infill: Option<Infill>,
    /// What its metal is: stainless steel or aluminium (George
    /// 2026-11-24); none: painted steel as older railings were.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub metal: Option<RailMetal>,
    /// Posts, handrail and bars round tubes; else square (JAKL) ones.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub round: bool,
    /// The posts' outer size (side or diameter), m; none: [`POST_SIZE`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub post_size: Option<f64>,
    /// The handrail's outer size (side or diameter), m; none:
    /// [`RAIL_SIZE`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rail_size: Option<f64>,
    /// How its posts are fixed: standing on the floor, or beside it on
    /// the edge of the slab, stair or wall they guard.
    #[serde(default, skip_serializing_if = "Fixing::is_top")]
    pub fixing: Fixing,
    /// Only a handrail on brackets into a wall, no posts nor infill.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wall: Option<WallRail>,
    /// Fixed from the side: the clear gap from the edge's face to the
    /// posts, m; none: [`SIDE_GAP`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub side_gap: Option<f64>,
    /// Fixed from the side: how far the posts reach below the floor, m;
    /// none: [`SIDE_DROP`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub side_drop: Option<f64>,
    /// Detached from its stair ([`crate::detach`]): the side of the stair
    /// it ran along. Its path is its own; it still looks out to the side
    /// it did.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub was: Option<StairSide>,
}

/// A railing's metal (George 2026-11-24: stainless or aluminium).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RailMetal {
    Stainless,
    Aluminium,
}

impl RailMetal {
    pub const ALL: [RailMetal; 2] = [RailMetal::Stainless, RailMetal::Aluminium];

    pub fn label(self) -> &'static str {
        match self {
            RailMetal::Stainless => "Stainless steel",
            RailMetal::Aluminium => "Aluminium",
        }
    }
}

/// How a railing's posts are fixed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Fixing {
    /// On a base plate on top of the floor, the stair's treads.
    #[default]
    Top,
    /// From the side, on brackets into the edge of the slab, stair, ramp
    /// or wall: the posts stand outside it and reach below its top.
    Side,
}

impl Fixing {
    pub fn is_top(&self) -> bool {
        *self == Fixing::Top
    }

    pub fn label(self) -> &'static str {
        match self {
            Fixing::Top => "From the top",
            Fixing::Side => "From the side",
        }
    }
}

/// A handrail alone, on brackets into a wall.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct WallRail {
    /// The wall on the path's left (looking along it); else its right.
    pub left: bool,
    /// Clear distance from the wall's face to the handrail, m.
    pub clear: f64,
    /// Brackets no further apart than this, m.
    pub spacing: f64,
}

/// What a railing is filled with (STN 74 3305 3.2.2).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InfillKind {
    /// Upright bars (balusters) between the posts.
    #[default]
    Vertical,
    /// Bars along the top rail.
    Horizontal,
    /// A solid panel or glass, no gaps in it.
    Panel,
}

impl InfillKind {
    pub const ALL: [InfillKind; 3] = [
        InfillKind::Vertical,
        InfillKind::Horizontal,
        InfillKind::Panel,
    ];

    pub fn label(self) -> &'static str {
        match self {
            InfillKind::Vertical => "Upright bars",
            InfillKind::Horizontal => "Horizontal bars",
            InfillKind::Panel => "Solid panel or glass",
        }
    }
}

/// A railing's infill: its bars as many as keep each clear gap no wider
/// than `gap`, on a bottom rail `bottom` clear above the floor.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Infill {
    pub kind: InfillKind,
    /// The widest clear gap between the bars (and the posts), m.
    pub gap: f64,
    /// The bars' side, m.
    pub bar: f64,
    /// Clear height from the floor to the bottom rail's underside, m.
    pub bottom: f64,
    /// The bars round rods; else square ones.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub round: bool,
}

impl Default for Infill {
    fn default() -> Self {
        Infill {
            kind: InfillKind::Vertical,
            gap: 0.11,
            bar: 0.02,
            bottom: 0.08,
            round: false,
        }
    }
}

/// A railing part a maker sells: its outer size (side or diameter, m),
/// whether it is round, and its name and code in the maker's catalogue.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RailPart {
    pub size: f64,
    pub round: bool,
    pub name: &'static str,
}

const fn part(size: f64, round: bool, name: &'static str) -> RailPart {
    RailPart { size, round, name }
}

/// Posts of a metal (George 2026-11-24): stainless from UMAKOV (AISI 304,
/// umakov.sk), aluminium from ALZABRADLI (EN AW 6060, zabradlie.sk).
pub fn rail_posts(metal: RailMetal) -> &'static [RailPart] {
    static STAINLESS: [RailPart; 2] = [
        part(0.0424, true, "Ø42,4×2 UMAKOV A/42,4x2"),
        part(0.04, false, "40×40×2 UMAKOV A 40x40x2"),
    ];
    static ALUMINIUM: [RailPart; 2] = [
        part(0.04, true, "Ø40 ALZA 114201 / 114202"),
        part(0.05, true, "Ø50 ALZA 115253"),
    ];
    match metal {
        RailMetal::Stainless => &STAINLESS,
        RailMetal::Aluminium => &ALUMINIUM,
    }
}

/// Handrails of a metal, from the same makers.
pub fn rail_handrails(metal: RailMetal) -> &'static [RailPart] {
    static STAINLESS: [RailPart; 2] = [
        part(0.0424, true, "Ø42,4×2 UMAKOV A/42,4x2"),
        part(0.04, false, "40×40 UMAKOV AJP-M 40x40"),
    ];
    static ALUMINIUM: [RailPart; 2] = [
        part(0.05, true, "Ø50×2,5 ALZA 115251"),
        part(0.06, true, "Ø60×2,5 ALZA 116252"),
    ];
    match metal {
        RailMetal::Stainless => &STAINLESS,
        RailMetal::Aluminium => &ALUMINIUM,
    }
}

/// Infill bars of a metal, from the same makers (UMAKOV's square sets
/// are filled with its Ø12 tube too).
pub fn rail_bars(metal: RailMetal) -> &'static [RailPart] {
    static STAINLESS: [RailPart; 1] = [part(0.012, true, "Ø12×1,5 UMAKOV A/12x1,5")];
    static ALUMINIUM: [RailPart; 2] = [
        part(0.016, true, "Ø16×2 ALZA 110201"),
        part(0.02, false, "20×20 UMAKOV FG-S20x20"),
    ];
    match metal {
        RailMetal::Stainless => &STAINLESS,
        RailMetal::Aluminium => &ALUMINIUM,
    }
}

/// What a railing is, as George listed them (2026-11-24): upright bars,
/// level bars, safety glass, or a handrail alone on a wall.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RailingType {
    UprightBars,
    LevelBars,
    Glass,
    WallHandrail,
}

impl RailingType {
    pub const ALL: [RailingType; 4] = [
        RailingType::UprightBars,
        RailingType::LevelBars,
        RailingType::Glass,
        RailingType::WallHandrail,
    ];

    pub fn label(self) -> &'static str {
        match self {
            RailingType::UprightBars => "Upright bars",
            RailingType::LevelBars => "Horizontal bars",
            RailingType::Glass => "Safety glass",
            RailingType::WallHandrail => "Handrail on a wall",
        }
    }

    /// The type a railing is, read back from its parts.
    pub fn of(r: &Railing) -> Option<RailingType> {
        if r.wall.is_some() {
            return Some(RailingType::WallHandrail);
        }
        Some(match r.infill?.kind {
            InfillKind::Vertical => RailingType::UprightBars,
            InfillKind::Horizontal => RailingType::LevelBars,
            InfillKind::Panel => RailingType::Glass,
        })
    }

    /// Make `r` this type, of `metal` with round or square parts: its
    /// posts, handrail and bars the catalogue's first of that shape.
    pub fn apply(self, r: &mut Railing, metal: RailMetal, round: bool) {
        let pick = |list: &[RailPart]| {
            list.iter()
                .find(|p| p.round == round)
                .or(list.first())
                .copied()
        };
        r.metal = Some(metal);
        r.round = round;
        r.post_size = pick(rail_posts(metal)).map(|p| p.size);
        r.rail_size = pick(rail_handrails(metal)).map(|p| p.size);
        r.rail_profile = None;
        let bar = pick(rail_bars(metal));
        let mut f = r.infill.unwrap_or_default();
        if let Some(b) = bar {
            f.bar = b.size;
            f.round = b.round;
        }
        r.wall = None;
        match self {
            RailingType::UprightBars => f.kind = InfillKind::Vertical,
            RailingType::LevelBars => f.kind = InfillKind::Horizontal,
            RailingType::Glass => f.kind = InfillKind::Panel,
            RailingType::WallHandrail => {
                r.wall = Some(WallRail {
                    left: true,
                    clear: WALL_CLEAR,
                    spacing: WALL_BRACKET_SPACING,
                });
                r.infill = None;
                return;
            }
        }
        r.infill = Some(f);
    }
}

/// How many bars of side `bar` fill `clear` so no gap is wider than
/// `gap`, and the gap they leave.
pub fn bars_in(clear: f64, gap: f64, bar: f64) -> (usize, f64) {
    if clear <= gap || gap <= 0.0 {
        return (0, clear.max(0.0));
    }
    let n = ((clear - gap) / (gap + bar) - 1e-9).ceil().max(0.0) as usize;
    (n, (clear - n as f64 * bar) / (n + 1) as f64)
}

/// Rail and post section sizes.
pub const RAIL_SIZE: f64 = 0.05;
pub const POST_SIZE: f64 = 0.04;

/// Laminated safety glass Connex 4.4.2 (two 4 mm panes, two 0,38 mm PVB
/// foils), the glass ALZABRADLI's model D is filled with.
pub const GLASS_442: f64 = 0.00876;

// Fixing parts. UMAKOV (umakov.sk) sells them by code only; the sizes
// read from the codes: a top flange A6/85x42x6 (Ø85, 6 mm) and a side
// anchor A6/021-6-A "D100/d42" (a Ø100 rosette). What their pages don't
// give (the standoff, the reach below the floor, a wall bracket's
// projection, a pane's clearance) is provisional until George gives his
// figures (asked 2026-11-24), and editable on each railing.

/// A top-fixed post's flange: across and thick, m.
pub const BASE_PLATE: f64 = 0.085;
pub const BASE_T: f64 = 0.006;
/// A side anchor's rosette across, m, and any rosette's thickness.
pub const SIDE_ROSETTE: f64 = 0.1;
pub const ROSETTE_T: f64 = 0.006;
/// Fixed from the side: the clear gap from the edge's face to the post
/// (provisional).
pub const SIDE_GAP: f64 = 0.03;
/// Fixed from the side: how far the post reaches below the floor
/// (provisional).
pub const SIDE_DROP: f64 = 0.2;
/// The side anchors' heights: the upper one this far under the floor,
/// the lower one this far over the post's foot (provisional).
pub const SIDE_UPPER: f64 = 0.05;
pub const SIDE_LOWER: f64 = 0.05;
/// A side anchor's threaded rod, M10 as in UMAKOV's sets.
pub const SIDE_ROD: f64 = 0.01;
/// A wall handrail: clear of the wall's face, brackets no further apart
/// (provisional), the bracket's rod and rosette, and how far under the
/// handrail its arm runs.
pub const WALL_CLEAR: f64 = 0.06;
pub const WALL_BRACKET_SPACING: f64 = 1.0;
pub const WALL_BRACKET_ROD: f64 = 0.012;
pub const WALL_ROSETTE: f64 = 0.06;
pub const WALL_BRACKET_DROP: f64 = 0.03;
/// A glass pane's clearance from the posts and rails (provisional).
pub const GLASS_GAP: f64 = 0.02;

impl Railing {
    pub fn new(level: ElementId, path: Vec<DVec3>) -> Self {
        Self {
            level,
            path,
            height: 1.0,
            post_spacing: 1.2,
            stair: None,
            material: None,
            rail_profile: None,
            infill: None,
            metal: None,
            round: false,
            post_size: None,
            rail_size: None,
            fixing: Fixing::Top,
            wall: None,
            side_gap: None,
            side_drop: None,
            was: None,
        }
    }

    /// Fixed from the side: the clear gap from the edge's face to the
    /// posts, m.
    pub fn gap_to_edge(&self) -> f64 {
        self.side_gap.unwrap_or(SIDE_GAP)
    }

    /// The posts' outer size (side or diameter), m.
    pub fn post(&self) -> f64 {
        self.post_size.unwrap_or(POST_SIZE)
    }

    /// The handrail's outer size (side or diameter), m.
    pub fn rail(&self) -> f64 {
        self.rail_size.unwrap_or(RAIL_SIZE)
    }

    /// Which way is out, per segment of `path`: the plan normal pointing
    /// away from what the railing guards. A stair's railing looks away
    /// from the stair; a wall handrail toward its wall; another railing
    /// toward the side whose floor lies lower (the fall), the left when
    /// both are the same.
    pub fn outward(&self, model: &Model, path: &[DVec3]) -> Vec<DVec2> {
        let side = |left: bool, d: DVec2| if left { d.perp() } else { -d.perp() };
        path.windows(2)
            .map(|w| {
                let d = (w[1] - w[0]).truncate().try_normalize().unwrap_or(DVec2::X);
                if let Some(wr) = self.wall {
                    return side(wr.left, d);
                }
                if let Some(st) = self.stair.or(self.was) {
                    return side(st.left, d);
                }
                let mid = (w[0] + w[1]) / 2.0;
                // a floor at the railing's own height counts as under it
                let floor = |s: f64| {
                    crate::railcheck::floor_under(
                        model,
                        mid.truncate() + d.perp() * (0.3 * s),
                        mid.z + 0.05,
                    )
                };
                if floor(-1.0) < floor(1.0) - 1e-3 {
                    -d.perp()
                } else {
                    d.perp()
                }
            })
            .collect()
    }

    /// A railing along one side of `stair`.
    pub fn along_stair(model: &Model, stair: ElementId, left: bool) -> Option<Self> {
        let Some(ElementKind::Stair(s)) = model.get(stair).map(|e| &e.kind) else {
            return None;
        };
        let mut r = Self::new(s.level, vec![]);
        r.stair = Some(StairSide { stair, left });
        Some(r)
    }

    /// The path as built, in model coordinates.
    pub fn path_in(&self, model: &Model) -> Vec<DVec3> {
        if let Some(side) = self.stair {
            if let Some(ElementKind::Stair(s)) = model.get(side.stair).map(|e| &e.kind) {
                let z = s.base(model);
                // fixed from the side it runs at the stair's edge, its posts
                // outside; a wall handrail clear of the wall
                let inset = match (self.wall, self.fixing) {
                    (Some(w), _) => w.clear + self.rail() / 2.0,
                    (None, Fixing::Side) => 0.0,
                    (None, Fixing::Top) => RAIL_SIZE,
                };
                return s
                    .side_path(s.rise(model), side.left, inset)
                    .into_iter()
                    .map(|p| p + DVec3::Z * z)
                    .collect();
            }
        }
        let z = elevation(model, self.level);
        self.path.iter().map(|p| *p + DVec3::Z * z).collect()
    }

    pub fn length(&self, model: &Model) -> f64 {
        self.path_in(model)
            .windows(2)
            .map(|w| w[0].truncate().distance(w[1].truncate()))
            .sum()
    }

    /// Where posts stand: every corner, and in between no further apart
    /// than the spacing; on the floor (the path's height), fixed from the
    /// side out past the edge. A wall handrail has none.
    pub fn posts(&self, model: &Model) -> Vec<DVec3> {
        if self.wall.is_some() {
            return vec![];
        }
        posts_along(&self.axis(model), self.post_spacing)
    }

    /// The line its posts, rails and infill stand on, in model
    /// coordinates at the floor's height: the path, or fixed from the side
    /// the path moved out past the edge by [`SIDE_GAP`] and half a post; a
    /// wall handrail's centre line, clear of the wall the path runs on.
    pub fn axis(&self, model: &Model) -> Vec<DVec3> {
        let path = self.path_in(model);
        if let Some(w) = self.wall {
            // drawn along the wall's face; a stair's already clear of it
            if self.stair.or(self.was).is_some() {
                return path;
            }
            let out = self.outward(model, &path);
            return offset_path(&path, &out, -(w.clear + self.rail() / 2.0));
        }
        if self.fixing != Fixing::Side {
            return path;
        }
        let out = self.outward(model, &path);
        offset_path(&path, &out, self.gap_to_edge() + self.post() / 2.0)
    }

    /// How far a post fixed from the side reaches below the floor: to its
    /// lower bracket, [`SIDE_DROP`].
    pub fn drop(&self) -> f64 {
        match (self.fixing, self.wall) {
            (Fixing::Side, None) => self.side_drop.unwrap_or(SIDE_DROP),
            _ => 0.0,
        }
    }
}

/// `path` moved `by` sideways, each segment along its own `out` normal,
/// corners mitred.
pub fn offset_path(path: &[DVec3], out: &[DVec2], by: f64) -> Vec<DVec3> {
    let n = path.len();
    (0..n)
        .map(|i| {
            let a = out.get(i.wrapping_sub(1)).or(out.get(i)).copied();
            let b = out.get(i).or(out.get(i.wrapping_sub(1))).copied();
            let (Some(a), Some(b)) = (a, b) else {
                return path[i];
            };
            let m = (a + b).try_normalize().unwrap_or(a);
            let k = m.dot(a).max(0.3);
            path[i] + (m * (by / k)).extend(0.0)
        })
        .collect()
}

/// Post positions along `path`: each corner, and evenly between.
pub fn posts_along(path: &[DVec3], spacing: f64) -> Vec<DVec3> {
    let mut out = Vec::new();
    for w in path.windows(2) {
        let len = w[0].truncate().distance(w[1].truncate());
        let n = if spacing > 0.0 {
            (len / spacing - 1e-9).ceil().max(1.0) as usize
        } else {
            1
        };
        for i in 0..n {
            out.push(w[0].lerp(w[1], i as f64 / n as f64));
        }
    }
    if let Some(last) = path.last() {
        out.push(*last);
    }
    out
}

/// The elevation of a level, 0 when it is missing.
/// How far below height `z` the underside of a slab at plan point `at`
/// lies, for a slab that `z` is inside of (its top at or above `z`, its
/// underside below). None when no slab there holds `z`.
pub fn slab_depth_at(model: &Model, at: DVec2, z: f64) -> Option<f64> {
    model
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::Slab(s) => Some(s),
            _ => None,
        })
        .filter_map(|s| {
            let top = s.top(elevation(model, s.level));
            let bottom = top - s.thickness;
            (top >= z - 1e-3 && bottom < z - 1e-3 && crate::polygon::contains(&s.outline(), at))
                .then_some(z - bottom)
        })
        .fold(None, |m: Option<f64>, d| Some(m.map_or(d, |m| m.max(d))))
}

/// Where a new beam on `level` from `a` to `b` hangs: its top at the
/// underside of the slab above, so it never sits inside it.
pub fn beam_top_offset(model: &Model, level: ElementId, a: DVec2, b: DVec2) -> f64 {
    let top = elevation(model, level) + storey_height(model, level);
    slab_depth_at(model, (a + b) / 2.0, top).unwrap_or(0.0)
}

pub fn elevation(model: &Model, level: ElementId) -> f64 {
    model.level(level).map_or(0.0, |l| l.elevation)
}

/// The nearest level above `level`.
pub fn level_above(model: &Model, level: ElementId) -> Option<ElementId> {
    let z = model.level(level)?.elevation;
    model
        .levels()
        .filter(|(_, l)| l.elevation > z + 1e-6)
        .min_by(|a, b| a.1.elevation.total_cmp(&b.1.elevation))
        .map(|(e, _)| e.id)
}

/// Floor-to-floor height of a level: up to the next level above, else
/// the level's own height.
pub fn storey_height(model: &Model, level: ElementId) -> f64 {
    let Some(l) = model.level(level) else {
        return 3.0;
    };
    model
        .levels()
        .map(|(_, o)| o.elevation - l.elevation)
        .filter(|d| *d > 1e-6)
        .fold(None, |m: Option<f64>, d| Some(m.map_or(d, |m| m.min(d))))
        .unwrap_or(l.height)
}

fn positive(v: f64, what: &str) -> Result<(), String> {
    if v.is_finite() && v > 0.0 {
        Ok(())
    } else {
        Err(format!("{what} must be positive, got {v}"))
    }
}

fn finite(v: f64, what: &str) -> Result<(), String> {
    if v.is_finite() {
        Ok(())
    } else {
        Err(format!("{what} must be a number"))
    }
}

/// Checks for the elements in this module.
pub fn validate(kind: &ElementKind) -> Result<(), String> {
    match kind {
        ElementKind::Column(c) => {
            c.profile.check()?;
            finite(c.base_offset, "column base offset")?;
            finite(c.rotation, "column rotation")?;
            if !c.position.is_finite() {
                return Err("column position must be finite".into());
            }
            if let crate::WallTop::UpToLevel { offset, .. } = c.top {
                finite(offset, "column top offset")?;
            }
            match c.height {
                Some(h) => positive(h, "column height"),
                None => Ok(()),
            }
        }
        ElementKind::Beam(b) => {
            positive(b.width, "beam width")?;
            positive(b.depth, "beam depth")?;
            finite(b.top_offset, "beam top offset")?;
            positive(b.length(), "beam length")?;
            let truss = b.framing.as_ref().and_then(|f| f.truss.as_ref());
            truss.map_or(Ok(()), |t| t.validate())
        }
        ElementKind::Roof(r) => {
            positive(r.thickness, "roof thickness")?;
            finite(r.base_offset, "roof base offset")?;
            if !(r.overhang.is_finite() && r.overhang >= 0.0) {
                return Err("roof overhang must not be negative".into());
            }
            if r.boundary.len() < 3 || r.boundary.iter().any(|p| !p.is_finite()) {
                return Err("a roof outline needs at least 3 corners".into());
            }
            if r.shape != RoofShape::Flat && !(r.pitch > 0.0 && r.pitch < 80.0) {
                return Err(format!(
                    "roof pitch must be between 0° and 80°, got {}",
                    r.pitch
                ));
            }
            crate::roofplanes::validate(r)?;
            crate::slab::check_holes(&r.holes)
        }
        ElementKind::Stair(s) => {
            positive(s.width, "stair width")?;
            positive(s.tread, "tread depth")?;
            positive(s.max_riser, "riser height")?;
            positive(s.waist, "stair waist")?;
            finite(s.base_offset, "stair base offset")?;
            finite(s.direction, "stair direction")?;
            if let Some(r) = s.ramp {
                positive(r, "ramp slope")?;
            }
            if let Some(p) = &s.ramp_plan {
                positive(p.max_run, "longest ramp flight")?;
                positive(p.landing, "ramp landing length")?;
                finite(p.gap, "gap between ramp flights")?;
            }
            if let Some(h) = s.height {
                positive(h, "stair rise")?;
            }
            if !s.start.is_finite() {
                return Err("stair start must be finite".into());
            }
            if let Some(d) = &s.drawn {
                d.validate()?;
            }
            Ok(())
        }
        ElementKind::Footing(f) => f.validate(),
        ElementKind::Railing(r) => {
            positive(r.height, "railing height")?;
            positive(r.post_spacing, "post spacing")?;
            if r.stair.is_none() && r.path.len() < 2 {
                return Err("a railing path needs two points".into());
            }
            if r.path.iter().any(|p| !p.is_finite()) {
                return Err("railing points must be finite".into());
            }
            Ok(())
        }
        _ => Ok(()),
    }
}

/// The level of a member, if `kind` is one.
pub fn level_of(kind: &ElementKind) -> Option<ElementId> {
    Some(match kind {
        ElementKind::Column(c) => c.level,
        ElementKind::Beam(b) => b.level,
        ElementKind::Roof(r) => r.level,
        ElementKind::Stair(s) => s.level,
        ElementKind::Railing(r) => r.level,
        ElementKind::Footing(f) => f.level,
        ElementKind::Part(p) => p.level,
        ElementKind::Site(s) => s.level,
        ElementKind::Pipe(p) => p.level,
        ElementKind::Flashing(f) => f.level,
        ElementKind::Soffit(s) => s.level,
        ElementKind::RoofWindow(w) => w.level,
        ElementKind::Dormer(d) => d.level,
        ElementKind::Lift(l) => l.level,
        ElementKind::Escalator(x) => x.level,
        ElementKind::RetainingWall(w) => w.level,
        ElementKind::Fence(f) => f.level,
        _ => return None,
    })
}

/// The level reference of a member, to repoint when pasting.
pub fn level_mut(kind: &mut ElementKind) -> Option<&mut ElementId> {
    Some(match kind {
        ElementKind::Column(c) => &mut c.level,
        ElementKind::Beam(b) => &mut b.level,
        ElementKind::Roof(r) => &mut r.level,
        ElementKind::Stair(s) => &mut s.level,
        ElementKind::Railing(r) => &mut r.level,
        ElementKind::Footing(f) => &mut f.level,
        ElementKind::Part(p) => &mut p.level,
        ElementKind::Site(s) => &mut s.level,
        ElementKind::Pipe(p) => &mut p.level,
        ElementKind::Flashing(f) => &mut f.level,
        ElementKind::Soffit(s) => &mut s.level,
        ElementKind::RoofWindow(w) => &mut w.level,
        ElementKind::Dormer(d) => &mut d.level,
        ElementKind::Lift(l) => &mut l.level,
        ElementKind::Escalator(x) => &mut x.level,
        ElementKind::RetainingWall(w) => &mut w.level,
        ElementKind::Fence(f) => &mut f.level,
        _ => return None,
    })
}

/// What a member is made of.
pub fn material_mut(kind: &mut ElementKind) -> Option<&mut Option<ElementId>> {
    Some(match kind {
        ElementKind::Column(c) => &mut c.material,
        ElementKind::Beam(b) => &mut b.material,
        ElementKind::Roof(r) => &mut r.material,
        ElementKind::Stair(s) => &mut s.material,
        ElementKind::Lift(l) => &mut l.material,
        ElementKind::Railing(r) => &mut r.material,
        ElementKind::RetainingWall(w) => &mut w.material,
        ElementKind::Fence(f) => &mut f.material,
        ElementKind::Footing(f) => &mut f.material,
        ElementKind::Part(p) => &mut p.material,
        ElementKind::Site(s) => &mut s.material,
        _ => return None,
    })
}

pub fn material(kind: &ElementKind) -> Option<ElementId> {
    match kind {
        ElementKind::Column(c) => c.material,
        ElementKind::Beam(b) => b.material,
        ElementKind::Roof(r) => r.material,
        ElementKind::Stair(s) => s.material,
        ElementKind::Lift(l) => l.material,
        ElementKind::Railing(r) => r.material,
        ElementKind::RetainingWall(w) => w.material,
        ElementKind::Fence(f) => f.material,
        ElementKind::Footing(f) => f.material,
        ElementKind::Part(p) => p.material,
        ElementKind::Site(s) => s.material,
        _ => None,
    }
}

/// Is this one of the elements in this module?
pub fn is_member(kind: &ElementKind) -> bool {
    level_of(kind).is_some()
}

/// A library section's outline turned over by `factor` (one of its axes
/// negated), still running the same way round.
fn flip_section(s: &mut Section, factor: DVec2) {
    for p in &mut s.points {
        *p *= factor;
    }
    s.points.reverse();
}

/// Move, turn or scale a member. `None` when it can't take `t`.
pub fn transform(model: &Model, kind: &mut ElementKind, t: &Xform) -> Option<()> {
    // a part can tilt: it then stands on a plane of its own
    if !t.keeps_upright() && !matches!(kind, ElementKind::Part(_)) {
        return None;
    }
    let dz = match t {
        Xform::Move(d) => d.z,
        _ => 0.0,
    };
    let turn = match t {
        Xform::Rotate { degrees, .. } => *degrees,
        _ => 0.0,
    };
    match kind {
        ElementKind::Column(c) => {
            let at = c.position;
            c.position = t.point2(c.position);
            c.rotation = (c.rotation + turn).rem_euclid(360.0);
            c.base_offset += dz;
            // its mark dragged off it turns with it
            if let Some(o) = &mut c.mark_at {
                *o = t.point2(at + *o) - c.position;
            }
            match t {
                Xform::Scale { factor, .. } => match &mut c.profile {
                    Profile::Rectangle { width, depth } => {
                        *width *= factor;
                        *depth *= factor;
                    }
                    Profile::Round { diameter } => *diameter *= factor,
                },
                // a mirror in plan: square and round columns look the same
                // turned over, so it only goes to the mirrored place
                Xform::Stretch { factor, .. } => {
                    c.rotation = crate::transform::mirrored_angle(c.rotation, *factor)?;
                    // a steel section that is not symmetric (an angle, a
                    // channel) turns over with it (George 2026-11-26)
                    if factor.x * factor.y < 0.0 {
                        if let Some(s) = &mut c.section {
                            flip_section(s, DVec2::new(1.0, -1.0));
                        }
                    }
                }
                _ => {}
            }
        }
        ElementKind::Beam(b) => {
            b.start = t.point2(b.start);
            b.end = t.point2(b.end);
            b.top_offset -= dz;
            if matches!(t, Xform::Stretch { .. }) && b.length() < 1e-6 {
                return None;
            }
            // the face it lies on and its ends' cuts turn (and, mirrored,
            // turn over) with it: a rafter on a roof face mirrored onto
            // the other face (George 2026-11-26)
            let normal = |v: DVec3| match t {
                Xform::Stretch { factor, .. } => (v / *factor).normalize_or(v),
                _ => t.direction(v),
            };
            b.up = b.up.map(normal);
            for c in b.cuts.iter_mut().flatten() {
                *c = normal(*c);
            }
            // mirrored, a section that is not symmetric (an angle, a
            // channel) turns over: what was on its left is on its right
            if let Xform::Stretch { factor, .. } = t {
                if factor.x * factor.y * factor.z < 0.0 {
                    if let Some(s) = &mut b.section {
                        flip_section(s, DVec2::new(-1.0, 1.0));
                    }
                }
            }
        }
        ElementKind::Roof(r) => {
            for p in r.boundary.iter_mut().chain(r.holes.iter_mut().flatten()) {
                *p = t.point2(*p);
            }
            r.base_offset += dz;
            r.transform_planes(t);
            if crate::polygon::signed_area2(&r.boundary) < 0.0 {
                // a mirror: run the outline the other way, keeping its eave
                let n = r.boundary.len();
                r.boundary.reverse();
                r.edge = (2 * n - 2 - r.edge % n) % n;
            }
        }
        ElementKind::Stair(s) => {
            let d = s.dir();
            s.start = t.point2(s.start);
            let nd = t.point2(d) - t.point2(DVec2::ZERO);
            s.direction = nd.to_angle().to_degrees().rem_euclid(360.0);
            s.base_offset += dz;
            if let (Xform::Stretch { factor, .. }, Some(l)) = (t, s.landing.as_mut()) {
                if factor.x * factor.y < 0.0 {
                    l.left = !l.left;
                }
            }
            if let (Xform::Stretch { factor, .. }, Some(p)) = (t, s.ramp_plan.as_mut()) {
                if factor.x * factor.y < 0.0 {
                    p.left = !p.left;
                }
            }
            if let (Xform::Stretch { factor, .. }, Some(d)) = (t, s.drawn.as_mut()) {
                if factor.x * factor.y < 0.0 {
                    d.mirror();
                }
            }
        }
        ElementKind::RetainingWall(w) => {
            let o = t.point2(DVec2::ZERO);
            for p in &mut w.points {
                *p = t.point2(*p);
            }
            // a mirror turns its sides and its arcs over
            if (t.point2(DVec2::X) - o).perp_dot(t.point2(DVec2::Y) - o) < 0.0 {
                w.flip();
                w.bulges.iter_mut().for_each(|k| *k = -*k);
            }
            w.base_offset += dz;
        }
        ElementKind::Fence(f) => {
            let o = t.point2(DVec2::ZERO);
            for p in &mut f.points {
                *p = t.point2(*p);
            }
            for g in &mut f.gates {
                g.at = t.point2(g.at);
            }
            if (t.point2(DVec2::X) - o).perp_dot(t.point2(DVec2::Y) - o) < 0.0 {
                f.mirror();
            }
            f.base_offset += dz;
        }
        ElementKind::Escalator(x) => {
            let d = DVec2::from_angle(x.rotation.to_radians());
            x.at = t.point2(x.at);
            let nd = t.point2(d) - t.point2(DVec2::ZERO);
            x.rotation = nd.to_angle().to_degrees().rem_euclid(360.0);
            x.base_offset += dz;
        }
        ElementKind::Lift(l) => {
            let d = DVec2::from_angle(l.rotation.to_radians());
            l.at = t.point2(l.at);
            let mut nd = t.point2(d) - t.point2(DVec2::ZERO);
            if let Xform::Stretch { factor, .. } = t {
                if factor.x * factor.y < 0.0 {
                    l.mirror();
                    // its own left and right changed places: the mirror of
                    // its front with them swapped back
                    nd = -nd;
                }
            }
            l.rotation = nd.to_angle().to_degrees().rem_euclid(360.0);
            l.base_offset += dz;
        }
        ElementKind::Footing(f) => {
            f.lift(dz);
            // one under a wall or a column goes where its host goes
            if f.host.is_some_and(|h| model.get(h).is_some()) {
                return Some(());
            }
            f.start = t.point2(f.start);
            f.end = t.point2(f.end);
            f.rotation = (f.rotation + turn).rem_euclid(360.0);
            if f.kind == crate::FootingKind::Strip && f.start.distance(f.end) < 1e-6 {
                return None;
            }
        }
        ElementKind::Railing(r) => {
            // a mirror turns the side a detached one looks out to
            if let Some(w) = &mut r.was {
                let o = t.point2(DVec2::ZERO);
                if (t.point2(DVec2::X) - o).perp_dot(t.point2(DVec2::Y) - o) < 0.0 {
                    w.left = !w.left;
                }
            }
            if r.stair.is_some() {
                // a railing on a stair goes where the stair goes
                return if matches!(t, Xform::Move(_)) {
                    Some(())
                } else {
                    None
                };
            }
            let z = elevation(model, r.level);
            for p in &mut r.path {
                *p = t.point3(*p + DVec3::Z * z) - DVec3::Z * z;
            }
        }
        ElementKind::Part(p) => {
            let lift = elevation(model, p.level);
            crate::parts::transform(p, t, lift)?
        }
        ElementKind::Site(s) => crate::site::transform(s, t)?,
        _ => return None,
    }
    Some(())
}

/// Where a member is, for turning and scaling it about itself.
pub fn pivot(model: &Model, e: &Element) -> Option<DVec3> {
    Some(match &e.kind {
        ElementKind::Column(c) => c.position.extend(c.span(model).0),
        ElementKind::Beam(b) => ((b.start + b.end) / 2.0).extend(b.top(model)),
        ElementKind::Roof(r) => {
            let n = r.boundary.len().max(1) as f64;
            (r.boundary.iter().copied().sum::<DVec2>() / n).extend(r.base(model))
        }
        ElementKind::Stair(s) => s.start.extend(s.base(model)),
        ElementKind::Lift(l) => l.at.extend(elevation(model, l.level) + l.base_offset),
        ElementKind::RetainingWall(w) => {
            let n = w.points.len().max(1) as f64;
            let c = w.points.iter().sum::<DVec2>() / n;
            c.extend(elevation(model, w.level) + w.base_offset)
        }
        ElementKind::Fence(f) => {
            let n = f.points.len().max(1) as f64;
            let c = f.points.iter().sum::<DVec2>() / n;
            c.extend(elevation(model, f.level) + f.base_offset)
        }
        ElementKind::Escalator(x) => x.at.extend(elevation(model, x.level) + x.base_offset),
        ElementKind::Railing(r) => {
            let p = r.path_in(model);
            let n = p.len().max(1) as f64;
            p.iter().copied().sum::<DVec3>() / n
        }
        ElementKind::Footing(f) => f.anchor(model),
        ElementKind::Part(p) => p.pivot(model)?,
        ElementKind::Site(s) => s.pivot(model)?,
        _ => return None,
    })
}

/// How a grip on a member moves.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum GripMove {
    /// Anywhere on the horizontal plane through it.
    Flat,
    /// Up and down.
    Vertical,
    /// Along a direction in plan.
    Along(DVec2),
    /// Across the plan, and in sections and elevations up and down too.
    Space,
    /// In the upright plane along a direction in plan.
    Upright(DVec2),
}

/// A drag handle on a member.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grip {
    pub at: DVec3,
    pub how: GripMove,
}

/// The grips of a member: ends, corners, heights.
pub fn grips(model: &Model, e: &Element) -> Vec<Grip> {
    let flat = |at| Grip {
        at,
        how: GripMove::Flat,
    };
    let up = |at| Grip {
        at,
        how: GripMove::Vertical,
    };
    match &e.kind {
        ElementKind::FreeMesh(m) => crate::massform::grips(model, m),
        // the points of a wall's own outline
        ElementKind::Wall(w) => {
            let z = crate::walls::base_z(model, w);
            let d = w.direction();
            crate::wallshape::points(w)
                .into_iter()
                .map(|p| Grip {
                    at: (w.start + d * p.x * w.length()).extend(z + p.y),
                    how: GripMove::Upright(d),
                })
                .collect()
        }
        ElementKind::Column(c) => {
            let (z0, z1) = c.span(model);
            // the base grip moves it across the plan; the two upright
            // ones, best dragged in a section, set its top and its base
            vec![
                flat(c.position.extend(z0)),
                up(c.position.extend(z1)),
                up(c.position.extend(z0)),
            ]
        }
        ElementKind::Beam(b) => {
            let z = b.top(model);
            let mut out = vec![
                flat(b.start.extend(z)),
                flat(b.end.extend(z)),
                up(((b.start + b.end) / 2.0).extend(z - b.depth)),
            ];
            let dir = (b.end - b.start).normalize_or_zero();
            let nodes = crate::truss::of(e).map(|t| t.nodes()).unwrap_or_default();
            out.extend(nodes.iter().map(|p| Grip {
                at: (b.start + dir * p.x).extend(z - b.depth + p.y),
                how: GripMove::Upright(dir),
            }));
            out
        }
        ElementKind::Roof(r) => {
            let z = r.base(model);
            // its own planes: their corners, then each one's height
            if let Some(planes) = &r.planes {
                return r
                    .plane_corners()
                    .into_iter()
                    .map(|(p, h)| flat(p.extend(z + h)))
                    .chain(planes.iter().map(|f| {
                        let (p, h) = crate::roofplanes::middle(f);
                        up(p.extend(z + h))
                    }))
                    .collect();
            }
            let mut out: Vec<Grip> = r.boundary.iter().map(|p| flat(p.extend(z))).collect();
            let c = r.boundary.iter().copied().sum::<DVec2>() / r.boundary.len().max(1) as f64;
            out.push(up(c.extend(z + r.peak())));
            out
        }
        ElementKind::Stair(s) => {
            let rise = s.rise(model);
            let lay = s.layout(rise);
            let z = s.base(model);
            let f = lay.flights[0];
            let mut out = vec![flat(s.start.extend(z))];
            // drawn steps: their corners, each on its lowest tread
            if let Some(d) = &s.drawn {
                let zs = d.heights();
                out.extend(
                    d.points()
                        .into_iter()
                        .zip(zs)
                        .map(|(p, k)| flat(s.step_to_model(p).extend(z + k * lay.riser))),
                );
                return out;
            }
            // the far side of the first flight sets its width
            out.push(Grip {
                at: (f.start + f.dir.perp() * s.width / 2.0).extend(z),
                how: GripMove::Along(f.dir.perp()),
            });
            // the end of the last flight sets the tread depth
            // (a ramp's its slope; one that turns by its first flight)
            let last = match s.ramp_plan {
                Some(p) if s.ramp.is_some() && p.shape.turns() => f,
                _ => lay.flights.last().copied().unwrap_or(f),
            };
            out.push(Grip {
                at: last
                    .end(s.tread)
                    .extend(z + last.z0 + last.risers as f64 * lay.riser),
                how: GripMove::Along(last.dir),
            });
            out
        }
        ElementKind::RetainingWall(w) => w.grips(model).into_iter().map(|(g, _)| g).collect(),
        ElementKind::Fence(f) => f.grips(model),
        // its lower end moves it, its upper one turns it (and makes a
        // horizontal walkway longer)
        ElementKind::Escalator(x) => {
            let z = elevation(model, x.level) + x.base_offset;
            let l = x.layout(model).length;
            vec![flat(x.at.extend(z)), flat(x.to_plan(l, 0.0).extend(z))]
        }
        // its middle moves it, the one in front of it turns it
        ElementKind::Lift(l) => {
            let z = elevation(model, l.level) + l.base_offset;
            let lay = l.layout(model);
            let front = lay.clear[1] / 2.0 + lay.wall + 0.5;
            vec![
                flat(l.at.extend(z)),
                flat(l.to_plan(DVec2::new(0.0, -front)).extend(z)),
            ]
        }
        ElementKind::Railing(r) if r.stair.is_none() => {
            let z = elevation(model, r.level);
            let mut out: Vec<Grip> = r.path.iter().map(|p| flat(*p + DVec3::Z * z)).collect();
            if let Some(p) = r.path.first() {
                out.push(up(*p + DVec3::Z * (z + r.height)));
            }
            out
        }
        ElementKind::Railing(r) => {
            let p = r.path_in(model);
            p.first()
                .map(|a| vec![up(*a + DVec3::Z * r.height)])
                .unwrap_or_default()
        }
        ElementKind::Footing(f) => footing_grips(model, f)
            .into_iter()
            .map(|(g, _)| g)
            .collect(),
        // a roof window: its middle across the plan, its edges along or
        // across the slope (the series' sizes)
        ElementKind::Soffit(s) => s.grips(model),
        ElementKind::Flashing(_) => crate::downroute::downpipe(e)
            .map(|d| crate::downroute::grips(model, d))
            .unwrap_or_default()
            .into_iter()
            .map(|at| Grip {
                at,
                how: GripMove::Space,
            })
            .collect(),
        ElementKind::RoofWindow(w) => crate::roofwindow::grips(model, w)
            .into_iter()
            .map(|(at, d)| Grip {
                at,
                how: d.map_or(GripMove::Flat, GripMove::Along),
            })
            .collect(),
        // a dormer: its front's middle, its corners, its eave
        ElementKind::Dormer(d) => crate::dormer::grips(model, d)
            .into_iter()
            .map(|(at, how)| Grip {
                at,
                how: match how {
                    None => GripMove::Flat,
                    Some(v) if v == DVec2::ZERO => GripMove::Vertical,
                    Some(v) => GripMove::Along(v),
                },
            })
            .collect(),
        // a pipe's or duct's two ends, of every trade
        ElementKind::Pipe(p) => {
            let z = DVec3::Z * elevation(model, p.level);
            vec![flat(p.start + z), flat(p.end + z)]
        }
        _ => vec![],
    }
}

/// What a footing's grip changes.
#[derive(Clone, Copy, Debug, PartialEq)]
enum FootingGrip {
    Start,
    End,
    Center,
    /// The side square to a strip, or a pad's side along its own x axis.
    Width,
    /// A pad's side along its own y axis.
    Length,
    /// The top: how far below its level it sits.
    Top,
    /// The underside: its thickness.
    Underside,
}

/// A footing's grips: a free one's ends or centre, its sides, its top and
/// its underside. One under a host has no grips to move it: it goes where
/// the host goes.
fn footing_grips(model: &Model, f: &crate::Footing) -> Vec<(Grip, FootingGrip)> {
    let hosted = f.host.is_some_and(|h| model.get(h).is_some());
    let top = f.top(model);
    let flat = |at: DVec3| Grip {
        at,
        how: GripMove::Flat,
    };
    let along = |at: DVec3, d: DVec2| Grip {
        at,
        how: GripMove::Along(d),
    };
    let up = |at: DVec3| Grip {
        at,
        how: GripMove::Vertical,
    };
    let mut out = vec![];
    let c = f.anchor(model).truncate();
    let mid = top - f.thickness / 2.0;
    match f.kind {
        crate::FootingKind::Strip => {
            let (a, b) = f.line(model);
            if !hosted {
                out.push((flat(a.extend(top)), FootingGrip::Start));
                out.push((flat(b.extend(top)), FootingGrip::End));
            }
            let n = (b - a).normalize_or_zero().perp();
            // a side's bar at the middle of the side, in sections too (A4-8)
            out.push((
                along((c + n * f.width / 2.0).extend(mid), n),
                FootingGrip::Width,
            ));
        }
        crate::FootingKind::Pile => {
            if !hosted {
                out.push((flat(c.extend(top)), FootingGrip::Center));
            }
            out.push((
                along(
                    (c + DVec2::X * f.width / 2.0).extend(mid),
                    DVec3::X.truncate(),
                ),
                FootingGrip::Width,
            ));
        }
        crate::FootingKind::Pad => {
            let (_, turn) = f.place(model);
            let x = DVec2::from_angle(turn.to_radians());
            if !hosted {
                out.push((flat(c.extend(top)), FootingGrip::Center));
            }
            out.push((
                along((c + x * f.width / 2.0).extend(mid), x),
                FootingGrip::Width,
            ));
            out.push((
                along((c + x.perp() * f.length / 2.0).extend(mid), x.perp()),
                FootingGrip::Length,
            ));
        }
    }
    // the top and underside in the middle, best dragged in a section
    out.push((up(c.extend(top)), FootingGrip::Top));
    out.push((up(c.extend(top - f.thickness)), FootingGrip::Underside));
    out
}

fn drag_footing(
    model: &Model,
    f: &mut crate::Footing,
    i: usize,
    d: DVec3,
    now: DVec3,
    step: f64,
) -> Result<(), String> {
    let round = |v: f64, s: f64| if s > 0.0 { (v / s).round() * s } else { v };
    let grips = footing_grips(model, f);
    let (g, what) = *grips.get(i).ok_or("no such handle")?;
    let fine = step / 5.0;
    match what {
        FootingGrip::Start => f.start = now.truncate(),
        FootingGrip::End => f.end = now.truncate(),
        FootingGrip::Center => {
            f.start = now.truncate();
            f.end = f.start;
        }
        FootingGrip::Width | FootingGrip::Length => {
            let GripMove::Along(dir) = g.how else {
                return Ok(());
            };
            // both sides move: the footing stays centred on its line
            let by = 2.0 * d.truncate().dot(dir);
            if what == FootingGrip::Width {
                f.width = round(f.width + by, fine).max(0.1);
            } else {
                f.length = round(f.length + by, fine).max(0.1);
            }
        }
        FootingGrip::Top => {
            // the underside stays where it is
            // the top up by dz, so the footing as much thicker
            let dz = round(d.z, fine).max(0.05 - f.thickness);
            if f.base_offset.is_none() {
                f.below -= dz;
            }
            f.thickness += dz;
        }
        FootingGrip::Underside => {
            let t = round(f.thickness - d.z, fine).max(0.05);
            // set on its level, the underside is what moves: the top stays
            if let Some(o) = &mut f.base_offset {
                *o -= t - f.thickness;
            }
            f.thickness = t;
        }
    }
    if f.kind == crate::FootingKind::Strip && f.host.is_none() && f.start.distance(f.end) < 0.05 {
        return Err("a footing needs some length".into());
    }
    Ok(())
}

/// Grip `i` of `e` dragged from `grab` to `now`; lengths round to `step`.
pub fn drag_grip(
    model: &Model,
    e: &mut Element,
    i: usize,
    grab: DVec3,
    now: DVec3,
    step: f64,
) -> Result<(), String> {
    let round = |v: f64, s: f64| if s > 0.0 { (v / s).round() * s } else { v };
    let d = now - grab;
    let grips = grips(model, e);
    let g = *grips.get(i).ok_or("no such handle")?;
    match &mut e.kind {
        ElementKind::FreeMesh(m) => crate::massform::drag_grip(m, i, d, step)?,
        ElementKind::Wall(w) => {
            let at = *crate::wallshape::points(w).get(i).ok_or("no such handle")?;
            let len = w.length().max(1e-9);
            let along = d.truncate().dot(w.direction());
            let by = DVec2::new(round(along, step) / len, round(d.z, step));
            crate::wallshape::set_point(w, i, at + by);
        }
        ElementKind::Column(c) => match i {
            0 => c.position = now.truncate(),
            1 => {
                let h = c.height_in(model);
                let new = round(h + d.z, step).max(0.1);
                match &mut c.top {
                    // tied to a level: the drag sets how far above it the top is
                    crate::WallTop::UpToLevel { offset, .. } => *offset += new - h,
                    crate::WallTop::Unconnected => c.height = Some(new),
                }
            }
            _ => {
                // the base moves, the top stays where it is
                let (z0, z1) = c.span(model);
                let dz = round(d.z, step).min(z1 - z0 - 0.1);
                c.base_offset += dz;
                if c.top.is_unconnected() && c.height.is_some() {
                    c.height = Some((z1 - z0 - dz).max(0.1));
                }
            }
        },
        ElementKind::Beam(b) => {
            let was = b.clone();
            match i {
                0 => b.start = now.truncate(),
                1 => b.end = now.truncate(),
                2 => b.depth = round(b.depth - d.z, step / 5.0).max(0.05),
                // a node of a truss's members set by hand
                _ => {
                    let along = d.truncate().dot((b.end - b.start).normalize_or_zero());
                    if let Some(t) = b.framing.as_mut().and_then(|f| f.truss.as_mut()) {
                        let at = *t.nodes().get(i - 3).ok_or("no such handle")?;
                        let by = DVec2::new(round(along, step), round(d.z, step));
                        t.move_node(i - 3, at + by);
                    }
                }
            }
            if i < 3 {
                crate::truss::hold_members(&was, b);
            }
        }
        ElementKind::Pipe(p) => {
            let to = now.truncate();
            if p.start.truncate().distance(p.end.truncate()) < 1e-6 {
                // a riser stays upright: it moves whole
                p.start = to.extend(p.start.z);
                p.end = to.extend(p.end.z);
            } else if i == 0 {
                p.start = to.extend(p.start.z);
            } else {
                p.end = to.extend(p.end.z);
            }
            p.validate()?;
        }
        ElementKind::Roof(r) if r.planes.is_some() => {
            let n = r.plane_corners().len();
            if i < n {
                r.move_plane_corner(i, now.truncate());
            } else if let Some(f) = r.planes.as_mut().and_then(|p| p.get_mut(i - n)) {
                f.c += round(d.z, step);
            }
        }
        ElementKind::Roof(r) => {
            let n = r.boundary.len();
            if i < n {
                r.boundary[i] = now.truncate();
            } else {
                // the peak sets the pitch
                let peak = g.at.z - r.base(model) - r.vertical_thickness();
                let want = (peak + d.z).max(0.05);
                if peak > 1e-6 && r.effective_shape() != RoofShape::Flat {
                    let slope = r.pitch.to_radians().tan() * want / peak;
                    r.pitch = round(slope.atan().to_degrees(), 0.5).clamp(1.0, 75.0);
                } else {
                    r.thickness = round(r.thickness + d.z, step / 5.0).max(0.02);
                }
            }
        }
        ElementKind::RetainingWall(w) => w.drag(model, i, d, now.truncate(), step)?,
        ElementKind::Fence(f) => f.drag(model, i, d, now.truncate(), step)?,
        ElementKind::Escalator(x) => match i {
            0 => x.at = now.truncate(),
            _ => {
                let to = now.truncate() - x.at;
                if to.length() > 1e-3 {
                    let by = if step > 0.0 { 15.0 } else { 0.0 };
                    let a = to.to_angle().to_degrees();
                    x.rotation = round(a, by).rem_euclid(360.0);
                    if x.is_flat() {
                        x.length = round(to.length(), step).max(3.0);
                    }
                }
            }
        },
        ElementKind::Lift(l) => match i {
            0 => l.at = now.truncate(),
            _ => {
                let to = now.truncate() - l.at;
                if to.length() > 1e-3 {
                    // by whole 15°, or as it is with no step
                    let a = to.to_angle().to_degrees() + 90.0;
                    let by = if step > 0.0 { 15.0 } else { 0.0 };
                    l.rotation = round(a, by).rem_euclid(360.0);
                }
            }
        },
        ElementKind::Stair(s) => match i {
            0 => s.start = now.truncate(),
            _ if s.drawn.is_some() => {
                let to = s.step_to_local(now.truncate());
                if let Some(d) = &mut s.drawn {
                    d.move_point(i - 1, to);
                }
                s.follow_steps();
            }
            1 => {
                let GripMove::Along(dir) = g.how else {
                    return Ok(());
                };
                let w = s.width + d.truncate().dot(dir);
                s.width = round(w, step / 5.0).max(0.5);
                crate::staircheck::keep_to_norm(model, s, crate::staircheck::Fit::Width);
            }
            _ if s.ramp.is_some() => {
                if let GripMove::Along(dir) = g.how {
                    let rise = s.rise(model);
                    s.ramp_stretch(rise, round(d.truncate().dot(dir), step));
                }
            }
            _ => {
                let rise = s.rise(model);
                let lay = s.layout(rise);
                let last = lay.flights.last().copied().ok_or("no flight")?;
                // a stair laid out by steps: every going lengthens
                let risers = if s.by_steps() {
                    lay.risers
                } else {
                    last.risers
                };
                let treads = risers.saturating_sub(1).max(1) as f64;
                let GripMove::Along(dir) = g.how else {
                    return Ok(());
                };
                let t = s.tread + d.truncate().dot(dir) / treads;
                // kept to the norm, the length dragged picks the count of
                // risers whose going from 2h + b comes nearest it
                let single = s.by_steps() || lay.flights.len() == 1;
                let run = treads * s.tread + d.truncate().dot(dir);
                s.tread = round(t, 0.005).clamp(0.15, 0.6);
                let how = if single {
                    crate::staircheck::Fit::Run(run)
                } else {
                    crate::staircheck::Fit::Going
                };
                crate::staircheck::keep_to_norm(model, s, how);
            }
        },
        ElementKind::Footing(f) => drag_footing(model, f, i, d, now, step)?,
        ElementKind::Soffit(s) => {
            let by = DVec3::new(round(d.x, step), round(d.y, step), round(d.z, step));
            s.drag(i, by);
        }
        ElementKind::Flashing(f) => {
            if let crate::flashing::FlashingItem::Downpipe(p) = &mut f.item {
                let by = DVec3::new(round(d.x, step), round(d.y, step), round(d.z, step));
                crate::downroute::drag(model, p, i, by);
            }
        }
        ElementKind::RoofWindow(w) => crate::roofwindow::drag(model, w, i, now.truncate())?,
        ElementKind::Dormer(dm) => crate::dormer::drag(model, dm, i, now.truncate(), d, step)?,
        ElementKind::Railing(r) => {
            if r.stair.is_none() && i < r.path.len() {
                let z = r.path[i].z;
                r.path[i] = now.truncate().extend(z);
            } else {
                r.height = round(r.height + d.z, step / 5.0).max(0.2);
            }
        }
        _ => return Err("this handle doesn't fit this element".into()),
    }
    Ok(())
}

/// A short description of a member's size, for the status bar.
pub fn readout(model: &Model, e: &Element) -> Option<String> {
    Some(match &e.kind {
        ElementKind::Column(c) => format!(
            "{} mm, height {:.2} m",
            c.profile.label(),
            c.height_in(model)
        ),
        ElementKind::Beam(b) => format!(
            "length {:.2} m, {:.0} × {:.0} mm",
            b.length(),
            b.width * 1000.0,
            b.depth * 1000.0
        ),
        ElementKind::Roof(r) => format!(
            "{} roof, pitch {:.1}°, {:.2} m²",
            r.effective_shape().label(),
            r.pitch,
            r.plan_area()
        ),
        ElementKind::RetainingWall(w) => {
            let (lo, hi) = w.span(model);
            format!(
                "{:.0} mm, {:.2} m high with its footing {:.2} m wide, {:.2} m long",
                w.thickness * 1000.0,
                hi - lo,
                w.footing_width(model),
                w.quantities(model).length
            )
        }
        ElementKind::Fence(f) => {
            let lay = f.layout(model);
            format!(
                "{:.2} m high, {:.2} m long, {} posts, {} gates",
                f.top(),
                lay.length,
                lay.posts.len(),
                lay.gates.len()
            )
        }
        ElementKind::Escalator(x) => {
            let l = x.layout(model);
            format!(
                "{:.0} mm, {:.0}°, rise {:.2} m, {:.2} m long",
                x.width * 1000.0,
                x.inclination,
                l.rise,
                l.length
            )
        }
        ElementKind::Lift(l) => format!(
            "{:.0} kg, car {:.0} × {:.0} mm, {} stops",
            l.load,
            l.car[0] * 1000.0,
            l.car[1] * 1000.0,
            l.stops_in(model)
                .iter()
                .filter(|s| !s.doors.is_empty())
                .count()
        ),
        ElementKind::Stair(s) => {
            let rise = s.rise(model);
            let lay = s.layout(rise);
            if let Some(slope) = s.ramp_slope() {
                return Some(format!(
                    "slope {:.2} %, length {:.2} m, width {:.2} m",
                    slope * 100.0,
                    s.ramp_quantities(rise).0,
                    s.width
                ));
            }
            format!(
                "{} risers of {:.0} mm, treads {:.0} mm, width {:.2} m",
                lay.risers,
                lay.riser * 1000.0,
                s.tread * 1000.0,
                s.width
            )
        }
        ElementKind::Railing(r) => {
            format!("length {:.2} m, height {:.2} m", r.length(model), r.height)
        }
        ElementKind::Footing(f) => match f.kind {
            crate::FootingKind::Strip => format!(
                "strip {:.2} m long, {:.0} wide, {:.0} thick",
                f.strip_length(model),
                f.width * 1000.0,
                f.thickness * 1000.0
            ),
            crate::FootingKind::Pad => format!(
                "pad {:.0} × {:.0}, {:.0} thick",
                f.width * 1000.0,
                f.length * 1000.0,
                f.thickness * 1000.0
            ),
            crate::FootingKind::Pile => {
                format!("pile Ø {:.0}, {:.2} m long", f.width * 1000.0, f.thickness)
            }
        },
        _ => return None,
    })
}

/// Is the polygon convex (either winding)?
pub fn is_convex(poly: &[DVec2]) -> bool {
    let n = poly.len();
    if n < 3 {
        return false;
    }
    let mut sign = 0.0;
    for i in 0..n {
        let (a, b, c) = (poly[i], poly[(i + 1) % n], poly[(i + 2) % n]);
        let z = (b - a).perp_dot(c - b);
        if z.abs() < 1e-12 {
            continue;
        }
        if sign == 0.0 {
            sign = z.signum();
        } else if z.signum() != sign {
            return false;
        }
    }
    sign != 0.0
}

/// A counter-clockwise polygon grown outwards by `by` (mitred corners).
/// `poly` with edge `i` (corner `i` to `i + 1`) moved out square to
/// itself by `by[i]` (negative: in); each corner where its two edges'
/// new lines cross, or slid along when they are parallel.
pub fn offset_edges(poly: &[DVec2], by: &[f64]) -> Vec<DVec2> {
    let n = poly.len();
    if n < 3 || by.iter().all(|b| b.abs() < 1e-12) {
        return poly.to_vec();
    }
    let ccw = crate::polygon::signed_area2(poly) > 0.0;
    let dir = |i: usize| (poly[(i + 1) % n] - poly[i]).normalize_or_zero();
    let out_n = |i: usize| if ccw { -dir(i).perp() } else { dir(i).perp() };
    let off = |i: usize| by.get(i).copied().unwrap_or(0.0);
    (0..n)
        .map(|i| {
            let prev = (i + n - 1) % n;
            // the two moved lines: p0 + t d0 and p1 + s d1
            let (d0, d1) = (dir(prev), dir(i));
            let p0 = poly[i] + out_n(prev) * off(prev);
            let p1 = poly[i] + out_n(i) * off(i);
            let den = d0.perp_dot(d1);
            if den.abs() < 1e-9 {
                p1
            } else {
                p0 + d0 * ((p1 - p0).perp_dot(d1) / den)
            }
        })
        .collect()
}

pub fn offset_polygon(poly: &[DVec2], by: f64) -> Vec<DVec2> {
    let n = poly.len();
    if n < 3 || by.abs() < 1e-12 {
        return poly.to_vec();
    }
    let ccw = crate::polygon::signed_area2(poly) > 0.0;
    let out_n = |i: usize| {
        let d = (poly[(i + 1) % n] - poly[i]).normalize_or_zero();
        if ccw {
            -d.perp()
        } else {
            d.perp()
        }
    };
    (0..n)
        .map(|i| {
            let prev = (i + n - 1) % n;
            let (n0, n1) = (out_n(prev), out_n(i));
            let bis = n0 + n1;
            let cos = n0.dot(bis.normalize_or_zero());
            if bis.length() < 1e-9 || cos.abs() < 0.2 {
                poly[i] + n1 * by
            } else {
                poly[i] + bis.normalize() * (by / cos)
            }
        })
        .collect()
}

/// The part of convex polygon `poly` where `n · p <= c`.
pub fn clip_half_plane(poly: &[DVec2], n: DVec2, c: f64) -> Vec<DVec2> {
    let mut out = Vec::new();
    let len = poly.len();
    let side = |p: DVec2| n.dot(p) - c;
    for i in 0..len {
        let (a, b) = (poly[i], poly[(i + 1) % len]);
        let (sa, sb) = (side(a), side(b));
        if sa <= 0.0 {
            out.push(a);
        }
        if (sa < 0.0 && sb > 0.0) || (sa > 0.0 && sb < 0.0) {
            out.push(a + (b - a) * (sa / (sa - sb)));
        }
    }
    out.dedup_by(|a, b| a.distance(*b) < 1e-9);
    if out.len() > 1 && out[0].distance(out[out.len() - 1]) < 1e-9 {
        out.pop();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Level, Transaction};

    fn two_levels() -> (Model, ElementId, ElementId) {
        let mut m = Model::new();
        let a = Element::new(
            "Ground",
            ElementKind::Level(Level {
                elevation: 0.0,
                height: 3.0,
            }),
        );
        let b = Element::new(
            "First",
            ElementKind::Level(Level {
                elevation: 2.88,
                height: 3.0,
            }),
        );
        let (ia, ib) = (a.id, b.id);
        Transaction::new("levels")
            .insert(a)
            .insert(b)
            .apply(&mut m)
            .unwrap();
        (m, ia, ib)
    }

    fn rect(w: f64, d: f64) -> Vec<DVec2> {
        vec![
            DVec2::ZERO,
            DVec2::new(w, 0.0),
            DVec2::new(w, d),
            DVec2::new(0.0, d),
        ]
    }

    #[test]
    fn offset_edges_moves_only_the_edges_asked() {
        let sq = vec![
            DVec2::new(0.0, 0.0),
            DVec2::new(4.0, 0.0),
            DVec2::new(4.0, 3.0),
            DVec2::new(0.0, 3.0),
        ];
        // the bottom edge out 0.1, the right one in 0.2
        let p = offset_edges(&sq, &[0.1, -0.2, 0.0, 0.0]);
        assert!(p[0].distance(DVec2::new(0.0, -0.1)) < 1e-9, "{p:?}");
        assert!(p[1].distance(DVec2::new(3.8, -0.1)) < 1e-9, "{p:?}");
        assert!(p[2].distance(DVec2::new(3.8, 3.0)) < 1e-9, "{p:?}");
        assert_eq!(p[3], sq[3]);
        // clockwise, out is still out
        let cw: Vec<DVec2> = sq.iter().rev().copied().collect();
        let q = offset_edges(&cw, &[0.0, 0.0, 0.0, 0.1]);
        assert!(crate::polygon::signed_area2(&q).abs() > crate::polygon::signed_area2(&cw).abs());
    }

    #[test]
    fn a_roof_layer_pushed_out_at_one_eave_reaches_further() {
        let mut r = Roof {
            layer_edges: vec![],
            level: ElementId::new(),
            boundary: vec![
                DVec2::new(0.0, 0.0),
                DVec2::new(6.0, 0.0),
                DVec2::new(6.0, 4.0),
                DVec2::new(0.0, 4.0),
            ],
            shape: RoofShape::Hip,
            pitch: 30.0,
            overhang: 0.4,
            thickness: 0.3,
            base_offset: 0.0,
            edge: 0,
            material: None,
            assembly: None,
            holes: vec![],
            slopes: vec![],
            battens: None,
            butts: vec![],
            planes: None,
        };
        crate::set_layer_edge(&mut r.layer_edges, 0, 0, 0.1);
        let ys = |faces: &[RoofFace]| {
            faces
                .iter()
                .flat_map(|f| f.outline.iter().map(|p| p.y))
                .fold(f64::INFINITY, f64::min)
        };
        assert!((ys(&r.faces()) + 0.4).abs() < 1e-9);
        assert!((ys(&r.layer_faces(0)) + 0.5).abs() < 1e-9);
        // other layers keep the roof's eaves
        assert!((ys(&r.layer_faces(1)) + 0.4).abs() < 1e-9);
    }

    #[test]
    fn risers_never_exceed_the_maximum() {
        assert_eq!(riser_count(2.88, 0.18), 16);
        assert_eq!(riser_count(3.0, 0.18), 17);
        assert_eq!(riser_count(0.18, 0.18), 1);
        let (m, ground, _) = two_levels();
        let s = Stair::new(ground, DVec2::ZERO, 0.0);
        let rise = s.rise(&m);
        assert!((rise - 2.88).abs() < 1e-9, "climbs to the next level");
        let lay = s.layout(rise);
        assert_eq!(lay.risers, 16);
        assert!((lay.riser - 0.18).abs() < 1e-9);
        // 16 risers, 15 treads
        assert!((lay.flights[0].run(s.tread) - 15.0 * 0.28).abs() < 1e-9);
    }

    #[test]
    fn an_l_stair_turns_after_its_landing() {
        let (m, ground, _) = two_levels();
        let mut s = Stair::new(ground, DVec2::ZERO, 0.0);
        s.landing = Some(Landing {
            after: 8,
            left: true,
        });
        let lay = s.layout(s.rise(&m));
        assert_eq!(lay.flights.len(), 2);
        assert_eq!(lay.flights[0].risers + lay.flights[1].risers, 16);
        let f2 = lay.flights[1];
        assert!((f2.dir - DVec2::Y).length() < 1e-9);
        assert!((f2.z0 - 8.0 * 0.18).abs() < 1e-9);
        // the second flight starts at the landing's left side
        let edge = 7.0 * 0.28;
        assert!((f2.start - DVec2::new(edge + 0.5, 0.5)).length() < 1e-9);
        let path = s.side_path(2.88, false, 0.0);
        assert!(path.len() > 4, "the outer rail rounds the landing");
        assert!((path.last().unwrap().z - 2.88).abs() < 1e-9);
    }

    #[test]
    fn a_hip_roof_on_a_rectangle_has_four_faces_and_a_ridge() {
        let (_, ground, _) = two_levels();
        let mut r = Roof::new(ground, rect(10.0, 6.0), RoofShape::Hip);
        r.overhang = 0.0;
        r.pitch = 45.0;
        let faces = r.faces();
        assert_eq!(faces.len(), 4);
        // the ridge sits half the short side up at 45°
        let ridge = r.peak() - r.vertical_thickness();
        assert!((ridge - 3.0).abs() < 1e-9);
        let area: f64 = faces
            .iter()
            .map(|f| crate::polygon::signed_area2(&f.outline) / 2.0)
            .sum();
        assert!((area - 60.0).abs() < 1e-6);
        // the ridge line runs from (3,3) to (7,3)
        assert!((r.underside_at(DVec2::new(5.0, 3.0)) - 3.0).abs() < 1e-9);
        assert!((r.underside_at(DVec2::new(1.0, 3.0)) - 1.0).abs() < 1e-9);
    }

    /// Baláž's roof (George 2026-12-07): a hip roof with a front wing; the
    /// main front slope cut in two by the wing has no seam drawn up from
    /// the wing's ridge to the main ridge.
    #[test]
    fn a_wing_leaves_no_seam_up_to_the_main_ridge() {
        let (_, ground, _) = two_levels();
        let boundary = vec![
            DVec2::new(0.0, 11.85),
            DVec2::new(0.0, 0.0),
            DVec2::new(5.775, 0.0),
            DVec2::new(5.775, -1.35),
            DVec2::new(8.175, -1.35),
            DVec2::new(8.175, 0.0),
            DVec2::new(14.675, 0.0),
            DVec2::new(14.675, 11.85),
        ];
        let mut r = Roof::new(ground, boundary, RoofShape::Hip);
        r.pitch = 25.0;
        r.overhang = 0.78;
        let faces = r.faces();
        let seams = faces
            .iter()
            .enumerate()
            .flat_map(|(i, a)| faces[i + 1..].iter().map(move |b| (a, b)))
            .filter(|(a, b)| a.same_plane(b))
            .count();
        assert!(seams > 0, "the skeleton cuts the front slope in two");
        let x = 6.975;
        for e in r.edges() {
            let upright = (e.a.x - x).abs() < 1e-3 && (e.b.x - x).abs() < 1e-3;
            assert!(
                !(upright && e.a.y.max(e.b.y) > 2.0),
                "no line from the wing up to the main ridge: {e:?}"
            );
        }
        // the folds that remain: the main ridge (one line, though the seam
        // met it), 4 hips, the wing's 2 hips, 2 valleys and its short ridge
        let folds = r.edges().iter().filter(|e| e.faces == 2).count();
        assert_eq!(folds, 10, "{:?}", r.edges());
        assert!(r
            .edges()
            .iter()
            .any(|e| (e.a.distance(e.b) - 2.825).abs() < 1e-6 && (e.za - e.zb).abs() < 1e-9));
    }

    #[test]
    fn a_gable_roof_slopes_from_the_long_sides_only() {
        let (_, ground, _) = two_levels();
        let mut r = Roof::new(ground, rect(10.0, 6.0), RoofShape::Gable);
        r.overhang = 0.5;
        r.pitch = 30.0;
        assert_eq!(r.sloped_edges(), vec![0, 2]);
        assert_eq!(r.faces().len(), 2);
        let ridge = r.underside_at(DVec2::new(5.0, 3.0));
        assert!((ridge - 3.0 * 30f64.to_radians().tan()).abs() < 1e-9);
        // the overhang dips below the wall plate
        assert!(r.underside_at(DVec2::new(5.0, -0.5)) < 0.0);
        assert!((r.plan_area() - 11.0 * 7.0).abs() < 1e-9);
    }

    #[test]
    fn a_shed_roof_rises_from_its_eave() {
        let (_, ground, _) = two_levels();
        let mut r = Roof::new(ground, rect(4.0, 3.0), RoofShape::Shed);
        r.overhang = 0.0;
        r.edge = 0;
        r.pitch = 10.0;
        assert_eq!(r.faces().len(), 1);
        let top = r.underside_at(DVec2::new(2.0, 3.0));
        assert!((top - 3.0 * 10f64.to_radians().tan()).abs() < 1e-9);
    }

    #[test]
    fn hips_on_an_l_shape_meet_in_a_valley() {
        let (_, ground, _) = two_levels();
        let l = vec![
            DVec2::ZERO,
            DVec2::new(4.0, 0.0),
            DVec2::new(4.0, 2.0),
            DVec2::new(2.0, 2.0),
            DVec2::new(2.0, 4.0),
            DVec2::new(0.0, 4.0),
        ];
        let mut r = Roof::new(ground, l, RoofShape::Hip);
        r.overhang = 0.5;
        r.pitch = 45.0;
        assert_eq!(r.effective_shape(), RoofShape::Hip);
        let faces = r.faces();
        assert_eq!(faces.len(), 6);
        let covered: f64 = faces
            .iter()
            .map(|f| crate::polygon::signed_area2(&f.outline) / 2.0)
            .sum();
        assert!((covered - r.plan_area()).abs() < 1e-6);
        // level eaves, and the top over the middle of each wing's ridge
        for f in &faces {
            for p in &f.outline {
                assert!(f.z(*p) > -0.5 - 1e-6);
            }
        }
        assert!((r.peak() - r.vertical_thickness() - 1.0).abs() < 1e-6);
        // and one wing's end stood up as a gable (štít)
        r.set_slope(4, RoofSlope::Gable);
        let faces = r.faces();
        assert_eq!(faces.len(), 5);
        // a steeper slope on the other wing's end
        r.set_slope(1, RoofSlope::Pitch(60.0));
        let faces = r.faces();
        assert_eq!(faces.len(), 5);
        let covered: f64 = faces
            .iter()
            .map(|f| crate::polygon::signed_area2(&f.outline) / 2.0)
            .sum();
        assert!((covered - r.plan_area()).abs() < 1e-6);
        r.set_slope(4, RoofSlope::Auto);
        r.set_slope(1, RoofSlope::Auto);
        assert!(r.slopes.is_empty());
    }

    /// A rectangle's hip with one end stood up as a gable: the slopes run
    /// past it to the verge.
    #[test]
    fn a_hip_roof_takes_a_gable_end_and_a_steeper_slope() {
        let (_, ground, _) = two_levels();
        let mut r = Roof::new(ground, rect(10.0, 6.0), RoofShape::Hip);
        r.overhang = 0.5;
        r.set_slope(1, RoofSlope::Gable);
        assert_eq!(r.faces().len(), 3);
        let mut r2 = Roof::new(ground, rect(10.0, 6.0), RoofShape::Hip);
        r2.set_slope(3, RoofSlope::Pitch(60.0));
        let faces = r2.faces();
        assert_eq!(faces.len(), 4);
        // all eaves at one height
        let eaves = r2.eave_outline();
        let low: Vec<f64> = eaves.iter().map(|p| r2.underside_at(*p)).collect();
        assert!(low.iter().all(|z| (z - low[0]).abs() < 1e-6), "{low:?}");
    }

    /// PREFA "Mansardové strechy": steep below a break, flatter above.
    #[test]
    fn a_mansard_breaks_each_slope_at_its_height() {
        let (_, ground, _) = two_levels();
        let mut r = Roof::new(ground, rect(10.0, 8.0), RoofShape::Gable);
        r.overhang = 0.0;
        r.pitch = 30.0;
        for i in r.sloped_edges() {
            r.set_slope(
                i,
                RoofSlope::Mansard {
                    lower: 60.0,
                    upper: 30.0,
                    at: 2.0,
                },
            );
        }
        assert_eq!(r.faces().len(), 4, "{:?}", r.faces());
        let d_b = 2.0 / 60f64.to_radians().tan();
        assert!((r.underside_at(DVec2::new(5.0, d_b)) - 2.0).abs() < 1e-6);
        assert!((r.underside_at(DVec2::new(5.0, d_b / 2.0)) - 1.0).abs() < 1e-6);
        let ridge = 2.0 + (4.0 - d_b) * 30f64.to_radians().tan();
        assert!((r.underside_at(DVec2::new(5.0, 4.0)) - ridge).abs() < 1e-6);
        // the break is a fold: lines run level along it
        assert!(r
            .edges()
            .iter()
            .any(|e| e.faces == 2 && (e.za - 2.0).abs() < 1e-6 && (e.zb - 2.0).abs() < 1e-6));
    }

    /// PREFA "Valená strecha": a barrel, a circular segment over the span.
    #[test]
    fn a_barrel_roof_follows_its_arch() {
        let (_, ground, _) = two_levels();
        let mut r = Roof::new(ground, rect(10.0, 6.0), RoofShape::Gable);
        r.overhang = 0.0;
        for i in [0, 2] {
            r.set_slope(
                i,
                RoofSlope::Arch {
                    rise: 1.5,
                    span: 6.0,
                },
            );
        }
        // the crown, and a point on the circle (r = 3,75 m) between
        assert!((r.underside_at(DVec2::new(5.0, 3.0)) - 1.5).abs() < 1e-6);
        let rad = (9.0 + 1.5 * 1.5) / 3.0;
        let on = |y: f64| (rad * rad - (3.0 - y).powi(2)).sqrt() - (rad - 1.5);
        for y in [0.4, 1.3, 2.2, 4.7] {
            let z = r.underside_at(DVec2::new(5.0, y));
            assert!(
                z <= on(y) + 1e-9 && z > on(y) - 0.01,
                "{y}: {z} vs {}",
                on(y)
            );
        }
        assert!(r.faces().len() >= 8, "{}", r.faces().len());
    }

    /// PREFA "Polvalbová strecha": an upright gable below, a hip over it.
    #[test]
    fn a_half_hip_stands_upright_then_hips() {
        let (_, ground, _) = two_levels();
        let mut r = Roof::new(ground, rect(10.0, 6.0), RoofShape::Gable);
        r.overhang = 0.0;
        r.pitch = 45.0;
        for i in [1, 3] {
            r.set_slope(
                i,
                RoofSlope::HalfHip {
                    pitch: 45.0,
                    at: 2.0,
                },
            );
        }
        assert_eq!(r.faces().len(), 4, "{:?}", r.faces());
        // at the gable's top the hip starts 2 m over the wall plate
        assert!((r.underside_at(DVec2::new(10.0, 3.0)) - 2.0).abs() < 1e-6);
        assert!((r.underside_at(DVec2::new(0.0, 3.0)) - 2.0).abs() < 1e-6);
        // the ridge, 3 m up, is shortened by the hips at both ends
        assert!((r.underside_at(DVec2::new(5.0, 3.0)) - 3.0).abs() < 1e-6);
        assert!((r.underside_at(DVec2::new(9.5, 3.0)) - 2.5).abs() < 1e-6);
    }

    #[test]
    fn columns_run_to_the_next_level_unless_given_a_height() {
        let (m, ground, first) = two_levels();
        let mut c = Column::new(
            ground,
            DVec2::new(1.0, 1.0),
            Profile::Rectangle {
                width: 0.3,
                depth: 0.3,
            },
        );
        assert!((c.height_in(&m) - 2.88).abs() < 1e-9);
        c.height = Some(2.0);
        assert_eq!(c.span(&m), (0.0, 2.0));
        // the top level has none above: its own height
        let top = Column::new(first, DVec2::ZERO, Profile::Round { diameter: 0.3 });
        assert!((top.height_in(&m) - 3.0).abs() < 1e-9);
        let b = Beam::new(ground, DVec2::ZERO, DVec2::new(5.0, 0.0));
        assert!((b.top(&m) - 2.88).abs() < 1e-9);
    }

    #[test]
    fn new_elements_round_trip_through_json() {
        let (mut m, ground, _) = two_levels();
        let s = Element::new(
            "Stair",
            ElementKind::Stair(Stair::new(ground, DVec2::ZERO, 90.0)),
        );
        let sid = s.id;
        let els = vec![
            Element::new(
                "Column",
                ElementKind::Column(Column::new(
                    ground,
                    DVec2::ZERO,
                    Profile::Round { diameter: 0.4 },
                )),
            ),
            Element::new(
                "Beam",
                ElementKind::Beam(Beam::new(ground, DVec2::ZERO, DVec2::X)),
            ),
            Element::new(
                "Roof",
                ElementKind::Roof(Roof::new(ground, rect(4.0, 4.0), RoofShape::Gable)),
            ),
            s,
        ];
        let mut tx = Transaction::new("add");
        for e in els {
            tx = tx.insert(e);
        }
        tx.apply(&mut m).unwrap();
        let rail = Railing::along_stair(&m, sid, true).unwrap();
        Transaction::new("rail")
            .insert(Element::new("Railing", ElementKind::Railing(rail)))
            .apply(&mut m)
            .unwrap();
        let back = Model::from_json(&m.to_json()).unwrap();
        assert_eq!(back.len(), m.len());
        for e in m.iter() {
            assert_eq!(back.get(e.id), Some(e));
        }
        // a stair's railing goes with it
        let tx = Transaction::new("delete").remove_cascade(&m, sid);
        assert_eq!(tx.ops.len(), 2);
    }

    #[test]
    fn older_files_without_optional_fields_still_load() {
        let json = r#"{"level":"00000000-0000-0000-0000-000000000001","start":[0.0,0.0],"direction":0.0,"width":1.0,"max_riser":0.18,"tread":0.28}"#;
        let s: Stair = serde_json::from_str(json).unwrap();
        assert_eq!(s.waist, 0.15);
        assert!(s.landing.is_none() && s.height.is_none());
    }

    #[test]
    fn columns_from_older_files_run_up_their_storey_as_before() {
        let (mut m, ground, first) = two_levels();
        let json = format!(
            r#"{{"level":"{}","position":[1.0,2.0],"profile":{{"Rectangle":{{"width":0.3,"depth":0.3}}}},"material":null}}"#,
            ground.0
        );
        let c: Column = serde_json::from_str(&json).unwrap();
        assert!(c.top.is_unconnected());
        assert_eq!(c.span(&m), (0.0, 2.88));
        // a constraint saves, and a column without one saves as before
        assert!(!serde_json::to_string(&c).unwrap().contains("top"));
        let mut tied = c.clone();
        tied.set_top_level(&m, Some(first), 0.5);
        assert_eq!(tied.span(&m), (0.0, 3.38));
        let back: Column = serde_json::from_str(&serde_json::to_string(&tied).unwrap()).unwrap();
        assert_eq!(back, tied);
        // its top level gone, it keeps the height it had when let go
        tied.set_top_level(&m, None, 0.0);
        assert_eq!(tied.height, Some(3.38));
        // the base grip lowers the base and leaves the top
        let mut e = Element::new("C", ElementKind::Column(c));
        let g = grips(&m, &e);
        assert_eq!(g.len(), 3);
        drag_grip(&m, &mut e, 2, g[2].at, g[2].at + DVec3::Z * 0.5, 0.0).unwrap();
        let ElementKind::Column(c) = &e.kind else {
            panic!()
        };
        assert_eq!(c.span(&m), (0.5, 2.88));
        Transaction::new("c").insert(e).apply(&mut m).unwrap();
    }

    #[test]
    fn posts_fall_at_corners_and_within_the_spacing() {
        let path = [
            DVec3::ZERO,
            DVec3::new(3.0, 0.0, 0.0),
            DVec3::new(3.0, 1.0, 0.0),
        ];
        let posts = posts_along(&path, 1.2);
        // 3 m in three bays, 1 m in one, plus the end
        assert_eq!(posts.len(), 5);
        assert!(posts.contains(&DVec3::new(3.0, 0.0, 0.0)));
    }
}

#[cfg(test)]
mod default_height_tests {
    use super::*;

    #[test]
    fn a_new_beam_hangs_under_the_slab_above_and_a_footing_under_the_ground_slab() {
        let m = crate::starter::starter_house();
        let level = |n: &str| {
            m.iter()
                .find(|e| e.name == n && matches!(e.kind, ElementKind::Level(_)))
                .unwrap()
                .id
        };
        let (gf, ff) = (level("Ground Floor"), level("First Floor"));
        // under the first floor slab, the depth of that slab
        let slab = m
            .iter()
            .find_map(|e| match &e.kind {
                ElementKind::Slab(s) if s.level == ff => Some(s.clone()),
                _ => None,
            })
            .unwrap();
        let c = slab.outline().iter().copied().sum::<DVec2>() / slab.outline().len() as f64;
        let off = beam_top_offset(&m, gf, c - DVec2::X, c + DVec2::X);
        assert!(
            (off - (slab.thickness - slab.top_offset)).abs() < 1e-6,
            "{off}"
        );
        // far outside the house, nothing to hang under
        let far = DVec2::splat(500.0);
        assert_eq!(beam_top_offset(&m, gf, far, far + DVec2::X), 0.0);
    }
}
