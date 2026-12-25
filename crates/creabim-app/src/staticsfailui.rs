//! The members that do not satisfy a statics check, shown in red in the
//! plans and in 3D (George 2026-12-20): the timber roof, the timber
//! floor, the joist hangers, the steel frame (tie rods included), the RC
//! lintels and ring beams, the RC columns and beams and the footings. A
//! small window lists them with what fails; a double-click selects one.
//! Worked out again whenever the model changes while it is shown.

use super::CreaBimApp;
use creabim_core::ElementId;
use creabim_services::steelframe::Verdict;
use creabim_services::{floorcheck, hangercheck, statics};
use eframe::egui;

/// What is shown: the model's revision it was worked out for, and each
/// failing element with what fails.
#[derive(Clone, Debug, Default)]
pub struct StaticsFailing {
    pub rev: Option<u64>,
    pub items: Vec<(ElementId, String)>,
}

fn f2(v: f64) -> String {
    crate::i18n::num(v, 2)
}

impl CreaBimApp {
    /// Statika › Zvýrazniť nevyhovujúce prvky: on or off.
    pub(super) fn toggle_statics_failing(&mut self) {
        if self.statics_failing.take().is_some() {
            self.plan.failing.clear();
            self.selection_key = None;
        } else {
            self.statics_failing = Some(StaticsFailing::default());
        }
    }

    /// Every statics check run on the model as it is now: the elements
    /// that do not satisfy, each once (the first reason, the others
    /// added).
    fn statics_failing_now(&self) -> Vec<(ElementId, String)> {
        let model = self.doc.model();
        let ss = self.roof_statics_settings();
        let tables = self.statics_tables();
        let td = statics::take_down(model, &ss, &tables);
        let mut out: Vec<(ElementId, String)> = vec![];
        let mut add = |id: ElementId, why: String| match out.iter_mut().find(|o| o.0 == id) {
            Some(o) => {
                if !o.1.contains(&why) {
                    o.1.push_str("; ");
                    o.1.push_str(&why);
                }
            }
            None => out.push((id, why)),
        };
        // the timber roof
        let has_framing = model.iter().any(|e| creabim_core::framing::of(e).is_some());
        let rc = has_framing.then(|| self.roof_check_now().1);
        if let Some(rc) = &rc {
            for c in rc.checks.iter().filter(|c| c.ok() == Some(false)) {
                for id in &c.ids {
                    add(
                        *id,
                        format!(
                            "Krov {} {}: využitie {}",
                            c.mark,
                            c.sect,
                            f2(c.util.unwrap_or(0.0))
                        ),
                    );
                }
            }
        }
        // the timber floor
        for r in floorcheck::check(model, &ss, &tables, &td) {
            if r.ok() == Some(false) {
                let gov = r
                    .governs()
                    .map(|l| format!(" ({})", l.0.split(" =").next().unwrap_or(&l.0)))
                    .unwrap_or_default();
                add(
                    r.id,
                    format!(
                        "Trámový strop {} {}: využitie {}{gov}",
                        r.name,
                        r.sect,
                        f2(r.util.unwrap_or(0.0))
                    ),
                );
            }
        }
        // the joist hangers, on their members
        if !creabim_core::hanger::hangers(model).is_empty() {
            for r in hangercheck::check(model, &ss, &tables, &td, rc.as_ref()) {
                if r.ok() == Some(false) {
                    add(
                        r.member,
                        format!(
                            "Papuča {} ({}): využitie {}",
                            r.product,
                            r.name,
                            f2(r.util.unwrap_or(0.0))
                        ),
                    );
                }
            }
        }
        // the steel frame, its tie rods too
        if has_framing {
            let sf = self.steel_frame_now().1;
            for (b, c) in sf.bars.iter().zip(&sf.checks) {
                let Some(c) = c else { continue };
                if matches!(c.verdict, Verdict::Heavier | Verdict::NoneFits) {
                    add(
                        b.id,
                        format!(
                            "Oceľ {} {}: využitie {} ({})",
                            b.mark,
                            b.section.name,
                            f2(c.util),
                            c.what
                        ),
                    );
                }
            }
        }
        // the RC lintels, ring beams, columns, beams and the footings
        for c in statics::checks(model, &td, &tables, &ss) {
            for (id, why) in c.failing() {
                add(id, why);
            }
        }
        out
    }

    /// While shown: worked out again for a changed model, the plans and
    /// 3D told, and the list in its window.
    pub(super) fn statics_failing_window(&mut self, ctx: &egui::Context) {
        let Some(mut st) = self.statics_failing.take() else {
            return;
        };
        let t = crate::i18n::tr;
        let rev = self.doc.model().revision();
        if st.rev != Some(rev) {
            st.items = self.statics_failing_now();
            st.rev = Some(rev);
            self.plan.failing = st.items.iter().map(|i| i.0).collect();
            // 3D: the red tint goes with the selection's highlight
            self.selection_key = None;
        }
        let mut open = true;
        let mut pick: Option<ElementId> = None;
        let area = self.mat.area.unwrap_or_else(|| ctx.content_rect());
        super::shell::window(t("Members that do not satisfy"))
            .id(egui::Id::new("statics_failing"))
            .open(&mut open)
            .default_pos(area.right_top() + egui::Vec2::new(-460.0, 60.0))
            .default_size(egui::Vec2::new(440.0, 260.0))
            .constrain_to(area)
            .show(ctx, |ui| {
                if st.items.is_empty() {
                    ui.label(t("Every checked member satisfies (timber roof, timber floor, joist hangers, steel frame, RC lintels and ring beams, RC columns and beams, concrete stairs, footings)."));
                    return;
                }
                ui.colored_label(
                    super::roofcheckui::FAIL,
                    format!(
                        "{}: {}",
                        t("Shown in red in the plans and in 3D"),
                        st.items.len()
                    ),
                );
                ui.weak(t("Double-click a row to select the member. Change its section (or the support, the spacing) and the list follows the model."));
                ui.separator();
                egui::ScrollArea::vertical().show(ui, |ui| {
                    for (id, why) in &st.items {
                        let r = ui.add(
                            egui::Label::new(egui::RichText::new(why).color(super::roofcheckui::FAIL))
                                .wrap()
                                .sense(egui::Sense::click()),
                        );
                        if r.double_clicked() {
                            pick = Some(*id);
                        }
                    }
                });
            });
        if let Some(id) = pick {
            self.selection.only(id);
            self.frame_selection();
        }
        if open {
            self.statics_failing = Some(st);
        } else {
            self.plan.failing.clear();
            self.selection_key = None;
        }
    }
}
