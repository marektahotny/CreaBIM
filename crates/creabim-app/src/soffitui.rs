//! The Soffit tool (podhľad strechy, George 2026-12-09): traced along a
//! truss roof's eaves as a gutter is, it hangs George's S3 build-up (OSB,
//! the ETICS insulation, its render) under the trusses' bottom chords and
//! round their ends; the trusses are shortened by its thickness.

use crate::planview::PlanState;
use creabim_core::soffit::{self, Soffit};
use creabim_core::{Document, Element, ElementId, ElementKind, Model, Transaction};
use eframe::egui;
use glam::DVec2;

/// How far a click may be from an eave to take it, m.
const REACH: f64 = 0.6;

/// The roof whose eaves enclose `p`, if any (a click inside the roof).
fn roof_round(model: &Model, p: DVec2) -> Option<(ElementId, Vec<DVec2>)> {
    model.iter().find_map(|e| match &e.kind {
        ElementKind::Roof(r) if creabim_core::polygon::contains(&r.eave_outline(), p) => {
            Some((e.id, r.eave_outline()))
        }
        _ => None,
    })
}

/// A click of the Soffit tool: each click a point on the roof's eave;
/// the first point again goes all the way round, the last point again (or
/// Enter) finishes. A first click inside a roof, away from its eaves,
/// runs it all the way round that roof at once.
pub fn click(
    doc: &mut Document,
    level: ElementId,
    p: DVec2,
    state: &mut PlanState,
    selection: &mut crate::selection::Selection,
) -> Result<(), creabim_core::ModelError> {
    let model = doc.model();
    let Some((roof, q)) = creabim_core::flashing::snap_eave(model, p, REACH) else {
        if state.members.flashing.trace.is_empty() {
            if let Some((roof, mut o)) = roof_round(model, p) {
                o.push(o[0]);
                let d = &mut state.members.flashing;
                d.roof = Some(roof);
                d.trace = o;
                return finish(doc, level, state, selection);
            }
        }
        state.status = Some(
            "Click on the eave of a roof (or inside it to go all the way round): the soffit follows it."
                .into(),
        );
        return Ok(());
    };
    let d = &mut state.members.flashing;
    if d.trace.last().is_some_and(|l| l.distance(q) < 0.02) {
        return finish(doc, level, state, selection);
    }
    if d.trace.len() >= 3 && d.roof == Some(roof) && d.trace[0].distance(q) < soffit::CLOSE_REACH {
        let first = d.trace[0];
        d.trace.push(first);
        return finish(doc, level, state, selection);
    }
    if d.roof.is_some_and(|r| r != roof) && !d.trace.is_empty() {
        state.status = Some("A soffit follows one roof: click on the same roof's eave.".into());
        return Ok(());
    }
    d.roof = Some(roof);
    d.trace.push(q);
    state.pending = Some(q);
    state.status = Some(
        "Click the next corner of the eave; click the first point to go all the way round, or the last point again (or Enter) to finish. Esc cancels."
            .into(),
    );
    Ok(())
}

/// Hang the soffit along the trace clicked so far.
pub fn finish(
    doc: &mut Document,
    level: ElementId,
    state: &mut PlanState,
    selection: &mut crate::selection::Selection,
) -> Result<(), creabim_core::ModelError> {
    let d = &mut state.members.flashing;
    let trace = std::mem::take(&mut d.trace);
    let roof = d.roof.take();
    let mm = d.soffit_mm;
    state.pending = None;
    let (Some(roof), true) = (roof, trace.len() >= 2) else {
        return Ok(());
    };
    let model = doc.model();
    let level = model
        .get(roof)
        .and_then(|e| creabim_core::members::level_of(&e.kind))
        .unwrap_or(level);
    let mut s = Soffit::new(level, roof, trace);
    let (asm, new) = soffit::s3_assembly(model, mm);
    s.assembly = Some(asm);
    s.thickness = mm.iter().sum::<f64>() / 1000.0;
    let mut tx = Transaction::new("Draw roof soffit");
    for e in new {
        tx = tx.insert(e);
    }
    let e = Element::new("Podhľad strechy", ElementKind::Soffit(s));
    selection.only(e.id);
    state.status =
        Some("Soffit hung under the trusses; they end its thickness short of the eave.".into());
    doc.commit(tx.insert(e))
}

/// The Soffit tool's bar: its layers' thicknesses.
pub fn tool_options(d: &crate::flashingui::FlashingDraft) -> Vec<serde_json::Value> {
    use serde_json::json;
    let num = |key: &str, label: &str, v: f64, lo: f64, hi: f64, hint: &str| {
        json!({
            "kind": "number", "key": format!("member.flashing.{key}"), "label": label, "value": v,
            "unit": "mm", "step": 1.0, "min": lo, "max": hi, "hint": hint,
        })
    };
    vec![
        num(
            "soffit_osb",
            "OSB",
            d.soffit_mm[0],
            0.0,
            60.0,
            "OSB board against the trusses, mm",
        ),
        num(
            "soffit_wool",
            "Insulation",
            d.soffit_mm[1],
            0.0,
            200.0,
            "ETICS mineral wool board (BAUMIT with Nobasil FKD-RS), mm",
        ),
        num(
            "soffit_render",
            "Render",
            d.soffit_mm[2],
            0.0,
            30.0,
            "Thin-layer render, mm",
        ),
        json!({"kind": "sep"}),
    ]
}

/// The soffit's properties: its build-up (an assembly of the ceilings'
/// kind) and what it covers.
pub fn fields(ui: &mut egui::Ui, model: &Model, s: &mut Soffit) -> &'static str {
    let Some(p) = s.place(model) else {
        crate::props::note(ui, crate::i18n::t("Its roof has no trusses or is gone."));
        return "";
    };
    let size = soffit::takeoff(model, s);
    let t = crate::i18n::t;
    let mut label = "";
    let mut notes = vec![format!(
        "{}: {}",
        t("Thickness"),
        crate::units::len(p.total)
    )];
    if let Some(o) = &mut s.own {
        // its underside, from ±0,000
        let z = p.bottom - o.bottom;
        let mut low = p.bottom - p.total;
        if crate::props::row(ui, "Underside", |ui| {
            crate::props::fill(ui, crate::units::drag(&mut low).range(-50.0..=300.0)).changed()
        }) {
            o.bottom = low + p.total - z;
            label = "Soffit underside";
        }
    } else {
        notes.push(format!(
            "{}: {} m",
            t("Under the trusses' bottom chords at"),
            crate::i18n::num(p.bottom, 3)
        ));
        notes.push(format!(
            "{}: {}",
            t("Trusses shortened by"),
            crate::units::len(p.total)
        ));
    }
    notes.push(format!(
        "{}: {} m",
        t("Length"),
        crate::i18n::num(size.length, 2)
    ));
    notes.push(format!(
        "{}: {} m²",
        t("Area"),
        crate::i18n::num(size.area, 2)
    ));
    for line in notes {
        crate::props::note(ui, line);
    }
    label
}
