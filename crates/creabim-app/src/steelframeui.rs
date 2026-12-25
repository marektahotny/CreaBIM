//! The steel frame computed in space (Statika › Oceľová konštrukcia,
//! George 2026-12-07), in the way of his sample (container shelter,
//! Kostolanský 10/2023, Nexis): the drawn steel columns, beams and
//! bracing rods become a space frame, loaded with their self-weight,
//! the roof's build-up, snow and wind, combined by STN EN 1990, and
//! solved for each combination ([`creabim_services::steelframe`]).
//! The window shows the scheme with the deformed shape, the loads, the
//! members' forces and the forces of each column's foot on its
//! foundation (the input of Hilti PROFIS), writes them to the members
//! and saves the protocol as a PDF, with the members checked by STN EN
//! 1993-1-1:2024 ([`creabim_services::steelcheck`]). No anchor check yet: it
//! waits for STN EN 1992-4.

use super::CreaBimApp;
use creabim_core::fireparams::ParamTable;
use creabim_core::framing::Role;
use creabim_core::ElementId;
use creabim_services::jointcheck::{self as jc, BoltJoint, BoltResult, Holes, WeldJoint};
use creabim_services::steelframe::{
    self, Carry, Diagram, FootForce, Quantity, Settings, SteelFrame, Verdict, FORCES,
};
use eframe::egui::{self, Color32, Pos2, Stroke, Vec2};
use glam::DVec3;

/// The window's state.
#[derive(Clone, Debug, Default)]
pub struct SteelFrameState {
    pub s: Settings,
    pub page: usize,
    /// The combination whose deformed shape is drawn, by index.
    pub combo: usize,
    /// The deformed shape drawn over the scheme.
    pub deformed: bool,
    /// The diagram drawn along the members (forces or moves) of the
    /// combination, none: the scheme alone.
    pub diagram: Option<Quantity>,
    /// Counts the calculations, so that a kept diagram knows its own.
    serial: u64,
    diagram_cache: Option<(u64, usize, Quantity, std::rc::Rc<Diagram>)>,
    /// The typed bolted joint's check, for its input and tables.
    bolt_cache: Option<(BoltJoint, usize, BoltResult, BoltResult)>,
    /// The typed fillet weld's check, for its input and tables.
    weld_cache: Option<(WeldJoint, usize, BoltResult)>,
    /// The calculation for the model's revision, both settings and the
    /// tables.
    cache: Option<(u64, Settings, String, usize, SteelFrame)>,
}

const PAGES: [&str; 7] = [
    "Static scheme",
    "Loads",
    "Internal forces",
    "Member check",
    "Joints",
    "Forces on the foundations",
    "Sources and missing values",
];

/// Two places, a nought without its sign.
/// The limit state of a combination, with the accidental situation named.
pub(crate) fn situation(uls: bool, accidental: bool) -> String {
    let t = crate::i18n::tr;
    match (uls, accidental) {
        (_, true) => t("ULS accidental"),
        (true, _) => t("ULS"),
        _ => t("SLS"),
    }
}

fn f2(v: f64) -> String {
    crate::i18n::num(if v.abs() < 0.005 { 0.0 } else { v }, 2)
}

fn carry_label(c: Carry) -> &'static str {
    match c {
        Carry::Auto => "automatic",
        Carry::Along => "beams along the slope (rafters)",
        Carry::Across => "beams across the slope (purlins)",
        Carry::All => "all beams under the roof",
    }
}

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
    /// `statics:steel`: open the window; `statics:steel-pdf`: save the
    /// protocol; `statics:steel-pageN`: the window on that page.
    pub(super) fn steel_frame_action(&mut self, head: &str, arg: &str) -> bool {
        if head != "statics" {
            return false;
        }
        match arg {
            "steel" => {
                if self.steel_frame.is_none() {
                    self.steel_frame = Some(SteelFrameState {
                        s: self.saved_settings(steelframe::CALC).unwrap_or_default(),
                        deformed: true,
                        ..Default::default()
                    });
                }
            }
            "steel-pdf" => self.steel_frame_pdf(),
            _ if arg.starts_with("steel-combo") => {
                // "steel-combo3": the scheme with that combination's shape
                let n = arg[11..].parse::<usize>().unwrap_or(1).max(1);
                self.steel_frame_action("statics", "steel");
                if let Some(st) = self.steel_frame.as_mut() {
                    st.page = 0;
                    st.combo = n - 1;
                }
            }
            _ if arg.starts_with("steel-diagram-") => {
                // "steel-diagram-My": the scheme with that diagram
                let q = Quantity::ALL
                    .into_iter()
                    .find(|q| q.symbol().eq_ignore_ascii_case(&arg[14..]));
                self.steel_frame_action("statics", "steel");
                if let Some(st) = self.steel_frame.as_mut() {
                    st.page = 0;
                    st.diagram = q;
                }
            }
            _ => {
                let Some(n) = arg
                    .strip_prefix("steel-page")
                    .and_then(|n| n.parse::<usize>().ok())
                else {
                    return false;
                };
                self.steel_frame_action("statics", "steel");
                if let Some(st) = self.steel_frame.as_mut() {
                    st.page = n.min(PAGES.len() - 1);
                }
            }
        }
        true
    }

    /// The calculation as the window's settings (or the last written
    /// ones) say.
    pub(super) fn steel_frame_now(&self) -> (Settings, SteelFrame, Vec<ParamTable>) {
        let s = self
            .steel_frame
            .as_ref()
            .map(|r| r.s.clone())
            .or_else(|| self.saved_settings(steelframe::CALC))
            .unwrap_or_default();
        let tables = self.statics_tables();
        let r = steelframe::calc(self.doc.model(), &self.roof_statics_settings(), &s, &tables);
        (s, r, tables)
    }

    /// Save the protocol as a PDF next to the project.
    pub(super) fn steel_frame_pdf(&mut self) {
        let t = crate::i18n::tr;
        let (s, r, tables) = self.steel_frame_now();
        if r.bars.is_empty() {
            self.status = t("No steel to compute: draw the steel columns, beams and bracing rods first (Statics › Steel).");
            return;
        }
        let project = self
            .doc
            .model()
            .project_info()
            .map(|(_, p)| p.name.clone())
            .unwrap_or_default();
        let bytes = creabim_geom::steelreport::pdf(&r, &s, &tables, &project);
        let default = super::with_extension(&self.path, "ocelova-konstrukcia.pdf");
        let Some(out) = self.export_to(default) else {
            return;
        };
        let res = std::fs::write(&out, bytes);
        self.report(res, format!("{} {out}", t("Saved")));
    }

    /// The window, while it is open.
    pub(super) fn steel_frame_window(&mut self, ctx: &egui::Context) {
        let Some(mut st) = self.steel_frame.take() else {
            return;
        };
        let t = crate::i18n::tr;
        let tables = self.statics_tables();
        let tk = tables_key(&tables);
        let ss = self.roof_statics_settings();
        let sk = serde_json::to_string(&ss).unwrap_or_default();
        let rev = self.doc.model().revision();
        // the typed bolted joint is checked on its own: it does not
        // recompute the frame
        let key = Settings {
            bolt: Default::default(),
            weld: Default::default(),
            ..st.s.clone()
        };
        let fresh = matches!(&st.cache, Some((r, s, k2, k, _)) if *r == rev && *s == key && *k2 == sk && *k == tk);
        if !fresh {
            let r = steelframe::calc(self.doc.model(), &ss, &st.s, &tables);
            st.cache = Some((rev, key, sk, tk, r));
            st.serial += 1;
        }
        let Some((_, _, _, _, r)) = st.cache.clone() else {
            self.steel_frame = Some(st);
            return;
        };
        let found = steelframe::results(&r, &st.s);
        let written = self.is_written(&found);
        let (mut write_now, mut params, mut pdf) = (false, false, false);
        let mut open = true;
        let mut pick: Option<Vec<ElementId>> = None;
        let area = self.mat.area.unwrap_or_else(|| ctx.content_rect());
        super::shell::window(t("Steel frame – space calculation"))
            .id(egui::Id::new("steel_frame"))
            .open(&mut open)
            .default_pos(area.center() - Vec2::new(480.0, 330.0))
            .default_size(crate::app::shell::at_least(Vec2::new(980.0, 680.0)))
            .constrain_to(area)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if super::calcresultsui::write_button(ui, written) {
                        write_now = true;
                    }
                    if ui
                        .button(t("Protocol as PDF…"))
                        .on_hover_text(t("The calculation in the form of the sample: static scheme, material list, sections, loads, combinations, the members' forces and deflections, and the forces on the foundations for the anchors"))
                        .clicked()
                    {
                        pdf = true;
                    }
                    if ui
                        .button(t("Fill in the norm values…"))
                        .on_hover_text(t("The statics' tables of the norms (STN EN 1990, 1991, 1993): every value is empty until you type it from the standard"))
                        .clicked()
                    {
                        params = true;
                    }
                });
                settings(ui, &mut st.s, &r);
                ui.horizontal_wrapped(|ui| {
                    for (i, p) in PAGES.iter().enumerate() {
                        ui.selectable_value(&mut st.page, i, t(p));
                    }
                });
                ui.separator();
                if let Some(e) = &r.error {
                    ui.colored_label(ui.visuals().error_fg_color, e);
                }
                egui::ScrollArea::vertical().show(ui, |ui| match st.page {
                    0 => scheme_page(ui, &mut st, &r),
                    1 => loads_page(ui, &r),
                    2 => forces_page(ui, &r, &mut pick),
                    3 => check_page(ui, &mut st.s, &r, &mut pick),
                    4 => joints_page(ui, &mut st, &r, &tables, &mut pick),
                    5 => feet_page(ui, &r, &mut pick),
                    _ => sources_page(ui, &r),
                });
            });
        if write_now {
            self.write_results_said(found);
        }
        if let Some(ids) = pick {
            self.selection.clear();
            self.selection.extend(ids, false);
            self.frame_selection();
        }
        if params {
            self.open_statics_params();
        }
        if pdf {
            self.steel_frame_pdf();
        }
        self.steel_frame = if open { Some(st) } else { None };
    }
}

/// The loads and how the frame is taken.
fn settings(ui: &mut egui::Ui, s: &mut Settings, r: &SteelFrame) {
    let t = crate::i18n::tr;
    egui::Grid::new("steel_frame.settings")
        .num_columns(2)
        .spacing([12.0, 4.0])
        .show(ui, |ui| {
            ui.label(t("Roof build-up and roofing gk"));
            ui.horizontal(|ui| {
                let mut typed = s.roof_g.is_some();
                if ui
                    .checkbox(&mut typed, t("typed"))
                    .on_hover_text(t("Off: from the roof's build-up layers and the roofing of the statics window"))
                    .changed()
                {
                    s.roof_g = typed.then_some(r.roof.g.max(0.01));
                }
                if let Some(g) = s.roof_g.as_mut() {
                    ui.add(egui::DragValue::new(g).speed(0.01).range(0.0..=20.0).max_decimals(3).suffix(" kN/m²"));
                } else {
                    ui.label(format!("{} kN/m²", f2(r.roof.g.max(0.0))));
                }
            });
            ui.end_row();
            ui.label(t("Snow on the roof s"));
            ui.horizontal(|ui| {
                let mut typed = s.snow.is_some();
                if ui
                    .checkbox(&mut typed, t("typed"))
                    .on_hover_text(t("Off: s = μ1·Ce·Ct·sk from the norm tables and the project's snow zone and altitude"))
                    .changed()
                {
                    s.snow = typed.then_some(r.roof.s.unwrap_or(1.0));
                }
                if let Some(v) = s.snow.as_mut() {
                    ui.add(egui::DragValue::new(v).speed(0.01).range(0.0..=20.0).max_decimals(3).suffix(" kN/m²"));
                } else {
                    ui.label(r.roof.s.map_or("—".into(), |v| format!("{} kN/m²", f2(v))));
                    if !r.roof.s_note.is_empty() {
                        ui.weak(&r.roof.s_note);
                    }
                }
            });
            ui.end_row();
            ui.label(t("Light single-storey hall"));
            ui.checkbox(&mut s.light_hall, t("γ and ψ0 of STN EN 1991-1-3/NA1, NA.2.10"))
                .on_hover_text(t("The frame of a single-storey hall with a light roof: its own γ and ψ0 of the snow and the wind acting together, where they make up more than half of the characteristic effects (persistent and transient situations)"));
            ui.end_row();
            ui.label(t("Wind on the roof"));
            ui.horizontal_wrapped(|ui| {
                ui.checkbox(&mut s.wind, t("by STN EN 1991-1-4/NA"))
                    .on_hover_text(t("The upright part of the pressure on the roof by the cpe tables 7.2/NA–7.5/NA, with the project's wind zone and terrain (Statics › Loads)"));
                if s.wind && s.canopy {
                    if let Some(qp) = r.roof.qp {
                        ui.weak(format!("qp(ze) = {} kN/m²", f2(qp)));
                    } else if !r.roof.wind_note.is_empty() {
                        ui.weak(&r.roof.wind_note);
                    }
                } else if s.wind && !r.roof.wind_note.is_empty() {
                    ui.weak(&r.roof.wind_note);
                }
            });
            ui.end_row();
            if s.wind {
                ui.label(t("Open shelter"));
                ui.checkbox(&mut s.canopy, t("roof as a canopy (7.3), walls as lattices (7.11)"))
                    .on_hover_text(t("STN EN 1991-1-4: the roof a free-standing canopy by tab. 7.6 with the resultant at d/4 from the windward edge, the walls plane lattices of their members and mesh, friction on the roof by tab. 7.10; off: a closed building's cpe on the roof only"));
                ui.end_row();
                if s.canopy {
                    ui.label(t("Blockage under the roof φ"));
                    ui.add(egui::DragValue::new(&mut s.blocking).speed(0.01).range(0.0..=1.0).max_decimals(2))
                        .on_hover_text(t("7.3(3): what stands under the roof (containers, stored goods) over the area under it, across the wind; 0 empty, 1 full. The uplift grows with φ: 1 is on the safe side"));
                    ui.end_row();
                    ui.label(t("Wall infill"));
                    ui.horizontal(|ui| {
                        let mut mesh = s.mesh.is_some();
                        if ui
                            .checkbox(&mut mesh, t("mesh"))
                            .on_hover_text(t("A welded or woven square mesh in every wall (wires of round section, fig. 7.35); off: the walls are the frame's members only"))
                            .changed()
                        {
                            s.mesh = mesh.then_some((30.0, 3.0));
                        }
                        if let Some((a, d)) = s.mesh.as_mut() {
                            ui.label(t("mesh pitch"));
                            ui.add(egui::DragValue::new(a).speed(1.0).range(5.0..=500.0).max_decimals(0).suffix(" mm"));
                            ui.label(t("wire Ø"));
                            ui.add(egui::DragValue::new(d).speed(0.1).range(0.5..=20.0).max_decimals(1).suffix(" mm"));
                            let phi = creabim_services::openwind::mesh_solidity(*a, *d);
                            ui.weak(format!("φ = {}", f2(phi)));
                        }
                    });
                    ui.end_row();
                }
            }
            ui.label(t("The roofing lies on"));
            egui::ComboBox::from_id_salt("steel_frame.carry")
                .selected_text(t(carry_label(s.carry)))
                .width(260.0)
                .show_ui(ui, |ui| {
                    for c in Carry::ALL {
                        ui.selectable_value(&mut s.carry, c, t(carry_label(c)));
                    }
                })
                .response
                .on_hover_text(t("Which beams carry the roof: its load goes to the nearest of them in the plan; automatic takes the beams along the slope when there are any"));
            ui.end_row();
            ui.label(t("Bracing rods and tie rods"));
            ui.checkbox(&mut s.tension_only, t("tension only"))
                .on_hover_text(t("A rod that would be pressed drops out of the frame (slender rods buckle), as the crossed rods of the sample; off: rods take compression too"));
            ui.end_row();
        });
}

/// A cabinet view of the frame, fitted to `rect`.
struct View {
    lo: glam::DVec2,
    mid: glam::DVec2,
    k: f64,
    centre: Pos2,
}

impl View {
    fn fit(r: &SteelFrame, rect: egui::Rect) -> Self {
        let pts: Vec<glam::DVec2> =
            r.fe.nodes
                .iter()
                .map(|n| creabim_geom::steelreport::project(n.p))
                .collect();
        let (lo, hi) = pts.iter().fold(
            (glam::DVec2::splat(f64::MAX), glam::DVec2::splat(f64::MIN)),
            |(lo, hi), p| (lo.min(*p), hi.max(*p)),
        );
        let span = (hi - lo).max(glam::DVec2::splat(0.5));
        let k = ((rect.width() as f64 - 80.0) / span.x).min((rect.height() as f64 - 70.0) / span.y);
        Self {
            lo,
            mid: (lo + hi) / 2.0,
            k,
            centre: rect.center(),
        }
    }
    fn at(&self, p: DVec3) -> Pos2 {
        let q = creabim_geom::steelreport::project(p) - self.mid;
        let _ = self.lo;
        self.centre + Vec2::new((q.x * self.k) as f32, (-q.y * self.k) as f32)
    }
}

fn scheme_page(ui: &mut egui::Ui, st: &mut SteelFrameState, r: &SteelFrame) {
    let t = crate::i18n::tr;
    if r.bars.is_empty() {
        for n in &r.notes {
            ui.label(n);
        }
        return;
    }
    let combos: Vec<usize> = (0..r.combos.len()).collect();
    st.combo = st.combo.min(r.combos.len().saturating_sub(1));
    ui.horizontal_wrapped(|ui| {
        // the diagram drawn instead of the deformed shape
        ui.add_enabled(
            st.diagram.is_none(),
            egui::Checkbox::new(&mut st.deformed, t("deformed shape")),
        );
        egui::ComboBox::from_id_salt("steel_frame.combo")
            .selected_text(
                r.combos
                    .get(st.combo)
                    .map(|c| format!("{} {}", st.combo + 1, c.name))
                    .unwrap_or_default(),
            )
            .width(360.0)
            .show_ui(ui, |ui| {
                for i in combos {
                    let c = &r.combos[i];
                    let kind = situation(c.uls, c.accidental);
                    ui.selectable_value(&mut st.combo, i, format!("{} {kind}: {}", i + 1, c.name));
                }
            });
        ui.label(t("Diagram"));
        egui::ComboBox::from_id_salt("steel_frame.diagram")
            .selected_text(st.diagram.map(quantity_label).unwrap_or_else(|| t("none")))
            .width(200.0)
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut st.diagram, None, t("none"));
                for q in Quantity::ALL {
                    ui.selectable_value(&mut st.diagram, Some(q), quantity_label(q));
                }
            });
        ui.weak(format!(
            "{} {} kg, {} {} m²",
            t("mass"),
            f2(r.mass()),
            t("paint"),
            f2(r.paint_area())
        ));
    });
    let size = Vec2::new(ui.available_width().max(300.0), 440.0);
    let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 4.0, ui.visuals().extreme_bg_color);
    let ink = ui.visuals().text_color();
    let faint = ink.gamma_multiply(0.45);
    let view = View::fit(r, rect);
    let sol = r
        .combos
        .get(st.combo)
        .and_then(|c| c.sol.as_ref())
        .filter(|_| st.deformed && st.diagram.is_none());
    // the deformed shape: each member's ends moved and its bending
    // between them, scaled so the largest move is a fortieth of the frame
    const STEPS: usize = 10;
    let shapes: Vec<Vec<(DVec3, DVec3)>> = match sol {
        Some(s) => {
            r.fe.members
                .iter()
                .enumerate()
                .map(|(mi, m)| {
                    let (a, b) = (r.fe.nodes[m.a].p, r.fe.nodes[m.b].p);
                    let (da, db) = (s.disp[m.a], s.disp[m.b]);
                    let (ua, ub) = (
                        DVec3::new(da[0], da[1], da[2]),
                        DVec3::new(db[0], db[1], db[2]),
                    );
                    let ax = r.fe.axes(mi);
                    let l = a.distance(b);
                    (0..=STEPS)
                        .map(|k| {
                            let x = k as f64 / STEPS as f64;
                            let (v, w) = s.deflection(&r.fe, mi, x * l);
                            (a.lerp(b, x), ua.lerp(ub, x) + ax[1] * v + ax[2] * w)
                        })
                        .collect()
                })
                .collect()
        }
        None => vec![],
    };
    let peak = shapes
        .iter()
        .flatten()
        .map(|(_, u)| u.length())
        .fold(0.0, f64::max);
    let extent = r.fe.nodes.iter().map(|n| n.p).fold(
        (DVec3::splat(f64::MAX), DVec3::splat(f64::MIN)),
        |(lo, hi), p| (lo.min(p), hi.max(p)),
    );
    let size3 = (extent.1 - extent.0).length().max(1.0);
    let scale = if peak > 1e-12 {
        size3 / 40.0 / peak
    } else {
        0.0
    };
    let rod_col = Color32::from_rgb(120, 140, 160);
    for (mi, m) in r.fe.members.iter().enumerate() {
        let (a, b) = (r.fe.nodes[m.a].p, r.fe.nodes[m.b].p);
        let active = sol.is_none_or(|s| s.active.get(mi).copied().unwrap_or(true));
        let stroke = if m.rod {
            Stroke::new(1.0, if active { rod_col } else { faint })
        } else {
            Stroke::new(2.0, if sol.is_some() { faint } else { ink })
        };
        let (pa, pb) = (view.at(a), view.at(b));
        if m.rod && !active {
            painter.extend(egui::Shape::dashed_line(&[pa, pb], stroke, 4.0, 3.0));
        } else {
            painter.line_segment([pa, pb], stroke);
        }
        if let Some(shape) = shapes.get(mi).filter(|_| !m.rod || active) {
            let col = Color32::from_rgb(210, 80, 70);
            let pts: Vec<Pos2> = shape
                .iter()
                .map(|(p, u)| view.at(*p + *u * scale))
                .collect();
            painter.add(egui::Shape::line(pts, Stroke::new(1.8, col)));
        }
    }
    // the chosen diagram of the combination (the sample's Nexis pictures)
    let dg = st.diagram.map(|q| {
        let key = (st.serial, st.combo, q);
        match &st.diagram_cache {
            Some((a, b, c, d)) if (*a, *b, *c) == key => d.clone(),
            _ => {
                let d = std::rc::Rc::new(steelframe::diagram(r, q, Some(st.combo)));
                st.diagram_cache = Some((key.0, key.1, key.2, d.clone()));
                d
            }
        }
    });
    if let (Some(q), Some(dg)) = (st.diagram, dg.as_ref()) {
        draw_diagram(&painter, &view, r, q, dg, size3, ink);
    }
    for b in &r.bars {
        let p = view.at((b.a + b.b) / 2.0);
        painter.text(
            p + Vec2::new(3.0, -3.0),
            egui::Align2::LEFT_BOTTOM,
            &b.mark,
            egui::FontId::proportional(10.0),
            if dg.is_some() { faint } else { ink },
        );
    }
    for sp in &r.supports {
        let p = view.at(r.fe.nodes[sp.node].p);
        let tri = vec![p, p + Vec2::new(-6.0, 10.0), p + Vec2::new(6.0, 10.0)];
        painter.add(egui::Shape::convex_polygon(
            tri,
            if sp.fixed { ink } else { Color32::TRANSPARENT },
            Stroke::new(1.5, ink),
        ));
        painter.text(
            p + Vec2::new(0.0, 12.0),
            egui::Align2::CENTER_TOP,
            &sp.name,
            egui::FontId::proportional(11.0),
            ink,
        );
    }
    if let Some(s) = sol {
        painter.text(
            rect.left_top() + Vec2::new(8.0, 8.0),
            egui::Align2::LEFT_TOP,
            format!(
                "{}: max {} mm ({} ×{})",
                t("deformed shape"),
                crate::i18n::num(peak * 1000.0, 1),
                t("drawn"),
                crate::i18n::num(scale, 0)
            ),
            egui::FontId::proportional(12.0),
            ink,
        );
        if s.unsettled {
            ui.colored_label(
                ui.visuals().warn_fg_color,
                t("The rods carrying tension only did not settle in this combination: the last state is shown."),
            );
        }
    }
    ui.add_space(6.0);
    ui.weak(t("Thick: columns and beams; thin: bracing rods (dashed: pressed, out of the frame in this combination); filled triangle: fixed foot."));
    for n in &r.notes {
        ui.weak(format!("• {n}"));
    }
}

/// "My – ohybový moment [kNm]" and the like.
fn quantity_label(q: Quantity) -> String {
    let t = crate::i18n::tr;
    let what = match q {
        Quantity::N => t("axial force"),
        Quantity::Vy | Quantity::Vz => t("shear force"),
        Quantity::Mt => t("torque"),
        Quantity::My | Quantity::Mz => t("bending moment"),
        Quantity::Ux | Quantity::Uy | Quantity::Uz => t("displacement"),
    };
    format!("{} – {what} [{}]", q.symbol(), q.unit())
}

/// The diagram off each member's axis: hatching, its outline, and each
/// drawn member's extreme value.
fn draw_diagram(
    painter: &egui::Painter,
    view: &View,
    r: &SteelFrame,
    q: Quantity,
    dg: &Diagram,
    size3: f64,
    ink: Color32,
) {
    let scale = if dg.peak > 1e-9 {
        size3 / 12.0 / dg.peak
    } else {
        0.0
    };
    let col = if q.is_move() {
        Color32::from_rgb(40, 120, 200)
    } else {
        Color32::from_rgb(200, 90, 40)
    };
    let hatch = Stroke::new(1.0, col.gamma_multiply(0.55));
    let mut best: Vec<Option<(f64, DVec3)>> = vec![None; r.bars.len()];
    // members carrying nothing of it keep their plain line
    for md in dg
        .members
        .iter()
        .filter(|md| md.vals.iter().any(|v| v.abs() > dg.peak * 1e-3))
    {
        let tips: Vec<Pos2> = md
            .pts
            .iter()
            .zip(&md.vals)
            .map(|(p, v)| view.at(*p + md.dir * v * scale))
            .collect();
        for (p, t) in md.pts.iter().zip(&tips) {
            painter.line_segment([view.at(*p), *t], hatch);
        }
        let mut outline = vec![view.at(md.pts[0])];
        outline.extend(tips.iter().copied());
        if let Some(last) = md.pts.last() {
            outline.push(view.at(*last));
        }
        painter.add(egui::Shape::line(outline, Stroke::new(1.6, col)));
        if let Some(&bi) = r.owner.get(md.member) {
            for (p, v) in md.pts.iter().zip(&md.vals) {
                if best[bi].is_none_or(|(b, _)| v.abs() > b.abs()) {
                    best[bi] = Some((*v, *p + md.dir * v * scale));
                }
            }
        }
    }
    let places = if q.is_move() { 1 } else { 2 };
    let mut placed: Vec<Pos2> = vec![];
    for (v, p) in best.into_iter().flatten() {
        if v.abs() < dg.peak * 0.02 {
            continue;
        }
        let at = view.at(p);
        if placed.iter().any(|o| o.distance(at) < 22.0) {
            continue;
        }
        placed.push(at);
        painter.text(
            at + Vec2::new(3.0, -2.0),
            egui::Align2::LEFT_BOTTOM,
            crate::i18n::num(v, places),
            egui::FontId::proportional(11.0),
            ink,
        );
    }
    painter.text(
        painter.clip_rect().right_top() + Vec2::new(-8.0, 8.0),
        egui::Align2::RIGHT_TOP,
        format!(
            "{}: max |{}| = {} {}",
            quantity_label(q),
            q.symbol(),
            crate::i18n::num(dg.peak, places),
            q.unit()
        ),
        egui::FontId::proportional(12.0),
        col,
    );
}

fn loads_page(ui: &mut egui::Ui, r: &SteelFrame) {
    use crate::sheet::{self, Col};
    let t = crate::i18n::tr;
    ui.strong(t("Roof"));
    ui.label(format!(
        "{} – {} {}°, {} {} m²",
        r.roof.form,
        t("pitch"),
        crate::i18n::num(r.roof.pitch, 1),
        t("loaded area (plan)"),
        f2(r.roof.area)
    ));
    if !r.roof.rows.is_empty() {
        egui::Grid::new("steel_frame.roof_rows")
            .striped(true)
            .show(ui, |ui| {
                ui.strong(t("Roof build-up"));
                ui.strong("h [mm]");
                ui.strong("γ [kN/m³]");
                ui.strong("gk [kN/m²]");
                ui.end_row();
                for l in &r.roof.rows {
                    ui.label(&l.name);
                    ui.label(
                        l.thick
                            .map_or("—".into(), |v| crate::i18n::num(v * 1000.0, 0)),
                    );
                    ui.label(l.unit.map_or("—".into(), f2));
                    ui.label(crate::i18n::num(l.gk, 3));
                    ui.end_row();
                }
            });
    }
    ui.label(format!(
        "{}: {} kN/m²",
        t("Permanent load of the roof gk"),
        f2(r.roof.g)
    ));
    ui.label(format!(
        "{}: {}",
        t("Snow on the roof s"),
        r.roof.s.map_or("—".into(), |v| format!("{} kN/m²", f2(v)))
    ));
    if !r.roof.s_note.is_empty() {
        ui.weak(&r.roof.s_note);
    }
    if !r.roof.wind_note.is_empty() {
        ui.weak(&r.roof.wind_note);
    }
    ui.add_space(6.0);
    ui.strong(t("Load cases"));
    let cols = [
        Col::text("Case"),
        Col::text("Name"),
        Col::num("ΣFx", "kN"),
        Col::num("ΣFy", "kN"),
        Col::num("ΣFz", "kN"),
    ];
    sheet::show(
        ui,
        "steel_frame.cases",
        &cols,
        r.cases.len(),
        |row, i| {
            let c = &r.cases[i];
            row.text(c.mark.clone());
            row.text(c.name.clone());
            row.text(f2(c.total.x));
            row.text(f2(c.total.y));
            row.text(f2(c.total.z));
        },
        None,
    );
    ui.add_space(6.0);
    ui.strong(t("Combinations"));
    egui::Grid::new("steel_frame.combos")
        .striped(true)
        .show(ui, |ui| {
            for (i, c) in r.combos.iter().enumerate() {
                ui.label(format!("{}", i + 1));
                ui.label(situation(c.uls, c.accidental));
                ui.label(&c.name);
                ui.end_row();
            }
        });
}

fn forces_page(ui: &mut egui::Ui, r: &SteelFrame, pick: &mut Option<Vec<ElementId>>) {
    use crate::sheet::{self, Col};
    let t = crate::i18n::tr;
    let mut cols = vec![Col::text("Member"), Col::text("Section")];
    cols.push(Col::num("N max", "kN"));
    cols.push(Col::num("N min", "kN"));
    for (k, f) in FORCES.iter().enumerate().skip(1) {
        cols.push(Col::num(f, if k >= 3 { "kNm" } else { "kN" }));
    }
    cols.push(Col::num("w", "mm"));
    cols.push(Col::text("L / w"));
    sheet::show(
        ui,
        "steel_frame.forces",
        &cols,
        r.bars.len(),
        |row, i| {
            let b = &r.bars[i];
            let e = r.env.get(i).cloned().unwrap_or_default();
            row.cell(|ui| {
                if ui
                    .link(&b.mark)
                    .on_hover_text(t("Select it in the model"))
                    .clicked()
                {
                    *pick = Some(vec![b.id]);
                }
            });
            row.text(b.section.name.clone());
            let with = |p: steelframe::Peak| format!("{} ({})", f2(p.v), p.combo + 1);
            row.text(with(e.max[0]));
            row.text(with(e.min[0]));
            for k in 1..6 {
                if b.role.is_rod() {
                    row.text("—".to_string());
                    continue;
                }
                let p = if e.max[k].v.abs() >= e.min[k].v.abs() {
                    e.max[k]
                } else {
                    e.min[k]
                };
                row.text(with(p));
            }
            if b.role.is_rod() {
                row.text("—".to_string());
                row.text("—".to_string());
            } else {
                row.text(crate::i18n::num(e.w * 1000.0, 1));
                // below 0,1 mm the ratio says nothing
                row.text(if e.w >= 1e-4 {
                    format!("L/{}", (e.span / e.w).round())
                } else {
                    "—".into()
                });
            }
        },
        None,
    );
    ui.weak(t("The worst of the ultimate combinations (their numbers in brackets): N tension +; Vy, Vz, Mt, My, Mz in the member's axes, My + sagging. Deflection: between the member's nodes, from the chord of its ends, characteristic combinations. Its limits wait for STN EN 1990 / 1993-1-1 + NA."));
}

fn verdict_label(v: Verdict) -> &'static str {
    match v {
        Verdict::Passes => "passes",
        Verdict::Lighter => "passes – may be smaller",
        Verdict::Heavier => "fails – must be bigger",
        Verdict::NoneFits => "fails – nothing in the catalogue",
        Verdict::NotChecked => "not checked",
    }
}

/// The members' check by STN EN 1993-1-1:2024.
fn check_page(
    ui: &mut egui::Ui,
    s: &mut Settings,
    r: &SteelFrame,
    pick: &mut Option<Vec<ElementId>>,
) {
    use crate::sheet::{self, Col};
    let t = crate::i18n::tr;
    ui.horizontal_wrapped(|ui| {
        ui.label(t("Hollow sections: buckling curve by the section (tab. 8.3)"))
            .on_hover_text(t("Cold formed hollow sections (EN 10219) buckle by curve c, hot finished ones (EN 10210, named … EN 10210) by their curve of tab. 8.3"));
        ui.separator();
        ui.label(t("thinnest wall proposed"));
        ui.add(
            egui::DragValue::new(&mut s.min_wall)
                .range(1.0..=20.0)
                .speed(0.1)
                .suffix(" mm"),
        )
        .on_hover_text(t("A lighter or heavier hollow section is proposed only with at least this wall"));
        ui.separator();
        let mut lim = s.defl_limit.is_some();
        if ui
            .checkbox(&mut lim, t("deflection limit of beams"))
            .on_hover_text(t("STN EN 1993-1-1:2024 9.2 gives no limit: it is agreed for the project (L/200 … L/300); off: the deflection is only shown"))
            .changed()
        {
            s.defl_limit = lim.then_some(200.0);
        }
        if let Some(x) = s.defl_limit.as_mut() {
            ui.label("L /");
            ui.add(egui::DragValue::new(x).speed(1.0).range(50.0..=1000.0).max_decimals(0));
        }
        ui.separator();
        ui.checkbox(&mut s.flange_held, t("compressed flange held sideways"))
            .on_hover_text(t("Purlins or a deck hold the beams' compressed flanges all along (STN EN 1993-1-1:2024 8.3.2.1(2)): I, H and U beams are not checked for lateral-torsional buckling. Off: I and H by the simplified method 8.3.2.4 between columns, U beams in bending are not checked (no Mcr)"));
    });
    if r.checks.is_empty() {
        let warn = ui.visuals().warn_fg_color;
        let missing: Vec<&String> = r.waits.iter().filter(|w| w.contains("1993-1-1")).collect();
        if !missing.is_empty() {
            ui.colored_label(
                warn,
                t("The check needs the tables of STN EN 1993-1-1 (Fill in the norm values…):"),
            );
            for w in missing {
                ui.colored_label(warn, format!("• {w}"));
            }
        } else if r.error.is_some() {
            // the frame could not be solved (the red line above says why):
            // no forces, so nothing to check, the tables are not at fault
            ui.label(t(
                "The members are checked once the frame can be computed (see the message above).",
            ));
        }
        return;
    }
    if let Some(a) = &r.analysis {
        let alpha = a.alpha_min.map_or("—".into(), f2);
        let mut line = format!("{} αcr = {alpha}", t("Least elastic critical load factor"));
        if a.phi > 0.0 {
            line.push_str(&format!(
                "; {} φ = 1/{} ({} 1/{})",
                t("sway imperfection"),
                (1.0 / a.phi).round(),
                t("elastic check"),
                (1.0 / a.phi_el.max(1e-12)).round()
            ));
        }
        ui.label(line);
    }
    for n in r.notes.iter().filter(|n| n.contains("αcr")) {
        ui.colored_label(ui.visuals().warn_fg_color, n);
    }
    let defl = s.defl_limit.is_some();
    let mut cols = vec![
        Col::text("Member"),
        Col::text("Cross-section"),
        Col::num("Class", ""),
        Col::num("Lcr", "m"),
        Col::num("Cross-section", "%"),
        Col::num("Buckling", "%"),
    ];
    if defl {
        cols.push(Col::num("Deflection", "%"));
    }
    cols.extend([
        Col::num("Utilisation", "%"),
        Col::text("Governs"),
        Col::text("Result"),
        Col::text("Lightest that passes"),
    ]);
    let rows: Vec<usize> = (0..r.bars.len())
        .filter(|&i| r.checks.get(i).is_some_and(|c| c.is_some()))
        .collect();
    let pct = |v: f64| {
        if v.is_finite() {
            format!("{}", (v * 100.0).round())
        } else {
            "—".into()
        }
    };
    sheet::show(
        ui,
        "steel_frame.check",
        &cols,
        rows.len(),
        |row, k| {
            let i = rows[k];
            let b = &r.bars[i];
            let Some(Some(c)) = r.checks.get(i) else {
                return;
            };
            row.cell(|ui| {
                if ui
                    .link(&b.mark)
                    .on_hover_text(t("Select it in the model"))
                    .clicked()
                {
                    *pick = Some(vec![b.id]);
                }
            });
            row.text(b.section.name.clone());
            if c.verdict == Verdict::NotChecked {
                for _ in 0..(if defl { 7 } else { 6 }) {
                    row.text(String::new());
                }
                row.text(t(verdict_label(c.verdict)).to_string());
                row.text(c.note.clone());
                return;
            }
            // a tie rod has no class or buckling length: it only pulls
            if b.role == Role::TieRod {
                row.text("—".to_string());
                row.text("—".to_string());
            } else {
                row.text(format!("{}", c.class));
                row.text(f2(c.lcr.iter().fold(0.0f64, |a, v| a.max(*v))));
            }
            row.text(pct(c.section));
            row.text(c.member.map_or("—".into(), pct));
            if defl {
                row.text(c.w.map_or("—".into(), pct));
            }
            row.cell(|ui| {
                let col = if c.util > 1.0 {
                    ui.visuals().error_fg_color
                } else {
                    ui.visuals().text_color()
                };
                ui.colored_label(col, pct(c.util));
            });
            row.text(format!("{} ({})", c.what, c.combo + 1));
            row.text(t(verdict_label(c.verdict)).to_string());
            row.text(
                c.proposal
                    .as_ref()
                    .map_or(String::new(), |(n, u)| format!("{n} ({} %)", pct(*u))),
            );
        },
        None,
    );
    // a tie rod's gusset plate, its pressing or shortness (George
    // 2026-12-19)
    for (i, b) in r.bars.iter().enumerate() {
        if b.role != Role::TieRod {
            continue;
        }
        if let Some(Some(c)) = r.checks.get(i) {
            if c.verdict != Verdict::NotChecked && !c.note.is_empty() {
                ui.weak(format!("{} {}: {}", t("Tie rod"), b.mark, c.note));
            }
        }
    }
    ui.weak(t("STN EN 1993-1-1:2024 with its recommended values (no NA yet), loads by STN EN 1990/1991 with NA. Section: 8.2 at every point; buckling: 8.3.1 and 8.3.3, Lcr between columns (β = 1). Lightest that passes: the lightest section of the same kind in the catalogue with the same forces – after changing it compute again (self-weight, stiffness, αcr) and check the joints and anchors."));
    if r.bars.iter().any(|b| b.role == Role::TieRod) {
        ui.weak(t("Tie rods: the greatest pull of the ultimate combinations against the design tension resistance Ft,Rd of the whole tension rod system (rod, fork ends, pins, couplers, gusset plates) its European Technical Assessment gives by STN EN 1993-1-1 and 1993-1-8 (γM0 = 1,00, γM2 = 1,25); a tie rod only pulls and is not bent. Shortest length: the fork ends screwed fully in and each piece of rod its two threads long."));
    }
}

fn pct(v: f64) -> String {
    if v.is_finite() {
        format!("{}", (v * 100.0).round())
    } else {
        "—".into()
    }
}

/// The joints by STN EN 1993-1-8: the welds at the members' ends, the
/// friction under the base plates, a bolted joint typed here.
fn joints_page(
    ui: &mut egui::Ui,
    st: &mut SteelFrameState,
    r: &SteelFrame,
    tables: &[ParamTable],
    pick: &mut Option<Vec<ElementId>>,
) {
    let t = crate::i18n::tr;
    let err = ui.visuals().error_fg_color;
    // the worst first, each part folds away (the tables do not scroll)
    if let Some(w) = r.welds.iter().max_by(|a, b| a.util.total_cmp(&b.util)) {
        let need = r.welds.iter().map(|w| w.a_need).fold(0.0, f64::max);
        let col = if w.util > 1.0 {
            err
        } else {
            ui.visuals().text_color()
        };
        ui.colored_label(
            col,
            format!(
                "{}: {} % ({}); {} a = {} mm",
                t("Welds, largest utilisation"),
                pct(w.util),
                r.bars[w.bar].mark,
                t("least throat that passes everywhere"),
                crate::i18n::num(need, 0)
            ),
        );
    }
    egui::CollapsingHeader::new(t("Fillet welds all round the members' ends"))
        .id_salt("steel_frame.welds_head")
        .default_open(true)
        .show(ui, |ui| welds_part(ui, st, r, pick));
    egui::CollapsingHeader::new(t("Friction under the base plates"))
        .id_salt("steel_frame.base_head")
        .default_open(true)
        .show(ui, |ui| base_part(ui, r, pick));
    egui::CollapsingHeader::new(t("Bolted joint"))
        .id_salt("steel_frame.bolt_head")
        .default_open(true)
        .show(ui, |ui| bolt_part(ui, st, tables));
    egui::CollapsingHeader::new(t("Fillet weld"))
        .id_salt("steel_frame.weld_head")
        .default_open(true)
        .show(ui, |ui| weld_part(ui, st, tables));
}

fn welds_part(
    ui: &mut egui::Ui,
    st: &mut SteelFrameState,
    r: &SteelFrame,
    pick: &mut Option<Vec<ElementId>>,
) {
    use crate::sheet::{self, Col};
    let t = crate::i18n::tr;
    let warn = ui.visuals().warn_fg_color;
    let err = ui.visuals().error_fg_color;
    ui.horizontal(|ui| {
        ui.label(t("Throat a"));
        ui.add(
            egui::DragValue::new(&mut st.s.weld_a)
                .speed(0.1)
                .range(1.0..=20.0)
                .max_decimals(0)
                .suffix(" mm"),
        )
        .on_hover_text(t(
            "The effective throat of the fillet welds (STN EN 1993-1-8 4.5.2): at least 3 mm",
        ));
    });
    if r.welds.is_empty() {
        for w in r.waits.iter().filter(|w| w.contains("zvar")) {
            ui.colored_label(warn, format!("• {w}"));
        }
    } else {
        let cols = [
            Col::text("Member"),
            Col::text("End"),
            Col::text("Joined to"),
            Col::text("Cross-section"),
            Col::num("fvw,d", "MPa"),
            Col::num("Fw,Ed", "kN/m"),
            Col::num("Fw,Rd", "kN/m"),
            Col::num("Utilisation", "%"),
            Col::text("Combination"),
            Col::num("Least a", "mm"),
            Col::num("a full strength", "mm"),
            Col::text("Note"),
        ];
        let mut order: Vec<usize> = (0..r.welds.len()).collect();
        order.sort_by(|&a, &b| r.welds[b].util.total_cmp(&r.welds[a].util));
        sheet::show(
            ui,
            "steel_frame.welds",
            &cols,
            r.welds.len(),
            |row, k| {
                let w = &r.welds[order[k]];
                let b = &r.bars[w.bar];
                row.cell(|ui| {
                    if ui
                        .link(&b.mark)
                        .on_hover_text(t("Select it in the model"))
                        .clicked()
                    {
                        *pick = Some(vec![b.id]);
                    }
                });
                row.text(t(if w.end == 0 { "start" } else { "end" }).to_string());
                row.text(w.joint.clone());
                row.text(b.section.name.clone());
                row.text(crate::i18n::num(w.fvwd, 1));
                row.text(crate::i18n::num(w.fw_ed, 1));
                row.text(crate::i18n::num(w.fw_rd, 1));
                row.cell(|ui| {
                    let col = if w.util > 1.0 {
                        err
                    } else {
                        ui.visuals().text_color()
                    };
                    ui.colored_label(col, pct(w.util));
                });
                row.text(format!("{}", w.combo + 1));
                row.text(crate::i18n::num(w.a_need, 0));
                row.text(crate::i18n::num(w.a_full, 1));
                row.text(w.note.clone());
            },
            None,
        );
        ui.weak(t("STN EN 1993-1-8 4.5.3.3 (simplified method): the resultant force per unit length of the weld at the member's outline, from N, My, Mz, Vy, Vz and Mt at the member's end in every ULS combination, the straight sides only (corners left out); Fw,Rd = a·fu/(√3·βw·γM2) of the weaker part. Least a: the thinnest weld that passes; a full strength: as strong as the member's wall (7.3.1(4)). Recommended values of EN, SK NA not checked."));
    }
}

fn base_part(ui: &mut egui::Ui, r: &SteelFrame, pick: &mut Option<Vec<ElementId>>) {
    use crate::sheet::{self, Col};
    let t = crate::i18n::tr;
    let warn = ui.visuals().warn_fg_color;
    if r.base.is_empty() {
        for w in r.waits.iter().filter(|w| w.contains("trenie")) {
            ui.colored_label(warn, format!("• {w}"));
        }
    } else {
        let cols = [
            Col::text("Support"),
            Col::num("Cf,d", ""),
            Col::num("N, tension +", "kN"),
            Col::num("V", "kN"),
            Col::num("Ff,Rd", "kN"),
            Col::num("V/Ff,Rd", "%"),
            Col::text("Combination"),
            Col::text("Result"),
        ];
        sheet::show(
            ui,
            "steel_frame.base",
            &cols,
            r.base.len(),
            |row, k| {
                let b = &r.base[k];
                let sp = &r.supports[b.support];
                row.cell(|ui| {
                    if ui
                        .link(format!("{} {}", sp.name, r.bars[sp.bar].mark))
                        .on_hover_text(t("Select it in the model"))
                        .clicked()
                    {
                        *pick = Some(vec![r.bars[sp.bar].id]);
                    }
                });
                row.text(crate::i18n::num(b.cf, 2));
                row.text(f2(b.n));
                row.text(f2(b.v));
                row.text(f2(b.ff));
                row.text(pct(b.util));
                row.text(format!("{}", b.combo + 1));
                row.text(
                    t(if b.util <= 1.0 {
                        "friction is enough"
                    } else {
                        "the anchors carry the shear"
                    })
                    .to_string(),
                );
            },
            None,
        );
        ui.weak(t("STN EN 1993-1-8 6.2.2(6): Ff,Rd = Cf,d·Nc,Ed, none when the column pulls. Where friction is not enough the anchors (STN EN 1992-4, Hilti PROFIS) or a shear key carry the shear."));
    }
}

fn bolt_part(ui: &mut egui::Ui, st: &mut SteelFrameState, tables: &[ParamTable]) {
    let t = crate::i18n::tr;
    ui.weak(t("A plate with a grid of bolts, rows along the force; the joint's shear and tension shared evenly (3.12(3)). Type the joint from the drawing or the detail."));
    bolt_form(ui, &mut st.s.bolt, tables);
    let tk = tables_key(tables);
    let fresh = matches!(&st.bolt_cache, Some((j, k, _, _)) if *j == st.s.bolt && *k == tk);
    if !fresh {
        st.bolt_cache = Some((
            st.s.bolt.clone(),
            tk,
            jc::bolts(&st.s.bolt, tables),
            jc::bolt_length(&st.s.bolt, tables),
        ));
    }
    if let Some((_, _, res, _)) = &st.bolt_cache {
        result_grid(ui, "steel_frame.bolts", res);
    }
    ui.add_space(6.0);
    ui.strong(t("Bolt length"));
    ui.add(egui::Label::new(egui::RichText::new(t("The shortest nominal length for the plates, washers, nut and one pitch past the nut; where the thread starts and whether it lies in each shear plane.")).weak()).wrap());
    let l = &mut st.s.bolt.length;
    egui::Grid::new("steel_frame.bolt_length")
        .num_columns(2)
        .spacing([10.0, 4.0])
        .show(ui, |ui| {
            ui.label(t("Plates from the head, mm"));
            ui.add(egui::TextEdit::singleline(&mut l.plates).desired_width(160.0))
                .on_hover_text(t("Thicknesses in order from the bolt's head, e.g. 10 + 12"));
            ui.end_row();
            ui.label(t("Washers"));
            ui.horizontal(|ui| {
                ui.selectable_value(&mut l.washers, 0, "0");
                ui.selectable_value(&mut l.washers, 1, t("under the nut"));
                ui.selectable_value(&mut l.washers, 2, t("under the head and the nut"));
            });
            ui.end_row();
            ui.label(t("Kind of bolt"));
            ui.horizontal(|ui| {
                ui.checkbox(&mut l.preloaded, t("preloaded"));
                ui.checkbox(&mut l.fit, t("fit bolt"));
            });
            ui.end_row();
        });
    if let Some((_, _, _, len)) = &st.bolt_cache {
        result_grid(ui, "steel_frame.bolt_len", len);
    }
}

/// A typed fillet weld: the directional method (4.5.3.2) and the
/// simplified one (4.5.3.3) beside it.
fn weld_part(ui: &mut egui::Ui, st: &mut SteelFrameState, tables: &[ParamTable]) {
    let t = crate::i18n::tr;
    ui.weak(t("Equal fillet welds sharing the joint's force: along their axis and across it, parallel to one plate. Checked by the directional method (4.5.3.2); the simplified method (4.5.3.3) beside it, either one suffices."));
    weld_form(ui, &mut st.s.weld, tables);
    let tk = tables_key(tables);
    let fresh = matches!(&st.weld_cache, Some((j, k, _)) if *j == st.s.weld && *k == tk);
    if !fresh {
        st.weld_cache = Some((st.s.weld.clone(), tk, jc::weld_typed(&st.s.weld, tables)));
    }
    if let Some((_, _, res)) = &st.weld_cache {
        result_grid(ui, "steel_frame.weld", res);
        if res.missing.is_empty() && !res.lines.is_empty() {
            let ok = res.util <= 1.0 + 1e-9;
            let col = if ok {
                ui.visuals().text_color()
            } else {
                ui.visuals().error_fg_color
            };
            ui.colored_label(
                col,
                if ok {
                    t("The weld meets the norm.")
                } else {
                    t("The weld does not meet the norm.")
                },
            );
        }
    }
}

/// The typed fillet weld's input.
fn weld_form(ui: &mut egui::Ui, w: &mut WeldJoint, tables: &[ParamTable]) {
    use creabim_services::statics;
    let t = crate::i18n::tr;
    let mm = |ui: &mut egui::Ui, v: &mut f64| {
        ui.add(
            egui::DragValue::new(v)
                .speed(0.5)
                .range(0.0..=10000.0)
                .max_decimals(1)
                .suffix(" mm"),
        );
    };
    let kn = |ui: &mut egui::Ui, v: &mut f64| {
        ui.add(
            egui::DragValue::new(v)
                .speed(0.1)
                .range(0.0..=10000.0)
                .max_decimals(2)
                .suffix(" kN"),
        );
    };
    egui::Grid::new("steel_frame.weld_form")
        .num_columns(2)
        .spacing([10.0, 4.0])
        .show(ui, |ui| {
            ui.label(t("Weaker part"));
            ui.horizontal(|ui| {
                egui::ComboBox::from_id_salt("weld_grade")
                    .selected_text(w.grade.clone())
                    .show_ui(ui, |ui| {
                        for (k, _) in statics::keys(tables, jc::T_STRENGTH) {
                            ui.selectable_value(&mut w.grade, k.clone(), k);
                        }
                    });
                ui.label("t");
                mm(ui, &mut w.t);
            });
            ui.end_row();
            ui.label(t("Throat a, length L"));
            ui.horizontal(|ui| {
                mm(ui, &mut w.a);
                mm(ui, &mut w.l);
            });
            ui.end_row();
            ui.label(t("Equal welds"));
            ui.horizontal(|ui| {
                ui.add(egui::DragValue::new(&mut w.count).range(1..=20));
                ui.checkbox(&mut w.full_length, t("full size over its whole length"))
                    .on_hover_text(t(
                        "4.5.1(1): leff = L only when the weld is full size over its whole length, its start and end included; else leff = L − 2·a",
                    ));
            });
            ui.end_row();
            ui.label(t("Angle between the plates"));
            ui.add(
                egui::DragValue::new(&mut w.angle)
                    .speed(1.0)
                    .range(30.0..=150.0)
                    .max_decimals(0)
                    .suffix("°"),
            );
            ui.end_row();
            ui.label(t("Force along the welds"));
            kn(ui, &mut w.f_par);
            ui.end_row();
            ui.label(t("Force across the welds"));
            kn(ui, &mut w.f_perp);
            ui.end_row();
        });
}

/// The lines of a typed joint's check, with what the tables lack.
pub(super) fn result_grid(ui: &mut egui::Ui, id: &str, res: &BoltResult) {
    let t = crate::i18n::tr;
    let warn = ui.visuals().warn_fg_color;
    let err = ui.visuals().error_fg_color;
    for i in &res.info {
        ui.add(egui::Label::new(egui::RichText::new(i).weak()).wrap());
    }
    if !res.lines.is_empty() {
        egui::Grid::new(id)
            .striped(true)
            .num_columns(4)
            .show(ui, |ui| {
                ui.strong(t("Check"));
                ui.strong(t("Action"));
                ui.strong(t("Resistance"));
                ui.strong(t("Utilisation"));
                ui.end_row();
                for l in &res.lines {
                    ui.label(&l.what);
                    ui.label(&l.ed);
                    ui.label(&l.rd);
                    let col = if l.ok { ui.visuals().text_color() } else { err };
                    let u = if l.util.is_finite() {
                        format!("{} %", pct(l.util))
                    } else if l.ok {
                        t("meets").to_string()
                    } else {
                        t("does not meet").to_string()
                    };
                    ui.colored_label(col, u);
                    ui.end_row();
                }
            });
    }
    if !res.missing.is_empty() {
        ui.colored_label(
            warn,
            format!(
                "{} {}",
                t("Missing in the norm tables (Fill in the norm values…):"),
                res.missing.join(", ")
            ),
        );
    }
}

/// The typed bolted joint's input.
fn bolt_form(ui: &mut egui::Ui, j: &mut BoltJoint, tables: &[ParamTable]) {
    use creabim_services::statics;
    let t = crate::i18n::tr;
    let combo = |ui: &mut egui::Ui, id: &str, v: &mut String, keys: Vec<(String, String)>| {
        egui::ComboBox::from_id_salt(id)
            .selected_text(v.clone())
            .show_ui(ui, |ui| {
                for (k, _) in keys {
                    ui.selectable_value(v, k.clone(), k);
                }
            });
    };
    let mm = |ui: &mut egui::Ui, v: &mut f64| {
        ui.add(
            egui::DragValue::new(v)
                .speed(0.5)
                .range(0.0..=1000.0)
                .max_decimals(1)
                .suffix(" mm"),
        );
    };
    egui::Grid::new("steel_frame.bolt_form")
        .num_columns(2)
        .spacing([10.0, 4.0])
        .show(ui, |ui| {
            ui.label(t("Bolt"));
            ui.horizontal(|ui| {
                combo(
                    ui,
                    "bolt_size",
                    &mut j.size,
                    statics::keys(tables, jc::T_BOLT_SIZE),
                );
                combo(
                    ui,
                    "bolt_class",
                    &mut j.class,
                    statics::keys(tables, jc::T_BOLT),
                );
            });
            ui.end_row();
            ui.label(t("Plate (thinner part)"));
            ui.horizontal(|ui| {
                combo(
                    ui,
                    "bolt_grade",
                    &mut j.grade,
                    statics::keys(tables, jc::T_STRENGTH),
                );
                ui.label("t");
                mm(ui, &mut j.t);
            });
            ui.end_row();
            ui.label(t("Bolts along × across the force"));
            ui.horizontal(|ui| {
                ui.add(egui::DragValue::new(&mut j.rows).range(1..=20));
                ui.label("×");
                ui.add(egui::DragValue::new(&mut j.cols).range(1..=20));
            });
            ui.end_row();
            ui.label(t("Shear planes"));
            ui.horizontal(|ui| {
                ui.add(egui::DragValue::new(&mut j.planes).range(1..=4));
                ui.checkbox(&mut j.thread, t("thread in the shear plane"));
            });
            ui.end_row();
            ui.label(t("Hole d0"));
            ui.horizontal(|ui| {
                mm(ui, &mut j.d0);
                egui::ComboBox::from_id_salt("bolt_holes")
                    .selected_text(t(holes_label(j.holes)))
                    .show_ui(ui, |ui| {
                        for h in [Holes::Normal, Holes::Oversized, Holes::SlottedAcross] {
                            ui.selectable_value(&mut j.holes, h, t(holes_label(h)));
                        }
                    });
            });
            ui.end_row();
            ui.label("e1, e2");
            ui.horizontal(|ui| {
                mm(ui, &mut j.e1);
                mm(ui, &mut j.e2);
            });
            ui.end_row();
            ui.label("p1, p2");
            ui.horizontal(|ui| {
                mm(ui, &mut j.p1);
                mm(ui, &mut j.p2);
            });
            ui.end_row();
            ui.label(t("Shear and tension of the joint"));
            ui.horizontal(|ui| {
                ui.add(
                    egui::DragValue::new(&mut j.v_ed)
                        .speed(0.1)
                        .range(0.0..=10000.0)
                        .max_decimals(2)
                        .prefix("V ")
                        .suffix(" kN"),
                );
                ui.add(
                    egui::DragValue::new(&mut j.t_ed)
                        .speed(0.1)
                        .range(0.0..=10000.0)
                        .max_decimals(2)
                        .prefix("T ")
                        .suffix(" kN"),
                );
            });
            ui.end_row();
            ui.label("");
            ui.horizontal(|ui| {
                ui.checkbox(&mut j.single_lap, t("single lap joint"))
                    .on_hover_text(t(
                        "3.6.1(10): with one row of bolts the bearing is limited to 1,5·fu·d·t/γM2",
                    ));
                ui.checkbox(&mut j.exposed, t("exposed to the weather"))
                    .on_hover_text(t(
                        "Tab. 3.3: the largest distances of steel exposed to the weather",
                    ));
            });
            ui.end_row();
        });
}

fn holes_label(h: Holes) -> &'static str {
    match h {
        Holes::Normal => "normal holes",
        Holes::Oversized => "oversized holes",
        Holes::SlottedAcross => "slotted across the force",
    }
}

/// The base plates with anchors by STN EN 1993-1-8 (George
/// 2026-12-21): each base's class (rigid / semi-rigid / pinned) per
/// plane, how stiff it was in the frame, its checks.
fn plates_part(ui: &mut egui::Ui, r: &SteelFrame, pick: &mut Option<Vec<ElementId>>) {
    use creabim_services::basecheck::Class;
    let t = crate::i18n::tr;
    let err = ui.visuals().error_fg_color;
    let warn = ui.visuals().warn_fg_color;
    ui.strong(t("Base plates (STN EN 1993-1-8, 6.2.8, 6.3.4, 5.2.2.5)"));
    if r.bases.is_empty() {
        ui.add(
            egui::Label::new(
                egui::RichText::new(t("No column has a base plate. Draw a steel plate under the foot (a slab of steel) or set it in the column's Properties (Base plate, Foot support: By base plate): the program then decides whether the foot is rigid, semi-rigid (a spring) or pinned and checks the plate, the anchors and the concrete under it.")).weak(),
            )
            .wrap(),
        );
        return;
    }
    for (bi, c) in &r.bases {
        let b = &r.bars[*bi];
        let sp = r.supports.iter().find(|s| s.bar == *bi);
        let classes = c
            .axes
            .iter()
            .enumerate()
            .map(|(k, a)| {
                format!(
                    "{}: {}",
                    if k == 0 { "y" } else { "z" },
                    t(match a.class {
                        Class::Rigid => "rigid",
                        Class::SemiRigid => "semi-rigid",
                        Class::Pinned => "pinned",
                    })
                )
            })
            .collect::<Vec<_>>()
            .join(", ");
        let head = format!(
            "{} {} – {}: {}{}",
            sp.map_or("", |s| s.name.as_str()),
            b.mark,
            c.plate.describe(),
            classes,
            if c.lines.is_empty() {
                String::new()
            } else {
                format!(", {} {} %", t("utilisation"), pct(c.util))
            }
        );
        let col = if c.util > 1.0 + 1e-9 {
            err
        } else {
            ui.visuals().text_color()
        };
        egui::CollapsingHeader::new(egui::RichText::new(head).color(col))
            .id_salt(("steel_frame.plate", *bi))
            .default_open(std::env::var("CREABIM_SHOT_OPEN").is_ok_and(|n| b.mark == n))
            .show(ui, |ui| {
                // wrap within the window's visible width
                let right = ui.clip_rect().right() - 12.0;
                ui.set_max_width((right - ui.min_rect().left()).max(200.0));
                if ui.link(t("Select it in the model")).clicked() {
                    *pick = Some(vec![b.id]);
                }
                for i in &c.info {
                    ui.add(egui::Label::new(egui::RichText::new(i).weak()).wrap());
                }
                for (k, a) in c.axes.iter().enumerate() {
                    let plane = if k == 0 { "y" } else { "z" };
                    match (&a.side, a.pocket) {
                        (_, Some(_)) => {
                            ui.label(format!(
                                "{} {plane}: {} – {}",
                                t("Plane"),
                                t("rigid"),
                                a.why
                            ));
                        }
                        (Some(sd), None) => {
                            ui.label(format!(
                                "{} {plane}: Sj,ini = {} kNm/rad {} 30·E·Ic/Lc = {} kNm/rad: {}",
                                t("Plane"),
                                crate::i18n::num(a.sj_pure, 0),
                                if a.class == Class::Rigid { "≥" } else { "<" },
                                crate::i18n::num(a.rigid_limit, 0),
                                t(match a.class {
                                    Class::Rigid => "rigid",
                                    Class::SemiRigid => "semi-rigid",
                                    Class::Pinned => "pinned",
                                })
                            ));
                            for h in &sd.how {
                                ui.add(egui::Label::new(egui::RichText::new(h).weak()).wrap());
                            }
                        }
                        (None, None) => {
                            ui.label(format!(
                                "{} {plane}: {} – {}",
                                t("Plane"),
                                t("pinned"),
                                a.why
                            ));
                        }
                    }
                }
                let res = creabim_services::jointcheck::BoltResult {
                    lines: c.lines.clone(),
                    info: vec![],
                    missing: c.missing.clone(),
                    util: c.util,
                };
                result_grid(ui, &format!("steel_frame.plate_lines.{bi}"), &res);
                for n in &c.notes {
                    ui.add(
                        egui::Label::new(egui::RichText::new(format!("• {n}")).color(warn)).wrap(),
                    );
                }
            });
    }
    if r.base_passes > 1 {
        ui.weak(format!(
            "{} {}",
            t("The frame was solved again with the bases' stiffness from the forces at the feet (5.1.2), times:"),
            r.base_passes
        ));
    }
    ui.add_space(8.0);
}

fn feet_page(ui: &mut egui::Ui, r: &SteelFrame, pick: &mut Option<Vec<ElementId>>) {
    use crate::sheet::{self, Col};
    let t = crate::i18n::tr;
    plates_part(ui, r, pick);
    ui.label(t("The force of each column's foot on its foundation in global axes: N up = tension (pulls the anchors), Vx, Vy horizontal. For each support the combination with the most tension, the most compression and the most shear: the input of the anchors' design (Hilti PROFIS)."));
    let mut rows: Vec<(usize, &str, FootForce)> = vec![];
    for (k, f) in r.feet.iter().enumerate() {
        for (what, ff) in [
            ("most tension", f.tension),
            ("most compression", f.compression),
            ("most shear", f.shear),
        ] {
            if let Some(ff) = ff {
                rows.push((k, what, ff));
            }
        }
    }
    let cols = [
        Col::text("Support"),
        Col::text("Governs"),
        Col::num("N, tension +", "kN"),
        Col::num("Vx", "kN"),
        Col::num("Vy", "kN"),
        Col::num("V", "kN"),
        Col::num("Mx", "kNm"),
        Col::num("My", "kNm"),
        Col::num("Mz", "kNm"),
        Col::text("Combination"),
    ];
    sheet::show(
        ui,
        "steel_frame.feet",
        &cols,
        rows.len(),
        |row, i| {
            let (k, what, f) = rows[i];
            let sp = &r.supports[k];
            row.cell(|ui| {
                if ui
                    .link(format!("{} {}", sp.name, r.bars[sp.bar].mark))
                    .on_hover_text(t("Select it in the model"))
                    .clicked()
                {
                    *pick = Some(vec![r.bars[sp.bar].id]);
                }
            });
            row.text(t(what));
            row.text(f2(f.n));
            row.text(f2(f.vx));
            row.text(f2(f.vy));
            row.text(f2(f.v()));
            row.text(f2(f.mx));
            row.text(f2(f.my));
            row.text(f2(f.mz));
            row.text(format!(
                "{} {}",
                f.combo + 1,
                r.combos.get(f.combo).map(|c| c.name.as_str()).unwrap_or("")
            ));
        },
        None,
    );
    ui.add_space(8.0);
    ui.strong(t(
        "Upright reactions of the load cases (characteristic, pressure on the foundation +) [kN]",
    ));
    egui::Grid::new("steel_frame.per_case")
        .striped(true)
        .show(ui, |ui| {
            ui.strong(t("Support"));
            for c in &r.cases {
                ui.strong(&c.mark);
            }
            ui.end_row();
            for (k, sp) in r.supports.iter().enumerate() {
                ui.label(&sp.name);
                for i in 0..r.cases.len() {
                    let v = r
                        .feet
                        .get(k)
                        .and_then(|f| f.per_case.get(i).copied())
                        .unwrap_or(0.0);
                    ui.label(f2(v));
                }
                ui.end_row();
            }
        });
}

fn sources_page(ui: &mut egui::Ui, r: &SteelFrame) {
    let t = crate::i18n::tr;
    ui.strong(t("What the calculation does not hold yet"));
    let warn = ui.visuals().warn_fg_color;
    for w in [
        "The resistance of hollow section joints (STN EN 1993-1-8, 7.4–7.7), end plates in bending, rod threads and turnbuckles are not checked yet.",
        "The anchors in the concrete by STN EN 1992-4 (cone, pull-out): the norm is not among the sources; the forces on the foundations are the input of Hilti PROFIS. A base plate cast into a floor slab is not covered by STN EN 1993-1-8.",
    ] {
        ui.colored_label(warn, format!("• {}", t(w)));
    }
    for w in &r.waits {
        ui.colored_label(warn, format!("• {w}"));
    }
    ui.add_space(6.0);
    ui.strong(t("Where the values come from"));
    for s in &r.sources {
        ui.label(format!("• {s}"));
    }
}

#[cfg(test)]
mod tests {
    /// The sample shelter as a project with the results written, for a
    /// look in the app: `CREABIM_STEEL_SAMPLE=<.creabim>
    /// CREABIM_STEEL_TSV=<a.tsv:b.tsv> cargo test -p creabim-app
    /// steel_sample_project -- --ignored`.
    #[test]
    #[ignore]
    fn steel_sample_project() {
        let Ok(out) = std::env::var("CREABIM_STEEL_SAMPLE") else {
            return;
        };
        use creabim_services::{statics, steelframe};
        // CREABIM_STEEL_WHICH=bosaniho: George's shelter (PD 11/2023)
        let bos = std::env::var("CREABIM_STEEL_WHICH").is_ok_and(|w| w == "bosaniho");
        let mut m = if bos {
            steelframe::bosaniho_shelter()
        } else {
            steelframe::sample_shelter(4, 1.5, 4.0, 2.6, 2.2)
        };
        // CREABIM_STEEL_TIE=M12:S460: its bracing rods tie rods
        if let Some((size, grade)) = std::env::var("CREABIM_STEEL_TIE").ok().and_then(|v| {
            v.split_once(':')
                .map(|(a, b)| (a.to_string(), b.to_string()))
        }) {
            use creabim_core::framing::{self, Role};
            let rods: Vec<creabim_core::Element> = m
                .iter()
                .filter(|e| framing::of(e).is_some_and(|f| f.role == Role::BracingRod))
                .cloned()
                .collect();
            let mut tx = creabim_core::Transaction::new("tie rods");
            for e in rods {
                let mut f = framing::of(&e).unwrap().clone();
                f.role = Role::TieRod;
                f.turnbuckle = false;
                f.section = size.clone();
                f.grade = grade.clone();
                let mut after = e.clone();
                framing::apply(&mut after, f);
                tx = tx.replace(e, after);
            }
            tx.apply(&mut m).unwrap();
        }
        // CREABIM_STEEL_PLATE=L,B,T[,encased]: every column on that base
        // plate, its foot by the plate (George 2026-12-21)
        if let Ok(v) = std::env::var("CREABIM_STEEL_PLATE") {
            use creabim_core::framing::{self, EndFix, Role};
            let n: Vec<f64> = v.split(',').filter_map(|x| x.trim().parse().ok()).collect();
            let posts: Vec<creabim_core::Element> = m
                .iter()
                .filter(|e| framing::of(e).is_some_and(|f| f.role == Role::SteelColumn))
                .cloned()
                .collect();
            let mut tx = creabim_core::Transaction::new("base plates");
            for e in posts {
                let mut f = framing::of(&e).unwrap().clone();
                f.ends[0] = EndFix::Base;
                f.base = Some(creabim_core::baseplate::BasePlate {
                    l: n.first().copied().unwrap_or(200.0),
                    b: n.get(1).copied().unwrap_or(180.0),
                    t: n.get(2).copied().unwrap_or(10.0),
                    encased: n.get(3).copied().unwrap_or(0.0),
                    ..Default::default()
                });
                let mut after = e.clone();
                framing::apply(&mut after, f);
                tx = tx.replace(e, after);
            }
            tx.apply(&mut m).unwrap();
        }
        // CREABIM_STEEL_DRAWN=L,B,T[,off]: that plate drawn as a slab of
        // steel under every column, `off` mm off its middle along L
        // (George 2026-12-22)
        if let Ok(v) = std::env::var("CREABIM_STEEL_DRAWN") {
            use creabim_core::{Element, ElementKind, Slab};
            let n: Vec<f64> = v
                .split(',')
                .filter_map(|x| x.trim().parse::<f64>().ok())
                .map(|x| x / 1000.0)
                .collect();
            let steel = Element::new(
                "Oceľ S235",
                creabim_core::library::LIBRARY
                    .iter()
                    .find(|e| e.name == "Steel, S235")
                    .map(|e| ElementKind::Material(e.material()))
                    .unwrap(),
            );
            let mut tx = creabim_core::Transaction::new("drawn plates");
            for (k, e) in m
                .iter()
                .filter(|e| matches!(e.kind, ElementKind::Column(_)))
                .enumerate()
            {
                let ElementKind::Column(c) = &e.kind else {
                    continue;
                };
                let across = glam::DVec2::from_angle(c.rotation.to_radians());
                let along = across.perp();
                let (l, b) = (along * n[0] / 2.0, across * n[1] / 2.0);
                let p = c.position + along * n.get(3).copied().unwrap_or(0.0);
                let mut s = Slab::new(
                    c.level,
                    vec![p - b - l, p + b - l, p + b + l, p - b + l],
                    n[2],
                );
                s.top_offset = c.base_offset;
                s.material = Some(steel.id);
                tx = tx.insert(Element::new(
                    format!("Plech {}", k + 1),
                    ElementKind::Slab(s),
                ));
            }
            tx.insert(steel).apply(&mut m).unwrap();
        }
        let mut tables = vec![];
        for p in std::env::var("CREABIM_STEEL_TSV")
            .unwrap_or_default()
            .split(':')
        {
            if let Ok(t) = std::fs::read_to_string(p) {
                tables.extend(creabim_core::fireparams::parse(&t));
            }
        }
        for t in statics::template() {
            if !tables.iter().any(|x| x.id == t.id) {
                tables.push(t);
            }
        }
        let ss = statics::Settings {
            wind_zone: "2".into(),
            terrain: "III".into(),
            snow_zone: "2".into(),
            altitude: Some(if bos { 204.0 } else { 150.0 }),
            ..Default::default()
        };
        let td = statics::take_down(&m, &ss, &tables);
        let set = statics::results(&m, &td, &tables, &ss).with_settings(&ss);
        creabim_core::results::write(&m, set, "2026-12-07")
            .apply(&mut m)
            .unwrap();
        let s = steelframe::Settings {
            roof_g: Some(if bos { 0.3 / 1.375 } else { 0.2 }),
            mesh: bos.then_some((30.0, 3.0)),
            ..Default::default()
        };
        let r = steelframe::calc(&m, &ss, &s, &tables);
        creabim_core::results::write(&m, steelframe::results(&r, &s), "2026-12-07")
            .apply(&mut m)
            .unwrap();
        if bos {
            // the front seen, for drawing rods in it
            let v = creabim_core::View::section(
                glam::DVec2::new(-1.0, -1.0),
                glam::DVec2::new(6.5, -1.0),
                30.0,
                false,
            );
            let e = creabim_core::Element::new("Pohľad predný", creabim_core::ElementKind::View(v));
            creabim_core::Transaction::new("view")
                .insert(e)
                .apply(&mut m)
                .unwrap();
        }
        let doc = creabim_core::Document::from_model(m);
        creabim_store::save(&out, &doc).unwrap();
    }
}
