//! The Retaining wall tool (oporná stena, George 2026-12-22): click its
//! corner points, straight or in arcs with the palette of ways, and finish
//! with Enter or the last point again. The bar sets the stem, the L-shaped
//! footing and which side the high ground is on; the Properties hold the
//! rest. What it offers is after Lapin BIM's retaining walls (MIT License,
//! Copyright (c) 2026 Ciuntuc BIM Studio S.R.L.).

use crate::drawways::{self, Choice, Side, Way};
use crate::planview::PlanState;
use creabim_core::drawpath::DrawnPath;
use creabim_core::retaining::RetainingWall;
use creabim_core::{Document, Element, ElementId, ElementKind, Model, ModelError, Transaction};
use eframe::egui;
use glam::DVec2;

/// How close to a point clicked before a click takes it.
const NEAR: f64 = 0.05;
/// How far over the high ground a new one that follows the terrain ends.
const ABOVE: f64 = 0.1;

/// What the Retaining wall tool sets next.
#[derive(Clone, Debug)]
pub struct RetainingDraft {
    /// The path clicked so far.
    pub path: DrawnPath,
    /// The sizes of new ones.
    pub sizes: RetainingWall,
}

impl Default for RetainingDraft {
    fn default() -> Self {
        RetainingDraft {
            path: DrawnPath::default(),
            sizes: RetainingWall::new(ElementId::new(), DrawnPath::default()),
        }
    }
}

impl RetainingDraft {
    /// As `w` is, but for where it stands.
    pub fn like(&mut self, w: &RetainingWall) {
        self.sizes = w.clone();
    }

    /// The wall along `path`.
    pub fn make(&self, level: ElementId, path: DrawnPath) -> RetainingWall {
        let bare = RetainingWall::new(level, path);
        RetainingWall {
            level,
            points: bare.points,
            bulges: bare.bulges,
            closed: bare.closed,
            ..self.sizes.clone()
        }
    }
}

/// Which way the path leaves its last point.
fn dir(path: &DrawnPath) -> Option<DVec2> {
    path.pieces()
        .last()
        .map(|(a, b, k)| creabim_core::drawpath::end_direction(*a, *b, *k))
}

/// A click of the Retaining wall tool.
pub fn click(
    doc: &mut Document,
    level: ElementId,
    p: DVec2,
    state: &mut PlanState,
    selection: &mut crate::selection::Selection,
) -> Result<(), ModelError> {
    if drawways::hold_click(doc.model(), level, p, state) {
        return Ok(());
    }
    let path = &state.members.retaining.path;
    let Some(last) = path.points.last().copied() else {
        let hold = state.ways.hold;
        state.ways.reset();
        state.ways.hold = hold;
        state.ways.first = Some(p);
        state.members.retaining.path = DrawnPath::open(vec![p], vec![]);
        state.pending = Some(p);
        state.status = Some(hint(state).into());
        return Ok(());
    };
    let (first, n) = (path.points[0], path.points.len());
    if state.ways.held.is_none() {
        if n >= 2 && last.distance(p) < NEAR {
            return finish(doc, level, state, selection);
        }
        if state.ways.side == Way::Line && n >= 3 && first.distance(p) < 2.0 * NEAR {
            return close(doc, level, state, selection);
        }
    }
    let w = &state.ways;
    match drawways::side(w.side, last, dir(path), w.held, w.turn, p) {
        Side::Held(q) => {
            state.ways.held = Some(q);
            state.ways.turn = 0.0;
        }
        Side::Done(end, k) if last.distance(end) >= NEAR => {
            state.ways.held = None;
            state.ways.turn = 0.0;
            state.ways.hold = None;
            let path = &mut state.members.retaining.path;
            path.bulges.push(k);
            // an arc that ends where the path began closes it
            if n >= 2 && end.distance(first) < 2.0 * NEAR {
                path.closed = true;
                return finish(doc, level, state, selection);
            }
            path.points.push(end);
            state.ways.dir = dir(path);
            state.pending = Some(end);
        }
        _ => return Ok(()),
    }
    state.status = Some(hint(state).into());
    Ok(())
}

/// What the next click is.
fn hint(state: &PlanState) -> &'static str {
    match (state.ways.side, state.ways.held.is_some()) {
        (Way::Arc, false) => "Arc: click its end, then a point it passes through.",
        (Way::Arc, true) => "Arc: click a point it passes through, or type its radius.",
        (Way::ArcCentre, false) => "Arc about a centre: click its centre, then its end.",
        (Way::ArcCentre, true) => "Arc about a centre: click its end.",
        (Way::ArcTangent, _) => "Tangent arc: click its end.",
        _ => "Click the wall's next corner, or type a length. Enter or the last point again finishes it, C closes it up, Backspace takes a point back.",
    }
}

/// Back to where it began with a straight piece.
fn close(
    doc: &mut Document,
    level: ElementId,
    state: &mut PlanState,
    selection: &mut crate::selection::Selection,
) -> Result<(), ModelError> {
    let path = &mut state.members.retaining.path;
    if path.points.len() < 3 {
        return Ok(());
    }
    path.bulges.push(0.0);
    path.closed = true;
    finish(doc, level, state, selection)
}

/// Make the wall along the points clicked.
pub fn finish(
    doc: &mut Document,
    level: ElementId,
    state: &mut PlanState,
    selection: &mut crate::selection::Selection,
) -> Result<(), ModelError> {
    let path = std::mem::take(&mut state.members.retaining.path);
    state.pending = None;
    state.ways.reset();
    if path.points.len() < 2 {
        return Ok(());
    }
    let mut w = state.members.retaining.make(level, path);
    w.take_side(doc.model());
    state.status = Some(match w.problems(doc.model()).first() {
        Some(why) => (*why).to_string(),
        None => format!(
            "Added, {} long. The Properties set its sizes.",
            crate::units::len(w.quantities(doc.model()).length)
        ),
    });
    let e = Element::new("Retaining wall", ElementKind::RetainingWall(w));
    let id = e.id;
    doc.commit(Transaction::new("Draw retaining wall").insert(e))?;
    selection.only(id);
    Ok(())
}

/// Enter, C and Backspace while one is drawn. The error to show, if any.
pub fn keys(
    ctx: &egui::Context,
    doc: &mut Document,
    level: ElementId,
    state: &mut PlanState,
    selection: &mut crate::selection::Selection,
) -> Option<ModelError> {
    if state.members.retaining.path.points.is_empty() || ctx.egui_wants_keyboard_input() {
        return None;
    }
    let (enter, shut, back) = ctx.input_mut(|i| {
        let none = egui::Modifiers::NONE;
        (
            i.consume_key(none, egui::Key::Enter),
            i.consume_key(none, egui::Key::C),
            i.consume_key(none, egui::Key::Backspace),
        )
    });
    let r = if enter {
        finish(doc, level, state, selection)
    } else if shut {
        close(doc, level, state, selection)
    } else if back {
        step_back(state);
        Ok(())
    } else {
        return None;
    };
    ctx.request_repaint();
    r.err()
}

/// Take back the last click.
pub fn step_back(state: &mut PlanState) {
    if state.ways.hold.take().is_some() || state.ways.held.take().is_some() {
        return;
    }
    let path = &mut state.members.retaining.path;
    path.points.pop();
    path.bulges.pop();
    state.pending = path.points.last().copied();
    state.ways.dir = dir(path);
    if state.pending.is_none() {
        state.ways.reset();
    }
}

/// The rings to draw while the pointer is at `p`: the stem at its crown and
/// the footing under it, of what is clicked and the piece it would add.
pub fn ghost(model: &Model, level: ElementId, state: &PlanState, p: DVec2) -> Vec<Vec<DVec2>> {
    let d = &state.members.retaining;
    let mut path = d.path.clone();
    let Some(last) = path.points.last().copied() else {
        return vec![];
    };
    let w = &state.ways;
    let g = drawways::side_ghost(w.side, last, dir(&path), w.held, w.turn, p);
    if let Some((_, b, k)) = g.paths.first().and_then(|g| g.pieces().first().copied()) {
        if last.distance(b) > 0.02 {
            path.points.push(b);
            path.bulges.push(k);
        }
    }
    let mut own = d.make(level, path);
    if own.validate().is_err() {
        return vec![];
    }
    own.take_side(model);
    let mut out = own.footing_outlines(model);
    out.extend(own.stem(model, |_| Some(own.faces(0.0))));
    out
}

/// The ways of the palette.
pub fn choices(state: &PlanState) -> Vec<Choice> {
    Way::SIDES
        .iter()
        .enumerate()
        .map(|(i, w)| Choice {
            id: format!("retaining.way:{i}"),
            label: w.label(),
            hint: match w {
                Way::Line => "Click the wall's corners",
                Way::Arc => "The next piece is an arc: click its end, then a point on it",
                Way::ArcCentre => "The next piece is an arc: click its centre, then its end",
                _ => "The next piece goes on smoothly from the one before: click its end",
            },
            icon: w.icon(),
            on: state.ways.side == *w,
        })
        .collect()
}

/// A pick from the palette; false when it isn't the tool's.
pub fn action(state: &mut PlanState, head: &str, arg: &str) -> bool {
    if head != "retaining.way" {
        return false;
    }
    if let Some(w) = arg.parse::<usize>().ok().and_then(|i| Way::SIDES.get(i)) {
        state.ways.side = *w;
        state.ways.held = None;
        state.ways.turn = 0.0;
        state.ways.hold = None;
        state.status = Some(hint(state).into());
    }
    true
}

/// The options bar.
pub fn tool_options(d: &RetainingDraft) -> Vec<serde_json::Value> {
    use serde_json::json;
    let w = &d.sizes;
    let num = |key: &str, label: &str, value: f64, min: f64, hint: &str| {
        json!({
            "kind": "number", "key": format!("member.retaining.{key}"), "label": label,
            "value": value, "unit": "m", "step": 0.05, "min": min, "max": 20.0, "hint": hint,
        })
    };
    let toggle = |id: &str, label: &str, on: bool, icon: &str, hint: &str| {
        json!({
            "kind": "toggle", "id": format!("member:retaining.{id}"), "label": label, "on": on,
            "icon": icon, "hint": hint,
        })
    };
    vec![
        match w.above {
            Some(a) => num(
                "above",
                "Over the high ground",
                a,
                -20.0,
                "How far the crown stands over the terrain behind the wall",
            ),
            None => num(
                "height",
                "Height",
                w.height,
                0.05,
                "From the low ground in front of the wall to its crown",
            ),
        },
        num("thickness", "Thickness", w.thickness, 0.05, "The stem's thickness at its crown"),
        num(
            "heel",
            "Footing behind",
            w.heel,
            0.0,
            "How far the footing runs back under the high ground: the L's leg",
        ),
        num(
            "toe",
            "Footing in front",
            w.toe,
            0.0,
            "How far the footing runs out in front of the stem; 0 for an L",
        ),
        num("footing", "Footing thickness", w.footing, 0.05, "The thickness of the footing"),
        num(
            "embed",
            "Footing depth",
            w.embed,
            0.0,
            "How deep under the low ground the footing's top lies",
        ),
        toggle(
            "left",
            "High ground left",
            w.high_left,
            "flip",
            "The high ground, and the footing with it, is to the left of the way you draw; off, to the right",
        ),
        toggle(
            "terrain",
            "Follow the terrain",
            w.above.is_some(),
            "terrain",
            "The wall takes its heights from the terrain, each piece level, stepping at the corners",
        ),
    ]
}

/// A switch of the bar, without its `retaining.`.
pub fn toggle_option(d: &mut RetainingDraft, what: &str) {
    let w = &mut d.sizes;
    match what {
        "left" => w.flip(),
        "terrain" => {
            w.above = match w.above {
                Some(_) => None,
                None => Some(ABOVE),
            }
        }
        _ => {}
    }
}

/// A number of the bar, without its `retaining.`.
pub fn set_option(d: &mut RetainingDraft, key: &str, v: f64) {
    let w = &mut d.sizes;
    let some = v.clamp(0.05, 20.0);
    let any = v.clamp(0.0, 20.0);
    match key {
        "above" => w.above = Some(v.clamp(-20.0, 20.0)),
        "height" => (w.height, w.height_end) = (some, None),
        "thickness" => w.thickness = some,
        "footing" => w.footing = some,
        "heel" => w.heel = any,
        "toe" => w.toe = any,
        "embed" => w.embed = any,
        _ => {}
    }
}

fn size(ui: &mut egui::Ui, text: &str, v: &mut f64, lo: f64, hi: f64) -> bool {
    crate::props::row(ui, text, |ui| {
        crate::props::fill(ui, crate::units::drag(v).range(lo..=hi)).changed()
    })
}

/// How steep a face is, n:1; 0 is upright.
fn batter(ui: &mut egui::Ui, text: &str, n: &mut f64) -> bool {
    crate::props::row(ui, text, |ui| {
        crate::props::fill(
            ui,
            egui::DragValue::new(n)
                .range(0.0..=100.0)
                .speed(0.1)
                .max_decimals(1)
                .custom_formatter(|v, _| match v == 0.0 {
                    true => crate::i18n::tr("Upright").to_string(),
                    false => format!("{} : 1", crate::i18n::num(v, 1)),
                }),
        )
        .changed()
    })
}

/// A retaining wall's Properties. Returns the undo label of what changed,
/// empty when nothing did.
pub fn fields(ui: &mut egui::Ui, model: &Model, w: &mut RetainingWall) -> &'static str {
    let t = crate::i18n::tr;
    let mut label = "";
    let mut terrain = w.above.is_some();
    if crate::props::choice(
        ui,
        "Heights",
        &mut terrain,
        &[
            (false, "As typed", "The heights set here"),
            (
                true,
                "From the terrain",
                "Each piece level, stepping at the corners with the terrain",
            ),
        ],
    ) {
        w.above = terrain.then_some(ABOVE);
        return "Retaining wall heights";
    }
    if let Some(a) = &mut w.above {
        if size(ui, "Over the high ground", a, -20.0, 20.0) {
            label = "Retaining wall heights";
        }
    } else {
        if size(
            ui,
            "Low ground above the level",
            &mut w.base_offset,
            -100.0,
            100.0,
        ) {
            label = "Retaining wall heights";
        }
        if size(ui, "Height", &mut w.height, 0.05, 50.0) {
            label = "Retaining wall height";
        }
        if !w.closed {
            let mut slopes = w.height_end.is_some();
            if crate::props::switch(ui, &mut slopes, "Another height at its end").changed() {
                w.height_end = slopes.then_some(w.height);
                label = "Retaining wall height";
            }
            if let Some(h) = &mut w.height_end {
                if size(ui, "Height at its end", h, 0.05, 50.0) {
                    label = "Retaining wall height";
                }
            }
        }
    }
    let mut left = w.high_left;
    if crate::props::choice(
        ui,
        "High ground",
        &mut left,
        &[
            (true, "Left", "To the left of the way it was drawn"),
            (false, "Right", "To the right of the way it was drawn"),
        ],
    ) {
        w.high_left = left;
        label = "Flip retaining wall";
    }
    crate::props::section(ui, "Stem");
    if size(ui, "Thickness at the crown", &mut w.thickness, 0.05, 5.0) {
        label = "Retaining wall thickness";
    }
    if batter(ui, "Slope of the front", &mut w.front_batter)
        | batter(ui, "Slope of the back", &mut w.back_batter)
    {
        label = "Retaining wall slope";
    }
    crate::props::section(ui, "Footing");
    if size(ui, "Behind the stem", &mut w.heel, 0.0, 20.0)
        | size(ui, "In front of the stem", &mut w.toe, 0.0, 20.0)
    {
        label = "Retaining wall footing";
    }
    // the whole width: what is typed goes to the leg under the high ground
    let whole = w.footing_width(model);
    let mut width = whole;
    let least = whole - w.heel;
    if size(ui, "Footing width", &mut width, least, least + 20.0) {
        w.heel = (w.heel + width - whole).max(0.0);
        label = "Retaining wall footing";
    }
    if size(ui, "Footing thickness", &mut w.footing, 0.05, 5.0)
        | size(ui, "Top under the low ground", &mut w.embed, 0.0, 20.0)
    {
        label = "Retaining wall footing";
    }
    let mut key = w.has_key();
    if crate::props::switch(ui, &mut key, "Key under the footing").changed() {
        // as wide as the stem and as deep as the footing to start with
        (w.key_width, w.key_depth) = match key {
            true => (w.thickness, w.footing),
            false => (0.0, 0.0),
        };
        w.key_at = None;
        label = "Retaining wall key";
    }
    if w.has_key() {
        let room = (w.footing_width(model) - w.key_width).max(0.0);
        let mut at = w.key_at.unwrap_or(room / 2.0);
        if size(ui, "Key width", &mut w.key_width, 0.05, 5.0)
            | size(ui, "Key depth", &mut w.key_depth, 0.05, 5.0)
        {
            label = "Retaining wall key";
        }
        if size(ui, "Key from the front edge", &mut at, 0.0, room) {
            w.key_at = Some(at);
            label = "Retaining wall key";
        }
    }
    let len = crate::units::len;
    let q = w.quantities(model);
    let (lo, hi) = w.span(model);
    let text = [
        (t("Length"), len(q.length)),
        (t("Height with the footing"), len(hi - lo)),
        (
            t("Concrete"),
            format!("{} m³", crate::i18n::num(q.volume, 2)),
        ),
    ]
    .map(|(a, b)| format!("{a}: {b}"))
    .join("; ");
    crate::props::note(ui, text);
    crate::props::note(
        ui,
        t("Its stability and reinforcement are not checked here."),
    );
    for p in w.problems(model) {
        ui.colored_label(ui.visuals().warn_fg_color, t(p));
    }
    label
}

#[cfg(test)]
mod tests {
    use super::*;
    use creabim_core::Level;

    #[test]
    fn clicks_draw_one_with_its_corners_arcs_and_a_closing() {
        let mut doc = Document::new();
        let level = Element::new(
            "L",
            ElementKind::Level(Level {
                elevation: 0.0,
                height: 3.0,
            }),
        );
        let l = level.id;
        doc.commit(Transaction::new("l").insert(level)).unwrap();
        let mut st = PlanState::default();
        let mut sel = crate::selection::Selection::default();
        let p = |x: f64, y: f64| DVec2::new(x, y);
        let mut go = |st: &mut PlanState, pts: &[DVec2]| {
            for q in pts {
                click(&mut doc, l, *q, st, &mut sel).unwrap();
            }
            match sel.active.map(|id| &doc.model().get(id).unwrap().kind) {
                Some(ElementKind::RetainingWall(w)) => Some(w.clone()),
                _ => None,
            }
        };
        set_option(&mut st.members.retaining, "heel", 0.9);
        toggle_option(&mut st.members.retaining, "left");
        // two straight pieces and an arc through a point
        assert!(go(&mut st, &[p(0.0, 0.0), p(5.0, 0.0)]).is_none());
        assert!(!ghost(&Model::new(), l, &st, p(5.0, 3.0)).is_empty());
        assert!(action(&mut st, "retaining.way", "1"));
        go(&mut st, &[p(9.0, 0.0), p(7.0, 2.0)]);
        let w = go(&mut st, &[p(9.0, 0.0)]).unwrap();
        assert_eq!((w.points.len(), w.closed, w.high_left), (3, false, false));
        assert!((w.bulges[1].abs() - 1.0).abs() < 1e-6 && w.bulges[0] == 0.0);
        assert_eq!(w.heel, 0.9);
        assert!(st.pending.is_none() && !st.ways.has_input());
        // round a square, back to its first corner; one click taken back
        assert!(action(&mut st, "retaining.way", "0"));
        go(&mut st, &[p(0.0, 0.0), p(5.0, 0.0), p(6.0, 6.0)]);
        step_back(&mut st);
        let w = go(&mut st, &[p(5.0, 5.0), p(0.0, 5.0), p(0.0, 0.0)]).unwrap();
        assert!(w.closed && w.points.len() == 4 && w.bulges.is_empty());
    }
}
