//! The fittings schedule: the elbows, tees, branches, reducers and
//! transitions the pipes drawn need where they meet
//! ([`creabim_services::fittings`]), counted by system.

use super::CreaBimApp;
use creabim_core::mep::{FittingKind, OwnFitting, OwnJoint};
use creabim_core::{Element, ElementKind};
use creabim_services::fittings::{self, Fitting, Joint};
use eframe::egui::{self, Vec2};

impl CreaBimApp {
    /// `calc:fittings` from the Plumbing tab: find them and show the window.
    pub(super) fn fittings_action(&mut self, head: &str, arg: &str) -> bool {
        if head != "calc" || arg != "fittings" {
            return false;
        }
        let found = fittings::derive(self.doc.model());
        self.status = if found.is_empty() {
            crate::i18n::tr("No pipes meet yet: there are no fittings to list.")
        } else {
            format!("{}: {}", crate::i18n::tr("Fittings"), found.len())
        };
        self.fittings = Some(found);
        true
    }

    /// The schedule's window, while it is open.
    pub(super) fn fittings_window(&mut self, ctx: &egui::Context) {
        let Some(found) = &self.fittings else {
            return;
        };
        let t = crate::i18n::tr;
        // by kind, system and size: the valves themselves
        let mut valves: std::collections::BTreeMap<
            (&'static str, String, u32),
            Vec<creabim_core::ElementId>,
        > = Default::default();
        for e in self.doc.model().iter() {
            let creabim_core::ElementKind::Valve(v) = &e.kind else {
                continue;
            };
            let (Some(k), Some(p)) = (v.kind_def(), v.host(self.doc.model())) else {
                continue;
            };
            valves
                .entry((k.name, p.system.clone(), p.nominal_mm.round() as u32))
                .or_default()
                .push(e.id);
        }
        let mut open = true;
        let mut again = false;
        let mut select: Option<Vec<creabim_core::ElementId>> = None;
        let area = self.mat.area.unwrap_or_else(|| ctx.content_rect());
        super::shell::window(t("Fittings schedule"))
            .id(egui::Id::new("fittings.schedule"))
            .open(&mut open)
            .default_pos(area.center() - Vec2::new(280.0, 220.0))
            .default_size(crate::app::shell::at_least(Vec2::new(560.0, 440.0)))
            .constrain_to(area)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if ui.button(t("Find again")).clicked() {
                        again = true;
                    }
                    ui.weak(t(
                        "Found from how the pipes meet; pipe that is bent takes no elbow.",
                    ));
                });
                if found.is_empty() && valves.is_empty() {
                    ui.label(t("No pipes meet yet: there are no fittings to list."));
                }
                egui::ScrollArea::vertical().show(ui, |ui| {
                    let lines = fittings::summary(found);
                    let mut system = String::new();
                    egui::Grid::new("fittings.grid")
                        .num_columns(3)
                        .striped(true)
                        .spacing([14.0, 4.0])
                        .show(ui, |ui| {
                            for l in &lines {
                                if l.system != system {
                                    system = l.system.clone();
                                    let name = creabim_core::mep::system(&system)
                                        .map_or(system.clone(), |s| {
                                            format!("{} – {}", s.code, t(s.name))
                                        });
                                    ui.strong(name);
                                    ui.strong(t("Code"));
                                    ui.strong(t("Pieces"));
                                    ui.end_row();
                                }
                                // a click picks the pipes its fittings join
                                if ui.link(&l.label).clicked() {
                                    select = Some(
                                        found
                                            .iter()
                                            .filter(|f: &&Fitting| {
                                                f.system == l.system && f.label == l.label
                                            })
                                            .flat_map(|f| f.pipes.iter().copied())
                                            .collect(),
                                    );
                                }
                                ui.label(&l.code);
                                ui.label(l.count.to_string());
                                ui.end_row();
                            }
                        });
                    // the insulation the pipes need (PilonDesigner's)
                    let ins = fittings::insulation(self.doc.model(), 5.0);
                    if !ins.is_empty() {
                        ui.add_space(8.0);
                        egui::Grid::new("fittings.insulation")
                            .num_columns(4)
                            .striped(true)
                            .spacing([14.0, 4.0])
                            .show(ui, |ui| {
                                ui.strong(t("Pipe insulation"));
                                ui.strong(t("System"));
                                ui.strong(t("Length, m"));
                                ui.strong(t("With 5 % for offcuts, m"));
                                ui.end_row();
                                for l in &ins {
                                    let what = if l.heat {
                                        t("heat (λ ≤ 0,035 W/m·K)")
                                    } else {
                                        t("against condensation (rubber / PE)")
                                    };
                                    let text = format!(
                                        "{} {what}, Ø {} mm, {} {} mm",
                                        t("Insulation"),
                                        crate::i18n::num(l.outer_mm, 0),
                                        t("thickness"),
                                        crate::i18n::num(l.mm, 0)
                                    );
                                    if ui.link(text).clicked() {
                                        select = Some(l.pipes.clone());
                                    }
                                    ui.label(&l.system);
                                    ui.label(crate::i18n::num(l.length, 2));
                                    ui.label(crate::i18n::num(l.gross, 2));
                                    ui.end_row();
                                }
                            });
                    }
                    // supports and thermal expansion (the makers' manuals)
                    let runs = creabim_services::expansion::runs(
                        self.doc.model(),
                        &creabim_services::expansion::Temps::default(),
                    );
                    let sup = creabim_services::expansion::supports(&runs);
                    if !sup.is_empty() {
                        ui.add_space(8.0);
                        egui::Grid::new("fittings.supports")
                            .num_columns(4)
                            .striped(true)
                            .spacing([14.0, 4.0])
                            .show(ui, |ui| {
                                ui.strong(t("Pipe supports (clips)"));
                                ui.strong(t("System"));
                                ui.strong(t("Pieces"));
                                ui.strong(t("fixed / sliding"));
                                ui.end_row();
                                for (system, name, d, n, fixed) in &sup {
                                    let text = format!("{} Ø {} mm, {name}", t("Pipe clip"), crate::i18n::num(*d, 0));
                                    if ui.link(text).clicked() {
                                        select = Some(
                                            runs.iter()
                                                .filter(|r| &r.system == system && (r.outer_mm - d).abs() < 0.05)
                                                .flat_map(|r| r.pipes.iter().copied())
                                                .collect(),
                                        );
                                    }
                                    ui.label(system);
                                    ui.label(n.to_string());
                                    ui.label(fixed.map_or("-".into(), |f| format!("{f} / {}", n - f)));
                                    ui.end_row();
                                }
                            });
                        if sup.iter().any(|s| s.4.is_some()) {
                            ui.weak(t("Wavin AS+: a fixed clip on every piece of a riser between two floors (in buildings over 3 storeys right over the fitting at its foot, a sliding one at most 2 m above it) and on every horizontal pipe of at most 3 m; the others slide (technical manual 2019, p. 12, 22)."));
                        }
                    }
                    let hangers = creabim_services::expansion::hangers(self.doc.model(), &runs);
                    if !hangers.is_empty() {
                        ui.add_space(8.0);
                        ui.strong(t("Threaded rods of the hung Wavin AS+ pipes"));
                        egui::Grid::new("fittings.rods")
                            .num_columns(4)
                            .striped(true)
                            .spacing([14.0, 4.0])
                            .show(ui, |ui| {
                                for h in ["Pipe run", "under the slab, mm", "M10 at most 4.6 / 4.8 / 8.8, mm", "Rod"] {
                                    ui.strong(t(h));
                                }
                                ui.end_row();
                                let num = crate::i18n::num;
                                for h in &hangers {
                                    let name = format!("{} Ø {}", h.system, num(h.outer_mm, 0));
                                    if ui.link(name).clicked() {
                                        select = Some(h.pipes.clone());
                                    }
                                    ui.label(num(h.gap_mm, 0));
                                    ui.label(format!(
                                        "{} / {} / {}",
                                        num(h.max_mm[0], 0),
                                        num(h.max_mm[1], 0),
                                        num(h.max_mm[2], 0)
                                    ));
                                    match h.class() {
                                        Some(0) => {
                                            ui.label("M10 4.6");
                                        }
                                        Some(c) => {
                                            ui.colored_label(
                                                ui.visuals().warn_fg_color,
                                                format!("M10 {}", creabim_services::expansion::ROD_CLASSES[c]),
                                            );
                                        }
                                        None => {
                                            ui.colored_label(
                                                ui.visuals().error_fg_color,
                                                t("too long even for 8.8: a bracket or the pipe higher"),
                                            );
                                        }
                                    }
                                    ui.end_row();
                                }
                            });
                        ui.weak(t("The longest M10 rod by its strength class (Wavin AS+ technical manual 2019, p. 14); with the class not known 4.6. The distance is from the slab's underside to the pipe's top, so the rod itself is shorter. A horizontal run counts as hung when it lies within 1 m under a slab."));
                    }
                    let hot: Vec<_> = runs.iter().filter(|r| r.dl.is_some_and(|d| d >= 1.0)).collect();
                    if !hot.is_empty() {
                        ui.add_space(8.0);
                        ui.strong(t("Thermal expansion of the runs"));
                        ui.weak(t(
                            "Δl = α·L·Δt, free arm Ls = k·√(D·Δl), U compensator Lk = 2·Δl + 150 mm, at least 10·D (Wavin, HERZ). Laid at 20 °C.",
                        ));
                        egui::Grid::new("fittings.expansion")
                            .num_columns(6)
                            .striped(true)
                            .spacing([12.0, 4.0])
                            .show(ui, |ui| {
                                for h in ["Run", "L, m", "Δt, K", "Δl, mm", "Ls / arm, mm", "Compensation"] {
                                    ui.strong(t(h));
                                }
                                ui.end_row();
                                let num = crate::i18n::num;
                                for r in hot {
                                    let name = format!("{} Ø {}", r.system, num(r.outer_mm, 0));
                                    if ui.link(name).clicked() {
                                        select = Some(r.pipes.clone());
                                    }
                                    ui.label(num(r.length, 2));
                                    ui.label(num(r.dt, 0));
                                    ui.label(num(r.dl.unwrap_or(0.0), 1));
                                    ui.label(format!(
                                        "{} / {}",
                                        num(r.arm_needed.unwrap_or(0.0), 0),
                                        r.arm_there.map_or("-".into(), |a| num(a, 0))
                                    ));
                                    if r.arms_ok() {
                                        ui.label(t("the turn takes it"));
                                    } else {
                                        ui.colored_label(
                                            egui::Color32::from_rgb(190, 90, 30),
                                            format!(
                                                "{} {} mm {}",
                                                t("U compensator"),
                                                num(r.compensator.unwrap_or(0.0), 0),
                                                t("or a fixed point halfway")
                                            ),
                                        );
                                    }
                                    ui.end_row();
                                }
                            });
                    }
                    // the valves and accessories put on the pipes
                    if !valves.is_empty() {
                        ui.add_space(8.0);
                        egui::Grid::new("fittings.valves")
                            .num_columns(3)
                            .striped(true)
                            .spacing([14.0, 4.0])
                            .show(ui, |ui| {
                                ui.strong(t("Valves and accessories"));
                                ui.strong(t("System"));
                                ui.strong(t("Pieces"));
                                ui.end_row();
                                for ((name, system, dn), ids) in &valves {
                                    if ui.link(format!("{} DN {dn}", t(name))).clicked() {
                                        select = Some(ids.clone());
                                    }
                                    ui.label(system);
                                    ui.label(ids.len().to_string());
                                    ui.end_row();
                                }
                            });
                    }
                });
            });
        if let Some(ids) = select {
            self.selection.clear();
            self.selection.extend(ids, true);
        }
        if again {
            self.fittings = Some(fittings::derive(self.doc.model()));
        } else if !open {
            self.fittings = None;
        }
    }

    /// The fittings where the ends of pipe `e` meet others, in Properties:
    /// those found from how the pipes run, or chosen by hand.
    pub(super) fn pipe_fittings(&mut self, ui: &mut egui::Ui, e: &Element) {
        let ElementKind::Pipe(_) = &e.kind else {
            return;
        };
        if creabim_core::mep::is_ufh(e) {
            return;
        }
        let model = self.doc.model();
        type Ends = [Option<(Joint, Vec<OwnFitting>)>; 2];
        let at: std::rc::Rc<Ends> = self.memo.get("pipe.fittings", model, e.id, || {
            [false, true].map(|end| {
                let j = fittings::joint(model, e.id, end)?;
                Some((j, fittings::choices(model, e.id, end)))
            })
        });
        if at.iter().all(|x| x.is_none()) {
            return;
        }
        let hint = "say:The fittings are found from how the pipes run and what their maker has. Choose them by hand where the site takes others: the schedules, the take-off and the drawings' marks then have those.";
        if !self.prop_header(ui, "pipefits", "Fittings at its ends", true, Some(hint)) {
            return;
        }
        // (the joint kept with which pipe, at which end; what it has now)
        let mut set: Option<(creabim_core::ElementId, bool, Option<Vec<OwnFitting>>)> = None;
        for (end, x) in [false, true].into_iter().zip(at.iter()) {
            let Some((j, choices)) = x else { continue };
            crate::props::note(
                ui,
                crate::i18n::tr(if end { "At its end" } else { "At its start" }),
            );
            ui.push_id(("fits", end), |ui| {
                let Some((on, side)) = j.own else {
                    let names: Vec<&str> = j.parts.iter().map(|p| p.label.as_str()).collect();
                    if names.is_empty() {
                        ui.label(crate::i18n::tr("No fitting"));
                    }
                    for n in names {
                        ui.label(n);
                    }
                    if crate::props::action(
                        ui,
                        "",
                        "Choose by hand",
                        "The fittings here no longer follow how the pipes run",
                        true,
                    )
                    .clicked()
                    {
                        set = Some((e.id, end, Some(j.parts.clone())));
                    }
                    return;
                };
                let mut parts = j.parts.clone();
                if fitting_rows(ui, &mut parts, choices) {
                    set = Some((on, side, Some(parts)));
                }
                if crate::props::action(
                    ui,
                    "",
                    "Follow again",
                    "The fittings are found from how the pipes run again",
                    true,
                )
                .clicked()
                {
                    set = Some((on, side, None));
                }
            });
        }
        let Some((on, side, parts)) = set else { return };
        let r = self.doc.edit_merged(on, "Fittings chosen by hand", |e| {
            if let ElementKind::Pipe(p) = &mut e.kind {
                p.fits.retain(|f| f.end != side);
                p.fits
                    .extend(parts.map(|parts| OwnJoint { end: side, parts }));
            }
        });
        self.report(r, crate::i18n::tr("Fittings chosen by hand"));
    }
}

/// The fittings chosen by hand at one place: each from the makers' list or
/// typed, taken away, another added; whether something changed.
fn fitting_rows(ui: &mut egui::Ui, parts: &mut Vec<OwnFitting>, choices: &[OwnFitting]) -> bool {
    let mut changed = false;
    let mut gone = None;
    for (k, p) in parts.iter_mut().enumerate() {
        ui.push_id(k, |ui| {
            let mut kind = p.kind;
            crate::props::row(ui, "Kind", |ui| {
                egui::ComboBox::from_id_salt("kind")
                    .selected_text(crate::i18n::tr(kind.label()))
                    .width(ui.available_width())
                    .show_ui(ui, |ui| {
                        for k in KINDS {
                            ui.selectable_value(&mut kind, k, crate::i18n::tr(k.label()));
                        }
                    });
            });
            if kind != p.kind {
                p.kind = kind;
                // the maker's of that kind, else its bare name with sizes
                match choices.iter().find(|c| c.kind == kind) {
                    Some(c) => *p = c.clone(),
                    None => {
                        p.label = kind.label().to_string();
                        p.code.clear();
                    }
                }
                changed = true;
            }
            let of: Vec<&OwnFitting> = choices.iter().filter(|c| c.kind == p.kind).collect();
            if !of.is_empty() {
                crate::props::row(ui, "From the maker's list", |ui| {
                    egui::ComboBox::from_id_salt("choice")
                        .selected_text(if of.iter().any(|c| *c == p) {
                            p.label.clone()
                        } else {
                            "–".to_string()
                        })
                        .width(ui.available_width())
                        .show_ui(ui, |ui| {
                            for c in of {
                                let text = if c.code.is_empty() {
                                    c.label.clone()
                                } else {
                                    format!("{} ({})", c.label, c.code)
                                };
                                if ui.selectable_label(c == p, text).clicked() && c != p {
                                    *p = c.clone();
                                    changed = true;
                                }
                            }
                        });
                });
            }
            changed |= crate::props::row(ui, "Name", |ui| {
                crate::props::fill(ui, egui::TextEdit::singleline(&mut p.label)).changed()
            });
            changed |= crate::props::row(ui, "Code", |ui| {
                crate::props::fill(ui, egui::TextEdit::singleline(&mut p.code)).changed()
            });
            if matches!(p.kind, FittingKind::Elbow | FittingKind::Branch) {
                let mut a = p.angle.unwrap_or(90.0);
                if crate::props::row(ui, "Angle", |ui| {
                    crate::props::fill(
                        ui,
                        egui::DragValue::new(&mut a).range(1.0..=180.0).suffix("°"),
                    )
                    .changed()
                }) {
                    p.angle = Some(a);
                    changed = true;
                }
            }
            if crate::props::action(ui, "", "Remove the fitting", "", true).clicked() {
                gone = Some(k);
            }
        });
        ui.add_space(4.0);
    }
    if let Some(k) = gone {
        parts.remove(k);
        changed = true;
    }
    if crate::props::action(ui, "", "Add a fitting", "", true).clicked() {
        let next = parts
            .last()
            .cloned()
            .or_else(|| choices.first().cloned())
            .unwrap_or(OwnFitting {
                kind: FittingKind::Elbow,
                label: FittingKind::Elbow.label().to_string(),
                code: String::new(),
                d: vec![],
                angle: Some(90.0),
            });
        parts.push(next);
        changed = true;
    }
    changed
}

const KINDS: [FittingKind; 7] = [
    FittingKind::Elbow,
    FittingKind::Tee,
    FittingKind::Branch,
    FittingKind::Cross,
    FittingKind::Reducer,
    FittingKind::Transition,
    FittingKind::Plug,
];
