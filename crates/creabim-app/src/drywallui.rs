//! Architecture › Drywall systems (George 2026-12-09): the walls of the
//! Rigips SK Selektor (partitions, lining and shaft walls) to pick by
//! what a wall must do (fire, sound, height, thickness, boards, damp
//! rooms, X-ray shielding), then put into the project as an assembly and
//! a wall type of its own, or onto the selected walls. Every value is the
//! maker's ([`creabim_core::drywall`]); the parts per m² go to the
//! take-off.

use super::CreaBimApp;
use creabim_core::drywall::{self, Filter, System};
use eframe::egui::{self, Color32, RichText, Vec2};
use egui_extras::{Column, TableBuilder};

/// The window's state, while it is open.
#[derive(Default)]
pub struct DrywallUi {
    filter: Filter,
    /// The fields as typed (a comma or a point).
    rw: String,
    thickness: String,
    height: String,
    xray: bool,
    pb: String,
    kv: String,
    /// The system picked in the list.
    picked: Option<String>,
    /// The systems the filter lets through, by index (worked out when the
    /// filter changes, not every frame).
    shown: Option<(Filter, Vec<usize>)>,
}

/// A number typed with a comma or a point.
fn number(s: &str) -> Option<f64> {
    s.trim()
        .replace(',', ".")
        .parse()
        .ok()
        .filter(|v: &f64| v.is_finite())
}

/// The kinds the catalogue has, in the Selektor's order.
const KINDS: [&str; 7] = [
    "partition",
    "prewall",
    "shaftwall",
    "divwall",
    "innernonbearing",
    "innerbearing",
    "outerbearing",
];

/// Why a cartridge's amount has no unit.
const UNCLEAR: &str = "The Selektor gives this cartridge's amount now in ml, now in cartridges, now as metres of joint: check it in the maker's data sheet";

/// The fire resistances to ask for, minutes.
const FIRE: [u32; 7] = [15, 30, 45, 60, 90, 120, 180];

/// A small number field with its unit.
fn field(ui: &mut egui::Ui, label: &str, unit: &str, text: &mut String, hint: &str) {
    ui.label(crate::i18n::t(label));
    ui.add(
        egui::TextEdit::singleline(text)
            .desired_width(46.0)
            .hint_text(hint),
    );
    if !unit.is_empty() {
        ui.label(unit);
    }
}

impl CreaBimApp {
    /// `drywall:systems` from the Architecture tab: open the window.
    pub(super) fn drywall_action(&mut self, head: &str, arg: &str) -> bool {
        if head != "drywall" || arg != "systems" {
            return false;
        }
        if self.drywall.is_none() {
            let mut d = DrywallUi::default();
            // dev shots: the window asked for a lead equivalent
            if let Ok(v) = std::env::var("CREABIM_SHOT_DRYWALL_XRAY") {
                let mut it = v.split('@');
                d.xray = true;
                d.pb = it.next().unwrap_or_default().to_string();
                d.kv = it.next().unwrap_or_default().to_string();
            }
            if let Ok(v) = std::env::var("CREABIM_SHOT_DRYWALL_PICK") {
                d.picked = Some(v);
            }
            self.drywall = Some(d);
        }
        true
    }

    /// The window, while it is open.
    pub(super) fn drywall_window(&mut self, ctx: &egui::Context) {
        let Some(mut d) = self.drywall.take() else {
            return;
        };
        let t = crate::i18n::t;
        let mut open = true;
        let mut add = false;
        let mut assign = false;
        let targets = self
            .assembly_targets()
            .into_iter()
            .filter(|id| {
                self.doc
                    .model()
                    .get(*id)
                    .is_some_and(|e| matches!(e.kind, creabim_core::ElementKind::Wall(_)))
            })
            .count();
        let all = drywall::systems();
        // the filter as typed
        d.filter.rw = number(&d.rw);
        d.filter.thickness = number(&d.thickness);
        d.filter.height = number(&d.height).map(|m| m * 1000.0);
        d.filter.xray = if d.xray {
            number(&d.pb).zip(number(&d.kv))
        } else {
            None
        };
        if d.shown.as_ref().is_none_or(|(f, _)| *f != d.filter) {
            let rows = all
                .iter()
                .enumerate()
                .filter(|(_, s)| d.filter.matches(s))
                .map(|(i, _)| i)
                .collect();
            d.shown = Some((d.filter.clone(), rows));
        }
        let area = self.mat.area.unwrap_or_else(|| ctx.content_rect());
        super::shell::window(crate::i18n::tr("Drywall systems (Rigips)"))
            .id(egui::Id::new("drywall.systems"))
            .open(&mut open)
            .default_pos(area.center() - Vec2::new(460.0, 330.0))
            .default_size(crate::app::shell::at_least(Vec2::new(920.0, 660.0)))
            .constrain_to(area)
            .show(ctx, |ui| {
                ui.label(
                    RichText::new(t(
                        "The walls of the Rigips SK Selektor: pick one by what the wall must do, then add it to the project as an assembly and a wall type, or give it to the selected walls. Every value is the maker's; the source is in the assembly's description. The parts a m² takes (profiles, screws, tape, filler) go to the take-off.",
                    ))
                    .weak(),
                );
                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    ui.label(t("Search"));
                    ui.add(
                        egui::TextEdit::singleline(&mut d.filter.text)
                            .desired_width(120.0)
                            .hint_text("3.40, XR, RFI…"),
                    );
                    crate::app::helpui::combo(ui, "Kind")
                        .selected_text(if d.filter.kind.is_empty() {
                            t("Any").to_string()
                        } else {
                            t(drywall::kind_label(&d.filter.kind)).to_string()
                        })
                        .width(150.0)
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut d.filter.kind, String::new(), t("Any"));
                            for k in KINDS {
                                ui.selectable_value(
                                    &mut d.filter.kind,
                                    k.to_string(),
                                    t(drywall::kind_label(k)),
                                );
                            }
                        });
                    crate::app::helpui::combo(ui, "Fire resistance")
                        .selected_text(if d.filter.fire == 0 {
                            t("Any").to_string()
                        } else {
                            format!("EI ≥ {}", d.filter.fire)
                        })
                        .width(90.0)
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut d.filter.fire, 0, t("Any"));
                            for m in FIRE {
                                ui.selectable_value(&mut d.filter.fire, m, format!("EI ≥ {m}"));
                            }
                        });
                    crate::app::helpui::combo(ui, "Facing board")
                        .selected_text(
                            drywall::material(&d.filter.board)
                                .map_or(t("Any").to_string(), |m| m.short.to_string()),
                        )
                        .width(110.0)
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut d.filter.board, String::new(), t("Any"));
                            for m in drywall::MATERIALS
                                .iter()
                                .filter(|m| !m.wool && m.id.starts_with("rigips-"))
                            {
                                ui.selectable_value(&mut d.filter.board, m.id.to_string(), m.name);
                            }
                        });
                });
                ui.horizontal_wrapped(|ui| {
                    field(ui, "Rw at least", "dB", &mut d.rw, "");
                    field(ui, "Thickness at most", "mm", &mut d.thickness, "");
                    field(ui, "Height at least", "m", &mut d.height, "");
                    ui.checkbox(&mut d.filter.damp, t("Damp rooms"))
                        .on_hover_text(t("Impregnated boards (H2) for bathrooms and kitchens"));
                });
                ui.horizontal_wrapped(|ui| {
                    ui.checkbox(&mut d.xray, t("X-ray shielding"))
                        .on_hover_text(drywall::XRAY_SOURCE);
                    if d.xray {
                        field(ui, "Lead equivalent", "mm Pb", &mut d.pb, "2,9");
                        field(ui, "at", "kV", &mut d.kv, "90");
                    }
                });
                if let Some((pb, kv)) = d.filter.xray {
                    let row = drywall::XRAY_PB.iter().find(|p| **p + 1e-9 >= pb);
                    let text = match (drywall::xray_needed(pb, kv), row) {
                        (Some(n), Some(row)) => RichText::new(
                            t("{n} X-Ray Protection 12,5 boards in all, on both faces together (the maker's table: {row} mm Pb at {kv} kV, by IEC 61331-1).")
                                .replace("{n}", &n.to_string())
                                .replace("{row}", &drywall::num(*row))
                                .replace("{kv}", &drywall::num(kv)),
                        )
                        .strong(),
                        _ => RichText::new(t(
                            "The maker's table gives no number of X-Ray boards for this: it takes lead-lined boards (Knauf) or a radiation-protection designer's build-up.",
                        ))
                        .color(Color32::from_rgb(200, 120, 0)),
                    };
                    ui.label(text).on_hover_text(drywall::XRAY_SOURCE);
                }
                let rows = d.shown.as_ref().map(|s| s.1.clone()).unwrap_or_default();
                ui.label(
                    RichText::new(
                        t("{n} of {all} systems")
                            .replace("{n}", &rows.len().to_string())
                            .replace("{all}", &all.len().to_string()),
                    )
                    .weak(),
                );
                ui.separator();
                let list_h = (ui.available_height() * 0.36).max(140.0);
                let row_h = 20.0;
                ui.push_id("drywall.table", |ui| {
                    TableBuilder::new(ui)
                        .striped(true)
                        .resizable(true)
                        .sense(egui::Sense::click())
                        .max_scroll_height(list_h)
                        .min_scrolled_height(list_h)
                        .auto_shrink([false, true])
                        .column(Column::exact(120.0))
                        .column(Column::exact(110.0))
                        .column(Column::remainder().at_least(220.0).clip(true))
                        .column(Column::exact(54.0))
                        .column(Column::exact(56.0))
                        .column(Column::exact(44.0))
                        .column(Column::exact(70.0))
                        .column(Column::exact(50.0))
                        .header(row_h, |mut h| {
                            for c in [
                                "Code",
                                "Kind",
                                "Build-up",
                                "mm",
                                "Fire",
                                "Rw dB",
                                "Height A m",
                                "kg/m²",
                            ] {
                                h.col(|ui| {
                                    ui.strong(t(c));
                                });
                            }
                        })
                        .body(|body| {
                            body.rows(row_h, rows.len(), |mut row| {
                                let s = &all[rows[row.index()]];
                                let picked = d.picked.as_deref() == Some(s.id.as_str());
                                row.set_selected(picked);
                                row.col(|ui| {
                                    let mut text = RichText::new(s.label());
                                    if s.warn.is_some() {
                                        text = text.color(Color32::from_rgb(200, 120, 0));
                                    }
                                    ui.label(text);
                                });
                                row.col(|ui| {
                                    ui.label(t(s.kind_label()));
                                });
                                row.col(|ui| {
                                    ui.label(s.boards_summary());
                                });
                                row.col(|ui| {
                                    let mm = s.mm.unwrap_or_else(|| s.layers_mm());
                                    let r = ui.label(drywall::num(mm));
                                    if s.thickness_slip().is_some() {
                                        r.on_hover_text(
                                            t("The maker's thickness differs from its layers' sum ({sum} mm)")
                                                .replace("{sum}", &drywall::num(s.layers_mm())),
                                        );
                                    }
                                });
                                row.col(|ui| {
                                    ui.label(&s.fire);
                                });
                                row.col(|ui| {
                                    ui.label(s.rw.map(drywall::num).unwrap_or_default());
                                });
                                row.col(|ui| {
                                    ui.label(
                                        s.h_a
                                            .or(s.h_max)
                                            .map(|h| drywall::num(h / 1000.0))
                                            .unwrap_or_default(),
                                    );
                                });
                                row.col(|ui| {
                                    ui.label(s.kg.map(drywall::num).unwrap_or_default());
                                });
                                if row.response().clicked() {
                                    d.picked = Some(s.id.clone());
                                }
                            });
                        });
                });
                ui.separator();
                let Some(s) = d.picked.as_deref().and_then(drywall::system) else {
                    ui.label(RichText::new(t("Pick a system in the list.")).weak());
                    return;
                };
                egui::ScrollArea::vertical()
                    .id_salt("drywall.detail")
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        detail(ui, s);
                        ui.add_space(6.0);
                        ui.horizontal_wrapped(|ui| {
                            add = ui
                                .button(t("Add to the project"))
                                .on_hover_text(t(
                                    "Its boards and wools as materials, the build-up as a wall assembly and a wall type of the same name; once, however often asked",
                                ))
                                .clicked();
                            assign = ui
                                .add_enabled(
                                    targets > 0,
                                    egui::Button::new(
                                        t("Give it to the selected walls ({n})")
                                            .replace("{n}", &targets.to_string()),
                                    ),
                                )
                                .on_disabled_hover_text(t("Select walls first"))
                                .clicked();
                        });
                    });
            });
        let picked = d
            .picked
            .as_deref()
            .and_then(drywall::system)
            .filter(|_| add || assign);
        if open {
            self.drywall = Some(d);
        }
        if let Some(s) = picked {
            let (tx, id) = drywall::add_to_project(self.doc.model(), s);
            let name = drywall::assembly_name(s);
            if !tx.ops.is_empty() {
                let r = self.doc.commit(tx);
                self.report(r, format!("Added {name}."));
            } else if !assign {
                self.status = format!("{name} is in the project already.");
            }
            if assign {
                self.run_asm(super::assemblies::AsmAsk::Assign(Some(id)));
            }
        }
    }
}

/// What the maker says of a system: its build-up, values, parts per m²,
/// the X-ray lead equivalents and its data sheet.
fn detail(ui: &mut egui::Ui, s: &System) {
    let t = crate::i18n::t;
    ui.label(
        RichText::new(format!("Rigips {} – {}", s.label(), t(s.kind_label())))
            .strong()
            .size(14.0),
    );
    if !s.about.is_empty() {
        ui.label(&s.about);
    }
    if let Some(w) = &s.warn {
        ui.colored_label(Color32::from_rgb(200, 120, 0), w);
    }
    ui.add_space(4.0);
    ui.columns(2, |cols| {
        let ui = &mut cols[0];
        ui.label(RichText::new(t("Build-up")).strong());
        egui::Grid::new("drywall.layers")
            .num_columns(2)
            .spacing([10.0, 2.0])
            .show(ui, |ui| {
                for (i, l) in s.layers.iter().enumerate() {
                    ui.label(format!("{} mm", drywall::num(l.0)));
                    let name = drywall::material(&l.1)
                        .map(|m| m.name.to_string())
                        .or_else(|| s.layer_text.get(i).cloned())
                        .unwrap_or_default();
                    ui.label(if name.is_empty() {
                        t("Cavity (studs)").to_string()
                    } else {
                        name
                    });
                    ui.end_row();
                }
                ui.label(RichText::new(format!("{} mm", drywall::num(s.layers_mm()))).strong());
                ui.label(match s.thickness_slip() {
                    Some(mm) => t("the maker states {mm} mm").replace("{mm}", &drywall::num(mm)),
                    None => String::new(),
                });
                ui.end_row();
            });
        ui.add_space(4.0);
        egui::Grid::new("drywall.values")
            .num_columns(2)
            .spacing([10.0, 2.0])
            .show(ui, |ui| {
                let mut row = |k: &str, v: Option<String>| {
                    if let Some(v) = v {
                        ui.label(t(k));
                        ui.label(v);
                        ui.end_row();
                    }
                };
                row(
                    "Fire resistance",
                    Some(s.fire.clone()).filter(|f| !f.is_empty()),
                );
                row(
                    "Sound insulation Rw",
                    s.rw.map(|v| format!("{} dB", drywall::num(v))),
                );
                row(
                    "Adds to the wall's Rw",
                    s.rw_plus.map(|v| format!("+{} dB", drywall::num(v))),
                );
                row(
                    "Greatest height, area A",
                    s.h_a.map(|v| format!("{} m", drywall::num(v / 1000.0))),
                );
                row(
                    "Greatest height, areas B, C1–C4, D",
                    s.h_bcd.map(|v| format!("{} m", drywall::num(v / 1000.0))),
                );
                row(
                    "Greatest height",
                    s.h_max.map(|v| format!("{} m", drywall::num(v / 1000.0))),
                );
                row(
                    "Weight per m²",
                    s.kg.map(|v| format!("{} kg/m²", drywall::num(v))),
                );
                row(
                    "Room humidity",
                    s.humidity.as_deref().map(|h| {
                        t(match h {
                            "dry" => "dry",
                            "damp" => "damp",
                            "wet" => "wet",
                            _ => "very wet",
                        })
                        .to_string()
                    }),
                );
                row(
                    "Burglar resistance",
                    s.safety.as_ref().map(|v| v.to_uppercase()),
                );
            });
        if let Some(sheet) = &s.sheet {
            ui.hyperlink_to(t("The maker's data sheet"), sheet);
        }
        let ui = &mut cols[1];
        ui.label(
            RichText::new(t("Parts a m² of wall takes (maker's calculator, no waste)")).strong(),
        );
        egui::Grid::new("drywall.parts")
            .num_columns(2)
            .spacing([10.0, 2.0])
            .show(ui, |ui| {
                for p in &s.parts {
                    let r = ui.label(format!("{} {}", drywall::num(p.1), p.3));
                    if p.3 == "?" {
                        r.on_hover_text(t(UNCLEAR));
                    }
                    ui.label(&p.2);
                    ui.end_row();
                }
            });
        let boards = s.xray_boards();
        if boards > 0 {
            ui.add_space(4.0);
            ui.label(
                RichText::new(
                    t("Lead equivalent of its {n} X-Ray boards (the maker's table)")
                        .replace("{n}", &boards.to_string()),
                )
                .strong(),
            )
            .on_hover_text(drywall::XRAY_SOURCE);
            egui::Grid::new("drywall.xray")
                .num_columns(drywall::XRAY_KV.len() + 1)
                .spacing([8.0, 2.0])
                .show(ui, |ui| {
                    ui.label("kV");
                    for kv in drywall::XRAY_KV {
                        ui.label(kv.to_string());
                    }
                    ui.end_row();
                    ui.label("mm Pb");
                    for kv in drywall::XRAY_KV {
                        ui.label(
                            drywall::xray_reach(boards, kv as f64)
                                .map_or("–".to_string(), drywall::num),
                        );
                    }
                    ui.end_row();
                });
        }
    });
}
