//! The expansion vessel ([`creabim_services::expvessel`], STN EN 12828
//! Annex D): the heating's water part by part, the vessel it needs and
//! the heat source's built-in one checked.

use super::CreaBimApp;
use creabim_services::expvessel;
use eframe::egui::{self, Vec2};

impl CreaBimApp {
    /// `calc:expvessel` from the heat source's icon: open the window.
    pub(super) fn exp_vessel_action(&mut self, head: &str, arg: &str) -> bool {
        if head != "calc" || arg != "expvessel" {
            return false;
        }
        if self.exp_vessel.is_none() {
            // reopened: as it was last written (George 2026-11-27)
            self.exp_vessel = Some(self.saved_settings("expvessel").unwrap_or_default());
        }
        true
    }

    /// The window, while it is open.
    pub(super) fn exp_vessel_window(&mut self, ctx: &egui::Context) {
        let Some(mut s) = self.exp_vessel else {
            return;
        };
        let t = crate::i18n::tr;
        let num = crate::i18n::num;
        // worked out again only when the model or the settings changed
        let memo = self.memo.get("exp_vessel", self.doc.model(), s, || {
            let v = expvessel::design(self.doc.model(), &s);
            let found = expvessel::results(self.doc.model(), &v).with_settings(&s);
            let written = creabim_core::results::is_written(self.doc.model(), &found);
            (v, found, written)
        });
        let (v, found, written) = (&memo.0, &memo.1, memo.2);
        let mut write_now = false;
        let mut open = true;
        let area = self.mat.area.unwrap_or_else(|| ctx.content_rect());
        super::shell::window(t("Expansion vessel"))
            .id(egui::Id::new("expvessel"))
            .open(&mut open)
            .default_pos(area.center() - Vec2::new(450.0, 300.0))
            .default_size(crate::app::shell::at_least(Vec2::new(900.0, 640.0)))
            .constrain_to(area)
            .show(ctx, |ui| {
                if super::calcresultsui::write_button(ui, written) {
                    write_now = true;
                }
                egui::ScrollArea::vertical().show(ui, |ui| {
                    let drag = |ui: &mut egui::Ui, label: &str, v: &mut f64, range: std::ops::RangeInclusive<f64>, suffix: &str, hint: &str| {
                        ui.label(t(label));
                        ui.add(
                            egui::DragValue::new(v)
                                .range(range)
                                .speed(0.1)
                                .max_decimals(2)
                                .suffix(suffix),
                        )
                        .on_hover_text(t(hint));
                        ui.end_row();
                    };
                    egui::Grid::new("expvessel.inputs").num_columns(2).show(ui, |ui| {
                        drag(ui, "Highest set temperature of the heat source θmax", &mut s.theta_max, 20.0..=100.0, " °C", "The heat source's highest set flow temperature (STN EN 12828, D.2).");
                        drag(ui, "Lowest permissible temperature θmin", &mut s.theta_min, 4.0..=30.0, " °C", "The system's lowest permissible temperature: usually the filling water's.");
                        drag(ui, "Mean temperature when filling θfil", &mut s.theta_fil, 4.0..=40.0, " °C", "For the filling pressure (D.8).");
                        drag(ui, "Static height hst", &mut s.h_st, 0.0..=60.0, " m", "From the vessel's connection to the system's highest point (D.1 c).");
                        drag(ui, "Safety valve setting psv", &mut s.p_sv, 1.0..=10.0, " bar", "Midea indoor units: 0,3 MPa = 3 bar.");
                        drag(ui, "Closing pressure difference", &mut s.closing, 0.0..=1.0, " bar", "An \"H\" safety valve closes within 0,5 bar of its setting (STN EN 12828, E.4.6): pfin = psv − this.");
                        drag(ui, "Added to the static pressure", &mut s.margin, 0.2..=1.0, " bar", "p0 ≥ pst + pv + at least 0,2 bar (D.1 e).");
                        ui.label(t("Precharge p0"));
                        ui.horizontal(|ui| {
                            let mut own = s.p0.is_some();
                            if ui.checkbox(&mut own, t("set by hand")).changed() {
                                s.p0 = own.then_some(v.p0);
                            }
                            if let Some(p) = &mut s.p0 {
                                ui.add(egui::DragValue::new(p).range(0.0..=6.0).speed(0.05).max_decimals(2).suffix(" bar"));
                            } else {
                                ui.weak(format!("{} bar", num(v.p0, 2)));
                            }
                        });
                        ui.end_row();
                        ui.label(t("Water in the heat source"));
                        ui.horizontal(|ui| {
                            let mut own = s.source_l.is_some();
                            if ui.checkbox(&mut own, t("set by hand")).changed() {
                                s.source_l = own.then_some(0.0);
                            }
                            if let Some(l) = &mut s.source_l {
                                ui.add(egui::DragValue::new(l).range(0.0..=1000.0).speed(0.5).max_decimals(1).suffix(" l"));
                            }
                        });
                        ui.end_row();
                        drag(ui, "Other water", &mut s.other_l, 0.0..=5000.0, " l", "A cylinder's coil, a buffer tank or other circuits the model does not hold.");
                        drag(ui, "Added expansion vessel", &mut s.added_l, 0.0..=1000.0, " l", "A vessel beside the heat source's built-in one: its nominal volume.");
                    });
                    ui.add_space(6.0);
                    ui.strong(t("Water in the system"));
                    use crate::sheet::{self, Col};
                    let cols = [Col::text("Part"), Col::num("Water", "l"), Col::text("Note")];
                    let total = |row: &mut sheet::Row| {
                        row.text(t("Total"));
                        row.text(num(v.v_system, 1));
                        row.empty();
                    };
                    sheet::show(ui, "expvessel.parts", &cols, v.parts.len(), |row, i| {
                        let p = &v.parts[i];
                        row.text(p.name.clone());
                        row.text(num(p.litres, 1));
                        row.cell(|ui| {
                            if p.unknown {
                                ui.colored_label(ui.visuals().warn_fg_color, &p.note);
                            } else {
                                ui.label(&p.note);
                            }
                        });
                    }, Some(&total));
                    ui.add_space(6.0);
                    ui.strong(t("Expansion vessel (STN EN 12828, Annex D)"));
                    let cols = [Col::text("Quantity"), Col::num("Value", ""), Col::text("Formula")];
                    let bar = |x: f64| format!("{} bar", num(x, 2));
                    let l = |x: f64| format!("{} l", num(x, 2));
                    let mut rows: Vec<(String, String, String)> = vec![
                        (t("Expansion coefficient e"), num(v.e, 4), "e = 1 − ρ(θmax)/ρ(θmin)  (D.1)".into()),
                        (t("Expansion volume Vex"), l(v.v_ex), "Vex = Vsystem · e".into()),
                        (t("Static pressure pst"), bar(v.p_st), "ρ · g · hst".into()),
                        (t("Least precharge"), bar(v.p0_min), "pst + pv + 0,2 bar  (D.1 e)".into()),
                        (t("Precharge p0"), bar(v.p0), String::new()),
                        (t("Final pressure pfin"), bar(v.p_fin), "psv − 0,5 bar  (D.1 g, E.4.6)".into()),
                        (t("Water reserve Vwr,min"), l(v.vwr_min), "≤ 15 l: 20 % VN; > 15 l: 0,5 % Vsystem, ≥ 3 l".into()),
                        (t("Least nominal volume VN,min"), l(v.vn_min), "(Vex + Vwr,min) · (pfin + 1)/(pfin − p0)  (D.2)".into()),
                    ];
                    if let Some((b, name)) = &v.built_in {
                        rows.push((format!("{} ({name})", t("Built-in vessel")), l(*b), String::new()));
                    }
                    rows.push((t("Vessels in all VN"), l(v.vn), "ΣVN ≥ VN,min  (D.4, D.5)".into()));
                    if v.p_ini.is_finite() {
                        rows.push((t("Initial pressure pini"), bar(v.p_ini), "(pfin + 1)/(1 + Vex/VN · (pfin + 1)/(p0 + 1)) − 1 ≥ p0 + 0,3 bar  (D.6, D.7)".into()));
                    }
                    if v.p_fil.is_finite() {
                        rows.push((t("Filling pressure pfil"), bar(v.p_fil), "VN · (p0 + 1)/(VN − Vsystem · (1 − ρfil/ρmin) − Vwr) − 1  (D.8)".into()));
                    }
                    sheet::show(ui, "expvessel.calc", &cols, rows.len(), |row, i| {
                        row.text(rows[i].0.clone());
                        row.text(rows[i].1.clone());
                        row.text(rows[i].2.clone());
                    }, None);
                    ui.add_space(6.0);
                    let warn = ui.visuals().warn_fg_color;
                    if v.impossible {
                        ui.colored_label(warn, t("pfin is not above p0: raise the safety valve's setting or lower the static height."));
                    } else if v.ok() {
                        ui.colored_label(egui::Color32::from_rgb(40, 150, 60), format!(
                            "{} {} ≥ {} {}",
                            t("The vessels suffice:"),
                            l(v.vn),
                            l(v.vn_min),
                            t("(STN EN 12828, D.4)")
                        ));
                    } else {
                        if !v.size_ok {
                            ui.colored_label(warn, format!(
                                "{} {} < {}. {} {}",
                                t("The vessels do not suffice:"),
                                l(v.vn),
                                l(v.vn_min),
                                t("Add a vessel of at least"),
                                l(v.more_l()),
                            ));
                        }
                        if !v.ini_ok && v.p_ini.is_finite() {
                            ui.colored_label(warn, t("pini is under p0 + 0,3 bar (D.7): a larger vessel is needed."));
                        }
                        if !v.p0_ok {
                            ui.colored_label(warn, t("The precharge is under pst + pv + 0,2 bar (D.1 e)."));
                        }
                        if !v.top_ok {
                            ui.colored_label(warn, t("At pini the pressure at the system's highest point (pini − pst) is not over 0,5 bar (D.1 f): raise the precharge."));
                        }
                    }
                    if v.parts.iter().any(|p| p.unknown) {
                        ui.colored_label(warn, t("Some water is not known from the makers' data: type it by hand."));
                    }
                    ui.weak(t("Water's density by Kell (1975). Pipe water from the pipes' inside diameters; radiators by KORADO's catalogue; the underfloor loops as last designed."));
                });
            });
        if write_now {
            self.write_results_said(found.clone());
        }
        if !open {
            self.memo.forget("exp_vessel");
        }
        self.exp_vessel = if open { Some(s) } else { None };
    }
}
