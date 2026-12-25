//! Sunlight in dwellings (preslnenie, STN 73 4301, 5.2.1;
//! [`creabim_geom::sunlight`]): the window with the dwellings, their
//! living rooms and every window's sunlit time, the rows showing the
//! element, the results written to the rooms.

use super::CreaBimApp;
use crate::i18n::{num, tr as t};
use crate::sheet::{self, Col};
use creabim_core::results;
use creabim_geom::sunlight::{self, clock, hours, Rules, Setup, Span};
use eframe::egui::{self, Vec2};

/// Hours of the day as "7:28".
fn at(h: f64) -> String {
    let m = (h * 60.0).round() as u32;
    format!("{}:{:02}", m / 60, m % 60)
}

/// When the sun is in: "7:36 – 7:51, 10:00 – 13:30".
fn times(spans: &[Span]) -> String {
    if spans.is_empty() {
        return "–".into();
    }
    spans
        .iter()
        .map(|s| format!("{} – {}", at(s.0), at(s.1)))
        .collect::<Vec<_>>()
        .join(", ")
}

/// The way a side looks, by its azimuth.
fn side(azimuth: f64) -> String {
    const NAMES: [&str; 8] = [
        "facing N",
        "facing NE",
        "facing E",
        "facing SE",
        "facing S",
        "facing SW",
        "facing W",
        "facing NW",
    ];
    let i = ((azimuth / 45.0).round() as usize) % 8;
    format!("{} ({}°)", t(NAMES[i]), num(azimuth, 0))
}

impl CreaBimApp {
    /// `sunlight:check` from Manage › Model checks: open the window with
    /// the settings last written.
    pub(super) fn sunlight_action(&mut self, head: &str, arg: &str) -> bool {
        if head != "sunlight" || arg != "check" {
            return false;
        }
        if self.sunlight.is_none() {
            self.sunlight = Some(self.saved_settings(sunlight::CALC).unwrap_or_default());
        }
        true
    }

    /// The window, while it is open.
    pub(super) fn sunlight_window(&mut self, ctx: &egui::Context) {
        let Some(mut st) = self.sunlight else {
            return;
        };
        let model = self.doc.model();
        // worked out again only when the model or a setting changed
        let memo = self.memo.get("sunlight", model, st, || {
            let tables = creabim_core::room::project_tables(model);
            let rules = Rules::read(&tables)?;
            let scene = creabim_geom::scene::shared_scene(model);
            let s = timed!("sunlight", sunlight::check(model, &scene, &rules, &st));
            let set = sunlight::results(&s, &st);
            let written = results::is_written(model, &set);
            Some((rules, s, set, written))
        });
        let name = |id| model.get(id).map_or_else(String::new, |e| e.name.clone());
        let room_name = |id| match model.get(id).map(|e| (&e.name, &e.kind)) {
            Some((n, creabim_core::ElementKind::Room(r))) => {
                format!("{} {n}", r.number).trim().to_string()
            }
            _ => name(id),
        };
        let mut open = true;
        let mut show: Option<creabim_core::ElementId> = None;
        let mut write_now = false;
        let area = self.mat.area.unwrap_or_else(|| ctx.content_rect());
        super::shell::window(t("Sunlight in rooms (STN 73 4301)"))
            .id(egui::Id::new("sunlight.check"))
            .open(&mut open)
            .default_pos(area.center() - Vec2::new(430.0, 300.0))
            .default_size(crate::app::shell::at_least(Vec2::new(860.0, 600.0)))
            .constrain_to(area)
            .show(ctx, |ui| {
                let Some((rules, s, _, written)) = &*memo else {
                    ui.label(t("The table of STN 73 4301 for sunlight is not read yet: read the folder of your tables in Manage › Norm tables."));
                    return;
                };
                setup_rows(ui, &mut st);
                ui.separator();
                if s.rooms.is_empty() {
                    ui.weak(t("No living room in the model: place rooms and set their types (living room, bedroom, children's room…)."));
                    return;
                }
                if super::calcresultsui::write_button(ui, *written) {
                    write_now = true;
                }
                egui::ScrollArea::vertical().show(ui, |ui| {
                    sheet::section(ui, "sunlight.dwellings", t("Dwellings"), |ui| {
                        dwellings(ui, rules, s);
                    });
                    sheet::section(ui, "sunlight.rooms", t("Living rooms"), |ui| {
                        let cols = [
                            Col::text("Room"),
                            Col::num("Area", "m²"),
                            Col::num("Sunlit openings", "m²"),
                            Col::num("Least openings", "m²"),
                            Col::text("Sunlight"),
                            Col::text("Result"),
                        ];
                        sheet::show(ui, "sunlight.rooms.rows", &cols, s.rooms.len(), |row, i| {
                            let r = &s.rooms[i];
                            row.cell(|ui| {
                                if ui.link(room_name(r.id)).clicked() {
                                    show = Some(r.id);
                                }
                            });
                            row.text(num(r.area, 2));
                            row.text(num(r.openings, 2));
                            row.text(num(r.openings_need, 2));
                            row.text(clock(hours(&r.spans)));
                            if r.sunlit {
                                row.text(t("sunlit"));
                            } else {
                                row.weak(if r.windows.is_empty() {
                                    t("no window")
                                } else if hours(&r.spans) < st.need(rules) - 1e-2 {
                                    t("not sunlit: too short")
                                } else {
                                    t("not sunlit: windows too small")
                                });
                            }
                        }, None);
                    });
                    sheet::section(ui, "sunlight.windows", t("Windows"), |ui| {
                        let rows: Vec<_> = s
                            .rooms
                            .iter()
                            .flat_map(|r| r.windows.iter().map(move |w| (r.id, w)))
                            .collect();
                        let cols = [
                            Col::text("Window"),
                            Col::text("Room"),
                            Col::text("Faces toward"),
                            Col::num("Area", "m²"),
                            Col::text("Sun from – to (true solar time)"),
                            Col::text("Sunlight"),
                        ];
                        sheet::show(ui, "sunlight.windows.rows", &cols, rows.len(), |row, i| {
                            let (room, w) = &rows[i];
                            row.cell(|ui| {
                                if ui.link(window_name(model, w.id)).clicked() {
                                    show = Some(w.id);
                                }
                            });
                            row.text(room_name(*room));
                            row.text(side(w.azimuth));
                            row.text(num(w.area, 2));
                            row.text(times(&w.spans));
                            if !w.size {
                                row.weak(t("does not count: too narrow or low"));
                            } else if !w.turned {
                                row.weak(t("does not count: faces north"));
                            } else {
                                row.text(clock(hours(&w.spans)));
                            }
                        }, None);
                    });
                    ui.add_space(4.0);
                    ui.weak(t("The time is true solar time at the latitude 48,20° the norm takes for all Slovakia, north with the meridian convergence of S-JTSK. The check point lies in the middle of the opening in the wall's inner face. Only what is modelled shades: draw the neighbouring buildings as bodies of their height. Trees, furniture and glass do not shade, a lone obstacle narrower than 1° is passed over."));
                });
            });
        let found = memo.as_ref().as_ref().map(|m| m.2.clone());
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
            self.memo.forget("sunlight");
        }
        self.sunlight = if open { Some(st) } else { None };
    }
}

/// A window by its mark, else by its name.
fn window_name(model: &creabim_core::Model, id: creabim_core::ElementId) -> String {
    model
        .get(id)
        .map_or_else(String::new, |e| match creabim_core::marks::manual(e) {
            Some(m) if !m.is_empty() => m.to_string(),
            _ => e.name.clone(),
        })
}

/// What is judged: the building, the case, the day.
fn setup_rows(ui: &mut egui::Ui, st: &mut Setup) {
    ui.horizontal_wrapped(|ui| {
        ui.label(t("Building"));
        ui.selectable_value(&mut st.existing, false, t("New building"))
            .on_hover_text(t("The rays are limited by the opening's reveal"));
        ui.selectable_value(&mut st.existing, true, t("Existing"))
            .on_hover_text(t("The rays make at least 25° with the façade, and only openings turned up to 120° from the south count; under a balcony or in a loggia the point lies in the outer face"));
        ui.add_space(12.0);
        ui.checkbox(&mut st.reduced, t("Justified case (1 h)"))
            .on_hover_text(t("Historic parts, alterations and gap sites, where the shorter time can be justified"));
    });
    ui.horizontal_wrapped(|ui| {
        ui.label(t("Date"));
        let last = crate::sun::days_in_month(2026, st.month);
        ui.add(egui::DragValue::new(&mut st.day).range(1..=last));
        ui.label(".");
        ui.add(egui::DragValue::new(&mut st.month).range(3..=9));
        ui.label(".");
        st.day = st.day.min(crate::sun::days_in_month(2026, st.month));
        if ui.small_button(t("21 March")).clicked() {
            (st.month, st.day) = (3, 21);
        }
        if ui.small_button(t("21 June")).clicked() {
            (st.month, st.day) = (6, 21);
        }
        if st.in_season() {
            ui.weak(t(
                "21 March mostly decides it; between blocks or under a bridge try other days too",
            ));
        } else {
            ui.colored_label(
                ui.visuals().warn_fg_color,
                t("The norm's time holds from 21 March to 22 September"),
            );
        }
    });
}

/// The dwellings' table.
fn dwellings(ui: &mut egui::Ui, rules: &Rules, s: &sunlight::Sunlight) {
    let cols = [
        Col::text("Dwelling"),
        Col::num("Living area", "m²"),
        Col::num("Sunlit area", "m²"),
        Col::num("Share", "%"),
        Col::text("Longest in a room"),
        Col::text("Result"),
    ];
    sheet::show(
        ui,
        "sunlight.dwellings.rows",
        &cols,
        s.dwellings.len(),
        |row, i| {
            let d = &s.dwellings[i];
            row.text(if d.name.is_empty() {
                t("House")
            } else {
                d.name.clone()
            });
            row.text(num(d.living, 2));
            row.text(num(d.sunlit, 2));
            row.text(num(d.sunlit / d.living.max(1e-9) * 100.0, 0));
            row.text(clock(d.longest));
            if d.ok {
                row.text(t("complies"));
            } else {
                row.cell(|ui| {
                    ui.colored_label(
                        ui.visuals().error_fg_color,
                        t("less than a third of the living area is sunlit"),
                    );
                });
            }
        },
        None,
    );
    for d in &s.dwellings {
        if d.rooms > 1 && d.longest < rules.hours_advised - 1e-2 {
            ui.weak(format!(
                "{} {} h",
                t("Advised in at least one room of a dwelling with more living rooms:"),
                num(rules.hours_advised, 0)
            ));
            break;
        }
    }
}
