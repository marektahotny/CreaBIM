//! The Escalator tool (eskalátor, George 2026-12-22): two clicks, its lower
//! end and the way it climbs. The bar picks its kind and which way it
//! carries; the Properties hold the rest. What it offers is after Lapin
//! BIM's escalator tool (MIT License, Copyright (c) 2026 Ciuntuc BIM Studio
//! S.R.L.).

use crate::planview::PlanState;
use creabim_core::escalator::{Escalator, KINDS};
use creabim_core::{Document, Element, ElementId, ElementKind, Model, Transaction};
use eframe::egui;
use glam::DVec2;

/// What the Escalator tool sets next.
#[derive(Clone, Copy, Debug, Default)]
pub struct EscalatorDraft {
    /// Of [`KINDS`].
    pub kind: usize,
    pub down: bool,
}

impl EscalatorDraft {
    /// One from `a` climbing towards `b`; a horizontal walkway to `b`.
    pub fn make(&self, level: ElementId, a: DVec2, b: DVec2) -> Escalator {
        let turn = (b - a).to_angle().to_degrees().rem_euclid(360.0);
        let mut x = Escalator::new(level, a, turn, &KINDS[self.kind.min(KINDS.len() - 1)]);
        x.down = self.down;
        if x.is_flat() {
            x.length = a.distance(b).max(3.0);
        }
        x
    }
}

/// A click of the Escalator tool.
pub fn click(
    doc: &mut Document,
    level: ElementId,
    p: DVec2,
    state: &mut PlanState,
    selection: &mut crate::selection::Selection,
) -> Result<(), creabim_core::ModelError> {
    let Some(a) = state.pending.take() else {
        state.pending = Some(p);
        state.status = Some("Click the way it climbs.".into());
        return Ok(());
    };
    if a.distance(p) < 0.05 {
        state.pending = Some(a);
        return Ok(());
    }
    let x = state.members.escalator.make(level, a, p);
    state.status = Some(match x.problems(doc.model()).first() {
        Some(why) => (*why).to_string(),
        None => format!(
            "Added, {} long. The Properties set its sizes.",
            crate::units::len(x.layout(doc.model()).length)
        ),
    });
    let name = if x.walkway {
        "Moving walkway"
    } else {
        "Escalator"
    };
    let e = Element::new(name, ElementKind::Escalator(x));
    selection.only(e.id);
    doc.commit(Transaction::new("Place escalator").insert(e))
}

/// The options bar of the Escalator tool.
pub fn tool_options(d: &EscalatorDraft) -> Vec<serde_json::Value> {
    use serde_json::json;
    vec![
        json!({
            "kind": "menu", "key": "escalator.kind", "label": "Kind",
            "value": KINDS[d.kind.min(KINDS.len() - 1)].label,
            "hint": "An escalator or a moving walkway, its width and its inclination; everything can be changed in the Properties",
        }),
        json!({
            "kind": "toggle", "id": "member:escalator.down", "label": "Carries down", "on": d.down,
            "icon": "arrow-down", "hint": "The arrow in the plan points down; else it carries up",
        }),
    ]
}

/// The kinds in the bar's drop-down list: (action, text, ticked).
pub fn menu_items(d: &EscalatorDraft) -> Vec<(String, String, bool)> {
    KINDS
        .iter()
        .enumerate()
        .map(|(i, k)| {
            (
                format!("escalator.kind:{i}"),
                k.label.to_string(),
                i == d.kind,
            )
        })
        .collect()
}

/// A pick from the bar's list; false when it isn't the tool's.
pub fn action(d: &mut EscalatorDraft, head: &str, arg: &str) -> bool {
    if head != "escalator.kind" {
        return false;
    }
    if let Some(i) = arg.parse().ok().filter(|i| *i < KINDS.len()) {
        d.kind = i;
    }
    true
}

fn size(ui: &mut egui::Ui, text: &str, v: &mut f64, lo: f64, hi: f64) -> bool {
    crate::props::row(ui, text, |ui| {
        crate::props::fill(ui, crate::units::drag(v).range(lo..=hi)).changed()
    })
}

/// An escalator's Properties. Returns the undo label of what changed, empty
/// when nothing did.
pub fn fields(ui: &mut egui::Ui, model: &Model, x: &mut Escalator) -> &'static str {
    let t = crate::i18n::tr;
    let mut label = "";
    let mut kind = None;
    crate::props::Combo::new("Take over the sizes of")
        .selected_text(t("Pick a kind…"))
        .show_ui(ui, |ui| {
            for k in &KINDS {
                if ui.selectable_label(false, t(k.label)).clicked() {
                    kind = Some(k);
                }
            }
        });
    if let Some(k) = kind {
        x.become_kind(k);
        return "Escalator kind";
    }
    let z = |id: ElementId| model.level(id).map_or(0.0, |l| l.elevation);
    if x.is_flat() {
        if size(ui, "Length", &mut x.length, 3.0, 300.0) {
            label = "Escalator length";
        }
    } else {
        // where it climbs to: a storey, or a height of its own
        let name = |id: ElementId| model.get(id).map_or(String::new(), |e| e.name.clone());
        let mut levels: Vec<ElementId> = model
            .levels()
            .map(|(e, _)| e.id)
            .filter(|l| z(*l) > z(x.level) + x.base_offset + 0.05)
            .collect();
        levels.sort_by(|a, b| z(*b).total_cmp(&z(*a)));
        let top = x.top(model);
        let now = top.map_or_else(|| t("Its own rise").to_string(), name);
        let mut to = None;
        crate::props::Combo::new("Climbs to")
            .selected_text(now)
            .show_ui(ui, |ui| {
                for id in levels {
                    if ui.selectable_label(top == Some(id), name(id)).clicked() {
                        to = Some(Some(id));
                    }
                }
                if ui
                    .selectable_label(top.is_none(), t("Its own rise"))
                    .clicked()
                {
                    to = Some(None);
                }
            });
        if let Some(to) = to {
            x.rise = to.is_none().then(|| x.rise_in(model));
            if to.is_some() {
                x.top_level = to;
            }
            return "Escalator rise";
        }
        let mut rise = x.rise_in(model);
        if size(ui, "escalator\u{4}Rise", &mut rise, 0.1, 50.0) {
            x.rise = Some(rise);
            label = "Escalator rise";
        }
    }
    if size(ui, "Base offset", &mut x.base_offset, -20.0, 20.0) {
        label = "Escalator height";
    }
    let least = if x.walkway { 0.0 } else { 5.0 };
    if crate::props::row(ui, "Inclination", |ui| {
        crate::props::fill(
            ui,
            egui::DragValue::new(&mut x.inclination)
                .range(least..=45.0)
                .speed(0.1)
                .max_decimals(1)
                .suffix("°"),
        )
        .changed()
    }) {
        label = "Escalator inclination";
    }
    let width = if x.walkway {
        "Pallet width"
    } else {
        "Step width"
    };
    if size(ui, width, &mut x.width, 0.4, 2.0) {
        label = "Escalator width";
    }
    if !x.is_flat()
        && crate::props::row(ui, "Flat steps at each landing", |ui| {
            crate::props::fill(ui, egui::DragValue::new(&mut x.flat).range(1..=6)).changed()
        })
    {
        label = "Escalator steps";
    }
    if crate::props::row(ui, "Rated speed", |ui| {
        crate::props::fill(
            ui,
            egui::DragValue::new(&mut x.speed)
                .range(0.1..=1.5)
                .speed(0.01)
                .max_decimals(2)
                .suffix(" m/s"),
        )
        .changed()
    }) {
        label = "Escalator speed";
    }
    if crate::props::choice(
        ui,
        "Carries",
        &mut x.down,
        &[
            (false, "escalator\u{4}Up", "The arrow in the plan points up"),
            (
                true,
                "escalator\u{4}Down",
                "The arrow in the plan points down",
            ),
        ],
    ) {
        label = "Escalator direction";
    }
    if crate::props::choice(
        ui,
        "Balustrade",
        &mut x.sheet,
        &[(false, "Glass", ""), (true, "Sheet metal", "")],
    ) {
        label = "Escalator balustrade";
    }
    if size(ui, "Handrail height", &mut x.handrail, 0.5, 1.5) {
        label = "Escalator balustrade";
    }
    if size(ui, "Truss depth", &mut x.truss, 0.2, 3.0) {
        label = "Escalator truss";
    }
    if size(ui, "Pit depth", &mut x.pit, 0.0, 3.0) {
        label = "Escalator pit";
    }
    if size(ui, "Headroom over the steps", &mut x.headroom, 1.8, 5.0) {
        label = "Escalator headroom";
    }
    let lay = x.layout(model);
    let len = crate::units::len;
    let mut text = format!(
        "{}: {} × {}",
        t("Outside size"),
        len(lay.length),
        len(x.outer_width())
    );
    if lay.steps > 0 {
        text += &format!("; {}: {}", t("steps on the incline"), lay.steps);
    }
    text += &format!(
        "; {}: {}",
        t("persons an hour, for guidance"),
        crate::i18n::num(x.capacity(), 0)
    );
    crate::props::note(ui, text);
    crate::props::note(
        ui,
        t("The sizes are for guidance; type them from the maker's data sheet."),
    );
    for p in x.problems(model) {
        ui.colored_label(ui.visuals().warn_fg_color, t(p));
    }
    label
}

#[cfg(test)]
mod tests {
    use super::*;
    use creabim_core::Level;

    #[test]
    fn two_clicks_set_one_the_way_it_climbs() {
        let mut doc = Document::new();
        let mut ids = vec![];
        for z in [0.0, 4.0] {
            let level = Level {
                elevation: z,
                height: 4.0,
            };
            let e = Element::new("L", ElementKind::Level(level));
            ids.push(e.id);
            doc.commit(Transaction::new("l").insert(e)).unwrap();
        }
        let mut st = PlanState::default();
        let mut sel = crate::selection::Selection::default();
        let mut put = |st: &mut PlanState, b: DVec2| {
            click(&mut doc, ids[0], DVec2::new(1.0, 1.0), st, &mut sel).unwrap();
            assert!(st.pending.is_some());
            click(&mut doc, ids[0], b, st, &mut sel).unwrap();
            assert!(st.pending.is_none());
            match &doc.model().get(sel.active.unwrap()).unwrap().kind {
                ElementKind::Escalator(x) => (x.clone(), x.layout(doc.model())),
                _ => panic!(),
            }
        };
        let (x, lay) = put(&mut st, DVec2::new(1.0, 3.0));
        assert!((x.rotation - 90.0).abs() < 1e-9 && lay.rise == 4.0);
        assert!(action(&mut st.members.escalator, "escalator.kind", "4"));
        let (x, lay) = put(&mut st, DVec2::new(13.0, 1.0));
        assert!(x.is_flat() && (lay.length - 12.0).abs() < 1e-9);
        let on = menu_items(&st.members.escalator);
        assert_eq!(on.iter().filter(|i| i.2).count(), 1);
    }
}
