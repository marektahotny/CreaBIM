//! Detailing in the 2D panes: the Callout tool, which draws a box on a
//! plan or section and makes a larger-scale detail view of it, and the
//! Detail tool, which drafts detail components (flashings, membranes,
//! insulation, blocking, brick courses, hatched regions, break lines) in
//! the view. Also the Properties fields of a detail component and of a
//! junction rule.

use crate::planview::{PlanState, Tool, Xf};
use crate::selection::Selection;
use creabim_core::{
    DetailItem, DetailKind, Document, Element, ElementId, ElementKind, Hatch, JoinRule, JoinWinner,
    Model, ModelError, Transaction, View,
};
use eframe::egui::{self, Stroke};
use glam::DVec2;

/// What the Detail and Callout tools draw next, and the Detail tool's
/// points so far.
#[derive(Clone, Debug)]
pub struct DetailSettings {
    pub kind: DetailKind,
    /// Width of the next component; set from the kind when it is picked.
    pub width: f64,
    /// Points clicked so far, and the view they are in.
    pub path: Vec<DVec2>,
    /// Where each point was clicked from its snapped spot: which side of
    /// the line the pointer was on, for a membrane's side.
    pub off: Vec<DVec2>,
    /// Space while drawing a membrane puts it on the other side.
    pub swap: bool,
    pub view: Option<ElementId>,
    /// Scale of the next detail view, 1:`callout_scale`.
    pub callout_scale: f64,
    /// The pen and line type the Line and Polyline tools draw with.
    pub line: creabim_core::LineLook,
    /// The look of the next room separator, once one is picked.
    pub separator: Option<creabim_core::LineLook>,
    /// The next partial tiling's height and how far above the floor it
    /// starts, m: as over the kitchen's base cabinets in George's ASR
    /// drawings, (600)(900).
    pub tiling: (f64, f64),
    /// How far round the pointer has gone about a circle's centre since
    /// its start was clicked (radians, counter-clockwise positive), and
    /// the pointer's last angle: the arc goes the way the pointer went.
    pub sweep: f64,
    pub sweep_at: Option<f64>,
    /// How the Fill tool's next fill looks.
    pub fill: creabim_core::FillLook,
}

impl Default for DetailSettings {
    fn default() -> Self {
        Self {
            kind: DetailKind::Batt,
            width: DetailKind::Batt.default_width(),
            path: vec![],
            off: vec![],
            swap: false,
            view: None,
            callout_scale: 10.0,
            line: Default::default(),
            separator: None,
            tiling: (0.6, 0.9),
            sweep: 0.0,
            sweep_at: None,
            fill: Default::default(),
        }
    }
}

/// The detail scales the Callout tool offers.
pub const CALLOUT_SCALES: [f64; 4] = [2.0, 5.0, 10.0, 20.0];

impl DetailSettings {
    /// Was the path clicked from the right of the way it runs? A membrane
    /// then lies on that side.
    pub fn clicked_right(&self) -> bool {
        self.swap != self.voted_right()
    }

    fn voted_right(&self) -> bool {
        let n = self.path.len();
        if n < 2 {
            return false;
        }
        let vote: f64 = (0..n.min(self.off.len()))
            .map(|i| {
                let (a, b) = if i + 1 < n {
                    (self.path[i], self.path[i + 1])
                } else {
                    (self.path[i - 1], self.path[i])
                };
                self.off[i].dot((b - a).normalize_or_zero().perp())
            })
            .sum();
        vote < -1e-9
    }

    /// Pick what the Detail tool draws, at its usual width.
    pub fn pick(&mut self, kind: DetailKind) {
        self.kind = kind;
        self.width = kind.default_width();
    }
}

/// Does `tool` draw a detail path: the Detail tool, and the Line and
/// Polyline tools, which draw plain lines the same way?
pub fn drafts(tool: Tool) -> bool {
    matches!(
        tool,
        Tool::Detail
            | Tool::Line
            | Tool::Polyline
            | Tool::Arc
            | Tool::Curve
            | Tool::Circle
            | Tool::Point
            | Tool::Fill
    )
}

/// What the tool in hand draws: a drafted line for Line and Polyline,
/// else the kind picked for the Detail tool.
pub fn kind_now(state: &PlanState) -> DetailKind {
    match state.tool {
        Tool::Line | Tool::Polyline => DetailKind::Line(state.details.line),
        Tool::Arc => DetailKind::Arc(state.details.line),
        Tool::Curve => DetailKind::Curve(state.details.line),
        Tool::Circle => DetailKind::Circle(state.details.line),
        Tool::Point => DetailKind::Point(state.details.line),
        Tool::Fill => DetailKind::Fill(state.details.fill),
        _ => state.details.kind,
    }
}

/// What the element the tool in hand makes is called.
fn label_now(state: &PlanState) -> &'static str {
    match state.tool {
        Tool::Polyline => "Polyline",
        _ => kind_now(state).label(),
    }
}

/// The last point of the path being drawn in `view`: where the next
/// segment starts, for Shift, snaps lined up with it and a typed length.
pub fn last_point(state: &PlanState, view: ElementId) -> Option<DVec2> {
    if !drafts(state.tool) || state.details.view != Some(view) {
        return None;
    }
    // a circle's radius, start and end are all taken from its centre:
    // Shift, the drawing angle and a typed radius go from there
    if state.tool == Tool::Circle {
        return state.details.path.first().copied();
    }
    state.details.path.last().copied()
}

/// The circle being drawn: its centre and radius, once both are given.
fn circle_now(d: &DetailSettings) -> Option<(DVec2, f64)> {
    let [c, r, ..] = d.path[..] else {
        return None;
    };
    let r = c.distance(r);
    (r > 1e-9).then_some((c, r))
}

/// `p` brought onto the circle about `c` of radius `r`, along its radius.
fn onto(c: DVec2, r: f64, p: DVec2) -> DVec2 {
    c + (p - c).normalize_or(DVec2::X) * r
}

/// Does the circle being drawn run clockwise from its start: the pointer
/// went round that way, unless Space turned it.
fn clockwise(d: &DetailSettings) -> bool {
    (d.sweep < 0.0) != d.swap
}

/// Follow the pointer round the circle being drawn, once its start is
/// clicked, so its arc goes the way the pointer goes. Called every frame
/// with the pointer's point.
pub fn follow(state: &mut PlanState, view: ElementId, hover: Option<DVec2>) {
    let d = &mut state.details;
    if state.tool != Tool::Circle || d.view != Some(view) || d.path.len() != 3 {
        return;
    }
    let (Some(p), Some(c)) = (hover, d.path.first().copied()) else {
        return;
    };
    if p.distance(c) < 1e-9 {
        return;
    }
    let a = (p - c).to_angle();
    if let Some(last) = d.sweep_at {
        let pi = std::f64::consts::PI;
        d.sweep += (a - last + pi).rem_euclid(std::f64::consts::TAU) - pi;
    }
    d.sweep_at = Some(a);
}

/// The circle the points clicked so far make: its centre, its start and
/// its end, whole (end on start) unless `end` is given; and whether it
/// runs clockwise.
fn circle_item(view: ElementId, d: &DetailSettings, end: Option<DVec2>) -> Option<DetailItem> {
    let (c, r) = circle_now(d)?;
    let start = onto(c, r, d.path.get(2).copied().unwrap_or(d.path[1]));
    let end = end.map_or(start, |e| onto(c, r, e));
    let mut item = DetailItem::new(view, DetailKind::Circle(d.line), vec![c, start, end]);
    item.width = 0.0;
    item.flip = clockwise(d);
    Some(item)
}

/// The Circle tool's click: its centre, its radius, its start, its end.
/// A click on its start again (or Enter) makes a whole circle.
fn circle_click(
    doc: &mut Document,
    p: DVec2,
    tol: f64,
    state: &mut PlanState,
    selection: &mut Selection,
) -> Result<(), ModelError> {
    let d = &mut state.details;
    let near = |a: DVec2| a.distance(p) < tol.max(1e-6);
    match d.path.len() {
        0 => {
            d.path.push(p);
            d.swap = false;
            state.status = Some("Circle: click its radius, or type it and press Enter.".into());
        }
        1 => {
            if near(d.path[0]) {
                return Ok(());
            }
            d.path.push(p);
            state.status =
                Some("Circle: click where it starts; Enter makes a whole circle.".into());
        }
        2 => {
            let Some((c, r)) = circle_now(d) else {
                return Ok(());
            };
            d.path.push(onto(c, r, p));
            d.sweep = 0.0;
            d.sweep_at = Some((p - c).to_angle());
            state.status = Some(
                "Circle: click where it ends; it goes round the way the pointer goes, Space turns it. A click on its start or Enter makes a whole circle.".into(),
            );
        }
        _ => {
            let Some((c, r)) = circle_now(d) else {
                return Ok(());
            };
            let start = d.path[2];
            let end = onto(c, r, p);
            let whole = near(start) || end.distance(start) < tol.max(1e-6);
            return make_circle(doc, state, selection, (!whole).then_some(end));
        }
    }
    Ok(())
}

/// Make the circle drawn: whole, or an arc to `end`.
fn make_circle(
    doc: &mut Document,
    state: &mut PlanState,
    selection: &mut Selection,
    end: Option<DVec2>,
) -> Result<(), ModelError> {
    let d = &mut state.details;
    let Some(view) = d.view else {
        return Ok(());
    };
    let item = circle_item(view, d, end);
    d.path.clear();
    d.off.clear();
    d.sweep = 0.0;
    d.sweep_at = None;
    d.swap = false;
    let Some(item) = item else {
        state.status = Some("A circle needs a radius.".into());
        return Ok(());
    };
    let whole = item.is_whole_circle();
    // named in the interface's language: "Kružnica"
    let e = Element::new(
        crate::i18n::tr(DetailKind::Circle(d.line).label()),
        ElementKind::Detail(item),
    );
    // the next is not drawn over a selection's grips
    selection.clear();
    state.status = Some(if whole {
        "Circle drawn, in this view only. Select it for its centre and radius; click on for the next.".into()
    } else {
        "Arc drawn, in this view only. Select it for its centre and radius; click on for the next."
            .into()
    });
    doc.commit(Transaction::new("Draw circle").insert(e))
}

fn view_of(model: &Model, id: ElementId) -> Option<&View> {
    match &model.get(id)?.kind {
        ElementKind::View(v) => Some(v),
        _ => None,
    }
}

/// The next free "Detail N" name.
fn next_detail_name(model: &Model) -> String {
    (1..)
        .map(|n| format!("Detail {n}"))
        .find(|n| !model.iter().any(|e| &e.name == n))
        .expect("unbounded")
}

/// A click with the Callout tool in `view`: the box's first corner, then
/// its second, which makes the detail view. Returns the new view's id.
pub fn callout_click(
    doc: &mut Document,
    view: ElementId,
    p: DVec2,
    state: &mut PlanState,
    selection: &mut Selection,
) -> Result<Option<ElementId>, ModelError> {
    let Some(parent) = view_of(doc.model(), view).cloned() else {
        return Ok(None);
    };
    if !matches!(
        parent.kind,
        creabim_core::ViewKind::Plan { .. } | creabim_core::ViewKind::Section { .. }
    ) {
        state.status = Some("Callouts are drawn on plans and sections.".into());
        return Ok(None);
    }
    let Some(a) = state.pending.take() else {
        state.pending = Some(p);
        state.status = Some("Click the opposite corner of the callout's box.".into());
        return Ok(None);
    };
    let size = (p - a).abs();
    if size.x < 0.05 || size.y < 0.05 {
        state.pending = Some(a);
        return Ok(None);
    }
    let name = next_detail_name(doc.model());
    let detail = View::callout(view, &parent, a, p, state.details.callout_scale);
    let e = Element::new(name.clone(), ElementKind::View(detail));
    let id = e.id;
    doc.commit(Transaction::new(format!("Call out {name}")).insert(e))?;
    selection.only(id);
    state.status = Some(format!(
        "{name} at 1:{:.0} is under Details in the project browser. Open this view (in Properties) or double-click the callout to draw in it; it follows the model.",
        state.details.callout_scale
    ));
    Ok(Some(id))
}

/// A click with the Detail tool in `view`: each click adds a point; a
/// click on the last point again (or Enter) finishes the path, and for a
/// filled region a click on the first point closes it. A break line ends
/// at its second point. `tol` is how near (view units) a click counts as
/// on a point already clicked: a few pixels on screen, so a short line is
/// drawn at any zoom (George 2026-11-27).
#[allow(clippy::too_many_arguments)]
pub fn detail_click(
    doc: &mut Document,
    view: ElementId,
    p: DVec2,
    raw: DVec2,
    tol: f64,
    state: &mut PlanState,
    selection: &mut Selection,
) -> Result<(), ModelError> {
    let kind = kind_now(state);
    let tool = state.tool;
    let label = label_now(state);
    let d = &mut state.details;
    if d.view != Some(view) {
        d.path.clear();
        d.off.clear();
        d.view = Some(view);
    }
    if tool == Tool::Circle {
        return circle_click(doc, p, tol, state, selection);
    }
    let near = |a: DVec2| a.distance(p) < tol.max(1e-6);
    let done = match (d.path.first(), d.path.last()) {
        (Some(first), _) if kind.is_area() && d.path.len() >= 3 && near(*first) => true,
        // a polyline or curve closed on its first point
        (Some(first), _)
            if matches!(tool, Tool::Polyline | Tool::Curve)
                && d.path.len() >= 3
                && near(*first) =>
        {
            let first = *first;
            d.path.push(first);
            true
        }
        (_, Some(last)) if near(*last) => true,
        _ => {
            if d.path.is_empty() {
                d.swap = false;
            }
            d.path.push(p);
            d.off.truncate(d.path.len() - 1);
            d.off.resize(d.path.len() - 1, DVec2::ZERO);
            d.off.push(raw - p);
            ((matches!(kind, DetailKind::BreakLine) || tool == Tool::Line) && d.path.len() == 2)
                || (tool == Tool::Arc && d.path.len() == 3)
                || tool == Tool::Point
        }
    };
    if done {
        return finish(doc, state, selection);
    }
    state.status = Some(match tool {
        Tool::Line => "Line: click its end (or type its length and press Enter). Shift keeps it square.".into(),
        Tool::Polyline if d.path.len() == 1 => "Polyline: click the next point (or type a length and press Enter). Shift keeps it square.".into(),
        Tool::Arc if d.path.len() == 1 => "Arc: click its end.".into(),
        Tool::Arc => "Arc: click a point it passes through.".into(),
        Tool::Curve if d.path.len() == 1 => "Curve: click the next point it passes through.".into(),
        _ => path_hint(label, kind, d.path.len()),
    });
    Ok(())
}

/// What the status bar says while a path is drawn: how many points it has
/// and how to finish it.
fn path_hint(label: &str, kind: DetailKind, n: usize) -> String {
    let points = if n == 1 {
        "1 point".to_string()
    } else {
        format!("{n} points")
    };
    match (kind.is_area(), n) {
        (true, n) if n >= 3 => format!(
            "{label}: {points}. Enter to finish (or click the first corner); double-click or right-click also finish."
        ),
        (true, _) => format!("{label}: {points}. Click the next corner."),
        (false, 1) => format!("{label}: {points}. Click the next point."),
        _ if matches!(kind, DetailKind::Membrane) => format!(
            "{label}: {points}. Enter to finish; double-click or right-click also finish. Esc keeps it. Space puts it on the other side."
        ),
        _ => format!(
            "{label}: {points}. Enter to finish; double-click or right-click also finish. Esc keeps it."
        ),
    }
}

/// Has the path enough points to make its component?
pub fn finishable(state: &PlanState) -> bool {
    let d = &state.details;
    // a circle with its radius given is a whole circle
    let need = if state.tool == Tool::Circle {
        2
    } else {
        kind_now(state).min_points()
    };
    d.view.is_some() && d.path.len() >= need
}

/// Esc, a right-click or another tool while a path is drawn: one that can
/// be made is kept, never dropped without a word. True when it was.
pub fn keep(doc: &mut Document, state: &mut PlanState, selection: &mut Selection) -> bool {
    if !finishable(state) {
        return false;
    }
    let n = state.details.path.len();
    let label = label_now(state);
    let circle = state.tool == Tool::Circle;
    match finish(doc, state, selection) {
        Ok(()) if circle => {
            state.status = Some("Circle kept whole. Ctrl+Z takes it away.".into());
            true
        }
        Ok(()) => {
            state.status = Some(format!(
                "{label} kept with its {n} points. Ctrl+Z takes it away."
            ));
            true
        }
        Err(e) => {
            state.status = Some(e.to_string());
            false
        }
    }
}

/// Make the component from the points clicked so far.
pub fn finish(
    doc: &mut Document,
    state: &mut PlanState,
    selection: &mut Selection,
) -> Result<(), ModelError> {
    if state.tool == Tool::Circle {
        // Enter: a whole circle from the start clicked, or from the
        // radius point when there is none yet
        return make_circle(doc, state, selection, None);
    }
    let kind = kind_now(state);
    let label = label_now(state);
    let line = kind.is_drafted();
    let d = &mut state.details;
    let (Some(view), path) = (d.view, std::mem::take(&mut d.path)) else {
        return Ok(());
    };
    let need = kind.min_points();
    if path.len() < need {
        state.status = Some(format!(
            "A {} needs {need} points or more.",
            label.to_lowercase()
        ));
        return Ok(());
    }
    d.path = path;
    let flip = d.clicked_right();
    let path = std::mem::take(&mut d.path);
    d.off.clear();
    let fill = matches!(kind, DetailKind::Fill(_));
    let mut item = DetailItem::new(view, kind, path);
    item.width = if line || fill { 0.0 } else { d.width };
    item.flip = flip && matches!(kind, DetailKind::Membrane);
    // a point or a fill named in the interface's language: "Bod", "Výplň"
    let name = if matches!(kind, DetailKind::Point(_) | DetailKind::Fill(_)) {
        crate::i18n::tr(label)
    } else {
        label.to_string()
    };
    let e = Element::new(name, ElementKind::Detail(item));
    // a line drawn after another is not selected, so the next is not
    // drawn over a selection's grips
    if line || fill {
        selection.clear();
    } else {
        selection.only(e.id);
    }
    state.status = Some(if fill {
        let it = match &e.kind {
            ElementKind::Detail(d) => d,
            _ => unreachable!(),
        };
        format!(
            "Fill drawn, in this view only: {} m², perimeter {} m. Select it to change its material, outline and texts; click on for the next.",
            format!("{:.2}", it.area()).replace('.', ","),
            format!("{:.2}", it.perimeter()).replace('.', ",")
        )
    } else if line {
        format!("{label} drawn, in this view only. Its pen and line type are in Properties; click on for the next.")
    } else {
        format!("{label} drawn. Its width and kind are in Properties; it shows in this view only.")
    });
    doc.commit(Transaction::new(format!("Draw {}", label.to_lowercase())).insert(e))
}

/// The Callout box or the Detail path being drawn, under the pointer.
#[allow(clippy::too_many_arguments)]
pub fn preview(
    model: &Model,
    painter: &egui::Painter,
    xf: &Xf,
    tool: crate::planview::Tool,
    state: &PlanState,
    view: ElementId,
    hover: Option<DVec2>,
    mm: f64,
) {
    let accent = Stroke::new(1.5, crate::theme::interaction());
    match tool {
        crate::planview::Tool::Callout => {
            if let (Some(a), Some(b)) = (state.pending, hover) {
                let r = egui::Rect::from_two_pos(xf.to_screen(a), xf.to_screen(b));
                painter.rect_stroke(r, 0.0, accent, egui::StrokeKind::Middle);
            }
        }
        crate::planview::Tool::Circle => {
            let d = &state.details;
            if d.view != Some(view) || d.path.is_empty() {
                return;
            }
            let c = d.path[0];
            let thin = Stroke::new(1.0, crate::theme::interaction());
            // the radius: from the centre to the pointer, then to where
            // the arc starts and ends
            let mut d = d.clone();
            let item = match (d.path.len(), hover) {
                (1, Some(h)) => {
                    d.path.push(h);
                    circle_item(view, &d, None)
                }
                (2, _) => circle_item(view, &d, None),
                (_, h) => circle_item(view, &d, h),
            };
            let centre = xf.to_screen(c);
            painter.circle_stroke(centre, 3.0, thin);
            if let (Some(h), Some((cc, r))) = (hover, circle_now(&d)) {
                let on = onto(cc, r, h);
                painter.line_segment([centre, xf.to_screen(on)], thin);
                if d.path.len() >= 3 {
                    painter.line_segment([centre, xf.to_screen(d.path[2])], thin);
                }
            }
            if let Some(item) = item {
                let look = creabim_core::styles::active_pack(model).membranes;
                for it in creabim_geom::detail::detail_items(ElementId::new(), &item, mm, look) {
                    crate::planview::draw_item(painter, xf, &it, true, mm);
                }
            }
        }
        t if drafts(t) => {
            let d = &state.details;
            if d.view != Some(view) || d.path.is_empty() {
                return;
            }
            let mut pts = d.path.clone();
            pts.extend(hover);
            // the side as it will be with the pointer's point added
            let mut next = d.clone();
            next.path = pts.clone();
            next.off.resize(pts.len(), DVec2::ZERO);
            let kind = kind_now(state);
            let mut item = DetailItem::new(view, kind, pts);
            item.width = if kind.is_drafted() { 0.0 } else { d.width };
            item.flip = next.clicked_right();
            // a fill in its material, its area and perimeter as they come
            // out; a line until it has three corners
            if let DetailKind::Fill(f) = &item.kind {
                if item.points.len() < 3 {
                    let pts: Vec<egui::Pos2> =
                        item.points.iter().map(|p| xf.to_screen(*p)).collect();
                    painter.add(egui::Shape::line(pts, accent));
                    return;
                }
                let m = creabim_geom::detail::fill_material(model, f);
                let o = crate::planview::Ovr {
                    clear: creabim_geom::detail::fill_clear(&item),
                    ..Default::default()
                };
                for it in creabim_geom::detail::fill_items(ElementId::new(), &item, f, m, mm) {
                    crate::planview::draw_item_with(painter, xf, &it, false, mm, &o);
                }
                let mut ring: Vec<egui::Pos2> =
                    item.points.iter().map(|p| xf.to_screen(*p)).collect();
                ring.push(ring[0]);
                painter.add(egui::Shape::line(ring, accent));
                return;
            }
            let look = creabim_core::styles::active_pack(model).membranes;
            for it in creabim_geom::detail::detail_items(ElementId::new(), &item, mm, look) {
                crate::planview::draw_item(painter, xf, &it, true, mm);
            }
        }
        _ => {}
    }
}

/// A component's settings in Properties; returns the edit's name when one
/// changed.
pub fn detail_fields(ui: &mut egui::Ui, d: &mut DetailItem) -> &'static str {
    let mut label = "";
    egui::ComboBox::from_id_salt("detail.kind")
        .icon(crate::props::combo_icon)
        .selected_text(crate::i18n::tw(d.kind.label()))
        .show_ui(ui, |ui| {
            // a drafted line, arc or curve can always be turned back into
            // one, in the pen and line type it had (or the usual ones)
            let look = d.kind.line_look().copied().unwrap_or_default();
            // a circle's points are its centre, start and end, a point's
            // just one: each stays what it is
            // (and a fill keeps its material, outline and texts)
            let circle = matches!(
                d.kind,
                DetailKind::Circle(_) | DetailKind::Point(_) | DetailKind::Fill(_)
            );
            let kinds = [
                DetailKind::Line(look),
                DetailKind::Arc(look),
                DetailKind::Curve(look),
            ]
            .into_iter()
            .chain(DetailKind::ALL)
            .filter(|_| !circle)
            .chain(circle.then_some(d.kind));
            for k in kinds {
                // an arc needs three points
                if d.points.len() < k.min_points() {
                    continue;
                }
                if ui
                    .selectable_label(d.kind.same(k), crate::i18n::tw(k.label()))
                    .clicked()
                    && !d.kind.same(k)
                {
                    d.kind = k;
                    if d.width <= 0.0 {
                        d.width = k.default_width();
                    }
                    label = "Detail kind";
                }
            }
        });
    if !matches!(
        d.kind,
        DetailKind::Membrane
            | DetailKind::Region { .. }
            | DetailKind::BreakLine
            | DetailKind::Line(_)
            | DetailKind::Arc(_)
            | DetailKind::Curve(_)
            | DetailKind::Circle(_)
            | DetailKind::Point(_)
            | DetailKind::Fill(_)
    ) {
        crate::props::flow(ui, |ui| {
            ui.label(crate::i18n::t("Width"));
            if ui
                .add(crate::units::drag(&mut d.width).range(0.0..=5.0))
                .changed()
            {
                label = "Detail width";
            }
        });
    }
    if matches!(d.kind, DetailKind::Membrane)
        && crate::props::switch(ui, &mut d.flip, "On the other side")
            .on_hover_text(crate::i18n::t("A membrane lies just off the line it follows, on the side it was clicked. This puts it on the other side."))
            .changed()
    {
        label = "Membrane side";
    }
    match &mut d.kind {
        DetailKind::Repeat { module, joint } => {
            crate::props::flow(ui, |ui| {
                ui.label(crate::i18n::t("Unit"));
                if ui
                    .add(crate::units::drag(module).range(0.005..=5.0))
                    .changed()
                {
                    label = "Detail unit";
                }
                ui.label(crate::i18n::t("Joint"));
                if ui.add(crate::units::drag(joint).range(0.0..=0.5)).changed() {
                    label = "Detail joint";
                }
            });
        }
        DetailKind::Line(look)
        | DetailKind::Arc(look)
        | DetailKind::Curve(look)
        | DetailKind::Point(look) => {
            if line_look_ui(ui, look) {
                label = "Line look";
            }
        }
        DetailKind::Circle(look) => {
            if line_look_ui(ui, look) {
                label = "Line look";
            }
            label = match circle_fields(ui, d) {
                "" => label,
                l => l,
            };
        }
        DetailKind::Fill(f) => {
            if let Some(l) = fill_look_ui(ui, f) {
                label = l;
            }
        }
        DetailKind::Region { hatch } => {
            egui::ComboBox::from_id_salt("detail.hatch")
                .icon(crate::props::combo_icon)
                .selected_text(crate::i18n::tw(hatch.label()))
                .show_ui(ui, |ui| {
                    for h in Hatch::ALL {
                        if ui
                            .selectable_value(hatch, h, crate::i18n::tw(h.label()))
                            .changed()
                        {
                            label = "Detail hatch";
                        }
                    }
                });
        }
        _ => {}
    }
    if matches!(d.kind, DetailKind::Fill(_)) {
        let (a, p) = creabim_geom::detail::fill_texts(d);
        ui.label(
            egui::RichText::new(crate::i18n::tr(&format!(
                "{} corners. {a}, {p}. A fill is drafting: it shows in this view only, never in 3D, schedules or IFC.",
                d.points.len()
            )))
            .weak(),
        );
        return label;
    }
    ui.label(
        egui::RichText::new(crate::i18n::tr(&format!(
            "{} points, {} long. Detail components are drafting: they show in this view only, never in 3D, schedules or IFC.",
            d.points.len(),
            crate::units::len(d.length())
        )))
        .weak(),
    );
    label
}

/// A circle's radius, whole or an arc, and which way round the arc goes;
/// returns the edit's name when one changed.
fn circle_fields(ui: &mut egui::Ui, d: &mut DetailItem) -> &'static str {
    let Some((c, r, a0, _)) = d.circle() else {
        return "";
    };
    let mut label = "";
    let mut radius = r;
    crate::props::flow(ui, |ui| {
        ui.label(crate::i18n::t("Radius"));
        if ui
            .add(crate::units::drag(&mut radius).range(0.001..=1000.0))
            .changed()
        {
            label = "Circle radius";
        }
    });
    if !label.is_empty() {
        d.set_radius(radius);
    }
    let mut whole = d.is_whole_circle();
    if crate::props::switch(ui, &mut whole, "Whole circle")
        .on_hover_text(crate::i18n::t(
            "Off: a half circle from its start, its end then moved by its grip.",
        ))
        .changed()
    {
        // a whole circle opened: half of it, from its start
        let end = if whole {
            d.points[1]
        } else {
            c + DVec2::from_angle(a0 + std::f64::consts::PI) * r
        };
        if let Some(e) = d.points.get_mut(2) {
            *e = end;
        }
        label = "Whole circle";
    }
    if !whole
        && crate::props::switch(ui, &mut d.flip, "Clockwise")
            .on_hover_text(crate::i18n::t(
                "The arc goes round from its start to its end the other way.",
            ))
            .changed()
    {
        label = "Arc direction";
    }
    label
}

/// A fill's look (all but its material, which the app picks): its hatch,
/// its background, its outline and the area and perimeter it writes, each
/// on or off; returns the edit's name when one changed.
pub fn fill_look_ui(ui: &mut egui::Ui, f: &mut creabim_core::FillLook) -> Option<&'static str> {
    use creabim_core::FillBack;
    let mut label = None;
    if crate::props::switch(ui, &mut f.hatch, crate::i18n::t("Hatch"))
        .on_hover_text(crate::i18n::t(
            "Off: no hatch, only the background (if any), the outline and the texts.",
        ))
        .changed()
    {
        label = Some("Fill hatch");
    }
    crate::props::flow(ui, |ui| {
        ui.label(crate::i18n::t("Background"));
        egui::ComboBox::from_id_salt("fill.back")
            .icon(crate::props::combo_icon)
            .selected_text(crate::i18n::tw(f.back.label()))
            .show_ui(ui, |ui| {
                for b in FillBack::ALL {
                    let on = f.back.same(b);
                    if ui
                        .selectable_label(on, crate::i18n::tw(b.label()))
                        .clicked()
                        && !on
                    {
                        f.back = b;
                        label = Some("Fill background");
                    }
                }
            });
        if let FillBack::Own(c) = &mut f.back {
            if ui.color_edit_button_srgb(c).changed() {
                label = Some("Fill background");
            }
        }
    });
    if crate::props::switch(ui, &mut f.outline, crate::i18n::t("Outline"))
        .on_hover_text(crate::i18n::t(
            "The fill's edge drawn as a line, in the pen and line type below.",
        ))
        .changed()
    {
        label = Some("Fill outline");
    }
    if f.outline && line_look_ui(ui, &mut f.line) {
        label = Some("Fill outline");
    }
    for (per, name) in [(false, "Area"), (true, "Perimeter")] {
        let t = if per { &mut f.perimeter } else { &mut f.area };
        let shown = if per {
            "Show the perimeter"
        } else {
            "Show the area"
        };
        if crate::props::switch(ui, &mut t.show, crate::i18n::t(shown))
            .on_hover_text(crate::i18n::t(
                "Written in the fill and kept up to date as it changes; drag it by its grip.",
            ))
            .changed()
        {
            label = Some(name);
        }
        if !t.show {
            continue;
        }
        if crate::props::switch(ui, &mut t.back, crate::i18n::t("Text background"))
            .on_hover_text(crate::i18n::t(
                "The text on a patch of paper, covering the hatch under it.",
            ))
            .changed()
        {
            label = Some(name);
        }
        if t.at.is_some()
            && ui
                .small_button(crate::i18n::t("To the middle"))
                .on_hover_text(crate::i18n::t(
                    "Put the text back in the middle of the fill.",
                ))
                .clicked()
        {
            t.at = None;
            label = Some(name);
        }
    }
    label
}

/// A drafted line's pen and line type as two pickers; true when one
/// changed.
pub fn line_look_ui(ui: &mut egui::Ui, look: &mut creabim_core::LineLook) -> bool {
    let mut changed = false;
    crate::props::flow(ui, |ui| {
        ui.label(crate::i18n::t("Line type"));
        egui::ComboBox::from_id_salt("detail.linetype")
            .icon(crate::props::combo_icon)
            .selected_text(crate::i18n::tw(look.kind.label()))
            .show_ui(ui, |ui| {
                for k in creabim_core::LineType::ALL {
                    changed |= ui
                        .selectable_value(&mut look.kind, k, crate::i18n::tw(k.label()))
                        .changed();
                }
            });
    });
    crate::props::flow(ui, |ui| {
        ui.label(crate::i18n::t("Pen"));
        egui::ComboBox::from_id_salt("detail.linepen")
            .icon(crate::props::combo_icon)
            .selected_text(pen_text(look.pen))
            .show_ui(ui, |ui| {
                for p in creabim_core::LinePen::ALL {
                    changed |= ui.selectable_value(&mut look.pen, p, pen_text(p)).changed();
                }
            });
    });
    changed
}

/// A pen as offered: its name and width, "Thin (0,15 mm)".
pub fn pen_text(p: creabim_core::LinePen) -> String {
    format!(
        "{} ({} mm)",
        crate::i18n::t(p.label()),
        format!("{:.2}", p.mm()).replace('.', ",")
    )
}

fn name_of(model: &Model, id: ElementId) -> String {
    model
        .get(id)
        .map_or("(missing)".to_string(), |e| e.name.clone())
}

/// What a junction rule's winner is called, for `a` and `b`.
pub fn winner_label(model: &Model, rule: &JoinRule, w: JoinWinner) -> String {
    match w {
        JoinWinner::Auto => "Automatic (by layer priority)".into(),
        JoinWinner::First => format!("{} cuts through", name_of(model, rule.a)),
        JoinWinner::Second => format!("{} cuts through", name_of(model, rule.b)),
    }
}

/// A junction rule in Properties.
pub fn join_fields(ui: &mut egui::Ui, model: &Model, j: &mut JoinRule) -> &'static str {
    let mut label = "";
    ui.label(crate::i18n::tr(&format!(
        "How {} and {} join where they meet in plans and sections.",
        name_of(model, j.a),
        name_of(model, j.b)
    )));
    if crate::props::switch(ui, &mut j.cleanup, "Clean up the junction")
        .on_hover_text(crate::i18n::t(
            "Off: both are drawn whole where they overlap, with their own outlines.",
        ))
        .changed()
    {
        label = "Junction cleanup";
    }
    ui.add_enabled_ui(j.cleanup, |ui| {
        let rule = *j;
        for w in JoinWinner::ALL {
            if ui
                .radio_value(&mut j.winner, w, winner_label(model, &rule, w))
                .changed()
            {
                label = "Junction winner";
            }
        }
    });
    label
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::planview::Tool;

    /// A few pixels at an ordinary zoom, in metres.
    const TOL: f64 = 0.004;

    #[test]
    fn a_short_line_is_drawn_too() {
        let (mut doc, section) = doc_with_section();
        let mut state = PlanState::default();
        state.tool = Tool::Line;
        let mut sel = Selection::default();
        let p = DVec2::new;
        // 5 cm and 1 cm long: once dropped as a click on the first point
        for q in [p(0.0, 0.0), p(0.05, 0.0), p(1.0, 0.0), p(1.0, 0.01)] {
            detail_click(&mut doc, section, q, q, TOL, &mut state, &mut sel).unwrap();
        }
        let l = lines(&doc);
        assert_eq!(l.len(), 2);
        assert!((l[0].points[1] - l[0].points[0]).length() > 0.009);
    }

    fn doc_with_section() -> (Document, ElementId) {
        let mut doc = Document::new();
        let v = Element::new(
            "Section A",
            ElementKind::View(View::section(DVec2::ZERO, DVec2::new(5.0, 0.0), 3.0, true)),
        );
        let id = v.id;
        doc.commit(Transaction::new("setup").insert(v)).unwrap();
        (doc, id)
    }

    #[test]
    fn a_callout_makes_a_detail_view_of_its_box() {
        let (mut doc, section) = doc_with_section();
        let mut state = PlanState::default();
        state.tool = Tool::Callout;
        let mut sel = Selection::default();
        let p = DVec2::new;
        assert_eq!(
            callout_click(&mut doc, section, p(2.0, 1.0), &mut state, &mut sel).unwrap(),
            None
        );
        let id = callout_click(&mut doc, section, p(1.0, 0.0), &mut state, &mut sel)
            .unwrap()
            .unwrap();
        let e = doc.model().get(id).unwrap();
        assert_eq!(e.name, "Detail 1");
        let ElementKind::View(v) = &e.kind else {
            panic!()
        };
        let c = v.callout.unwrap();
        assert_eq!((c.parent, c.lo, c.hi), (section, p(1.0, 0.0), p(2.0, 1.0)));
        assert_eq!(v.scale, 10.0);
        // undo takes it away again
        assert!(doc.undo());
        assert!(doc.model().get(id).is_none());
    }

    #[test]
    fn the_detail_tool_draws_a_path_and_finishes_on_the_last_point() {
        let (mut doc, section) = doc_with_section();
        let mut state = PlanState::default();
        state.details.pick(DetailKind::Membrane);
        let mut sel = Selection::default();
        let p = DVec2::new;
        for q in [p(0.0, 0.0), p(1.0, 0.0), p(1.0, 0.5), p(1.0, 0.5)] {
            detail_click(&mut doc, section, q, q, TOL, &mut state, &mut sel).unwrap();
        }
        let items: Vec<&DetailItem> = doc
            .model()
            .iter()
            .filter_map(|e| match &e.kind {
                ElementKind::Detail(d) => Some(d),
                _ => None,
            })
            .collect();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].points.len(), 3);
        assert_eq!(items[0].view, section);
        assert!(state.details.path.is_empty());
    }

    #[test]
    fn a_membrane_lies_on_the_side_it_was_clicked_and_esc_keeps_it() {
        let (mut doc, section) = doc_with_section();
        let mut state = PlanState::default();
        state.tool = Tool::Detail;
        state.details.pick(DetailKind::Membrane);
        let mut sel = Selection::default();
        let p = DVec2::new;
        // clicked just below a level line drawn left to right: its right
        for q in [p(0.0, 0.0), p(2.0, 0.0)] {
            detail_click(
                &mut doc,
                section,
                q,
                q - p(0.0, 0.003),
                TOL,
                &mut state,
                &mut sel,
            )
            .unwrap();
        }
        assert!(state
            .status
            .as_deref()
            .unwrap()
            .contains("2 points. Enter to finish"));
        // Esc (or another tool) keeps it
        assert!(keep(&mut doc, &mut state, &mut sel));
        let d = doc
            .model()
            .iter()
            .find_map(|e| match &e.kind {
                ElementKind::Detail(d) => Some(d.clone()),
                _ => None,
            })
            .unwrap();
        assert!(d.flip);
        assert_eq!(d.points.len(), 2);
        // one point is not enough to keep
        detail_click(
            &mut doc,
            section,
            p(0.0, 1.0),
            p(0.0, 1.0),
            TOL,
            &mut state,
            &mut sel,
        )
        .unwrap();
        assert!(!keep(&mut doc, &mut state, &mut sel));
    }

    fn lines(doc: &Document) -> Vec<DetailItem> {
        doc.model()
            .iter()
            .filter_map(|e| match &e.kind {
                ElementKind::Detail(d) if matches!(d.kind, DetailKind::Line(_)) => Some(d.clone()),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn the_line_tool_makes_a_line_of_every_two_clicks_in_its_look() {
        let (mut doc, section) = doc_with_section();
        let mut state = PlanState::default();
        state.tool = Tool::Line;
        state.details.line = creabim_core::LineLook {
            pen: creabim_core::LinePen::VeryThick,
            kind: creabim_core::LineType::DashDot,
        };
        let mut sel = Selection::default();
        let p = DVec2::new;
        for q in [p(0.0, 0.0), p(2.0, 0.0), p(0.0, 1.0), p(2.0, 1.0)] {
            detail_click(&mut doc, section, q, q, TOL, &mut state, &mut sel).unwrap();
        }
        let l = lines(&doc);
        assert_eq!(l.len(), 2);
        assert!(l.iter().all(|d| d.points.len() == 2 && d.width == 0.0));
        assert_eq!(l[0].kind, DetailKind::Line(state.details.line));
        // the Detail tool still draws what it had picked
        state.tool = Tool::Detail;
        assert_eq!(kind_now(&state), DetailKind::Batt);
    }

    #[test]
    fn the_polyline_tool_goes_on_until_finished_and_closes_on_its_first_point() {
        let (mut doc, section) = doc_with_section();
        let mut state = PlanState::default();
        state.tool = Tool::Polyline;
        let mut sel = Selection::default();
        let p = DVec2::new;
        for q in [p(0.0, 0.0), p(2.0, 0.0), p(2.0, 1.0)] {
            detail_click(&mut doc, section, q, q, TOL, &mut state, &mut sel).unwrap();
        }
        assert!(lines(&doc).is_empty());
        assert_eq!(last_point(&state, section), Some(p(2.0, 1.0)));
        // Enter, a double-click or Esc finish it
        assert!(keep(&mut doc, &mut state, &mut sel));
        assert_eq!(lines(&doc)[0].points.len(), 3);
        // a second one, closed on its first point
        for q in [p(0.0, 2.0), p(2.0, 2.0), p(2.0, 3.0), p(0.0, 2.0)] {
            detail_click(&mut doc, section, q, q, TOL, &mut state, &mut sel).unwrap();
        }
        let l = lines(&doc);
        assert_eq!(l.len(), 2);
        let closed = l.iter().find(|d| d.points.len() == 4).unwrap();
        assert_eq!(closed.points.first(), closed.points.last());
        assert!(state.details.path.is_empty());
    }

    #[test]
    fn the_arc_tool_takes_three_points_and_the_curve_closes_on_its_first() {
        let (mut doc, section) = doc_with_section();
        let mut state = PlanState::default();
        state.tool = Tool::Arc;
        let mut sel = Selection::default();
        let p = DVec2::new;
        for q in [p(0.0, 0.0), p(2.0, 0.0), p(1.0, 1.0)] {
            detail_click(&mut doc, section, q, q, TOL, &mut state, &mut sel).unwrap();
        }
        let all: Vec<DetailItem> = doc
            .model()
            .iter()
            .filter_map(|e| match &e.kind {
                ElementKind::Detail(d) => Some(d.clone()),
                _ => None,
            })
            .collect();
        assert_eq!(all.len(), 1);
        assert!(matches!(all[0].kind, DetailKind::Arc(_)));
        assert_eq!(all[0].points.len(), 3);
        state.tool = Tool::Curve;
        for q in [p(0.0, 2.0), p(2.0, 2.0), p(2.0, 3.0), p(0.0, 2.0)] {
            detail_click(&mut doc, section, q, q, TOL, &mut state, &mut sel).unwrap();
        }
        let curve = doc
            .model()
            .iter()
            .find_map(|e| match &e.kind {
                ElementKind::Detail(d) if matches!(d.kind, DetailKind::Curve(_)) => Some(d.clone()),
                _ => None,
            })
            .unwrap();
        assert_eq!(curve.points.len(), 4);
        assert_eq!(curve.points.first(), curve.points.last());
    }

    fn details(doc: &Document) -> Vec<DetailItem> {
        doc.model()
            .iter()
            .filter_map(|e| match &e.kind {
                ElementKind::Detail(d) => Some(d.clone()),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn a_circle_is_its_centre_its_radius_then_its_start_and_end() {
        let (mut doc, section) = doc_with_section();
        let mut state = PlanState::default();
        state.tool = Tool::Circle;
        let mut sel = Selection::default();
        let p = DVec2::new;
        // centre, radius 1, start to the right, the pointer going round
        // anticlockwise to the top, then the end clicked there
        for q in [p(2.0, 1.0), p(2.0, 2.0), p(4.0, 1.0)] {
            detail_click(&mut doc, section, q, q, TOL, &mut state, &mut sel).unwrap();
        }
        for a in [10.0f64, 45.0, 80.0, 90.0] {
            let h = p(2.0, 1.0) + DVec2::from_angle(a.to_radians()) * 1.5;
            follow(&mut state, section, Some(h));
        }
        let end = p(2.0, 3.0);
        detail_click(&mut doc, section, end, end, TOL, &mut state, &mut sel).unwrap();
        let all = details(&doc);
        assert_eq!(all.len(), 1);
        let c = &all[0];
        assert!(matches!(c.kind, DetailKind::Circle(_)));
        let (centre, r, a0, sweep) = c.circle().unwrap();
        assert!(centre.distance(p(2.0, 1.0)) < 1e-9);
        assert!(
            (r - 1.0).abs() < 1e-9,
            "the start is brought onto the radius"
        );
        assert!(a0.abs() < 1e-9);
        assert!((sweep - std::f64::consts::FRAC_PI_2).abs() < 1e-9);
        assert!((c.length() - std::f64::consts::FRAC_PI_2).abs() < 1e-9);
    }

    #[test]
    fn the_pointer_going_clockwise_or_space_turns_the_arc() {
        let (mut doc, section) = doc_with_section();
        let mut state = PlanState::default();
        state.tool = Tool::Circle;
        let mut sel = Selection::default();
        let p = DVec2::new;
        for q in [p(0.0, 0.0), p(1.0, 0.0), p(1.0, 0.0)] {
            detail_click(&mut doc, section, q, q, TOL, &mut state, &mut sel).unwrap();
        }
        // round clockwise to the top: three quarters of a turn
        for a in [-30.0f64, -120.0, -200.0, -270.0] {
            follow(&mut state, section, Some(DVec2::from_angle(a.to_radians())));
        }
        detail_click(
            &mut doc,
            section,
            p(0.0, 1.0),
            p(0.0, 1.0),
            TOL,
            &mut state,
            &mut sel,
        )
        .unwrap();
        let c = details(&doc).pop().unwrap();
        let (.., sweep) = c.circle().unwrap();
        assert!((sweep + 1.5 * std::f64::consts::PI).abs() < 1e-9, "{sweep}");
    }

    #[test]
    fn enter_after_the_radius_makes_a_whole_circle() {
        let (mut doc, section) = doc_with_section();
        let mut state = PlanState::default();
        state.tool = Tool::Circle;
        let mut sel = Selection::default();
        let p = DVec2::new;
        for q in [p(1.0, 1.0), p(1.0, 1.5)] {
            detail_click(&mut doc, section, q, q, TOL, &mut state, &mut sel).unwrap();
        }
        assert!(finishable(&state));
        finish(&mut doc, &mut state, &mut sel).unwrap();
        let c = details(&doc).pop().unwrap();
        assert!(c.is_whole_circle());
        let (_, r, _, sweep) = c.circle().unwrap();
        assert!((r - 0.5).abs() < 1e-9);
        assert!((sweep - std::f64::consts::TAU).abs() < 1e-9);
        assert!(state.details.path.is_empty());
    }

    #[test]
    fn a_circles_grips_move_it_or_turn_and_size_it() {
        let p = DVec2::new;
        let mut d = DetailItem::new(
            ElementId::new(),
            DetailKind::Circle(Default::default()),
            vec![p(0.0, 0.0), p(1.0, 0.0), p(0.0, 1.0)],
        );
        d.move_circle_point(0, p(2.0, 2.0));
        assert_eq!(d.points, vec![p(2.0, 2.0), p(3.0, 2.0), p(2.0, 3.0)]);
        // the end dragged out: radius 2, the start follows out
        d.move_circle_point(2, p(0.0, 2.0));
        let (c, r, a0, sweep) = d.circle().unwrap();
        assert!(c.distance(p(2.0, 2.0)) < 1e-9 && (r - 2.0).abs() < 1e-9);
        assert!(a0.abs() < 1e-9 && (sweep - std::f64::consts::PI).abs() < 1e-9);
        d.set_radius(0.5);
        assert!((d.circle().unwrap().1 - 0.5).abs() < 1e-9);
    }

    #[test]
    fn the_point_tool_puts_a_point_at_each_click() {
        let (mut doc, section) = doc_with_section();
        let mut state = PlanState::default();
        state.tool = Tool::Point;
        let mut sel = Selection::default();
        let p = DVec2::new;
        for q in [p(1.0, 1.0), p(2.0, 1.0)] {
            detail_click(&mut doc, section, q, q, TOL, &mut state, &mut sel).unwrap();
        }
        let all = details(&doc);
        assert_eq!(all.len(), 2);
        assert!(all
            .iter()
            .all(|d| matches!(d.kind, DetailKind::Point(_)) && d.points.len() == 1));
        // drawn as a cross of two strokes through it
        let items =
            creabim_geom::detail::detail_items(ElementId::new(), &all[0], 0.01, Default::default());
        assert_eq!(items.len(), 2);
    }
}
