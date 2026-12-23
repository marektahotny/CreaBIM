//! The check of a classic timber roof (Statika › Posúdenie krovu, George
//! 2026-12-06), in the way of his sample (Statika-Falusi 04/2019,
//! FIN EC): the drawn framing becomes plane frames,
//! loaded with the roof's build-up, its snow and a ceiling hung on the
//! collars, and each member is checked by STN EN 1995-1-1 with the norm
//! values of the project's tables ([`creabim_services::roofcheck`]).
//! The window shows the frames with their forces, the checks and the
//! reactions, writes the utilisations to the members and saves the
//! protocol as a PDF.

use super::CreaBimApp;
use creabim_core::fireparams::ParamTable;
use creabim_core::ElementId;
use creabim_services::frame2d::Station;
use creabim_services::roofcheck::{self, RoofCheck, Settings};
use creabim_services::statics;
use eframe::egui::{self, Color32, Pos2, Stroke, Vec2};

/// The window's state.
#[derive(Clone, Debug, Default)]
pub struct RoofCheckState {
    pub s: Settings,
    pub page: usize,
    /// The force drawn: 0 N, 1 V, 2 M, 3 the deformed shape.
    pub force: usize,
    /// The combination drawn, by number among the frame's.
    pub combo: usize,
    /// The check for the model's revision, the settings and the tables.
    cache: Option<(u64, Settings, usize, RoofCheck)>,
    /// The sizes proposed for the members that do not pass, likewise.
    proposals: Option<(
        u64,
        Settings,
        usize,
        Vec<creabim_services::resize::Proposal>,
    )>,
}

const PAGES: [&str; 4] = [
    "Frames",
    "Checks",
    "Reactions",
    "Sources and missing values",
];

fn f2(v: f64) -> String {
    crate::i18n::num(v, 2)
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
    /// `statics:roof`: open the window; `statics:roof-pdf`: save the
    /// protocol.
    pub(super) fn roof_check_action(&mut self, head: &str, arg: &str) -> bool {
        if head != "statics" {
            return false;
        }
        match arg {
            "roof" => {
                if self.roof_check.is_none() {
                    self.roof_check = Some(RoofCheckState {
                        s: self.saved_settings(roofcheck::CALC).unwrap_or_default(),
                        ..Default::default()
                    });
                }
            }
            "roof-pdf" => self.roof_check_pdf(),
            _ if arg.starts_with("roof-force") => {
                // "roof-force2": the frames' moments drawn (by eye)
                // ("roof-force3": the deformed shape)
                let n = arg[10..].parse::<usize>().unwrap_or(0).min(3);
                self.roof_check_action("statics", "roof");
                if let Some(st) = self.roof_check.as_mut() {
                    st.force = n;
                    st.combo = 2;
                }
            }
            _ => {
                // "roof-page2": the window on that page (for checking by eye)
                let Some(n) = arg
                    .strip_prefix("roof-page")
                    .and_then(|n| n.parse::<usize>().ok())
                else {
                    return false;
                };
                self.roof_check_action("statics", "roof");
                if let Some(st) = self.roof_check.as_mut() {
                    st.page = n.min(PAGES.len() - 1);
                }
            }
        }
        true
    }

    /// The statics' settings the check reads (snow zone, altitude,
    /// roofing): the open statics window's, else the last written.
    pub(super) fn roof_statics_settings(&self) -> statics::Settings {
        self.statics
            .as_ref()
            .map(|s| s.s.clone())
            .or_else(|| self.saved_settings("statics"))
            .unwrap_or_default()
    }

    /// The check as the window's settings (or the last written ones) say.
    pub(super) fn roof_check_now(&self) -> (Settings, RoofCheck, Vec<ParamTable>) {
        let s = self
            .roof_check
            .as_ref()
            .map(|r| r.s.clone())
            .or_else(|| self.saved_settings(roofcheck::CALC))
            .unwrap_or_default();
        let tables = self.statics_tables();
        let rc = roofcheck::check(self.doc.model(), &self.roof_statics_settings(), &s, &tables);
        (s, rc, tables)
    }

    /// Save the protocol as a PDF next to the project.
    pub(super) fn roof_check_pdf(&mut self) {
        let t = crate::i18n::tr;
        let (s, rc, tables) = self.roof_check_now();
        if rc.frames.is_empty() {
            self.status =
                t("No roof frame to check: draw the timber roof first (Statics › Timber roof).");
            return;
        }
        let project = self
            .doc
            .model()
            .project_info()
            .map(|(_, p)| p.name.clone())
            .unwrap_or_default();
        let bytes = creabim_geom::roofreport::pdf(&rc, &s, &tables, &project);
        let default = super::with_extension(&self.path, "posudenie-krovu.pdf");
        let Some(out) = self.export_to(default) else {
            return;
        };
        let r = std::fs::write(&out, bytes);
        self.report(r, format!("{} {out}", t("Saved")));
    }

    /// The window, while it is open.
    pub(super) fn roof_check_window(&mut self, ctx: &egui::Context) {
        let Some(mut st) = self.roof_check.take() else {
            return;
        };
        let t = crate::i18n::tr;
        let tables = self.statics_tables();
        let tk = tables_key(&tables);
        let rev = self.doc.model().revision();
        let fresh = matches!(&st.cache, Some((r, s, k, _)) if *r == rev && *s == st.s && *k == tk);
        if !fresh {
            let ss = self.roof_statics_settings();
            let rc = roofcheck::check(self.doc.model(), &ss, &st.s, &tables);
            st.cache = Some((rev, st.s.clone(), tk, rc));
        }
        let Some((_, _, _, rc)) = st.cache.clone() else {
            self.roof_check = Some(st);
            return;
        };
        // the sizes proposed, when the checks are shown (each size is a
        // whole check again)
        if st.page == 1 {
            let fresh =
                matches!(&st.proposals, Some((r, s, k, _)) if *r == rev && *s == st.s && *k == tk);
            if !fresh {
                let ss = self.roof_statics_settings();
                let p = roofcheck::proposals(self.doc.model(), &ss, &st.s, &tables, &rc);
                st.proposals = Some((rev, st.s.clone(), tk, p));
            }
        }
        let props = st
            .proposals
            .as_ref()
            .map(|p| p.3.clone())
            .unwrap_or_default();
        let mut take: Option<creabim_services::resize::Proposal> = None;
        let found = roofcheck::results(&rc, &st.s);
        let written = self.is_written(&found);
        let (mut write_now, mut params, mut pdf) = (false, false, false);
        let mut open = true;
        let mut pick: Option<Vec<ElementId>> = None;
        let area = self.mat.area.unwrap_or_else(|| ctx.content_rect());
        super::shell::window(t("Timber roof check (STN EN 1995-1-1)"))
            .id(egui::Id::new("roof_check"))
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
                        .on_hover_text(t("The check in the form of the sample: loads, static scheme, material list, sections, combinations, diagrams, reactions and the check of each member"))
                        .clicked()
                    {
                        pdf = true;
                    }
                    if ui
                        .button(t("Fill in the norm values…"))
                        .on_hover_text(t("The statics' tables of the norms (STN EN 1990, 1991, 338, 1995, 1992): every value is empty until you type it from the standard"))
                        .clicked()
                    {
                        params = true;
                    }
                });
                settings(ui, &mut st.s, &rc);
                ui.horizontal_wrapped(|ui| {
                    for (i, p) in PAGES.iter().enumerate() {
                        ui.selectable_value(&mut st.page, i, t(p));
                    }
                });
                ui.separator();
                egui::ScrollArea::vertical().show(ui, |ui| match st.page {
                    0 => frames_page(ui, &mut st, &rc),
                    1 => {
                        super::staticsui::proposals_ui(ui, &props, &mut take, &mut pick);
                        checks_page(ui, &rc, &mut pick)
                    }
                    2 => reactions_page(ui, &rc),
                    _ => sources_page(ui, &rc),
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
            self.roof_check_pdf();
        }
        if let Some(p) = take {
            self.take_proposal(&p);
        }
        self.roof_check = if open { Some(st) } else { None };
    }
}

/// The loads and how the frames are taken.
fn settings(ui: &mut egui::Ui, s: &mut Settings, rc: &RoofCheck) {
    let t = crate::i18n::tr;
    egui::Grid::new("roof_check.settings")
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
                    s.roof_g = typed.then_some(rc.roof.g.max(0.01));
                }
                if let Some(g) = s.roof_g.as_mut() {
                    ui.add(egui::DragValue::new(g).speed(0.01).range(0.0..=20.0).max_decimals(3).suffix(" kN/m²"));
                } else {
                    ui.label(format!("{} kN/m²", f2(rc.roof.g.max(0.0))));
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
                    s.snow = typed.then_some(rc.roof.s.unwrap_or(1.0));
                }
                if let Some(v) = s.snow.as_mut() {
                    ui.add(egui::DragValue::new(v).speed(0.01).range(0.0..=20.0).max_decimals(3).suffix(" kN/m²"));
                } else {
                    ui.label(rc.roof.s.map_or("—".into(), |v| format!("{} kN/m²", f2(v))));
                    if !rc.roof.s_note.is_empty() {
                        ui.weak(&rc.roof.s_note);
                    }
                }
            });
            ui.end_row();
            ui.label(t("Ceiling hung on the lowest collars gk"));
            ui.add(egui::DragValue::new(&mut s.ceiling).speed(0.01).range(0.0..=10.0).max_decimals(3).suffix(" kN/m²"));
            ui.end_row();
            ui.label(t("Frame"));
            ui.horizontal_wrapped(|ui| {
                ui.checkbox(&mut s.slide, t("one wall plate slides"))
                    .on_hover_text(t("One support of each frame slides across, the other holds (a frame tied at its feet); off: both hold"));
                ui.checkbox(&mut s.ridge_support, t("ridge purlin carries the rafters"))
                    .on_hover_text(t("Off: the ridge purlin only stiffens, as in the sample"));
                ui.checkbox(&mut s.rafter_whole, t("rafter buckles over its whole length"))
                    .on_hover_text(t("In its plane, eaves to ridge (the sample, on the safe side); off: between the frame's nodes"));
            });
            ui.end_row();
        });
}

fn frames_page(ui: &mut egui::Ui, st: &mut RoofCheckState, rc: &RoofCheck) {
    let t = crate::i18n::tr;
    if rc.frames.is_empty() {
        for n in &rc.notes {
            ui.label(n);
        }
        return;
    }
    let shown = st.s.shown.min(rc.frames.len() - 1);
    ui.horizontal_wrapped(|ui| {
        for (i, f) in rc.frames.iter().enumerate() {
            let label = if f.alike > 1 {
                format!("{} (×{})", f.name, f.alike)
            } else {
                f.name.clone()
            };
            if ui.selectable_label(i == shown, label).clicked() {
                st.s.shown = i;
                st.combo = 0;
            }
        }
    });
    let fr = &rc.frames[shown];
    let combos: Vec<usize> = (0..fr.combos.len()).collect();
    ui.horizontal_wrapped(|ui| {
        for (i, name) in ["N", "Vz", "My"].iter().enumerate() {
            ui.selectable_value(&mut st.force, i, *name);
        }
        ui.selectable_value(&mut st.force, 3, t("deformed shape"))
            .on_hover_text(t("The frame's deformed shape in the chosen combination (serviceability: the deflections checked), drawn enlarged"));
        ui.separator();
        egui::ComboBox::from_id_salt("roof_check.combo")
            .selected_text(
                fr.combos
                    .get(st.combo)
                    .map(|c| c.name.clone())
                    .unwrap_or_default(),
            )
            .width(320.0)
            .show_ui(ui, |ui| {
                for i in combos {
                    let c = &fr.combos[i];
                    let kind = super::steelframeui::situation(c.uls, c.accidental);
                    ui.selectable_value(&mut st.combo, i, format!("{} {kind}: {}", i + 1, c.name));
                }
            });
        ui.weak(format!(
            "{} {} m, {} {}°",
            t("width"),
            f2(fr.width),
            t("pitch"),
            crate::i18n::num(fr.pitch, 1)
        ));
    });
    let combo = fr
        .combos
        .get(st.combo.min(fr.combos.len().saturating_sub(1)));
    // within the window's visible width (a long settings row widens
    // the content past it)
    let visible = (ui.clip_rect().right() - ui.cursor().left() - 8.0).max(300.0);
    let size = Vec2::new(ui.available_width().min(visible).max(300.0), 300.0);
    let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 4.0, ui.visuals().extreme_bg_color);
    let ink = ui.visuals().text_color();
    // fit the frame
    let (mut lo, mut hi) = (glam::DVec2::splat(f64::MAX), glam::DVec2::splat(f64::MIN));
    for n in &fr.fe.nodes {
        lo = lo.min(glam::DVec2::new(n.x, n.z));
        hi = hi.max(glam::DVec2::new(n.x, n.z));
    }
    let span = (hi - lo).max(glam::DVec2::splat(0.5));
    let k = ((rect.width() as f64 - 60.0) / span.x).min((rect.height() as f64 - 80.0) / span.y);
    let mid = (lo + hi) / 2.0;
    let at = |x: f64, z: f64| -> Pos2 {
        rect.center() + Vec2::new(((x - mid.x) * k) as f32, (-(z - mid.y) * k) as f32)
    };
    if st.force == 3 {
        deformed_shape(&painter, rect, fr, combo, rc, &at, ink);
        ui.add_space(6.0);
        for n in &fr.notes {
            ui.weak(n);
        }
        return;
    }
    let failing = failing_members(fr, rc);
    let val = |s: &Station| match st.force {
        0 => s.n,
        1 => s.v,
        _ => s.m,
    };
    let peak = combo
        .map(|c| {
            c.sol
                .stations
                .iter()
                .flatten()
                .map(|s| val(s).abs())
                .fold(0.0, f64::max)
        })
        .unwrap_or(0.0);
    let scale = if peak > 1e-9 { 30.0 / peak } else { 0.0 };
    let plus = Color32::from_rgb(70, 130, 200);
    let minus = Color32::from_rgb(210, 80, 70);
    for (i, m) in fr.fe.members.iter().enumerate() {
        let (a, b) = (&fr.fe.nodes[m.a], &fr.fe.nodes[m.b]);
        let (pa, pb) = (at(a.x, a.z), at(b.x, b.z));
        let bad = fr.owner.get(i).is_some_and(|o| failing.contains(o));
        painter.line_segment(
            [pa, pb],
            Stroke::new(if bad { 3.0 } else { 2.0 }, if bad { FAIL } else { ink }),
        );
        let Some(c) = combo else { continue };
        let Some(stations) = c.sol.stations.get(i) else {
            continue;
        };
        let len = ((b.x - a.x).powi(2) + (b.z - a.z).powi(2)).sqrt().max(1e-9);
        let dir = (pb - pa).normalized();
        // screen y is down: the left normal is (dir.y, -dir.x)
        let left = Vec2::new(dir.y, -dir.x);
        let side = if st.force == 2 { -left } else { left };
        let mut prev: Option<Pos2> = None;
        let flip = st.force == 2 && (dir.x < -1e-6 || (dir.x.abs() <= 1e-6 && dir.y > 0.0));
        let mut extreme: Option<(f64, Pos2)> = None;
        for s in stations {
            let p = pa + (pb - pa) * (s.s / len) as f32;
            let v = val(s);
            let q = p + side * (v * scale) as f32;
            let col = if (v >= 0.0) != flip { plus } else { minus };
            painter.line_segment([p, q], Stroke::new(1.0, col.gamma_multiply(0.6)));
            if let Some(pr) = prev {
                painter.line_segment([pr, q], Stroke::new(1.5, col));
            }
            prev = Some(q);
            if extreme.is_none_or(|e| v.abs() > e.0.abs()) {
                extreme = Some((v, q));
            }
        }
        if let Some((v, q)) = extreme {
            if v.abs() > 0.05 && v.abs() > peak * 0.15 {
                let shown = if flip { -v } else { v };
                painter.text(
                    q + side * 8.0,
                    egui::Align2::CENTER_CENTER,
                    crate::i18n::num(shown, 1),
                    egui::FontId::proportional(11.0),
                    ink,
                );
            }
        }
    }
    for s in &fr.supports {
        let n = &fr.fe.nodes[s.node];
        let p = at(n.x, n.z);
        let tri = vec![p, p + Vec2::new(-6.0, 10.0), p + Vec2::new(6.0, 10.0)];
        painter.add(egui::Shape::convex_polygon(
            tri,
            Color32::TRANSPARENT,
            Stroke::new(1.5, ink),
        ));
        if !s.holds_x {
            painter.line_segment(
                [p + Vec2::new(-8.0, 13.0), p + Vec2::new(8.0, 13.0)],
                Stroke::new(1.5, ink),
            );
        }
    }
    let unit = ["kN", "kN", "kNm"][st.force.min(2)];
    painter.text(
        rect.left_top() + Vec2::new(8.0, 8.0),
        egui::Align2::LEFT_TOP,
        format!(
            "{} [{unit}]  max {}",
            ["N", "Vz", "My"][st.force.min(2)],
            crate::i18n::num(peak, 2)
        ),
        egui::FontId::proportional(12.0),
        ink,
    );
    ui.add_space(6.0);
    for n in &fr.notes {
        ui.weak(n);
    }
}

/// Red: a member whose check does not satisfy.
pub(crate) const FAIL: Color32 = Color32::from_rgb(220, 40, 40);

/// The frame's drawn members (by index) whose check does not satisfy.
fn failing_members(fr: &roofcheck::Frame, rc: &RoofCheck) -> Vec<usize> {
    fr.members
        .iter()
        .enumerate()
        .filter(|(_, m)| {
            rc.checks.iter().any(|c| {
                c.frame == fr.name
                    && c.ok() == Some(false)
                    && c.ids.iter().any(|id| m.ids.contains(id))
            })
        })
        .map(|(i, _)| i)
        .collect()
}

/// The frame drawn faint and over it its deformed shape in the
/// combination, enlarged so the largest move is 40 px, with the largest
/// move written; a member that does not satisfy in red.
#[allow(clippy::too_many_arguments)]
fn deformed_shape(
    painter: &egui::Painter,
    rect: egui::Rect,
    fr: &roofcheck::Frame,
    combo: Option<&roofcheck::Combo>,
    rc: &RoofCheck,
    at: &dyn Fn(f64, f64) -> Pos2,
    ink: Color32,
) {
    let t = crate::i18n::tr;
    let faint = ink.gamma_multiply(0.35);
    for m in &fr.fe.members {
        let (a, b) = (&fr.fe.nodes[m.a], &fr.fe.nodes[m.b]);
        painter.line_segment([at(a.x, a.z), at(b.x, b.z)], Stroke::new(1.5, faint));
    }
    let Some(c) = combo else { return };
    let peak = c
        .sol
        .stations
        .iter()
        .flatten()
        .map(|s| s.ux.hypot(s.uz))
        .fold(0.0, f64::max);
    // metres to pixels: the largest move 40 px
    let k_px = {
        let (a, b) = (at(0.0, 0.0), at(1.0, 0.0));
        (b.x - a.x).abs().max(1e-6) as f64
    };
    let scale = if peak > 1e-12 {
        40.0 / k_px / peak
    } else {
        0.0
    };
    let failing = failing_members(fr, rc);
    let col = Color32::from_rgb(40, 110, 200);
    let mut worst: Option<(f64, Pos2)> = None;
    for (i, m) in fr.fe.members.iter().enumerate() {
        let (a, b) = (&fr.fe.nodes[m.a], &fr.fe.nodes[m.b]);
        let Some(stations) = c.sol.stations.get(i) else {
            continue;
        };
        let len = ((b.x - a.x).powi(2) + (b.z - a.z).powi(2)).sqrt().max(1e-9);
        let pts: Vec<Pos2> = stations
            .iter()
            .map(|s| {
                let f = s.s / len;
                let (x, z) = (a.x + (b.x - a.x) * f, a.z + (b.z - a.z) * f);
                let p = at(x + s.ux * scale, z + s.uz * scale);
                let u = s.ux.hypot(s.uz);
                if worst.is_none_or(|w| u > w.0) {
                    worst = Some((u, p));
                }
                p
            })
            .collect();
        let bad = fr.owner.get(i).is_some_and(|o| failing.contains(o));
        painter.add(egui::Shape::line(
            pts,
            Stroke::new(2.0, if bad { FAIL } else { col }),
        ));
    }
    if let Some((u, p)) = worst.filter(|w| w.0 > 1e-6) {
        painter.circle_filled(p, 3.0, col);
        painter.text(
            p + Vec2::new(6.0, -6.0),
            egui::Align2::LEFT_BOTTOM,
            format!("{} mm", crate::i18n::num(u * 1000.0, 1)),
            egui::FontId::proportional(11.0),
            ink,
        );
    }
    let kind = super::steelframeui::situation(c.uls, c.accidental);
    painter.text(
        rect.left_top() + Vec2::new(8.0, 8.0),
        egui::Align2::LEFT_TOP,
        format!(
            "{} ({kind}: {})  max {} mm, {} ×{}",
            t("deformed shape"),
            c.name,
            crate::i18n::num(peak * 1000.0, 1),
            t("drawn"),
            crate::i18n::num(scale, 0)
        ),
        egui::FontId::proportional(12.0),
        ink,
    );
    if !failing.is_empty() {
        painter.text(
            rect.left_bottom() + Vec2::new(8.0, -8.0),
            egui::Align2::LEFT_BOTTOM,
            t("Red: a member that does not satisfy its check"),
            egui::FontId::proportional(11.0),
            FAIL,
        );
    }
}

fn checks_page(ui: &mut egui::Ui, rc: &RoofCheck, pick: &mut Option<Vec<ElementId>>) {
    use crate::sheet::{self, Col};
    let t = crate::i18n::tr;
    let cols = [
        Col::text("Member"),
        Col::text("Frame"),
        Col::num("NEd", "kN"),
        Col::num("VEd", "kN"),
        Col::num("MEd", "kNm"),
        Col::num("Utilisation", ""),
        Col::text("Governs"),
        Col::text("Combination"),
    ];
    sheet::show(
        ui,
        "roof_check.checks",
        &cols,
        rc.checks.len(),
        |row, i| {
            let c = &rc.checks[i];
            row.cell(|ui| {
                if ui
                    .link(format!("{} {} {}", c.mark, c.role, c.sect))
                    .on_hover_text(t("Select it in the model"))
                    .clicked()
                {
                    *pick = Some(c.ids.clone());
                }
            });
            row.text(c.frame.clone());
            row.text(crate::i18n::num(c.n, 1));
            row.text(crate::i18n::num(c.v, 1));
            row.text(f2(c.m));
            row.cell(|ui| match c.util {
                Some(u) if u <= 1.0 => {
                    ui.label(f2(u));
                }
                Some(u) => {
                    ui.colored_label(ui.visuals().error_fg_color, format!("{} !", f2(u)));
                }
                None => {
                    ui.colored_label(ui.visuals().warn_fg_color, t("waits"));
                }
            });
            let governs = c
                .lines
                .iter()
                .filter(|l| l.1.is_some())
                .max_by(|a, b| a.1.unwrap_or(0.0).total_cmp(&b.1.unwrap_or(0.0)))
                .map(|l| format!("{} ({})", l.0, l.2))
                .unwrap_or_default();
            row.text(governs);
            row.text(c.combo.clone());
        },
        None,
    );
    ui.add_space(8.0);
    for c in &rc.checks {
        egui::CollapsingHeader::new(format!(
            "{} {} {} – {}",
            c.mark,
            c.role,
            c.sect,
            c.util.map_or(t("waits"), f2)
        ))
        .id_salt(("roof_check.check", &c.frame, &c.mark, c.ids.first()))
        .show(ui, |ui| {
            ui.label(format!(
                "{} {}; L = {} m; {}: {} m; kmod {} ; γM {}",
                t("grade"),
                c.grade,
                f2(c.length),
                t("governing point"),
                f2(c.at),
                c.kmod.map_or("—".into(), f2),
                c.gamma_m.map_or("—".into(), f2)
            ));
            ui.label(format!(
                "σ = {} MPa (f = {}), τ = {} MPa (fv,d = {}), σm = {} MPa (fm,d = {})",
                f2(c.sigma_n),
                c.f_n.map_or("—".into(), f2),
                f2(c.tau),
                c.f_v.map_or("—".into(), f2),
                f2(c.sigma_m),
                c.f_m.map_or("—".into(), f2)
            ));
            egui::Grid::new(("roof_check.lines", &c.frame, &c.mark, c.ids.first()))
                .striped(true)
                .show(ui, |ui| {
                    for l in &c.lines {
                        ui.label(&l.0);
                        ui.label(l.1.map_or(t("waits"), f2));
                        ui.weak(&l.2);
                        ui.weak(&l.3);
                        ui.end_row();
                    }
                });
            let warn = ui.visuals().warn_fg_color;
            for w in &c.waits {
                ui.colored_label(warn, format!("{}: {w}", t("Waits for")));
            }
        });
    }
}

fn reactions_page(ui: &mut egui::Ui, rc: &RoofCheck) {
    use crate::sheet::{self, Col};
    let t = crate::i18n::tr;
    let cols = [
        Col::text("Frame"),
        Col::text("Support"),
        Col::num("Rz G1", "kN"),
        Col::num("Rz G2", "kN"),
        Col::num("Rz S", "kN"),
        Col::num("Rz H", "kN"),
        Col::num("Rz,d", "kN"),
        Col::num("Rz,d min", "kN"),
        Col::num("Rz,A", "kN"),
        Col::num("Rx,d", "kN"),
        Col::num("Rz,d", "kN/m"),
    ];
    sheet::show(
        ui,
        "roof_check.reactions",
        &cols,
        rc.reactions.len(),
        |row, i| {
            let r = &rc.reactions[i];
            row.text(r.frame.clone());
            row.text(r.what.clone());
            for v in r.rz.iter().take(3) {
                row.text(f2(*v));
            }
            row.text(f2(r.rz[roofcheck::H]));
            row.text(r.rz_d.map_or("—".into(), f2));
            row.text(r.rz_min.map_or("—".into(), f2));
            row.text(r.rz_a.map_or("—".into(), f2));
            row.text(r.rx_d.map_or("—".into(), f2));
            row.text(r.per_m.map_or("—".into(), f2));
        },
        None,
    );
    ui.weak(t("Characteristic by load case (G1 self-weight, G2 permanent, S snow, H roof imposed load) and the worst of the ultimate combinations, upward +; the least below 0 lifts the support (anchor it); Rz,A the greatest of the accidental combinations (exceptional snow); per m: over the frame's width."));
}

fn sources_page(ui: &mut egui::Ui, rc: &RoofCheck) {
    let t = crate::i18n::tr;
    ui.strong(t("Where the values come from"));
    for s in &rc.sources {
        ui.label(format!("• {s}"));
    }
    ui.add_space(6.0);
    for n in &rc.notes {
        ui.label(format!("• {n}"));
    }
    if !rc.left_out.is_empty() {
        ui.add_space(6.0);
        ui.strong(t("Members in no frame"));
        for l in &rc.left_out {
            ui.label(format!("• {l}"));
        }
    }
    if !rc.waits.is_empty() {
        ui.add_space(6.0);
        ui.strong(t("Waits for the norm values"));
        let warn = ui.visuals().warn_fg_color;
        for w in &rc.waits {
            ui.colored_label(warn, format!("• {w}"));
        }
    }
}

#[cfg(test)]
mod tests {
    /// A project with the wind's settings (zone 2, terrain III) and the
    /// check written, for a look in the app: `CREABIM_ROOF_MODEL=<in>
    /// CREABIM_ROOF_WIND=<out> CREABIM_ROOF_TSV=<a.tsv:b.tsv>`.
    #[test]
    #[ignore]
    fn roof_wind_project() {
        let (Ok(inp), Ok(out)) = (
            std::env::var("CREABIM_ROOF_MODEL"),
            std::env::var("CREABIM_ROOF_WIND"),
        ) else {
            return;
        };
        use creabim_services::{roofcheck, statics};
        let mut m = creabim_store::load(&inp).unwrap().into_parts().0;
        let mut tables = vec![];
        for p in std::env::var("CREABIM_ROOF_TSV")
            .unwrap_or_default()
            .split(':')
        {
            if let Ok(t) = std::fs::read_to_string(p) {
                tables.extend(creabim_core::fireparams::parse(&t));
            }
        }
        let ss = statics::Settings {
            wind_zone: "2".into(),
            terrain: "III".into(),
            snow_zone: "2".into(),
            altitude: Some(300.0),
            ..Default::default()
        };
        let td = statics::take_down(&m, &ss, &tables);
        let set = statics::results(&m, &td, &tables, &ss).with_settings(&ss);
        creabim_core::results::write(&m, set, "2026-12-06")
            .apply(&mut m)
            .unwrap();
        let s = roofcheck::Settings::default();
        let rc = roofcheck::check(&m, &ss, &s, &tables);
        creabim_core::results::write(&m, roofcheck::results(&rc, &s), "2026-12-06")
            .apply(&mut m)
            .unwrap();
        let doc = creabim_core::Document::from_model(m);
        creabim_store::save(&out, &doc).unwrap();
    }

    /// The sample's roof (Statika-Falusi 2019) as a project, for a look
    /// in the app: `CREABIM_ROOF_SAMPLE=<.creabim> cargo test -p
    /// creabim-app roof_sample_project -- --ignored`.
    #[test]
    #[ignore]
    fn roof_sample_project() {
        let Ok(out) = std::env::var("CREABIM_ROOF_SAMPLE") else {
            return;
        };
        use creabim_services::roofcheck;
        let mut m = roofcheck::sample_roof(3, 0.9);
        // the sample's loads, written with the results (the window opens
        // with them)
        let s = roofcheck::Settings {
            roof_g: Some(0.70),
            snow: Some(1.05),
            ceiling: 0.40,
            ..Default::default()
        };
        let tables = std::env::var("CREABIM_ROOF_TSV")
            .ok()
            .and_then(|p| std::fs::read_to_string(p).ok())
            .map(|t| creabim_core::fireparams::parse(&t))
            .unwrap_or_default();
        let rc = roofcheck::check(&m, &Default::default(), &s, &tables);
        let tx = creabim_core::results::write(&m, roofcheck::results(&rc, &s), "2026-12-06");
        tx.apply(&mut m).unwrap();
        let doc = creabim_core::Document::from_model(m);
        creabim_store::save(&out, &doc).unwrap();
    }
}
