//! The Dormer tool (vikier, George 2026-12-17 "pokračuj potom vikiermi"):
//! a click on a sloped roof face sets a dormer there, the middle of its
//! front where clicked; its front wall, cheeks and roof are made as real
//! walls and a roof (the dormer build-up "Vikier …" for the walls, the
//! main roof's build-up for its roof) and the main roof is cut open under
//! it. The dormer is edited as one: its Properties set the kind, width,
//! eave and pitch, its grips move it, widen it and raise its eave.

use crate::planview::PlanState;
use creabim_core::dormer::{self, Dormer, DormerKind};
use creabim_core::{Document, Element, ElementId, ElementKind, Model};
use eframe::egui;
use glam::DVec2;

/// What the Dormer tool sets next. The sizes are start values for the
/// designer to change, not anyone's product.
#[derive(Clone, Debug)]
pub struct DormerDraft {
    pub kind: DormerKind,
    /// Across the front wall's outer faces, m.
    pub width: f64,
    /// The front wall's height over the main roof's top at the front, m.
    pub front: f64,
    /// Its roof's pitch, degrees; 0 takes the main roof's (a shed
    /// dormer's [`SHED_PITCH`]).
    pub pitch: f64,
    /// Its roof's overhang, m.
    pub overhang: f64,
}

/// A new shed dormer's pitch, when none is typed: flatter than the main
/// roof, as a shed dormer must be. The roofing's least pitch (its maker's)
/// decides what it may be.
pub const SHED_PITCH: f64 = 15.0;

impl Default for DormerDraft {
    fn default() -> Self {
        Self {
            kind: DormerKind::Gable,
            width: 1.6,
            front: 1.4,
            pitch: 0.0,
            overhang: 0.3,
        }
    }
}

fn kind_label(k: DormerKind) -> String {
    crate::i18n::t(k.label()).to_string()
}

/// The sloped roof under `p` (that on `level` first), or why none takes
/// a dormer.
fn roof_at(model: &Model, level: ElementId, p: DVec2) -> Result<ElementId, &'static str> {
    let mut flat = false;
    let mut found: Vec<(ElementId, bool)> = vec![];
    for e in model.iter() {
        let ElementKind::Roof(r) = &e.kind else {
            continue;
        };
        // a dormer's own roof takes no dormer
        if dormer::owner_of(model, e.id).is_some() {
            continue;
        }
        let Some(f) = creabim_core::roofwindow::face_at(r, p) else {
            continue;
        };
        if f.g.length().atan().to_degrees() < dormer::MIN_HOST_PITCH {
            flat = true;
        } else {
            found.push((e.id, r.level == level));
        }
    }
    found.sort_by_key(|(_, here)| !here);
    found.first().map(|f| f.0).ok_or(if flat {
        "A dormer goes only on a sloped roof: this face is flat."
    } else {
        "Click on a sloped face of a roof: the dormer's front stands there."
    })
}

/// A click of the Dormer tool: a dormer of the bar's kind and sizes, the
/// middle of its front where clicked.
pub fn click(
    doc: &mut Document,
    level: ElementId,
    p: DVec2,
    state: &mut PlanState,
    selection: &mut crate::selection::Selection,
) -> Result<(), creabim_core::ModelError> {
    let model = doc.model();
    let roof = match roof_at(model, level, p) {
        Ok(r) => r,
        Err(why) => {
            state.status = Some(why.into());
            return Ok(());
        }
    };
    let Some(ElementKind::Roof(r)) = model.get(roof).map(|e| &e.kind) else {
        return Ok(());
    };
    let Some(slope) = dormer::slope_under(model, roof, p) else {
        return Ok(());
    };
    let draft = &state.members.dormer;
    let level_z = creabim_core::members::elevation(model, r.level);
    let pitch = if draft.pitch > 0.0 {
        draft.pitch
    } else if matches!(draft.kind, DormerKind::Shed | DormerKind::Trapezoid) {
        SHED_PITCH
    } else {
        slope.pitch()
    };
    let d = Dormer {
        level: r.level,
        roof,
        kind: draft.kind,
        at: p,
        width: draft.width,
        eave: slope.top_at(p) + draft.front - level_z,
        pitch: (pitch * 10.0).round() / 10.0,
        overhang: draft.overhang,
        rise: 0.0,
        side_pitch: 0.0,
        valley_mm: 0.0,
        junction_mm: 0.0,
        parts: Default::default(),
        own: None,
    };
    if let Some(why) = dormer::check(model, &d).into_iter().next() {
        state.status = Some(why);
        return Ok(());
    }
    let e = Element::new("Vikier", ElementKind::Dormer(d));
    let id = e.id;
    doc.commit(creabim_core::Transaction::new("Set dormer").insert(e))?;
    selection.only(id);
    state.status = Some(
        "Dormer set: its walls and roof are made and the main roof is cut open under it. Its Properties set its kind, width, eave and pitch; its grips move it and widen it."
            .into(),
    );
    Ok(())
}

/// The tool's bar: the kind, its width, front height, pitch, overhang.
pub fn tool_options(d: &DormerDraft) -> Vec<serde_json::Value> {
    use serde_json::json;
    let num = |key: &str,
               label: &str,
               value: f64,
               unit: &str,
               step: f64,
               min: f64,
               max: f64,
               hint: &str| {
        json!({
            "kind": "number", "key": format!("member.{key}"), "label": label, "value": value,
            "unit": unit, "step": step, "min": min, "max": max, "hint": hint,
        })
    };
    let mut out = vec![
        json!({
            "kind": "menu", "key": "dormer.kind", "label": "Dormer",
            "value": kind_label(d.kind),
            "hint": "Its shape (PREFA's chart of dormers): gable, hipped, shed, triangular, arched, eyebrow, Napoleon or trapezoid",
        }),
        num(
            "dormer_width",
            "Width",
            d.width,
            "m",
            0.05,
            0.6,
            20.0,
            "Across the front wall's outer faces",
        ),
    ];
    if d.kind.has_eave() {
        out.push(num(
            "dormer_front",
            "Front height",
            d.front,
            "m",
            0.05,
            0.2,
            6.0,
            "The front wall's height over the main roof, up to the dormer's eave",
        ));
    }
    if d.kind.has_pitch() {
        out.push(num(
            "dormer_pitch",
            "Pitch",
            d.pitch,
            "°",
            1.0,
            0.0,
            80.0,
            "Its roof's pitch; 0 takes the main roof's (a shed dormer 15°, flatter than the main roof)",
        ));
    }
    out.push(num(
        "dormer_overhang",
        "Overhang",
        d.overhang,
        "m",
        0.05,
        0.0,
        2.0,
        "How far its roof runs past the front and the cheeks",
    ));
    out.push(json!({"kind": "sep"}));
    out
}

/// A number typed in the bar; false when it isn't the tool's.
pub fn set_option(d: &mut DormerDraft, key: &str, v: f64) -> bool {
    match key {
        "dormer_width" => d.width = v.clamp(0.6, 20.0),
        "dormer_front" => d.front = v.clamp(0.2, 6.0),
        "dormer_pitch" => d.pitch = v.clamp(0.0, 80.0),
        "dormer_overhang" => d.overhang = v.clamp(0.0, 2.0),
        _ => return false,
    }
    true
}

/// The bar's drop-down lists: (action, text, ticked).
pub fn menu_items(d: &DormerDraft, key: &str) -> Option<Vec<(String, String, bool)>> {
    (key == "dormer.kind").then(|| {
        DormerKind::ALL
            .iter()
            .map(|k| (format!("dormer.kind:{k:?}"), kind_label(*k), *k == d.kind))
            .collect()
    })
}

/// A pick from the bar's lists; false when it isn't the tool's.
pub fn action(d: &mut DormerDraft, head: &str, arg: &str) -> bool {
    if head != "dormer.kind" {
        return false;
    }
    if let Some(k) = DormerKind::ALL.iter().find(|k| format!("{k:?}") == arg) {
        d.kind = *k;
    }
    true
}

/// A dormer's Properties: its shape (none once detached), the sheet of its
/// valleys and what it came to (its depth, the opening in the main roof,
/// the build-ups of its parts), checked. Returns the undo label of what
/// changed, empty when nothing did.
pub fn fields(ui: &mut egui::Ui, model: &Model, d: &mut Dormer) -> &'static str {
    let t = crate::i18n::t;
    let own = d.own.is_some();
    let mut label = if own { "" } else { shape_fields(ui, model, d) };
    let slope = dormer::slope_under(model, d.roof, d.at);
    // the sheet of its valleys and a level junction: the developed
    // width typed by the designer, counted in the sheet-metal table and
    // the take-off
    if let Some(f) = dormer::flashing(model, d) {
        for (len, v, text, tip) in [
            (
                f.valley,
                &mut d.valley_mm,
                "Valley developed width",
                "The developed width of its valleys' sheet (r. š.), mm: it counts in the table of sheet-metal items and in the take-off",
            ),
            (
                f.junction,
                &mut d.junction_mm,
                "Junction developed width",
                "The developed width of the sheet where its roof joins the main roof level (r. š.), mm",
            ),
        ] {
            if len < 1e-6 {
                continue;
            }
            if crate::props::row(ui, text, |ui| {
                crate::props::fill(
                    ui,
                    egui::DragValue::new(v)
                        .range(0.0..=2000.0)
                        .speed(5.0)
                        .max_decimals(0)
                        .suffix(" mm"),
                )
                .on_hover_text(t(tip))
                .changed()
            }) {
                label = "Dormer flashing";
            }
        }
    }
    // what it came to
    let mut lines = vec![];
    if let Some(s) = slope {
        lines.push(format!(
            "{}: {}°",
            t("Main roof pitch"),
            crate::i18n::num(s.pitch(), 1)
        ));
    }
    let wall = [d.parts.front, d.parts.left, d.parts.right]
        .into_iter()
        .flatten()
        .find_map(|id| match model.get(id).map(|e| &e.kind) {
            Some(ElementKind::Wall(w)) => Some(w.clone()),
            _ => None,
        });
    let roof = match d.parts.roof.and_then(|id| model.get(id)).map(|e| &e.kind) {
        Some(ElementKind::Roof(r)) => Some(r.clone()),
        _ => None,
    };
    if let (Some(w), Some(r)) = (&wall, &roof) {
        if let Some(lay) = dormer::layout(model, d, w.thickness, r)
            .ok()
            .filter(|_| !own)
        {
            lines.push(format!(
                "{}: {} m",
                t("Reaches back"),
                crate::i18n::num(lay.depth(d.at), 2)
            ));
        }
        if let Some(hole) = dormer::hole(model, d) {
            let area = creabim_core::polygon::signed_area2(&hole).abs() / 2.0;
            lines.push(format!(
                "{}: {} m² {}",
                t("Opening in the main roof"),
                crate::i18n::num(area, 2),
                t("in plan")
            ));
            lines.push(format!(
                "{}: {} m²",
                t("Its roof's area"),
                crate::i18n::num(r.slope_area(), 2)
            ));
        }
    }
    let name_of = |id: Option<ElementId>| {
        id.and_then(|id| model.get(id))
            .map(|e| e.name.clone())
            .unwrap_or_else(|| t("none").to_string())
    };
    if let Some(w) = &wall {
        lines.push(format!("{}: {}", t("Walls"), name_of(w.assembly)));
    }
    if let Some(r) = &roof {
        lines.push(format!("{}: {}", t("Roof"), name_of(r.assembly)));
    }
    for l in lines {
        crate::props::note(ui, l);
    }
    crate::props::note(
        ui,
        t(if own {
            "Its walls and roof are ordinary elements now: select one to edit it. This dormer keeps the opening in the main roof: drag its corners to change it."
        } else {
            "Its walls and roof are elements of their own: select one to change its build-up. Their shape follows the dormer."
        }),
    );
    for m in dormer::check(model, d) {
        ui.colored_label(ui.visuals().warn_fg_color, format!("⚠ {}", t(&m)));
    }
    label
}

/// Its kind, width, eave, pitch and overhang.
fn shape_fields(ui: &mut egui::Ui, model: &Model, d: &mut Dormer) -> &'static str {
    let mut label = "";
    let t = crate::i18n::t;
    crate::props::Combo::new("Dormer")
        .selected_text(kind_label(d.kind))
        .show_ui(ui, |ui| {
            for k in DormerKind::ALL {
                if ui.selectable_label(k == d.kind, kind_label(k)).clicked() && k != d.kind {
                    // a shed dormer flatter than the main roof
                    if matches!(k, DormerKind::Shed | DormerKind::Trapezoid) {
                        if let Some(s) = dormer::slope_under(model, d.roof, d.at) {
                            if d.pitch >= s.pitch() - 0.5 {
                                d.pitch = SHED_PITCH.min(s.pitch() / 2.0);
                            }
                        }
                    }
                    d.kind = k;
                    label = "Dormer kind";
                }
            }
        });
    let len = |ui: &mut egui::Ui, text: &str, v: &mut f64, lo: f64, hi: f64, tip: &str| -> bool {
        crate::props::row(ui, text, |ui| {
            crate::props::fill(ui, crate::units::drag(v).range(lo..=hi))
                .on_hover_text(t(tip))
                .changed()
        })
    };
    if len(
        ui,
        "Width",
        &mut d.width,
        0.6,
        20.0,
        "Across the front wall's outer faces; it stays centred",
    ) {
        label = "Dormer width";
    }
    let level_z = creabim_core::members::elevation(model, d.level);
    let slope = dormer::slope_under(model, d.roof, d.at);
    if d.kind.has_eave() {
        if len(
            ui,
            "Eave above the floor",
            &mut d.eave,
            -5.0,
            20.0,
            "Where its roof meets the front wall's outer face, above the floor of its level",
        ) {
            label = "Dormer eave";
        }
        if let Some(s) = slope {
            let base = s.top_at(d.at) - level_z;
            let mut front = d.eave - base;
            if len(
                ui,
                "Front height",
                &mut front,
                0.1,
                10.0,
                "The front wall's height over the main roof, up to the eave",
            ) {
                d.eave = base + front;
                label = "Dormer eave";
            }
        }
    }
    if d.kind.arched() {
        let mut rise = d.rise();
        if len(
            ui,
            "Rise of the arch",
            &mut rise,
            0.05,
            (d.width / 2.0).max(0.05),
            "The arch's crown over its springing (half the width: a half-round)",
        ) {
            d.rise = rise;
            label = "Dormer arch";
        }
    }
    if d.kind == DormerKind::Trapezoid {
        let mut side = d.side_pitch();
        if crate::props::row(ui, "Side slopes", |ui| {
            crate::props::fill(
                ui,
                egui::DragValue::new(&mut side)
                    .range(5.0..=85.0)
                    .speed(0.5)
                    .max_decimals(1)
                    .suffix("°"),
            )
            .on_hover_text(t(
                "The pitch of the slopes either side, running down onto the main roof",
            ))
            .changed()
        }) {
            d.side_pitch = side;
            label = "Dormer pitch";
        }
    }
    if d.kind.has_pitch()
        && crate::props::row(ui, "Pitch", |ui| {
            crate::props::fill(
                ui,
                egui::DragValue::new(&mut d.pitch)
                    .range(1.0..=80.0)
                    .speed(0.5)
                    .max_decimals(1)
                    .suffix("°"),
            )
            .on_hover_text(t("Its own roof's pitch"))
            .changed()
        })
    {
        label = "Dormer pitch";
    }
    if len(
        ui,
        "Overhang",
        &mut d.overhang,
        0.0,
        2.0,
        "How far its roof runs past the front and the cheeks",
    ) {
        label = "Dormer overhang";
    }
    label
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bar_lists_every_kind_and_picks_one() {
        let mut d = DormerDraft::default();
        let items = menu_items(&d, "dormer.kind").unwrap();
        assert_eq!(items.len(), 8);
        let (act, _, _) = &items[2];
        let (head, arg) = act.split_once(':').unwrap();
        assert!(action(&mut d, head, arg));
        assert_eq!(d.kind, DormerKind::Shed);
        // a shed dormer has its front height; a triangular one has none
        d.kind = DormerKind::Triangle;
        assert!(!tool_options(&d)
            .iter()
            .any(|o| o["key"] == "member.dormer_front"));
    }
}
