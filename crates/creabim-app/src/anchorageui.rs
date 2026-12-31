//! The window of a reinforcing bar's anchorage typed by the designer
//! (Statika › Kotevná dĺžka výstuže), checked by STN EN 1992-1-1, 8.4
//! (creabim_services::anchorage).

use super::CreaBimApp;
use creabim_core::fireparams::ParamTable;
use creabim_services::anchorage::{self as an, Anchor, Shape, Transverse};
use creabim_services::jointcheck::BoltResult;
use creabim_services::statics;
use eframe::egui::{self, Vec2};

/// The open window: the bar, and its check for that input and the
/// tables.
#[derive(Default)]
pub struct AnchorageState {
    pub a: Anchor,
    cache: Option<(Anchor, usize, BoltResult)>,
}

fn tables_key(t: &[ParamTable]) -> usize {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    for x in t
        .iter()
        .filter(|x| x.id.starts_with("stat_concrete") || x.id == "stat_rebar")
    {
        x.id.hash(&mut h);
        x.rows.hash(&mut h);
    }
    h.finish() as usize
}

impl CreaBimApp {
    pub(super) fn anchorage_action(&mut self, head: &str, arg: &str) -> bool {
        if head != "statics" || arg != "anchorage" {
            return false;
        }
        if self.anchorage.is_none() {
            self.anchorage = Some(AnchorageState::default());
        }
        true
    }

    pub(super) fn anchorage_window(&mut self, ctx: &egui::Context) {
        let Some(mut st) = self.anchorage.take() else {
            return;
        };
        let t = crate::i18n::tr;
        let tables = self.statics_tables();
        let tk = tables_key(&tables);
        let fresh = matches!(&st.cache, Some((a, k, _)) if *a == st.a && *k == tk);
        if !fresh {
            st.cache = Some((st.a.clone(), tk, an::check(&st.a, &tables).0));
        }
        let mut open = true;
        let mut params = false;
        let area = self.mat.area.unwrap_or_else(|| ctx.content_rect());
        super::shell::window(t("Anchorage length of reinforcement"))
            .id(egui::Id::new("anchorage"))
            .open(&mut open)
            .default_pos(area.center() - Vec2::new(400.0, 320.0))
            .default_size(crate::app::shell::at_least(Vec2::new(800.0, 640.0)))
            .constrain_to(area)
            .show(ctx, |ui| {
                ui.add(egui::Label::new(egui::RichText::new(t("The design anchorage length lbd of one bar by STN EN 1992-1-1, 8.4: the bond stress fbd, the basic length lb,rqd, the coefficients α1–α5 of table 8.2 and the least length lb,min.")).weak()).wrap());
                if ui.button(t("Norm values of the statics…")).clicked() {
                    params = true;
                }
                ui.separator();
                egui::ScrollArea::vertical().show(ui, |ui| {
                    form(ui, &mut st.a, &tables);
                    ui.separator();
                    if let Some((_, _, res)) = &st.cache {
                        super::steelframeui::result_grid(ui, "anchorage.res", res);
                    }
                });
            });
        if params {
            self.open_statics_params();
        }
        if open {
            self.anchorage = Some(st);
        }
    }
}

fn mm(ui: &mut egui::Ui, v: &mut f64) {
    ui.add(
        egui::DragValue::new(v)
            .speed(0.5)
            .range(0.0..=10000.0)
            .max_decimals(1)
            .suffix(" mm"),
    );
}

/// The bar's input.
fn form(ui: &mut egui::Ui, a: &mut Anchor, tables: &[ParamTable]) {
    let t = crate::i18n::tr;
    egui::Grid::new("anchorage.form")
        .num_columns(2)
        .spacing([10.0, 4.0])
        .show(ui, |ui| {
            ui.label(t("Concrete, steel"));
            ui.horizontal(|ui| {
                egui::ComboBox::from_id_salt("an_concrete")
                    .selected_text(a.concrete.clone())
                    .show_ui(ui, |ui| {
                        for (k, _) in statics::keys(tables, statics::T_CONCRETE) {
                            ui.selectable_value(&mut a.concrete, k.clone(), k);
                        }
                    });
                egui::ComboBox::from_id_salt("an_steel")
                    .selected_text(a.steel.clone())
                    .show_ui(ui, |ui| {
                        for (k, _) in statics::keys(tables, statics::T_REBAR) {
                            ui.selectable_value(&mut a.steel, k.clone(), k);
                        }
                    });
            });
            ui.end_row();
            ui.label(t("Bar diameter φ"));
            ui.horizontal(|ui| {
                mm(ui, &mut a.phi);
                ui.checkbox(&mut a.pair, t("pair of bars of a welded fabric"))
                    .on_hover_text(t("8.4.3(4): φn = φ·√2"));
            });
            ui.end_row();
            ui.label(t("Bond and force"));
            ui.horizontal(|ui| {
                ui.checkbox(&mut a.good_bond, t("good bond conditions"))
                    .on_hover_text(t("Fig. 8.2: by the bar's position during concreting; otherwise η1 = 0,7"));
                ui.checkbox(&mut a.compression, t("bar in compression"));
            });
            ui.end_row();
            ui.label(t("Shape of the end"));
            egui::ComboBox::from_id_salt("an_shape")
                .selected_text(t(a.shape.label()))
                .show_ui(ui, |ui| {
                    for x in Shape::ALL {
                        ui.selectable_value(&mut a.shape, x, t(x.label()));
                    }
                });
            ui.end_row();
            ui.label("As,req / As,prov");
            ui.add(
                egui::DragValue::new(&mut a.ratio)
                    .speed(0.01)
                    .range(0.0..=1.0)
                    .max_decimals(3),
            )
            .on_hover_text(t("σsd = fyd·As,req/As,prov; 1 = the bar fully stressed"));
            ui.end_row();
            ui.label(t("Clear spacing a, side cover c1, cover c"));
            ui.horizontal(|ui| {
                mm(ui, &mut a.a);
                mm(ui, &mut a.c1);
                mm(ui, &mut a.c);
            })
            .response
            .on_hover_text(t("Fig. 8.3: cd = min(a/2; c1; c) for a straight bar, min(a/2; c1) for a bend or hook, c for a loop"));
            ui.end_row();
            ui.label(t("Transverse bars along lbd ΣAst"));
            ui.horizontal(|ui| {
                ui.add(
                    egui::DragValue::new(&mut a.ast)
                        .speed(1.0)
                        .range(0.0..=100000.0)
                        .max_decimals(0)
                        .suffix(" mm²"),
                );
                egui::ComboBox::from_id_salt("an_k")
                    .selected_text(t(a.transverse.label()))
                    .show_ui(ui, |ui| {
                        for x in Transverse::ALL {
                            ui.selectable_value(&mut a.transverse, x, t(x.label()));
                        }
                    });
                ui.checkbox(&mut a.beam, t("beam"))
                    .on_hover_text(t("ΣAst,min = 0,25·As in a beam, 0 in a slab"));
            });
            ui.end_row();
            ui.label(t("Welded transverse bar"));
            ui.checkbox(&mut a.welded, t("α4 = 0,7 (fig. 8.1 e)"));
            ui.end_row();
            ui.label(t("Transverse pressure p"));
            ui.add(
                egui::DragValue::new(&mut a.p)
                    .speed(0.1)
                    .range(0.0..=100.0)
                    .max_decimals(2)
                    .suffix(" MPa"),
            );
            ui.end_row();
            ui.label(t("Length available"));
            ui.horizontal(|ui| {
                mm(ui, &mut a.available);
                ui.weak(t("(0 = not checked)"));
            });
            ui.end_row();
        });
}
