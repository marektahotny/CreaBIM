//! Ventilation with heat recovery designed in one step
//! ([`creabim_services::recuperation`]): the window shows what every
//! room gets, the unit, the ducts' pressure loss and the transfer under
//! the doors; a room is switched to its own wall units here; "Place in
//! the model" draws the unit, boxes, ducts and plate valves (replacing
//! what it drew before), and the bill with prices is read back from the
//! model, so hand edits are priced as drawn.

use super::CreaBimApp;
use creabim_core::{ElementKind, Transaction};
use creabim_services::recuperation::{self as rec, Opts, Role, Route};
use eframe::egui::{self, Vec2};

impl CreaBimApp {
    /// `calc:recuperation` from the Ventilation tab: open the window.
    pub(super) fn recuperation_action(&mut self, head: &str, arg: &str) -> bool {
        if head != "calc" || arg != "recuperation" {
            return false;
        }
        if self.recuperation.is_none() {
            // opened again: what the project keeps (George 2026-11-27)
            let kept = rec::kept(self.doc.model()).map(|k| k.opts);
            self.recuperation = Some(kept.unwrap_or_else(|| Opts {
                // rooms marked for room units and no central unit yet:
                // room units only (dev shots: CREABIM_SHOT_RECUP_ROOMONLY)
                central: std::env::var_os("CREABIM_SHOT_RECUP_ROOMONLY").is_none()
                    && rec::wants_central(self.doc.model()),
                ..Opts::default()
            }));
            if std::env::var_os("CREABIM_SHOT_RECUP_HUMID").is_some() {
                if let Some(o) = &mut self.recuperation {
                    o.humid.kind = creabim_services::humidifier::Kind::Steam;
                }
            }
            if let Ok(k) = std::env::var("CREABIM_SHOT_RECUP_HEATER") {
                if let Some(o) = &mut self.recuperation {
                    o.heater.kind = match k.as_str() {
                        "water" => creabim_services::airheater::Kind::Water,
                        _ => creabim_services::airheater::Kind::Electric,
                    };
                }
            }
        }
        true
    }

    /// The window, while it is open.
    pub(super) fn recuperation_window(&mut self, ctx: &egui::Context) {
        let Some(mut o) = self.recuperation.clone() else {
            return;
        };
        let t = crate::i18n::tr;
        let num = crate::i18n::num;
        let ho = self.heat_opts();
        // the heater's target and water: the duct sizing's supply air
        // temperature and the heat source's flow, set in their windows
        let limits = self.duct_limits();
        let ti = creabim_core::roomtype::RoomType::of("Obývacia izba", "")
            .needs()
            .temp;
        o.t_supply = Some(limits.insul.t_supply.unwrap_or(ti));
        o.t_flow = self.heat_flow_temp();
        // worked out again only when the model or the options changed
        let memo = self
            .memo
            .get("recuperation", self.doc.model(), (ho, o.clone()), || {
                let model = self.doc.model();
                let d = rec::design(model, &ho, &o);
                let bill = rec::bill_with(
                    model,
                    d.heater.as_ref().map(|h| h.code),
                    d.humid.as_ref().map(|h| h.code),
                );
                let set = rec::result_set(model, &d, &o);
                (d, bill, set)
            });
        let (d, bill, set) = (&memo.0, &memo.1, &memo.2);
        let written = self.is_written(set);
        let mut write_now = false;
        let cat = rec::catalogue();
        let mut open = true;
        let mut select = None;
        let mut toggle: Option<creabim_core::ElementId> = None;
        let mut place = false;
        let area = self.mat.area.unwrap_or_else(|| ctx.content_rect());
        super::shell::window(t("Heat recovery ventilation"))
            .id(egui::Id::new("vzt.recuperation"))
            .open(&mut open)
            .default_pos(area.center() - Vec2::new(380.0, 300.0))
            .default_size(crate::app::shell::at_least(Vec2::new(760.0, 680.0)))
            .constrain_to(area)
            .show(ctx, |ui| {
                if super::calcresultsui::write_button(ui, written) {
                    write_now = true;
                }
                ui.checkbox(&mut o.central, t("Central unit for the rooms not marked for room units"))
                    .on_hover_text(t("Off: room units only, in the rooms ticked in the column Decentral; the other rooms are aired by their windows."));
                ui.horizontal_wrapped(|ui| {
                    ui.label(t("Ducts laid"));
                    ui.selectable_value(&mut o.route, Route::Split, t("supply in the floor, extract above the ceiling"));
                    ui.selectable_value(&mut o.route, Route::Floor, t("in the floor"));
                    ui.selectable_value(&mut o.route, Route::Ceiling, t("above the ceiling"));
                });
                ui.horizontal_wrapped(|ui| {
                    ui.label(t("Over the top storey's ceiling, under the cold attic"));
                    ui.selectable_value(&mut o.attic, rec::Attic::InCeiling, t("in the ceiling's insulation, on its vapour barrier"))
                        .on_hover_text(t("The ducts lie in the warm part of the ceiling's build-up; the duct sizing checks the air at the temperature the build-up gives round them."));
                    ui.selectable_value(&mut o.attic, rec::Attic::Wrapped, t("over the insulation, wrapped in the mat"));
                    ui.separator();
                    ui.label(t("Unit"));
                    ui.selectable_value(&mut o.series, "Pro-V".to_string(), t("at a wall (Pro-V)"));
                    ui.selectable_value(&mut o.series, "Pro".to_string(), t("under the ceiling (Pro)"));
                    ui.selectable_value(&mut o.series, "Easy2".to_string(), t("under the ceiling, compact (Easy2)"));
                    ui.selectable_value(&mut o.series, "Slim".to_string(), t("at a wall, slim (Slim)"));
                });
                ui.horizontal_wrapped(|ui| {
                    ui.label(t("Most air in one duct Ø75"));
                    ui.add(
                        egui::DragValue::new(&mut o.per_duct)
                            .range(10.0..=50.0)
                            .speed(1.0)
                            .suffix(" m³/h"),
                    );
                    ui.label(t("runs into one valve"));
                    ui.add(egui::DragValue::new(&mut o.runs_per_valve).range(1..=2));
                    ui.label(t("Persons"));
                    ui.add(egui::DragValue::new(&mut o.persons).range(1..=20))
                        .on_hover_text(t("STN 73 4301 čl. 4.2.2.2: at least 15 m³/h of fresh air a person present, and 0.5 air changes an hour of the dwelling."));
                    ui.label(t("unit run at most at"));
                    let mut pc = o.use_of_unit * 100.0;
                    if ui
                        .add(egui::DragValue::new(&mut pc).range(40.0..=100.0).suffix(" %"))
                        .changed()
                    {
                        o.use_of_unit = pc / 100.0;
                    }
                    ui.label(t("Room unit"));
                    egui::ComboBox::from_id_salt("vzt.rec.roomunit")
                        .selected_text(
                            cat.room_units
                                .get(o.room_unit)
                                .map_or(String::new(), |u| u.name.clone()),
                        )
                        .show_ui(ui, |ui| {
                            for (i, u) in cat.room_units.iter().enumerate() {
                                ui.selectable_value(&mut o.room_unit, i, &u.name)
                                    .on_hover_text(&u.note);
                            }
                        });
                });
                ui.separator();
                let unit = d.unit.map(|i| &cat.units[i]);
                ui.label(
                    egui::RichText::new(format!(
                        "{}: {} · {} {} m³/h ({} {} · {} {} m³/h)",
                        t("Unit"),
                        unit.map_or("–".to_string(), |u| u.name.clone()),
                        t("balanced flow"),
                        num(d.flow + 0.0, 0),
                        t("supply needed"),
                        num(d.need_supply, 0),
                        t("extract needed"),
                        num(d.need_extract, 0),
                    ))
                    .strong(),
                );
                if d.need_norm > 0.0 {
                    ui.label(format!(
                        "{}: max(0,5 1/h × {} m³ = {} m³/h; 15 m³/h × {} = {} m³/h) = {} m³/h",
                        t("STN 73 4301 čl. 4.2.2.2 least fresh air"),
                        num(d.volume, 0),
                        num(0.5 * d.volume, 0),
                        o.persons,
                        15 * o.persons,
                        num(d.need_norm, 0),
                    ));
                }
                if !d.branches.is_empty() {
                    ui.label(format!(
                        "{}: {} {} Pa · {} {} Pa · {} {} · GP Ø75 {} m",
                        t("Pressure loss of the ducts"),
                        t("supply"),
                        num(d.dp_supply, 0),
                        t("extract"),
                        num(d.dp_extract, 0),
                        t("ducts"),
                        d.branches.len(),
                        num(d.branches.iter().map(|b| b.length).sum::<f64>(), 1),
                    ));
                }
                // the unit's duty point on its fan curve (George 2026-12-15)
                if let Some(duty) = d.duty {
                    let text = format!(
                        "{}: {} m³/h · {} {} Pa · {} {} Pa · {}",
                        t("Unit duty point"),
                        num(duty.flow, 0),
                        t("ducts need"),
                        num(duty.need, 0),
                        t("fan curve gives"),
                        num(duty.reserve, 0),
                        t(if duty.ok() { "complies" } else { "does not comply" }),
                    );
                    if duty.ok() {
                        ui.label(format!("✔ {text}"));
                    } else {
                        ui.colored_label(ui.visuals().error_fg_color, format!("✘ {text}"));
                    }
                }
                if o.central {
                    heater_ui(ui, &mut o, d, unit.and_then(|u| u.efficiency).is_some());
                }
                egui::ScrollArea::vertical().show(ui, |ui| {
                    use crate::sheet::{self, Col};
                    let cols = [
                        Col::text("Room"),
                        Col::text("Air"),
                        Col::num("Needed", "m³/h"),
                        Col::num("Designed", "m³/h"),
                        Col::num("Ducts Ø75", "pcs"),
                        Col::num("Terminals", "pcs"),
                        Col::text("Decentral"),
                    ];
                    let total = |row: &mut sheet::Row| {
                        // per side: supply and extract are separate sums
                        let side = |role: Role, f: &dyn Fn(&rec::RoomAir) -> f64| -> f64 {
                            d.rooms.iter().filter(|r| r.role == role).map(f).sum::<f64>() + 0.0
                        };
                        row.text(t("Total supply / extract"));
                        row.empty();
                        row.text(format!(
                            "{} / {}",
                            num(side(Role::Supply, &|r| r.need), 0),
                            num(side(Role::Extract, &|r| r.need), 0)
                        ));
                        row.text(format!(
                            "{} / {}",
                            num(side(Role::Supply, &|r| r.design), 0),
                            num(side(Role::Extract, &|r| r.design), 0)
                        ));
                        row.text(d.rooms.iter().map(|r| r.ducts as usize).sum::<usize>().to_string());
                        row.text(d.rooms.iter().map(|r| r.terminals.len()).sum::<usize>().to_string());
                    };
                    sheet::show(ui, "vzt.rec.rooms", &cols, d.rooms.len(), |row, i| {
                        let r = &d.rooms[i];
                        let name = format!("{} {}", r.number, r.name);
                        row.cell(|ui| {
                            if ui.link(name.trim()).clicked() {
                                select = Some(r.id);
                            }
                        });
                        row.text(t(match r.role {
                            Role::Supply => "supply",
                            Role::Extract => "extract",
                            Role::Transfer => "transfer",
                            Role::Decentral => "room units",
                            Role::Out => "left out",
                        }));
                        row.text(num(r.need, 0));
                        row.text(num(r.design, 0));
                        row.text(r.ducts.to_string());
                        row.text(r.terminals.len().to_string());
                        row.cell(|ui| {
                            if r.role != Role::Out {
                                let mut on = r.role == Role::Decentral;
                                if ui.checkbox(&mut on, "").changed() {
                                    toggle = Some(r.id);
                                }
                            }
                        });
                    }, Some(&total));
                    if !d.room_units.is_empty() {
                        ui.add_space(4.0);
                        if let Some(ru) = cat.room_units.get(o.room_unit) {
                            for r in &d.room_units {
                                let room = &d.rooms[r.room];
                                ui.label(format!(
                                    "{} {}: {} × {} ({} {} m³/h)",
                                    room.number,
                                    room.name,
                                    r.places.len(),
                                    ru.name,
                                    t("with heat recovery up to"),
                                    num(ru.q_hr * r.places.len() as f64, 0)
                                ));
                            }
                        }
                    }
                    ui.add_space(6.0);
                    egui::CollapsingHeader::new(t("Ducts: length, velocity, pressure loss, throttling"))
                        .id_salt("vzt.rec.branches")
                        .show(ui, |ui| {
                            let cols = [
                                Col::text("Room"),
                                Col::text("Air"),
                                Col::num("L", "m"),
                                Col::num("Flow", "m³/h"),
                                Col::num("v", "m/s"),
                                Col::num("Δp", "Pa"),
                                Col::num("Throttle", "Pa"),
                            ];
                            let total = |row: &mut sheet::Row| {
                                row.text(t("Total"));
                                row.empty();
                                row.text(num(d.branches.iter().map(|b| b.length).sum::<f64>(), 1));
                            };
                            sheet::show(ui, "vzt.rec.br", &cols, d.branches.len(), |row, i| {
                                let b = &d.branches[i];
                                let r = &d.rooms[b.room];
                                row.text(format!("{} {}", r.number, r.name));
                                row.text(t(if b.supply { "supply" } else { "extract" }));
                                row.text(num(b.length, 1));
                                row.text(num(b.flow, 1));
                                row.text(num(b.velocity, 2));
                                row.text(num(b.dp, 1));
                                row.text(num(b.throttle, 1));
                            }, Some(&total));
                        });
                    if !d.transfers.is_empty() {
                        egui::CollapsingHeader::new(t("Transfer air under the doors"))
                            .id_salt("vzt.rec.transfer")
                            .show(ui, |ui| {
                                for tr in &d.transfers {
                                    let name = self
                                        .doc
                                        .model()
                                        .get(tr.door)
                                        .map(|e| e.mark.clone().unwrap_or_else(|| e.name.clone()))
                                        .unwrap_or_default();
                                    if ui
                                        .link(format!(
                                            "{name}: {} m³/h · {} {} mm",
                                            num(tr.flow, 0),
                                            t("undercut"),
                                            num(tr.gap_mm, 0)
                                        ))
                                        .clicked()
                                    {
                                        select = Some(tr.door);
                                    }
                                }
                                ui.weak(format!(
                                    "{} {} m/s",
                                    t("Undercut for an air speed of"),
                                    num(o.transfer_v, 1)
                                ));
                            });
                    }
                    if !d.noise.is_empty() {
                        egui::CollapsingHeader::new(t("Noise in the rooms (night limit governs)"))
                            .id_salt("vzt.rec.noise")
                            .default_open(true)
                            .show(ui, |ui| {
                                let cols = [
                                    Col::text("Room"),
                                    Col::text("Category"),
                                    Col::num("LAmax,p day / evening / night", "dB"),
                                    Col::num("Sound level", "dB(A)"),
                                    Col::text(""),
                                ];
                                sheet::show(ui, "vzt.rec.noiseg", &cols, d.noise.len(), |row, i| {
                                    let n = &d.noise[i];
                                    let r = &d.rooms[n.room];
                                    row.text(format!("{} {}", r.number, r.name));
                                    row.text(n.category.to_string());
                                    row.text(format!(
                                        "{} / {} / {}",
                                        num(n.limits[0], 0),
                                        num(n.limits[1], 0),
                                        num(n.limits[2], 0)
                                    ));
                                    row.text(n.level.map_or("–".into(), |l| num(l, 0)));
                                    row.cell(|ui| {
                                        match n.ok {
                                            Some(true) => ui.label(format!("✔ {}", n.note)),
                                            Some(false) => ui.colored_label(
                                                ui.visuals().error_fg_color,
                                                format!("✘ {}", n.note),
                                            ),
                                            None => ui.colored_label(ui.visuals().warn_fg_color, &n.note),
                                        };
                                    });
                                }, None);
                                ui.weak(rec::NOISE_SOURCE);
                            });
                    }
                    for w in &d.warnings {
                        ui.colored_label(ui.visuals().warn_fg_color, w);
                    }
                    ui.add_space(6.0);
                    if ui
                        .button(t("Place in the model"))
                        .on_hover_text(t("Draws the unit, the distribution boxes, the flexible ducts with their plate valves and the room units; what an earlier design drew is replaced, anything drawn by hand stays. Edit them afterwards as any duct or object."))
                        .clicked()
                    {
                        place = true;
                    }
                    ui.add_space(6.0);
                    egui::CollapsingHeader::new(t("Take-off VZT – recuperation (as drawn)"))
                        .id_salt("vzt.rec.bill")
                        .default_open(true)
                        .show(ui, |ui| {
                            if bill.lines.is_empty() {
                                ui.weak(t("Nothing placed yet."));
                                return;
                            }
                            egui::Grid::new("vzt.rec.billg").striped(true).show(ui, |ui| {
                                for h in ["Group", "Item", "Qty", "Unit of measure", "€/unit", "€"] {
                                    ui.strong(t(h));
                                }
                                ui.end_row();
                                for l in &bill.lines {
                                    ui.label(l.group);
                                    ui.label(&l.name).on_hover_text(&l.source);
                                    ui.label(num(l.qty, if l.qty.fract() == 0.0 { 0 } else { 1 }));
                                    ui.label(&l.unit);
                                    match (l.price, l.total()) {
                                        (Some(p), Some(s)) => {
                                            ui.label(num(p, 2));
                                            ui.label(num(s, 2));
                                        }
                                        _ => {
                                            ui.colored_label(ui.visuals().warn_fg_color, t("on request"));
                                            ui.label("");
                                        }
                                    }
                                    ui.end_row();
                                }
                            });
                            ui.label(
                                egui::RichText::new(format!(
                                    "{} {} € · {} {} € · {} {} €",
                                    t("Without VAT"),
                                    num(bill.net, 2),
                                    t("VAT"),
                                    num(bill.vat, 2),
                                    t("with VAT"),
                                    num(bill.gross, 2)
                                ))
                                .strong(),
                            );
                            if bill.unpriced > 0 {
                                ui.colored_label(
                                    ui.visuals().warn_fg_color,
                                    format!("{}: {}", t("Items without a price (not in the total)"), bill.unpriced),
                                );
                            }
                            ui.weak(&cat.note);
                        });
                });
            });
        // for checking by eye: placed once the window is up
        if std::env::var("CREABIM_SHOT_RECUP_PLACE").is_ok() && ctx.cumulative_frame_nr() == 6 {
            place = true;
        }
        if let Some(id) = select {
            self.selection.only(id);
        }
        if let Some(id) = toggle {
            if let Some(before) = self.doc.model().get(id).cloned() {
                let mut after = before.clone();
                if let ElementKind::Room(r) = &mut after.kind {
                    r.decentral_hrv = !r.decentral_hrv;
                }
                if let Err(e) = self
                    .doc
                    .commit(Transaction::new("Decentral recuperation").replace(before, after))
                {
                    self.status = format!("Couldn't do that: {e}");
                }
            }
        }
        if write_now {
            self.write_results(set.clone());
        }
        if place {
            let mut ok = true;
            for c in rec::objects(d, &o) {
                let (tx, _) = creabim_core::objects::add_to_model(self.doc.model(), &c);
                if let Err(e) = self.doc.commit(tx) {
                    self.status = format!("Couldn't do that: {e}");
                    ok = false;
                }
            }
            if ok {
                let tx = rec::apply(self.doc.model(), d, &o);
                match self.doc.commit(tx) {
                    Ok(_) => {
                        // the settings and the heater go with what was placed
                        let set = rec::result_set(self.doc.model(), d, &o);
                        self.write_results(set);
                        self.status = format!(
                            "{}: {} {} · {} m³/h",
                            t("Recuperation placed"),
                            d.branches.len(),
                            t("ducts"),
                            num(d.flow + 0.0, 0)
                        )
                    }
                    Err(e) => self.status = format!("Couldn't do that: {e}"),
                }
            }
        }
        let open = open
            && !(place && std::env::var("CREABIM_SHOT_RECUP_PLACE").is_ok_and(|v| v == "close"));
        if !open {
            self.memo.forget("recuperation");
        }
        self.recuperation = if open { Some(o) } else { None };
    }
}

/// The heater after the unit (George 2026-12-17: water from the heat
/// source or electric): its kind, the unit's efficiency where the
/// catalogue has none, the water's temperature, and what it comes to.
fn heater_ui(ui: &mut egui::Ui, o: &mut Opts, d: &rec::Design, unit_has_eta: bool) {
    // the window scrolls sideways too: kept to what is seen of it
    let seen = (ui.clip_rect().right() - ui.min_rect().left() - 12.0).max(320.0);
    ui.scope(|ui| {
        ui.set_max_width(seen);
        heater_rows(ui, o, d, unit_has_eta);
        humid_rows(ui, o, d);
    });
}

/// The steam humidifier (George 2026-12-17): on or off, the rooms'
/// humidity, and what it comes to.
fn humid_rows(ui: &mut egui::Ui, o: &mut Opts, d: &rec::Design) {
    use creabim_services::humidifier::{self, Kind};
    let t = crate::i18n::tr;
    let num = crate::i18n::num;
    let warn = |ui: &mut egui::Ui, text: &str| {
        let c = ui.visuals().warn_fg_color;
        ui.add(egui::Label::new(egui::RichText::new(text).color(c)).wrap());
    };
    ui.horizontal_wrapped(|ui| {
        ui.label(t("Humidification"));
        ui.selectable_value(&mut o.humid.kind, Kind::None, t("none"));
        ui.selectable_value(&mut o.humid.kind, Kind::Steam, t("electrode steam humidifier"));
        if o.humid.kind == Kind::None {
            return;
        }
        ui.separator();
        ui.label(t("relative humidity in the rooms"));
        let shown = o.humid.phi.or(d.humid.as_ref().map(|h| h.phi));
        let mut phi = shown.unwrap_or(0.0);
        if ui
            .add(
                egui::DragValue::new(&mut phi)
                    .range(0.0..=100.0)
                    .speed(0.5)
                    .custom_formatter(|v, _| crate::i18n::num(v, if v.fract() == 0.0 { 0 } else { 1 }))
                    .custom_parser(|s| s.trim().replace(',', ".").parse().ok())
                    .suffix(" %"),
            )
            .on_hover_text(t("Set as φi of STN 73 0540-2 čl. 6.1.3 unless changed here; STN 73 0540-3 čl. 4.2.1 allows 30 to 70 % in ordinary rooms."))
            .changed()
        {
            o.humid.phi = (phi > 0.0).then_some(phi);
        }
        if o.humid.phi.is_none() {
            ui.weak("(STN 73 0540-2)");
        } else if ui
            .small_button("↺")
            .on_hover_text(t("Take φi of STN 73 0540-2"))
            .clicked()
        {
            o.humid.phi = None;
        }
    });
    let Some(h) = &d.humid else {
        if o.humid.kind != Kind::None {
            for w in d.warnings.iter().filter(|w| w.starts_with("Zvlhčovanie")) {
                warn(ui, w);
            }
        }
        return;
    };
    let name = humidifier::by_code(h.code).map_or(String::new(), |x| x.generic());
    if h.ok {
        ui.label(egui::RichText::new(format!("✔ {name}")).strong());
    } else {
        ui.colored_label(ui.visuals().error_fg_color, format!("✘ {name}"));
    }
    let mut text = format!(
        "{} {} °C, p = {} Pa, x = {} g/kg · {} {} °C, {} %, x = {} g/kg · {} {} kg/h",
        t("outdoor air"),
        num(h.te, 0),
        num(h.p_e, 0),
        num(h.x_e, 2),
        t("supply air"),
        num(h.ti, 1),
        num(h.phi, 0),
        num(h.x_i, 2),
        t("steam needed"),
        num(h.need, 2),
    );
    if let Some((dn, l)) = h.distributor {
        text += &format!(
            " · {} DN {} L = {} mm",
            t("steam distributor"),
            num(dn, 0),
            num(l, 0)
        );
    }
    ui.add(egui::Label::new(text).wrap());
    for n in &h.notes {
        warn(ui, n);
    }
}

fn heater_rows(ui: &mut egui::Ui, o: &mut Opts, d: &rec::Design, unit_has_eta: bool) {
    use creabim_services::airheater::{self, Kind};
    let t = crate::i18n::tr;
    let num = crate::i18n::num;
    let warn = |ui: &mut egui::Ui, text: &str| {
        let c = ui.visuals().warn_fg_color;
        ui.add(egui::Label::new(egui::RichText::new(text).color(c)).wrap());
    };
    ui.horizontal_wrapped(|ui| {
        ui.label(t("Heater after the unit"));
        ui.selectable_value(&mut o.heater.kind, Kind::None, t("none"));
        ui.selectable_value(&mut o.heater.kind, Kind::Water, t("hot water from the heat source"));
        ui.selectable_value(&mut o.heater.kind, Kind::Electric, t("electric"));
        if o.heater.kind == Kind::None {
            return;
        }
        ui.separator();
        ui.label(t("Heat recovery efficiency"));
        let mut e = o.heater.efficiency.unwrap_or(0.0);
        let r = ui
            .add(
                egui::DragValue::new(&mut e)
                    .range(0.0..=100.0)
                    .speed(0.5)
                    .custom_formatter(|v, _| crate::i18n::num(v, if v.fract() == 0.0 { 0 } else { 1 }))
                    .custom_parser(|s| s.trim().replace(',', ".").parse().ok())
                    .suffix(" %"),
            )
            .on_hover_text(t(if unit_has_eta {
                "The unit's temperature efficiency on the supply side; 0: the catalogue's."
            } else {
                "The unit's temperature efficiency on the supply side, from its technical sheet: the catalogue has none."
            }));
        if r.changed() {
            o.heater.efficiency = (e > 0.0).then_some(e);
        }
        if o.heater.kind == Kind::Water {
            ui.label(t("water"));
            let from_source = o.heater.t_water.is_none();
            let mut tw = o
                .heater
                .t_water
                .or(o.t_flow)
                .unwrap_or(creabim_services::hpsizing::HpInput::default().t_flow);
            if ui
                .add(
                    egui::DragValue::new(&mut tw)
                        .range(20.0..=90.0)
                        .speed(0.5)
                        .custom_formatter(|v, _| crate::i18n::num(v, if v.fract() == 0.0 { 0 } else { 1 }))
                        .custom_parser(|s| s.trim().replace(',', ".").parse().ok())
                        .suffix(" °C"),
                )
                .on_hover_text(t("The heating water's flow temperature at the heater; set as the heat source's flow unless changed here."))
                .changed()
            {
                o.heater.t_water = Some(tw);
            }
            if from_source {
                ui.weak(t("(heat source)"));
            } else if ui
                .small_button("↺")
                .on_hover_text(t("Take the heat source's flow temperature"))
                .clicked()
            {
                o.heater.t_water = None;
            }
        }
        ui.separator();
        ui.label(format!(
            "{} {} °C",
            t("supply air"),
            num(o.t_supply.unwrap_or(f64::NAN), 1)
        ))
        .on_hover_text(t("The supply air's temperature is set in the window Duct sizing (Supply air from the unit)."));
    });
    let Some(h) = &d.heater else {
        for w in d.warnings.iter().filter(|w| w.starts_with("Ohrievač")) {
            warn(ui, w);
        }
        return;
    };
    let name = airheater::by_code(h.code).map_or(String::new(), |x| x.generic());
    if h.ok {
        ui.label(egui::RichText::new(format!("✔ {name}")).strong());
    } else {
        ui.colored_label(ui.visuals().error_fg_color, format!("✘ {name}"));
    }
    let mut text = format!(
        "{} {} °C, {} {} °C · {} {} W · {} {} W · {} {}",
        t("air after the exchanger"),
        num(h.t_in, 1),
        t("heated to"),
        num(h.t_target, 1),
        t("needs"),
        num(h.need, 0),
        t(if h.kind == Kind::Electric {
            "power"
        } else {
            "gives"
        }),
        num(h.power, 0),
        t("air side loss"),
        h.air_dp
            .map_or(t("not given").to_string(), |p| format!("{} Pa", num(p, 0)))
    );
    if let (Some(w), Some(tout), Some(dp)) = (h.water_ls, h.t_water_out, h.water_dp) {
        text += &format!(
            " · {} {} l/s, {}/{} °C, {} kPa",
            t("water"),
            num(w, 3),
            num(h.t_water, 0),
            num(tout, 1),
            num(dp, 1)
        );
    }
    ui.add(egui::Label::new(text).wrap());
    for n in &h.notes {
        warn(ui, n);
    }
}
