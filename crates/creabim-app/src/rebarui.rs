//! A cast lintel's or ring beam's reinforcement in Properties (George
//! 2026-12-09, the reinforcement drawing's first stage): its bar marks as
//! the check designs them, or typed by hand, in one place.

use crate::i18n::tr;
use creabim_core::rebar::{self, Bar, Reinforcement, Role, Shape};
use creabim_core::{Element, ElementKind};
use creabim_services::rcbars::{self, ElementBars};
use creabim_services::statics::{self, Settings};
use eframe::egui;
use std::rc::Rc;

type Marks = Result<Vec<ElementBars>, Vec<String>>;

impl super::CreaBimApp {
    /// What the statics are worked out with: the open window's settings,
    /// else the ones last written, else the defaults.
    fn statics_settings(&self) -> Settings {
        match &self.statics {
            Some(st) => st.s.clone(),
            None => self.saved_settings("statics").unwrap_or_default(),
        }
    }

    /// Every cast lintel's and ring beam's bar marks, worked out once a
    /// change of the model (not every frame).
    fn bar_marks(&mut self) -> Rc<Marks> {
        let s = self.statics_settings();
        let tables = self.statics_tables();
        let model = self.doc.model();
        self.memo.get("rebar.marks", model, s.clone(), || {
            let td = statics::take_down(model, &s, &tables);
            let checks = creabim_services::rclintel::check_all(model, &td, &tables, &s);
            rcbars::element_bars(model, &checks, &tables, &s)
        })
    }

    /// The Reinforcement section of a cast lintel or ring beam; the undo
    /// label when it changed `k`.
    pub(super) fn rebar_fields(
        &mut self,
        ui: &mut egui::Ui,
        e: &Element,
        k: &mut ElementKind,
    ) -> &'static str {
        let ElementKind::Beam(b) = &*k else {
            return "";
        };
        let cast = b.lintel.as_ref().is_some_and(|l| l.cast.is_some());
        let ring = e.name == creabim_core::masonry::RING_BEAM && b.lintel.is_none();
        if !(cast || ring) || b.piece.is_some() {
            return "";
        }
        let marks = self.bar_marks();
        let mine = match &*marks {
            Ok(all) => all.iter().find(|m| m.id == e.id).cloned(),
            Err(_) => None,
        };
        let ElementKind::Beam(b) = k else {
            return "";
        };
        let mut label = "";
        crate::props::section(ui, "Reinforcement");
        match (&mut b.rebar, &mine) {
            (None, Some(m)) => {
                crate::props::note(
                    ui,
                    "Designed by the check (Statics › Checks); lengths in 50 mm steps, steel B500B.",
                );
                for bar in &m.bars {
                    show_bar(ui, bar);
                }
                total(ui, &m.bars);
                if crate::props::action(
                    ui,
                    "",
                    "Edit by hand",
                    "Copies the designed bar marks to this element to change them; the check then compares them with what it needs.",
                    true,
                )
                .clicked()
                {
                    b.rebar = Some(Reinforcement {
                        bars: m.bars.clone(),
                    });
                    label = "Reinforcement by hand";
                }
            }
            (None, None) => {
                let why = match &*marks {
                    Err(m) if !m.is_empty() => {
                        tr("The check needs these norm values first: {}").replace("{}", &m.join(", "))
                    }
                    _ => tr("Not checked yet: no load reaches it in the take-down (window Statics: loads and take-down)."),
                };
                crate::props::note(ui, why);
            }
            (Some(r), _) => {
                crate::props::note(
                    ui,
                    "Typed by hand: Statics › Checks marks it NOT OK where it gives less than the check needs.",
                );
                if let Some(m) = &mine {
                    let warn = ui.visuals().warn_fg_color;
                    for s in &m.short {
                        ui.colored_label(warn, format!("{} {s}", tr("NOT OK:")));
                    }
                }
                let mut remove = None;
                for (i, bar) in r.bars.iter_mut().enumerate() {
                    if edit_bar(ui, e.id, i, bar) {
                        label = "Reinforcement";
                    }
                    if crate::props::action(ui, "", "Remove", "", true).clicked() {
                        remove = Some(i);
                    }
                }
                if let Some(i) = remove {
                    r.bars.remove(i);
                    label = "Reinforcement";
                }
                total(ui, &r.bars);
                let (add, back) = crate::props::actions2(
                    ui,
                    "",
                    ("Add a bar mark", "", true),
                    (
                        "Design from the check",
                        "Drops the bars typed by hand: the check's design is used again.",
                        true,
                    ),
                );
                if add {
                    r.bars.push(Bar {
                        role: Role::Distribution,
                        phi: 12.0,
                        shape: Shape::Straight { length: 1000.0 },
                        count: 2,
                        spacing: None,
                    });
                    label = "Reinforcement";
                }
                if back {
                    b.rebar = None;
                    label = "Reinforcement from the check";
                }
            }
        }
        label
    }
}

fn show_bar(ui: &mut egui::Ui, bar: &Bar) {
    crate::props::row(ui, bar.role.label(), |ui| {
        ui.label(bar.text()).on_hover_text(rcbars::shape_text(bar));
    });
}

fn total(ui: &mut egui::Ui, bars: &[Bar]) {
    let kg: f64 = bars.iter().map(Bar::kg).sum();
    crate::props::row(ui, "Total weight", |ui| {
        ui.label(format!("{:.2} kg", kg).replace('.', ","));
    });
}

/// One bar mark's fields; whether any changed.
fn edit_bar(ui: &mut egui::Ui, id: creabim_core::ElementId, i: usize, bar: &mut Bar) -> bool {
    let mut changed = false;
    crate::props::row(ui, &format!("{} {}", tr("Bar mark"), i + 1), |ui| {
        ui.label(egui::RichText::new(bar.text()).strong())
            .on_hover_text(rcbars::shape_text(bar));
    });
    crate::props::row(ui, "Role", |ui| {
        egui::ComboBox::from_id_salt(("rebar.role", id, i))
            .selected_text(tr(bar.role.label()))
            .show_ui(ui, |ui| {
                for r in Role::ALL {
                    changed |= ui
                        .selectable_value(&mut bar.role, r, tr(r.label()))
                        .changed();
                }
            });
    });
    crate::props::row(ui, "Diameter", |ui| {
        egui::ComboBox::from_id_salt(("rebar.phi", id, i))
            .selected_text(format!("ØR{:.0}", bar.phi))
            .show_ui(ui, |ui| {
                for d in rebar::DIAMETERS {
                    changed |= ui
                        .selectable_value(&mut bar.phi, d, format!("ØR{d:.0}"))
                        .changed();
                }
            });
    });
    let mm = |ui: &mut egui::Ui, label: &str, v: &mut f64, lo: f64, hi: f64, step: f64| -> bool {
        crate::props::row(ui, label, |ui| {
            crate::props::fill(
                ui,
                egui::DragValue::new(v)
                    .range(lo..=hi)
                    .speed(step)
                    .suffix(" mm"),
            )
            .changed()
        })
    };
    match &mut bar.shape {
        Shape::Straight { length } => {
            if mm(ui, "Length", length, 50.0, 24000.0, 50.0) {
                *length = rebar::ceil50(*length);
                changed = true;
            }
        }
        Shape::Stirrup {
            width,
            height,
            hook,
        } => {
            changed |= mm(ui, "Stirrup width", width, 50.0, 2000.0, 5.0);
            changed |= mm(ui, "Stirrup height", height, 50.0, 2000.0, 5.0);
            changed |= mm(ui, "Hook", hook, 50.0, 300.0, 5.0);
        }
        Shape::Run { metres, lap } => {
            crate::props::row(ui, "Running metres", |ui| {
                changed |= crate::props::fill(
                    ui,
                    egui::DragValue::new(metres)
                        .range(0.0..=10000.0)
                        .speed(0.1)
                        .suffix(" m"),
                )
                .changed();
            });
            changed |= mm(ui, "Lap", lap, 0.0, 3000.0, 10.0);
        }
    }
    crate::props::row(ui, "Count", |ui| {
        changed |=
            crate::props::fill(ui, egui::DragValue::new(&mut bar.count).range(0..=999)).changed();
    });
    if let Some(s) = &mut bar.spacing {
        changed |= mm(ui, "Spacing", s, 25.0, 1000.0, 25.0);
    }
    changed
}
