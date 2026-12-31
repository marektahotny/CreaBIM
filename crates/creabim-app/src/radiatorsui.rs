//! Radiators ([`creabim_services::radiators`], STN EN 442): a window
//! with every room's radiators sized from its heat loss, less what its
//! underfloor heating gives, and a button that takes a room's radiator
//! to place.

use super::{CreaBimApp, Tool};
use creabim_core::catalogue::radiators::{ranges, Panel};
use creabim_services::radiators::{self};
use eframe::egui::{self, Vec2};

impl CreaBimApp {
    /// `calc:radiators` from the Heating tab: open the window.
    pub(super) fn radiators_action(&mut self, head: &str, arg: &str) -> bool {
        if head != "calc" || arg != "radiators" {
            return false;
        }
        if self.radiators.is_none() {
            // reopened: as it was last written (George 2026-11-27)
            self.radiators = Some(self.saved_settings("radiators").unwrap_or_default());
        }
        true
    }

    /// The window, while it is open.
    pub(super) fn radiators_window(&mut self, ctx: &egui::Context) {
        let Some(mut s) = self.radiators.clone() else {
            return;
        };
        let before = s.clone();
        let t = crate::i18n::tr;
        let num = crate::i18n::num;
        let o = self.heat_opts();
        let floor = self
            .floor_heat
            .clone()
            .or_else(|| self.saved_settings("floorheat"))
            .unwrap_or_default();
        // worked out again only when the model or the settings changed
        let memo = self.memo.get(
            "radiators",
            self.doc.model(),
            (o, s.clone(), floor.clone()),
            || {
                let d = radiators::design(self.doc.model(), &o, &s, &floor);
                let found = creabim_services::calcresults::radiators(&d).with_settings(&s);
                let written = creabim_core::results::is_written(self.doc.model(), &found);
                (d, found, written)
            },
        );
        let (d, found, written) = (&memo.0, &memo.1, memo.2);
        let mut write_now = false;
        let mut open = true;
        let mut select = None;
        let mut place: Option<Panel> = None;
        let mut resize = false;
        let area = self.mat.area.unwrap_or_else(|| ctx.content_rect());
        super::shell::window(t("Radiators"))
            .id(egui::Id::new("radiators"))
            .open(&mut open)
            .default_pos(area.center() - Vec2::new(360.0, 240.0))
            .default_size(crate::app::shell::at_least(Vec2::new(720.0, 480.0)))
            .constrain_to(area)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if super::calcresultsui::write_button(ui, written) {
                        write_now = true;
                    }
                    if ui
                        .button(t("Size the standing radiators"))
                        .on_hover_text(t("Makes every panel radiator standing in a room the size the room needs: what the floor and the towel radiators leave, shared among them. A locked radiator keeps its size and its output is counted."))
                        .clicked()
                    {
                        resize = true;
                    }
                });
                ui.horizontal(|ui| {
                    ui.label(t("Supply temperature"));
                    ui.add(
                        egui::DragValue::new(&mut s.supply_c)
                            .range(35.0..=90.0)
                            .speed(0.5)
                            .suffix(" °C"),
                    );
                    ui.label(t("Return"));
                    ui.add(
                        egui::DragValue::new(&mut s.return_c)
                            .range(25.0..=80.0)
                            .speed(0.5)
                            .suffix(" °C"),
                    );
                    s.return_c = s.return_c.min(s.supply_c - 1.0);
                    // the range: the built-in one and those of the element
                    // library (George 2026-12-06)
                    let range = &ranges()[s.range_index() as usize];
                    if ranges().len() > 1 {
                        ui.label(t("Range"));
                        egui::ComboBox::from_id_salt("radiators.range")
                            .selected_text(format!("{} {}", range.maker, range.name))
                            .show_ui(ui, |ui| {
                                for (i, r) in ranges().iter().enumerate() {
                                    let code = if i == 0 { String::new() } else { r.id.clone() };
                                    ui.selectable_value(
                                        &mut s.range,
                                        code,
                                        format!("{} {}", r.maker, r.name),
                                    )
                                    .on_hover_text(&r.source);
                                }
                            });
                    }
                    let range = &ranges()[s.range_index() as usize];
                    if !range.heights.contains(&s.height) {
                        // the height of the new range nearest to the old
                        if let Some(h) = range.heights.iter().min_by_key(|h| h.abs_diff(s.height)) {
                            s.height = *h;
                        }
                    }
                    ui.label(t("Height"));
                    egui::ComboBox::from_id_salt("radiators.height")
                        .width(70.0)
                        .selected_text(format!("{} cm", s.height / 10))
                        .show_ui(ui, |ui| {
                            for &h in &range.heights {
                                ui.selectable_value(&mut s.height, h, format!("{} cm", h / 10));
                            }
                        });
                    ui.label(t("Longest"));
                    let mut len = s.max_len as f64 / 10.0;
                    ui.add(
                        egui::DragValue::new(&mut len)
                            .range(40.0..=300.0)
                            .speed(10.0)
                            .suffix(" cm"),
                    );
                    s.max_len = (len / 10.0).round() as u32 * 100;
                });
                if d.rooms.is_empty() {
                    ui.label(t("No rooms to calculate: place rooms first."));
                    return;
                }
                ui.label(
                    egui::RichText::new(format!(
                        "{} {} · {} kW · {} kg/h · {} {} kW",
                        d.count,
                        t("radiators"),
                        num(d.output_kw, 2),
                        num(d.flow, 0),
                        t("standing in the model"),
                        num(d.installed_kw, 2),
                    ))
                    .strong(),
                );
                egui::ScrollArea::vertical().show(ui, |ui| {
                    use crate::sheet::{self, Col};
                    let cols = [
                        Col::text("Room"),
                        Col::num("θi", "°C"),
                        Col::num("Φ", "W"),
                        Col::num("Floor", "W"),
                        Col::num("Towel radiators", "W"),
                        Col::num("Needed", "W"),
                        Col::text("Proposal"),
                        Col::num("Output", "W"),
                        Col::num("Flow", "kg/h"),
                        Col::num("Standing", "W"),
                        Col::text(""),
                    ];
                    let sum = |f: fn(&radiators::RoomDesign) -> f64| d.rooms.iter().map(f).sum::<f64>();
                    let total = |row: &mut sheet::Row| {
                        row.text(t("Total"));
                        row.empty();
                        row.text(num(sum(|x| x.phi), 0));
                        row.text(num(sum(|x| x.floor_w), 0));
                        row.text(num(sum(|x| x.towels_w), 0));
                        row.text(num(sum(|x| x.need), 0));
                        row.text(format!("{} {}", d.count, t("radiators")));
                        row.text(num(d.output_kw * 1000.0, 0));
                        row.text(num(d.flow, 0));
                        row.text(num(d.installed_kw * 1000.0, 0));
                    };
                    sheet::show(ui, "radiators.rooms", &cols, d.rooms.len(), |row, i| {
                        let x = &d.rooms[i];
                        let name = format!("{} {}", x.number, x.name);
                        row.cell(|ui| {
                            if ui.link(name.trim()).clicked() {
                                select = Some(x.id);
                            }
                        });
                        row.text(num(x.ti, 0));
                        row.text(num(x.phi, 0));
                        row.text(if x.floor_w > 0.0 { num(x.floor_w, 0) } else { String::new() });
                        row.text(if x.towels_w > 0.0 { num(x.towels_w, 0) } else { String::new() });
                        row.text(num(x.need, 0));
                        row.cell(|ui| match x.panel {
                            Some(p) => {
                                let text = format!("{} × {}", x.count, p.label());
                                if x.ok {
                                    ui.label(text);
                                } else {
                                    ui.colored_label(ui.visuals().warn_fg_color, text)
                                        .on_hover_text(t(
                                            "The radiators allowed do not cover the room's loss: raise the supply temperature, the height or the longest length.",
                                        ));
                                }
                            }
                            None => {
                                ui.weak(t("covered by the floor"));
                            }
                        });
                        row.text(num(x.output, 0));
                        row.text(num(x.flow, 0));
                        row.cell(|ui| {
                            if !x.installed.is_empty() {
                                let text = num(x.installed_w, 0);
                                let list = x
                                    .installed
                                    .iter()
                                    .map(creabim_core::catalogue::radiators::Heater::label)
                                    .collect::<Vec<_>>()
                                    .join(", ");
                                if x.installed_w >= x.need * 0.98 {
                                    ui.label(text).on_hover_text(list);
                                } else {
                                    ui.colored_label(ui.visuals().warn_fg_color, text)
                                        .on_hover_text(list);
                                }
                            }
                        });
                        row.cell(|ui| {
                            if let Some(p) = x.panel {
                                if ui.small_button(t("Place it")).clicked() {
                                    place = Some(p);
                                }
                            }
                        });
                    }, Some(&total));
                    ui.add_space(6.0);
                    ui.weak(t("Panel radiators of the range chosen (KORADO RADIK VK built in, others from the element library), one under each window of the room, the slimmest type that covers its share; outputs and exponents from the maker's tables. Towel radiators KORADO KORALUX LINEAR CLASSIC-M on the same water are counted first."));
                    ui.weak("STN EN 442-1 · STN EN 442-2 · STN EN 12831-1 · STN EN 12828");
                });
            });
        // the temperatures, the height or the longest length changed: the
        // standing radiators take the size the rooms need again, as every
        // calculation follows every change (George 2026-11-29)
        let changed = (s.supply_c, s.return_c, s.height, s.max_len, &s.range)
            != (
                before.supply_c,
                before.return_c,
                before.height,
                before.max_len,
                &before.range,
            );
        if changed && !resize {
            let d = radiators::design(self.doc.model(), &o, &s, &floor);
            let tx = radiators::resize(self.doc.model(), &d, &s);
            if !tx.ops.is_empty() {
                let r = self.doc.commit(tx);
                self.report(
                    r,
                    t("Radiators sized to the rooms; locked ones kept their size."),
                );
            }
        }
        if resize {
            let tx = radiators::resize(self.doc.model(), d, &s);
            if tx.ops.is_empty() {
                self.status = t("The standing radiators already have the size the rooms need.");
            } else {
                let r = self.doc.commit(tx);
                self.report(
                    r,
                    t("Radiators sized to the rooms; locked ones kept their size."),
                );
            }
        }
        if let Some(id) = select {
            self.selection.only(id);
        }
        if let Some(p) = place {
            let unit = p.object();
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
            self.plan.tool = Tool::Object;
            self.park(what);
        }
        if write_now {
            self.write_results_said(found.clone());
        }
        if !open {
            self.memo.forget("radiators");
        }
        self.radiators = if open { Some(s) } else { None };
    }
}
