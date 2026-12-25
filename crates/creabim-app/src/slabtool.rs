//! The Slab tool's ways of drawing a slab, picked in the tool options of
//! the top bar (or, with the classic panels, a small bar at a pane's
//! top-left corner): click a polygon (with arcs), drag out a rectangle,
//! fill the room under the pointer, or turn a flat sketch into a slab.

use crate::drawways::{self, Way};
use crate::outline::NEW_SLAB_THICKNESS;
use crate::planview::PlanState;
use crate::selection::Selection;
use creabim_core::{Document, Element, ElementId, ElementKind, Slab, Transaction};
use eframe::egui;
use glam::DVec2;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SlabMode {
    /// Click each corner; A and L switch between arcs and lines.
    #[default]
    Polygon,
    /// Two opposite corners.
    Rectangle,
    /// The first side, then how wide.
    Turned,
    /// The centre, then a point on it.
    Circle,
    /// The centre, then both semi-axes.
    Ellipse,
    /// A smooth closed curve through points.
    Curve,
    /// Click inside walls: the slab runs to their centre lines.
    FillRoom,
    /// Click a closed flat sketch; it is used up.
    FromSketch,
}

impl SlabMode {
    pub const ALL: [SlabMode; 8] = [
        SlabMode::Polygon,
        SlabMode::Rectangle,
        SlabMode::Turned,
        SlabMode::Circle,
        SlabMode::Ellipse,
        SlabMode::Curve,
        SlabMode::FillRoom,
        SlabMode::FromSketch,
    ];

    pub fn label(self) -> &'static str {
        match self {
            SlabMode::Polygon => "Polygon (1)",
            SlabMode::Rectangle => "Rectangle (2)",
            SlabMode::Turned => "Turned rectangle (5)",
            SlabMode::Circle => "Circle (6)",
            SlabMode::Ellipse => "Ellipse (7)",
            SlabMode::Curve => "Smooth curve (8)",
            SlabMode::FillRoom => "Fill room (3)",
            SlabMode::FromSketch => "From sketch (4)",
        }
    }

    fn key(self) -> egui::Key {
        match self {
            SlabMode::Polygon => egui::Key::Num1,
            SlabMode::Rectangle => egui::Key::Num2,
            SlabMode::Turned => egui::Key::Num5,
            SlabMode::Circle => egui::Key::Num6,
            SlabMode::Ellipse => egui::Key::Num7,
            SlabMode::Curve => egui::Key::Num8,
            SlabMode::FillRoom => egui::Key::Num3,
            SlabMode::FromSketch => egui::Key::Num4,
        }
    }

    /// [`SlabMode::hint`] for the tool drawing: a room or a ceiling is
    /// placed to the walls' faces, not their centre lines.
    pub fn hint_for(self, tool: crate::planview::Tool) -> &'static str {
        use crate::planview::Tool;
        match (tool, self) {
            (Tool::Room, SlabMode::FillRoom) => "Click inside walls: the room fills the space to their inner faces and follows them when they move.",
            (Tool::Room, SlabMode::FromSketch) => "Click inside a closed sketch lying flat: it becomes a room with its outline, and the sketch is used up.",
            (Tool::Ceiling, SlabMode::FillRoom) => "Click inside a room: the ceiling goes over it and follows it.",
            (Tool::Slab, SlabMode::FillRoom) => "Click inside a room: the slab fills it to the outer face of the outer walls' load-bearing layer and to the centre lines of the inner walls.",
            (Tool::Ceiling, SlabMode::FromSketch) => "Click inside a closed sketch lying flat: it becomes a ceiling with its outline, and the sketch is used up.",
            _ => self.hint(),
        }
    }

    pub fn hint(self) -> &'static str {
        match self {
            SlabMode::Polygon => "Click the slab's corners; click the first one again, or press Enter, to close it. A draws arcs (click the end, then a point on the arc), L lines. Esc or right-click takes back a point.",
            SlabMode::Rectangle => "Click two opposite corners.",
            SlabMode::Turned => "Click where its first side starts, where that side ends, then how wide it is.",
            SlabMode::Circle => "Click its centre, then a point on it, or type its radius.",
            SlabMode::Ellipse => "Click its centre, the end of one semi-axis, then the other.",
            SlabMode::Curve => "Click the points it passes through, then Enter, or the first point again.",
            SlabMode::FillRoom => "Click inside a room: the slab fills it to the centre lines of the walls around it.",
            SlabMode::FromSketch => "Click inside a closed sketch or a closed drafted shape: a slab with its outline. A sketch is used up, a drafted shape stays.",
        }
    }
}

fn top_bar_id() -> egui::Id {
    egui::Id::new("tool options in the top bar")
}

fn pick_id() -> egui::Id {
    egui::Id::new("slab mode picked")
}

/// Tool options are shown in the top bar's own row (the web interface)
/// rather than over the views; set each frame by the app.
pub fn set_options_in_top_bar(ctx: &egui::Context, on: bool) {
    ctx.data_mut(|d| d.insert_temp(top_bar_id(), on));
}

pub fn options_in_top_bar(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp(top_bar_id())).unwrap_or(false)
}

/// A mode, or how the next side is drawn, picked in the palette or the
/// top bar, for the next frame. A side makes it a polygon.
pub fn pick(ctx: &egui::Context, mode: Option<SlabMode>, side: Option<Way>) {
    ctx.data_mut(|d| d.insert_temp(pick_id(), (mode, side)));
}

/// The mode bar (and Line / Arc while clicking a polygon) in a pane's
/// top-left corner, and the 1–8, A and L keys. `modes` is false where only
/// Line / Arc apply (redrawing a slab outline). Choosing From sketch with a
/// flat closed sketch selected makes the slab at once. Returns a message
/// for the status bar when something changed.
pub fn controls(
    ui: &egui::Ui,
    rect: egui::Rect,
    pane: Option<ElementId>,
    modes: bool,
    doc: &mut Document,
    state: &mut PlanState,
    selection: &mut Selection,
) -> Option<String> {
    let ctx = ui.ctx().clone();
    let (mut mode, mut side) = (state.slab_mode, state.ways.side);
    let picked: Option<(Option<SlabMode>, Option<Way>)> =
        ctx.data_mut(|d| d.remove_temp(pick_id()));
    if let Some((m, a)) = picked {
        mode = m.filter(|_| modes).unwrap_or(mode);
        if let Some(a) = a {
            side = a;
            mode = SlabMode::Polygon;
        }
    }
    let lines = !modes || mode == SlabMode::Polygon;
    if !ctx.egui_wants_keyboard_input() && ui.rect_contains_pointer(rect) {
        ctx.input(|i| {
            if i.modifiers.command || i.modifiers.alt {
                return;
            }
            // digits typed while something is drawn are its size
            let fresh = state.outline.is_none() && state.pending.is_none();
            for m in SlabMode::ALL {
                if modes && fresh && i.key_pressed(m.key()) {
                    mode = m;
                }
            }
            if lines && i.key_pressed(egui::Key::A) {
                side = Way::Arc;
            }
            if lines && i.key_pressed(egui::Key::L) {
                side = Way::Line;
            }
        });
    }
    if !options_in_top_bar(&ctx) {
        egui::Area::new(egui::Id::new(("slab modes", pane)))
            .fixed_pos(rect.left_top() + egui::vec2(8.0, 8.0))
            .order(egui::Order::Foreground)
            .show(&ctx, |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    crate::props::flow(ui, |ui| {
                        if modes {
                            for m in SlabMode::ALL {
                                if ui
                                    .selectable_label(mode == m, crate::i18n::tw(m.label()))
                                    .clicked()
                                {
                                    mode = m;
                                }
                            }
                        }
                        if mode == SlabMode::Polygon || !modes {
                            if modes {
                                ui.separator();
                            }
                            if ui
                                .selectable_label(side == Way::Line, crate::i18n::tw("Line (L)"))
                                .clicked()
                            {
                                side = Way::Line;
                            }
                            if ui
                                .selectable_label(side == Way::Arc, crate::i18n::tw("Arc (A)"))
                                .clicked()
                            {
                                side = Way::Arc;
                            }
                            // A5-3: a sure way to close, whatever the pointer is on
                            let can = state.outline.as_ref().is_some_and(|o| o.points.len() >= 3);
                            if ui
                                .add_enabled(can, egui::Button::new(crate::i18n::t("Close (C)")))
                                .on_hover_text(crate::i18n::t(
                                    "Close the outline back to its first point",
                                ))
                                .clicked()
                            {
                                state.close_outline = true;
                            }
                        }
                    });
                });
            });
    }
    let mut msg = None;
    if side != state.ways.side {
        state.ways.side = side;
        if let Some(o) = state.outline.as_mut() {
            o.arc_end = None;
        }
        msg = Some(
            match side {
                Way::Arc => "Arc: click its end, then a point it passes through.",
                Way::ArcCentre => "Arc about a centre: click its centre, then its end.",
                Way::ArcTangent => "Tangent arc: click its end.",
                _ => "Line: click the next corner.",
            }
            .to_string(),
        );
    }
    if mode != state.slab_mode {
        state.slab_mode = mode;
        // a half-drawn slab of the old kind is dropped
        state.pending = None;
        state.ways.reset();
        if state.outline.as_ref().is_some_and(|o| o.target.is_none()) {
            state.outline = None;
        }
        msg = Some(mode.hint_for(state.tool).to_string());
        if mode == SlabMode::FromSketch {
            if let Some(id) = selection.active {
                if matches!(
                    doc.model().get(id).map(|e| &e.kind),
                    Some(ElementKind::Sketch(_))
                ) {
                    let roof = (state.tool == crate::planview::Tool::Roof)
                        .then_some((state.members.roof_shape, state.members.roof_pitch));
                    msg = Some(match from_sketch(doc, id, selection, roof) {
                        Ok(m) | Err(m) => m,
                    });
                }
            }
        }
    }
    msg
}

/// Make a slab of the closed flat sketch `id`, which is used up.
pub fn from_sketch(
    doc: &mut Document,
    id: ElementId,
    selection: &mut Selection,
    roof: Option<(creabim_core::RoofShape, f64)>,
) -> Result<String, String> {
    let Some(ElementKind::Sketch(sk)) = doc.model().get(id).map(|e| &e.kind) else {
        return Err("That isn't a sketch.".into());
    };
    let slab = creabim_core::slab_from_sketch(doc.model(), sk, NEW_SLAB_THICKNESS)?;
    let e = match roof {
        Some((shape, pitch)) => crate::memberstool::roof_from_slab(&slab, shape, pitch),
        None => Element::new("Slab", ElementKind::Slab(slab)),
    };
    let what = if roof.is_some() { "roof" } else { "slab" };
    let sid = e.id;
    let tx = Transaction::new(format!("{} from sketch", e.name))
        .remove_cascade(doc.model(), id)
        .insert(e);
    doc.commit(tx).map_err(|e| e.to_string())?;
    selection.only(sid);
    Ok(format!(
        "The sketch is now a {what}, on the sketch's plane. Ctrl+Z to undo."
    ))
}

/// The closed flat sketch whose outline is around plan point `p`: one on
/// `level` first, else the nearest in height to it.
fn sketch_around(doc: &Document, level: ElementId, p: DVec2) -> Option<ElementId> {
    let model = doc.model();
    let elevation =
        |l: Option<ElementId>| l.and_then(|l| model.level(l)).map_or(0.0, |l| l.elevation);
    let z = elevation(Some(level));
    model
        .iter()
        .filter_map(|e| {
            let ElementKind::Sketch(sk) = &e.kind else {
                return None;
            };
            if !sk.closed || sk.plane.normal().z.abs() < 0.999 {
                return None;
            }
            let outline: Vec<DVec2> = sk.model_points().iter().map(|q| q.truncate()).collect();
            if !inside(&outline, p) {
                return None;
            }
            let off = (sk.plane.origin.z + elevation(sk.level) - z).abs();
            Some((e.id, sk.level != Some(level), off))
        })
        .min_by(|a, b| {
            (a.1, a.2)
                .partial_cmp(&(b.1, b.2))
                .unwrap_or(std::cmp::Ordering::Equal)
        })
        .map(|(id, _, _)| id)
}

fn inside(poly: &[DVec2], p: DVec2) -> bool {
    let mut inside = false;
    let n = poly.len();
    for i in 0..n {
        let (a, b) = (poly[i], poly[(i + 1) % n]);
        if (a.y > p.y) != (b.y > p.y) && p.x < a.x + (p.y - a.y) / (b.y - a.y) * (b.x - a.x) {
            inside = !inside;
        }
    }
    inside
}

/// An outline of what the tool in hand makes, begun at `p`.
fn new_outline(
    doc: &Document,
    level: ElementId,
    p: DVec2,
    state: &PlanState,
) -> crate::outline::Outline {
    let mut o = crate::outline::Outline::new_slab(doc.model(), level, p);
    if state.tool == crate::planview::Tool::Roof {
        o.roof = Some((state.members.roof_shape, state.members.roof_pitch));
    }
    o.shaft = state.tool == crate::planview::Tool::Shaft;
    o.space = crate::roomtool::Space::of_state(state);
    o.place = state.members.place;
    let cat = if o.roof.is_some() {
        creabim_core::TypeCategory::Roof
    } else {
        creabim_core::TypeCategory::Slab
    };
    o.make = crate::partstool::make_for(state);
    o.of_type = state
        .types
        .get(&cat)
        .copied()
        .filter(|_| !o.shaft && o.make.is_none());
    o
}

/// Make what the tool in hand makes of a whole closed shape.
fn finish_path(
    doc: &mut Document,
    level: ElementId,
    path: creabim_core::drawpath::DrawnPath,
    state: &mut PlanState,
    selection: &mut Selection,
) -> Result<(), creabim_core::ModelError> {
    let Some(&first) = path.points.first() else {
        return Ok(());
    };
    let mut o = new_outline(doc, level, first, state);
    o.points = path.points;
    o.bulges = path.bulges;
    let (msg, id) = o.finish(doc, true)?;
    if let Some(id) = id {
        selection.only(id);
    }
    state.status = Some(msg);
    Ok(())
}

/// The keys of a whole shape being drawn: Enter, C or a double-click makes
/// a smooth outline of its points, Backspace takes one back.
pub fn shape_keys(
    ctx: &egui::Context,
    doc: &mut Document,
    level: ElementId,
    double: bool,
    state: &mut PlanState,
    selection: &mut Selection,
) -> Option<creabim_core::ModelError> {
    if !state.tool.draws_outline()
        || state.ways.clicks.is_empty()
        || ctx.egui_wants_keyboard_input()
    {
        return None;
    }
    let way = drawways::way_of(state.slab_mode)?;
    let none = egui::Modifiers::NONE;
    let (done, back) = ctx.input_mut(|i| {
        (
            i.consume_key(none, egui::Key::Enter) | i.consume_key(none, egui::Key::C),
            i.consume_key(none, egui::Key::Backspace),
        )
    });
    if back {
        drawways::click_back(way, state);
    } else if (done || double) && way == Way::Curve && state.ways.clicks.len() >= 3 {
        let first = state.ways.clicks[0];
        let path = drawways::shape_step(way, first, state)?;
        return finish_path(doc, level, path, state, selection).err();
    }
    None
}

/// A click with the Slab tool on `level` at plan point `p`, in any mode.
pub fn click(
    doc: &mut Document,
    level: ElementId,
    p: DVec2,
    state: &mut PlanState,
    selection: &mut Selection,
) -> Result<(), creabim_core::ModelError> {
    // an edge zone is only a line or a polyline (George 2026-11-28)
    if state.tool == crate::planview::Tool::UfhZone
        && matches!(
            state.ufh_zone,
            crate::roomtool::UfhZone::Edge
                | crate::roomtool::UfhZone::Route
                | crate::roomtool::UfhZone::AirRoute
        )
    {
        state.slab_mode = SlabMode::Polygon;
        state.pending = None;
    }
    if drawways::hold_click(doc.model(), level, p, state) {
        return Ok(());
    }
    if let Some(way) = drawways::way_of(state.slab_mode) {
        if let Some(path) = drawways::shape_step(way, p, state) {
            return finish_path(doc, level, path, state, selection);
        }
        return Ok(());
    }
    match state.slab_mode {
        SlabMode::Rectangle
        | SlabMode::Turned
        | SlabMode::Circle
        | SlabMode::Ellipse
        | SlabMode::Curve => Ok(()),
        SlabMode::Polygon => {
            let o = new_outline(doc, level, p, state);
            state.outline = Some(o);
            state.status = state.outline.as_ref().map(|o| o.hint(state.ways.side));
            Ok(())
        }
        SlabMode::FillRoom => {
            if let Some(space) = crate::roomtool::Space::of_state(state) {
                state.status = Some(crate::roomtool::fill(
                    doc,
                    space,
                    level,
                    p,
                    &{ state.members.place },
                    selection,
                )?);
                return Ok(());
            }
            // a slab with its floor on it reaches the outer walls' cores
            let slab = state.tool == crate::planview::Tool::Slab;
            let found = if slab {
                creabim_core::room_outline_to_core(doc.model(), level, p)
            } else {
                creabim_core::room_outline(doc.model(), level, p)
            };
            let Some(outline) = found else {
                state.status = Some(
                    "Not closed: the walls here leave a gap (shown in red), so there's no room to fill. Close it, or draw the outline (1 Polygon, 2 Rectangle, 4 From sketch).".into(),
                );
                return Ok(());
            };
            if let Some(make) = crate::partstool::make_for(state) {
                let (msg, id) = crate::partstool::finish_outline(doc, level, outline, &make)?;
                selection.set(id);
                state.status = Some(msg);
                return Ok(());
            }
            let (e, label) = crate::memberstool::placed_outline_element(
                doc.model(),
                state,
                Slab::new(level, outline, NEW_SLAB_THICKNESS),
            );
            selection.only(e.id);
            state.status = Some(if slab {
                format!(
                    "{} added over the room: to the outer face of the outer walls' load-bearing layer, to the centre lines of the inner walls.",
                    e.name
                )
            } else {
                format!(
                    "{} added over the room, to the walls' centre lines.",
                    e.name
                )
            });
            doc.commit(Transaction::new(label).insert(e))
        }
        SlabMode::FromSketch => {
            let Some(id) = sketch_around(doc, level, p) else {
                // a closed line drafted in this plan does as well
                if let Some((_, path)) = drawways::shape_round(doc.model(), level, state.in_view, p)
                {
                    return finish_path(doc, level, path, state, selection);
                }
                state.status = Some(
                    "Click inside a closed sketch lying flat, or a closed shape drafted in this plan."
                        .into(),
                );
                return Ok(());
            };
            if let Some(make) = crate::partstool::make_for(state) {
                let Some(ElementKind::Sketch(sk)) = doc.model().get(id).map(|e| &e.kind) else {
                    return Ok(());
                };
                let slab = match creabim_core::slab_from_sketch(doc.model(), sk, NEW_SLAB_THICKNESS)
                {
                    Ok(s) => s,
                    Err(m) => {
                        state.status = Some(m);
                        return Ok(());
                    }
                };
                let (elements, label, msg) =
                    crate::partstool::from_outline(doc.model(), slab.level, slab.outline(), &make);
                selection.set(elements.last().map(|e| e.id));
                state.status = Some(msg);
                let mut tx = Transaction::new(label).remove_cascade(doc.model(), id);
                for e in elements {
                    tx = tx.insert(e);
                }
                return doc.commit(tx);
            }
            if let Some(space) = crate::roomtool::Space::of_state(state) {
                let Some(ElementKind::Sketch(sk)) = doc.model().get(id).map(|e| &e.kind) else {
                    return Ok(());
                };
                match creabim_core::slab_from_sketch(doc.model(), sk, NEW_SLAB_THICKNESS) {
                    Ok(slab) => {
                        state.status = Some(crate::roomtool::drawn(
                            doc,
                            space,
                            slab.level,
                            slab.outline(),
                            &{ state.members.place },
                            selection,
                        )?);
                    }
                    Err(m) => state.status = Some(m),
                }
                return Ok(());
            }
            if state.tool == crate::planview::Tool::Shaft {
                let Some(ElementKind::Sketch(sk)) = doc.model().get(id).map(|e| &e.kind) else {
                    return Ok(());
                };
                let slab = match creabim_core::slab_from_sketch(doc.model(), sk, NEW_SLAB_THICKNESS)
                {
                    Ok(s) => s,
                    Err(m) => {
                        state.status = Some(m);
                        return Ok(());
                    }
                };
                let e = crate::outline::shaft_from_outline(doc.model(), slab.level, slab.outline());
                selection.only(e.id);
                state.status = Some("The sketch is now a shaft. Ctrl+Z to undo.".into());
                let tx = Transaction::new("Shaft from sketch")
                    .remove_cascade(doc.model(), id)
                    .insert(e);
                return doc.commit(tx);
            }
            let roof = (state.tool == crate::planview::Tool::Roof)
                .then_some((state.members.roof_shape, state.members.roof_pitch));
            state.status = Some(match from_sketch(doc, id, selection, roof) {
                Ok(m) | Err(m) => m,
            });
            Ok(())
        }
    }
}

/// The sloped-slab rows of a slab's Properties (šikmá doska, George
/// 2026-12-10: "nevytváraj nový nástroj, len nastavenie"): on or off, the
/// slope in per cent, the edge whose top stays at the top offset (the
/// slope runs square to it) and, the same slope another way, how much the
/// top rises from that edge to the far side. True when the slab changed.
pub fn slope_rows(ui: &mut egui::Ui, s: &mut Slab) -> bool {
    let mut changed = false;
    let mut on = s.slope.is_some();
    if crate::props::switch(ui, &mut on, "Sloped slab")
        .on_hover_text(crate::i18n::t(
            "The top tilts: it stays at the top offset along the fixed edge and rises (or falls, for a negative slope) square to it. The thickness is square to the slope; the sides stay plumb. Plans, sections, 3D, the take-off and walls attached to it follow.",
        ))
        .changed()
    {
        if on {
            // a start the designer then sets: 2 % up from the first edge
            s.slope_from_edge(0, 2.0);
        } else {
            s.slope = None;
        }
        changed = true;
    }
    let Some(sl) = s.slope else {
        return changed;
    };
    let (edge, pct) = s.slope_edge().unwrap_or((0, sl.percent()));
    let mut p = pct;
    let typed = crate::props::row(ui, "Slab slope", |ui| {
        crate::props::fill(
            ui,
            egui::DragValue::new(&mut p)
                .speed(0.1)
                .range(-1000.0..=1000.0)
                .suffix(" %")
                .update_while_editing(false)
                // a decimal comma, as the rest of the app writes numbers
                .custom_formatter(|v, _| crate::i18n::num(v, 2))
                .custom_parser(|t| t.trim().replace(',', ".").parse().ok()),
        )
    })
    .on_hover_text(crate::i18n::t(
        "Rise of the top per 100 m in plan, square to the fixed edge: positive rises from the edge into the slab, negative falls.",
    ));
    if typed.changed() && (p - pct).abs() > 1e-12 {
        s.slope_from_edge(edge, p);
        changed = true;
    }
    // the edge that keeps the top offset, by number and length
    let n = s.boundary.len();
    let edge_text = |i: usize| {
        format!(
            "{} ({})",
            i + 1,
            crate::units::len(s.boundary[i].distance(s.boundary[(i + 1) % n]))
        )
    };
    let mut pick = None;
    crate::props::row(ui, "Fixed edge", |ui| {
        egui::ComboBox::from_id_salt("slab.slope_edge")
            .icon(crate::props::combo_icon)
            .selected_text(edge_text(edge))
            .width(ui.available_width())
            .show_ui(ui, |ui| {
                for i in 0..n {
                    if ui.selectable_label(i == edge, edge_text(i)).clicked() && i != edge {
                        pick = Some(i);
                    }
                }
            })
    })
    .response
    .on_hover_text(crate::i18n::t(
        "The edge along which the top stays at the top offset; edges are numbered from the slab's first corner, as drawn. The slope runs square to it.",
    ));
    if let Some(i) = pick {
        s.slope_from_edge(i, p);
        changed = true;
    }
    // the same slope as a height: from the fixed edge to the far side
    if let Some(sl) = s.slope {
        let dir = sl.g.normalize_or_zero();
        let across = s
            .outline()
            .iter()
            .map(|q| (*q - sl.at).dot(dir).abs())
            .fold(0.0, f64::max);
        let (_, pct) = s.slope_edge().unwrap_or((edge, sl.percent()));
        let mut rise = pct / 100.0 * across;
        let before = rise;
        if across > 1e-6
            && crate::props::row(ui, "Rise across", |ui| {
                crate::props::fill(ui, crate::units::drag(&mut rise).range(-100.0..=100.0))
            })
            .on_hover_text(crate::i18n::t(
                "How much higher the top lies at the slab's far side than at the fixed edge (negative: lower); typing it sets the slope.",
            ))
            .changed()
            && (rise - before).abs() > 1e-9
        {
            s.slope_from_edge(edge, rise / across * 100.0);
            changed = true;
        }
        if let Some(sl) = s.slope {
            crate::props::note(
                ui,
                format!(
                    "Slope {} %, that is {}°, across {}.",
                    crate::i18n::num(sl.percent(), 2),
                    crate::i18n::num(sl.degrees(), 2),
                    crate::units::len(across)
                ),
            );
        }
    }
    changed
}
