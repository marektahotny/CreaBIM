//! The statics window (Statika › Zaťaženia a roznos), prepared ahead of
//! the Eurocodes (George 2026-12-03): the project's snow and wind, the
//! imposed load of each room, the loads of the slabs and roofs, how they
//! run down to the walls, lintels, beams and footings, and the checks
//! the norms will finish, each saying what it still waits for. The
//! norm values are the project's tables ([`creabim_services::statics`]),
//! empty until George types them from the standards.

use super::CreaBimApp;
use creabim_core::fireparams::{self, ParamTable};
use creabim_core::{ElementId, ElementKind};
use creabim_services::statics::{self, Load, Settings, TakeDown};
use eframe::egui::{self, Vec2};

/// The window's state.
#[derive(Clone, Debug, Default)]
pub struct StaticsState {
    pub s: Settings,
    pub page: usize,
    /// How the trusses are laid out on a roof, and the roof.
    pub layout: creabim_core::truss::LayoutSettings,
    pub layout_roof: Option<ElementId>,
    /// The take-down for the model's revision and these settings.
    cache: Option<(u64, Settings, usize, TakeDown)>,
}

const PAGES: [&str; 8] = [
    "Inputs",
    "Slabs and roofs",
    "Roof trusses",
    "Walls and beams",
    "Lintels",
    "Footings",
    "Checks",
    "Norm values",
];

/// The page of the roof trusses.
const TRUSS_PAGE: usize = 2;
/// The page of the checks.
const CHECKS_PAGE: usize = 6;

fn f2(v: f64) -> String {
    crate::i18n::num(v, 2)
}

fn opt(v: Option<f64>) -> String {
    v.map_or("—".into(), f2)
}

/// A hash of the tables' values, so the cache follows an edit of them.
fn tables_key(t: &[ParamTable]) -> usize {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    for x in t {
        x.id.hash(&mut h);
        x.rows.hash(&mut h);
    }
    h.finish() as usize
}

impl CreaBimApp {
    /// `statics:loads`, `statics:params`: open the window, or the norm
    /// values to fill.
    pub(super) fn statics_action(&mut self, head: &str, arg: &str) -> bool {
        if head != "statics" {
            return false;
        }
        match arg {
            "loads" | "checks" | "trusses" => {
                if self.statics.is_none() {
                    self.statics = Some(StaticsState {
                        s: self.saved_settings("statics").unwrap_or_default(),
                        ..Default::default()
                    });
                }
                if let Some(st) = self.statics.as_mut() {
                    match arg {
                        "checks" => st.page = CHECKS_PAGE,
                        "trusses" => st.page = TRUSS_PAGE,
                        _ => {}
                    }
                }
            }
            "params" => self.open_statics_params(),
            // the load areas drawn in the open plan, or not
            "areas" => self.toggle_load_areas(None),
            "areas-on" => self.toggle_load_areas(Some(true)),
            // "wind:2:III": the wind zone and terrain category set (for
            // checking by eye), on the trusses' page
            w if w.starts_with("wind:") => {
                let mut it = w.split(':').skip(1);
                let (zone, terrain) = (it.next().unwrap_or(""), it.next().unwrap_or(""));
                self.statics_action("statics", "trusses");
                if let Some(st) = self.statics.as_mut() {
                    st.s.wind_zone = zone.into();
                    st.s.terrain = terrain.into();
                }
            }
            _ => {
                // "page3": the window on that page (for checking by eye)
                let Some(n) = arg
                    .strip_prefix("page")
                    .and_then(|n| n.parse::<usize>().ok())
                else {
                    return false;
                };
                self.statics_action("statics", "loads");
                if let Some(st) = self.statics.as_mut() {
                    st.page = n.min(PAGES.len() - 1);
                }
            }
        }
        true
    }

    /// Turn the load areas of the open plan on or off.
    fn toggle_load_areas(&mut self, to: Option<bool>) {
        let t = crate::i18n::tr;
        let Some(before) = self
            .active_view
            .and_then(|id| self.doc.model().get(id))
            .cloned()
        else {
            self.status = t("Open a plan to draw the load areas in.");
            return;
        };
        let mut after = before.clone();
        let ElementKind::View(v) = &mut after.kind else {
            self.status = t("Open a plan to draw the load areas in.");
            return;
        };
        if !matches!(v.kind, creabim_core::ViewKind::Plan { .. }) {
            self.status = t("Open a plan to draw the load areas in.");
            return;
        }
        if to == Some(v.load_areas) {
            return;
        }
        v.load_areas = !v.load_areas;
        let tx = creabim_core::Transaction::new("Load areas (statics)").replace(before, after);
        let r = self.doc.commit(tx);
        self.report(r, t("Load areas (statics)"));
    }

    /// The project's tables, with the application's under them.
    /// The statics' tables the project has none of yet come from the
    /// template: their rows, every value empty.
    pub(super) fn statics_tables(&self) -> Vec<ParamTable> {
        let mut tables = self
            .doc
            .model()
            .project_info()
            .map(|(_, p)| statics::project_tables(&p.fire_params))
            .unwrap_or_else(|| fireparams::app_tables().to_vec());
        for t in statics::template() {
            if !tables.iter().any(|x| x.id == t.id) {
                tables.push(t);
            }
        }
        tables
    }

    /// The parameters window on the statics' tables: those the project
    /// has not got yet come from the template, empty.
    pub(super) fn open_statics_params(&mut self) {
        let tables = self.statics_tables();
        let shown = tables
            .iter()
            .position(|t| t.id.starts_with("stat_"))
            .unwrap_or(0);
        self.fire_params = Some(super::fireparamsui::FireParamsDraft { tables, shown });
    }

    /// The window, while it is open.
    pub(super) fn statics_window(&mut self, ctx: &egui::Context) {
        let Some(mut st) = self.statics.take() else {
            return;
        };
        let t = crate::i18n::tr;
        let tables = self.statics_tables();
        let tk = tables_key(&tables);
        let rev = self.doc.model().revision();
        let fresh = matches!(&st.cache, Some((r, s, k, _)) if *r == rev && *s == st.s && *k == tk);
        if !fresh {
            let td = statics::take_down(self.doc.model(), &st.s, &tables);
            st.cache = Some((rev, st.s.clone(), tk, td));
        }
        let td = st.cache.as_ref().map(|c| c.3.clone()).unwrap_or_default();
        let found = statics::results(&td, &tables, &st.s).with_settings(&st.s);
        let written = self.is_written(&found);
        let mut write_now = false;
        let mut open = true;
        let mut pick: Option<ElementId> = None;
        let mut params = false;
        let mut areas = false;
        let mut room_use: Option<(ElementId, String)> = None;
        let mut lay_out = false;
        let area = self.mat.area.unwrap_or_else(|| ctx.content_rect());
        let model = self.doc.model();
        super::shell::window(t("Statics: loads and take-down"))
            .id(egui::Id::new("statics"))
            .open(&mut open)
            .default_pos(area.center() - Vec2::new(480.0, 320.0))
            .default_size(crate::app::shell::at_least(Vec2::new(980.0, 660.0)))
            .constrain_to(area)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if super::calcresultsui::write_button(ui, written) {
                        write_now = true;
                    }
                    if ui
                        .button(t("Fill in the norm values…"))
                        .on_hover_text(t("The statics' tables of the norms (STN EN 1990, 1991, 338, 1995, 1992): every value is empty until you type it from the standard"))
                        .clicked()
                    {
                        params = true;
                    }
                    if ui
                        .button(t("Load areas in the plan"))
                        .on_hover_text(t("Draw in the open plan which part of each slab and roof goes to which wall or beam (or hide it)"))
                        .clicked()
                    {
                        areas = true;
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    for (i, p) in PAGES.iter().enumerate() {
                        ui.selectable_value(&mut st.page, i, t(p));
                    }
                });
                ui.separator();
                egui::ScrollArea::vertical().show(ui, |ui| match st.page {
                    0 => inputs(ui, &mut st.s, &tables, &td, model, &mut room_use),
                    1 => areas_page(ui, &td, &mut pick),
                    TRUSS_PAGE => {
                        truss_page(ui, model, &td, &tables, &st.s, &mut st.layout, &mut st.layout_roof, &mut pick, &mut lay_out)
                    }
                    3 => {
                        lines(ui, "statics.walls", &td.walls, &tables, &st.s, &td, &mut pick);
                        if !td.beams.is_empty() {
                            ui.add_space(8.0);
                            ui.strong(t("Beams"));
                            lines(ui, "statics.beams", &td.beams, &tables, &st.s, &td, &mut pick);
                        }
                    }
                    4 => lines(ui, "statics.lintels", &td.lintels, &tables, &st.s, &td, &mut pick),
                    5 => {
                        lines(ui, "statics.footings", &td.footings, &tables, &st.s, &td, &mut pick);
                        footing_note(ui, &td, &st.s);
                    }
                    CHECKS_PAGE => checks_page(ui, model, &td, &tables, &st.s),
                    _ => norm_page(ui, &tables),
                });
                if !td.warnings.is_empty() {
                    ui.separator();
                    let warn = ui.visuals().warn_fg_color;
                    for w in &td.warnings {
                        ui.colored_label(warn, w);
                    }
                }
            });
        if write_now {
            self.write_results_said(found);
        }
        if let Some(id) = pick {
            self.selection.only(id);
            self.frame_selection();
        }
        if let Some((id, u)) = room_use {
            if let Some(before) = self.doc.model().get(id).cloned() {
                let mut after = before.clone();
                if let ElementKind::Room(r) = &mut after.kind {
                    r.load_use = u;
                    let tx = creabim_core::Transaction::new("Imposed load of a room")
                        .replace(before, after);
                    let r = self.doc.commit(tx);
                    self.report(r, t("Imposed load of the room set."));
                }
            }
        }
        if params {
            self.open_statics_params();
        }
        if lay_out {
            if let Some(roof) = st.layout_roof {
                match creabim_core::truss::place(self.doc.model(), roof, &st.layout) {
                    Ok((tx, p)) => {
                        let r = self.doc.commit(tx);
                        let mut said = format!(
                            "{}: {} {}, {} {}, {} {}",
                            t("Roof trusses laid out"),
                            p.common,
                            t("common"),
                            p.girders,
                            t("girders"),
                            p.jacks,
                            t("jack trusses")
                        );
                        if p.hips > 0 {
                            said.push_str(&format!(", {} {}", p.hips, t("hip trusses")));
                        }
                        if p.raised > 0.0 {
                            said.push_str(&format!(
                                "; {} {:.0} mm",
                                t("the roof raised for them to fit under it by"),
                                p.raised * 1000.0
                            ));
                        }
                        self.report(r, said);
                    }
                    Err(e) => self.status = e,
                }
            }
        }
        if areas {
            self.toggle_load_areas(None);
        }
        self.statics = if open { Some(st) } else { None };
    }
}

/// A choice of a table's rows; "" for none when `none` is given.
fn choose(
    ui: &mut egui::Ui,
    id: &str,
    value: &mut String,
    rows: &[(String, String)],
    none: Option<&str>,
) -> bool {
    let shown = rows
        .iter()
        .find(|r| r.0 == *value)
        .map(|r| {
            if r.1.is_empty() {
                r.0.clone()
            } else {
                format!("{} – {}", r.0, r.1)
            }
        })
        .unwrap_or_else(|| {
            if value.is_empty() {
                none.map(crate::i18n::tr).unwrap_or_default()
            } else {
                value.clone()
            }
        });
    let mut changed = false;
    egui::ComboBox::from_id_salt(id)
        .selected_text(shown)
        .width(320.0)
        .show_ui(ui, |ui| {
            if let Some(n) = none {
                if ui
                    .selectable_label(value.is_empty(), crate::i18n::tr(n))
                    .clicked()
                {
                    value.clear();
                    changed = true;
                }
            }
            for (k, text) in rows {
                let label = if text.is_empty() {
                    k.clone()
                } else {
                    format!("{k} – {text}")
                };
                if ui.selectable_label(value == k, label).clicked() {
                    *value = k.clone();
                    changed = true;
                }
            }
            if rows.is_empty() {
                ui.weak(crate::i18n::tr(
                    "The table is not in the project: Fill in the norm values…",
                ));
            }
        });
    changed
}

fn inputs(
    ui: &mut egui::Ui,
    s: &mut Settings,
    tables: &[ParamTable],
    td: &TakeDown,
    model: &creabim_core::Model,
    room_use: &mut Option<(ElementId, String)>,
) {
    let t = crate::i18n::tr;
    let zones = |id: &str| -> Vec<(String, String)> {
        tables
            .iter()
            .find(|x| x.id == id)
            .map(|x| {
                x.rows
                    .iter()
                    .map(|r| {
                        (
                            r[0].clone(),
                            r.get(3).or(r.get(2)).cloned().unwrap_or_default(),
                        )
                    })
                    .collect()
            })
            .unwrap_or_default()
    };
    let snow_rows: Vec<(String, String)> = zones(statics::T_SNOW_ZONES)
        .into_iter()
        .map(|(k, _)| (k, String::new()))
        .collect();
    egui::Grid::new("statics.inputs")
        .num_columns(2)
        .spacing([12.0, 6.0])
        .show(ui, |ui| {
            ui.label(t("Snow zone (map of STN EN 1991-1-3/NA)"));
            choose(
                ui,
                "statics.snow",
                &mut s.snow_zone,
                &snow_rows,
                Some("not set"),
            );
            ui.end_row();
            ui.label(t("Altitude of the site"));
            ui.horizontal(|ui| {
                let mut own = s.altitude.is_some();
                if ui.checkbox(&mut own, t("set by hand")).changed() {
                    s.altitude = own.then_some(td.altitude);
                }
                match &mut s.altitude {
                    Some(a) => {
                        ui.add(
                            egui::DragValue::new(a)
                                .range(-100.0..=3000.0)
                                .speed(1.0)
                                .suffix(" m n. m."),
                        );
                    }
                    None => {
                        ui.weak(format!(
                            "{} m n. m. ({})",
                            f2(td.altitude),
                            t("the project's ±0,000")
                        ));
                    }
                }
            });
            ui.end_row();
            ui.label(t("Snow on the ground sk"));
            ui.label(match td.sk {
                Some(v) => format!("{} kN/m²  (sk = a + A/b, CSS 01/2026 tab. 5.1)", f2(v)),
                None => t("set the snow zone"),
            });
            ui.end_row();
            ui.label(t("Wind zone"));
            let wind = zones(statics::T_WIND_ZONES)
                .into_iter()
                .map(|(k, _)| (k, String::new()))
                .collect::<Vec<_>>();
            choose(ui, "statics.wind", &mut s.wind_zone, &wind, Some("not set"));
            ui.end_row();
            ui.label(t("Site for snow (Ce)"));
            let ce: Vec<_> = statics::keys(tables, statics::T_SNOW_EXPOSURE)
                .into_iter()
                .filter(|k| k.0.starts_with("Ce_"))
                .collect();
            choose(ui, "statics.ce", &mut s.exposure, &ce, None);
            ui.end_row();
            ui.label(t("Snow guards"));
            ui.checkbox(
                &mut s.snow_guards,
                t("on the roofs: the snow can't slide off (μ1 as on a flat roof)"),
            );
            ui.end_row();
            ui.label(t("Terrain category (wind)"));
            choose(
                ui,
                "statics.terrain",
                &mut s.terrain,
                &statics::keys(tables, statics::T_WIND_TERRAIN),
                Some("not set"),
            );
            ui.end_row();
            ui.label(t("Roofing not in the roof's build-up"));
            let roofing: Vec<(String, String)> = tables
                .iter()
                .find(|x| x.id == statics::T_ROOF_LOADS)
                .map(|x| {
                    x.rows
                        .iter()
                        .filter(|r| {
                            r.get(2).is_some_and(|u| u == "kN/m²") && !r[0].starts_with("imposed")
                        })
                        .map(|r| {
                            (
                                r[0].clone(),
                                format!(
                                    "{} {} kN/m²",
                                    r.get(3).cloned().unwrap_or_default(),
                                    r.get(1).cloned().unwrap_or_default()
                                ),
                            )
                        })
                        .collect()
                })
                .unwrap_or_default();
            choose(
                ui,
                "statics.roofing",
                &mut s.roofing,
                &roofing,
                Some("in the build-up"),
            );
            ui.end_row();
            ui.label(t("Imposed load of the rooms (default)"));
            choose(
                ui,
                "statics.use",
                &mut s.default_use,
                &statics::keys(tables, statics::T_IMPOSED),
                None,
            );
            ui.end_row();
            ui.label(t("Service class of timber"));
            ui.horizontal(|ui| {
                for c in 1..=3u8 {
                    ui.selectable_value(&mut s.service_class, c, c.to_string());
                }
            });
            ui.end_row();
            ui.label(t("Concrete of RC lintels and footings"));
            choose(
                ui,
                "statics.concrete",
                &mut s.concrete,
                &statics::keys(tables, statics::T_CONCRETE),
                None,
            );
            ui.end_row();
            ui.label(t("Exposure class of concrete"));
            choose(
                ui,
                "statics.xc",
                &mut s.concrete_exposure,
                &statics::keys(tables, statics::T_CONCRETE_COVER),
                None,
            );
            ui.end_row();
            ui.label(t("Design bearing resistance of the ground Rd"));
            ui.horizontal(|ui| {
                let mut own = s.ground_rd.is_some();
                if ui
                    .checkbox(&mut own, t("from the geological survey"))
                    .changed()
                {
                    s.ground_rd = own.then_some(0.0);
                }
                if let Some(r) = &mut s.ground_rd {
                    ui.add(
                        egui::DragValue::new(r)
                            .range(0.0..=2000.0)
                            .speed(1.0)
                            .suffix(" kPa"),
                    );
                }
            });
            ui.end_row();
            ui.label(t("Grid of the load areas"));
            ui.add(
                egui::DragValue::new(&mut s.step)
                    .range(0.05..=0.5)
                    .speed(0.01)
                    .suffix(" m"),
            );
            ui.end_row();
        });
    ui.add_space(8.0);
    ui.strong(t("Imposed load of the rooms"));
    let uses = statics::keys(tables, statics::T_IMPOSED);
    let rooms: Vec<(ElementId, String, String, String)> = model
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::Room(r) => Some((
                e.id,
                format!("{} {}", r.number, e.name),
                model
                    .get(r.level)
                    .map(|l| l.name.clone())
                    .unwrap_or_default(),
                r.load_use.clone(),
            )),
            _ => None,
        })
        .collect();
    if rooms.is_empty() {
        ui.weak(t("No rooms in the model."));
    }
    egui::Grid::new("statics.rooms")
        .num_columns(3)
        .striped(true)
        .show(ui, |ui| {
            for (id, name, storey, u) in rooms {
                ui.label(storey);
                ui.label(name);
                let mut v = u.clone();
                let label = format!("{} ({})", t("default"), s.default_use);
                if choose(
                    ui,
                    &format!("statics.room.{id:?}"),
                    &mut v,
                    &uses,
                    Some(&label),
                ) {
                    *room_use = Some((id, v));
                }
                ui.end_row();
            }
        });
    ui.add_space(6.0);
    ui.weak(t("Each point of a slab or a roof goes to its nearest support (a load-bearing wall or a beam under it; a roof to the walls under its eaves): the 45° envelope of a rectangle. A wall's load goes to the wall or strip footing on its line under it. The values are characteristic; the design values come when γ and ψ are filled in."));
}

fn areas_page(ui: &mut egui::Ui, td: &TakeDown, pick: &mut Option<ElementId>) {
    use crate::sheet::{self, Col};
    let t = crate::i18n::tr;
    let cols = [
        Col::text("Element"),
        Col::text("Storey"),
        Col::num("Area", "m²"),
        Col::num("Pitch", "°"),
        Col::num("Build-up gk", "kN/m²"),
        Col::num("Members", "kN/m²"),
        Col::num("Roofing", "kN/m²"),
        Col::num("Imposed qk", "kN/m²"),
        Col::num("Snow s", "kN/m²"),
        Col::num("Supports", ""),
    ];
    sheet::show(
        ui,
        "statics.areas",
        &cols,
        td.areas.len(),
        |row, i| {
            let a = &td.areas[i];
            row.cell(|ui| {
                if ui.link(&a.name).clicked() {
                    *pick = Some(a.id);
                }
            });
            row.text(a.storey.clone());
            row.text(f2(a.area));
            row.text(f2(a.pitch));
            row.text(f2(a.gk));
            row.text(f2(a.members));
            row.text(f2(a.roofing));
            row.text(if a.roof { "—".into() } else { opt(a.qk) });
            row.text(if a.roof { opt(a.s) } else { "—".into() });
            row.text(a.supports.len().to_string());
        },
        None,
    );
    for a in &td.areas {
        ui.add_space(6.0);
        ui.strong(format!("{}: {}", t("Build-up"), a.name));
        let cols = [
            Col::text("Layer"),
            Col::num("Thickness", "mm"),
            Col::num("Unit weight", "kN/m³"),
            Col::num("Load", "kN/m²"),
        ];
        let total = |row: &mut sheet::Row| {
            row.text(t("Total"));
            row.empty();
            row.empty();
            row.text(f2(a.parts.iter().map(|p| p.load).sum::<f64>()));
        };
        sheet::show(
            ui,
            ("statics.parts", a.id),
            &cols,
            a.parts.len(),
            |row, i| {
                let p = &a.parts[i];
                row.text(p.name.clone());
                row.text(crate::i18n::num(p.size * 1000.0, 0));
                row.cell(|ui| match p.unit_weight {
                    Some(w) => {
                        ui.label(f2(w));
                    }
                    None => {
                        ui.colored_label(ui.visuals().warn_fg_color, t("no density"));
                    }
                });
                row.text(f2(p.load));
            },
            Some(&total),
        );
    }
}

fn lines(
    ui: &mut egui::Ui,
    id: &str,
    rows: &[statics::LineRow],
    tables: &[ParamTable],
    s: &Settings,
    td: &TakeDown,
    pick: &mut Option<ElementId>,
) {
    use crate::sheet::{self, Col};
    let cat = s.default_use.split('_').next().unwrap_or("A").to_string();
    let snow = if td.altitude > 1000.0 {
        "snow_above_1000"
    } else {
        "snow_up_to_1000"
    };
    let cols = [
        Col::text("Element"),
        Col::text("Storey"),
        Col::num("Length", "m"),
        Col::num("On top g", "kN/m"),
        Col::num("Own weight", "kN/m"),
        Col::num("gk", "kN/m"),
        Col::num("qk", "kN/m"),
        Col::num("sk", "kN/m"),
        Col::num("Design Ed", "kN/m"),
        Col::text("Note"),
    ];
    if rows.is_empty() {
        ui.weak(crate::i18n::tr("None in the model."));
        return;
    }
    sheet::show(
        ui,
        id,
        &cols,
        rows.len(),
        |row, i| {
            let r = &rows[i];
            row.cell(|ui| {
                if ui
                    .link(&r.name)
                    .on_hover_text(crate::i18n::tr("Select it in the model"))
                    .clicked()
                {
                    *pick = Some(r.id);
                }
            });
            row.text(r.storey.clone());
            row.text(f2(r.length));
            row.text(f2(r.top.g));
            row.text(f2(r.own));
            row.text(f2(r.base.g));
            row.text(opt(r.base.q));
            row.text(opt(r.base.s));
            row.cell(|ui| match r.base.design(tables, &cat, snow) {
                Some(d) => {
                    ui.label(f2(d));
                }
                None => {
                    ui.weak(crate::i18n::tr("from the norm"));
                }
            });
            let mut note = r.notes.join("; ");
            if r.ring.is_some() {
                note = if note.is_empty() {
                    "veniec".into()
                } else {
                    format!("veniec; {note}")
                };
            }
            row.text(note);
        },
        None,
    );
}

fn footing_note(ui: &mut egui::Ui, td: &TakeDown, s: &Settings) {
    let t = crate::i18n::tr;
    ui.add_space(6.0);
    for f in &td.footings {
        let sum = |l: &Load| l.g + l.q.unwrap_or(0.0) + l.s.unwrap_or(0.0);
        if f.width > 0.0 {
            let sigma = sum(&f.base) / f.width;
            let text = match s.ground_rd {
                Some(rd) if rd > 0.0 => format!(
                    "{}: σ = {} kPa (charakt.) | Rd = {} kPa – {}",
                    f.name,
                    f2(sigma),
                    f2(rd),
                    t("the check waits for STN EN 1997-1")
                ),
                _ => format!("{}: σ = {} kPa (charakt.)", f.name, f2(sigma)),
            };
            ui.label(text);
        }
    }
}

fn checks_page(
    ui: &mut egui::Ui,
    model: &creabim_core::Model,
    td: &TakeDown,
    tables: &[ParamTable],
    s: &Settings,
) {
    let t = crate::i18n::tr;
    for c in statics::checks(model, td, tables, s) {
        egui::CollapsingHeader::new(format!("{} ({})", c.title, c.norm))
            .default_open(true)
            .show(ui, |ui| {
                if c.items.is_empty() {
                    ui.weak(t("Nothing of it in the model."));
                }
                for (name, vals) in &c.items {
                    ui.horizontal_wrapped(|ui| {
                        ui.strong(name);
                        for (k, v) in vals {
                            ui.label(format!("{k}: {v};"));
                        }
                    });
                }
                ui.add_space(4.0);
                ui.label(format!("{} {}", t("It will give:"), c.results.join(", ")));
                let warn = ui.visuals().warn_fg_color;
                if c.waiting.is_empty() {
                    ui.colored_label(ui.visuals().text_color(), t("All its norm values are filled in; the calculation is to be programmed by the norm."));
                }
                for w in &c.waiting {
                    ui.colored_label(warn, format!("{}: {w}", t("Waits for")));
                }
            });
    }
}

fn norm_page(ui: &mut egui::Ui, tables: &[ParamTable]) {
    use crate::sheet::{self, Col};
    let t = crate::i18n::tr;
    let miss = statics::missing(tables);
    ui.label(t("The norm values the statics reads, and how many are still empty (doplní sa z normy). Fill them in with the button Fill in the norm values…: they are kept with the project, and saved to a file for other projects."));
    let cols = [Col::text("Table"), Col::text("Norm"), Col::text("State")];
    let ids: Vec<&str> = statics::TABLES.to_vec();
    sheet::show(
        ui,
        "statics.norms",
        &cols,
        ids.len(),
        |row, i| {
            let id = ids[i];
            let table = tables.iter().find(|x| x.id == id);
            row.text(id.to_string());
            row.text(table.map_or(String::new(), |x| format!("{} {}", x.norm, x.edition)));
            row.cell(|ui| match miss.iter().find(|m| m.0 == id) {
                Some(m) if m.2 == usize::MAX => {
                    ui.colored_label(ui.visuals().warn_fg_color, t("not in the project"));
                }
                Some(m) => {
                    ui.colored_label(
                        ui.visuals().warn_fg_color,
                        format!("{} {}", m.2, t("values empty")),
                    );
                }
                None => {
                    ui.label(t("filled in"));
                }
            });
        },
        None,
    );
}

/// The roof trusses (George 2026-12-06): laying them out on a roof, and
/// each one's support reactions.
#[allow(clippy::too_many_arguments)]
fn truss_page(
    ui: &mut egui::Ui,
    model: &creabim_core::Model,
    td: &TakeDown,
    tables: &[ParamTable],
    s: &Settings,
    lay: &mut creabim_core::truss::LayoutSettings,
    roof: &mut Option<ElementId>,
    pick: &mut Option<ElementId>,
    lay_out: &mut bool,
) {
    use crate::sheet::{self, Col};
    use creabim_core::truss::{SupportKind, TrussKind};
    let t = crate::i18n::tr;
    let roofs: Vec<(ElementId, String)> = model
        .iter()
        .filter(|e| matches!(e.kind, ElementKind::Roof(_)))
        .map(|e| {
            let name = match &e.mark {
                Some(m) if !m.trim().is_empty() => format!("{} ({m})", e.name),
                _ => e.name.clone(),
            };
            (e.id, name)
        })
        .collect();
    if roof.is_none_or(|r| !roofs.iter().any(|x| x.0 == r)) {
        *roof = roofs.first().map(|r| r.0);
    }
    ui.strong(t("Lay out the trusses on a roof"));
    ui.weak(t("Parallel across the roof at no more than the spacing, the bottom chord straight from eaves to eaves; at a hip end the last tall one is a girder and jack trusses run from the hip's eaves onto it. An approximate layout and members: the maker designs the trusses."));
    egui::Grid::new("statics.truss.layout")
        .num_columns(2)
        .spacing([12.0, 6.0])
        .show(ui, |ui| {
            ui.label(t("Roof"));
            let shown = roofs
                .iter()
                .find(|r| Some(r.0) == *roof)
                .map(|r| r.1.clone())
                .unwrap_or_else(|| t("none in the model"));
            egui::ComboBox::from_id_salt("statics.truss.roof")
                .selected_text(shown)
                .show_ui(ui, |ui| {
                    for (id, n) in &roofs {
                        ui.selectable_value(roof, Some(*id), n);
                    }
                });
            ui.end_row();
            ui.label(t("Spacing at most"));
            ui.add(
                egui::DragValue::new(&mut lay.spacing)
                    .range(0.3..=3.0)
                    .speed(0.01)
                    .max_decimals(3)
                    .suffix(" m"),
            );
            ui.end_row();
            let section = |ui: &mut egui::Ui, v: &mut String, hint: &str| {
                ui.add(egui::TextEdit::singleline(v).desired_width(90.0))
                    .on_hover_text(t(hint));
            };
            ui.label(t("Bottom chord b/h (mm)"));
            section(
                ui,
                &mut lay.chord,
                "Width / height of the bottom chord, mm (45/120)",
            );
            ui.end_row();
            ui.label(t("Top chord b/h (mm)"));
            section(ui, &mut lay.top, "Empty: as the bottom chord");
            ui.end_row();
            ui.label(t("Webs b/h (mm)"));
            section(
                ui,
                &mut lay.web,
                "Width / height of the diagonals and posts, mm (45/75)",
            );
            ui.end_row();
            ui.label(t("Panel length of the webs"));
            ui.add(
                egui::DragValue::new(&mut lay.panel)
                    .range(0.6..=4.0)
                    .speed(0.05)
                    .suffix(" m"),
            );
            ui.end_row();
            ui.label(t("Across the shorter side"));
            ui.checkbox(&mut lay.across_short, "");
            ui.end_row();
            ui.label(t("Lowest truss at a hip end"));
            ui.add(
                egui::DragValue::new(&mut lay.min_height)
                    .range(0.3..=4.0)
                    .speed(0.05)
                    .suffix(" m"),
            );
            ui.end_row();
            ui.label(t("Girder truss: thickness, plies"));
            ui.horizontal(|ui| {
                let mut mm = lay.girder_thickness * 1000.0;
                if ui
                    .add(
                        egui::DragValue::new(&mut mm)
                            .range(30.0..=200.0)
                            .speed(1.0)
                            .suffix(" mm"),
                    )
                    .changed()
                {
                    lay.girder_thickness = mm / 1000.0;
                }
                ui.add(
                    egui::DragValue::new(&mut lay.girder_plies)
                        .range(1..=3)
                        .suffix(" ×"),
                );
            });
            ui.end_row();
        });
    ui.weak(t("Defaults from the maker's documents of your trusses (L.A.D. plus, TRUSS4 2023): spacing 1000 mm, C24 45 mm, bottom chord 45 × 120, webs 45 × 75, girder doubled 2 × 45 mm."));
    if ui
        .add_enabled(roof.is_some(), egui::Button::new(t("Lay out the trusses")))
        .on_hover_text(t(
            "The trusses this roof has are replaced (Ctrl+Z takes it back)",
        ))
        .clicked()
    {
        *lay_out = true;
    }
    ui.separator();
    ui.strong(t("Support reactions (characteristic, kN)"));
    if td.trusses.is_empty() {
        ui.weak(t("None in the model."));
        return;
    }
    let snow = if td.altitude > 1000.0 {
        "snow_above_1000"
    } else {
        "snow_up_to_1000"
    };
    let _ = s;
    // one line a support
    let lines: Vec<(usize, usize)> = td
        .trusses
        .iter()
        .enumerate()
        .flat_map(|(i, tr)| (0..tr.reactions.len().max(1)).map(move |k| (i, k)))
        .collect();
    let cols = [
        Col::text("Truss"),
        Col::text("Kind"),
        Col::num("Length", "m"),
        Col::num("Height", "m"),
        Col::num("Roof area", "m²"),
        Col::num("Own weight", "kN"),
        Col::text("Support"),
        Col::num("At", "m"),
        Col::num("Gk", "kN"),
        Col::num("Qk", "kN"),
        Col::num("Sk", "kN"),
        Col::num("Wk", "kN"),
        Col::num("Design Ed", "kN"),
        Col::text("Note"),
    ];
    sheet::show(
        ui,
        "statics.trusses",
        &cols,
        lines.len(),
        |row, n| {
            let (i, k) = lines[n];
            let tr = &td.trusses[i];
            if k == 0 {
                row.cell(|ui| {
                    if ui
                        .link(&tr.name)
                        .on_hover_text(t("Select it in the model"))
                        .clicked()
                    {
                        *pick = Some(tr.id);
                    }
                });
                let kind = match tr.kind {
                    TrussKind::Common => t("common"),
                    TrussKind::Girder => {
                        if tr.plies > 1 {
                            format!("{} {}×", t("girder"), tr.plies)
                        } else {
                            t("girder")
                        }
                    }
                    TrussKind::Jack => t("jack"),
                    TrussKind::Hip => t("hip"),
                };
                row.text(kind);
                row.text(f2(tr.length));
                row.text(f2(tr.height));
                row.text(f2(tr.area));
                row.text(opt(tr.own));
            } else {
                for _ in 0..6 {
                    row.empty();
                }
            }
            match tr.reactions.get(k) {
                Some(r) => {
                    let onto = match r.kind {
                        SupportKind::Truss => format!("{} ({})", r.onto_name, t("girder")),
                        _ => r.onto_name.clone(),
                    };
                    row.cell(|ui| {
                        if ui.link(onto).clicked() {
                            *pick = Some(r.onto);
                        }
                    });
                    row.text(f2(r.t));
                    row.text(f2(r.r.g));
                    row.text(opt(r.r.q));
                    row.text(opt(r.r.s));
                    row.cell(|ui| match r.wind {
                        Some(w) => {
                            ui.label(format!("+{} / {}", f2(w.push), f2(w.lift)))
                                .on_hover_text(t(
                                    "Wind: most pressing down / lifting, of all cases",
                                ));
                        }
                        None => {
                            ui.weak(t("from the norm"));
                        }
                    });
                    row.cell(|ui| match r.r.design(tables, "H", snow) {
                        Some(d) => {
                            ui.label(f2(d));
                        }
                        None => {
                            ui.weak(t("from the norm"));
                        }
                    });
                }
                None => {
                    for _ in 0..7 {
                        row.empty();
                    }
                }
            }
            if k == 0 {
                let mut note = tr.notes.join("; ");
                if !tr.own_source.is_empty() {
                    note = if note.is_empty() {
                        tr.own_source.clone()
                    } else {
                        format!("{}; {note}", tr.own_source)
                    };
                }
                row.text(note);
            } else {
                row.empty();
            }
        },
        None,
    );
    ui.add_space(6.0);
    ui.weak(t("Two supports: the reactions of statics. More (inner bearing walls): a continuous beam of one bending stiffness EI, by the stiffness method; the maker's truss, a frame, may share them a little differently. Wind (uplift) waits for STN EN 1991-1-4."));
}
