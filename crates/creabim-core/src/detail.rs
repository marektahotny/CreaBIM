//! Detail components: 2D drafting for what the model does not show, drawn
//! in one view (most often a detail view, see [`crate::element::Callout`])
//! over the drawing the model gives it. A flashing, a damp-proof membrane,
//! a quilt of insulation, blocking, brick courses, a hatched region and a
//! break line. They are annotation: they are never in 3D, in schedules or
//! exported as building elements.
//!
//! Each component is a path of points in its view's drawing coordinates
//! (metres along and up a section, or across a plan) with a width across
//! it; how each kind is drawn lives in `creabim-geom`'s `detail` module.

use crate::{ElementId, Hatch};
use glam::DVec2;
use serde::{Deserialize, Serialize};

/// What a detail component is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum DetailKind {
    /// Soft insulation (a batt or quilt): a looping line filling a band
    /// `width` wide along the path.
    #[default]
    Batt,
    /// A membrane, damp-proof course or vapour control layer: a heavy
    /// line along the path.
    Membrane,
    /// A flashing or sheet-metal trim: a solid band `width` thick along
    /// the path.
    Flashing,
    /// Blocking or a timber seen in section: each stretch of the path is a
    /// piece `width` deep, crossed corner to corner.
    Blocking,
    /// A repeating detail (brick or block courses): units `module` long
    /// and `width` deep laid along the path with `joint` between them.
    Repeat { module: f64, joint: f64 },
    /// An area filled with a hatch (concrete, hardcore, earth), the path
    /// its outline.
    Region { hatch: Hatch },
    /// A break line across the path: where a drawing stops short.
    BreakLine,
    /// A plain drafted line or polyline (PilonDesigner's Čiara): just the
    /// path, in a pen and a line type of its own. Only in the drawing.
    Line(LineLook),
    /// A drafted arc through three points: its start, its end and a
    /// point on it, in that order (PilonDesigner's Oblúk 3 bodmi).
    Arc(LineLook),
    /// A drafted smooth curve through its points (PilonDesigner's
    /// Krivka); closed when its last point is its first.
    Curve(LineLook),
    /// A drafted circle or arc about its centre (Kružnica, George
    /// 2026-12-11): its points are the centre, the start and the end, the
    /// start and the end on the circle. It runs counter-clockwise from the
    /// start to the end, clockwise when the item's `flip` is set; a whole
    /// circle when the end is the start. See [`DetailItem::circle`].
    Circle(LineLook),
    /// A drafted point (Bod, George 2026-12-11): a small cross on paper,
    /// its one point what snaps, so a dimension can be put to it.
    Point(LineLook),
    /// A 2D fill (Výplň, George 2026-12-18), as CAD draws one: the path
    /// its closed outline, hatched as one of the project's materials, on
    /// a background or see-through, with its outline in a pen and line
    /// type of its own, and its area and perimeter written in it.
    Fill(FillLook),
}

/// What is under a fill's hatch.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum FillBack {
    /// See-through: the hatch alone, over what is drawn under it.
    #[default]
    None,
    /// White paper, covering what is drawn under it.
    White,
    /// The material's own colour, covering what is under it.
    Colour,
    /// A colour of the fill's own (sRGB), covering what is under it.
    Own([u8; 3]),
}

impl FillBack {
    pub const ALL: [FillBack; 4] = [
        FillBack::None,
        FillBack::White,
        FillBack::Colour,
        FillBack::Own([200, 200, 200]),
    ];

    /// Is it the same kind of background, whatever the colour?
    pub fn same(self, other: FillBack) -> bool {
        std::mem::discriminant(&self) == std::mem::discriminant(&other)
    }

    pub fn label(self) -> &'static str {
        match self {
            FillBack::None => "See-through",
            FillBack::White => "White",
            FillBack::Colour => "Material colour",
            FillBack::Own(_) => "Own colour",
        }
    }
}

/// A text a fill writes about itself (its area or its perimeter): shown
/// or not, on an opaque patch or not, and where it was dragged.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct FillText {
    #[serde(default)]
    pub show: bool,
    /// Its text on a patch of paper, covering the hatch under it.
    #[serde(default = "yes")]
    pub back: bool,
    /// Where it was dragged, from the fill's middle (drawing units); none
    /// in its usual place.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<DVec2>,
}

impl Default for FillText {
    fn default() -> Self {
        Self {
            show: false,
            back: true,
            at: None,
        }
    }
}

fn yes() -> bool {
    true
}

/// How a fill looks: see [`DetailKind::Fill`].
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct FillLook {
    /// The project material whose hatch (and colour) it shows; none a
    /// plain solid hatch.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub material: Option<ElementId>,
    /// Its hatch shown.
    #[serde(default = "yes")]
    pub hatch: bool,
    #[serde(default)]
    pub back: FillBack,
    /// Its outline drawn, in `line`.
    #[serde(default = "yes")]
    pub outline: bool,
    #[serde(default)]
    pub line: LineLook,
    /// Its area written in it, m².
    #[serde(default)]
    pub area: FillText,
    /// Its perimeter written in it, m.
    #[serde(default)]
    pub perimeter: FillText,
}

impl Default for FillLook {
    fn default() -> Self {
        Self {
            material: None,
            hatch: true,
            back: FillBack::None,
            outline: true,
            line: LineLook::default(),
            area: FillText {
                show: true,
                ..FillText::default()
            },
            perimeter: FillText::default(),
        }
    }
}

/// The pen a drafted line is drawn with: its width on paper, as
/// PilonDesigner's four pens.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum LinePen {
    /// 0.10 mm: hatches, the lines between materials.
    VeryThin,
    /// 0.15 mm: the usual line, edges seen, dimensions.
    #[default]
    Thin,
    /// 0.20 mm: dimension ticks, fittings.
    Thick,
    /// 0.35 mm: the program's own "thick" line between a very thick and a
    /// thin one, as an excavation drawing's trenches; not in the tools'
    /// choice.
    Medium,
    /// 0.50 mm: outlines of what is cut, pipes.
    VeryThick,
}

impl LinePen {
    pub const ALL: [LinePen; 4] = [
        LinePen::VeryThin,
        LinePen::Thin,
        LinePen::Thick,
        LinePen::VeryThick,
    ];

    /// Its width on paper, mm.
    pub fn mm(self) -> f64 {
        match self {
            LinePen::VeryThin => 0.10,
            LinePen::Thin => 0.15,
            LinePen::Thick => 0.20,
            LinePen::Medium => 0.35,
            LinePen::VeryThick => 0.50,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            LinePen::VeryThin => "Very thin",
            LinePen::Thin => "Thin",
            LinePen::Thick => "Thick",
            LinePen::Medium => "Medium",
            LinePen::VeryThick => "Very thick",
        }
    }
}

/// How a drafted line is broken up (STN 01 3130 line types).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum LineType {
    #[default]
    Solid,
    /// Hidden edges: below the cut, behind construction.
    Dashed,
    /// Axes, centre lines.
    DashDot,
    /// Above the cut plane (lintels), outlines of what was.
    DashDotDot,
}

impl LineType {
    pub const ALL: [LineType; 4] = [
        LineType::Solid,
        LineType::Dashed,
        LineType::DashDot,
        LineType::DashDotDot,
    ];

    pub fn label(self) -> &'static str {
        match self {
            LineType::Solid => "Solid",
            LineType::Dashed => "Dashed",
            LineType::DashDot => "Dash-dot",
            LineType::DashDotDot => "Dash-double-dot",
        }
    }

    /// Its dashes and gaps on paper, mm (a dash of 0 is a dot), as
    /// PilonDesigner draws them; none when solid.
    pub fn dashes(self) -> Option<&'static [f64]> {
        match self {
            LineType::Solid => None,
            LineType::Dashed => Some(&[3.0, 1.5]),
            LineType::DashDot => Some(&[8.0, 1.5, 0.0, 1.5]),
            LineType::DashDotDot => Some(&[8.0, 1.5, 0.0, 1.5, 0.0, 1.5]),
        }
    }
}

/// A drafted line's pen and line type.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct LineLook {
    #[serde(default)]
    pub pen: LinePen,
    #[serde(default)]
    pub kind: LineType,
}

impl DetailKind {
    /// The kinds the detail tool offers, with a repeat laid as brick.
    pub const ALL: [DetailKind; 7] = [
        DetailKind::Batt,
        DetailKind::Membrane,
        DetailKind::Flashing,
        DetailKind::Blocking,
        DetailKind::Repeat {
            module: 0.215,
            joint: 0.01,
        },
        DetailKind::Region {
            hatch: Hatch::Concrete,
        },
        DetailKind::BreakLine,
    ];

    pub fn label(self) -> &'static str {
        match self {
            DetailKind::Batt => "Insulation batt",
            DetailKind::Membrane => "Membrane",
            DetailKind::Flashing => "Flashing",
            DetailKind::Blocking => "Blocking",
            DetailKind::Repeat { .. } => "Repeating detail",
            DetailKind::Region { .. } => "Filled region",
            DetailKind::BreakLine => "Break line",
            DetailKind::Line(_) => "Line",
            DetailKind::Arc(_) => "Arc",
            DetailKind::Curve(_) => "Curve",
            DetailKind::Circle(_) => "Circle by centre",
            DetailKind::Point(_) => "Point",
            DetailKind::Fill(_) => "Fill",
        }
    }

    /// Is it the same kind, whatever its settings?
    pub fn same(self, other: DetailKind) -> bool {
        std::mem::discriminant(&self) == std::mem::discriminant(&other)
    }

    /// The width it is drawn when first placed, in metres.
    pub fn default_width(self) -> f64 {
        match self {
            DetailKind::Batt => 0.1,
            DetailKind::Membrane => 0.0,
            DetailKind::Flashing => 0.003,
            DetailKind::Blocking => 0.05,
            DetailKind::Repeat { .. } => 0.065,
            DetailKind::Region { .. } | DetailKind::Fill(_) => 0.0,
            DetailKind::BreakLine => 0.0,
            DetailKind::Line(_)
            | DetailKind::Arc(_)
            | DetailKind::Curve(_)
            | DetailKind::Circle(_)
            | DetailKind::Point(_) => 0.0,
        }
    }

    /// A drafted line's pen and line type, for the kinds that are one.
    pub fn line_look(&mut self) -> Option<&mut LineLook> {
        match self {
            DetailKind::Line(l)
            | DetailKind::Arc(l)
            | DetailKind::Curve(l)
            | DetailKind::Circle(l)
            | DetailKind::Point(l) => Some(l),
            _ => None,
        }
    }

    /// Is it a drafted line, arc, curve or circle?
    pub fn is_drafted(self) -> bool {
        matches!(
            self,
            DetailKind::Line(_)
                | DetailKind::Arc(_)
                | DetailKind::Curve(_)
                | DetailKind::Circle(_)
                | DetailKind::Point(_)
        )
    }

    /// The fewest points it is made of.
    pub fn min_points(self) -> usize {
        match self {
            DetailKind::Region { .. }
            | DetailKind::Fill(_)
            | DetailKind::Arc(_)
            | DetailKind::Circle(_) => 3,
            DetailKind::Point(_) => 1,
            _ => 2,
        }
    }

    /// Is the path closed into an outline?
    pub fn is_area(self) -> bool {
        matches!(self, DetailKind::Region { .. } | DetailKind::Fill(_))
    }

    /// A fill's look, for a fill.
    pub fn fill_look(&mut self) -> Option<&mut FillLook> {
        match self {
            DetailKind::Fill(f) => Some(f),
            _ => None,
        }
    }
}

/// One detail component in a view.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DetailItem {
    /// The view it is drawn in.
    pub view: ElementId,
    pub kind: DetailKind,
    /// Its path, in the view's drawing coordinates.
    pub points: Vec<DVec2>,
    /// Across the path, metres: a batt's thickness, a course's depth. The
    /// path runs along the middle of it.
    #[serde(default)]
    pub width: f64,
    /// A membrane lies to the right of the way it was drawn, not the left:
    /// the side of the line it was clicked on.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub flip: bool,
    /// It stands for a model element's own lines in its view
    /// ([`Redrawn`]); none for ordinary drafting.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub of: Option<Redrawn>,
}

/// What a drafted piece redraws (George 2026-12-21: in one view an
/// element's lines replaced by a drawing of one's own, the model as it
/// is). While its view draws any piece of an element, the element's own
/// lines and fills are left out of that view; with the last piece gone
/// they are back.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Redrawn {
    pub element: ElementId,
    /// The element's own lines in the view as they were when it was
    /// redrawn, to tell when the model has moved on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub was: Option<LinesGist>,
    /// Its turn among the element's own lines and fills, which it is drawn
    /// in place of: what covers what stays as it was. Drawn after them all
    /// when they are fewer.
    #[serde(default = "last")]
    pub turn: u32,
}

fn last() -> u32 {
    u32::MAX
}

/// An element's lines in a drawing, in a few numbers: enough to see that
/// they changed, whatever pieces they are drawn in.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct LinesGist {
    pub lo: DVec2,
    pub hi: DVec2,
    /// Their length together, and the middle of it.
    pub length: f64,
    pub middle: DVec2,
}

impl LinesGist {
    /// The gist of `segments`; none without any.
    pub fn of(segments: &[[DVec2; 2]]) -> Option<Self> {
        let (mut lo, mut hi) = (DVec2::INFINITY, DVec2::NEG_INFINITY);
        let (mut length, mut middle) = (0.0, DVec2::ZERO);
        for [a, b] in segments {
            lo = lo.min(*a).min(*b);
            hi = hi.max(*a).max(*b);
            let l = a.distance(*b);
            length += l;
            middle += (*a + *b) / 2.0 * l;
        }
        (length > 1e-9).then(|| Self {
            lo,
            hi,
            length,
            middle: middle / length,
        })
    }

    /// The same lines, to a couple of millimetres?
    pub fn same(&self, o: &Self) -> bool {
        const TOL: f64 = 0.002;
        self.lo.distance(o.lo) < TOL
            && self.hi.distance(o.hi) < TOL
            && self.middle.distance(o.middle) < TOL
            && (self.length - o.length).abs() < TOL + 0.001 * self.length
    }
}

/// The pieces that redraw elements in view `view`: each with what it
/// redraws.
pub fn redrawn_in(
    model: &crate::Model,
    view: ElementId,
) -> std::collections::BTreeMap<ElementId, Vec<ElementId>> {
    let mut out: std::collections::BTreeMap<ElementId, Vec<ElementId>> = Default::default();
    for e in model.iter() {
        if let crate::ElementKind::Detail(DetailItem {
            view: v,
            of: Some(r),
            ..
        }) = &e.kind
        {
            if *v == view {
                out.entry(r.element).or_default().push(e.id);
            }
        }
    }
    out
}

/// The views `element` is redrawn in, each with the pieces it is drawn by.
pub fn redrawn_views(
    model: &crate::Model,
    element: ElementId,
) -> std::collections::BTreeMap<ElementId, Vec<ElementId>> {
    let mut out: std::collections::BTreeMap<ElementId, Vec<ElementId>> = Default::default();
    for e in model.iter() {
        if let crate::ElementKind::Detail(DetailItem {
            view, of: Some(r), ..
        }) = &e.kind
        {
            if r.element == element {
                out.entry(*view).or_default().push(e.id);
            }
        }
    }
    out
}

/// How a membrane is drawn beside the line it follows (style pack,
/// Annotation): always a heavy line 2 mm off it on paper, so it never lies
/// on that line, with a partner further out.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum MembraneLook {
    /// A thin dashed partner.
    #[default]
    Dashed,
    /// A second, lighter solid line.
    Double,
    /// A zig-zag between the two.
    ZigZag,
}

impl MembraneLook {
    pub const ALL: [MembraneLook; 3] = [
        MembraneLook::Dashed,
        MembraneLook::Double,
        MembraneLook::ZigZag,
    ];

    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    pub fn label(self) -> &'static str {
        match self {
            MembraneLook::Dashed => "Heavy line, dashed partner",
            MembraneLook::Double => "Double line",
            MembraneLook::ZigZag => "Zig-zag",
        }
    }
}

impl DetailItem {
    pub fn new(view: ElementId, kind: DetailKind, points: Vec<DVec2>) -> Self {
        Self {
            view,
            kind,
            points,
            width: kind.default_width(),
            flip: false,
            of: None,
        }
    }

    /// The side a membrane is drawn on: +1 left of the way it was drawn,
    /// -1 right.
    pub fn side(&self) -> f64 {
        if self.flip {
            -1.0
        } else {
            1.0
        }
    }

    pub fn validate(&self) -> Result<(), String> {
        let need = self.kind.min_points();
        if self.points.len() < need {
            return Err(format!(
                "a {} needs at least {need} points",
                self.kind.label().to_lowercase()
            ));
        }
        if !self.points.iter().all(|p| p.is_finite()) || !self.width.is_finite() {
            return Err("detail points must be finite".into());
        }
        if self.width < 0.0 {
            return Err("a detail's width can't be negative".into());
        }
        if let DetailKind::Repeat { module, joint } = self.kind {
            if !(module > 1e-3 && joint >= 0.0) {
                return Err("a repeating detail needs a unit length".into());
            }
        }
        Ok(())
    }

    /// The area a closed outline (a region's, a fill's) takes in, m²
    /// in a plan or a section.
    pub fn area(&self) -> f64 {
        (crate::polygon::signed_area2(&self.points) / 2.0).abs()
    }

    /// A closed outline's length all round, back to its first point.
    pub fn perimeter(&self) -> f64 {
        let n = self.points.len();
        if n < 2 {
            return 0.0;
        }
        (0..n)
            .map(|i| self.points[i].distance(self.points[(i + 1) % n]))
            .sum()
    }

    /// Where a fill's texts sit when not dragged: the middle of its
    /// outline (its centroid), or inside it where that falls outside (an
    /// L or a U), the middle of its largest piece.
    pub fn middle(&self) -> DVec2 {
        let p = &self.points;
        if p.is_empty() {
            return DVec2::ZERO;
        }
        let a2 = crate::polygon::signed_area2(p);
        let n = p.len();
        let c = if a2.abs() > 1e-12 {
            let mut c = DVec2::ZERO;
            for i in 0..n {
                let (a, b) = (p[i], p[(i + 1) % n]);
                c += (a + b) * a.perp_dot(b);
            }
            c / (3.0 * a2)
        } else {
            p.iter().copied().sum::<DVec2>() / n as f64
        };
        if n < 3 || crate::polygon::contains(p, c) {
            return c;
        }
        crate::polygon::fill_triangles(p)
            .into_iter()
            .max_by(|x, y| tri_area(x).total_cmp(&tri_area(y)))
            .map_or(c, |t| (t[0] + t[1] + t[2]) / 3.0)
    }

    /// The path's length; a circle's or arc's round it.
    pub fn length(&self) -> f64 {
        if let Some((_, r, _, sweep)) = self.circle() {
            return r * sweep.abs();
        }
        self.points.windows(2).map(|w| w[0].distance(w[1])).sum()
    }

    /// A circle's centre, radius, the angle it starts at (radians, from
    /// the drawing's x axis) and how far it turns from there: positive
    /// counter-clockwise, negative clockwise, a whole turn for a whole
    /// circle. None for other kinds, or with no radius.
    pub fn circle(&self) -> Option<(DVec2, f64, f64, f64)> {
        let DetailKind::Circle(_) = self.kind else {
            return None;
        };
        let [c, s, e, ..] = self.points[..] else {
            return None;
        };
        let r = c.distance(s);
        if r < 1e-9 {
            return None;
        }
        let tau = std::f64::consts::TAU;
        let a0 = (s - c).to_angle();
        if self.is_whole_circle() {
            return Some((c, r, a0, tau));
        }
        let a1 = (e - c).to_angle();
        let sweep = if self.flip {
            -(a0 - a1).rem_euclid(tau)
        } else {
            (a1 - a0).rem_euclid(tau)
        };
        Some((c, r, a0, sweep))
    }

    /// Is it a whole circle: a circle whose end is its start?
    pub fn is_whole_circle(&self) -> bool {
        match (self.kind, &self.points[..]) {
            (DetailKind::Circle(_), [c, s, e, ..]) => {
                e.distance(*s) <= 1e-9 * c.distance(*s).max(1.0)
            }
            _ => false,
        }
    }

    /// A circle's radius set to `r`: its start and end move out or in
    /// along their radii, the centre stays.
    pub fn set_radius(&mut self, r: f64) {
        if let (DetailKind::Circle(_), [c, rest @ ..]) = (self.kind, &mut self.points[..]) {
            for p in rest.iter_mut().take(2) {
                let d = (*p - *c).normalize_or(DVec2::X);
                *p = *c + d * r;
            }
        }
    }

    /// Point `i` of a circle moved to `p` as its grip is dragged: the
    /// centre takes the whole circle with it; the start or the end turns
    /// to `p` and the radius becomes its distance from the centre (a whole
    /// circle keeps its end on its start).
    pub fn move_circle_point(&mut self, i: usize, p: DVec2) {
        let DetailKind::Circle(_) = self.kind else {
            return;
        };
        let whole = self.is_whole_circle();
        let [c, s, e, ..] = &mut self.points[..] else {
            return;
        };
        match i {
            0 => {
                let d = p - *c;
                *c += d;
                *s += d;
                *e += d;
            }
            1 | 2 => {
                let r = c.distance(p);
                if r < 1e-6 {
                    return;
                }
                let moved = p;
                let other = if i == 1 { *e } else { *s };
                let other = *c + (other - *c).normalize_or(DVec2::X) * r;
                // the start brought onto the end, or the end onto the
                // start: a whole circle
                let whole = whole || moved.distance(other) < 1e-3;
                let (ns, ne) = match (whole, i) {
                    (true, _) => (moved, moved),
                    (false, 1) => (moved, other),
                    _ => (other, moved),
                };
                *s = ns;
                *e = ne;
            }
            _ => {}
        }
    }
}

fn tri_area(t: &[DVec2; 3]) -> f64 {
    (t[1] - t[0]).perp_dot(t[2] - t[0]).abs()
}

/// How a view's drawing coordinates stand in the model: a plan lies level
/// at its level's height, a section (or a detail called out of one)
/// stands on its line, x along it and y up.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DrawingFrame {
    Plan { z: f64 },
    Section { start: DVec2, end: DVec2 },
}

impl DrawingFrame {
    /// The frame of view `view`, if it is a plan or a section.
    pub fn of(model: &crate::Model, view: ElementId) -> Option<DrawingFrame> {
        let crate::ElementKind::View(v) = &model.get(view)?.kind else {
            return None;
        };
        match v.kind {
            crate::ViewKind::Plan { level, .. } => Some(DrawingFrame::Plan {
                z: model.level(level).map_or(0.0, |l| l.elevation),
            }),
            crate::ViewKind::Section { start, end, .. } => {
                Some(DrawingFrame::Section { start, end })
            }
            _ => None,
        }
    }

    /// A drawing point in the model.
    pub fn to_model(self, p: DVec2) -> glam::DVec3 {
        match self {
            DrawingFrame::Plan { z } => p.extend(z),
            DrawingFrame::Section { start, end } => {
                (start + (end - start).normalize_or_zero() * p.x).extend(p.y)
            }
        }
    }

    /// A model point on the drawing (dropped square onto its plane).
    pub fn to_drawing(self, p: glam::DVec3) -> DVec2 {
        match self {
            DrawingFrame::Plan { .. } => p.truncate(),
            DrawingFrame::Section { start, end } => DVec2::new(
                (p.truncate() - start).dot((end - start).normalize_or_zero()),
                p.z,
            ),
        }
    }

    /// Square to the drawing: up out of a plan, the way a section looks.
    pub fn normal(self) -> glam::DVec3 {
        match self {
            DrawingFrame::Plan { .. } => glam::DVec3::Z,
            DrawingFrame::Section { start, end } => {
                (end - start).normalize_or_zero().perp().extend(0.0)
            }
        }
    }
}

impl DetailItem {
    /// Its points in the model, in its view's frame.
    pub fn model_points(&self, frame: DrawingFrame) -> Vec<glam::DVec3> {
        self.points.iter().map(|p| frame.to_model(*p)).collect()
    }

    /// The direction across its first stretch (left of the way it was
    /// drawn), on the drawing; the side its width grip stands.
    pub fn across(&self) -> DVec2 {
        match self.points.as_slice() {
            [a, b, ..] => (*b - *a).normalize_or_zero().perp(),
            _ => DVec2::Y,
        }
    }

    /// A repeating detail's unit and joint, from one unit's start to the
    /// next: where its spacing grip sits along the path.
    pub fn spacing(&self) -> Option<f64> {
        match self.kind {
            DetailKind::Repeat { module, joint } => Some(module + joint),
            _ => None,
        }
    }

    /// The point `d` along the path.
    pub fn at_length(&self, d: f64) -> DVec2 {
        let mut left = d;
        for w in self.points.windows(2) {
            let l = w[0].distance(w[1]);
            if left <= l || l <= 0.0 {
                return w[0] + (w[1] - w[0]).normalize_or_zero() * left.max(0.0);
            }
            left -= l;
        }
        self.points.last().copied().unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A fill (Výplň) reads its area, perimeter and middle off its corners,
    /// and an L keeps its middle inside it.
    #[test]
    fn a_fill_measures_itself() {
        let v = ElementId::new();
        let p = |x, y| DVec2::new(x, y);
        let fill = DetailKind::Fill(FillLook::default());
        let d = DetailItem::new(
            v,
            fill,
            vec![p(0.0, 0.0), p(4.0, 0.0), p(4.0, 2.5), p(0.0, 2.5)],
        );
        assert!(d.validate().is_ok());
        assert!((d.area() - 10.0).abs() < 1e-9);
        assert!((d.perimeter() - 13.0).abs() < 1e-9);
        assert!(d.middle().distance(p(2.0, 1.25)) < 1e-9);
        // drawn the other way round: the same
        let mut back = d.clone();
        back.points.reverse();
        assert!((back.area() - 10.0).abs() < 1e-9);
        // an L
        let l = DetailItem::new(
            v,
            fill,
            vec![
                p(0.0, 0.0),
                p(4.0, 0.0),
                p(4.0, 1.0),
                p(1.0, 1.0),
                p(1.0, 4.0),
                p(0.0, 4.0),
            ],
        );
        assert!((l.area() - 7.0).abs() < 1e-9);
        // its centroid (1,36; 1,36) falls outside it: the texts go inside
        assert!(crate::polygon::contains(&l.points, l.middle()));
        assert!(DetailItem::new(v, fill, vec![p(0.0, 0.0), p(1.0, 0.0)])
            .validate()
            .is_err());
        // saved, the look reads back as it was
        let json = serde_json::to_string(&d).unwrap();
        let again: DetailItem = serde_json::from_str(&json).unwrap();
        assert_eq!(again.kind, d.kind);
    }

    #[test]
    fn details_check_their_paths() {
        let v = ElementId::new();
        let p = |x, y| DVec2::new(x, y);
        assert!(DetailItem::new(v, DetailKind::Batt, vec![p(0.0, 0.0)])
            .validate()
            .is_err());
        assert!(
            DetailItem::new(v, DetailKind::Batt, vec![p(0.0, 0.0), p(1.0, 0.0)])
                .validate()
                .is_ok()
        );
        let region = DetailKind::Region {
            hatch: Hatch::Concrete,
        };
        assert!(DetailItem::new(v, region, vec![p(0.0, 0.0), p(1.0, 0.0)])
            .validate()
            .is_err());
        // a saved detail without a width still reads
        let json = format!(
            r#"{{"view":{},"kind":"Membrane","points":[[0.0,0.0],[1.0,0.0]]}}"#,
            serde_json::to_string(&v).unwrap()
        );
        let d: DetailItem = serde_json::from_str(&json).unwrap();
        assert_eq!(d.width, 0.0);
    }
}
