//! The water supply calculation of what is drawn: the cold and hot water
//! pipes and the fixtures they reach, sized by PilonHydraulika's method
//! (STN EN 806-3, STN 73 6655), in a window with each pipe's flow and
//! proposed size and a button that takes the proposals into the model.

use super::CreaBimApp;
use creabim_core::{ElementId, ElementKind, Model, Transaction};
use creabim_services::model::{self as net, ModelNetwork, PipeResult};
use creabim_services::servicecalc::{
    self, OutsideBuilding, OutsideFixture, ServiceInputs, ServiceSummary,
};
use creabim_services::waterdemand::{self, Commune, Flat};
use creabim_services::{Settings, SystemKind, WaterResult};
use eframe::egui::{self, Vec2};

/// One system's calculation.
pub struct SystemCalc {
    pub code: &'static str,
    pub result: WaterResult,
    pub net: ModelNetwork,
    pub pipes: Vec<(ElementId, PipeResult)>,
    /// The water service connection, where a meter shaft is drawn on it.
    pub service: Option<ServiceSummary>,
    /// Site pipes behind a meter that end open (a building not drawn).
    pub open_site: Vec<ElementId>,
}

/// The cold and hot water systems drawn, calculated; `outside`: the
/// buildings not drawn at the open ends of site pipes.
pub fn calculate(model: &Model, outside: &[OutsideBuilding]) -> Vec<SystemCalc> {
    let s = creabim_services::waternorm::settings(model);
    // hot water first: the cold water before the heater carries what it
    // draws, at the pressure it needs there
    let hot = net::build(model, "TV", &s).map(|mut n| {
        let result = creabim_services::water(&s, &mut n.net, SystemKind::HotWater, true, None);
        (n, result)
    });
    let cold = net::build(model, "SV", &s).map(|mut n| {
        let open_site = servicecalc::open_site_pipes(model, &n);
        servicecalc::attach(&mut n, &s, outside);
        if let Some((_, r)) = &hot {
            net::link_heaters(&mut n, r.root_flow_ls, r.required_pa);
        }
        let result = creabim_services::water(&s, &mut n.net, SystemKind::ColdWater, true, None);
        let service = servicecalc::summary(model, &mut n);
        let pipes = net::pipe_results(&n);
        SystemCalc {
            code: "SV",
            result,
            net: n,
            pipes,
            service,
            open_site,
        }
    });
    let hot = hot.map(|(n, result)| SystemCalc {
        code: "TV",
        result,
        pipes: net::pipe_results(&n),
        net: n,
        service: None,
        open_site: vec![],
    });
    cold.into_iter().chain(hot).collect()
}

/// What the calculation found, for the model.
fn water_results(
    calcs: &[SystemCalc],
    inputs: &ServiceInputs,
    values: &waterdemand::Values,
) -> creabim_core::results::ResultSet {
    let mut set = creabim_core::results::ResultSet::new(
        "water",
        "Vodovod",
        "STN EN 806-3, STN 73 6655, vyhl. 684/2006",
    );
    for c in calcs {
        creabim_services::calcresults::water(&mut set, c.code, &c.net, &c.result);
    }
    // the water demand of the whole (vyhl. 684/2006), for the building
    let groups = demand_groups(calcs);
    let all: Vec<_> = (0..groups.len())
        .flat_map(|k| group_parts(inputs, k, values))
        .collect();
    let t = waterdemand::total(&all);
    if t.qp > 0.0 {
        use creabim_core::results::{CalcValue as V, Unit};
        set.put_system(
            "",
            vec![
                V::num(
                    "water_qp",
                    "Priemerná denná potreba vody Qp [m³/deň]",
                    t.qp / 1000.0,
                    Unit::M3,
                ),
                V::num(
                    "water_qm",
                    "Maximálna denná potreba vody Qm [m³/deň]",
                    t.qm / 1000.0,
                    Unit::M3,
                ),
                V::num(
                    "water_qh",
                    "Maximálna hodinová potreba vody Qh",
                    t.qh / 1000.0,
                    Unit::M3h,
                ),
                V::num(
                    "water_qh_ls",
                    "Maximálna hodinová potreba vody Qh",
                    t.qh / 3600.0,
                    Unit::Ls,
                ),
                V::num(
                    "water_qr",
                    "Ročná potreba vody Qr [m³/rok]",
                    t.qr_m3,
                    Unit::M3,
                ),
            ],
        );
    }
    let w = waterdemand::sewage(&all);
    if w.qp > 0.0 {
        use creabim_core::results::{CalcValue as V, Unit};
        set.put_system(
            "",
            vec![
                V::num(
                    "sewage_q24",
                    "Množstvo splaškových vôd Q24 [m³/deň]",
                    w.qp / 1000.0,
                    Unit::M3,
                ),
                V::num(
                    "sewage_qd",
                    "Maximálne denné množstvo splaškových vôd Qd [m³/deň]",
                    w.qm / 1000.0,
                    Unit::M3,
                ),
                V::num(
                    "sewage_qh",
                    "Maximálne hodinové množstvo splaškových vôd Qh",
                    w.qh / 3600.0,
                    Unit::Ls,
                ),
                V::num(
                    "sewage_qr",
                    "Ročné množstvo splaškových vôd [m³/rok]",
                    w.qr_m3,
                    Unit::M3,
                ),
            ],
        );
    }
    set
}

/// The groups the water demand is counted in: the meters of the service
/// connection, else the building as one.
fn demand_groups(calcs: &[SystemCalc]) -> Vec<String> {
    let meters: Vec<String> = calcs
        .iter()
        .filter_map(|c| c.service.as_ref())
        .flat_map(|s| s.meters.iter().map(|m| m.name.clone()))
        .collect();
    if meters.is_empty() {
        vec![String::new()]
    } else {
        meters
    }
}

/// The demand parts of group `k`.
fn group_parts(
    inputs: &ServiceInputs,
    k: usize,
    values: &waterdemand::Values,
) -> Vec<waterdemand::Part> {
    let d = inputs.dwellings.get(k).cloned().unwrap_or_default();
    let c = inputs.consumers.get(k).cloned().unwrap_or_default();
    waterdemand::parts(&d, &c, inputs.commune, inputs.housing_estate, values)
}

/// The edits that give every calculated pipe its proposed size.
pub fn apply_sizes(model: &Model, calcs: &[SystemCalc]) -> Option<Transaction> {
    let mut tx = Transaction::new("Apply proposed pipe sizes");
    let mut any = false;
    for (id, r) in calcs.iter().flat_map(|c| &c.pipes) {
        let (Some(size), Some(e)) = (r.proposed, model.get(*id)) else {
            continue;
        };
        let ElementKind::Pipe(p) = &e.kind else {
            continue;
        };
        if (p.nominal_mm - size.nominal_mm).abs() < 1e-6 {
            continue;
        }
        let Some(t) = creabim_services::pipe_types::by_id(&p.pipe_type) else {
            continue;
        };
        let mut after = e.clone();
        if let ElementKind::Pipe(q) = &mut after.kind {
            crate::pipesui::set_size(q, t, size.nominal_mm);
            after.name = format!("{} {}", q.system, crate::pipesui::size_label(q));
        }
        tx = tx.replace(e.clone(), after);
        any = true;
    }
    any.then_some(tx)
}

fn size_text(model: &Model, id: ElementId, nominal: Option<f64>) -> String {
    let Some(ElementKind::Pipe(p)) = model.get(id).map(|e| &e.kind) else {
        return String::new();
    };
    let mut q = p.clone();
    if let (Some(n), Some(t)) = (nominal, creabim_services::pipe_types::by_id(&p.pipe_type)) {
        crate::pipesui::set_size(&mut q, t, n);
    }
    crate::pipesui::size_label(&q)
}

fn kpa(pa: f64) -> String {
    crate::i18n::num(pa / 1000.0, 1) + " kPa"
}

impl CreaBimApp {
    /// `calc:water` from the Plumbing tab: calculate and show the window.
    pub(super) fn calc_action(&mut self, head: &str, arg: &str) -> bool {
        if head != "calc" || arg != "water" {
            return false;
        }
        self.water_inputs = self.saved_settings("water").unwrap_or_default();
        // for checking by eye: the window's inputs as JSON
        if let Ok(j) = std::env::var("CREABIM_SHOT_WATER_INPUTS") {
            if let Ok(i) = serde_json::from_str(&j) {
                self.water_inputs = i;
            }
        }
        let calcs = calculate(self.doc.model(), &self.water_inputs.outside);
        self.status = if calcs.is_empty() {
            crate::i18n::tr("No cold or hot water pipes are drawn to calculate.")
        } else {
            crate::i18n::tr("Water supply calculated")
        };
        self.water_calc = Some(calcs);
        true
    }

    /// The calculation's window, while there is one.
    pub(super) fn water_calc_window(&mut self, ctx: &egui::Context) {
        let Some(calcs) = &self.water_calc else {
            return;
        };
        let t = crate::i18n::tr;
        let model = self.doc.model();
        let mut open = true;
        let mut apply = false;
        let mut again = false;
        let mut write_now = false;
        let mut inputs = self.water_inputs.clone();
        // the norm's settings and whether the results are written, read
        // again only when the model, the inputs or the calculation changed
        // (a new calculation is a new list), not every frame
        let key = (calcs.as_ptr() as usize, calcs.len(), inputs.clone());
        let memo = self.memo.get("water_calc", model, key, || {
            let values = waterdemand::values_of(model);
            let found = water_results(calcs, &inputs, &values).with_settings(&inputs);
            let written = creabim_core::results::is_written(model, &found);
            (
                creabim_services::waternorm::settings(model),
                creabim_services::waternorm::velocity_limits(model),
                written,
                values,
            )
        });
        let (settings, limits, written, values) = (&memo.0, &memo.1, memo.2, &memo.3);
        let mut select = None;
        let area = self.mat.area.unwrap_or_else(|| ctx.content_rect());
        super::shell::window(t("Water supply calculation"))
            .id(egui::Id::new("water.calc"))
            .open(&mut open)
            .default_pos(area.center() - Vec2::new(380.0, 300.0))
            .default_size(crate::app::shell::at_least(Vec2::new(760.0, 600.0)))
            .min_width(640.0)
            .constrain_to(area)
            .show(ctx, |ui| {
                if super::calcresultsui::write_button(ui, written) {
                    write_now = true;
                }
                if calcs.is_empty() {
                    ui.label(t("Draw cold (SV) or hot (TV) water pipes to the fixtures' connectors, then calculate."));
                }
                ui.horizontal(|ui| {
                    if ui.button(t("Calculate again")).clicked() {
                        again = true;
                    }
                    let changes = calcs
                        .iter()
                        .flat_map(|c| &c.pipes)
                        .filter(|(id, r)| {
                            matches!(
                                (r.proposed, model.get(*id).map(|e| &e.kind)),
                                (Some(s), Some(ElementKind::Pipe(p))) if (p.nominal_mm - s.nominal_mm).abs() > 1e-6
                            )
                        })
                        .count();
                    if ui
                        .add_enabled(changes > 0, egui::Button::new(t("Apply proposed sizes")))
                        .on_hover_text(crate::i18n::tr(&format!("{}: {changes}", t("Pipes to change"))))
                        .clicked()
                    {
                        apply = true;
                    }
                });
                ui.add_space(4.0);
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                    for c in calcs {
                        let name = creabim_core::mep::system(c.code)
                            .map_or(c.code.to_string(), |s| format!("{} – {}", s.code, t(s.name)));
                        ui.add_space(6.0);
                        crate::sheet::section(ui, ("water.calc.part", c.code), name, |ui| {
                            ui.add_space(4.0);
                            let r = &c.result;
                            let fixtures = c
                                .net
                                .net
                                .nodes
                                .iter()
                                .filter(|n| n.fixture.is_some())
                                .count();
                            // the figures side by side, each in its own card
                            let short = r.shortfall_pa();
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);
                                let mut cards = vec![
                                    ("Fixtures", fixtures.to_string()),
                                    ("Design flow", crate::i18n::num(r.root_flow_ls, 2) + " l/s"),
                                    ("Pressure needed", kpa(r.required_pa)),
                                    ("Pressure available", kpa(r.available_pa)),
                                ];
                                if let Some(k) = r.reducer_setting_kpa {
                                    cards.push(("Pressure reducer", kpa(k * 1000.0)));
                                }
                                for (label, value) in cards {
                                    egui::Frame::group(ui.style())
                                        .inner_margin(egui::Margin::symmetric(12, 8))
                                        .corner_radius(6.0)
                                        .show(ui, |ui| {
                                            ui.vertical(|ui| {
                                                ui.set_min_width(104.0);
                                                ui.label(egui::RichText::new(t(label)).weak().size(11.0));
                                                ui.label(egui::RichText::new(value).size(16.0).strong());
                                            });
                                        });
                                }
                        });
                        ui.add_space(4.0);
                        // the verdict on a line of its own, in colour
                        let (color, verdict) = if short > 0.0 {
                            (
                                ui.visuals().error_fg_color,
                                format!("✖  {} {}", t("Short by"), kpa(short)),
                            )
                        } else {
                            (
                                egui::Color32::from_rgb(70, 170, 100),
                                format!("✔  {}", t("Enough pressure")),
                            )
                        };
                        ui.label(egui::RichText::new(verdict).color(color).strong());
                        let warn = |ui: &mut egui::Ui, s: String| {
                            ui.colored_label(ui.visuals().warn_fg_color, format!("⚠  {s}"));
                        };
                        if !c.net.open_ends.is_empty() {
                            warn(ui, format!("{}: {}", t("Pipe ends joined to nothing"), c.net.open_ends.len()));
                        }
                        if !c.net.unreached.is_empty() {
                            warn(ui, format!("{}: {}", t("Pipes not joined to the network"), c.net.unreached.len()));
                        }
                        if c.net.loops > 0 {
                            warn(ui, format!("{}: {}", t("Loops left out"), c.net.loops));
                        }
                        for n in &r.notes {
                            match n {
                                creabim_services::water::Note::UnmatchedFixtures(v) => {
                                    warn(ui, format!("{}: {}", t("Fixtures counted as unknown"), v.join(", ")));
                                }
                                creabim_services::water::Note::NormTablesMissing(v) => {
                                    warn(ui, format!("{}: {}", t("STN 73 6655 tables not loaded (Manage › Norm tables), PilonHydraulika values used"), v.join(", ")));
                                }
                                _ => {}
                            }
                        }
                        if let Some(sv) = &c.service {
                            service_section(ui, sv, settings);
                        }
                        if !c.open_site.is_empty() {
                            outside_section(ui, model, settings, &c.open_site, &mut inputs.outside);
                        }
                        ui.add_space(8.0);
                        // the stretches: names left, numbers right, a
                        // size to change in the accent
                        let accent = ui.visuals().selection.stroke.color;
                        use crate::sheet::{self, Col};
                        let cols = [
                            Col::num("#", ""),
                            Col::text("Pipe"),
                            Col::text("Size"),
                            Col::text("Proposed"),
                            Col::num("Flow", "l/s"),
                            Col::num("v", "m/s"),
                            Col::num("R", "Pa/m"),
                        ];
                        sheet::show(ui, ("water.calc.pipes", c.code), &cols, c.pipes.len(), |row, n| {
                            let (id, p) = &c.pipes[n];
                            row.weak((n + 1).to_string());
                            let name = model.get(*id).map_or(String::new(), |e| e.name.clone());
                            let label = if p.on_critical_path {
                                egui::RichText::new(name).strong()
                            } else {
                                egui::RichText::new(name)
                            };
                            row.cell(|ui| {
                                if ui
                                    .link(label)
                                    .on_hover_text(t("Select the pipe in the drawing"))
                                    .clicked()
                                {
                                    select = Some(*id);
                                }
                            });
                            let now = size_text(model, *id, None);
                            let proposed = size_text(model, *id, p.proposed.map(|s| s.nominal_mm));
                            row.text(now.clone());
                            if proposed != now {
                                row.text(egui::RichText::new(proposed).color(accent).strong());
                            } else {
                                row.weak(proposed);
                            }
                            row.text(crate::i18n::num(p.flow_ls, 3));
                            velocity_cell(row, p.velocity_ms, limits);
                            row.text(crate::i18n::num(p.r_pa_per_m, 0));
                        }, None);
                        });
                        ui.add_space(6.0);
                        ui.separator();
                    }
                    ui.add_space(6.0);
                    let groups = demand_groups(calcs);
                    crate::sheet::section(ui, "water.demand", t("Water demand (vyhl. 684/2006)"), |ui| {
                        demand_section(ui, &groups, settings, values, &mut inputs);
                    });
                    ui.add_space(6.0);
                    ui.separator();
                    ui.add_space(6.0);
                    ui.label(
                        egui::RichText::new(t(
                            "Bold: the critical path. The root is the lowest free pipe end, where the supply comes in.",
                        ))
                        .weak(),
                    );
                });
            });
        if let Some(id) = select {
            self.selection.only(id);
        }
        if inputs != self.water_inputs {
            self.water_inputs = inputs;
            again = true;
        }
        if apply {
            if let Some(tx) =
                apply_sizes(self.doc.model(), self.water_calc.as_deref().unwrap_or(&[]))
            {
                if let Err(e) = self.doc.commit(tx) {
                    self.status = e.to_string();
                }
            }
            again = true;
        }
        if again {
            self.water_calc = Some(calculate(self.doc.model(), &self.water_inputs.outside));
        }
        if write_now {
            let values = waterdemand::values_of(self.doc.model());
            let set = water_results(
                self.water_calc.as_deref().unwrap_or(&[]),
                &self.water_inputs,
                &values,
            )
            .with_settings(&self.water_inputs);
            self.write_results_said(set);
        }
        if !open {
            self.memo.forget("water_calc");
            self.water_calc = None;
        }
    }
}

/// The velocity cell: the number, with a "!" in the warning colour when
/// it is over the recommended velocity of STN 73 6655 tab. 4 (in the
/// error colour over the most), the limits told on hover.
fn velocity_cell(
    row: &mut crate::sheet::Row,
    v: f64,
    l: &creabim_services::waternorm::VelocityLimits,
) {
    use crate::i18n::{num, tr as t};
    let Some(over_max) = l.over(v) else {
        row.text(num(v, 2));
        return;
    };
    let mut tip = if over_max {
        t("{v} m/s is over the highest velocity {max} m/s (STN 73 6655, table 4, pipes in other rooms). Choose a bigger size.")
    } else {
        t("{v} m/s is over the recommended velocity {rec} m/s (STN 73 6655, table 4, pipes in other rooms; at most {max} m/s). It may be heard: a bigger size is quieter.")
    }
    .replace("{v}", &num(v, 2))
    .replace("{rec}", &num(l.rec, 1))
    .replace("{max}", &num(l.max, 1));
    if let Some((rec, max)) = l.quiet {
        tip.push('\n');
        tip.push_str(
            &t("In rooms that need a low noise level: recommended {rec} m/s, at most {max} m/s.")
                .replace("{rec}", &num(rec, 1))
                .replace("{max}", &num(max, 1)),
        );
    }
    if !l.norm {
        tip.push('\n');
        tip.push_str(&t(
            "STN 73 6655 tables not loaded (Manage › Norm tables), PilonHydraulika values used",
        ));
    }
    row.cell(|ui| {
        let colour = if over_max {
            ui.visuals().error_fg_color
        } else {
            ui.visuals().warn_fg_color
        };
        // laid right to left in a column of numbers
        ui.spacing_mut().item_spacing.x = 3.0;
        ui.label(egui::RichText::new("!").color(colour).strong())
            .on_hover_text(&tip);
        ui.label(egui::RichText::new(num(v, 2)).color(colour))
            .on_hover_text(&tip);
    });
}

/// The water service connection: what it carries behind its meters and
/// the size it is laid in, with the meters TP BVS allows for it.
fn service_section(ui: &mut egui::Ui, sv: &ServiceSummary, s: &Settings) {
    let t = crate::i18n::tr;
    let num = crate::i18n::num;
    let stn = s.water.method == creabim_services::peak_flow::PeakFlowMethod::Stn736655;
    ui.add_space(8.0);
    ui.label(
        egui::RichText::new(t("Water service connection (TP BVS)"))
            .size(14.0)
            .strong(),
    );
    let size = sv.proposed.map(|p| p.nominal_mm);
    let meters = size.map_or(&[][..], servicecalc::meter_dn);
    let meter_text = if meters.is_empty() {
        t("by the water company (over D 63)")
    } else {
        meters
            .iter()
            .map(|d| format!("DN {d}"))
            .collect::<Vec<_>>()
            .join(" / ")
    };
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);
        let mut cards = vec![("Fixtures", sv.fixtures.to_string())];
        if !stn {
            cards.push(("Σ LU", num(sv.sum_lu, 1)));
        }
        cards.extend([
            (
                "Design flow",
                format!(
                    "{} l/s = {} m³/h",
                    num(sv.flow_ls, 2),
                    num(sv.flow_ls * 3.6, 2)
                ),
            ),
            (
                "Proposed size",
                size.map_or("–".into(), |d| format!("PE D {d:.0}")),
            ),
            ("v", format!("{} m/s", num(sv.velocity_ms, 2))),
            ("Water meter", meter_text),
        ]);
        for (label, value) in cards {
            egui::Frame::group(ui.style())
                .inner_margin(egui::Margin::symmetric(12, 8))
                .corner_radius(6.0)
                .show(ui, |ui| {
                    ui.vertical(|ui| {
                        ui.set_min_width(90.0);
                        ui.label(egui::RichText::new(t(label)).weak().size(11.0));
                        ui.label(egui::RichText::new(value).size(15.0).strong());
                    });
                });
        }
    });
    for m in &sv.meters {
        let lu = if stn {
            String::new()
        } else {
            format!(", Σ LU {}", num(m.sum_lu, 1))
        };
        ui.label(format!(
            "{}: {} {}{lu}, {} {} l/s",
            m.name.replacen("water meter", &t("Water meter"), 1),
            t("fixtures"),
            m.fixtures,
            t("design flow"),
            num(m.flow_ls, 2)
        ));
    }
    ui.label(
        egui::RichText::new(t(if stn {
            "The connection carries all fixtures behind its meters, their design flow found for all of them together (STN 73 6655: qA, φ); one size along it (TP BVS čl. VI.2c); the meter by TP BVS čl. VI.3v: DN meter ≈ DN connection, Qn(Q3) ≈ Qh."
        } else {
            "The connection carries all fixtures behind its meters, their loading units summed (STN EN 806-3); one size along it (TP BVS čl. VI.2c); the meter by TP BVS čl. VI.3v: DN meter ≈ DN connection, Qn(Q3) ≈ Qh."
        }))
        .weak(),
    );
}

/// The water demand (vyhl. 684/2006, Príloha č. 1 A–D, č. 2, č. 3) of
/// each group (a meter of the service connection, or the building) and of
/// them all: Qp, Qm, Qh and the year's Qr, the public main's pressure
/// against § 2 ods. 12 and 14, and the text for the technical report.
fn demand_section(
    ui: &mut egui::Ui,
    groups: &[String],
    s: &Settings,
    v: &waterdemand::Values,
    inputs: &mut ServiceInputs,
) {
    use waterdemand::{Amenity, Animals, Employees, Work, ANIMALS};
    let t = crate::i18n::tr;
    let num = crate::i18n::num;
    inputs.dwellings.resize_with(groups.len(), Default::default);
    inputs.consumers.resize_with(groups.len(), Default::default);
    ui.horizontal(|ui| {
        egui::ComboBox::from_id_salt("water.demand.commune")
            .selected_text(format!(
                "{} (kd {})",
                t(inputs.commune.name()),
                num(v.kd(inputs.commune), 1)
            ))
            .width(300.0)
            .show_ui(ui, |ui| {
                for c in Commune::ALL {
                    ui.selectable_value(
                        &mut inputs.commune,
                        c,
                        format!("{} (kd {})", t(c.name()), num(v.kd(c), 1)),
                    );
                }
            });
        ui.checkbox(
            &mut inputs.housing_estate,
            format!("{} (kh {})", t("housing estate"), num(v.kh_estate, 1)),
        );
    });
    let mut all = vec![];
    for (k, group) in groups.iter().enumerate() {
        ui.add_space(6.0);
        let title = if group.is_empty() {
            t("Building")
        } else {
            group.replacen("water meter", &t("Water meter"), 1)
        };
        ui.label(egui::RichText::new(title).strong());
        let d = &mut inputs.dwellings[k];
        let c = &mut inputs.consumers[k];
        // A: the dwellings
        ui.horizontal_wrapped(|ui| {
            ui.label(t("Dwellings (A)"));
            ui.add(
                egui::DragValue::new(&mut d.persons)
                    .range(0..=9999)
                    .suffix(" os."),
            );
            egui::ComboBox::from_id_salt(("water.demand.flat", k))
                .selected_text(format!(
                    "{} ({})",
                    flat_name(d.flat),
                    num(v.flat(d.flat), 0)
                ))
                .width(210.0)
                .show_ui(ui, |ui| {
                    for f in Flat::ALL {
                        ui.selectable_value(
                            &mut d.flat,
                            f,
                            format!("{} ({})", flat_name(f), num(v.flat(f), 0)),
                        );
                    }
                });
            ui.checkbox(
                &mut d.lower_25,
                format!(
                    "{} −{} %",
                    t("family house / own meter"),
                    num(v.lower_pct, 0)
                ),
            );
            ui.checkbox(
                &mut d.raise_15,
                format!("{} +{} %", t("above standard, pool"), num(v.raise_pct, 0)),
            );
        });
        // B.5 / Príloha č. 3: amenities
        let mut drop = None;
        for (i, a) in c.amenities.iter_mut().enumerate() {
            ui.horizontal_wrapped(|ui| {
                ui.label(t("Amenity (B, Príloha 3)"));
                let chosen = v.amenities.iter().find(|r| r.0 == a.key);
                egui::ComboBox::from_id_salt(("water.demand.p3", k, i))
                    .selected_text(
                        chosen.map_or(t("own value (actual demand, B.5)"), |r| r.3.clone()),
                    )
                    .width(210.0)
                    .show_ui(ui, |ui| {
                        if ui
                            .selectable_label(a.key.is_empty(), t("own value (actual demand, B.5)"))
                            .clicked()
                        {
                            a.key.clear();
                        }
                        for r in &v.amenities {
                            if ui
                                .selectable_label(
                                    a.key == r.0,
                                    format!("{} ({} l/{})", r.3, num(r.2, 2), r.1),
                                )
                                .clicked()
                            {
                                a.key = r.0.clone();
                                a.text = r.3.clone();
                                a.unit = r.1.clone();
                                a.litres = r.2;
                            }
                        }
                    });
                if a.key.is_empty() {
                    ui.add(
                        egui::TextEdit::singleline(&mut a.text)
                            .hint_text(t("what"))
                            .desired_width(110.0),
                    );
                }
                ui.add(
                    egui::DragValue::new(&mut a.units)
                        .range(0.0..=1.0e6)
                        .speed(1.0),
                );
                if a.key.is_empty() {
                    ui.add(egui::TextEdit::singleline(&mut a.unit).desired_width(60.0));
                    ui.add(
                        egui::DragValue::new(&mut a.litres)
                            .range(0.0..=1.0e5)
                            .speed(1.0)
                            .suffix(" l/deň"),
                    );
                } else {
                    ui.label(format!(
                        "× {} l/{}",
                        num(chosen.map_or(a.litres, |r| r.2), 2),
                        a.unit
                    ));
                }
                ui.add(
                    egui::DragValue::new(&mut a.days)
                        .range(1..=366)
                        .suffix(t(" days a year")),
                );
                if ui.small_button("✖").on_hover_text(t("Remove")).clicked() {
                    drop = Some(i);
                }
            });
        }
        if let Some(i) = drop.take() {
            c.amenities.remove(i);
        }
        // D: employees
        for (i, e) in c.employees.iter_mut().enumerate() {
            ui.horizontal_wrapped(|ui| {
                ui.label(t("Employees (D)"));
                ui.add(
                    egui::TextEdit::singleline(&mut e.name)
                        .hint_text(t("works"))
                        .desired_width(90.0),
                );
                ui.add(
                    egui::DragValue::new(&mut e.persons)
                        .range(0..=99999)
                        .suffix(t(" in the shift")),
                );
                ui.add(
                    egui::DragValue::new(&mut e.shifts)
                        .range(1..=4)
                        .suffix(t(" shifts")),
                );
                ui.add(
                    egui::DragValue::new(&mut e.shift_hours)
                        .range(1.0..=24.0)
                        .speed(0.5)
                        .suffix(" h"),
                );
                ui.checkbox(
                    &mut e.canteen,
                    format!("{} ({} l)", t("works canteen"), num(v.canteen, 0)),
                );
                egui::ComboBox::from_id_salt(("water.demand.work", k, i))
                    .selected_text(format!("{} {} l", t("washing"), num(v.wash_of(e.work), 0)))
                    .width(210.0)
                    .show_ui(ui, |ui| {
                        for w in Work::ALL {
                            ui.selectable_value(&mut e.work, w, t(w.name()));
                        }
                    });
                ui.add(
                    egui::DragValue::new(&mut e.days)
                        .range(1..=366)
                        .suffix(t(" days a year")),
                );
                if ui.small_button("✖").on_hover_text(t("Remove")).clicked() {
                    drop = Some(i);
                }
            });
        }
        if let Some(i) = drop.take() {
            c.employees.remove(i);
        }
        // C: animals
        for (i, a) in c.animals.iter_mut().enumerate() {
            ui.horizontal_wrapped(|ui| {
                ui.label(t("Animals (C)"));
                let at = ANIMALS.iter().position(|x| x.key == a.key).unwrap_or(0);
                egui::ComboBox::from_id_salt(("water.demand.animal", k, i))
                    .selected_text(t(ANIMALS[at].name))
                    .width(210.0)
                    .show_ui(ui, |ui| {
                        for (j, x) in ANIMALS.iter().enumerate() {
                            let label = if x.key == "c_ine" {
                                t(x.name)
                            } else {
                                format!(
                                    "{} ({} / {} l)",
                                    t(x.name),
                                    num(v.animals[j].0, 2),
                                    num(v.animals[j].1, 2)
                                )
                            };
                            if ui.selectable_label(a.key == x.key, label).clicked() {
                                a.key = x.key.to_string();
                            }
                        }
                    });
                ui.add(
                    egui::DragValue::new(&mut a.count)
                        .range(0..=999999)
                        .suffix(t(" pcs")),
                );
                if ANIMALS[at].key == "c_ine" {
                    ui.add(
                        egui::DragValue::new(&mut a.own_avg)
                            .range(0.0..=1000.0)
                            .speed(0.5)
                            .prefix("Ø ")
                            .suffix(" l"),
                    );
                    ui.add(
                        egui::DragValue::new(&mut a.own_max)
                            .range(0.0..=1000.0)
                            .speed(0.5)
                            .prefix("max ")
                            .suffix(" l"),
                    );
                }
                if ANIMALS[at].slurry {
                    let mut on = a.slurry_pct > 0.0;
                    if ui
                        .checkbox(&mut on, t("no litter, liquid manure flushed (C.2)"))
                        .changed()
                    {
                        a.slurry_pct = if on { v.slurry_pct.0 } else { 0.0 };
                    }
                    if on {
                        ui.add(
                            egui::DragValue::new(&mut a.slurry_pct)
                                .range(v.slurry_pct.0..=v.slurry_pct.1)
                                .prefix("+")
                                .suffix(" %"),
                        );
                    }
                } else {
                    a.slurry_pct = 0.0;
                }
                if ui.small_button("✖").on_hover_text(t("Remove")).clicked() {
                    drop = Some(i);
                }
            });
        }
        if let Some(i) = drop.take() {
            c.animals.remove(i);
        }
        ui.horizontal(|ui| {
            if ui
                .small_button(format!("+ {}", t("Amenity (B, Príloha 3)")))
                .clicked()
            {
                c.amenities.push(Amenity::default());
            }
            if ui
                .small_button(format!("+ {}", t("Employees (D)")))
                .clicked()
            {
                c.employees.push(Employees::default());
            }
            if ui.small_button(format!("+ {}", t("Animals (C)"))).clicked() {
                c.animals.push(Animals::default());
            }
        });
        let parts = group_parts(inputs, k, v);
        demand_table(ui, ("water.demand.parts", k), &parts);
        all.extend(parts);
    }
    let total = waterdemand::total(&all);
    ui.add_space(4.0);
    let whole = if groups.len() > 1 || !groups[0].is_empty() {
        t("Water service connection")
    } else {
        t("Building")
    };
    ui.label(
        egui::RichText::new(format!(
            "{whole}: Qp = {} m³/{}, Qm = {} m³/{}, Qh = {} m³/h = {} l/s, Qr = {} m³/{}",
            num(total.qp / 1000.0, 3),
            t("day"),
            num(total.qm / 1000.0, 3),
            t("day"),
            num(total.qh / 1000.0, 3),
            num(total.qh / 3600.0, 3),
            num(total.qr_m3, 1),
            t("year"),
        ))
        .strong(),
    );
    let waste = waterdemand::sewage(&all);
    if waste.qp > 0.0 {
        ui.label(
            egui::RichText::new(format!(
                "{}: Q24 = {} m³/{}, Qd = {} m³/{}, Qh = {} m³/h = {} l/s, Qr = {} m³/{}",
                t("Domestic waste water"),
                num(waste.qp / 1000.0, 3),
                t("day"),
                num(waste.qm / 1000.0, 3),
                t("day"),
                num(waste.qh / 1000.0, 3),
                num(waste.qh / 3600.0, 3),
                num(waste.qr_m3, 1),
                t("year"),
            ))
            .strong(),
        );
        ui.label(egui::RichText::new(t("Waste water = the water demand without the animals' water and the watering (Príloha č. 3 III): common practice, vyhl. 684/2006 has no rule for it (§ 3 ods. 17: the inflow to a treatment plant is measured). The sewer pipes are sized by STN EN 12056-2.")).weak());
    }
    if total.wash_ls > 0.0 {
        ui.label(
            t("Washing and showering of the employees (D.3): {p} % of the shift's water in {m} min at its end, q = {q} l/s.")
                .replace("{p}", &num(v.wash_pct, 0))
                .replace("{m}", &num(v.wash_min, 0))
                .replace("{q}", &num(total.wash_ls, 2)),
        );
    }
    if total.qh / 1000.0 > 10.0 {
        ui.colored_label(
            ui.visuals().warn_fg_color,
            format!("⚠  {}", t("Qh over 10 m³/h: the shaft and meter sizes of TP BVS čl. VI.3v do not hold; the water company decides.")),
        );
    }
    // the public main's pressure (§ 2 ods. 12 and 14)
    let w = &s.water;
    let pressure = format!(
        "{} {} – {} kPa. {}",
        t("Pressure in the public main at the connection (settings):"),
        num(w.mains_min_kpa, 0),
        num(w.mains_max_kpa, 0),
        t("Vyhl. 684/2006 § 2: at least 250 kPa (150 kPa in hard terrain or at the edge of the village, ods. 14), at most 600 kPa at the zone's lowest points (700 kPa in hard terrain, ods. 12).")
    );
    if w.mains_min_kpa < 150.0 || w.mains_max_kpa > 700.0 {
        ui.colored_label(ui.visuals().warn_fg_color, format!("⚠  {pressure}"));
    } else {
        ui.label(egui::RichText::new(pressure).weak());
    }
    if v.amenities.is_empty() {
        ui.label(egui::RichText::new(t("Príloha č. 3 (specific demand of amenities) is not loaded (Manage › Norm tables, table water_demand_p3): enter an amenity's demand by its actual figures (Príloha č. 1 B.5).")).weak());
    }
    ui.label(egui::RichText::new(t(
        "Qp = units × specific demand (Príloha č. 1); Qm = Qp × kd, Qh = Qm × kh / 24 (Príloha č. 2) for dwellings and amenities; animals: Qm by the most values, not times kd (C.3), Qh = Qm × kh (Príloha č. 2 bod 5); employees: the same every working day, the most hour = 50 % of the washing water + the rest spread over the shift (D.2). The whole Qh is the groups' sum (on the safe side of Príloha č. 2 bod 4). Qr = Qp × days of use. The meter's Qn(Q3) ≈ Qh (TP BVS čl. VI.4e).",
    )).weak());
    if v.from_tables > 0 {
        ui.label(
            egui::RichText::new(format!(
                "{}: {}",
                t("Values from the norm tables"),
                v.from_tables
            ))
            .weak(),
        );
    }
    if ui
        .button(t("Copy the text for the technical report"))
        .on_hover_text(t(
            "The water demand as a paragraph of the technical report, to paste into Word.",
        ))
        .clicked()
    {
        ui.ctx().copy_text(report_text(groups, inputs, v));
    }
}

/// A flat's equipment without the decree's number its name ends in.
fn flat_name(f: Flat) -> String {
    let n = crate::i18n::tr(f.name());
    match n.rsplit_once(" (") {
        Some((a, _)) => a.to_string(),
        None => n,
    }
}

/// The parts of a group in a small table.
fn demand_table(
    ui: &mut egui::Ui,
    id: impl std::hash::Hash + std::fmt::Debug,
    parts: &[waterdemand::Part],
) {
    let t = crate::i18n::tr;
    let num = crate::i18n::num;
    if parts.is_empty() {
        return;
    }
    let total = waterdemand::total(parts);
    egui::Grid::new(id).striped(true).show(ui, |ui| {
        for h in [
            "",
            "Qp [m³/d]",
            "Qm [m³/d]",
            "Qh [m³/h]",
            "Qh [l/s]",
            "Qr [m³/r]",
        ] {
            ui.label(egui::RichText::new(t(h)).weak());
        }
        ui.end_row();
        let row = |ui: &mut egui::Ui, p: &waterdemand::Part, strong: bool| {
            let name = if p.detail.is_empty() {
                t(p.what)
            } else {
                format!("{} – {}", t(p.what), t(&p.detail))
            };
            let cell = |x: String| {
                if strong {
                    egui::RichText::new(x).strong()
                } else {
                    egui::RichText::new(x)
                }
            };
            ui.label(cell(name));
            ui.label(cell(num(p.qp / 1000.0, 3)));
            ui.label(cell(num(p.qm / 1000.0, 3)));
            ui.label(cell(num(p.qh / 1000.0, 3)));
            ui.label(cell(num(p.qh / 3600.0, 3)));
            ui.label(cell(num(p.qr_m3, 1)));
            ui.end_row();
        };
        for p in parts {
            row(ui, p, false);
        }
        if parts.len() > 1 {
            row(ui, &total, true);
        }
    });
}

/// The water demand as text for the technical report.
fn report_text(groups: &[String], inputs: &ServiceInputs, v: &waterdemand::Values) -> String {
    let t = crate::i18n::tr;
    let num = crate::i18n::num;
    let kd = v.kd(inputs.commune);
    let kh = v.kh(inputs.housing_estate);
    let mut out = format!("{}\n", t("Water demand"));
    out.push_str(&t("The water demand is found by vyhláška MŽP SR č. 684/2006 Z. z., Príloha č. 1 and 2 ({commune}, kd = {kd}, kh = {kh})."
    ).replace("{commune}", &t(inputs.commune.name())).replace("{kd}", &num(kd, 1)).replace("{kh}", &num(kh, 1)));
    out.push('\n');
    let mut all = vec![];
    for (k, g) in groups.iter().enumerate() {
        let parts = group_parts(inputs, k, v);
        if parts.is_empty() {
            continue;
        }
        if !g.is_empty() {
            out.push_str(&format!(
                "\n{}:\n",
                g.replacen("water meter", &t("Water meter"), 1)
            ));
        }
        let d = inputs.dwellings.get(k).cloned().unwrap_or_default();
        if d.persons > 0 {
            out.push_str(&format!(
                "– {}: {} {} × {} l/{}.{} = {} l/{}\n",
                t("Dwellings (A)"),
                d.persons,
                t("persons"),
                num(v.dwelling_litres(&d), 2),
                t("person"),
                t("day"),
                num(d.persons as f64 * v.dwelling_litres(&d), 1),
                t("day"),
            ));
        }
        for p in parts.iter().filter(|p| p.what != "Dwellings (A)") {
            let name = if p.detail.is_empty() {
                t(p.what)
            } else {
                format!("{} – {}", t(p.what), t(&p.detail))
            };
            out.push_str(&format!("– {name}: Qp = {} l/{}\n", num(p.qp, 1), t("day")));
        }
        all.extend(parts);
    }
    let total = waterdemand::total(&all);
    out.push_str(&format!(
        "\n{} Qp = {} m³/{} = {} l/s\n",
        t("Average daily water demand"),
        num(total.qp / 1000.0, 3),
        t("day"),
        num(total.qp / 86_400.0, 3)
    ));
    out.push_str(&format!(
        "{} Qm = {} m³/{} = {} l/s\n",
        t("Most daily water demand"),
        num(total.qm / 1000.0, 3),
        t("day"),
        num(total.qm / 86_400.0, 3)
    ));
    out.push_str(&format!(
        "{} Qh = {} m³/h = {} l/s\n",
        t("Most hourly water demand"),
        num(total.qh / 1000.0, 3),
        num(total.qh / 3600.0, 3)
    ));
    out.push_str(&format!(
        "{} Qr = {} m³/{}\n",
        t("Annual water demand"),
        num(total.qr_m3, 1),
        t("year")
    ));
    let waste = waterdemand::sewage(&all);
    if waste.qp > 0.0 {
        out.push_str(&format!(
            "\n{}: Q24 = {} m³/{}, Qd = {} m³/{}, Qh = {} m³/h = {} l/s, Qr = {} m³/{}\n",
            t("Domestic waste water (equal to the water demand without watering and animals)"),
            num(waste.qp / 1000.0, 3),
            t("day"),
            num(waste.qm / 1000.0, 3),
            t("day"),
            num(waste.qh / 1000.0, 3),
            num(waste.qh / 3600.0, 3),
            num(waste.qr_m3, 1),
            t("year")
        ));
    }
    if total.wash_ls > 0.0 {
        out.push_str(&t("Washing and showering of the employees (D.3): {p} % of the shift's water in {m} min at its end, q = {q} l/s.")
            .replace("{p}", &num(v.wash_pct, 0))
            .replace("{m}", &num(v.wash_min, 0))
            .replace("{q}", &num(total.wash_ls, 2)));
        out.push('\n');
    }
    out
}

/// The site pipes ending open behind a meter: the fixtures of the
/// building each would feed, counted by kind.
fn outside_section(
    ui: &mut egui::Ui,
    model: &Model,
    s: &Settings,
    open: &[ElementId],
    outside: &mut Vec<OutsideBuilding>,
) {
    let t = crate::i18n::tr;
    let num = crate::i18n::num;
    // the fixtures' own value the method takes: qA by STN 73 6655, l/s,
    // or the loading units
    let stn = s.water.method == creabim_services::peak_flow::PeakFlowMethod::Stn736655;
    type Of = fn(&creabim_services::fixtures::FixtureRule) -> f64;
    let (head, each, digits): (&str, Of, usize) = if stn {
        ("qA [l/s]", |r| r.qa_stn, 2)
    } else {
        ("LU", |r| r.lu, 1)
    };
    ui.add_space(8.0);
    ui.label(
        egui::RichText::new(t("Buildings not drawn"))
            .size(14.0)
            .strong(),
    );
    ui.label(
        egui::RichText::new(t(
            "A site pipe behind the meter ends open: enter the fixtures of the building it feeds.",
        ))
        .weak(),
    );
    for (k, &pipe) in open.iter().enumerate() {
        let pname = model
            .get(pipe)
            .map(|e| e.name.clone())
            .filter(|n| !n.is_empty())
            .unwrap_or_else(|| t("site water pipe behind the meter"));
        ui.add_space(4.0);
        let Some(i) = outside.iter().position(|b| b.pipe == Some(pipe)) else {
            ui.horizontal(|ui| {
                ui.label(format!("{} {}", t("Site pipe"), pname));
                if ui.button(t("Add a table of fixtures")).clicked() {
                    outside.push(OutsideBuilding {
                        pipe: Some(pipe),
                        name: format!("{} {}", t("Building"), k + 2),
                        fixtures: vec![],
                    });
                }
            });
            continue;
        };
        let mut remove = false;
        egui::Frame::group(ui.style()).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(format!("{} {}:", t("Site pipe"), pname));
                ui.add(egui::TextEdit::singleline(&mut outside[i].name).desired_width(160.0));
                if ui.button(t("Remove")).clicked() {
                    remove = true;
                }
            });
            let b = &mut outside[i];
            let mut drop = None;
            egui::Grid::new(("water.outside", k))
                .striped(true)
                .show(ui, |ui| {
                    ui.label(egui::RichText::new(t("Fixture")).weak());
                    ui.label(egui::RichText::new(t("Count")).weak());
                    ui.label(egui::RichText::new(head).weak());
                    ui.label(egui::RichText::new(format!("Σ {head}")).weak());
                    ui.end_row();
                    for (j, f) in b.fixtures.iter_mut().enumerate() {
                        egui::ComboBox::from_id_salt(("water.outside.rule", k, j))
                            .selected_text(f.rule.clone())
                            .width(220.0)
                            .show_ui(ui, |ui| {
                                for r in &s.fixtures {
                                    ui.selectable_value(&mut f.rule, r.name.clone(), &r.name);
                                }
                            });
                        ui.add(egui::DragValue::new(&mut f.count).range(0..=999));
                        let lu = s
                            .fixtures
                            .iter()
                            .find(|r| r.name == f.rule)
                            .map_or(0.0, each);
                        ui.label(num(lu, digits));
                        ui.label(num(lu * f.count as f64, digits));
                        if ui.small_button("✖").clicked() {
                            drop = Some(j);
                        }
                        ui.end_row();
                    }
                });
            if let Some(j) = drop {
                b.fixtures.remove(j);
            }
            ui.horizontal(|ui| {
                if ui.button(t("Add a fixture")).clicked() {
                    let rule = s
                        .fixtures
                        .iter()
                        .find(|r| !b.fixtures.iter().any(|f| f.rule == r.name))
                        .or(s.fixtures.first())
                        .map_or(String::new(), |r| r.name.clone());
                    b.fixtures.push(OutsideFixture { rule, count: 1 });
                }
                let total = if stn { b.sum_qa_stn(s) } else { b.sum_lu(s) };
                ui.label(format!("Σ {head} = {}", num(total, digits)));
            });
        });
        if remove {
            outside.remove(i);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_model_with_no_water_pipes_has_nothing_to_calculate() {
        let m = creabim_core::sample::sample_house();
        assert!(calculate(&m, &[]).is_empty());
        assert!(apply_sizes(&m, &[]).is_none());
    }
}
