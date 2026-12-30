//! The window of a drilled soakaway well (George 2026-12-30, his
//! schematic section): the borehole's values of the hydrogeological
//! survey entered, none proposed; then placed as any catalogue object. A
//! placed one opens the same window from its properties to be changed.

use super::{CreaBimApp, Tool};
use creabim_core::catalogue::soakwell::{self, metres, Well, CASING, COVERS};
use creabim_core::{Element, ElementId, ElementKind, Model};
use eframe::egui::{self, Vec2};

/// The window's state: the well, and the placed one it changes.
#[derive(Clone, Copy, Debug, Default)]
pub struct WellDraft {
    pub well: Well,
    pub of: Option<ElementId>,
}

/// What a placed well's properties ask for.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum WellAsk {
    Change,
    Drawing,
}

/// The well placed object `e` is.
fn well_of(model: &Model, e: &Element) -> Option<Well> {
    soakwell::of_key(
        creabim_core::objects::type_of(model, e)?
            .catalogue
            .as_deref()?,
    )
}

/// A placed well's values and its two buttons, in its properties.
pub(super) fn well_fields(ui: &mut egui::Ui, model: &Model, e: &Element) -> Option<WellAsk> {
    let w = well_of(model, e)?;
    let t = crate::i18n::t;
    for (k, v) in [
        ("Depth of the borehole", w.depth),
        ("Perforated casing", w.perforated),
        ("Sump", w.sump),
    ] {
        crate::props::row(ui, k, |ui| {
            ui.label(format!("{} m", metres(v)));
        });
    }
    let mut ask = None;
    if ui
        .button(t("Change the soakaway well…"))
        .on_hover_text(t("Its depth, casing, borehole, inlet and cover"))
        .clicked()
    {
        ask = Some(WellAsk::Change);
    }
    let drawn = !creabim_geom::welldetail::views_of(model, e.id).is_empty();
    let label = if drawn {
        "Open the soakaway well drawing"
    } else {
        "Soakaway well drawing for ZTI"
    };
    if ui
        .button(t(label))
        .on_hover_text(t("Schematic section of the drilled soakaway well with its chamber, inlet, casing, sump, lengths and levels, on a sheet of its own under Drawings to print. The drawing set makes it too."))
        .clicked()
    {
        ask = Some(WellAsk::Drawing);
    }
    ask
}

/// The well's values to enter.
fn values(ui: &mut egui::Ui, w: &mut Well) {
    let t = crate::i18n::t;
    egui::Grid::new("site.well.values")
        .num_columns(2)
        .spacing([14.0, 4.0])
        .show(ui, |ui| {
            for (label, v, hi) in [
                ("Depth of the borehole", &mut w.depth, 200.0),
                ("Perforated casing", &mut w.perforated, 200.0),
                ("Sump", &mut w.sump, 20.0),
            ] {
                ui.label(t(label));
                ui.add(
                    egui::DragValue::new(v)
                        .range(0.0..=hi)
                        .speed(0.1)
                        .max_decimals(2)
                        .suffix(" m"),
                );
                ui.end_row();
            }
            for (label, v, hi) in [
                ("Diameter of the borehole", &mut w.bore, 2000.0),
                ("Inlet pipe's bottom under the ground", &mut w.inlet, 5000.0),
            ] {
                ui.label(t(label));
                let mut mm = (*v * 1000.0).round();
                if ui
                    .add(
                        egui::DragValue::new(&mut mm)
                            .range(0.0..=hi)
                            .speed(5.0)
                            .max_decimals(0)
                            .suffix(" mm"),
                    )
                    .changed()
                {
                    *v = mm / 1000.0;
                }
                ui.end_row();
            }
            ui.label(t("Cast iron cover"));
            egui::ComboBox::from_id_salt("site.well.cover")
                .selected_text(w.cover)
                .show_ui(ui, |ui| {
                    for c in COVERS {
                        ui.selectable_value(&mut w.cover, c, c);
                    }
                });
            ui.end_row();
            ui.label(t("Solid casing"));
            ui.label(if w.problem().is_none() {
                format!("{} m", metres(w.solid()))
            } else {
                "–".into()
            });
            ui.end_row();
            ui.label(t("Casing and inlet"));
            ui.label(format!("DN {CASING}"));
            ui.end_row();
        });
}

impl CreaBimApp {
    /// `site:soakwell`: open the window.
    pub(super) fn well_action(&mut self, head: &str, arg: &str) -> bool {
        if head != "site" || arg != "soakwell" {
            return false;
        }
        let keep = self.well.filter(|d| d.of.is_none());
        self.well = Some(keep.unwrap_or_default());
        true
    }

    /// The window, while it is open.
    pub(super) fn well_window(&mut self, ctx: &egui::Context) {
        let Some(mut d) = self.well else {
            return;
        };
        let t = crate::i18n::t;
        let mut open = true;
        let mut done = false;
        let area = self.mat.area.unwrap_or_else(|| ctx.content_rect());
        super::shell::window(t("Drilled soakaway well"))
            .id(egui::Id::new("site.soakwell"))
            .open(&mut open)
            .default_pos(area.center() - Vec2::new(210.0, 180.0))
            .default_size(crate::app::shell::at_least(Vec2::new(420.0, 340.0)))
            .constrain_to(area)
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    ui.weak(t("Chamber D600 with a cast iron cover, inlet and casing DN 200, vent head. The borehole's depth, its diameter and the casing's lengths are the hydrogeological survey's: enter them."));
                    ui.add_space(6.0);
                    values(ui, &mut d.well);
                    ui.add_space(6.0);
                    let problem = d.well.problem();
                    if let Some(p) = problem {
                        ui.colored_label(ui.visuals().warn_fg_color, t(p));
                    }
                    let label = if d.of.is_some() {
                        "Change it"
                    } else {
                        "Place it"
                    };
                    done = ui
                        .add_enabled(problem.is_none(), egui::Button::new(t(label)))
                        .clicked();
                });
            });
        if done {
            match d.of {
                Some(id) => {
                    self.change_well(id, &d.well);
                    open = false;
                }
                None => {
                    let unit = soakwell::well(&d.well);
                    let what = crate::i18n::tr(&unit.name);
                    self.status = format!(
                        "{what}: {}",
                        t("click in a plan or the 3D view to place it. Space turns it; Esc ends.")
                    );
                    self.plan.objects.current = Some(unit);
                    self.plan.objects.offset = None;
                    self.plan.objects.project_type = None;
                    self.plan.cancel();
                    self.plan.tool = Tool::Object;
                    self.park(what);
                }
            }
        }
        self.well = open.then_some(d);
    }

    /// What the properties of placed well `id` asked for.
    pub(super) fn well_asked(&mut self, id: ElementId, ask: WellAsk) {
        let model = self.doc.model();
        match ask {
            WellAsk::Change => {
                if let Some(well) = model.get(id).and_then(|e| well_of(model, e)) {
                    self.well = Some(WellDraft { well, of: Some(id) });
                }
            }
            WellAsk::Drawing => {
                let Some((tx, sheet)) = creabim_geom::docset::well_sheet(model, id) else {
                    return;
                };
                if let Some(tx) = tx {
                    let r = self.doc.commit(tx);
                    self.report(
                        r,
                        "Soakaway well drawing: its sheet made under Drawings to print. It redraws itself when the well changes.",
                    );
                }
                self.active_view = Some(sheet);
            }
        }
    }

    /// Placed well `id` with other values: its type swapped, its cover
    /// staying on the ground.
    fn change_well(&mut self, id: ElementId, w: &Well) {
        let c = soakwell::well(w);
        let model = self.doc.model();
        let Some(before) = model.get(id).cloned() else {
            return;
        };
        let was = creabim_core::objects::type_of(model, &before).map(|t| t.offset);
        let (mut tx, type_id) = creabim_core::objects::add_to_model(model, &c);
        tx.label = "Soakaway well".into();
        let mut after = before.clone();
        after.name = c.name.clone();
        after.of_type = Some(creabim_core::TypeRef::new(type_id));
        if let (ElementKind::Object(o), Some(was)) = (&mut after.kind, was) {
            o.offset += c.object.offset - was;
        }
        tx = tx.replace(before, after);
        self.status = match self.doc.commit(tx) {
            Ok(_) => crate::i18n::tr(&c.name),
            Err(e) => format!("Couldn't do that: {e}"),
        };
    }
}
