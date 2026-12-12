//! Check chimney outlet heights ([`creabim_core::chimneycheck`]): every
//! chimney, the height its outlet must reach above the terrain and above
//! the roof, where it is from, and the chimney shown from its row.

use super::CreaBimApp;
use crate::sheet::{self, Col};
use creabim_core::chimneycheck::{self, Finding, Note, Reference, Req, Rules};
use eframe::egui::{self, Vec2};

impl CreaBimApp {
    /// `chimney:check` from the Architecture tab: open the window.
    pub(super) fn chimney_check_action(&mut self, head: &str, arg: &str) -> bool {
        if head != "chimney" || arg != "check" {
            return false;
        }
        self.chimney_check = true;
        true
    }

    /// The window, while it is open.
    pub(super) fn chimney_check_window(&mut self, ctx: &egui::Context) {
        if !self.chimney_check {
            return;
        }
        let t = crate::i18n::tr;
        let mut open = true;
        let mut show: Option<creabim_core::ElementId> = None;
        let area = self.mat.area.unwrap_or_else(|| ctx.content_rect());
        let model = self.doc.model();
        // worked out again only when the model or the tables changed
        let found = self.memo.get("chimney_check", model, (), || {
            let tables = creabim_core::room::project_tables(model);
            chimneycheck::check(model, &Rules::read(&tables))
        });
        let name = |id| {
            model
                .get(id)
                .map_or_else(String::new, |e| match creabim_core::marks::manual(e) {
                    Some(m) if !m.is_empty() => format!("{m} {}", e.name),
                    _ => e.name.clone(),
                })
        };
        super::shell::window(t("Check chimney heights"))
            .id(egui::Id::new("chimney.check"))
            .open(&mut open)
            .default_pos(area.center() - Vec2::new(420.0, 220.0))
            .default_size(crate::app::shell::at_least(Vec2::new(860.0, 420.0)))
            .constrain_to(area)
            .show(ctx, |ui| {
                if found.is_empty() {
                    ui.weak(t(
                        "No chimney in the model: place one with the Chimney tool.",
                    ));
                    return;
                }
                let cols = [
                    Col::text("Chimney"),
                    Col::text("Fuel, heat input"),
                    Col::text("Measured from"),
                    Col::num("Required", "m"),
                    Col::num("Outlet above", "m"),
                    Col::text("Result"),
                    Col::text("Source"),
                ];
                let rows: Vec<(usize, Option<usize>)> = found
                    .iter()
                    .enumerate()
                    .flat_map(|(i, f)| {
                        if f.reqs.is_empty() {
                            vec![(i, None)]
                        } else {
                            (0..f.reqs.len()).map(|k| (i, Some(k))).collect()
                        }
                    })
                    .collect();
                egui::ScrollArea::vertical().show(ui, |ui| {
                    sheet::show(
                        ui,
                        "chimney.check.rows",
                        &cols,
                        rows.len(),
                        |row, n| {
                            let (i, k) = rows[n];
                            let f = &found[i];
                            let first = k.is_none_or(|k| k == 0);
                            if first {
                                row.cell(|ui| {
                                    if ui.link(name(f.id)).clicked() {
                                        show = Some(f.id);
                                    }
                                });
                                row.text(input_text(f));
                            } else {
                                row.weak("");
                                row.weak("");
                            }
                            let Some(r) = k.map(|k| &f.reqs[k]) else {
                                row.weak(notes_text(f));
                                row.weak("–");
                                row.weak("–");
                                row.weak("");
                                row.weak("");
                                return;
                            };
                            row.text(reference_text(model, r));
                            row.text(m2(r.need));
                            row.text(m2(r.have));
                            if r.ok() {
                                row.text(t("complies"));
                            } else {
                                row.cell(|ui| {
                                    ui.colored_label(
                                        ui.visuals().error_fg_color,
                                        format!("{} {} m", t("too low by"), m2(r.need - r.have)),
                                    );
                                });
                            }
                            row.weak(r.rule.clause());
                        },
                        None,
                    );
                    for f in found.iter() {
                        let n = notes_text(f);
                        if !n.is_empty() && !f.reqs.is_empty() {
                            ui.weak(format!("{}: {n}", name(f.id)));
                        }
                    }
                    ui.add_space(4.0);
                    ui.weak(format!(
                        "{}: {}; {}",
                        t("Sources"),
                        chimneycheck::DECREE,
                        chimneycheck::SCHIEDEL
                    ));
                    ui.weak(t(EXPLAIN));
                });
            });
        if let Some(id) = show {
            self.selection.only(id);
            self.frame_selection();
        }
        if !open {
            self.memo.forget("chimney_check");
        }
        self.chimney_check = open;
    }
}

/// What the window says of how it measures.
pub const EXPLAIN: &str = "The outlet is the chimney's top as drawn. Above the roof: over a roof sloping more than 20° from where the roof meets the chimney highest (heat input under 0,3 MW) or from the ridge (0,3 MW and more); over a flat roof or one of 20° or less from the roof or its parapet, and from a part of the building standing on the roof nearer than 1,5 × its height. Above the terrain: from the terrain drawn under the chimney. The values are in table chimney_outlet (Manage › Norm tables): a row loaded replaces the one built in. Not judged: the 2,3 m distance to the roof, windows and neighbouring buildings (STN EN 15287-1 annex D, not read yet), the draught (STN EN 13384-1).";

pub fn m2(v: f64) -> String {
    crate::i18n::num(v, 2)
}

/// "Solid fuel, 20 kW", "Gaseous fuel, heat input not given".
pub fn input_text(f: &Finding) -> String {
    let t = crate::i18n::tr;
    if f.input_kw == 0 {
        format!("{}, {}", t(f.fuel.label()), t("heat input not given"))
    } else {
        format!("{}, {} kW", t(f.fuel.label()), f.input_kw)
    }
}

/// What a requirement is measured from, in words.
pub fn reference_text(model: &creabim_core::Model, r: &Req) -> String {
    let t = crate::i18n::tr;
    let named = |id| {
        model
            .get(id)
            .map_or_else(String::new, |e| format!(" ({})", e.name))
    };
    match r.reference {
        Reference::Terrain => format!("{} {}", t("terrain"), crate::i18n::num(r.at, 3)),
        Reference::Penetration => format!(
            "{} {}",
            t("where it leaves the roof"),
            crate::i18n::num(r.at, 3)
        ),
        Reference::Ridge => format!("{} {}", t("ridge"), crate::i18n::num(r.at, 3)),
        Reference::FlatRoof => format!("{} {}", t("flat roof"), crate::i18n::num(r.at, 3)),
        Reference::Parapet(id) => format!(
            "{}{} {}",
            t("parapet"),
            named(id),
            crate::i18n::num(r.at, 3)
        ),
        Reference::Near { id, distance, a } => format!(
            "{}{} {}: {} {} m < 1,5 × {} m",
            t("structure on the roof"),
            named(id),
            crate::i18n::num(r.at, 3),
            t("distance"),
            m2(distance),
            m2(a)
        ),
    }
}

/// The notes, in words.
pub fn notes_text(f: &Finding) -> String {
    let t = crate::i18n::tr;
    f.notes
        .iter()
        .map(|n| {
            t(match n {
                Note::NoTerrain => "no terrain drawn under it: the height above the terrain is not judged",
                Note::NoRoof => "it passes through no roof or slab: the height above the roof is not judged",
                Note::InputNotGiven => "heat input not given: judged as under 0,3 MW",
                Note::ExpertMayAllow => "from 1,2 MW an expert opinion may allow less than 3 m, at least 1 m (bod 5.2.2 c))",
            })
            .to_string()
        })
        .collect::<Vec<_>>()
        .join("; ")
}
