//! Turning an element into a free form ([`creabim_core::freeform`]) in
//! Properties, what its top follows, and the data it is calculated with.

use super::CreaBimApp;
use creabim_core::freeform::{self, CalcData, Datum};
use creabim_core::members::Profile;
use creabim_core::{Element, ElementId, ElementKind, Model};
use eframe::egui;

/// What a free form lacks for calculations, in a line.
pub(super) fn lacks(missing: &[Datum]) -> String {
    missing
        .iter()
        .map(|d| crate::i18n::tr(d.label()))
        .collect::<Vec<_>>()
        .join(", ")
}

/// A datum's row: ticked it is typed by hand, else `auto` says what the
/// calculation takes.
fn datum(
    ui: &mut egui::Ui,
    label: &str,
    v: &mut Option<f64>,
    start: f64,
    auto: String,
    field: impl FnOnce(&mut f64) -> egui::DragValue<'_>,
) -> bool {
    crate::props::row(ui, label, |ui| {
        let mut on = v.is_some();
        let mut changed = crate::props::tick(ui, &mut on, "", 18.0)
            .on_hover_text(crate::i18n::t("Typed by hand"))
            .changed();
        if changed {
            *v = on.then_some(start);
        }
        match v {
            Some(v) => changed |= crate::props::fill(ui, field(v)).changed(),
            None => {
                ui.weak(auto);
            }
        }
        changed
    })
}

/// The sections a column or beam is calculated with, if it has a plain one.
fn section_of(e: &Element) -> Option<[f64; 2]> {
    match &e.kind {
        ElementKind::Column(c) if c.piece.is_none() => match c.profile {
            Profile::Rectangle { width, depth } => Some([width, depth]),
            Profile::Round { .. } => None,
        },
        ElementKind::Beam(b) if b.piece.is_none() => Some([b.width, b.depth]),
        _ => None,
    }
}

fn set_section(e: &mut Element, [w, d]: [f64; 2]) {
    match &mut e.kind {
        ElementKind::Column(c) => c.profile = Profile::Rectangle { width: w, depth: d },
        ElementKind::Beam(b) => (b.width, b.depth) = (w, d),
        _ => {}
    }
}

/// The rows of [`CalcData`]; whether something changed.
fn data_rows(ui: &mut egui::Ui, model: &Model, e: &Element, d: &mut CalcData) -> bool {
    let mut changed = false;
    let plate = freeform::plate_thickness(e).is_some();
    if plate || matches!(e.kind, ElementKind::Stair(_)) {
        let a = freeform::quantity(model, e).map_or(0.0, |q| q.area);
        let auto = format!("{} m²", crate::i18n::num(a, 2));
        changed |= datum(ui, "Area", &mut d.area, a, auto, |v| {
            egui::DragValue::new(v)
                .speed(0.1)
                .range(0.0..=1e6)
                .max_decimals(3)
                .suffix(" m²")
        });
    }
    if plate {
        let t = freeform::thickness(e).unwrap_or(0.0);
        changed |= datum(
            ui,
            "Thickness",
            &mut d.thickness,
            t,
            crate::units::len(t),
            |v| crate::units::drag(v).range(0.001..=20.0),
        );
        let u = creabim_core::thermal::of_element(model, e).and_then(|t| t.u);
        changed |= datum(
            ui,
            "U",
            &mut d.u,
            u.unwrap_or(1.0),
            u.map_or_else(
                || crate::i18n::tr("unknown"),
                |u| format!("{} W/(m²K)", crate::i18n::num(u, 3)),
            ),
            |v| {
                egui::DragValue::new(v)
                    .speed(0.01)
                    .range(0.01..=20.0)
                    .max_decimals(3)
                    .suffix(" W/(m²K)")
            },
        );
        changed |= datum(
            ui,
            "Self-weight",
            &mut d.weight,
            1.0,
            crate::i18n::tr("by its build-up"),
            |v| {
                egui::DragValue::new(v)
                    .speed(0.05)
                    .range(0.0..=1000.0)
                    .max_decimals(3)
                    .suffix(" kN/m²")
            },
        );
    }
    if let Some([w, h]) = section_of(e) {
        let mut on = d.section.is_some();
        let auto = format!("{} × {}", crate::units::len(w), crate::units::len(h));
        crate::props::row(ui, "Cross-section", |ui| {
            if crate::props::tick(ui, &mut on, "", 18.0)
                .on_hover_text(crate::i18n::t("Typed by hand"))
                .changed()
            {
                d.section = on.then_some([w, h]);
                changed = true;
            }
            if !on {
                ui.weak(auto);
            }
        });
        if let Some([w, h]) = &mut d.section {
            for (label, v) in [("Width", w), ("Depth", h)] {
                changed |= crate::props::row(ui, label, |ui| {
                    crate::props::fill(ui, crate::units::drag(v).range(0.01..=10.0)).changed()
                });
            }
        }
    }
    changed
}

impl CreaBimApp {
    /// What Properties offers of free forms for element `e`: to turn it
    /// into one, or its top, its calculation data and the way back.
    pub(super) fn free_rows(&mut self, ui: &mut egui::Ui, e: &Element) {
        let Some(f) = e.free.as_deref() else {
            self.free_button(ui, e);
            return;
        };
        let ids = self.free_picked(e, |x| x.free.is_some());
        ui.colored_label(
            ui.visuals().warn_fg_color,
            crate::i18n::t("Free form: edited by its points, edges and faces (Tab, then drag them; right-click an edge adds a point). The sizes below are the original element's."),
        );
        let mut now = f.clone();
        let mut label = "";
        if self.free_top(ui, e, &mut now.top) {
            label = "Top of the free form";
        }
        if crate::props::action(
            ui,
            "Shape",
            "Original shape",
            "Back to the shape its sizes give: what was changed by hand on its body is lost (Ctrl+Z brings it back)",
            true,
        )
        .clicked()
        {
            self.free_back(&ids);
            return;
        }
        let hint = "say:What the calculations take of this element. Unticked, it is measured on the body or taken from its build-up; ticked, it is what you type.";
        if self.prop_header(ui, "freedata", "Calculation data", true, Some(hint)) {
            let model = self.doc.model();
            let missing = freeform::missing(e);
            if !missing.is_empty() {
                ui.colored_label(
                    ui.visuals().warn_fg_color,
                    crate::i18n::t("Its body no longer matches its build-up. Type for the calculations: {}. Until then they take the original element's.")
                        .replace("{}", &lacks(&missing)),
                );
            }
            if data_rows(ui, model, e, &mut now.data) {
                label = "Calculation data";
            }
        }
        if !label.is_empty() && now != *f {
            let r = self.doc.edit_merged(e.id, label, |e| {
                if let Some(s) = now.data.section {
                    set_section(e, s);
                }
                e.free = Some(Box::new(now.clone()));
            });
            self.report(r, crate::i18n::tr(label));
        }
    }

    /// The elements an action on `e` is for: all picked with it that fit.
    fn free_picked(&self, e: &Element, fits: impl Fn(&Element) -> bool) -> Vec<ElementId> {
        if !self.selection.contains(e.id) {
            return vec![e.id];
        }
        let model = self.doc.model();
        self.selection
            .all()
            .into_iter()
            .filter(|id| model.get(*id).is_some_and(&fits))
            .collect()
    }

    fn free_button(&mut self, ui: &mut egui::Ui, e: &Element) {
        if !matches!(
            e.kind,
            ElementKind::Wall(_)
                | ElementKind::Slab(_)
                | ElementKind::Roof(_)
                | ElementKind::Stair(_)
                | ElementKind::Column(_)
                | ElementKind::Beam(_)
        ) {
            return;
        }
        let why = freeform::refusal(self.doc.model(), e);
        let tip = "Its shape is then edited by points, edges and faces. It keeps its name, type, build-up, material, level and openings, and its place in schedules and calculations.";
        if crate::props::action(
            ui,
            "Shape",
            "Turn into a free form",
            why.unwrap_or(tip),
            why.is_none(),
        )
        .clicked()
        {
            let model = self.doc.model();
            let ids = self.free_picked(e, |x| freeform::refusal(model, x).is_none());
            match creabim_geom::freeform::convert(model, &ids) {
                Ok(tx) => {
                    let r = self.doc.commit(tx);
                    self.report(
                        r,
                        crate::i18n::tr(
                            "Turned into a free form: Tab edits it by its points, edges and faces.",
                        ),
                    );
                }
                Err(why) => self.status = why,
            }
        }
    }

    /// `ids` back to the shape their sizes give: one undo step.
    pub(super) fn free_back(&mut self, ids: &[ElementId]) {
        let tx = freeform::restore(self.doc.model(), ids);
        let r = self.doc.commit(tx);
        self.report(r, crate::i18n::tr("It has the shape its sizes give again."));
    }

    /// What the top follows: nothing, or a level over the element's own.
    fn free_top(&self, ui: &mut egui::Ui, e: &Element, top: &mut Option<freeform::TopTie>) -> bool {
        let model = self.doc.model();
        let own = creabim_core::levels::level_of(&e.kind).and_then(|l| model.level(l));
        let Some(own) = own else { return false };
        let before = *top;
        let name = |t: &Option<freeform::TopTie>| {
            t.and_then(|t| model.get(t.level)).map_or_else(
                || crate::i18n::tr("Keeps its own height"),
                |l| crate::i18n::tr(&l.name),
            )
        };
        crate::props::row(ui, "Top follows", |ui| {
            egui::ComboBox::from_id_salt("free.top")
                .icon(crate::props::combo_icon)
                .width(ui.available_width())
                .selected_text(name(top))
                .show_ui(ui, |ui| {
                    if ui.selectable_label(top.is_none(), name(&None)).clicked() {
                        *top = None;
                    }
                    for (l, at) in model.levels().filter(|(_, l)| l.elevation > own.elevation) {
                        let on = top.is_some_and(|t| t.level == l.id);
                        let text = format!(
                            "{} ({})",
                            crate::i18n::tr(&l.name),
                            crate::units::len(at.elevation)
                        );
                        if ui.selectable_label(on, text).clicked() {
                            *top = freeform::tie(model, e, l.id);
                        }
                    }
                })
                .response
                .on_hover_text(crate::i18n::t(
                    "When this level moves, the top of the body moves with it",
                ));
        });
        *top != before
    }
}
