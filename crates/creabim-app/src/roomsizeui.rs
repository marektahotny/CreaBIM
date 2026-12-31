//! The least sizes of a dwelling's rooms (STN 73 4301, chapter 8;
//! [`creabim_geom::roomsize`]): the window with every room's area, plan
//! dimensions and clear height, what does not comply and what is below
//! the norm's advice, the rows showing the element.

use super::CreaBimApp;
use crate::i18n::{num, tr as t};
use crate::sheet::{self, Col};
use creabim_core::{results, ElementId};
use creabim_geom::roomsize::{self, Check, Kind, RoomSize, Rules, Setup};
use eframe::egui::{self, Vec2};

/// A measure as the window writes it.
fn value(kind: Kind, v: f64) -> String {
    match kind {
        Kind::Length => format!("{} mm", num((v * 1000.0).round(), 0)),
        Kind::Area => format!("{} m²", num(v, 2)),
        Kind::Volume => format!("{} m³", num(v, 1)),
        Kind::Share => format!("{} %", num(v * 100.0, 0)),
        Kind::YesNo => t(if v > 0.5 { "yes" } else { "no" }),
    }
}

/// What the norm asks: "≥ 800 mm".
fn need(c: &Check) -> String {
    let v = value(c.what.kind(), c.need);
    match c.what.kind() {
        Kind::YesNo => v,
        _ if c.what.is_most() => format!("≤ {v}"),
        _ => format!("≥ {v}"),
    }
}

impl CreaBimApp {
    /// `roomsize:check` from Manage › Model checks: open the window with
    /// the settings last written.
    pub(super) fn room_size_action(&mut self, head: &str, arg: &str) -> bool {
        if head != "roomsize" || arg != "check" {
            return false;
        }
        if self.room_size.is_none() {
            self.room_size = Some(self.saved_settings(roomsize::CALC).unwrap_or_default());
        }
        true
    }

    /// The window, while it is open.
    pub(super) fn room_size_window(&mut self, ctx: &egui::Context) {
        let Some(mut st) = self.room_size.clone() else {
            return;
        };
        let model = self.doc.model();
        // worked out again only when the model or a setting changed
        let memo = self.memo.get("roomsize", model, st.clone(), || {
            let tables = creabim_core::room::project_tables(model);
            let rules = Rules::read(&tables)?;
            let scene = creabim_geom::scene::shared_scene(model);
            let rooms = roomsize::check(model, &scene, &rules, &st);
            let set = roomsize::results(&rooms, &st);
            let written = results::is_written(model, &set);
            Some((rooms, set, written))
        });
        let room_name = |id: ElementId| match model.get(id).map(|e| (&e.name, &e.kind)) {
            Some((n, creabim_core::ElementKind::Room(r))) => {
                format!("{} {n}", r.number).trim().to_string()
            }
            _ => String::new(),
        };
        let mut open = true;
        let mut show: Option<ElementId> = None;
        let mut write_now = false;
        let area = self.mat.area.unwrap_or_else(|| ctx.content_rect());
        super::shell::window(t("Room sizes (STN 73 4301)"))
            .id(egui::Id::new("roomsize.check"))
            .open(&mut open)
            .default_pos(area.center() - Vec2::new(430.0, 300.0))
            .default_size(crate::app::shell::at_least(Vec2::new(860.0, 600.0)))
            .constrain_to(area)
            .show(ctx, |ui| {
                let Some((rooms, _, written)) = &*memo else {
                    ui.label(t("The table of STN 73 4301 for room sizes is not read yet: read the folder of your tables in Manage › Norm tables."));
                    return;
                };
                ui.horizontal_wrapped(|ui| {
                    ui.label(t("Building"));
                    ui.selectable_value(&mut st.alteration, false, t("New building"));
                    ui.selectable_value(&mut st.alteration, true, t("Alteration of a building"))
                        .on_hover_text(t("Doorways to living rooms may stay narrower, the entrance door too (STN 73 4301, 8.3.10, 8.4.2)"));
                });
                ui.separator();
                if rooms.is_empty() {
                    ui.weak(t("No room of a dwelling in the model: place rooms and set their types (living room, bedroom, kitchen, corridor, WC…)."));
                    return;
                }
                if super::calcresultsui::write_button(ui, *written) {
                    write_now = true;
                }
                egui::ScrollArea::vertical().show(ui, |ui| {
                    sheet::section(ui, "roomsize.rooms", t("Rooms"), |ui| {
                        rooms_table(ui, rooms, &mut st, &room_name, &mut show);
                    });
                    let list = |f: &dyn Fn(&Check) -> bool| -> Vec<(ElementId, Check)> {
                        rooms
                            .iter()
                            .flat_map(|r| r.checks.iter().map(move |c| (r.id, *c)))
                            .filter(|(_, c)| f(c))
                            .collect()
                    };
                    let faults = list(&Check::fault);
                    sheet::section(ui, "roomsize.faults", t("What does not comply"), |ui| {
                        if faults.is_empty() {
                            ui.label(t("All that the norm demands of the rooms is met."));
                        } else {
                            checks_table(ui, "roomsize.faults.rows", &faults, &room_name, &mut show);
                        }
                    });
                    let advice = list(&|c| !c.must && !c.ok());
                    if !advice.is_empty() {
                        sheet::section(ui, "roomsize.advice", t("Below the norm's recommendation"), |ui| {
                            checks_table(ui, "roomsize.advice.rows", &advice, &room_name, &mut show);
                        });
                    }
                    let fine = list(&Check::ok);
                    if !fine.is_empty() {
                        sheet::section(ui, "roomsize.fine", t("What complies"), |ui| {
                            checks_table(ui, "roomsize.fine.rows", &fine, &room_name, &mut show);
                        });
                    }
                    ui.add_space(4.0);
                    ui.weak(t("Areas are counted without plaster and without what lies lower than 1,3 m, dimensions between the finished walls. The smaller dimension is the widest circle the room holds; the norm demands its size of one dimension at least. Corridors and the entrance are measured beside the furniture drawn in them, a doorway by its clear passage. How many sleep in a room is read from its beds; choose it where none are drawn."));
                });
            });
        let found = memo.as_ref().as_ref().map(|m| m.1.clone());
        if let Some(id) = show {
            self.selection.only(id);
            self.frame_selection();
        }
        if write_now {
            if let Some(set) = found {
                self.write_results(set);
            }
        }
        if !open {
            self.memo.forget("roomsize");
        }
        self.room_size = if open { Some(st) } else { None };
    }
}

/// Every room with its measures; the beds of a bedroom are chosen here.
fn rooms_table(
    ui: &mut egui::Ui,
    rooms: &[RoomSize],
    st: &mut Setup,
    name: &dyn Fn(ElementId) -> String,
    show: &mut Option<ElementId>,
) {
    let cols = [
        Col::text("Room"),
        Col::num("Area", "m²"),
        Col::num("Plan dimensions", "mm"),
        Col::num("Clear height", "mm"),
        Col::text("Beds"),
        Col::text("Result"),
    ];
    sheet::show(
        ui,
        "roomsize.rooms.rows",
        &cols,
        rooms.len(),
        |row, i| {
            let r = &rooms[i];
            row.cell(|ui| {
                if ui.link(name(r.id)).clicked() {
                    *show = Some(r.id);
                }
            });
            let mm = |v: f64| num((v * 1000.0).round(), 0);
            row.text(num(r.area, 2));
            row.text(format!("{} × {}", mm(r.dims.0), mm(r.dims.1)));
            row.text(mm(r.height));
            row.cell(|ui| {
                if r.sleeping {
                    beds(ui, r, st);
                }
            });
            let (faults, advices) = (r.faults(), r.advices());
            row.cell(|ui| {
                if faults > 0 {
                    ui.colored_label(ui.visuals().error_fg_color, t("does not comply"));
                } else if r.checks.is_empty() {
                    ui.weak(t("nothing demanded"));
                } else if advices > 0 {
                    ui.label(t("complies, below the recommendation"));
                } else {
                    ui.label(t("complies"));
                }
            });
        },
        None,
    );
}

/// For how many beds a bedroom is judged: by those drawn, or as chosen.
fn beds(ui: &mut egui::Ui, r: &RoomSize, st: &mut Setup) {
    let own = st.beds.get(&r.id).copied();
    let text = match (own, r.beds) {
        (Some(n), _) => n.to_string(),
        (None, Some(n)) => format!("{n} ({})", t("by the drawing")),
        (None, None) => t("no bed drawn"),
    };
    let mut pick = own;
    egui::ComboBox::from_id_salt(("roomsize.beds", r.id))
        .selected_text(text)
        .show_ui(ui, |ui| {
            ui.selectable_value(&mut pick, None, t("By the drawing"));
            ui.selectable_value(&mut pick, Some(1), "1");
            ui.selectable_value(&mut pick, Some(2), "2");
        });
    if pick != own {
        match pick {
            Some(n) => st.beds.insert(r.id, n),
            None => st.beds.remove(&r.id),
        };
    }
}

/// Measures against the norm's, each with its article.
fn checks_table(
    ui: &mut egui::Ui,
    id: &str,
    rows: &[(ElementId, Check)],
    name: &dyn Fn(ElementId) -> String,
    show: &mut Option<ElementId>,
) {
    let cols = [
        Col::text("Room"),
        Col::text("What is measured"),
        Col::num("Measured", ""),
        Col::num("The norm", ""),
        Col::text("Article"),
    ];
    sheet::show(
        ui,
        id,
        &cols,
        rows.len(),
        |row, i| {
            let (room, c) = &rows[i];
            row.cell(|ui| {
                if ui.link(name(*room)).clicked() {
                    *show = Some(*room);
                }
            });
            row.text(t(c.what.label()));
            row.text(value(c.what.kind(), c.value));
            row.text(need(c));
            row.text(c.article);
        },
        None,
    );
}
