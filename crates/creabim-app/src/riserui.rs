//! The dialog of the Pipe tool's Riser mode (George 2026-12-09: "nastavím
//! typ potrubia a systému, kliknem na miesto, kde má byť, a spýta sa ma
//! program na spodnú a hornú hranu stúpačky, buď od aktuálneho podlažia,
//! alebo od ±0,000"): the riser's place is clicked, then its bottom and top
//! are typed here and it is placed, one piece a storey.

use super::CreaBimApp;
use crate::pipesui::{self, RiserSpan};
use eframe::egui::{self, Vec2};

/// A height from ±0,000 as drawings write it: +3,050, −0,250, ±0,000.
fn level_text(v: f64) -> String {
    let t = crate::i18n::num(v.abs(), 3);
    if v > 0.0005 {
        format!("+{t}")
    } else if v < -0.0005 {
        format!("−{t}")
    } else {
        "±0,000".into()
    }
}

impl CreaBimApp {
    /// The riser's bottom and top asked, after its place was clicked.
    pub(super) fn riser_window(&mut self, ctx: &egui::Context) {
        let Some(mut ask) = self.plan.members.pipe.riser_ask.take() else {
            return;
        };
        let t = crate::i18n::tr;
        let model = self.doc.model();
        let floor = pipesui::floor_of(model, ask.level);
        let storey = model
            .get(ask.level)
            .map_or(String::new(), |e| e.name.clone());
        let draft = &self.plan.members.pipe;
        let mut span = draft.riser_span.unwrap_or_else(|| RiserSpan {
            datum: false,
            lo: draft.height,
            // into the storey above, through its ceiling
            hi: draft.height.max(0.0) + pipesui::storey_height(model, ask.level) + 1.0,
        });
        let what = format!(
            "{} – {}, {} {}",
            draft.system,
            draft
                .system_def()
                .map_or(String::new(), |s| t(s.name).to_string()),
            draft
                .pipe_type()
                .map_or(draft.pipe_type.clone(), |p| p.name.clone()),
            draft.size_label()
        );
        let keys = ask.shown > 1;
        ask.shown = ask.shown.saturating_add(1);
        let mut ok = false;
        let mut cancel = false;
        let area = self.mat.area.unwrap_or_else(|| ctx.content_rect());
        egui::Window::new(t("Riser"))
            .id(egui::Id::new("pipe.riser.dialog"))
            .collapsible(false)
            .resizable(false)
            .default_pos(area.center() - Vec2::new(170.0, 110.0))
            .constrain_to(area)
            .show(ctx, |ui| {
                ui.weak(&what);
                ui.add_space(4.0);
                ui.label(t("Heights from"));
                let was = span.datum;
                ui.radio_value(
                    &mut span.datum,
                    false,
                    format!(
                        "{} {} ({})",
                        t("the floor of the storey"),
                        storey,
                        level_text(floor)
                    ),
                );
                ui.radio_value(&mut span.datum, true, "±0,000");
                // switched: the same riser, its heights told the other way
                if span.datum != was {
                    let d = if span.datum { floor } else { -floor };
                    span.lo += d;
                    span.hi += d;
                }
                ui.add_space(4.0);
                egui::Grid::new("pipe.riser.grid")
                    .num_columns(2)
                    .show(ui, |ui| {
                        for (label, v) in [("Bottom edge", &mut span.lo), ("Top edge", &mut span.hi)] {
                            ui.label(t(label));
                            ui.add(
                                egui::DragValue::new(v)
                                    .range(-50.0..=200.0)
                                    .speed(0.01)
                                    .fixed_decimals(3)
                                    .suffix(" m"),
                            );
                            ui.end_row();
                        }
                    });
                let off = if span.datum { 0.0 } else { floor };
                let (lo, hi) = (span.lo + off, span.hi + off);
                if span.datum {
                    ui.weak(format!(
                        "= {} {}: {} … {}",
                        t("from the floor of"),
                        storey,
                        crate::i18n::num(lo - floor, 3),
                        crate::i18n::num(hi - floor, 3)
                    ));
                } else {
                    ui.weak(format!(
                        "= {}: {} … {}",
                        t("from ±0,000"),
                        level_text(lo),
                        level_text(hi)
                    ));
                }
                if hi - lo < 0.01 {
                    ui.colored_label(
                        ui.visuals().warn_fg_color,
                        t("The riser's top must be above its bottom."),
                    );
                } else {
                    // the storeys it goes through, worked out once a span
                    let key = ((lo * 1000.0).round() as i64, (hi * 1000.0).round() as i64);
                    if ask.storeys.as_ref().is_none_or(|s| s.0 != key) {
                        let mut names: Vec<String> = vec![];
                        for (l, ..) in pipesui::riser_pieces(model, ask.level, lo, hi) {
                            let n = model.get(l).map_or(String::new(), |e| e.name.clone());
                            if !names.contains(&n) {
                                names.push(n);
                            }
                        }
                        ask.storeys = Some((key, names.join(", ")));
                    }
                    if let Some((_, names)) = &ask.storeys {
                        ui.label(format!("{}: {names}", t("Storeys")));
                    }
                    let letter = draft
                        .system_def()
                        .and_then(|s| creabim_geom::mep::stack_letter(s.kind));
                    if creabim_geom::mep::passes_ceiling(model, lo, hi) {
                        match letter {
                            Some(l) => ui.label(
                                t("It goes through a ceiling: a stack, marked {}.").replace("{}", l),
                            ),
                            None => ui.label(t("It goes through a ceiling: a stack.")),
                        };
                    } else {
                        ui.weak(t(
                            "It stays within its storey: no stack and no mark (a rise or drop within a storey is none).",
                        ));
                    }
                }
                ui.weak(t("The heights are of the pipe's axis at its two ends."));
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    if ui.button(t("Place the riser")).clicked()
                        || (keys && ui.input(|i| i.key_pressed(egui::Key::Enter)))
                    {
                        ok = true;
                    }
                    if ui.button(t("Cancel")).clicked()
                        || (keys && ui.input(|i| i.key_pressed(egui::Key::Escape)))
                    {
                        cancel = true;
                    }
                });
            });
        self.plan.members.pipe.riser_span = Some(span);
        if cancel {
            self.status = t("Riser cancelled.").to_string();
            return;
        }
        if !ok {
            self.plan.members.pipe.riser_ask = Some(ask);
            return;
        }
        let off = if span.datum { 0.0 } else { floor };
        let draft = self.plan.members.pipe.clone();
        let mut sel = self.selection.clone();
        self.status = match pipesui::place_riser(
            &mut self.doc,
            &ask,
            &draft,
            span.lo + off,
            span.hi + off,
            &mut sel,
        ) {
            Ok(m) => m,
            Err(e) => e.to_string(),
        };
        self.selection = sel;
    }
}
