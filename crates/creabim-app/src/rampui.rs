//! The Ramp tool (rampa, George 2026-12-22): two clicks, the middle of the
//! ramp's lower end and the way it climbs, or its upper end at a porch and
//! the way it goes down. The bar sets how it lies in plan, the Properties
//! the rest. What it offers is after Lapin BIM's ramps (MIT License,
//! Copyright (c) 2026 Ciuntuc BIM Studio S.R.L.).

use crate::planview::PlanState;
use creabim_core::members::{Stair, RAMP_SLOPE};
use creabim_core::ramp::{RampPlan, RampShape};
use creabim_core::{Document, Element, ElementId, ElementKind, Model};
use eframe::egui;
use glam::DVec2;

/// What the Ramp tool sets next.
#[derive(Clone, Copy, Debug)]
pub struct RampDraft {
    pub plan: RampPlan,
    pub slope: f64,
    pub width: f64,
    /// It gets railings along both sides.
    pub rails: bool,
    /// Drawn down from a porch: how high it climbs to the level's floor.
    pub from_top: Option<f64>,
}

impl Default for RampDraft {
    fn default() -> Self {
        Self {
            plan: RampPlan::default(),
            slope: RAMP_SLOPE,
            width: 1.2,
            rails: true,
            from_top: None,
        }
    }
}

/// How far an entrance ramp climbs until another height is typed.
const PORCH: f64 = 0.45;

impl RampDraft {
    /// As `s` is.
    pub fn like(&mut self, s: &Stair) {
        self.plan = s.ramp_plan.unwrap_or(RampPlan {
            shape: RampShape::Straight,
            ..RampPlan::default()
        });
        self.slope = s.ramp.unwrap_or(RAMP_SLOPE);
        self.width = s.width;
    }
}

/// The ramp two clicks make: from `a` climbing towards `b`, or from its
/// top at `a` down towards `b`.
pub fn make(level: ElementId, a: DVec2, b: DVec2, state: &PlanState) -> Stair {
    let d = &state.members.ramp;
    let mut s = Stair::new_ramp(level, a, (b - a).to_angle().to_degrees());
    s.width = d.width;
    s.ramp = Some(d.slope);
    s.ramp_plan = Some(d.plan);
    match d.from_top {
        Some(h) => {
            s.height = Some(h);
            s.base_offset = -h;
            s.ramp_from_top(a, (a - b).normalize_or(DVec2::X), h);
        }
        None => state.members.place.stair(&mut s),
    }
    s.direction = s.direction.rem_euclid(360.0);
    s
}

/// A click of the Ramp tool.
pub fn click(
    doc: &mut Document,
    level: ElementId,
    p: DVec2,
    state: &mut PlanState,
    selection: &mut crate::selection::Selection,
) -> Result<(), creabim_core::ModelError> {
    let Some(a) = state.pending.take() else {
        state.pending = Some(p);
        state.status = Some(
            if state.members.ramp.from_top.is_some() {
                "Click the side the ramp goes down to."
            } else {
                "Click the way the ramp climbs."
            }
            .into(),
        );
        return Ok(());
    };
    if a.distance(p) < 0.05 {
        state.pending = Some(a);
        return Ok(());
    }
    let s = make(level, a, p, state);
    let rise = s.rise(doc.model());
    state.status = Some(match s.ramp_problems(rise).first() {
        Some(why) => (*why).to_string(),
        None => format!(
            "Added, {} long. The Properties set its sizes.",
            crate::units::len(s.ramp_quantities(rise).0)
        ),
    });
    let e = Element::new("Ramp", ElementKind::Stair(s));
    let id = e.id;
    selection.only(id);
    let mut tx = creabim_core::Transaction::new("Draw ramp").insert(e);
    if state.members.ramp.rails {
        for left in [true, false] {
            let mut r = creabim_core::Railing::new(level, vec![]);
            r.stair = Some(creabim_core::members::StairSide { stair: id, left });
            r.height = state.members.railing_height;
            state.members.railing_style.apply(&mut r);
            if let Some(w) = &mut r.wall {
                w.left = left;
            }
            tx = tx.insert(Element::new("Railing", ElementKind::Railing(r)));
        }
    }
    doc.commit(tx)
}

/// The options bar of the Ramp tool.
pub fn tool_options(d: &RampDraft) -> Vec<serde_json::Value> {
    use serde_json::json;
    let num = |key: &str, label: &str, value: f64, unit: &str, (step, min, max), hint: &str| {
        json!({
            "kind": "number", "key": format!("member.ramp.{key}"), "label": label, "value": value,
            "unit": unit, "step": step, "min": min, "max": max, "hint": hint,
        })
    };
    let toggle = |id: &str, label: &str, on: bool, icon: &str, hint: &str| {
        json!({
            "kind": "toggle", "id": format!("member:ramp.{id}"), "label": label, "on": on,
            "icon": icon, "hint": hint,
        })
    };
    let p = &d.plan;
    let mut v = vec![
        json!({
            "kind": "menu", "key": "ramp.shape", "label": "Shape", "value": p.shape.label(),
            "hint": "The ramp's plan: one flight, flights with landings between them, round a corner, or back and forth",
        }),
        num(
            "slope",
            "ramp\u{4}Slope",
            d.slope * 100.0,
            "%",
            (0.1, 0.5, 50.0),
            "Slope of new ramps; 1 : 12 is 8.33 %",
        ),
        num(
            "width",
            "Width",
            d.width,
            "m",
            (0.05, 0.5, 20.0),
            "Width of new ramps",
        ),
    ];
    if p.shape.turns() {
        v.push(toggle(
            "left",
            "Turns left",
            p.left,
            "corner-up-left",
            "The ramp turns to the left going up; off, to the right",
        ));
    }
    if matches!(p.shape, RampShape::Landings | RampShape::Switchback) {
        v.push(num(
            "run",
            "Longest flight",
            p.max_run,
            "m",
            (0.5, 1.0, 100.0),
            "Longer, the ramp is split into equal flights with landings between them",
        ));
        v.push(num(
            "landing",
            "Landing length",
            p.landing,
            "m",
            (0.05, 0.3, 20.0),
            "How long the landings between the flights are",
        ));
    }
    if p.shape == RampShape::Switchback {
        v.push(num(
            "gap",
            "Gap between flights",
            p.gap,
            "m",
            (0.05, 0.0, 20.0),
            "The gap between two flights side by side",
        ));
    }
    v.push(toggle(
        "solid",
        "Solid",
        p.solid,
        "square",
        "Solid down to the ramp's foot; off, a slab of its thickness",
    ));
    v.push(toggle(
        "rails",
        "Railings",
        d.rails,
        "railing",
        "New ramps get railings along both sides, as the Railing tool is set",
    ));
    v.push(toggle(
        "top",
        "Down from a porch",
        d.from_top.is_some(),
        "arrow-down",
        "Click the ramp's upper end first, at the level's floor, then the side it goes down to",
    ));
    if let Some(h) = d.from_top {
        v.push(num(
            "rise",
            "ramp\u{4}Rise",
            h,
            "m",
            (0.01, 0.02, 20.0),
            "How high the ramp climbs to the level's floor",
        ));
    }
    v
}

/// The shapes in the bar's drop-down list: (action, text, ticked).
pub fn menu_items(d: &RampDraft) -> Vec<(String, String, bool)> {
    RampShape::ALL
        .iter()
        .enumerate()
        .map(|(i, k)| {
            (
                format!("ramp.shape:{i}"),
                k.label().to_string(),
                *k == d.plan.shape,
            )
        })
        .collect()
}

/// A pick from the bar's list; false when it isn't the tool's.
pub fn action(d: &mut RampDraft, head: &str, arg: &str) -> bool {
    if head != "ramp.shape" {
        return false;
    }
    if let Some(k) = arg
        .parse::<usize>()
        .ok()
        .and_then(|i| RampShape::ALL.get(i))
    {
        d.plan.shape = *k;
    }
    true
}

/// A switch of the bar, without its `ramp.`.
pub fn toggle_option(d: &mut RampDraft, what: &str) {
    match what {
        "left" => d.plan.left = !d.plan.left,
        "solid" => d.plan.solid = !d.plan.solid,
        "rails" => d.rails = !d.rails,
        "top" => {
            d.from_top = match d.from_top {
                Some(_) => None,
                None => Some(PORCH),
            };
            // one on the ground outside is cast on it
            d.plan.solid = d.from_top.is_some();
        }
        _ => {}
    }
}

/// A number of the bar, without its `ramp.`.
pub fn set_option(d: &mut RampDraft, key: &str, v: f64) {
    match key {
        "slope" => d.slope = v.clamp(0.5, 50.0) / 100.0,
        "width" => d.width = v.clamp(0.5, 20.0),
        "run" => d.plan.max_run = v.clamp(1.0, 100.0),
        "landing" => d.plan.landing = v.clamp(0.3, 20.0),
        "gap" => d.plan.gap = v.clamp(0.0, 20.0),
        "rise" => d.from_top = Some(v.clamp(0.02, 20.0)),
        _ => {}
    }
}

fn size(ui: &mut egui::Ui, text: &str, v: &mut f64, lo: f64, hi: f64) -> bool {
    crate::props::row(ui, text, |ui| {
        crate::props::fill(ui, crate::units::drag(v).range(lo..=hi)).changed()
    })
}

fn percent(ui: &mut egui::Ui, text: &str, slope: &mut f64) -> bool {
    let mut pct = *slope * 100.0;
    let changed = crate::props::row(ui, text, |ui| {
        crate::props::fill(
            ui,
            egui::DragValue::new(&mut pct)
                .range(0.5..=50.0)
                .speed(0.1)
                .max_decimals(2)
                .suffix(" %"),
        )
        .changed()
    });
    if changed {
        *slope = pct / 100.0;
    }
    changed
}

/// A ramp's Properties. Returns the undo label of what changed, empty when
/// nothing did.
pub fn fields(ui: &mut egui::Ui, model: &Model, s: &mut Stair) -> &'static str {
    let t = crate::i18n::tr;
    let mut label = "";
    let mut p = s.ramp_plan.unwrap_or(RampPlan {
        shape: RampShape::Straight,
        ..RampPlan::default()
    });
    let before = p;
    crate::props::Combo::new("Shape")
        .selected_text(t(p.shape.label()))
        .show_ui(ui, |ui| {
            for k in RampShape::ALL {
                if ui.selectable_label(p.shape == k, t(k.label())).clicked() {
                    p.shape = k;
                }
            }
        });
    if p.shape.turns() {
        crate::props::choice(
            ui,
            "ramp\u{4}Turns",
            &mut p.left,
            &[(true, "Left", ""), (false, "Right", "")],
        );
    }
    if size(ui, "Width", &mut s.width, 0.5, 20.0) {
        label = "Ramp width";
    }
    if let Some(slope) = &mut s.ramp {
        if percent(ui, "ramp\u{4}Slope", slope) {
            label = "Ramp slope";
        }
    }
    percent(ui, "Steepest slope", &mut p.max_slope);
    size(ui, "Longest flight", &mut p.max_run, 1.0, 100.0);
    if matches!(p.shape, RampShape::Landings | RampShape::Switchback) {
        size(ui, "Landing length", &mut p.landing, 0.3, 20.0);
    }
    if p.shape == RampShape::Switchback {
        size(ui, "Gap between flights", &mut p.gap, 0.0, 20.0);
    }
    crate::props::choice(
        ui,
        "Underside",
        &mut p.solid,
        &[
            (false, "Slab", "A sloping slab of the ramp's thickness"),
            (true, "Solid", "Solid down to the ramp's foot"),
        ],
    );
    if p != before {
        s.ramp_plan = Some(p);
        label = "Ramp shape";
    }
    if !p.solid && size(ui, "Thickness", &mut s.waist, 0.05, 1.0) {
        label = "Ramp thickness";
    }
    if crate::props::row(ui, "Direction", |ui| {
        crate::props::fill(
            ui,
            egui::DragValue::new(&mut s.direction)
                .range(-360.0..=360.0)
                .speed(1.0)
                .max_decimals(2)
                .suffix("°"),
        )
        .changed()
    }) {
        label = "Turn ramp";
    }
    if size(ui, "Base offset", &mut s.base_offset, -20.0, 20.0) {
        label = "Ramp rise";
    }
    let mut fixed = s.height.is_some();
    if crate::props::switch(ui, &mut fixed, "Fixed rise (else up to the next level)").changed() {
        s.height = fixed.then(|| s.rise(model));
        label = "Ramp rise";
    }
    if let Some(h) = &mut s.height {
        if size(ui, "ramp\u{4}Rise", h, 0.01, 20.0) {
            label = "Ramp rise";
        }
    }
    let rise = s.rise(model);
    let lay = s.layout(rise);
    let len = crate::units::len;
    let mut text = format!(
        "{}: {}; {}: {} × {}",
        t("Length with landings"),
        len(s.ramp_quantities(rise).0),
        t("flights"),
        lay.flights.len(),
        len(lay.flights[0].run(s.tread)),
    );
    text += &format!("; {}: {}", t("ramp\u{4}rise"), len(rise));
    crate::props::note(ui, text);
    for why in s.ramp_problems(rise) {
        ui.colored_label(ui.visuals().warn_fg_color, t(why));
    }
    label
}

#[cfg(test)]
mod tests {
    use super::*;
    use creabim_core::{Level, Transaction};

    #[test]
    fn it_climbs_to_the_next_level_or_comes_down_from_a_porch() {
        let mut doc = Document::new();
        let level = Element::new(
            "L",
            ElementKind::Level(Level {
                elevation: 0.0,
                height: 3.0,
            }),
        );
        let l = level.id;
        doc.commit(Transaction::new("L").insert(level)).unwrap();
        let mut st = PlanState::default();
        let mut sel = crate::selection::Selection::default();
        for x in [0.0, 1.0] {
            click(&mut doc, l, DVec2::new(x, 0.0), &mut st, &mut sel).unwrap();
        }
        let of = |doc: &Document, id| match &doc.model().get(id).unwrap().kind {
            ElementKind::Stair(s) => s.clone(),
            _ => panic!("no ramp"),
        };
        let s = of(&doc, sel.active.unwrap());
        assert_eq!(s.layout(s.rise(doc.model())).flights.len(), 4);
        let rails = doc
            .model()
            .iter()
            .filter(|e| matches!(e.kind, ElementKind::Railing(_)));
        assert_eq!(rails.count(), 2);

        toggle_option(&mut st.members.ramp, "top");
        for y in [0.0, -1.0] {
            click(&mut doc, l, DVec2::new(9.0, y), &mut st, &mut sel).unwrap();
        }
        let s = of(&doc, sel.active.unwrap());
        let f = s.layout(PORCH).flights[0];
        assert!(f.end(0.0).distance(DVec2::new(9.0, 0.0)) < 1e-9 && f.dir.y > 0.99);
        assert!((s.base(doc.model()) + PORCH).abs() < 1e-9);
    }
}
