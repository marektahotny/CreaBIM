//! Duct sizing ([`creabim_services::ductsizing`]): a window that lists
//! the ventilation ducts drawn with the air each carries, the velocity
//! in it as drawn and the diameter proposed for the velocity allowed,
//! and sets the proposed diameters on the round ducts in one step.

use super::CreaBimApp;
use crate::sheet::{self, Col};
use creabim_core::{ElementId, ElementKind, Transaction};
use creabim_services::ductsizing::{self};
use eframe::egui::{self, Vec2};

/// The air systems it sizes.
const SYSTEMS: [(&str, &str); 2] = [("VZP", "Supply air"), ("VZO", "Exhaust air")];

/// The user's table of duct velocities, when loaded.
pub(super) fn velocity_tables(
    model: &creabim_core::Model,
) -> Vec<creabim_core::fireparams::ParamTable> {
    let own = model
        .project_info()
        .map(|(_, p)| p.fire_params.as_slice())
        .unwrap_or(&[]);
    creabim_core::fireparams::find(own, ductsizing::DUCT_VELOCITIES)
        .cloned()
        .into_iter()
        .collect()
}

impl CreaBimApp {
    /// `calc:ducts` from the Ventilation tab: open the window.
    pub(super) fn ducts_action(&mut self, head: &str, arg: &str) -> bool {
        if head != "calc" || arg != "ducts" {
            return false;
        }
        if self.ducts.is_none() {
            // reopened: as it was last written (George 2026-11-27)
            let tables = velocity_tables(self.doc.model());
            self.ducts = Some(self.saved_settings("ducts").unwrap_or_else(|| {
                ductsizing::Limits::of(ductsizing::Building::Residential, &tables)
            }));
        }
        true
    }

    /// The window, while it is open.
    pub(super) fn ducts_window(&mut self, ctx: &egui::Context) {
        let Some(mut limits) = self.ducts else {
            return;
        };
        let t = crate::i18n::tr;
        let num = crate::i18n::num;
        let o = self.heat_opts();
        // sized and their losses worked out again only when the model or
        // the settings changed, not on every frame
        let model = self.doc.model();
        let worked = self.memo.get("duct_sizing", model, (o, limits), || {
            SYSTEMS
                .iter()
                .map(|(code, _)| {
                    let rows = ductsizing::size(model, code, &o, limits);
                    let routes = rows
                        .as_ref()
                        .map(|r| ductsizing::routes(model, code, &o, limits, r))
                        .unwrap_or_default();
                    (rows, routes)
                })
                .collect::<Vec<_>>()
        });
        // the insulation against condensation, and the heat lost
        let insul = self
            .memo
            .get("duct_insulation", model, (o, limits.insul), || {
                let tables = creabim_services::thermcheck::tables_of(model);
                let psat = creabim_services::thermcheck::Psat::of(&tables);
                let phi = creabim_services::thermcheck::phi_i_condensation(&tables);
                // the air the unit blows in and takes out: a living room's θint
                let ti = creabim_core::roomtype::RoomType::of("Obývacia izba", "")
                    .needs()
                    .temp;
                match (psat, phi) {
                    (Some(psat), Some(phi)) => Some((
                        creabim_services::ductinsul::check(
                            model,
                            &psat,
                            o.te,
                            ti,
                            phi,
                            limits.insul,
                        ),
                        ti,
                        creabim_services::ductinsul::cooling(
                            model,
                            &o,
                            &psat,
                            o.te,
                            ti,
                            phi,
                            limits.insul,
                        ),
                    )),
                    _ => None,
                }
            });
        // the Spiro bill, all the air systems' one after the other
        let bill = self.memo.get("duct_bill", model, (), || {
            ["VZP", "VZO", "VZC", "VZE"]
                .into_iter()
                .flat_map(|code| {
                    creabim_services::extractfans::spiro_bill(model, code)
                        .into_iter()
                        .map(move |mut l| {
                            l.name = format!("{code} · {}", l.name);
                            l
                        })
                })
                .collect::<Vec<_>>()
        });
        let own: std::collections::BTreeMap<String, f64> = model
            .project_info()
            .map(|(_, p)| p.prices.clone())
            .unwrap_or_default();
        let mut prices = self
            .ducts_prices
            .clone()
            .unwrap_or_else(|| own.iter().map(|(k, v)| (k.clone(), num(*v, 2))).collect());
        let mut save_prices = false;
        // the supply air's way to the terminals: needs no norm tables
        let supply = self
            .memo
            .get("duct_supply_air", model, (o, limits.insul), || {
                let ti = creabim_core::roomtype::RoomType::of("Obývacia izba", "")
                    .needs()
                    .temp;
                creabim_services::ductinsul::supply(model, &o, o.te, ti, limits.insul)
            });
        let mut insulate: Option<Vec<(ElementId, f64)>> = None;
        // the results are gathered while the window is drawn: the button
        // goes by what the last frame found
        let written = self.ducts_written;
        let start = limits;
        let mut write_now = false;
        let mut found = creabim_core::results::ResultSet::new(
            "ducts",
            "Dimenzovanie VZT potrubia",
            "STN EN 1505",
        );
        let mut open = true;
        let mut apply: Option<Vec<(ElementId, f64, Option<f64>)>> = None;
        let mut select = None;
        let area = self.mat.area.unwrap_or_else(|| ctx.content_rect());
        super::shell::window(t("Duct sizing"))
            .id(egui::Id::new("ducts.sizing"))
            .open(&mut open)
            .default_pos(area.center() - Vec2::new(330.0, 250.0))
            .default_size(crate::app::shell::at_least(Vec2::new(660.0, 500.0)))
            .constrain_to(area)
            .show(ctx, |ui| {
                if super::calcresultsui::write_button(ui, written) {
                    write_now = true;
                }
                ui.horizontal_wrapped(|ui| {
                    ui.label(t("Building"));
                    egui::ComboBox::from_id_salt("ducts.building")
                        .selected_text(t(limits.building.name()))
                        .show_ui(ui, |ui| {
                            for b in ductsizing::Building::ALL {
                                if ui
                                    .selectable_label(limits.building == b, t(b.name()))
                                    .clicked()
                                {
                                    // the velocities by the building; the
                                    // rest as the designer set it
                                    let keep = limits;
                                    limits = ductsizing::Limits::of(
                                        b,
                                        &velocity_tables(self.doc.model()),
                                    );
                                    limits.bends = keep.bends;
                                    limits.r_d = keep.r_d;
                                    limits.reducer_mm = keep.reducer_mm;
                                    limits.insul = keep.insul;
                                }
                            }
                        });
                    ui.weak(t("velocities of Chyský, Hemzal: Technický průvodce Větrání a klimatizace (after ASHRAE)"));
                });
                if !limits.own_table {
                    ui.colored_label(
                        ui.visuals().warn_fg_color,
                        t("Table duct_velocities not loaded (Manage › Norm tables): the book's values as hazmuka.com prints them"),
                    );
                }
                let drag = |ui: &mut egui::Ui, v: &mut f64| {
                    ui.add(
                        egui::DragValue::new(v)
                            .range(0.5..=15.0)
                            .speed(0.1)
                            .custom_formatter(|x, _| format!("{x:.1}").replace('.', ","))
                            .custom_parser(|s| s.trim().replace(',', ".").parse().ok())
                            .suffix(" m/s"),
                    );
                };
                for (label, main, branch) in [
                    ("Supply air", &mut limits.supply_main, &mut limits.supply_branch),
                    ("Exhaust air", &mut limits.exhaust_main, &mut limits.exhaust_branch),
                ] {
                    ui.horizontal(|ui| {
                        ui.label(format!("{}:", t(label)));
                        ui.label(t("main run"));
                        drag(ui, main);
                        ui.label(t("branches to terminals"));
                        drag(ui, branch);
                    });
                }
                ui.horizontal_wrapped(|ui| {
                    ui.label(t("Duct bends"));
                    egui::ComboBox::from_id_salt("ducts.bends")
                        .selected_text(t(limits.bends.name()))
                        .show_ui(ui, |ui| {
                            for b in creabim_services::ductlosses::BendKind::ALL {
                                ui.selectable_value(&mut limits.bends, b, t(b.name()));
                            }
                        });
                    if limits.bends != creabim_services::ductlosses::BendKind::Elbow {
                        ui.label("R / D");
                        ui.add(
                            egui::DragValue::new(&mut limits.r_d)
                                .range(0.5..=3.0)
                                .speed(0.05)
                                .custom_formatter(|x, _| format!("{x:.2}").replace('.', ","))
                                .custom_parser(|s| s.trim().replace(',', ".").parse().ok()),
                        );
                    }
                    ui.weak(t("ζ of bends, tees, reducers and dampers per the duct maker's calculation aid"));
                });
                ui.horizontal_wrapped(|ui| {
                    ui.label(t("Changes of diameter, length"));
                    ui.add(
                        egui::DragValue::new(&mut limits.reducer_mm)
                            .range(0.0..=1000.0)
                            .speed(5.0)
                            .suffix(" mm"),
                    );
                    ui.weak(t("0 = sudden change (loses the most), until the maker's reducer length is known"));
                });
                ui.separator();
                egui::ScrollArea::vertical().show(ui, |ui| {
                    for (si, (code, name)) in SYSTEMS.iter().enumerate() {
                        let (rows, routes) = &worked[si];
                        crate::sheet::section(ui, ("ducts.part", code), format!("{} ({code})", t(name)), |ui| {
                            let Some(rows) = rows.as_ref() else {
                                ui.weak(t("no ducts drawn"));
                                ui.add_space(6.0);
                                return;
                            };
                            creabim_services::calcresults::ducts(&mut found, code, rows);
                            // (duct, width or Ø, a rectangular one's height)
                            let change: Vec<(ElementId, f64, Option<f64>)> = rows
                                .iter()
                                .filter_map(|r| {
                                    if let (Some((w, h)), Some((dw, dh))) = (r.proposed_rect, r.rect) {
                                        let other = (w - dw).abs() > 0.5 || (h - dh).abs() > 0.5;
                                        return other.then_some((r.id, w, Some(h)));
                                    }
                                    let d = r.proposed_mm?;
                                    ((d - r.drawn_mm).abs() > 0.5 && r.flow_m3h > 0.0)
                                        .then_some((r.id, d, None))
                                })
                                .collect();
                            let cols = [
                                Col::text("Duct"),
                                Col::num("V", "m³/h"),
                                Col::num("L", "m"),
                                Col::text("Drawn"),
                                Col::num("v / limit", "m/s"),
                                Col::text("Proposed"),
                                Col::num("R", "Pa/m"),
                            ];
                            let total = |row: &mut sheet::Row| {
                                row.text(t("Total"));
                                row.empty();
                                row.text(num(rows.iter().map(|r| r.length).sum::<f64>(), 1));
                            };
                            sheet::show(ui, ("ducts.grid", code), &cols, rows.len(), |row, i| {
                                let r = &rows[i];
                                row.cell(|ui| {
                                    if ui
                                        .link(format!(
                                            "{} {}",
                                            i + 1,
                                            t(if r.branch { "branch" } else { "main run" })
                                        ))
                                        .clicked()
                                    {
                                        select = Some(r.id);
                                    }
                                });
                                row.text(num(r.flow_m3h, 0));
                                row.text(num(r.length, 1));
                                row.text(match r.rect {
                                    Some((w, h)) => format!("{w:.0}×{h:.0}"),
                                    None if r.gp => format!("GP Ø{:.0}", r.drawn_mm),
                                    None => format!("Ø{:.0}", r.drawn_mm),
                                });
                                let v = format!("{} / {}", num(r.v_drawn, 1), num(r.limit, 1));
                                if r.ok() {
                                    row.text(v);
                                } else {
                                    let over = r.over_max();
                                    let tip = format!(
                                        "{} {} m/s",
                                        t(if over {
                                            "Over the most the table allows:"
                                        } else {
                                            "Over the recommended velocity; the most the table allows:"
                                        }),
                                        num(r.max, 1)
                                    );
                                    row.cell(|ui| {
                                        let color = if over {
                                            ui.visuals().error_fg_color
                                        } else {
                                            ui.visuals().warn_fg_color
                                        };
                                        ui.colored_label(color, v).on_hover_text(tip);
                                    });
                                }
                                row.text(match (r.proposed_mm, r.proposed_rect) {
                                    (_, Some((w, h))) => format!("{w:.0}×{h:.0} · {} m/s", num(r.v, 1)),
                                    (Some(d), _) => format!("Ø{d:.0} · {} m/s", num(r.v, 1)),
                                    (None, None) if r.gp => t("radial hose system, as drawn"),
                                    (None, None) => "—".to_string(),
                                });
                                row.text(num(r.r_pa_m, 2));
                            }, Some(&total));
                            if let Some(worst) = routes
                                .iter()
                                .enumerate()
                                .max_by(|a, b| a.1.total().total_cmp(&b.1.total()))
                                .map(|(i, _)| i)
                                .filter(|_| rows.iter().any(|r| r.flow_m3h > 0.0))
                            {
                                ui.add_space(4.0);
                                ui.label(egui::RichText::new(t("Pressure lost on the way to each terminal")).strong());
                                let cols = [
                                    Col::text("Terminal"),
                                    Col::num("L", "m"),
                                    Col::num("Friction", "Pa"),
                                    Col::text("Duct bends"),
                                    Col::text("Tees"),
                                    Col::text("Changes of diameter"),
                                    Col::num("Dampers", "Pa"),
                                    Col::num("Terminal fully open", "Pa"),
                                    Col::num("Total", "Pa"),
                                    Col::num("To throttle", "Pa"),
                                    Col::text("Valve setting"),
                                    Col::text("Iris damper"),
                                ];
                                let throttle = ductsizing::throttle(routes);
                                sheet::show(ui, ("ducts.routes", code), &cols, routes.len(), |row, i| {
                                    let r = &routes[i];
                                    row.cell(|ui| {
                                        let name = if r.name.is_empty() { t("terminal") } else { r.name.clone() };
                                        let text = if i == worst {
                                            egui::RichText::new(name).strong()
                                        } else {
                                            egui::RichText::new(name)
                                        };
                                        if ui.link(text).clicked() {
                                            select = Some(r.terminal);
                                        }
                                    });
                                    row.text(num(r.length, 1));
                                    row.text(num(r.friction, 1));
                                    row.text(format!("{} · {} Pa", r.bends, num(r.bends_pa, 1)));
                                    row.text(format!("{} · {} Pa", r.tees, num(r.tees_pa, 1)));
                                    row.text(format!("{} · {} Pa", r.reducers, num(r.reducers_pa, 1)));
                                    row.text(num(r.parts_pa, 1));
                                    if r.valve.is_some() || r.box_pa > 0.0 {
                                        row.text(num(r.valve_pa + r.box_pa, 1));
                                    } else {
                                        row.cell(|ui| {
                                            ui.label("—").on_hover_text(t("No curve of this terminal: not counted"));
                                        });
                                    }
                                    if i == worst {
                                        row.cell(|ui| {
                                            ui.label(egui::RichText::new(num(r.total(), 1)).strong())
                                                .on_hover_text(t("The most: what the fan has to overcome on the ducts"));
                                        });
                                    } else {
                                        row.text(num(r.total(), 1));
                                    }
                                    if i == worst {
                                        row.cell(|ui| {
                                            ui.label(t("fully open"))
                                                .on_hover_text(t("The index terminal: the worst way, nothing to throttle"));
                                        });
                                    } else {
                                        row.text(num(throttle[i], 1));
                                    }
                                    let mm = |s: f64, supply: bool| {
                                        if supply || s.round() == 0.0 {
                                            format!("{} mm", num(s, 0))
                                        } else {
                                            format!("{}{} mm", if s > 0.0 { "+" } else { "" }, num(s, 0))
                                        }
                                    };
                                    match (r.valve, r.setting(throttle[i])) {
                                        (Some(v), Some(Ok(s))) => {
                                            row.cell(|ui| {
                                                let label = ui.label(mm(s, v.supply));
                                                if !v.in_range(r.flow) {
                                                    label.on_hover_text(t("The flow is outside the maker's chart: read on the extended curve"));
                                                }
                                            });
                                        }
                                        (Some(v), Some(Err(_))) if r.damper(throttle[i]).is_some() => {
                                            row.cell(|ui| {
                                                ui.label(mm(v.closed(), v.supply))
                                                    .on_hover_text(t("The valve closed the most; the damper in its duct takes the rest"));
                                            });
                                        }
                                        (Some(v), Some(Err(short))) => {
                                            row.cell(|ui| {
                                                ui.colored_label(
                                                    ui.visuals().warn_fg_color,
                                                    format!("{} · {} {} Pa", mm(v.closed(), v.supply), t("short by"), num(short, 1)),
                                                )
                                                .on_hover_text(t("Even closed the most, the valve takes away less at this flow and no damper's chart holds it: adjust by measuring."));
                                            });
                                        }
                                        _ => {
                                            row.cell(|ui| {
                                                ui.label("—").on_hover_text(t("No curve of this terminal: set it by its maker's chart"));
                                            });
                                        }
                                    }
                                    match r.damper(throttle[i]) {
                                        Some((d, Ok(p))) => row.text(format!("Ø{:.0} · {} %", d.dn, num(p, 0))),
                                        Some((d, Err(short))) => row.cell(|ui| {
                                            ui.colored_label(
                                                ui.visuals().warn_fg_color,
                                                format!("Ø{:.0} · 0 % · {} {} Pa", d.dn, t("short by"), num(short, 1)),
                                            )
                                            .on_hover_text(t("Valve and damper closed the most still take less at this small flow: adjust by measuring, or lay its hose longer."));
                                        }),
                                        None => row.text("—"),
                                    }
                                }, None);
                                ui.weak(t("Terminal: the plate valve fully open and its box at the design flow. To throttle: what has to be taken away more by closing so that each terminal gets its design flow, the difference of its way to the worst one. Valve setting: supply valve the gap of its plate (5 to 20 mm, 20 fully open), extract valve the turn of its cone from the middle (−15 to +10 mm, +10 fully open). Iris damper: where even the most closed valve takes too little at a small flow, a damper cut into the terminal's duct takes the rest, its setting in % (100 open). The losses and settings are those of reference products; another product is set by its own chart for the same pressure and flow. Then measure the flows."));
                                let short = routes
                                    .iter()
                                    .zip(&throttle)
                                    .filter(|(r, x)| {
                                        matches!(r.setting(**x), Some(Err(_)))
                                            && !matches!(r.damper(**x), Some((_, Ok(_))))
                                    })
                                    .count();
                                if short > 0 {
                                    ui.colored_label(
                                        ui.visuals().warn_fg_color,
                                        format!(
                                            "{}: {short}",
                                            t("Terminals that cannot be balanced fully even with a damper at their small flow (adjust by measuring)")
                                        ),
                                    );
                                }
                                let w = &routes[worst];
                                if w.tees_unknown > 0 {
                                    ui.colored_label(
                                        ui.visuals().warn_fg_color,
                                        format!(
                                            "{} {}",
                                            t("Not counted on the worst way: outlets of radial hose manifolds (no ζ from their maker)"),
                                            w.tees_unknown
                                        ),
                                    );
                                }
                                let unknown: Vec<&String> = routes.iter().flat_map(|r| &r.unknown).collect();
                                if !unknown.is_empty() {
                                    let mut names: Vec<&String> = vec![];
                                    for n in unknown {
                                        if !names.contains(&n) {
                                            names.push(n);
                                        }
                                    }
                                    ui.colored_label(
                                        ui.visuals().warn_fg_color,
                                        format!(
                                            "{} {}",
                                            t("Parts without ζ (add from their maker):"),
                                            names.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(", ")
                                        ),
                                    );
                                }
                            }
                            if rows.iter().all(|r| r.flow_m3h <= 0.0) {
                                ui.weak(t("No air on these ducts yet: put diffusers or grilles on their ends and place rooms."));
                            } else if change.is_empty() {
                                ui.weak(t(if rows.iter().any(|r| r.rect.is_some()) {
                                    "The ducts already have the proposed sizes."
                                } else {
                                    "The round ducts already have the proposed diameters."
                                }));
                            } else if ui
                                .button(format!(
                                    "{} ({})",
                                    t(if change.iter().any(|c| c.2.is_some()) {
                                        "Set the proposed sizes"
                                    } else {
                                        "Set the proposed diameters"
                                    }),
                                    change.len()
                                ))
                                .clicked()
                            {
                                apply = Some(change);
                            }
                        });
                        ui.add_space(8.0);
                    }
                    ui.weak(t("Round ducts take the smallest diameter of the series (STN EN 1506) that keeps the air under the velocity recommended (Chyský, Hemzal: main run as main risers, branches as floor branches, exhaust as exhaust air); rectangular ducts the smallest size the makers sell (a duct maker's standard sizes per EN 1505, 200×100 to 2000×2000, flat floor channels 160×40 and 200×50 for ducts drawn as flat) no higher than drawn, to keep to the space it was drawn in. Friction for galvanised sheet (Colebrook, k = 0.15 mm). Bends, tees, changes of diameter and dampers with ζ from a duct maker's calculation aid: spiral-duct bends pressed with R ≈ 1·D up to Ø250, segment beyond; tees as symmetric with a sharp edge, their ζ to the velocity of the combined flow; a straight way within 20°. Terminals are not counted."));
                    ui.add_space(8.0);
                    crate::sheet::section(ui, "ducts.insulation", t("Duct insulation and condensation"), |ui| {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(t("Insulation"));
                            egui::ComboBox::from_id_salt("ducts.insul.product")
                                .selected_text(t(limits.insul.product.name()))
                                .show_ui(ui, |ui| {
                                    for p in creabim_services::ductinsul::Product::ALL {
                                        ui.selectable_value(&mut limits.insul.product, p, t(p.name()));
                                    }
                                });
                            ui.label("αe");
                            ui.add(
                                egui::DragValue::new(&mut limits.insul.alpha_e)
                                    .range(2.0..=30.0)
                                    .speed(0.1)
                                    .custom_formatter(|x, _| format!("{x:.1}").replace('.', ","))
                                    .custom_parser(|s| s.trim().replace(',', ".").parse().ok())
                                    .suffix(" W/(m²·K)"),
                            );
                        });
                        ui.colored_label(
                            ui.visuals().warn_fg_color,
                            t("αe 10 W/(m²·K) as the web calculation aids take it: on a shiny aluminium foil the real one is lower, so the insulation may come out thinner than needed, until STN EN ISO 12241 is read."),
                        );
                        let Some((rows, ti, cooling)) = insul.as_ref() else {
                            ui.colored_label(
                                ui.visuals().warn_fg_color,
                                t("The tables of STN 73 0540 are not loaded (Manage › Norm tables): the dew point cannot be worked out."),
                            );
                            return;
                        };
                        if rows.is_empty() {
                            ui.weak(t("No outdoor or exhaust-to-outdoors ducts in rooms, and no supply or extract ducts outside the heated rooms."));
                            return;
                        }
                        ui.weak(format!(
                            "{} θe {} °C · {} {} °C",
                            t("Air in outdoor and exhaust-to-outdoors ducts:"),
                            num(o.te, 1),
                            t("supply and extract air:"),
                            num(*ti, 1)
                        ));
                        let cols = [
                            Col::text("Duct"),
                            Col::text("Space"),
                            Col::num("θ air / around", "°C"),
                            Col::num("Dew point", "°C"),
                            Col::num("Least", "mm"),
                            Col::num("Proposed", "mm"),
                            Col::num("On it", "mm"),
                            Col::num("θ surface", "°C"),
                            Col::num("Heat", "W"),
                        ];
                        sheet::show(ui, "ducts.insul", &cols, rows.len(), |row, i| {
                            let r = &rows[i];
                            row.cell(|ui| {
                                if ui.link(format!("{} {} · {} m", r.system, r.size, num(r.length, 1))).clicked() {
                                    select = Some(r.id);
                                }
                            });
                            row.text(match &r.room {
                                Some(room) => room.clone(),
                                None => t("outside the rooms (as outdoors)"),
                            });
                            row.text(format!("{} / {}", num(r.t_air, 1), num(r.t_around, 1)));
                            row.text(match r.check {
                                creabim_services::ductinsul::Check::Condensation => num(r.dew, 1),
                                _ => "—".to_string(),
                            });
                            row.text(match (r.check, r.least_mm) {
                                (creabim_services::ductinsul::Check::HeatLoss, _) => "—".to_string(),
                                (_, Some(m)) => num(m, 1),
                                (_, None) => t("over 200"),
                            });
                            row.text(r.proposed_mm.map_or("—".to_string(), |m| num(m, 0)));
                            row.text(num(r.drawn_mm, 0));
                            if r.ok() {
                                row.text(num(r.t_surface, 1));
                            } else {
                                row.cell(|ui| {
                                    ui.colored_label(ui.visuals().error_fg_color, num(r.t_surface, 1))
                                        .on_hover_text(t("The surface is colder than the dew point: water condenses on it"));
                                });
                            }
                            row.text(num(r.heat_w, 0));
                        }, None);
                        let wet = rows.iter().filter(|r| !r.ok()).count();
                        if wet > 0 {
                            ui.colored_label(
                                ui.visuals().error_fg_color,
                                format!("{} {wet}", t("Ducts on which water condenses:")),
                            );
                        }
                        if !cooling.is_empty() {
                            ui.add_space(4.0);
                            ui.label(egui::RichText::new(t("Extract air cooling on its way through unheated space")).strong());
                            let cols = [
                                Col::text("Terminal"),
                                Col::num("V", "m³/h"),
                                Col::num("L unheated", "m"),
                                Col::num("θ at the end", "°C"),
                                Col::num("Dew point", "°C"),
                                Col::num("Least", "mm"),
                                Col::num("Proposed", "mm"),
                                Col::num("On it", "mm"),
                            ];
                            sheet::show(ui, "ducts.cooling", &cols, cooling.len(), |row, i| {
                                let c = &cooling[i];
                                row.cell(|ui| {
                                    let name = if c.name.is_empty() { t("terminal") } else { c.name.clone() };
                                    if ui.link(name).clicked() {
                                        select = Some(c.terminal);
                                    }
                                });
                                row.text(num(c.flow, 0));
                                row.text(num(c.cold_length, 1));
                                if c.ok() {
                                    row.text(num(c.t_end, 1));
                                } else {
                                    row.cell(|ui| {
                                        ui.colored_label(ui.visuals().error_fg_color, num(c.t_end, 1))
                                            .on_hover_text(t("The air cools below its dew point: water condenses in the duct"));
                                    });
                                }
                                row.text(num(c.dew, 1));
                                row.text(c.least_mm.map_or(t("over 200"), |m| num(m, 1)));
                                row.text(c.proposed_mm.map_or("—".to_string(), |m| num(m, 0)));
                                row.text(num(c.drawn_mm, 0));
                            }, None);
                            ui.weak(t("The extract air leaves the room at its θint and φi and cools on every stretch outside the heated rooms (STN EN ISO 12241 kap. 5.2), each way at its own flow without the warmer air of other branches mixed in; the attic is taken at θe. Where it cools below its dew point, water condenses inside the duct."));
                        }
                        let mut change: Vec<(ElementId, f64)> = rows
                            .iter()
                            .filter_map(|r| {
                                let m = r.proposed_mm?;
                                (m > r.drawn_mm + 0.5).then_some((r.id, m))
                            })
                            .collect();
                        // the cold ducts of an extract way that sweats
                        // inside: the thickest its ways want
                        for c in cooling.iter().filter(|c| !c.ok()) {
                            let Some(m) = c.proposed_mm else { continue };
                            for id in &c.cold {
                                match change.iter_mut().find(|x| x.0 == *id) {
                                    Some(x) => x.1 = x.1.max(m),
                                    None => change.push((*id, m)),
                                }
                            }
                        }
                        if !change.is_empty()
                            && ui
                                .button(format!("{} ({})", t("Set the proposed insulation"), change.len()))
                                .clicked()
                        {
                            insulate = Some(change);
                        }
                        ui.weak(t("The least thickness keeps the insulation's surface at or above the dew point of the room's air (STN EN ISO 12241 čl. 4.5; dew point by STN 73 0540-3, the room at its θint and φi of STN 73 0540-2 čl. 6.1.3). Round ducts as a cylinder, rectangular as ISO 12241 (Pe = Pi + 8s); the air inside and the duct's wall not counted (on the side of safety); λ at the mean temperature as the maker gives it. Outdoor and exhaust-to-outdoors air at θe; the heat of supply and extract ducts outside the heated rooms with the insulation on them."));
                    });
                    ui.add_space(8.0);
                    crate::sheet::section(ui, "ducts.supply.air", t("Supply air on its way through unheated space"), |ui| {
                        use crate::sheet::{self, Col};
                        // the air the unit blows in: the rooms' θint
                        // (after-heated), else as the designer sets it
                        ui.horizontal_wrapped(|ui| {
                            ui.label(t("Supply air from the unit"));
                            let rooms = creabim_core::roomtype::RoomType::of("Obývacia izba", "")
                                .needs()
                                .temp;
                            let mut as_rooms = limits.insul.t_supply.is_none();
                            if ui
                                .checkbox(&mut as_rooms, t("at the rooms' θint"))
                                .on_hover_text(t("The unit after-heats the air to the rooms' temperature; untick to type the air it blows in (after heat recovery, a heater or a heat pump)."))
                                .changed()
                            {
                                limits.insul.t_supply = (!as_rooms).then_some(rooms);
                            }
                            if let Some(v) = limits.insul.t_supply.as_mut() {
                                ui.add(
                                    egui::DragValue::new(v)
                                        .range(-30.0..=60.0)
                                        .speed(0.1)
                                        .custom_formatter(|x, _| format!("{x:.1}").replace('.', ","))
                                        .custom_parser(|s| s.trim().replace(',', ".").parse().ok())
                                        .suffix(" °C"),
                                );
                            } else {
                                ui.weak(format!("{} °C", num(rooms, 1)));
                            }
                        });
                        if supply.is_empty() {
                            ui.weak(t("No supply duct leaves the heated rooms on its way to a terminal."));
                        } else {
                            let cols = [
                                Col::text("Terminal"),
                                Col::num("V", "m³/h"),
                                Col::num("L unheated", "m"),
                                Col::num("θ from the unit", "°C"),
                                Col::num("θ at the terminal", "°C"),
                                Col::num("Heat lost", "W"),
                            ];
                            sheet::show(ui, "ducts.supply", &cols, supply.len(), |row, i| {
                                let c = &supply[i];
                                row.cell(|ui| {
                                    let name = if c.name.is_empty() { t("terminal") } else { c.name.clone() };
                                    if ui.link(name).clicked() {
                                        select = Some(c.terminal);
                                    }
                                });
                                row.text(num(c.flow, 0));
                                row.text(num(c.cold_length, 1));
                                row.text(num(c.t_start, 1));
                                row.text(num(c.t_end, 1));
                                row.text(num(c.heat_w, 0));
                            }, None);
                            let lost: f64 = supply.iter().map(|c| c.heat_w).sum();
                            ui.label(format!("{}: {} W", t("Heat the supply air loses on the way"), num(lost, 0)));
                            ui.weak(t("The supply air leaves the unit at the temperature set above and cools (or warms) on every stretch outside the heated rooms (STN EN ISO 12241 kap. 5.2) at its own flow, each way as if alone; the attic is taken at θe. The room then gets the air at the terminal's temperature: the heat lost is the heat the air no longer brings."));
                        }
                    });
                    ui.add_space(8.0);
                    // the Spiro ducts as they are drawn, with the shop's
                    // prices or the project's own (George 2026-12-16)
                    crate::sheet::section(ui, "ducts.bill", t("Spiro ducts and fittings with prices"), |ui| {
                        if bill.is_empty() {
                            ui.weak(t("No round Spiro ducts drawn yet."));
                        } else if super::extractui::priced_bill(ui, "ducts.bill.table", &bill, &mut prices, &own) {
                            save_prices = true;
                        }
                        ui.weak(t("Counted from the drawn ducts: a bend where the way turns (45° steps), a tee where a duct joins another, a reducer where the diameter changes, a pipe coupling between the 1 m pieces the shop sells, a fitting coupling where two fittings meet. The whole bill of the ventilation (flexible hoses, insulation, valves, units) is in the schedule Výkaz materiálu VZT."));
                    });
                });
            });
        if let Some(id) = select {
            self.selection.only(id);
        }
        if let Some(change) = apply {
            let mut tx = Transaction::new("Size ducts");
            for (id, d, h) in &change {
                if let Some(before) = self.doc.model().get(*id).cloned() {
                    let mut after = before.clone();
                    if let ElementKind::Pipe(p) = &mut after.kind {
                        let wall = (p.outer_mm - p.inner_mm).max(0.0);
                        p.nominal_mm = *d;
                        p.outer_mm = *d + wall;
                        p.inner_mm = *d;
                        if h.is_some() {
                            p.height_mm = *h;
                        }
                    }
                    tx = tx.replace(before, after);
                }
            }
            match self.doc.commit(tx) {
                Ok(_) => self.status = format!("{}: {}", t("Ducts sized"), change.len()),
                Err(e) => self.status = format!("Couldn't do that: {e}"),
            }
        }
        if let Some(change) = insulate {
            let mut tx = Transaction::new("Insulate ducts");
            for (id, mm) in &change {
                if let Some(before) = self.doc.model().get(*id).cloned() {
                    let mut after = before.clone();
                    if let ElementKind::Pipe(p) = &mut after.kind {
                        p.insulation_mm = *mm;
                        p.insulation_set = true;
                    }
                    tx = tx.replace(before, after);
                }
            }
            match self.doc.commit(tx) {
                Ok(_) => self.status = format!("{}: {}", t("Ducts insulated"), change.len()),
                Err(e) => self.status = format!("Couldn't do that: {e}"),
            }
        }
        self.ducts_prices = Some(prices.clone());
        if (save_prices && self.save_own_prices(&prices)) || !open {
            self.ducts_prices = None;
        }
        let found = found.with_settings(&start);
        if write_now {
            self.write_results_said(found);
            self.ducts_written = true;
        } else {
            self.ducts_written = self.is_written(&found);
        }
        self.ducts = if open { Some(limits) } else { None };
    }
}
