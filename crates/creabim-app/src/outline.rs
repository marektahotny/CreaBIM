//! Clicking an outline, with the same snaps as drawing, in a plan or the 3D
//! view: a new slab of any shape (lines and arcs), or a new shape for an
//! existing slab or wall. A redrawn element keeps its identity (and its
//! doors, windows, tags and dimensions where they still fit); a wall
//! redrawn as a chain becomes the first segment plus new walls like it.

use crate::drawways::{self, Side, Way};
use creabim_core::{
    Curve, Document, Element, ElementId, ElementKind, Model, ModelError, Slab, Transaction,
};
use eframe::egui::{self, Pos2, Stroke};
use glam::{DVec2, DVec3};

/// An edge zone's line, drawn and waiting for its width and spacing.
#[derive(Clone, Debug)]
pub struct EdgeLine {
    pub level: ElementId,
    pub points: Vec<DVec2>,
    pub closed: bool,
    /// A manifold's main route rather than an edge zone.
    pub route: bool,
    /// An extract's main duct route (George 2026-12-05).
    pub air: bool,
}

thread_local! {
    static EDGE: std::cell::RefCell<Option<EdgeLine>> = const { std::cell::RefCell::new(None) };
}

fn stash_edge(level: ElementId, points: Vec<DVec2>, closed: bool, route: bool, air: bool) {
    EDGE.with(|e| {
        *e.borrow_mut() = Some(EdgeLine {
            level,
            points,
            closed,
            route,
            air,
        })
    });
}

/// The edge zone line drawn last, taken once.
pub fn take_edge() -> Option<EdgeLine> {
    EDGE.with(|e| e.borrow_mut().take())
}

/// Thickness of a newly drawn slab.
pub const NEW_SLAB_THICKNESS: f64 = 0.25;

#[derive(Clone, Debug)]
pub struct Outline {
    /// The slab or wall being redrawn; `None` draws a new slab.
    pub target: Option<ElementId>,
    pub points: Vec<DVec2>,
    /// How each segment drawn so far bends, as a bulge (0 is straight).
    pub bulges: Vec<f64>,
    /// An arc's end, clicked and waiting for a point it passes through;
    /// or the centre of an arc drawn about one, waiting for its end.
    pub arc_end: Option<DVec2>,
    /// How far an arc about a centre (`arc_end`) has been turned, radians.
    turn: f64,
    /// Height the outline is drawn at, for the 3D view.
    pub z: f64,
    /// The level it is drawn on.
    pub level: ElementId,
    wall: bool,
    /// Draw a roof of this shape and pitch instead of a slab.
    pub roof: Option<(creabim_core::RoofShape, f64)>,
    /// Draw a shaft from the level up instead of a slab.
    pub shaft: bool,
    /// Draw a room or a ceiling instead of a slab.
    pub space: Option<crate::roomtool::Space>,
    /// Draw a hole in this slab or roof instead.
    pub hole_in: Option<ElementId>,
    /// The type the new slab or roof is an instance of.
    pub of_type: Option<ElementId>,
    /// Make an extrusion, a void or a site element instead of a slab.
    pub make: Option<crate::partstool::Make>,
    /// The heights and build-ups set in the bar when it was started.
    pub place: crate::placement::Placement,
}

/// What a pane does after passing a frame's input to [`Outline::input`].
pub enum Next {
    /// Keep drawing; the hint is for the status bar.
    Drawing(String),
    /// Commit the outline, closed or not.
    Finish(bool),
    /// Drop the outline, with a message.
    Cancel(&'static str),
}

impl Outline {
    /// Start redrawing `id`, a slab or a wall.
    pub fn start(model: &Model, id: ElementId) -> Option<Outline> {
        let elevation = |l: ElementId| model.level(l).map_or(0.0, |l| l.elevation);
        let (level, z, wall) = match &model.get(id)?.kind {
            ElementKind::Slab(s) => (s.level, s.top(elevation(s.level)), false),
            ElementKind::Wall(w) => (w.level, elevation(w.level), true),
            _ => return None,
        };
        Some(Outline {
            target: Some(id),
            points: vec![],
            bulges: vec![],
            arc_end: None,
            turn: 0.0,
            z,
            level,
            wall,
            roof: None,
            shaft: false,
            space: None,
            hole_in: None,
            of_type: None,
            make: None,
            place: Default::default(),
        })
    }

    /// Start drawing a hole in `id`, a slab or a roof.
    pub fn hole(model: &Model, id: ElementId) -> Option<Outline> {
        let elevation = |l: ElementId| model.level(l).map_or(0.0, |l| l.elevation);
        let (level, z) = match &model.get(id)?.kind {
            ElementKind::Slab(s) => (s.level, s.top(elevation(s.level))),
            ElementKind::Roof(r) => (r.level, elevation(r.level) + r.base_offset),
            _ => return None,
        };
        Some(Outline {
            target: None,
            points: vec![],
            bulges: vec![],
            arc_end: None,
            turn: 0.0,
            z,
            level,
            wall: false,
            roof: None,
            shaft: false,
            space: None,
            hole_in: Some(id),
            of_type: None,
            make: None,
            place: Default::default(),
        })
    }

    /// Start a new slab on `level` at its first corner.
    pub fn new_slab(model: &Model, level: ElementId, first: DVec2) -> Outline {
        Outline {
            target: None,
            points: vec![first],
            bulges: vec![],
            arc_end: None,
            turn: 0.0,
            z: model.level(level).map_or(0.0, |l| l.elevation),
            level,
            wall: false,
            roof: None,
            shaft: false,
            space: None,
            hole_in: None,
            of_type: None,
            make: None,
            place: Default::default(),
        }
    }

    pub fn is_wall(&self) -> bool {
        self.wall
    }

    /// An underfloor heating edge zone: an open line along the heated
    /// field's edge (George 2026-11-28), its width asked once drawn.
    fn edge_line(&self) -> bool {
        self.space
            == Some(crate::roomtool::Space::UfhZone(
                crate::roomtool::UfhZone::Edge,
            ))
            || self.main_route()
            || self.air_route()
    }

    /// An extract's main duct route: an open line too.
    fn air_route(&self) -> bool {
        self.space
            == Some(crate::roomtool::Space::UfhZone(
                crate::roomtool::UfhZone::AirRoute,
            ))
    }

    /// A manifold's main route of the underfloor heating's pipes.
    fn main_route(&self) -> bool {
        self.space
            == Some(crate::roomtool::Space::UfhZone(
                crate::roomtool::UfhZone::Route,
            ))
    }

    /// What to click next, its next side drawn `way`.
    pub fn hint(&self, way: Way) -> String {
        if self.air_route() {
            return format!(
                "Main duct route ({} points): click from the farthest room along where the collecting duct goes; the last point is where it goes out through the roof. Enter, right-click or a double-click finishes it. Backspace takes back a point, Esc cancels.",
                self.points.len()
            );
        }
        if self.main_route() {
            return format!(
                "Main route ({} points): click from the manifold along the corridor where the connecting pipes go. Enter, right-click or a double-click finishes it. Backspace takes back a point, Esc cancels.",
                self.points.len()
            );
        }
        if self.edge_line() {
            return format!(
                "Edge zone ({} points): click along the edge of the heated field, a line or a polyline. Enter, right-click or a double-click finishes it, then its width is asked. Backspace takes back a point, Esc cancels.",
                self.points.len()
            );
        }
        if self.wall {
            return "Redrawing the wall: click each corner of its new path. Enter or right-click finishes, clicking the first corner closes the loop, Esc cancels.".into();
        }
        let what = if self.target.is_some() {
            "Redrawing the slab"
        } else if self.hole_in.is_some() {
            "Drawing a hole"
        } else if self.shaft {
            "Drawing a shaft"
        } else if self.space == Some(crate::roomtool::Space::Room) {
            "Drawing a room"
        } else if self.space == Some(crate::roomtool::Space::Ceiling) {
            "Drawing a ceiling"
        } else if matches!(self.space, Some(crate::roomtool::Space::UfhZone(_))) {
            "Drawing an underfloor heating zone"
        } else if self.roof.is_some() {
            "Drawing a roof"
        } else if matches!(self.make, Some(crate::partstool::Make::Mass(_))) {
            "Drawing a building"
        } else {
            "Drawing a slab"
        };
        let next = match (self.arc_end, self.points.len()) {
            (Some(_), _) if way == Way::ArcCentre => "click the arc's end",
            (Some(_), _) => "click a point the arc passes through",
            (None, 0) => "click its first corner",
            (None, 1 | 2) => "click the next corner",
            (None, _) => "click the next corner, or the first one to close",
        };
        let n = self.points.len();
        // the count, and how to close, always said (A5-3)
        let close = if n >= 3 {
            " · C or Enter closes, a double-click closes there"
        } else {
            ""
        };
        format!(
            "{what} ({n} point{}): {next}{close}. A arcs, L lines; Backspace takes back a point, Esc or right-click too.",
            if n == 1 { "" } else { "s" }
        )
    }

    /// How its next side is drawn: a wall redrawn has straight ones only.
    pub fn side_now(&self, way: Way) -> Way {
        if self.wall || self.edge_line() {
            Way::Line
        } else {
            way
        }
    }

    /// The way the last side left its end.
    fn dir(&self) -> Option<DVec2> {
        let n = self.points.len();
        (n >= 2).then(|| {
            let k = self.bulges.get(n - 2).copied().unwrap_or(0.0);
            creabim_core::drawpath::end_direction(self.points[n - 2], self.points[n - 1], k)
        })
    }

    /// Follow the pointer round an arc's centre.
    pub fn track(&mut self, way: Way, p: DVec2) {
        if let (Way::ArcCentre, Some(c), Some(a)) =
            (self.side_now(way), self.arc_end, self.points.last())
        {
            self.turn = crate::drawways::turned(self.turn, c, *a, p);
        }
    }

    /// Whether clicking the first corner now would close the outline.
    fn can_close(&self, arc: bool) -> bool {
        let n = self.points.len();
        n >= 3 || (arc && n == 2 && self.arc_end.is_none())
    }

    /// Add a corner, or a click of a side drawn another `way`: an arc's end
    /// and then a point it passes through, its centre and then its end...
    /// `near_first` says the pointer is on the first corner, which closes
    /// the outline. Returns true when it closed.
    pub fn click(&mut self, p: DVec2, near_first: bool, way: Way) -> bool {
        let way = self.side_now(way);
        let arc = way != Way::Line;
        let Some(&last) = self.points.last() else {
            self.points.push(p);
            return false;
        };
        let first = self.points[0];
        // a point within 2 mm of another is not added; on the first corner
        // it closes (A5-3)
        let on_first = near_first || first.distance(p) < 0.002;
        // the third click of an arc, or an arc's centre, may lie anywhere
        let placing = !(way == Way::Arc && self.arc_end.is_some()
            || way == Way::ArcCentre && self.arc_end.is_none());
        if placing && !on_first && self.points.iter().any(|q| q.distance(p) < 0.002) {
            return false;
        }
        let n = self.points.len();
        if placing && on_first && !(n >= 3 || arc && n == 2) {
            return false;
        }
        let p = if placing && on_first { first } else { p };
        match drawways::side(way, last, self.dir(), self.arc_end, self.turn, p) {
            Side::Held(q) => {
                self.arc_end = Some(q);
                self.turn = 0.0;
                false
            }
            Side::Done(end, k) => {
                self.arc_end = None;
                self.turn = 0.0;
                self.bulges.push(k);
                if end.distance(first) < 0.002 {
                    return true;
                }
                self.points.push(end);
                false
            }
            Side::Nothing => false,
        }
    }

    /// Take back the last click. Returns false when nothing is left.
    pub fn back_off(&mut self) -> bool {
        if self.arc_end.take().is_none() {
            self.points.pop();
            self.bulges.truncate(self.points.len().saturating_sub(1));
        }
        !self.points.is_empty()
    }

    /// Run a frame's keys and click: `click` is the snapped point and
    /// whether the pointer is on the first corner.
    /// With A5-3's ways to close too: `double` (a
    /// double-click: the point, then closed) and `backspace` (take back
    /// the last point). `enter` is Enter or C.
    #[allow(clippy::too_many_arguments)]
    pub fn input_more(
        &mut self,
        enter: bool,
        escape: bool,
        right_click: bool,
        click: Option<(DVec2, bool)>,
        arc: Way,
        double: bool,
        backspace: bool,
    ) -> Next {
        if backspace && !self.wall {
            if self.back_off() {
                return Next::Drawing(self.hint(arc));
            }
            return Next::Cancel("Outline cancelled.");
        }
        if self.edge_line() {
            if escape {
                return Next::Cancel("Edge zone cancelled.");
            }
            if (enter || right_click || double) && self.points.len() >= 2 {
                if double {
                    if let Some((p, _)) = click {
                        if self.points.last().is_some_and(|q| q.distance(p) > 0.002) {
                            self.points.push(p);
                        }
                    }
                }
                return Next::Finish(false);
            }
            if right_click {
                return Next::Cancel("Edge zone cancelled.");
            }
        }
        if double && !self.wall && self.points.len() >= 3 {
            return Next::Finish(true);
        }
        if self.wall {
            if escape {
                return Next::Cancel("Redraw cancelled.");
            }
            if enter || (right_click && !self.points.is_empty()) {
                return Next::Finish(false);
            }
        } else {
            if escape || right_click {
                if self.back_off() {
                    return Next::Drawing(self.hint(arc));
                }
                return Next::Cancel(if self.target.is_some() {
                    "Redraw cancelled."
                } else if self.hole_in.is_some() {
                    "Hole cancelled."
                } else if self.shaft {
                    "Shaft cancelled. Right-click again to leave the Shaft tool."
                } else if self.make.is_some() || self.space.is_some() {
                    "Outline cancelled. Right-click again to leave the tool."
                } else {
                    "Slab cancelled. Right-click again to leave the Slab tool."
                });
            }
            if enter {
                return Next::Finish(true);
            }
        }
        if let Some((p, near)) = click {
            if self.click(p, near, arc) {
                return Next::Finish(true);
            }
        }
        Next::Drawing(self.hint(arc))
    }

    /// Commit the shape. Returns a message and the new slab, if one was made.
    pub fn finish(
        self,
        doc: &mut Document,
        closed: bool,
    ) -> Result<(String, Option<ElementId>), ModelError> {
        let model = doc.model();
        // an edge zone's line: its width asked in a dialog
        if self.edge_line() {
            if self.points.len() < 2 {
                return Ok((
                    "An edge zone needs a line of two points at least.".into(),
                    None,
                ));
            }
            let route = self.main_route();
            let air = self.air_route();
            stash_edge(self.level, self.points, closed, route, air);
            if air {
                return Ok(("Main duct route drawn.".into(), None));
            }
            if route {
                return Ok(("Main route drawn.".into(), None));
            }
            return Ok((
                "Edge zone drawn: set its width and spacing in the dialog.".into(),
                None,
            ));
        }
        if !self.wall {
            let mut bulges = self.bulges;
            bulges.resize(self.points.len(), 0.0);
            let arcs = bulges.iter().any(|b| b.abs() > 1e-9);
            if self.points.len() < 3 && !(arcs && self.points.len() == 2) {
                return Ok(("A slab needs at least three corners.".into(), None));
            }
            let mut slab = Slab::new(self.level, self.points, NEW_SLAB_THICKNESS);
            if self.target.is_none() && self.hole_in.is_none() && !self.shaft {
                self.place.outline(self.roof.is_some(), &mut slab);
            }
            if arcs {
                slab.bulges = bulges;
            }
            slab.make_ccw();
            if let Some(host) = self.hole_in {
                return add_hole(doc, host, slab.outline());
            }
            if let Some(make) = &self.make {
                return crate::partstool::finish_outline(doc, self.level, slab.outline(), make);
            }
            if let Some(space) = self.space {
                let mut sel = crate::selection::Selection::default();
                let msg = crate::roomtool::drawn(
                    doc,
                    space,
                    self.level,
                    slab.outline(),
                    &self.place,
                    &mut sel,
                )?;
                return Ok((msg, sel.active));
            }
            if self.shaft {
                let e = shaft_from_outline(doc.model(), self.level, slab.outline());
                let id = e.id;
                doc.commit(Transaction::new("Draw shaft").insert(e))?;
                return Ok((
                    "Shaft added: it cuts every slab and roof up to the level above. Set its base and top in Properties. Ctrl+Z to undo.".into(),
                    Some(id),
                ));
            }
            let stamp = |doc: &Document, mut e: Element| {
                if let Some(t) = self.of_type {
                    creabim_core::types::stamp(doc.model(), &mut e, t);
                }
                e
            };
            if let (None, Some((shape, pitch))) = (self.target, self.roof) {
                let e = stamp(doc, crate::memberstool::roof_from_slab(&slab, shape, pitch));
                let id = e.id;
                doc.commit(Transaction::new("Draw roof").insert(e))?;
                return Ok((
                    "Roof added. Change its shape, pitch and overhang in Properties. Ctrl+Z to undo.".into(),
                    Some(id),
                ));
            }
            let Some(target) = self.target else {
                let e = stamp(doc, Element::new("Slab", ElementKind::Slab(slab)));
                let id = e.id;
                doc.commit(Transaction::new("Draw slab").insert(e))?;
                return Ok((
                    "Slab added. Its top is at the level; set its thickness and top offset in Properties. Ctrl+Z to undo.".into(),
                    Some(id),
                ));
            };
            let Some(before) = model.get(target).cloned() else {
                return Ok(("The element is gone.".into(), None));
            };
            let mut after = before.clone();
            if let ElementKind::Slab(s) = &mut after.kind {
                s.boundary = slab.boundary;
                s.bulges = slab.bulges;
            }
            doc.commit(Transaction::new("Redraw slab").replace(before, after))?;
            return Ok(("Slab redrawn. Ctrl+Z to undo.".into(), None));
        }
        let Some(before) = self.target.and_then(|t| model.get(t)).cloned() else {
            return Ok(("The element is gone.".into(), None));
        };
        let mut after = before.clone();
        let mut tx = Transaction::new("Redraw wall");
        let ElementKind::Wall(w) = &mut after.kind else {
            return Ok((String::new(), None));
        };
        let mut pts = self.points;
        if closed && pts.len() >= 3 {
            pts.push(pts[0]);
        }
        if pts.len() < 2 {
            return Ok(("A wall needs two points.".into(), None));
        }
        w.start = pts[0];
        w.end = pts[1];
        let len = w.length();
        let template = w.clone();
        // doors and windows stay on the first segment, pulled in to fit;
        // those that can't fit are removed
        for oid in model.dependents(before.id) {
            let Some(oe) = model.get(oid) else { continue };
            let ElementKind::Opening(o) = &oe.kind else {
                continue;
            };
            if o.width > len {
                tx = tx.remove_cascade(model, oid);
            } else if o.offset + o.width > len {
                let mut moved = oe.clone();
                if let ElementKind::Opening(m) = &mut moved.kind {
                    m.offset = len - o.width;
                }
                tx = tx.replace(oe.clone(), moved);
            }
        }
        tx = tx.replace(before.clone(), after);
        for seg in pts.windows(2).skip(1) {
            let mut w = template.clone();
            w.start = seg[0];
            w.end = seg[1];
            tx = tx.insert(Element::new(before.name.clone(), ElementKind::Wall(w)));
        }
        doc.commit(tx)?;
        Ok(("Wall redrawn. Ctrl+Z to undo.".into(), None))
    }

    /// The outline so far and the side drawn `way` to the pointer.
    pub fn draw(
        &self,
        way: Way,
        painter: &egui::Painter,
        project: &dyn Fn(DVec3) -> Option<Pos2>,
        hover: Option<DVec2>,
    ) {
        let accent = crate::theme::interaction();
        let stroke = Stroke::new(2.0, accent);
        let at = |p: DVec2| project(p.extend(self.z));
        let line = |pts: &[DVec2], stroke: Stroke| {
            let scr: Option<Vec<Pos2>> = pts.iter().map(|p| at(*p)).collect();
            if let Some(scr) = scr {
                painter.add(egui::Shape::line(scr, stroke));
            }
        };
        let n = self.points.len();
        for i in 0..n.saturating_sub(1) {
            let b = self.bulges.get(i).copied().unwrap_or(0.0);
            line(
                &Curve::arc(self.points[i], self.points[i + 1], b).points(),
                stroke,
            );
        }
        let last = self.points.last().copied();
        let mut text = None;
        let mut tail = None;
        if let (Some(h), Some(last)) = (hover, last) {
            let way = self.side_now(way);
            let g = drawways::side_ghost(way, last, self.dir(), self.arc_end, self.turn, h);
            for path in &g.paths {
                line(&path.line(), stroke);
            }
            if let Some((a, b)) = g.thin.and_then(|(a, b)| Some((at(a)?, at(b)?))) {
                painter.extend(egui::Shape::dashed_line(
                    &[a, b],
                    Stroke::new(1.0, accent.gamma_multiply(0.6)),
                    6.0,
                    4.0,
                ));
            }
            text = (!g.text.is_empty()).then_some(g.text);
            tail = g.paths.last().and_then(|p| p.points.last().copied());
        }
        // a slab closes back to its first corner
        let tail = tail.or(last);
        if let (false, Some(tail), Some(&first)) = (self.wall, tail, self.points.first()) {
            if n >= 2 {
                if let (Some(a), Some(b)) = (at(tail), at(first)) {
                    painter.extend(egui::Shape::dashed_line(
                        &[a, b],
                        Stroke::new(1.0, accent),
                        6.0,
                        4.0,
                    ));
                }
            }
        }
        if let Some(e) = self.arc_end.and_then(at) {
            painter.circle_stroke(e, 4.0, stroke);
        }
        if let Some(first) = self.points.first().and_then(|p| at(*p)) {
            let on_first = hover.and_then(at).is_some_and(|h| h.distance(first) < 12.0)
                && !self.wall
                && self.can_close(false);
            if on_first {
                // closing: the shape fills in, the first point grows, "Close"
                let poly: Option<Vec<Pos2>> = self.points.iter().map(|p| at(*p)).collect();
                if let Some(poly) = poly.filter(|p| p.len() >= 3) {
                    painter.add(egui::Shape::convex_polygon(
                        poly,
                        accent.gamma_multiply(0.15),
                        Stroke::NONE,
                    ));
                }
                painter.circle_stroke(first, 10.0, Stroke::new(2.5, accent));
                painter.text(
                    first + egui::vec2(14.0, -14.0),
                    egui::Align2::LEFT_BOTTOM,
                    crate::i18n::tr("outline\u{4}Close"),
                    egui::FontId::proportional(13.0),
                    accent,
                );
            } else {
                painter.circle_stroke(first, 6.0, stroke);
            }
        }
        if let (Some(t), Some(s)) = (text, hover.and_then(at)) {
            painter.text(
                s + egui::vec2(12.0, -12.0),
                egui::Align2::LEFT_BOTTOM,
                t,
                egui::FontId::proportional(13.0),
                accent,
            );
        }
    }

    /// Is the screen point `s` on the first corner?
    pub fn near_first(&self, s: Pos2, project: &dyn Fn(DVec3) -> Option<Pos2>) -> bool {
        self.points
            .first()
            .and_then(|p| project(p.extend(self.z)))
            .is_some_and(|f| f.distance(s) < 12.0)
    }
}

/// A shaft with outline `pts` from `level` up to the next level above
/// (or one storey up from the top level).
pub fn shaft_from_outline(model: &Model, level: ElementId, pts: Vec<DVec2>) -> Element {
    let z = model.level(level).map_or(0.0, |l| l.elevation);
    let top = model
        .levels()
        .filter(|(_, l)| l.elevation > z + 1e-6)
        .min_by(|a, b| a.1.elevation.total_cmp(&b.1.elevation))
        .map(|(e, _)| e.id);
    Element::new(
        "Shaft",
        ElementKind::Shaft(creabim_core::Shaft::new(level, pts, top)),
    )
}

/// Add a hole of outline `pts` to slab or roof `host`; it must lie inside
/// the host's outline.
pub fn add_hole(
    doc: &mut Document,
    host: ElementId,
    pts: Vec<DVec2>,
) -> Result<(String, Option<ElementId>), ModelError> {
    let Some(before) = doc.model().get(host).cloned() else {
        return Ok(("The slab is gone.".into(), None));
    };
    let mut after = before.clone();
    let (outline, holes) = match &mut after.kind {
        ElementKind::Slab(s) => (s.outline(), &mut s.holes),
        ElementKind::Roof(r) => (r.boundary.clone(), &mut r.holes),
        _ => return Ok(("Holes go in slabs and roofs.".into(), None)),
    };
    if !pts
        .iter()
        .all(|p| creabim_core::polygon::contains(&outline, *p))
    {
        return Ok((
            "A hole must lie inside the slab's outline: draw it again inside. To cut through its edge, redraw the outline instead.".into(),
            None,
        ));
    }
    holes.push(pts);
    doc.commit(Transaction::new("Draw hole").replace(before, after))?;
    Ok((
        "Hole cut. Remove it in Properties, or draw a shaft to cut several floors at once. Ctrl+Z to undo.".into(),
        None,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use creabim_core::sample::sample_house;

    #[test]
    fn a_hole_drawn_in_a_slab_cuts_it_and_a_shaft_reaches_the_next_level() {
        let mut doc = Document::from_model(sample_house());
        let slab = doc.model().iter().find(|e| e.name == "GF Slab").unwrap().id;
        let mut o = Outline::hole(doc.model(), slab).unwrap();
        for p in [(2.0, 2.0), (3.0, 2.0), (3.0, 3.0), (2.0, 3.0)] {
            o.click(DVec2::new(p.0, p.1), false, Way::Line);
        }
        o.finish(&mut doc, true).unwrap();
        let ElementKind::Slab(s) = &doc.model().get(slab).unwrap().kind else {
            panic!()
        };
        assert_eq!(s.holes.len(), 1);
        assert!((s.area() - 59.0).abs() < 1e-9);
        // one outside the slab is refused
        let mut o = Outline::hole(doc.model(), slab).unwrap();
        for p in [(20.0, 2.0), (21.0, 2.0), (21.0, 3.0)] {
            o.click(DVec2::new(p.0, p.1), false, Way::Line);
        }
        let (msg, _) = o.finish(&mut doc, true).unwrap();
        assert!(msg.contains("inside"));
        let l = level(doc.model());
        let e = shaft_from_outline(
            doc.model(),
            l,
            creabim_core::polygon::rectangle(DVec2::new(1.0, 1.0), DVec2::new(2.0, 2.0)),
        );
        let ElementKind::Shaft(sh) = &e.kind else {
            panic!()
        };
        let first = doc
            .model()
            .levels()
            .find(|(e, _)| e.name == "First Floor")
            .unwrap()
            .0
            .id;
        assert_eq!(sh.top_level, Some(first));
    }

    fn level(m: &Model) -> ElementId {
        m.levels().next().unwrap().0.id
    }

    #[test]
    fn clicking_corners_and_the_first_again_draws_a_slab() {
        let mut doc = Document::from_model(sample_house());
        let l = level(doc.model());
        let mut o = Outline::new_slab(doc.model(), l, DVec2::ZERO);
        for p in [(4.0, 0.0), (4.0, 3.0), (2.0, 5.0), (0.0, 3.0)] {
            assert!(!o.click(DVec2::new(p.0, p.1), false, Way::Line));
        }
        assert!(o.click(DVec2::ZERO, true, Way::Line));
        let (_, id) = o.finish(&mut doc, true).unwrap();
        let Some(ElementKind::Slab(s)) = doc.model().get(id.unwrap()).map(|e| &e.kind) else {
            panic!("expected a slab");
        };
        assert_eq!(s.boundary.len(), 5);
        assert!((s.area() - 16.0).abs() < 1e-9);
    }

    #[test]
    fn an_arc_side_takes_its_end_then_a_point_on_it() {
        let mut doc = Document::from_model(sample_house());
        let l = level(doc.model());
        // a D: a straight side, then a half circle back to the start
        let mut o = Outline::new_slab(doc.model(), l, DVec2::new(0.0, 2.0));
        o.click(DVec2::new(0.0, -2.0), false, Way::Line);
        assert!(!o.click(DVec2::new(0.0, 2.0), true, Way::Arc));
        assert!(o.arc_end.is_some());
        // take the arc's end back, then click it again
        assert!(o.back_off());
        assert!(o.arc_end.is_none() && o.points.len() == 2);
        o.click(DVec2::new(0.0, 2.0), true, Way::Arc);
        assert!(o.click(DVec2::new(2.0, 0.0), false, Way::Arc));
        let (_, id) = o.finish(&mut doc, true).unwrap();
        let Some(ElementKind::Slab(s)) = doc.model().get(id.unwrap()).map(|e| &e.kind) else {
            panic!("expected a slab");
        };
        assert!(s.has_arcs());
        assert!((s.area() - std::f64::consts::PI * 2.0).abs() < 0.05);
    }

    #[test]
    fn taking_back_every_point_leaves_nothing() {
        let m = sample_house();
        let mut o = Outline::new_slab(&m, level(&m), DVec2::ZERO);
        o.click(DVec2::new(1.0, 0.0), false, Way::Line);
        assert!(o.back_off());
        assert!(o.bulges.is_empty());
        assert!(!o.back_off());
    }
}

#[cfg(test)]
mod close_tests {
    use super::*;

    #[test]
    fn a_shape_closes_on_c_a_double_click_or_its_first_point_and_never_doubles_a_point() {
        // A5-3
        let m = Model::default();
        let mut o = Outline::new_slab(&m, ElementId::new(), DVec2::ZERO);
        for p in [DVec2::new(4.0, 0.0), DVec2::new(4.0, 3.0)] {
            assert!(matches!(
                o.input_more(
                    false,
                    false,
                    false,
                    Some((p, false)),
                    Way::Line,
                    false,
                    false
                ),
                Next::Drawing(_)
            ));
        }
        // a point within 2 mm of another is not added
        o.input_more(
            false,
            false,
            false,
            Some((DVec2::new(4.001, 3.0), false)),
            Way::Line,
            false,
            false,
        );
        assert_eq!(o.points.len(), 3);
        // Backspace takes one back, then it goes on
        o.input_more(false, false, false, None, Way::Line, false, true);
        assert_eq!(o.points.len(), 2);
        o.input_more(
            false,
            false,
            false,
            Some((DVec2::new(4.0, 3.0), false)),
            Way::Line,
            false,
            false,
        );
        // C (as Enter) closes
        assert!(matches!(
            o.input_more(true, false, false, None, Way::Line, false, false),
            Next::Finish(true)
        ));
        // so does clicking within 2 mm of the first point, and a double-click
        let mut o2 = o.clone();
        assert!(matches!(
            o2.input_more(
                false,
                false,
                false,
                Some((DVec2::new(0.001, 0.0), false)),
                Way::Line,
                false,
                false
            ),
            Next::Finish(true)
        ));
        assert!(matches!(
            o.input_more(false, false, false, None, Way::Line, true, false),
            Next::Finish(true)
        ));
    }
}
