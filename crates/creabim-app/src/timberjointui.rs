//! The window of a timber connection typed by the designer (Statika ›
//! Drevené spoje): nails, screws, bolts or dowels, timber–timber or
//! steel–timber, checked by STN EN 1995-1-1 chapter 8
//! (creabim_services::timberjoint).

use super::CreaBimApp;
use creabim_core::fireparams::ParamTable;
use creabim_services::jointcheck::BoltResult;
use creabim_services::statics;
use creabim_services::timberjoint::{
    self as tj, Fastener, Layout, Material, Member, TimberJoint, DURATIONS,
};
use eframe::egui::{self, Vec2};

/// The open window: the joint, and its check for that input and the
/// tables.
#[derive(Default)]
pub struct TimberJointState {
    pub j: TimberJoint,
    cache: Option<(TimberJoint, usize, BoltResult)>,
}

fn tables_key(t: &[ParamTable]) -> usize {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    for x in t.iter().filter(|x| x.id.starts_with("stat_timber")) {
        x.id.hash(&mut h);
        x.rows.hash(&mut h);
    }
    h.finish() as usize
}

impl CreaBimApp {
    pub(super) fn timber_joint_action(&mut self, head: &str, arg: &str) -> bool {
        if head != "statics" || arg != "timber-joint" {
            return false;
        }
        if self.timber_joint.is_none() {
            self.timber_joint = Some(TimberJointState::default());
        }
        true
    }

    pub(super) fn timber_joint_window(&mut self, ctx: &egui::Context) {
        let Some(mut st) = self.timber_joint.take() else {
            return;
        };
        let t = crate::i18n::tr;
        let tables = self.statics_tables();
        let tk = tables_key(&tables);
        let fresh = matches!(&st.cache, Some((j, k, _)) if *j == st.j && *k == tk);
        if !fresh {
            st.cache = Some((st.j.clone(), tk, tj::check(&st.j, &tables)));
        }
        let mut open = true;
        let mut params = false;
        let area = self.mat.area.unwrap_or_else(|| ctx.content_rect());
        super::shell::window(t("Timber joints – nails, screws, bolts, dowels"))
            .id(egui::Id::new("timber_joint"))
            .open(&mut open)
            .default_pos(area.center() - Vec2::new(430.0, 330.0))
            .default_size(crate::app::shell::at_least(Vec2::new(860.0, 660.0)))
            .constrain_to(area)
            .show(ctx, |ui| {
                ui.add(egui::Label::new(egui::RichText::new(t("One connection with dowel-type fasteners by STN EN 1995-1-1, chapter 8: the Johansen failure modes with the rope effect, the effective number in a row, the least spacings and distances and the splitting across the grain.")).weak()).wrap());
                if ui.button(t("Norm values of the statics…")).clicked() {
                    params = true;
                }
                ui.separator();
                egui::ScrollArea::vertical().show(ui, |ui| {
                    form(ui, &mut st.j, &tables);
                    ui.separator();
                    if let Some((_, _, res)) = &st.cache {
                        super::steelframeui::result_grid(ui, "timber_joint.res", res);
                        if res.missing.is_empty() && !res.lines.is_empty() {
                            let ok = res.util <= 1.0 + 1e-9;
                            let col = if ok {
                                ui.visuals().text_color()
                            } else {
                                ui.visuals().error_fg_color
                            };
                            ui.colored_label(
                                col,
                                if ok {
                                    t("The joint meets the norm.")
                                } else {
                                    t("The joint does not meet the norm.")
                                },
                            );
                        }
                        ui.add(egui::Label::new(egui::RichText::new(t("Not checked here: the steel plate itself (STN EN 1993-1-8), block shear and plug shear of the timber (8.2.3(5), annex A), the withdrawal capacity Fax,Rk (type it from the fastener's or washer's capacity; 0 = no rope effect).")).weak()).wrap());
                    }
                });
            });
        if params {
            self.open_statics_params();
        }
        if open {
            self.timber_joint = Some(st);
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

fn deg(ui: &mut egui::Ui, v: &mut f64) {
    ui.add(
        egui::DragValue::new(v)
            .speed(1.0)
            .range(0.0..=90.0)
            .max_decimals(0)
            .suffix("°"),
    );
}

/// A member's row: material, class or ρk, thickness, angle, h and he.
fn member(ui: &mut egui::Ui, id: &str, m: &mut Member, panel: bool, tables: &[ParamTable]) {
    let t = crate::i18n::tr;
    ui.horizontal(|ui| {
        if panel {
            egui::ComboBox::from_id_salt((id, "mat"))
                .selected_text(t(m.material.label()))
                .show_ui(ui, |ui| {
                    for x in Material::ALL {
                        ui.selectable_value(&mut m.material, x, t(x.label()));
                    }
                });
        } else {
            m.material = Material::Timber;
        }
        match m.material {
            Material::Timber => {
                egui::ComboBox::from_id_salt((id, "class"))
                    .selected_text(m.class.clone())
                    .show_ui(ui, |ui| {
                        for (k, _) in statics::keys(tables, statics::T_TIMBER) {
                            ui.selectable_value(&mut m.class, k.clone(), k);
                        }
                    });
            }
            Material::Plywood => {
                ui.label("ρk");
                ui.add(
                    egui::DragValue::new(&mut m.rho_k)
                        .speed(5.0)
                        .range(0.0..=1200.0)
                        .max_decimals(0)
                        .suffix(" kg/m³"),
                )
                .on_hover_text(t(
                    "The plywood's characteristic density from its maker's declaration",
                ));
            }
            Material::Osb => {}
        }
        ui.label("t");
        mm(ui, &mut m.t);
    });
    ui.end_row();
    if m.material == Material::Timber {
        ui.label(t("  angle of the force to the grain"));
        ui.horizontal(|ui| {
            deg(ui, &mut m.angle);
            ui.label("h");
            mm(ui, &mut m.h);
            ui.label("he");
            mm(ui, &mut m.he);
            ui.weak(t("(h, he: splitting 8.1.4, fig. 8.1; 0 = not checked)"));
        });
        ui.end_row();
    }
}

/// The joint's input.
fn form(ui: &mut egui::Ui, j: &mut TimberJoint, tables: &[ParamTable]) {
    let t = crate::i18n::tr;
    egui::Grid::new("timber_joint.form")
        .num_columns(2)
        .spacing([10.0, 4.0])
        .show(ui, |ui| {
            ui.label(t("Fastener"));
            ui.horizontal(|ui| {
                egui::ComboBox::from_id_salt("tj_fastener")
                    .selected_text(t(j.fastener.label()))
                    .show_ui(ui, |ui| {
                        for x in Fastener::ALL {
                            ui.selectable_value(&mut j.fastener, x, t(x.label()));
                        }
                    });
                ui.label("d");
                mm(ui, &mut j.d);
                ui.label("fu");
                ui.add(
                    egui::DragValue::new(&mut j.fu)
                        .speed(5.0)
                        .range(0.0..=2000.0)
                        .max_decimals(0)
                        .suffix(" MPa"),
                )
                .on_hover_text(t("The fastener's tensile strength from its maker: nails at least 600 MPa, bolt class 4.6 = 400 MPa, 8.8 = 800 MPa"));
                if j.fastener != Fastener::Bolt && j.fastener != Fastener::Dowel {
                    ui.checkbox(&mut j.predrilled, t("predrilled"));
                }
            });
            ui.end_row();
            ui.label(t("Withdrawal capacity Fax,Rk"));
            ui.horizontal(|ui| {
                ui.add(
                    egui::DragValue::new(&mut j.fax)
                        .speed(0.1)
                        .range(0.0..=1000.0)
                        .max_decimals(2)
                        .suffix(" kN"),
                )
                .on_hover_text(t("(one fastener; in single shear the lower of the two members; 0 = unknown, no rope effect, 8.2.2(2))"));
            });
            ui.end_row();
            ui.label(t("Joint"));
            egui::ComboBox::from_id_salt("tj_layout")
                .selected_text(t(j.layout.label()))
                .show_ui(ui, |ui| {
                    for x in Layout::ALL {
                        ui.selectable_value(&mut j.layout, x, t(x.label()));
                    }
                });
            ui.end_row();
            if j.layout.has_side() {
                ui.label(if j.layout == Layout::TimberDouble || j.layout == Layout::SteelCentral {
                    t("Side members (each) 1")
                } else {
                    t("Member 1 (t1)")
                });
                member(ui, "tj_side", &mut j.side, !j.layout.steel(), tables);
            }
            if j.layout.has_main() {
                ui.label(if j.layout == Layout::TimberSingle {
                    t("Member 2 (t2, point side)")
                } else {
                    t("Middle member 2 (t2)")
                });
                member(ui, "tj_main", &mut j.main, false, tables);
            }
            if j.layout.steel() {
                ui.label(t("Steel plate"));
                ui.horizontal(|ui| {
                    ui.label("t");
                    mm(ui, &mut j.steel_t);
                    ui.checkbox(&mut j.tight_holes, t("holes with a tolerance under 0,1·d"))
                        .on_hover_text(t("8.2.3(1): a plate counts thick (t ≥ d) only with holes tighter than 0,1·d; otherwise it is taken as thin"));
                });
                ui.end_row();
            }
            ui.label(t("Service class, load duration"));
            ui.horizontal(|ui| {
                for s in 1..=3u8 {
                    ui.selectable_value(&mut j.service, s, s.to_string());
                }
                egui::ComboBox::from_id_salt("tj_dur")
                    .selected_text(t(DURATIONS
                        .iter()
                        .find(|d| d.0 == j.duration)
                        .map_or("Medium-term", |d| d.1)))
                    .show_ui(ui, |ui| {
                        for (k, l) in DURATIONS {
                            ui.selectable_value(&mut j.duration, k.to_string(), t(l));
                        }
                    });
            });
            ui.end_row();
            ui.label(t("Fasteners in a row, rows"));
            ui.horizontal(|ui| {
                ui.add(egui::DragValue::new(&mut j.n_row).range(1..=100));
                ui.label("×");
                ui.add(egui::DragValue::new(&mut j.rows).range(1..=100));
                ui.weak(t("(a row runs along the grain)"));
            });
            ui.end_row();
            ui.label(t("Spacings a1, a2"));
            ui.horizontal(|ui| {
                mm(ui, &mut j.a1);
                mm(ui, &mut j.a2);
            });
            ui.end_row();
            ui.label(t("End distance a3"));
            ui.horizontal(|ui| {
                mm(ui, &mut j.a3);
                ui.checkbox(&mut j.a3_loaded, t("loaded end"));
            });
            ui.end_row();
            ui.label(t("Edge distance a4"));
            ui.horizontal(|ui| {
                mm(ui, &mut j.a4);
                ui.checkbox(&mut j.a4_loaded, t("loaded edge"));
            });
            ui.end_row();
            ui.label(t("Design force of the joint Fv,Ed"));
            ui.add(
                egui::DragValue::new(&mut j.f_ed)
                    .speed(0.1)
                    .range(0.0..=100000.0)
                    .max_decimals(2)
                    .suffix(" kN"),
            );
            ui.end_row();
        });
}
