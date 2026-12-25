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
use creabim_services::zonemap;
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
    /// The joist hangers checked, for the model's revision and settings.
    hangers: Option<(
        u64,
        Settings,
        usize,
        Vec<creabim_services::hangercheck::Row>,
    )>,
    /// The timber floor's members checked, likewise.
    floor: Option<(u64, Settings, usize, Vec<creabim_services::floorcheck::Row>)>,
    /// The sizes proposed (footings, RC columns; the hangers'; the
    /// floor's), likewise.
    proposals: Option<(
        u64,
        Settings,
        usize,
        Vec<creabim_services::resize::Proposal>,
    )>,
    hanger_props: Option<(
        u64,
        Settings,
        usize,
        Vec<creabim_services::resize::Proposal>,
    )>,
    floor_props: Option<(
        u64,
        Settings,
        usize,
        Vec<creabim_services::resize::Proposal>,
    )>,
}

const PAGES: [&str; 10] = [
    "Inputs",
    "Slabs and roofs",
    "Roof trusses",
    "Walls and beams",
    "Lintels",
    "Footings",
    "Checks",
    "Norm values",
    "Joist hangers",
    "Timber floor",
];

/// The page of the timber floor's check (George 2026-12-20).
const FLOOR_PAGE: usize = 9;

/// The page of the joist hangers.
const HANGER_PAGE: usize = 8;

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
            "hangers" => {
                self.statics_action("statics", "loads");
                if let Some(st) = self.statics.as_mut() {
                    st.page = HANGER_PAGE;
                }
            }
            "floor" => {
                self.statics_action("statics", "loads");
                if let Some(st) = self.statics.as_mut() {
                    st.page = FLOOR_PAGE;
                }
            }
            "floor-pdf" => self.floor_check_pdf(),
            // the members that do not satisfy any statics check in red,
            // in the plans and in 3D, or not
            "failing" => self.toggle_statics_failing(),
            // a hanger on every timber beam's end that butts into another
            "hangers-place" => self.place_hangers(),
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

    /// The timber floor's members checked with the window's settings (or
    /// the last written ones).
    pub(super) fn floor_rows_now(
        &self,
    ) -> (
        Settings,
        Vec<ParamTable>,
        Vec<creabim_services::floorcheck::Row>,
    ) {
        let s = self
            .statics
            .as_ref()
            .map(|st| st.s.clone())
            .or_else(|| self.saved_settings("statics"))
            .unwrap_or_default();
        let tables = self.statics_tables();
        let td = statics::take_down(self.doc.model(), &s, &tables);
        let rows = creabim_services::floorcheck::check(self.doc.model(), &s, &tables, &td);
        (s, tables, rows)
    }

    /// Save the timber floor check's protocol as a PDF next to the
    /// project: each member's criteria, its diagrams and deformed shape.
    pub(super) fn floor_check_pdf(&mut self) {
        let t = crate::i18n::tr;
        let (s, tables, rows) = self.floor_rows_now();
        if rows.is_empty() {
            self.status = t(
                "No timber floor in the model: draw its joists and beams as Floor joist under a slab.",
            );
            return;
        }
        let (ei_b, how) = creabim_services::floorcheck::deck_stiffness(&s, &tables);
        let settings = vec![
            (
                "Medzné priehyby:".to_string(),
                if s.floor_plaster {
                    "strop s omietkou (SK NA tab. 7.2: l/350, l/300, l/250)".to_string()
                } else {
                    "strop bez omietky (SK NA tab. 7.2: l/300, l/250, l/200)".to_string()
                },
            ),
            (
                "Kmitanie, limit a:".to_string(),
                format!("{} mm/kN (7.3.3, obr. 7.2)", crate::i18n::num(s.vib_a, 2)),
            ),
            (
                "Záklop (EI)b:".to_string(),
                match ei_b {
                    Some(v) => format!("{} kNm²/m – {how}", crate::i18n::num(v, 3)),
                    None => how,
                },
            ),
            (
                "Trieda prostredia:".to_string(),
                s.service_class.clamp(1, 3).to_string(),
            ),
        ];
        let project = self
            .doc
            .model()
            .project_info()
            .map(|(_, p)| p.name.clone())
            .unwrap_or_default();
        let bytes = creabim_geom::floorreport::pdf(&rows, &settings, &project);
        let default = super::with_extension(&self.path, "posudenie-tramoveho-stropu.pdf");
        let Some(out) = self.export_to(default) else {
            return;
        };
        let r = std::fs::write(&out, bytes);
        self.report(r, format!("{} {out}", t("Saved")));
    }

    /// A hanger on every timber beam's end that butts into another and
    /// has none yet: the tallest that fits, fully nailed (ETA-06/0270).
    fn place_hangers(&mut self) {
        let t = crate::i18n::tr;
        let model = self.doc.model();
        let mut tx = creabim_core::Transaction::new("Joist hangers");
        let (mut n, mut missing) = (0, 0);
        let mut ends: std::collections::BTreeMap<ElementId, Vec<usize>> = Default::default();
        for (id, end, _) in creabim_services::hangercheck::ends_to_hang(model) {
            ends.entry(id).or_default().push(end);
        }
        for (id, ends) in ends {
            let Some(before) = model.get(id).cloned() else {
                continue;
            };
            let mut after = before.clone();
            let ElementKind::Beam(b) = &mut after.kind else {
                continue;
            };
            let (w, d) = (b.width, b.depth);
            let Some(f) = b.framing.as_mut() else {
                continue;
            };
            let mut changed = false;
            for end in ends {
                if f.hangers[end].is_some() {
                    continue;
                }
                match creabim_core::hanger::suggest(w, d) {
                    Some(s) => {
                        f.hangers[end] = Some(s);
                        changed = true;
                        n += 1;
                    }
                    None => missing += 1,
                }
            }
            if changed {
                tx = tx.replace(before, after);
            }
        }
        if n == 0 {
            self.status = if missing > 0 {
                format!(
                    "{}: {missing}",
                    t("No hanger in the catalogue fits these ends")
                )
            } else {
                t("No timber beam's end butts into another without a hanger.").to_string()
            };
            return;
        }
        let r = self.doc.commit(tx);
        let mut said = format!("{}: {n}", t("Joist hangers placed"));
        if missing > 0 {
            said.push_str(&format!(
                "; {}: {missing}",
                t("no hanger in the catalogue fits")
            ));
        }
        self.report(r, said);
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
        self.fire_params = Some(super::fireparamsui::FireParamsDraft {
            tables,
            shown,
            only: Some("stat_"),
        });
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
        if st.page == HANGER_PAGE {
            let fresh =
                matches!(&st.hangers, Some((r, s, k, _)) if *r == rev && *s == st.s && *k == tk);
            if !fresh {
                let model = self.doc.model();
                // the roof's members take their forces from the roof check
                let on_roof = creabim_core::hanger::hangers(model)
                    .iter()
                    .any(|h| !td.beams.iter().any(|b| b.id == h.member));
                let roof = on_roof.then(|| self.roof_check_now());
                let rc = roof.as_ref().map(|r| r.1.clone());
                let rows =
                    creabim_services::hangercheck::check(model, &st.s, &tables, &td, rc.as_ref());
                // a hanger put in place of one that fails is a new one
                let new = st.s.for_new();
                let rc_new = match &roof {
                    Some((s, ..)) if st.s.existing => {
                        Some(creabim_services::roofcheck::check(model, &new, s, &tables))
                    }
                    _ => rc,
                };
                let props = creabim_services::hangercheck::proposals(
                    model,
                    &new,
                    &tables,
                    &td,
                    rc_new.as_ref(),
                    &rows,
                );
                st.hangers = Some((rev, st.s.clone(), tk, rows));
                st.hanger_props = Some((rev, st.s.clone(), tk, props));
            }
        }
        let hanger_rows = st.hangers.as_ref().map(|h| h.3.clone()).unwrap_or_default();
        let hanger_props = st
            .hanger_props
            .as_ref()
            .map(|h| h.3.clone())
            .unwrap_or_default();
        if st.page == CHECKS_PAGE || st.page == 5 {
            let fresh =
                matches!(&st.proposals, Some((r, s, k, _)) if *r == rev && *s == st.s && *k == tk);
            if !fresh {
                let model = self.doc.model();
                let fc = creabim_services::foundation::check(model, &td, &tables, &st.s);
                let mut props =
                    creabim_services::foundation::proposals(model, &td, &tables, &st.s, &fc);
                let cc = creabim_services::rccolumn::check_columns(model, &td, &tables, &st.s);
                props.extend(creabim_services::rccolumn::proposals(
                    model, &td, &tables, &st.s, &cc,
                ));
                st.proposals = Some((rev, st.s.clone(), tk, props));
            }
        }
        let check_props = st
            .proposals
            .as_ref()
            .map(|h| h.3.clone())
            .unwrap_or_default();
        if st.page == FLOOR_PAGE {
            let fresh =
                matches!(&st.floor, Some((r, s, k, _)) if *r == rev && *s == st.s && *k == tk);
            if !fresh {
                let rows =
                    creabim_services::floorcheck::check(self.doc.model(), &st.s, &tables, &td);
                let props = creabim_services::floorcheck::proposals(
                    self.doc.model(),
                    &st.s,
                    &tables,
                    &td,
                    &rows,
                );
                st.floor = Some((rev, st.s.clone(), tk, rows));
                st.floor_props = Some((rev, st.s.clone(), tk, props));
            }
        }
        let floor_rows = st.floor.as_ref().map(|h| h.3.clone()).unwrap_or_default();
        let floor_props = st
            .floor_props
            .as_ref()
            .map(|h| h.3.clone())
            .unwrap_or_default();
        let mut take: Option<creabim_services::resize::Proposal> = None;
        let mut pick_many: Option<Vec<ElementId>> = None;
        let floor_found = creabim_services::floorcheck::results(&floor_rows, &st.s);
        let floor_written = self.is_written(&floor_found);
        let mut write_floor = false;
        let mut floor_pdf = false;
        let mut place = false;
        let found = statics::results(self.doc.model(), &td, &tables, &st.s).with_settings(&st.s);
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
        let by = statics::Assessment::new(model, &tables, &st.s);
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
                        lines(ui, "statics.walls", &td.walls, &by, &st.s, &td, &mut pick);
                        if !td.beams.is_empty() {
                            ui.add_space(8.0);
                            ui.strong(t("Beams"));
                            lines(ui, "statics.beams", &td.beams, &by, &st.s, &td, &mut pick);
                        }
                        if !td.columns.is_empty() {
                            ui.add_space(8.0);
                            ui.strong(t("Columns"));
                            points(ui, "statics.columns", &td.columns, &by, &st.s, &td, &mut pick);
                        }
                    }
                    4 => lines(ui, "statics.lintels", &td.lintels, &by, &st.s, &td, &mut pick),
                    5 => {
                        let footing_props: Vec<_> = check_props
                            .iter()
                            .filter(|p| {
                                p.ids.iter().any(|id| {
                                    td.footings.iter().any(|f| f.id == *id)
                                        || td.pads.iter().any(|f| f.id == *id)
                                })
                            })
                            .cloned()
                            .collect();
                        proposals_ui(ui, &footing_props, &mut take, &mut pick_many);
                        ui.strong(t("Strip footings"));
                        lines(ui, "statics.footings", &td.footings, &by, &st.s, &td, &mut pick);
                        ui.add_space(8.0);
                        ui.strong(t("Pad footings"));
                        points(ui, "statics.pads", &td.pads, &by, &st.s, &td, &mut pick);
                        footing_note(ui, &td, &st.s);
                    }
                    CHECKS_PAGE => {
                        proposals_ui(ui, &check_props, &mut take, &mut pick_many);
                        checks_page(ui, model, &td, &tables, &st.s)
                    }
                    HANGER_PAGE => {
                        proposals_ui(ui, &hanger_props, &mut take, &mut pick_many);
                        hangers_page(ui, &hanger_rows, &mut pick, &mut place)
                    }
                    FLOOR_PAGE => floor_page(
                        &floor_props,
                        &mut take,
                        &mut pick_many,
                        ui,
                        &floor_rows,
                        &mut st.s,
                        &tables,
                        floor_written,
                        &mut write_floor,
                        &mut floor_pdf,
                        &mut pick,
                    ),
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
        if write_floor && !floor_rows.is_empty() {
            self.write_results_said(floor_found);
        }
        if let Some(id) = pick {
            self.selection.only(id);
            self.frame_selection();
        }
        if let Some(ids) = pick_many {
            self.selection.clear();
            self.selection.extend(ids, false);
            self.frame_selection();
        }
        if let Some(p) = take {
            self.take_proposal(&p);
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
        if floor_pdf {
            self.floor_check_pdf();
        }
        if place {
            self.place_hangers();
        }
    }
}

/// The sizes a check proposes for what does not pass (George
/// 2026-12-20): each with its button that takes it over into the model;
/// the model is never changed without it.
pub(super) fn proposals_ui(
    ui: &mut egui::Ui,
    props: &[creabim_services::resize::Proposal],
    take: &mut Option<creabim_services::resize::Proposal>,
    pick: &mut Option<Vec<ElementId>>,
) {
    let t = crate::i18n::tr;
    if props.is_empty() {
        return;
    }
    let warn = ui.visuals().warn_fg_color;
    egui::Frame::group(ui.style()).show(ui, |ui| {
        ui.strong(t("Smallest size that passes"));
        for p in props {
            ui.horizontal_wrapped(|ui| {
                if ui
                    .link(&p.name)
                    .on_hover_text(t("Select it in the model"))
                    .clicked()
                {
                    *pick = Some(p.ids.clone());
                }
                match (&p.to, p.util) {
                    (Some(to), u) => {
                        ui.label(format!("{}, {}:", p.from, t("size proposal")));
                        ui.strong(to);
                        if let Some(u) = u {
                            ui.label(format!("({} {})", t("utilisation"), f2(u)));
                        }
                        if ui
                            .button(t("Take over"))
                            .on_hover_text(t("Change it in the model to the proposed size (undo with Ctrl+Z); the check is computed again"))
                            .clicked()
                        {
                            *take = Some(p.clone());
                        }
                    }
                    (None, _) => {
                        ui.label(&p.from);
                    }
                }
            });
            if !p.note.is_empty() {
                ui.colored_label(warn, format!("   {}", p.note));
            }
        }
        ui.weak(t("Each size is tried by computing the check again with it (its own weight and stiffness included): timber from the sawn sizes of STN 49 1111, KVH and glulam made to measure (GL grades), cast footings and columns by 50 mm, hangers from the catalogue. Only proposed: nothing changes until you take it over."));
    });
    ui.add_space(6.0);
}

impl CreaBimApp {
    /// Take over a proposed size into the model.
    pub(super) fn take_proposal(&mut self, p: &creabim_services::resize::Proposal) {
        let t = crate::i18n::tr;
        let Some(tx) = p.transaction(self.doc.model()) else {
            self.status = t("Nothing to change: the proposal is no longer current.").to_string();
            return;
        };
        let r = self.doc.commit(tx);
        self.report(
            r,
            format!(
                "{}: {}, {}",
                t("Size taken over"),
                p.name,
                p.to.clone().unwrap_or_default()
            ),
        );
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

const HELP_SITE: &str = "Where the building is: the project's latitude and longitude (Project › Information), else its S-JTSK point from the map downloader. The button takes the snow and wind zones from the zone maps of the national annexes at that point.";
const HELP_SNOW_ZONE: &str = "The zone of the snow map of STN EN 1991-1-3/NA (1–5). sk = a + A/b, A = the altitude of the site (NA.2.8, tab. NA.1). Near the border of two zones read it in the national annex's map.";
const HELP_SNOW_REGION: &str = "The region of the map of exceptional snow of STN EN 1991-1-3/NA (C.15-NA, 1–4). sAd = Cesl·sk with Cesl by tab. NA.3; the roof's snow of the accidental situation is μ1·Ce·Ct·sAd (4.3). It is checked with the partial factors of the accidental situation of STN EN 1990. Where the map shows no value choose that it is not considered.";
const HELP_EXISTING: &str = "By which equation of STN EN 1990 the ultimate loads are combined (STN EN 1990/NA1/Z1:2024, NA.2.4): new structures by (6.10), the assessment of existing ones by (6.10a) and (6.10b), the worse of the two. In a renovation only the elements marked as existing (or demolished) are taken so; a frame with a new member counts as new. Proposed larger sizes are always checked as new.";
const HELP_ALTITUDE: &str = "The altitude A of the site in m above sea level, for the snow sk = a + A/b and the wind zone. By default the project's ±0,000 (Project › Information); set it by hand when the terrain at the building differs.";
const HELP_WIND_ZONE: &str = "Wind zone (CSS 01/2026 III-5.3): 1 = vb,0 24 m/s and 2 = 26 m/s by the map of STN EN 1991-1-4/NA; 3 = 700–1300 m above sea level (30 m/s), 4 = above 1300 m (33 m/s). Above 700 m in rugged terrain the map asks for a special assessment.";
const HELP_CE: &str = "Exposure coefficient Ce (STN EN 1991-1-3, tab. 5.1). Windswept 0,8: flat open land exposed on all sides, with little or no shelter from terrain, buildings or trees. Normal 1,0: the wind does not blow the snow off the roof much, because of the terrain, other buildings or trees. Sheltered 1,2: the building is much lower than the terrain around it or surrounded by high trees or higher buildings.";
const HELP_TERRAIN: &str = "Terrain category (STN EN 1991-1-4, tab. 4.1; R. Hlinka, ŽU): 0 sea or coast – not used in Slovakia; I lakes and flat horizontal land without obstacles; II land with low vegetation and isolated obstacles; III land covered with vegetation or buildings (villages, forest, suburbs); IV land with at least 15 % covered by buildings higher than 15 m. The terrain on the windward side decides.";

/// What a terrain category of STN EN 1991-1-4, tab. 4.1 means (the
/// wording of [`HELP_TERRAIN`], one category each).
fn terrain_meaning(key: &str) -> Option<&'static str> {
    Some(match key {
        "0" => "sea or coast – not used in Slovakia",
        "I" => "lakes and flat horizontal land without obstacles",
        "II" => "land with low vegetation and isolated obstacles",
        "III" => "land covered with vegetation or buildings (villages, forest, suburbs)",
        "IV" => "land with at least 15 % covered by buildings higher than 15 m",
        _ => return None,
    })
}

const TERRAIN_NOTE: &str = "STN EN 1991-1-4, tab. 4.1: the terrain on the windward side decides; a lower category means more wind.";

/// The zone maps as read, or why not.
type ReadMaps = std::sync::Arc<Result<zonemap::ZoneMaps, String>>;

/// The zone maps (private file [`zonemap::FILE`] in the norm tables'
/// folder or the settings folder), read once per folder.
fn zone_maps() -> ReadMaps {
    use std::sync::{Arc, Mutex};
    static CACHE: Mutex<Option<(Vec<std::path::PathBuf>, ReadMaps)>> = Mutex::new(None);
    let dirs: Vec<std::path::PathBuf> = super::normtablesui::saved_folder()
        .into_iter()
        .chain(crate::files::settings_dir())
        .collect();
    let mut c = CACHE.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((d, m)) = c.as_ref() {
        if *d == dirs {
            return m.clone();
        }
    }
    let read = dirs
        .iter()
        .map(|d| d.join(zonemap::FILE))
        .find(|f| f.is_file())
        .ok_or_else(|| {
            format!(
                "{} – {}",
                zonemap::FILE,
                crate::i18n::tr("not in the folder of the norm tables")
            )
        })
        .and_then(|f| {
            std::fs::read_to_string(&f)
                .map_err(|e| e.to_string())
                .and_then(|text| zonemap::ZoneMaps::parse(&text))
        });
    let m = Arc::new(read);
    *c = Some((dirs, m.clone()));
    m
}

/// The site in WGS84 degrees and where it came from.
fn site_wgs84(model: &creabim_core::Model) -> Option<(f64, f64, &'static str)> {
    let (_, p) = model.project_info()?;
    if let (Some(lat), Some(lon)) = (p.latitude, p.longitude) {
        return Some((lat, lon, "Project › Information"));
    }
    let [e, n] = p.sjtsk?;
    let (lat, lon) = creabim_exchange::kataster::jtsk_to_wgs84(e, n);
    Some((lat, lon, "S-JTSK of the project"))
}

/// The zones at the site: (snow zone, sAd, vb,0 hit, wind zone).
struct SiteZones {
    sk: Option<zonemap::Hit>,
    sad: Option<zonemap::Hit>,
    vb0: Option<zonemap::Hit>,
    wind: Option<u32>,
}

fn site_zones(maps: &zonemap::ZoneMaps, lat: f64, lon: f64, altitude: f64) -> SiteZones {
    let vb0 = maps.at("vb0", lat, lon);
    SiteZones {
        sk: maps.at("sk", lat, lon),
        sad: maps.at("sAd", lat, lon),
        wind: vb0.as_ref().map(|h| zonemap::wind_zone(h.zone, altitude)),
        vb0,
    }
}

/// New or existing (George 2026-12-23): the equation of STN EN 1990 the
/// elements are checked by.
fn structure_row(
    ui: &mut egui::Ui,
    s: &mut Settings,
    tables: &[ParamTable],
    model: &creabim_core::Model,
) {
    use creabim_core::reno;
    let t = crate::i18n::tr;
    ui.vertical(|ui| {
        ui.horizontal(|ui| {
            ui.radio_value(&mut s.existing, false, t("new"))
                .on_hover_text(t(HELP_EXISTING));
            ui.radio_value(&mut s.existing, true, t("existing (assessed)"))
                .on_hover_text(t(HELP_EXISTING));
        });
        let said = match (s.existing, reno::in_use(model)) {
            (false, false) => None,
            (false, true) => Some("The project is a renovation: choose existing to check what stands now by (6.10a) and (6.10b)."),
            (true, false) => Some("All elements by (6.10a) and (6.10b)."),
            (true, true) => Some("A renovation: the elements marked as existing by (6.10a) and (6.10b), the new ones as new structures."),
        };
        if let Some(said) = said {
            ui.add(egui::Label::new(egui::RichText::new(t(said)).weak()).wrap());
        }
        if s.existing && statics::value(tables, statics::T_COMBINATION, "xi", "value").is_none() {
            ui.colored_label(
                ui.visuals().warn_fg_color,
                t("ξ of the equation (6.10b) is missing in the norm values"),
            );
        }
    });
}

fn site_row(
    ui: &mut egui::Ui,
    s: &mut Settings,
    tables: &[ParamTable],
    model: &creabim_core::Model,
    altitude: f64,
) {
    let t = crate::i18n::tr;
    let warn = ui.visuals().warn_fg_color;
    ui.vertical(|ui| {
        let Some((lat, lon, from)) = site_wgs84(model) else {
            ui.weak(t("not set: the latitude and longitude in Project › Information, or the map documents with the S-JTSK point"));
            return;
        };
        ui.label(format!(
            "{}° N, {}° E ({})",
            crate::i18n::num(lat, 5),
            crate::i18n::num(lon, 5),
            t(from)
        ));
        let maps = zone_maps();
        let maps = match maps.as_ref() {
            Ok(m) => m,
            Err(e) => {
                ui.colored_label(warn, format!("{}: {e}", t("Zone maps")));
                return;
            }
        };
        let z = site_zones(maps, lat, lon, altitude);
        if z.sk.is_none() && z.vb0.is_none() {
            ui.colored_label(warn, t("the site is outside the zone maps of Slovakia"));
            return;
        }
        let hit = |h: &Option<zonemap::Hit>, f: &dyn Fn(&zonemap::Hit) -> String| {
            h.as_ref().map_or("—".to_string(), |h| {
                let mut x = f(h);
                if h.near() {
                    x += &format!(" ⚠ {} {} km", t("another zone at"), crate::i18n::num(h.edge_km, 1));
                }
                x
            })
        };
        ui.label(format!(
            "{}: {}  ·  sAd: {}  ·  vb,0: {}",
            t("snow zone"),
            hit(&z.sk, &|h| h.zone.to_string()),
            hit(&z.sad, &|h| if h.value == "N/A" { t("not considered") } else { h.zone.to_string() }),
            hit(&z.vb0, &|h| format!("{} m/s, {} {}", h.value, t("wind zone"), z.wind.unwrap_or(h.zone))),
        ));
        if [&z.sk, &z.sad, &z.vb0].iter().any(|h| h.as_ref().is_some_and(|h| h.near())) {
            ui.colored_label(warn, t("Near the border of a zone: check it in the map of the national annex."));
        }
        let has = |id: &str, k: &str| statics::keys(tables, id).iter().any(|x| x.0 == k);
        let snow = z.sk.as_ref().map(|h| h.zone.to_string()).filter(|k| has(statics::T_SNOW_ZONES, k));
        let wind = z.wind.map(|w| w.to_string()).filter(|k| has(statics::T_WIND_ZONES, k));
        let region = z
            .sad
            .as_ref()
            .map(|h| {
                if h.value == "N/A" {
                    statics::NO_REGION.to_string()
                } else {
                    h.zone.to_string()
                }
            })
            .filter(|k| k == statics::NO_REGION || has(statics::T_SNOW_EXCEPTIONAL, k));
        let same = snow.as_ref().is_none_or(|k| *k == s.snow_zone)
            && region.as_ref().is_none_or(|k| *k == s.snow_region)
            && wind.as_ref().is_none_or(|k| *k == s.wind_zone);
        if ui
            .add_enabled(
                !same && (snow.is_some() || region.is_some() || wind.is_some()),
                egui::Button::new(t("Fill in by the site")),
            )
            .on_hover_text(t("Sets the snow zone, the region of exceptional snow and the wind zone from the maps at the site (the wind zone rises with the altitude)"))
            .clicked()
        {
            if let Some(k) = snow {
                s.snow_zone = k;
            }
            if let Some(k) = region {
                s.snow_region = k;
            }
            if let Some(k) = wind {
                s.wind_zone = k;
            }
        }
    });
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
    let altitude = s.altitude.unwrap_or(td.altitude);
    egui::Grid::new("statics.inputs")
        .num_columns(2)
        .spacing([12.0, 6.0])
        .show(ui, |ui| {
            ui.label(t("The structure"))
                .on_hover_text(t(HELP_EXISTING));
            structure_row(ui, s, tables, model);
            ui.end_row();
            ui.label(t("Site of the building"))
                .on_hover_text(t(HELP_SITE));
            site_row(ui, s, tables, model, altitude);
            ui.end_row();
            ui.label(t("Snow zone (map of STN EN 1991-1-3/NA)"))
                .on_hover_text(t(HELP_SNOW_ZONE));
            choose(
                ui,
                "statics.snow",
                &mut s.snow_zone,
                &snow_rows,
                Some("not set"),
            );
            ui.end_row();
            ui.label(t("Altitude of the site"))
                .on_hover_text(t(HELP_ALTITUDE));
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
                Some(v) => format!("{} kN/m²  (sk = a + A/b, STN EN 1991-1-3/NA1, tab. NA.1)", f2(v)),
                None => t("set the snow zone"),
            });
            ui.end_row();
            ui.label(t("Region of exceptional snow (map C.15-NA)"))
                .on_hover_text(t(HELP_SNOW_REGION));
            let regions: Vec<(String, String)> =
                std::iter::once((statics::NO_REGION.to_string(), t("not considered")))
                    .chain(
                        zones(statics::T_SNOW_EXCEPTIONAL)
                            .into_iter()
                            .map(|(k, _)| (k, String::new())),
                    )
                    .collect();
            choose(
                ui,
                "statics.snow_region",
                &mut s.snow_region,
                &regions,
                Some("not set"),
            );
            ui.end_row();
            ui.label(t("Exceptional snow on the ground sAd"));
            ui.label(if s.snow_region == statics::NO_REGION {
                t("not considered")
            } else {
                match td.s_ad(tables, s) {
                    Some(v) => format!(
                        "{} kN/m²  (sAd = Cesl·sk, STN EN 1991-1-3/NA1, tab. NA.3)",
                        f2(v)
                    ),
                    None if s.snow_region.is_empty() => t("set the region"),
                    None if td.sk.is_none() => t("set the snow zone"),
                    None => t("the norm's value is missing"),
                }
            });
            ui.end_row();
            ui.label(t("Wind zone")).on_hover_text(t(HELP_WIND_ZONE));
            let wind = zones(statics::T_WIND_ZONES)
                .into_iter()
                .map(|(k, _)| (k, String::new()))
                .collect::<Vec<_>>();
            choose(ui, "statics.wind", &mut s.wind_zone, &wind, Some("not set"));
            ui.end_row();
            ui.label(t("Site for snow (Ce)")).on_hover_text(t(HELP_CE));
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
            ui.label(t("Terrain category (wind)"))
                .on_hover_text(t(HELP_TERRAIN));
            // each category with what it means, so the norm needn't be
            // looked up (George 2026-12-13)
            let terrain: Vec<_> = statics::keys(tables, statics::T_WIND_TERRAIN)
                .into_iter()
                .map(|(k, text)| match terrain_meaning(&k) {
                    Some(m) => (k, t(m).to_string()),
                    None => (k, text),
                })
                .collect();
            ui.vertical(|ui| {
                choose(ui, "statics.terrain", &mut s.terrain, &terrain, Some("not set"));
                ui.add(egui::Label::new(egui::RichText::new(t(TERRAIN_NOTE)).weak()).wrap());
            });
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
            // a walkable and storage strip on the trusses (George 2026-12-10)
            ui.label(t("Walkable / storage strip on the trusses"))
                .on_hover_text(t("A floor laid on the bottom chords in the middle of each common and girder truss: its width (0: none), its imposed load and its own weight go onto the trusses"));
            ui.horizontal(|ui| {
                ui.add(
                    egui::DragValue::new(&mut s.attic_width)
                        .range(0.0..=20.0)
                        .speed(0.05)
                        .max_decimals(2)
                        .suffix(" m"),
                );
                if s.attic_width > 0.0 {
                    let mut own = s.attic_qk.is_some();
                    if !own {
                        choose(
                            ui,
                            "statics.attic_use",
                            &mut s.attic_use,
                            &statics::keys(tables, statics::T_IMPOSED),
                            None,
                        );
                    }
                    if ui.checkbox(&mut own, t("own qk")).changed() {
                        s.attic_qk = own.then_some(
                            statics::value(tables, statics::T_IMPOSED, &s.attic_use, "qk").unwrap_or(0.0),
                        );
                    }
                    if let Some(q) = s.attic_qk.as_mut() {
                        ui.add(
                            egui::DragValue::new(q)
                                .range(0.0..=50.0)
                                .speed(0.05)
                                .max_decimals(2)
                                .suffix(" kN/m²"),
                        );
                    }
                }
            });
            ui.end_row();
            if s.attic_width > 0.0 {
                ui.label(t("Its floor's own weight (boards)"));
                ui.add(
                    egui::DragValue::new(&mut s.attic_g)
                        .range(0.0..=5.0)
                        .speed(0.01)
                        .max_decimals(3)
                        .suffix(" kN/m²"),
                );
                ui.end_row();
            }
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
            ui.label(t("Stirrups of RC lintels, beams and columns"));
            egui::ComboBox::from_id_salt("statics.stirrup")
                .selected_text(format!("Ø{:.0}", s.stirrup))
                .show_ui(ui, |ui| {
                    for d in [6.0, 8.0, 10.0] {
                        ui.selectable_value(&mut s.stirrup, d, format!("Ø{d:.0}"));
                    }
                });
            ui.end_row();
            ui.label(t("Least diameter of the longitudinal bars"));
            egui::ComboBox::from_id_salt("statics.bar_min")
                .selected_text(if s.bar_min <= 8.0 {
                    t("by the calculation only")
                } else {
                    format!("Ø{:.0}", s.bar_min)
                })
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut s.bar_min, 8.0, t("by the calculation only"));
                    for d in [10.0, 12.0, 14.0, 16.0] {
                        ui.selectable_value(&mut s.bar_min, d, format!("Ø{d:.0}"));
                    }
                })
                .response
                .on_hover_text(t("STN EN 1992-1-1 sets no least diameter for lintels and ring beams: the check picks the least steel that holds"));
            ui.end_row();
            ui.label(t("Largest aggregate of the concrete dg"));
            ui.add(
                egui::DragValue::new(&mut s.aggregate)
                    .range(4.0..=32.0)
                    .speed(1.0)
                    .suffix(" mm"),
            );
            ui.end_row();
            ui.label(t("Exposure class of columns outside the walls"));
            choose(
                ui,
                "statics.col_xc",
                &mut s.col_exposure_out,
                &statics::keys(tables, statics::T_CONCRETE_COVER),
                None,
            );
            ui.end_row();
            ui.label(t("Relative humidity round RC columns (in walls / outside)"));
            ui.horizontal(|ui| {
                ui.add(
                    egui::DragValue::new(&mut s.col_rh_in)
                        .range(20.0..=100.0)
                        .speed(1.0)
                        .suffix(" %"),
                );
                ui.add(
                    egui::DragValue::new(&mut s.col_rh_out)
                        .range(20.0..=100.0)
                        .speed(1.0)
                        .suffix(" %"),
                );
            });
            ui.end_row();
            ui.label(t("Concrete's age when loaded t0 / cement class"))
                .on_hover_text(t("For the creep of RC columns (STN EN 1992-1-1, annex B)"));
            ui.horizontal(|ui| {
                ui.add(
                    egui::DragValue::new(&mut s.col_t0)
                        .range(1.0..=365.0)
                        .speed(1.0)
                        .suffix(" d"),
                );
                egui::ComboBox::from_id_salt("statics.cement")
                    .selected_text(s.col_cement.clone())
                    .show_ui(ui, |ui| {
                        for c in ["S", "N", "R"] {
                            ui.selectable_value(&mut s.col_cement, c.to_string(), c);
                        }
                    });
            });
            ui.end_row();
            ui.label(t("Column feet fixed in their pads"));
            ui.checkbox(&mut s.col_base_fixed, "")
                .on_hover_text(t("Off: a column's foot is a hinge (on the safe side for the frame); a free-standing column with no wall to lean on needs it fixed"));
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
            soil_rows(ui, &mut s.soil, &mut s.ground_rd, tables);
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
    by: &statics::Assessment,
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
            row.cell(|ui| match r.base.design(by.tables(r.id), &cat, snow) {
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

/// Columns and pad footings: what each carries, kN, a pad's pressure.
fn points(
    ui: &mut egui::Ui,
    id: &str,
    rows: &[statics::PointRow],
    by: &statics::Assessment,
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
    let pads = rows.iter().any(|r| r.kind == statics::PointKind::Pad);
    let mut cols = vec![
        Col::text("Element"),
        Col::text("Storey"),
        Col::text("Size"),
        Col::num("From above G", "kN"),
        Col::num("Own weight", "kN"),
        Col::num("Gk", "kN"),
        Col::num("Qk", "kN"),
        Col::num("Sk", "kN"),
        Col::num("Design Ed", "kN"),
    ];
    if pads {
        cols.push(Col::num("σ (charact.)", "kPa"));
    }
    cols.push(Col::text("Note"));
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
            row.text(r.size.clone());
            row.text(f2(r.top.g));
            row.text(f2(r.own));
            row.text(f2(r.base.g));
            row.text(opt(r.base.q));
            row.text(opt(r.base.s));
            row.cell(|ui| match r.base.design(by.tables(r.id), &cat, snow) {
                Some(d) => {
                    ui.label(f2(d));
                }
                None => {
                    ui.weak(crate::i18n::tr("from the norm"));
                }
            });
            if pads {
                row.text(r.sigma().map(f2).unwrap_or_default());
            }
            row.text(r.notes.join("; "));
        },
        None,
    );
}

/// An optional value: a box to give it, then its field.
fn opt_value(
    ui: &mut egui::Ui,
    v: &mut Option<f64>,
    range: std::ops::RangeInclusive<f64>,
    speed: f64,
    suffix: &str,
    start: f64,
) {
    let mut on = v.is_some();
    if ui.checkbox(&mut on, "").changed() {
        *v = on.then_some(start);
    }
    if let Some(x) = v {
        ui.add(
            egui::DragValue::new(x)
                .range(range)
                .speed(speed)
                .suffix(suffix),
        );
    }
}

/// The ground under the footings from the geological survey (STN 73
/// 1001), rows of the settings' grid.
fn soil_rows(
    ui: &mut egui::Ui,
    soil: &mut creabim_services::foundation::Soil,
    ground_rd: &mut Option<f64>,
    tables: &[ParamTable],
) {
    use creabim_services::foundation;
    let t = crate::i18n::tr;
    let tip = t("From the engineering-geological survey; the footings are checked by STN 73 1001");
    ui.label(t("Soil under the footings (STN 72 1001 class)"))
        .on_hover_text(tip.clone());
    choose(
        ui,
        "statics.soil",
        &mut soil.class,
        &foundation::classes(tables),
        Some("not set"),
    );
    ui.end_row();
    ui.label(t("Assumed soil (no survey yet)"));
    if ui
        .checkbox(&mut soil.assumed, t("prescribed in the summary report B; to be verified before the footings are cast"))
        .on_hover_text(t("The report B (7, Foundations) states the soil and its values the footings were checked with, and that they are to be recalculated if the soil found differs. It takes the settings written with Write the results into the model."))
        .changed()
        && soil.assumed
    {
        // a statician's report: Rdt 250 kPa, min. 1,00 m into the
        // original ground – what nothing else is given starts from
        if ground_rd.is_none() {
            *ground_rd = Some(foundation::PRESCRIBED_RD);
        }
        if soil.natural_depth.is_none() {
            soil.natural_depth = Some(foundation::PRESCRIBED_DEPTH);
        }
    }
    ui.end_row();
    let presets = foundation::presets(tables);
    if !presets.is_empty() {
        ui.label(t("Fill the soil from guiding values"))
            .on_hover_text(t("Guiding values by class and consistency or density (c and Rdt in kPa, Edef in MPa). The lower bound of a range is taken; what a row does not give is cleared and has to be entered. With Rd ticked, a row's tabular Rdt replaces it."));
        let mut chosen: Option<usize> = None;
        egui::ComboBox::from_id_salt("statics.soil_preset")
            .selected_text(t("choose…"))
            .width(420.0)
            .show_ui(ui, |ui| {
                for (i, p) in presets.iter().enumerate() {
                    if ui.selectable_label(false, p.label()).clicked() {
                        chosen = Some(i);
                    }
                }
            });
        if let Some(i) = chosen {
            presets[i].apply(soil);
            // a prescribed Rd becomes the soil's tabular Rdt, where its
            // source gives one
            if let (Some(r), true) = (presets[i].rdt, ground_rd.is_some()) {
                *ground_rd = Some(r);
            }
        }
        ui.end_row();
    }
    ui.label(t("Least depth below the original ground"))
        .on_hover_text(t("Prescribed with the bearing Rd: the underside at least this deep in the undisturbed ground (a statician's report: Rdt = 250 kPa at min. 1,00 m into the original ground). Measured from the original terrain, else the adjusted one."));
    ui.horizontal(|ui| {
        opt_value(
            ui,
            &mut soil.natural_depth,
            0.1..=10.0,
            0.05,
            " m",
            foundation::PRESCRIBED_DEPTH,
        )
    });
    ui.end_row();
    ui.label(t("Soil's description from the survey"));
    ui.add(egui::TextEdit::singleline(&mut soil.description).desired_width(320.0));
    ui.end_row();
    ui.label(t("Unit weight of the soil γ"));
    ui.horizontal(|ui| opt_value(ui, &mut soil.gamma, 10.0..=25.0, 0.1, " kN/m³", 19.0));
    ui.end_row();
    if soil.is_rock() {
        ui.label(t("Rock strength σc / density of its joints"));
        ui.horizontal(|ui| {
            opt_value(ui, &mut soil.sigma_c, 0.1..=300.0, 0.1, " MPa", 5.0);
            choose(
                ui,
                "statics.joints",
                &mut soil.joints,
                &statics::keys(tables, foundation::T_ROCK_P),
                Some("not set"),
            );
        });
        ui.end_row();
    } else {
        ui.label(t("Angle of internal friction φk / cohesion ck"));
        ui.horizontal(|ui| {
            opt_value(ui, &mut soil.phi, 0.0..=45.0, 0.1, " °", 20.0);
            opt_value(ui, &mut soil.c, 0.0..=200.0, 0.5, " kPa", 0.0);
        });
        ui.end_row();
        ui.label(t("Undrained shear strength cu")).on_hover_text(t(
            "Given, the undrained bearing (9) is checked too and the smaller Rd governs",
        ));
        ui.horizontal(|ui| opt_value(ui, &mut soil.cu, 0.0..=500.0, 0.5, " kPa", 50.0));
        ui.end_row();
        ui.label(t("Deformation modulus Edef / Poisson's ratio ν"))
            .on_hover_text(t("For the settlement (STN 73 1001, 4.2.2)"));
        ui.horizontal(|ui| {
            opt_value(ui, &mut soil.edef, 0.5..=500.0, 0.1, " MPa", 5.0);
            opt_value(ui, &mut soil.nu, 0.1..=0.49, 0.005, "", 0.35);
        });
        ui.end_row();
        if soil.class.trim().starts_with('F') {
            ui.label(t("Not overconsolidated, of soft or stiff consistency"))
                .on_hover_text(t(
                    "With Edef under 4 MPa the factor m is 0,1 (STN 73 1001, tab. 1)",
                ));
            ui.checkbox(&mut soil.soft, "");
            ui.end_row();
        }
    }
    ui.label(t("Groundwater level"))
        .on_hover_text(t("Against ±0,000; none: out of the footings' reach"));
    ui.horizontal(|ui| opt_value(ui, &mut soil.water, -30.0..=10.0, 0.01, " m", -2.0));
    ui.end_row();
    ui.label(t("Adjusted terrain where the model has none"))
        .on_hover_text(t(
            "Against ±0,000; the depth of the footings is measured from it",
        ));
    ui.horizontal(|ui| opt_value(ui, &mut soil.terrain, -10.0..=10.0, 0.01, " m", -0.15));
    ui.end_row();
    ui.label(t("Original terrain (for the settlement)"))
        .on_hover_text(t("Against ±0,000; none: the adjusted terrain"));
    ui.horizontal(|ui| opt_value(ui, &mut soil.original, -10.0..=10.0, 0.01, " m", -0.15));
    ui.end_row();
    ui.label(t("Least depth of the footings"));
    ui.horizontal(|ui| {
        ui.checkbox(&mut soil.frost_protected, t("ground protected from frost"));
        ui.checkbox(&mut soil.unstable, t("volume-unstable soil"));
    });
    ui.end_row();
    ui.label(t("Kind of building for the limit settlement"));
    choose(
        ui,
        "statics.building",
        &mut soil.building,
        &statics::keys(tables, foundation::T_SETTLE_LIM),
        Some("not set"),
    );
    ui.end_row();
    ui.label(t("Geotechnical category"))
        .on_hover_text(t("1st: simple ground and loads up to 250 kN a column, 100 kN/m a wall – the settlement is not checked (STN 73 1001, 3.2, 4.2.2(2))"));
    egui::ComboBox::from_id_salt("statics.gk")
        .selected_text(format!("{}.", soil.category))
        .show_ui(ui, |ui| {
            ui.selectable_value(&mut soil.category, 1, "1.");
            ui.selectable_value(&mut soil.category, 2, "2.");
        });
    ui.end_row();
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
                    t("given by the survey")
                ),
                _ => format!("{}: σ = {} kPa (charakt.)", f.name, f2(sigma)),
            };
            ui.label(text);
        }
    }
    for p in &td.pads {
        let Some(sigma) = p.sigma() else { continue };
        let text = match s.ground_rd {
            Some(rd) if rd > 0.0 => format!(
                "{}: σ = {} kPa (charakt.) | Rd = {} kPa – {}",
                p.name,
                f2(sigma),
                f2(rd),
                t("given by the survey")
            ),
            _ => format!("{}: σ = {} kPa (charakt.)", p.name, f2(sigma)),
        };
        ui.label(text);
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
                let warn = ui.visuals().warn_fg_color;
                for (i, (name, vals)) in c.items.iter().enumerate() {
                    if c.done {
                        // a computed element: its verdict, open for the steps
                        let verdict = vals
                            .iter()
                            .find(|v| v.0 == "Posudok")
                            .map(|v| v.1.clone())
                            .unwrap_or_default();
                        let bad = verdict.starts_with("NEVYHOVUJE") || verdict.starts_with("nedá sa");
                        let head = egui::RichText::new(format!("{name}: {verdict}"));
                        let head = if bad { head.color(warn) } else { head.strong() };
                        egui::CollapsingHeader::new(head)
                            .id_salt(("rc", i))
                            // for a shot: the element open (`CREABIM_SHOT_OPEN=<its name>`)
                            .default_open(
                                std::env::var("CREABIM_SHOT_OPEN").is_ok_and(|n| name.contains(&n)),
                            )
                            .show(ui, |ui| {
                                egui::Grid::new(("rcg", i)).num_columns(2).striped(true).show(ui, |ui| {
                                    for (k, v) in vals.iter().filter(|v| v.0 != "Posudok") {
                                        ui.label(k);
                                        if v.contains("NEVYHOVUJE") {
                                            ui.colored_label(warn, v);
                                        } else {
                                            ui.label(v);
                                        }
                                        ui.end_row();
                                    }
                                });
                            });
                        continue;
                    }
                    ui.horizontal_wrapped(|ui| {
                        ui.strong(name);
                        for (k, v) in vals {
                            ui.label(format!("{k}: {v};"));
                        }
                    });
                }
                ui.add_space(4.0);
                if !c.results.is_empty() {
                    ui.label(format!("{} {}", t("It will give:"), c.results.join(", ")));
                }
                if c.waiting.is_empty() && !c.done {
                    ui.colored_label(ui.visuals().text_color(), t("All its norm values are filled in; the calculation is to be programmed by the norm."));
                }
                for w in &c.waiting {
                    ui.colored_label(warn, format!("{}: {w}", t("Waits for")));
                }
                for n in &c.notes {
                    ui.weak(n);
                }
            });
    }
}

/// The joist hangers checked (ETA-06/0270): each with its force,
/// capacity and verdict, open for the steps.
fn hangers_page(
    ui: &mut egui::Ui,
    rows: &[creabim_services::hangercheck::Row],
    pick: &mut Option<ElementId>,
    place: &mut bool,
) {
    let t = crate::i18n::tr;
    ui.horizontal_wrapped(|ui| {
        if ui
            .button(t("Place hangers on all ends"))
            .on_hover_text(t("Every timber beam's end that butts into another timber beam gets the tallest hanger that fits its section, fully nailed; change it in the member's properties"))
            .clicked()
        {
            *place = true;
        }
    });
    ui.weak(t("Capacities by ETA-06/0270 (annex C) and ETA-04/0013 (tab. B1): R,d = kmod·R,k/γM. The forces: a floor joist's end reaction from the take-down, a roof member's from the roof check."));
    ui.add_space(4.0);
    if rows.is_empty() {
        ui.weak(t("No joist hanger in the model: set one in a timber beam's properties or place them on all ends."));
        return;
    }
    let warn = ui.visuals().warn_fg_color;
    for (i, r) in rows.iter().enumerate() {
        let verdict = match (r.ok(), r.util) {
            (Some(true), Some(u)) => format!("{} {}", t("satisfies"), f2(u)),
            (Some(false), Some(u)) => format!("{} {}", t("DOES NOT SATISFY"), f2(u)),
            _ => t("waits").to_string(),
        };
        let head = egui::RichText::new(format!(
            "{} – {} {}: {}, {}",
            r.name,
            t("hangs on"),
            r.header,
            r.product,
            verdict
        ));
        let head = if r.ok() == Some(true) {
            head.strong()
        } else {
            head.color(warn)
        };
        let resp = egui::CollapsingHeader::new(head)
            .id_salt(("hanger", i))
            .default_open(std::env::var("CREABIM_SHOT_OPEN").is_ok_and(|n| r.name.contains(&n)))
            .show(ui, |ui| {
                ui.label(format!("{}: {}, {}", t("Nails"), r.nailing, r.nails));
                for l in &r.lines {
                    ui.label(l);
                }
                for w in &r.waits {
                    ui.colored_label(warn, format!("{}: {w}", t("Waits for")));
                }
            });
        if resp.header_response.double_clicked() {
            *pick = Some(r.member);
        }
    }
}

/// The timber floor's joists and beams checked by STN EN 1995-1-1: one
/// row each, opened to how it was computed.
#[allow(clippy::too_many_arguments)]
fn floor_page(
    props: &[creabim_services::resize::Proposal],
    take: &mut Option<creabim_services::resize::Proposal>,
    pick_many: &mut Option<Vec<ElementId>>,
    ui: &mut egui::Ui,
    rows: &[creabim_services::floorcheck::Row],
    s: &mut Settings,
    tables: &[ParamTable],
    written: bool,
    write: &mut bool,
    pdf: &mut bool,
    pick: &mut Option<ElementId>,
) {
    let t = crate::i18n::tr;
    ui.horizontal_wrapped(|ui| {
        if super::calcresultsui::write_button(ui, written) {
            *write = true;
        }
        if ui
            .button(t("Protocol as PDF…"))
            .on_hover_text(t("The protocol of the timber floor check: each joist and beam with its criteria, the diagrams of Md and Vd and its deformed shape against the limits"))
            .clicked()
        {
            *pdf = true;
        }
        ui.checkbox(&mut s.floor_plaster, t("Plastered ceiling under the joists"))
            .on_hover_text(t("The deflection limits of SK NA tab. 7.2 for floor beams with plaster (l/350, l/300, l/250); off: without plaster (l/300, l/250, l/200)"));
    });
    ui.horizontal_wrapped(|ui| {
        ui.label(t("Vibration limit a"));
        ui.add(
            egui::DragValue::new(&mut s.vib_a)
                .range(0.5..=4.0)
                .speed(0.05)
                .max_decimals(2)
                .suffix(" mm/kN"),
        )
        .on_hover_text(t("STN EN 1995-1-1, 7.3.3 and fig. 7.2 (SK NA.2.6 keeps it): the designer's choice between 0,5 (better floor) and 4,0 mm/kN; b follows from the figure's line"));
    });
    // the deck under the floor: its stiffness across the joists (EI)b
    ui.horizontal_wrapped(|ui| {
        ui.label(t("Deck on the joists"))
            .on_hover_text(t("The boarding nailed or screwed on the joists (záklop). Its stiffness across the joists (EI)b spreads a footstep onto more joists: the stiffer, the less the floor vibrates (v by (7.6), (7.7))."));
        let kinds: [(&str, &str); 14] = [
            ("boards", "Solid timber boards"),
            ("osb3", "OSB/3"),
            ("osb4", "OSB/4"),
            ("osb2", "OSB/2"),
            ("p5", "Particleboard P5"),
            ("p4", "Particleboard P4"),
            ("p7", "Particleboard P7"),
            ("p6", "Particleboard P6"),
            ("hb_hla2", "Hardboard HB.HLA2"),
            ("mbh_la2", "Medium board MBH.LA2"),
            ("mdf_hls", "MDF.HLS"),
            ("mdf_la", "MDF.LA"),
            ("ply", "Plywood"),
            ("", "Typed (EI)b"),
        ];
        let shown = kinds
            .iter()
            .find(|k| k.0 == s.deck_kind)
            .map_or("", |k| k.1);
        egui::ComboBox::from_id_salt("statics.deck")
            .selected_text(t(shown))
            .height(500.0)
            .show_ui(ui, |ui| {
                for (k, name) in kinds {
                    ui.selectable_value(&mut s.deck_kind, k.to_string(), t(name))
                        .on_hover_text(t(match k {
                            "boards" => "Planed or tongue-and-groove boards, grain across the joists; E0,mean of their strength class (STN EN 338)",
                            "osb3" => "OSB/3 – load-bearing board for humid conditions (service class 2), the usual deck; major axis (the long side) across the joists; Em,0 by STN EN 12369-1",
                            "osb4" => "OSB/4 – heavy-duty load-bearing board for humid conditions; major axis across the joists; Em,0 by STN EN 12369-1",
                            "osb2" => "OSB/2 – load-bearing board for dry conditions only (service class 1); major axis across the joists; Em,0 by STN EN 12369-1",
                            "p5" => "Particleboard P5 (EN 312-5) – load-bearing board for humid conditions; Em by its thickness, STN EN 12369-1 tab. 5",
                            "p7" => "Particleboard P7 (EN 312-7) – heavy-duty load-bearing board for humid conditions; Em by its thickness, STN EN 12369-1 tab. 7",
                            "p6" => "Particleboard P6 (EN 312-6) – heavy-duty load-bearing board for dry conditions only (service class 1); Em by its thickness, STN EN 12369-1 tab. 6",
                            "hb_hla2" => "Hardboard HB.HLA2 (EN 622-2) – load-bearing hardboard for humid conditions; Em by its thickness, STN EN 12369-1 tab. 8",
                            "mbh_la2" => "Medium board MBH.LA2 (EN 622-3) – load-bearing medium board for dry conditions only (service class 1); Em by its thickness, STN EN 12369-1 tab. 9",
                            "mdf_hls" => "MDF.HLS (EN 622-5) – load-bearing MDF for humid conditions, there only for instantaneous or short-term loads; Em by its thickness, STN EN 12369-1 tab. 11",
                            "mdf_la" => "MDF.LA (EN 622-5) – load-bearing MDF for dry conditions only (service class 1); Em by its thickness, STN EN 12369-1 tab. 10",
                            "ply" => "Plywood (EN 636) – Em by its stiffness class E in the direction across the joists (usually the face grain), STN EN 12369-2; the class is on the maker's declaration of performance",
                            "p4" => "Particleboard P4 (EN 312-4) – load-bearing board for dry conditions only (service class 1); Em by its thickness, STN EN 12369-1 tab. 4",
                            _ => "Another deck (plywood, CLT, boards with screed acting together): type its (EI)b per m from the maker's data",
                        }));
                }
            });
        if s.deck_kind.is_empty() {
            let mut has = s.floor_ei_b.is_some();
            if ui.checkbox(&mut has, "").changed() {
                s.floor_ei_b = has.then_some(s.floor_ei_b.unwrap_or(1.0));
            }
            if let Some(v) = s.floor_ei_b.as_mut() {
                ui.add(
                    egui::DragValue::new(v)
                        .range(0.001..=10000.0)
                        .speed(0.1)
                        .max_decimals(3)
                        .suffix(" kNm²/m"),
                );
            }
        } else {
            if s.deck_kind == "boards" {
                egui::ComboBox::from_id_salt("statics.deck_grade")
                    .selected_text(s.deck_grade.clone())
                    .show_ui(ui, |ui| {
                        for g in ["C16", "C18", "C24", "C30"] {
                            ui.selectable_value(&mut s.deck_grade, g.to_string(), g);
                        }
                    });
            }
            if s.deck_kind == "ply" {
                let shown = if s.deck_grade.starts_with('E') {
                    s.deck_grade.clone()
                } else {
                    t("stiffness class")
                };
                egui::ComboBox::from_id_salt("statics.deck_ply")
                    .selected_text(shown)
                    .show_ui(ui, |ui| {
                        for n in [5, 10, 15, 20, 25, 30, 40, 50, 60, 70, 80, 90, 100, 120, 140] {
                            let g = format!("E{n}");
                            ui.selectable_value(&mut s.deck_grade, g.clone(), g);
                        }
                    })
                    .response
                    .on_hover_text(t("The stiffness class E of the plywood in the direction across the joists (EN 636, maker's declaration): Em = class × 100 MPa"));
            }
            ui.label(t("thickness"));
            ui.add(
                egui::DragValue::new(&mut s.deck_t)
                    .range(3.0..=60.0)
                    .speed(0.5)
                    .max_decimals(1)
                    .suffix(" mm"),
            );
        }
    });
    let (ei_b, how) = creabim_services::floorcheck::deck_stiffness(s, tables);
    match ei_b {
        Some(v) => ui.weak(format!(
            "(EI)b = E·t³/12 = {} kNm²/m – {how}",
            crate::i18n::num(v, 3)
        )),
        None => ui.colored_label(ui.visuals().warn_fg_color, format!("(EI)b: {how}")),
    };
    ui.weak(t("Explanation: (EI)b is how stiff the deck is when it bends across the joists, per metre of floor (E·t³/12; E the modulus of the boards along their grain or of the panel along its major axis, t its thickness). The screed or flooring above is left out, on the safe side. a is the largest deflection under 1 kN of a footstep the designer accepts (0,5 = very stiff floor, 4,0 = soft floor); b goes with it by fig. 7.2."));
    ui.weak(t("Each floor joist and beam (Floor joist) as a simple beam between its supports, the loads from the take-down: bending, shear, compression square to the grain at its bearings and deflections by STN EN 1995-1-1 + NA. Double-click a row to select the member; Write results shows the utilisation in the timber list."));
    ui.add_space(4.0);
    if rows.is_empty() {
        ui.weak(t(
            "No timber floor in the model: draw its joists and beams as Floor joist under a slab.",
        ));
        return;
    }
    proposals_ui(ui, props, take, pick_many);
    let warn = ui.visuals().warn_fg_color;
    for (i, r) in rows.iter().enumerate() {
        let verdict = match (r.waits.is_empty(), r.ok(), r.util) {
            (true, Some(true), Some(u)) => format!("{} {}", t("satisfies"), f2(u)),
            (true, Some(false), Some(u)) => format!("{} {}", t("DOES NOT SATISFY"), f2(u)),
            _ => t("waits").to_string(),
        };
        let gov = r
            .governs()
            .map(|l| format!(" – {}", l.0.split(" =").next().unwrap_or(&l.0)))
            .unwrap_or_default();
        let head = egui::RichText::new(format!(
            "{} {}, L = {} m: {}{}",
            r.name,
            r.sect,
            f2(r.span),
            verdict,
            gov
        ));
        let head = if r.ok() == Some(true) && r.waits.is_empty() {
            head.strong()
        } else {
            head.color(warn)
        };
        let resp = egui::CollapsingHeader::new(head)
            .id_salt(("floor", i))
            .default_open(std::env::var("CREABIM_SHOT_OPEN").is_ok_and(|n| r.name.contains(&n)))
            .show(ui, |ui| {
                ui.label(format!("{}: {} / {}", t("Supports"), r.ends[0], r.ends[1]));
                for l in &r.lines {
                    let over = l.1.is_some_and(|u| u > 1.0 + 1e-9);
                    let u = l.1.map_or("—".to_string(), f2);
                    let txt = format!("{} ({})", l.0, l.2);
                    ui.horizontal(|ui| {
                        let (u, txt) = if over {
                            (
                                egui::RichText::new(u).color(warn).strong(),
                                egui::RichText::new(txt).color(warn),
                            )
                        } else {
                            (egui::RichText::new(u).strong(), egui::RichText::new(txt))
                        };
                        ui.add_sized([40.0, 16.0], egui::Label::new(u));
                        ui.add(egui::Label::new(txt).wrap());
                    });
                    if !l.3.is_empty() {
                        ui.horizontal(|ui| {
                            ui.add_space(48.0);
                            ui.add(egui::Label::new(egui::RichText::new(&l.3).weak()).wrap());
                        });
                    }
                }
                if !r.combo.is_empty() {
                    ui.label(format!("{}: {}", t("Combination"), r.combo));
                }
                if let Some(c) = &r.curves {
                    floor_diagrams(ui, c, r.ok() == Some(false));
                }
                for n in &r.notes {
                    ui.add(egui::Label::new(n).wrap());
                }
                for w in &r.waits {
                    ui.colored_label(warn, format!("{}: {w}", t("Waits for")));
                }
            });
        if resp.header_response.double_clicked() {
            *pick = Some(r.id);
        }
    }
}

/// A floor beam's design moment and shear and its deformed shape
/// (w_inst, w_fin against their limits) along the span, the beam drawn
/// on its two supports (George 2026-12-20).
fn floor_diagrams(ui: &mut egui::Ui, c: &creabim_services::floorcheck::Curves, bad: bool) {
    use eframe::egui::{Color32, Pos2, Stroke};
    let t = crate::i18n::tr;
    if c.x.len() < 2 {
        return;
    }
    let l = c.x.last().copied().unwrap_or(1.0).max(1e-6);
    let ink = ui.visuals().text_color();
    let faint = ink.gamma_multiply(0.4);
    let plus = Color32::from_rgb(70, 130, 200);
    let red = super::roofcheckui::FAIL;
    let width = ui.available_width().clamp(300.0, 760.0);
    let strip = |ui: &mut egui::Ui,
                 title: String,
                 series: &[(&[f64], Color32, bool, f32)],
                 limit: Option<(f64, String)>,
                 down: bool| {
        let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 92.0), egui::Sense::hover());
        let p = ui.painter_at(rect);
        p.rect_filled(rect, 3.0, ui.visuals().extreme_bg_color);
        let (x0, x1) = (rect.left() + 24.0, rect.right() - 24.0);
        let y0 = rect.top() + 34.0;
        let peak = series
            .iter()
            .flat_map(|s| s.0.iter())
            .map(|v| v.abs())
            .chain(limit.as_ref().map(|l| l.0))
            .fold(0.0, f64::max);
        let k = if peak > 1e-12 { 46.0 / peak } else { 0.0 };
        let sx = |x: f64| x0 + (x1 - x0) * (x / l) as f32;
        // down + below the axis (the moment on its tension side, the
        // deflection where the beam goes)
        let sy = |v: f64| y0 + (if down { v } else { -v } * k) as f32;
        p.line_segment(
            [Pos2::new(x0, y0), Pos2::new(x1, y0)],
            Stroke::new(2.0, faint),
        );
        for x in [x0, x1] {
            let a = Pos2::new(x, y0 + 1.0);
            p.add(egui::Shape::convex_polygon(
                vec![a, a + Vec2::new(-5.0, 8.0), a + Vec2::new(5.0, 8.0)],
                Color32::TRANSPARENT,
                Stroke::new(1.2, faint),
            ));
        }
        for &px in &c.points {
            let a = Pos2::new(sx(px), y0 - 12.0);
            p.arrow(a, Vec2::new(0.0, 10.0), Stroke::new(1.0, faint));
        }
        if let Some((lim, label)) = &limit {
            let y = sy(*lim);
            p.add(egui::Shape::dashed_line(
                &[Pos2::new(x0, y), Pos2::new(x1, y)],
                Stroke::new(1.0, red.gamma_multiply(0.7)),
                5.0,
                3.0,
            ));
            p.text(
                Pos2::new(x1, y + 2.0),
                egui::Align2::RIGHT_TOP,
                label,
                egui::FontId::proportional(10.0),
                red,
            );
        }
        for (vals, col, hatch, wd) in series {
            let pts: Vec<Pos2> =
                c.x.iter()
                    .zip(vals.iter())
                    .map(|(x, v)| Pos2::new(sx(*x), sy(*v)))
                    .collect();
            if *hatch {
                for q in pts.iter().step_by(4) {
                    p.line_segment(
                        [Pos2::new(q.x, y0), *q],
                        Stroke::new(1.0, col.gamma_multiply(0.5)),
                    );
                }
            }
            p.add(egui::Shape::line(pts.clone(), Stroke::new(*wd, *col)));
            // the extreme written
            if let Some((i, v)) = vals
                .iter()
                .enumerate()
                .max_by(|a, b| a.1.abs().total_cmp(&b.1.abs()))
            {
                if v.abs() > 1e-9 {
                    p.text(
                        pts[i] + Vec2::new(4.0, if (*v >= 0.0) == down { 2.0 } else { -2.0 }),
                        if (*v >= 0.0) == down {
                            egui::Align2::LEFT_TOP
                        } else {
                            egui::Align2::LEFT_BOTTOM
                        },
                        crate::i18n::num(
                            *v * if title.contains("mm") { 1000.0 } else { 1.0 },
                            if title.contains("mm") { 1 } else { 2 },
                        ),
                        egui::FontId::proportional(10.5),
                        *col,
                    );
                }
            }
        }
        p.text(
            rect.left_top() + Vec2::new(6.0, 4.0),
            egui::Align2::LEFT_TOP,
            title,
            egui::FontId::proportional(11.5),
            ink,
        );
    };
    ui.add_space(4.0);
    strip(
        ui,
        format!("Md [kNm] – {}", t("design bending moment")),
        &[(&c.m, plus, true, 1.8)],
        None,
        true,
    );
    strip(
        ui,
        format!("Vd [kN] – {}", t("design shear force")),
        &[(&c.v, plus, true, 1.8)],
        None,
        false,
    );
    if !c.w_fin.is_empty() {
        let col = if bad {
            red
        } else {
            Color32::from_rgb(40, 110, 200)
        };
        strip(
            ui,
            format!(
                "{} [mm] – w_inst ({}), w_fin ({})",
                t("deformed shape"),
                t("thin"),
                t("thick")
            ),
            &[
                (&c.w_inst, col.gamma_multiply(0.7), false, 1.0),
                (&c.w_fin, col, false, 2.4),
            ],
            c.lim_fin.map(|v| {
                (
                    v,
                    format!("w_fin,lim = {} mm", crate::i18n::num(v * 1000.0, 1)),
                )
            }),
            true,
        );
    }
    ui.add_space(2.0);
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
    let by = statics::Assessment::new(model, tables, s);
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
                    // the roof's H went down instead of the snow
                    // (STN EN 1991-1-1, 3.3.2(1); George 2026-12-13)
                    if tr.h_not_snow {
                        row.cell(|ui| {
                            ui.label("— (H)").on_hover_text(t(
                                "The roof's imposed load H is larger than the snow on it: H goes down in Qk and the snow is not taken with it (STN EN 1991-1-1, 3.3.2(1))",
                            ));
                        });
                    } else {
                        row.text(opt(r.r.s));
                    }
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
                    row.cell(|ui| match r.r.design(by.tables(tr.id), "H", snow) {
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
