//! Underfloor heating ([`creabim_services::floorheat`], STN EN 1264): a
//! window with every room's design from its heat loss and the floor
//! build-up it stands on, a switch that gives a room its loops (drawn in
//! the plan), its spacing and how they are laid, its edge zones, places
//! of reduced output and holes, where its loops are split, and what to
//! set at the manifold.

use super::CreaBimApp;
use crate::planview::Tool;
use crate::roomtool::UfhZone;
use creabim_core::underfloor::{Layout, Split, Underfloor, ZoneKind};
use creabim_core::{ElementId, ElementKind, Transaction};
use creabim_services::floorheat;
use eframe::egui::{self, Vec2};

impl CreaBimApp {
    /// `calc:floorheat` from the Heating tab: open the window; `ufh:edge`,
    /// `ufh:reduced`, `ufh:hole`: draw such a zone in a room.
    pub(super) fn floor_heat_action(&mut self, head: &str, arg: &str) -> bool {
        if head == "heat" && arg == "bill" {
            self.open_heating_bill();
            return true;
        }
        // each trade's bill of materials (George 2026-12-03)
        if head == "bill" {
            return self.open_bill(arg);
        }
        if head == "ufh" {
            let kind = match arg {
                "edge" => UfhZone::Edge,
                "reduced" => UfhZone::Reduced,
                "hole" => UfhZone::Hole,
                _ => return false,
            };
            self.start_ufh_zone(kind);
            return true;
        }
        if head != "calc" || arg != "floorheat" {
            return false;
        }
        if self.floor_heat.is_none() {
            // reopened: as it was last written (George 2026-11-27)
            self.floor_heat = Some(self.saved_settings("floorheat").unwrap_or_default());
        }
        true
    }

    /// A trade's bill of materials by its code (ZTI, PLY, VYK, VZT, MED,
    /// ELI): its schedule, made when the project has none, opened.
    pub(super) fn open_bill(&mut self, code: &str) -> bool {
        use creabim_core::viewmodes::Trade;
        use creabim_core::{Element, ScheduleCategory, View, ViewKind};
        let (category, trade) = match code {
            "ZTI" => (ScheduleCategory::PipeList, Some(Trade::Plumbing)),
            "PLY" => (ScheduleCategory::GasList, None),
            "VYK" => {
                self.open_heating_bill();
                return true;
            }
            "VZT" => (ScheduleCategory::PipeList, Some(Trade::Ventilation)),
            "MED" | "MPL" => (ScheduleCategory::PipeList, Some(Trade::MedGas)),
            "ELI" => (ScheduleCategory::ElectricalList, None),
            _ => return false,
        };
        let found = self.doc.model().iter().find_map(|e| match &e.kind {
            ElementKind::View(v)
                if matches!(v.kind, ViewKind::Schedule { category: c, .. } if c == category)
                    && v.trade == trade =>
            {
                Some(e.id)
            }
            _ => None,
        });
        let id = match found {
            Some(id) => id,
            None => {
                let mut v = View::schedule(category);
                v.trade = trade;
                let e = Element::new(
                    format!("{} {code}", crate::i18n::tr("Bill of materials")),
                    ElementKind::View(v),
                );
                let id = e.id;
                if let Err(e) = self
                    .doc
                    .commit(Transaction::new("Bill of materials").insert(e))
                {
                    self.status = format!("Couldn't do that: {e}");
                    return true;
                }
                id
            }
        };
        self.active_view = Some(id);
        true
    }

    /// The heating's bill of materials: its schedule (the heating's
    /// pipe list), made when the project has none, opened.
    pub(super) fn open_heating_bill(&mut self) {
        use creabim_core::viewmodes::Trade;
        use creabim_core::{Element, ScheduleCategory, View, ViewKind};
        let found = self.doc.model().iter().find_map(|e| match &e.kind {
            ElementKind::View(v)
                if matches!(v.kind, ViewKind::Schedule { category, .. } if category == ScheduleCategory::PipeList)
                    && v.trade == Some(Trade::Heating) =>
            {
                Some(e.id)
            }
            _ => None,
        });
        let id = match found {
            Some(id) => id,
            None => {
                let mut v = View::schedule(ScheduleCategory::PipeList);
                v.trade = Some(Trade::Heating);
                let e = Element::new(
                    format!("{} VYK", crate::i18n::tr("Bill of materials")),
                    ElementKind::View(v),
                );
                let id = e.id;
                if let Err(e) = self
                    .doc
                    .commit(Transaction::new("Bill of materials").insert(e))
                {
                    self.status = format!("Couldn't do that: {e}");
                    return;
                }
                id
            }
        };
        self.active_view = Some(id);
    }

    /// The zone tool, drawing `kind` as a polygon or a rectangle.
    pub(super) fn start_ufh_zone(&mut self, kind: UfhZone) {
        self.plan.tool = Tool::UfhZone;
        self.plan.cancel();
        self.plan.ufh_zone = kind;
        if !matches!(
            self.plan.slab_mode,
            crate::slabtool::SlabMode::Polygon | crate::slabtool::SlabMode::Rectangle
        ) {
            self.plan.slab_mode = crate::slabtool::SlabMode::Polygon;
        }
        if kind == UfhZone::AirRoute {
            self.plan.slab_mode = crate::slabtool::SlabMode::Polygon;
            self.status = format!(
                "{}: {}",
                crate::i18n::tr(kind.label()),
                crate::i18n::tr("click from the farthest room along where the collecting duct goes; the last point is where it goes out through the roof. Enter finishes it.")
            );
            return;
        }
        if kind == UfhZone::Route {
            self.plan.slab_mode = crate::slabtool::SlabMode::Polygon;
            self.status = format!(
                "{}: {}",
                crate::i18n::tr(kind.label()),
                crate::i18n::tr("click from the manifold along the corridor where the connecting pipes go; Enter finishes it.")
            );
            return;
        }
        if kind == UfhZone::Edge {
            self.plan.slab_mode = crate::slabtool::SlabMode::Polygon;
            self.status = format!(
                "{}: {}",
                crate::i18n::tr(kind.label()),
                crate::i18n::tr("trace the edge of the heated field with a line or a polyline; Enter finishes it, then its width and spacing are asked.")
            );
            return;
        }
        self.status = format!(
            "{}: {}",
            crate::i18n::tr(kind.label()),
            crate::i18n::tr("click its corners (1 Polygon) or two opposite corners (2 Rectangle) inside a room with underfloor heating.")
        );
    }

    /// The manifolds standing in the model made the ones the design
    /// picks once its circuits change (George 2026-11-28: 13 wanted, an
    /// 11 placed): the same place, turn and main route, the new product.
    fn sync_manifolds(&mut self, d: &floorheat::Design) {
        let model = self.doc.model();
        let mut tx = Transaction::new("Underfloor heating manifold updated");
        let mut any = false;
        for m in &d.manifolds {
            let Some(e) = m.element.and_then(|id| model.get(id)) else {
                continue;
            };
            let c = creabim_core::catalogue::ufhmanifold::manifold(&m.config);
            let now = creabim_core::objects::type_of(model, e).and_then(|t| t.catalogue.clone());
            if now.as_deref() == Some(c.key.as_str()) {
                continue;
            }
            let (add, type_id) = creabim_core::objects::add_to_model(model, &c);
            tx.ops.extend(add.ops);
            let mut after = e.clone();
            after.name = c.name.clone();
            after.of_type = Some(creabim_core::TypeRef::new(type_id));
            tx = tx.replace(e.clone(), after);
            any = true;
        }
        if any {
            if let Err(err) = self.doc.commit(tx) {
                self.status = format!("Couldn't do that: {err}");
            } else {
                self.status = crate::i18n::tr("Underfloor heating manifold updated");
            }
        }
    }

    /// The window, while it is open.
    pub(super) fn floor_heat_window(&mut self, ctx: &egui::Context) {
        let Some(mut s) = self.floor_heat.clone() else {
            return;
        };
        let t = crate::i18n::tr;
        let num = crate::i18n::num;
        let o = self.heat_opts();
        let rev = self.doc.model().revision();
        let d = match &self.floor_heat_design {
            Some((r, s0, o0, d)) if *r == rev && *s0 == s && *o0 == o => d.clone(),
            _ => {
                let d = std::sync::Arc::new(floorheat::design(self.doc.model(), &o, &s));
                self.floor_heat_design = Some((rev, s.clone(), o, d.clone()));
                d
            }
        };
        self.sync_manifolds(&d);
        // the rest of what the window shows, worked out again only when
        // the model or the settings changed, not every frame
        let memo = self
            .memo
            .get("floor_heat", self.doc.model(), (o, s.clone()), || {
                let model = self.doc.model();
                let found = creabim_services::calcresults::floor_heat(&d).with_settings(&s);
                let written = creabim_core::results::is_written(model, &found);
                let marks = creabim_core::marks(model);
                let balance = floorheat::balance_of(model, &d, &s);
                (found, written, marks, balance)
            });
        let (found, written, marks, balance) = (&memo.0, memo.1, &memo.2, &memo.3);
        let mut write_now = false;
        let mut bill = false;
        let mut open = true;
        let mut select = None;
        let mut draw: Option<UfhZone> = None;
        // a manifold made to order, to place
        let mut place: Option<creabim_core::catalogue::ufhmanifold::ManifoldConfig> = None;
        // a radiator on the manifold made the size its room wants
        let mut resize: Option<(ElementId, creabim_core::catalogue::radiators::Heater)> = None;
        // a mixing set's pump group to put in (George 2026-12-04)
        let mut pump: Option<(
            crate::pumpui::PumpRole,
            Option<&'static creabim_services::circpump::CircPump>,
            f64,
            f64,
        )> = None;
        // a room's underfloor heating to set (none takes it away)
        let mut set: Vec<(ElementId, Option<Underfloor>)> = vec![];
        let area = self.mat.area.unwrap_or_else(|| ctx.content_rect());
        super::shell::window(t("Underfloor heating"))
            .id(egui::Id::new("floor.heat"))
            .open(&mut open)
            .default_pos(area.center() - Vec2::new(420.0, 300.0))
            .default_size(crate::app::shell::at_least(Vec2::new(900.0, 620.0)))
            .constrain_to(area)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if super::calcresultsui::write_button(ui, written) {
                        write_now = true;
                    }
                    if ui
                        .button(t("Bill of materials"))
                        .on_hover_text(t("The heating's bill of materials, as last written"))
                        .clicked()
                    {
                        bill = true;
                    }
                });
                ui.horizontal(|ui| {
                    ui.label(t("Supply temperature"));
                    ui.add(
                        egui::DragValue::new(&mut s.supply_c)
                            .range(25.0..=55.0)
                            .speed(0.5)
                            .suffix(" °C"),
                    );
                    ui.label(t("Drop"));
                    ui.add(
                        egui::DragValue::new(&mut s.sigma_k)
                            .range(3.0..=10.0)
                            .speed(0.5)
                            .suffix(" K"),
                    );
                    ui.weak(format!(
                        "θe {} °C ({})",
                        num(o.te, 0),
                        t("from the heat loss window")
                    ));
                });
                // the pipe: the board maker's by default, or one picked
                ui.horizontal(|ui| {
                    ui.label(t("Pipe"));
                    let now = d.pipe.clone();
                    let shown = now.as_ref().map_or(String::new(), |p| {
                        format!("{} {}{}", p.name, p.segment, code(&p.code))
                    });
                    let auto = s.pipe.is_none();
                    egui::ComboBox::from_id_salt("floor.heat.pipe")
                        .width(420.0)
                        .selected_text(if auto {
                            format!("{} ({})", shown, t("by the system board"))
                        } else {
                            shown
                        })
                        .show_ui(ui, |ui| {
                            if ui.selectable_label(auto, t("By the system board's maker")).clicked() {
                                s.pipe = None;
                                s.pipe_mm = None;
                            }
                            for ty in floorheat::ufh_pipes() {
                                for z in &ty.sizes {
                                    let on = !auto
                                        && s.pipe.as_deref() == Some(ty.id.as_str())
                                        && now.as_ref().is_some_and(|p| (p.outer_mm - z.outer_mm).abs() < 1e-6);
                                    let label = format!(
                                        "{} {}{}",
                                        ty.name,
                                        z.segment.clone().unwrap_or_else(|| format!("{}", z.outer_mm)),
                                        code(z.code.as_deref().unwrap_or(""))
                                    );
                                    if ui.selectable_label(on, label).clicked() {
                                        s.pipe = Some(ty.id.clone());
                                        s.pipe_mm = Some(z.outer_mm);
                                    }
                                }
                            }
                        });
                });
                if d.rooms.is_empty() {
                    ui.label(t("No rooms to calculate: place rooms first."));
                    return;
                }
                let on: Vec<&floorheat::RoomDesign> = d.rooms.iter().filter(|x| x.on).collect();
                ui.horizontal(|ui| {
                    if ui.button(t("All rooms")).clicked() {
                        for x in d.rooms.iter().filter(|x| !x.on) {
                            set.push((x.id, Some(x.underfloor(None))));
                        }
                    }
                    if ui
                        .add_enabled(!on.is_empty(), egui::Button::new(t("No room")))
                        .clicked()
                    {
                        for x in &on {
                            set.push((x.id, None));
                        }
                    }
                    if !on.is_empty() {
                        ui.label(
                            egui::RichText::new(format!(
                                "{} kW · {} {} · {} m³/h · {} {} kPa",
                                num(d.output_kw, 2),
                                d.loops,
                                t("loops"),
                                num(d.flow_ls * 3.6, 2),
                                t("pump head"),
                                num(d.head_kpa, 1),
                            ))
                            .strong(),
                        );
                    }
                });
                ui.horizontal(|ui| {
                    ui.label(t("Draw in a room:"));
                    for k in [UfhZone::Edge, UfhZone::Reduced, UfhZone::Hole] {
                        if ui.button(t(k.label())).clicked() {
                            draw = Some(k);
                        }
                    }
                    ui.separator();
                    if ui
                        .button(t(UfhZone::Route.label()))
                        .on_hover_text(t("Sketch with a polyline from the manifold where the connecting pipes go, mostly along the corridor. It is not printed; edit it like a line and the pipes follow it."))
                        .clicked()
                    {
                        draw = Some(UfhZone::Route);
                    }
                });
                if !d.norm {
                    ui.colored_label(
                        ui.visuals().warn_fg_color,
                        t("The tables of STN EN 1264-2 are not loaded (Manage › Norm tables): the heat flux is approximated."),
                    );
                }
                if d.no_manifold {
                    ui.colored_label(
                        ui.visuals().warn_fg_color,
                        t("No manifold stands in the model: the loops' way to it is not counted. Place one from the catalogue (Underfloor heating manifold)."),
                    );
                }
                // even the smallest presetting throttles too little: what helps
                // (George 2026-11-28)
                let mut split: Vec<(ElementId, u32)> = vec![];
                for h in d.manifolds.iter().filter_map(|m| m.split.as_ref()) {
                    let rooms: Vec<String> = h
                        .rooms
                        .iter()
                        .map(|(_, n, a, b)| {
                            t("{} from {} to {} loops")
                                .replacen("{}", n, 1)
                                .replacen("{}", &a.to_string(), 1)
                                .replacen("{}", &b.to_string(), 1)
                        })
                        .collect();
                    ui.colored_label(
                        ui.visuals().warn_fg_color,
                        format!(
                            "{} {} kPa. {} {}. {} {} kPa.",
                            t("Even the smallest presetting throttles too little: the index circuit loses"),
                            num(h.from_kpa, 1),
                            t("Split the longest loops into more:"),
                            rooms.join(", "),
                            t("The index circuit then loses"),
                            num(h.to_kpa, 1),
                        ),
                    );
                    if !h.solved {
                        ui.weak(t("That alone is not enough: a radiator's own pipe or a loop that cannot be split further still sets the loss. Throttle it on the radiator's own valve (its presetting), or feed the radiators from a branch of their own."));
                    }
                    if ui.button(t("Split the loops as proposed")).clicked() {
                        split.extend(h.rooms.iter().map(|(id, _, _, n)| (*id, *n)));
                    }
                }
                for (id, n) in split {
                    if let Some(x) = d.rooms.iter().find(|x| x.id == id) {
                        let mut u = x.underfloor(None);
                        u.loops = n;
                        u.min_loops = Some(n);
                        // the lines split evenly again
                        u.split = None;
                        set.push((id, Some(u)));
                    }
                }
                egui::ScrollArea::vertical().show(ui, |ui| {
                    // step 1: the manifold and the pipes of each role
                    if !d.manifolds.is_empty() {
                        egui::CollapsingHeader::new(t("Manifold and pipes"))
                            .default_open(true)
                            .show(ui, |ui| {
                                manifold_ui(ui, self.doc.model(), &d, &mut s, &mut place, &mut resize, &mut pump, &mut select);
                            });
                        ui.add_space(4.0);
                        egui::CollapsingHeader::new(t("Balance"))
                            .id_salt("floor.heat.balance")
                            .default_open(false)
                            .show(ui, |ui| {
                                balance_ui(ui, self.doc.model(), balance);
                            });
                        ui.add_space(4.0);
                    }
                    use crate::sheet::{self, Col};
                    let cols = [
                        Col::text(""),
                        Col::text("Room"),
                        Col::num("Φ", "W"),
                        Col::num("Given · coverage", "W · %"),
                        Col::num("q / needed", "W/m²"),
                        Col::num("θF / θF,max", "°C"),
                        Col::text("Spacing"),
                        Col::text("Laying"),
                        Col::text("Connected by"),
                        Col::num("RλB", "m²K/W"),
                        Col::num("su", "mm"),
                        Col::num("qu", "W/m²"),
                        Col::num("Loops", "pcs"),
                        Col::num("Loop", "m"),
                        Col::num("Flow", "l/h"),
                        Col::num("Δp", "kPa"),
                    ];
                    let total = |row: &mut sheet::Row| {
                        row.empty();
                        row.text(t("Total"));
                        row.text(num(on.iter().map(|x| x.phi).sum::<f64>(), 0));
                        let given: f64 = d
                            .rooms
                            .iter()
                            .map(|x| if x.on { x.covered + x.radiators_w } else { x.space_covered })
                            .sum();
                        let need: f64 = d
                            .rooms
                            .iter()
                            .filter(|x| x.on || x.space_covered > 0.0)
                            .map(|x| x.phi)
                            .sum();
                        row.text(format!(
                            "{} · {} %",
                            num(given, 0),
                            num(given / need.max(1e-9) * 100.0, 0)
                        ));
                        for _ in 0..8 {
                            row.empty();
                        }
                        row.text(d.loops.to_string());
                        row.empty();
                        row.text(num(d.flow_ls * 3600.0, 0));
                        row.text(num(d.critical_kpa, 1));
                    };
                    // a row for each loop under a room laid in more than
                    // one, its spacing its own (George 2026-11-29)
                    let lines: Vec<(usize, Option<usize>)> = d
                        .rooms
                        .iter()
                        .enumerate()
                        .flat_map(|(i, x)| {
                            let n = if x.on && x.loops > 1 { x.parts.len() } else { 0 };
                            std::iter::once((i, None)).chain((0..n).map(move |k| (i, Some(k))))
                        })
                        .collect();
                    sheet::show(ui, "floor.heat.rooms", &cols, lines.len(), |row, li| {
                        let (i, part) = lines[li];
                        let x = &d.rooms[i];
                        if let (Some(k), Some(p)) = (part, part.and_then(|k| x.parts.get(k))) {
                            row.empty();
                            row.cell(|ui| {
                                ui.weak(format!("    {}/{}", x.number, k + 1));
                            });
                            row.empty();
                            row.text(num(p.covered, 0));
                            row.text(num(p.q, 0));
                            row.text(format!("{} / {}", num(p.theta_f, 1), num(x.theta_f_max, 0)));
                            row.cell(|ui| {
                                let mut sp = p.spacing;
                                egui::ComboBox::from_id_salt(("floor.heat.tk", x.id, k))
                                    .width(70.0)
                                    .selected_text(format!("{} mm", num(sp * 1000.0, 0)))
                                    .show_ui(ui, |ui| {
                                        for v in &x.spacings {
                                            ui.selectable_value(
                                                &mut sp,
                                                *v,
                                                format!("{} mm", num(v * 1000.0, 0)),
                                            );
                                        }
                                    });
                                if (sp - p.spacing).abs() > 1e-9 {
                                    let mut u = x.underfloor(None);
                                    let n = x.loops as usize;
                                    u.loop_spacing.resize(n.max(u.loop_spacing.len()), 0.0);
                                    u.loop_spacing[k] = sp;
                                    // all at the room's spacing: none of their own
                                    if (0..n).all(|j| (u.spacing_at(j) - u.spacing).abs() < 1e-9) {
                                        u.loop_spacing.clear();
                                    }
                                    set.push((x.id, Some(u)));
                                }
                            });
                            for _ in 0..6 {
                                row.empty();
                            }
                            row.cell(|ui| {
                                let text = num(p.length, 0);
                                if p.length > floorheat::MAX_LOOP_M + 1e-6 {
                                    ui.colored_label(ui.visuals().warn_fg_color, text)
                                        .on_hover_text(t("The loop is longer than 100 m: split the room into more loops or give this loop a wider spacing."));
                                } else {
                                    ui.label(text);
                                }
                            });
                            row.text(num(p.flow_ls * 3600.0, 0));
                            row.text(num(p.dp_kpa, 1));
                            return;
                        }
                        row.cell(|ui| {
                            let mut is_on = x.on;
                            if ui.checkbox(&mut is_on, "").changed() {
                                set.push((x.id, is_on.then(|| x.underfloor(None))));
                            }
                        });
                        let name = format!("{} {}", x.number, x.name);
                        row.cell(|ui| {
                            let r = ui.link(name.trim());
                            let r = if x.notes.is_empty() {
                                r
                            } else {
                                ui.colored_label(ui.visuals().warn_fg_color, "⚠").on_hover_text(
                                    x.notes
                                        .iter()
                                        .map(|n| match (n, x.bend) {
                                            (floorheat::Note::BendTight, Some((r, need))) => format!(
                                                "{} (R {} mm < {} mm)",
                                                t(n.text()),
                                                num(r * 1000.0, 0),
                                                num(need * 1000.0, 0)
                                            ),
                                            _ => t(n.text()),
                                        })
                                        .collect::<Vec<_>>()
                                        .join("\n"),
                                );
                                r
                            };
                            if r.clicked() {
                                select = Some(x.id);
                            }
                        });
                        row.text(num(x.phi, 0));
                        // what heats it and how much of its loss that is
                        // (as the other program's Qvyk and Pokrytie)
                        let given = if x.on {
                            x.covered + x.radiators_w
                        } else {
                            x.space_covered
                        };
                        if x.on || given > 0.0 {
                            let pct = given / x.phi.max(1e-9) * 100.0;
                            let txt = format!("{} · {} %", num(given, 0), num(pct, 0));
                            row.cell(|ui| {
                                if pct < 98.0 && !(x.on && x.ok) {
                                    ui.colored_label(ui.visuals().warn_fg_color, txt);
                                } else {
                                    ui.label(txt);
                                }
                            });
                        } else {
                            row.empty();
                        }
                        let q = format!("{} / {}", num(x.q, 0), num(x.q_req, 0));
                        let space_ok = x.space_covered >= x.space_phi * 0.98;
                        if !x.on {
                            // no loop in it: the pipes passing, a spiral off a
                            // return or a radiator heat it, else its loss is
                            // not covered (George 2026-11-28)
                            let rq = x.space_covered / x.area.max(1e-6);
                            let txt = format!("{} / {}", num(rq, 0), num(x.q_req, 0));
                            let mut parts = vec![];
                            if x.transit_w > 0.0 {
                                parts.push(format!(
                                    "{} {} m: {} W{}",
                                    t("the pipes passing through"),
                                    num(x.transit_len, 1),
                                    num(x.transit_w, 0),
                                    if x.insulate {
                                        match &x.transit_tube {
                                            Some(tube) => format!(
                                                " ({}: {}, {} W{})",
                                                t("more than its loss: insulated there"),
                                                tube.name,
                                                num(x.transit_ins_w, 0),
                                                if x.tube_fits {
                                                    String::new()
                                                } else {
                                                    format!("; {}", t("the tube is thicker than the screed"))
                                                }
                                            ),
                                            None => format!(" ({})", t("more than its loss: insulate them there")),
                                        }
                                    } else {
                                        String::new()
                                    }
                                ));
                            }
                            if let Some(sp) = &x.spiral {
                                let host = d
                                    .rooms
                                    .iter()
                                    .find(|h| h.id == sp.host)
                                    .map_or(String::new(), |h| h.number.clone());
                                parts.push(format!(
                                    "{} {} ({} {} mm, {} m): {} W",
                                    if sp.pass.is_some() {
                                        t("one loop sized to its loss off the return of the loop of")
                                    } else {
                                        t("a spiral off the return of the loop of")
                                    },
                                    host,
                                    t("spacing"),
                                    num(sp.spacing * 1000.0, 0),
                                    num(sp.length, 1),
                                    num(sp.output_w, 0)
                                ));
                            }
                            if x.radiators_w > 0.0 {
                                parts.push(format!("{} {} W", t("the radiators"), num(x.radiators_w, 0)));
                            }
                            let how = format!(
                                "{}\n{} {} W {} {} W",
                                parts.join("\n"),
                                t("together"),
                                num(x.space_covered, 0),
                                t("of"),
                                num(x.phi, 0)
                            );
                            row.cell(|ui| {
                                if x.ok {
                                    ui.label(txt).on_hover_text(how.trim_start().to_string());
                                } else if parts.is_empty() {
                                    ui.colored_label(ui.visuals().warn_fg_color, txt)
                                        .on_hover_text(format!(
                                            "{} {} W",
                                            t("Nothing heats the room: no underfloor heating loop and no radiator on the manifold cover its loss of"),
                                            num(x.phi, 0),
                                        ));
                                } else {
                                    ui.colored_label(ui.visuals().warn_fg_color, txt)
                                        .on_hover_text(format!("{}\n{}", t("Its loss is not covered:"), how.trim_start()));
                                }
                            });
                        } else if x.ok && x.radiators_w > 0.0 {
                            // the floor and the radiators on the manifold together
                            row.cell(|ui| {
                                ui.label(format!("{q} +")).on_hover_text(format!(
                                    "{} {} W, {} {} W: {} {} W {} {} W",
                                    t("The floor gives"),
                                    num(x.covered, 0),
                                    t("the radiators"),
                                    num(x.radiators_w, 0),
                                    t("together"),
                                    num(x.covered + x.radiators_w, 0),
                                    t("of"),
                                    num(x.phi, 0),
                                ));
                            });
                        } else if x.ok {
                            row.text(q);
                        } else if !x.open_to.is_empty() && space_ok {
                            // short alone, but covered by the space it is open to
                            row.cell(|ui| {
                                ui.label(format!("{q} ↔")).on_hover_text(format!(
                                    "{} {} W {} {} W",
                                    t("Open to the next room: together the floors give"),
                                    num(x.space_covered, 0),
                                    t("of"),
                                    num(x.space_phi, 0),
                                ));
                            });
                        } else {
                            row.cell(|ui| {
                                ui.colored_label(ui.visuals().warn_fg_color, q).on_hover_text(format!(
                                    "{} {} W{} {} {} W (qG {} W/m²)",
                                    t("The floor gives"),
                                    num(x.covered, 0),
                                    if x.radiators_w > 0.0 {
                                        format!(
                                            ", {} {} W",
                                            t("the radiators"),
                                            num(x.radiators_w, 0)
                                        )
                                    } else {
                                        String::new()
                                    },
                                    t("of"),
                                    num(x.phi, 0),
                                    num(x.q_limit, 0),
                                ));
                            });
                        }
                        // the floor's surface temperature where people stay
                        // and in the edge zone, each against its most
                        // (STN EN 1264-2; George 2026-11-28)
                        row.cell(|ui| {
                            if !x.on || x.theta_f <= 0.0 {
                                return;
                            }
                            let hot = x.theta_f > x.theta_f_max + 0.05
                                || (x.theta_f_edge > 0.0 && x.theta_f_edge > x.theta_f_edge_max + 0.05);
                            let mut txt = format!("{} / {}", num(x.theta_f, 1), num(x.theta_f_max, 0));
                            if x.theta_f_edge > 0.0 {
                                txt += &format!(
                                    " · {} {} / {}",
                                    t("OZ"),
                                    num(x.theta_f_edge, 1),
                                    num(x.theta_f_edge_max, 0)
                                );
                            }
                            let tip = t("The floor's mean surface temperature θF,m (STN EN 1264-2: q = 8.92 · (θF,m − θi)^1.1) where people stay, and in the edge zone (OZ), against the most it may be θF,max.");
                            if hot {
                                ui.colored_label(ui.visuals().warn_fg_color, txt).on_hover_text(tip);
                            } else {
                                ui.label(txt).on_hover_text(tip);
                            }
                        });
                        row.cell(|ui| {
                            if x.on {
                                let mut sp = x.spacing;
                                egui::ComboBox::from_id_salt(("floor.heat.t", x.id))
                                    .width(70.0)
                                    .selected_text(format!("{} mm", num(sp * 1000.0, 0)))
                                    .show_ui(ui, |ui| {
                                        for v in &x.spacings {
                                            ui.selectable_value(
                                                &mut sp,
                                                *v,
                                                format!("{} mm", num(v * 1000.0, 0)),
                                            );
                                        }
                                    });
                                if (sp - x.spacing).abs() > 1e-9 {
                                    // loops for the new spacing
                                    let coil = x.area / sp;
                                    let loops = ((coil + 2.0 * x.feed) / floorheat::MAX_LOOP_M)
                                        .ceil()
                                        .max(1.0) as u32;
                                    let mut u = x.underfloor(None);
                                    u.spacing = sp;
                                    u.loops = loops;
                                    // the room's spacing for all its loops
                                    u.loop_spacing.clear();
                                    // the loops follow the new spacing: a split
                                    // asked for earlier no longer holds
                                    u.min_loops = None;
                                    set.push((x.id, Some(u)));
                                }
                            } else {
                                ui.weak(format!("{} mm", num(x.spacing * 1000.0, 0)));
                            }
                        });
                        row.cell(|ui| {
                            if let (true, Some(u)) = (x.on, &x.ufh) {
                                let mut l = u.layout;
                                egui::ComboBox::from_id_salt(("floor.heat.l", x.id))
                                    .width(150.0)
                                    .selected_text(t(l.label()))
                                    .show_ui(ui, |ui| {
                                        for v in Layout::ALL {
                                            ui.selectable_value(&mut l, v, t(v.label()));
                                        }
                                    });
                                if l != u.layout {
                                    let mut u = u.clone();
                                    u.layout = l;
                                    set.push((x.id, Some(u)));
                                }
                            }
                        });
                        // the doorway the loops come in by from the manifold
                        row.cell(|ui| {
                            let (true, Some(u)) = (x.on, &x.ufh) else {
                                return;
                            };
                            if x.doors.is_empty() {
                                ui.weak("–");
                                return;
                            }
                            let name = |id: ElementId| {
                                marks.get(&id).cloned().unwrap_or_else(|| t("Door"))
                            };
                            let shown = match (u.door, x.door) {
                                (Some(d), _) => name(d),
                                (None, Some(d)) => format!("{} ({})", name(d), t("auto")),
                                _ => t("auto"),
                            };
                            let mut pick = u.door;
                            egui::ComboBox::from_id_salt(("floor.heat.door", x.id))
                                .width(90.0)
                                .selected_text(shown)
                                .show_ui(ui, |ui| {
                                    ui.selectable_value(&mut pick, None, t("auto"));
                                    for w in &x.doors {
                                        ui.selectable_value(&mut pick, Some(w.id), name(w.id));
                                    }
                                });
                            if pick != u.door {
                                let mut u = u.clone();
                                u.door = pick;
                                set.push((x.id, Some(u)));
                            }
                        });
                        row.text(num(x.finish_r, 3));
                        row.text(num(x.su * 1000.0, 0));
                        row.text(num(x.q_down, 1));
                        row.cell(|ui| {
                            // split by hand ("Split the loops as proposed"):
                            // back to as many as the coil needs
                            match x.ufh.as_ref().and_then(|u| u.min_loops) {
                                Some(n) if x.on => {
                                    ui.label(format!("{} ({})", x.loops, t("by hand"))).on_hover_text(format!(
                                        "{} {n}",
                                        t("Split by hand into at least")
                                    ));
                                    if ui
                                        .small_button("auto")
                                        .on_hover_text(t("As many loops as the coil needs (100 m each at most)"))
                                        .clicked()
                                    {
                                        let mut u = x.underfloor(None);
                                        u.min_loops = None;
                                        set.push((x.id, Some(u)));
                                    }
                                }
                                _ => {
                                    ui.label(x.loops.to_string());
                                }
                            }
                        });
                        row.text(num(x.loop_len, 0));
                        row.text(num(x.flow_ls * 3600.0, 0));
                        row.text(num(x.dp_kpa, 1));
                    }, Some(&total));
                    // rooms open to each other: one space (George 2026-11-28)
                    let mut shown: Vec<ElementId> = vec![];
                    for x in d.rooms.iter().filter(|x| x.on && !x.open_to.is_empty()) {
                        if shown.contains(&x.id) {
                            continue;
                        }
                        let members: Vec<&floorheat::RoomDesign> = d
                            .rooms
                            .iter()
                            .filter(|y| y.on && (y.id == x.id || y.open_to.contains(&x.id) || x.open_to.contains(&y.id) || y.open_to.iter().any(|o| x.open_to.contains(o))))
                            .collect();
                        shown.extend(members.iter().map(|y| y.id));
                        let names = members.iter().map(|y| y.number.clone()).collect::<Vec<_>>().join(" + ");
                        let short = x.space_phi - x.space_covered;
                        let text = if short <= x.space_phi * 0.02 {
                            format!(
                                "{names}: {} {} W {} {} W.",
                                t("one space, together the floors give"),
                                num(x.space_covered, 0),
                                t("of"),
                                num(x.space_phi, 0)
                            )
                        } else {
                            // the rest on the room that has room to give more:
                            // the one covering its own loss with most to spare
                            let help = members
                                .iter()
                                .filter(|y| y.ok)
                                .max_by(|a, b| a.area.total_cmp(&b.area))
                                .or_else(|| members.iter().max_by(|a, b| a.area.total_cmp(&b.area)));
                            let more = help.map_or(String::new(), |h| {
                                let need = (h.covered + short) / h.area.max(1e-6);
                                format!(
                                    " {} {} {} {} W/m² ({} {} W/m²).",
                                    t("Close the spacing in"),
                                    h.number,
                                    t("to give"),
                                    num(need.max(h.q), 0),
                                    t("now"),
                                    num(h.q, 0)
                                )
                            });
                            format!(
                                "{names}: {} {} W {} {} W, {} {} W.{more}",
                                t("one space, together the floors give"),
                                num(x.space_covered, 0),
                                t("of"),
                                num(x.space_phi, 0),
                                t("short by"),
                                num(short, 0)
                            )
                        };
                        if short <= x.space_phi * 0.02 {
                            ui.label(text);
                        } else {
                            ui.colored_label(ui.visuals().warn_fg_color, text);
                        }
                    }
                    ui.add_space(6.0);
                    // the rooms' zones and how their loops are split
                    let zoned: Vec<&floorheat::RoomDesign> = d
                        .rooms
                        .iter()
                        .filter(|x| x.on && x.ufh.as_ref().is_some_and(|u| !u.zones.is_empty() || u.loops > 1))
                        .collect();
                    if !zoned.is_empty() {
                        egui::CollapsingHeader::new(t("Zones and loops split"))
                            .default_open(true)
                            .show(ui, |ui| {
                                for x in zoned {
                                    let Some(u) = &x.ufh else { continue };
                                    zones_ui(ui, x, u, &mut set);
                                }
                            });
                    }
                    // what the floors are built of
                    let floors = d.floors();
                    egui::CollapsingHeader::new(t("Floor build-ups"))
                        .default_open(true)
                        .show(ui, |ui| {
                            if floors.is_empty() {
                                ui.weak(t("No room with underfloor heating stands on a floor with a build-up."));
                            }
                            for (f, rooms) in floors {
                                floor_ui(ui, f, &rooms);
                            }
                        });
                    ui.add_space(6.0);
                    ui.weak(t("System A after STN EN 1264-2: λE and the cover su of the screed over the system board, RλB of the layers on the screed, the loss downwards qu from the insulation under the pipes (STN EN 1264-3, to the room under it or the ground at the year's mean outside temperature). Spacings as the board allows, loops of 100 m at most. Yellow: the floor alone does not cover the room's loss: add a radiator or raise the supply temperature."));
                    ui.weak("STN EN 1264-2 · STN EN 1264-3 · STN EN 1264-4 · STN EN 12831-1");
                });
            });
        if let Some(id) = select {
            self.selection.only(id);
        }
        if let Some(k) = draw {
            self.start_ufh_zone(k);
            self.park(t(k.label()));
        }
        if let Some((role, product, q, h)) = pump {
            match crate::pumpui::place_tx(self.doc.model(), role, product, q, h) {
                Some((tx, id)) => match self.doc.commit(tx) {
                    Ok(_) => self.selection.only(id),
                    Err(e) => self.status = e.to_string(),
                },
                None => self.status = t("No heating supply (UKP) reaches the manifold: draw it from the heat source first."),
            }
        }
        if let Some((id, h)) = resize {
            let c = match h {
                creabim_core::catalogue::radiators::Heater::Panel(p) => p.object(),
                creabim_core::catalogue::radiators::Heater::Towel(r) => r.object(),
            };
            let model = self.doc.model();
            if let Some(before) = model.get(id).cloned() {
                let (mut tx, type_id) = creabim_core::objects::add_to_model(model, &c);
                tx.label = "Radiator resized".into();
                let mut after = before.clone();
                after.name = c.name.clone();
                after.of_type = Some(creabim_core::TypeRef::new(type_id));
                tx = tx.replace(before, after);
                self.status = match self.doc.commit(tx) {
                    Ok(_) => format!("{}: {}", t("Radiator resized"), c.name),
                    Err(e) => format!("Couldn't do that: {e}"),
                };
            }
        }
        if let Some(c) = place {
            let unit = creabim_core::catalogue::ufhmanifold::manifold(&c);
            self.status = format!(
                "{}: {}",
                unit.name,
                t("click in a plan or the 3D view to place it. Space turns it; Esc ends.")
            );
            let what = unit.name.clone();
            self.plan.objects.current = Some(unit);
            self.plan.objects.offset = None;
            self.plan.objects.project_type = None;
            self.plan.cancel();
            self.plan.tool = super::Tool::Object;
            self.park(what);
        }
        // each room's table its own tag in the heating plans, to move
        let tags = if !set.is_empty() || write_now {
            let on: Vec<ElementId> = set
                .iter()
                .filter(|(_, u)| u.is_some())
                .map(|(id, _)| *id)
                .collect();
            let loops: Vec<(ElementId, u32)> = d
                .rooms
                .iter()
                .filter(|x| x.on)
                .map(|x| (x.id, x.loops))
                .collect();
            table_tags(self.doc.model(), &on, &loops)
        } else {
            vec![]
        };
        if !set.is_empty() || !tags.is_empty() {
            let mut tx = Transaction::new("Underfloor heating");
            for (id, u) in set {
                let Some(before) = self.doc.model().get(id).cloned() else {
                    continue;
                };
                let mut after = before.clone();
                if let ElementKind::Room(r) = &mut after.kind {
                    r.ufh = u;
                }
                tx = tx.replace(before, after);
            }
            for tag in tags {
                tx = tx.insert(tag);
            }
            match self.doc.commit(tx) {
                Ok(_) => self.status = t("Underfloor heating"),
                Err(e) => self.status = format!("Couldn't do that: {e}"),
            }
        }
        if write_now {
            self.write_results_said(found.clone());
        }
        if bill {
            self.open_heating_bill();
        }
        if !open {
            self.memo.forget("floor_heat");
        }
        self.floor_heat = if open { Some(s) } else { None };
    }
}

/// The tags of the underfloor heating tables a heating plan wants and
/// has not got: of the rooms with underfloor heating, and of `also`
/// (just given it), in each plan of their storey that draws heating; a
/// table for each loop of a room with several (`loops`, George
/// 2026-11-29).
fn table_tags(
    model: &creabim_core::Model,
    also: &[ElementId],
    loops: &[(ElementId, u32)],
) -> Vec<creabim_core::Element> {
    use creabim_core::{Element, ElementKind, Tag, ViewKind};
    let mut out = vec![];
    let rooms: Vec<(ElementId, ElementId)> = model
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::Room(r) if r.ufh.is_some() || also.contains(&e.id) => {
                Some((e.id, r.level))
            }
            _ => None,
        })
        .collect();
    for v in model.iter() {
        let ElementKind::View(view) = &v.kind else {
            continue;
        };
        let ViewKind::Plan { level, .. } = &view.kind else {
            continue;
        };
        let heating = view
            .trade
            .is_none_or(|t| t == creabim_core::viewmodes::Trade::Heating);
        if view.ceiling_plan || !heating {
            continue;
        }
        for (room, _) in rooms.iter().filter(|r| r.1 == *level) {
            let n = loops
                .iter()
                .find(|l| l.0 == *room)
                .map_or(1, |l| l.1.max(1));
            for k in 0..n {
                let has = model.iter().any(|t| {
                    matches!(&t.kind, ElementKind::Tag(x) if x.ufh
                        && x.view == v.id
                        && x.host == *room
                        && x.ufh_loop.unwrap_or(0) == k)
                });
                if !has {
                    // under the room's name or the loop's middle, as the
                    // plan drew it (9 mm down)
                    let mm = view.scale / 1000.0;
                    let mut tag = Tag::new(v.id, *room, glam::DVec2::new(0.0, -9.0 * mm));
                    tag.ufh = true;
                    tag.ufh_loop = (k > 0).then_some(k);
                    out.push(Element::new(
                        "Underfloor heating table",
                        ElementKind::Tag(tag),
                    ));
                }
            }
        }
    }
    out
}

fn code(c: &str) -> String {
    if c.trim().is_empty() {
        String::new()
    } else {
        format!(" ({})", c.trim())
    }
}

/// A room's zones (on, kind, area, spacing or share, remove) and where
/// its loops are split.
fn zones_ui(
    ui: &mut egui::Ui,
    x: &floorheat::RoomDesign,
    u: &Underfloor,
    set: &mut Vec<(ElementId, Option<Underfloor>)>,
) {
    let t = crate::i18n::tr;
    let num = crate::i18n::num;
    ui.label(egui::RichText::new(format!("{} {}", x.number, x.name).trim().to_string()).strong());
    let mut v = u.clone();
    let mut drop = None;
    ui.indent(("ufh.zones", x.id), |ui| {
        for (k, z) in v.zones.iter_mut().enumerate() {
            ui.horizontal(|ui| {
                ui.checkbox(&mut z.on, "");
                let area = z.area();
                match &mut z.kind {
                    ZoneKind::Edge { spacing } => {
                        ui.label(format!("{} · {} m²", t("Edge zone"), num(area, 2)));
                        ui.label(t("Spacing"));
                        let mut mm = *spacing * 1000.0;
                        egui::ComboBox::from_id_salt(("ufh.edge.t", x.id, k))
                            .width(70.0)
                            .selected_text(format!("{} mm", num(mm, 0)))
                            .show_ui(ui, |ui| {
                                let mut all: Vec<f64> =
                                    x.spacings.iter().map(|v| v * 1000.0).collect();
                                // the board's raster halved, as a nub board lays it
                                if let Some(r) = x.floor.as_ref().and_then(|f| f.spec.raster_mm) {
                                    all.insert(0, r);
                                }
                                if !all.iter().any(|v| (v - 50.0).abs() < 1e-6)
                                    && x.floor.as_ref().is_none_or(|f| f.spec.raster_mm.is_none())
                                {
                                    all.insert(0, 50.0);
                                }
                                for a in all {
                                    ui.selectable_value(&mut mm, a, format!("{} mm", num(a, 0)));
                                }
                            });
                        *spacing = mm / 1000.0;
                        if x.edge_area > 0.0 {
                            ui.weak(format!("q {} W/m²", num(x.q_edge, 0)));
                        }
                    }
                    ZoneKind::Reduced { percent } => {
                        ui.label(format!(
                            "{} · {} m²",
                            t("Place of reduced output"),
                            num(area, 2)
                        ));
                        ui.label(t("gives less by"));
                        ui.add(
                            egui::DragValue::new(percent)
                                .range(0.0..=100.0)
                                .speed(1.0)
                                .suffix(" %"),
                        );
                    }
                    ZoneKind::Hole => {
                        ui.label(format!("{} · {} m²", t("Hole with no pipe"), num(area, 2)));
                    }
                }
                if ui.small_button("✕").on_hover_text(t("Remove")).clicked() {
                    drop = Some(k);
                }
            });
        }
        if x.reduced_w > 0.0 {
            ui.weak(format!(
                "{} {} W",
                t("The places of reduced output take off"),
                num(x.reduced_w, 0)
            ));
        }
        if u.loops > 1 {
            ui.horizontal(|ui| {
                ui.label(t("Loops split"));
                let mut way = match &v.split {
                    None => 0,
                    Some(s) if s.vertical => 1,
                    Some(_) => 2,
                };
                let before = way;
                for (i, l) in ["evenly", "vertically", "horizontally"].iter().enumerate() {
                    ui.radio_value(&mut way, i, t(l));
                }
                if way != before {
                    v.split = match way {
                        0 => None,
                        w => Some(Split {
                            vertical: w == 1,
                            at: vec![],
                        }),
                    };
                }
            });
            if let Some(sp) = &mut v.split {
                ui.horizontal(|ui| {
                    ui.label(if sp.vertical { t("at x") } else { t("at y") });
                    while sp.at.len() < u.loops as usize - 1 {
                        sp.at.push(f64::NAN);
                    }
                    sp.at.truncate(u.loops as usize - 1);
                    for a in sp.at.iter_mut() {
                        let mut val = if a.is_finite() { *a } else { 0.0 };
                        let r = ui.add(egui::DragValue::new(&mut val).speed(0.01).suffix(" m"));
                        if r.changed() {
                            *a = val;
                        }
                    }
                    ui.weak(t("(plan coordinates, m)"));
                });
                sp.at.retain(|a| a.is_finite());
            }
        }
    });
    if let Some(k) = drop {
        v.zones.remove(k);
    }
    if v != *u {
        set.push((x.id, Some(v)));
    }
}

/// What a floor is built of, as the calculation reads it.
fn floor_ui(ui: &mut egui::Ui, f: &floorheat::FloorBuild, rooms: &[&str]) {
    let t = crate::i18n::tr;
    let num = crate::i18n::num;
    ui.label(egui::RichText::new(&f.assembly).strong());
    ui.indent(("ufh.floor", &f.assembly), |ui| {
        ui.weak(format!("{}: {}", t("Rooms"), rooms.join(", ")));
        ui.label(format!(
            "{}: {} — RλB {} m²K/W",
            t("On the screed"),
            if f.finish.is_empty() {
                "–".to_string()
            } else {
                f.finish.join(" + ")
            },
            num(f.finish_r, 3)
        ));
        ui.label(format!(
            "{}: {} {} mm, λE {} W/(m·K)",
            t("Heating layer (screed with the pipes)"),
            f.screed,
            num(f.screed_t * 1000.0, 0),
            num(f.lambda_e, 2)
        ));
        match &f.board {
            Some(b) => {
                let mut x = vec![];
                if let Some([lo, hi]) = f.spec.pipe_mm {
                    x.push(format!("{} {}–{} mm", t("pipes"), num(lo, 0), num(hi, 0)));
                }
                if let Some(r) = f.spec.raster_mm {
                    x.push(format!("{} {} mm", t("raster"), num(r, 0)));
                }
                if let Some(g) = f.spec.guide_mm {
                    x.push(format!("{} {} mm", t("guide lines"), num(g, 0)));
                }
                if let Some(k) = f.spec.bend_d {
                    x.push(format!("{} R ≥ {} × Da", t("bend"), num(k, 0)));
                }
                if let Some(w) = f.spec.wall_mm {
                    x.push(format!("{} ≥ {} mm", t("from the wall"), num(w, 0)));
                }
                if !f.spec.spacings_mm.is_empty() {
                    x.push(format!(
                        "{} {} mm",
                        t("spacings"),
                        f.spec
                            .spacings_mm
                            .iter()
                            .map(|v| num(*v, 0))
                            .collect::<Vec<_>>()
                            .join(" / ")
                    ));
                }
                ui.label(format!(
                    "{}: {}{}",
                    t("System board"),
                    b,
                    if x.is_empty() {
                        String::new()
                    } else {
                        format!(" ({})", x.join(", "))
                    }
                ));
            }
            None => {
                ui.colored_label(
                    ui.visuals().warn_fg_color,
                    t("The floor build-up has no underfloor heating system board"),
                );
            }
        }
        ui.label(format!(
            "{}: {} — R {} m²K/W",
            t("Under the pipes"),
            f.under.join(" + "),
            num(f.r_under, 2)
        ));
    });
}

/// A storey's manifold (the product its circuits pick, its range, cabinet
/// and mixing set, placing it) and the pipes of each role: the loops,
/// from the source to the manifold, from the manifold to the radiators
/// picked on it, with their sizes, flows and insulation.
#[allow(clippy::too_many_arguments)]
fn manifold_ui(
    ui: &mut egui::Ui,
    model: &creabim_core::Model,
    d: &floorheat::Design,
    s: &mut floorheat::Settings,
    place: &mut Option<creabim_core::catalogue::ufhmanifold::ManifoldConfig>,
    resize: &mut Option<(ElementId, creabim_core::catalogue::radiators::Heater)>,
    pump: &mut Option<(
        crate::pumpui::PumpRole,
        Option<&'static creabim_services::circpump::CircPump>,
        f64,
        f64,
    )>,
    select: &mut Option<ElementId>,
) {
    use creabim_core::catalogue::ufhmanifold::{Cabinet, Range};
    let t = crate::i18n::tr;
    let num = crate::i18n::num;
    let maker = floorheat::model_maker(model);
    ui.horizontal(|ui| {
        ui.label(t("Range"));
        let auto = Range::for_pipe(&maker);
        egui::ComboBox::from_id_salt("floor.heat.range")
            .width(300.0)
            .selected_text(match s.range {
                Some(r) => r.label().to_string(),
                None => format!("{} ({})", auto.label(), t("by the system board")),
            })
            .show_ui(ui, |ui| {
                if ui
                    .selectable_label(s.range.is_none(), t("By the system board's maker"))
                    .clicked()
                {
                    s.range = None;
                }
                for r in Range::all() {
                    if ui.selectable_label(s.range == Some(r), r.label()).clicked() {
                        s.range = Some(r);
                    }
                }
            });
        ui.label(t("Cabinet"));
        egui::ComboBox::from_id_salt("floor.heat.cabinet")
            .selected_text(t(cabinet_label(s.cabinet)))
            .show_ui(ui, |ui| {
                for c in [Cabinet::Flush, Cabinet::Wall, Cabinet::None] {
                    ui.selectable_value(&mut s.cabinet, c, t(cabinet_label(c)));
                }
            });
        ui.checkbox(&mut s.mixing, t("Mixing set"));
    });
    ui.checkbox(&mut s.regulation, t("Regulation (actuators, thermostats)"));
    let level_name = |id| model.get(id).map_or(String::new(), |l| l.name.clone());
    for m in &d.manifolds {
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.strong(level_name(m.level));
            match m.config.circuits() {
                Some(n) => {
                    ui.label(format!(
                        "{} · {} {} ({} + {})",
                        m.config.name(),
                        n,
                        t("circuits"),
                        m.config.loops,
                        m.config.extra
                    ));
                    if let Some(c) = m.config.cabinet_spec() {
                        ui.weak(format!(
                            "{} {} · {} × {} × {} mm",
                            t("cabinet"),
                            c.code,
                            num(c.width, 0),
                            num(c.height, 0),
                            num(c.depth, 0)
                        ));
                    } else if m.config.cabinet != Cabinet::None {
                        ui.colored_label(
                            ui.visuals().warn_fg_color,
                            t("The maker has no such cabinet for it"),
                        );
                    }
                    // the side its supply and return come in on, as one
                    // faces it (George 2026-11-30)
                    let mut right = s.connect_right.contains(&m.level);
                    egui::ComboBox::from_id_salt(("floor.heat.side", m.level))
                        .selected_text(if right {
                            t("Supply and return on the right")
                        } else {
                            t("Supply and return on the left")
                        })
                        .show_ui(ui, |ui| {
                            ui.selectable_value(
                                &mut right,
                                false,
                                t("Supply and return on the left"),
                            );
                            ui.selectable_value(
                                &mut right,
                                true,
                                t("Supply and return on the right"),
                            );
                        })
                        .response
                        .on_hover_text(t("As one faces the manifold"));
                    if right != s.connect_right.contains(&m.level) {
                        s.connect_right.retain(|l| *l != m.level);
                        if right {
                            s.connect_right.push(m.level);
                        }
                    }
                    let label = if m.element.is_some() {
                        t("Place another")
                    } else {
                        t("Place it")
                    };
                    if ui.button(label).clicked() {
                        *place = Some(m.config.clone());
                    }
                }
                None => {
                    ui.colored_label(
                        ui.visuals().warn_fg_color,
                        format!(
                            "{} {} {}: {}",
                            m.config.needed(),
                            t("circuits"),
                            t("are more than the range makes"),
                            t("split the storey into two manifolds or pick another range")
                        ),
                    );
                }
            }
        });
        // the mixing set's pump group: its manifold's flow against its
        // index circuit (George 2026-12-04)
        if let (true, Some(el)) = (m.config.mixing && m.flow_ls > 0.0, m.element) {
            let role = crate::pumpui::PumpRole::Mixing(el);
            ui.label(format!(
                "{}: Q = {} m³/h, H = {} m",
                t("Mixing set pump"),
                num(m.flow_ls * 3.6, 2),
                num(m.mixing_head_m, 2)
            ));
            let mut go = None;
            crate::pumpui::panel(
                ui,
                model,
                role,
                m.mixing_pump,
                creabim_services::circpump::of(
                    creabim_services::circpump::Duty::Heating,
                    Some(true),
                )
                .collect(),
                m.flow_ls * 3.6,
                m.mixing_head_m,
                select,
                &mut go,
            );
            if go.is_some() {
                *pump = Some((role, m.mixing_pump, m.flow_ls * 3.6, m.mixing_head_m));
            }
        }
        use crate::sheet::{self, Col};
        let cols = [
            Col::text("Pipe for"),
            Col::text("Pipe"),
            Col::text("Code"),
            Col::num("Flow", "l/h"),
            Col::num("v", "m/s"),
            Col::num("R", "Pa/m"),
            Col {
                title: "Insulation",
                unit: "mm",
                num: false,
            },
            Col::num("Length", "m"),
        ];
        // (role, pipe, code, flow l/h, v, R, insulation, length)
        let mut rows: Vec<[String; 8]> = vec![];
        if let Some(p) = &d.pipe {
            let (n, len) = d
                .rooms
                .iter()
                .filter(|x| x.on)
                .filter(|x| {
                    matches!(model.get(x.id).map(|e| &e.kind),
                    Some(creabim_core::ElementKind::Room(r)) if r.level == m.level)
                })
                .fold((0, 0.0), |(n, l), x| (n + x.loops, l + x.pipe_m()));
            rows.push([
                format!("{} ({n})", t("Loops")),
                format!("{} {}", p.name, p.segment),
                p.code.clone(),
                num(
                    (m.flow_ls
                        - m.radiators
                            .iter()
                            .filter_map(|r| r.pipe.as_ref())
                            .map(|p| p.flow_ls)
                            .sum::<f64>())
                        * 3600.0,
                    0,
                ),
                String::new(),
                String::new(),
                "0".into(),
                num(len, 0),
            ]);
        }
        let sized = |role: String, p: &floorheat::SizedPipe, len: String| -> [String; 8] {
            [
                role,
                format!("{} {}", p.pipe.name, p.pipe.segment),
                p.pipe.code.clone(),
                num(p.flow_ls * 3600.0, 0),
                num(p.velocity, 2),
                num(p.r_pa_m, 0),
                // the least by the vyhláška at λ 0,035, the product's least
                // and its tube
                match &p.tube {
                    Some(tb) => format!(
                        "{} · {}: {} × {}{}",
                        num(p.insulation_mm, 0),
                        num(tb.least_mm, 0),
                        tb.inner_mm,
                        tb.wall_mm,
                        if tb.enough { "" } else { " !" }
                    ),
                    None => num(p.insulation_mm, 0),
                },
                len,
            ]
        };
        if let Some(p) = &m.feed {
            rows.push(sized(
                t("From the source to the manifold"),
                p,
                t("as drawn"),
            ));
        }
        for r in &m.radiators {
            let name = model.get(r.id).map_or(String::new(), |e| t(&e.name));
            if let Some(p) = &r.pipe {
                rows.push(sized(
                    format!(
                        "{} {} {} ({} W)",
                        t("Radiator"),
                        r.room,
                        name,
                        num(r.output_w, 0)
                    ),
                    p,
                    num(r.length, 1),
                ));
            }
        }
        sheet::show(
            ui,
            ("floor.heat.pipes", m.level),
            &cols,
            rows.len(),
            |row, i| {
                for c in &rows[i] {
                    row.text(c.clone());
                }
            },
            None,
        );
        ui.label(
            egui::RichText::new(t(
                "Insulation: the least thickness at λ 0.035 W/(m·K) by the pipe's inner diameter (vyhláška MH SR č. 14/2016 Z. z., príloha č. 1; repealed from 1. 1. 2027 by Act 360/2026 Z. z., its thicknesses stay as recommended) · the product's least at its λ at 0 °C (príloha č. 2, α2 = 10 W/(m²·K)): its tube, inner diameter × wall, mm; ! not thick enough even at its thickest.",
            ))
            .small()
            .weak(),
        );
        // each radiator on it against what its room still wants of it:
        // too small, the size that gives it (George 2026-11-28)
        for r in &m.radiators {
            let name = model.get(r.id).map_or(String::new(), |e| t(&e.name));
            let short = r.output_w < r.need_w * 0.98;
            ui.horizontal(|ui| {
                let txt = format!(
                    "{} {} {}: {} {} W, {} {} W",
                    t("Radiator"),
                    r.room,
                    name,
                    t("gives"),
                    num(r.output_w, 0),
                    t("the room wants of it (its share of the loss less the floor's)"),
                    num(r.need_w, 0)
                );
                if short {
                    ui.colored_label(ui.visuals().warn_fg_color, txt);
                } else {
                    ui.label(txt);
                }
                // larger when short, smaller when a smaller one gives it
                match (short, r.suggest) {
                    (_, Some(h)) => {
                        if ui
                            .button(format!("{} {}", t("Change to"), h.label()))
                            .on_hover_text(format!(
                                "{} {} W",
                                t("gives at the radiators' temperatures"),
                                num(
                                    h.output_w(creabim_services::radiators::delta_t(
                                        s.radiator_supply_c,
                                        s.radiator_return_c,
                                        d.rooms
                                            .iter()
                                            .find(|x| x.number == r.room)
                                            .map_or(20.0, |x| x.ti)
                                    )),
                                    0
                                )
                            ))
                            .clicked()
                        {
                            *resize = Some((r.id, h));
                        }
                    }
                    (true, None) => {
                        ui.colored_label(
                            ui.visuals().warn_fg_color,
                            t("none of its kind is large enough: raise the radiators' temperatures or add a radiator"),
                        );
                    }
                    _ => {}
                }
            });
        }
        // the circuits balanced: presetting, flow on the flowmeter
        if !m.circuits.is_empty() {
            let cols = [
                Col::text("Circuit"),
                Col::num("Flow", "l/h"),
                Col::num("Flowmeter", "l/min"),
                Col::num("w", "m/s"),
                Col::num("Δp pipe", "kPa"),
                Col::text("Presetting"),
                Col::num("kv", "m³/h"),
                Col::num("Δp valve", "kPa"),
                Col::num("Δp total", "kPa"),
            ];
            sheet::show(
                ui,
                ("floor.heat.circuits", m.level),
                &cols,
                m.circuits.len(),
                |row, i| {
                    let c = &m.circuits[i];
                    let label = if c.radiator {
                        format!("{} {}", t("Radiator"), c.label)
                    } else {
                        c.label.clone()
                    };
                    if c.index {
                        row.cell(|ui| {
                            ui.strong(format!("{label} ({})", t("index")));
                        });
                    } else {
                        row.text(label);
                    }
                    row.text(num(c.flow_ls * 3600.0, 0));
                    let f = num(c.flow_lmin(), 2);
                    if c.over_flowmeter {
                        row.cell(|ui| {
                            ui.colored_label(ui.visuals().warn_fg_color, f)
                                .on_hover_text(t("More than the flowmeter shows: split the loop"));
                        });
                    } else {
                        row.text(f);
                    }
                    // the velocity in the loop's pipe, or the radiator's
                    let inner = if c.radiator {
                        m.radiators
                            .iter()
                            .find(|r| r.id == c.id)
                            .and_then(|r| r.pipe.as_ref())
                            .map(|p| p.pipe.inner_mm)
                    } else {
                        d.pipe.as_ref().map(|p| p.inner_mm)
                    };
                    match inner.filter(|i| *i > 0.0) {
                        Some(i) => {
                            let a = std::f64::consts::PI * (i / 1000.0).powi(2) / 4.0;
                            row.text(num(c.flow_ls / 1000.0 / a, 2));
                        }
                        None => row.empty(),
                    }
                    row.text(num(c.dp_pipe_kpa, 1));
                    match (c.preset, c.kv) {
                        (Some(p), Some(kv)) => {
                            if c.under {
                                row.cell(|ui| {
                                    ui.colored_label(ui.visuals().warn_fg_color, p)
                                        .on_hover_text(t(
                                            "Even the smallest presetting throttles too little",
                                        ));
                                });
                            } else {
                                row.text(p.to_string());
                            }
                            row.text(num(kv, 3));
                        }
                        _ => {
                            row.text(t("by the flowmeter"));
                            row.empty();
                        }
                    }
                    row.text(num(c.dp_valve_kpa, 1));
                    row.text(num(c.dp_pipe_kpa + c.dp_valve_kpa, 1));
                },
                None,
            );
            ui.weak(if m.config.range.presets().is_empty() {
                t("The maker gives no kv of its valves: every circuit is balanced by setting its flow on the flowmeter (l/min); the manifold's own loss is not counted.")
            } else {
                t("The index circuit (the worst) has its valve wide open; every other valve is preset to take what its pipe does not (kv = Q / √(Δp / 100), the maker's table). Set the flow of every circuit on its flowmeter as well.")
            });
        }
        // the radiators standing on the storey, to feed from the manifold
        let radiators: Vec<&creabim_core::Element> = model
            .iter()
            .filter(
                |e| matches!(&e.kind, creabim_core::ElementKind::Object(o) if o.level == m.level),
            )
            .filter(|e| {
                creabim_core::fixture::family_of(model, e)
                    .is_some_and(creabim_core::fixture::is_heating)
            })
            .collect();
        if !radiators.is_empty() {
            let numbers = floorheat::room_numbers(model, &radiators);
            ui.horizontal_wrapped(|ui| {
                ui.label(t("Radiators fed from the manifold:"));
                for e in radiators {
                    let room = numbers
                        .iter()
                        .find(|x| x.0 == e.id)
                        .map_or(String::new(), |x| x.1.clone());
                    let name = format!("{room} {}", t(&e.name)).trim().to_string();
                    let mut on = s.radiators.contains(&e.id);
                    if ui.checkbox(&mut on, name).changed() {
                        if on {
                            s.radiators.push(e.id);
                        } else {
                            s.radiators.retain(|x| *x != e.id);
                            s.own_outlet.retain(|x| *x != e.id);
                        }
                    }
                    // an outlet of its own only when asked for: the rest
                    // share one (George 2026-11-28)
                    if on {
                        let mut own = s.own_outlet.contains(&e.id);
                        if ui
                            .checkbox(&mut own, t("own outlet"))
                            .on_hover_text(t("Fed from an outlet of its own on the manifold; unticked, it is on the outlet the storey's radiators share, a branch from one to the next."))
                            .changed()
                        {
                            if own {
                                s.own_outlet.push(e.id);
                            } else {
                                s.own_outlet.retain(|x| *x != e.id);
                            }
                        }
                        ui.separator();
                    }
                }
            });
        }
    }
    ui.horizontal(|ui| {
        ui.label(t("Radiators' supply / return"));
        ui.add(
            egui::DragValue::new(&mut s.radiator_supply_c)
                .range(35.0..=90.0)
                .speed(0.5)
                .suffix(" °C"),
        );
        ui.add(
            egui::DragValue::new(&mut s.radiator_return_c)
                .range(25.0..=80.0)
                .speed(0.5)
                .suffix(" °C"),
        );
    });
    ui.horizontal(|ui| {
        ui.label(t("Insulation of the distribution pipes"));
        egui::ComboBox::from_id_salt("floorheat.insulation")
            .selected_text(s.insulation.label())
            .show_ui(ui, |ui| {
                for p in creabim_services::pipeinsul::Product::all() {
                    ui.selectable_value(&mut s.insulation, p, p.label());
                }
            });
    });
    ui.weak(t("Each pipe is its maker's: the loops the system board's (HERZ: plasthliník for underfloor heating, Wavin: PE-RT/EVOH), from the source to the manifold and to the radiators the maker's distribution pipe (HERZ PipeFix, Wavin Tigris K5), sized as the radiators' heating: 0.8 m/s on the main, 0.5 m/s to a radiator, 150 Pa/m. Radiators on the manifold share one of its outlets, a branch from one to the next (an outlet of their own when ticked); their pipes run in the floor's insulation layer, insulated as heating pipes. The way to a radiator: as the crow flies × 1.2 until routes are drawn."));
}

/// The balances (George 2026-11-28): of the whole underfloor heating,
/// the manifolds side by side, and each manifold's.
fn balance_ui(ui: &mut egui::Ui, model: &creabim_core::Model, b: &floorheat::Balance) {
    use crate::sheet::{self, Col};
    let t = crate::i18n::tr;
    let num = crate::i18n::num;
    let lines = |p: &floorheat::Part| -> Vec<(&'static str, String, &'static str)> {
        vec![
            ("Systems used", p.systems.join(", "), ""),
            ("Floor of the rooms with loops", num(p.area_rooms, 2), "m²"),
            ("Floor laid with loops", num(p.area_loops, 2), "m²"),
            (
                "Floor heated by the pipes passing",
                num(p.area_transit, 2),
                "m²",
            ),
            (
                "Heated floor in all",
                num(p.area_loops + p.area_transit, 2),
                "m²",
            ),
            ("Pipe of the loops", num(p.pipe_m, 1), "m"),
            ("Output needed (the rooms' loss)", num(p.need_w, 0), "W"),
            (
                "Output of the underfloor heating",
                num(p.loops_w + p.transit_w, 0),
                "W",
            ),
            ("of it the loops", num(p.loops_w, 0), "W"),
            (
                "of it the pipes passing and the spirals",
                num(p.transit_w, 0),
                "W",
            ),
            (
                "Input the floor takes (upwards and downwards)",
                num(p.input_w, 0),
                "W",
            ),
            ("The worst loop's loss", num(p.dp_max_kpa, 2), "kPa"),
            ("Max. w", num(p.w_max, 2), "m/s"),
            (
                "Flow of the loops",
                format!("{} l/h · {} kg/h", num(p.flow_lh, 0), num(p.flow_kgh, 0)),
                "",
            ),
            ("Water in the loops", num(p.water_l, 1), "l"),
        ]
    };
    let show =
        |ui: &mut egui::Ui, id: (&str, usize), rows: Vec<(&'static str, String, &'static str)>| {
            let cols = [Col::text("Item"), Col::text("Value"), Col::text("Unit")];
            sheet::show(
                ui,
                id,
                &cols,
                rows.len(),
                |row, i| {
                    let (k, v, u) = &rows[i];
                    row.text(t(k));
                    row.text(v.clone());
                    row.text(*u);
                },
                None,
            );
        };
    ui.strong(t("The whole underfloor heating"));
    show(ui, ("floor.heat.bal", 0), lines(&b.all));
    ui.add_space(6.0);
    ui.strong(t("Manifolds"));
    let level = |id| model.get(id).map_or(String::new(), |e| e.name.clone());
    let cols = [
        Col::text("Manifold"),
        Col::num("Outlets made", "pcs"),
        Col::num("Taken", "pcs"),
        Col::num("Temperature drop", "K"),
        Col::num("Max. loss", "kPa"),
        Col::num("Flow", "l/h"),
        Col::num("Flow", "kg/h"),
        Col::num("Velocity", "m/s"),
        Col::text("Medium"),
    ];
    sheet::show(
        ui,
        "floor.heat.bal.m",
        &cols,
        b.manifolds.len(),
        |row, i| {
            let m = &b.manifolds[i];
            row.text(format!("{} · {}", level(m.level), m.name));
            row.text(m.outlets.map_or("–".into(), |n| n.to_string()));
            row.text(m.taken.to_string());
            row.text(num(m.supply_c - m.return_c, 1));
            row.text(num(m.head_kpa, 2));
            row.text(num(m.flow_lh, 0));
            row.text(num(m.flow_kgh, 0));
            row.text(m.feed_w.map_or("–".into(), |w| num(w, 2)));
            row.text(t("Water"));
        },
        None,
    );
    for (k, m) in b.manifolds.iter().enumerate() {
        ui.add_space(6.0);
        ui.strong(format!(
            "{} {} · {}",
            t("Balance of the manifold"),
            level(m.level),
            m.name
        ));
        let mut rows = vec![
            ("Medium", t("Water"), ""),
            ("Supply temperature", num(m.supply_c, 1), "°C"),
            ("Return temperature", num(m.return_c, 1), "°C"),
            (
                "Flow through the manifold",
                format!("{} l/h · {} kg/h", num(m.flow_lh, 0), num(m.flow_kgh, 0)),
                "",
            ),
            ("Input the manifold wants", num(m.input_w, 0), "W"),
            (
                "Pressure the manifold wants (its index circuit, valve wide open)",
                num(m.head_kpa, 2),
                "kPa",
            ),
        ];
        rows.extend(lines(&m.loops));
        show(ui, ("floor.heat.bal", k + 1), rows);
    }
    ui.weak(t("Input: what the floor gives upwards and loses downwards (STN EN 1264-3), with what the pipes passing and the radiators on the manifold give. The water of the source and of the pipes to the manifold is not counted."));
}

fn cabinet_label(c: creabim_core::catalogue::ufhmanifold::Cabinet) -> &'static str {
    use creabim_core::catalogue::ufhmanifold::Cabinet;
    match c {
        Cabinet::Flush => "Under the plaster",
        Cabinet::Wall => "On the wall",
        Cabinet::None => "No cabinet",
    }
}

/// An edge zone's line drawn along the heated field (George 2026-11-28),
/// waiting for how wide the zone is from it and its spacing.
#[derive(Clone, Debug)]
pub struct EdgeDraft {
    line: crate::outline::EdgeLine,
    room: ElementId,
    /// Its width from the edge, m (1 m unless changed).
    width: f64,
    /// Its spacing, mm: one step closer than the room's unless changed.
    spacing_mm: f64,
    /// The spacings the floor's board allows, mm.
    choices: Vec<f64>,
    room_spacing_mm: f64,
    /// Frames it has been shown: the Enter that finished the line does
    /// not also confirm it.
    shown: u32,
}

/// The spacings a room's floor allows, mm, closest first.
fn spacing_choices(model: &creabim_core::Model, r: &creabim_core::Room) -> Vec<f64> {
    let floor = floorheat::floor_build(model, r.level, r.at);
    let mut all: Vec<f64> = floor
        .as_ref()
        .map(|f| f.spec.spacings())
        .unwrap_or_else(|| floorheat::SPACINGS.to_vec())
        .iter()
        .map(|v| v * 1000.0)
        .collect();
    // the board's raster halved, as a nub board lays it
    match floor.as_ref().and_then(|f| f.spec.raster_mm) {
        Some(r) => all.insert(0, r),
        None => {
            if !all.iter().any(|v| (v - 50.0).abs() < 1e-6) {
                all.insert(0, 50.0);
            }
        }
    }
    all.sort_by(f64::total_cmp);
    all.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
    all
}

impl CreaBimApp {
    /// The edge zone just drawn: find its room and ask its width.
    fn take_ufh_edge(&mut self) {
        let Some(line) = crate::outline::take_edge() else {
            return;
        };
        if line.air {
            self.extract_route_drawn(&line);
            return;
        }
        if line.route {
            self.status = match self.commit_ufh_route(&line) {
                Ok(m) => m,
                Err(e) => format!("Couldn't do that: {e}"),
            };
            return;
        }
        let model = self.doc.model();
        let (a, b) = (line.points[0], line.points[1]);
        let mid = (a + b) / 2.0;
        let n = (b - a).normalize_or_zero().perp();
        let found = [mid + n * 0.05, mid - n * 0.05, mid]
            .into_iter()
            .find_map(|p| {
                let id = crate::roomtool::room_at(model, line.level, p)?;
                match model.get(id).map(|e| &e.kind) {
                    Some(ElementKind::Room(r)) if r.ufh.is_some() => Some((id, r.clone())),
                    _ => None,
                }
            });
        let Some((room, r)) = found else {
            self.status = crate::i18n::tr(
                "Draw the edge zone along the edge of a room with underfloor heating.",
            )
            .to_string();
            return;
        };
        let room_mm = r.ufh.as_ref().map_or(150.0, |u| u.spacing * 1000.0);
        let choices = spacing_choices(model, &r);
        // one step closer than the room's, as it is mostly laid
        let spacing_mm = choices
            .iter()
            .rev()
            .find(|v| **v < room_mm - 1e-6)
            .copied()
            .unwrap_or((room_mm - 50.0).max(50.0));
        self.ufh_edge = Some(EdgeDraft {
            line,
            room,
            width: 1.0,
            spacing_mm,
            choices,
            room_spacing_mm: room_mm,
            shown: 0,
        });
    }

    /// The dialog asking an edge zone's width and spacing.
    pub(super) fn ufh_edge_window(&mut self, ctx: &egui::Context) {
        self.take_ufh_edge();
        let Some(mut d) = self.ufh_edge.take() else {
            return;
        };
        let t = crate::i18n::tr;
        let num = crate::i18n::num;
        let mut ok = false;
        let mut cancel = false;
        let keys = d.shown > 1;
        d.shown = d.shown.saturating_add(1);
        let area = self.mat.area.unwrap_or_else(|| ctx.content_rect());
        egui::Window::new(t("Edge zone"))
            .id(egui::Id::new("ufh.edge.dialog"))
            .collapsible(false)
            .resizable(false)
            .default_pos(area.center() - Vec2::new(160.0, 80.0))
            .constrain_to(area)
            .show(ctx, |ui| {
                ui.label(t("How wide is the edge zone from the edge drawn?"));
                egui::Grid::new("ufh.edge.grid")
                    .num_columns(2)
                    .show(ui, |ui| {
                        ui.label(t("Width from the edge"));
                        ui.add(
                            egui::DragValue::new(&mut d.width)
                                .range(0.1..=5.0)
                                .speed(0.05)
                                .fixed_decimals(2)
                                .suffix(" m"),
                        );
                        ui.end_row();
                        ui.label(t("Spacing in the zone"));
                        egui::ComboBox::from_id_salt("ufh.edge.spacing")
                            .width(80.0)
                            .selected_text(format!("{} mm", num(d.spacing_mm, 0)))
                            .show_ui(ui, |ui| {
                                for a in d.choices.clone() {
                                    ui.selectable_value(
                                        &mut d.spacing_mm,
                                        a,
                                        format!("{} mm", num(a, 0)),
                                    );
                                }
                            });
                        ui.end_row();
                    });
                ui.weak(format!(
                    "{} {} mm",
                    t("The room's loops are spaced"),
                    num(d.room_spacing_mm, 0)
                ));
                ui.horizontal(|ui| {
                    if ui.button(t("OK")).clicked()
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
        if cancel {
            self.status = t("Edge zone cancelled.").to_string();
            return;
        }
        if !ok {
            self.ufh_edge = Some(d);
            return;
        }
        self.status = match self.commit_ufh_edge(&d) {
            Ok(m) => m,
            Err(e) => e.to_string(),
        };
    }

    /// Keeps a main route sketched from the storey's manifold on it: the
    /// connecting pipes are laid along it (George 2026-11-28).
    fn commit_ufh_route(
        &mut self,
        line: &crate::outline::EdgeLine,
    ) -> Result<String, creabim_core::ModelError> {
        let model = self.doc.model();
        let start = line.points[0];
        let found = model
            .iter()
            .filter(|e| {
                creabim_core::fixture::family_of(model, e)
                    .is_some_and(creabim_core::fixture::is_manifold)
            })
            .filter_map(|e| match &e.kind {
                ElementKind::Object(ob) if ob.level == line.level => {
                    Some((e.clone(), ob.to_plan(glam::DVec2::ZERO).distance(start)))
                }
                _ => None,
            })
            .min_by(|a, b| a.1.total_cmp(&b.1));
        let Some((before, _)) = found else {
            return Ok(crate::i18n::tr("Place a manifold on the storey first.").to_string());
        };
        let mut after = before.clone();
        if let ElementKind::Object(ob) = &mut after.kind {
            ob.route = line.points.clone();
        }
        let id = before.id;
        self.doc
            .commit(Transaction::new("Main route").replace(before, after))?;
        self.selection.only(id);
        Ok(format!(
            "{} {}",
            crate::i18n::tr("Main route drawn."),
            crate::i18n::tr("The connecting pipes are laid along it. Ctrl+Z to undo.")
        ))
    }

    fn commit_ufh_edge(&mut self, d: &EdgeDraft) -> Result<String, creabim_core::ModelError> {
        let model = self.doc.model();
        let Some(before) = model.get(d.room).cloned() else {
            return Ok(String::new());
        };
        let ElementKind::Room(r) = &before.kind else {
            return Ok(String::new());
        };
        let Some(shape) = creabim_core::room::shape_of(model, r) else {
            return Ok(crate::i18n::tr("The room has no closed outline.").to_string());
        };
        let spacing = d.spacing_mm / 1000.0;
        let zones = creabim_core::underfloor::edge_zones(
            &shape.outline,
            &d.line.points,
            d.line.closed,
            d.width,
            spacing,
        );
        if zones.is_empty() {
            return Ok(crate::i18n::tr("The edge zone lies outside the room.").to_string());
        }
        let mut after = before.clone();
        if let ElementKind::Room(r) = &mut after.kind {
            if let Some(u) = r.ufh.as_mut() {
                u.zones.extend(zones);
            }
        }
        self.doc
            .commit(Transaction::new("Underfloor heating zone").replace(before, after))?;
        self.selection.only(d.room);
        Ok(format!(
            "{} {} m, {} {} mm. {}",
            crate::i18n::tr("Edge zone added:"),
            crate::i18n::num(d.width, 2),
            crate::i18n::tr("its pipes"),
            crate::i18n::num(d.spacing_mm, 0),
            crate::i18n::tr("Change its spacing or switch it off in the Underfloor heating window. Ctrl+Z to undo.")
        ))
    }
}
