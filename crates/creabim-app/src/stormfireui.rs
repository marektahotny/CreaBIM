//! The storm water (STN EN 12056-3) and fire main (STN 92 0400)
//! calculations of what is drawn ([`creabim_services::storm`],
//! [`creabim_services::firewater`]): a window with each pipe's flow and
//! proposed size, and a button that takes the proposals into the model.

use super::CreaBimApp;
use creabim_core::{ElementId, ElementKind, Model, Transaction};
use creabim_services::{circulation, firewater, gas, heating, medgas, sanitary, storm};
use eframe::egui::{self, Vec2};

/// The calculation shown.
pub(super) enum NetCalc {
    Storm(Option<storm::StormResult>),
    Fire(Option<firewater::FireResult>),
    Gas(Option<gas::GasResult>, Box<gas::GasSettings>),
    Heat(Option<heating::HeatResult>, heating::HeatSettings),
    Drain(Option<sanitary::DrainResult>, sanitary::DrainSettings),
    Circ(Option<circulation::CircResult>),
    Med(Vec<medgas::MedResult>),
}

impl NetCalc {
    fn storm(model: &Model) -> Self {
        NetCalc::Storm(storm::run(model, "D"))
    }
    fn fire(model: &Model) -> Self {
        NetCalc::Fire(firewater::run(model, "PV"))
    }
    fn med(model: &Model) -> Self {
        NetCalc::Med(medgas::run_all(model))
    }
    fn circ(model: &Model) -> Self {
        NetCalc::Circ(circulation::run(
            model,
            &creabim_services::waternorm::circ_settings(model),
        ))
    }
    fn drain(model: &Model, s: sanitary::DrainSettings) -> Self {
        NetCalc::Drain(
            sanitary::run(model, "K", &creabim_services::Settings::default(), &s),
            s,
        )
    }
    fn heat(model: &Model, s: heating::HeatSettings) -> Self {
        NetCalc::Heat(heating::run(model, &s), s)
    }
    fn gas(model: &Model, s: gas::GasSettings) -> Self {
        NetCalc::Gas(gas::run(model, "ZP", &s), Box::new(s))
    }
    /// What it found, for the model.
    fn results(&self) -> Option<creabim_core::results::ResultSet> {
        use creabim_services::calcresults as cr;
        Some(match self {
            NetCalc::Storm(Some(r)) => cr::storm(r),
            NetCalc::Fire(Some(r)) => cr::fire(r),
            NetCalc::Gas(Some(r), s) => cr::gas(r).with_settings(&s.saved()),
            NetCalc::Heat(Some(r), s) => cr::heating(r).with_settings(s),
            NetCalc::Drain(Some(r), s) => cr::drain(r).with_settings(s),
            NetCalc::Circ(Some(r)) => cr::circulation(r),
            NetCalc::Med(rs) if !rs.is_empty() => cr::med(rs),
            _ => return None,
        })
    }
    /// Each pipe and the size proposed for it.
    fn proposals(&self) -> Vec<(ElementId, f64)> {
        match self {
            NetCalc::Storm(Some(r)) => r.pipes.iter().map(|p| (p.id, p.proposed_mm)).collect(),
            NetCalc::Fire(Some(r)) => r.pipes.iter().map(|p| (p.id, p.proposed_mm)).collect(),
            NetCalc::Gas(Some(r), _) => r.pipes.iter().map(|p| (p.id, p.proposed_mm)).collect(),
            NetCalc::Heat(Some(r), _) => r.pipes.iter().map(|p| (p.id, p.proposed_mm)).collect(),
            NetCalc::Drain(Some(r), _) => r.pipes.iter().map(|p| (p.id, p.proposed_mm)).collect(),
            NetCalc::Circ(Some(r)) => r.pipes.iter().map(|p| (p.id, p.proposed_mm)).collect(),
            NetCalc::Med(rs) => rs
                .iter()
                .flat_map(|r| r.pipes.iter().map(|p| (p.id, p.proposed_mm)))
                .collect(),
            _ => vec![],
        }
    }
}

/// The pipes whose proposed size is not the one they have.
fn changes(model: &Model, sizes: &[(ElementId, f64)]) -> Vec<(ElementId, f64)> {
    sizes
        .iter()
        .copied()
        .filter(|(id, n)| {
            matches!(model.get(*id).map(|e| &e.kind),
                Some(ElementKind::Pipe(p)) if (p.nominal_mm - n).abs() > 1e-6)
        })
        .collect()
}

/// The edits that give every pipe its proposed size.
fn apply(model: &Model, sizes: &[(ElementId, f64)]) -> Option<Transaction> {
    let mut tx = Transaction::new("Apply proposed pipe sizes");
    let mut any = false;
    for (id, n) in changes(model, sizes) {
        let Some(e) = model.get(id) else { continue };
        let ElementKind::Pipe(p) = &e.kind else {
            continue;
        };
        let Some(t) = creabim_services::pipe_types::by_id(&p.pipe_type) else {
            continue;
        };
        let mut after = e.clone();
        if let ElementKind::Pipe(q) = &mut after.kind {
            crate::pipesui::set_size(q, t, n);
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

impl CreaBimApp {
    /// `calc:storm` and `calc:fire` from the Plumbing tab.
    pub(super) fn net_calc_action(&mut self, head: &str, arg: &str) -> bool {
        if head != "calc" {
            return false;
        }
        // the circulation's pump put in at once, its window open
        if arg == "circulation-pump" || arg == "heating-pump" {
            use crate::pumpui::{place_tx, PumpRole};
            let calc = if arg == "heating-pump" {
                NetCalc::heat(
                    self.doc.model(),
                    self.saved_settings("heating").unwrap_or_default(),
                )
            } else {
                NetCalc::circ(self.doc.model())
            };
            let duty = match &calc {
                NetCalc::Circ(Some(r)) => {
                    Some((PumpRole::Circulation, r.pump, r.flow_ls * 3.6, r.pump_m))
                }
                NetCalc::Heat(Some(r), _) => {
                    Some((PumpRole::Heating, r.pump, r.flow_ls * 3.6, r.pump_m))
                }
                _ => None,
            };
            if let Some((role, pump, q, h)) = duty {
                if let Some((tx, id)) = place_tx(self.doc.model(), role, pump, q, h) {
                    if self.doc.commit(tx).is_ok() {
                        self.selection.only(id);
                    }
                }
            }
            self.net_calc = Some(if arg == "heating-pump" {
                NetCalc::heat(
                    self.doc.model(),
                    self.saved_settings("heating").unwrap_or_default(),
                )
            } else {
                NetCalc::circ(self.doc.model())
            });
            return true;
        }
        self.net_calc = Some(match arg {
            "storm" => NetCalc::storm(self.doc.model()),
            "fire" => NetCalc::fire(self.doc.model()),
            "medgas" => NetCalc::med(self.doc.model()),
            "circulation" => NetCalc::circ(self.doc.model()),
            // reopened: as they were last written (George 2026-11-27)
            "drain" => NetCalc::drain(
                self.doc.model(),
                self.saved_settings("drain").unwrap_or_default(),
            ),
            "heating" => NetCalc::heat(
                self.doc.model(),
                self.saved_settings("heating").unwrap_or_default(),
            ),
            "gas" => NetCalc::gas(
                self.doc.model(),
                self.saved_settings("gas")
                    .map(gas::GasSettings::from_saved)
                    .unwrap_or_default(),
            ),
            _ => return false,
        });
        true
    }

    /// The calculation's window, while there is one.
    pub(super) fn net_calc_window(&mut self, ctx: &egui::Context) {
        let Some(calc) = &self.net_calc else {
            return;
        };
        let t = crate::i18n::tr;
        let num = crate::i18n::num;
        let model = self.doc.model();
        let mut open = true;
        let (mut do_apply, mut again) = (false, false);
        let mut write_now = false;
        let written = calc.results().is_none_or(|f| self.is_written(&f));
        let mut select = None;
        let sizes = calc.proposals();
        let n_changes = changes(model, &sizes).len();
        let area = self.mat.area.unwrap_or_else(|| ctx.content_rect());
        let title = match calc {
            NetCalc::Storm(_) => "Storm water drainage calculation",
            NetCalc::Fire(_) => "Fire main calculation",
            NetCalc::Gas(..) => "Gas installation calculation",
            NetCalc::Heat(..) => "Heating pipes calculation",
            NetCalc::Drain(..) => "Foul drainage calculation",
            NetCalc::Circ(_) => "Hot water circulation calculation",
            NetCalc::Med(_) => "Medical gases calculation",
        };
        let mut drain_settings = match calc {
            NetCalc::Drain(_, s) => Some(*s),
            _ => None,
        };
        let mut heat_settings = match calc {
            NetCalc::Heat(_, s) => Some(*s),
            _ => None,
        };
        let mut do_presets = false;
        let mut place_pump: Option<crate::pumpui::PumpRole> = None;
        let mut place_valves = false;
        let presets: Vec<(ElementId, &'static str)> = match calc {
            NetCalc::Heat(Some(r), _) => r.presets.iter().map(|p| (p.valve, p.preset)).collect(),
            _ => vec![],
        };
        let mut gas_settings = match calc {
            NetCalc::Gas(_, s) => Some((**s).clone()),
            _ => None,
        };
        // the rules of STN 73 6760 the drains break, kept till the model
        // or the sizes change (George 2026-12-11)
        let norm_checks = match calc {
            NetCalc::Drain(Some(r), _) => {
                let key: Vec<(ElementId, u64, u64)> = r
                    .pipes
                    .iter()
                    .map(|p| (p.id, p.proposed_inner_mm.to_bits(), p.slope.to_bits()))
                    .collect();
                Some(self.memo.get("drain.norm", model, key, || {
                    let n = creabim_services::drainnorm::DrainNorm::of(model);
                    (
                        creabim_services::drainnorm::checks(model, r, &n),
                        creabim_services::drainnorm::outdoor_condensate(model),
                    )
                }))
            }
            _ => None,
        };
        // the foul drains' junctions to put right, kept till the model
        // changes (never worked out on every frame)
        let drain_checks = match calc {
            NetCalc::Drain(Some(_), _) => Some(self.memo.get("drain.checks", model, (), || {
                creabim_services::fittings::drain_checks(model)
                    .into_iter()
                    .filter(|c| match model.get(c.pipe()).map(|e| &e.kind) {
                        Some(creabim_core::ElementKind::Pipe(p)) => p.system == "K",
                        // a fixture not drained
                        Some(creabim_core::ElementKind::Object(_)) => true,
                        _ => false,
                    })
                    .collect::<Vec<_>>()
            })),
            _ => None,
        };
        let mut place_funnels = false;
        let mut lengthen: Option<(glam::DVec3, glam::DVec3, Option<ElementId>)> = None;
        let mut stray: Option<ElementId> = None;
        let mut gap: Option<(ElementId, bool, glam::DVec3)> = None;
        super::shell::window(t(title))
            .id(egui::Id::new("net.calc"))
            .open(&mut open)
            .default_pos(area.center() - Vec2::new(310.0, 250.0))
            .default_size(crate::app::shell::at_least(Vec2::new(620.0, 500.0)))
            .constrain_to(area)
            .show(ctx, |ui| {
                if super::calcresultsui::write_button(ui, written) {
                    write_now = true;
                }
                ui.horizontal(|ui| {
                    if ui.button(t("Calculate again")).clicked() {
                        again = true;
                    }
                    if ui
                        .add_enabled(n_changes > 0, egui::Button::new(t("Apply proposed sizes")))
                        .on_hover_text(format!("{}: {n_changes}", t("Pipes to change")))
                        .clicked()
                    {
                        do_apply = true;
                    }
                });
                let warn = |ui: &mut egui::Ui, s: String| {
                    ui.colored_label(ui.visuals().warn_fg_color, s);
                };
                let name_of = |id: ElementId| model.get(id).map_or(String::new(), |e| e.name.clone());
                egui::ScrollArea::vertical().show(ui, |ui| match calc {
                    NetCalc::Storm(None) => {
                        ui.label(t("Draw rainwater pipes (D) from the roof drains to where they leave the building, put a roof drain on each stack's top, then calculate."));
                    }
                    NetCalc::Med(rs) => {
                        if rs.is_empty() {
                            ui.label(t("Draw the medical gas pipes (O2, AIR, VAC) from the source to the outlets, end each with an outlet or a supply unit, then calculate."));
                        }
                        for r in rs {
                            med_body(ui, model, r, &mut select);
                            ui.separator();
                        }
                    }
                    NetCalc::Circ(None) => {
                        ui.label(t("Draw the hot water (TV) from the heater and the circulation (C) from the heater's circulation inlet, ending each loop by a hot water pipe, then calculate."));
                    }
                    NetCalc::Circ(Some(r)) => {
                        circ_body(ui, model, r, &mut select, &mut place_pump, &mut place_valves)
                    }
                    NetCalc::Drain(r, _) => {
                        if let Some(ds) = drain_settings.as_mut() {
                            if drain_options(ui, ds) {
                                again = true;
                            }
                        }
                        match r {
                            None => {
                                ui.label(t("Draw the waste pipes (K) from each fixture's waste to where they leave the building, falling towards it, then calculate."));
                            }
                            Some(r) => drain_body(
                                ui,
                                model,
                                r,
                                drain_checks.as_deref().map_or(&[], |v| v.as_slice()),
                                norm_checks.as_deref().map_or(&[], |v| v.0.as_slice()),
                                norm_checks.as_deref().map_or(&[], |v| v.1.as_slice()),
                                &mut select,
                                &mut place_valves,
                                &mut place_funnels,
                                &mut lengthen,
                                &mut stray,
                                &mut gap,
                            ),
                        }
                    }
                    NetCalc::Heat(r, _) => {
                        if let Some(hs) = heat_settings.as_mut() {
                            let ufh = r.as_ref().and_then(|r| r.ufh_water);
                            if heat_options(ui, hs, ufh) {
                                again = true;
                            }
                        }
                        match r {
                            None => {
                                ui.label(t("Draw the heating supply (UKP) and return (UKS) from the boiler to each radiator's connections, then calculate."));
                            }
                            Some(r) => {
                                if ui
                                    .add_enabled(!presets.is_empty(), egui::Button::new(t("Write the presettings to the valves")))
                                    .clicked()
                                {
                                    do_presets = true;
                                }
                                heat_body(ui, model, r, &mut select, &mut place_pump, &mut place_valves)
                            }
                        }
                    }
                    NetCalc::Gas(r, _) => {
                        if let Some(gs) = gas_settings.as_mut() {
                            if gas_options(ui, gs) {
                                again = true;
                            }
                        }
                        match r {
                            None => {
                                ui.label(t("Draw gas pipes (ZP) from the cabinet at the boundary to the appliances, put a gas appliance on each branch's end, then calculate."));
                            }
                            Some(r) => gas_body(ui, model, r, &mut select),
                        }
                    }
                    NetCalc::Fire(None) => {
                        ui.label(t("Draw fire water pipes (PV) from the connection to the hose systems, put a hydrant on each branch's end, then calculate."));
                    }
                    NetCalc::Storm(Some(r)) => {
                        crate::props::row(ui, "Rain intensity", |ui| {
                            ui.label(format!("{} l/(s·m²)", num(storm::INTENSITY, 3)))
                        });
                        crate::props::row(ui, "Area drained", |ui| {
                            ui.label(format!("{} m²", num(r.area_m2, 1)))
                        });
                        crate::props::row(ui, "Roof drains and downpipes", |ui| {
                            ui.label(r.drains.len().to_string())
                        });
                        crate::props::row(ui, "Flow out of the building", |ui| {
                            ui.label(format!("{} l/s", num(r.flow_ls, 2)))
                        });
                        if r.drains.is_empty() {
                            warn(ui, t("No roof drain stands on the pipes: add one to each stack's top (the pipe's properties, Add valve)."));
                        }
                        if r.no_area > 0 {
                            warn(ui, format!("{}: {}", t("Drains with no area and no roof over them, counted with 0 m²"), r.no_area));
                        }
                        if r.unreached > 0 {
                            warn(ui, format!("{}: {}", t("Pipes not joined to the network"), r.unreached));
                        }
                        use crate::sheet::{self, Col};
                        let cols = [
                            Col::text("Drain"),
                            Col::num("Area", "m²"),
                            Col::num("C", "–"),
                            Col::num("Flow", "l/s"),
                        ];
                        let total = |row: &mut sheet::Row| {
                            row.text(t("Total"));
                            row.text(num(r.drains.iter().map(|d| d.area_m2).sum::<f64>(), 1));
                            row.empty();
                            row.text(num(r.drains.iter().map(|d| d.flow_ls).sum::<f64>(), 2));
                        };
                        sheet::show(ui, "storm.drains", &cols, r.drains.len(), |row, i| {
                            let d = &r.drains[i];
                            row.cell(|ui| {
                                if ui.link(&d.name).clicked() {
                                    select = Some(d.id);
                                }
                            });
                            row.text(format!(
                                "{}{}",
                                num(d.area_m2, 1),
                                if d.from_roof { " *" } else { "" }
                            ));
                            row.text(num(d.coef, 1));
                            row.text(num(d.flow_ls, 2));
                        }, Some(&total));
                        ui.add_space(6.0);
                        let cols = [
                            Col::text("Pipe"),
                            Col::text("Size"),
                            Col::text("Proposed"),
                            Col::num("Flow", "l/s"),
                            Col::num("Capacity", "l/s"),
                            Col::num("Fall", "%"),
                            Col::num("h/d", "–"),
                        ];
                        sheet::show(ui, "storm.pipes", &cols, r.pipes.len(), |row, i| {
                            let p = &r.pipes[i];
                            row.cell(|ui| {
                                if ui.link(name_of(p.id)).clicked() {
                                    select = Some(p.id);
                                }
                            });
                            row.text(size_text(model, p.id, None));
                            row.text(size_text(model, p.id, Some(p.proposed_mm)));
                            row.text(num(p.flow_ls, 2));
                            let cap = num(p.capacity_ls, 2);
                            if p.too_small {
                                row.cell(|ui| {
                                    ui.colored_label(ui.visuals().error_fg_color, cap);
                                });
                            } else {
                                row.text(cap);
                            }
                            if p.vertical {
                                row.text(t("stack"));
                                row.text("f = 0,33");
                            } else {
                                let s = num(p.slope * 100.0, 1);
                                if p.too_flat {
                                    row.cell(|ui| {
                                        ui.colored_label(ui.visuals().warn_fg_color, s);
                                    });
                                } else {
                                    row.text(s);
                                }
                                row.text(num(p.fill, 2));
                            }
                        }, None);
                        ui.add_space(6.0);
                        ui.weak(t("* the roof over the drain, shared among the drains on it. A stack by Wyly-Eaton at f = 0.33, a drain at h/d = 0.7 and its fall, 0.5 % at least (yellow: drawn flatter); red: even the largest size is too small."));
                        ui.weak("STN EN 12056-3 · STN 75 6760");
                    }
                    NetCalc::Fire(Some(r)) => {
                        crate::props::row(ui, "Hose systems", |ui| ui.label(r.hydrants.len().to_string()));
                        crate::props::row(ui, "Working at once", |ui| {
                            ui.label(r.hydrants.len().min(firewater::SIMULTANEOUS).to_string())
                        });
                        crate::props::row(ui, "Flow at the inlet", |ui| {
                            ui.label(format!("{} l/s", num(r.flow_ls, 2)))
                        });
                        crate::props::row(ui, "Pressure needed at the inlet", |ui| {
                            ui.label(format!("{} kPa", num(r.required_kpa, 0)))
                        });
                        if r.hydrants.is_empty() {
                            warn(ui, t("No hydrant stands on the pipes: add one to each branch's end (the pipe's properties, Add valve)."));
                        }
                        if r.unreached > 0 {
                            warn(ui, format!("{}: {}", t("Pipes not joined to the network"), r.unreached));
                        }
                        egui::Grid::new("fire.hydrants").striped(true).num_columns(4).show(ui, |ui| {
                            for h in ["Hose system", "Kind", "Flow l/s", "At the inlet kPa"] {
                                ui.strong(t(h));
                            }
                            ui.end_row();
                            for h in &r.hydrants {
                                let name = if h.critical {
                                    egui::RichText::new(&h.name).strong()
                                } else {
                                    egui::RichText::new(&h.name)
                                };
                                if ui.link(name).clicked() {
                                    select = Some(h.id);
                                }
                                ui.label(h.kind);
                                ui.label(num(h.flow_ls, 2));
                                ui.label(num(h.inlet_kpa, 0));
                                ui.end_row();
                            }
                        });
                        ui.add_space(6.0);
                        egui::Grid::new("fire.pipes").striped(true).num_columns(7).show(ui, |ui| {
                            for h in ["Pipe", "Size", "Proposed", "Flow l/s", "v m/s", "R Pa/m", "Loss kPa"] {
                                ui.strong(t(h));
                            }
                            ui.end_row();
                            for p in &r.pipes {
                                let name = name_of(p.id);
                                let name = if p.critical {
                                    egui::RichText::new(name).strong()
                                } else {
                                    egui::RichText::new(name)
                                };
                                if ui.link(name).clicked() {
                                    select = Some(p.id);
                                }
                                ui.label(size_text(model, p.id, None));
                                ui.label(format!(
                                    "{}{}",
                                    size_text(model, p.id, Some(p.proposed_mm)),
                                    if p.by_min_dn { " *" } else { "" }
                                ));
                                ui.label(num(p.flow_ls, 2));
                                let v = num(p.velocity_ms, 2);
                                if p.too_fast {
                                    ui.colored_label(ui.visuals().error_fg_color, v);
                                } else {
                                    ui.label(v);
                                }
                                ui.label(num(p.r_pa_m, 0));
                                ui.label(num(p.loss_pa / 1000.0, 1));
                                ui.end_row();
                            }
                        });
                        ui.add_space(6.0);
                        ui.weak(t("Bold: the critical path. * the least size its hose systems join. At most 2.5 m/s, local losses +30 %, 200 kPa at the nozzle."));
                        ui.weak("STN EN 671-1 · STN EN 671-2 · STN 92 0400");
                    }
                });
            });
        if let Some(id) = select {
            self.selection.only(id);
        }
        let storm = matches!(self.net_calc, Some(NetCalc::Storm(_)));
        let fire = matches!(self.net_calc, Some(NetCalc::Fire(_)));
        let circ = matches!(self.net_calc, Some(NetCalc::Circ(_)));
        let med = matches!(self.net_calc, Some(NetCalc::Med(_)));
        if do_presets {
            if let Some(tx) = write_presets(self.doc.model(), &presets) {
                if let Err(e) = self.doc.commit(tx) {
                    self.status = e.to_string();
                }
            }
            again = true;
        }
        if place_valves {
            if let Some(NetCalc::Heat(Some(r), _)) = &self.net_calc {
                let mut tx = creabim_core::Transaction::new("Balancing valves");
                let mut first = None;
                for p in &r.proposed {
                    let mut v = creabim_core::mep::Valve::new(p.pipe, p.t, "vyvazovaci");
                    v.product = Some(p.product.id.to_string());
                    v.preset = Some(p.preset.to_string());
                    v.flow_back = p.flow_back;
                    let e = creabim_core::Element::new(
                        t("Balancing valve"),
                        creabim_core::ElementKind::Valve(v),
                    );
                    first.get_or_insert(e.id);
                    tx = tx.insert(e);
                }
                if let Some(id) = first {
                    match self.doc.commit(tx) {
                        Ok(_) => self.selection.only(id),
                        Err(e) => self.status = e.to_string(),
                    }
                }
            }
            if let Some(NetCalc::Drain(Some(r), _)) = &self.net_calc {
                // the stacks' free tops: a vent head out over the roof, an
                // air admittance valve under it (George 2026-12-10)
                let mut tx = creabim_core::Transaction::new("Stack vents");
                let mut first = None;
                for u in creabim_services::drainacc::unvented_stacks(self.doc.model(), r) {
                    let mut v = creabim_core::mep::Valve::new(u.pipe, u.t, u.kind);
                    v.product = u.product.map(|p| p.id.to_string());
                    let name = match u.product {
                        Some(p) => format!("{} {}", p.maker, p.article),
                        None => t(creabim_core::mep::valve_kind(u.kind).map_or(u.kind, |k| k.name)),
                    };
                    let e = creabim_core::Element::new(name, creabim_core::ElementKind::Valve(v));
                    first.get_or_insert(e.id);
                    tx = tx.insert(e);
                }
                if let Some(id) = first {
                    match self.doc.commit(tx) {
                        Ok(_) => self.selection.only(id),
                        Err(e) => self.status = e.to_string(),
                    }
                }
            }
            if let Some(NetCalc::Circ(Some(r))) = &self.net_calc {
                let mut tx = creabim_core::Transaction::new("Circulation valves");
                let mut first = None;
                for l in &r.loops {
                    let Some((pipe, at, back)) = l.place else {
                        continue;
                    };
                    let mut v = creabim_core::mep::Valve::new(pipe, at, "vyvazovaci");
                    v.product = Some(l.product.id.to_string());
                    v.flow_back = back;
                    v.flow_m3h = Some(l.flow_ls * 3.6);
                    let e = creabim_core::Element::new(
                        t("Circulation valve"),
                        creabim_core::ElementKind::Valve(v),
                    );
                    first.get_or_insert(e.id);
                    tx = tx.insert(e);
                }
                if let Some(id) = first {
                    match self.doc.commit(tx) {
                        Ok(_) => self.selection.only(id),
                        Err(e) => self.status = e.to_string(),
                    }
                }
            }
            again = true;
        }
        if let Some(id) = stray {
            // a short upright piece left standing free on a junction
            let tx =
                Transaction::new("Delete a left-over piece").remove_cascade(self.doc.model(), id);
            if let Err(e) = self.doc.commit(tx) {
                self.status = e.to_string();
            }
            again = true;
        }
        if let Some((id, start, to)) = gap {
            // a stack's piece moved onto the one under or over it (George
            // 2026-12-11: its vent over the roof left out, 39 mm apart)
            let model = self.doc.model();
            if let Some(before) = model.get(id).cloned() {
                let mut after = before.clone();
                if let creabim_core::ElementKind::Pipe(q) = &mut after.kind {
                    let z = model.level(q.level).map_or(0.0, |l| l.elevation);
                    let end = if start { &mut q.start } else { &mut q.end };
                    let from = *end + glam::DVec3::Z * z;
                    *end = glam::DVec3::new(end.x, end.y, to.z - z);
                    let system = q.system.clone();
                    let mut tx = Transaction::new("Join a stack's pieces").replace(before, after);
                    // the lying pipes joined at the moved end go with it
                    // (George 2026-12-11: his D50 on the upper piece's
                    // foot then comes into the stack with the WC branch)
                    for e in model.iter().filter(|e| e.id != id) {
                        let creabim_core::ElementKind::Pipe(p) = &e.kind else {
                            continue;
                        };
                        if p.system != system {
                            continue;
                        }
                        let lz = model.level(p.level).map_or(0.0, |l| l.elevation);
                        let mut moved = e.clone();
                        let mut any = false;
                        if let creabim_core::ElementKind::Pipe(m) = &mut moved.kind {
                            for pt in [&mut m.start, &mut m.end] {
                                if (*pt + glam::DVec3::Z * lz).distance(from) <= 0.02 {
                                    *pt = glam::DVec3::new(pt.x, pt.y, to.z - lz);
                                    any = true;
                                }
                            }
                        }
                        if any {
                            tx = tx.replace(e.clone(), moved);
                        }
                    }
                    if let Err(e) = self.doc.commit(tx) {
                        self.status = e.to_string();
                    }
                }
            }
            again = true;
        }
        if let Some((from, to, whole)) = lengthen {
            // the downstream fitting moved on by what the piece lacks
            // (George 2026-12-10: "kontroluj najkratsi kus a treba to
            // korigovat"), as dragging its point would
            match lengthen_tx(self.doc.model(), from, to, whole) {
                Some(tx) => {
                    if let Err(e) = self.doc.commit(tx) {
                        self.status = e.to_string();
                    }
                }
                None => self.status = t("no room to move the fitting on: change the drawing"),
            }
            again = true;
        }
        if place_funnels {
            // a drip funnel HL21 on each device's drain hose (George
            // 2026-12-10: "nemal by tam byt HL21?")
            let model = self.doc.model();
            let mut tx = creabim_core::Transaction::new("Drip funnels");
            let mut first = None;
            for c in creabim_services::fittings::drain_checks(model) {
                let creabim_services::fittings::DrainCheck::Funnel { pipe, t: at, .. } = c else {
                    continue;
                };
                let mut v = creabim_core::mep::Valve::new(pipe, at, "kondenzat");
                v.product = Some("HL21".to_string());
                let e = creabim_core::Element::new("HL HL21", creabim_core::ElementKind::Valve(v));
                first.get_or_insert(e.id);
                tx = tx.insert(e);
            }
            if let Some(id) = first {
                match self.doc.commit(tx) {
                    Ok(_) => self.selection.only(id),
                    Err(e) => self.status = e.to_string(),
                }
            }
            again = true;
        }
        if let Some(role) = place_pump {
            let duty = match (&self.net_calc, role) {
                (Some(NetCalc::Circ(Some(r))), crate::pumpui::PumpRole::Circulation) => {
                    Some((r.pump, r.flow_ls * 3.6, r.pump_m))
                }
                (Some(NetCalc::Heat(Some(r), _)), crate::pumpui::PumpRole::Heating) => {
                    Some((r.pump, r.flow_ls * 3.6, r.pump_m))
                }
                _ => None,
            };
            if let Some((pump, q, h)) = duty {
                match crate::pumpui::place_tx(self.doc.model(), role, pump, q, h) {
                    Some((tx, id)) => match self.doc.commit(tx) {
                        Ok(_) => self.selection.only(id),
                        Err(e) => self.status = e.to_string(),
                    },
                    None => self.status = t("No pipe to put the pump on: draw the pipes from the source (the heater) first."),
                }
            }
            again = true;
        }
        if do_apply {
            if let Some(tx) = apply(self.doc.model(), &sizes) {
                if let Err(e) = self.doc.commit(tx) {
                    self.status = e.to_string();
                }
            }
            again = true;
        }
        if again {
            self.net_calc = Some(if storm {
                NetCalc::storm(self.doc.model())
            } else if fire {
                NetCalc::fire(self.doc.model())
            } else if med {
                NetCalc::med(self.doc.model())
            } else if circ {
                NetCalc::circ(self.doc.model())
            } else if let Some(ds) = drain_settings {
                NetCalc::drain(self.doc.model(), ds)
            } else if let Some(hs) = heat_settings {
                NetCalc::heat(self.doc.model(), hs)
            } else {
                NetCalc::gas(self.doc.model(), gas_settings.unwrap_or_default())
            });
        }
        if write_now {
            if let Some(set) = self.net_calc.as_ref().and_then(NetCalc::results) {
                self.write_results_said(set);
            }
        }
        if !open {
            self.net_calc = None;
        }
    }
}

/// The gas calculation's settings: true when one changed.
fn gas_options(ui: &mut egui::Ui, s: &mut gas::GasSettings) -> bool {
    let t = crate::i18n::tr;
    let mut changed = false;
    ui.horizontal_wrapped(|ui| {
        egui::ComboBox::from_id_salt("gas.kind")
            .selected_text(t(s.gas.props().name))
            .show_ui(ui, |ui| {
                for k in gas::GasKind::ALL {
                    changed |= ui.selectable_value(&mut s.gas, k, t(k.props().name)).changed();
                }
            });
        changed |= ui
            .checkbox(&mut s.medium_pressure, t("Medium pressure inside"))
            .on_hover_text(t("Low pressure up to 5 kPa (100 Pa loss, 10 m/s); medium 5–400 kPa (10 % loss, 20 m/s, a regulator before each appliance)"))
            .changed();
        changed |= ui
            .checkbox(&mut s.service_medium, t("Medium pressure service pipe"))
            .on_hover_text(t("The cabinet at the boundary then has a pressure regulator"))
            .changed();
        changed |= ui.checkbox(&mut s.metering, t("Gas meter")).changed();
    });
    ui.horizontal_wrapped(|ui| {
        // the gas's values, its kind's until set
        let p = s.props();
        let row = |ui: &mut egui::Ui, label: &str, v: f64, unit: &str, d: usize| {
            ui.label(t(label));
            let mut x = v;
            let r = ui.add(
                egui::DragValue::new(&mut x)
                    .speed(0.01)
                    .range(0.01..=100.0)
                    .custom_formatter(move |x, _| format!("{x:.d$}").replace('.', ","))
                    .custom_parser(|t| t.trim().replace(',', ".").parse().ok())
                    .suffix(format!(" {unit}")),
            );
            (r.changed() && (x - v).abs() > 1e-12).then_some(x)
        };
        if let Some(x) = row(ui, "Density ρ", p.rho_n, "kg/m³", 3) {
            s.rho_n = Some(x);
            changed = true;
        }
        if let Some(x) = row(ui, "Dynamic viscosity μ", p.mu * 1e6, "µPa·s", 2) {
            s.mu_upas = Some(x);
            changed = true;
        }
        if let Some(x) = row(ui, "Net calorific value", p.hi_kwh, "kWh/m³", 2) {
            s.hi_kwh = Some(x);
            changed = true;
        }
        if (s.rho_n.is_some() || s.mu_upas.is_some() || s.hi_kwh.is_some())
            && ui.button(t("The gas's own values")).clicked()
        {
            s.rho_n = None;
            s.mu_upas = None;
            s.hi_kwh = None;
            changed = true;
        }
    });
    ui.horizontal_wrapped(|ui| {
        ui.label(t("Cooking with heating, k_komb:"));
        egui::ComboBox::from_id_salt("gas.kcomb")
            .selected_text(if s.shared {
                t("0,5 shared distribution")
            } else {
                t("1,0 inside one flat")
            })
            .show_ui(ui, |ui| {
                changed |= ui
                    .selectable_value(&mut s.shared, false, t("1,0 inside one flat"))
                    .changed();
                changed |= ui
                    .selectable_value(&mut s.shared, true, t("0,5 shared distribution"))
                    .changed();
            });
        ui.weak(t(
            "k1 = 0,9·n^-0,6 cooking · k3 = 0,95·n^-0,32 boilers · water heaters, local heaters and industrial appliances whole",
        ));
    });
    ui.horizontal_wrapped(|ui| {
        ui.label(t("Fittings ξ:"));
        egui::ComboBox::from_id_salt("gas.elbow")
            .selected_text(if s.elbow_sharp {
                t("elbow 90° sharp 1,4")
            } else {
                t("elbow 90° pressed 0,8")
            })
            .show_ui(ui, |ui| {
                changed |= ui
                    .selectable_value(&mut s.elbow_sharp, false, t("elbow 90° pressed 0,8"))
                    .changed();
                changed |= ui
                    .selectable_value(&mut s.elbow_sharp, true, t("elbow 90° sharp 1,4"))
                    .changed();
            });
        egui::ComboBox::from_id_salt("gas.reducer")
            .selected_text(if s.reducer_sudden {
                t("reducer sudden 0,8")
            } else {
                t("reducer gradual 0,3")
            })
            .show_ui(ui, |ui| {
                changed |= ui
                    .selectable_value(&mut s.reducer_sudden, false, t("reducer gradual 0,3"))
                    .changed();
                changed |= ui
                    .selectable_value(&mut s.reducer_sudden, true, t("reducer sudden 0,8"))
                    .changed();
            });
        ui.weak(t(
            "elbow 45° 0,4 · tee through 0,8 · tee branch 1,8; HERZ GASPRESS takes the maker's",
        ));
    });
    changed
}

fn gas_body(ui: &mut egui::Ui, model: &Model, r: &gas::GasResult, select: &mut Option<ElementId>) {
    let t = crate::i18n::tr;
    let num = crate::i18n::num;
    let warn = |ui: &mut egui::Ui, s: String| {
        ui.colored_label(ui.visuals().warn_fg_color, s);
    };
    let row = |ui: &mut egui::Ui, k: &str, v: String| {
        // a long result wraps, never cut (George 2026-12-11)
        crate::props::row(ui, k, |ui| ui.add(egui::Label::new(v).wrap()));
    };
    row(ui, "Appliances", r.appliances.len().to_string());
    row(
        ui,
        "Installed flow",
        format!(
            "{} m³/h ({} kW)",
            num(r.installed_m3h, 2),
            num(r.installed_kw, 1)
        ),
    );
    row(ui, "Design flow Vr", format!("{} m³/h", num(r.vr_m3h, 2)));
    row(
        ui,
        "Loss on the critical branch",
        format!(
            "{} Pa ({} {} Pa)",
            num(r.loss_pa, 1),
            t("limit"),
            num(r.allowed_pa, 0)
        ),
    );
    row(
        ui,
        "Friction and local losses",
        format!(
            "{} {} Pa, {} {} Pa",
            t("horizontal"),
            num(r.horizontal_pa, 1),
            t("risers"),
            num(r.vertical_pa, 1)
        ),
    );
    row(
        ui,
        "Lift of the gas",
        format!("{} Pa (Δh = {} m)", num(r.lift_pa, 1), num(r.rise_m, 2)),
    );
    row(
        ui,
        "Pressure before the critical appliance",
        format!(
            "{} kPa ({} {} kPa)",
            num(r.pressure_kpa, 2),
            t("start"),
            num(r.start_kpa, 1)
        ),
    );
    row(ui, "Gas density", format!("{} kg/m³", num(r.rho, 3)));
    row(
        ui,
        "Highest velocity",
        format!("{} m/s", num(r.vmax_found, 1)),
    );
    if let Some((g, q)) = r.meter {
        row(ui, "Gas meter", format!("{g} (Qmax {} m³/h)", num(q, 0)));
    }
    if r.loss_pa > r.allowed_pa + 1e-6 {
        warn(ui, t("The loss is over the allowed: the largest sizes of the critical branch are not enough, choose a larger series."));
    }
    if r.enlarged > 0 {
        ui.label(format!(
            "{}: {}",
            t("The critical branch was enlarged, steps"),
            r.enlarged
        ));
    }
    if r.over_house_set {
        warn(ui, t("The flow is over 25 m³/h: a house regulator set is not enough, design a regulating station."));
    }
    if r.appliances.is_empty() {
        warn(ui, t("No appliance stands on the pipes: add a gas appliance to each branch's end (the pipe's properties, Add valve)."));
    }
    if r.appliances.iter().any(|a| !a.matched) {
        warn(ui, t("Some appliances were not known by their name and were taken as a 25 kW boiler: give their heat input in their properties."));
    }
    if r.unreached > 0 {
        warn(
            ui,
            format!("{}: {}", t("Pipes not joined to the network"), r.unreached),
        );
    }
    let name_of = |id: ElementId| model.get(id).map_or(String::new(), |e| e.name.clone());
    egui::Grid::new("gas.apps")
        .striped(true)
        .num_columns(6)
        .show(ui, |ui| {
            for h in [
                "Appliance",
                "Kind",
                "Category",
                "kW",
                "m³/h",
                "Pressure kPa",
            ] {
                ui.strong(t(h));
            }
            ui.end_row();
            for a in &r.appliances {
                let name = if a.critical {
                    egui::RichText::new(&a.name).strong()
                } else {
                    egui::RichText::new(&a.name)
                };
                if ui.link(name).clicked() {
                    *select = Some(a.id);
                }
                if a.matched {
                    ui.label(t(a.kind));
                } else {
                    ui.colored_label(ui.visuals().warn_fg_color, t(a.kind));
                }
                ui.label(format!("K{}", a.cat));
                ui.label(num(a.kw, 1));
                ui.label(num(a.flow_m3h, 2));
                ui.label(num(a.pressure_kpa, 2));
                ui.end_row();
            }
        });
    ui.add_space(6.0);
    egui::Grid::new("gas.pipes")
        .striped(true)
        .num_columns(7)
        .show(ui, |ui| {
            for h in [
                "Pipe", "Size", "Proposed", "Vr m³/h", "v m/s", "R Pa/m", "Loss Pa",
            ] {
                ui.strong(t(h));
            }
            ui.end_row();
            for p in &r.pipes {
                let name = name_of(p.id);
                let name = if p.critical {
                    egui::RichText::new(name).strong()
                } else {
                    egui::RichText::new(name)
                };
                if ui.link(name).clicked() {
                    *select = Some(p.id);
                }
                ui.label(&p.size);
                ui.label(&p.proposed);
                ui.label(num(p.vr_m3h, 2));
                let v = num(p.velocity_ms, 2);
                if p.too_fast {
                    ui.colored_label(ui.visuals().error_fg_color, v);
                } else {
                    ui.label(v);
                }
                ui.label(num(p.r_pa_m, 1));
                ui.label(num(p.loss_pa, 1));
                ui.end_row();
            }
        });
    ui.add_space(6.0);
    ui.weak(t("Bold: the critical branch. Vr = Σ Ki·Vi (K1 = n^-0.5 cooking, K2 = n^-0.15 local and storage heaters, K3 = n^-0.1 boilers, K4 = 1 industrial); local losses +50 %; a lift of light gas in risers makes up for their losses."));
    ui.weak(t("Cabinet at the boundary: main shut-off (HUP), a pressure regulator with a filter for a medium pressure service pipe, the gas meter, an outlet valve; ventilated, 1 m protective zone."));
    ui.weak("STN EN 1775 · TPP 704 01 · TPP 704 03 · STN EN 1359");
}

/// The edits that write each valve's presetting.
fn write_presets(model: &Model, presets: &[(ElementId, &'static str)]) -> Option<Transaction> {
    let mut tx = Transaction::new("Preset valves");
    let mut any = false;
    for &(id, p) in presets {
        let Some(e) = model.get(id) else { continue };
        let ElementKind::Valve(v) = &e.kind else {
            continue;
        };
        if v.preset.as_deref() == Some(p) {
            continue;
        }
        let mut after = e.clone();
        if let ElementKind::Valve(w) = &mut after.kind {
            w.preset = Some(p.to_string());
        }
        tx = tx.replace(e.clone(), after);
        any = true;
    }
    any.then_some(tx)
}

/// The heating calculation's temperatures: true when one changed.
fn heat_options(ui: &mut egui::Ui, s: &mut heating::HeatSettings, ufh: Option<(f64, f64)>) -> bool {
    let t = crate::i18n::tr;
    let mut changed = false;
    ui.horizontal_wrapped(|ui| {
        // only underfloor heating manifolds on the system: their water,
        // from the underfloor heating's design (George 2026-11-30)
        if let Some((a, b)) = ufh {
            let n = |v: f64| format!("{v:.0}");
            ui.label(t("Supply"));
            ui.add_enabled(false, egui::Button::new(format!("{} °C", n(a))));
            ui.label(t("Return"));
            ui.add_enabled(false, egui::Button::new(format!("{} °C", n(b))));
            ui.weak(t("(from the underfloor heating design)"));
        } else {
            ui.label(t("Supply"));
            changed |= ui
                .add(
                    egui::DragValue::new(&mut s.supply_c)
                        .range(25.0..=95.0)
                        .suffix(" °C"),
                )
                .changed();
            ui.label(t("Return"));
            changed |= ui
                .add(
                    egui::DragValue::new(&mut s.return_c)
                        .range(20.0..=90.0)
                        .suffix(" °C"),
                )
                .changed();
        }
        ui.label(t("Radiator and valve"));
        changed |= ui
            .add(
                egui::DragValue::new(&mut s.terminal_kpa)
                    .range(0.0..=50.0)
                    .suffix(" kPa"),
            )
            .changed();
    });
    changed
}

fn heat_body(
    ui: &mut egui::Ui,
    model: &Model,
    r: &heating::HeatResult,
    select: &mut Option<ElementId>,
    place: &mut Option<crate::pumpui::PumpRole>,
    place_valves: &mut bool,
) {
    let t = crate::i18n::tr;
    let num = crate::i18n::num;
    let warn = |ui: &mut egui::Ui, s: String| {
        ui.colored_label(ui.visuals().warn_fg_color, s);
    };
    let row = |ui: &mut egui::Ui, k: &str, v: String| {
        // a long result wraps, never cut (George 2026-12-11)
        crate::props::row(ui, k, |ui| ui.add(egui::Label::new(v).wrap()));
    };
    row(
        ui,
        "Radiators / output",
        format!("{} / {} kW", r.radiators.len(), num(r.power_w / 1000.0, 2)),
    );
    row(
        ui,
        "Total flow",
        format!(
            "{} l/s = {} m³/h",
            num(r.flow_ls, 3),
            num(r.flow_ls * 3.6, 2)
        ),
    );
    row(
        ui,
        "Critical circuit",
        format!("{} kPa", num(r.critical_pa / 1000.0, 1)),
    );
    row(
        ui,
        "Circulation pump",
        format!(
            "Q = {} m³/h, H = {} kPa ≈ {} m",
            num(r.flow_ls * 3.6, 2),
            num(r.pump_kpa, 1),
            num(r.pump_m, 2)
        ),
    );
    // the heat source's own pump on its maker's curve (George
    // 2026-11-30: HBT by the curve of the hydrobox HB-A100)
    if let Some(p) = &r.source_pump {
        let tr = crate::i18n::tr;
        let v = match p.esp_kpa {
            Some(esp) => format!(
                "ESP {} kPa {} {} kPa – {} ({} {}, {})",
                num(esp, 1),
                if esp >= p.need_kpa { "≥" } else { "<" },
                num(p.need_kpa, 1),
                tr(if esp >= p.need_kpa {
                    "sufficient"
                } else {
                    "insufficient: an extra pump or a hydraulic separator is needed"
                }),
                tr("curve"),
                p.curve,
                p.unit
            ),
            None => format!(
                "{} ({} {}): {}",
                p.unit,
                tr("curve"),
                p.curve,
                tr("the flow is outside the maker's curve")
            ),
        };
        row(ui, "Pump of the heat source", v);
    }
    // a pump of its own where the source has none or too weak a one
    // (George 2026-12-04)
    let enough = r
        .source_pump
        .as_ref()
        .is_some_and(|p| p.esp_kpa.is_some_and(|e| e >= p.need_kpa));
    if enough {
        ui.label(t("The heat source's own pump is enough: no pump of its own is needed (it may still be put in)."));
    } else if r.source_pump.is_some() {
        warn(ui, t("The heat source's own pump is too weak: put in a pump behind a hydraulic separator, as its maker connects it."));
    }
    crate::pumpui::panel(
        ui,
        model,
        crate::pumpui::PumpRole::Heating,
        r.pump,
        creabim_services::circpump::of(creabim_services::circpump::Duty::Heating, None).collect(),
        r.flow_ls * 3.6,
        r.pump_m,
        select,
        place,
    );
    // the underfloor heating's manifolds: from its design (George
    // 2026-11-30)
    for m in &r.manifolds {
        let name = model.get(m.id).map_or(String::new(), |e| e.name.clone());
        ui.label(format!(
            "{} {}: {} {} kW, {} l/s, {} {} / {} °C, {} {} kPa",
            t("Underfloor heating manifold"),
            name,
            t("output"),
            num(m.power_w / 1000.0, 2),
            num(m.flow_ls, 3),
            t("water"),
            num(m.supply_c, 0),
            num(m.return_c, 0),
            t("index circuit"),
            num(m.dp_kpa, 1)
        ));
    }
    if !r.manifolds.is_empty() {
        ui.weak(t("Taken from the underfloor heating's design; with only manifolds on the system the pipes are sized at its water."));
    }
    if r.no_power > 0 {
        warn(
            ui,
            format!(
                "{}: {}",
                t("Radiators of no known output, counted with no flow"),
                r.no_power
            ),
        );
    }
    if r.no_return {
        warn(
            ui,
            t("No return (UKS) is drawn: the circuits hold the supply only."),
        );
    }
    if r.radiators.iter().any(|x| !x.returned) && !r.no_return {
        warn(ui, t("Some radiators are not on the return."));
    }
    if r.unreached > 0 {
        warn(
            ui,
            format!("{}: {}", t("Pipes not joined to the network"), r.unreached),
        );
    }
    egui::Grid::new("heat.rads")
        .striped(true)
        .num_columns(6)
        .show(ui, |ui| {
            for h in [
                "Radiator",
                "W",
                "l/h",
                "Supply kPa",
                "Return kPa",
                "Throttle kPa",
            ] {
                ui.strong(t(h));
            }
            ui.end_row();
            for x in &r.radiators {
                let name = if x.critical {
                    egui::RichText::new(&x.name).strong()
                } else {
                    egui::RichText::new(&x.name)
                };
                if ui.link(name).clicked() {
                    *select = Some(x.id);
                }
                ui.label(num(x.power_w, 0));
                ui.label(num(x.flow_ls * 3600.0, 0));
                ui.label(num(x.supply_pa / 1000.0, 2));
                ui.label(num(x.return_pa / 1000.0, 2));
                ui.label(num(x.throttle_pa / 1000.0, 2));
                ui.end_row();
            }
        });
    if !r.proposed.is_empty() {
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            warn(
                ui,
                format!(
                    "{}: {}",
                    t("Branches with a manifold left unbalanced, balancing valves to put in"),
                    r.proposed.len()
                ),
            );
            if ui.button(t("Put in the balancing valves")).clicked() {
                *place_valves = true;
            }
        });
        egui::Grid::new("heat.proposed")
            .striped(true)
            .num_columns(6)
            .show(ui, |ui| {
                for h in [
                    "Valve",
                    "DN",
                    "Q m³/h",
                    "Δp target kPa",
                    "Presetting",
                    "Δp kPa",
                ] {
                    ui.strong(t(h));
                }
                ui.end_row();
                for p in &r.proposed {
                    if ui.link(p.product.name).on_hover_text(p.code).clicked() {
                        *select = Some(p.pipe);
                    }
                    ui.label(p.dn.to_string());
                    ui.label(num(p.flow_m3h, 3));
                    ui.label(num(p.target_kpa, 1));
                    ui.label(format!("{} (kv {})", p.preset, num(p.kv, 3)));
                    ui.label(num(p.dp_kpa, 1));
                    ui.end_row();
                }
            });
    }
    if !r.presets.is_empty() {
        ui.add_space(6.0);
        ui.strong(t("Valve presettings (HERZ)"));
        egui::Grid::new("heat.presets").striped(true).num_columns(7).show(ui, |ui| {
            for h in ["Valve", "DN", "Q m³/h", "Δp target kPa", "kv needed", "Presetting", "Δp kPa"] {
                ui.strong(t(h));
            }
            ui.end_row();
            for p in &r.presets {
                if ui.link(p.product).on_hover_text(p.code).clicked() {
                    *select = Some(p.valve);
                }
                ui.label(p.dn.to_string());
                ui.label(num(p.flow_m3h, 3));
                ui.label(num(p.target_kpa, 1));
                ui.label(num(p.kv_req, 3));
                let pre = format!("{} (kv {})", p.preset, num(p.kv, 3));
                match p.note {
                    heating::PresetNote::Under => {
                        ui.colored_label(ui.visuals().warn_fg_color, pre)
                            .on_hover_text(t("Even the smallest presetting throttles too little: a smaller valve or a differential pressure regulator"));
                    }
                    heating::PresetNote::Open => {
                        ui.label(pre).on_hover_text(t("Wide open: its circuit is the critical one"));
                    }
                    heating::PresetNote::None => {
                        ui.label(pre);
                    }
                }
                ui.label(num(p.dp_kpa, 1));
                ui.end_row();
            }
        });
    }
    ui.add_space(6.0);
    let name_of = |id: ElementId| model.get(id).map_or(String::new(), |e| e.name.clone());
    egui::Grid::new("heat.pipes")
        .striped(true)
        .num_columns(7)
        .show(ui, |ui| {
            for h in [
                "Pipe", "Size", "Proposed", "Flow l/s", "v m/s", "R Pa/m", "Loss Pa",
            ] {
                ui.strong(t(h));
            }
            ui.end_row();
            for p in &r.pipes {
                let name = format!("{} {}", p.code, name_of(p.id));
                let name = if p.critical {
                    egui::RichText::new(name).strong()
                } else {
                    egui::RichText::new(name)
                };
                if ui.link(name).clicked() {
                    *select = Some(p.id);
                }
                ui.label(&p.size);
                ui.label(&p.proposed);
                ui.label(num(p.flow_ls, 3));
                let v = num(p.velocity_ms, 2);
                if p.too_fast {
                    ui.colored_label(ui.visuals().error_fg_color, v);
                } else {
                    ui.label(v);
                }
                ui.label(num(p.r_pa_m, 0));
                ui.label(num(p.loss_pa, 0));
                ui.end_row();
            }
        });
    ui.add_space(6.0);
    ui.weak(t("Bold: the critical circuit. At most 0.8 m/s on the mains, 0.5 m/s to one radiator, 150 Pa/m; fittings +30 %; a radiator with its valve 10 kPa, the source 15 kPa, the pump +10 %. Presetting as HERZ's programs: kv = Q / √(Δp / 100), the largest kv no more than it, upstream valves first."));
    ui.weak("STN EN 12828 · STN EN 442 · HERZ STRÖMAX MS, TS-98-V");
}

/// The drainage calculation's frequency factor: true when it changed.
fn drain_options(ui: &mut egui::Ui, s: &mut sanitary::DrainSettings) -> bool {
    let t = crate::i18n::tr;
    let mut changed = false;
    ui.horizontal_wrapped(|ui| {
        // STN EN 12056-2 table 3, worded as Techcon has it (George
        // 2026-12-04)
        const K: [(f64, &str); 4] = [
            (
                0.5,
                "K = 0.5 irregular use, e.g. in flats, guest houses, offices",
            ),
            (
                0.7,
                "K = 0.7 regular use, e.g. in hospitals, schools, restaurants, offices",
            ),
            (
                1.0,
                "K = 1.0 frequent use, e.g. in public toilets or showers",
            ),
            (1.2, "K = 1.2 special use, e.g. in laboratories"),
        ];
        ui.label(t("Frequency factor K"));
        let now = K
            .iter()
            .find(|k| (k.0 - s.k).abs() < 1e-9)
            .map_or(format!("K = {}", s.k), |k| t(k.1));
        egui::ComboBox::from_id_salt("drain.k")
            .selected_text(now)
            .show_ui(ui, |ui| {
                for (k, name) in K {
                    changed |= ui.selectable_value(&mut s.k, k, t(name)).changed();
                }
            });
    });
    ui.horizontal(|ui| {
        ui.label(t("Branches into the stacks"));
        let now = s.fitting();
        egui::ComboBox::from_id_salt("drain.fitting")
            .selected_text(t(now.name()))
            .show_ui(ui, |ui| {
                for f in sanitary::StackFitting::ALL {
                    if ui.selectable_label(now == f, t(f.name())).clicked() && now != f {
                        s.fitting = f;
                        s.swept = f.swept();
                        changed = true;
                    }
                }
            });
    });
    ui.horizontal_wrapped(|ui| {
        let drag = |ui: &mut egui::Ui, v: &mut f64, max: f64| {
            ui.add(
                egui::DragValue::new(v)
                    .range(0.0..=max)
                    .speed(0.5)
                    .max_decimals(1)
                    .suffix(" mm"),
            )
            .changed()
        };
        ui.label(t("Trap water seal"));
        changed |= drag(ui, &mut s.trap_mm, 150.0);
        ui.label(t("evaporated while unused"));
        changed |= drag(ui, &mut s.evaporated_mm, 50.0);
        ui.weak(t("(0.5 mm a day; two weeks 7 mm)"));
    });
    ui.horizontal_wrapped(|ui| {
        ui.label(t("Stack filling f for the air demand"));
        changed |= ui
            .add(
                egui::DragValue::new(&mut s.stack_fill)
                    .range(0.1..=0.5)
                    .speed(0.005)
                    .max_decimals(3),
            )
            .changed();
        ui.weak(t("(Wyly-Eaton: 1/4 to 1/3, IAPMO/ASPE 2-2024)"));
    });
    changed
}

/// Moves a drain node at `from` to `to`: a pipe's end there (or the pipe
/// `whole` by `to` − `from`), the other pipes joined there following it
/// (lying drains keep their fall).
fn lengthen_tx(
    model: &Model,
    from: glam::DVec3,
    to: glam::DVec3,
    whole: Option<ElementId>,
) -> Option<Transaction> {
    use creabim_core::ElementKind;
    let near = |p: glam::DVec3| p.distance(from) < 1e-3;
    let (before, mut moved) = model.iter().find_map(|e| {
        let ElementKind::Pipe(p) = &e.kind else {
            return None;
        };
        let z = glam::DVec3::Z * model.level(p.level).map_or(0.0, |l| l.elevation);
        let mut after = e.clone();
        let ElementKind::Pipe(q) = &mut after.kind else {
            return None;
        };
        if let Some(w) = whole {
            if e.id != w {
                return None;
            }
            q.start += to - from;
            q.end += to - from;
        } else if near(p.start + z) {
            q.start = to - z;
        } else if near(p.end + z) {
            q.end = to - z;
        } else {
            return None;
        }
        Some((e.clone(), after))
    })?;
    let mut list = [moved.clone()];
    let follow = creabim_core::joins::follow(model, &mut list);
    moved = list[0].clone();
    let mut tx = Transaction::new("Lengthen a short piece").replace(before, moved);
    for (b, a) in follow {
        tx = tx.replace(b, a);
    }
    Some(tx)
}

#[allow(clippy::too_many_arguments)]
fn drain_body(
    ui: &mut egui::Ui,
    model: &Model,
    r: &sanitary::DrainResult,
    checks: &[creabim_services::fittings::DrainCheck],
    norm_checks: &[creabim_services::drainnorm::NormCheck],
    outdoor: &[creabim_services::drainnorm::OutdoorCondensate],
    select: &mut Option<ElementId>,
    place: &mut bool,
    funnels: &mut bool,
    lengthen: &mut Option<(glam::DVec3, glam::DVec3, Option<ElementId>)>,
    stray: &mut Option<ElementId>,
    gap: &mut Option<(ElementId, bool, glam::DVec3)>,
) {
    let t = crate::i18n::tr;
    let num = crate::i18n::num;
    let warn = |ui: &mut egui::Ui, s: String| {
        ui.colored_label(ui.visuals().warn_fg_color, s);
    };
    let row = |ui: &mut egui::Ui, k: &str, v: String| {
        // a long result wraps, never cut (George 2026-12-11)
        crate::props::row(ui, k, |ui| ui.add(egui::Label::new(v).wrap()));
    };
    row(
        ui,
        "ΣDU / fixtures",
        format!("{} l/s / {}", num(r.sum_du, 1), r.fixtures),
    );
    // Qww by the formula (STN EN 12056-2 čl. 6.3.1), and the flow the
    // pipes are sized for: no less than the largest DU (čl. 6.3.4 b)
    row(
        ui,
        "Waste flow at the outlet Qww",
        format!(
            "{} l/s (= {} · √{})",
            num(r.qww_ls, 2),
            num(r.k_used, 1),
            num(r.sum_du, 1)
        ),
    );
    row(
        ui,
        "Design flow Q (STN EN 12056-2 čl. 6.3.4)",
        if r.max_du > r.qww_ls + 1e-9 {
            format!(
                "{} l/s ({} {} l/s)",
                num(r.flow_ls, 2),
                t("the largest DU of a fixture,"),
                num(r.max_du, 1)
            )
        } else {
            format!("{} l/s (= Qww)", num(r.flow_ls, 2))
        },
    );
    if r.outlet_dn > 0.0 {
        // the pipe as drawn, where it leaves into, and what the
        // calculation would size it to (George 2026-12-13: "ktoré je tam
        // myslené výstupné potrubie?")
        let into = r
            .outlet_into
            .and_then(|id| model.get(id))
            .map(|e| format!(", {} {}", t("drains into"), e.name))
            .unwrap_or_default();
        let drawn = r.outlet_drawn_dn > 0.0;
        crate::props::row_wrapped(ui, "Outlet pipe (last piece, into the outlet)", |ui| {
            ui.vertical(|ui| {
                let dn = if drawn {
                    r.outlet_drawn_dn
                } else {
                    r.outlet_dn
                };
                if ui.link(format!("DN {}{into}", num(dn, 0))).clicked() {
                    *select = r.outlet_pipe;
                }
                if drawn {
                    let cap = r.outlet_capacity.map_or(String::new(), |c| {
                        format!(
                            "; Qmax {} l/s ({})",
                            num(c, 1),
                            t("STN 73 6760 tab. 13, filled 70 %")
                        )
                    });
                    ui.add(
                        egui::Label::new(format!(
                            "{} {} %: {} {} %, v = {} m/s{cap}",
                            t("slope"),
                            num(r.outlet_slope * 100.0, 1),
                            t("filled"),
                            num(r.outlet_drawn_fill * 100.0, 0),
                            num(r.outlet_drawn_velocity, 2)
                        ))
                        .wrap(),
                    );
                }
                if !drawn || (r.outlet_dn - r.outlet_drawn_dn).abs() > 1e-6 {
                    ui.add(
                        egui::Label::new(format!(
                            "{} DN {}: {} {} %, v = {} m/s",
                            t("Enough by the calculation:"),
                            num(r.outlet_dn, 0),
                            t("filled"),
                            num(r.outlet_fill * 100.0, 0),
                            num(r.outlet_velocity, 2)
                        ))
                        .wrap(),
                    );
                }
            });
        });
    }
    row(ui, "Stacks", r.stacks.to_string());
    if r.fixtures == 0 {
        warn(
            ui,
            t("No fixture drains into the pipes: end a pipe at each fixture's waste connection."),
        );
    }
    if !r.unmatched.is_empty() {
        warn(
            ui,
            format!(
                "{}: {}",
                t("Fixtures not known by their name"),
                r.unmatched.join(", ")
            ),
        );
    }
    let n = r.pipes.iter().filter(|p| p.no_slope).count();
    if n > 0 {
        warn(
            ui,
            format!("{}: {n}", t("Horizontal pipes with no fall, taken at 2 %")),
        );
    }
    let n = r.pipes.iter().filter(|p| p.too_flat).count();
    if n > 0 {
        let what = if r.norm {
            t("Horizontal pipes flatter than STN 73 6760 allows (collectors čl. 6.5.2.2; connecting pipes tab. 6: under the recommended fall only at the least velocity; condensate čl. 9.4)")
        } else {
            t("Horizontal pipes flatter than the least fall (1 %, connecting 2 %)")
        };
        warn(ui, format!("{what}: {n}"));
    }
    let n = r.pipes.iter().filter(|p| p.uphill).count();
    if n > 0 {
        ui.colored_label(
            ui.visuals().error_fg_color,
            format!(
                "{}: {n}",
                t("Lying pipes climbing the way the water goes (red fall in the table)")
            ),
        );
    }
    if r.pipes.iter().any(|p| p.over) {
        warn(ui, t("Some pipes are too small even at the largest size of their type: a larger series, a steeper fall or another stack."));
    }
    if r.unreached > 0 {
        warn(
            ui,
            format!("{}: {}", t("Pipes not joined to the network"), r.unreached),
        );
    }
    let mut said: Vec<&str> = vec![];
    for p in &r.pipes {
        if let Some(w) = p.fitting_warn {
            if !said.contains(&w) {
                said.push(w);
                warn(ui, t(w));
            }
        }
    }
    let name_of = |id: ElementId| model.get(id).map_or(String::new(), |e| e.name.clone());
    egui::Grid::new("drain.pipes")
        .striped(true)
        .num_columns(8)
        .show(ui, |ui| {
            for h in [
                "Pipe", "Size", "Proposed", "ΣDU", "Q l/s", "Fall %", "h/d", "v m/s",
            ] {
                ui.strong(t(h));
            }
            ui.end_row();
            for p in &r.pipes {
                if ui.link(name_of(p.id)).clicked() {
                    *select = Some(p.id);
                }
                ui.label(&p.size);
                let proposed = if p.offset_wider {
                    format!("{} *", p.proposed)
                } else {
                    p.proposed.clone()
                };
                let shown = if p.over {
                    ui.colored_label(ui.visuals().error_fg_color, proposed)
                } else {
                    ui.label(proposed)
                };
                if p.offset_wider {
                    shown.on_hover_text(t("Under a bend of the stack more than 45° from the upright: one DN wider, from just above its highest bend (STN 73 6760, Peráčková 2018)."));
                }
                if p.condensate {
                    // a condensate has no DU: checked by STN 73 6760
                    // čl. 9.4 (George 2026-12-11: "su tam nejako nuly")
                    ui.label("–");
                    ui.label(t("condensate")).on_hover_text(t("A condensate (HL21 drip funnel) has no DU in STN EN 12056-2: its pipe is checked for its least DN and fall by STN 73 6760 čl. 9.4."));
                } else {
                    ui.label(num(p.sum_du, 1));
                    ui.label(num(p.flow_ls, 2));
                }
                if p.vent {
                    ui.label(t("main vent"));
                    ui.label("–");
                } else if p.drop {
                    ui.label(t("drop")).on_hover_text(t("An upright piece of a fixture's connecting pipe, its fall H (STN 73 6760 tab. 6): no stack, the connecting pipe's DN."));
                    ui.label("–");
                } else if p.stack {
                    ui.label(t("stack"));
                    ui.label(format!("≤ {}", num(p.capacity_ls, 1)));
                } else {
                    let s = num(p.slope * 100.0, 1);
                    if p.uphill {
                        ui.colored_label(ui.visuals().error_fg_color, format!("−{s}"))
                            .on_hover_text(t("It climbs the way the water goes: its upstream end is lower."));
                    } else if p.too_flat || p.no_slope {
                        ui.colored_label(ui.visuals().warn_fg_color, s);
                    } else {
                        ui.label(s);
                    }
                    if p.condensate {
                        ui.label("–");
                    } else {
                        ui.label(num(p.fill, 2));
                    }
                }
                let v = num(p.velocity_ms, 2);
                if p.condensate {
                    ui.label("–");
                } else if p.fast {
                    ui.colored_label(ui.visuals().error_fg_color, v)
                        .on_hover_text(t("Faster than STN 73 6760 čl. 6.5.1.3 allows a collector."));
                } else if p.slow {
                    ui.colored_label(ui.visuals().warn_fg_color, v);
                } else {
                    ui.label(v);
                }
                ui.end_row();
            }
        });
    if r.pipes.iter().any(|p| p.vent) {
        ui.weak(t("Main vent: the stack over its highest branch up to the open air, in the stack's DN (STN EN 12056-2 table 11: one DN for the stack and its main vent; after Ondroušek, VVI 4/2002); its length counts in the stack's height for Δpop."));
    }
    // the Wavin stacks' installation noise
    let loud = once_a_stack(r.pipes.iter().filter(|p| p.noise_db.is_some()), |p| {
        p.flow_ls
    });
    if !loud.is_empty() {
        ui.add_space(6.0);
        ui.strong(t("Installation noise of the Wavin stacks"));
        egui::Grid::new("drain.noise")
            .striped(true)
            .num_columns(4)
            .show(ui, |ui| {
                for h in ["Stack", "Q l/s", "Clip dB(A)", "Double clip dB(A)"] {
                    ui.strong(t(h));
                }
                ui.end_row();
                for p in loud {
                    let (a, b) = p.noise_db.unwrap_or_default();
                    if ui.link(name_of(p.id)).clicked() {
                        *select = Some(p.id);
                    }
                    ui.label(num(p.flow_ls, 2));
                    for v in [a, b] {
                        let text = num(v, 0);
                        if v > sanitary::NOISE_LIMIT_DB {
                            ui.colored_label(ui.visuals().warn_fg_color, text);
                        } else {
                            ui.label(text);
                        }
                    }
                    ui.end_row();
                }
            });
        ui.weak(t(
            "Wavin's measurements at 2 and 4 l/s, against 30 dB(A) (DIN 4109).",
        ));
    }
    // the negative pressure in the stacks (Dobromyslov)
    let stacks = once_a_stack(r.pipes.iter().filter(|p| p.negative_pa.is_some()), |p| {
        p.negative_pa.map_or(0.0, |sp| sp.against_traps())
    });
    if !stacks.is_empty() {
        ui.add_space(6.0);
        ui.strong(t("Negative pressure in the stacks"));
        egui::Grid::new("drain.negative")
            .striped(true)
            .num_columns(6)
            .show(ui, |ui| {
                for h in [
                    "Stack",
                    "Q l/s",
                    "Height m",
                    "Δpmax Pa",
                    "Δpop / 250 Pa",
                    "against the traps / Δpadm Pa",
                ] {
                    ui.strong(t(h));
                }
                ui.end_row();
                for p in stacks {
                    let sp = p.negative_pa.unwrap_or_default();
                    let h = sp.height;
                    if ui.link(name_of(p.id)).clicked() {
                        *select = Some(p.id);
                    }
                    ui.label(num(p.flow_ls, 2));
                    ui.label(num(h, 1));
                    ui.label(num(sp.negative, 0));
                    let air = format!("{} / {}", num(sp.air, 0), num(sanitary::AIR_LOSS_MAX, 0));
                    if sp.air > sanitary::AIR_LOSS_MAX {
                        ui.colored_label(ui.visuals().error_fg_color, air);
                    } else {
                        ui.label(air);
                    }
                    let dp = sp.against_traps();
                    let text = format!("{} / {}", num(dp, 0), num(r.trap_pa, 0));
                    if dp > r.trap_pa {
                        let color = if h >= sanitary::STACK_ASSESS_M {
                            ui.visuals().error_fg_color
                        } else {
                            ui.visuals().warn_fg_color
                        };
                        ui.colored_label(color, text);
                    } else {
                        ui.label(text);
                    }
                    ui.end_row();
                }
            });
        ui.weak(t("Δpmax after Dobromyslov; Δpop of the air drawn in after Wyly-Eaton, Qa = 1.5·Q·(1 − f)/f, over the stack's height with its vent, at most 250 Pa (STN EN 12056-1); Δpadm = 1.1·ρ·g·(h − h0) of the trap (Sokol, Peráčková 2023). Held against the traps: Δpmax, above 100 m Δpmax + Δpop. A stack with a direct vent must keep to it from 70 m (red), lower ones with a large flow should (yellow)."));
    }
    // the air admittance valves: where they sit, what their stack needs
    let aav = creabim_services::drainacc::admittance_checks(model, r);
    if !aav.is_empty() {
        ui.add_space(6.0);
        ui.strong(t("Air admittance valves"));
        egui::Grid::new("drain.aav")
            .striped(true)
            .num_columns(6)
            .show(ui, |ui| {
                for h in [
                    "Valve",
                    "Product",
                    "Air flow l/s",
                    "Qtot / Qa needed l/s",
                    "Placement",
                    "Storeys",
                ] {
                    ui.strong(t(h));
                }
                ui.end_row();
                for c in &aav {
                    let name = model
                        .get(c.valve)
                        .map(|e| e.name.clone())
                        .filter(|n| !n.is_empty())
                        .unwrap_or_else(|| t("Air admittance valve"));
                    if ui.link(name).clicked() {
                        *select = Some(c.valve);
                    }
                    match c.product {
                        Some(p) => {
                            ui.label(format!("{} {}", p.maker, p.article))
                                .on_hover_text(format!("{}\n{}", p.standard, p.source));
                            ui.label(num(p.flow_ls, 2));
                        }
                        None => {
                            ui.label("–");
                            ui.label("–");
                        }
                    }
                    let need = format!("{} / {}", num(c.stack_ls, 2), num(c.needed_ls, 1));
                    if c.product.is_some() && !c.enough() {
                        ui.colored_label(ui.visuals().error_fg_color, need);
                    } else {
                        ui.label(need);
                    }
                    if c.on_top {
                        ui.label(t("upright on the stack's top"));
                    } else {
                        ui.colored_label(
                            ui.visuals().error_fg_color,
                            t("not upright on the stack's top"),
                        );
                    }
                    let n = c.storeys.to_string();
                    match c.more_needed() {
                        0 => ui.label(n),
                        1 => ui.colored_label(
                            ui.visuals().warn_fg_color,
                            format!("{n}: {}", t("a valve on every branch pipe too")),
                        ),
                        _ => ui.colored_label(
                            ui.visuals().warn_fg_color,
                            format!(
                                "{n}: {}",
                                t("a valve on every branch pipe and a positive air pressure attenuator too")
                            ),
                        ),
                    };
                    ui.end_row();
                }
            });
        if creabim_services::drainacc::admittance_stacks(&aav) > 1 {
            ui.colored_label(
                ui.visuals().error_fg_color,
                t("Only one stack of a building may end in an air admittance valve, and only where it cannot be taken out over the roof (Peráčková 2018, STN 73 6760)."),
            );
        }
        ui.weak(t("Upright and kept from frost, its air inlets never covered, reachable for upkeep and checks (in a WC's pre-wall behind a removable grille); type B never below the flood level of the fixtures it serves (Ing. M. Hartl, Geberit, as HL gives it). On the stack's top: up to 4 storeys there, 4 to 12 also on every branch pipe, over 12 also a positive air pressure attenuator (Sokol, Peráčková 2023). Air flow: on a stack more than 8 × Qtot, on a branch pipe 1 × Qtot in system I (STN EN 12056-2 table 10, after Ondroušek, VVI 4/2002)."));
    }
    // a stack must have a vent or an air admittance valve (George
    // 2026-12-10: a stack from the ground ending in the ground floor)
    let unvented = creabim_services::drainacc::unvented_stacks(model, r);
    for u in &unvented {
        ui.horizontal_wrapped(|ui| {
            ui.colored_label(
                ui.visuals().error_fg_color,
                t(if u.through_roof {
                    "A stack out over the roof without a vent head on its top (STN 73 6760):"
                } else {
                    "A stack ending under the roof without an air admittance valve on its top (STN 73 6760):"
                }),
            );
            let name = model.get(u.pipe).map_or(String::new(), |e| e.name.clone());
            let name = if name.is_empty() { t("Pipe") } else { name };
            if ui.link(name).clicked() {
                *select = Some(u.pipe);
            }
            match (u.through_roof, u.product) {
                (false, Some(p)) => {
                    ui.label(format!(
                        "{} {} {}, {} l/s > 8 × Qtot = {} l/s",
                        t("proposed:"),
                        p.maker,
                        p.article,
                        num(p.flow_ls, 1),
                        num(u.needed_ls, 1)
                    ))
                    .on_hover_text(format!("{}\n{}", p.standard, p.source));
                }
                (false, None) => {
                    ui.colored_label(
                        ui.visuals().error_fg_color,
                        format!(
                            "{} {} l/s",
                            t("no valve of the range lets in more than"),
                            num(u.needed_ls, 1)
                        ),
                    );
                }
                (true, Some(p)) => {
                    ui.label(format!("{} {} {}", t("proposed:"), p.maker, p.article));
                }
                (true, None) => {}
            }
        });
    }
    if !unvented.is_empty()
        && ui
        .button(t("Put them on the stacks' tops"))
        .on_hover_text(t("A stack's top is never plugged: the stack must take in air. Out over the roof a vent head; ending under the roof an air admittance valve, upright, reachable behind a grille in the WC's pre-wall, over the flood level of the fixtures it serves; only one such stack in a building."))
        .clicked()
    {
        *place = true;
    }
    // the junctions and connections (George 2026-12-10: "treba
    // popozerat vsetky mozne odbocky a napojenia a korektne realne
    // doplnat tvarovky")
    use creabim_services::fittings::DrainCheck;
    for c in checks {
        if matches!(c, DrainCheck::Unconnected { .. }) {
            continue;
        }
        ui.horizontal_wrapped(|ui| {
            let what = match c {
                DrainCheck::Funnel { outlet, .. } => format!(
                    "{} Ø{}: {}",
                    t("A device's drain hose straight on the pipe"),
                    num(*outlet, 0),
                    t("it must run out free into a drip funnel with a trap, proposed HL21 (DN32)")
                ),
                DrainCheck::Narrow { outlet, pipe_d, .. } => format!(
                    "{} D{} {} D{}",
                    t("A fixture's outlet"),
                    num(*outlet, 0),
                    t("into a narrower pipe"),
                    num(*pipe_d, 0)
                ),
                DrainCheck::NoPiece { label, .. } => format!(
                    "{}: {label}",
                    t("No maker's piece for this junction, put the branches at different heights")
                ),
                DrainCheck::Short { len, need, .. } => format!(
                    "{} {} mm, {} {} mm",
                    t("A piece of pipe between fittings too short:"),
                    num(len * 1000.0, 0),
                    t("their laying lengths need"),
                    num(need * 1000.0, 0)
                ),
                DrainCheck::Stray { len, .. } => format!(
                    "{} {} mm {}",
                    t("A short upright piece of pipe"),
                    num(len * 1000.0, 0),
                    t("stands free on a junction, left over from moving heights: drawn as a stack, and the junction taken for a four-way branch")
                ),
                DrainCheck::Gap { from, to, .. } => format!(
                    "{} {} mm {}",
                    t("The stack's pieces are not joined:"),
                    num(from.distance(*to) * 1000.0, 0),
                    t("apart, the calculation takes them as one stack; join them in the drawing")
                ),
                // in one line below
                DrainCheck::Unconnected { .. } => return,
            };
            if matches!(c, DrainCheck::Gap { .. }) {
                ui.colored_label(ui.visuals().warn_fg_color, what);
            } else {
                ui.colored_label(ui.visuals().error_fg_color, what);
            }
            let name = model
                .get(c.pipe())
                .map_or(String::new(), |e| e.name.clone());
            let name = if !name.is_empty() {
                name
            } else {
                t("Pipe")
            };
            if ui.link(name).clicked() {
                *select = Some(c.pipe());
            }
            if let DrainCheck::Short { from, to, whole, .. } = c {
                if from.distance(*to) > 1e-4 {
                    if ui
                        .button(t("Lengthen"))
                        .on_hover_text(t("Moves the lower (downstream) fitting on along the pipe by what is missing, a stack's lower branch down; the pipes joined there follow and lying ones keep their fall."))
                        .clicked()
                    {
                        *lengthen = Some((*from, *to, *whole));
                    }
                } else {
                    ui.label(t("no room to move the fitting on: change the drawing"));
                }
            }
            if let DrainCheck::Stray { pipe, .. } = c {
                if ui.button(t("Delete it")).clicked() {
                    *stray = Some(*pipe);
                }
            }
            if let DrainCheck::Gap { pipe, start, to, .. } = c {
                if ui
                    .button(t("Join"))
                    .on_hover_text(t("Moves the piece's free end onto the end of the piece under or over it, so the stack is one."))
                    .clicked()
                {
                    *gap = Some((*pipe, *start, *to));
                }
            }
        });
    }
    // the rules of STN 73 6760 (George 2026-12-11: "oprav a dopln
    // kontroly a zasady z normy")
    norm_lines(ui, model, r, norm_checks, select);
    // the heat pumps' outdoor units: their condensate in frost (George
    // 2026-12-11: "dopln to, aby sa nato myslelo")
    for u in outdoor {
        ui.horizontal_wrapped(|ui| {
            let what = match (u.piped, u.midea) {
                (true, true) => t("Condensate of the outdoor unit led away by a pipe: heat its pipe with a heating cable outside and down to frost-free depth (Midea installation manual, 6.3: a heating belt where the water cannot drain away in frost)."),
                (false, true) => t("Condensate of the outdoor unit drips free: a gravel bed and a drainage channel round its foundation (Midea installation manual, 5.1); a heating belt where the water cannot drain away in frost (6.3)."),
                (true, false) => t("Condensate of the outdoor unit led away by a pipe: keep it from freezing outside as its maker's manual asks (a heating cable)."),
                (false, false) => t("Condensate of the outdoor unit drips free: a gravel bed and a drainage channel round its foundation, as its maker's manual asks."),
            };
            ui.colored_label(ui.visuals().warn_fg_color, what);
            let name = model.get(u.unit).map_or(String::new(), |e| e.name.clone());
            if ui.link(t(&name)).clicked() {
                *select = Some(u.unit);
            }
        });
    }
    // the fixtures no pipe takes the waste of, in one line
    let open: Vec<ElementId> = checks
        .iter()
        .filter(|c| matches!(c, DrainCheck::Unconnected { .. }))
        .map(|c| c.pipe())
        .collect();
    if !open.is_empty() {
        ui.horizontal_wrapped(|ui| {
            ui.colored_label(
                ui.visuals().error_fg_color,
                t("Not connected to the drain (no pipe ends at the waste of its trap, the calculation leaves it out):"),
            )
            .on_hover_text(t("A dishwasher by the sink (within 1.5 m) drains by its hose into the appliance connector of the sink's trap HL 100 and is counted with the sink."));
            for id in open {
                let name = model.get(id).map_or(String::new(), |e| e.name.clone());
                // a fixture's name is the catalogue's, in English
                let name = if name.is_empty() { t("Fixture") } else { t(&name).to_string() };
                if ui.link(name).clicked() {
                    *select = Some(id);
                }
            }
        });
    }
    if checks.iter().any(|c| matches!(c, DrainCheck::Funnel { .. }))
        && ui
            .button(t("Put drip funnels HL21 on them"))
            .on_hover_text(t("HL21: a drip funnel DN32 with a trap for condensate of air conditioners and heat pumps and for heaters' safety valves, the outlet free over it. The pipe goes on from its DN32 (into an AS+ D50 by the connection piece and its 1¼\" seal)."))
            .clicked()
    {
        *funnels = true;
    }
    ui.add_space(6.0);
    ui.weak(t("Qww = K·√ΣDU; every pipe takes at least the largest fixture's DU (STN EN 12056-2 čl. 6.3.4). Horizontal pipes half full (h/d 0.5, kb 1 mm), connecting pipes the fixture's DN, stacks by their capacity (square or swept entries by the branch fitting chosen), DN 100 downstream of a WC. Yellow: under the least fall, or slower than 0.7 m/s."));
    if r.pipes.iter().any(|p| p.offset_wider) {
        ui.weak(t("* A stack bent more than 45° from the upright (at most 88.5°): from just above its highest bend down one DN wider than its flow asks, its lying part at 2 % at least; above a bend with more than 30 m of stack its bypass also at 2 % (STN 73 6760, after Peráčková, TZB-info 2018)."));
    }
    ui.weak("STN EN 12056-2 · STN 73 6760");
}

/// The lines of what the drains break of STN 73 6760, each with its pipe.
fn norm_lines(
    ui: &mut egui::Ui,
    model: &Model,
    r: &sanitary::DrainResult,
    checks: &[creabim_services::drainnorm::NormCheck],
    select: &mut Option<ElementId>,
) {
    use creabim_services::drainnorm::{BranchLimit, NormCheck};
    let t = crate::i18n::tr;
    let num = crate::i18n::num;
    if !r.norm {
        ui.weak(t("The checks of STN 73 6760 (connecting pipes, collectors, vents, cleanouts) need its tables: Manage › Norm tables."));
        return;
    }
    if checks.is_empty() {
        return;
    }
    ui.add_space(6.0);
    ui.strong(t("STN 73 6760"));
    for c in checks {
        ui.horizontal_wrapped(|ui| {
            let what = match c {
                NormCheck::Branch {
                    what,
                    value,
                    limit,
                    over,
                    ..
                } => {
                    let (name, v, l) = match what {
                        BranchLimit::Length => (
                            t("Connecting pipe longer than"),
                            format!("{} m", num(*value, 2)),
                            format!("{} m", num(*limit, 1)),
                        ),
                        BranchLimit::Bends => (
                            t("Connecting pipe with more bends over 67° than"),
                            num(*value, 0),
                            num(*limit, 0),
                        ),
                        BranchLimit::Drop => (
                            t("Connecting pipe falling more (H) than"),
                            format!("{} m", num(*value, 2)),
                            format!("{} m", num(*limit, 1)),
                        ),
                    };
                    let kind = if *over {
                        t("allowed")
                    } else {
                        t("recommended")
                    };
                    format!("{name} {kind} {l}: {v} (tab. 6)")
                }
                NormCheck::BranchCleanout { fixtures, .. } => format!(
                    "{} ({fixtures}) {}",
                    t("A connecting pipe from several fixtures"),
                    t("joins the collector straight: it needs a cleanout (čl. 6.2.2.3), not in a kitchen")
                ),
                NormCheck::Wcs { wcs, allowed, dn, .. } => format!(
                    "{} DN {}: {wcs} WC, {} {} (tab. 8)",
                    t("Stack"),
                    num(*dn, 0),
                    t("allowed with a main vent"),
                    num(*allowed, 0)
                ),
                NormCheck::FarStackUnvented { distance, .. } => format!(
                    "{} ({} m): {}",
                    t("The stack farthest from where the collector leaves the building"),
                    num(*distance, 1),
                    t("it must be vented over the roof, or a vent pipe at the collector's farthest point (čl. 6.4.2.1)")
                ),
                NormCheck::VentNearOpening {
                    distance, over_top, ..
                } => format!(
                    "{} {} m {} {} m (čl. 6.4.3.4)",
                    t("A vent's mouth"),
                    num(*distance, 2),
                    t("from a window or door, over its top"),
                    num(*over_top, 2)
                ),
                NormCheck::CleanoutSpacing { length, limit, .. } => format!(
                    "{} {} m, {} {} m (tab. 14)",
                    t("Collector without a cleanout over"),
                    num(*length, 1),
                    t("at most"),
                    num(*limit, 0)
                ),
                NormCheck::Condensate {
                    dn,
                    slope,
                    min_dn,
                    min_slope,
                    ..
                } => format!(
                    "{}: DN {} / {} %, {} DN {} / {} % (čl. 9.4)",
                    t("Condensate pipe"),
                    num(*dn, 0),
                    num(slope * 100.0, 1),
                    t("at least"),
                    num(*min_dn, 0),
                    num(min_slope * 100.0, 1)
                ),
                NormCheck::CollectorBend { angle, limit, .. } => format!(
                    "{} {}° (čl. 6.5.2.3: {} {}°)",
                    t("A collector's elbow turns"),
                    num(*angle, 0),
                    t("at most"),
                    num(*limit, 0)
                ),
            };
            let color = if c.error() {
                ui.visuals().error_fg_color
            } else {
                ui.visuals().warn_fg_color
            };
            ui.colored_label(color, what);
            // a connecting pipe by its fixture first, then the piece by
            // which it joins the stack or collector (George 2026-12-12: the
            // line named only "K DN 100 (110)", the KG after the fixture's
            // D50 drop, and he took it for the drop)
            if let NormCheck::Branch {
                fixture: Some(f),
                ..
            } = c
            {
                if let Some(e) = model.get(*f) {
                    if ui.link(t(&e.name)).clicked() {
                        *select = Some(*f);
                    }
                    ui.label(t("connecting pipe joining by"));
                }
            }
            let id = c.pipe();
            let name = model.get(id).map_or(String::new(), |e| e.name.clone());
            let name = if name.is_empty() { t("Pipe") } else { name };
            if ui.link(name).clicked() {
                *select = Some(id);
            }
        });
    }
    ui.weak(t("Connecting pipes as unvented (tab. 6), from the farthest fixture to the stack or collector; its notes a)–f) are not applied. The outlet into a cesspit or a manhole counts as a cleanout; a stack's cleanout opens the collector under it."));
}

fn circ_body(
    ui: &mut egui::Ui,
    model: &Model,
    r: &circulation::CircResult,
    select: &mut Option<ElementId>,
    place: &mut Option<crate::pumpui::PumpRole>,
    place_valves: &mut bool,
) {
    let t = crate::i18n::tr;
    let num = crate::i18n::num;
    let warn = |ui: &mut egui::Ui, s: String| {
        ui.colored_label(ui.visuals().warn_fg_color, s);
    };
    let row = |ui: &mut egui::Ui, k: &str, v: String| {
        // a long result wraps, never cut (George 2026-12-11)
        crate::props::row(ui, k, |ui| ui.add(egui::Label::new(v).wrap()));
    };
    row(
        ui,
        "Heat lost by the circulated pipes",
        format!("{} W ({} m)", num(r.loss_w, 0), num(r.circulated_m, 1)),
    );
    row(
        ui,
        "Circulation flow Qc",
        format!(
            "{} l/s = {} l/h",
            num(r.flow_ls, 3),
            num(r.flow_ls * 3600.0, 0)
        ),
    );
    row(
        ui,
        "Circulation pump",
        format!(
            "Q = {} l/h, H = {} kPa ≈ {} m",
            num(r.flow_ls * 3600.0, 0),
            num(r.pump_kpa, 1),
            num(r.pump_m, 2)
        ),
    );
    crate::pumpui::panel(
        ui,
        model,
        crate::pumpui::PumpRole::Circulation,
        r.pump,
        creabim_services::circpump::of(creabim_services::circpump::Duty::HotWater, None).collect(),
        r.flow_ls * 3.6,
        r.pump_m,
        select,
        place,
    );
    if !r.norm_tables {
        warn(
            ui,
            t("STN 73 6655 tables not loaded (Manage › Norm tables), PilonHydraulika values used"),
        );
    }
    if r.ql_annex_a {
        ui.label(t("Heat loss of the pipes by STN 73 6655 annex A (A.2): their insulation (Tubolit DG Plus λ), α = 10 W/(m²K) of vyhláška 14/2016 (repealed from 1. 1. 2027), air 20 °C"));
    } else {
        warn(ui, t("Heat loss of the pipes 7 W/m in risers and 10 W/m along (PilonHydraulika): STN 73 6655 annex A needs hse of STN EN ISO 12241"));
    }
    if r.loops.is_empty() {
        warn(ui, t("No circulation pipe ends by a hot water pipe: end each loop within 1 m of the hot water it keeps hot."));
    }
    if r.loose_ends > 0 {
        warn(
            ui,
            format!(
                "{}: {}",
                t("Circulation ends by no hot water pipe"),
                r.loose_ends
            ),
        );
    }
    if r.unreached > 0 {
        warn(
            ui,
            format!("{}: {}", t("Pipes not joined to the network"), r.unreached),
        );
    }
    let name_of = |id: ElementId| model.get(id).map_or(String::new(), |e| e.name.clone());
    let missing = r.loops.iter().filter(|l| l.place.is_some()).count();
    if missing > 0 {
        ui.horizontal_wrapped(|ui| {
            warn(
                ui,
                format!(
                    "{}: {missing}",
                    t("Loops without a regulating valve (STN 73 6655 5.5.5)")
                ),
            );
            if ui.button(t("Put in the circulation valves")).clicked() {
                *place_valves = true;
            }
        });
    }
    egui::Grid::new("circ.loops")
        .striped(true)
        .num_columns(8)
        .show(ui, |ui| {
            for h in [
                "Loop",
                "l/h",
                "Hot water kPa",
                "Circulation kPa",
                "Valve Δp kPa",
                "kv",
                "Valve",
                "Open kPa",
            ] {
                ui.strong(t(h));
            }
            ui.end_row();
            for l in &r.loops {
                let name = name_of(l.circ_pipe);
                let name = if l.critical {
                    egui::RichText::new(name).strong()
                } else {
                    egui::RichText::new(name)
                };
                if ui.link(name).clicked() {
                    *select = Some(l.circ_pipe);
                }
                ui.label(num(l.flow_ls * 3600.0, 0));
                ui.label(num(l.hot_pa / 1000.0, 2));
                ui.label(num(l.circ_pa / 1000.0, 2));
                ui.label(num(l.valve_kpa, 1));
                ui.label(num(l.kv, 3));
                let name = l.product.name.to_string();
                match l.valve {
                    Some(id) => {
                        if ui.link(name).clicked() {
                            *select = Some(id);
                        }
                    }
                    None => {
                        ui.colored_label(
                            ui.visuals().warn_fg_color,
                            format!("{} ({})", name, t("not drawn")),
                        );
                    }
                }
                ui.label(num(l.open_kpa, 2));
                ui.end_row();
            }
        });
    ui.add_space(6.0);
    egui::Grid::new("circ.pipes")
        .striped(true)
        .num_columns(6)
        .show(ui, |ui| {
            for h in ["Pipe", "Size", "Proposed", "Flow l/s", "v m/s", "R Pa/m"] {
                ui.strong(t(h));
            }
            ui.end_row();
            for p in &r.pipes {
                if ui.link(name_of(p.id)).clicked() {
                    *select = Some(p.id);
                }
                ui.label(&p.size);
                ui.label(&p.proposed);
                ui.label(num(p.flow_ls, 3));
                let v = num(p.velocity_ms, 2);
                if p.too_fast {
                    ui.colored_label(ui.visuals().error_fg_color, v);
                } else {
                    ui.label(v);
                }
                ui.label(num(p.r_pa_m, 0));
                ui.end_row();
            }
        });
    ui.add_space(6.0);
    ui.weak(t("Bold: the critical loop. Hot water at 55 °C cooling 5 K; insulated pipes lose 7 W/m in risers and 10 W/m along; the circulation at most 0.5 m/s and 100 Pa/m; each loop ends with its regulating valve (HERZ 4011 set for the water coming back, unless another is drawn), the critical one taking at least the regulating valve's loss of STN 73 6655 7.2.1; the heater and check valve 3 kPa, the pump +10 %."));
    ui.weak("STN EN 806-2 · STN 06 0320");
}

fn med_body(
    ui: &mut egui::Ui,
    model: &Model,
    r: &medgas::MedResult,
    select: &mut Option<ElementId>,
) {
    let t = crate::i18n::tr;
    let num = crate::i18n::num;
    let warn = |ui: &mut egui::Ui, s: String| {
        ui.colored_label(ui.visuals().warn_fg_color, s);
    };
    let row = |ui: &mut egui::Ui, k: &str, v: String| {
        // a long result wraps, never cut (George 2026-12-11)
        crate::props::row(ui, k, |ui| ui.add(egui::Label::new(v).wrap()));
    };
    ui.strong(t(r.gas.name()));
    row(ui, "Outlets", r.outlets.len().to_string());
    row(ui, "Design flow", format!("{} l/min", num(r.flow_lmin, 1)));
    row(
        ui,
        "Loss on the critical branch",
        format!(
            "{} kPa ({} {} kPa)",
            num(r.loss_pa / 1000.0, 2),
            t("limit"),
            num(r.limit_pa / 1000.0, 1)
        ),
    );
    let at_outlet = if r.gas == medgas::MedGas::Vac {
        // the norm's limit is absolute (STN EN ISO 7396-1, 7.2.4)
        format!(
            "{} kPa {} = {} kPa {} ({} {} kPa {})",
            num(r.outlet_kpa, 1),
            t("below the atmosphere"),
            num(medgas::ATM - r.outlet_kpa, 1),
            t("abs."),
            t("at most"),
            num(medgas::ATM - r.min_kpa, 1),
            t("abs.")
        )
    } else {
        format!(
            "{} kPa ({} {} kPa, {} {} kPa)",
            num(r.outlet_kpa, 1),
            t("source"),
            num(r.source_kpa, 0),
            t("at least"),
            num(r.min_kpa, 0)
        )
    };
    row(ui, "At the critical outlet", at_outlet);
    row(ui, "Gas density", format!("{} kg/m³", num(r.rho, 3)));
    if r.loss_pa > r.limit_pa + 1e-6 {
        warn(ui, t("The loss is over the allowed: the largest sizes of the critical branch are not enough, choose a larger series."));
    }
    if r.enlarged > 0 {
        ui.label(format!(
            "{}: {}",
            t("The critical branch was enlarged, steps"),
            r.enlarged
        ));
    }
    if r.unreached > 0 {
        warn(
            ui,
            format!("{}: {}", t("Pipes not joined to the network"), r.unreached),
        );
    }
    egui::Grid::new(("med.kinds", r.gas.code()))
        .striped(true)
        .num_columns(5)
        .show(ui, |ui| {
            for h in [
                "Kind of room",
                "Outlets",
                "Q1 l/min",
                "Each further l/min",
                "Q l/min",
            ] {
                ui.strong(t(h));
            }
            ui.end_row();
            for k in &r.kinds {
                ui.label(t(k.kind));
                ui.label(k.n.to_string());
                ui.label(num(k.q1, 1));
                ui.label(num(k.add, 2));
                ui.label(num(k.q, 1));
                ui.end_row();
            }
        });
    ui.add_space(6.0);
    let name_of = |id: ElementId| model.get(id).map_or(String::new(), |e| e.name.clone());
    egui::Grid::new(("med.outlets", r.gas.code()))
        .striped(true)
        .num_columns(4)
        .show(ui, |ui| {
            for h in ["Outlet", "Room", "Kind of room", "Loss kPa"] {
                ui.strong(t(h));
            }
            ui.end_row();
            for o in &r.outlets {
                let name = if o.critical {
                    egui::RichText::new(&o.name).strong()
                } else {
                    egui::RichText::new(&o.name)
                };
                if ui.link(name).clicked() {
                    *select = Some(o.id);
                }
                ui.label(&o.room);
                ui.label(t(o.kind));
                ui.label(num(o.loss_pa / 1000.0, 2));
                ui.end_row();
            }
        });
    ui.add_space(6.0);
    egui::Grid::new(("med.pipes", r.gas.code()))
        .striped(true)
        .num_columns(7)
        .show(ui, |ui| {
            for h in [
                "Pipe", "Size", "Proposed", "l/min", "v m/s", "R Pa/m", "Outlets",
            ] {
                ui.strong(t(h));
            }
            ui.end_row();
            for p in &r.pipes {
                let name = if p.critical {
                    egui::RichText::new(name_of(p.id)).strong()
                } else {
                    egui::RichText::new(name_of(p.id))
                };
                if ui.link(name).clicked() {
                    *select = Some(p.id);
                }
                ui.label(&p.size);
                ui.label(&p.proposed);
                ui.label(num(p.flow_lmin, 1));
                let v = num(p.velocity_ms, 2);
                if p.too_fast {
                    ui.colored_label(ui.visuals().error_fg_color, v);
                } else {
                    ui.label(v);
                }
                ui.label(num(p.r_pa_m, 0));
                ui.label(p.outlets.to_string());
                ui.end_row();
            }
        });
    ui.add_space(6.0);
    let l = &r.limits;
    if l.norm {
        if r.gas == medgas::MedGas::Vac {
            ui.weak(format!(
                "{} {} kPa {} (STN EN ISO 7396-1, 7.2.4); {} {} l/min (7.2.4).",
                t("Vacuum at the outlets at most"),
                num(l.rule, 0),
                t("absolute"),
                t("The outlet checked draws on top of the design flow"),
                num(l.extra_lmin, 0)
            ));
        } else {
            ui.weak(format!(
                "{} {} kPa (STN EN ISO 7396-1, {}); {} {} % = {} kPa (7.2.2); {} {} l/min (7.2.2).",
                t("Source at the nominal distribution pressure"),
                num(l.source_kpa, 0),
                t("table 2"),
                t("at the outlets at least"),
                num(l.rule, 0),
                num(l.min_kpa, 0),
                t("The outlet checked draws on top of the design flow"),
                num(l.extra_lmin, 0)
            ));
        }
        ui.weak(t("The norm gives no flows, diversity nor velocity (4.4.1): Q = Q1 + (n − 1)·Δ of HTM 02-01, one of the norm's examples; copper at most 10 m/s, vacuum 15 m/s, fittings +30 % and the pipes' loss at most 20 kPa, the rest for the regulator and the outlet, are PilonDesigner's."));
        ui.weak(t("Bold: the critical branch."));
    } else {
        warn(ui, t("The tables of STN EN ISO 7396-1 are not loaded (Manage › Norm tables): PilonDesigner's pressures used, no extra flow at the outlet checked."));
        ui.weak(t("Bold: the critical branch. Each kind of room: Q = Q1 + (n − 1)·Δ (HTM 02-01); copper at most 10 m/s, vacuum 15 m/s; fittings +30 %; O2 and AIR from 420 kPa, at least 370 kPa at the outlets; VAC 60 kPa below the atmosphere, at least 40 kPa."));
    }
    ui.weak("STN EN ISO 7396-1 · STN EN 13348 · STN EN ISO 9170-1");
}

/// A stack cut by its branches into several pipes, told once: by its
/// piece that matters most (`key`: the most flow, the most pressure).
fn once_a_stack<'a>(
    pipes: impl Iterator<Item = &'a sanitary::PipeResult>,
    key: impl Fn(&sanitary::PipeResult) -> f64,
) -> Vec<&'a sanitary::PipeResult> {
    let mut out: Vec<&sanitary::PipeResult> = vec![];
    for p in pipes {
        let same = p
            .stack_of
            .and_then(|s| out.iter().position(|o| o.stack_of == Some(s)));
        match same {
            Some(i) if key(p) > key(out[i]) => out[i] = p,
            Some(_) => {}
            None => out.push(p),
        }
    }
    out
}
