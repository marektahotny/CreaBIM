//! Object snaps shared by every pane: ends, midpoints, intersections, points
//! on edges, perpendicular feet, centres and quadrants, grid lines, guide
//! lines, the axes through the point a line started from, and alignment
//! with the other points of the shape being drawn, and temporary guide
//! lines from the points and edges the pointer rests on (see
//! [`Reference`] and [`temp_guides`]). Geometry is
//! held as segments in some 3D space (the model for the 3D view, drawing
//! coordinates with z = 0 for plans and sections) and compared on screen
//! through a projection, so the same pixel tolerance applies however far the
//! view is zoomed. Each snap remembers the element it came from, so a
//! dimension can stay attached to it.
//!
//! [`SnapSettings`] turns each kind on or off; every query takes one.

use creabim_core::ElementId;
use creabim_geom::{PlanItem, SceneItem};
use eframe::egui::{self, Color32, Painter, Pos2, Stroke};
use glam::{DVec2, DVec3};
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SnapKind {
    Endpoint,
    Midpoint,
    /// The centre of an arc or circle, or of a flat face in 3D.
    Center,
    /// A quarter point of an arc or circle.
    Quadrant,
    Intersection,
    Perpendicular,
    OnEdge,
    /// On a face in 3D, where a grip sliding along a line meets it.
    OnFace,
    Guide,
    /// On a grid line, or a level line in a section.
    OnGridLine,
    /// Along the X or Y axis through the start point.
    AxisX,
    AxisY,
    /// In line, across or along, with another point of the shape being
    /// drawn (its first corner, an earlier one, or a point the pointer
    /// rested on): see [`Alignment`].
    Aligned,
    /// Where two alignments cross, or an alignment crosses an edge.
    AlignedCross,
    /// On a temporary guide line from a point or edge the pointer rested on.
    OnTempGuide,
    /// Where a temporary guide crosses another guide, an edge or an
    /// alignment.
    GuideCross,
    /// On a face of a wall (or any line) of the level traced underneath.
    UnderlayFace,
    /// On the centreline of a wall of the level traced underneath.
    UnderlayCentre,
    /// No object snap: the point under the pointer, rounded to the
    /// increment when that is on.
    Grid,
    /// An even division of an edge: its thirds, quarters… (MU34 B1).
    Division,
    /// Held to the drawing angle: on the line from the start point at the
    /// nearest multiple of the status bar's angle step (see
    /// [`current_angle`]).
    AtAngle,
    /// Where that held line crosses an edge.
    AngleCross,
}

static DIVISIONS: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

/// The drafted points (Bod) drawn in `view`, and where each is.
pub fn detail_points(model: &creabim_core::Model, view: ElementId) -> Vec<(ElementId, DVec2)> {
    model
        .iter()
        .filter_map(|e| match &e.kind {
            creabim_core::ElementKind::Detail(d)
                if d.view == view && matches!(d.kind, creabim_core::DetailKind::Point(_)) =>
            {
                Some((e.id, *d.points.first()?))
            }
            _ => None,
        })
        .collect()
}

/// The parts every edge snaps at, as ArchiCAD's special snaps: 0 off, else
/// 3, 4, 5… (halves are the midpoint snap's).
pub fn divisions() -> u8 {
    DIVISIONS.load(std::sync::atomic::Ordering::Relaxed)
}

pub fn set_divisions(n: u8) {
    DIVISIONS.store(n, std::sync::atomic::Ordering::Relaxed);
}

static CLASSIC: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The classic guide display (every temporary guide drawn faintly across
/// the pane, angled guides through every reference, up to eight
/// references) instead of the calm one, after Revit: only the guide a
/// snap follows is drawn, from where it runs to the pointer, angled guides
/// run only from the start point, and the last three references are kept.
/// The snaps themselves are the same in both (the owner, 2026-12-02: too
/// many helper lines with every snap on; on trial, classic kept to go back).
pub fn classic() -> bool {
    CLASSIC.load(std::sync::atomic::Ordering::Relaxed)
}

pub fn set_classic(on: bool) {
    CLASSIC.store(on, std::sync::atomic::Ordering::Relaxed);
}

/// Most references kept at once: older ones drop as new ones are picked.
pub fn max_references() -> usize {
    if classic() {
        MAX_REFERENCES
    } else {
        CALM_REFERENCES
    }
}

/// [`max_references`] in the calm display.
pub const CALM_REFERENCES: usize = 3;

impl SnapKind {
    pub fn label(self) -> &'static str {
        match self {
            SnapKind::Endpoint => "Endpoint",
            SnapKind::Midpoint => "Midpoint",
            SnapKind::Center => "Centre",
            SnapKind::Quadrant => "Quadrant",
            SnapKind::Intersection => "Intersection",
            SnapKind::Perpendicular => "Perpendicular",
            SnapKind::OnEdge => "On edge",
            SnapKind::OnFace => "On face",
            SnapKind::Guide => "On guide",
            SnapKind::OnGridLine => "On grid/level",
            SnapKind::AxisX => "On X axis",
            SnapKind::AxisY => "On Y axis",
            SnapKind::Aligned => "Aligned",
            SnapKind::AlignedCross => "Aligned both ways",
            SnapKind::OnTempGuide => "On guide line",
            SnapKind::GuideCross => "Guide intersection",
            SnapKind::UnderlayFace => "Underlay face",
            SnapKind::UnderlayCentre => "Underlay centreline",
            SnapKind::Grid => "",
            SnapKind::Division => "Division",
            SnapKind::AtAngle => "At angle",
            SnapKind::AngleCross => "At angle on edge",
        }
    }

    /// Ends, middles, centres and crossings: what a dimension or a handle
    /// constrained to a line can sensibly land on.
    pub fn is_point(self) -> bool {
        matches!(
            self,
            SnapKind::Endpoint
                | SnapKind::Midpoint
                | SnapKind::Division
                | SnapKind::Center
                | SnapKind::Quadrant
                | SnapKind::Intersection
        )
    }
}

/// Which snaps are on, with a master switch over them all (F3). Holding Alt
/// suspends them while picking; see [`SnapSettings::live`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SnapSettings {
    pub on: bool,
    pub endpoint: bool,
    pub midpoint: bool,
    pub intersection: bool,
    pub perpendicular: bool,
    /// The nearest point on an edge.
    pub nearest: bool,
    /// Centres of arcs, circles and (in 3D) flat faces.
    pub center: bool,
    pub quadrant: bool,
    /// Grid lines (and level lines in sections), and where they cross.
    pub grid_lines: bool,
    pub guides: bool,
    /// Square to the X and Y axes through where a line started.
    pub axis: bool,
    /// In line with the other points of the shape being drawn, and where
    /// two such alignments cross.
    pub tracking: bool,
    /// Temporary guide lines from points and edges the pointer rests on,
    /// and where they cross.
    pub references: bool,
    /// Grid snap (Alt+S): points land on a grid of `step_um` in space, and
    /// lengths along guide and axis lines round to it. Off by default, and
    /// off whenever the app starts: drags and points are free unless you
    /// ask (the owner's snapping review, after ArchiCAD).
    pub increment: bool,
    /// Distance marks while dragging: faint marks every `step_um` from
    /// where a grip or an element was grabbed, which catch the drag only
    /// when the pointer is near one. Off by default.
    pub marks: bool,
    /// The grid snap's spacing, and the distance marks', in micrometres
    /// (whole millimetres and eighth inches both fit): 50 mm unless set.
    pub step_um: u32,
}

/// The steps the Snap menu offers, in micrometres: metric, then imperial.
pub const STEPS_METRIC: [u32; 3] = [10_000, 50_000, 100_000];
pub const STEPS_IMPERIAL: [u32; 4] = [3_175, 12_700, 25_400, 152_400];

thread_local! {
    static STEP: std::cell::Cell<f64> = const { std::cell::Cell::new(0.0) };
}

/// The step grip drags and free points round to this frame, metres (0
/// when it is off or Alt is held). The app sets it once a frame.
pub fn current_step() -> f64 {
    STEP.with(|s| s.get())
}

/// Use this step from now on (see [`current_step`]).
pub fn set_current_step(step: f64) {
    STEP.with(|s| s.set(step));
}

thread_local! {
    static MARKS: std::cell::Cell<f64> = const { std::cell::Cell::new(0.0) };
}

/// How far apart distance marks are this frame, metres, 0 when off. The
/// app sets it once a frame (see [`SnapSettings::marks_len`]).
pub fn current_marks() -> f64 {
    MARKS.with(|s| s.get())
}

/// Use these distance marks from now on (see [`current_marks`]).
pub fn set_current_marks(every: f64) {
    MARKS.with(|s| s.set(every));
}

thread_local! {
    static ANGLE: std::cell::Cell<f64> = const { std::cell::Cell::new(0.0) };
}

/// The angle steps the status bar's drawing angle offers, degrees: the
/// angles drainage branches are laid at (George 2026-12-04).
pub const ANGLE_STEPS: [f64; 4] = [15.0, 30.0, 45.0, 90.0];

/// The drawing angle this frame, degrees, 0 when it is off or Alt is
/// held: a line being drawn, and a grip's point dragged from its
/// neighbour, go only at multiples of it from where they start (the
/// status bar's "Drawing angle"). The app sets it once a frame.
pub fn current_angle() -> f64 {
    ANGLE.with(|s| s.get())
}

/// Use this drawing angle from now on (see [`current_angle`]).
pub fn set_current_angle(step: f64) {
    ANGLE.with(|s| s.set(step));
}

/// Run `f` with the drawing angle off: what is not a line from a point
/// (a whole element dragged) goes anywhere.
pub fn angle_free<T>(f: impl FnOnce() -> T) -> T {
    let was = current_angle();
    set_current_angle(0.0);
    let out = f();
    set_current_angle(was);
    out
}

/// The drawing angle as the status bar says it: "15°", or "Off".
pub fn angle_label(step: f64) -> String {
    if step > 0.0 {
        format!("{}°", step.round() as i64)
    } else {
        "Off".into()
    }
}

/// The direction from `from` towards `to` turned to the nearest multiple
/// of `step` degrees, with that angle (0 up to 360); none when the two
/// are one point or the step is off.
pub fn angle_dir(from: DVec2, to: DVec2, step: f64) -> Option<(DVec2, f64)> {
    let v = to - from;
    if step <= 0.0 || v.length() < 1e-9 {
        return None;
    }
    let a = v.y.atan2(v.x).to_degrees();
    let held = ((a / step).round() * step).rem_euclid(360.0);
    Some((DVec2::from_angle(held.to_radians()), held))
}

impl Default for SnapSettings {
    fn default() -> Self {
        Self::ALL
    }
}

impl SnapSettings {
    /// Every snap on.
    pub const ALL: Self = Self {
        on: true,
        endpoint: true,
        midpoint: true,
        intersection: true,
        perpendicular: true,
        nearest: true,
        center: true,
        quadrant: true,
        grid_lines: true,
        guides: true,
        axis: true,
        tracking: true,
        references: true,
        increment: false,
        marks: false,
        step_um: 50_000,
    };

    /// These settings as they apply this frame: holding Alt turns them all
    /// off for the moment.
    pub fn live(self, alt: bool) -> Self {
        Self {
            on: self.on && !alt,
            ..self
        }
    }

    /// Only the point snaps of these (ends, middles, crossings, centres),
    /// for where a drag grabs an element.
    pub fn points_only(self) -> Self {
        Self {
            perpendicular: false,
            nearest: false,
            grid_lines: false,
            guides: false,
            axis: false,
            tracking: false,
            references: false,
            increment: false,
            marks: false,
            ..self
        }
    }

    /// Is this kind of snap wanted?
    pub fn allows(&self, kind: SnapKind) -> bool {
        self.on
            && match kind {
                SnapKind::Endpoint => self.endpoint,
                SnapKind::Midpoint => self.midpoint,
                SnapKind::Division => divisions() > 2,
                SnapKind::Center => self.center,
                SnapKind::Quadrant => self.quadrant,
                SnapKind::Intersection => self.intersection,
                SnapKind::Perpendicular => self.perpendicular,
                SnapKind::OnEdge
                | SnapKind::OnFace
                | SnapKind::UnderlayFace
                | SnapKind::UnderlayCentre => self.nearest,
                SnapKind::Guide => self.guides,
                SnapKind::OnGridLine => self.grid_lines,
                SnapKind::AxisX | SnapKind::AxisY => self.axis,
                SnapKind::Aligned | SnapKind::AlignedCross => self.tracking,
                SnapKind::OnTempGuide | SnapKind::GuideCross => self.references,
                SnapKind::Grid => self.increment,
                // the drawing angle is its own switch (the status bar's)
                SnapKind::AtAngle | SnapKind::AngleCross => true,
            }
    }

    /// Is geometry from this source wanted at all?
    fn takes(&self, src: Source) -> bool {
        match src {
            Source::Edge | Source::Underlay | Source::UnderlayCentre => true,
            Source::Guide => self.guides,
            Source::GridLine => self.grid_lines,
        }
    }

    /// The increment free points round to, 0 for none.
    fn step(&self, _grid: f64) -> f64 {
        if self.allows(SnapKind::Grid) {
            self.step_len()
        } else {
            0.0
        }
    }

    /// The step, metres, or 0 when it is off.
    pub fn step_len(&self) -> f64 {
        if self.increment {
            self.step_um as f64 / 1e6
        } else {
            0.0
        }
    }

    /// The grid snap as the status bar says it: "50 mm", "1/2\"", "Off".
    pub fn step_label(&self) -> String {
        if !self.increment || self.step_um == 0 {
            return "Off".into();
        }
        crate::units::len(self.step_um as f64 / 1e6)
    }

    /// The spacing, said in the project's units ("50 mm").
    pub fn spacing_label(&self) -> String {
        crate::units::len(self.step_um as f64 / 1e6)
    }

    /// How far apart distance marks are this frame, metres, or 0 when they
    /// are off (or snapping is, or Alt is held).
    pub fn marks_len(&self) -> f64 {
        if self.on && self.marks {
            self.step_um as f64 / 1e6
        } else {
            0.0
        }
    }

    /// Each switch with its label, in the order the snap bar lists them.
    pub fn switches(&mut self) -> [(&'static str, &mut bool); 12] {
        [
            ("Endpoint", &mut self.endpoint),
            ("Midpoint", &mut self.midpoint),
            ("Intersection", &mut self.intersection),
            ("Perpendicular", &mut self.perpendicular),
            ("Nearest on edge", &mut self.nearest),
            ("Centre", &mut self.center),
            ("Quadrant", &mut self.quadrant),
            ("Grid and level lines", &mut self.grid_lines),
            ("Guides", &mut self.guides),
            ("X/Y axis tracking", &mut self.axis),
            ("Alignment with the shape's points", &mut self.tracking),
            (
                "Guide lines from rested points and edges",
                &mut self.references,
            ),
        ]
    }
}

/// The snap switch and a drop-down of the kinds of snap, for a toolbar.
pub fn snap_bar(ui: &mut egui::Ui, s: &mut SnapSettings) {
    ui.toggle_value(&mut s.on, crate::i18n::t("Snap"))
        .on_hover_text(crate::i18n::t(
            "Object snaps on or off (F3). Hold Alt while picking to suspend them for a moment.",
        ));
    let mut all = *s;
    let n = all.switches().iter().filter(|(_, v)| **v).count();
    let total = all.switches().len();
    let text = match n {
        0 => "None".to_string(),
        n if n == total => "All".to_string(),
        n => format!("{n} of {total}"),
    };
    ui.add_enabled_ui(s.on, |ui| {
        egui::ComboBox::from_id_salt("snap_kinds")
            .icon(crate::props::combo_icon)
            .selected_text(crate::i18n::tw(text))
            .width(ui.available_width().min(80.0))
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .show_ui(ui, |ui| {
                ui.horizontal(|ui| {
                    if ui.button(crate::i18n::t("All")).clicked() {
                        s.switches().into_iter().for_each(|(_, v)| *v = true);
                    }
                    if ui.button(crate::i18n::t("None")).clicked() {
                        s.switches().into_iter().for_each(|(_, v)| *v = false);
                    }
                });
                ui.separator();
                for (label, v) in s.switches() {
                    ui.checkbox(v, label);
                }
            })
            .response
            .on_hover_text(crate::i18n::t("Which snaps are on"));
    });
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Snap {
    pub p: DVec3,
    pub kind: SnapKind,
    /// The element the snap lies on, if any.
    pub host: Option<ElementId>,
}

/// What an alignment line runs through.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Through {
    /// The point the line being drawn starts from: its X and Y axes.
    From,
    /// The first point of the shape being drawn.
    Start,
    /// Another point of the shape, numbered from 1.
    Point(usize),
    /// A point the pointer rested on while drawing.
    Rested,
    /// An edge the alignment crosses.
    Edge,
}

/// One line a snapped point is held to: horizontal (along X) or vertical
/// (along Y) through `at`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Line {
    pub at: DVec3,
    /// Along X (horizontal in a plan) or along Y.
    pub along_x: bool,
    pub through: Through,
}

impl Line {
    fn axis(&self) -> DVec3 {
        if self.along_x {
            DVec3::X
        } else {
            DVec3::Y
        }
    }

    /// The point of the line nearest `p`, at the line's height.
    fn foot(&self, p: DVec3) -> DVec3 {
        self.at + self.axis() * (p - self.at).dot(self.axis())
    }

    fn text(&self) -> String {
        let dir = if self.along_x { "X" } else { "Y" };
        match self.through {
            Through::From => format!("on {dir} axis"),
            Through::Start => "in line with the start".into(),
            Through::Point(n) => format!("in line with point {n}"),
            Through::Rested => "in line with a point".into(),
            Through::Edge => "on edge".into(),
        }
    }
}

/// The alignments a tracked snap follows: one line, or two that cross.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Alignment {
    pub lines: [Option<Line>; 2],
}

impl Alignment {
    /// What the snap reads as: "On Y axis · in line with the start".
    pub fn label(&self) -> String {
        let parts: Vec<String> = self.lines.iter().flatten().map(Line::text).collect();
        let mut text = parts.join(" · ");
        if let Some(c) = text.get(0..1) {
            text = c.to_uppercase() + &text[1..];
        }
        text
    }
}

/// Points of the shape being drawn that the next point can line up with,
/// with what each is, for [`Snapper::snap_tracked`].
pub fn track_points(shape: &[DVec3], rested: &[DVec3]) -> Vec<(DVec3, Through)> {
    let mut out: Vec<(DVec3, Through)> = vec![];
    for (i, p) in shape.iter().enumerate() {
        let through = if i == 0 {
            Through::Start
        } else {
            Through::Point(i + 1)
        };
        out.push((*p, through));
    }
    for p in rested {
        if !out.iter().any(|(q, _)| q.distance(*p) < 1e-6) {
            out.push((*p, Through::Rested));
        }
    }
    out
}

/// Where snap geometry came from, so whole families can be turned off.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Edge,
    /// An endless construction guide.
    Guide,
    /// A grid line, or a level line in a section.
    GridLine,
    /// A line of the level traced underneath.
    Underlay,
    /// A wall centreline of the level traced underneath: never drawn.
    UnderlayCentre,
}

impl Source {
    fn edge_kind(self) -> SnapKind {
        match self {
            Source::Edge => SnapKind::OnEdge,
            Source::Guide => SnapKind::Guide,
            Source::GridLine => SnapKind::OnGridLine,
            Source::Underlay => SnapKind::UnderlayFace,
            Source::UnderlayCentre => SnapKind::UnderlayCentre,
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct Segment {
    a: DVec3,
    b: DVec3,
    src: Source,
    host: Option<ElementId>,
    /// The arc it is a piece of: centre, radius, first and last point.
    arc: Option<(DVec3, f64, DVec3, DVec3)>,
}

#[derive(Clone, Copy, Debug)]
struct Point {
    p: DVec3,
    kind: SnapKind,
    /// The sources it comes from (two for a crossing); all must be wanted.
    src: [Source; 2],
    host: Option<ElementId>,
    /// A crossing's other element.
    host2: Option<ElementId>,
}

/// Snap geometry for one pane.
#[derive(Clone, Debug, Default)]
pub struct Snapper {
    segments: Vec<Segment>,
    /// Elements left out when snapping (the selection being moved), so a
    /// selection change needs no rebuild (MU39: a click took 60 ms here).
    hide: Vec<ElementId>,
    /// Corner, middle and centre candidates.
    points: Vec<Point>,
    /// Distance between grid points; 0 turns the grid off.
    pub grid: f64,
    /// Point clouds' slices shown in the plan: their points snap as end
    /// points, looked up near the pointer rather than kept one by one.
    clouds: Vec<CloudSnap>,
    /// Drawings shown in the plan (DXF references, a map's cadastre): their
    /// lines and points, put in near the pointer by [`Snapper::focus`]
    /// rather than all at once, so a large one snaps as a small one does.
    drawings: Vec<(std::sync::Arc<LineIndex>, ElementId)>,
    /// How many segments and points were there before the drawings' were
    /// put in near the pointer, and where that was.
    focused: Option<(usize, usize, [i64; 5])>,
}

/// A drawing's lines and points where a view shows them, found by the
/// cells of a grid they pass through.
#[derive(Debug, Default)]
pub struct LineIndex {
    cell: f64,
    segments: Vec<[DVec2; 2]>,
    points: Vec<DVec2>,
    /// Per cell, its segments (index) and points (index + segments).
    cells: HashMap<(i64, i64), Vec<u32>>,
}

impl LineIndex {
    /// The lines and points of a drawing, already where the view has them.
    pub fn new(lines: &[Vec<DVec2>], points: &[DVec2]) -> Self {
        let mut lo = DVec2::splat(f64::INFINITY);
        let mut hi = DVec2::splat(f64::NEG_INFINITY);
        let mut segments = vec![];
        for l in lines {
            for w in l.windows(2) {
                if w[0].distance(w[1]) > 1e-9 {
                    segments.push([w[0], w[1]]);
                    lo = lo.min(w[0]).min(w[1]);
                    hi = hi.max(w[0]).max(w[1]);
                }
            }
        }
        for p in points {
            lo = lo.min(*p);
            hi = hi.max(*p);
        }
        let n = (segments.len() + points.len()).max(1) as f64;
        let size = if lo.x.is_finite() {
            hi - lo
        } else {
            DVec2::ONE
        };
        // about four things to a cell, if they were spread evenly
        let cell = (size.x.max(1e-3) * size.y.max(1e-3) * 4.0 / n)
            .sqrt()
            .clamp(0.05, 50.0);
        let mut ix = LineIndex {
            cell,
            segments,
            points: points.to_vec(),
            cells: HashMap::new(),
        };
        let key = |p: DVec2| ((p.x / cell).floor() as i64, (p.y / cell).floor() as i64);
        for (i, [a, b]) in ix.segments.iter().enumerate() {
            // along it, half a cell at a time
            let steps = ((a.distance(*b) / cell * 2.0).ceil() as usize).clamp(1, 100_000);
            let mut last = None;
            for k in 0..=steps {
                let c = key(*a + (*b - *a) * (k as f64 / steps as f64));
                if last != Some(c) {
                    let v = ix.cells.entry(c).or_default();
                    if v.last() != Some(&(i as u32)) {
                        v.push(i as u32);
                    }
                    last = Some(c);
                }
            }
        }
        let n = ix.segments.len();
        for (i, p) in ix.points.iter().enumerate() {
            ix.cells.entry(key(*p)).or_default().push((n + i) as u32);
        }
        ix
    }

    /// The segments and points within `reach` of `at`, at most `most`.
    pub fn near(&self, at: DVec2, reach: f64, most: usize) -> (Vec<[DVec2; 2]>, Vec<DVec2>) {
        let (mut segs, mut pts) = (vec![], vec![]);
        let c = self.cell;
        let (x0, x1) = (
            ((at.x - reach) / c).floor() as i64,
            ((at.x + reach) / c).floor() as i64,
        );
        let (y0, y1) = (
            ((at.y - reach) / c).floor() as i64,
            ((at.y + reach) / c).floor() as i64,
        );
        // zoomed far out: too many cells to be worth snapping to
        if (x1 - x0 + 1) * (y1 - y0 + 1) > 4096 {
            return (segs, pts);
        }
        let mut seen = std::collections::HashSet::new();
        let n = self.segments.len();
        for x in x0..=x1 {
            for y in y0..=y1 {
                let Some(v) = self.cells.get(&(x, y)) else {
                    continue;
                };
                for &i in v {
                    if segs.len() + pts.len() >= most {
                        return (segs, pts);
                    }
                    if !seen.insert(i) {
                        continue;
                    }
                    let i = i as usize;
                    if i < n {
                        let [a, b] = self.segments[i];
                        let q = closest_on_segment(a.extend(0.0), b.extend(0.0), at.extend(0.0));
                        if q.truncate().distance(at) <= reach {
                            segs.push([a, b]);
                        }
                    } else if self.points[i - n].distance(at) <= reach {
                        pts.push(self.points[i - n]);
                    }
                }
            }
        }
        (segs, pts)
    }

    /// Is a line of it within `reach` of `at`?
    pub fn touches(&self, at: DVec2, reach: f64) -> bool {
        let (s, p) = self.near(at, reach, 1);
        !(s.is_empty() && p.is_empty())
    }
}

#[derive(Clone, Debug)]
struct CloudSnap {
    slice: std::sync::Arc<creabim_exchange::cloud::Slice>,
    placed: creabim_core::Reference,
    host: ElementId,
}

/// Pixels within which a snap takes over the pointer.
pub const TOLERANCE: f32 = 10.0;

impl Snapper {
    pub fn new() -> Self {
        Self {
            grid: 0.05,
            ..Self::default()
        }
    }

    fn point(&mut self, p: DVec3, kind: SnapKind, src: Source, host: Option<ElementId>) {
        self.points.push(Point {
            p,
            kind,
            src: [src; 2],
            host,
            host2: None,
        });
    }

    /// Leave `ids` out of snapping from now on (and bring back the rest).
    /// A point to snap to, as an end point: a drawing's survey mark or a
    /// block's insertion point.
    pub fn add_point(&mut self, p: DVec3, src: Source, host: Option<ElementId>) {
        self.point(p, SnapKind::Endpoint, src, host);
    }

    pub fn hide(&mut self, ids: &[ElementId]) {
        if self.hide != ids {
            self.hide = ids.to_vec();
        }
    }

    fn hidden(&self, h: Option<ElementId>) -> bool {
        h.is_some_and(|h| self.hide.contains(&h))
    }

    /// An edge, with its ends and middle; a guide is only a line.
    pub fn add_segment(&mut self, a: DVec3, b: DVec3, src: Source, host: Option<ElementId>) {
        if a.distance(b) < 1e-6 {
            return;
        }
        self.segments.push(Segment {
            a,
            b,
            src,
            host,
            arc: None,
        });
        if src != Source::Guide {
            self.point(a, SnapKind::Endpoint, src, host);
            self.point(b, SnapKind::Endpoint, src, host);
            self.point((a + b) / 2.0, SnapKind::Midpoint, src, host);
            let n = divisions();
            if n > 2 {
                for k in 1..n {
                    self.point(
                        a + (b - a) * (k as f64 / n as f64),
                        SnapKind::Division,
                        src,
                        host,
                    );
                }
            }
        }
    }

    /// A curve given as a polyline: its pieces snap as edges, but only its
    /// ends and halfway point as points, plus `center` and `quadrants` for
    /// an arc.
    pub fn add_curve(
        &mut self,
        pts: &[DVec3],
        center: Option<DVec3>,
        quadrants: &[DVec3],
        host: Option<ElementId>,
    ) {
        let Some((first, last)) = pts.first().zip(pts.last()) else {
            return;
        };
        let arc = center.map(|c| (c, c.distance(*first), *first, *last));
        for w in pts.windows(2) {
            if w[0].distance(w[1]) > 1e-9 {
                self.segments.push(Segment {
                    a: w[0],
                    b: w[1],
                    src: Source::Edge,
                    host,
                    arc,
                });
            }
        }
        self.point(*first, SnapKind::Endpoint, Source::Edge, host);
        if first.distance(*last) > 1e-9 {
            self.point(*last, SnapKind::Endpoint, Source::Edge, host);
        }
        self.point(pts[pts.len() / 2], SnapKind::Midpoint, Source::Edge, host);
        if let Some(c) = center {
            self.point(c, SnapKind::Center, Source::Edge, host);
        }
        for q in quadrants {
            self.point(*q, SnapKind::Quadrant, Source::Edge, host);
        }
    }

    /// Every sketch's lines and arcs, in model coordinates, for the 3D view.
    pub fn add_sketches(&mut self, model: &creabim_core::Model, exclude: &[ElementId]) {
        for e in model.iter() {
            let creabim_core::ElementKind::Sketch(sk) = &e.kind else {
                continue;
            };
            if exclude.contains(&e.id) {
                continue;
            }
            let z = sk
                .level
                .and_then(|l| model.level(l))
                .map_or(0.0, |l| l.elevation);
            let at = |p: DVec2| sk.plane.to_model(p) + DVec3::Z * z;
            for c in sk.curves() {
                let pts: Vec<DVec3> = c.points().into_iter().map(at).collect();
                match c {
                    creabim_core::Curve::Line(a, b) => {
                        self.add_segment(at(a), at(b), Source::Edge, Some(e.id))
                    }
                    creabim_core::Curve::Arc {
                        center,
                        radius,
                        start,
                        sweep,
                    } => {
                        let (lo, hi) = (start.min(start + sweep), start.max(start + sweep));
                        let quads: Vec<DVec3> = quadrant_angles(lo, hi)
                            .map(|t| at(center + DVec2::from_angle(t) * radius))
                            .collect();
                        self.add_curve(&pts, Some(at(center)), &quads, Some(e.id))
                    }
                }
            }
        }
    }

    /// Where segments cross. Only meaningful for flat drawings; the 3D view
    /// snaps to corners and edges instead.
    pub fn add_intersections(&mut self) {
        let flat = |p: DVec3| p.truncate();
        let n = self.segments.len().min(4000);
        // the pairs worth trying: segments whose boxes overlap, found by a
        // sweep along x, and every guide (endless) with everything (MU39:
        // trying every pair took ~90 ms on the starter house)
        let guide = |s: &Segment| s.src == Source::Guide;
        let lo = |s: &Segment| s.a.x.min(s.b.x);
        let mut order: Vec<usize> = (0..n).filter(|i| !guide(&self.segments[*i])).collect();
        order.sort_by(|a, b| lo(&self.segments[*a]).total_cmp(&lo(&self.segments[*b])));
        let mut pairs: Vec<(usize, usize)> = vec![];
        for (k, &i) in order.iter().enumerate() {
            let s = &self.segments[i];
            let x_hi = s.a.x.max(s.b.x) + 1e-9;
            let (y_lo, y_hi) = (s.a.y.min(s.b.y) - 1e-9, s.a.y.max(s.b.y) + 1e-9);
            for &j in &order[k + 1..] {
                let t = &self.segments[j];
                if lo(t) > x_hi {
                    break;
                }
                if t.a.y.max(t.b.y) < y_lo || t.a.y.min(t.b.y) > y_hi {
                    continue;
                }
                pairs.push((i.min(j), i.max(j)));
            }
        }
        for g in (0..n).filter(|i| guide(&self.segments[*i])) {
            for (j, t) in self.segments.iter().enumerate().take(n) {
                if j != g && (!guide(t) || j > g) {
                    pairs.push((g.min(j), g.max(j)));
                }
            }
        }
        let mut out = Vec::new();
        for (i, j) in pairs {
            let s = self.segments[i];
            let t = self.segments[j];
            let (ga, gb) = (s.src == Source::Guide, t.src == Source::Guide);
            if let Some(p) = crossing(flat(s.a), flat(s.b), flat(t.a), flat(t.b), ga, gb) {
                // the element rather than the grid or guide it crosses
                let host = if s.src == Source::Edge || t.src != Source::Edge {
                    s.host.or(t.host)
                } else {
                    t.host.or(s.host)
                };
                out.push(Point {
                    p: p.extend(0.0),
                    kind: SnapKind::Intersection,
                    src: [s.src, t.src],
                    host,
                    host2: if host == s.host { t.host } else { s.host },
                });
            }
        }
        self.points.extend(out);
    }

    /// Snaps from a plan or section drawing: every edge, arc and grid or
    /// guide line in it, whatever element drew it (walls, slabs, masses,
    /// columns, beams, sketches, grids, levels), and where they cross.
    /// `exclude`'s linework is left out (an element being dragged must not
    /// snap to itself).
    pub fn from_drawing(items: &[PlanItem], exclude: &[ElementId]) -> Self {
        use creabim_geom::plan::Pen;
        let mut s = Self::new();
        let p3 = |p: DVec2| p.extend(0.0);
        for it in items {
            let id = it.id();
            if exclude.contains(&id) {
                continue;
            }
            match it {
                PlanItem::Line { a, b, pen, .. } => {
                    let src = match pen {
                        Pen::Guide => Source::Guide,
                        Pen::Grid => Source::GridLine,
                        Pen::Underlay => Source::Underlay,
                        _ => Source::Edge,
                    };
                    s.add_segment(p3(*a), p3(*b), src, Some(id))
                }
                PlanItem::Polygon { points, .. } => {
                    for i in 0..points.len() {
                        let j = (i + 1) % points.len();
                        s.add_segment(p3(points[i]), p3(points[j]), Source::Edge, Some(id));
                    }
                }
                PlanItem::Arc {
                    center,
                    radius,
                    start,
                    end,
                    ..
                } => {
                    let n = (((end - start).abs() / creabim_core::sketch::ARC_STEP).ceil()
                        as usize)
                        .max(2);
                    let on = |t: f64| p3(*center + DVec2::from_angle(t) * *radius);
                    let pts: Vec<DVec3> = (0..=n)
                        .map(|i| on(start + (end - start) * i as f64 / n as f64))
                        .collect();
                    let quads: Vec<DVec3> = quadrant_angles(*start, *end).map(on).collect();
                    s.add_curve(&pts, Some(p3(*center)), &quads, Some(id));
                }
                _ => {}
            }
        }
        s.add_intersections();
        s
    }

    /// Snaps from the 3D scene: the corners, creases and face centres of
    /// every mesh (walls, slabs, masses, columns, beams), not the
    /// triangulation's inner diagonals.
    pub fn from_scene(scene: &[SceneItem], exclude: &[ElementId]) -> Self {
        let mut s = Self::new();
        for item in scene {
            if exclude.contains(&item.id) {
                continue;
            }
            for &(a, b) in feature_edges_cached(&item.mesh).iter() {
                s.add_segment(a, b, Source::Edge, Some(item.id));
            }
            for &c in face_centres_cached(&item.mesh).iter() {
                s.point(c, SnapKind::Center, Source::Edge, Some(item.id));
            }
        }
        s
    }

    /// Every guide in the model, for the 3D view, `reach` metres each way.
    /// The centrelines of the walls of the level a plan traces underneath,
    /// so a wall drawn over one can follow its face or its middle.
    pub fn add_underlay_centres(&mut self, model: &creabim_core::Model, view: ElementId) {
        let Some(creabim_core::ElementKind::View(v)) = model.get(view).map(|e| &e.kind) else {
            return;
        };
        let creabim_core::ViewKind::Plan { level, .. } = v.kind else {
            return;
        };
        let Some(under) = v.underlay.level(model, level) else {
            return;
        };
        for e in model.iter() {
            if let creabim_core::ElementKind::Wall(w) = &e.kind {
                if w.level != under || w.curtain.is_some() {
                    continue;
                }
                // a wall's start and end are on its centreline
                self.add_segment(
                    w.start.extend(0.0),
                    w.end.extend(0.0),
                    Source::UnderlayCentre,
                    Some(e.id),
                );
            }
        }
    }

    /// Every drafted point drawn in `view`: the middle of its cross, as an
    /// end point, so a dimension can be put to it.
    pub fn add_detail_points(&mut self, model: &creabim_core::Model, view: ElementId) {
        for (id, p) in detail_points(model, view) {
            self.point(p.extend(0.0), SnapKind::Endpoint, Source::Edge, Some(id));
        }
    }

    /// The axis of every column standing on a plan's level or on the
    /// level just above it, so a pad or a pile sits on the column's axis
    /// in a foundation plan.
    pub fn add_column_centres(&mut self, model: &creabim_core::Model, view: ElementId) {
        let Some(creabim_core::ElementKind::View(v)) = model.get(view).map(|e| &e.kind) else {
            return;
        };
        let creabim_core::ViewKind::Plan { level, .. } = v.kind else {
            return;
        };
        let above = creabim_core::members::level_above(model, level);
        for e in model.iter() {
            if let creabim_core::ElementKind::Column(c) = &e.kind {
                if c.level == level || Some(c.level) == above {
                    self.point(
                        c.position.extend(0.0),
                        SnapKind::Center,
                        Source::Edge,
                        Some(e.id),
                    );
                }
            }
        }
    }

    /// The axis and the ends of every pipe and duct on a plan's level, so
    /// a pipe drawn or dragged catches the end of another (George
    /// 2026-11-27: "prichytávať sa ku koncu iného potrubia").
    pub fn add_pipe_ends(&mut self, model: &creabim_core::Model, view: ElementId) {
        let Some(creabim_core::ElementKind::View(v)) = model.get(view).map(|e| &e.kind) else {
            return;
        };
        let creabim_core::ViewKind::Plan { level, .. } = v.kind else {
            return;
        };
        // only what the view shows: a plumbing plan catches no heating
        // pipe it hides (George 2026-11-30)
        let trade = v.trade.filter(|_| !v.coordination);
        for e in model.iter() {
            if let creabim_core::ElementKind::Pipe(p) = &e.kind {
                if p.level != level || trade.is_some_and(|t| !t.shows(p.kind())) {
                    continue;
                }
                let (a, b) = (p.start.truncate().extend(0.0), p.end.truncate().extend(0.0));
                if a.distance(b) > 1e-6 {
                    self.add_segment(a, b, Source::Edge, Some(e.id));
                } else {
                    self.point(a, SnapKind::Endpoint, Source::Edge, Some(e.id));
                }
            }
        }
    }

    /// The connections of the fixtures and devices on a plan's level (a
    /// heat pump's supply and return, a basin's cold and hot water), as
    /// points a pipe drawn catches exactly, so it joins them at their
    /// height (George 2026-11-30); in a trade's plan only its own media.
    pub fn add_connectors(&mut self, model: &creabim_core::Model, view: ElementId) {
        let Some(creabim_core::ElementKind::View(v)) = model.get(view).map(|e| &e.kind) else {
            return;
        };
        let creabim_core::ViewKind::Plan { level, .. } = v.kind else {
            return;
        };
        let trade = v.trade.filter(|_| !v.coordination);
        for e in model.iter() {
            let creabim_core::ElementKind::Object(o) = &e.kind else {
                continue;
            };
            if o.level != level {
                continue;
            }
            for c in creabim_core::fixture::connectors(model, e) {
                if trade.is_some_and(|t| !t.shows(c.kind.system())) {
                    continue;
                }
                self.point(
                    c.at.truncate().extend(0.0),
                    SnapKind::Endpoint,
                    Source::Edge,
                    Some(e.id),
                );
            }
        }
    }

    /// The feet of the downpipes on the facades, in a plan whose trade
    /// draws rainwater: a rainwater pipe drawn there catches one exactly
    /// and leads its water on, to soakaway blocks (George 2026-12-13).
    pub fn add_downpipe_feet(&mut self, model: &creabim_core::Model, view: ElementId) {
        let Some(creabim_core::ElementKind::View(v)) = model.get(view).map(|e| &e.kind) else {
            return;
        };
        if !matches!(v.kind, creabim_core::ViewKind::Plan { .. })
            || v.trade
                .is_some_and(|t| !v.coordination && !t.shows(creabim_core::mep::SystemKind::Storm))
        {
            return;
        }
        for (id, at) in creabim_geom::rainplan::feet_places(model) {
            self.point(at.extend(0.0), SnapKind::Endpoint, Source::Edge, Some(id));
        }
    }

    pub fn add_guides(&mut self, model: &creabim_core::Model, reach: f64) {
        for e in model.iter() {
            if let creabim_core::ElementKind::Guide(g) = &e.kind {
                if let Some(d) = (g.b - g.a).try_normalize() {
                    let m = (g.a + g.b) / 2.0;
                    self.add_segment(m - d * reach, m + d * reach, Source::Guide, Some(e.id));
                }
            }
        }
    }

    /// Every grid line, for the 3D view, on each level (or the ground when
    /// there are none), with where grid lines cross.
    /// Lines in `skip` (hidden in the view) are left out.
    pub fn add_grids(
        &mut self,
        model: &creabim_core::Model,
        skip: &std::collections::HashSet<ElementId>,
    ) {
        let grids: Vec<(ElementId, DVec2, DVec2)> = model
            .iter()
            .filter(|e| !skip.contains(&e.id))
            .filter_map(|e| match &e.kind {
                creabim_core::ElementKind::Grid(g) => Some((e.id, g.start, g.end)),
                _ => None,
            })
            .collect();
        let mut heights: Vec<f64> = model.levels().map(|(_, l)| l.elevation).collect();
        if heights.is_empty() {
            heights.push(0.0);
        }
        for z in heights {
            for (i, &(id, a, b)) in grids.iter().enumerate() {
                self.add_segment(a.extend(z), b.extend(z), Source::GridLine, Some(id));
                for &(_, c, d) in &grids[i + 1..] {
                    if let Some(p) = crossing(a, b, c, d, false, false) {
                        self.points.push(Point {
                            p: p.extend(z),
                            kind: SnapKind::Intersection,
                            src: [Source::GridLine; 2],
                            host: Some(id),
                            host2: None,
                        });
                    }
                }
            }
        }
    }

    /// The edge or guide that `p` lies on, if exactly one does: what a
    /// parallel guide is drawn from.
    pub fn edge_at(&self, p: DVec3) -> Option<(DVec3, DVec3)> {
        let mut on = self
            .segments
            .iter()
            .filter(|s| closest_on_segment(s.a, s.b, p).distance(p) < 1e-6)
            .map(|s| (s.a, s.b));
        let first = on.next()?;
        on.next().is_none().then_some(first)
    }

    /// The reference a snap found lies on: the point itself for a corner,
    /// middle, centre or crossing, else the one edge (or arc) it is on.
    pub fn reference_at(&self, snap: &Snap) -> Option<Reference> {
        if snap.kind.is_point() {
            return Some(Reference::Point {
                p: snap.p,
                kind: snap.kind,
            });
        }
        if !matches!(
            snap.kind,
            SnapKind::OnEdge | SnapKind::Guide | SnapKind::OnGridLine
        ) {
            return None;
        }
        let p = snap.p;
        let on: Vec<&Segment> = self
            .segments
            .iter()
            .filter(|s| closest_on_segment(s.a, s.b, p).distance(p) < 1e-6)
            .collect();
        let first = on.first()?;
        if let Some((c, r, a, b)) = first.arc {
            return Some(Reference::Edge {
                a,
                b,
                arc: Some((c, r)),
            });
        }
        // a guide's segment runs far past what is drawn: its own two points
        // do as well as any for the line
        (on.len() == 1
            || on
                .iter()
                .all(|s| (s.b - s.a).cross(first.b - first.a).length() < 1e-9))
        .then_some(Reference::Edge {
            a: first.a,
            b: first.b,
            arc: None,
        })
    }

    /// The straight edge under the pointer at `cursor`, in the snapper's
    /// own coordinates, where the settings let helper lines come from it.
    pub fn straight_edge(
        &self,
        cfg: &SnapSettings,
        cursor: Pos2,
        project: &dyn Fn(DVec3) -> Option<Pos2>,
    ) -> Option<(DVec3, DVec3)> {
        if !cfg.allows(SnapKind::OnTempGuide) {
            return None;
        }
        let s = self.snap(cfg, cursor, project, None, None)?;
        match self.reference_at(&s)? {
            Reference::Edge { a, b, arc: None } => Some((a, b)),
            _ => None,
        }
    }

    /// A point cloud's slice as the plan shows it: its points snap.
    pub fn add_cloud(
        &mut self,
        slice: std::sync::Arc<creabim_exchange::cloud::Slice>,
        placed: &creabim_core::Reference,
        host: ElementId,
    ) {
        self.clouds.push(CloudSnap {
            slice,
            placed: placed.clone(),
            host,
        });
    }

    /// A drawing's lines and points (where the view shows them) to snap
    /// to, looked up near the pointer.
    pub fn add_drawing(&mut self, index: std::sync::Arc<LineIndex>, host: ElementId) {
        self.drawings.push((index, host));
    }

    /// Put in the drawings' lines and points within `reach` of `at` (the
    /// pointer), in place of those put in for where it was before.
    pub fn focus(&mut self, at: DVec2, reach: f64) {
        if self.drawings.is_empty() || reach.is_nan() || reach <= 0.0 || !at.is_finite() {
            return;
        }
        // the same cells as last time: nothing to change
        let step = reach.max(1e-6);
        let key = [
            (at.x / step).floor() as i64,
            (at.y / step).floor() as i64,
            (step.log2() * 4.0).round() as i64,
            self.drawings.len() as i64,
            self.hide.len() as i64,
        ];
        let (ns, np) = match self.focused {
            Some((_, _, k)) if k == key => return,
            Some((ns, np, _)) => (ns, np),
            None => (self.segments.len(), self.points.len()),
        };
        self.segments.truncate(ns);
        self.points.truncate(np);
        self.focused = Some((ns, np, key));
        // a little more than the pointer reaches, for its next moves
        let around = DVec2::new(key[0] as f64 + 0.5, key[1] as f64 + 0.5) * step;
        let wide = step * 2.0;
        let drawings = std::mem::take(&mut self.drawings);
        for (ix, host) in &drawings {
            let (segs, pts) = ix.near(around, wide, 4000);
            for [a, b] in segs {
                self.add_segment(a.extend(0.0), b.extend(0.0), Source::Underlay, Some(*host));
            }
            for p in pts {
                self.add_point(p.extend(0.0), Source::Underlay, Some(*host));
            }
        }
        self.drawings = drawings;
    }

    /// The cloud point nearest the pointer, with its distance in pixels.
    fn cloud_near(
        &self,
        cfg: &SnapSettings,
        cursor: Pos2,
        project: &dyn Fn(DVec3) -> Option<Pos2>,
        free: DVec3,
    ) -> Option<(f32, Snap)> {
        if self.clouds.is_empty() || !cfg.allows(SnapKind::Endpoint) || !cfg.takes(Source::Underlay)
        {
            return None;
        }
        // how far the pointer reaches in the model
        let px = project(free)?.distance(project(free + DVec3::X)?) as f64;
        if px <= 1e-9 {
            return None;
        }
        let reach = TOLERANCE as f64 / px;
        self.clouds
            .iter()
            .filter(|c| !self.hidden(Some(c.host)))
            .filter_map(|c| {
                let own = c.placed.unplace(free.truncate());
                let q = c.slice.nearest(own, reach / c.placed.scale.max(1e-9))?;
                let p = c.placed.place(q).extend(free.z);
                let d = project(p)?.distance(cursor);
                (d < TOLERANCE).then_some((
                    d,
                    Snap {
                        p,
                        kind: SnapKind::Endpoint,
                        host: Some(c.host),
                    },
                ))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
    }

    /// The best snap for the pointer at `cursor`, of the kinds `cfg` allows.
    /// `from` is where the line being drawn started, for perpendicular and
    /// axis snaps; `free` is the unsnapped point under the pointer, used for
    /// the increment and returned as is when snapping is off.
    pub fn snap(
        &self,
        cfg: &SnapSettings,
        cursor: Pos2,
        project: &dyn Fn(DVec3) -> Option<Pos2>,
        from: Option<DVec3>,
        free: Option<DVec3>,
    ) -> Option<Snap> {
        self.snap_tracked(cfg, cursor, project, from, &[], free)
            .map(|(s, _)| s)
    }

    /// Like [`Snapper::snap`], also lining the point up with `track`: the
    /// other points of the shape being drawn (Revit's tracking, SketchUp's
    /// inference). Horizontal and vertical lines through each are snapped
    /// to, as are the X and Y axes through `from`; where two of those lines
    /// cross, or one crosses an edge, is a snap point of its own. Point
    /// snaps still come first. The alignment followed, if any, is returned
    /// to draw.
    pub fn snap_tracked(
        &self,
        cfg: &SnapSettings,
        cursor: Pos2,
        project: &dyn Fn(DVec3) -> Option<Pos2>,
        from: Option<DVec3>,
        track: &[(DVec3, Through)],
        free: Option<DVec3>,
    ) -> Option<(Snap, Option<Alignment>)> {
        self.snap_guided(cfg, cursor, project, from, track, &[], free)
            .map(|g| (g.snap, g.align))
    }

    /// Like [`Snapper::snap_tracked`], with temporary `guides` as well (see
    /// [`temp_guides`]): where a guide crosses another guide, an edge or an
    /// alignment snaps right after the corners and middles of things, and
    /// a point on a guide as readily as one on an alignment. Flat drawings
    /// only (guides are at z = 0).
    ///
    /// With the drawing angle on ([`current_angle`]) a line from `from` is
    /// held to its steps: a corner, end, middle or crossing caught still
    /// wins (as object snaps beat ortho in AutoCAD), otherwise the point
    /// goes onto the held line, where it crosses an edge near the pointer
    /// when one does (a branch laid at 45° onto the main pipe).
    #[allow(clippy::too_many_arguments)]
    pub fn snap_guided(
        &self,
        cfg: &SnapSettings,
        cursor: Pos2,
        project: &dyn Fn(DVec3) -> Option<Pos2>,
        from: Option<DVec3>,
        track: &[(DVec3, Through)],
        guides: &[TempGuide],
        free: Option<DVec3>,
    ) -> Option<Guided> {
        let hit = self.snap_unheld(cfg, cursor, project, from, track, guides, free);
        let step = current_angle();
        let (Some(f), Some(q)) = (from, free) else {
            return hit;
        };
        if step <= 0.0 || (q.z - f.z).abs() > 1e-6 {
            return hit;
        }
        if hit.as_ref().is_some_and(|h| h.snap.kind.is_point()) {
            return hit;
        }
        // a line held parallel to an edge it was shown, at any angle
        if hit.as_ref().is_some_and(|h| {
            h.guides.iter().any(|i| {
                guides
                    .get(*i)
                    .is_some_and(|g| g.kind == GuideKind::Parallel)
            })
        }) {
            return hit;
        }
        let Some((d, _)) = angle_dir(f.truncate(), q.truncate(), step) else {
            return hit;
        };
        // a snap already on the held line stays what it is: the X or Y
        // axis from the start, a guide or an alignment crossing it
        if let Some(h) = &hit {
            let v = h.snap.p.truncate() - f.truncate();
            if (h.snap.p.z - f.z).abs() < 1e-6 && v.perp_dot(d).abs() < 1e-6 && v.dot(d) > 1e-6 {
                return hit;
            }
        }
        Some(self.angle_hold(cfg, cursor, project, f, d, q))
    }

    /// The pointer's point `q` held onto the line from `f` along `d`: where
    /// an edge near the pointer crosses it, else its foot on that line, a
    /// round length from `f` when grid snap is on.
    fn angle_hold(
        &self,
        cfg: &SnapSettings,
        cursor: Pos2,
        project: &dyn Fn(DVec3) -> Option<Pos2>,
        f: DVec3,
        d: DVec2,
        q: DVec3,
    ) -> Guided {
        let (f2, z) = (f.truncate(), f.z);
        let along = (q.truncate() - f2).dot(d).max(0.0);
        let foot = f2 + d * along;
        let at = project(foot.extend(z)).unwrap_or(cursor);
        let mut best: Option<(f32, DVec2, Option<ElementId>)> = None;
        if cfg.on {
            for s in self.segments.iter().filter(|s| {
                cfg.takes(s.src) && cfg.allows(s.src.edge_kind()) && !self.hidden(s.host)
            }) {
                let Some(p) = crossing(f2, f2 + d, s.a.truncate(), s.b.truncate(), true, false)
                else {
                    continue;
                };
                if (p - f2).dot(d) < 1e-6 {
                    continue;
                }
                let Some(sp) = project(p.extend(z)) else {
                    continue;
                };
                let dist = sp.distance(at);
                if dist < TOLERANCE && best.is_none_or(|b| dist < b.0) {
                    best = Some((dist, p, s.host));
                }
            }
        }
        if let Some((_, p, host)) = best {
            return Guided::plain(
                Snap {
                    p: p.extend(z),
                    kind: SnapKind::AngleCross,
                    host,
                },
                None,
            );
        }
        let len = grid_round(along, cfg.step(self.grid));
        Guided::plain(
            Snap {
                p: (f2 + d * len).extend(z),
                kind: SnapKind::AtAngle,
                host: None,
            },
            None,
        )
    }

    /// [`Snapper::snap_guided`] without the drawing angle.
    #[allow(clippy::too_many_arguments)]
    fn snap_unheld(
        &self,
        cfg: &SnapSettings,
        cursor: Pos2,
        project: &dyn Fn(DVec3) -> Option<Pos2>,
        from: Option<DVec3>,
        track: &[(DVec3, Through)],
        guides: &[TempGuide],
        free: Option<DVec3>,
    ) -> Option<Guided> {
        let near = |p: DVec3| {
            project(p)
                .map(|s| s.distance(cursor))
                .filter(|d| *d < TOLERANCE)
        };
        // points beat edges: the nearest point within tolerance, by priority
        let rank = |k: SnapKind| match k {
            SnapKind::Endpoint => 0.0,
            SnapKind::Intersection => 0.5,
            SnapKind::Midpoint | SnapKind::Center | SnapKind::Quadrant => 1.0,
            SnapKind::Division => 1.2,
            _ => 2.0,
        };
        let best_point = self
            .points
            .iter()
            .filter(|q| cfg.allows(q.kind) && q.src.iter().all(|s| cfg.takes(*s)))
            .filter(|q| !self.hidden(q.host) && !self.hidden(q.host2))
            .filter_map(|q| near(q.p).map(|d| (d + rank(q.kind) * 2.0, q)))
            .min_by(|a, b| a.0.total_cmp(&b.0));
        // a cloud's point, where no drawn point is nearer
        if let Some((d, snap)) = free.and_then(|f| self.cloud_near(cfg, cursor, project, f)) {
            if best_point.as_ref().is_none_or(|(b, _)| d < *b) {
                return Some(Guided::plain(snap, None));
            }
        }
        if let Some((_, q)) = best_point {
            return Some(Guided::plain(
                Snap {
                    p: q.p,
                    kind: q.kind,
                    host: q.host,
                },
                None,
            ));
        }
        let segments = || {
            self.segments
                .iter()
                .filter(|s| cfg.takes(s.src) && !self.hidden(s.host))
        };
        // the temporary guides near the pointer
        let near_guides: Vec<(f32, usize)> = if cfg.allows(SnapKind::OnTempGuide) {
            guides
                .iter()
                .enumerate()
                .filter_map(|(i, g)| {
                    let d = g
                        .shape
                        .screen_distance(cursor, project, g.z.unwrap_or(0.0))?;
                    (d < TOLERANCE).then_some((d, i))
                })
                .collect()
        } else {
            vec![]
        };
        // the guides lie on one plane: z = 0 in plans, a level's in 3D
        let gz = guides.first().and_then(|g| g.z).unwrap_or(0.0);
        // the alignment lines the pointer is near: the axes through the
        // start of the line, then through each point of the shape
        let mut lines: Vec<(f32, Line)> = vec![];
        if let Some(free) = free {
            let mut all: Vec<Line> = vec![];
            if let (Some(f), true) = (from, cfg.allows(SnapKind::AxisX)) {
                for along_x in [true, false] {
                    all.push(Line {
                        at: f,
                        along_x,
                        through: Through::From,
                    });
                }
            }
            if cfg.allows(SnapKind::Aligned) {
                for (p, through) in track {
                    if from.is_some_and(|f| f.distance(*p) < 1e-6) {
                        continue;
                    }
                    for along_x in [true, false] {
                        all.push(Line {
                            at: *p,
                            along_x,
                            through: *through,
                        });
                    }
                }
            }
            for l in all {
                let foot = l.foot(free);
                if let (Some(sp), Some(sf)) = (project(foot), project(free)) {
                    let d = sp.distance(sf);
                    if d < TOLERANCE && foot.distance(l.at) > 1e-3 {
                        lines.push((d, l));
                    }
                }
            }
        }
        // where a guide crosses another guide, an edge or an alignment
        if cfg.allows(SnapKind::GuideCross) && !near_guides.is_empty() {
            let mut best: Option<CrossPick> = None;
            let mut consider = |p: DVec2, used: Vec<usize>, l: Option<Line>, host| {
                if let Some(d) = near(p.extend(gz)) {
                    if best.as_ref().is_none_or(|b| d < b.0) {
                        best = Some((d, p, used, l, host));
                    }
                }
            };
            for (k, &(_, i)) in near_guides.iter().enumerate() {
                let g = guides[i].shape;
                for &(_, j) in &near_guides[k + 1..] {
                    for p in g.cross(&guides[j].shape) {
                        consider(p, vec![i, j], None, None);
                    }
                }
                for (_, l) in &lines {
                    let line = GuideShape::Line {
                        p: l.at.truncate(),
                        d: l.axis().truncate(),
                    };
                    for p in g.cross(&line) {
                        consider(p, vec![i], Some(*l), None);
                    }
                }
                for s in segments() {
                    let (Some(sa), Some(sb)) = (project(s.a), project(s.b)) else {
                        continue;
                    };
                    let t = screen_t(sa, sb, cursor);
                    if (sa + (sb - sa) * t).distance(cursor) >= TOLERANCE {
                        continue;
                    }
                    let (a, b) = (s.a.truncate(), s.b.truncate());
                    let edge = GuideShape::Line {
                        p: a,
                        d: (b - a).normalize_or_zero(),
                    };
                    for p in g.cross(&edge) {
                        let on = closest_on_segment(s.a, s.b, p.extend(gz)).truncate();
                        if on.distance(p) < 1e-6 {
                            consider(p, vec![i], None, s.host);
                        }
                    }
                }
            }
            if let Some((_, p, used, l, host)) = best {
                return Some(Guided {
                    snap: Snap {
                        p: p.extend(gz),
                        kind: SnapKind::GuideCross,
                        host,
                    },
                    align: l.map(|l| Alignment {
                        lines: [Some(l), None],
                    }),
                    guides: used,
                });
            }
        }
        // two alignments that cross near the pointer: one along X, one
        // along Y, through different points at one height
        if cfg.allows(SnapKind::AlignedCross) {
            let mut best: Option<(f32, DVec3, Line, Line)> = None;
            for (_, a) in lines.iter().filter(|(_, l)| l.along_x) {
                for (_, b) in lines.iter().filter(|(_, l)| !l.along_x) {
                    if a.at.distance(b.at) < 1e-6 || (a.at.z - b.at.z).abs() > 1e-6 {
                        continue;
                    }
                    if a.through == Through::From && b.through == Through::From {
                        continue;
                    }
                    let p = DVec3::new(b.at.x, a.at.y, a.at.z);
                    if let Some(d) = near(p) {
                        if best.is_none_or(|(bd, ..)| d < bd) {
                            best = Some((d, p, *a, *b));
                        }
                    }
                }
            }
            if let Some((_, p, a, b)) = best {
                return Some(Guided::plain(
                    Snap {
                        p,
                        kind: SnapKind::AlignedCross,
                        host: None,
                    },
                    Some(Alignment {
                        lines: [Some(b), Some(a)],
                    }),
                ));
            }
        }
        if let (Some(f), true) = (from, cfg.allows(SnapKind::Perpendicular)) {
            for s in segments() {
                let foot = closest_on_segment(s.a, s.b, f);
                if foot.distance(f) > 1e-6 && (foot - s.a).length() > 1e-6 && near(foot).is_some() {
                    let along = (s.b - s.a).normalize();
                    if (foot - f).normalize().dot(along).abs() < 1e-6 {
                        return Some(Guided::plain(
                            Snap {
                                p: foot,
                                kind: SnapKind::Perpendicular,
                                host: s.host,
                            },
                            None,
                        ));
                    }
                }
            }
        }
        // the nearest point on an edge, in screen space
        let mut best: Option<(f32, Snap)> = None;
        for s in segments() {
            let kind = s.src.edge_kind();
            if !cfg.allows(kind) {
                continue;
            }
            let (Some(sa), Some(sb)) = (project(s.a), project(s.b)) else {
                continue;
            };
            let t = screen_t(sa, sb, cursor);
            let on = sa + (sb - sa) * t;
            let d = on.distance(cursor);
            if d < TOLERANCE && best.is_none_or(|(bd, _)| d < bd) {
                let p = s.a + (s.b - s.a) * t as f64;
                best = Some((
                    d,
                    Snap {
                        p,
                        kind,
                        host: s.host,
                    },
                ));
            }
        }
        if let Some((_, s)) = best {
            // an edge an alignment crosses there: the point where it does
            if cfg.allows(SnapKind::AlignedCross) && s.kind == SnapKind::OnEdge {
                let hit = lines
                    .iter()
                    .filter_map(|(_, l)| {
                        let seg = self.segments.iter().find(|g| {
                            g.src == Source::Edge
                                && !self.hidden(g.host)
                                && closest_on_segment(g.a, g.b, s.p).distance(s.p) < 1e-6
                        })?;
                        let (a, b) = (l.at.truncate(), (l.at + l.axis()).truncate());
                        let p = crossing(a, b, seg.a.truncate(), seg.b.truncate(), true, false)?;
                        let p = p.extend(l.at.z);
                        (closest_on_segment(seg.a, seg.b, p).distance(p) < 1e-6).then_some(())?;
                        Some((near(p)?, p, *l, seg.host))
                    })
                    .min_by(|a, b| a.0.total_cmp(&b.0));
                if let Some((_, p, l, host)) = hit {
                    let edge = Line {
                        at: p,
                        along_x: !l.along_x,
                        through: Through::Edge,
                    };
                    return Some(Guided::plain(
                        Snap {
                            p,
                            kind: SnapKind::AlignedCross,
                            host,
                        },
                        Some(Alignment {
                            lines: [Some(l), Some(edge)],
                        }),
                    ));
                }
            }
            return Some(Guided::plain(s, None));
        }
        let step = cfg.step(self.grid);
        // a point on the nearest guide, when no alignment is as near: a
        // round distance along it from where it runs from
        let guide = near_guides
            .iter()
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .copied();
        let nearest_line = lines.iter().map(|(d, l)| {
            if l.through == Through::From {
                d - 0.5
            } else {
                *d
            }
        });
        let line_d = nearest_line.fold(f32::INFINITY, f32::min);
        if let (Some((d, i)), Some(free)) = (guide, free) {
            if d <= line_d {
                let g = &guides[i];
                let q = free.truncate();
                let p = match g.shape {
                    GuideShape::Line { p, d } => p + d * grid_round((q - p).dot(d), step),
                    shape => shape.foot(q),
                };
                return Some(Guided {
                    snap: Snap {
                        p: p.extend(gz),
                        kind: SnapKind::OnTempGuide,
                        host: None,
                    },
                    align: None,
                    guides: vec![i],
                });
            }
        }
        // the nearest single alignment: the axes through the start come
        // first when as near
        let nearest = lines.iter().min_by(|a, b| {
            let bias = |l: &Line| if l.through == Through::From { 0.5 } else { 0.0 };
            (a.0 - bias(&a.1)).total_cmp(&(b.0 - bias(&b.1)))
        });
        if let (Some((_, l)), Some(free)) = (nearest, free) {
            let axis = l.axis();
            let p = match (l.through, from) {
                // a round length from the start
                (Through::From, _) => l.at + axis * grid_round((free - l.at).dot(axis), step),
                // a round distance from where the line starts
                (_, Some(f)) => {
                    let foot = l.foot(free);
                    let along = grid_round((foot - f).dot(axis), step);
                    l.foot(f) + axis * along
                }
                (_, None) => {
                    let foot = l.foot(free);
                    l.at + axis * grid_round((foot - l.at).dot(axis), step)
                }
            };
            let kind = match (l.through, l.along_x) {
                (Through::From, true) => SnapKind::AxisX,
                (Through::From, false) => SnapKind::AxisY,
                _ => SnapKind::Aligned,
            };
            let align = (kind == SnapKind::Aligned).then_some(Alignment {
                lines: [Some(*l), None],
            });
            return Some(Guided::plain(
                Snap {
                    p,
                    kind,
                    host: None,
                },
                align,
            ));
        }
        free.map(|p| {
            Guided::plain(
                Snap {
                    p: DVec3::new(grid_round(p.x, step), grid_round(p.y, step), p.z),
                    kind: SnapKind::Grid,
                    host: None,
                },
                None,
            )
        })
    }
}

/// The quarter angles (multiples of 90°) from `lo` to `hi`, radians.
fn quadrant_angles(lo: f64, hi: f64) -> impl Iterator<Item = f64> {
    let q = std::f64::consts::FRAC_PI_2;
    let first = (lo / q - 1e-9).ceil() as i64;
    let last = (hi / q + 1e-9).floor() as i64;
    // a whole circle's end is its start again
    let last = if hi - lo >= std::f64::consts::TAU - 1e-9 {
        last.min(first + 3)
    } else {
        last
    };
    (first..=last).map(move |k| k as f64 * q)
}

fn grid_round(v: f64, step: f64) -> f64 {
    if step > 0.0 {
        (v / step).round() * step
    } else {
        v
    }
}

fn screen_t(a: Pos2, b: Pos2, p: Pos2) -> f32 {
    let ab = b - a;
    let len2 = ab.length_sq();
    if len2 < 1e-6 {
        0.0
    } else {
        ((p - a).dot(ab) / len2).clamp(0.0, 1.0)
    }
}

pub fn closest_on_segment(a: DVec3, b: DVec3, p: DVec3) -> DVec3 {
    let ab = b - a;
    let t = ((p - a).dot(ab) / ab.length_squared().max(1e-12)).clamp(0.0, 1.0);
    a + ab * t
}

/// Where segments ab and cd cross, if they do. A guide is endless, so it
/// crosses wherever its line does.
fn crossing(
    a: DVec2,
    b: DVec2,
    c: DVec2,
    d: DVec2,
    ab_endless: bool,
    cd_endless: bool,
) -> Option<DVec2> {
    let r = b - a;
    let s = d - c;
    let den = r.perp_dot(s);
    if den.abs() < 1e-12 {
        return None;
    }
    let t = (c - a).perp_dot(s) / den;
    let u = (c - a).perp_dot(r) / den;
    let inside = |v: f64| (-1e-9..=1.0 + 1e-9).contains(&v);
    // shared corners are already endpoints
    if (!ab_endless && !inside(t)) || (!cd_endless && !inside(u)) {
        return None;
    }
    let p = a + r * t;
    let corner = [a, b, c, d].iter().any(|q| q.distance(p) < 1e-6);
    (!corner).then_some(p)
}

/// A mesh's corners welded (flat-shaded meshes repeat them per face) and
/// its triangles over them, without slivers.
fn weld(mesh: &creabim_geom::mesh::TriMesh) -> (Vec<DVec3>, Vec<[u32; 3]>) {
    let key = |p: [f32; 3]| {
        (
            (p[0] * 1000.0).round() as i64,
            (p[1] * 1000.0).round() as i64,
            (p[2] * 1000.0).round() as i64,
        )
    };
    let mut ids: HashMap<(i64, i64, i64), u32> = HashMap::new();
    let mut pts: Vec<DVec3> = Vec::new();
    let mut welded = |p: [f32; 3]| -> u32 {
        *ids.entry(key(p)).or_insert_with(|| {
            pts.push(DVec3::new(p[0] as f64, p[1] as f64, p[2] as f64));
            pts.len() as u32 - 1
        })
    };
    let mut tris = Vec::new();
    for t in mesh.indices.chunks(3) {
        let v = [
            welded(mesh.positions[t[0] as usize]),
            welded(mesh.positions[t[1] as usize]),
            welded(mesh.positions[t[2] as usize]),
        ];
        if v[0] != v[1] && v[1] != v[2] && v[0] != v[2] {
            tris.push(v);
        }
    }
    (pts, tris)
}

/// Each triangle's edges keyed by their welded corners, low index first.
fn edge_map(tris: &[[u32; 3]]) -> HashMap<(u32, u32), Vec<usize>> {
    let mut edges: HashMap<(u32, u32), Vec<usize>> = HashMap::new();
    for (i, t) in tris.iter().enumerate() {
        for k in 0..3 {
            let (a, b) = (t[k], t[(k + 1) % 3]);
            edges.entry((a.min(b), a.max(b))).or_default().push(i);
        }
    }
    edges
}

fn tri_normal(pts: &[DVec3], t: &[u32; 3]) -> DVec3 {
    let (a, b, c) = (pts[t[0] as usize], pts[t[1] as usize], pts[t[2] as usize]);
    (b - a).cross(c - a).normalize_or_zero()
}

thread_local! {
    /// Feature edges by mesh content, kept while the meshes are in use.
    static EDGES: std::cell::RefCell<EdgeMemo> = Default::default();
}

/// A mesh's feature edges, shared.
pub type Edges = std::rc::Rc<Vec<(DVec3, DVec3)>>;
type Centres = std::rc::Rc<Vec<DVec3>>;

/// Most meshes remembered at once: past it (many edits with no 3D view
/// open, which drops the unused ones) all are forgotten.
const MESHES_KEPT: usize = 20_000;

#[derive(Default)]
struct EdgeMemo {
    /// Edges by mesh fingerprint, with the round each was last used in.
    edges: HashMap<u64, (Edges, u64)>,
    centres: HashMap<u64, (Centres, u64)>,
    round: u64,
}

/// A mesh told from any other by its corners and triangles (two numbers a
/// step, mixed as the FxHash and SplitMix hashes are: the whole house is
/// read on every edit).
fn fingerprint(mesh: &creabim_geom::mesh::TriMesh) -> u64 {
    let mut h = (mesh.positions.len() as u64) << 32 | mesh.indices.len() as u64;
    let mut mix = |a: u32, b: u32| {
        h ^= (a as u64) << 32 | b as u64;
        h = h.wrapping_mul(0xbf58_476d_1ce4_e5b9);
        h ^= h >> 29;
    };
    for t in mesh.indices.chunks(3) {
        mix(t[0], t.get(1).copied().unwrap_or(0));
        mix(t.get(2).copied().unwrap_or(0), 1);
    }
    for p in &mesh.positions {
        mix(p[0].to_bits(), p[1].to_bits());
        mix(p[2].to_bits(), 2);
    }
    h
}

/// Start a round of [`feature_edges_cached`] calls (one 3D rebuild):
/// edges not asked for in the round before are dropped.
pub fn begin_edge_round() {
    EDGES.with(|m| {
        let mut m = m.borrow_mut();
        let keep = m.round;
        m.edges.retain(|_, (_, used)| *used >= keep);
        // asked for only where the pointer snaps in 3D, not every round
        m.centres.retain(|_, (_, used)| *used + 20 >= keep);
        m.round += 1;
    });
}

/// [`feature_edges`], worked out once per mesh while the mesh stays the
/// same: a selection change or an edit to one element doesn't find the
/// edges of every other element again (32 ms for the starter house).
pub fn feature_edges_cached(mesh: &creabim_geom::mesh::TriMesh) -> Edges {
    let key = fingerprint(mesh);
    EDGES.with(|m| {
        let mut m = m.borrow_mut();
        let round = m.round;
        if let Some((e, used)) = m.edges.get_mut(&key) {
            *used = round;
            return e.clone();
        }
        let e = std::rc::Rc::new(feature_edges(mesh));
        if m.edges.len() >= MESHES_KEPT {
            m.edges.clear();
        }
        m.edges.insert(key, (e.clone(), round));
        e
    })
}

/// [`face_centres`], kept as [`feature_edges_cached`] keeps the edges.
fn face_centres_cached(mesh: &creabim_geom::mesh::TriMesh) -> Centres {
    let key = fingerprint(mesh);
    EDGES.with(|m| {
        let mut m = m.borrow_mut();
        let round = m.round;
        if let Some((c, used)) = m.centres.get_mut(&key) {
            *used = round;
            return c.clone();
        }
        let c = std::rc::Rc::new(face_centres(mesh));
        if m.centres.len() >= MESHES_KEPT {
            m.centres.clear();
        }
        m.centres.insert(key, (c.clone(), round));
        c
    })
}

/// The creases and open edges of a triangle mesh: where neighbouring faces
/// meet at more than about 20°, or where a face has no neighbour.
pub fn feature_edges(mesh: &creabim_geom::mesh::TriMesh) -> Vec<(DVec3, DVec3)> {
    let (pts, tris) = weld(mesh);
    let normals: Vec<DVec3> = tris.iter().map(|t| tri_normal(&pts, t)).collect();
    let mut out: Vec<(DVec3, DVec3)> = edge_map(&tris)
        .into_iter()
        .filter(|(_, ts)| {
            let n0 = normals[ts[0]];
            ts.len() == 1 || ts.iter().any(|t| normals[*t].dot(n0) < 0.94)
        })
        .map(|((a, b), _)| (pts[a as usize], pts[b as usize]))
        .collect();
    out.sort_by(|a, b| {
        (a.0.x, a.0.y, a.0.z)
            .partial_cmp(&(b.0.x, b.0.y, b.0.z))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    out
}

/// The centre of each flat face of a triangle mesh: triangles that share an
/// edge and lie in one plane make one face, and its centre is their
/// area-weighted middle.
pub fn face_centres(mesh: &creabim_geom::mesh::TriMesh) -> Vec<DVec3> {
    let (pts, tris) = weld(mesh);
    let normals: Vec<DVec3> = tris.iter().map(|t| tri_normal(&pts, t)).collect();
    let edges = edge_map(&tris);
    let mut seen = vec![false; tris.len()];
    let mut out = Vec::new();
    for start in 0..tris.len() {
        if seen[start] || normals[start] == DVec3::ZERO {
            continue;
        }
        let (n0, p0) = (normals[start], pts[tris[start][0] as usize]);
        let mut stack = vec![start];
        seen[start] = true;
        let (mut area, mut sum) = (0.0, DVec3::ZERO);
        while let Some(i) = stack.pop() {
            let t = tris[i];
            let (a, b, c) = (pts[t[0] as usize], pts[t[1] as usize], pts[t[2] as usize]);
            let w = (b - a).cross(c - a).length() / 2.0;
            area += w;
            sum += (a + b + c) / 3.0 * w;
            for k in 0..3 {
                let (u, v) = (t[k], t[(k + 1) % 3]);
                for &j in &edges[&(u.min(v), u.max(v))] {
                    let q = pts[tris[j][0] as usize];
                    if !seen[j] && normals[j].dot(n0) > 0.9999 && (q - p0).dot(n0).abs() < 1e-4 {
                        seen[j] = true;
                        stack.push(j);
                    }
                }
            }
        }
        if area > 1e-9 {
            out.push(sum / area);
        }
    }
    out
}

/// Draw the snap marker at `at`: a square for ends, a triangle for
/// midpoints, a cross for intersections, a right angle for perpendicular
/// feet, a circle for centres, a diamond for quadrants, a small circle on
/// edges. Axis snaps draw their axis from `from`.
pub fn draw(painter: &Painter, snap: Snap, at: Pos2, from: Option<Pos2>) {
    let Some(c) = marker(painter, snap, at, from) else {
        return;
    };
    // in the interface's language: "Koncový bod"; a held angle says its
    // degrees, as read on screen from where the line starts
    let held = match (snap.kind, from) {
        (SnapKind::AtAngle | SnapKind::AngleCross, Some(f)) if f.distance(at) > 1.0 => {
            let v = at - f;
            let a = (-v.y).atan2(v.x).to_degrees().rem_euclid(360.0);
            Some(format!("{}°", (a.round() as i64) % 360))
        }
        _ => None,
    };
    let label = match held {
        Some(a) if snap.kind == SnapKind::AngleCross => {
            format!("{a} · {}", crate::i18n::t("edge"))
        }
        Some(a) => a,
        None => crate::i18n::t(snap.kind.label()).to_string(),
    };
    if !label.is_empty() {
        painter.text(
            at + egui::vec2(10.0, 10.0),
            egui::Align2::LEFT_TOP,
            label,
            egui::FontId::proportional(12.0),
            c,
        );
    }
}

/// The marker of [`draw`] without its label; its colour, if it drew one.
fn marker(painter: &Painter, snap: Snap, at: Pos2, from: Option<Pos2>) -> Option<Color32> {
    let c = match snap.kind {
        SnapKind::Endpoint | SnapKind::Intersection => Color32::from_rgb(20, 150, 60),
        SnapKind::Midpoint | SnapKind::Division => Color32::from_rgb(20, 120, 200),
        SnapKind::Center | SnapKind::Quadrant => Color32::from_rgb(200, 120, 20),
        SnapKind::Perpendicular => Color32::from_rgb(160, 60, 180),
        SnapKind::OnEdge | SnapKind::Guide | SnapKind::OnGridLine => Color32::from_rgb(200, 40, 40),
        SnapKind::OnFace => Color32::from_rgb(40, 110, 200),
        SnapKind::AxisX => Color32::from_rgb(220, 50, 50),
        SnapKind::AxisY => Color32::from_rgb(40, 160, 60),
        SnapKind::Aligned | SnapKind::AlignedCross => TRACK,
        SnapKind::OnTempGuide | SnapKind::GuideCross => GUIDE,
        SnapKind::UnderlayFace | SnapKind::UnderlayCentre => Color32::from_rgb(20, 140, 150),
        SnapKind::AtAngle | SnapKind::AngleCross => ANGLE_INK,
        SnapKind::Grid => return None,
    };
    let s = Stroke::new(2.0, c);
    let r = 6.0;
    match snap.kind {
        SnapKind::Endpoint => {
            painter.rect_stroke(
                egui::Rect::from_center_size(at, egui::Vec2::splat(r * 2.0)),
                0.0,
                s,
                egui::StrokeKind::Middle,
            );
        }
        SnapKind::Division => {
            painter.line_segment([at + egui::vec2(0.0, -r), at + egui::vec2(0.0, r)], s);
            painter.circle_stroke(at, r * 0.55, s);
        }
        SnapKind::Midpoint => {
            painter.add(egui::Shape::closed_line(
                vec![
                    at + egui::vec2(0.0, -r),
                    at + egui::vec2(r, r * 0.8),
                    at + egui::vec2(-r, r * 0.8),
                ],
                s,
            ));
        }
        SnapKind::Center => {
            painter.circle_stroke(at, r, s);
            painter.circle_filled(at, 1.5, c);
        }
        SnapKind::Quadrant => {
            painter.add(egui::Shape::closed_line(
                vec![
                    at + egui::vec2(0.0, -r),
                    at + egui::vec2(r, 0.0),
                    at + egui::vec2(0.0, r),
                    at + egui::vec2(-r, 0.0),
                ],
                s,
            ));
        }
        SnapKind::Intersection => {
            painter.line_segment([at + egui::vec2(-r, -r), at + egui::vec2(r, r)], s);
            painter.line_segment([at + egui::vec2(-r, r), at + egui::vec2(r, -r)], s);
        }
        SnapKind::Perpendicular => {
            painter.line_segment([at + egui::vec2(-r, r), at + egui::vec2(r, r)], s);
            painter.line_segment([at + egui::vec2(-r, r), at + egui::vec2(-r, -r)], s);
            painter.line_segment([at + egui::vec2(-r, 0.0), at + egui::vec2(0.0, 0.0)], s);
            painter.line_segment([at + egui::vec2(0.0, 0.0), at + egui::vec2(0.0, r)], s);
        }
        SnapKind::OnEdge | SnapKind::Guide | SnapKind::OnGridLine => {
            painter.circle_stroke(at, r * 0.7, s);
        }
        // a small square lying in the face
        SnapKind::OnFace => {
            painter.rect_stroke(
                egui::Rect::from_center_size(at, egui::vec2(r * 1.4, r * 1.4)),
                1.0,
                s,
                egui::StrokeKind::Middle,
            );
        }
        SnapKind::Aligned | SnapKind::OnTempGuide => {
            painter.circle_filled(at, 3.0, c);
        }
        SnapKind::AlignedCross | SnapKind::GuideCross => {
            painter.line_segment([at + egui::vec2(-r, -r), at + egui::vec2(r, r)], s);
            painter.line_segment([at + egui::vec2(-r, r), at + egui::vec2(r, -r)], s);
            painter.circle_stroke(at, r * 0.75, Stroke::new(1.5, c));
        }
        SnapKind::AxisX | SnapKind::AxisY => {
            if let Some(f) = from {
                painter.add(egui::Shape::dashed_line(
                    &[f, at],
                    Stroke::new(1.5, c),
                    6.0,
                    4.0,
                ));
            }
            painter.circle_filled(at, 3.0, c);
        }
        // a face: a ring with a bar on one side; a centreline: a ring
        // with a line through its middle
        SnapKind::UnderlayFace => {
            painter.circle_stroke(at, r * 0.7, s);
            painter.line_segment([at + egui::vec2(-r, r), at + egui::vec2(r, r)], s);
        }
        SnapKind::UnderlayCentre => {
            painter.circle_stroke(at, r * 0.7, s);
            painter.line_segment(
                [
                    at + egui::vec2(-r * 1.4, 0.0),
                    at + egui::vec2(r * 1.4, 0.0),
                ],
                s,
            );
        }
        // the held line from where it starts, a dot on it, a ring where
        // it crosses an edge
        SnapKind::AtAngle | SnapKind::AngleCross => {
            if let Some(f) = from {
                let v = (at - f).normalized();
                painter.add(egui::Shape::dashed_line(
                    &[f, at + v * 24.0],
                    Stroke::new(1.5, c),
                    6.0,
                    4.0,
                ));
            }
            painter.circle_filled(at, 3.0, c);
            if snap.kind == SnapKind::AngleCross {
                painter.circle_stroke(at, r * 0.9, s);
            }
        }
        SnapKind::Grid => {}
    }
    Some(c)
}

/// The colour of the drawing angle's held line and its marker.
pub const ANGLE_INK: Color32 = Color32::from_rgb(132, 64, 200);

/// The colour of alignment tracking: its dashed lines, marker and label.
const TRACK: Color32 = Color32::from_rgb(214, 96, 20);

/// Draw a snap with the alignment it follows, if any: a dashed line from
/// each point it lines up with to the snapped point, a small cross on that
/// point, and the alignment's label instead of the snap's.
pub fn draw_tracked(
    painter: &Painter,
    project: &dyn Fn(DVec3) -> Option<Pos2>,
    snap: Snap,
    align: Option<Alignment>,
    at: Pos2,
    from: Option<Pos2>,
) {
    // (an axis from the start is one of the alignment's lines, drawn from it)
    let Some(align) = align else {
        return draw(painter, snap, at, from);
    };
    let line = Stroke::new(1.2, TRACK);
    for l in align.lines.iter().flatten() {
        if l.through == Through::Edge {
            continue;
        }
        let Some(a) = project(l.at) else { continue };
        // a little past the snapped point, so the line reads as running on
        let d = (at - a).normalized();
        painter.add(egui::Shape::dashed_line(
            &[a, at + d * 14.0],
            line,
            5.0,
            4.0,
        ));
        let k = 3.5;
        painter.line_segment([a + egui::vec2(-k, -k), a + egui::vec2(k, k)], line);
        painter.line_segment([a + egui::vec2(-k, k), a + egui::vec2(k, -k)], line);
    }
    marker(painter, snap, at, None);
    // the label says what it lines up with
    let label = align.label();
    let galley = painter.layout_no_wrap(label, egui::FontId::proportional(12.0), TRACK);
    // below right of the point, or left of it near the pane's right edge
    let clip = painter.clip_rect();
    let mut pos = at + egui::vec2(12.0, 10.0);
    if pos.x + galley.size().x > clip.right() - 4.0 {
        pos.x = at.x - 12.0 - galley.size().x;
    }
    if pos.y + galley.size().y > clip.bottom() - 4.0 {
        pos.y = at.y - 10.0 - galley.size().y;
    }
    let bg = egui::Rect::from_min_size(pos, galley.size()).expand(2.0);
    painter.rect_filled(bg, 3.0, Color32::from_rgba_unmultiplied(255, 255, 255, 200));
    painter.galley(pos, galley, TRACK);
}

// ---- temporary guide lines ---------------------------------------------------

/// A point or edge picked as a snap reference by resting the pointer on it
/// (ArchiCAD's snap references): guide lines run from it until it is
/// picked again or cleared, and where they cross snaps.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Reference {
    /// A corner, middle, centre or crossing, with the kind of snap it was.
    Point { p: DVec3, kind: SnapKind },
    /// A straight edge from `a` to `b`, or an arc about `arc`'s centre
    /// (with its radius) from `a` to `b`.
    Edge {
        a: DVec3,
        b: DVec3,
        arc: Option<(DVec3, f64)>,
    },
}

impl Reference {
    /// The same reference, near enough, for picking it again to drop it.
    pub fn same(&self, other: &Reference) -> bool {
        match (self, other) {
            (Reference::Point { p, .. }, Reference::Point { p: q, .. }) => p.distance(*q) < 1e-6,
            (Reference::Edge { a, b, .. }, Reference::Edge { a: c, b: d, .. }) => {
                (a.distance(*c) < 1e-6 && b.distance(*d) < 1e-6)
                    || (a.distance(*d) < 1e-6 && b.distance(*c) < 1e-6)
            }
            _ => false,
        }
    }
}

/// What a temporary guide is to the reference it comes from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum GuideKind {
    /// Along an edge, past its ends.
    Extension,
    /// Through the point a line starts from, parallel to an edge.
    Parallel,
    /// Square to an edge, through one of its ends or the start point.
    Perpendicular,
    Horizontal,
    Vertical,
    /// At this many degrees through a point.
    Angle(f64),
    /// Through an arc's or circle's centre.
    Radial,
    /// The whole circle an arc lies on, or one about a centre.
    Circle,
    /// From the start point, touching a circle.
    Tangent,
}

impl GuideKind {
    pub fn label(&self) -> String {
        match self {
            GuideKind::Extension => "Extension".into(),
            GuideKind::Parallel => "Parallel".into(),
            GuideKind::Perpendicular => "Perpendicular".into(),
            GuideKind::Horizontal => "Horizontal".into(),
            GuideKind::Vertical => "Vertical".into(),
            GuideKind::Angle(d) => format!("{d:.0}°"),
            GuideKind::Radial => "Radial".into(),
            GuideKind::Circle => "Concentric".into(),
            GuideKind::Tangent => "Tangent".into(),
        }
    }
}

/// The shape of a temporary guide, in the pane's drawing (z = 0).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum GuideShape {
    /// Endless through `p` along the unit direction `d`.
    Line {
        p: DVec2,
        d: DVec2,
    },
    Circle {
        c: DVec2,
        r: f64,
    },
}

/// A temporary guide line (or circle).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TempGuide {
    pub shape: GuideShape,
    pub kind: GuideKind,
    /// The point it runs from, marked where it is drawn.
    pub at: DVec2,
    /// The height of the plane it lies on, when drawn in 3D (on a level);
    /// None in plans and sections, at z = 0.
    pub z: Option<f64>,
    /// The edge a parallel guide runs parallel to, shown with it.
    pub src: Option<(DVec2, DVec2)>,
}

/// Lay `guides` on the plane at height `z`, to draw and snap to in 3D.
pub fn lift(guides: &mut [TempGuide], z: f64) {
    for g in guides {
        g.z = Some(z);
    }
}

impl GuideShape {
    /// The point of it nearest `q`.
    pub fn foot(&self, q: DVec2) -> DVec2 {
        match *self {
            GuideShape::Line { p, d } => p + d * (q - p).dot(d),
            GuideShape::Circle { c, r } => c + (q - c).normalize_or(DVec2::X) * r,
        }
    }

    /// How far the pointer at `cursor` is from it on screen.
    fn screen_distance(
        &self,
        cursor: Pos2,
        project: &dyn Fn(DVec3) -> Option<Pos2>,
        z: f64,
    ) -> Option<f32> {
        match *self {
            GuideShape::Line { p, d } => {
                let (a, b) = (project(p.extend(z))?, project((p + d).extend(z))?);
                let ab = b - a;
                let len = ab.length();
                (len > 1e-6).then(|| ((cursor - a).x * ab.y - (cursor - a).y * ab.x).abs() / len)
            }
            GuideShape::Circle { c, r } => {
                let sc = project(c.extend(z))?;
                let sr = (project((c + DVec2::X * r).extend(z))? - sc).length();
                Some(((cursor - sc).length() - sr).abs())
            }
        }
    }

    /// Where it meets another guide shape.
    fn cross(&self, other: &GuideShape) -> Vec<DVec2> {
        match (*self, *other) {
            (GuideShape::Line { p, d }, GuideShape::Line { p: q, d: e }) => {
                line_line(p, d, q, e).into_iter().collect()
            }
            (GuideShape::Line { p, d }, GuideShape::Circle { c, r })
            | (GuideShape::Circle { c, r }, GuideShape::Line { p, d }) => line_circle(p, d, c, r),
            (GuideShape::Circle { c, r }, GuideShape::Circle { c: k, r: s }) => {
                circle_circle(c, r, k, s)
            }
        }
    }
}

/// Where the endless lines through `p` along `d` and `q` along `e` cross.
fn line_line(p: DVec2, d: DVec2, q: DVec2, e: DVec2) -> Option<DVec2> {
    let den = d.perp_dot(e);
    if den.abs() < 1e-9 {
        return None;
    }
    Some(p + d * ((q - p).perp_dot(e) / den))
}

fn line_circle(p: DVec2, d: DVec2, c: DVec2, r: f64) -> Vec<DVec2> {
    let foot = p + d * (c - p).dot(d);
    let h2 = r * r - foot.distance_squared(c);
    if h2 < -1e-12 {
        return vec![];
    }
    let h = h2.max(0.0).sqrt();
    if h < 1e-9 {
        return vec![foot];
    }
    vec![foot - d * h, foot + d * h]
}

fn circle_circle(c: DVec2, r: f64, k: DVec2, s: f64) -> Vec<DVec2> {
    let dist = c.distance(k);
    if dist < 1e-9 || dist > r + s + 1e-9 || dist < (r - s).abs() - 1e-9 {
        return vec![];
    }
    let a = (r * r - s * s + dist * dist) / (2.0 * dist);
    let h = (r * r - a * a).max(0.0).sqrt();
    let u = (k - c) / dist;
    let m = c + u * a;
    if h < 1e-9 {
        return vec![m];
    }
    vec![m + u.perp() * h, m - u.perp() * h]
}

/// Most references kept at once; resting on another drops the oldest.
/// A guide crossing in reach: its distance, point, the guides through
/// it, the alignment it is on and the element it is on.
type CrossPick = (f32, DVec2, Vec<usize>, Option<Line>, Option<ElementId>);

pub const MAX_REFERENCES: usize = 8;

/// The temporary guides from `refs` (and from `from`, where the line being
/// drawn starts): along and square to each edge and parallel to it through
/// `from`; level, plumb and every `step` degrees through each point;
/// radial lines and circles about centres and arcs, and tangents to them
/// from `from`. A `step` of 0 (or 90) leaves out the angled guides.
pub fn temp_guides(refs: &[Reference], from: Option<DVec3>, step: f64) -> Vec<TempGuide> {
    let mut out: Vec<TempGuide> = vec![];
    let from = from.map(|f| f.truncate());
    let line = |out: &mut Vec<TempGuide>, p: DVec2, d: DVec2, kind: GuideKind, at: DVec2| {
        let Some(d) = d.try_normalize() else { return };
        // one guide per line, whatever made it first
        let dup = out.iter().any(|g| match g.shape {
            GuideShape::Line { p: q, d: e } => {
                d.perp_dot(e).abs() < 1e-9 && (p - q).perp_dot(e).abs() < 1e-6
            }
            _ => false,
        });
        if !dup {
            out.push(TempGuide {
                shape: GuideShape::Line { p, d },
                kind,
                at,
                z: None,
                src: None,
            });
        }
    };
    let circle = |out: &mut Vec<TempGuide>, c: DVec2, r: f64, at: DVec2| {
        if r < 1e-6 {
            return;
        }
        let dup = out.iter().any(|g| match g.shape {
            GuideShape::Circle { c: k, r: s } => k.distance(c) < 1e-6 && (r - s).abs() < 1e-6,
            _ => false,
        });
        if !dup {
            out.push(TempGuide {
                shape: GuideShape::Circle { c, r },
                kind: GuideKind::Circle,
                at,
                z: None,
                src: None,
            });
        }
    };
    // angles other than level and plumb, in degrees from 0 up to 180
    let angles: Vec<f64> = if step > 0.5 && step < 90.0 {
        let n = (180.0 / step).round() as usize;
        (1..n)
            .map(|i| i as f64 * step)
            .filter(|a| (a - 90.0).abs() > 1e-6 && *a < 180.0 - 1e-6)
            .collect()
    } else {
        vec![]
    };
    for r in refs {
        match *r {
            Reference::Point { p, kind } => {
                let p = p.truncate();
                line(&mut out, p, DVec2::X, GuideKind::Horizontal, p);
                line(&mut out, p, DVec2::Y, GuideKind::Vertical, p);
                // (calm: angles only from the start point, as Revit's)
                for a in angles.iter().filter(|_| classic()) {
                    let d = DVec2::from_angle(a.to_radians());
                    line(&mut out, p, d, GuideKind::Angle(*a), p);
                }
                if let (SnapKind::Center, Some(f)) = (kind, from) {
                    // radial guides about a centre: the circle through the
                    // start point and the line out through it
                    line(&mut out, p, f - p, GuideKind::Radial, p);
                    circle(&mut out, p, p.distance(f), p);
                }
            }
            Reference::Edge { a, b, arc: None } => {
                let (a, b) = (a.truncate(), b.truncate());
                let d = b - a;
                line(&mut out, a, d, GuideKind::Extension, a);
                line(&mut out, a, d.perp(), GuideKind::Perpendicular, a);
                line(&mut out, b, d.perp(), GuideKind::Perpendicular, b);
                if let Some(f) = from {
                    let n = out.len();
                    line(&mut out, f, d, GuideKind::Parallel, f);
                    if let Some(g) = out.get_mut(n) {
                        g.src = Some((a, b));
                    }
                    line(&mut out, f, d.perp(), GuideKind::Perpendicular, f);
                }
            }
            Reference::Edge {
                a,
                b,
                arc: Some((c, r)),
            } => {
                let (a, b, c) = (a.truncate(), b.truncate(), c.truncate());
                circle(&mut out, c, r, c);
                line(&mut out, c, a - c, GuideKind::Radial, c);
                line(&mut out, c, b - c, GuideKind::Radial, c);
                if let Some(f) = from {
                    line(&mut out, c, f - c, GuideKind::Radial, c);
                    // tangents from the start point, where it is outside
                    let dist = f.distance(c);
                    if dist > r + 1e-6 {
                        let base = (c - f).to_angle();
                        let half = (r / dist).asin();
                        for s in [-1.0, 1.0] {
                            let d = DVec2::from_angle(base + s * half);
                            line(&mut out, f, d, GuideKind::Tangent, f);
                        }
                    }
                }
            }
        }
    }
    // angled guides through the start point too: polar tracking
    if let Some(f) = from {
        for a in &angles {
            line(
                &mut out,
                f,
                DVec2::from_angle(a.to_radians()),
                GuideKind::Angle(*a),
                f,
            );
        }
    }
    out
}

/// Guides through `from` (where the line being drawn starts) parallel to
/// each of `edges`, those run over lately (George 2026-12-18: a helper
/// line parallel to a line or a wall's face the pointer went over), each
/// showing the edge it follows; none where a guide already runs that way
/// through `from`.
pub fn parallel_guides(out: &mut Vec<TempGuide>, edges: &[(DVec2, DVec2)], from: Option<DVec3>) {
    let Some(f) = from.map(|f| f.truncate()) else {
        return;
    };
    for &(a, b) in edges {
        let Some(d) = (b - a).try_normalize() else {
            continue;
        };
        let dup = out.iter_mut().find(|g| match g.shape {
            GuideShape::Line { p, d: e } => {
                d.perp_dot(e).abs() < 1e-9 && (f - p).perp_dot(e).abs() < 1e-6
            }
            _ => false,
        });
        match dup {
            // the edge it runs along shown with it, whatever made it
            Some(g) => {
                if g.src.is_none() && g.kind == GuideKind::Parallel {
                    g.src = Some((a, b));
                }
            }
            None => out.push(TempGuide {
                shape: GuideShape::Line { p: f, d },
                kind: GuideKind::Parallel,
                at: f,
                z: None,
                src: Some((a, b)),
            }),
        }
    }
}

/// A snap with what it follows: an alignment, and the temporary guides
/// (by their place in the list given) it lies on.
#[derive(Clone, Debug, PartialEq)]
pub struct Guided {
    pub snap: Snap,
    pub align: Option<Alignment>,
    pub guides: Vec<usize>,
}

impl Guided {
    fn plain(snap: Snap, align: Option<Alignment>) -> Self {
        Self {
            snap,
            align,
            guides: vec![],
        }
    }
}

/// The colour of temporary guides and the references they come from.
pub const GUIDE: Color32 = Color32::from_rgb(36, 118, 222);

/// Draw the references: a ring on each point, a band along each edge.
pub fn draw_references(
    painter: &Painter,
    project: &dyn Fn(DVec3) -> Option<Pos2>,
    refs: &[Reference],
) {
    let calm = !classic();
    let band = if calm {
        Stroke::new(2.0, GUIDE.gamma_multiply(0.3))
    } else {
        Stroke::new(5.0, GUIDE.gamma_multiply(0.35))
    };
    for r in refs {
        match *r {
            // calm: a small plus on a point picked up, as Revit's
            Reference::Point { p, .. } if calm => {
                if let Some(s) = project(p) {
                    let k = 4.0;
                    let st = Stroke::new(1.2, GUIDE.gamma_multiply(0.8));
                    painter.line_segment([s + egui::vec2(-k, 0.0), s + egui::vec2(k, 0.0)], st);
                    painter.line_segment([s + egui::vec2(0.0, -k), s + egui::vec2(0.0, k)], st);
                }
            }
            Reference::Point { p, .. } => {
                if let Some(s) = project(p) {
                    painter.circle_stroke(s, 7.0, Stroke::new(1.5, GUIDE));
                    painter.circle_filled(s, 2.0, GUIDE);
                }
            }
            Reference::Edge { a, b, arc } => {
                let pts: Vec<Pos2> = match arc {
                    Some((c, rad)) => {
                        let (t0, t1) =
                            ((a - c).truncate().to_angle(), (b - c).truncate().to_angle());
                        let mut sweep = (t1 - t0).rem_euclid(std::f64::consts::TAU);
                        if sweep < 1e-9 {
                            sweep = std::f64::consts::TAU;
                        }
                        (0..=32)
                            .filter_map(|i| {
                                let t = t0 + sweep * i as f64 / 32.0;
                                project(c + DVec2::from_angle(t).extend(0.0) * rad)
                            })
                            .collect()
                    }
                    None => [a, b].iter().filter_map(|p| project(*p)).collect(),
                };
                painter.add(egui::Shape::line(pts, band));
            }
        }
    }
}

/// A dashed line through `pts`, cut to what the painter shows (MU37: a
/// guide drawn ±10 km at a close zoom made millions of dashes a frame, the
/// Profile view lagged, then ran out of memory).
pub fn dashed_clipped(painter: &Painter, pts: &[Pos2], stroke: Stroke, dash: f32, gap: f32) {
    let r = painter.clip_rect().expand(8.0);
    for w in pts.windows(2) {
        if let Some((a, b)) = clip_segment(w[0], w[1], r) {
            painter.add(egui::Shape::dashed_line(&[a, b], stroke, dash, gap));
        }
    }
}

/// The part of `a`–`b` inside `r` (Liang–Barsky), if any.
pub fn clip_segment(a: Pos2, b: Pos2, r: egui::Rect) -> Option<(Pos2, Pos2)> {
    if !(a.x.is_finite() && a.y.is_finite() && b.x.is_finite() && b.y.is_finite()) {
        return None;
    }
    let d = b - a;
    let (mut t0, mut t1) = (0.0f32, 1.0f32);
    for (p, q) in [
        (-d.x, a.x - r.left()),
        (d.x, r.right() - a.x),
        (-d.y, a.y - r.top()),
        (d.y, r.bottom() - a.y),
    ] {
        if p == 0.0 {
            if q < 0.0 {
                return None;
            }
        } else {
            let t = q / p;
            if p < 0.0 {
                t0 = t0.max(t);
            } else {
                t1 = t1.min(t);
            }
        }
    }
    (t0 <= t1).then(|| (a + d * t0, a + d * t1))
}

/// Draw temporary guides dashed across the pane: faint, or stronger with
/// their names for those in `active` (the ones the snap follows).
pub fn draw_guides(
    painter: &Painter,
    project: &dyn Fn(DVec3) -> Option<Pos2>,
    guides: &[TempGuide],
    active: &[usize],
) {
    // calm: no guide but those a snap follows, and draw_guided draws them
    // from where they run to the snap
    if !classic() {
        return;
    }
    let clip = painter.clip_rect();
    let reach = clip.width().max(clip.height()) * 2.0;
    for (i, g) in guides.iter().enumerate() {
        let on = active.contains(&i);
        let stroke = if on {
            Stroke::new(1.3, GUIDE)
        } else {
            Stroke::new(1.0, GUIDE.gamma_multiply(0.45))
        };
        let z = g.z.unwrap_or(0.0);
        match g.shape {
            // in 3D a guide runs to the horizon: along it, as far as it is
            // seen in front of the camera
            GuideShape::Line { p, d } if g.z.is_some() => {
                let pts: Vec<Pos2> = (-400..=400)
                    .filter_map(|k| project((p + d * (k as f64 * 0.5)).extend(z)))
                    .filter(|s| s.x.is_finite() && s.y.is_finite())
                    .collect();
                if pts.len() >= 2 {
                    dashed_clipped(painter, &pts, stroke, 6.0, 5.0);
                }
            }
            GuideShape::Line { p, d } => {
                let (Some(a), Some(b)) = (project(p.extend(z)), project((p + d).extend(z))) else {
                    continue;
                };
                let u = (b - a).normalized();
                if !u.x.is_finite() {
                    continue;
                }
                painter.add(egui::Shape::dashed_line(
                    &[a - u * reach, a + u * reach],
                    stroke,
                    6.0,
                    5.0,
                ));
            }
            GuideShape::Circle { c, r } => {
                let pts: Vec<Pos2> = (0..=96)
                    .filter_map(|k| {
                        let t = k as f64 / 96.0 * std::f64::consts::TAU;
                        project((c + DVec2::from_angle(t) * r).extend(z))
                    })
                    .collect();
                painter.add(egui::Shape::dashed_line(&pts, stroke, 6.0, 5.0));
            }
        }
        if on {
            if let Some(s) = project(g.at.extend(z)) {
                let k = 3.5;
                painter.line_segment([s + egui::vec2(-k, -k), s + egui::vec2(k, k)], stroke);
                painter.line_segment([s + egui::vec2(-k, k), s + egui::vec2(k, -k)], stroke);
            }
        }
    }
}

/// The calm display's guides a snap follows: a dashed line from the point
/// each runs from to the snap, a little past it, with a small cross on
/// that point; a circle whole.
fn followed(
    painter: &Painter,
    project: &dyn Fn(DVec3) -> Option<Pos2>,
    hit: &Guided,
    guides: &[TempGuide],
    at: Pos2,
) {
    let stroke = Stroke::new(1.3, GUIDE);
    for g in hit.guides.iter().filter_map(|i| guides.get(*i)) {
        let z = g.z.unwrap_or(0.0);
        match g.shape {
            GuideShape::Line { .. } => {
                let Some(a) = project(g.at.extend(z)) else {
                    continue;
                };
                let d = (at - a).normalized();
                if !d.x.is_finite() || a.distance(at) < 1.0 {
                    continue;
                }
                painter.add(egui::Shape::dashed_line(
                    &[a, at + d * 14.0],
                    stroke,
                    6.0,
                    5.0,
                ));
                let k = 3.5;
                painter.line_segment([a + egui::vec2(-k, -k), a + egui::vec2(k, k)], stroke);
                painter.line_segment([a + egui::vec2(-k, k), a + egui::vec2(k, -k)], stroke);
            }
            GuideShape::Circle { c, r } => {
                let pts: Vec<Pos2> = (0..=96)
                    .filter_map(|k| {
                        let t = k as f64 / 96.0 * std::f64::consts::TAU;
                        project((c + DVec2::from_angle(t) * r).extend(z))
                    })
                    .collect();
                dashed_clipped(painter, &pts, stroke, 6.0, 5.0);
            }
        }
    }
}

/// Draw a snap on temporary guides: the marker, and a label naming the
/// guides it is on ("Extension · Perpendicular").
pub fn draw_guided(
    painter: &Painter,
    project: &dyn Fn(DVec3) -> Option<Pos2>,
    hit: &Guided,
    guides: &[TempGuide],
    from: Option<Pos2>,
) {
    let Some(at) = project(hit.snap.p) else {
        return;
    };
    if hit.guides.is_empty() {
        return draw_tracked(painter, project, hit.snap, hit.align, at, from);
    }
    if !classic() {
        followed(painter, project, hit, guides, at);
    }
    // a parallel guide's edge: a band along it, and two short strokes
    // across both it and the line, as drawings mark parallels
    for g in hit.guides.iter().filter_map(|i| guides.get(*i)) {
        let Some((a, b)) = g.src else { continue };
        let z = g.z.unwrap_or(0.0);
        let (Some(sa), Some(sb)) = (project(a.extend(z)), project(b.extend(z))) else {
            continue;
        };
        painter.line_segment([sa, sb], Stroke::new(4.0, GUIDE.gamma_multiply(0.35)));
        let u = (sb - sa).normalized();
        if !u.x.is_finite() {
            continue;
        }
        let n = egui::vec2(-u.y, u.x);
        let ticks = |m: Pos2| {
            for k in [-2.5f32, 2.5] {
                let c = m + u * k;
                painter.line_segment(
                    [c - n * 5.0 + u * 2.0, c + n * 5.0 - u * 2.0],
                    Stroke::new(1.3, GUIDE),
                );
            }
        };
        ticks(sa + (sb - sa) * 0.5);
        if let Some(s0) = project(g.at.extend(z)) {
            let mid = s0 + (at - s0) * 0.5;
            if s0.distance(at) > 30.0 {
                ticks(mid);
            }
        }
    }
    let c = marker(painter, hit.snap, at, None).unwrap_or(GUIDE);
    let mut parts: Vec<String> = hit
        .guides
        .iter()
        .filter_map(|i| guides.get(*i))
        .map(|g| crate::i18n::t(&g.kind.label()).to_string())
        .collect();
    if let Some(a) = hit.align {
        parts.push(a.label().to_lowercase());
    }
    if hit.snap.kind == SnapKind::GuideCross && hit.snap.host.is_some() && parts.len() < 2 {
        parts.push("edge".into());
    }
    let label = parts.join(" · ");
    let galley = painter.layout_no_wrap(label, egui::FontId::proportional(12.0), c);
    let clip = painter.clip_rect();
    let mut pos = at + egui::vec2(12.0, 10.0);
    if pos.x + galley.size().x > clip.right() - 4.0 {
        pos.x = at.x - 12.0 - galley.size().x;
    }
    if pos.y + galley.size().y > clip.bottom() - 4.0 {
        pos.y = at.y - 10.0 - galley.size().y;
    }
    let bg = egui::Rect::from_min_size(pos, galley.size()).expand(2.0);
    painter.rect_filled(bg, 3.0, Color32::from_rgba_unmultiplied(255, 255, 255, 210));
    painter.galley(pos, galley, c);
}

#[cfg(test)]
mod tests {
    use super::*;
    use creabim_core::{EditMesh, Element, ElementKind, FreeMesh, Transaction};

    fn flat(p: DVec3) -> Option<Pos2> {
        Some(Pos2::new((p.x * 100.0) as f32, (-p.y * 100.0) as f32))
    }

    fn at(x: f64, y: f64) -> Pos2 {
        flat(DVec3::new(x, y, 0.0)).unwrap()
    }

    const ALL: SnapSettings = SnapSettings::ALL;

    /// A large drawing (a map's contours and cadastre: 60 000 lines, past
    /// the 20 000 snapped to before) snaps everywhere, and so does a
    /// small one put in after it.
    #[test]
    fn a_large_drawing_snaps_near_the_pointer_and_so_does_the_next() {
        let mut big = vec![];
        for i in 0..300 {
            for j in 0..200 {
                let p = DVec2::new(i as f64 * 0.5, j as f64 * 0.5);
                big.push(vec![p, p + DVec2::new(0.4, 0.0)]);
            }
        }
        let small = vec![vec![DVec2::new(500.0, 500.0), DVec2::new(510.0, 500.0)]];
        let (a, b) = (ElementId::new(), ElementId::new());
        let mut s = Snapper::new();
        s.add_drawing(std::sync::Arc::new(LineIndex::new(&big, &[])), a);
        s.add_drawing(
            std::sync::Arc::new(LineIndex::new(&small, &[DVec2::new(505.0, 503.0)])),
            b,
        );
        let snap = |s: &mut Snapper, x: f64, y: f64| {
            s.focus(DVec2::new(x, y), 0.1);
            s.snap(&ALL, at(x, y), &flat, None, Some(DVec3::new(x, y, 0.0)))
        };
        // the end of the very last line of the large one
        let p = snap(&mut s, 149.92, 99.52).unwrap();
        assert!(
            p.p.distance(DVec3::new(149.9, 99.5, 0.0)) < 1e-9,
            "{:?}",
            p.p
        );
        assert_eq!(p.host, Some(a));
        // the small one's end, and its survey point
        let p = snap(&mut s, 510.03, 500.02).unwrap();
        assert!(p.p.distance(DVec3::new(510.0, 500.0, 0.0)) < 1e-9);
        assert_eq!(p.host, Some(b));
        let p = snap(&mut s, 505.02, 503.03).unwrap();
        assert!(p.p.distance(DVec3::new(505.0, 503.0, 0.0)) < 1e-9);
        // only what is near the pointer is kept in
        assert!(s.segments.len() < 100, "{}", s.segments.len());
        // hidden while it is picked
        s.hide(&[b]);
        assert!(snap(&mut s, 510.03, 500.02).is_none_or(|p| p.host != Some(b)));
    }

    /// The calm guides (the default): angled guides run only from the start
    /// point, not from every point rested on; level and plumb ones do.
    #[test]
    fn calm_guides_angle_only_from_the_start() {
        assert!(!classic());
        let refs = [Reference::Point {
            p: DVec3::new(5.0, 5.0, 0.0),
            kind: SnapKind::Endpoint,
        }];
        let g = temp_guides(&refs, Some(DVec3::ZERO), 45.0);
        let angled: Vec<DVec2> = g
            .iter()
            .filter(|g| matches!(g.kind, GuideKind::Angle(_)))
            .map(|g| g.at)
            .collect();
        assert!(!angled.is_empty());
        assert!(angled.iter().all(|a| a.length() < 1e-9), "{angled:?}");
        let level = |k: GuideKind| {
            g.iter()
                .any(|x| x.kind == k && x.at == DVec2::new(5.0, 5.0))
        };
        assert!(level(GuideKind::Horizontal) && level(GuideKind::Vertical));
        assert_eq!(max_references(), CALM_REFERENCES);
    }

    #[test]
    fn a_drawing_is_picked_by_its_lines() {
        let ix = LineIndex::new(&[vec![DVec2::ZERO, DVec2::new(100.0, 0.0)]], &[]);
        assert!(ix.touches(DVec2::new(50.0, 0.05), 0.1));
        assert!(!ix.touches(DVec2::new(50.0, 1.0), 0.1));
    }

    #[test]
    fn corners_beat_edges_and_midpoints_are_found() {
        let mut s = Snapper::new();
        s.add_segment(DVec3::ZERO, DVec3::new(4.0, 0.0, 0.0), Source::Edge, None);
        s.add_segment(
            DVec3::new(2.0, -1.0, 0.0),
            DVec3::new(2.0, 1.0, 0.0),
            Source::Edge,
            None,
        );
        s.add_intersections();
        let hit = s.snap(&ALL, at(0.03, 0.02), &flat, None, None).unwrap();
        assert_eq!(hit.kind, SnapKind::Endpoint);
        let hit = s.snap(&ALL, at(2.02, 0.03), &flat, None, None).unwrap();
        assert_eq!(hit.kind, SnapKind::Intersection);
        let hit = s.snap(&ALL, at(3.0, 0.04), &flat, None, None).unwrap();
        assert_eq!(hit.kind, SnapKind::OnEdge);
        assert!((hit.p.y).abs() < 1e-9);
    }

    #[test]
    fn arcs_snap_to_their_ends_middle_centre_and_quadrants() {
        let items = [PlanItem::Arc {
            id: ElementId::new(),
            pen: creabim_geom::plan::Pen::Symbol,
            center: DVec2::ZERO,
            radius: 2.0,
            start: 0.0,
            end: std::f64::consts::PI,
        }];
        let s = Snapper::from_drawing(&items, &[]);
        let hit = s.snap(&ALL, at(0.02, 0.01), &flat, None, None).unwrap();
        assert_eq!(hit.kind, SnapKind::Center);
        assert_eq!(hit.host, Some(items[0].id()));
        let hit = s.snap(&ALL, at(0.01, 2.02), &flat, None, None).unwrap();
        assert_eq!(hit.kind, SnapKind::Midpoint);
        // with midpoints off the top is still a quadrant
        let quads = SnapSettings {
            midpoint: false,
            ..ALL
        };
        let hit = s.snap(&quads, at(0.01, 2.02), &flat, None, None).unwrap();
        assert_eq!(hit.kind, SnapKind::Quadrant);
        // between pieces it is on the edge, not at a piece's end
        let a = 0.3f64;
        let hit = s
            .snap(&ALL, at(2.0 * a.cos(), 2.0 * a.sin()), &flat, None, None)
            .unwrap();
        assert_eq!(hit.kind, SnapKind::OnEdge);
        assert!((hit.p.length() - 2.0).abs() < 0.01);
    }

    #[test]
    fn a_line_snaps_square_to_the_axis_it_started_from() {
        let s = Snapper::new();
        let from = DVec3::new(1.0, 1.0, 0.0);
        let free = DVec3::new(3.013, 1.03, 0.0);
        // free by default: on the axis, at the length the pointer gives
        let hit = s
            .snap(&ALL, flat(free).unwrap(), &flat, Some(from), Some(free))
            .unwrap();
        assert_eq!(hit.kind, SnapKind::AxisX);
        assert!((hit.p.y - 1.0).abs() < 1e-9 && (hit.p.x - 3.013).abs() < 1e-9);
        // with grid snap on, the length rounds to its spacing
        let grid = SnapSettings {
            increment: true,
            ..ALL
        };
        let hit = s
            .snap(&grid, flat(free).unwrap(), &flat, Some(from), Some(free))
            .unwrap();
        assert_eq!(hit.kind, SnapKind::AxisX);
        assert!((hit.p.y - 1.0).abs() < 1e-9 && (hit.p.x - 3.0).abs() < 1e-9);
        // without axis tracking it is the free point on the grid
        let no_axis = SnapSettings {
            axis: false,
            ..grid
        };
        let hit = s
            .snap(&no_axis, flat(free).unwrap(), &flat, Some(from), Some(free))
            .unwrap();
        assert_eq!(hit.kind, SnapKind::Grid);
        assert!((hit.p.x - 3.0).abs() < 1e-9 && (hit.p.y - 1.05).abs() < 1e-9);
    }

    #[test]
    fn the_drawing_angle_holds_a_line_to_its_steps() {
        // a main pipe along y = 2, a branch drawn from (0, 0)
        let mut s = Snapper::new();
        s.add_segment(
            DVec3::new(-5.0, 2.0, 0.0),
            DVec3::new(5.0, 2.0, 0.0),
            Source::Edge,
            None,
        );
        let from = DVec3::ZERO;
        let go = |s: &Snapper, free: DVec3| {
            s.snap(&ALL, flat(free).unwrap(), &flat, Some(from), Some(free))
                .unwrap()
        };
        set_current_angle(45.0);
        // the pointer at 40°: on the 45° line, as long as the pointer gives
        let free = DVec3::new(40f64.to_radians().cos(), 40f64.to_radians().sin(), 0.0);
        let hit = go(&s, free);
        assert_eq!(hit.kind, SnapKind::AtAngle);
        assert!((hit.p.y - hit.p.x).abs() < 1e-9, "{:?}", hit.p);
        assert!((hit.p.length() - 5f64.to_radians().cos()).abs() < 1e-9);
        // near the main pipe: where the 45° line crosses it
        let hit = go(&s, DVec3::new(1.9, 2.03, 0.0));
        assert_eq!(hit.kind, SnapKind::AngleCross);
        assert!(
            (hit.p - DVec3::new(2.0, 2.0, 0.0)).length() < 1e-9,
            "{:?}",
            hit.p
        );
        // level stays the X axis from the start
        let hit = go(&s, DVec3::new(1.5, 0.02, 0.0));
        assert_eq!(hit.kind, SnapKind::AxisX);
        // 15°: the pointer at 33° goes to 30°
        set_current_angle(15.0);
        let a = 33f64.to_radians();
        let hit = go(&s, DVec3::new(a.cos(), a.sin(), 0.0));
        assert_eq!(hit.kind, SnapKind::AtAngle);
        let got = hit.p.y.atan2(hit.p.x).to_degrees();
        assert!((got - 30.0).abs() < 1e-9, "{got}");
        // an end caught still wins
        s.add_segment(
            DVec3::new(1.0, 0.7, 0.0),
            DVec3::new(1.0, 1.2, 0.0),
            Source::Edge,
            None,
        );
        let hit = go(&s, DVec3::new(1.01, 0.71, 0.0));
        assert_eq!(hit.kind, SnapKind::Endpoint);
        // off again: free
        set_current_angle(0.0);
        let hit = go(&s, DVec3::new(a.cos() * 0.5, a.sin() * 0.5, 0.0));
        assert_ne!(hit.kind, SnapKind::AtAngle);
        assert_eq!(angle_label(0.0), "Off");
        assert_eq!(angle_label(15.0), "15°");
    }

    #[test]
    fn the_closing_corner_lines_up_with_the_start_and_the_last_point() {
        // an outline begun at (0, 0), now at (4, 3): the pointer near (4, 0)
        let s = Snapper::new();
        let shape = [DVec3::ZERO, DVec3::new(2.0, 3.0, 0.0)];
        let from = DVec3::new(4.0, 3.0, 0.0);
        let mut pts = shape.to_vec();
        pts.push(from);
        let track = track_points(&pts, &[]);
        let free = DVec3::new(4.03, 0.04, 0.0);
        let (hit, align) = s
            .snap_tracked(
                &ALL,
                flat(free).unwrap(),
                &flat,
                Some(from),
                &track,
                Some(free),
            )
            .unwrap();
        assert_eq!(hit.kind, SnapKind::AlignedCross);
        assert!(hit.p.distance(DVec3::new(4.0, 0.0, 0.0)) < 1e-9);
        let label = align.unwrap().label();
        assert!(
            label.contains("Y axis") && label.contains("start"),
            "{label}"
        );
        // further up the Y axis only the axis holds it
        let free = DVec3::new(4.02, 1.51, 0.0);
        let (hit, _) = s
            .snap_tracked(
                &ALL,
                flat(free).unwrap(),
                &flat,
                Some(from),
                &track,
                Some(free),
            )
            .unwrap();
        assert_eq!(hit.kind, SnapKind::AxisY);
        // in line with an earlier point, away from the axes
        let free = DVec3::new(2.04, -1.33, 0.0);
        let (hit, align) = s
            .snap_tracked(
                &ALL,
                flat(free).unwrap(),
                &flat,
                Some(from),
                &track,
                Some(free),
            )
            .unwrap();
        assert_eq!(hit.kind, SnapKind::Aligned);
        assert!((hit.p.x - 2.0).abs() < 1e-9);
        assert!(align.unwrap().label().contains("point 2"));
        // the tracking switch turns it off, leaving the free point
        let off = SnapSettings {
            tracking: false,
            ..ALL
        };
        let (hit, align) = s
            .snap_tracked(
                &off,
                flat(free).unwrap(),
                &flat,
                Some(from),
                &track,
                Some(free),
            )
            .unwrap();
        assert_eq!(hit.kind, SnapKind::Grid);
        assert!(align.is_none());
    }

    #[test]
    fn an_alignment_crossing_an_edge_snaps_where_it_crosses() {
        let mut s = Snapper::new();
        // a wall face along y = 5 from x 0 to 10
        s.add_segment(
            DVec3::new(0.0, 5.0, 0.0),
            DVec3::new(10.0, 5.0, 0.0),
            Source::Edge,
            None,
        );
        let track = track_points(&[DVec3::new(3.0, 0.0, 0.0)], &[]);
        let from = DVec3::new(8.0, 1.0, 0.0);
        let free = DVec3::new(3.04, 5.02, 0.0);
        let (hit, _) = s
            .snap_tracked(
                &ALL,
                flat(free).unwrap(),
                &flat,
                Some(from),
                &track,
                Some(free),
            )
            .unwrap();
        assert_eq!(hit.kind, SnapKind::AlignedCross);
        assert!(hit.p.distance(DVec3::new(3.0, 5.0, 0.0)) < 1e-9);
        // point snaps still come first
        let free = DVec3::new(0.03, 5.02, 0.0);
        let hit = s
            .snap_tracked(
                &ALL,
                flat(free).unwrap(),
                &flat,
                Some(from),
                &track,
                Some(free),
            )
            .unwrap()
            .0;
        assert_eq!(hit.kind, SnapKind::Endpoint);
    }

    /// A model with one 2 × 4 m mass whose corners are at x 19..21, y 3..7.
    fn mass_model() -> (creabim_core::Model, ElementId, ElementId) {
        let mut model = creabim_core::sample::sample_house();
        let level = model
            .levels()
            .find(|(_, l)| l.elevation == 0.0)
            .unwrap()
            .0
            .id;
        let mass = Element::new(
            "Mass",
            ElementKind::FreeMesh(FreeMesh::new(
                Some(level),
                DVec3::new(20.0, 5.0, 0.0),
                EditMesh::cuboid(DVec3::new(2.0, 4.0, 3.0)),
            )),
        );
        let id = mass.id;
        Transaction::new("Add mass")
            .insert(mass)
            .apply(&mut model)
            .unwrap();
        let plan = model
            .iter()
            .find(|e| match &e.kind {
                ElementKind::View(v) => {
                    matches!(v.kind, creabim_core::ViewKind::Plan { level: l, .. } if l == level)
                }
                _ => false,
            })
            .unwrap()
            .id;
        (model, id, plan)
    }

    #[test]
    fn a_plan_over_an_underlay_snaps_to_its_faces_and_centrelines() {
        let mut model = creabim_core::sample::sample_house();
        let mut levels: Vec<_> = model.levels().map(|(e, l)| (e.id, l.elevation)).collect();
        levels.sort_by(|a, b| a.1.total_cmp(&b.1));
        let (ground, first) = (levels[0].0, levels[1].0);
        let wall = Element::new(
            "Far wall",
            ElementKind::Wall(creabim_core::Wall::new(
                ground,
                DVec2::new(50.0, 0.0),
                DVec2::new(55.0, 0.0),
                0.3,
                2.7,
            )),
        );
        let mut tx = Transaction::new("Add").insert(wall);
        let plan = model
            .iter()
            .find(|e| {
                matches!(&e.kind, ElementKind::View(v)
                    if matches!(v.kind, creabim_core::ViewKind::Plan { level, .. } if level == first))
            })
            .unwrap()
            .clone();
        let mut traced = plan.clone();
        if let ElementKind::View(v) = &mut traced.kind {
            v.underlay = creabim_core::Underlay::Below;
        }
        tx = tx.replace(plan.clone(), traced);
        tx.apply(&mut model).unwrap();
        let drawing = creabim_geom::section::view_drawing(&model, plan.id).unwrap();
        let mut s = Snapper::from_drawing(&drawing.items, &[]);
        s.add_underlay_centres(&model, plan.id);
        let face = s.snap(&ALL, at(52.3, 0.16), &flat, None, None).unwrap();
        assert_eq!(face.kind, SnapKind::UnderlayFace);
        assert!((face.p.y - 0.15).abs() < 1e-9);
        let centre = s.snap(&ALL, at(52.3, 0.01), &flat, None, None).unwrap();
        assert_eq!(centre.kind, SnapKind::UnderlayCentre);
        assert!(centre.p.y.abs() < 1e-9);
        assert_eq!(centre.kind.label(), "Underlay centreline");
    }

    #[test]
    fn a_mass_corner_snaps_in_a_plan() {
        let (model, mass, plan) = mass_model();
        let drawing = creabim_geom::section::view_drawing(&model, plan).unwrap();
        let s = Snapper::from_drawing(&drawing.items, &[]);
        let hit = s.snap(&ALL, at(21.03, 7.02), &flat, None, None).unwrap();
        assert_eq!(hit.kind, SnapKind::Endpoint);
        assert!(hit.p.truncate().distance(DVec2::new(21.0, 7.0)) < 1e-9);
        assert_eq!(hit.host, Some(mass));
        // the middle of its long side
        let hit = s.snap(&ALL, at(21.02, 5.01), &flat, None, None).unwrap();
        assert_eq!(hit.kind, SnapKind::Midpoint);
        // a mass being dragged doesn't snap to itself
        let s = Snapper::from_drawing(&drawing.items, &[mass]);
        let hit = s.snap(&ALL, at(21.03, 7.02), &flat, None, None);
        assert!(hit.is_none_or(|h| h.host != Some(mass)));
    }

    #[test]
    fn turning_endpoints_off_keeps_midpoints() {
        let mut s = Snapper::new();
        s.add_segment(DVec3::ZERO, DVec3::new(2.0, 0.0, 0.0), Source::Edge, None);
        let no_ends = SnapSettings {
            endpoint: false,
            ..ALL
        };
        // near the end: on the edge, not the end
        let hit = s.snap(&no_ends, at(0.02, 0.03), &flat, None, None).unwrap();
        assert_ne!(hit.kind, SnapKind::Endpoint);
        // the middle still snaps
        let hit = s.snap(&no_ends, at(1.02, 0.03), &flat, None, None).unwrap();
        assert_eq!(hit.kind, SnapKind::Midpoint);
        assert!(hit.p.distance(DVec3::new(1.0, 0.0, 0.0)) < 1e-9);
        // and with edges off too, nothing but the free point is left
        let bare = SnapSettings {
            nearest: false,
            ..no_ends
        };
        let hit = s.snap(&bare, at(0.02, 0.03), &flat, None, None);
        assert!(hit.is_none());
    }

    #[test]
    fn master_off_gives_no_snap() {
        let mut s = Snapper::new();
        s.add_segment(DVec3::ZERO, DVec3::new(2.0, 0.0, 0.0), Source::Edge, None);
        let off = SnapSettings { on: false, ..ALL };
        let free = DVec3::new(0.013, 0.021, 0.0);
        assert!(s
            .snap(&off, flat(free).unwrap(), &flat, None, None)
            .is_none());
        let hit = s
            .snap(&off, flat(free).unwrap(), &flat, None, Some(free))
            .unwrap();
        assert_eq!(hit.kind, SnapKind::Grid);
        assert_eq!(hit.p, free, "not even rounded");
        // holding Alt is the same as the switch being off
        assert_eq!(ALL.live(true), off);
        assert_eq!(ALL.live(false), ALL);
    }

    #[test]
    fn grid_lines_snap_and_cross_and_can_be_turned_off() {
        let id = ElementId::new();
        let line = |a: DVec2, b: DVec2, pen| PlanItem::Line { id, pen, a, b };
        use creabim_geom::plan::Pen;
        let items = [
            line(DVec2::new(0.0, -5.0), DVec2::new(0.0, 5.0), Pen::Grid),
            line(DVec2::new(-5.0, 2.0), DVec2::new(7.0, 2.0), Pen::Projection),
        ];
        let s = Snapper::from_drawing(&items, &[]);
        let hit = s.snap(&ALL, at(0.03, 2.02), &flat, None, None).unwrap();
        assert_eq!(hit.kind, SnapKind::Intersection);
        let hit = s.snap(&ALL, at(0.04, -3.0), &flat, None, None).unwrap();
        assert_eq!(hit.kind, SnapKind::OnGridLine);
        let no_grids = SnapSettings {
            grid_lines: false,
            ..ALL
        };
        let hit = s
            .snap(&no_grids, at(0.03, 2.02), &flat, None, None)
            .unwrap();
        assert_eq!(hit.kind, SnapKind::OnEdge);
        assert!(s
            .snap(&no_grids, at(0.04, -3.0), &flat, None, None)
            .is_none());
    }

    #[test]
    fn a_cube_has_twelve_feature_edges_and_six_face_centres() {
        let m = EditMesh::cuboid(DVec3::ONE);
        let mut tri = creabim_geom::mesh::TriMesh::default();
        for f in 0..m.faces.len() {
            for t in m.face_corners(f) {
                for i in t {
                    let p = m.vertices[m.faces[f][i] as usize].as_vec3();
                    tri.positions.push(p.to_array());
                    tri.normals.push([0.0; 3]);
                    tri.indices.push(tri.positions.len() as u32 - 1);
                }
            }
        }
        assert_eq!(feature_edges(&tri).len(), 12);
        let centres = face_centres(&tri);
        assert_eq!(centres.len(), 6);
        assert!(centres
            .iter()
            .any(|c| c.distance(DVec3::new(0.0, 0.0, 1.0)) < 1e-6));
    }
}
